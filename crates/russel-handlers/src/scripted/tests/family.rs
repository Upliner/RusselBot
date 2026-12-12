//! The handlers of a family through their actions and their values:
//! `this` and `parent` in an action's `handler` command, and the
//! parameters of the handler depended on, read as `$parent.params.NAME`.

use super::*;

/// `greet` for `im:avatar`, which answers `hello` and has the pause `2h`
/// by `$ev.sender`, and `greet:seen` for `sent:im` with the action
/// `action`: both enabled.
fn greet_and_seen(action: &str) -> Rig {
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet action im $ev.sender hello",
        "greet pause period 2h",
        "greet pause key $ev.sender",
        "greet:seen event sent:im",
        &format!("greet:seen action {action}"),
        "greet enable",
        "greet:seen enable",
    ]);
    rig
}

/// The operator sends Jane an instant message: the `sent:im` event.
fn operator_writes_to_jane(rig: &mut Rig) {
    rig.fire(&sent_to_jane("one moment", false, SentBy::Operator));
}

// ----------------------------------------------- this and parent

#[test]
fn this_is_the_handler_whose_action_it_is() {
    // Scenario "The handler itself" of "This and parent in an action".
    let mut rig = Rig::new();
    rig.set(&[
        "nag event im:avatar",
        "nag pause period 2h",
        "nag pause key $ev.sender",
        "nag action \"\nim $ev.sender hello\nhandler this pause reset\n\"",
        "nag enable",
    ]);
    assert!(rig
        .ok("nag show")
        .ends_with("action:\n  im $ev.sender hello\n  handler this pause reset"));
    rig.ok(&format!("nag pause start {}", john()));
    rig.fire(&johns("hi"));
    assert_eq!(rig.count(), 0);
    // Jane's message is answered, and the action forgets John's pause,
    // as `handler nag pause reset` would.
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), [pair("nag", "hello")]);
    rig.fire(&johns("hi"));
    assert_eq!(rig.sent(), [pair("nag", "hello")]);
}

#[test]
fn parent_is_the_handler_depended_on() {
    // Scenario "The handler depended on" of "This and parent in an
    // action", and "The handler by another word" of "Commands an action
    // may use".
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet:seen event sent:im"]);
    assert_eq!(
        rig.ok("greet:seen action handler parent pause start $ev.to"),
        "handler greet:seen: action: handler parent pause start $ev.to"
    );
    let mut rig = greet_and_seen("handler parent pause start $ev.to");
    assert!(rig.ok("greet:seen show").ends_with("action:\n  handler parent pause start $ev.to"));
    operator_writes_to_jane(&mut rig);
    rig.later(10 * MINUTE);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    // As with the name written out.
    let mut rig = greet_and_seen("handler greet pause start $ev.to");
    operator_writes_to_jane(&mut rig);
    rig.later(10 * MINUTE);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    rig.fire(&johns("hi"));
    assert_eq!(rig.count(), 1);
}

#[test]
fn parent_in_a_handler_that_depends_on_none_is_refused() {
    // Scenario "No handler to depend on".
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet action im $ev.sender hello"]);
    for form in ["pause reset", "pause start $ev.sender"] {
        let reason = rig.err(&format!("greet action handler parent {form}"));
        assert!(
            reason.contains("`greet` depends on no handler") && reason.contains("`parent`"),
            "{form}: {reason}"
        );
    }
    assert!(rig.ok("greet show").ends_with("action:\n  im $ev.sender hello"));
    // `this` is any handler's.
    rig.ok("greet action handler this pause reset");
}

#[test]
fn the_name_spelled_out_is_kept_as_it_is() {
    // Scenario "The name spelled out".
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet:seen event sent:im"]);
    assert_eq!(
        rig.ok("greet:seen action handler greet pause start $ev.to"),
        "handler greet:seen: action: handler greet pause start $ev.to"
    );
    assert!(rig.ok("greet:seen show").ends_with("action:\n  handler greet pause start $ev.to"));
    // A handler of another family is reached by its name too.
    rig.ok("other event im");
    rig.ok("greet:seen action handler other pause reset");
}

#[test]
fn this_in_a_dependent_handler_is_that_handler() {
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet action im $ev.sender hello",
        "greet pause period 2h",
        "greet pause key $ev.sender",
        "greet:seen event sent:im",
        "greet:seen action handler this pause start $ev.to",
        "greet enable",
    ]);
    // `greet:seen` has no pause key, so its own `pause start` takes no
    // value; that of `greet` would have taken this one.
    let reason = rig.err("greet:seen enable");
    assert!(reason.contains("the pause key of `greet:seen` has no values"), "{reason}");
    rig.set(&["greet:seen pause period 1h", "greet:seen pause key $ev.to", "greet:seen enable"]);
    operator_writes_to_jane(&mut rig);
    assert!(rig.ok("greet:seen show").contains("running: 1"));
    // The pause of `greet` did not start.
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
}

