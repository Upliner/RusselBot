//! Variables driven through a bot with all three handlers of
//! `russel_handlers::all`: the `global` command and where it works, a
//! startup script that makes variables, one written for the lists, and a
//! global changed while a handler reads it.

use super::{answers, handling, jane_id, janes, rslbot};
use crate::bot_tests::autoaccept::{john, lure, Rig};
use crate::bot_tests::requests::line;
use russel_core::bot::testing::{bot, bot_with, hear, ok, refused};
use russel_core::commands::testing::Call;
use russel_core::commands::{self};
use russel_core::config::testing::{full, rlv_on, script};
use russel_core::config::Config;
use std::time::Instant;

// ------------------------------------------ where the global command works

#[test]
fn the_global_command_works_between_logins_and_every_change_is_logged() {
    // Scenario "Between logins" of "Where the global command works".
    let handlers = crate::all(&full());
    let mut bot = bot_with(full(), handlers);
    commands::take_log();
    assert_eq!(
        ok(&mut bot, &line("global trusted type set<Avatar>")),
        "global trusted: made, of the type set<Avatar>"
    );
    assert_eq!(
        ok(&mut bot, &line("global trusted add \"Jane Doe\"")),
        "global trusted: added 1 value; it holds 1 value"
    );
    ok(&mut bot, &line("global trusted add jane.doe"));
    ok(&mut bot, &line("global trusted remove \"John Roe\""));
    ok(&mut bot, &line("global greeting type string"));
    ok(&mut bot, &line("global greeting set Hello"));
    // Scenario "The globals".
    assert_eq!(ok(&mut bot, "global"), "trusted\tset<Avatar>\t1\ngreeting\tstring\tHello");
    assert_eq!(ok(&mut bot, &line("global trusted show")), "trusted\tset<Avatar>\t1\njane doe");
    ok(&mut bot, &line("global trusted clear"));
    ok(&mut bot, &line("global trusted delete"));
    ok(&mut bot, &line("global greeting delete"));
    // Every change is in the operator log, and what only shows is not.
    assert_eq!(
        commands::take_log(),
        [
            "control: global trusted: made, of the type set<Avatar>",
            "control: global trusted: added 1 value; it holds 1 value",
            "control: global trusted: nothing added; it holds 1 value",
            "control: global trusted: nothing removed; it holds 1 value",
            "control: global greeting: made, of the type string",
            "control: global greeting = Hello",
            "control: global trusted: cleared of 1 value; its type is still set<Avatar>",
            "control: global trusted: deleted",
            "control: global greeting: deleted",
        ]
    );
    // A refusal is logged as one, and changes nothing.
    let reason = refused(&mut bot, &line("global trusted show"));
    assert_eq!(commands::take_refusals(), [format!("control: global refused: {reason}")]);
    // Scenario "No globals".
    assert_eq!(ok(&mut bot, "global"), "there are no globals");
    // None of it moved the avatar or touched what is held.
    assert!(!bot.is_manual());
}

#[test]
fn the_parameters_of_a_handler_are_no_globals() {
    // Scenario "Parameters are not listed" of "Global command".
    let mut bot = rslbot(full());
    for text in [
        "handler tp event request:tp",
        "handler tp param trusted type set<Avatar>",
        "handler tp param trusted add \"Jane Doe\"",
    ] {
        ok(&mut bot, &line(text));
    }
    assert_eq!(ok(&mut bot, "global"), "there are no globals");
    assert_eq!(ok(&mut bot, &line("handler tp param")), "trusted\tset<Avatar>\t1");
}

#[test]
fn the_global_command_is_never_refused_by_rlv_and_leaves_an_override_in_force() {
    // Scenario "Override kept".
    let handlers = crate::all(&rlv_on());
    let mut bot = bot_with(rlv_on(), handlers);
    ok(&mut bot, "rlv\tcmd\t@sendim=n,recvim=n,sendchat=n,tplure=n");
    ok(&mut bot, "rlv\tmode\toverride");
    for text in [
        "global",
        "global trusted type set<Avatar>",
        "global trusted add \"Jane Doe\"",
        "global trusted show",
        "global trusted remove jane.doe",
        "global trusted clear",
        "global trusted delete",
    ] {
        ok(&mut bot, &line(text));
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override"), "{text}");
    }
    // A refused one leaves it in force too.
    refused(&mut bot, &line("global trusted show"));
    commands::take_refusals();
    assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override"));
}

