//! Handlers for `timer` driven through a bot with the handlers of
//! `russel_handlers::all` on a stand-in for the simulator: the bot's
//! deadline is a timer's moment, before the login too, an action without
//! a session, a handler written in Rust that wants `timer`, and the rate
//! limit.

use super::movement::arrive;
use super::{acted, handling, rslbot};
use russel_core::bot::testing::{asked, attachments_due, bot_with, hear, next_deadline, ok, pass, recorded, requests_due};
use russel_core::bot::Bot;
use russel_core::commands::testing::{Call, FakeGrid};
use russel_core::config::testing::{full, script};
use russel_core::config::{Config, Persist};
use russel_core::handler::testing::recording;
use russel_protocol::session::SessionEvent;
use std::time::{Duration, Instant};

const TICK: &str = "handler tick event timer\nhandler tick rate pace 1m\nhandler tick action say tick";

/// The lines said on channel 0 since the last look.
pub(super) fn said(bot: &mut Bot) -> Vec<String> {
    let calls = asked(bot);
    calls
        .into_iter()
        .filter_map(|call| match call {
            Call::Say(0, _, text) => Some(text),
            _ => None,
        })
        .collect()
}

/// The full config with no seat held and nothing persisted, so that no
/// sit is tried again and the timer's is the bot's only deadline.
pub(super) fn quiet() -> Config {
    Config {
        sit: None,
        persist: Persist::Off,
        ..full()
    }
}

/// A bot in `Target` on a simulator that takes everything, with the
/// handlers of `script`, and nothing it did so far left to look at.
pub(super) fn in_target(script: &str) -> Bot {
    let mut bot = handling(quiet(), script);
    arrive(&mut bot, "Target");
    // The main loop's turn after the arrival: the Current Outfit folder,
    // which the stand-in does not keep, is not waited for.
    attachments_due(&mut bot, Instant::now());
    asked(&mut bot);
    bot.take_handler_lines();
    bot
}

/// Wakes the bot at each of its deadlines, as its main loop does, until
/// a scripted handler acts: the moment it woke for that, and the lines
/// the handlers wrote then.
fn until_acted(bot: &mut Bot) -> (Instant, Vec<String>) {
    for _ in 0..100 {
        let wake = next_deadline(bot).expect("a deadline");
        requests_due(bot, wake);
        attachments_due(bot, wake);
        recorded(bot);
        pass(bot, wake);
        let lines = bot.take_handler_lines();
        if lines.iter().any(|line| line.contains(": acting on ")) {
            return (wake, lines);
        }
    }
    panic!("no handler acts");
}

#[test]
fn the_bots_deadline_is_the_timers_moment() {
    let mut bot = in_target(TICK);
    let before = Instant::now();
    assert_eq!(ok(&mut bot, "handler\ttick\tenable"), "handler tick: enabled");
    let after = Instant::now();
    let minute = Duration::from_secs(60);
    // The bot wakes at the timer's moment, and the avatar says its line.
    let (wake, lines) = until_acted(&mut bot);
    assert!(before + minute <= wake && wake <= after + minute, "{:?}", wake - before);
    assert_eq!(lines, ["handler tick: acting on timer"]);
    assert_eq!(said(&mut bot), ["tick"]);
    // And again a pace later.
    let (next, _) = until_acted(&mut bot);
    assert_eq!(next, wake + minute);
    assert_eq!(said(&mut bot), ["tick"]);
}

