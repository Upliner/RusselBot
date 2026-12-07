## Context

See `proposal.md` for the motivation, and the designs of `add-async-runtime`, `move-avatar-lookup`, `move-inventory-commands` and `move-scan-commands` (archived) for the runtime and for how a family moves onto it: a task is polled by its owner, touches its owner's state through closures the owner runs, and waits for a value that is sent into its wait. What shapes this change:

- A `pay` or a `prices` that waits is a `Wait`: the amount, whose command it is and the interface it came through, its reply, a `Target` with everything it has gathered about the payee so far, a `Stage` saying what it waits for, and a deadline. The one payment under way is in `money.pay`, from its first step to its answer; the `prices` commands are in `money.prices`; a handler's `pay` that arrives while a payment is under way is in `money.held`, with nothing asked for it yet; a `payees` that waits for names is in `money.payees`.
- `advance` is one step of a command, and is entered from the top each time: it reads the target, finds what is still missing, asks for it and waits, or goes on. For an avatar: the search for a name (`LOOKUP_LIMIT`), then the grid's word on whether the UUID is an avatar's, which is its name (`NAME_LIMIT`). For an object: the simulator's description when the bot does not know the object (`OFFER_LIMIT` and a second), what it offers and whose it is (`OFFER_LIMIT`), its owner's name (`NAME_LIMIT`, and on without it). Then `send_payment`: the amounts the object takes, the lists, the balance, the limit and its record, and the payment; and the wait for the grid's report (`CONFIRM_LIMIT`).
- `money_again` takes the commands as far as they go now: the payment, then each `prices` in the order they were given, then the handlers' payments that waited, for as long as none is under way, then `payees`. Every entry point that brings something calls it (`money_found`, `money_looked`, `pay_price`, `pay_owner`, `names_failed`), and so does `money_due`, in every pass of the main loop. So a command goes on in the pass in which the bot has what it waits for, however the bot came by it: a name another command's search found, an object described for another command.
- `money_due` refuses what has waited too long, by its stage; an owner's name that did not come is no refusal, and the command goes on without it. A payment sent and not reported in time is answered as not confirmed, recorded, and keeps counting. `money_lost` does that for a lost session and refuses everything else as not connected: the payment, the handlers' that waited, the `prices`, the `payees`. `money_stop` does it when the bot stops, and drops the handlers' payments that waited with their replies.
- `money_report` finds the payment the grid reports by what was sent (`InFlight`), answers it, gives back what counted when the grid refused, and records the transaction with whose payment it was; the bot takes the records right after the call.
- `under_way` words the refusal of a second payment from what the one under way has gathered by then, or from the first of the handlers' that wait when none is under way, which is so from a report until the next `money_due`.
- A command refused in the call that gave it is written as `<interface>: pay refused: ...`; one refused after it has waited as `<interface>: pay L$10 to <whom> refused: ...`. A quiet origin, a handler's or the page's, gets neither.
- The fee of a group (`pay_fee`) is put into `money.pay` as a payment sent, by a `group join` or an `accept group`, which answer from the groups' own state: `fee_reported`, `fee_refused` and `unconfirmed` deal with it.
- `touch` waits in two places. Where a restriction needs to know what the object is and the simulator has not described it, it is parked in `looking` with its request, and `look_again` hands that request to `handle_from` again when the object is described or given up on. Where the simulator connection holds the touch until it knows the object, it waits in `touches` for `touched` or `touch_failed`.
- `described` and `not_described` go through `look_again`, then `money_looked`, then the sits that look for the object.

## Goals / Non-Goals

**Goals:**

- `pay` is one `async fn` that reads from top to bottom, and so are `prices`, `payees` and `touch`.
- Nothing observable changes, the order of what one call answers and the pass in which a command goes on included, and no existing test changes its body.

**Non-Goals:**

- The fee of a group. It keeps its place and its handling until the groups move.
- The payments' search joining the one of `avatar`, and one table for `sit`, `touch` and the payments where they wait for an object to be described. Both would change the order in which commands are answered and refused; see the alternatives.
- Evening out how a refused command is written to the operator log. What is uneven today stays so, and is listed under "What is kept as found".
- A change to the runtime. `rt.rs` has what this needs.

## Decisions

### The wait of a payment command

