# Spec Delta

## ADDED Requirements

### Requirement: A value in braces
`${`, a value without its `$`, and `}` SHALL stand for that value wherever the value written with `$` may stand: in a filter test, a pause key and an action, and for a list the bot keeps where one may stand. The braces SHALL hold the whole argument. An argument that starts with `${` and is no such value, or has anything after its `}`, SHALL be an error when the command is run.

#### Scenario: The same value
- **WHEN** `greet` for `im:avatar` has the action `im ${ev.sender} ${params.message}` and its parameter `message` is `back in an hour`
- **THEN** Jane Doe, who sends the avatar `hi`, receives the one message `back in an hour`, as with `im $ev.sender $params.message`

#### Scenario: A list the bot keeps
- **WHEN** `handler friends_tp filter add ${ev.sender} in ${friends}` is run and `friends_tp`, which is for `request:tp`, is enabled
- **THEN** both succeed, and the test holds for a teleport offer of a friend and for no other

#### Scenario: Something after the brace
- **WHEN** `handler help filter add ${ev.text}.lower() contains help` is run
- **THEN** the command is answered with an error naming `${ev.text}.lower()` and saying that the braces hold the whole value

#### Scenario: Braces around no value
- **WHEN** `handler greet action say ${hello}` is run
- **THEN** the command is answered with an error naming `${hello}`, and saying what a value is

#### Scenario: Braces in an expression
- **WHEN** `handler help filter expression not ( ${ev.text.lower()} contains help )` is run
- **THEN** the filter has one entry of one test, on `$ev.text.lower()`

### Requirement: Arguments of a method
Between the brackets of a method in braces the arguments SHALL be separated by commas, and the spaces and tabs around each left out. An argument that starts with `$` SHALL be a value; any other a word written out, between double quotes or without, with `\"` and `\\` inside the quotes. A method SHALL be given as many arguments as it takes, each of the kind it asks for: `zone()` takes one, written out, and every other method none. Any other call SHALL be refused when the command is run.

#### Scenario: A quoted zone with blanks around it
- **WHEN** a startup script has the line `handler morning filter add ${ev.time.zone( "UTC" ).hour} == 8`
- **THEN** the test is the one `$ev.time.zone(UTC).hour == 8` gives

#### Scenario: Blanks need braces
- **WHEN** a startup script has the line `handler morning filter add $ev.time.zone( UTC ).hour == 8`
- **THEN** the line is refused and `morning` has no new test, as before

#### Scenario: One argument too many
- **WHEN** `handler morning filter add '${ev.time.zone(UTC, SLT).hour}' == 8` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that `zone()` takes one zone

#### Scenario: A method that takes none
- **WHEN** `handler help filter add '${ev.text.lower(x)}' contains help` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that `lower()` takes no argument

#### Scenario: A value as the zone, in braces
- **WHEN** `handler morning filter add '${ev.time.zone($params.tz).hour}' == 8` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that a zone is written out

#### Scenario: Brackets left open
- **WHEN** `handler morning filter add '${ev.time.zone(UTC.hour}' == 8` is run with `rslbot ctl`
- **THEN** the command is answered with an error naming the value and the bracket that is not closed

### Requirement: Casting a value
`into<T>()` after a value SHALL stand for that value as one of the type T, for the pairs of types "The casts" gives. It SHALL follow a `$` value only, written with braces or without; after a word written out it is part of the word. The result SHALL stand wherever a value of the type T may: on either side of a test, in a pause key, as an argument of a command and as a value an action writes into a variable. A lazy value SHALL be read as `get()` reads it before it is cast.

#### Scenario: A sum counted as a number
- **WHEN** the global `total` of the type `int` is `100`, `tally` for `money:received` has the action `global total add $ev.amount.into<int>()`, and Jane Doe pays the avatar L$250
- **THEN** `global total show` gives `350`

#### Scenario: A number in a message
- **WHEN** `thanks` for `money:received` has the action `say Received $ev.amount.into<string>()` and Jane Doe pays the avatar L$250
- **THEN** the avatar says `Received 250` in local chat, where `say Received $ev.amount` is refused by `enable`

#### Scenario: In a test
- **WHEN** `big` for `money:received` has the parameter `limit` of the type `int` with the value `100` and the test `$ev.amount.into<int>() > $params.limit`
- **THEN** the test holds for a payment of L$250 and not for one of L$50

