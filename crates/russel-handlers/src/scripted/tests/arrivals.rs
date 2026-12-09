//! The avatars that come and go, `avatar:arrived` and `avatar:left`, as
//! the handlers read them: made by `events::testing::nearby_event`, with
//! nothing of the scripted handlers' own for them.

use super::*;
use russel_core::commands::SAY;
use russel_core::events::{Found, Lookup, NearbyKind};
use russel_core::lookups::too_late;
use russel_core::msglog::NAME_WAIT;
use russel_protocol::names::Names;

fn ann() -> Uuid {
    Uuid::from_bytes([0xa1; 16])
}

fn arrives(avatar: Uuid) -> Event {
    nearby_event(NearbyKind::Arrived, avatar)
}

fn leaves(avatar: Uuid) -> Event {
    nearby_event(NearbyKind::Left, avatar)
}

/// The instant messages sent since the last look: the handler, the
/// recipient and the text.
fn messages(rig: &mut Rig) -> Vec<(String, String, String)> {
    std::mem::take(&mut rig.done)
        .into_iter()
        .map(|(handler, to, text, _)| (handler, to, text))
        .collect()
}

fn message(handler: &str, to: Uuid, text: &str) -> (String, String, String) {
    (handler.to_string(), to.to_string(), text.to_string())
}

/// A rig with the enabled handler `greet` for `avatar:arrived`, whose
/// action is `im $ev.avatar Welcome`, after these lines.
fn greeter(lines: &[&str]) -> Rig {
    let mut rig = Rig::new();
    rig.set(&["greet event avatar:arrived", "greet action im $ev.avatar Welcome"]);
    rig.set(lines);
    rig.ok("greet enable");
    rig
}

// ------------------------------------------------------------ event names

#[test]
fn avatars_that_come_and_go_are_for_the_handler_command() {
    // Scenario "Avatars that come and go are for the handler command" of
    // "Event names".
    let mut rig = Rig::new();
    assert_eq!(rig.ok("x event avatar:arrived"), "handler x: made, disabled, for avatar:arrived");
    assert_eq!(rig.ok("y event avatar"), "handler y: made, disabled, for avatar");
    assert_eq!(rig.ok("z event avatar:left"), "handler z: made, disabled, for avatar:left");
    for name in ["x", "y", "z"] {
        rig.ok(&format!("{name} action im jane.doe $ev.type"));
        rig.ok(&format!("{name} enable"));
    }
    rig.fire(&arrives(john()));
    rig.fire(&leaves(john()));
    assert_eq!(
        rig.sent(),
        [
            pair("x", "avatar:arrived"),
            pair("y", "avatar:arrived"),
            pair("y", "avatar:left"),
            pair("z", "avatar:left"),
        ]
    );
    // Neither is a `friend` event, nor any other.
    rig.set(&["f event friend", "f action im jane.doe $ev.type", "f enable"]);
    rig.fire(&arrives(john()));
    assert_eq!(rig.sent(), [pair("x", "avatar:arrived"), pair("y", "avatar:arrived")]);
}

#[test]
fn no_other_event_of_an_avatar() {
    // Scenario "No other event of an avatar".
    let mut rig = Rig::new();
    let reason = rig.err("x event avatar:near");
    assert!(reason.contains("`avatar:near`"), "{reason}");
    for name in ["`avatar`", "`avatar:arrived`", "`avatar:left`", "`friend:online`", "`alert`"] {
        assert!(reason.contains(name), "{name}: {reason}");
    }
    assert!(rig.ok("list").lines().all(|line| !line.starts_with("x\t")), "nothing was made");
}

// ------------------------------------- handlers for avatars that come and go

#[test]
fn a_greeting() {
    // Scenario "A greeting": to the avatar that arrived, and to no other.
    let mut rig = greeter(&[]);
    rig.fire(&arrives(jane()));
    assert_eq!(messages(&mut rig), [message("greet", jane(), "Welcome")]);
    rig.fire(&leaves(jane()));
    assert_eq!(messages(&mut rig), []);
}

#[test]
fn once_an_hour() {
    // Scenario "Once an hour".
    let mut rig = greeter(&["greet pause key $ev.avatar", "greet pause period 1h"]);
    rig.fire(&arrives(jane()));
    rig.later(60);
    rig.fire(&leaves(jane()));
    rig.later(60);
    rig.fire(&arrives(jane()));
    assert_eq!(messages(&mut rig), [message("greet", jane(), "Welcome")]);
    // John Roe has a pause of his own.
    rig.fire(&arrives(john()));
    assert_eq!(messages(&mut rig), [message("greet", john(), "Welcome")]);
    // After the hour Jane Doe is greeted again.
    rig.later(3600);
    rig.fire(&arrives(jane()));
    assert_eq!(messages(&mut rig), [message("greet", jane(), "Welcome")]);
}

