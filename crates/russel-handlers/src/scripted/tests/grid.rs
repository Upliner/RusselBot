//! `$grid.avatars` and `$grid.groups` and their lookups, `by_name()`,
//! `by_uuid()` and `lookup()`: how they are written, typed, read and
//! shown, and what an avatar or a group that is not found gives.

use super::requests::{answer, builders, dancers, jane_doe, tp};
use super::*;
use russel_core::events::{AvatarName, Found, GroupName, Lookup};
use russel_core::lookups::too_late;
use russel_core::msglog::NAME_WAIT;
use russel_protocol::names::Names;

fn sam() -> Uuid {
    Uuid::from_bytes([0x55; 16])
}

pub(super) fn by_name(name: &str) -> Lookup {
    Lookup::Avatar(AvatarName::of(name))
}

fn names(legacy: &str, display: &str) -> Names {
    Names {
        legacy: legacy.to_string(),
        display: display.to_string(),
    }
}

/// Jane Doe as the grid's search finds her: her UUID and her name.
pub(super) fn jane_found() -> Outcome {
    Ok(Found::Avatar(events::Avatar::new(jane(), "Jane Doe", None)))
}

fn sam_found() -> Outcome {
    Ok(Found::Avatar(events::Avatar::new(sam(), "Sam Poe", None)))
}

fn nobody(name: &str) -> Outcome {
    Err(format!("the grid knows nobody named `{name}`"))
}

/// The lines of the log that tell of a lookup that failed or of an event
/// turned away.
fn failures(rig: &mut Rig) -> Vec<String> {
    let failed = |line: &String| line.contains(": lookup of ") || line.contains(": turned away ");
    rig.log().into_iter().filter(failed).collect()
}

/// Where the messages went: the UUID each was sent to, and its text.
fn sent_to(rig: &mut Rig) -> Vec<(String, String)> {
    std::mem::take(&mut rig.done)
        .into_iter()
        .map(|(_, to, text, _)| (to, text))
        .collect()
}

/// A rig with the enabled handler `relay` for `im:avatar`, which sends
/// the avatar a message names `you were asked for`.
fn relaying() -> Rig {
    let mut rig = Rig::new();
    rig.set(&[
        "relay event im:avatar",
        "relay action im ${grid.avatars.by_name($ev.text)} \"you were asked for\"",
        "relay enable",
    ]);
    rig
}

/// A rig with `name` for `event` with these lines, enabled.
fn made(name: &str, event: &str, lines: &[&str]) -> Rig {
    let mut rig = Rig::new();
    rig.ok(&format!("{name} event {event}"));
    for line in lines {
        rig.ok(&format!("{name} {line}"));
    }
    rig.ok(&format!("{name} enable"));
    rig
}

/// What `enable` answers a handler for `event` made of these lines with.
fn enabling(event: &str, lines: &[&str]) -> Result<String, String> {
    let mut rig = Rig::new();
    rig.ok(&format!("greet event {event}"));
    for line in lines {
        rig.ok(&format!("greet {line}"));
    }
    if !lines.iter().any(|line| line.starts_with("action")) {
        rig.ok("greet action im jane.doe seen");
    }
    rig.run("greet enable")
}

/// The value `word` stands for, read as an argument and written again,
/// reads as the same value.
fn reads_again(word: &str) -> String {
    let read = Word::read(word).unwrap_or_else(|reason| panic!("{word}: {reason}"));
    let shown = read.to_string();
    assert_eq!(Word::read(&shown).as_ref(), Ok(&read), "{word} is shown as {shown}");
    shown
}

// ------------------------------------------------------ writing the grid

#[test]
fn the_grid_alone_is_no_value() {
    // Scenario "The grid alone".
    let mut rig = Rig::new();
    rig.ok("relay event im:avatar");
    for word in ["$grid", "$grid.avatars", "${grid.avatars}"] {
        let reason = rig.err(&format!("relay action im {word} hello"));
        assert!(reason.starts_with(&format!("`{word}` is no value")), "{reason}");
        for lookup in ["`by_name()`", "`by_uuid()`", "`lookup()`"] {
            assert!(reason.contains(lookup), "{word}: {reason}");
        }
    }
    assert!(rig.ok("relay show").contains("action: none"));
}

#[test]
fn another_field_of_the_grid() {
    // Scenario "Another field", and every other field of `$grid`.
    let mut rig = Rig::new();
    rig.ok("relay event im:avatar");
    for word in [
        "${grid.objects.by_name(Box)}",
        "$grid.objects",
        "${grid.avatar.by_name(x)}",
        "${grid.group.by_name(x)}",
    ] {
        let reason = rig.err(&format!("relay filter add {word} is null"));
        assert!(
            reason.contains("`$grid` has the fields `avatars` and `groups` and no other"),
            "{word}: {reason}"
        );
        for lookup in ["`by_name()`", "`by_uuid()`", "`lookup()`"] {
            assert!(reason.contains(lookup), "{word}: {reason}");
        }
    }
}

#[test]
fn the_avatars_of_the_grid_are_not_counted_or_searched() {
    // Scenario "Not counted, not searched", and a field or another method
    // after `avatars`.
    let mut rig = Rig::new();
    rig.ok("relay event im:avatar");
    for test in [
        "$grid.avatars.count() > 0",
        "${grid.avatars.find(name, x)} is null",
        "${grid.avatars.find_quick(name, x)} is null",
        "$grid.avatars.name == x",
        "$grid.avatars.by_name == x",
        "$grid.avatars.ready() == true",
        "$grid.avatars is empty",
    ] {
        let reason = rig.err(&format!("relay filter add {test}"));
        assert!(
            reason.contains("the avatars of the grid are looked up and not listed"),
            "{test}: {reason}"
        );
        assert!(reason.contains("`by_name()`"), "{test}: {reason}");
    }
}

#[test]
fn the_avatars_of_the_grid_are_no_list() {
    // Scenario "No list".
    let mut rig = Rig::new();
    rig.ok("relay event im:avatar");
    for right in ["$grid.avatars", "$grid", "${grid.avatars}"] {
        for op in ["in", "not in"] {
            let reason = rig.err(&format!("relay filter add $ev.sender {op} {right}"));
            assert!(reason.contains("the right of `in` and `not in` is"), "{right}: {reason}");
            assert!(
                reason.contains("is a list") || reason.contains("a list or a set"),
                "{right}: {reason}"
            );
            assert!(reason.contains("not listed"), "{right}: {reason}");
        }
    }
}

#[test]
fn a_lookup_is_written_in_braces() {
    // Scenario "Without braces".
    let mut rig = Rig::new();
    rig.ok("relay event im:avatar");
    for word in [
        "$grid.avatars.by_name(jane.doe)",
        "$grid.avatars.by_uuid($ev.text)",
        "$grid.avatars.lookup($ev.text).name",
    ] {
        let reason = rig.err(&format!("relay filter add {word} is null"));
        assert!(reason.starts_with(&format!("`{word}`")), "{reason}");
        assert!(reason.contains("a call with arguments is written in braces"), "{word}: {reason}");
    }
    // In braces it is taken.
    rig.ok("relay filter add ${grid.avatars.by_name(jane.doe)} is null");
}

#[test]
fn a_lookup_follows_the_avatars_of_the_grid_only() {
    // Scenario "A lookup after another value".
    let mut rig = Rig::new();
    rig.ok("relay event im:avatar");
    for word in [
        "${ev.sender.by_name(x)}",
        "${ev.text.lookup($ev.text)}",
        "${me.by_uuid(x)}",
        "${me.name.by_name(x)}",
        "${grid.avatars.by_name(x).by_name(y)}",
    ] {
        let reason = rig.err(&format!("relay filter add {word} is null"));
        assert!(reason.contains("()` follows `$grid.avatars`"), "{word}: {reason}");
    }
    let reason = rig.err("relay filter add ${ev.sender.by_name(x)} is null");
    assert!(reason.contains("`by_name()` follows `$grid.avatars`"), "{reason}");
}

#[test]
fn a_lookup_takes_one_argument() {
    // Scenario "No argument, or two".
    let mut rig = Rig::new();
    rig.ok("relay event im:avatar");
    for (word, takes) in [
        ("${grid.avatars.by_name()}", "`by_name()` takes one name"),
        ("${grid.avatars.by_name(Jane, Doe)}", "`by_name()` takes one name"),
        ("${grid.avatars.by_uuid()}", "`by_uuid()` takes one UUID"),
        ("${grid.avatars.lookup(a, b, c)}", "`lookup()` takes one name or UUID"),
    ] {
        let reason = rig.err(&format!("relay filter add {word} is null"));
        assert!(reason.contains(takes), "{word}: {reason}");
    }
    let reason = rig.err("relay filter add ${grid.avatars.by_name(Jane, Doe)} is null");
    assert!(reason.contains("is given 2"), "{reason}");
    // A bracket left open.
    let reason = rig.err("relay filter add ${grid.avatars.by_name(Jane} is null");
    assert!(reason.contains("the bracket after `by_name` is not closed"), "{reason}");
}

