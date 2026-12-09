//! Handlers for `state`: the event in a filter, the pace of a handler for
//! it and `rate pace`, how the changes within a pace fold into one and
//! what `old` is, one `state` event at a time, what a handler that stops
//! acting forgets, and a handler for `state` that moves the avatar. The
//! bot's `state` events are made here by hand, and the test moves the
//! clock.

use super::*;
use russel_core::events::{avatar_state, AvatarState, Found, Lookup, Owner, StateChange};
use russel_protocol::surroundings::Sitting;

fn bench() -> Uuid {
    Uuid::from_bytes([0xbe; 16])
}

fn landmark() -> Uuid {
    Uuid::from_bytes([0x1a; 16])
}

fn russel() -> events::Avatar {
    events::Avatar::new(Uuid::from_bytes([0x5e; 16]), "Russel Bot", None)
}

fn millis(count: u64) -> Duration {
    Duration::from_millis(count)
}

fn seconds(count: u64) -> Duration {
    Duration::from_secs(count)
}

/// The avatar standing at `x`, 128, `z` in `region`.
fn standing_at(region: &str, x: f32, z: f32) -> AvatarState {
    let at = Some([x, 128.0, z]);
    avatar_state(region, at, at, false, Sitting::Standing, "")
}

/// The avatar standing at 128, 128, `z` in `region`.
fn standing(region: &str, z: f32) -> AvatarState {
    standing_at(region, 128.0, z)
}

/// The avatar sitting on the ground at 128, 128, `z` in `region`.
fn grounded(region: &str, z: f32) -> AvatarState {
    let at = Some([128.0, 128.0, z]);
    avatar_state(region, at, at, false, Sitting::Ground, "")
}

/// The avatar seated on `prim` in `Target`, which the simulator has
/// placed at `x`, 128, 26.
fn seated_on(prim: Uuid, x: f32) -> AvatarState {
    let on_seat = Some([0.0, 0.0, 0.6]);
    avatar_state("Target", Some([x, 128.0, 26.0]), on_seat, true, Sitting::Object(prim), "Bench")
}

/// A rig whose bot is logged in, standing at 128, 128, 25 in `Target`.
fn in_target() -> Rig {
    let mut rig = Rig::new();
    rig.sight.me = Some(russel());
    rig.sight.state = Some(standing("Target", 25.0));
    rig
}

impl Rig {
    /// The bot finds its avatar in `state`, and fires the `state` event
    /// of the change at the rig's time; the handlers go on.
    fn becomes(&mut self, state: Option<AvatarState>) {
        let event = self.change_to(state);
        self.fire(&event);
    }

    /// The same, standing at 128, 128, `z` in `region`.
    fn stands(&mut self, region: &str, z: f32) {
        self.becomes(Some(standing(region, z)));
    }

    /// The `state` event of a change to `state` from the state the avatar
    /// had, at the rig's time, in seconds since 1970; the avatar is in
    /// `state` from now on, as `$me.state` reads it.
    fn change_to(&mut self, state: Option<AvatarState>) -> Event {
        let old = std::mem::replace(&mut self.sight.state, state.clone());
        let time = 1_700_000_000 + self.now.duration_since(self.began).as_secs();
        Event::State(StateChange { time, state, old })
    }

    /// The clock moves on by `by`, and the handlers go on.
    fn wait(&mut self, by: Duration) {
        self.now += by;
        self.carry_out();
    }

    /// The clock is at `at`, and the handlers go on.
    fn at(&mut self, at: Instant) {
        self.now = at;
        self.carry_out();
    }

    /// Makes `name` for `state` with these lines of `handler` after its
    /// event, and enables it.
    fn watching(&mut self, name: &str, lines: &[&str]) {
        self.ok(&format!("{name} event state"));
        for line in lines {
            self.ok(&format!("{name} {line}"));
        }
        self.ok(&format!("{name} enable"));
    }

    /// The same, with no test, whose action tells Jane the regions of
    /// `old` and `state`.
    fn reporting(&mut self, name: &str, lines: &[&str]) {
        let mut all = vec!["action im jane.doe $ev.old.region $ev.state.region"];
        all.extend(lines);
        self.watching(name, &all);
    }

    /// The same, whose action tells Jane its name.
    fn announcing(&mut self, name: &str, lines: &[&str]) {
        let action = format!("action im jane.doe {name}");
        let mut all = vec![action.as_str()];
        all.extend(lines);
        self.watching(name, &all);
    }

    /// The names of the handlers that sent Jane something since the last
    /// look, in order.
    fn names(&mut self) -> Vec<String> {
        self.sent().into_iter().map(|(handler, _)| handler).collect()
    }

    /// The handler `name`.
    fn handler(&self, name: &str) -> &Handler {
        let found = self.handlers.list.iter().find(|handler| handler.name == name);
        found.unwrap_or_else(|| panic!("no handler {name}"))
    }

