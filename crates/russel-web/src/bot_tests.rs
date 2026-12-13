//! The web interface and the bot together: a bot that serves real
//! connections, driven as the main loop drives it.

use super::tests::{body, post_to, Stream};
use super::{hub, Server, Web, WebConfig, WebEvent};
use russel_core::bot::testing::*;
use russel_core::bot::{wall_clock, Bot, Flow, EXIT_OK};
use russel_core::commands::testing::{Call, FakeGrid};
use russel_core::config::testing::{full, unlimited};
use russel_core::config::{Config, PersistOverride, RlvPersist};
use russel_core::control::{Request, Response};
use russel_core::event::Event;
use russel_core::msglog::{Channel, Logs};
use russel_core::payments::Interface;
use russel_core::rlv::Rlv;
use russel_core::{commands, config, control, txlog};
use russel_protocol::session::{self, SessionEvent};
use russel_protocol::{names, udp};
use std::net::SocketAddr;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};
use uuid::Uuid;

fn jane() -> Uuid {
    Uuid::from_bytes([0x1a; 16])
}

fn janes_names() -> (Uuid, names::Names) {
    let names = names::Names {
        legacy: "Jane Doe".into(),
        display: "Janey".into(),
    };
    (jane(), names)
}

fn from_jane(kind: &str, text: &str) -> session::Message {
    session::Message {
        kind: kind.into(),
        source: session::Source::Avatar {
            id: jane(),
            name: "Jane Doe".into(),
        },
        sent_at: None,
        text: text.into(),
    }
}

/// A config with which these interfaces may pay, without a limit.
fn paying(may: &[Interface]) -> Config {
    Config {
        payments: Some(unlimited(may)),
        ..full()
    }
}

/// A bot with a web interface on a port of its own, and on a
/// simulator that takes everything when `grid`.
struct Rig {
    bot: Bot,
    incoming: Receiver<Event>,
    address: SocketAddr,
    /// The bot asked to be stopped.
    exited: bool,
}

impl Rig {
    fn new(grid: bool) -> Rig {
        Rig::with(full(), grid)
    }

    /// The same with this config.
    fn with(config: Config, grid: bool) -> Rig {
        // Any free port, which a config cannot ask for.
        let table = WebConfig {
            listen: "127.0.0.1:0".parse().unwrap(),
            password: None,
            // As the bot is put together: the pages get `sounds_dir`.
            sounds: config.sounds_dir.clone(),
        };
        let (events, incoming) = mpsc::channel();
        // As the bot is put together: with `web` among the
        // interfaces that may pay, the pages get transactions.
        let pays = config.payments.as_ref().is_some_and(|payments| payments.may(Interface::Web));
        let web = Web::quick(&table, events.clone(), pays);
        let address = web.server().address();
        let handlers = russel_handlers::all(&config);
        let mut bot = Bot::new(config, Logs::none(), events, vec![Box::new(web)], handlers);
        if grid {
            bot.set_grid(FakeGrid::default());
        }
        Rig {
            bot,
            incoming,
            address,
            exited: false,
        }
    }

    fn address(&self) -> SocketAddr {
        self.address
    }

    fn server(&mut self) -> &Server {
        self.bot.module::<Web>().server()
    }

    /// The pages' turn, as the main loop takes it.
    fn status(&mut self) {
        self.bot.pass_changes();
        self.bot.turn_modules();
    }

    /// Handles the next event, as the main loop does. Whether
    /// there was one.
    fn next(&mut self, wait: Duration) -> bool {
        let Ok(event) = self.incoming.recv_timeout(wait) else {
            return false;
        };
        if let Flow::Exit(_) = self.bot.handle(event) {
            self.exited = true;
        }
        self.bot.service_messages();
        self.status();
        true
    }

    /// Sends what the page sends, without waiting for the answer,
    /// which comes on what is returned.
    fn begin(&mut self, path: &'static str, line: &str, own: bool) -> Receiver<String> {
        let (address, line) = (self.address(), line.to_string());
        let (done, answer) = mpsc::channel();
        thread::spawn(move || {
            let headers: &[&str] = if own { &["X-Rslbot-Own: 1"] } else { &[] };
            let _ = done.send(body(&post_to(address, path, headers, &line)).to_string());
        });
        // The command has reached the bot once it has been handled.
        assert!(self.next(Duration::from_secs(5)), "the command did not arrive");
        answer
    }

    /// Sends what the page sends and gives the answer line, with
    /// the waits a listing has run out.
    fn send(&mut self, path: &'static str, line: &str, own: bool) -> String {
        let answer = self.begin(path, line, own);
        let later = Instant::now() + commands::SCAN_LIMIT + Duration::from_secs(1);
        self.bot.scan_objects(later);
        answer.recv_timeout(Duration::from_secs(5)).expect("an answer")
    }

    fn page(&mut self, line: &str) -> String {
        self.send("/api/command", line, false)
    }

    /// Sends what the page sends where the answer is the web
    /// interface's own and nothing reaches the bot.
    fn unread(&self, path: &str, line: &str) -> String {
        let answer = body(&post_to(self.address(), path, &[], line)).to_string();
        assert!(self.incoming.try_recv().is_err(), "{line} reached the bot");
        answer
    }

    fn console(&mut self, line: &str) -> String {
        self.send("/api/console", line, false)
    }

    /// A page opens its event stream; what it is sent first has
    /// been read.
    fn open(&mut self, path: &str) -> (Stream, Vec<String>) {
        let mut stream = self.server().stream(path, &[]);
        assert!(self.next(Duration::from_secs(5)), "the page did not arrive");
        let kept = stream.opening();
        (stream, kept)
    }

    /// Records a message whose names are known, as the session
    /// hands it over.
    fn heard(&mut self, channel: Channel, message: session::Message) {
        let now = Instant::now();
        self.bot.names_resolved(vec![janes_names()], vec![], now);
        self.bot.record(channel, message, now);
        self.bot.service_messages();
    }

    fn calls(&mut self) -> Vec<Call> {
        std::mem::take(&mut self.bot.grid_mut().calls)
    }
}

/// The answer line the control socket writes for `line`.
fn by_socket(bot: &mut Bot, line: &str) -> String {
    command(bot, line).encode()
}

#[test]
fn the_pages_commands_are_answered_as_the_control_sockets() {
    // Between logins.
    let mut rig = Rig::new(false);
    let status = rig.page("status");
    assert!(status.starts_with("ok\tconnected: no\\navatar: Sit Bot\\npersist: "), "{status}");
    assert_eq!(status, by_socket(&mut rig.bot, "status"));
    let refused = rig.page("sit\tground");
    assert!(refused.starts_with("error\t"), "{refused}");
    assert_eq!(refused, by_socket(&mut rig.bot, "sit\tground"));
    assert_eq!(rig.console("sit ground"), refused);
    assert_eq!(rig.console("status"), status);
    // Unknown, and with the wrong arguments: an error, and nothing more.
    assert!(rig.unread("/api/command", "dance!").contains("dance!"));
    assert!(rig.unread("/api/command", "im\tjane").starts_with("error\t"));
    assert!(rig.unread("/api/console", "dance!").contains("dance!"));
    // A word that could name a sub is the bot's to settle.
    let unknown = rig.console("dance");
    assert!(
        unknown.starts_with("error\t") && unknown.contains("`call NAME ARG...`"),
        "{unknown}"
    );
    assert_eq!(unknown, by_socket(&mut rig.bot, "dance"));
}

#[test]
fn an_argument_is_taken_as_it_is() {
    let mut rig = Rig::new(true);
    let region = "Joe's \"Blue\" Lagoon";
    let answer = rig.begin("/api/command", &format!("tp\t128\t128\t25\t{region}"), false);
    assert_eq!(rig.calls(), [Call::Teleport(region.to_string(), [128.0, 128.0, 25.0])]);
    assert!(answer.try_recv().is_err(), "answered before the avatar arrived");
    rig.bot.commands_mut().arrived(region);
    assert_eq!(
        answer.recv_timeout(Duration::from_secs(5)).unwrap(),
        format!("ok\tarrived in {region}\n")
    );
}

