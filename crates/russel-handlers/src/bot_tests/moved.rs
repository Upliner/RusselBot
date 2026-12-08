//! Handlers for the `moved` events and for `placement`, driven through a
//! bot with the handlers of `russel_handlers::all` on a stand-in for the
//! simulator: the bot holds its seat in `Target`, as the handler that
//! holds the placement put it there; the operator, that handler, a
//! scripted handler and the rules of `perms` move the avatar, and
//! handlers for the two events are handed what they did.

use super::movement::{arrive, chair, mode, refusals, seat, teleport, teleported, HERE};
use super::{acted, jane_id, janes, teleport_offer};
use russel_core::bot::testing::{asked, hear, looks, ok, send, serve, Around};
use russel_core::bot::Bot;
use russel_core::commands::testing::{Call, FakeGrid};
use russel_core::config::testing::{full, script, PERSIST_CFG};
use russel_core::config::Config;
use russel_core::events::{Event, Moved, SentBy};
use russel_core::handler::testing::{recording, Recording};
use russel_protocol::session::SessionEvent;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Jane Doe's UUID, as a startup script writes it.
const JANE: &str = "1a1a1a1a-1a1a-1a1a-1a1a-1a1a1a1a1a1a";

fn bench() -> Uuid {
    Uuid::from_bytes([0xbe; 16])
}

/// The same with one expression for its filter.
fn watching_expression(name: &str, event: &str, expression: &str) -> Vec<String> {
    let mut lines = watching(name, event, &[]);
    lines.insert(1, format!("handler {name} filter expression {expression}"));
    lines
}

/// The lines that make `name` for `event` with these filter tests, whose
/// action tells Jane the event's type, and enable it.
fn watching(name: &str, event: &str, tests: &[&str]) -> Vec<String> {
    let mut lines = vec![format!("handler {name} event {event}")];
    lines.extend(tests.iter().map(|test| format!("handler {name} filter add {test}")));
    lines.push(format!("handler {name} action im {JANE} $ev.type"));
    lines.push(format!("handler {name} enable"));
    lines
}

/// A bot with this startup script whose avatar sits on the config's
/// chair in `Target`, held there; and a recording handler written in Rust
/// after the others, which is handed the `moved` and `placement` events.
fn held(script_lines: &[String]) -> (Bot, Recording) {
    let config = Config {
        startup: script(&script_lines.join("\n")),
        persist: PERSIST_CFG,
        ..full()
    };
    let mut handlers = crate::all(&config);
    let (handler, got) = recording("rust", &["moved:tp", "moved:sit", "moved:stand", "placement"]);
    handlers.push(handler);
    let mut bot = russel_core::bot::testing::bot_with(config, handlers);
    bot.set_grid(FakeGrid::default());
    bot.startup_head(Instant::now()).unwrap();
    serve(&mut bot, Instant::now());
    arrive(&mut bot, "Target");
    asked(&mut bot);
    seat(&mut bot, "Target", chair());
    assert_eq!(mode(&mut bot), "holding");
    asked(&mut bot);
    bot.take_handler_lines();
    russel_core::commands::take_log();
    got.events();
    (bot, got)
}

/// The `moved` events the recording handler was handed since the last
/// look.
fn moves(got: &Recording) -> Vec<Moved> {
    let moved = |event| match event {
        Event::Moved(moved) => Some(moved),
        _ => None,
    };
    got.events().into_iter().filter_map(moved).collect()
}

/// The texts of the messages sent to Jane since the last look.
fn told(bot: &mut Bot) -> Vec<String> {
    let calls = asked(bot);
    let texts = calls.into_iter().filter_map(|call| match call {
        Call::AutoIm(to, text) | Call::Im(to, text) if to == jane_id() => Some(text),
        _ => None,
    });
    texts.collect()
}

// ------------------------------------------------ the operator's movements

