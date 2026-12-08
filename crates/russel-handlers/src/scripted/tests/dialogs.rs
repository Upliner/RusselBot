//! Handlers for the `dialog` and `dialog_closed` events, driven with
//! typed events and a stand-in for what the bot knows: `contains` on a
//! list of values, the fields of a dialog a filter reads, `dialog answer`
//! and `dialog ignore` in an action, what `enable` checks of them, and the
//! firing whose dialog no longer waits.

use super::requests::{ball_of, janes_own, script, ANIM, ATTACH};
use super::*;
use russel_core::dialogs::{self, Closing, TEXT_BOX};

const COLOURS: [&str; 3] = ["Red", "Green", "Blue"];

impl Rig {
    /// Dialog `number` of `Vendor` begins to wait, with these buttons:
    /// its event fires, and the handlers act on it.
    fn shows(&mut self, number: u64, buttons: &[&str]) {
        let dialog = vendors(number, -7700, buttons);
        self.shows_dialog(&dialog);
    }

    fn shows_dialog(&mut self, dialog: &dialogs::Dialog) {
        self.sight.dialogs.push(dialog.number);
        self.fire(&dialog_of(dialog));
    }

    /// The `dialog` commands carried out since the last look, with the
    /// handlers that gave them.
    fn closing(&mut self) -> Vec<(String, DialogRequest)> {
        std::mem::take(&mut self.dialog_requests)
    }

    /// Makes the handler `name` for `event` with these tests and this
    /// action, and enables it.
    fn handling(&mut self, name: &str, event: &str, tests: &[&str], action: &str) {
        self.ok(&format!("{name} event {event}"));
        for test in tests {
            self.ok(&format!("{name} filter add {test}"));
        }
        self.ok(&format!("{name} action {action}"));
        self.ok(&format!("{name} enable"));
    }

    /// The same handler with an action that sends a message, so that a
    /// firing shows: whether it acts on dialog `number` with `buttons`.
    fn sees_menu(&mut self, number: u64, buttons: &[&str]) -> bool {
        self.shows(number, buttons);
        self.count() == 1
    }
}

fn answer(handler: &str, which: &str, label: &str, index: Option<&str>) -> (String, DialogRequest) {
    let request = DialogRequest::Answer {
        which: which.to_string(),
        label: label.to_string(),
        index: index.map(str::to_string),
    };
    (handler.to_string(), request)
}

fn ignore(handler: &str, which: &str) -> (String, DialogRequest) {
    (handler.to_string(), DialogRequest::Ignore(which.to_string()))
}

/// A rig with the handler `seen` for `event` and this one test, whose
/// action sends a message.
fn watching(event: &str, test: &str) -> Rig {
    let mut rig = Rig::new();
    rig.handling("seen", event, &[test], "im jane.doe seen");
    rig
}

// -------------------------------------------- `contains` on a list

#[test]
fn a_button_is_one_of_the_buttons_letter_for_letter() {
    // Scenario "A button" of "A value among a list's values".
    let mut rig = watching("dialog:buttons", "$ev.buttons contains Yes");
    assert!(rig.sees_menu(1, &["Yes", "No"]));
    assert!(!rig.sees_menu(2, &["Red", "Green"]));
    // Scenario "Letter for letter".
    let mut rig = watching("dialog:buttons", "$ev.buttons contains yes");
    assert!(!rig.sees_menu(1, &["Yes", "No"]));
    // Scenario "Part of a label": no button is `Ye`.
    let mut rig = watching("dialog:buttons", "$ev.buttons contains Ye");
    assert!(!rig.sees_menu(1, &["Yes", "No"]));
}

#[test]
fn not_contains_holds_where_no_button_is_it() {
    // Scenario "Not among them".
    let mut rig = watching("dialog", "$ev.buttons not contains Cancel");
    assert!(rig.sees_menu(1, &["Yes", "No"]));
    assert!(rig.sees_menu(2, &[TEXT_BOX]));
    assert!(!rig.sees_menu(3, &["OK", "Cancel"]));
}

