//! Expressions in a filter: tests joined with `and` and `or`, and
//! brackets. How `filter expression` reads them, what `enable` checks of
//! their tests, when they hold for an event, and how `show` gives them
//! back.

use super::measure::{asked, ball, builders, group_owned, invitation, janes, johns, object, other_ball, script, ANIM, CONTROLS};
use super::*;
use russel_core::perms;

/// A rig with the lists `balls` of the type `Object`, which holds the
/// ball, `trusted` of the type `Avatar`, which holds Jane Doe, `banned`
/// of the type `Avatar`, which holds John Roe, and `clubs` of the type
/// `Group`, which holds `Builders`.
fn listing() -> Rig {
    let mut rig = Rig::new();
    rig.list_ok("balls type Object");
    rig.list_ok(&format!("balls add {}", ball()));
    rig.list_ok("trusted type Avatar");
    rig.list_ok("trusted add \"Jane Doe\"");
    rig.list_ok("banned type Avatar");
    rig.list_ok("banned add \"John Roe\"");
    rig.list_ok("clubs type Group");
    rig.list_ok(&format!("clubs add {}", builders()));
    rig
}

/// The handler `scripts` for `request:script`, disabled, which accepts
/// the request.
fn scripts(rig: &mut Rig) {
    rig.ok("scripts event request:script");
    rig.ok("scripts action accept $ev");
}

/// The entries of a handler's filter, as `handler NAME show` gives them.
fn filter_of(rig: &mut Rig, name: &str) -> Vec<String> {
    let shown = rig.ok(&format!("{name} show"));
    let entries = shown
        .lines()
        .skip_while(|line| !line.starts_with("filter:"))
        .skip(1)
        .take_while(|line| line.starts_with("  "));
    entries
        .map(|line| line.trim_start().split_once(". ").unwrap().1.to_string())
        .collect()
}

impl Rig {
    /// Whether the handlers accept this request, RLV granting nothing.
    fn takes(&mut self, request: perms::Request) -> bool {
        let event = self.waits(request, &[]);
        self.fire(&event);
        !self.answered().is_empty()
    }
}

fn janes_ball(mask: i32) -> perms::Request {
    asked(object(ball(), janes()), script(ball(), mask))
}

fn johns_ball(mask: i32) -> perms::Request {
    asked(object(ball(), johns()), script(ball(), mask))
}

/// Another object of Jane Doe's, which is not in `balls`.
fn janes_other(mask: i32) -> perms::Request {
    asked(object(other_ball(), janes()), script(other_ball(), mask))
}

/// Another object of John Roe's, which is not in `balls`.
fn johns_other(mask: i32) -> perms::Request {
    asked(object(other_ball(), johns()), script(other_ball(), mask))
}

/// The ball, owned by a group.
fn groups_ball(mask: i32) -> perms::Request {
    asked(object(ball(), group_owned()), script(ball(), mask))
}

const OBJECT_OR_OWNER: &str = "$ev.sender in balls or $ev.sender.person in trusted";

// ------------------------------------------------------ the entries

#[test]
fn a_test_and_an_expression_are_entries_of_one_filter() {
    // Scenario "A test and an expression" of "Filter".
    let mut rig = listing();
    scripts(&mut rig);
    assert_eq!(
        rig.ok("scripts filter add $ev.kind == anim"),
        "handler scripts: test 1: $ev.kind == anim"
    );
    assert_eq!(
        rig.ok(&format!("scripts filter expression {OBJECT_OR_OWNER}")),
        format!("handler scripts: expression 2: {OBJECT_OR_OWNER}")
    );
    // As the README shows it.
    assert!(rig
        .ok("scripts show")
        .contains(&format!("filter:\n  1. $ev.kind == anim\n  2. {OBJECT_OR_OWNER}\n")));
    rig.ok("scripts enable");
    // An object in `balls`, whoever owns it; an object of Jane Doe's.
    assert!(rig.takes(johns_ball(ANIM)));
    assert!(rig.takes(janes_other(ANIM)));
    // Neither.
    assert!(!rig.takes(johns_other(ANIM)));
    // No request for controls.
    assert!(!rig.takes(johns_ball(CONTROLS)));
    assert!(!rig.takes(janes_other(CONTROLS)));
}

