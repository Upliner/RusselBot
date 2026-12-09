//! `$me.state` and `$me.online`: the state of the bot's own avatar and
//! whether it has a session, read as the event arrived; a `float` in a
//! test and as a parameter; the seat as an `Object`; and what a state, a
//! position and a `float` may stand in.

use super::*;
use russel_core::events::{avatar_state, AvatarState, Found, Lookup, Owner};
use russel_protocol::surroundings::Sitting;

fn bench() -> Uuid {
    Uuid::from_bytes([0xbe; 16])
}

/// The avatar standing at 128, 128, `z` in `region`.
fn standing(region: &str, z: f32) -> AvatarState {
    let at = Some([128.0, 128.0, z]);
    avatar_state(region, at, at, false, Sitting::Standing, "")
}

/// The avatar seated on `bench()`, named `name`, in `Blue Lagoon`; the
/// simulator has placed the seat or has not.
fn seated(name: &str, placed: bool) -> AvatarState {
    let (place, on_seat) = (Some([131.0, 64.5, 23.0]), Some([0.0, 0.5, 0.6]));
    avatar_state("Blue Lagoon", place, on_seat, placed, Sitting::Object(bench()), name)
}

fn on_the_ground() -> AvatarState {
    let at = Some([128.0, 128.0, 25.0]);
    avatar_state("Blue Lagoon", at, at, false, Sitting::Ground, "")
}

fn janes(text: &str) -> Event {
    im_of(jane(), "Jane Doe", text)
}

fn russel() -> events::Avatar {
    events::Avatar::new(Uuid::from_bytes([0x5e; 16]), "Russel Bot", None)
}

/// A rig whose bot is logged in, with a session, standing in `Blue
/// Lagoon` at 128, 128, 25.
fn logged_in() -> Rig {
    let mut rig = Rig::new();
    rig.sight.me = Some(russel());
    rig.sight.friends = Some(Vec::new());
    rig.sight.state = Some(standing("Blue Lagoon", 25.0));
    rig
}

impl Rig {
    /// Makes `name` for `event` with the filter tests `tests` and the
    /// action `action`, and enables it.
    fn state_handler(&mut self, name: &str, event: &str, tests: &[&str], action: &str) {
        self.ok(&format!("{name} event {event}"));
        for test in tests {
            self.ok(&format!("{name} filter add {test}"));
        }
        self.ok(&format!("{name} action {action}"));
        self.ok(&format!("{name} enable"));
    }

    /// Makes `name` for `event` with the filter tests `tests`, whose
    /// action sends Jane its name, and enables it.
    fn naming(&mut self, name: &str, event: &str, tests: &[&str]) {
        self.state_handler(name, event, tests, &format!("im jane.doe {name}"));
    }

    /// What `enable` answers for `name`, made for `event` with the filter
    /// tests `tests`, whose action sends Jane `seen`.
    fn enabling(&mut self, name: &str, event: &str, tests: &[&str]) -> Result<String, String> {
        self.ok(&format!("{name} event {event}"));
        for test in tests {
            self.ok(&format!("{name} filter add {test}"));
        }
        self.ok(&format!("{name} action im jane.doe seen"));
        self.run(&format!("{name} enable"))
    }

    /// Whether the handlers sent anything since the last look.
    fn spoke(&mut self) -> bool {
        self.count() > 0
    }

    /// The names of the handlers that sent Jane their name on `event`.
    fn acting_on(&mut self, event: &Event) -> Vec<String> {
        self.fire(event);
        self.sent().into_iter().map(|(_, text)| text).collect()
    }
}

/// What `enable` refuses, for a handler for `event` with these tests.
fn refused(event: &str, tests: &[&str]) -> String {
    match logged_in().enabling("h", event, tests) {
        Err(reason) => reason,
        Ok(answer) => panic!("{tests:?}: expected an error, got: {answer}"),
    }
}

/// Whether `enable` takes a handler for `event` with these tests.
fn enabled(event: &str, tests: &[&str]) {
    if let Err(reason) = logged_in().enabling("h", event, tests) {
        panic!("{tests:?}: {reason}");
    }
}

// ---------------------------------------------------- the type of a path

