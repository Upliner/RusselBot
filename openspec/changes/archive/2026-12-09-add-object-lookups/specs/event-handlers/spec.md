## ADDED Requirements

### Requirement: The objects nearby, looked up
`${nearby.objects.by_name(NAME)}`, `${nearby.objects.by_uuid(UUID)}` and `${nearby.objects.lookup(TEXT)}` SHALL each stand for an object the bot looks up (see `bot-events`, "The lookup of an object nearby"): a `lazy<Object>`, in braces. `lookup()` looks up by a UUID where TEXT reads as one and by a name otherwise. The argument SHALL be as "The argument of a lookup of the grid" says. The object SHALL stand wherever an `Object` may, and what follows SHALL be what may follow a lazy `Object`.

#### Scenario: Touched by its name
- **WHEN** `radio` for `im:avatar` has the action `touch ${nearby.objects.by_name("Radio box")}`, and an object of that name stands 4 metres from the avatar
- **THEN** a firing touches it

#### Scenario: A name someone wrote
- **WHEN** a handler for `im:avatar` has the action `sit ${nearby.objects.by_name($ev.text)}` and John Roe sends it `bench` while an object named `Bench` stands near the avatar
- **THEN** the avatar sits on the bench

#### Scenario: A UUID kept in a variable
- **WHEN** a handler has the parameter `button` of the type `uuid` with the UUID of a door's button, a child prim, and the action `touch ${nearby.objects.by_uuid($params.button)}`
- **THEN** a firing touches the button

#### Scenario: Either
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender ${nearby.objects.lookup($ev.text).name}`
- **THEN** the sender receives `Radio box` for the message `radio box` and for a message that is the UUID of that box

#### Scenario: Where it is
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender ${nearby.objects.by_name("Radio box").distance.into<string>()}` and the box stands 4 metres from the avatar
- **THEN** the sender receives `4`, and the distance is read without another lookup

#### Scenario: Whose it is
- **WHEN** a handler has the action `im $ev.sender ${nearby.objects.by_name(Bench).owner.name}` and the bench is Jane Doe's
- **THEN** the sender receives Jane Doe's name, which is looked up as that of any avatar

#### Scenario: The object of an event
- **WHEN** a handler for `im:object` has the test `$ev.sender == ${nearby.objects.by_name("Radio box")}`
- **THEN** the test holds for a message of that box, and for a message of no other object

#### Scenario: Among the objects nearby
- **WHEN** a handler has the parameter `box` of the type `uuid` and the test `${nearby.objects.by_uuid($params.box)} in $nearby.objects`
- **THEN** the test holds where the UUID is that of a root prim in the world within the object scan's distance, and not where it is that of a child prim

#### Scenario: In a pause key
- **WHEN** `handler radio pause key ${nearby.objects.by_name($ev.text)}` is run and `radio`, which is for `im:avatar`, is enabled
- **THEN** both succeed, and the key is an `Object`

#### Scenario: A text as the UUID
- **WHEN** a handler for `im:avatar` has the test `${nearby.objects.by_uuid($ev.text)} is null` and is enabled
- **THEN** `enable` is answered with an error naming `string` and `uuid`, and with `${nearby.objects.by_uuid(hello)}` with one naming `hello` and `uuid`

#### Scenario: An object as the argument
- **WHEN** a handler for `im:object` has the test `${nearby.objects.lookup($ev.sender)} is null` and is enabled
- **THEN** `enable` is answered with an error naming `Object`, and saying that `lookup()` takes a `string` or a `uuid`

#### Scenario: No argument, or two
- **WHEN** `handler radio filter add '${nearby.objects.by_name()}' is null` or the same with `by_name(Radio, box)` is run with `rslbot ctl`
- **THEN** each is answered with an error saying that `by_name()` takes one name

#### Scenario: An absent value as the name
- **WHEN** a handler for `request` has the test `${nearby.objects.by_name($ev.text)} is null` and a teleport offer without a text arrives
- **THEN** the test holds at once, and the simulator is asked nothing

