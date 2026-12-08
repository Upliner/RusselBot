//! Handlers for the `moved` events and for `placement`, driven with
//! typed events and a stand-in for what the bot knows: the names the
//! `handler` command takes, what the events carry, the movement commands
//! a handler for `moved` is refused, a `Location` read through its
//! fields, and a movement that is still under way when its event comes.

use super::*;
use russel_core::events::{avatar_state, AvatarState, MoveKind, Moved, PlacementChange, PlacementMode};
use russel_core::persist::SitState;
use russel_core::rlv::Who;
use russel_protocol::surroundings::{Location, Sitting};

fn collar() -> Uuid {
    Uuid::from_bytes([0xc0; 16])
}

fn chair() -> Uuid {
    Uuid::from_bytes([0xc4; 16])
}

fn landmark() -> Uuid {
    Uuid::from_bytes([0x1a; 16])
}

fn place(region: &str, x: f32, y: f32, z: f32) -> Location {
    Location {
        region: region.to_string(),
        position: [x, y, z],
    }
}

/// A movement of `kind` by `by`, with nothing else told.
fn movement(kind: MoveKind, by: SentBy) -> Moved {
    Moved {
        time: 1_700_000_000,
        kind,
        by,
        handler: None,
        sender: None,
        to: None,
        object: None,
    }
}

/// The operator's `tp 128 128 25 REGION`.
fn tp_to(region: &str) -> Event {
    Event::Moved(Moved {
        to: Some(place(region, 128.0, 128.0, 25.0)),
        ..movement(MoveKind::Tp, SentBy::Operator)
    })
}

/// A teleport offer accepted by the handler `handler`: no `to`.
fn accepted_by(handler: &str) -> Event {
    Event::Moved(Moved {
        handler: Some(handler.to_string()),
        ..movement(MoveKind::Tp, SentBy::Handler)
    })
}

/// The operator's `requesttp`: a `moved:tp` with no `to`.
fn requested() -> Event {
    Event::Moved(movement(MoveKind::Tp, SentBy::Operator))
}

/// A sit on `object`, or on the ground, by `by`, given by `handler`.
fn sat(object: Option<Uuid>, by: SentBy, handler: Option<&str>) -> Event {
    Event::Moved(Moved {
        object,
        handler: handler.map(str::to_string),
        ..movement(MoveKind::Sit, by)
    })
}

/// A stand by `by`, forced by `sender` when it is RLV's.
fn stood(by: SentBy, sender: Option<Who>) -> Event {
    Event::Moved(Moved {
        sender,
        ..movement(MoveKind::Stand, by)
    })
}

fn placement(mode: PlacementMode, location: Option<Location>, sit: SitState) -> Event {
    Event::Placement(PlacementChange {
        time: 1_700_000_000,
        mode,
        location,
        sit,
    })
}

fn standing(region: &str) -> AvatarState {
    let at = Some([128.0, 128.0, 25.0]);
    avatar_state(region, at, at, false, Sitting::Standing, "")
}

/// A rig whose bot has a session, standing in `region`; with no region,
/// a teleport is under way and there is no state.
fn in_session(region: Option<&str>) -> Rig {
    let mut rig = Rig::new();
    rig.sight.me = Some(events::Avatar::new(Uuid::from_bytes([0x5e; 16]), "Russel Bot", None));
    rig.sight.friends = Some(Vec::new());
    rig.sight.state = region.map(standing);
    rig
}

impl Rig {
    /// Makes `name` for `event` with the filter tests `tests`, whose
    /// action sends Rig Owner `text`, and enables it.
    fn telling_owner(&mut self, name: &str, event: &str, tests: &[&str], text: &str) {
        self.ok(&format!("{name} event {event}"));
        for test in tests {
            self.ok(&format!("{name} filter add {test}"));
        }
        self.ok(&format!("{name} action im \"Rig Owner\" {text}"));
        self.ok(&format!("{name} enable"));
    }

