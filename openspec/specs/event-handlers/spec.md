# event-handlers Specification

## Purpose

Lets the operator say what the bot does by itself when an event fires: a handler names an event, a filter, a pause, a rate limit and an action, and the `handler` command sets all of it while the bot runs or from the startup script.

## Requirements

### Requirement: Handler command
The control socket SHALL accept the command `handler`. Its first argument SHALL be the word `list` or a handler's name followed by one of the forms this capability gives. A command with no form, an unknown form or arguments its form does not take SHALL be answered with an error that names what the form takes, and SHALL change nothing. Every form that changes something SHALL answer with success and a text that gives what it changed.

#### Scenario: Unknown form
- **WHEN** `rslbot ctl handler greet start` is run
- **THEN** the command exits with status 1 with a text that lists the forms of `handler`

#### Scenario: No form
- **WHEN** `rslbot ctl handler greet` is run
- **THEN** the command exits with status 1 and nothing is changed

### Requirement: Where the handler command works
The `handler` command SHALL be carried out whether or not the bot is in a region. It SHALL NOT be refused by any RLV restriction and SHALL NOT be the command that `rlv mode override` exempts. It SHALL be accepted through every interface that takes commands. Every change SHALL be written to the operator log. Nothing of a handler SHALL be saved: a restarted bot has the handlers its startup script and its config make.

#### Scenario: Between logins
- **WHEN** the bot is between logins and `rslbot ctl handler greet disable` is run
- **THEN** the command exits with status 0

#### Scenario: Through XMPP
- **WHEN** an owner sends `handler greet disable` to the control contact
- **THEN** the handler is disabled and the owner receives the command's answer

#### Scenario: Override kept
- **WHEN** `rlv mode override` is in force and `rslbot ctl handler list` is run
- **THEN** the override is still in force after it

#### Scenario: Not saved
- **WHEN** `rslbot ctl handler greet rate limit 10` is run and the bot is restarted with the same config
- **THEN** the handler `greet` is as the startup script makes it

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

### Requirement: Event of a handler
`handler NAME event EVENT` SHALL set the event the handler is for. EVENT SHALL be an event name of `bot-events`, a family's name included. A handler SHALL be handed the events its name stands for and no other.

#### Scenario: Event changed
- **WHEN** the disabled handler `greet` is for `im` and `rslbot ctl handler greet event im:avatar` is run
- **THEN** `greet` is for `im:avatar`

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
In a filter test, a pause key and an action, an argument that is `$ev`, `$ev.` with a path of fields, `$params.` with a parameter's name, `$globals.` with a global variable's name, `$parent.params.` with a parameter's name, `$locals.` with the name of a local in scope (see `local-variables`), or `$me`, alone or with a path of fields, SHALL stand for that value. A field of a path that is lazy MAY be followed by a method (see "Methods of a lazy value"), and a value that is a `string`, a parameter, a global and a parameter of the handler depended on among them, by `lower()` (see "Text in lower case"), a list of values, a variable that is a list or a set among them, by `count()` (see "The count of a list"), and a value that is a `time` by `zone(ZONE)` and a field of the `localtime` it gives (see "A time in a zone"). A value MAY be followed by `into<T>()`, which gives it as a value of another type (see "Casting a value"), and MAY be written in braces, as `${ev.sender}` (see "A value in braces"). "A variable as a value" says what a parameter, a global and a local stand for, "The parameters of the handler depended on" what `$parent.params.NAME` reads, and "Membership tests" where one that is a list or a set stands. On the right of `in` and `not in`, `$friends`, `$groups`, `$nearby.avatars` and `$nearby.objects` SHALL stand for the lists the bot keeps (see `value-lists`), alone or with a method, the last also with a `scan()` (see "The objects within a distance, as written"), and `ready()` after each SHALL stand for a `bool` wherever a value may stand (see "Methods of a list the bot keeps", "Whether a kept list is ready" and "Writing the lists of what is nearby"). A list the bot keeps MAY be followed by `count()`, `find(FIELD, VALUE)` and `find_quick(FIELD, VALUE)`, each of which gives a value (see "The count of a list the bot keeps", "Finding an element of a list" and "Finding without a lookup"). `$grid.avatars` and `$grid.groups` with `by_name()`, `by_uuid()` or `lookup()` SHALL stand for an avatar and for a group the bot looks up (see "The avatars of the grid", "The groups of the grid" and "Writing the collections of the grid"), and `$nearby.objects` with one of the three, after a `scan()` or without, for an object the bot looks up (see "The objects nearby, looked up"). An argument that starts with `$"` SHALL be a template, a text with values put in (see "A template"), and one that starts with `$$` and a letter the template a variable holds (see "A template kept in a variable"). An argument that starts with `$` and a letter, with `${`, with `$"` or with `$$` and a letter or a `{`, and is none of these SHALL be an error. A value SHALL be put in as one argument, with its type, and SHALL NOT be read again as text: not split into arguments, and not read for a channel, an option or a name.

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

#### Scenario: The count of a set
- **WHEN** `handler greet filter add $params.seen.count() < 20` is run, `greet` has the parameter `seen` of the type `set<Avatar>`, and `greet` is enabled
- **THEN** both succeed

#### Scenario: A cast and a value in braces
- **WHEN** `handler thanks action say Received ${ev.amount.into<string>()}` is run and `thanks`, which is for `money:received`, is enabled
- **THEN** both succeed

#### Scenario: An element of a list the bot keeps
- **WHEN** `handler fetch action im ${nearby.avatars.find(name, $ev.text)} "you are wanted"` is run and `fetch`, which is for `im:avatar`, is enabled
- **THEN** both succeed

#### Scenario: The count of a list the bot keeps
- **WHEN** `handler busy filter add $nearby.avatars.count() >= 10` is run and `busy` is enabled
- **THEN** both succeed

#### Scenario: An avatar of the grid
- **WHEN** `handler relay action im ${grid.avatars.by_name($ev.text)} "you were asked for"` is run and `relay`, which is for `im:avatar`, is enabled
- **THEN** both succeed

#### Scenario: A group of the grid
- **WHEN** `handler club filter add $ev.group == ${grid.groups.by_name(Builders)}` is run and `club`, which is for `request:group`, is enabled
- **THEN** both succeed

#### Scenario: An object nearby as the object of a command
- **WHEN** `handler radio action touch ${nearby.objects.find(name, "Radio box")}` is run and `radio`, which is for `im:avatar`, is enabled
- **THEN** both succeed

#### Scenario: Where an object is
- **WHEN** `handler near filter add $ev.sender.distance < 10` is run and `near`, which is for `im:object`, is enabled
- **THEN** both succeed

#### Scenario: An object looked up as the object of a command
- **WHEN** `handler radio action touch ${nearby.objects.by_name("Radio box")}` and `handler radio action sit $ev.text.into<Object>()` are run and `radio`, which is for `im:avatar`, is enabled
- **THEN** all three succeed

#### Scenario: A template as an argument
- **WHEN** `handler greet action im $ev.sender $"Hello, ${ev.sender.name}!"` is run and `greet`, which is for `im:avatar`, is enabled
- **THEN** both succeed

#### Scenario: A kept template as an argument
- **WHEN** `greet` has the parameter `message_template` of the type `string` with the value `Hello, ${ev.sender.name}!`, and `handler greet action im $ev.sender $$params.message_template` and `handler greet enable` are run
- **THEN** both succeed

#### Scenario: Two dollars and no letter
- **WHEN** `handler greet action say that is $$5 or $$` is run
- **THEN** the command succeeds, and the avatar says `that is $$5 or $$` when the handler fires

#### Scenario: A local in a filter
- **WHEN** `handler greet filter add $locals.n > 1` is run
- **THEN** the command is answered with an error naming `$locals.n` and saying that a filter reads no local

### Requirement: Types of values in a command
A value's type SHALL be the type the command's argument asks for, or a member of it. A value of the type `any` SHALL fit no argument that asks for a type. A handler whose values do not fit SHALL be refused by `enable` (see "Enabling a handler").

#### Scenario: UUID is not an avatar
- **WHEN** the handler `greet` for `im:avatar` has the action `im $ev.sender.uuid hello` and `handler greet enable` is run
- **THEN** the command is answered with an error naming `uuid` and `Avatar`, and `greet` stays disabled

#### Scenario: Sender of the family
- **WHEN** the handler `greet` is for `im`, has the action `im $ev.sender hello`, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `Sender` and `Avatar`

#### Scenario: Narrowed by the event
- **WHEN** the handler `greet` is for `im:avatar`, has the action `im $ev.sender hello`, and is enabled
- **THEN** `enable` succeeds

#### Scenario: Parameter without a type
- **WHEN** `greet` has the action `im $ev.sender $params.message` and no parameter `message`, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `message` and `handler greet param message type`

#### Scenario: A parameter of another type
- **WHEN** `greet` has the parameter `count` of the type `int` and the action `im $ev.sender $params.count`, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `int` and `string`

### Requirement: Filter
A handler SHALL have a filter: a set of entries, numbered from 1 in the order they were added, each a test or an expression of tests (see "Filter expressions"). `handler NAME filter add LEFT OP RIGHT` SHALL add a test, `handler NAME filter expression EXPRESSION...` SHALL add an expression, `handler NAME filter remove N` SHALL remove entry N, and `handler NAME filter clear` SHALL remove them all. A handler SHALL act on an event only when every entry holds, and a handler with no entry SHALL act on every event it is handed.

#### Scenario: Two tests
- **WHEN** `greet` for `im:avatar` has the tests `$ev.offline == false` and `$ev.sender != jane.doe`, and Jane Doe and John Roe each send the avatar `hi`
- **THEN** `greet` acts on John Roe's message only

#### Scenario: Cleared
- **WHEN** `handler greet filter clear` is run on the disabled handler and it is enabled again
- **THEN** `greet` acts on every `im:avatar` event

#### Scenario: Removed by number
- **WHEN** `greet` has two tests and `handler greet filter remove 1` is run
- **THEN** the test that was second is test 1

#### Scenario: A test and an expression
- **WHEN** `scripts` for `request:script` has the test `$ev.kind == anim` and the expression `$ev.sender in $params.balls or $ev.sender.person in $params.trusted`
- **THEN** `scripts` acts on a request for animations from an object in `balls` and on one from an object Jane Doe, who is in `trusted`, owns, and on no request for controls

#### Scenario: An expression removed by number
- **WHEN** `scripts` has that test as entry 1 and that expression as entry 2, and `handler scripts filter remove 2` is run on the disabled handler
- **THEN** the handler has the one test, and acts on every request for animations

### Requirement: Filter tests
OP SHALL be `==`, `!=`, `in`, `not in`, `<`, `<=`, `>`, `>=`, `contains`, `starts` or `ends`, each of the last three alone or after `not`, or `is` or `is not`. For `==` and `!=`, with the equality `bot-events` gives, LEFT SHALL be a value of a scalar type other than `any`, of an enum, or an `Avatar`, an `Object`, a `Group` or an `Experience`, and RIGHT SHALL be a value of the same type, or written out and read as LEFT's type. LEFT MAY be a value of a union when RIGHT is a value of one of its members. An `Avatar` SHALL be written as a UUID or a name, an `Object`, a `Group` and an `Experience` as a UUID. "Membership tests", "Comparisons of numbers", "Tests on text", "Null tests", "Type tests" and "Empty tests" say what the two sides of the other operators are. A test that does not fit this SHALL be refused by `enable`.

#### Scenario: Read as the left side's type
- **WHEN** `greet` for `im` has the test `$ev.offline == false`
- **THEN** `false` is read as a `bool`, and the test holds for a message that was not stored

#### Scenario: Value on the right
- **WHEN** `greet` for `im` has the parameter `word` of the type `string` and the test `$ev.text == $params.word`
- **THEN** the test holds for a message whose text is the value of `word`

#### Scenario: Sender against a name
- **WHEN** `greet` for `im` has the test `$ev.sender == "Jane Doe"` and is enabled
- **THEN** `enable` is answered with an error saying that a `Sender` is compared through `$ev.sender.Avatar` or `$ev.sender.person`

#### Scenario: Operator of a later change
- **WHEN** `handler greet filter add $ev.text matches "h.*"` is run
- **THEN** the command is answered with an error that names the operators a test may have, `contains`, `<` and `is` among them

#### Scenario: A union against one of its members
- **WHEN** `greet` for `im` has the test `$ev.sender != $me` and is enabled
- **THEN** `enable` succeeds, and the test holds for Jane Doe's message and for an object's, while a test `$ev.sender == $me` holds for neither

#### Scenario: The owner of an object
- **WHEN** `mine` for `request:script` has the test `$ev.sender.owner == $me`
- **THEN** the test holds for a script in an object the bot's own avatar owns, and holds neither for an object Jane Doe owns nor for one a group owns

### Requirement: A test on an absent value
A test that reads an absent value SHALL NOT hold, whatever its operator, but for `is null`, which holds for it and for nothing else (see "Null tests"). The handler SHALL NOT act on the event, and nothing SHALL be written to the operator log for it.

#### Scenario: Not equal and absent
- **WHEN** `greet` for `im` has the test `$ev.sender.person != jane.doe` and an object with no known owner sends the avatar an instant message
- **THEN** `greet` does not act on it

#### Scenario: Not in and absent
- **WHEN** `greet` for `im` has the test `$ev.sender.person not in $params.banned` and an object with no known owner sends the avatar an instant message
- **THEN** `greet` does not act on it, and with the expression `$ev.sender.person is null or $ev.sender.person not in $params.banned` in its place it does

### Requirement: Pause
`handler NAME pause period DURATION` SHALL set the handler's pause, `0` for none, which is what a new handler has. `handler NAME pause key VALUE...` SHALL set the pause key: one or more values of the types `==` takes on its left. While a pause is running the handler SHALL NOT act. Without a key the handler has one pause. With a key it has one for each key it met, two keys being the same when their values are equal one by one.

#### Scenario: One pause for the handler
- **WHEN** `greet` has the pause `10m` and no key, acts on Jane Doe's message, and John Roe sends a message a minute later
- **THEN** `greet` does not act on John Roe's message

#### Scenario: A pause for each key
- **WHEN** `greet` has the pause `10m` and the key `$ev.sender`, acts on Jane Doe's message, and John Roe sends a message a minute later
- **THEN** `greet` acts on John Roe's message, and not on a second one of Jane Doe's

#### Scenario: Pause zero
- **WHEN** `greet` has the pause `0` and Jane Doe sends three messages in a row
- **THEN** `greet` acts on each of them

### Requirement: When a pause runs
A pause SHALL start when an action of the handler has succeeded (see "Carrying out an action") and when `pause start` names it. It SHALL be running while less time than the current pause period has passed since it started, so that a change of the period applies at once to every pause. An event the handler did not act on SHALL NOT start or extend a pause.

#### Scenario: Refused action
- **WHEN** `greet` has the pause `10m`, its action is refused for Jane Doe's first message, and she sends a second one a minute later
- **THEN** `greet` acts on the second message

#### Scenario: Shorter period
- **WHEN** `greet` acted on Jane Doe's message 40 minutes ago with the pause `2h`, `handler greet pause period 30m` is run, and Jane Doe sends a message
- **THEN** `greet` acts on it

#### Scenario: Messages within the pause
- **WHEN** `greet` has the pause `2h` and the key `$ev.sender`, and Jane Doe sends a message every 30 minutes for three hours
- **THEN** `greet` acts on the first message and on the first one sent two hours or more after it, and on no other

### Requirement: Pause commands
`handler NAME pause start KEY...` SHALL start, or start again, the pause of the key KEY names; it SHALL take as many KEY values as the pause key has, of the same types, and none for a handler without a key. Written out, an `Avatar` SHALL be a UUID. `handler NAME pause reset` SHALL forget every pause of the handler and answer with how many were running.

#### Scenario: Started by command
- **WHEN** `greet` has the pause `2h` and the key `$ev.sender`, `handler greet pause start <Jane Doe's UUID>` is run, and Jane Doe sends a message ten minutes later
- **THEN** `greet` does not act on it

#### Scenario: Wrong number of values
- **WHEN** `greet` has the key `$ev.sender` and `handler greet pause start` is run with no value
- **THEN** the command is answered with an error saying that the key has one value, an `Avatar`

#### Scenario: Reset
- **WHEN** two avatars are in their pause and `handler greet pause reset` is run
- **THEN** the answer says that 2 pauses were forgotten, and `greet` acts on the next message of either

### Requirement: How long pauses are kept
A handler's pauses SHALL be kept across lost sessions and logins and while the handler is disabled. They SHALL be forgotten when the bot stops, on `pause reset`, when the handler is deleted, and when its pause key is set anew.

#### Scenario: Kept over a relogin
- **WHEN** `greet` acted on Jane Doe's message, the session is lost and the bot logs in again, and Jane Doe sends a message within the pause
- **THEN** `greet` does not act on it

#### Scenario: Kept while disabled
- **WHEN** `greet` acted on Jane Doe's message, is disabled and enabled again, and Jane Doe sends a message within the pause
- **THEN** `greet` does not act on it

### Requirement: Dependent handlers
A handler named `A:B` SHALL depend on the handler `A`. It SHALL be made only when `A` exists, and `A` SHALL NOT itself be a dependent handler. It SHALL keep an `enable` of its own and SHALL act only while it and `A` are both enabled. `handler A delete` SHALL delete every `A:B` with it. A handler's family SHALL be the handler it depends on, or itself when it depends on none, and every handler that depends on that one.

#### Scenario: Disabled with its handler
- **WHEN** `greet` and `greet:seen` are enabled and `handler greet disable` is run
- **THEN** neither acts on an event, and after `handler greet enable` both do again

#### Scenario: Its own switch
- **WHEN** `greet` is enabled and `handler greet:seen disable` is run
- **THEN** `greet` acts on its events and `greet:seen` does not

#### Scenario: No handler to depend on
- **WHEN** there is no handler `greet` and `rslbot ctl handler greet:seen event sent:im` is run
- **THEN** the command exits with status 1 with a text that names `greet`

#### Scenario: Deleted with its handler
- **WHEN** `handler greet delete` is run
- **THEN** `greet:seen` no longer exists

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
- **WHEN** `greet` has the parameter `boss` of the type `Avatar`, and `handler greet:again filter add $parent.params.boss.name == "Jane Doe"` is run
- **THEN** the test is added, and reads the name of the avatar `boss` holds as `$params.boss.name` does in `greet`

#### Scenario: A field after a text
- **WHEN** `greet` has the parameter `word` of the type `string`, and `handler greet:again filter add $parent.params.word.name == Jane` is run
- **THEN** the command is answered with an error saying that nothing follows a `string` parameter but `lower()` and `into<T>()`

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

### Requirement: Rate limit
Every handler SHALL have a rate limit: a period and a number of firings. `handler NAME rate period DURATION` SHALL set the period, longer than `0`, and `handler NAME rate limit NUMBER` the number, 1 or more. A new handler SHALL have `1m` and `50`. A firing SHALL count when its action starts to be carried out. The first firing SHALL start a period, and the first firing after a period has ended SHALL start the next.

#### Scenario: Defaults
- **WHEN** the handler `greet` is made and `handler greet show` is run
- **THEN** the answer gives the rate limit as 50 in `1m`

#### Scenario: Turned away is not counted
- **WHEN** `greet` has the limit 2, and three events arrive within the period of which the filter turns two away
- **THEN** `greet` acts on the third and stays enabled

### Requirement: Reaching the rate limit
When a firing would be one more than the limit within a period, the bot SHALL NOT carry it out and SHALL disable the handler instead, drop the firings that wait, and write a line to the operator log naming the handler and the limit. The handler SHALL stay disabled until `enable`, which SHALL start the count again. A dependent handler SHALL have a limit of its own and SHALL be disabled alone.

#### Scenario: One too many
- **WHEN** `greet` has the limit 50 in `1m` and 51 avatars each send the avatar a first message within a minute
- **THEN** `greet` acts on 50 of them, is disabled, and the operator log names `greet` and its limit

#### Scenario: After the period
- **WHEN** `greet` has the limit 50 in `1m`, acts 50 times within a minute, and an event arrives two minutes after the first
- **THEN** `greet` acts on it and stays enabled

#### Scenario: Dependent handler alone
- **WHEN** `greet:pause` reaches its limit
- **THEN** `greet:pause` is disabled and `greet` goes on acting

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
An action SHALL use only `im` (see `message-send`); `say`, `shout` and `whisper` (see "Chat in an action"); `group chat` (see "Group chat in an action"); `accept` and `decline` with a request (see "Answering a request"); `pay` (see "Pay in an action"); `dialog answer` and `dialog ignore` with a dialog (see "Answering a dialog"); `tp`, `sit`, `stand` and `home` (see "Movement in an action"); `tplm`, `requesttp` and `sendtp` (see "Teleports with others in an action"); `touch` (see "Touch in an action"); `addfriend` and `group invite` (see "Offers in an action"); `attach`, `wear`, `detach`, `anim` and `sound` (see "The inventory in an action"); `ding` (see "Ding in an action"); `sleep` (see "Sleep in an action"); every form of `handler` that changes a handler, on any handler, by its name or as `this` or `parent` (see "This and parent in an action", "Writing a variable in an action" and "Changing handlers in an action"), a block among them (see `handler-bodies`); `global NAME` with `set`, `add`, `remove` or `clear`; if blocks (see `if-blocks`); for blocks (see `for-blocks`); `local` (see `local-variables`); `return` (see `return-command`); and calls of subs (see `subroutines`). Any other command, `sub` among them, any other form of `group` or of `dialog`, `handler list`, the forms `show` and `param` of `handler` with nothing after `param`, `param PARAM show`, and any other form of `global` SHALL be answered with an error when the action is set. A handler for a `sent` event whose action uses `im`, `say`, `shout`, `whisper` or `group chat` SHALL be refused by `enable`, since what it sent would fire it, or another handler for a `sent` event, again. A handler for a `money` event other than `money:received`, the family `money` among them, whose action uses `pay` SHALL be refused by `enable`, since its payment would fire it, or another such handler, again. A handler for a `dialog_closed` event whose action uses `dialog answer` or `dialog ignore` SHALL be refused by `enable`, since the dialog it tells of is closed. A handler for a `moved` event, the family `moved` among them, whose action uses `tp`, `tplm`, `requesttp`, `sit`, `stand` or `home` SHALL be refused by `enable`, since its movement would fire it, or another handler for a `moved` event, again. An action SHALL use a command where a branch of one of its if blocks or the body of one of its for blocks holds it, and where a sub it calls holds it, directly or through the subs that one calls, whether or not a firing comes to it.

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

#### Scenario: A loop, a local and a return in an action
- **WHEN** `handler greet action` is run with one argument of the lines `local n type int`, `local n set 0`, `for av in $nearby.avatars`, `local n add 1`, `end for`, `if $locals.n == 0`, `return`, `end if` and `say $"${locals.n} here"`
- **THEN** the action is accepted, and `handler greet show` gives the blocks

#### Scenario: A message in a loop for every message
- **WHEN** the handler `echo` is for `sent:im` and its action is a for block over `$friends` that holds `im $locals.av again`, and `handler echo enable` is run
- **THEN** the command is answered with an error saying that a handler for `sent` sends no instant message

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

### Requirement: The values an action writes
A VALUE SHALL be a written word or a `$` value. For a list or a set of T each SHALL be one value of T, or a `$` value that is a list of T, every value of which is taken. A `string` SHALL take words and `string` values, joined with single spaces; a `Vector` three numbers or one `Vector` value; any other variable one value. `enable` SHALL refuse a variable that does not exist, a VALUE that does not fit, `clear` on what is neither a list nor a set, and `add` and `remove` on such a variable that is no number either (see "Counting in an action").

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

#### Scenario: A value added to a number
- **WHEN** `tips` for `money:received` has the action `global tips add $ev.amount`, the global `tips` has the type `amount` and a value, and `handler tips enable` is run
- **THEN** the command succeeds

#### Scenario: A number cleared
- **WHEN** `greet` has the parameter `n` of the type `int` and the action `handler this param n clear`, and `handler greet enable` is run
- **THEN** the command is answered with an error saying that `clear` is for a list and a set, and naming `handler greet param n set`

### Requirement: Counting in an action
`add VALUE` and `remove VALUE` on a variable of the type `int`, `float` or `amount` SHALL be commands of an action as they are on a list (see "Writing a variable in an action"), with one VALUE: a number written out, or a `$` value of the variable's type. A firing SHALL count as the operator's command does (see `variables`, "Counting on a number"). `enable` SHALL refuse several VALUEs, one that does not fit, and a number that has no value.

#### Scenario: The first three
- **WHEN** `greet` for `im:avatar` has the parameter `n` of the type `int` with the value `0`, the test `$params.n < 3` and the commands `im $ev.sender hello` and `handler this param n add 1`, and four messages arrive a minute apart
- **THEN** the first three are answered, the fourth is not, and `n` is `3`

#### Scenario: What was paid
- **WHEN** `tips` for `money:received` has the action `global tips add $ev.amount`, the global `tips` of the type `amount` has the value L$0, and the avatar is paid L$100 and then L$250
- **THEN** the value of `tips` is L$350

#### Scenario: Counted down to nothing
- **WHEN** `gift` for `im:avatar` has the parameter `left` of the type `int` with the value `2`, the test `$params.left > 0` and the commands `im $ev.sender "here you are"` and `handler this param left remove 1`, and three messages arrive a minute apart
- **THEN** two are answered, and `left` is `0`

#### Scenario: Counted for the handler depended on
- **WHEN** `greet:seen` for `sent:im` has the action `handler parent param n add 1`, `n` of `greet` is `1`, and the operator sends an instant message
- **THEN** `n` of `greet` is `2`

#### Scenario: A value of another type
- **WHEN** `tips` for `money:received` has the action `global paid add $ev.amount`, the global `paid` has the type `int` and a value, and `handler tips enable` is run
- **THEN** the command is answered with an error naming `amount` and `int`

#### Scenario: A word that is no number
- **WHEN** `greet` has the action `handler this param n add many`, `n` is an `int` with a value, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `many` and `int`

#### Scenario: Two steps in one command
- **WHEN** `greet` has the action `handler this param n add 1 $ev.text`, and `handler greet enable` is run
- **THEN** the command is answered with an error saying that an `int` is counted on by one value

#### Scenario: A counter that was never set
- **WHEN** `greet` has the parameter `n` of the type `int` with no value and the action `handler this param n add 1`, reads `n` nowhere, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `n` and `handler greet param n set`

#### Scenario: More taken than there is
- **WHEN** `spend` for `money:received` has the commands `global budget remove $ev.amount` and `im jane.doe thanks`, the global `budget` of the type `amount` is L$100, and the avatar is paid L$250
- **THEN** the first command is refused, the action ends there with its line in the operator log, `budget` is still L$100, and no message is sent

#### Scenario: Refused under try
- **WHEN** the first command of `spend` is `try global budget remove $ev.amount`, and the avatar is paid L$250
- **THEN** `budget` is still L$100 and the message is sent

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

### Requirement: Carrying out an action
The commands of an action SHALL be carried out in order, one at a time, each starting when the one before it has been answered, or, where that one is marked with `spawn`, has been answered or has gone on by itself (see "Spawn in an action"). A refused command that is not marked with `try` SHALL end the action, and the action SHALL then have failed. An action that was carried out to its end SHALL have succeeded, also while a spawned command of it is still under way. A handler SHALL carry out one action at a time: further firings SHALL wait their turn, in the order their events arrived.

#### Scenario: Refused command
- **WHEN** an action has the commands `im $ev.sender hello` and `im $ev.sender again`, and the first is refused
- **THEN** the second is not carried out, the action has failed, and no pause starts

#### Scenario: Refused under try
- **WHEN** the first command is `try im $ev.sender hello` and is refused, and the second goes out
- **THEN** the action has succeeded and the pause starts

#### Scenario: Succeeded with a command under way
- **WHEN** the one command of an action is `spawn tp 128 128 25 Club` and the teleport has begun
- **THEN** the action has succeeded and the pause starts, before the avatar has arrived

### Requirement: Whose commands an action's are
A command of an action SHALL be carried out as the control socket carries out the same command, as the handler's and not the operator's. RLV restrictions SHALL apply to it as to what the bot does by itself. It SHALL NOT be the command that `rlv mode override` exempts and SHALL leave the override in place. It SHALL change the placement mode only where it moves the avatar: a `tp`, a `tplm`, a `requesttp`, a `sit`, a `stand` and an `accept` of a teleport offer that is carried out SHALL put the bot in manual mode, as the operator's does (see `avatar-commands`, "Commands that suspend automatic placement"), and `home` SHALL put it in holding mode. A command that is refused, and every other command of an action, SHALL leave the mode as it is.

#### Scenario: Held back by RLV
- **WHEN** a collar holds `sendim`, and `greet` fires with the action `im $ev.sender hello` for Jane Doe's message
- **THEN** Jane Doe receives nothing, and the operator log names `greet`, Jane Doe, `sendim` and the collar

#### Scenario: Override not used up
- **WHEN** `rlv mode override` is in force and a handler's action sends an instant message
- **THEN** the message is held to the restrictions, and the override is still in force for the operator's next command

#### Scenario: Manual after a handler's teleport
- **WHEN** the bot holds a seat in `Target` and the handler `club` teleports the avatar to `Club` with `tp 128 128 25 Club`
- **THEN** `status` prints `mode: manual`, and the bot does not take the avatar back by itself

#### Scenario: Holding again
- **WHEN** a handler then acts with `home`
- **THEN** `status` prints `mode: holding`, and the bot teleports the avatar to the held location and seats it there

#### Scenario: A message changes nothing
- **WHEN** the bot holds a seat and a handler acts with `im $ev.sender hello`
- **THEN** `status` still prints `mode: holding`

#### Scenario: A refused teleport
- **WHEN** a collar holds `tploc`, the bot holds a seat, and a handler's `tp 128 128 25 Club` is refused
- **THEN** `status` still prints `mode: holding`

#### Scenario: Manual after asking for a teleport
- **WHEN** the bot holds a seat and a handler acts with `requesttp $ev.sender`
- **THEN** `status` prints `mode: manual`, as after the operator's `requesttp`

#### Scenario: An offer changes nothing
- **WHEN** the bot holds a seat and a handler acts with `sendtp $ev.sender`, `touch` or `attach`
- **THEN** `status` still prints `mode: holding`

### Requirement: An absent value in a firing
When the pause key or a command of an action reads an absent value, the firing SHALL be given up: the bot SHALL send nothing in the value's place, SHALL count the action as failed, and SHALL write a line to the operator log naming the handler and the value. The handler SHALL stay enabled.

#### Scenario: Name not known
- **WHEN** `greet` has the action `im $ev.sender $ev.sender.display_name`, an avatar whose display name the bot does not know sends a message, and the lookup of the name fails
- **THEN** no instant message goes out, and the operator log names `greet` and `$ev.sender.display_name`

#### Scenario: A name that is looked up
- **WHEN** `greet` has the same action, an avatar whose display name the bot does not know sends a message, and the grid answers `JD` a second later
- **THEN** the avatar receives `JD`, a second or more after its message

#### Scenario: A name read as it is
- **WHEN** `greet` has the action `im $ev.sender $ev.sender.display_name.quick()` and an avatar whose display name the bot does not know sends a message
- **THEN** no lookup is waited for, no instant message goes out, and the operator log names `greet` and the value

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

### Requirement: Changing a handler
The forms `event`, `action`, `filter add`, `filter expression`, `filter remove`, `filter clear`, `pause key` and `pause on` SHALL be answered with an error for an enabled handler, the error naming `disable`. The forms `pause period`, `rate period`, `rate limit` and `rate pace`, and every form of `param`, SHALL work on an enabled handler and apply at once, but for a `param PARAM delete` and a `param PARAM type` that `variables`, "A variable an enabled handler reads", refuses.

#### Scenario: Filter of an enabled handler
- **WHEN** `greet` is enabled and `handler greet filter clear` is run
- **THEN** the command is answered with an error naming `handler greet disable`, and the filter is unchanged

#### Scenario: Value of an enabled handler
- **WHEN** `greet` is enabled and `handler greet param message set Away` is run
- **THEN** the next action of `greet` uses `Away`

#### Scenario: An expression for an enabled handler
- **WHEN** `handler scripts filter expression $ev.sender in $params.balls or $ev.sender.person in $params.trusted` is run while `scripts` is enabled
- **THEN** the command is answered with an error naming `disable`, and the filter is unchanged

#### Scenario: The pace of an enabled handler
- **WHEN** `fall` for `state` is enabled with the pace `1s`, and `handler fall rate pace 10s` is run
- **THEN** the command succeeds, and `fall` is handed its next `state` event no sooner than ten seconds after the one it was last handed

#### Scenario: A set of an enabled handler
- **WHEN** `tp` is enabled with the test `$ev.sender in $params.trusted`, `handler tp param trusted add "John Roe"` is run, and John Roe then offers the avatar a teleport
- **THEN** the command succeeds, and the test holds for his offer

#### Scenario: A parameter made for an enabled handler
- **WHEN** `greet` is enabled and `handler greet param note type string` is run
- **THEN** the command succeeds, `greet` stays enabled, and it has the parameter `note` with no value

### Requirement: Disabling and deleting
`handler NAME disable` SHALL stop the handler from acting, drop the firings that wait, and keep everything else: its parameters and their values, its filter, its pauses and its rate limit. A firing being carried out SHALL end after the command it is carrying out, and at once where that command is a `sleep`. `disable` on a disabled handler SHALL succeed and say that nothing changed. `handler NAME delete` SHALL remove the handler and its dependent handlers, enabled or not, and SHALL end a `sleep` of theirs at once.

#### Scenario: Disable keeps the values
- **WHEN** `greet` is disabled and enabled again
- **THEN** its parameter values, its filter and its pause period are as before

#### Scenario: Delete
- **WHEN** `handler greet delete` is run and `handler greet show` after it
- **THEN** the second command exits with status 1 with a text that names `greet`

#### Scenario: Disabled in its sleep
- **WHEN** `greet` has the action `sleep 10m` and `im $ev.sender hello`, a firing of it sleeps, and `handler greet disable` is run
- **THEN** no instant message goes out, neither then nor ten minutes later, and no pause starts

#### Scenario: Enabled again
- **WHEN** `greet` is then enabled again and Jane Doe sends a message
- **THEN** `greet` acts on that message, with a sleep of its own

#### Scenario: Deleted in its sleep
- **WHEN** a firing of `greet` sleeps and `handler greet delete` is run
- **THEN** no command of that firing is carried out after it

### Requirement: When a handler acts
For an event a handler is handed, the bot SHALL read the filter when the event arrives, or as soon after as the lookups it needs are answered (see "A filter that waits"), and SHALL let a firing that passed it wait its turn. When the turn comes it SHALL look at the pause, then at the rate limit, and then carry out the action. A firing that the filter or a running pause turns away SHALL start no pause and SHALL NOT count towards the rate limit.

#### Scenario: Two messages close together
- **WHEN** `greet` has the pause `2h` and the key `$ev.sender`, and Jane Doe sends two messages before the action for the first has been answered
- **THEN** `greet` acts on the first only

#### Scenario: Order of handlers
- **WHEN** two enabled handlers are for `im:avatar` and an avatar sends a message
- **THEN** both act on it, in the order the handlers were made

### Requirement: What an action causes
An event that a command of an action causes SHALL be handed to no handler of this capability, with these exceptions. A `sent` event, the `money` event of a payment that a `pay` of an action sent, the `dialog_closed` event of a dialog that a command of an action answered or ignored and the `moved` event of a movement that a command of an action began SHALL be handed on, each with `by` as `handler`, and a `moved` event with the handler's name as `handler`. A `placement` event SHALL be handed on whatever changed the mode or what is held. The `state` events that a command of an action causes SHALL fire as `bot-events` says, and SHALL be handed to the handlers for `state` as any other `state` event is, the handler that gave the command among them (see "The pace of a handler for state"). Of the avatar's own events (see `bot-events`, "The avatar's own events fire whatever caused them"), the `teleport`, `region` and `sit` events SHALL be held back as "Events of an action's movement" says, and the `session`, `attachment` and `friend` events and `alert` SHALL be handed on. The `avatar` events of `bot-events` SHALL be handed on: an avatar comes and goes by its own doing, whatever a handler sent it before.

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

#### Scenario: An arrival a handler caused
- **WHEN** the handler `tp` accepts Jane Doe's teleport offer with `accept $ev`, the avatar arrives in `Home`, and `arrived` is for `region:entered` with the action `im "Rig Owner" $ev.region`
- **THEN** `arrived` is not handed the `region:entered` event of that arrival and Rig Owner receives nothing, and when the operator then runs `rslbot ctl tp 128 128 25 Target`, Rig Owner receives `Target`

#### Scenario: A handler's own movement
- **WHEN** `club` for `region:entered` teleports the avatar to `Club`, and `watch` is for `moved` with the test `$ev.handler == club`
- **THEN** `watch` is handed the `moved:tp` event of that teleport, whose `by` is `handler`, and its test holds

#### Scenario: The mode after a handler's movement
- **WHEN** the bot holds a seat, `club` teleports the avatar to `Club`, and `mode` is for `placement` with the test `$ev.mode == manual`
- **THEN** `mode` is handed the `placement` event the teleport brought about, and acts on it

