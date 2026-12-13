//! The gateway and the bot together: a bot with a gateway whose server
//! is a stand-in, driven as the main loop drives it.

use super::conn::tests::{Fake, SECRET};
use super::gateway::Gateway;
use super::stanza::escape_text;
use super::XmppConfig;
use russel_core::bot::testing::*;
use russel_core::bot::{Bot, Flow, EXIT_OK};
use russel_core::commands::testing::{Call, FakeGrid};
use russel_core::config::testing::{full, unlimited};
use russel_core::config::Config;
use russel_core::config::Secret;
use russel_core::control::Response;
use russel_core::event::Event;
use russel_core::module::Port;
use russel_core::msglog::{Channel, Logs};
use russel_core::payments::Interface;
use russel_core::{commands, config, rlv};
use russel_protocol::session::{self, SessionEvent};
use russel_protocol::{names, udp};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use uuid::Uuid;

const OWNER: &str = "owner@rig.test";
const DOMAIN: &str = "bot.rig.test";
const CONTROL: &str = "$control@bot.rig.test";
const DIALOGS: &str = "$dialogs@bot.rig.test";

fn jane() -> Uuid {
    Uuid::from_bytes([0x1a; 16])
}

fn collar() -> Uuid {
    Uuid::from_bytes([0xc0; 16])
}

fn janes_names() -> (Uuid, names::Names) {
    let names = names::Names {
        legacy: "Jane Doe".into(),
        display: "Janey".into(),
    };
    (jane(), names)
}

/// The `[xmpp]` table of a gateway whose server is at `server`.
fn table(server: String) -> XmppConfig {
    XmppConfig {
        component: DOMAIN.into(),
        server,
        secret: Secret::new(SECRET),
        owners: vec![OWNER.into()],
    }
}

/// A bot with a gateway whose server is `fake`, and on a simulator
/// that takes everything when `grid`.
struct Rig {
    bot: Bot,
    incoming: Receiver<Event>,
    fake: Fake,
}

impl Rig {
    fn new(grid: bool) -> Rig {
        Rig::with(full(), grid)
    }

    /// The same with this config.
    fn with(config: Config, grid: bool) -> Rig {
        Rig::owned_by(config, grid, &[OWNER])
    }

    /// The same with these owners.
    fn owned_by(config: Config, grid: bool, owners: &[&str]) -> Rig {
        let fake = Fake::new();
        let (events, incoming) = mpsc::channel();
        let port = Port::new(events.clone(), Interface::Xmpp);
        let table = XmppConfig {
            owners: owners.iter().map(|owner| owner.to_string()).collect(),
            ..table(fake.address())
        };
        let gateway = Gateway::new(&table, port, crate::gateway::testing::checks());
        let handlers = russel_handlers::all(&config);
        let mut bot = Bot::new(config, Logs::none(), events, vec![Box::new(gateway)], handlers);
        bot.start_modules();
        if grid {
            bot.set_grid(FakeGrid::default());
        }
        Rig { bot, incoming, fake }
    }

    fn connected(grid: bool) -> Rig {
        Rig::connected_with(full(), grid)
    }

    fn connected_with(config: Config, grid: bool) -> Rig {
        let mut rig = Rig::with(config, grid);
        rig.connect();
        // The last of the four addresses whose presence is sent.
        rig.fake.expect(&format!("from='$objects@{DOMAIN}' to='{OWNER}'/>"));
        rig
    }

    fn connect(&mut self) {
        self.fake.accept();
        assert!(matches!(self.next(), Flow::Continue));
    }

    /// Handles the next event, as the main loop does.
    fn next(&mut self) -> Flow {
        let event = self.incoming.recv_timeout(Duration::from_secs(5)).expect("an event");
        let flow = self.bot.handle(event);
        self.bot.service_messages();
        self.bot.pass_changes();
        self.bot.turn_modules();
        flow
    }

    fn from(&mut self, from: &str, to: &str, body: &str) -> Flow {
        self.fake.send(&format!(
            "<message type='chat' from='{from}' to='{to}' id='m1'><body>{}</body></message>",
            escape_text(body)
        ));
        self.next()
    }

    fn owner_sends(&mut self, to: &str, body: &str) -> Flow {
        self.from(&format!("{OWNER}/phone"), to, body)
    }

    fn calls(&mut self) -> Vec<Call> {
        std::mem::take(&mut self.bot.grid_mut().calls)
    }

    /// The name lookup the last command started.
    fn lookup(&mut self) -> Uuid {
        match &self.calls()[..] {
            [Call::Find(query, _)] => *query,
            other => panic!("expected a lookup, got {other:?}"),
        }
    }

    /// Records a message whose names are known, as the session
    /// hands it over.
    fn heard(&mut self, channel: Channel, message: session::Message, names: Vec<(Uuid, names::Names)>) {
        let now = Instant::now();
        self.bot.names_resolved(names, vec![], now);
        self.bot.record(channel, message, now);
        self.bot.service_messages();
    }

    /// What the session reports, and what the main loop then
    /// passes on.
    fn hear(&mut self, event: SessionEvent) {
        hear(&mut self.bot, event);
        self.bot.service_messages();
        self.bot.pass_changes();
        self.bot.turn_modules();
    }

    /// A command from the control socket.
    fn ctl(&mut self, line: &str) -> Response {
        let response = command(&mut self.bot, line);
        self.bot.pass_changes();
        self.bot.turn_modules();
        response
    }

    /// The body of the next message, which comes from `from` and
    /// goes to `to`.
    fn body(&mut self, from: &str, to: &str) -> String {
        let message = self.fake.expect("</message>");
        assert!(
            message.starts_with(&format!("<message type='chat' from='{from}' to='{to}'>")),
            "{message}"
        );
        let body = message.split_once("<body>").unwrap().1.split_once("</body>").unwrap().0;
        body.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&amp;", "&")
    }

    fn quiet(&mut self) -> String {
        self.fake.rest(Duration::from_millis(150))
    }
}

fn message(kind: &str, source: session::Source, text: &str) -> session::Message {
    session::Message {
        kind: kind.into(),
        source,
        sent_at: None,
        text: text.into(),
    }
}

fn from_jane(kind: &str, text: &str) -> session::Message {
    message(
        kind,
        session::Source::Avatar {
            id: jane(),
            name: "Jane Doe".into(),
        },
        text,
    )
}

#[test]
fn on_connect_presence_comes_first_then_what_waited_then_live_messages() {
    let mut rig = Rig::new(false);
    // Recorded before the server accepted the component.
    rig.heard(Channel::Chat, from_jane("say", "early"), vec![janes_names()]);
    rig.connect();
    rig.heard(Channel::Chat, from_jane("say", "live"), vec![janes_names()]);
    let written = rig.fake.expect("<body>Janey (Jane Doe): live</body></message>");
    let domain = written.find(&format!(
        "<presence from='{CONTROL}' to='{OWNER}'><show>away</show><status>not in a region</status></presence>"
    ));
    let local = written.find(&format!("<presence type='unavailable' from='$local@{DOMAIN}' to='{OWNER}'/>"));
    let early = written.find("<body>Janey (Jane Doe): early</body><delay xmlns='urn:xmpp:delay'");
    let live = written.find(&format!(
        "<message type='chat' from='$local@{DOMAIN}' to='{OWNER}'><body>Janey (Jane Doe): live</body></message>"
    ));
    assert!(
        domain.is_some() && local.is_some() && early.is_some() && live.is_some(),
        "{written}"
    );
    assert!(domain < local && local < early && early < live, "{written}");
}

#[test]
fn strangers_are_refused_and_discovery_and_ping_answer_anyone() {
    let mut rig = Rig::connected(true);
    let stranger = "someone@elsewhere.org/x";
    assert!(matches!(rig.from(stranger, &format!("jane.doe@{DOMAIN}"), "hello"), Flow::Continue));
    let error = rig.fake.expect("</message>");
    assert!(
        error.contains("type='error'") && error.contains("<forbidden ") && error.contains(&format!("to='{stranger}'")),
        "{error}"
    );
    assert!(matches!(rig.from(stranger, CONTROL, "shutdown"), Flow::Continue));
    assert!(rig.fake.expect("</message>").contains("<forbidden "));
    assert!(!rig.bot.is_stopping());
    // Stranger answers a dialog.
    ok(&mut rig.bot, "xmpp\tenable\tdialogs");
    rig.hear(SessionEvent::Dialog(russel_core::dialogs::testing::menu(-7700, &["Yes", "No"])));
    rig.fake.expect("</message>");
    assert!(matches!(rig.from(stranger, DIALOGS, "1"), Flow::Continue));
    assert!(rig.fake.expect("</message>").contains("<forbidden "));
    assert!(ok(&mut rig.bot, "dialog\tlist").starts_with("1\twaiting\t"));
    assert_eq!(rig.calls(), []);

    rig.fake
        .send(&format!("<presence type='subscribe' from='someone@elsewhere.org' to='{DOMAIN}'/>"));
    rig.next();
    assert_eq!(
        rig.fake.expect("/>"),
        format!("<presence type='unsubscribed' from='{DOMAIN}' to='someone@elsewhere.org'/>")
    );

    rig.fake.send(&format!(
        "<iq type='get' id='d1' from='{stranger}' to='{DOMAIN}'><query xmlns='http://jabber.org/protocol/disco#info'/></iq>"
    ));
    rig.next();
    let disco = rig.fake.expect("</iq>");
    assert!(
        disco.contains("type='result'") && disco.contains("category='gateway'") && disco.contains("urn:xmpp:ping"),
        "{disco}"
    );
    rig.fake.send(&format!(
        "<iq type='get' id='p1' from='{stranger}' to='$local@{DOMAIN}'><ping xmlns='urn:xmpp:ping'/></iq>"
    ));
    rig.next();
    assert_eq!(
        rig.fake.expect("/>"),
        format!("<iq type='result' from='$local@{DOMAIN}' to='{stranger}' id='p1'/>")
    );
    rig.fake.send(&format!(
        "<iq type='get' id='v1' from='{OWNER}/phone' to='jane.doe@{DOMAIN}'><vCard xmlns='vcard-temp'/></iq>"
    ));
    rig.next();
    assert!(rig.fake.expect("</iq>").contains("<service-unavailable "));
    // Error stanzas are never answered.
    rig.fake.send(&format!(
        "<message type='error' from='{stranger}' to='{DOMAIN}'><error type='cancel'/></message>"
    ));
    rig.next();
    assert_eq!(rig.quiet(), "");
}

