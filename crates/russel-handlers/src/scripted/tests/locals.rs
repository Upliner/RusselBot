//! Locals, `return` and `for` blocks in actions and subs: what a body
//! declares, where a local is in scope, what `enable` checks of them,
//! how a firing ends early, and what a loop goes through.

use super::measure::{asked, ball, janes as janes_owner, object, script, ANIM, CONTROLS};
use super::requests::{ball_of, janes_own, script as script_ask};
use super::*;
use russel_core::events::{Found, Lookup};
use russel_protocol::names::Names;

impl Rig {
    /// `handler NAME action BODY`, with BODY the lines joined.
    fn lines_of(&mut self, name: &str, lines: &[&str]) -> Result<String, String> {
        let request = HandlerRequest::On {
            name: name.to_string(),
            form: HandlerForm::Action(vec![lines.join("\n")]),
        };
        self.handlers.command(request, self.now)
    }

    /// The texts said in local chat since the last look.
    fn said_lines(&mut self) -> Vec<String> {
        self.spoken().into_iter().map(|(_, _, _, text)| text).collect()
    }

    /// Defines a sub as the block `sub OPENING` with these lines would.
    fn define(&mut self, opening: &str, lines: &[&str]) -> Result<String, String> {
        let mut words = opening.split(' ').map(str::to_string);
        let name = words.next().unwrap();
        let request = SubRequest::Define {
            name,
            params: words.collect(),
            body: lines.join("\n"),
        };
        self.handlers.sub_command(request)
    }

    /// The recipients of the instant messages sent since the last look,
    /// with their texts.
    fn sent_to(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.done)
            .into_iter()
            .map(|(_, to, text, _)| (to, text))
            .collect()
    }
}

/// `greet` for `im:avatar` with these lines as its action, and `enable`'s
/// answer.
fn enabling(lines: &[&str]) -> (Rig, Result<String, String>) {
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    rig.lines_of("greet", lines).unwrap_or_else(|reason| panic!("{lines:?}: {reason}"));
    let enabled = rig.run("greet enable");
    (rig, enabled)
}

/// The same, enabled.
fn greeting(lines: &[&str]) -> Rig {
    let (rig, enabled) = enabling(lines);
    enabled.unwrap_or_else(|reason| panic!("{lines:?}: {reason}"));
    rig
}

/// Why `enable` refused the action.
fn not_enabled(lines: &[&str]) -> String {
    match enabling(lines).1 {
        Err(reason) => reason,
        Ok(answer) => panic!("{lines:?}: enabled: {answer}"),
    }
}

/// Why setting the action was refused.
fn not_set(lines: &[&str]) -> String {
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    match rig.lines_of("greet", lines) {
        Err(reason) => reason,
        Ok(answer) => panic!("{lines:?}: set: {answer}"),
    }
}

fn names(display: &str) -> Found {
    Found::Names(Names {
        legacy: "Jane Doe".to_string(),
        display: display.to_string(),
    })
}

// ---------------------------------------------------- declaring a local

#[test]
fn a_local_starts_with_nothing() {
    // Scenario "A set of avatars".
    let mut rig = greeting(&["local seen type set<Avatar>", "say $\"${locals.seen.count()} seen\""]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.said_lines(), ["0 seen"]);
    // Scenario "Never set".
    let mut rig = greeting(&["local note type string", "say $locals.note"]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.said_lines(), Vec::<String>::new());
    let lines = rig.log();
    assert!(
        lines.iter().any(|line| line.contains("gave up") && line.contains("`$locals.note`")),
        "{lines:?}"
    );
}

#[test]
fn a_local_has_a_type_and_a_name() {
    // Scenarios "No such type" and "Bad name".
    let reason = not_set(&["local n type number"]);
    assert!(reason.contains("number") && reason.contains("set<"), "{reason}");
    let reason = not_set(&["local my-list type string"]);
    assert!(reason.contains("a name is 1 to 32 letters, digits and `_`"), "{reason}");
}

// --------------------------------------------------- the forms of a local

