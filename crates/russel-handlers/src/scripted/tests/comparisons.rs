//! The filter tests that compare numbers and test text, `$me`, a union
//! against one of its members, and a parameter that is an `amount`:
//! what `filter add` and `enable` take and refuse, and what holds when an
//! event arrives.

use super::requests::{answer, ball_of, builders, dancers, jane_doe, janes_own, script, tp, ANIM};
use super::*;
use russel_core::events::Avatar;
use russel_core::handler::{Step, Verdict};
use russel_core::perms;
use std::cell::Cell;

/// The bot's own avatar in these tests.
fn bot() -> Uuid {
    Uuid::from_bytes([0xB0; 16])
}

fn russel() -> Avatar {
    Avatar {
        uuid: bot(),
        name: Some("Russel Bot".to_string()),
        display_name: None,
    }
}

/// A rig whose bot has logged in as Russel Bot.
fn logged_in() -> Rig {
    let mut rig = Rig::new();
    rig.sight.me = Some(russel());
    rig
}

/// An object the bot's own avatar owns, as the grid confirmed it.
fn bots_own() -> perms::Owner {
    perms::Owner::Avatar {
        id: Some(bot()),
        name: Some("Russel Bot".to_string()),
    }
}

/// Jane Doe's message that the grid stored `ago` seconds before it
/// handed it over.
fn stored(text: &str, ago: u32) -> Event {
    let source = russel_protocol::session::Source::Avatar {
        id: jane(),
        name: "Jane Doe".to_string(),
    };
    let mut stored = message(source, text);
    stored.sent_at = Some(1_700_000_000 - ago);
    events::im(&stored, &nobody, 1_700_000_000)
}

impl Rig {
    /// Makes the handler `seen` for `event` with these tests, which
    /// writes to Jane Doe when it acts, and enables it.
    fn seeing(&mut self, event: &str, tests: &[&str]) {
        self.ok(&format!("seen event {event}"));
        self.ok("seen action im jane.doe seen");
        for test in tests {
            self.ok(&format!("seen filter add {test}"));
        }
        self.ok("seen enable");
    }

    /// The same handler with one test, which `enable` refuses: why.
    fn unseeing(&mut self, event: &str, test: &str) -> String {
        if self.handlers.exists("seen") {
            self.ok("seen delete");
        }
        self.ok(&format!("seen event {event}"));
        self.ok("seen action im jane.doe seen");
        self.ok(&format!("seen filter add {test}"));
        let reason = self.err("seen enable");
        assert_eq!(self.state("seen"), "disabled");
        reason
    }

    /// Whether `seen` acted on this event.
    fn sees(&mut self, event: &Event) -> bool {
        self.fire(event);
        self.count() == 1
    }
}

/// A rig with the enabled handler `seen` for `im` that has this one
/// test.
fn testing(test: &str) -> Rig {
    let mut rig = logged_in();
    rig.seeing("im", &[test]);
    rig
}

// ------------------------------------------------ a parameter's amount

#[test]
fn a_parameter_can_be_an_amount() {
    // Scenario "An amount" of "Parameters".
    let mut rig = Rig::new();
    rig.ok("club event request:group");
    assert_eq!(
        rig.ok("club param limit type amount"),
        "handler club param limit: made, of the type amount"
    );
    rig.ok("club param limit set 100");
    assert_eq!(rig.handlers.param("club", "limit"), Some(Some(&Value::Amount(100))));
    let reason = rig.err("club param limit set -5");
    assert!(reason.contains("`amount`") && reason.contains("`-5`"), "{reason}");
    assert_eq!(rig.handlers.param("club", "limit"), Some(Some(&Value::Amount(100))));
    // `show` gives the value in digits.
    assert!(rig.ok("club show").contains("\nparameters:\n  limit (amount) = 100\n"));
    // An amount is a sum in digits and nothing else.
    for word in ["L$100", "1.5", "100 200", "ten", "+5"] {
        let reason = rig.err(&format!("club param limit set {word}"));
        assert!(reason.contains("`amount`"), "{word}: {reason}");
    }
    rig.ok("club param limit set 0");
    assert!(rig.ok("club show").contains("  limit (amount) = 0\n"));
}

// ---------------------------------------------------- `$me` as a value

#[test]
fn me_is_read_and_shown_as_it_was_written() {
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet pause key $me $ev.sender"]);
    assert_eq!(
        rig.ok("greet filter add $ev.sender.uuid != $me.uuid"),
        "handler greet: test 1: $ev.sender.uuid != $me.uuid"
    );
    assert_eq!(
        rig.ok("greet filter add $me.name starts Russel"),
        "handler greet: test 2: $me.name starts Russel"
    );
    assert_eq!(
        rig.ok("greet action im $me $ev.text $me.name"),
        "handler greet: action: im $me $ev.text $me.name"
    );
    let shown = rig.ok("greet show");
    assert!(
        shown.contains("\n  1. $ev.sender.uuid != $me.uuid\n  2. $me.name starts Russel\n"),
        "{shown}"
    );
    assert!(shown.contains("key: $me $ev.sender,"), "{shown}");
    assert!(shown.ends_with("action:\n  im $me $ev.text $me.name"), "{shown}");
    // What is no form of `$me` is refused by its name, wherever it is
    // written.
    for word in ["$mine", "$me.", "$me..uuid", "$meow"] {
        for line in [
            format!("greet filter add {word} == x"),
            format!("greet filter add $ev.text == {word}"),
            format!("greet pause key {word}"),
            format!("greet action im $ev.sender {word}"),
            format!("greet action im {word} hello"),
        ] {
            let reason = rig.err(&line);
            assert!(reason.contains(&format!("`{word}`")), "{line}: {reason}");
        }
    }
}

