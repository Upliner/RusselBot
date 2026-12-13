//! The scripted handlers and the `autoreply` command driven through a
//! bot: what an instant message, an `im` command and the startup script
//! make of them, and what RLV and the placement have to do with it.

use russel_core::bot::testing::{asked, bot_with, collar, group_records, hear, ok, recorded, refused, says, script_is_over, send};
use russel_core::bot::{Bot, RLV_RECVIM_REPLY};

use russel_core::commands::testing::{Call, FakeGrid};
use russel_core::config::testing::{away, full, rlv_on, script};
use russel_core::config::Config;
use russel_core::control::Response;
use russel_protocol::names::Names;
use russel_protocol::session::{self, SessionEvent};
use std::time::Instant;
use uuid::Uuid;

pub(crate) mod autoaccept;
mod blocks;
mod casts;
mod chat;
mod commands;
mod comparisons;
mod counts;
mod dialogs;
mod empty;
mod find;
mod grid;
mod group_chat;
mod lazy;
mod lazy_lists;
mod loops;
mod money;
mod moved;
mod movement;
mod nearby;
mod objects;
#[path = "bot_tests/session.rs"]
mod own_events;
mod pace;
mod pay;
mod requests;
mod restored;
mod state;
mod subs;
mod templates;
mod timer;
mod variables;
mod writes;
mod zones;

/// A bot that has not logged in, with the handlers `rslbot` gives its
/// bot.
fn rslbot(config: Config) -> Bot {
    let handlers = crate::all(&config);
    bot_with(config, handlers)
}

/// A bot with `text` as its startup script, the head of the script
/// carried out.
fn scripted(config: Config, text: &str) -> Bot {
    let mut bot = rslbot(Config {
        startup: script(text),
        ..config
    });
    bot.startup_head(Instant::now()).unwrap();
    bot
}

// ---------------------------------------------------------- autoreply

/// A bot with the `[autoreply]` table of the config, on a simulator that
/// takes everything.
fn answering(config: Config) -> Bot {
    let mut bot = rslbot(Config {
        autoreply: Some(away()),
        ..config
    });
    bot.set_grid(FakeGrid::default());
    bot
}

fn jane_id() -> Uuid {
    Uuid::from_bytes([0x1a; 16])
}

fn im_from(id: Uuid, name: &str, text: &str) -> SessionEvent {
    SessionEvent::InstantMessage(session::Message {
        kind: "im".to_string(),
        source: session::Source::Avatar {
            id,
            name: name.to_string(),
        },
        sent_at: None,
        text: text.to_string(),
    })
}

fn janes(text: &str) -> SessionEvent {
    im_from(jane_id(), "Jane Doe", text)
}

/// The automatic answers sent since the last call.
fn answers(bot: &mut Bot) -> Vec<(Uuid, String)> {
    let calls = asked(bot);
    calls
        .into_iter()
        .filter_map(|call| match call {
            Call::AutoIm(to, text) => Some((to, text)),
            _ => None,
        })
        .collect()
}

fn pair(kind: &str, text: &str) -> (String, String) {
    (kind.to_string(), text.to_string())
}

fn in_builders(bot: &mut Bot) -> Uuid {
    let builders = russel_core::groups::testing::builders();
    let groups = vec![russel_core::groups::testing::member(builders, "Builders", 0, true)];
    hear(bot, SessionEvent::Groups(groups));
    builders
}

fn group_line(group: Uuid, text: &str) -> SessionEvent {
    SessionEvent::GroupChat {
        session: group,
        from: jane_id(),
        name: "Jane Doe".into(),
        text: text.into(),
    }
}

#[test]
fn an_instant_message_is_answered_once_within_the_pause() {
    let mut bot = answering(full());
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), [(jane_id(), "Away".to_string())]);
    assert_eq!(recorded(&mut bot), [pair("im", "hi"), pair("im_auto", "Away")]);
    hear(&mut bot, janes("hello?"));
    assert_eq!(answers(&mut bot), []);
    // Another avatar has a pause of its own.
    hear(&mut bot, im_from(Uuid::from_bytes([0x2b; 16]), "John Roe", "hi"));
    assert_eq!(answers(&mut bot).len(), 1);
}

#[test]
fn objects_the_grid_and_stored_messages_are_not_answered() {
    let mut bot = answering(full());
    let object = session::Message {
        kind: "object".to_string(),
        source: session::Source::Object {
            id: Some(Uuid::from_bytes([7; 16])),
            name: "Collar".to_string(),
            owner: jane_id(),
            group_owned: false,
        },
        sent_at: None,
        text: "locked".to_string(),
    };
    hear(&mut bot, SessionEvent::InstantMessage(object));
    let grid = session::Message {
        kind: "im".to_string(),
        source: session::Source::System {
            name: "Second Life".to_string(),
        },
        sent_at: None,
        text: "maintenance".to_string(),
    };
    hear(&mut bot, SessionEvent::InstantMessage(grid));
    let SessionEvent::InstantMessage(mut stored) = janes("earlier") else {
        unreachable!()
    };
    stored.sent_at = Some(1_700_000_000);
    hear(&mut bot, SessionEvent::InstantMessage(stored));
    assert_eq!(answers(&mut bot), []);
    assert_eq!(recorded(&mut bot).len(), 3);
    // The stored message started no pause.
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot).len(), 1);
}

#[test]
fn nothing_is_answered_without_an_autoreply_table() {
    let mut bot = rslbot(full());
    bot.set_grid(FakeGrid::default());
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), []);
    assert_eq!(recorded(&mut bot), [pair("im", "hi")]);
}

#[test]
fn an_answer_that_cannot_be_sent_is_not_recorded_and_starts_no_pause() {
    let mut bot = answering(full());
    bot.grid_mut().offline = true;
    hear(&mut bot, janes("hi"));
    assert_eq!(recorded(&mut bot), [pair("im", "hi")]);
    bot.grid_mut().offline = false;
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot).len(), 1);
}

