//! Tests with `is` and `is not`: `null` and the four types on their
//! right, how `filter add` and `filter expression` read them, what
//! `enable` checks of them, when they hold for an event, and how `show`
//! gives them back.

use super::measure::{self, asked, avatar, group_owned, notecard, object, script, vendor, ANIM};
use super::*;
use russel_core::dialogs::{Closing, TEXT_BOX};
use russel_core::events::Avatar;
use russel_core::perms;
use russel_core::txlog::Kind as TxKind;
use russel_protocol::names::Names;
use russel_protocol::session::Source;

/// What an error about the right side of `is` says.
const TAKES: &str = "`is` takes `null`, `empty` or a type written out, one of `Avatar`, `Object`, `System` and `Group`";

/// The ball of these tests.
fn ball() -> Uuid {
    Uuid::from_bytes([0xBA; 16])
}

/// The bot's own avatar.
fn russel() -> Avatar {
    Avatar {
        uuid: Uuid::from_bytes([0xB0; 16]),
        name: Some("Russel Bot".to_string()),
        display_name: None,
    }
}

/// The grid's own message.
fn grids(text: &str) -> Event {
    let source = Source::System {
        name: "Second Life".to_string(),
    };
    events::im(&message(source, text), &nobody, 1_700_000_000)
}

/// Jane Doe's message, her display name known to the bot.
fn janes_known(text: &str) -> Event {
    let source = Source::Avatar {
        id: jane(),
        name: "Jane Doe".to_string(),
    };
    let known = |id: Uuid| {
        (id == jane()).then(|| Names {
            legacy: "Jane Doe".to_string(),
            display: "JD".to_string(),
        })
    };
    events::im(&message(source, text), &known, 1_700_000_000)
}

/// The messages of every sort of sender: Jane Doe, an object of hers,
/// an object with no known owner, a group's object and the grid.
fn every_sender() -> Vec<(&'static str, Event)> {
    vec![
        ("Jane Doe", janes("hi")),
        ("her object", objects(Some(ball()), jane(), false)),
        ("an object with no known owner", objects(Some(ball()), Uuid::nil(), false)),
        ("a group's object", objects(Some(ball()), jane(), true)),
        ("the grid", grids("maintenance")),
    ]
}

/// A script in the ball asks to animate, the ball owned so.
fn balls(owner: perms::Owner) -> perms::Request {
    asked(object(ball(), owner), script(ball(), ANIM))
}

/// An owner the grid has not confirmed.
fn unconfirmed() -> perms::Owner {
    perms::Owner::Unconfirmed("Jane Doe".to_string())
}

impl Rig {
    /// Makes the handler `seen` for `event` with these tests, which
    /// writes to Jane Doe when it acts, and enables it.
    fn noticing(&mut self, event: &str, tests: &[&str]) {
        self.ok(&format!("seen event {event}"));
        self.ok("seen action im jane.doe seen");
        for test in tests {
            self.ok(&format!("seen filter add {test}"));
        }
        self.ok("seen enable");
    }

    /// Whether `seen` acted on this event.
    fn notices(&mut self, event: &Event) -> bool {
        self.fire(event);
        self.count() == 1
    }

    /// Whether `seen`, made for a `request` event, acted on this request.
    fn notices_request(&mut self, request: perms::Request) -> bool {
        let event = self.waits(request, &[]);
        self.notices(&event)
    }

