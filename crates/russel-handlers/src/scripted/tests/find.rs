//! `find()` and `find_quick()`: the first element of a list the bot
//! keeps whose field is a value, how they are written, typed and shown,
//! and the names they look up.

use super::requests::builders;
use super::*;
use russel_core::events::{Found, Lookup};
use russel_core::lookups::too_late;
use russel_core::msglog::NAME_WAIT;
use russel_protocol::names::Names;

fn sam() -> Uuid {
    Uuid::from_bytes([0x55; 16])
}

fn names(legacy: &str, display: &str) -> Names {
    Names {
        legacy: legacy.to_string(),
        display: display.to_string(),
    }
}

fn janes_names() -> (Uuid, Names) {
    (jane(), names("Jane Doe", "JD"))
}

fn johns_names() -> (Uuid, Names) {
    (john(), names("John Roe", "Johnny"))
}

fn janes(text: &str) -> Event {
    im_of(jane(), "Jane Doe", text)
}

/// The lines of the log that tell of a lookup that failed or of an event
/// turned away.
fn failures(rig: &mut Rig) -> Vec<String> {
    let failed = |line: &String| line.contains(": lookup of ") || line.contains(": turned away ");
    rig.log().into_iter().filter(failed).collect()
}

/// A rig with the handler `fetch` for `im:avatar`, which sends the avatar
/// a message names `you are wanted`, and Jane Doe in the region.
fn fetching() -> Rig {
    let mut rig = Rig::new();
    rig.set(&[
        "fetch event im:avatar",
        "fetch filter add ${nearby.avatars.find(name, $ev.text)} is not null",
        "fetch action im ${nearby.avatars.find(name, $ev.text)} \"you are wanted\"",
        "fetch enable",
    ]);
    rig.sight.nearby = Some(vec![jane(), john()]);
    rig
}

/// The names of the avatars nearby looked up, with these names come.
fn nearby_named(rig: &mut Rig, known: &[(Uuid, Names)]) {
    rig.sight.names = known.to_vec();
    rig.looked_up(Lookup::NearbyNames, Ok(Found::Listed));
}

/// What `enable` answers a handler for `event` with the test `test`.
fn enabling(event: &str, test: &str) -> Result<String, String> {
    let mut rig = Rig::new();
    rig.set(&[&format!("greet event {event}"), "greet action im jane.doe seen"]);
    rig.ok(&format!("greet filter add {test}"));
    rig.run("greet enable")
}

/// Where the message went: the UUID it was sent to, and its text.
fn sent_to(rig: &mut Rig) -> Vec<(String, String)> {
    std::mem::take(&mut rig.done)
        .into_iter()
        .map(|(_, to, text, _)| (to, text))
        .collect()
}

// ------------------------------------------------- finding an element

#[test]
fn someone_named_in_a_message() {
    // Scenarios "Someone named in a message" of "Finding an element of a
    // list" and "Names that come" of "Names looked up for find()".
    let mut rig = fetching();
    rig.fire(&johns("Jane Doe"));
    assert_eq!(rig.lookups(), [Lookup::NearbyNames], "the names are looked up once");
    assert_eq!(rig.count(), 0, "the test waits for them");
    rig.later(1);
    nearby_named(&mut rig, &[janes_names(), johns_names()]);
    assert_eq!(sent_to(&mut rig), [(jane().to_string(), "you are wanted".to_string())]);
    assert_eq!(failures(&mut rig), [] as [String; 0]);
}

#[test]
fn nobody_of_that_name() {
    // Scenarios "Nobody of that name" and "Letter for letter".
    for text in ["Nobody Here", "jane doe"] {
        let mut rig = fetching();
        rig.fire(&johns(text));
        nearby_named(&mut rig, &[janes_names(), johns_names()]);
        assert_eq!(rig.count(), 0, "{text}");
    }
    // `is null` alone holds.
    let mut rig = Rig::new();
    rig.set(&[
        "none event im:avatar",
        "none filter add ${nearby.avatars.find(name, $ev.text)} is null",
        "none action im $ev.sender nobody",
        "none enable",
    ]);
    rig.sight.nearby = Some(vec![jane()]);
    rig.fire(&johns("Nobody Here"));
    nearby_named(&mut rig, &[janes_names()]);
    assert_eq!(rig.sent(), [pair("none", "nobody")]);
}