#[test]
fn a_local_is_changed_as_a_global_is() {
    // Scenario "Counted".
    let mut rig = greeting(&["local n type int", "local n set 1", "local n add 2", "say $\"n=${locals.n}\""]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.said_lines(), ["n=3"]);
    // Scenario "Added from the event".
    let mut rig = greeting(&[
        "local who type set<Avatar>",
        "local who add $ev.sender",
        "local who add $ev.sender",
        "say $\"${locals.who.count()}\"",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.said_lines(), ["1"]);
}

#[test]
fn show_and_delete_are_no_forms_of_a_local() {
    // Scenario "Show in a body".
    for form in ["show", "delete"] {
        let reason = not_set(&["local n type int", &format!("local n {form}")]);
        for named in ["`type TYPE`", "`set VALUE...`", "`add VALUE...`", "`remove VALUE...`", "`clear`"] {
            assert!(reason.contains(named), "{reason}");
        }
    }
}

// -------------------------------------------- the block a local lives in

#[test]
fn a_local_lives_in_its_block_and_those_inside_it() {
    // Scenario "In a branch".
    let mut rig = greeting(&[
        "if $ev.text == hi",
        "local greeting type string",
        "local greeting set hello",
        "say $locals.greeting",
        "end if",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.said_lines(), ["hello"]);
    // Scenario "In an inner block".
    let mut rig = greeting(&[
        "local n type int",
        "local n set 2",
        "if $ev.text == hi",
        "say $\"${locals.n}\"",
        "end if",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.said_lines(), ["2"]);
}

#[test]
fn a_local_is_gone_after_its_block() {
    // Scenario "After its block".
    let reason = not_enabled(&["if $ev.text == hi", "local greeting type string", "end if", "say $locals.greeting"]);
    assert!(
        reason.contains("`$locals.greeting`") && reason.contains("no local `greeting` is in scope on this line"),
        "{reason}"
    );
    assert!(reason.contains("`say $locals.greeting`"), "{reason}");
}

#[test]
fn a_nested_handler_body_sees_no_local() {
    // Scenario "Not in a nested handler body".
    let mut rig = greeting(&[
        "local n type int",
        "handler tick event im:avatar",
        "handler tick action",
        "say $\"${locals.n}\"",
        "end action",
    ]);
    rig.fire(&janes("hi"));
    let reason = rig.err("tick enable");
    assert!(reason.contains("`$locals.n`") && reason.contains("no local `n`"), "{reason}");
}

#[test]
fn a_local_is_read_after_its_declaration() {
    // Scenario "Used first".
    let mut rig = Rig::new();
    let reason = rig.define("count", &["local n set 1", "local n type int"]).unwrap_err();
    assert!(reason.contains("no local `n`") && reason.contains("`local n type"), "{reason}");
}

#[test]
fn one_name_is_declared_once_in_scope() {
    // Scenario "Twice in one body".
    let reason = not_enabled(&["local n type int", "say hi", "local n type string"]);
    assert!(
        reason.contains("a local `n` is in scope here already, declared on line 1"),
        "{reason}"
    );
    // Scenario "Shadowed in an inner block".
    let reason = not_enabled(&["local n type int", "if $ev.text == hi", "local n type int", "end if"]);
    assert!(reason.contains("a local `n`") && reason.contains("line 1"), "{reason}");
    // Scenario "Two branches".
    let (_, enabled) = enabling(&["if $ev.text == hi", "local n type int", "else", "local n type string", "end if"]);
    assert!(enabled.is_ok(), "{enabled:?}");
}

#[test]
fn a_local_is_checked_by_its_type() {
    // Scenario "A type that does not fit".
    let reason = not_enabled(&["local n type int", "sleep $locals.n"]);
    assert!(reason.contains("int") && reason.contains("duration"), "{reason}");
    // Scenario "A membership test".
    let mut rig = greeting(&[
        "local friends_here type set<Avatar>",
        "local friends_here add $ev.sender",
        "if $ev.sender in $locals.friends_here",
        "say yes",
        "end if",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.said_lines(), ["yes"]);
}

#[test]
fn an_avatar_in_a_local_is_read_with_its_fields() {
    // Scenario "A field of an avatar", and "A local as a value".
    let mut rig = greeting(&[
        "local who type Avatar",
        "local who set $ev.sender",
        "im $locals.who $\"Hello, ${locals.who.display_name}\"",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), []);
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    rig.looked_up(Lookup::Names(jane()), Ok(names("JD")));
    assert_eq!(rig.sent_to(), [(jane().to_string(), "Hello, JD".to_string())]);
}

// --------------------------------------------------------- one run each

#[test]
fn two_firings_have_locals_of_their_own() {
    // Scenario "Two firings".
    let mut rig = greeting(&["local n type int", "local n set 1", "sleep 5s", "say $\"${locals.n}\""]);
    rig.fire(&janes("one"));
    rig.later(1);
    rig.fire(&janes("two"));
    for _ in 0..3 {
        rig.later(5);
        rig.carry_out();
    }
    assert_eq!(rig.said_lines(), ["1", "1"]);
}

#[test]
fn a_sub_sees_no_local_of_its_caller() {
    // Scenario "Not in the sub".
    let mut rig = Rig::new();
    let reason = rig.define("show_n", &["say $\"${locals.n}\""]).unwrap_err();
    assert!(reason.contains("`$locals.n`") && reason.contains("no local `n`"), "{reason}");
}

#[test]
fn a_local_is_no_variable_of_the_bot() {
    // Scenario "Not listed".
    let mut rig = greeting(&["local n type int", "sleep 5s"]);
    rig.fire(&janes("hi"));
    let listed = rig.global("").unwrap();
    assert!(
        !listed.contains('n') || !listed.lines().any(|line| line.starts_with("n ")),
        "{listed}"
    );
}

#[test]
fn a_filter_a_pause_key_and_a_kept_template_read_no_local() {
    // Scenario "A local in a filter".
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    let reason = rig.err("greet filter add $locals.n > 1");
    assert!(reason.contains("`$locals.n`") && reason.contains("a filter"), "{reason}");
    let reason = rig.err("greet pause key $locals.n");
    assert!(reason.contains("`$locals.n`") && reason.contains("a pause key"), "{reason}");
    // A kept template that names a local.
    let mut rig = Rig::new();
    rig.global_ok("t type string");
    rig.global_ok("t set \"${locals.x}\"");
    rig.ok("greet event im:avatar");
    rig.lines_of("greet", &["local x type string", "local x set hi", "say $$globals.t"])
        .unwrap();
    let reason = rig.err("greet enable");
    assert!(
        reason.contains("`$locals.x`") && reason.contains("a kept template read no local"),
        "{reason}"
    );
}

#[test]
fn a_local_is_shown_at_the_depth_of_its_block() {
    // Scenario "Shown".
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    rig.lines_of("greet", &["if $ev.text == hi", "local n type int", "local n add 1", "end if"])
        .unwrap();
    let shown = rig.ok("greet show");
    assert!(
        shown.ends_with("\n  if $ev.text == hi\n    local n type int\n    local n add 1\n  end if"),
        "{shown}"
    );
}

// -------------------------------------------------------------- return

#[test]
fn return_ends_the_action_with_success() {
    // Scenario "Early out".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param ignored type set<Avatar>",
        "greet param ignored add \"Jane Doe\"",
        "greet pause period 10m",
    ]);
    rig.lines_of(
        "greet",
        &["if $ev.sender in $params.ignored", "return", "end if", "im $ev.sender hello"],
    )
    .unwrap();
    rig.ok("greet enable");
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    // The pause started: the next message is turned away.
    rig.ok("greet param ignored clear");
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    let lines = rig.log();
    assert!(
        lines.iter().all(|line| !line.contains("refused") && !line.contains("gave up")),
        "{lines:?}"
    );
}

#[test]
fn return_ends_a_sub_and_the_caller_goes_on() {
    // Scenario "The caller goes on".
    let mut rig = Rig::new();
    rig.define("check n:int", &["if $params.n > 3", "return", "end if", "say small"])
        .unwrap();
    rig.ok("greet event im:avatar");
    rig.lines_of("greet", &["call check 5", "say done"]).unwrap();
    rig.ok("greet enable");
    rig.fire(&janes("hi"));
    assert_eq!(rig.said_lines(), ["done"]);
    // Scenario "A spawned call".
    rig.ok("greet disable");
    rig.lines_of("greet", &["spawn call check 5", "say after"]).unwrap();
    rig.ok("greet enable");
    rig.later(MINUTE);
    rig.fire(&janes("hi"));
    rig.carry_out();
    assert_eq!(rig.said_lines(), ["after"]);
    let lines = rig.log();
    assert!(lines.iter().all(|line| !line.contains("refused")), "{lines:?}");
}

#[test]
fn return_takes_nothing_and_is_shown_alone() {
    // Scenarios "A value" and "Tried".
    assert!(not_set(&["return 1"]).contains("`return` gives back no value"));
    assert!(not_set(&["try return"]).contains("`return` is neither tried nor spawned"));
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    assert!(rig.err("greet action return 1").contains("gives back no value"));
    assert!(rig.err("greet action spawn return").contains("neither tried nor spawned"));
    // Scenario "Shown".
    rig.lines_of("greet", &["if $ev.text == stop", "return", "end if"]).unwrap();
    let shown = rig.ok("greet show");
    assert!(shown.ends_with("\n  if $ev.text == stop\n    return\n  end if"), "{shown}");
}

// ----------------------------------------------------------- for blocks

#[test]
fn a_for_block_goes_through_a_set_of_the_handler() {
    // Scenario "A set of the handler's own".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param vips type set<Avatar>",
        "greet param vips add \"Jane Doe\" \"John Roe\"",
    ]);
    rig.lines_of("greet", &["for av in $params.vips", "im $locals.av hello", "end for"])
        .unwrap();
    rig.ok("greet enable");
    rig.fire(&janes("hi"));
    assert_eq!(
        rig.sent_to(),
        [
            ("Jane Doe".to_string(), "hello".to_string()),
            ("John Roe".to_string(), "hello".to_string())
        ]
    );
}

