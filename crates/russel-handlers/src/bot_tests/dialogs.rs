//! Handlers for dialogs driven through a bot with the handlers of
//! `russel_handlers::all` on a stand-in for the simulator: `dialog answer`
//! and `dialog ignore` in an action, a firing whose dialog no longer
//! waits, the `dialog_closed` event of a handler's answer, and what the
//! operator log says of it.

use super::{acted, handling};
use russel_core::bot::testing::{asked, collar, command, hear, ok, refused, says};
use russel_core::bot::Bot;
use russel_core::commands::{self, testing::Call};
use russel_core::config::testing::{full, rlv_on};
use russel_core::config::Config;
use russel_core::control::Response;
use russel_core::dialogs::testing::{menu, text_box, JANE, VENDOR};
use russel_core::dialogs::Received;
use russel_protocol::session::SessionEvent;
use std::time::Instant;
use uuid::Uuid;

const RIG_OWNER: Uuid = Uuid::from_bytes([0x0E; 16]);
const JOHNS_BOX: Uuid = Uuid::from_bytes([0x53; 16]);

/// A bot on a simulator that takes everything, with the lines of
/// `script`; what they wrote is not what a test looks for.
fn bot(config: Config, script: &[&str]) -> Bot {
    let mut bot = handling(config, &script.join("\n"));
    bot.take_handler_lines();
    commands::take_log();
    bot
}

/// The list `trusted` of the type `Avatar`, which holds Jane Doe.
const TRUSTED: [&str; 2] = ["global trusted type set<Avatar>", "global trusted add \"Jane Doe\""];

/// The handler `seat`, which answers `Yes` to a menu of a trusted owner's
/// object that has that button.
const SEAT: [&str; 5] = [
    "handler seat event dialog:buttons",
    "handler seat filter add $ev.object.owner in $globals.trusted",
    "handler seat filter add $ev.buttons contains Yes",
    "handler seat action dialog answer $ev Yes",
    "handler seat enable",
];

/// The lines of these parts of a script, in order.
fn with<'a>(parts: &[&[&'a str]]) -> Vec<&'a str> {
    parts.concat()
}

/// A menu arrives.
fn shows(bot: &mut Bot, received: Received) {
    hear(bot, SessionEvent::Dialog(received));
}

/// A menu of John Roe's box on `channel`.
fn johns(channel: i32, buttons: &[&str]) -> Received {
    Received {
        object: JOHNS_BOX,
        object_name: "Box".into(),
        first_name: "John".into(),
        last_name: "Roe".into(),
        owner_id: Some(Uuid::from_bytes([0x2b; 16])),
        ..menu(channel, buttons)
    }
}

/// The answers to dialogs sent since the last look: the object, the
/// channel, the place and the label.
fn answered(bot: &mut Bot) -> Vec<(Uuid, i32, i32, String)> {
    let calls = asked(bot);
    let answers = calls.into_iter().filter_map(|call| match call {
        Call::AnswerDialog(object, channel, index, label) => Some((object, channel, index, label)),
        _ => None,
    });
    answers.collect()
}

fn vendors(channel: i32, index: i32, label: &str) -> (Uuid, i32, i32, String) {
    (VENDOR, channel, index, label.to_string())
}

/// The line `dialog list all` gives the dialog of this number: its state
/// and, for an answered one, what was sent.
fn listed(bot: &mut Bot, number: u64) -> Option<(String, String)> {
    let all = match command(bot, "dialog\tlist\tall") {
        Response::Ok(text) => text.unwrap_or_default(),
        other => panic!("{other:?}"),
    };
    let line = all.lines().find(|line| line.starts_with(&format!("{number}\t")))?;
    let fields: Vec<&str> = line.split('\t').collect();
    Some((fields[1].to_string(), fields[10].to_string()))
}

fn waiting(bot: &mut Bot, number: u64) -> bool {
    listed(bot, number).is_some_and(|(state, _)| state == "waiting")
}