    /// The handler `seen` for `event` with one test, which `enable`
    /// refuses: why.
    fn refuses_is(&mut self, event: &str, test: &str) -> String {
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
}

/// A rig with the enabled handler `seen` for `event` and these tests.
fn noticing(event: &str, tests: &[&str]) -> Rig {
    let mut rig = Rig::new();
    rig.noticing(event, tests);
    rig
}

// ------------------------------------------------- reading and showing

#[test]
fn is_takes_null_or_one_of_four_types() {
    let mut rig = Rig::new();
    rig.ok("greet event im");
    // Scenario "No such type" of "Type tests": a type is written as it
    // is named.
    for word in [
        "Robot", "avatar", "Sender", "string", "NULL", "Null", "absent", "Empty", "EMPTY", "none",
    ] {
        let reason = rig.err(&format!("greet filter add $ev.sender is {word}"));
        assert!(reason.contains(TAKES), "{word}: {reason}");
        assert!(reason.contains(&format!("`{word}`")), "{word}: {reason}");
        let reason = rig.err(&format!("greet filter add $ev.sender is not {word}"));
        assert!(reason.contains(TAKES), "{word}: {reason}");
    }
    // Scenario "A value after is" of "What a test with is may read".
    for value in ["$params.what", "$ev.sender", "$me"] {
        let reason = rig.err(&format!("greet filter add $ev.sender is {value}"));
        assert!(reason.contains(TAKES) && reason.contains("is a value"), "{value}: {reason}");
    }
    // A list is no value either.
    let reason = rig.err("greet filter add $ev.sender is $friends");
    assert!(reason.contains(TAKES), "{reason}");
    // Nothing was added.
    assert!(rig.handlers.list[0].filter.is_empty());
    for (test, number) in [
        ("$ev.sender is null", 1),
        ("$ev.sender is not null", 2),
        ("$ev.sender is Avatar", 3),
        ("$ev.sender is not Object", 4),
        ("$ev.sender is System", 5),
        ("$ev.sender.owner is Group", 6),
    ] {
        assert_eq!(
            rig.ok(&format!("greet filter add {test}")),
            format!("handler greet: test {number}: {test}")
        );
    }
}

#[test]
fn not_comes_after_is() {
    // Scenario "Not before is" of "What a test with is may read".
    let mut rig = Rig::new();
    rig.ok("greet event im");
    let reason = rig.err("greet filter add $ev.sender.owner not is null");
    assert!(reason.contains("`$ev.sender.owner is not null`"), "{reason}");
    let reason = rig.err("greet filter add $ev.sender not is Avatar");
    assert!(reason.contains("`$ev.sender is not Avatar`"), "{reason}");
    // And in an expression.
    let reason = rig.err("greet filter expression $ev.sender.owner not is null or $ev.text == hi");
    assert!(reason.contains("`$ev.sender.owner is not null`"), "{reason}");
    // `is` with the word `not` on its right, and nothing after it.
    let reason = rig.err("greet filter add $ev.sender is not");
    assert!(reason.contains(TAKES), "{reason}");
    let reason = rig.err("greet filter expression $ev.sender is not");
    assert!(reason.contains("ends too soon"), "{reason}");
    assert!(rig.handlers.list[0].filter.is_empty());
}

#[test]
fn an_operator_of_a_later_change_names_is() {
    // Scenario "Operator of a later change" of "Filter tests".
    let mut rig = Rig::new();
    rig.ok("greet event im");
    let reason = rig.err("greet filter add $ev.text matches \"h.*\"");
    for operator in ["`contains`", "`<`", "`is`", "`is not`"] {
        assert!(reason.contains(operator), "{operator}: {reason}");
    }
    let reason = rig.err("greet filter expression $ev.text matches h");
    for operator in ["`contains`", "`<`", "`is`", "`is not`"] {
        assert!(reason.contains(operator), "{operator}: {reason}");
    }
}

#[test]
fn an_expression_reads_a_test_of_four_words() {
    // Scenario "In an expression of four words" of "What a test with is
    // may read".
    let mut rig = Rig::new();
    rig.ok("greet event im");
    assert_eq!(
        rig.ok("greet filter expression $ev.sender is not Avatar and $ev.sender.owner is not null"),
        "handler greet: expression 1: $ev.sender is not Avatar and $ev.sender.owner is not null"
    );
    let filter = &rig.handlers.list[0].filter;
    assert_eq!(filter.len(), 1);
    let tests = filter[0].tests();
    assert_eq!(tests.len(), 2);
    assert_eq!(
        (tests[0].op, &tests[0].right),
        (FilterOp::IsNot, &Right::Is(Is::Type(Type::Avatar)))
    );
    assert_eq!((tests[1].op, &tests[1].right), (FilterOp::IsNot, &Right::Is(Is::Null)));
    // `is` alone, beside brackets and the other operators.
    assert_eq!(
        rig.ok("greet filter expression ( $ev.sender is Object or $ev.sender is null ) && $ev.text != hi"),
        "handler greet: expression 2: ( $ev.sender is Object or $ev.sender is null ) and $ev.text != hi"
    );
}

#[test]
fn a_test_shown_and_added_again_is_stored_the_same() {
    let mut rig = Rig::new();
    rig.ok("greet event request:script");
    let entries = [
        "filter add $ev.sender.person is null",
        "filter add $ev.sender.person is not null",
        "filter add $ev.sender is Object",
        "filter add $ev.sender.owner is not Group",
        "filter expression $ev.sender.person is null or $ev.sender.person not in $params.banned",
        "filter expression ( $ev.sender is not Avatar && $ev.sender.owner is not null ) || $ev.sender is System",
    ];
    for entry in entries {
        rig.ok(&format!("greet {entry}"));
    }
    let stored = rig.handlers.list[0].filter.clone();
    let shown = rig.ok("greet show");
    let lines: Vec<String> = shown
        .lines()
        .skip_while(|line| !line.starts_with("filter:"))
        .skip(1)
        .take_while(|line| line.starts_with("  "))
        .map(|line| line.trim_start().split_once(". ").unwrap().1.to_string())
        .collect();
    assert_eq!(lines.len(), entries.len(), "{shown}");
    assert_eq!(lines[0], "$ev.sender.person is null");
    assert_eq!(lines[3], "$ev.sender.owner is not Group");
    rig.ok("greet filter clear");
    for (line, entry) in lines.iter().zip(&stored) {
        let form = match entry {
            Entry::Test(_) => "add",
            Entry::Expression(_) => "expression",
        };
        rig.ok(&format!("greet filter {form} {line}"));
    }
    assert_eq!(rig.handlers.list[0].filter, stored);
}

// --------------------------------------------------- what enable checks

#[test]
fn null_stands_after_is_only() {
    // Scenario "Null after another operator" of "Null tests".
    let mut rig = Rig::new();
    for test in [
        "$ev.sender.owner == null",
        "$ev.sender.owner != null",
        "$ev.text == null",
        "$ev.text contains null",
        "$ev.sender.display_name not starts null",
    ] {
        let reason = rig.refuses_is("im", test);
        assert!(reason.contains("an absent value is tested with `is null`"), "{test}: {reason}");
        assert!(reason.contains("`null` stands after `is` and `is not` only"), "{test}: {reason}");
    }
    // In an expression too.
    rig.ok("seen delete");
    rig.set(&[
        "seen event im",
        "seen action im jane.doe seen",
        "seen filter expression $ev.text == hi or $ev.sender.owner == null",
    ]);
    let reason = rig.err("seen enable");
    assert!(
        reason.contains("`$ev.sender.owner == null`") && reason.contains("`is null`"),
        "{reason}"
    );
}

#[test]
fn a_type_has_to_be_one_the_value_can_be() {
    // Scenario "A type the value can never be" of "Type tests".
    let mut rig = Rig::new();
    let reason = rig.refuses_is("im", "$ev.sender is Group");
    assert!(reason.contains("`Group`"), "{reason}");
    assert!(
        reason.contains("`$ev.sender` is a `Sender`, which can be an `Avatar`, an `Object` or a `System`"),
        "{reason}"
    );
    let reason = rig.refuses_is("im", "$ev.text is Avatar");
    assert!(
        reason.contains("`$ev.text` is a `string`") && reason.contains("never an `Avatar`"),
        "{reason}"
    );
    let reason = rig.refuses_is("im", "$ev.sender is not Group");
    assert!(reason.contains("never a `Group`"), "{reason}");
    let reason = rig.refuses_is("im", "$ev.sender.owner is System");
    assert!(reason.contains("can be an `Avatar` or a `Group`"), "{reason}");
    let reason = rig.refuses_is("im", "$ev is Avatar");
    assert!(reason.contains("never an `Avatar`"), "{reason}");
    let reason = rig.refuses_is("im", "$me is Object");
    assert!(reason.contains("`$me` is an `Avatar`"), "{reason}");
    // What the value can be stands.
    for (event, test) in [
        ("im", "$ev.sender is Avatar"),
        ("im", "$ev.sender is not System"),
        ("im", "$ev.sender.owner is Group"),
        ("im", "$ev.sender.person is Avatar"),
        ("im", "$me is Avatar"),
        ("money:paid", "$ev.party is Group"),
        ("request", "$ev.sender is Object"),
    ] {
        let mut rig = noticing(event, &[test]);
        assert_eq!(rig.state("seen"), "enabled", "{test}");
    }
}

#[test]
fn a_value_the_event_has_narrowed_keeps_its_union() {
    // Scenario "A value the event has narrowed" of "Type tests".
    let mut rig = noticing("im:avatar", &["$ev.sender is Avatar"]);
    assert!(rig.notices(&janes("hi")));
    assert!(rig.notices(&johns("hi")));
    let mut rig = noticing("im:avatar", &["$ev.sender is Object"]);
    assert_eq!(rig.state("seen"), "enabled");
    assert!(!rig.notices(&janes("hi")));
    assert!(!rig.notices(&johns("hi")));
    // `is not` the same way round.
    let mut rig = noticing("im:object", &["$ev.sender is not Avatar"]);
    assert!(rig.notices(&objects(Some(ball()), jane(), false)));
    // A union it was narrowed from has no `Group`.
    let reason = Rig::new().refuses_is("im:avatar", "$ev.sender is Group");
    assert!(reason.contains("can be an `Avatar`, an `Object` or a `System`"), "{reason}");
}

#[test]
fn a_test_with_is_reads_a_field_the_event_has() {
    // Scenario "No such field" of "What a test with is may read".
    let mut rig = Rig::new();
    let reason = rig.refuses_is("im", "$ev.sender.colour is null");
    assert!(reason.contains("`colour`"), "{reason}");
    let reason = rig.refuses_is("im", "$ev.colour is not null");
    assert!(reason.contains("`colour`"), "{reason}");
    let reason = rig.refuses_is("im", "$params.what is null");
    assert!(reason.contains("`what`"), "{reason}");
    // Scenario "A value that is always there".
    let mut rig = noticing("im", &["$ev.text is null"]);
    assert_eq!(rig.state("seen"), "enabled");
    for (sender, event) in every_sender() {
        assert!(!rig.notices(&event), "{sender}");
    }
    // Scenario "A list the bot keeps".
    let mut rig = Rig::new();
    rig.ok("greet event im");
    for list in ["$friends", "$groups"] {
        let reason = rig.err(&format!("greet filter add {list} is not null"));
        assert!(reason.contains(&format!("`{list}`")), "{reason}");
    }
}

// ------------------------------------------------------ null tests hold

#[test]
fn no_avatar_behind_a_request() {
    // Scenario "No avatar behind it" of "Null tests".
    let mut rig = noticing("request:script", &["$ev.sender.person is null"]);
    assert!(rig.notices_request(balls(group_owned())));
    assert!(rig.notices_request(balls(unconfirmed())));
    assert!(!rig.notices_request(balls(measure::janes())));
    // And `is not null` the other way round.
    let mut rig = noticing("request:script", &["$ev.sender.person is not null"]);
    assert!(!rig.notices_request(balls(group_owned())));
    assert!(!rig.notices_request(balls(unconfirmed())));
    assert!(rig.notices_request(balls(measure::janes())));
}

#[test]
fn a_name_the_bot_knows() {
    // Scenario "A name the bot knows" of "Null tests".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet filter add $ev.sender.display_name.quick() is not null",
        "greet action im $ev.sender $ev.sender.display_name",
        "greet enable",
    ]);
    rig.fire(&janes_known("hi"));
    assert_eq!(rig.sent(), [pair("greet", "JD")]);
    assert_eq!(rig.log(), ["handler greet: acting on im:avatar"]);
    // Her name not known: the test does not hold, and nothing is given up.
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.log(), [] as [String; 0]);
}

