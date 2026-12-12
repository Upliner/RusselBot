//! Subs: defining, replacing, listing, showing and deleting them, what a
//! definition checks, and the calls of handlers and of other subs.

use super::*;
use russel_core::events::{Found, Lookup};
use russel_protocol::names::Names;

impl Rig {
    /// Defines a sub as the block `sub OPENING` with these lines would.
    fn sub(&mut self, opening: &str, lines: &[&str]) -> Result<String, String> {
        let mut words = opening.split(' ').map(str::to_string);
        let name = words.next().unwrap();
        let request = SubRequest::Define {
            name,
            params: words.collect(),
            body: lines.join("\n"),
        };
        self.handlers.sub_command(request)
    }

    fn sub_ok(&mut self, opening: &str, lines: &[&str]) -> String {
        self.sub(opening, lines).unwrap_or_else(|reason| panic!("sub {opening}: {reason}"))
    }

    fn sub_err(&mut self, opening: &str, lines: &[&str]) -> String {
        match self.sub(opening, lines) {
            Err(reason) => reason,
            Ok(answer) => panic!("sub {opening}: expected an error, got: {answer}"),
        }
    }

    /// Carries out `sub LINE`, split as the startup script splits it.
    fn sub_line(&mut self, line: &str) -> Result<String, String> {
        let args = split(&format!("sub {line}")).unwrap();
        match Request::decode(request_line(&args).as_bytes())? {
            Request::Sub(request) => self.handlers.sub_command(request),
            other => panic!("{line}: not a sub command: {other:?}"),
        }
    }

    fn subs(&mut self) -> String {
        self.sub_line("list").unwrap()
    }

    /// The texts said in local chat since the last look.
    fn chat_lines(&mut self) -> Vec<String> {
        self.spoken().into_iter().map(|(_, _, _, text)| text).collect()
    }
}

/// The sub `wave` of "A sub block".
fn waving() -> Rig {
    let mut rig = Rig::new();
    rig.sub_ok("wave who:Avatar", &["anim play \"Animations/Wave\"", "im $params.who hello"]);
    rig
}

// ------------------------------------------------------------ defining

#[test]
fn a_sub_block_defines_the_sub() {
    // Scenarios "A sub block" and "Replaced".
    let mut rig = Rig::new();
    assert_eq!(
        rig.sub("wave who:Avatar", &["anim play \"Animations/Wave\"", "im $params.who hello"]),
        Ok("sub wave: defined, 2 commands".to_string())
    );
    rig.sub_ok("twice", &["say one", "say two"]);
    assert_eq!(rig.subs(), "wave who:Avatar\ntwice");
    assert_eq!(
        rig.sub("wave who:Avatar", &["im $params.who hi"]),
        Ok("sub wave: replaced, 1 command".to_string())
    );
    assert_eq!(rig.subs(), "wave who:Avatar\ntwice");
    assert_eq!(
        rig.sub_line("wave show"),
        Ok("sub wave who:Avatar\n  im $params.who hi\nend sub".to_string())
    );
}

#[test]
fn a_sub_in_one_command() {
    // Scenario "One line", as the socket hands it over.
    let mut rig = Rig::new();
    assert_eq!(
        rig.sub_line("hello who:Avatar \"im $params.who hello\""),
        Ok("sub hello: defined, 1 command".to_string())
    );
    assert_eq!(
        rig.sub_line("hello show"),
        Ok("sub hello who:Avatar\n  im $params.who hello\nend sub".to_string())
    );
}

#[test]
fn subs_are_not_saved() {
    // Scenario "After a restart": a bot starts with no sub.
    let mut rig = waving();
    assert_eq!(rig.subs(), "wave who:Avatar");
    let mut restarted = Rig::new();
    assert_eq!(restarted.subs(), "there are no subs; `sub NAME PARAM... BODY` defines one");
}