#### Scenario: A state a handler brought about
- **WHEN** `up` for `state` has the test `$ev.state.sitting == ground` and the action `stand`, and `seen` for `state` has the test `$ev.old.sitting == ground` and the action `im "Rig Owner" up`, and the avatar is sat on the ground
- **THEN** `up` stands the avatar up, `seen` is handed the `state` event of that stand and Rig Owner receives `up`, and `up` is handed it too and does not act on it

#### Scenario: An avatar a handler invited
- **WHEN** `lift` offers Jane Doe a teleport with `sendtp $ev.sender`, she accepts and arrives in the region, and `greet` is for `avatar:arrived`
- **THEN** `greet` is handed the `avatar:arrived` event of her arrival

### Requirement: Showing handlers
`handler list` SHALL answer with one line for each handler, in the order they were made: its name, its event, and whether it is enabled, disabled, or disabled by its rate limit. `handler NAME show` SHALL answer with all of the handler: its state, event, parameters with their types and values, numbered tests and expressions, pause period, pause key and how many pauses are running, rate limit, the pace where the handler is for `state` or `timer`, given as `none` for a timer that has none, and action. Neither SHALL change anything.

#### Scenario: List
- **WHEN** the handlers `greet` and `greet:pause` exist and `rslbot ctl handler list` is run
- **THEN** the answer has two lines, `greet` first

#### Scenario: No handlers
- **WHEN** no handler exists and `rslbot ctl handler list` is run
- **THEN** the command exits with status 0 and says that there are none

#### Scenario: Disabled by the rate limit
- **WHEN** `greet` was disabled by its rate limit and `handler greet show` is run
- **THEN** the answer says so and gives the limit

#### Scenario: An expression as it is shown
- **WHEN** `handler scripts filter expression ( $ev.sender in $params.balls || $ev.sender.person in $params.trusted ) && $ev.text != ""` was run
- **THEN** `handler scripts show` gives the entry as `( $ev.sender in $params.balls or $ev.sender.person in $params.trusted ) and $ev.text != ""`

#### Scenario: The pace of a handler for state
- **WHEN** `fall` is for `state`, `greet` is for `im`, and `handler fall show` and `handler greet show` are run
- **THEN** the first answer gives the pace as `1s`, and the second names no pace

#### Scenario: The pace of a handler for timer
- **WHEN** `hourly` is made for `timer`, `handler hourly show` is run, and again after `handler hourly rate pace 1h`
- **THEN** the first answer gives the pace as `none` and the second as `1h`

### Requirement: Handlers appear in the operator log
The bot SHALL write to the operator log a line starting with `handler` and the handler's name for: every action it starts, with the event's type; every request a command of an action accepted or declined, with what the request asks for and who sent it; every command of an action that is refused, with the command, the values put into it and the reason; every firing given up; and a handler disabled by its rate limit. It SHALL write no line for an event that a filter or a pause turned away, nor for a firing dropped because its request no longer waits.

#### Scenario: Action carried out
- **WHEN** `greet` acts on Jane Doe's `im:avatar` event
- **THEN** the operator log has a line with `greet` and `im:avatar`

#### Scenario: Turned away
- **WHEN** an event of `greet` is turned away by its filter
- **THEN** the operator log has no line for it

#### Scenario: Request accepted
- **WHEN** the handler `tp` accepts Jane Doe's teleport offer
- **THEN** the operator log has a line with `tp`, the teleport offer, Jane Doe and that it was accepted, and no line of the bot's saying that the offer waits

#### Scenario: Request declined
- **WHEN** the handler `nofriends` declines John Roe's friendship offer
- **THEN** the operator log has one line for it, which starts with `handler nofriends` and says that the offer was declined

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

### Requirement: Membership of a list of values
When LEFT is a list of values, as `kinds` of a `request` event is and as a parameter or a global that is a list or a set is, `LEFT in LIST` SHALL hold when every value of LEFT is in the list, and `LEFT not in LIST` when none of them is. The values of LEFT SHALL have the list's type. For a LEFT that holds no value both SHALL hold.

#### Scenario: Every permission is listed
- **WHEN** the parameter `harmless` of the type `set<RequestKind>` holds `anim` and `controls`, `scripts` for `request:script` has the test `$ev.permissions in $params.harmless`, and a script asks for permission to trigger animations and to take controls in one request
- **THEN** the test holds

#### Scenario: One permission is not listed
- **WHEN** the same handler is handed the request of a script that asks to trigger animations and to attach
- **THEN** the test does not hold

#### Scenario: Not in is not the opposite
- **WHEN** the parameter `dangerous` holds `attach`, and a script asks to trigger animations and to attach in one request
- **THEN** neither `$ev.permissions in $params.dangerous` nor `$ev.permissions not in $params.dangerous` holds

#### Scenario: Nothing granted
- **WHEN** RLV is off and a handler for `request:script` has the test `$ev.granted in $params.harmless`
- **THEN** the test holds for every script's request, since `granted` holds nothing

#### Scenario: One variable in another
- **WHEN** the parameter `asked` of the type `list<RequestKind>` holds `anim` and `controls`, and the global `harmless` of the type `set<RequestKind>` holds `anim`, `controls` and `camera`
- **THEN** the test `$params.asked in $globals.harmless` holds, and no longer once `handler scripts param asked add attach` is run

### Requirement: A membership test that cannot be decided
A membership test SHALL NOT hold, whatever its operator, when LEFT is absent, when LIST is a list the bot keeps that is not ready and is read with `quick()`, or one whose lookup has failed (see `value-lists`), or when LEFT equals no element while the list holds an avatar by name and the lookup of the name of the avatar on the left has failed (see "An avatar compared by name"). The handler SHALL NOT act on the event, and nothing SHALL be written to the operator log for it but the line of a lookup that failed.

#### Scenario: No confirmed owner
- **WHEN** `scripts` has the test `$ev.sender.person not in $params.banned` and a script asks for permissions whose object has no owner the grid has confirmed
- **THEN** the test does not hold

#### Scenario: Groups not listed yet
- **WHEN** a handler for `request:group` has the test `$ev.group not in $groups.quick()` and an invitation arrives before the grid has listed the avatar's groups
- **THEN** the test does not hold, nothing is waited for, and the operator log has no line

#### Scenario: A name the bot does not know
- **WHEN** the parameter `banned` holds `John Roe` by name, a handler for `im` has the test `$ev.sender.person not in $params.banned`, an object sends the avatar a message whose owner the bot knows by UUID and not by name, and the lookup of the owner's name fails
- **THEN** the test does not hold, and the operator log has the line of the failed lookup

#### Scenario: Groups that do not come
- **WHEN** a handler for `request:group` has the test `$ev.group not in $groups`, an invitation arrives before the grid has listed the avatar's groups, and the list does not come within 5 seconds
- **THEN** the test does not hold, and the operator log has the line of the failed lookup

### Requirement: Answering a request
`accept VALUE` and `decline VALUE` in an action SHALL accept or decline the request VALUE stands for, as the `accept` and `decline` commands of `permission-requests` do for the request of that number, with what "Whose commands an action's are" says. VALUE SHALL be a value of the type `Request` (see `bot-events`, "The request as a value"). A written word in its place, and a kind, SHALL be answered with an error when the action is set; further arguments of `accept` SHALL be the kinds to grant (see "Granting part of a request"), and `decline` SHALL take none.

#### Scenario: Offers of friends
- **WHEN** the handler `tp` is for `request:tp`, has the test `$ev.sender in $friends` and the action `accept $ev`, and Jane Doe, a friend, offers the avatar a teleport
- **THEN** the avatar is teleported to Jane Doe, and an offer of John Roe, who is no friend, waits

#### Scenario: Declined
- **WHEN** the handler `nofriends` is for `request:friend` with the action `decline $ev`, and John Roe offers the avatar friendship
- **THEN** John Roe's viewer is told that the offer was declined, and `perms waiting` does not list it

#### Scenario: Every sort with one handler
- **WHEN** the handler `all` is for `request`, has the test `$ev.sender.person in $params.trusted` and the action `accept $ev`, and Jane Doe, who is in `trusted`, gives the avatar a notecard and then offers a teleport
- **THEN** both are accepted

#### Scenario: A kind written out
- **WHEN** `handler tp action accept tp` is run
- **THEN** the command is answered with an error saying that `accept` in an action takes the request, `$ev`

#### Scenario: Held back by RLV
- **WHEN** a collar holds `unsit`, the avatar sits, and the handler `tp` fires with `accept $ev` for Jane Doe's teleport offer
- **THEN** the avatar stays, the offer waits, and the operator log names `tp`, `unsit` and the collar

### Requirement: An accepted invitation pays no fee
`accept` in an action SHALL NOT pay. An invitation into a group that costs L$ to join SHALL be refused as `accept group` without `--pay` is (see `permission-requests`, "Invitations with a fee are not accepted by themselves"), and SHALL go on waiting, whether or not `payments.perms` lists `handler`. `prices` and `payees` SHALL NOT be commands of an action: each SHALL be answered with an error when the action is set, as "Commands an action may use" says.

#### Scenario: An invitation with a fee
- **WHEN** the handler `clubs` is for `request:group` with the action `accept $ev`, and Jane Doe invites the avatar into a group that costs L$250 to join
- **THEN** the avatar does not join, nothing is paid, the invitation waits, and the operator log names `clubs` and the fee

#### Scenario: Free invitations only
- **WHEN** `clubs` has the test `$ev.fee == 0` and the same invitation arrives
- **THEN** `clubs` does not act on it

#### Scenario: Money back
- **WHEN** `handler refund event money:received` was run and `handler refund action pay $ev.amount avatar $ev.party.Avatar` is run
- **THEN** the action is accepted, as "Pay in an action" says

### Requirement: A request that no longer waits
When the turn of a firing for a `request` event comes and its request no longer waits, the bot SHALL drop the firing before it looks at the pause: it SHALL NOT carry out the action, start a pause, count the firing towards the rate limit or write a line to the operator log. The handlers of the auto-accept rules (see `permission-requests`, "Auto-accept rules") SHALL be handlers like any other, and SHALL have their turn in the order in which the handlers were made.

#### Scenario: Accepted by the rules first
- **WHEN** the rule for `tp` was made `all` before the handler `note` was made, `note` is for `request:tp` with the action `im $ev.sender "one moment"`, and Jane Doe offers the avatar a teleport
- **THEN** `accept-tp` accepts the offer, `note` sends nothing, and the operator log has no line of `note`

#### Scenario: Two handlers for one request
- **WHEN** the handlers `first` and `second` are both for `request:friend` with the action `accept $ev`, and Jane Doe offers friendship
- **THEN** `first` accepts the offer, and `second` neither acts nor writes a line

#### Scenario: Answered while the action runs
- **WHEN** the handler `tp` has the action `im $ev.sender "on my way"` followed by `accept $ev`, and the operator declines the offer before the `accept` is carried out
- **THEN** the `accept` is refused as that of a request that does not wait, and the operator log names `tp` and the reason

#### Scenario: Made before the rule
- **WHEN** `note` was made before `rslbot ctl perms autoaccept tp all` was first run, and Jane Doe offers the avatar a teleport
- **THEN** `note` sends `one moment`, and `accept-tp` then accepts the offer

### Requirement: Comparisons of numbers
`LEFT < RIGHT`, `LEFT <= RIGHT`, `LEFT > RIGHT` and `LEFT >= RIGHT` SHALL hold when LEFT is smaller than RIGHT, not greater, greater, or not smaller, by the order `bot-events` gives. LEFT SHALL be a value of a type that has an order, and RIGHT a value of the same type, or written out and read as LEFT's type. A test on a type without an order, on a list of values, on two values of different types, and of a `time` against a written value SHALL be refused by `enable`.

#### Scenario: A costly invitation
- **WHEN** `club` for `request:group` has the test `$ev.fee > 100` and the action `decline $ev`, and Jane Doe invites the avatar into a group that costs L$250 to join
- **THEN** the bot declines the invitation, and an invitation into a group that costs L$100 is left waiting

#### Scenario: Not greater
- **WHEN** a handler for `request:group` has the test `$ev.fee <= 100`
- **THEN** the test holds for an invitation that costs L$100 and for one that costs nothing, and not for one that costs L$101

#### Scenario: A value on the right
- **WHEN** `club` has the parameter `limit` of the type `amount` with the value `100` and the test `$ev.fee <= $params.limit`
- **THEN** `enable` succeeds, and the test holds for an invitation that costs L$50

#### Scenario: Two types
- **WHEN** `club` has the parameter `limit` of the type `int` and the test `$ev.fee <= $params.limit`, and `handler club enable` is run
- **THEN** the command is answered with an error naming `amount` and `int`

#### Scenario: A moment written out
- **WHEN** a handler for `im` has the test `$ev.time > 1700000000` and is enabled
- **THEN** `enable` is answered with an error saying that a `time` is compared with another value only

#### Scenario: Nothing to compare
- **WHEN** a handler for `request` has the test `$ev.fee >= 0` and Jane Doe offers the avatar a teleport
- **THEN** the test does not hold, since a teleport offer has no `fee`

### Requirement: Tests on text
`LEFT contains RIGHT`, `LEFT starts RIGHT` and `LEFT ends RIGHT` SHALL hold when the text RIGHT is in the text LEFT, at its start, or at its end, compared letter for letter; a text that is to be compared without regard to capitals is written with `lower()` (see "Text in lower case"). With `not` before the operator the test SHALL hold when it is not. Both sides SHALL have the type `string`, RIGHT written out or a value. A test on any other type SHALL be refused by `enable`, but for `contains` with a list of values on its left (see "A value among a list's values").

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
- **WHEN** a handler for `im:avatar` has the test `$ev.sender.display_name not contains x`, an avatar whose display name the bot does not know sends a message, and the lookup of the name fails
- **THEN** the test does not hold

#### Scenario: Whatever the capitals
- **WHEN** `help` for `im:avatar` has the test `$ev.text.lower() starts "!help"`
- **THEN** the test holds for the messages `!help me`, `!Help` and `!HELP ME`, and not for `please !help`

### Requirement: An empty text on the right
`filter add` SHALL refuse a test on text whose RIGHT is written out as the empty text, since every text contains it. When RIGHT is a value that is the empty text as the event arrives, the test SHALL NOT hold, whatever its operator.

#### Scenario: Written out
- **WHEN** `handler help filter add $ev.text contains ""` is run
- **THEN** the command is answered with an error saying that the right side is empty, and `help` has no new test

#### Scenario: An empty value
- **WHEN** `help` has the parameter `word` of the type `string` whose value is the empty text, and the test `$ev.text not contains $params.word`
- **THEN** the test holds for no message

### Requirement: Text in lower case
`lower()`, written after a value of the type `string`, SHALL give that text with every letter in lower case, and an absent value for an absent one. Its value SHALL be a `string`. It SHALL stand wherever a value may, in a filter test on either side, in a pause key and in a command of an action: after a field, after `quick()`, `get()` or `must()` of a lazy field, and after `$params.NAME` and `$globals.NAME`.

#### Scenario: Equal but for the capitals
- **WHEN** a handler for `im` has the test `$ev.text.lower() == "come home"`
- **THEN** the test holds for the messages `come home`, `Come Home` and `COME HOME`, and not for `come home now`

#### Scenario: Two values
- **WHEN** a handler for `moved:tp` has the test `$ev.to.region.lower() == $params.home.lower()`, the parameter `home` has the value `Blue Lagoon`, and `rslbot ctl tp 128 128 25 blue lagoon` is handed to the simulator
- **THEN** the test holds

#### Scenario: Letters of other alphabets
- **WHEN** a handler for `im` has the test `$ev.text.lower() contains привіт`
- **THEN** the test holds for the message `ПРИВІТ усім`

#### Scenario: In an action
- **WHEN** `echo` for `im:avatar` has the action `im $ev.sender $ev.text.lower()` and Jane Doe sends the avatar `Hello THERE`
- **THEN** Jane Doe receives `hello there`

#### Scenario: A pause key
- **WHEN** `greet` has the pause `10m` and the key `$ev.text.lower()`, acts on the message `Hello`, and the message `HELLO` arrives a minute later
- **THEN** `greet` does not act on the second message

#### Scenario: An absent text
- **WHEN** a handler for `request` has the test `$ev.inviter_name.lower() contains doe` and Jane Doe offers the avatar a teleport
- **THEN** the test does not hold, since a teleport offer has no `inviter_name`, and with `$ev.inviter_name.lower() is null` in its place it holds

### Requirement: What lower() may follow
`lower()` after a value of any type but `string` SHALL be refused by `enable`, with an error naming the type and `string`: a record, a number, an enum, a list of values and a parameter of the type `any` among them. Nothing SHALL follow `lower()` but `into<T>()` (see "What may follow a cast"): a field or another method after it SHALL be refused by `enable`.

#### Scenario: Not a text
- **WHEN** a handler for `im:avatar` has the test `$ev.sender.lower() == "jane doe"` and is enabled
- **THEN** `enable` is answered with an error naming `Avatar` and `string`, and with `$ev.sender.name.lower() == "jane doe"` it succeeds

#### Scenario: A list of values
- **WHEN** a handler for `dialog` has the test `$ev.buttons.lower() contains yes` and is enabled
- **THEN** `enable` is answered with an error naming `list<string>` and `string`

#### Scenario: A parameter without a type
- **WHEN** the parameter `word` was added without a type, a handler has the test `$ev.text.lower() contains $params.word.lower()` and is enabled
- **THEN** `enable` is answered with an error naming `any` and `string`

#### Scenario: After lower
- **WHEN** a handler has the test `$ev.text.lower().lower() == hello` and is enabled
- **THEN** `enable` is answered with an error saying that nothing follows `lower()` but `into<T>()`

### Requirement: lower() after a lazy text
After a lazy field whose value is a `string`, `lower()` SHALL read the field as `get()` reads it. After `quick()`, `get()` or `must()` of such a field it SHALL take the value that method gives. It SHALL NOT follow `ready()`, which gives a `bool`.

#### Scenario: Waited for
- **WHEN** a handler for `im:avatar` has the test `$ev.sender.display_name.lower() contains doe` and an avatar whose display name the bot does not know sends a message
- **THEN** the filter waits for the lookup of the name, and holds when it gives `Jane DOE`

#### Scenario: As it is
- **WHEN** the same handler has the test `$ev.sender.display_name.quick().lower() contains doe` in its place
- **THEN** nothing is waited for, and the test does not hold for that message

#### Scenario: Must
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender $ev.sender.display_name.must().lower()` and the lookup of the name fails
- **THEN** the firing is given up as "A lookup that fails" says of `must()`

#### Scenario: After ready
- **WHEN** a handler has the test `$ev.sender.display_name.ready().lower() == true` and is enabled
- **THEN** `enable` is answered with an error saying that `ready()` gives a `bool`

### Requirement: A written word against a text in lower case
Where one side of `==`, `!=`, `contains`, `starts` or `ends`, with `not` or without, ends with `lower()` and the other is a word written out that has a letter `lower()` would change, `enable` SHALL refuse the test, with an error that gives the word in lower case. A `$` value on the other side, and the elements of a list on the right of `in` and `not in`, SHALL be read as they are and SHALL NOT be checked.

#### Scenario: A capital on the right
- **WHEN** a handler for `im` has the test `$ev.text.lower() contains Help` and is enabled
- **THEN** `enable` is answered with an error naming `help`, and with `$ev.text.lower() contains help` it succeeds

#### Scenario: Not equal
- **WHEN** a handler for `im` has the test `$ev.text.lower() != Stop` and is enabled
- **THEN** `enable` is answered with an error naming `stop`

#### Scenario: Nothing to change
- **WHEN** a handler for `im` has the test `$ev.text.lower() starts "!help 2"` and is enabled
- **THEN** `enable` succeeds

#### Scenario: A value is read as it is
- **WHEN** `help` has the parameter `word` of the type `string` with the value `Help` and the test `$ev.text.lower() contains $params.word`
- **THEN** `enable` succeeds, the test holds for no message, and with `$params.word.lower()` on the right it holds for `HELP me`

#### Scenario: A list is read as it is
- **WHEN** the parameter `words` of the type `set<string>` holds `Help`, and the handler `help` for `im` has the test `$ev.text.lower() in $params.words`
- **THEN** the test does not hold for the message `help`, and holds for it after `rslbot ctl handler help param words add help`

### Requirement: The bot's own avatar
`$me` SHALL be the bot's own avatar, of the type `Avatar`: its `uuid` the one the login gave, its `name` the name the bot logs in with, and its `display_name` lazy, as every avatar's is. It SHALL have `state` and `online` beside them (see "The state of the bot's own avatar" and "Whether the bot's own avatar is online"). A test, a pause key and an action SHALL read it as it is when the event arrives. It SHALL be absent until a login has succeeded, and SHALL stay known when a session ends.

#### Scenario: Who answers for the sender
- **WHEN** `mine` for `request:script` has the test `$ev.sender.person == $me` and the action `accept $ev`, and a script in an object the bot's own avatar owns asks for permission to trigger animations
- **THEN** the bot grants it, and the request of a script in Jane Doe's object is left waiting

#### Scenario: A field of the avatar
- **WHEN** a handler has the test `$ev.sender.uuid != $me.uuid`
- **THEN** `enable` succeeds

#### Scenario: A field of a later change
- **WHEN** a handler has the test `$me.state.seat.distance < 5`, a field `add-nearby-objects` built, and is enabled
- **THEN** `enable` succeeds

#### Scenario: A field an object does not have
- **WHEN** a handler has the test `$me.state.seat.description == x` and is enabled
- **THEN** `enable` is answered with an error naming `description` and `Object`

#### Scenario: Before the first login
- **WHEN** an event arrives before any login has succeeded and a handler for it has the test `$ev.sender != $me`
- **THEN** the test does not hold

### Requirement: The state of the bot's own avatar
`$me.state` SHALL be the state of the bot's own avatar, an `AvatarState` (see `bot-events`, "Avatar state"). It SHALL be absent where the avatar has no state, and while the avatar is on its way out of a region: during a teleport and during a logout. A test, a pause key and an action SHALL read it as it was when the event arrived, as they read `$me`.

#### Scenario: Where the avatar is
- **WHEN** `home` for `im:avatar` has the test `$me.state.region == "Blue Lagoon"` and Jane Doe sends the avatar a message
- **THEN** the test holds while the avatar is in `Blue Lagoon`, and does not hold while it is in `Sandbox`

#### Scenario: How it sits
- **WHEN** a handler for `im:avatar` has the test `$me.state.sitting == none`
- **THEN** the test holds while the avatar stands, and does not hold while it sits on a prim, for which `$me.state.sitting == object` holds

#### Scenario: No state
- **WHEN** a handler for `session:lost` has the test `$me.state is null`, and another the test `$me.state.region != "Blue Lagoon"`
- **THEN** the first holds for a session that was lost, and the second does not

#### Scenario: On the way to another region
- **WHEN** a handler for `region:left` has the test `$me.state is null` and the avatar teleports to another region
- **THEN** the test holds

#### Scenario: As the event arrived
- **WHEN** `where` for `im:avatar` has the action of the two commands `sleep 30s` and `im $ev.sender $me.state.region`, Jane Doe sends the avatar a message while it is in `Blue Lagoon`, and the avatar is teleported to `Sandbox` ten seconds later
- **THEN** Jane Doe receives `Blue Lagoon`

### Requirement: Whether the bot's own avatar is online
`$me.online` SHALL be a `bool`: `true` while there is a session and `false` while there is none. It SHALL never be absent: it is `false` before the first login too, where `$me` is absent. A test, a pause key and an action SHALL read it as it was when the event arrived.

#### Scenario: A session that was lost
- **WHEN** a handler for the family `session` has the test `$me.online == false`
- **THEN** the test holds for a `session:lost` event and does not hold for a `session:login` event

#### Scenario: Online and without a state
- **WHEN** an event arrives while a teleport of the avatar is under way
- **THEN** `$me.online` is `true` and `$me.state` is absent

#### Scenario: Before the first login
- **WHEN** an event arrives before any login has succeeded and a handler for it has the test `$me.online == false`
- **THEN** the test holds, and so does a test `$me is null`

### Requirement: State and online of another avatar
`state` and `online` SHALL be read of `$me` only. A path that reads either of another avatar SHALL be refused by `enable`, with an error naming the field and `$me`.

#### Scenario: The state of a sender
- **WHEN** a handler for `im:avatar` has the test `$ev.sender.state.region == "Blue Lagoon"` and is enabled
- **THEN** `enable` is answered with an error naming `state` and `$me`

#### Scenario: Whether a friend is online
- **WHEN** a handler for `friend:begun` has the test `$ev.avatar.online == true` and is enabled
- **THEN** `enable` is answered with an error naming `online` and `$me`

### Requirement: The seat of the bot's own avatar
`$me.state.seat` SHALL be an `Object` as any other. It SHALL fit an argument of a command that takes an `Object`. Its `owner` SHALL be lazy: not ready as the event arrives, and looked up by the seat's UUID as the owner of any object is (see "Methods of a lazy value"). A seat without a UUID SHALL have no lookup.

#### Scenario: The seat by its name
- **WHEN** a handler for `im:avatar` has the test `$me.state.seat.name == Bench`
- **THEN** the test holds while the avatar sits on a prim named `Bench`, and does not hold while it stands, when there is no seat

#### Scenario: The seat in a command
- **WHEN** `press` for `im:avatar` has the action `touch $me.state.seat` and is enabled, and Jane Doe sends the avatar a message while it sits on a prim
- **THEN** `enable` succeeds and that prim is clicked once, and a firing while the avatar stands is given up as "An absent value in a firing" says

#### Scenario: Who owns the seat
- **WHEN** a handler for `im:avatar` has the test `$me.state.seat.owner == $ev.sender`, the avatar sits on a prim Jane Doe owns, and Jane Doe sends it a message
- **THEN** the filter waits for the lookup of the owner and then holds, and with `$me.state.seat.owner.quick() == $ev.sender` it does not hold and nothing is waited for

### Requirement: A float in a test
A `float` SHALL be compared with `==`, `!=`, `<`, `<=`, `>` and `>=`, exactly as the two numbers are, with no margin. RIGHT SHALL be another `float` value, or written out and read as a `float`. A value of another type on the right, an `int` among them, SHALL be refused by `enable`.

#### Scenario: Above a height
- **WHEN** `high` for `im:avatar` has the test `$me.state.position.z > 100`
- **THEN** `100` is read as a `float`, and the test holds while the avatar stands at 128, 128, 250.5 and not while it stands at 128, 128, 25

#### Scenario: A whole number against a float
- **WHEN** `high` has the parameter `floor` of the type `int` and the test `$me.state.position.z > $params.floor`, and `handler high enable` is run
- **THEN** the command is answered with an error naming `float` and `int`, and with `floor` of the type `float` it succeeds

#### Scenario: Exactly
- **WHEN** a handler has the test `$me.state.position.z == 25`
- **THEN** the test holds while the avatar's height is 25, and does not hold while it is 25.004

#### Scenario: No position
- **WHEN** a handler has the test `$me.state.position.z < 100` and the avatar sits on an object the simulator has not placed yet
- **THEN** the test does not hold, since there is no `position`

#### Scenario: Not a number
- **WHEN** `handler high filter add $me.state.position.z > high` is run and `high` is enabled
- **THEN** `enable` is answered with an error naming `high` and `float`

### Requirement: What a state, a position and a float stand in
An `AvatarState`, a `Vector` and a `Location` SHALL be read through their fields. `enable` SHALL refuse each as a whole on a side of a test, but for `is null` and `is not null`, and in a pause key. As an argument of a command, a `Location` and a `Vector` SHALL stand as the place of a `tp` (see "The place of an action's teleport") and SHALL be refused anywhere else, and an `AvatarState` SHALL be refused everywhere. A `float` SHALL stand in a test, in a pause key and as a coordinate of a `tp`, and SHALL fit no other argument of a command.

#### Scenario: A position as a whole
- **WHEN** a handler has the test `$me.state.position == $me.state.raw` and is enabled
- **THEN** `enable` is answered with an error naming `Vector`

#### Scenario: Whether there is a position
- **WHEN** a handler has the test `$me.state.position is not null` and is enabled
- **THEN** `enable` succeeds, and the test holds while the avatar stands in a region

#### Scenario: A state as a key
- **WHEN** `handler greet pause key $me.state` is run and `greet` is enabled
- **THEN** `enable` is answered with an error naming `AvatarState`, and with the key `$me.state.region` it succeeds

#### Scenario: A float in a message
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender $me.state.position.z` and is enabled
- **THEN** `enable` is answered with an error naming `float` and `string`

#### Scenario: A region in a message
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender $me.state.region` and is enabled
- **THEN** `enable` succeeds, and Jane Doe, who sends the avatar a message, receives the name of the region the avatar is in

#### Scenario: A location as a whole
- **WHEN** a handler for `placement` has the test `$ev.location == Home/128/128/25` and is enabled
- **THEN** `enable` is answered with an error naming `Location`, and with `$ev.location.region == Home` it succeeds

#### Scenario: A location in a teleport
- **WHEN** `handler keep action tp $ev.location` is run for `keep`, which is for `placement`, and `handler keep enable` after it
- **THEN** both succeed, as "The place of an action's teleport" says of a `Location`

#### Scenario: A location in a message
- **WHEN** a handler for `placement` has the action `im "Rig Owner" $ev.location` and is enabled
- **THEN** `enable` is answered with an error naming `Location` and `string`, and with `$ev.location.region` it succeeds

#### Scenario: A position as a seat
- **WHEN** a handler for `state` has the action `sit $ev.old.position` and is enabled
- **THEN** `enable` is answered with an error naming `Vector` and `Object`

#### Scenario: A state as a place
- **WHEN** a handler for `state` has the action `tp $ev.old` and is enabled
- **THEN** `enable` is answered with an error naming `AvatarState`, and with `tp $ev.old.position $ev.old.region` it succeeds

### Requirement: Chat in an action
`say WORD...`, `shout WORD...` and `whisper WORD...` in an action SHALL say one line of local chat: their words, each written out or a `$` value of the type `string`, joined with single spaces. The line SHALL be said as the command of that name says it (see `message-send`), with its answers and its limits on the text. One of them with no word SHALL be answered with an error when the action is set.

#### Scenario: An answer in chat
- **WHEN** the handler `help` for `chat:say` has the filter test `$ev.text == !help` and the action `say I answer !help and !time`, and Jane Doe says `!help`
- **THEN** the avatar says `I answer !help and !time` on channel 0 with normal range

#### Scenario: A value in the line
- **WHEN** the handler `greet` for `chat:say` has the action `shout Welcome, $ev.sender.name`, and Jane Doe says `hi`
- **THEN** the avatar shouts `Welcome, Jane Doe` on channel 0

#### Scenario: No word
- **WHEN** `handler greet action say` is run
- **THEN** the command is answered with an error saying that `say` takes a message

#### Scenario: A value of another type
- **WHEN** the handler `greet` for `chat:say` has the action `say $ev.sender` and `handler greet enable` is run
- **THEN** the command is answered with an error naming `Sender` and `string`

#### Scenario: A line too long
- **WHEN** the action `say You said: $ev.text` is carried out for a line of 1020 bytes
- **THEN** the avatar says nothing, the action has failed, and the operator log names the handler and the limit

#### Scenario: Held back by RLV
- **WHEN** a collar holds `sendchat`, and `help` fires with the action `say hello` for Jane Doe's line
- **THEN** the avatar says nothing on channel 0, the action has failed, and the operator log names `help`, `sendchat` and the collar

### Requirement: The channel of an action's chat
The first word of `say` in an action, when it is written out, SHALL be read as "Chat-bar parsing of say messages" of `message-send` reads the start of a message: for a channel, `/shout` or `/whisper`. `//` there SHALL be answered with an error when the action is set. Nothing else SHALL be read that way: not a `$` value, and no word of `shout` or `whisper`. An action's chat SHALL neither use nor change the channel that the operator's `//` stands for.

#### Scenario: A channel
- **WHEN** the handler `door` for `chat:say` has the action `say /5 open $ev.sender.name`, and Jane Doe says `knock`
- **THEN** the avatar says `open Jane Doe` on channel 5 and nothing on channel 0

#### Scenario: A value that looks like a channel
- **WHEN** the handler `parrot` for `chat:say` has the action `say $ev.text`, and Jane Doe says `/1 unlock`
- **THEN** the avatar says `/1 unlock` on channel 0 and nothing on channel 1

#### Scenario: A value after a written word
- **WHEN** the handler `parrot` has the action `say Heard: $ev.text`, and Jane Doe says `/1 unlock`
- **THEN** the avatar says `Heard: /1 unlock` on channel 0

#### Scenario: The channel used last
- **WHEN** `handler door action say //again` is run
- **THEN** the command is answered with an error naming `//`

#### Scenario: The operator's channel is left alone
- **WHEN** `rslbot ctl say /7 first` is run, the handler `door` then says `open` on channel 5, and `rslbot ctl say //second` is run
- **THEN** the avatar says `second` on channel 7

#### Scenario: Only a channel
- **WHEN** `handler door action say /5` is run
- **THEN** the command is answered with an error saying that there is no text, and `handler door action say /5 $ev.text` is accepted

### Requirement: An action's chat in the operator log
The bot SHALL write one line to the operator log for every line of chat an action says, with the channel and the text, as `message-send`, "Commands appear in the operator log", says of the operator's. The line SHALL start with `handler` in place of `control`.

#### Scenario: A handler's line
- **WHEN** the handler `help` says `hello` on channel 0
- **THEN** the operator log has a line that starts with `handler` and gives channel 0 and `hello`, and none for it that starts with `control`

### Requirement: Group chat in an action
`group chat GROUP WORD...` in an action SHALL say one line in a group's chat, as the command of that name says it (see `group-chat`, "Group chat command"), with its answers and its limits on the text. The words SHALL be written out or `$` values of the type `string`, joined with single spaces. The command with no word SHALL be answered with an error when the action is set.

#### Scenario: An answer in the group
- **WHEN** the handler `help` for `group:chat` has the filter test `$ev.text == !help` and the action `group chat $ev.group I answer !help`, and Jane Doe says `!help` in `Builders`
- **THEN** the avatar says `I answer !help` in the chat of `Builders`

#### Scenario: No word
- **WHEN** `handler help action group chat $ev.group` is run
- **THEN** the command is answered with an error saying that `group chat` takes a group and a message

#### Scenario: A value that is no text
- **WHEN** the handler `help` for `group:chat` has the action `group chat $ev.group $ev.sender` and `handler help enable` is run
- **THEN** the command is answered with an error naming `Avatar` and `string`

### Requirement: The group of an action's group chat
The GROUP of `group chat` in an action SHALL be written out, and read when the action is carried out as `groups`, "Naming a group", reads it, or a `$` value of the type `Group`, which names the group by its UUID. No other word of the command SHALL be read for a group.

#### Scenario: A group written out
- **WHEN** the handler `tell` for `im:avatar` has the action `group chat "Night Owls" $ev.sender.name wrote: $ev.text`, and Jane Doe sends the avatar `hi`
- **THEN** the avatar says `Jane Doe wrote: hi` in the chat of `Night Owls`

#### Scenario: A value that is no group
- **WHEN** the handler `help` for `group:chat` has the action `group chat $ev.sender hello` and `handler help enable` is run
- **THEN** the command is answered with an error naming `Avatar` and `Group`

#### Scenario: A text that looks like a group
- **WHEN** the handler `help` for `group:chat` has the action `group chat $ev.group $ev.text`, and Jane Doe says `Dancers hello` in `Builders`
- **THEN** the avatar says `Dancers hello` in `Builders` and nothing in `Dancers`

#### Scenario: A group the avatar has left
- **WHEN** the action `group chat Builders hello` is carried out after the avatar left `Builders`
- **THEN** nothing is said, the action has failed, and the operator log names the handler and `Builders`

### Requirement: An action waits for a group's session
When the avatar is not in the session of the group an action's `group chat` names, the action SHALL wait for the command's answer as the operator's command waits (see `group-chat`, "Group chat command"), and its next command SHALL start when that answer has come. A session the grid refuses, or does not open in time, SHALL be a refused command of the action.

#### Scenario: First line after login
- **WHEN** nobody has spoken in `Builders` since the bot logged in, and an action has the commands `group chat Builders hello` and `im $ev.sender done`
- **THEN** the bot enters the session, says `hello`, and only then sends the instant message

#### Scenario: Session refused
- **WHEN** the grid does not let the avatar into the session of `Builders` and an action has the same two commands
- **THEN** nothing is said, no instant message is sent, the action has failed, and the operator log names the handler and the grid's reason

### Requirement: An action's group chat and RLV
A `group chat` of an action SHALL be held to the RLV restrictions as `rlv-restrictions`, "Group chat the avatar sends", says of the command, as every command of an action is (see "Whose commands an action's are").

#### Scenario: Held back by RLV
- **WHEN** a collar holds `sendim`, and `help` fires with the action `group chat $ev.group hello` for a line in `Builders`
- **THEN** nothing is said in `Builders`, the action has failed, and the operator log names `help`, `sendim` and the collar

#### Scenario: A group excepted
- **WHEN** a collar holds `sendim` and `sendim:Builders`, and the same action fires
- **THEN** `hello` is said in `Builders`

### Requirement: Pay in an action
`pay AMOUNT avatar AVATAR` and `pay AMOUNT object OBJECT` in an action SHALL pay as the `pay` command of `payments` does, for the interface `handler`, with every check and answer that capability gives. AMOUNT, AVATAR and OBJECT SHALL each be one word. Any other form SHALL be answered with an error that shows both forms when the action is set.

