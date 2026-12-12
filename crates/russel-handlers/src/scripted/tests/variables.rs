//! Variables through the handlers: the parameters of a handler and the
//! globals, the `global` command, and what a handler reads of them.

use super::movement::tp_in;
use super::requests::{answer, friend, jane_doe, john_roe, script, tp, ANIM, CONTROLS};
use super::*;

impl Rig {
    /// Makes the handler `name` for `event` with these lines of `handler`
    /// after its event: disabled.
    fn with(&mut self, name: &str, event: &str, lines: &[&str]) {
        self.ok(&format!("{name} event {event}"));
        for line in lines {
            self.ok(&format!("{name} {line}"));
        }
    }

    /// The same, enabled.
    fn enabled(&mut self, name: &str, event: &str, lines: &[&str]) {
        self.with(name, event, lines);
        self.ok(&format!("{name} enable"));
    }

    /// Whether the handlers answered the request that fired since the
    /// last look.
    fn took(&mut self) -> bool {
        !self.answered().is_empty()
    }
}

/// A rig with `tp` for `request:tp` that accepts what its tests let
/// through, `lines` coming before its tests, and the tests: enabled.
fn tp_with(lines: &[&str], tests: &[&str]) -> Rig {
    let mut rig = Rig::new();
    rig.ok("tp event request:tp");
    rig.set(lines);
    for test in tests {
        rig.ok(&format!("tp filter add {test}"));
    }
    rig.ok("tp action accept $ev");
    rig.ok("tp enable");
    rig
}

#[test]
fn global_commands_are_the_handlers_to_answer() {
    use russel_core::handler::Handler;
    let mut handlers = Handlers::default();
    let view = Sight::default();
    let now = Instant::now();
    let mut give = |line: &str| {
        let request = Request::decode(line.as_bytes()).unwrap();
        Handler::command(&mut handlers, &request, Origin::Operator, &view, now)
    };
    assert_eq!(
        give("global\ttrusted\ttype\tset<Avatar>"),
        Some(Ok("global trusted: made, of the type set<Avatar>".to_string()))
    );
    assert_eq!(give("global"), Some(Ok("trusted\tset<Avatar>\t0".to_string())));
    assert!(matches!(give("global\ttrusted\tadd\ta b c"), Some(Err(_))));
    // Any other command is none of theirs.
    assert_eq!(give("status"), None);
}

// ------------------------------------------------------------ parameters

#[test]
fn the_parameters_of_a_handler_are_listed_in_the_order_they_were_made() {
    // Scenario "The parameters of a handler" of "Parameters".
    let mut rig = Rig::new();
    rig.set(&[
        "tp event request:tp",
        "tp param trusted type set<Avatar>",
        "tp param trusted add \"Jane Doe\"",
        "tp param note type string",
        "tp param note set coming",
    ]);
    assert_eq!(rig.ok("tp param"), "trusted\tset<Avatar>\t1\nnote\tstring\tcoming");
    // None yet.
    rig.ok("greet event im:avatar");
    assert_eq!(rig.ok("greet param"), "the handler `greet` has no parameters");
}

#[test]
fn the_old_order_is_answered_with_the_new_one() {
    // Scenario "The old order" of "Parameters".
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    let reason = rig.err("greet param set message Away");
    assert!(
        reason.contains("`set` is a form and no name") && reason.contains("`handler greet param message set Away`"),
        "{reason}"
    );
    assert_eq!(rig.ok("greet param"), "the handler `greet` has no parameters");
}

#[test]
fn a_handlers_parameters_are_deleted_with_it() {
    // Scenario "Deleted with its handler" of "Parameters".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param message type string",
        "greet param message set Away",
        "greet delete",
        "greet event im:avatar",
    ]);
    assert_eq!(rig.ok("greet param"), "the handler `greet` has no parameters");
    let reason = rig.err("greet param message show");
    assert!(reason.contains("has no parameter `message`"), "{reason}");
}

