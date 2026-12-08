//! `tp`, `sit`, `stand` and `home` in an action, driven with typed events
//! and a stand-in for what the bot knows: how their arguments are read
//! when the action is set, what `enable` checks of them, the requests a
//! firing gives the bot, and the events of an action's movement that the
//! handlers hold back.

use super::requests::{jane_doe, tp};
use super::*;
use russel_core::commands::parse_tp;
use russel_core::events::{AvatarState, SitChangeKind};
use russel_core::persist::Sitting;

fn sofa() -> Uuid {
    Uuid::from_bytes([0x50; 16])
}

fn bench() -> Uuid {
    Uuid::from_bytes([0xbe; 16])
}

/// Standing in `region` at 128, 128 and this height.
fn standing_at(region: &str, height: f32) -> AvatarState {
    let here = Some([128.0, 128.0, height]);
    events::avatar_state(region, here, here, false, Sitting::Standing, "")
}

/// Seated on the bench in `region`.
fn on_bench(region: &str) -> AvatarState {
    let here = Some([128.0, 128.0, 25.0]);
    events::avatar_state(region, here, Some([0.0, 0.0, 0.5]), true, Sitting::Object(bench()), "Bench")
}

fn seated_on(object: Uuid) -> Event {
    sit(SitChangeKind::Seated { object, requested: None })
}

fn stood() -> Event {
    sit(SitChangeKind::Stood)
}

fn words(text: &str) -> Vec<String> {
    text.split(' ').map(str::to_string).collect()
}

impl Rig {
    /// Makes the handler `name` for `event` with these lines of `handler`
    /// after its event, and enables it.
    fn moving_on(&mut self, name: &str, event: &str, lines: &[&str]) {
        self.ok(&format!("{name} event {event}"));
        for line in lines {
            self.ok(&format!("{name} {line}"));
        }
        self.ok(&format!("{name} enable"));
    }

    /// The handler `log` for `event`, which tells Jane the event's type.
    fn logging(&mut self, name: &str, event: &str) {
        self.moving_on(name, event, &["action im jane.doe $ev.type"]);
    }

    /// The movements given to the bot that wait for their answer, with
    /// the handlers that gave them.
    fn movements(&self) -> Vec<(String, Request)> {
        let given = self.moving.iter();
        given.map(|(handler, request, _)| (handler.clone(), request.clone())).collect()
    }

    /// The bot answers the first movement that waits; the handlers take
    /// the answer when they are next asked.
    fn answer_move(&mut self, answer: Result<&str, &str>) {
        let (_, _, reply) = self.moving.pop_front().expect("a movement waits");
        let _ = reply.send(match answer {
            Ok(text) => Response::Ok(Some(text.to_string())),
            Err(reason) => Response::Error(reason.to_string()),
        });
    }

    /// The same, and the handlers go on.
    fn answered_move(&mut self, answer: Result<&str, &str>) {
        self.answer_move(answer);
        self.carry_out();
    }
}

fn moved(handler: &str, request: Request) -> (String, Request) {
    (handler.to_string(), request)
}

/// A `tp` to these coordinates, with the region as its last argument.
fn tp_in(place: &str, region: &str) -> Request {
    let mut args = words(place);
    args.push(region.to_string());
    Request::Tp(args)
}

fn tp_to(args: &str) -> Request {
    Request::Tp(words(args))
}

// ------------------------------------------------- reading the commands

#[test]
fn stand_and_home_take_no_argument() {
    // Scenario "An argument for stand" of "Movement in an action".
    let mut rig = Rig::new();
    rig.ok("x event im:avatar");
    let reason = rig.err("x action stand now");
    assert!(reason.contains("`stand` takes no argument"), "{reason}");
    let reason = rig.err("x action home Target");
    assert!(reason.contains("`home` takes no argument"), "{reason}");
    assert_eq!(rig.ok("x action stand"), "handler x: action: stand");
    assert_eq!(rig.ok("x action home"), "handler x: action: home");
}