#### Scenario: Money back to the payer
- **WHEN** `payments.perms` lists `handler`, the handler `refund` for `money:received` has the action `pay $ev.amount avatar $ev.party.Avatar`, and Jane Doe pays the avatar L$50
- **THEN** Jane Doe is paid L$50, and the transaction log has a `received` and a `paid` record

#### Scenario: Passed on
- **WHEN** the handler `forward` for `money:received` has the action `pay $ev.amount avatar "Rig Owner"` and Jane Doe pays the avatar L$50
- **THEN** Rig Owner is paid L$50

#### Scenario: A name in two words
- **WHEN** `handler forward action pay 10 avatar Rig Owner` is run
- **THEN** the command is answered with an error showing `pay AMOUNT avatar AVATAR` and `pay AMOUNT object OBJECT`

#### Scenario: Handlers may not pay
- **WHEN** `payments.perms` is `["ctl"]` and `refund` fires for Jane Doe's payment
- **THEN** nothing is paid, the action has failed, and the operator log names `refund`, the command and `handler`

#### Scenario: Not on the whitelist
- **WHEN** `payments.whitelist` holds `Rig Owner` only and `refund` fires for Jane Doe's payment
- **THEN** nothing is paid, and the operator log names `refund` and the whitelist

### Requirement: The amount of an action's payment
AMOUNT SHALL be written in digits, as `payments`, "Amounts", has it, or be a `$` value of the type `amount`. A written amount that is no such number SHALL be answered with an error when the action is set, and a value of another type SHALL be refused by `enable`. A value of 0 SHALL be refused when the command is carried out, as the `pay` command refuses that amount.

#### Scenario: The sum received
- **WHEN** `refund` has the action `pay $ev.amount avatar $ev.party.Avatar` and Jane Doe pays the avatar L$7
- **THEN** Jane Doe is paid L$7

#### Scenario: A parameter
- **WHEN** `tip` has the parameter `sum` of the type `amount` with the value `25` and the action `pay $params.sum avatar "Rig Owner"`
- **THEN** `enable` succeeds and a firing pays Rig Owner L$25

#### Scenario: A number is no amount
- **WHEN** `tip` has the parameter `sum` of the type `int` and the same action, and `handler tip enable` is run
- **THEN** the command is answered with an error naming `int` and `amount`

#### Scenario: Written in words
- **WHEN** `handler tip action pay ten avatar "Rig Owner"` is run
- **THEN** the command is answered with an error naming `ten`

#### Scenario: Nothing to pay
- **WHEN** the handler `fees` for `request:group` has the action `pay $ev.fee avatar $ev.sender` and Jane Doe invites the avatar into a group that costs nothing to join
- **THEN** the `pay` is refused naming the amount `0`, nothing is paid, and the action has failed

### Requirement: The payee of an action's payment
AVATAR SHALL be written out, as `im` in an action takes its recipient, or be a value that is an `Avatar`. OBJECT SHALL be a UUID written out or a value that is an `Object`. A value of another type SHALL be refused by `enable`, and an `Object` that has no UUID SHALL give the firing up as an absent value does (see "An absent value in a firing").

#### Scenario: An avatar by name
- **WHEN** `forward` has the action `pay $ev.amount avatar rig.owner` and fires
- **THEN** the avatar the grid knows as `Rig Owner` is paid

#### Scenario: An avatar or a group is no avatar
- **WHEN** `refund` for `money:received` has the action `pay $ev.amount avatar $ev.party` and `handler refund enable` is run
- **THEN** the command is answered with an error naming `Avatar | Group` and `Avatar`

#### Scenario: A UUID is no avatar
- **WHEN** `refund` has the action `pay $ev.amount avatar $ev.party.uuid` and `handler refund enable` is run
- **THEN** the command is answered with an error naming `uuid` and `Avatar`

#### Scenario: The object that asked
- **WHEN** the handler `jar` for `im:object` has the test `$ev.text == "tip me"` and the action `pay 10 object $ev.sender`, and a tip jar nearby sends the avatar that instant message
- **THEN** the tip jar is paid L$10

#### Scenario: An object that does not say which it is
- **WHEN** the same handler fires for an instant message that does not give its object's UUID
- **THEN** nothing is paid, and the operator log names `jar` and `$ev.sender`

#### Scenario: An object by name
- **WHEN** `handler jar action pay 10 object "Tip Jar"` is run
- **THEN** the command is answered with an error saying that an object is given by its UUID

### Requirement: The description of an action's payment
A word `-d` or `--desc` written out after AVATAR SHALL start a description: the words after it, each written out or a `$` value of the type `string`, joined with single spaces and held to `payments`, "Description of a payment to an avatar". A value SHALL NOT be read as that option. `-d` after OBJECT, `-d` with no word after it and any other word after AVATAR SHALL be answered with an error when the action is set.

#### Scenario: With a description
- **WHEN** `forward` has the action `pay $ev.amount avatar "Rig Owner" -d passed on: $ev.text` and Jane Doe pays the avatar L$5 with the description `for the hat`
- **THEN** Rig Owner is paid L$5 with the description `passed on: Jane Doe paid you L$5: for the hat`

#### Scenario: A value in the option's place
- **WHEN** `handler forward action pay 5 avatar "Rig Owner" $params.note` is run
- **THEN** the command is answered with an error showing the forms, whatever `note` holds

#### Scenario: A value that reads like the option
- **WHEN** `forward` has the parameter `note` of the type `string` with the value `-d` and the action `pay 5 avatar "Rig Owner" -d $params.note $ev.text`
- **THEN** the description starts with `-d` and the text follows it

#### Scenario: Too long
- **WHEN** the description comes to 128 bytes when `forward` fires
- **THEN** the `pay` is refused naming 127 bytes, nothing is paid, and the action has failed

#### Scenario: Blocked by RLV
- **WHEN** a collar holds `sendim` and `forward` fires
- **THEN** Rig Owner is paid without the description, the action goes on, and the line of the operator log that says the payment was sent says that RLV held the description back

### Requirement: An action waits for its payment
A `pay` of an action SHALL be answered as `payments` answers the command: when the grid has reported the payment, or 15 seconds after it was sent, and after any wait for its turn (see `payments`, "A handler's payment waits its turn"). The action SHALL go on when the payment was made. A payment the grid refuses or does not confirm SHALL be a refused command.

#### Scenario: Thanks after the payment
- **WHEN** `refund` has the commands `pay $ev.amount avatar $ev.party.Avatar` and `im $ev.party.Avatar "Your money is back"`, and the grid confirms the payment a second after it was sent
- **THEN** the instant message goes out after the confirmation and not before

#### Scenario: Refused by the grid
- **WHEN** the grid reports that the payment of `refund` failed
- **THEN** the instant message does not go out, the action has failed, and the operator log names `refund` and the grid's reason

#### Scenario: Not confirmed
- **WHEN** the grid reports nothing about the payment of `refund`
- **THEN** the action has failed 15 seconds after the payment was sent, no pause starts, and a `money:unconfirmed` event has fired

#### Scenario: Under try
- **WHEN** the first command is `try pay $ev.amount avatar $ev.party.Avatar` and the grid refuses the payment
- **THEN** the instant message goes out and the action has succeeded

#### Scenario: Two payments in one action
- **WHEN** the handler `split` has the commands `pay 30 avatar "Rig Owner"` and `pay 20 avatar "Rig Alt"`
- **THEN** the second payment is sent when the first has been answered, and neither waits for the other's turn

### Requirement: A value among a list's values
`LEFT contains RIGHT`, with a list of values as LEFT, an event's or a parameter or a global that is a list or a set, SHALL hold when one of the list's values equals RIGHT, and `LEFT not contains RIGHT` when none does. RIGHT SHALL be written out and read as the type of the list's values, or be a value of that type. `starts` and `ends` SHALL NOT take a list, and a RIGHT of another type SHALL be refused by `enable`.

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

#### Scenario: A set of the handler's own on the left
- **WHEN** `help` for `im` has the parameter `words` of the type `set<string>`, which holds `help` and `hello`, and the test `$params.words contains $ev.text`
- **THEN** the test holds for the message `help` and not for `hi`, as `$ev.text in $params.words` does

### Requirement: Answering a dialog
`dialog answer DIALOG LABEL [INDEX]` in an action SHALL answer the dialog DIALOG stands for as the `dialog answer` command of `script-dialogs` does for the dialog of that number, with what "Whose commands an action's are" says. DIALOG SHALL be a value of the type `Dialog` (see `bot-events`, "The dialog as a value"). A written word in its place and any other number of arguments SHALL be answered with an error when the action is set.

#### Scenario: A seat that asks
- **WHEN** the parameter `trusted` of the type `set<Avatar>` holds Jane Doe, the handler `seat` for `dialog:buttons` has the tests `$ev.object.owner in $params.trusted` and `$ev.buttons contains Yes` and the action `dialog answer $ev Yes`, and a bench of Jane Doe sends the avatar a menu with `Yes` and `No`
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
- **WHEN** the handler `strangers` for `dialog` has the test `$ev.object.owner not in $params.trusted` and the action `dialog ignore $ev`, and an object of John Roe, who is not in `trusted`, sends the avatar a menu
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

### Requirement: Movement in an action
`tp`, `sit`, `stand` and `home` in an action SHALL be carried out as the commands of those names in `avatar-commands` are, with what "Whose commands an action's are" says, and SHALL be answered as those are: `tp` when the avatar has arrived or the teleport has failed, and `sit` on an object when the simulator has confirmed or refused the sit. `stand` and `home` SHALL take no argument, and one written with an argument SHALL be answered with an error when the action is set.

#### Scenario: Come when called
- **WHEN** the parameter `trusted` holds Jane Doe, the handler `club` for `im:avatar` has the tests `$ev.sender in $params.trusted` and `$ev.text == "go club"` and the commands `tp 128 128 25 Club` and `im $ev.sender "I am there"`, and Jane Doe sends the avatar `go club`
- **THEN** the avatar is teleported to 128, 128, 25 in `Club`, and Jane Doe receives `I am there` after it has arrived and not before

#### Scenario: A teleport that fails
- **WHEN** the grid has no region `Club` and `club` fires
- **THEN** the `tp` is refused saying that the region was not found, no instant message goes out, the action has failed, and the operator log names `club` and the reason

#### Scenario: Back to its place
- **WHEN** the handler `back` for `im:avatar` has the tests `$ev.sender in $params.trusted` and `$ev.text == "go home"` and the action `home`, and Jane Doe sends the avatar `go home`
- **THEN** the bot holds its last placement again and takes the avatar there

#### Scenario: Stand up
- **WHEN** a handler has the action `stand` and fires while the avatar is seated on a bench
- **THEN** the avatar stands, and the action has succeeded

#### Scenario: Held back by RLV
- **WHEN** a collar holds `tploc` and `club` fires
- **THEN** the avatar stays where it is, and the operator log names `club`, `tploc` and the collar

#### Scenario: An argument for stand
- **WHEN** `handler x action stand now` or `handler x action home Target` is run
- **THEN** the command is answered with an error saying that the command takes no argument

### Requirement: The place of an action's teleport
`tp` in an action SHALL name its place in one of three forms, picked by the first argument. `tp LOCATION`: one `$` value of the type `Location`, the region and the position, with nothing after it. `tp POSITION [REGION...]`: a `$` value of the type `Vector` as the position, then the region. `tp X Y [Z] [REGION...]`: X and Y each written out, as the `tp` command reads them, or a `$` value of the type `float`; the third argument SHALL be Z when it is a number written out or a `$` value of the type `float`, and SHALL start the region's name otherwise. The region SHALL be the words after the position, each written out or a `$` value of the type `string`, joined with single spaces; without one the avatar stays in the region it is in. A coordinate written out in the third form, with X written out, SHALL be checked when the action is set. `enable` SHALL refuse a `tp` whose values make none of the three forms, naming the value, its type and the type asked for there. A firing SHALL give the `tp` command the numbers as the values have them, and the command SHALL answer for them as it does for the same numbers written out. A firing that comes to a `tp` while a teleport is under way SHALL wait until that teleport has arrived or failed, and SHALL then read the place and hand the `tp` to the command.

#### Scenario: A region from a parameter
- **WHEN** `club` has the parameter `place` of the type `string` with the value `Blue Lagoon` and the action `tp 128 128 25 $params.place`
- **THEN** a firing teleports the avatar to 128, 128, 25 in `Blue Lagoon`

#### Scenario: Without a height
- **WHEN** the action is `tp 128 128 $params.place` and the avatar is at height 31
- **THEN** a firing teleports the avatar to 128, 128, 31 in `Blue Lagoon`

#### Scenario: A region that reads like a number
- **WHEN** the parameter `place` has the value `25` and the action is `tp 128 128 $params.place`
- **THEN** the teleport goes to the region named `25` at the avatar's height, and not to the height 25 in the region it is in

#### Scenario: Inside the region
- **WHEN** a handler has the action `tp 100 120` and fires while the avatar is in `Target`
- **THEN** the avatar is at 100, 120 in `Target`, at the height it had

#### Scenario: A value for a coordinate
- **WHEN** `club` has the parameters `x` and `y` of the type `float` with the values `100` and `120.5`, and the action `tp $params.x $params.y 25 Club`
- **THEN** `handler club enable` succeeds, and a firing teleports the avatar to 100, 120.5, 25 in `Club`

#### Scenario: Not a number
- **WHEN** `handler club action tp north 128` or `handler club action tp 128` is run
- **THEN** the command is answered with the error the `tp` command gives for those coordinates

#### Scenario: A value that is no text
- **WHEN** the parameter `place` has the type `int`, the action is `tp 128 128 25 $params.place`, and `handler club enable` is run
- **THEN** the command is answered with an error naming `int` and `string`, and for the action `tp 128 128 $params.place` with one naming `int`, `float` and `string`

#### Scenario: The held location
- **WHEN** `keep` for `placement` has the test `$ev.mode == manual` and the action `tp $ev.location`, the bot holds 128, 128, 25 in `Home`, and the operator's `tp` to `Target` makes the mode `manual`
- **THEN** `keep` teleports the avatar to 128, 128, 25 in `Home` once the operator's teleport has arrived in `Target`

#### Scenario: Back where it was
- **WHEN** `back` for `state` has the tests `$ev.old.region == Target` and `$ev.state.region != Target` and the action `tp $ev.old.position $ev.old.region`, the avatar stands at 100, 120, 25 in `Target`, and a script teleports it to `Home`
- **THEN** `back` teleports the avatar to 100, 120, 25 in `Target`, and does not act on the event of that teleport, whose `state.region` is `Target`

#### Scenario: A position in the region it is in
- **WHEN** `step` for `state` has the tests `$ev.state.sitting == none` and `$ev.old.sitting == ground` and the action `tp $ev.old.position`, and the avatar is in `Target`
- **THEN** a firing teleports the avatar inside `Target` to the position it had on the ground

#### Scenario: A position and a written region
- **WHEN** a handler for `state` has the action `tp $ev.old.position Blue Lagoon`
- **THEN** a firing teleports the avatar to the old position in `Blue Lagoon`, at the height of that position and not at the avatar's

#### Scenario: A height from a value
- **WHEN** `club` has the parameter `floor` of the type `float` with the value `250` and the action `tp 128 128 $params.floor Club`
- **THEN** a firing teleports the avatar to 128, 128, 250 in `Club`, and not to a region named `250`

#### Scenario: A value after the coordinates picks by its type
- **WHEN** `club` has the parameter `place` and the action `tp 128 128 $params.place`
- **THEN** with `place` of the type `float` and the value `25` a firing teleports to the height 25 in the region the avatar is in, and with `place` of the type `string` and the value `25` to the region named `25` at the avatar's height

#### Scenario: A teleport under way
- **WHEN** a handler for `im:avatar` has the action `tp 100 120 25 Target`, and Jane Doe's message comes while the operator's `tp` to `Home` is under way
- **THEN** no teleport is asked for until the avatar has arrived in `Home` or the teleport has failed, and then the handler's `tp` is, and the firing writes no line while it waits

#### Scenario: Something after a location
- **WHEN** a handler for `placement` has the action `tp $ev.location Home` and is enabled
- **THEN** `enable` is answered with an error saying that a `Location` is the whole place and nothing follows `$ev.location`

#### Scenario: One coordinate
- **WHEN** `club` has the parameter `x` of the type `float` and the action `tp $params.x`, and `handler club enable` is run
- **THEN** the command is answered with the error the `tp` command gives when Y is missing

#### Scenario: Not a place
- **WHEN** a handler for `im:avatar` has the action `tp $ev.sender` or `tp $ev.text 128`, and is enabled
- **THEN** `enable` is answered with an error naming the value, its type, and `Location`, `Vector` and `float` as what a place starts with

#### Scenario: A whole number as a coordinate
- **WHEN** `club` has the parameter `x` of the type `int` and the action `tp $params.x 128 25`, and `handler club enable` is run
- **THEN** the command is answered with an error naming `int` and `float`

#### Scenario: A word after a value
- **WHEN** `handler club action tp $params.x north` is run and `x` has the type `float`
- **THEN** the action is set, and `handler club enable` is answered with the error the `tp` command gives for `north` as Y

#### Scenario: Nowhere to go
- **WHEN** a handler for `placement` has the action `tp $ev.location` and an event arrives while no location is held, or a handler for `state` has the action `tp $ev.old.position` and the event is that of a login
- **THEN** the firing is given up, no teleport is asked for, and the operator log names the handler and the value

#### Scenario: A coordinate the command refuses
- **WHEN** a handler for `state` has the action `tp $ev.old.position` and the old position is 3 metres below the ground, at a height of -3
- **THEN** the `tp` is refused with the error the `tp` command gives for that height, the action has failed, and the operator log names the handler and the reason

#### Scenario: A handler for a movement
- **WHEN** a handler for `moved:tp` has the action `tp $ev.to` and is enabled
- **THEN** `enable` is answered with the error "Commands an action may use" gives a `tp` in a handler for `moved`

### Requirement: The seat of an action's sit
`sit OBJECT` in an action SHALL take a UUID written out or a value that is an `Object`, and `sit ground` the word written out. Any other written word SHALL be answered with an error when the action is set, a value of another type SHALL be refused by `enable`, and an `Object` that has no UUID SHALL give the firing up as an absent value does (see "An absent value in a firing").

#### Scenario: A seat written out
- **WHEN** a handler for `region:entered` has the test `$ev.region == Home` and the action `sit ` followed by the UUID of a sofa, and the operator teleports the avatar to `Home`
- **THEN** the avatar sits on the sofa

#### Scenario: The object that asked
- **WHEN** the handler `seat` for `im:object` has the tests `$ev.sender.owner in $params.trusted` and `$ev.text == "sit on me"` and the action `sit $ev.sender`, and a bench of Jane Doe sends the avatar that instant message
- **THEN** the avatar sits on the bench

#### Scenario: On the ground
- **WHEN** a handler has the action `sit ground` and fires while the avatar stands
- **THEN** the avatar sits on the ground

#### Scenario: A UUID as a value
- **WHEN** a handler for `sit:seated` has the action `sit $ev.object` and is enabled
- **THEN** `enable` is answered with an error naming `uuid` and `Object`

#### Scenario: An object that does not say which it is
- **WHEN** `seat` fires for an instant message that does not give its object's UUID
- **THEN** nothing is sent, and the operator log names `seat` and `$ev.sender`

#### Scenario: A name written out
- **WHEN** `handler seat action sit sofa` is run
- **THEN** the command is answered with an error saying that a seat is a UUID or `ground`

#### Scenario: A sit the simulator refuses
- **WHEN** `seat` fires and the bench has no room
- **THEN** the `sit` is refused with the simulator's reason within 15 seconds, and the action has failed

### Requirement: Events of an action's movement
While a `tp`, a `tplm` or a `sit` of an action, or its `accept` of a teleport offer, is being carried out, from its start until it is answered, the `teleport`, `region` and `sit` events that fire SHALL be handed to no handler of this capability, the event of the command's outcome among them. Nor SHALL the next `sit:stood` event of an avatar that was seated when such a command, or a `stand` of an action, began. A handler of `bot-handlers` SHALL be handed them all.

#### Scenario: Its own arrival
- **WHEN** the handler `hop` for `region:entered` has the action `tp 128 128 25 Club`, and the operator teleports the avatar to `Home`
- **THEN** `hop` acts once: the avatar goes on to `Club`, and the `region:left` and `region:entered` events of that teleport are handed to no scripted handler

#### Scenario: Another handler's arrival
- **WHEN** `club` teleports the avatar to `Club`, and `log` is for `region:entered` with the action `im "Rig Owner" $ev.region`
- **THEN** Rig Owner receives nothing for that arrival

#### Scenario: On arrival, sit
- **WHEN** a handler for `region:entered` has the action `sit ` followed by a sofa's UUID, the operator teleports the avatar to `Home`, and `seated` is for `sit:seated`
- **THEN** the avatar sits on the sofa, and `seated` is not handed the `sit:seated` event of that sit

#### Scenario: Taken off its seat
- **WHEN** the avatar is seated on a bench, `club` teleports it to `Club`, and `stood` is for `sit:stood`
- **THEN** `stood` is not handed the `sit:stood` event of that teleport, whether it fires before the arrival or after it

#### Scenario: A stand of an action
- **WHEN** a handler acts with `stand` while the avatar is seated, and `stood` is for `sit:stood` with the action `sit ` followed by the bench's UUID
- **THEN** `stood` is not handed that `sit:stood` event, and the avatar stays standing

#### Scenario: The operator's stand afterwards
- **WHEN** the avatar is then seated again and `rslbot ctl stand` is run
- **THEN** `stood` is handed the `sit:stood` event and seats the avatar again

#### Scenario: A teleport that fails
- **WHEN** `club` gives `tp 128 128 25 Nowhere` and the grid reports that the teleport failed, and `failed` is for `teleport:failed`
- **THEN** `failed` is not handed the event, and the operator log has the line of `club` with the reason

#### Scenario: Other events go on
- **WHEN** the simulator announces a restart while a `tp` of an action is under way, and `warn` is for `alert`
- **THEN** `warn` is handed the `alert` event

#### Scenario: The handler that holds the placement
- **WHEN** the bot holds a seat, and a handler's `tp` takes the avatar away
- **THEN** the handler that holds the placement is handed the `moved:tp` event and what follows it, and goes to manual mode

#### Scenario: After home
- **WHEN** a handler acts with `home`, the bot teleports the avatar to the held location, and `log` is for `region:entered`
- **THEN** `log` is handed the `region:entered` event of that arrival, which the handler that holds the placement brought about

#### Scenario: By a landmark
- **WHEN** a handler teleports the avatar with `tplm Landmarks/Club`, and `log` is for `region:entered` with the action `im "Rig Owner" $ev.region`
- **THEN** Rig Owner receives nothing for that arrival

#### Scenario: A teleport that was asked for
- **WHEN** a handler acts with `requesttp "Jane Doe"`, Jane Doe sends her offer a minute later and the bot follows it
- **THEN** `log` is handed the `region:entered` event of that arrival, since the `requesttp` was answered when it was sent

### Requirement: Filter expressions
An expression SHALL be tests joined with `and` and `or`, with `(` and `)` around a part of it and `not` before a test or a bracket (see "Not in an expression"), each a word of its own. `&&` SHALL be read as `and` and `||` as `or`, and `and` SHALL bind before `or`. A test in an expression SHALL be written as one that `filter add` takes. An expression that does not read so SHALL be answered with an error when it is added, naming the word it stopped at, and SHALL change nothing.

#### Scenario: This object or its owner
- **WHEN** `handler scripts filter expression $ev.sender in $params.balls or $ev.sender.person in $params.trusted` is run
- **THEN** the filter has one entry, which holds for a request from an object in `balls` and for one from an object whose owner is in `trusted`

#### Scenario: And before or
- **WHEN** the expression is `$ev.fee == 0 and $ev.sender in $params.trusted or $ev.group in $params.clubs`
- **THEN** it holds for an invitation into a group in `clubs` that costs L$250, and with brackets around `$ev.sender in $params.trusted or $ev.group in $params.clubs` it does not

#### Scenario: The other spelling
- **WHEN** `handler scripts filter expression $ev.sender in $params.balls || $ev.sender.person in $params.trusted` is run
- **THEN** the entry is the one the words `or` would give

#### Scenario: A word that is a value
- **WHEN** the expression is `$ev.text == or or $ev.text == and`
- **THEN** it holds for the message `or` and for the message `and`, since the word after an operator is the test's right side

#### Scenario: A bracket that is not closed
- **WHEN** `handler scripts filter expression ( $ev.sender in $params.balls or $ev.sender.person in $params.trusted` is run
- **THEN** the command is answered with an error saying that a `)` is missing, and the filter is unchanged

#### Scenario: Two tests with nothing between
- **WHEN** `handler scripts filter expression $ev.sender in $params.balls $ev.sender.person in $params.trusted` is run
- **THEN** the command is answered with an error naming `$ev.sender.person` and saying that `and` or `or` is expected

#### Scenario: A bracket inside a word
- **WHEN** `handler scripts filter expression ($ev.sender in $params.balls)` is run
- **THEN** the command is answered with an error naming `($ev.sender` and saying that a bracket is a word of its own

#### Scenario: Nothing in the brackets
- **WHEN** `handler scripts filter expression ( )` or `handler scripts filter expression` is run
- **THEN** the command is answered with an error saying that a test is expected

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

### Requirement: When an expression holds
`A and B` SHALL hold when both parts hold, and `A or B` when at least one does. A test that does not hold for the reason "A test on an absent value" or "A membership test that cannot be decided" gives SHALL not hold in an expression either, and SHALL be not decided there (see "The three outcomes of a test"): neither it nor `not` over it holds, so that an expression holds only where it would hold whichever way that test had come out. Nothing SHALL be written to the operator log for an event an expression turns away.

#### Scenario: The other branch
- **WHEN** the expression is `$ev.sender in $params.balls or $ev.sender.person in $params.trusted` and an object in `balls` that a group owns asks for permissions
- **THEN** the expression holds, though `$ev.sender.person` is absent

#### Scenario: Absent on every branch
- **WHEN** the expression is `$ev.sender.person in $params.trusted or $ev.sender.person not in $params.banned` and an object that a group owns asks for permissions
- **THEN** the expression does not hold

#### Scenario: A list the bot does not know
- **WHEN** the expression is `$ev.group in $groups.quick() or $ev.group in $params.clubs`, the grid has not listed the avatar's groups yet, and an invitation arrives into a group that the parameter `clubs` holds
- **THEN** the expression holds

#### Scenario: No not
- **WHEN** the expression has no `not`, as `$ev.sender.person in $params.banned and $ev.kind == anim` has none, and a script in an object that a group owns asks for permissions
- **THEN** the first test, which is not decided, is as one that does not hold: the expression does not hold, whatever the script asks for

#### Scenario: Not over an absent value
- **WHEN** the expression is `not ( $ev.sender.person in $params.banned )` and an object that a group owns asks for permissions
- **THEN** the expression does not hold, as the test `$ev.sender.person not in $params.banned` does not

### Requirement: Null tests
`LEFT is null` SHALL hold when LEFT is absent, and `LEFT is not null` when it has a value (see `bot-events`, "Absent values"): `null` SHALL be how an absent value is written, and SHALL be written after `is` and `is not` only. LEFT SHALL be a value of any type. A list that holds nothing and a text that is empty SHALL NOT be null.

#### Scenario: No avatar behind it
- **WHEN** a handler for `request:script` has the test `$ev.sender.person is null`
- **THEN** the test holds for a script in an object that a group owns and for one whose owner the grid has not confirmed, and does not hold for an object Jane Doe owns

#### Scenario: A name the bot knows
- **WHEN** `greet` for `im:avatar` has the test `$ev.sender.display_name.quick() is not null` and the action `im $ev.sender $ev.sender.display_name`
- **THEN** `greet` acts on the message of an avatar whose display name the bot knows, and for one it does not know the test does not hold and no firing is given up

#### Scenario: A field of an absent value
- **WHEN** a handler for `im` has the test `$ev.sender.owner.uuid is null` and Jane Doe sends the avatar an instant message
- **THEN** the test holds, since an avatar has no `owner`

#### Scenario: An empty list is not null
- **WHEN** a handler for `dialog` has the test `$ev.buttons is not null`
- **THEN** the test holds for a text box, whose `buttons` holds nothing

#### Scenario: An empty text is not null
- **WHEN** a handler for `dialog_closed:answered` has the test `$ev.answer is not null` and a text box is answered with the empty text
- **THEN** the test holds, and for an ignored dialog, which has no `answer`, a handler for `dialog_closed` with that test does not act

#### Scenario: In an expression
- **WHEN** a handler for `request:inventory` has the expression `$ev.sender.person is null or $ev.sender.person not in $params.banned`
- **THEN** it holds for an offer from a group's object and for one from Jane Doe, who is not in `banned`, and not for one from John Roe, who is

#### Scenario: Null after another operator
- **WHEN** a handler for `im` has the test `$ev.sender.owner == null` and is enabled
- **THEN** `enable` is answered with an error saying that an absent value is tested with `is null`

#### Scenario: Null after a lookup
- **WHEN** a handler for `im:avatar` has the test `$ev.sender.display_name is null`
- **THEN** the test waits for the lookup of the name, holds when the lookup fails, and does not hold when the grid gives a name

### Requirement: Type tests
`LEFT is TYPE` SHALL hold when LEFT has a value that is a TYPE, and `LEFT is not TYPE` when it has a value that is none. TYPE SHALL be written out and be `Avatar`, `Object`, `System` or `Group`. Neither SHALL hold for an absent value. `enable` SHALL refuse a TYPE that LEFT can never be: one that is neither LEFT's type nor a member of the union LEFT is or was narrowed from.

#### Scenario: Which sort of sender
- **WHEN** a handler for `im` has the test `$ev.sender is Avatar`
- **THEN** the test holds for Jane Doe's message, and holds neither for an object's nor for the grid's own

#### Scenario: Not that sort
- **WHEN** a handler for `im` has the test `$ev.sender is not Avatar`
- **THEN** the test holds for an object's message and for the grid's own, and not for Jane Doe's

#### Scenario: Who was paid
- **WHEN** a handler for `money:paid` has the test `$ev.party is Group`
- **THEN** the test holds for the fee of a group the avatar joined and not for a payment to Jane Doe

#### Scenario: The owner of an object
- **WHEN** a handler for `request:script` has the test `$ev.sender.owner is Group`
- **THEN** the test holds for a script in an object that a group owns and not for one in an object Jane Doe owns

#### Scenario: Neither for an absent value
- **WHEN** a handler for `request:script` has the test `$ev.sender.owner is not Avatar` and a script asks for permissions from an object whose owner the grid has not confirmed
- **THEN** the test does not hold, and `$ev.sender.owner is Avatar` does not hold either

#### Scenario: A type the value can never be
- **WHEN** a handler for `im` has the test `$ev.sender is Group` or the test `$ev.text is Avatar`, and is enabled
- **THEN** `enable` is answered with an error naming the type and what the value can be

#### Scenario: A value the event has narrowed
- **WHEN** a handler for `im:avatar` has the test `$ev.sender is Avatar` and is enabled
- **THEN** `enable` succeeds and the test holds for every message, and with `$ev.sender is Object` the test is accepted and holds for none

#### Scenario: No such type
- **WHEN** `handler greet filter add $ev.sender is Robot` or `handler greet filter add $ev.sender is avatar` is run
- **THEN** the command is answered with an error saying that `is` takes `null`, `empty` or one of `Avatar`, `Object`, `System` and `Group`

### Requirement: What a test with is may read
A test with `is` SHALL be checked by `enable` as "Enabling a handler" says of a test: LEFT SHALL be a field its handler's event has, and a list the bot keeps SHALL be no value there but before `is empty` and `is not empty` (see "Empty tests on a list the bot keeps"). A value that is never absent MAY be tested with `is null`. The word after `is` or `is not` SHALL NOT be a `$` value, and `not is` SHALL be answered with an error naming `is not`. `is` SHALL be for a filter only: a pause key and a command of an action that read an absent value SHALL give the firing up as before.

#### Scenario: No such field
- **WHEN** a handler for `im` has the test `$ev.sender.colour is null` and is enabled
- **THEN** `enable` is answered with an error naming `colour`

#### Scenario: A value that is always there
- **WHEN** a handler for `im` has the test `$ev.text is null` and is enabled
- **THEN** `enable` succeeds, and the test holds for no message

#### Scenario: A list the bot keeps
- **WHEN** `handler greet filter add $friends is not null` is run
- **THEN** the command is answered with an error naming `$friends` and `is empty`, the one test with `is` such a list takes

#### Scenario: The bot's own avatar
- **WHEN** a handler has the test `$me is not null`
- **THEN** the test holds once a login has succeeded and not before

#### Scenario: A value after is
- **WHEN** `handler greet filter add $ev.sender is $params.what` is run
- **THEN** the command is answered with an error saying that `is` takes `null`, `empty` or a type written out

#### Scenario: Not before is
- **WHEN** `handler greet filter add $ev.sender.owner not is null` is run
- **THEN** the command is answered with an error naming `is not null`

#### Scenario: In an expression of four words
- **WHEN** `handler greet filter expression $ev.sender is not Avatar and $ev.sender.owner is not null` is run
- **THEN** the filter has one entry of two tests, each read with its `is not`

#### Scenario: A pause key
- **WHEN** `greet` has the pause key `$ev.sender.person` and no test with `is`, and an object with no known owner sends the avatar an instant message
- **THEN** the firing is given up as "An absent value in a firing" says

#### Scenario: Not before is empty
- **WHEN** `handler menu filter add $ev.buttons not is empty` is run
- **THEN** the command is answered with an error naming `is not empty`

### Requirement: Teleports with others in an action
`tplm ITEM`, `requesttp AVATAR [WORD...]` and `sendtp AVATAR [WORD...]` in an action SHALL be carried out and answered as the commands of those names in `avatar-commands` are. AVATAR SHALL be one word, written out as `im` in an action takes its recipient, or a value that is an `Avatar`; the words after it, each written out or a `$` value of the type `string`, SHALL be the message, joined with single spaces. "The inventory in an action" says how ITEM is given.

#### Scenario: Bring me to you
- **WHEN** the handler `fetch` for `im:avatar` has the tests `$ev.sender in $params.trusted` and `$ev.text == "come here"` and the action `requesttp $ev.sender`, and Jane Doe, who is in `trusted`, sends the avatar `come here`
- **THEN** Jane Doe is asked for a teleport, and the bot follows the offer she then sends

#### Scenario: Come to me
- **WHEN** the handler `lift` has the test `$ev.text == "take me"` and the action `sendtp $ev.sender "This way"`
- **THEN** the avatar that sent the message is offered a teleport to the bot's avatar with the message `This way`

#### Scenario: By a landmark, and then a word
- **WHEN** the handler `club` has the commands `tplm Landmarks/Club` and `im $ev.sender "I am there"`
- **THEN** the instant message goes out when the avatar has arrived at the landmark's place, and not before

#### Scenario: A landmark that is not there
- **WHEN** the inventory has no `Landmarks/Club` and `club` fires
- **THEN** the `tplm` is refused, no instant message goes out, and the operator log names `club` and the reason

#### Scenario: Not an avatar
- **WHEN** a handler for `im` has the action `sendtp $ev.sender` and is enabled
- **THEN** `enable` is answered with an error naming `Sender` and `Avatar`

#### Scenario: A message from a value
- **WHEN** a handler has the parameter `note` of the type `string` with the value `please come` and the action `requesttp "Jane Doe" $params.note now`
- **THEN** Jane Doe is asked with the message `please come now`

### Requirement: Touch in an action
`touch OBJECT [--prim NAME] [--face N] [--at U,V]` in an action SHALL click an object, or the prim of it that `--prim` names, as the `touch` command of `avatar-commands` does. OBJECT SHALL be a UUID written out or a value that is an `Object`. `--prim`, `--face` and `--at`, with what each takes, SHALL be written out: a `$` value SHALL NOT be read as an option or as what one takes. A value of another type SHALL be refused by `enable`, and an `Object` that has no UUID SHALL give the firing up as an absent value does.

#### Scenario: The object that spoke
- **WHEN** the handler `press` for `chat` has the tests `$ev.sender is Object` and `$ev.text == "touch me"` and the action `touch $ev.sender.Object`, and a box nearby says `touch me`
- **THEN** the box is clicked once

#### Scenario: A face written out
- **WHEN** a handler has the action `touch ` followed by a door's UUID and `--face 2`
- **THEN** a firing clicks face 2 of the door

#### Scenario: A sender is no object
- **WHEN** a handler for `chat` has the action `touch $ev.sender` and is enabled
- **THEN** `enable` is answered with an error naming `Sender` and `Object`

#### Scenario: A value for an option
- **WHEN** `handler press action touch $ev.sender.Object --face $params.face` is run
- **THEN** the command is answered with an error saying that what `--face` takes is written out

#### Scenario: An object the bot has not learned of
- **WHEN** `press` fires for an object outside the scan distance
- **THEN** the `touch` is refused as the operator's is, and the operator log names `press` and the reason

#### Scenario: A prim written out
- **WHEN** the handler `skip` for `im:avatar` has the action `touch ${nearby.objects.by_name(Player)} --prim Next --face 3`, the avatar wears the HUD `Player` with a child prim `Next`, and Jane Doe sends the avatar a message
- **THEN** a firing clicks face 3 of `Next`

