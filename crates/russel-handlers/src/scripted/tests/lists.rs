//! The `list` command: making a list, its type, adding and removing
//! values, and what `show` and the bare form print.

use super::*;

const SOMEBODY: &str = "11111111-2222-3333-4444-555555555555";

/// A rig with the empty list `trusted` of the type `Avatar`.
fn trusting() -> Rig {
    let mut rig = Rig::new();
    rig.list_ok("trusted type Avatar");
    rig
}

// ------------------------------------------- making and naming a list

#[test]
fn a_list_is_made_by_its_type() {
    // Scenario "Made by its type".
    let mut rig = Rig::new();
    assert_eq!(rig.list_ok("trusted type Avatar"), "list trusted: made, of the type Avatar");
    assert_eq!(rig.list_ok("trusted show"), "trusted\tAvatar\t0");
    // And by `add`, with the type `any`.
    assert_eq!(rig.list_ok("words add hello"), "list words: made, added 1 value; it holds 1 value");
    assert_eq!(rig.list_ok("words show"), "words\tany\t1\nhello");
}

#[test]
fn every_other_form_needs_the_list() {
    // Scenario "No such list".
    let mut rig = Rig::new();
    for form in ["show", "remove jane.doe", "clear", "delete"] {
        let reason = rig.list_err(&format!("trusted {form}"));
        assert!(
            reason.contains("`trusted`") && reason.contains("`list trusted type"),
            "{form}: {reason}"
        );
    }
    assert_eq!(rig.list_ok(""), "there are no lists");
}

#[test]
fn a_lists_name_is_letters_digits_and_two_signs() {
    // Scenario "Bad name".
    let mut rig = Rig::new();
    for name in ["$friends", "$groups", "\"my list\"", "a:b", "tr.usted", &"x".repeat(33)] {
        for form in ["add \"Jane Doe\"", "type Avatar", "show", "delete"] {
            let reason = rig.list_err(&format!("{name} {form}"));
            assert!(reason.contains("1 to 32 letters, digits, `_` and `-`"), "{name} {form}: {reason}");
        }
    }
    assert_eq!(rig.list_ok(""), "there are no lists");
    for name in ["trusted", "a", "Trusted_2-b", "list", &"x".repeat(32)] {
        rig.list_ok(&format!("{name} type Avatar"));
    }
}

// ------------------------------------------------------ type of a list

#[test]
fn a_list_has_the_type_it_is_given() {
    // Scenario "Type set".
    let mut rig = Rig::new();
    rig.list_ok("harmless type RequestKind");
    assert!(rig.list_ok("harmless show").starts_with("harmless\tRequestKind\t"));
    // Every type a list may have, and `any` until one is set.
    for ty in [
        "string",
        "int",
        "bool",
        "uuid",
        "duration",
        "amount",
        "EntityKind",
        "SentBy",
        "RequestKind",
        "ItemType",
        "TransactionKind",
        "DialogKind",
        "Sitting",
        "PlacementMode",
        "HeldSit",
        "Avatar",
        "Object",
        "Group",
        "Experience",
        "any",
    ] {
        assert_eq!(
            rig.list_ok(&format!("of_{ty} type {ty}")),
            format!("list of_{ty}: made, of the type {ty}")
        );
    }
    // The type of an empty list changes.
    assert_eq!(rig.list_ok("harmless type ItemType"), "list harmless: type ItemType");
    assert_eq!(
        rig.list_ok("harmless type ItemType"),
        "list harmless: type ItemType already; nothing changed"
    );
}

#[test]
fn the_type_is_fixed_while_the_list_has_elements() {
    // Scenario "Fixed while it has elements".
    let mut rig = trusting();
    rig.list_ok("trusted add \"Jane Doe\"");
    let reason = rig.list_err("trusted type Group");
    assert!(reason.contains("`list trusted clear`") && reason.contains("`Avatar`"), "{reason}");
    assert!(rig.list_ok("trusted show").starts_with("trusted\tAvatar\t1"));
    // The type it has is no change.
    rig.list_ok("trusted type Avatar");
    // Once it is empty the type changes.
    rig.list_ok("trusted clear");
    rig.list_ok("trusted type Group");
    assert_eq!(rig.list_ok("trusted show"), "trusted\tGroup\t0");
}

