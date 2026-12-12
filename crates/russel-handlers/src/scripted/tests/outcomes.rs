//! The three outcomes of a test: it holds, it does not hold, or it is not
//! decided. What each operator gives, row by row of the table in
//! `design.md` of `add-not-and-empty-tests`, read where the filter reads
//! it.

use super::measure::{asked, ball, group_owned, janes, johns, object, script, ANIM, ATTACH};
use super::*;
use russel_core::perms;

/// Every operator that `decided` reads: all but `in`, `not in`, `is` and
/// `is not`.
fn compared() -> Vec<FilterOp> {
    let read_elsewhere = [FilterOp::In, FilterOp::NotIn, FilterOp::Is, FilterOp::IsNot];
    FilterOp::ALL.into_iter().filter(|op| !read_elsewhere.contains(op)).collect()
}

fn text(text: &str) -> Value {
    Value::Text(text.to_string())
}

impl Rig {
    /// Makes the handler `seen` for `event` with the one entry
    /// `expression`, which writes to Jane Doe when it acts, and enables
    /// it.
    fn judging(&mut self, event: &str, expression: &str) {
        // Made again, keeping its parameters.
        if self.handlers.exists("seen") {
            self.set(&["seen disable", "seen filter clear"]);
        }
        self.ok(&format!("seen event {event}"));
        self.ok("seen action im jane.doe seen");
        self.ok(&format!("seen filter expression {expression}"));
        self.ok("seen enable");
    }

    /// What the entry of `seen` comes to for `event`, asked whether it
    /// holds and whether it does not: each question gets the outcome.
    fn outcome(&mut self, event: &Event) -> Option<bool> {
        let index = self.handlers.find("seen").unwrap();
        let handler = &self.handlers.list[index];
        let values = Handlers::values(event.record(), Outcomes::default(), &self.sight);
        let read =
            |holds: bool| match self
                .handlers
                .entry_holds(self.handlers.scope_of(handler), &handler.checks[0], holds, &values, &self.sight)
            {
                Got::Is(outcome) => outcome,
                other => panic!("`{}` came to {other:?}", handler.filter[0]),
            };
        let (holds, fails) = (read(true), read(false));
        assert_eq!(
            holds, fails,
            "`{}`: asked whether it holds and whether it does not",
            handler.filter[0]
        );
        fails
    }

    /// The same for this request, which waits.
    fn outcome_of(&mut self, request: perms::Request) -> Option<bool> {
        let event = self.waits(request, &[]);
        self.outcome(&event)
    }
}

// ------------------------------------------------- what decided gives

#[test]
fn every_operator_on_an_absent_side_is_not_decided() {
    for op in compared() {
        assert_eq!(decided(op, &Value::Absent, &text("hi")), None, "{op:?}");
        assert_eq!(decided(op, &text("hi"), &Value::Absent), None, "{op:?}");
        assert_eq!(decided(op, &Value::Absent, &Value::Absent), None, "{op:?}");
    }
    for op in [FilterOp::Lt, FilterOp::Le, FilterOp::Gt, FilterOp::Ge, FilterOp::Eq, FilterOp::Ne] {
        assert_eq!(decided(op, &Value::Int(1), &Value::Absent), None, "{op:?}");
    }
    // A list of values against an absent value.
    let list = Value::List(vec![text("a")]);
    assert_eq!(decided(FilterOp::Contains, &list, &Value::Absent), None);
    assert_eq!(decided(FilterOp::NotContains, &list, &Value::Absent), None);
}

#[test]
fn each_operator_and_its_negative_form_are_decided_the_other_way() {
    let pairs = [
        (FilterOp::Eq, FilterOp::Ne),
        (FilterOp::Contains, FilterOp::NotContains),
        (FilterOp::Starts, FilterOp::NotStarts),
        (FilterOp::Ends, FilterOp::NotEnds),
    ];
    for (left, right) in [("hello", "hel"), ("hello", "llo"), ("hello", "x"), ("hello", "hello")] {
        for (positive, negative) in pairs {
            let yes = decided(positive, &text(left), &text(right));
            assert!(yes.is_some(), "{positive:?} {left} {right}");
            assert_eq!(decided(negative, &text(left), &text(right)), yes.map(|yes| !yes), "{negative:?}");
        }
    }
    assert_eq!(decided(FilterOp::Lt, &Value::Int(1), &Value::Int(2)), Some(true));
    assert_eq!(decided(FilterOp::Ge, &Value::Int(1), &Value::Int(2)), Some(false));
    assert_eq!(decided(FilterOp::Le, &Value::Int(2), &Value::Int(2)), Some(true));
    assert_eq!(decided(FilterOp::Gt, &Value::Int(2), &Value::Int(2)), Some(false));
}

#[test]
fn a_float_that_is_no_number_has_no_place_in_the_order() {
    let nan = Value::Float(f32::NAN);
    let one = Value::Float(1.0);
    for op in [FilterOp::Lt, FilterOp::Le, FilterOp::Gt, FilterOp::Ge] {
        assert_eq!(decided(op, &nan, &one), None, "{op:?}");
        assert_eq!(decided(op, &one, &nan), None, "{op:?}");
    }
    // It equals nothing, which is decided: `!=` holds for it.
    assert_eq!(decided(FilterOp::Eq, &nan, &one), Some(false));
    assert_eq!(decided(FilterOp::Ne, &nan, &one), Some(true));
    assert_eq!(decided(FilterOp::Ne, &nan, &nan), Some(true));
}

