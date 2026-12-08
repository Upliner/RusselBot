//! The avatar's own events as the handlers read them: the families
//! `session`, `region`, `teleport`, `sit`, `attachment` and `friend`, and
//! `alert`, with their fields, and that none of them carries `by`.

use super::*;
use russel_core::events::{AttachmentKind, FriendKind, SitChangeKind};

/// A rig with the enabled handler `name` for `event`, with the filter
/// tests `tests`, whose action sends Jane `$ev.type`.
fn telling(name: &str, event: &str, tests: &[&str]) -> Rig {
    let mut rig = Rig::new();
    rig.ok(&format!("{name} event {event}"));
    for test in tests {
        rig.ok(&format!("{name} filter add {test}"));
    }
    rig.ok(&format!("{name} action im jane.doe $ev.type"));
    rig.ok(&format!("{name} enable"));
    rig
}

fn told(handler: &str, text: &str) -> (String, String) {
    pair(handler, text)
}

fn bench() -> Uuid {
    Uuid::from_bytes([0xbe; 16])
}

fn collar() -> Uuid {
    Uuid::from_bytes([0xc0; 16])
}

/// One event of every sort of the avatar's own, each once.
fn every_own_event() -> Vec<Event> {
    vec![
        login("Target"),
        lost("kicked"),
        entered("Target"),
        left(),
        teleport(None),
        teleport(Some("no such region")),
        sit(SitChangeKind::Seated {
            object: bench(),
            requested: None,
        }),
        sit(SitChangeKind::Stood),
        sit(SitChangeKind::Failed {
            reason: "no room".to_string(),
        }),
        attachment(AttachmentKind::Attached, collar(), 39),
        attachment(AttachmentKind::Detached, collar(), 39),
        friend_event(FriendKind::Begun, jane()),
        friend_event(FriendKind::Ended, jane()),
        friend_event(FriendKind::Online, jane()),
        friend_event(FriendKind::Offline, jane()),
        alert("Region restarting"),
    ]
}

// ------------------------------------------------------------ event names

#[test]
fn the_avatars_own_events_are_for_the_handler_command() {
    // Scenario "The avatar's own events are for the handler command" of
    // "Event names".
    let mut rig = Rig::new();
    assert_eq!(rig.ok("x event friend:online"), "handler x: made, disabled, for friend:online");
    assert_eq!(rig.ok("y event sit"), "handler y: made, disabled, for sit");
    assert_eq!(rig.ok("z event alert"), "handler z: made, disabled, for alert");
    for name in ["x", "y", "z"] {
        rig.ok(&format!("{name} action im jane.doe $ev.type"));
        rig.ok(&format!("{name} enable"));
    }
    for event in every_own_event() {
        rig.fire(&event);
    }
    assert_eq!(
        rig.sent(),
        [
            told("y", "sit:seated"),
            told("y", "sit:stood"),
            told("y", "sit:failed"),
            told("x", "friend:online"),
            told("z", "alert"),
        ]
    );
    // Every name of the families is one.
    for (handler, name) in [
        ("a", "session"),
        ("b", "session:login"),
        ("c", "session:lost"),
        ("d", "region"),
        ("e", "region:entered"),
        ("f", "region:left"),
        ("g", "sit:seated"),
        ("h", "sit:stood"),
        ("i", "sit:failed"),
        ("j", "attachment"),
        ("k", "attachment:attached"),
        ("l", "attachment:detached"),
        ("m", "friend"),
        ("n", "friend:begun"),
        ("o", "friend:ended"),
        ("p", "friend:offline"),
        ("q", "teleport:arrived"),
    ] {
        assert_eq!(
            rig.ok(&format!("{handler} event {name}")),
            format!("handler {handler}: made, disabled, for {name}")
        );
    }
}

#[test]
fn teleports_are_for_the_handler_command() {
    // Scenario "Teleports are for the handler command" of "Event names".
    let mut rig = Rig::new();
    rig.set(&[
        "x event teleport:failed",
        "x action im jane.doe $ev.reason",
        "x enable",
        "y event teleport",
        "y action im jane.doe $ev.reason",
        "y enable",
    ]);
    rig.fire(&teleport(Some("no such region")));
    assert_eq!(rig.sent(), [told("x", "no such region"), told("y", "no such region")]);
    rig.log();
    // On an arrival the field is absent: `y` gives the firing up.
    rig.fire(&teleport(None));
    assert_eq!(rig.sent(), []);
    assert_eq!(
        rig.log(),
        [
            "handler y: acting on teleport:arrived",
            "handler y: gave up on teleport:arrived: `$ev.reason` is absent"
        ]
    );
}

