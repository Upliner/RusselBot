//! Lazy fields: the methods a path may name, reading a value with what
//! the lookups of its event came to, and the filters and firings that
//! wait for a lookup.

use super::*;
use russel_core::events::{Found, FriendKind, Lookup, Owner, Read};
use russel_core::lookups::too_late;
use russel_core::msglog::NAME_WAIT;
use russel_protocol::names::Names;

fn ball() -> Uuid {
    Uuid::from_bytes([0xBA; 16])
}

fn jane_doe_names() -> Found {
    Found::Names(Names {
        legacy: "Jane Doe".to_string(),
        display: "JD".to_string(),
    })
}

fn janes_names() -> (Lookup, Outcome) {
    (Lookup::Names(jane()), Ok(jane_doe_names()))
}

fn janes_failed() -> (Lookup, Outcome) {
    (Lookup::Names(jane()), Err(too_late(NAME_WAIT)))
}

fn owned_by_jane() -> Found {
    Found::Owner(Owner::Avatar(events::Avatar::new(jane(), "", None)))
}

/// Jane Doe's message, with her display name known to the bot.
fn janes_known(text: &str) -> Event {
    let source = russel_protocol::session::Source::Avatar {
        id: jane(),
        name: "Jane Doe".to_string(),
    };
    let known = |id: Uuid| {
        (id == jane()).then(|| Names {
            legacy: "Jane Doe".to_string(),
            display: "JD".to_string(),
        })
    };
    events::im(&message(source, text), &known, 0)
}

/// The message of the object `ball()`, which does not say who owns it.
fn balls() -> Event {
    objects(Some(ball()), Uuid::nil(), false)
}

/// Reads `word` in `event`, the lookups having come to `outcomes`.
fn read(word: &str, event: &Event, outcomes: &[(Lookup, Outcome)]) -> Read {
    let values = Values {
        record: event.record(),
        me: Value::Absent,
        state: Value::Absent,
        online: true,
        groups_ready: true,
        nearby_ready: true,
        objects_ready: true,
        again: Default::default(),
        faults: Default::default(),
        outcomes: Rc::new(RefCell::new(outcomes.iter().cloned().collect())),
    };
    Word::read(word)
        .expect("a value")
        .value_in(&values, &russel_core::handler::testing::Sight::default(), Scope::bare())
}

fn needs(lookup: Lookup) -> Read {
    Read::Needs { lookup, must: false }
}

fn text(text: &str) -> Read {
    Read::Value(Value::Text(text.to_string()))
}

impl Rig {
    /// The lookups asked for since the last look.
    pub(super) fn lookups(&mut self) -> Vec<Lookup> {
        std::mem::take(&mut self.asked)
    }

    /// The test answers a lookup: the handlers go on.
    pub(super) fn looked_up(&mut self, lookup: Lookup, outcome: Outcome) {
        self.sight.looked_up.push((lookup, outcome));
        self.carry_out();
    }
}

/// A rig with the enabled handler `greet` for `event` that has these
/// tests and this action.
fn handling(event: &str, tests: &[&str], action: &str) -> Rig {
    let mut rig = Rig::new();
    rig.set(&[&format!("greet event {event}"), &format!("greet action {action}")]);
    for test in tests {
        rig.ok(&format!("greet filter add {test}"));
    }
    rig.ok("greet enable");
    rig
}

// ------------------------------------------- where a method may stand

#[test]
fn a_method_stands_after_a_lazy_field_only() {
    // Scenario "Not a lazy field".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im",
        "greet action im jane.doe seen",
        "greet filter add $ev.text.get() == hello",
    ]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`text` is no lazy field"), "{reason}");
    // Scenario "No such method": refused when the test is added.
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet action im jane.doe seen"]);
    let reason = rig.err("greet filter add $ev.sender.display_name.fetch() == JD");
    assert!(reason.contains("`fetch()`"), "{reason}");
    for method in ["`quick()`", "`get()`", "`must()`", "`ready()`"] {
        assert!(reason.contains(method), "{reason}");
    }
    // In an action too.
    let reason = rig.err("greet action im $ev.sender $ev.sender.name.fetch()");
    assert!(reason.contains("`fetch()`"), "{reason}");
    // Scenario "After ready".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:object",
        "greet action im jane.doe seen",
        "greet filter add $ev.sender.owner.ready().name == x",
    ]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`ready()` gives a `bool`"), "{reason}");
    // Scenario "Typed as the value".
    let mut rig = Rig::new();
    rig.set(&["greet event im:object", "greet action im $ev.sender.owner.must() hello"]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("Avatar | Group") && reason.contains("`Avatar`"), "{reason}");
}