#[test]
fn a_field_of_an_absent_value_is_null() {
    // Scenario "A field of an absent value" of "Null tests".
    let mut rig = noticing("im", &["$ev.sender.owner.quick().uuid is null"]);
    assert!(rig.notices(&janes("hi")));
    assert!(rig.notices(&grids("maintenance")));
    assert!(rig.notices(&objects(Some(ball()), Uuid::nil(), false)));
    assert!(!rig.notices(&objects(Some(ball()), jane(), false)));
    // A member a union is not.
    let mut rig = noticing("im", &["$ev.sender.Object is null"]);
    assert!(rig.notices(&janes("hi")));
    assert!(!rig.notices(&objects(Some(ball()), jane(), false)));
}

#[test]
fn an_empty_list_is_not_null() {
    // Scenario "An empty list is not null" of "Null tests".
    let mut rig = noticing("dialog", &["$ev.buttons is not null"]);
    rig.sight.dialogs.push(1);
    assert!(rig.notices(&dialog_of(&vendors(1, -7700, &[TEXT_BOX]))));
    rig.sight.dialogs.push(2);
    assert!(rig.notices(&dialog_of(&vendors(2, -7700, &["Yes"]))));
    let mut rig = noticing("dialog", &["$ev.buttons is null"]);
    rig.sight.dialogs.push(1);
    assert!(!rig.notices(&dialog_of(&vendors(1, -7700, &[TEXT_BOX]))));
}