    /// The texts sent since the last look.
    fn texts(&mut self) -> Vec<String> {
        self.sent().into_iter().map(|(_, text)| text).collect()
    }

    /// What `enable` answers for `name`, made for `event` with this
    /// action.
    fn enabling_action(&mut self, name: &str, event: &str, action: &str) -> Result<String, String> {
        self.ok(&format!("{name} event {event}"));
        self.ok(&format!("{name} action {action}"));
        self.run(&format!("{name} enable"))
    }
}

// --------------------------------------------------------- event names

#[test]
fn the_movements_and_the_placement_are_for_the_handler_command() {
    // Scenario "Movements are for the handler command".
    let mut rig = Rig::new();
    rig.telling_owner("x", "moved:tp", &[], "x");
    rig.telling_owner("y", "moved", &[], "y");
    rig.telling_owner("z", "placement", &[], "z");
    assert_eq!(rig.ok("list"), "x\tmoved:tp\tenabled\ny\tmoved\tenabled\nz\tplacement\tenabled");
    rig.fire(&tp_to("Home"));
    assert_eq!(rig.texts(), ["x", "y"]);
    rig.fire(&sat(None, SentBy::Operator, None));
    assert_eq!(rig.texts(), ["y"]);
    rig.fire(&stood(SentBy::Operator, None));
    assert_eq!(rig.texts(), ["y"]);
    rig.fire(&placement(PlacementMode::Manual, None, SitState::Unchanged));
    assert_eq!(rig.texts(), ["z"]);
    // `placed` is no `placement`.
    rig.fire(&Event::Placed { time: 0 });
    assert_eq!(rig.texts(), [] as [String; 0]);
}

#[test]
fn a_movement_that_is_no_event_is_refused_with_the_list() {
    // Scenario "Movements are not for the handler command".
    let mut rig = Rig::new();
    assert_eq!(
        rig.err("x event moved:walk"),
        format!("`moved:walk` is no event; the events are {}", events::event_names())
    );
    let reason = rig.err("x event moved:walk");
    for name in ["`moved:tp`", "`moved:sit`", "`moved:stand`", "`placement`"] {
        assert!(reason.contains(name), "{name}: {reason}");
    }
    assert_eq!(rig.ok("list"), "there are no handlers");
}

#[test]
fn state_is_not_for_the_handler_command() {
    // Scenario "State is not for the handler command".
    let mut rig = Rig::new();
    let reason = rig.err("x event state");
    assert_eq!(reason, format!("`state` is no event; the events are {}", events::event_names()));
    assert!(!reason.contains("`state`,") && !reason.contains("and `state`"), "{reason}");
    assert_eq!(rig.ok("list"), "there are no handlers");
}

#[test]
fn what_the_bot_holds_is_an_enum() {
    // Scenario "What the bot holds" of "Enum types".
    let mut rig = Rig::new();
    rig.set(&[
        "h event placement",
        "h filter add $ev.mode == manual",
        "h action im \"Rig Owner\" x",
    ]);
    assert_eq!(rig.ok("h enable"), "handler h: enabled");
    rig.set(&["h disable", "h filter add $ev.sit == sitting"]);
    let reason = rig.err("h enable");
    assert!(reason.contains("`sitting`") && reason.contains("`HeldSit`"), "{reason}");
}

// ------------------------------------------------ handlers for movements

#[test]
fn a_forced_stand() {
    // Scenario "A forced stand".
    let mut rig = Rig::new();
    rig.ok("forced event moved:stand");
    rig.ok("forced filter add $ev.by == rlv");
    rig.ok("forced action im \"Rig Owner\" stood up");
    rig.ok("forced enable");
    rig.fire(&stood(SentBy::Rlv, Some(Who::Object(collar()))));
    assert_eq!(rig.done.len(), 1);
    assert_eq!(rig.done[0].1, "Rig Owner");
    assert_eq!(rig.texts(), ["stood up"]);
    rig.fire(&stood(SentBy::Operator, None));
    assert_eq!(rig.texts(), [] as [String; 0]);
}

