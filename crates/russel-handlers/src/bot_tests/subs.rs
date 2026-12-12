//! Subs driven through a bot: defined by the startup script and by the
//! operator, called from a handler's action, and held to RLV there.

use super::{answers, handling, jane_id, janes};
use crate::bot_tests::movement::{lines, mode, refusals, seated_with, teleport, teleported, HERE};
use crate::bot_tests::requests::{line, readme_block};
use russel_core::bot::testing::{asked, collar, command, hear, looks, ok, refused, run_script, says, script_is_over, send, serve, Around};
use russel_core::bot::Bot;
use russel_core::commands::testing::Call;
use russel_core::commands::{SAY, SHOUT};
use russel_core::config::testing::{full, rlv_on};
use russel_core::config::Config;
use russel_core::control::{Request, Response};
use russel_protocol::session::SessionEvent;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

/// The sub `hello`, and `greet`, which calls it for each message.
const SCRIPT: &str = "sub hello who:Avatar
  im $params.who hello
end sub
handler greet event im:avatar
handler greet action call hello $ev.sender
handler greet enable
";

#[test]
fn a_sub_of_the_startup_script_called_by_a_handler() {
    // Scenario "A sub block".
    let mut bot = handling(full(), SCRIPT);
    assert_eq!(ok(&mut bot, &line("sub list")), "hello who:Avatar");
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), [(jane_id(), "hello".to_string())]);
    // Defined by the operator: in the log as a change.
    assert_eq!(
        ok(&mut bot, "sub\twave\twho:Avatar\tim $params.who wave"),
        "sub wave: defined, 1 command"
    );
    assert_eq!(ok(&mut bot, &line("sub list")), "hello who:Avatar\nwave who:Avatar");
}

#[test]
fn a_call_held_back_by_rlv() {
    // Scenario "Held back by RLV".
    let mut bot = handling(rlv_on(), SCRIPT);
    says(&mut bot, &collar(), "@sendim=n");
    bot.take_handler_lines();
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), []);
    let lines = bot.take_handler_lines();
    let refused = lines
        .iter()
        .find(|line| line.contains("refused"))
        .unwrap_or_else(|| panic!("{lines:?}"));
    assert!(
        refused.starts_with("handler greet: hello: line 1: im ") && refused.contains("sendim"),
        "{refused}"
    );
}

// -------------------------------------------------- calls of the operator

/// `goto` takes the avatar to `Club`, `twice` says two lines, `slow`
/// says `done` five seconds after it is called, and `hello` greets an
/// avatar.
const OPERATOR: [&str; 14] = [
    "global boss type Avatar",
    "global mode type string",
    "global mode set loud",
    "sub goto",
    "  tp 128 128 25 Club",
    "end sub",
    "sub twice",
    "  say one",
    "  say two",
    "end sub",
    "sub slow",
    "  sleep 5s",
    "  say done",
    "end sub",
];

/// A bot seated in `Target` with the subs of `OPERATOR` and `hello`.
fn calling(config: Config) -> Bot {
    let mut script = lines(&OPERATOR, &["sub hello who:Avatar", "  im $params.who hello", "end sub"]);
    script.push(String::new());
    seated_with(config, &script).0
}

/// The operator's command `line`, fields split at tabs, sent at `now`.
fn send_at(bot: &mut Bot, line: &str, now: Instant) -> Receiver<Response> {
    let (reply, answer) = mpsc::channel();
    let request = Request::decode(line.as_bytes()).unwrap();
    let _ = bot.control(request, reply, now);
    answer
}

/// What the avatar said in local chat since the last look.
fn said(bot: &mut Bot) -> Vec<String> {
    let calls = asked(bot);
    let said = calls.into_iter().filter_map(|call| match call {
        Call::Say(_, _, text) => Some(text),
        _ => None,
    });
    said.collect()
}

#[test]
fn a_call_by_the_operator_refused_by_rlv() {
    // Scenario "Refused by RLV" of "A call by the operator".
    let mut bot = calling(rlv_on());
    says(&mut bot, &collar(), "@tploc=n");
    asked(&mut bot);
    let reason = refused(&mut bot, "call\tgoto");
    assert!(
        reason.starts_with("goto: line 1: tp 128 128 25 Club refused: ") && reason.contains("tploc"),
        "{reason}"
    );
    assert!(reason.contains("`rslbot ctl rlv mode override`"), "{reason}");
    assert_eq!(asked(&mut bot), []);
    // The operator's refusal is no handler's line.
    assert_eq!(refusals(&mut bot), Vec::<String>::new());
}

#[test]
fn a_call_that_is_the_exempt_command_of_an_override() {
    // Scenario "Exempt" of "A call by the operator".
    let mut bot = calling(rlv_on());
    says(&mut bot, &collar(), "@tploc=n");
    asked(&mut bot);
    ok(&mut bot, "rlv\tmode\toverride");
    let answer = send(&mut bot, "call\tgoto");
    assert!(asked(&mut bot).contains(&teleport("Club", HERE)));
    assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: on"));
    teleported(&mut bot, "Club");
    assert!(matches!(answer.try_recv(), Ok(Response::Ok(_))));
}

