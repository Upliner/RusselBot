# Spec Delta

## MODIFIED Requirements

### Requirement: Values in a command
In a filter test, a pause key and an action, an argument that is `$ev`, `$ev.` with a path of fields, or `$params.` with a parameter's name SHALL stand for that value. On the right of `in` and `not in`, `$friends` and `$groups` SHALL stand for the lists the bot keeps (see `value-lists`). An argument that starts with `$` and a letter and is none of these SHALL be an error. A value SHALL be put in as one argument, with its type, and SHALL NOT be read again as text: not split into arguments, and not read for a channel, an option or a name.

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

### Requirement: Filter tests
OP SHALL be `==`, `!=`, `in` or `not in`. For `==` and `!=`, with the equality `bot-events` gives, LEFT SHALL be a value of a scalar type other than `any`, of an enum, or an `Avatar`, an `Object`, a `Group` or an `Experience`, and RIGHT SHALL be a value of the same type, or written out and read as LEFT's type. An `Avatar` SHALL be written as a UUID or a name, an `Object`, a `Group` and an `Experience` as a UUID. For `in` and `not in`, "Membership tests" says what the two sides are. A test that does not fit this SHALL be refused by `enable`.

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
- **WHEN** `handler greet filter add $ev.text contains help` is run
- **THEN** the command is answered with an error naming `==`, `!=`, `in` and `not in`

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

### Requirement: Commands an action may use
An action SHALL use only `im` (see `message-send`), `accept` and `decline` with a request (see "Answering a request"), and the forms `pause start` and `pause reset` of `handler` on a handler of its own family. Any other command, `handler` on another family and any other form of `handler` SHALL be answered with an error when the action is set. A handler for a `sent` event whose action uses `im` SHALL be refused by `enable`, since each message it sent would fire it again.

#### Scenario: Not for an action
- **WHEN** `handler greet action say hello` is run
- **THEN** the command is answered with an error naming `say` and the commands an action may use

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

### Requirement: Enabling a handler
`handler NAME enable` SHALL be answered with an error, and leave the handler disabled, unless: the handler has an action; every parameter has a value; every field its tests, pause key and action name exists on its event; every test and every command of the action fits its types; every list its tests name exists and has a type other than `any`; and, for every enabled handler of its family, the values of each `pause start` fit the pause key of the handler it names. `enable` on an enabled handler SHALL succeed and say that nothing changed.

#### Scenario: Parameter without a value
- **WHEN** `greet` has the parameter `message` with no value and `handler greet enable` is run
- **THEN** the command is answered with an error naming `message` and `param set`

#### Scenario: No action
- **WHEN** `greet` has an event and no action and `handler greet enable` is run
- **THEN** the command is answered with an error naming `action`

#### Scenario: Family checked
- **WHEN** `greet` has the pause key `$ev.sender` and `$ev.text`, `greet:pause` has the action `handler greet pause start $ev.to`, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `greet:pause` and the two values of the key

#### Scenario: No such list
- **WHEN** `tp` for `request:tp` has the test `$ev.sender in trusted`, there is no list `trusted`, and `handler tp enable` is run
- **THEN** the command is answered with an error naming `trusted` and `list trusted type`

#### Scenario: A list without a type
- **WHEN** the list `trusted` was made by `list trusted add "Jane Doe"` alone, `tp` has the test `$ev.sender in trusted`, and `handler tp enable` is run
- **THEN** the command is answered with an error saying that `trusted` needs a type

### Requirement: What an action causes
An event that a command of an action causes SHALL be handed to no handler of this capability, `sent` events excepted. A `sent` event of an action's command SHALL carry `by` as `handler`. The `moved` and `state` events that a command of an action causes SHALL fire as `bot-events` says, a `moved` event with `by` as `handler` and the handler's name.

#### Scenario: A handler's own message
- **WHEN** `greet` answers Jane Doe with an instant message and `greet:pause` is for `sent:im`
- **THEN** `greet:pause` is handed the `sent:im` event of that answer

#### Scenario: An accepted teleport offer
- **WHEN** the handler `tp` accepts Jane Doe's teleport offer with `accept $ev` and the acceptance is handed to the simulator
- **THEN** a `moved:tp` event fires with `by` as `handler`, naming `tp`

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

## ADDED Requirements

### Requirement: Membership tests
`LEFT in LIST` SHALL hold when LEFT equals one of the list's elements, and `LEFT not in LIST` when it equals none. LIST SHALL be the name of a list of `value-lists`, or `$friends` or `$groups`. LEFT SHALL be a value of the list's type, or of a union that has that type as a member, which equals an element only when it is that member. Anything else on either side, a list that does not exist and a list of the type `any` SHALL be refused by `enable`.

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

### Requirement: Membership of a list of values
When LEFT is a list of values, as `kinds` of a `request` event is, `LEFT in LIST` SHALL hold when every value of LEFT is in the list, and `LEFT not in LIST` when none of them is. The values of LEFT SHALL have the list's type. For a LEFT that holds no value both SHALL hold.

#### Scenario: Every permission is listed
- **WHEN** the list `harmless` of the type `RequestKind` holds `anim` and `controls`, `scripts` for `request:script` has the test `$ev.permissions in harmless`, and a script asks for permission to trigger animations and to take controls in one request
- **THEN** the test holds