#[test]
fn a_parameter_of_a_handler_that_does_not_exist() {
    // `handler greet param message set` on no handler is answered as
    // any form on one is, and makes nothing.
    let mut rig = Rig::new();
    let none = rig.err("greet enable");
    assert_eq!(rig.err("greet param message set Away"), none);
    assert_eq!(rig.err("greet param message type string"), none);
    assert_eq!(rig.err("greet param"), none);
    assert_eq!(rig.ok("list"), "there are no handlers");
}

// ----------------------------------------------------------------- globals

#[test]
fn the_global_command_lists_the_globals_and_no_parameter() {
    // Scenarios "The globals", "No globals" and "Parameters are not
    // listed" of "Global command".
    let mut rig = Rig::new();
    assert_eq!(rig.global_ok(""), "there are no globals");
    rig.set(&["tp event request:tp", "tp param trusted type set<Avatar>"]);
    assert_eq!(rig.global_ok(""), "there are no globals");
    rig.global_ok("trusted type set<Avatar>");
    rig.global_ok("trusted add \"Jane Doe\" \"John Roe\"");
    rig.global_ok("greeting type string");
    rig.global_ok("greeting set Hello");
    assert_eq!(rig.global_ok(""), "trusted\tset<Avatar>\t2\ngreeting\tstring\tHello");
    // The parameter of `tp` is as it was.
    assert_eq!(rig.ok("tp param"), "trusted\tset<Avatar>\t0");
}

#[test]
fn a_parameter_and_a_global_take_the_same_forms() {
    // Scenarios "The same forms" and "One name in two handlers" of
    // "Variables".
    let mut rig = Rig::new();
    rig.set(&["tp event request:tp", "friend event request:friend"]);
    rig.ok("tp param trusted type set<Avatar>");
    rig.global_ok("trusted type set<Avatar>");
    rig.ok("friend param trusted type set<Avatar>");
    rig.ok("friend param trusted add \"Ann Smith\"");
    assert_eq!(
        rig.ok("tp param trusted add \"Jane Doe\""),
        "handler tp param trusted: added 1 value; it holds 1 value"
    );
    assert_eq!(
        rig.global_ok("trusted add \"John Roe\""),
        "global trusted: added 1 value; it holds 1 value"
    );
    assert_eq!(rig.ok("tp param trusted show"), "trusted\tset<Avatar>\t1\njane doe");
    assert_eq!(rig.global_ok("trusted show"), "trusted\tset<Avatar>\t1\njohn roe");
    assert_eq!(rig.ok("friend param trusted show"), "trusted\tset<Avatar>\t1\nann smith");
    // Told apart as `$params.trusted` and `$globals.trusted`.
    rig.ok("tp filter add $ev.sender in $params.trusted");
    rig.ok("tp filter add $ev.sender not in $globals.trusted");
    rig.ok("tp action accept $ev");
    rig.ok("tp enable");
    rig.asked(jane_doe(), tp());
    assert!(rig.took());
    rig.asked(john_roe(), tp());
    assert!(!rig.took());
}

// ------------------------------------------------------ a variable as a value

#[test]
fn a_global_as_a_value() {
    // Scenarios "A global as a value" and "A global and a parameter of
    // one name" of "Values in a command".
    let mut rig = Rig::new();
    rig.global_ok("greeting type string");
    rig.global_ok("greeting set Hello there");
    rig.enabled("greet", "im:avatar", &["action im $ev.sender $globals.greeting"]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), [pair("greet", "Hello there")]);
    // A parameter of the same name is another variable.
    let mut rig = Rig::new();
    rig.global_ok("greeting type string");
    rig.global_ok("greeting set Hello");
    rig.enabled(
        "greet",
        "im:avatar",
        &[
            "param greeting type string",
            "param greeting set Hi",
            "action im $ev.sender $params.greeting",
        ],
    );
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), [pair("greet", "Hi")]);
}