#[test]
fn an_offer_the_rules_accepted() {
    // Scenario "An offer the rules accepted".
    let mut rig = Rig::new();
    rig.telling_owner("watch", "moved:tp", &["$ev.handler == accept-tp"], "accepted");
    rig.fire(&accepted_by("accept-tp"));
    assert_eq!(rig.texts(), ["accepted"]);
    rig.fire(&accepted_by("tp"));
    rig.fire(&tp_to("Home"));
    assert_eq!(rig.texts(), [] as [String; 0]);
}

#[test]
fn everything_but_the_bots_own_steps() {
    // Scenario "Everything but the bot's own steps".
    let mut rig = Rig::new();
    rig.ok("watch event moved");
    rig.ok("watch filter expression $ev.handler is null or $ev.handler != placement");
    rig.ok("watch action im \"Rig Owner\" $ev.type");
    rig.ok("watch enable");
    rig.fire(&tp_to("Home"));
    assert_eq!(rig.texts(), ["moved:tp"]);
    rig.fire(&Event::Moved(Moved {
        handler: Some("club".to_string()),
        to: Some(place("Club", 128.0, 128.0, 25.0)),
        ..movement(MoveKind::Tp, SentBy::Handler)
    }));
    assert_eq!(rig.texts(), ["moved:tp"]);
    rig.fire(&sat(Some(chair()), SentBy::Handler, Some("placement")));
    assert_eq!(rig.texts(), [] as [String; 0]);
    // `!=` alone does not hold for a movement that has no handler.
    let mut rig = Rig::new();
    rig.telling_owner("bare", "moved", &["$ev.handler != placement"], "seen");
    rig.fire(&tp_to("Home"));
    assert_eq!(rig.texts(), [] as [String; 0]);
}

#[test]
fn where_a_teleport_goes() {
    // Scenario "Where a teleport goes".
    let mut rig = Rig::new();
    rig.telling_owner("away", "moved:tp", &["$ev.to.region == Home"], "away");
    rig.fire(&tp_to("Home"));
    assert_eq!(rig.texts(), ["away"]);
    rig.fire(&accepted_by("accept-tp"));
    rig.fire(&tp_to("Target"));
    assert_eq!(rig.texts(), [] as [String; 0]);
}

#[test]
fn a_field_of_some_movements() {
    // Scenario "A field of some movements".
    let mut rig = Rig::new();
    rig.telling_owner("still", "moved", &["$ev.object is null"], "$ev.type");
    rig.fire(&tp_to("Home"));
    rig.fire(&sat(None, SentBy::Operator, None));
    rig.fire(&sat(Some(chair()), SentBy::Operator, None));
    assert_eq!(rig.texts(), ["moved:tp", "moved:sit"]);
    rig.set(&[
        "home event moved:stand",
        "home filter add $ev.to.region == Home",
        "home action im \"Rig Owner\" x",
    ]);
    assert_eq!(
        rig.err("home enable"),
        "test 1 of `home`: `$ev.to.region`: a `moved:stand` event has no field `to`"
    );
}

