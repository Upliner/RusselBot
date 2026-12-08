//! Local chat driven through a bot with the handlers of
//! `russel_handlers::all` on a stand-in for the simulator: a handler
//! that answers what is said nearby, what its line makes of RLV and of
//! the limits of `say`, the line coming back from the simulator, and
//! the `sent:chat` event of what the bot says. The README's example is
//! one of the scripts.

use super::requests::{line, readme_block};
use super::{acted, handling, jane_id, john_id, pair, rslbot};
use russel_core::bot::testing::{asked, collar, command, hear, ok, recorded, refused, says};
use russel_core::bot::Bot;
use russel_core::commands;
use russel_core::commands::testing::Call;
use russel_core::commands::{SAY, SHOUT};
use russel_core::config::testing::{full, rlv_on};
use russel_core::control::Response;
use russel_protocol::session::{self, SessionEvent};
use uuid::Uuid;

/// A line of local chat of this kind.
fn heard(kind: &str, source: session::Source, text: &str) -> SessionEvent {
    SessionEvent::Chat(session::Message {
        kind: kind.to_string(),
        source,
        sent_at: None,
        text: text.to_string(),
    })
}

fn avatar(id: Uuid, name: &str) -> session::Source {
    session::Source::Avatar {
        id,
        name: name.to_string(),
    }
}

/// Jane Doe says this at normal volume.
fn jane_says(text: &str) -> SessionEvent {
    heard("say", avatar(jane_id(), "Jane Doe"), text)
}

fn john_says(text: &str) -> SessionEvent {
    heard("say", avatar(john_id(), "John Roe"), text)
}

/// The simulator sends back to the avatar what it said on channel 0.
fn echo(bot: &mut Bot) {
    let own = bot.grid_mut().own;
    for call in asked(bot) {
        if let Call::Say(0, volume, text) = call {
            let kind = match volume {
                0 => "whisper",
                2 => "shout",
                _ => "say",
            };
            hear(bot, heard(kind, avatar(own, "sit bot"), &text));
        }
    }
}

/// A command of the operator's that is answered without a text, as
/// `say` is.
fn tell(bot: &mut Bot, line: &str) {
    assert_eq!(command(bot, line), Response::Ok(None), "{line}");
}

/// What the avatar said since the last look: channel, volume and text.
fn said(bot: &mut Bot) -> Vec<(i32, u8, String)> {
    let line = |call| match call {
        Call::Say(channel, volume, text) => Some((channel, volume, text)),
        _ => None,
    };
    asked(bot).into_iter().filter_map(line).collect()
}

/// A script of the startup script: the lines of `handlers`, each with
/// `handler ` in front.
fn script(handlers: &[&str]) -> String {
    let lines: Vec<String> = handlers.iter().map(|line| format!("handler {line}")).collect();
    lines.join("\n")
}

/// The handler `help` of the scenarios of "Chat in an action".
const HELP: [&str; 4] = [
    "help event chat:say",
    "help filter add $ev.text == !help",
    "help action say I answer !help and !time",
    "help enable",
];