#[test]
fn a_name_with_a_blank() {
    // Scenario "A name with a blank" of "Arguments of a method".
    let mut spaced = Rig::new();
    spaced.set(&[
        "relay event im:avatar",
        "relay filter add ${grid.avatars.by_name( \"Jane Doe\" )} in $friends",
    ]);
    let mut tight = Rig::new();
    tight.set(&[
        "relay event im:avatar",
        "relay filter add ${grid.avatars.by_name(\"Jane Doe\")} in $friends",
    ]);
    assert_eq!(spaced.ok("relay show"), tight.ok("relay show"));
    assert_eq!(
        Word::read("${grid.avatars.by_name( \"Jane Doe\" )}"),
        Word::read("${grid.avatars.by_name(\"Jane Doe\")}")
    );
}

#[test]
fn a_root_that_is_none_names_the_grid() {
    let mut rig = Rig::new();
    rig.ok("relay event im:avatar");
    for word in ["$gridx", "$grids.avatars"] {
        let reason = rig.err(&format!("relay action im {word} hello"));
        assert!(reason.starts_with(&format!("`{word}` is no value: a value is `$ev`")), "{reason}");
        assert!(reason.contains("a lookup of `$grid.avatars`"), "{reason}");
    }
}

// ------------------------------------------------------------- typing

#[test]
fn the_argument_has_the_type_of_its_lookup() {
    // Scenarios "A number as the name", "A text as the UUID" and "An
    // avatar as the argument".
    let reason = enabling("money:received", &["filter add ${grid.avatars.by_name($ev.amount)} is null"]).unwrap_err();
    assert!(reason.contains("`amount`") && reason.contains("`string`"), "{reason}");
    let reason = enabling("im:avatar", &["filter add ${grid.avatars.by_uuid($ev.text)} is null"]).unwrap_err();
    assert!(reason.contains("`string`") && reason.contains("`uuid`"), "{reason}");
    let reason = enabling("im:avatar", &["filter add ${grid.avatars.by_uuid(hello)} is null"]).unwrap_err();
    assert!(reason.contains("`hello`") && reason.contains("`uuid`"), "{reason}");
    let reason = enabling("im:avatar", &["filter add ${grid.avatars.lookup($ev.sender)} is null"]).unwrap_err();
    assert!(reason.contains("`Avatar`"), "{reason}");
    assert!(reason.contains("`lookup()` takes a `string` or a `uuid`"), "{reason}");
    // What each takes.
    for test in [
        "${grid.avatars.by_name($ev.text)} is null",
        "${grid.avatars.by_name($ev.sender.display_name)} is null",
        "${grid.avatars.by_name($ev.text.lower())} is null",
        "${grid.avatars.by_name(\"Jane Doe\")} is null",
        "${grid.avatars.by_name(jane)} is null",
        "${grid.avatars.by_uuid($ev.sender.uuid)} is null",
        &format!("${{grid.avatars.by_uuid({})}} is null", jane()),
        "${grid.avatars.lookup($ev.text)} is null",
        "${grid.avatars.lookup($ev.sender.uuid)} is null",
        "${grid.avatars.lookup(hello)} is null",
    ] {
        assert!(enabling("im:avatar", &[&format!("filter add {test}")]).is_ok(), "{test}");
    }
    // A variable of the type.
    let lines = ["param boss type uuid", "filter add ${grid.avatars.by_uuid($params.boss)} is null"];
    assert!(enabling("im:avatar", &lines).is_ok());
    let lines = ["param boss type int", "filter add ${grid.avatars.lookup($params.boss)} is null"];
    assert!(enabling("im:avatar", &lines).unwrap_err().contains("`int`"));
}

#[test]
fn the_avatar_found_is_an_avatar() {
    // Scenarios "In a pause key", "A field of the avatar found", "After a
    // lookup of the grid" of "Where a method may stand" and "An avatar of
    // the grid" of "Values in a command".
    for line in [
        "pause key ${grid.avatars.by_name($ev.text)}",
        "action im $ev.sender ${grid.avatars.by_name($ev.text).uuid.into<string>()}",
        "filter add ${grid.avatars.by_name($ev.text).get()} in $friends",
        "filter add ${grid.avatars.by_name($ev.text).quick()} in $friends",
        "filter add ${grid.avatars.by_name($ev.text).must()} == $ev.sender",
        "filter add ${grid.avatars.by_name($ev.text)} != $me",
        "filter add ${grid.avatars.by_name($ev.text).ready()} == false",
        "filter add ${grid.avatars.by_name($ev.text).must().display_name} == JD",
        "filter add ${grid.avatars.by_name($ev.text).name.get()} == x",
        "filter add ${grid.avatars.by_name($ev.text)} is Avatar",
        "action im ${grid.avatars.by_name($ev.text)} \"you were asked for\"",
    ] {
        assert!(
            enabling("im:avatar", &[line]).is_ok(),
            "{line}: {:?}",
            enabling("im:avatar", &[line])
        );
    }
    // The key is an `Avatar`: kept by UUID, as `$ev.sender` is.
    let mut rig = made(
        "relay",
        "im:avatar",
        &["pause key ${grid.avatars.by_name($ev.text)}", "action im $ev.sender hi"],
    );
    let shown = rig.ok("relay show");
    assert!(shown.contains("${grid.avatars.by_name($ev.text)}"), "{shown}");
    // An `Avatar` has no order, and `ready()` is no avatar.
    let reason = enabling("im:avatar", &["filter add ${grid.avatars.by_name($ev.text)} > 5"]).unwrap_err();
    assert!(reason.contains("`Avatar`"), "{reason}");
    let reason = enabling("im:avatar", &["filter add ${grid.avatars.by_name($ev.text).ready().name} == x"]).unwrap_err();
    assert!(reason.contains("`ready()` gives a `bool`"), "{reason}");
    let reason = enabling("im:avatar", &["filter add ${grid.avatars.by_name($ev.text).must().get()} == x"]).unwrap_err();
    assert!(reason.contains("no lazy field"), "{reason}");
    let reason = enabling("im:avatar", &["filter add ${grid.avatars.by_name($ev.text).state} == x"]).unwrap_err();
    assert!(reason.contains("`state`"), "{reason}");
    // A search after it is refused, naming its type.
    let reason = enabling("im:avatar", &["filter add ${grid.avatars.by_name($ev.text).find(name, x)} is null"]).unwrap_err();
    assert!(reason.contains("`Avatar`") && reason.contains("`find()`"), "{reason}");
}

// ---------------------------------------------------- the avatars of the grid

#[test]
fn a_message_for_someone_named() {
    // Scenarios "A message for someone named" and "Whatever the case".
    for text in ["Jane Doe", "jane.doe", "JANE DOE"] {
        let mut rig = relaying();
        rig.fire(&johns(text));
        assert_eq!(rig.lookups(), [by_name("jane doe")], "{text}");
        assert_eq!(rig.count(), 0, "it waits for the lookup");
        rig.looked_up(by_name("jane doe"), jane_found());
        assert_eq!(
            sent_to(&mut rig),
            [(jane().to_string(), "you were asked for".to_string())],
            "{text}"
        );
        assert_eq!(failures(&mut rig), [] as [String; 0]);
    }
}

#[test]
fn a_test_before_the_lookup_spares_the_search() {
    // The filter is read in its order: a stranger's message asks the grid
    // nothing, a friend's has the name looked up.
    let mut rig = made(
        "relay",
        "im:avatar",
        &[
            "filter add $ev.sender in $friends",
            "action im ${grid.avatars.by_name($ev.text)} \"you were asked for\"",
        ],
    );
    rig.sight.friends = Some(vec![jane()]);
    rig.fire(&johns("Jane Doe"));
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
    assert_eq!(rig.count(), 0);
    rig.sight.friends = Some(vec![john()]);
    rig.fire(&johns("Jane Doe"));
    assert_eq!(rig.lookups(), [by_name("jane doe")]);
    rig.looked_up(by_name("jane doe"), jane_found());
    assert_eq!(sent_to(&mut rig), [(jane().to_string(), "you were asked for".to_string())]);
}

