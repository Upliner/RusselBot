## MODIFIED Requirements

### Requirement: Values in a command
In a filter test, a pause key and an action, an argument that is `$ev`, `$ev.` with a path of fields, `$params.` with a parameter's name, or `$me`, alone or with a path of fields, SHALL stand for that value. A field of a path that is lazy MAY be followed by a method (see "Methods of a lazy value"), and a value that is a `string`, a parameter among them, by `lower()` (see "Text in lower case"), and a value that is a `time` by `zone(ZONE)` and a field of the `localtime` it gives (see "A time in a zone"). On the right of `in` and `not in`, `$friends`, `$groups` and `$nearby.avatars` SHALL stand for the lists the bot keeps (see `value-lists`), alone or with a method, and `$friends.ready()`, `$groups.ready()` and `$nearby.avatars.ready()` SHALL stand for a `bool` wherever a value may stand (see "Methods of a list the bot keeps", "Whether a kept list is ready" and "Writing the avatars nearby"). An argument that starts with `$` and a letter and is none of these SHALL be an error. A value SHALL be put in as one argument, with its type, and SHALL NOT be read again as text: not split into arguments, and not read for a channel, an option or a name.

#### Scenario: Text with spaces
- **WHEN** the parameter `message` is `back in an hour` and the action `im $ev.sender $params.message` is carried out
- **THEN** the recipient receives the one message `back in an hour`

#### Scenario: Text that looks like an option
- **WHEN** the parameter `message` is `--type regular hello` and the action `im $ev.sender $params.message` is carried out
- **THEN** the recipient receives `--type regular hello` as an automatic response

#### Scenario: Unknown root
- **WHEN** `handler greet action im $event.sender hello` is run
- **THEN** the command is answered with an error naming `$event.sender`

#### Scenario: A list where a value is asked for
- **WHEN** `handler greet action im $friends hello` is run
- **THEN** the command is answered with an error naming `$friends`

#### Scenario: The bot's own avatar as a value
- **WHEN** `handler greet action im $ev.sender $me.name` is run and `greet`, which is for `im:avatar`, is enabled
- **THEN** both succeed, and Jane Doe, who sends the avatar `hi`, receives the name the bot logs in with

#### Scenario: A method at the end of a path
- **WHEN** `handler greet action im $ev.sender $ev.sender.display_name.must()` is run and `greet`, which is for `im:avatar`, is enabled
- **THEN** both succeed

#### Scenario: Whether a list is ready, as a value
- **WHEN** `handler clubs filter add $groups.ready() == true` is run and `clubs`, which is for `request:group`, is enabled
- **THEN** both succeed

#### Scenario: A parameter in lower case
- **WHEN** `handler help filter add $ev.text.lower() contains $params.word.lower()` is run and `help`, whose parameter `word` has the type `string`, is enabled
- **THEN** both succeed

#### Scenario: The avatars nearby where a value is asked for
- **WHEN** `handler greet action im $nearby.avatars hello` is run
- **THEN** the command is answered with an error naming `$nearby.avatars`

#### Scenario: A part of a time in a zone
- **WHEN** `handler morning filter add $ev.time.zone(SLT).hour == 8` is run and `morning`, which is for `timer`, is enabled
- **THEN** both succeed

## ADDED Requirements

### Requirement: A time in a zone
`zone(ZONE)` after a value of the type `time` SHALL stand for that moment as a `localtime` in the time zone ZONE (see `bot-events`, "Local time", "Time zones" and "Summer time"), whose fields are read after it: `$ev.time.zone(SLT).hour`. For an absent time it SHALL be absent, and so SHALL its fields. A field of it SHALL stand wherever a value of that field's type may: in a test, in an expression and as a pause key.

#### Scenario: Once a day at eight
- **WHEN** `morning` for `timer` has the pace `1m`, the test `$ev.time.zone(SLT).hour == 8`, the pause period `1h` and the action `say Good morning`
- **THEN** the avatar says the line once a day, at the first of the handler's events from 08:00 by the time of Second Life on: after 16:00 UTC in December and after 15:00 UTC in July

