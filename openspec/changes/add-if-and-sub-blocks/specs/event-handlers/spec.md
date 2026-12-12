# Spec Delta

## MODIFIED Requirements

### Requirement: Commands an action may use
An action SHALL use only `im` (see `message-send`); `say`, `shout` and `whisper` (see "Chat in an action"); `group chat` (see "Group chat in an action"); `accept` and `decline` with a request (see "Answering a request"); `pay` (see "Pay in an action"); `dialog answer` and `dialog ignore` with a dialog (see "Answering a dialog"); `tp`, `sit`, `stand` and `home` (see "Movement in an action"); `tplm`, `requesttp` and `sendtp` (see "Teleports with others in an action"); `touch` (see "Touch in an action"); `addfriend` and `group invite` (see "Offers in an action"); `attach`, `wear`, `detach`, `anim` and `sound` (see "The inventory in an action"); `ding` (see "Ding in an action"); `sleep` (see "Sleep in an action"); every form of `handler` that changes a handler, on any handler, by its name or as `this` or `parent` (see "This and parent in an action", "Writing a variable in an action" and "Changing handlers in an action"), a block among them (see `handler-bodies`); `global NAME` with `set`, `add`, `remove` or `clear`; if blocks (see `if-blocks`); and calls of subs (see `subroutines`). Any other command, `sub` among them, any other form of `group` or of `dialog`, `handler list`, the forms `show` and `param` of `handler` with nothing after `param`, `param PARAM show`, and any other form of `global` SHALL be answered with an error when the action is set. A handler for a `sent` event whose action uses `im`, `say`, `shout`, `whisper` or `group chat` SHALL be refused by `enable`, since what it sent would fire it, or another handler for a `sent` event, again. A handler for a `money` event other than `money:received`, the family `money` among them, whose action uses `pay` SHALL be refused by `enable`, since its payment would fire it, or another such handler, again. A handler for a `dialog_closed` event whose action uses `dialog answer` or `dialog ignore` SHALL be refused by `enable`, since the dialog it tells of is closed. A handler for a `moved` event, the family `moved` among them, whose action uses `tp`, `tplm`, `requesttp`, `sit`, `stand` or `home` SHALL be refused by `enable`, since its movement would fire it, or another handler for a `moved` event, again. An action SHALL use a command where a branch of one of its if blocks holds it, and where a sub it calls holds it, directly or through the subs that one calls, whether or not a firing comes to it.

#### Scenario: Not for an action
- **WHEN** `handler greet action shutdown` is run
- **THEN** the command is answered with an error naming `shutdown` and the commands an action may use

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

#### Scenario: An if block in an action
- **WHEN** `handler greet action` is run with one argument of the lines `if $ev.text == hello`, `im $ev.sender hi` and `end if`
- **THEN** the action is accepted, and `handler greet show` gives the block

#### Scenario: A sub is not defined by an action
- **WHEN** `handler greet action` is run with one argument whose first line is `sub inner`
- **THEN** the command is answered with an error naming `sub` and the commands an action may use

#### Scenario: A message in a branch for every message
- **WHEN** the handler `echo` is for `sent:im`, its action is an if block whose `else` branch holds `im $ev.to again`, and `handler echo enable` is run
- **THEN** the command is answered with an error saying that a handler for `sent` sends no instant message, though no firing might come to that branch

#### Scenario: A movement through a sub
- **WHEN** the handler `back` is for `moved:tp`, has the action `call goto "128 128 25" Club`, and the sub `goto` has the command `tp $params.spot $params.region`
- **THEN** `handler back enable` is answered with an error saying that a handler for `moved` does not move the avatar, naming `goto`

### Requirement: Enabling a handler
`handler NAME enable` SHALL be answered with an error, and leave the handler disabled, unless: the handler has an action; a handler for `timer` has a pace; every field its tests, pause key and action name exists on its event, the conditions of the if blocks of its action among them (see `if-blocks`); every parameter, its own or of the handler it depends on, and every global they read exists and, where it is neither a list nor a set, has a value; every global its action writes and every parameter it writes of a handler of its family exists, and a number it counts on with `add` or `remove` has a value; every test and every command of the action fits its types, the values an action writes among them (see "The values an action writes"); and, for every enabled handler of its family, the values of each `pause start` fit the pause key of the handler it names; and each sub its action calls exists, takes the arguments the call gives it, and holds no command that "Commands an action may use" refuses for the handler's event (see `subroutines`, "Enabling a handler that calls a sub"). A command of the action on a handler outside its family SHALL be checked when the firing carries it out, not by `enable` (see "Changing handlers in an action"), and the lines of a block in it SHALL be checked against their handler's event when that handler is enabled. A parameter the handler does not read SHALL NOT be asked for a value, one it only writes among them, but for a number it counts on. `enable` on an enabled handler SHALL succeed and say that nothing changed.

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

