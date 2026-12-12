//! Actions written as blocks, nested blocks among them, and the forms of
//! `handler` an action uses on any handler: reading them, showing them,
//! what `enable` asks of them, and carrying them out.

use super::*;

/// The body of the example of `handler-bodies`, "Nested blocks".
const TIMER_BODY: &str = "say \"starting timer\"
handler timer1 event timer
handler timer1 rate pace 1m
handler timer1 action
   say \"tick tock\"
   sleep 1s
   say \"tock tick\"
end action
handler timer1 enable";

impl Rig {
    /// `handler NAME action BODY`, with BODY its one argument.
    fn body(&mut self, name: &str, body: &str) -> Result<String, String> {
        let request = HandlerRequest::On {
            name: name.to_string(),
            form: HandlerForm::Action(vec![body.to_string()]),
        };
        self.handlers.command(request, self.now)
    }

    fn body_ok(&mut self, name: &str, body: &str) -> String {
        self.body(name, body).unwrap_or_else(|reason| panic!("{name}: {reason}"))
    }

    /// The texts said in local chat since the last look.
    fn said_texts(&mut self) -> Vec<String> {
        self.spoken().into_iter().map(|(_, _, _, text)| text).collect()
    }

    /// The clock moves on by `seconds`, and the handlers go on.
    fn on_by(&mut self, seconds: u64) {
        self.later(seconds);
        self.carry_out();
    }

    fn named(&self, name: &str) -> &Handler {
        let found = self.handlers.list.iter().find(|handler| handler.name == name);
        found.unwrap_or_else(|| panic!("no handler {name}"))
    }
}

/// `test` for `im`, which acts on `start`, with the action of the
/// example, enabled.
fn starter() -> Rig {
    let mut rig = Rig::new();
    rig.set(&["test event im", "test filter add $ev.text == start"]);
    rig.body_ok("test", TIMER_BODY);
    rig.ok("test enable");
    rig
}

// ------------------------------------------------------------- reading

#[test]
fn a_block_as_the_one_argument_is_one_command_that_sets_an_action() {
    // Scenario "A block as the one argument" of "Action".
    let mut rig = Rig::new();
    rig.set(&["test event im"]);
    let answer = rig.body_ok("test", "handler timer1 action\nsay tick\nend");
    assert_eq!(answer, "handler test: action: handler timer1 action; say tick; end action");
    let action = &rig.named("test").action;
    assert_eq!(action.len(), 1);
    let Command::Block { handler, words, steps } = &action[0].command else {
        panic!("not a block: {:?}", action[0]);
    };
    assert_eq!((handler, words.len(), steps.len()), (&Target::Named("timer1".into()), 1, 1));
}

#[test]
fn the_example_is_five_commands_the_fourth_a_block_of_three() {
    // Scenario "A handler that sets up a timer" of "Nested blocks".
    let mut rig = Rig::new();
    rig.ok("test event im");
    rig.body_ok("test", TIMER_BODY);
    let action = &rig.named("test").action;
    assert_eq!(action.len(), 5);
    let Command::Block { steps, .. } = &action[3].command else {
        panic!("not a block: {:?}", action[3]);
    };
    assert_eq!(steps.len(), 3);
    // Scenario "Shown" of "A body with blocks shown".
    assert!(
        rig.ok("test show").ends_with(
            "action:\n  say \"starting timer\"\n  handler timer1 event timer\n  handler timer1 rate pace 1m\n  \
             handler timer1 action\n    say \"tick tock\"\n    sleep 1s\n    say \"tock tick\"\n  end action\n  \
             handler timer1 enable"
        ),
        "{}",
        rig.ok("test show")
    );
}

#[test]
fn quotes_and_indentation_of_a_block_are_the_writers() {
    // Scenarios "Quotes inside a block" and "Indented lines".
    let mut rig = Rig::new();
    rig.ok("test event im");
    rig.body_ok("test", "    say \"she said \\\"hi\\\"\"\n\tsay it's \"fine\"");
    let shown = rig.ok("test show");
    assert!(
        shown.ends_with("action:\n  say \"she said \\\"hi\\\"\"\n  say it's fine"),
        "{shown}"
    );
}