#[test]
fn the_errors_that_list_the_forms_of_a_value_name_me() {
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    // A `$` word that is no value.
    let reason = rig.err("greet action im $event.sender hello");
    for form in ["`$ev`", "`$ev.FIELD`", "`$params.PARAM`", "`$me`", "`$me.FIELD`"] {
        assert!(reason.contains(form), "{form}: {reason}");
    }
    // A word where a value is asked for.
    for line in ["greet filter add hello == $ev.text", "greet pause key sender"] {
        let reason = rig.err(line);
        for form in ["`$ev.FIELD`", "`$params.PARAM`", "`$me`"] {
            assert!(reason.contains(form), "{line}: {form}: {reason}");
        }
    }
}

#[test]
fn me_has_the_type_avatar_and_its_fields() {
    let mut rig = logged_in();
    rig.ok("greet event im:avatar");
    // Scenario "A field of the avatar" of "The bot's own avatar".
    rig.set(&[
        "greet action im $ev.sender hello",
        "greet filter add $ev.sender.uuid != $me.uuid",
        "greet filter add $me.display_name != $me.name",
        "greet filter add $ev.sender != $me",
        "greet pause key $me",
    ]);
    assert_eq!(rig.ok("greet enable"), "handler greet: enabled");
    rig.set(&["greet disable", "greet filter clear"]);
    // What an `Avatar` has not, `$me` has not either; `state` and
    // `online` it has beside them (`scripted/tests/state.rs`).
    for (field, value) in [("person", "x"), ("kind", "avatar")] {
        rig.ok(&format!("greet filter add $me.{field} == {value}"));
        let reason = rig.err("greet enable");
        assert!(
            reason.contains(&format!("`{field}`")) && reason.contains("`$me.") && reason.contains("`Avatar`"),
            "{reason}"
        );
        rig.ok("greet filter clear");
    }
    // An avatar where one is asked for, and nowhere else.
    rig.set(&["greet action im $me hello", "greet enable", "greet disable"]);
    rig.ok("greet action im $ev.sender $me");
    let reason = rig.err("greet enable");
    assert!(reason.contains("`$me` is an `Avatar`") && reason.contains("`string`"), "{reason}");
    rig.set(&[
        "greet action im $ev.sender hello",
        "greet pause key $me.name $me.uuid",
        "greet enable",
    ]);
    // The request of an action is the event, not the avatar.
    rig.set(&["tp event request:tp", "tp action accept $me"]);
    let reason = rig.err("tp enable");
    assert!(reason.contains("`$me` is an `Avatar`") && reason.contains("`Request`"), "{reason}");
}

#[test]
fn an_action_sends_the_bots_own_name() {
    // Scenario "The bot's own avatar as a value" of "Values in a
    // command".
    let mut rig = logged_in();
    rig.ok("greet event im:avatar");
    assert_eq!(
        rig.ok("greet action im $ev.sender $me.name"),
        "handler greet: action: im $ev.sender $me.name"
    );
    assert_eq!(rig.ok("greet enable"), "handler greet: enabled");
    rig.fire(&janes("hi"));
    assert_eq!(rig.done.len(), 1);
    let (handler, to, text, _) = rig.done.remove(0);
    assert_eq!((handler.as_str(), to, text.as_str()), ("greet", jane().to_string(), "Russel Bot"));
    // The avatar itself is one argument too: the message goes to it.
    rig.set(&["greet disable", "greet action im $me \"note to self\"", "greet enable"]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.done.len(), 1);
    assert_eq!(rig.done[0].1, bot().to_string());
    assert_eq!(rig.log().last().map(String::as_str), Some("handler greet: acting on im:avatar"));
}

#[test]
fn before_the_first_login_me_is_absent() {
    // Scenario "Before the first login" of "The bot's own avatar".
    let mut rig = Rig::new();
    assert_eq!(rig.sight.me, None);
    rig.seeing("im", &["$ev.sender != $me"]);
    assert!(!rig.sees(&janes("hi")));
    assert_eq!(rig.log(), [] as [String; 0]);
    // Nor does its opposite hold, or a test on one of its fields.
    for test in [
        "$ev.sender == $me",
        "$ev.sender.uuid != $me.uuid",
        "$me.name != x",
        "$me.name not starts x",
    ] {
        rig.set(&[
            "seen disable",
            "seen filter clear",
            &format!("seen filter add {test}"),
            "seen enable",
        ]);
        assert!(!rig.sees(&janes("hi")), "{test}");
    }
    // An action that reads it is given up, and so is a pause key.
    rig.set(&[
        "seen disable",
        "seen filter clear",
        "seen action im jane.doe $me.name",
        "seen enable",
    ]);
    assert!(!rig.sees(&janes("hi")));
    assert_eq!(
        rig.log(),
        [
            "handler seen: acting on im:avatar",
            "handler seen: gave up on im:avatar: `$me.name` is absent"
        ]
    );
    rig.set(&["seen disable", "seen action im jane.doe seen", "seen pause key $me", "seen enable"]);
    assert!(!rig.sees(&janes("hi")));
    assert_eq!(rig.log(), ["handler seen: gave up on im:avatar: `$me` is absent"]);
    // From the login on the same handler acts.
    rig.sight.me = Some(russel());
    assert!(rig.sees(&janes("hi")));
}

/// A view that counts how often it is asked for the bot's own avatar.
struct Counting {
    sight: Sight,
    asked: Cell<usize>,
}