/// The body of the next message from the control contact.
fn answer(rig: &mut Rig) -> String {
    rig.body(CONTROL, &format!("{OWNER}/phone"))
}

#[test]
fn the_control_contact_is_the_interface_xmpp() {
    for (perms, shown) in [(Interface::Xmpp, true), (Interface::Ctl, false)] {
        let config = Config {
            payments: Some(unlimited(&[perms])),
            ..full()
        };
        let mut rig = Rig::connected_with(config, true);
        rig.owner_sends(CONTROL, "status");
        let status = answer(&mut rig);
        assert_eq!(status.ends_with("balance: unknown\nlimit: unlimited"), shown, "{perms}: {status}");
        rig.owner_sends(CONTROL, &format!("pay 10 avatar {}", jane()));
        if shown {
            assert_eq!(rig.calls(), []);
            let (id, names) = janes_names();
            rig.bot.names_resolved(vec![(id, names)], Vec::new(), Instant::now());
            assert_eq!(rig.calls(), [Call::Pay(jane(), 10, udp::messages::TRANSACTION_GIFT, String::new())]);
        } else {
            assert!(answer(&mut rig).contains("`xmpp`"));
        }
    }
}

#[test]
fn commands_are_answered_as_the_control_socket_answers_them() {
    let mut rig = Rig::connected(false);
    rig.owner_sends(CONTROL, "status");
    assert_eq!(answer(&mut rig), rig.bot.status(Interface::Xmpp));
    rig.owner_sends(CONTROL, "sit ground");
    let reason = refused(&mut rig.bot, "sit\tground");
    assert_eq!(answer(&mut rig), format!("error: {reason}"));
    rig.owner_sends(CONTROL, "im \"Jane Doe hi");
    let unclosed = answer(&mut rig);
    assert!(unclosed.starts_with("error: ") && unclosed.contains("quote"), "{unclosed}");
    rig.owner_sends(CONTROL, "dance");
    assert!(answer(&mut rig).starts_with("error: "));
    rig.owner_sends(CONTROL, "");
    assert!(answer(&mut rig).contains("help"));
    rig.owner_sends(CONTROL, "help");
    assert!(answer(&mut rig).contains("\nim AVATAR MESSAGE...\n"));
    rig.owner_sends(CONTROL, &"x".repeat(8193));
    assert!(answer(&mut rig).contains("8192"));
    rig.owner_sends(CONTROL, "autoreply message back soon");
    assert_eq!(answer(&mut rig), "autoreply: on, message: back soon");
    rig.owner_sends(CONTROL, "autoreply off");
    assert_eq!(answer(&mut rig), "autoreply: off");
    // The handler behind it, and one of the owner's own.
    rig.owner_sends(CONTROL, "handler list");
    assert_eq!(
        answer(&mut rig),
        "autoreply\tim:avatar\tdisabled\nautoreply:pause\tsent:im\tenabled, and not acting while `autoreply` is disabled"
    );
    rig.owner_sends(CONTROL, "handler greet event im:avatar");
    assert_eq!(answer(&mut rig), "handler greet: made, disabled, for im:avatar");
    rig.owner_sends(CONTROL, "handler greet action im $ev.sender \"good day\"");
    assert_eq!(answer(&mut rig), "handler greet: action: im $ev.sender \"good day\"");
    rig.owner_sends(CONTROL, "handler greet enable");
    assert_eq!(answer(&mut rig), "handler greet: enabled");
    rig.owner_sends(CONTROL, "handler greet disable");
    assert_eq!(answer(&mut rig), "handler greet: disabled");
    rig.owner_sends(CONTROL, "handler greet start");
    assert!(answer(&mut rig).starts_with("error: `handler` takes `list`"));
}

/// What `rslbot ctl` prints for these arguments, as the control
/// contact writes it, from a bot of its own put together as the rig's.
fn by_ctl(twin: &mut Bot, args: &[&str]) -> String {
    match command(twin, &args.join("\t")) {
        Response::Ok(None) => "ok".into(),
        Response::Ok(Some(text)) => text,
        Response::Error(reason) => format!("error: {reason}"),
    }
}

#[test]
fn a_value_in_braces_is_one_argument_of_the_control_contact() {
    let mut rig = Rig::connected(false);
    let mut twin = bot_with(full(), russel_handlers::all(&full()));
    rig.owner_sends(CONTROL, "handler morning event timer");
    assert_eq!(answer(&mut rig), by_ctl(&mut twin, &["handler", "morning", "event", "timer"]));
    // `rslbot ctl handler morning filter add '${ev.time.zone( "UTC" ).hour}' == 8`
    rig.owner_sends(CONTROL, "handler morning filter add ${ev.time.zone( \"UTC\" ).hour} == 8");
    let ctl = by_ctl(
        &mut twin,
        &["handler", "morning", "filter", "add", "${ev.time.zone( \"UTC\" ).hour}", "==", "8"],
    );
    assert!(!ctl.starts_with("error"), "{ctl}");
    assert_eq!(answer(&mut rig), ctl);
    rig.owner_sends(CONTROL, "handler morning show");
    let shown = answer(&mut rig);
    assert!(shown.contains("\n  1. $ev.time.zone(UTC).hour == 8\n"), "{shown}");
    assert_eq!(shown, by_ctl(&mut twin, &["handler", "morning", "show"]));
}

#[test]
fn a_template_is_one_argument_of_the_control_contact() {
    // Scenario "A template" of "Control contact".
    let mut rig = Rig::connected(false);
    let mut twin = bot_with(full(), russel_handlers::all(&full()));
    rig.owner_sends(CONTROL, "handler greet event im:avatar");
    assert_eq!(answer(&mut rig), by_ctl(&mut twin, &["handler", "greet", "event", "im:avatar"]));
    // `rslbot ctl handler greet action im '$ev.sender' '$"Hello,  ${ev.sender.name}!"'`
    rig.owner_sends(CONTROL, "handler greet action im $ev.sender $\"Hello,  ${ev.sender.name}!\"");
    let ctl = by_ctl(
        &mut twin,
        &["handler", "greet", "action", "im", "$ev.sender", "$\"Hello,  ${ev.sender.name}!\""],
    );
    assert!(!ctl.starts_with("error"), "{ctl}");
    assert_eq!(answer(&mut rig), ctl);
    rig.owner_sends(CONTROL, "handler greet show");
    let shown = answer(&mut rig);
    assert!(shown.contains("Hello,  ${ev.sender.name}!"), "{shown}");
    assert_eq!(shown, by_ctl(&mut twin, &["handler", "greet", "show"]));
}

#[test]
fn templates_are_shown_to_the_control_contact_as_they_read() {
    let mut rig = Rig::connected(false);
    let mut twin = bot_with(full(), russel_handlers::all(&full()));
    let lines: [(&str, &[&str]); 4] = [
        ("handler greet event im:avatar", &["handler", "greet", "event", "im:avatar"]),
        (
            "handler greet param message_template type string",
            &["handler", "greet", "param", "message_template", "type", "string"],
        ),
        (
            "handler greet action im ${ev.sender} ${\"Hi,  ${ev.sender.name}!\"}",
            &["handler", "greet", "action", "im", "${ev.sender}", "${\"Hi,  ${ev.sender.name}!\"}"],
        ),
        ("handler greet show", &["handler", "greet", "show"]),
    ];
    for (body, args) in lines {
        rig.owner_sends(CONTROL, body);
        assert_eq!(answer(&mut rig), by_ctl(&mut twin, args), "{body}");
    }
    // The template in braces is shown as `$"TEXT"`, and the line that
    // sets the action is taken in that form too.
    rig.owner_sends(CONTROL, "handler greet show");
    let shown = answer(&mut rig);
    assert!(shown.ends_with("action:\n  im $ev.sender $\"Hi,  ${ev.sender.name}!\""), "{shown}");
    rig.owner_sends(CONTROL, "handler greet action im $ev.sender $\"Hi,  ${ev.sender.name}!\"");
    assert!(!answer(&mut rig).starts_with("error"));
    rig.owner_sends(CONTROL, "handler greet show");
    assert_eq!(answer(&mut rig), shown);
    // A kept template is shown as `$$params.NAME`.
    rig.owner_sends(CONTROL, "handler greet action im $ev.sender ${$params.message_template}");
    assert!(!answer(&mut rig).starts_with("error"));
    rig.owner_sends(CONTROL, "handler greet show");
    let shown = answer(&mut rig);
    assert!(shown.ends_with("action:\n  im $ev.sender $$params.message_template"), "{shown}");
}

#[test]
fn a_search_is_shown_in_braces_to_the_control_contact() {
    let mut rig = Rig::connected(false);
    let mut twin = bot_with(full(), russel_handlers::all(&full()));
    rig.owner_sends(CONTROL, "handler fetch event im:avatar");
    assert_eq!(answer(&mut rig), by_ctl(&mut twin, &["handler", "fetch", "event", "im:avatar"]));
    // `rslbot ctl handler fetch filter add '${nearby.avatars.find( "name",$ev.text )}' is not null`
    rig.owner_sends(
        CONTROL,
        "handler fetch filter add ${nearby.avatars.find( \"name\",$ev.text )} is not null",
    );
    let ctl = by_ctl(
        &mut twin,
        &[
            "handler",
            "fetch",
            "filter",
            "add",
            "${nearby.avatars.find( \"name\",$ev.text )}",
            "is",
            "not",
            "null",
        ],
    );
    assert!(!ctl.starts_with("error"), "{ctl}");
    assert_eq!(answer(&mut rig), ctl);
    rig.owner_sends(CONTROL, "handler fetch show");
    let shown = answer(&mut rig);
    assert!(
        shown.contains("\n  1. ${nearby.avatars.find(name, $ev.text)} is not null\n"),
        "{shown}"
    );
    assert_eq!(shown, by_ctl(&mut twin, &["handler", "fetch", "show"]));
    // As it is shown, it reads again as the same test.
    rig.owner_sends(
        CONTROL,
        "handler fetch filter add ${nearby.avatars.find(name, $ev.text)} is not null",
    );
    assert!(!answer(&mut rig).starts_with("error"));
    rig.owner_sends(CONTROL, "handler fetch show");
    let again = answer(&mut rig);
    assert!(
        again.contains("\n  2. ${nearby.avatars.find(name, $ev.text)} is not null\n"),
        "{again}"
    );
}