#[test]
fn state_and_online_are_read_of_me_only() {
    // Scenario "The state of a sender" of "State and online of another
    // avatar".
    assert_eq!(
        refused("im:avatar", &["$ev.sender.state.region == \"Blue Lagoon\""]),
        "test 1 of `h`: `$ev.sender.state.region`: an `Avatar` has no field `state`; of the avatars only `$me` \
         has `state` and `online`"
    );
    // Scenario "Whether a friend is online".
    assert_eq!(
        refused("friend:begun", &["$ev.avatar.online == true"]),
        "test 1 of `h`: `$ev.avatar.online`: an `Avatar` has no field `online`; of the avatars only `$me` has \
         `state` and `online`"
    );
    // Through an object's owner, too.
    let reason = refused("im:object", &["$ev.sender.person.online == true"]);
    assert!(reason.contains("`online`") && reason.contains("`$me`"), "{reason}");
}

#[test]
fn a_path_from_me_reads_state_and_online_beside_the_avatars_fields() {
    // Scenarios "A field an object does not have" and "A field of a later
    // change" of "The bot's own avatar": `distance` is built now.
    let reason = refused("im:avatar", &["$me.state.seat.description == x"]);
    assert!(reason.contains("`description`") && reason.contains("`Object`"), "{reason}");
    enabled("im:avatar", &["$me.state.seat.distance < 5"]);
    // Scenario "How an avatar sits" of "Enum types".
    enabled("im:avatar", &["$me.state.sitting == ground"]);
    let reason = refused("im:avatar", &["$me.state.sitting == standing"]);
    assert!(reason.contains("`standing`") && reason.contains("`Sitting`"), "{reason}");
    // `$me` and its fields are typed as before.
    enabled(
        "im:avatar",
        &[
            "$ev.sender != $me",
            "$me.uuid != $ev.sender.uuid",
            "$me.name != \"Jane Doe\"",
            "$me.display_name.must() != JD",
            "$me.online == true",
            "$me.state.region == Target",
            "$me.state.position.z > 100",
            "$me.state.raw.x < 10",
            "$me.state.seat.name == Bench",
            "$me.state.seat is not null",
        ],
    );
    // Neither `online` nor a text of the state has fields.
    for (test, field) in [("$me.online.x == true", "`x`"), ("$me.state.region.x == a", "`x`")] {
        let reason = refused("im:avatar", &[test]);
        assert!(reason.contains(field), "{test}: {reason}");
    }
}

// ------------------------------------------------- the state as it arrived

#[test]
fn where_the_avatar_is() {
    // Scenario "Where the avatar is" of "The state of the bot's own
    // avatar".
    let mut rig = logged_in();
    rig.naming("home", "im:avatar", &["$me.state.region == \"Blue Lagoon\""]);
    assert_eq!(rig.acting_on(&janes("hi")), ["home"]);
    rig.sight.state = Some(standing("Sandbox", 25.0));
    assert_eq!(rig.acting_on(&janes("hi")), [] as [String; 0]);
}

#[test]
fn how_it_sits() {
    // Scenario "How it sits".
    let mut rig = logged_in();
    rig.naming("none", "im:avatar", &["$me.state.sitting == none"]);
    rig.naming("object", "im:avatar", &["$me.state.sitting == object"]);
    rig.naming("ground", "im:avatar", &["$me.state.sitting == ground"]);
    assert_eq!(rig.acting_on(&janes("hi")), ["none"]);
    rig.sight.state = Some(seated("Bench", true));
    assert_eq!(rig.acting_on(&janes("hi")), ["object"]);
    rig.sight.state = Some(on_the_ground());
    assert_eq!(rig.acting_on(&janes("hi")), ["ground"]);
}

#[test]
fn no_state() {
    // Scenario "No state": the session was lost.
    let mut rig = logged_in();
    rig.naming("gone", "session:lost", &["$me.state is null"]);
    rig.naming("away", "session:lost", &["$me.state.region != \"Blue Lagoon\""]);
    rig.sight.state = None;
    rig.sight.friends = None;
    assert_eq!(rig.acting_on(&lost("kicked")), ["gone"]);
}