impl View for Counting {
    fn teleporting(&self) -> bool {
        self.sight.teleporting()
    }
    fn attachments_restored(&self) -> Option<&events::AttachmentsRestored> {
        self.sight.attachments_restored()
    }
    fn state(&self) -> Option<&events::AvatarState> {
        self.sight.state()
    }
    fn step(&self, step: &Step, standing: Standing) -> Verdict {
        self.sight.step(step, standing)
    }
    fn region_of(&self, object: Uuid) -> Option<String> {
        self.sight.region_of(object)
    }
    fn follows(&self) -> bool {
        self.sight.follows()
    }
    fn friend(&self, avatar: Uuid) -> Option<bool> {
        self.sight.friend(avatar)
    }
    fn member(&self, group: Uuid) -> Option<bool> {
        self.sight.member(group)
    }
    fn nearby(&self, avatar: Uuid) -> Option<bool> {
        self.sight.nearby(avatar)
    }
    fn friend_count(&self) -> Option<usize> {
        self.sight.friend_count()
    }
    fn group_count(&self) -> Option<usize> {
        self.sight.group_count()
    }
    fn nearby_count(&self) -> Option<usize> {
        self.sight.nearby_count()
    }
    fn friends(&self) -> Option<Vec<events::Avatar>> {
        self.sight.friends()
    }
    fn groups(&self) -> Option<Vec<events::Group>> {
        self.sight.groups()
    }
    fn nearby_avatars(&self) -> Option<Vec<events::Avatar>> {
        self.sight.nearby_avatars()
    }
    fn nearby_objects(&self, reach: events::Reach) -> Option<Vec<events::Object>> {
        self.sight.nearby_objects(reach)
    }
    fn nearby_object_count(&self, reach: events::Reach) -> Option<usize> {
        self.sight.nearby_object_count(reach)
    }
    fn near_object(&self, object: Uuid, reach: events::Reach) -> Option<bool> {
        self.sight.near_object(object, reach)
    }
    fn object_named(&self, name: events::ObjectName, reach: events::Reach) -> Option<events::Object> {
        self.sight.object_named(name, reach)
    }
    fn object_of(&self, id: Uuid, reach: events::Reach) -> Option<events::Object> {
        self.sight.object_of(id, reach)
    }
    fn waits(&self, request: u64) -> bool {
        self.sight.waits(request)
    }
    fn dialog_waits(&self, dialog: u64) -> bool {
        self.sight.dialog_waits(dialog)
    }
    fn me(&self) -> Option<Avatar> {
        self.asked.set(self.asked.get() + 1);
        self.sight.me()
    }
    fn looked_up(&self, lookup: &events::Lookup) -> Option<events::Outcome> {
        self.sight.looked_up(lookup)
    }
    fn avatar_named(&self, name: &str) -> Option<events::Avatar> {
        self.sight.avatar_named(name)
    }
    fn avatar_of(&self, id: Uuid) -> Option<events::Avatar> {
        self.sight.avatar_of(id)
    }
    fn group_named(&self, name: &str) -> Option<events::Group> {
        self.sight.group_named(name)
    }
    fn group_of(&self, id: Uuid) -> Option<events::Group> {
        self.sight.group_of(id)
    }
}

#[test]
fn the_bot_is_asked_for_its_avatar_once_for_each_event() {
    let mut rig = logged_in();
    // Three handlers, with five places that read `$me` between them.
    rig.set(&[
        "a event im",
        "a filter add $ev.sender != $me",
        "a filter add $me.name starts Russel",
        "a pause key $me",
        "a action im jane.doe $me.name",
        "a enable",
        "b event im:avatar",
        "b filter add $ev.sender.uuid != $me.uuid",
        "b action im jane.doe seen",
        "b enable",
        "c event sent:im",
        "c action handler c pause reset",
        "c enable",
    ]);
    let view = Counting {
        sight: rig.sight.clone(),
        asked: Cell::new(0),
    };
    rig.handlers.fire(&janes("hi"), &view, rig.now);
    assert_eq!(view.asked.get(), 1);
    // The pause key and the action read what the firing kept.
    while let Some(job) = rig.handlers.next(&view, rig.now) {
        let _ = job.reply.send(Response::Ok(None));
    }
    assert_eq!(view.asked.get(), 1);
    rig.handlers.fire(&johns("hi"), &view, rig.now);
    assert_eq!(view.asked.get(), 2);
}

#[test]
fn a_firing_reads_the_avatar_as_it_was_when_its_event_arrived() {
    let mut rig = logged_in();
    rig.set(&[
        "greet event im:avatar",
        "greet filter add $ev.sender != $me",
        "greet pause period 1h",
        "greet pause key $me",
        "greet action im $ev.sender $me.name",
        "greet enable",
    ]);
    // The event arrives, and the bot's avatar is another before the
    // firing's turn comes.
    rig.handlers.fire(&janes("hi"), &rig.sight, rig.now);
    let other = Uuid::from_bytes([0xB7; 16]);
    rig.sight.me = Some(Avatar {
        uuid: other,
        name: Some("Other Bot".to_string()),
        display_name: None,
    });
    rig.carry_out();
    assert_eq!(rig.sent(), [pair("greet", "Russel Bot")]);
    // The pause is the one of the avatar the firing kept: an event that
    // arrives now reads the other avatar, and has a pause of its own.
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), [pair("greet", "Other Bot")]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert!(rig.ok("greet show").contains("running: 2\n"));
}

// ------------------------------------------------ what `enable` checks