#[test]
fn friends_only() {
    // Scenario "Friends only".
    let mut rig = greeter(&["greet filter add $ev.avatar in $friends"]);
    rig.sight.friends = Some(vec![jane()]);
    rig.fire(&arrives(jane()));
    rig.fire(&arrives(ann()));
    assert_eq!(messages(&mut rig), [message("greet", jane(), "Welcome")]);
}

#[test]
fn by_name() {
    // Scenario "By name": the bot is asked for Ann Poe's names, and says
    // the line once they have come.
    let mut rig = Rig::new();
    rig.set(&[
        "hello event avatar:arrived",
        "hello action say Welcome, $ev.avatar.name",
        "hello enable",
    ]);
    rig.fire(&arrives(ann()));
    assert_eq!(rig.spoken(), []);
    assert_eq!(rig.lookups(), [Lookup::Names(ann())]);
    let names = Names {
        legacy: "Ann Poe".to_string(),
        display: "Ann".to_string(),
    };
    rig.looked_up(Lookup::Names(ann()), Ok(Found::Names(names)));
    assert_eq!(rig.spoken(), [("hello".to_string(), 0, SAY, "Welcome, Ann Poe".to_string())]);
    rig.log();
    // A lookup that fails gives the firing up.
    rig.sight.looked_up.clear();
    rig.fire(&arrives(john()));
    assert_eq!(rig.lookups(), [Lookup::Names(john())]);
    rig.looked_up(Lookup::Names(john()), Err(too_late(NAME_WAIT)));
    assert_eq!(rig.spoken(), []);
    let log = rig.log();
    assert!(
        log.iter().any(|line| line.starts_with("handler hello: gave up on avatar:arrived")),
        "{log:?}"
    );
}

#[test]
fn gone() {
    // Scenario "Gone".
    let mut rig = Rig::new();
    rig.set(&[
        "gone event avatar:left",
        "gone param staff type set<Avatar>",
        "gone param staff add jane.doe",
        "gone filter add $ev.avatar in $params.staff",
        "gone action im \"Rig Owner\" $ev.avatar.name",
        "gone enable",
    ]);
    // A list that names its avatars has the one that left looked up, to
    // be compared by name.
    let names = |legacy: &str| {
        Ok(Found::Names(Names {
            legacy: legacy.to_string(),
            display: String::new(),
        }))
    };
    rig.fire(&leaves(john()));
    assert_eq!(rig.lookups(), [Lookup::Names(john())]);
    rig.looked_up(Lookup::Names(john()), names("John Roe"));
    assert_eq!(messages(&mut rig), [], "John Roe is no staff");
    rig.fire(&leaves(jane()));
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    rig.looked_up(Lookup::Names(jane()), names("Jane Doe"));
    assert_eq!(
        messages(&mut rig),
        [("gone".to_string(), "Rig Owner".to_string(), "Jane Doe".to_string())]
    );
    // By UUID no lookup is needed to tell.
    let mut rig = Rig::new();
    rig.set(&["gone event avatar:left", "gone param staff type set<Avatar>"]);
    rig.ok(&format!("gone param staff add {}", jane()));
    rig.set(&[
        "gone filter add $ev.avatar in $params.staff",
        "gone action im \"Rig Owner\" left",
        "gone enable",
    ]);
    rig.fire(&leaves(john()));
    rig.fire(&leaves(jane()));
    assert_eq!(rig.lookups(), []);
    assert_eq!(
        messages(&mut rig),
        [("gone".to_string(), "Rig Owner".to_string(), "left".to_string())]
    );
}

#[test]
fn the_family() {
    // Scenario "The family".
    let mut rig = Rig::new();
    rig.set(&[
        "door event avatar",
        "door filter add $ev.type == avatar:left",
        "door action im jane.doe $ev.type",
        "door enable",
    ]);
    rig.fire(&arrives(john()));
    assert_eq!(rig.sent(), []);
    rig.fire(&leaves(john()));
    assert_eq!(rig.sent(), [pair("door", "avatar:left")]);
}

#[test]
fn no_state_of_another_avatar() {
    // Scenario "No state of another avatar".
    let mut rig = Rig::new();
    rig.set(&[
        "x event avatar:arrived",
        "x filter add $ev.avatar.state.sitting == none",
        "x action im jane.doe seen",
    ]);
    let reason = rig.err("x enable");
    assert!(reason.contains("`state`") && reason.contains("`$me`"), "{reason}");
    assert_eq!(rig.state("x"), "disabled");
    // Nor whose doing it was.
    rig.set(&["x filter clear", "x filter add $ev.by == operator"]);
    let reason = rig.err("x enable");
    assert!(reason.contains("`by`"), "{reason}");
}
