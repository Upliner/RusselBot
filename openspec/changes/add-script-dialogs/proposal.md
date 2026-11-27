# Proposal

## Why

Scripted objects talk to an avatar through dialogs: a menu of buttons (`llDialog`) or a box to type into (`llTextBox`). The bot drops every one of them unread, so a collar's menu, a vendor's choice, a door's code box and a game's "Join" button all wait for nobody, and the operator who has to press one logs in with a viewer, which throws the bot off the grid. The bot now reads the dialogs, keeps them, and lets the operator answer them from every interface and from a tab of the page.

## What Changes

- **Dialogs are read.** The bot reads every script dialog sent to its avatar: the object and its owner, the text, the chat channel, and the buttons or the fact that it is a text box.
- **Every dialog gets a number.** A script dialog carries no identifier of its own: the answer names only the object and the chat channel. The bot numbers each dialog it reads, counting up from 1, and never uses a number twice while it runs.
- **Dialogs wait** until the operator answers or ignores them. The bot keeps the latest dialog of each object and channel, and a newer one of the same object and channel replaces the older. Nothing is answered by the bot itself: there are no rules.
- **A history.** The 100 dialogs answered or ignored last are kept, each with what was sent, to be read and not to be answered again.
- **Commands**, taken by every interface:
  - `dialog list` lists the dialogs that wait; `dialog list all` lists the history as well.
  - `dialog answer <which> <label>` presses the button with that label, or sends `<label>` as the text of a text box.
  - `dialog answer <which> "" <index>` presses the button at that place, counted from 0, whatever its label.
  - `dialog ignore <which>` closes a dialog without an answer.
- **Naming a dialog.** `<which>` is one argument: the dialog's number; `last`; `<object UUID>:<channel>`, which names at most one waiting dialog; a UUID, of the object or of its owner; or the owner's name.
- **Web interface:** a **Dialogs** tab between Groups and Inventory:
  - the dialogs that wait, each with the object, its owner, the text, and its buttons laid out as a viewer lays them out, or a box and a Send button for a text box, and an Ignore button;
  - a checkbox that also shows the history, with what was sent and nothing to press;
  - the tab's label is marked, on every tab, while a dialog waits.
- **RLV:** an answer on channel 0 is refused while `sendchat` or a `redirchat` is in force, as RLV viewers do; other channels are not held back.
- The rig's asker box learns to send a dialog and a text box and to say what it heard.

Not in this change: answering a dialog by rule, without the operator; telling the owners of the XMPP gateway that a dialog arrived (the commands work there, the dialogs are not passed on); recording dialogs in the message log or in a log file; answering a dialog from the history again; the other things a script can pop up (`llLoadURL`, `llMapDestination`); muting an object; hiding a dialog's owner or text under `shownames` and `showloc`.

## Capabilities

### New Capabilities

- `script-dialogs`: reading the dialogs scripts send the avatar, their numbers, the dialogs that wait and the history of those that were closed, how a command names a dialog, the commands `dialog list`, `dialog answer` and `dialog ignore`, and what the operator log says.

### Modified Capabilities

- `web-ui`: the Tabs requirement gets the Dialogs tab between Groups and Inventory; new requirements for the tab, a dialog's row, answering and ignoring from the page, the history checkbox, the refreshing and the mark on the tab's label.
- `web-server`: `dialog list` and `dialog list all` join the commands accepted as the page's own; a new event says that the dialogs have changed.
- `rlv-restrictions`: a new requirement for answers on channel 0 under `sendchat` and `redirchat`, and that the other `dialog` commands are held to no restriction.

## Impact

- `src/udp/messages.rs`: decode `ScriptDialog` (today only a named constant), encode `ScriptDialogReply`.
- `src/session.rs`, `src/commands.rs` (the `Grid` trait and its fake): a dialog as a session event, the reply as a call.
- A new module for what the bot knows of the dialogs (numbers, waiting, history, naming, the listing), without I/O.
- `src/control.rs`: the `dialog` command and its arguments, the empty argument of the index form included.
- `src/rlv.rs`: the check for an answer on channel 0.
- `src/web/hub.rs`, `src/web/http.rs`, `src/main.rs`: the event and the two commands accepted as the page's own.
- `src/web/assets/` (`index.html`, `app.js`, `style.css`): the Dialogs tab.
- `test-rig/asker.py`, `docs/test-rig.md`, `README.md`.
- No new dependency and no new config key. The XMPP gateway and the Console tab take the commands as they take any other.