#### Scenario: A condition that does not fit
- **WHEN** `greet` for `im` has an if block with the condition `$ev.text > 5`, and `handler greet enable` is run
- **THEN** the command is answered with the error the filter test `$ev.text > 5` would give

#### Scenario: A sub that is not there
- **WHEN** `greet` has the action `call hello $ev.sender`, there is no sub `hello`, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `hello` and `sub list`

### Requirement: The tests of an expression
What this capability, `variables` and `value-lists` say of a handler's tests SHALL hold for the tests of its expressions: `enable` SHALL check each of them as "Enabling a handler" says, an enabled handler SHALL read the variables they name, and a `$` value in one SHALL be read as "Values in a command" says. An expression SHALL be no value: neither a pause key nor a command of an action SHALL take one. The condition of an if block SHALL be an expression (see `if-blocks`), and what this requirement says of the tests of an expression SHALL hold for its tests.

#### Scenario: A field the event does not have
- **WHEN** `scripts` for `request:script` has the expression `$ev.sender in $params.balls or $ev.price == 0` and `handler scripts enable` is run
- **THEN** the command is answered with an error naming `price`

#### Scenario: A list that does not exist
- **WHEN** the expression names `$globals.balls`, and no global `balls` was ever made, and `handler scripts enable` is run
- **THEN** the command is answered with an error naming `balls`

#### Scenario: A list an expression names
- **WHEN** `scripts` is enabled with an expression that names `$globals.balls`, and `global balls delete` is run
- **THEN** the command is answered with an error naming `scripts` and `handler scripts disable`

#### Scenario: A global an if block names
- **WHEN** `scripts` is enabled with an if block whose condition names `$globals.balls`, and `global balls delete` is run
- **THEN** the command is answered with an error naming `scripts` and `handler scripts disable`

### Requirement: A variable as a value
`$params.NAME`, `$globals.NAME` and `$parent.params.NAME` SHALL stand for the value of a variable that is neither a list nor a set, with the variable's type, wherever a value of that type may stand. Nothing SHALL follow the name but `lower()` after a `string`, `count()` after a list or a set, `into<T>()` after a variable that is neither a list nor a set, and a field after an `Avatar`, an `Object` or a `Group` (see "An avatar, an object or a group kept in a variable, with a field"), with what may follow each. A variable that is a list or a set SHALL be no value for a command or a pause key, and `enable` SHALL refuse it there; its count is one (see "The count of a list").

#### Scenario: A number two handlers share
- **WHEN** the global `floor` of the type `amount` is L$100, and `thanks` and `big` for `money:received` each have a test on `$ev.amount` against `$globals.floor`
- **THEN** both read L$100, and both read L$500 for the next payment after `global floor set 500`

#### Scenario: An enum
- **WHEN** `scripts` for `request:script` has the parameter `wanted` of the type `RequestKind` with the value `anim` and the test `$ev.kind == $params.wanted`
- **THEN** the test holds for a request to trigger animations and not for one to take controls

#### Scenario: A field after a variable
- **WHEN** `club` has the parameter `spot` of the type `Vector`, and `handler club filter add $params.spot.x > 100` is run
- **THEN** the command is answered with an error saying that nothing follows a parameter or a global but `lower()`, `count()`, `into<T>()`, and a field after an `Avatar`, an `Object` or a `Group`

#### Scenario: A field after an avatar
- **WHEN** `relay` has the parameter `boss` of the type `Avatar` and `handler relay filter add $params.boss.name == "Jane Doe"` is run
- **THEN** the test is added

#### Scenario: A set where a value is asked for
- **WHEN** `tp` has the parameter `trusted` of the type `set<Avatar>` and the action `im $params.trusted hello`, and `handler tp enable` is run
- **THEN** the command is answered with an error naming `set<Avatar>` and `Avatar`

#### Scenario: A set by its count
- **WHEN** `tp` has the parameter `trusted` of the type `set<Avatar>` and the pause key `$params.trusted.count()`, and `handler tp enable` is run
- **THEN** the command succeeds, where the set itself as the key is refused