#### Scenario: In a pause key
- **WHEN** `handler tally pause key $ev.amount.into<int>()` is run and `tally`, which is for `money:received`, is enabled
- **THEN** both succeed, and the key is an `int`

#### Scenario: After a word written out
- **WHEN** a handler has the action `say 5.into<string>()` and fires
- **THEN** the avatar says `5.into<string>()` in local chat

#### Scenario: A lazy value
- **WHEN** a handler for `im:avatar` has the test `$ev.sender.display_name.into<int>() > 5` and Jane Doe, whose display name the bot does not know, sends the avatar a message
- **THEN** the bot asks for her names before the test is read, as for `$ev.sender.display_name.get()`

### Requirement: The casts
`into<T>()` SHALL turn an `int` into a `float` and a `float` into an `int`; an `amount` into an `int` and an `int` into an `amount`; an `int`, a `float`, an `amount`, a `uuid` and a `duration` into a `string`, which SHALL be what `handler NAME show` writes for the value; and a `string` into an `int`, a `float` and a `uuid`, read as a word written out of that type is read. A `float` SHALL give the whole number towards zero, and an `int` the nearest `float`.

#### Scenario: A whole number as a float
- **WHEN** a handler has the parameter `floor` of the type `int` with the value `25` and the test `$me.state.position.z > $params.floor.into<float>()`
- **THEN** the test holds while the avatar stands at a height of 30.5 metres and not at 20 metres, where the test without the cast is refused by `enable`

#### Scenario: A float as a whole number
- **WHEN** the avatar stands at a height of 25.9 metres and a handler has the action `say $me.state.position.z.into<int>().into<string>()`
- **THEN** the avatar says `25`; at a height of -0.5 metres it says `0`

#### Scenario: A number into a sum
- **WHEN** `refund` for `im:avatar` has the parameter `sum` of the type `int` with the value `10` and the action `pay $params.sum.into<amount>() avatar $ev.sender`
- **THEN** a firing pays the sender L$10

#### Scenario: Numbers, a UUID and a span as text
- **WHEN** a handler has the parameters `n`, an `int` of `-3`, `f`, a `float` of `100.5`, and `wait`, a `duration` of `90m`, and the action `say $params.n.into<string>() $params.f.into<string>() $params.wait.into<string>() $ev.sender.uuid.into<string>()`
- **THEN** the avatar says `-3`, `100.5`, the span as `handler NAME param wait show` gives it and the sender's UUID in its 36 characters, with single spaces between them

#### Scenario: A text as a number
- **WHEN** a handler for `im:avatar` has the test `$ev.text.into<int>() >= 18`
- **THEN** the test holds for the message `21` and not for the message `7`

#### Scenario: A text as a float
- **WHEN** a handler for `im:avatar` has the test `$ev.text.into<float>() < $me.state.position.z`
- **THEN** the test holds for the message `-0.5` while the avatar stands at a height of 25 metres

#### Scenario: A text as a UUID
- **WHEN** a handler for `im:avatar` has the test `$ev.text.into<uuid>() == $me.uuid`
- **THEN** the test holds for a message that is the UUID of the bot's avatar, written out, and for no other

### Requirement: A value that does not convert
Where a value cannot be given as a T, `into<T>()` SHALL give null: a `string` that does not read as the type, an `int` below 0 or above 2147483647 into an `amount`, and a `float` that is no number or beyond what an `int` holds. The cast of null SHALL be null. A test on such a value SHALL NOT hold and a firing that needs it SHALL be given up, as for any absent value (see "A test on an absent value" and "An absent value in a firing").

#### Scenario: A text that is no number
- **WHEN** a handler for `im:avatar` has the test `$ev.text.into<int>() >= 18` and receives the message `hello`
- **THEN** the test does not hold, and nothing is written to the operator log

#### Scenario: Asked whether it converts
- **WHEN** a handler for `im:avatar` has the test `$ev.text.into<uuid>() is null`
- **THEN** the test holds for the message `hello` and not for a message that is a UUID

#### Scenario: A sum below nothing
- **WHEN** `refund` has the parameter `sum` of the type `int` with the value `-5`, the action `pay $params.sum.into<amount>() avatar $ev.sender`, and fires
- **THEN** nothing is paid, and the operator log has a line naming `refund` and `$params.sum.into<amount>()`

#### Scenario: A text read as it is
- **WHEN** a handler for `im:avatar` has the test `$ev.text.into<float>() > 0` and receives the message `1e3`, the message ` 5` with a space in front, or the message `5 apples`
- **THEN** the test holds for none of the three