#[test]
fn a_number_two_handlers_share() {
    // Scenario "A number two handlers share" of "A variable as a value".
    let mut rig = Rig::new();
    rig.global_ok("floor type amount");
    rig.global_ok("floor set 100");
    for (name, test) in [("thanks", "$ev.amount < $globals.floor"), ("big", "$ev.amount >= $globals.floor")] {
        rig.enabled(
            name,
            "money:received",
            &[&format!("filter add {test}"), "action im jane.doe $ev.type"],
        );
    }
    rig.fire(&money_of(&paid_by_jane(300)));
    assert_eq!(rig.sent(), [pair("big", "money:received")]);
    rig.global_ok("floor set 500");
    rig.fire(&money_of(&paid_by_jane(300)));
    assert_eq!(rig.sent(), [pair("thanks", "money:received")]);
    rig.fire(&money_of(&paid_by_jane(500)));
    assert_eq!(rig.sent(), [pair("big", "money:received")]);
}

#[test]
fn an_enum_kept_in_a_parameter() {
    // Scenario "An enum" of "A variable as a value".
    let mut rig = Rig::new();
    rig.enabled(
        "scripts",
        "request:script",
        &[
            "param wanted type RequestKind",
            "param wanted set anim",
            "filter add $ev.kind == $params.wanted",
            "action accept $ev",
        ],
    );
    rig.asked(jane_doe(), script(ANIM));
    assert!(rig.took());
    rig.asked(jane_doe(), script(CONTROLS));
    assert!(!rig.took());
}

#[test]
fn nothing_follows_a_variable_but_lower() {
    // Scenario "A field after a variable" of "A variable as a value".
    let mut rig = Rig::new();
    rig.ok("club event im:avatar");
    rig.ok("club param spot type Vector");
    rig.global_ok("spot type Vector");
    for word in ["$params.spot.x", "$globals.spot.x"] {
        let reason = rig.err(&format!("club filter add {word} > 100"));
        assert!(
            reason.contains(
                "nothing follows a parameter or a global but `lower()`, `count()`, `into<T>()`, and a field after an \
                 `Avatar`, an `Object` or a `Group`"
            ),
            "{reason}"
        );
    }
    // Where the variable is not there yet, `enable` says so.
    rig.ok("club filter add $params.other.x > 100");
    rig.ok("club action say hi");
    assert!(rig.err("club enable").contains("`other`"));
    // `lower()` after a global, in a test and in an action.
    let mut rig = Rig::new();
    rig.global_ok("word type string");
    rig.global_ok("word set HeLLo");
    rig.enabled(
        "help",
        "im:avatar",
        &[
            "filter add $ev.text.lower() == $globals.word.lower()",
            "action im $ev.sender $globals.word.lower()",
        ],
    );
    rig.fire(&janes("HELLO"));
    assert_eq!(rig.sent(), [pair("help", "hello")]);
    rig.fire(&janes("help"));
    assert_eq!(rig.sent(), []);
    // `$globals` alone, `$globals.` and `$globals.a-b` are no value.
    rig.ok("club event im:avatar");
    for word in ["$globals", "$globals.", "$globals.a-b"] {
        let reason = rig.err(&format!("club action im $ev.sender {word}"));
        assert!(reason.contains(&format!("`{word}`")), "{reason}");
    }
}

#[test]
fn a_set_where_a_value_is_asked_for() {
    // Scenario "A set where a value is asked for" of "A variable as a
    // value", and a set as a pause key.
    let mut rig = Rig::new();
    rig.with(
        "tp",
        "request:tp",
        &["param trusted type set<Avatar>", "action im $params.trusted hello"],
    );
    let reason = rig.err("tp enable");
    assert!(reason.contains("`set<Avatar>`") && reason.contains("`Avatar`"), "{reason}");
    rig.ok("tp action accept $ev");
    rig.ok("tp pause key $params.trusted");
    let reason = rig.err("tp enable");
    assert!(reason.contains("`$params.trusted`"), "{reason}");
}

// ------------------------------------------------------- membership tests