/// The grid finds `Rig Owner`, whom an `im` of an action asked for.
fn finds_rig_owner(bot: &mut Bot) {
    let calls = std::mem::take(&mut bot.grid_mut().calls);
    let queries: Vec<Uuid> = calls
        .iter()
        .filter_map(|call| match call {
            Call::Find(query, name) if name == "rig owner" => Some(*query),
            _ => None,
        })
        .collect();
    bot.grid_mut().calls = calls.into_iter().filter(|call| !matches!(call, Call::Find(..))).collect();
    for query in queries {
        bot.avatars_found(query, &[(RIG_OWNER, "Rig Owner".into())], Instant::now());
    }
}

/// The instant messages sent to Rig Owner since the last look.
fn to_rig_owner(bot: &mut Bot) -> Vec<String> {
    let calls = std::mem::take(&mut bot.grid_mut().calls);
    let mut sent = Vec::new();
    let mut rest = Vec::new();
    for call in calls {
        match call {
            Call::Im(to, text) | Call::AutoIm(to, text) if to == RIG_OWNER => sent.push(text),
            other => rest.push(other),
        }
    }
    bot.grid_mut().calls = rest;
    sent
}

// ------------------------------------------------- answering a dialog

#[test]
fn a_seat_that_asks_is_answered() {
    // Scenario "A seat that asks" of "Answering a dialog", "A handler
    // answers" of "Dialogs that wait".
    let mut bot = bot(full(), &with(&[&TRUSTED, &SEAT]));
    shows(&mut bot, menu(-7700, &["Yes", "No"]));
    assert_eq!(answered(&mut bot), [vendors(-7700, 0, "Yes")]);
    assert_eq!(listed(&mut bot, 1), Some(("answered".to_string(), "Yes".to_string())));
    assert_eq!(acted(&mut bot), ["seat on dialog:buttons"]);
    assert!(matches!(command(&mut bot, "dialog\tlist"), Response::Ok(None)));
    // A menu without `Yes`, and one of an owner not trusted, wait.
    shows(&mut bot, menu(-7701, &["Red", "Green"]));
    shows(&mut bot, johns(-7700, &["Yes", "No"]));
    assert_eq!(answered(&mut bot), []);
    assert!(waiting(&mut bot, 2) && waiting(&mut bot, 3));
}

#[test]
fn without_a_handler_a_menu_waits_for_the_operator() {
    // Scenario "No handler" of "Dialogs that wait".
    let mut bot = bot(full(), &TRUSTED);
    shows(&mut bot, menu(-7700, &["Yes", "No"]));
    assert_eq!(answered(&mut bot), []);
    assert!(waiting(&mut bot, 1));
    assert!(ok(&mut bot, "dialog\tanswer\t1\tNo").contains("answered dialog 1"));
    assert_eq!(answered(&mut bot), [vendors(-7700, 1, "No")]);
}

#[test]
fn an_answer_with_no_such_button_fails_the_action() {
    // Scenario "No button of that label", and "A handler's answer
    // refused" of "Dialogs appear in the operator log".
    let mut bot = bot(
        full(),
        &[
            "handler seat event dialog:buttons",
            "handler seat action dialog answer $ev Yes",
            "handler seat enable",
        ],
    );
    shows(&mut bot, menu(-7700, &["Red", "Green"]));
    assert_eq!(answered(&mut bot), []);
    assert!(waiting(&mut bot, 1));
    let log = commands::take_log();
    let refusals: Vec<&String> = log.iter().filter(|line| line.contains("refused")).collect();
    assert_eq!(
        refusals,
        [&"handler seat: dialog answer 1 Yes refused: dialog 1 has no button \"Yes\"; its buttons are \"Red\", \"Green\"".to_string()]
    );
    assert!(!log.iter().any(|line| line.starts_with("handler: dialog answer")), "{log:?}");
    assert_eq!(commands::take_refusals(), [] as [String; 0]);
}