#[test]
fn a_group_by_its_name() {
    // Scenarios "A group by its name" and "The avatar's groups" of "Names
    // looked up for find()".
    let mut rig = Rig::new();
    rig.set(&[
        "club event im:avatar",
        "club action im $ev.sender ${groups.find(name, \"Builders\").uuid.into<string>()}",
        "club enable",
    ]);
    rig.sight.groups = Some(vec![builders()]);
    rig.sight.group_names = vec![(builders(), "Builders".to_string())];
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), [pair("club", &builders().to_string())]);
    assert_eq!(rig.lookups(), [] as [Lookup; 0], "the names came with the list");
}

#[test]
fn by_uuid() {
    // Scenarios "By UUID", "A field that is not lazy" of "Finding without a
    // lookup" and of "Names looked up for find()".
    for test in [
        "${friends.find(uuid, $ev.sender.uuid)} is not null",
        "${friends.find_quick(uuid, $ev.sender.uuid)} is not null",
    ] {
        let mut rig = Rig::new();
        rig.set(&[
            "pals event im:avatar",
            &format!("pals filter add {test}"),
            "pals action im $ev.sender pal",
            "pals enable",
        ]);
        rig.sight.friends = Some(vec![jane()]);
        rig.fire(&janes("hi"));
        assert_eq!(rig.count(), 1, "{test}: a friend");
        rig.fire(&johns("hi"));
        assert_eq!(rig.count(), 0, "{test}: no friend");
        assert_eq!(rig.lookups(), [] as [Lookup; 0], "{test}: the grid is asked nothing");
    }
}

#[test]
fn compared_with_another_value() {
    // Scenario "Compared with another value".
    let mut rig = Rig::new();
    rig.set(&[
        "here event im:avatar",
        "here filter add ${nearby.avatars.find(name, \"Jane Doe\")} == $ev.sender",
        "here action im $ev.sender you",
        "here enable",
    ]);
    rig.sight.nearby = Some(vec![jane(), john()]);
    rig.sight.names = vec![janes_names(), johns_names()];
    rig.sight.looked_up.push((Lookup::NearbyNames, Ok(Found::Listed)));
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1, "Jane Doe");
    rig.fire(&johns("hi"));
    assert_eq!(rig.count(), 0, "John Roe");
}

#[test]
fn a_list_the_bot_does_not_know() {
    // Scenario "A list the bot does not know" of "Finding an element".
    let mut rig = Rig::new();
    rig.set(&[
        "club event im:avatar",
        "club filter add ${groups.quick().find(name, \"Builders\")} is null",
        "club action im $ev.sender none",
        "club enable",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), [pair("club", "none")]);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
}

#[test]
fn in_a_pause_key() {
    // Scenario "In a pause key".
    let mut rig = Rig::new();
    rig.set(&["fetch event im:avatar", "fetch action im $ev.sender ok", "fetch pause period 1h"]);
    rig.ok("fetch pause key ${nearby.avatars.find(name, $ev.text)}");
    assert_eq!(rig.run("fetch enable"), Ok("handler fetch: enabled".to_string()));
}

// --------------------------------------------------- the arguments

#[test]
fn a_field_in_quotes() {
    // Scenario "A field in quotes".
    let mut rig = Rig::new();
    rig.ok("club event im:avatar");
    rig.ok("club filter add ${groups.find(\"name\", \"Builders\")} is not null");
    rig.ok("club filter add ${groups.find(name, \"Builders\")} is not null");
    let shown = rig.ok("club show");
    let line = "${groups.find(name, \"Builders\")} is not null";
    assert_eq!(shown.matches(line).count(), 2, "{shown}");
}