#[test]
fn every_movement_is_handed_on_whoever_gave_it() {
    let mut rig = Rig::new();
    for by in ["operator", "rlv", "bot", "handler"] {
        rig.telling_owner(by, "moved", &[&format!("$ev.by == {by}")], by);
    }
    for event in [
        tp_to("Home"),
        stood(SentBy::Rlv, Some(Who::Object(collar()))),
        stood(SentBy::Rlv, Some(Who::Operator)),
        Event::Moved(movement(MoveKind::Tp, SentBy::Bot)),
        sat(Some(chair()), SentBy::Handler, Some("placement")),
        accepted_by("accept-tp"),
    ] {
        rig.fire(&event);
    }
    assert_eq!(rig.texts(), ["operator", "rlv", "rlv", "bot", "handler", "handler"]);
    // The sender of a forced command is there for an object's, and not
    // for the operator's own `rlv cmd`.
    let mut rig = Rig::new();
    rig.telling_owner("unsent", "moved:stand", &["$ev.by == rlv", "$ev.sender is null"], "unsent");
    rig.telling_owner("sent", "moved:stand", &[&format!("$ev.sender == {}", collar())], "collar");
    rig.fire(&stood(SentBy::Rlv, Some(Who::Object(collar()))));
    assert_eq!(rig.texts(), ["collar"]);
    rig.fire(&stood(SentBy::Rlv, Some(Who::Operator)));
    assert_eq!(rig.texts(), ["unsent"]);
}

// ---------------------------------------------- handlers for the placement

#[test]
fn left_alone() {
    // Scenario "Left alone".
    let mut rig = Rig::new();
    rig.telling_owner("alone", "placement", &["$ev.mode == manual"], "manual");
    let home = Some(place("Home", 128.0, 128.0, 25.0));
    rig.fire(&placement(PlacementMode::Manual, home.clone(), SitState::Object(chair())));
    assert_eq!(rig.done.len(), 1);
    assert_eq!(rig.done[0].1, "Rig Owner");
    assert_eq!(rig.texts(), ["manual"]);
    rig.fire(&placement(PlacementMode::Holding, home, SitState::Object(chair())));
    assert_eq!(rig.texts(), [] as [String; 0]);
}

#[test]
fn what_is_held() {
    // Scenario "What is held".
    let mut rig = Rig::new();
    rig.telling_owner("stands", "placement", &["$ev.sit == stand", "$ev.seat is null"], "stands");
    let home = Some(place("Home", 128.0, 128.0, 25.0));
    rig.fire(&placement(PlacementMode::Holding, home.clone(), SitState::Stand));
    assert_eq!(rig.texts(), ["stands"]);
    rig.fire(&placement(PlacementMode::Holding, home, SitState::Object(chair())));
    assert_eq!(rig.texts(), [] as [String; 0]);
    // The seat is a `uuid`, compared with one written out.
    let mut rig = Rig::new();
    rig.telling_owner("chair", "placement", &[&format!("$ev.seat == {}", chair())], "chair");
    rig.fire(&placement(PlacementMode::Holding, None, SitState::Object(chair())));
    assert_eq!(rig.texts(), ["chair"]);
}

#[test]
fn held_in_another_region() {
    // Scenario "Held in another region".
    let mut rig = in_session(Some("Target"));
    // As the README's `far` has it.
    rig.telling_owner(
        "far",
        "placement",
        &["$ev.location.region != $me.state.region"],
        "$ev.location.region",
    );
    rig.fire(&placement(
        PlacementMode::Holding,
        Some(place("Home", 128.0, 128.0, 25.0)),
        SitState::Stand,
    ));
    assert_eq!(rig.texts(), ["Home"]);
    rig.fire(&placement(
        PlacementMode::Holding,
        Some(place("Target", 128.0, 128.0, 25.0)),
        SitState::Stand,
    ));
    // Nothing held: the test does not hold.
    rig.fire(&placement(PlacementMode::Holding, None, SitState::Stand));
    assert_eq!(rig.texts(), [] as [String; 0]);
}

// ------------------------------------------ commands an action may use

/// The six commands that move the avatar, as an action writes them.
fn movements() -> [String; 6] {
    [
        "tp 128 128 25 Home".to_string(),
        format!("tplm {}", landmark()),
        "requesttp jane.doe".to_string(),
        format!("sit {}", chair()),
        "stand".to_string(),
        "home".to_string(),
    ]
}

const NO_MOVEMENT: &str = "a handler for `moved` does not move the avatar: its movement would fire it, or another \
                           handler for `moved`, again";

