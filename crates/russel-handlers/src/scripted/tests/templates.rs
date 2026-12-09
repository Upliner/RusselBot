//! A template, `$"TEXT"`, and one kept in a variable, `$$params.NAME`:
//! how they are written and refused, typed by `enable`, read in a firing,
//! and shown.

use super::grid::{by_name, jane_found};
use super::lower::janes_names;
use super::requests::{jane_doe, tp};
use super::*;
use russel_core::events::{Lookup, Outcome};
use russel_core::lookups::too_late;
use russel_core::msglog::NAME_WAIT;
use russel_core::startup;

/// A rig with the handler `greet` for `im:avatar`, these lines, and
/// enabled.
fn greet(lines: &[&str]) -> Rig {
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    rig.set(lines);
    rig.ok("greet enable");
    rig
}

/// What `greet` sends Jane Doe for the message `text`.
fn answers(rig: &mut Rig, text: &str) -> Vec<String> {
    rig.fire(&janes(text));
    rig.sent().into_iter().map(|(_, text)| text).collect()
}

/// What the avatar says for Jane Doe's message `text`.
fn says(rig: &mut Rig, text: &str) -> Vec<String> {
    rig.fire(&janes(text));
    rig.spoken().into_iter().map(|(_, _, _, text)| text).collect()
}

/// A rig with `greet`, whose parameter `message_template` holds `text`,
/// and the action `im $ev.sender $$params.message_template`.
fn kept(text: &str) -> Rig {
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param message_template type string",
        &format!("greet param message_template set {}", quote(text)),
        "greet action im $ev.sender $$params.message_template",
    ]);
    rig
}

/// The lines of the log but those of an action begun.
fn faults(rig: &mut Rig) -> Vec<String> {
    rig.log()
        .into_iter()
        .filter(|line| !line.ends_with(": acting on im:avatar"))
        .collect()
}

/// The action of `greet` as `show` gives it.
fn shown_action(rig: &mut Rig) -> String {
    let shown = rig.ok("greet show");
    shown
        .split_once("action:\n  ")
        .map(|(_, action)| action.to_string())
        .unwrap_or(shown)
}

/// That `word` reads, is shown as `shown`, and that what is shown reads
/// as the same word.
fn reads_again(word: &str, shown: &str) {
    let read = Word::read(word).unwrap_or_else(|reason| panic!("{word}: {reason}"));
    assert_eq!(read.to_string(), shown, "{word}");
    assert_eq!(Word::read(shown), Ok(read), "{shown}");
    // And as one argument of a command line.
    assert_eq!(split(&format!("say {shown}")).unwrap(), ["say", shown], "{shown}");
}

// ------------------------------------------------- writing a template

#[test]
fn braces_that_are_not_closed_are_refused() {
    // Scenario "Braces that are not closed" of "Writing a template".
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    let reason = rig.err("greet action say $\"Hello, ${ev.sender.name\"");
    assert!(reason.contains("`$\"Hello, ${ev.sender.name\"`"), "{reason}");
    assert!(
        reason.contains("closed with `}`") && reason.contains("`\\$` writes a `$` as text"),
        "{reason}"
    );
    assert!(rig.ok("greet show").ends_with("action: none"));
}

#[test]
fn braces_around_no_value_are_refused() {
    // Scenario "Braces around no value".
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    let reason = rig.err("greet action say $\"costs ${5}\"");
    assert!(reason.contains("`${5}` is no value: a value is `$ev`"), "{reason}");
    let reason = rig.err("greet action say $\"costs ${}\"");
    assert!(reason.contains("`${}` is no value"), "{reason}");
}

#[test]
fn nothing_follows_a_template() {
    // Scenario "Something after the quote".
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    for word in ["$\"Hello\".lower()", "${\"Hello\".lower()}", "$\"Hello\"x"] {
        let reason = rig.err(&format!("greet action say {word}"));
        assert!(reason.contains("nothing follows a template"), "{word}: {reason}");
    }
}

#[test]
fn a_value_of_a_template_holds_no_template() {
    // Scenario "A template in a template".
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    for action in [
        r#"say $"to ${grid.avatars.by_name($\"${ev.text} Resident\").name}""#,
        r#"say $"to ${\"x\"}""#,
        r#"say $"to ${$params.message_template}""#,
        r#"say $"to ${nearby.avatars.find(name, $\"x\")}""#,
    ] {
        let reason = rig.err(&format!("greet action {action}"));
        assert!(reason.contains("a value of a template holds no template"), "{action}: {reason}");
    }
}