#[test]
fn chat_is_for_the_handler_command() {
    // Scenario "Chat is for the handler command" of "Event names".
    let mut bot = rslbot(full());
    assert_eq!(
        ok(&mut bot, "handler\tx\tevent\tchat:say"),
        "handler x: made, disabled, for chat:say"
    );
    assert_eq!(ok(&mut bot, "handler\ty\tevent\tchat"), "handler y: made, disabled, for chat");
    assert_eq!(
        ok(&mut bot, "handler\tz\tevent\tsent:chat"),
        "handler z: made, disabled, for sent:chat"
    );
    // Scenario "Not an event yet".
    let reason = refused(&mut bot, "handler\tx\tevent\tsession:logout");
    assert!(reason.starts_with("`session:logout` is no event; the events are "), "{reason}");
    for name in ["`chat`", "`chat:say`", "`chat:direct`", "`sent:chat`", "`sent:im`"] {
        assert!(reason.contains(name), "{name}: {reason}");
    }
    // `x` is handed what is said at normal volume only, and `y` every
    // line of local chat that fires an event.
    let mut bot = handling(
        full(),
        &script(&[
            "x event chat:say",
            "x action handler x pause reset",
            "x enable",
            "y event chat",
            "y action handler y pause reset",
            "y enable",
        ]),
    );
    hear(&mut bot, jane_says("hello"));
    assert_eq!(acted(&mut bot), ["x on chat:say", "y on chat:say"]);
    hear(&mut bot, heard("shout", avatar(jane_id(), "Jane Doe"), "over here"));
    let ticker = session::Source::Object {
        id: Some(Uuid::from_bytes([0x71; 16])),
        name: "Ticker".to_string(),
        owner: jane_id(),
        group_owned: false,
    };
    hear(&mut bot, heard("direct", ticker, "tick"));
    assert_eq!(acted(&mut bot), ["y on chat:shout", "y on chat:direct"]);
}

#[test]
fn an_answer_in_chat() {
    // Scenario "An answer in chat" of "Chat in an action".
    let mut bot = handling(full(), &script(&HELP));
    hear(&mut bot, jane_says("!help"));
    assert_eq!(said(&mut bot), [(0, SAY, "I answer !help and !time".to_string())]);
    assert_eq!(acted(&mut bot), ["help on chat:say"]);
    // What is not asked for is not answered, and the line is in the
    // message log either way.
    hear(&mut bot, jane_says("hello"));
    assert_eq!(said(&mut bot), []);
    assert_eq!(recorded(&mut bot), [pair("say", "!help"), pair("say", "hello")]);
}

#[test]
fn a_value_in_the_line() {
    // Scenario "A value in the line" of "Chat in an action".
    let lines = [
        "greet event chat:say",
        "greet action shout Welcome, $ev.sender.name",
        "greet enable",
    ];
    let mut bot = handling(full(), &script(&lines));
    hear(&mut bot, jane_says("hi"));
    assert_eq!(said(&mut bot), [(0, SHOUT, "Welcome, Jane Doe".to_string())]);
    // Scenario "A channel" of "The channel of an action's chat", and
    // "A value that looks like a channel".
    let lines = [
        "door event chat:say",
        "door filter add $ev.text == knock",
        "door action say /5 open $ev.sender.name",
        "door enable",
        "parrot event chat:say",
        "parrot filter add $ev.text != knock",
        "parrot action say $ev.text",
        "parrot enable",
    ];
    let mut bot = handling(full(), &script(&lines));
    hear(&mut bot, jane_says("knock"));
    assert_eq!(said(&mut bot), [(5, SAY, "open Jane Doe".to_string())]);
    hear(&mut bot, jane_says("/1 unlock"));
    assert_eq!(said(&mut bot), [(0, SAY, "/1 unlock".to_string())]);
    // The operator's `//` is the channel of the operator's own `say`.
    tell(&mut bot, "say\t/7 first");
    hear(&mut bot, jane_says("knock"));
    tell(&mut bot, "say\t//second");
    assert_eq!(
        said(&mut bot),
        [
            (7, SAY, "first".to_string()),
            (5, SAY, "open Jane Doe".to_string()),
            (7, SAY, "second".to_string())
        ]
    );
}