#[test]
fn an_instant_message_on_command_starts_the_pause() {
    let mut bot = answering(full());
    ok(&mut bot, &format!("im\t{}\tone moment", jane_id()));
    bot.names_resolved(vec![], vec![jane_id()], Instant::now());
    assert!(bot.grid_mut().calls.iter().any(|call| matches!(call, Call::Im(..))));
    hear(&mut bot, janes("ok"));
    assert_eq!(answers(&mut bot), []);
}

#[test]
fn a_line_of_group_chat_gets_no_autoreply_and_changes_no_pause() {
    let mut bot = answering(full());
    let builders = in_builders(&mut bot);
    hear(&mut bot, group_line(builders, "say hello"));
    assert_eq!(answers(&mut bot), []);
    assert_eq!(group_records(&mut bot), [pair("chat", "say hello")]);
    // Her pause has not begun: her instant message is answered.
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), [(jane_id(), "Away".to_string())]);
}

#[test]
fn sendim_holds_an_autoreply_back_and_startim_does_not() {
    let mut bot = answering(rlv_on());
    ok(&mut bot, "rlv\tcmd\t@sendim=n");
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), []);
    assert_eq!(recorded(&mut bot), [pair("im", "hi")]);
    // Held back, the answer started no pause.
    ok(&mut bot, "rlv\tcmd\t@sendim=y,startim=n");
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), [(jane_id(), "Away".to_string())]);
}

#[test]
fn recvim_hides_a_message_and_rlv_answers_it() {
    let mut bot = answering(rlv_on());
    ok(&mut bot, "rlv\tcmd\t@recvim=n");
    hear(&mut bot, janes("are you there?"));
    assert_eq!(answers(&mut bot), [(jane_id(), RLV_RECVIM_REPLY.to_string())]);
    assert_eq!(
        recorded(&mut bot),
        [pair("im", "(blocked by RLV: recvim)"), pair("im_auto", RLV_RECVIM_REPLY)]
    );
    // Every blocked message is answered, and none starts a pause.
    hear(&mut bot, janes("hello?"));
    assert_eq!(answers(&mut bot), [(jane_id(), RLV_RECVIM_REPLY.to_string())]);
    ok(&mut bot, "rlv\tcmd\t@recvim=y");
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), [(jane_id(), "Away".to_string())]);
}

#[test]
fn recvim_answers_whether_autoreply_is_on_or_not() {
    let mut bot = rslbot(rlv_on());
    bot.set_grid(FakeGrid::default());
    ok(&mut bot, &format!("rlv\tcmd\t@recvimfrom:{}=n", jane_id()));
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), [(jane_id(), RLV_RECVIM_REPLY.to_string())]);
    hear(&mut bot, im_from(Uuid::from_bytes([0x2b; 16]), "John Roe", "hi"));
    assert_eq!(answers(&mut bot), []);
    let rule = format!("recvimfrom:{}", jane_id());
    assert_eq!(
        recorded(&mut bot),
        [
            pair("im", &format!("(blocked by RLV: {rule})")),
            pair("im_auto", RLV_RECVIM_REPLY),
            pair("im", "hi")
        ]
    );
    // With autoreply on, a hidden message gets the reply of RLV and not
    // the autoreply, and starts no pause.
    let mut bot = answering(rlv_on());
    ok(&mut bot, &format!("rlv\tcmd\t@recvimfrom:{}=n", jane_id()));
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), [(jane_id(), RLV_RECVIM_REPLY.to_string())]);
    hear(&mut bot, im_from(Uuid::from_bytes([0x2b; 16]), "John Roe", "hi"));
    assert_eq!(answers(&mut bot), [(Uuid::from_bytes([0x2b; 16]), "Away".to_string())]);
    assert!(ok(&mut bot, "autoreply\tstatus").ends_with("avatars in their pause: 1"));
}

#[test]
fn recvim_exceptions_rlv_off_objects_and_stored_messages() {
    let mut bot = answering(rlv_on());
    ok(&mut bot, &format!("rlv\tcmd\t@recvim=n,recvim:{}=add", jane_id()));
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), [(jane_id(), "Away".to_string())]);
    recorded(&mut bot);
    // A stored message is hidden, and not answered.
    let SessionEvent::InstantMessage(mut stored) = im_from(Uuid::from_bytes([0x2b; 16]), "John Roe", "earlier") else {
        unreachable!()
    };
    stored.sent_at = Some(1_700_000_000);
    hear(&mut bot, SessionEvent::InstantMessage(stored));
    assert_eq!(answers(&mut bot), []);
    assert_eq!(recorded(&mut bot), [pair("im", "(blocked by RLV: recvim)")]);
    // An object's message is not blocked.
    let object = session::Message {
        kind: "object".to_string(),
        source: session::Source::Object {
            id: Some(Uuid::from_bytes([7; 16])),
            name: "Collar".to_string(),
            owner: jane_id(),
            group_owned: false,
        },
        sent_at: None,
        text: "locked".to_string(),
    };
    hear(&mut bot, SessionEvent::InstantMessage(object));
    assert_eq!(recorded(&mut bot), [pair("object", "locked")]);
    // With RLV off nothing is blocked.
    ok(&mut bot, "rlv\tmode\toff");
    hear(&mut bot, im_from(Uuid::from_bytes([0x2b; 16]), "John Roe", "hi"));
    assert_eq!(answers(&mut bot), [(Uuid::from_bytes([0x2b; 16]), "Away".to_string())]);
    assert_eq!(recorded(&mut bot), [pair("im", "hi"), pair("im_auto", "Away")]);
}