#[test]
fn a_name_written_out() {
    // Scenario "A name written out".
    let mut rig = made("hello", "im:avatar", &["action im ${grid.avatars.by_name(\"Jane Doe\")} hello"]);
    rig.fire(&johns("hi"));
    assert_eq!(rig.lookups(), [by_name("jane doe")]);
    rig.looked_up(by_name("jane doe"), jane_found());
    assert_eq!(sent_to(&mut rig), [(jane().to_string(), "hello".to_string())]);
}

#[test]
fn by_uuid() {
    // Scenario "By UUID": the names of the avatar are looked up.
    let mut rig = Rig::new();
    rig.set(&[
        "relay event im:avatar",
        "relay param boss type uuid",
        &format!("relay param boss set {}", jane()),
        "relay action im $ev.sender ${grid.avatars.by_uuid($params.boss).name}",
        "relay enable",
    ]);
    rig.fire(&johns("who is the boss?"));
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    rig.looked_up(Lookup::Names(jane()), Ok(Found::Names(names("Jane Doe", "JD"))));
    assert_eq!(sent_to(&mut rig), [(john().to_string(), "Jane Doe".to_string())]);
}

#[test]
fn either() {
    // Scenario "Either".
    let mut rig = made("who", "im:avatar", &["action im $ev.sender ${grid.avatars.lookup($ev.text).name}"]);
    rig.fire(&johns("jane doe"));
    assert_eq!(rig.lookups(), [by_name("jane doe")]);
    rig.looked_up(by_name("jane doe"), jane_found());
    rig.fire(&johns(&jane().to_string()));
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    rig.looked_up(Lookup::Names(jane()), Ok(Found::Names(names("Jane Doe", "JD"))));
    assert_eq!(rig.sent(), [pair("who", "Jane Doe"), pair("who", "Jane Doe")]);
    // A UUID in capitals, and one with blanks around it, are read as
    // `events::read` reads a written `Avatar`.
    rig.fire(&johns(&jane().to_string().to_uppercase()));
    assert_eq!(rig.sent(), [pair("who", "Jane Doe")], "the names are kept with the sight");
}

#[test]
fn a_field_of_the_avatar_found() {
    // Scenario "A field of the avatar found".
    let mut rig = made(
        "who",
        "im:avatar",
        &["action im $ev.sender ${grid.avatars.by_name($ev.text).uuid.into<string>()}"],
    );
    rig.fire(&johns("Jane Doe"));
    rig.looked_up(by_name("jane doe"), jane_found());
    assert_eq!(sent_to(&mut rig), [(john().to_string(), jane().to_string())]);
}

#[test]
fn in_a_test() {
    // Scenario "In a test".
    let mut rig = made(
        "friendly",
        "im:avatar",
        &[
            "filter add ${grid.avatars.by_name($ev.text)} in $friends",
            "action im $ev.sender friend",
        ],
    );
    rig.sight.friends = Some(vec![jane()]);
    rig.sight.looked_up.push((by_name("jane doe"), jane_found()));
    rig.sight.looked_up.push((by_name("sam poe"), sam_found()));
    rig.fire(&johns("Jane Doe"));
    rig.fire(&johns("Sam Poe"));
    assert_eq!(rig.sent(), [pair("friendly", "friend")]);
}

#[test]
fn kept_in_a_variable() {
    // Scenario "Kept in a variable".
    let mut rig = made(
        "invite",
        "im:avatar",
        &[
            "param guests type set<Avatar>",
            "action handler this param guests add ${grid.avatars.by_name($ev.text)}",
        ],
    );
    rig.fire(&johns("Jane Doe"));
    rig.looked_up(by_name("jane doe"), jane_found());
    let shown = rig.ok("invite param guests show");
    assert!(shown.contains(&jane().to_string()), "kept by her UUID: {shown}");
    let mut guests = made(
        "guest",
        "im:avatar",
        &[
            "param guests type set<Avatar>",
            "filter add $ev.sender in $params.guests",
            "action im $ev.sender welcome",
        ],
    );
    guests.ok(&format!("guest param guests add {}", jane()));
    guests.fire(&janes("hi"));
    assert_eq!(guests.sent(), [pair("guest", "welcome")]);
}

#[test]
fn in_a_pause_key() {
    // Scenario "In a pause key", read: the key waits for the lookup.
    let mut rig = made(
        "relay",
        "im:avatar",
        &[
            "pause key ${grid.avatars.by_name($ev.text)}",
            "pause period 1h",
            "action im $ev.sender noted",
        ],
    );
    rig.fire(&johns("Jane Doe"));
    assert_eq!(rig.lookups(), [by_name("jane doe")]);
    rig.looked_up(by_name("jane doe"), jane_found());
    assert_eq!(rig.sent(), [pair("relay", "noted")]);
    // The same avatar again, by another spelling: paused.
    rig.fire(&johns("jane.doe"));
    assert_eq!(rig.count(), 0);
}

// ------------------------------------------------ reading a lookup of the grid

#[test]
fn known_already() {
    // Scenario "Known already": a name a command resolved.
    let mut rig = made(
        "known",
        "im:avatar",
        &[
            "filter add ${grid.avatars.by_name(\"Jane Doe\").quick()} is not null",
            "action im $ev.sender yes",
        ],
    );
    rig.sight.resolved = vec![events::Avatar::new(jane(), "Jane Doe", None)];
    rig.fire(&johns("hi"));
    assert_eq!(rig.sent(), [pair("known", "yes")]);
    assert_eq!(rig.lookups(), []);
    // So does a name whose avatar the bot has the names of, whatever the
    // method, and by UUID.
    let mut rig = made(
        "who",
        "im:avatar",
        &["action im $ev.sender ${grid.avatars.lookup($ev.text).display_name}"],
    );
    rig.sight.names = vec![(jane(), names("Jane Doe", "JD"))];
    rig.fire(&johns("jane.doe"));
    rig.fire(&johns(&jane().to_string()));
    assert_eq!(rig.sent(), [pair("who", "JD"), pair("who", "JD")]);
    assert_eq!(rig.lookups(), []);
}

#[test]
fn not_known_as_it_is() {
    // Scenarios "Not known, as it is" and "Quick after a cast".
    for test in [
        "${grid.avatars.by_name(\"Sam Poe\").quick()} is null",
        "$ev.text.into<Avatar>().quick() is null",
    ] {
        let mut rig = made("unknown", "im:avatar", &[&format!("filter add {test}"), "action im $ev.sender no"]);
        rig.fire(&johns("Sam Poe"));
        assert_eq!(rig.sent(), [pair("unknown", "no")], "{test}");
        assert_eq!(rig.lookups(), [], "{test}");
        assert_eq!(failures(&mut rig), [] as [String; 0]);
    }
    let mut rig = made(
        "known",
        "im:avatar",
        &["filter add $ev.text.into<Avatar>().quick() is not null", "action im $ev.sender yes"],
    );
    rig.sight.names = vec![(jane(), names("Jane Doe", "JD"))];
    rig.fire(&johns("Jane Doe"));
    rig.fire(&johns("Sam Poe"));
    assert_eq!(rig.sent(), [pair("known", "yes")]);
    assert_eq!(rig.lookups(), []);
}

#[test]
fn waited_for() {
    // Scenario "Waited for".
    let mut rig = made(
        "sam",
        "im:avatar",
        &[
            "filter add ${grid.avatars.by_name(\"Sam Poe\")} is not null",
            "action im $ev.sender found",
        ],
    );
    rig.fire(&johns("hi"));
    assert_eq!(rig.lookups(), [by_name("sam poe")]);
    assert_eq!(rig.count(), 0);
    rig.later(1);
    rig.looked_up(by_name("sam poe"), sam_found());
    assert_eq!(rig.sent(), [pair("sam", "found")]);
}

#[test]
fn ready_or_not() {
    // Scenario "Ready or not".
    let mut rig = made(
        "sam",
        "im:avatar",
        &[
            "filter add ${grid.avatars.by_name(\"Sam Poe\").ready()} == false",
            "action im $ev.sender not yet",
        ],
    );
    rig.fire(&johns("hi"));
    assert_eq!(rig.sent(), [pair("sam", "not yet")]);
    assert_eq!(rig.lookups(), []);
    rig.sight.resolved = vec![events::Avatar::new(sam(), "Sam Poe", None)];
    rig.fire(&johns("hi"));
    assert_eq!(rig.count(), 0);
}