#[test]
fn a_call_changes_the_placement_mode_as_the_operator_s_commands_do() {
    // Scenario "Manual after a teleport" of "A call by the operator".
    let mut bot = calling(full());
    let answer = send(&mut bot, "goto");
    assert!(asked(&mut bot).contains(&teleport("Club", HERE)));
    // Answered once the avatar is there, as the operator's `tp` is.
    assert!(answer.try_recv().is_err());
    teleported(&mut bot, "Club");
    assert!(matches!(answer.try_recv(), Ok(Response::Ok(_))));
    assert_eq!(mode(&mut bot), "manual");
}

#[test]
fn the_answer_of_a_call_is_the_answers_of_its_commands() {
    // Scenario "Two answers" of "The answer of a call by the operator".
    let mut bot = calling(full());
    let answer = command(&mut bot, "call\ttwice");
    assert_eq!(said(&mut bot), ["one", "two"]);
    assert!(matches!(answer, Response::Ok(_)), "{answer:?}");
}

#[test]
fn a_spawned_call_is_answered_at_once() {
    // Scenario "Spawned" of "The answer of a call by the operator".
    let mut bot = calling(full());
    assert_eq!(ok(&mut bot, "spawn\tcall\tgoto"), "spawned");
    assert!(asked(&mut bot).contains(&teleport("Club", HERE)));
}

#[test]
fn a_global_as_the_argument_of_a_call_at_top_level() {
    // Scenario "A global as an argument" of "Values in a call at top
    // level".
    let mut bot = calling(full());
    ok(&mut bot, &format!("global\tboss\tset\t{}", jane_id()));
    let answer = command(&mut bot, "call\thello\t$globals.boss");
    assert!(matches!(answer, Response::Ok(_)), "{answer:?}");
    // The operator's message, no automatic one.
    assert_eq!(asked(&mut bot), [Call::Im(jane_id(), "hello".to_string())]);
    // No event and no parameters there.
    let reason = refused(&mut bot, "call\thello\t$ev.sender");
    assert!(reason.contains("`$ev`") && reason.contains("no event"), "{reason}");
    let reason = refused(&mut bot, "call\thello\t$params.who");
    assert!(reason.contains("`$params`"), "{reason}");
}

#[test]
fn a_word_that_is_no_command_and_no_sub() {
    let mut bot = calling(full());
    let reason = refused(&mut bot, "dance");
    assert!(reason.contains("dance"), "{reason}");
    let reason = refused(&mut bot, "call\tdance");
    assert!(reason.contains("there is no sub `dance`"), "{reason}");
}

#[test]
fn a_sub_called_from_the_page_is_answered_when_it_ends() {
    // Scenario "In a sub called from the page" of `command-timing`.
    let mut bot = calling(full());
    let start = Instant::now();
    let answer = send_at(&mut bot, "call\tslow", start);
    serve(&mut bot, start + Duration::from_millis(4999));
    assert_eq!(said(&mut bot), Vec::<String>::new());
    assert!(answer.try_recv().is_err());
    serve(&mut bot, start + Duration::from_secs(5));
    assert_eq!(said(&mut bot), ["done"]);
    assert!(matches!(answer.try_recv(), Ok(Response::Ok(_))));
}

// ------------------------------------------------ if blocks at top level

/// The bot seated, the global `mode` set to `mode`, and `block` after
/// that in the startup script.
fn with_mode(config: Config, mode: &str, block: &[&str]) -> Bot {
    let set = format!("global mode set {mode}");
    let mut script = lines(&OPERATOR[1..2], &[set.as_str()]);
    script.extend(block.iter().map(|line| line.to_string()));
    script.push(String::new());
    seated_with(config, &script).0
}

/// What the avatar said or shouted in local chat since the last look.
fn chat(bot: &mut Bot) -> Vec<(u8, String)> {
    let calls = asked(bot);
    let said = calls.into_iter().filter_map(|call| match call {
        Call::Say(_, kind, text) => Some((kind, text)),
        _ => None,
    });
    said.collect()
}

#[test]
fn an_if_block_in_the_startup_script() {
    // Scenario "In the startup script" of "An if block at top level".
    let block = ["if $globals.mode == quiet", "  say ready", "else", "  shout ready", "end if"];
    let mut bot = with_mode(full(), "quiet", &block);
    while run_script(&mut bot) {}
    assert!(script_is_over(&bot));
    let said = chat(&mut bot);
    assert_eq!(said, [(SAY, "ready".to_string())]);
    let mut bot = with_mode(full(), "loud", &block);
    while run_script(&mut bot) {}
    assert_eq!(chat(&mut bot), [(SHOUT, "ready".to_string())]);
}

