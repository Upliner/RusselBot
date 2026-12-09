## ADDED Requirements

### Requirement: The objects nearby in a test and a command
`$nearby.objects` SHALL be read as the other lists the bot keeps are: what "Membership tests", "Empty tests on a list the bot keeps", "Methods of a list the bot keeps", "Whether a kept list is ready", "The count of a list the bot keeps", "Finding an element of a list" and "Finding without a lookup" say of `$nearby.avatars` SHALL hold for it, with `Object` for `Avatar` and with the lookup of `value-lists`, "The lookup of the objects nearby", and its time limit for the 5 seconds.

#### Scenario: An object that is around
- **WHEN** `near` for `im:object` has the test `$ev.sender in $nearby.objects`, and a bench 5 metres from the avatar sends it a message
- **THEN** the test holds, and it does not hold for a message of an object in another region

#### Scenario: Nothing around
- **WHEN** a handler has the test `$nearby.objects is empty`, no object is within the object scan's distance and the avatar wears nothing
- **THEN** the test holds once the list has been looked up

#### Scenario: Counted
- **WHEN** a handler has the test `$nearby.objects.count() > 100` and 40 objects are in the list
- **THEN** the test does not hold

#### Scenario: The nearest of a name, touched
- **WHEN** a handler for `im:avatar` has the action `touch ${nearby.objects.find(name, "Radio box")}`, and two objects of that name stand 4 and 12 metres from the avatar
- **THEN** a firing touches the one 4 metres away

#### Scenario: A seat by its name
- **WHEN** a handler has the action `sit ${nearby.objects.find(name, Bench)}` and a bench stands near the avatar
- **THEN** a firing has the avatar sit on it

#### Scenario: Waited for
- **WHEN** a filter reads `$nearby.objects` in a region where nothing has started the object scan
- **THEN** the filter is decided when the lookup of the list is answered, between 3 and 30 seconds after the event

#### Scenario: As it is
- **WHEN** a handler has the test `${nearby.objects.find_quick(name, Bench)} is not null` and the list has not been looked up in the region
- **THEN** the test does not hold at once, and the simulator is asked nothing

#### Scenario: As it is, waited for
- **WHEN** the test is `${nearby.objects.get().find_quick(name, Bench)} is not null`, the list has not been looked up in the region, and a bench named `Bench` is around
- **THEN** the lookup of the list is started, and the test holds once it is answered

#### Scenario: Must
- **WHEN** a handler has the test `$ev.sender in $nearby.objects.must()` and the avatar is teleported away while the list is waited for
- **THEN** the event is turned away, with a line in the operator log