#[test]
fn a_coordinate_is_written_out_and_read_as_tp_reads_it() {
    let mut rig = Rig::new();
    rig.ok("club event im:avatar");
    // Scenario "A value for a coordinate".
    for line in ["club action tp $params.x 128", "club action tp 128 $ev.text"] {
        let reason = rig.err(line);
        assert!(reason.contains("a coordinate is written out"), "{line}: {reason}");
    }
    // Scenario "Not a number": the error of the `tp` command.
    assert_eq!(rig.err("club action tp north 128"), parse_tp(&words("north 128")).unwrap_err());
    assert_eq!(rig.err("club action tp 128"), parse_tp(&words("128")).unwrap_err());
    assert_eq!(rig.err("club action tp"), parse_tp(&[]).unwrap_err());
    // The first value after X and Y starts the region's name, and is
    // shown as it was written.
    rig.ok("club param add place string");
    assert_eq!(
        rig.ok("club action tp 128 128 $params.place"),
        "handler club: action: tp 128 128 $params.place"
    );
    assert!(rig.ok("club show").contains("\n  tp 128 128 $params.place"));
    assert_eq!(
        rig.ok("club action tp 128 128 25 Blue Lagoon"),
        "handler club: action: tp 128 128 25 Blue Lagoon"
    );
    assert_eq!(rig.ok("club action tp 100 120"), "handler club: action: tp 100 120");
}

#[test]
fn a_seat_is_a_uuid_ground_or_a_value() {
    let mut rig = Rig::new();
    rig.ok("seat event im:object");
    // Scenario "A name written out" of "The seat of an action's sit".
    let reason = rig.err("seat action sit sofa");
    assert!(reason.contains("a seat is a UUID or `ground`"), "{reason}");
    let reason = rig.err("seat action sit");
    assert!(reason.contains("`sit` takes one seat"), "{reason}");
    let reason = rig.err(&format!("seat action sit {} now", sofa()));
    assert!(reason.contains("`sit` takes one seat"), "{reason}");
    assert_eq!(
        rig.ok(&format!("seat action sit {}", sofa())),
        format!("handler seat: action: sit {}", sofa())
    );
    assert_eq!(rig.ok("seat action sit ground"), "handler seat: action: sit ground");
    assert_eq!(rig.ok("seat action sit $ev.sender"), "handler seat: action: sit $ev.sender");
}

#[test]
fn the_commands_that_move_are_listed() {
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    // Scenario "Not for an action": the list names the four, and `tplm`
    // among them.
    let reason = rig.err("greet action quit");
    assert!(reason.contains("`quit` is no command for an action"), "{reason}");
    assert!(reason.contains("`tp`, `tplm`, `sit`, `stand` and `home`"), "{reason}");
    // `persist` stays the operator's: `scripted/tests/commands.rs` has
    // the scenario "Other commands that move".
    let reason = rig.err("greet action persist");
    assert!(reason.contains("`persist` is no command for an action"), "{reason}");
}

// --------------------------------------------------------- what enable checks

#[test]
fn the_region_is_text_and_the_seat_an_object() {
    // Scenario "A value that is no text" of "The place of an action's
    // teleport".
    let mut rig = Rig::new();
    rig.set(&[
        "club event im:avatar",
        "club param add place int",
        "club param set place 3",
        "club action tp 128 128 25 $params.place",
    ]);
    let reason = rig.err("club enable");
    assert!(reason.contains("`int`") && reason.contains("`string`"), "{reason}");
    // Scenario "A UUID as a value" of "The seat of an action's sit".
    rig.set(&["seat event sit:seated", "seat action sit $ev.object"]);
    let reason = rig.err("seat enable");
    assert!(reason.contains("`uuid`") && reason.contains("`Object`"), "{reason}");
    // What is an object goes.
    rig.set(&["seat event im:object", "seat action sit $ev.sender", "seat enable"]);
}