#[test]
fn autoreply_command_changes_the_setting() {
    let mut bot = answering(full());
    assert_eq!(
        ok(&mut bot, "autoreply\tstatus"),
        "autoreply: on\nmessage: Away\npause: 2h\navatars in their pause: 0"
    );
    assert_eq!(
        ok(&mut bot, "autoreply\tmessage\tNew autoreply from the bot"),
        "autoreply: on, message: New autoreply from the bot"
    );
    assert_eq!(ok(&mut bot, "autoreply\tpause\t30m"), "autoreply pause: 30m");
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), [(jane_id(), "New autoreply from the bot".to_string())]);
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), []);
    assert!(ok(&mut bot, "autoreply\tstatus").ends_with("pause: 30m\navatars in their pause: 1"));
    assert_eq!(ok(&mut bot, "autoreply\trefresh"), "autoreply: forgot the pause of 1 avatar");
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot).len(), 1);
    assert_eq!(ok(&mut bot, "autoreply\toff"), "autoreply: off");
    assert_eq!(ok(&mut bot, "autoreply\toff"), "autoreply: already off; nothing changed");
    hear(&mut bot, im_from(Uuid::from_bytes([0x2b; 16]), "John Roe", "hi"));
    assert_eq!(answers(&mut bot), []);
    assert_eq!(ok(&mut bot, "autoreply\ton"), "autoreply: on");
    hear(&mut bot, im_from(Uuid::from_bytes([0x2b; 16]), "John Roe", "hi"));
    assert_eq!(
        answers(&mut bot),
        [(Uuid::from_bytes([0x2b; 16]), "New autoreply from the bot".to_string())]
    );
    assert_eq!(ok(&mut bot, "autoreply\trefresh"), "autoreply: forgot the pauses of 2 avatars");
}

#[test]
fn autoreply_command_refusals_change_nothing() {
    let mut plain = rslbot(full());
    assert!(refused(&mut plain, "autoreply\ton").contains("`autoreply message TEXT`"));
    assert!(ok(&mut plain, "autoreply\tstatus").starts_with("autoreply: off\nmessage: (none)\npause: 1h"));
    let mut bot = answering(full());
    let reason = refused(&mut bot, "autoreply\tpause\tsoon");
    assert!(
        reason.contains("`soon` is not a duration") && reason.contains("`1h30m`"),
        "{reason}"
    );
    assert!(refused(&mut bot, "autoreply\tmessage\t   ").contains("blank"));
    assert!(refused(&mut bot, &format!("autoreply\tmessage\t{}", "x".repeat(1024))).contains("1023"));
    assert_eq!(
        ok(&mut bot, "autoreply\tstatus"),
        "autoreply: on\nmessage: Away\npause: 2h\navatars in their pause: 0"
    );
}

#[test]
fn autoreply_command_is_never_refused_by_rlv_and_leaves_override_alone() {
    let mut bot = rslbot(rlv_on());
    ok(&mut bot, "rlv\tcmd\t@sendim=n,recvim=n,sendchat=n");
    ok(&mut bot, "rlv\tmode\toverride");
    assert_eq!(ok(&mut bot, "autoreply\tpause\t10m"), "autoreply pause: 10m");
    assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override"));
}

// ----------------------------------------------------- event handlers

fn john_id() -> Uuid {
    Uuid::from_bytes([0x2b; 16])
}

/// An avatar offers the bot a teleport; `lure` tells the offers apart.
fn teleport_offer(from: Uuid, name: &str, lure: u8) -> SessionEvent {
    SessionEvent::TeleportOffer {
        from,
        name: name.to_string(),
        lure: Uuid::from_bytes([lure; 16]),
        text: String::new(),
    }
}

/// An avatar offers the bot friendship.
fn friendship_offer(from: Uuid, name: &str, transaction: u8) -> SessionEvent {
    SessionEvent::FriendshipOffered {
        from,
        name: name.to_string(),
        transaction: Uuid::from_bytes([transaction; 16]),
        text: String::new(),
    }
}

fn johns(text: &str) -> SessionEvent {
    im_from(john_id(), "John Roe", text)
}

/// A bot on a simulator that takes everything, with the handlers the
/// lines of `script` make.
fn handling(config: Config, script: &str) -> Bot {
    let mut bot = scripted(config, script);
    bot.set_grid(FakeGrid::default());
    bot
}

/// The handler `greet`, which answers an avatar's instant message
/// with `hello`.
const GREET: &str = "handler greet event im:avatar\nhandler greet action im $ev.sender hello\nhandler greet enable\n";

/// The handlers that acted since the last look, with the event each
/// acted on.
fn acted(bot: &mut Bot) -> Vec<String> {
    let lines = bot.take_handler_lines();
    let acting = lines
        .iter()
        .filter_map(|line| line.strip_prefix("handler ")?.split_once(": acting on "));
    acting.map(|(handler, event)| format!("{handler} on {event}")).collect()
}

/// The plain instant messages sent since the last look.
fn plain(bot: &mut Bot) -> Vec<(Uuid, String)> {
    let calls = std::mem::take(&mut bot.grid_mut().calls);
    calls
        .into_iter()
        .filter_map(|call| match call {
            Call::Im(to, text) => Some((to, text)),
            _ => None,
        })
        .collect()
}

#[test]
fn handler_commands_work_between_logins_and_are_not_saved() {
    let mut bot = scripted(full(), GREET);
    assert_eq!(ok(&mut bot, "handler\tgreet\tdisable"), "handler greet: disabled");
    assert_eq!(
        ok(&mut bot, "handler\tgreet\trate\tlimit\t10"),
        "handler greet: rate limit 10 in 1m"
    );
    assert_eq!(ok(&mut bot, "handler\tlist"), "greet\tim:avatar\tdisabled");
    assert!(refused(&mut bot, "handler\tother\tenable").contains("`other`"));
    // None of it moved the avatar or touched what is held.
    assert!(!bot.is_manual());
    // A bot started again has the handlers its startup script makes.
    let mut again = scripted(full(), GREET);
    assert_eq!(ok(&mut again, "handler\tlist"), "greet\tim:avatar\tenabled");
    assert!(ok(&mut again, "handler\tgreet\tshow").contains("rate limit: 50 in 1m"));
    assert_eq!(ok(&mut rslbot(full()), "handler\tlist"), "there are no handlers");
}

