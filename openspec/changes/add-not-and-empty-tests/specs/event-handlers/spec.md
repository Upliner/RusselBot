## MODIFIED Requirements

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

### Requirement: Filter expressions
An expression SHALL be tests joined with `and` and `or`, with `(` and `)` around a part of it and `not` before a test or a bracket (see "Not in an expression"), each a word of its own. `&&` SHALL be read as `and` and `||` as `or`, and `and` SHALL bind before `or`. A test in an expression SHALL be written as one that `filter add` takes. An expression that does not read so SHALL be answered with an error when it is added, naming the word it stopped at, and SHALL change nothing.

#### Scenario: This object or its owner
- **WHEN** `handler scripts filter expression $ev.sender in balls or $ev.sender.person in trusted` is run
- **THEN** the filter has one entry, which holds for a request from an object in `balls` and for one from an object whose owner is in `trusted`

#### Scenario: And before or
- **WHEN** the expression is `$ev.fee == 0 and $ev.sender in trusted or $ev.group in clubs`
- **THEN** it holds for an invitation into a group in `clubs` that costs L$250, and with brackets around `$ev.sender in trusted or $ev.group in clubs` it does not

#### Scenario: The other spelling
- **WHEN** `handler scripts filter expression $ev.sender in balls || $ev.sender.person in trusted` is run
- **THEN** the entry is the one the words `or` would give

#### Scenario: A word that is a value
- **WHEN** the expression is `$ev.text == or or $ev.text == and`
- **THEN** it holds for the message `or` and for the message `and`, since the word after an operator is the test's right side

#### Scenario: A bracket that is not closed
- **WHEN** `handler scripts filter expression ( $ev.sender in balls or $ev.sender.person in trusted` is run
- **THEN** the command is answered with an error saying that a `)` is missing, and the filter is unchanged

#### Scenario: Two tests with nothing between
- **WHEN** `handler scripts filter expression $ev.sender in balls $ev.sender.person in trusted` is run
- **THEN** the command is answered with an error naming `$ev.sender.person` and saying that `and` or `or` is expected

#### Scenario: A bracket inside a word
- **WHEN** `handler scripts filter expression ($ev.sender in balls)` is run
- **THEN** the command is answered with an error naming `($ev.sender` and saying that a bracket is a word of its own

#### Scenario: Nothing in the brackets
- **WHEN** `handler scripts filter expression ( )` or `handler scripts filter expression` is run
- **THEN** the command is answered with an error saying that a test is expected

### Requirement: When an expression holds
`A and B` SHALL hold when both parts hold, and `A or B` when at least one does. A test that does not hold for the reason "A test on an absent value" or "A membership test that cannot be decided" gives SHALL not hold in an expression either, and SHALL be not decided there (see "The three outcomes of a test"): neither it nor `not` over it holds, so that an expression holds only where it would hold whichever way that test had come out. Nothing SHALL be written to the operator log for an event an expression turns away.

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
- **WHEN** the expression has no `not`, as `$ev.sender.person in banned and $ev.kind == anim` has none, and a script in an object that a group owns asks for permissions
- **THEN** the first test, which is not decided, is as one that does not hold: the expression does not hold, whatever the script asks for

#### Scenario: Not over an absent value
- **WHEN** the expression is `not ( $ev.sender.person in banned )` and an object that a group owns asks for permissions
- **THEN** the expression does not hold, as the test `$ev.sender.person not in banned` does not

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

## ADDED Requirements

### Requirement: Not in an expression
In an expression, `not` SHALL stand before a test or before a `(`, as a word of its own, and `!` SHALL be read as `not`. It SHALL take the one test or the one bracket after it, and so bind before `and`. `handler NAME show` SHALL give the word `not` wherever either was written. An expression in which neither a test nor a `(` follows `not` SHALL be answered with an error when it is added, and SHALL change nothing.

#### Scenario: Over a bracket
- **WHEN** `handler scripts filter expression not ( $ev.sender in balls or $ev.sender.person in trusted )` is run on the handler for `request:script`
- **THEN** the filter has one entry, which holds for a request from an object that is not in `balls` and that John Roe owns, who is not in `trusted`, and holds neither for one from an object in `balls` nor for one from an object of Jane Doe, who is in `trusted`

#### Scenario: Before a test
- **WHEN** the expression is `not $ev.kind == anim and $ev.sender in balls`
- **THEN** it holds for a request for controls from an object in `balls` and for no request for animations, since `not` takes the first test alone

#### Scenario: The other spelling of not
- **WHEN** `handler scripts filter expression ! ( $ev.sender in balls || $ev.sender.person in trusted )` is run
- **THEN** the entry is the one the word `not` would give