#[test]
fn a_text_box_has_no_buttons_to_contain_anything() {
    // Scenario "A text box has no buttons" of "What a dialog event
    // carries".
    let mut rig = watching("dialog", "$ev.buttons contains Yes");
    assert!(!rig.sees_menu(1, &[TEXT_BOX]));
    assert!(rig.sees_menu(2, &["Yes"]));
}

#[test]
fn a_permission_is_one_of_those_asked_for() {
    // Scenario "A permission".
    let mut rig = Rig::new();
    rig.accepting("scripts", "request:script", &["$ev.permissions contains attach"]);
    rig.asked(ball_of(janes_own()), script(ANIM | ATTACH));
    assert_eq!(rig.answered(), [pair("scripts", "accept anim #1")]);
    rig.asked(ball_of(janes_own()), script(ANIM));
    assert_eq!(rig.answered(), []);
    // And `not contains`, the other way round.
    rig.ok("scripts disable");
    rig.accepting("harmless", "request:script", &["$ev.permissions not contains attach"]);
    rig.asked(ball_of(janes_own()), script(ANIM | ATTACH));
    assert_eq!(rig.answered(), []);
    rig.asked(ball_of(janes_own()), script(ANIM));
    assert_eq!(rig.answered(), [pair("harmless", "accept anim #4")]);
}

#[test]
fn the_right_side_is_read_as_the_type_of_the_lists_values() {
    // Scenario "A value of another type".
    let mut rig = Rig::new();
    rig.ok("scripts event request:script");
    rig.ok("scripts filter add $ev.permissions contains teleport");
    rig.ok("scripts action accept $ev");
    let reason = rig.err("scripts enable");
    assert!(reason.contains("`teleport`") && reason.contains("`RequestKind`"), "{reason}");
    // A value of the type of the values, and of another.
    let mut rig = Rig::new();
    rig.set(&[
        "word event dialog",
        "word param label type string",
        "word param label set Green",
        "word filter add $ev.buttons contains $params.label",
        "word action im jane.doe seen",
        "word enable",
    ]);
    rig.shows(1, &COLOURS);
    assert_eq!(rig.count(), 1);
    rig.shows(2, &["Yes", "No"]);
    assert_eq!(rig.count(), 0);
    let mut rig = Rig::new();
    rig.set(&[
        "word event dialog",
        "word param label type int",
        "word param label set 2",
        "word filter add $ev.buttons contains $params.label",
        "word action im jane.doe seen",
    ]);
    let reason = rig.err("word enable");
    assert!(reason.contains("`int`") && reason.contains("`string`"), "{reason}");
    // `in` on a list still says that every value is listed.
    let mut rig = Rig::new();
    rig.set(&[
        "seen event dialog",
        "seen param colours type set<string>",
        "seen param colours add Red Green Blue",
    ]);
    rig.handling("seen", "dialog", &["$ev.buttons in $params.colours"], "im jane.doe seen");
    assert!(rig.sees_menu(1, &COLOURS));
    assert!(!rig.sees_menu(2, &["Red", "Black"]));
}

#[test]
fn starts_and_ends_take_no_list() {
    // Scenario "Starts takes no list".
    for test in ["$ev.buttons starts Yes", "$ev.buttons not ends s", "$ev.permissions starts attach"] {
        let mut rig = Rig::new();
        let event = if test.contains("permissions") { "request:script" } else { "dialog" };
        rig.set(&[
            &format!("x event {event}"),
            &format!("x filter add {test}"),
            "x action im jane.doe seen",
        ]);
        let reason = rig.err("x enable");
        let left = test.split(' ').next().unwrap();
        assert!(
            reason.contains(&format!("`{left}`")) && reason.contains("`string`"),
            "{test}: {reason}"
        );
    }
}

#[test]
fn a_test_on_a_list_is_shown_as_it_was_written() {
    let mut rig = Rig::new();
    rig.ok("x event dialog");
    assert_eq!(
        rig.ok("x filter add $ev.buttons not contains Cancel"),
        "handler x: test 1: $ev.buttons not contains Cancel"
    );
    rig.ok("x filter add $ev.buttons contains \"Two words\"");
    assert!(
        rig.ok("x show")
            .contains("filter:\n  1. $ev.buttons not contains Cancel\n  2. $ev.buttons contains \"Two words\"\n"),
        "{}",
        rig.ok("x show")
    );
}

