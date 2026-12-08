## ADDED Requirements

### Requirement: This and parent in an action
In a `handler` command of an action, `this` in place of a handler's name SHALL stand for the handler whose action it is, and `parent` for the handler that one depends on. The action SHALL keep the word as it was written, and `show` SHALL give it so. `parent` in the action of a handler that depends on none SHALL be refused when the action is set. Outside an action neither word SHALL name a handler.

#### Scenario: The handler itself
- **WHEN** `handler nag action handler this pause reset` is run, and `nag` then acts on an event
- **THEN** the pauses of `nag` are forgotten, as `handler nag pause reset` would forget them, and `handler nag show` gives the action as `handler this pause reset`

#### Scenario: The handler depended on
- **WHEN** `greet` for `im:avatar` has the pause `2h` and the key `$ev.sender`, `greet:seen` for `sent:im` has the action `handler parent pause start $ev.to`, and the operator sends Jane Doe an instant message
- **THEN** the pause of `greet` starts for Jane Doe, as with the action `handler greet pause start $ev.to`

#### Scenario: No handler to depend on
- **WHEN** `handler greet action handler parent pause reset` is run
- **THEN** the command is answered with an error saying that `greet` depends on no handler, and the action is unchanged

#### Scenario: Outside an action
- **WHEN** `rslbot ctl handler this show` or `rslbot ctl handler parent disable` is run
- **THEN** the command exits with status 1 with a text saying that `this` and `parent` name a handler inside an action only

#### Scenario: The name spelled out
- **WHEN** `handler greet:seen action handler greet pause start $ev.to` is run
- **THEN** the action is accepted and shown as written, as before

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
- **WHEN** `handler greet:again filter add $parent.params.boss.name == Jane` is run
- **THEN** the command is answered with an error saying that nothing follows a parameter but `lower()`

### Requirement: Writing a variable in an action
`handler TARGET param PARAM FORM` and `global NAME FORM` SHALL be commands of an action where FORM is `set VALUE...`, `add VALUE...`, `remove VALUE...` or `clear`. TARGET SHALL be a handler of the action's own family, by its name or as `this` or `parent`. A firing SHALL change the variable as the same command of the operator does (see `variables`). `type`, `delete` and `show` SHALL be refused when the action is set.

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
- **WHEN** `handler greet action handler this param seen delete` or `handler greet action global last type string` is run
- **THEN** the command is answered with an error naming `set`, `add`, `remove` and `clear`, and the action is unchanged

#### Scenario: A parameter of another family
- **WHEN** `handler greet action handler other param seen clear` is run
- **THEN** the command is answered with an error saying that an action reaches its own family only

### Requirement: The values an action writes
A VALUE SHALL be a written word or a `$` value. For a list or a set of T each SHALL be one value of T, or a `$` value that is a list of T, every value of which is taken. A `string` SHALL take words and `string` values, joined with single spaces; a `Vector` three numbers or one `Vector` value; any other variable one value. `enable` SHALL refuse a variable that does not exist, a VALUE that does not fit, and `add`, `remove` and `clear` on what is neither a list nor a set.

#### Scenario: The avatar of an event
- **WHEN** `greet` for `im:avatar` has the parameter `seen` of the type `set<Avatar>` and the action `handler this param seen add $ev.sender`, and `handler greet enable` is run
- **THEN** the command succeeds

#### Scenario: A sender that may be an object
- **WHEN** the same handler is for `im`, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `Sender` and `Avatar`, and with `$ev.sender.Avatar` in the action it succeeds

#### Scenario: A word of another type
- **WHEN** `greet` has the parameter `count` of the type `int` and the action `handler this param count set many`, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `many` and `int`

#### Scenario: A text of words and values
- **WHEN** `note` for `im:avatar` has the parameter `last` of the type `string` and the action `handler this param last set from $ev.sender.name`, and Jane Doe sends the avatar a message
- **THEN** the value of `last` is `from Jane Doe`

#### Scenario: Every permission asked for
- **WHEN** `scripts` for `request:script` has the action `global asked add $ev.permissions`, the global `asked` has the type `set<RequestKind>`, and a script asks to trigger animations and to take controls in one request
- **THEN** the set holds `anim` and `controls`

