# Tasks

## 1. Dialogs on the rig

- [x] 1.1 In `test-rig/asker.py`, give the box's script two commands on its channel: `dialog <channel> <label>...` sends the speaker an `llDialog` with those buttons and a text of two lines, `textbox <channel>` an `llTextBox`; the box then listens on that channel and says on channel 0 `heard <channel>: <message> from <name>`; verify with `listen.py` running that `rslbot ctl say /78 dialog -7700 Red Green Blue` makes the box send a `ScriptDialog` to the bot (seen in the bot's debug output as an undecoded message 190 before group 2, as a dialog after it)
- [x] 1.2 `docs/test-rig.md`: the two commands of the asker box in its section, with one example each; verify that each command shown runs as written

## 2. Messages, events and the session

- [x] 2.1 In `src/udp/messages.rs`, decode `ScriptDialog` (Low 190) into `Incoming::ScriptDialog` with the object's UUID, first and last name, object name, text, channel, the button labels and the owner's UUID from the `OwnerData` block when there is one, and encode `ScriptDialogReply` (Low 191, reliable, zerocoded) with agent, session, object, channel, index and label; verify with unit tests on bytes built from the template: with and without `OwnerData`, with 13 buttons, with a text of two lines, and the encoded reply field by field
- [x] 2.2 In `src/session.rs`, emit a `SessionEvent` for a decoded dialog and send nothing on its account; add `answer_dialog(object, channel, index, label)` to the `Grid` trait, to `Live` (to the simulator the avatar is in) and to `FakeGrid`; verify with session tests that a received `ScriptDialog` yields the event and no outgoing message, and that the call sends the one reply

## 3. What the bot knows of the dialogs (`src/dialogs.rs`, pure)

- [x] 3.1 The dialog record (kind from the `!!llTextBox!!` button, owner as avatar or group from the first name, at most 12 buttons), the counter, the waiting dialogs keyed by object and channel with the bound of 100, replacement, clearing at the end of a session and not at a region change, and a change flag for the web interface; verify with unit tests for the scenarios of `script-dialogs` "Read script dialogs", "Dialog numbers" and "Dialogs that wait", and that the flag is raised by an arrival, a replacement and a clearing
- [x] 3.2 The history: closing as answered with what was sent or as ignored, the queue of 100, kept across sessions; verify with unit tests for the scenarios of "History of closed dialogs"
- [x] 3.3 Reading `<which>` in the order of its forms and resolving it, with the three errors (no form fits, none waits or matches, the number of a closed dialog); verify with unit tests for every scenario of "Naming a dialog", and for `last` and an all-digit word taken as the keyword and the number, a channel that does not fit 32 bits, and a group's name that matches nothing
- [x] 3.4 Checking an answer against a dialog: by label, by index, by both, the text box, the 254 bytes, each error with what it names; verify with unit tests for the scenarios of "Dialog answer command" that need no grid, the duplicate label among them
- [x] 3.5 The listing: the eleven fixed fields, the buttons after them, the escapes, waiting only or all, in the order of the numbers; verify with unit tests for every scenario of "Dialog list command" and that a text and a label with a tab, line ends and a backslash stay one line

## 4. Dialog commands

- [x] 4.1 `src/control.rs`: parse `dialog list [all]`, `dialog answer <which> <label> [<index>]` and `dialog ignore <which>`, keeping an empty `<label>`, with the error that names the forms; verify with parser tests for the scenarios of "Malformed dialog commands", for `dialog answer 6 "" 2` from a tab-separated line and from a quoted line as the Console tab and the XMPP gateway split it, and that `rslbot ctl dialog answer 6 "" 2` passes the empty argument on
- [x] 4.2 `src/commands.rs`: feed the session's dialog event into the dialogs, carry out the three commands (`dialog list` whether or not connected and never the exempt command of an override, `dialog answer` only in a region and through `Grid::answer_dialog`, `dialog ignore` without sending), with the answers the spec names; verify with command tests on `FakeGrid` for the scenarios of "Dialog answer command" and "Dialog ignore command", "Between logins" included, and that neither command changes the placement mode
- [x] 4.3 The operator log lines for a dialog read, for an answer and an ignore carried out, and for a refusal, and none for `dialog list`; verify with tests for the scenarios of "Dialogs appear in the operator log"