// ------------------------------------------ what a filter reads of a dialog

#[test]
fn the_fields_of_a_dialog_are_tests_enable_accepts() {
    let builders = Uuid::from_bytes([0xB1; 16]);
    // Scenario "The channel".
    let mut rig = watching("dialog", "$ev.channel == -7700");
    assert!(rig.sees_menu(1, &COLOURS));
    rig.shows_dialog(&vendors(2, -7701, &COLOURS));
    assert_eq!(rig.count(), 0);
    // Scenario "The text".
    let mut rig = watching("dialog:buttons", "$ev.text starts \"Pick a\"");
    assert!(rig.sees_menu(1, &COLOURS));
    // Scenario "A kind of dialog".
    let mut rig = watching("dialog", "$ev.kind == text");
    assert!(rig.sees_menu(1, &[TEXT_BOX]));
    assert!(!rig.sees_menu(2, &COLOURS));
    let mut rig = Rig::new();
    rig.set(&["x event dialog", "x filter add $ev.kind == menu", "x action im jane.doe seen"]);
    let reason = rig.err("x enable");
    assert!(reason.contains("`menu`") && reason.contains("`DialogKind`"), "{reason}");
    // Scenario "A friend's object": the owner of `Vendor` is a friend,
    // and a group is none.
    let mut rig = watching("dialog", "$ev.object.owner.quick() in $friends");
    rig.sight.friends = Some(vec![dialogs::testing::JANE]);
    assert!(rig.sees_menu(1, &COLOURS));
    let johns = dialogs::Dialog {
        owner: dialogs::Owner::Avatar("John Roe".to_string()),
        owner_id: Some(john()),
        ..vendors(2, -7701, &COLOURS)
    };
    rig.shows_dialog(&johns);
    assert_eq!(rig.count(), 0);
    let grouped = dialogs::Dialog {
        owner: dialogs::Owner::Group("Builders".to_string()),
        owner_id: Some(builders),
        ..vendors(3, -7702, &COLOURS)
    };
    rig.shows_dialog(&grouped);
    assert_eq!(rig.count(), 0);
    // Scenario "No owner UUID": no owner, which is in no list.
    let unowned = dialogs::Dialog {
        owner_id: None,
        ..vendors(4, -7703, &COLOURS)
    };
    rig.shows_dialog(&unowned);
    assert_eq!(rig.count(), 0);
    // Scenario "The object itself".
    let mut rig = watching("dialog", &format!("$ev.object == {}", dialogs::testing::VENDOR));
    assert!(rig.sees_menu(1, &COLOURS));
    let other = dialogs::Dialog {
        object: Uuid::from_bytes([0x77; 16]),
        ..vendors(2, -7701, &COLOURS)
    };
    rig.shows_dialog(&other);
    assert_eq!(rig.count(), 0);
    // A list of avatars, as the README's examples have it.
    let mut rig = Rig::new();
    rig.set(&[
        "seen event dialog",
        "seen param trusted type set<Avatar>",
        "seen param trusted add \"Jane Doe\"",
    ]);
    rig.handling("seen", "dialog", &["$ev.object.owner in $params.trusted"], "im jane.doe seen");
    assert!(rig.sees_menu(1, &COLOURS));
    rig.shows_dialog(&johns);
    assert_eq!(rig.count(), 0);
}

#[test]
fn a_closed_dialog_is_read_through_its_dialog() {
    // Scenario "Fields of a closed dialog" of "The dialog as a value".
    let mut rig = Rig::new();
    rig.handling(
        "told",
        "dialog_closed",
        &["$ev.dialog.number == 6", "$ev.dialog.object.name == Vendor", "$ev.by == operator"],
        "im \"Rig Owner\" $ev.dialog.object.name $ev.answer",
    );
    let dialog = vendors(6, -7700, &COLOURS);
    rig.fire(&closed(&dialog, Closing::Answered("Green".to_string()), SentBy::Operator));
    assert_eq!(rig.sent(), [pair("told", "Vendor Green")]);
    rig.fire(&closed(&dialog, Closing::Answered("Green".to_string()), SentBy::Handler));
    assert_eq!(rig.sent(), []);
    // An ignored dialog has no answer: the action gives up.
    rig.fire(&closed(&dialog, Closing::Ignored, SentBy::Operator));
    assert_eq!(rig.sent(), []);
    assert_eq!(
        rig.log(),
        [
            "handler told: acting on dialog_closed:answered",
            "handler told: acting on dialog_closed:ignored",
            "handler told: gave up on dialog_closed:ignored: `$ev.answer` is absent"
        ]
    );
}

