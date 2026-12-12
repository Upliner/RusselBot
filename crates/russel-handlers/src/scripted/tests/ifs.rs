//! `if` blocks in actions: which branch is carried out, when conditions
//! are read, what a failed lookup does, the commands of a branch, and
//! what `enable` checks of them.

use super::measure::{asked, ball, group_owned, object, script, ANIM};
use super::*;
use russel_core::events::{Found, Lookup};
use russel_core::perms;
use russel_protocol::names::Names;

/// The `if` block of "Three branches".
const THREE_BRANCHES: &str = "if $ev.text == one\nsay 1\nelif $ev.text == two\nsay 2\nelse\nsay many\nend if";

impl Rig {
    /// `handler NAME action BODY`, with BODY its one argument.
    fn act_lines(&mut self, name: &str, body: &str) -> Result<String, String> {
        let request = HandlerRequest::On {
            name: name.to_string(),
            form: HandlerForm::Action(vec![body.to_string()]),
        };
        self.handlers.command(request, self.now)
    }

    /// The texts said in local chat since the last look.
    fn chat(&mut self) -> Vec<String> {
        self.spoken().into_iter().map(|(_, _, _, text)| text).collect()
    }
}

/// `greet` for `im:avatar` with this action, enabled.
fn greeting(body: &str) -> Rig {
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    rig.act_lines("greet", body).unwrap();
    rig.ok("greet enable");
    rig
}

fn names(display: &str) -> Found {
    Found::Names(Names {
        legacy: "Jane Doe".to_string(),
        display: display.to_string(),
    })
}

// ------------------------------------------------ which branch is taken

#[test]
fn the_first_branch_that_holds_is_carried_out() {
    // Scenarios "The first that holds" and "Else".
    let mut rig = greeting(THREE_BRANCHES);
    rig.fire(&janes("two"));
    assert_eq!(rig.chat(), ["2"]);
    rig.fire(&janes("three"));
    assert_eq!(rig.chat(), ["many"]);
    rig.fire(&janes("one"));
    assert_eq!(rig.chat(), ["1"]);
}

#[test]
fn with_no_branch_and_no_else_nothing_is_carried_out() {
    // Scenario "No branch and no else", and "An empty branch".
    let mut rig = greeting("if $ev.text == one\nsay 1\nend if\nsay after");
    rig.fire(&janes("two"));
    assert_eq!(rig.chat(), ["after"]);
    rig.fire(&janes("one"));
    assert_eq!(rig.chat(), ["1", "after"]);
    let mut rig = greeting("if $ev.text == quiet\nelse\nsay hello\nend if\nsay after");
    rig.fire(&janes("quiet"));
    assert_eq!(rig.chat(), ["after"]);
    rig.fire(&janes("loud"));
    assert_eq!(rig.chat(), ["hello", "after"]);
    // The block writes no line of its own.
    let lines = rig.log();
    assert!(lines.iter().all(|line| !line.contains("if ")), "{lines:?}");
}

#[test]
fn a_condition_that_is_not_decided_passes_on() {
    // Scenario "Not decided".
    let mut rig = Rig::new();
    rig.ok("scripts event request:script");
    rig.ok("scripts param banned type set<Avatar>");
    rig.ok("scripts param banned add \"John Roe\"");
    rig.act_lines(
        "scripts",
        "if $ev.sender.person in $params.banned\ndecline $ev\nelse\naccept $ev\nend if",
    )
    .unwrap();
    rig.ok("scripts enable");
    let request: perms::Request = asked(object(ball(), group_owned()), script(ball(), ANIM));
    let event = rig.waits(request, &[]);
    rig.fire(&event);
    let answered = rig.answered();
    assert_eq!(answered.len(), 1);
    assert!(answered[0].1.starts_with("accept"), "{answered:?}");
}

#[test]
fn nested_blocks_are_carried_out_with_their_branch() {
    // Scenario "Nested".
    let mut rig = greeting("if $ev.text starts !\nif $ev.text starts !!\nsay loud\nelse\nsay command\nend if\nend if\nsay done");
    rig.fire(&janes("!go"));
    assert_eq!(rig.chat(), ["command", "done"]);
    rig.fire(&janes("!!go"));
    assert_eq!(rig.chat(), ["loud", "done"]);
    rig.fire(&janes("go"));
    assert_eq!(rig.chat(), ["done"]);
}

// ---------------------------------------------- when a condition is read

#[test]
fn a_condition_reads_what_the_commands_before_it_wrote() {
    // Scenario "What the command before wrote".
    let mut rig = Rig::new();
    rig.global_ok("last type string");
    rig.global_ok("last set nothing");
    rig.ok("greet event im:avatar");
    rig.act_lines("greet", "global last set $ev.text\nif $globals.last == hello\nsay hi\nend if")
        .unwrap();
    rig.ok("greet enable");
    rig.fire(&janes("hello"));
    assert_eq!(rig.chat(), ["hi"]);
}