#[test]
fn a_method_at_the_end_of_a_path_is_enabled_and_shown_as_written() {
    // Scenario "A method at the end of a path" of "Values in a command".
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    rig.ok("greet action im $ev.sender $ev.sender.display_name.must()");
    rig.ok("greet enable");
    // A method in the middle of a path, in a filter and a pause key.
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:object",
        "greet action im $ev.sender.person.get() $ev.sender.owner.quick().name",
        "greet filter add $ev.sender.owner.quick().name.ready() == true",
        "greet pause key $ev.sender.person.quick()",
        "greet enable",
    ]);
    let shown = rig.ok("greet show");
    assert!(shown.contains("  1. $ev.sender.owner.quick().name.ready() == true"), "{shown}");
    assert!(shown.contains("key: $ev.sender.person.quick()"), "{shown}");
    assert!(
        shown.contains("  im $ev.sender.person.get() $ev.sender.owner.quick().name"),
        "{shown}"
    );
}

// ---------------------------------------------------- reading a value

#[test]
fn quick_reads_what_is_ready_and_get_waits_for_the_lookup() {
    // Scenarios "As it is" and "Waited for" of "Methods of a lazy value".
    assert_eq!(
        read("$ev.sender.display_name.quick()", &janes("hi"), &[]),
        Read::Value(Value::Absent)
    );
    assert_eq!(
        read("$ev.sender.display_name.get()", &janes("hi"), &[]),
        needs(Lookup::Names(jane()))
    );
    assert_eq!(read("$ev.sender.display_name.get()", &janes("hi"), &[janes_names()]), text("JD"));
    // Without a method a lazy field is read with `get()`.
    assert_eq!(read("$ev.sender.display_name", &janes("hi"), &[]), needs(Lookup::Names(jane())));
    assert_eq!(read("$ev.sender.display_name", &janes("hi"), &[janes_names()]), text("JD"));
    // A failed lookup gives an absent value.
    assert_eq!(
        read("$ev.sender.display_name", &janes("hi"), &[janes_failed()]),
        Read::Value(Value::Absent)
    );
    // `must()` waits as `get()` does, and cannot give its value where the
    // lookup failed.
    assert_eq!(
        read("$ev.sender.display_name.must()", &janes("hi"), &[]),
        Read::Needs {
            lookup: Lookup::Names(jane()),
            must: true
        }
    );
    assert_eq!(read("$ev.sender.display_name.must()", &janes("hi"), &[janes_names()]), text("JD"));
    assert_eq!(read("$ev.sender.display_name.must()", &janes("hi"), &[janes_failed()]), Read::Must);
    // What is ready needs no lookup, with any method.
    for word in [
        "$ev.sender.name",
        "$ev.sender.name.get()",
        "$ev.sender.name.must()",
        "$ev.sender.name.quick()",
    ] {
        assert_eq!(read(word, &janes("hi"), &[]), text("Jane Doe"), "{word}");
    }
    assert_eq!(read("$ev.sender.display_name.quick()", &janes_known("hi"), &[]), text("JD"));
}

#[test]
fn ready_is_true_where_quick_gives_a_value() {
    // Scenarios "Ready or not" and "Ready is false after a failure".
    let ready = |event: &Event, outcomes: &[(Lookup, Outcome)]| read("$ev.sender.display_name.ready()", event, outcomes);
    assert_eq!(ready(&janes_known("hi"), &[]), Read::Value(Value::Bool(true)));
    assert_eq!(ready(&janes("hi"), &[]), Read::Value(Value::Bool(false)));
    assert_eq!(ready(&janes("hi"), &[janes_failed()]), Read::Value(Value::Bool(false)));
    // The name the message carries.
    assert_eq!(read("$ev.sender.name.ready()", &janes("hi"), &[]), Read::Value(Value::Bool(true)));
}