// ------------------------------------------------ the commands of an action

#[test]
fn a_dialog_written_out_is_refused() {
    // Scenario "A number written out" of "Answering a dialog".
    let mut rig = Rig::new();
    rig.ok("seat event dialog:buttons");
    for action in [
        "dialog answer 6 Yes",
        "dialog answer last Yes",
        "dialog ignore 6",
        "dialog ignore last",
    ] {
        let reason = rig.err(&format!("seat action {action}"));
        assert!(reason.contains("takes the dialog, `$ev`"), "{action}: {reason}");
    }
    let object = format!("dialog answer {} Yes", dialogs::testing::VENDOR);
    assert!(rig.err(&format!("seat action {object}")).contains("takes the dialog, `$ev`"));
    // Nothing was set.
    assert!(rig.err("seat enable").contains("has no action"));
}

#[test]
fn an_answer_takes_one_word_for_a_label_and_digits_for_an_index() {
    // Scenario "Two words" of "The label and the index of an action's
    // answer".
    let mut rig = Rig::new();
    rig.ok("door event dialog:text");
    let reason = rig.err("door action dialog answer $ev open sesame");
    assert!(reason.contains("`sesame` is no index"), "{reason}");
    rig.ok("door action dialog answer $ev \"open sesame\"");
    // An index of digits, and nothing else written out.
    for index in ["-1", "first", "1.5", "\"\""] {
        let reason = rig.err(&format!("door action dialog answer $ev Yes {index}"));
        assert!(reason.contains("is no index"), "{index}: {reason}");
    }
    rig.ok("door action dialog answer $ev Yes 0");
    // Too few and too many words, and `dialog ignore` with a further one.
    for action in ["dialog answer $ev", "dialog answer", "dialog answer $ev Yes 0 1"] {
        let reason = rig.err(&format!("door action {action}"));
        assert!(reason.contains("`dialog answer $ev LABEL [INDEX]`"), "{action}: {reason}");
    }
    for action in ["dialog ignore $ev now", "dialog ignore"] {
        let reason = rig.err(&format!("door action {action}"));
        assert!(
            reason.contains("`dialog ignore` in an action takes the dialog"),
            "{action}: {reason}"
        );
    }
}

#[test]
fn listing_and_other_forms_of_dialog_are_not_for_an_action() {
    // Scenario "Listing is not for an action".
    let mut rig = Rig::new();
    rig.ok("menus event dialog");
    for form in ["list", "list all", "show"] {
        let reason = rig.err(&format!("menus action dialog {form}"));
        let first = form.split(' ').next().unwrap();
        assert!(
            reason.contains(&format!("`dialog {first}` is no command for an action")),
            "{form}: {reason}"
        );
        assert!(
            reason.contains("`dialog answer $ev LABEL [INDEX]`") && reason.contains("`im`"),
            "{reason}"
        );
    }
    let reason = rig.err("menus action dialog");
    assert!(reason.contains("`dialog` is no command for an action"), "{reason}");
}

#[test]
fn the_commands_are_shown_as_written() {
    let mut rig = Rig::new();
    rig.ok("seat event dialog:buttons");
    assert_eq!(
        rig.ok("seat action dialog answer $ev \"\" 0"),
        "handler seat: action: dialog answer $ev \"\" 0"
    );
    assert!(rig.ok("seat show").ends_with("action:\n  dialog answer $ev \"\" 0"));
    rig.ok("seat param choice type int");
    assert_eq!(
        rig.ok("seat action \"\ndialog answer $ev \\\"two words\\\"\ntry dialog answer $ev \\\"\\\" $params.choice\ndialog ignore $ev\n\""),
        "handler seat: action: dialog answer $ev \"two words\"; try dialog answer $ev \"\" $params.choice; dialog ignore $ev"
    );
}