#[test]
fn state_is_for_the_handler_command_and_state_position_is_not() {
    // Scenarios "State is for the handler command" and "State is not for
    // the handler command" of "Event names", through the bot.
    let mut bot = rslbot(full());
    let reason = refused(&mut bot, "handler\tx\tevent\tstate:position");
    assert!(reason.starts_with("`state:position` is no event; the events are "), "{reason}");
    assert!(reason.contains("`im:avatar`") && reason.contains("`state`,"), "{reason}");
    assert_eq!(ok(&mut bot, "handler\tlist"), "there are no handlers");
    assert_eq!(ok(&mut bot, "handler\tx\tevent\tstate"), "handler x: made, disabled, for state");
    assert_eq!(ok(&mut bot, "handler\tlist"), "x\tstate\tdisabled");
    // An existing handler can be changed to it, and a dependent one made
    // for it.
    ok(&mut bot, "handler\ty\tevent\tim");
    assert_eq!(ok(&mut bot, "handler\ty\tevent\tstate"), "handler y: event state");
    ok(&mut bot, "handler\ty\tevent\tim");
    ok(&mut bot, "handler\ty\taction\tim\tjane.doe\thi");
    let made = ok(&mut bot, "handler\ty\tpause\ton\tstate");
    assert!(made.starts_with("handler y:pause: made, enabled, for state"), "{made}");
}

const REQUEST_EVENTS: [&str; 7] = [
    "request:tp",
    "request:tprequest",
    "request:friend",
    "request:inventory",
    "request:group",
    "request:script",
    "request:experience",
];

#[test]
fn requests_are_not_for_the_handler_command() {
    let mut bot = rslbot(full());
    // Not an event yet.
    let reason = refused(&mut bot, "handler\tx\tevent\tsession:logout");
    assert!(reason.starts_with("`session:logout` is no event; the events are "), "{reason}");
    assert!(reason.contains("`im:avatar`") && reason.contains("`placed`"), "{reason}");
    // A name under `request` that is no event is refused, with a text
    // that lists the events, the seven `request` events among them.
    for name in ["request:money", "request:", "requests", "request:tp:now"] {
        let reason = refused(&mut bot, &format!("handler\tx\tevent\t{name}"));
        assert!(reason.starts_with(&format!("`{name}` is no event; the events are ")), "{reason}");
        for event in REQUEST_EVENTS.into_iter().chain(["request"]) {
            assert!(reason.contains(&format!("`{event}`")), "{name}: {reason}");
        }
    }
    assert_eq!(ok(&mut bot, "handler\tlist"), "there are no handlers");
    // Neither is it one a pause can be started on.
    ok(&mut bot, "handler\tx\tevent\tim");
    assert!(refused(&mut bot, "handler\tx\tpause\ton\trequest:money").contains("`request:money` is no event"));
}

#[test]
fn requests_are_for_the_handler_command() {
    let mut bot = rslbot(full());
    assert_eq!(
        ok(&mut bot, "handler\tx\tevent\trequest:tp"),
        "handler x: made, disabled, for request:tp"
    );
    assert_eq!(ok(&mut bot, "handler\ty\tevent\trequest"), "handler y: made, disabled, for request");
    assert_eq!(ok(&mut bot, "handler\tlist"), "x\trequest:tp\tdisabled\ny\trequest\tdisabled");
    // Every event of the family can have a handler of its own.
    for (place, event) in REQUEST_EVENTS.into_iter().enumerate() {
        ok(&mut bot, &format!("handler\th{place}\tevent\t{event}"));
    }
    // `x` is handed teleport offers only, and `y` every request that
    // begins to wait.
    bot.set_grid(FakeGrid::default());
    for name in ["x", "y"] {
        ok(&mut bot, &format!("handler\t{name}\taction\tim\t$ev.sender.person\tnoted"));
        ok(&mut bot, &format!("handler\t{name}\tenable"));
    }
    hear(&mut bot, teleport_offer(jane_id(), "Jane Doe", 1));
    assert_eq!(acted(&mut bot), ["x on request:tp", "y on request:tp"]);
    hear(&mut bot, friendship_offer(jane_id(), "Jane Doe", 2));
    assert_eq!(acted(&mut bot), ["y on request:friend"]);
}

#[test]
fn handler_commands_are_never_refused_by_rlv_and_leave_override_alone() {
    let mut bot = rslbot(rlv_on());
    ok(&mut bot, "rlv\tcmd\t@sendim=n,recvim=n,sendchat=n");
    ok(&mut bot, "rlv\tmode\toverride");
    for line in [
        "handler\tlist",
        "handler\tgreet\tevent\tim:avatar",
        "handler\tgreet\taction\tim\t$ev.sender\thello",
        "handler\tgreet\tenable",
        "handler\tgreet\tshow",
        "handler\tgreet\tpause\treset",
    ] {
        ok(&mut bot, line);
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override"), "{line}");
    }
}

#[test]
fn an_action_answers_inside_the_call_that_delivered_the_message() {
    let mut bot = handling(full(), GREET);
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), [(jane_id(), "hello".to_string())]);
    assert_eq!(recorded(&mut bot), [pair("im", "hi"), pair("im_auto", "hello")]);
    assert_eq!(acted(&mut bot), ["greet on im:avatar"]);
    // A handler acts on the events it is for and no other.
    let object = session::Message {
        kind: "object".to_string(),
        source: session::Source::Object {
            id: Some(Uuid::from_bytes([7; 16])),
            name: "Collar".to_string(),
            owner: jane_id(),
            group_owned: false,
        },
        sent_at: None,
        text: "locked".to_string(),
    };
    hear(&mut bot, SessionEvent::InstantMessage(object));
    assert_eq!(answers(&mut bot), []);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    // The placement mode is as it was.
    assert!(!bot.is_manual());
}

/// Handlers that write down which events fired: one for `im`, and
/// for `sent:im` one for what the operator sent as a plain message
/// and one for what a handler sent as an automatic response.
const WATCH: &str = "handler heard event im\nhandler heard action handler heard pause reset\nhandler heard enable\n\
     handler plain event sent:im\nhandler plain action handler plain pause reset\n\
     handler plain filter add $ev.by == operator\nhandler plain filter add $ev.auto == false\nhandler plain enable\n\
     handler auto event sent:im\nhandler auto action handler auto pause reset\n\
     handler auto filter add $ev.by == handler\nhandler auto filter add $ev.auto == true\nhandler auto enable\n";