#[test]
fn the_name_of_a_sub() {
    // Scenarios "A command's name" and "Bad name".
    let mut rig = Rig::new();
    let reason = rig.sub_line("say text:string \"say $params.text\"").unwrap_err();
    assert!(reason.contains("`say` is a command"), "{reason}");
    let reason = rig.sub_line("\"my sub\" \"say hi\"").unwrap_err();
    assert!(reason.contains("letters, digits, `_` and `-`"), "{reason}");
    // Scenario "A word of a block".
    for word in ["for", "local", "locals", "return"] {
        let reason = rig.sub_line(&format!("{word} \"say hi\"")).unwrap_err();
        assert!(reason.contains(&format!("`{word}`")), "{reason}");
    }
    assert_eq!(rig.subs(), "there are no subs; `sub NAME PARAM... BODY` defines one");
}

#[test]
fn the_parameters_of_a_sub() {
    // Scenarios "Two parameters", "A set" and "One name twice".
    let mut rig = Rig::new();
    rig.sub_ok("invite av:Avatar group:Group", &["group invite $params.group $params.av"]);
    assert_eq!(rig.subs(), "invite av:Avatar group:Group");
    rig.sub_ok("greet avis:set<Avatar>", &["say hi"]);
    assert_eq!(rig.subs(), "invite av:Avatar group:Group\ngreet avis:set<Avatar>");
    // Scenario "A list of positions".
    let reason = rig.sub_err("visit spots:list<Vector>", &["say hi"]);
    assert!(reason.contains("a list and a set hold no `Vector`"), "{reason}");
    let reason = rig.sub_err("pair a:int a:int", &["say hi"]);
    assert!(reason.contains("`a`"), "{reason}");
    let reason = rig.sub_err("pair a:number", &["say hi"]);
    assert!(reason.contains("`a:number`"), "{reason}");
    // A sub may have none.
    rig.sub_ok("hi", &["say hi"]);
}

#[test]
fn the_commands_of_a_sub() {
    // Scenario "Not for a sub".
    let mut rig = Rig::new();
    let reason = rig.sub_err("save", &["say saving", "persist"]);
    assert!(reason.starts_with("line 2 of the sub `save`: "), "{reason}");
    assert!(
        reason.contains("`persist` is no command for an action") && reason.contains(ACTION_COMMANDS),
        "{reason}"
    );
    // `if` blocks and calls are commands of a sub.
    rig.sub_ok("twice", &["say one", "say two"]);
    rig.sub_ok("maybe n:int", &["if $params.n > 1", "call twice", "else", "twice", "end if"]);
    assert_eq!(
        rig.sub_line("maybe show"),
        Ok("sub maybe n:int\n  if $params.n > 1\n    call twice\n  else\n    call twice\n  end if\nend sub".to_string())
    );
}

#[test]
fn a_sub_has_no_event_and_no_handler() {
    // Scenarios "The event in a sub", "This in a sub" and "This in a block
    // inside a sub".
    let mut rig = Rig::new();
    let reason = rig.sub_err("hello", &["im $ev.sender hello"]);
    assert!(reason.contains("`$ev`") && reason.contains("no event"), "{reason}");
    let reason = rig.sub_err("stop", &["handler this disable"]);
    assert!(reason.contains("a sub has no event and no handler"), "{reason}");
    let reason = rig.sub_err("told", &["say $parent.params.text"]);
    assert!(reason.contains("`$parent.params`"), "{reason}");
    rig.sub_ok(
        "ticker",
        &[
            "handler tick event timer",
            "handler tick action",
            "handler this disable",
            "end action",
        ],
    );
    assert_eq!(
        rig.sub_line("ticker show"),
        Ok("sub ticker\n  handler tick event timer\n  handler tick action\n    handler this disable\n  end action\nend sub".to_string())
    );
}

#[test]
fn the_parameters_in_the_body_of_a_sub() {
    // Scenario "No such parameter".
    let mut rig = Rig::new();
    let reason = rig.sub_err("tell who:Avatar", &["say $params.text"]);
    assert!(
        reason.contains("`text`") && reason.contains("the sub `tell` has no parameter"),
        "{reason}"
    );
    // A field after an avatar parameter.
    rig.sub_ok("named who:Avatar", &["say $params.who.name"]);
}