#[test]
fn an_expression_is_removed_by_its_number() {
    // Scenario "An expression removed by number" of "Filter".
    let mut rig = listing();
    scripts(&mut rig);
    rig.ok("scripts filter add $ev.kind == anim");
    rig.ok(&format!("scripts filter expression {OBJECT_OR_OWNER}"));
    assert_eq!(
        rig.ok("scripts filter remove 2"),
        format!("handler scripts: removed expression 2: {OBJECT_OR_OWNER}")
    );
    assert_eq!(filter_of(&mut rig, "scripts"), ["$ev.kind == anim"]);
    rig.ok("scripts enable");
    assert!(rig.takes(johns_other(ANIM)));
    assert!(!rig.takes(johns_other(CONTROLS)));
}

#[test]
fn entries_are_numbered_and_counted_as_tests_and_expressions() {
    let mut rig = listing();
    scripts(&mut rig);
    rig.ok(&format!("scripts filter expression {OBJECT_OR_OWNER}"));
    rig.ok("scripts filter add $ev.kind == anim");
    rig.ok("scripts filter expression $ev.sender in balls");
    // The number of an entry that is not there names both.
    let reason = rig.err("scripts filter remove 4");
    assert_eq!(
        reason,
        "`4` is not the number of a test or an expression: the handler `scripts` has 1 test and 2 expressions, \
         numbered from 1"
    );
    assert_eq!(
        rig.ok("scripts filter remove 2"),
        "handler scripts: removed test 2: $ev.kind == anim"
    );
    assert_eq!(rig.ok("scripts filter clear"), "handler scripts: removed 2 expressions");
    assert!(rig.ok("scripts show").contains("filter: none"));
    // A filter of tests alone is counted as before.
    rig.ok("scripts filter add $ev.kind == anim");
    rig.ok("scripts filter add $ev.kind != camera");
    rig.ok("scripts filter expression $ev.sender in balls");
    assert_eq!(rig.ok("scripts filter clear"), "handler scripts: removed 2 tests and 1 expression");
}

// --------------------------------------------- reading an expression

#[test]
fn this_object_or_its_owner_is_one_entry() {
    // Scenario "This object or its owner" of "Filter expressions".
    let mut rig = listing();
    scripts(&mut rig);
    rig.ok(&format!("scripts filter expression {OBJECT_OR_OWNER}"));
    assert_eq!(filter_of(&mut rig, "scripts"), [OBJECT_OR_OWNER]);
    rig.ok("scripts enable");
    assert!(rig.takes(johns_ball(ANIM)));
    assert!(rig.takes(janes_other(CONTROLS)));
    assert!(!rig.takes(johns_other(ANIM)));
}

#[test]
fn and_binds_before_or() {
    // Scenario "And before or" of "Filter expressions": an invitation
    // into `Builders`, which is in `clubs`, from John Roe, who is not
    // trusted, that costs L$250.
    let costly = || invitation("John Roe", Some(super::measure::john()), Some("Builders"), 250);
    let mut rig = listing();
    rig.ok("clubs event request:group");
    rig.ok("clubs action accept $ev");
    rig.ok("clubs filter expression $ev.fee == 0 and $ev.sender in trusted or $ev.group in clubs");
    rig.ok("clubs enable");
    assert!(rig.takes(costly()));
    // With brackets around the `or`.
    rig.ok("clubs disable");
    rig.ok("clubs filter clear");
    rig.ok("clubs filter expression $ev.fee == 0 and ( $ev.sender in trusted or $ev.group in clubs )");
    rig.ok("clubs enable");
    assert!(!rig.takes(costly()));
    // And for nothing at all, it does.
    assert!(rig.takes(invitation("John Roe", Some(super::measure::john()), Some("Builders"), 0)));
}