#[test]
fn an_answer_on_channel_zero_is_held_back_by_rlv() {
    // Scenario "Held back by RLV".
    let mut bot = bot(rlv_on(), &with(&[&TRUSTED, &SEAT]));
    says(&mut bot, &collar(), "@sendchat=n");
    commands::take_log();
    shows(&mut bot, menu(0, &["Yes", "No"]));
    assert_eq!(answered(&mut bot), []);
    assert!(waiting(&mut bot, 1));
    let log = commands::take_log();
    let refusal = log.iter().find(|line| line.contains("refused")).expect("a refusal");
    let collar = Uuid::from_bytes([7; 16]);
    assert_eq!(
        *refusal,
        format!("handler seat: dialog answer 1 Yes refused: sendchat, held by Collar <{collar}>")
    );
    // On another channel nothing holds it.
    shows(&mut bot, menu(-7700, &["Yes", "No"]));
    assert_eq!(answered(&mut bot), [vendors(-7700, 0, "Yes")]);
}

#[test]
fn an_answer_after_the_session_was_lost_is_refused() {
    // Scenario "Not connected any more".
    let mut bot = bot(
        full(),
        &[
            "handler ask event dialog:buttons",
            "handler ask action \"\ntry im \\\"Rig Owner\\\" $ev.text\ndialog answer $ev Yes\n\"",
            "handler ask enable",
        ],
    );
    shows(&mut bot, menu(-7700, &["Yes", "No"]));
    // The `im` waits for the grid to find Rig Owner, and meanwhile the
    // session is lost.
    hear(&mut bot, SessionEvent::Lost("kicked".to_string()));
    bot.grid_mut().offline = true;
    finds_rig_owner(&mut bot);
    let lines = bot.take_handler_lines();
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("handler ask: dialog answer 1 Yes refused: ")),
        "{lines:?}"
    );
    // Nothing is sent after the next login.
    bot.grid_mut().offline = false;
    hear(&mut bot, SessionEvent::RegionEntered("Rig".to_string()));
    assert_eq!(answered(&mut bot), []);
    assert_eq!(listed(&mut bot, 1), None);
}

// -------------------------------------------------- ignoring a dialog

/// The handler `strangers`, which ignores the menus of owners not
/// trusted.
const STRANGERS: [&str; 4] = [
    "handler strangers event dialog",
    "handler strangers filter add $ev.object.owner not in $globals.trusted",
    "handler strangers action dialog ignore $ev",
    "handler strangers enable",
];

#[test]
fn the_menus_of_strangers_are_ignored() {
    // Scenario "Menus of strangers".
    let mut bot = bot(full(), &with(&[&TRUSTED, &STRANGERS]));
    shows(&mut bot, johns(-7700, &["Yes", "No"]));
    shows(&mut bot, menu(-7700, &["Yes", "No"]));
    assert_eq!(asked(&mut bot), []);
    let waits = ok(&mut bot, "dialog\tlist");
    assert!(waits.starts_with("2\twaiting\t") && waits.lines().count() == 1, "{waits}");
    assert_eq!(listed(&mut bot, 1), Some(("ignored".to_string(), String::new())));
    let log = commands::take_log();
    assert!(
        log.contains(&format!("handler: dialog ignore: ignored dialog 1 of Box <{JOHNS_BOX}>")),
        "{log:?}"
    );
    assert_eq!(acted(&mut bot), ["strangers on dialog:buttons"]);
}

#[test]
fn an_ignore_is_not_held_back_by_rlv() {
    // Scenario "Not held back by RLV".
    let mut bot = bot(rlv_on(), &with(&[&TRUSTED, &STRANGERS]));
    says(&mut bot, &collar(), "@sendchat=n");
    shows(&mut bot, johns(0, &["Yes", "No"]));
    assert_eq!(listed(&mut bot, 1), Some(("ignored".to_string(), String::new())));
    assert_eq!(answered(&mut bot), []);
}

// ---------------------------------------- a dialog that no longer waits