#[test]
fn an_instant_message_fires_one_event_unless_rlv_blocks_it() {
    let mut bot = handling(rlv_on(), WATCH);
    hear(&mut bot, janes("hi"));
    assert_eq!(acted(&mut bot), ["heard on im:avatar"]);
    let object = session::Message {
        kind: "object".to_string(),
        source: session::Source::Object {
            id: None,
            name: "Collar".to_string(),
            owner: jane_id(),
            group_owned: false,
        },
        sent_at: None,
        text: "locked".to_string(),
    };
    hear(&mut bot, SessionEvent::InstantMessage(object));
    let grid = session::Message {
        kind: "im".to_string(),
        source: session::Source::System {
            name: "Second Life".to_string(),
        },
        sent_at: None,
        text: "maintenance".to_string(),
    };
    hear(&mut bot, SessionEvent::InstantMessage(grid));
    // A stored message fires as it is fetched.
    let SessionEvent::InstantMessage(mut stored) = janes("earlier") else {
        unreachable!()
    };
    stored.sent_at = Some(1_700_000_000);
    hear(&mut bot, SessionEvent::InstantMessage(stored));
    assert_eq!(acted(&mut bot), ["heard on im:object", "heard on im:system", "heard on im:avatar"]);
    // What `recvim` hides fires nothing, and neither does the reply
    // RLV viewers send in its place.
    ok(&mut bot, "rlv\tcmd\t@recvim=n");
    hear(&mut bot, janes("are you there?"));
    assert_eq!(answers(&mut bot), [(jane_id(), RLV_RECVIM_REPLY.to_string())]);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    // Chat of a group is no instant message event.
    let builders = in_builders(&mut bot);
    hear(&mut bot, group_line(builders, "hello"));
    assert_eq!(acted(&mut bot), [] as [String; 0]);
}

#[test]
fn an_im_command_fires_one_sent_event_when_the_message_goes_out() {
    let mut bot = handling(full(), &format!("{WATCH}{GREET}"));
    // The operator's message, to a name the grid resolves.
    let answer = send(&mut bot, "im\tJane Doe\tone moment");
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    let query = match &asked(&mut bot)[..] {
        [Call::Find(query, _)] => *query,
        other => panic!("{other:?}"),
    };
    bot.avatars_found(query, &[(jane_id(), "Jane Doe".into())], Instant::now());
    assert!(matches!(answer.try_recv(), Ok(Response::Ok(Some(_)))));
    assert_eq!(acted(&mut bot), ["plain on sent:im"]);
    // A handler's answer says so in `by` and `auto`.
    hear(&mut bot, janes("hi"));
    assert_eq!(acted(&mut bot), ["heard on im:avatar", "greet on im:avatar", "auto on sent:im"]);
    // A refused message fires nothing: the grid knows no such name.
    asked(&mut bot);
    let answer = send(&mut bot, "im\tNobody Here\thello");
    let query = match &asked(&mut bot)[..] {
        [Call::Find(query, _)] => *query,
        other => panic!("{other:?}"),
    };
    bot.avatars_found(query, &[], Instant::now());
    assert!(matches!(answer.try_recv(), Ok(Response::Error(_))));
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    recorded(&mut bot);
    // An automatic response by hand is the operator's and automatic.
    ok(&mut bot, &format!("im\t--type\tautoresponse\t{}\tback in an hour", jane_id()));
    assert_eq!(answers(&mut bot), [(jane_id(), "back in an hour".to_string())]);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    assert_eq!(recorded(&mut bot), [pair("im_auto", "back in an hour")]);
    // A test on the recipient's name holds for a name the bot knows.
    ok(&mut bot, "handler\tplain\tdisable");
    ok(&mut bot, "handler\tplain\tfilter\tadd\t$ev.to\t==\tjane.doe");
    ok(&mut bot, "handler\tplain\tenable");
    ok(&mut bot, &format!("im\t{}\tby uuid", jane_id()));
    ok(&mut bot, &format!("im\t{}\tby uuid", john_id()));
    assert_eq!(acted(&mut bot), ["plain on sent:im"]);
}

#[test]
fn a_handlers_plain_message_is_recorded_as_sent_on_command() {
    let script = "handler greet event im:avatar\nhandler greet action im --type regular $ev.sender hello\nhandler greet enable\n";
    let mut bot = handling(full(), script);
    hear(&mut bot, janes("hi"));
    assert_eq!(plain(&mut bot), [(jane_id(), "hello".to_string())]);
    assert_eq!(recorded(&mut bot), [pair("im", "hi"), pair("im_out", "hello")]);
}

#[test]
fn an_action_is_held_to_rlv_and_leaves_an_override_in_place() {
    let mut bot = handling(rlv_on(), GREET);
    says(&mut bot, &collar(), "@sendim=n");
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), []);
    let lines = bot.take_handler_lines();
    assert_eq!(lines[0], "handler greet: acting on im:avatar");
    let refused = &lines[1];
    assert!(
        refused.starts_with(&format!("handler greet: im Jane Doe <{}> hello refused: ", jane_id())),
        "{refused}"
    );
    assert!(refused.contains("sendim") && refused.contains("Collar"), "{refused}");
    assert_eq!(lines.len(), 2);
    assert_eq!(recorded(&mut bot), [pair("im", "hi")]);
    // An override is the operator's: the action does not use it up,
    // and is held back all the same.
    ok(&mut bot, "rlv\tmode\toverride");
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), []);
    assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override"));
    // `startim` does not hold back an answer.
    says(&mut bot, &collar(), "@sendim=y,startim=n");
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), [(jane_id(), "hello".to_string())]);
    assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override"));
}

#[test]
fn a_handler_is_handed_the_sent_event_of_its_own_answer() {
    let script = "handler greet event im:avatar\nhandler greet action im $ev.sender hello\n\
                  handler greet pause period 2h\nhandler greet pause key $ev.sender\n\
                  handler greet pause on sent:im $ev.to\nhandler greet enable\n";
    let mut bot = handling(full(), script);
    hear(&mut bot, janes("hi"));
    assert_eq!(acted(&mut bot), ["greet on im:avatar", "greet:pause on sent:im"]);
    assert!(ok(&mut bot, "handler\tgreet\tshow").contains("running: 1\n"));
    // The operator writes to John: his pause starts by the helper.
    ok(&mut bot, &format!("im\t{}\tone moment", john_id()));
    assert_eq!(acted(&mut bot), ["greet:pause on sent:im"]);
    answers(&mut bot);
    hear(&mut bot, johns("ok"));
    assert_eq!(answers(&mut bot), []);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    assert_eq!(
        ok(&mut bot, "handler\tgreet:pause\tshow").lines().last(),
        Some("  handler parent pause start $ev.to")
    );
}

