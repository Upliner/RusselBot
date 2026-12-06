## MODIFIED Requirements

### Requirement: Commands an action may use
An action SHALL use only `im` (see `message-send`); `say`, `shout` and `whisper` (see "Chat in an action"); `group chat` (see "Group chat in an action"); `accept` and `decline` with a request (see "Answering a request"); `pay` (see "Pay in an action"); `dialog answer` and `dialog ignore` with a dialog (see "Answering a dialog"); and the forms `pause start` and `pause reset` of `handler` on a handler of its own family. Any other command, any other form of `group` or of `dialog`, `handler` on another family and any other form of `handler` SHALL be answered with an error when the action is set. A handler for a `sent` event whose action uses `im`, `say`, `shout`, `whisper` or `group chat` SHALL be refused by `enable`, since what it sent would fire it, or another handler for a `sent` event, again. A handler for a `money` event other than `money:received`, the family `money` among them, whose action uses `pay` SHALL be refused by `enable`, since its payment would fire it, or another such handler, again. A handler for a `dialog_closed` event whose action uses `dialog answer` or `dialog ignore` SHALL be refused by `enable`, since the dialog it tells of is closed.

#### Scenario: Not for an action
- **WHEN** `handler greet action tp 128 128 25` is run
- **THEN** the command is answered with an error naming `tp` and the commands an action may use

#### Scenario: Another family
- **WHEN** `handler greet action handler other pause reset` is run
- **THEN** the command is answered with an error saying that an action reaches its own family only

#### Scenario: Its own family
- **WHEN** `handler greet:seen action handler greet pause start $ev.to` is run
- **THEN** the action is accepted

#### Scenario: A message for every message
- **WHEN** the handler `echo` is for `sent:im`, has the action `im $ev.to again`, and `handler echo enable` is run
- **THEN** the command is answered with an error saying that a handler for `sent` sends no instant message

#### Scenario: Answer and message
- **WHEN** the startup script has `handler tp action "` followed by the lines `accept $ev`, `try im $ev.sender coming` and `"`
- **THEN** the action has two commands, the second marked with `try`

#### Scenario: A line for every line
- **WHEN** the handler `echo` is for `sent:chat`, has the action `say again`, and `handler echo enable` is run
- **THEN** the command is answered with an error saying that a handler for `sent` says nothing

#### Scenario: From one sent event to the other
- **WHEN** the handler `relay` is for `sent:im`, has the action `say $ev.text`, and `handler relay enable` is run
- **THEN** the command is answered with an error saying that a handler for `sent` says nothing

#### Scenario: Another form of group
- **WHEN** `handler club action group leave $ev.group` is run
- **THEN** the command is answered with an error naming `group leave` and the commands an action may use

#### Scenario: A line in a group for every line
- **WHEN** the handler `echo` is for `sent:group`, has the action `group chat $ev.to again`, and `handler echo enable` is run
- **THEN** the command is answered with an error saying that a handler for `sent` says nothing

#### Scenario: A payment for every payment
- **WHEN** the handler `echo` is for `money:paid`, has the action `pay 1 avatar $ev.party.Avatar`, and `handler echo enable` is run
- **THEN** the command is answered with an error saying that only a handler for `money:received` pays among the handlers for `money`

#### Scenario: The family of money
- **WHEN** the handler `all` is for `money`, has the filter test `$ev.kind == received` and the action `pay $ev.amount avatar $ev.party.Avatar`, and `handler all enable` is run
- **THEN** the command is answered with the same error, and the same handler made for `money:received` is enabled

#### Scenario: Prices are not for an action
- **WHEN** `handler tips action prices $ev.object` is run
- **THEN** the command is answered with an error naming `prices` and the commands an action may use

#### Scenario: Listing is not for an action
- **WHEN** `handler menus action dialog list` is run
- **THEN** the command is answered with an error naming `dialog list` and the commands an action may use

#### Scenario: A closed dialog
- **WHEN** the handler `again` is for `dialog_closed`, has the action `dialog answer $ev.dialog Yes`, and `handler again enable` is run
- **THEN** the command is answered with an error saying that a handler for `dialog_closed` answers no dialog

### Requirement: What an action causes
An event that a command of an action causes SHALL be handed to no handler of this capability, `sent` events, the `money` event of an action's payment and the `dialog_closed` event of an action's answer excepted. A `sent` event of an action's command SHALL carry `by` as `handler`. The `moved` and `state` events that a command of an action causes SHALL fire as `bot-events` says, a `moved` event with `by` as `handler` and the handler's name. The `money` event of a payment that a `pay` of an action sent SHALL fire as `bot-events` says, with `by` as `handler`. The `dialog_closed` event of a dialog that a command of an action answered or ignored SHALL fire as `bot-events` says, with `by` as `handler`.

#### Scenario: A handler's own message
- **WHEN** `greet` answers Jane Doe with an instant message and `greet:pause` is for `sent:im`
- **THEN** `greet:pause` is handed the `sent:im` event of that answer