    /// The handlers that acted since the last look, as the log says.
    fn acting(&mut self) -> Vec<String> {
        let lines = self.log();
        let acting = lines
            .iter()
            .filter_map(|line| line.strip_prefix("handler ")?.strip_suffix(": acting on state"));
        acting.map(str::to_string).collect()
    }

    /// The movements that wait for their answer, by their names.
    fn moves(&self) -> Vec<String> {
        let name = |request: &Request| match request {
            Request::Sit(on) => format!("sit {on}"),
            Request::Stand => "stand".to_string(),
            Request::Tp(args) => format!("tp {}", args.join(" ")),
            other => format!("{other:?}"),
        };
        self.moving.iter().map(|(_, request, _)| name(request)).collect()
    }

    /// The bot answers the first movement that waits; the handlers go on.
    fn move_answered(&mut self) {
        let (_, _, reply) = self.moving.pop_front().expect("a movement waits");
        let _ = reply.send(Response::Ok(None));
        self.carry_out();
    }
}

/// When the handlers are to be asked again.
fn deadline(rig: &Rig) -> Option<Instant> {
    rig.handlers.deadline()
}

/// The value at `at` of what the firing of `name` under way was handed.
fn firing_reads(rig: &Rig, name: &str, at: &str) -> Value {
    let firing = rig.handler(name).firing.as_ref().expect("a firing under way");
    firing.event.values.record.at(&path(at))
}

/// What the lookups of the event the handler `name` waits to act on
/// come to.
fn outcomes(rig: &Rig, name: &str) -> Outcomes {
    rig.handler(name).waiting[0].values.outcomes.clone()
}

fn text(text: &str) -> Value {
    Value::Text(text.to_string())
}

// ------------------------------------------------------ making and showing

#[test]
fn state_is_for_the_handler_command() {
    // Scenario "State is for the handler command" of "Event names".
    let mut rig = Rig::new();
    assert_eq!(rig.ok("fall event state"), "handler fall: made, disabled, for state");
    assert_eq!(rig.ok("list"), "fall\tstate\tdisabled");
    // Scenario "State is not for the handler command".
    let reason = rig.err("x event state:position");
    assert_eq!(
        reason,
        format!("`state:position` is no event; the events are {}", events::event_names())
    );
    assert!(reason.contains("`state`,"), "{reason}");
    assert_eq!(rig.ok("list"), "fall\tstate\tdisabled");
}

#[test]
fn show_gives_the_pace_of_a_handler_for_state_only() {
    // Scenario "The pace of a handler for state" of "Showing handlers".
    let mut rig = Rig::new();
    rig.set(&[
        "fall event state",
        "fall action im jane.doe moved",
        "greet event im",
        "greet action im $ev.sender hello",
    ]);
    assert_eq!(
        rig.ok("fall show"),
        "handler fall: disabled\nevent: state\nparameters: none\nfilter: none\npause: 0, key: none, running: 0\n\
         rate limit: 50 in 1m\npace: 1s\naction:\n  im jane.doe moved"
    );
    assert_eq!(
        rig.ok("greet show"),
        "handler greet: disabled\nevent: im\nparameters: none\nfilter: none\npause: 0, key: none, running: 0\n\
         rate limit: 50 in 1m\naction:\n  im $ev.sender hello"
    );
    // The pace is kept while the handler is for another event, and shown
    // again when it is for `state` again.
    rig.ok("fall rate pace 5s");
    rig.ok("fall event im");
    assert!(!rig.ok("fall show").contains("pace"));
    rig.ok("fall event state");
    assert!(rig.ok("fall show").contains("\npace: 5s\n"));
}

// ---------------------------------------------------------- setting the pace

#[test]
fn rate_pace_sets_the_pace() {
    // Scenario "Set" of "Setting the pace".
    let mut rig = in_target();
    rig.set(&["fall event state", "fall action im jane.doe moved"]);
    assert_eq!(rig.ok("fall rate pace 5s"), "handler fall: pace 5s");
    assert!(rig.ok("fall show").contains("\npace: 5s\n"));
    assert_eq!(rig.ok("fall rate pace 1h30m"), "handler fall: pace 1h30m");
    assert_eq!(rig.ok("fall rate pace 0"), "handler fall: pace 0");
    // On an enabled handler too.
    rig.ok("fall enable");
    assert_eq!(rig.ok("fall rate pace 5s"), "handler fall: pace 5s");
    // At most one `state` event in five seconds.
    let start = rig.now;
    rig.stands("Target", 24.0);
    assert_eq!(rig.count(), 1);
    for z in [23.0, 22.0, 21.0, 20.0] {
        rig.wait(seconds(1));
        rig.stands("Target", z);
    }
    assert_eq!(rig.count(), 0);
    assert_eq!(deadline(&rig), Some(start + seconds(5)));
    rig.at(start + seconds(5) - millis(1));
    assert_eq!(rig.count(), 0);
    rig.at(start + seconds(5));
    assert_eq!(rig.count(), 1);
}

