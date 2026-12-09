## Context

`touch` today is the `touch` task in `russel-core/src/commands.rs`. It calls `Commands::start_touch` once, or again after a look. `start_touch` parses the UUID and turns an attached item into its root prim with `Grid::attachment_prims`. It checks RLV with `touch_on(&grid.thing(object))`, and hands the object to `Session::touch`, which either sends the click or waits for the scan to describe the object (`Touch::Waiting`, until `TOUCH_WAIT` after the scan started).

The parts the change needs are mostly there already:

- `Grid::thing(object).prims` is the linkset of an object, root first; `Session::linkset` builds it from the parents the simulator described.
- `scan --of` already lists the child prims of an attachment by its item, and gets their names with `Grid::ask_properties` (ObjectSelect/ObjectDeselect). It waits for them on the quarter-second turns of `Commands::scans_due` (`self.scanning`, `next_turn`).
- `Commands::attached(item, ..)` is called whenever the simulator shows an attachment on the avatar.
- The inventory service answers `What::Items(vec![id])` through `ask_inventory` and `inventory_answer`, with `Outcome::Items`.
- In handler actions, `read_touch` (`russel-handlers/src/scripted.rs`) passes the written options through as strings, and checks them with the `touch` command's own parser (`Handlers::click`).

The startup script carries out `touch` as the control socket does, so nothing in the script runner changes.

## Goals / Non-Goals

**Goals:**
- `--prim NAME` resolved in `russel-core` from what the session knows, with no new simulator messages beyond those `scan --of` already sends.
- One path for `rslbot ctl`, the startup script, XMPP, the web console and handler actions.
- The wait for an attachment confined to UUIDs that the inventory says are object items, so a mistyped UUID is answered as fast as today.

**Non-Goals:**
- Caching prim names across regions or sessions. The session's properties table already keeps them for the stay.
- Link numbers. The simulator does not tell the viewer a prim's link number, so matching is by name only.
- Changing `Session::touch`. It goes on receiving one resolved prim.

## Decisions

### `--prim` travels with the click, and is resolved in `commands.rs`

`touch_arguments` returns `(String, Aim)`, where `Aim { click: Click, prim: Option<String> }`, and `Request::Touch` carries an `Aim`. The session only ever sees the prim's UUID and the `Click`. Resolving by name needs the turns and the properties waits that live in `Commands`, so that is where it goes.

*Alternative:* let `Session::touch` take a name and find the prim itself. Rejected: the session has no way to wait for properties for a caller, and would duplicate what `scan --of` does in `Commands`.

### The `touch` task becomes three steps

```
object  : known object / attached item  -> root prim            (as today)
          else ask inventory What::Items([uuid])
            object item  -> wait in `attached_waits` for Commands::attached(item)
                            deadline: command + TOUCH_WAIT
            otherwise    -> as today (Session::touch waits for the scan, or "not known")
prim    : no --prim      -> the object
          --prim NAME    -> prims = grid.thing(object).prims
                            names lacking? start the scan (Grid::reach(None, ..)), ask_properties,
                            wait on `scanning` turns until all named or the deadline
                            match: 1 -> that prim, 0 / >1 -> refuse
click   : RLV check on grid.thing(object) (the object given), Session::touch(prim, click)
```

The deadline for the inventory answer, the attachment and the names is one deadline, 10 seconds from the command (`TOUCH_WAIT`). This is what makes the spec's "up to 10 seconds from the command" hold however the time is split between the steps. The existing scan wait for an object the bot does not know keeps its own deadline, counted from the scan's start, as today.

A new `Grid` method, `prim_names(&self, prims: &[Uuid]) -> Vec<(Uuid, u32, Option<String>)>`, gives each prim's local id and name as far as the session has them (`Session::known`). The task needs nothing else from the session.

### Names: start the scan, then ask for the properties

`ask_properties` alone would get the names of a HUD that is already described. But "Object scan" says nothing is sent for the sake of learning objects before a scan, and a linkset's children may have been mentioned without being described. A `touch --prim` that lacks names therefore starts the scan, as a `touch` of an unknown object does, and then asks for the properties of that linkset only. A `touch --prim` whose names are all known sends nothing and starts no scan.

*Alternative:* add a third exception to "Object scan" for the properties of one linkset, with no scan. Rejected for now. It saves the scan's traffic, but a HUD's children that were only mentioned would then never be described, and the touch would fail for want of a prim rather than of a name. It can be revisited if the rig shows HUD children are always described.

### Matching

Trim both sides and compare with Unicode lower case (`str::to_lowercase`), as `by_name()` does for objects nearby. Prims whose names have not come count as unknown, not as non-matching: the touch is decided only once every prim is named. So a duplicate name can never hide behind a prim that is still unnamed.

### Waiting for an attachment

`Commands` gets `attach_waits: Vec<(Uuid /*item*/, Instant /*deadline*/, rt::Sender<AttachEnd>)>`. `Commands::attached(item, ..)` ends every wait for that item before what it does today. The return value it gives for the operator log is unchanged, because a touch never asked for the attachment. `tick` ends the waits whose deadline has passed with "the item is not attached", and `session_lost` ends them with "the session was lost".

The inventory answer is read with the existing `Whose` and `JobAnswer` machinery. `Outcome::Items` with one item whose `asset_type == ASSET_OBJECT` counts as an object item. Anything else, a failure of the job, a missing inventory service, or its deadline, falls back to today's path. The spec allows this ("answered as before this wait").

### Handler actions

`read_touch` accepts `--prim` with `--face` and `--at`: the word after it must be `Word::Literal`, or it is refused with the existing "what `--prim` takes is written out" text. `Handlers::click` already runs the options through the command's parser, so `--prim` given twice or without a name is refused when the action is set. The `Command::Touch { object, options }` shape does not change. `TOUCH_FORM` and the help text gain `[--prim NAME]`.

## Risks / Trade-offs

- [A HUD's child prims may not be described without the scan] → `--prim` starts the scan when names are lacking. The rig test (tasks, group 5) checks a HUD of several prims right after login, with and without `scan_distance`.
- [The 10-second budget is shared: an inventory answer of 2 s and a HUD shown at 9 s leaves 1 s for the names] → Names usually come in well under a second. If the rig shows otherwise, the deadline for the names alone could be extended, without a spec change beyond "up to 10 seconds".
- [`touch` of an object item that is not worn now takes 10 s to fail (BREAKING, timing only)] → It is documented in the README. A UUID that is not an object item, the usual typo, fails as fast as before.
- [A HUD attached by the 20-second restore is outside the wait] → Out of scope (see proposal). The README tells script writers to `sleep` where they rely on the restore.
- [One inventory request per `touch` of an unknown UUID] → It happens only where today the touch would fail or scan anyway. The request is one `What::Items` of one id.

## Migration Plan

None: no config and no stored state change. Scripts that worked before keep working; only the timing of the failure for an unworn object item changes.