### Requirement: A lookup within a distance
A lookup of `$nearby.objects` MAY follow a `scan(DISTANCE)` (see "The objects within a distance, as written"), and SHALL then look within DISTANCE metres; after a `scan()` without a distance, and without a `scan()`, it SHALL look as far as the object scan of the region reaches. A distance that is a `$` value SHALL be read before the argument of the lookup, and where it is null the lookup SHALL give null and ask nothing.

#### Scenario: Further than the object scan reaches
- **WHEN** a handler has the action `touch ${nearby.objects.scan(96).by_name(Sign)}`, `scan_distance` is not configured, and the sign stands 80 metres from the avatar
- **THEN** a firing has the simulator describe objects within 96 metres, and touches the sign

#### Scenario: Nearer than the object is
- **WHEN** a lamp named `Lamp` stands 20 metres from the avatar and a handler has the test `${nearby.objects.scan(chat).by_name(Lamp)} is not null`
- **THEN** the test holds, and with `scan(whisper)` it does not

#### Scenario: A distance kept in a variable
- **WHEN** a handler has the parameter `reach` of the type `int` with the value `64` and the action `touch ${nearby.objects.scan($params.reach).lookup($ev.text)}`
- **THEN** a firing looks the object up within 64 metres

#### Scenario: No distance
- **WHEN** a handler has the parameter `reach` of the type `int` without a value and the test `${nearby.objects.scan($params.reach).by_name(Lamp)} is null`
- **THEN** the test holds at once, and the simulator is asked nothing

#### Scenario: Without a distance
- **WHEN** a startup script has the line `handler radio action touch ${nearby.objects.scan().by_name("Radio box")}`
- **THEN** a firing looks the box up as `${nearby.objects.by_name("Radio box")}` does

### Requirement: Reading a lookup of the objects nearby
A lookup of `$nearby.objects` SHALL be read as a lazy field is: `quick()` gives the object where the bot has it, described and with its properties, and asks the simulator nothing; `get()`, and the lookup without a method, has the bot look it up first; `must()` does as `get()` and ends the firing or turns the event away where it does not come; `ready()` is true where `quick()` gives it. A lookup SHALL be made once for an event, and the object SHALL be read as it is when the value is read.

#### Scenario: Known already
- **WHEN** `$nearby.objects` was looked up a minute ago and a handler has the test `${nearby.objects.by_name("Radio box").quick()} is not null`
- **THEN** the test holds as the event arrives, and the simulator is asked nothing

#### Scenario: Not known, as it is
- **WHEN** nothing has started the object scan in the region and a handler has the test `${nearby.objects.by_name("Radio box").quick()} is null`
- **THEN** the test holds at once, though the box stands beside the avatar, and the simulator is asked nothing

#### Scenario: Waited for
- **WHEN** a handler has the test `${nearby.objects.by_name("Radio box")} is not null` in a region where nothing has started the object scan
- **THEN** the test holds once the simulator has named the box, and the handler acts on the event

#### Scenario: Not there
- **WHEN** a handler has the test `${nearby.objects.by_name("No such thing")} is null`
- **THEN** the test holds once the lookup has failed, and the operator log has the line of a failed lookup with the handler and the value as it was written

#### Scenario: Must
- **WHEN** a handler has the action `touch ${nearby.objects.by_name($ev.text).must()}` and the message is `No such thing`
- **THEN** the firing ends without a touch, with a line in the operator log, and the handler stays enabled

#### Scenario: Ready or not
- **WHEN** a handler has the test `${nearby.objects.by_name("Radio box").ready()} == false`
- **THEN** the test holds while the bot does not have the box with its name, and nothing is waited for

#### Scenario: Two handlers, one lookup
- **WHEN** two handlers for `im:avatar` each read `${nearby.objects.by_name($ev.text)}` and the message `Radio box` arrives
- **THEN** the simulator is asked once, and both go on when the box is found

#### Scenario: A field after a method
- **WHEN** a handler has the action `im $ev.sender ${nearby.objects.by_name($ev.text).must().owner.name}` and is enabled
- **THEN** `enable` succeeds, and a firing looks the owner's name up