#### Scenario: At night
- **WHEN** the host is set to `Europe/Warsaw`, and a handler for `im:avatar` has the expression `$ev.time.zone(local).hour >= 22 or $ev.time.zone(local).hour < 6`
- **THEN** it holds for a message that arrives at 2026-12-08 21:30:00 UTC, which is 22:30 there, and not for one at 12:00:00 UTC

#### Scenario: Working days
- **WHEN** the list `workdays` of the type `Weekday` holds `mon`, `tue`, `wed`, `thu` and `fri`, and a handler for `im:avatar` has the test `$ev.time.zone(UTC).weekday in workdays`
- **THEN** the test holds for a message of Tuesday 2026-12-08 and not for one of Saturday 2026-12-12

#### Scenario: A part as a pause key
- **WHEN** `greet` for `im:avatar` has the pause keys `$ev.sender` and `$ev.time.zone(UTC).day`, the pause period `1d` and the action `im $ev.sender hello`, and Jane Doe writes at 10:00 and at 15:00 UTC on 8 December and at 09:00 UTC on 9 December
- **THEN** she is answered at 10:00 on the 8th and at 09:00 on the 9th, and not at 15:00

#### Scenario: A moment other than the event's own
- **WHEN** a handler for `im` has the test `$ev.sent_at.zone(UTC).hour < 6`, and a message arrives that was stored at 2026-12-08 03:15:00 UTC while the avatar was offline
- **THEN** the test holds

#### Scenario: An absent moment
- **WHEN** the same handler is handed a message that was not stored, which has no `sent_at`
- **THEN** the test does not hold, and `$ev.sent_at.zone(UTC) is null` holds for it

### Requirement: How a zone is written
ZONE SHALL be written out between the brackets, with double quotes around it or without, and SHALL NOT be a `$` value. A ZONE that is no time zone SHALL be refused when the command that writes it is run, with an error naming it and the forms a zone has, and SHALL change nothing. `handler NAME show` SHALL give the zone as it was written, without quotes. In an expression, a value with `zone(ZONE)` SHALL be one word: its brackets are no brackets of the expression.

#### Scenario: With quotes and without
- **WHEN** `handler morning filter add $ev.time.zone("UTC").hour == 8` is run in a startup script
- **THEN** the test is the one `$ev.time.zone(UTC).hour == 8` gives, and `handler morning show` gives it so

#### Scenario: An offset as the zone
- **WHEN** `handler morning filter add $ev.time.zone(+01:00).hour == 8` is run
- **THEN** the test is added, and holds for an event at 07:15:00 UTC

#### Scenario: No such zone
- **WHEN** `handler morning filter add $ev.time.zone(Mars/Olympus).hour == 8` is run
- **THEN** the command is answered with an error naming `Mars/Olympus` and saying that a zone is `UTC`, `SLT`, `local`, an offset such as `+01:00` or a name such as `Europe/Warsaw`, and `morning` has no new test

#### Scenario: An offset that is none
- **WHEN** `handler morning filter add $ev.time.zone(+1).hour == 8` or the same with `zone(+24:00)` is run
- **THEN** the command is answered with an error naming the word and the form `+HH:MM`

#### Scenario: A value as the zone
- **WHEN** `handler morning filter add $ev.time.zone($params.tz).hour == 8` is run
- **THEN** the command is answered with an error saying that a zone is written out

#### Scenario: Nothing between the brackets
- **WHEN** `handler morning filter add $ev.time.zone().hour == 8` is run
- **THEN** the command is answered with an error saying that `zone()` takes a zone between its brackets

#### Scenario: A zone in an expression
- **WHEN** `handler night filter expression not ( $ev.time.zone(SLT).hour >= 6 and $ev.time.zone(SLT).hour < 22 )` is run
- **THEN** the filter has one entry of two tests, and `show` gives it as it was written

#### Scenario: A zone in a pause key and in an action
- **WHEN** `handler greet pause key $ev.time.zone(Nowhere).day` or `handler greet action say $ev.time.zone(Nowhere).hour` is run
- **THEN** each is answered with the error for a zone that is none