#### Scenario: A value for the prim
- **WHEN** `handler skip action touch ${nearby.objects.by_name(Player)} --prim $ev.text` is run
- **THEN** the command is answered with an error saying that what `--prim` takes is written out

#### Scenario: A prim name that is refused when the action is set
- **WHEN** `handler skip action touch <uuid> --prim A --prim B` is run
- **THEN** the command is answered with the error the `touch` command gives for `--prim` given twice

#### Scenario: A prim name that matches two prims
- **WHEN** `skip` fires with the action `touch <item uuid> --prim Object` and the HUD has two child prims named `Object`
- **THEN** the `touch` is refused as the operator's is, nothing is sent, and the operator log names `skip` and the reason

### Requirement: Offers in an action
`addfriend AVATAR [WORD...]` and `group invite GROUP AVATAR` in an action SHALL be carried out as the commands of those names in `friend-list` and `groups` are. GROUP SHALL be given as `group chat` in an action takes its group, and AVATAR and the words of a message as "Teleports with others in an action" says. `group chat` and `group invite` SHALL be the only forms of `group` an action uses.

#### Scenario: An invitation for who asks
- **WHEN** the handler `join` for `im:avatar` has the test `$ev.text == "invite me"` and the action `group invite Builders $ev.sender`, and Jane Doe sends the avatar `invite me`
- **THEN** Jane Doe is invited into `Builders`

#### Scenario: A group the avatar may not invite into
- **WHEN** the avatar has no right to invite into `Builders` and `join` fires
- **THEN** nothing is sent, the action has failed, and the operator log names `join` and the reason

#### Scenario: Friendship for a payer
- **WHEN** a handler for `money:received` has the test `$ev.amount >= 1000` and the action `addfriend $ev.party.Avatar "Thank you"`
- **THEN** an avatar that pays L$1000 is offered friendship with the text `Thank you`

#### Scenario: Joining is not for an action
- **WHEN** `handler club action group join 01234567-9abc-defe-dcba-987654321000` or `handler club action group activate Builders` is run
- **THEN** the command is answered with an error naming the form and the commands an action may use

### Requirement: The inventory in an action
`attach ITEM [BODY PART...]`, `wear ITEM`, `detach WHAT...`, `anim play ITEM`, `anim stop ITEM` and `sound ITEM` in an action SHALL be carried out and answered as the commands of those names in `avatar-outfit` and `animation-sound` are. ITEM SHALL be one word written out, a UUID or a path, or a `$` value of the type `uuid` or `Item`; a `string` SHALL NOT be read as a path. A body part, and a WHAT that is no item, SHALL be written out. An `Item` that has no UUID SHALL give the firing up.

#### Scenario: Back on
- **WHEN** the handler `keep` for `attachment:detached` has the test `$ev.point == 2` and the action `attach $ev.item`, and the item on point 2 comes off
- **THEN** the item is attached again, to the point the inventory records for it

#### Scenario: A dance on request
- **WHEN** a handler has the test `$ev.text == dance` and the action `anim play Animations/Dance`, and another the test `$ev.text == stop` and the action `anim stop Animations/Dance`
- **THEN** the animation starts for the first message and stops for the second

#### Scenario: A sound for a payment
- **WHEN** a handler for `money:received` has the action `sound Sounds/Coin`
- **THEN** the sound plays once for each payment the avatar receives

#### Scenario: A body part written out
- **WHEN** a handler has the action `attach Objects/Collar neck` and another the action `detach left hand`
- **THEN** the first attaches the collar to the neck, and the second takes off what is on the left hand

#### Scenario: What was just given
- **WHEN** a handler for `request:inventory` has the test `$ev.sender in $params.trusted` and the commands `accept $ev` and `try wear $ev.item`, and Jane Doe gives the avatar an object
- **THEN** the offer is accepted and the object is attached, and for an offer that does not say which item it is the `wear` gives the firing up after the offer was accepted

#### Scenario: A text is no path
- **WHEN** a handler for `im` has the action `wear $ev.text` and is enabled
- **THEN** `enable` is answered with an error naming `string` and `uuid`

#### Scenario: Held back by RLV
- **WHEN** a collar holds `detach` on itself and `keep` or any handler acts with `detach` and the collar's item
- **THEN** the collar stays on, and the operator log names the handler and the restriction

#### Scenario: Not found
- **WHEN** a handler acts with `wear Clothing/Hat` and the inventory has no such item
- **THEN** the command is refused as the operator's is, and the action has failed

### Requirement: Events of an action's attachments
While an `attach`, a `wear` or a `detach` of an action is being carried out, from its start until it is answered, the `attachment` events that fire SHALL be handed to no handler of this capability, the event of the command's outcome among them. A handler of `bot-handlers` SHALL be handed them all.

#### Scenario: Its own attachment
- **WHEN** `keep` attaches an item again, and `worn` is for `attachment:attached` with the action `im "Rig Owner" attached`
- **THEN** Rig Owner receives nothing for that attachment

#### Scenario: The operator's attachment
- **WHEN** `rslbot ctl attach Objects/Collar` is then run
- **THEN** `worn` is handed the `attachment:attached` event, and Rig Owner receives `attached`

#### Scenario: Two handlers that undo each other
- **WHEN** `keep` attaches whatever comes off, and `strip` is for `attachment:attached` with the action `detach $ev.item`, and the operator takes an item off
- **THEN** `keep` attaches it once and `strip` is not handed that attachment, so the item stays on

#### Scenario: An animation holds nothing back
- **WHEN** an `anim play` of an action is being carried out and the operator attaches an item
- **THEN** `worn` is handed the `attachment:attached` event

### Requirement: Sleep in an action
An action SHALL use `sleep DURATION` (see `command-timing`), with DURATION written out or a value of the type `duration`. A written duration that does not read SHALL be refused when the action is set, and a value of another type by `enable`. `spawn` in front of a `sleep` SHALL be refused when the action is set. `try` in front of a `sleep` SHALL be accepted and change nothing.

#### Scenario: A moment before the answer
- **WHEN** `greet` has the action of the two commands `sleep 3s` and `im $ev.sender hello`, and Jane Doe sends the avatar a message
- **THEN** Jane Doe receives `hello` three seconds or more after her message arrived

#### Scenario: A duration as a value
- **WHEN** `greet` has the parameter `delay` of the type `duration` with the value `10s`, and its action starts with `sleep $params.delay`
- **THEN** `handler greet enable` succeeds, a firing sleeps ten seconds, and after `handler greet param delay set 1m` the next firing sleeps a minute

#### Scenario: Not a duration
- **WHEN** `handler greet action sleep soon` is run
- **THEN** the command is answered with an error that gives the form of a duration

#### Scenario: A value of another type
- **WHEN** the handler `greet` for `im:avatar` has the action `sleep $ev.text` and `handler greet enable` is run
- **THEN** the command is answered with an error naming `string` and `duration`

#### Scenario: A sleep that is spawned
- **WHEN** `handler greet action spawn sleep 5s` is run
- **THEN** the command is answered with an error saying that a `sleep` is not spawned

### Requirement: A sleeping firing
While a firing sleeps, its handler SHALL carry out no other: further firings SHALL wait their turn as behind any command. A `sleep` SHALL go on over a lost session and a login, and the command after it SHALL be carried out or refused as it is at that moment. A `sleep` SHALL write no line to the operator log, and SHALL neither start nor lengthen a pause.

#### Scenario: Firings wait behind a sleep
- **WHEN** `greet` has no pause and the action `sleep 10s` and `im $ev.sender hello`, and Jane Doe and John Roe send a message in the same second, Jane Doe first
- **THEN** Jane Doe receives `hello` ten seconds later and John Roe twenty seconds later

#### Scenario: Kicked in a sleep
- **WHEN** a firing of `greet` is in its `sleep 10s`, the avatar is kicked, and the bot is not in a region when the sleep ends
- **THEN** the `im` is refused as the control socket refuses it between logins, the action has failed, and no pause starts

#### Scenario: Other handlers go on
- **WHEN** a firing of `greet` sleeps and an event fires that the handler `log` is for
- **THEN** `log` acts on it without waiting for `greet`

### Requirement: Spawn in an action
A command of an action marked with `spawn` SHALL be carried out as the same command without the mark, and the action SHALL NOT wait for an answer that does not come at once: it SHALL go on with its next command, or end as one that was carried out to its end. An answer that comes at once SHALL count as it does without `spawn`: a refusal ends the action unless the command is marked with `try`.

#### Scenario: Not waited for
- **WHEN** `radio` has the action `spawn attach "Bot gear/Radio"` and `im "Rig Owner" "putting it on"`, and fires
- **THEN** Rig Owner receives `putting it on` before the Radio shows on the avatar

#### Scenario: Refused at once
- **WHEN** a collar holds `tploc` and the same action is carried out
- **THEN** the operator log names `club`, the `tp` and `tploc`, Rig Owner receives nothing, and the action has failed

#### Scenario: Refused at once under try
- **WHEN** a collar holds `tploc` and the first command of the action is `try spawn tp 128 128 25 Club`
- **THEN** Rig Owner receives `leaving`, and the action has succeeded

#### Scenario: A command that waits for nothing
- **WHEN** an action has the command `spawn say hello`
- **THEN** it is carried out, answered and logged as `say hello` is

### Requirement: Commands after a spawned teleport
A command of an action after a spawned teleport SHALL be carried out while the avatar travels, and refused as it is then: one that talks to the grid, an instant message or a line of chat among them, SHALL be refused as between logins until the avatar has arrived.

#### Scenario: Talking while the avatar travels
- **WHEN** `club` has the action `spawn tp 128 128 25 Club` and `im "Rig Owner" leaving`, and fires
- **THEN** the `im` is refused as the control socket refuses it between logins, and the action has failed

### Requirement: A spawned command that ends later
A spawned command of an action that is refused after the action has gone on SHALL NOT end the action or change whether it succeeded. The operator log SHALL then have the line that "Handlers appear in the operator log" gives a refused command of an action. The command SHALL go on to its end when its handler is disabled meanwhile, and whether or not the handler has begun another firing.

#### Scenario: A teleport that fails later
- **WHEN** `club` has the action `spawn tp 128 128 25 Nowhere`, and the grid reports that the teleport failed
- **THEN** the action has succeeded and its pause has started, and the operator log has a line with `club`, the `tp` and the grid's reason

#### Scenario: Disabled meanwhile
- **WHEN** `handler club disable` is run while a spawned `tp` of `club` is under way
- **THEN** the avatar arrives all the same

#### Scenario: The next firing
- **WHEN** a spawned `tp` of `club` is under way, its action has ended, and another event of `club` has waited its turn
- **THEN** `club` begins that firing without waiting for the teleport to end

### Requirement: Events of a spawned command
A spawned command SHALL hold back from the handlers of this capability the events the same command holds back when it is waited for (see "Events of an action's movement" and "Events of an action's attachments"), from its start until it has ended, however far its action has got by then.

#### Scenario: The arrival of a spawned teleport
- **WHEN** `club` teleports the avatar with `spawn tp 128 128 25 Club`, its action has ended, and `log` is for `region:entered` with the action `im "Rig Owner" $ev.region`
- **THEN** Rig Owner receives nothing for that arrival, and receives `Target` when the operator then runs `rslbot ctl tp 128 128 25 Target`

#### Scenario: Taken off its seat
- **WHEN** the avatar is seated on a bench, `club` gives `spawn tp 128 128 25 Club`, and `stood` is for `sit:stood`
- **THEN** `stood` is not handed the `sit:stood` event of that teleport

#### Scenario: A spawned attach
- **WHEN** a handler gives `spawn attach $ev.item`, its action has ended, and `worn` is for `attachment:attached`
- **THEN** `worn` is not handed the event of that item showing on the avatar

### Requirement: Methods of a lazy value
A lazy field of a path SHALL take one of four methods, written with `()` after the field. `quick()` SHALL give the value when the field is ready and an absent value otherwise, and SHALL never wait. `get()` SHALL look the value up first where the field is not ready, and give an absent value when the lookup fails. `must()` SHALL do as `get()` and end the firing where it cannot give the value (see "A lookup that fails"). `ready()` SHALL give a `bool`, true exactly where the field is ready.

#### Scenario: As it is
- **WHEN** `greet` for `im:avatar` has the test `$ev.sender.display_name.quick() != JD` and an avatar the bot has never looked up sends a message
- **THEN** the test does not hold at once, as a test on an absent value does not, and nothing is asked of the grid

#### Scenario: Waited for
- **WHEN** `greet` has the action `im "Rig Owner" $ev.sender.display_name.get()` and the grid answers `JD` a second after the message
- **THEN** Rig Owner receives `JD`

#### Scenario: Ready or not
- **WHEN** a handler has the test `$ev.sender.display_name.ready() == true`
- **THEN** the test holds for an avatar whose display name the bot has looked up before, does not hold for one it has not, and asks the grid nothing

#### Scenario: Ready is false after a failure
- **WHEN** the lookup of a display name has failed and a later command of the same action reads `$ev.sender.display_name.ready()`
- **THEN** the value is `false`

#### Scenario: A method in the middle of a path
- **WHEN** a handler for `im:object` reads `$ev.sender.owner.quick().name`
- **THEN** the owner is read as it is, without a lookup, and the name of an owner that is there is looked up

### Requirement: A lazy value ready with null
A `lazy<T?>` ready with null SHALL read as null with `quick()`, `get()` and `must()`, without a lookup, and `ready()` SHALL be true for it. `must()` SHALL end the firing only where the field is not ready and its lookup fails or there is none, and SHALL give null where the lookup gives null. A lookup that fails or runs out of time SHALL leave `ready()` false.

#### Scenario: Ready with null
- **WHEN** a handler for `im:object` has the tests `$ev.sender.person.ready() == true` and `$ev.sender.person is null`, and an object the grid says a group owns sends a message
- **THEN** both hold, and nothing is asked of the grid

#### Scenario: Must with null
- **WHEN** a handler for `request:script` has the test `$ev.sender.person.must() is null`
- **THEN** it holds for a script in a group's object, and the event is turned away where the request did not get the owner

### Requirement: Where a method may stand
`quick()`, `get()`, `must()` and `ready()` SHALL be written after a lazy field, after a list the bot keeps, after a lookup of `$grid.avatars`, of `$grid.groups` or of `$nearby.objects`, and after `into<Avatar>()`, `into<Group>()` and `into<Object>()`, and nowhere else, in a filter test, a pause key and a command of an action alike; `lower()` stands where "Text in lower case" says, `count()` where "The count of a list" and "The count of a list the bot keeps" say, `find()` and `find_quick()` where "Finding an element of a list" says, `scan()` where "The objects within a distance, as written" says, `by_name()`, `by_uuid()` and `lookup()` where "Writing the collections of the grid" and "The objects nearby, looked up" say, and `into<T>()` where "Casting a value" says. A name before `()` that is none of these SHALL be refused when the test or the command is added, and a method after a field that is not lazy, and a field after `ready()`, by `enable`. The value of `quick()`, `get()` and `must()` SHALL have the type of the lazy value's own.

#### Scenario: Not a lazy field
- **WHEN** a handler for `im` has the test `$ev.text.get() == hello` and is enabled
- **THEN** `enable` is answered with an error saying that `text` is no lazy field

#### Scenario: No such method
- **WHEN** `handler greet filter add $ev.sender.display_name.fetch() == JD` is run
- **THEN** the command is answered with an error naming `fetch` and the methods there are, `into<T>()`, `find()` and `find_quick()` among them

#### Scenario: After ready
- **WHEN** a handler has the test `$ev.sender.owner.ready().name == x` and is enabled
- **THEN** `enable` is answered with an error saying that `ready()` gives a `bool`

#### Scenario: Typed as the value
- **WHEN** `greet` for `im:object` has the action `im $ev.sender.owner.must() hello` and is enabled
- **THEN** `enable` is answered with an error naming `Avatar | Group` and `Avatar`, as for `$ev.sender.owner`

#### Scenario: After a lookup of the grid
- **WHEN** a handler has the test `${grid.avatars.by_name($ev.text).get()} in $friends` and is enabled
- **THEN** `enable` succeeds, and the left side is an `Avatar`

#### Scenario: After a lookup of a group
- **WHEN** a handler has the test `${grid.groups.by_name($ev.text).get()} in $groups` and is enabled
- **THEN** `enable` succeeds, and the left side is a `Group`

#### Scenario: After the placement of an object
- **WHEN** a handler for `im:object` has the test `$ev.sender.placement.quick() == hud` and is enabled
- **THEN** `enable` succeeds

#### Scenario: After a lookup of an object
- **WHEN** a handler has the test `${nearby.objects.by_name("Radio box").quick().distance} < 10` and is enabled
- **THEN** `enable` succeeds

### Requirement: A lazy value read without a method
A lazy field that is read without a method SHALL be read with `get()`: in a filter test, in a pause key, in a command of an action, and where a path goes on through it to a field of its value. `is null` SHALL so hold for a lazy field only when its lookup gave nothing, and a type test SHALL be decided on the value the lookup gave.

#### Scenario: In an action
- **WHEN** `greet` has the action `im $ev.sender $ev.sender.display_name` and the grid answers `JD` a second after the avatar's message
- **THEN** the avatar receives `JD`

#### Scenario: Through a lazy field
- **WHEN** a handler for `im:object` reads `$ev.sender.owner.name` of an object that does not say who owns it
- **THEN** the simulator is asked who owns the object, and then the grid for the owner's name

#### Scenario: A pause key
- **WHEN** a handler for `im:object` has the pause key `$ev.sender.person` and an object's message does not say who owns it
- **THEN** the pause is keyed by the owner the simulator names, and the firing is given up when the lookup fails

#### Scenario: A type after a lookup
- **WHEN** a handler for `im:object` has the test `$ev.sender.owner is Group`
- **THEN** the test waits for the owner where it is not ready, and holds when the simulator says that a group owns the object

### Requirement: A filter that waits
A filter SHALL wait for the lookups its tests need. Its entries SHALL be read in their order and the parts of an expression from left to right, and a test whose outcome cannot change whether the filter holds SHALL NOT be read, so that it makes no lookup.

#### Scenario: No lookup that is not needed
- **WHEN** a handler for `im:object` has the expression `$ev.sender in $params.boxes or $ev.sender.person in $params.trusted` and an object in `boxes` that does not say who owns it sends a message
- **THEN** the expression holds, and the simulator is not asked who owns the object

#### Scenario: An entry that already fails
- **WHEN** a handler has the tests `$ev.text == "!name"` and `$ev.sender.display_name != JD`, and an avatar the bot has never looked up sends `hello`
- **THEN** the event is turned away at once, and nothing is asked of the grid

### Requirement: Events behind a filter that waits
A handler's events SHALL be filtered in the order they arrived: one whose filter waits SHALL hold back the events of that handler after it, and SHALL hold back no other handler. An event the filter turns away after a wait SHALL be turned away as any other: it SHALL start no pause, count towards no rate limit and write no line to the operator log.

#### Scenario: In the order they arrived
- **WHEN** a handler's filter reads `$ev.sender.display_name`, an avatar the bot has never looked up sends a message, and Jane Doe, whose names the bot knows, sends one a second later
- **THEN** the handler acts on the first avatar's message before Jane Doe's, though Jane Doe's needs no lookup

#### Scenario: Another handler does not wait
- **WHEN** a second handler for `im:avatar` has no test on a lazy field
- **THEN** it acts on both messages as they arrive, while the first handler waits for its lookup

#### Scenario: Turned away after a wait
- **WHEN** the filter waits for a display name and the name the grid gives does not pass the test
- **THEN** the handler does not act, the event counts towards no rate limit, and the operator log has no line for it

### Requirement: A lookup that fails
When a lookup that `get()` or a lazy field read without a method made fails, the bot SHALL write a line to the operator log naming the handler, the value and the reason, and the value SHALL read as absent. When `must()` cannot give its value, in a command or a pause key the firing SHALL be given up as "An absent value in a firing" says, the commands before it done and those after it not carried out; in a filter the event SHALL be turned away, with a line in the operator log.

#### Scenario: A line for a failed lookup
- **WHEN** `greet` has the test `$ev.sender.display_name != JD` and the lookup of an avatar's display name is not answered within 5 seconds
- **THEN** the test does not hold, and the operator log has a line with `greet`, `$ev.sender.display_name` and the time limit

#### Scenario: Must in an action
- **WHEN** `greet` has the commands `say hello` and `im $ev.sender $ev.sender.display_name.must()`, and the lookup fails
- **THEN** the avatar has said `hello`, no instant message goes out, the action has failed, and `greet` stays enabled

#### Scenario: Must in a filter
- **WHEN** `greet` has the test `$ev.sender.display_name.must() != JD` and the lookup fails
- **THEN** the event is turned away, and the operator log has a line with `greet` and the value

#### Scenario: Quick writes nothing
- **WHEN** `greet` has the test `$ev.sender.display_name.quick() != JD` and the name is not ready
- **THEN** the test does not hold and the operator log has no line

### Requirement: An avatar compared by name
Where an `Avatar` is compared with an avatar written by name, on the right of `==` or `!=` or in a list that holds one by name, the `name` of the avatar on the left SHALL be read with `get()` when no element was equal by UUID. A list that holds avatars by UUID only SHALL make no lookup.

#### Scenario: A payer by name
- **WHEN** the parameter `trusted` holds `Jane Doe` by name, a handler for `money:received` has the test `$ev.party in $params.trusted`, and Jane Doe, whose names the bot has not looked up, pays the avatar
- **THEN** her name is looked up, and the test holds

#### Scenario: Equal to a written name
- **WHEN** a handler for `friend:online` has the test `$ev.avatar == jane.doe` and Jane Doe, whose name the event does not carry, comes online
- **THEN** her name is looked up, and the test holds

#### Scenario: A list of UUIDs
- **WHEN** the parameter `trusted` holds avatars by UUID only
- **THEN** a test `$ev.party in $params.trusted` is decided at once, and nothing is asked of the grid

### Requirement: Methods of a list the bot keeps
On the right of `in` and `not in`, `$friends`, `$groups`, `$nearby.avatars` and `$nearby.objects`, the last with a `scan()` or without, SHALL each take `quick()`, `get()` or `must()`. `quick()` SHALL read the list as it is and SHALL never wait: where the list is not ready, the test does not hold. `get()` SHALL wait for the list first where it is not ready (see `value-lists`, "The lookup behind a list the bot keeps"). `must()` SHALL do as `get()` and turn the event away where the list does not come.

#### Scenario: As it is
- **WHEN** a handler for `request:group` has the test `$ev.group not in $groups.quick()` and an invitation arrives before the grid has listed the avatar's groups
- **THEN** the test does not hold at once, and nothing is waited for

#### Scenario: Waited for
- **WHEN** the test is `$ev.group not in $groups.get()`, the invitation is into a group the avatar is not in, and the grid lists the avatar's groups a second after it
- **THEN** the test holds once the list has come, and the handler acts on the invitation

#### Scenario: Ready already
- **WHEN** the grid has listed the avatar's groups and a handler has a test on `$groups`, with any of the three methods or with none
- **THEN** the test is decided as the event arrives

#### Scenario: Must
- **WHEN** the test is `$ev.group not in $groups.must()` and the list does not come within 5 seconds
- **THEN** the event is turned away, with a line in the operator log

#### Scenario: The avatars nearby as they are
- **WHEN** a handler for `im:avatar` has the test `$ev.sender not in $nearby.avatars.quick()` and a message arrives after an arrival and before the simulator has listed the region's avatars
- **THEN** the test does not hold at once, and nothing is waited for

#### Scenario: The avatars nearby waited for
- **WHEN** the test is `$ev.sender not in $nearby.avatars`, the message is John Roe's, who is not in the region, and the simulator lists the region's avatars a second after it
- **THEN** the test holds once the list has come, and the handler acts on the message

#### Scenario: The objects nearby as they are
- **WHEN** a handler for `im:object` has the test `$ev.sender in $nearby.objects.quick()` and the list has not been looked up in the region
- **THEN** the test does not hold at once, and the simulator is asked nothing

### Requirement: A kept list read without a method
A list the bot keeps that is written without a method SHALL be read with `get()`. A filter SHALL wait for it as "A filter that waits" and "Events behind a filter that waits" say of every lookup. A test whose LEFT is absent SHALL NOT wait for the list.

#### Scenario: Without a method
- **WHEN** a handler for `request:group` has the test `$ev.group not in $groups`, an invitation into a group the avatar is not in arrives before the grid has listed the avatar's groups, and the list comes a second later
- **THEN** the handler acts on the invitation when the list has come

#### Scenario: Events behind it
- **WHEN** a second invitation arrives while the filter waits for `$groups`
- **THEN** the handler's filter reads it after the first, and a handler with no test on `$groups` acts on both as they arrive

#### Scenario: An absent left side
- **WHEN** a handler for `im:object` has the test `$ev.sender.owner.quick() in $groups`, and an object that does not say who owns it sends a message before the grid has listed the avatar's groups
- **THEN** the test does not hold at once, `$groups` is not waited for, and the operator log has no line

#### Scenario: No wait that is not needed
- **WHEN** a handler has the expression `$ev.group in $params.clubs or $ev.group in $groups` and an invitation into a group in `clubs` arrives before the grid has listed the avatar's groups
- **THEN** the expression holds at once, and `$groups` is not waited for

### Requirement: Whether a kept list is ready
`$friends.ready()`, `$groups.ready()` and `$nearby.avatars.ready()` SHALL be values of the type `bool`, true exactly where the list was ready as the event arrived, and SHALL stand wherever a `bool` may, as `ready()` of a lazy field does. They SHALL never wait. On the right of `in` and `not in`, `ready()` SHALL be refused when the test is added, and so SHALL any other name before `()`, a method after a parameter or a global, and a field after a method.

#### Scenario: Ready or not
- **WHEN** a handler for `request:group` has the test `$groups.ready() == false`
- **THEN** the test holds for an invitation that arrives before the grid has listed the avatar's groups and for none after that, and nothing is waited for

#### Scenario: As the event arrived
- **WHEN** a handler for `im:avatar` has the tests `$ev.sender.display_name != JD` and `$groups.ready() == false`, a message arrives before the grid has listed the avatar's groups, and the display name is answered after the list has come
- **THEN** the second test holds, though the list has come since

#### Scenario: Ready is no list
- **WHEN** `handler clubs filter add $ev.group in $groups.ready()` is run
- **THEN** the command is answered with an error saying that `ready()` gives a `bool`

#### Scenario: No such method
- **WHEN** `handler clubs filter add $ev.group in $groups.fetch()` is run
- **THEN** the command is answered with an error naming `fetch` and the methods of a list the bot keeps

#### Scenario: A list the operator made
- **WHEN** `handler tp filter add $ev.sender in $params.trusted.get()` is run
- **THEN** the command is answered with an error saying that only `$friends`, `$groups` and `$nearby.avatars` take a method

#### Scenario: Still no value
- **WHEN** `handler greet action im $friends.get() hello` or `handler greet filter add $friends.quick() is null` is run
- **THEN** the command is answered with an error naming `$friends`

#### Scenario: Nearby, ready or not
- **WHEN** a handler for `im:avatar` has the test `$nearby.avatars.ready() == true`
- **THEN** the test holds for a message that arrives once the simulator has listed the region's avatars, does not hold for one that arrives after an arrival and before that, and nothing is waited for

### Requirement: A lookup of a kept list that fails
When the lookup that `get()`, or a list the bot keeps written without a method, made fails, the bot SHALL write a line to the operator log naming the handler, the list and the reason, and the test SHALL NOT hold. When `must()` cannot give the list, the event SHALL be turned away with a line in the operator log, as "A lookup that fails" says of `must()` in a filter. `quick()` and `ready()` SHALL write nothing.

#### Scenario: A line for a list that did not come
- **WHEN** `clubs` has the test `$ev.group not in $groups` and the grid does not list the avatar's groups within 5 seconds of an invitation
- **THEN** the test does not hold, and the operator log has a line with `clubs`, `$groups` and the time limit

#### Scenario: Must in a filter
- **WHEN** `clubs` has the test `$ev.group not in $groups.must()` and the lookup fails
- **THEN** the event is turned away, and the operator log has a line with `clubs` and `$groups.must()`

#### Scenario: Quick writes nothing
- **WHEN** `clubs` has the test `$ev.group not in $groups.quick()` and the list is not ready
- **THEN** the test does not hold and the operator log has no line

### Requirement: Handlers for movements
A handler for a `moved` event SHALL be handed every such event its name stands for, whoever gave the command: the operator, a forced RLV command, the bot itself, the handler that holds the placement or a handler of this capability. It SHALL tell them apart by `by` and `handler` (see `bot-events`, "Whose movement it was").

#### Scenario: A forced stand
- **WHEN** `forced` for `moved:stand` has the test `$ev.by == rlv` and the action `im "Rig Owner" stood up`, and a collar's `@unsit=force` is handed to the simulator as a stand
- **THEN** Rig Owner receives `stood up`, and nothing for `rslbot ctl stand`

#### Scenario: An offer the rules accepted
- **WHEN** the rule for `tp` is `all`, `watch` for `moved:tp` has the test `$ev.handler == accept-tp`, and Jane Doe offers the avatar a teleport
- **THEN** the test holds for the `moved:tp` event of the acceptance

#### Scenario: Everything but the bot's own steps
- **WHEN** a handler for `moved` has the expression `$ev.handler is null or $ev.handler != placement`
- **THEN** it holds for the operator's `tp`, which has no `handler`, and for a movement of the handler `club`, and does not hold for a sit the bot gives to put the avatar back on the seat it holds

#### Scenario: Where a teleport goes
- **WHEN** a handler for `moved:tp` has the test `$ev.to.region == Home`
- **THEN** the test holds for `rslbot ctl tp 128 128 25 Home`, and does not hold for a teleport offer that is accepted, which has no `to`

#### Scenario: A field of some movements
- **WHEN** a handler for the family `moved` has the test `$ev.object is null`, and a handler for `moved:stand` the test `$ev.to.region == Home`
- **THEN** `enable` succeeds for the first, whose test holds for a teleport and for a sit on the ground, and is answered with an error naming `to` for the second

### Requirement: A movement that is under way
A `moved` event SHALL be handed to a handler when the command has been handed to the simulator, before the movement is done. While the teleport of a `moved:tp` event is under way, `$me.state` SHALL be absent, as "The state of the bot's own avatar" says, and a command of the action that needs the avatar in a region SHALL be refused as it is for anyone. The same SHALL hold for a `placement` event that a teleport brought about.

#### Scenario: No state during a teleport
- **WHEN** a handler for `moved:tp` has the test `$me.state is null`
- **THEN** the test holds for `rslbot ctl tp 128 128 25 Home`, and does not hold for `rslbot ctl requesttp "Jane Doe"`, which moves nothing yet

#### Scenario: A message after the arrival
- **WHEN** `gone` for `moved:tp` has the action of the two commands `sleep 10s` and `im "Rig Owner" gone`, and the operator's teleport ends within those ten seconds
- **THEN** Rig Owner receives `gone`

#### Scenario: A sit and a stand
- **WHEN** a handler for `moved:sit` has the test `$me.state is not null`, and the operator's `sit` on a prim is handed to the simulator
- **THEN** the test holds: no teleport is under way

### Requirement: Handlers for the placement
A handler for `placement` SHALL be handed every `placement` event raised while it is enabled, whatever changed the mode or what is held: a command of the operator, a forced RLV command, the bot itself or an action of a handler. The first `placement` event of a run is raised before a handler of the startup script is enabled, and SHALL be handed to none of them.

#### Scenario: Left alone
- **WHEN** `alone` for `placement` has the test `$ev.mode == manual` and the action `im "Rig Owner" manual`, the bot holds a placement, and `rslbot ctl stand` is carried out
- **THEN** Rig Owner receives `manual`, and nothing when `rslbot ctl home` then makes the bot hold its placement again

#### Scenario: What is held
- **WHEN** a handler for `placement` has the tests `$ev.sit == stand` and `$ev.seat is null`, and `rslbot ctl persist cur stand` is carried out while the bot holds a chair
- **THEN** both tests hold

#### Scenario: Held in another region
- **WHEN** a handler for `placement` has the test `$ev.location.region != $me.state.region`, the avatar is in `Target`, and `rslbot ctl persist Home/128/128/25 stand` is carried out
- **THEN** the test holds

#### Scenario: The first of a run
- **WHEN** the head of the startup script makes the handler `alone` for `placement` and enables it
- **THEN** `alone` is not handed the `placement` event the bot raises at its start, and is handed the next one

### Requirement: Handlers for the state
A handler for `state` SHALL read `$ev.state`, the avatar's state as it is, and `$ev.old`, the state as it was, each an `AvatarState` or absent (see `bot-events`, "State event" and "Avatar state"). Each SHALL be read through its fields, as "What a state, a position and a float stand in" says of `$me.state`. A test that reads a field of an absent state SHALL NOT hold.

#### Scenario: Sat on the ground
- **WHEN** `ground` for `state` has the test `$ev.state.sitting == ground` and the action `im "Rig Owner" ground`, and `rslbot ctl sit ground` is carried out while the avatar stands
- **THEN** Rig Owner receives `ground`, and nothing when the avatar then stands up

#### Scenario: Below a height
- **WHEN** `low` for `state` has the tests `$ev.state.position.z < 20` and `$ev.old.position.z >= 20`, and the avatar falls from 250 metres to the ground at 18
- **THEN** `low` acts once, on the event whose `old` is at 20 metres or above and whose `state` is below, and on none after it

#### Scenario: Another region
- **WHEN** `moved` for `state` has the test `$ev.state.region != $ev.old.region`, and the avatar is teleported from `Target` to `Home`
- **THEN** `moved` acts on the event whose `state.region` is `Home`

#### Scenario: A login
- **WHEN** a handler for `state` has the test `$ev.old is null`, and another the test `$ev.state.region != $ev.old.region`, and the avatar enters `Target` after a login
- **THEN** the first acts on the event of the login, and the second does not, since it reads a field of an absent state

#### Scenario: A lost session
- **WHEN** a handler for `state` has the test `$ev.state is null` and the session is lost
- **THEN** the handler acts on the event, whose `old.region` is the region the avatar was in

#### Scenario: A state as a whole
- **WHEN** a handler for `state` has the test `$ev.state == $ev.old` and is enabled
- **THEN** `enable` is answered with an error naming `AvatarState`

#### Scenario: The seat
- **WHEN** a handler for `state` has the tests `$ev.state.sitting == object` and `$ev.state.seat.owner == $me`, and the avatar sits down on a prim the bot's own avatar owns
- **THEN** the handler acts once the owner of the seat has been looked up, and does not act for a prim Jane Doe owns

### Requirement: The pace of a handler for state
A handler for `state` SHALL have a pace, `1s` when it is made, and SHALL be handed at most one `state` event within it. An event that fires when the handler was handed none within its pace SHALL be handed to it at once. One that fires sooner SHALL be handed to it only as part of a later one: when the pace has passed, the handler SHALL be handed one event with the state as it then is, unless that is the state it was last handed.

#### Scenario: At once
- **WHEN** `watch` for `state` has not been handed an event for a minute and the avatar is sat on the ground
- **THEN** `watch` is handed the `state` event at once

#### Scenario: Folded into one
- **WHEN** `watch` has the pace `1s` and the avatar falls for half a second, in which the bot fires five `state` events
- **THEN** `watch` is handed the first at once and, one second after it, one event whose `state` is that of the fifth; it is handed two events and not five

#### Scenario: The last one arrives
- **WHEN** `watch` was handed an event, the avatar lands a quarter of a second later, and nothing changes after that
- **THEN** `watch` is handed an event with the position where the avatar landed when its pace has passed, though no `state` event fires then

#### Scenario: Back where it was
- **WHEN** `watch` was handed an event with the avatar standing, and within its pace the avatar is sat on the ground and stood up again at the same position
- **THEN** `watch` is handed nothing for the two changes

#### Scenario: Each its own
- **WHEN** `quick` for `state` has the pace `1s` and `slow` the pace `1m`, and the avatar falls for ten seconds
- **THEN** `quick` is handed about ten events and `slow` one at once and one a minute after it

#### Scenario: Written in Rust
- **WHEN** a handler written in Rust wants `state` and the bot fires five `state` events in half a second
- **THEN** that handler is handed all five (see `bot-handlers`)

### Requirement: What a handler's state event carries
A `state` event handed to a handler SHALL carry as `state` the state as it is when it is handed over, and as `old` the `state` of the event that handler was last handed. The first event a handler is handed after it began to act SHALL carry the `old` of the bot's event. `time` SHALL be when the bot saw the last change the event tells of. `$me`, `$me.state` and a list the bot keeps SHALL be read as they are when the event is handed over.

#### Scenario: Old is what it was handed
- **WHEN** `watch` has the pace `1s`, and the avatar is at 250 metres, then at 240, at 230 and at 220, each a quarter of a second after the one before
- **THEN** `watch` is handed an event whose `old.position.z` is 250 and whose `state.position.z` is 240, and then one whose `old.position.z` is 240 and whose `state.position.z` is 220

#### Scenario: Nothing in between is missed
- **WHEN** `low` has the tests `$ev.state.position.z < 20` and `$ev.old.position.z >= 20` and the pace `1s`, and the avatar passes 20 metres between two events `low` is handed
- **THEN** `low` acts on the second of them