#### Scenario: A variable cast
- **WHEN** `club` has the parameter `floor` of the type `int` with the value `25` and the test `$me.state.position.z > $params.floor.into<float>()`, and `handler club enable` is run
- **THEN** the command succeeds

### Requirement: The parameters of the handler depended on
`$parent.params.NAME` in a handler that depends on another SHALL stand for the parameter NAME of that handler, wherever `$params.NAME` may stand and read as that is: as a value, and as a list or a set. `enable` SHALL refuse it in a handler that depends on none, and where the handler depended on has no parameter of that name. A handler SHALL read the parameters of no other handler.

#### Scenario: A text both use
- **WHEN** `greet` has the parameter `message` with the value `Away`, and `greet:again` for `im:avatar` has the action `im $ev.sender $parent.params.message`
- **THEN** a firing of `greet:again` sends `Away`, and `Back soon` once `handler greet param message set Back soon` is run

#### Scenario: A set both read
- **WHEN** `greet` has the parameter `known` of the type `set<Avatar>`, which holds Jane Doe, and `greet:seen` for `sent:im` has the test `$ev.to in $parent.params.known`
- **THEN** the test holds for a message the bot sends to Jane Doe and not for one to John Roe

#### Scenario: A handler that depends on none
- **WHEN** `greet` has the test `$ev.text == $parent.params.word` and `handler greet enable` is run
- **THEN** the command is answered with an error naming `$parent.params.word` and saying that `greet` depends on no handler

#### Scenario: No such parameter of the handler depended on
- **WHEN** `greet:again` has the action `im $ev.sender $parent.params.message`, `greet` has no parameter `message`, and `handler greet:again enable` is run
- **THEN** the command is answered with an error naming `message` and `handler greet param message type`

#### Scenario: One name in both
- **WHEN** `greet` and `greet:again` each have a parameter `message`, with the values `Away` and `Still away`, and the action of `greet:again` is `im $ev.sender $params.message`
- **THEN** a firing sends `Still away`

#### Scenario: A field after it
- **WHEN** `greet` has the parameter `boss` of the type `Avatar`, and `handler greet:again filter add $parent.params.boss.name == "Jane Doe"` is run
- **THEN** the test is added, and reads the name of the avatar `boss` holds as `$params.boss.name` does in `greet`

#### Scenario: A field after a text
- **WHEN** `greet` has the parameter `word` of the type `string`, and `handler greet:again filter add $parent.params.word.name == Jane` is run
- **THEN** the command is answered with an error saying that nothing follows a `string` parameter but `lower()` and `into<T>()`

## ADDED Requirements

### Requirement: An avatar, an object or a group kept in a variable, with a field
A field after a variable of the type `Avatar`, `Object` or `Group` SHALL be read off the value `into<Avatar>()`, `into<Object>()` or `into<Group>()` gives for what the variable holds, a name or a UUID (see "Casting into an avatar", "Casting into a group" and "Casting into an object"): a lazy value, with what may follow it. `uuid` of a value kept by UUID SHALL be read with no lookup.

#### Scenario: A name kept by UUID
- **WHEN** `relay` has the parameter `boss` of the type `Avatar` set to Jane Doe's UUID and the action `im $ev.sender $params.boss.name`
- **THEN** the sender receives `Jane Doe`, after a lookup by the UUID if the bot did not know her name

#### Scenario: A UUID kept by name
- **WHEN** `boss` is set to `"Jane Doe"` and the action is `im $ev.sender $params.boss.uuid.into<string>()`
- **THEN** the bot looks Jane Doe up by her name, and the sender receives her UUID

#### Scenario: A UUID kept by UUID
- **WHEN** `boss` is set to Jane Doe's UUID and a test reads `$params.boss.uuid`
- **THEN** the grid is asked nothing for it

#### Scenario: A method after the field
- **WHEN** a handler has the test `$globals.boss.display_name.quick() is not null`
- **THEN** the test holds when the bot has the display name without asking, and the grid is asked nothing

#### Scenario: A field an avatar does not have
- **WHEN** a handler has the test `$params.boss.owner is null` with `boss` an `Avatar`, and is enabled
- **THEN** `enable` is answered with an error naming `owner` and `Avatar`

#### Scenario: An experience
- **WHEN** `handler greet filter add $params.exp.name == Club` is run with `exp` of the type `Experience`
- **THEN** the command is answered with the error saying what may follow a parameter