#[test]
fn a_list_has_no_type_without_a_written_form() {
    // Scenario "No such type".
    let mut rig = Rig::new();
    for ty in [
        "time",
        "Sender",
        "System",
        "Item",
        "Request",
        "event",
        "list",
        "avatar",
        "list<RequestKind>",
    ] {
        let reason = rig.list_err(&format!("trusted type {ty}"));
        assert!(reason.contains(&format!("`{ty}`")), "{reason}");
        for listed in ["`Avatar`", "`RequestKind`", "`amount`", "`any`", "`Experience`"] {
            assert!(reason.contains(listed), "{ty}: {reason}");
        }
        assert!(!reason.contains("`time`,") && !reason.contains("`Sender`,"), "{reason}");
    }
    // A refused type makes no list.
    assert_eq!(rig.list_ok(""), "there are no lists");
}

#[test]
fn every_enum_is_a_type_of_a_list_and_a_float_is_not() {
    // `value-lists` gives a list every enum of `bot-events`: how the
    // avatar sits and the kind of a dialog among them.
    let mut rig = Rig::new();
    assert_eq!(rig.list_ok("seats type Sitting"), "list seats: made, of the type Sitting");
    assert_eq!(rig.list_ok("kinds type DialogKind"), "list kinds: made, of the type DialogKind");
    assert_eq!(
        rig.list_ok("seats add ground none"),
        "list seats: added 2 values; it holds 2 values"
    );
    let reason = rig.list_err("seats add standing");
    assert!(reason.contains("`standing`") && reason.contains("`Sitting`"), "{reason}");
    assert_eq!(rig.list_ok("seats show"), "seats\tSitting\t2\nground\nnone");
    rig.list_ok("kinds add text");
    // A `float` is compared exactly, and is no type of a list; nor is a
    // state or a position.
    for ty in ["float", "Vector", "AvatarState", "Location"] {
        let reason = rig.list_err(&format!("heights type {ty}"));
        assert!(reason.contains(&format!("`{ty}` is no type of a list")), "{reason}");
        for listed in ["`Sitting`", "`DialogKind`", "`amount`", "`Avatar`", "`any`"] {
            assert!(reason.contains(listed), "{ty}: {reason}");
        }
        assert!(!reason.contains("`float`,"), "{reason}");
    }
}

#[test]
fn the_placement_mode_and_the_held_sit_are_types_of_a_list() {
    // The two enums of `add-moved-placement-events`.
    let mut rig = Rig::new();
    assert_eq!(
        rig.list_ok("modes type PlacementMode"),
        "list modes: made, of the type PlacementMode"
    );
    assert_eq!(rig.list_ok("sits type HeldSit"), "list sits: made, of the type HeldSit");
    assert_eq!(rig.list_ok("sits add stand ground"), "list sits: added 2 values; it holds 2 values");
    assert_eq!(rig.list_ok("sits show"), "sits\tHeldSit\t2\nstand\nground");
    let reason = rig.list_err("sits add sitting");
    assert!(reason.contains("`sitting`") && reason.contains("`HeldSit`"), "{reason}");
    rig.list_ok("modes add manual");
    let reason = rig.list_err("modes add held");
    assert!(reason.contains("`held`") && reason.contains("`PlacementMode`"), "{reason}");
    assert_eq!(rig.list_ok("modes show"), "modes\tPlacementMode\t1\nmanual");
}

// ------------------------------------------------------- adding values

#[test]
fn values_are_added_in_the_order_given() {
    // Scenario "Two avatars".
    let mut rig = trusting();
    assert_eq!(
        rig.list_ok(&format!("trusted add \"Jane Doe\" {SOMEBODY}")),
        "list trusted: added 2 values; it holds 2 values"
    );
    assert_eq!(rig.list_ok("trusted show"), format!("trusted\tAvatar\t2\njane doe\n{SOMEBODY}"));
}

#[test]
fn a_value_that_does_not_read_adds_nothing() {
    // Scenario "A value that does not read".
    let mut rig = Rig::new();
    rig.list_ok("harmless type RequestKind");
    let reason = rig.list_err("harmless add anim dance");
    assert!(reason.contains("`dance`") && reason.contains("`RequestKind`"), "{reason}");
    assert_eq!(rig.list_ok("harmless show"), "harmless\tRequestKind\t0");
    // Nor is a list made for values that do not read.
    let mut rig = trusting();
    assert!(rig.list_err("trusted add \"a b c\"").contains("`Avatar`"));
    rig.list_ok("sums type amount");
    assert!(rig.list_err("sums add 5 free").contains("`amount`"));
    assert_eq!(rig.list_ok("sums show"), "sums\tamount\t0");
}