#[test]
fn an_empty_text_is_not_null() {
    // Scenario "An empty text is not null" of "Null tests".
    let text_box = vendors(3, -7700, &[TEXT_BOX]);
    let mut rig = noticing("dialog_closed:answered", &["$ev.answer is not null"]);
    assert!(rig.notices(&closed(&text_box, Closing::Answered(String::new()), SentBy::Operator)));
    let mut rig = noticing("dialog_closed", &["$ev.answer is not null"]);
    assert!(!rig.notices(&closed(&text_box, Closing::Ignored, SentBy::Operator)));
    assert!(rig.notices(&closed(&text_box, Closing::Answered(String::new()), SentBy::Operator)));
    assert!(rig.notices(&closed(&text_box, Closing::Answered("Green".to_string()), SentBy::Operator)));
    // And `is null` holds for the ignored one only.
    let mut rig = noticing("dialog_closed", &["$ev.answer is null"]);
    assert!(rig.notices(&closed(&text_box, Closing::Ignored, SentBy::Operator)));
    assert!(!rig.notices(&closed(&text_box, Closing::Answered(String::new()), SentBy::Operator)));
}

#[test]
fn null_in_an_expression() {
    // Scenario "In an expression" of "Null tests".
    let mut rig = Rig::new();
    rig.set(&[
        "seen event request:inventory",
        "seen param banned type set<Avatar>",
        "seen param banned add \"John Roe\"",
        "seen action im jane.doe seen",
        "seen filter expression $ev.sender.person is null or $ev.sender.person not in $params.banned",
        "seen enable",
    ]);
    assert!(rig.notices_request(asked(vendor(group_owned()), notecard())));
    assert!(rig.notices_request(asked(avatar(measure::jane(), "Jane Doe"), notecard())));
    assert!(rig.notices_request(asked(vendor(measure::janes()), notecard())));
    assert!(!rig.notices_request(asked(avatar(measure::john(), "John Roe"), notecard())));
    assert!(!rig.notices_request(asked(vendor(measure::johns()), notecard())));
}

