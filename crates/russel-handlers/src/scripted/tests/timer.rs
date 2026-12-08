//! Handlers for `timer`: the event in the `handler` command, the pace of
//! such a handler and `rate pace`, when it is handed its events and from
//! when its count runs, what starts and forgets the count, and one event
//! at a time. Nothing fires a `timer` event: the test moves the clock and
//! reads the deadline after each step.

use super::*;
use russel_core::events::{avatar_state, AvatarState, Found, Lookup, Owner};
use russel_protocol::surroundings::Sitting;

fn millis(count: u64) -> Duration {
    Duration::from_millis(count)
}

fn seconds(count: u64) -> Duration {
    Duration::from_secs(count)
}

fn minutes(count: u64) -> Duration {
    Duration::from_secs(60 * count)
}

fn hours(count: u64) -> Duration {
    Duration::from_secs(3600 * count)
}

fn russel() -> events::Avatar {
    events::Avatar::new(Uuid::from_bytes([0x5e; 16]), "Russel Bot", None)
}

fn bench() -> Uuid {
    Uuid::from_bytes([0xbe; 16])
}

/// The avatar standing at 128, 128, 25 in `region`.
fn standing(region: &str) -> AvatarState {
    let at = Some([128.0, 128.0, 25.0]);
    avatar_state(region, at, at, false, Sitting::Standing, "")
}

/// A rig whose bot is logged in, standing in `region`.
fn online_in(region: &str) -> Rig {
    let mut rig = Rig::new();
    rig.sight.me = Some(russel());
    rig.sight.state = Some(standing(region));
    rig.sight.friends = Some(Vec::new());
    rig
}

impl Rig {
    /// Makes `name` for `timer` with the pace `pace` and these lines of
    /// `handler` after it, and enables it.
    fn timing(&mut self, name: &str, pace: &str, lines: &[&str]) {
        self.ok(&format!("{name} event timer"));
        self.ok(&format!("{name} rate pace {pace}"));
        for line in lines {
            self.ok(&format!("{name} {line}"));
        }
        self.ok(&format!("{name} enable"));
    }

    /// The clock is at `at`, and the handlers go on.
    fn to(&mut self, at: Instant) {
        self.now = at;
        self.carry_out();
    }

    /// The lines said since the last look, with the handlers that said
    /// them.
    fn lines(&mut self) -> Vec<(String, String)> {
        self.spoken().into_iter().map(|(handler, _, _, text)| (handler, text)).collect()
    }

    /// The handler `name`.
    fn timer(&self, name: &str) -> &Handler {
        let found = self.handlers.list.iter().find(|handler| handler.name == name);
        found.unwrap_or_else(|| panic!("no handler {name}"))
    }

    /// The handlers that began to act on an event since the last look, as
    /// the log says, in order.
    fn ticked(&mut self) -> Vec<String> {
        let lines = self.log();
        let acting = lines
            .iter()
            .filter_map(|line| line.strip_prefix("handler ")?.strip_suffix(": acting on timer"));
        acting.map(str::to_string).collect()
    }
}

fn line(handler: &str, text: &str) -> (String, String) {
    (handler.to_string(), text.to_string())
}

/// When the handlers are to be asked again.
fn deadline(rig: &Rig) -> Option<Instant> {
    rig.handlers.deadline()
}

/// The value at `at` of what the firing of `name` under way was handed.
fn firing_reads(rig: &Rig, name: &str, at: &str) -> Value {
    let firing = rig.timer(name).firing.as_ref().expect("a firing under way");
    firing.event.values.record.at(&path(at))
}

// ------------------------------------------------------- making and the pace

#[test]
fn a_timer_is_for_the_handler_command() {
    // Scenario "A timer is for the handler command" of "Event names".
    let mut rig = Rig::new();
    assert_eq!(rig.ok("x event timer"), "handler x: made, disabled, for timer");
    assert_eq!(rig.ok("list"), "x\ttimer\tdisabled");
    // Scenario "Nothing below a timer".
    let reason = rig.err("y event timer:hour");
    assert_eq!(
        reason,
        format!("`timer:hour` is no event; the events are {}", events::event_names())
    );
    assert!(reason.contains("`timer`"), "{reason}");
    assert_eq!(rig.ok("list"), "x\ttimer\tdisabled");
}