#[test]
fn two_handlers_one_search() {
    // Scenario "Two handlers, one search".
    let mut rig = Rig::new();
    for name in ["first", "second"] {
        rig.set(&[
            &format!("{name} event im:avatar"),
            &format!("{name} action im ${{grid.avatars.by_name($ev.text)}} \"from {name}\""),
            &format!("{name} enable"),
        ]);
    }
    rig.fire(&johns("Sam Poe"));
    assert_eq!(rig.lookups(), [by_name("sam poe")], "asked once");
    rig.looked_up(by_name("sam poe"), sam_found());
    assert_eq!(rig.sent(), [pair("first", "from first"), pair("second", "from second")]);
}

#[test]
fn a_field_after_a_method() {
    // Scenario "A field after a method": the display name the lookup did
    // not give is looked up as that of any avatar.
    let mut rig = made(
        "display",
        "im:avatar",
        &["action im $ev.sender ${grid.avatars.by_name($ev.text).must().display_name}"],
    );
    rig.fire(&johns("Jane Doe"));
    assert_eq!(rig.lookups(), [by_name("jane doe")]);
    rig.looked_up(by_name("jane doe"), jane_found());
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    rig.looked_up(Lookup::Names(jane()), Ok(Found::Names(names("Jane Doe", "JD"))));
    assert_eq!(rig.sent(), [pair("display", "JD")]);
    // Where it gave it, nothing more is asked.
    let mut rig = made(
        "display",
        "im:avatar",
        &["action im $ev.sender ${grid.avatars.by_name($ev.text).must().display_name}"],
    );
    rig.fire(&johns("Jane Doe"));
    assert_eq!(rig.lookups(), [by_name("jane doe")]);
    let named = names("Jane Doe", "JD");
    let found = Ok(Found::Avatar(events::Avatar::new(jane(), "Jane Doe", Some(&named))));
    rig.looked_up(by_name("jane doe"), found);
    assert_eq!(rig.lookups(), []);
    assert_eq!(rig.sent(), [pair("display", "JD")]);
}

#[test]
fn a_value_that_is_looked_up_first() {
    // Scenario "A value that is looked up first".
    let mut rig = made(
        "display",
        "im:avatar",
        &[
            "filter add ${grid.avatars.by_name($ev.sender.display_name)} is not null",
            "action im $ev.sender found",
        ],
    );
    rig.fire(&janes("hi"));
    assert_eq!(rig.lookups(), [Lookup::Names(jane())], "her names first");
    rig.looked_up(Lookup::Names(jane()), Ok(Found::Names(names("Jane Doe", "Janey"))));
    assert_eq!(rig.lookups(), [by_name("janey")], "then the avatar named as her display name");
    let janey = Uuid::from_bytes([0x3A; 16]);
    rig.looked_up(
        by_name("janey"),
        Ok(Found::Avatar(events::Avatar::new(janey, "Janey Resident", None))),
    );
    assert_eq!(rig.sent(), [pair("display", "found")]);
}

#[test]
fn an_absent_value() {
    // Scenario "An absent value": a teleport offer without a text.
    let mut rig = made(
        "tp",
        "request",
        &[
            "filter add ${grid.avatars.by_name($ev.text)} is null",
            "action im jane.doe \"no text\"",
        ],
    );
    let offer = rig.waits(perms::Request::new(jane_doe(), tp()), &[]);
    rig.fire(&offer);
    assert_eq!(rig.sent(), [pair("tp", "no text")]);
    assert_eq!(rig.lookups(), [], "nothing is asked");
    assert_eq!(failures(&mut rig), [] as [String; 0]);
}

// -------------------------------------------------- an avatar that is not found

#[test]
fn nobody_of_that_name() {
    // Scenario "Nobody of that name".
    let mut rig = relaying();
    rig.fire(&johns("Nobody Here"));
    rig.looked_up(by_name("nobody here"), nobody("nobody here"));
    assert_eq!(rig.count(), 0, "nothing is sent");
    let lines = failures(&mut rig);
    assert_eq!(
        lines,
        ["handler relay: lookup of `${grid.avatars.by_name($ev.text)}` failed: the grid knows nobody named `nobody here`"]
    );
}

#[test]
fn asked_whether_there_is_one() {
    // Scenario "Asked whether there is one".
    let mut rig = made(
        "nobody",
        "im:avatar",
        &[
            "filter add ${grid.avatars.by_name($ev.text)} is null",
            "action im $ev.sender \"I know nobody of that name\"",
        ],
    );
    rig.fire(&johns("Nobody Here"));
    assert_eq!(rig.count(), 0);
    rig.looked_up(by_name("nobody here"), nobody("nobody here"));
    assert_eq!(sent_to(&mut rig), [(john().to_string(), "I know nobody of that name".to_string())]);
}

#[test]
fn must_in_a_filter() {
    // Scenario "Must in a filter".
    let mut rig = made(
        "friendly",
        "im:avatar",
        &[
            "filter add ${grid.avatars.by_name($ev.text).must()} in $friends",
            "action im $ev.sender friend",
        ],
    );
    rig.sight.friends = Some(vec![jane()]);
    rig.fire(&johns("Nobody Here"));
    rig.looked_up(by_name("nobody here"), nobody("nobody here"));
    assert_eq!(rig.count(), 0);
    let lines = failures(&mut rig);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("turned away"), "{lines:?}");
    assert!(lines[0].contains("${grid.avatars.by_name($ev.text).must()}"), "{lines:?}");
}

#[test]
fn a_text_that_is_no_name() {
    // Scenario "A text that is no name": the value is null, nothing is
    // asked, and the log has the line of a failed lookup.
    let mut rig = made(
        "nobody",
        "im:avatar",
        &[
            "filter add ${grid.avatars.by_name($ev.text)} is null",
            "action im $ev.sender \"no such name\"",
        ],
    );
    rig.fire(&johns("three words here"));
    assert_eq!(rig.lookups(), [], "nothing is asked");
    assert_eq!(rig.sent(), [pair("nobody", "no such name")]);
    let lines = failures(&mut rig);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("handler nobody: lookup of `${grid.avatars.by_name($ev.text)}` failed: the text is no avatar's name"),
        "{lines:?}"
    );
    // So does too long a name, and with `must()` the event is turned
    // away.
    let long = format!("{} {}", "a".repeat(31), "b".repeat(32));
    let mut rig = made(
        "relay",
        "im:avatar",
        &[
            "filter add ${grid.avatars.by_name($ev.text).must()} is not null",
            "action im $ev.sender hi",
        ],
    );
    rig.fire(&johns(&long));
    assert_eq!(rig.lookups(), []);
    assert_eq!(rig.count(), 0);
    let lines = failures(&mut rig);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("turned away"), "{lines:?}");
}

#[test]
fn a_text_of_three_words_needs_no_lookup() {
    // Read as a value, without the handlers: no lookup is needed.
    let values = Values {
        record: johns("three words here").record(),
        me: Value::Absent,
        state: Value::Absent,
        online: true,
        groups_ready: true,
        nearby_ready: true,
        objects_ready: true,
        again: Default::default(),
        faults: Default::default(),
        outcomes: Rc::new(RefCell::new(HashMap::new())),
    };
    let sight = Sight::default();
    for word in [
        "${grid.avatars.by_name($ev.text)}",
        "${grid.avatars.lookup($ev.text).name}",
        "$ev.text.into<Avatar>()",
    ] {
        let read = Word::read(word).unwrap().value_in(&values, &sight, Scope::bare());
        assert_eq!(read, Read::Value(Value::Absent), "{word}");
    }
    let must = Word::read("${grid.avatars.by_name($ev.text).must()}").unwrap();
    assert_eq!(must.value_in(&values, &sight, Scope::bare()), Read::Must);
    // A name of two words does.
    let values = Values {
        record: johns("Jane Doe").record(),
        ..values
    };
    let read = Word::read("${grid.avatars.by_name($ev.text)}")
        .unwrap()
        .value_in(&values, &sight, Scope::bare());
    assert_eq!(
        read,
        Read::Needs {
            lookup: by_name("jane doe"),
            must: false
        }
    );
}

#[test]
fn no_answer() {
    // Scenario "No answer".
    let mut rig = made(
        "nobody",
        "im:avatar",
        &[
            "filter add ${grid.avatars.by_name($ev.text)} is null",
            "action im $ev.sender \"no answer\"",
        ],
    );
    rig.fire(&johns("Sam Poe"));
    rig.later(5);
    rig.looked_up(by_name("sam poe"), Err(too_late(NAME_WAIT)));
    assert_eq!(rig.sent(), [pair("nobody", "no answer")]);
    let lines = failures(&mut rig);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].ends_with(&too_late(NAME_WAIT)), "{lines:?}");
}