// ------------------------------------------------------ type tests hold

#[test]
fn which_sort_of_sender() {
    // Scenarios "Which sort of sender" and "Not that sort" of "Type
    // tests".
    let holds = |test: &str| {
        let mut rig = noticing("im", &[test]);
        every_sender()
            .into_iter()
            .filter_map(|(sender, event)| rig.notices(&event).then_some(sender))
            .collect::<Vec<_>>()
    };
    assert_eq!(holds("$ev.sender is Avatar"), ["Jane Doe"]);
    assert_eq!(
        holds("$ev.sender is not Avatar"),
        ["her object", "an object with no known owner", "a group's object", "the grid"]
    );
    assert_eq!(
        holds("$ev.sender is Object"),
        ["her object", "an object with no known owner", "a group's object"]
    );
    assert_eq!(holds("$ev.sender is System"), ["the grid"]);
    assert_eq!(
        holds("$ev.sender is not System"),
        ["Jane Doe", "her object", "an object with no known owner", "a group's object"]
    );
    // An object's owner: none for an avatar, the grid, and an object
    // whose owner is not known.
    assert_eq!(holds("$ev.sender.owner.quick() is Avatar"), ["her object"]);
    assert_eq!(holds("$ev.sender.owner.quick() is Group"), ["a group's object"]);
    assert_eq!(holds("$ev.sender.owner.quick() is not Group"), ["her object"]);
    // `is null` and `is not null` split every sender in two.
    assert_eq!(
        holds("$ev.sender.owner.quick() is null"),
        ["Jane Doe", "an object with no known owner", "the grid"]
    );
    assert_eq!(holds("$ev.sender.owner.quick() is not null"), ["her object", "a group's object"]);
}

#[test]
fn is_not_avatar_holds_where_kind_is_not_avatar() {
    for (sender, event) in every_sender() {
        let mut by_type = noticing("im", &["$ev.sender is not Avatar"]);
        let mut by_kind = noticing("im", &["$ev.sender.kind != avatar"]);
        assert_eq!(by_type.notices(&event), by_kind.notices(&event), "{sender}");
        let mut by_type = noticing("im", &["$ev.sender is Avatar"]);
        let mut by_kind = noticing("im", &["$ev.sender.kind == avatar"]);
        assert_eq!(by_type.notices(&event), by_kind.notices(&event), "{sender}");
    }
}