#[test]
fn a_sub_is_checked_as_it_is_defined() {
    // Scenarios "A type that does not fit", "A global that is not there"
    // and "A handler that is not there yet".
    let mut rig = Rig::new();
    let reason = rig.sub_err("wait n:int", &["sleep $params.n"]);
    assert!(reason.contains("`int`") && reason.contains("`duration`"), "{reason}");
    let reason = rig.sub_err("motd", &["say $globals.motd"]);
    assert!(reason.contains("`motd`") && reason.contains("global motd type"), "{reason}");
    rig.sub_ok("start", &["handler timer1 enable"]);
    // A condition is checked as a filter test.
    let reason = rig.sub_err("big text:string", &["if $params.text > 5", "say big", "end if"]);
    assert!(reason.contains("$params.text > 5"), "{reason}");
}

#[test]
fn no_cycle_of_calls() {
    // Scenarios "Itself" and "Through another".
    let mut rig = Rig::new();
    let reason = rig.sub_err("again", &["call again"]);
    assert!(reason.contains("`again` calls `again`"), "{reason}");
    rig.sub_ok("b", &["say b"]);
    rig.sub_ok("a", &["call b"]);
    let reason = rig.sub_err("b", &["call a"]);
    assert!(reason.contains("`b` calls `a`, which calls `b`"), "{reason}");
    assert_eq!(rig.sub_line("b show"), Ok("sub b\n  say b\nend sub".to_string()));
}

#[test]
fn a_called_sub_is_there_and_its_arguments_fit() {
    let mut rig = waving();
    let reason = rig.sub_err("greet", &["call hello \"Jane Doe\""]);
    assert!(reason.contains("there is no sub `hello`; `sub list`"), "{reason}");
    rig.sub_ok("greet", &["call wave \"Jane Doe\""]);
    let reason = rig.sub_err("greet", &["call wave"]);
    assert!(
        reason.contains("`wave` takes 1 argument, `wave who:Avatar`: `who` is not given"),
        "{reason}"
    );
    let reason = rig.sub_err("count n:int", &["call wave $params.n"]);
    assert!(reason.contains("`who`") && reason.contains("`int`"), "{reason}");
    // A change to `wave` that `greet` no longer fits is refused.
    let reason = rig.sub_err("wave who:Avatar text:string", &["im $params.who $params.text"]);
    assert!(
        reason.contains("the sub `greet`, which calls `wave`") && reason.contains("`text`"),
        "{reason}"
    );
}

// ------------------------------------------------ listing and showing

#[test]
fn listing_the_subs() {
    // Scenario "Two subs".
    let mut rig = Rig::new();
    assert_eq!(rig.subs(), "there are no subs; `sub NAME PARAM... BODY` defines one");
    rig.sub_ok("wave who:Avatar", &["im $params.who hello"]);
    rig.sub_ok("twice", &["say one", "say two"]);
    assert_eq!(rig.subs(), "wave who:Avatar\ntwice");
}

#[test]
fn showing_a_sub() {
    // Scenario "Shown".
    let mut rig = Rig::new();
    rig.sub_ok("wave who:Avatar", &["with im $params.who", ". hello # first"]);
    assert_eq!(
        rig.sub_line("wave show"),
        Ok("sub wave who:Avatar\n  im $params.who hello\nend sub".to_string())
    );
    let reason = rig.sub_line("hello show").unwrap_err();
    assert!(reason.contains("`sub list`"), "{reason}");
}

// ------------------------------------------------------------- deleting

#[test]
fn deleting_a_sub() {
    // Scenario "Deleted", and a sub another calls.
    let mut rig = waving();
    rig.sub_ok("greet", &["call wave \"Jane Doe\""]);
    let reason = rig.sub_line("wave delete").unwrap_err();
    assert!(reason.contains("the sub `greet` calls `wave`"), "{reason}");
    assert_eq!(rig.sub_line("greet delete"), Ok("sub greet: deleted".to_string()));
    assert_eq!(rig.sub_line("wave delete"), Ok("sub wave: deleted".to_string()));
    assert_eq!(rig.subs(), "there are no subs; `sub NAME PARAM... BODY` defines one");
    assert!(rig.sub_line("wave delete").unwrap_err().contains("`sub list`"));
}

// ------------------------------------------------------- carrying out