#[test]
fn an_order_is_of_two_values_of_one_type_that_has_one() {
    let mut rig = Rig::new();
    // Scenario "A type without an order" of "Order of values".
    let reason = rig.unseeing("im", "$ev.text < b");
    assert!(
        reason.starts_with("test 1 of `seen`: `$ev.text` is a `string`, which has no order"),
        "{reason}"
    );
    for ty in ["`int`", "`amount`", "`duration`", "`time`"] {
        assert!(reason.contains(ty), "{ty}: {reason}");
    }
    for (event, test, ty) in [
        ("im", "$ev.offline >= false", "`bool`"),
        ("im", "$ev.sender > $me", "`Sender`"),
        ("im:avatar", "$ev.sender <= jane.doe", "`Avatar`"),
        ("im:avatar", "$ev.sender.uuid < $me.uuid", "`uuid`"),
        ("request", "$ev.kind > tp", "`RequestKind`"),
        ("request:group", "$ev.group >= $ev.group", "`Group`"),
        ("request:experience", "$ev.experience < x", "`Experience`"),
        ("request:script", "$ev.sender > x", "`Object`"),
        ("request:script", "$ev.sender.owner > $me", "`Avatar | Group`"),
        ("im", "$ev > 1", "`event`"),
    ] {
        let reason = rig.unseeing(event, test);
        assert!(reason.contains(ty) && reason.contains("has no order"), "{test}: {reason}");
    }
    // A list of values is tested by `in` and `not in` only.
    let reason = rig.unseeing("request", "$ev.kinds < tp");
    assert!(
        reason.contains("`$ev.kinds` is a list of values") && reason.contains("`in`"),
        "{reason}"
    );
    // Scenario "A moment written out" of "Comparisons of numbers".
    let reason = rig.unseeing("im", "$ev.time > 1700000000");
    assert!(
        reason.contains("`time`") && reason.contains("compared with another `$` value only"),
        "{reason}"
    );
    // A written right side is read as the left side's type.
    for (event, test, names) in [
        ("request:group", "$ev.fee > cheap", ["`cheap`", "`amount`"]),
        ("request:group", "$ev.fee > -1", ["`-1`", "`amount`"]),
        ("request", "$ev.number < 1.5", ["`1.5`", "`int`"]),
        ("request", "$ev.number >= $me", ["`int`", "`Avatar`"]),
        ("request:group", "$ev.fee < $ev.time", ["`amount`", "`time`"]),
        ("im", "$ev.time <= $ev.text", ["`time`", "`string`"]),
    ] {
        let reason = rig.unseeing(event, test);
        assert!(reason.contains(names[0]) && reason.contains(names[1]), "{test}: {reason}");
    }
    // What fits enables: a word, and a value of the same type.
    for (event, test) in [
        ("request:group", "$ev.fee > 100"),
        ("request", "$ev.fee <= 0"),
        ("request", "$ev.number >= -3"),
        ("request", "$ev.number < $ev.number"),
        ("im", "$ev.sent_at < $ev.time"),
        ("im", "$ev.time >= $ev.sent_at"),
    ] {
        rig.set(&["seen delete"]);
        rig.seeing(event, &[test]);
    }
}

#[test]
fn a_comparison_takes_a_parameter_of_the_left_sides_type() {
    let mut rig = Rig::new();
    rig.set(&[
        "club event request:group",
        "club action decline $ev",
        "club param limit type amount",
        "club param limit set 100",
        "club filter add $ev.fee <= $params.limit",
    ]);
    // Scenario "A value on the right" of "Comparisons of numbers".
    assert_eq!(rig.ok("club enable"), "handler club: enabled");
    rig.invited(builders(), true, 50);
    assert_eq!(rig.answered(), [answer("club", &format!("decline group {}", builders()))]);
    rig.invited(dancers(), true, 101);
    assert!(!rig.acted());
    // The value is the parameter's as the event arrives.
    rig.ok("club param limit set 250");
    rig.invited(dancers(), true, 101);
    assert!(rig.acted());
    // Scenario "Two types": an `int` is not compared with an `amount`.
    rig.set(&[
        "sums event request:group",
        "sums action decline $ev",
        "sums param limit type int",
        "sums param limit set 100",
        "sums filter add $ev.fee <= $params.limit",
    ]);
    let reason = rig.err("sums enable");
    assert!(
        reason.contains("`$ev.fee` is an `amount`") && reason.contains("`$params.limit` an `int`"),
        "{reason}"
    );
    // Nor is a parameter there is none of.
    rig.set(&["sums filter clear", "sums filter add $ev.fee <= $params.cap"]);
    assert!(rig.err("sums enable").contains("no parameter `cap`"));
    // A parameter on the left has its own type.
    rig.set(&["sums filter clear", "sums filter add $params.limit > 5", "sums enable"]);
}

#[test]
fn a_test_on_text_has_a_string_on_both_sides() {
    let mut rig = Rig::new();
    // The refusal of the scenario "A name as text" of "Tests on text".
    let reason = rig.unseeing("im:avatar", "$ev.sender starts Jane");
    assert!(
        reason.contains("`$ev.sender` is an `Avatar`") && reason.contains("`string`") && reason.contains("`starts`"),
        "{reason}"
    );
    for (event, test, ty) in [
        ("im", "$ev.sender contains Jane", "`Sender`"),
        ("im", "$ev.offline not starts f", "`bool`"),
        ("im", "$ev.time ends 0", "`time`"),
        ("request:group", "$ev.fee not ends 0", "`amount`"),
        ("request", "$ev.kind starts tp", "`RequestKind`"),
        ("request", "$ev.kinds starts tp", "`list<RequestKind>`"),
        ("im:avatar", "$ev.sender.uuid not contains 1a", "`uuid`"),
        ("im", "$me ends Bot", "`Avatar`"),
        // And on the right.
        ("im", "$ev.text contains $ev.sender", "`Sender`"),
        ("im", "$ev.text not ends $ev.offline", "`bool`"),
        ("im", "$ev.text starts $me", "`Avatar`"),
    ] {
        let reason = rig.unseeing(event, test);
        assert!(reason.contains(ty) && reason.contains("`string`"), "{test}: {reason}");
    }
    // A parameter there is none of is no text, on either side.
    rig.set(&[
        "greet event im",
        "greet action im jane.doe seen",
        "greet filter add $ev.text contains $params.word",
    ]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("handler greet param word type"), "{reason}");
    rig.set(&["greet filter clear", "greet filter add $params.word starts he"]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("handler greet param word type"), "{reason}");
    // A written right side is taken as it is, whatever it looks like.
    rig.set(&["seen delete"]);
    rig.seeing(
        "im",
        &[
            "$ev.text not contains 100",
            "$ev.text not starts true",
            "$ev.text not ends jane.doe",
            "$ev.sender.name not contains $ev.text",
        ],
    );
}