#### Scenario: Where the avatar stood
- **WHEN** `club` for `im:avatar` has the parameter `back` of the type `Vector` and the commands `handler this param back set $me.state.position` and `tp 128 128 25 Club`
- **THEN** after a firing `back` is the position the avatar had before the teleport

#### Scenario: Two values for one avatar
- **WHEN** `greet` for `im:avatar` has the parameter `last` of the type `Avatar` and the action `handler this param last set $ev.sender $ev.sender`, and `handler greet enable` is run
- **THEN** the command is answered with an error saying that an `Avatar` takes one value

#### Scenario: A name in two words
- **WHEN** `greet` has the parameter `boss` of the type `Avatar` and the action `handler this param boss set Jane Doe`, and it acts on an event
- **THEN** `boss` is the avatar named Jane Doe, as after the operator's `handler greet param boss set Jane Doe`

#### Scenario: No such variable
- **WHEN** `note` has the action `global last set $ev.text`, there is no global `last`, and `handler note enable` is run
- **THEN** the command is answered with an error naming `last` and `global last type`

#### Scenario: A value added to a text
- **WHEN** `note` has the action `global last add $ev.text`, the global `last` has the type `string`, and `handler note enable` is run
- **THEN** the command is answered with an error naming `string` and `global last set`

#### Scenario: A text cleared
- **WHEN** `note` has the parameter `last` of the type `string` and the action `handler this param last clear`, and `handler note enable` is run
- **THEN** the command is answered with an error saying that `clear` is for a list and a set, and naming `handler note param last set`

#### Scenario: A list set from a list
- **WHEN** `scripts` for `request:script` has the action `global asked set $ev.permissions`, and a script asks to take controls after one asked to trigger animations
- **THEN** the set `asked` holds `controls` alone

#### Scenario: A set emptied by an action
- **WHEN** `greet:reset` for `im:avatar` has the test `$ev.text == "forget"` and the action `handler greet param seen clear`, and such a message arrives
- **THEN** the parameter `seen` of `greet` holds nothing

### Requirement: What a written value is kept as
An `Avatar`, an `Object`, a `Group` and an `Experience` that an action writes from an event SHALL be kept by its UUID, as one written as that UUID is, and a value read from a variable as that variable keeps it. A value that has no UUID SHALL have the command refused. A lazy value SHALL be read as in any command (see "A lazy value read without a method"), and an absent one SHALL give the firing up (see "An absent value in a firing").

#### Scenario: Found by its UUID
- **WHEN** the action `handler this param seen add $ev.sender` has put Jane Doe into the set, and `rslbot ctl handler greet param seen remove` is run with her UUID
- **THEN** the answer says that 1 was removed

#### Scenario: Beside her name
- **WHEN** the operator has run `handler greet param seen add "Jane Doe"`, and the action then adds `$ev.sender` for a message of hers
- **THEN** the set holds two values, her name and her UUID, and `$ev.sender in $params.seen` holds for her with either

#### Scenario: Added twice by the action
- **WHEN** the action adds `$ev.sender` to the set for two messages of Jane Doe
- **THEN** the set holds her once

#### Scenario: From one variable to another
- **WHEN** the global `boss` of the type `Avatar` was set with `global boss set "Jane Doe"`, and an action has the command `handler this param seen add $globals.boss`
- **THEN** the set holds the avatar named Jane Doe, by name

#### Scenario: A value that does not come
- **WHEN** `note` has the action `handler this param last set $ev.sender.display_name`, and the lookup of the name fails
- **THEN** the firing is given up, `last` is as it was, and the operator log names `note` and `$ev.sender.display_name`

### Requirement: When an action writes
A write SHALL be carried out when the firing comes to it, in the order of the action: the commands after it, and every test read after it, SHALL read what it wrote. No RLV restriction SHALL refuse it, it SHALL NOT change the placement mode, and it SHALL write no line of its own to the operator log; a write that is refused SHALL have the line every refused command has.