#[test]
fn a_menu_replaced_before_its_turn_is_not_acted_on() {
    // Scenario "Replaced before its turn".
    let mut bot = bot(
        full(),
        &[
            "handler seat event dialog:buttons",
            "handler seat action \"\nim \\\"Rig Owner\\\" $ev.text\ndialog answer $ev Yes\n\"",
            "handler seat enable",
        ],
    );
    // An earlier menu, on another channel: its action waits for the grid.
    shows(&mut bot, menu(-7701, &["Yes", "No"]));
    // Meanwhile `Vendor` sends its menu twice on one channel.
    shows(&mut bot, menu(-7700, &["Yes", "No"]));
    shows(&mut bot, menu(-7700, &["Yes", "Maybe"]));
    for _ in 0..3 {
        finds_rig_owner(&mut bot);
    }
    assert_eq!(answered(&mut bot), [vendors(-7701, 0, "Yes"), vendors(-7700, 0, "Yes")]);
    assert_eq!(acted(&mut bot), ["seat on dialog:buttons", "seat on dialog:buttons"]);
    assert_eq!(listed(&mut bot, 2), None);
    assert_eq!(listed(&mut bot, 3), Some(("answered".to_string(), "Yes".to_string())));
}

#[test]
fn a_menu_answered_while_the_action_runs_is_refused_to_it() {
    // Scenario "Answered while the action runs".
    let mut bot = bot(
        full(),
        &[
            "handler ask event dialog:buttons",
            "handler ask action \"\nim \\\"Rig Owner\\\" $ev.text\ndialog answer $ev Yes\n\"",
            "handler ask enable",
        ],
    );
    shows(&mut bot, menu(-7700, &["Yes", "No"]));
    assert!(ok(&mut bot, "dialog\tanswer\t1\tNo").contains("answered dialog 1"));
    finds_rig_owner(&mut bot);
    assert_eq!(to_rig_owner(&mut bot), ["Pick a colour"]);
    assert_eq!(answered(&mut bot), [vendors(-7700, 1, "No")]);
    let lines = bot.take_handler_lines();
    assert!(
        lines.contains(&"handler ask: dialog answer 1 Yes refused: dialog 1 was answered".to_string()),
        "{lines:?}"
    );
}

#[test]
fn of_two_handlers_for_one_menu_the_second_leaves_it_alone() {
    // Scenario "Two handlers for one dialog", through the bot.
    let mut bot = bot(
        full(),
        &[
            "handler first event dialog:buttons",
            "handler first action dialog answer $ev Yes",
            "handler first enable",
            "handler second event dialog:buttons",
            "handler second action dialog answer $ev Yes",
            "handler second enable",
        ],
    );
    shows(&mut bot, menu(-7700, &["Yes", "No"]));
    assert_eq!(answered(&mut bot), [vendors(-7700, 0, "Yes")]);
    assert_eq!(bot.take_handler_lines(), ["handler first: acting on dialog:buttons"]);
}

// ------------------------------------------- what a handler's answer causes

#[test]
fn a_handlers_answer_fires_a_closed_event_with_by_handler() {
    // Scenario "A handler's own answer" of "What an action causes", and
    // "Answered by a handler" of "Dialog closed events".
    let mut bot = bot(
        full(),
        &with(&[
            &TRUSTED,
            &SEAT,
            &[
                "handler told event dialog_closed:answered",
                "handler told action im \"Rig Owner\" $ev.answer",
                "handler told enable",
                "handler mine event dialog_closed",
                "handler mine filter add $ev.by == handler",
                "handler mine action im \"Rig Owner\" by a handler: $ev.dialog.object.name",
                "handler mine enable",
            ],
        ]),
    );
    for _ in 0..5 {
        shows(&mut bot, menu(1, &["Red"]));
    }
    shows(&mut bot, menu(-7700, &["Yes", "No"]));
    finds_rig_owner(&mut bot);
    let mut sent = to_rig_owner(&mut bot);
    sent.sort();
    assert_eq!(sent, ["Yes", "by a handler: Vendor"]);
    assert_eq!(answered(&mut bot), [vendors(-7700, 0, "Yes")]);
    assert_eq!(
        acted(&mut bot),
        [
            "seat on dialog:buttons",
            "told on dialog_closed:answered",
            "mine on dialog_closed:answered"
        ]
    );
    // The operator's answer fires `told` and not `mine`.
    assert!(ok(&mut bot, "dialog\tanswer\t5\tRed").contains("answered dialog 5"));
    finds_rig_owner(&mut bot);
    assert_eq!(to_rig_owner(&mut bot), ["Red"]);
    assert_eq!(acted(&mut bot), ["told on dialog_closed:answered"]);
}