#### Scenario: The first after enable
- **WHEN** the avatar stands at 128, 128, 25, `watch` is enabled, and the avatar is then moved to 130, 128, 25
- **THEN** `watch` is handed an event whose `old.position.x` is 128 and whose `state.position.x` is 130

#### Scenario: Two handlers, two old states
- **WHEN** `quick` has the pace `1s` and `slow` the pace `1m`, and the avatar is teleported from `Target` to `Home` and ten seconds later to `Club`
- **THEN** `quick` is handed an event from `Target` to `Home` and one from `Home` to `Club`, and `slow` one from `Target` to `Home` and, a minute after it, one whose `old.region` is `Home` and whose `state.region` is `Club`

### Requirement: One state event at a time
A handler for `state` SHALL be handed no `state` event while one it was handed waits for its filter, waits its turn as a firing or is being carried out, a `sleep` of its action included. The changes of that time SHALL fold into one event, handed to it once it is free and its pace has passed, as "The pace of a handler for state" says. A command of its action that went on by itself (see "Spawn in an action") SHALL NOT keep it from being handed an event.

#### Scenario: A slow action
- **WHEN** `tell` for `state` has the action `sleep 30s` and `im "Rig Owner" $me.state.region`, it acts on an event, and the avatar falls for twenty seconds while the firing sleeps
- **THEN** no firing of `tell` waits meanwhile, and when the firing has ended `tell` is handed one event whose `old` is the state it was last handed and whose `state` is where the avatar landed

#### Scenario: A filter that waits
- **WHEN** the filter of `mine` reads `$ev.state.seat.owner`, the avatar sits down on a prim whose owner the bot has not looked up, and the prim moves while the lookup is under way
- **THEN** `mine` is handed no event until the test is decided, and then one with the seat where it then is

#### Scenario: Free again
- **WHEN** the action of `tell` is `im "Rig Owner" moved`, a firing of it ends half a second after its event was handed over, and the avatar moved in that half second
- **THEN** `tell` is handed the next event when its pace of `1s` has passed, not when the firing ended

### Requirement: Setting the pace
`handler NAME rate pace DURATION` SHALL set the pace of a handler for `state` or for `timer` to DURATION. For `state` it SHALL be `0` or longer; with `0` the handler SHALL be handed every `state` event that fires while it is free. For `timer` it SHALL be as "The pace of a handler for timer" says. The answer SHALL give the pace. For a handler that is for another event the command SHALL be answered with an error that names the handler's event and says that only a handler for `state` or `timer` has a pace, and SHALL change nothing.

#### Scenario: Set
- **WHEN** `rslbot ctl handler fall rate pace 5s` is run for `fall`, which is for `state`
- **THEN** the command exits with status 0 with a text that gives the pace as `5s`, and `fall` is handed at most one `state` event in five seconds

#### Scenario: Every event
- **WHEN** `fall` has the pace `0`, no test and the action `im "Rig Owner" moved`, and the bot fires three `state` events, each after the firing for the one before has ended
- **THEN** `fall` acts on all three

#### Scenario: Not for state
- **WHEN** `rslbot ctl handler greet rate pace 5s` is run for `greet`, which is for `im:avatar`
- **THEN** the command exits with status 1 with a text that names `im:avatar`, `state` and `timer`, and nothing is changed

#### Scenario: Not a duration
- **WHEN** `rslbot ctl handler fall rate pace soon` is run
- **THEN** the command exits with status 1 with a text that names `soon`, and the pace is unchanged

#### Scenario: No argument
- **WHEN** `rslbot ctl handler fall rate pace` is run
- **THEN** the command exits with status 1 with a text that says what `rate pace` takes

#### Scenario: For a timer
- **WHEN** `rslbot ctl handler hourly rate pace 1h` is run for `hourly`, which is for `timer`
- **THEN** the command exits with status 0 with a text that gives the pace as `1h`

### Requirement: A handler for state that stops acting
A handler for `state` that does not act, because it or the handler it depends on is disabled, by `disable` or by a rate limit, SHALL be handed no `state` event, and SHALL forget the state it was last handed and any event that was to be handed to it. When it acts again it SHALL be handed the next `state` event that fires at once, as the first after it began to act. A change of the state while it did not act SHALL NOT be handed to it.

#### Scenario: Disabled within its pace
- **WHEN** `watch` was handed an event, the avatar moves a quarter of a second later, and `handler watch disable` is run before the pace has passed
- **THEN** `watch` is handed nothing for that move, neither then nor after `handler watch enable`

#### Scenario: Enabled again
- **WHEN** `watch` is disabled while the avatar is in `Target`, the avatar is teleported to `Home`, `watch` is enabled, and the avatar is sat on the ground
- **THEN** `watch` is handed nothing for the teleport, and for the sit one event whose `old.region` and `state.region` are both `Home`

#### Scenario: Its rate limit
- **WHEN** `watch` has the rate limit 2 in `1m` and no test, and the avatar is moved three times, ten seconds apart
- **THEN** `watch` acts on the first two moves, is disabled by its rate limit on the third, and is handed nothing after it until it is enabled

### Requirement: Movement in a handler for state
A handler for `state` MAY move the avatar: `enable` SHALL accept `tp`, `tplm`, `requesttp`, `sit`, `stand` and `home` in its action, unlike in a handler for `moved`. The state such a command brings about SHALL be handed to it as "What an action causes" says, at its pace, and its firings SHALL count towards its rate limit as those of any handler do.

#### Scenario: Up from the ground
- **WHEN** `up` for `state` has the test `$ev.state.sitting == ground` and the action `stand`, and the avatar is sat on the ground
- **THEN** `handler up enable` had succeeded, `up` stands the avatar up, and does not act on the event of that stand, whose `state.sitting` is `none`

#### Scenario: Back to its seat
- **WHEN** `back` for `state` has the tests `$ev.old.sitting == object` and `$ev.state.sitting == none` and the action `sit $ev.old.seat`, and a script unseats the avatar
- **THEN** `back` sits the avatar on the seat it was unseated from, and does not act on the event of that sit

#### Scenario: A handler that does not end
- **WHEN** `flip` for `state` has no test, the action `sit ground`, the pace `1s` and the rate limit 50 in `1m`, `flop` for `state` has the test `$ev.state.sitting == ground` and the action `stand`, and the avatar is moved once
- **THEN** each acts on the state the other brought about, no more often than its pace allows, until the operator disables one of them or one reaches its rate limit

### Requirement: Handlers for avatars that come and go
A handler for `avatar`, `avatar:arrived` or `avatar:left` SHALL be handed every event its name stands for that is raised while it is enabled. `$ev.avatar` SHALL be an `Avatar`: a filter reads its `uuid` and its lazy names, and it SHALL stand where an avatar is asked for, as the recipient of `im`, on the left of `in` and as a pause key. Each event SHALL count against the rate limit as any other.

#### Scenario: A greeting
- **WHEN** `greet` for `avatar:arrived` has the action `im $ev.avatar Welcome`, and Jane Doe arrives in the region
- **THEN** Jane Doe receives `Welcome`

#### Scenario: Once an hour
- **WHEN** `greet` has the pause key `$ev.avatar` and a pause of `1h` besides, and Jane Doe arrives, leaves and arrives again within the hour
- **THEN** she receives `Welcome` once

#### Scenario: Friends only
- **WHEN** `greet` has the test `$ev.avatar in $friends`, and Jane Doe, a friend, and Ann Poe, who is none, arrive
- **THEN** Jane Doe receives `Welcome` and Ann Poe nothing

#### Scenario: By name
- **WHEN** `hello` for `avatar:arrived` has the action `say Welcome, $ev.avatar.name`, and Ann Poe, whose names the bot does not know, arrives
- **THEN** the bot asks the grid for her names, and says `Welcome, Ann Poe` once they have come

#### Scenario: Gone
- **WHEN** `gone` for `avatar:left` has the test `$ev.avatar in $params.staff` and the action `im "Rig Owner" $ev.avatar.name`, and Jane Doe, whom the parameter `staff` holds, leaves the region
- **THEN** Rig Owner receives `Jane Doe`

#### Scenario: The family
- **WHEN** `door` for `avatar` has the test `$ev.type == avatar:left`
- **THEN** the test holds for an avatar that leaves and not for one that arrives

#### Scenario: As the list has it
- **WHEN** a handler for `avatar:arrived` has the test `$ev.avatar in $nearby.avatars`, and one for `avatar:left` the test `$ev.avatar not in $nearby.avatars`
- **THEN** each test holds for its event

#### Scenario: No state of another avatar
- **WHEN** a handler for `avatar:arrived` has the test `$ev.avatar.state.sitting == none` and `handler NAME enable` is run
- **THEN** the command is answered with an error naming `state` and `$me`

#### Scenario: A crowd
- **WHEN** `greet` has the rate limit of 50 in `1m`, and 60 avatars arrive in the region within a minute
- **THEN** `greet` greets 50 of them and is disabled, as "Reaching the rate limit" says

### Requirement: Handlers for a timer
A handler for `timer` that acts SHALL be handed a `timer` event when its pace has passed since it began to act, and one each time its pace has passed after that. Nothing else SHALL hand it an event. The event SHALL carry `type` and `time` only (see `bot-events`, "Timer event"); the handler's filter, pause key and action SHALL read `$me`, the parameters and the lists as those of any handler do, as they are when the event is handed over.

#### Scenario: Every hour
- **WHEN** `hourly` for `timer` has the pace `1h` and the action `say Still here.`, and is enabled at noon
- **THEN** the avatar says `Still here.` at one, at two and at three o'clock

#### Scenario: Not at once
- **WHEN** `hourly` is enabled at noon with the pace `1h`
- **THEN** it is handed no event before one o'clock

#### Scenario: Two timers
- **WHEN** `quick` has the pace `10s` and `slow` the pace `1m`, and both are enabled in the same moment
- **THEN** within the minute after it `quick` is handed six events and `slow` one

#### Scenario: Only where the avatar is
- **WHEN** `home` for `timer` has the pace `1m`, the test `$me.state.region == Home` and the action `say Here.`, and the avatar is teleported from `Home` to `Target` and back
- **THEN** `home` acts on the events that come while the avatar is in `Home`, and on none while it is in `Target` or a teleport is under way

#### Scenario: A pause on a timer
- **WHEN** `daily` for `timer` has the pace `1m`, the pause `1d`, the test `$me.state.region == Club` and the action `say Hello, Club.`, and the avatar stays in `Club` for an hour
- **THEN** `daily` acts on the first event that comes there and on none after it within the day

#### Scenario: Nothing but the time
- **WHEN** `tick` for `timer` has the action `im $ev.sender hello` and `handler tick enable` is run
- **THEN** the command is answered with an error naming `sender` and `timer`

#### Scenario: Quicker than its rate limit
- **WHEN** `tick` for `timer` has the pace `1s`, the rate limit 50 in `1m` and the action `say tick`
- **THEN** `tick` acts 50 times, is disabled by its rate limit on the event after them, and the operator log names `tick` and its limit

### Requirement: The pace of a handler for timer
A handler made for `timer` SHALL have no pace. `handler NAME rate pace DURATION` SHALL give it one, `1s` or longer; `0` SHALL be answered with an error saying that the pace of a handler for `timer` is longer than `0`, and SHALL change nothing. A pace set while the handler acts SHALL apply at once: its next event SHALL come when the new pace has passed since the one it was last handed, or since it began to act, and at once where that has passed already.

#### Scenario: Zero
- **WHEN** `rslbot ctl handler hourly rate pace 0` is run for `hourly`, which is for `timer` and has the pace `1h`
- **THEN** the command exits with status 1 with a text that names `timer` and `0`, and the pace is still `1h`

#### Scenario: A longer pace
- **WHEN** `tick` has the pace `1m`, was handed an event at 12:01:00, and `handler tick rate pace 10m` is run at 12:01:30
- **THEN** `tick` is handed its next event at 12:11:00

#### Scenario: A shorter pace
- **WHEN** `hourly` has the pace `1h`, was enabled at 12:00, and `handler hourly rate pace 10m` is run at 12:30
- **THEN** `hourly` is handed an event at once, and the next at 12:40

#### Scenario: Not a duration
- **WHEN** `rslbot ctl handler hourly rate pace often` is run
- **THEN** the command exits with status 1 with a text that names `often`, and the pace is unchanged

### Requirement: The pace when the event changes
`handler NAME event EVENT` that sets the event of a handler to `timer`, or from `timer` to another event, SHALL give the handler the pace a new handler for EVENT has: none for `timer`, and `1s` for `state`. Setting the event anew to the one the handler is for SHALL keep its pace.

#### Scenario: From state to timer
- **WHEN** the disabled handler `fall` is for `state` with the pace `5s`, and `handler fall event timer` is run
- **THEN** `fall` has no pace, and `handler fall enable` is answered with an error naming `rate pace`

#### Scenario: From timer to state
- **WHEN** the disabled handler `hourly` is for `timer` with the pace `1h`, and `handler hourly event state` is run
- **THEN** `handler hourly show` gives the pace as `1s`

#### Scenario: The same event
- **WHEN** the disabled handler `hourly` is for `timer` with the pace `1h`, and `handler hourly event timer` is run
- **THEN** its pace is still `1h`

### Requirement: When a timer counts
The pace of a handler for `timer` SHALL be counted from when the handler began to act: when it and the handler it depends on were both enabled. The count SHALL go on before the first login, over a lost session and over a login. A handler that stops acting, because it or the handler it depends on is disabled, by `disable` or by a rate limit, SHALL forget the count and any event that waits, and SHALL start the count anew when it acts again. Nothing of it SHALL be kept when the bot stops.

#### Scenario: Before the login
- **WHEN** the startup script enables `tick` with the pace `1m` and the test `$me.online == false`, and the bot has not logged in a minute later
- **THEN** `tick` is handed an event and its test holds

#### Scenario: Online only
- **WHEN** `hourly` has the pace `1m`, the test `$me.online == true` and the action `say Still here.`, and the session is lost for ten minutes
- **THEN** `hourly` is handed its events in that time and acts on none of them, and acts on the first one after the login

#### Scenario: Without a session
- **WHEN** `hourly` has the pace `1m`, no test and the action `say Still here.`, and an event comes while there is no session
- **THEN** the `say` is refused as the control socket refuses it between logins, the action has failed, and the next event comes a minute after that one

#### Scenario: Disabled and enabled
- **WHEN** `hourly` has the pace `1h` and is enabled at 12:00, disabled at 12:50 and enabled again at 12:55
- **THEN** it is handed its first event at 13:55

#### Scenario: The handler it depends on
- **WHEN** `greet:tick` for `timer` has the pace `1h`, and `handler greet disable` is run and, ten minutes later, `handler greet enable`
- **THEN** `greet:tick` is handed no event while `greet` is disabled, and its next an hour after `greet` was enabled

#### Scenario: After its rate limit
- **WHEN** `tick` was disabled by its rate limit and `handler tick enable` is run
- **THEN** `tick` is handed its next event when its pace has passed since that `enable`

#### Scenario: A restart
- **WHEN** `hourly` has the pace `1h` and was handed an event at 12:00, the bot is stopped at 12:50, and the startup script enables `hourly` at 12:52
- **THEN** `hourly` is handed its first event at 13:52

### Requirement: One timer event at a time
A handler for `timer` SHALL be handed no `timer` event while one it was handed waits for its filter, waits its turn as a firing or is being carried out, a `sleep` of its action included. Free again with its pace passed, it SHALL be handed one event, not one for each pace that passed. A command of its action that went on by itself (see "Spawn in an action") SHALL NOT keep it from being handed an event.

#### Scenario: A slow action
- **WHEN** `slow` for `timer` has the pace `1m` and the action `sleep 150s` and `say done`, and is handed an event at 12:01:00
- **THEN** no firing of `slow` waits at 12:02 or at 12:03, the avatar says `done` at 12:03:30, and `slow` is handed one event then and not two

#### Scenario: A filter that waits
- **WHEN** the filter of a handler for `timer` reads a value the bot has to look up, and the lookup takes longer than the handler's pace
- **THEN** the handler is handed no further event until the test is decided

#### Scenario: A spawned command
- **WHEN** `club` for `timer` has the pace `1m` and the one command `spawn tp 128 128 25 Club`, and the teleport is still under way a minute after the event
- **THEN** `club` is handed its next event then

#### Scenario: Other handlers go on
- **WHEN** a firing of `slow` sleeps and the pace of `quick`, another handler for `timer`, has passed
- **THEN** `quick` is handed its event without waiting for `slow`

### Requirement: The moments of a timer
The events of a handler for `timer` SHALL stay a pace apart, counted from the first: an event handed over late, by less than the pace, SHALL NOT move the ones after it. An event that comes a whole pace late or more, behind a slow action or because the bot did not run, SHALL be handed over once, and the count SHALL go on from that moment.

#### Scenario: A late pass
- **WHEN** `tick` has the pace `1m`, was enabled at 12:00:00, and the bot gets to it at 12:01:02
- **THEN** `tick` is handed an event then, and its next at 12:02:00

#### Scenario: The bot did not run
- **WHEN** `hourly` has the pace `1h` and was handed an event at 12:00, and the machine sleeps from 12:30 to 17:10
- **THEN** `hourly` is handed one event at 17:10 and its next at 18:10

#### Scenario: Behind a slow action
- **WHEN** `slow` has the pace `1m` and is handed an event at 12:03:30, two and a half minutes after the one before it
- **THEN** its next event is due at 12:04:30

### Requirement: Not in an expression
In an expression, `not` SHALL stand before a test or before a `(`, as a word of its own, and `!` SHALL be read as `not`. It SHALL take the one test or the one bracket after it, and so bind before `and`. `handler NAME show` SHALL give the word `not` wherever either was written. An expression in which neither a test nor a `(` follows `not` SHALL be answered with an error when it is added, and SHALL change nothing.

#### Scenario: Over a bracket
- **WHEN** `handler scripts filter expression not ( $ev.sender in $params.balls or $ev.sender.person in $params.trusted )` is run on the handler for `request:script`
- **THEN** the filter has one entry, which holds for a request from an object that is not in `balls` and that John Roe owns, who is not in `trusted`, and holds neither for one from an object in `balls` nor for one from an object of Jane Doe, who is in `trusted`

#### Scenario: Before a test
- **WHEN** the expression is `not $ev.kind == anim and $ev.sender in $params.balls`
- **THEN** it holds for a request for controls from an object in `balls` and for no request for animations, since `not` takes the first test alone

#### Scenario: The other spelling of not
- **WHEN** `handler scripts filter expression ! ( $ev.sender in $params.balls || $ev.sender.person in $params.trusted )` is run
- **THEN** the entry is the one the word `not` would give

#### Scenario: Not as it is shown
- **WHEN** `handler scripts filter expression ! ( $ev.sender in $params.balls || $ev.sender.person in $params.trusted ) && ! $ev.kind == anim` was run
- **THEN** `handler scripts show` gives the entry as `not ( $ev.sender in $params.balls or $ev.sender.person in $params.trusted ) and not $ev.kind == anim`, and that line is read back to the same expression

#### Scenario: Twice
- **WHEN** the expression is `not not $ev.kind == anim`
- **THEN** it holds for a request for animations and for no other, and `show` gives both words

#### Scenario: Before an operator's own not
- **WHEN** the expression is `not $ev.sender not in $params.balls`
- **THEN** it is `not` over the test of four words `$ev.sender not in $params.balls`, and holds for a request from an object in `balls`

#### Scenario: Not as a value
- **WHEN** a handler for `im` has the expression `$ev.text == not or $ev.text == !`
- **THEN** it holds for the message `not` and for the message `!`, since the word after an operator is the test's right side

#### Scenario: Nothing after it
- **WHEN** `handler scripts filter expression not`, `handler scripts filter expression $ev.kind == anim and not` or `handler scripts filter expression not or $ev.kind == anim` is run
- **THEN** the command is answered with an error saying that a test or a `(` is expected after `not`, and the filter is unchanged

#### Scenario: Not inside a word
- **WHEN** `handler scripts filter expression !( $ev.sender in $params.balls )` or `handler scripts filter expression !$ev.kind == anim` is run
- **THEN** the command is answered with an error naming the word and saying that `!` is a word of its own

### Requirement: No not in filter add
`handler NAME filter add` SHALL take one test and no `not` before it: `handler NAME filter add not LEFT OP RIGHT`, and the same with `!`, SHALL be answered with an error naming `filter expression`, and SHALL change nothing. The forms an operator has of its own, `not in`, `not contains`, `not starts`, `not ends` and `is not`, SHALL stay as they are, in `filter add` and in an expression.

#### Scenario: Not before the test of filter add
- **WHEN** `handler scripts filter add not $ev.sender in $params.balls` is run
- **THEN** the command is answered with an error naming `handler scripts filter expression`, and `scripts` has no new test

#### Scenario: The operator's own form
- **WHEN** `handler scripts filter add $ev.sender not in $params.balls` is run
- **THEN** the test is added as before

### Requirement: The three outcomes of a test
A test SHALL come out in one of three ways: it holds, it does not hold, or it is not decided. It SHALL be not decided exactly where "A test on an absent value", "A membership test that cannot be decided", "An empty text on the right", "Empty tests" or "A kept list that is not known, in an empty test" says that it does not hold whatever its operator. A test with `is null` or `is not null` SHALL always be decided. An entry of a filter SHALL hold only where it comes out as holding.

#### Scenario: Each of the three
- **WHEN** the parameter `banned` holds John Roe, and a handler for `request:script` has the test `$ev.sender.person in $params.banned`
- **THEN** the test holds for a script in an object John Roe owns, does not hold for one in an object Jane Doe owns, and is not decided for one in an object that a group owns, for which `$ev.sender.person not in $params.banned` is not decided either

#### Scenario: Null is decided
- **WHEN** the expression is `not ( $ev.sender.person is null )`
- **THEN** it holds for a script in an object Jane Doe owns and not for one in an object that a group owns, as `$ev.sender.person is not null` does

#### Scenario: Neither form holds, and both are decided
- **WHEN** the parameter `dangerous` holds `attach`, and a script asks to trigger animations and to attach in one request
- **THEN** `$ev.permissions in $params.dangerous` and `$ev.permissions not in $params.dangerous` both do not hold and both are decided: `not` over either holds

### Requirement: What not gives
`not` over a part that holds SHALL NOT hold, and over a part that does not hold SHALL hold. Over a part that is not decided it SHALL be not decided, so that neither the part nor `not` over it lets an event through. `not` over a test on a single value SHALL therefore hold exactly where the negative form that the test's operator has of its own holds.

#### Scenario: No avatar behind it
- **WHEN** the parameter `banned` holds John Roe, and a handler for `request:script` has the expression `not ( $ev.sender.person in $params.banned )`
- **THEN** the expression holds for a script in an object Jane Doe owns, and holds neither for one in an object John Roe owns nor for one in an object that a group owns

#### Scenario: Let through on purpose
- **WHEN** the expression is `$ev.sender.person is null or not ( $ev.sender.person in $params.banned )`
- **THEN** it holds for a script in an object that a group owns and for one in an object Jane Doe owns, and not for one in an object John Roe owns

#### Scenario: Not over a list the bot does not know
- **WHEN** a handler for `request:group` has the expression `not ( $ev.group in $groups.quick() )` and an invitation arrives before the grid has listed the avatar's groups
- **THEN** the expression does not hold, and nothing is waited for

#### Scenario: A sort that is absent
- **WHEN** a handler for `request:script` has the expression `not ( $ev.sender.owner is Avatar )`
- **THEN** it holds for a script in an object that a group owns, and holds neither for one in an object Jane Doe owns nor for one in an object whose owner the grid has not confirmed

#### Scenario: An empty value on the right
- **WHEN** `help` has the parameter `word` of the type `string` whose value is the empty text, and the expression `not ( $ev.text contains $params.word )`
- **THEN** the expression holds for no message

#### Scenario: The same as the operator's own
- **WHEN** a handler for `im` has the expression `not ( $ev.text starts "!" )`
- **THEN** it holds for the message `hello` and not for `!help`, as the test `$ev.text not starts "!"` does

#### Scenario: One of them is listed
- **WHEN** the parameter `dangerous` holds `attach`, and a handler for `request:script` has the expression `not ( $ev.permissions not in $params.dangerous )`
- **THEN** it holds for a script that asks to trigger animations and to attach, and not for one that asks to trigger animations only

#### Scenario: Not every one of them
- **WHEN** the parameter `harmless` holds `anim` and `controls`, and a handler for `request:script` has the expression `not ( $ev.permissions in $params.harmless )`
- **THEN** it holds for a script that asks to trigger animations and to attach, and not for one that asks to trigger animations and to take controls

### Requirement: And and or over a part that is not decided
`A and B` SHALL NOT hold when a part does not hold; otherwise it SHALL be not decided when a part is not decided, and SHALL hold when every part holds. `A or B` SHALL hold when a part holds; otherwise it SHALL be not decided when a part is not decided, and SHALL NOT hold when no part holds. Without a `not` above it, a part that is not decided SHALL so be as one that does not hold, as "When an expression holds" says.

#### Scenario: Decided by the other part of and
- **WHEN** the parameter `banned` holds John Roe, a handler for `request:script` has the expression `not ( $ev.sender.person in $params.banned and $ev.kind == anim )`, and a script in an object that a group owns asks to take controls
- **THEN** the expression holds, since the second test does not hold; and for the same object asking to trigger animations it does not hold, since the first test is not decided

#### Scenario: Decided by the other part of or
- **WHEN** the expression is `not ( $ev.sender.person in $params.banned or $ev.sender in $params.balls )`
- **THEN** it holds for a script in an object Jane Doe owns that is not in `balls`, and holds neither for one in a group's object that is in `balls`, where the `or` holds, nor for one in a group's object that is not, where the `or` is not decided

### Requirement: No part of an expression read that cannot matter
An expression with `not` SHALL be read as "A filter that waits" says of any: from left to right, and no part SHALL be read whose outcome cannot change whether the entry holds, so that it makes no lookup. A part that follows one that is not decided SHALL be read where it can still decide the entry, as inside a `not` over an `and`.

#### Scenario: Settled under not
- **WHEN** a handler for `im:object` has the expression `not ( $ev.sender in $params.boxes or $ev.sender.person in $params.banned )` and an object in `boxes` that does not say who owns it sends a message
- **THEN** the expression does not hold at once, and the simulator is not asked who owns the object

#### Scenario: Read on under not
- **WHEN** a handler for `im:object` has the expression `not ( $ev.sender.person.quick() in $params.banned and $ev.text == "!go" )` and an object whose owner the bot has not been told sends `hello`
- **THEN** the second test is read though the first is not decided, and the expression holds

#### Scenario: Not read without not
- **WHEN** a handler for `im:object` has the expression `$ev.sender.person.quick() in $params.banned and $ev.sender.owner in $groups`, and an object whose owner the bot has not been told sends a message before the grid has listed the avatar's groups
- **THEN** the expression does not hold at once, and `$groups` is not waited for

### Requirement: Empty tests
`LEFT is empty` SHALL hold when LEFT is a text of no characters or a list or a set that holds nothing, and `LEFT is not empty` when LEFT is a text or a list that holds something. `empty` SHALL be written out, and SHALL have this meaning after `is` and `is not` only. For an absent LEFT neither SHALL hold, whatever the operator: an absent value is not empty, and is tested with `is null`.

#### Scenario: A text box
- **WHEN** a handler for `dialog` has the test `$ev.buttons is empty`
- **THEN** the test holds for a text box, whose `buttons` holds nothing, and not for a menu with the buttons `Yes` and `No`, for which `$ev.buttons is not empty` holds

#### Scenario: Nothing granted
- **WHEN** RLV is off and a handler for `request:script` has the test `$ev.granted is not empty`
- **THEN** the test holds for no script's request, since `granted` holds nothing, and `$ev.granted is empty` holds for every one

#### Scenario: An empty answer
- **WHEN** a handler for `dialog_closed:answered` has the test `$ev.answer is empty`
- **THEN** the test holds for a text box answered with the empty text and not for one answered with `hi`

#### Scenario: No answer at all
- **WHEN** a handler for `dialog_closed` has the test `$ev.answer is empty`, or the test `$ev.answer is not empty`, and a dialog is ignored, which has no `answer`
- **THEN** the test does not hold, and `$ev.answer is null` holds

#### Scenario: A text that is looked up
- **WHEN** a handler for `im:avatar` has the test `$ev.sender.display_name is not empty`
- **THEN** the test waits for the lookup of the name, holds when the grid gives a name, and does not hold when the lookup fails

#### Scenario: A parameter
- **WHEN** `help` has the parameter `word` of the type `string` and the test `$params.word is empty`
- **THEN** the test holds while `word` is set to the empty text, and no longer once `handler help param word set hi` is run

#### Scenario: Empty in an expression
- **WHEN** a handler for `dialog` has the expression `$ev.buttons is empty or $ev.buttons contains OK`
- **THEN** it holds for a text box and for a menu with `OK` and `Cancel`, and not for a menu with `Yes` and `No`

#### Scenario: Empty under not
- **WHEN** a handler for `dialog_closed` has the expression `not ( $ev.answer is empty )`
- **THEN** it holds for a dialog answered with `hi`, and holds neither for a text box answered with the empty text nor for an ignored dialog

#### Scenario: A set of the handler's own
- **WHEN** `tp` has the parameter `trusted` of the type `set<Avatar>` and the test `$params.trusted is empty`
- **THEN** the test holds while `trusted` holds nothing, and no longer once `handler tp param trusted add "Jane Doe"` is run

### Requirement: What an empty test may read
LEFT of `is empty` and `is not empty` SHALL be a value of the type `string`, a list of values, a parameter or a global that is a list or a set among them, or a list the bot keeps (see "Empty tests on a list the bot keeps"). `enable` SHALL refuse a LEFT of any other type, naming the type. After any other operator the word `empty` SHALL be the word it is, read as that operator reads its right side. `is empty` SHALL be for a filter only, as "What a test with is may read" says of `is`.

#### Scenario: Neither a text nor a list
- **WHEN** a handler for `request:group` has the test `$ev.sender is empty` or the test `$ev.fee is empty`, and is enabled
- **THEN** `enable` is answered with an error naming the value and its type, and saying that `is empty` asks about a text or a list

#### Scenario: A parameter without a type
- **WHEN** `help` has the test `$params.word is empty` and no parameter `word`, and is enabled
- **THEN** `enable` is answered with an error naming `word` and `handler help param word type`

#### Scenario: The word after another operator
- **WHEN** a handler for `im` has the test `$ev.text == empty`
- **THEN** the test holds for the message `empty` and not for a message with no text

#### Scenario: A list compared with the word
- **WHEN** a handler for `dialog` has the test `$ev.buttons == empty` and is enabled
- **THEN** `enable` is answered with an error naming `$ev.buttons` and the tests a list of values takes, `is empty` among them

#### Scenario: A list the operator made
- **WHEN** `handler tp filter add trusted is empty` is run
- **THEN** the command is answered with an error saying that `trusted` is no value, and `handler tp filter add $params.trusted is empty` is taken

#### Scenario: A number
- **WHEN** `help` has the parameter `count` of the type `int` and the test `$params.count is empty`, and is enabled
- **THEN** `enable` is answered with an error naming `int`, and saying that `is empty` asks about a text or a list

### Requirement: Empty tests on a list the bot keeps
Before `is empty` and `is not empty`, LEFT MAY be `$friends`, `$groups` or `$nearby.avatars`, alone or with `quick()`, `get()` or `must()`. The test SHALL ask whether the list holds anything as the bot knows it when the test is read, and the methods SHALL do there what "Methods of a list the bot keeps" and "A kept list read without a method" say of a list on the right of `in`. No other operator SHALL take a list the bot keeps on its left.

#### Scenario: Nobody else in the region
- **WHEN** `alone` for `timer` has the pace `1m`, the test `$nearby.avatars is empty` and the action `say alone`, and the simulator's list of the region's avatars names none but the bot's own
- **THEN** the avatar says `alone` each minute, and no longer once Jane Doe has arrived in the region and the simulator has listed her

#### Scenario: Someone is here
- **WHEN** a handler for `timer` has the test `$nearby.avatars is not empty`
- **THEN** the test holds while Jane Doe is in the region with the avatar, however far away, and not once she has left and the simulator has listed the region without her

#### Scenario: No friends
- **WHEN** the avatar has no friend and a handler for `im:avatar` has the test `$friends is empty`
- **THEN** the test holds for every message, and no longer once the avatar and Jane Doe are friends

#### Scenario: A list that is waited for
- **WHEN** a handler for `im:avatar` has the test `$groups is not empty`, a message arrives after a login and before the grid has listed the avatar's groups, and the list comes a second later with `Builders` in it
- **THEN** the test holds once the list has come, and the handler acts on the message

#### Scenario: An empty list that came
- **WHEN** the same message arrives and the list comes a second later with no group in it
- **THEN** the test does not hold, and `$groups is empty` holds

#### Scenario: Another operator
- **WHEN** `handler greet filter add $friends contains $ev.sender` or `handler greet filter add $nearby.avatars == $me` is run
- **THEN** the command is answered with an error naming the list

#### Scenario: Ready is a bool
- **WHEN** a handler has the test `$friends.ready() is empty` and is enabled
- **THEN** `enable` is answered with an error naming `bool`

### Requirement: A kept list that is not known, in an empty test
Where a list the bot keeps is not ready and is read with `quick()`, or its lookup has failed, neither `is empty` nor `is not empty` SHALL hold for it, whatever the operator: the bot does not know whether the list holds anything. With `must()` the event SHALL be turned away where the list does not come. Nothing SHALL be written to the operator log for such a test but the line of a lookup that failed.

#### Scenario: Not listed yet
- **WHEN** a handler for `im:avatar` has the test `$nearby.avatars.quick() is empty`, or the test `$nearby.avatars.quick() is not empty`, and a message arrives after an arrival and before the simulator has listed the region's avatars
- **THEN** the test does not hold at once, nothing is waited for, and the operator log has no line

#### Scenario: A list that names nobody is known
- **WHEN** the simulator has listed the region's avatars and the list names none but the bot's own
- **THEN** `$nearby.avatars.ready()` is `true` and `$nearby.avatars.quick() is empty` holds

#### Scenario: Hidden by RLV
- **WHEN** a collar holds `shownearby`, `here` for `im:avatar` has the test `$nearby.avatars is empty`, and a message arrives while nobody else is in the region
- **THEN** the lookup fails at once, the test does not hold, and the operator log has a line with `here`, `$nearby.avatars` and `shownearby`

#### Scenario: No session
- **WHEN** a handler for `timer` has the test `$friends.quick() is empty`, or the test `$friends.quick() is not empty`, and its pace passes while there is no session
- **THEN** the test does not hold, and the operator log has no line

#### Scenario: A list that does not come
- **WHEN** a handler for `im:avatar` has the test `$groups is empty`, a message arrives before the grid has listed the avatar's groups, and the list does not come within 5 seconds
- **THEN** the test does not hold, and the operator log has the line of the failed lookup

#### Scenario: Must
- **WHEN** the test is `$groups.must() is not empty` and the list does not come within 5 seconds
- **THEN** the event is turned away, with a line in the operator log

#### Scenario: A list that is not known, under not
- **WHEN** a handler for `im:avatar` has the expression `not ( $nearby.avatars.quick() is empty )` and a message arrives before the simulator has listed the region's avatars
- **THEN** the expression does not hold

### Requirement: A time in a zone
`zone(ZONE)` after a value of the type `time` SHALL stand for that moment as a `localtime` in the time zone ZONE (see `bot-events`, "Local time", "Time zones" and "Summer time"), whose fields are read after it: `$ev.time.zone(SLT).hour`. For an absent time it SHALL be absent, and so SHALL its fields. A field of it SHALL stand wherever a value of that field's type may: in a test, in an expression and as a pause key.

#### Scenario: Once a day at eight
- **WHEN** `morning` for `timer` has the pace `1m`, the test `$ev.time.zone(SLT).hour == 8`, the pause period `1h` and the action `say Good morning`
- **THEN** the avatar says the line once a day, at the first of the handler's events from 08:00 by the time of Second Life on: after 16:00 UTC in December and after 15:00 UTC in July

#### Scenario: At night
- **WHEN** the host is set to `Europe/Warsaw`, and a handler for `im:avatar` has the expression `$ev.time.zone(local).hour >= 22 or $ev.time.zone(local).hour < 6`
- **THEN** it holds for a message that arrives at 2026-12-08 21:30:00 UTC, which is 22:30 there, and not for one at 12:00:00 UTC

#### Scenario: Working days
- **WHEN** the parameter `workdays` of the type `set<Weekday>` holds `mon`, `tue`, `wed`, `thu` and `fri`, and a handler for `im:avatar` has the test `$ev.time.zone(UTC).weekday in $params.workdays`
- **THEN** the test holds for a message of Tuesday 2026-12-08 and not for one of Saturday 2026-12-12

#### Scenario: A part as a pause key
- **WHEN** `greet` for `im:avatar` has the pause keys `$ev.sender` and `$ev.time.zone(UTC).day`, the pause period `1d` and the action `im $ev.sender hello`, and Jane Doe writes at 10:00 and at 15:00 UTC on 8 December and at 09:00 UTC on 9 December
- **THEN** she is answered at 10:00 on the 8th and at 09:00 on the 9th, and not at 15:00