#[test]
fn a_movement_for_every_movement() {
    // Scenario "A movement for every movement".
    let mut rig = Rig::new();
    rig.set(&["back event moved:tp", "back action home"]);
    assert_eq!(rig.err("back enable"), format!("the action of `back`: `home`: {NO_MOVEMENT}"));
    assert_eq!(rig.state("back"), "disabled");
    rig.set(&["up event moved", "up action stand"]);
    assert_eq!(rig.err("up enable"), format!("the action of `up`: `stand`: {NO_MOVEMENT}"));
}

#[test]
fn each_movement_is_refused_to_a_handler_for_moved() {
    for event in ["moved", "moved:sit"] {
        for command in movements() {
            let mut rig = Rig::new();
            let reason = rig.enabling_action("h", event, &command).unwrap_err();
            assert_eq!(reason, format!("the action of `h`: `{command}`: {NO_MOVEMENT}"), "{event}");
        }
    }
    // Every handler whose event `moved` covers, and after a command that
    // is accepted.
    for event in ["moved:tp", "moved:stand"] {
        let mut rig = Rig::new();
        rig.ok(&format!("h event {event}"));
        rig.ok("h action \"im jane.doe moving\nsit ground\"");
        let reason = rig.err("h enable");
        assert_eq!(reason, format!("the action of `h`: `sit ground`: {NO_MOVEMENT}"), "{event}");
    }
}

#[test]
fn a_message_for_a_movement() {
    // Scenario "A message for a movement".
    let mut rig = Rig::new();
    rig.set(&["watch event moved", "watch action im \"Rig Owner\" moved"]);
    assert_eq!(rig.ok("watch enable"), "handler watch: enabled");
    // And `sendtp` and `touch`, which move nothing.
    for (event, command) in [
        ("moved", "sendtp jane.doe".to_string()),
        ("moved:sit", "sendtp jane.doe".to_string()),
        ("moved", format!("touch {}", chair())),
        ("moved:sit", format!("touch {}", chair())),
        ("moved:sit", "im jane.doe sat".to_string()),
    ] {
        let mut rig = Rig::new();
        let answer = rig.enabling_action("h", event, &command);
        assert_eq!(answer, Ok("handler h: enabled".to_string()), "{event}: {command}");
    }
}

#[test]
fn a_movement_for_a_change_of_the_placement() {
    // Scenario "A movement for a change of the placement".
    let mut rig = Rig::new();
    rig.set(&["keep event placement", "keep filter add $ev.mode == manual", "keep action home"]);
    assert_eq!(rig.ok("keep enable"), "handler keep: enabled");
    for command in movements() {
        let mut rig = Rig::new();
        let answer = rig.enabling_action("h", "placement", &command);
        assert_eq!(answer, Ok("handler h: enabled".to_string()), "{command}");
    }
}

// ------------------------------------------------- a location as a value

#[test]
fn a_location_as_a_whole() {
    // Scenario "A location as a whole".
    let mut rig = Rig::new();
    rig.set(&[
        "keep event placement",
        "keep filter add $ev.location == Home/128/128/25",
        "keep action im \"Rig Owner\" x",
    ]);
    let reason = rig.err("keep enable");
    assert!(reason.contains("`Location`"), "{reason}");
    rig.set(&["keep filter clear", "keep filter add $ev.location.region == Home"]);
    assert_eq!(rig.ok("keep enable"), "handler keep: enabled");
}

#[test]
fn a_location_in_a_teleport() {
    // Scenario "A location in a teleport".
    let mut rig = Rig::new();
    rig.ok("keep event placement");
    let reason = rig.err("keep action tp $ev.location");
    assert!(reason.contains("a coordinate is written out"), "{reason}");
}