#[test]
fn a_scan_is_shown_in_braces_to_the_control_contact() {
    let mut rig = Rig::connected(false);
    let mut twin = bot_with(full(), russel_handlers::all(&full()));
    rig.owner_sends(CONTROL, "handler radio event im:avatar");
    assert_eq!(answer(&mut rig), by_ctl(&mut twin, &["handler", "radio", "event", "im:avatar"]));
    // `rslbot ctl handler radio action touch '${nearby.objects.scan( "64" ).find(name, "Radio box")}'`
    rig.owner_sends(
        CONTROL,
        "handler radio action touch ${nearby.objects.scan( \"64\" ).find(name, \"Radio box\")}",
    );
    let ctl = by_ctl(
        &mut twin,
        &[
            "handler",
            "radio",
            "action",
            "touch",
            "${nearby.objects.scan( \"64\" ).find(name, \"Radio box\")}",
        ],
    );
    assert!(!ctl.starts_with("error"), "{ctl}");
    assert_eq!(answer(&mut rig), ctl);
    rig.owner_sends(CONTROL, "handler radio filter add $nearby.objects is not empty");
    let ctl = by_ctl(
        &mut twin,
        &["handler", "radio", "filter", "add", "$nearby.objects", "is", "not", "empty"],
    );
    assert!(!ctl.starts_with("error"), "{ctl}");
    assert_eq!(answer(&mut rig), ctl);
    rig.owner_sends(CONTROL, "handler radio show");
    let shown = answer(&mut rig);
    assert!(
        shown.contains("touch ${nearby.objects.scan(64).find(name, \"Radio box\")}"),
        "{shown}"
    );
    assert!(shown.contains("\n  1. $nearby.objects is not empty\n"), "{shown}");
    assert_eq!(shown, by_ctl(&mut twin, &["handler", "radio", "show"]));
}

#[test]
fn a_lookup_and_a_cast_are_shown_as_written_to_the_control_contact() {
    let mut rig = Rig::connected(false);
    let mut twin = bot_with(full(), russel_handlers::all(&full()));
    rig.owner_sends(CONTROL, "handler relay event im:avatar");
    assert_eq!(answer(&mut rig), by_ctl(&mut twin, &["handler", "relay", "event", "im:avatar"]));
    rig.owner_sends(
        CONTROL,
        "handler relay filter add ${grid.avatars.by_name( $ev.text ).quick()} is null",
    );
    let ctl = by_ctl(
        &mut twin,
        &[
            "handler",
            "relay",
            "filter",
            "add",
            "${grid.avatars.by_name( $ev.text ).quick()}",
            "is",
            "null",
        ],
    );
    assert!(!ctl.starts_with("error"), "{ctl}");
    assert_eq!(answer(&mut rig), ctl);
    rig.owner_sends(CONTROL, "handler relay action im $ev.text.into<Avatar>() \"you were asked for\"");
    let ctl = by_ctl(
        &mut twin,
        &["handler", "relay", "action", "im", "$ev.text.into<Avatar>()", "you were asked for"],
    );
    assert!(!ctl.starts_with("error"), "{ctl}");
    assert_eq!(answer(&mut rig), ctl);
    rig.owner_sends(CONTROL, "handler relay show");
    let shown = answer(&mut rig);
    assert!(
        shown.contains("\n  1. ${grid.avatars.by_name($ev.text).quick()} is null\n"),
        "{shown}"
    );
    assert!(shown.contains("im $ev.text.into<Avatar>() "), "{shown}");
    assert_eq!(shown, by_ctl(&mut twin, &["handler", "relay", "show"]));
    // As it is shown, it reads again as the same test.
    rig.owner_sends(
        CONTROL,
        "handler relay filter add ${grid.avatars.by_name($ev.text).quick()} is null",
    );
    assert!(!answer(&mut rig).starts_with("error"));
    rig.owner_sends(CONTROL, "handler relay show");
    let again = answer(&mut rig);
    assert!(
        again.contains("\n  2. ${grid.avatars.by_name($ev.text).quick()} is null\n"),
        "{again}"
    );
}

#[test]
fn a_lookup_of_a_group_and_a_cast_are_shown_as_written_to_the_control_contact() {
    let mut rig = Rig::connected(false);
    let mut twin = bot_with(full(), russel_handlers::all(&full()));
    rig.owner_sends(CONTROL, "handler club event request:group");
    assert_eq!(answer(&mut rig), by_ctl(&mut twin, &["handler", "club", "event", "request:group"]));
    rig.owner_sends(
        CONTROL,
        "handler club filter add $ev.group == ${grid.groups.by_name( \"Builders\" )}",
    );
    let ctl = by_ctl(
        &mut twin,
        &[
            "handler",
            "club",
            "filter",
            "add",
            "$ev.group",
            "==",
            "${grid.groups.by_name( \"Builders\" )}",
        ],
    );
    assert!(!ctl.starts_with("error"), "{ctl}");
    assert_eq!(answer(&mut rig), ctl);
    rig.owner_sends(CONTROL, "handler club filter add $ev.group.uuid.into<Group>() in $groups");
    let ctl = by_ctl(
        &mut twin,
        &["handler", "club", "filter", "add", "$ev.group.uuid.into<Group>()", "in", "$groups"],
    );
    assert!(!ctl.starts_with("error"), "{ctl}");
    assert_eq!(answer(&mut rig), ctl);
    rig.owner_sends(CONTROL, "handler club show");
    let shown = answer(&mut rig);
    assert!(
        shown.contains("\n  1. $ev.group == ${grid.groups.by_name(\"Builders\")}\n"),
        "{shown}"
    );
    assert!(shown.contains("\n  2. $ev.group.uuid.into<Group>() in $groups\n"), "{shown}");
    assert_eq!(shown, by_ctl(&mut twin, &["handler", "club", "show"]));
    // As it is shown, it reads again as the same test.
    rig.owner_sends(CONTROL, "handler club filter add $ev.group == ${grid.groups.by_name(\"Builders\")}");
    assert!(!answer(&mut rig).starts_with("error"));
    rig.owner_sends(CONTROL, "handler club show");
    let again = answer(&mut rig);
    assert!(
        again.contains("\n  3. $ev.group == ${grid.groups.by_name(\"Builders\")}\n"),
        "{again}"
    );
}

#[test]
fn a_lookup_of_an_object_and_a_cast_are_shown_as_written_to_the_control_contact() {
    let mut rig = Rig::connected(false);
    let mut twin = bot_with(full(), russel_handlers::all(&full()));
    rig.owner_sends(CONTROL, "handler radio event im:avatar");
    assert_eq!(answer(&mut rig), by_ctl(&mut twin, &["handler", "radio", "event", "im:avatar"]));
    rig.owner_sends(
        CONTROL,
        "handler radio action touch ${nearby.objects.scan( \"64\" ).by_name( \"Radio box\" )}",
    );
    let ctl = by_ctl(
        &mut twin,
        &[
            "handler",
            "radio",
            "action",
            "touch",
            "${nearby.objects.scan( \"64\" ).by_name( \"Radio box\" )}",
        ],
    );
    assert!(!ctl.starts_with("error"), "{ctl}");
    assert_eq!(answer(&mut rig), ctl);
    rig.owner_sends(CONTROL, "handler radio filter add $ev.text.into<Object>() is not null");
    let ctl = by_ctl(
        &mut twin,
        &["handler", "radio", "filter", "add", "$ev.text.into<Object>()", "is", "not", "null"],
    );
    assert!(!ctl.starts_with("error"), "{ctl}");
    assert_eq!(answer(&mut rig), ctl);
    rig.owner_sends(CONTROL, "handler radio show");
    let shown = answer(&mut rig);
    assert!(shown.contains("touch ${nearby.objects.scan(64).by_name(\"Radio box\")}"), "{shown}");
    assert!(shown.contains("\n  1. $ev.text.into<Object>() is not null\n"), "{shown}");
    assert_eq!(shown, by_ctl(&mut twin, &["handler", "radio", "show"]));
    // As it is shown, it reads again as the same action.
    rig.owner_sends(
        CONTROL,
        "handler radio action touch ${nearby.objects.scan(64).by_name(\"Radio box\")}",
    );
    assert!(!answer(&mut rig).starts_with("error"));
    rig.owner_sends(CONTROL, "handler radio show");
    assert_eq!(answer(&mut rig), shown);
}

#[test]
fn braces_that_are_not_closed_are_text_to_the_control_contact() {
    let mut rig = Rig::connected(true);
    rig.owner_sends(CONTROL, "say the price is ${5 or so");
    let answered = answer(&mut rig);
    assert_eq!(rig.calls(), [Call::Say(0, 1, "the price is ${5 or so".into())]);
    // `rslbot ctl say the price is '${5' or so`
    let got = send(&mut rig.bot, "say\tthe price is ${5 or so");
    rig.bot.pass_changes();
    rig.bot.turn_modules();
    let ctl = match got.try_recv() {
        Ok(Response::Ok(None)) => "ok".to_string(),
        other => panic!("expected the say carried out, got {other:?}"),
    };
    assert_eq!(answered, ctl);
    assert_eq!(rig.calls(), [Call::Say(0, 1, "the price is ${5 or so".into())]);
}