#### Scenario: A moment other than the event's own
- **WHEN** a handler for `im` has the test `$ev.sent_at.zone(UTC).hour < 6`, and a message arrives that was stored at 2026-12-08 03:15:00 UTC while the avatar was offline
- **THEN** the test holds

#### Scenario: An absent moment
- **WHEN** the same handler is handed a message that was not stored, which has no `sent_at`
- **THEN** the test does not hold, and `$ev.sent_at.zone(UTC) is null` holds for it

### Requirement: How a zone is written
ZONE SHALL be written out between the brackets, with double quotes around it or without, and SHALL NOT be a `$` value. A ZONE that is no time zone SHALL be refused when the command that writes it is run, with an error naming it and the forms a zone has, and SHALL change nothing. `handler NAME show` SHALL give the zone as it was written, without quotes. In an expression, a value with `zone(ZONE)` SHALL be one word: its brackets are no brackets of the expression.

#### Scenario: With quotes and without
- **WHEN** `handler morning filter add $ev.time.zone("UTC").hour == 8` is run in a startup script
- **THEN** the test is the one `$ev.time.zone(UTC).hour == 8` gives, and `handler morning show` gives it so

#### Scenario: An offset as the zone
- **WHEN** `handler morning filter add $ev.time.zone(+01:00).hour == 8` is run
- **THEN** the test is added, and holds for an event at 07:15:00 UTC

#### Scenario: No such zone
- **WHEN** `handler morning filter add $ev.time.zone(Mars/Olympus).hour == 8` is run
- **THEN** the command is answered with an error naming `Mars/Olympus` and saying that a zone is `UTC`, `SLT`, `local`, an offset such as `+01:00` or a name such as `Europe/Warsaw`, and `morning` has no new test

#### Scenario: An offset that is none
- **WHEN** `handler morning filter add $ev.time.zone(+1).hour == 8` or the same with `zone(+24:00)` is run
- **THEN** the command is answered with an error naming the word and the form `+HH:MM`

#### Scenario: A value as the zone
- **WHEN** `handler morning filter add $ev.time.zone($params.tz).hour == 8` is run
- **THEN** the command is answered with an error saying that a zone is written out

#### Scenario: Nothing between the brackets
- **WHEN** `handler morning filter add $ev.time.zone().hour == 8` is run
- **THEN** the command is answered with an error saying that `zone()` takes a zone between its brackets

#### Scenario: A zone in an expression
- **WHEN** `handler night filter expression not ( $ev.time.zone(SLT).hour >= 6 and $ev.time.zone(SLT).hour < 22 )` is run
- **THEN** the filter has one entry of two tests, and `show` gives it as it was written

#### Scenario: A zone in a pause key and in an action
- **WHEN** `handler greet pause key $ev.time.zone(Nowhere).day` or `handler greet action say $ev.time.zone(Nowhere).hour` is run
- **THEN** each is answered with the error for a zone that is none

### Requirement: What zone() may follow, and what may follow it
`zone()` after a value of any type but `time` SHALL be refused by `enable`, with an error naming the type and `time`. One field of a `localtime` MAY follow it, and nothing after that field but `into<T>()` (see "What may follow a cast"): any other method, a second `zone()` and a field no `localtime` has SHALL each be refused by `enable`. A `time` SHALL have no fields of its own: a part read off it without `zone()` SHALL be refused by `enable` with an error naming `zone()`.

#### Scenario: Not a time
- **WHEN** a handler for `im` has the test `$ev.text.zone(UTC).hour == 8` and is enabled
- **THEN** `enable` is answered with an error naming `string` and `time`

#### Scenario: A part without a zone
- **WHEN** a handler for `timer` has the test `$ev.time.hour == 8` and is enabled
- **THEN** `enable` is answered with an error saying that a `time` has no `hour` and naming `zone()`, as in `$ev.time.zone(UTC).hour`

#### Scenario: No such part
- **WHEN** a handler for `timer` has the test `$ev.time.zone(UTC).week == 50` and is enabled
- **THEN** `enable` is answered with an error naming `week` and `localtime`

#### Scenario: A zone of a local time
- **WHEN** a handler for `timer` has the test `$ev.time.zone(UTC).zone(SLT).hour == 8` and is enabled
- **THEN** `enable` is answered with an error naming `localtime` and `time`

#### Scenario: After a part
- **WHEN** a handler for `timer` has the test `$ev.time.zone(UTC).hour.minute == 8` or the test `$ev.time.zone(UTC).quick() is null`, and is enabled
- **THEN** `enable` is answered with an error naming the step that does not follow

#### Scenario: A part as a float
- **WHEN** a handler for `timer` has the test `$ev.time.zone(UTC).hour.into<float>() < 8.5` and is enabled
- **THEN** `enable` succeeds

### Requirement: A local time as a whole
A `localtime` without a field after it SHALL be taken by `is null` and `is not null` and by nothing else: `enable` SHALL refuse it on either side of any other test, as a pause key and as an argument of an action, with an error naming `localtime`. Its parts SHALL be compared as values of their types are: an `int` with `==`, `!=`, `<`, `<=`, `>` and `>=`, and a `Weekday`, which has no order, with `==`, `!=`, `in` and `not in`.

#### Scenario: Compared as a whole
- **WHEN** a handler for `im` has the test `$ev.time.zone(UTC) == $ev.sent_at.zone(UTC)` and is enabled
- **THEN** `enable` is answered with an error naming `localtime`, and with `$ev.time.zone(UTC).day == $ev.sent_at.zone(UTC).day` it succeeds

#### Scenario: As a pause key or an argument
- **WHEN** a handler for `im:avatar` has the pause key `$ev.time.zone(UTC)`, or the action `im $ev.sender $ev.time.zone(UTC)`, and is enabled
- **THEN** `enable` is answered with an error naming `localtime`

#### Scenario: An hour written as a word
- **WHEN** a handler for `timer` has the test `$ev.time.zone(UTC).hour == eight` and is enabled
- **THEN** `enable` is answered with an error naming `eight` and `int`

#### Scenario: A weekday has no order
- **WHEN** a handler for `timer` has the test `$ev.time.zone(UTC).weekday < sat` and is enabled
- **THEN** `enable` is answered with an error saying that a `Weekday` has no order

### Requirement: Time zones a build has
An `rslbot` built without the feature `timezones` (see `workspace-crates`) SHALL read `UTC` and an offset, and no other zone: `SLT`, `local` and a named zone SHALL be refused when the command that writes them is run, with an error naming the feature and the two forms the build reads. A build with the feature SHALL refuse `local` in the same way where the host names no zone the database has, with an error saying so.

#### Scenario: Without the feature
- **WHEN** `rslbot` was built without `timezones` and `handler morning filter add $ev.time.zone(SLT).hour == 8` is run, or the same with `zone(local)` or `zone(Europe/Warsaw)`
- **THEN** each command is answered with an error naming `timezones`, `UTC` and an offset such as `-08:00`, and `morning` has no new test

#### Scenario: What it still reads
- **WHEN** the same build is given `handler morning filter add $ev.time.zone(-08:00).hour == 8` and `handler morning filter add $ev.time.zone(UTC).weekday == mon`
- **THEN** both tests are added, and hold as in a default build

#### Scenario: A startup script in such a build
- **WHEN** the startup script of that build has a handler with a test on `$ev.time.zone(SLT).hour`
- **THEN** the command is refused as any command of the script that is refused is, and the handler has no such test

### Requirement: A variable as a value
`$params.NAME`, `$globals.NAME`, `$parent.params.NAME` and `$locals.NAME` SHALL stand for the value of a variable that is neither a list nor a set, with the variable's type, wherever a value of that type may stand. Nothing SHALL follow the name but `lower()` after a `string`, `count()` after a list or a set, `into<T>()` after a variable that is neither a list nor a set, and a field after an `Avatar`, an `Object` or a `Group` (see "An avatar, an object or a group kept in a variable, with a field"), with what may follow each. A variable that is a list or a set SHALL be no value for a command or a pause key, and `enable` SHALL refuse it there; its count is one (see "The count of a list").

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

#### Scenario: A local as a value
- **WHEN** `greet` for `im:avatar` has the action `local who type Avatar`, `local who set $ev.sender` and `im $locals.who hello`, and Jane Doe sends a message
- **THEN** Jane Doe receives `hello`

### Requirement: The count of a list
`count()` SHALL stand for how many values a list holds, as an `int`, a value counted as often as it is held: after a variable that is a list or a set, as `$params.NAME.count()`, `$globals.NAME.count()` and `$parent.params.NAME.count()`, and after a list of values in a path of `$ev` or `$me`. It SHALL stand wherever an `int` may: on either side of a test, in a pause key and as a value of a command. A list that holds nothing SHALL count `0`; the count of an absent list SHALL be absent.

#### Scenario: Until twenty have written
- **WHEN** `greet` for `im:avatar` has the parameter `seen` of the type `set<Avatar>`, the tests `$ev.sender not in $params.seen` and `$params.seen.count() < 20`, and the commands `im $ev.sender hello` and `handler this param seen add $ev.sender`
- **THEN** the twentieth avatar to write is greeted and the twenty-first is not

#### Scenario: Many permissions at once
- **WHEN** `greedy` for `request:script` has the test `$ev.permissions.count() > 2` and the action `decline $ev`, and a script asks for four permissions in one request
- **THEN** the request is declined, and one that asks for two is left waiting

#### Scenario: Held twice by a list
- **WHEN** the global `words` of the type `list<string>` holds `yes`, `no` and `yes`
- **THEN** the test `$globals.words.count() == 3` holds

#### Scenario: A set that holds nothing
- **WHEN** the parameter `seen` of the type `set<Avatar>` holds nothing
- **THEN** `$params.seen.count() == 0` holds, as `$params.seen is empty` does, and `handler greet enable` asks `seen` for no value

#### Scenario: A count on the right
- **WHEN** `door` has the parameter `room` of the type `int` with the value `5`, the global `guests` of the type `set<Avatar>` holds five avatars, and `door` has the test `$params.room > $globals.guests.count()`
- **THEN** `enable` succeeds and the test does not hold; it holds once one of the five is removed

#### Scenario: Of the handler depended on
- **WHEN** `greet:full` for `im:avatar` has the test `$parent.params.seen.count() >= 20` and the action `im $ev.sender "come back tomorrow"`, and the set `seen` of `greet` holds twenty avatars
- **THEN** the test holds

#### Scenario: Kept in a number
- **WHEN** `tally` for `im:avatar` has the parameter `n` of the type `int` and the action `handler this param n set $globals.guests.count()`, and the set `guests` holds five avatars
- **THEN** after a firing `n` is `5`, and `enable` asked `n` for no value

#### Scenario: A list an event may lack
- **WHEN** a handler for `request` has the test `$ev.permissions.count() >= 0`, and Jane Doe offers the avatar a teleport
- **THEN** the test does not hold, since a teleport offer has no `permissions`

#### Scenario: In a message
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender $params.seen.count()` and is enabled
- **THEN** `enable` is answered with an error naming `int` and `string`, as for any number in a text

### Requirement: What count() may follow
`count()` after anything but a list of values SHALL be refused by `enable`, with an error that names the type and says that `count()` is for a list and a set: a text, a number, a record and a variable that is neither a list nor a set among them. Nothing SHALL follow `count()` but `into<T>()` (see "What may follow a cast"). After a list the bot keeps (`$friends`, `$groups` and `$nearby.avatars`) it stands as "The count of a list the bot keeps" says.

#### Scenario: The length of a text
- **WHEN** a handler for `im` has the test `$ev.text.count() > 100` and is enabled
- **THEN** `enable` is answered with an error naming `string`, and saying that `count()` is for a list and a set

#### Scenario: A variable that is no list
- **WHEN** `greet` has the parameter `message` of the type `string` and the test `$params.message.count() > 0`, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `message` and `string`

#### Scenario: A record
- **WHEN** a handler for `im:avatar` has the test `$ev.sender.count() == 1` and is enabled
- **THEN** `enable` is answered with an error naming `Avatar`

#### Scenario: After count in a path
- **WHEN** a handler for `request:script` has the test `$ev.permissions.count().lower() == 2` and is enabled
- **THEN** `enable` is answered with an error saying that nothing follows `count()` but `into<T>()`

#### Scenario: After count of a variable
- **WHEN** `handler greet filter add $params.seen.count().x > 1` is run
- **THEN** the command is answered with an error saying that nothing follows `count()` but `into<T>()`

#### Scenario: After lower
- **WHEN** a handler has the test `$ev.text.lower().count() > 3` and is enabled
- **THEN** `enable` is answered with an error saying that nothing follows `lower()` but `into<T>()`

#### Scenario: A list the bot keeps
- **WHEN** `handler greet filter add $friends.count() > 10` is run and `greet` is enabled
- **THEN** both succeed

#### Scenario: A method that is none
- **WHEN** `handler greet filter add $ev.permissions.size() > 2` is run
- **THEN** the command is answered with an error that lists the methods, `count()` among them

#### Scenario: After count of a list the bot keeps
- **WHEN** `handler greet filter add $friends.count().name == x` is run and `greet` is enabled
- **THEN** `enable` is answered with an error saying that nothing follows `count()` but `into<T>()`

### Requirement: An avatar kept in a variable
A variable of the type `Avatar` SHALL be compared as the avatar it was written as is: by its UUID, or by its name as "An avatar compared by name" says. A command that asks for an avatar SHALL be handed that UUID, or that name as it is handed a name written out. `enable` SHALL refuse it as a value of a pause key and of `pause start`, since an avatar kept by name has no UUID to tell pauses by.

#### Scenario: The owner by name
- **WHEN** `relay` for `im:avatar` has the parameter `boss` of the type `Avatar`, set with `handler relay param boss set "Jane Doe"`, the test `$ev.sender != $params.boss` and the action `im $params.boss $ev.text`
- **THEN** John Roe's message is sent on to Jane Doe, as `im "Jane Doe"` would send it, and her own is not

#### Scenario: The owner by UUID
- **WHEN** `boss` is set to Jane Doe's UUID
- **THEN** the test is decided with no lookup of a name, and the message goes to that UUID

#### Scenario: As a pause key
- **WHEN** `relay` has the pause key `$params.boss` and `handler relay enable` is run
- **THEN** the command is answered with an error naming `$params.boss` and saying that an avatar kept in a variable is no pause key

### Requirement: A position kept in a variable
A variable of the type `Vector` SHALL stand where a command takes a position as one value: as POSITION of `tp` (see "The place of an action's teleport"). No test SHALL compare it, and no field SHALL be read off it.

#### Scenario: A place to go
- **WHEN** `club` has the parameter `spot` of the type `Vector`, set with `handler club param spot set 128 128 25`, and the action `tp $params.spot Club`
- **THEN** a firing teleports the avatar to 128, 128, 25 in `Club`

#### Scenario: Moved while the handler is enabled
- **WHEN** `handler club param spot set 60 200 30` is run while `club` is enabled
- **THEN** the next firing teleports the avatar to 60, 200, 30 in `Club`

#### Scenario: A position in a test
- **WHEN** `club` has the test `$params.spot == $me.state.position` and is enabled
- **THEN** `enable` is answered with an error naming `Vector`

### Requirement: A value in braces
`${`, a value without its `$`, and `}` SHALL stand for that value wherever the value written with `$` may stand: in a filter test, a pause key and an action, and for a list the bot keeps where one may stand. The braces SHALL hold the whole argument. An argument that starts with `${` and is no such value, or has anything after its `}`, SHALL be an error when the command is run.

#### Scenario: The same value
- **WHEN** `greet` for `im:avatar` has the action `im ${ev.sender} ${params.message}` and its parameter `message` is `back in an hour`
- **THEN** Jane Doe, who sends the avatar `hi`, receives the one message `back in an hour`, as with `im $ev.sender $params.message`

#### Scenario: A list the bot keeps
- **WHEN** `handler friends_tp filter add ${ev.sender} in ${friends}` is run and `friends_tp`, which is for `request:tp`, is enabled
- **THEN** both succeed, and the test holds for a teleport offer of a friend and for no other

#### Scenario: Something after the brace
- **WHEN** `handler help filter add ${ev.text}.lower() contains help` is run
- **THEN** the command is answered with an error naming `${ev.text}.lower()` and saying that the braces hold the whole value

#### Scenario: Braces around no value
- **WHEN** `handler greet action say ${hello}` is run
- **THEN** the command is answered with an error naming `${hello}`, and saying what a value is

#### Scenario: Braces in an expression
- **WHEN** `handler help filter expression not ( ${ev.text.lower()} contains help )` is run
- **THEN** the filter has one entry of one test, on `$ev.text.lower()`

### Requirement: Arguments of a method
Between the brackets of a method in braces the arguments SHALL be separated by commas, and the spaces and tabs around each left out. An argument that starts with `$` SHALL be a value; any other a word written out, between double quotes or without, with `\"` and `\\` inside the quotes. A method SHALL be given as many arguments as it takes, each of the kind it asks for: `zone()` takes one, written out; `find()` and `find_quick()` take two, a field written out and a value that is written out or a `$` value (see "The arguments of find()"); `by_name()`, `by_uuid()` and `lookup()` take one, written out or a `$` value (see "The argument of a lookup of the grid" and "The objects nearby, looked up"); `scan()` takes one, a distance written out or a `$` value, or none (see "The objects within a distance, as written"); and every other method none. Any other call SHALL be refused when the command is run.

#### Scenario: A quoted zone with blanks around it
- **WHEN** a startup script has the line `handler morning filter add ${ev.time.zone( "UTC" ).hour} == 8`
- **THEN** the test is the one `$ev.time.zone(UTC).hour == 8` gives

#### Scenario: Blanks need braces
- **WHEN** a startup script has the line `handler morning filter add $ev.time.zone( UTC ).hour == 8`
- **THEN** the line is refused and `morning` has no new test, as before

#### Scenario: One argument too many
- **WHEN** `handler morning filter add '${ev.time.zone(UTC, SLT).hour}' == 8` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that `zone()` takes one zone

#### Scenario: A method that takes none
- **WHEN** `handler help filter add '${ev.text.lower(x)}' contains help` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that `lower()` takes no argument

#### Scenario: A value as the zone, in braces
- **WHEN** `handler morning filter add '${ev.time.zone($params.tz).hour}' == 8` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that a zone is written out

#### Scenario: Brackets left open
- **WHEN** `handler morning filter add '${ev.time.zone(UTC.hour}' == 8` is run with `rslbot ctl`
- **THEN** the command is answered with an error naming the value and the bracket that is not closed

#### Scenario: Two arguments, one of them a value
- **WHEN** a startup script has the line `handler fetch filter add ${nearby.avatars.find( name , $ev.text )} is not null`
- **THEN** the test is the one `${nearby.avatars.find(name, $ev.text)} is not null` gives

#### Scenario: A comma between quotes
- **WHEN** a startup script has the line `handler club filter add ${groups.find(name, "Builders, Inc")} is not null`
- **THEN** `find()` has two arguments, and the second is the text `Builders, Inc`

#### Scenario: Three arguments
- **WHEN** `handler club filter add '${groups.find(name, Builders, Inc)}' is not null` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that `find()` takes a field and a value

#### Scenario: A name with a blank
- **WHEN** a startup script has the line `handler relay filter add ${grid.avatars.by_name( "Jane Doe" )} in $friends`
- **THEN** the test is the one `${grid.avatars.by_name("Jane Doe")} in $friends` gives

#### Scenario: A distance with blanks around it
- **WHEN** a startup script has the line `handler near filter add ${nearby.objects.scan( 64 ).count()} > 0`
- **THEN** the test is the one `${nearby.objects.scan(64).count()} > 0` gives

#### Scenario: Two calls with an argument each
- **WHEN** a startup script has the line `handler radio action touch ${nearby.objects.scan( 64 ).by_name( "Radio box" )}`
- **THEN** the action is the one `touch ${nearby.objects.scan(64).by_name("Radio box")}` gives

### Requirement: Casting a value
`into<T>()` after a value SHALL stand for that value as one of the type T, for the pairs of types "The casts" gives. It SHALL follow a `$` value only, written with braces or without; after a word written out it is part of the word. The result SHALL stand wherever a value of the type T may: on either side of a test, in a pause key, as an argument of a command and as a value an action writes into a variable. A lazy value SHALL be read as `get()` reads it before it is cast.

#### Scenario: A sum counted as a number
- **WHEN** the global `total` of the type `int` is `100`, `tally` for `money:received` has the action `global total add $ev.amount.into<int>()`, and Jane Doe pays the avatar L$250
- **THEN** `global total show` gives `350`

#### Scenario: A number in a message
- **WHEN** `thanks` for `money:received` has the action `say Received $ev.amount.into<string>()` and Jane Doe pays the avatar L$250
- **THEN** the avatar says `Received 250` in local chat, where `say Received $ev.amount` is refused by `enable`

#### Scenario: In a test
- **WHEN** `big` for `money:received` has the parameter `limit` of the type `int` with the value `100` and the test `$ev.amount.into<int>() > $params.limit`
- **THEN** the test holds for a payment of L$250 and not for one of L$50

#### Scenario: In a pause key
- **WHEN** `handler tally pause key $ev.amount.into<int>()` is run and `tally`, which is for `money:received`, is enabled
- **THEN** both succeed, and the key is an `int`

#### Scenario: After a word written out
- **WHEN** a handler has the action `say 5.into<string>()` and fires
- **THEN** the avatar says `5.into<string>()` in local chat

#### Scenario: A lazy value
- **WHEN** a handler for `im:avatar` has the test `$ev.sender.display_name.into<int>() > 5` and Jane Doe, whose display name the bot does not know, sends the avatar a message
- **THEN** the bot asks for her names before the test is read, as for `$ev.sender.display_name.get()`

### Requirement: The casts
`into<T>()` SHALL turn an `int` into a `float` and a `float` into an `int`; an `amount` into an `int` and an `int` into an `amount`; an `int`, a `float`, an `amount`, a `uuid` and a `duration` into a `string`, which SHALL be what `handler NAME show` writes for the value; and a `string` into an `int`, a `float` and a `uuid`, read as a word written out of that type is read. A `float` SHALL give the whole number towards zero, and an `int` the nearest `float`. It SHALL turn a `string` and a `uuid` into an `Avatar`, into a `Group` and into an `Object` by a lookup, the three casts that wait (see "Casting into an avatar", "Casting into a group" and "Casting into an object").

#### Scenario: A whole number as a float
- **WHEN** a handler has the parameter `floor` of the type `int` with the value `25` and the test `$me.state.position.z > $params.floor.into<float>()`
- **THEN** the test holds while the avatar stands at a height of 30.5 metres and not at 20 metres, where the test without the cast is refused by `enable`

#### Scenario: A float as a whole number
- **WHEN** the avatar stands at a height of 25.9 metres and a handler has the action `say $me.state.position.z.into<int>().into<string>()`
- **THEN** the avatar says `25`; at a height of -0.5 metres it says `0`

#### Scenario: A number into a sum
- **WHEN** `refund` for `im:avatar` has the parameter `sum` of the type `int` with the value `10` and the action `pay $params.sum.into<amount>() avatar $ev.sender`
- **THEN** a firing pays the sender L$10

#### Scenario: Numbers, a UUID and a span as text
- **WHEN** a handler has the parameters `n`, an `int` of `-3`, `f`, a `float` of `100.5`, and `wait`, a `duration` of `90m`, and the action `say $params.n.into<string>() $params.f.into<string>() $params.wait.into<string>() $ev.sender.uuid.into<string>()`
- **THEN** the avatar says `-3`, `100.5`, the span as `handler NAME param wait show` gives it and the sender's UUID in its 36 characters, with single spaces between them

#### Scenario: A text as a number
- **WHEN** a handler for `im:avatar` has the test `$ev.text.into<int>() >= 18`
- **THEN** the test holds for the message `21` and not for the message `7`

#### Scenario: A text as a float
- **WHEN** a handler for `im:avatar` has the test `$ev.text.into<float>() < $me.state.position.z`
- **THEN** the test holds for the message `-0.5` while the avatar stands at a height of 25 metres

#### Scenario: A text as a UUID
- **WHEN** a handler for `im:avatar` has the test `$ev.text.into<uuid>() == $me.uuid`
- **THEN** the test holds for a message that is the UUID of the bot's avatar, written out, and for no other

#### Scenario: A text as an avatar
- **WHEN** a handler for `im:avatar` has the action `im $ev.text.into<Avatar>() "you were asked for"` and John Roe sends it `Jane Doe`
- **THEN** Jane Doe receives `you were asked for`

#### Scenario: A text as a group
- **WHEN** a handler for `im:avatar` has the test `$ev.text.into<Group>() in $groups`
- **THEN** the test holds for a message that is the name of a group the avatar is in, and for no other

#### Scenario: A text as an object
- **WHEN** a handler for `im:avatar` has the action `touch $ev.text.into<Object>()` and John Roe sends it `Radio box`
- **THEN** the avatar touches the nearest object of that name

### Requirement: A value that does not convert
Where a value cannot be given as a T, `into<T>()` SHALL give null: a `string` that does not read as the type, an `int` below 0 or above 2147483647 into an `amount`, and a `float` that is no number or beyond what an `int` holds. The cast of null SHALL be null. A test on such a value SHALL NOT hold and a firing that needs it SHALL be given up, as for any absent value (see "A test on an absent value" and "An absent value in a firing").

#### Scenario: A text that is no number
- **WHEN** a handler for `im:avatar` has the test `$ev.text.into<int>() >= 18` and receives the message `hello`
- **THEN** the test does not hold, and nothing is written to the operator log

#### Scenario: Asked whether it converts
- **WHEN** a handler for `im:avatar` has the test `$ev.text.into<uuid>() is null`
- **THEN** the test holds for the message `hello` and not for a message that is a UUID

#### Scenario: A sum below nothing
- **WHEN** `refund` has the parameter `sum` of the type `int` with the value `-5`, the action `pay $params.sum.into<amount>() avatar $ev.sender`, and fires
- **THEN** nothing is paid, and the operator log has a line naming `refund` and `$params.sum.into<amount>()`

#### Scenario: A text read as it is
- **WHEN** a handler for `im:avatar` has the test `$ev.text.into<float>() > 0` and receives the message `1e3`, the message ` 5` with a space in front, or the message `5 apples`
- **THEN** the test holds for none of the three

#### Scenario: The cast of an absent value
- **WHEN** a handler for `money` has the test `$ev.balance.into<string>() == 0` and a transaction arrives that reports no balance
- **THEN** the test does not hold

### Requirement: A cast that is refused
A T that is no type, and `into` without `<T>` or with an argument, SHALL be refused when the command that writes it is run, with an error naming it. A cast between two types that "The casts" does not give, one of a type to itself among them, SHALL be refused by `enable`, with an error naming both types and the casts there are; so SHALL the cast of a record, and of a list or a set, a variable that is one among them.

#### Scenario: No such type
- **WHEN** `handler big filter add $ev.amount.into<number>() > 5` is run
- **THEN** the command is answered with an error naming `number`, and `big` has no new test

#### Scenario: No type at all
- **WHEN** `handler big filter add $ev.amount.into() > 5` or the same with `into<int>` and no brackets is run
- **THEN** each is answered with an error saying that a cast is written `into<T>()`

#### Scenario: A record as text
- **WHEN** a handler for `im:avatar` has the action `say $ev.sender.into<string>()` and is enabled
- **THEN** `enable` is answered with an error naming `Avatar` and `string`, and listing the casts

#### Scenario: A cast that needs a lookup
- **WHEN** a handler for `im:object` has the test `$ev.text.into<Experience>() is null` and is enabled
- **THEN** `enable` is answered with an error naming `string` and `Experience`

#### Scenario: A type into itself
- **WHEN** a handler for `money` has the test `$ev.amount.into<amount>() > 5` and is enabled
- **THEN** `enable` is answered with an error naming `amount` twice

#### Scenario: A set
- **WHEN** `tp` has the parameter `trusted` of the type `set<Avatar>` and the action `say $params.trusted.into<string>()`, and `handler tp enable` is run
- **THEN** the command is answered with an error naming `set<Avatar>` and `string`

### Requirement: What may follow a cast
What follows `into<T>()` SHALL be what may follow a value of the type T: `lower()` after `into<string>()`, another `into<T>()`, after `into<Avatar>()` the methods of a lazy value and the fields of an `Avatar`, after `into<Group>()` those methods and the fields of a `Group`, and after `into<Object>()` those methods and the fields of an `Object`. `into<T>()` itself MAY follow every step whose value has a type it casts: a field, a method of a lazy field, `lower()`, `count()` and a field of a `localtime` among them.

#### Scenario: The count of a set in a message
- **WHEN** `greet` has the parameter `seen` of the type `set<Avatar>`, which holds three avatars, and the action `say $params.seen.count().into<string>() so far`
- **THEN** the avatar says `3 so far`

#### Scenario: The hour in a message
- **WHEN** a handler for `timer` has the action `say It is $ev.time.zone(SLT).hour.into<string>() o'clock` and fires at 08:15 in that zone
- **THEN** the avatar says `It is 8 o'clock`

#### Scenario: One cast after another
- **WHEN** a handler for `money:received` has the action `say $ev.amount.into<int>().into<float>().into<string>()` and Jane Doe pays the avatar L$250
- **THEN** the avatar says `250`

#### Scenario: lower() after a cast to text
- **WHEN** a handler has the test `$ev.sender.uuid.into<string>().lower() starts 0a0a` and is enabled
- **THEN** `enable` succeeds

#### Scenario: A field after a cast
- **WHEN** a handler for `money` has the test `$ev.amount.into<int>().x > 5` and is enabled
- **THEN** `enable` is answered with an error saying that an `int` has no fields

#### Scenario: A cast after a lookup
- **WHEN** a handler has the action `im $ev.sender $ev.text.into<Avatar>().uuid.into<string>()` and John Roe sends it `Jane Doe`
- **THEN** John Roe receives Jane Doe's UUID

#### Scenario: A field after a cast into a group
- **WHEN** a handler has the action `im $ev.sender $ev.text.into<Group>().name` and John Roe sends it `builders`
- **THEN** John Roe receives `Builders`

#### Scenario: A field after a cast into an object
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender $ev.text.into<Object>().owner.name` and is enabled
- **THEN** `enable` succeeds

### Requirement: A braced value as show gives it
`handler NAME show` SHALL give a value in the form that reads as the same value. A value with no call that needs braces SHALL be given without them, though it was written in them: the zone of a `zone()` without its quotes and without the blanks around it, and `into<T>()` as it was written. A value with a `find()` or a `find_quick()` SHALL be given in braces, with a comma and a space between the two arguments, FIELD without quotes, a VALUE that was written out between double quotes, with `\"` and `\\` inside them, and a VALUE that is a `$` value as that value is given. A value with a `by_name()`, a `by_uuid()` or a `lookup()` SHALL be given in braces, with its argument as the VALUE of a `find()` is given, and with the `scan()` before it as written below. A value with a `scan()` that has a distance SHALL be given in braces, a distance that was written out without quotes; a `scan()` without one is given as it was written. A template SHALL be given as `$"TEXT"`, though it was written in braces: with `\"` and `\\` for a double quote and a backslash of its text, `\$` for a `$` of its text that stands before a `{`, and each value in braces as that value is given. A kept template SHALL be given as `$$` and its variable.

#### Scenario: Braces and blanks
- **WHEN** a startup script has the line `handler morning filter add ${ev.time.zone( "UTC" ).hour} == 8` and `handler morning show` is run
- **THEN** the test is shown as `$ev.time.zone(UTC).hour == 8`

#### Scenario: A cast
- **WHEN** `handler thanks action say Received ${ev.amount.into<string>()}` and `handler thanks show` are run
- **THEN** the action is shown as `say Received $ev.amount.into<string>()`

#### Scenario: A search
- **WHEN** a startup script has the line `handler club filter add ${groups.find( "name",Builders )} is not null` and `handler club show` is run
- **THEN** the test is shown as `${groups.find(name, "Builders")} is not null`

#### Scenario: A search for a value
- **WHEN** `fetch` has the action `im ${nearby.avatars.quick().find_quick(name, $ev.text)} "you are wanted"` and `handler fetch show` is run
- **THEN** the action is shown as it was written, and reads again as the same action

#### Scenario: A field after a search
- **WHEN** a handler has the test `${groups.find(name, "Builders, Inc").uuid} == $ev.group.uuid` and `handler NAME show` is run
- **THEN** the test is shown as it was written

#### Scenario: A lookup of the grid
- **WHEN** a startup script has the line `handler relay filter add ${grid.avatars.by_name( jane.doe ).must()} in $friends` and `handler relay show` is run
- **THEN** the test is shown as `${grid.avatars.by_name("jane.doe").must()} in $friends`

#### Scenario: A cast into an avatar
- **WHEN** `relay` has the action `im ${ev.text.into<Avatar>().must()} hello` and `handler relay show` is run
- **THEN** the action is shown as `im $ev.text.into<Avatar>().must() hello`

#### Scenario: A lookup of a group
- **WHEN** a startup script has the line `handler club filter add $ev.group == ${grid.groups.by_name( Builders ).must()}` and `handler club show` is run
- **THEN** the test is shown as `$ev.group == ${grid.groups.by_name("Builders").must()}`

#### Scenario: A cast into a group
- **WHEN** `club` has the test `$ev.group == ${params.name.into<Group>().must()}` and `handler club show` is run
- **THEN** the test is shown as `$ev.group == $params.name.into<Group>().must()`

#### Scenario: A scan with a distance
- **WHEN** a startup script has the line `handler radio action touch ${nearby.objects.scan( "64" ).find(name, "Radio box")}` and `handler radio show` is run
- **THEN** the action is shown as `touch ${nearby.objects.scan(64).find(name, "Radio box")}`

#### Scenario: A list of the objects within a distance
- **WHEN** `near` has the test `$ev.sender in ${nearby.objects.scan($params.reach).quick()}` and `handler near show` is run
- **THEN** the test is shown as it was written

#### Scenario: A lookup of an object
- **WHEN** a startup script has the line `handler radio action touch ${nearby.objects.scan( 64 ).by_name( Bench )}` and `handler radio show` is run
- **THEN** the action is shown as `touch ${nearby.objects.scan(64).by_name("Bench")}`

#### Scenario: A cast into an object
- **WHEN** `radio` has the action `touch ${params.box.into<Object>().must()}` and `handler radio show` is run
- **THEN** the action is shown as `touch $params.box.into<Object>().must()`

#### Scenario: A template
- **WHEN** a startup script has the line `handler greet action im $ev.sender ${"Hello, ${ ev.sender.name }! \${x} \"hi\""}` and `handler greet show` is run
- **THEN** the action is shown as `im $ev.sender $"Hello, ${ev.sender.name}! \${x} \"hi\""`

#### Scenario: A value with a quoted argument in a template
- **WHEN** `greet` has the action `say $"to ${grid.avatars.by_name(\"Jane Doe\").uuid}"` and `handler greet show` is run
- **THEN** the action is shown as it was written

#### Scenario: A kept template
- **WHEN** `greet` has the action `im $ev.sender ${$params.message_template}` and `handler greet show` is run
- **THEN** the action is shown as `im $ev.sender $$params.message_template`

### Requirement: The count of a list the bot keeps
`count()` after `$friends`, `$groups` or `$nearby.avatars`, alone or after `quick()`, `get()` or `must()`, SHALL stand for how many elements the list holds as the bot knows it when the value is read: an `int`, wherever an `int` may stand. The list SHALL be read as on the right of `in`: waited for without a method and with `get()`, not with `quick()`, and with `must()` the event is turned away where it does not come. Where the bot does not know the list, the count SHALL be null.

#### Scenario: A crowd
- **WHEN** `busy` for `im:avatar` has the test `$nearby.avatars.count() >= 10` and the action `im $ev.sender "not now"`
- **THEN** the test holds for a message while ten other avatars are in the region, and not while nine are

