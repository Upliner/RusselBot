## MODIFIED Requirements

### Requirement: Values in a command
In a filter test, a pause key and an action, an argument that is `$ev`, `$ev.` with a path of fields, `$params.` with a parameter's name, or `$me`, alone or with a path of fields, SHALL stand for that value. A field of a path that is lazy MAY be followed by a method (see "Methods of a lazy value"). On the right of `in` and `not in`, `$friends` and `$groups` SHALL stand for the lists the bot keeps (see `value-lists`), alone or with a method, and `$friends.ready()` and `$groups.ready()` SHALL stand for a `bool` wherever a value may stand (see "Methods of a list the bot keeps" and "Whether a kept list is ready"). An argument that starts with `$` and a letter and is none of these SHALL be an error. A value SHALL be put in as one argument, with its type, and SHALL NOT be read again as text: not split into arguments, and not read for a channel, an option or a name.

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

### Requirement: Membership tests
`LEFT in LIST` SHALL hold when LEFT equals one of the list's elements, and `LEFT not in LIST` when it equals none. LIST SHALL be the name of a list of `value-lists`, or `$friends` or `$groups`, each of the two alone or with `quick()`, `get()` or `must()` (see "Methods of a list the bot keeps"). LEFT SHALL be a value of the list's type, or of a union that has that type as a member, which equals an element only when it is that member. Anything else on either side, a list that does not exist and a list of the type `any` SHALL be refused by `enable`.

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
- **THEN** the command is answered with an error saying that the right of `in` is a list's name, `$friends` or `$groups`

#### Scenario: A kept list with a method
- **WHEN** `tp` for `request:tp` has the test `$ev.sender in $friends.quick()`
- **THEN** the test holds for the offer of Jane Doe, a friend, and not for John Roe's, as `$ev.sender in $friends` does

### Requirement: A membership test that cannot be decided
A membership test SHALL NOT hold, whatever its operator, when LEFT is absent, when LIST is a list the bot keeps that is not ready and is read with `quick()`, or one whose lookup has failed (see `value-lists`), or when LEFT equals no element while the list holds an avatar by name and the lookup of the name of the avatar on the left has failed (see "An avatar compared by name"). The handler SHALL NOT act on the event, and nothing SHALL be written to the operator log for it but the line of a lookup that failed.

#### Scenario: No confirmed owner
- **WHEN** `scripts` has the test `$ev.sender.person not in banned` and a script asks for permissions whose object has no owner the grid has confirmed
- **THEN** the test does not hold

#### Scenario: Groups not listed yet
- **WHEN** a handler for `request:group` has the test `$ev.group not in $groups.quick()` and an invitation arrives before the grid has listed the avatar's groups
- **THEN** the test does not hold, nothing is waited for, and the operator log has no line

#### Scenario: A name the bot does not know
- **WHEN** the list `banned` holds `John Roe` by name, a handler for `im` has the test `$ev.sender.person not in banned`, an object sends the avatar a message whose owner the bot knows by UUID and not by name, and the lookup of the owner's name fails
- **THEN** the test does not hold, and the operator log has the line of the failed lookup

#### Scenario: Groups that do not come
- **WHEN** a handler for `request:group` has the test `$ev.group not in $groups`, an invitation arrives before the grid has listed the avatar's groups, and the list does not come within 5 seconds
- **THEN** the test does not hold, and the operator log has the line of the failed lookup

### Requirement: When an expression holds
`A and B` SHALL hold when both parts hold, and `A or B` when at least one does. A test that does not hold for the reason "A test on an absent value" or "A membership test that cannot be decided" gives SHALL not hold in an expression either, so that an expression holds only where it holds without that test. An expression SHALL have no `not` of its own, and nothing SHALL be written to the operator log for an event an expression turns away.

#### Scenario: The other branch
- **WHEN** the expression is `$ev.sender in balls or $ev.sender.person in trusted` and an object in `balls` that a group owns asks for permissions
- **THEN** the expression holds, though `$ev.sender.person` is absent

#### Scenario: Absent on every branch
- **WHEN** the expression is `$ev.sender.person in trusted or $ev.sender.person not in banned` and an object that a group owns asks for permissions
- **THEN** the expression does not hold

#### Scenario: A list the bot does not know
- **WHEN** the expression is `$ev.group in $groups.quick() or $ev.group in clubs`, the grid has not listed the avatar's groups yet, and an invitation arrives into a group that the list `clubs` holds
- **THEN** the expression holds

#### Scenario: No not
- **WHEN** `handler scripts filter expression not ( $ev.sender in banned )` is run
- **THEN** the command is answered with an error naming `not` and saying that every operator has a form of its own for it

## ADDED Requirements

### Requirement: Methods of a list the bot keeps
On the right of `in` and `not in`, `$friends` and `$groups` SHALL take `quick()`, `get()` or `must()`. `quick()` SHALL read the list as it is and SHALL never wait: where the list is not ready, the test does not hold. `get()` SHALL wait for the list first where it is not ready (see `value-lists`, "The lookup behind a list the bot keeps"). `must()` SHALL do as `get()` and turn the event away where the list does not come.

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
- **WHEN** a handler has the expression `$ev.group in clubs or $ev.group in $groups` and an invitation into a group in `clubs` arrives before the grid has listed the avatar's groups
- **THEN** the expression holds at once, and `$groups` is not waited for

### Requirement: Whether a kept list is ready
`$friends.ready()` and `$groups.ready()` SHALL be values of the type `bool`, true exactly where the list was ready as the event arrived, and SHALL stand wherever a `bool` may, as `ready()` of a lazy field does. They SHALL never wait. On the right of `in` and `not in`, `ready()` SHALL be refused when the test is added, and so SHALL any other name before `()`, a method after the name of a list of `value-lists`, and a field after a method.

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
- **THEN** the command is answered with an error saying that only `$friends` and `$groups` take a method

#### Scenario: Still no value
- **WHEN** `handler greet action im $friends.get() hello` or `handler greet filter add $friends.quick() is null` is run
- **THEN** the command is answered with an error naming `$friends`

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