#[test]
fn rate_pace_for_a_timer_and_for_no_other_event() {
    let mut rig = Rig::new();
    rig.set(&["hourly event timer", "greet event im:avatar", "fall event state"]);
    // Scenario "For a timer".
    assert_eq!(rig.ok("hourly rate pace 1h"), "handler hourly: pace 1h");
    // Scenario "Not for state": the error names both events that have one.
    let before = rig.ok("greet show");
    let reason = rig.err("greet rate pace 5s");
    assert_eq!(
        reason,
        "the handler `greet` is for `im:avatar`: only a handler for `state` or `timer` has a pace"
    );
    assert_eq!(rig.ok("greet show"), before);
    // Scenario "Zero".
    let reason = rig.err("hourly rate pace 0");
    assert_eq!(
        reason,
        "`0` is no pace for `hourly`: the pace of a handler for `timer` is longer than `0`, `1s` or more"
    );
    assert!(reason.contains("`timer`") && reason.contains("`0`"), "{reason}");
    assert!(rig.ok("hourly show").contains("\npace: 1h\n"));
    // Scenario "Not a duration".
    let reason = rig.err("hourly rate pace often");
    assert_eq!(reason, parse_duration("often").unwrap_err());
    assert!(reason.contains("`often`"), "{reason}");
    assert!(rig.ok("hourly show").contains("\npace: 1h\n"));
    // The shortest pace is a second; `0` is still one for `state`.
    assert_eq!(rig.ok("hourly rate pace 1s"), "handler hourly: pace 1s");
    assert_eq!(rig.ok("fall rate pace 0"), "handler fall: pace 0");
}

#[test]
fn a_timer_without_a_pace_is_not_enabled() {
    // Scenario "A timer without a pace" of "Enabling a handler".
    let mut rig = Rig::new();
    rig.set(&["hourly event timer", "hourly action say Still here."]);
    assert_eq!(
        rig.err("hourly enable"),
        "the handler `hourly` is for `timer` and has no pace; `handler hourly rate pace DURATION` gives it one"
    );
    assert_eq!(rig.state("hourly"), "disabled");
    rig.ok("hourly rate pace 1h");
    assert_eq!(rig.ok("hourly enable"), "handler hourly: enabled");
    // The action is asked for first, as before.
    rig.ok("bare event timer");
    assert!(rig.err("bare enable").contains("has no action"));
}

#[test]
fn show_gives_the_pace_of_a_timer_or_none() {
    // Scenario "The pace of a handler for timer" of "Showing handlers".
    let mut rig = Rig::new();
    rig.set(&["hourly event timer", "hourly action say Still here."]);
    assert_eq!(
        rig.ok("hourly show"),
        "handler hourly: disabled\nevent: timer\nparameters: none\nfilter: none\npause: 0, key: none, running: 0\n\
         rate limit: 50 in 1m\npace: none\naction:\n  say Still here."
    );
    rig.ok("hourly rate pace 1h");
    assert!(rig.ok("hourly show").contains("\npace: 1h\n"));
}

#[test]
fn the_pace_when_the_event_changes() {
    let mut rig = Rig::new();
    // Scenario "From state to timer".
    rig.set(&["fall event state", "fall rate pace 5s", "fall action say moved"]);
    rig.ok("fall event timer");
    assert!(rig.ok("fall show").contains("\npace: none\n"));
    assert!(rig.err("fall enable").contains("rate pace"));
    // Scenario "From timer to state".
    rig.set(&["hourly event timer", "hourly rate pace 1h"]);
    rig.ok("hourly event state");
    assert!(rig.ok("hourly show").contains("\npace: 1s\n"));
    // Scenario "The same event".
    rig.set(&["daily event timer", "daily rate pace 1h"]);
    rig.ok("daily event timer");
    assert!(rig.ok("daily show").contains("\npace: 1h\n"));
    // Away to another event and back, a timer has none again.
    rig.ok("daily event im");
    rig.ok("daily event timer");
    assert!(rig.ok("daily show").contains("\npace: none\n"));
    // Between `state` and another event the pace is kept, as before.
    rig.set(&["watch event state", "watch rate pace 5s", "watch event im", "watch event state"]);
    assert!(rig.ok("watch show").contains("\npace: 5s\n"));
}