`money.pay`, `money.prices`, `money.payees` and `money.held` stay where they are and hold waits. An entry keeps what the sweeps read and nothing else: what the command waits for, with what has come of it so far; its deadline; for a payment, the amount and the words `under_way` names it by; and the sender of the wait. What the command has gathered, whose it is, its interface and its reply are the task's own.

What a command waits for is one of: the search for a name; the grid's word on an avatar, a payee or an object's owner; the simulator's description of an object; what an object offers and whose it is; the grid's report on a payment sent; for `payees`, the names of its entries; for a handler's payment in `money.held`, its turn.

A wait ends with what came, for the task to go on with; with the word that its time is up; that the avatar is not connected; or that the bot stops. Each task words its own refusal for each, as `late_reason`, `money_lost` and `money_stop` have them today.

A payment occupies `money.pay` from its first round trip, in which it is refused if one is under way, to its answer: each closure that ends a step either puts the next wait into the place or leaves it empty.

*Alternative: a wait for each thing, ended by the entry point that brings it, and no sweep.* The function would read the same. But today a command goes on in the pass in which the bot has what it waits for, also when that came for another command, and an entry point of its own would not see that.

*Alternative: the payment's search through `avatar`, in the table the other commands share.* One search less to keep. A payment would then join a search under way for the same name, be given up on by `tick` and not by `money_due`, and be refused at a lost session after the groups' and the dialogs' commands and not before.

*Alternative: one table for every command that waits for an object to be described.* `described` goes through the touches, the payment, the `prices` and the sits; one table would have them go on in the order they were given.

### `money_again` stays the sweep

`money_again` keeps its callers and its order. For the payment, then for each `prices`, it asks whether what the wait is for is there: the name in what the bot has resolved; the grid's word on the avatar, or for an owner's name the time that is up; the object known to the bot, or looked for to the end; the offer and the owner both in. If so, it takes the entry out, ends the wait and drives the tasks with the grid it was given, before it looks at the next. Then it gives the handlers' payments that waited their turn, one at a time and for as long as the place is empty, and then looks at `payees`. Without a grid it ends every wait but that of a payment sent as not connected, as it refuses them today.

`money_found`, `money_looked`, `pay_price` and `pay_owner` put what they bring into the entries that wait for it, as they put it into the targets today, and call `money_again`; a search that found nobody ends the payment's wait with that. `money_due` ends the waits whose time is up and for which that is the end of the command, then calls `money_again`, which finds the others. `money_deadline` reads the entries.

### A payment sent

`money_report` finds the payment by the entry's `InFlight`, takes the entry out, ends the wait with the grid's record, the balance and the reason, and drives the tasks, so that the answer, the limit and the record are done within the call, before the bot takes the records. `money_due`, `money_lost` and `money_stop` end the wait with why it is not confirmed; the task answers, writes the line and records it as `unconfirmed` does.

The fee of a group is an entry of its own kind in the same place, with no sender: `pay_fee` puts it there, and `fee_reported`, `fee_refused` and the part of `unconfirmed` that is the fee's deal with it as they do.

### The handlers' payments that wait

A handler's `pay` that finds a payment under way, or another that waits, puts its turn into `money.held` in its first round trip, with the words `under_way` needs, and waits. When its turn comes it does what a payment does that arrives then, with that moment's checks, as `start_held` has it. `money_lost` ends the turns as not connected; `money_stop` drops them, and the tasks end without an answer, their replies with them.

### The commands

Each is an `async fn` taking the handle of the runtime, whose command it is, the interface, its arguments and its reply. `money_command` begins the task where it calls `pay`, `prices` or `payees` today and drives the tasks; `handle_through` begins `touch`. The first round trip of each does what is done today in the call that gives the command.

- `pay`: the amount and the description, the grid, the payment under way or the turn; the payee, with the waits `advance` has, each asked for only when what it is for is not there yet; then `send_payment` in one closure, and the wait for the report; then the answer.
- `prices`: the object, with the same waits as a payment to it; then the line and the answer.
- `payees`: the names asked for; then the listing at once, or after the wait for the names.
- `touch`: the object, the restriction, and the look when the restriction needs one; after the look the same again, by the restrictions in force then, as the second carrying out does today; then the touch, and the wait for it when the simulator connection holds it.