#[test]
fn a_for_block_goes_through_the_permissions_asked_for() {
    // Scenario "The permissions asked for".
    let mut rig = Rig::new();
    rig.ok("scripts event request:script");
    let body = [
        "for kind in $ev.permissions",
        "if $locals.kind == anim",
        "say animations",
        "else",
        "say other",
        "end if",
        "end for",
    ];
    rig.lines_of("scripts", &body).unwrap();
    rig.ok("scripts enable");
    let request = asked(object(ball(), janes_owner()), script(ball(), ANIM | CONTROLS));
    let event = rig.waits(request, &[]);
    rig.fire(&event);
    assert_eq!(rig.said_lines(), ["animations", "other"]);
}

#[test]
fn a_for_block_goes_through_lists_only() {
    // Scenario "A value that is no list".
    let reason = not_enabled(&["for word in $ev.text", "say $locals.word", "end for"]);
    assert!(
        reason.contains("`$ev.text`") && reason.contains("`string`") && reason.contains(FOR_VALUES),
        "{reason}"
    );
    assert!(not_set(&["for word in hello", "say hi", "end for"]).contains("written out"));
    // Scenario "An element of the avatars nearby".
    let (_, enabled) = enabling(&["for av in $nearby.avatars", "im $locals.av hello", "end for"]);
    assert!(enabled.is_ok(), "{enabled:?}");
    // Scenario "A name in use".
    let reason = not_enabled(&["local av type Avatar", "for av in $friends", "im $locals.av hi", "end for"]);
    assert!(reason.contains("a local `av`") && reason.contains("line 1"), "{reason}");
    // The loop variable is gone after the block.
    let reason = not_enabled(&["for av in $friends", "im $locals.av hi", "end for", "im $locals.av bye"]);
    assert!(reason.contains("no local `av`"), "{reason}");
}