#[test]
fn a_later_condition_is_not_read() {
    // Scenario "A later condition is not read".
    let mut rig = greeting("if $ev.text == one\nsay 1\nelif $ev.sender.display_name == JD\nsay jd\nend if");
    rig.fire(&janes("one"));
    assert_eq!(rig.chat(), ["1"]);
    assert_eq!(rig.lookups(), [], "the grid is not asked for the display name");
}

#[test]
fn a_condition_waits_for_its_lookup() {
    // Scenario "A condition that waits".
    let mut rig = greeting("if $ev.text == one\nsay 1\nelif $ev.sender.display_name == JD\nsay jd\nend if");
    rig.fire(&janes("two"));
    assert_eq!(rig.chat(), Vec::<String>::new());
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    rig.looked_up(Lookup::Names(jane()), Ok(names("JD")));
    assert_eq!(rig.chat(), ["jd"]);
}

#[test]
fn must_in_a_condition_fails_the_action() {
    // Scenario "Must in a condition".
    let mut rig = greeting("if $ev.sender.display_name.must() == JD\nsay hi\nend if\nsay done");
    rig.log();
    rig.fire(&janes("hello"));
    rig.looked_up(Lookup::Names(jane()), Err("the grid does not answer".to_string()));
    assert_eq!(rig.chat(), Vec::<String>::new());
    let lines = rig.log();
    assert!(lines.iter().any(|line| line.contains("gave up on im:avatar")), "{lines:?}");
    assert_eq!(rig.state("greet"), "enabled");
    // A lookup that fails for `get()` is logged and read as absent: the
    // branch is not taken, and what follows the block is carried out.
    let mut rig = greeting("if $ev.sender.display_name == JD\nsay hi\nend if\nsay done");
    rig.fire(&janes("hello"));
    rig.looked_up(Lookup::Names(jane()), Err("the grid does not answer".to_string()));
    assert_eq!(rig.chat(), ["done"]);
}

// ------------------------------------------------ the commands of a branch

#[test]
fn a_refusal_in_a_branch_ends_the_action() {
    // Scenario "A refusal in a branch".
    let mut rig = greeting("if $ev.text == hi\nim $ev.sender hello\nend if\nsay done");
    rig.refused.push("hello");
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    assert_eq!(rig.chat(), Vec::<String>::new());
    // With `try` it goes on.
    let mut rig = greeting("if $ev.text == hi\ntry im $ev.sender hello\nend if\nsay done");
    rig.refused.push("hello");
    rig.fire(&janes("hi"));
    assert_eq!(rig.chat(), ["done"]);
}

#[test]
fn a_sleep_in_a_branch_waits() {
    let mut rig = greeting("if $ev.text == hi\nsay one\nsleep 5s\nsay two\nend if\nsay done");
    rig.fire(&janes("hi"));
    assert_eq!(rig.chat(), ["one"]);
    rig.later(5);
    rig.carry_out();
    assert_eq!(rig.chat(), ["two", "done"]);
}

// ----------------------------------------------------- what enable checks

#[test]
fn enable_checks_the_conditions_against_the_event() {
    // Scenario "A field the event does not have".
    let mut rig = Rig::new();
    rig.ok("greet event im");
    rig.act_lines("greet", "if $ev.price == 0\nsay free\nend if").unwrap();
    let reason = rig.err("greet enable");
    assert!(reason.contains("`price`"), "{reason}");
    // Scenario "A condition that does not fit": the error of the test.
    let mut filter = Rig::new();
    filter.set(&["greet event im", "greet filter add $ev.text > 5", "greet action say hi"]);
    let tested = filter.err("greet enable");
    let tested = tested.split_once(": ").unwrap().1;
    rig.act_lines("greet", "if $ev.text > 5\nsay big\nend if").unwrap();
    let reason = rig.err("greet enable");
    assert!(reason.contains(tested), "{reason} / {tested}");
}

#[test]
fn enable_checks_every_branch_for_the_event() {
    // Scenarios "A branch that is not checked until enable" and "A
    // message in a branch for every message".
    let mut rig = Rig::new();
    rig.ok("echo event sent:im");
    rig.act_lines("echo", "if $ev.text == hi\nsleep 1s\nelse\nim $ev.to again\nend if")
        .unwrap();
    let reason = rig.err("echo enable");
    assert!(reason.contains("a handler for `sent` sends no instant message"), "{reason}");
    assert!(
        reason.starts_with("the action of `echo`: `if $ev.text == hi`: line 4: `im $ev.to again`: "),
        "{reason}"
    );
}

#[test]
fn a_global_a_condition_names_is_read_by_the_handler() {
    // Scenario "A global an if block names".
    let mut rig = Rig::new();
    rig.global_ok("balls type set<Object>");
    rig.global_ok(&format!("balls add {}", ball()));
    rig.ok("scripts event request:script");
    rig.act_lines("scripts", "if $ev.sender in $globals.balls\naccept $ev\nend if")
        .unwrap();
    rig.ok("scripts enable");
    let reason = rig.global_err("balls delete");
    assert!(
        reason.contains("`scripts`") && reason.contains("handler scripts disable"),
        "{reason}"
    );
}