#[test]
fn a_handler_for_the_avatars_own_events_may_move_it() {
    let mut rig = Rig::new();
    rig.moving_on("arrive", "region:entered", &["action tp 128 128 25 Club"]);
    rig.moving_on("again", "sit:stood", &[&format!("action sit {}", bench())]);
    rig.moving_on("failed", "teleport:failed", &["action home"]);
    rig.moving_on("up", "sit:seated", &["action stand"]);
    for name in ["arrive", "again", "failed", "up"] {
        assert_eq!(rig.state(name), "enabled", "{name}");
    }
}

// ------------------------------------------------- the requests of a firing

#[test]
fn a_teleport_goes_to_the_region_its_words_name() {
    // Scenario "A region from a parameter".
    let mut rig = Rig::new();
    rig.sight.state = Some(standing_at("Target", 31.0));
    rig.moving_on(
        "club",
        "im:avatar",
        &[
            "param add place string",
            "param set place Blue Lagoon",
            "action tp 128 128 25 $params.place",
        ],
    );
    rig.fire(&janes("go club"));
    assert_eq!(rig.movements(), [moved("club", tp_in("128 128 25", "Blue Lagoon"))]);
    rig.answered_move(Ok("arrived"));
    assert_eq!(rig.log(), ["handler club: acting on im:avatar"]);
}

#[test]
fn a_region_without_a_height_goes_at_the_avatars_height() {
    // Scenario "Without a height".
    let mut rig = Rig::new();
    rig.sight.state = Some(standing_at("Target", 31.0));
    let lines = [
        "param add place string",
        "param set place Blue Lagoon",
        "action tp 128 128 $params.place",
    ];
    rig.moving_on("club", "im:avatar", &lines);
    rig.fire(&janes("go club"));
    assert_eq!(rig.movements(), [moved("club", tp_in("128 128 31", "Blue Lagoon"))]);
    rig.answered_move(Ok("arrived"));
    // Scenario "A region that reads like a number": a region, never the
    // height.
    rig.ok("club disable");
    rig.ok("club param set place 25");
    rig.ok("club enable");
    rig.fire(&janes("go club"));
    assert_eq!(rig.movements(), [moved("club", tp_to("128 128 31 25"))]);
    rig.answered_move(Ok("arrived"));
    // A region written out goes the same way.
    rig.ok("club disable");
    rig.ok("club action tp 128 128 Club");
    rig.ok("club enable");
    rig.fire(&janes("go club"));
    assert_eq!(rig.movements(), [moved("club", tp_to("128 128 31 Club"))]);
    rig.answered_move(Ok("arrived"));
    // Without a state the command is given as written: it answers that
    // the avatar is in no region.
    rig.sight.state = None;
    rig.fire(&janes("go club"));
    assert_eq!(rig.movements(), [moved("club", tp_to("128 128 Club"))]);
    rig.answered_move(Err("not connected"));
    assert_eq!(
        rig.log().last().map(String::as_str),
        Some("handler club: tp 128 128 Club refused: not connected")
    );
}

#[test]
fn a_teleport_without_a_region_stays_inside_it() {
    // Scenario "Inside the region".
    let mut rig = Rig::new();
    rig.sight.state = Some(standing_at("Target", 31.0));
    rig.moving_on("here", "im:avatar", &["action tp 100 120"]);
    rig.fire(&janes("over there"));
    assert_eq!(rig.movements(), [moved("here", tp_to("100 120"))]);
}