#[test]
fn the_elements_are_read_once() {
    // Scenario "A set changed meanwhile".
    let mut rig = Rig::new();
    rig.global_ok("vips type set<Avatar>");
    rig.global_ok("vips add \"Jane Doe\" \"John Roe\"");
    rig.ok("greet event im:avatar");
    rig.lines_of("greet", &["for av in $globals.vips", "sleep 5s", "im $locals.av hello", "end for"])
        .unwrap();
    rig.ok("greet enable");
    rig.fire(&janes("hi"));
    rig.global_ok("vips remove \"John Roe\"");
    for _ in 0..2 {
        rig.later(5);
        rig.carry_out();
    }
    assert_eq!(rig.count(), 2);
    // Scenario "Nothing to go through".
    let mut rig = Rig::new();
    rig.global_ok("vips type set<Avatar>");
    rig.ok("greet event im:avatar");
    rig.lines_of("greet", &["for av in $globals.vips", "im $locals.av hello", "end for", "say done"])
        .unwrap();
    rig.ok("greet enable");
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.said_lines(), ["done"]);
}

#[test]
fn a_kept_list_is_waited_for_read_as_it_is_or_must_come() {
    // Scenario "Waited for".
    let mut rig = greeting(&["for av in $nearby.avatars", "im $locals.av hello", "end for", "say done"]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.lookups(), [Lookup::Nearby]);
    rig.sight.nearby = Some(vec![jane(), john()]);
    rig.looked_up(Lookup::Nearby, Ok(Found::Listed));
    assert_eq!(rig.count(), 2);
    assert_eq!(rig.said_lines(), ["done"]);
    // Scenario "As it is".
    let mut rig = greeting(&["for av in $nearby.avatars.quick()", "im $locals.av hello", "end for", "say done"]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.lookups(), []);
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.said_lines(), ["done"]);
    // Scenario "Must".
    let mut rig = greeting(&["for g in $groups.must()", "say $\"${locals.g.name}\"", "end for", "say done"]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.lookups(), [Lookup::Groups]);
    rig.looked_up(Lookup::Groups, Err(russel_core::lookups::too_late(russel_core::msglog::NAME_WAIT)));
    assert_eq!(rig.said_lines(), Vec::<String>::new());
}