#[test]
fn a_location_is_no_pause_key() {
    let mut rig = Rig::new();
    rig.set(&[
        "keep event placement",
        "keep action im \"Rig Owner\" x",
        "keep pause period 1h",
        "keep pause key $ev.location",
    ]);
    let reason = rig.err("keep enable");
    assert!(reason.contains("`Location`"), "{reason}");
    rig.ok("keep pause key $ev.location.region");
    assert_eq!(rig.ok("keep enable"), "handler keep: enabled");
}

#[test]
fn a_region_of_a_destination_in_a_message() {
    let mut rig = Rig::new();
    rig.set(&["away event moved:tp", "away action im \"Rig Owner\" $ev.to.region"]);
    assert_eq!(rig.ok("away enable"), "handler away: enabled");
    rig.fire(&tp_to("Home"));
    assert_eq!(rig.done[0].1, "Rig Owner");
    assert_eq!(rig.texts(), ["Home"]);
    // A float fits no argument.
    rig.set(&["high event moved:tp", "high action im \"Rig Owner\" $ev.to.z"]);
    let reason = rig.err("high enable");
    assert!(reason.contains("`float`") && reason.contains("`string`"), "{reason}");
}

// --------------------------------------------- a movement under way

#[test]
fn no_state_during_a_teleport() {
    // Scenario "No state during a teleport".
    let mut rig = in_session(None);
    rig.telling_owner("flying", "moved:tp", &["$me.state is null"], "flying");
    rig.fire(&tp_to("Home"));
    assert_eq!(rig.texts(), ["flying"]);
    // A `requesttp` moves nothing yet: the avatar is still where it was.
    rig.sight.state = Some(standing("Target"));
    rig.fire(&requested());
    assert_eq!(rig.texts(), [] as [String; 0]);
}

#[test]
fn a_sit_and_a_stand() {
    // Scenario "A sit and a stand".
    let mut rig = in_session(Some("Target"));
    rig.telling_owner("seated", "moved:sit", &["$me.state is not null"], "seated");
    rig.fire(&sat(Some(chair()), SentBy::Operator, None));
    assert_eq!(rig.texts(), ["seated"]);
}

#[test]
fn a_message_after_the_arrival() {
    // Scenario "A message after the arrival".
    let mut rig = in_session(None);
    rig.ok("gone event moved:tp");
    rig.ok("gone action \"sleep 10s\nim \\\"Rig Owner\\\" gone\"");
    rig.ok("gone enable");
    let start = rig.now;
    rig.fire(&tp_to("Home"));
    assert_eq!(rig.texts(), [] as [String; 0]);
    // The teleport ends within the ten seconds.
    rig.now = start + Duration::from_secs(4);
    rig.sight.state = Some(standing("Home"));
    rig.carry_out();
    assert_eq!(rig.texts(), [] as [String; 0]);
    rig.now = start + Duration::from_secs(10);
    rig.carry_out();
    assert_eq!(rig.done.len(), 1);
    assert_eq!(rig.done[0].1, "Rig Owner");
    assert_eq!(rig.texts(), ["gone"]);
}

#[test]
fn the_readmes_teleport_by_rlv_is_told_after_the_arrival() {
    let mut rig = in_session(None);
    rig.set(&[
        "gone event moved:tp",
        "gone filter add $ev.by == rlv",
        "gone action \"\n  sleep 10s\n  im \\\"Rig Owner\\\" teleported by RLV\n\"",
        "gone enable",
    ]);
    let start = rig.now;
    rig.fire(&tp_to("Home"));
    let forced = Event::Moved(Moved {
        sender: Some(Who::Object(collar())),
        ..movement(MoveKind::Tp, SentBy::Rlv)
    });
    rig.fire(&forced);
    rig.sight.state = Some(standing("Home"));
    rig.now = start + Duration::from_secs(10);
    rig.carry_out();
    assert_eq!(rig.done.len(), 1);
    assert_eq!(rig.done[0].1, "Rig Owner");
    assert_eq!(rig.texts(), ["teleported by RLV"]);
}