#[test]
fn failed_once() {
    // Scenario "Failed once".
    let mut rig = made(
        "known",
        "im:avatar",
        &[
            "param guests type set<Avatar>",
            "filter expression ${grid.avatars.by_name($ev.text)} in $friends or ${grid.avatars.by_name($ev.text)} in $params.guests",
            "action im $ev.sender known",
        ],
    );
    rig.sight.friends = Some(vec![jane()]);
    rig.fire(&johns("Sam Poe"));
    assert_eq!(rig.lookups(), [by_name("sam poe")]);
    rig.looked_up(by_name("sam poe"), nobody("sam poe"));
    assert_eq!(rig.lookups(), [], "the second test reads it at once");
    assert_eq!(rig.count(), 0);
    assert_eq!(failures(&mut rig).len(), 1);
    // The same for a text that is no name.
    rig.fire(&johns("three words here"));
    assert_eq!(rig.lookups(), []);
    assert_eq!(failures(&mut rig).len(), 1);
}

// ------------------------------------------------------------ show

#[test]
fn a_lookup_of_the_grid_as_show_gives_it() {
    // Scenario "A lookup of the grid" of "A braced value as show gives it".
    let mut rig = Rig::new();
    rig.set(&[
        "relay event im:avatar",
        "relay filter add ${grid.avatars.by_name( jane.doe ).must()} in $friends",
    ]);
    assert!(
        rig.ok("relay show")
            .contains("${grid.avatars.by_name(\"jane.doe\").must()} in $friends"),
        "{}",
        rig.ok("relay show")
    );
    // Every value of these tests reads again as it is shown.
    for (word, shown) in [
        (
            "${grid.avatars.by_name( jane.doe ).must()}",
            "${grid.avatars.by_name(\"jane.doe\").must()}",
        ),
        ("${grid.avatars.by_name($ev.text)}", "${grid.avatars.by_name($ev.text)}"),
        ("${grid.avatars.by_name(\"Jane Doe\")}", "${grid.avatars.by_name(\"Jane Doe\")}"),
        (
            "${grid.avatars.by_name(\"Sam Poe\").quick()}",
            "${grid.avatars.by_name(\"Sam Poe\").quick()}",
        ),
        (
            "${grid.avatars.by_name(\"Sam Poe\").ready()}",
            "${grid.avatars.by_name(\"Sam Poe\").ready()}",
        ),
        (
            "${grid.avatars.by_uuid($params.boss).name}",
            "${grid.avatars.by_uuid($params.boss).name}",
        ),
        ("${grid.avatars.lookup($ev.text).name}", "${grid.avatars.lookup($ev.text).name}"),
        (
            "${grid.avatars.by_name($ev.text).uuid.into<string>()}",
            "${grid.avatars.by_name($ev.text).uuid.into<string>()}",
        ),
        (
            "${grid.avatars.by_name($ev.text).must().display_name}",
            "${grid.avatars.by_name($ev.text).must().display_name}",
        ),
        (
            "${grid.avatars.by_name($ev.sender.display_name)}",
            "${grid.avatars.by_name($ev.sender.display_name)}",
        ),
        (
            "${grid.avatars.by_name($ev.text.lower())}",
            "${grid.avatars.by_name($ev.text.lower())}",
        ),
        (
            "${grid.avatars.by_name(\"a \\\"b\\\"\")}",
            "${grid.avatars.by_name(\"a \\\"b\\\"\")}",
        ),
    ] {
        assert_eq!(reads_again(word), shown, "{word}");
    }
}

// ======================================================= the groups of the grid

fn group_named(name: &str) -> Lookup {
    Lookup::GroupNamed(GroupName::of(name))
}

fn night_owls() -> Uuid {
    Uuid::from_bytes([0x0E; 16])
}

fn builders_found() -> Outcome {
    Ok(Found::Group(events::Group::new(builders(), "Builders")))
}

fn no_group(name: &str) -> Outcome {
    Err(format!("the grid knows no group named `{name}`"))
}

/// A rig with the enabled handler `club` for `request:group` that accepts
/// the invitations into the group the test names.
fn club(test: &str) -> Rig {
    made("club", "request:group", &[&format!("filter add {test}"), "action accept $ev"])
}

/// A rig with the enabled handler `find` for `im:avatar` that answers
/// the sender with what `value` gives.
fn finding(value: &str) -> Rig {
    made("find", "im:avatar", &[&format!("action im $ev.sender {value}")])
}

// ---------------------------------------- writing the collections of the grid

#[test]
fn the_groups_alone_are_no_value() {
    // Scenario "The groups alone".
    let mut rig = Rig::new();
    rig.ok("club event request:group");
    for word in ["$grid.groups", "${grid.groups}"] {
        let reason = rig.err(&format!("club filter add $ev.group == {word}"));
        assert!(reason.starts_with(&format!("`{word}` is no value")), "{reason}");
        assert!(reason.contains("the groups of the grid are looked up and not listed"), "{reason}");
        for lookup in ["`by_name()`", "`by_uuid()`", "`lookup()`"] {
            assert!(reason.contains(lookup), "{word}: {reason}");
        }
        assert!(reason.contains("${grid.groups.by_name(\"Builders\")}"), "{reason}");
    }
    // `$grid` alone names both collections.
    let reason = rig.err("club filter add $ev.group == $grid");
    assert!(reason.contains("the avatars and the groups of the grid"), "{reason}");
    assert!(rig.ok("club show").contains("filter: none"));
}

#[test]
fn the_groups_of_the_grid_are_not_counted_or_searched() {
    // Scenario "Groups not counted, not searched", and a field or another
    // method after `groups`.
    let mut rig = Rig::new();
    rig.ok("club event request:group");
    for test in [
        "$grid.groups.count() > 0",
        "${grid.groups.find(name, Builders)} is null",
        "${grid.groups.find_quick(name, Builders)} is null",
        "$grid.groups.name == x",
        "$grid.groups.by_name == x",
        "$grid.groups.ready() == true",
        "$grid.groups is empty",
    ] {
        let reason = rig.err(&format!("club filter add {test}"));
        assert!(
            reason.contains("the groups of the grid are looked up and not listed"),
            "{test}: {reason}"
        );
        assert!(
            reason.contains("follow `$grid.groups`") || reason.contains("is no value"),
            "{test}: {reason}"
        );
        assert!(reason.contains("`by_name()`"), "{test}: {reason}");
    }
}

#[test]
fn the_groups_of_the_grid_are_no_list() {
    // Scenario "The groups of the grid are no list".
    let mut rig = Rig::new();
    rig.ok("club event request:group");
    for right in ["$grid.groups", "${grid.groups}"] {
        for op in ["in", "not in"] {
            let reason = rig.err(&format!("club filter add $ev.group {op} {right}"));
            assert!(reason.contains("the right of `in` and `not in` is"), "{right}: {reason}");
            assert!(reason.contains("the groups of the grid are looked up"), "{right}: {reason}");
            assert!(reason.contains("not listed"), "{right}: {reason}");
        }
    }
}

#[test]
fn a_lookup_of_a_group_is_written_in_braces() {
    // Scenario "A lookup of a group without braces".
    let mut rig = Rig::new();
    rig.ok("club event request:group");
    for word in [
        "$grid.groups.by_name(Builders)",
        "$grid.groups.by_uuid($ev.group.uuid)",
        "$grid.groups.lookup($ev.text).name",
    ] {
        let reason = rig.err(&format!("club filter add {word} is null"));
        assert!(reason.starts_with(&format!("`{word}`")), "{reason}");
        assert!(reason.contains("a call with arguments is written in braces"), "{word}: {reason}");
        assert!(reason.contains("${grid.groups."), "{word}: {reason}");
    }
    rig.ok("club filter add ${grid.groups.by_name(Builders)} is null");
}

#[test]
fn a_lookup_follows_the_three_collections_only() {
    // Scenario "A lookup after another value": the error names the three
    // collections.
    let mut rig = Rig::new();
    rig.ok("club event request:group");
    for word in ["${ev.group.by_name(x)}", "${grid.groups.by_name(x).lookup(y)}", "${me.by_uuid(x)}"] {
        let reason = rig.err(&format!("club filter add {word} is null"));
        assert!(
            reason.contains("()` follows `$grid.avatars`, `$grid.groups` and `$nearby.objects`"),
            "{word}: {reason}"
        );
    }
    let reason = rig.err("club filter add ${ev.sender.by_name(x)} is null");
    assert!(
        reason.contains("`by_name()` follows `$grid.avatars`, `$grid.groups` and `$nearby.objects`"),
        "{reason}"
    );
}

