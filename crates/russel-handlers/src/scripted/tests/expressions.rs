//! Expressions in a filter: tests joined with `and` and `or`, and
//! brackets. How `filter expression` reads them, what `enable` checks of
//! their tests, when they hold for an event, and how `show` gives them
//! back.

use super::measure::{asked, ball, builders, group_owned, invitation, janes, johns, object, other_ball, script, ANIM, ATTACH, CONTROLS};
use super::*;
use russel_core::perms;

/// A rig with the globals `balls` of the type `set<Object>`, which holds
/// the ball, `trusted` of the type `set<Avatar>`, which holds Jane Doe,
/// `banned` of the type `set<Avatar>`, which holds John Roe, and `clubs`
/// of the type `set<Group>`, which holds `Builders`: several handlers
/// read them.
fn listing() -> Rig {
    let mut rig = Rig::new();
    rig.global_ok("balls type set<Object>");
    rig.global_ok(&format!("balls add {}", ball()));
    rig.global_ok("trusted type set<Avatar>");
    rig.global_ok("trusted add \"Jane Doe\"");
    rig.global_ok("banned type set<Avatar>");
    rig.global_ok("banned add \"John Roe\"");
    rig.global_ok("clubs type set<Group>");
    rig.global_ok(&format!("clubs add {}", builders()));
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

const OBJECT_OR_OWNER: &str = "$ev.sender in $globals.balls or $ev.sender.person in $globals.trusted";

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
    rig.ok("scripts filter expression $ev.sender in $globals.balls");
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
    rig.ok("scripts filter expression $ev.sender in $globals.balls");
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
    rig.ok("clubs filter expression $ev.fee == 0 and $ev.sender in $globals.trusted or $ev.group in $globals.clubs");
    rig.ok("clubs enable");
    assert!(rig.takes(costly()));
    // With brackets around the `or`.
    rig.ok("clubs disable");
    rig.ok("clubs filter clear");
    rig.ok("clubs filter expression $ev.fee == 0 and ( $ev.sender in $globals.trusted or $ev.group in $globals.clubs )");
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
    rig.ok("scripts filter expression $ev.sender in $globals.balls || $ev.sender.person in $globals.trusted");
    rig.ok("scripts filter expression $ev.kind == anim && $ev.sender in $globals.balls");
    rig.ok("other event request:script");
    rig.ok(&format!("other filter expression {OBJECT_OR_OWNER}"));
    rig.ok("other filter expression $ev.kind == anim and $ev.sender in $globals.balls");
    let shown = filter_of(&mut rig, "scripts");
    assert_eq!(shown, filter_of(&mut rig, "other"));
    assert_eq!(shown, [OBJECT_OR_OWNER, "$ev.kind == anim and $ev.sender in $globals.balls"]);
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
    let reason = refused(&mut rig, "$ev.sender in $globals.balls $ev.sender.person in $globals.trusted");
    assert!(reason.contains("`$ev.sender.person`"), "{reason}");
    assert!(reason.contains("`and` or `or` is expected"), "{reason}");
    // And inside brackets.
    let reason = refused(&mut rig, "( $ev.sender in $globals.balls $ev.sender.person in $globals.trusted )");
    assert!(
        reason.contains("`$ev.sender.person`") && reason.contains("`and`, `or` or `)` is expected"),
        "{reason}"
    );
    // Scenario "A bracket inside a word".
    let reason = refused(&mut rig, "($ev.sender in $globals.balls)");
    assert!(reason.contains("`($ev.sender`"), "{reason}");
    assert!(reason.contains("a bracket is a word of its own"), "{reason}");
    let reason = refused(&mut rig, "( $ev.sender in $globals.balls)");
    assert!(
        reason.contains("`$globals.balls)`") && reason.contains("a bracket is a word of its own"),
        "{reason}"
    );
    // Scenario "Nothing in the brackets".
    for words in ["( )", ""] {
        let reason = refused(&mut rig, words);
        assert!(reason.contains("a test is expected"), "{words}: {reason}");
    }
    // A joining word where a test is to be, and a test cut short.
    let reason = refused(&mut rig, "or $ev.sender in $globals.balls");
    assert!(reason.contains("a test is expected where `or` stands"), "{reason}");
    let reason = refused(&mut rig, "$ev.sender in $globals.balls and");
    assert!(reason.contains("a test is expected at the end"), "{reason}");
    let reason = refused(&mut rig, "$ev.sender in");
    assert!(reason.contains("ends too soon"), "{reason}");
    // A test as `filter add` refuses it.
    let reason = refused(&mut rig, "$ev.sender matches balls or $ev.sender in $globals.balls");
    assert!(
        reason.contains("`matches` is no operator") && reason.contains(FilterOp::NAMES),
        "{reason}"
    );
    let reason = refused(&mut rig, "balls in $globals.balls or $ev.sender in $globals.balls");
    assert!(reason.contains("is no value"), "{reason}");
    let reason = refused(&mut rig, "$ev.sender in \"no list\"");
    assert!(reason.contains("is no list"), "{reason}");
    let reason = refused(&mut rig, "$ev.text contains \"\" or $ev.sender in $globals.balls");
    assert!(reason.contains("every text contains the empty text"), "{reason}");
    // Scenario "Nothing after it" of "Not in an expression", and the
    // same with `!` and before `)`.
    for words in [
        "not",
        "$ev.kind == anim and not",
        "not or $ev.kind == anim",
        "( not ) or $ev.kind == anim",
        "! && $ev.kind == anim",
        "$ev.kind == anim or !",
    ] {
        let reason = refused(&mut rig, words);
        assert!(reason.contains("a test or a `(` is expected after `"), "{words}: {reason}");
    }
    // Scenario "Not inside a word".
    for (words, word) in [("!( $ev.sender in $globals.balls )", "`!(`"), ("!$ev.kind == anim", "`!$ev.kind`")] {
        let reason = refused(&mut rig, words);
        assert!(
            reason.contains(word) && reason.contains("`!` is a word of its own"),
            "{words}: {reason}"
        );
    }
    // `not` with no space before a bracket is a word with a bracket at
    // its edge.
    let reason = refused(&mut rig, "not( $ev.sender in $globals.balls )");
    assert!(reason.contains("a bracket is a word of its own"), "{reason}");
}