#### Scenario: Read again later in an action
- **WHEN** a handler has the commands `touch ${nearby.objects.by_name(Cart)}`, `sleep 10s` and `im $ev.sender ${nearby.objects.by_name(Cart).distance.into<string>()}`, and the cart rolls from 4 to 9 metres away during the sleep
- **THEN** the cart is looked up once, and the sender receives `9`

#### Scenario: After a teleport in an action
- **WHEN** a handler has the commands `touch ${nearby.objects.by_name(Bell)}`, `tp Welcome` and `touch ${nearby.objects.by_name(Bell)}`, and each region has a bell
- **THEN** the third command looks the bell up in `Welcome`, and touches the bell of that region

### Requirement: Casting into an object
`into<Object>()` after a value that is a `string` or a `uuid` SHALL stand for the object `lookup()` of `$nearby.objects` gives for that value: a `lazy<Object>`, read, typed and refused as that lookup is, and written without braces. `quick()`, `get()`, `must()` and `ready()` MAY follow it, and after them or without them what may follow an `Object`. After a value of any other type it SHALL be refused by `enable`, as "A cast that is refused" says.

#### Scenario: A UUID kept in a variable
- **WHEN** a handler for `im:avatar` has the parameter `box` of the type `uuid` and the action `touch $params.box.into<Object>()`
- **THEN** a firing touches the object of that UUID, as with `${nearby.objects.lookup($params.box)}`

#### Scenario: A name someone wrote
- **WHEN** a handler for `im:avatar` has the action `sit $ev.text.into<Object>()` and John Roe sends it `bench` while an object named `Bench` stands near the avatar
- **THEN** the avatar sits on the bench

#### Scenario: A UUID someone wrote
- **WHEN** John Roe sends that handler the UUID of the bench
- **THEN** the avatar sits on the bench

#### Scenario: Must after a cast
- **WHEN** a handler has the action `touch $ev.text.into<Object>().must()` and the message is `No such thing`
- **THEN** the firing ends without a touch, and the handler stays enabled

#### Scenario: Quick after a cast
- **WHEN** a handler has the test `$ev.text.into<Object>().quick() is not null`
- **THEN** the test holds for the name of an object the bot has with its properties, and the simulator is asked nothing

#### Scenario: A field after a cast
- **WHEN** a handler has the test `$params.box.into<Object>().placement == hud`
- **THEN** the test holds where the UUID is that of a HUD the avatar wears

#### Scenario: An object into an object
- **WHEN** a handler for `im:object` has the test `$ev.sender.into<Object>() in $nearby.objects` and is enabled
- **THEN** `enable` is answered with an error naming `Object` twice

#### Scenario: A number into an object
- **WHEN** a handler for `money:received` has the action `touch $ev.amount.into<Object>()` and is enabled
- **THEN** `enable` is answered with an error naming `amount` and `Object`

## MODIFIED Requirements