#[test]
fn what_rate_pace_refuses() {
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "fall event state", "fall rate pace 5s"]);
    // Scenario "Not for state".
    let before = rig.ok("greet show");
    assert_eq!(
        rig.err("greet rate pace 5s"),
        "the handler `greet` is for `im:avatar`: only a handler for `state` or `timer` has a pace"
    );
    assert_eq!(rig.ok("greet show"), before);
    // Scenario "Not a duration": refused as `parse_duration` refuses it,
    // and so is a pace longer than 365 days.
    let reason = rig.err("fall rate pace soon");
    assert_eq!(reason, parse_duration("soon").unwrap_err());
    assert!(reason.contains("`soon`"), "{reason}");
    assert_eq!(rig.err("fall rate pace 366d"), parse_duration("366d").unwrap_err());
    assert_eq!(rig.err("fall rate pace 1.5s"), parse_duration("1.5s").unwrap_err());
    // Scenario "No argument", and two.
    for line in ["fall rate pace", "fall rate pace 1s 2s"] {
        assert_eq!(
            rig.err(line),
            "`handler NAME rate pace` takes 1 argument, a duration such as `5s`, or `0`",
            "{line}"
        );
    }
    assert!(rig.ok("fall show").contains("\npace: 5s\n"));
}

#[test]
fn every_event_with_the_pace_0() {
    // Scenario "Every event" of "Setting the pace".
    let mut rig = in_target();
    rig.watching("fall", &["rate pace 0", "action im jane.doe moved"]);
    for z in [24.0, 23.0, 22.0] {
        rig.stands("Target", z);
    }
    assert_eq!(rig.names(), ["fall", "fall", "fall"]);
    assert_eq!(deadline(&rig), None);
}

#[test]
fn the_pace_of_an_enabled_handler() {
    // Scenario "The pace of an enabled handler" of "Changing a handler".
    let mut rig = in_target();
    rig.announcing("fall", &[]);
    let start = rig.now;
    rig.stands("Target", 24.0);
    assert_eq!(rig.names(), ["fall"]);
    assert_eq!(rig.ok("fall rate pace 10s"), "handler fall: pace 10s");
    rig.wait(millis(500));
    rig.stands("Target", 23.0);
    // The event it is owed waits for the new pace.
    assert_eq!(deadline(&rig), Some(start + seconds(10)));
    for _ in 0..9 {
        rig.wait(seconds(1));
        rig.stands("Target", rig.sight.state.as_ref().unwrap().position.unwrap()[2] - 1.0);
    }
    assert_eq!(rig.names(), [] as [String; 0]);
    rig.at(start + seconds(10));
    assert_eq!(rig.names(), ["fall"]);
}

// ----------------------------------------------------------- the pace

#[test]
fn at_once() {
    // Scenario "At once".
    let mut rig = in_target();
    rig.reporting("watch", &[]);
    rig.stands("Target", 24.0);
    rig.sent();
    rig.wait(seconds(60));
    rig.becomes(Some(grounded("Target", 24.0)));
    assert_eq!(rig.sent(), [pair("watch", "Target Target")]);
    assert_eq!(deadline(&rig), None);
}

#[test]
fn folded_into_one() {
    // Scenario "Folded into one": the five states are told apart by
    // their regions.
    let mut rig = Rig::new();
    rig.sight.state = Some(standing("F0", 250.0));
    rig.reporting("watch", &[]);
    let start = rig.now;
    for number in 1..=5 {
        rig.stands(&format!("F{number}"), 250.0 - number as f32);
        rig.wait(millis(100));
    }
    assert_eq!(rig.sent(), [pair("watch", "F0 F1")]);
    assert_eq!(deadline(&rig), Some(start + seconds(1)));
    rig.at(start + seconds(1));
    assert_eq!(rig.sent(), [pair("watch", "F1 F5")]);
    // It was handed two events, and is owed none.
    assert_eq!(deadline(&rig), None);
    rig.wait(seconds(5));
    assert_eq!(rig.sent(), []);
}

#[test]
fn the_last_one_arrives() {
    // Scenario "The last one arrives".
    let mut rig = in_target();
    rig.watching("watch", &["filter add $ev.state.position.z == 18", "action im jane.doe landed"]);
    rig.announcing("all", &[]);
    let start = rig.now;
    rig.stands("Target", 200.0);
    assert_eq!(rig.names(), ["all"]);
    rig.wait(millis(250));
    rig.stands("Target", 18.0);
    assert_eq!(rig.names(), [] as [String; 0]);
    // No `state` event fires when the pace has passed.
    assert_eq!(deadline(&rig), Some(start + seconds(1)));
    rig.at(start + seconds(1));
    assert_eq!(rig.names(), ["watch", "all"]);
}

