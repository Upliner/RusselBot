//! A handler set up by the startup script with a block, whose action
//! makes and enables a timer with a block of its own.

use super::janes;
use super::timer::{in_target, said};
use russel_core::bot::testing::{attachments_due, hear, next_deadline, pass, recorded, requests_due};
use russel_core::bot::Bot;
use std::time::Duration;

/// The startup script of the proposal.
const SCRIPT: &str = "handler test event im
handler test filter add $ev.text == \"start\"
handler test action
    say \"starting timer\"
    handler timer1 event timer
    handler timer1 rate pace 1m
    handler timer1 action
       say \"tick tock\"
       sleep 1s
       say \"tock tick\"
    end action
    handler timer1 enable
end action
handler test enable
";

/// Wakes the bot at each of its deadlines, as its main loop does, until
/// the avatar says a line: the moment it woke for that, and the lines.
fn wake(bot: &mut Bot) -> (std::time::Instant, Vec<String>) {
    for _ in 0..100 {
        let wake = next_deadline(bot).expect("a deadline");
        requests_due(bot, wake);
        attachments_due(bot, wake);
        recorded(bot);
        pass(bot, wake);
        let lines = said(bot);
        if !lines.is_empty() {
            return (wake, lines);
        }
    }
    panic!("nothing is said");
}

#[test]
fn the_readme_gives_the_script() {
    let readme: &'static str = include_str!("../../../../README.md");
    assert!(
        readme.contains(&format!("```\n{SCRIPT}```\n")),
        "README, \"Handlers that make handlers\""
    );
}

#[test]
fn the_startup_script_with_blocks_starts_a_timer() {
    let mut bot = in_target(SCRIPT);
    hear(&mut bot, janes("hello"));
    assert_eq!(said(&mut bot), Vec::<String>::new());
    hear(&mut bot, janes("start"));
    assert_eq!(said(&mut bot), ["starting timer"]);
    let lines = bot.take_handler_lines();
    assert!(lines.contains(&"handler test: handler timer1: enabled".to_string()), "{lines:?}");
    // A minute later the timer says its first line, and a second after
    // that its second.
    let (first, lines) = wake(&mut bot);
    assert_eq!(lines, ["tick tock"]);
    let (second, lines) = wake(&mut bot);
    assert_eq!(second - first, Duration::from_secs(1));
    assert_eq!(lines, ["tock tick"]);
    // And each minute again.
    let (third, lines) = wake(&mut bot);
    assert_eq!(third - first, Duration::from_secs(60));
    assert_eq!(lines, ["tick tock"]);
}