#### Scenario: Read by the next command
- **WHEN** `echo` for `im:avatar` has the commands `global last set $ev.text` and `im $ev.sender $globals.last`, and Jane Doe sends `hi`
- **THEN** she receives `hi`

#### Scenario: Two events before the first is acted on
- **WHEN** `greet` has the test `$ev.sender not in $params.seen` and adds `$ev.sender` to `seen` in its action, and two messages of Jane Doe arrive before the action for the first is carried out
- **THEN** the test holds for both, since each is read as its event arrives, and she receives `hello` twice; with the pause key `$ev.sender` and a pause she receives it once

#### Scenario: Nothing in the log
- **WHEN** `greet` acts on a message of Jane Doe and adds her to `seen`
- **THEN** the operator log has the line of the action, and no line for the write

#### Scenario: Under RLV
- **WHEN** a collar holds `sendim`, and `greet` has the commands `try im $ev.sender hello` and `handler this param seen add $ev.sender`
- **THEN** the message is held back, and the set holds the sender all the same

#### Scenario: After a refused command
- **WHEN** the first command of `greet` is `im $ev.sender hello`, without `try`, and it is refused
- **THEN** the write after it is not carried out, and `seen` is as it was

## MODIFIED Requirements

### Requirement: Making and naming a handler
`handler NAME event EVENT` SHALL make the handler NAME, disabled, when there is none, and set its event. Every other form SHALL be answered with an error for a NAME that names no handler, `pause on` excepted (see "Pause helper"). A name SHALL be 1 to 32 letters, digits, `_` and `-`, or two such words joined by one `:`, and SHALL NOT be `list`, `this` or `parent`.

#### Scenario: Made by its event
- **WHEN** `rslbot ctl handler greet event im:avatar` is run and there is no handler `greet`
- **THEN** there is a disabled handler `greet` for `im:avatar`

#### Scenario: No such handler
- **WHEN** `rslbot ctl handler greet enable` is run and there is no handler `greet`
- **THEN** the command exits with status 1 with a text that names `greet` and `handler greet event`

#### Scenario: Bad name
- **WHEN** `rslbot ctl handler "my handler" event im` is run
- **THEN** the command exits with status 1 with a text that says what a name is made of

#### Scenario: A word of an action as a name
- **WHEN** `rslbot ctl handler this event im` or `rslbot ctl handler parent event im` is run
- **THEN** the command exits with status 1 with a text saying that `this` and `parent` name a handler inside an action only, and no handler is made

### Requirement: Parameters
`handler NAME param PARAM FORM` SHALL make, change, show and delete a parameter of the handler: a variable of `variables`, which says what its types and its forms are. `handler NAME param` with no further argument SHALL answer with one line for each parameter of the handler, in the order they were made: its name, its type, and its value or, for a list or a set, how many elements it holds. A parameter SHALL be read by its own handler, as `$params.PARAM` (see "Values in a command"), by a handler that depends on that one, as `$parent.params.PARAM` (see "The parameters of the handler depended on"), and by no other. An action MAY change the parameters of its family (see "Writing a variable in an action"). A parameter SHALL be deleted with its handler.

#### Scenario: Text of several words
- **WHEN** `handler greet param message type string` and `handler greet param message set back in  an hour` are run
- **THEN** the value of `message` is `back in an hour`

#### Scenario: Wrong type
- **WHEN** the parameter `count` has the type `int` and `handler greet param count set many` is run
- **THEN** the command is answered with an error naming `int`, and the value is unchanged

#### Scenario: An amount
- **WHEN** `handler club param limit type amount` and `handler club param limit set 100` are run
- **THEN** the value of `limit` is L$100, and `handler club param limit set -5` is answered with an error naming `amount`

#### Scenario: A float
- **WHEN** `handler high param floor type float` and `handler high param floor set 100.5` are run
- **THEN** the value of `floor` is 100.5, and `handler high param floor set high` is answered with an error naming `float`

#### Scenario: A set of the handler's own
- **WHEN** `handler tp param trusted type set<Avatar>` and `handler tp param trusted add "Jane Doe"` are run, and `tp` for `request:tp` has the test `$ev.sender in $params.trusted`
- **THEN** the test holds for Jane Doe's teleport offer and not for John Roe's