#[test]
fn an_action_waits_for_a_name_the_grid_has_to_resolve() {
    let script = "handler tell event im:avatar\nhandler tell action im \"John Roe\" somebody wrote\n\
                  handler tell pause period 1h\nhandler tell enable\n";
    let mut bot = handling(full(), script);
    hear(&mut bot, janes("hi"));
    hear(&mut bot, janes("again"));
    // One firing at a time: one lookup, and the second message waits.
    let query = match &asked(&mut bot)[..] {
        [Call::Find(query, name)] if name == "john roe" => *query,
        other => panic!("{other:?}"),
    };
    assert_eq!(acted(&mut bot), ["tell on im:avatar"]);
    bot.avatars_found(query, &[(john_id(), "John Roe".into())], Instant::now());
    assert_eq!(answers(&mut bot), [(john_id(), "somebody wrote".to_string())]);
    // The pause started with the answer: the second firing found it.
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    assert!(ok(&mut bot, "handler\ttell\tshow").contains("running: 1\n"));
    // A name the grid does not know is a refusal in the log.
    ok(&mut bot, "handler\ttell\tdisable");
    ok(&mut bot, "handler\ttell\taction\tim\tNobody Here\thello");
    ok(&mut bot, "handler\ttell\tpause\treset");
    ok(&mut bot, "handler\ttell\tenable");
    hear(&mut bot, janes("hi"));
    let query = match &asked(&mut bot)[..] {
        [Call::Find(query, _)] => *query,
        other => panic!("{other:?}"),
    };
    bot.take_handler_lines();
    russel_core::commands::take_refusals();
    bot.avatars_found(query, &[], Instant::now());
    let lines = bot.take_handler_lines();
    assert!(lines[0].starts_with("handler tell: im Nobody Here hello refused: "), "{lines:?}");
    assert!(lines[0].contains("knows no avatar"), "{lines:?}");
    assert_eq!(russel_core::commands::take_refusals(), [] as [String; 0]);
}

#[test]
fn the_log_says_what_the_handlers_did_and_not_what_they_turned_away() {
    let script = "handler greet event im:avatar\nhandler greet action im $ev.sender $ev.sender.display_name.quick()\n\
                  handler greet filter add $ev.text == hi\nhandler greet rate limit 1\nhandler greet enable\n";
    let mut bot = handling(full(), script);
    hear(&mut bot, janes("hello"));
    assert_eq!(bot.take_handler_lines(), [] as [String; 0]);
    // The display name is not known yet: the firing is given up.
    hear(&mut bot, janes("hi"));
    assert_eq!(
        bot.take_handler_lines(),
        [
            "handler greet: acting on im:avatar",
            "handler greet: gave up on im:avatar: `$ev.sender.display_name.quick()` is absent"
        ]
    );
    assert_eq!(answers(&mut bot), []);
    // One more is over the rate limit.
    hear(&mut bot, janes("hi"));
    let lines = bot.take_handler_lines();
    assert!(
        lines[0].starts_with("handler greet: disabled by its rate limit of 1 in 1m"),
        "{lines:?}"
    );
    assert_eq!(
        ok(&mut bot, "handler\tlist"),
        "greet\tim:avatar\tdisabled by its rate limit of 1 in 1m"
    );
    // With the name known the answer goes out.
    bot.names_resolved(
        vec![(
            jane_id(),
            Names {
                legacy: "Jane Doe".into(),
                display: "JD".into(),
            },
        )],
        vec![],
        Instant::now(),
    );
    ok(&mut bot, "handler\tgreet\tenable");
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), [(jane_id(), "JD".to_string())]);
}

#[test]
fn handlers_are_set_up_by_the_head_of_the_startup_script() {
    let mut bot = handling(full(), GREET);
    assert!(script_is_over(&bot));
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), [(jane_id(), "hello".to_string())]);
    // A handler that cannot be enabled is a mistake in the config.
    let head = |text: &str| {
        let mut bot = rslbot(Config {
            startup: script(text),
            ..full()
        });
        bot.startup_head(Instant::now()).unwrap_err()
    };
    let error = head("handler greet event im:avatar\nhandler greet enable\n");
    assert_eq!(error.line, 2);
    assert!(error.reason.contains("action"), "{}", error.reason);
    let error = head("# handlers\nhandler greet event request:money\n");
    assert_eq!(error.line, 2);
    assert!(error.reason.contains("`im:avatar`"), "{}", error.reason);
    // An action of several commands is one quoted argument.
    let script = "handler greet event im:avatar\nhandler greet param message type string\n\
                  handler greet param message set back in an hour\n\
                  handler greet action \"\n  try im $ev.sender hello\n  im $ev.sender $params.message\n\"\n\
                  handler greet enable\n";
    let mut bot = handling(full(), script);
    assert!(ok(&mut bot, "handler\tgreet\tshow").ends_with("action:\n  try im $ev.sender hello\n  im $ev.sender $params.message"));
    hear(&mut bot, janes("hi"));
    assert_eq!(
        answers(&mut bot),
        [(jane_id(), "hello".to_string()), (jane_id(), "back in an hour".to_string())]
    );
}

// ----------------------------------------------- autoreply as a handler

const AUTOREPLY_SHOWN: &str = "handler autoreply: enabled\n\
     event: im:avatar\n\
     parameters:\n  message (string) = Away\n\
     filter:\n  1. $ev.offline == false\n\
     pause: 1h, key: $ev.sender, running: 0\n\
     rate limit: 50 in 1m\n\
     action:\n  im $ev.sender $params.message";