#[test]
fn the_negative_operators_stand_in_an_expression() {
    // `not in` and `not contains` are the operators of their tests.
    let mut rig = listing();
    scripts(&mut rig);
    let expression = "$ev.sender.person not in $globals.banned and $ev.permissions not contains controls or $ev.sender in $globals.balls";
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
        rig.ok("scripts filter expression $ev.sender in $globals.balls"),
        "handler scripts: expression 1: $ev.sender in $globals.balls"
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
        "handler scripts: removed expression 1: $ev.sender in $globals.balls"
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
    rig.ok("scripts filter expression $ev.sender in $globals.balls or $ev.price == 0");
    let reason = rig.err("scripts enable");
    assert!(reason.contains("price"), "{reason}");
    assert!(reason.starts_with("expression 1 of `scripts`: `$ev.price == 0`: "), "{reason}");
    assert_eq!(rig.state("scripts"), "disabled");
    // Scenario "A list that does not exist".
    rig.ok("scripts filter clear");
    rig.ok("scripts filter expression $ev.sender in $globals.boxes or $ev.sender.person in $globals.trusted");
    let reason = rig.err("scripts enable");
    assert!(reason.contains("`boxes`"), "{reason}");
    // A type that does not fit, deep in brackets.
    rig.ok("scripts filter clear");
    rig.ok("scripts filter expression ( $ev.sender in $globals.balls or ( $ev.sender in $globals.trusted ) )");
    let reason = rig.err("scripts enable");
    assert!(
        reason.contains("`$ev.sender in $globals.trusted`") && reason.contains("`Avatar`"),
        "{reason}"
    );
    // The number is the entry's.
    rig.ok("scripts filter clear");
    rig.ok("scripts filter add $ev.kind == anim");
    rig.ok("scripts filter expression $ev.sender in $globals.balls or $ev.price == 0");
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
        let reason = rig.global_err(line);
        assert!(
            reason.contains("`scripts`") && reason.contains("`handler scripts disable`"),
            "{line}: {reason}"
        );
    }
    rig.ok("scripts disable");
    rig.global_ok("balls delete");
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
        let reason = rig.err(line);
        assert!(reason.contains("in an action takes the request, `$ev`, and "), "{line}: {reason}");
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
    rig.global_ok(&format!("balls remove {}", ball()));
    assert!(!rig.takes(groups_ball(ANIM)));
}

