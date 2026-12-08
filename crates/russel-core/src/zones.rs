//! Time zones, and a moment as the calendar and the clock of one show it.
//! `UTC` and an offset are worked out here with no crate; `SLT`, `local`
//! and a zone by name need the time zone database, which the feature
//! `timezones` brings in through `jiff`. A build without it refuses them.

use russel_protocol::log::{civil, Civil};

/// The names of the days of the week, from Monday, as `Weekday` has them.
pub const WEEKDAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

/// The forms a zone has, as an error says them.
pub const ZONE_FORMS: &str = "a zone is `UTC`, `SLT`, `local`, an offset such as `+01:00` or a name such as `Europe/Warsaw`";

/// The form of an offset, as an error says it.
const OFFSET_FORM: &str = "an offset is `+HH:MM` or `-HH:MM`, with HH from 00 to 23 and MM from 00 to 59, as `+01:00`";

/// The zone `SLT` stands for: the time of Second Life.
#[cfg(feature = "timezones")]
const SLT: &str = "America/Los_Angeles";

/// A time zone, read from the word that writes it.
#[derive(Debug, Clone)]
pub struct Zone(Kind);

#[derive(Debug, Clone)]
enum Kind {
    Utc,
    /// Seconds east of UTC.
    Offset(i64),
    /// `SLT`, `local` or a zone by name, as the database has it.
    #[cfg(feature = "timezones")]
    Database(jiff::tz::TimeZone),
}

/// A moment in a zone: its calendar and clock, and the day of the week.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub civil: Civil,
    /// One of `WEEKDAYS`.
    pub weekday: &'static str,
}

impl Zone {
    /// Reads a zone: `UTC`, `SLT` and `local` exactly so; a word that
    /// starts with `+` or `-` is an offset or nothing; any other word is
    /// a name for the database. `local` is the zone the host is set to
    /// as it is read.
    pub fn read(word: &str) -> Result<Zone, String> {
        if word.is_empty() {
            return Err(format!("the empty word is no time zone: {ZONE_FORMS}"));
        }
        if word == "UTC" {
            return Ok(Zone(Kind::Utc));
        }
        if word.starts_with(['+', '-']) {
            return offset(word)
                .map(|seconds| Zone(Kind::Offset(seconds)))
                .ok_or_else(|| format!("`{word}` is no time zone: {OFFSET_FORM}"));
        }
        // What looks like an offset written another way is none, and no
        // name of the database either.
        if word.starts_with(|c: char| c.is_ascii_digit()) {
            return Err(format!("`{word}` is no time zone: {OFFSET_FORM}, with its sign"));
        }
        if word.strip_prefix("UTC").is_some_and(|rest| rest.starts_with(['+', '-'])) {
            return Err(format!("`{word}` is no time zone: `UTC` is written alone, and {OFFSET_FORM}"));
        }
        database(word)
    }

    /// The moment `seconds` since 1970 as the calendar and the clock of
    /// this zone show it. `None` for a moment too far off to be shown.
    pub fn local_time(&self, seconds: u64) -> Option<LocalTime> {
        let seconds = i64::try_from(seconds).ok()?;
        match &self.0 {
            Kind::Utc => Some(at(seconds)),
            Kind::Offset(east) => Some(at(seconds.checked_add(*east)?)),
            #[cfg(feature = "timezones")]
            Kind::Database(zone) => {
                let moment = jiff::Timestamp::from_second(seconds).ok()?;
                let shown = zone.to_datetime(moment);
                Some(LocalTime {
                    civil: Civil {
                        year: i64::from(shown.year()),
                        month: shown.month() as u8,
                        day: shown.day() as u8,
                        hour: shown.hour() as u8,
                        minute: shown.minute() as u8,
                        second: shown.second() as u8,
                    },
                    weekday: WEEKDAYS[shown.weekday().to_monday_zero_offset() as usize],
                })
            }
        }
    }
}

/// The moment `word` writes the zone of, read in it: absent where the
/// word is no zone, or is `local` and the host has lost its zone.
pub fn local_time(word: &str, seconds: u64) -> Option<LocalTime> {
    Zone::read(word).ok()?.local_time(seconds)
}

/// A count of seconds, already in the zone, as the calendar and the clock
/// show it. 1970-01-01 was a Thursday.
fn at(seconds: i64) -> LocalTime {
    let days = seconds.div_euclid(86_400);
    LocalTime {
        civil: civil(seconds),
        weekday: WEEKDAYS[(days + 3).rem_euclid(7) as usize],
    }
}

/// The seconds east of UTC of `+HH:MM` or `-HH:MM`.
fn offset(word: &str) -> Option<i64> {
    let b = word.as_bytes();
    let digits = |range: std::ops::Range<usize>| -> Option<i64> {
        let part = word.get(range)?;
        part.bytes().all(|b| b.is_ascii_digit()).then(|| part.parse().ok())?
    };
    if b.len() != 6 || b[3] != b':' {
        return None;
    }
    let (hours, minutes) = (digits(1..3)?, digits(4..6)?);
    if hours > 23 || minutes > 59 {
        return None;
    }
    let east = hours * 3_600 + minutes * 60;
    Some(if b[0] == b'-' { -east } else { east })
}

