## MODIFIED Requirements

### Requirement: Values in a command
In a filter test, a pause key and an action, an argument that is `$ev`, `$ev.` with a path of fields, `$params.` with a parameter's name, or `$me`, alone or with a path of fields, SHALL stand for that value. A field of a path that is lazy MAY be followed by a method (see "Methods of a lazy value"), and a value that is a `string`, a parameter among them, by `lower()` (see "Text in lower case"). On the right of `in` and `not in`, `$friends` and `$groups` SHALL stand for the lists the bot keeps (see `value-lists`), alone or with a method, and `$friends.ready()` and `$groups.ready()` SHALL stand for a `bool` wherever a value may stand (see "Methods of a list the bot keeps" and "Whether a kept list is ready"). An argument that starts with `$` and a letter and is none of these SHALL be an error. A value SHALL be put in as one argument, with its type, and SHALL NOT be read again as text: not split into arguments, and not read for a channel, an option or a name.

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

### Requirement: Where a method may stand
`quick()`, `get()`, `must()` and `ready()` SHALL be written after a lazy field and nowhere else, in a filter test, a pause key and a command of an action alike; `lower()` stands where "Text in lower case" says. A name before `()` that is none of the five SHALL be refused when the test or the command is added, and a method after a field that is not lazy, and a field after `ready()`, by `enable`. The value of `quick()`, `get()` and `must()` SHALL have the type of the field's value.

#### Scenario: Not a lazy field
- **WHEN** a handler for `im` has the test `$ev.text.get() == hello` and is enabled
- **THEN** `enable` is answered with an error saying that `text` is no lazy field

#### Scenario: No such method
- **WHEN** `handler greet filter add $ev.sender.display_name.fetch() == JD` is run
- **THEN** the command is answered with an error naming `fetch` and the five methods

#### Scenario: After ready
- **WHEN** a handler has the test `$ev.sender.owner.ready().name == x` and is enabled
- **THEN** `enable` is answered with an error saying that `ready()` gives a `bool`

#### Scenario: Typed as the value
- **WHEN** `greet` for `im:object` has the action `im $ev.sender.owner.must() hello` and is enabled
- **THEN** `enable` is answered with an error naming `Avatar | Group` and `Avatar`, as for `$ev.sender.owner`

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

## ADDED Requirements

### Requirement: Text in lower case
`lower()`, written after a value of the type `string`, SHALL give that text with every letter in lower case, and an absent value for an absent one. Its value SHALL be a `string`. It SHALL stand wherever a value may, in a filter test on either side, in a pause key and in a command of an action: after a field, after `quick()`, `get()` or `must()` of a lazy field, and after `$params.NAME`.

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
`lower()` after a value of any type but `string` SHALL be refused by `enable`, with an error naming the type and `string`: a record, a number, an enum, a list of values and a parameter of the type `any` among them. Nothing SHALL follow `lower()`: a field or a method after it SHALL be refused by `enable`.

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
- **THEN** `enable` is answered with an error saying that nothing follows `lower()`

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
- **WHEN** the list `words` of the type `string` holds `Help`, and a handler for `im` has the test `$ev.text.lower() in words`
- **THEN** the test does not hold for the message `help`, and holds for it after `rslbot ctl list words add help`