#[test]
fn the_first_autoreply_command_sets_the_handler_up() {
    let mut bot = rslbot(full());
    // `status` makes nothing.
    assert_eq!(
        ok(&mut bot, "autoreply\tstatus"),
        "autoreply: off\nmessage: (none)\npause: 1h\navatars in their pause: 0"
    );
    assert_eq!(ok(&mut bot, "handler\tlist"), "there are no handlers");
    // Neither does a form that is refused for what it says.
    assert!(refused(&mut bot, "autoreply\tpause\tsoon").contains("not a duration"));
    assert!(refused(&mut bot, "autoreply\tmessage\t  ").contains("blank"));
    assert_eq!(ok(&mut bot, "handler\tlist"), "there are no handlers");
    assert_eq!(ok(&mut bot, "autoreply\tmessage\tAway"), "autoreply: on, message: Away");
    assert_eq!(
        ok(&mut bot, "handler\tlist"),
        "autoreply\tim:avatar\tenabled\nautoreply:pause\tsent:im\tenabled"
    );
    assert_eq!(ok(&mut bot, "handler\tautoreply\tshow"), AUTOREPLY_SHOWN);
    assert_eq!(
        ok(&mut bot, "handler\tautoreply:pause\tshow").lines().last(),
        Some("  handler parent pause start $ev.to")
    );
    // The pause before the text: the handler is there, disabled.
    let mut bot = rslbot(full());
    assert_eq!(ok(&mut bot, "autoreply\tpause\t30m"), "autoreply pause: 30m");
    assert_eq!(
        ok(&mut bot, "handler\tlist"),
        "autoreply\tim:avatar\tdisabled\nautoreply:pause\tsent:im\tenabled, and not acting while `autoreply` is disabled"
    );
    assert!(ok(&mut bot, "handler\tautoreply\tshow").contains("pause: 30m, key: $ev.sender"));
    assert!(refused(&mut bot, "autoreply\ton").contains("`autoreply message TEXT`"));
    assert_eq!(
        ok(&mut bot, "autoreply\tstatus"),
        "autoreply: off\nmessage: (none)\npause: 30m\navatars in their pause: 0"
    );
    // The `[autoreply]` table of the config goes the same way.
    let mut bot = answering(full());
    assert_eq!(
        ok(&mut bot, "handler\tautoreply\tshow"),
        AUTOREPLY_SHOWN.replace("pause: 1h", "pause: 2h")
    );
}

#[test]
fn the_autoreply_command_and_the_handler_command_steer_one_handler() {
    let mut bot = answering(full());
    assert_eq!(
        ok(&mut bot, "handler\tautoreply\tpause\tperiod\t30m"),
        "handler autoreply: pause 30m"
    );
    assert!(ok(&mut bot, "autoreply\tstatus").contains("\npause: 30m\n"));
    ok(&mut bot, "handler\tautoreply\tdisable");
    assert!(ok(&mut bot, "autoreply\tstatus").starts_with("autoreply: off\nmessage: Away\n"));
    assert_eq!(ok(&mut bot, "autoreply\toff"), "autoreply: already off; nothing changed");
    // A handler that exists is kept as the operator has changed it.
    ok(&mut bot, "handler\tautoreply\tfilter\tadd\t$ev.sender\t!=\tjane.doe");
    assert_eq!(ok(&mut bot, "autoreply\tmessage\tBack soon"), "autoreply: on, message: Back soon");
    let shown = ok(&mut bot, "handler\tautoreply\tshow");
    assert!(shown.contains("  2. $ev.sender != jane.doe\n") && shown.contains("message (string) = Back soon\n"));
    // Only John is answered now.
    hear(&mut bot, janes("hi"));
    hear(&mut bot, johns("hi"));
    assert_eq!(answers(&mut bot), [(john_id(), "Back soon".to_string())]);
}

#[test]
fn a_handler_that_no_longer_fits_answers_with_its_own_error() {
    let mut bot = rslbot(full());
    ok(&mut bot, "handler\tautoreply\tevent\tim:avatar");
    let own = refused(&mut bot, "handler\tautoreply\tparam\tmessage\tset\tAway");
    assert_eq!(refused(&mut bot, "autoreply\tmessage\tAway"), own);
    assert!(own.contains("no parameter `message`"), "{own}");
    // The other forms are those of the handler too.
    assert_eq!(ok(&mut bot, "autoreply\tpause\t10m"), "autoreply pause: 10m");
    assert!(refused(&mut bot, "autoreply\ton").contains("no action"));
    assert_eq!(ok(&mut bot, "handler\tlist"), "autoreply\tim:avatar\tdisabled");
}

#[test]
fn the_rate_limit_switches_autoreply_off_until_it_is_switched_on() {
    let mut bot = answering(full());
    for number in 1..=51 {
        hear(&mut bot, im_from(Uuid::from_u128(number), &format!("Avatar {number}"), "hi"));
    }
    assert_eq!(answers(&mut bot).len(), 50);
    let status = ok(&mut bot, "autoreply\tstatus");
    assert!(
        status.starts_with("autoreply: off, switched off by its rate limit of 50 in 1m"),
        "{status}"
    );
    assert!(
        status.ends_with("\nmessage: Away\npause: 2h\navatars in their pause: 50"),
        "{status}"
    );
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), []);
    assert_eq!(ok(&mut bot, "autoreply\ton"), "autoreply: on");
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), [(jane_id(), "Away".to_string())]);
    assert!(ok(&mut bot, "autoreply\tstatus").starts_with("autoreply: on\n"));
    // The handler command raises the limit.
    assert_eq!(
        ok(&mut bot, "handler\tautoreply\trate\tlimit\t500"),
        "handler autoreply: rate limit 500 in 1m"
    );
}

#[test]
fn two_messages_at_once_get_one_autoreply() {
    let mut bot = answering(full());
    hear(&mut bot, janes("hi"));
    hear(&mut bot, janes("hello?"));
    assert_eq!(answers(&mut bot), [(jane_id(), "Away".to_string())]);
    assert_eq!(
        recorded(&mut bot),
        [pair("im", "hi"), pair("im_auto", "Away"), pair("im", "hello?")]
    );
}