### Requirement: Values in a command
In a filter test, a pause key and an action, an argument that is `$ev`, `$ev.` with a path of fields, `$params.` with a parameter's name, `$globals.` with a global variable's name, `$parent.params.` with a parameter's name, or `$me`, alone or with a path of fields, SHALL stand for that value. A field of a path that is lazy MAY be followed by a method (see "Methods of a lazy value"), and a value that is a `string`, a parameter, a global and a parameter of the handler depended on among them, by `lower()` (see "Text in lower case"), a list of values, a variable that is a list or a set among them, by `count()` (see "The count of a list"), and a value that is a `time` by `zone(ZONE)` and a field of the `localtime` it gives (see "A time in a zone"). A value MAY be followed by `into<T>()`, which gives it as a value of another type (see "Casting a value"), and MAY be written in braces, as `${ev.sender}` (see "A value in braces"). "A variable as a value" says what a parameter and a global stand for, "The parameters of the handler depended on" what `$parent.params.NAME` reads, and "Membership tests" where one that is a list or a set stands. On the right of `in` and `not in`, `$friends`, `$groups`, `$nearby.avatars` and `$nearby.objects` SHALL stand for the lists the bot keeps (see `value-lists`), alone or with a method, the last also with a `scan()` (see "The objects within a distance, as written"), and `ready()` after each SHALL stand for a `bool` wherever a value may stand (see "Methods of a list the bot keeps", "Whether a kept list is ready" and "Writing the lists of what is nearby"). A list the bot keeps MAY be followed by `count()`, `find(FIELD, VALUE)` and `find_quick(FIELD, VALUE)`, each of which gives a value (see "The count of a list the bot keeps", "Finding an element of a list" and "Finding without a lookup"). `$grid.avatars` and `$grid.groups` with `by_name()`, `by_uuid()` or `lookup()` SHALL stand for an avatar and for a group the bot looks up (see "The avatars of the grid", "The groups of the grid" and "Writing the collections of the grid"), and `$nearby.objects` with one of the three, after a `scan()` or without, for an object the bot looks up (see "The objects nearby, looked up"). An argument that starts with `$` and a letter, or with `${`, and is none of these SHALL be an error. A value SHALL be put in as one argument, with its type, and SHALL NOT be read again as text: not split into arguments, and not read for a channel, an option or a name.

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

#### Scenario: An object nearby as the object of a command
- **WHEN** `handler radio action touch ${nearby.objects.find(name, "Radio box")}` is run and `radio`, which is for `im:avatar`, is enabled
- **THEN** both succeed

#### Scenario: Where an object is
- **WHEN** `handler near filter add $ev.sender.distance < 10` is run and `near`, which is for `im:object`, is enabled
- **THEN** both succeed

#### Scenario: An object looked up as the object of a command
- **WHEN** `handler radio action touch ${nearby.objects.by_name("Radio box")}` and `handler radio action sit $ev.text.into<Object>()` are run and `radio`, which is for `im:avatar`, is enabled
- **THEN** all three succeed

### Requirement: Arguments of a method
Between the brackets of a method in braces the arguments SHALL be separated by commas, and the spaces and tabs around each left out. An argument that starts with `$` SHALL be a value; any other a word written out, between double quotes or without, with `\"` and `\\` inside the quotes. A method SHALL be given as many arguments as it takes, each of the kind it asks for: `zone()` takes one, written out; `find()` and `find_quick()` take two, a field written out and a value that is written out or a `$` value (see "The arguments of find()"); `by_name()`, `by_uuid()` and `lookup()` take one, written out or a `$` value (see "The argument of a lookup of the grid" and "The objects nearby, looked up"); `scan()` takes one, a distance written out or a `$` value, or none (see "The objects within a distance, as written"); and every other method none. Any other call SHALL be refused when the command is run.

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

#### Scenario: Two arguments, one of them a value
- **WHEN** a startup script has the line `handler fetch filter add ${nearby.avatars.find( name , $ev.text )} is not null`
- **THEN** the test is the one `${nearby.avatars.find(name, $ev.text)} is not null` gives

#### Scenario: A comma between quotes
- **WHEN** a startup script has the line `handler club filter add ${groups.find(name, "Builders, Inc")} is not null`
- **THEN** `find()` has two arguments, and the second is the text `Builders, Inc`

#### Scenario: Three arguments
- **WHEN** `handler club filter add '${groups.find(name, Builders, Inc)}' is not null` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that `find()` takes a field and a value

#### Scenario: A name with a blank
- **WHEN** a startup script has the line `handler relay filter add ${grid.avatars.by_name( "Jane Doe" )} in $friends`
- **THEN** the test is the one `${grid.avatars.by_name("Jane Doe")} in $friends` gives

#### Scenario: A distance with blanks around it
- **WHEN** a startup script has the line `handler near filter add ${nearby.objects.scan( 64 ).count()} > 0`
- **THEN** the test is the one `${nearby.objects.scan(64).count()} > 0` gives