#[test]
fn a_seat_goes_by_its_uuid() {
    // Scenario "The object that asked".
    let mut rig = Rig::new();
    rig.sight.state = Some(standing_at("Target", 25.0));
    rig.moving_on("seat", "im:object", &["action sit $ev.sender"]);
    rig.fire(&objects_saying(Some(bench()), jane(), "sit on me"));
    assert_eq!(rig.movements(), [moved("seat", Request::Sit(bench().to_string()))]);
    rig.answered_move(Ok("seated"));
    // Scenario "An object that does not say which it is".
    rig.log();
    rig.fire(&objects_saying(None, jane(), "sit on me"));
    assert_eq!(rig.movements(), []);
    assert_eq!(
        rig.log(),
        [
            "handler seat: acting on im:object",
            "handler seat: gave up on im:object: `$ev.sender` does not say which object it is: it has no UUID",
        ]
    );
    // Written out, as it was written.
    rig.ok("seat disable");
    rig.ok(&format!("seat action sit {}", sofa()));
    rig.ok("seat enable");
    rig.fire(&objects_saying(Some(bench()), jane(), "sit"));
    assert_eq!(rig.movements(), [moved("seat", Request::Sit(sofa().to_string()))]);
}

#[test]
fn ground_stand_and_home_go_as_the_commands_of_those_names() {
    // Scenario "On the ground".
    let mut rig = Rig::new();
    rig.sight.state = Some(standing_at("Target", 25.0));
    rig.moving_on("down", "im:avatar", &["action \"sit ground\nstand\nhome\n\""]);
    rig.fire(&janes("sit"));
    assert_eq!(rig.movements(), [moved("down", Request::Sit("ground".to_string()))]);
    rig.answered_move(Ok("seated on the ground"));
    assert_eq!(rig.movements(), [moved("down", Request::Stand)]);
    rig.answered_move(Ok("standing"));
    assert_eq!(rig.movements(), [moved("down", Request::Home)]);
    rig.answered_move(Ok("Target/128/128/25 stand"));
    assert_eq!(rig.movements(), []);
    assert_eq!(rig.log(), ["handler down: acting on im:avatar"]);
}

#[test]
fn an_action_goes_on_after_its_movement_is_answered() {
    // Scenario "Come when called", without the bot: the message waits
    // for the arrival.
    let mut rig = Rig::new();
    rig.sight.state = Some(standing_at("Target", 25.0));
    rig.moving_on(
        "club",
        "im:avatar",
        &["action \"tp 128 128 25 Club\nim $ev.sender \\\"I am there\\\"\n\""],
    );
    rig.fire(&janes("go club"));
    assert_eq!(rig.sent(), []);
    rig.answered_move(Ok("arrived in Club"));
    assert_eq!(rig.sent(), [pair("club", "I am there")]);
    // Scenario "A teleport that fails": the action ends there.
    rig.fire(&janes("go club"));
    rig.answered_move(Err("region \"Club\" not found"));
    assert_eq!(rig.sent(), []);
    assert_eq!(
        rig.log().last().map(String::as_str),
        Some("handler club: tp 128 128 25 Club refused: region \"Club\" not found")
    );
}

// ------------------------------------------- the events that are held back

#[test]
fn its_own_arrival_is_handed_to_no_scripted_handler() {
    // Scenario "Its own arrival".
    let mut rig = Rig::new();
    rig.sight.state = Some(standing_at("Target", 25.0));
    rig.moving_on("hop", "region:entered", &["action tp 128 128 25 Club"]);
    rig.logging("log", "region");
    rig.fire(&entered("Home"));
    assert_eq!(rig.sent(), [pair("log", "region:entered")]);
    assert_eq!(rig.movements(), [moved("hop", tp_to("128 128 25 Club"))]);
    rig.fire(&left());
    // The outcome fires in the same pass as the answer, before the
    // handlers take it, and after it as well.
    rig.answer_move(Ok("arrived in Club"));
    rig.fire(&entered("Club"));
    rig.fire(&teleport(None));
    assert_eq!(rig.movements(), []);
    assert_eq!(rig.sent(), []);
    assert_eq!(
        rig.log(),
        ["handler hop: acting on region:entered", "handler log: acting on region:entered"]
    );
    // The next arrival is handed on.
    rig.fire(&entered("Club"));
    assert_eq!(rig.sent(), [pair("log", "region:entered")]);
}

