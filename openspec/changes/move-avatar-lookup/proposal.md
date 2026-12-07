## Why

`add-async-runtime` gave the bot a runtime and moved `tp` and `sit` onto it. The commands that name an avatar still wait by hand: each is cut in two at the lookup of the name, with the second half named by a variant of the enum `After` and carried out by one `match` for all six of them, and `addfriend` is cut again at the lookup of its folder. This is the first of the families that `add-async-runtime` left parked, and the one the others lean on: a payment and a group invitation look a name up too.

## What Changes

- **The commands that name an avatar become tasks of the runtime:** `im`, `requesttp`, `sendtp`, `addfriend`, `profile` and `group invite`. Each is written as one function that waits for its avatar where it needs it and goes on from there.
- **The lookup of a name is one wait**, for whichever command asks: the name the bot knows already, the search it starts or joins, and each way the search can end. The commands that share a search stay answered in the order they were given.
- **`addfriend` waits for its Calling Cards folder as a wait of the runtime**, in a table that the requests which file what they accept can use when their turn comes.
- **`profile` moves as far as its avatar.** Once it has asked the grid for the profile it waits where it waits today, with `scan avatars` and `friends`, and moves with them.
- **What goes:** the enum `After`, the table of commands that wait for a name, and the table of `addfriend` commands that wait for their folder.
- **No behaviour changes.** The answers, the refusals, the lines of the operator log and their order, the time limits and what a `spawn` in front of one of these commands is answered with are the ones the specs give today.

Not in this change: the lookups that a payment and an invitation into a group start for themselves, which move with the payments and the groups; `touch`, which waits for an object and moves with the payments' look for one; and the other families of `add-async-runtime`'s plan.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. No requirement changes, and `.openspec.yaml` sets `skip_specs: true`. The requirements the moved commands are held to stay where they are: `message-send` ("IM command", "Recipient resolution"), `avatar-commands` ("Request a teleport from an avatar", "Offer a teleport to an avatar"), `friend-list` ("Offer friendship command", "What addfriend refuses"), `avatar-profile`, `groups`, `command-timing` ("Answer of a spawned command") and `event-handlers`.

## Impact

- `crates/russel-core/src/commands.rs`: the six commands as `async fn`s, the wait for an avatar and the wait for a folder, the entry points that end them; `After`, `Waiting`, `Befriending`, `with_avatar` and `act` go.
- `crates/russel-core/src/commands/group.rs`: `group invite` begins a task where it parks today, and `invite` is told whose command it is.
- `crates/russel-core/src/bot.rs`: nothing but what a changed signature asks for.
- No test of the workspace changes its body. New tests are for what the existing ones leave open: the order of two commands behind one search, and each way a wait can end for each command.
- No new dependency, no change to a config, to the startup script or to any interface.
- `docs/test-rig.md`: a section with the rig run.