#[test]
fn a_value_is_held_once() {
    // Scenario "Added twice".
    let mut rig = Rig::new();
    rig.list_ok("harmless type RequestKind");
    assert_eq!(rig.list_ok("harmless add anim"), "list harmless: added 1 value; it holds 1 value");
    assert_eq!(rig.list_ok("harmless add anim"), "list harmless: nothing added; it holds 1 value");
    assert_eq!(rig.list_ok("harmless show"), "harmless\tRequestKind\t1\nanim");
    // Twice in one command, too, and beside a new one.
    assert_eq!(
        rig.list_ok("harmless add controls controls anim"),
        "list harmless: added 1 value; it holds 2 values"
    );
    // A list of the type `any` keeps each word as text.
    rig.list_ok("words add 7 seven $ev.sender");
    assert_eq!(rig.list_ok("words show"), "words\tany\t3\n7\nseven\n$ev.sender");
}

// --------------------------------------- written forms of the values

#[test]
fn a_name_is_kept_as_the_name_and_is_another_element_than_the_uuid() {
    // Scenario "Name before the first login": no grid is here to ask.
    let mut rig = trusting();
    rig.list_ok("trusted add jane.doe");
    assert_eq!(rig.list_ok("trusted show"), "trusted\tAvatar\t1\njane doe");
    // The same name, written another way, is the same element.
    assert_eq!(
        rig.list_ok("trusted add \"Jane Doe\" \"JANE  DOE\""),
        "list trusted: nothing added; it holds 1 value"
    );
    // One word stands for the last name `Resident`.
    rig.list_ok("trusted add sitbot");
    // An avatar by name and an avatar by UUID are two elements.
    rig.list_ok(&format!("trusted add {SOMEBODY}"));
    assert_eq!(
        rig.list_ok("trusted show"),
        format!("trusted\tAvatar\t3\njane doe\nsitbot resident\n{SOMEBODY}")
    );
}

#[test]
fn what_is_not_an_avatar_is_written_as_its_uuid() {
    // Scenario "A group by name".
    let mut rig = Rig::new();
    rig.list_ok("clubs type Group");
    let reason = rig.list_err("clubs add Builders");
    assert!(reason.contains("a group is written as its UUID"), "{reason}");
    rig.list_ok(&format!("clubs add {SOMEBODY}"));
    for (ty, word) in [("Object", "Collar"), ("Experience", "\"Linden Realms\"")] {
        rig.list_ok(&format!("things type {ty}"));
        assert!(rig.list_err(&format!("things add {word}")).contains("UUID"), "{ty}");
        rig.list_ok(&format!("things add {SOMEBODY}"));
        rig.list_ok("things clear");
    }
    // An enum as one of its names, the scalars as they are written.
    for (ty, good, bad) in [
        ("ItemType", "notecard", "card"),
        ("SentBy", "operator", "owner"),
        ("int", "-7", "seven"),
        ("bool", "true", "yes"),
        ("duration", "90s", "soon"),
        ("amount", "250", "L$250"),
        ("uuid", SOMEBODY, "jane"),
    ] {
        rig.list_ok(&format!("of_{ty} type {ty}"));
        rig.list_ok(&format!("of_{ty} add {good}"));
        let reason = rig.list_err(&format!("of_{ty} add {bad}"));
        assert!(reason.contains(&format!("`{bad}`")), "{ty}: {reason}");
    }
}

// ----------------------------------------------- removing and clearing

#[test]
fn a_value_is_removed_as_it_was_written() {
    // Scenario "Removed by name".
    let mut rig = trusting();
    rig.list_ok("trusted add \"Jane Doe\"");
    assert_eq!(
        rig.list_ok("trusted remove jane.doe"),
        "list trusted: removed 1 value; it holds nothing"
    );
    assert_eq!(rig.list_ok("trusted show"), "trusted\tAvatar\t0");
    // A UUID removes the element of that UUID, and never a name.
    rig.list_ok(&format!("trusted add \"Jane Doe\" {SOMEBODY}"));
    assert_eq!(
        rig.list_ok(&format!("trusted remove {SOMEBODY}")),
        "list trusted: removed 1 value; it holds 1 value"
    );
    assert_eq!(rig.list_ok("trusted show"), "trusted\tAvatar\t1\njane doe");
    // A value that does not read as the type removes nothing.
    assert!(rig.list_err("trusted remove \"a b c\" jane.doe").contains("`Avatar`"));
    assert_eq!(rig.list_ok("trusted show"), "trusted\tAvatar\t1\njane doe");
}

#[test]
fn removing_what_the_list_does_not_hold_is_no_error() {
    // Scenario "Not in the list".
    let mut rig = trusting();
    assert_eq!(
        rig.list_ok("trusted remove \"John Roe\""),
        "list trusted: nothing removed; it holds nothing"
    );
    rig.list_ok("trusted add \"Jane Doe\"");
    assert_eq!(
        rig.list_ok("trusted remove \"John Roe\" \"Jane Doe\""),
        "list trusted: removed 1 value; it holds nothing"
    );
}