/// `SLT`, `local` or a name, without the database: refused.
#[cfg(not(feature = "timezones"))]
fn database(word: &str) -> Result<Zone, String> {
    Err(format!(
        "`{word}` needs the time zone database, and this `rslbot` was built without the feature `timezones`: it reads \
         `UTC` and an offset such as `-08:00` only"
    ))
}

/// `SLT`, `local` or a name, through the database.
#[cfg(feature = "timezones")]
fn database(word: &str) -> Result<Zone, String> {
    use jiff::tz::{self, TimeZone};
    let zone = match word {
        "local" => TimeZone::try_system().map_err(|_| {
            "`local`: the host the bot runs on names no time zone the time zone database has; write the zone out, as \
             `UTC`, an offset such as `-08:00` or a name such as `Europe/Warsaw`"
                .to_string()
        })?,
        "SLT" => by_name(tz::db(), word, SLT)?,
        name => by_name(tz::db(), word, name)?,
    };
    Ok(Zone(Kind::Database(zone)))
}

/// The zone `name` in `db`, which `word` wrote. The error says whether
/// the database has no such name or the host has no database at all.
#[cfg(feature = "timezones")]
fn by_name(db: &jiff::tz::TimeZoneDatabase, word: &str, name: &str) -> Result<jiff::tz::TimeZone, String> {
    db.get(name).map_err(|_| match db.available().next() {
        None => format!(
            "`{word}`: the host the bot runs on has no time zone database, so no `SLT` and no zone by name; a zone \
             here is `UTC` or an offset such as `-08:00`"
        ),
        Some(_) => format!("`{word}` is no time zone the time zone database has: {ZONE_FORMS}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Seconds since 1970 of a moment in UTC.
    fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64) -> u64 {
        // Days-from-civil, as `log::parse_timestamp` has it.
        let y = if month <= 2 { year - 1 } else { year };
        let era = y.div_euclid(400);
        let yoe = y.rem_euclid(400);
        let mp = (month + 9) % 12;
        let doy = (153 * mp + 2) / 5 + day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        let days = era * 146_097 + doe - 719_468;
        (days * 86_400 + hour * 3_600 + minute * 60 + second) as u64
    }

    fn parts(zone: &str, seconds: u64) -> LocalTime {
        Zone::read(zone).unwrap().local_time(seconds).unwrap()
    }

    fn hm(zone: &str, seconds: u64) -> (u8, u8) {
        let civil = parts(zone, seconds).civil;
        (civil.hour, civil.minute)
    }

    #[test]
    fn the_parts_of_a_moment() {
        let shown = parts("UTC", utc(2026, 12, 8, 16, 30, 5));
        let Civil {
            year,
            month,
            day,
            hour,
            minute,
            second,
        } = shown.civil;
        assert_eq!((year, month, day, hour, minute, second), (2026, 12, 8, 16, 30, 5));
        assert_eq!(shown.weekday, "tue");
    }

    #[test]
    fn another_day_in_another_zone() {
        let moment = utc(2026, 12, 8, 23, 30, 0);
        let east = parts("+01:00", moment);
        assert_eq!((east.civil.day, east.civil.hour, east.civil.minute), (9, 0, 30));
        assert_eq!(east.weekday, "wed");
        let here = parts("UTC", moment);
        assert_eq!((here.civil.day, here.weekday), (8, "tue"));
    }

    #[test]
    fn another_year_in_another_zone() {
        let shown = parts("+01:00", utc(2026, 12, 31, 23, 30, 0));
        assert_eq!((shown.civil.year, shown.civil.month, shown.civil.day), (2027, 1, 1));
        assert_eq!(shown.weekday, "fri");
    }

    #[test]
    fn the_last_day_of_february() {
        let shown = parts("UTC", utc(2028, 2, 29, 12, 0, 0));
        assert_eq!((shown.civil.month, shown.civil.day, shown.weekday), (2, 29, "tue"));
    }

    #[test]
    fn an_offset_all_year() {
        let december = utc(2026, 12, 8, 16, 30, 0);
        assert_eq!(hm("+05:30", december), (22, 0));
        assert_eq!(hm("-08:00", december), (8, 30));
        // No summer time.
        assert_eq!(hm("-08:00", utc(2026, 7, 1, 16, 30, 0)), (8, 30));
    }

    #[test]
    fn either_side_of_an_offsets_midnight() {
        // 23:59 and 00:00 at `-08:00`.
        let before = parts("-08:00", utc(2026, 12, 9, 7, 59, 0));
        assert_eq!(
            (before.civil.day, before.civil.hour, before.civil.minute, before.weekday),
            (8, 23, 59, "tue")
        );
        let after = parts("-08:00", utc(2026, 12, 9, 8, 0, 0));
        assert_eq!(
            (after.civil.day, after.civil.hour, after.civil.minute, after.weekday),
            (9, 0, 0, "wed")
        );
        // West of UTC, the epoch is the day before it.
        let first = parts("-08:00", 0);
        assert_eq!((first.civil.year, first.civil.day, first.weekday), (1969, 31, "wed"));
    }

    #[test]
    fn offsets_and_words_that_are_none() {
        for (word, form) in [
            ("+1", "`+HH:MM`"),
            ("01:00", "`+HH:MM`"),
            ("+24:00", "`+HH:MM`"),
            ("+01:60", "`+HH:MM`"),
            ("+1:00", "`+HH:MM`"),
            ("UTC+1", "`+HH:MM`"),
            ("", "`UTC`, `SLT`, `local`"),
        ] {
            let error = Zone::read(word).unwrap_err();
            assert!(error.contains(&format!("`{word}`")) || word.is_empty(), "{word}: {error}");
            assert!(error.contains(form), "{word}: {error}");
        }
        assert!(Zone::read("").unwrap_err().contains("the empty word"));
        assert!(Zone::read("-00:00").is_ok());
        assert!(Zone::read("+23:59").is_ok());
    }

    #[cfg(not(feature = "timezones"))]
    #[test]
    fn without_the_feature_the_database_zones_are_refused() {
        for word in ["SLT", "local", "Europe/Warsaw"] {
            let error = Zone::read(word).unwrap_err();
            for named in [&format!("`{word}`"), "`timezones`", "`UTC`", "`-08:00`"] {
                assert!(error.contains(named), "{word}: {error}");
            }
        }
    }

    #[cfg(feature = "timezones")]
    mod database {
        use super::*;

        #[test]
        fn second_life_time() {
            let december = utc(2026, 12, 8, 16, 30, 0);
            assert_eq!(hm("SLT", december), (8, 30));
            assert_eq!(hm("America/Los_Angeles", december), (8, 30));
            // Summer time: an hour later by the clock.
            assert_eq!(hm("SLT", utc(2026, 7, 1, 16, 30, 0)), (9, 30));
        }

        #[test]
        fn a_named_zone() {
            assert_eq!(hm("Europe/Warsaw", utc(2026, 12, 8, 16, 30, 0)), (17, 30));
            assert_eq!(hm("Europe/Warsaw", utc(2026, 7, 1, 16, 30, 0)), (18, 30));
        }

        #[test]
        fn second_life_time_is_los_angeles_all_year() {
            for month in 1..=12 {
                for day in [1, 15] {
                    let moment = utc(2026, month, day, 9, 45, 0);
                    assert_eq!(parts("SLT", moment), parts("America/Los_Angeles", moment), "2026-{month}-{day}");
                }
            }
            // Either side of the night the clock goes forward, 8 March 2026
            // at 02:00 there (10:00 UTC).
            assert_eq!(hm("SLT", utc(2026, 3, 8, 9, 59, 0)), (1, 59));
            assert_eq!(hm("SLT", utc(2026, 3, 8, 10, 0, 0)), (3, 0));
            // And the night it goes back, 1 November 2026: 01:30 twice.
            assert_eq!(hm("SLT", utc(2026, 11, 1, 8, 30, 0)), (1, 30));
            assert_eq!(hm("SLT", utc(2026, 11, 1, 9, 30, 0)), (1, 30));
        }

        #[test]
        fn local_is_the_hosts_zone() {
            let host = jiff::tz::TimeZone::try_system().expect("the host has a time zone");
            for moment in [utc(2026, 12, 8, 16, 30, 0), utc(2026, 7, 1, 16, 30, 0)] {
                let shown = host.to_datetime(jiff::Timestamp::from_second(moment as i64).unwrap());
                let local = parts("local", moment);
                assert_eq!(
                    (local.civil.day, local.civil.hour, local.civil.minute),
                    (shown.day() as u8, shown.hour() as u8, shown.minute() as u8)
                );
            }
        }

        #[test]
        fn no_time_zone() {
            for word in ["Mars/Olympus", "+1", "01:00", "+24:00", "+01:60"] {
                assert!(Zone::read(word).is_err(), "{word}");
            }
            let error = Zone::read("Mars/Olympus").unwrap_err();
            assert!(error.contains("`Mars/Olympus`"), "{error}");
            assert!(error.contains(ZONE_FORMS), "{error}");
        }

        #[test]
        fn no_such_name_and_no_database_are_told_apart() {
            let missing = by_name(jiff::tz::db(), "Mars/Olympus", "Mars/Olympus").unwrap_err();
            assert!(missing.contains("the time zone database has"), "{missing}");
            let none = by_name(&jiff::tz::TimeZoneDatabase::none(), "SLT", SLT).unwrap_err();
            assert!(none.contains("`SLT`") && none.contains("has no time zone database"), "{none}");
            assert!(none.contains("`-08:00`"), "{none}");
        }
    }
}