#[test]
fn the_other_spelling_is_read_as_the_words() {
    // Scenario "The other spelling" of "Filter expressions".
    let mut rig = listing();
    scripts(&mut rig);
    rig.ok("scripts filter expression $ev.sender in balls || $ev.sender.person in trusted");
    rig.ok("scripts filter expression $ev.kind == anim && $ev.sender in balls");
    rig.ok("other event request:script");
    rig.ok(&format!("other filter expression {OBJECT_OR_OWNER}"));
    rig.ok("other filter expression $ev.kind == anim and $ev.sender in balls");
    let shown = filter_of(&mut rig, "scripts");
    assert_eq!(shown, filter_of(&mut rig, "other"));
    assert_eq!(shown, [OBJECT_OR_OWNER, "$ev.kind == anim and $ev.sender in balls"]);
    // As they are kept, not only as they are shown.
    let kept = |rig: &Rig, name: &str| {
        let handler = rig.handlers.list.iter().find(|handler| handler.name == name).unwrap();
        handler.filter.clone()
    };
    assert_eq!(kept(&rig, "scripts"), kept(&rig, "other"));
}

#[test]
fn a_word_after_an_operator_is_a_value() {
    // Scenario "A word that is a value" of "Filter expressions".
    let mut rig = greeting_with(&["greet filter expression $ev.text == or or $ev.text == and"]);
    assert_eq!(filter_of(&mut rig, "greet"), ["$ev.text == or or $ev.text == and"]);
    for text in ["or", "and"] {
        rig.fire(&im_of(super::measure::john(), "John Roe", text));
        rig.carry_out();
        assert_eq!(rig.sent(), [pair("greet", "hello")], "{text}");
    }
    rig.fire(&im_of(super::measure::john(), "John Roe", "hello"));
    rig.carry_out();
    assert!(rig.sent().is_empty());
}

#[test]
fn what_does_not_read_as_an_expression_is_refused_and_changes_nothing() {
    let mut rig = listing();
    scripts(&mut rig);
    let refused = |rig: &mut Rig, words: &str| {
        let reason = rig.err(&format!("scripts filter expression {words}"));
        assert!(rig.ok("scripts show").contains("filter: none"), "{words}");
        reason
    };
    // Scenario "A bracket that is not closed".
    let reason = refused(&mut rig, &format!("( {OBJECT_OR_OWNER}"));
    assert!(reason.contains("a `)` is missing"), "{reason}");
    // And one that closes nothing.
    let reason = refused(&mut rig, &format!("{OBJECT_OR_OWNER} )"));
    assert!(reason.contains("`)` closes no `(`"), "{reason}");
    // Scenario "Two tests with nothing between".
    let reason = refused(&mut rig, "$ev.sender in balls $ev.sender.person in trusted");
    assert!(reason.contains("`$ev.sender.person`"), "{reason}");
    assert!(reason.contains("`and` or `or` is expected"), "{reason}");
    // And inside brackets.
    let reason = refused(&mut rig, "( $ev.sender in balls $ev.sender.person in trusted )");
    assert!(
        reason.contains("`$ev.sender.person`") && reason.contains("`and`, `or` or `)` is expected"),
        "{reason}"
    );
    // Scenario "A bracket inside a word".
    let reason = refused(&mut rig, "($ev.sender in balls)");
    assert!(reason.contains("`($ev.sender`"), "{reason}");
    assert!(reason.contains("a bracket is a word of its own"), "{reason}");
    let reason = refused(&mut rig, "( $ev.sender in balls)");
    assert!(
        reason.contains("`balls)`") && reason.contains("a bracket is a word of its own"),
        "{reason}"
    );
    // Scenario "Nothing in the brackets".
    for words in ["( )", ""] {
        let reason = refused(&mut rig, words);
        assert!(reason.contains("a test is expected"), "{words}: {reason}");
    }
    // A joining word where a test is to be, and a test cut short.
    let reason = refused(&mut rig, "or $ev.sender in balls");
    assert!(reason.contains("a test is expected where `or` stands"), "{reason}");
    let reason = refused(&mut rig, "$ev.sender in balls and");
    assert!(reason.contains("a test is expected at the end"), "{reason}");
    let reason = refused(&mut rig, "$ev.sender in");
    assert!(reason.contains("ends too soon"), "{reason}");
    // A test as `filter add` refuses it.
    let reason = refused(&mut rig, "$ev.sender matches balls or $ev.sender in balls");
    assert!(
        reason.contains("`matches` is no operator") && reason.contains(FilterOp::NAMES),
        "{reason}"
    );
    let reason = refused(&mut rig, "balls in balls or $ev.sender in balls");
    assert!(reason.contains("is no value"), "{reason}");
    let reason = refused(&mut rig, "$ev.sender in \"no list\"");
    assert!(reason.contains("is no list"), "{reason}");
    let reason = refused(&mut rig, "$ev.text contains \"\" or $ev.sender in balls");
    assert!(reason.contains("every text contains the empty text"), "{reason}");
    // Scenario "No not" of "When an expression holds".
    let reason = refused(&mut rig, "not ( $ev.sender in banned )");
    assert!(
        reason.contains("`not`") && reason.contains("every operator has a form of its own"),
        "{reason}"
    );
    let reason = refused(&mut rig, "$ev.sender in balls or not $ev.sender.person in banned");
    assert!(
        reason.contains("`not`") && reason.contains("every operator has a form of its own"),
        "{reason}"
    );
}