#[test]
fn before_the_login() {
    // Scenario "Before the login": the startup script makes and enables
    // the handler, and the bot has not logged in.
    let before = Instant::now();
    let mut bot = rslbot(Config {
        startup: script(
            "handler tick event timer\n\
             handler tick rate pace 1m\n\
             handler tick filter add $me.online == false\n\
             handler tick action try say early\n\
             handler tick enable",
        ),
        ..quiet()
    });
    bot.startup_head(Instant::now()).unwrap();
    let after = Instant::now();
    let minute = Duration::from_secs(60);
    let wake = next_deadline(&bot).expect("a deadline");
    assert!(
        before + minute <= wake && wake <= after + minute,
        "{:?}",
        wake.checked_duration_since(before)
    );
    pass(&mut bot, wake);
    let lines = bot.take_handler_lines();
    assert_eq!(lines[0], "handler tick: acting on timer");
    // The `try say` is refused, as the control socket refuses it.
    assert_eq!(lines[1], "handler tick: say early refused: the avatar is not connected to a region");
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(ok(&mut bot, "handler\tlist"), "tick\ttimer\tenabled");
    assert_eq!(next_deadline(&bot), Some(wake + minute));
}

#[test]
fn without_a_session() {
    // Scenario "Without a session", with the line the README quotes.
    let mut bot = in_target(
        "handler hourly event timer\n\
         handler hourly rate pace 1m\n\
         handler hourly action say Still here.\n\
         handler hourly enable",
    );
    bot.grid_mut().offline = true;
    hear(&mut bot, SessionEvent::Lost("You have been logged off the grid: bye".to_string()));
    bot.take_handler_lines();
    let (wake, lines) = until_acted(&mut bot);
    let refused = "handler hourly: say Still here. refused: the avatar is not connected to a region";
    assert_eq!(lines, ["handler hourly: acting on timer", refused]);
    let readme: &'static str = include_str!("../../../../README.md");
    assert!(readme.contains(&format!("  ```\n  {refused}\n  ```")));
    assert_eq!(said(&mut bot), [] as [String; 0]);
    // The handler stays enabled, and the next event comes a pace after.
    assert_eq!(
        ok(&mut bot, "handler\thourly\tshow").lines().next(),
        Some("handler hourly: enabled")
    );
    let (next, _) = until_acted(&mut bot);
    assert_eq!(next, wake + Duration::from_secs(60));
}

#[test]
fn a_handler_written_in_rust_is_handed_no_timer_event() {
    // Scenario "A handler written in Rust" of "Timer event".
    let config = Config {
        startup: script(&format!("{TICK}\nhandler tick enable")),
        ..quiet()
    };
    let mut handlers = crate::all(&config);
    let (handler, got) = recording("rust", &["timer"]);
    handlers.push(handler);
    let mut bot = bot_with(config, handlers);
    bot.set_grid(FakeGrid::default());
    bot.startup_head(Instant::now()).unwrap();
    let began = Instant::now();
    arrive(&mut bot, "Target");
    for minute in 1..=3 {
        pass(&mut bot, began + Duration::from_secs(60 * minute));
    }
    assert_eq!(acted(&mut bot).iter().filter(|line| *line == "tick on timer").count(), 3);
    assert_eq!(said(&mut bot), ["tick", "tick", "tick"]);
    // It wants `timer`, and was handed none of the three.
    assert_eq!(got.events(), []);
}

#[test]
fn a_pace_of_a_second_meets_the_rate_limit() {
    let mut bot = in_target(
        "handler tick event timer\n\
         handler tick rate pace 1s\n\
         handler tick action say tick\n\
         handler tick enable",
    );
    let start = next_deadline(&bot).expect("a deadline");
    for second in 0..51 {
        pass(&mut bot, start + Duration::from_secs(second));
    }
    let lines = bot.take_handler_lines();
    let acting = lines.iter().filter(|line| *line == "handler tick: acting on timer").count();
    assert_eq!(acting, 50, "{lines:?}");
    assert_eq!(
        lines.last().map(String::as_str),
        Some("handler tick: disabled by its rate limit of 50 in 1m; `handler tick enable` switches it on again")
    );
    assert_eq!(said(&mut bot).len(), 50);
    assert_eq!(ok(&mut bot, "handler\tlist"), "tick\ttimer\tdisabled by its rate limit of 50 in 1m");
}