#[test]
fn the_global_command_is_answered_through_the_control_contact() {
    // Scenario "Through XMPP" of "Where the global command works": the
    // owner receives the variable's type and its elements.
    let mut rig = Rig::connected(false);
    rig.owner_sends(CONTROL, "global trusted type set<Avatar>");
    assert_eq!(answer(&mut rig), "global trusted: made, of the type set<Avatar>");
    rig.owner_sends(CONTROL, &format!("global trusted add \"Jane Doe\" {}", jane()));
    assert_eq!(answer(&mut rig), "global trusted: added 2 values; it holds 2 values");
    rig.owner_sends(CONTROL, "global trusted show");
    assert_eq!(answer(&mut rig), format!("trusted\tset<Avatar>\t2\njane doe\n{}", jane()));
    rig.owner_sends(CONTROL, "global");
    assert_eq!(answer(&mut rig), "trusted\tset<Avatar>\t2");
    // A form that is none is answered with the forms.
    rig.owner_sends(CONTROL, "global trusted append x");
    assert!(answer(&mut rig).starts_with("error: `global trusted` takes one of the forms"));
    rig.owner_sends(CONTROL, "global other show");
    assert!(answer(&mut rig).starts_with("error: there is no global `other`"));
    // The `list` command is gone, and says where its lists went.
    rig.owner_sends(CONTROL, "list trusted show");
    assert!(answer(&mut rig).starts_with("error: there is no `list` command"));
}

#[test]
fn owners_messages_become_commands_ims_and_chat() {
    let mut rig = Rig::connected(true);
    // Autoreply is on: an instant message on command starts a pause.
    ok(&mut rig.bot, "autoreply\tmessage\tAway");
    // Name with a space: the answer comes once the name is found.
    rig.owner_sends(CONTROL, "im \"Jane Doe\" see you later");
    let query = rig.lookup();
    rig.bot.avatars_found(query, &[(jane(), "Jane Doe".into())], Instant::now());
    assert_eq!(rig.calls(), [Call::Im(jane(), "see you later".into())]);
    rig.next();
    assert_eq!(answer(&mut rig), format!("sent to Jane Doe <{}>", jane()));
    // Jane is in her autoreply pause now: her answer gets none.
    let message = session::Message {
        kind: "im".to_string(),
        source: session::Source::Avatar {
            id: jane(),
            name: "Jane Doe".to_string(),
        },
        sent_at: None,
        text: "ok".to_string(),
    };
    assert!(matches!(
        rig.bot.apply(SessionEvent::InstantMessage(message), Instant::now()),
        Flow::Continue
    ));
    assert!(!rig.calls().iter().any(|call| matches!(call, Call::AutoIm(..))));
    // The sent IM is recorded, and not passed to the owners.
    rig.bot.names_resolved(vec![janes_names()], vec![], Instant::now());
    rig.bot.service_messages();
    assert_eq!(rig.quiet(), "");

    // Reply to an avatar: the address stands for the UUID now.
    rig.owner_sends(&format!("jane.doe@{DOMAIN}"), "see you");
    assert_eq!(rig.calls(), [Call::Im(jane(), "see you".into())]);
    assert_eq!(rig.quiet(), "");

    // Unknown name.
    rig.owner_sends(&format!("no.body@{DOMAIN}"), "hi");
    let query = rig.lookup();
    rig.bot.avatars_found(query, &[], Instant::now());
    rig.next();
    let error = rig.fake.expect("</message>");
    assert!(
        error.contains("type='error'") && error.contains("<item-not-found ") && error.contains("no.body"),
        "{error}"
    );
    assert!(
        error.contains(&format!("from='no.body@{DOMAIN}' to='{OWNER}/phone' id='m1'")),
        "{error}"
    );
    assert_eq!(rig.calls(), []);

    // Reply to an object.
    rig.owner_sends(&format!("obj${}@{DOMAIN}", collar()), "hi");
    assert!(rig.fake.expect("</message>").contains("<feature-not-implemented "));
    assert_eq!(rig.calls(), []);

    // Typing notification.
    rig.fake.send(&format!(
        "<message type='chat' from='{OWNER}/phone' to='jane.doe@{DOMAIN}'><composing xmlns='http://jabber.org/protocol/chatstates'/></message>"
    ));
    rig.next();
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.quiet(), "");

    // Owner speaks in local chat, with the chat-bar forms.
    rig.owner_sends(&format!("$local@{DOMAIN}"), "hello everyone");
    rig.owner_sends(&format!("$local@{DOMAIN}"), "/shout come here");
    rig.owner_sends(&format!("$local@{DOMAIN}"), "/7 open");
    assert_eq!(
        rig.calls(),
        [
            Call::Say(0, 1, "hello everyone".into()),
            Call::Say(0, 2, "come here".into()),
            Call::Say(7, 1, "open".into())
        ]
    );
    assert_eq!(rig.quiet(), "");

    // Too long.
    rig.owner_sends(&format!("$local@{DOMAIN}"), &"x".repeat(2000));
    assert!(rig.fake.expect("</message>").contains("<not-acceptable "));
    assert_eq!(rig.calls(), []);
}

#[test]
fn a_teleport_does_not_hold_back_other_contacts() {
    let mut rig = Rig::connected(true);
    rig.bot.names_resolved(vec![janes_names()], vec![], Instant::now());
    rig.heard(Channel::Im, from_jane("im", "hello"), vec![janes_names()]);
    rig.fake.expect("</message>");
    rig.owner_sends(CONTROL, "tp 128 128 25 Home");
    assert!(matches!(&rig.calls()[..], [Call::Teleport(region, _)] if region == "Home"));
    rig.owner_sends(&format!("jane.doe@{DOMAIN}"), "hi");
    assert_eq!(rig.calls(), [Call::Im(jane(), "hi".into())]);
    assert_eq!(rig.quiet(), "", "no answer to the teleport yet");
    rig.bot.commands_mut().arrived("Home");
    rig.next();
    assert!(answer(&mut rig).contains("Home"));
}

#[test]
fn a_seventeenth_waiting_command_is_answered_as_busy() {
    let mut rig = Rig::connected(true);
    for n in 0..16 {
        rig.owner_sends(CONTROL, &format!("im \"Name{n} Doe\" hi"));
        rig.lookup();
    }
    assert_eq!(rig.bot.module::<Gateway>().waiting(), 16);
    rig.owner_sends(CONTROL, "im \"Name16 Doe\" hi");
    assert!(answer(&mut rig).starts_with("error: the bot is busy"));
    assert_eq!(rig.calls(), []);
}

#[test]
fn instant_messages_and_chat_reach_the_owners() {
    let mut rig = Rig::connected(true);
    // IM from an avatar, with its display name as nickname.
    rig.heard(Channel::Im, from_jane("im", "hello"), vec![janes_names()]);
    assert_eq!(
        rig.fake.expect("</message>"),
        format!(
            "<message type='chat' from='jane.doe@{DOMAIN}' to='{OWNER}'><body>hello</body>\
             <nick xmlns='http://jabber.org/protocol/nick'>Janey</nick></message>"
        )
    );
    // IM from an object: among the local chat, as the bot starts.
    let object = session::Source::Object {
        id: Some(collar()),
        name: "Collar".into(),
        owner: jane(),
        group_owned: false,
    };
    rig.heard(Channel::Im, message("object", object.clone(), "locked"), vec![janes_names()]);
    assert_eq!(
        rig.fake.expect("</message>"),
        format!("<message type='chat' from='$local@{DOMAIN}' to='{OWNER}'><body>Collar [im]: locked</body></message>")
    );
    // In the mode `separate`: from the object's own address.
    assert_eq!(
        rig.ctl("xmpp\tobjects\tseparate"),
        Response::Ok(Some("the objects mode is separate".into()))
    );
    rig.heard(Channel::Im, message("object", object.clone(), "unlocked"), vec![janes_names()]);
    let im = rig.fake.expect("</message>");
    assert!(
        im.starts_with(&format!("<message type='chat' from='obj${}@{DOMAIN}'", collar())),
        "{im}"
    );
    assert!(im.contains("<body>unlocked</body>") && im.contains(">Collar</nick>"), "{im}");
    // Object messages switched off.
    rig.ctl("xmpp\tdisable\tobjects");
    rig.heard(Channel::Im, message("object", object, "unseen"), vec![janes_names()]);
    assert_eq!(rig.quiet(), "");
    // Offline IM, with the time it was sent.
    let mut stored = from_jane("im", "while you were out");
    stored.sent_at = Some(1_795_021_463);
    rig.heard(Channel::Im, stored, vec![janes_names()]);
    assert!(rig.fake.expect("</message>").contains("stamp='2026-11-18T17:04:23Z'"));
    // From the grid itself: the bare domain.
    let grid = session::Source::System {
        name: "Second Life".into(),
    };
    rig.heard(Channel::Im, message("im", grid, "maintenance"), vec![]);
    assert!(rig
        .fake
        .expect("</message>")
        .contains(&format!("from='{DOMAIN}' to='{OWNER}'><body>Second Life: maintenance</body>")));

    // Chat heard, shout and emote, an object to its owner.
    rig.heard(Channel::Chat, from_jane("say", "hi all"), vec![janes_names()]);
    assert!(rig.fake.expect("</message>").contains(&format!(
        "from='$local@{DOMAIN}' to='{OWNER}'><body>Janey (Jane Doe): hi all</body>"
    )));
    let bob = Uuid::from_bytes([0xb0; 16]);
    let bobs = names::Names {
        legacy: "bob Resident".into(),
        display: String::new(),
    };
    let by_bob = |kind: &str, text: &str| {
        message(
            kind,
            session::Source::Avatar {
                id: bob,
                name: "bob Resident".into(),
            },
            text,
        )
    };
    rig.heard(Channel::Chat, by_bob("shout", "HEY"), vec![(bob, bobs.clone())]);
    rig.heard(Channel::Chat, by_bob("say", "/me waves"), vec![(bob, bobs)]);
    assert!(rig.fake.expect("</message>").contains("<body>bob Resident shouts: HEY</body>"));
    assert!(rig.fake.expect("</message>").contains("<body>bob Resident waves</body>"));
    let owner_say = message(
        "owner",
        session::Source::Object {
            id: Some(collar()),
            name: "Collar".into(),
            owner: jane(),
            group_owned: false,
        },
        "ready",
    );
    rig.heard(Channel::Chat, owner_say, vec![janes_names()]);
    assert!(rig.fake.expect("</message>").contains("<body>Collar [owner]: ready</body>"));

    // An IM sent through the control socket is not passed on.
    ok(&mut rig.bot, &format!("im\t{}\thi", jane()));
    rig.bot.names_resolved(vec![janes_names()], vec![], Instant::now());
    rig.bot.service_messages();
    assert_eq!(rig.quiet(), "");
    rig.calls();

    // Message that looks like a command, with the gateway on.
    rig.heard(Channel::Im, from_jane("im", "say hello"), vec![janes_names()]);
    assert!(rig
        .fake
        .expect("</message>")
        .contains(&format!("from='jane.doe@{DOMAIN}' to='{OWNER}'><body>say hello</body>")));
    assert_eq!(rig.calls(), []);
}