#### Scenario: In a message
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender $nearby.avatars.count().into<string>() here` and three other avatars are in the region
- **THEN** the sender receives `3 here`

#### Scenario: Waited for
- **WHEN** a handler for `im:avatar` has the test `$groups.count() > 0`, a message arrives after a login and before the grid has listed the avatar's groups, and the list comes a second later with `Builders` in it
- **THEN** the test holds once the list has come, and the handler acts on the message

#### Scenario: As it is
- **WHEN** the test is `$groups.quick().count() >= 0` and the message arrives before the grid has listed the avatar's groups
- **THEN** the test does not hold at once, and nothing is waited for

#### Scenario: A list that does not come
- **WHEN** the test is `$groups.count() >= 0` and the grid does not list the avatar's groups within 5 seconds of the message
- **THEN** the test does not hold, and the operator log has the line of the failed lookup of `$groups`

#### Scenario: Must
- **WHEN** the test is `$groups.must().count() >= 0` and the list does not come within 5 seconds
- **THEN** the event is turned away, with a line in the operator log

#### Scenario: No friends
- **WHEN** the avatar has no friend and a handler for `im:avatar` has the test `$friends.count() == 0`
- **THEN** the test holds, as `$friends is empty` does

#### Scenario: In a pause key
- **WHEN** `handler busy pause key $nearby.avatars.count()` is run and `busy` is enabled
- **THEN** both succeed, and the key is an `int`

#### Scenario: A count is no list
- **WHEN** `handler tp filter add $ev.sender in $friends.count()` is run
- **THEN** the command is answered with an error saying that `count()` gives an `int`, and that the right of `in` is a list

### Requirement: Finding an element of a list
`find(FIELD, VALUE)` after a list of records SHALL stand for the first element whose field FIELD equals VALUE, as `==` compares the two, and for null where there is none. The lists the bot keeps are such lists, alone or after `quick()`, `get()` or `must()`, read as "The count of a list the bot keeps" says and in the order of `value-lists`, "The order of a kept list". An element whose field is absent SHALL NOT match. The result SHALL have the elements' type and stand wherever a value of it may.

#### Scenario: Someone named in a message
- **WHEN** `fetch` for `im:avatar` has the test `${nearby.avatars.find(name, $ev.text)} is not null` and the action `im ${nearby.avatars.find(name, $ev.text)} "you are wanted"`, Jane Doe is in the region, and John Roe sends the avatar the message `Jane Doe`
- **THEN** Jane Doe receives `you are wanted`

#### Scenario: Nobody of that name
- **WHEN** John Roe sends `fetch` the message `Nobody Here`
- **THEN** the test does not hold, and `${nearby.avatars.find(name, $ev.text)} is null` holds for that message

#### Scenario: A group by its name
- **WHEN** the avatar is in the group `Builders` and a handler for `im:avatar` has the action `im $ev.sender ${groups.find(name, "Builders").uuid.into<string>()}`
- **THEN** the sender receives the UUID of `Builders`

#### Scenario: Letter for letter
- **WHEN** John Roe sends `fetch` the message `jane doe`
- **THEN** the test does not hold, as `$ev.sender.name == "jane doe"` does not for a message of Jane Doe

#### Scenario: By UUID
- **WHEN** a handler for `im:avatar` has the test `${friends.find(uuid, $ev.sender.uuid)} is not null`
- **THEN** the test holds for a message of a friend and of no other, as `$ev.sender in $friends` does

#### Scenario: Compared with another value
- **WHEN** a handler for `im:avatar` has the test `${nearby.avatars.find(name, "Jane Doe")} == $ev.sender`
- **THEN** the test holds for a message of Jane Doe while she is in the region, and for none of John Roe

#### Scenario: A list the bot does not know
- **WHEN** a handler has the test `${groups.quick().find(name, "Builders")} is null` and a message arrives before the grid has listed the avatar's groups
- **THEN** the test holds at once, and nothing is waited for

#### Scenario: In a pause key
- **WHEN** `handler fetch pause key ${nearby.avatars.find(name, $ev.text)}` is run and `fetch` is enabled
- **THEN** both succeed, and the key is an `Avatar`, as `$ev.sender` is

### Requirement: The arguments of find()
FIELD SHALL be the name of one field of the list's elements, written out, between double quotes or without. VALUE SHALL be a word written out, read as the type of that field's value, or a `$` value whose type fits it. A VALUE that is a `$` value SHALL be read when the search is made, a lazy one as `get()` reads it, with its lookup made first as that of any value. Where VALUE is null, the search SHALL give null and SHALL wait for no list and for no name.

#### Scenario: A field in quotes
- **WHEN** a handler has the test `${groups.find("name", "Builders")} is not null`
- **THEN** the test is the one `${groups.find(name, "Builders")} is not null` gives

#### Scenario: A word read as the field's type
- **WHEN** a handler has the test `${friends.find(uuid, 11111111-2222-3333-4444-555555555555)} is not null` and is enabled
- **THEN** `enable` succeeds, and the test holds while the avatar of that UUID is a friend

#### Scenario: A value that is looked up first
- **WHEN** a handler for `im:avatar` has the test `${friends.find(display_name, $ev.sender.display_name)} is not null` and Jane Doe, whose display name the bot does not know, sends the avatar a message
- **THEN** the bot asks for her names before the search is made, as for `$ev.sender.display_name.get()`

#### Scenario: An absent value
- **WHEN** a handler for `request` has the test `${groups.find(name, $ev.text)} is null`, and a teleport offer without a text arrives before the grid has listed the avatar's groups
- **THEN** the test holds at once, and `$groups` is not waited for

#### Scenario: A value in an action
- **WHEN** a handler for `im:avatar` has the action `im ${nearby.avatars.find(display_name, $ev.sender.display_name)} "is that you?"` and fires
- **THEN** the sender's display name is looked up first where the bot does not have it, then the names of the avatars nearby, and the command is carried out with what the search gives

### Requirement: Names looked up for find()
Where FIELD is lazy, `find()` SHALL first have the bot look that field up for every element it does not have it for, as one lookup for the list (see `value-lists`, "The names of a kept list"), and SHALL search once that lookup is answered or has failed. Where it failed, the search SHALL be made with what the bot has, and the operator log SHALL have the line of a failed lookup. The lookup SHALL be made once for an event. A FIELD that is not lazy SHALL ask the grid nothing.

#### Scenario: Names that come
- **WHEN** Jane Doe is in the region and the bot does not have her names, John Roe sends `fetch` the message `Jane Doe`, and the grid answers with her names a second later
- **THEN** the test holds once the names have come, and Jane Doe receives `you are wanted`

#### Scenario: Names the bot has
- **WHEN** the bot has the names of every avatar in the region and John Roe sends `fetch` a message
- **THEN** the test is decided as the event arrives, and the grid is asked nothing

#### Scenario: Names that do not come
- **WHEN** the grid does not answer with Jane Doe's names within 5 seconds of the message `Jane Doe`
- **THEN** the search is made without them, the test does not hold, and the operator log has a line with `fetch`, the value as it was written and the time limit

#### Scenario: One name missing, another found
- **WHEN** Jane Doe and Sam Poe are in the region, the bot has Jane Doe's names, the grid does not answer for Sam Poe within 5 seconds, and the message is `Jane Doe`
- **THEN** the test holds once the lookup has failed, and Jane Doe receives `you are wanted`

#### Scenario: The avatar's groups
- **WHEN** a handler has the test `${groups.find(name, "Builders")} is not null` and the grid has listed the avatar's groups
- **THEN** the test is decided as the event arrives, and the grid is asked nothing

#### Scenario: A field that is not lazy
- **WHEN** a handler has the test `${friends.find(uuid, $ev.sender.uuid)} is not null` and the bot has the names of no friend
- **THEN** the test is decided as the event arrives, and the grid is asked nothing

#### Scenario: Two handlers, one lookup
- **WHEN** two handlers for `im:avatar` each have a test with `find(name, $ev.text)` after `$nearby.avatars` and a message arrives while the bot lacks a name
- **THEN** the grid is asked for the missing names once, and both tests are decided when they have come

### Requirement: Finding without a lookup
`find_quick(FIELD, VALUE)` SHALL stand for what `find(FIELD, VALUE)` stands for, with one difference: it SHALL NOT have the bot look a lazy FIELD up. It compares that field where the bot has it, and an element whose field the bot does not have does not match. It SHALL be written, typed and refused as `find()` is, and SHALL read the list and VALUE as `find()` does, with one exception: directly after `$nearby.objects`, or after its `scan()`, it SHALL read the list as `quick()` does, and SHALL NOT start the lookup of the list, which starts the object scan of the region; written after `get()` or `must()` it waits for the list as `find()` does.

#### Scenario: A name the bot has
- **WHEN** Jane Doe is in the region, the bot has her names, and a handler for `im:avatar` has the test `${nearby.avatars.find_quick(name, $ev.text)} is not null`
- **THEN** the test holds for the message `Jane Doe` as the event arrives

#### Scenario: A name the bot does not have
- **WHEN** the bot does not have Jane Doe's names and the same message arrives
- **THEN** the test does not hold at once, the grid is asked nothing, and the operator log has no line

#### Scenario: The list is still waited for
- **WHEN** a handler has the test `${groups.find_quick(name, "Builders")} is not null`, a message arrives before the grid has listed the avatar's groups, and the list comes a second later with `Builders` in it
- **THEN** the test holds once the list has come

#### Scenario: Nothing waited for
- **WHEN** a handler has the test `${nearby.avatars.quick().find_quick(name, $ev.text)} is null` and a message arrives after an arrival and before the simulator has listed the region's avatars
- **THEN** the test holds at once, and nothing is waited for

#### Scenario: A field that is not lazy
- **WHEN** a handler has the tests `${friends.find(uuid, $ev.sender.uuid)} is not null` and `${friends.find_quick(uuid, $ev.sender.uuid)} is not null`
- **THEN** the two hold for the same messages

#### Scenario: The objects nearby not looked up for
- **WHEN** a handler has the test `${nearby.objects.find_quick(name, "Radio box")} is null` and the list of the objects nearby has not been looked up in the region
- **THEN** the test holds at once, no object scan is started, and the operator log has no line of one

### Requirement: What find() may follow, and what may follow it
`find()` and `find_quick()` after anything but a list of records SHALL be refused by `enable`, naming the type: a list of texts or enums, a variable and a value that is no list among them. So SHALL a FIELD the elements have not, naming those they have, and a VALUE that does not fit the field. A FIELD that is a `$` value, a number of arguments other than two and a call without braces SHALL be refused when written. What follows SHALL be what follows a value of the elements' type.

#### Scenario: A list of texts
- **WHEN** a handler for `dialog` has the test `${ev.buttons.find(name, Yes)} is not null` and is enabled
- **THEN** `enable` is answered with an error naming `list<string>`, and saying that `find()` is for a list of records

#### Scenario: A variable
- **WHEN** `tp` has the parameter `trusted` of the type `set<Avatar>` and the test `${params.trusted.find(name, "Jane Doe")} is not null`, and `handler tp enable` is run
- **THEN** the command is answered with an error naming `set<Avatar>`, and saying that `find()` is for a list the bot keeps and `in` for a variable

#### Scenario: No list at all
- **WHEN** a handler for `im:avatar` has the test `${ev.sender.find(name, "Jane Doe")} is not null` and is enabled
- **THEN** `enable` is answered with an error naming `Avatar`

#### Scenario: No such field
- **WHEN** a handler has the test `${groups.find(title, Boss)} is not null` and is enabled
- **THEN** `enable` is answered with an error naming `title` and `Group`, and the fields `uuid` and `name`

#### Scenario: A value of another type
- **WHEN** a handler for `im:avatar` has the test `${friends.find(uuid, $ev.text)} is not null` and is enabled
- **THEN** `enable` is answered with an error naming `string` and `uuid`, and with `${friends.find(uuid, hello)}` with one naming `hello` and `uuid`

#### Scenario: A field that is a value
- **WHEN** `handler fetch filter add '${groups.find($ev.text, Builders)}' is not null` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that the field of `find()` is written out

#### Scenario: One argument
- **WHEN** `handler fetch filter add '${groups.find(name)}' is not null` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that `find()` takes a field and a value

#### Scenario: Without braces
- **WHEN** `handler fetch filter add '$groups.find(name,Builders)' is not null` is run with `rslbot ctl`
- **THEN** the command is answered with an error naming the value, and saying that a call with arguments is written in braces

#### Scenario: A field of the element found
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender ${friends.find(name, $ev.text).display_name.get()}` and is enabled
- **THEN** `enable` succeeds, and a firing looks the display name of the friend found up where the bot does not have it

#### Scenario: A field the element has not
- **WHEN** a handler has the test `${friends.find(name, "Jane Doe").title} == Boss` and is enabled
- **THEN** `enable` is answered with an error naming `title` and `Avatar`

#### Scenario: An element is no list
- **WHEN** `handler tp filter add $ev.sender in '${friends.find(name, "Jane Doe")}'` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that `find()` gives an element, and that the right of `in` is a list

#### Scenario: An element where a text is asked for
- **WHEN** a handler has the action `say ${friends.find(name, "Jane Doe")}` and is enabled
- **THEN** `enable` is answered with an error naming `Avatar` and `string`

### Requirement: The avatars of the grid
`${grid.avatars.by_name(NAME)}`, `${grid.avatars.by_uuid(UUID)}` and `${grid.avatars.lookup(TEXT)}` SHALL each stand for an avatar the bot looks up (see `bot-events`, "The lookup of an avatar"): a `lazy<Avatar>`, written in braces. `by_name()` looks up by a name, `by_uuid()` by a UUID, and `lookup()` by a UUID where TEXT reads as one and by a name otherwise. The avatar SHALL stand wherever an `Avatar` may, and what follows SHALL be what may follow a lazy `Avatar`.

#### Scenario: A message for someone named
- **WHEN** `relay` for `im:avatar` has the action `im ${grid.avatars.by_name($ev.text)} "you were asked for"`, and John Roe sends the avatar the message `Jane Doe`
- **THEN** the bot looks Jane Doe up, and she receives `you were asked for`

#### Scenario: Whatever the case
- **WHEN** John Roe sends `relay` the message `jane.doe` or `JANE DOE`
- **THEN** Jane Doe receives `you were asked for`, as for `im "jane.doe" ...` given by the operator

#### Scenario: By UUID
- **WHEN** `relay` has the parameter `boss` of the type `uuid` with Jane Doe's UUID and the action `im $ev.sender ${grid.avatars.by_uuid($params.boss).name}`
- **THEN** the sender receives `Jane Doe`

#### Scenario: Either
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender ${grid.avatars.lookup($ev.text).name}`
- **THEN** the sender receives `Jane Doe` for the message `jane doe` and for a message that is Jane Doe's UUID

#### Scenario: A field of the avatar found
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender ${grid.avatars.by_name($ev.text).uuid.into<string>()}` and John Roe sends it `Jane Doe`
- **THEN** John Roe receives Jane Doe's UUID

#### Scenario: In a test
- **WHEN** a handler for `im:avatar` has the test `${grid.avatars.by_name($ev.text)} in $friends`
- **THEN** the test holds for a message that is the name of a friend, and for no other

#### Scenario: Kept in a variable
- **WHEN** `invite` for `im:avatar` has the parameter `guests` of the type `set<Avatar>` and the action `handler this param guests add ${grid.avatars.by_name($ev.text)}`, and John Roe sends it `Jane Doe`
- **THEN** `guests` holds Jane Doe by her UUID, and `$ev.sender in $params.guests` holds for her next message

#### Scenario: In a pause key
- **WHEN** `handler relay pause key ${grid.avatars.by_name($ev.text)}` is run and `relay` is enabled
- **THEN** both succeed, and the key is an `Avatar`

### Requirement: The argument of a lookup of the grid
`by_name()`, `by_uuid()` and `lookup()` SHALL each take one argument: a word written out, read as a `string` for `by_name()` and as a `uuid` for `by_uuid()`, or a `$` value of that type; `lookup()` takes a word, or a `$` value that is a `string` or a `uuid`. A `$` value SHALL be read first, a lazy one as `get()` reads it. Where it is null the lookup SHALL give null and ask nothing. `enable` SHALL refuse an argument of another type, and a word that reads as no UUID in `by_uuid()`.

#### Scenario: A name written out
- **WHEN** a handler has the action `im ${grid.avatars.by_name("Jane Doe")} hello` and fires
- **THEN** Jane Doe receives `hello`

#### Scenario: A value that is looked up first
- **WHEN** a handler for `im:avatar` has the test `${grid.avatars.by_name($ev.sender.display_name)} is not null` and Jane Doe, whose display name the bot does not know, sends the avatar a message
- **THEN** the bot asks for her names first, as for `$ev.sender.display_name.get()`, and then looks up the avatar whose name is her display name

#### Scenario: An absent value
- **WHEN** a handler for `request` has the test `${grid.avatars.by_name($ev.text)} is null` and a teleport offer without a text arrives
- **THEN** the test holds at once, and the grid is asked nothing

#### Scenario: A number as the name
- **WHEN** a handler for `money:received` has the test `${grid.avatars.by_name($ev.amount)} is null` and is enabled
- **THEN** `enable` is answered with an error naming `amount` and `string`

#### Scenario: A text as the UUID
- **WHEN** a handler for `im:avatar` has the test `${grid.avatars.by_uuid($ev.text)} is null` and is enabled
- **THEN** `enable` is answered with an error naming `string` and `uuid`, and with `${grid.avatars.by_uuid(hello)}` with one naming `hello` and `uuid`

#### Scenario: An avatar as the argument
- **WHEN** a handler for `im:avatar` has the test `${grid.avatars.lookup($ev.sender)} is null` and is enabled
- **THEN** `enable` is answered with an error naming `Avatar`, and saying that `lookup()` takes a `string` or a `uuid`

#### Scenario: No argument, or two
- **WHEN** `handler relay filter add '${grid.avatars.by_name()}' is null` or the same with `by_name(Jane, Doe)` is run with `rslbot ctl`
- **THEN** each is answered with an error saying that `by_name()` takes one name

#### Scenario: A text as the UUID of a group
- **WHEN** a handler for `im:avatar` has the test `${grid.groups.by_uuid($ev.text)} is null` and is enabled
- **THEN** `enable` is answered with an error naming `string` and `uuid`

#### Scenario: A group as the argument
- **WHEN** a handler for `request:group` has the test `${grid.groups.lookup($ev.group)} is null` and is enabled
- **THEN** `enable` is answered with an error naming `Group`, and saying that `lookup()` takes a `string` or a `uuid`

#### Scenario: A name with a comma
- **WHEN** a handler has the test `$ev.group == ${grid.groups.by_name("Builders, Inc")}`
- **THEN** `by_name()` has one argument, the text `Builders, Inc`

### Requirement: Reading a lookup of the grid
A lookup of `$grid.avatars` and one of `$grid.groups` SHALL be read as a lazy field is (see "Methods of a lazy value"): `quick()` gives the avatar or the group where the bot has it without asking the grid, and null otherwise; `get()`, and the lookup without a method, asks the grid first; `must()` does as `get()` and ends the firing or turns the event away where it does not come; `ready()` is true where `quick()` gives it. A lookup SHALL be made once for an event.

#### Scenario: Known already
- **WHEN** the operator gave `im "Jane Doe" hello` a minute ago and a handler has the test `${grid.avatars.by_name("Jane Doe").quick()} is not null`
- **THEN** the test holds as the event arrives, and the grid is asked nothing

#### Scenario: Not known, as it is
- **WHEN** the bot has never heard of Sam Poe and a handler has the test `${grid.avatars.by_name("Sam Poe").quick()} is null`
- **THEN** the test holds at once, and the grid is asked nothing

#### Scenario: Waited for
- **WHEN** a handler has the test `${grid.avatars.by_name("Sam Poe")} is not null`, the bot has never heard of Sam Poe, and the grid answers the search a second later
- **THEN** the test holds once the answer has come, and the handler acts on the event

#### Scenario: Ready or not
- **WHEN** a handler has the test `${grid.avatars.by_name("Sam Poe").ready()} == false`
- **THEN** the test holds while the bot does not have Sam Poe, and nothing is waited for

#### Scenario: Two handlers, one search
- **WHEN** two handlers for `im:avatar` each read `${grid.avatars.by_name($ev.text)}` and the message `Sam Poe` arrives
- **THEN** the grid is asked once, and both go on when it answers

#### Scenario: A field after a method
- **WHEN** a handler has the action `im $ev.sender ${grid.avatars.by_name($ev.text).must().display_name}` and is enabled
- **THEN** `enable` succeeds, and a firing looks the display name up where the lookup of the avatar did not give it

#### Scenario: A group known already
- **WHEN** the avatar is in `Dancers` and a handler has the test `${grid.groups.by_name("Dancers").quick()} is not null`
- **THEN** the test holds as the event arrives, and the grid is asked nothing

#### Scenario: A group not known, as it is
- **WHEN** the bot has never heard of `Builders` and a handler has the test `${grid.groups.by_name("Builders").quick()} is null`
- **THEN** the test holds at once, and the grid is asked nothing

#### Scenario: A group waited for
- **WHEN** a handler has the test `${grid.groups.by_name("Builders")} is not null`, the bot has never heard of `Builders`, and the grid answers the search a second later
- **THEN** the test holds once the answer has come, and the handler acts on the event

#### Scenario: A group found a moment ago
- **WHEN** that test held for one event and a handler has the test `${grid.groups.by_name("Builders").ready()} == true` for the next
- **THEN** the test holds, and the grid is asked nothing

### Requirement: An avatar that is not found
A lookup of `$grid.avatars` that fails (see `bot-events`, "The lookup of an avatar") SHALL be read as "A lookup that fails" says of every lazy value: the value is null, with a line in the operator log naming the handler, the value and the reason, for `get()` and for a lookup written without a method; and with `must()` the firing is given up or the event turned away.

#### Scenario: Nobody of that name
- **WHEN** John Roe sends `relay` the message `Nobody Here` and the grid's search finds no avatar of that name
- **THEN** nothing is sent, and the operator log has a line with `relay`, the value as it was written, and saying that nobody has that name

#### Scenario: Asked whether there is one
- **WHEN** a handler for `im:avatar` has the test `${grid.avatars.by_name($ev.text)} is null` and the action `im $ev.sender "I know nobody of that name"`
- **THEN** the sender of `Nobody Here` receives the answer once the grid has answered

#### Scenario: Must in a filter
- **WHEN** a handler has the test `${grid.avatars.by_name($ev.text).must()} in $friends` and the message is `Nobody Here`
- **THEN** the event is turned away, with a line in the operator log

#### Scenario: A text that is no name
- **WHEN** the message is `three words here`, which is none of `First Last`, `first.last` and one word
- **THEN** the lookup fails at once, the grid is asked nothing, and the value is null

#### Scenario: No answer
- **WHEN** the grid does not answer the search within 5 seconds
- **THEN** the value is null, and the operator log has a line with the time limit

#### Scenario: Failed once
- **WHEN** a handler has the expression `${grid.avatars.by_name($ev.text)} in $friends or ${grid.avatars.by_name($ev.text)} in $params.guests` and the lookup fails
- **THEN** the second test is read at once without a second search, and the operator log has one line

### Requirement: Casting into an avatar
`into<Avatar>()` after a value that is a `string` or a `uuid` SHALL stand for the avatar `lookup()` of `$grid.avatars` gives for that value: a `lazy<Avatar>`, read, typed and refused as that lookup is, and written without braces. `quick()`, `get()`, `must()` and `ready()` MAY follow it, and after them or without them what may follow an `Avatar`. After a value of any other type it SHALL be refused by `enable`, as "A cast that is refused" says.

#### Scenario: A name someone wrote
- **WHEN** `relay` has the action `im $ev.text.into<Avatar>() "you were asked for"` and John Roe sends it `Jane Doe`
- **THEN** Jane Doe receives `you were asked for`, as with `${grid.avatars.lookup($ev.text)}`

#### Scenario: A UUID kept in a variable
- **WHEN** `relay` has the parameter `boss` of the type `uuid` and the action `im $params.boss.into<Avatar>() $ev.text`
- **THEN** a firing sends the avatar of that UUID the text

#### Scenario: Must after a cast
- **WHEN** `relay` has the commands `im $ev.text.into<Avatar>().must() "you were asked for"` and `im $ev.sender done`, and the message is `Nobody Here`
- **THEN** no instant message goes out, the action has failed, and `relay` stays enabled

#### Scenario: Quick after a cast
- **WHEN** a handler has the test `$ev.text.into<Avatar>().quick() is not null`
- **THEN** the test holds for the name of an avatar the bot has without asking, and the grid is asked nothing

#### Scenario: A field after a cast
- **WHEN** a handler has the action `im $ev.sender $ev.text.into<Avatar>().name` and John Roe sends it `jane.doe`
- **THEN** John Roe receives `Jane Doe`

#### Scenario: An avatar into an avatar
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender.into<Avatar>() hello` and is enabled
- **THEN** `enable` is answered with an error naming `Avatar` twice

#### Scenario: A number into an avatar
- **WHEN** a handler for `money:received` has the action `im $ev.amount.into<Avatar>() hello` and is enabled
- **THEN** `enable` is answered with an error naming `amount` and `Avatar`

### Requirement: The groups of the grid
`${grid.groups.by_name(NAME)}`, `${grid.groups.by_uuid(UUID)}` and `${grid.groups.lookup(TEXT)}` SHALL each stand for a group the bot looks up (see `bot-events`, "The lookup of a group"): a `lazy<Group>`, written in braces. `by_name()` looks up by a name, `by_uuid()` by a UUID, and `lookup()` by a UUID where TEXT reads as one and by a name otherwise. The group SHALL stand wherever a `Group` may, and what follows SHALL be what may follow a lazy `Group`.

#### Scenario: An invitation into a group named
- **WHEN** `club` for `request:group` has the test `$ev.group == ${grid.groups.by_name("Builders")}` and the action `accept $ev`, and Jane Doe invites the avatar into `Builders`, which the avatar is not in
- **THEN** the bot looks `Builders` up and accepts the invitation, and does not act on an invitation into `Dancers`

#### Scenario: Whatever the case
- **WHEN** `find` for `im:avatar` has the action `im $ev.sender ${grid.groups.by_name($ev.text).uuid.into<string>()}` and John Roe sends it `builders` or `BUILDERS`
- **THEN** John Roe receives the UUID of `Builders`

#### Scenario: A name of two words
- **WHEN** John Roe sends `find` the message `Night Owls`
- **THEN** John Roe receives the UUID of `Night Owls`, and the search is for the two words as one text

#### Scenario: By UUID
- **WHEN** a handler has the parameter `club` of the type `uuid` with the UUID of `Builders` and the action `im $ev.sender ${grid.groups.by_uuid($params.club).name}`
- **THEN** the sender receives `Builders`

#### Scenario: Either
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender ${grid.groups.lookup($ev.text).name}`
- **THEN** the sender receives `Builders` for the message `builders` and for a message that is the UUID of `Builders`

#### Scenario: Among the avatar's groups
- **WHEN** a handler for `im:avatar` has the test `${grid.groups.by_name($ev.text)} in $groups`
- **THEN** the test holds for a message that is the name of a group the avatar is in, without the grid being searched, and for no other

#### Scenario: Kept in a variable
- **WHEN** `enroll` for `im:avatar` has the parameter `clubs` of the type `set<Group>` and the action `handler this param clubs add ${grid.groups.by_name($ev.text)}`, and John Roe sends it `Builders`
- **THEN** `clubs` holds `Builders` by its UUID, as it would hold the group of an invitation

#### Scenario: The group of a command
- **WHEN** a handler for `im:avatar` has the action `group chat ${grid.groups.by_name("Builders")} $ev.text`, and the avatar is in `Builders`
- **THEN** a firing says the text in `Builders`

#### Scenario: In a pause key
- **WHEN** `handler find pause key ${grid.groups.by_name($ev.text)}` is run and `find` is enabled
- **THEN** both succeed, and the key is a `Group`

### Requirement: A group that is not found
A lookup of `$grid.groups` that fails (see `bot-events`, "A group lookup that fails") SHALL be read as "A lookup that fails" says of every lazy value: the value is null, with a line in the operator log naming the handler, the value and the reason, for `get()` and for a lookup written without a method; and with `must()` the firing is given up or the event turned away.

#### Scenario: No group of that name
- **WHEN** `club` has the test `$ev.group == ${grid.groups.by_name("No Such Club")}`, an invitation arrives and the grid's search finds no group of that name
- **THEN** the test does not hold, and the operator log has a line with `club`, the value as it was written, and saying that no group has that name

#### Scenario: Asked whether there is one
- **WHEN** a handler for `im:avatar` has the test `${grid.groups.by_name($ev.text)} is null` and the action `im $ev.sender "I know no group of that name"`
- **THEN** the sender of `No Such Club` receives the answer once the grid has answered

#### Scenario: Part of a name
- **WHEN** the message is `Build` and the grid's search answers with `Builders` and `Home Builders`
- **THEN** the value is null a second after the answer, and the log line says that no group has that name

#### Scenario: Must in a filter
- **WHEN** a handler has the test `${grid.groups.by_name($ev.text).must()} in $groups` and the message is `No Such Club`
- **THEN** the event is turned away, with a line in the operator log

#### Scenario: A text that is no name
- **WHEN** the message is a text of 40 letters, longer than the name of any group
- **THEN** the lookup fails at once, the grid is asked nothing, and the value is null

#### Scenario: No answer
- **WHEN** the grid does not answer the search within 5 seconds
- **THEN** the value is null, and the operator log has a line with the time limit

#### Scenario: Failed once
- **WHEN** a handler has the expression `${grid.groups.by_name($ev.text)} in $groups or ${grid.groups.by_name($ev.text)} in $params.clubs` and the lookup fails
- **THEN** the second test is read at once without a second search, and the operator log has one line

### Requirement: Casting into a group
`into<Group>()` after a value that is a `string` or a `uuid` SHALL stand for the group `lookup()` of `$grid.groups` gives for that value: a `lazy<Group>`, read, typed and refused as that lookup is, and written without braces. `quick()`, `get()`, `must()` and `ready()` MAY follow it, and after them or without them what may follow a `Group`. After a value of any other type it SHALL be refused by `enable`, as "A cast that is refused" says.

#### Scenario: A name someone wrote
- **WHEN** `find` has the action `im $ev.sender $ev.text.into<Group>().uuid.into<string>()` and John Roe sends it `Builders`
- **THEN** John Roe receives the UUID of `Builders`, as with `${grid.groups.lookup($ev.text)}`

#### Scenario: A name kept in a variable
- **WHEN** `club` for `request:group` has the parameter `name` of the type `string` with the value `Builders`, the test `$ev.group == $params.name.into<Group>()` and the action `accept $ev`
- **THEN** the bot accepts an invitation into `Builders`, and no other

#### Scenario: A UUID kept in a variable
- **WHEN** a handler for `im:avatar` has the parameter `club` of the type `uuid` and the action `group chat $params.club.into<Group>() $ev.text`
- **THEN** a firing says the text in the group of that UUID, which the avatar is in

#### Scenario: Must after a cast
- **WHEN** a handler has the test `$ev.text.into<Group>().must() in $groups` and the message is `No Such Club`
- **THEN** the event is turned away, and the handler stays enabled

#### Scenario: Quick after a cast
- **WHEN** a handler has the test `$ev.text.into<Group>().quick() is not null`
- **THEN** the test holds for the name of a group the bot has without asking, and the grid is asked nothing

#### Scenario: A group into a group
- **WHEN** a handler for `request:group` has the test `$ev.group.into<Group>() in $groups` and is enabled
- **THEN** `enable` is answered with an error naming `Group` twice

#### Scenario: A number into a group
- **WHEN** a handler for `money:received` has the test `$ev.amount.into<Group>() in $groups` and is enabled
- **THEN** `enable` is answered with an error naming `amount` and `Group`

### Requirement: Writing the collections of the grid
`$grid.avatars` and `$grid.groups` SHALL each be followed by `by_name()`, `by_uuid()` or `lookup()`. `$grid` alone, either of the two alone, `$grid` with another field and either with a field or another method SHALL be refused when the test or the command is added, with an error naming the three lookups. Neither SHALL be a list: `in`, `not in`, `is empty`, `count()` and `find()` do not take them. A lookup without braces SHALL be refused when it is written.

#### Scenario: The grid alone
- **WHEN** `handler relay action im $grid hello` or `handler relay action im $grid.avatars hello` is run
- **THEN** the command is answered with an error naming `by_name()`, `by_uuid()` and `lookup()`

#### Scenario: Another field
- **WHEN** `handler relay filter add '${grid.objects.by_name(Box)}' is null` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that `$grid` has the fields `avatars` and `groups` and no other

#### Scenario: Not counted, not searched
- **WHEN** `handler relay filter add $grid.avatars.count() > 0` or `handler relay filter add '${grid.avatars.find(name, x)}' is null` is run
- **THEN** the command is answered with an error saying that the avatars of the grid are looked up and not listed

#### Scenario: No list
- **WHEN** `handler relay filter add $ev.sender in $grid.avatars` is run
- **THEN** the command is answered with an error saying that the right of `in` is a list

#### Scenario: Without braces
- **WHEN** `handler relay filter add '$grid.avatars.by_name(jane.doe)' is null` is run with `rslbot ctl`
- **THEN** the command is answered with an error naming the value, and saying that a call with arguments is written in braces

#### Scenario: A lookup after another value
- **WHEN** `handler relay filter add '${ev.sender.by_name(x)}' is null` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that `by_name()` follows `$grid.avatars`, `$grid.groups` and `$nearby.objects`

#### Scenario: The groups alone
- **WHEN** `handler club filter add $ev.group == $grid.groups` is run
- **THEN** the command is answered with an error naming `by_name()`, `by_uuid()` and `lookup()`

#### Scenario: Groups not counted, not searched
- **WHEN** `handler club filter add $grid.groups.count() > 0` or `handler club filter add '${grid.groups.find(name, Builders)}' is null` is run
- **THEN** the command is answered with an error saying that the groups of the grid are looked up and not listed

#### Scenario: The groups of the grid are no list
- **WHEN** `handler club filter add $ev.group in $grid.groups` is run
- **THEN** the command is answered with an error saying that the right of `in` is a list

#### Scenario: A lookup of a group without braces
- **WHEN** `handler club filter add '$grid.groups.by_name(Builders)' is null` is run with `rslbot ctl`
- **THEN** the command is answered with an error naming the value, and saying that a call with arguments is written in braces

### Requirement: The objects nearby in a test and a command
`$nearby.objects` SHALL be read as the other lists the bot keeps are: what "Membership tests", "Empty tests on a list the bot keeps", "Methods of a list the bot keeps", "Whether a kept list is ready", "The count of a list the bot keeps", "Finding an element of a list" and "Finding without a lookup" say of `$nearby.avatars` SHALL hold for it, with `Object` for `Avatar` and with the lookup of `value-lists`, "The lookup of the objects nearby", and its time limit for the 5 seconds.

#### Scenario: An object that is around
- **WHEN** `near` for `im:object` has the test `$ev.sender in $nearby.objects`, and a bench 5 metres from the avatar sends it a message
- **THEN** the test holds, and it does not hold for a message of an object in another region

#### Scenario: Nothing around
- **WHEN** a handler has the test `$nearby.objects is empty`, no object is within the object scan's distance and the avatar wears nothing
- **THEN** the test holds once the list has been looked up

#### Scenario: Counted
- **WHEN** a handler has the test `$nearby.objects.count() > 100` and 40 objects are in the list
- **THEN** the test does not hold

#### Scenario: The nearest of a name, touched
- **WHEN** a handler for `im:avatar` has the action `touch ${nearby.objects.find(name, "Radio box")}`, and two objects of that name stand 4 and 12 metres from the avatar
- **THEN** a firing touches the one 4 metres away

#### Scenario: A seat by its name
- **WHEN** a handler has the action `sit ${nearby.objects.find(name, Bench)}` and a bench stands near the avatar
- **THEN** a firing has the avatar sit on it

#### Scenario: Waited for
- **WHEN** a filter reads `$nearby.objects` in a region where nothing has started the object scan
- **THEN** the filter is decided when the lookup of the list is answered, between 3 and 30 seconds after the event

#### Scenario: As it is
- **WHEN** a handler has the test `${nearby.objects.find_quick(name, Bench)} is not null` and the list has not been looked up in the region
- **THEN** the test does not hold at once, and the simulator is asked nothing

#### Scenario: As it is, waited for
- **WHEN** the test is `${nearby.objects.get().find_quick(name, Bench)} is not null`, the list has not been looked up in the region, and a bench named `Bench` is around
- **THEN** the lookup of the list is started, and the test holds once it is answered

#### Scenario: Must
- **WHEN** a handler has the test `$ev.sender in $nearby.objects.must()` and the avatar is teleported away while the list is waited for
- **THEN** the event is turned away, with a line in the operator log

