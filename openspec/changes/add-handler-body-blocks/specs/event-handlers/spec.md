# Spec Delta

## MODIFIED Requirements

### Requirement: Action
`handler NAME action COMMAND...` SHALL set what the handler does. With several arguments they SHALL be the words of one command. With one argument it SHALL be read as the startup script is read (see `startup-script`, "Script lines" and "Arguments of a command"): one command per line, a block among them (see `handler-bodies`). With no argument, and with the one argument `-`, the body SHALL be asked for or read as `handler-bodies` says. The word `try` in front of a command SHALL mark it as one whose refusal does not stop the action. The word `spawn` in front of a command SHALL mark it as one whose answer the action does not wait for (see "Spawn in an action"); a command with both marks SHALL have `try` first.

#### Scenario: One command
- **WHEN** `handler greet action im $ev.sender $params.message` is run
- **THEN** the action is the one command `im` with two values

#### Scenario: Several commands
- **WHEN** the startup script has `handler greet action "` followed by the lines `try im $ev.sender hello`, `im $ev.sender $params.message` and `"`
- **THEN** the action has two commands, the first marked with `try`

#### Scenario: Both marks
- **WHEN** `handler club action try spawn tp 128 128 25 Club` is run
- **THEN** the action is the one command `tp`, marked with `try` and with `spawn`, and `handler club show` gives it back as written

#### Scenario: The marks the other way round
- **WHEN** `handler club action spawn try tp 128 128 25 Club` is run
- **THEN** the command is answered with an error saying that `try` comes first

#### Scenario: A block as the one argument
- **WHEN** `handler test action` is run with one argument of the lines `handler timer1 action`, `say tick` and `end`
- **THEN** the action of `test` is the one command that sets the action of `timer1` to `say tick`

### Requirement: Commands an action may use
An action SHALL use only `im` (see `message-send`); `say`, `shout` and `whisper` (see "Chat in an action"); `group chat` (see "Group chat in an action"); `accept` and `decline` with a request (see "Answering a request"); `pay` (see "Pay in an action"); `dialog answer` and `dialog ignore` with a dialog (see "Answering a dialog"); `tp`, `sit`, `stand` and `home` (see "Movement in an action"); `tplm`, `requesttp` and `sendtp` (see "Teleports with others in an action"); `touch` (see "Touch in an action"); `addfriend` and `group invite` (see "Offers in an action"); `attach`, `wear`, `detach`, `anim` and `sound` (see "The inventory in an action"); `ding` (see "Ding in an action"); `sleep` (see "Sleep in an action"); every form of `handler` that changes a handler, on any handler, by its name or as `this` or `parent` (see "This and parent in an action", "Writing a variable in an action" and "Changing handlers in an action"), a block among them (see `handler-bodies`); and `global NAME` with `set`, `add`, `remove` or `clear`. Any other command, any other form of `group` or of `dialog`, `handler list`, the forms `show` and `param` of `handler` with nothing after `param`, `param PARAM show`, and any other form of `global` SHALL be answered with an error when the action is set. A handler for a `sent` event whose action uses `im`, `say`, `shout`, `whisper` or `group chat` SHALL be refused by `enable`, since what it sent would fire it, or another handler for a `sent` event, again. A handler for a `money` event other than `money:received`, the family `money` among them, whose action uses `pay` SHALL be refused by `enable`, since its payment would fire it, or another such handler, again. A handler for a `dialog_closed` event whose action uses `dialog answer` or `dialog ignore` SHALL be refused by `enable`, since the dialog it tells of is closed. A handler for a `moved` event, the family `moved` among them, whose action uses `tp`, `tplm`, `requesttp`, `sit`, `stand` or `home` SHALL be refused by `enable`, since its movement would fire it, or another handler for a `moved` event, again.

#### Scenario: Not for an action
- **WHEN** `handler greet action quit` is run
- **THEN** the command is answered with an error naming `quit` and the commands an action may use