#[test]
fn a_teleport_does_not_hold_back_other_commands_or_pages() {
    let mut rig = Rig::new(true);
    let (mut page, _) = rig.open("/api/events");
    let teleport = rig.begin("/api/command", "tp\t128\t128\t25\tHome", false);
    assert!(matches!(&rig.calls()[..], [Call::Teleport(region, _)] if region == "Home"));
    // Chat is said at once, and heard chat reaches the page.
    assert_eq!(rig.page("say\thi"), "ok\n");
    assert_eq!(rig.calls(), [Call::Say(0, 1, "hi".into())]);
    rig.heard(Channel::Chat, from_jane("say", "going somewhere?"));
    // The command put the bot in manual mode, which the page was told.
    assert!(page.event().ends_with("mode: manual\n"));
    assert_eq!(page.chat(), "going somewhere?");
    assert!(teleport.try_recv().is_err(), "no answer to the teleport yet");
    rig.bot.commands_mut().arrived("Home");
    assert_eq!(teleport.recv_timeout(Duration::from_secs(5)).unwrap(), "ok\tarrived in Home\n");
}

#[test]
fn shutdown_is_answered_and_stops_the_bot() {
    let mut rig = Rig::new(false);
    let (mut page, _) = rig.open("/api/events");
    assert_eq!(rig.page("shutdown"), "ok\n");
    assert!(rig.exited && rig.bot.is_stopping());
    // As the main loop does on its way out: the page's stream ends,
    // and nothing is left for the server to wait for.
    rig.bot.flush_messages();
    let started = Instant::now();
    rig.bot.stop_modules();
    assert!(started.elapsed() < Duration::from_secs(1));
    assert_eq!(page.event(), "");
}

#[test]
fn console_lines_are_split_as_the_control_contact_splits_them() {
    let mut rig = Rig::new(true);
    // Name with a space: the answer comes once the name is found.
    let answer = rig.begin("/api/console", "im \"Jane Doe\" see you later", false);
    let query = match &rig.calls()[..] {
        [Call::Find(query, _)] => *query,
        other => panic!("expected a lookup, got {other:?}"),
    };
    rig.bot.avatars_found(query, &[(jane(), "Jane Doe".into())], Instant::now());
    assert_eq!(rig.calls(), [Call::Im(jane(), "see you later".into())]);
    assert_eq!(
        answer.recv_timeout(Duration::from_secs(5)).unwrap(),
        format!("ok\tsent to Jane Doe <{}>\n", jane())
    );
    // Unclosed quote: an error, and nothing is sent to the grid.
    let unclosed = rig.unread("/api/console", "im \"Jane Doe hi");
    assert!(unclosed.starts_with("error\t") && unclosed.contains("double quotes"), "{unclosed}");
    assert_eq!(rig.calls(), []);
    // A handler is set up through the Console tab as anywhere else.
    assert_eq!(
        rig.console("handler greet event im:avatar"),
        "ok\thandler greet: made, disabled, for im:avatar\n"
    );
    assert_eq!(
        rig.console("handler greet action im $ev.sender \"two  words\""),
        "ok\thandler greet: action: im $ev.sender \"two  words\"\n"
    );
    assert_eq!(rig.console("handler greet enable"), "ok\thandler greet: enabled\n");
    assert!(rig
        .unread("/api/console", "handler greet start")
        .starts_with("error\t`handler` takes `list`"));
    // So is a global: `global trusted show` is answered with the
    // handlers' answer, the variable's type and its elements.
    assert_eq!(
        rig.console("global trusted type set<Avatar>"),
        "ok\tglobal trusted: made, of the type set<Avatar>\n"
    );
    assert_eq!(
        rig.console("global trusted add \"Jane Doe\""),
        "ok\tglobal trusted: added 1 value; it holds 1 value\n"
    );
    let shown = rig.console("global trusted show");
    assert_eq!(shown, "ok\ttrusted\\tset<Avatar>\\t1\\njane doe\n", "{shown}");
    assert!(rig
        .unread("/api/console", "global trusted append x")
        .starts_with("error\t`global trusted` takes one of the forms"));
    // Help, with no `[xmpp]` table in the config.
    assert_eq!(rig.bot.module_count(), 1);
    let help = rig.unread("/api/console", "help");
    assert!(
        help.starts_with("ok\tCommands") && help.contains("\\nscan avatars [DISTANCE]\\n"),
        "{help}"
    );
}

#[test]
fn a_value_in_braces_is_one_argument_of_a_console_line() {
    let mut rig = Rig::new(true);
    // `rslbot ctl` against a bot of its own put together as the rig's.
    let mut twin = bot_with(full(), russel_handlers::all(&full()));
    assert_eq!(
        rig.console("handler morning event timer"),
        by_socket(&mut twin, "handler\tmorning\tevent\ttimer")
    );
    // `rslbot ctl handler morning filter add '${ev.time.zone( "UTC" ).hour}' == 8`
    let ctl = by_socket(&mut twin, "handler\tmorning\tfilter\tadd\t${ev.time.zone( \"UTC\" ).hour}\t==\t8");
    assert!(ctl.starts_with("ok\t"), "{ctl}");
    assert_eq!(rig.console("handler morning filter add ${ev.time.zone( \"UTC\" ).hour} == 8"), ctl);
    let shown = rig.console("handler morning show");
    assert!(shown.contains("\\n  1. $ev.time.zone(UTC).hour == 8\\n"), "{shown}");
    assert_eq!(shown, by_socket(&mut twin, "handler\tmorning\tshow"));
}

#[test]
fn a_template_is_one_argument_of_a_console_line() {
    // Scenario "A template" of "Control contact", as the console reads it.
    let mut rig = Rig::new(true);
    let mut twin = bot_with(full(), russel_handlers::all(&full()));
    assert_eq!(
        rig.console("handler greet event im:avatar"),
        by_socket(&mut twin, "handler\tgreet\tevent\tim:avatar")
    );
    // `rslbot ctl handler greet action im '$ev.sender' '$"Hello,  ${ev.sender.name}!"'`
    let ctl = by_socket(&mut twin, "handler\tgreet\taction\tim\t$ev.sender\t$\"Hello,  ${ev.sender.name}!\"");
    assert!(ctl.starts_with("ok\t"), "{ctl}");
    assert_eq!(
        rig.console("handler greet action im $ev.sender $\"Hello,  ${ev.sender.name}!\""),
        ctl
    );
    let shown = rig.console("handler greet show");
    assert!(shown.contains("Hello,  ${ev.sender.name}!"), "{shown}");
    assert_eq!(shown, by_socket(&mut twin, "handler\tgreet\tshow"));
}

#[test]
fn templates_are_shown_by_the_console_and_the_socket_as_they_read() {
    let mut rig = Rig::new(true);
    let mut twin = bot_with(full(), russel_handlers::all(&full()));
    for (console, socket) in [
        ("handler greet event im:avatar", "handler\tgreet\tevent\tim:avatar"),
        (
            "handler greet param message_template type string",
            "handler\tgreet\tparam\tmessage_template\ttype\tstring",
        ),
        (
            "handler greet action im ${ev.sender} ${\"Hi,  ${ev.sender.name}!\"}",
            "handler\tgreet\taction\tim\t${ev.sender}\t${\"Hi,  ${ev.sender.name}!\"}",
        ),
        ("handler greet show", "handler\tgreet\tshow"),
    ] {
        assert_eq!(rig.console(console), by_socket(&mut twin, socket), "{console}");
    }
    // The template in braces is shown as `$"TEXT"` by both, and the line
    // that sets the action is taken in that form.
    let shown = by_socket(&mut twin, "handler\tgreet\tshow");
    assert!(shown.contains("action:\\n  im $ev.sender $\"Hi,  ${ev.sender.name}!\""), "{shown}");
    let set = rig.console("handler greet action im $ev.sender $\"Hi,  ${ev.sender.name}!\"");
    assert!(set.starts_with("ok\t"), "{set}");
    assert_eq!(rig.console("handler greet show"), shown);
    // A kept template is shown as `$$params.NAME`.
    let set = rig.console("handler greet action im $ev.sender ${$params.message_template}");
    assert!(set.starts_with("ok\t"), "{set}");
    let shown = rig.console("handler greet show");
    assert!(shown.contains("action:\\n  im $ev.sender $$params.message_template"), "{shown}");
}