/// `greet` for `im:avatar` with this action, enabled.
fn calling(rig: &mut Rig, action: &str) {
    rig.ok("greet event im:avatar");
    rig.ok(&format!("greet action {action}"));
    rig.ok("greet enable");
}

/// The instant messages sent since the last look: the recipient and the
/// text.
fn ims(rig: &mut Rig) -> Vec<(String, String)> {
    std::mem::take(&mut rig.done)
        .into_iter()
        .map(|(_, to, text, _)| (to, text))
        .collect()
}

#[test]
fn a_call_with_a_value_of_the_firing() {
    // Scenarios "A parameter as a value" and "A value of the firing".
    let mut rig = Rig::new();
    rig.sub_ok("hello who:Avatar", &["im $params.who hello"]);
    calling(&mut rig, "call hello $ev.sender");
    rig.fire(&janes("hi"));
    assert_eq!(ims(&mut rig), [(jane().to_string(), "hello".to_string())]);
    // Written without `call`, as the sub is there.
    rig.ok("greet disable");
    rig.ok("greet action hello $ev.sender");
    assert!(rig.ok("greet show").ends_with("action:\n  call hello $ev.sender"));
}

#[test]
fn a_call_with_a_written_value() {
    let mut rig = Rig::new();
    rig.sub_ok("hello who:Avatar", &["im $params.who hello"]);
    calling(&mut rig, "call hello \"Jane Doe\"");
    rig.fire(&johns("hi"));
    assert_eq!(ims(&mut rig), [("Jane Doe".to_string(), "hello".to_string())]);
}

#[test]
fn an_argument_of_another_type_is_refused_by_enable() {
    // Scenario "A value of another type".
    let mut rig = Rig::new();
    rig.sub_ok("hello who:Avatar", &["im $params.who hello"]);
    rig.ok("greet event im:avatar");
    rig.ok("greet action call hello $ev.text");
    let reason = rig.err("greet enable");
    assert!(
        reason.contains("`who`") && reason.contains("`string`") && reason.contains("`Avatar`"),
        "{reason}"
    );
}

#[test]
fn a_call_of_a_sub_that_is_not_there_yet() {
    // Scenarios "Defined later" and "Still not there".
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    rig.ok("greet action call hello $ev.sender");
    let reason = rig.err("greet enable");
    assert!(reason.contains("`hello`") && reason.contains("`sub list`"), "{reason}");
    rig.sub_ok("hello who:Avatar", &["im $params.who hello"]);
    rig.ok("greet enable");
}

#[test]
fn a_refusal_inside_a_sub_refuses_the_call() {
    // Scenario "Refused inside".
    let mut rig = Rig::new();
    rig.sub_ok(
        "hello who:Avatar",
        &["im $params.who one", "im $params.who two", "im $params.who three"],
    );
    rig.ok("greet event im:avatar");
    rig.ok("greet action \"call hello $ev.sender\nsay done\"");
    rig.ok("greet enable");
    rig.refused.push("two");
    rig.log();
    rig.fire(&janes("hi"));
    let sent: Vec<String> = ims(&mut rig).into_iter().map(|(_, text)| text).collect();
    assert_eq!(sent, ["one", "two"]);
    assert_eq!(rig.chat_lines(), Vec::<String>::new());
    let lines = rig.log();
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("handler greet: hello: line 2: im ") && line.contains("refused")),
        "{lines:?}"
    );
    // With `try` the action goes on after the call.
    rig.ok("greet disable");
    rig.ok("greet action \"try call hello $ev.sender\nsay done\"");
    rig.ok("greet enable");
    rig.fire(&janes("hi"));
    assert_eq!(ims(&mut rig).len(), 2);
    assert_eq!(rig.chat_lines(), ["done"]);
}

#[test]
fn a_try_inside_a_sub_lets_its_command_go() {
    let mut rig = Rig::new();
    rig.sub_ok("hello who:Avatar", &["try im $params.who one", "im $params.who two"]);
    calling(&mut rig, "call hello $ev.sender");
    rig.refused.push("one");
    rig.fire(&janes("hi"));
    assert_eq!(ims(&mut rig).len(), 2);
}