#[test]
fn an_empty_text_on_the_right_is_not_decided() {
    for op in [
        FilterOp::Contains,
        FilterOp::NotContains,
        FilterOp::Starts,
        FilterOp::NotStarts,
        FilterOp::Ends,
        FilterOp::NotEnds,
    ] {
        assert_eq!(decided(op, &text("hello"), &text("")), None, "{op:?}");
    }
    // `==` with the empty text is decided.
    assert_eq!(decided(FilterOp::Eq, &text(""), &text("")), Some(true));
    assert_eq!(decided(FilterOp::Ne, &text("hi"), &text("")), Some(true));
}

#[test]
fn contains_on_a_list_of_values_is_decided_by_among() {
    let list = Value::List(vec![text("Yes"), text("No")]);
    assert_eq!(decided(FilterOp::Contains, &list, &text("Yes")), Some(true));
    assert_eq!(decided(FilterOp::NotContains, &list, &text("Yes")), Some(false));
    assert_eq!(decided(FilterOp::Contains, &list, &text("OK")), Some(false));
    assert_eq!(decided(FilterOp::NotContains, &list, &text("OK")), Some(true));
    // A list that holds nothing contains nothing, and that is decided.
    let empty = Value::List(Vec::new());
    assert_eq!(decided(FilterOp::Contains, &empty, &text("OK")), Some(false));
    assert_eq!(decided(FilterOp::NotContains, &empty, &text("OK")), Some(true));
}

// --------------------------------------------------- what is gives

#[test]
fn null_is_always_decided() {
    assert_eq!(Is::Null.holds(true, &Value::Absent), Some(true));
    assert_eq!(Is::Null.holds(false, &Value::Absent), Some(false));
    assert_eq!(Is::Null.holds(true, &text("")), Some(false));
    assert_eq!(Is::Null.holds(false, &text("")), Some(true));
}

#[test]
fn a_type_is_not_decided_for_an_absent_value() {
    assert_eq!(Is::Type(Type::Avatar).holds(true, &Value::Absent), None);
    assert_eq!(Is::Type(Type::Avatar).holds(false, &Value::Absent), None);
}

#[test]
fn a_type_is_decided_for_a_record() {
    let mut rig = Rig::new();
    rig.judging("im", "$ev.sender is Avatar");
    assert_eq!(rig.outcome(&events::testing::janes("hi")), Some(true));
    rig.judging("im", "$ev.sender is not Avatar");
    assert_eq!(rig.outcome(&events::testing::janes("hi")), Some(false));
}

// ------------------------------------------------ membership tests

/// A rig with the handler `seen`, whose parameter `banned` of the type
/// `set<Avatar>` holds John Roe, and `dangerous` of the type
/// `set<RequestKind>` holds `attach`.
fn listing() -> Rig {
    let mut rig = Rig::new();
    rig.set(&[
        "seen event request:script",
        "seen param banned type set<Avatar>",
        "seen param banned add \"John Roe\"",
        "seen param dangerous type set<RequestKind>",
        "seen param dangerous add attach",
    ]);
    rig
}

fn balls(owner: perms::Owner, mask: i32) -> perms::Request {
    asked(object(ball(), owner), script(ball(), mask))
}

#[test]
fn one_value_in_a_list_holds_does_not_or_is_not_decided() {
    // Scenario "Each of the three" of "The three outcomes of a test".
    let mut rig = listing();
    rig.judging("request:script", "$ev.sender.person in $params.banned");
    assert_eq!(rig.outcome_of(balls(johns(), ANIM)), Some(true));
    assert_eq!(rig.outcome_of(balls(janes(), ANIM)), Some(false));
    assert_eq!(rig.outcome_of(balls(group_owned(), ANIM)), None);
    rig.judging("request:script", "$ev.sender.person not in $params.banned");
    assert_eq!(rig.outcome_of(balls(johns(), ANIM)), Some(false));
    assert_eq!(rig.outcome_of(balls(janes(), ANIM)), Some(true));
    assert_eq!(rig.outcome_of(balls(group_owned(), ANIM)), None);
}

#[test]
fn neither_form_holds_and_both_are_decided() {
    // Scenario "Neither form holds, and both are decided".
    let mut rig = listing();
    rig.judging("request:script", "$ev.permissions in $params.dangerous");
    assert_eq!(rig.outcome_of(balls(janes(), ANIM | ATTACH)), Some(false));
    assert_eq!(rig.outcome_of(balls(janes(), ATTACH)), Some(true));
    assert_eq!(rig.outcome_of(balls(janes(), ANIM)), Some(false));
    rig.judging("request:script", "$ev.permissions not in $params.dangerous");
    assert_eq!(rig.outcome_of(balls(janes(), ANIM | ATTACH)), Some(false));
    assert_eq!(rig.outcome_of(balls(janes(), ATTACH)), Some(false));
    assert_eq!(rig.outcome_of(balls(janes(), ANIM)), Some(true));
}

#[test]
fn a_list_the_bot_does_not_know_is_not_decided() {
    let mut rig = Rig::new();
    rig.judging("im", "$ev.sender.person in $friends.quick()");
    assert_eq!(rig.outcome(&events::testing::janes("hi")), None);
    rig.judging("im", "$ev.sender.person not in $friends.quick()");
    assert_eq!(rig.outcome(&events::testing::janes("hi")), None);
    // Once it knows it, it is decided.
    rig.sight.friends = Some(Vec::new());
    assert_eq!(rig.outcome(&events::testing::janes("hi")), Some(true));
}

#[test]
fn an_absent_value_in_a_list_the_bot_keeps_is_not_decided() {
    let mut rig = Rig::new();
    rig.sight.friends = Some(Vec::new());
    rig.judging("request:script", "$ev.sender.person not in $friends");
    assert_eq!(rig.outcome_of(balls(group_owned(), ANIM)), None);
    assert_eq!(rig.outcome_of(balls(janes(), ANIM)), Some(true));
}
