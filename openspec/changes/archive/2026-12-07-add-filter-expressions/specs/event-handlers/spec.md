## MODIFIED Requirements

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
- **WHEN** `scripts` for `request:script` has the test `$ev.kind == anim` and the expression `$ev.sender in balls or $ev.sender.person in trusted`
- **THEN** `scripts` acts on a request for animations from an object in `balls` and on one from an object Jane Doe, who is in `trusted`, owns, and on no request for controls

#### Scenario: An expression removed by number
- **WHEN** `scripts` has that test as entry 1 and that expression as entry 2, and `handler scripts filter remove 2` is run on the disabled handler
- **THEN** the handler has the one test, and acts on every request for animations

### Requirement: Changing a handler
The forms `event`, `action`, `param add`, `filter add`, `filter expression`, `filter remove`, `filter clear`, `pause key` and `pause on` SHALL be answered with an error for an enabled handler, the error naming `disable`. The forms `param set`, `pause period`, `rate period` and `rate limit` SHALL work on an enabled handler and apply at once.

#### Scenario: Filter of an enabled handler
- **WHEN** `greet` is enabled and `handler greet filter clear` is run
- **THEN** the command is answered with an error naming `handler greet disable`, and the filter is unchanged

#### Scenario: Value of an enabled handler
- **WHEN** `greet` is enabled and `handler greet param set message Away` is run
- **THEN** the next action of `greet` uses `Away`

#### Scenario: An expression for an enabled handler
- **WHEN** `handler scripts filter expression $ev.sender in balls or $ev.sender.person in trusted` is run while `scripts` is enabled
- **THEN** the command is answered with an error naming `disable`, and the filter is unchanged

### Requirement: Showing handlers
`handler list` SHALL answer with one line for each handler, in the order they were made: its name, its event, and whether it is enabled, disabled, or disabled by its rate limit. `handler NAME show` SHALL answer with all of the handler: its state, event, parameters with their types and values, numbered tests and expressions, pause period, pause key and how many pauses are running, rate limit, and action. Neither SHALL change anything.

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
- **WHEN** `handler scripts filter expression ( $ev.sender in balls || $ev.sender.person in trusted ) && $ev.text != ""` was run
- **THEN** `handler scripts show` gives the entry as `( $ev.sender in balls or $ev.sender.person in trusted ) and $ev.text != ""`

## ADDED Requirements

### Requirement: Filter expressions
An expression SHALL be tests joined with `and` and `or`, with `(` and `)` around a part of it, each a word of its own. `&&` SHALL be read as `and` and `||` as `or`, and `and` SHALL bind before `or`. A test in an expression SHALL be written as one that `filter add` takes. An expression that does not read so SHALL be answered with an error when it is added, naming the word it stopped at, and SHALL change nothing.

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

### Requirement: The tests of an expression
What this capability and `value-lists` say of a handler's tests SHALL hold for the tests of its expressions: `enable` SHALL check each of them as "Enabling a handler" says, an enabled handler SHALL name the lists they name, and a `$` value in one SHALL be read as "Values in a command" says. An expression SHALL be no value: neither a pause key nor a command of an action SHALL take one.

#### Scenario: A field the event does not have
- **WHEN** `scripts` for `request:script` has the expression `$ev.sender in balls or $ev.price == 0` and `handler scripts enable` is run
- **THEN** the command is answered with an error naming `price`

#### Scenario: A list that does not exist
- **WHEN** the expression names the list `balls`, which was never made, and `handler scripts enable` is run
- **THEN** the command is answered with an error naming `balls`

#### Scenario: A list an expression names
- **WHEN** `scripts` is enabled with an expression that names `balls`, and `list balls delete` is run
- **THEN** the command is answered with an error naming `scripts` and `handler scripts disable`

### Requirement: When an expression holds
`A and B` SHALL hold when both parts hold, and `A or B` when at least one does. A test that does not hold for the reason "A test on an absent value" or "A membership test that cannot be decided" gives SHALL not hold in an expression either, so that an expression holds only where it holds without that test. An expression SHALL have no `not` of its own, and nothing SHALL be written to the operator log for an event an expression turns away.

#### Scenario: The other branch
- **WHEN** the expression is `$ev.sender in balls or $ev.sender.person in trusted` and an object in `balls` that a group owns asks for permissions
- **THEN** the expression holds, though `$ev.sender.person` is absent

#### Scenario: Absent on every branch
- **WHEN** the expression is `$ev.sender.person in trusted or $ev.sender.person not in banned` and an object that a group owns asks for permissions
- **THEN** the expression does not hold

#### Scenario: A list the bot does not know
- **WHEN** the expression is `$ev.sender in $friends or $ev.sender in trusted`, the grid has not said who the friends are, and Jane Doe, who is in `trusted`, offers a teleport
- **THEN** the expression holds

#### Scenario: No not
- **WHEN** `handler scripts filter expression not ( $ev.sender in banned )` is run
- **THEN** the command is answered with an error naming `not` and saying that every operator has a form of its own for it