#[test]
fn whether_the_bots_own_avatar_is_online() {
    // Scenario "A session that was lost".
    let mut rig = logged_in();
    rig.naming("offline", "session", &["$me.online == false"]);
    rig.naming("online", "session", &["$me.online == true"]);
    assert_eq!(rig.acting_on(&login("Blue Lagoon")), ["online"]);
    rig.sight.state = None;
    rig.sight.friends = None;
    assert_eq!(rig.acting_on(&lost("kicked")), ["offline"]);
    // Scenario "Online and without a state": a teleport is under way.
    let mut rig = logged_in();
    rig.sight.state = None;
    rig.naming("between", "im:avatar", &["$me.online == true", "$me.state is null"]);
    assert_eq!(rig.acting_on(&janes("hi")), ["between"]);
    // Scenario "Before the first login": `$me` is absent and `online`
    // is not.
    let mut rig = Rig::new();
    rig.naming("before", "im:avatar", &["$me.online == false", "$me is null", "$me.state is null"]);
    assert_eq!(rig.acting_on(&janes("hi")), ["before"]);
    // `$friends.ready()` is read from the same session.
    let mut rig = Rig::new();
    rig.naming("ready", "im:avatar", &["$friends.ready() == true"]);
    assert!(!rig.acting_on(&janes("hi")).contains(&"ready".to_string()));
    rig.sight.friends = Some(Vec::new());
    assert_eq!(rig.acting_on(&janes("hi")), ["ready"]);
}

#[test]
fn as_the_event_arrived() {
    // Scenario "As the event arrived".
    let mut rig = logged_in();
    rig.ok("where event im:avatar");
    rig.ok("where action \"sleep 30s\nim $ev.sender $me.state.region\"");
    rig.ok("where enable");
    let start = rig.now;
    rig.fire(&janes("where are you?"));
    assert_eq!(rig.sent(), []);
    rig.now = start + Duration::from_secs(10);
    rig.sight.state = Some(standing("Sandbox", 25.0));
    rig.carry_out();
    assert_eq!(rig.sent(), []);
    rig.now = start + Duration::from_secs(30);
    rig.carry_out();
    assert_eq!(rig.sent(), [pair("where", "Blue Lagoon")]);
    assert_eq!(rig.handlers.deadline(), None);
}

// --------------------------------------------------------------- floats

#[test]
fn a_parameter_can_be_a_float() {
    // Scenario "A float" of "Parameters".
    let mut rig = Rig::new();
    rig.ok("high event im:avatar");
    assert_eq!(
        rig.ok("high param floor type float"),
        "handler high param floor: made, of the type float"
    );
    rig.ok("high param floor set 100.5");
    assert_eq!(rig.handlers.param("high", "floor"), Some(Some(&Value::Float(100.5))));
    let reason = rig.err("high param floor set high");
    assert!(reason.contains("`high`") && reason.contains("`float`"), "{reason}");
    assert_eq!(rig.handlers.param("high", "floor"), Some(Some(&Value::Float(100.5))));
    // Scenario "A float" of "Scalar types".
    for word in ["-0.5", "25"] {
        rig.ok(&format!("high param floor set {word}"));
        assert_eq!(
            rig.handlers.param("high", "floor").flatten().map(Value::show),
            Some(word.to_string())
        );
    }
    for word in ["1e3", ".5", "5.", "+1", "inf"] {
        let reason = rig.err(&format!("high param floor set {word}"));
        assert!(reason.contains("`float`"), "{word}: {reason}");
    }
    // The error of an unknown type lists the types.
    let reason = rig.err("high param ceiling type number");
    assert!(
        reason.starts_with("`number` is no type of a variable: the types are `string`, `int`, `float`, `bool`, "),
        "{reason}"
    );
}

#[test]
fn above_a_height() {
    // Scenario "Above a height" of "A float in a test", and "Floats" of
    // "Order of values".
    let mut rig = logged_in();
    rig.naming("high", "im:avatar", &["$me.state.position.z > 100"]);
    rig.sight.state = Some(standing("Blue Lagoon", 250.5));
    assert_eq!(rig.acting_on(&janes("hi")), ["high"]);
    rig.sight.state = Some(standing("Blue Lagoon", 25.0));
    assert_eq!(rig.acting_on(&janes("hi")), [] as [String; 0]);
    // Each of the four, and `!=`, against a float on the right.
    let mut rig = logged_in();
    for (name, op) in [("lt", "<"), ("le", "<="), ("gt", ">"), ("ge", ">="), ("eq", "=="), ("ne", "!=")] {
        rig.naming(name, "im:avatar", &[&format!("$me.state.position.z {op} 25")]);
    }
    assert_eq!(rig.acting_on(&janes("hi")), ["le", "ge", "eq"]);
    rig.sight.state = Some(standing("Blue Lagoon", 24.5));
    assert_eq!(rig.acting_on(&janes("hi")), ["lt", "le", "ne"]);
}