#[test]
fn a_line_that_is_no_command_of_an_action_is_refused_with_its_line() {
    // Scenario "A command that is not for an action".
    let mut rig = Rig::new();
    rig.ok("test event im");
    let reason = rig.body("test", "say hi\nhandler t1 action\nsay one\nshutdown\nend").unwrap_err();
    assert!(
        reason.starts_with("line 2 of the action: the block `handler t1 action`, its line 2: `shutdown` is no command"),
        "{reason}"
    );
    assert_eq!(*rig.named("test").action, []);
}

#[test]
fn a_spawned_block_is_refused() {
    // Scenario "A spawned block".
    let mut rig = Rig::new();
    rig.ok("test event im");
    let reason = rig.body("test", "spawn handler timer1 action\nsay hi\nend").unwrap_err();
    assert!(reason.contains("a block is not spawned"), "{reason}");
    let reason = rig.err("test action spawn handler timer1 action say hi");
    assert!(reason.contains("a block is not spawned"), "{reason}");
    // `try` may stand in front of one.
    rig.body_ok("test", "try handler timer1 action\nsay hi\nend");
    assert!(rig
        .ok("test show")
        .ends_with("action:\n  try handler timer1 action\n    say hi\n  end action"));
}

#[test]
fn the_dash_form_is_refused_inside_a_body() {
    // Scenario "Refused inside a body".
    let mut rig = Rig::new();
    rig.ok("test event im");
    let reason = rig.body("test", "say hi\nhandler t1 action -").unwrap_err();
    assert!(reason.contains(body::DASH_FORM), "{reason}");
    assert!(rig.err("test action handler t1 action -").contains(body::DASH_FORM));
}

#[test]
fn a_block_of_one_command_on_the_line_is_shown_as_written() {
    let mut rig = Rig::new();
    rig.ok("test event im");
    assert_eq!(
        rig.ok("test action handler other action im $ev.sender hello"),
        "handler test: action: handler other action im $ev.sender hello"
    );
    rig.ok("test action handler other filter add $ev.text == \"hello there\"");
    assert!(rig
        .ok("test show")
        .ends_with("action:\n  handler other filter add $ev.text == \"hello there\""));
}

#[test]
fn check_step_takes_and_refuses_what_an_action_does() {
    let words = |text: &str| split(text).unwrap();
    assert_eq!(check_step("test", &words("say hi")), Ok(()));
    assert_eq!(check_step("test", &words("handler this pause reset")), Ok(()));
    assert_eq!(check_step("test", &words("handler timer1 action")), Ok(()));
    assert_eq!(check_step("test", &words("try handler timer1 action")), Ok(()));
    assert!(check_step("test", &words("shutdown"))
        .unwrap_err()
        .contains("`shutdown` is no command for an action"));
    assert!(check_step("test", &words("sya hi")).unwrap_err().contains("`sya`"));
    assert!(check_step("test", &words("handler parent action"))
        .unwrap_err()
        .contains("depends on no handler"));
    assert!(check_step("test", &words("handler list action"))
        .unwrap_err()
        .contains("only answers"));
    assert!(check_step("test", &words("handler \"a b\" action"))
        .unwrap_err()
        .contains("cannot be a handler's name"));
}

// ------------------------------------------------------------- enabling

#[test]
fn a_parameter_of_another_handler_that_is_not_there_yet_does_not_stop_enable() {
    // Scenario "A parameter of another handler that is not there yet".
    let mut rig = Rig::new();
    rig.set(&["test event im"]);
    rig.body_ok(
        "test",
        "handler timer1 event timer\nhandler timer1 param n type int\nhandler timer1 param n set 0\nhandler timer1 pause start x",
    );
    assert_eq!(rig.ok("test enable"), "handler test: enabled");
    rig.fire(&johns("go"));
    assert_eq!(rig.handlers.param("timer1", "n"), Some(Some(&Value::Int(0))));
    // `pause start` on a handler with no key is refused when it is
    // carried out.
    let log = rig.log();
    assert!(
        log.iter()
            .any(|line| line.starts_with("handler test: handler timer1 pause start x refused")),
        "{log:?}"
    );
}