#[test]
fn the_outcome_is_held_back_whichever_comes_first() {
    // The event before the answer.
    let mut rig = Rig::new();
    rig.sight.state = Some(standing_at("Target", 25.0));
    rig.moving_on("club", "im:avatar", &["action tp 128 128 25 Club"]);
    rig.logging("log", "teleport");
    rig.fire(&janes("go club"));
    rig.fire(&teleport(None));
    rig.answered_move(Ok("arrived in Club"));
    assert_eq!(rig.sent(), []);
    // Scenario "A teleport that fails": the answer before the event.
    rig.fire(&janes("go club"));
    rig.answer_move(Err("teleport failed: no such region"));
    rig.fire(&teleport(Some("no such region")));
    assert_eq!(rig.sent(), []);
    let log = rig.log();
    assert_eq!(
        log.last().map(String::as_str),
        Some("handler club: tp 128 128 25 Club refused: teleport failed: no such region"),
        "{log:?}"
    );
    // And an arrival that is no action's is handed on.
    rig.fire(&teleport(None));
    assert_eq!(rig.sent(), [pair("log", "teleport:arrived")]);
}

#[test]
fn another_handlers_arrival_is_held_back_too() {
    // Scenario "Another handler's arrival".
    let mut rig = Rig::new();
    rig.sight.state = Some(standing_at("Target", 25.0));
    rig.moving_on("club", "im:avatar", &["action tp 128 128 25 Club"]);
    rig.logging("log", "region:entered");
    rig.fire(&janes("go club"));
    rig.fire(&left());
    rig.answer_move(Ok("arrived in Club"));
    rig.fire(&entered("Club"));
    assert_eq!(rig.sent(), []);
}

#[test]
fn a_sit_on_arrival_is_its_own() {
    // Scenario "On arrival, sit".
    let mut rig = Rig::new();
    rig.sight.state = Some(standing_at("Home", 25.0));
    rig.moving_on("arrive", "region:entered", &[&format!("action sit {}", sofa())]);
    rig.logging("seated", "sit:seated");
    rig.fire(&entered("Home"));
    assert_eq!(rig.movements(), [moved("arrive", Request::Sit(sofa().to_string()))]);
    rig.fire(&seated_on(sofa()));
    rig.answered_move(Ok("seated"));
    assert_eq!(rig.sent(), []);
    // A sit on the ground is answered at once: no window of its own.
    let mut rig = Rig::new();
    rig.moving_on("down", "im:avatar", &["action sit ground"]);
    rig.logging("log", "sit");
    rig.fire(&janes("sit"));
    rig.answered_move(Ok("on the ground"));
    rig.fire(&sit(SitChangeKind::Failed {
        reason: "no room".to_string(),
    }));
    assert_eq!(rig.sent(), [pair("log", "sit:failed")]);
}

#[test]
fn the_stand_up_of_a_teleport_out_of_a_seat_is_its_own() {
    // Scenario "Taken off its seat": the stand-up before the arrival.
    let mut rig = Rig::new();
    rig.sight.state = Some(on_bench("Target"));
    rig.moving_on("club", "im:avatar", &["action tp 128 128 25 Club"]);
    rig.logging("stood", "sit:stood");
    rig.fire(&janes("go club"));
    rig.fire(&stood());
    rig.answered_move(Ok("arrived in Club"));
    assert_eq!(rig.sent(), []);
    // The next one is the operator's.
    rig.fire(&stood());
    assert_eq!(rig.sent(), [pair("stood", "sit:stood")]);
    // After the arrival, outside the window.
    rig.sight.state = Some(on_bench("Target"));
    rig.fire(&janes("go club"));
    rig.answered_move(Ok("arrived in Club"));
    rig.sight.state = Some(standing_at("Club", 25.0));
    rig.fire(&stood());
    assert_eq!(rig.sent(), []);
    rig.fire(&stood());
    assert_eq!(rig.sent(), [pair("stood", "sit:stood")]);
    // An accepted teleport offer takes it off its seat as well.
    rig.hold_accepts = true;
    rig.sight.state = Some(on_bench("Target"));
    rig.moving_on("tp", "request:tp", &["action accept $ev"]);
    rig.asked(jane_doe(), tp());
    rig.answered_move(Ok("accepted"));
    rig.fire(&stood());
    assert_eq!(rig.sent(), []);
}

