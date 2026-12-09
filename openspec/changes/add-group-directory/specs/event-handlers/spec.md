## ADDED Requirements

### Requirement: The groups of the grid
`${grid.groups.by_name(NAME)}`, `${grid.groups.by_uuid(UUID)}` and `${grid.groups.lookup(TEXT)}` SHALL each stand for a group the bot looks up (see `bot-events`, "The lookup of a group"): a `lazy<Group>`, written in braces. `by_name()` looks up by a name, `by_uuid()` by a UUID, and `lookup()` by a UUID where TEXT reads as one and by a name otherwise. The group SHALL stand wherever a `Group` may, and what follows SHALL be what may follow a lazy `Group`.

#### Scenario: An invitation into a group named
- **WHEN** `club` for `request:group` has the test `$ev.group == ${grid.groups.by_name("Builders")}` and the action `accept $ev`, and Jane Doe invites the avatar into `Builders`, which the avatar is not in
- **THEN** the bot looks `Builders` up and accepts the invitation, and does not act on an invitation into `Dancers`

#### Scenario: Whatever the case
- **WHEN** `find` for `im:avatar` has the action `im $ev.sender ${grid.groups.by_name($ev.text).uuid.into<string>()}` and John Roe sends it `builders` or `BUILDERS`
- **THEN** John Roe receives the UUID of `Builders`

#### Scenario: A name of two words
- **WHEN** John Roe sends `find` the message `Night Owls`
- **THEN** John Roe receives the UUID of `Night Owls`, and the search is for the two words as one text

#### Scenario: By UUID
- **WHEN** a handler has the parameter `club` of the type `uuid` with the UUID of `Builders` and the action `im $ev.sender ${grid.groups.by_uuid($params.club).name}`
- **THEN** the sender receives `Builders`