#[test]
fn who_was_paid() {
    // Scenario "Who was paid" of "Type tests".
    let mut rig = noticing("money:paid", &["$ev.party is Group"]);
    assert!(rig.notices(&money_of(&fee_to_builders(TxKind::Paid))));
    assert!(!rig.notices(&money_of(&paid_to_jane(TxKind::Paid, 25))));
    let mut rig = noticing("money:paid", &["$ev.party is not Group"]);
    assert!(!rig.notices(&money_of(&fee_to_builders(TxKind::Paid))));
    assert!(rig.notices(&money_of(&paid_to_jane(TxKind::Paid, 25))));
}

#[test]
fn the_owner_of_an_object() {
    // Scenarios "The owner of an object" and "Neither for an absent
    // value" of "Type tests".
    let mut rig = noticing("request:script", &["$ev.sender.owner is Group"]);
    assert!(rig.notices_request(balls(group_owned())));
    assert!(!rig.notices_request(balls(measure::janes())));
    assert!(!rig.notices_request(balls(unconfirmed())));
    for test in ["$ev.sender.owner is not Avatar", "$ev.sender.owner is Avatar"] {
        let mut rig = noticing("request:script", &[test]);
        assert!(!rig.notices_request(balls(unconfirmed())), "{test}");
    }
    let mut rig = noticing("request:script", &["$ev.sender.owner is not Avatar"]);
    assert!(rig.notices_request(balls(group_owned())));
    assert!(!rig.notices_request(balls(measure::janes())));
}

// ------------------------------------------------------------ the rest

#[test]
fn the_bots_own_avatar_is_null_before_the_first_login() {
    // Scenario "The bot's own avatar" of "What a test with is may read".
    let mut rig = noticing("im", &["$me is not null"]);
    assert!(!rig.notices(&janes("hi")));
    assert_eq!(rig.log(), [] as [String; 0]);
    rig.sight.me = Some(russel());
    assert!(rig.notices(&janes("hi")));
    let mut rig = noticing("im", &["$me is null"]);
    assert!(rig.notices(&janes("hi")));
    rig.sight.me = Some(russel());
    assert!(!rig.notices(&janes("hi")));
}

#[test]
fn a_pause_key_still_gives_the_firing_up() {
    // Scenario "A pause key" of "What a test with is may read".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im",
        "greet action im jane.doe seen",
        "greet pause key $ev.sender.person",
        "greet enable",
    ]);
    rig.fire(&objects(None, Uuid::nil(), false));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.log(), ["handler greet: gave up on im:object: `$ev.sender.person` is absent"]);
}

#[test]
fn not_in_lets_no_absent_value_through_and_is_null_does() {
    // Scenario "Not in and absent" of "A test on an absent value".
    let mut rig = Rig::new();
    rig.set(&[
        "seen event im",
        "seen param banned type set<Avatar>",
        "seen param banned add \"John Roe\"",
    ]);
    rig.noticing("im", &["$ev.sender.person not in $params.banned"]);
    let no_owner = objects(None, Uuid::nil(), false);
    assert!(!rig.notices(&no_owner));
    assert_eq!(rig.log(), [] as [String; 0]);
    assert!(rig.notices(&janes("hi")));
    rig.set(&[
        "seen disable",
        "seen filter clear",
        "seen filter expression $ev.sender.person is null or $ev.sender.person not in $params.banned",
        "seen enable",
    ]);
    assert!(rig.notices(&no_owner));
    assert!(rig.notices(&janes("hi")));
    assert!(!rig.notices(&johns("hi")));
}

// ------------------------------------------------------- empty tests

#[test]
fn a_text_box_has_no_buttons() {
    // Scenario "A text box" of "Empty tests".
    let mut rig = noticing("dialog", &["$ev.buttons is empty"]);
    rig.sight.dialogs.push(1);
    assert!(rig.notices(&dialog_of(&vendors(1, -7700, &[TEXT_BOX]))));
    rig.sight.dialogs.push(2);
    assert!(!rig.notices(&dialog_of(&vendors(2, -7700, &["Yes", "No"]))));
    let mut rig = noticing("dialog", &["$ev.buttons is not empty"]);
    rig.sight.dialogs.push(2);
    assert!(rig.notices(&dialog_of(&vendors(2, -7700, &["Yes", "No"]))));
    rig.sight.dialogs.push(3);
    assert!(!rig.notices(&dialog_of(&vendors(3, -7700, &[TEXT_BOX]))));
}