#[test]
fn a_template_that_is_not_closed_is_refused() {
    // Scenario "Not closed": `rslbot ctl` passes the argument as it is.
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    let reason = rig.ctl(&["greet", "action", "say", "$\"Hello"]).unwrap_err();
    assert!(reason.contains("a template is closed with a double quote"), "{reason}");
}

// ---------------------------------------- a template kept in a variable

#[test]
fn only_a_variable_is_a_kept_template() {
    // Scenario "The text of an event".
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    for action in ["im $ev.sender $$ev.text", "say $$me.name", "say $$friends", "say $$params"] {
        let reason = rig.err(&format!("greet action {action}"));
        assert!(
            reason.contains(
                "a kept template is a parameter or a global, written `$$params.NAME`, `$$globals.NAME` or \
                 `$$parent.params.NAME`"
            ),
            "{action}: {reason}"
        );
    }
    // Scenario "A path after the name".
    let reason = rig.err("greet action say $$params.message_template.lower()");
    assert!(reason.contains("nothing follows a template"), "{reason}");
    // Scenario "The second dollar before a brace".
    let reason = rig.err("greet action say $${params.message_template}");
    assert!(reason.contains("`${$params.message_template}`"), "{reason}");
}

#[test]
fn a_template_in_braces_reads_as_without_them() {
    // Scenario "In braces" of "A template".
    assert_eq!(
        Word::read("${\"Hello, ${ev.sender.name}!\"}"),
        Word::read("$\"Hello, ${ev.sender.name}!\"")
    );
    let mut rig = greet(&["greet action im ${ev.sender} ${\"Hello, ${ev.sender.name}!\"}"]);
    assert_eq!(answers(&mut rig, "hi"), ["Hello, Jane Doe!"]);
    // Scenario "In braces" of "A template kept in a variable".
    assert_eq!(Word::read("${$params.message_template}"), Word::read("$$params.message_template"));
    let mut rig = kept("Hello, ${ev.sender.name}!");
    rig.ok("greet action im ${ev.sender} ${$params.message_template}");
    rig.ok("greet enable");
    assert_eq!(answers(&mut rig, "hi"), ["Hello, Jane Doe!"]);
}

// ------------------------------------------------- values in a command

#[test]
fn a_template_is_an_argument() {
    // Scenario "A template as an argument" of "Values in a command".
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    rig.ok("greet action im $ev.sender $\"Hello, ${ev.sender.name}!\"");
    rig.ok("greet enable");
    // `rslbot ctl handler greet action im '$ev.sender' '$"Hello, ${ev.sender.name}!"'`, as the shell
    // passes it on.
    rig.ok("greet disable");
    let answer = rig.ctl(&["greet", "action", "im", "$ev.sender", "$\"Hello, ${ev.sender.name}!\""]);
    assert_eq!(
        answer,
        Ok("handler greet: action: im $ev.sender $\"Hello, ${ev.sender.name}!\"".to_string())
    );
    // Scenario "A kept template as an argument".
    let mut rig = kept("Hello, ${ev.sender.name}!");
    rig.ok("greet enable");
}

#[test]
fn two_dollars_and_no_letter_are_text() {
    // Scenario "Two dollars and no letter".
    let mut rig = greet(&["greet action say that is $$5 or $$"]);
    assert_eq!(says(&mut rig, "hi"), ["that is $$5 or $$"]);
}

#[test]
fn a_template_is_an_argument_of_a_lookup_and_of_a_search() {
    // The argument of `by_name()`.
    let word = Word::read("${grid.avatars.by_name($\"${ev.text} Resident\")}").unwrap();
    assert!(matches!(&word, Word::Grid(root) if matches!(&root.arg, Arg::Value(Word::Template(_)))));
    // The value of `find()`.
    let word = Word::read("${nearby.avatars.find(name, $\"${ev.text} Resident\")}").unwrap();
    assert!(matches!(
        &word,
        Word::Kept(ListRoot { of: Of::Find(search), .. }) if matches!(&search.value, Arg::Value(Word::Template(_)))
    ));
    // Both are enabled.
    let mut rig = greet(&["greet action im ${nearby.avatars.find(name, $\"${ev.text} Resident\")} hello"]);
    assert_eq!(rig.state("greet"), "enabled");
}

