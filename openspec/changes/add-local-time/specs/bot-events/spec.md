## MODIFIED Requirements

### Requirement: Enum types
A closed set of names SHALL be a type with a name of its own, and its written form SHALL be the bare name. `EntityKind` SHALL hold `avatar`, `object`, `group` and `system`. `SentBy` SHALL hold `operator`, `handler`, `rlv` and `bot`; a `sent:im` event gives `operator` or `handler`, and a `moved` event any of the four. `RequestKind` SHALL hold the kinds of `permission-requests`, "Kinds of request", and `multiple`. `ItemType` SHALL hold the names `inventory-list` gives the types of items and folders, `other` among them. `TransactionKind` SHALL hold the kinds of `transaction-log`, "Kinds of transaction": `paid`, `unconfirmed`, `failed`, `received` and `spent`. `DialogKind` SHALL hold `buttons` and `text`. `Sitting` SHALL hold `object`, `ground` and `none`. `PlacementMode` SHALL hold `holding` and `manual`. `HeldSit` SHALL hold `object`, `ground`, `stand` and `unchanged`. `Weekday` SHALL hold `mon`, `tue`, `wed`, `thu`, `fri`, `sat` and `sun`. A name outside the set SHALL NOT read as a value of the type.

#### Scenario: A name of the set
- **WHEN** a handler for `sent:im` gets the filter test `$ev.by == operator`
- **THEN** the test is accepted

#### Scenario: A name outside the set
- **WHEN** a handler for `sent:im` gets the filter test `$ev.by == owner` and is enabled
- **THEN** `enable` is answered with an error naming `owner` and `SentBy`

#### Scenario: A kind of request
- **WHEN** a handler for `request:script` gets the filter test `$ev.kind == anim` and a script asks for permission to trigger animations
- **THEN** the test holds, and it does not hold for a script that asks for that and for the controls in one request, whose `kind` is `multiple`

#### Scenario: A type of item
- **WHEN** a handler for `request:inventory` gets the filter test `$ev.item.type == notecard` and Jane Doe gives the avatar a notecard
- **THEN** the test holds

#### Scenario: A kind of transaction
- **WHEN** a handler for `money` gets the filter test `$ev.kind == received` and Jane Doe pays the avatar L$50
- **THEN** the test holds, and with `$ev.kind == refunded` the handler's `enable` is answered with an error naming `refunded` and `TransactionKind`

#### Scenario: A kind of dialog
- **WHEN** a handler for `dialog` gets the filter test `$ev.kind == text`
- **THEN** the test holds for a text box and does not hold for a menu

#### Scenario: How an avatar sits
- **WHEN** a handler gets the filter test `$me.state.sitting == ground` and is enabled
- **THEN** `enable` succeeds, and with `$me.state.sitting == standing` it is answered with an error naming `standing` and `Sitting`

#### Scenario: What the bot holds
- **WHEN** a handler for `placement` gets the filter test `$ev.mode == manual` and is enabled
- **THEN** `enable` succeeds, and with `$ev.sit == sitting` it is answered with an error naming `sitting` and `HeldSit`

#### Scenario: A day of the week
- **WHEN** a handler for `timer` gets the filter test `$ev.time.zone(UTC).weekday == sat` and is enabled
- **THEN** `enable` succeeds, and with `$ev.time.zone(UTC).weekday == saturday` it is answered with an error naming `saturday` and `Weekday`

## ADDED Requirements

### Requirement: Local time
A `localtime` SHALL be a moment as the calendar and the clock of one time zone show it. It SHALL have the fields `year`; `month`, from 1 to 12; `day`, from 1 to 31; `hour`, from 0 to 23; `minute` and `second`, from 0 to 59, each an `int`; and `weekday`, a `Weekday`. The calendar SHALL be the Gregorian one. A `localtime` SHALL have no written form, no equality and no order of its own: it is read through its fields, as a `Vector` is.

#### Scenario: The parts of a moment
- **WHEN** an event's `time` is 2026-12-08 16:30:05 UTC and its parts are read in the zone `UTC`
- **THEN** `year` is 2026, `month` 12, `day` 8, `hour` 16, `minute` 30, `second` 5 and `weekday` `tue`

#### Scenario: Another day in another zone
- **WHEN** an event's `time` is 2026-12-08 23:30:00 UTC and its parts are read in the zone `+01:00`
- **THEN** `day` is 9, `hour` 0, `minute` 30 and `weekday` `wed`, while in `UTC` `day` is 8 and `weekday` `tue`

#### Scenario: Another year in another zone
- **WHEN** an event's `time` is 2026-12-31 23:30:00 UTC and its parts are read in the zone `+01:00`
- **THEN** `year` is 2027, `month` 1, `day` 1 and `weekday` `fri`

#### Scenario: The last day of February
- **WHEN** an event's `time` is 2028-02-29 12:00:00 UTC and its parts are read in the zone `UTC`
- **THEN** `month` is 2, `day` 29 and `weekday` `tue`

### Requirement: Time zones
A time zone SHALL be written in one of five forms: `UTC`; `SLT`, the time of Second Life, which is the zone `America/Los_Angeles`; `local`, the zone the host the bot runs on is set to; an offset from UTC, `+HH:MM` or `-HH:MM` with HH from 00 to 23 and MM from 00 to 59; or a name of the IANA time zone database, such as `Europe/Warsaw`. Any other word SHALL be no time zone.

#### Scenario: Second Life time
- **WHEN** an event's `time` is 2026-12-08 16:30:00 UTC and its parts are read in the zone `SLT`
- **THEN** `hour` is 8 and `minute` 30, as in the zone `America/Los_Angeles`

#### Scenario: An offset
- **WHEN** the same moment is read in the zone `+05:30`, and in the zone `-08:00`
- **THEN** `hour` is 22 and `minute` 0 in the first, and `hour` 8 and `minute` 30 in the second

#### Scenario: A named zone
- **WHEN** the same moment is read in the zone `Europe/Warsaw`
- **THEN** `hour` is 17 and `minute` 30

#### Scenario: The host's zone
- **WHEN** the host the bot runs on is set to `Europe/Warsaw` and the same moment is read in the zone `local`
- **THEN** `hour` is 17, as in the zone `Europe/Warsaw`

#### Scenario: No time zone
- **WHEN** a zone is written as `Mars/Olympus`, `+1`, `01:00`, `+24:00` or `+01:60`
- **THEN** none of them is a time zone

### Requirement: Summer time
`SLT`, `local` and a named zone SHALL follow summer time, and every other change of the zone's offset, as the time zone database has it for the moment that is read. `UTC` and an offset SHALL be the same all year.

#### Scenario: Second Life time in summer
- **WHEN** an event's `time` is 2026-07-01 16:30:00 UTC and its parts are read in the zone `SLT`
- **THEN** `hour` is 9, an hour later by the clock than for 16:30:00 UTC in December

#### Scenario: A named zone in summer
- **WHEN** the same moment is read in the zone `Europe/Warsaw`
- **THEN** `hour` is 18

#### Scenario: An offset in summer
- **WHEN** the same moment is read in the zone `-08:00`
- **THEN** `hour` is 8, as in December