#[test]
fn a_path_goes_on_through_a_lazy_field() {
    // Scenario "Through a lazy field": the owner, and then its name.
    let word = "$ev.sender.owner.name";
    assert_eq!(read(word, &balls(), &[]), needs(Lookup::Owner(ball())));
    let owned = (Lookup::Owner(ball()), Ok(owned_by_jane()));
    assert_eq!(read(word, &balls(), std::slice::from_ref(&owned)), needs(Lookup::Names(jane())));
    assert_eq!(read(word, &balls(), &[owned.clone(), janes_names()]), text("Jane Doe"));
    // Scenario "A method in the middle of a path": the owner as it is,
    // and the name of an owner that is there looked up.
    let word = "$ev.sender.owner.quick().name";
    assert_eq!(read(word, &balls(), &[]), Read::Value(Value::Absent));
    let janes_collar = objects(Some(ball()), jane(), false);
    assert_eq!(read(word, &janes_collar, &[]), needs(Lookup::Names(jane())));
    assert_eq!(read(word, &janes_collar, &[janes_names()]), text("Jane Doe"));
    // The person of an object is its owner, looked up the same way.
    assert_eq!(read("$ev.sender.person.uuid", &balls(), &[]), needs(Lookup::Owner(ball())));
    assert_eq!(read("$ev.sender.person.uuid", &balls(), &[owned]), Read::Value(Value::Uuid(jane())));
}

#[test]
fn a_type_and_null_are_tested_after_the_lookup() {
    // Scenario "A type after a lookup".
    let mut rig = handling("im:object", &["$ev.sender.owner is Group"], "im jane.doe seen");
    rig.fire(&balls());
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [Lookup::Owner(ball())]);
    let builders = events::Group {
        uuid: Uuid::from_bytes([0xB1; 16]),
        name: None,
    };
    rig.looked_up(Lookup::Owner(ball()), Ok(Found::Owner(Owner::Group(builders))));
    assert_eq!(rig.count(), 1);
    // Scenario "Null after a lookup": it holds when the lookup fails, and
    // not when the grid gives a name.
    let mut rig = handling("im:avatar", &["$ev.sender.display_name is null"], "im jane.doe seen");
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    rig.looked_up(Lookup::Names(jane()), Err(too_late(NAME_WAIT)));
    assert_eq!(rig.count(), 1);
    let mut rig = handling("im:avatar", &["$ev.sender.display_name is null"], "im jane.doe seen");
    rig.sight.looked_up.push(janes_names());
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.log(), [] as [String; 0]);
}

#[test]
fn a_person_ready_with_null_is_read_without_a_lookup() {
    // Scenario "Ready with null".
    let deeded = objects(Some(ball()), Uuid::from_bytes([0xB1; 16]), true);
    let mut rig = handling(
        "im:object",
        &["$ev.sender.person.ready() == true", "$ev.sender.person is null"],
        "im jane.doe seen",
    );
    rig.fire(&deeded);
    assert_eq!(rig.count(), 1);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
    assert_eq!(rig.log(), ["handler greet: acting on im:object"]);
    // An object that does not say who owns it is not ready.
    rig.fire(&balls());
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
}

#[test]
fn must_gives_the_null_a_person_is_ready_with() {
    // Scenario "Must with null".
    use super::requests::{ball_of, janes_own, script, ANIM};
    let mut rig = Rig::new();
    rig.set(&[
        "deeded event request:script",
        "deeded filter add $ev.sender.person.must() is null",
        "deeded action accept $ev",
        "deeded enable",
    ]);
    rig.asked(ball_of(perms::Owner::Group(Uuid::from_bytes([0xB1; 16]))), script(ANIM));
    assert_eq!(rig.answered().len(), 1);
    assert_eq!(rig.log()[0], "handler deeded: acting on request:script");
    // Jane Doe's object: a person, and the test does not hold.
    rig.asked(ball_of(janes_own()), script(ANIM));
    assert!(!rig.acted());
    assert_eq!(rig.log(), [] as [String; 0]);
    // A request that did not get the owner: turned away, with nothing
    // asked of the grid.
    rig.asked(ball_of(perms::Owner::Unconfirmed("Jane Doe".to_string())), script(ANIM));
    assert!(!rig.acted());
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
    assert_eq!(
        rig.log(),
        ["handler deeded: turned away request:script: `$ev.sender.person.must()` is absent"]
    );
}