#[test]
fn a_whole_number_against_a_float() {
    // Scenario "A whole number against a float".
    let mut rig = logged_in();
    rig.set(&[
        "high event im:avatar",
        "high param floor type int",
        "high param floor set 100",
        "high filter add $me.state.position.z > $params.floor",
        "high action im jane.doe high",
    ]);
    assert_eq!(
        rig.err("high enable"),
        "test 1 of `high`: `$me.state.position.z` is a `float` and `$params.floor` an `int`; the two sides of a \
         test have one type"
    );
    let mut rig = logged_in();
    rig.set(&[
        "high event im:avatar",
        "high param floor type float",
        "high param floor set 100",
        "high filter add $me.state.position.z > $params.floor",
        "high action im jane.doe high",
        "high enable",
    ]);
    rig.sight.state = Some(standing("Blue Lagoon", 250.5));
    assert_eq!(rig.acting_on(&janes("hi")), ["high"]);
}

#[test]
fn a_float_is_compared_exactly() {
    // Scenario "Exactly".
    let mut rig = logged_in();
    rig.naming("level", "im:avatar", &["$me.state.position.z == 25"]);
    assert_eq!(rig.acting_on(&janes("hi")), ["level"]);
    rig.sight.state = Some(standing("Blue Lagoon", 25.004));
    assert_eq!(rig.acting_on(&janes("hi")), [] as [String; 0]);
}

#[test]
fn no_position() {
    // Scenario "No position": the seat is not placed yet.
    let mut rig = logged_in();
    rig.naming("low", "im:avatar", &["$me.state.position.z < 100"]);
    rig.naming("unplaced", "im:avatar", &["$me.state.position is null"]);
    rig.sight.state = Some(seated("Bench", false));
    assert_eq!(rig.acting_on(&janes("hi")), ["unplaced"]);
    rig.sight.state = Some(seated("Bench", true));
    assert_eq!(rig.acting_on(&janes("hi")), ["low"]);
}

#[test]
fn not_a_number() {
    // Scenario "Not a number".
    let mut rig = logged_in();
    rig.ok("high event im:avatar");
    rig.ok("high filter add $me.state.position.z > high");
    rig.ok("high action im jane.doe high");
    assert_eq!(
        rig.err("high enable"),
        "test 1 of `high`: `high` is not a `float`: a number in digits, with `-` in front of a negative one and a \
         `.` before its fraction, as `-0.5` or `25`"
    );
}

// ------------------------------- what a state, a position and a float stand in

#[test]
fn a_position_as_a_whole() {
    // Scenario "A position as a whole".
    let reason = refused("im:avatar", &["$me.state.position == $me.state.raw"]);
    assert_eq!(reason, "test 1 of `h`: `$me.state.position` is a `Vector`, which no test compares");
    let reason = refused("im:avatar", &["$me.state == $me.state"]);
    assert!(reason.contains("`AvatarState`"), "{reason}");
    for test in ["$me.state.position > 5", "$me.state.sitting < none"] {
        let reason = refused("im:avatar", &[test]);
        assert!(reason.contains("has no order"), "{test}: {reason}");
    }
    let reason = refused("im:avatar", &["$ev.text < b"]);
    assert!(
        reason.contains("an `int`, a `float`, an `amount`, a `channel`, a `duration` or a `time`"),
        "{reason}"
    );
}

#[test]
fn whether_there_is_a_position() {
    // Scenario "Whether there is a position".
    let mut rig = logged_in();
    rig.naming("placed", "im:avatar", &["$me.state.position is not null"]);
    rig.naming("known", "im:avatar", &["$me.state is not null"]);
    assert_eq!(rig.acting_on(&janes("hi")), ["placed", "known"]);
    rig.sight.state = None;
    assert_eq!(rig.acting_on(&janes("hi")), [] as [String; 0]);
}