#### Scenario: Two calls with an argument each
- **WHEN** a startup script has the line `handler radio action touch ${nearby.objects.scan( 64 ).by_name( "Radio box" )}`
- **THEN** the action is the one `touch ${nearby.objects.scan(64).by_name("Radio box")}` gives

### Requirement: Where a method may stand
`quick()`, `get()`, `must()` and `ready()` SHALL be written after a lazy field, after a list the bot keeps, after a lookup of `$grid.avatars`, of `$grid.groups` or of `$nearby.objects`, and after `into<Avatar>()`, `into<Group>()` and `into<Object>()`, and nowhere else, in a filter test, a pause key and a command of an action alike; `lower()` stands where "Text in lower case" says, `count()` where "The count of a list" and "The count of a list the bot keeps" say, `find()` and `find_quick()` where "Finding an element of a list" says, `scan()` where "The objects within a distance, as written" says, `by_name()`, `by_uuid()` and `lookup()` where "Writing the collections of the grid" and "The objects nearby, looked up" say, and `into<T>()` where "Casting a value" says. A name before `()` that is none of these SHALL be refused when the test or the command is added, and a method after a field that is not lazy, and a field after `ready()`, by `enable`. The value of `quick()`, `get()` and `must()` SHALL have the type of the lazy value's own.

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

#### Scenario: After the placement of an object
- **WHEN** a handler for `im:object` has the test `$ev.sender.placement.quick() == hud` and is enabled
- **THEN** `enable` succeeds

#### Scenario: After a lookup of an object
- **WHEN** a handler has the test `${nearby.objects.by_name("Radio box").quick().distance} < 10` and is enabled
- **THEN** `enable` succeeds

### Requirement: The casts
`into<T>()` SHALL turn an `int` into a `float` and a `float` into an `int`; an `amount` into an `int` and an `int` into an `amount`; an `int`, a `float`, an `amount`, a `uuid` and a `duration` into a `string`, which SHALL be what `handler NAME show` writes for the value; and a `string` into an `int`, a `float` and a `uuid`, read as a word written out of that type is read. A `float` SHALL give the whole number towards zero, and an `int` the nearest `float`. It SHALL turn a `string` and a `uuid` into an `Avatar`, into a `Group` and into an `Object` by a lookup, the three casts that wait (see "Casting into an avatar", "Casting into a group" and "Casting into an object").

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

#### Scenario: A text as an object
- **WHEN** a handler for `im:avatar` has the action `touch $ev.text.into<Object>()` and John Roe sends it `Radio box`
- **THEN** the avatar touches the nearest object of that name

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
- **WHEN** a handler for `im:object` has the test `$ev.text.into<Experience>() is null` and is enabled
- **THEN** `enable` is answered with an error naming `string` and `Experience`

#### Scenario: A type into itself
- **WHEN** a handler for `money` has the test `$ev.amount.into<amount>() > 5` and is enabled
- **THEN** `enable` is answered with an error naming `amount` twice

#### Scenario: A set
- **WHEN** `tp` has the parameter `trusted` of the type `set<Avatar>` and the action `say $params.trusted.into<string>()`, and `handler tp enable` is run
- **THEN** the command is answered with an error naming `set<Avatar>` and `string`

### Requirement: What may follow a cast
What follows `into<T>()` SHALL be what may follow a value of the type T: `lower()` after `into<string>()`, another `into<T>()`, after `into<Avatar>()` the methods of a lazy value and the fields of an `Avatar`, after `into<Group>()` those methods and the fields of a `Group`, and after `into<Object>()` those methods and the fields of an `Object`. `into<T>()` itself MAY follow every step whose value has a type it casts: a field, a method of a lazy field, `lower()`, `count()` and a field of a `localtime` among them.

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