#[test]
fn session_logout_is_not_an_event_yet() {
    // Scenario "Not an event yet" of "Event names", as it is now.
    let mut rig = Rig::new();
    let reason = rig.err("x event session:logout");
    assert!(reason.starts_with("`session:logout` is no event; the events are "), "{reason}");
    for name in ["`session:login`", "`session:lost`", "`friend:online`", "`alert`", "`teleport`"] {
        assert!(reason.contains(name), "{name}: {reason}");
    }
    // Nor is `state:position`; `state`, the movements and the placement
    // are listed.
    let reason = rig.err("x event state:position");
    assert!(reason.contains("`state:position` is no event"), "{reason}");
    for name in [
        "`state`",
        "`moved`",
        "`moved:tp`",
        "`moved:sit`",
        "`moved:stand`",
        "`placement`",
        "`placed`",
    ] {
        assert!(reason.contains(name), "{name}: {reason}");
    }
}

// --------------------------------------------------- what the events carry

#[test]
fn a_handler_can_be_for_one_region_only() {
    // Scenario "Only one region" of "Region events".
    let mut rig = telling("home", "region:entered", &["$ev.region == Home"]);
    rig.fire(&entered("Target"));
    assert_eq!(rig.sent(), []);
    rig.fire(&entered("Home"));
    assert_eq!(rig.sent(), [told("home", "region:entered")]);
    // `region:left` carries no region.
    rig.set(&[
        "left event region:left",
        "left filter add $ev.region == Home",
        "left action im jane.doe $ev.type",
    ]);
    let reason = rig.err("left enable");
    assert!(reason.contains("no field `region`"), "{reason}");
}

#[test]
fn a_handler_can_be_for_one_attachment_point_only() {
    // Scenario "A point to test" of "Attachment events".
    let mut rig = telling("neck", "attachment:detached", &["$ev.point == 39"]);
    rig.fire(&attachment(AttachmentKind::Detached, collar(), 39));
    assert_eq!(rig.sent(), [told("neck", "attachment:detached")]);
    rig.fire(&attachment(AttachmentKind::Detached, collar(), 2));
    rig.fire(&attachment(AttachmentKind::Attached, collar(), 39));
    assert_eq!(rig.sent(), []);
}

#[test]
fn none_of_the_avatars_own_events_has_a_field_for_whose_doing() {
    // Scenario "No field for whose doing" of "The avatar's own events
    // fire whatever caused them".
    let mut rig = Rig::new();
    rig.set(&["x event sit", "x filter add $ev.by == operator", "x action im jane.doe $ev.type"]);
    let reason = rig.err("x enable");
    assert!(reason.contains("`by`"), "{reason}");
    assert_eq!(rig.state("x"), "disabled");
    for name in ["session", "region", "teleport", "attachment", "friend", "alert"] {
        rig.set(&[
            &format!("{name}x event {name}"),
            &format!("{name}x filter add $ev.by == operator"),
            &format!("{name}x action im jane.doe $ev.type"),
        ]);
        let reason = rig.err(&format!("{name}x enable"));
        assert!(reason.contains("`by`"), "{name}: {reason}");
    }
}

#[test]
fn a_filter_reads_the_reason_of_the_family_teleport() {
    // `$ev.reason` on the family: present on a failed teleport only.
    let mut rig = telling("lost", "teleport", &["$ev.reason contains region"]);
    rig.fire(&teleport(Some("region \"Nowhere\" not found")));
    assert_eq!(rig.sent(), [told("lost", "teleport:failed")]);
    rig.fire(&teleport(Some("Destination refused")));
    rig.fire(&teleport(None));
    assert_eq!(rig.sent(), []);
    // And what a sit carries on the family `sit`.
    let mut rig = telling("seat", "sit", &[&format!("$ev.object == {}", bench())]);
    rig.fire(&sit(SitChangeKind::Seated {
        object: bench(),
        requested: None,
    }));
    rig.fire(&sit(SitChangeKind::Stood));
    assert_eq!(rig.sent(), [told("seat", "sit:seated")]);
}

#[test]
fn a_friend_and_an_alert_are_read_by_their_fields() {
    let mut rig = Rig::new();
    rig.set(&[
        "greet event friend:online",
        "greet action im $ev.avatar \"Welcome back\"",
        "greet enable",
        "restart event alert",
        "restart filter add $ev.text contains restart",
        "restart action im jane.doe $ev.text",
        "restart enable",
    ]);
    rig.fire(&friend_event(FriendKind::Online, jane()));
    rig.fire(&alert("The region you are in now is about to restart."));
    rig.fire(&alert("There is no suitable surface to sit on"));
    assert_eq!(
        rig.sent(),
        [
            told("greet", "Welcome back"),
            told("restart", "The region you are in now is about to restart.")
        ]
    );
}