#### Scenario: Either
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender ${grid.groups.lookup($ev.text).name}`
- **THEN** the sender receives `Builders` for the message `builders` and for a message that is the UUID of `Builders`

#### Scenario: Among the avatar's groups
- **WHEN** a handler for `im:avatar` has the test `${grid.groups.by_name($ev.text)} in $groups`
- **THEN** the test holds for a message that is the name of a group the avatar is in, without the grid being searched, and for no other

#### Scenario: Kept in a variable
- **WHEN** `enroll` for `im:avatar` has the parameter `clubs` of the type `set<Group>` and the action `handler this param clubs add ${grid.groups.by_name($ev.text)}`, and John Roe sends it `Builders`
- **THEN** `clubs` holds `Builders` by its UUID, as it would hold the group of an invitation

#### Scenario: The group of a command
- **WHEN** a handler for `im:avatar` has the action `group chat ${grid.groups.by_name("Builders")} $ev.text`, and the avatar is in `Builders`
- **THEN** a firing says the text in `Builders`

#### Scenario: In a pause key
- **WHEN** `handler find pause key ${grid.groups.by_name($ev.text)}` is run and `find` is enabled
- **THEN** both succeed, and the key is a `Group`

### Requirement: A group that is not found
A lookup of `$grid.groups` that fails (see `bot-events`, "A group lookup that fails") SHALL be read as "A lookup that fails" says of every lazy value: the value is null, with a line in the operator log naming the handler, the value and the reason, for `get()` and for a lookup written without a method; and with `must()` the firing is given up or the event turned away.

#### Scenario: No group of that name
- **WHEN** `club` has the test `$ev.group == ${grid.groups.by_name("No Such Club")}`, an invitation arrives and the grid's search finds no group of that name
- **THEN** the test does not hold, and the operator log has a line with `club`, the value as it was written, and saying that no group has that name

#### Scenario: Asked whether there is one
- **WHEN** a handler for `im:avatar` has the test `${grid.groups.by_name($ev.text)} is null` and the action `im $ev.sender "I know no group of that name"`
- **THEN** the sender of `No Such Club` receives the answer once the grid has answered

#### Scenario: Part of a name
- **WHEN** the message is `Build` and the grid's search answers with `Builders` and `Home Builders`
- **THEN** the value is null a second after the answer, and the log line says that no group has that name

#### Scenario: Must in a filter
- **WHEN** a handler has the test `${grid.groups.by_name($ev.text).must()} in $groups` and the message is `No Such Club`
- **THEN** the event is turned away, with a line in the operator log

#### Scenario: A text that is no name
- **WHEN** the message is a text of 40 letters, longer than the name of any group
- **THEN** the lookup fails at once, the grid is asked nothing, and the value is null

#### Scenario: No answer
- **WHEN** the grid does not answer the search within 5 seconds
- **THEN** the value is null, and the operator log has a line with the time limit

#### Scenario: Failed once
- **WHEN** a handler has the expression `${grid.groups.by_name($ev.text)} in $groups or ${grid.groups.by_name($ev.text)} in $params.clubs` and the lookup fails
- **THEN** the second test is read at once without a second search, and the operator log has one line

### Requirement: Casting into a group
`into<Group>()` after a value that is a `string` or a `uuid` SHALL stand for the group `lookup()` of `$grid.groups` gives for that value: a `lazy<Group>`, read, typed and refused as that lookup is, and written without braces. `quick()`, `get()`, `must()` and `ready()` MAY follow it, and after them or without them what may follow a `Group`. After a value of any other type it SHALL be refused by `enable`, as "A cast that is refused" says.

#### Scenario: A name someone wrote
- **WHEN** `find` has the action `im $ev.sender $ev.text.into<Group>().uuid.into<string>()` and John Roe sends it `Builders`
- **THEN** John Roe receives the UUID of `Builders`, as with `${grid.groups.lookup($ev.text)}`

#### Scenario: A name kept in a variable
- **WHEN** `club` for `request:group` has the parameter `name` of the type `string` with the value `Builders`, the test `$ev.group == $params.name.into<Group>()` and the action `accept $ev`
- **THEN** the bot accepts an invitation into `Builders`, and no other

#### Scenario: A UUID kept in a variable
- **WHEN** a handler for `im:avatar` has the parameter `club` of the type `uuid` and the action `group chat $params.club.into<Group>() $ev.text`
- **THEN** a firing says the text in the group of that UUID, which the avatar is in

#### Scenario: Must after a cast
- **WHEN** a handler has the test `$ev.text.into<Group>().must() in $groups` and the message is `No Such Club`
- **THEN** the event is turned away, and the handler stays enabled

#### Scenario: Quick after a cast
- **WHEN** a handler has the test `$ev.text.into<Group>().quick() is not null`
- **THEN** the test holds for the name of a group the bot has without asking, and the grid is asked nothing

#### Scenario: A group into a group
- **WHEN** a handler for `request:group` has the test `$ev.group.into<Group>() in $groups` and is enabled
- **THEN** `enable` is answered with an error naming `Group` twice

#### Scenario: A number into a group
- **WHEN** a handler for `money:received` has the test `$ev.amount.into<Group>() in $groups` and is enabled
- **THEN** `enable` is answered with an error naming `amount` and `Group`

### Requirement: Writing the collections of the grid
`$grid.avatars` and `$grid.groups` SHALL each be followed by `by_name()`, `by_uuid()` or `lookup()`. `$grid` alone, either of the two alone, `$grid` with another field and either with a field or another method SHALL be refused when the test or the command is added, with an error naming the three lookups. Neither SHALL be a list: `in`, `not in`, `is empty`, `count()` and `find()` do not take them. A lookup without braces SHALL be refused when it is written.

#### Scenario: The grid alone
- **WHEN** `handler relay action im $grid hello` or `handler relay action im $grid.avatars hello` is run
- **THEN** the command is answered with an error naming `by_name()`, `by_uuid()` and `lookup()`

#### Scenario: Another field
- **WHEN** `handler relay filter add '${grid.objects.by_name(Box)}' is null` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that `$grid` has the fields `avatars` and `groups` and no other

#### Scenario: Not counted, not searched
- **WHEN** `handler relay filter add $grid.avatars.count() > 0` or `handler relay filter add '${grid.avatars.find(name, x)}' is null` is run
- **THEN** the command is answered with an error saying that the avatars of the grid are looked up and not listed

#### Scenario: No list
- **WHEN** `handler relay filter add $ev.sender in $grid.avatars` is run
- **THEN** the command is answered with an error saying that the right of `in` is a list

#### Scenario: Without braces
- **WHEN** `handler relay filter add '$grid.avatars.by_name(jane.doe)' is null` is run with `rslbot ctl`
- **THEN** the command is answered with an error naming the value, and saying that a call with arguments is written in braces

#### Scenario: A lookup after another value
- **WHEN** `handler relay filter add '${ev.sender.by_name(x)}' is null` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that `by_name()` follows `$grid.avatars` and `$grid.groups`

#### Scenario: The groups alone
- **WHEN** `handler club filter add $ev.group == $grid.groups` is run
- **THEN** the command is answered with an error naming `by_name()`, `by_uuid()` and `lookup()`

#### Scenario: Groups not counted, not searched
- **WHEN** `handler club filter add $grid.groups.count() > 0` or `handler club filter add '${grid.groups.find(name, Builders)}' is null` is run
- **THEN** the command is answered with an error saying that the groups of the grid are looked up and not listed

#### Scenario: The groups of the grid are no list
- **WHEN** `handler club filter add $ev.group in $grid.groups` is run
- **THEN** the command is answered with an error saying that the right of `in` is a list

#### Scenario: A lookup of a group without braces
- **WHEN** `handler club filter add '$grid.groups.by_name(Builders)' is null` is run with `rslbot ctl`
- **THEN** the command is answered with an error naming the value, and saying that a call with arguments is written in braces

## MODIFIED Requirements

### Requirement: Values in a command
In a filter test, a pause key and an action, an argument that is `$ev`, `$ev.` with a path of fields, `$params.` with a parameter's name, `$globals.` with a global variable's name, `$parent.params.` with a parameter's name, or `$me`, alone or with a path of fields, SHALL stand for that value. A field of a path that is lazy MAY be followed by a method (see "Methods of a lazy value"), and a value that is a `string`, a parameter, a global and a parameter of the handler depended on among them, by `lower()` (see "Text in lower case"), a list of values, a variable that is a list or a set among them, by `count()` (see "The count of a list"), and a value that is a `time` by `zone(ZONE)` and a field of the `localtime` it gives (see "A time in a zone"). A value MAY be followed by `into<T>()`, which gives it as a value of another type (see "Casting a value"), and MAY be written in braces, as `${ev.sender}` (see "A value in braces"). "A variable as a value" says what a parameter and a global stand for, "The parameters of the handler depended on" what `$parent.params.NAME` reads, and "Membership tests" where one that is a list or a set stands. On the right of `in` and `not in`, `$friends`, `$groups` and `$nearby.avatars` SHALL stand for the lists the bot keeps (see `value-lists`), alone or with a method, and `$friends.ready()`, `$groups.ready()` and `$nearby.avatars.ready()` SHALL stand for a `bool` wherever a value may stand (see "Methods of a list the bot keeps", "Whether a kept list is ready" and "Writing the avatars nearby"). A list the bot keeps MAY be followed by `count()`, `find(FIELD, VALUE)` and `find_quick(FIELD, VALUE)`, each of which gives a value (see "The count of a list the bot keeps", "Finding an element of a list" and "Finding without a lookup"). `$grid.avatars` and `$grid.groups` with `by_name()`, `by_uuid()` or `lookup()` SHALL stand for an avatar and for a group the bot looks up (see "The avatars of the grid", "The groups of the grid" and "Writing the collections of the grid"). An argument that starts with `$` and a letter, or with `${`, and is none of these SHALL be an error. A value SHALL be put in as one argument, with its type, and SHALL NOT be read again as text: not split into arguments, and not read for a channel, an option or a name.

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

#### Scenario: An element of a list the bot keeps
- **WHEN** `handler fetch action im ${nearby.avatars.find(name, $ev.text)} "you are wanted"` is run and `fetch`, which is for `im:avatar`, is enabled
- **THEN** both succeed

#### Scenario: The count of a list the bot keeps
- **WHEN** `handler busy filter add $nearby.avatars.count() >= 10` is run and `busy` is enabled
- **THEN** both succeed

#### Scenario: An avatar of the grid
- **WHEN** `handler relay action im ${grid.avatars.by_name($ev.text)} "you were asked for"` is run and `relay`, which is for `im:avatar`, is enabled
- **THEN** both succeed

#### Scenario: A group of the grid
- **WHEN** `handler club filter add $ev.group == ${grid.groups.by_name(Builders)}` is run and `club`, which is for `request:group`, is enabled
- **THEN** both succeed

### Requirement: The argument of a lookup of the grid
`by_name()`, `by_uuid()` and `lookup()` SHALL each take one argument: a word written out, read as a `string` for `by_name()` and as a `uuid` for `by_uuid()`, or a `$` value of that type; `lookup()` takes a word, or a `$` value that is a `string` or a `uuid`. A `$` value SHALL be read first, a lazy one as `get()` reads it. Where it is null the lookup SHALL give null and ask nothing. `enable` SHALL refuse an argument of another type, and a word that reads as no UUID in `by_uuid()`.

#### Scenario: A name written out
- **WHEN** a handler has the action `im ${grid.avatars.by_name("Jane Doe")} hello` and fires
- **THEN** Jane Doe receives `hello`

#### Scenario: A value that is looked up first
- **WHEN** a handler for `im:avatar` has the test `${grid.avatars.by_name($ev.sender.display_name)} is not null` and Jane Doe, whose display name the bot does not know, sends the avatar a message
- **THEN** the bot asks for her names first, as for `$ev.sender.display_name.get()`, and then looks up the avatar whose name is her display name

#### Scenario: An absent value
- **WHEN** a handler for `request` has the test `${grid.avatars.by_name($ev.text)} is null` and a teleport offer without a text arrives
- **THEN** the test holds at once, and the grid is asked nothing

#### Scenario: A number as the name
- **WHEN** a handler for `money:received` has the test `${grid.avatars.by_name($ev.amount)} is null` and is enabled
- **THEN** `enable` is answered with an error naming `amount` and `string`

#### Scenario: A text as the UUID
- **WHEN** a handler for `im:avatar` has the test `${grid.avatars.by_uuid($ev.text)} is null` and is enabled
- **THEN** `enable` is answered with an error naming `string` and `uuid`, and with `${grid.avatars.by_uuid(hello)}` with one naming `hello` and `uuid`

#### Scenario: An avatar as the argument
- **WHEN** a handler for `im:avatar` has the test `${grid.avatars.lookup($ev.sender)} is null` and is enabled
- **THEN** `enable` is answered with an error naming `Avatar`, and saying that `lookup()` takes a `string` or a `uuid`

#### Scenario: No argument, or two
- **WHEN** `handler relay filter add '${grid.avatars.by_name()}' is null` or the same with `by_name(Jane, Doe)` is run with `rslbot ctl`
- **THEN** each is answered with an error saying that `by_name()` takes one name

#### Scenario: A text as the UUID of a group
- **WHEN** a handler for `im:avatar` has the test `${grid.groups.by_uuid($ev.text)} is null` and is enabled
- **THEN** `enable` is answered with an error naming `string` and `uuid`

#### Scenario: A group as the argument
- **WHEN** a handler for `request:group` has the test `${grid.groups.lookup($ev.group)} is null` and is enabled
- **THEN** `enable` is answered with an error naming `Group`, and saying that `lookup()` takes a `string` or a `uuid`

#### Scenario: A name with a comma
- **WHEN** a handler has the test `$ev.group == ${grid.groups.by_name("Builders, Inc")}`
- **THEN** `by_name()` has one argument, the text `Builders, Inc`

### Requirement: Reading a lookup of the grid
A lookup of `$grid.avatars` and one of `$grid.groups` SHALL be read as a lazy field is (see "Methods of a lazy value"): `quick()` gives the avatar or the group where the bot has it without asking the grid, and null otherwise; `get()`, and the lookup without a method, asks the grid first; `must()` does as `get()` and ends the firing or turns the event away where it does not come; `ready()` is true where `quick()` gives it. A lookup SHALL be made once for an event.

#### Scenario: Known already
- **WHEN** the operator gave `im "Jane Doe" hello` a minute ago and a handler has the test `${grid.avatars.by_name("Jane Doe").quick()} is not null`
- **THEN** the test holds as the event arrives, and the grid is asked nothing

#### Scenario: Not known, as it is
- **WHEN** the bot has never heard of Sam Poe and a handler has the test `${grid.avatars.by_name("Sam Poe").quick()} is null`
- **THEN** the test holds at once, and the grid is asked nothing

#### Scenario: Waited for
- **WHEN** a handler has the test `${grid.avatars.by_name("Sam Poe")} is not null`, the bot has never heard of Sam Poe, and the grid answers the search a second later
- **THEN** the test holds once the answer has come, and the handler acts on the event

#### Scenario: Ready or not
- **WHEN** a handler has the test `${grid.avatars.by_name("Sam Poe").ready()} == false`
- **THEN** the test holds while the bot does not have Sam Poe, and nothing is waited for

#### Scenario: Two handlers, one search
- **WHEN** two handlers for `im:avatar` each read `${grid.avatars.by_name($ev.text)}` and the message `Sam Poe` arrives
- **THEN** the grid is asked once, and both go on when it answers

#### Scenario: A field after a method
- **WHEN** a handler has the action `im $ev.sender ${grid.avatars.by_name($ev.text).must().display_name}` and is enabled
- **THEN** `enable` succeeds, and a firing looks the display name up where the lookup of the avatar did not give it

#### Scenario: A group known already
- **WHEN** the avatar is in `Dancers` and a handler has the test `${grid.groups.by_name("Dancers").quick()} is not null`
- **THEN** the test holds as the event arrives, and the grid is asked nothing

#### Scenario: A group not known, as it is
- **WHEN** the bot has never heard of `Builders` and a handler has the test `${grid.groups.by_name("Builders").quick()} is null`
- **THEN** the test holds at once, and the grid is asked nothing

#### Scenario: A group waited for
- **WHEN** a handler has the test `${grid.groups.by_name("Builders")} is not null`, the bot has never heard of `Builders`, and the grid answers the search a second later
- **THEN** the test holds once the answer has come, and the handler acts on the event

#### Scenario: A group found a moment ago
- **WHEN** that test held for one event and a handler has the test `${grid.groups.by_name("Builders").ready()} == true` for the next
- **THEN** the test holds, and the grid is asked nothing

### Requirement: The casts
`into<T>()` SHALL turn an `int` into a `float` and a `float` into an `int`; an `amount` into an `int` and an `int` into an `amount`; an `int`, a `float`, an `amount`, a `uuid` and a `duration` into a `string`, which SHALL be what `handler NAME show` writes for the value; and a `string` into an `int`, a `float` and a `uuid`, read as a word written out of that type is read. A `float` SHALL give the whole number towards zero, and an `int` the nearest `float`. It SHALL turn a `string` and a `uuid` into an `Avatar` and into a `Group` by a lookup, the two casts that wait (see "Casting into an avatar" and "Casting into a group").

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

#### Scenario: A text as an avatar
- **WHEN** a handler for `im:avatar` has the action `im $ev.text.into<Avatar>() "you were asked for"` and John Roe sends it `Jane Doe`
- **THEN** Jane Doe receives `you were asked for`

#### Scenario: A text as a group
- **WHEN** a handler for `im:avatar` has the test `$ev.text.into<Group>() in $groups`
- **THEN** the test holds for a message that is the name of a group the avatar is in, and for no other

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
- **WHEN** a handler for `im:object` has the test `$ev.text.into<Object>() == $ev.sender` and is enabled
- **THEN** `enable` is answered with an error naming `string` and `Object`

#### Scenario: A type into itself
- **WHEN** a handler for `money` has the test `$ev.amount.into<amount>() > 5` and is enabled
- **THEN** `enable` is answered with an error naming `amount` twice

#### Scenario: A set
- **WHEN** `tp` has the parameter `trusted` of the type `set<Avatar>` and the action `say $params.trusted.into<string>()`, and `handler tp enable` is run
- **THEN** the command is answered with an error naming `set<Avatar>` and `string`

### Requirement: What may follow a cast
What follows `into<T>()` SHALL be what may follow a value of the type T: `lower()` after `into<string>()`, another `into<T>()`, after `into<Avatar>()` the methods of a lazy value and the fields of an `Avatar`, and after `into<Group>()` those methods and the fields of a `Group`. `into<T>()` itself MAY follow every step whose value has a type it casts: a field, a method of a lazy field, `lower()`, `count()` and a field of a `localtime` among them.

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

#### Scenario: A cast after a lookup
- **WHEN** a handler has the action `im $ev.sender $ev.text.into<Avatar>().uuid.into<string>()` and John Roe sends it `Jane Doe`
- **THEN** John Roe receives Jane Doe's UUID

#### Scenario: A field after a cast into a group
- **WHEN** a handler has the action `im $ev.sender $ev.text.into<Group>().name` and John Roe sends it `builders`
- **THEN** John Roe receives `Builders`

### Requirement: A braced value as show gives it
`handler NAME show` SHALL give a value in the form that reads as the same value. A value with no call that needs braces SHALL be given without them, though it was written in them: the zone of a `zone()` without its quotes and without the blanks around it, and `into<T>()` as it was written. A value with a `find()` or a `find_quick()` SHALL be given in braces, with a comma and a space between the two arguments, FIELD without quotes, a VALUE that was written out between double quotes, with `\"` and `\\` inside them, and a VALUE that is a `$` value as that value is given. A value with a `by_name()`, a `by_uuid()` or a `lookup()` SHALL be given in braces, with its argument as the VALUE of a `find()` is given.

#### Scenario: Braces and blanks
- **WHEN** a startup script has the line `handler morning filter add ${ev.time.zone( "UTC" ).hour} == 8` and `handler morning show` is run
- **THEN** the test is shown as `$ev.time.zone(UTC).hour == 8`

#### Scenario: A cast
- **WHEN** `handler thanks action say Received ${ev.amount.into<string>()}` and `handler thanks show` are run
- **THEN** the action is shown as `say Received $ev.amount.into<string>()`

#### Scenario: A search
- **WHEN** a startup script has the line `handler club filter add ${groups.find( "name",Builders )} is not null` and `handler club show` is run
- **THEN** the test is shown as `${groups.find(name, "Builders")} is not null`

#### Scenario: A search for a value
- **WHEN** `fetch` has the action `im ${nearby.avatars.quick().find_quick(name, $ev.text)} "you are wanted"` and `handler fetch show` is run
- **THEN** the action is shown as it was written, and reads again as the same action

#### Scenario: A field after a search
- **WHEN** a handler has the test `${groups.find(name, "Builders, Inc").uuid} == $ev.group.uuid` and `handler NAME show` is run
- **THEN** the test is shown as it was written

#### Scenario: A lookup of the grid
- **WHEN** a startup script has the line `handler relay filter add ${grid.avatars.by_name( jane.doe ).must()} in $friends` and `handler relay show` is run
- **THEN** the test is shown as `${grid.avatars.by_name("jane.doe").must()} in $friends`

#### Scenario: A cast into an avatar
- **WHEN** `relay` has the action `im ${ev.text.into<Avatar>().must()} hello` and `handler relay show` is run
- **THEN** the action is shown as `im $ev.text.into<Avatar>().must() hello`

#### Scenario: A lookup of a group
- **WHEN** a startup script has the line `handler club filter add $ev.group == ${grid.groups.by_name( Builders ).must()}` and `handler club show` is run
- **THEN** the test is shown as `$ev.group == ${grid.groups.by_name("Builders").must()}`

#### Scenario: A cast into a group
- **WHEN** `club` has the test `$ev.group == ${params.name.into<Group>().must()}` and `handler club show` is run
- **THEN** the test is shown as `$ev.group == $params.name.into<Group>().must()`

### Requirement: Where a method may stand
`quick()`, `get()`, `must()` and `ready()` SHALL be written after a lazy field, after a list the bot keeps, after a lookup of `$grid.avatars` or of `$grid.groups`, and after `into<Avatar>()` and `into<Group>()`, and nowhere else, in a filter test, a pause key and a command of an action alike; `lower()` stands where "Text in lower case" says, `count()` where "The count of a list" and "The count of a list the bot keeps" say, `find()` and `find_quick()` where "Finding an element of a list" says, `by_name()`, `by_uuid()` and `lookup()` where "Writing the collections of the grid" says, and `into<T>()` where "Casting a value" says. A name before `()` that is none of these SHALL be refused when the test or the command is added, and a method after a field that is not lazy, and a field after `ready()`, by `enable`. The value of `quick()`, `get()` and `must()` SHALL have the type of the lazy value's own.

#### Scenario: Not a lazy field
- **WHEN** a handler for `im` has the test `$ev.text.get() == hello` and is enabled
- **THEN** `enable` is answered with an error saying that `text` is no lazy field

#### Scenario: No such method
- **WHEN** `handler greet filter add $ev.sender.display_name.fetch() == JD` is run
- **THEN** the command is answered with an error naming `fetch` and the methods there are, `into<T>()`, `find()` and `find_quick()` among them

#### Scenario: After ready
- **WHEN** a handler has the test `$ev.sender.owner.ready().name == x` and is enabled
- **THEN** `enable` is answered with an error saying that `ready()` gives a `bool`

#### Scenario: Typed as the value
- **WHEN** `greet` for `im:object` has the action `im $ev.sender.owner.must() hello` and is enabled
- **THEN** `enable` is answered with an error naming `Avatar | Group` and `Avatar`, as for `$ev.sender.owner`

#### Scenario: After a lookup of the grid
- **WHEN** a handler has the test `${grid.avatars.by_name($ev.text).get()} in $friends` and is enabled
- **THEN** `enable` succeeds, and the left side is an `Avatar`

#### Scenario: After a lookup of a group
- **WHEN** a handler has the test `${grid.groups.by_name($ev.text).get()} in $groups` and is enabled
- **THEN** `enable` succeeds, and the left side is a `Group`

## REMOVED Requirements

### Requirement: Writing the grid
**Reason**: It said that `$grid` has the field `avatars` and no other, and its scenario "Groups are not built" pinned the refusal of `$grid.groups`. "Writing the collections of the grid" takes its place, with every other rule and scenario of it kept for `$grid.avatars` and given for `$grid.groups` too.
**Migration**: None for a handler that is written: every value the requirement took is taken as before. A value with `$grid.groups` and one of the three lookups, refused until now, is read.
