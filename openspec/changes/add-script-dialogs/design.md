# Design

## Context

See proposal.md for the motivation. What shapes the approach:

- **The messages.** `ScriptDialog` (Low 190, simulator to viewer) carries the object's UUID, the owner's first and last name as text, the object's name, the text, the chat channel, an unused image UUID, the buttons, and in a block newer simulators add, the owner's UUID. `ScriptDialogReply` (Low 191) carries the object's UUID, the channel, a button index and a button label. Neither carries an identifier of the dialog (`references/kokua/scripts/messages/message_template.msg`).
- **What a simulator does with the reply.** OpenSim reads the channel and the label and has the avatar say the label on that channel, to be heard in the whole region. It reads neither the object's UUID nor the index, does not compare the label with the buttons, and keeps no record of the dialogs it sent (`references/opensim/.../LLClientView.cs`, `HandlerScriptDialogReply`). Second Life delivers an answer sent from more than 20 metres from the object, and one sent in another region than the one whose simulator showed the dialog when the object is worn by the avatar, so it does not hold an answer to a record of dialogs either (`docs/test-rig.md`, items 383 and 384). Whether it reads the object's UUID is not determined: every answer tried carried the UUID the dialog gave.
- **What a viewer does.** Kokua gives each dialog an identifier of its own and by default keeps one open dialog per object, the newer closing the older; a setting makes that one per object and channel (`llscriptfloater.cpp`). It lays the buttons out three to a row from the bottom up (`lltoastnotifypanel.cpp`). An object owned by a group arrives with an empty first name and the group's name as the last name (`llviewermessage.cpp`, `process_script_dialog`). A text box is a dialog with the one button `!!llTextBox!!`.
- **What the bot has.** `SCRIPT_DIALOG` is a named constant in `src/udp/messages.rs` and nothing decodes it. The nearest relative is the script permission request (`src/perms.rs`, `permission-requests`), which waits for `accept`. The page already shows things that wait: the invitations on the Groups tab, fed by a listing command the page sends as its own and an event that says only that something changed.
- **Commands** arrive as a name and arguments split at tabs (`src/control.rs`), and an empty argument survives the split, so `""` reaches the bot from `rslbot ctl`, from the page and from a quoted line of the Console tab or of the XMPP gateway.

## Goals / Non-Goals

**Goals:**

- A dialog can be named so that a command or a button answers the dialog the operator saw, and never a later one that took its place.
- The whole of what the bot knows of the dialogs is one module without I/O, tested without a grid.
- The page learns of dialogs the way it learns of invitations: no new mechanism on the server.
- What the bot sends is what a viewer sends.

**Non-Goals:**