#[test]
fn an_if_block_on_the_control_socket() {
    // Scenarios "Sent as one argument" and "Words of a condition" of "An
    // if block on the control socket".
    let mut bot = with_mode(full(), "quiet", &[]);
    let answer = command(&mut bot, "if\t$globals.mode == quiet\\nsay ready\\nelse\\nshout ready");
    assert!(matches!(answer, Response::Ok(_)), "{answer:?}");
    assert_eq!(chat(&mut bot), [(SAY, "ready".to_string())]);
    let reason = Request::decode(b"if\t$globals.mode\t==\tquiet").unwrap_err();
    assert!(reason.contains("rslbot ctl"), "{reason}");
    assert_eq!(chat(&mut bot), []);
}

#[test]
fn a_top_level_condition_reads_the_bot_s_own_avatar() {
    // Scenario "The bot's own avatar" of "What a top-level condition
    // reads".
    let mut bot = with_mode(full(), "quiet", &[]);
    let answer = command(&mut bot, "if\t$me.state.sitting != none\\nstand");
    assert!(matches!(answer, Response::Ok(_)), "{answer:?}");
    assert!(asked(&mut bot).contains(&Call::Stand));
    hear(&mut bot, SessionEvent::Standing);
    looks(&mut bot, Some(Around::standing("Target", HERE)));
    asked(&mut bot);
    assert_eq!(ok(&mut bot, "if\t$me.state.sitting != none\\nstand"), "no branch was taken");
    assert_eq!(asked(&mut bot), []);
}

#[test]
fn a_top_level_condition_has_no_event() {
    // Scenario "An event at top level" of "What a top-level condition
    // reads".
    let mut bot = with_mode(full(), "quiet", &[]);
    let reason = refused(&mut bot, "if\t$ev.text == hello\\nsay hi");
    assert!(
        reason.contains("`$ev`") && reason.contains("an `if` block outside a body") && reason.contains("no event"),
        "{reason}"
    );
    assert_eq!(chat(&mut bot), []);
}

#[test]
fn the_answer_of_a_top_level_if_block() {
    // Scenarios "No branch taken" and "Refused in a branch" of "The
    // answer of a top-level if block".
    let mut bot = with_mode(rlv_on(), "loud", &[]);
    assert_eq!(ok(&mut bot, "if\t$globals.mode == quiet\\nsay ready"), "no branch was taken");
    says(&mut bot, &collar(), "@tploc=n");
    asked(&mut bot);
    let reason = refused(&mut bot, "if\t$globals.mode == loud\\nsay going\\ntp 128 128 25 Club");
    assert!(
        reason.starts_with("line 3 of the block: tp 128 128 25 Club refused: ") && reason.contains("tploc"),
        "{reason}"
    );
    // A command checked as the block is sent.
    let reason = refused(&mut bot, "if\t$globals.mode == loud\\nsya ready");
    assert!(reason.contains("sya"), "{reason}");
}

#[test]
fn the_readme_s_calls_and_if_blocks_of_your_own() {
    // The startup script of "Calls and if blocks of your own" in the
    // README.
    let block = readme_block("global mode type string\nglobal mode set quiet\nsub twice\n");
    assert_eq!(block.len(), 12, "{block:?}");
    let mut script = lines(&block, &[]);
    script.push(String::new());
    let mut bot = seated_with(full(), &script).0;
    while run_script(&mut bot) {}
    assert!(script_is_over(&bot));
    let said = chat(&mut bot);
    let said: Vec<_> = said.iter().map(|(kind, text)| (*kind, text.as_str())).collect();
    assert_eq!(said, [(SAY, "ready"), (SAY, "one"), (SAY, "two")]);
    // At the prompt, and spawned.
    assert_eq!(ok(&mut bot, "spawn\tcall\ttwice"), "spawned");
    assert_eq!(chat(&mut bot).len(), 2);
}

#[test]
fn a_lookup_of_the_operator_s_call_that_fails() {
    // The line of a failed lookup names no handler.
    let mut bot = calling(full());
    ok(
        &mut bot,
        "sub\tnamed\tav:Avatar\tif $params.av.name == \"Jane Doe\"\n  say yes\nend if",
    );
    let answer = send(&mut bot, &format!("call\tnamed\t{}", jane_id()));
    assert_eq!(russel_core::bot::testing::name_lookups(&mut bot), [jane_id()]);
    assert!(answer.try_recv().is_err());
    russel_core::bot::testing::names_failed(&mut bot, &[jane_id()], Instant::now());
    let lines = bot.take_handler_lines();
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("control: lookup of `$params.av.name` failed: ")),
        "{lines:?}"
    );
    assert!(matches!(answer.try_recv(), Ok(Response::Ok(_))));
    assert_eq!(chat(&mut bot), []);
}