#[test]
fn enable_checks_this_and_parent_against_the_pause_key() {
    // The handler itself.
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet pause key $ev.sender",
        "greet action handler this pause start $ev.text",
    ]);
    let reason = rig.err("greet enable");
    assert!(
        reason.contains("`handler this pause start $ev.text`") && reason.contains("`string`") && reason.contains("`Avatar`"),
        "{reason}"
    );
    rig.ok("greet action handler this pause start $ev.sender");
    rig.ok("greet enable");
    // The handler depended on, as the name written out would be.
    rig.set(&[
        "greet disable",
        "greet pause key $ev.sender $ev.text",
        "greet:seen event sent:im",
        "greet:seen action handler parent pause start $ev.to",
    ]);
    let reason = rig.err("greet:seen enable");
    assert!(
        reason.contains("`handler parent pause start $ev.to`") && reason.contains("the pause key of `greet` has 2 values"),
        "{reason}"
    );
    rig.ok("greet:seen action handler greet pause start $ev.to");
    let written = rig.err("greet:seen enable");
    assert_eq!(
        written.replace("`handler greet pause start $ev.to`", "`handler parent pause start $ev.to`"),
        reason
    );
    // Every enabled handler of the family is checked when one is enabled.
    rig.set(&[
        "greet:seen action handler parent pause start $ev.to",
        "greet pause key $ev.sender",
        "greet action im $ev.sender hello",
        "greet:seen enable",
        "greet pause key $ev.text",
    ]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("the action of `greet:seen`"), "{reason}");
    assert!(reason.contains("`handler parent pause start $ev.to`"), "{reason}");
}

// --------------------------------- the parameters of the handler depended on

/// The `sent:im` event of a message to John.
fn sent_to_john() -> Event {
    let sent = russel_core::commands::SentIm {
        to: john(),
        name: "John Roe".to_string(),
        text: "x".to_string(),
        auto: false,
        by: SentBy::Operator,
    };
    events::sent_im(&sent, &nobody, 1_700_000_000)
}

#[test]
fn a_parameter_of_the_handler_depended_on_is_a_value() {
    // Scenario "A parameter of the handler depended on" of "Values in a
    // command".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param message type string",
        "greet param message set Away",
        "greet:again event im:avatar",
    ]);
    assert_eq!(
        rig.ok("greet:again action im $ev.sender $parent.params.message.lower()"),
        "handler greet:again: action: im $ev.sender $parent.params.message.lower()"
    );
    rig.ok("greet:again enable");
    assert!(rig
        .ok("greet:again show")
        .ends_with("action:\n  im $ev.sender $parent.params.message.lower()"));
}

#[test]
fn a_root_that_is_none_is_no_value() {
    // Scenario "A root that is none", and the roots cut short.
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    for word in [
        "$parent.message",
        "$this.params.message",
        "$parent",
        "$parent.params",
        "$parent.params.",
        "$parent.name",
    ] {
        let reason = rig.err(&format!("greet action im $ev.sender {word}"));
        assert!(
            reason.starts_with(&format!("`{word}` is no value: a value is `$ev`")),
            "{word}: {reason}"
        );
        for root in ["`$params.PARAM`", "`$globals.NAME`", "`$parent.params.PARAM`", "`$me`"] {
            assert!(reason.contains(root), "{word}: {reason}");
        }
    }
    // A field after it is read, and `enable` says the handler depends on
    // none.
    rig.ok("greet action im $ev.sender $parent.params.boss.name");
    let reason = rig.err("greet enable");
    assert!(reason.contains("depends on no handler"), "{reason}");
}

#[test]
fn a_text_both_use() {
    // Scenario "A text both use".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param message type string",
        "greet param message set Away",
        "greet filter add $ev.text == hi",
        "greet action im $ev.sender $params.message",
        "greet:again event im:avatar",
        "greet:again filter add $ev.text == again",
        "greet:again action im $ev.sender $parent.params.message",
        "greet enable",
        "greet:again enable",
    ]);
    rig.fire(&janes("again"));
    assert_eq!(rig.sent(), [pair("greet:again", "Away")]);
    // Set after `greet:again` was enabled, and read by its next firing.
    rig.ok("greet param message set Back soon");
    rig.fire(&janes("again"));
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), [pair("greet:again", "Back soon"), pair("greet", "Back soon")]);
}

#[test]
fn a_set_both_read() {
    // Scenario "A set both read".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet action im $ev.sender hello",
        "greet param known type set<Avatar>",
        &format!("greet param known add {}", jane()),
        "greet:seen event sent:im",
        "greet:seen filter add $ev.to in $parent.params.known",
        "greet:seen action handler parent pause reset",
        "greet enable",
        "greet:seen enable",
    ]);
    let acts = |rig: &mut Rig, event: &Event| {
        rig.log();
        rig.fire(event);
        rig.log().iter().any(|line| line.starts_with("handler greet:seen: acting on"))
    };
    assert!(acts(&mut rig, &sent_to_jane("x", false, SentBy::Operator)));
    assert!(!acts(&mut rig, &sent_to_john()));
}