// ------------------------------------------------------------- typing

#[test]
fn a_value_of_a_template_is_text_or_casts_into_it() {
    // Scenario "A record" of "The values of a template".
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet action say $\"Hello, ${ev.sender}\""]);
    let reason = rig.err("greet enable");
    assert!(
        reason.contains("`${ev.sender}` is an `Avatar`, and a template takes text") && reason.contains("`${ev.sender.name}`"),
        "{reason}"
    );
    // Scenario "A bool".
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet action say $\"ready: ${friends.ready()}\""]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`bool`") && reason.contains("a template takes text"), "{reason}");
    // Scenario "A value the event does not have".
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet action say $\"paid ${ev.amount}\""]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("amount"), "{reason}");
    // A parameter the handler does not have.
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet action say $\"n is ${params.n}\""]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`n`"), "{reason}");
}

#[test]
fn a_template_is_a_string_wherever_one_stands() {
    // Scenario "In a pause key" of "A template".
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet action im $ev.sender hello"]);
    rig.ok("greet pause key $\"${ev.sender.uuid}/${ev.text}\"");
    rig.ok("greet enable");
    // Scenario "In a test".
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet action im $ev.sender hello"]);
    rig.ok("greet filter add $ev.text == $\"hello ${me.name}\"");
    rig.ok("greet enable");
    // Scenario "Written into a variable".
    let mut rig = Rig::new();
    rig.set(&[
        "note event im:avatar",
        "note param last type string",
        "note action handler this param last set $\"${ev.sender.name}: ${ev.text}\"",
    ]);
    rig.ok("note enable");
    // Not into an `int`.
    let mut rig = Rig::new();
    rig.set(&[
        "note event im:avatar",
        "note param n type int",
        "note param n set 1",
        "note action handler this param n set $\"${ev.text}\"",
    ]);
    let reason = rig.err("note enable");
    assert!(reason.contains("`string`") && reason.contains("`int`"), "{reason}");
    // Scenario "The argument of a lookup".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet action im ${grid.avatars.by_name($\"${ev.text} Resident\")} hello",
    ]);
    rig.ok("greet enable");
    // And no template where an avatar is asked for.
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet action im $\"${ev.text}\" hello"]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`Avatar` is asked for"), "{reason}");
}

#[test]
fn the_variable_of_a_kept_template_is_a_string() {
    // Scenario "Not a text" of "A template kept in a variable".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param n type int",
        "greet param n set 5",
        "greet action say $$params.n",
    ]);
    let reason = rig.err("greet enable");
    assert!(
        reason.contains("`$$params.n`") && reason.contains("`int`") && reason.contains("`string`"),
        "{reason}"
    );
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param names type set<string>",
        "greet action say $$params.names",
    ]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`set<string>`") && reason.contains("`string`"), "{reason}");
    // A variable there is none of.
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet action say $$globals.motd"]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`$$globals.motd`") && reason.contains("motd"), "{reason}");
}

#[test]
fn enable_reads_the_text_a_kept_template_holds() {
    // Scenario "Refused by enable" of "A kept template that does not read".
    let mut rig = kept("Hello, ${ev.sender}");
    let reason = rig.err("greet enable");
    assert!(
        reason.contains("`$$params.message_template`") && reason.contains("`Avatar`"),
        "{reason}"
    );
    assert_eq!(rig.state("greet"), "disabled");
    // Scenario "A template that reads itself".
    let mut rig = kept("again: ${$params.message_template}");
    let reason = rig.err("greet enable");
    assert!(reason.contains("a value of a template holds no template"), "{reason}");
    // Braces that are not closed, and a field the event does not have.
    let mut rig = kept("Hello, ${ev.sender.name");
    assert!(rig.err("greet enable").contains("closed with `}`"));
    let mut rig = kept("Hello, ${ev.sendr.name}");
    assert!(rig.err("greet enable").contains("sendr"));
    // A variable without a value passes `enable`.
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param message_template type string",
        "greet action im $ev.sender $$params.message_template",
        "greet enable",
    ]);
    assert_eq!(rig.state("greet"), "enabled");
}

// ----------------------------------------------- reading a template