#[test]
fn the_body_goes_round_with_its_locals_anew() {
    // Scenario "Locals start anew".
    let mut rig = Rig::new();
    rig.global_ok("vips type set<Avatar>");
    rig.global_ok("vips add \"Jane Doe\" \"John Roe\"");
    rig.ok("greet event im:avatar");
    rig.lines_of(
        "greet",
        &[
            "for av in $globals.vips",
            "local n type int",
            "local n set 0",
            "local n add 1",
            "say $\"${locals.n}\"",
            "end for",
        ],
    )
    .unwrap();
    rig.ok("greet enable");
    rig.fire(&janes("hi"));
    assert_eq!(rig.said_lines(), ["1", "1"]);
}

/// `greet` going through `one`, `two` and `three` with `line` in its body.
fn counting(line: &str) -> Rig {
    let mut rig = Rig::new();
    rig.global_ok("words type list<string>");
    rig.global_ok("words add one two three");
    rig.ok("greet event im:avatar");
    rig.lines_of("greet", &["for w in $globals.words", line, "end for", "say done"])
        .unwrap();
    rig.ok("greet enable");
    rig.refused = vec!["two"];
    rig
}

#[test]
fn a_refusal_in_the_body_ends_the_action_unless_tried() {
    // Scenario "A refusal in the body".
    let mut rig = counting("say $locals.w");
    rig.fire(&janes("hi"));
    assert_eq!(rig.said_lines(), ["one", "two"]);
    // Scenario "Tried".
    let mut rig = counting("try say $locals.w");
    rig.fire(&janes("hi"));
    assert_eq!(rig.said_lines(), ["one", "two", "three", "done"]);
}

#[test]
fn return_leaves_a_loop() {
    // Scenario "Out of a loop".
    let mut rig = counting("if $locals.w == two\nreturn\nend if\nsay $locals.w");
    rig.refused.clear();
    rig.fire(&janes("hi"));
    assert_eq!(rig.said_lines(), ["one"]);
}

#[test]
fn a_global_a_for_block_goes_through_is_read() {
    // Scenario "A global in use".
    let mut rig = Rig::new();
    rig.global_ok("vips type set<Avatar>");
    rig.ok("greet event im:avatar");
    rig.lines_of("greet", &["for av in $globals.vips", "im $locals.av hi", "end for"])
        .unwrap();
    rig.ok("greet enable");
    let reason = rig.global_err("vips delete");
    assert!(reason.contains("`greet`") && reason.contains("`handler greet disable`"), "{reason}");
}

