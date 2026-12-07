## Why

`add-async-runtime` gave the bot a runtime, and three families of commands have moved onto it since. `pay`, `prices`, `payees` and `touch` still wait by hand. A payment is the longest wait the bot has: for a name the grid has to find, for the grid to say that a UUID is an avatar's, for the simulator to describe an object, for what the object offers and whose it is, for its owner's name, and at last for the grid's word on the payment sent. Today that is one function, `advance`, which is entered again from the top for every one of these and finds out by what the command has gathered how far it got. `touch` is carried out a second time from the start once its object is described. This is the fourth of the families that `add-async-runtime` left parked.

## What Changes

- **`pay`, `prices` and `payees` become tasks of the runtime.** A payment is written as one function that reads from top to bottom: whom it goes to, what an object offers, the checks, the payment, the grid's word on it.
- **`touch` becomes a task**, with its two waits: for the object to be described, where a restriction needs to know what it is, and for the touch that the simulator connection holds until it knows the object.
- **What a payment command waits for is one wait**, whichever of the things above it is. The place of the one payment under way, the queue of the handlers' payments, and the tables of `prices` and `payees` stay, and hold those waits.
- **`money_again` stays what finds that a wait is over**, wherever it is called today, and goes through the commands in the order it does today.
- **What goes:** `advance` and the stages it steps through, the record of what a command has gathered so far, and the second carrying out of a `touch`.
- **No behaviour changes.** The answers, the refusals, the lines of the operator log and their order, the transactions recorded, what counts against the limit, the time limits, what the grid and the simulator are asked, and what a `spawn` in front of one of these commands is answered with are the ones of today.

Not in this change: the fee of a group, which stays a payment under way with no task behind it until the groups move; the search for a payee's name, which stays the payments' own and does not join the one the other commands share; one table for every command that waits for an object to be described; and the other families of `add-async-runtime`'s plan.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. No requirement changes, and `.openspec.yaml` sets `skip_specs: true`. The requirements the moved commands are held to stay where they are: `payments`, `transaction-log`, `avatar-commands` ("Touch command"), `rlv-restrictions` ("Touching"), `groups` (the fee), `command-timing` ("Answer of a spawned command") and `event-handlers`.

## Impact

- `crates/russel-core/src/commands/pay.rs`: the three commands as `async fn`s, the wait of a payment command, `money_again` and the entry points that end a wait; `advance`, `begin`, `Advance`, `Stage::Start`, `late_reason` and `Wait` as it is go.
- `crates/russel-core/src/commands.rs`: `touch` as an `async fn`, `looking` and `touches` as tables of waits; `Looking`, `look` and the second `handle_from` of `look_again` go.
- `crates/russel-core/src/commands/group.rs`, `crates/russel-core/src/bot.rs`: nothing but what a changed signature asks for.
- No test of the workspace changes its body. New tests are for what the existing ones leave open: each way a wait can end for each command, the order of what one call answers, what a second payment is told is under way, and the lines the operator log gets.
- No new dependency, no change to a config, to the startup script, to the transactions file or to any interface.
- `docs/test-rig.md`: a section with the rig run.
