## Why

`add-async-runtime` gave the bot a runtime, and `move-avatar-lookup` and `move-inventory-commands` moved two families of commands onto it. `scan`, `scan avatars`, `friends` and the second half of `profile` still wait by hand: each leaves an entry in a table of its own, and one function, `scans_due`, goes through the four tables four times a second and carries out whatever has become complete or late. What a command waits for can be read there and not in the command. This is the third of the families that `add-async-runtime` left parked.

## What Changes

- **`scan`, `scan avatars` and `friends` become tasks of the runtime**, and `profile`, which is one up to where its avatar is known, becomes one to its end. Each is written as one function that looks at what it waits for, and looks again at the next turn until it is complete or its time is up.
- **A turn at the poll is one wait**, for whichever command takes it. `scans_due` stays the poll: it keeps its moments, and gives each command that waits its turn, in the order it goes through them today.
- **What ends a command otherwise ends that wait**: the avatar that leaves the region, the session that is lost, the profile the grid has none of.
- **What goes:** the entries of the four tables as they are, with the command's arguments, whose it is and its reply in them, and the four loops that carry them out.
- **No behaviour changes.** The answers, the refusals, the lines of the operator log and their order, the time limits, the moments the bot looks, what it asks the simulator and the name service for, and what a `spawn` in front of one of these commands is answered with are the ones of today.

Not in this change: when the bot looks, which stays every quarter of a second while a command waits and not when what it waits for arrives; the names the listings keep; `touch`, which waits for an object to be described and moves with the payments; and the other families of `add-async-runtime`'s plan.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. No requirement changes, and `.openspec.yaml` sets `skip_specs: true`. The requirements the moved commands are held to stay where they are: `area-scan`, `avatar-scan`, `friend-list`, `avatar-profile`, `rlv-restrictions`, `web-server` ("Requests the page makes by itself"), `command-timing` ("Answer of a spawned command") and `event-handlers`.

## Impact

- `crates/russel-core/src/commands.rs`: the four commands as `async fn`s, the wait for a turn, the look of each command, the entry points that end a wait; `Scanning`, `AvatarScan`, `FriendsWait`, `profile_of` and the loops of `scans_due`, `avatar_scans_due`, `friends_due` and `profiles_due` go.
- `crates/russel-core/src/bot.rs`: nothing but what a changed signature asks for. The main loop calls `scans_due` where it does.
- No test of the workspace changes its body. New tests are for what the existing ones leave open: the order of what one look answers and of what one call refuses, who looks and when, whose command it is across a wait, and what the operator log says of a handler's and of the page's command.
- No new dependency, no change to a config, to the startup script or to any interface.
- `docs/test-rig.md`: a section with the rig run.