#[test]
fn a_handlers_answer_is_in_the_operator_log_as_the_handlers() {
    // Scenarios "A handler's answer" and "Dialog arrives" of "Dialogs
    // appear in the operator log".
    let mut bot = bot(
        full(),
        &[
            "handler seat event dialog:buttons",
            "handler seat action dialog answer $ev Green",
            "handler seat enable",
        ],
    );
    for _ in 0..5 {
        hear(&mut bot, SessionEvent::Dialog(text_box(1)));
    }
    commands::take_log();
    shows(&mut bot, menu(-7700, &["Red", "Green", "Blue"]));
    let log = commands::take_log();
    assert_eq!(log.len(), 3, "{log:?}");
    assert!(log[0].starts_with(&format!(
        "dialog 6 of Vendor <{VENDOR}>, owned by Jane Doe <{JANE}>, on channel -7700: waits"
    )));
    assert_eq!(log[1], "handler seat: acting on dialog:buttons");
    assert_eq!(
        log[2],
        format!("handler: dialog answer: answered dialog 6 of Vendor <{VENDOR}> with \"Green\"")
    );
}

// ------------------------------------------------------- event names

#[test]
fn dialogs_are_for_the_handler_command() {
    // Scenario "Dialogs are for the handler command" of "Event names".
    let mut bot = bot(
        full(),
        &[
            "handler x event dialog:text",
            "handler x action im 1a1a1a1a-1a1a-1a1a-1a1a-1a1a1a1a1a1a x",
            "handler x enable",
            "handler y event dialog",
            "handler y action im 1a1a1a1a-1a1a-1a1a-1a1a-1a1a1a1a1a1a y",
            "handler y enable",
        ],
    );
    assert_eq!(ok(&mut bot, "handler\tlist"), "x\tdialog:text\tenabled\ny\tdialog\tenabled");
    shows(&mut bot, menu(-7700, &["Yes", "No"]));
    hear(&mut bot, SessionEvent::Dialog(text_box(-7701)));
    assert_eq!(acted(&mut bot), ["y on dialog:buttons", "x on dialog:text", "y on dialog:text"]);
    ok(&mut bot, "dialog\tignore\t1");
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    // The names that are no events are refused, with the list of those
    // that are.
    let reason = refused(&mut bot, "handler\tz\tevent\tdialog:menu");
    assert!(
        reason.contains("`dialog:text`") && reason.contains("`dialog_closed:ignored`"),
        "{reason}"
    );
}

// -------------------------------------------------------- the rate limit

#[test]
fn a_script_that_asks_again_after_every_answer_meets_the_rate_limit() {
    let mut bot = bot(
        full(),
        &[
            "handler again event dialog:buttons",
            "handler again action dialog answer $ev Yes",
            "handler again enable",
        ],
    );
    // Every answer brings a new menu, at once.
    for round in 1..=50 {
        shows(&mut bot, menu(-7700, &["Yes", "No"]));
        assert_eq!(answered(&mut bot).len(), 1, "round {round}");
    }
    shows(&mut bot, menu(-7700, &["Yes", "No"]));
    assert_eq!(answered(&mut bot), []);
    assert!(waiting(&mut bot, 51));
    let lines = bot.take_handler_lines();
    assert_eq!(
        lines.last().map(String::as_str),
        Some("handler again: disabled by its rate limit of 50 in 1m; `handler again enable` switches it on again")
    );
    assert!(ok(&mut bot, "handler\tlist").contains("disabled by its rate limit"));
    // A pause keyed by the object answers its first menu only.
    let mut bot = self::bot(
        full(),
        &[
            "handler seat event dialog:buttons",
            "handler seat pause period 1m",
            "handler seat pause key $ev.object",
            "handler seat action dialog answer $ev Yes",
            "handler seat enable",
        ],
    );
    shows(&mut bot, menu(-7700, &["Yes", "No"]));
    shows(&mut bot, menu(-7700, &["Yes", "No"]));
    assert_eq!(answered(&mut bot), [vendors(-7700, 0, "Yes")]);
    assert!(waiting(&mut bot, 2));
    // Another object has a pause of its own.
    shows(&mut bot, johns(-7700, &["Yes", "No"]));
    assert_eq!(answered(&mut bot), [(JOHNS_BOX, -7700, 0, "Yes".to_string())]);
}

