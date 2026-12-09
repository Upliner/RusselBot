//! `$grid.avatars` and its lookups, `by_name()`, `by_uuid()` and
//! `lookup()`: how they are written, typed, read and shown, and what an
//! avatar that is not found gives.

use super::requests::{jane_doe, tp};
use super::*;
use russel_core::events::{AvatarName, Found, Lookup};
use russel_core::lookups::too_late;
use russel_protocol::names::Names;

fn sam() -> Uuid {
    Uuid::from_bytes([0x55; 16])
}

fn by_name(name: &str) -> Lookup {
    Lookup::Avatar(AvatarName::of(name))
}

fn names(legacy: &str, display: &str) -> Names {
    Names {
        legacy: legacy.to_string(),
        display: display.to_string(),
    }
}

/// Jane Doe as the grid's search finds her: her UUID and her name.
fn jane_found() -> Outcome {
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
fn groups_are_not_built() {
    // Scenario "Groups are not built", and every other field of `$grid`.
    let mut rig = Rig::new();
    rig.ok("relay event im:avatar");
    for word in ["${grid.groups.by_name(Builders)}", "$grid.objects", "${grid.avatar.by_name(x)}"] {
        let reason = rig.err(&format!("relay filter add {word} is null"));
        assert!(reason.contains("`$grid` has the field `avatars` and no other"), "{word}: {reason}");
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
    rig.looked_up(by_name("sam poe"), Err(too_late()));
    assert_eq!(rig.sent(), [pair("nobody", "no answer")]);
    let lines = failures(&mut rig);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].ends_with(&too_late()), "{lines:?}");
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