#[test]
fn the_stand_up_of_a_stand_is_its_own_and_the_operators_is_not() {
    // Scenario "A stand of an action".
    let mut rig = Rig::new();
    rig.sight.state = Some(on_bench("Target"));
    rig.moving_on("up", "im:avatar", &["action stand"]);
    rig.moving_on("stood", "sit:stood", &[&format!("action sit {}", bench())]);
    rig.fire(&janes("stand up"));
    rig.answered_move(Ok("standing"));
    rig.sight.state = Some(standing_at("Target", 25.0));
    rig.fire(&stood());
    assert_eq!(rig.movements(), []);
    // Scenario "The operator's stand afterwards".
    rig.sight.state = Some(on_bench("Target"));
    rig.fire(&seated_on(bench()));
    rig.sight.state = Some(standing_at("Target", 25.0));
    rig.fire(&stood());
    assert_eq!(rig.movements(), [moved("stood", Request::Sit(bench().to_string()))]);
    // The stand-up of a stand of an action while the avatar stands is
    // none of its own.
    rig.answered_move(Ok("seated"));
    rig.sight.state = Some(standing_at("Target", 25.0));
    rig.fire(&janes("stand up"));
    rig.answered_move(Ok("standing"));
    rig.fire(&stood());
    assert_eq!(rig.movements().len(), 1);
}

#[test]
fn what_is_owed_is_forgotten_with_a_refusal_a_seat_or_the_session() {
    let fresh = || {
        let mut rig = Rig::new();
        rig.sight.state = Some(on_bench("Target"));
        rig.moving_on("club", "im:avatar", &["action tp 128 128 25 Club"]);
        rig.moving_on("up", "im:object", &["action stand"]);
        rig.logging("stood", "sit:stood");
        rig
    };
    // A refused `tp` took the avatar off no seat.
    let mut rig = fresh();
    rig.fire(&janes("go club"));
    rig.answered_move(Err("tploc, held by Collar"));
    rig.fire(&stood());
    assert_eq!(rig.sent(), [pair("stood", "sit:stood")]);
    // A seat outside a window.
    let mut rig = fresh();
    rig.fire(&objects_saying(Some(bench()), jane(), "up"));
    rig.answered_move(Ok("standing"));
    rig.fire(&seated_on(bench()));
    rig.fire(&stood());
    assert_eq!(rig.sent(), [pair("stood", "sit:stood")]);
    // The session.
    let mut rig = fresh();
    rig.fire(&objects_saying(Some(bench()), jane(), "up"));
    rig.answered_move(Ok("standing"));
    rig.fire(&lost("kicked"));
    rig.fire(&login("Target"));
    rig.fire(&stood());
    assert_eq!(rig.sent(), [pair("stood", "sit:stood")]);
}

#[test]
fn other_events_go_on_during_a_movement() {
    // Scenario "Other events go on".
    let mut rig = Rig::new();
    rig.sight.state = Some(standing_at("Target", 25.0));
    rig.moving_on("club", "im:avatar", &["action tp 128 128 25 Club"]);
    rig.logging("warn", "alert");
    rig.logging("log", "session");
    rig.fire(&janes("go club"));
    rig.fire(&alert("Region restarting in 5 minutes"));
    rig.fire(&login("Club"));
    assert_eq!(rig.sent(), [pair("warn", "alert"), pair("log", "session:login")]);
}