`advance`, `begin`, `Advance`, `Stage::Start` and `late_reason` go, and `Wait` and `Target` as the state of a command between two steps. `send_payment`, `prices_answer` and `target_words` stay as what a closure calls. `Looking`, `look` and the `handle_from` of `look_again` go; `looking` and `touches` hold senders, and `look_again`, `touched`, `touch_failed` and `session_lost` end them where they are.

### Whose command it is

Each function takes whose command it is and the interface as arguments. The line of a payment keeps the interface, and the record whose payment it was. `send_payment` holds a description back by the operator's restrictions whoever pays, as it does.

### Where the tasks are driven

`money_command` and `handle_through`, for the first round trip; `money_again`, after each wait it ends, with the grid; `money_found` for a search that found nobody, `money_lookup_failed`, `money_due`, `money_report`, `money_lost` and `money_stop`; `look_again`, `touched`, `touch_failed`; and `session_lost` where it empties `touches` and `looking`.

### What is kept as found

Two things that look uneven and are what the bot does today. Each gets a test that says so, written before anything moves:

- The line of a refused `pay` or `prices` depends on whether the command has waited: `ctl: pay refused: the avatar cannot pay itself` for a UUID, in the call that gave it, and `ctl: pay L$10 to Sit Bot <...> refused: the avatar cannot pay itself` for a name that was searched for first.
- A `touch` is written three ways. Refused in the call that gave it, or after its look, it is its giver's, and a handler's gets no line. Refused because the session was lost while it looked, it has its giver's tag, and a handler's is written. Once the simulator connection holds it, `touched`, a failure and a lost session are written as `control`, whoever gave it.

## Risks / Trade-offs

- [What one call answers or refuses comes in another order] → Every sweep stays where it is and takes one wait at a time. A test has a `prices` given before a payment to the same object, a handler's payment that waits and a `payees`, and reads the order of the lines for one report of the object's owner, for one answer of the name service, for `money_due` and for a lost session, against the code as it is. Another has a `touch`, a payment, a `prices` and a `sit` look for one object.
- [A command goes on a pass later, or not until its time is up, where the bot came by what it waits for another way] → `money_again` asks for every wait whether its thing is there. Tests: a payment that searches for a name which another command's search finds first, and one that looks for an object which is described without the look ending, go on with the next `money_due`.
- [A second payment is let through, or told of the wrong one, between two steps of the first] → The place is filled or left empty within the closure that ends a step. A test gives a second `pay` at every wait of the first and reads whom the refusal names; another gives it between the report of a payment and the next `money_due`, with a handler's waiting.
- [The limit, the balance or the record is off by one payment] → `send_payment` and the three ends of a payment sent do what they do, in one closure each; `within_and_over_the_limit`, `the_grid_refuses`, `the_grid_says_nothing`, `a_payment_that_counts_waits_for_the_record_of_the_last` and `every_record_says_whose_payment_it_was` stay as they are.
- [The record of a payment is not there when the bot takes the records] → `money_report` drives the tasks before it returns; `received_payments_are_recorded` and the tests of `russel-handlers` for `money:paid` stay as they are.
- [A test written after the move agrees with the new code and not with the old] → The new tests are written first, against the code as it is, and pass there before anything moves (group 1 of the tasks).
- [A wait that nothing ends, and a `ctl` client that waits out its 75 seconds] → `money_lost` goes through the four places and `session_lost` through `touches` and `looking`; a test loses the session, and another stops the bot, with each command at each of its waits, and finds no task left.
- [`spawn` in front of one of the four is answered `spawned` where it had a refusal] → What is refused in the call that gives the command is refused in the first round trip; a new test in `bot.rs` spawns a `pay` to the avatar's own UUID and one by a name the grid is asked for, and a `touch` that looks first.
- [The fee of a group and a payment of a task share a place while the groups have not moved] → Two kinds of entry, and every reader of the place says which it expects; the tests of `group.rs` for a fee stay as they are.
- [A closure owns what it captures, so what a command gathered is moved into each closure and out again] → A handful of strings and UUIDs for each step; nothing large.

## Migration Plan

Nothing to migrate: no command, config, log line or row of the transactions file changes.

What stays parked after this change, in the order it moves: the groups, with the searches of invitations and the fee; the requests that wait, with what they file, where `filing` and `folders` become waits for a job. After those, what this change left apart can be put together where the order allows it: the searches, and the waits for an object to be described.

## Open Questions

None.
