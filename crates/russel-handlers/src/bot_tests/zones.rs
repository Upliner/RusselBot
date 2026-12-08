//! A time in a zone through a bot with the handlers of
//! `russel_handlers::all` on a stand-in for the simulator: a `timer`
//! handler on the hour of the clock, `show` through the control socket,
//! a zone that is none in the startup script, and a list of the type
//! `Weekday`.

use super::rslbot;
use super::timer::{in_target, quiet, said};
use russel_core::bot::testing::{attachments_due, next_deadline, ok, pass, recorded, refused, requests_due};
use russel_core::bot::wall_clock;
use russel_core::bot::Bot;
use russel_core::config::testing::script;
use russel_core::config::Config;
use std::time::{Duration, Instant};

/// The handler `tick`, which says `tick` on the hour `$params.h` of UTC,
/// with the zone written in quotes.
fn on_the_hour(hour: u64) -> String {
    format!(
        "handler tick event timer\n\
         handler tick rate pace 1m\n\
         handler tick param h type int\n\
         handler tick param h set {hour}\n\
         handler tick filter add $ev.time.zone(\"UTC\").hour == $params.h\n\
         handler tick action say tick\n\
         handler tick enable"
    )
}

/// The hour of UTC by the wall clock.
fn hour_now() -> u64 {
    wall_clock() / 3600 % 24
}

/// Wakes the bot at each of its deadlines for `span` from now, as its
/// main loop does; the lines said on channel 0 meanwhile.
fn wakes(bot: &mut Bot, span: Duration) -> Vec<String> {
    let until = Instant::now() + span;
    while let Some(wake) = next_deadline(bot).filter(|wake| *wake <= until) {
        requests_due(bot, wake);
        attachments_due(bot, wake);
        recorded(bot);
        pass(bot, wake);
    }
    said(bot)
}

#[test]
fn a_timer_on_the_hour_of_the_clock() {
    // Read again where the hour turned meanwhile.
    for _ in 0..2 {
        let hour = hour_now();
        let mut bot = in_target(&on_the_hour(hour));
        // The pace is a minute: one event, and not yet a second.
        let lines = wakes(&mut bot, Duration::from_secs(90));
        if hour_now() != hour {
            continue;
        }
        assert_eq!(lines, ["tick"]);
        // An hour off, it does not say it.
        let mut bot = in_target(&on_the_hour((hour + 1) % 24));
        assert_eq!(wakes(&mut bot, Duration::from_secs(150)), [] as [String; 0]);
        return;
    }
    panic!("the hour turned twice");
}

#[test]
fn show_gives_the_zone_without_quotes() {
    let mut bot = in_target(&on_the_hour(8));
    let shown = ok(&mut bot, "handler\ttick\tshow");
    assert!(shown.contains("filter:\n  1. $ev.time.zone(UTC).hour == $params.h\n"), "{shown}");
}

#[test]
fn a_zone_that_is_none_in_the_startup_script() {
    // As any refused command of the head of the script: a mistake in the
    // config, with its line, and no such test.
    let text = "handler tick event timer\nhandler tick filter add $ev.time.zone(Mars/Olympus).hour == 8\n";
    let mut bot = rslbot(Config {
        startup: script(text),
        ..quiet()
    });
    let error = bot.startup_head(Instant::now()).unwrap_err();
    assert_eq!(error.line, 2);
    assert!(error.reason.contains("`Mars/Olympus`"), "{}", error.reason);
    let shown = ok(&mut bot, "handler\ttick\tshow");
    assert!(shown.contains("\nfilter: none\n"), "{shown}");
}

#[test]
fn a_list_of_weekdays() {
    let mut bot = in_target("");
    assert_eq!(
        ok(&mut bot, "global\tworkdays\ttype\tset<Weekday>"),
        "global workdays: made, of the type set<Weekday>"
    );
    ok(&mut bot, "global\tworkdays\tadd\tmon");
    let reason = refused(&mut bot, "global\tworkdays\tadd\tmonday");
    assert!(reason.contains("`monday`") && reason.contains("`Weekday`"), "{reason}");
    for day in ["mon", "tue", "wed", "thu", "fri", "sat", "sun"] {
        assert!(reason.contains(&format!("`{day}`")), "{reason}");
    }
}