#[test]
fn each_movement_of_the_operator_is_one_event() {
    let script = [watching("watch", "moved", &[]), watching("ops", "moved", &["$ev.by == operator"])].concat();
    let (mut bot, got) = held(&script);
    send(&mut bot, "tp\t128\t128\t25\tHome");
    assert_eq!(acted(&mut bot), ["watch on moved:tp", "ops on moved:tp"]);
    let calls = asked(&mut bot);
    assert!(calls.contains(&teleport("Home", HERE)), "{calls:?}");
    let [moved] = &moves(&got)[..] else { panic!() };
    assert_eq!((moved.by, &moved.handler, &moved.sender), (SentBy::Operator, &None, &None));
    teleported(&mut bot, "Home");
    asked(&mut bot);
    bot.take_handler_lines();
    got.events();
    for (line, name) in [
        (format!("sit\t{}", bench()), "moved:sit"),
        ("sit\tground".to_string(), "moved:sit"),
        ("stand".to_string(), "moved:stand"),
    ] {
        send(&mut bot, &line);
        assert_eq!(acted(&mut bot), [format!("watch on {name}"), format!("ops on {name}")], "{line}");
        let found = moves(&got);
        let [moved] = &found[..] else { panic!("{line}: {found:?}") };
        assert_eq!(moved.by, SentBy::Operator, "{line}");
        asked(&mut bot);
    }
    assert_eq!(refusals(&mut bot), [] as [String; 0]);
}

#[test]
fn a_step_of_the_handler_that_holds_the_placement() {
    let script = [
        watching("own", "moved", &["$ev.handler == placement"]),
        watching_expression("others", "moved", "$ev.handler is null or $ev.handler != placement"),
    ]
    .concat();
    let (mut bot, got) = held(&script);
    // The avatar is unseated: the bot puts it back on its chair.
    hear(&mut bot, SessionEvent::Standing);
    looks(&mut bot, Some(Around::standing("Target", HERE)));
    serve(&mut bot, Instant::now() + Duration::from_secs(60));
    let calls = asked(&mut bot);
    assert!(calls.contains(&Call::Sit(chair())), "{calls:?}");
    assert_eq!(acted(&mut bot), ["own on moved:sit"]);
    let found = moves(&got);
    let [moved] = &found[..] else { panic!("{found:?}") };
    assert_eq!((moved.by, moved.handler.as_deref()), (SentBy::Handler, Some("placement")));
    assert_eq!(mode(&mut bot), "holding");
}

// ----------------------------------------------------- what an action causes

#[test]
fn a_handlers_own_movement() {
    // Scenario "A handler's own movement" of "What an action causes".
    let club = [
        "handler club event region:entered".to_string(),
        "handler club filter add $ev.region == Home".to_string(),
        "handler club action tp 128 128 25 Club".to_string(),
        "handler club enable".to_string(),
    ];
    let script = [club.to_vec(), watching("watch", "moved", &["$ev.handler == club"])].concat();
    let (mut bot, got) = held(&script);
    send(&mut bot, "tp\t128\t128\t25\tHome");
    asked(&mut bot);
    teleported(&mut bot, "Home");
    let calls = asked(&mut bot);
    assert!(calls.contains(&teleport("Club", HERE)), "{calls:?}");
    assert_eq!(acted(&mut bot), ["club on region:entered", "watch on moved:tp"]);
    let found = moves(&got);
    let [_, moved] = &found[..] else { panic!("{found:?}") };
    assert_eq!((moved.by, moved.handler.as_deref()), (SentBy::Handler, Some("club")));
    // Its arrival is held back from `club`: no second teleport.
    teleported(&mut bot, "Club");
    assert_eq!(asked(&mut bot), []);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
}