#### Scenario: Another family
- **WHEN** `handler greet action handler other pause reset` is run
- **THEN** the action is accepted, and a firing of `greet` forgets the pauses of `other`

#### Scenario: A form that only answers
- **WHEN** `handler greet action handler other show` or `handler greet action handler list` is run
- **THEN** the command is answered with an error naming the form and saying that an action changes handlers and does not show them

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

#### Scenario: Other commands that move
- **WHEN** `handler greet action persist` or `handler greet action group join 01234567-9abc-defe-dcba-987654321000` is run
- **THEN** the command is answered with an error naming the command and the commands an action may use

#### Scenario: Commands that only answer
- **WHEN** `handler greet action inventory`, `handler greet action scan` or `handler greet action status` is run
- **THEN** the command is answered with an error naming the command and the commands an action may use

#### Scenario: Lists are not for an action
- **WHEN** `handler greet action list trusted add $ev.sender` is run
- **THEN** the command is answered with an error naming `list` and the commands an action may use

#### Scenario: A ding is for an action
- **WHEN** `handler greet action ding message-new-instant.ogg local web` is run
- **THEN** the action is accepted, and `handler greet show` gives it back as written

#### Scenario: A sleep is for an action
- **WHEN** `handler greet action sleep 3s` is run
- **THEN** the action is accepted, and `handler greet show` gives it back as written

#### Scenario: A movement for every movement
- **WHEN** the handler `back` is for `moved:tp`, has the action `home`, and `handler back enable` is run
- **THEN** the command is answered with an error saying that a handler for `moved` does not move the avatar, and so is a handler for `moved` whose action is `stand`

#### Scenario: A message for a movement
- **WHEN** the handler `watch` is for `moved`, has the action `im "Rig Owner" moved`, and `handler watch enable` is run
- **THEN** `enable` succeeds

#### Scenario: A movement for a change of the placement
- **WHEN** the handler `keep` is for `placement`, has the test `$ev.mode == manual` and the action `home`, and `handler keep enable` is run
- **THEN** `enable` succeeds

#### Scenario: The handler by another word
- **WHEN** `handler greet:seen action handler parent pause start $ev.to` is run
- **THEN** the action is accepted, as with `greet` written in the place of `parent`

#### Scenario: The globals listed by an action
- **WHEN** `handler greet action global` is run
- **THEN** the command is answered with an error naming the forms of `global` an action may use

### Requirement: Writing a variable in an action
`handler TARGET param PARAM FORM` and `global NAME FORM` SHALL be commands of an action where FORM is `set VALUE...`, `add VALUE...`, `remove VALUE...` or `clear`. TARGET SHALL be any handler, by its name or as `this` or `parent`. A firing SHALL change the variable as the same command of the operator does (see `variables`). `handler TARGET param PARAM type` and `delete` SHALL be commands of an action as "Changing handlers in an action" says. `show`, and `type`, `delete` and `show` of `global`, SHALL be refused when the action is set.

#### Scenario: Greeted once
- **WHEN** `greet` for `im:avatar` has the parameter `seen` of the type `set<Avatar>`, the test `$ev.sender not in $params.seen` and the commands `im $ev.sender hello` and `handler this param seen add $ev.sender`, and Jane Doe sends the avatar two messages a minute apart
- **THEN** she receives `hello` once, and `handler greet param seen show` gives her UUID

#### Scenario: Forgotten by the operator
- **WHEN** `rslbot ctl handler greet param seen clear` is then run and Jane Doe sends a third message
- **THEN** she receives `hello` again

#### Scenario: A text every handler reads
- **WHEN** `note` for `im:avatar` has the action `global last set $ev.text`, `tell` for `request:tp` has the commands `accept $ev` and `im $ev.sender $globals.last`, Jane Doe sends the avatar `see you at eight`, and John Roe then offers a teleport
- **THEN** John Roe receives `see you at eight`