#[test]
fn pauses_outlast_a_lost_session() {
    let mut bot = answering(full());
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot).len(), 1);
    let grid = bot.take_grid();
    bot.drop_session();
    bot.set_grid(grid.expect("the stand-in for the simulator"));
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), []);
    assert!(ok(&mut bot, "autoreply\tstatus").ends_with("avatars in their pause: 1"));
}

#[test]
fn an_im_sent_while_autoreply_is_off_starts_no_pause() {
    let mut bot = answering(full());
    ok(&mut bot, "autoreply\toff");
    ok(&mut bot, &format!("im\t{}\tone moment", jane_id()));
    ok(&mut bot, "autoreply\ton");
    hear(&mut bot, janes("ok"));
    assert_eq!(answers(&mut bot), [(jane_id(), "Away".to_string())]);
    // While it is on, the same message starts one.
    ok(&mut bot, &format!("im\t{}\tone moment", john_id()));
    hear(&mut bot, johns("ok"));
    assert_eq!(answers(&mut bot), []);
    assert!(ok(&mut bot, "autoreply\tstatus").ends_with("avatars in their pause: 2"));
}

#[test]
fn autoreply_changed_as_a_handler_answers_whom_its_filter_lets_through() {
    let mut bot = answering(full());
    for line in [
        "handler\tautoreply\tdisable",
        "handler\tautoreply\tfilter\tadd\t$ev.sender\t!=\tjane.doe",
        "handler\tautoreply\tenable",
    ] {
        ok(&mut bot, line);
    }
    hear(&mut bot, janes("hi"));
    hear(&mut bot, johns("hi"));
    assert_eq!(answers(&mut bot), [(john_id(), "Away".to_string())]);
    // Deleting the handler forgets the pauses, and autoreply is off.
    assert_eq!(
        ok(&mut bot, "handler\tautoreply\tdelete"),
        "handler autoreply: deleted, with autoreply:pause"
    );
    assert_eq!(
        ok(&mut bot, "autoreply\tstatus"),
        "autoreply: off\nmessage: (none)\npause: 1h\navatars in their pause: 0"
    );
}

// ------------------------------------------------- the startup script

#[test]
fn the_head_of_the_script_sets_what_the_deprecated_keys_set() {
    let mut scripted = scripted(full(), "# as the table below\nautoreply message Away\nautoreply pause 2h\n");
    let mut keyed = rslbot(Config {
        autoreply: Some(away()),
        ..full()
    });
    assert_eq!(ok(&mut scripted, "autoreply\tstatus"), ok(&mut keyed, "autoreply\tstatus"));
    assert_eq!(ok(&mut scripted, "handler\tlist"), ok(&mut keyed, "handler\tlist"));
    // None of it touched the placement, and nothing is left to run.
    assert!(!scripted.is_manual());
    assert!(script_is_over(&scripted));
}

#[test]
fn the_head_comes_after_the_deprecated_keys() {
    let mut bot = scripted(
        Config {
            autoreply: Some(away()),
            ..full()
        },
        "autoreply pause 30m\n",
    );
    assert_eq!(
        ok(&mut bot, "autoreply\tstatus"),
        "autoreply: on\nmessage: Away\npause: 30m\navatars in their pause: 0"
    );
}

#[test]
fn a_setting_command_refused_at_the_head_is_reported_with_its_line() {
    let head = |text: &str| {
        let mut bot = rslbot(Config {
            startup: script(text),
            ..full()
        });
        bot.startup_head(Instant::now()).unwrap_err()
    };
    let error = head("# one\n\nautoreply pause soon\n");
    assert_eq!(error.line, 3);
    assert!(error.reason.contains("not a duration"), "{}", error.reason);
    let error = head("autoreply on\n");
    assert!(error.reason.contains("autoreply message"), "{}", error.reason);
}

#[test]
fn a_handler_named_by_a_word_of_an_action_stops_the_bot_at_its_line() {
    // Scenario "A word of an action as a name", in a startup script.
    let mut bot = rslbot(Config {
        startup: script("handler greet event im\nhandler this event im\n"),
        ..full()
    });
    let error = bot.startup_head(Instant::now()).unwrap_err();
    assert_eq!(error.line, 2);
    assert!(error.reason.contains("`this` names no handler here"), "{}", error.reason);
}

/// A module that counts the times it is told the scripts changed.
#[derive(Default)]
struct ScriptsSeen(usize);

impl russel_core::module::Module for ScriptsSeen {
    fn interface(&self) -> russel_core::payments::Interface {
        russel_core::payments::Interface::Web
    }

    fn changed(&mut self, change: &russel_core::module::Change) {
        if matches!(change, russel_core::module::Change::Scripts) {
            self.0 += 1;
        }
    }

    fn event(
        &mut self,
        _event: Box<dyn std::any::Any + Send>,
        _view: &dyn russel_core::module::View,
    ) -> Option<russel_core::module::Asked> {
        None
    }

    fn as_any(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

/// How many times the `ScriptsSeen` module was told the scripts changed
/// since the last look, after the bot passed its changes on.
fn scripts_seen(bot: &mut Bot) -> usize {
    bot.pass_changes();
    std::mem::take(&mut bot.module::<ScriptsSeen>().0)
}

#[test]
fn a_module_is_told_when_a_command_or_an_action_changes_the_scripts() {
    let mut bot = handling(full(), "handler note event im:avatar\nhandler note action global x set 1\n");
    bot.add_module(Box::new(ScriptsSeen::default()));
    scripts_seen(&mut bot);
    assert_eq!(ok(&mut bot, "global\tx\ttype\tint"), "global x: made, of the type int");
    assert_eq!(scripts_seen(&mut bot), 1);
    // A read tells nothing.
    ok(&mut bot, "global");
    ok(&mut bot, "handler\tnote\tshow");
    assert_eq!(scripts_seen(&mut bot), 0);
    ok(&mut bot, "handler\tnote\tenable");
    scripts_seen(&mut bot);
    // The action's `global x set 1`.
    hear(&mut bot, janes("hi"));
    assert_eq!(acted(&mut bot), ["note on im:avatar"]);
    assert_eq!(scripts_seen(&mut bot), 1);
    assert_eq!(ok(&mut bot, "global\tx\tshow"), "x\tint\t1");
}
