## MODIFIED Requirements

### Requirement: Values in a command
In a filter test, a pause key and an action, an argument that is `$ev`, `$ev.` with a path of fields, `$params.` with a parameter's name, or `$me`, alone or with a path of fields, SHALL stand for that value. A field of a path that is lazy MAY be followed by a method (see "Methods of a lazy value"), and a value that is a `string`, a parameter among them, by `lower()` (see "Text in lower case"). On the right of `in` and `not in`, `$friends`, `$groups` and `$nearby.avatars` SHALL stand for the lists the bot keeps (see `value-lists`), alone or with a method, and `$friends.ready()`, `$groups.ready()` and `$nearby.avatars.ready()` SHALL stand for a `bool` wherever a value may stand (see "Methods of a list the bot keeps", "Whether a kept list is ready" and "Writing the avatars nearby"). An argument that starts with `$` and a letter and is none of these SHALL be an error. A value SHALL be put in as one argument, with its type, and SHALL NOT be read again as text: not split into arguments, and not read for a channel, an option or a name.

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

### Requirement: Membership tests
`LEFT in LIST` SHALL hold when LEFT equals one of the list's elements, and `LEFT not in LIST` when it equals none. LIST SHALL be the name of a list of `value-lists`, or `$friends`, `$groups` or `$nearby.avatars`, each of the three alone or with `quick()`, `get()` or `must()` (see "Methods of a list the bot keeps"). LEFT SHALL be a value of the list's type, or of a union that has that type as a member, which equals an element only when it is that member. Anything else on either side, a list that does not exist and a list of the type `any` SHALL be refused by `enable`.

#### Scenario: A listed avatar
- **WHEN** the list `trusted` of the type `Avatar` holds Jane Doe, `tp` for `request:tp` has the test `$ev.sender in trusted`, and Jane Doe and John Roe each offer the avatar a teleport
- **THEN** the test holds for Jane Doe's offer only

#### Scenario: The sender itself, or who answers for it
- **WHEN** `scripts` for `request:script` has the test `$ev.sender.person in trusted` and a script in an object the grid says Jane Doe owns asks for permissions
- **THEN** the test holds, and a test `$ev.sender in trusted` in a handler for `request` does not hold for that request, since an object is no avatar

#### Scenario: Not in
- **WHEN** the list `banned` of the type `Avatar` holds John Roe and `tp` has the test `$ev.sender not in banned`
- **THEN** the test holds for Jane Doe's offer and not for John Roe's

#### Scenario: An empty list
- **WHEN** the list `trusted` holds nothing
- **THEN** `$ev.sender in trusted` holds for no offer, and `$ev.sender not in trusted` for every offer

#### Scenario: An object of one of the avatar's groups
- **WHEN** `deeded` for `request:script` has the test `$ev.sender.owner in $groups` and a script in an object that one of the avatar's groups owns asks for permissions
- **THEN** the test holds, and it does not hold for an object an avatar owns

#### Scenario: Wrong type
- **WHEN** `tp` has the test `$ev.text in trusted`, the list `trusted` has the type `Avatar`, and `handler tp enable` is run
- **THEN** the command is answered with an error naming `string` and `Avatar`

#### Scenario: A value on the right
- **WHEN** `handler tp filter add $ev.sender in $ev.kinds` is run
- **THEN** the command is answered with an error saying that the right of `in` is a list's name, `$friends`, `$groups` or `$nearby.avatars`

#### Scenario: A kept list with a method
- **WHEN** `tp` for `request:tp` has the test `$ev.sender in $friends.quick()`
- **THEN** the test holds for the offer of Jane Doe, a friend, and not for John Roe's, as `$ev.sender in $friends` does

#### Scenario: Someone who is here
- **WHEN** `here` for `im:avatar` has the test `$ev.sender in $nearby.avatars` and the action `im $ev.sender "come over"`, Jane Doe is in the region with the avatar and John Roe is not, and each sends the avatar a message
- **THEN** Jane Doe receives `come over`, and John Roe receives nothing

#### Scenario: An object is no avatar nearby
- **WHEN** a handler for `im` has the test `$ev.sender not in $nearby.avatars`, the list is ready, and an object in the region sends the avatar a message
- **THEN** the test holds, since an object is no avatar

### Requirement: Methods of a list the bot keeps
On the right of `in` and `not in`, `$friends`, `$groups` and `$nearby.avatars` SHALL each take `quick()`, `get()` or `must()`. `quick()` SHALL read the list as it is and SHALL never wait: where the list is not ready, the test does not hold. `get()` SHALL wait for the list first where it is not ready (see `value-lists`, "The lookup behind a list the bot keeps"). `must()` SHALL do as `get()` and turn the event away where the list does not come.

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

### Requirement: Whether a kept list is ready
`$friends.ready()`, `$groups.ready()` and `$nearby.avatars.ready()` SHALL be values of the type `bool`, true exactly where the list was ready as the event arrived, and SHALL stand wherever a `bool` may, as `ready()` of a lazy field does. They SHALL never wait. On the right of `in` and `not in`, `ready()` SHALL be refused when the test is added, and so SHALL any other name before `()`, a method after the name of a list of `value-lists`, and a field after a method.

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
- **WHEN** `handler tp filter add $ev.sender in trusted.get()` is run
- **THEN** the command is answered with an error saying that only `$friends`, `$groups` and `$nearby.avatars` take a method

#### Scenario: Still no value
- **WHEN** `handler greet action im $friends.get() hello` or `handler greet filter add $friends.quick() is null` is run
- **THEN** the command is answered with an error naming `$friends`

#### Scenario: Nearby, ready or not
- **WHEN** a handler for `im:avatar` has the test `$nearby.avatars.ready() == true`
- **THEN** the test holds for a message that arrives once the simulator has listed the region's avatars, does not hold for one that arrives after an arrival and before that, and nothing is waited for

## ADDED Requirements

### Requirement: Writing the avatars nearby
`$nearby.avatars` SHALL be written whole: `$nearby` alone, `$nearby` with another field, and a field after `avatars` SHALL be refused when the test or the command is added, with an error naming `$nearby.avatars`. Like every list the bot keeps it SHALL be no value: it stands on the right of `in` and `not in` only, `is null` does not ask it, and no pause key and no command takes it.

#### Scenario: Nearby alone
- **WHEN** `handler here filter add $ev.sender in $nearby` is run
- **THEN** the command is answered with an error naming `$nearby.avatars`

#### Scenario: Objects are not built
- **WHEN** `handler here filter add $ev.sender in $nearby.objects` is run
- **THEN** the command is answered with an error saying that `$nearby` has the field `avatars` and no other

#### Scenario: No field of the list
- **WHEN** `handler here filter add $ev.sender.name in $nearby.avatars.name` is run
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