#### Scenario: A field after a cast into an object
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender $ev.text.into<Object>().owner.name` and is enabled
- **THEN** `enable` succeeds

### Requirement: A braced value as show gives it
`handler NAME show` SHALL give a value in the form that reads as the same value. A value with no call that needs braces SHALL be given without them, though it was written in them: the zone of a `zone()` without its quotes and without the blanks around it, and `into<T>()` as it was written. A value with a `find()` or a `find_quick()` SHALL be given in braces, with a comma and a space between the two arguments, FIELD without quotes, a VALUE that was written out between double quotes, with `\"` and `\\` inside them, and a VALUE that is a `$` value as that value is given. A value with a `by_name()`, a `by_uuid()` or a `lookup()` SHALL be given in braces, with its argument as the VALUE of a `find()` is given, and with the `scan()` before it as written below. A value with a `scan()` that has a distance SHALL be given in braces, a distance that was written out without quotes; a `scan()` without one is given as it was written.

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

#### Scenario: A scan with a distance
- **WHEN** a startup script has the line `handler radio action touch ${nearby.objects.scan( "64" ).find(name, "Radio box")}` and `handler radio show` is run
- **THEN** the action is shown as `touch ${nearby.objects.scan(64).find(name, "Radio box")}`

#### Scenario: A list of the objects within a distance
- **WHEN** `near` has the test `$ev.sender in ${nearby.objects.scan($params.reach).quick()}` and `handler near show` is run
- **THEN** the test is shown as it was written

#### Scenario: A lookup of an object
- **WHEN** a startup script has the line `handler radio action touch ${nearby.objects.scan( 64 ).by_name( Bench )}` and `handler radio show` is run
- **THEN** the action is shown as `touch ${nearby.objects.scan(64).by_name("Bench")}`

#### Scenario: A cast into an object
- **WHEN** `radio` has the action `touch ${params.box.into<Object>().must()}` and `handler radio show` is run
- **THEN** the action is shown as `touch $params.box.into<Object>().must()`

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
- **THEN** the command is answered with an error saying that `by_name()` follows `$grid.avatars`, `$grid.groups` and `$nearby.objects`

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

### Requirement: Writing the lists of what is nearby
`$nearby.avatars` and `$nearby.objects` SHALL be written whole: `$nearby` alone, `$nearby` with another field, and a field after either SHALL be refused when the test or the command is added, with an error naming both. Neither SHALL be a value by itself: each stands on the right of `in` and `not in` and on the left of `is empty` and `is not empty`, `is null` does not ask it, and no pause key and no command takes it. `count()`, `find()` and `find_quick()` after it give values, and so do `by_name()`, `by_uuid()` and `lookup()` after `$nearby.objects`, which `$nearby.avatars` does not take.

#### Scenario: Nearby alone
- **WHEN** `handler here filter add $ev.sender in $nearby` is run
- **THEN** the command is answered with an error naming `$nearby.avatars` and `$nearby.objects`

#### Scenario: Another field
- **WHEN** `handler here filter add $ev.sender in $nearby.plants` is run
- **THEN** the command is answered with an error saying that `$nearby` has the fields `avatars` and `objects` and no other

#### Scenario: No field of the list
- **WHEN** `handler here filter add $ev.sender.name in $nearby.avatars.name` or `handler here filter add $ev.sender.name in $nearby.objects.name` is run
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

#### Scenario: Counted and searched
- **WHEN** `handler here filter add $nearby.avatars.count() > 0` and `handler here filter add ${nearby.avatars.find(name, $ev.text)} is not null` are run
- **THEN** both succeed

#### Scenario: Nearby alone, in braces
- **WHEN** `handler here filter add '${nearby.find(name, x)}' is not null` is run with `rslbot ctl`
- **THEN** the command is answered with an error naming `$nearby.avatars` and `$nearby.objects`

#### Scenario: The objects where a value is asked for
- **WHEN** `handler here action touch $nearby.objects` or `handler here filter add $nearby.objects is not null` is run
- **THEN** the command is answered with an error naming `$nearby.objects`

#### Scenario: The objects counted and searched
- **WHEN** `handler here filter add $nearby.objects.count() > 0` and `handler here filter add ${nearby.objects.find(name, $ev.text)} is not null` are run
- **THEN** both succeed

#### Scenario: A lookup after the avatars nearby
- **WHEN** `handler here filter add '${nearby.avatars.by_name("Jane Doe")}' is null` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that `by_name()` follows `$grid.avatars`, `$grid.groups` and `$nearby.objects`

