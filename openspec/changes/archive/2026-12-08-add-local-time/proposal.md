# Proposal

## Why

A handler can act because time has passed, and cannot ask what time it is. A `timer` event carries `time`, a moment that only another moment can be compared with: nothing reads the hour, the day or the day of the week off it. So "say good morning at eight", "answer differently at night" and "only on working days" cannot be written. `docs/events.md` lists "a time of day and the parts of a `time` as values" among what waits, and the README says of timers that there is no time of day.

The parts of a moment depend on where the clock stands. The bot writes every log in UTC and knows no time zone; an operator thinks in the time of the host, and Second Life schedules everything in its own, SLT, which has summer time.

## What Changes

- **A method `zone(ZONE)` of a `time`.** `$ev.time.zone(SLT)` is that moment as the calendar and the clock of the zone show it, a value of the new type `localtime`. It follows any `time`: the `time` of every event, `sent_at` of a stored message.
- **A new type, `localtime`.** It has the fields `year`, `month`, `day`, `hour`, `minute` and `second`, each an `int`, and `weekday`. It is read through its fields, as a `Vector` is: `$ev.time.zone(SLT).hour == 8`. Each part stands wherever a value of its type may: in a test, in an expression, as a pause key.
- **A new enum, `Weekday`:** `mon`, `tue`, `wed`, `thu`, `fri`, `sat`, `sun`. A list can have it as its type, so `$ev.time.zone(local).weekday in workdays` reads a list the operator made.
- **How a zone is written.** `UTC`; `SLT`, the time of Second Life; `local`, the zone the host is set to; an offset, `+01:00` or `-08:00`; or a name of the time zone database, `Europe/Warsaw`. It is written out between the brackets, with double quotes or without, and is no `$` value. `SLT`, `local` and a named zone follow summer time; `UTC` and an offset have none.
- **A `time` has no parts of its own.** `$ev.time.hour` is refused with an error naming `zone()`: the zone is always written where the clock is read.
- **Checked where it is written.** A zone that is none is refused by the command that writes it, as a method that is none is; `zone()` after a value that is no `time`, and anything but one field after it, is refused by `enable`.
- **A Cargo feature `timezones`, on by default.** It brings in the one crate that knows time zones and summer time (`jiff`). A build without it reads `UTC` and offsets by the bot's own arithmetic, and refuses `SLT`, `local` and every named zone with an error naming the feature.

Not in this change: a zone as a `$` value or a parameter; a default zone in the config; a `time` or a `localtime` written out, and so "before 08:30" as one comparison; a `localtime` as text in an action, which waits with the casts; a week of the year or a day of the year; arithmetic on a moment; a timer that fires at a time of day by itself; and the zone of an avatar or a region.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `bot-events`: the type `localtime` and its fields; the enum `Weekday`; how a time zone is written and what each form means.
- `event-handlers`: `zone(ZONE)` after a `time` in "Values in a command"; how a zone is written and when it is refused; what `zone()` may follow and what may follow it; which zones a build without the feature reads.
- `workspace-crates`: the Cargo feature `timezones` of `russel-bot`.

## Impact

- `russel-core`: `events.rs`: the types `LocalTime` and `Weekday`, the step `zone(ZONE)` where the type of a path is worked out and where its value is read; a new module for zones: reading a zone, and the calendar and the clock of a moment in it. An optional dependency on `jiff` behind the feature `timezones`.
- `russel-protocol`: `log.rs`: the calendar arithmetic of `format_timestamp` as a function of its own, which the zones of `russel-core` use for `UTC` and offsets.
- `russel-handlers`: `scripted.rs`: a step with an argument in `Word::read`, and in the expression reader's check for a bracket inside a word; the feature `timezones`, handed on to `russel-core`; tests in `scripted/tests/` and `bot_tests/`.
- `russel-bot`: the feature `timezones` in `Cargo.toml`, among the defaults.
- `Cargo.toml`, `Cargo.lock`: `jiff` and what it brings.
- `README.md`, `docs/events.md`, `docs/objects.md` and `docs/test-rig.md`.
- No config key. No handler that exists is changed: a step with brackets and something between them was refused until now.