#[test]
fn a_word_read_as_the_fields_type() {
    // Scenario "A word read as the field's type".
    let uuid = "11111111-2222-3333-4444-555555555555";
    let mut rig = Rig::new();
    rig.set(&[
        "pal event im:avatar",
        &format!("pal filter add ${{friends.find(uuid, {uuid})}} is not null"),
        "pal action im $ev.sender pal",
        "pal enable",
    ]);
    rig.sight.friends = Some(vec![Uuid::parse_str(uuid).unwrap()]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    rig.sight.friends = Some(vec![jane()]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
}

#[test]
fn a_value_that_is_looked_up_first() {
    // Scenario "A value that is looked up first".
    let mut rig = Rig::new();
    rig.set(&[
        "pal event im:avatar",
        "pal filter add ${friends.find(display_name, $ev.sender.display_name)} is not null",
        "pal action im $ev.sender pal",
        "pal enable",
    ]);
    rig.sight.friends = Some(vec![jane()]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.lookups(), [Lookup::Names(jane())], "the sender's names come first");
    rig.sight.looked_up.push((Lookup::Names(jane()), Ok(Found::Names(janes_names().1))));
    rig.sight.names = vec![janes_names()];
    rig.looked_up(Lookup::FriendNames, Ok(Found::Listed));
    assert_eq!(rig.lookups(), [Lookup::FriendNames], "then those of the friends");
    assert_eq!(rig.count(), 1);
}

#[test]
fn an_absent_value() {
    // Scenario "An absent value".
    let mut rig = Rig::new();
    rig.set(&[
        "club event request",
        "club filter add ${groups.find(name, $ev.text)} is null",
        "club action decline $ev",
        "club enable",
    ]);
    rig.asked(super::requests::jane_doe(), super::requests::tp());
    assert!(rig.acted(), "the test holds at once");
    assert_eq!(rig.lookups(), [] as [Lookup; 0], "`$groups` is not waited for");
}

#[test]
fn a_value_in_an_action() {
    // Scenario "A value in an action".
    let mut rig = Rig::new();
    rig.set(&[
        "you event im:avatar",
        "you action im ${nearby.avatars.find(display_name, $ev.sender.display_name)} \"is that you?\"",
        "you enable",
    ]);
    rig.sight.nearby = Some(vec![jane()]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    rig.sight.looked_up.push((Lookup::Names(jane()), Ok(Found::Names(janes_names().1))));
    rig.looked_up(Lookup::NearbyNames, Ok(Found::Listed));
    assert_eq!(rig.lookups(), [Lookup::NearbyNames]);
    // The names of the region did not bring hers: the search finds no one,
    // and the command is given up.
    assert_eq!(rig.count(), 0);
    rig.sight.names = vec![janes_names()];
    rig.fire(&janes("hi"));
    assert_eq!(sent_to(&mut rig), [(jane().to_string(), "is that you?".to_string())]);
}

// ------------------------------------------------ names looked up

#[test]
fn names_that_do_not_come() {
    // Scenario "Names that do not come".
    let mut rig = fetching();
    rig.fire(&johns("Jane Doe"));
    rig.later(5);
    rig.looked_up(Lookup::NearbyNames, Err(too_late(NAME_WAIT)));
    assert_eq!(rig.count(), 0);
    let failed = failures(&mut rig);
    assert_eq!(failed.len(), 1, "{failed:?}");
    assert!(
        failed[0].starts_with("handler fetch: lookup of `${nearby.avatars.find(name, $ev.text)}` failed"),
        "{failed:?}"
    );
    assert!(failed[0].contains("within 5s"), "{failed:?}");
}

#[test]
fn one_name_missing_another_found() {
    // Scenario "One name missing, another found".
    let mut rig = fetching();
    rig.sight.nearby = Some(vec![jane(), sam()]);
    rig.sight.names = vec![janes_names()];
    rig.fire(&johns("Jane Doe"));
    rig.later(5);
    rig.looked_up(Lookup::NearbyNames, Err(too_late(NAME_WAIT)));
    assert_eq!(sent_to(&mut rig), [(jane().to_string(), "you are wanted".to_string())]);
}

#[test]
fn two_handlers_one_lookup() {
    // Scenario "Two handlers, one lookup".
    let mut rig = fetching();
    rig.set(&[
        "seek event im:avatar",
        "seek filter add ${nearby.avatars.find(name, $ev.text)} is not null",
        "seek action im $ev.sender found",
        "seek enable",
    ]);
    rig.fire(&johns("Jane Doe"));
    assert_eq!(rig.lookups(), [Lookup::NearbyNames]);
    nearby_named(&mut rig, &[janes_names()]);
    let mut sent = rig.sent();
    sent.sort();
    assert_eq!(sent, [pair("fetch", "you are wanted"), pair("seek", "found")]);
}

// ---------------------------------------------- finding without a lookup

#[test]
fn a_name_the_bot_has_or_has_not() {
    // Scenarios "A name the bot has" and "A name the bot does not have".
    let mut rig = Rig::new();
    rig.set(&[
        "fetch event im:avatar",
        "fetch filter add ${nearby.avatars.find_quick(name, $ev.text)} is not null",
        "fetch action im $ev.sender here",
        "fetch enable",
    ]);
    rig.sight.nearby = Some(vec![jane()]);
    rig.sight.names = vec![janes_names()];
    rig.fire(&johns("Jane Doe"));
    assert_eq!(rig.count(), 1);
    rig.sight.names = Vec::new();
    rig.fire(&johns("Jane Doe"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
    assert_eq!(failures(&mut rig), [] as [String; 0]);
}

#[test]
fn the_list_is_still_waited_for() {
    // Scenario "The list is still waited for".
    let mut rig = Rig::new();
    rig.sight.friends = Some(vec![jane()]);
    rig.set(&[
        "club event im:avatar",
        "club filter add ${groups.find_quick(name, \"Builders\")} is not null",
        "club action im $ev.sender member",
        "club enable",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.lookups(), [Lookup::Groups]);
    rig.later(1);
    rig.sight.groups = Some(vec![builders()]);
    rig.sight.group_names = vec![(builders(), "Builders".to_string())];
    rig.looked_up(Lookup::Groups, Ok(Found::Listed));
    assert_eq!(rig.sent(), [pair("club", "member")]);
}

#[test]
fn nothing_waited_for() {
    // Scenario "Nothing waited for".
    let mut rig = Rig::new();
    rig.set(&[
        "fetch event im:avatar",
        "fetch filter add ${nearby.avatars.quick().find_quick(name, $ev.text)} is null",
        "fetch action im $ev.sender nobody",
        "fetch enable",
    ]);
    rig.fire(&johns("Jane Doe"));
    assert_eq!(rig.count(), 1);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
}

// ------------------------------------- the order of a kept list

#[test]
fn two_avatars_of_one_display_name() {
    // Scenario "Two avatars of one display name" of "The order of a kept
    // list": Jane Doe's UUID is the lower.
    let mut rig = Rig::new();
    rig.set(&[
        "jd event im:avatar",
        "jd action im ${nearby.avatars.find_quick(display_name, JD)} hi",
        "jd enable",
    ]);
    rig.sight.nearby = Some(vec![john(), jane()]);
    rig.sight.names = vec![johns_names(), (john(), names("John Roe", "JD")), janes_names()];
    rig.sight.names.remove(0);
    for _ in 0..3 {
        rig.fire(&johns("hi"));
        assert_eq!(sent_to(&mut rig), [(jane().to_string(), "hi".to_string())]);
    }
    rig.sight.nearby = Some(vec![john()]);
    rig.fire(&johns("hi"));
    assert_eq!(sent_to(&mut rig), [(john().to_string(), "hi".to_string())]);
}

// ------------------------------- what find() may follow and be followed by

#[test]
fn find_follows_a_list_the_bot_keeps_only() {
    // Scenario "A list of texts".
    let reason = enabling("dialog", "${ev.buttons.find(name, Yes)} is not null").unwrap_err();
    assert!(reason.contains("`list<string>`"), "{reason}");
    assert!(reason.contains("`find()` is for a list of records"), "{reason}");
    // Scenario "No list at all".
    let reason = enabling("im:avatar", "${ev.sender.find(name, \"Jane Doe\")} is not null").unwrap_err();
    assert!(reason.contains("`Avatar`"), "{reason}");
    // `$me`.
    let reason = enabling("im:avatar", "${me.find(name, \"Jane Doe\")} is not null").unwrap_err();
    assert!(reason.contains("`Avatar`"), "{reason}");
    // Scenario "No such field".
    let reason = enabling("im:avatar", "${groups.find(title, Boss)} is not null").unwrap_err();
    for word in ["`title`", "`Group`", "`uuid`", "`name`"] {
        assert!(reason.contains(word), "{word}: {reason}");
    }
    // Scenario "A value of another type".
    let reason = enabling("im:avatar", "${friends.find(uuid, $ev.text)} is not null").unwrap_err();
    assert!(reason.contains("`string`") && reason.contains("`uuid`"), "{reason}");
    let reason = enabling("im:avatar", "${friends.find(uuid, hello)} is not null").unwrap_err();
    assert!(reason.contains("`hello`") && reason.contains("`uuid`"), "{reason}");
    // Scenario "A field the element has not".
    let reason = enabling("im:avatar", "${friends.find(name, \"Jane Doe\").title} == Boss").unwrap_err();
    assert!(reason.contains("`title`") && reason.contains("`Avatar`"), "{reason}");
}

#[test]
fn a_variable_is_searched_with_in() {
    // Scenario "A variable".
    let mut rig = Rig::new();
    rig.set(&[
        "tp event request:tp",
        "tp param trusted type set<Avatar>",
        "tp filter add ${params.trusted.find(name, \"Jane Doe\")} is not null",
        "tp action accept $ev",
    ]);
    let reason = rig.err("tp enable");
    assert!(reason.contains("`set<Avatar>`"), "{reason}");
    assert!(reason.contains("is for a list the bot keeps, and `in` for a variable"), "{reason}");
}

#[test]
fn the_arguments_as_written() {
    let mut rig = Rig::new();
    rig.ok("fetch event im:avatar");
    // Scenario "A field that is a value".
    let reason = rig.err("fetch filter add ${groups.find($ev.text, Builders)} is not null");
    assert!(reason.contains("the field of `find()` is written out"), "{reason}");
    // Scenario "One argument".
    let reason = rig.err("fetch filter add ${groups.find(name)} is not null");
    assert!(reason.contains("`find()` takes a field and a value"), "{reason}");
    // Scenario "Without braces".
    let reason = rig.err("fetch filter add $groups.find(name,Builders) is not null");
    assert!(reason.contains("`$groups.find(name,Builders)`"), "{reason}");
    assert!(reason.contains("a call with arguments is written in braces"), "{reason}");
    // Scenario "Nearby alone, in braces".
    let reason = rig.err("fetch filter add ${nearby.find(name, x)} is not null");
    assert!(reason.contains("`$nearby.avatars`"), "{reason}");
}

#[test]
fn a_field_of_the_element_found() {
    // Scenarios "A field of the element found" and "A name the bot does not
    // have" of "The elements of a kept list".
    let mut rig = Rig::new();
    rig.set(&[
        "who event im:avatar",
        "who param sam type uuid",
        &format!("who param sam set {}", sam()),
        "who action im $ev.sender ${friends.find(uuid, $params.sam).name.get()}",
        "who enable",
    ]);
    rig.sight.friends = Some(vec![jane(), sam()]);
    rig.fire(&janes("who?"));
    assert_eq!(
        rig.lookups(),
        [Lookup::Names(sam())],
        "a field after the search is looked up as any"
    );
    rig.looked_up(Lookup::Names(sam()), Ok(Found::Names(names("Sam Poe", "Sam"))));
    assert_eq!(rig.sent(), [pair("who", "Sam Poe")]);
}

#[test]
fn an_element_is_no_list_and_no_text() {
    // Scenario "An element is no list".
    let mut rig = Rig::new();
    rig.ok("tp event request:tp");
    let reason = rig.err("tp filter add $ev.sender in ${friends.find(name, \"Jane Doe\")}");
    assert!(reason.contains("`find()` gives an element"), "{reason}");
    assert!(reason.contains("the right of `in` and `not in` is a list"), "{reason}");
    // A search after an element.
    let reason = rig.err("tp filter add ${friends.find(name, x).find(name, y)} is null");
    assert!(reason.contains("a list is searched once"), "{reason}");
    // Scenario "An element where a text is asked for".
    let mut rig = Rig::new();
    rig.set(&["say event im:avatar", "say action say ${friends.find(name, \"Jane Doe\")}"]);
    let reason = rig.err("say enable");
    assert!(reason.contains("`Avatar`") && reason.contains("`string`"), "{reason}");
}

#[test]
fn an_element_of_a_list_the_bot_keeps_in_a_command() {
    // Scenarios "An element of a list the bot keeps" of "Values in a
    // command" and "Counted and searched".
    let mut rig = Rig::new();
    rig.ok("fetch event im:avatar");
    rig.ok("fetch action im ${nearby.avatars.find(name, $ev.text)} \"you are wanted\"");
    rig.ok("fetch filter add $nearby.avatars.count() > 0");
    rig.ok("fetch filter add ${nearby.avatars.find(name, $ev.text)} is not null");
    assert_eq!(rig.run("fetch enable"), Ok("handler fetch: enabled".to_string()));
}

// ----------------------------------------------------------- shown

#[test]
fn a_search_is_shown_in_braces() {
    // Scenario "A search" of "A braced value as show gives it".
    let mut rig = Rig::new();
    rig.ok("club event im:avatar");
    let written = [
        (
            "${groups.find( \"name\",Builders )} is not null",
            "${groups.find(name, \"Builders\")} is not null",
        ),
        (
            "${friends.find(name, $ev.text).display_name.get()} == x",
            "${friends.find(name, $ev.text).display_name.get()} == x",
        ),
        (
            "${nearby.avatars.must().find_quick(name, \"Say \\\"hi\\\"\")} is null",
            "${nearby.avatars.must().find_quick(name, \"Say \\\"hi\\\"\")} is null",
        ),
        (
            "${groups.quick().find(name, $ev.text.lower())} is null",
            "${groups.quick().find(name, $ev.text.lower())} is null",
        ),
    ];
    for (line, _) in &written {
        rig.ok(&format!("club filter add {line}"));
    }
    let shown = rig.ok("club show");
    for (_, as_shown) in &written {
        assert!(shown.contains(as_shown), "{as_shown}: {shown}");
    }
}

#[test]
fn a_search_for_a_value_is_shown_as_written() {
    // Scenario "A search for a value".
    let mut rig = Rig::new();
    rig.ok("fetch event im:avatar");
    rig.ok("fetch action im ${nearby.avatars.quick().find_quick(name, $ev.text)} \"you are wanted\"");
    let shown = rig.ok("fetch show");
    assert!(
        shown.contains("  im ${nearby.avatars.quick().find_quick(name, $ev.text)} \"you are wanted\""),
        "{shown}"
    );
}

#[test]
fn a_search_reads_again_as_it_is_shown() {
    // Every value the tests of this file write, a quote, a backslash and a
    // comma in a written value among them.
    let written = [
        "${nearby.avatars.find(name, $ev.text)}",
        "${nearby.avatars.find( name , $ev.text )}",
        "${groups.find(\"name\", \"Builders\")}",
        "${groups.find( \"name\",Builders )}",
        "${groups.find(name, \"Builders, Inc\")}",
        "${groups.find(name, \"Builders\").uuid.into<string>()}",
        "${groups.quick().find(name, \"Builders\")}",
        "${friends.find(uuid, $ev.sender.uuid)}",
        "${friends.find_quick(uuid, $ev.sender.uuid)}",
        "${friends.find(uuid, 11111111-2222-3333-4444-555555555555)}",
        "${friends.find(display_name, $ev.sender.display_name)}",
        "${friends.find(uuid, $params.sam).name.get()}",
        "${friends.find(name, \"Jane Doe\").display_name.get()}",
        "${nearby.avatars.must().find_quick(name, \"Say \\\"hi\\\", or \\\\ not\")}",
        "${nearby.avatars.quick().find_quick(name, $ev.text)}",
        "${nearby.avatars.find_quick(display_name, JD)}",
        "${groups.quick().find(name, $ev.text.lower())}",
        "${ev.buttons.find(name, Yes)}",
        "${ev.sender.find(name, \"Jane Doe\")}",
        "${params.trusted.find(name, \"Jane Doe\")}",
    ];
    for text in written {
        let word = Word::read(text).unwrap_or_else(|reason| panic!("{text}: {reason}"));
        let shown = word.to_string();
        assert!(shown.starts_with("${") && shown.ends_with('}'), "{text}: {shown}");
        assert_eq!(Word::read(&shown), Ok(word), "{text} is shown as {shown}");
    }
    // The comma between quotes is in the value, and the value is read
    // without its escapes.
    let shown = Word::read("${nearby.avatars.find(name, \"Say \\\"hi\\\", or \\\\ not\")}")
        .unwrap()
        .to_string();
    assert_eq!(shown, "${nearby.avatars.find(name, \"Say \\\"hi\\\", or \\\\ not\")}");
    let Ok(Word::Kept(kept)) = Word::read("${groups.find(name, \"Builders, Inc\")}") else {
        panic!("a search of `$groups`");
    };
    let Of::Find(search) = kept.of else { panic!("a search") };
    assert_eq!(search.value, Arg::Written("Builders, Inc".to_string()));
}

#[test]
fn the_arguments_of_a_search() {
    // Scenario "Three arguments" of "Arguments of a method".
    let mut rig = Rig::new();
    rig.ok("club event im:avatar");
    let reason = rig.err("club filter add ${groups.find(name, Builders, Inc)} is not null");
    assert!(reason.contains("`find()` takes a field and a value"), "{reason}");
    // Scenarios "Two arguments, one of them a value" and "A comma between
    // quotes".
    rig.ok("club filter add ${nearby.avatars.find( name , $ev.text )} is not null");
    rig.ok("club filter add ${groups.find(name, \"Builders, Inc\")} is not null");
    let shown = rig.ok("club show");
    assert!(shown.contains("${nearby.avatars.find(name, $ev.text)} is not null"), "{shown}");
    assert!(shown.contains("${groups.find(name, \"Builders, Inc\")} is not null"), "{shown}");
    rig.ok("club action im $ev.sender member");
    rig.ok("club enable");
    rig.sight.groups = Some(vec![builders()]);
    rig.sight.group_names = vec![(builders(), "Builders, Inc".to_string())];
    rig.sight.nearby = Some(vec![jane()]);
    rig.sight.names = vec![janes_names()];
    rig.sight.looked_up.push((Lookup::NearbyNames, Ok(Found::Listed)));
    rig.fire(&janes("Jane Doe"));
    assert_eq!(rig.sent(), [pair("club", "member")]);
}

// ---------------------------------------- the elements of a kept list

#[test]
fn a_friendship_that_ended() {
    // Scenario "A friendship that ended".
    let mut rig = Rig::new();
    rig.set(&[
        "pals event im:avatar",
        "pals filter add ${friends.find_quick(name, \"Jane Doe\")} is null",
        "pals action im $ev.sender $friends.count().into<string>()",
        "pals enable",
    ]);
    rig.sight.friends = Some(vec![jane(), john()]);
    rig.sight.names = vec![janes_names(), johns_names()];
    rig.fire(&johns("hi"));
    assert_eq!(rig.count(), 0, "Jane Doe is a friend");
    rig.sight.friends = Some(vec![john()]);
    rig.fire(&johns("hi"));
    assert_eq!(rig.sent(), [pair("pals", "1")]);
}

/// A handler whose test waits for the avatar's groups, so that what its
/// action reads is read after the event.
fn waiting(action: &str) -> Rig {
    let mut rig = Rig::new();
    rig.sight.friends = Some(vec![jane()]);
    rig.set(&[
        "later event im:avatar",
        "later filter add $groups.count() >= 0",
        &format!("later action {action}"),
        "later enable",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.lookups(), [Lookup::Groups]);
    rig
}

#[test]
fn read_when_the_value_is_read() {
    // Scenario "Read when the value is read".
    let mut rig = waiting("im $ev.sender $nearby.avatars.count().into<string>()");
    rig.sight.nearby = Some(vec![jane(), john(), sam()]);
    rig.later(1);
    rig.sight.nearby = Some(vec![john(), sam()]);
    rig.sight.groups = Some(Vec::new());
    rig.looked_up(Lookup::Groups, Ok(Found::Listed));
    assert_eq!(rig.sent(), [pair("later", "2")]);
}

#[test]
fn a_list_the_bot_no_longer_knows() {
    // Scenario "A list the bot no longer knows".
    let mut rig = waiting("im $ev.sender $friends.count().into<string>()");
    rig.sight.friends = None;
    rig.sight.groups = Some(Vec::new());
    rig.looked_up(Lookup::Groups, Ok(Found::Listed));
    assert_eq!(rig.count(), 0, "the command is given up");
}
