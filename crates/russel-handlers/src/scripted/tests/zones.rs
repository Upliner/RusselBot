//! A time in a zone: `zone(ZONE)` after a `time`, how a zone is written
//! and when it is refused, what may follow it, a `localtime` as a whole,
//! and what a build without the feature `timezones` reads. The `timer`
//! events carry the moment the test gives them.

use super::*;
use russel_core::zones;
#[cfg(feature = "timezones")]
use russel_core::zones::Zone;

/// Seconds since 1970 of a moment in UTC.
fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> u64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    (days * 86_400 + hour * 3_600 + minute * 60) as u64
}

/// Jane Doe's message, handed over at `time`.
fn from_jane(time: u64) -> Event {
    let source = russel_protocol::session::Source::Avatar {
        id: jane(),
        name: "Jane Doe".to_string(),
    };
    events::im(&message(source, "hi"), &nobody, time)
}

/// Jane Doe's message that the grid stored at `sent_at` and handed over
/// at `time`.
fn stored_at(sent_at: u64, time: u64) -> Event {
    let source = russel_protocol::session::Source::Avatar {
        id: jane(),
        name: "Jane Doe".to_string(),
    };
    let mut stored = message(source, "earlier");
    stored.sent_at = Some(sent_at as u32);
    events::im(&stored, &nobody, time)
}

impl Rig {
    /// Makes `name` for `event` with these lines of `handler` after it,
    /// and an action that writes to Jane Doe, and enables it.
    fn zoned(&mut self, name: &str, event: &str, lines: &[&str]) {
        self.ok(&format!("{name} event {event}"));
        for line in lines {
            self.ok(&format!("{name} {line}"));
        }
        self.ok(&format!("{name} action im jane.doe seen"));
        self.ok(&format!("{name} enable"));
    }

    /// Whether the handlers write to Jane Doe for `event`.
    fn writes(&mut self, event: &Event) -> bool {
        self.fire(event);
        self.count() == 1
    }

    /// The `timer` events carry `time` from now on, and the clock moves a
    /// minute on; the lines said, with the handlers that said them.
    fn tick_at(&mut self, time: u64) -> Vec<(String, String)> {
        self.handlers.wall = Some(time);
        self.now += Duration::from_secs(60);
        self.carry_out();
        self.spoken().into_iter().map(|(handler, _, _, text)| (handler, text)).collect()
    }

    /// What `enable` of `name`, made for `event` with `lines`, answers.
    fn refused(&mut self, name: &str, event: &str, lines: &[&str]) -> String {
        self.ok(&format!("{name} event {event}"));
        for line in lines {
            self.ok(&format!("{name} {line}"));
        }
        if !lines.iter().any(|line| line.starts_with("action")) {
            self.ok(&format!("{name} action im jane.doe seen"));
        }
        if event == "timer" {
            self.ok(&format!("{name} rate pace 1m"));
        }
        self.err(&format!("{name} enable"))
    }
}

/// A zone of the database where the build has one, and an offset where
/// it has not: for the scenarios that only ask for some zone.
const SOME_ZONE: &str = if cfg!(feature = "timezones") { "SLT" } else { "-08:00" };

// ------------------------------------------------------ how a zone is written