#### Scenario: A field of the object found
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender ${nearby.objects.find(name, "Radio box").distance.into<string>()}` and the box stands 4 metres from the avatar
- **THEN** the sender receives `4`

### Requirement: What a search of the objects takes
FIELD of a `find()` and of a `find_quick()` of `$nearby.objects` SHALL be `uuid`, `name` or `placement`. A `name` SHALL match as a whole, with its letters as they are; a `placement` SHALL be one of `hud`, `worn`, `worn_by` and `in_world`, written out, or a `$` value that is a `Placement`. Any other field of an `Object`, and a word that is no placement, SHALL be refused with an error naming what may stand there.

#### Scenario: By UUID
- **WHEN** a handler has the parameter `box` of the type `uuid` and the test `${nearby.objects.find(uuid, $params.box)} is not null`
- **THEN** the test holds while the object of that UUID is in the list

#### Scenario: By placement
- **WHEN** the avatar wears a HUD and a handler has the test `${nearby.objects.find(placement, hud)} is not null`
- **THEN** the test holds

#### Scenario: The whole name
- **WHEN** an object named `Radio box` stands near the avatar
- **THEN** `${nearby.objects.find(name, "Radio box")}` is that object, and `${nearby.objects.find(name, Radio)}` and `${nearby.objects.find(name, "radio box")}` are null

#### Scenario: By distance, or by owner
- **WHEN** a handler has the test `${nearby.objects.find(distance, 4)} is not null` or `${nearby.objects.find(owner, $ev.sender)} is not null` and is enabled
- **THEN** `enable` is answered with an error naming the field, and `uuid`, `name` and `placement`

#### Scenario: A word that is no placement
- **WHEN** a handler has the test `${nearby.objects.find(placement, floating)} is not null` and is enabled
- **THEN** `enable` is answered with an error naming `floating` and the four placements

### Requirement: The objects within a distance, as written
`scan(DISTANCE)` after `$nearby.objects` SHALL stand for the list within DISTANCE metres (see `value-lists`, "The objects within a distance"), read and followed as the list is. DISTANCE SHALL be a whole number from 1 to 1024 or one of `shout`, `chat` and `whisper`, written out, or a `$` value that is an `int`; `scan()` without it SHALL be the list. With a distance it SHALL be written in braces. It SHALL follow `$nearby.objects` only, once, and only what follows the list SHALL follow it, a lookup among it (see "A lookup within a distance").

#### Scenario: Further than the object scan reaches
- **WHEN** a handler has the action `touch ${nearby.objects.scan(96).find(name, "Radio box")}`, `scan_distance` is not configured, and the box stands 80 metres from the avatar
- **THEN** a firing has the simulator describe objects within 96 metres, and touches the box

#### Scenario: A distance by a word
- **WHEN** a handler has the test `${nearby.objects.scan(chat).count()} > 0`
- **THEN** the objects within 20 metres are counted, as with `scan(20)`

#### Scenario: A distance kept in a variable
- **WHEN** a handler has the parameter `reach` of the type `int` with the value `64` and the test `$ev.sender in ${nearby.objects.scan($params.reach)}`
- **THEN** the test holds for a message of an object 50 metres away, and not for one 70 metres away

#### Scenario: A method after it
- **WHEN** a handler has the test `$ev.sender in ${nearby.objects.scan(10).quick()}` and the list has not been looked up in the region
- **THEN** the test does not hold at once, and the simulator is asked nothing

#### Scenario: Without a distance
- **WHEN** `handler near filter add $nearby.objects.scan().count() > 0` is run
- **THEN** the command succeeds without braces, and the test is the one `$nearby.objects.count() > 0` gives

#### Scenario: A float as the distance
- **WHEN** a handler has the parameter `reach` of the type `float` and the test `${nearby.objects.scan($params.reach).count()} > 0`, and is enabled
- **THEN** `enable` is answered with an error naming `float` and `int`

#### Scenario: No distance at all
- **WHEN** `handler near filter add '${nearby.objects.scan(0).count()}' > 0` or the same with `scan(2000)`, `scan(far)` or `scan(10, 20)` is run with `rslbot ctl`
- **THEN** each is answered with an error saying that a distance is a whole number from 1 to 1024, `shout`, `chat` or `whisper`

#### Scenario: Without braces
- **WHEN** `handler near filter add '$nearby.objects.scan(10).count()' > 0` is run with `rslbot ctl`
- **THEN** the command is answered with an error naming the value, and saying that a call with arguments is written in braces

#### Scenario: After another list, and twice
- **WHEN** `handler near filter add $friends.scan().count() > 0` or `handler near filter add '${nearby.objects.scan(10).scan(20).count()}' > 0` is run
- **THEN** each is answered with an error saying that `scan()` follows `$nearby.objects`, once

#### Scenario: A field after it
- **WHEN** `handler near filter add '${nearby.objects.scan(10).name}' == Bench` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that a list the bot keeps has no fields

#### Scenario: A lookup after it
- **WHEN** `handler near action touch ${nearby.objects.scan(96).by_name(Sign)}` is run
- **THEN** the command succeeds

### Requirement: Placement and distance in a test
`placement` and `distance` after an `Object` SHALL be lazy fields (see `bot-events`, "Placement and distance of an object"), read with `quick()`, `get()`, `must()` and `ready()` as every lazy field is, and with `get()` where none is written. A `placement` SHALL be compared with `==` and `!=` to `hud`, `worn`, `worn_by` or `in_world`, written out, and `enable` SHALL refuse another word. A `distance` SHALL be compared as a `float` is.

#### Scenario: A HUD of the avatar's
- **WHEN** `hud` for `im:object` has the test `$ev.sender.placement == hud`, and a HUD the bot's avatar wears sends it a message
- **THEN** the test holds, and it does not hold for a message of a bench

#### Scenario: Near enough
- **WHEN** a handler for `im:object` has the test `$ev.sender.distance < 10`
- **THEN** the test holds for a message of an object 5 metres from the avatar, and not for one 30 metres away

#### Scenario: Not around
- **WHEN** the handler has that test and an object in another region sends the avatar a message
- **THEN** the test does not hold, and the operator log has the line of a failed lookup with the handler and `$ev.sender.distance`

#### Scenario: As the event arrives
- **WHEN** a handler has the test `$ev.sender.distance.quick() is null`
- **THEN** the test holds for every message of an object, and the simulator is asked nothing

#### Scenario: Must
- **WHEN** a handler has the test `$ev.sender.placement.must() != worn_by` and the object is not around
- **THEN** the event is turned away, with a line in the operator log

#### Scenario: Ready on an element
- **WHEN** a handler has the test `${nearby.objects.find(name, Bench).distance.ready()} == true` and a bench is in the list
- **THEN** the test holds, and the distance is read without a lookup

#### Scenario: A word that is no placement
- **WHEN** a handler has the test `$ev.sender.placement == floating` and is enabled
- **THEN** `enable` is answered with an error naming `floating`, and `hud`, `worn`, `worn_by` and `in_world`

#### Scenario: The seat
- **WHEN** the avatar sits on a bench and a handler has the test `$me.state.seat.placement == in_world`
- **THEN** the test holds

### Requirement: Writing the lists of what is nearby
`$nearby.avatars` and `$nearby.objects` SHALL be written whole: `$nearby` alone, `$nearby` with another field, and a field after either SHALL be refused when the test or the command is added, with an error naming both. Neither SHALL be a value by itself: each stands on the right of `in` and `not in` and on the left of `is empty` and `is not empty`, `is null` does not ask it, and no pause key and no command takes it. `count()`, `find()` and `find_quick()` after it give values, and so do `by_name()`, `by_uuid()` and `lookup()` after `$nearby.objects`, which `$nearby.avatars` does not take.

#### Scenario: Nearby alone
- **WHEN** `handler here filter add $ev.sender in $nearby` is run
- **THEN** the command is answered with an error naming `$nearby.avatars` and `$nearby.objects`

#### Scenario: Another field
- **WHEN** `handler here filter add $ev.sender in $nearby.plants` is run
- **THEN** the command is answered with an error saying that `$nearby` has the fields `avatars` and `objects` and no other

#### Scenario: No field of the list
- **WHEN** `handler here filter add $ev.sender.name in $nearby.avatars.name` or `handler here filter add $ev.sender.name in $nearby.objects.name` is run
- **THEN** the command is answered with an error saying that a list the bot keeps has no fields

#### Scenario: On the left
- **WHEN** `handler here filter add $nearby.avatars contains $ev.sender` is run
- **THEN** the command is answered with an error naming `$nearby.avatars` and saying that it stands on the right of `in` and `not in` only

#### Scenario: Not asked for null
- **WHEN** `handler here filter add $nearby.avatars is not null` or `handler here pause key $nearby.avatars.get()` is run
- **THEN** the command is answered with an error naming `$nearby.avatars`

#### Scenario: Shown as written
- **WHEN** `here` has the test `$ev.sender in $nearby.avatars.must()` and `handler here show` is run
- **THEN** the test is shown as it was written

#### Scenario: Counted and searched
- **WHEN** `handler here filter add $nearby.avatars.count() > 0` and `handler here filter add ${nearby.avatars.find(name, $ev.text)} is not null` are run
- **THEN** both succeed

#### Scenario: Nearby alone, in braces
- **WHEN** `handler here filter add '${nearby.find(name, x)}' is not null` is run with `rslbot ctl`
- **THEN** the command is answered with an error naming `$nearby.avatars` and `$nearby.objects`

#### Scenario: The objects where a value is asked for
- **WHEN** `handler here action touch $nearby.objects` or `handler here filter add $nearby.objects is not null` is run
- **THEN** the command is answered with an error naming `$nearby.objects`

#### Scenario: The objects counted and searched
- **WHEN** `handler here filter add $nearby.objects.count() > 0` and `handler here filter add ${nearby.objects.find(name, $ev.text)} is not null` are run
- **THEN** both succeed

#### Scenario: A lookup after the avatars nearby
- **WHEN** `handler here filter add '${nearby.avatars.by_name("Jane Doe")}' is null` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that `by_name()` follows `$grid.avatars`, `$grid.groups` and `$nearby.objects`

#### Scenario: A lookup of an object without braces
- **WHEN** `handler here filter add '$nearby.objects.by_name(Bench)' is null` is run with `rslbot ctl`
- **THEN** the command is answered with an error naming the value, and saying that a call with arguments is written in braces

#### Scenario: A lookup after a method of the list
- **WHEN** `handler here filter add '${nearby.objects.quick().by_name(Bench)}' is null` or `handler here filter add '${nearby.objects.by_name(Bench).by_name(Bench)}' is null` is run with `rslbot ctl`
- **THEN** each is answered with an error saying that a lookup follows `$nearby.objects` or its `scan()`, once

### Requirement: The objects nearby, looked up
`${nearby.objects.by_name(NAME)}`, `${nearby.objects.by_uuid(UUID)}` and `${nearby.objects.lookup(TEXT)}` SHALL each stand for an object the bot looks up (see `bot-events`, "The lookup of an object nearby"): a `lazy<Object>`, in braces. `lookup()` looks up by a UUID where TEXT reads as one and by a name otherwise. The argument SHALL be as "The argument of a lookup of the grid" says. The object SHALL stand wherever an `Object` may, and what follows SHALL be what may follow a lazy `Object`.

#### Scenario: Touched by its name
- **WHEN** `radio` for `im:avatar` has the action `touch ${nearby.objects.by_name("Radio box")}`, and an object of that name stands 4 metres from the avatar
- **THEN** a firing touches it

#### Scenario: A name someone wrote
- **WHEN** a handler for `im:avatar` has the action `sit ${nearby.objects.by_name($ev.text)}` and John Roe sends it `bench` while an object named `Bench` stands near the avatar
- **THEN** the avatar sits on the bench

#### Scenario: A UUID kept in a variable
- **WHEN** a handler has the parameter `button` of the type `uuid` with the UUID of a door's button, a child prim, and the action `touch ${nearby.objects.by_uuid($params.button)}`
- **THEN** a firing touches the button

#### Scenario: Either
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender ${nearby.objects.lookup($ev.text).name}`
- **THEN** the sender receives `Radio box` for the message `radio box` and for a message that is the UUID of that box

#### Scenario: Where it is
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender ${nearby.objects.by_name("Radio box").distance.into<string>()}` and the box stands 4 metres from the avatar
- **THEN** the sender receives `4`, and the distance is read without another lookup

#### Scenario: Whose it is
- **WHEN** a handler has the action `im $ev.sender ${nearby.objects.by_name(Bench).owner.name}` and the bench is Jane Doe's
- **THEN** the sender receives Jane Doe's name, which is looked up as that of any avatar

#### Scenario: The object of an event
- **WHEN** a handler for `im:object` has the test `$ev.sender == ${nearby.objects.by_name("Radio box")}`
- **THEN** the test holds for a message of that box, and for a message of no other object

#### Scenario: Among the objects nearby
- **WHEN** a handler has the parameter `box` of the type `uuid` and the test `${nearby.objects.by_uuid($params.box)} in $nearby.objects`
- **THEN** the test holds where the UUID is that of a root prim in the world within the object scan's distance, and not where it is that of a child prim

#### Scenario: In a pause key
- **WHEN** `handler radio pause key ${nearby.objects.by_name($ev.text)}` is run and `radio`, which is for `im:avatar`, is enabled
- **THEN** both succeed, and the key is an `Object`

#### Scenario: A text as the UUID
- **WHEN** a handler for `im:avatar` has the test `${nearby.objects.by_uuid($ev.text)} is null` and is enabled
- **THEN** `enable` is answered with an error naming `string` and `uuid`, and with `${nearby.objects.by_uuid(hello)}` with one naming `hello` and `uuid`

#### Scenario: An object as the argument
- **WHEN** a handler for `im:object` has the test `${nearby.objects.lookup($ev.sender)} is null` and is enabled
- **THEN** `enable` is answered with an error naming `Object`, and saying that `lookup()` takes a `string` or a `uuid`

#### Scenario: No argument, or two
- **WHEN** `handler radio filter add '${nearby.objects.by_name()}' is null` or the same with `by_name(Radio, box)` is run with `rslbot ctl`
- **THEN** each is answered with an error saying that `by_name()` takes one name

#### Scenario: An absent value as the name
- **WHEN** a handler for `request` has the test `${nearby.objects.by_name($ev.text)} is null` and a teleport offer without a text arrives
- **THEN** the test holds at once, and the simulator is asked nothing

### Requirement: A lookup within a distance
A lookup of `$nearby.objects` MAY follow a `scan(DISTANCE)` (see "The objects within a distance, as written"), and SHALL then look within DISTANCE metres; after a `scan()` without a distance, and without a `scan()`, it SHALL look as far as the object scan of the region reaches. A distance that is a `$` value SHALL be read before the argument of the lookup, and where it is null the lookup SHALL give null and ask nothing.

#### Scenario: Further than the object scan reaches
- **WHEN** a handler has the action `touch ${nearby.objects.scan(96).by_name(Sign)}`, `scan_distance` is not configured, and the sign stands 80 metres from the avatar
- **THEN** a firing has the simulator describe objects within 96 metres, and touches the sign

#### Scenario: Nearer than the object is
- **WHEN** a lamp named `Lamp` stands 20 metres from the avatar and a handler has the test `${nearby.objects.scan(chat).by_name(Lamp)} is not null`
- **THEN** the test holds, and with `scan(whisper)` it does not

#### Scenario: A distance kept in a variable
- **WHEN** a handler has the parameter `reach` of the type `int` with the value `64` and the action `touch ${nearby.objects.scan($params.reach).lookup($ev.text)}`
- **THEN** a firing looks the object up within 64 metres

#### Scenario: No distance
- **WHEN** a handler has the parameter `reach` of the type `int` without a value and the test `${nearby.objects.scan($params.reach).by_name(Lamp)} is null`
- **THEN** the test holds at once, and the simulator is asked nothing

#### Scenario: Without a distance
- **WHEN** a startup script has the line `handler radio action touch ${nearby.objects.scan().by_name("Radio box")}`
- **THEN** a firing looks the box up as `${nearby.objects.by_name("Radio box")}` does

### Requirement: Reading a lookup of the objects nearby
A lookup of `$nearby.objects` SHALL be read as a lazy field is: `quick()` gives the object where the bot has it, described and with its properties, and asks the simulator nothing; `get()`, and the lookup without a method, has the bot look it up first; `must()` does as `get()` and ends the firing or turns the event away where it does not come; `ready()` is true where `quick()` gives it. A lookup SHALL be made once for an event, and the object SHALL be read as it is when the value is read.

#### Scenario: Known already
- **WHEN** `$nearby.objects` was looked up a minute ago and a handler has the test `${nearby.objects.by_name("Radio box").quick()} is not null`
- **THEN** the test holds as the event arrives, and the simulator is asked nothing

#### Scenario: Not known, as it is
- **WHEN** nothing has started the object scan in the region and a handler has the test `${nearby.objects.by_name("Radio box").quick()} is null`
- **THEN** the test holds at once, though the box stands beside the avatar, and the simulator is asked nothing

#### Scenario: Waited for
- **WHEN** a handler has the test `${nearby.objects.by_name("Radio box")} is not null` in a region where nothing has started the object scan
- **THEN** the test holds once the simulator has named the box, and the handler acts on the event

#### Scenario: Not there
- **WHEN** a handler has the test `${nearby.objects.by_name("No such thing")} is null`
- **THEN** the test holds once the lookup has failed, and the operator log has the line of a failed lookup with the handler and the value as it was written

#### Scenario: Must
- **WHEN** a handler has the action `touch ${nearby.objects.by_name($ev.text).must()}` and the message is `No such thing`
- **THEN** the firing ends without a touch, with a line in the operator log, and the handler stays enabled

#### Scenario: Ready or not
- **WHEN** a handler has the test `${nearby.objects.by_name("Radio box").ready()} == false`
- **THEN** the test holds while the bot does not have the box with its name, and nothing is waited for

#### Scenario: Two handlers, one lookup
- **WHEN** two handlers for `im:avatar` each read `${nearby.objects.by_name($ev.text)}` and the message `Radio box` arrives
- **THEN** the simulator is asked once, and both go on when the box is found

#### Scenario: A field after a method
- **WHEN** a handler has the action `im $ev.sender ${nearby.objects.by_name($ev.text).must().owner.name}` and is enabled
- **THEN** `enable` succeeds, and a firing looks the owner's name up

#### Scenario: Read again later in an action
- **WHEN** a handler has the commands `touch ${nearby.objects.by_name(Cart)}`, `sleep 10s` and `im $ev.sender ${nearby.objects.by_name(Cart).distance.into<string>()}`, and the cart rolls from 4 to 9 metres away during the sleep
- **THEN** the cart is looked up once, and the sender receives `9`

#### Scenario: After a teleport in an action
- **WHEN** a handler has the commands `touch ${nearby.objects.by_name(Bell)}`, `tp Welcome` and `touch ${nearby.objects.by_name(Bell)}`, and each region has a bell
- **THEN** the third command looks the bell up in `Welcome`, and touches the bell of that region

### Requirement: Casting into an object
`into<Object>()` after a value that is a `string` or a `uuid` SHALL stand for the object `lookup()` of `$nearby.objects` gives for that value: a `lazy<Object>`, read, typed and refused as that lookup is, and written without braces. `quick()`, `get()`, `must()` and `ready()` MAY follow it, and after them or without them what may follow an `Object`. After a value of any other type it SHALL be refused by `enable`, as "A cast that is refused" says.

#### Scenario: A UUID kept in a variable
- **WHEN** a handler for `im:avatar` has the parameter `box` of the type `uuid` and the action `touch $params.box.into<Object>()`
- **THEN** a firing touches the object of that UUID, as with `${nearby.objects.lookup($params.box)}`

#### Scenario: A name someone wrote
- **WHEN** a handler for `im:avatar` has the action `sit $ev.text.into<Object>()` and John Roe sends it `bench` while an object named `Bench` stands near the avatar
- **THEN** the avatar sits on the bench

#### Scenario: A UUID someone wrote
- **WHEN** John Roe sends that handler the UUID of the bench
- **THEN** the avatar sits on the bench

#### Scenario: Must after a cast
- **WHEN** a handler has the action `touch $ev.text.into<Object>().must()` and the message is `No such thing`
- **THEN** the firing ends without a touch, and the handler stays enabled

#### Scenario: Quick after a cast
- **WHEN** a handler has the test `$ev.text.into<Object>().quick() is not null`
- **THEN** the test holds for the name of an object the bot has with its properties, and the simulator is asked nothing

#### Scenario: A field after a cast
- **WHEN** a handler has the test `$params.box.into<Object>().placement == hud`
- **THEN** the test holds where the UUID is that of a HUD the avatar wears

#### Scenario: An object into an object
- **WHEN** a handler for `im:object` has the test `$ev.sender.into<Object>() in $nearby.objects` and is enabled
- **THEN** `enable` is answered with an error naming `Object` twice

#### Scenario: A number into an object
- **WHEN** a handler for `money:received` has the action `touch $ev.amount.into<Object>()` and is enabled
- **THEN** `enable` is answered with an error naming `amount` and `Object`

### Requirement: A template
`$"TEXT"` SHALL stand for TEXT with the values written in it put in: a `string`. In TEXT `${`, a value without its `$`, and `}` SHALL be a value, read when the template is; everything else SHALL be text as it is written, a `$` with no `{` after it too. A template SHALL stand wherever a value that is a `string` may, SHALL be one argument, and SHALL NOT be read again as text. A text between double quotes without the `$` in front SHALL stay text.

#### Scenario: A greeting
- **WHEN** `greet` for `im:avatar` has the action `im $ev.sender $"Hello, ${ev.sender.name}!"` and Jane Doe sends the avatar `hi`
- **THEN** Jane Doe receives the one message `Hello, Jane Doe!`

#### Scenario: Without the dollar
- **WHEN** `greet` has the action `im $ev.sender "Hello, ${ev.sender.name}!"` and Jane Doe sends the avatar `hi`
- **THEN** Jane Doe receives `Hello, ${ev.sender.name}!`, as before

#### Scenario: Blanks are kept
- **WHEN** a handler for `im:avatar` has the action `say $"a   b: ${ev.text}"` and the message is `hi`
- **THEN** the avatar says `a   b: hi`, with the three blanks

#### Scenario: A dollar that starts no value
- **WHEN** a handler has the parameter `n` of the type `int` with the value `5` and the action `say $"costs $${params.n}, or L$5 for you"`
- **THEN** the avatar says `costs $5, or L$5 for you`

#### Scenario: Among other words
- **WHEN** `greet` has the action `im $ev.sender $"Hi, ${ev.sender.name}." how are you` and Jane Doe sends the avatar a message
- **THEN** Jane Doe receives `Hi, Jane Doe. how are you`

#### Scenario: In a test
- **WHEN** a handler for `im:avatar` has the test `$ev.text == $"hello ${me.name}"` and the bot's avatar is Russel Bot
- **THEN** the test holds for the message `hello Russel Bot`, and for no other

#### Scenario: In braces
- **WHEN** `greet` has the action `im ${ev.sender} ${"Hello, ${ev.sender.name}!"}` and Jane Doe sends the avatar `hi`
- **THEN** Jane Doe receives `Hello, Jane Doe!`

#### Scenario: In a pause key
- **WHEN** `handler greet pause key $"${ev.sender.uuid}/${ev.text}"` is run and `greet`, which is for `im:avatar`, is enabled
- **THEN** both succeed, and the key is a `string`

#### Scenario: Written into a variable
- **WHEN** `note` for `im:avatar` has the parameter `last` of the type `string` and the action `handler this param last set $"${ev.sender.name}: ${ev.text}"`, and Jane Doe sends the avatar `hi`
- **THEN** `last` holds `Jane Doe: hi`

#### Scenario: The argument of a lookup
- **WHEN** a handler for `im:avatar` has the action `im ${grid.avatars.by_name($"${ev.text} Resident")} hello` and John Roe sends it `jane`
- **THEN** the avatar named `jane Resident` is looked up, and receives `hello`

#### Scenario: Not read again
- **WHEN** a handler for `im:avatar` has the action `say $"${ev.text}"` and the message is `${me.name} --type busy`
- **THEN** the avatar says `${me.name} --type busy`

### Requirement: The values of a template
A value of a template SHALL be a `string`, or of a type `into<string>()` casts, put in as that cast gives it. A lazy value SHALL be read as `get()` reads it where no method is written after it. Where a value is null the template SHALL be null. `enable` SHALL refuse a template with a value of another type, naming the type and saying that a template takes text, and one with a value the handler's event does not have.

#### Scenario: A number
- **WHEN** a handler has the parameter `n` of the type `int` with the value `-3` and the action `say $"n is ${params.n}"`
- **THEN** the avatar says `n is -3`, as with `${params.n.into<string>()}`

#### Scenario: A UUID
- **WHEN** a handler for `im:avatar` has the action `say $"from ${ev.sender.uuid}"`
- **THEN** the avatar says `from ` and the sender's UUID in its 36 characters

#### Scenario: A count
- **WHEN** a handler has the action `say $"${friends.count()} friends"` and the avatar has 12 friends
- **THEN** the avatar says `12 friends`

#### Scenario: A record
- **WHEN** a handler for `im:avatar` has the action `say $"Hello, ${ev.sender}"` and is enabled
- **THEN** `enable` is answered with an error naming `Avatar`, and saying that a template takes text, as `${ev.sender.name}`

#### Scenario: A bool
- **WHEN** a handler has the action `say $"ready: ${friends.ready()}"` and is enabled
- **THEN** `enable` is answered with an error naming `bool`

#### Scenario: A lazy value
- **WHEN** `greet` has the action `im $ev.sender $"Hello, ${ev.sender.display_name}!"`, and an avatar whose display name the bot does not know sends a message that the grid answers with `JD` a second later
- **THEN** the avatar receives `Hello, JD!`, a second or more after its message

#### Scenario: A lookup that fails
- **WHEN** `greet` has that action and the lookup of the display name fails
- **THEN** no instant message goes out, and the operator log names `greet` and the template

#### Scenario: A value read as it is
- **WHEN** `greet` has the action `im $ev.sender $"Hello, ${ev.sender.display_name.quick()}!"` and an avatar whose display name the bot does not know sends a message
- **THEN** no lookup is waited for, and no instant message goes out

#### Scenario: Null in a test
- **WHEN** a handler for `request` has the test `$"offer: ${ev.text}" is null` and a teleport offer without a text arrives
- **THEN** the test holds

#### Scenario: A value the event does not have
- **WHEN** a handler for `im:avatar` has the action `say $"paid ${ev.amount}"` and is enabled
- **THEN** `enable` is answered with an error naming `amount`

### Requirement: Writing a template
A written template SHALL go on to the double quote that closes it, with `\"` and `\\` inside as in any part between double quotes, and `\$` SHALL stand for a `$` that starts no value. A `${` without its `}`, braces that hold no value, a template in a value of a template, a template that is not closed and anything after the closing quote SHALL be refused when the command is run, with an error naming the template.

#### Scenario: A quote inside
- **WHEN** a handler for `im:avatar` has the action `say $"she said \"${ev.text}\" and left"` and the message is `hi`
- **THEN** the avatar says `she said "hi" and left`

#### Scenario: A dollar and a brace as text
- **WHEN** a handler has the action `say $"write \${ev.text} for the text"`
- **THEN** the avatar says `write ${ev.text} for the text`

#### Scenario: A quoted argument in a value
- **WHEN** a handler has the action `im $ev.sender $"Her UUID is ${grid.avatars.by_name(\"Jane Doe\").uuid}"`
- **THEN** a firing looks Jane Doe up, and the sender receives `Her UUID is ` and her UUID

#### Scenario: A line end inside
- **WHEN** a startup script has `handler greet action im $ev.sender $"Hello, ${ev.sender.name}.` on one line and `I am a bot."` on the next
- **THEN** the action has one command, and Jane Doe receives the two sentences with a line end between them

#### Scenario: Braces that are not closed
- **WHEN** `handler greet action say $"Hello, ${ev.sender.name"` is run
- **THEN** the command is answered with an error naming the template, saying that the braces of a value are closed with `}` and that `\$` writes a `$` as text, and `greet` has no new command

#### Scenario: Braces around no value
- **WHEN** `handler greet action say $"costs ${5}"` is run
- **THEN** the command is answered with an error naming `${5}`, and saying what a value is

#### Scenario: Something after the quote
- **WHEN** `handler greet action say $"Hello".lower()` or `handler greet action say ${"Hello".lower()}` is run
- **THEN** each is answered with an error saying that nothing follows a template

#### Scenario: A template in a template
- **WHEN** `handler greet action say $"to ${grid.avatars.by_name($\"${ev.text} Resident\").name}"` is run
- **THEN** the command is answered with an error saying that a value of a template holds no template

#### Scenario: Not closed
- **WHEN** `rslbot ctl` is given the argument `$"Hello` as the text of `handler greet action say`
- **THEN** the command is answered with an error saying that a template is closed with a double quote

### Requirement: A template kept in a variable
`$$params.NAME`, `$$globals.NAME` and `$$parent.params.NAME` SHALL each stand for the template whose TEXT is the text the variable holds when the value is read: read, typed and standing as a written template is. In braces it is `${$params.NAME}`. The variable SHALL be a `string`, which `enable` checks. Anything else after `$$`, a path after the name, and `$${` SHALL be refused when the command is run. Where the variable has no value the template SHALL be null.

#### Scenario: A message kept in a parameter
- **WHEN** `greet` for `im:avatar` has the parameter `message_template` of the type `string` with the value `Hello, ${ev.sender.name}!` and the action `im $ev.sender $$params.message_template`, and Jane Doe sends the avatar `hi`
- **THEN** Jane Doe receives `Hello, Jane Doe!`

#### Scenario: With one dollar
- **WHEN** `greet` has the action `im $ev.sender $params.message_template` instead
- **THEN** Jane Doe receives `Hello, ${ev.sender.name}!`, the text as the parameter holds it

#### Scenario: The text as it is set
- **WHEN** `handler greet param message_template set "Hello, ${ev.sender.name}!"` is run
- **THEN** the parameter holds `Hello, ${ev.sender.name}!`: a part between double quotes is text

#### Scenario: Changed between two messages
- **WHEN** the operator sets `message_template` to `Bye, ${ev.sender.name}.` after Jane Doe's first message
- **THEN** her second message is answered with `Bye, Jane Doe.`, and the action is as it was

#### Scenario: A global, and a parameter of the handler depended on
- **WHEN** a handler has the action `say $$globals.motd` and another, which depends on `greet`, the action `say $$parent.params.message_template`
- **THEN** each says its variable's text with the values put in

#### Scenario: In braces
- **WHEN** `greet` has the action `im ${ev.sender} ${$params.message_template}`
- **THEN** Jane Doe receives `Hello, Jane Doe!`

#### Scenario: A text without values
- **WHEN** `message_template` is `back in an hour`
- **THEN** Jane Doe receives `back in an hour`

#### Scenario: The text of an event
- **WHEN** `handler greet action im $ev.sender $$ev.text` or `handler greet action say $$me.name` is run
- **THEN** each is answered with an error saying that a kept template is a parameter or a global, written `$$params.NAME`, `$$globals.NAME` or `$$parent.params.NAME`

#### Scenario: A path after the name
- **WHEN** `handler greet action say $$params.message_template.lower()` is run
- **THEN** the command is answered with an error saying that nothing follows a template

#### Scenario: The second dollar before a brace
- **WHEN** `handler greet action say $${params.message_template}` is run
- **THEN** the command is answered with an error naming `${$params.message_template}` as the form in braces

#### Scenario: Not a text
- **WHEN** a handler has the parameter `n` of the type `int` and the action `say $$params.n`, or the parameter `names` of the type `set<string>` and the action `say $$params.names`, and is enabled
- **THEN** `enable` is answered with an error naming the type and `string`

#### Scenario: No value
- **WHEN** `message_template` has no value and Jane Doe sends the avatar a message
- **THEN** no instant message goes out, and the operator log names `greet` and `$$params.message_template`

### Requirement: A kept template that does not read
`enable` SHALL read the text the variable of a kept template holds then, and SHALL refuse the handler where a written template of that text would be refused. Where the text does not read so when the value is read later, the template SHALL be null, and the operator log SHALL have a line naming the handler, the variable and what is wrong; the handler SHALL stay enabled. A value of a kept template SHALL hold no template, and what a value puts in SHALL NOT be read as a template.

#### Scenario: Refused by enable
- **WHEN** `message_template` is `Hello, ${ev.sender}` and `handler greet enable` is run
- **THEN** the command is answered with an error naming `$$params.message_template` and `Avatar`, and `greet` stays disabled

#### Scenario: Changed to a text that does not read
- **WHEN** `greet` is enabled, the operator sets `message_template` to `Hello, ${ev.sendr.name}`, and Jane Doe sends the avatar a message
- **THEN** no instant message goes out, the operator log names `greet`, `$$params.message_template` and `sendr`, and `greet` stays enabled

#### Scenario: Braces that are not closed
- **WHEN** the operator sets `message_template` to `Hello, ${ev.sender.name` while `greet` is enabled, and a message arrives
- **THEN** no instant message goes out, and the operator log says that the braces of a value are closed with `}`

#### Scenario: Put right again
- **WHEN** the operator then sets `message_template` to `Hello, ${ev.sender.name}!`
- **THEN** the next message is answered with `Hello, Jane Doe!`

#### Scenario: A template that reads itself
- **WHEN** `message_template` is `again: ${$params.message_template}` and `handler greet enable` is run
- **THEN** the command is answered with an error saying that a value of a template holds no template

#### Scenario: A dollar as text
- **WHEN** `handler greet param message_template set "costs \${5}"` is run and a message arrives
- **THEN** the sender receives `costs ${5}`

#### Scenario: A value that is looked up
- **WHEN** `message_template` is `Hello, ${ev.sender.display_name}!` and an avatar whose display name the bot does not know sends a message
- **THEN** the bot asks for the name first, as for a written template

#### Scenario: What somebody wrote
- **WHEN** `message_template` is `You wrote: ${ev.text}`, `greet` has the parameter `secret`, and Jane Doe sends the avatar `${params.secret}`
- **THEN** Jane Doe receives `You wrote: ${params.secret}`

### Requirement: Ding in an action
An action SHALL use `ding FILE SINK [SINK...]` (see `sound-notifications`), carried out and answered as that command is. FILE SHALL be written out or a value of the type `string`, a template among them; it SHALL be checked against the sounds directory when the command is carried out. Each SINK SHALL be written out, and a SINK that is no sink, or a `ding` without one, SHALL be refused when the action is set.

#### Scenario: A ding for every message
- **WHEN** `greet` for `im:avatar` has the action `ding message-new-instant.ogg local`, and Jane Doe sends the avatar a message
- **THEN** the sound plays once on the bot's machine

#### Scenario: The file as a parameter
- **WHEN** `greet` has the parameter `tone` of the type `string` with the value `bell.ogg` and the action `ding $params.tone web`
- **THEN** `handler greet enable` succeeds, and every open page plays `bell.ogg` when `greet` fires

#### Scenario: Unknown sink
- **WHEN** `handler greet action ding bell.ogg speaker` is run
- **THEN** the command is answered with an error naming `speaker`, `local` and `web`, and the action is not set

#### Scenario: A sink as a value
- **WHEN** `handler greet action ding bell.ogg $params.sink` is run
- **THEN** the command is answered with an error saying that a sink is written out

#### Scenario: A file that is missing when it fires
- **WHEN** `greet` has the commands `try ding gone.ogg local` and `im $ev.sender hello`, and `gone.ogg` is not in the sounds directory when Jane Doe sends the avatar a message
- **THEN** the ding is refused with a line in the operator log, and Jane Doe receives `hello`

### Requirement: Handlers for attachments restored
A handler for `attachments_restored` that is enabled after the event fired in the current login SHALL be handed that event once, when it is enabled: the same event, with the `time`, `missing` and `compared` it fired with, to that handler alone, through its filter, pause and rate limit as any event. Each such enabling SHALL hand it once more. Enabling before the event fired in the current login, or while there is no session, SHALL hand nothing; the handler is handed the event when it fires.

#### Scenario: Enabled before the login
- **WHEN** the head of the startup script makes and enables `hud` for `attachments_restored` with the action `touch <item uuid> --prim Play`
- **THEN** `hud` acts once, when the event fires after the login, and the prim `Play` of the HUD is touched

#### Scenario: Enabled after it fired
- **WHEN** `attachments_restored` fired 5 minutes ago in this login, and `rslbot ctl handler late enable` is run for `late`, a handler for `attachments_restored` with the action `say outfit complete`
- **THEN** the avatar says `outfit complete` right after the handler is enabled, and no other handler for `attachments_restored` acts again

#### Scenario: Enabled again
- **WHEN** `late` acted on the event at its enabling, is disabled, and is enabled again in the same login
- **THEN** `late` is handed the event once more

#### Scenario: Enabled before it fired
- **WHEN** `early` for `attachments_restored` is enabled 2 seconds after the login, and the event fires 8 seconds later
- **THEN** `early` is handed the event once, when it fires, and nothing at its enabling

#### Scenario: A filter on what is missing
- **WHEN** `hud` for `attachments_restored` has the test `$ev.missing not contains <item uuid>`, and the event fires with the HUD's item in `missing`
- **THEN** `hud` does not act, at the firing or at a later enabling in the same login

#### Scenario: A new login
- **WHEN** the session is lost after `attachments_restored` fired, and `late` is enabled before the new login's event has fired
- **THEN** `late` is handed nothing at its enabling, and is handed the new login's event when it fires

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

### Requirement: Granting part of a request
`accept REQUEST KIND...` SHALL grant a script permission request only those of its kinds that a KIND names. Each KIND SHALL be one of `anim`, `attach`, `controls` and `camera` written out, a `RequestKind`, or a list or a set of `RequestKind`. The rest of the request SHALL NOT be granted, and the request SHALL be answered and forgotten as `accept` answers one. A kind the request does not ask for SHALL be passed over.

#### Scenario: One of two
- **WHEN** a handler for `request:script` has the action `accept $ev anim`, and a script asks for permission to trigger animations and to take controls
- **THEN** the script is granted animations and not controls, `perms waiting` lists the request no longer, and the operator log names the handler, what was granted and what was not

#### Scenario: From a local
- **WHEN** the action has `local grant type set<RequestKind>`, `local grant add camera`, `local grant add anim` and `accept $ev $locals.grant`, and a script asks for animations alone
- **THEN** the script is granted animations

### Requirement: Nothing left to grant
`accept REQUEST KIND...` where no KIND names a kind the request asks for SHALL be refused with a text saying that it grants nothing of the request, naming the kinds it asks for, and the request SHALL go on waiting. KIND SHALL be refused when the action is set where it is written out and is no script permission's kind, and by `enable` where the handler is for no `request` event that a script can make (`request` or `request:script`).

#### Scenario: None asked for
- **WHEN** the action is `accept $ev camera` and a script asks for animations
- **THEN** the `accept` is refused, the action has failed, and the request waits

#### Scenario: A teleport offer
- **WHEN** `handler tp action accept $ev anim` is run for the handler `tp` for `request:tp`, and `handler tp enable` is run
- **THEN** `enable` is answered with an error saying that kinds to grant are for a script's request

#### Scenario: Not a permission
- **WHEN** `handler s action accept $ev tp` is run
- **THEN** the command is answered with an error naming `tp` and the four kinds a script asks for