#### Scenario: The parameters of a handler
- **WHEN** `tp` has the parameter `trusted`, a `set<Avatar>` with one element, and the parameter `note`, a `string` with the value `coming`, and `rslbot ctl handler tp param` is run
- **THEN** the answer has two lines, `trusted` first with its type and 1, then `note` with its type and `coming`

#### Scenario: The old order
- **WHEN** `rslbot ctl handler greet param set message Away` is run
- **THEN** the command exits with status 1 with a text saying that `set` is a form and no name, and that the name comes first, as in `handler greet param message set Away`

#### Scenario: Another handler's parameter
- **WHEN** `greet` has the parameter `message`, `note` has none of that name and the action `im $ev.sender $params.message`, and `handler note enable` is run
- **THEN** the command is answered with an error saying that `note` has no parameter `message`

#### Scenario: Deleted with its handler
- **WHEN** `handler greet delete` is run and a handler `greet` is made again
- **THEN** the new handler has no parameter

### Requirement: Values in a command
In a filter test, a pause key and an action, an argument that is `$ev`, `$ev.` with a path of fields, `$params.` with a parameter's name, `$globals.` with a global variable's name, `$parent.params.` with a parameter's name, or `$me`, alone or with a path of fields, SHALL stand for that value. A field of a path that is lazy MAY be followed by a method (see "Methods of a lazy value"), and a value that is a `string`, a parameter, a global and a parameter of the handler depended on among them, by `lower()` (see "Text in lower case"), and a value that is a `time` by `zone(ZONE)` and a field of the `localtime` it gives (see "A time in a zone"). "A variable as a value" says what a parameter and a global stand for, "The parameters of the handler depended on" what `$parent.params.NAME` reads, and "Membership tests" where one that is a list or a set stands. On the right of `in` and `not in`, `$friends`, `$groups` and `$nearby.avatars` SHALL stand for the lists the bot keeps (see `value-lists`), alone or with a method, and `$friends.ready()`, `$groups.ready()` and `$nearby.avatars.ready()` SHALL stand for a `bool` wherever a value may stand (see "Methods of a list the bot keeps", "Whether a kept list is ready" and "Writing the avatars nearby"). An argument that starts with `$` and a letter and is none of these SHALL be an error. A value SHALL be put in as one argument, with its type, and SHALL NOT be read again as text: not split into arguments, and not read for a channel, an option or a name.

#### Scenario: Text with spaces
- **WHEN** the parameter `message` is `back in an hour` and the action `im $ev.sender $params.message` is carried out
- **THEN** the recipient receives the one message `back in an hour`

#### Scenario: Text that looks like an option
- **WHEN** the parameter `message` is `--type regular hello` and the action `im $ev.sender $params.message` is carried out
- **THEN** the recipient receives `--type regular hello` as an automatic response

#### Scenario: Unknown root
- **WHEN** `handler greet action im $event.sender hello` is run
- **THEN** the command is answered with an error naming `$event.sender`

#### Scenario: A list where a value is asked for
- **WHEN** `handler greet action im $friends hello` is run
- **THEN** the command is answered with an error naming `$friends`

#### Scenario: The bot's own avatar as a value
- **WHEN** `handler greet action im $ev.sender $me.name` is run and `greet`, which is for `im:avatar`, is enabled
- **THEN** both succeed, and Jane Doe, who sends the avatar `hi`, receives the name the bot logs in with

#### Scenario: A method at the end of a path
- **WHEN** `handler greet action im $ev.sender $ev.sender.display_name.must()` is run and `greet`, which is for `im:avatar`, is enabled
- **THEN** both succeed

#### Scenario: Whether a list is ready, as a value
- **WHEN** `handler clubs filter add $groups.ready() == true` is run and `clubs`, which is for `request:group`, is enabled
- **THEN** both succeed

#### Scenario: A parameter in lower case
- **WHEN** `handler help filter add $ev.text.lower() contains $params.word.lower()` is run and `help`, whose parameter `word` has the type `string`, is enabled
- **THEN** both succeed