#[test]
fn back_where_it_was() {
    // Scenario "Back where it was".
    let mut rig = in_target();
    rig.reporting("watch", &[]);
    let start = rig.now;
    rig.stands("Target", 24.0);
    assert_eq!(rig.sent(), [pair("watch", "Target Target")]);
    rig.wait(millis(250));
    rig.becomes(Some(grounded("Target", 24.0)));
    assert!(rig.handler("watch").owed.is_some());
    rig.wait(millis(250));
    rig.stands("Target", 24.0);
    assert!(rig.handler("watch").owed.is_none());
    assert_eq!(deadline(&rig), None);
    rig.at(start + seconds(5));
    assert_eq!(rig.sent(), []);
}

#[test]
fn each_its_own() {
    // Scenario "Each its own": a fall of ten seconds, four states a
    // second.
    let mut rig = in_target();
    rig.announcing("quick", &[]);
    rig.announcing("slow", &["rate pace 1m"]);
    let start = rig.now;
    for step in 0..40u16 {
        rig.at(start + millis(250 * u64::from(step)));
        rig.stands("Target", 250.0 - f32::from(step));
    }
    rig.at(start + seconds(10));
    let names = rig.names();
    let quick = names.iter().filter(|name| *name == "quick").count();
    assert!((10..=11).contains(&quick), "{names:?}");
    assert_eq!(names.iter().filter(|name| *name == "slow").count(), 1, "{names:?}");
    assert_eq!(deadline(&rig), Some(start + seconds(60)));
    rig.at(start + seconds(60));
    assert_eq!(rig.names(), ["slow"]);
    assert_eq!(deadline(&rig), None);
}

// ---------------------------------------------- what the event carries

#[test]
fn old_is_what_it_was_handed() {
    // Scenario "Old is what it was handed".
    let mut rig = Rig::new();
    rig.sight.state = Some(standing("Target", 250.0));
    rig.announcing(
        "first",
        &["filter add $ev.old.position.z == 250", "filter add $ev.state.position.z == 240"],
    );
    rig.announcing(
        "second",
        &["filter add $ev.old.position.z == 240", "filter add $ev.state.position.z == 220"],
    );
    rig.announcing("any", &[]);
    let start = rig.now;
    for z in [240.0, 230.0, 220.0] {
        rig.stands("Target", z);
        rig.wait(millis(250));
    }
    assert_eq!(rig.names(), ["first", "any"]);
    rig.at(start + seconds(1));
    assert_eq!(rig.names(), ["second", "any"]);
}

#[test]
fn nothing_in_between_is_missed() {
    // Scenario "Nothing in between is missed": 20 metres are passed
    // between two events `low` is handed.
    let mut rig = in_target();
    rig.announcing(
        "low",
        &["filter add $ev.state.position.z < 20", "filter add $ev.old.position.z >= 20"],
    );
    let start = rig.now;
    for z in [22.0, 21.0, 19.0, 18.0] {
        rig.stands("Target", z);
        rig.wait(millis(200));
    }
    assert_eq!(rig.names(), [] as [String; 0]);
    rig.at(start + seconds(1));
    assert_eq!(rig.names(), ["low"]);
    rig.wait(seconds(1));
    rig.stands("Target", 17.0);
    assert_eq!(rig.names(), [] as [String; 0]);
}

#[test]
fn the_first_after_enable() {
    // Scenario "The first after enable": it carries the bot's `old`.
    let mut rig = in_target();
    rig.announcing(
        "watch",
        &["filter add $ev.old.position.x == 128", "filter add $ev.state.position.x == 130"],
    );
    rig.becomes(Some(standing_at("Target", 130.0, 25.0)));
    assert_eq!(rig.names(), ["watch"]);
}

#[test]
fn two_handlers_two_old_states() {
    // Scenario "Two handlers, two old states".
    let mut rig = in_target();
    rig.reporting("quick", &[]);
    rig.reporting("slow", &["rate pace 1m"]);
    let start = rig.now;
    rig.stands("Home", 25.0);
    assert_eq!(rig.sent(), [pair("quick", "Target Home"), pair("slow", "Target Home")]);
    rig.at(start + seconds(10));
    rig.stands("Club", 25.0);
    assert_eq!(rig.sent(), [pair("quick", "Home Club")]);
    rig.at(start + seconds(60));
    assert_eq!(rig.sent(), [pair("slow", "Home Club")]);
}

#[test]
fn the_time_of_a_folded_event_is_that_of_its_last_change() {
    let mut rig = in_target();
    rig.announcing("watch", &["rate pace 1m"]);
    let start = rig.now;
    rig.stands("Target", 24.0);
    rig.at(start + seconds(10));
    rig.stands("Target", 23.0);
    rig.at(start + seconds(20));
    rig.stands("Target", 22.0);
    rig.sent();
    // Handed over when the pace has passed, not carried out yet.
    rig.now = start + seconds(60);
    let index = rig.handlers.find("watch").unwrap();
    assert!(rig.handlers.hand_due(index, &rig.sight, rig.now));
    let handed = &rig.handler("watch").waiting[0].values.record;
    assert_eq!(handed.at(&path("time")), Value::Time(1_700_000_020));
    assert_eq!(handed.at(&path("old.position.z")), Value::Float(24.0));
    assert_eq!(handed.at(&path("state.position.z")), Value::Float(22.0));
}