#### Scenario: Not as it is shown
- **WHEN** `handler scripts filter expression ! ( $ev.sender in balls || $ev.sender.person in trusted ) && ! $ev.kind == anim` was run
- **THEN** `handler scripts show` gives the entry as `not ( $ev.sender in balls or $ev.sender.person in trusted ) and not $ev.kind == anim`, and that line is read back to the same expression

#### Scenario: Twice
- **WHEN** the expression is `not not $ev.kind == anim`
- **THEN** it holds for a request for animations and for no other, and `show` gives both words

#### Scenario: Before an operator's own not
- **WHEN** the expression is `not $ev.sender not in balls`
- **THEN** it is `not` over the test of four words `$ev.sender not in balls`, and holds for a request from an object in `balls`

#### Scenario: Not as a value
- **WHEN** a handler for `im` has the expression `$ev.text == not or $ev.text == !`
- **THEN** it holds for the message `not` and for the message `!`, since the word after an operator is the test's right side

#### Scenario: Nothing after it
- **WHEN** `handler scripts filter expression not`, `handler scripts filter expression $ev.kind == anim and not` or `handler scripts filter expression not or $ev.kind == anim` is run
- **THEN** the command is answered with an error saying that a test or a `(` is expected after `not`, and the filter is unchanged

#### Scenario: Not inside a word
- **WHEN** `handler scripts filter expression !( $ev.sender in balls )` or `handler scripts filter expression !$ev.kind == anim` is run
- **THEN** the command is answered with an error naming the word and saying that `!` is a word of its own

### Requirement: No not in filter add
`handler NAME filter add` SHALL take one test and no `not` before it: `handler NAME filter add not LEFT OP RIGHT`, and the same with `!`, SHALL be answered with an error naming `filter expression`, and SHALL change nothing. The forms an operator has of its own, `not in`, `not contains`, `not starts`, `not ends` and `is not`, SHALL stay as they are, in `filter add` and in an expression.

#### Scenario: Not before the test of filter add
- **WHEN** `handler scripts filter add not $ev.sender in balls` is run
- **THEN** the command is answered with an error naming `handler scripts filter expression`, and `scripts` has no new test

#### Scenario: The operator's own form
- **WHEN** `handler scripts filter add $ev.sender not in balls` is run
- **THEN** the test is added as before

### Requirement: The three outcomes of a test
A test SHALL come out in one of three ways: it holds, it does not hold, or it is not decided. It SHALL be not decided exactly where "A test on an absent value", "A membership test that cannot be decided", "An empty text on the right", "Empty tests" or "A kept list that is not known, in an empty test" says that it does not hold whatever its operator. A test with `is null` or `is not null` SHALL always be decided. An entry of a filter SHALL hold only where it comes out as holding.

#### Scenario: Each of the three
- **WHEN** the list `banned` holds John Roe, and a handler for `request:script` has the test `$ev.sender.person in banned`
- **THEN** the test holds for a script in an object John Roe owns, does not hold for one in an object Jane Doe owns, and is not decided for one in an object that a group owns, for which `$ev.sender.person not in banned` is not decided either

#### Scenario: Null is decided
- **WHEN** the expression is `not ( $ev.sender.person is null )`
- **THEN** it holds for a script in an object Jane Doe owns and not for one in an object that a group owns, as `$ev.sender.person is not null` does

#### Scenario: Neither form holds, and both are decided
- **WHEN** the list `dangerous` holds `attach`, and a script asks to trigger animations and to attach in one request
- **THEN** `$ev.permissions in dangerous` and `$ev.permissions not in dangerous` both do not hold and both are decided: `not` over either holds

### Requirement: What not gives
`not` over a part that holds SHALL NOT hold, and over a part that does not hold SHALL hold. Over a part that is not decided it SHALL be not decided, so that neither the part nor `not` over it lets an event through. `not` over a test on a single value SHALL therefore hold exactly where the negative form that the test's operator has of its own holds.

#### Scenario: No avatar behind it
- **WHEN** the list `banned` holds John Roe, and a handler for `request:script` has the expression `not ( $ev.sender.person in banned )`
- **THEN** the expression holds for a script in an object Jane Doe owns, and holds neither for one in an object John Roe owns nor for one in an object that a group owns

#### Scenario: Let through on purpose
- **WHEN** the expression is `$ev.sender.person is null or not ( $ev.sender.person in banned )`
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
- **WHEN** the list `dangerous` holds `attach`, and a handler for `request:script` has the expression `not ( $ev.permissions not in dangerous )`
- **THEN** it holds for a script that asks to trigger animations and to attach, and not for one that asks to trigger animations only

#### Scenario: Not every one of them
- **WHEN** the list `harmless` holds `anim` and `controls`, and a handler for `request:script` has the expression `not ( $ev.permissions in harmless )`
- **THEN** it holds for a script that asks to trigger animations and to attach, and not for one that asks to trigger animations and to take controls

