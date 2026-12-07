## MODIFIED Requirements

### Requirement: Values in a command
In a filter test, a pause key and an action, an argument that is `$ev`, `$ev.` with a path of fields, `$params.` with a parameter's name, or `$me`, alone or with a path of fields, SHALL stand for that value. A field of a path that is lazy MAY be followed by a method (see "Methods of a lazy value"). On the right of `in` and `not in`, `$friends` and `$groups` SHALL stand for the lists the bot keeps (see `value-lists`). An argument that starts with `$` and a letter and is none of these SHALL be an error. A value SHALL be put in as one argument, with its type, and SHALL NOT be read again as text: not split into arguments, and not read for a channel, an option or a name.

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

### Requirement: The bot's own avatar
`$me` SHALL be the bot's own avatar, of the type `Avatar`: its `uuid` the one the login gave, its `name` the name the bot logs in with, and its `display_name` lazy, as every avatar's is. A test, a pause key and an action SHALL read it as it is when the event arrives. It SHALL be absent until a login has succeeded, and SHALL stay known when a session ends.

#### Scenario: Who answers for the sender
- **WHEN** `mine` for `request:script` has the test `$ev.sender.person == $me` and the action `accept $ev`, and a script in an object the bot's own avatar owns asks for permission to trigger animations
- **THEN** the bot grants it, and the request of a script in Jane Doe's object is left waiting

#### Scenario: A field of the avatar
- **WHEN** a handler has the test `$ev.sender.uuid != $me.uuid`
- **THEN** `enable` succeeds

#### Scenario: A field of a later change
- **WHEN** a handler has the test `$me.online == true` and is enabled
- **THEN** `enable` is answered with an error naming `online`

#### Scenario: Before the first login
- **WHEN** an event arrives before any login has succeeded and a handler for it has the test `$ev.sender != $me`
- **THEN** the test does not hold

### Requirement: When a handler acts
For an event a handler is handed, the bot SHALL read the filter when the event arrives, or as soon after as the lookups it needs are answered (see "A filter that waits"), and SHALL let a firing that passed it wait its turn. When the turn comes it SHALL look at the pause, then at the rate limit, and then carry out the action. A firing that the filter or a running pause turns away SHALL start no pause and SHALL NOT count towards the rate limit.

#### Scenario: Two messages close together
- **WHEN** `greet` has the pause `2h` and the key `$ev.sender`, and Jane Doe sends two messages before the action for the first has been answered
- **THEN** `greet` acts on the first only

#### Scenario: Order of handlers
- **WHEN** two enabled handlers are for `im:avatar` and an avatar sends a message
- **THEN** both act on it, in the order the handlers were made

### Requirement: A membership test that cannot be decided
A membership test SHALL NOT hold, whatever its operator, when LEFT is absent, when LIST is a list the bot keeps and does not know (see `value-lists`), or when LEFT equals no element while the list holds an avatar by name and the lookup of the name of the avatar on the left has failed (see "An avatar compared by name"). The handler SHALL NOT act on the event, and nothing SHALL be written to the operator log for it.

#### Scenario: No confirmed owner
- **WHEN** `scripts` has the test `$ev.sender.person not in banned` and a script asks for permissions whose object has no owner the grid has confirmed
- **THEN** the test does not hold

#### Scenario: Groups not listed yet
- **WHEN** a handler for `request:group` has the test `$ev.group not in $groups` and an invitation arrives before the grid has listed the avatar's groups
- **THEN** the test does not hold

#### Scenario: A name the bot does not know
- **WHEN** the list `banned` holds `John Roe` by name, a handler for `im` has the test `$ev.sender.person not in banned`, an object sends the avatar a message whose owner the bot knows by UUID and not by name, and the lookup of the owner's name fails
- **THEN** the test does not hold, and the operator log has the line of the failed lookup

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
- **WHEN** a handler for `im:avatar` has the test `$ev.sender.display_name not contains x`, an avatar whose display name the bot does not know sends a message, and the lookup of the name fails
- **THEN** the test does not hold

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
- **WHEN** a handler for `request:inventory` has the expression `$ev.sender.person is null or $ev.sender.person not in banned`
- **THEN** it holds for an offer from a group's object and for one from Jane Doe, who is not in `banned`, and not for one from John Roe, who is

#### Scenario: Null after another operator
- **WHEN** a handler for `im` has the test `$ev.sender.owner == null` and is enabled
- **THEN** `enable` is answered with an error saying that an absent value is tested with `is null`

#### Scenario: Null after a lookup
- **WHEN** a handler for `im:avatar` has the test `$ev.sender.display_name is null`
- **THEN** the test waits for the lookup of the name, holds when the lookup fails, and does not hold when the grid gives a name

## ADDED Requirements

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
A method SHALL be written after a lazy field and nowhere else, in a filter test, a pause key and a command of an action alike. A name before `()` that is none of the four SHALL be refused when the test or the command is added, and a method after a field that is not lazy, and a field after `ready()`, by `enable`. The value of `quick()`, `get()` and `must()` SHALL have the type of the field's value.

#### Scenario: Not a lazy field
- **WHEN** a handler for `im` has the test `$ev.text.get() == hello` and is enabled
- **THEN** `enable` is answered with an error saying that `text` is no lazy field

#### Scenario: No such method
- **WHEN** `handler greet filter add $ev.sender.display_name.fetch() == JD` is run
- **THEN** the command is answered with an error naming `fetch` and the four methods

#### Scenario: After ready
- **WHEN** a handler has the test `$ev.sender.owner.ready().name == x` and is enabled
- **THEN** `enable` is answered with an error saying that `ready()` gives a `bool`

#### Scenario: Typed as the value
- **WHEN** `greet` for `im:object` has the action `im $ev.sender.owner.must() hello` and is enabled
- **THEN** `enable` is answered with an error naming `Avatar | Group` and `Avatar`, as for `$ev.sender.owner`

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
- **WHEN** a handler for `im:object` has the expression `$ev.sender in boxes or $ev.sender.person in trusted` and an object in `boxes` that does not say who owns it sends a message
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
- **WHEN** the list `trusted` holds `Jane Doe` by name, a handler for `money:received` has the test `$ev.party in trusted`, and Jane Doe, whose names the bot has not looked up, pays the avatar
- **THEN** her name is looked up, and the test holds

#### Scenario: Equal to a written name
- **WHEN** a handler for `friend:online` has the test `$ev.avatar == jane.doe` and Jane Doe, whose name the event does not carry, comes online
- **THEN** her name is looked up, and the test holds

#### Scenario: A list of UUIDs
- **WHEN** the list `trusted` holds avatars by UUID only
- **THEN** a test `$ev.party in trusted` is decided at once, and nothing is asked of the grid