#[test]
fn a_dropped_event_writes_no_line_and_is_not_counted() {
    let mut rig = Rig::new();
    rig.sight.state = Some(standing_at("Target", 25.0));
    rig.moving_on("club", "im:avatar", &["action tp 128 128 25 Club"]);
    rig.moving_on("log", "region", &["rate limit 1", "action im jane.doe $ev.type"]);
    rig.fire(&janes("go club"));
    rig.log();
    for _ in 0..5 {
        rig.fire(&left());
        rig.fire(&entered("Club"));
    }
    rig.answered_move(Ok("arrived in Club"));
    assert_eq!(rig.log(), [] as [String; 0]);
    // The limit of one has not been reached.
    rig.fire(&entered("Club"));
    assert_eq!(rig.sent(), [pair("log", "region:entered")]);
    assert_eq!(rig.state("log"), "enabled");
}

#[test]
fn a_message_a_payment_or_an_answer_in_flight_holds_nothing_back() {
    let mut rig = Rig::new();
    rig.sight.dialogs.push(1);
    rig.moving_on("greet", "im:avatar", &["action im $ev.sender hello"]);
    rig.moving_on("tip", "im:object", &["action pay 1 avatar jane.doe"]);
    rig.moving_on("menu", "dialog", &["action dialog answer $ev Yes"]);
    rig.logging("log", "region:entered");
    let events = [
        janes("hi"),
        objects_saying(Some(bench()), jane(), "tip"),
        dialog_of(&vendors(1, -7700, &["Yes"])),
    ];
    for event in events {
        // The command is given, and not answered yet.
        rig.handlers.fire(&event, &rig.sight, rig.now);
        let job = rig.handlers.next(&rig.sight, rig.now).expect("a command is given");
        rig.handlers.fire(&entered("Club"), &rig.sight, rig.now);
        let next = rig.handlers.next(&rig.sight, rig.now).expect("log acts");
        assert_eq!(next.handler, "log", "{:?}", job.request);
        let _ = job.reply.send(Response::Ok(None));
        let _ = next.reply.send(Response::Ok(None));
        assert_eq!(rig.handlers.next(&rig.sight, rig.now).map(|job| job.handler), None);
    }
}

// -------------------------------------------------- a spawned movement

/// `club` teleports with `spawn` and tells Jane it is leaving.
fn leaving(first: &str) -> Rig {
    let mut rig = Rig::new();
    rig.sight.state = Some(standing_at("Target", 25.0));
    rig.moving_on(
        "club",
        "im:avatar",
        &[
            &format!("action \"{first} tp 128 128 25 Club\nim jane.doe leaving\""),
            "pause period 1m",
        ],
    );
    rig
}

#[test]
fn a_spawned_teleport_lets_the_action_go_on() {
    // Scenario "Succeeded with a command under way" of "Carrying out an
    // action". The stand-in answers the message at once; a session
    // refuses it while the avatar travels ("Commands after a spawned
    // teleport"), which is the bot's to say and not the handlers'.
    let mut rig = leaving("spawn");
    rig.fire(&janes("go club"));
    assert_eq!(rig.movements(), [moved("club", tp_to("128 128 25 Club"))]);
    assert_eq!(rig.sent(), [pair("club", "leaving")]);
    // The action succeeded before the arrival: its pause runs.
    assert!(rig.ok("club show").contains("running: 1\n"));
    rig.answered_move(Ok("arrived in Club"));
    assert_eq!(rig.log(), ["handler club: acting on im:avatar"]);
    // The one command of an action, spawned.
    let mut rig = Rig::new();
    rig.sight.state = Some(standing_at("Target", 25.0));
    rig.moving_on("hop", "im:avatar", &["action spawn tp 128 128 25 Club", "pause period 1m"]);
    rig.fire(&janes("go"));
    assert!(rig.ok("hop show").contains("running: 1\n"));
}