### Requirement: And and or over a part that is not decided
`A and B` SHALL NOT hold when a part does not hold; otherwise it SHALL be not decided when a part is not decided, and SHALL hold when every part holds. `A or B` SHALL hold when a part holds; otherwise it SHALL be not decided when a part is not decided, and SHALL NOT hold when no part holds. Without a `not` above it, a part that is not decided SHALL so be as one that does not hold, as "When an expression holds" says.

#### Scenario: Decided by the other part of and
- **WHEN** the list `banned` holds John Roe, a handler for `request:script` has the expression `not ( $ev.sender.person in banned and $ev.kind == anim )`, and a script in an object that a group owns asks to take controls
- **THEN** the expression holds, since the second test does not hold; and for the same object asking to trigger animations it does not hold, since the first test is not decided

#### Scenario: Decided by the other part of or
- **WHEN** the expression is `not ( $ev.sender.person in banned or $ev.sender in balls )`
- **THEN** it holds for a script in an object Jane Doe owns that is not in `balls`, and holds neither for one in a group's object that is in `balls`, where the `or` holds, nor for one in a group's object that is not, where the `or` is not decided

### Requirement: No part of an expression read that cannot matter
An expression with `not` SHALL be read as "A filter that waits" says of any: from left to right, and no part SHALL be read whose outcome cannot change whether the entry holds, so that it makes no lookup. A part that follows one that is not decided SHALL be read where it can still decide the entry, as inside a `not` over an `and`.

#### Scenario: Settled under not
- **WHEN** a handler for `im:object` has the expression `not ( $ev.sender in boxes or $ev.sender.person in banned )` and an object in `boxes` that does not say who owns it sends a message
- **THEN** the expression does not hold at once, and the simulator is not asked who owns the object

#### Scenario: Read on under not
- **WHEN** a handler for `im:object` has the expression `not ( $ev.sender.person.quick() in banned and $ev.text == "!go" )` and an object whose owner the bot has not been told sends `hello`
- **THEN** the second test is read though the first is not decided, and the expression holds

#### Scenario: Not read without not
- **WHEN** a handler for `im:object` has the expression `$ev.sender.person.quick() in banned and $ev.sender.owner in $groups`, and an object whose owner the bot has not been told sends a message before the grid has listed the avatar's groups
- **THEN** the expression does not hold at once, and `$groups` is not waited for

### Requirement: Empty tests
`LEFT is empty` SHALL hold when LEFT is a text of no characters or a list that holds nothing, and `LEFT is not empty` when LEFT is a text or a list that holds something. `empty` SHALL be written out, and SHALL have this meaning after `is` and `is not` only. For an absent LEFT neither SHALL hold, whatever the operator: an absent value is not empty, and is tested with `is null`.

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
- **THEN** the test holds while `word` is set to the empty text, and no longer once `handler help param set word hi` is run

#### Scenario: Empty in an expression
- **WHEN** a handler for `dialog` has the expression `$ev.buttons is empty or $ev.buttons contains OK`
- **THEN** it holds for a text box and for a menu with `OK` and `Cancel`, and not for a menu with `Yes` and `No`

#### Scenario: Empty under not
- **WHEN** a handler for `dialog_closed` has the expression `not ( $ev.answer is empty )`
- **THEN** it holds for a dialog answered with `hi`, and holds neither for a text box answered with the empty text nor for an ignored dialog

### Requirement: What an empty test may read
LEFT of `is empty` and `is not empty` SHALL be a value of the type `string`, a list of values, or a list the bot keeps (see "Empty tests on a list the bot keeps"). `enable` SHALL refuse a LEFT of any other type, naming the type. After any other operator the word `empty` SHALL be the word it is, read as that operator reads its right side. `is empty` SHALL be for a filter only, as "What a test with is may read" says of `is`.

#### Scenario: Neither a text nor a list
- **WHEN** a handler for `request:group` has the test `$ev.sender is empty` or the test `$ev.fee is empty`, and is enabled
- **THEN** `enable` is answered with an error naming the value and its type, and saying that `is empty` asks about a text or a list

#### Scenario: A parameter without a type
- **WHEN** `help` has the parameter `word` with no type and the test `$params.word is empty`, and is enabled
- **THEN** `enable` is answered with an error saying that `word` needs the type `string`

#### Scenario: The word after another operator
- **WHEN** a handler for `im` has the test `$ev.text == empty`
- **THEN** the test holds for the message `empty` and not for a message with no text

#### Scenario: A list compared with the word
- **WHEN** a handler for `dialog` has the test `$ev.buttons == empty` and is enabled
- **THEN** `enable` is answered with an error naming `$ev.buttons` and the tests a list of values takes, `is empty` among them

#### Scenario: A list the operator made
- **WHEN** `handler tp filter add trusted is empty` is run
- **THEN** the command is answered with an error saying that `trusted` is no value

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
