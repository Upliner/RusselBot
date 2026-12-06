## Why

A scripted object asks the avatar things with a dialog: a menu of buttons or a box for a text. The bot keeps every dialog for the operator and answers none, so a seat that asks "Sit here?" or a door that asks for a code stops the bot until someone types `dialog answer`. Dialogs are the part of "Requests" in `docs/events.md` that no handler hears yet.

## What Changes

- **The `dialog` events**, `dialog:buttons` and `dialog:text`, with the family `dialog`: one for every dialog the bot reads, fired when it begins to wait. It carries `number`, `object` (an `Object`, with its owner where the dialog gives the owner's UUID), `text`, `channel`, `kind` (the new enum `DialogKind`) and `buttons`, a list of `string`.
- **The `dialog_closed` events**, `dialog_closed:answered` and `dialog_closed:ignored`, with their family: one for every dialog that is answered or ignored, whoever did it. It carries `dialog`, a `Dialog`; `answer`, what was sent; and `by`, `operator` or `handler`. A dialog that is replaced by a newer one, dropped for the bound or lost with the session closes without an event.
- **The dialog as a value**: in a handler for a `dialog` event `$ev` is a `Dialog`, which the two new commands of an action take.
- **`dialog answer DIALOG LABEL [INDEX]` and `dialog ignore DIALOG` in an action.** DIALOG is a value of the type `Dialog` and never a written word; LABEL is one word, written out or a `string`; INDEX is written in digits or an `int`. They answer and ignore as the operator's commands do, held to RLV as those are. `dialog list` is not for an action.
- **A dialog that no longer waits** when a firing's turn comes drops the firing quietly, as a request that no longer waits does.
- **`contains` and `not contains` take a list of values on the left**: `$ev.buttons contains Yes` holds when one of the buttons is `Yes`. A list could only stand on the left of `in` before, which says that every value of it is listed.
- **A handler for a `dialog_closed` event uses neither `dialog` command**, and is refused by `enable` if it does.
- **`script-dialogs` no longer says that nothing answers a dialog but the operator**: a handler the operator made answers one too.

Not in this change: a dialog named in an action by a written number, `last` or its object; the label of a button by its place as a value, such as `$ev.buttons.0`; an event for a dialog that was replaced or dropped; the session's events; `perms autoaccept` as a short form.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `bot-events`: the `dialog` and `dialog_closed` events join the event names, with when each fires and what it carries; `DialogKind` joins the enum types; a list of `string` joins the lists of values, and `contains` reads a list.
- `event-handlers`: `dialog answer` and `dialog ignore` join the commands an action may use, with how their dialog, label and index are read; a firing whose dialog no longer waits is dropped; `contains` takes a list on the left; a `dialog_closed` event of an action's answer is handed to the handlers.
- `script-dialogs`: a dialog is answered on a handler's command as on the operator's, and the operator log says whose answer it was.
- `bot-handlers`: a handler can ask whether the dialog of a number still waits.

## Impact

- `crates/russel-core/src/events.rs`: `Event::Dialog` and `Event::DialogClosed` with their names and six rows of `EVENTS`; the types `Dialog` and `DialogKind`; a list of `string`.
- `crates/russel-core/src/dialogs.rs`, `crates/russel-core/src/commands/dialog.rs`: whose command closed a dialog, beside the event the modules get.
- `crates/russel-core/src/bot.rs`, `crates/russel-core/src/handler.rs`: fires the events where it takes the dialogs' events, before the modules are told; the question whether a dialog waits.
- `crates/russel-handlers/src/scripted.rs`: the two commands of an action, their check at `enable`, the dropped firing, and `contains` on a list.
- `crates/russel-web`, `crates/russel-xmpp`: nothing; both learn of a dialog a handler closed as of one the operator closed.
- `README.md`, `docs/events.md`, `docs/objects.md`, `docs/test-rig.md`.
- No startup script that works today changes its meaning: the six names and `dialog` in an action were refused before, and so was a list on the left of `contains`.