#[test]
fn another_event_is_handed_as_before_with_one_reading_for_all() {
    let mut rig = in_target();
    rig.set(&[
        "a event im:avatar",
        "a action im jane.doe a",
        "a enable",
        "b event im",
        "b action im jane.doe b",
        "b enable",
    ]);
    rig.announcing("s", &[]);
    rig.announcing("t", &[]);
    rig.handlers.fire(&janes("hi"), &rig.sight, rig.now);
    assert!(Rc::ptr_eq(&outcomes(&rig, "a"), &outcomes(&rig, "b")));
    rig.carry_out();
    assert_eq!(rig.names(), ["a", "b"]);
    // A `state` event is read for each handler of its own.
    let event = rig.change_to(Some(standing("Target", 24.0)));
    rig.handlers.fire(&event, &rig.sight, rig.now);
    assert!(!Rc::ptr_eq(&outcomes(&rig, "s"), &outcomes(&rig, "t")));
    rig.carry_out();
    assert_eq!(rig.names(), ["s", "t"]);
}

// ------------------------------------------------------------ the filter

#[test]
fn sat_on_the_ground() {
    // Scenario "Sat on the ground".
    let mut rig = in_target();
    rig.announcing("ground", &["filter add $ev.state.sitting == ground"]);
    rig.becomes(Some(grounded("Target", 25.0)));
    assert_eq!(rig.names(), ["ground"]);
    rig.wait(seconds(2));
    rig.stands("Target", 25.0);
    assert_eq!(rig.names(), [] as [String; 0]);
}

#[test]
fn below_a_height() {
    // Scenario "Below a height": a fall from 250 metres to the ground at
    // 18, ten metres a quarter of a second.
    let mut rig = Rig::new();
    rig.sight.state = Some(standing("Target", 250.0));
    rig.announcing(
        "low",
        &["filter add $ev.state.position.z < 20", "filter add $ev.old.position.z >= 20"],
    );
    let start = rig.now;
    let mut z = 250.0;
    let mut step = 0;
    while z > 18.0 {
        step += 1;
        z = f32::max(z - 10.0, 18.0);
        rig.at(start + millis(250 * step));
        rig.stands("Target", z);
    }
    rig.wait(seconds(5));
    assert_eq!(rig.names(), ["low"]);
}

#[test]
fn another_region() {
    // Scenario "Another region".
    let mut rig = in_target();
    rig.announcing("moved", &["filter add $ev.state.region != $ev.old.region"]);
    rig.wait(seconds(2));
    rig.stands("Target", 24.0);
    assert_eq!(rig.names(), [] as [String; 0]);
    rig.wait(seconds(2));
    rig.stands("Home", 25.0);
    assert_eq!(rig.names(), ["moved"]);
}

#[test]
fn a_login() {
    // Scenario "A login": a test on a field of an absent `old` does not
    // hold, and `$ev.old is null` does.
    let mut rig = Rig::new();
    rig.announcing("first", &["filter add $ev.old is null"]);
    rig.announcing("region", &["filter add $ev.state.region != $ev.old.region"]);
    rig.announcing(
        "either",
        &["filter expression $ev.old is null or $ev.state.region != $ev.old.region"],
    );
    rig.stands("Target", 25.0);
    assert_eq!(rig.names(), ["first", "either"]);
}

#[test]
fn a_lost_session() {
    // Scenario "A lost session".
    let mut rig = in_target();
    rig.watching("gone", &["filter add $ev.state is null", "action im jane.doe $ev.old.region"]);
    rig.becomes(None);
    assert_eq!(rig.sent(), [pair("gone", "Target")]);
}

#[test]
fn a_state_as_a_whole() {
    // Scenario "A state as a whole".
    let mut rig = Rig::new();
    rig.set(&["h event state", "h filter add $ev.state == $ev.old", "h action im jane.doe x"]);
    let reason = rig.err("h enable");
    assert!(reason.contains("`AvatarState`"), "{reason}");
    // Nor is a state a value of a pause key; its region is.
    rig.set(&["h filter clear", "h pause key $ev.state"]);
    let reason = rig.err("h enable");
    assert!(reason.contains("`AvatarState`") && reason.contains("pause key"), "{reason}");
    rig.set(&["h pause key $ev.state.region", "h enable"]);
    assert_eq!(rig.state("h"), "enabled");
}