#[test]
fn a_state_as_a_key() {
    // Scenario "A state as a key".
    let mut rig = logged_in();
    rig.set(&[
        "greet event im:avatar",
        "greet action im $ev.sender hello",
        "greet pause period 1h",
        "greet pause key $me.state",
    ]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`AvatarState`"), "{reason}");
    rig.ok("greet pause key $me.state.position");
    let reason = rig.err("greet enable");
    assert!(reason.contains("`Vector`"), "{reason}");
    rig.ok("greet pause key $me.state.region");
    rig.ok("greet enable");
    // A firing starts a pause keyed by the region: in another region
    // the handler acts again, and in the first it does not.
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    rig.sight.state = Some(standing("Sandbox", 25.0));
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    rig.sight.state = Some(standing("Blue Lagoon", 25.0));
    rig.fire(&janes("hi"));
    assert!(!rig.spoke());
    // A float stands in a key.
    let mut rig = logged_in();
    rig.set(&[
        "greet event im:avatar",
        "greet action im $ev.sender hello",
        "greet pause period 1h",
        "greet pause key $me.state.position.z",
        "greet enable",
    ]);
    rig.fire(&janes("hi"));
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    rig.sight.state = Some(standing("Blue Lagoon", 26.0));
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
}

#[test]
fn a_float_in_a_message() {
    // Scenario "A float in a message".
    let mut rig = logged_in();
    rig.set(&["say event im:avatar", "say action im $ev.sender $me.state.position.z"]);
    let reason = rig.err("say enable");
    assert!(reason.contains("`float`") && reason.contains("`string`"), "{reason}");
    // Nor does a position or a state fit an argument.
    for value in ["$me.state.position", "$me.state"] {
        rig.ok(&format!("say action im $ev.sender {value}"));
        let reason = rig.err("say enable");
        assert!(reason.contains("`string`"), "{value}: {reason}");
    }
}

#[test]
fn a_region_in_a_message() {
    // Scenario "A region in a message".
    let mut rig = logged_in();
    rig.state_handler("where", "im:avatar", &[], "im $ev.sender $me.state.region");
    rig.fire(&janes("where are you?"));
    assert_eq!(rig.sent(), [pair("where", "Blue Lagoon")]);
}

// ----------------------------------------------------------------- the seat

#[test]
fn the_seat_by_its_name() {
    // Scenario "The seat by its name".
    let mut rig = logged_in();
    rig.naming("bench", "im:avatar", &["$me.state.seat.name == Bench"]);
    rig.sight.state = Some(seated("Bench", true));
    assert_eq!(rig.acting_on(&janes("hi")), ["bench"]);
    rig.sight.state = Some(seated("Chair", true));
    assert_eq!(rig.acting_on(&janes("hi")), [] as [String; 0]);
    rig.sight.state = Some(standing("Blue Lagoon", 25.0));
    assert_eq!(rig.acting_on(&janes("hi")), [] as [String; 0]);
}

#[test]
fn the_seat_in_a_command() {
    // Scenario "The seat in a command".
    let mut rig = logged_in();
    rig.state_handler("press", "im:avatar", &[], "touch $me.state.seat");
    rig.sight.state = Some(seated("Bench", true));
    rig.fire(&janes("press"));
    let touched = Request::Touch(bench().to_string(), russel_protocol::udp::messages::Click::default());
    assert_eq!(std::mem::take(&mut rig.given), [("press".to_string(), touched)]);
    // While the avatar stands there is no seat: the firing is given up.
    rig.sight.state = Some(standing("Blue Lagoon", 25.0));
    rig.log();
    rig.fire(&janes("press"));
    assert_eq!(rig.given, []);
    assert_eq!(
        rig.log(),
        [
            "handler press: acting on im:avatar",
            "handler press: gave up on im:avatar: `$me.state.seat` is absent"
        ]
    );
}

#[test]
fn who_owns_the_seat() {
    // Scenario "Who owns the seat".
    let janes_seat = (
        Lookup::Owner(bench()),
        Ok(Found::Owner(Owner::Avatar(events::Avatar::new(jane(), "", None)))),
    );
    let johns_seat = (
        Lookup::Owner(bench()),
        Ok(Found::Owner(Owner::Avatar(events::Avatar::new(john(), "", None)))),
    );
    for (owner, holds) in [(janes_seat, true), (johns_seat, false)] {
        let mut rig = logged_in();
        rig.naming("mine", "im:avatar", &["$me.state.seat.owner == $ev.sender"]);
        rig.sight.state = Some(seated("Bench", true));
        // The filter waits for the lookup of the owner.
        rig.fire(&janes("hi"));
        assert_eq!(rig.count(), 0);
        assert_eq!(rig.lookups(), [Lookup::Owner(bench())]);
        rig.looked_up(owner.0, owner.1);
        assert_eq!(rig.spoke(), holds);
    }
    // With `quick()` it is decided as the event arrives, and nothing is
    // asked.
    let mut rig = logged_in();
    rig.naming("mine", "im:avatar", &["$me.state.seat.owner.quick() == $ev.sender"]);
    rig.sight.state = Some(seated("Bench", true));
    rig.fire(&janes("hi"));
    assert!(!rig.spoke());
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
    assert_eq!(rig.log(), [] as [String; 0]);
}