// ------------------------------------------------------ what enable checks

#[test]
fn the_dialog_of_an_action_is_a_dialog() {
    // Scenario "A dialog" of "The dialog as a value".
    let mut rig = Rig::new();
    rig.set(&["seat event dialog:buttons", "seat action dialog ignore $ev"]);
    assert_eq!(rig.ok("seat enable"), "handler seat: enabled");
    rig.set(&["any event dialog", "any action dialog answer $ev Yes"]);
    rig.ok("any enable");
    // Scenario "Not a dialog".
    let mut rig = Rig::new();
    rig.set(&["seat event im:object", "seat action dialog ignore $ev"]);
    let reason = rig.err("seat enable");
    assert!(reason.contains("`$ev`") && reason.contains("`Dialog`"), "{reason}");
    rig.set(&["seat event request:script", "seat action dialog answer $ev Yes"]);
    let reason = rig.err("seat enable");
    assert!(reason.contains("`$ev` is a `Request`") && reason.contains("`Dialog`"), "{reason}");
    // A field of a dialog is no dialog.
    rig.set(&["seat event dialog", "seat action dialog ignore $ev.object"]);
    let reason = rig.err("seat enable");
    assert!(reason.contains("`$ev.object`") && reason.contains("`Dialog`"), "{reason}");
    // Nor is `$me` or a parameter.
    rig.set(&["seat action dialog ignore $me"]);
    assert!(rig.err("seat enable").contains("`Dialog`"));
}

#[test]
fn a_dialog_is_no_pause_key_and_no_value_a_test_compares() {
    // Scenario "No pause key" of "The dialog as a value".
    let mut rig = Rig::new();
    rig.set(&["seat event dialog", "seat action dialog ignore $ev", "seat pause key $ev"]);
    let reason = rig.err("seat enable");
    assert!(reason.contains("`$ev`") && reason.contains("pause key"), "{reason}");
    rig.ok("seat pause key $ev.object");
    rig.ok("seat enable");
    // A test does not take it as a whole.
    let mut rig = Rig::new();
    rig.set(&["seat event dialog", "seat action dialog ignore $ev", "seat filter add $ev == 6"]);
    let reason = rig.err("seat enable");
    assert!(reason.contains("`$ev`") && reason.contains("`Dialog`"), "{reason}");
    // Nor does a closed dialog's.
    let mut rig = Rig::new();
    rig.set(&[
        "told event dialog_closed",
        "told action im jane.doe seen",
        "told pause key $ev.dialog",
    ]);
    let reason = rig.err("told enable");
    assert!(reason.contains("`$ev.dialog`") && reason.contains("pause key"), "{reason}");
    rig.ok("told pause key $ev.dialog.object");
    rig.ok("told enable");
}

#[test]
fn a_label_is_a_string_and_an_index_an_int() {
    // Scenario "No label" of "Lists of values".
    let mut rig = Rig::new();
    rig.set(&["seat event dialog:buttons", "seat action dialog answer $ev $ev.buttons"]);
    let reason = rig.err("seat enable");
    assert!(reason.contains("`$ev.buttons`") && reason.contains("`string`"), "{reason}");
    // Scenario "A number is no label".
    let mut rig = Rig::new();
    rig.set(&[
        "seat event dialog:buttons",
        "seat param choice type int",
        "seat param choice set 2",
        "seat action dialog answer $ev $params.choice",
    ]);
    let reason = rig.err("seat enable");
    assert!(reason.contains("`int`") && reason.contains("`string`"), "{reason}");
    // An `int` is an index, and a `string` is none.
    rig.ok("seat action dialog answer $ev \"\" $params.choice");
    rig.ok("seat enable");
    let mut rig = Rig::new();
    rig.set(&[
        "seat event dialog:buttons",
        "seat param choice type string",
        "seat param choice set 2",
        "seat action dialog answer $ev \"\" $params.choice",
    ]);
    let reason = rig.err("seat enable");
    assert!(reason.contains("`string`") && reason.contains("`int`"), "{reason}");
    // A parameter there is none of is neither.
    let mut rig = Rig::new();
    rig.set(&["seat event dialog:buttons", "seat action dialog answer $ev $params.choice"]);
    assert!(rig.err("seat enable").contains("handler seat param choice type"));
    // The number of the dialog is an `int`: an index, and no label.
    let mut rig = Rig::new();
    rig.set(&["seat event dialog", "seat action dialog answer $ev \"\" $ev.number"]);
    rig.ok("seat enable");
}