#### Scenario: A set of the handler depended on
- **WHEN** `greet:seen` for `sent:im` has the action `handler parent param seen add $ev.to`, and the operator sends Jane Doe an instant message before she has written
- **THEN** the parameter `seen` of `greet` holds Jane Doe, and her first message is not answered with `hello`

#### Scenario: Taken out again
- **WHEN** `bye` for `avatar:left` has the action `global here remove $ev.avatar`, the global `here` of the type `set<Avatar>` holds Jane Doe by her UUID, and she leaves the region
- **THEN** the set holds her no longer

#### Scenario: A form that is the operator's
- **WHEN** `handler greet action handler this param seen show` or `handler greet action global last type string` is run
- **THEN** the command is answered with an error naming `set`, `add`, `remove` and `clear`, and the action is unchanged

#### Scenario: A parameter of another family
- **WHEN** `other` has the parameter `seen` of the type `set<Avatar>` holding Jane Doe, and `greet` with the action `handler other param seen clear` fires
- **THEN** `seen` of `other` holds nothing

#### Scenario: A parameter of another family that is not there
- **WHEN** `other` has no parameter `seen`, and `greet` with the action `handler other param seen clear` fires
- **THEN** the command is refused as the operator's would be, the action has failed, and the operator log names `greet` and `seen`

### Requirement: Enabling a handler
`handler NAME enable` SHALL be answered with an error, and leave the handler disabled, unless: the handler has an action; a handler for `timer` has a pace; every field its tests, pause key and action name exists on its event; every parameter, its own or of the handler it depends on, and every global they read exists and, where it is neither a list nor a set, has a value; every global its action writes and every parameter it writes of a handler of its family exists, and a number it counts on with `add` or `remove` has a value; every test and every command of the action fits its types, the values an action writes among them (see "The values an action writes"); and, for every enabled handler of its family, the values of each `pause start` fit the pause key of the handler it names. A command of the action on a handler outside its family SHALL be checked when the firing carries it out, not by `enable` (see "Changing handlers in an action"), and the lines of a block in it SHALL be checked against their handler's event when that handler is enabled. A parameter the handler does not read SHALL NOT be asked for a value, one it only writes among them, but for a number it counts on. `enable` on an enabled handler SHALL succeed and say that nothing changed.

#### Scenario: Parameter without a value
- **WHEN** `greet` has the parameter `message` with no value and the action `im $ev.sender $params.message`, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `message` and `handler greet param message set`

#### Scenario: No action
- **WHEN** `greet` has an event and no action and `handler greet enable` is run
- **THEN** the command is answered with an error naming `action`

#### Scenario: Family checked
- **WHEN** `greet` has the pause key `$ev.sender` and `$ev.text`, `greet:pause` has the action `handler greet pause start $ev.to`, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `greet:pause` and the two values of the key

#### Scenario: No such list
- **WHEN** `tp` for `request:tp` has the test `$ev.sender in $globals.trusted`, there is no global `trusted`, and `handler tp enable` is run
- **THEN** the command is answered with an error naming `trusted` and `global trusted type`

#### Scenario: A list without a type
- **WHEN** the global `trusted` has the type `Avatar`, which is no list, `tp` has the test `$ev.sender in $globals.trusted`, and `handler tp enable` is run
- **THEN** the command is answered with an error saying that `trusted` is an `Avatar`, and that the right of `in` is a list or a set

#### Scenario: A timer without a pace
- **WHEN** `hourly` for `timer` has the action `say Still here.` and no pace, and `handler hourly enable` is run
- **THEN** the command is answered with an error naming `handler hourly rate pace`, and after `handler hourly rate pace 1h` it succeeds

#### Scenario: A global without a value
- **WHEN** the global `greeting` of the type `string` was made and never set, `greet` has the action `im $ev.sender $globals.greeting`, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `greeting` and `global greeting set`

