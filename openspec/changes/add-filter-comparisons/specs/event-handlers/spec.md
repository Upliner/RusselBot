# Spec Delta

## MODIFIED Requirements

### Requirement: Parameters
`handler NAME param add PARAM [TYPE]` SHALL give the handler a parameter. TYPE SHALL be `string`, `int`, `bool`, `duration`, `uuid`, `amount` or `any`, and `any` when it is left out. `handler NAME param set PARAM VALUE...` SHALL set its value: the arguments joined with single spaces, read as the parameter's type. A value that does not read as the type, a parameter that exists already on `add`, and one that does not exist on `set` SHALL be answered with an error.

#### Scenario: Text of several words
- **WHEN** `handler greet param add message string` and `handler greet param set message back in  an hour` are run
- **THEN** the value of `message` is `back in an hour`

#### Scenario: Wrong type
- **WHEN** the parameter `count` has the type `int` and `handler greet param set count many` is run
- **THEN** the command is answered with an error naming `int`, and the value is unchanged

#### Scenario: An amount
- **WHEN** `handler club param add limit amount` and `handler club param set limit 100` are run
- **THEN** the value of `limit` is L$100, and `handler club param set limit -5` is answered with an error naming `amount`

### Requirement: Values in a command
In a filter test, a pause key and an action, an argument that is `$ev`, `$ev.` with a path of fields, `$params.` with a parameter's name, or `$me`, alone or with a path of fields, SHALL stand for that value. On the right of `in` and `not in`, `$friends` and `$groups` SHALL stand for the lists the bot keeps (see `value-lists`). An argument that starts with `$` and a letter and is none of these SHALL be an error. A value SHALL be put in as one argument, with its type, and SHALL NOT be read again as text: not split into arguments, and not read for a channel, an option or a name.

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

### Requirement: Filter tests
OP SHALL be `==`, `!=`, `in`, `not in`, `<`, `<=`, `>`, `>=`, or `contains`, `starts` or `ends`, each of the last three alone or after `not`. For `==` and `!=`, with the equality `bot-events` gives, LEFT SHALL be a value of a scalar type other than `any`, of an enum, or an `Avatar`, an `Object`, a `Group` or an `Experience`, and RIGHT SHALL be a value of the same type, or written out and read as LEFT's type. LEFT MAY be a value of a union when RIGHT is a value of one of its members. An `Avatar` SHALL be written as a UUID or a name, an `Object`, a `Group` and an `Experience` as a UUID. "Membership tests", "Comparisons of numbers" and "Tests on text" say what the two sides of the other operators are. A test that does not fit this SHALL be refused by `enable`.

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
- **THEN** the command is answered with an error that names the operators a test may have, `contains` and `<` among them

#### Scenario: A union against one of its members
- **WHEN** `greet` for `im` has the test `$ev.sender != $me` and is enabled
- **THEN** `enable` succeeds, and the test holds for Jane Doe's message and for an object's, while a test `$ev.sender == $me` holds for neither

#### Scenario: The owner of an object
- **WHEN** `mine` for `request:script` has the test `$ev.sender.owner == $me`
- **THEN** the test holds for a script in an object the bot's own avatar owns, and holds neither for an object Jane Doe owns nor for one a group owns

## ADDED Requirements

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
`LEFT contains RIGHT`, `LEFT starts RIGHT` and `LEFT ends RIGHT` SHALL hold when the text RIGHT is in the text LEFT, at its start, or at its end, compared letter for letter. With `not` before the operator the test SHALL hold when it is not. Both sides SHALL have the type `string`, RIGHT written out or a value. A test on any other type SHALL be refused by `enable`.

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

### Requirement: An empty text on the right
`filter add` SHALL refuse a test on text whose RIGHT is written out as the empty text, since every text contains it. When RIGHT is a value that is the empty text as the event arrives, the test SHALL NOT hold, whatever its operator.

#### Scenario: Written out
- **WHEN** `handler help filter add $ev.text contains ""` is run
- **THEN** the command is answered with an error saying that the right side is empty, and `help` has no new test

#### Scenario: An empty value
- **WHEN** `help` has the parameter `word` of the type `string` whose value is the empty text, and the test `$ev.text not contains $params.word`
- **THEN** the test holds for no message

### Requirement: The bot's own avatar
`$me` SHALL be the bot's own avatar, of the type `Avatar`: its `uuid` the one the login gave, its `name` the name the bot logs in with, and its `display_name` present when the bot knows it. A test, a pause key and an action SHALL read it as it is when the event arrives. It SHALL be absent until a login has succeeded, and SHALL stay known when a session ends.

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
