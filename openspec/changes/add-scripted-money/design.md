## Context

See `proposal.md` for the motivation. What shapes the approach:

- The grid's word about the avatar's money reaches the bot as `SessionEvent::Money`. `Commands::money_report` reads it with `txlog::from_report` and pushes a `txlog::Transaction` onto `Commands::money.records`: for a report that answers the payment in flight after the `pay` command was answered, and for any other report that names a transaction. A payment that is not confirmed in time is pushed by `Commands::unconfirmed`, and a group's fee by `fee_reported`. A report the grid repeats, a balance alone and a refused `pay` push nothing.
- `Bot::take_transactions` takes that list and gives each record to the recorder, which waits up to five seconds for the names before it writes the record and hands it to the modules. The same function fires the `group` events since `add-scripted-group-chat`, and lets the handlers go on.
- The record as the commands push it already says who the other party is: `party`, `party_group`, and for a payment of the bot the login name the payment found (`avatar_name`), the object and its name. For a reported transaction the names are empty until the recorder has looked them up.
- On the way out `Bot::flush_messages` has `Commands::money_stop` record a payment that still waits as `unconfirmed`, and calls `take_transactions` too.
- No handler pays today. An action may not use `pay`, `accept` in an action pays no fee, the handler that holds the auto-accept rules leaves an invitation with a fee to the operator, and no other handler written in Rust gives `pay`.
- `events::EVENTS` has 28 rows. `Type::Owner` is the union of an `Avatar` and a `Group`, which `to` of the family `sent` and an object's `owner` have, and `events::Owner` holds its value. `Type::Amount` holds a `u32` up to `payments::MAX_AMOUNT`.

## Goals / Non-Goals

**Goals:**

- A handler, scripted or written in Rust, is handed every transaction the bot records, when the bot learns of it and with the fields of `docs/objects.md`, "Transaction".
- The transaction log, the web interface and the XMPP gateway get the same records at the same moments as before.

**Non-Goals:**

- `pay` in an action. `docs/events.md` (question 3) gives it an interface of its own in `payments.perms`; that is a change to `bot-config` and `payments`, and it has to say what rule 5 of "What a handler sees" means for a handler's own payment.
- A field `by`, or a field for what counts against the limit. Nothing a handler does causes a transaction today, and `counted` is not in the record of `docs/objects.md`.
- An event that waits for the names. That is `lazy<string>`, a later change.

## Decisions

### The event

`events::Money { time, kind, amount, balance, party, object, text, code }` as `Event::Money`: `kind` a `txlog::Kind`, `party` an `Option<events::Owner>`, `object` an `Option<events::Object>` whose owner is the party. `Event::name` gives `money:` and the kind's name. One table of fields, `MONEY`, stands behind six new rows of `EVENTS`, `money` and the five kinds, since every kind carries the same fields; `EVENTS` then has 34 rows. `Type::TransactionKind` takes its names from `txlog::Kind`, so that the enum and the transactions file cannot drift apart.

`kind` says what the name's last word says. It is kept because `docs/objects.md` has it and because a handler for the family tests it more readily than `$ev.type`, which is a `string`.

A record's amount is a `u64`. The grid sends 32 bits with a sign, of which the bot takes the absolute value, so only one value is above `payments::MAX_AMOUNT`; the event carries the lesser of the two.

### Built from the record the commands push

`events::money(&txlog::Transaction, known, groups)` makes the event from the record as `Commands::take_transactions` gives it, before the recorder has it. `known` is the lookup the other events use, `Recorder::known` and then `Commands::names_of`; an avatar's `name` is the record's `avatar_name` where it has one, and what `known` gives otherwise. A group's `name` comes from `Commands::group_names` when the group is among the avatar's groups.

Alternatives considered:

- *Fire when the recorder writes the record.* The names would be there, but the event would come up to five seconds late and after other events that happened later, against rule 3 of "What a handler sees".
- *A list of what is to fire beside the records*, as the group messages have. There a blocked line is recorded and fires nothing; here every record that is pushed while the bot runs is an event, so the record itself is enough.
- *Carry the group's name in the record.* The transactions file has no column for it, and a fee to join is the only payment to a group the bot makes.

### Where it fires

`Bot::take_transactions` hands each record to the recorder and then fires its event, in the order the commands recorded them, before the group messages of the same call; then the handlers go on, as today. All its callers but one are inside the main loop. `Bot::flush_messages` is the one: it gets a variant that records and fires nothing, so that a handler is not started while the bot is on its way out with nothing left to carry an action out.

A `pay` command is answered before its record is pushed, so the operator has the answer before a handler acts on `money:paid`.

### Nothing new for the scripted handlers

The scripted handlers read events through `EVENTS` and `Event::record`, so a filter, a pause key and an action read a `money` event once the table has it. `party` behaves as `to` of the family `sent` does: `in $friends` and `in $groups` take it, `.Avatar` and `.Group` narrow it, and `im` refuses it unnarrowed. `pay` is refused already, as any command that is not an action's; the delta of `event-handlers` only says so where a reader looks for it.

## Risks / Trade-offs

- [Anyone can fire a handler for `money:received` by paying L$1, and one that answers with an instant message answers every payment] → The rate limit disables a handler at 50 firings in a minute. The README shows the handler with a pause keyed by `$ev.party.Avatar` and a test on `$ev.amount`.
- [A payer's name is absent unless the bot has seen the avatar before, so `say $ev.party.name ...` gives the firing up] → The README says so and uses `$ev.text`, which is the grid's line and names the payer on Second Life. `lazy<string>` is the later change that mends it.
- [One payment can be two events: `money:unconfirmed`, and `money:spent` when the grid confirms it late] → That is what the transaction log records, and the scenario says it. The README warns a handler that adds sums up not to add both.
- [A handler made for `money` sees the bot's own payments too] → The name tells them apart: `money:received` is the only one that is money coming in. The README's examples are made for it.
- [A group that pays the avatar is no avatar, so `im $ev.party.Avatar` gives the firing up with a line in the operator log] → It is rare, and the line says why. A test `$ev.party.kind == avatar` keeps the handler quiet.

## Migration Plan

Nothing to migrate: the six names were refused by `handler NAME event` before, and no record, file or answer of a command changes.