#[test]
fn group_messages_are_not_passed_on_while_the_group_channels_are_off() {
    let mut rig = Rig::connected(true);
    let builders = russel_core::groups::testing::builders();
    let groups = vec![russel_core::groups::testing::member(builders, "Builders", 0, true)];
    hear(&mut rig.bot, SessionEvent::Groups(groups));
    rig.bot.names_resolved(vec![janes_names()], vec![], Instant::now());
    hear(
        &mut rig.bot,
        SessionEvent::GroupChat {
            session: builders,
            from: jane(),
            name: "Jane Doe".into(),
            text: "hello all".into(),
        },
    );
    hear(
        &mut rig.bot,
        SessionEvent::GroupNotice {
            group: builders,
            sender: None,
            name: "Jane Doe".into(),
            text: "Meeting|Tonight".into(),
            bucket: Vec::new(),
            sent_at: None,
        },
    );
    rig.bot.service_messages();
    rig.bot.flush_messages();
    assert_eq!(rig.quiet(), "");
    assert_eq!(rig.calls(), []);
}

#[test]
fn bot_stopped() {
    let mut rig = Rig::connected(false);
    rig.bot.flush_messages();
    rig.bot.stop_modules();
    let written = rig.fake.expect("</stream:stream>");
    assert_eq!(
        written,
        format!(
            "<presence type='unavailable' from='{CONTROL}' to='{OWNER}'/>\
             <presence type='unavailable' from='$local@{DOMAIN}' to='{OWNER}'/>\
             <presence type='unavailable' from='$dialogs@{DOMAIN}' to='{OWNER}'/>\
             <presence type='unavailable' from='$objects@{DOMAIN}' to='{OWNER}'/></stream:stream>"
        )
    );
}

#[test]
fn quit_is_refused_naming_shutdown() {
    let mut rig = Rig::connected(false);
    assert!(matches!(rig.owner_sends(CONTROL, "quit"), Flow::Continue));
    let answer = answer(&mut rig);
    assert!(answer.starts_with("error: ") && answer.contains("`shutdown`"), "{answer}");
}

#[test]
fn shutdown_is_answered_before_the_addresses_go_offline() {
    let mut rig = Rig::connected(false);
    assert!(matches!(rig.owner_sends(CONTROL, "shutdown"), Flow::Exit(EXIT_OK)));
    // As the main loop would before it ends.
    rig.bot.turn_modules();
    rig.bot.flush_messages();
    rig.bot.stop_modules();
    let written = rig.fake.expect("</stream:stream>");
    let ok = written.find("<body>ok</body>").expect("ok");
    let offline = written.find("type='unavailable'").expect("offline");
    assert!(ok < offline, "{written}");
    // Not again on the way out: `$control` and `$dialogs`, once
    // each (the others were offline already).
    assert_eq!(written.matches("type='unavailable'").count(), 2, "{written}");
}

#[test]
fn group_messages_go_to_the_owners_through_the_group_channels() {
    let mut rig = Rig::connected(true);
    assert_eq!(rig.ctl("xmpp\tenable\tgroups"), Response::Ok(Some("groups is on".into())));
    let builders = russel_core::groups::testing::builders();
    let from = format!("group$builders@{DOMAIN}");
    rig.bot.names_resolved(vec![janes_names()], vec![], Instant::now());
    let line = |text: &str| SessionEvent::GroupChat {
        session: builders,
        from: jane(),
        name: "Jane Doe".into(),
        text: text.into(),
    };
    let notice = |text: &str| SessionEvent::GroupNotice {
        group: builders,
        sender: None,
        name: "Jane Doe".into(),
        text: text.into(),
        bucket: Vec::new(),
        sent_at: None,
    };
    // Groups not told yet: a notice comes by the group's UUID.
    rig.hear(notice("Early|Before the groups"));
    assert_eq!(
        rig.body(&format!("group${builders}@{DOMAIN}"), OWNER),
        "[notice] Jane Doe: Early\nBefore the groups"
    );
    // The grid tells the groups: the group's address comes online,
    // and its messages come by the name from then on.
    rig.hear(SessionEvent::Groups(vec![russel_core::groups::testing::member(
        builders, "Builders", 0, true,
    )]));
    assert_eq!(rig.quiet(), format!("<presence from='{from}' to='{OWNER}'/>"));
    assert!(ok(&mut rig.bot, "xmpp\tstatus").ends_with(&format!("groups: on\n{from}\tBuilders")));
    rig.hear(line("anyone around?"));
    assert_eq!(
        rig.fake.expect("</message>"),
        format!(
            "<message type='chat' from='{from}' to='{OWNER}'><body>Janey (Jane Doe): anyone around?</body>\
             <nick xmlns='http://jabber.org/protocol/nick'>Builders</nick></message>"
        )
    );
    // A notice, and a line that looks like a command.
    rig.hear(notice("Meeting|Tonight at eight"));
    assert_eq!(rig.body(&from, OWNER), "[notice] Jane Doe: Meeting\nTonight at eight");
    rig.hear(line("quit"));
    assert_eq!(rig.body(&from, OWNER), "Janey (Jane Doe): quit");
    assert!(!rig.bot.is_stopping());
    assert_eq!(rig.calls(), []);

    // Owner speaks in the group, whose session the avatar is in
    // since a line came: the line is said, nothing is answered, and
    // it comes back from the group's address.
    rig.owner_sends(&from, "see you at eight");
    assert_eq!(rig.calls(), [Call::GroupChat(builders, "see you at eight".into())]);
    // Recorded without waiting for the avatar's own display name.
    rig.bot.flush_messages();
    assert_eq!(rig.body(&from, OWNER), "Sit Bot: see you at eight");
    assert_eq!(rig.quiet(), "");
    // A line said from the control socket comes the same way.
    rig.ctl("group\tchat\tBuilders\thello");
    assert_eq!(rig.calls(), [Call::GroupChat(builders, "hello".into())]);
    // Recorded without waiting for the avatar's own display name.
    rig.bot.flush_messages();
    assert_eq!(rig.body(&from, OWNER), "Sit Bot: hello");

    // A group the avatar is not in: the command's error.
    rig.owner_sends(&format!("group$dancers@{DOMAIN}"), "hi");
    let error = rig.fake.expect("</message>");
    assert!(
        error.contains("type='error'") && error.contains(&format!("from='group$dancers@{DOMAIN}'")) && error.contains("dancers"),
        "{error}"
    );
    assert_eq!(rig.calls(), []);
    // Two groups with one name: the name's address names neither.
    let second = russel_core::groups::testing::dancers();
    rig.hear(SessionEvent::Groups(vec![
        russel_core::groups::testing::member(builders, "Builders", 0, true),
        russel_core::groups::testing::member(second, "builders", 0, true),
    ]));
    let status = ok(&mut rig.bot, "xmpp\tstatus");
    let shown = rig.quiet();
    assert!(shown.contains(&format!("<presence type='unavailable' from='{from}'")), "{shown}");
    for id in [builders, second] {
        assert!(status.contains(&format!("group${id}@{DOMAIN}\t")), "{status}");
        assert!(shown.contains(&format!("<presence from='group${id}@{DOMAIN}'")), "{shown}");
    }
    rig.owner_sends(&from, "hi");
    let error = rig.fake.expect("</message>");
    assert!(
        error.contains(&builders.to_string()) && error.contains(&second.to_string()),
        "{error}"
    );
    assert_eq!(rig.calls(), []);
    // By UUID, in a group nobody has spoken in: the bot enters the
    // session first, and the line follows the grid's word.
    rig.owner_sends(&format!("group${second}@{DOMAIN}"), "hi");
    assert_eq!(rig.calls(), [Call::StartSession(second)]);
    rig.hear(SessionEvent::GroupSession {
        group: second,
        ok: true,
        error: String::new(),
    });
    assert_eq!(rig.calls(), [Call::GroupChat(second, "hi".into())]);
    // The command's answer comes: nothing of it goes to the owner.
    rig.next();
    // Recorded without waiting for the avatar's own display name.
    rig.bot.flush_messages();
    assert_eq!(rig.body(&format!("group${second}@{DOMAIN}"), OWNER), "Sit Bot: hi");
    assert_eq!(rig.quiet(), "");

    // The session ends: the groups are forgotten, and with them
    // their addresses.
    rig.bot.drop_session();
    rig.bot.pass_changes();
    rig.bot.turn_modules();
    assert!(ok(&mut rig.bot, "xmpp\tstatus").ends_with("groups: on"));
    let gone = rig.quiet();
    for id in [builders, second] {
        assert!(
            gone.contains(&format!("<presence type='unavailable' from='group${id}@{DOMAIN}'")),
            "{gone}"
        );
    }
}

#[test]
fn speaking_in_a_group_between_logins_fails_with_the_reason() {
    let mut rig = Rig::connected(false);
    ok(&mut rig.bot, "xmpp\tenable\tgroups");
    rig.owner_sends(&format!("group$builders@{DOMAIN}"), "hi");
    let error = rig.fake.expect("</message>");
    let reason = refused(&mut rig.bot, "group\tchat\tbuilders\thi");
    assert!(error.contains("type='error'") && error.contains(&escape_text(&reason)), "{error}");
}

const VENDOR: Uuid = russel_core::dialogs::testing::VENDOR;

fn dialog(channel: i32, buttons: &[&str]) -> SessionEvent {
    SessionEvent::Dialog(russel_core::dialogs::testing::menu(channel, buttons))
}