#[test]
fn nothing_granted() {
    // Scenario "Nothing granted": RLV grants nothing.
    let mut rig = noticing("request:script", &["$ev.granted is not empty"]);
    assert!(!rig.notices_request(balls(measure::janes())));
    let mut rig = noticing("request:script", &["$ev.granted is empty"]);
    assert!(rig.notices_request(balls(measure::janes())));
    assert!(rig.notices_request(balls(group_owned())));
}

#[test]
fn an_empty_answer_and_no_answer_at_all() {
    // Scenario "An empty answer".
    let text_box = vendors(3, -7700, &[TEXT_BOX]);
    let mut rig = noticing("dialog_closed:answered", &["$ev.answer is empty"]);
    assert!(rig.notices(&closed(&text_box, Closing::Answered(String::new()), SentBy::Operator)));
    assert!(!rig.notices(&closed(&text_box, Closing::Answered("hi".to_string()), SentBy::Operator)));
    // Scenario "No answer at all": neither holds for an ignored dialog,
    // and `is null` does.
    for test in ["$ev.answer is empty", "$ev.answer is not empty"] {
        let mut rig = noticing("dialog_closed", &[test]);
        assert!(!rig.notices(&closed(&text_box, Closing::Ignored, SentBy::Operator)), "{test}");
    }
    let mut rig = noticing("dialog_closed", &["$ev.answer is null"]);
    assert!(rig.notices(&closed(&text_box, Closing::Ignored, SentBy::Operator)));
}