#[test]
fn a_call_carries_out_the_sub_as_it_was_when_it_started() {
    // Scenario "Changed meanwhile".
    let mut rig = Rig::new();
    rig.sub_ok("hello", &["sleep 5s", "say old"]);
    calling(&mut rig, "call hello");
    rig.fire(&janes("hi"));
    rig.sub_ok("hello", &["say new"]);
    rig.later(5);
    rig.carry_out();
    assert_eq!(rig.chat_lines(), ["old"]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.chat_lines(), ["new"]);
}

#[test]
fn disable_ends_a_call_that_sleeps() {
    // Scenario "Disabled during a call".
    let mut rig = Rig::new();
    rig.sub_ok("hello", &["sleep 5s", "say late"]);
    calling(&mut rig, "call hello");
    rig.fire(&janes("hi"));
    rig.ok("greet disable");
    rig.later(5);
    rig.carry_out();
    assert_eq!(rig.chat_lines(), Vec::<String>::new());
}

#[test]
fn an_if_block_in_a_sub_reads_its_parameters() {
    // Scenario "A parameter in a condition" of `if-blocks`.
    let mut rig = Rig::new();
    rig.sub_ok(
        "greet who:Avatar",
        &["if $params.who in $friends", "im $params.who \"hi friend\"", "end if"],
    );
    calling(&mut rig, "call greet $ev.sender");
    rig.sight.friends = Some(vec![jane()]);
    rig.fire(&janes("hi"));
    assert_eq!(ims(&mut rig), [(jane().to_string(), "hi friend".to_string())]);
    rig.fire(&johns("hi"));
    assert_eq!(ims(&mut rig), []);
}

#[test]
fn a_block_inside_a_sub_reads_this_as_its_own_handler() {
    // Scenario "This in a block inside a sub".
    let mut rig = Rig::new();
    rig.sub_ok(
        "ticker",
        &[
            "handler tick event timer",
            "handler tick action",
            "handler this disable",
            "end action",
        ],
    );
    calling(&mut rig, "call ticker");
    rig.fire(&janes("hi"));
    assert!(
        rig.ok("tick show").ends_with("action:\n  handler this disable"),
        "{}",
        rig.ok("tick show")
    );
}

#[test]
fn a_command_on_a_handler_that_is_not_there_is_refused_as_it_is_carried_out() {
    // Scenario "A handler that is not there yet".
    let mut rig = Rig::new();
    rig.sub_ok("start", &["handler timer1 enable"]);
    calling(&mut rig, "call start");
    rig.log();
    rig.fire(&janes("hi"));
    let lines = rig.log();
    assert!(
        lines.iter().any(|line| line.contains("start: line 1:") && line.contains("timer1")),
        "{lines:?}"
    );
}

// ---------------------------------------------------- what enable checks

#[test]
fn enable_checks_the_commands_a_call_reaches() {
    // Scenario "A message for every message, through a sub".
    let mut rig = Rig::new();
    rig.sub_ok("hello who:Avatar", &["im $params.who hello"]);
    rig.sub_ok("twice who:Avatar", &["call hello $params.who", "call hello $params.who"]);
    rig.ok("echo event sent:im");
    rig.ok("echo action call twice $ev.to");
    let reason = rig.err("echo enable");
    assert!(reason.contains("a handler for `sent` sends no instant message"), "{reason}");
    assert!(reason.contains("the sub `twice`") && reason.contains("the sub `hello`"), "{reason}");
    // Scenario "A movement through a sub" of `event-handlers`.
    rig.sub_ok("goto spot:Vector region:string", &["tp $params.spot $params.region"]);
    rig.ok("back event moved:tp");
    rig.ok("back action call goto \"128 128 25\" Club");
    let reason = rig.err("back enable");
    assert!(reason.contains("`goto`") && reason.contains("`moved`"), "{reason}");
}