#[test]
fn the_negative_operators_stand_in_an_expression() {
    // `not in` and `not contains` are the operators of their tests.
    let mut rig = listing();
    scripts(&mut rig);
    let expression = "$ev.sender.person not in banned and $ev.permissions not contains controls or $ev.sender in balls";
    assert_eq!(
        rig.ok(&format!("scripts filter expression {expression}")),
        format!("handler scripts: expression 1: {expression}")
    );
    rig.ok("scripts enable");
    // Jane Doe's object, animations: not banned, no controls.
    assert!(rig.takes(janes_other(ANIM)));
    // Jane Doe's object, controls: only `balls` lets it in.
    assert!(!rig.takes(janes_other(CONTROLS)));
    assert!(rig.takes(janes_ball(CONTROLS)));
    // John Roe is banned, but his ball is in `balls`.
    assert!(!rig.takes(johns_other(ANIM)));
    assert!(rig.takes(johns_ball(ANIM)));
}

#[test]
fn an_expression_of_one_test_is_kept_as_an_expression() {
    let mut rig = listing();
    scripts(&mut rig);
    assert_eq!(
        rig.ok("scripts filter expression $ev.sender in balls"),
        "handler scripts: expression 1: $ev.sender in balls"
    );
    assert_eq!(
        rig.ok("scripts filter expression ( $ev.kind == anim )"),
        "handler scripts: expression 2: ( $ev.kind == anim )"
    );
    let handler = rig.handlers.list.iter().find(|handler| handler.name == "scripts").unwrap();
    assert!(matches!(&handler.filter[0], Entry::Expression(Expr::Test(_))));
    assert!(matches!(&handler.filter[1], Entry::Expression(Expr::Bracket(_))));
    assert_eq!(
        rig.ok("scripts filter remove 1"),
        "handler scripts: removed expression 1: $ev.sender in balls"
    );
}

#[test]
fn an_expression_is_refused_for_an_enabled_handler() {
    // Scenario "An expression for an enabled handler" of "Changing a
    // handler".
    let mut rig = listing();
    scripts(&mut rig);
    rig.ok("scripts filter add $ev.kind == anim");
    rig.ok("scripts enable");
    let reason = rig.err(&format!("scripts filter expression {OBJECT_OR_OWNER}"));
    assert!(reason.contains("`handler scripts disable`"), "{reason}");
    assert_eq!(filter_of(&mut rig, "scripts"), ["$ev.kind == anim"]);
    // Nor is one read before the handler is found to be enabled.
    let reason = rig.err("scripts filter expression ( broken");
    assert!(reason.contains("disable"), "{reason}");
}