#### Scenario: The avatars nearby where a value is asked for
- **WHEN** `handler greet action im $nearby.avatars hello` is run
- **THEN** the command is answered with an error naming `$nearby.avatars`

#### Scenario: A part of a time in a zone
- **WHEN** `handler morning filter add $ev.time.zone(SLT).hour == 8` is run and `morning`, which is for `timer`, is enabled
- **THEN** both succeed

#### Scenario: A global as a value
- **WHEN** the global `greeting` of the type `string` has the value `Hello there`, and `greet` for `im:avatar` has the action `im $ev.sender $globals.greeting`
- **THEN** Jane Doe, who sends the avatar `hi`, receives the one message `Hello there`

#### Scenario: A global and a parameter of one name
- **WHEN** the global `greeting` is `Hello`, the parameter `greeting` of `greet` is `Hi`, and the action is `im $ev.sender $params.greeting`
- **THEN** the sender receives `Hi`

#### Scenario: A parameter of the handler depended on
- **WHEN** `handler greet:again action im $ev.sender $parent.params.message.lower()` is run, `greet` has the parameter `message` of the type `string` with a value, and `greet:again`, which is for `im:avatar`, is enabled
- **THEN** both succeed

#### Scenario: A root that is none
- **WHEN** `handler greet action im $ev.sender $parent.message` or `handler greet action im $ev.sender $this.params.message` is run
- **THEN** the command is answered with an error naming the value, and saying that a value is `$ev`, `$params.PARAM`, `$globals.NAME`, `$parent.params.PARAM` or `$me`

### Requirement: A variable as a value
`$params.NAME`, `$globals.NAME` and `$parent.params.NAME` SHALL stand for the value of a variable that is neither a list nor a set, with the variable's type, wherever a value of that type may stand. Nothing SHALL follow the name but `lower()` after a `string`. A variable that is a list or a set SHALL be no value for a command or a pause key, and `enable` SHALL refuse it there.

#### Scenario: A number two handlers share
- **WHEN** the global `floor` of the type `amount` is L$100, and `thanks` and `big` for `money:received` each have a test on `$ev.amount` against `$globals.floor`
- **THEN** both read L$100, and both read L$500 for the next payment after `global floor set 500`

#### Scenario: An enum
- **WHEN** `scripts` for `request:script` has the parameter `wanted` of the type `RequestKind` with the value `anim` and the test `$ev.kind == $params.wanted`
- **THEN** the test holds for a request to trigger animations and not for one to take controls

#### Scenario: A field after a variable
- **WHEN** `handler club filter add $params.spot.x > 100` is run
- **THEN** the command is answered with an error saying that nothing follows a parameter or a global but `lower()`

#### Scenario: A set where a value is asked for
- **WHEN** `tp` has the parameter `trusted` of the type `set<Avatar>` and the action `im $params.trusted hello`, and `handler tp enable` is run
- **THEN** the command is answered with an error naming `set<Avatar>` and `Avatar`

### Requirement: Membership tests
`LEFT in LIST` SHALL hold when LEFT equals one of the list's elements, and `LEFT not in LIST` when it equals none. LIST SHALL be `$params.NAME`, `$globals.NAME` or `$parent.params.NAME`, naming a variable that is a list or a set (see `variables`), or `$friends`, `$groups` or `$nearby.avatars`, each of the three alone or with `quick()`, `get()` or `must()` (see "Methods of a list the bot keeps"). A list and a set SHALL be read alike. LEFT SHALL be a value of the type of the list's elements, or of a union that has that type as a member, which equals an element only when it is that member. A word written out as LIST SHALL be refused when the test is written, with an error naming `$params.NAME` and `$globals.NAME`. Anything else on either side, a variable that does not exist and one that is neither a list nor a set SHALL be refused by `enable`.

#### Scenario: A listed avatar
- **WHEN** the parameter `trusted` of the type `set<Avatar>` holds Jane Doe, `tp` for `request:tp` has the test `$ev.sender in $params.trusted`, and Jane Doe and John Roe each offer the avatar a teleport
- **THEN** the test holds for Jane Doe's offer only

