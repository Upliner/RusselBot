//! What is left of autoreply since it became the event handler
//! `autoreply` (see `handlers` and `Bot::autoreply_form`): the duration
//! form the config, the `autoreply` command and the handlers take, the
//! default pause, and the check of an autoreply text.

use russel_protocol::udp::messages::MAX_TEXT;
use std::time::Duration;

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

/// The pause of a config whose `[autoreply]` table gives none.
pub const DEFAULT_PAUSE: Duration = Duration::from_secs(HOUR);
/// The longest pause.
pub const MAX_PAUSE: Duration = Duration::from_secs(365 * DAY);
/// The duration form, as an error describes it.
pub const DURATION_FORM: &str = "a whole number and a unit for each of d, h, m and s that is needed, in that order and without spaces \
     (`90s`, `30m`, `2h`, `1h30m`), or `0`, at most 365 days";

/// The units of a duration, in the order they are written.
const UNITS: [(char, u64); 4] = [('d', DAY), ('h', HOUR), ('m', MINUTE), ('s', 1)];

/// Reads a duration: `90s`, `30m`, `1h30m`, `0`.
pub fn parse_duration(text: &str) -> Result<Duration, String> {
    let bad = || format!("`{text}` is not a duration: write {DURATION_FORM}");
    if text == "0" {
        return Ok(Duration::ZERO);
    }
    let mut rest = text;
    // The units still allowed: each comes after the one before it.
    let mut units = &UNITS[..];
    let mut total: u64 = 0;
    if rest.is_empty() {
        return Err(bad());
    }
    while !rest.is_empty() {
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits == 0 {
            return Err(bad());
        }
        let number: u64 = rest[..digits].parse().map_err(|_| bad())?;
        let unit = rest[digits..].chars().next().ok_or_else(bad)?;
        let at = units.iter().position(|(name, _)| *name == unit).ok_or_else(bad)?;
        let seconds = number.checked_mul(units[at].1).ok_or_else(bad)?;
        total = total.checked_add(seconds).ok_or_else(bad)?;
        units = &units[at + 1..];
        rest = &rest[digits + unit.len_utf8()..];
    }
    let duration = Duration::from_secs(total);
    if duration > MAX_PAUSE {
        return Err(format!("`{text}` is longer than 365 days; write {DURATION_FORM}"));
    }
    Ok(duration)
}

/// Writes a duration in the form `parse_duration` reads, largest units first.
pub fn format_duration(duration: Duration) -> String {
    let mut left = duration.as_secs();
    if left == 0 {
        return "0".to_string();
    }
    let mut text = String::new();
    for (unit, seconds) in UNITS {
        if left >= seconds {
            text.push_str(&format!("{}{unit}", left / seconds));
            left %= seconds;
        }
    }
    text
}

/// Checks an autoreply text: not blank, and short enough for one instant
/// message.
pub fn check_message(text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("the autoreply text is blank".to_string());
    }
    if text.len() > MAX_TEXT {
        return Err(format!("the autoreply text is {} bytes long; the limit is {MAX_TEXT}", text.len()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn durations_are_read() {
        assert_eq!(parse_duration("90s"), Ok(secs(90)));
        assert_eq!(parse_duration("30m"), Ok(secs(30 * MINUTE)));
        assert_eq!(parse_duration("2h"), Ok(secs(2 * HOUR)));
        assert_eq!(parse_duration("1h30m"), Ok(secs(90 * MINUTE)));
        assert_eq!(parse_duration("1d2h3m4s"), Ok(secs(DAY + 2 * HOUR + 3 * MINUTE + 4)));
        assert_eq!(parse_duration("0"), Ok(Duration::ZERO));
        assert_eq!(parse_duration("0m"), Ok(Duration::ZERO));
        assert_eq!(parse_duration("365d"), Ok(MAX_PAUSE));
    }

    #[test]
    fn malformed_durations_are_refused() {
        for text in ["2 hours", "30", "30m2h", "1h1h", "", "h", "-1h", "1.5h", "2H", " 2h", "2h ", "1w"] {
            let error = parse_duration(text).unwrap_err();
            assert!(error.contains("not a duration"), "{text}: {error}");
        }
        for text in ["400d", "366d", "365d1s", "99999999999999999999d", "18446744073709551615d"] {
            assert!(parse_duration(text).is_err(), "{text}");
        }
        assert!(parse_duration("400d").unwrap_err().contains("365 days"));
    }

    #[test]
    fn durations_are_written_largest_units_first() {
        assert_eq!(format_duration(Duration::ZERO), "0");
        assert_eq!(format_duration(secs(90)), "1m30s");
        assert_eq!(format_duration(secs(2 * HOUR)), "2h");
        assert_eq!(format_duration(secs(DAY + 30 * MINUTE)), "1d30m");
        for text in ["90s", "30m", "1h30m", "1d2h3m4s"] {
            assert_eq!(
                parse_duration(&format_duration(parse_duration(text).unwrap())),
                parse_duration(text)
            );
        }
    }

    #[test]
    fn texts_are_checked() {
        assert!(check_message("Away").is_ok());
        assert!(check_message("Away.\nBack tonight.").is_ok());
        assert!(check_message("  \n").unwrap_err().contains("blank"));
        assert!(check_message(&"x".repeat(MAX_TEXT)).is_ok());
        assert!(check_message(&"x".repeat(MAX_TEXT + 1)).unwrap_err().contains("1023"));
    }
}