// ----------------------------------------- the tests of an expression

#[test]
fn enable_checks_every_test_of_an_expression() {
    // Scenario "A field the event does not have" of "The tests of an
    // expression".
    let mut rig = listing();
    scripts(&mut rig);
    rig.ok("scripts filter expression $ev.sender in balls or $ev.price == 0");
    let reason = rig.err("scripts enable");
    assert!(reason.contains("price"), "{reason}");
    assert!(reason.starts_with("expression 1 of `scripts`: `$ev.price == 0`: "), "{reason}");
    assert_eq!(rig.state("scripts"), "disabled");
    // Scenario "A list that does not exist".
    rig.ok("scripts filter clear");
    rig.ok("scripts filter expression $ev.sender in boxes or $ev.sender.person in trusted");
    let reason = rig.err("scripts enable");
    assert!(reason.contains("`boxes`"), "{reason}");
    // A type that does not fit, deep in brackets.
    rig.ok("scripts filter clear");
    rig.ok("scripts filter expression ( $ev.sender in balls or ( $ev.sender in trusted ) )");
    let reason = rig.err("scripts enable");
    assert!(
        reason.contains("`$ev.sender in trusted`") && reason.contains("`Avatar`"),
        "{reason}"
    );
    // The number is the entry's.
    rig.ok("scripts filter clear");
    rig.ok("scripts filter add $ev.kind == anim");
    rig.ok("scripts filter expression $ev.sender in balls or $ev.price == 0");
    assert!(rig.err("scripts enable").starts_with("expression 2 of `scripts`"));
}

#[test]
fn a_list_an_expression_names_is_kept_while_the_handler_is_enabled() {
    // Scenario "A list an expression names" of "The tests of an
    // expression".
    let mut rig = listing();
    scripts(&mut rig);
    rig.ok(&format!("scripts filter expression {OBJECT_OR_OWNER}"));
    rig.ok("scripts enable");
    for line in ["balls delete", "trusted delete"] {
        let reason = rig.list_err(line);
        assert!(
            reason.contains("`scripts`") && reason.contains("`handler scripts disable`"),
            "{line}: {reason}"
        );
    }
    rig.ok("scripts disable");
    rig.list_ok("balls delete");
}

#[test]
fn an_expression_is_no_value() {
    // A pause key and a command of an action refuse the words of an
    // expression as they refuse any word that is no value.
    let mut rig = Rig::new();
    scripts(&mut rig);
    for line in [
        "scripts pause key $ev.sender or $ev.sender.person",
        "scripts pause key ( $ev.sender )",
        "scripts pause key $ev.sender && $ev.kind",
    ] {
        assert!(rig.err(line).contains("is no value"), "{line}");
    }
    for line in [
        "scripts action accept ( $ev )",
        "scripts action accept $ev or $ev",
        "scripts action decline $ev && $ev",
    ] {
        assert!(rig.err(line).contains("takes the request, `$ev`, and nothing else"), "{line}");
    }
}

// -------------------------------------------- when an expression holds

#[test]
fn the_other_branch_holds_where_a_value_is_absent() {
    // Scenario "The other branch" of "When an expression holds".
    let mut rig = listing();
    scripts(&mut rig);
    rig.ok(&format!("scripts filter expression {OBJECT_OR_OWNER}"));
    rig.ok("scripts enable");
    assert!(rig.takes(groups_ball(ANIM)));
    // The same object outside `balls` has no branch that holds.
    rig.list_ok(&format!("balls remove {}", ball()));
    assert!(!rig.takes(groups_ball(ANIM)));
}