#[test]
fn a_line_too_long() {
    // Scenario "A line too long" of "Chat in an action": 1020 bytes and
    // the ten of `You said: ` are more than a line holds.
    let lines = ["echo event chat:say", "echo action say You said: $ev.text", "echo enable"];
    let mut bot = handling(full(), &script(&lines));
    hear(&mut bot, jane_says(&"x".repeat(1020)));
    assert_eq!(said(&mut bot), []);
    let lines = bot.take_handler_lines();
    assert_eq!(lines[0], "handler echo: acting on chat:say");
    assert!(lines[1].starts_with("handler echo: say You said: xxxx"), "{lines:?}");
    assert!(
        lines[1].ends_with("x refused: the text is 1030 bytes long; the limit is 1023"),
        "{lines:?}"
    );
    assert_eq!(lines.len(), 2);
    // The action has failed: no pause started, and a line that fits is
    // said.
    assert!(ok(&mut bot, "handler\techo\tshow").contains("running: 0\n"));
    hear(&mut bot, jane_says("hello"));
    assert_eq!(said(&mut bot), [(0, SAY, "You said: hello".to_string())]);
}

#[test]
fn held_back_by_rlv() {
    // Scenario "Held back by RLV" of "Chat in an action".
    let lines = ["help event chat:say", "help action say hello", "help enable"];
    let mut bot = handling(rlv_on(), &script(&lines));
    says(&mut bot, &collar(), "@sendchat=n");
    commands::take_refusals();
    hear(&mut bot, jane_says("hi"));
    assert_eq!(said(&mut bot), []);
    let lines = bot.take_handler_lines();
    assert_eq!(lines[0], "handler help: acting on chat:say");
    assert_eq!(
        lines[1],
        format!("handler help: say hello refused: sendchat, held by Collar <{}>", collar().id)
    );
    assert_eq!(lines.len(), 2);
    // The handlers write the refusal: the bot has no line of its own.
    assert_eq!(commands::take_refusals(), [] as [String; 0]);
    // It is never the command an override lets through, which stays.
    ok(&mut bot, "rlv\tmode\toverride");
    hear(&mut bot, jane_says("hi"));
    assert_eq!(said(&mut bot), []);
    assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override"));
    // On another channel the line goes out, and RLV redirects one for
    // channel 0 as it redirects the operator's.
    ok(&mut bot, "rlv\tmode\ton");
    for form in ["disable", "action\tsay\t/5\thello", "enable"] {
        ok(&mut bot, &format!("handler\thelp\t{form}"));
    }
    hear(&mut bot, jane_says("hi"));
    assert_eq!(said(&mut bot), [(5, SAY, "hello".to_string())]);
    says(&mut bot, &collar(), "@sendchat=y,redirchat:8=add");
    for form in ["disable", "action\tsay\thello", "enable"] {
        ok(&mut bot, &format!("handler\thelp\t{form}"));
    }
    hear(&mut bot, jane_says("hi"));
    assert_eq!(said(&mut bot), [(8, SAY, "hello".to_string())]);
}

#[test]
fn a_handlers_line() {
    // Scenario "A handler's line" of "An action's chat in the operator
    // log": `handler` in place of `control`.
    let lines = ["help event chat:say", "help action say hello", "help enable"];
    let mut bot = handling(full(), &script(&lines));
    commands::take_log();
    hear(&mut bot, jane_says("hi"));
    let log = commands::take_log();
    assert_eq!(log, ["handler help: acting on chat:say", "handler: said on channel 0: hello"]);
    // The operator's own line is what it was.
    tell(&mut bot, "say\thello");
    assert_eq!(commands::take_log(), ["control: said on channel 0: hello"]);
}

#[test]
fn what_a_handler_said() {
    // Scenario "What a handler said" of "Chat that fires no event": the
    // `hello` the simulator sends back hands `greet` no event.
    let lines = ["greet event chat:say", "greet action say hello", "greet enable"];
    let mut bot = handling(full(), &script(&lines));
    hear(&mut bot, jane_says("hi"));
    assert_eq!(acted(&mut bot), ["greet on chat:say"]);
    echo(&mut bot);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    assert_eq!(said(&mut bot), []);
    // The line is recorded as heard, like anyone else's.
    assert_eq!(recorded(&mut bot), [pair("say", "hi"), pair("say", "hello")]);
    // What the operator says comes back the same way, and a handler
    // that repeats everything repeats neither.
    let lines = ["parrot event chat", "parrot action say $ev.text", "parrot enable"];
    let mut bot = handling(full(), &script(&lines));
    tell(&mut bot, "say\thello");
    echo(&mut bot);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    hear(&mut bot, john_says("hello"));
    echo(&mut bot);
    assert_eq!(acted(&mut bot), ["parrot on chat:say"]);
}

