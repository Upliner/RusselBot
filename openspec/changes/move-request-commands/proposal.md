## Why

`add-async-runtime` gave the bot a runtime, and five families of commands have moved onto it since. `accept` and `decline` are the last commands that wait by hand. Accepting an inventory offer or a friendship offer, and declining an inventory offer, send an answer that names a folder of the inventory, which the grid is asked for first: the command is parked as a `Filing`, with the request, its reply and whose command it is, in a table of its own, and `inventory_answered`, `tick`, `fail_jobs` and `session_lost` each have a branch that knows what a filing is. `addfriend`, which moved with the avatar lookup, waits for the same kind of folder in a third table, `folders`. Both are waits for an inventory job, for which the bot has one wait and one table since the inventory commands moved. This is the last of the families that `add-async-runtime` left parked.

## What Changes

- **`accept` and `decline` become tasks of the runtime**, for every kind of request but `group`, which has its own. An `accept inventory` is written as one function that reads from top to bottom: the request taken out, the restriction, the folder asked for, the answer sent to the grid, the line and the reply; refused at any step, the request is put back where it was.
- **A request being answered waits for an inventory job as an inventory command does**: on the wait `ask_inventory` gives, in `jobs`. `Filing` and the table `filing` go.
- **`addfriend` waits for its folder the same way.** `FolderWait` and the table `folders` go.
- **The three kinds of wait for a job are still ended one kind after the other**, where the worker is given up on, where the avatar changes simulator and where the session is lost: the inventory's commands, then the requests being answered, then the offers of friendship. A wait in `jobs` says which it is.
- **What goes with them:** the accepting of a teleport offer and the filing of a request with no command behind them, which nothing has reached since the bot accepts only a script's request by itself, for RLV; and the loop of `session_lost` over the filings that `fail_jobs` has emptied before it.
- **No behaviour changes.** The answers, the refusals, the lines of the operator log and their order, what the grid and the inventory are asked and when, the time limits, the place a request keeps when its answer cannot be sent, what a handler is told of a request put back, and what a `spawn` in front of one of these commands is answered with are the ones of today. One order that is not defined today becomes so: several requests whose folders are given up on in one call are refused in the order their commands were given, where it is the order of a hash map.

Not in this change: the requests that wait to be decided, in `undecided` and, for invitations, in `inviting`. They are no commands: nobody waits for an answer, and each waits for several things at once, the owner of an object and the name of an experience, or the name of a group and the UUID of an inviter. They stay rows of their tables; see `design.md`. Also not here: the commands that changed how they wait in the changes before this one, and the clean-up those changes named.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. No requirement changes, and `.openspec.yaml` sets `skip_specs: true`. The requirements the moved commands are held to stay where they are: `permission-requests` ("Accept command", "Decline command", "Accepting a request", "Accepting a friendship offer", "A friendship offer that cannot be answered", "Accepting a request to be teleported", "Accepting an experience request", "Requests that wait", "Numbers of waiting requests", "Requests appear in the operator log", "RLV restrictions come before the rules"), `friend-list` ("Offer friendship command", "What addfriend refuses"), `region-teleport`, `rlv-restrictions`, `event-handlers`, `web-ui` and `command-timing` ("Answer of a spawned command").

## Impact

- `crates/russel-core/src/commands.rs`: `accept` and `decline` as `async fn`s that `handle_through` begins; `filed` as the closure that ends a filing; `InventoryWait` says whose wait it is, and `tick` and `fail_jobs` end the waits by it; `addfriend` on `ask_inventory`; `accept_command`, `decline_command`, `file`, `folder_of_type`, `Filing`, `FolderWait`, `filing` and `folders` go, and the branches of `inventory_answered`, `tick`, `fail_jobs`, `session_lost` and `next_deadline` for them.
- Nothing else: `commands/group.rs`, `commands/pay.rs`, `bot.rs` and `rt.rs` are not touched but for what a changed signature asks for.
- No test of the workspace changes its body. One helper of the test module, `nothing_waits`, reads `jobs` where it reads `folders` today. New tests are for what the existing ones leave open: each way the wait for a folder can end for each of the three commands, the order of what one call refuses, the place a request keeps, and the lines the operator log gets.
- No new dependency, no change to a config, to the startup script or to any interface.
- `docs/test-rig.md`: a section with the rig run.