#[test]
fn the_mode_after_a_handlers_movement() {
    // Scenario "The mode after a handler's movement" of "What an action
    // causes".
    let club = [
        "handler club event im:avatar".to_string(),
        "handler club filter add $ev.text == \"go club\"".to_string(),
        "handler club action tp 128 128 25 Club".to_string(),
        "handler club enable".to_string(),
    ];
    let script = [
        club.to_vec(),
        watching("mode", "placement", &["$ev.mode == manual"]),
        watching("log", "region:entered", &[]),
    ]
    .concat();
    let (mut bot, got) = held(&script);
    hear(&mut bot, janes("go club"));
    assert_eq!(acted(&mut bot), ["club on im:avatar", "mode on placement"]);
    let calls = asked(&mut bot);
    assert!(calls.contains(&teleport("Club", HERE)), "{calls:?}");
    assert!(calls.contains(&Call::AutoIm(jane_id(), "placement".to_string())), "{calls:?}");
    assert_eq!(mode(&mut bot), "manual");
    let placements: Vec<_> = got.events().into_iter().filter(|event| event.name() == "placement").collect();
    assert_eq!(placements.len(), 1, "{placements:?}");
    // The `region:entered` of that teleport is still held back from `log`.
    teleported(&mut bot, "Club");
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    assert_eq!(told(&mut bot), [] as [String; 0]);
}

#[test]
fn an_offer_accepted_by_the_rules() {
    let script = watching("accepted", "moved:tp", &["$ev.handler == accept-tp"]);
    let (mut bot, got) = held(&script);
    ok(&mut bot, "perms\tautoaccept\ttp\tall");
    hear(&mut bot, teleport_offer(jane_id(), "Jane Doe", 3));
    let calls = asked(&mut bot);
    assert!(calls.contains(&Call::AcceptTp(Uuid::from_bytes([3; 16]))), "{calls:?}");
    let acting = acted(&mut bot);
    assert!(acting.contains(&"accepted on moved:tp".to_string()), "{acting:?}");
    let found = moves(&got);
    let [moved] = &found[..] else { panic!("{found:?}") };
    assert_eq!((moved.by, moved.handler.as_deref()), (SentBy::Handler, Some("accept-tp")));
    assert_eq!(moved.to, None);
}

// --------------------------------------------- handlers for the placement

#[test]
fn a_handler_for_the_placement_brings_the_avatar_back_once() {
    let script = [
        "handler keep event placement".to_string(),
        "handler keep filter add $ev.mode == manual".to_string(),
        "handler keep action home".to_string(),
        "handler keep enable".to_string(),
    ];
    let (mut bot, got) = held(&script);
    send(&mut bot, "stand");
    assert_eq!(acted(&mut bot), ["keep on placement"]);
    assert_eq!(mode(&mut bot), "holding");
    // Two `placement` events: `manual` of the stand, `holding` of the
    // `home`, which does not fire `keep` again.
    let modes: Vec<_> = got
        .events()
        .into_iter()
        .filter_map(|event| match event {
            Event::Placement(change) => Some(change.mode.name()),
            _ => None,
        })
        .collect();
    assert_eq!(modes, ["manual", "holding"]);
    hear(&mut bot, SessionEvent::Standing);
    looks(&mut bot, Some(Around::standing("Target", HERE)));
    serve(&mut bot, Instant::now() + Duration::from_secs(60));
    let calls = asked(&mut bot);
    assert!(calls.contains(&Call::Sit(chair())), "{calls:?}");
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    assert_eq!(refusals(&mut bot), [] as [String; 0]);
}

#[test]
fn the_first_of_a_run() {
    // Scenario "The first of a run" of "Handlers for the placement".
    let head = watching("alone", "placement", &[]);
    let config = Config {
        startup: script(&head.join("\n")),
        persist: PERSIST_CFG,
        ..full()
    };
    let handlers = crate::all(&config);
    let mut bot = russel_core::bot::testing::bot_with(config, handlers);
    bot.set_grid(FakeGrid::default());
    bot.startup_head(Instant::now()).unwrap();
    serve(&mut bot, Instant::now());
    arrive(&mut bot, "Target");
    asked(&mut bot);
    seat(&mut bot, "Target", chair());
    assert_eq!(mode(&mut bot), "holding");
    asked(&mut bot);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    // The next one is handed to it.
    send(&mut bot, "stand");
    assert_eq!(acted(&mut bot), ["alone on placement"]);
}