// --------------------------------------------------------- handed by its pace

#[test]
fn every_hour_and_not_at_once() {
    // Scenarios "Every hour" and "Not at once".
    let mut rig = online_in("Target");
    let noon = rig.now;
    rig.timing("hourly", "1h", &["action say Still here."]);
    assert_eq!(deadline(&rig), Some(noon + hours(1)));
    rig.carry_out();
    assert_eq!(rig.lines(), []);
    rig.to(noon + hours(1) - millis(1));
    assert_eq!(rig.lines(), []);
    for hour in 1..=3 {
        rig.to(noon + hours(hour));
        assert_eq!(rig.lines(), [line("hourly", "Still here.")], "{hour}");
        assert_eq!(deadline(&rig), Some(noon + hours(hour + 1)), "{hour}");
        rig.to(noon + hours(hour) + minutes(59));
        assert_eq!(rig.lines(), [], "{hour}");
    }
}

#[test]
fn two_timers() {
    // Scenario "Two timers".
    let mut rig = online_in("Target");
    let start = rig.now;
    rig.timing("quick", "10s", &["action say quick"]);
    rig.timing("slow", "1m", &["action say slow"]);
    assert_eq!(deadline(&rig), Some(start + seconds(10)));
    for second in 1..=60 {
        rig.to(start + seconds(second));
    }
    let said = rig.lines();
    let count = |name: &str| said.iter().filter(|(handler, _)| handler == name).count();
    assert_eq!((count("quick"), count("slow")), (6, 1), "{said:?}");
    assert_eq!(deadline(&rig), Some(start + seconds(70)));
}