#### Scenario: The sender itself, or who answers for it
- **WHEN** `scripts` for `request:script` has the test `$ev.sender.person in $params.trusted` and a script in an object the grid says Jane Doe owns asks for permissions
- **THEN** the test holds, and a test `$ev.sender in $params.trusted` in a handler for `request` does not hold for that request, since an object is no avatar

#### Scenario: Not in
- **WHEN** the parameter `banned` of the type `set<Avatar>` holds John Roe and `tp` has the test `$ev.sender not in $params.banned`
- **THEN** the test holds for Jane Doe's offer and not for John Roe's

#### Scenario: An empty list
- **WHEN** the parameter `trusted` holds nothing
- **THEN** `$ev.sender in $params.trusted` holds for no offer, and `$ev.sender not in $params.trusted` for every offer

#### Scenario: An object of one of the avatar's groups
- **WHEN** `deeded` for `request:script` has the test `$ev.sender.owner in $groups` and a script in an object that one of the avatar's groups owns asks for permissions
- **THEN** the test holds, and it does not hold for an object an avatar owns

#### Scenario: Wrong type
- **WHEN** `tp` has the test `$ev.text in $params.trusted`, the parameter `trusted` has the type `set<Avatar>`, and `handler tp enable` is run
- **THEN** the command is answered with an error naming `string` and `Avatar`

#### Scenario: A value on the right
- **WHEN** `handler tp filter add $ev.sender in $ev.kinds` is run
- **THEN** the command is answered with an error saying that the right of `in` is a parameter or a global that is a list or a set, `$friends`, `$groups` or `$nearby.avatars`

#### Scenario: A kept list with a method
- **WHEN** `tp` for `request:tp` has the test `$ev.sender in $friends.quick()`
- **THEN** the test holds for the offer of Jane Doe, a friend, and not for John Roe's, as `$ev.sender in $friends` does

#### Scenario: Someone who is here
- **WHEN** `here` for `im:avatar` has the test `$ev.sender in $nearby.avatars` and the action `im $ev.sender "come over"`, Jane Doe is in the region with the avatar and John Roe is not, and each sends the avatar a message
- **THEN** Jane Doe receives `come over`, and John Roe receives nothing

#### Scenario: An object is no avatar nearby
- **WHEN** a handler for `im` has the test `$ev.sender not in $nearby.avatars`, the list is ready, and an object in the region sends the avatar a message
- **THEN** the test holds, since an object is no avatar

#### Scenario: A list named by a bare word
- **WHEN** `handler tp filter add $ev.sender in trusted` is run
- **THEN** the command is answered with an error naming `$params.trusted` and `$globals.trusted`, and the filter is unchanged

#### Scenario: A global that two handlers read
- **WHEN** the global `trusted` of the type `set<Avatar>` holds Jane Doe, and `tp` for `request:tp` and `friend` for `request:friend` each have the test `$ev.sender in $globals.trusted`
- **THEN** the test holds for Jane Doe's teleport offer and for her friendship offer, and for neither of John Roe's

#### Scenario: Held twice
- **WHEN** the parameter `trusted` of the type `list<Avatar>` holds Jane Doe twice
- **THEN** `$ev.sender in $params.trusted` holds for her offer, as it does where the list holds her once

#### Scenario: A set kept by the handler depended on
- **WHEN** `door` has the parameter `staff` of the type `set<Avatar>`, which holds Jane Doe, and `door:im` for `im:avatar` has the test `$ev.sender in $parent.params.staff`
- **THEN** `handler door:im enable` succeeds, and the test is read off the set of `door` as it is when the event arrives: it holds for Jane Doe, and for John Roe once `handler door param staff add "John Roe"` is run

