# Design

## Context

See `proposal.md` for the why. What is there today:

- **A `time`** is `Type::Time` and `Value::Time(u64)`, seconds since 1970 (`russel-core`, `events.rs`). It has an order and no written form, and no fields: `step_type` answers a step after it with "a `time` has no fields". Every event carries `time`; `sent_at` of a stored message is a `time?`.
- **A path** is a root and steps split at `.`: `Word::Ev(Vec<String>)` and `Word::Me` in `scripted.rs`. `Word::read` takes a step that is a name, or a name and `()` that is one of `events::METHODS` or `events::LOWER`. A method never takes an argument. The type of a path is worked out by `events::walk_to` over `step_type`, at `enable`; its value by `Value::read` over `Value::step`, where only a `Value::Record` has steps.
- **A type with fields** has them in a table (`VECTOR`, `LOCATION`) that `Type::fields` gives, and a value of it is a `Record` of that type. A type is taken by `==` and a pause key only where `Type::comparable` says so; a `Vector` is not.
- **An enum** is a member of `Type` with its names in `Type::names`, which reading a written word, equality, the key form and the type of a list all go by. `value-lists` gives a list "an enum of `bot-events`" as its type.
- **A command line** is split by `control::split`, which takes double quotes off wherever they stand, inside a word too: `zone("UTC")` reaches the handlers as `zone(UTC)`. The shell does the same for `rslbot ctl`.
- **The expression reader** refuses a word with a bracket at its edge, `Reader::word`, unless the word ends with a method, `name()`.
- **The calendar** is written once by hand: `russel_protocol::log::format_timestamp` turns seconds into `YYYY-MM-DDTHH:MM:SSZ`. The workspace has no crate for dates; `russel-core` depends on `russel-protocol`, `ureq` and `uuid`. The Cargo features `web` and `xmpp` of `russel-bot` are both on by default; `russel-core` has `testing` only.
- `jiff` 1.1.0 is on crates.io: one crate with the time zone database (the host's `zoneinfo` on Unix, a bundled copy on Windows), the host's own zone, and summer time. It asks for Rust 1.85; the toolchain here is 1.100.

The user decided: a type `localtime` and a method `zone(ZONE)`, with `UTC`, `SLT`, `local` and offsets; a feature, on by default, that brings in a time zone crate and with it named zones; with the feature off, `UTC` and offsets only; and the day of the week by names.

## Goals / Non-Goals

**Goals:**

- The zone is written where the clock is read: no part of a moment without one, and nothing hidden in the config.
- A build without the feature has no trace of the crate and still reads `UTC` and offsets right.
- A zone that is none is refused by the command that writes it, not when an event arrives.
- No path, test or handler that exists reads differently.

**Non-Goals:**

- Methods with arguments in general. `zone()` is the one; nothing here is built for a second.
- A `localtime` as a value with an order or a written form.
- Formatting a moment as text.

## Decisions

### `zone(ZONE)` is a step of a path, kept as its own text

A path stays a list of text steps, and `zone(SLT)` is one of them. `Word::read` splits the path at the `.` outside brackets, and takes a step that starts with `zone(` and ends with `)`: it takes a pair of double quotes off the zone, reads the zone once to refuse one that is none (next decision), and keeps the step as `zone(SLT)`. `Display` joins the steps as before, so `show` gives what was written and what it gives reads back.

`events::walk_to` gets one branch for such a step: the value before it has to be a `time`, and the step gives `Type::LocalTime`. `step_type` then finds the fields in the table like any record's. Its error for a field after a `time` names `zone()` where the field is one a `localtime` has. `Value::step` gets the same branch: a `Value::Time` and a zone step give a `Record` of the type `LocalTime` with its seven fields; anything else is absent, as today.

`events::is_method` asks for `()` at the end, so a zone step is no lazy method anywhere that asks. `zone()` with nothing between the brackets is a method by that test and no method by the list: `Word::read` answers it with words of its own. The expression reader's test for a method at the end of a word takes `name(...)` too, so `$ev.time.zone(UTC)` before `is null` is one word; with a field after it the word has no bracket at its edge at all.

*Not taken:* a parsed step, an enum of fields, methods and zones in place of the text. Cleaner, and it would touch every reader of a path in two crates for one new step.

*Not taken:* the zone read to a parsed form at `enable` and kept beside the test. `Value::read` would need it handed in. Reading the zone again when the value is read costs a comparison for `UTC` and an offset and a lookup in `jiff`'s own cache for a name, and `local` then follows the host.

### Zones live in one module of `russel-core`, with and without the crate

A new `russel-core/src/zones.rs` has `Zone`, read from a word, and the clock of a moment in it:

- `UTC` and `+HH:MM` or `-HH:MM` are read and worked out with no crate: the offset is added to the seconds, and the calendar comes from `russel-protocol`, where the arithmetic of `format_timestamp` becomes a function of its own that gives year, month, day, hour, minute and second. The day of the week is the count of days since 1970-01-01, a Thursday, modulo seven.
- `SLT`, `local` and a name are read through `jiff` behind `#[cfg(feature = "timezones")]`: `SLT` as `America/Los_Angeles`, `local` as the host's zone, a name by the database. Without the feature the same three are refused with the error that names the feature.

Which word is which: `UTC`, `SLT` and `local` exactly so; a word that starts with `+` or `-` is an offset or nothing; any other word is a name for the database. How `jiff` 1.x names these calls is to be read off its documentation when the module is written, not assumed from an older version.

*Not taken:* `chrono` with `chrono-tz`. Two crates and a third for the host's zone, and the database compiled into the program in every build.

*Not taken:* `SLT` by the United States' rule written into the bot. It is wrong the day the law changes, and the user ruled it out.

### `jiff` with its default features, the host's database

`jiff` is added to the workspace's dependencies as it comes: the host's `zoneinfo` where there is one, a bundled database on Windows. The program stays small and the database is as new as the host's. A host with no `zoneinfo`, such as a bare container, has no named zone and no `SLT`: each is refused where it is written, and the error says that the host has no time zone database. `tzdb-bundle-always` would put the database into the program; one line in `Cargo.toml` if it is wanted.

### The feature goes through three crates

`russel-core` gets `timezones = ["dep:jiff"]`, not among its defaults, which it does not have. `russel-handlers` gets `timezones = ["russel-core/timezones"]`, so that its own tests can ask `cfg(feature = "timezones")`. `russel-bot` gets `timezones = ["russel-core/timezones", "russel-handlers/timezones"]` and lists it among its defaults with `web` and `xmpp`.

`cargo test --workspace` builds `russel-bot` with its defaults, and Cargo gives one build of `russel-core` the features of all, so the workspace's tests run with time zones. The tests of the three refused forms run in a build without: `cargo test -p russel-core -p russel-handlers`, which has the feature off.

### `localtime` and `Weekday` are a record and an enum like the others

`Type::LocalTime`, named `localtime`, with the table `LOCAL_TIME` of seven fields; `Type::Weekday`, named `Weekday`, with its seven names from `mon`. Neither is among `Type::PARAMETERS`. `localtime` is not `comparable`, so `==`, a pause key and every argument refuse it with the errors they have, and `is null` takes it as it takes anything. `Weekday` is an enum, so a written word is read as one, `==` and `in` compare it, a list has it as its type and a pause key keeps it, with no further code.

The name is lower case, as the user wrote it and as `time` is, though it has fields.

### `local` is the host's zone when the value is read

`local` is read off the host each time a value is read, through `jiff`. Where the host names no zone the database has, the command that writes `local` is refused; should the host lose its zone later, the value is absent, and a test on it does not hold.

Tests do not set `TZ`: the environment is the process's, and tests run side by side. They compare `local` with what `jiff` says the host's zone is, and the scenario with a host set to `Europe/Warsaw` is a row of the rig.

### What stays as it is

- `time` itself: its order, its key form, no written form.
- `control.rs` and `control::split`: the quotes are off before any of this reads a word.
- A pause key, an argument and a test, each of which takes an `int` or an enum already.
- `$params` and `$me`: no parameter is a `time`, and `$me` has none.
- The web interface and the XMPP gateway, and the config.

## Risks / Trade-offs

- [The clock goes back an hour in autumn: a handler on `hour == 1` with a pause of an hour acts twice that night; in spring an hour is skipped, and a handler on that hour does not act that day] → That is what the clock on the wall does. The README says so, and names `UTC` and an offset for a handler that must not care.
- [A host without `zoneinfo` refuses `SLT` in a startup script that worked elsewhere] → The error names the cause; `-08:00` is the way out, and `tzdb-bundle-always` the cure.
- [`local` means another zone on another host] → It is meant to. A script that is to mean the same everywhere names the zone.
- [A new dependency, the first beside `ureq` and `uuid` in `russel-core`] → Behind a feature, and a build without it is tested. `jiff` has no dependency of its own on Linux beyond its companion crates.
- [The version of `jiff` moves its API] → One module uses it, and only for three things: a zone by name, the host's zone, and the clock of a moment in a zone.
- [`zone(` inside a word where someone meant a text] → A value starts with `$` and a letter; a text that starts so is already refused as no value.

## Migration Plan

Nothing to migrate. `Cargo.lock` gains `jiff` and its companions. A build that must not have them passes `--no-default-features` and names the features it wants, as a build without the web interface does.

## Open Questions

- Whether a default build should carry the database itself (`tzdb-bundle-always`) and not rely on the host's. It changes the size of the program and nothing a handler reads on a host that has `zoneinfo`.
- A zone as a parameter's value, `zone($params.tz)`, and a zone in the config that `local` could mean. Either needs a type for a zone; no handler asks for it yet.