#[test]
fn membership_of_a_parameter_and_of_a_global() {
    // Scenarios "A listed avatar", "Not in", "An empty list" and "A
    // global that two handlers read" of "Membership tests", and "A set of
    // the handler's own" of "Parameters".
    let trusted = ["tp param trusted type set<Avatar>", "tp param trusted add \"Jane Doe\""];
    let mut rig = tp_with(&trusted, &["$ev.sender in $params.trusted"]);
    rig.asked(jane_doe(), tp());
    assert!(rig.took());
    rig.asked(john_roe(), tp());
    assert!(!rig.took());
    let banned = ["tp param banned type set<Avatar>", "tp param banned add \"John Roe\""];
    let mut rig = tp_with(&banned, &["$ev.sender not in $params.banned"]);
    rig.asked(jane_doe(), tp());
    assert!(rig.took());
    rig.asked(john_roe(), tp());
    assert!(!rig.took());
    // An empty set: `in` holds for no offer and `not in` for every one.
    let empty = ["tp param trusted type set<Avatar>"];
    let mut rig = tp_with(&empty, &["$ev.sender in $params.trusted"]);
    rig.asked(jane_doe(), tp());
    assert!(!rig.took());
    let mut rig = tp_with(&empty, &["$ev.sender not in $params.trusted"]);
    rig.asked(jane_doe(), tp());
    assert!(rig.took());
    rig.asked(john_roe(), tp());
    assert!(rig.took());
    // A global two handlers read.
    let mut rig = Rig::new();
    rig.global_ok("trusted type set<Avatar>");
    rig.global_ok("trusted add \"Jane Doe\"");
    for (name, event) in [("tp", "request:tp"), ("friend", "request:friend")] {
        rig.enabled(name, event, &["filter add $ev.sender in $globals.trusted", "action accept $ev"]);
    }
    rig.asked(jane_doe(), tp());
    assert_eq!(rig.answered(), [answer("tp", "accept tp #1")]);
    rig.asked(jane_doe(), friend());
    assert_eq!(rig.answered(), [answer("friend", "accept friend #2")]);
    rig.asked(john_roe(), tp());
    rig.asked(john_roe(), friend());
    assert_eq!(rig.answered(), []);
}

#[test]
fn a_list_and_a_set_are_read_alike() {
    // Scenarios "Read alike" of "Lists and sets" and "Held twice" of
    // "Membership tests".
    for (ty, adds) in [
        ("set<Avatar>", "\"Jane Doe\""),
        ("list<Avatar>", "\"Jane Doe\""),
        ("list<Avatar>", "\"Jane Doe\" \"Jane Doe\""),
    ] {
        let lines = [format!("tp param trusted type {ty}"), format!("tp param trusted add {adds}")];
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        let mut rig = tp_with(&lines, &["$ev.sender in $params.trusted"]);
        rig.asked(jane_doe(), tp());
        assert!(rig.took(), "{ty} {adds}");
        rig.asked(john_roe(), tp());
        assert!(!rig.took(), "{ty} {adds}");
    }
}

#[test]
fn a_membership_test_of_another_type_is_refused() {
    // Scenarios "Wrong type" and "A value on the right" of "Membership
    // tests".
    let mut rig = Rig::new();
    rig.with(
        "tp",
        "request:tp",
        &[
            "param trusted type set<Avatar>",
            "filter add $ev.text in $params.trusted",
            "action accept $ev",
        ],
    );
    let reason = rig.err("tp enable");
    assert!(reason.contains("`string`") && reason.contains("`Avatar`"), "{reason}");
    let reason = rig.err("tp filter add $ev.sender in $ev.kinds");
    assert!(
        reason.contains("a parameter or a global that is a list or a set")
            && reason.contains("`$friends`")
            && reason.contains("`$groups`")
            && reason.contains("`$nearby.avatars`"),
        "{reason}"
    );
}

#[test]
fn a_list_named_by_a_bare_word_is_refused_in_both_commands() {
    // Scenario "A list named by a bare word" of "Membership tests", in
    // `filter add` and in an expression.
    let mut rig = Rig::new();
    rig.ok("tp event request:tp");
    let before = rig.ok("tp show");
    for line in [
        "tp filter add $ev.sender in trusted",
        "tp filter add $ev.sender not in trusted",
        "tp filter expression $ev.sender in trusted or $ev.sender in $friends",
    ] {
        let reason = rig.err(line);
        assert!(
            reason.contains("`$params.trusted`") && reason.contains("`$globals.trusted`"),
            "{line}: {reason}"
        );
    }
    assert_eq!(rig.ok("tp show"), before, "the filter is unchanged");
}