#### Scenario: A field of the object found
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender ${nearby.objects.find(name, "Radio box").distance.into<string>()}` and the box stands 4 metres from the avatar
- **THEN** the sender receives `4`

### Requirement: What a search of the objects takes
FIELD of a `find()` and of a `find_quick()` of `$nearby.objects` SHALL be `uuid`, `name` or `placement`. A `name` SHALL match as a whole, with its letters as they are; a `placement` SHALL be one of `hud`, `worn`, `worn_by` and `in_world`, written out, or a `$` value that is a `Placement`. Any other field of an `Object`, and a word that is no placement, SHALL be refused with an error naming what may stand there.

#### Scenario: By UUID
- **WHEN** a handler has the parameter `box` of the type `uuid` and the test `${nearby.objects.find(uuid, $params.box)} is not null`
- **THEN** the test holds while the object of that UUID is in the list

#### Scenario: By placement
- **WHEN** the avatar wears a HUD and a handler has the test `${nearby.objects.find(placement, hud)} is not null`
- **THEN** the test holds

#### Scenario: The whole name
- **WHEN** an object named `Radio box` stands near the avatar
- **THEN** `${nearby.objects.find(name, "Radio box")}` is that object, and `${nearby.objects.find(name, Radio)}` and `${nearby.objects.find(name, "radio box")}` are null

#### Scenario: By distance, or by owner
- **WHEN** a handler has the test `${nearby.objects.find(distance, 4)} is not null` or `${nearby.objects.find(owner, $ev.sender)} is not null` and is enabled
- **THEN** `enable` is answered with an error naming the field, and `uuid`, `name` and `placement`

#### Scenario: A word that is no placement
- **WHEN** a handler has the test `${nearby.objects.find(placement, floating)} is not null` and is enabled
- **THEN** `enable` is answered with an error naming `floating` and the four placements

### Requirement: The objects within a distance, as written
`scan(DISTANCE)` after `$nearby.objects` SHALL stand for the list within DISTANCE metres (see `value-lists`, "The objects within a distance"), read and followed as the list is. DISTANCE SHALL be a whole number from 1 to 1024 or one of `shout`, `chat` and `whisper`, written out, or a `$` value that is an `int`; `scan()` without it SHALL be the list. With a distance it SHALL be written in braces. It SHALL follow `$nearby.objects` only, once, and only what follows the list SHALL follow it.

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

### Requirement: Placement and distance in a test
`placement` and `distance` after an `Object` SHALL be lazy fields (see `bot-events`, "Placement and distance of an object"), read with `quick()`, `get()`, `must()` and `ready()` as every lazy field is, and with `get()` where none is written. A `placement` SHALL be compared with `==` and `!=` to `hud`, `worn`, `worn_by` or `in_world`, written out, and `enable` SHALL refuse another word. A `distance` SHALL be compared as a `float` is.

#### Scenario: A HUD of the avatar's
- **WHEN** `hud` for `im:object` has the test `$ev.sender.placement == hud`, and a HUD the bot's avatar wears sends it a message
- **THEN** the test holds, and it does not hold for a message of a bench

#### Scenario: Near enough
- **WHEN** a handler for `im:object` has the test `$ev.sender.distance < 10`
- **THEN** the test holds for a message of an object 5 metres from the avatar, and not for one 30 metres away

#### Scenario: Not around
- **WHEN** the handler has that test and an object in another region sends the avatar a message
- **THEN** the test does not hold, and the operator log has the line of a failed lookup with the handler and `$ev.sender.distance`

#### Scenario: As the event arrives
- **WHEN** a handler has the test `$ev.sender.distance.quick() is null`
- **THEN** the test holds for every message of an object, and the simulator is asked nothing

#### Scenario: Must
- **WHEN** a handler has the test `$ev.sender.placement.must() != worn_by` and the object is not around
- **THEN** the event is turned away, with a line in the operator log

#### Scenario: Ready on an element
- **WHEN** a handler has the test `${nearby.objects.find(name, Bench).distance.ready()} == true` and a bench is in the list
- **THEN** the test holds, and the distance is read without a lookup

#### Scenario: A word that is no placement
- **WHEN** a handler has the test `$ev.sender.placement == floating` and is enabled
- **THEN** `enable` is answered with an error naming `floating`, and `hud`, `worn`, `worn_by` and `in_world`

#### Scenario: The seat
- **WHEN** the avatar sits on a bench and a handler has the test `$me.state.seat.placement == in_world`
- **THEN** the test holds

### Requirement: Writing the lists of what is nearby
`$nearby.avatars` and `$nearby.objects` SHALL be written whole: `$nearby` alone, `$nearby` with another field, and a field after either SHALL be refused when the test or the command is added, with an error naming both. Neither SHALL be a value by itself: each stands on the right of `in` and `not in` and on the left of `is empty` and `is not empty`, `is null` does not ask it, and no pause key and no command takes it. `count()`, `find()` and `find_quick()` after it give values.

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

## MODIFIED Requirements

### Requirement: Values in a command
In a filter test, a pause key and an action, an argument that is `$ev`, `$ev.` with a path of fields, `$params.` with a parameter's name, `$globals.` with a global variable's name, `$parent.params.` with a parameter's name, or `$me`, alone or with a path of fields, SHALL stand for that value. A field of a path that is lazy MAY be followed by a method (see "Methods of a lazy value"), and a value that is a `string`, a parameter, a global and a parameter of the handler depended on among them, by `lower()` (see "Text in lower case"), a list of values, a variable that is a list or a set among them, by `count()` (see "The count of a list"), and a value that is a `time` by `zone(ZONE)` and a field of the `localtime` it gives (see "A time in a zone"). A value MAY be followed by `into<T>()`, which gives it as a value of another type (see "Casting a value"), and MAY be written in braces, as `${ev.sender}` (see "A value in braces"). "A variable as a value" says what a parameter and a global stand for, "The parameters of the handler depended on" what `$parent.params.NAME` reads, and "Membership tests" where one that is a list or a set stands. On the right of `in` and `not in`, `$friends`, `$groups`, `$nearby.avatars` and `$nearby.objects` SHALL stand for the lists the bot keeps (see `value-lists`), alone or with a method, the last also with a `scan()` (see "The objects within a distance, as written"), and `ready()` after each SHALL stand for a `bool` wherever a value may stand (see "Methods of a list the bot keeps", "Whether a kept list is ready" and "Writing the lists of what is nearby"). A list the bot keeps MAY be followed by `count()`, `find(FIELD, VALUE)` and `find_quick(FIELD, VALUE)`, each of which gives a value (see "The count of a list the bot keeps", "Finding an element of a list" and "Finding without a lookup"). `$grid.avatars` and `$grid.groups` with `by_name()`, `by_uuid()` or `lookup()` SHALL stand for an avatar and for a group the bot looks up (see "The avatars of the grid", "The groups of the grid" and "Writing the collections of the grid"). An argument that starts with `$` and a letter, or with `${`, and is none of these SHALL be an error. A value SHALL be put in as one argument, with its type, and SHALL NOT be read again as text: not split into arguments, and not read for a channel, an option or a name.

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

### Requirement: Methods of a list the bot keeps
On the right of `in` and `not in`, `$friends`, `$groups`, `$nearby.avatars` and `$nearby.objects`, the last with a `scan()` or without, SHALL each take `quick()`, `get()` or `must()`. `quick()` SHALL read the list as it is and SHALL never wait: where the list is not ready, the test does not hold. `get()` SHALL wait for the list first where it is not ready (see `value-lists`, "The lookup behind a list the bot keeps"). `must()` SHALL do as `get()` and turn the event away where the list does not come.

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

#### Scenario: The avatars nearby as they are
- **WHEN** a handler for `im:avatar` has the test `$ev.sender not in $nearby.avatars.quick()` and a message arrives after an arrival and before the simulator has listed the region's avatars
- **THEN** the test does not hold at once, and nothing is waited for

#### Scenario: The avatars nearby waited for
- **WHEN** the test is `$ev.sender not in $nearby.avatars`, the message is John Roe's, who is not in the region, and the simulator lists the region's avatars a second after it
- **THEN** the test holds once the list has come, and the handler acts on the message

#### Scenario: The objects nearby as they are
- **WHEN** a handler for `im:object` has the test `$ev.sender in $nearby.objects.quick()` and the list has not been looked up in the region
- **THEN** the test does not hold at once, and the simulator is asked nothing

### Requirement: Arguments of a method
Between the brackets of a method in braces the arguments SHALL be separated by commas, and the spaces and tabs around each left out. An argument that starts with `$` SHALL be a value; any other a word written out, between double quotes or without, with `\"` and `\\` inside the quotes. A method SHALL be given as many arguments as it takes, each of the kind it asks for: `zone()` takes one, written out; `find()` and `find_quick()` take two, a field written out and a value that is written out or a `$` value (see "The arguments of find()"); `by_name()`, `by_uuid()` and `lookup()` take one, written out or a `$` value (see "The argument of a lookup of the grid"); `scan()` takes one, a distance written out or a `$` value, or none (see "The objects within a distance, as written"); and every other method none. Any other call SHALL be refused when the command is run.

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

### Requirement: Where a method may stand
`quick()`, `get()`, `must()` and `ready()` SHALL be written after a lazy field, after a list the bot keeps, after a lookup of `$grid.avatars` or of `$grid.groups`, and after `into<Avatar>()` and `into<Group>()`, and nowhere else, in a filter test, a pause key and a command of an action alike; `lower()` stands where "Text in lower case" says, `count()` where "The count of a list" and "The count of a list the bot keeps" say, `find()` and `find_quick()` where "Finding an element of a list" says, `scan()` where "The objects within a distance, as written" says, `by_name()`, `by_uuid()` and `lookup()` where "Writing the collections of the grid" says, and `into<T>()` where "Casting a value" says. A name before `()` that is none of these SHALL be refused when the test or the command is added, and a method after a field that is not lazy, and a field after `ready()`, by `enable`. The value of `quick()`, `get()` and `must()` SHALL have the type of the lazy value's own.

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

### Requirement: A braced value as show gives it
`handler NAME show` SHALL give a value in the form that reads as the same value. A value with no call that needs braces SHALL be given without them, though it was written in them: the zone of a `zone()` without its quotes and without the blanks around it, and `into<T>()` as it was written. A value with a `find()` or a `find_quick()` SHALL be given in braces, with a comma and a space between the two arguments, FIELD without quotes, a VALUE that was written out between double quotes, with `\"` and `\\` inside them, and a VALUE that is a `$` value as that value is given. A value with a `by_name()`, a `by_uuid()` or a `lookup()` SHALL be given in braces, with its argument as the VALUE of a `find()` is given. A value with a `scan()` that has a distance SHALL be given in braces, a distance that was written out without quotes; a `scan()` without one is given as it was written.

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

### Requirement: Finding without a lookup
`find_quick(FIELD, VALUE)` SHALL stand for what `find(FIELD, VALUE)` stands for, with one difference: it SHALL NOT have the bot look a lazy FIELD up. It compares that field where the bot has it, and an element whose field the bot does not have does not match. It SHALL be written, typed and refused as `find()` is, and SHALL read the list and VALUE as `find()` does, with one exception: directly after `$nearby.objects`, or after its `scan()`, it SHALL read the list as `quick()` does, and SHALL NOT start the lookup of the list, which starts the object scan of the region; written after `get()` or `must()` it waits for the list as `find()` does.

#### Scenario: A name the bot has
- **WHEN** Jane Doe is in the region, the bot has her names, and a handler for `im:avatar` has the test `${nearby.avatars.find_quick(name, $ev.text)} is not null`
- **THEN** the test holds for the message `Jane Doe` as the event arrives

#### Scenario: A name the bot does not have
- **WHEN** the bot does not have Jane Doe's names and the same message arrives
- **THEN** the test does not hold at once, the grid is asked nothing, and the operator log has no line

#### Scenario: The list is still waited for
- **WHEN** a handler has the test `${groups.find_quick(name, "Builders")} is not null`, a message arrives before the grid has listed the avatar's groups, and the list comes a second later with `Builders` in it
- **THEN** the test holds once the list has come

#### Scenario: Nothing waited for
- **WHEN** a handler has the test `${nearby.avatars.quick().find_quick(name, $ev.text)} is null` and a message arrives after an arrival and before the simulator has listed the region's avatars
- **THEN** the test holds at once, and nothing is waited for

#### Scenario: A field that is not lazy
- **WHEN** a handler has the tests `${friends.find(uuid, $ev.sender.uuid)} is not null` and `${friends.find_quick(uuid, $ev.sender.uuid)} is not null`
- **THEN** the two hold for the same messages

#### Scenario: The objects nearby not looked up for
- **WHEN** a handler has the test `${nearby.objects.find_quick(name, "Radio box")} is null` and the list of the objects nearby has not been looked up in the region
- **THEN** the test holds at once, no object scan is started, and the operator log has no line of one

### Requirement: The bot's own avatar
`$me` SHALL be the bot's own avatar, of the type `Avatar`: its `uuid` the one the login gave, its `name` the name the bot logs in with, and its `display_name` lazy, as every avatar's is. It SHALL have `state` and `online` beside them (see "The state of the bot's own avatar" and "Whether the bot's own avatar is online"). A test, a pause key and an action SHALL read it as it is when the event arrives. It SHALL be absent until a login has succeeded, and SHALL stay known when a session ends.

#### Scenario: Who answers for the sender
- **WHEN** `mine` for `request:script` has the test `$ev.sender.person == $me` and the action `accept $ev`, and a script in an object the bot's own avatar owns asks for permission to trigger animations
- **THEN** the bot grants it, and the request of a script in Jane Doe's object is left waiting

#### Scenario: A field of the avatar
- **WHEN** a handler has the test `$ev.sender.uuid != $me.uuid`
- **THEN** `enable` succeeds

#### Scenario: A field of a later change
- **WHEN** a handler has the test `$me.state.seat.distance < 5`, a field `add-nearby-objects` built, and is enabled
- **THEN** `enable` succeeds

#### Scenario: A field an object does not have
- **WHEN** a handler has the test `$me.state.seat.description == x` and is enabled
- **THEN** `enable` is answered with an error naming `description` and `Object`

#### Scenario: Before the first login
- **WHEN** an event arrives before any login has succeeded and a handler for it has the test `$ev.sender != $me`
- **THEN** the test does not hold

## REMOVED Requirements

### Requirement: Writing the avatars nearby
**Reason**: It said that `$nearby` has the field `avatars` and no other, and its scenario "Objects are not built" pinned the refusal of `$nearby.objects`. "Writing the lists of what is nearby" takes its place, with every other rule and scenario of it kept for `$nearby.avatars` and given for `$nearby.objects` too.
**Migration**: None for a handler that is written: every value the requirement took is taken as before. A value with `$nearby.objects`, refused until now, is read.
