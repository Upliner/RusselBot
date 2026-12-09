//! The third list the bot keeps, `$nearby.avatars`: how it is written,
//! its `ready()`, its elements as a test reads them, and a filter that
//! waits for it.

use super::*;
use russel_core::events::{Found, Lookup};
use russel_core::lookups::too_late;
use russel_core::msglog::NAME_WAIT;
use russel_protocol::names::Names;

fn listed() -> (Lookup, Outcome) {
    (Lookup::Nearby, Ok(Found::Listed))
}

fn not_listed() -> (Lookup, Outcome) {
    (Lookup::Nearby, Err(too_late(NAME_WAIT)))
}

fn johns(text: &str) -> Event {
    im_of(john(), "John Roe", text)
}

/// The bot's own avatar.
fn me() -> Uuid {
    Uuid::from_bytes([0xB0; 16])
}

/// A rig whose bot is in a region whose avatars the simulator has not
/// listed yet, with the enabled handler `here` for `event` that has these
/// tests and answers the sender.
fn here(event: &str, tests: &[&str]) -> Rig {
    let mut rig = Rig::new();
    rig.sight.nearby = None;
    rig.set(&[&format!("here event {event}"), "here action im $ev.sender seen"]);
    for test in tests {
        rig.ok(&format!("here filter add {test}"));
    }
    rig.ok("here enable");
    rig
}

impl Rig {
    /// The simulator lists the region's avatars, and the bot answers the
    /// lookup of `$nearby.avatars`.
    fn nearby_come(&mut self, avatars: &[Uuid]) {
        self.sight.nearby = Some(avatars.to_vec());
        let (lookup, outcome) = listed();
        self.looked_up(lookup, outcome);
    }
}

/// The lines of the operator log since the last look that tell of a
/// lookup that failed or of an event turned away.
fn failed(rig: &mut Rig) -> Vec<String> {
    let failed = |line: &String| line.contains(": lookup of ") || line.contains(": turned away ");
    rig.log().into_iter().filter(failed).collect()
}

// ------------------------------------------------------------ writing it

#[test]
fn nearby_is_written_whole() {
    // Scenarios of "Writing the lists of what is nearby".
    let mut rig = Rig::new();
    rig.ok("here event im:avatar");
    // "Nearby alone".
    let reason = rig.err("here filter add $ev.sender in $nearby");
    assert_eq!(
        reason,
        "`$nearby`: `$nearby` has the fields `avatars` and `objects` and no other: `$nearby.avatars` is the list \
         of the avatars in the region, and `$nearby.objects` that of the objects around the avatar"
    );
    // "Another field".
    let reason = rig.err("here filter add $ev.sender in $nearby.plants");
    assert_eq!(
        reason,
        "`$nearby.plants`: `$nearby` has the fields `avatars` and `objects` and no other: `$nearby.avatars` is the \
         list of the avatars in the region, and `$nearby.objects` that of the objects around the avatar"
    );
    // "No field of the list".
    let reason = rig.err("here filter add $ev.sender.name in $nearby.avatars.name");
    assert_eq!(
        reason,
        "`$nearby.avatars.name`: a list the bot keeps has no fields; it takes `quick()`, `get()` and `must()`"
    );
    // "On the left".
    let reason = rig.err("here filter add $nearby.avatars contains $ev.sender");
    assert_eq!(
        reason,
        "`$nearby.avatars` is a list the bot keeps and no value: it stands on the right of `in` and `not in` and on \
         the left of `is empty` and `is not empty` only, and `$nearby.avatars.ready()` is a `bool`"
    );
    // "Not asked for null".
    for line in [
        "here filter add $nearby.avatars is not null",
        "here pause key $nearby.avatars.get()",
    ] {
        let reason = rig.err(line);
        assert!(reason.contains("`$nearby.avatars`"), "{line}: {reason}");
    }
    // A name that only starts like it is no list the bot keeps.
    let reason = rig.err("here filter add $ev.sender in $nearbyish");
    assert!(reason.starts_with("`$nearbyish` is no list"), "{reason}");
    // `ready()` and another method on the right.
    let reason = rig.err("here filter add $ev.sender in $nearby.avatars.ready()");
    assert_eq!(
        reason,
        "`$nearby.avatars.ready()`: `ready()` gives a `bool`, and the right of `in` and `not in` is a list: \
         `$nearby.avatars` alone, or with `quick()`, `get()` and `must()`"
    );
    let reason = rig.err("here filter add $ev.sender in $nearby.avatars.fetch()");
    assert_eq!(
        reason,
        "`$nearby.avatars.fetch()`: `fetch` is no method of a list; the methods of a list the bot keeps are \
         `quick()`, `get()` and `must()`"
    );
    assert!(rig.ok("here show").contains("filter: none"));
}