#[test]
fn one_variable_in_another() {
    // Scenario "One variable in another" of "Membership of a list of
    // values".
    let mut rig = Rig::new();
    rig.global_ok("harmless type set<RequestKind>");
    rig.global_ok("harmless add anim controls camera");
    rig.enabled(
        "scripts",
        "im:avatar",
        &[
            "param asked type list<RequestKind>",
            "param asked add anim controls",
            "filter add $params.asked in $globals.harmless",
            "action im $ev.sender yes",
        ],
    );
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    rig.ok("scripts param asked add attach");
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
}

#[test]
fn a_set_of_the_handlers_own_on_the_left() {
    // Scenario "A set of the handler's own on the left" of "A value among
    // a list's values".
    for test in ["$params.words contains $ev.text", "$ev.text in $params.words"] {
        let mut rig = Rig::new();
        rig.enabled(
            "help",
            "im:avatar",
            &[
                "param words type set<string>",
                "param words add help hello",
                &format!("filter add {test}"),
                "action im $ev.sender yes",
            ],
        );
        rig.fire(&janes("help"));
        assert_eq!(rig.count(), 1, "{test}");
        rig.fire(&janes("hi"));
        assert_eq!(rig.count(), 0, "{test}");
    }
}

// -------------------------------------------------------------- empty tests

#[test]
fn empty_tests_on_variables() {
    // Scenarios "A parameter" and "A set of the handler's own" of "Empty
    // tests", and "A number" of "What an empty test may read".
    let mut rig = Rig::new();
    rig.enabled(
        "help",
        "im:avatar",
        &[
            "param word type string",
            "param word set \"\"",
            "filter add $params.word is empty",
            "action im $ev.sender yes",
        ],
    );
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    rig.ok("help param word set hi");
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    let mut rig = tp_with(&["tp param trusted type set<Avatar>"], &["$params.trusted is empty"]);
    rig.asked(jane_doe(), tp());
    assert!(rig.took());
    rig.ok("tp param trusted add \"Jane Doe\"");
    rig.asked(jane_doe(), tp());
    assert!(!rig.took());
    // A number is neither a text nor a list.
    let mut rig = Rig::new();
    rig.with(
        "help",
        "im:avatar",
        &[
            "param count type int",
            "param count set 3",
            "filter add $params.count is empty",
            "action im $ev.sender yes",
        ],
    );
    let reason = rig.err("help enable");
    assert!(
        reason.contains("`int`") && reason.contains("`is empty` asks about a text or a list"),
        "{reason}"
    );
}

// --------------------------------------------------------------- enabling