#[test]
fn a_block_is_checked_against_its_own_event_when_its_handler_is_enabled() {
    // Scenario "A block checked against its own event".
    let mut rig = Rig::new();
    rig.set(&["test event im"]);
    rig.body_ok(
        "test",
        "handler timer1 event timer\nhandler timer1 rate pace 1m\nhandler timer1 action\nim $ev.sender hi\nend\nhandler timer1 enable",
    );
    assert_eq!(rig.ok("test enable"), "handler test: enabled");
    rig.fire(&johns("go"));
    let log = rig.log();
    let refused = log
        .iter()
        .find(|line| line.starts_with("handler test: handler timer1 enable refused"));
    assert!(refused.is_some_and(|line| line.contains("$ev.sender")), "{log:?}");
    assert_eq!(rig.state("timer1"), "disabled");
}

// ------------------------------------------------------------- firing

#[test]
fn a_handler_made_by_an_action_ticks_every_minute() {
    // Scenario "A handler made by an action" of "Changing handlers in an
    // action", and "Enabled by an action" of "The changes an action makes
    // appear in the operator log".
    let mut rig = starter();
    rig.fire(&johns("hello"));
    assert_eq!(rig.said_texts(), Vec::<String>::new());
    rig.fire(&johns("start"));
    assert_eq!(rig.said_texts(), ["starting timer"]);
    assert_eq!(rig.state("timer1"), "enabled");
    assert!(rig.ok("timer1 show").contains("\npace: 1m\n"));
    assert_eq!(rig.named("timer1").action.len(), 3);
    let log = rig.log();
    for line in [
        "handler test: handler timer1: made, disabled, for timer",
        "handler test: handler timer1: pace 1m",
        "handler test: handler timer1: enabled",
    ] {
        assert!(log.iter().any(|logged| logged == line), "{line}: {log:?}");
    }
    assert!(
        log.iter()
            .any(|line| line.starts_with("handler test: handler timer1: action: say ")),
        "{log:?}"
    );
    // Each minute from the enable: the second line a second after the
    // first.
    for wait in [59, 58] {
        rig.on_by(wait);
        assert_eq!(rig.said_texts(), Vec::<String>::new());
        rig.on_by(1);
        assert_eq!(rig.said_texts(), ["tick tock"]);
        rig.on_by(1);
        assert_eq!(rig.said_texts(), ["tock tick"]);
    }
}

#[test]
fn a_second_firing_fails_where_the_timer_is_enabled() {
    // Scenario "A second firing of the same action".
    let mut rig = starter();
    rig.fire(&johns("start"));
    rig.said_texts();
    rig.log();
    rig.fire(&johns("start"));
    assert_eq!(rig.said_texts(), ["starting timer"]);
    let log = rig.log();
    let refused = log
        .iter()
        .find(|line| line.starts_with("handler test: handler timer1 event timer refused"));
    assert!(refused.is_some_and(|line| line.contains("handler timer1 disable")), "{log:?}");
    assert_eq!(rig.state("timer1"), "enabled");
    assert_eq!(rig.state("test"), "enabled");
}

#[test]
fn this_in_a_nested_block_is_its_own_handler() {
    // Scenario "This in a nested block".
    let mut rig = Rig::new();
    rig.ok("test event im");
    rig.body_ok(
        "test",
        "handler t1 event timer\nhandler t1 rate pace 1m\nhandler t1 action\nsay once\nhandler this disable\nend\nhandler t1 enable",
    );
    rig.ok("test enable");
    rig.fire(&johns("go"));
    rig.on_by(60);
    assert_eq!(rig.said_texts(), ["once"]);
    assert_eq!(rig.state("t1"), "disabled");
    assert_eq!(rig.state("test"), "enabled");
}