#[test]
fn a_text_that_is_looked_up() {
    // Scenario "A text that is looked up": the test waits for the name.
    let mut rig = noticing("im:avatar", &["$ev.sender.display_name is not empty"]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    assert_eq!(rig.count(), 0);
    let names = Names {
        legacy: "Jane Doe".to_string(),
        display: "JD".to_string(),
    };
    rig.looked_up(Lookup::Names(jane()), Ok(events::Found::Names(names)));
    assert_eq!(rig.count(), 1);
    // A lookup that fails leaves it absent: the test does not hold.
    let mut rig = noticing("im:avatar", &["$ev.sender.display_name is not empty"]);
    rig.fire(&janes("hi"));
    rig.looked_up(Lookup::Names(jane()), Err("the grid did not say".to_string()));
    assert_eq!(rig.count(), 0);
}

/// A rig with the handler `help` for `im`, which writes to Jane Doe when
/// it acts, with the parameter `word` of the type `string` set to the
/// empty text and this test, enabled.
fn helping(test: &str) -> Rig {
    let mut rig = Rig::new();
    rig.set(&[
        "help event im",
        "help action im jane.doe seen",
        "help param word type string",
        "help param word set \"\"",
        &format!("help filter add {test}"),
        "help enable",
    ]);
    rig
}

#[test]
fn a_parameter_is_empty_while_it_is_set_so() {
    // Scenario "A parameter".
    let mut rig = helping("$params.word is empty");
    assert!(rig.notices(&janes("hi")));
    rig.ok("help param word set hi");
    assert!(!rig.notices(&janes("hi")));
}

#[test]
fn empty_in_an_expression_and_under_not() {
    // Scenario "Empty in an expression".
    let mut rig = Rig::new();
    rig.set(&[
        "seen event dialog",
        "seen action im jane.doe seen",
        "seen filter expression $ev.buttons is empty or $ev.buttons contains OK",
        "seen enable",
    ]);
    rig.sight.dialogs.extend([1, 2, 3]);
    assert!(rig.notices(&dialog_of(&vendors(1, -7700, &[TEXT_BOX]))));
    assert!(rig.notices(&dialog_of(&vendors(2, -7700, &["OK", "Cancel"]))));
    assert!(!rig.notices(&dialog_of(&vendors(3, -7700, &["Yes", "No"]))));
    // Scenario "Empty under not".
    let text_box = vendors(3, -7700, &[TEXT_BOX]);
    let mut rig = Rig::new();
    rig.set(&[
        "seen event dialog_closed",
        "seen action im jane.doe seen",
        "seen filter expression not ( $ev.answer is empty )",
        "seen enable",
    ]);
    assert!(rig.notices(&closed(&text_box, Closing::Answered("hi".to_string()), SentBy::Operator)));
    assert!(!rig.notices(&closed(&text_box, Closing::Answered(String::new()), SentBy::Operator)));
    assert!(!rig.notices(&closed(&text_box, Closing::Ignored, SentBy::Operator)));
}

#[test]
fn is_empty_and_the_empty_text_hold_for_the_same_messages() {
    let mut empty = noticing("im", &["$ev.text is empty"]);
    let mut written = noticing("im", &["$ev.text == \"\""]);
    for text in ["", "hi", " "] {
        assert_eq!(empty.notices(&janes(text)), written.notices(&janes(text)), "{text:?}");
    }
    assert!(empty.notices(&janes("")));
}

// ------------------------------------------- what an empty test may read

#[test]
fn is_empty_asks_about_a_text_or_a_list() {
    // Scenario "Neither a text nor a list".
    let mut rig = Rig::new();
    for (test, value, ty) in [
        ("$ev.sender is empty", "$ev.sender", "`Avatar`"),
        ("$ev.fee is empty", "$ev.fee", "`amount`"),
    ] {
        let reason = rig.refuses_is("request:group", test);
        assert!(reason.contains(&format!("`{value}`")) && reason.contains(ty), "{test}: {reason}");
        assert!(reason.contains("`is empty` asks about a text or a list"), "{test}: {reason}");
    }
    let reason = rig.refuses_is("im", "$ev.sender is not empty");
    assert!(reason.contains("`Sender`") && reason.contains("a text or a list"), "{reason}");
    // A `bool`, as `ready()` gives.
    let reason = rig.refuses_is("im", "$me.online is empty");
    assert!(reason.contains("`bool`"), "{reason}");
}

#[test]
fn a_parameter_there_is_none_of_is_no_text() {
    // Scenario "A parameter without a type".
    let mut rig = Rig::new();
    rig.set(&[
        "help event im",
        "help action im jane.doe seen",
        "help filter add $params.word is empty",
    ]);
    let reason = rig.err("help enable");
    assert!(
        reason.contains("`word`") && reason.contains("handler help param word type"),
        "{reason}"
    );
}

#[test]
fn empty_is_a_word_after_any_other_operator() {
    // Scenario "The word after another operator".
    let mut rig = noticing("im", &["$ev.text == empty"]);
    assert!(rig.notices(&janes("empty")));
    assert!(!rig.notices(&janes("")));
    // Scenario "A list compared with the word".
    let reason = rig.refuses_is("dialog", "$ev.buttons == empty");
    assert!(reason.contains("`$ev.buttons`") && reason.contains("`is empty`"), "{reason}");
}

#[test]
fn a_bare_name_of_a_set_is_no_value() {
    // The scenario "A list the operator made" that was: a bare word does
    // not read the parameter of its name.
    let mut rig = Rig::new();
    rig.set(&["tp event request:tp", "tp param trusted type set<Avatar>"]);
    let reason = rig.err("tp filter add trusted is empty");
    assert!(reason.contains("`trusted` is no value"), "{reason}");
    // Written as the parameter, it is taken.
    rig.ok("tp filter add $params.trusted is empty");
}

#[test]
fn not_comes_after_is_before_empty() {
    // Scenario "Not before is empty".
    let mut rig = Rig::new();
    rig.ok("menu event dialog");
    let reason = rig.err("menu filter add $ev.buttons not is empty");
    assert!(reason.contains("`$ev.buttons is not empty`"), "{reason}");
    let reason = rig.err("menu filter expression $ev.buttons not is empty");
    assert!(reason.contains("`$ev.buttons is not empty`"), "{reason}");
    assert!(rig.handlers.list[0].filter.is_empty());
}

#[test]
fn empty_is_shown_as_it_was_written() {
    let mut rig = Rig::new();
    rig.ok("menu event dialog");
    assert_eq!(
        rig.ok("menu filter add $ev.buttons is empty"),
        "handler menu: test 1: $ev.buttons is empty"
    );
    assert_eq!(
        rig.ok("menu filter add $ev.buttons is not empty"),
        "handler menu: test 2: $ev.buttons is not empty"
    );
    assert_eq!(
        rig.ok("menu filter expression not ( $ev.text is empty ) and $ev.buttons is not empty"),
        "handler menu: expression 3: not ( $ev.text is empty ) and $ev.buttons is not empty"
    );
    let shown = rig.ok("menu show");
    assert!(
        shown.contains("  1. $ev.buttons is empty\n  2. $ev.buttons is not empty\n"),
        "{shown}"
    );
}