#[test]
fn a_template_is_the_text_with_its_values_put_in() {
    // Scenario "A greeting" of "A template".
    let mut rig = greet(&["greet action im $ev.sender $\"Hello, ${ev.sender.name}!\""]);
    assert_eq!(answers(&mut rig, "hi"), ["Hello, Jane Doe!"]);
    // Scenario "Without the dollar".
    let mut rig = greet(&["greet action im $ev.sender \"Hello, ${ev.sender.name}!\""]);
    assert_eq!(answers(&mut rig, "hi"), ["Hello, ${ev.sender.name}!"]);
    // Scenario "Blanks are kept".
    let mut rig = greet(&["greet action say $\"a   b: ${ev.text}\""]);
    assert_eq!(says(&mut rig, "hi"), ["a   b: hi"]);
    // Scenario "Among other words".
    let mut rig = greet(&["greet action im $ev.sender $\"Hi, ${ev.sender.name}.\" how are you"]);
    assert_eq!(answers(&mut rig, "hi"), ["Hi, Jane Doe. how are you"]);
    // Scenario "Not read again".
    let mut rig = greet(&["greet action say $\"${ev.text}\""]);
    assert_eq!(says(&mut rig, "${me.name} --type busy"), ["${me.name} --type busy"]);
    // A template without values.
    let mut rig = greet(&["greet action say $\"just  text\""]);
    assert_eq!(says(&mut rig, "hi"), ["just  text"]);
}

#[test]
fn a_dollar_that_starts_no_value_is_text() {
    // Scenario "A dollar that starts no value".
    let mut rig = greet(&[
        "greet param n type int",
        "greet param n set 5",
        "greet action say $\"costs $${params.n}, or L$5 for you\"",
    ]);
    assert_eq!(says(&mut rig, "hi"), ["costs $5, or L$5 for you"]);
}