#[test]
fn what_a_timer_event_carries() {
    // Scenario "What it carries" of "Timer event": `$ev.type` read off
    // the firing, and `$ev.time` there.
    let mut rig = online_in("Target");
    rig.timing("tick", "1m", &["action im jane.doe $ev.type"]);
    rig.timing("stamp", "1m", &["action \"sleep 1s\nsay stamped\""]);
    let start = rig.now;
    rig.to(start + minutes(1));
    assert_eq!(rig.sent(), [pair("tick", "timer")]);
    assert_eq!(firing_reads(&rig, "stamp", "type"), text("timer"));
    match firing_reads(&rig, "stamp", "time") {
        Value::Time(time) => assert!(time > 1_700_000_000, "{time}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(firing_reads(&rig, "stamp", "sender"), Value::Absent);
}

fn text(text: &str) -> Value {
    Value::Text(text.to_string())
}

#[test]
fn each_timer_its_own() {
    // Scenario "Each its own" of "Timer event".
    let mut rig = online_in("Target");
    let start = rig.now;
    rig.timing("quick", "1m", &["action say quick"]);
    rig.timing("slow", "1h", &["action say slow"]);
    rig.to(start + minutes(1));
    assert_eq!(rig.lines(), [line("quick", "quick")]);
    assert_eq!(rig.ticked(), ["quick"]);
}

#[test]
fn a_timer_event_from_outside_starts_nothing() {
    let mut rig = online_in("Target");
    let start = rig.now;
    rig.timing("tick", "1m", &["action say tick"]);
    rig.fire(&Event::Timer { time: 1_700_000_000 });
    rig.to(start + seconds(30));
    rig.fire(&Event::Timer { time: 1_700_000_030 });
    assert_eq!(rig.lines(), []);
    assert_eq!(rig.log(), [] as [String; 0]);
    assert_eq!(rig.timer("tick").handed, Some(start));
    assert_eq!(deadline(&rig), Some(start + minutes(1)));
}

#[test]
fn only_where_the_avatar_is() {
    // Scenario "Only where the avatar is": the state the test sets, and
    // none while a teleport is under way.
    let mut rig = online_in("Home");
    let start = rig.now;
    rig.timing("home", "1m", &["filter add $me.state.region == Home", "action say Here."]);
    rig.to(start + minutes(1));
    assert_eq!(rig.lines(), [line("home", "Here.")]);
    rig.sight.state = None;
    rig.to(start + minutes(2));
    rig.sight.state = Some(standing("Target"));
    rig.to(start + minutes(3));
    assert_eq!(rig.lines(), []);
    // It was handed both, and turned them away.
    assert_eq!(rig.timer("home").handed, Some(start + minutes(3)));
    rig.sight.state = None;
    rig.to(start + minutes(3) + seconds(30));
    rig.sight.state = Some(standing("Home"));
    rig.to(start + minutes(4));
    assert_eq!(rig.lines(), [line("home", "Here.")]);
}

#[test]
fn a_pause_on_a_timer() {
    // Scenario "A pause on a timer".
    let mut rig = online_in("Club");
    let start = rig.now;
    rig.timing(
        "daily",
        "1m",
        &["pause period 1d", "filter add $me.state.region == Club", "action say Hello, Club."],
    );
    for minute in 1..=60 {
        rig.to(start + minutes(minute));
    }
    assert_eq!(rig.lines(), [line("daily", "Hello, Club.")]);
    assert_eq!(rig.state("daily"), "enabled");
}

#[test]
fn a_timer_event_has_no_sender() {
    // Scenario "Nothing but the time".
    let mut rig = Rig::new();
    rig.set(&["tick event timer", "tick rate pace 1m", "tick action im $ev.sender hello"]);
    let reason = rig.err("tick enable");
    assert!(reason.contains("`sender`") && reason.contains("`timer`"), "{reason}");
}

#[test]
fn quicker_than_its_rate_limit() {
    // Scenario "Quicker than its rate limit".
    let mut rig = online_in("Target");
    let start = rig.now;
    rig.timing("tick", "1s", &["action say tick"]);
    for second in 1..=51 {
        rig.to(start + seconds(second));
    }
    assert_eq!(rig.lines().len(), 50);
    let log = rig.log();
    assert_eq!(log.len(), 51, "{log:?}");
    assert!(log[..50].iter().all(|line| line == "handler tick: acting on timer"), "{log:?}");
    assert_eq!(
        log[50],
        "handler tick: disabled by its rate limit of 50 in 1m; `handler tick enable` switches it on again"
    );
    assert_eq!(rig.state("tick"), "disabled by its rate limit of 50 in 1m");
    assert_eq!(deadline(&rig), None);
    rig.to(start + seconds(60));
    assert_eq!(rig.lines(), []);
    assert_eq!(rig.timer("tick").handed, None);
}

// ------------------------------------------------------ when a timer counts

#[test]
fn before_the_login() {
    // Scenario "Before the login": no `$me`, and `$me.online` false.
    let mut rig = Rig::new();
    let start = rig.now;
    rig.timing("tick", "1m", &["filter add $me.online == false", "action im jane.doe early"]);
    assert_eq!(deadline(&rig), Some(start + minutes(1)));
    rig.to(start + minutes(1) - millis(1));
    assert_eq!(rig.sent(), []);
    rig.to(start + minutes(1));
    assert_eq!(rig.sent(), [pair("tick", "early")]);
    assert_eq!(deadline(&rig), Some(start + minutes(2)));
}

#[test]
fn online_only() {
    // Scenario "Online only": the session is gone for ten paces.
    let mut rig = online_in("Target");
    let start = rig.now;
    rig.timing("hourly", "1m", &["filter add $me.online == true", "action say Still here."]);
    rig.to(start + minutes(1));
    assert_eq!(rig.lines(), [line("hourly", "Still here.")]);
    rig.sight.friends = None;
    rig.sight.state = None;
    for minute in 2..=11 {
        rig.to(start + minutes(minute));
        // Handed, and turned away.
        assert_eq!(rig.timer("hourly").handed, Some(start + minutes(minute)), "{minute}");
        assert_eq!(deadline(&rig), Some(start + minutes(minute + 1)), "{minute}");
    }
    assert_eq!(rig.lines(), []);
    rig.sight.friends = Some(Vec::new());
    rig.sight.state = Some(standing("Target"));
    rig.to(start + minutes(11) + seconds(30));
    assert_eq!(rig.lines(), []);
    rig.to(start + minutes(12));
    assert_eq!(rig.lines(), [line("hourly", "Still here.")]);
}

#[test]
fn disabled_and_enabled() {
    // Scenario "Disabled and enabled".
    let mut rig = online_in("Target");
    let noon = rig.now;
    rig.timing("hourly", "1h", &["action say Still here."]);
    rig.to(noon + minutes(50));
    rig.ok("hourly disable");
    assert_eq!(deadline(&rig), None);
    assert_eq!(rig.timer("hourly").handed, None);
    rig.to(noon + minutes(55));
    rig.ok("hourly enable");
    // The count starts in the command itself.
    assert_eq!(deadline(&rig), Some(noon + minutes(115)));
    rig.to(noon + hours(1));
    assert_eq!(rig.lines(), []);
    rig.to(noon + minutes(115) - millis(1));
    assert_eq!(rig.lines(), []);
    rig.to(noon + minutes(115));
    assert_eq!(rig.lines(), [line("hourly", "Still here.")]);
}

#[test]
fn the_handler_it_depends_on() {
    // Scenario "The handler it depends on".
    let mut rig = online_in("Target");
    let start = rig.now;
    rig.set(&["greet event im:avatar", "greet action im $ev.sender hello", "greet enable"]);
    rig.timing("greet:tick", "1h", &["action say tick"]);
    assert_eq!(deadline(&rig), Some(start + hours(1)));
    rig.to(start + minutes(30));
    rig.ok("greet disable");
    assert_eq!(deadline(&rig), None);
    assert_eq!(rig.state("greet:tick"), "enabled, and not acting while `greet` is disabled");
    rig.to(start + minutes(40));
    rig.ok("greet enable");
    assert_eq!(deadline(&rig), Some(start + minutes(100)));
    rig.to(start + hours(1));
    assert_eq!(rig.lines(), []);
    rig.to(start + minutes(100));
    assert_eq!(rig.lines(), [line("greet:tick", "tick")]);
    // The same where the timer is enabled before the handler it depends
    // on: its count starts with that one.
    let mut rig = online_in("Target");
    let start = rig.now;
    rig.set(&["greet event im:avatar", "greet action im $ev.sender hello"]);
    rig.timing("greet:tick", "1h", &["action say tick"]);
    assert_eq!(deadline(&rig), None);
    rig.to(start + minutes(5));
    rig.ok("greet enable");
    assert_eq!(deadline(&rig), Some(start + minutes(65)));
}

#[test]
fn after_its_rate_limit() {
    // Scenario "After its rate limit".
    let mut rig = online_in("Target");
    let start = rig.now;
    rig.timing("tick", "1s", &["rate limit 2", "action say tick"]);
    for second in 1..=3 {
        rig.to(start + seconds(second));
    }
    assert_eq!(rig.lines().len(), 2);
    assert_eq!(rig.state("tick"), "disabled by its rate limit of 2 in 1m");
    assert_eq!(deadline(&rig), None);
    rig.to(start + seconds(10));
    rig.ok("tick enable");
    assert_eq!(deadline(&rig), Some(start + seconds(11)));
    rig.to(start + seconds(11) - millis(1));
    assert_eq!(rig.lines(), []);
    rig.to(start + seconds(11));
    assert_eq!(rig.lines(), [line("tick", "tick")]);
}

#[test]
fn a_deleted_timer_leaves_no_deadline() {
    let mut rig = online_in("Target");
    rig.timing("tick", "1m", &["action say tick"]);
    rig.timing("tick:also", "1m", &["action say also"]);
    assert!(deadline(&rig).is_some());
    rig.ok("tick delete");
    assert_eq!(deadline(&rig), None);
    rig.to(rig.now + minutes(5));
    assert_eq!(rig.lines(), []);
}

#[test]
fn a_longer_pace() {
    // Scenario "A longer pace".
    let mut rig = online_in("Target");
    let noon = rig.now;
    rig.timing("tick", "1m", &["action say tick"]);
    rig.to(noon + minutes(1));
    assert_eq!(rig.lines(), [line("tick", "tick")]);
    rig.to(noon + seconds(90));
    rig.ok("tick rate pace 10m");
    assert_eq!(deadline(&rig), Some(noon + minutes(11)));
    rig.to(noon + minutes(11) - millis(1));
    assert_eq!(rig.lines(), []);
    rig.to(noon + minutes(11));
    assert_eq!(rig.lines(), [line("tick", "tick")]);
}

#[test]
fn a_shorter_pace() {
    // Scenario "A shorter pace".
    let mut rig = online_in("Target");
    let noon = rig.now;
    rig.timing("hourly", "1h", &["action say Still here."]);
    rig.to(noon + minutes(30));
    rig.ok("hourly rate pace 10m");
    // At once: the deadline has passed.
    assert_eq!(deadline(&rig), Some(noon + minutes(10)));
    rig.carry_out();
    assert_eq!(rig.lines(), [line("hourly", "Still here.")]);
    assert_eq!(deadline(&rig), Some(noon + minutes(40)));
    rig.to(noon + minutes(40));
    assert_eq!(rig.lines(), [line("hourly", "Still here.")]);
}

// -------------------------------------------------- one event at a time

#[test]
fn a_slow_action() {
    // Scenarios "A slow action" and "Behind a slow action".
    let mut rig = online_in("Target");
    let noon = rig.now;
    rig.timing("slow", "1m", &["action \"sleep 150s\nsay done\""]);
    rig.to(noon + minutes(1));
    assert_eq!(rig.ticked(), ["slow"]);
    for minute in [2, 3] {
        rig.to(noon + minutes(minute));
        let slow = rig.timer("slow");
        assert!(slow.waiting.is_empty() && slow.filtering.is_empty(), "{minute}");
        assert!(slow.firing.is_some(), "{minute}");
        // Busy, it needs no deadline of its pace: the sleep's is the one.
        assert_eq!(deadline(&rig), Some(noon + seconds(210)), "{minute}");
    }
    assert_eq!(rig.lines(), []);
    assert_eq!(rig.ticked(), [] as [String; 0]);
    rig.to(noon + seconds(210));
    assert_eq!(rig.lines(), [line("slow", "done")]);
    // One event, not two, and the next due a pace after it.
    assert_eq!(rig.ticked(), ["slow"]);
    assert_eq!(rig.timer("slow").handed, Some(noon + seconds(210)));
    assert_eq!(rig.timer("slow").tick_due(), Some(noon + seconds(270)));
}

#[test]
fn a_filter_that_waits() {
    // Scenario "A filter that waits": the seat's owner is looked up for
    // longer than the pace.
    let mut rig = online_in("Target");
    let on_seat = Some([0.0, 0.0, 0.6]);
    rig.sight.state = Some(avatar_state(
        "Target",
        Some([128.0, 128.0, 26.0]),
        on_seat,
        true,
        Sitting::Object(bench()),
        "Bench",
    ));
    let start = rig.now;
    rig.timing("mine", "1m", &["filter add $me.state.seat.owner == $me", "action im jane.doe mine"]);
    rig.to(start + minutes(1));
    assert_eq!(rig.lookups(), [Lookup::Owner(bench())]);
    for minute in [2, 3] {
        rig.to(start + minutes(minute));
        let mine = rig.timer("mine");
        assert_eq!(mine.filtering.len(), 1, "{minute}");
        assert_eq!(mine.handed, Some(start + minutes(1)), "{minute}");
        assert_eq!(deadline(&rig), None, "{minute}");
    }
    assert_eq!(rig.lookups(), []);
    rig.now = start + seconds(210);
    rig.looked_up(Lookup::Owner(bench()), Ok(Found::Owner(Owner::Avatar(russel()))));
    // Decided, it acts; free again, it is handed one event at once.
    assert_eq!(rig.names_sent(), ["mine", "mine"]);
    assert_eq!(rig.timer("mine").handed, Some(start + seconds(210)));
    assert_eq!(deadline(&rig), Some(start + seconds(270)));
}

impl Rig {
    fn names_sent(&mut self) -> Vec<String> {
        self.sent().into_iter().map(|(handler, _)| handler).collect()
    }
}

#[test]
fn a_spawned_command_does_not_keep_it_busy() {
    // Scenario "A spawned command".
    let mut rig = online_in("Target");
    let start = rig.now;
    rig.timing("club", "1m", &["action spawn tp 128 128 25 Club"]);
    rig.to(start + minutes(1));
    assert_eq!(rig.moving.len(), 1);
    assert!(rig.timer("club").free());
    assert_eq!(deadline(&rig), Some(start + minutes(2)));
    rig.to(start + minutes(2));
    assert_eq!(rig.moving.len(), 2);
}

#[test]
fn other_handlers_go_on() {
    // Scenario "Other handlers go on".
    let mut rig = online_in("Target");
    let start = rig.now;
    rig.timing("slow", "1m", &["action \"sleep 150s\nsay done\""]);
    rig.timing("quick", "10s", &["action say quick"]);
    for second in (10..=120).step_by(10) {
        rig.to(start + seconds(second));
        assert_eq!(rig.lines(), [line("quick", "quick")], "{second}");
    }
    assert!(rig.timer("slow").firing.is_some());
}

// ----------------------------------------------------- the moments of a timer

#[test]
fn a_late_pass() {
    // Scenario "A late pass".
    let mut rig = online_in("Target");
    let noon = rig.now;
    rig.timing("tick", "1m", &["action say tick"]);
    rig.to(noon + seconds(62));
    assert_eq!(rig.lines(), [line("tick", "tick")]);
    assert_eq!(deadline(&rig), Some(noon + minutes(2)));
    rig.to(noon + minutes(2));
    assert_eq!(rig.lines(), [line("tick", "tick")]);
}

#[test]
fn the_bot_did_not_run() {
    // Scenario "The bot did not run": four hours and ten minutes late.
    let mut rig = online_in("Target");
    let eleven = rig.now;
    rig.timing("hourly", "1h", &["action say Still here."]);
    rig.to(eleven + hours(1));
    assert_eq!(rig.lines(), [line("hourly", "Still here.")]);
    rig.to(eleven + hours(6) + minutes(10));
    assert_eq!(rig.lines(), [line("hourly", "Still here.")]);
    assert_eq!(deadline(&rig), Some(eleven + hours(7) + minutes(10)));
}

// ------------------------------------------------------------ the README

/// The lines of the README's `startup` block that begins with `first`,
/// indented or not.
fn readme_handlers(first: &str) -> Vec<String> {
    let readme: &'static str = include_str!("../../../../../README.md");
    let start = readme.find(&format!("startup = '''\n{first}\n")).map(|at| (at, ""));
    let start = start.or_else(|| readme.find(&format!("startup = '''\n  {first}\n")).map(|at| (at, "  ")));
    let (at, indent) = start.expect("the block");
    let block = &readme[at + "startup = '''\n".len()..];
    let block = &block[..block.find("'''").unwrap()];
    // The line before the closing quotes of an indented block is its
    // indentation alone.
    let lines = block.lines().map(|line| line.strip_prefix(indent).unwrap_or(line));
    lines.filter(|line| !line.trim().is_empty()).map(str::to_string).collect()
}

#[test]
fn the_readme_quotes_what_a_timer_answers() {
    let readme: &'static str = include_str!("../../../../../README.md");
    let fenced = |quoted: &str| {
        let indented = quoted.replace('\n', "\n  ");
        readme.contains(&format!("```\n{quoted}\n```")) || readme.contains(&format!("  ```\n  {indented}\n  ```"))
    };
    let mut rig = Rig::new();
    rig.set(&["hourly event timer", "hourly action say Still here."]);
    let refused = rig.err("hourly enable");
    let answer = rig.ok("hourly rate pace 1h");
    let zero = rig.err("hourly rate pace 0");
    rig.set(&["greet event im:avatar"]);
    let other = rig.err("greet rate pace 5s");
    for quoted in [refused, answer, zero, other] {
        assert!(fenced(&quoted), "{quoted}");
    }
    assert!(readme.contains("rslbot ctl handler hourly rate pace 1h"));
    // Its examples are taken, and do what it says.
    let mut rig = online_in("Club");
    let noon = rig.now;
    for first in ["handler hourly event timer", "handler daily event timer"] {
        for line in readme_handlers(first) {
            rig.ok(line.strip_prefix("handler ").unwrap());
        }
    }
    assert_eq!(rig.state("hourly"), "enabled");
    assert_eq!(rig.state("daily"), "enabled");
    for minute in 1..=60 {
        rig.to(noon + minutes(minute));
    }
    assert_eq!(rig.lines(), [line("daily", "Hello, Club."), line("hourly", "Still here.")]);
    // Offline, `hourly` is handed its event and does not act.
    rig.sight.friends = None;
    rig.to(noon + hours(2));
    assert_eq!(rig.lines(), []);
}