#[test]
fn absent_on_every_branch_does_not_hold() {
    // Scenario "Absent on every branch" of "When an expression holds".
    let mut rig = listing();
    scripts(&mut rig);
    rig.ok("scripts filter expression $ev.sender.person in $globals.trusted or $ev.sender.person not in $globals.banned");
    rig.ok("scripts enable");
    assert!(!rig.takes(groups_ball(ANIM)));
    // An avatar's object takes one branch or the other.
    assert!(rig.takes(janes_other(ANIM)));
    assert!(!rig.takes(johns_other(ANIM)));
    // And `and` over it holds no more than its tests do.
    rig.ok("scripts disable");
    rig.ok("scripts filter clear");
    rig.ok("scripts filter expression $ev.sender in $globals.balls and $ev.sender.person not in $globals.banned");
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
    rig.ok("tp filter expression $ev.sender in $friends.quick() or $ev.sender in $globals.trusted");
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
    rig.ok("scripts filter expression ( $ev.sender in $globals.balls || $ev.sender.person in $globals.trusted ) && $ev.text != \"\"");
    let shown = "( $ev.sender in $globals.balls or $ev.sender.person in $globals.trusted ) and $ev.text != \"\"";
    assert_eq!(filter_of(&mut rig, "scripts"), [shown]);
    assert!(rig.ok("scripts show").contains(&format!("filter:\n  1. {shown}\n")));
}