#[test]
fn a_lookup_of_a_group_takes_one_argument() {
    let mut rig = Rig::new();
    rig.ok("club event request:group");
    for (word, takes) in [
        ("${grid.groups.by_name()}", "`by_name()` takes one name"),
        ("${grid.groups.by_name(Builders, Inc)}", "`by_name()` takes one name"),
        ("${grid.groups.by_uuid()}", "`by_uuid()` takes one UUID"),
        ("${grid.groups.lookup(a, b)}", "`lookup()` takes one name or UUID"),
    ] {
        let reason = rig.err(&format!("club filter add {word} is null"));
        assert!(reason.contains(takes), "{word}: {reason}");
        assert!(reason.contains("${grid.groups."), "{word}: {reason}");
    }
}

#[test]
fn a_root_that_is_none_names_the_three_collections() {
    let mut rig = Rig::new();
    rig.ok("relay event im:avatar");
    let reason = rig.err("relay action im $gridx hello");
    assert!(
        reason.contains("a lookup of `$grid.avatars`, `$grid.groups` or `$nearby.objects`"),
        "{reason}"
    );
}

// ------------------------------------------------------- typing a group

#[test]
fn the_argument_of_a_lookup_of_a_group_has_the_type_of_its_lookup() {
    // Scenarios "A text as the UUID of a group", "A group as the argument"
    // and "A name with a comma" of "The argument of a lookup of the
    // grid".
    let reason = enabling("im:avatar", &["filter add ${grid.groups.by_uuid($ev.text)} is null"]).unwrap_err();
    assert!(reason.contains("`string`") && reason.contains("`uuid`"), "{reason}");
    let reason = enabling("im:avatar", &["filter add ${grid.groups.by_uuid(Builders)} is null"]).unwrap_err();
    assert!(reason.contains("`Builders`") && reason.contains("`uuid`"), "{reason}");
    let reason = enabling("request:group", &["filter add ${grid.groups.lookup($ev.group)} is null"]).unwrap_err();
    assert!(reason.contains("`Group`"), "{reason}");
    assert!(reason.contains("`lookup()` takes a `string` or a `uuid`"), "{reason}");
    let reason = enabling("money:received", &["filter add ${grid.groups.by_name($ev.amount)} is null"]).unwrap_err();
    assert!(reason.contains("`amount`") && reason.contains("`string`"), "{reason}");
    // A name with a comma is one argument.
    let Ok(Word::Grid(root)) = Word::read("${grid.groups.by_name(\"Builders, Inc\")}") else {
        panic!("a lookup of the grid")
    };
    assert_eq!(root.of, Collection::Groups);
    assert_eq!(root.arg, Arg::Written("Builders, Inc".to_string()));
    assert!(enabling(
        "request:group",
        &["filter add $ev.group == ${grid.groups.by_name(\"Builders, Inc\")}"]
    )
    .is_ok());
    // What each takes.
    for (event, test) in [
        ("im:avatar", "${grid.groups.by_name($ev.text)} is null".to_string()),
        ("im:avatar", "${grid.groups.by_name($ev.text.lower())} is null".to_string()),
        ("im:avatar", "${grid.groups.by_name(\"Night Owls\")} is null".to_string()),
        ("im:avatar", format!("${{grid.groups.by_uuid({})}} is null", builders())),
        ("request:group", "${grid.groups.by_uuid($ev.group.uuid)} is null".to_string()),
        ("im:avatar", "${grid.groups.lookup($ev.text)} is null".to_string()),
        ("im:avatar", "${grid.groups.lookup($ev.sender.uuid)} is null".to_string()),
    ] {
        let line = format!("filter add {test}");
        assert!(enabling(event, &[&line]).is_ok(), "{test}: {:?}", enabling(event, &[&line]));
    }
    let lines = ["param club type uuid", "filter add ${grid.groups.by_uuid($params.club)} is null"];
    assert!(enabling("im:avatar", &lines).is_ok());
}

#[test]
fn the_group_found_is_a_group() {
    // Scenarios "In a pause key", "Kept in a variable" and "The group of a
    // command" of "The groups of the grid" as `enable` answers them,
    // "After a lookup of a group" of "Where a method may stand" and "A
    // group of the grid" of "Values in a command".
    for (event, line) in [
        ("im:avatar", "pause key ${grid.groups.by_name($ev.text)}"),
        (
            "im:avatar",
            "action im $ev.sender ${grid.groups.by_name($ev.text).uuid.into<string>()}",
        ),
        ("im:avatar", "action im $ev.sender ${grid.groups.by_name($ev.text).name}"),
        ("im:avatar", "filter add ${grid.groups.by_name($ev.text).get()} in $groups"),
        ("im:avatar", "filter add ${grid.groups.by_name($ev.text).quick()} in $groups"),
        ("im:avatar", "filter add ${grid.groups.by_name($ev.text).must()} in $groups"),
        ("im:avatar", "filter add ${grid.groups.by_name($ev.text)} in $groups"),
        ("im:avatar", "filter add ${grid.groups.by_name($ev.text).ready()} == false"),
        ("im:avatar", "filter add ${grid.groups.by_name($ev.text)} is Group"),
        ("im:avatar", "filter add ${grid.groups.by_name($ev.text)} is null"),
        ("im:avatar", "action group chat ${grid.groups.by_name(\"Builders\")} $ev.text"),
        ("request:group", "filter add $ev.group == ${grid.groups.by_name(Builders)}"),
        (
            "request:group",
            "filter add $ev.group == ${grid.groups.by_name(\"Builders\").must()}",
        ),
    ] {
        assert!(enabling(event, &[line]).is_ok(), "{line}: {:?}", enabling(event, &[line]));
    }
    let lines = [
        "param clubs type set<Group>",
        "action handler this param clubs add ${grid.groups.by_name($ev.text)}",
    ];
    assert!(enabling("im:avatar", &lines).is_ok(), "{:?}", enabling("im:avatar", &lines));
    // The key is a `Group`.
    let mut rig = made(
        "find",
        "im:avatar",
        &["pause key ${grid.groups.by_name($ev.text)}", "action im $ev.sender hi"],
    );
    let shown = rig.ok("find show");
    assert!(shown.contains("${grid.groups.by_name($ev.text)}"), "{shown}");
    // A `Group` is no `Avatar`, has no order, and `ready()` is no group.
    let reason = enabling("im:avatar", &["filter add ${grid.groups.by_name($ev.text)} in $friends"]).unwrap_err();
    assert!(reason.contains("`Group`"), "{reason}");
    let reason = enabling("im:avatar", &["action im ${grid.groups.by_name($ev.text)} hello"]).unwrap_err();
    assert!(reason.contains("`Group`") && reason.contains("`Avatar`"), "{reason}");
    let reason = enabling("im:avatar", &["filter add ${grid.groups.by_name($ev.text)} > 5"]).unwrap_err();
    assert!(reason.contains("`Group`"), "{reason}");
    let reason = enabling("im:avatar", &["filter add ${grid.groups.by_name($ev.text).ready().name} == x"]).unwrap_err();
    assert!(reason.contains("`ready()` gives a `bool`"), "{reason}");
    let reason = enabling("im:avatar", &["filter add ${grid.groups.by_name($ev.text).display_name} == x"]).unwrap_err();
    assert!(reason.contains("`display_name`"), "{reason}");
}

// -------------------------------------------------- reading a group's lookup

#[test]
fn an_invitation_into_a_group_named() {
    // Scenario "An invitation into a group named".
    let mut rig = club("$ev.group == ${grid.groups.by_name(\"Builders\")}");
    rig.invited(builders(), true, 0);
    assert_eq!(rig.lookups(), [group_named("builders")]);
    assert!(!rig.acted(), "it waits for the lookup");
    rig.looked_up(group_named("builders"), builders_found());
    assert_eq!(rig.answered(), [answer("club", &format!("accept group {}", builders()))]);
    // An invitation into another group is not accepted.
    rig.log();
    rig.invited(dancers(), true, 0);
    assert!(!rig.acted());
    assert_eq!(failures(&mut rig), [] as [String; 0]);
}