#[test]
fn a_search_is_shown_in_braces_by_the_console_and_the_socket() {
    let mut rig = Rig::new(true);
    let mut twin = bot_with(full(), russel_handlers::all(&full()));
    assert_eq!(
        rig.console("handler fetch event im:avatar"),
        by_socket(&mut twin, "handler\tfetch\tevent\tim:avatar")
    );
    // `rslbot ctl handler fetch filter add '${nearby.avatars.find( "name",$ev.text )}' is not null`
    let ctl = by_socket(
        &mut twin,
        "handler\tfetch\tfilter\tadd\t${nearby.avatars.find( \"name\",$ev.text )}\tis\tnot\tnull",
    );
    assert!(ctl.starts_with("ok\t"), "{ctl}");
    assert_eq!(
        rig.console("handler fetch filter add ${nearby.avatars.find( \"name\",$ev.text )} is not null"),
        ctl
    );
    let shown = rig.console("handler fetch show");
    assert!(
        shown.contains("\\n  1. ${nearby.avatars.find(name, $ev.text)} is not null\\n"),
        "{shown}"
    );
    assert_eq!(shown, by_socket(&mut twin, "handler\tfetch\tshow"));
    // As it is shown, it reads again as the same test.
    let again = by_socket(
        &mut twin,
        "handler\tfetch\tfilter\tadd\t${nearby.avatars.find(name, $ev.text)}\tis\tnot\tnull",
    );
    assert!(again.starts_with("ok\t"), "{again}");
    let shown = by_socket(&mut twin, "handler\tfetch\tshow");
    assert!(
        shown.contains("\\n  2. ${nearby.avatars.find(name, $ev.text)} is not null\\n"),
        "{shown}"
    );
}

#[test]
fn a_scan_is_shown_in_braces_by_the_console_and_the_socket() {
    let mut rig = Rig::new(true);
    let mut twin = bot_with(full(), russel_handlers::all(&full()));
    assert_eq!(
        rig.console("handler radio event im:avatar"),
        by_socket(&mut twin, "handler\tradio\tevent\tim:avatar")
    );
    // `rslbot ctl handler radio action touch '${nearby.objects.scan( "64" ).find(name, "Radio box")}'`
    let ctl = by_socket(
        &mut twin,
        "handler\tradio\taction\ttouch\t${nearby.objects.scan( \"64\" ).find(name, \"Radio box\")}",
    );
    assert!(ctl.starts_with("ok\t"), "{ctl}");
    assert_eq!(
        rig.console("handler radio action touch ${nearby.objects.scan( \"64\" ).find(name, \"Radio box\")}"),
        ctl
    );
    // `rslbot ctl handler radio filter add '$nearby.objects' is not empty`
    let ctl = by_socket(&mut twin, "handler\tradio\tfilter\tadd\t$nearby.objects\tis\tnot\tempty");
    assert!(ctl.starts_with("ok\t"), "{ctl}");
    assert_eq!(rig.console("handler radio filter add $nearby.objects is not empty"), ctl);
    let shown = rig.console("handler radio show");
    assert!(
        shown.contains("touch ${nearby.objects.scan(64).find(name, \"Radio box\")}"),
        "{shown}"
    );
    assert!(shown.contains("\\n  1. $nearby.objects is not empty\\n"), "{shown}");
    assert_eq!(shown, by_socket(&mut twin, "handler\tradio\tshow"));
}

#[test]
fn a_lookup_and_a_cast_are_shown_as_written_by_the_console_and_the_socket() {
    let mut rig = Rig::new(true);
    let mut twin = bot_with(full(), russel_handlers::all(&full()));
    assert_eq!(
        rig.console("handler relay event im:avatar"),
        by_socket(&mut twin, "handler\trelay\tevent\tim:avatar")
    );
    // `rslbot ctl handler relay filter add '${grid.avatars.by_name( $ev.text ).quick()}' is null`
    let ctl = by_socket(
        &mut twin,
        "handler\trelay\tfilter\tadd\t${grid.avatars.by_name( $ev.text ).quick()}\tis\tnull",
    );
    assert!(ctl.starts_with("ok\t"), "{ctl}");
    assert_eq!(
        rig.console("handler relay filter add ${grid.avatars.by_name( $ev.text ).quick()} is null"),
        ctl
    );
    // `rslbot ctl handler relay action im '$ev.text.into<Avatar>()' 'you were asked for'`
    let ctl = by_socket(&mut twin, "handler\trelay\taction\tim\t$ev.text.into<Avatar>()\tyou were asked for");
    assert!(ctl.starts_with("ok\t"), "{ctl}");
    assert_eq!(
        rig.console("handler relay action im $ev.text.into<Avatar>() \"you were asked for\""),
        ctl
    );
    let shown = rig.console("handler relay show");
    assert!(
        shown.contains("\\n  1. ${grid.avatars.by_name($ev.text).quick()} is null\\n"),
        "{shown}"
    );
    assert!(shown.contains("im $ev.text.into<Avatar>() "), "{shown}");
    assert_eq!(shown, by_socket(&mut twin, "handler\trelay\tshow"));
}

#[test]
fn a_lookup_of_a_group_and_a_cast_are_shown_as_written_by_the_console_and_the_socket() {
    let mut rig = Rig::new(true);
    let mut twin = bot_with(full(), russel_handlers::all(&full()));
    assert_eq!(
        rig.console("handler club event request:group"),
        by_socket(&mut twin, "handler\tclub\tevent\trequest:group")
    );
    // `rslbot ctl handler club filter add '$ev.group' == '${grid.groups.by_name( "Builders" )}'`
    let ctl = by_socket(
        &mut twin,
        "handler\tclub\tfilter\tadd\t$ev.group\t==\t${grid.groups.by_name( \"Builders\" )}",
    );
    assert!(ctl.starts_with("ok\t"), "{ctl}");
    assert_eq!(
        rig.console("handler club filter add $ev.group == ${grid.groups.by_name( \"Builders\" )}"),
        ctl
    );
    // `rslbot ctl handler club filter add '$ev.group.uuid.into<Group>()' in '$groups'`
    let ctl = by_socket(&mut twin, "handler\tclub\tfilter\tadd\t$ev.group.uuid.into<Group>()\tin\t$groups");
    assert!(ctl.starts_with("ok\t"), "{ctl}");
    assert_eq!(rig.console("handler club filter add $ev.group.uuid.into<Group>() in $groups"), ctl);
    let shown = rig.console("handler club show");
    assert!(
        shown.contains("\\n  1. $ev.group == ${grid.groups.by_name(\"Builders\")}\\n"),
        "{shown}"
    );
    assert!(shown.contains("\\n  2. $ev.group.uuid.into<Group>() in $groups\\n"), "{shown}");
    assert_eq!(shown, by_socket(&mut twin, "handler\tclub\tshow"));
}

#[test]
fn a_lookup_of_an_object_and_a_cast_are_shown_as_written_by_the_console_and_the_socket() {
    let mut rig = Rig::new(true);
    let mut twin = bot_with(full(), russel_handlers::all(&full()));
    assert_eq!(
        rig.console("handler radio event im:avatar"),
        by_socket(&mut twin, "handler\tradio\tevent\tim:avatar")
    );
    // `rslbot ctl handler radio action touch '${nearby.objects.scan( "64" ).by_name( "Radio box" )}'`
    let ctl = by_socket(
        &mut twin,
        "handler\tradio\taction\ttouch\t${nearby.objects.scan( \"64\" ).by_name( \"Radio box\" )}",
    );
    assert!(ctl.starts_with("ok\t"), "{ctl}");
    assert_eq!(
        rig.console("handler radio action touch ${nearby.objects.scan( \"64\" ).by_name( \"Radio box\" )}"),
        ctl
    );
    // `rslbot ctl handler radio filter add '$ev.text.into<Object>()' is not null`
    let ctl = by_socket(&mut twin, "handler\tradio\tfilter\tadd\t$ev.text.into<Object>()\tis\tnot\tnull");
    assert!(ctl.starts_with("ok\t"), "{ctl}");
    assert_eq!(rig.console("handler radio filter add $ev.text.into<Object>() is not null"), ctl);
    let shown = rig.console("handler radio show");
    assert!(shown.contains("touch ${nearby.objects.scan(64).by_name(\"Radio box\")}"), "{shown}");
    assert!(shown.contains("\\n  1. $ev.text.into<Object>() is not null\\n"), "{shown}");
    assert_eq!(shown, by_socket(&mut twin, "handler\tradio\tshow"));
}

