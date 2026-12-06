## MODIFIED Requirements

### Requirement: Filter tests
OP SHALL be `==`, `!=`, `in`, `not in`, `<`, `<=`, `>`, `>=`, `contains`, `starts` or `ends`, each of the last three alone or after `not`, or `is` or `is not`. For `==` and `!=`, with the equality `bot-events` gives, LEFT SHALL be a value of a scalar type other than `any`, of an enum, or an `Avatar`, an `Object`, a `Group` or an `Experience`, and RIGHT SHALL be a value of the same type, or written out and read as LEFT's type. LEFT MAY be a value of a union when RIGHT is a value of one of its members. An `Avatar` SHALL be written as a UUID or a name, an `Object`, a `Group` and an `Experience` as a UUID. "Membership tests", "Comparisons of numbers", "Tests on text", "Null tests" and "Type tests" say what the two sides of the other operators are. A test that does not fit this SHALL be refused by `enable`.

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
- **WHEN** `greet` for `im` has the test `$ev.sender.person not in banned` and an object with no known owner sends the avatar an instant message
- **THEN** `greet` does not act on it, and with the expression `$ev.sender.person is null or $ev.sender.person not in banned` in its place it does

## ADDED Requirements

### Requirement: Null tests
`LEFT is null` SHALL hold when LEFT is absent, and `LEFT is not null` when it has a value (see `bot-events`, "Absent values"): `null` SHALL be how an absent value is written, and SHALL be written after `is` and `is not` only. LEFT SHALL be a value of any type. A list that holds nothing and a text that is empty SHALL NOT be null.

#### Scenario: No avatar behind it
- **WHEN** a handler for `request:script` has the test `$ev.sender.person is null`
- **THEN** the test holds for a script in an object that a group owns and for one whose owner the grid has not confirmed, and does not hold for an object Jane Doe owns

#### Scenario: A name the bot knows
- **WHEN** `greet` for `im:avatar` has the test `$ev.sender.display_name is not null` and the action `im $ev.sender $ev.sender.display_name`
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
- **THEN** the command is answered with an error saying that `is` takes `null` or one of `Avatar`, `Object`, `System` and `Group`

### Requirement: What a test with is may read
A test with `is` SHALL be checked by `enable` as "Enabling a handler" says of a test: LEFT SHALL be a field its handler's event has, and a list the bot keeps SHALL be no value there. A value that is never absent MAY be tested with `is null`. The word after `is` or `is not` SHALL NOT be a `$` value, and `not is` SHALL be answered with an error naming `is not`. `is` SHALL be for a filter only: a pause key and a command of an action that read an absent value SHALL give the firing up as before.

#### Scenario: No such field
- **WHEN** a handler for `im` has the test `$ev.sender.colour is null` and is enabled
- **THEN** `enable` is answered with an error naming `colour`

#### Scenario: A value that is always there
- **WHEN** a handler for `im` has the test `$ev.text is null` and is enabled
- **THEN** `enable` succeeds, and the test holds for no message

#### Scenario: A list the bot keeps
- **WHEN** `handler greet filter add $friends is not null` is run
- **THEN** the command is answered with an error naming `$friends`

#### Scenario: The bot's own avatar
- **WHEN** a handler has the test `$me is not null`
- **THEN** the test holds once a login has succeeded and not before

#### Scenario: A value after is
- **WHEN** `handler greet filter add $ev.sender is $params.what` is run
- **THEN** the command is answered with an error saying that `is` takes `null` or a type written out

#### Scenario: Not before is
- **WHEN** `handler greet filter add $ev.sender.owner not is null` is run
- **THEN** the command is answered with an error naming `is not null`

#### Scenario: In an expression of four words
- **WHEN** `handler greet filter expression $ev.sender is not Avatar and $ev.sender.owner is not null` is run
- **THEN** the filter has one entry of two tests, each read with its `is not`

#### Scenario: A pause key
- **WHEN** `greet` has the pause key `$ev.sender.person` and no test with `is`, and an object with no known owner sends the avatar an instant message
- **THEN** the firing is given up as "An absent value in a firing" says