#[test]
fn a_group_by_name_whatever_the_case() {
    // Scenarios "Whatever the case" and "A name of two words".
    for text in ["builders", "BUILDERS", "  Builders "] {
        let mut rig = finding("${grid.groups.by_name($ev.text).uuid.into<string>()}");
        rig.fire(&johns(text));
        assert_eq!(rig.lookups(), [group_named("builders")], "{text:?}");
        rig.looked_up(group_named("builders"), builders_found());
        assert_eq!(sent_to(&mut rig), [(john().to_string(), builders().to_string())], "{text:?}");
    }
    let mut rig = finding("${grid.groups.by_name($ev.text).uuid.into<string>()}");
    rig.fire(&johns("Night Owls"));
    assert_eq!(rig.lookups(), [group_named("night owls")]);
    assert_eq!(group_named("night owls"), Lookup::GroupNamed(GroupName::of("Night Owls")));
    let owls = Ok(Found::Group(events::Group::new(night_owls(), "Night Owls")));
    rig.looked_up(group_named("night owls"), owls);
    assert_eq!(sent_to(&mut rig), [(john().to_string(), night_owls().to_string())]);
}

#[test]
fn a_group_by_uuid() {
    // Scenario "By UUID": the name of the group is looked up.
    let mut rig = Rig::new();
    rig.set(&[
        "find event im:avatar",
        "find param club type uuid",
        &format!("find param club set {}", builders()),
        "find action im $ev.sender ${grid.groups.by_uuid($params.club).name}",
        "find enable",
    ]);
    rig.fire(&johns("which club?"));
    assert_eq!(rig.lookups(), [Lookup::Group(builders())]);
    rig.looked_up(Lookup::Group(builders()), Ok(Found::Name("Builders".to_string())));
    assert_eq!(sent_to(&mut rig), [(john().to_string(), "Builders".to_string())]);
}

#[test]
fn a_group_by_either() {
    // Scenario "Either".
    let mut rig = finding("${grid.groups.lookup($ev.text).name}");
    rig.fire(&johns("builders"));
    assert_eq!(rig.lookups(), [group_named("builders")]);
    rig.looked_up(group_named("builders"), builders_found());
    rig.fire(&johns(&builders().to_string()));
    assert_eq!(rig.lookups(), [Lookup::Group(builders())]);
    rig.looked_up(Lookup::Group(builders()), Ok(Found::Name("Builders".to_string())));
    assert_eq!(rig.sent(), [pair("find", "Builders"), pair("find", "Builders")]);
}

#[test]
fn among_the_avatars_groups() {
    // Scenario "Among the avatar's groups".
    let mut rig = made(
        "mine",
        "im:avatar",
        &["filter add ${grid.groups.by_name($ev.text)} in $groups", "action im $ev.sender yes"],
    );
    rig.sight.groups = Some(vec![dancers()]);
    rig.sight.group_names = vec![(dancers(), "Dancers".to_string())];
    rig.fire(&johns("dancers"));
    assert_eq!(rig.sent(), [pair("mine", "yes")]);
    assert_eq!(rig.lookups(), [], "the grid is not searched");
    rig.fire(&johns("Builders"));
    assert_eq!(rig.lookups(), [group_named("builders")]);
    rig.looked_up(group_named("builders"), builders_found());
    assert_eq!(rig.count(), 0);
}

#[test]
fn a_group_kept_in_a_variable() {
    // Scenario "Kept in a variable".
    let mut rig = made(
        "enroll",
        "im:avatar",
        &[
            "param clubs type set<Group>",
            "action handler this param clubs add ${grid.groups.by_name($ev.text)}",
        ],
    );
    rig.fire(&johns("Builders"));
    rig.looked_up(group_named("builders"), builders_found());
    let shown = rig.ok("enroll param clubs show");
    assert!(shown.contains(&builders().to_string()), "kept by its UUID: {shown}");
    // As the group of an invitation would be held.
    let mut held = made(
        "held",
        "request:group",
        &[
            "param clubs type set<Group>",
            "filter add $ev.group in $params.clubs",
            "action accept $ev",
        ],
    );
    held.ok(&format!("held param clubs add {}", builders()));
    held.invited(builders(), true, 0);
    assert!(held.acted());
}

#[test]
fn the_group_of_a_command() {
    // Scenario "The group of a command": the avatar is in `Builders`, so
    // nothing is asked.
    let mut rig = made(
        "tell",
        "im:avatar",
        &["action group chat ${grid.groups.by_name(\"Builders\")} $ev.text"],
    );
    rig.sight.groups = Some(vec![builders()]);
    rig.sight.group_names = vec![(builders(), "Builders".to_string())];
    rig.fire(&johns("hello"));
    assert_eq!(rig.lookups(), []);
    let said = rig.in_groups();
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!((said[0].0.as_str(), said[0].2.as_str()), ("tell", "hello"));
    assert!(said[0].1 == builders().to_string() || said[0].1 == "Builders", "{said:?}");
}

#[test]
fn a_group_in_a_pause_key() {
    // Scenario "In a pause key", read: the key waits for the lookup.
    let mut rig = made(
        "find",
        "im:avatar",
        &[
            "pause key ${grid.groups.by_name($ev.text)}",
            "pause period 1h",
            "action im $ev.sender noted",
        ],
    );
    rig.fire(&johns("Builders"));
    assert_eq!(rig.lookups(), [group_named("builders")]);
    rig.looked_up(group_named("builders"), builders_found());
    assert_eq!(rig.sent(), [pair("find", "noted")]);
    // The same group again, in another case: paused.
    rig.fire(&johns("BUILDERS"));
    assert_eq!(rig.count(), 0);
}

#[test]
fn a_group_known_already() {
    // Scenario "A group known already".
    let mut rig = made(
        "known",
        "im:avatar",
        &[
            "filter add ${grid.groups.by_name(\"Dancers\").quick()} is not null",
            "action im $ev.sender yes",
        ],
    );
    rig.sight.groups = Some(vec![dancers()]);
    rig.sight.group_names = vec![(dancers(), "Dancers".to_string())];
    rig.fire(&johns("hi"));
    assert_eq!(rig.sent(), [pair("known", "yes")]);
    assert_eq!(rig.lookups(), []);
    // By UUID too, whatever the method.
    let mut rig = finding("${grid.groups.lookup($ev.text).name}");
    rig.sight.group_names = vec![(dancers(), "Dancers".to_string())];
    rig.fire(&johns(&dancers().to_string()));
    rig.fire(&johns("dancers"));
    assert_eq!(rig.sent(), [pair("find", "Dancers"), pair("find", "Dancers")]);
    assert_eq!(rig.lookups(), []);
}

#[test]
fn a_group_not_known_as_it_is() {
    // Scenario "A group not known, as it is".
    let mut rig = made(
        "unknown",
        "im:avatar",
        &[
            "filter add ${grid.groups.by_name(\"Builders\").quick()} is null",
            "action im $ev.sender no",
        ],
    );
    rig.fire(&johns("hi"));
    assert_eq!(rig.sent(), [pair("unknown", "no")]);
    assert_eq!(rig.lookups(), []);
    assert_eq!(failures(&mut rig), [] as [String; 0]);
}

#[test]
fn a_group_waited_for() {
    // Scenario "A group waited for".
    let mut rig = made(
        "club",
        "im:avatar",
        &[
            "filter add ${grid.groups.by_name(\"Builders\")} is not null",
            "action im $ev.sender found",
        ],
    );
    rig.fire(&johns("hi"));
    assert_eq!(rig.lookups(), [group_named("builders")]);
    assert_eq!(rig.count(), 0);
    rig.later(1);
    rig.looked_up(group_named("builders"), builders_found());
    assert_eq!(rig.sent(), [pair("club", "found")]);
}

#[test]
fn a_group_found_a_moment_ago() {
    // Scenario "A group found a moment ago": the bot has it now, as the
    // view says.
    let mut rig = made(
        "club",
        "im:avatar",
        &[
            "filter add ${grid.groups.by_name(\"Builders\").ready()} == true",
            "action im $ev.sender ready",
        ],
    );
    rig.fire(&johns("hi"));
    assert_eq!(rig.count(), 0, "not ready before");
    rig.sight.group_names = vec![(builders(), "Builders".to_string())];
    rig.fire(&johns("hi"));
    assert_eq!(rig.sent(), [pair("club", "ready")]);
    assert_eq!(rig.lookups(), []);
}

// --------------------------------------------------- a group not found

#[test]
fn no_group_of_that_name() {
    // Scenario "No group of that name".
    let mut rig = club("$ev.group == ${grid.groups.by_name(\"No Such Club\")}");
    rig.invited(builders(), true, 0);
    assert_eq!(rig.lookups(), [group_named("no such club")]);
    rig.looked_up(group_named("no such club"), no_group("no such club"));
    assert!(!rig.acted());
    let lines = failures(&mut rig);
    assert_eq!(
        lines,
        [
            "handler club: lookup of `${grid.groups.by_name(\"No Such Club\")}` failed: the grid knows no group named \
          `no such club`"
        ]
    );
}