/// Gives `bot` a web interface, on a port of its own.
fn with_web(mut bot: Bot) -> Bot {
    let config = WebConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        password: None,
        sounds: None,
    };
    bot.add_module(Box::new(Web::quick(&config, bot.events(), false)));
    bot
}

/// Carries out `line` as the page's own or as the operator's and
/// answers it after the waits it has.
fn listed(bot: &mut Bot, line: &str, own: bool) -> Result<Option<String>, String> {
    let (reply, answer) = mpsc::channel();
    let request = Request::decode(line.as_bytes()).unwrap();
    let event = Event::Module {
        from: Interface::Web,
        event: Box::new(WebEvent::Command { request, reply, own }),
    };
    assert!(matches!(bot.handle(event), Flow::Continue));
    let at_once = answer.try_recv();
    let response = at_once.or_else(|_| {
        let later = Instant::now() + commands::SCAN_LIMIT + Duration::from_secs(1);
        bot.scan_objects(later);
        answer.try_recv()
    });
    match response {
        Ok(Response::Ok(text)) => Ok(text),
        Ok(Response::Error(reason)) => Err(reason),
        Err(e) => panic!("{line}: no answer: {e:?}"),
    }
}

/// What the operator log got of commands since this was last asked.
fn logged(bot: &mut Bot) -> Vec<String> {
    let mut lines = bot.commands_mut().take_told();
    lines.extend(commands::take_refusals());
    lines
}

#[test]
fn the_pages_own_refresh_leaves_an_override_in_place() {
    let mut bot = with_web(among_others(&["shownearby"]));
    ok(&mut bot, "rlv\tmode\toverride");
    logged(&mut bot);
    // The page's own: held to the restriction, and not logged.
    let reason = listed(&mut bot, "scan\tavatars\tchat", true).unwrap_err();
    assert!(reason.contains("shownearby"), "{reason}");
    assert_eq!(logged(&mut bot), [] as [&str; 0]);
    assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override\n"));
    // The next command the operator gives is the exempt one: the
    // page's refresh button, here.
    let listing = listed(&mut bot, "scan\tavatars\tchat", false).unwrap().unwrap();
    assert!(listing.starts_with(&Uuid::from_bytes([1; 16]).to_string()), "{listing}");
    assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: on\n"));
    assert_eq!(
        logged(&mut bot),
        ["control: scan avatars chat: 1 listed; 1 without a name after 10 s"]
    );
    // And only that one.
    let reason = listed(&mut bot, "scan\tavatars\tchat", false).unwrap_err();
    assert!(reason.contains("shownearby"), "{reason}");
    assert_eq!(logged(&mut bot).len(), 1);
}

#[test]
fn what_the_page_sends_by_itself_is_not_logged() {
    let mut bot = with_web(among_others(&[]));
    logged(&mut bot);
    let by_page = (
        listed(&mut bot, "scan\tavatars\tchat", true).unwrap(),
        listed(&mut bot, "friends", true).unwrap(),
    );
    assert_eq!(logged(&mut bot), [] as [&str; 0]);
    // The same commands of the operator's are answered the same,
    // and logged.
    let by_operator = (
        listed(&mut bot, "scan\tavatars\tchat", false).unwrap(),
        listed(&mut bot, "friends", false).unwrap(),
    );
    assert_eq!(by_page, by_operator);
    assert!(by_page.0.is_some() && by_page.1.is_some());
    let lines = logged(&mut bot);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].starts_with("control: scan avatars chat: 1 listed"), "{lines:?}");
    assert!(lines[1].starts_with("control: friends: 1 listed, 0 online"), "{lines:?}");
    // Refused, between logins: answered, and still not logged.
    let mut offline = with_web(bot_between_logins());
    for line in ["scan\tavatars\tchat", "friends"] {
        let reason = listed(&mut offline, line, true).unwrap_err();
        assert!(reason.contains("not connected"), "{reason}");
    }
    assert_eq!(logged(&mut offline), [] as [&str; 0]);
    let reason = listed(&mut offline, "friends", false).unwrap_err();
    assert!(reason.contains("not connected"), "{reason}");
    assert_eq!(logged(&mut offline).len(), 1);
    // It moves nothing and changes no mode.
    assert!(!bot.is_manual());
}

fn bot_between_logins() -> Bot {
    let mut bot = bot(full());
    bot.set_grid(FakeGrid {
        offline: true,
        ..FakeGrid::default()
    });
    bot
}

#[test]
fn the_own_mark_comes_through_from_the_page() {
    // Over HTTP, from the header to the origin of the command.
    let mut rig = Rig::new(false);
    rig.bot.set_grid(among_others(&["shownearby"]).take_grid().unwrap());
    rig.bot.set_rlv(Rlv::new(true, RlvPersist::Drop, PersistOverride::default()));
    assert_eq!(rig.page("rlv\tmode\toverride"), "ok\trlv: override\n");
    logged(&mut rig.bot);
    let refused = rig.send("/api/command", "scan\tavatars\tchat", true);
    assert!(refused.starts_with("error\t") && refused.contains("shownearby"), "{refused}");
    assert_eq!(logged(&mut rig.bot), [] as [&str; 0]);
    assert!(rig.page("rlv\tstatus").starts_with("ok\trlv: override\\n"));
}

#[test]
fn pages_get_what_is_recorded_and_the_status_when_it_changes() {
    let mut rig = Rig::new(true);
    // Recorded before any page was open: kept.
    rig.heard(Channel::Im, from_jane("im", "are you there?"));
    let (mut page, kept) = rig.open("/api/events");
    assert_eq!(kept, ["are you there?"]);
    let (mut other, kept) = rig.open("/api/events");
    assert_eq!(kept, ["are you there?"]);
    // Chat heard: with the names and the avatar's UUID.
    rig.heard(Channel::Chat, from_jane("say", "hi all"));
    let event = page.event();
    let fields: Vec<&str> = event.lines().nth(2).unwrap().strip_prefix("data: ").unwrap().split('\t').collect();
    assert_eq!(
        fields[1..],
        ["say", &jane().to_string(), "Jane Doe", "Janey", "", "", "0", "hi all"]
    );
    assert!(event.starts_with("event: chat\nid: "), "{event}");
    assert_eq!(other.chat(), "hi all");
    // An IM sent from elsewhere, here the control socket.
    assert_eq!(ok(&mut rig.bot, &format!("im\t{}\tsee you", jane())), format!("sent to {}", jane()));
    rig.bot.service_messages();
    for stream in [&mut page, &mut other] {
        let event = stream.event();
        assert!(event.starts_with("event: im\n"), "{event}");
        assert!(
            event.contains(&format!("\tim_out\t{}\tJane Doe\tJaney\t\t\t0\tsee you\n", jane())),
            "{event}"
        );
    }
    // The status, when it changes and not otherwise.
    rig.status();
    rig.status();
    assert!(by_socket(&mut rig.bot, "status").ends_with("mode: holding\n"));
    assert!(matches!(command(&mut rig.bot, "stand"), Response::Ok(None)));
    rig.status();
    rig.heard(Channel::Chat, from_jane("say", "after"));
    let event = page.event();
    assert!(
        event.starts_with("event: status\ndata: connected: no\\n") && event.ends_with("mode: manual\n"),
        "{event}"
    );
    assert_eq!(page.chat(), "after");
    // A page that opens now gets all four, in the order of recording.
    let (_, kept) = rig.open("/api/events");
    assert_eq!(kept, ["are you there?", "hi all", "see you", "after"]);
    // One that lost its stream goes on after the event it got last.
    let newest = event_id(&mut rig);
    let (start, number) = newest.split_once('-').unwrap();
    assert_eq!(number, "4");
    let mut resumed = rig.server().stream(&format!("/api/events?last={start}-2"), &[]);
    assert!(rig.next(Duration::from_secs(5)));
    assert_eq!(
        (resumed.chat_or_im(), resumed.chat_or_im()),
        ("see you".to_string(), "after".to_string())
    );
    assert!(resumed.event().starts_with("event: status\n"));
}