#[test]
fn a_handler_for_a_closed_dialog_answers_none() {
    // Scenario "A closed dialog" of "Commands an action may use".
    for (event, action) in [
        ("dialog_closed", "dialog answer $ev.dialog Yes"),
        ("dialog_closed:answered", "dialog answer $ev.dialog Yes"),
        ("dialog_closed:ignored", "dialog ignore $ev.dialog"),
    ] {
        let mut rig = Rig::new();
        rig.set(&[&format!("again event {event}"), &format!("again action {action}")]);
        let reason = rig.err("again enable");
        assert!(
            reason.contains("a handler for `dialog_closed` answers no dialog"),
            "{event}: {reason}"
        );
    }
}

// ----------------------------------------------- what an action asks for

#[test]
fn a_text_box_gets_a_parameters_text() {
    // Scenario "A code for a door".
    let mut rig = Rig::new();
    rig.set(&[
        "door event dialog:text",
        "door param code type string",
        "door param code set \"open sesame\"",
    ]);
    rig.handling("door", "dialog:text", &[], "dialog answer $ev $params.code");
    rig.shows(1, &[TEXT_BOX]);
    assert_eq!(rig.closing(), [answer("door", "1", "open sesame", None)]);
    assert_eq!(rig.log(), ["handler door: acting on dialog:text"]);
    // A menu is none of its events.
    rig.shows(2, &COLOURS);
    assert_eq!(rig.closing(), []);
}

#[test]
fn an_answer_goes_by_place_or_by_label() {
    // Scenario "The first button".
    let mut rig = Rig::new();
    rig.handling("first", "dialog:buttons", &[], "dialog answer $ev \"\" 0");
    rig.shows(6, &["Next", "Back"]);
    assert_eq!(rig.closing(), [answer("first", "6", "", Some("0"))]);
    // Scenario "A label that is a number".
    let mut rig = Rig::new();
    rig.set(&[
        "pick event dialog:buttons",
        "pick param choice type string",
        "pick param choice set 2",
        "pick action dialog answer $ev $params.choice",
        "pick enable",
    ]);
    rig.shows(3, &["1", "2", "3"]);
    assert_eq!(rig.closing(), [answer("pick", "3", "2", None)]);
    // An index that is a value goes in digits.
    let mut rig = Rig::new();
    rig.set(&[
        "pick event dialog:buttons",
        "pick param place type int",
        "pick param place set 2",
        "pick action dialog answer $ev Blue $params.place",
        "pick enable",
    ]);
    rig.shows(4, &COLOURS);
    assert_eq!(rig.closing(), [answer("pick", "4", "Blue", Some("2"))]);
    // A label of the event's.
    let mut rig = Rig::new();
    rig.handling("echo", "dialog:text", &[], "dialog answer $ev $ev.object.name");
    rig.shows(5, &[TEXT_BOX]);
    assert_eq!(rig.closing(), [answer("echo", "5", "Vendor", None)]);
}

#[test]
fn an_ignore_names_the_dialog_by_its_number() {
    // Scenario "Menus of strangers" of "Ignoring a dialog", as the
    // handlers ask for it.
    let mut rig = Rig::new();
    rig.set(&[
        "strangers event dialog",
        "strangers param trusted type set<Avatar>",
        "strangers param trusted add \"Jane Doe\"",
    ]);
    rig.handling(
        "strangers",
        "dialog",
        &["$ev.object.owner not in $params.trusted"],
        "dialog ignore $ev",
    );
    rig.shows(1, &COLOURS);
    assert_eq!(rig.closing(), []);
    let johns = dialogs::Dialog {
        owner: dialogs::Owner::Avatar("John Roe".to_string()),
        owner_id: Some(john()),
        ..vendors(2, -7701, &COLOURS)
    };
    rig.shows_dialog(&johns);
    assert_eq!(rig.closing(), [ignore("strangers", "2")]);
    assert_eq!(rig.sight.dialogs, [1]);
}

