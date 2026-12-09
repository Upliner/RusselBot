## Why

A HUD is usually one object of many prims, and its buttons are child prims. The startup script cannot click one: the in-world UUIDs of an attachment and of its prims are new with every login, so a script line cannot name them. `touch` already takes the inventory item UUID of an attachment, which does not change from one login to the next, but that only ever clicks the attachment's root prim.

There is a second gap, and the script runs into it first: `touch` turns an item UUID into its attachment when the command is carried out. When the rest of the script starts before the simulator has shown the HUD on the avatar, which happens when the config has no `sit`, the touch is refused. A refused command stops the script.

## What Changes

- **A new option of `touch`, `--prim NAME`**, picks which prim of the object is clicked, by its name: `touch <item uuid> --prim Button1 --face 3`. The object is still given as it is today (an object's UUID, an attached item's UUID, or a value in an action), and NAME picks a prim of its linkset, the root among them. It works like `--face` and `--at`, which also say where the click lands.
- **A name matches as a whole**, whatever the case of its letters and the blanks around it, as `by_name()` matches. Where the bot does not yet have the names of the linkset's prims, it asks the simulator for them and waits, within the 10 seconds a touch already waits.
- **No match and two matches are refused**, and nothing is sent. Every prim of a HUD is at distance 0, so no "nearest" can break a tie, and clicking the wrong button is worse than stopping.
- **`touch` waits for an attachment by its item.** When the UUID is that of an object item in the avatar's inventory that is not attached yet, `touch` waits up to 10 seconds for it to appear on the avatar instead of refusing at once. A UUID that is no such item is answered as today. **BREAKING (timing only):** `touch` with the UUID of an object item that is not worn is still refused, but 10 seconds later instead of at once.
- **Handlers**: `--prim NAME` is written out in an action like `--face` and `--at`, and is checked when the action is set.
- `rslbot ctl help`, the README and `docs/events.md` give the new form `touch OBJECT [--prim NAME] [--face N] [--at U,V]`.

Not in this change: an object given by its name to `touch`; a `children` list of an `Object` in values; `--prim` for `sit` or `pay`; matching a prim by its description or link number; waiting for the 20-second restore of an attachment the simulator dropped (see `avatar-outfit`).

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `avatar-commands`: the `touch` command gains `--prim NAME`, with how a prim is matched, waited for and refused; and `touch` by the item UUID of an object that is not attached yet waits for the attachment.
- `event-handlers`: `touch` in an action takes `--prim NAME`, written out.

## Impact

- `russel-core`: `control.rs` (`touch_arguments` and `Request::Touch` carry the prim's name; `help()`), `commands.rs` (`start_touch` and the `touch` task: the wait for an attachment, finding the prim by name and waiting for its properties; the `Grid` trait gains what that needs), `bot.rs` (the `Grid` implementation).
- `russel-protocol`: `session.rs` (the prims of a linkset with their local ids and names, as far as the simulator has said).
- `russel-handlers`: `scripted.rs` (`--prim` in `read_touch` and `TOUCH_FORM`).
- The inventory service is asked for one item (`What::Items`) when `touch` is given a UUID that is neither a known object nor an attached item.
- README ("Touching objects", the command tables), `docs/events.md`, `docs/test-rig.md`.