/// The id of the newest event, from a page opened for it.
fn event_id(rig: &mut Rig) -> String {
    let mut stream = rig.server().stream("/api/events", &[]);
    assert!(rig.next(Duration::from_secs(5)));
    let mut newest = String::new();
    loop {
        let event = stream.event();
        if let Some(id) = event.lines().find_map(|line| line.strip_prefix("id: ")) {
            newest = id.to_string();
        }
        if event.starts_with("event: status\n") {
            return newest;
        }
    }
}

#[test]
fn a_request_the_rules_accept_is_never_listed_for_a_page() {
    // Not seen waiting: the rule for `anim` is `all`, and a page shows
    // the waiting requests.
    let mut rig = Rig::new(true);
    assert_eq!(rig.page("perms\tautoaccept\tanim\tall"), "ok\tanim: everyone is auto-accepted\n");
    let (mut page, _) = rig.open("/api/events");
    rig.status();
    // A dance ball's script asks for permission to trigger animations.
    let (ball, script) = (Uuid::from_bytes([0xBA; 16]), Uuid::from_bytes([0xB5; 16]));
    hear(
        &mut rig.bot,
        SessionEvent::PermissionRequest {
            object: ball,
            item: script,
            object_name: "Dance Ball".into(),
            owner_name: "Jane Doe".into(),
            permissions: 0x10,
            experience: None,
        },
    );
    hear(
        &mut rig.bot,
        SessionEvent::ObjectOwner {
            object: ball,
            owner: jane(),
            group: Uuid::nil(),
            name: None,
        },
    );
    assert!(rig.calls().contains(&Call::Grant(ball, script, 0x10)));
    // The page is told of the requests once, when the request has been
    // accepted, and what it then asks for lists nothing.
    rig.status();
    rig.heard(Channel::Chat, from_jane("say", "after"));
    assert_eq!(page.event(), "event: requests\ndata: -\n");
    assert_eq!(page.chat(), "after");
    assert_eq!(rig.send("/api/command", "perms\twaiting", true), "ok\n");
    // One the rules leave is listed when the page is told of it.
    let offer = SessionEvent::TeleportOffer {
        from: jane(),
        name: "Jane Doe".into(),
        lure: Uuid::from_bytes([1; 16]),
        text: String::new(),
    };
    hear(&mut rig.bot, offer);
    rig.status();
    assert_eq!(page.event(), "event: requests\ndata: -\n");
    // The request the rules accepted was request 1.
    let listed = rig.send("/api/command", "perms\twaiting", true);
    assert!(listed.starts_with("ok\t2\\t") && listed.contains("Jane Doe"), "{listed}");
}

#[test]
fn pages_get_transactions_while_web_may_pay() {
    let mut rig = Rig::with(paying(&[Interface::Ctl, Interface::Web]), true);
    rig.bot.start_payments(&txlog::ReadBack::default(), wall_clock());
    let (mut page, _) = rig.open("/api/events");
    // A payment made through the control socket.
    let (reply, answer) = mpsc::channel();
    let request = Request::decode(format!("pay\t25\tavatar\t{}", jane()).as_bytes()).unwrap();
    rig.bot.control(request, reply, Instant::now());
    let (id, names) = janes_names();
    rig.bot.names_resolved(vec![(id, names.clone())], Vec::new(), Instant::now());
    let own = rig.bot.agent();
    let info = udp::messages::TransactionInfo {
        kind: udp::messages::TRANSACTION_GIFT,
        source: own,
        source_group: false,
        dest: jane(),
        dest_group: false,
        amount: 25,
        item: String::new(),
    };
    hear(
        &mut rig.bot,
        SessionEvent::Money {
            transaction: Uuid::nil(),
            balance: 975,
            success: true,
            description: "You paid Jane Doe L$25.".into(),
            info: Some(info),
        },
    );
    assert!(matches!(answer.try_recv(), Ok(Response::Ok(_))));
    // Its names are known: it is recorded at once.
    rig.bot.service_messages();
    let event = page.event();
    assert!(event.starts_with("event: money\nid: "), "{event}");
    let data = event.lines().nth(2).unwrap().strip_prefix("data: ").unwrap();
    let fields: Vec<&str> = data.split('\t').collect();
    assert_eq!(fields.len(), 12);
    assert_eq!(
        fields[1..9],
        ["paid", "25", "975", "25", "5001", &jane().to_string(), "Jane Doe", "Janey"]
    );
    // The status the page gets has the money lines, and changed.
    rig.status();
    let status = page.event();
    assert!(
        status.starts_with("event: status\n") && status.contains("balance: L$975"),
        "{status}"
    );
}

#[test]
fn the_page_and_its_console_are_the_interface_web() {
    let mut rig = Rig::with(paying(&[Interface::Web]), true);
    assert!(rig.page("status").ends_with("balance: unknown\\nlimit: unlimited\n"));
    assert!(rig.console("status").ends_with("balance: unknown\\nlimit: unlimited\n"));
    assert!(!ok(&mut rig.bot, "status").contains("limit"), "the control socket is `ctl`");
    let mut ctl = Rig::with(paying(&[Interface::Ctl]), true);
    let refused = ctl.console(&format!("pay 10 avatar \"{}\"", jane()));
    assert!(refused.starts_with("error\t") && refused.contains("`web`"), "{refused}");
    assert_eq!(ctl.calls(), []);
}

#[test]
fn pages_get_no_transactions_while_web_may_not_pay() {
    let mut rig = Rig::with(paying(&[Interface::Ctl]), true);
    rig.bot.start_payments(&txlog::ReadBack::default(), wall_clock());
    let info = udp::messages::TransactionInfo {
        kind: udp::messages::TRANSACTION_GIFT,
        source: jane(),
        source_group: false,
        dest: rig.bot.agent(),
        dest_group: false,
        amount: 50,
        item: String::new(),
    };
    hear(
        &mut rig.bot,
        SessionEvent::Money {
            transaction: Uuid::nil(),
            balance: 1050,
            success: true,
            description: String::new(),
            info: Some(info),
        },
    );
    rig.bot.flush_messages();
    let (_, kept) = rig.open("/api/events");
    assert_eq!(kept, [] as [&str; 0]);
    assert!(!rig.bot.status(Interface::Web).contains("balance"));
}

#[test]
fn payees_may_be_the_pages_own_and_say_may_not() {
    let config = Config {
        payments: Some(russel_core::payments::PaymentsConfig {
            whitelist: Some(config::testing::entries(&["Jane Doe"])),
            ..unlimited(&[Interface::Web])
        }),
        ..full()
    };
    let mut rig = Rig::with(config, true);
    logged(&mut rig.bot);
    assert_eq!(rig.send("/api/command", "payees", true), "ok\t?\\tJane Doe\\twhitelist\n");
    assert_eq!(logged(&mut rig.bot), [] as [&str; 0]);
    let refused = body(&post_to(rig.address(), "/api/command", &["X-Rslbot-Own: 1"], "say\thello")).to_string();
    assert!(refused.contains("cannot be sent as the page's own"), "{refused}");
    assert!(rig.incoming.try_recv().is_err(), "say reached the bot");
}

#[test]
fn a_message_that_looks_like_a_command_is_shown_and_not_carried_out() {
    let mut rig = Rig::new(true);
    let (mut page, _) = rig.open("/api/events");
    rig.heard(Channel::Im, from_jane("im", "say hello"));
    let event = page.event();
    assert!(event.starts_with("event: im\n") && event.ends_with("\tsay hello\n"), "{event}");
    assert_eq!(rig.calls(), []);
}

#[test]
fn the_streams_end_when_the_bot_stops() {
    let mut rig = Rig::new(false);
    let (mut page, _) = rig.open("/api/events");
    assert!(matches!(rig.bot.handle(Event::Signal), Flow::Exit(EXIT_OK)));
    rig.bot.flush_messages();
    let started = Instant::now();
    rig.bot.stop_modules();
    assert_eq!(page.event(), "");
    assert!(started.elapsed() < Duration::from_secs(1), "{:?}", started.elapsed());
}

#[test]
fn no_web_table_nothing_kept() {
    let mut bot = bot(full());
    assert!(bot.module_count() == 0);
    let now = Instant::now();
    bot.names_resolved(vec![janes_names()], vec![], now);
    bot.record(Channel::Chat, from_jane("say", "hi"), now);
    bot.service_messages();
    bot.pass_changes();
    bot.turn_modules();
    assert!(bot.module_count() == 0);
    // With the table, the bot keeps what it records from the start.
    assert_eq!(Rig::new(false).bot.module_count(), 1);
}