#[test]
fn variables_are_not_saved() {
    // Scenario "Not saved": a bot started again with the same config has
    // the variables its startup script makes.
    let config = || Config {
        startup: script("global trusted type set<Avatar>\nglobal trusted add \"Jane Doe\"\n"),
        ..full()
    };
    let start = || {
        let handlers = crate::all(&config());
        let mut bot = bot_with(config(), handlers);
        bot.startup_head(Instant::now()).unwrap();
        bot
    };
    let mut bot = start();
    ok(&mut bot, &line("global trusted add \"John Roe\""));
    ok(&mut bot, &line("global other type string"));
    assert_eq!(ok(&mut bot, "global"), "trusted\tset<Avatar>\t2\nother\tstring\t(no value)");
    let mut again = start();
    assert_eq!(ok(&mut again, "global"), "trusted\tset<Avatar>\t1");
    assert_eq!(ok(&mut again, &line("global trusted show")), "trusted\tset<Avatar>\t1\njane doe");
}

#[test]
fn a_bot_without_handlers_refuses_the_global_command() {
    // Scenario "A bot without handlers".
    let mut bot = bot(full());
    for text in ["global", "global trusted type set<Avatar>", "global trusted show"] {
        let reason = refused(&mut bot, &line(text));
        assert!(reason.contains("`global`") && reason.contains("no handler"), "{reason}");
    }
}

// -------------------------------------------------- the startup script

#[test]
fn a_global_from_the_start_is_what_a_handler_answers_with() {
    // Scenario "A global from the start" of "Setting commands run before
    // the first login".
    let script = "global greeting type string\nglobal greeting set Hello there\n\
                  handler greet event im:avatar\nhandler greet action im $ev.sender $globals.greeting\n\
                  handler greet enable\n";
    let mut bot = handling(full(), script);
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), [(jane_id(), "Hello there".to_string())]);
    // Another value is read by the next firing.
    ok(&mut bot, &line("global greeting set Good evening"));
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), [(jane_id(), "Good evening".to_string())]);
}

#[test]
fn a_script_written_for_the_lists_stops_the_bot_with_its_line() {
    // Scenario "A script written for the lists", and the old forms of
    // `param` and of a list after `in`: each stops the bot as a config
    // error, with the line and the words of its error.
    // A line the reading of the script refuses stops it there already;
    // one it reads stops at the head of the script.
    let head = |text: &str| match russel_core::startup::parse(text) {
        Err(error) => error,
        Ok(_) => {
            let mut bot = rslbot(Config {
                startup: script(text),
                ..full()
            });
            bot.startup_head(Instant::now()).unwrap_err()
        }
    };
    let error = head("# the lists\nlist trusted type Avatar\n");
    assert_eq!(error.line, 2);
    assert!(
        error.reason.contains("`global NAME FORM`") && error.reason.contains("`handler NAME param PARAM FORM`"),
        "{}",
        error.reason
    );
    let error = head("handler greet event im:avatar\nhandler greet param add message string\n");
    assert_eq!(error.line, 2);
    assert!(
        error.reason.contains("`add` is a form and no name") && error.reason.contains("`handler greet param message type string`"),
        "{}",
        error.reason
    );
    let error = head("handler tp event request:tp\nhandler tp filter add $ev.sender in trusted\n");
    assert_eq!(error.line, 2);
    assert!(
        error.reason.contains("`$params.trusted`") && error.reason.contains("`$globals.trusted`"),
        "{}",
        error.reason
    );
}

// ------------------------------------------- a global a handler reads

#[test]
fn a_global_changed_while_a_handler_reads_it_is_read_at_the_next_offer() {
    // Scenario "Changed while in use" of "A variable an enabled handler
    // reads", through the control socket.
    let mut rig = Rig::rslbot(full());
    for text in [
        "global trusted type set<Avatar>",
        "global trusted add \"Jane Doe\"",
        "handler tp event request:tp",
        "handler tp filter add $ev.sender in $globals.trusted",
        "handler tp action accept $ev",
        "handler tp enable",
    ] {
        ok(&mut rig.bot, &line(text));
    }
    rig.told();
    rig.offer(john(), "John Roe", lure(1));
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.waiting().len(), 1);
    ok(&mut rig.bot, &line("global trusted add \"John Roe\""));
    rig.offer(john(), "John Roe", lure(2));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(2))]);
    // Scenario "A global in use": `delete` names the handler.
    let reason = refused(&mut rig.bot, &line("global trusted delete"));
    assert!(reason.contains("`tp`") && reason.contains("`handler tp disable`"), "{reason}");
}
