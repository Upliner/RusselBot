## ADDED Requirements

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
- **WHEN** `spend` for `money:received` has the commands `global budget remove $ev.amount` and `im $ev.sender thanks`, the global `budget` of the type `amount` is L$100, and the avatar is paid L$250
- **THEN** the first command is refused, the action ends there with its line in the operator log, `budget` is still L$100, and no message is sent

#### Scenario: Refused under try
- **WHEN** the first command of `spend` is `try global budget remove $ev.amount`, and the avatar is paid L$250
- **THEN** `budget` is still L$100 and the message is sent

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
`count()` after anything but a list of values SHALL be refused by `enable`, with an error that names the type and says that `count()` is for a list and a set: a text, a number, a record and a variable that is neither a list nor a set among them. Nothing SHALL follow `count()`. After a list the bot keeps (`$friends`, `$groups` and `$nearby.avatars`) it SHALL be refused when it is written, as every method but those of such a list is.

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
- **THEN** `enable` is answered with an error saying that nothing follows `count()`

#### Scenario: After count of a variable
- **WHEN** `handler greet filter add $params.seen.count().x > 1` is run
- **THEN** the command is answered with an error saying that nothing follows `count()`

#### Scenario: After lower
- **WHEN** a handler has the test `$ev.text.lower().count() > 3` and is enabled
- **THEN** `enable` is answered with an error saying that nothing follows `lower()`

#### Scenario: A list the bot keeps
- **WHEN** `handler greet filter add $friends.count() > 10` is run
- **THEN** the command is answered with an error saying that `$friends` is a list the bot keeps and no value

#### Scenario: A method that is none
- **WHEN** `handler greet filter add $ev.permissions.size() > 2` is run
- **THEN** the command is answered with an error that lists the methods, `count()` among them

## MODIFIED Requirements

### Requirement: Values in a command
In a filter test, a pause key and an action, an argument that is `$ev`, `$ev.` with a path of fields, `$params.` with a parameter's name, `$globals.` with a global variable's name, `$parent.params.` with a parameter's name, or `$me`, alone or with a path of fields, SHALL stand for that value. A field of a path that is lazy MAY be followed by a method (see "Methods of a lazy value"), and a value that is a `string`, a parameter, a global and a parameter of the handler depended on among them, by `lower()` (see "Text in lower case"), a list of values, a variable that is a list or a set among them, by `count()` (see "The count of a list"), and a value that is a `time` by `zone(ZONE)` and a field of the `localtime` it gives (see "A time in a zone"). "A variable as a value" says what a parameter and a global stand for, "The parameters of the handler depended on" what `$parent.params.NAME` reads, and "Membership tests" where one that is a list or a set stands. On the right of `in` and `not in`, `$friends`, `$groups` and `$nearby.avatars` SHALL stand for the lists the bot keeps (see `value-lists`), alone or with a method, and `$friends.ready()`, `$groups.ready()` and `$nearby.avatars.ready()` SHALL stand for a `bool` wherever a value may stand (see "Methods of a list the bot keeps", "Whether a kept list is ready" and "Writing the avatars nearby"). An argument that starts with `$` and a letter and is none of these SHALL be an error. A value SHALL be put in as one argument, with its type, and SHALL NOT be read again as text: not split into arguments, and not read for a channel, an option or a name.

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

### Requirement: A variable as a value
`$params.NAME`, `$globals.NAME` and `$parent.params.NAME` SHALL stand for the value of a variable that is neither a list nor a set, with the variable's type, wherever a value of that type may stand. Nothing SHALL follow the name but `lower()` after a `string` and `count()` after a list or a set. A variable that is a list or a set SHALL be no value for a command or a pause key, and `enable` SHALL refuse it there; its count is one (see "The count of a list").

#### Scenario: A number two handlers share
- **WHEN** the global `floor` of the type `amount` is L$100, and `thanks` and `big` for `money:received` each have a test on `$ev.amount` against `$globals.floor`
- **THEN** both read L$100, and both read L$500 for the next payment after `global floor set 500`

#### Scenario: An enum
- **WHEN** `scripts` for `request:script` has the parameter `wanted` of the type `RequestKind` with the value `anim` and the test `$ev.kind == $params.wanted`
- **THEN** the test holds for a request to trigger animations and not for one to take controls

#### Scenario: A field after a variable
- **WHEN** `handler club filter add $params.spot.x > 100` is run
- **THEN** the command is answered with an error saying that nothing follows a parameter or a global but `lower()` and `count()`

#### Scenario: A set where a value is asked for
- **WHEN** `tp` has the parameter `trusted` of the type `set<Avatar>` and the action `im $params.trusted hello`, and `handler tp enable` is run
- **THEN** the command is answered with an error naming `set<Avatar>` and `Avatar`

#### Scenario: A set by its count
- **WHEN** `tp` has the parameter `trusted` of the type `set<Avatar>` and the pause key `$params.trusted.count()`, and `handler tp enable` is run
- **THEN** the command succeeds, where the set itself as the key is refused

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
- **THEN** the command is answered with an error saying that nothing follows a parameter but `lower()` and `count()`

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

### Requirement: Enabling a handler
`handler NAME enable` SHALL be answered with an error, and leave the handler disabled, unless: the handler has an action; a handler for `timer` has a pace; every field its tests, pause key and action name exists on its event; every parameter, its own or of the handler it depends on, and every global they read exists and, where it is neither a list nor a set, has a value; every variable its action writes exists, and a number it counts on with `add` or `remove` has a value; every test and every command of the action fits its types, the values an action writes among them (see "The values an action writes"); and, for every enabled handler of its family, the values of each `pause start` fit the pause key of the handler it names. A parameter the handler does not read SHALL NOT be asked for a value, one it only writes among them, but for a number it counts on. `enable` on an enabled handler SHALL succeed and say that nothing changed.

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