## 5. RLV

- [x] 5.1 `src/rlv.rs`: the check for an answer on channel 0 under `sendchat` and under a held `redirchat`, called from `dialog answer` once the dialog and what is to be sent are found, with the error of "Operator commands under restrictions"; verify with tests for every scenario of `rlv-restrictions` "Dialog answers on channel 0", the override and RLV off among them, and that a wrong label under `sendchat` is answered with the label's error

## 6. Web server

- [x] 6.1 `Hub::dialogs_changed()` and its event, published by `Bot` when the dialogs raise their flag, at login and when the session ends; verify with hub tests for the scenarios of `web-server` "Changes of the dialogs on the event stream", one of them over a real event stream
- [x] 6.2 `http::may_be_own` takes `dialog list` and `dialog list all`, and the refusal names seven commands; verify with web tests for the scenarios of "Requests the page makes by itself", and that an own `dialog list` leaves no log line and keeps an override

## 7. Web page

- [x] 7.1 `dialogs` in `TABS` and in the `<nav>` between Groups and Inventory with its mark, the section with the checkbox, the refresh button and the place for the rows, the refreshes (when the page opens, on the `dialogs` event, on the checkbox, after finding the bot, by the button); verify in a browser against the rig the scenarios of "Tabs", "Dialogs tab", "Refreshing the dialogs" and "Waiting dialogs are marked", at 360 pixels wide too
- [x] 7.2 A waiting dialog's row: number, object, owner with the group mark, channel, the text with its line ends, the buttons three to a row from the bottom up, the text box with its Send button, the Ignore button, in both themes; verify in a browser the scenarios of "A dialog's row", and with `web.py` and a dialog whose object name, text and label are markup that they are shown as text
- [x] 7.3 Answering and ignoring: the commands a button, Send, Enter and Ignore send, the row under way, the error in the row, the list asked for again, the typed text kept across a refresh; verify in a browser against the rig the scenarios of "Answering a dialog from the page", the row that is no longer current by having the box send its menu again from `rslbot ctl` between the page's load and the press
- [x] 7.4 The history: the rows of closed dialogs below the waiting ones and set apart, the state, the marked button or the text sent, nothing to press, the checkbox unticked on every load; verify in a browser the scenarios of "History on the Dialogs tab"

## 8. Documentation

- [x] 8.1 README: a "Script dialogs" section under "Control socket" (the three commands, the forms of `<which>`, the index form and why its label is `""`, the listing's fields, what waits and what the history keeps, that an answer after a teleport reaches only what came along); the channel 0 rule in the RLV section; the Dialogs tab in "Web interface"; verify that each command shown runs as written against the rig
- [x] 8.2 `russelbot.example.toml`: nothing to add (no config key); verify that the example's tests still pass

## 9. End to end

- [x] 9.1 On the rig, with the asker box: a dialog listed, answered by label, by index and by `<object UUID>:<channel>`, the box saying what it heard; a menu sent again and the stale number refused; a text box answered with a text and with the empty text; `dialog ignore`; an answer on channel 0 refused under `sendchat` held by a second box; and the page's Dialogs tab for each; record each as an item of `docs/test-rig.md` with what was expected and what happened
- [ ] 9.2 On Second Life, with an object of one's own: a dialog and a text box answered from the bot at more than 20 metres from the object and after a teleport of the avatar wearing it, to see what the grid does with the reply's object UUID; compare the index a viewer sends for a text box with the bot's 0; settle the open question of design.md and note the answers there and in the README; verify that each item is in `docs/test-rig.md` with its outcome
  - Done on 2026-12-01 but for one thing (`docs/test-rig.md`, items 379 to 386; design.md, Open Questions): a text box answered from more than 20 metres or after a teleport. What the grid does with the object's UUID stays undetermined, as the bot sends no other.
- [x] 9.3 Run `cargo test`, `cargo clippy` and `cargo fmt --check`, and `openspec validate add-script-dialogs --strict`; verify that all four pass