#[test]
fn line_of_a_handler() {
    // Scenario "Line of a handler" of "Sent chat events": one
    // `sent:chat` event with `by` as `handler`, and for the operator's
    // line one with `by` as `operator`.
    let lines = [
        "greet event chat:say",
        "greet action say hello",
        "greet enable",
        "mine event sent:chat",
        "mine filter add $ev.by == handler",
        "mine filter add $ev.auto == false",
        "mine action handler mine pause reset",
        "mine enable",
        "yours event sent:chat",
        "yours filter add $ev.by == operator",
        "yours action handler yours pause reset",
        "yours enable",
    ];
    let mut bot = handling(full(), &script(&lines));
    hear(&mut bot, jane_says("hi"));
    assert_eq!(acted(&mut bot), ["greet on chat:say", "mine on sent:chat"]);
    tell(&mut bot, "say\thello there");
    assert_eq!(acted(&mut bot), ["yours on sent:chat"]);
    // A refused line is no event.
    bot.grid_mut().offline = true;
    refused(&mut bot, "say\thello");
    assert_eq!(acted(&mut bot), [] as [String; 0]);
}

#[test]
fn a_field_of_the_other_sent_event() {
    // Scenario "A field of the other sent event" of "Sent chat events":
    // `to` is absent and `channel` is `0` for the line, `to` is Jane Doe
    // and `channel` is absent for the message. `to` of the family is an
    // avatar or a group, so a test and a pause key narrow it.
    let lines = [
        "line event sent",
        "line filter add $ev.channel == 0",
        "line action handler line pause reset",
        "line enable",
        "message event sent",
        "message filter add $ev.to.Avatar == jane.doe",
        "message action handler message pause reset",
        "message enable",
        "keyed event sent",
        "keyed pause key $ev.to.Avatar",
        "keyed action handler keyed pause reset",
        "keyed enable",
    ];
    let mut bot = handling(full(), &script(&lines));
    tell(&mut bot, "say\thello");
    assert_eq!(
        bot.take_handler_lines(),
        [
            "handler line: acting on sent:chat",
            "handler keyed: gave up on sent:chat: `$ev.to.Avatar` is absent"
        ]
    );
    assert_eq!(said(&mut bot), [(0, SAY, "hello".to_string())]);
    // The grid names the recipient, so the test against a name holds.
    let answer = russel_core::bot::testing::send(&mut bot, "im\tJane Doe\thello");
    let query = match &asked(&mut bot)[..] {
        [Call::Find(query, name)] if name == "jane doe" => *query,
        other => panic!("{other:?}"),
    };
    bot.avatars_found(query, &[(jane_id(), "Jane Doe".into())], std::time::Instant::now());
    assert!(answer.try_recv().is_ok());
    assert_eq!(acted(&mut bot), ["message on sent:im", "keyed on sent:im"]);
    // A handler for `sent:im` reads its recipient as it always did.
    let lines = [
        "seen event sent:im",
        "seen pause key $ev.to",
        "seen action handler seen pause reset",
        "seen enable",
    ];
    let mut bot = handling(full(), &script(&lines));
    tell(&mut bot, "say\thello");
    assert_eq!(bot.take_handler_lines(), [] as [String; 0]);
    ok(&mut bot, &format!("im\t{}\thello", jane_id()));
    assert_eq!(acted(&mut bot), ["seen on sent:im"]);
}