// ---------------------------------------------- an avatar by its name

#[test]
fn a_payer_by_name_is_looked_up_and_in_the_list() {
    // Scenario "A payer by name".
    let mut rig = Rig::new();
    rig.set(&[
        "thank event money:received",
        "thank param trusted type set<Avatar>",
        "thank param trusted add \"Jane Doe\"",
        "thank filter add $ev.party in $params.trusted",
        "thank action im jane.doe thanks",
        "thank enable",
    ]);
    rig.fire(&money_of(&paid_by_jane(50)));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    rig.looked_up(Lookup::Names(jane()), Ok(jane_doe_names()));
    assert_eq!(rig.count(), 1);
    // Scenario "A list of UUIDs": decided at once, with nothing asked.
    rig.ok("thank param trusted clear");
    rig.ok(&format!("thank param trusted add {}", jane()));
    rig.sight.looked_up.clear();
    rig.fire(&money_of(&paid_by_jane(50)));
    assert_eq!(rig.count(), 1);
    rig.ok("thank param trusted clear");
    rig.ok(&format!("thank param trusted add {}", john()));
    rig.fire(&money_of(&paid_by_jane(50)));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
}

#[test]
fn an_avatar_equal_to_a_written_name_is_looked_up() {
    // Scenario "Equal to a written name".
    let mut rig = handling("friend:online", &["$ev.avatar == jane.doe"], "im jane.doe seen");
    rig.fire(&friend_event(FriendKind::Online, jane()));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    rig.looked_up(Lookup::Names(jane()), Ok(jane_doe_names()));
    assert_eq!(rig.count(), 1);
    // And `!=` the other way round, with the name the lookup kept.
    let mut rig = handling("friend:online", &["$ev.avatar != jane.doe"], "im jane.doe seen");
    rig.sight.looked_up.push(janes_names());
    rig.fire(&friend_event(FriendKind::Online, jane()));
    assert_eq!(rig.count(), 0);
    // A name that is not known decides nothing.
    let mut rig = handling("friend:online", &["$ev.avatar != jane.doe"], "im jane.doe seen");
    rig.sight.looked_up.push(janes_failed());
    rig.fire(&friend_event(FriendKind::Online, jane()));
    assert_eq!(rig.count(), 0);
    assert_eq!(
        rig.log(),
        ["handler greet: lookup of `$ev.avatar.name` failed: the grid did not answer within 5s"]
    );
}

// ------------------------------------------------- firings that wait

#[test]
fn an_action_waits_for_the_value_it_reads() {
    // Scenarios "In an action" and "A name that is looked up".
    let mut rig = handling("im:avatar", &[], "im $ev.sender $ev.sender.display_name");
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.log(), ["handler greet: acting on im:avatar"]);
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    // Still asking: it goes on waiting.
    rig.later(1);
    rig.carry_out();
    assert_eq!(rig.count(), 0);
    rig.looked_up(Lookup::Names(jane()), Ok(jane_doe_names()));
    assert_eq!(rig.sent(), [pair("greet", "JD")]);
    // Scenario "Waited for", with `get()`.
    let mut rig = handling("im:avatar", &[], "im \"Rig Owner\" $ev.sender.display_name.get()");
    rig.fire(&janes("hi"));
    rig.looked_up(Lookup::Names(jane()), Ok(jane_doe_names()));
    assert_eq!(rig.sent(), [pair("greet", "JD")]);
}