### Requirement: What zone() may follow, and what may follow it
`zone()` after a value of any type but `time` SHALL be refused by `enable`, with an error naming the type and `time`. One field of a `localtime` MAY follow it, and nothing after that field: a method, a second `zone()` and a field no `localtime` has SHALL each be refused by `enable`. A `time` SHALL have no fields of its own: a part read off it without `zone()` SHALL be refused by `enable` with an error naming `zone()`.

#### Scenario: Not a time
- **WHEN** a handler for `im` has the test `$ev.text.zone(UTC).hour == 8` and is enabled
- **THEN** `enable` is answered with an error naming `string` and `time`

#### Scenario: A part without a zone
- **WHEN** a handler for `timer` has the test `$ev.time.hour == 8` and is enabled
- **THEN** `enable` is answered with an error saying that a `time` has no `hour` and naming `zone()`, as in `$ev.time.zone(UTC).hour`

#### Scenario: No such part
- **WHEN** a handler for `timer` has the test `$ev.time.zone(UTC).week == 50` and is enabled
- **THEN** `enable` is answered with an error naming `week` and `localtime`

#### Scenario: A zone of a local time
- **WHEN** a handler for `timer` has the test `$ev.time.zone(UTC).zone(SLT).hour == 8` and is enabled
- **THEN** `enable` is answered with an error naming `localtime` and `time`

#### Scenario: After a part
- **WHEN** a handler for `timer` has the test `$ev.time.zone(UTC).hour.minute == 8` or the test `$ev.time.zone(UTC).quick() is null`, and is enabled
- **THEN** `enable` is answered with an error naming the step that does not follow

### Requirement: A local time as a whole
A `localtime` without a field after it SHALL be taken by `is null` and `is not null` and by nothing else: `enable` SHALL refuse it on either side of any other test, as a pause key and as an argument of an action, with an error naming `localtime`. Its parts SHALL be compared as values of their types are: an `int` with `==`, `!=`, `<`, `<=`, `>` and `>=`, and a `Weekday`, which has no order, with `==`, `!=`, `in` and `not in`.

#### Scenario: Compared as a whole
- **WHEN** a handler for `im` has the test `$ev.time.zone(UTC) == $ev.sent_at.zone(UTC)` and is enabled
- **THEN** `enable` is answered with an error naming `localtime`, and with `$ev.time.zone(UTC).day == $ev.sent_at.zone(UTC).day` it succeeds

#### Scenario: As a pause key or an argument
- **WHEN** a handler for `im:avatar` has the pause key `$ev.time.zone(UTC)`, or the action `im $ev.sender $ev.time.zone(UTC)`, and is enabled
- **THEN** `enable` is answered with an error naming `localtime`

#### Scenario: An hour written as a word
- **WHEN** a handler for `timer` has the test `$ev.time.zone(UTC).hour == eight` and is enabled
- **THEN** `enable` is answered with an error naming `eight` and `int`

#### Scenario: A weekday has no order
- **WHEN** a handler for `timer` has the test `$ev.time.zone(UTC).weekday < sat` and is enabled
- **THEN** `enable` is answered with an error saying that a `Weekday` has no order

### Requirement: Time zones a build has
An `rslbot` built without the feature `timezones` (see `workspace-crates`) SHALL read `UTC` and an offset, and no other zone: `SLT`, `local` and a named zone SHALL be refused when the command that writes them is run, with an error naming the feature and the two forms the build reads. A build with the feature SHALL refuse `local` in the same way where the host names no zone the database has, with an error saying so.

#### Scenario: Without the feature
- **WHEN** `rslbot` was built without `timezones` and `handler morning filter add $ev.time.zone(SLT).hour == 8` is run, or the same with `zone(local)` or `zone(Europe/Warsaw)`
- **THEN** each command is answered with an error naming `timezones`, `UTC` and an offset such as `-08:00`, and `morning` has no new test

#### Scenario: What it still reads
- **WHEN** the same build is given `handler morning filter add $ev.time.zone(-08:00).hour == 8` and `handler morning filter add $ev.time.zone(UTC).weekday == mon`
- **THEN** both tests are added, and hold as in a default build

#### Scenario: A startup script in such a build
- **WHEN** the startup script of that build has a handler with a test on `$ev.time.zone(SLT).hour`
- **THEN** the command is refused as any command of the script that is refused is, and the handler has no such test