#### Scenario: An accepted teleport offer
- **WHEN** the handler `tp` accepts Jane Doe's teleport offer with `accept $ev` and the acceptance is handed to the simulator
- **THEN** a `moved:tp` event fires with `by` as `handler`, naming `tp`

#### Scenario: A handler's own payment
- **WHEN** `refund` pays Jane Doe her L$50 back, the grid confirms it, and `ledger` is for `money:paid` with the action `im "Rig Owner" $ev.text`
- **THEN** `ledger` is handed the `money:paid` event of that payment, whose `by` is `handler`, and `refund`, which is for `money:received`, is not handed it

#### Scenario: A handler's own answer
- **WHEN** `seat` answers dialog 6 with `dialog answer $ev Yes`, and `told` is for `dialog_closed:answered` with the action `im "Rig Owner" $ev.answer`
- **THEN** `told` is handed the `dialog_closed:answered` event of that answer, whose `by` is `handler`, and Rig Owner receives `Yes`

### Requirement: Tests on text
`LEFT contains RIGHT`, `LEFT starts RIGHT` and `LEFT ends RIGHT` SHALL hold when the text RIGHT is in the text LEFT, at its start, or at its end, compared letter for letter. With `not` before the operator the test SHALL hold when it is not. Both sides SHALL have the type `string`, RIGHT written out or a value. A test on any other type SHALL be refused by `enable`, but for `contains` with a list of values on its left (see "A value among a list's values").

#### Scenario: At the start
- **WHEN** `help` for `im:avatar` has the test `$ev.text starts "!help"`
- **THEN** the test holds for the message `!help me` and not for `please !help`

#### Scenario: Inside and at the end
- **WHEN** a handler for `im` has the test `$ev.text contains home`, and another the test `$ev.text ends "?"`
- **THEN** the first holds for `come home now`, the second for `where are you?`, and neither for `hello`

#### Scenario: Letter for letter
- **WHEN** a handler for `im` has the test `$ev.text contains Help` and the message is `help me`
- **THEN** the test does not hold

#### Scenario: Not
- **WHEN** a handler for `im` has the test `$ev.text not starts "!"`
- **THEN** the test holds for the message `hi` and not for `!help`

#### Scenario: A name as text
- **WHEN** a handler for `im:avatar` has the test `$ev.sender.name starts "Jane "`
- **THEN** the test holds for Jane Doe's message, and a handler with the test `$ev.sender starts Jane` is refused by `enable` with an error naming `Avatar` and `string`

#### Scenario: Not and absent
- **WHEN** a handler for `im:avatar` has the test `$ev.sender.display_name not contains x` and an avatar whose display name the bot does not know sends a message
- **THEN** the test does not hold

## ADDED Requirements

### Requirement: A value among a list's values
`LEFT contains RIGHT`, with a list of values as LEFT, SHALL hold when one of the list's values equals RIGHT, and `LEFT not contains RIGHT` when none does. RIGHT SHALL be written out and read as the type of the list's values, or be a value of that type. `starts` and `ends` SHALL NOT take a list, and a RIGHT of another type SHALL be refused by `enable`.

#### Scenario: A button
- **WHEN** a handler for `dialog:buttons` has the test `$ev.buttons contains Yes`
- **THEN** the test holds for a menu with the buttons `Yes` and `No`, and not for one with `Red` and `Green`

#### Scenario: Letter for letter
- **WHEN** the test is `$ev.buttons contains yes` and the menu has the buttons `Yes` and `No`
- **THEN** the test does not hold

#### Scenario: Part of a label
- **WHEN** the test is `$ev.buttons contains Ye` and the menu has the buttons `Yes` and `No`
- **THEN** the test does not hold, since no button is `Ye`

#### Scenario: Not among them
- **WHEN** a handler for `dialog` has the test `$ev.buttons not contains Cancel`
- **THEN** the test holds for a menu with `Yes` and `No` and for a text box, and not for a menu with `OK` and `Cancel`

#### Scenario: A permission
- **WHEN** a handler for `request:script` has the test `$ev.permissions contains attach`
- **THEN** the test holds for a script that asks to trigger animations and to attach, and not for one that asks to trigger animations only

#### Scenario: A value of another type
- **WHEN** a handler for `request:script` has the test `$ev.permissions contains teleport` and is enabled
- **THEN** `enable` is answered with an error naming `teleport` and `RequestKind`

#### Scenario: Starts takes no list
- **WHEN** a handler for `dialog` has the test `$ev.buttons starts Yes` and is enabled
- **THEN** `enable` is answered with an error naming `$ev.buttons` and `string`

### Requirement: Answering a dialog
`dialog answer DIALOG LABEL [INDEX]` in an action SHALL answer the dialog DIALOG stands for as the `dialog answer` command of `script-dialogs` does for the dialog of that number, with what "Whose commands an action's are" says. DIALOG SHALL be a value of the type `Dialog` (see `bot-events`, "The dialog as a value"). A written word in its place and any other number of arguments SHALL be answered with an error when the action is set.