#[test]
fn nearby_where_a_value_is_asked_for() {
    // Scenario "The avatars nearby where a value is asked for" of "Values
    // in a command".
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    let reason = rig.err("greet action im $nearby.avatars hello");
    assert!(reason.contains("`$nearby.avatars`"), "{reason}");
    let reason = rig.err("greet action im $nearby hello");
    assert!(reason.contains("`$nearby.avatars`"), "{reason}");
}

#[test]
fn the_lists_the_bot_keeps_are_named_in_the_errors() {
    // Scenarios "A value on the right" of "Membership tests" and "A list
    // the operator made" of "Whether a kept list is ready".
    let mut rig = Rig::new();
    rig.ok("tp event request:tp");
    let reason = rig.err("tp filter add $ev.sender in $ev.kinds");
    assert_eq!(
        reason,
        "`$ev.kinds` is no list: the right of `in` and `not in` is a parameter or a global that is a list or a \
         set, `$params.NAME`, `$parent.params.NAME` or `$globals.NAME`, `$friends`, `$groups`, `$nearby.avatars` or \
         `$nearby.objects`"
    );
    let reason = rig.err("tp filter add $ev.sender in $params.trusted.get()");
    assert_eq!(
        reason,
        "`$params.trusted.get()`: only `$friends`, `$groups`, `$nearby.avatars` and `$nearby.objects` take a \
         method; a parameter and a global are read as they are, and nothing follows them on the right of `in`"
    );
}

#[test]
fn nearby_is_shown_as_it_was_written() {
    // Scenario "Shown as written".
    let mut rig = Rig::new();
    rig.ok("here event im:avatar");
    let written = [
        "$ev.sender in $nearby.avatars.must()",
        "$ev.sender not in $nearby.avatars",
        "$ev.sender in $nearby.avatars.quick()",
        "$ev.sender in $nearby.avatars.get()",
        "$nearby.avatars.ready() == true",
    ];
    for test in written {
        rig.ok(&format!("here filter add {test}"));
    }
    rig.ok("here action im $ev.sender seen");
    rig.ok("here enable");
    let shown = rig.ok("here show");
    for (number, test) in written.iter().enumerate() {
        assert!(shown.contains(&format!("{}. {test}\n", number + 1)), "{test}: {shown}");
    }
}

// ------------------------------------------------------------- ready()

#[test]
fn nearby_ready_or_not() {
    // Scenario "Nearby, ready or not" of "Whether a kept list is ready".
    let mut rig = here("im:avatar", &["$nearby.avatars.ready() == true"]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [] as [Lookup; 0], "nothing is waited for");
    rig.sight.nearby = Some(vec![jane()]);
    rig.fire(&janes("again"));
    assert_eq!(rig.count(), 1);
    // A `bool`, and nothing else.
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet action im $ev.sender seen",
        "greet filter add $nearby.avatars.ready() == hello",
    ]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`bool`"), "{reason}");
}