#[test]
fn dialogs_are_sent_to_the_owners_and_answered_through_the_channel() {
    let mut rig = Rig::connected(true);
    let phone = format!("{OWNER}/phone");
    let presence = |kind: &str| format!("<presence {kind}from='{DIALOGS}' to='{OWNER}'/>");
    // Channel off: the contact is offline, and the dialog waits
    // unseen.
    assert_eq!(rig.ctl("xmpp\tdisable\tdialogs"), Response::Ok(Some("dialogs is off".into())));
    assert_eq!(rig.quiet(), presence("type='unavailable' "));
    rig.hear(dialog(-7600, &["Yes", "No"]));
    assert_eq!(rig.quiet(), "");
    assert!(ok(&mut rig.bot, "dialog\tlist").starts_with("1\twaiting\t"));
    // Switched on while dialogs wait: they are sent, oldest first.
    rig.hear(dialog(-7601, &["Yes", "No"]));
    assert_eq!(rig.ctl("xmpp\tenable\tdialogs"), Response::Ok(Some("dialogs is on".into())));
    assert!(rig.body(DIALOGS, OWNER).starts_with("#1 Vendor, owned by Jane Doe\n"));
    assert!(rig.body(DIALOGS, OWNER).starts_with("#2 Vendor, owned by Jane Doe\n"));
    // And the contact is online again, wherever the avatar is.
    assert_eq!(rig.quiet(), presence(""));
    // Dialog arrives: one message, and nothing to the grid.
    rig.hear(dialog(-7700, &["Red", "Green", "Blue"]));
    assert_eq!(
        rig.body(DIALOGS, OWNER),
        "#3 Vendor, owned by Jane Doe\nPick a colour\n1. Red\n2. Green\n3. Blue"
    );
    assert_eq!(rig.calls(), []);
    // The page's word that the dialogs changed has gone out with it.
    assert!(!rig.bot.commands_mut().take_dialogs_changed());

    // Number past the buttons: refused in the channel's terms, the
    // buttons counted from 1, and the dialog waits.
    rig.owner_sends(DIALOGS, "4");
    assert_eq!(rig.body(DIALOGS, &phone), "error: dialog 3 has 3 buttons: there is no button 4");
    // A label that is no button: the command's own reason.
    rig.owner_sends(DIALOGS, ".green");
    let reason = refused(&mut rig.bot, "dialog\tanswer\t3\tgreen");
    assert!(reason.contains("\"green\"") && reason.contains("\"Green\""), "{reason}");
    assert_eq!(rig.body(DIALOGS, &phone), format!("error: {reason}"));
    // A dot alone, for a menu.
    rig.owner_sends(DIALOGS, ".");
    assert!(rig.body(DIALOGS, &phone).contains("only a text box takes"));
    assert!(ok(&mut rig.bot, "dialog\tlist").contains("3\twaiting\t"));
    // Not an answer.
    rig.owner_sends(DIALOGS, "Green");
    let forms = rig.body(DIALOGS, &phone);
    assert!(
        forms.starts_with("error: ") && forms.contains("a dot and a button's label"),
        "{forms}"
    );
    assert_eq!(rig.calls(), []);
    // Button by number, for the dialog read last: the report is
    // all the owner gets.
    rig.owner_sends(DIALOGS, "2");
    assert_eq!(rig.calls(), [Call::AnswerDialog(VENDOR, -7700, 1, "Green".into())]);
    assert_eq!(rig.body(DIALOGS, OWNER), "#3 Vendor: answered with \"Green\"");
    assert_eq!(rig.quiet(), "");
    assert!(ok(&mut rig.bot, "dialog\tlist\tall").contains("3\tanswered\t"));
    // Dialog already answered.
    rig.owner_sends(DIALOGS, "3:1");
    assert_eq!(rig.body(DIALOGS, &phone), "error: dialog 3 was answered");
    // A dialog named, by label; and `0` ignores.
    rig.owner_sends(DIALOGS, "1:.No");
    assert_eq!(rig.calls(), [Call::AnswerDialog(VENDOR, -7600, 1, "No".into())]);
    assert_eq!(rig.body(DIALOGS, OWNER), "#1 Vendor: answered with \"No\"");
    rig.owner_sends(DIALOGS, "0");
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.body(DIALOGS, OWNER), "#2 Vendor: ignored");
    // Nothing waits.
    rig.owner_sends(DIALOGS, "1");
    assert_eq!(rig.body(DIALOGS, &phone), "error: no dialog waits");

    // Text box: a number is refused, a dot and a text is sent, and
    // a dot alone is the empty text.
    rig.hear(SessionEvent::Dialog(russel_core::dialogs::testing::text_box(-7701)));
    assert_eq!(
        rig.body(DIALOGS, OWNER),
        "#4 Vendor, owned by Jane Doe\nPick a colour\n(text box: answer with a dot and the text)"
    );
    rig.owner_sends(DIALOGS, "1");
    assert_eq!(
        rig.body(DIALOGS, &phone),
        "error: dialog 4 is a text box and has no buttons: answer with a dot and the text"
    );
    rig.owner_sends(DIALOGS, ".open sesame");
    assert_eq!(rig.calls(), [Call::AnswerDialog(VENDOR, -7701, 0, "open sesame".into())]);
    assert_eq!(rig.body(DIALOGS, OWNER), "#4 Vendor: answered with \"open sesame\"");
    rig.hear(SessionEvent::Dialog(russel_core::dialogs::testing::text_box(-7701)));
    rig.fake.expect("</message>");
    rig.owner_sends(DIALOGS, ".");
    assert_eq!(rig.calls(), [Call::AnswerDialog(VENDOR, -7701, 0, String::new())]);
    assert_eq!(rig.body(DIALOGS, OWNER), "#5 Vendor: answered with \"\"");

    // Answered and ignored from elsewhere: reported all the same.
    rig.hear(dialog(-7700, &["Red", "Green", "Blue"]));
    rig.fake.expect("</message>");
    assert!(matches!(rig.ctl("dialog\tanswer\t6\tRed"), Response::Ok(_)));
    assert_eq!(rig.body(DIALOGS, OWNER), "#6 Vendor: answered with \"Red\"");
    rig.hear(dialog(-7700, &["Red", "Green", "Blue"]));
    rig.fake.expect("</message>");
    // Menu sent again: the new dialog's message, and no report.
    rig.hear(dialog(-7700, &["Red", "Green", "Blue"]));
    assert!(rig.body(DIALOGS, OWNER).starts_with("#8 Vendor"));
    assert!(matches!(rig.ctl("dialog\tignore\tlast"), Response::Ok(_)));
    assert_eq!(rig.body(DIALOGS, OWNER), "#8 Vendor: ignored");
    // Session ends with two dialogs waiting: no report.
    rig.calls();
    rig.hear(dialog(-7700, &["Yes"]));
    rig.hear(dialog(-7701, &["Yes"]));
    rig.fake.expect("</message>");
    rig.fake.expect("</message>");
    rig.bot.drop_session();
    rig.bot.pass_changes();
    assert_eq!(rig.quiet(), "");
}

#[test]
fn an_answer_on_the_dialogs_channel_is_held_to_the_commands_rules() {
    // Channel 0 under sendchat.
    let mut rig = Rig::connected_with(full(), true);
    ok(&mut rig.bot, "rlv\tmode\ton");
    ok(&mut rig.bot, "xmpp\tenable\tdialogs");
    rig.bot.grid_mut().kept.set(rlv::Who::Operator, "", "sendchat", None);
    rig.hear(dialog(0, &["Yes", "No"]));
    rig.fake.expect("</message>");
    rig.owner_sends(DIALOGS, "1:1");
    let reason = refused(&mut rig.bot, "dialog\tanswer\t1\t\t0");
    assert!(reason.contains("refused by RLV: sendchat"), "{reason}");
    assert_eq!(rig.body(DIALOGS, &format!("{OWNER}/phone")), format!("error: {reason}"));
    assert_eq!(rig.calls(), []);
    assert!(ok(&mut rig.bot, "dialog\tlist").starts_with("1\twaiting\t"));

    // Between logins.
    let mut rig = Rig::connected(false);
    ok(&mut rig.bot, "xmpp\tenable\tdialogs");
    rig.owner_sends(DIALOGS, ".Yes");
    let reason = refused(&mut rig.bot, "dialog\tanswer\tlast\tYes");
    assert_eq!(rig.body(DIALOGS, &format!("{OWNER}/phone")), format!("error: {reason}"));
}

#[test]
fn the_xmpp_command_needs_the_gateway_and_no_grid() {
    // Fresh start, between logins, with the component connected.
    let mut rig = Rig::connected(false);
    let fresh = format!(
        "connected: yes\ncontrol: on $control@{DOMAIN}\nlocal: on $local@{DOMAIN}\n\
         dialogs: on $dialogs@{DOMAIN}\nobjects: on local\ngroups: off"
    );
    assert_eq!(ok(&mut rig.bot, "xmpp\tstatus"), fresh);
    let mode = rig.bot.status(Interface::Ctl);
    assert_eq!(ok(&mut rig.bot, "xmpp\tdisable\tlocal"), "local is off");
    assert_eq!(ok(&mut rig.bot, "xmpp\tdisable\tdialogs"), "dialogs is off");
    assert_eq!(ok(&mut rig.bot, "xmpp\tenable\tdialogs\tgroups"), "dialogs is on, groups is on");
    assert_eq!(ok(&mut rig.bot, "xmpp\tenable\tcontrol"), "control is on");
    assert_eq!(ok(&mut rig.bot, "xmpp\tobjects\tchannel"), "the objects mode is channel");
    assert_eq!(ok(&mut rig.bot, "xmpp\tdisable\tobjects"), "objects is off");
    // Setting the mode leaves the channel as it was.
    assert_eq!(ok(&mut rig.bot, "xmpp\tobjects\tseparate"), "the objects mode is separate");
    let status = ok(&mut rig.bot, "xmpp\tstatus");
    assert!(
        status.contains("\nlocal: off ") && status.contains("\ndialogs: on ") && status.ends_with("objects: off separate\ngroups: on"),
        "{status}"
    );
    // Nothing of the placement changed.
    assert_eq!(rig.bot.status(Interface::Ctl), mode);
    // Kept across a login and a reconnection.
    rig.bot.drop_session();
    rig.fake.send("</stream:stream>");
    rig.next();
    assert!(ok(&mut rig.bot, "xmpp\tstatus").starts_with("connected: no\n"));
    rig.connect();
    assert_eq!(ok(&mut rig.bot, "xmpp\tstatus"), status);

    // XMPP server down: the command is carried out all the same.
    let mut down = Rig::new(false);
    assert_eq!(ok(&mut down.bot, "xmpp\tenable\tgroups"), "groups is on");
    assert!(ok(&mut down.bot, "xmpp\tstatus").starts_with("connected: no\n"));
    down.connect();
    assert!(ok(&mut down.bot, "xmpp\tstatus").ends_with("\ngroups: on"));

    // No gateway.
    let mut plain = bot(full());
    for line in ["xmpp\tenable\tgroups", "xmpp\tobjects\tchannel", "xmpp\tstatus"] {
        assert!(refused(&mut plain, line).contains("`[xmpp]`"), "{line}");
    }
}