#[test]
fn with_quotes_and_without() {
    // Scenario "With quotes and without" of "How a zone is written".
    let mut rig = Rig::new();
    rig.ok("morning event timer");
    rig.ok(r#"morning filter add $ev.time.zone("UTC").hour == 8"#);
    let quoted = rig.ok("morning show");
    assert!(quoted.contains("filter:\n  1. $ev.time.zone(UTC).hour == 8\n"), "{quoted}");
    rig.ok("plain event timer");
    rig.ok("plain filter add $ev.time.zone(UTC).hour == 8");
    assert_eq!(rig.ok("plain show"), quoted.replace("morning", "plain"));
    // Quotes that reach the handlers, as a word of its own keeps them.
    assert_eq!(Word::read(r#"$ev.time.zone("UTC").hour"#), Word::read("$ev.time.zone(UTC).hour"));
    assert_eq!(
        Word::read(r#"$ev.time.zone("UTC").hour"#).unwrap().to_string(),
        "$ev.time.zone(UTC).hour"
    );
}

#[test]
fn an_offset_as_the_zone() {
    // Scenario "An offset as the zone".
    let mut rig = Rig::new();
    rig.ok("morning event timer");
    rig.ok("morning rate pace 1m");
    assert_eq!(
        rig.ok("morning filter add $ev.time.zone(+01:00).hour == 8"),
        "handler morning: test 1: $ev.time.zone(+01:00).hour == 8"
    );
    rig.ok("morning action say Good morning");
    rig.ok("morning enable");
    assert_eq!(rig.tick_at(utc(2026, 12, 8, 7, 15)), [line("morning", "Good morning")]);
    assert_eq!(rig.tick_at(utc(2026, 12, 8, 8, 15)), [] as [(String, String); 0]);
}

#[test]
fn no_such_zone() {
    // Scenario "No such zone".
    let mut rig = Rig::new();
    rig.ok("morning event timer");
    let before = rig.ok("morning show");
    let reason = rig.err("morning filter add $ev.time.zone(Mars/Olympus).hour == 8");
    assert!(reason.contains("`Mars/Olympus`"), "{reason}");
    if cfg!(feature = "timezones") {
        assert!(reason.contains(zones::ZONE_FORMS), "{reason}");
    }
    assert_eq!(rig.ok("morning show"), before);
}

#[test]
fn an_offset_that_is_none() {
    // Scenario "An offset that is none".
    let mut rig = Rig::new();
    rig.ok("morning event timer");
    let before = rig.ok("morning show");
    for zone in ["+1", "+24:00"] {
        let reason = rig.err(&format!("morning filter add $ev.time.zone({zone}).hour == 8"));
        assert!(reason.contains(&format!("`{zone}`")) && reason.contains("`+HH:MM`"), "{reason}");
    }
    assert_eq!(rig.ok("morning show"), before);
}

#[test]
fn a_value_as_the_zone() {
    // Scenario "A value as the zone".
    let mut rig = Rig::new();
    rig.ok("morning event timer");
    let reason = rig.err("morning filter add $ev.time.zone($params.tz).hour == 8");
    assert!(reason.contains("written out"), "{reason}");
}

#[test]
fn nothing_between_the_brackets() {
    // Scenario "Nothing between the brackets".
    let mut rig = Rig::new();
    rig.ok("morning event timer");
    let reason = rig.err("morning filter add $ev.time.zone().hour == 8");
    assert!(reason.contains("`zone()` takes a zone between its brackets"), "{reason}");
}

#[test]
fn a_zone_in_an_expression() {
    // Scenario "A zone in an expression".
    let mut rig = Rig::new();
    rig.ok("night event timer");
    let written = format!("not ( $ev.time.zone({SOME_ZONE}).hour >= 6 and $ev.time.zone({SOME_ZONE}).hour < 22 )");
    assert_eq!(
        rig.ok(&format!("night filter expression {written}")),
        format!("handler night: expression 1: {written}")
    );
    let shown = rig.ok("night show");
    assert!(shown.contains(&format!("filter:\n  1. {written}\n")), "{shown}");
    let handler = rig.handlers.list.iter().find(|handler| handler.name == "night").unwrap();
    assert_eq!(handler.filter.len(), 1);
    assert_eq!(handler.filter[0].tests().len(), 2);
    // A local time as a whole before `is null` is one word too.
    rig.ok("night filter expression $ev.time.zone(UTC) is null or $ev.time.zone(UTC).hour < 6");
    assert!(rig
        .ok("night show")
        .contains("\n  2. $ev.time.zone(UTC) is null or $ev.time.zone(UTC).hour < 6\n"));
}

#[test]
fn a_zone_in_a_pause_key_and_in_an_action() {
    // Scenario "A zone in a pause key and in an action".
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    let before = rig.ok("greet show");
    for line in [
        "greet pause key $ev.time.zone(Nowhere).day",
        "greet action say $ev.time.zone(Nowhere).hour",
    ] {
        let reason = rig.err(line);
        assert!(reason.contains("`Nowhere`"), "{line}: {reason}");
    }
    assert_eq!(rig.ok("greet show"), before);
}

// --------------------------------------------------------- a time in a zone

#[cfg(feature = "timezones")]
#[test]
fn once_a_day_at_eight() {
    // Scenario "Once a day at eight": by the time of Second Life, 08:00
    // is 16:00 UTC in December and 15:00 UTC in July.
    for (month, eight) in [(12, 16), (7, 15)] {
        let mut rig = Rig::new();
        rig.ok("morning event timer");
        rig.set(&[
            "morning rate pace 1m",
            "morning filter add $ev.time.zone(SLT).hour == 8",
            "morning pause period 1h",
            "morning action say Good morning",
            "morning enable",
        ]);
        let mut said = Vec::new();
        // A minute from 07:58 to 09:02 by the clock of Second Life.
        let from = utc(2026, month, 8, eight - 1, 58);
        for minute in 0..=64 {
            let time = from + 60 * minute;
            for found in rig.tick_at(time) {
                said.push((time, found));
            }
        }
        assert_eq!(
            said,
            [(utc(2026, month, 8, eight, 0), line("morning", "Good morning"))],
            "month {month}"
        );
    }
}

#[cfg(feature = "timezones")]
#[test]
fn at_night() {
    // Scenario "At night": `local` where the host is set to Warsaw, and
    // the zone named where it is not.
    let (december, july) = (utc(2026, 12, 8, 12, 0), utc(2026, 7, 1, 12, 0));
    let host = Zone::read("local").expect("the host has a time zone");
    let warsaw = Zone::read("Europe/Warsaw").unwrap();
    let in_warsaw = [december, july]
        .iter()
        .all(|time| host.local_time(*time) == warsaw.local_time(*time));
    let zone = if in_warsaw { "local" } else { "Europe/Warsaw" };
    let mut rig = Rig::new();
    rig.zoned(
        "night",
        "im:avatar",
        &[&format!(
            "filter expression $ev.time.zone({zone}).hour >= 22 or $ev.time.zone({zone}).hour < 6"
        )],
    );
    assert!(rig.writes(&from_jane(utc(2026, 12, 8, 21, 30))), "22:30 in Warsaw");
    assert!(!rig.writes(&from_jane(utc(2026, 12, 8, 12, 0))), "13:00 in Warsaw");
}

#[test]
fn working_days() {
    // Scenario "Working days".
    let mut rig = Rig::new();
    rig.zoned(
        "work",
        "im:avatar",
        &[
            "param workdays type set<Weekday>",
            "param workdays add mon tue wed thu fri",
            "filter add $ev.time.zone(UTC).weekday in $params.workdays",
        ],
    );
    let refused = rig.err("work param workdays add monday");
    assert!(refused.contains("`monday`") && refused.contains("`Weekday`"), "{refused}");
    assert!(rig.writes(&from_jane(utc(2026, 12, 8, 12, 0))), "Tuesday");
    assert!(!rig.writes(&from_jane(utc(2026, 12, 12, 12, 0))), "Saturday");
}

#[test]
fn a_part_as_a_pause_key() {
    // Scenario "A part as a pause key".
    let mut rig = Rig::new();
    rig.zoned(
        "greet",
        "im:avatar",
        &["pause key $ev.sender $ev.time.zone(UTC).day", "pause period 1d"],
    );
    assert!(rig.writes(&from_jane(utc(2026, 12, 8, 10, 0))), "10:00 on the 8th");
    rig.later(5 * 3600);
    assert!(!rig.writes(&from_jane(utc(2026, 12, 8, 15, 0))), "15:00 on the 8th");
    rig.later(18 * 3600);
    assert!(rig.writes(&from_jane(utc(2026, 12, 9, 9, 0))), "09:00 on the 9th");
}

#[test]
fn a_moment_other_than_the_events_own() {
    // Scenarios "A moment other than the event's own" and "An absent
    // moment".
    let now = utc(2026, 12, 8, 12, 0);
    let mut rig = Rig::new();
    rig.zoned("early", "im", &["filter add $ev.sent_at.zone(UTC).hour < 6"]);
    assert!(rig.writes(&stored_at(utc(2026, 12, 8, 3, 15), now)));
    assert!(!rig.writes(&from_jane(now)));
    let mut rig = Rig::new();
    rig.zoned("live", "im", &["filter add $ev.sent_at.zone(UTC) is null"]);
    assert!(rig.writes(&from_jane(now)));
    assert!(!rig.writes(&stored_at(utc(2026, 12, 8, 3, 15), now)));
}

// ------------------------------------------------------ a local time as a whole

#[test]
fn compared_as_a_whole() {
    // Scenario "Compared as a whole".
    let mut rig = Rig::new();
    let reason = rig.refused("whole", "im", &["filter add $ev.time.zone(UTC) == $ev.sent_at.zone(UTC)"]);
    assert!(reason.contains("`localtime`"), "{reason}");
    rig.zoned("parts", "im", &["filter add $ev.time.zone(UTC).day == $ev.sent_at.zone(UTC).day"]);
    assert_eq!(rig.state("parts"), "enabled");
}

#[test]
fn as_a_pause_key_or_an_argument() {
    // Scenario "As a pause key or an argument".
    let mut rig = Rig::new();
    let reason = rig.refused("keyed", "im:avatar", &["pause key $ev.time.zone(UTC)"]);
    assert!(reason.contains("`localtime`"), "{reason}");
    let reason = rig.refused("told", "im:avatar", &["action im $ev.sender $ev.time.zone(UTC)"]);
    assert!(reason.contains("`localtime`"), "{reason}");
}

#[test]
fn an_hour_written_as_a_word() {
    // Scenario "An hour written as a word".
    let mut rig = Rig::new();
    let reason = rig.refused("morning", "timer", &["filter add $ev.time.zone(UTC).hour == eight"]);
    assert!(reason.contains("`eight`") && reason.contains("`int`"), "{reason}");
}

#[test]
fn a_weekday_has_no_order() {
    // Scenario "A weekday has no order".
    let mut rig = Rig::new();
    let reason = rig.refused("early", "timer", &["filter add $ev.time.zone(UTC).weekday < sat"]);
    assert!(reason.contains("a `Weekday`") && reason.contains("no order"), "{reason}");
}

#[test]
fn a_day_of_the_week() {
    // Scenario "A day of the week" of `bot-events`.
    let mut rig = Rig::new();
    rig.ok("weekend event timer");
    rig.set(&[
        "weekend rate pace 1m",
        "weekend filter add $ev.time.zone(UTC).weekday == sat",
        "weekend action say Weekend",
    ]);
    assert_eq!(rig.ok("weekend enable"), "handler weekend: enabled");
    let reason = rig.refused("weekday", "timer", &["filter add $ev.time.zone(UTC).weekday == saturday"]);
    assert!(reason.contains("`saturday`") && reason.contains("`Weekday`"), "{reason}");
}

// ------------------------------------- what zone() may follow, and what follows it

#[test]
fn not_a_time() {
    // Scenario "Not a time".
    let mut rig = Rig::new();
    let reason = rig.refused("x", "im", &["filter add $ev.text.zone(UTC).hour == 8"]);
    assert!(reason.contains("`string`") && reason.contains("`time`"), "{reason}");
}

#[test]
fn a_part_without_a_zone() {
    // Scenario "A part without a zone".
    let mut rig = Rig::new();
    rig.ok("x event timer");
    assert_eq!(rig.ok("x filter add $ev.time.hour == 8"), "handler x: test 1: $ev.time.hour == 8");
    let reason = rig.refused("y", "timer", &["filter add $ev.time.hour == 8"]);
    assert!(reason.contains("a `time` has no `hour`") && reason.contains("`zone()`"), "{reason}");
    assert!(reason.contains("`$ev.time.zone(UTC).hour`"), "{reason}");
}

#[test]
fn no_such_part() {
    // Scenario "No such part".
    let mut rig = Rig::new();
    let reason = rig.refused("x", "timer", &["filter add $ev.time.zone(UTC).week == 50"]);
    assert!(reason.contains("`week`") && reason.contains("`localtime`"), "{reason}");
}

#[test]
fn a_zone_of_a_local_time() {
    // Scenario "A zone of a local time".
    let mut rig = Rig::new();
    let test = format!("filter add $ev.time.zone(UTC).zone({SOME_ZONE}).hour == 8");
    let reason = rig.refused("x", "timer", &[&test]);
    assert!(reason.contains("`localtime`") && reason.contains("`time`"), "{reason}");
}

#[test]
fn after_a_part() {
    // Scenario "After a part".
    let mut rig = Rig::new();
    let reason = rig.refused("x", "timer", &["filter add $ev.time.zone(UTC).hour.minute == 8"]);
    assert!(reason.contains("`minute`"), "{reason}");
    let reason = rig.refused("y", "timer", &["filter add $ev.time.zone(UTC).quick() is null"]);
    assert!(reason.contains("`quick()`"), "{reason}");
}

#[cfg(feature = "timezones")]
#[test]
fn a_part_of_a_time_in_a_zone() {
    // Scenario "A part of a time in a zone" of "Values in a command".
    let mut rig = Rig::new();
    rig.ok("morning event timer");
    rig.set(&[
        "morning rate pace 1m",
        "morning filter add $ev.time.zone(SLT).hour == 8",
        "morning action say Good morning",
    ]);
    assert_eq!(rig.ok("morning enable"), "handler morning: enabled");
}

// ------------------------------------------------------- a build without the feature

#[cfg(not(feature = "timezones"))]
#[test]
fn without_the_feature() {
    // Scenario "Without the feature" of "Time zones a build has".
    let mut rig = Rig::new();
    rig.ok("morning event timer");
    let before = rig.ok("morning show");
    for zone in ["SLT", "local", "Europe/Warsaw"] {
        let reason = rig.err(&format!("morning filter add $ev.time.zone({zone}).hour == 8"));
        for named in ["`timezones`", "`UTC`", "`-08:00`"] {
            assert!(reason.contains(named), "{zone}: {reason}");
        }
    }
    assert_eq!(rig.ok("morning show"), before);
}

#[cfg(not(feature = "timezones"))]
#[test]
fn what_it_still_reads() {
    // Scenario "What it still reads".
    let mut rig = Rig::new();
    rig.ok("morning event timer");
    rig.set(&[
        "morning rate pace 1m",
        "morning filter add $ev.time.zone(-08:00).hour == 8",
        "morning filter add $ev.time.zone(UTC).weekday == mon",
        "morning action say Good morning",
        "morning enable",
    ]);
    // Monday 2026-12-07 at 16:00 UTC is 08:00 at `-08:00`.
    assert_eq!(rig.tick_at(utc(2026, 12, 7, 16, 0)), [line("morning", "Good morning")]);
    assert_eq!(rig.tick_at(utc(2026, 12, 8, 16, 0)), [] as [(String, String); 0], "a Tuesday");
    assert_eq!(rig.tick_at(utc(2026, 12, 7, 17, 0)), [] as [(String, String); 0], "09:00");
}

fn line(handler: &str, text: &str) -> (String, String) {
    (handler.to_string(), text.to_string())
}

#[test]
fn an_hour_cannot_be_said_as_text_yet() {
    // A part is an `int`, and `say` asks for a `string`.
    let mut rig = Rig::new();
    let reason = rig.refused("hour", "timer", &["action say $ev.time.zone(UTC).hour"]);
    assert_eq!(
        reason,
        "the action of `hour`: `say $ev.time.zone(UTC).hour`: `$ev.time.zone(UTC).hour` is an `int`, and a `string` \
         is asked for there"
    );
}