#[test]
fn an_absent_value_in_a_firing_after_a_lookup_or_none() {
    // Scenario "Name not known".
    let mut rig = handling("im:avatar", &[], "im $ev.sender $ev.sender.display_name");
    rig.fire(&janes("hi"));
    rig.looked_up(Lookup::Names(jane()), Err(too_late(NAME_WAIT)));
    assert_eq!(rig.count(), 0);
    assert_eq!(
        rig.log(),
        [
            "handler greet: acting on im:avatar",
            "handler greet: lookup of `$ev.sender.display_name` failed: the grid did not answer within 5s",
            "handler greet: gave up on im:avatar: `$ev.sender.display_name` is absent"
        ]
    );
    assert_eq!(rig.state("greet"), "enabled");
    // Scenario "A name read as it is": nothing is waited for.
    let mut rig = handling("im:avatar", &[], "im $ev.sender $ev.sender.display_name.quick()");
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
    assert_eq!(
        rig.log(),
        [
            "handler greet: acting on im:avatar",
            "handler greet: gave up on im:avatar: `$ev.sender.display_name.quick()` is absent"
        ]
    );
}

#[test]
fn a_pause_key_waits_for_its_lookup() {
    // Scenario "A pause key".
    let mut rig = handling("im:object", &[], "im jane.doe seen");
    rig.set(&[
        "greet disable",
        "greet pause period 1h",
        "greet pause key $ev.sender.person",
        "greet enable",
    ]);
    rig.fire(&balls());
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.log(), [] as [String; 0], "nothing acts before the key is read");
    assert_eq!(rig.lookups(), [Lookup::Owner(ball())]);
    rig.looked_up(Lookup::Owner(ball()), Ok(owned_by_jane()));
    assert_eq!(rig.count(), 1);
    // Keyed by the owner the simulator named: another of her objects is
    // in the pause.
    rig.fire(&objects(Some(Uuid::from_bytes([7; 16])), jane(), false));
    assert_eq!(rig.count(), 0);
    // A lookup that fails gives the firing up.
    let mut rig = handling("im:object", &[], "im jane.doe seen");
    rig.set(&["greet disable", "greet pause key $ev.sender.person", "greet enable"]);
    rig.fire(&balls());
    rig.looked_up(Lookup::Owner(ball()), Err("the simulator did not say".to_string()));
    assert_eq!(rig.count(), 0);
    assert_eq!(
        rig.log(),
        [
            "handler greet: lookup of `$ev.sender.person` failed: the simulator did not say",
            "handler greet: gave up on im:object: `$ev.sender.person` is absent"
        ]
    );
}

#[test]
fn two_handlers_share_one_lookup() {
    // Scenario "Two handlers, one lookup".
    let mut rig = Rig::new();
    for name in ["first", "second"] {
        rig.set(&[
            &format!("{name} event im:avatar"),
            &format!("{name} action im $ev.sender $ev.sender.display_name"),
            &format!("{name} enable"),
        ]);
    }
    rig.fire(&janes("hi"));
    assert_eq!(rig.lookups(), [Lookup::Names(jane())], "asked once");
    rig.looked_up(Lookup::Names(jane()), Ok(jane_doe_names()));
    assert_eq!(rig.sent(), [pair("first", "JD"), pair("second", "JD")]);
}

#[test]
fn a_value_looked_up_once_is_read_again_without_a_wait() {
    // Scenario "Read twice in one action".
    let mut rig = handling(
        "im:avatar",
        &[],
        "\"\nim $ev.sender $ev.sender.display_name\nim jane.doe $ev.sender.display_name\n\"",
    );
    rig.fire(&janes("hi"));
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    rig.looked_up(Lookup::Names(jane()), Ok(jane_doe_names()));
    assert_eq!(rig.sent(), [pair("greet", "JD"), pair("greet", "JD")]);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
    // Scenario "Failed once": the filter waited for the name, and the
    // action reads it as absent at once; `ready()` is false.
    let mut rig = handling(
        "im:avatar",
        &["$ev.sender.display_name is null", "$ev.sender.display_name.ready() == false"],
        "\"\nim jane.doe false\nim jane.doe $ev.sender.display_name\n\"",
    );
    rig.fire(&janes("hi"));
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    rig.looked_up(Lookup::Names(jane()), Err(too_late(NAME_WAIT)));
    rig.sight.looked_up.clear();
    rig.carry_out();
    assert_eq!(rig.sent(), [pair("greet", "false")]);
    assert_eq!(rig.lookups(), [] as [Lookup; 0], "not asked again");
    assert_eq!(
        rig.log(),
        [
            "handler greet: lookup of `$ev.sender.display_name` failed: the grid did not answer within 5s",
            "handler greet: acting on im:avatar",
            "handler greet: gave up on im:avatar: `$ev.sender.display_name` is absent"
        ]
    );
}