#[test]
fn absent_on_every_branch_does_not_hold() {
    // Scenario "Absent on every branch" of "When an expression holds".
    let mut rig = listing();
    scripts(&mut rig);
    rig.ok("scripts filter expression $ev.sender.person in trusted or $ev.sender.person not in banned");
    rig.ok("scripts enable");
    assert!(!rig.takes(groups_ball(ANIM)));
    // An avatar's object takes one branch or the other.
    assert!(rig.takes(janes_other(ANIM)));
    assert!(!rig.takes(johns_other(ANIM)));
    // And `and` over it holds no more than its tests do.
    rig.ok("scripts disable");
    rig.ok("scripts filter clear");
    rig.ok("scripts filter expression $ev.sender in balls and $ev.sender.person not in banned");
    rig.ok("scripts enable");
    assert!(!rig.takes(groups_ball(ANIM)));
    assert!(rig.takes(janes_ball(ANIM)));
}

#[test]
fn a_list_the_bot_does_not_know_leaves_the_other_branch() {
    // As the scenario "A list the bot does not know" of "When an
    // expression holds" has it, with `$friends` while there is no
    // session: read with `quick()`, it is not waited for.
    let mut rig = listing();
    rig.sight.friends = None;
    rig.ok("tp event request:tp");
    rig.ok("tp action accept $ev");
    rig.ok("tp filter expression $ev.sender in $friends.quick() or $ev.sender in trusted");
    rig.ok("tp enable");
    let offer = |id, name: &str| asked(super::measure::avatar(id, name), super::measure::tp());
    assert!(rig.takes(offer(super::measure::jane(), "Jane Doe")));
    assert!(!rig.takes(offer(super::measure::john(), "John Roe")));
}

#[test]
fn an_event_an_expression_turns_away_is_not_logged() {
    let mut rig = listing();
    scripts(&mut rig);
    rig.ok(&format!("scripts filter expression {OBJECT_OR_OWNER}"));
    rig.ok("scripts enable");
    rig.log();
    assert!(!rig.takes(johns_other(ANIM)));
    rig.carry_out();
    assert!(rig.log().is_empty());
}

// ----------------------------------------------------------- show

#[test]
fn an_expression_is_shown_with_the_words_and_its_brackets() {
    // Scenario "An expression as it is shown" of "Showing handlers".
    let mut rig = listing();
    scripts(&mut rig);
    rig.ok("scripts filter expression ( $ev.sender in balls || $ev.sender.person in trusted ) && $ev.text != \"\"");
    let shown = "( $ev.sender in balls or $ev.sender.person in trusted ) and $ev.text != \"\"";
    assert_eq!(filter_of(&mut rig, "scripts"), [shown]);
    assert!(rig.ok("scripts show").contains(&format!("filter:\n  1. {shown}\n")));
}

#[test]
fn an_expression_read_back_from_show_is_stored_the_same() {
    let mut rig = listing();
    scripts(&mut rig);
    let written = [
        "( $ev.sender in balls || $ev.sender.person in trusted ) && $ev.permissions not contains controls",
        "$ev.kind == anim and ( ( $ev.sender in balls ) or $ev.sender.person not in banned and $ev.sender.owner.kind == group )",
        "$ev.sender.name == \"Dance Ball\" or $ev.sender.name contains or",
        "$ev.sender.name == ( or $ev.sender.name == )",
        "$ev.sender.name != \"\" && ( $ev.permissions contains anim || $ev.granted contains attach )",
    ];
    for words in written {
        rig.ok(&format!("scripts filter expression {words}"));
    }
    let shown = filter_of(&mut rig, "scripts");
    rig.ok("again event request:script");
    for entry in &shown {
        rig.ok(&format!("again filter expression {entry}"));
    }
    assert_eq!(filter_of(&mut rig, "again"), shown);
    let kept = |rig: &Rig, name: &str| {
        let handler = rig.handlers.list.iter().find(|handler| handler.name == name).unwrap();
        handler.filter.clone()
    };
    assert_eq!(kept(&rig, "scripts"), kept(&rig, "again"));
}
