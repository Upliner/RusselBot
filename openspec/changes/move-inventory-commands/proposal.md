## Why

`add-async-runtime` gave the bot a runtime, and `move-avatar-lookup` moved the commands that name an avatar onto it. The commands that ask the inventory still wait by hand: each is cut at the worker's answer, with what comes after it named by a variant of the enum `Then` and carried out by one `match` for all seven of them, and `attach`, `wear` and `detach` are cut again where they wait for the simulator to show an object on the avatar or to take it off. This is the second of the families that `add-async-runtime` left parked.

## What Changes

- **The commands that ask the inventory become tasks of the runtime:** `inventory`, `attach`, `wear`, `detach` (and `unwear`), `anim`, `sound` and `tplm`. Each is written as one function that waits for the inventory where it needs it and goes on from there.
- **A question to the inventory worker is one wait**, for whichever command asks: the worker's answer, the worker that is given up on, and the simulator or the session that went meanwhile.
- **`attach` and `wear` wait for their object to show on the avatar as a wait of the runtime**, and `detach` for its objects to go.
- **`tplm` waits for the end of its teleport as `tp` does**, in the same function.
- **What goes:** the enum `Then`, the function that carries out its variants, and the table of commands that wait for an inventory job as it is.
- **No behaviour changes.** The answers, the refusals, the lines of the operator log, the time limits and what a `spawn` in front of one of these commands is answered with are the ones the specs give today. Where one call refuses several inventory commands at once (the simulator changed, the session was lost, the worker was given up on), they are refused in the order they were given; today that order is the one of a hash table, which is none.

Not in this change: what asks the inventory without a command waiting for it, which is the comparison of the Current Outfit folder after a login and the bookkeeping in that folder after an attach or a detach; the requests that file what they accept, which move last; and the other families of `add-async-runtime`'s plan.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. No requirement changes, and `.openspec.yaml` sets `skip_specs: true`. The requirements the moved commands are held to stay where they are: `inventory-list`, `avatar-outfit`, `animation-sound`, `avatar-commands` ("Teleport to a landmark"), `rlv-restrictions`, `rlv-commands`, `command-timing` ("Answer of a spawned command") and `event-handlers`.

## Impact

- `crates/russel-core/src/commands.rs`: the seven commands as `async fn`s, the wait for an inventory job, the waits for an object to show and for objects to go, the entry points that end them; `Then`, `Pending`, `Attaching`, `start`, `find`, `find_for_attach` and `go_on` go.
- `crates/russel-core/src/bot.rs`, `crates/russel-core/src/rlv.rs`: nothing but what a changed signature asks for.
- No test of the workspace changes its body. New tests are for what the existing ones leave open: each way a wait can end for each command, whose command it is across a wait, and what the operator log says of a handler's command that is refused.
- No new dependency, no change to a config, to the startup script or to any interface.
- `docs/test-rig.md`: a section with the rig run.
