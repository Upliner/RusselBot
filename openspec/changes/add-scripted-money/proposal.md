## Why

The bot records every transaction of the avatar's money, and no handler hears of one: a payment the avatar receives can be thanked for, logged to the operator or announced in chat only by a program that reads the transactions file. `docs/events.md` has the `money` events and their record ready; with "Messages" built, they are the next part of the plan.

## What Changes

- **The `money` events**: `money:received`, `money:spent`, `money:paid`, `money:failed` and `money:unconfirmed`, with the family `money`. One fires for every transaction the bot records (see `transaction-log`), and its name says the record's kind. The `handler` command accepts all six names.
- **What a `money` event carries**: `kind`, a `TransactionKind`; `amount`, an `amount`; `balance`, an `int`, absent when the grid reported none; `party`, an `Avatar` or a `Group`, absent when the report names nobody; `object`, an `Object`, on a payment of the bot to an object only; `text`, the record's text; and `code`, the grid's number for the kind of transaction. Every one of the five events has the same fields.
- **The enum `TransactionKind`**: `paid`, `unconfirmed`, `failed`, `received` and `spent`.
- **It fires when the bot learns the outcome**, not when the record's names are settled up to five seconds later. A name of `party` is there when the payment or the bot already knows it, and absent otherwise.
- **No `money` event** for a report that carries a balance and no transaction, for a report the grid sends a second time, for a `pay` command that is refused before anything is sent, nor for a payment recorded as `unconfirmed` because the bot stops.
- **With and without a `[payments]` table**, as transactions are recorded.
- **An action still pays nothing.** `pay`, `prices` and `payees` are not for an action, and `event-handlers` says so beside what it says of `accept`.

Not in this change: `pay` in an action, with an interface of its own in `payments.perms` and the question whether a handler's own payment fires `money:paid`; how much of a payment counts against the limit, as a field; the session's events and `state` for the `handler` command; `float`; `lazy<string>` for the names that come after a lookup.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `bot-events`: the five `money` events and their family join the event names, with when one fires, when none does, what it carries and whom it names; `TransactionKind` joins the enum types.
- `event-handlers`: "An action pays nothing" names `pay`, `prices` and `payees` as commands an action does not use.

## Impact

- `crates/russel-core/src/events.rs`: `Event::Money` with its names, six rows of `EVENTS`, the record's fields and the enum `TransactionKind`.
- `crates/russel-core/src/bot.rs`: fires the events where it takes the transactions the commands recorded, and not on the way out.
- `crates/russel-core/src/txlog.rs`, `crates/russel-core/src/commands/pay.rs`: read only, unless the event needs a name the record does not carry.
- `crates/russel-handlers/src/scripted.rs`: nothing but tests; the events are read through the table of `events.rs`.
- `README.md`, `docs/events.md`, `docs/objects.md`, `docs/test-rig.md`.
- No startup script that works today changes its meaning: `handler x event money:received` was refused before.