#[test]
fn words_of_another_handler_are_taken_as_written() {
    // Scenario "Words taken as written".
    let mut rig = Rig::new();
    rig.set(&[
        "other event im",
        "test event im",
        "test action handler other filter add $ev.text == hello",
        "test enable",
    ]);
    rig.fire(&johns("goodbye"));
    assert!(
        rig.ok("other show").contains("\nfilter:\n  1. $ev.text == hello\n"),
        "{}",
        rig.ok("other show")
    );
}

#[test]
fn a_handler_that_deletes_itself_ends_its_firing() {
    // Scenario "A handler that deletes itself".
    let mut rig = Rig::new();
    rig.set(&["once event im"]);
    rig.body_ok("once", "say bye\nhandler this delete\nsay never");
    rig.ok("once enable");
    rig.fire(&johns("hi"));
    assert_eq!(rig.said_texts(), ["bye"]);
    assert!(rig.err("once show").contains("there is no handler `once`"));
    assert_eq!(rig.ok("list"), "there are no handlers");
    let log = rig.log();
    assert!(log.contains(&"handler once: handler once: deleted".to_string()), "{log:?}");
}

#[test]
fn a_handler_deleted_before_the_one_acting_leaves_it_be() {
    // A firing of `b` deletes `a`, made before it, whose own firing
    // sleeps: `b` goes on, and `a` is gone.
    let mut rig = Rig::new();
    rig.set(&["a event im", "a action sleep 1h", "a enable", "b event im"]);
    rig.body_ok("b", "try handler a delete\nsay after");
    rig.ok("b enable");
    rig.fire(&johns("hi"));
    assert_eq!(rig.said_texts(), ["after"]);
    rig.on_by(2 * HOUR);
    assert_eq!(rig.ok("list"), "b\tim\tenabled");
    rig.fire(&johns("again"));
    assert_eq!(rig.said_texts(), ["after"]);
    let log = rig.log();
    assert!(
        log.iter().any(|line| line.starts_with("handler b: try handler a delete refused")),
        "{log:?}"
    );
}

#[test]
fn a_parameter_of_another_family_is_written_when_the_firing_comes() {
    // Scenarios "A parameter of another family" and "A parameter of
    // another family that is not there".
    let mut rig = Rig::new();
    rig.set(&[
        "other event im",
        "other param seen type set<Avatar>",
        "other param seen add \"Jane Doe\"",
        "greet event im",
        "greet action handler other param seen clear",
        "greet enable",
    ]);
    rig.fire(&johns("hi"));
    assert!(
        rig.ok("other param seen show").starts_with("seen\tset<Avatar>\t0"),
        "{}",
        rig.ok("other param seen show")
    );
    rig.ok("other param seen delete");
    rig.log();
    rig.fire(&johns("hi"));
    let log = rig.log();
    let refused = log
        .iter()
        .find(|line| line.starts_with("handler greet: handler other param seen clear refused"));
    assert!(refused.is_some_and(|line| line.contains("`seen`")), "{log:?}");
}

#[test]
fn the_block_of_the_readme_reads_as_the_quoted_lines() {
    // README, "Actions": the block and the quoted lines give one action.
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet param message type string"]);
    let quoted = rig.ok("greet action \"\n  try im $ev.sender hello\n  im $ev.sender $params.message\n\"");
    let action = rig.named("greet").action.clone();
    let script = "handler greet action\n  try im $ev.sender hello\n  im $ev.sender $params.message\nend\n";
    let read = startup::read(script).unwrap();
    let [(_, _, args)] = &read[..] else {
        panic!("one command: {read:?}")
    };
    assert_eq!(rig.body_ok("greet", &args[3]), quoted);
    assert_eq!(rig.named("greet").action, action);
}

// ------------------------------------------------------- with blocks