#### Scenario: The cast of an absent value
- **WHEN** a handler for `money` has the test `$ev.balance.into<string>() == 0` and a transaction arrives that reports no balance
- **THEN** the test does not hold

### Requirement: A cast that is refused
A T that is no type, and `into` without `<T>` or with an argument, SHALL be refused when the command that writes it is run, with an error naming it. A cast between two types that "The casts" does not give, one of a type to itself among them, SHALL be refused by `enable`, with an error naming both types and the casts there are; so SHALL the cast of a record, and of a list or a set, a variable that is one among them.

#### Scenario: No such type
- **WHEN** `handler big filter add $ev.amount.into<number>() > 5` is run
- **THEN** the command is answered with an error naming `number`, and `big` has no new test

#### Scenario: No type at all
- **WHEN** `handler big filter add $ev.amount.into() > 5` or the same with `into<int>` and no brackets is run
- **THEN** each is answered with an error saying that a cast is written `into<T>()`

#### Scenario: A record as text
- **WHEN** a handler for `im:avatar` has the action `say $ev.sender.into<string>()` and is enabled
- **THEN** `enable` is answered with an error naming `Avatar` and `string`, and listing the casts

#### Scenario: A cast that needs a lookup
- **WHEN** a handler for `im:avatar` has the action `im $ev.text.into<Avatar>() hello` and is enabled
- **THEN** `enable` is answered with an error naming `string` and `Avatar`

#### Scenario: A type into itself
- **WHEN** a handler for `money` has the test `$ev.amount.into<amount>() > 5` and is enabled
- **THEN** `enable` is answered with an error naming `amount` twice

#### Scenario: A set
- **WHEN** `tp` has the parameter `trusted` of the type `set<Avatar>` and the action `say $params.trusted.into<string>()`, and `handler tp enable` is run
- **THEN** the command is answered with an error naming `set<Avatar>` and `string`

### Requirement: What may follow a cast
What follows `into<T>()` SHALL be what may follow a value of the type T: `lower()` after `into<string>()`, and another `into<T>()`. `into<T>()` itself MAY follow every step whose value has a type it casts: a field, a method of a lazy field, `lower()`, `count()` and a field of a `localtime` among them.

#### Scenario: The count of a set in a message
- **WHEN** `greet` has the parameter `seen` of the type `set<Avatar>`, which holds three avatars, and the action `say $params.seen.count().into<string>() so far`
- **THEN** the avatar says `3 so far`

#### Scenario: The hour in a message
- **WHEN** a handler for `timer` has the action `say It is $ev.time.zone(SLT).hour.into<string>() o'clock` and fires at 08:15 in that zone
- **THEN** the avatar says `It is 8 o'clock`

#### Scenario: One cast after another
- **WHEN** a handler for `money:received` has the action `say $ev.amount.into<int>().into<float>().into<string>()` and Jane Doe pays the avatar L$250
- **THEN** the avatar says `250`

#### Scenario: lower() after a cast to text
- **WHEN** a handler has the test `$ev.sender.uuid.into<string>().lower() starts 0a0a` and is enabled
- **THEN** `enable` succeeds

#### Scenario: A field after a cast
- **WHEN** a handler for `money` has the test `$ev.amount.into<int>().x > 5` and is enabled
- **THEN** `enable` is answered with an error saying that an `int` has no fields

### Requirement: A braced value as show gives it
`handler NAME show` SHALL give a value that was written in braces without them, in the form that reads as the same value: the zone of a `zone()` without its quotes and without the blanks around it, and `into<T>()` as it was written.

#### Scenario: Braces and blanks
- **WHEN** a startup script has the line `handler morning filter add ${ev.time.zone( "UTC" ).hour} == 8` and `handler morning show` is run
- **THEN** the test is shown as `$ev.time.zone(UTC).hour == 8`

#### Scenario: A cast
- **WHEN** `handler thanks action say Received ${ev.amount.into<string>()}` and `handler thanks show` are run
- **THEN** the action is shown as `say Received $ev.amount.into<string>()`

## MODIFIED Requirements