#[test]
fn a_spawned_teleport_refused_at_once_ends_the_action_unless_tried() {
    // Scenarios "Refused at once" and "Refused at once under try" of
    // "Spawn in an action".
    for (first, sent) in [("spawn", false), ("try spawn", true)] {
        let mut rig = leaving(first);
        rig.handlers.fire(&janes("go club"), &rig.sight, rig.now);
        let job = rig.handlers.next(&rig.sight, rig.now).expect("the tp is given");
        assert_eq!(job.request, tp_to("128 128 25 Club"));
        let refusal = "refused by RLV: tploc, held by Collar";
        job.reply.send(Response::Error(refusal.to_string())).unwrap();
        rig.carry_out();
        let leaving = match sent {
            true => vec![pair("club", "leaving")],
            false => vec![],
        };
        assert_eq!(rig.sent(), leaving, "{first}");
        let log = rig.log();
        assert_eq!(log[1], format!("handler club: tp 128 128 25 Club refused: {refusal}"), "{first}");
        let running = if sent { "running: 1\n" } else { "running: 0\n" };
        assert!(rig.ok("club show").contains(running), "{first}");
    }
}

#[test]
fn a_spawned_teleport_that_fails_later_is_in_the_log_only() {
    // Scenarios "A teleport that fails later" and "Disabled meanwhile"
    // of "A spawned command that ends later".
    let mut rig = leaving("spawn");
    rig.fire(&janes("go club"));
    assert_eq!(rig.sent(), [pair("club", "leaving")]);
    rig.log();
    rig.ok("club disable");
    rig.answered_move(Err("region \"Club\" not found"));
    assert_eq!(rig.log(), ["handler club: tp 128 128 25 Club refused: region \"Club\" not found"]);
    // The action succeeded all the same.
    assert!(rig.ok("club show").contains("running: 1\n"));
}

#[test]
fn the_next_firing_does_not_wait_for_a_spawned_teleport() {
    // Scenario "The next firing" of "A spawned command that ends later".
    let mut rig = leaving("spawn");
    rig.ok("club pause period 0");
    rig.fire(&janes("go club"));
    rig.fire(&johns("go club too"));
    assert_eq!(rig.sent(), [pair("club", "leaving"), pair("club", "leaving")]);
    assert_eq!(rig.movements().len(), 2);
}

#[test]
fn the_arrival_of_a_spawned_teleport_is_held_back_until_it_ends() {
    // Scenario "The arrival of a spawned teleport" of "Events of a
    // spawned command".
    let mut rig = Rig::new();
    rig.sight.state = Some(standing_at("Target", 25.0));
    rig.moving_on("club", "im:avatar", &["action spawn tp 128 128 25 Club"]);
    rig.moving_on("log", "region:entered", &["action im jane.doe $ev.region"]);
    rig.fire(&janes("go club"));
    assert!(rig.handlers.list[0].firing.is_none(), "its action has ended");
    rig.fire(&left());
    rig.answer_move(Ok("arrived in Club"));
    rig.fire(&entered("Club"));
    assert_eq!(rig.sent(), []);
    // The operator's teleport, after it: handed on.
    rig.fire(&entered("Target"));
    assert_eq!(rig.sent(), [pair("log", "Target")]);
}

#[test]
fn a_spawned_teleport_off_a_seat_owes_the_stand_up() {
    // Scenario "Taken off its seat" of "Events of a spawned command".
    let mut rig = Rig::new();
    rig.sight.state = Some(on_bench("Target"));
    rig.moving_on("club", "im:avatar", &["action spawn tp 128 128 25 Club"]);
    rig.logging("stood", "sit:stood");
    rig.fire(&janes("go club"));
    assert!(rig.handlers.list[0].firing.is_none(), "its action has ended");
    rig.fire(&stood());
    rig.answered_move(Ok("arrived in Club"));
    assert_eq!(rig.sent(), []);
    // The next stand-up is handed on.
    rig.fire(&stood());
    assert_eq!(rig.sent(), [pair("stood", "sit:stood")]);
}