#[test]
fn an_absent_label_gives_the_firing_up() {
    // A dialog without its owner's UUID has no owner, so no owner's name.
    let mut rig = Rig::new();
    rig.handling("named", "dialog:text", &[], "dialog answer $ev $ev.object.owner.quick().name");
    let unowned = dialogs::Dialog {
        owner_id: None,
        ..vendors(1, -7700, &[TEXT_BOX])
    };
    rig.shows_dialog(&unowned);
    assert_eq!(rig.closing(), []);
    assert_eq!(
        rig.log(),
        [
            "handler named: acting on dialog:text",
            "handler named: gave up on dialog:text: `$ev.object.owner.quick().name` is absent"
        ]
    );
    assert_eq!(rig.sight.dialogs, [1]);
    // With the owner's UUID it is there.
    rig.shows(2, &[TEXT_BOX]);
    assert_eq!(rig.closing(), [answer("named", "2", "Jane Doe", None)]);
}

#[test]
fn a_refused_answer_ends_the_action_with_a_line() {
    // The bot's refusal comes back as for every command.
    let mut rig = Rig::new();
    rig.dialog_refusal = Some("dialog 1 has no button \"Yes\"; its buttons are \"Red\", \"Green\"");
    rig.handling("seat", "dialog:buttons", &[], "\"\ndialog answer $ev Yes\nim jane.doe answered\n\"");
    rig.shows(1, &["Red", "Green"]);
    assert_eq!(rig.closing(), [answer("seat", "1", "Yes", None)]);
    assert_eq!(rig.sent(), []);
    assert_eq!(
        rig.log(),
        [
            "handler seat: acting on dialog:buttons",
            "handler seat: dialog answer 1 Yes refused: dialog 1 has no button \"Yes\"; its buttons are \"Red\", \"Green\""
        ]
    );
}

// -------------------------------------------- a dialog that no longer waits

#[test]
fn the_second_of_two_handlers_leaves_an_answered_dialog_alone() {
    // Scenario "Two handlers for one dialog".
    let mut rig = Rig::new();
    rig.handling("first", "dialog:buttons", &[], "dialog answer $ev Yes");
    rig.handling("second", "dialog:buttons", &[], "dialog answer $ev Yes");
    rig.shows(1, &["Yes", "No"]);
    assert_eq!(rig.closing(), [answer("first", "1", "Yes", None)]);
    assert_eq!(rig.log(), ["handler first: acting on dialog:buttons"]);
    // It was not counted, and no pause started.
    assert!(rig.ok("second show").contains("running: 0"));
    // A dialog that was replaced drops the firing too.
    rig.ok("first disable");
    rig.handlers
        .fire(&dialog_of(&vendors(2, -7700, &["Yes", "No"])), &rig.sight, rig.now);
    rig.carry_out();
    assert_eq!(rig.closing(), []);
    assert_eq!(rig.log(), [] as [String; 0]);
}

#[test]
fn a_closed_dialogs_event_is_not_dropped() {
    // Scenario "A closed dialog's event is not dropped".
    let mut rig = Rig::new();
    rig.handling("told", "dialog_closed", &[], "im \"Rig Owner\" $ev.answer");
    assert!(rig.sight.dialogs.is_empty());
    let dialog = vendors(6, -7700, &COLOURS);
    rig.fire(&closed(&dialog, Closing::Answered("Green".to_string()), SentBy::Operator));
    assert_eq!(rig.sent(), [pair("told", "Green")]);
}

#[test]
fn the_firing_keeps_the_number_of_its_dialog() {
    // The dialog the action answers is the one its event told of, whatever
    // else waits meanwhile, after a command that was refused.
    let mut rig = Rig::new();
    rig.refused.push("asking");
    rig.handling(
        "seat",
        "dialog:buttons",
        &[],
        "\"\ntry im jane.doe asking\ndialog answer $ev Yes\n\"",
    );
    rig.sight.dialogs.push(7);
    rig.shows(6, &["Yes", "No"]);
    assert_eq!(rig.closing(), [answer("seat", "6", "Yes", None)]);
    assert_eq!(rig.sight.dialogs, [7]);
}