#[test]
fn a_channel() {
    // Scenario "A channel" of "Scalar types".
    let mut bot = rslbot(full());
    for form in [
        "event\tsent:chat",
        "action\thandler\tcount\tpause\treset",
        "filter\tadd\t$ev.channel\t==\t-5",
    ] {
        ok(&mut bot, &format!("handler\tcount\t{form}"));
    }
    ok(&mut bot, "handler\tcount\tenable");
    ok(&mut bot, "handler\tcount\tdisable");
    ok(&mut bot, "handler\tcount\tfilter\tclear");
    ok(&mut bot, "handler\tcount\tfilter\tadd\t$ev.channel\t==\tpublic");
    let reason = refused(&mut bot, "handler\tcount\tenable");
    assert!(reason.contains("`public`") && reason.contains("`channel`"), "{reason}");
    // It is no type of a parameter.
    let reason = refused(&mut bot, "handler\tcount\tparam\tc\ttype\tchannel");
    assert!(reason.contains("`channel` is no type of a variable"), "{reason}");
}

#[test]
fn channels() {
    // Scenario "Channels" of "Order of values": the test holds for
    // `say /5 open`, and not for `say hello`.
    let lines = [
        "count event sent:chat",
        "count filter add $ev.channel > 0",
        "count action handler count pause reset",
        "count enable",
    ];
    let mut bot = handling(full(), &script(&lines));
    tell(&mut bot, "say\t/5 open");
    assert_eq!(acted(&mut bot), ["count on sent:chat"]);
    tell(&mut bot, "say\thello");
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    assert_eq!(said(&mut bot), [(5, SAY, "open".to_string()), (0, SAY, "hello".to_string())]);
}

// ------------------------------------------------- the README's example

#[test]
fn the_readmes_handler_for_chat_does_what_the_readme_says() {
    let lines = readme_block("startup = '''\nhandler help event chat:say\n");
    assert_eq!(lines.len(), 7, "{lines:?}");
    let mut bot = handling(full(), &lines.join("\n"));
    commands::take_log();
    hear(&mut bot, jane_says("!help"));
    assert_eq!(said(&mut bot), [(0, SAY, "I answer !help and !time".to_string())]);
    // The lines the README quotes from the log.
    let readme: &str = include_str!("../../../../README.md");
    let log = commands::take_log();
    assert_eq!(
        log,
        [
            "handler help: acting on chat:say",
            "handler: said on channel 0: I answer !help and !time"
        ]
    );
    for written in &log {
        assert!(readme.contains(&format!("\n{written}\n")), "the README does not quote: {written}");
    }
    // Once a minute for the same person, and at once for another.
    hear(&mut bot, jane_says("!help"));
    assert_eq!(said(&mut bot), []);
    hear(&mut bot, john_says("!help"));
    assert_eq!(said(&mut bot).len(), 1);
    hear(&mut bot, john_says("hello"));
    assert_eq!(said(&mut bot), []);
    // The tests on a sent line, and the two actions, are ones `enable`
    // takes.
    let tests = readme_block("handler count filter add $ev.channel > 0\n");
    assert_eq!(tests.len(), 2, "{tests:?}");
    let actions = readme_block("handler door action say /5 open $ev.sender.name\n");
    assert_eq!(actions.len(), 2, "{actions:?}");
    for text in ["handler count event sent:chat", "handler count action handler count pause reset"] {
        ok(&mut bot, &line(text));
    }
    for text in ["handler door event chat:say", "handler parrot event chat:say"] {
        ok(&mut bot, &line(text));
    }
    for text in tests.iter().chain(&actions) {
        ok(&mut bot, &line(text));
    }
    for name in ["count", "door", "parrot"] {
        ok(&mut bot, &line(&format!("handler {name} enable")));
    }
    // The refusal the README quotes, but for the collar's UUID.
    let quoted = "handler help: say hello refused: sendchat, held by Collar <...>";
    assert!(readme.contains(&format!("\n{quoted}\n")), "the README does not quote: {quoted}");
}