#[test]
fn enable_asks_each_variable_read_to_exist_with_a_value() {
    // Scenarios "Parameter without a value", "No such list", "A list
    // without a type", "A global without a value", "A parameter nothing
    // reads" and "A set that holds nothing" of "Enabling a handler".
    let mut rig = Rig::new();
    rig.with(
        "greet",
        "im:avatar",
        &["param message type string", "action im $ev.sender $params.message"],
    );
    let reason = rig.err("greet enable");
    assert!(
        reason.contains("`message`") && reason.contains("`handler greet param message set"),
        "{reason}"
    );
    let mut rig = Rig::new();
    rig.with(
        "tp",
        "request:tp",
        &["filter add $ev.sender in $globals.trusted", "action accept $ev"],
    );
    let reason = rig.err("tp enable");
    assert!(reason.contains("`trusted`") && reason.contains("`global trusted type"), "{reason}");
    rig.global_ok("trusted type Avatar");
    rig.global_ok("trusted set \"Jane Doe\"");
    let reason = rig.err("tp enable");
    assert!(
        reason.contains("`$globals.trusted`") && reason.contains("`Avatar`") && reason.contains("a list or a set"),
        "{reason}"
    );
    let mut rig = Rig::new();
    rig.global_ok("greeting type string");
    rig.with("greet", "im:avatar", &["action im $ev.sender $globals.greeting"]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`greeting`") && reason.contains("`global greeting set"), "{reason}");
    // A parameter the handler does not read is asked nothing.
    let mut rig = Rig::new();
    rig.with("greet", "im:avatar", &["param spare type string", "action im $ev.sender hello"]);
    rig.ok("greet enable");
    // A set that holds nothing lets no offer through.
    let mut rig = tp_with(&["tp param trusted type set<Avatar>"], &["$ev.sender in $params.trusted"]);
    rig.asked(jane_doe(), tp());
    assert!(!rig.took());
}

#[test]
fn a_handler_reads_its_own_parameters_only() {
    // Scenario "Another handler's parameter" of "Parameters", and "A
    // parameter of another type" of "Types of values in a command".
    let mut rig = Rig::new();
    rig.with(
        "greet",
        "im:avatar",
        &[
            "param message type string",
            "param message set hi",
            "action im $ev.sender $params.message",
        ],
    );
    rig.with("note", "im:avatar", &["action im $ev.sender $params.message"]);
    let reason = rig.err("note enable");
    assert!(reason.contains("`note` has no parameter `message`"), "{reason}");
    rig.ok("greet enable");
    let mut rig = Rig::new();
    rig.with(
        "greet",
        "im:avatar",
        &["param count type int", "param count set 3", "action im $ev.sender $params.count"],
    );
    let reason = rig.err("greet enable");
    assert!(reason.contains("`int`") && reason.contains("`string`"), "{reason}");
}

// ---------------------------------------------- changing an enabled handler

#[test]
fn every_form_of_param_works_on_an_enabled_handler() {
    // Scenarios "Filter of an enabled handler", "Value of an enabled
    // handler", "A set of an enabled handler", "A parameter made for an
    // enabled handler" and "An expression for an enabled handler" of
    // "Changing a handler".
    let mut rig = Rig::new();
    rig.enabled(
        "greet",
        "im:avatar",
        &[
            "param message type string",
            "param message set hello",
            "filter add $ev.text == hi",
            "action im $ev.sender $params.message",
        ],
    );
    let reason = rig.err("greet filter clear");
    assert!(reason.contains("`handler greet disable`"), "{reason}");
    assert!(rig.ok("greet show").contains("filter:\n  1. $ev.text == hi\n"));
    rig.ok("greet param message set Away");
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), [pair("greet", "Away")]);
    rig.ok("greet param note type string");
    assert_eq!(rig.state("greet"), "enabled");
    assert_eq!(rig.ok("greet param note show"), "note\tstring\t(no value)");
    let reason = rig.err("greet filter expression $ev.sender in $params.balls or $ev.text == hi");
    assert!(reason.contains("disable"), "{reason}");
    // A set of an enabled handler.
    let trusted = ["tp param trusted type set<Avatar>", "tp param trusted add \"Jane Doe\""];
    let mut rig = tp_with(&trusted, &["$ev.sender in $params.trusted"]);
    rig.asked(john_roe(), tp());
    assert!(!rig.took());
    rig.ok("tp param trusted add \"John Roe\"");
    rig.asked(john_roe(), tp());
    assert!(rig.took());
}

#[test]
fn what_an_enabled_handler_reads_cannot_be_deleted() {
    // Scenarios "A global in use", "A parameter in use", "A parameter
    // nothing reads" and "Deleted" of "A variable an enabled handler
    // reads", and "A list an expression names" of "The tests of an
    // expression": a variable read in a test's left side, in its right
    // side, in a pause key and in an action each holds `delete` back.
    let cases: [(&str, &[&str]); 5] = [
        ("right", &["filter add $ev.sender in $globals.x", "action im $ev.sender hello"]),
        ("left", &["filter add $globals.x == hi", "action im $ev.sender hello"]),
        ("key", &["pause key $globals.x", "action im $ev.sender hello"]),
        ("action", &["action im $ev.sender $globals.x"]),
        (
            "expression",
            &[
                "filter expression $ev.text == no or $ev.sender in $globals.x",
                "action im $ev.sender hi",
            ],
        ),
    ];
    for (place, lines) in cases {
        let mut rig = Rig::new();
        match place {
            "right" | "expression" => {
                rig.global_ok("x type set<Avatar>");
            }
            _ => {
                rig.global_ok("x type string");
                rig.global_ok("x set hi");
            }
        }
        rig.enabled("greet", "im:avatar", lines);
        let reason = rig.global_err("x delete");
        assert!(
            reason.contains("`greet`") && reason.contains("`handler greet disable`"),
            "{place}: {reason}"
        );
        // A type that changes it: a set that holds nothing is held back by
        // the handler, a text with a value by its value.
        let (other, why) = match place {
            "right" | "expression" => ("set<Group>", "`handler greet disable`"),
            _ => ("int", "`global x delete`"),
        };
        let reason = rig.global_err(&format!("x type {other}"));
        assert!(reason.contains(why), "{place}: {reason}");
        // The same type changes nothing, and is no error.
        let ty = if place == "right" || place == "expression" {
            "set<Avatar>"
        } else {
            "string"
        };
        rig.global_ok(&format!("x type {ty}"));
        // A disabled handler holds nothing back.
        rig.ok("greet disable");
        rig.global_ok("x delete");
        assert!(rig.global_err("x show").contains("there is no global `x`"));
    }
    // A parameter in use, and one nothing reads.
    let mut rig = Rig::new();
    rig.enabled(
        "greet",
        "im:avatar",
        &[
            "param message type string",
            "param message set hi",
            "param spare type string",
            "action im $ev.sender $params.message",
        ],
    );
    let reason = rig.err("greet param message delete");
    assert!(reason.contains("`handler greet disable`"), "{reason}");
    assert_eq!(rig.ok("greet param message show"), "message\tstring\thi");
    rig.ok("greet param spare delete");
    assert_eq!(rig.state("greet"), "enabled");
}

#[test]
fn a_variable_changed_between_two_commands() {
    // Scenario "Changed between two commands" of "A variable an enabled
    // handler reads".
    let mut rig = Rig::new();
    rig.enabled(
        "greet",
        "im:avatar",
        &[
            "param message type string",
            "param message set one",
            "action \"\nim $ev.sender $params.message\nsleep 10s\nim $ev.sender $params.message\n\"",
        ],
    );
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), [pair("greet", "one")]);
    rig.ok("greet param message set two");
    rig.later(10);
    rig.carry_out();
    assert_eq!(rig.sent(), [pair("greet", "two")]);
}

// --------------------------------------------- an avatar kept in a variable

#[test]
fn an_avatar_kept_in_a_variable() {
    // Scenarios "The owner by name", "The owner by UUID" and "As a pause
    // key" of "An avatar kept in a variable".
    let relay = |boss: &str| {
        let mut rig = Rig::new();
        rig.enabled(
            "relay",
            "im:avatar",
            &[
                "param boss type Avatar",
                &format!("param boss set {boss}"),
                "filter add $ev.sender != $params.boss",
                "action im $params.boss $ev.text",
            ],
        );
        rig
    };
    let mut rig = relay("\"Jane Doe\"");
    rig.fire(&johns("where are you"));
    let done = std::mem::take(&mut rig.done);
    // As `im "Jane Doe"` written out would send it.
    let mut written = Rig::new();
    written.enabled("relay", "im:avatar", &["action im \"Jane Doe\" $ev.text"]);
    written.fire(&johns("where are you"));
    assert_eq!(done, written.done);
    assert_eq!(done.len(), 1);
    rig.fire(&janes("here"));
    assert_eq!(rig.count(), 0);
    // By UUID: decided without a lookup, and sent to that UUID.
    let mut rig = relay(&jane().to_string());
    rig.fire(&johns("where are you"));
    let done = std::mem::take(&mut rig.done);
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].1, jane().to_string());
    rig.fire(&janes("here"));
    assert_eq!(rig.count(), 0);
    assert!(rig.asked.is_empty(), "{:?}", rig.asked);
    // No pause key.
    let mut rig = Rig::new();
    rig.with(
        "relay",
        "im:avatar",
        &[
            "param boss type Avatar",
            "param boss set \"Jane Doe\"",
            "pause key $params.boss",
            "action im $params.boss $ev.text",
        ],
    );
    let reason = rig.err("relay enable");
    assert!(
        reason.contains("`$params.boss`") && reason.contains("an avatar kept in a variable, which is no pause key"),
        "{reason}"
    );
}

#[test]
fn a_name_the_grid_does_not_know_is_refused_as_the_written_one() {
    // A name kept in a variable goes to `im` as it was written, and the
    // stand-in that refuses the written name refuses the kept one.
    let mut rig = Rig::new();
    rig.enabled(
        "relay",
        "im:avatar",
        &[
            "param boss type Avatar",
            "param boss set \"Nobody Here\"",
            "action im $params.boss $ev.text",
        ],
    );
    rig.refused.push("hello");
    rig.fire(&janes("hello"));
    let failed = rig.log();
    let mut written = Rig::new();
    written.enabled("relay", "im:avatar", &["action im \"Nobody Here\" $ev.text"]);
    written.refused.push("hello");
    written.fire(&janes("hello"));
    assert_eq!(failed, written.log());
}

// ------------------------------------------------ a position in a variable

#[test]
fn a_position_kept_in_a_variable() {
    // Scenarios "A place to go", "Moved while the handler is enabled" and
    // "A position in a test" of "A position kept in a variable".
    let mut rig = Rig::new();
    rig.enabled(
        "club",
        "im:avatar",
        &[
            "param spot type Vector",
            "param spot set 128 128 25",
            "filter add $ev.text == go",
            "action tp $params.spot Club",
        ],
    );
    rig.fire(&janes("go"));
    assert_eq!(rig.moving.len(), 1);
    assert_eq!(rig.moving[0].1, tp_in("128 128 25", "Club"));
    let (_, _, reply) = rig.moving.pop_front().unwrap();
    let _ = reply.send(Response::Ok(Some("arrived".to_string())));
    rig.carry_out();
    rig.later(60);
    rig.ok("club param spot set 60 200 30");
    rig.fire(&janes("go"));
    assert_eq!(rig.moving.len(), 1);
    assert_eq!(rig.moving[0].1, tp_in("60 200 30", "Club"));
    // No test compares it.
    let mut rig = Rig::new();
    rig.with(
        "club",
        "im:avatar",
        &[
            "param spot type Vector",
            "param spot set 128 128 25",
            "filter add $params.spot == $me.state.position",
            "action tp $params.spot Club",
        ],
    );
    let reason = rig.err("club enable");
    assert!(reason.contains("`Vector`"), "{reason}");
}

// ---------------------------------------------------------------- README

#[test]
fn the_readmes_variables_are_carried_out_as_written() {
    // The block of "Variables" in the README, line by line, with the
    // answers it stands for.
    let readme = include_str!("../../../../../README.md");
    let start = readme
        .find("global trusted type set<Avatar>\nglobal trusted add")
        .expect("the block of Variables");
    let block = &readme[start..];
    let block = &block[..block.find("\n```").expect("the end of the block")];
    let mut rig = Rig::new();
    let mut answers = Vec::new();
    for line in block.lines() {
        let answer = match line.strip_prefix("global") {
            Some(rest) => rig.global(rest.trim_start()),
            None => rig.run(line.strip_prefix("handler ").expect("a global or a handler command")),
        };
        answers.push(answer.unwrap_or_else(|reason| panic!("{line}: {reason}")));
    }
    assert_eq!(answers.len(), 13, "{answers:?}");
    assert_eq!(answers[5], "global trusted: removed 1 value; it holds 1 value");
    assert_eq!(answers[6], "trusted\tset<Avatar>\t1\n11111111-2222-3333-4444-555555555555");
    assert_eq!(answers[7], "trusted\tset<Avatar>\t1");
    assert_eq!(answers[8], "harmless\tset<RequestKind>\t2");
    assert_eq!(rig.global_ok(""), "greeting\tstring\tHello there");
}