// ----------------------------------------------------------- the README

/// An object of Jane Doe's, which carries her UUID, showing a dialog.
fn janes(object: u8, name: &str, text: &str, channel: i32, buttons: &[&str]) -> Received {
    Received {
        object: Uuid::from_bytes([object; 16]),
        object_name: name.into(),
        text: text.into(),
        ..menu(channel, buttons)
    }
}

#[test]
fn the_readmes_handlers_for_dialogs_do_what_the_readme_says() {
    let lines =
        super::requests::readme_block("startup = '''\nglobal trusted type set<Avatar>\nglobal trusted add \"Jane Doe\"\n\nhandler seat");
    assert_eq!(lines.len(), 17, "{lines:?}");
    let mut bot = bot(rlv_on(), &lines);
    let bench = Uuid::from_bytes([0xBE; 16]);
    // The seat of Jane Doe's asks.
    shows(&mut bot, janes(0xBE, "Bench", "Sit here?", -7700, &["Yes", "No"]));
    finds_rig_owner(&mut bot);
    assert_eq!(to_rig_owner(&mut bot), [] as [String; 0]);
    assert_eq!(answered(&mut bot), [(bench, -7700, 0, "Yes".to_string())]);
    let log = commands::take_log();
    assert_eq!(
        log[1..],
        [
            "handler seat: acting on dialog:buttons".to_string(),
            format!("handler: dialog answer: answered dialog 1 of Bench <{bench}> with \"Yes\"")
        ]
    );
    // Her door asks for its code.
    let door = Uuid::from_bytes([0xD0; 16]);
    shows(
        &mut bot,
        janes(0xD0, "Door", "Enter the code", -7701, &[russel_core::dialogs::TEXT_BOX]),
    );
    finds_rig_owner(&mut bot);
    assert_eq!(to_rig_owner(&mut bot), [] as [String; 0]);
    assert_eq!(answered(&mut bot), [(door, -7701, 0, "open sesame".to_string())]);
    // A menu of John Roe's, one of hers without `Yes`, and a text box
    // that asks for no code are left for Rig Owner.
    shows(&mut bot, johns(-7700, &["Yes", "No"]));
    shows(&mut bot, janes(0xBE, "Bench", "Which colour?", -7702, &["Red", "Green"]));
    shows(
        &mut bot,
        janes(0xD0, "Door", "Your name?", -7703, &[russel_core::dialogs::TEXT_BOX]),
    );
    finds_rig_owner(&mut bot);
    assert_eq!(
        to_rig_owner(&mut bot),
        ["Box asks: Pick a colour", "Bench asks: Which colour?", "Door asks: Your name?"]
    );
    assert_eq!(answered(&mut bot), []);
    // A menu whose answer RLV holds back is left for Rig Owner too.
    says(&mut bot, &collar(), "@sendchat=n");
    commands::take_log();
    shows(&mut bot, janes(0xBE, "Bench", "Sit here?", 0, &["Yes", "No"]));
    finds_rig_owner(&mut bot);
    assert_eq!(to_rig_owner(&mut bot), ["Bench asks: Sit here?"]);
    assert_eq!(answered(&mut bot), []);
    assert!(waiting(&mut bot, 6));
    let lines = bot.take_handler_lines();
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("handler seat: dialog answer 6 Yes refused: sendchat, held by Collar <")),
        "{lines:?}"
    );
}