#[test]
fn a_template_in_a_test_a_key_and_a_write() {
    // Scenario "In a test".
    let mut rig = greet(&[
        "greet action im $ev.sender hello",
        "greet filter add $ev.text == $\"hello ${me.name}\"",
    ]);
    rig.sight.me = Some(events::Avatar::new(Uuid::from_bytes([0xB0; 16]), "Russel Bot", None));
    for (text, count) in [("hello Russel Bot", 1), ("hello", 0), ("hello Russel Bot!", 0)] {
        rig.fire(&janes(text));
        assert_eq!(rig.count(), count, "{text}");
    }
    // Scenario "In a pause key": a pause for each text.
    let mut rig = greet(&[
        "greet action im $ev.sender hello",
        "greet pause period 1h",
        "greet pause key $\"${ev.sender.uuid}/${ev.text}\"",
    ]);
    for (text, count) in [("a", 1), ("a", 0), ("b", 1)] {
        rig.fire(&janes(text));
        assert_eq!(rig.count(), count, "{text}");
    }
    // Scenario "Written into a variable".
    let mut rig = Rig::new();
    rig.set(&[
        "note event im:avatar",
        "note param last type string",
        "note action handler this param last set $\"${ev.sender.name}: ${ev.text}\"",
        "note enable",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(
        rig.handlers.param("note", "last"),
        Some(Some(&Value::Text("Jane Doe: hi".to_string())))
    );
}

#[test]
fn a_template_is_the_argument_of_a_lookup() {
    // Scenario "The argument of a lookup".
    let mut rig = greet(&["greet action im ${grid.avatars.by_name($\"${ev.text} Resident\")} hello"]);
    rig.fire(&johns("jane"));
    assert_eq!(rig.lookups(), [by_name("jane Resident")]);
    rig.looked_up(by_name("jane Resident"), jane_found());
    assert_eq!(rig.sent(), [pair("greet", "hello")]);
}

#[test]
fn a_value_is_put_in_as_into_string_gives_it() {
    // Scenario "A number".
    let mut rig = greet(&[
        "greet param n type int",
        "greet param n set -3",
        "greet action say $\"n is ${params.n}\"",
    ]);
    assert_eq!(says(&mut rig, "hi"), ["n is -3"]);
    // As with `into<string>()`.
    rig.ok("greet disable");
    rig.ok("greet action say n is ${params.n.into<string>()}");
    rig.ok("greet enable");
    assert_eq!(says(&mut rig, "hi"), ["n is -3"]);
    // Scenario "A UUID".
    let mut rig = greet(&["greet action say $\"from ${ev.sender.uuid}\""]);
    assert_eq!(says(&mut rig, "hi"), [format!("from {}", jane())]);
    // Scenario "A count".
    let mut rig = greet(&["greet action say $\"${friends.count()} friends\""]);
    rig.sight.friends = Some((0..12u8).map(|n| Uuid::from_bytes([n; 16])).collect());
    assert_eq!(says(&mut rig, "hi"), ["12 friends"]);
}

#[test]
fn a_lazy_value_is_read_as_get_reads_it() {
    // Scenario "A lazy value".
    let mut rig = greet(&["greet action im $ev.sender $\"Hello, ${ev.sender.display_name}!\""]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    let (lookup, outcome) = janes_names("JD");
    rig.looked_up(lookup, outcome);
    assert_eq!(rig.sent(), [pair("greet", "Hello, JD!")]);
    // Scenario "A lookup that fails".
    let mut rig = greet(&["greet action im $ev.sender $\"Hello, ${ev.sender.display_name}!\""]);
    rig.fire(&janes("hi"));
    rig.looked_up(Lookup::Names(jane()), Err(too_late(NAME_WAIT)));
    assert_eq!(rig.count(), 0);
    let log = faults(&mut rig);
    assert!(
        log.iter()
            .any(|line| line.starts_with("handler greet: ") && line.contains("`$\"Hello, ${ev.sender.display_name}!\"` is absent")),
        "{log:?}"
    );
    // Scenario "A value read as it is".
    let mut rig = greet(&["greet action im $ev.sender $\"Hello, ${ev.sender.display_name.quick()}!\""]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
    // Two lazy values are looked up one after another.
    let mut rig = greet(&["greet action im $ev.sender $\"${ev.sender.display_name} or ${grid.avatars.by_name(\\\"Jane Doe\\\").name}\""]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    let (lookup, outcome) = janes_names("JD");
    rig.looked_up(lookup, outcome);
    assert_eq!(rig.lookups(), [by_name("Jane Doe")]);
    rig.looked_up(by_name("Jane Doe"), jane_found());
    assert_eq!(rig.sent(), [pair("greet", "JD or Jane Doe")]);
}

#[test]
fn a_null_value_makes_a_template_null() {
    // Scenario "Null in a test".
    let mut rig = Rig::new();
    rig.set(&[
        "offers event request",
        "offers filter add $\"offer: ${ev.text}\" is null",
        "offers action accept $ev",
        "offers enable",
    ]);
    rig.asked(jane_doe(), tp());
    assert!(rig.acted());
    // A template whose values are there is no null.
    let mut rig = Rig::new();
    rig.set(&[
        "offers event request",
        "offers filter add $\"offer: ${ev.sender.name}\" is null",
        "offers action accept $ev",
        "offers enable",
    ]);
    rig.asked(jane_doe(), tp());
    assert!(!rig.acted());
}

#[test]
fn quotes_dollars_and_line_ends_in_a_template() {
    // Scenario "A quote inside" of "Writing a template".
    let mut rig = greet(&[r#"greet action say $"she said \"${ev.text}\" and left""#]);
    assert_eq!(says(&mut rig, "hi"), ["she said \"hi\" and left"]);
    // Scenario "A dollar and a brace as text".
    let mut rig = greet(&[r#"greet action say $"write \${ev.text} for the text""#]);
    assert_eq!(says(&mut rig, "hi"), ["write ${ev.text} for the text"]);
    // A backslash that stands before no `$` stays.
    let mut rig = greet(&[r#"greet action say $"a\b \\ c""#]);
    assert_eq!(says(&mut rig, "hi"), [r"a\b \ c"]);
    // Scenario "A quoted argument in a value".
    let mut rig = greet(&[r#"greet action im $ev.sender $"Her UUID is ${grid.avatars.by_name(\"Jane Doe\").uuid}""#]);
    rig.fire(&johns("hi"));
    assert_eq!(rig.lookups(), [by_name("Jane Doe")]);
    rig.looked_up(by_name("Jane Doe"), jane_found());
    assert_eq!(rig.sent(), [pair("greet", &format!("Her UUID is {}", jane()))]);
    // Scenario "A line end inside".
    let script = "handler greet action im $ev.sender $\"Hello, ${ev.sender.name}.\nI am a bot.\"\n";
    let lines = startup::read(script).unwrap();
    assert_eq!(lines.len(), 1);
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    let args = &lines[0].2;
    match Request::decode(request_line(args).as_bytes()).unwrap() {
        Request::Handler(request) => rig.handlers.command(request, rig.now).unwrap(),
        other => panic!("not a handler command: {other:?}"),
    };
    rig.ok("greet enable");
    assert_eq!(answers(&mut rig, "hi"), ["Hello, Jane Doe.\nI am a bot."]);
}

// ---------------------------------------------- reading a kept template

#[test]
fn a_kept_template_is_read_as_a_written_one() {
    // Scenario "A message kept in a parameter".
    let mut rig = kept("Hello, ${ev.sender.name}!");
    rig.ok("greet enable");
    assert_eq!(answers(&mut rig, "hi"), ["Hello, Jane Doe!"]);
    // Scenario "With one dollar".
    let mut rig = kept("Hello, ${ev.sender.name}!");
    rig.ok("greet action im $ev.sender $params.message_template");
    rig.ok("greet enable");
    assert_eq!(answers(&mut rig, "hi"), ["Hello, ${ev.sender.name}!"]);
    // Scenario "The text as it is set".
    let mut rig = kept("x");
    rig.ok("greet param message_template set \"Hello, ${ev.sender.name}!\"");
    assert_eq!(
        rig.handlers.param("greet", "message_template"),
        Some(Some(&Value::Text("Hello, ${ev.sender.name}!".to_string())))
    );
    // Scenario "A text without values".
    let mut rig = kept("back in an hour");
    rig.ok("greet enable");
    assert_eq!(answers(&mut rig, "hi"), ["back in an hour"]);
}

#[test]
fn a_kept_template_reads_the_text_held_now() {
    // Scenario "Changed between two messages".
    let mut rig = kept("Hello, ${ev.sender.name}!");
    rig.ok("greet enable");
    assert_eq!(answers(&mut rig, "hi"), ["Hello, Jane Doe!"]);
    rig.ok("greet param message_template set \"Bye, ${ev.sender.name}.\"");
    assert_eq!(answers(&mut rig, "hi"), ["Bye, Jane Doe."]);
    assert_eq!(shown_action(&mut rig), "im $ev.sender $$params.message_template");
}

#[test]
fn a_global_and_a_parameter_of_the_handler_depended_on() {
    // Scenario "A global, and a parameter of the handler depended on".
    let mut rig = Rig::new();
    rig.global_ok("motd type string");
    rig.global_ok("motd set \"Today: ${ev.text}\"");
    rig.set(&[
        "news event im:avatar",
        "news action say $$globals.motd",
        "news enable",
        "greet event im:avatar",
        "greet param message_template type string",
        "greet param message_template set \"Hi, ${ev.sender.name}\"",
        "greet action im jane.doe seen",
        "greet enable",
        "greet:again event im:avatar",
        "greet:again action say $$parent.params.message_template",
        "greet:again enable",
    ]);
    let said = says(&mut rig, "rain");
    assert_eq!(said, ["Today: rain", "Hi, Jane Doe"]);
}

#[test]
fn a_kept_template_without_a_value_is_null() {
    // Scenario "No value".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param message_template type string",
        "greet action im $ev.sender $$params.message_template",
        "greet enable",
    ]);
    assert_eq!(answers(&mut rig, "hi"), [] as [String; 0]);
    assert_eq!(
        faults(&mut rig),
        ["handler greet: gave up on im:avatar: `$$params.message_template` is absent"]
    );
}

#[test]
fn a_kept_text_that_does_not_read_is_null_with_a_line() {
    // Scenario "Changed to a text that does not read".
    let mut rig = kept("Hello, ${ev.sender.name}!");
    rig.ok("greet enable");
    rig.ok("greet param message_template set \"Hello, ${ev.sendr.name}\"");
    assert_eq!(answers(&mut rig, "hi"), [] as [String; 0]);
    let log = faults(&mut rig);
    // Once for the firing, beside the line that gives it up.
    assert_eq!(
        log,
        [
            "handler greet: `$$params.message_template` holds `Hello, ${ev.sendr.name}`, which does not read as a \
             template: `$ev.sendr.name`: an `im:avatar` event has no field `sendr`",
            "handler greet: gave up on im:avatar: `$$params.message_template` is absent",
        ]
    );
    assert_eq!(rig.state("greet"), "enabled");
    // And once more for the next.
    assert_eq!(answers(&mut rig, "hi"), [] as [String; 0]);
    assert_eq!(faults(&mut rig).len(), 2);
    // Scenario "Braces that are not closed".
    rig.ok("greet param message_template set \"Hello, ${ev.sender.name\"");
    assert_eq!(answers(&mut rig, "hi"), [] as [String; 0]);
    let log = faults(&mut rig);
    assert!(log.iter().any(|line| line.contains("closed with `}`")), "{log:?}");
    // Scenario "Put right again".
    rig.ok("greet param message_template set \"Hello, ${ev.sender.name}!\"");
    assert_eq!(answers(&mut rig, "hi"), ["Hello, Jane Doe!"]);
    // A kept text that is no text for the event: read by the test and by
    // the action, with one line for the firing.
    let mut rig = kept("Hi");
    rig.ok("greet filter add $$params.message_template is null");
    rig.ok("greet enable");
    rig.ok("greet param message_template set \"${ev.amount}\"");
    assert_eq!(answers(&mut rig, "hi"), [] as [String; 0]);
    let log = faults(&mut rig);
    assert_eq!(
        log.iter().filter(|line| line.contains("does not read as a template")).count(),
        1,
        "{log:?}"
    );
}

#[test]
fn a_kept_template_read_again_after_a_lookup() {
    // A firing read again after a lookup reads the pieces kept.
    let mut rig = kept("Hello, ${ev.sender.display_name}!");
    rig.ok("greet enable");
    rig.fire(&janes("hi"));
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    let (lookup, outcome) = janes_names("JD");
    rig.looked_up(lookup, outcome);
    assert_eq!(rig.sent(), [pair("greet", "Hello, JD!")]);
    // Two words of one template are equal, whatever each has cut.
    let word = Word::read("$$params.message_template").unwrap();
    assert_eq!(word.clone(), word);
}

#[test]
fn a_kept_dollar_lookup_and_text_of_a_sender() {
    // Scenario "A dollar as text".
    let mut rig = kept("x");
    rig.ok("greet enable");
    rig.ok("greet param message_template set \"costs \\${5}\"");
    assert_eq!(answers(&mut rig, "hi"), ["costs ${5}"]);
    // Scenario "A value that is looked up".
    let mut rig = kept("Hello, ${ev.sender.display_name}!");
    rig.ok("greet enable");
    rig.fire(&janes("hi"));
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    let (lookup, outcome): (Lookup, Outcome) = janes_names("JD");
    rig.looked_up(lookup, outcome);
    assert_eq!(rig.sent(), [pair("greet", "Hello, JD!")]);
    // Scenario "What somebody wrote".
    let mut rig = kept("You wrote: ${ev.text}");
    rig.set(&["greet param secret type string", "greet param secret set hidden", "greet enable"]);
    assert_eq!(answers(&mut rig, "${params.secret}"), ["You wrote: ${params.secret}"]);
    // What the README warns of: an action that copies the text of an
    // event into the variable hands it to whoever wrote it.
    let mut rig = kept("x");
    rig.set(&[
        "greet param secret type string",
        "greet param secret set hidden",
        "greet action \"\n  handler this param message_template set $ev.text\n  im $ev.sender $$params.message_template\n\"",
        "greet enable",
    ]);
    assert_eq!(answers(&mut rig, "${params.secret}"), ["hidden"]);
}

// -------------------------------------------------------------- show

#[test]
fn a_template_is_shown_as_it_reads_again() {
    // Scenario "A template" of "A braced value as show gives it".
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    rig.ok(r#"greet action im $ev.sender ${"Hello, ${ ev.sender.name }! \${x} \"hi\""}"#);
    assert_eq!(shown_action(&mut rig), r#"im $ev.sender $"Hello, ${ev.sender.name}! \${x} \"hi\"""#);
    // Scenario "A value with a quoted argument in a template".
    let written = r#"say $"to ${grid.avatars.by_name(\"Jane Doe\").uuid}""#;
    rig.ok(&format!("greet action {written}"));
    assert_eq!(shown_action(&mut rig), written);
    // Scenario "A kept template".
    rig.ok("greet action im $ev.sender ${$params.message_template}");
    assert_eq!(shown_action(&mut rig), "im $ev.sender $$params.message_template");
}

#[test]
fn every_template_read_is_shown_in_a_form_that_reads_as_it() {
    for (word, shown) in [
        (r#"$"Hello, ${ev.sender.name}!""#, r#"$"Hello, ${ev.sender.name}!""#),
        (r#"${"Hello, ${ev.sender.name}!"}"#, r#"$"Hello, ${ev.sender.name}!""#),
        (r#"$"a   b: ${ev.text}""#, r#"$"a   b: ${ev.text}""#),
        (
            r#"$"costs $${params.n}, or L$5 for you""#,
            r#"$"costs $${params.n}, or L$5 for you""#,
        ),
        (r#"$"Hi, ${ev.sender.name}.""#, r#"$"Hi, ${ev.sender.name}.""#),
        (r#"$"hello ${me.name}""#, r#"$"hello ${me.name}""#),
        (r#"$"${ev.sender.uuid}/${ev.text}""#, r#"$"${ev.sender.uuid}/${ev.text}""#),
        (r#"$"${ev.sender.name}: ${ev.text}""#, r#"$"${ev.sender.name}: ${ev.text}""#),
        (r#"$"${ev.text} Resident""#, r#"$"${ev.text} Resident""#),
        (r#"$"${ev.text}""#, r#"$"${ev.text}""#),
        (r#"$"n is ${params.n}""#, r#"$"n is ${params.n}""#),
        (r#"$"from ${ev.sender.uuid}""#, r#"$"from ${ev.sender.uuid}""#),
        (r#"$"${friends.count()} friends""#, r#"$"${friends.count()} friends""#),
        (r#"$"Hello, ${ev.sender.display_name}!""#, r#"$"Hello, ${ev.sender.display_name}!""#),
        (
            r#"$"Hello, ${ev.sender.display_name.quick()}!""#,
            r#"$"Hello, ${ev.sender.display_name.quick()}!""#,
        ),
        (r#"$"offer: ${ev.text}""#, r#"$"offer: ${ev.text}""#),
        (r#"$"she said \"${ev.text}\" and left""#, r#"$"she said \"${ev.text}\" and left""#),
        (r#"$"write \${ev.text} for the text""#, r#"$"write \${ev.text} for the text""#),
        (r#"$"a\b \\ c""#, r#"$"a\\b \\ c""#),
        (
            r#"$"Her UUID is ${grid.avatars.by_name(\"Jane Doe\").uuid}""#,
            r#"$"Her UUID is ${grid.avatars.by_name(\"Jane Doe\").uuid}""#,
        ),
        (
            r#"$"${ev.sender.display_name} or ${grid.avatars.by_name(\"Jane Doe\").name}""#,
            r#"$"${ev.sender.display_name} or ${grid.avatars.by_name(\"Jane Doe\").name}""#,
        ),
        (
            r#"$"${nearby.avatars.find(name, \"a, b\")}""#,
            r#"$"${nearby.avatars.find(name, \"a, b\")}""#,
        ),
        (
            "$\"Hello, ${ev.sender.name}.\nI am a bot.\"",
            "$\"Hello, ${ev.sender.name}.\nI am a bot.\"",
        ),
        (r#"$"just  text""#, r#"$"just  text""#),
        (r#"$"Hello, ${ev.sender}""#, r#"$"Hello, ${ev.sender}""#),
        (r#"$"ready: ${friends.ready()}""#, r#"$"ready: ${friends.ready()}""#),
        (r#"$"paid ${ev.amount}""#, r#"$"paid ${ev.amount}""#),
        (r#"$"${ev.sender.name}""#, r#"$"${ev.sender.name}""#),
        (r#"$"""#, r#"$"""#),
        ("$$params.message_template", "$$params.message_template"),
        ("${$params.message_template}", "$$params.message_template"),
        ("$$globals.motd", "$$globals.motd"),
        ("$$parent.params.message_template", "$$parent.params.message_template"),
    ] {
        reads_again(word, shown);
    }
    // In a method's argument, the template is shown as it reads.
    for written in [
        r#"${grid.avatars.by_name($"${ev.text} Resident")}"#,
        r#"${nearby.avatars.find(name, $"${ev.text} Resident")}"#,
    ] {
        let word = Word::read(written).unwrap();
        assert_eq!(word.to_string(), written);
        assert_eq!(Word::read(&word.to_string()), Ok(word));
    }
}