### Requirement: Commands an action may use
An action SHALL use only `im` (see `message-send`); `say`, `shout` and `whisper` (see "Chat in an action"); `group chat` (see "Group chat in an action"); `accept` and `decline` with a request (see "Answering a request"); `pay` (see "Pay in an action"); `dialog answer` and `dialog ignore` with a dialog (see "Answering a dialog"); `tp`, `sit`, `stand` and `home` (see "Movement in an action"); `tplm`, `requesttp` and `sendtp` (see "Teleports with others in an action"); `touch` (see "Touch in an action"); `addfriend` and `group invite` (see "Offers in an action"); `attach`, `wear`, `detach`, `anim` and `sound` (see "The inventory in an action"); `sleep` (see "Sleep in an action"); the forms `pause start` and `pause reset` of `handler`, and `param PARAM` with `set`, `add`, `remove` or `clear`, on a handler of its own family, by its name or as `this` or `parent` (see "This and parent in an action" and "Writing a variable in an action"); and `global NAME` with `set`, `add`, `remove` or `clear`. Any other command, any other form of `group` or of `dialog`, `handler` on another family, any other form of `handler` and any other form of `global` SHALL be answered with an error when the action is set. A handler for a `sent` event whose action uses `im`, `say`, `shout`, `whisper` or `group chat` SHALL be refused by `enable`, since what it sent would fire it, or another handler for a `sent` event, again. A handler for a `money` event other than `money:received`, the family `money` among them, whose action uses `pay` SHALL be refused by `enable`, since its payment would fire it, or another such handler, again. A handler for a `dialog_closed` event whose action uses `dialog answer` or `dialog ignore` SHALL be refused by `enable`, since the dialog it tells of is closed. A handler for a `moved` event, the family `moved` among them, whose action uses `tp`, `tplm`, `requesttp`, `sit`, `stand` or `home` SHALL be refused by `enable`, since its movement would fire it, or another handler for a `moved` event, again.

#### Scenario: Not for an action
- **WHEN** `handler greet action quit` is run
- **THEN** the command is answered with an error naming `quit` and the commands an action may use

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

#### Scenario: Other commands that move
- **WHEN** `handler greet action persist` or `handler greet action group join 01234567-9abc-defe-dcba-987654321000` is run
- **THEN** the command is answered with an error naming the command and the commands an action may use

#### Scenario: Commands that only answer
- **WHEN** `handler greet action inventory`, `handler greet action scan` or `handler greet action status` is run
- **THEN** the command is answered with an error naming the command and the commands an action may use

#### Scenario: Lists are not for an action
- **WHEN** `handler greet action list trusted add $ev.sender` is run
- **THEN** the command is answered with an error naming `list` and the commands an action may use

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

### Requirement: Pause helper
`handler A pause on EVENT KEY...` SHALL make a dependent handler for EVENT, enabled, whose action is `handler parent pause start KEY...`, so that an event other than `A`'s own starts `A`'s pause. It SHALL name the handler `A:pause`, or `A:pause2`, `A:pause3` and so on when that name is taken, and say the name in its answer. What it made SHALL be a handler like any other.

#### Scenario: Pause started by another event
- **WHEN** `greet` for `im:avatar` has the pause `2h` and the key `$ev.sender`, `handler greet pause on sent:im $ev.to` was run, the operator runs `rslbot ctl im "Jane Doe" one moment`, and Jane Doe sends a message ten minutes later
- **THEN** `greet` does not act on Jane Doe's message

#### Scenario: What it made
- **WHEN** `handler greet pause on sent:im $ev.to` is run on the disabled handler `greet`
- **THEN** the answer names `greet:pause`, and `handler greet:pause show` gives the event `sent:im` and the action `handler parent pause start $ev.to`

#### Scenario: A helper written by hand
- **WHEN** `greet:seen` for `sent:im` has the action `handler greet pause start $ev.to`, written before `parent` was a word
- **THEN** it starts the pause of `greet` as the helper's handler does

### Requirement: Enabling a handler
`handler NAME enable` SHALL be answered with an error, and leave the handler disabled, unless: the handler has an action; a handler for `timer` has a pace; every field its tests, pause key and action name exists on its event; every parameter, its own or of the handler it depends on, and every global they read exists and, where it is neither a list nor a set, has a value; every variable its action writes exists; every test and every command of the action fits its types, the values an action writes among them (see "The values an action writes"); and, for every enabled handler of its family, the values of each `pause start` fit the pause key of the handler it names. A parameter the handler does not read, one it only writes among them, SHALL NOT be asked for a value. `enable` on an enabled handler SHALL succeed and say that nothing changed.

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