#[test]
fn a_set_kept_by_the_handler_depended_on() {
    // Scenario "A set kept by the handler depended on" of "Membership
    // tests".
    let mut rig = Rig::new();
    rig.set(&[
        "door event im:avatar",
        "door action im $ev.sender hello",
        "door param staff type set<Avatar>",
        "door param staff add \"Jane Doe\"",
        "door:im event im:avatar",
        "door:im filter add $ev.sender in $parent.params.staff",
        "door:im action im $ev.sender staff",
        "door enable",
    ]);
    assert_eq!(rig.ok("door:im enable"), "handler door:im: enabled");
    let staff = |rig: &mut Rig| rig.sent().iter().filter(|(handler, _)| handler == "door:im").count();
    rig.fire(&janes("hi"));
    rig.fire(&johns("hi"));
    assert_eq!(staff(&mut rig), 1);
    rig.ok("door param staff add \"John Roe\"");
    rig.fire(&johns("hi"));
    assert_eq!(staff(&mut rig), 1);
}

#[test]
fn one_name_in_both_is_read_by_its_root() {
    // Scenario "One name in both".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param message type string",
        "greet param message set Away",
        "greet:again event im:avatar",
        "greet:again param message type string",
        "greet:again param message set Still away",
        "greet:again action im $ev.sender $params.message",
        "greet:again enable",
        "greet filter add $ev.text == never",
        "greet action im $ev.sender hello",
        "greet enable",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), [pair("greet:again", "Still away")]);
    rig.set(&[
        "greet:again disable",
        "greet:again action im $ev.sender $parent.params.message",
        "greet:again enable",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), [pair("greet:again", "Away")]);
}

#[test]
fn a_parameter_of_the_handler_depended_on_stands_where_its_own_does() {
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param topic type string",
        "greet param topic set Rain",
        "greet param words type list<string>",
        "greet param words add hi",
        "greet param known type set<Avatar>",
        &format!("greet param known add {}", john()),
        // A pause key.
        "greet:key event im:avatar",
        "greet:key pause period 1h",
        "greet:key pause key $parent.params.topic",
        "greet:key action im $ev.sender key",
        "greet:key enable",
        // The left of `contains` and of `is empty`, after `not in`, and
        // `lower()` after it.
        "greet:tests event im:avatar",
        "greet:tests filter add $parent.params.words contains $ev.text",
        "greet:tests filter add $parent.params.words is not empty",
        "greet:tests filter add $ev.sender not in $parent.params.known",
        "greet:tests filter add $parent.params.topic.lower() == rain",
        "greet:tests action im $ev.sender tests",
        "greet:tests enable",
        "greet filter add $ev.text == never",
        "greet action im $ev.sender hello",
        "greet enable",
    ]);
    let by = |rig: &mut Rig, handler: &str| rig.sent().iter().filter(|(by, _)| by == handler).count();
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), [pair("greet:key", "key"), pair("greet:tests", "tests")]);
    // One pause for the topic, whoever writes.
    rig.fire(&johns("hi"));
    assert_eq!(by(&mut rig, "greet:key"), 0);
    rig.ok("greet param topic set Snow");
    rig.fire(&johns("hi"));
    assert_eq!(by(&mut rig, "greet:key"), 1);
    // John is known, Jane's text is no word, and `lower()` reads `Snow`.
    rig.ok("greet param topic set Rain");
    rig.fire(&johns("hi"));
    rig.fire(&janes("other"));
    assert_eq!(by(&mut rig, "greet:tests"), 0);
    rig.fire(&janes("hi"));
    assert_eq!(by(&mut rig, "greet:tests"), 1);
    rig.ok("greet param words clear");
    rig.fire(&janes("hi"));
    assert_eq!(by(&mut rig, "greet:tests"), 0);
}

#[test]
fn enable_asks_the_handler_depended_on_for_what_is_read_of_it() {
    // Scenario "A handler that depends on none".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet filter add $ev.text == $parent.params.word",
        "greet action im $ev.sender hello",
    ]);
    let reason = rig.err("greet enable");
    assert!(
        reason.contains("`$parent.params.word`") && reason.contains("`greet` depends on no handler"),
        "{reason}"
    );
    // Scenario "No such parameter of the handler depended on".
    rig.set(&[
        "greet filter clear",
        "greet:again event im:avatar",
        "greet:again action im $ev.sender $parent.params.message",
    ]);
    let reason = rig.err("greet:again enable");
    assert!(
        reason.contains("`message`") && reason.contains("`handler greet param message type"),
        "{reason}"
    );
    // Scenario "A value of the handler depended on that is missing" of
    // "Enabling a handler".
    rig.ok("greet param message type string");
    let reason = rig.err("greet:again enable");
    assert!(
        reason.contains("`message`") && reason.contains("`handler greet param message set"),
        "{reason}"
    );
    assert_eq!(rig.state("greet:again"), "disabled");
    rig.ok("greet param message set Away");
    assert_eq!(rig.ok("greet:again enable"), "handler greet:again: enabled");
    // A value the operator sets on `greet` afterwards is what a firing
    // reads.
    rig.ok("greet enable");
    rig.ok("greet param message set Back at six");
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), [pair("greet", "hello"), pair("greet:again", "Back at six")]);
}