#### Scenario: A parameter nothing reads
- **WHEN** `greet` has the parameter `spare` with no value, which neither its filter, its pause key nor its action names, and `handler greet enable` is run
- **THEN** the command succeeds

#### Scenario: A set that holds nothing
- **WHEN** `tp` has the parameter `trusted` of the type `set<Avatar>`, which holds nothing, and the test `$ev.sender in $params.trusted`, and `handler tp enable` is run
- **THEN** the command succeeds, and the test holds for no offer

#### Scenario: A parameter that is only written
- **WHEN** `note` has the parameter `last` of the type `string` with no value and the action `handler this param last set $ev.text`, and `handler note enable` is run
- **THEN** the command succeeds

#### Scenario: A value of the handler depended on that is missing
- **WHEN** `greet` has the parameter `message` with no value, `greet:again` has the action `im $ev.sender $parent.params.message`, and `handler greet:again enable` is run
- **THEN** the command is answered with an error naming `message` and `handler greet param message set`

#### Scenario: A number that is counted on
- **WHEN** `greet` has the parameter `n` of the type `int` with no value and the action `handler this param n add 1`, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `n` and `handler greet param n set`, and after `handler greet param n set 0` it succeeds

#### Scenario: A number that is only set
- **WHEN** `tally` has the parameter `n` of the type `int` with no value and the action `handler this param n set $globals.guests.count()`, and `handler tally enable` is run
- **THEN** the command succeeds

#### Scenario: A parameter of another handler that is not there yet
- **WHEN** `test` has the action `handler timer1 event timer`, `handler timer1 param n type int` and `handler timer1 param n set 0`, there is no handler `timer1`, and `handler test enable` is run
- **THEN** the command succeeds, and a firing of `test` makes `timer1` with the parameter `n` of the value 0

#### Scenario: A block checked against its own event
- **WHEN** `test` for `im` has a block for `timer1` with the line `im $ev.sender hi`, and `handler test enable` is run
- **THEN** the command succeeds, and the `handler timer1 enable` after a firing has set that action of the handler for `timer` is refused, naming `$ev.sender`

## ADDED Requirements

### Requirement: Changing handlers in an action
A form of `handler` that changes a handler SHALL, in an action, be carried out as the operator's same command, with the same checks and answers, but as the handler's. Its words SHALL be taken as written and read when the firing carries it out, with no value of the firing put in, except for the keys of `pause start` and the values of a `param` write. A refusal SHALL end the action unless the command is marked with `try`.

#### Scenario: A handler made by an action
- **WHEN** `test` for `im` has the filter test `$ev.text == "start"` and the action of the example in `handler-bodies`, "Nested blocks", and an avatar sends the bot `start`
- **THEN** the avatar says `starting timer`, `timer1` is made for `timer` with the pace `1m` and the three commands, and is enabled, and every minute it says `tick tock` and, a second later, `tock tick`

#### Scenario: A second firing of the same action
- **WHEN** `timer1` is enabled and `test` fires again
- **THEN** `handler timer1 event timer` is refused, since `timer1` is enabled, the action of `test` has failed, and `timer1` goes on as before

#### Scenario: Words taken as written
- **WHEN** `test` for `im` has the action `handler other filter add $ev.text == hello`
- **THEN** a firing of `test` gives `other` the test `$ev.text == hello`, read on the events of `other`, and not the text of the message `test` fired on

#### Scenario: A handler that deletes itself
- **WHEN** `once` has the action `say bye` and `handler this delete`, and fires
- **THEN** the avatar says `bye`, and there is no handler `once` after it

### Requirement: The changes an action makes appear in the operator log
Every change a command of an action makes to a handler SHALL be written to the operator log on a line starting with `handler` and the name of the handler whose action it is, followed by the command's answer.

#### Scenario: Enabled by an action
- **WHEN** a firing of `test` enables `timer1`
- **THEN** the operator log has a line that starts with `handler test` and gives the answer of `handler timer1 enable`