#[test]
fn a_body_holds_the_commands_its_dots_stand_for_and_shows_them_in_full() {
    // Scenarios "Shown in full" and "A sleep between touches" of
    // `with-blocks`, and "A comment after a line" of `handler-bodies`.
    let uuid = "1b85a31d-7074-3b45-93c4-791145313286";
    let mut rig = Rig::new();
    rig.ok("sttc event im");
    let body = format!("with touch {uuid} --prim\n. BTN_Free # the free button\nsleep 1s\n. BTN_Free\nsay one # first");
    let answer = rig.body_ok("sttc", &body);
    assert_eq!(
        answer,
        format!("handler sttc: action: touch {uuid} --prim BTN_Free; sleep 1s; touch {uuid} --prim BTN_Free; say one")
    );
    assert!(
        rig.ok("sttc show").ends_with(&format!(
            "action:\n  touch {uuid} --prim BTN_Free\n  sleep 1s\n  touch {uuid} --prim BTN_Free\n  say one"
        )),
        "{}",
        rig.ok("sttc show")
    );
}

#[test]
fn dots_in_a_body_count_its_own_with_blocks() {
    // Scenarios "Dots inside a body", "Outer dots in a body" and "Try in
    // front" of `with-blocks`.
    let mut rig = Rig::new();
    rig.set(&["test event im"]);
    rig.body_ok("test", "with say\ntry . one\nwith two\n.. three\nend with\n. four");
    rig.ok("test enable");
    rig.fire(&johns("go"));
    assert_eq!(rig.said_texts(), ["one", "two three", "four"]);
    assert!(rig.ok("test show").contains("\n  try say one\n"));
    rig.ok("test disable");
    let reason = rig.body("test", "say hi\n. enable").unwrap_err();
    assert!(
        reason.starts_with("line 2 of the action: ") && reason.contains("no `with` block is open in the body"),
        "{reason}"
    );
}

#[test]
fn a_nested_body_opened_with_dots_shows_in_full() {
    // Scenario "The outer blocks after the body", inside an action.
    let mut rig = Rig::new();
    rig.ok("test event im");
    rig.body_ok(
        "test",
        "with handler\nwith timer1\n.. event timer\n.. action\n  with say\n  . tick\nend action\n.. enable",
    );
    assert!(
        rig.ok("test show").ends_with(
            "action:\n  handler timer1 event timer\n  handler timer1 action\n    say tick\n  end action\n  handler timer1 enable"
        ),
        "{}",
        rig.ok("test show")
    );
}

// ------------------------------------------------------------- if blocks

/// The `if` block of "Three branches".
const THREE_BRANCHES: &str = "if $ev.text == one\nsay 1\nelif $ev.text == two\nsay 2\nelse\nsay many\nend if";

#[test]
fn an_if_block_shown() {
    // Scenarios "An if block shown" of `if-blocks` and "An if block in an
    // action" of `event-handlers`.
    let mut rig = Rig::new();
    rig.ok("greet event im");
    rig.body_ok("greet", THREE_BRANCHES);
    let shown = rig.ok("greet show");
    assert!(
        shown.ends_with("action:\n  if $ev.text == one\n    say 1\n  elif $ev.text == two\n    say 2\n  else\n    say many\n  end if"),
        "{shown}"
    );
    rig.body_ok("greet", "if $ev.text == hello\nim $ev.sender hi\nend if");
    assert!(rig
        .ok("greet show")
        .ends_with("action:\n  if $ev.text == hello\n    im $ev.sender hi\n  end if"));
}

#[test]
fn a_condition_is_not_shown_as_written() {
    // Scenario "Not as written".
    let mut rig = Rig::new();
    rig.ok("greet event im");
    rig.body_ok("greet", "if ! $ev.text == one || $ev.text == two\nsay hi\nend if");
    let shown = rig.ok("greet show");
    assert!(shown.contains("\n  if not $ev.text == one or $ev.text == two\n"), "{shown}");
}