- Rules that answer by themselves. Everything that would need a dialog recognised again later (an object that is rezzed anew, a menu's text) is left out with them.
- A record of dialogs that outlives the bot's process, or a time on a dialog.
- Hiding anything of a dialog under RLV. A script permission request names its object and its owner in the log and in the answers whatever `shownames` says, and a dialog does the same.

## Decisions

### `dialogs.rs`: what the bot knows, without I/O

One new module holds the counter, the waiting dialogs, the history, the reading of `<which>`, the check of a label and an index against a dialog, and the text of the listing. It takes a decoded dialog and returns what happened (waits, replaced which one); it takes a command's arguments and returns what to send or an error. The session, the command dispatch and the web hub call into it; it calls nothing. This is how `perms.rs` and `groups.rs` are built, and it lets every scenario of the capability be a unit test.

### The bot numbers the dialogs

A dialog's number is a counter that starts at 1 when the bot starts and is never used twice while the process lives, across sessions as well.

*Why not the object and the channel alone.* That pair is what the reply carries and is unique among the dialogs that wait, but not over time: a menu usually answers a button with a new dialog of the same object and channel. A button of the page bound to the pair would, on a click that comes a moment late, press a button of the new menu. A number that is never reused turns that click into an error.

*Why not a UUID as viewers use.* The operator has to type it.

The pair stays available as a form of `<which>` (`<object UUID>:<channel>`), for scripts and for the operator who knows the object.

### One waiting dialog per object and channel

The waiting dialogs are keyed by the object's UUID and the channel, and a newer dialog of the same key replaces the older, which is then gone: it is not put in the history. A viewer's default is one per object; the pair was chosen because it is what the reply names and what `<object UUID>:<channel>` then identifies, and because an object that keeps two menus open on two channels is a real case (a vendor and its owner menu).

A replaced dialog is dropped and not kept because an attachment that sends its menu again every few seconds would otherwise push everything the operator did out of the history within minutes.

At least the 100 read last are kept; the oldest is forgotten first.

### What ends a wait

| Event | The dialog |
|---|---|
| `dialog answer` carried out | goes to the history as answered, with what was sent |
| `dialog ignore` | goes to the history as ignored |
| A newer dialog of the same object and channel | is dropped |
| The bound of 100 | the oldest is dropped |
| The session ends | all are dropped |
| The avatar leaves the region | nothing |

Leaving the region ends nothing because a dialog of an attachment can still be answered after a teleport, and the bot cannot tell an attachment's dialog from that of an object left behind without asking the simulator. An answer to an object that is no longer there is said on a channel nobody listens to, which does no harm.

The history is a queue of 100 and lives until the process ends; a login does not clear it.

### The owner is what the message says

The owner's name is taken from the message: an empty first name means a group, whose name is the last name; otherwise the avatar's name is the two put together. The owner's UUID is taken from the block that carries it and is unknown without it. The bot does not ask the simulator who owns the object, as it does before it decides a script permission request, because nothing is decided by the owner here: the owner is shown to the operator and is one way to name a dialog in a command, and the operator sees which dialog was answered.

### Reading `<which>`

In this order: digits only, the number; the word `last`; a UUID, a colon and a channel; a UUID; a name in the forms an entry of `permission-requests` has. The first form that fits is taken, so an avatar whose name is all digits, or `last`, is named as `12345.resident`.

Every form but the number resolves among the dialogs that wait. The number is looked for among them first and then in the history, only to say which of three things is the case: it waits, it was answered or ignored, or the bot knows no such dialog.

A UUID matches the object's or the owner's, as a UUID entry matches a script permission request. A name matches the owner when the owner is an avatar. Where several match, the one read last is taken, as `accept <kind> <who>` does.

### What an answer has to be

- **Buttons, by label.** The label has to be one of the buttons, compared byte for byte; the index sent is that of the first button with that label. Without this check the bot would have to send an index it does not know, and a typing mistake would be said on the channel as it is.
- **Buttons, by index.** `""` and an index from 0, the place of the button in the message. A script cannot make a button with an empty label (the simulator refuses it), so `""` cannot be a label. The index counts from 0 because the message's own index does and because the listing gives the buttons in that order.
- **Both.** A label and an index have to name the same button, or the command is refused. The other reading, sending both as given, would let the operator send what no viewer can.
- **Text box.** The label is the text, any text, the empty one included, as a viewer can send. An index is refused. The index sent is 0.
- **Length.** A text of more than 254 bytes is refused and not cut: the field holds 255 with its end byte, and a door code cut short is worse than an error.

`<which>` is required and comes first because a label can be anything, `3` and `last` included.

### What is sent, and where

One `ScriptDialogReply` with the object's UUID, the channel, the index and the label, sent reliably to the simulator the avatar is in at that moment. A viewer sends it to the simulator the dialog came from; for the bot that would mean answering an attachment's dialog into a region the avatar has left. The call goes through the `Grid` trait like every other, so `FakeGrid` records it.

### RLV

One check in `rlv.rs`, applied when `dialog answer` acts, after the dialog and the button are found: on channel 0, refuse while `sendchat` is in force or a holder holds a `redirchat`. This is what Kokua does (`callback_script_dialog`), and the reason is that an answer on channel 0 is public chat the avatar says. Other channels are not held to `sendchannel`: viewers do not hold them, and scripts that restrict an avatar use dialogs on other channels to do it. `dialog list` and `dialog ignore` send nothing and are held to nothing; `dialog list` is not the exempt command of an override, like the other commands that only read.

### The listing

One line per dialog, oldest first, fields separated by tabs with `\t`, `\n`, `\r` and `\\` as in the other listings. The fixed fields come first and the buttons last, one field each, so that the number of fields says the number of buttons. The line ends of the text are kept, as `\n`: menus put their choices in the text, one to a line, and label the buttons `1`, `2`, `3`.

### Web

- **The event carries no list.** The hub gets a "dialogs have changed" event beside "groups have changed", raised by a flag the dialogs module sets, and the page asks with `dialog list` or `dialog list all`, marked as its own. These two join the fixed list the server accepts as the page's own.
- **The page asks when it opens,** not when the tab is first shown, because the mark on the tab's label has to be right on every tab from the start.
- **Buttons send the number and the index** (`dialog answer <number> "" <index>`), so a label with odd spaces or signs is never compared, and a click on a row that is no longer current is refused by the number.
- **Layout.** Three buttons to a row, rows from the bottom up, in a grid; the same on a phone.
- **The checkbox** is plain page state: unticked when the page opens, kept across tabs, not stored in the browser.
- **History rows** are built from the same listing and have no control that sends.

### The rig

The asker box of `test-rig/asker.py` gets two commands on its channel: `dialog <channel> <label>...` sends the speaker an `llDialog` with those buttons and a two-line text, `textbox <channel>` an `llTextBox`. The box listens on that channel and says on channel 0 what it heard and from whom. That is enough to see a dialog arrive, be listed, be answered by label and by index, be replaced, and an answer refused under `sendchat`.

## Risks / Trade-offs

- [Second Life may treat the reply's object UUID in a way the rig does not show: check it, or place the chat at the object] → The bot sends the UUID the dialog gave, as a viewer does, so whatever the grid does with it is done. Tried on Second Life on 2026-12-01 (`docs/test-rig.md`, items 379 to 386): answers are heard, also from more than 20 metres and, by an attachment, after a teleport to another region. What the grid would do with another UUID was not tried, as the bot does not send one.
- [A script that sends dialogs without end fills the operator log with a line each] → The waiting dialogs are bounded, and one object and channel holds one place. The log line is one short line; nothing is done about the rate in this change.
- [The label check refuses an answer the script would have taken, for instance a label the operator cannot type] → The index form.
- [The history has no times and is lost with the process] → It is a look back at the last presses, not a record; the message log and its files are left alone.
- [The owner's name is text a script's simulator supplies and is not checked] → It only selects among waiting dialogs in a command the operator typed; the answer names the object by UUID.
- [An answer after a teleport goes to the new region, where an object left behind does not hear it] → The command still succeeds, as it has been handed over; the operator sees no reaction in chat. Said in the README.

## Open Questions

- Which index a viewer sends for a text box. The bot sends 0; OpenSim does not read it. To be compared with a viewer's packet when the live-grid check is made; it changes one constant.
  - Settled on 2026-12-01 from the viewers' source, not from a packet: 0, so the constant stands. The text box is the dialog's one button and gets the form index 0 (`LLNotificationForm::addElement`, `llnotifications.cpp`); the toast answers with the text under that button's name, or with `true` for an empty text (`LLToastScriptTextbox::onClickSubmit`), either of which `LLNotification::getSelectedOption` takes for the pressed button, and `callback_script_dialog` (`llviewermessage.cpp`) sends that index with the text as the label. Kokua and Firestorm (`references/phoenix-firestorm`) agree. On Second Life a text box answered by the bot with index 0 was heard, with a text and with none (`docs/test-rig.md`, item 381).
  - Left of the live-grid check: a text box answered from more than 20 metres or after a teleport (it is the same message as a button's answer), and an answer to an object that has moved more than 20 metres within the region since it showed the dialog. An answer to the collar of an avatar that had left was not heard (item 386), as the design expects of an object that is not there.