#### Scenario: One permission is not listed
- **WHEN** the same handler is handed the request of a script that asks to trigger animations and to attach
- **THEN** the test does not hold

#### Scenario: Not in is not the opposite
- **WHEN** the list `dangerous` holds `attach`, and a script asks to trigger animations and to attach in one request
- **THEN** neither `$ev.permissions in dangerous` nor `$ev.permissions not in dangerous` holds

#### Scenario: Nothing granted
- **WHEN** RLV is off and a handler for `request:script` has the test `$ev.granted in harmless`
- **THEN** the test holds for every script's request, since `granted` holds nothing

### Requirement: A membership test that cannot be decided
A membership test SHALL NOT hold, whatever its operator, when LEFT is absent, when LIST is a list the bot keeps and does not know (see `value-lists`), or when LEFT equals no element while the list holds an avatar by name and the bot does not know the name of the avatar on the left. The handler SHALL NOT act on the event, and nothing SHALL be written to the operator log for it.

#### Scenario: No confirmed owner
- **WHEN** `scripts` has the test `$ev.sender.person not in banned` and a script asks for permissions whose object has no owner the grid has confirmed
- **THEN** the test does not hold

#### Scenario: Groups not listed yet
- **WHEN** a handler for `request:group` has the test `$ev.group not in $groups` and an invitation arrives before the grid has listed the avatar's groups
- **THEN** the test does not hold

#### Scenario: A name the bot does not know
- **WHEN** the list `banned` holds `John Roe` by name, a handler for `im` has the test `$ev.sender.person not in banned`, and an object sends the avatar a message whose owner the bot knows by UUID and not by name
- **THEN** the test does not hold

### Requirement: Answering a request
`accept VALUE` and `decline VALUE` in an action SHALL accept or decline the request VALUE stands for, as the `accept` and `decline` commands of `permission-requests` do for the request of that number, with what "Whose commands an action's are" says. VALUE SHALL be a value of the type `Request` (see `bot-events`, "The request as a value"). A written word in its place, a kind and any further argument SHALL be answered with an error when the action is set.

#### Scenario: Offers of friends
- **WHEN** the handler `tp` is for `request:tp`, has the test `$ev.sender in $friends` and the action `accept $ev`, and Jane Doe, a friend, offers the avatar a teleport
- **THEN** the avatar is teleported to Jane Doe, and an offer of John Roe, who is no friend, waits

#### Scenario: Declined
- **WHEN** the handler `nofriends` is for `request:friend` with the action `decline $ev`, and John Roe offers the avatar friendship
- **THEN** John Roe's viewer is told that the offer was declined, and `perms waiting` does not list it

#### Scenario: Every sort with one handler
- **WHEN** the handler `all` is for `request`, has the test `$ev.sender.person in trusted` and the action `accept $ev`, and Jane Doe, who is in `trusted`, gives the avatar a notecard and then offers a teleport
- **THEN** both are accepted

#### Scenario: A kind written out
- **WHEN** `handler tp action accept tp` is run
- **THEN** the command is answered with an error saying that `accept` in an action takes the request, `$ev`

#### Scenario: Held back by RLV
- **WHEN** a collar holds `unsit`, the avatar sits, and the handler `tp` fires with `accept $ev` for Jane Doe's teleport offer
- **THEN** the avatar stays, the offer waits, and the operator log names `tp`, `unsit` and the collar

### Requirement: An action pays nothing
`accept` in an action SHALL NOT pay. An invitation into a group that costs L$ to join SHALL be refused as `accept group` without `--pay` is (see `permission-requests`, "Invitations with a fee are not accepted by themselves"), and SHALL go on waiting.

#### Scenario: An invitation with a fee
- **WHEN** the handler `clubs` is for `request:group` with the action `accept $ev`, and Jane Doe invites the avatar into a group that costs L$250 to join
- **THEN** the avatar does not join, nothing is paid, the invitation waits, and the operator log names `clubs` and the fee

#### Scenario: Free invitations only
- **WHEN** `clubs` has the test `$ev.fee == 0` and the same invitation arrives
- **THEN** `clubs` does not act on it

### Requirement: A request that no longer waits
When the turn of a firing for a `request` event comes and its request no longer waits, the bot SHALL drop the firing before it looks at the pause: it SHALL NOT carry out the action, start a pause, count the firing towards the rate limit or write a line to the operator log. The scripted handlers SHALL have their turn after the handler that holds the auto-accept rules (see `permission-requests`, "Deciding a request").

#### Scenario: Accepted by the rules first
- **WHEN** the rule for `tp` is `all`, the handler `note` is for `request:tp` with the action `im $ev.sender "one moment"`, and Jane Doe offers the avatar a teleport
- **THEN** the rules accept the offer, `note` sends nothing, and the operator log has no line of `note`

#### Scenario: Two handlers for one request
- **WHEN** the handlers `first` and `second` are both for `request:friend` with the action `accept $ev`, and Jane Doe offers friendship
- **THEN** `first` accepts the offer, and `second` neither acts nor writes a line

#### Scenario: Answered while the action runs
- **WHEN** the handler `tp` has the action `im $ev.sender "on my way"` followed by `accept $ev`, and the operator declines the offer before the `accept` is carried out
- **THEN** the `accept` is refused as that of a request that does not wait, and the operator log names `tp` and the reason