### Requirement: Values in a command
In a filter test, a pause key and an action, an argument that is `$ev`, `$ev.` with a path of fields, `$params.` with a parameter's name, `$globals.` with a global variable's name, `$parent.params.` with a parameter's name, or `$me`, alone or with a path of fields, SHALL stand for that value. A field of a path that is lazy MAY be followed by a method (see "Methods of a lazy value"), and a value that is a `string`, a parameter, a global and a parameter of the handler depended on among them, by `lower()` (see "Text in lower case"), a list of values, a variable that is a list or a set among them, by `count()` (see "The count of a list"), and a value that is a `time` by `zone(ZONE)` and a field of the `localtime` it gives (see "A time in a zone"). A value MAY be followed by `into<T>()`, which gives it as a value of another type (see "Casting a value"), and MAY be written in braces, as `${ev.sender}` (see "A value in braces"). "A variable as a value" says what a parameter and a global stand for, "The parameters of the handler depended on" what `$parent.params.NAME` reads, and "Membership tests" where one that is a list or a set stands. On the right of `in` and `not in`, `$friends`, `$groups` and `$nearby.avatars` SHALL stand for the lists the bot keeps (see `value-lists`), alone or with a method, and `$friends.ready()`, `$groups.ready()` and `$nearby.avatars.ready()` SHALL stand for a `bool` wherever a value may stand (see "Methods of a list the bot keeps", "Whether a kept list is ready" and "Writing the avatars nearby"). An argument that starts with `$` and a letter, or with `${`, and is none of these SHALL be an error. A value SHALL be put in as one argument, with its type, and SHALL NOT be read again as text: not split into arguments, and not read for a channel, an option or a name.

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

#### Scenario: A cast and a value in braces
- **WHEN** `handler thanks action say Received ${ev.amount.into<string>()}` is run and `thanks`, which is for `money:received`, is enabled
- **THEN** both succeed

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
- **THEN** the command is answered with an error saying that nothing follows a parameter but `lower()`, `count()` and `into<T>()`

### Requirement: What lower() may follow
`lower()` after a value of any type but `string` SHALL be refused by `enable`, with an error naming the type and `string`: a record, a number, an enum, a list of values and a parameter of the type `any` among them. Nothing SHALL follow `lower()` but `into<T>()` (see "What may follow a cast"): a field or another method after it SHALL be refused by `enable`.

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
- **THEN** `enable` is answered with an error saying that nothing follows `lower()` but `into<T>()`

### Requirement: Where a method may stand
`quick()`, `get()`, `must()` and `ready()` SHALL be written after a lazy field and nowhere else, in a filter test, a pause key and a command of an action alike; `lower()` stands where "Text in lower case" says, `count()` where "The count of a list" says, and `into<T>()` where "Casting a value" says. A name before `()` that is none of these SHALL be refused when the test or the command is added, and a method after a field that is not lazy, and a field after `ready()`, by `enable`. The value of `quick()`, `get()` and `must()` SHALL have the type of the field's value.

#### Scenario: Not a lazy field
- **WHEN** a handler for `im` has the test `$ev.text.get() == hello` and is enabled
- **THEN** `enable` is answered with an error saying that `text` is no lazy field

#### Scenario: No such method
- **WHEN** `handler greet filter add $ev.sender.display_name.fetch() == JD` is run
- **THEN** the command is answered with an error naming `fetch` and the methods there are, `into<T>()` among them

#### Scenario: After ready
- **WHEN** a handler has the test `$ev.sender.owner.ready().name == x` and is enabled
- **THEN** `enable` is answered with an error saying that `ready()` gives a `bool`

#### Scenario: Typed as the value
- **WHEN** `greet` for `im:object` has the action `im $ev.sender.owner.must() hello` and is enabled
- **THEN** `enable` is answered with an error naming `Avatar | Group` and `Avatar`, as for `$ev.sender.owner`

### Requirement: What zone() may follow, and what may follow it
`zone()` after a value of any type but `time` SHALL be refused by `enable`, with an error naming the type and `time`. One field of a `localtime` MAY follow it, and nothing after that field but `into<T>()` (see "What may follow a cast"): any other method, a second `zone()` and a field no `localtime` has SHALL each be refused by `enable`. A `time` SHALL have no fields of its own: a part read off it without `zone()` SHALL be refused by `enable` with an error naming `zone()`.

#### Scenario: Not a time
- **WHEN** a handler for `im` has the test `$ev.text.zone(UTC).hour == 8` and is enabled
- **THEN** `enable` is answered with an error naming `string` and `time`

#### Scenario: A part without a zone
- **WHEN** a handler for `timer` has the test `$ev.time.hour == 8` and is enabled
- **THEN** `enable` is answered with an error saying that a `time` has no `hour` and naming `zone()`, as in `$ev.time.zone(UTC).hour`

