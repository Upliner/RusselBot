## Why

An action can answer, pay, press a dialog's button and move the avatar, and a handler hears when something comes off the avatar, when an avatar asks for something in an instant message, when an object speaks. What it cannot do is most of what the operator does next by hand: put the attachment back on, invite the avatar that asked into the group, offer it a teleport, touch the object, start a dance. `docs/events.md` lists these commands as waiting, each for the same two things: typed arguments, and a rule where a command's own events could fire it again.

## What Changes

- **Teleports with others in an action**: `tplm ITEM`, which teleports by a landmark and is answered on arrival as `tp` is; `requesttp AVATAR [WORD...]`, which asks an avatar for a teleport; and `sendtp AVATAR [WORD...]`, which offers one.
- **`touch OBJECT [--face N] [--at U,V]`** in an action, with OBJECT a UUID written out or a value that is an `Object`.
- **Offers in an action**: `addfriend AVATAR [WORD...]` and `group invite GROUP AVATAR`. `group chat` and `group invite` are then the two forms of `group` an action may use.
- **The inventory in an action**: `attach ITEM [BODY PART...]`, `wear ITEM`, `detach WHAT...`, `anim play ITEM`, `anim stop ITEM` and `sound ITEM`. ITEM is written out, a UUID or a path, or a value of the type `uuid` or `Item`, such as `$ev.item` of an `attachment` event.
- **Every argument is typed.** An avatar is one written word or an `Avatar`; a message's words are written or `string` values; options, body parts and paths are written out, and no `$` value is read as one.
- **Each is carried out as the operator's command of that name**, held to RLV as what the bot does by itself, and the action waits for its answer: for the arrival after `tplm`, for the object to show after `attach`.
- **`tplm` and `requesttp` put the bot in manual mode**, as they do for the operator. `tplm` joins the commands whose `teleport`, `region` and `sit` events are held back from the scripted handlers while they run.
- **Events of an action's attachments are held back.** While an `attach`, a `wear` or a `detach` of an action is being carried out, the `attachment` events that fire are handed to no scripted handler, so a handler that puts back what came off does not fire the handler that takes it off.

Not in this change: `persist`, `group join`, `group leave` and `group activate` in an action; `list` in an action, which would let a handler change what filters read; the commands that only answer with text, such as `inventory`, `scan` and `status`; `removefriend`, which the bot does not have; a path or a body part as a value.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `event-handlers`: eleven commands join those an action may use, with how their arguments are read; `tplm` and `requesttp` change the placement mode; `tplm` holds movement events back, and the outfit commands hold `attachment` events back.

## Impact

- `crates/russel-handlers/src/scripted.rs`: the commands of an action, their check at `enable`, the requests they build, and the families of events a flight holds back.
- `crates/russel-core`: nothing; every request exists (`Request::Tplm`, `AskTp`, `SendTp`, `Touch`, `AddFriend`, `Group`, `Attach`, `Wear`, `Detach`, `Anim`, `Sound`), and a handler's command already fires `moved` with its name.
- `README.md` ("Event handlers"), `docs/events.md`, `docs/test-rig.md`.
- No startup script that works today changes its meaning: each of these commands was refused in an action before.