#[test]
fn clear_keeps_the_list_and_its_type() {
    // Scenario "Cleared".
    let mut rig = trusting();
    rig.list_ok(&format!("trusted add \"Jane Doe\" {SOMEBODY}"));
    assert_eq!(
        rig.list_ok("trusted clear"),
        "list trusted: cleared of 2 values; its type is still Avatar"
    );
    assert_eq!(rig.list_ok("trusted show"), "trusted\tAvatar\t0");
    assert_eq!(rig.list_ok(""), "trusted\tAvatar\t0");
}

// -------------------------------------------------------- showing lists

#[test]
fn the_lists_are_listed_in_the_order_they_were_made() {
    // Scenarios "The lists" and "No lists".
    let mut rig = Rig::new();
    assert_eq!(rig.list_ok(""), "there are no lists");
    rig.list_ok("trusted type Avatar");
    rig.list_ok("harmless type RequestKind");
    rig.list_ok("harmless add anim controls");
    assert_eq!(rig.list_ok(""), "trusted\tAvatar\t0\nharmless\tRequestKind\t2");
    // Nothing of it changed anything.
    assert_eq!(rig.list_ok(""), "trusted\tAvatar\t0\nharmless\tRequestKind\t2");
}

#[test]
fn a_list_is_shown_with_its_type_and_its_elements() {
    // Scenario "One list".
    let mut rig = trusting();
    rig.list_ok(&format!("trusted add \"Jane Doe\" {SOMEBODY}"));
    let shown = rig.list_ok("trusted show");
    let lines: Vec<&str> = shown.lines().collect();
    assert_eq!(lines, ["trusted\tAvatar\t2", "jane doe", SOMEBODY]);
    assert_eq!(rig.list_ok("trusted show"), shown);
}

#[test]
fn a_list_is_deleted() {
    // Scenario "Deleted" of "A list an enabled handler names".
    let mut rig = trusting();
    assert_eq!(rig.list_ok("trusted delete"), "list trusted: deleted");
    assert!(rig.list_err("trusted show").contains("`trusted`"));
    assert_eq!(rig.list_ok(""), "there are no lists");
}

#[test]
fn list_commands_are_the_handlers_to_answer() {
    use russel_core::handler::Handler;
    let mut handlers = Handlers::default();
    let view = Sight::default();
    let now = Instant::now();
    let mut give = |line: &str| {
        let request = Request::decode(line.as_bytes()).unwrap();
        Handler::command(&mut handlers, &request, Origin::Operator, &view, now)
    };
    assert_eq!(
        give("list\ttrusted\ttype\tAvatar"),
        Some(Ok("list trusted: made, of the type Avatar".to_string()))
    );
    assert_eq!(give("list"), Some(Ok("trusted\tAvatar\t0".to_string())));
    assert!(matches!(give("list\ttrusted\tadd\ta b c"), Some(Err(_))));
    // Any other command is none of theirs.
    assert_eq!(give("status"), None);
}

#[test]
fn the_readmes_list_commands_are_carried_out_as_they_are_written() {
    let readme = include_str!("../../../../../README.md");
    let (_, section) = readme.split_once("\n#### Lists\n").expect("the README has a part on lists");
    let (_, block) = section.split_once("```\n").expect("its commands");
    let (block, _) = block.split_once("```").expect("the end of them");
    let lines: Vec<&str> = block.lines().collect();
    assert_eq!(lines.len(), 9, "{lines:?}");
    let mut rig = Rig::new();
    let mut answers = Vec::new();
    for line in lines {
        let rest = line.strip_prefix("list").unwrap_or_else(|| panic!("{line} is no list command"));
        answers.push(rig.list_ok(rest.trim()));
    }
    // What the lines around them say they do.
    assert_eq!(answers[1], "list trusted: added 2 values; it holds 2 values");
    assert_eq!(answers[4], "list trusted: removed 1 value; it holds 1 value");
    assert_eq!(answers[5], "trusted\tAvatar\t1\n11111111-2222-3333-4444-555555555555");
    assert_eq!(answers[6], "trusted\tAvatar\t1\nharmless\tRequestKind\t2");
    assert_eq!(rig.list_ok(""), "harmless\tRequestKind\t2");
    // Every type of the table is one a list may have.
    for ty in [
        "Avatar",
        "Object",
        "Group",
        "Experience",
        "RequestKind",
        "ItemType",
        "EntityKind",
        "SentBy",
    ] {
        assert!(section.contains(&format!("`{ty}`")), "{ty}");
        rig.list_ok(&format!("of_{ty} type {ty}"));
    }
}