#### Scenario: No such part
- **WHEN** a handler for `timer` has the test `$ev.time.zone(UTC).week == 50` and is enabled
- **THEN** `enable` is answered with an error naming `week` and `localtime`

#### Scenario: A zone of a local time
- **WHEN** a handler for `timer` has the test `$ev.time.zone(UTC).zone(SLT).hour == 8` and is enabled
- **THEN** `enable` is answered with an error naming `localtime` and `time`

#### Scenario: After a part
- **WHEN** a handler for `timer` has the test `$ev.time.zone(UTC).hour.minute == 8` or the test `$ev.time.zone(UTC).quick() is null`, and is enabled
- **THEN** `enable` is answered with an error naming the step that does not follow

#### Scenario: A part as a float
- **WHEN** a handler for `timer` has the test `$ev.time.zone(UTC).hour.into<float>() < 8.5` and is enabled
- **THEN** `enable` succeeds

### Requirement: A variable as a value
`$params.NAME`, `$globals.NAME` and `$parent.params.NAME` SHALL stand for the value of a variable that is neither a list nor a set, with the variable's type, wherever a value of that type may stand. Nothing SHALL follow the name but `lower()` after a `string`, `count()` after a list or a set, and `into<T>()` after a variable that is neither a list nor a set, with what may follow each. A variable that is a list or a set SHALL be no value for a command or a pause key, and `enable` SHALL refuse it there; its count is one (see "The count of a list").

#### Scenario: A number two handlers share
- **WHEN** the global `floor` of the type `amount` is L$100, and `thanks` and `big` for `money:received` each have a test on `$ev.amount` against `$globals.floor`
- **THEN** both read L$100, and both read L$500 for the next payment after `global floor set 500`

#### Scenario: An enum
- **WHEN** `scripts` for `request:script` has the parameter `wanted` of the type `RequestKind` with the value `anim` and the test `$ev.kind == $params.wanted`
- **THEN** the test holds for a request to trigger animations and not for one to take controls

#### Scenario: A field after a variable
- **WHEN** `handler club filter add $params.spot.x > 100` is run
- **THEN** the command is answered with an error saying that nothing follows a parameter or a global but `lower()`, `count()` and `into<T>()`

#### Scenario: A set where a value is asked for
- **WHEN** `tp` has the parameter `trusted` of the type `set<Avatar>` and the action `im $params.trusted hello`, and `handler tp enable` is run
- **THEN** the command is answered with an error naming `set<Avatar>` and `Avatar`

#### Scenario: A set by its count
- **WHEN** `tp` has the parameter `trusted` of the type `set<Avatar>` and the pause key `$params.trusted.count()`, and `handler tp enable` is run
- **THEN** the command succeeds, where the set itself as the key is refused

#### Scenario: A variable cast
- **WHEN** `club` has the parameter `floor` of the type `int` with the value `25` and the test `$me.state.position.z > $params.floor.into<float>()`, and `handler club enable` is run
- **THEN** the command succeeds

### Requirement: What count() may follow
`count()` after anything but a list of values SHALL be refused by `enable`, with an error that names the type and says that `count()` is for a list and a set: a text, a number, a record and a variable that is neither a list nor a set among them. Nothing SHALL follow `count()` but `into<T>()` (see "What may follow a cast"). After a list the bot keeps (`$friends`, `$groups` and `$nearby.avatars`) it SHALL be refused when it is written, as every method but those of such a list is.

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
- **THEN** `enable` is answered with an error saying that nothing follows `count()` but `into<T>()`

#### Scenario: After count of a variable
- **WHEN** `handler greet filter add $params.seen.count().x > 1` is run
- **THEN** the command is answered with an error saying that nothing follows `count()` but `into<T>()`

#### Scenario: After lower
- **WHEN** a handler has the test `$ev.text.lower().count() > 3` and is enabled
- **THEN** `enable` is answered with an error saying that nothing follows `lower()` but `into<T>()`

#### Scenario: A list the bot keeps
- **WHEN** `handler greet filter add $friends.count() > 10` is run
- **THEN** the command is answered with an error saying that `$friends` is a list the bot keeps and no value

#### Scenario: A method that is none
- **WHEN** `handler greet filter add $ev.permissions.size() > 2` is run
- **THEN** the command is answered with an error that lists the methods, `count()` among them