#[test]
fn a_for_block_is_shown_with_its_body() {
    // Scenario "Shown".
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    let answer = rig.lines_of("greet", &["for av in $nearby.avatars", "say hi", "end for"]).unwrap();
    assert!(answer.contains("for av in $nearby.avatars; say hi; end for"), "{answer}");
    let shown = rig.ok("greet show");
    assert!(shown.ends_with("\n  for av in $nearby.avatars\n    say hi\n  end for"), "{shown}");
    // A line of another form, and a for block on one line.
    assert!(not_set(&["for av $nearby.avatars", "say hi", "end for"]).contains("`for NAME in VALUE`"));
    assert!(rig.err("greet action for av in $friends").contains("lines of its own"));
}

#[test]
fn an_action_with_a_loop_a_local_and_a_return() {
    // Scenario "A loop, a local and a return in an action".
    let lines = [
        "local n type int",
        "local n set 0",
        "for av in $nearby.avatars",
        "local n add 1",
        "end for",
        "if $locals.n == 0",
        "return",
        "end if",
        "say $\"${locals.n} here\"",
    ];
    let mut rig = greeting(&lines);
    let shown = rig.ok("greet show");
    assert!(
        shown.contains("\n  for av in $nearby.avatars\n    local n add 1\n  end for\n  if $locals.n == 0\n    return\n  end if\n"),
        "{shown}"
    );
    rig.sight.nearby = Some(vec![jane(), john()]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.said_lines(), ["2 here"]);
    rig.sight.nearby = Some(Vec::new());
    rig.fire(&janes("hi"));
    assert_eq!(rig.said_lines(), Vec::<String>::new());
}

#[test]
fn a_handler_for_sent_sends_no_message_in_a_loop() {
    // Scenario "A message in a loop for every message".
    let mut rig = Rig::new();
    rig.ok("echo event sent:im");
    rig.lines_of("echo", &["for av in $friends", "im $locals.av again", "end for"])
        .unwrap();
    let reason = rig.err("echo enable");
    assert!(reason.contains("a handler for `sent` sends no instant message"), "{reason}");
}

#[test]
fn a_for_block_goes_through_the_buttons_of_a_menu() {
    // Scenario "Gone through by a for block" of `bot-events`.
    let mut rig = Rig::new();
    rig.ok("menu event dialog:buttons");
    rig.lines_of("menu", &["for label in $ev.buttons", "say $locals.label", "end for"])
        .unwrap();
    rig.ok("menu enable");
    let dialog = russel_core::events::testing::vendors(1, -7700, &["Yes", "No"]);
    rig.sight.dialogs.push(dialog.number);
    rig.fire(&russel_core::events::testing::dialog_of(&dialog));
    assert_eq!(rig.said_lines(), ["Yes", "No"]);
}

/// The lines of the README between the line `first` and the next line
/// that is `last`, those two left out.
fn readme_lines(first: &str, last: &str) -> Vec<String> {
    let readme = include_str!("../../../../../README.md");
    let start = readme
        .find(&format!("\n{first}\n"))
        .unwrap_or_else(|| panic!("the README has no line {first}"))
        + first.len()
        + 2;
    let rest = &readme[start..];
    let end = rest.find(&format!("\n{last}\n")).expect("the end of the lines");
    rest[..end].lines().map(str::to_string).collect()
}