#[test]
fn the_seat() {
    // Scenario "The seat": the owner is looked up, and the test answers.
    let mine = (Lookup::Owner(bench()), Ok(Found::Owner(Owner::Avatar(russel()))));
    let janes_prim = (
        Lookup::Owner(bench()),
        Ok(Found::Owner(Owner::Avatar(events::Avatar::new(jane(), "", None)))),
    );
    for ((lookup, outcome), holds) in [(mine, true), (janes_prim, false)] {
        let mut rig = in_target();
        rig.announcing(
            "mine",
            &["filter add $ev.state.sitting == object", "filter add $ev.state.seat.owner == $me"],
        );
        rig.becomes(Some(seated_on(bench(), 128.0)));
        assert_eq!(rig.names(), [] as [String; 0]);
        assert_eq!(rig.lookups(), [Lookup::Owner(bench())]);
        rig.looked_up(lookup, outcome);
        assert_eq!(rig.names().len(), usize::from(holds));
    }
    // A lookup that fails: the test does not hold, and the log says so.
    let mut rig = in_target();
    rig.announcing(
        "mine",
        &["filter add $ev.state.sitting == object", "filter add $ev.state.seat.owner == $me"],
    );
    rig.becomes(Some(seated_on(bench(), 128.0)));
    rig.looked_up(Lookup::Owner(bench()), Err("the grid did not say".to_string()));
    assert_eq!(rig.names(), [] as [String; 0]);
    assert_eq!(
        rig.log(),
        ["handler mine: lookup of `$ev.state.seat.owner` failed: the grid did not say"]
    );
}

// ---------------------------------------------- one state event at a time

#[test]
fn a_slow_action() {
    // Scenario "A slow action": the avatar falls for twenty seconds while
    // a firing sleeps.
    let mut rig = in_target();
    rig.watching("tell", &["action \"sleep 30s\nim jane.doe $ev.old.region $ev.state.region\""]);
    let start = rig.now;
    rig.stands("Top", 250.0);
    for step in 1..=20u16 {
        rig.at(start + seconds(u64::from(step)));
        rig.stands(&format!("F{step}"), 250.0 - 10.0 * f32::from(step));
        let tell = rig.handler("tell");
        assert!(tell.waiting.is_empty() && tell.filtering.is_empty(), "{step}");
        // Busy, it needs no deadline of its pace: the sleep's is the one.
        assert_eq!(deadline(&rig), Some(start + seconds(30)), "{step}");
    }
    assert_eq!(rig.sent(), []);
    // The firing ends, and in the same pass the handler is handed one
    // event, from what it was last handed to where the avatar landed.
    rig.at(start + seconds(30));
    assert_eq!(rig.sent(), [pair("tell", "Target Top")]);
    assert_eq!(firing_reads(&rig, "tell", "old.region"), text("Top"));
    assert_eq!(firing_reads(&rig, "tell", "state.region"), text("F20"));
    rig.at(start + seconds(60));
    assert_eq!(rig.sent(), [pair("tell", "Top F20")]);
    assert_eq!(deadline(&rig), None);
}

#[test]
fn a_filter_that_waits() {
    // Scenario "A filter that waits": the seat moves while its owner is
    // looked up.
    let mut rig = in_target();
    rig.announcing(
        "mine",
        &["filter add $ev.state.sitting == object", "filter add $ev.state.seat.owner == $me"],
    );
    let start = rig.now;
    rig.becomes(Some(seated_on(bench(), 128.0)));
    assert_eq!(rig.lookups(), [Lookup::Owner(bench())]);
    for x in [130.0, 131.0] {
        rig.wait(millis(250));
        rig.becomes(Some(seated_on(bench(), x)));
        let handler = rig.handler("mine");
        assert_eq!(handler.filtering.len(), 1);
        assert_eq!(handler.seen, Some(Some(seated_on(bench(), 128.0))));
    }
    assert_eq!(deadline(&rig), None);
    rig.wait(millis(100));
    rig.looked_up(Lookup::Owner(bench()), Ok(Found::Owner(Owner::Avatar(russel()))));
    assert_eq!(rig.names(), ["mine"]);
    // Free, it is handed the seat where it then is when its pace has
    // passed.
    assert_eq!(deadline(&rig), Some(start + seconds(1)));
    rig.at(start + seconds(1));
    assert_eq!(rig.handler("mine").seen, Some(Some(seated_on(bench(), 131.0))));
    assert_eq!(rig.names(), ["mine"]);
}

#[test]
fn free_again() {
    // Scenario "Free again": the firing ends half a second after its
    // event was handed over, when the bot answers its `stand`.
    let mut rig = in_target();
    rig.watching("tell", &["action \"stand\nim jane.doe moved\""]);
    let start = rig.now;
    rig.stands("Target", 24.0);
    assert_eq!(rig.moves(), ["stand"]);
    rig.at(start + millis(250));
    rig.stands("Target", 23.0);
    rig.at(start + millis(500));
    rig.move_answered();
    assert_eq!(rig.names(), ["tell"]);
    assert!(rig.handler("tell").free());
    assert_eq!(rig.moves(), [] as [String; 0]);
    assert_eq!(deadline(&rig), Some(start + seconds(1)));
    rig.at(start + seconds(1));
    assert_eq!(rig.moves(), ["stand"]);
}