#[test]
fn switching_a_channel_shows_as_presence() {
    let mut rig = Rig::connected(false);
    // Between logins `$control` is away; switched off it is
    // offline, and back it is away again.
    assert_eq!(rig.ctl("xmpp\tdisable\tcontrol"), Response::Ok(Some("control is off".into())));
    assert_eq!(rig.quiet(), format!("<presence type='unavailable' from='{CONTROL}' to='{OWNER}'/>"));
    // Already off: no presence.
    rig.ctl("xmpp\tdisable\tcontrol");
    assert_eq!(rig.quiet(), "");
    rig.ctl("xmpp\tenable\tcontrol");
    assert!(rig
        .quiet()
        .starts_with(&format!("<presence from='{CONTROL}' to='{OWNER}'><show>away</show>")));
}

#[test]
fn control_switched_off_through_itself() {
    let mut rig = Rig::connected(false);
    rig.owner_sends(CONTROL, "xmpp disable control");
    let written = rig.quiet();
    assert!(written.contains("<body>control is off</body>"), "{written}");
    assert!(
        written.contains(&format!("<presence type='unavailable' from='{CONTROL}' to='{OWNER}'/>")),
        "{written}"
    );
    // No command is taken there now.
    rig.owner_sends(CONTROL, "status");
    let error = rig.fake.expect("</message>");
    assert!(error.contains("type='error'") && error.contains("`xmpp enable control`"), "{error}");
    // The control socket brings it back.
    assert_eq!(rig.ctl("xmpp\tenable\tcontrol"), Response::Ok(Some("control is on".into())));
    rig.quiet();
    rig.owner_sends(CONTROL, "xmpp status");
    assert!(answer(&mut rig).contains("control: on "));
}

#[test]
fn old_addresses_answer_with_the_new_ones() {
    let mut rig = Rig::connected(true);
    // Command sent to the bare domain.
    rig.owner_sends(DOMAIN, "status");
    let error = rig.fake.expect("</message>");
    assert!(error.contains("type='error'") && error.contains(CONTROL), "{error}");
    // Message to the old local chat address: nothing is said, and
    // no avatar called `local` is looked for.
    rig.owner_sends(&format!("local@{DOMAIN}"), "hello");
    let error = rig.fake.expect("</message>");
    assert!(
        error.contains("<item-not-found ") && error.contains(&format!("$local@{DOMAIN}")),
        "{error}"
    );
    // No such channel.
    rig.owner_sends(&format!("$friends@{DOMAIN}"), "hello");
    assert!(rig.fake.expect("</message>").contains("<item-not-found "));
    // Reply to the objects channel.
    rig.owner_sends(&format!("$objects@{DOMAIN}"), "hi");
    assert!(rig.fake.expect("</message>").contains("<feature-not-implemented "));
    assert_eq!(rig.calls(), []);
}

#[test]
fn xmpp_commands_at_the_head_of_the_startup_script() {
    let script = "xmpp enable dialogs groups\nxmpp disable local\nxmpp objects channel\n";
    let config = || Config {
        startup: config::testing::script(script),
        ..full()
    };
    // Carried out before the component is connected and before
    // any login.
    let (events, _incoming) = mpsc::channel();
    let port = Port::new(events.clone(), Interface::Xmpp);
    let gateway = Gateway::new(&table(super::DEFAULT_XMPP_SERVER.into()), port, crate::gateway::testing::checks());
    let handlers = russel_handlers::all(&config());
    let mut with_gateway = Bot::new(config(), Logs::none(), events, vec![Box::new(gateway)], handlers);
    with_gateway.startup_head(Instant::now()).unwrap();
    assert_eq!(
        ok(&mut with_gateway, "xmpp\tstatus"),
        format!(
            "connected: no\ncontrol: on $control@{DOMAIN}\nlocal: off $local@{DOMAIN}\n\
             dialogs: on $dialogs@{DOMAIN}\nobjects: on channel\ngroups: on"
        )
    );
    // Without a gateway the line is a mistake in the config.
    let mut plain = bot(config());
    let error = plain.startup_head(Instant::now()).unwrap_err();
    assert_eq!(error.line, 1);
    assert!(error.reason.contains("`[xmpp]`"), "{}", error.reason);
}

#[test]
fn no_xmpp_table_no_gateway() {
    assert!(bot(full()).module_count() == 0);
}

#[test]
fn a_sleep_is_refused_at_once_through_the_control_contact() {
    // Scenario "Through XMPP" of "Where sleep is taken".
    let mut rig = Rig::connected(true);
    rig.owner_sends(CONTROL, "sleep 5s");
    assert_eq!(answer(&mut rig), format!("error: {}", commands::SLEEP_WHERE));
    assert_eq!(rig.calls(), []);
}

#[test]
fn a_spawned_teleport_is_answered_once() {
    // Scenario "No second message" of "What becomes of a spawned command".
    let mut rig = Rig::connected(true);
    rig.owner_sends(CONTROL, "spawn tp 128 128 25 Home");
    assert_eq!(answer(&mut rig), "spawned");
    assert_eq!(rig.calls(), [Call::Teleport("Home".into(), [128.0, 128.0, 25.0])]);
    assert_eq!(rig.bot.module::<Gateway>().waiting(), 0);
    rig.bot.commands_mut().arrived("Home");
    rig.bot.pass_changes();
    rig.bot.turn_modules();
    assert_eq!(rig.quiet(), "");
}

// ------------------------------------------------------------- bodies

/// A connected rig whose bot has the disabled handler `test` for `im`.
fn with_test() -> Rig {
    let mut rig = Rig::connected(false);
    rig.owner_sends(CONTROL, "handler test event im");
    assert_eq!(answer(&mut rig), "handler test: made, disabled, for im");
    rig
}

/// The owner sends `body` to the control contact: the answer.
fn told(rig: &mut Rig, body: &str) -> String {
    rig.owner_sends(CONTROL, body);
    answer(rig)
}

#[test]
fn a_body_is_written_one_message_at_a_time() {
    let mut rig = with_test();
    // Scenarios "A body opened" and "Lines over XMPP".
    assert_eq!(told(&mut rig, "handler test action"), "write the handler body\n>");
    assert_eq!(told(&mut rig, "say hello"), ">");
    assert_eq!(told(&mut rig, "handler timer1 action"), ">>");
    // Scenario "A wrong line over XMPP".
    let wrong = told(&mut rig, "sya hi");
    assert!(
        wrong.starts_with("error: ") && wrong.contains("`sya`") && wrong.ends_with("\n>>"),
        "{wrong}"
    );
    assert_eq!(told(&mut rig, "say tick"), ">>");
    assert_eq!(told(&mut rig, "end action"), ">");
    // Scenario "Closed over XMPP".
    assert_eq!(
        told(&mut rig, "end"),
        "handler test: action: say hello; handler timer1 action; say tick; end action"
    );
    assert_eq!(told(&mut rig, "status"), rig.bot.status(Interface::Xmpp));
    // A NAME that is no handler: the error of `show`, and the next
    // message is a command.
    let missing = told(&mut rig, "handler other action");
    assert!(missing.starts_with("error: ") && missing.contains("`other`"), "{missing}");
    assert!(told(&mut rig, "handler list").contains("test\tim\tdisabled"));
}

#[test]
fn a_pasted_body_is_read_line_by_line() {
    // Scenario "A pasted body".
    let mut rig = with_test();
    told(&mut rig, "handler test action");
    assert_eq!(told(&mut rig, "say one\nsay two\nend"), "handler test: action: say one; say two");
    // The first wrong line is answered, and the lines after it dropped.
    told(&mut rig, "handler test action");
    let wrong = told(&mut rig, "say three\nshutdown\nsay four");
    assert!(
        wrong.starts_with("error: `shutdown` is no command for an action") && wrong.ends_with("\n>"),
        "{wrong}"
    );
    assert_eq!(told(&mut rig, "end"), "handler test: action: say three");
}

#[test]
fn a_whole_body_is_the_next_message() {
    // Scenario "The next message".
    let mut rig = with_test();
    let asked = told(&mut rig, "handler test action -");
    assert!(asked.contains("next message"), "{asked}");
    assert_eq!(told(&mut rig, "say \"one\"\nsay \"two\""), "handler test: action: say one; say two");
    assert_eq!(told(&mut rig, "status"), rig.bot.status(Interface::Xmpp));
    // The bot's error, and the next message is a command again.
    told(&mut rig, "handler test action -");
    let refused = told(&mut rig, "say hi\nshutdown");
    assert!(refused.starts_with("error: line 2 of the action: `shutdown`"), "{refused}");
    assert_eq!(told(&mut rig, "status"), rig.bot.status(Interface::Xmpp));
}

#[test]
fn cancel_gives_a_body_up() {
    let mut rig = with_test();
    told(&mut rig, "handler test action");
    told(&mut rig, "say hi");
    assert_eq!(told(&mut rig, "cancel"), "the body of `test` was given up; nothing was set");
    assert!(told(&mut rig, "handler test show").ends_with("action: none"));
    told(&mut rig, "handler test action -");
    assert_eq!(told(&mut rig, "cancel"), "the body of `test` was given up; nothing was set");
}

#[test]
fn another_owners_messages_are_commands() {
    // Scenario "Another owner's command".
    const OTHER: &str = "other@rig.test";
    let mut rig = Rig::owned_by(full(), false, &[OWNER, OTHER]);
    rig.connect();
    rig.fake.expect(&format!("from='$objects@{DOMAIN}' to='{OTHER}'/>"));
    rig.owner_sends(CONTROL, "handler test event im");
    answer(&mut rig);
    assert_eq!(told(&mut rig, "handler test action"), "write the handler body\n>");
    rig.from(&format!("{OTHER}/laptop"), CONTROL, "status");
    assert_eq!(rig.body(CONTROL, &format!("{OTHER}/laptop")), rig.bot.status(Interface::Xmpp));
    // The owner's body is where it was, from another resource too.
    rig.from(&format!("{OWNER}/laptop"), CONTROL, "say hi");
    assert_eq!(rig.body(CONTROL, &format!("{OWNER}/laptop")), ">");
}