#[test]
fn a_sleep_on_the_console_is_refused_at_once() {
    // Scenario "From the console of the page" of "Where sleep is taken".
    let mut rig = Rig::new(true);
    let started = Instant::now();
    let refused = Response::Error(commands::SLEEP_WHERE.to_string()).encode();
    assert_eq!(rig.console("sleep 5s"), refused);
    assert_eq!(rig.page("sleep\t5s"), refused);
    // The next line is carried out without delay.
    assert_eq!(rig.console("say hi"), "ok\n");
    assert_eq!(rig.calls(), [Call::Say(0, 1, "hi".into())]);
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_spawned_teleport_is_answered_spawned() {
    // A console line `spawn tp 128 128 25 Home`.
    let mut rig = Rig::new(true);
    assert_eq!(rig.console("spawn tp 128 128 25 Home"), "ok\tspawned\n");
    assert_eq!(rig.calls(), [Call::Teleport("Home".into(), [128.0, 128.0, 25.0])]);
    // The words of a message are one argument behind `spawn` too, and a
    // command answered at once has its own answer.
    assert_eq!(rig.console("spawn say hello there"), "ok\n");
    assert_eq!(rig.calls(), [Call::Say(0, 1, "hello there".into())]);
    rig.bot.commands_mut().arrived("Home");
}

#[test]
fn a_spawned_command_is_not_among_the_waiting() {
    // Scenario "Not among the waiting" of "What becomes of a spawned
    // command".
    let mut rig = Rig::new(true);
    let waiting: Vec<Receiver<String>> = (1..super::MAX_WAITING)
        .map(|_| rig.begin("/api/command", "im\tJane Doe\thi", false))
        .collect();
    rig.calls();
    assert_eq!(rig.page("spawn\ttp\t128\t128\t25\tHome"), "ok\tspawned\n");
    assert_eq!(rig.page("say\thi"), "ok\n");
    assert_eq!(
        rig.calls(),
        [Call::Teleport("Home".into(), [128.0, 128.0, 25.0]), Call::Say(0, 1, "hi".into())]
    );
    assert!(waiting.iter().all(|answer| answer.try_recv().is_err()));
}

#[test]
fn a_ding_reaches_the_open_pages_from_the_socket_and_the_console() {
    let dir = std::env::temp_dir().join(format!("rslbot-web-bot-ding-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("bell.wav"), b"RIFF bell").unwrap();
    let config = Config {
        sounds_dir: Some(dir.clone()),
        ..full()
    };
    let mut rig = Rig::with(config, false);
    let (mut page, _) = rig.open("/api/events");
    // From the control socket.
    assert_eq!(ok(&mut rig.bot, "ding\tbell.wav\tweb"), "dinged bell.wav: web");
    assert_eq!(page.event(), "event: ding\ndata: bell.wav\n");
    // From the console, as typed.
    assert_eq!(rig.console("ding bell.wav web"), "ok\tdinged bell.wav: web\n");
    assert_eq!(page.event(), "event: ding\ndata: bell.wav\n");
    // The page plays it from the bot.
    let sound = rig.server().get("/sounds/bell.wav", &[]);
    assert!(sound.starts_with("HTTP/1.1 200 OK\r\n") && body(&sound) == "RIFF bell", "{sound}");
    // A page opened afterwards gets neither.
    let (_later, kept) = rig.open("/api/events");
    assert!(!kept.iter().any(|text| text.contains("bell.wav")), "{kept:?}");
    // A refused ding reaches no page: the next event is the chat.
    assert!(refused(&mut rig.bot, "ding\tnope.wav\tweb").contains("`nope.wav`"));
    rig.heard(Channel::Chat, from_jane("say", "after"));
    assert_eq!(page.chat(), "after");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_handlers_ding_reaches_the_open_pages() {
    let dir = std::env::temp_dir().join(format!("rslbot-web-handler-ding-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("message-new-instant.ogg"), b"OggS im").unwrap();
    let config = Config {
        sounds_dir: Some(dir.clone()),
        ..full()
    };
    let mut rig = Rig::with(config, true);
    for line in [
        "handler imding event im:avatar",
        "handler imding action ding message-new-instant.ogg web",
        "handler imding enable",
    ] {
        assert!(rig.console(line).starts_with("ok\t"), "{line}");
    }
    let (mut page, _) = rig.open("/api/events");
    hear(&mut rig.bot, SessionEvent::InstantMessage(from_jane("im", "hi")));
    rig.status();
    assert_eq!(page.event(), "event: ding\ndata: message-new-instant.ogg\n");
    let log = commands::take_log();
    assert!(
        log.contains(&"handler imding: dinged message-new-instant.ogg: web".to_string()),
        "{log:?}"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

/// The fields of a console line with blocks open, as the page sends
/// them: the open lines and the new line.
fn body_fields(fields: &[&str]) -> String {
    control::line_of(fields).trim_end_matches('\n').to_string()
}

#[test]
fn a_body_is_written_on_the_console_one_line_at_a_time() {
    let mut rig = Rig::new(true);
    rig.console("handler test event im");
    logged(&mut rig.bot);
    // Scenario "The strip": the page is told that a block is open, with
    // the line that opened it, and the bot's `show` that found the
    // handler is not logged.
    assert_eq!(rig.console("handler test action"), "more\t1\t1\tbody\thandler test action\n");
    assert_eq!(rig.console("handler test action -"), "body\ttest\twhole\thandler\ttest\taction\n");
    assert_eq!(logged(&mut rig.bot), [] as [&str; 0]);
    // A NAME that is no handler: the error of `show`, and no strip.
    let missing = rig.console("handler other action");
    assert!(missing.starts_with("error\t") && missing.contains("`other`"), "{missing}");
    // Each line is checked by the web interface itself: nothing reaches
    // the bot. Scenario "A nested block on the page".
    let line = |rig: &Rig, fields: &[&str]| rig.unread("/api/console/body", &body_fields(fields));
    let opened = "handler test action";
    assert_eq!(
        line(&rig, &[opened, "say hello"]),
        "more\t1\t1\tbody\thandler test action\tsay hello\n"
    );
    assert_eq!(
        line(&rig, &[opened, "say hello", "handler timer1 action"]),
        "more\t2\t1\tbody\thandler test action\tsay hello\thandler timer1 action\n"
    );
    let taken = [opened, "say hello", "handler timer1 action", "say tick", "end"];
    assert!(line(&rig, &taken).starts_with("more\t1\t1\tbody\t"));
    // A comment is taken, and kept out of the body.
    assert!(line(&rig, &[opened, "# a comment"]).starts_with("more\t1\t1\tbody\t"));
    // Scenario "A wrong line".
    // A word that is no command: the bot is asked whether it has a sub
    // of that name, with nothing logged.
    let wrong = rig.send("/api/console/body", &body_fields(&[opened, "say hello", "sya hello"]), false);
    assert!(wrong.starts_with("refused\t") && wrong.contains("`sya`"), "{wrong}");
    let quote = line(&rig, &[opened, "say \"hello"]);
    assert!(quote.starts_with("refused\t") && quote.contains("double quotes"), "{quote}");
    let dash = line(&rig, &[opened, "handler t2 action -"]);
    assert!(dash.starts_with("refused\t") && dash.contains("whole body at once"), "{dash}");
    // Scenario "Set from the page": the closing line sets the action, and
    // the answer is the bot's, with no block left open.
    let mut closing: Vec<&str> = taken.to_vec();
    closing.push("end");
    let set = rig.send("/api/console/body", &body_fields(&closing), false);
    assert_eq!(
        set,
        "ran\t0\t0\twith\tok\thandler test: action: say hello; handler timer1 action; say tick; end action\n"
    );
    let shown = rig.console("handler test show");
    assert!(
        shown.ends_with("action:\\n  say hello\\n  handler timer1 action\\n    say tick\\n  end action\n"),
        "{shown}"
    );
    // An enabled handler: the bot refuses the body.
    rig.console("handler test enable");
    let refused = rig.send("/api/console/body", &body_fields(&[opened, "say hi", "end"]), false);
    assert!(
        refused.starts_with("ran\t0\t0\twith\terror\t") && refused.contains("handler test disable"),
        "{refused}"
    );
}

#[test]
fn a_sub_and_an_if_block_on_the_console() {
    // A sub written line by line, and called without `call`: scenario
    // "Without call" of `subroutines`.
    let mut rig = Rig::new(true);
    assert_eq!(
        rig.unread("/api/console", "sub greet who:Avatar"),
        "more\t1\t1\tbody\tsub greet who:Avatar\n"
    );
    let opened = "sub greet who:Avatar";
    assert_eq!(
        rig.unread("/api/console/body", &body_fields(&[opened, "im $params.who hello"])),
        "more\t1\t1\tbody\tsub greet who:Avatar\tim $params.who hello\n"
    );
    let wrong = rig.unread("/api/console/body", &body_fields(&[opened, "im $ev.sender hello"]));
    assert!(wrong.starts_with("refused\t") && wrong.contains("`$ev`"), "{wrong}");
    let set = rig.send(
        "/api/console/body",
        &body_fields(&[opened, "im $params.who hello", "end sub"]),
        false,
    );
    assert_eq!(set, "ran\t0\t0\twith\tok\tsub greet: defined, 1 command\n");
    let called = rig.console(&format!("greet {}", jane()));
    assert!(called.starts_with("ok\t"), "{called}");
    assert_eq!(rig.calls(), [Call::Im(jane(), "hello".to_string())]);
    // The whole body at once.
    assert_eq!(
        rig.unread("/api/console", "sub wave who:Avatar -"),
        "body\twave\twhole\tsub\twave\twho:Avatar\n"
    );
    // Scenario "Given up on the page" of `if-blocks`: the block is the
    // page's until it closes, and the page gives it up by itself.
    rig.console("global mode type string");
    rig.console("global mode set quiet");
    let opened = "if $globals.mode == quiet";
    assert_eq!(rig.unread("/api/console", opened), "more\t1\t1\tbody\tif $globals.mode == quiet\n");
    let wrong = rig.unread("/api/console/body", &body_fields(&[opened, "else", "else"]));
    assert!(wrong.starts_with("refused\t") && wrong.contains("`else`"), "{wrong}");
    assert_eq!(rig.console("say next"), "ok\n");
    rig.calls();
    let ran = rig.send("/api/console/body", &body_fields(&[opened, "say ready", "end if"]), false);
    assert_eq!(ran, "ran\t0\t0\twith\tok\t\n");
    assert_eq!(rig.calls(), [Call::Say(0, 1, "ready".into())]);
}

#[test]
fn a_for_block_on_the_console() {
    // A top-level `for` block, written and given up on the page as an
    // `if` block is, and its line in the help.
    let mut rig = Rig::new(true);
    rig.console("global crowd type list<string>");
    rig.console("global crowd add one two");
    let opened = "for word in $globals.crowd";
    assert_eq!(rig.unread("/api/console", opened), "more\t1\t1\tbody\tfor word in $globals.crowd\n");
    let wrong = rig.unread("/api/console/body", &body_fields(&[opened, "else"]));
    assert!(wrong.starts_with("refused\t") && wrong.contains("`else`"), "{wrong}");
    let local = rig.unread("/api/console/body", &body_fields(&[opened, "local n type int"]));
    assert_eq!(local, "more\t1\t1\tbody\tfor word in $globals.crowd\tlocal n type int\n");
    // Given up: the page sends nothing more, and the next line is a
    // command of its own.
    assert_eq!(rig.console("say next"), "ok\n");
    rig.calls();
    let ran = rig.send("/api/console/body", &body_fields(&[opened, "say $locals.word", "end for"]), false);
    assert_eq!(ran, "ran\t0\t0\twith\tok\t\n");
    assert_eq!(rig.calls(), [Call::Say(0, 1, "one".into()), Call::Say(0, 1, "two".into())]);
    // A `for` line without `in`, and a `local` with no block open.
    let wrong = rig.unread("/api/console", "for word $globals.crowd");
    assert!(wrong.starts_with("error\t") && wrong.contains("`for NAME in VALUE`"), "{wrong}");
    let local = rig.unread("/api/console", "local n type int");
    assert!(local.starts_with("error\t"), "{local}");
    assert!(rig.unread("/api/console", "help").contains("for TEXT"));
}

#[test]
fn a_with_block_on_the_console() {
    // Scenarios "A with block on the page" and "Closing on the page" of
    // `with-blocks`.
    let mut rig = Rig::new(true);
    rig.console("handler greet event im");
    rig.console("handler greet action say hi");
    assert_eq!(
        rig.unread("/api/console", "with handler greet"),
        "more\t1\t1\twith\twith handler greet\n"
    );
    let line = |rig: &mut Rig, fields: &[&str]| rig.send("/api/console/body", &body_fields(fields), false);
    assert_eq!(
        line(&mut rig, &["with handler greet", ". enable"]),
        "ran\t1\t1\twith\tok\thandler greet: enabled\twith handler greet\n"
    );
    assert_eq!(
        rig.unread("/api/console/body", &body_fields(&["with handler greet", "end with"])),
        "more\t0\t0\twith\n"
    );
    // A dotted line that opens a body under the with block, and the
    // line that closes it: the with block stays open.
    rig.console("handler greet disable");
    let opened = line(&mut rig, &["with handler greet", ". action"]);
    assert_eq!(opened, "more\t2\t2\tbody\twith handler greet\t. action\n");
    let set = line(&mut rig, &["with handler greet", ". action", "say hi", "end action"]);
    assert_eq!(set, "ran\t1\t1\twith\tok\thandler greet: action: say hi\twith handler greet\n");
    // Dots with no with block open, and a bare `with`.
    let dots = rig.unread("/api/console", ". enable");
    assert!(dots.starts_with("error\t") && dots.contains("no `with` block is open"), "{dots}");
    assert!(rig.unread("/api/console", "with").starts_with("error\t"));
}

#[test]
fn a_comment_on_the_console() {
    // Scenario "A comment" of `web-server`, and a line that is only a
    // comment, which is carried out as nothing.
    let mut rig = Rig::new(true);
    assert_eq!(rig.unread("/api/console", "# just a note"), "ok\n");
    rig.console("handler greet event im");
    let shown = rig.console("handler greet filter add $ev.text == hi # greetings");
    assert!(shown.starts_with("ok\t"), "{shown}");
    assert!(
        rig.console("handler greet show").contains("$ev.text == hi\\n"),
        "{}",
        rig.console("handler greet show")
    );
}

#[test]
fn a_whole_body_from_the_field_is_sent_as_a_command() {
    // Scenarios "Sent with the button" and "An error in the field": the
    // page sends the field as the one argument of `handler NAME action`.
    let mut rig = Rig::new(true);
    rig.console("handler test event im");
    let set = rig.page("handler\ttest\taction\tsay hello\\nsay again");
    assert_eq!(set, "ok\thandler test: action: say hello; say again\n");
    let refused = rig.page("handler\ttest\taction\tshutdown");
    assert!(
        refused.starts_with("error\t") && refused.contains("`shutdown` is no command for an action"),
        "{refused}"
    );
}

/// The next event of `page` that is neither the status nor a message.
fn not_status(page: &mut Stream) -> String {
    loop {
        let event = page.event();
        if !["event: status\n", "event: im\n"].iter().any(|kind| event.starts_with(kind)) {
            return event;
        }
    }
}

#[test]
fn the_pages_are_told_when_the_scripts_change() {
    let mut rig = Rig::new(true);
    for line in [
        "global last type string",
        "handler note event im:avatar",
        "handler note action global last set $ev.text",
        "handler note enable",
    ] {
        assert!(rig.console(line).starts_with("ok\t"), "{line}");
    }
    // The word the setting up held back comes at the end of its second.
    let until = Instant::now() + Duration::from_millis(1500);
    while rig.next(until.saturating_duration_since(Instant::now())) {}
    let (mut page, _) = rig.open("/api/events");
    // A second after that word the next one goes at once.
    thread::sleep(hub::SCRIPTS_EVERY);
    // Scenario "Changed from elsewhere": a change on the control socket.
    assert_eq!(ok(&mut rig.bot, "sub\ttwice\tsay one"), "sub twice: defined, 1 command");
    let changed = Instant::now();
    rig.status();
    assert_eq!(not_status(&mut page), "event: scripts\ndata: -\n");
    // Scenario "Written by an action", within the same second: the word
    // waits for the end of it, and comes then.
    rig.bot.names_resolved(vec![janes_names()], vec![], Instant::now());
    hear(&mut rig.bot, SessionEvent::InstantMessage(from_jane("im", "hi")));
    assert_eq!(ok(&mut rig.bot, "global\tlast\tshow"), "last\tstring\thi");
    rig.status();
    let until = Instant::now() + Duration::from_millis(1500);
    while rig.next(until.saturating_duration_since(Instant::now())) {}
    assert_eq!(not_status(&mut page), "event: scripts\ndata: -\n");
    let late = changed.elapsed();
    assert!(late >= hub::SCRIPTS_EVERY && late < hub::SCRIPTS_EVERY * 2, "{late:?}");
    // A read sends none: the next event is the chat.
    ok(&mut rig.bot, "global");
    rig.status();
    rig.heard(Channel::Chat, from_jane("say", "after"));
    let next = not_status(&mut page);
    assert!(next.starts_with("event: chat\n") && next.trim_end().ends_with("\tafter"), "{next}");
}

/// Sends a command made of `fields` as the page sends the reads of the
/// Scripts tab, marked as its own, and gives the text of the answer.
fn tab_read(rig: &mut Rig, fields: &[&str]) -> String {
    let answer = rig.send("/api/command", &body_fields(fields), true);
    match Response::decode(answer.trim_end_matches('\n')) {
        Ok(Response::Ok(text)) => text.unwrap_or_default(),
        other => panic!("{fields:?}: {other:?}"),
    }
}

/// The same as the operator's command, through the page, unmarked.
fn tab_change(rig: &mut Rig, fields: &[&str]) -> String {
    rig.send("/api/command", &body_fields(fields), false)
}

#[test]
fn the_lines_the_scripts_tab_parses() {
    let mut rig = Rig::new(true);
    let mut change = |fields: &[&str]| {
        let answer = tab_change(&mut rig, fields);
        assert!(answer.starts_with("ok\t"), "{fields:?}: {answer}");
    };
    change(&["global", "trusted", "type", "set<Avatar>"]);
    change(&["global", "trusted", "add", "Jane Doe"]);
    change(&["global", "greeting", "type", "string"]);
    change(&["handler", "greet", "event", "im:avatar"]);
    change(&["handler", "greet", "param", "message", "type", "string"]);
    change(&["handler", "greet", "param", "message", "set", "Away"]);
    change(&["handler", "greet", "param", "known", "type", "set<Avatar>"]);
    change(&["handler", "greet", "param", "known", "add", "Jane Doe", "John Roe"]);
    change(&["handler", "greet", "filter", "add", "$ev.offline", "==", "false"]);
    change(&["handler", "greet", "filter", "add", "$ev.text", "starts", "hi there"]);
    change(&["handler", "greet", "pause", "period", "10m"]);
    change(&["handler", "greet", "pause", "key", "$ev.sender"]);
    change(&[
        "handler",
        "greet",
        "action",
        "for av in $nearby.avatars\n  say hi\nend for\nim $ev.sender $params.message",
    ]);
    change(&["handler", "other", "event", "im"]);
    change(&[
        "sub",
        "wave",
        "who:Avatar",
        "if $params.who == $params.who\n  im $params.who hi\nelse\n  say no\nend if",
    ]);
    logged(&mut rig.bot);

    // The tab-separated listings: name, type, value or count.
    assert_eq!(
        tab_read(&mut rig, &["global"]),
        "trusted\tset<Avatar>\t1\ngreeting\tstring\t(no value)"
    );
    assert_eq!(
        tab_read(&mut rig, &["global", "trusted", "show"]),
        "trusted\tset<Avatar>\t1\njane doe"
    );
    assert_eq!(
        tab_read(&mut rig, &["handler", "list"]),
        "greet\tim:avatar\tdisabled\nother\tim\tdisabled"
    );
    assert_eq!(
        tab_read(&mut rig, &["handler", "greet", "param"]),
        "message\tstring\tAway\nknown\tset<Avatar>\t2"
    );
    assert_eq!(
        tab_read(&mut rig, &["handler", "greet", "param", "known", "show"]),
        "known\tset<Avatar>\t2\njane doe\njohn roe"
    );
    assert_eq!(tab_read(&mut rig, &["sub", "list"]), "wave who:Avatar");
    // The blocks of `show`: the state line, the numbered entries, the
    // pause line and the indented action.
    let shown = tab_read(&mut rig, &["handler", "greet", "show"]);
    let lines: Vec<&str> = shown.lines().collect();
    assert_eq!(lines[0], "handler greet: disabled");
    assert!(lines.contains(&"event: im:avatar"), "{shown}");
    assert!(lines.contains(&"  message (string) = Away"), "{shown}");
    assert!(lines.contains(&"  known (set<Avatar>) = jane doe, john roe"), "{shown}");
    assert!(lines.contains(&"  1. $ev.offline == false"), "{shown}");
    assert!(lines.contains(&"  2. $ev.text starts \"hi there\""), "{shown}");
    assert!(lines.contains(&"pause: 10m, key: $ev.sender, running: 0"), "{shown}");
    assert!(
        shown.ends_with("action:\n  for av in $nearby.avatars\n    say hi\n  end for\n  im $ev.sender $params.message"),
        "{shown}"
    );
    let empty = tab_read(&mut rig, &["handler", "other", "show"]);
    for line in [
        "parameters: none",
        "filter: none",
        "pause: 0, key: none, running: 0",
        "action: none",
    ] {
        assert!(empty.lines().any(|shown| shown == line), "{line}: {empty}");
    }
    let sub = tab_read(&mut rig, &["sub", "wave", "show"]);
    assert!(
        sub.starts_with("sub wave who:Avatar\n  if ") && sub.ends_with("\n  end if\nend sub"),
        "{sub}"
    );
    // Scenario "A read of the Scripts tab": none of it is logged.
    assert_eq!(logged(&mut rig.bot), [] as [&str; 0]);

    // Scenario "A change of a script marked as the page's own".
    let refused = rig.send("/api/command", &body_fields(&["global", "trusted", "add", "John Roe"]), true);
    assert!(refused.contains("cannot be sent as the page's own"), "{refused}");
    // An element is removed as `show` gives it.
    assert!(tab_change(&mut rig, &["global", "trusted", "remove", "jane doe"]).starts_with("ok\t"));
    assert_eq!(tab_read(&mut rig, &["global", "trusted", "show"]), "trusted\tset<Avatar>\t0");
}

#[test]
fn a_give_from_the_page_and_the_console_reaches_the_bot_as_typed() {
    use russel_protocol::inventory;
    let rules = inventory::Item {
        id: Uuid::from_bytes([0x5A; 16]),
        name: "Rules".to_string(),
        asset_type: inventory::ASSET_NOTECARD,
        owner_mask: Some(0x7FFF_FFFF),
        ..inventory::Item::default()
    };
    let mut rig = Rig::new(true);
    logged(&mut rig.bot);
    for (path, line) in [
        ("/api/command", format!("give\t{}\t{}", jane(), rules.id)),
        ("/api/console", format!("give {} \"Notecards/Rules\"", jane())),
    ] {
        let answer = rig.begin(path, &line, false);
        let jobs = std::mem::take(&mut rig.bot.grid_mut().jobs);
        let [(id, _, _)] = jobs[..] else {
            panic!("one inventory job, got {jobs:?}")
        };
        inventory_answered(&mut rig.bot, id, Ok(inventory::Outcome::Found(rules.clone())));
        rig.status();
        assert_eq!(
            answer.recv_timeout(Duration::from_secs(5)).unwrap(),
            format!("ok\tgave \"Rules\" <{}> to {}\n", rules.id, jane())
        );
        assert_eq!(rig.calls(), [Call::Give(jane(), rules.clone())]);
    }
    // Not the page's own: refused before it reaches the bot.
    let line = format!("give\t{}\t{}", jane(), rules.id);
    let refused = body(&post_to(rig.address(), "/api/command", &["X-Rslbot-Own: 1"], &line)).to_string();
    assert!(refused.contains("cannot be sent as the page's own"), "{refused}");
    assert!(rig.incoming.try_recv().is_err(), "give reached the bot");
}