#[test]
fn nearby_ready_is_what_was_so_as_the_event_arrived() {
    // Scenario "As the event arrived", with the avatars nearby: the list
    // comes while the filter waits for a display name.
    let mut rig = here("im:avatar", &["$ev.sender.display_name != JD", "$nearby.avatars.ready() == false"]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    rig.sight.nearby = Some(vec![jane()]);
    let names = Names {
        legacy: "Jane Doe".to_string(),
        display: "Janey".to_string(),
    };
    rig.looked_up(Lookup::Names(jane()), Ok(Found::Names(names)));
    assert_eq!(rig.count(), 1, "the second test holds, though the list has come since");
}

// ---------------------------------------------- reading a test alone

/// What the test `test` of a handler for `event` comes to for `fired`,
/// with these outcomes of its lookups and a `View` that knows the
/// avatars nearby or does not.
fn decide(event: &str, test: &str, fired: &Event, outcomes: &[(Lookup, Outcome)], nearby: Option<Vec<Uuid>>) -> Got<bool> {
    let mut rig = Rig::new();
    rig.set(&[
        &format!("h event {event}"),
        &format!("h filter add {test}"),
        "h action im jane.doe seen",
        "h enable",
    ]);
    rig.sight.nearby = nearby.clone();
    let me = events::Avatar::new(me(), "Russel Bot", None);
    let values = Values {
        record: fired.record(),
        me: me.value(),
        state: Value::Absent,
        online: true,
        groups_ready: true,
        nearby_ready: nearby.is_some(),
        objects_ready: true,
        again: Default::default(),
        faults: Default::default(),
        outcomes: Rc::new(RefCell::new(outcomes.iter().cloned().collect())),
    };
    rig.handlers.filter_holds(0, &values, &rig.sight)
}

const METHODS: [&str; 4] = ["", ".quick()", ".get()", ".must()"];

#[test]
fn the_avatars_in_the_region() {
    // Scenarios "Far away in the region", "Someone who left" and "Nobody
    // else in the region" of "The avatars nearby". The list holds whoever
    // the simulator listed, however far away.
    for method in METHODS {
        let is_in = format!("$ev.sender in $nearby.avatars{method}");
        let not_in = format!("$ev.sender not in $nearby.avatars{method}");
        let here = Some(vec![jane()]);
        assert_eq!(
            decide("im:avatar", &is_in, &janes("hi"), &[], here.clone()),
            Got::Is(true),
            "{is_in}"
        );
        assert_eq!(decide("im:avatar", &is_in, &johns("hi"), &[], here), Got::Is(false), "{is_in}");
        // Jane Doe has left.
        let left = Some(vec![john()]);
        assert_eq!(
            decide("im:avatar", &is_in, &janes("hi"), &[], left.clone()),
            Got::Is(false),
            "{is_in}"
        );
        assert_eq!(decide("im:avatar", &not_in, &janes("hi"), &[], left), Got::Is(true), "{not_in}");
        // Nobody else.
        for fired in [janes("hi"), johns("hi")] {
            assert_eq!(decide("im:avatar", &is_in, &fired, &[], Some(vec![])), Got::Is(false), "{is_in}");
            assert_eq!(decide("im:avatar", &not_in, &fired, &[], Some(vec![])), Got::Is(true), "{not_in}");
        }
    }
}

#[test]
fn the_bot_s_own_avatar_is_not_nearby() {
    // Scenario "The bot's own avatar" of "The avatars nearby".
    let test = "$me not in $nearby.avatars";
    assert_eq!(decide("im:avatar", test, &janes("hi"), &[], Some(vec![jane()])), Got::Is(true));
}

#[test]
fn an_object_is_no_avatar_nearby() {
    // Scenario "An object is no avatar nearby" of "Membership tests".
    let ball = objects(Some(Uuid::from_bytes([0xBA; 16])), jane(), false);
    let test = "$ev.sender not in $nearby.avatars";
    assert_eq!(decide("im", test, &ball, &[], Some(vec![jane()])), Got::Is(true));
    let test = "$ev.sender in $nearby.avatars";
    assert_eq!(decide("im", test, &ball, &[], Some(vec![jane()])), Got::Is(false));
}

#[test]
fn the_avatars_nearby_as_they_are() {
    // Scenario "The avatars nearby as they are" of "Methods of a list the
    // bot keeps".
    for op in ["in", "not in"] {
        let test = format!("$ev.sender {op} $nearby.avatars.quick()");
        assert_eq!(decide("im:avatar", &test, &johns("hi"), &[], None), Got::Is(false), "{test}");
    }
    // Without a method it is looked up, as written.
    let test = "$ev.sender not in $nearby.avatars.must()";
    assert_eq!(
        decide("im:avatar", test, &johns("hi"), &[], None),
        Got::Needs(Need {
            lookup: Lookup::Nearby,
            word: "$nearby.avatars.must()".to_string(),
            must: true,
        })
    );
}

#[test]
fn an_absent_left_side_waits_for_nothing() {
    let unowned = objects(None, Uuid::nil(), false);
    for method in METHODS {
        for op in ["in", "not in"] {
            let test = format!("$ev.sender.person.quick() {op} $nearby.avatars{method}");
            assert_eq!(decide("im:object", &test, &unowned, &[], None), Got::Is(false), "{test}");
        }
    }
}

#[test]
fn the_left_side_has_to_be_an_avatar() {
    let mut rig = Rig::new();
    rig.set(&[
        "here event im:avatar",
        "here action im $ev.sender seen",
        "here filter add $ev.text in $nearby.avatars",
    ]);
    let reason = rig.err("here enable");
    assert!(reason.contains("`string`") && reason.contains("`Avatar`"), "{reason}");
}

// ------------------------------------------------ filters that wait

#[test]
fn the_avatars_nearby_waited_for() {
    // Scenario "The avatars nearby waited for" of "Methods of a list the
    // bot keeps": John Roe is not in the region.
    for test in ["$ev.sender not in $nearby.avatars", "$ev.sender not in $nearby.avatars.get()"] {
        let mut rig = here("im:avatar", &[test]);
        rig.fire(&johns("hi"));
        assert_eq!(rig.count(), 0, "{test}");
        assert_eq!(rig.lookups(), [Lookup::Nearby], "{test}");
        rig.later(1);
        rig.nearby_come(&[jane()]);
        assert_eq!(rig.count(), 1, "{test}");
        assert_eq!(failed(&mut rig), [] as [String; 0], "{test}");
    }
}

#[test]
fn the_list_comes() {
    // Scenario "The list comes" of "The lookup of the avatars nearby".
    let mut rig = here("im:avatar", &["$ev.sender not in $nearby.avatars"]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.lookups(), [Lookup::Nearby]);
    rig.later(1);
    rig.nearby_come(&[jane()]);
    assert_eq!(rig.count(), 0, "decided, and does not hold");
    assert_eq!(failed(&mut rig), [] as [String; 0]);
}

#[test]
fn the_list_does_not_come() {
    // Scenario "The list does not come" of "The lookup of the avatars
    // nearby".
    let mut rig = here("im:avatar", &["$ev.sender not in $nearby.avatars"]);
    rig.fire(&janes("hi"));
    rig.later(5);
    let (lookup, outcome) = not_listed();
    rig.looked_up(lookup, outcome);
    assert_eq!(rig.count(), 0);
    assert_eq!(
        rig.log(),
        ["handler here: lookup of `$nearby.avatars` failed: the grid did not answer within 5s"]
    );
}

#[test]
fn a_list_rlv_hides() {
    // The line of "Hidden by RLV" of "The lookup of the avatars nearby":
    // the bot fails the lookup at once.
    let mut rig = here("im:avatar", &["$ev.sender in $nearby.avatars"]);
    let why = "RLV hides the avatars nearby (shownearby)".to_string();
    rig.sight.looked_up.push((Lookup::Nearby, Err(why)));
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(
        rig.log(),
        ["handler here: lookup of `$nearby.avatars` failed: RLV hides the avatars nearby (shownearby)"]
    );
}

#[test]
fn must_turns_the_event_away() {
    let mut rig = here("im:avatar", &["$ev.sender not in $nearby.avatars.must()"]);
    rig.fire(&johns("hi"));
    let (lookup, outcome) = not_listed();
    rig.looked_up(lookup, outcome);
    assert_eq!(rig.count(), 0);
    assert_eq!(
        rig.log(),
        ["handler here: turned away im:avatar: `$nearby.avatars.must()` is absent"]
    );
}

#[test]
fn ready_the_next_time() {
    // Scenario "Ready the next time" of "The lookup of the avatars
    // nearby".
    let mut rig = here("im:avatar", &["$ev.sender not in $nearby.avatars"]);
    rig.fire(&johns("hi"));
    let (lookup, outcome) = not_listed();
    rig.looked_up(lookup, outcome);
    rig.log();
    assert_eq!(rig.count(), 0);
    rig.sight.nearby = Some(vec![jane()]);
    rig.fire(&johns("again"));
    assert_eq!(rig.count(), 1, "decided at once");
    assert_eq!(rig.lookups(), [Lookup::Nearby], "the first event's lookup only");
}

// ------------------------------------------ empty tests on $nearby.avatars

/// A rig whose bot is logged in and in a region whose avatars the
/// simulator has listed as `nearby`, with `name` for `timer` with the
/// pace `1m`, this test and the action `say NAME`, enabled.
fn paced(name: &str, test: &str, nearby: &[Uuid]) -> Rig {
    let mut rig = Rig::new();
    rig.sight.me = Some(events::Avatar::new(me(), "Russel Bot", None));
    rig.sight.friends = Some(Vec::new());
    rig.sight.nearby = Some(nearby.to_vec());
    rig.set(&[
        &format!("{name} event timer"),
        &format!("{name} rate pace 1m"),
        &format!("{name} filter add {test}"),
        &format!("{name} action say {name}"),
        &format!("{name} enable"),
    ]);
    rig
}

impl Rig {
    /// The texts said since the last look, `minutes` after `start`.
    fn said_at(&mut self, start: Instant, minutes: u64) -> Vec<String> {
        self.now = start + Duration::from_secs(60 * minutes);
        self.carry_out();
        self.spoken().into_iter().map(|(_, _, _, text)| text).collect()
    }
}

#[test]
fn nobody_else_in_the_region() {
    // Scenario "Nobody else in the region" of "Empty tests on a list the
    // bot keeps".
    let mut rig = paced("alone", "$nearby.avatars is empty", &[]);
    let start = rig.now;
    assert_eq!(rig.said_at(start, 1), ["alone"]);
    assert_eq!(rig.said_at(start, 2), ["alone"]);
    // Jane Doe arrives, and the simulator lists her.
    rig.sight.nearby = Some(vec![jane()]);
    assert_eq!(rig.said_at(start, 3), [] as [String; 0]);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
}

#[test]
fn someone_is_here() {
    // Scenario "Someone is here".
    let mut rig = paced("company", "$nearby.avatars is not empty", &[jane()]);
    let start = rig.now;
    assert_eq!(rig.said_at(start, 1), ["company"]);
    // She has left, and the simulator has listed the region without her.
    rig.sight.nearby = Some(Vec::new());
    assert_eq!(rig.said_at(start, 2), [] as [String; 0]);
}

#[test]
fn not_listed_yet_in_an_empty_test() {
    // Scenario "Not listed yet" of "A kept list that is not known, in an
    // empty test", and "A list that is not known, under not".
    for test in ["$nearby.avatars.quick() is empty", "$nearby.avatars.quick() is not empty"] {
        let mut rig = here("im:avatar", &[test]);
        rig.fire(&janes("hi"));
        assert_eq!(rig.count(), 0, "{test}");
        assert_eq!(rig.lookups(), [] as [Lookup; 0], "{test}");
        assert_eq!(rig.log(), [] as [String; 0], "{test}");
    }
    let mut rig = Rig::new();
    rig.sight.nearby = None;
    rig.set(&[
        "here event im:avatar",
        "here action im $ev.sender seen",
        "here filter expression not ( $nearby.avatars.quick() is empty )",
        "here enable",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
}

#[test]
fn a_list_that_names_nobody_is_known() {
    // Scenario "A list that names nobody is known".
    let mut rig = here(
        "im:avatar",
        &["$nearby.avatars.ready() == true", "$nearby.avatars.quick() is empty"],
    );
    rig.sight.nearby = Some(Vec::new());
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
}

#[test]
fn an_empty_test_waits_for_the_list() {
    let mut rig = here("im:avatar", &["$nearby.avatars is not empty"]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [Lookup::Nearby]);
    rig.nearby_come(&[jane()]);
    assert_eq!(rig.count(), 1);
}

#[test]
fn hidden_in_an_empty_test() {
    // Scenario "Hidden by RLV" of "A kept list that is not known, in an
    // empty test": the bot fails the lookup at once, naming the
    // restriction.
    let mut rig = here("im:avatar", &["$nearby.avatars is empty"]);
    let why = "RLV hides the avatars nearby (`shownearby`)".to_string();
    rig.sight.looked_up.push((Lookup::Nearby, Err(why.clone())));
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(
        failed(&mut rig),
        [format!("handler here: lookup of `$nearby.avatars` failed: {why}")]
    );
    // With `quick()` nothing is written.
    let mut rig = here("im:avatar", &["$nearby.avatars.quick() is empty"]);
    rig.sight.looked_up.push((Lookup::Nearby, Err(why)));
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.log(), [] as [String; 0]);
}

#[test]
fn an_empty_test_on_the_list_that_did_not_come() {
    let mut rig = here("im:avatar", &["$nearby.avatars.get() is empty"]);
    rig.fire(&janes("hi"));
    let (lookup, outcome) = not_listed();
    rig.looked_up(lookup, outcome);
    assert_eq!(rig.count(), 0);
    assert_eq!(
        failed(&mut rig),
        ["handler here: lookup of `$nearby.avatars.get()` failed: the grid did not answer within 5s"]
    );
}