#[test]
fn a_global_read_through_a_sub_is_read_by_the_handler() {
    // Scenario "A global read through a sub".
    let mut rig = Rig::new();
    rig.global_ok("motd type string");
    rig.global_ok("motd set welcome");
    rig.sub_ok("tell who:Avatar", &["im $params.who $globals.motd"]);
    calling(&mut rig, "call tell $ev.sender");
    let reason = rig.global_err("motd delete");
    assert!(reason.contains("`greet`") && reason.contains("handler greet disable"), "{reason}");
    rig.fire(&janes("hi"));
    assert_eq!(ims(&mut rig), [(jane().to_string(), "welcome".to_string())]);
    rig.ok("greet disable");
    rig.global_ok("motd delete");
}

#[test]
fn changing_a_sub_that_an_enabled_handler_calls() {
    // Scenarios "A parameter more" and "Only disabled callers".
    let mut rig = Rig::new();
    rig.sub_ok("hello who:Avatar", &["im $params.who hello"]);
    calling(&mut rig, "call hello $ev.sender");
    let reason = rig.sub_err("hello who:Avatar text:string", &["im $params.who $params.text"]);
    assert!(
        reason.contains("`greet`") && reason.contains("`text`") && reason.contains("handler greet disable"),
        "{reason}"
    );
    assert_eq!(
        rig.sub_line("hello show"),
        Ok("sub hello who:Avatar\n  im $params.who hello\nend sub".to_string())
    );
    rig.ok("greet disable");
    rig.sub_ok("hello who:Avatar text:string", &["im $params.who $params.text"]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`text`"), "{reason}");
}

#[test]
fn a_sub_an_enabled_handler_calls_is_not_deleted() {
    // Scenario "Called by an enabled handler", through another sub too.
    let mut rig = Rig::new();
    rig.sub_ok("hello who:Avatar", &["im $params.who hello"]);
    calling(&mut rig, "call hello $ev.sender");
    let reason = rig.sub_line("hello delete").unwrap_err();
    assert!(reason.contains("`greet`") && reason.contains("handler greet disable"), "{reason}");
    rig.ok("greet disable");
    rig.sub_ok("twice who:Avatar", &["call hello $params.who", "call hello $params.who"]);
    rig.ok("greet action call twice $ev.sender");
    rig.ok("greet enable");
    rig.sub_ok("hello who:Avatar", &["im $params.who hi"]);
    let reason = rig.sub_line("twice delete").unwrap_err();
    assert!(reason.contains("`greet`"), "{reason}");
    rig.fire(&janes("hi"));
    assert_eq!(ims(&mut rig).len(), 2);
}

// -------------------------------------------------------- spawned calls

#[test]
fn a_spawned_call_goes_on_by_itself() {
    // Scenario "Spawned in an action".
    let mut rig = Rig::new();
    rig.sub_ok("wave who:Avatar", &["sleep 5s", "im $params.who wave"]);
    rig.ok("greet event im:avatar");
    rig.ok("greet action \"spawn call wave $ev.sender\nsay done\"");
    rig.ok("greet enable");
    rig.fire(&janes("hi"));
    assert_eq!(rig.chat_lines(), ["done"]);
    assert_eq!(ims(&mut rig), []);
    // The handler is free for the next firing meanwhile.
    rig.fire(&janes("again"));
    assert_eq!(rig.chat_lines(), ["done"]);
    rig.later(5);
    rig.carry_out();
    assert_eq!(ims(&mut rig).len(), 2);
}

#[test]
fn a_spawned_call_refused_after_the_action_went_on() {
    // Scenario "Refused after it went on".
    let mut rig = Rig::new();
    rig.sub_ok("wave who:Avatar", &["sleep 5s", "im $params.who wave", "say after"]);
    rig.ok("greet event im:avatar");
    rig.ok("greet action \"spawn call wave $ev.sender\nsay done\"");
    rig.ok("greet enable");
    rig.refused.push("wave");
    rig.fire(&janes("hi"));
    assert_eq!(rig.chat_lines(), ["done"]);
    rig.log();
    rig.later(5);
    rig.carry_out();
    assert_eq!(rig.chat_lines(), Vec::<String>::new());
    let lines = rig.log();
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("handler greet: wave: line 2: im ") && line.contains("refused")),
        "{lines:?}"
    );
    assert_eq!(rig.state("greet"), "enabled");
}