// --------------------------------------------------- filters that wait

#[test]
fn a_filter_with_no_lazy_field_is_read_when_the_event_arrives() {
    let mut rig = handling(
        "im:avatar",
        &["$ev.text == hi", "$ev.sender.name == \"Jane Doe\""],
        "im jane.doe seen",
    );
    rig.handlers.fire(&janes("hi"), &rig.sight, rig.now);
    let handler = &rig.handlers.list[0];
    assert_eq!(handler.waiting.len(), 1);
    assert!(handler.filtering.is_empty() && handler.sifter.is_none());
}

#[test]
fn a_filter_reads_no_further_than_it_needs() {
    // Scenario "No lookup that is not needed".
    let mut rig = Rig::new();
    rig.set(&["greet event im:object", "greet param boxes type set<Object>"]);
    rig.ok(&format!("greet param boxes add {}", ball()));
    rig.set(&[
        "greet param trusted type set<Avatar>",
        "greet param trusted add \"Jane Doe\"",
        "greet filter expression $ev.sender in $params.boxes or $ev.sender.person in $params.trusted",
        "greet action im jane.doe seen",
        "greet enable",
    ]);
    rig.fire(&balls());
    assert_eq!(rig.count(), 1);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
    // Another object needs its owner, and then the owner's name.
    rig.fire(&objects(Some(Uuid::from_bytes([7; 16])), Uuid::nil(), false));
    assert_eq!(rig.lookups(), [Lookup::Owner(Uuid::from_bytes([7; 16]))]);
    rig.looked_up(Lookup::Owner(Uuid::from_bytes([7; 16])), Ok(owned_by_jane()));
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    rig.looked_up(Lookup::Names(jane()), Ok(jane_doe_names()));
    assert_eq!(rig.count(), 1);
    // Scenario "An entry that already fails".
    let mut rig = handling(
        "im:avatar",
        &["$ev.text == \"!name\"", "$ev.sender.display_name != JD"],
        "im jane.doe seen",
    );
    rig.fire(&janes("hello"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
    assert!(rig.handlers.list[0].filtering.is_empty());
}

#[test]
fn a_handlers_events_are_filtered_in_the_order_they_arrived() {
    // Scenarios "In the order they arrived" and "Another handler does not
    // wait".
    let stranger = Uuid::from_bytes([9; 16]);
    let mut rig = handling("im:avatar", &["$ev.sender.display_name != nobody"], "im jane.doe $ev.text");
    rig.set(&["plain event im:avatar", "plain action im jane.doe $ev.text", "plain enable"]);
    rig.fire(&im_of(stranger, "Some Stranger", "first"));
    assert_eq!(rig.sent(), [pair("plain", "first")]);
    assert_eq!(rig.lookups(), [Lookup::Names(stranger)]);
    rig.later(1);
    rig.fire(&janes_known("second"));
    assert_eq!(rig.sent(), [pair("plain", "second")], "held back behind the first");
    let names = Found::Names(Names {
        legacy: "Some Stranger".to_string(),
        display: "Strange".to_string(),
    });
    rig.looked_up(Lookup::Names(stranger), Ok(names));
    assert_eq!(rig.sent(), [pair("greet", "first"), pair("greet", "second")]);
}

#[test]
fn an_event_turned_away_after_a_wait_is_turned_away_as_any_other() {
    // Scenario "Turned away after a wait".
    let mut rig = handling("im:avatar", &["$ev.sender.display_name != JD"], "im jane.doe seen");
    rig.set(&["greet disable", "greet rate limit 1", "greet enable"]);
    rig.fire(&janes("hi"));
    rig.looked_up(Lookup::Names(jane()), Ok(jane_doe_names()));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.log(), [] as [String; 0]);
    // It counted towards no rate limit: the next one acts.
    rig.sight.looked_up.clear();
    rig.fire(&im_of(john(), "John Roe", "hi"));
    rig.looked_up(
        Lookup::Names(john()),
        Ok(Found::Names(Names {
            legacy: "John Roe".to_string(),
            display: "JR".to_string(),
        })),
    );
    assert_eq!(rig.count(), 1);
    assert_eq!(rig.state("greet"), "enabled");
}

#[test]
fn a_handler_disabled_or_deleted_drops_the_events_its_filter_waits_for() {
    for drop in ["greet disable", "greet delete"] {
        let mut rig = handling("im:avatar", &["$ev.sender.display_name != nobody"], "im jane.doe seen");
        rig.fire(&janes("hi"));
        rig.fire(&janes("again"));
        assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
        rig.ok(drop);
        if drop == "greet disable" {
            assert!(rig.handlers.list[0].filtering.is_empty() && rig.handlers.list[0].sifter.is_none());
            rig.ok("greet enable");
        }
        rig.looked_up(Lookup::Names(jane()), Ok(jane_doe_names()));
        assert_eq!(rig.count(), 0, "{drop}");
    }
    // A firing that waits for a lookup ends with `disable`.
    let mut rig = handling("im:avatar", &[], "im $ev.sender $ev.sender.display_name");
    rig.fire(&janes("hi"));
    rig.ok("greet disable");
    assert!(rig.handlers.list[0].firing.is_none());
    rig.looked_up(Lookup::Names(jane()), Ok(jane_doe_names()));
    assert_eq!(rig.count(), 0);
}

// ------------------------------------------------ a lookup that fails

#[test]
fn a_failed_lookup_writes_a_line_for_get_and_none_for_quick() {
    // Scenario "A line for a failed lookup".
    let mut rig = handling("im:avatar", &["$ev.sender.display_name != JD"], "im jane.doe seen");
    rig.fire(&janes("hi"));
    rig.looked_up(Lookup::Names(jane()), Err(too_late(NAME_WAIT)));
    assert_eq!(rig.count(), 0);
    assert_eq!(
        rig.log(),
        ["handler greet: lookup of `$ev.sender.display_name` failed: the grid did not answer within 5s"]
    );
    // Scenario "Quick writes nothing".
    let mut rig = handling("im:avatar", &["$ev.sender.display_name.quick() != JD"], "im jane.doe seen");
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
    assert_eq!(rig.log(), [] as [String; 0]);
}

#[test]
fn must_gives_the_firing_up_or_turns_the_event_away() {
    // Scenario "Must in an action".
    let mut rig = handling("im:avatar", &[], "\"\nsay hello\nim $ev.sender $ev.sender.display_name.must()\n\"");
    rig.fire(&janes("hi"));
    rig.looked_up(Lookup::Names(jane()), Err(too_late(NAME_WAIT)));
    assert_eq!(rig.spoken(), [("greet".to_string(), 0, 1, "hello".to_string())]);
    assert_eq!(rig.count(), 0);
    assert_eq!(
        rig.log(),
        [
            "handler greet: acting on im:avatar",
            "handler greet: gave up on im:avatar: `$ev.sender.display_name.must()` is absent"
        ]
    );
    assert_eq!(rig.state("greet"), "enabled");
    // Scenario "Must in a filter".
    let mut rig = handling("im:avatar", &["$ev.sender.display_name.must() != JD"], "im jane.doe seen");
    rig.fire(&janes("hi"));
    rig.looked_up(Lookup::Names(jane()), Err(too_late(NAME_WAIT)));
    assert_eq!(rig.count(), 0);
    assert_eq!(
        rig.log(),
        ["handler greet: turned away im:avatar: `$ev.sender.display_name.must()` is absent"]
    );
    // Where it gives its value, it is read as `get()`.
    let mut rig = handling("im:avatar", &["$ev.sender.display_name.must() == JD"], "im jane.doe seen");
    rig.fire(&janes("hi"));
    rig.looked_up(Lookup::Names(jane()), Ok(jane_doe_names()));
    assert_eq!(rig.count(), 1);
}