#[test]
fn asked_whether_there_is_a_group() {
    // Scenario "Asked whether there is one".
    let mut rig = made(
        "nobody",
        "im:avatar",
        &[
            "filter add ${grid.groups.by_name($ev.text)} is null",
            "action im $ev.sender \"I know no group of that name\"",
        ],
    );
    rig.fire(&johns("No Such Club"));
    assert_eq!(rig.count(), 0);
    rig.looked_up(group_named("no such club"), no_group("no such club"));
    assert_eq!(
        sent_to(&mut rig),
        [(john().to_string(), "I know no group of that name".to_string())]
    );
}

#[test]
fn part_of_a_group_name() {
    // Scenario "Part of a name": the bot fails the lookup a second after
    // the answer, and the value is null then.
    let mut rig = made(
        "nobody",
        "im:avatar",
        &["filter add ${grid.groups.by_name($ev.text)} is null", "action im $ev.sender none"],
    );
    rig.fire(&johns("Build"));
    assert_eq!(rig.lookups(), [group_named("build")]);
    rig.later(1);
    rig.looked_up(group_named("build"), no_group("build"));
    assert_eq!(rig.sent(), [pair("nobody", "none")]);
    let lines = failures(&mut rig);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].ends_with("no group named `build`"), "{lines:?}");
}

#[test]
fn must_of_a_group_in_a_filter() {
    // Scenario "Must in a filter".
    let mut rig = made(
        "mine",
        "im:avatar",
        &[
            "filter add ${grid.groups.by_name($ev.text).must()} in $groups",
            "action im $ev.sender yes",
        ],
    );
    rig.sight.groups = Some(vec![dancers()]);
    rig.fire(&johns("No Such Club"));
    rig.looked_up(group_named("no such club"), no_group("no such club"));
    assert_eq!(rig.count(), 0);
    let lines = failures(&mut rig);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("turned away"), "{lines:?}");
    assert!(lines[0].contains("${grid.groups.by_name($ev.text).must()}"), "{lines:?}");
    assert!(rig.state("mine").contains("enabled"), "{}", rig.state("mine"));
}

#[test]
fn a_text_that_is_no_groups_name() {
    // Scenario "A text that is no name" of "A group that is not found".
    for text in ["a".repeat(40), "   ".to_string()] {
        let mut rig = made(
            "nobody",
            "im:avatar",
            &[
                "filter add ${grid.groups.by_name($ev.text)} is null",
                "action im $ev.sender \"no such group\"",
            ],
        );
        rig.fire(&johns(&text));
        assert_eq!(rig.lookups(), [], "nothing is asked");
        assert_eq!(rig.sent(), [pair("nobody", "no such group")]);
        let lines = failures(&mut rig);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].starts_with("handler nobody: lookup of `${grid.groups.by_name($ev.text)}` failed: the text is no group's name"),
            "{lines:?}"
        );
    }
}

#[test]
fn a_text_of_40_letters_needs_no_lookup() {
    let values = Values {
        record: johns(&"a".repeat(40)).record(),
        me: Value::Absent,
        state: Value::Absent,
        online: true,
        groups_ready: true,
        nearby_ready: true,
        objects_ready: true,
        again: Default::default(),
        faults: Default::default(),
        outcomes: Rc::new(RefCell::new(HashMap::new())),
    };
    let sight = Sight::default();
    for word in [
        "${grid.groups.by_name($ev.text)}",
        "${grid.groups.lookup($ev.text).name}",
        "$ev.text.into<Group>()",
    ] {
        let read = Word::read(word).unwrap().value_in(&values, &sight, Scope::bare());
        assert_eq!(read, Read::Value(Value::Absent), "{word}");
    }
    let must = Word::read("${grid.groups.by_name($ev.text).must()}").unwrap();
    assert_eq!(must.value_in(&values, &sight, Scope::bare()), Read::Must);
    // A name of 35 bytes does.
    let values = Values {
        record: johns(&"b".repeat(35)).record(),
        ..values
    };
    let read = Word::read("${grid.groups.by_name($ev.text)}")
        .unwrap()
        .value_in(&values, &sight, Scope::bare());
    assert_eq!(
        read,
        Read::Needs {
            lookup: group_named(&"b".repeat(35)),
            must: false
        }
    );
}

#[test]
fn no_answer_for_a_group() {
    // Scenario "No answer".
    let mut rig = made(
        "nobody",
        "im:avatar",
        &[
            "filter add ${grid.groups.by_name($ev.text)} is null",
            "action im $ev.sender \"no answer\"",
        ],
    );
    rig.fire(&johns("Builders"));
    rig.later(5);
    rig.looked_up(group_named("builders"), Err(too_late(NAME_WAIT)));
    assert_eq!(rig.sent(), [pair("nobody", "no answer")]);
    let lines = failures(&mut rig);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].ends_with(&too_late(NAME_WAIT)), "{lines:?}");
}

#[test]
fn a_group_failed_once() {
    // Scenario "Failed once".
    let mut rig = made(
        "known",
        "im:avatar",
        &[
            "param clubs type set<Group>",
            "filter expression ${grid.groups.by_name($ev.text)} in $groups or ${grid.groups.by_name($ev.text)} in $params.clubs",
            "action im $ev.sender known",
        ],
    );
    rig.sight.groups = Some(vec![dancers()]);
    rig.fire(&johns("No Such Club"));
    assert_eq!(rig.lookups(), [group_named("no such club")]);
    rig.looked_up(group_named("no such club"), no_group("no such club"));
    assert_eq!(rig.lookups(), [], "the second test reads it at once");
    assert_eq!(rig.count(), 0);
    assert_eq!(failures(&mut rig).len(), 1);
}

// --------------------------------------------------- show, for a group

#[test]
fn a_lookup_of_a_group_as_show_gives_it() {
    // Scenario "A lookup of a group" of "A braced value as show gives it".
    let mut rig = Rig::new();
    rig.set(&[
        "club event request:group",
        "club filter add $ev.group == ${grid.groups.by_name( Builders ).must()}",
    ]);
    let shown = rig.ok("club show");
    assert!(
        shown.contains("$ev.group == ${grid.groups.by_name(\"Builders\").must()}"),
        "{shown}"
    );
    // Every value of these tests reads again as it is shown.
    for (word, shown) in [
        (
            "${grid.groups.by_name( Builders ).must()}",
            "${grid.groups.by_name(\"Builders\").must()}",
        ),
        ("${grid.groups.by_name(Builders)}", "${grid.groups.by_name(\"Builders\")}"),
        ("${grid.groups.by_name($ev.text)}", "${grid.groups.by_name($ev.text)}"),
        (
            "${grid.groups.by_name($ev.text.lower())}",
            "${grid.groups.by_name($ev.text.lower())}",
        ),
        (
            "${grid.groups.by_name(\"Builders, Inc\")}",
            "${grid.groups.by_name(\"Builders, Inc\")}",
        ),
        (
            "${grid.groups.by_name(\"No Such Club\")}",
            "${grid.groups.by_name(\"No Such Club\")}",
        ),
        (
            "${grid.groups.by_name(\"Dancers\").quick()}",
            "${grid.groups.by_name(\"Dancers\").quick()}",
        ),
        (
            "${grid.groups.by_name(\"Builders\").ready()}",
            "${grid.groups.by_name(\"Builders\").ready()}",
        ),
        (
            "${grid.groups.by_name($ev.text).uuid.into<string>()}",
            "${grid.groups.by_name($ev.text).uuid.into<string>()}",
        ),
        (
            "${grid.groups.by_uuid($params.club).name}",
            "${grid.groups.by_uuid($params.club).name}",
        ),
        ("${grid.groups.by_uuid($ev.group.uuid)}", "${grid.groups.by_uuid($ev.group.uuid)}"),
        ("${grid.groups.lookup($ev.text).name}", "${grid.groups.lookup($ev.text).name}"),
        ("${grid.groups.by_name($ev.text).must()}", "${grid.groups.by_name($ev.text).must()}"),
    ] {
        assert_eq!(reads_again(word), shown, "{word}");
    }
    // A lookup of a group is not one of an avatar.
    assert_ne!(
        Word::read("${grid.groups.by_name(Builders)}"),
        Word::read("${grid.avatars.by_name(Builders)}")
    );
}