#### Scenario: A seat that asks
- **WHEN** the list `trusted` of the type `Avatar` holds Jane Doe, the handler `seat` for `dialog:buttons` has the tests `$ev.object.owner in trusted` and `$ev.buttons contains Yes` and the action `dialog answer $ev Yes`, and a bench of Jane Doe sends the avatar a menu with `Yes` and `No`
- **THEN** the simulator is sent an answer with the bench, the menu's channel, the place 0 and the label `Yes`, and the dialog is closed as answered with `Yes`

#### Scenario: A number written out
- **WHEN** `handler seat action dialog answer 6 Yes` or `handler seat action dialog answer last Yes` is run
- **THEN** the command is answered with an error saying that `dialog answer` in an action takes the dialog, `$ev`

#### Scenario: No button of that label
- **WHEN** `seat` has no test on the buttons and fires for a menu with the buttons `Red` and `Green`
- **THEN** nothing is sent, the dialog still waits, the action has failed, and the operator log names `seat` and `Yes`

#### Scenario: Held back by RLV
- **WHEN** a collar holds `sendchat` and `seat` fires for a menu on channel 0
- **THEN** nothing is sent, the dialog still waits, and the operator log names `seat`, `sendchat` and the collar

#### Scenario: Not connected any more
- **WHEN** the session is lost while a command before `dialog answer $ev Yes` in the action is carried out
- **THEN** the `dialog answer` is refused and nothing is sent after the next login

### Requirement: The label and the index of an action's answer
LABEL SHALL be one word, written out or a `$` value of the type `string`, and INDEX a whole number written in digits or a value of the type `int`. They SHALL be read as `script-dialogs`, "Dialog answer command", reads them, the empty label with an index among its forms. A value of another type SHALL be refused by `enable`, and a value SHALL NOT be read as an index or as a dialog.

#### Scenario: A code for a door
- **WHEN** the handler `door` for `dialog:text` has the parameter `code` of the type `string` with the value `open sesame` and the action `dialog answer $ev $params.code`, and a door of Jane Doe sends the avatar a text box
- **THEN** the simulator is sent one answer with the label `open sesame`

#### Scenario: The first button
- **WHEN** a handler for `dialog:buttons` has the action `dialog answer $ev "" 0` and fires for a menu with the buttons `Next` and `Back`
- **THEN** the answer sent has the place 0 and the label `Next`

#### Scenario: A label that is a number
- **WHEN** a handler has the parameter `choice` of the type `string` with the value `2` and the action `dialog answer $ev $params.choice`, and fires for a menu with the buttons `1`, `2` and `3`
- **THEN** the answer sent has the place 1 and the label `2`

#### Scenario: A number is no label
- **WHEN** the parameter `choice` has the type `int` and the same action, and `enable` is run
- **THEN** the command is answered with an error naming `int` and `string`

#### Scenario: Two words
- **WHEN** `handler door action dialog answer $ev open sesame` is run
- **THEN** the command is answered with an error naming `sesame` as no index

### Requirement: Ignoring a dialog
`dialog ignore DIALOG` in an action SHALL close the dialog DIALOG stands for as ignored, as the `dialog ignore` command of `script-dialogs` does, and SHALL send nothing. DIALOG SHALL be a value of the type `Dialog`, and a written word in its place or any further argument SHALL be answered with an error when the action is set.

#### Scenario: Menus of strangers
- **WHEN** the handler `strangers` for `dialog` has the test `$ev.object.owner not in trusted` and the action `dialog ignore $ev`, and an object of John Roe, who is not in `trusted`, sends the avatar a menu
- **THEN** nothing is sent, `dialog list` does not list the menu, and `dialog list all` lists it as `ignored`

#### Scenario: Not held back by RLV
- **WHEN** a collar holds `sendchat` and `strangers` fires for a menu on channel 0
- **THEN** the menu is closed as ignored

### Requirement: A dialog that no longer waits
When the turn of a firing for a `dialog` event comes and its dialog no longer waits, the bot SHALL drop the firing before it looks at the pause: it SHALL NOT carry out the action, start a pause, count the firing towards the rate limit or write a line to the operator log. A dialog that stops waiting while the action runs SHALL have its `dialog answer` or `dialog ignore` refused as the operator's is.

#### Scenario: Two handlers for one dialog
- **WHEN** the handlers `first` and `second` are both for `dialog:buttons` with the action `dialog answer $ev Yes`, and a menu with `Yes` and `No` arrives
- **THEN** `first` answers the menu, and `second` neither acts nor writes a line

#### Scenario: Replaced before its turn
- **WHEN** `Vendor` sends its menu twice on one channel while the handler `seat` carries out an earlier action
- **THEN** `seat` acts on the second menu only

#### Scenario: Answered while the action runs
- **WHEN** the handler `ask` has the action `im "Rig Owner" $ev.text` followed by `dialog answer $ev Yes`, and the operator answers the dialog before the `dialog answer` is carried out
- **THEN** the `dialog answer` is refused saying that the dialog was answered, and the operator log names `ask` and the reason

#### Scenario: A closed dialog's event is not dropped
- **WHEN** dialog 6 is answered and a handler for `dialog_closed` waits its turn
- **THEN** the handler acts on the event, though dialog 6 no longer waits