#[test]
fn the_readme_s_loop_a_local_and_a_return() {
    // The example of "Locals, for blocks and return" in the README.
    let lines = readme_lines("handler hello action", "end action");
    assert_eq!(lines.len(), 10, "{lines:?}");
    let mut rig = Rig::new();
    rig.ok("hello event im:avatar");
    let body: Vec<&str> = lines.iter().map(String::as_str).collect();
    rig.lines_of("hello", &body).unwrap();
    rig.ok("hello enable");
    // `show` gives the block the README shows.
    let readme = include_str!("../../../../../README.md");
    let start = readme.find("action:\n  local n type int\n").expect("the README's show");
    let block = &readme[start..start + readme[start..].find("\n```").unwrap()];
    let shown = rig.ok("hello show");
    assert!(shown.ends_with(block), "{shown}");
    rig.sight.nearby = Some(vec![jane(), john()]);
    rig.fire(&johns("hi"));
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    rig.looked_up(Lookup::Names(jane()), Ok(names("JD")));
    assert_eq!(rig.lookups(), [Lookup::Names(john())]);
    let john_s = Found::Names(Names {
        legacy: "John Roe".to_string(),
        display: "John Roe".to_string(),
    });
    rig.looked_up(Lookup::Names(john()), Ok(john_s));
    assert_eq!(rig.said_lines(), ["Hello, JD!", "Hello, John Roe!"]);
    assert_eq!(rig.sent_to(), [(john().to_string(), "I greeted 2.".to_string())]);
    // Nobody there: nothing said, nothing answered.
    rig.sight.nearby = Some(Vec::new());
    rig.fire(&johns("hi"));
    assert_eq!(rig.said_lines(), Vec::<String>::new());
    assert_eq!(rig.sent_to(), []);
}

// ------------------------------------------- granting part of a request

#[test]
fn an_accept_names_the_kinds_to_grant() {
    // Scenarios "One of two" and "From a local" of "Granting part of a
    // request".
    let mut rig = Rig::new();
    rig.ok("scripts event request:script");
    rig.ok("scripts action accept $ev anim");
    rig.ok("scripts enable");
    assert!(rig.ok("scripts show").ends_with("action:\n  accept $ev anim"));
    rig.asked(ball_of(janes_own()), script_ask(ANIM | CONTROLS));
    let answered = rig.answered();
    assert_eq!(answered.len(), 1, "{answered:?}");
    assert!(
        answered[0].1.starts_with("accept ") && answered[0].1.ends_with(" anim"),
        "{answered:?}"
    );
    let body = [
        "local grant type set<RequestKind>",
        "local grant add camera",
        "local grant add anim",
        "accept $ev $locals.grant",
    ];
    rig.ok("scripts disable");
    rig.lines_of("scripts", &body).unwrap();
    rig.ok("scripts enable");
    rig.asked(ball_of(janes_own()), script_ask(ANIM));
    let answered = rig.answered();
    assert!(answered[0].1.ends_with(" camera anim"), "{answered:?}");
    // A list of the event, and a value.
    rig.ok("scripts disable");
    rig.lines_of(
        "scripts",
        &["for kind in $ev.permissions", "accept $ev $locals.kind", "return", "end for"],
    )
    .unwrap();
    rig.ok("scripts enable");
    rig.ok("scripts disable");
    rig.ok("scripts action accept $ev $ev.granted");
    rig.ok("scripts enable");
}

#[test]
fn the_kinds_to_grant_are_checked() {
    // Scenario "Not a permission" of "Nothing left to grant".
    let mut rig = Rig::new();
    rig.ok("s event request:script");
    let reason = rig.err("s action accept $ev tp");
    assert!(
        reason.contains("`tp` is none of `anim`, `attach`, `controls` and `camera`"),
        "{reason}"
    );
    // Scenario "A kind written out" of "Answering a request".
    let reason = rig.err("s action accept tp");
    assert!(reason.contains("takes the request, `$ev`"), "{reason}");
    // `decline` takes no kinds.
    let reason = rig.err("s action decline $ev anim");
    assert!(reason.contains("nothing else"), "{reason}");
    // A value of another type.
    rig.ok("s action accept $ev $ev.text");
    let reason = rig.err("s enable");
    assert!(reason.contains("`$ev.text`") && reason.contains("RequestKind"), "{reason}");
    // Scenario "A teleport offer".
    rig.ok("tp event request:tp");
    rig.ok("tp action accept $ev anim");
    let reason = rig.err("tp enable");
    assert!(reason.contains("kinds to grant are for a script's request"), "{reason}");
    // Without kinds as before, and for any request on `request`.
    rig.ok("tp action accept $ev");
    rig.ok("tp enable");
    rig.ok("any event request");
    rig.ok("any action accept $ev anim");
    rig.ok("any enable");
}