#### Scenario: A lookup of an object without braces
- **WHEN** `handler here filter add '$nearby.objects.by_name(Bench)' is null` is run with `rslbot ctl`
- **THEN** the command is answered with an error naming the value, and saying that a call with arguments is written in braces

#### Scenario: A lookup after a method of the list
- **WHEN** `handler here filter add '${nearby.objects.quick().by_name(Bench)}' is null` or `handler here filter add '${nearby.objects.by_name(Bench).by_name(Bench)}' is null` is run with `rslbot ctl`
- **THEN** each is answered with an error saying that a lookup follows `$nearby.objects` or its `scan()`, once

### Requirement: The objects within a distance, as written
`scan(DISTANCE)` after `$nearby.objects` SHALL stand for the list within DISTANCE metres (see `value-lists`, "The objects within a distance"), read and followed as the list is. DISTANCE SHALL be a whole number from 1 to 1024 or one of `shout`, `chat` and `whisper`, written out, or a `$` value that is an `int`; `scan()` without it SHALL be the list. With a distance it SHALL be written in braces. It SHALL follow `$nearby.objects` only, once, and only what follows the list SHALL follow it, a lookup among it (see "A lookup within a distance").

#### Scenario: Further than the object scan reaches
- **WHEN** a handler has the action `touch ${nearby.objects.scan(96).find(name, "Radio box")}`, `scan_distance` is not configured, and the box stands 80 metres from the avatar
- **THEN** a firing has the simulator describe objects within 96 metres, and touches the box

#### Scenario: A distance by a word
- **WHEN** a handler has the test `${nearby.objects.scan(chat).count()} > 0`
- **THEN** the objects within 20 metres are counted, as with `scan(20)`

#### Scenario: A distance kept in a variable
- **WHEN** a handler has the parameter `reach` of the type `int` with the value `64` and the test `$ev.sender in ${nearby.objects.scan($params.reach)}`
- **THEN** the test holds for a message of an object 50 metres away, and not for one 70 metres away

#### Scenario: A method after it
- **WHEN** a handler has the test `$ev.sender in ${nearby.objects.scan(10).quick()}` and the list has not been looked up in the region
- **THEN** the test does not hold at once, and the simulator is asked nothing

#### Scenario: Without a distance
- **WHEN** `handler near filter add $nearby.objects.scan().count() > 0` is run
- **THEN** the command succeeds without braces, and the test is the one `$nearby.objects.count() > 0` gives

#### Scenario: A float as the distance
- **WHEN** a handler has the parameter `reach` of the type `float` and the test `${nearby.objects.scan($params.reach).count()} > 0`, and is enabled
- **THEN** `enable` is answered with an error naming `float` and `int`

#### Scenario: No distance at all
- **WHEN** `handler near filter add '${nearby.objects.scan(0).count()}' > 0` or the same with `scan(2000)`, `scan(far)` or `scan(10, 20)` is run with `rslbot ctl`
- **THEN** each is answered with an error saying that a distance is a whole number from 1 to 1024, `shout`, `chat` or `whisper`

#### Scenario: Without braces
- **WHEN** `handler near filter add '$nearby.objects.scan(10).count()' > 0` is run with `rslbot ctl`
- **THEN** the command is answered with an error naming the value, and saying that a call with arguments is written in braces

#### Scenario: After another list, and twice
- **WHEN** `handler near filter add $friends.scan().count() > 0` or `handler near filter add '${nearby.objects.scan(10).scan(20).count()}' > 0` is run
- **THEN** each is answered with an error saying that `scan()` follows `$nearby.objects`, once

#### Scenario: A field after it
- **WHEN** `handler near filter add '${nearby.objects.scan(10).name}' == Bench` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that a list the bot keeps has no fields

#### Scenario: A lookup after it
- **WHEN** `handler near action touch ${nearby.objects.scan(96).by_name(Sign)}` is run
- **THEN** the command succeeds