#[test]
fn a_forgotten_body_is_given_up() {
    // Scenario "Forgotten", with the wait shortened.
    let mut rig = with_test();
    rig.bot.module::<Gateway>().set_idle_limit(Duration::from_millis(200));
    told(&mut rig, "handler test action");
    told(&mut rig, "say hi");
    // The wait the opening armed comes to nothing, the one of the last
    // message gives the body up.
    rig.next();
    assert_eq!(rig.quiet(), "");
    rig.next();
    let given_up = answer(&mut rig);
    assert!(given_up.starts_with("the body of `test` was given up after "), "{given_up}");
    assert!(given_up.ends_with("nothing was set"), "{given_up}");
    // The next message is a command.
    assert_eq!(told(&mut rig, "status"), rig.bot.status(Interface::Xmpp));
}

// -------------------------------------------------------- with blocks

#[test]
fn a_with_block_over_xmpp() {
    // Scenarios "Over XMPP" and "Closed over XMPP" of `with-blocks`.
    let mut rig = with_test();
    told(&mut rig, "handler test action say hi");
    assert_eq!(told(&mut rig, "with handler test"), ">");
    assert_eq!(told(&mut rig, ". enable"), "handler test: enabled\n>");
    assert_eq!(told(&mut rig, ". disable # for a while"), "handler test: disabled\n>");
    let refused = told(&mut rig, ".. enable");
    assert!(
        refused.starts_with("error: ") && refused.ends_with("1 `with` block is open\n>"),
        "{refused}"
    );
    assert_eq!(told(&mut rig, "end with"), "ok");
    assert_eq!(told(&mut rig, "status"), rig.bot.status(Interface::Xmpp));
}

#[test]
fn a_body_opened_under_a_with_block_over_xmpp() {
    let mut rig = with_test();
    assert_eq!(told(&mut rig, "with handler test"), ">");
    assert_eq!(told(&mut rig, ". action"), "write the handler body\n>>");
    assert_eq!(told(&mut rig, "with say\n. hi"), ">>>");
    assert_eq!(told(&mut rig, "end action"), "handler test: action: say hi\n>");
    // A line that carries out a command ends its message.
    let refused = told(&mut rig, ". enable\n. show");
    assert!(
        refused.contains("is the last line of its message") && refused.ends_with("\n>"),
        "{refused}"
    );
    // A body for no handler: the bot's error, and the with block stays.
    let missing = told(&mut rig, "with other\n");
    assert_eq!(missing, ">>");
    assert_eq!(told(&mut rig, "end"), ">");
    assert_eq!(told(&mut rig, "cancel"), "the with blocks were closed");
    assert_eq!(told(&mut rig, "status"), rig.bot.status(Interface::Xmpp));
}

#[test]
fn with_blocks_are_each_owners_own() {
    // Scenario "Another owner" of `with-blocks`.
    const OTHER: &str = "other@rig.test";
    let mut rig = Rig::owned_by(full(), false, &[OWNER, OTHER]);
    rig.connect();
    rig.fake.expect(&format!("from='$objects@{DOMAIN}' to='{OTHER}'/>"));
    assert_eq!(told(&mut rig, "with handler greet"), ">");
    rig.from(&format!("{OTHER}/laptop"), CONTROL, ". enable");
    let refused = rig.body(CONTROL, &format!("{OTHER}/laptop"));
    assert!(
        refused.starts_with("error: ") && refused.contains("no `with` block is open"),
        "{refused}"
    );
}

#[test]
fn a_comment_over_xmpp() {
    // Scenario "A comment" of `xmpp-gateway`, and a message that is only
    // a comment.
    let mut rig = with_test();
    assert_eq!(told(&mut rig, "# a note to self"), "ok");
    assert_eq!(
        told(&mut rig, "handler test filter add $ev.text == hi # greetings"),
        "handler test: test 1: $ev.text == hi"
    );
}

#[test]
fn forgotten_with_blocks_close_with_no_word() {
    let mut rig = with_test();
    rig.bot.module::<Gateway>().set_idle_limit(Duration::from_millis(200));
    told(&mut rig, "with handler test");
    rig.next();
    assert_eq!(rig.quiet(), "");
    let refused = told(&mut rig, ". show");
    assert!(refused.contains("no `with` block is open"), "{refused}");
}

// ------------------------------------------------- subs and if blocks

#[test]
fn an_if_block_over_xmpp() {
    // Scenario "Over XMPP" of `if-blocks`.
    let mut rig = Rig::connected(true);
    told(&mut rig, "global mode type string");
    told(&mut rig, "global mode set quiet");
    assert_eq!(told(&mut rig, "if $globals.mode == quiet"), ">");
    // A line in the wrong place is refused, and the block stays open.
    let wrong = told(&mut rig, "elif");
    assert!(wrong.starts_with("error: ") && wrong.ends_with("\n>"), "{wrong}");
    assert_eq!(told(&mut rig, "say ready"), ">");
    rig.calls();
    assert_eq!(told(&mut rig, "end"), "ok");
    assert_eq!(rig.calls(), [Call::Say(0, 1, "ready".into())]);
    // Given up.
    assert_eq!(told(&mut rig, "if $globals.mode == loud"), ">");
    assert_eq!(told(&mut rig, "cancel"), "`if $globals.mode == loud` was given up; nothing was set");
    assert_eq!(told(&mut rig, "status"), rig.bot.status(Interface::Xmpp));
}

#[test]
fn a_for_block_over_xmpp() {
    // A top-level `for` block sent line by line, as an `if` block is.
    let mut rig = Rig::connected(true);
    told(&mut rig, "global crowd type list<string>");
    told(&mut rig, "global crowd add one two");
    assert_eq!(told(&mut rig, "for word in $globals.crowd"), ">");
    let wrong = told(&mut rig, "elif");
    assert!(wrong.starts_with("error: ") && wrong.ends_with("\n>"), "{wrong}");
    assert_eq!(told(&mut rig, "local n type int"), ">");
    assert_eq!(told(&mut rig, "say $locals.word"), ">");
    rig.calls();
    assert_eq!(told(&mut rig, "end for"), "ok");
    assert_eq!(rig.calls(), [Call::Say(0, 1, "one".into()), Call::Say(0, 1, "two".into())]);
    // Given up.
    assert_eq!(told(&mut rig, "for word in $globals.crowd"), ">");
    assert_eq!(
        told(&mut rig, "cancel"),
        "`for word in $globals.crowd` was given up; nothing was set"
    );
    // Without `in`, and `return` with no block open.
    let wrong = told(&mut rig, "for word $globals.crowd");
    assert!(wrong.starts_with("error: ") && wrong.contains("`for NAME in VALUE`"), "{wrong}");
    assert!(told(&mut rig, "return").starts_with("error: "));
    assert!(told(&mut rig, "help").contains("\nfor TEXT\n"));
}

#[test]
fn a_sub_written_over_xmpp_and_then_called() {
    let mut rig = Rig::connected(true);
    assert_eq!(told(&mut rig, "sub greet who:Avatar"), ">");
    let wrong = told(&mut rig, "im $ev.sender hello");
    assert!(
        wrong.starts_with("error: ") && wrong.contains("`$ev`") && wrong.ends_with("\n>"),
        "{wrong}"
    );
    assert_eq!(told(&mut rig, "im $params.who hello"), ">");
    assert_eq!(told(&mut rig, "end sub"), "sub greet: defined, 1 command");
    // Called without `call`.
    let called = told(&mut rig, &format!("greet {}", jane()));
    assert!(!called.starts_with("error: "), "{called}");
    assert_eq!(rig.calls(), [Call::Im(jane(), "hello".to_string())]);
    // The whole body, in the next message.
    assert_eq!(
        told(&mut rig, "sub wave who:Avatar -"),
        "send the body of the sub `wave` as the next message; `cancel` gives it up"
    );
    assert_eq!(
        told(&mut rig, "im $params.who hi\nim $params.who bye"),
        "sub wave: defined, 2 commands"
    );
    // A sub forgotten while it is written.
    rig.bot.module::<Gateway>().set_idle_limit(Duration::from_millis(200));
    told(&mut rig, "sub later");
    rig.next();
    let given_up = answer(&mut rig);
    assert!(given_up.starts_with("`sub later` was given up after "), "{given_up}");
}

#[test]
fn a_give_at_the_control_contact_is_the_command_as_typed() {
    use russel_protocol::inventory;
    let hat = inventory::Item {
        id: Uuid::from_bytes([0x4A; 16]),
        name: "Hat".to_string(),
        asset_type: inventory::ASSET_OBJECT,
        owner_mask: Some(inventory::PERM_MODIFY | inventory::PERM_TRANSFER),
        ..inventory::Item::default()
    };
    let mut rig = Rig::connected(true);
    rig.owner_sends(CONTROL, &format!("give {} \"Objects/Hat\"", jane()));
    let jobs = std::mem::take(&mut rig.bot.grid_mut().jobs);
    let [(id, _, inventory::What::Find(ref asked))] = jobs[..] else {
        panic!("one lookup of the item, got {jobs:?}")
    };
    assert_eq!(*asked, inventory::parse_ref("Objects/Hat").unwrap());
    inventory_answered(&mut rig.bot, id, Ok(inventory::Outcome::Found(hat.clone())));
    rig.next();
    assert_eq!(
        answer(&mut rig),
        format!(
            "gave \"Hat\" <{}> to {}; \"Hat\" cannot be copied and has left the avatar's inventory",
            hat.id,
            jane()
        )
    );
    assert_eq!(rig.calls(), [Call::Give(jane(), hat)]);
    // The wrong number of arguments: the form.
    rig.owner_sends(CONTROL, "give Jane Doe Objects/Hat");
    assert!(answer(&mut rig).contains("give AVATAR ITEM"));
    assert_eq!(rig.calls(), []);
}