#[test]
fn an_if_block_on_one_line_and_in_a_nested_block() {
    // Scenario "On one line" of `handler-bodies`.
    let mut rig = Rig::new();
    rig.ok("greet event im");
    let answer = rig.body_ok("greet", "if $ev.text == hello\nsay hi\nelse\nsay what");
    assert!(answer.ends_with("if $ev.text == hello; say hi; else; say what; end if"), "{answer}");
    // Scenario "An if block in a nested block".
    rig.ok("test event im");
    rig.body_ok(
        "test",
        "handler timer1 action\nif $globals.ticks > 3\nhandler this disable\nend if\nend action",
    );
    let shown = rig.ok("test show");
    assert!(
        shown
            .ends_with("action:\n  handler timer1 action\n    if $globals.ticks > 3\n      handler this disable\n    end if\n  end action"),
        "{shown}"
    );
}

#[test]
fn a_call_is_shown_with_call() {
    let mut rig = Rig::new();
    rig.ok("greet event im");
    rig.body_ok("greet", "call wave $ev.sender\nspawn call twice\ntry call twice");
    let shown = rig.ok("greet show");
    assert!(
        shown.ends_with("action:\n  call wave $ev.sender\n  spawn call twice\n  try call twice"),
        "{shown}"
    );
    // A word that is no command, while there is no such sub.
    let reason = rig.body("greet", "wave $ev.sender").unwrap_err();
    assert!(
        reason.contains("`wave` is no command for an action") && reason.contains("`call NAME ARG...`"),
        "{reason}"
    );
}

#[test]
fn a_sub_is_not_defined_by_an_action() {
    // Scenario "A sub is not defined by an action".
    let mut rig = Rig::new();
    rig.ok("greet event im");
    let reason = rig.body("greet", "sub inner\nsay hi\nend sub").unwrap_err();
    assert!(reason.contains("`sub`") && reason.contains("outside every block"), "{reason}");
    let reason = rig.body("greet", "sub list").unwrap_err();
    assert!(reason.contains("`sub` is no command for an action"), "{reason}");
}

#[test]
fn the_lines_of_a_branch_are_checked_as_lines_of_the_action() {
    // Scenario "A command for no branch".
    let mut rig = Rig::new();
    rig.ok("greet event im");
    let reason = rig.body("greet", "say one\nif $ev.text == one\nshutdown\nend if").unwrap_err();
    assert!(reason.starts_with("line 2 of the action: line 2 of the `if` block:"), "{reason}");
    assert!(reason.contains("`shutdown` is no command for an action"), "{reason}");
    // Scenario "A bracket not closed".
    let reason = rig.body("greet", "if ( $ev.text == one\nsay 1").unwrap_err();
    assert!(reason.contains("a `)` is missing"), "{reason}");
    // The step check of `rslbot ctl` reads conditions too.
    assert!(check_step("greet", &split("if ( $ev.text == one").unwrap())
        .unwrap_err()
        .contains("a `)` is missing"));
    assert_eq!(check_step("greet", &split("elif $ev.text == two").unwrap()), Ok(()));
    assert_eq!(check_step("greet", &split("else").unwrap()), Ok(()));
    assert!(check_step("greet", &split("sub wave").unwrap()).is_err());
    // In a sub, `this` names no handler.
    assert!(check_step("", &split("handler this disable").unwrap())
        .unwrap_err()
        .contains("names no handler"));
}

#[test]
fn a_body_of_no_handler_reads_no_event_and_no_parent() {
    // What a sub's body, or a top-level `if` block, is refused.
    for line in [
        "say $ev.text",
        "say $\"hi ${ev.sender.name}\"",
        "say $parent.params.greeting",
        "im ${grid.avatars.by_name($ev.text)} hi",
    ] {
        let reason = check_step("", &split(line).unwrap()).expect_err(line);
        assert!(reason.contains("stands outside every handler"), "{line}: {reason}");
    }
    let script = ["if $ev.text == hi\nsay hi\nend if".to_string()];
    let reason = Handlers::read_action_in(Body { own: "", subs: &[] }, &script).unwrap_err();
    assert!(reason.contains("`$ev` stands outside every handler"), "{reason}");
    // In a handler, as before.
    assert_eq!(check_step("greet", &split("say $ev.text").unwrap()), Ok(()));
    assert_eq!(check_step("", &split("say $params.greeting").unwrap()), Ok(()));
}