#[test]
fn a_spawned_command_does_not_keep_it_busy() {
    let mut rig = in_target();
    rig.watching("hop", &["action spawn tp 128 128 25 Club"]);
    let start = rig.now;
    rig.stands("Target", 24.0);
    assert_eq!(rig.moves(), ["tp 128 128 25 Club"]);
    assert!(rig.handler("hop").free());
    rig.at(start + seconds(1));
    rig.stands("Target", 23.0);
    assert_eq!(rig.moves(), ["tp 128 128 25 Club", "tp 128 128 25 Club"]);
}

// --------------------------------------------- a handler that stops acting

#[test]
fn disabled_within_its_pace() {
    // Scenario "Disabled within its pace".
    let mut rig = in_target();
    rig.announcing("watch", &[]);
    let start = rig.now;
    rig.stands("Target", 24.0);
    assert_eq!(rig.names(), ["watch"]);
    rig.at(start + millis(250));
    rig.stands("Target", 23.0);
    rig.ok("watch disable");
    assert_eq!(deadline(&rig), None);
    rig.at(start + seconds(1));
    rig.ok("watch enable");
    rig.at(start + seconds(5));
    assert_eq!(rig.names(), [] as [String; 0]);
}

#[test]
fn enabled_again() {
    // Scenario "Enabled again".
    let mut rig = in_target();
    rig.reporting("watch", &[]);
    rig.ok("watch disable");
    rig.stands("Home", 25.0);
    rig.ok("watch enable");
    rig.carry_out();
    assert_eq!(rig.sent(), []);
    rig.becomes(Some(grounded("Home", 25.0)));
    assert_eq!(rig.sent(), [pair("watch", "Home Home")]);
}

#[test]
fn its_rate_limit() {
    // Scenario "Its rate limit".
    let mut rig = in_target();
    rig.announcing("watch", &["rate limit 2"]);
    for z in [24.0, 23.0, 22.0] {
        rig.stands("Target", z);
        rig.wait(seconds(10));
    }
    assert_eq!(rig.names(), ["watch", "watch"]);
    assert_eq!(
        rig.log(),
        [
            "handler watch: acting on state",
            "handler watch: acting on state",
            "handler watch: disabled by its rate limit of 2 in 1m; `handler watch enable` switches it on again"
        ]
    );
    let watch = rig.handler("watch");
    assert_eq!((watch.seen.clone(), watch.handed, watch.owed.clone()), (None, None, None));
    rig.stands("Target", 21.0);
    rig.wait(seconds(60));
    assert_eq!(rig.names(), [] as [String; 0]);
    rig.ok("watch enable");
    rig.stands("Target", 20.0);
    assert_eq!(rig.names(), ["watch"]);
}

#[test]
fn a_dependent_handler_for_state() {
    let mut rig = in_target();
    rig.set(&[
        "watch event state",
        "watch action im jane.doe watch",
        "watch pause period 1h",
        "watch pause key $ev.state.region",
    ]);
    assert_eq!(
        rig.ok("watch pause on state $ev.state.region"),
        "handler watch:pause: made, enabled, for state: handler parent pause start $ev.state.region"
    );
    rig.ok("watch enable");
    // It has a pace of its own.
    assert!(rig.ok("watch:pause show").contains("\npace: 1s\n"));
    rig.ok("watch:pause rate pace 5s");
    assert!(rig.ok("watch show").contains("\npace: 1s\n"));
    rig.stands("Target", 24.0);
    assert_eq!(rig.names(), ["watch"]);
    assert!(rig.ok("watch show").contains("running: 1"));
    // While its base is disabled it is handed nothing, and forgets.
    rig.ok("watch disable");
    rig.ok("watch pause reset");
    rig.wait(seconds(10));
    rig.stands("Home", 25.0);
    assert!(rig.ok("watch show").contains("running: 0"));
    assert_eq!(rig.handler("watch:pause").seen, None);
    assert_eq!(rig.state("watch:pause"), "enabled, and not acting while `watch` is disabled");
}

// ----------------------------------------------- movement in a handler for state

#[test]
fn a_handler_for_state_may_move_the_avatar() {
    let movements = [
        "tp 128 128 25 Home".to_string(),
        format!("tplm {}", landmark()),
        "requesttp jane.doe".to_string(),
        format!("sit {}", bench()),
        "stand".to_string(),
        "home".to_string(),
    ];
    let mut rig = Rig::new();
    for (number, movement) in movements.iter().enumerate() {
        rig.set(&[
            &format!("s{number} event state"),
            &format!("s{number} action {movement}"),
            &format!("m{number} event moved"),
            &format!("m{number} action {movement}"),
        ]);
        assert_eq!(rig.ok(&format!("s{number} enable")), format!("handler s{number}: enabled"));
        let reason = rig.err(&format!("m{number} enable"));
        assert!(
            reason.contains("a handler for `moved` does not move the avatar"),
            "{movement}: {reason}"
        );
    }
}