#[test]
fn a_spawned_call_reads_its_arguments_when_it_is_spawned() {
    let mut rig = Rig::new();
    rig.global_ok("text type string");
    rig.global_ok("text set first");
    rig.sub_ok("later text:string", &["sleep 5s", "say $params.text"]);
    rig.ok("greet event im:avatar");
    rig.ok("greet action \"spawn call later $globals.text\nglobal text set second\"");
    rig.ok("greet enable");
    rig.fire(&janes("hi"));
    rig.later(5);
    rig.carry_out();
    assert_eq!(rig.chat_lines(), ["first"]);
}

// ------------------------------------------------- the request's example

/// The sub of the request, as it was written: `end sub` closes its `if`.
const INVITE: &str = "sub invite_if_name_matches av:Avatar name:string
    if $params.av.name == $params.name
        group invite MyGroup $params.av
end sub";

#[test]
fn the_example_of_the_request() {
    let mut rig = Rig::new();
    let lines = russel_core::startup::parse(INVITE).unwrap();
    assert_eq!(lines.len(), 1);
    match &lines[0].request {
        Request::Sub(request) => rig.handlers.sub_command(request.clone()).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        rig.sub_line("invite_if_name_matches show"),
        Ok(
            "sub invite_if_name_matches av:Avatar name:string\n  if $params.av.name == $params.name\n    \
            group invite MyGroup $params.av\n  end if\nend sub"
                .to_string()
        )
    );
    rig.ok("greet event im:avatar");
    rig.ok("greet action spawn call invite_if_name_matches $ev.sender \"Jane Doe\"");
    rig.ok("greet enable");
    rig.fire(&janes("hi"));
    rig.fire(&johns("hi"));
    // The name of a parameter is looked up as `into<Avatar>()` would.
    assert_eq!(rig.lookups(), [Lookup::Names(jane()), Lookup::Names(john())]);
    for (id, legacy) in [(jane(), "Jane Doe"), (john(), "John Roe")] {
        let names = Names {
            legacy: legacy.to_string(),
            display: legacy.to_string(),
        };
        rig.looked_up(Lookup::Names(id), Ok(Found::Names(names)));
    }
    let invited: Vec<String> = std::mem::take(&mut rig.given)
        .into_iter()
        .map(|(handler, request)| match request {
            Request::Group(GroupRequest::Invite { group, avatar }) => format!("{handler}: {group} {avatar}"),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(invited, [format!("greet: MyGroup {}", jane())]);
}

// ------------------------------------------- lists and sets as arguments

/// The sub `greet` of the request: an IM to each avatar of a set.
fn greeting_subscribers() -> Rig {
    let mut rig = Rig::new();
    let body = [
        "for av in $params.avis",
        "im $locals.av \"Greetings to our faithful subscriber\"",
        "end for",
    ];
    rig.sub_ok("greet avis:set<Avatar>", &body);
    rig
}

/// The recipients of the IMs sent since the last look.
fn greeted(rig: &mut Rig) -> Vec<String> {
    ims(rig).into_iter().map(|(to, _)| to).collect()
}

#[test]
fn a_local_set_handed_to_a_sub() {
    // Scenario "A local set" of "A list or a set as an argument".
    let mut rig = greeting_subscribers();
    rig.ok("tell event im:avatar");
    let action = [
        "local subscribe_list type set<Avatar>",
        "local subscribe_list add \"Bob\" \"Alice\"",
        "call greet $locals.subscribe_list",
    ];
    rig.ok(&format!("tell action \"{}\"", action.join("\n").replace('"', "\\\"")));
    rig.ok("tell enable");
    rig.fire(&janes("hi"));
    // As written: the grid's lookup makes `Bob Resident` of `Bob`.
    assert_eq!(greeted(&mut rig), ["Bob", "Alice"]);
}

#[test]
fn a_global_set_handed_to_a_sub() {
    // Scenario "Over a parameter" of `for-blocks`.
    let mut rig = greeting_subscribers();
    rig.global_ok("subscribers type set<Avatar>");
    rig.global_ok("subscribers add \"Jane Doe\" \"John Roe\"");
    calling(&mut rig, "call greet $globals.subscribers");
    rig.fire(&janes("hi"));
    assert_eq!(greeted(&mut rig), ["Jane Doe", "John Roe"]);
}

#[test]
fn the_avatars_nearby_handed_to_a_sub() {
    // Scenario "The avatars nearby".
    let mut rig = greeting_subscribers();
    calling(&mut rig, "call greet $nearby.avatars");
    rig.sight.nearby = Some(vec![jane(), john()]);
    rig.fire(&janes("hi"));
    assert_eq!(ims(&mut rig).len(), 2);
}

#[test]
fn a_list_of_another_element_type_is_refused() {
    // Scenario "Another element type".
    let mut rig = greeting_subscribers();
    rig.ok("greet2 event im:avatar");
    rig.ok("greet2 action call greet $groups");
    let reason = rig.err("greet2 enable");
    assert!(
        reason.contains("`avis`") && reason.contains("`Group`") && reason.contains("`Avatar`"),
        "{reason}"
    );
    // A word written out, and a value that is no list.
    rig.ok("greet2 action call greet \"Jane Doe\"");
    let reason = rig.err("greet2 enable");
    assert!(reason.contains("`avis`") && reason.contains("a `$` value"), "{reason}");
    rig.ok("greet2 action call greet $ev.sender");
    let reason = rig.err("greet2 enable");
    assert!(reason.contains("`avis`") && reason.contains("no list"), "{reason}");
}

#[test]
fn a_list_handed_to_a_set_keeps_each_element_once() {
    // Scenario "A list for a set" of "What a list argument hands the sub".
    let mut rig = Rig::new();
    rig.global_ok("words type list<string>");
    rig.global_ok("words add yes no yes");
    rig.sub_ok("tell ws:set<string>", &["say $\"${params.ws.count()}\""]);
    rig.sub_ok("tell_all ws:list<string>", &["say $\"${params.ws.count()}\""]);
    calling(&mut rig, "\"call tell $globals.words\ncall tell_all $globals.words\"");
    rig.fire(&janes("hi"));
    assert_eq!(rig.chat_lines(), ["2", "3"]);
}

#[test]
fn a_list_argument_is_a_copy() {
    // Scenario "Changed after the call".
    let mut rig = Rig::new();
    let body = ["sleep 5s", "for av in $params.avis", "im $locals.av hi", "end for"];
    rig.sub_ok("greet avis:set<Avatar>", &body);
    rig.global_ok("vips type set<Avatar>");
    rig.global_ok("vips add \"Jane Doe\" \"John Roe\"");
    calling(&mut rig, "spawn call greet $globals.vips");
    rig.fire(&janes("hi"));
    rig.global_ok("vips clear");
    rig.later(5);
    rig.carry_out();
    assert_eq!(greeted(&mut rig), ["Jane Doe", "John Roe"]);
}

#[test]
fn a_list_parameter_in_the_body_of_a_sub() {
    // Scenario "A count" of "A list parameter in a sub's body".
    let mut rig = Rig::new();
    rig.sub_ok("count avis:set<Avatar>", &["say $\"${params.avis.count()} subscribers\""]);
    rig.global_ok("vips type set<Avatar>");
    rig.global_ok("vips add \"Jane Doe\" \"John Roe\"");
    calling(&mut rig, "call count $globals.vips");
    rig.fire(&janes("hi"));
    assert_eq!(rig.chat_lines(), ["2 subscribers"]);
    // Scenario "Handed on", and a membership test on it.
    let mut rig = greeting_subscribers();
    rig.sub_ok("outer avis:set<Avatar>", &["call greet $params.avis"]);
    rig.sub_ok("member avis:set<Avatar>", &["if $me in $params.avis", "say in", "end if"]);
    // No value for any other command.
    let reason = rig.sub_err("shown avis:set<Avatar>", &["say $params.avis"]);
    assert!(reason.contains("$params.avis"), "{reason}");
}

#[test]
fn a_loop_and_a_local_in_a_sub() {
    // Scenario "A loop and a local" of "The commands of a sub".
    let mut rig = Rig::new();
    let body = [
        "local n type int",
        "local n set 0",
        "for av in $friends",
        "local n add 1",
        "end for",
        "return",
    ];
    rig.sub_ok("count", &body);
}