#[test]
fn an_expression_read_back_from_show_is_stored_the_same() {
    let mut rig = listing();
    scripts(&mut rig);
    let written = [
        "( $ev.sender in $globals.balls || $ev.sender.person in $globals.trusted ) && $ev.permissions not contains controls",
        "$ev.kind == anim and ( ( $ev.sender in $globals.balls ) or $ev.sender.person not in $globals.banned and $ev.sender.owner.kind == group )",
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

// ---------------------------------------------------------------- not

/// The entry of `scripts` as it is kept.
fn entry_of(rig: &Rig, name: &str) -> Entry {
    let handler = rig.handlers.list.iter().find(|handler| handler.name == name).unwrap();
    handler.filter[0].clone()
}

#[test]
fn not_over_a_bracket() {
    // Scenario "Over a bracket" of "Not in an expression".
    let mut rig = listing();
    scripts(&mut rig);
    let expression = format!("not ( {OBJECT_OR_OWNER} )");
    assert_eq!(
        rig.ok(&format!("scripts filter expression {expression}")),
        format!("handler scripts: expression 1: {expression}")
    );
    let Entry::Expression(Expr::Not(inner)) = entry_of(&rig, "scripts") else {
        panic!("{:?}", entry_of(&rig, "scripts"))
    };
    assert!(matches!(*inner, Expr::Bracket(_)));
    rig.ok("scripts enable");
    // John Roe's object outside `balls`: neither part holds.
    assert!(rig.takes(johns_other(ANIM)));
    // An object in `balls`, and one of Jane Doe's, who is in `trusted`.
    assert!(!rig.takes(johns_ball(ANIM)));
    assert!(!rig.takes(janes_other(ANIM)));
}

#[test]
fn not_before_a_test_takes_that_test_alone() {
    // Scenario "Before a test" of "Not in an expression": `not` binds
    // before `and`.
    let mut rig = listing();
    scripts(&mut rig);
    rig.ok("scripts filter expression not $ev.kind == anim and $ev.sender in $globals.balls");
    let Entry::Expression(Expr::And(parts)) = entry_of(&rig, "scripts") else {
        panic!("{:?}", entry_of(&rig, "scripts"))
    };
    assert!(matches!(&parts[..], [Expr::Not(_), Expr::Test(_)]), "{parts:?}");
    rig.ok("scripts enable");
    assert!(rig.takes(janes_ball(CONTROLS)));
    assert!(rig.takes(johns_ball(CONTROLS)));
    assert!(!rig.takes(janes_ball(ANIM)));
    assert!(!rig.takes(johns_other(CONTROLS)));
}

#[test]
fn the_other_spelling_of_not_is_stored_as_not() {
    // Scenario "The other spelling of not".
    let mut rig = listing();
    scripts(&mut rig);
    rig.ok("scripts filter expression ! ( $ev.sender in $globals.balls || $ev.sender.person in $globals.trusted )");
    let spelled = entry_of(&rig, "scripts");
    rig.ok("scripts filter clear");
    rig.ok(&format!("scripts filter expression not ( {OBJECT_OR_OWNER} )"));
    assert_eq!(entry_of(&rig, "scripts"), spelled);
    assert_eq!(filter_of(&mut rig, "scripts"), [format!("not ( {OBJECT_OR_OWNER} )")]);
}

#[test]
fn not_is_shown_as_it_was_written_and_read_back_the_same() {
    // Scenario "Not as it is shown".
    let mut rig = listing();
    scripts(&mut rig);
    rig.ok("scripts filter expression ! ( $ev.sender in $globals.balls || $ev.sender.person in $globals.trusted ) && ! $ev.kind == anim");
    let shown = "not ( $ev.sender in $globals.balls or $ev.sender.person in $globals.trusted ) and not $ev.kind == anim";
    assert_eq!(filter_of(&mut rig, "scripts"), [shown]);
    let kept = entry_of(&rig, "scripts");
    rig.ok("scripts filter clear");
    rig.ok(&format!("scripts filter expression {shown}"));
    assert_eq!(entry_of(&rig, "scripts"), kept);
    // Scenario "Twice": both words are kept and shown.
    rig.ok("scripts filter clear");
    rig.ok("scripts filter expression not not $ev.kind == anim");
    assert_eq!(filter_of(&mut rig, "scripts"), ["not not $ev.kind == anim"]);
    rig.ok("scripts enable");
    assert!(rig.takes(janes_other(ANIM)));
    assert!(!rig.takes(janes_other(CONTROLS)));
}

#[test]
fn not_before_an_operators_own_not() {
    // Scenario "Before an operator's own not".
    let mut rig = listing();
    scripts(&mut rig);
    rig.ok("scripts filter expression not $ev.sender not in $globals.balls");
    let Entry::Expression(Expr::Not(inner)) = entry_of(&rig, "scripts") else {
        panic!("{:?}", entry_of(&rig, "scripts"))
    };
    let Expr::Test(test) = *inner else { panic!("{inner:?}") };
    assert_eq!(test.op, FilterOp::NotIn);
    rig.ok("scripts enable");
    assert!(rig.takes(janes_ball(ANIM)));
    assert!(!rig.takes(janes_other(ANIM)));
}

/// A rig with the enabled handler `help` for `im` with the expression
/// `expression`, which writes to Jane Doe when it acts, and the
/// parameter `word` of the type `string` set to `word`.
fn helping(expression: &str, word: &str) -> Rig {
    let mut rig = listing();
    rig.set(&[
        "help event im",
        "help action im jane.doe seen",
        "help param word type string",
        &format!("help param word set {}", quote(word)),
    ]);
    rig.ok(&format!("help filter expression {expression}"));
    rig.ok("help enable");
    rig
}

impl Rig {
    /// Whether the handlers wrote to Jane Doe for her message `text`.
    fn answers(&mut self, text: &str) -> bool {
        self.fire(&events::testing::janes(text));
        self.count() == 1
    }
}

#[test]
fn not_and_an_exclamation_mark_are_values_on_the_right() {
    // Scenario "Not as a value".
    let mut rig = helping("$ev.text == not or $ev.text == !", "x");
    assert!(rig.answers("not"));
    assert!(rig.answers("!"));
    assert!(!rig.answers("hi"));
    // A word that starts with `!` is a text there too.
    let mut rig = helping("$ev.text starts !help or $ev.text == !=", "x");
    assert!(rig.answers("!help me"));
    assert!(rig.answers("!="));
    assert!(!rig.answers("help"));
}

#[test]
fn enable_checks_the_tests_under_not() {
    let mut rig = listing();
    scripts(&mut rig);
    rig.ok("scripts filter expression not ( $ev.sender in $globals.balls or $ev.price == 0 )");
    let reason = rig.err("scripts enable");
    assert!(reason.starts_with("expression 1 of `scripts`: `$ev.price == 0`: "), "{reason}");
    assert!(reason.contains("price"), "{reason}");
    // A list named under `not` is kept while the handler is enabled.
    rig.ok("scripts filter clear");
    rig.ok("scripts filter expression not ( $ev.sender in $globals.balls )");
    rig.ok("scripts enable");
    let reason = rig.global_err("balls delete");
    assert!(
        reason.contains("`scripts`") && reason.contains("`handler scripts disable`"),
        "{reason}"
    );
}

// ------------------------------------------- the three outcomes under not

/// The ball, its owner not confirmed by the grid.
fn unconfirmed_ball(mask: i32) -> perms::Request {
    asked(
        object(ball(), perms::Owner::Unconfirmed("Jane Doe".to_string())),
        script(ball(), mask),
    )
}

/// A rig as `listing` gives it, with the enabled handler `scripts` with
/// this expression.
fn reading(expression: &str) -> Rig {
    let mut rig = listing();
    rig.global_ok("dangerous type set<RequestKind>");
    rig.global_ok("dangerous add attach");
    rig.global_ok("harmless type set<RequestKind>");
    rig.global_ok("harmless add anim controls");
    rig.global_ok("boxes type set<Object>");
    rig.global_ok(&format!("boxes add {}", ball()));
    scripts(&mut rig);
    rig.ok(&format!("scripts filter expression {expression}"));
    rig.ok("scripts enable");
    rig
}

#[test]
fn each_of_the_three_outcomes() {
    // Scenario "Each of the three" of "The three outcomes of a test":
    // `not` over the test holds where it does not hold, and neither holds
    // where it is not decided.
    let mut rig = reading("$ev.sender.person in $globals.banned");
    assert!(rig.takes(johns_other(ANIM)));
    assert!(!rig.takes(janes_other(ANIM)));
    assert!(!rig.takes(groups_ball(ANIM)));
    let mut rig = reading("not ( $ev.sender.person in $globals.banned )");
    assert!(!rig.takes(johns_other(ANIM)));
    assert!(rig.takes(janes_other(ANIM)));
    assert!(!rig.takes(groups_ball(ANIM)));
    for expression in [
        "$ev.sender.person not in $globals.banned",
        "not ( $ev.sender.person not in $globals.banned )",
    ] {
        let mut rig = reading(expression);
        assert!(!rig.takes(groups_ball(ANIM)), "{expression}");
    }
}

#[test]
fn null_is_decided_under_not() {
    // Scenario "Null is decided".
    for expression in ["not ( $ev.sender.person is null )", "$ev.sender.person is not null"] {
        let mut rig = reading(expression);
        assert!(rig.takes(janes_other(ANIM)), "{expression}");
        assert!(!rig.takes(groups_ball(ANIM)), "{expression}");
    }
}

#[test]
fn neither_form_holds_and_not_over_either_does() {
    // Scenario "Neither form holds, and both are decided".
    for expression in ["$ev.permissions in $globals.dangerous", "$ev.permissions not in $globals.dangerous"] {
        let mut rig = reading(expression);
        assert!(!rig.takes(janes_other(ANIM | ATTACH)), "{expression}");
        let mut rig = reading(&format!("not ( {expression} )"));
        assert!(rig.takes(janes_other(ANIM | ATTACH)), "not ( {expression} )");
    }
}

#[test]
fn not_over_no_avatar_behind_it() {
    // Scenario "No avatar behind it" of "What not gives", and "Not over
    // an absent value" of "When an expression holds".
    let mut rig = reading("not ( $ev.sender.person in $globals.banned )");
    assert!(rig.takes(janes_other(ANIM)));
    assert!(!rig.takes(johns_other(ANIM)));
    assert!(!rig.takes(groups_ball(ANIM)));
    let mut rig = reading("$ev.sender.person not in $globals.banned");
    assert!(!rig.takes(groups_ball(ANIM)));
}

#[test]
fn let_through_on_purpose() {
    // Scenario "Let through on purpose".
    let mut rig = reading("$ev.sender.person is null or not ( $ev.sender.person in $globals.banned )");
    assert!(rig.takes(groups_ball(ANIM)));
    assert!(rig.takes(janes_other(ANIM)));
    assert!(!rig.takes(johns_other(ANIM)));
}

#[test]
fn not_over_a_list_the_bot_does_not_know() {
    // Scenario "Not over a list the bot does not know".
    let mut rig = listing();
    rig.sight.groups = None;
    rig.set(&[
        "join event request:group",
        "join action accept $ev",
        "join filter expression not ( $ev.group in $groups.quick() )",
        "join enable",
    ]);
    assert!(!rig.takes(invitation("Jane Doe", None, Some("Builders"), 0)));
    assert_eq!(rig.lookups(), [] as [Lookup; 0], "nothing is waited for");
    let handler = rig.handlers.list.iter().find(|handler| handler.name == "join").unwrap();
    assert!(handler.filtering.is_empty());
    // Once the bot knows them, and the avatar is in no group.
    rig.sight.groups = Some(Vec::new());
    assert!(rig.takes(invitation("Jane Doe", None, Some("Builders"), 0)));
}

#[test]
fn not_over_a_sort_that_is_absent() {
    // Scenario "A sort that is absent".
    let mut rig = reading("not ( $ev.sender.owner is Avatar )");
    assert!(rig.takes(groups_ball(ANIM)));
    assert!(!rig.takes(janes_other(ANIM)));
    assert!(!rig.takes(unconfirmed_ball(ANIM)));
}

#[test]
fn not_over_an_empty_value_on_the_right() {
    // Scenario "An empty value on the right".
    let mut rig = helping("not ( $ev.text contains $params.word )", "");
    assert!(!rig.answers("hello"));
    assert!(!rig.answers(""));
    let mut rig = helping("$ev.text not contains $params.word", "");
    assert!(!rig.answers("hello"));
}

#[test]
fn not_over_a_test_on_one_value_is_the_operators_own() {
    // Scenario "The same as the operator's own".
    for expression in ["not ( $ev.text starts \"!\" )", "$ev.text not starts \"!\""] {
        let mut rig = helping(expression, "x");
        assert!(rig.answers("hello"), "{expression}");
        assert!(!rig.answers("!help"), "{expression}");
    }
    // And for every operator that has a negative form, on a value that is
    // there.
    for (positive, negative) in [("==", "!="), ("contains", "not contains"), ("ends", "not ends")] {
        for text in ["hi", "oh hi", "ho"] {
            let mut turned = helping(&format!("not ( $ev.text {positive} hi )"), "x");
            let mut own = helping(&format!("$ev.text {negative} hi"), "x");
            assert_eq!(turned.answers(text), own.answers(text), "{positive} {text}");
        }
    }
}

#[test]
fn one_of_them_is_listed_and_not_every_one_of_them() {
    // Scenarios "One of them is listed" and "Not every one of them".
    let mut rig = reading("not ( $ev.permissions not in $globals.dangerous )");
    assert!(rig.takes(janes_other(ANIM | ATTACH)));
    assert!(!rig.takes(janes_other(ANIM)));
    let mut rig = reading("not ( $ev.permissions in $globals.harmless )");
    assert!(rig.takes(janes_other(ANIM | ATTACH)));
    assert!(!rig.takes(janes_other(ANIM | CONTROLS)));
}

#[test]
fn and_is_decided_by_its_other_part() {
    // Scenario "Decided by the other part of and".
    let mut rig = reading("not ( $ev.sender.person in $globals.banned and $ev.kind == anim )");
    assert!(rig.takes(groups_ball(CONTROLS)));
    assert!(!rig.takes(groups_ball(ANIM)));
}

#[test]
fn or_is_decided_by_its_other_part() {
    // Scenario "Decided by the other part of or".
    let mut rig = reading("not ( $ev.sender.person in $globals.banned or $ev.sender in $globals.balls )");
    assert!(rig.takes(janes_other(ANIM)));
    assert!(!rig.takes(groups_ball(ANIM)));
    let groups_other = asked(object(other_ball(), group_owned()), script(other_ball(), ANIM));
    assert!(!rig.takes(groups_other));
}

#[test]
fn without_not_a_part_that_is_not_decided_does_not_hold() {
    // Scenario "No not" of "When an expression holds".
    for mask in [ANIM, CONTROLS] {
        let mut rig = reading("$ev.sender.person in $globals.banned and $ev.kind == anim");
        assert!(!rig.takes(groups_ball(mask)));
        let mut rig = reading("$ev.sender.person in $globals.banned or $ev.kind == anim");
        assert_eq!(rig.takes(groups_ball(mask)), mask == ANIM);
    }
}

// --------------------------------- no part read that cannot matter

/// A view that tells what `Sight` tells and counts how often it is asked
/// about each list the bot keeps.
struct Asking {
    sight: Sight,
    asked: RefCell<Vec<&'static str>>,
}

impl Asking {
    fn new(sight: Sight) -> Asking {
        Asking {
            sight,
            asked: RefCell::new(Vec::new()),
        }
    }

    /// How often it was asked about this list.
    fn times(&self, list: &str) -> usize {
        self.asked.borrow().iter().filter(|asked| **asked == list).count()
    }
}

impl View for Asking {
    fn state(&self) -> Option<&events::AvatarState> {
        self.sight.state()
    }
    fn step(&self, step: &russel_core::handler::Step, standing: Standing) -> russel_core::handler::Verdict {
        self.sight.step(step, standing)
    }
    fn region_of(&self, object: Uuid) -> Option<String> {
        self.sight.region_of(object)
    }
    fn follows(&self) -> bool {
        self.sight.follows()
    }
    fn friend(&self, avatar: Uuid) -> Option<bool> {
        self.asked.borrow_mut().push("friends");
        self.sight.friend(avatar)
    }
    fn member(&self, group: Uuid) -> Option<bool> {
        self.asked.borrow_mut().push("groups");
        self.sight.member(group)
    }
    fn nearby(&self, avatar: Uuid) -> Option<bool> {
        self.asked.borrow_mut().push("nearby");
        self.sight.nearby(avatar)
    }
    fn friend_count(&self) -> Option<usize> {
        self.asked.borrow_mut().push("friends");
        self.sight.friend_count()
    }
    fn group_count(&self) -> Option<usize> {
        self.asked.borrow_mut().push("groups");
        self.sight.group_count()
    }
    fn nearby_count(&self) -> Option<usize> {
        self.asked.borrow_mut().push("nearby");
        self.sight.nearby_count()
    }
    fn friends(&self) -> Option<Vec<events::Avatar>> {
        self.asked.borrow_mut().push("friends");
        self.sight.friends()
    }
    fn groups(&self) -> Option<Vec<events::Group>> {
        self.asked.borrow_mut().push("groups");
        self.sight.groups()
    }
    fn nearby_avatars(&self) -> Option<Vec<events::Avatar>> {
        self.asked.borrow_mut().push("nearby");
        self.sight.nearby_avatars()
    }
    fn nearby_objects(&self, reach: events::Reach) -> Option<Vec<events::Object>> {
        self.asked.borrow_mut().push("objects");
        self.sight.nearby_objects(reach)
    }
    fn nearby_object_count(&self, reach: events::Reach) -> Option<usize> {
        self.asked.borrow_mut().push("objects");
        self.sight.nearby_object_count(reach)
    }
    fn near_object(&self, object: Uuid, reach: events::Reach) -> Option<bool> {
        self.asked.borrow_mut().push("objects");
        self.sight.near_object(object, reach)
    }
    fn object_named(&self, name: events::ObjectName, reach: events::Reach) -> Option<events::Object> {
        self.asked.borrow_mut().push("object");
        self.sight.object_named(name, reach)
    }
    fn object_of(&self, id: Uuid, reach: events::Reach) -> Option<events::Object> {
        self.asked.borrow_mut().push("object");
        self.sight.object_of(id, reach)
    }
    fn waits(&self, request: u64) -> bool {
        self.sight.waits(request)
    }
    fn dialog_waits(&self, dialog: u64) -> bool {
        self.sight.dialog_waits(dialog)
    }
    fn me(&self) -> Option<events::Avatar> {
        self.sight.me()
    }
    fn looked_up(&self, lookup: &Lookup) -> Option<Outcome> {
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
    fn teleporting(&self) -> bool {
        self.sight.teleporting()
    }
    fn attachments_restored(&self) -> Option<&events::AttachmentsRestored> {
        self.sight.attachments_restored()
    }
}

/// A rig with the list `boxes` of the type `Object`, which holds the
/// ball, `banned` as `listing` has it, and the enabled handler `look`
/// for `im:object` with this expression.
fn looking(expression: &str) -> Rig {
    let mut rig = listing();
    rig.global_ok("boxes type set<Object>");
    rig.global_ok(&format!("boxes add {}", ball()));
    rig.set(&[
        "look event im:object",
        "look action im jane.doe seen",
        &format!("look filter expression {expression}"),
        "look enable",
    ]);
    rig
}

impl Rig {
    /// Hands `event` to the handlers through `view`, and says whether
    /// `look` let it through at once: `None` where it waits to be
    /// filtered, for a lookup no one answers.
    fn looks(&mut self, event: &Event, view: &Asking) -> Option<bool> {
        self.handlers.fire(event, view, self.now);
        let handler = self.handlers.list.iter_mut().find(|handler| handler.name == "look").unwrap();
        if !handler.filtering.is_empty() {
            return None;
        }
        let passed = !handler.waiting.is_empty();
        handler.waiting.clear();
        Some(passed)
    }
}

#[test]
fn settled_under_not() {
    // Scenario "Settled under not" of "No part of an expression read that
    // cannot matter": the box's owner is not looked up.
    let mut rig = looking("not ( $ev.sender in $globals.boxes or $ev.sender.person in $globals.banned )");
    let view = Asking::new(Sight::default());
    assert_eq!(rig.looks(&objects(Some(ball()), Uuid::nil(), false), &view), Some(false));
    // Another object of no known owner needs the owner: the `or` can still
    // be decided either way.
    assert_eq!(rig.looks(&objects(Some(other_ball()), Uuid::nil(), false), &view), None);
}

#[test]
fn read_on_under_not() {
    // Scenario "Read on under not".
    let mut rig = looking("not ( $ev.sender.person.quick() in $globals.banned and $ev.text == \"!go\" )");
    let view = Asking::new(Sight::default());
    let hello = objects_saying(Some(ball()), Uuid::nil(), "hello");
    assert_eq!(rig.looks(&hello, &view), Some(true));
    let go = objects_saying(Some(ball()), Uuid::nil(), "!go");
    assert_eq!(rig.looks(&go, &view), Some(false));
}

#[test]
fn not_read_without_not() {
    // Scenario "Not read without not": `$groups` is neither asked about
    // nor waited for.
    let mut rig = looking("$ev.sender.person.quick() in $globals.banned and $ev.sender.owner in $groups");
    let view = Asking::new(Sight::default());
    assert_eq!(rig.looks(&objects(Some(ball()), Uuid::nil(), false), &view), Some(false));
    // Asked once, for `$groups.ready()` as the event arrived.
    assert_eq!(view.times("groups"), 1);
    // Under `not`, the second test is read: it waits for the owner of
    // the object, its left side, and then for the list.
    let mut rig = looking("not ( $ev.sender.person.quick() in $globals.banned and $ev.sender.owner in $groups )");
    let view = Asking::new(Sight::default());
    assert_eq!(rig.looks(&objects(Some(ball()), Uuid::nil(), false), &view), None);
    let mut rig = looking("not ( $ev.sender.person.quick() in $globals.banned and $me in $friends )");
    let me = events::Avatar {
        uuid: Uuid::from_bytes([0xB0; 16]),
        name: Some("Russel Bot".to_string()),
        display_name: None,
    };
    let view = Asking::new(Sight {
        me: Some(me),
        ..Sight::default()
    });
    assert_eq!(rig.looks(&objects(Some(ball()), Uuid::nil(), false), &view), None);
    // Once as the event arrived, and once more for the test.
    assert_eq!(view.times("friends"), 2);
}