#[test]
fn up_from_the_ground() {
    // Scenario "Up from the ground", with a `state` event that comes while
    // the `stand` waits for its answer.
    let mut rig = in_target();
    rig.watching("up", &["filter add $ev.state.sitting == ground", "action stand"]);
    let start = rig.now;
    rig.becomes(Some(grounded("Target", 25.0)));
    assert_eq!(rig.moves(), ["stand"]);
    assert_eq!(rig.acting(), ["up"]);
    rig.at(start + millis(100));
    rig.becomes(Some(grounded("Target", 24.9)));
    assert!(rig.handler("up").owed.is_some(), "folded, not held back");
    rig.at(start + millis(200));
    rig.move_answered();
    rig.stands("Target", 24.9);
    rig.at(start + seconds(1));
    rig.at(start + seconds(5));
    assert_eq!(rig.acting(), [] as [String; 0]);
    assert_eq!(rig.moves(), [] as [String; 0]);
    assert_eq!(rig.handler("up").seen, Some(Some(standing("Target", 24.9))));
}

#[test]
fn back_to_its_seat() {
    // Scenario "Back to its seat".
    let mut rig = in_target();
    rig.sight.state = Some(seated_on(bench(), 128.0));
    rig.watching(
        "back",
        &[
            "filter add $ev.old.sitting == object",
            "filter add $ev.state.sitting == none",
            "action sit $ev.old.seat",
        ],
    );
    let start = rig.now;
    // A script unseats the avatar.
    rig.stands("Target", 25.0);
    assert_eq!(rig.moves(), [format!("sit {}", bench())]);
    rig.at(start + millis(300));
    rig.move_answered();
    rig.becomes(Some(seated_on(bench(), 128.0)));
    rig.at(start + seconds(5));
    assert_eq!(rig.acting(), ["back"]);
    assert_eq!(rig.moves(), [] as [String; 0]);
}

#[test]
fn a_handler_that_does_not_end() {
    // Scenario "A handler that does not end": the stand-in answers each
    // movement at once and the avatar comes to what it asked for.
    let mut rig = in_target();
    rig.watching("flip", &["action sit ground"]);
    rig.watching("flop", &["filter add $ev.state.sitting == ground", "action stand"]);
    let start = rig.now;
    rig.stands("Target", 24.0);
    let mut times: HashMap<String, Vec<Duration>> = HashMap::new();
    for tick in 0..=600u64 {
        rig.at(start + millis(100 * tick));
        while let Some((_, request, _)) = rig.moving.front() {
            let next = match request {
                Request::Sit(_) => grounded("Target", 24.0),
                _ => standing("Target", 24.0),
            };
            rig.move_answered();
            if rig.sight.state.as_ref() != Some(&next) {
                rig.becomes(Some(next));
            }
        }
        for name in rig.acting() {
            times.entry(name).or_default().push(rig.now - start);
        }
    }
    for name in ["flip", "flop"] {
        let acted = &times[name];
        assert!(acted.len() > 2, "{name}: {acted:?}");
        assert!(acted.windows(2).all(|two| two[1] - two[0] >= seconds(1)), "{name}: {acted:?}");
    }
    // Neither is let through more than its rate limit allows.
    assert!(times.values().all(|acted| acted.len() <= 50), "{times:?}");
}

// ------------------------------------------------------------ the README

/// The lines of the README's `startup` block that begins with `first`.
fn readme_handlers(first: &str) -> Vec<&'static str> {
    let readme: &'static str = include_str!("../../../../../README.md");
    let start = readme.find(&format!("startup = '''\n{first}\n")).expect("the block") + "startup = '''\n".len();
    let block = &readme[start..];
    block[..block.find("'''").unwrap()].lines().collect()
}

#[test]
fn the_readme_quotes_what_the_handlers_answer() {
    let readme: &'static str = include_str!("../../../../../README.md");
    let mut rig = Rig::new();
    rig.set(&["fall event state", "greet event im:avatar"]);
    let answer = rig.ok("fall rate pace 5s");
    let error = rig.err("greet rate pace 5s");
    for quoted in [answer, error] {
        assert!(readme.contains(&format!("```\n{quoted}\n```")), "{quoted}");
    }
    // Its examples are taken, and do what it says.
    let mut rig = in_target();
    for first in ["handler ground event state", "handler up event state"] {
        for line in readme_handlers(first) {
            let line = line.strip_prefix("handler ").unwrap().replace("\"Rig Owner\"", "jane.doe");
            rig.ok(&line);
        }
    }
    for name in ["ground", "low", "up", "back"] {
        assert_eq!(rig.state(name), "enabled", "{name}");
    }
    rig.becomes(Some(grounded("Target", 25.0)));
    assert_eq!(rig.sent(), [pair("ground", "ground")]);
    assert_eq!(rig.moves(), ["stand"]);
}