#[test]
fn an_empty_text_written_on_the_right_is_refused() {
    // Scenario "Written out" of "An empty text on the right".
    let mut rig = Rig::new();
    rig.set(&["help event im:avatar", "help action im $ev.sender hello"]);
    let reason = rig.err("help filter add $ev.text contains \"\"");
    assert!(reason.contains("the right side of `contains` is empty"), "{reason}");
    assert!(rig.ok("help show").contains("\nfilter: none\n"));
    for op in ["starts", "ends", "not contains", "not starts", "not ends"] {
        let reason = rig.err(&format!("help filter add $ev.text {op} \"\""));
        assert!(reason.contains(&format!("the right side of `{op}` is empty")), "{reason}");
    }
    assert!(rig.ok("help show").contains("\nfilter: none\n"));
    // No other operator minds: `$ev.text == ""` is a test like any other.
    assert_eq!(rig.ok("help filter add $ev.text == \"\""), "handler help: test 1: $ev.text == \"\"");
    assert_eq!(rig.ok("help filter add $ev.text != \"\""), "handler help: test 2: $ev.text != \"\"");
    rig.ok("help enable");
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    rig.set(&["help disable", "help filter remove 1", "help enable"]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    // A text of spaces is none that is empty.
    rig.set(&[
        "help disable",
        "help filter clear",
        "help filter add $ev.text contains \" \"",
        "help enable",
    ]);
    rig.fire(&janes("hi there"));
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
}

#[test]
fn a_union_is_compared_with_a_value_of_one_of_its_members() {
    let mut rig = logged_in();
    // `$ev.sender != $me` in a handler for `im`.
    rig.seeing("im", &["$ev.sender != $me", "$ev.sender == $ev.sender.person"]);
    rig.ok("seen delete");
    // `$ev.sender.owner == $me` in one for `request:script`.
    rig.seeing(
        "request:script",
        &["$ev.sender.owner == $me", "$ev.sender.owner != $ev.sender.owner.Group"],
    );
    rig.ok("seen delete");
    // Scenario "Sender against a name" of "Filter tests": a union has no
    // written form, and the error is the one it always was.
    let reason = rig.unseeing("im", "$ev.sender == \"Jane Doe\"");
    assert_eq!(
        reason,
        "test 1 of `seen`: `$ev.sender` is a `Sender`, which is compared through `$ev.sender.Avatar` or `$ev.sender.person`"
    );
    let reason = rig.unseeing("request:script", "$ev.sender.owner == jane.doe");
    assert_eq!(
        reason,
        "test 1 of `seen`: `$ev.sender.owner` is an `Avatar | Group`, which no test compares"
    );
    // The reverse is refused: one way to write the test is enough.
    let reason = rig.unseeing("im", "$me == $ev.sender");
    assert!(
        reason.contains("`$me` is an `Avatar`") && reason.contains("`$ev.sender` a `Sender`"),
        "{reason}"
    );
    // So is a value that is no member of the union, the union itself
    // among them.
    for (event, test, names) in [
        ("im", "$ev.sender == $ev.text", ["`Sender`", "`string`"]),
        ("im", "$ev.sender != $ev.sender", ["`Sender`", "one of its members"]),
        ("im", "$ev.sender == $me.uuid", ["`Sender`", "`uuid`"]),
        ("request", "$ev.sender == $ev.group", ["`Sender`", "`Group`"]),
        ("request:script", "$ev.sender.owner == $ev.sender", ["`Avatar | Group`", "`Object`"]),
    ] {
        let reason = rig.unseeing(event, test);
        assert!(reason.contains(names[0]) && reason.contains(names[1]), "{test}: {reason}");
    }
}

// --------------------------------------------- when an event arrives

#[test]
fn a_costly_invitation_is_declined() {
    // Scenario "A costly invitation" of "Comparisons of numbers", and
    // "Amounts" of "Order of values".
    let mut rig = Rig::new();
    rig.set(&[
        "club event request:group",
        "club filter add $ev.fee > 100",
        "club action decline $ev",
        "club enable",
    ]);
    rig.invited(builders(), true, 250);
    assert_eq!(rig.answered(), [answer("club", &format!("decline group {}", builders()))]);
    let log = rig.log();
    assert_eq!(log.len(), 2, "{log:?}");
    assert_eq!(log[0], "handler club: acting on request:group");
    assert!(log[1].starts_with("handler club: ") && log[1].ends_with(": declined"), "{log:?}");
    rig.invited(dancers(), true, 100);
    assert!(!rig.acted());
    assert_eq!(rig.log(), [] as [String; 0]);
}

/// Which of the invitations that cost these fees the handler `club`
/// with this one test declines.
fn declined(test: &str, fees: &[i32]) -> Vec<i32> {
    let mut rig = Rig::new();
    rig.set(&[
        "club event request:group",
        &format!("club filter add {test}"),
        "club action decline $ev",
        "club enable",
    ]);
    let mut declined = Vec::new();
    for fee in fees {
        rig.invited(Uuid::from_u128(*fee as u128 + 1), true, *fee);
        if rig.acted() {
            declined.push(*fee);
        }
    }
    declined
}

#[test]
fn each_comparison_holds_on_its_side_of_the_number() {
    let fees = [0, 99, 100, 101, 250];
    // Scenario "Not greater" of "Comparisons of numbers".
    assert_eq!(declined("$ev.fee <= 100", &fees), [0, 99, 100]);
    assert_eq!(declined("$ev.fee < 100", &fees), [0, 99]);
    assert_eq!(declined("$ev.fee > 100", &fees), [101, 250]);
    assert_eq!(declined("$ev.fee >= 100", &fees), [100, 101, 250]);
    assert_eq!(declined("$ev.fee > 0", &fees), [99, 100, 101, 250]);
    assert_eq!(declined("$ev.fee < 0", &fees), [] as [i32; 0]);
    assert_eq!(declined("$ev.fee >= 0", &fees), fees);
}

#[test]
fn a_request_without_a_fee_has_nothing_to_compare() {
    // Scenario "Nothing to compare" of "Comparisons of numbers".
    let mut rig = Rig::new();
    rig.set(&[
        "any event request",
        "any filter add $ev.fee >= 0",
        "any action decline $ev",
        "any enable",
    ]);
    rig.asked(jane_doe(), tp());
    assert!(!rig.acted());
    assert_eq!(rig.log(), [] as [String; 0]);
    // An invitation has one, were it nothing.
    rig.invited(builders(), true, 0);
    assert!(rig.acted());
    // A request's number is an `int`, and is compared as one.
    rig.set(&["any disable", "any filter clear", "any filter add $ev.number > 3", "any enable"]);
    rig.asked(jane_doe(), tp());
    assert!(!rig.acted());
    rig.asked(jane_doe(), tp());
    assert_eq!(rig.answered(), [answer("any", "decline tp #4")]);
}

#[test]
fn spans_and_moments_are_put_in_order() {
    // Scenario "Spans" of "Order of values".
    let mut rig = Rig::new();
    rig.set(&[
        "seen event im",
        "seen action im jane.doe seen",
        "seen param wait type duration",
        "seen param wait set 90s",
        "seen filter add $params.wait < 2m",
        "seen enable",
    ]);
    assert!(rig.sees(&janes("hi")));
    rig.ok("seen param wait set 2m");
    assert!(!rig.sees(&janes("hi")));
    rig.ok("seen param wait set 119s");
    assert!(rig.sees(&janes("hi")));
    // Scenario "Moments": a message stored an hour before.
    let mut rig = testing("$ev.sent_at < $ev.time");
    assert!(rig.sees(&stored("earlier", 3600)));
    // One handed over in the second it was sent is not the earlier.
    assert!(!rig.sees(&stored("just now", 0)));
    let mut rig = testing("$ev.sent_at >= $ev.time");
    assert!(!rig.sees(&stored("earlier", 3600)));
    assert!(rig.sees(&stored("just now", 0)));
    // A message that was not stored has no moment it was sent at.
    assert!(!rig.sees(&janes("hi")));
}

#[test]
fn a_text_is_found_at_its_place() {
    // Scenario "At the start" of "Tests on text".
    let mut rig = Rig::new();
    rig.set(&[
        "help event im:avatar",
        "help filter add $ev.text starts \"!help\"",
        "help action im $ev.sender hello",
        "help enable",
    ]);
    rig.fire(&janes("!help me"));
    assert_eq!(rig.count(), 1);
    rig.fire(&janes("please !help"));
    assert_eq!(rig.count(), 0);
    // Scenario "Inside and at the end".
    let mut inside = testing("$ev.text contains home");
    let mut end = testing("$ev.text ends \"?\"");
    assert!(inside.sees(&janes("come home now")) && !end.sees(&janes("come home now")));
    assert!(end.sees(&janes("where are you?")) && !inside.sees(&janes("where are you?")));
    assert!(!inside.sees(&janes("hello")) && !end.sees(&janes("hello")));
    // Scenario "Letter for letter".
    let mut rig = testing("$ev.text contains Help");
    assert!(!rig.sees(&janes("help me")));
    assert!(rig.sees(&janes("Help me")));
    // Scenario "Not".
    let mut rig = testing("$ev.text not starts \"!\"");
    assert!(rig.sees(&janes("hi")));
    assert!(!rig.sees(&janes("!help")));
    let mut rig = testing("$ev.text not contains home");
    assert!(rig.sees(&janes("hello")) && !rig.sees(&janes("come home now")));
    let mut rig = testing("$ev.text not ends \"?\"");
    assert!(rig.sees(&janes("hello")) && !rig.sees(&janes("where are you?")));
    // A value on the right: the sender's own name in its message.
    let mut rig = testing("$ev.text contains $ev.sender.name");
    assert!(rig.sees(&janes("this is Jane Doe speaking")) && !rig.sees(&janes("this is jane")));
    // A written right side of several words is one text.
    let mut rig = testing("$ev.text ends \"see you\"");
    assert!(rig.sees(&janes("ok, see you")) && !rig.sees(&janes("see you later")));
}

#[test]
fn a_name_is_tested_as_text_through_its_field() {
    // Scenario "A name as text" of "Tests on text".
    let mut rig = Rig::new();
    rig.seeing("im:avatar", &["$ev.sender.name starts \"Jane \""]);
    assert!(rig.sees(&janes("hi")));
    assert!(!rig.sees(&johns("hi")));
    assert!(!rig.sees(&im_of(Uuid::from_bytes([9; 16]), "Janet Doe", "hi")));
    // Scenario "Not and absent": nobody has told the bot Jane Doe's
    // display name, and its lookup fails.
    let mut rig = Rig::new();
    rig.seeing("im:avatar", &["$ev.sender.display_name not contains x"]);
    rig.sight.looked_up.push((
        events::Lookup::Names(jane()),
        Err(russel_core::lookups::too_late(russel_core::msglog::NAME_WAIT)),
    ));
    assert!(!rig.sees(&janes("hi")));
    assert_eq!(rig.asked, [events::Lookup::Names(jane())]);
    assert_eq!(
        rig.log(),
        ["handler seen: lookup of `$ev.sender.display_name` failed: the grid did not answer within 5s"]
    );
    rig.sight.looked_up.clear();
    // With a display name the test is decided.
    let known = |id: Uuid| {
        (id == jane()).then(|| russel_protocol::names::Names {
            legacy: "Jane Doe".to_string(),
            display: "JD".to_string(),
        })
    };
    let source = russel_protocol::session::Source::Avatar {
        id: jane(),
        name: "Jane Doe".to_string(),
    };
    assert!(rig.sees(&events::im(&message(source, "hi"), &known, 0)));
}

#[test]
fn an_empty_value_on_the_right_holds_under_no_operator() {
    // Scenario "An empty value" of "An empty text on the right".
    let mut rig = Rig::new();
    rig.set(&[
        "help event im:avatar",
        "help action im $ev.sender hello",
        "help param word type string",
        "help param word set \"\"",
        "help filter add $ev.text not contains $params.word",
    ]);
    assert_eq!(rig.handlers.param("help", "word"), Some(Some(&Value::Text(String::new()))));
    rig.ok("help enable");
    for text in ["hi", "", "a longer message"] {
        rig.fire(&janes(text));
        assert_eq!(rig.count(), 0, "{text:?}");
    }
    for op in ["contains", "starts", "ends", "not starts", "not ends"] {
        rig.set(&[
            "help disable",
            "help filter clear",
            &format!("help filter add $ev.text {op} $params.word"),
            "help enable",
        ]);
        rig.fire(&janes("hi"));
        assert_eq!(rig.count(), 0, "{op}");
    }
    // With a text in the parameter the same test is decided again.
    rig.ok("help param word set x");
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    // An empty text on the left is a text: it contains nothing.
    rig.set(&[
        "help disable",
        "help filter clear",
        "help filter add $ev.text not contains x",
        "help enable",
    ]);
    rig.fire(&janes(""));
    assert_eq!(rig.count(), 1);
}

#[test]
fn a_sender_is_the_bots_avatar_or_it_is_not() {
    // Scenario "A union against one of its members" of "Filter tests".
    let mut differs = testing("$ev.sender != $me");
    let mut same = testing("$ev.sender == $me");
    let of_object = objects(Some(Uuid::from_bytes([7; 16])), jane(), false);
    for event in [janes("hi"), of_object, objects(None, bot(), false)] {
        assert!(differs.sees(&event), "{}", event.name());
        assert!(!same.sees(&event), "{}", event.name());
    }
    // An object is not its owner, were that the bot, and not the avatar
    // whose UUID it has.
    let own = objects(Some(bot()), bot(), false);
    assert!(differs.sees(&own) && !same.sees(&own));
    // The bot's own message to itself is from that avatar.
    let from_itself = im_of(bot(), "Russel Bot", "note to self");
    assert!(same.sees(&from_itself) && !differs.sees(&from_itself));
}

#[test]
fn the_owner_of_an_object_is_the_bots_avatar_or_it_is_not() {
    // Scenario "The owner of an object" of "Filter tests".
    let mut rig = logged_in();
    rig.accepting("mine", "request:script", &["$ev.sender.owner == $me"]);
    rig.asked(ball_of(bots_own()), script(ANIM));
    assert_eq!(rig.answered(), [answer("mine", "accept anim #1")]);
    rig.asked(ball_of(janes_own()), script(ANIM));
    assert!(!rig.acted());
    rig.asked(ball_of(perms::Owner::Group(builders())), script(ANIM));
    assert!(!rig.acted());
    // A group is no avatar, were its UUID the bot's.
    rig.asked(ball_of(perms::Owner::Group(bot())), script(ANIM));
    assert!(!rig.acted());
    // An owner the grid has not confirmed is absent: neither test holds.
    rig.accepting("others", "request:script", &["$ev.sender.owner != $me"]);
    rig.asked(ball_of(perms::Owner::Unconfirmed("Russel Bot".to_string())), script(ANIM));
    assert!(!rig.acted());
    rig.asked(ball_of(janes_own()), script(ANIM));
    assert_eq!(rig.answered(), [answer("others", "accept anim #6")]);
    // Scenario "Who answers for the sender" of "The bot's own avatar",
    // through `person`.
    let mut rig = logged_in();
    rig.accepting("mine", "request:script", &["$ev.sender.person == $me"]);
    rig.asked(ball_of(bots_own()), script(ANIM));
    assert_eq!(rig.answered(), [answer("mine", "accept anim #1")]);
    rig.asked(ball_of(janes_own()), script(ANIM));
    assert!(!rig.acted());
    assert_eq!(rig.sight.waiting, [2]);
}

#[test]
fn no_operator_holds_on_an_absent_side() {
    // Jane Doe's message was not stored, so it has no `sent_at`, nobody
    // has told the bot her display name, and she is no object. The bot
    // does not know its friends.
    let absent_left = |op: FilterOp| match op.kind() {
        OpKind::Equality | OpKind::Order => format!("$ev.sent_at {} $ev.time", op.name()),
        OpKind::Membership => format!("$ev.sender.Object {} $params.things", op.name()),
        OpKind::Text => format!("$ev.sender.display_name.quick() {} a", op.name()),
        // A type: `is null` is the one test an absent value passes.
        OpKind::Is => format!("$ev.sender.Object {} Object", op.name()),
    };
    let absent_right = |op: FilterOp| match op.kind() {
        OpKind::Equality | OpKind::Order => format!("$ev.time {} $ev.sent_at", op.name()),
        OpKind::Membership => format!("$ev.sender.person {} $friends", op.name()),
        OpKind::Text => format!("$ev.text {} $ev.sender.display_name.quick()", op.name()),
        // `is` has no value on its right: a field of an absent value.
        OpKind::Is => format!("$ev.sender.owner {} Avatar", op.name()),
    };
    let mut tried = 0;
    for op in FilterOp::ALL {
        for test in [absent_left(op), absent_right(op)] {
            let mut rig = logged_in();
            rig.ok("seen event im");
            rig.ok("seen param things type set<Object>");
            rig.ok(&format!("seen param things add {}", Uuid::from_bytes([7; 16])));
            rig.seeing("im", &[&test]);
            assert!(!rig.sees(&janes("hi")), "{test}");
            assert_eq!(rig.log(), [] as [String; 0], "{test}");
            tried += 1;
        }
    }
    assert_eq!(tried, 32);
    // With both sides there, one of each pair holds.
    for (test, holds) in [
        ("$ev.sent_at == $ev.time", false),
        ("$ev.sent_at != $ev.time", true),
        ("$ev.sent_at < $ev.time", true),
        ("$ev.sent_at >= $ev.time", false),
        ("$ev.time > $ev.sent_at", true),
        ("$ev.time <= $ev.sent_at", false),
    ] {
        let mut rig = testing(test);
        assert_eq!(rig.sees(&stored("earlier", 60)), holds, "{test}");
    }
}

// ------------------------------------------------------------ `show`

#[test]
fn a_test_of_every_operator_is_shown_as_it_was_added() {
    let mut rig = Rig::new();
    rig.set(&["greet event im", "greet param count type int"]);
    // The words given, and the test as it is written again: a word that
    // needs no quotes has none.
    let tests = [
        ("$ev.text == hello", "$ev.text == hello"),
        ("$ev.text != \"good bye\"", "$ev.text != \"good bye\""),
        ("$ev.sender in $params.trusted", "$ev.sender in $params.trusted"),
        ("$ev.sender not in $friends", "$ev.sender not in $friends"),
        ("$ev.sent_at < $ev.time", "$ev.sent_at < $ev.time"),
        ("$params.count <= 10", "$params.count <= 10"),
        ("$params.count > -1", "$params.count > -1"),
        ("$ev.time >= $ev.sent_at", "$ev.time >= $ev.sent_at"),
        ("$ev.text contains home", "$ev.text contains home"),
        ("$ev.text starts \"!help\"", "$ev.text starts !help"),
        ("$ev.text ends \"see you\"", "$ev.text ends \"see you\""),
        ("$ev.text not contains not", "$ev.text not contains not"),
        ("$ev.sender.name not starts $me.name", "$ev.sender.name not starts $me.name"),
        ("$ev.text not ends \"?\"", "$ev.text not ends ?"),
    ];
    let written: Vec<&str> = tests.iter().map(|(_, shown)| shown.split(' ').nth(1).unwrap()).collect();
    assert_eq!(
        written,
        ["==", "!=", "in", "not", "<", "<=", ">", ">=", "contains", "starts", "ends", "not", "not", "not"]
    );
    for (place, (given, shown)) in tests.iter().enumerate() {
        let answer = rig.ok(&format!("greet filter add {given}"));
        assert_eq!(answer, format!("handler greet: test {}: {shown}", place + 1), "{given}");
    }
    let lines: Vec<String> = tests
        .iter()
        .enumerate()
        .map(|(place, (_, shown))| format!("  {}. {shown}", place + 1))
        .collect();
    let shown = rig.ok("greet show");
    assert!(shown.contains(&format!("\nfilter:\n{}\npause: ", lines.join("\n"))), "{shown}");
    // Each line is read back as the test it shows.
    let mut again = Rig::new();
    again.ok("greet event im");
    for (_, shown) in &tests {
        again.ok(&format!("greet filter add {shown}"));
    }
    assert!(again
        .ok("greet show")
        .contains(&format!("\nfilter:\n{}\npause: ", lines.join("\n"))));
    // `filter remove N` numbers them as before.
    assert_eq!(
        rig.ok("greet filter remove 5"),
        "handler greet: removed test 5: $ev.sent_at < $ev.time"
    );
    assert_eq!(
        rig.ok("greet filter remove 13"),
        "handler greet: removed test 13: $ev.text not ends ?"
    );
    let shown = rig.ok("greet show");
    assert!(
        shown.contains("\n  4. $ev.sender not in $friends\n  5. $params.count <= 10\n"),
        "{shown}"
    );
    assert!(shown.contains("\n  12. $ev.sender.name not starts $me.name\npause: "), "{shown}");
    let reason = rig.err("greet filter remove 13");
    assert!(reason.contains("has 12 tests"), "{reason}");
    assert_eq!(rig.ok("greet filter clear"), "handler greet: removed 12 tests");
}
