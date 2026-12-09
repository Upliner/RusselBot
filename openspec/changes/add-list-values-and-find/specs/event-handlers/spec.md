# Spec Delta

## ADDED Requirements

### Requirement: The count of a list the bot keeps
`count()` after `$friends`, `$groups` or `$nearby.avatars`, alone or after `quick()`, `get()` or `must()`, SHALL stand for how many elements the list holds as the bot knows it when the value is read: an `int`, wherever an `int` may stand. The list SHALL be read as on the right of `in`: waited for without a method and with `get()`, not with `quick()`, and with `must()` the event is turned away where it does not come. Where the bot does not know the list, the count SHALL be null.

#### Scenario: A crowd
- **WHEN** `busy` for `im:avatar` has the test `$nearby.avatars.count() >= 10` and the action `im $ev.sender "not now"`
- **THEN** the test holds for a message while ten other avatars are in the region, and not while nine are

#### Scenario: In a message
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender $nearby.avatars.count().into<string>() here` and three other avatars are in the region
- **THEN** the sender receives `3 here`

#### Scenario: Waited for
- **WHEN** a handler for `im:avatar` has the test `$groups.count() > 0`, a message arrives after a login and before the grid has listed the avatar's groups, and the list comes a second later with `Builders` in it
- **THEN** the test holds once the list has come, and the handler acts on the message

#### Scenario: As it is
- **WHEN** the test is `$groups.quick().count() >= 0` and the message arrives before the grid has listed the avatar's groups
- **THEN** the test does not hold at once, and nothing is waited for

#### Scenario: A list that does not come
- **WHEN** the test is `$groups.count() >= 0` and the grid does not list the avatar's groups within 5 seconds of the message
- **THEN** the test does not hold, and the operator log has the line of the failed lookup of `$groups`

#### Scenario: Must
- **WHEN** the test is `$groups.must().count() >= 0` and the list does not come within 5 seconds
- **THEN** the event is turned away, with a line in the operator log

#### Scenario: No friends
- **WHEN** the avatar has no friend and a handler for `im:avatar` has the test `$friends.count() == 0`
- **THEN** the test holds, as `$friends is empty` does

#### Scenario: In a pause key
- **WHEN** `handler busy pause key $nearby.avatars.count()` is run and `busy` is enabled
- **THEN** both succeed, and the key is an `int`

#### Scenario: A count is no list
- **WHEN** `handler tp filter add $ev.sender in $friends.count()` is run
- **THEN** the command is answered with an error saying that `count()` gives an `int`, and that the right of `in` is a list

### Requirement: Finding an element of a list
`find(FIELD, VALUE)` after a list of records SHALL stand for the first element whose field FIELD equals VALUE, as `==` compares the two, and for null where there is none. The lists the bot keeps are such lists, alone or after `quick()`, `get()` or `must()`, read as "The count of a list the bot keeps" says and in the order of `value-lists`, "The order of a kept list". An element whose field is absent SHALL NOT match. The result SHALL have the elements' type and stand wherever a value of it may.

#### Scenario: Someone named in a message
- **WHEN** `fetch` for `im:avatar` has the test `${nearby.avatars.find(name, $ev.text)} is not null` and the action `im ${nearby.avatars.find(name, $ev.text)} "you are wanted"`, Jane Doe is in the region, and John Roe sends the avatar the message `Jane Doe`
- **THEN** Jane Doe receives `you are wanted`

#### Scenario: Nobody of that name
- **WHEN** John Roe sends `fetch` the message `Nobody Here`
- **THEN** the test does not hold, and `${nearby.avatars.find(name, $ev.text)} is null` holds for that message

#### Scenario: A group by its name
- **WHEN** the avatar is in the group `Builders` and a handler for `im:avatar` has the action `im $ev.sender ${groups.find(name, "Builders").uuid.into<string>()}`
- **THEN** the sender receives the UUID of `Builders`

#### Scenario: Letter for letter
- **WHEN** John Roe sends `fetch` the message `jane doe`
- **THEN** the test does not hold, as `$ev.sender.name == "jane doe"` does not for a message of Jane Doe

#### Scenario: By UUID
- **WHEN** a handler for `im:avatar` has the test `${friends.find(uuid, $ev.sender.uuid)} is not null`
- **THEN** the test holds for a message of a friend and of no other, as `$ev.sender in $friends` does

#### Scenario: Compared with another value
- **WHEN** a handler for `im:avatar` has the test `${nearby.avatars.find(name, "Jane Doe")} == $ev.sender`
- **THEN** the test holds for a message of Jane Doe while she is in the region, and for none of John Roe

#### Scenario: A list the bot does not know
- **WHEN** a handler has the test `${groups.quick().find(name, "Builders")} is null` and a message arrives before the grid has listed the avatar's groups
- **THEN** the test holds at once, and nothing is waited for

#### Scenario: In a pause key
- **WHEN** `handler fetch pause key ${nearby.avatars.find(name, $ev.text)}` is run and `fetch` is enabled
- **THEN** both succeed, and the key is an `Avatar`, as `$ev.sender` is

### Requirement: The arguments of find()
FIELD SHALL be the name of one field of the list's elements, written out, between double quotes or without. VALUE SHALL be a word written out, read as the type of that field's value, or a `$` value whose type fits it. A VALUE that is a `$` value SHALL be read when the search is made, a lazy one as `get()` reads it, with its lookup made first as that of any value. Where VALUE is null, the search SHALL give null and SHALL wait for no list and for no name.

#### Scenario: A field in quotes
- **WHEN** a handler has the test `${groups.find("name", "Builders")} is not null`
- **THEN** the test is the one `${groups.find(name, "Builders")} is not null` gives

#### Scenario: A word read as the field's type
- **WHEN** a handler has the test `${friends.find(uuid, 11111111-2222-3333-4444-555555555555)} is not null` and is enabled
- **THEN** `enable` succeeds, and the test holds while the avatar of that UUID is a friend

#### Scenario: A value that is looked up first
- **WHEN** a handler for `im:avatar` has the test `${friends.find(display_name, $ev.sender.display_name)} is not null` and Jane Doe, whose display name the bot does not know, sends the avatar a message
- **THEN** the bot asks for her names before the search is made, as for `$ev.sender.display_name.get()`

#### Scenario: An absent value
- **WHEN** a handler for `request` has the test `${groups.find(name, $ev.text)} is null`, and a teleport offer without a text arrives before the grid has listed the avatar's groups
- **THEN** the test holds at once, and `$groups` is not waited for

#### Scenario: A value in an action
- **WHEN** a handler for `im:avatar` has the action `im ${nearby.avatars.find(display_name, $ev.sender.display_name)} "is that you?"` and fires
- **THEN** the sender's display name is looked up first where the bot does not have it, then the names of the avatars nearby, and the command is carried out with what the search gives

### Requirement: Names looked up for find()
Where FIELD is lazy, `find()` SHALL first have the bot look that field up for every element it does not have it for, as one lookup for the list (see `value-lists`, "The names of a kept list"), and SHALL search once that lookup is answered or has failed. Where it failed, the search SHALL be made with what the bot has, and the operator log SHALL have the line of a failed lookup. The lookup SHALL be made once for an event. A FIELD that is not lazy SHALL ask the grid nothing.

#### Scenario: Names that come
- **WHEN** Jane Doe is in the region and the bot does not have her names, John Roe sends `fetch` the message `Jane Doe`, and the grid answers with her names a second later
- **THEN** the test holds once the names have come, and Jane Doe receives `you are wanted`

#### Scenario: Names the bot has
- **WHEN** the bot has the names of every avatar in the region and John Roe sends `fetch` a message
- **THEN** the test is decided as the event arrives, and the grid is asked nothing

#### Scenario: Names that do not come
- **WHEN** the grid does not answer with Jane Doe's names within 5 seconds of the message `Jane Doe`
- **THEN** the search is made without them, the test does not hold, and the operator log has a line with `fetch`, the value as it was written and the time limit

#### Scenario: One name missing, another found
- **WHEN** Jane Doe and Sam Poe are in the region, the bot has Jane Doe's names, the grid does not answer for Sam Poe within 5 seconds, and the message is `Jane Doe`
- **THEN** the test holds once the lookup has failed, and Jane Doe receives `you are wanted`

#### Scenario: The avatar's groups
- **WHEN** a handler has the test `${groups.find(name, "Builders")} is not null` and the grid has listed the avatar's groups
- **THEN** the test is decided as the event arrives, and the grid is asked nothing

#### Scenario: A field that is not lazy
- **WHEN** a handler has the test `${friends.find(uuid, $ev.sender.uuid)} is not null` and the bot has the names of no friend
- **THEN** the test is decided as the event arrives, and the grid is asked nothing

#### Scenario: Two handlers, one lookup
- **WHEN** two handlers for `im:avatar` each have a test with `find(name, $ev.text)` after `$nearby.avatars` and a message arrives while the bot lacks a name
- **THEN** the grid is asked for the missing names once, and both tests are decided when they have come

### Requirement: Finding without a lookup
`find_quick(FIELD, VALUE)` SHALL stand for what `find(FIELD, VALUE)` stands for, with one difference: it SHALL NOT have the bot look a lazy FIELD up. It compares that field where the bot has it, and an element whose field the bot does not have does not match. It SHALL be written, typed and refused as `find()` is, and SHALL read the list and VALUE as `find()` does.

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

### Requirement: What find() may follow, and what may follow it
`find()` and `find_quick()` after anything but a list of records SHALL be refused by `enable`, naming the type: a list of texts or enums, a variable and a value that is no list among them. So SHALL a FIELD the elements have not, naming those they have, and a VALUE that does not fit the field. A FIELD that is a `$` value, a number of arguments other than two and a call without braces SHALL be refused when written. What follows SHALL be what follows a value of the elements' type.

#### Scenario: A list of texts
- **WHEN** a handler for `dialog` has the test `${ev.buttons.find(name, Yes)} is not null` and is enabled
- **THEN** `enable` is answered with an error naming `list<string>`, and saying that `find()` is for a list of records

#### Scenario: A variable
- **WHEN** `tp` has the parameter `trusted` of the type `set<Avatar>` and the test `${params.trusted.find(name, "Jane Doe")} is not null`, and `handler tp enable` is run
- **THEN** the command is answered with an error naming `set<Avatar>`, and saying that `find()` is for a list the bot keeps and `in` for a variable

#### Scenario: No list at all
- **WHEN** a handler for `im:avatar` has the test `${ev.sender.find(name, "Jane Doe")} is not null` and is enabled
- **THEN** `enable` is answered with an error naming `Avatar`

#### Scenario: No such field
- **WHEN** a handler has the test `${groups.find(title, Boss)} is not null` and is enabled
- **THEN** `enable` is answered with an error naming `title` and `Group`, and the fields `uuid` and `name`

#### Scenario: A value of another type
- **WHEN** a handler for `im:avatar` has the test `${friends.find(uuid, $ev.text)} is not null` and is enabled
- **THEN** `enable` is answered with an error naming `string` and `uuid`, and with `${friends.find(uuid, hello)}` with one naming `hello` and `uuid`

#### Scenario: A field that is a value
- **WHEN** `handler fetch filter add '${groups.find($ev.text, Builders)}' is not null` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that the field of `find()` is written out

#### Scenario: One argument
- **WHEN** `handler fetch filter add '${groups.find(name)}' is not null` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that `find()` takes a field and a value

#### Scenario: Without braces
- **WHEN** `handler fetch filter add '$groups.find(name,Builders)' is not null` is run with `rslbot ctl`
- **THEN** the command is answered with an error naming the value, and saying that a call with arguments is written in braces

#### Scenario: A field of the element found
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender ${friends.find(name, $ev.text).display_name.get()}` and is enabled
- **THEN** `enable` succeeds, and a firing looks the display name of the friend found up where the bot does not have it

#### Scenario: A field the element has not
- **WHEN** a handler has the test `${friends.find(name, "Jane Doe").title} == Boss` and is enabled
- **THEN** `enable` is answered with an error naming `title` and `Avatar`

#### Scenario: An element is no list
- **WHEN** `handler tp filter add $ev.sender in '${friends.find(name, "Jane Doe")}'` is run with `rslbot ctl`
- **THEN** the command is answered with an error saying that `find()` gives an element, and that the right of `in` is a list

#### Scenario: An element where a text is asked for
- **WHEN** a handler has the action `say ${friends.find(name, "Jane Doe")}` and is enabled
- **THEN** `enable` is answered with an error naming `Avatar` and `string`

## MODIFIED Requirements

### Requirement: Values in a command
In a filter test, a pause key and an action, an argument that is `$ev`, `$ev.` with a path of fields, `$params.` with a parameter's name, `$globals.` with a global variable's name, `$parent.params.` with a parameter's name, or `$me`, alone or with a path of fields, SHALL stand for that value. A field of a path that is lazy MAY be followed by a method (see "Methods of a lazy value"), and a value that is a `string`, a parameter, a global and a parameter of the handler depended on among them, by `lower()` (see "Text in lower case"), a list of values, a variable that is a list or a set among them, by `count()` (see "The count of a list"), and a value that is a `time` by `zone(ZONE)` and a field of the `localtime` it gives (see "A time in a zone"). A value MAY be followed by `into<T>()`, which gives it as a value of another type (see "Casting a value"), and MAY be written in braces, as `${ev.sender}` (see "A value in braces"). "A variable as a value" says what a parameter and a global stand for, "The parameters of the handler depended on" what `$parent.params.NAME` reads, and "Membership tests" where one that is a list or a set stands. On the right of `in` and `not in`, `$friends`, `$groups` and `$nearby.avatars` SHALL stand for the lists the bot keeps (see `value-lists`), alone or with a method, and `$friends.ready()`, `$groups.ready()` and `$nearby.avatars.ready()` SHALL stand for a `bool` wherever a value may stand (see "Methods of a list the bot keeps", "Whether a kept list is ready" and "Writing the avatars nearby"). A list the bot keeps MAY be followed by `count()`, `find(FIELD, VALUE)` and `find_quick(FIELD, VALUE)`, each of which gives a value (see "The count of a list the bot keeps", "Finding an element of a list" and "Finding without a lookup"). An argument that starts with `$` and a letter, or with `${`, and is none of these SHALL be an error. A value SHALL be put in as one argument, with its type, and SHALL NOT be read again as text: not split into arguments, and not read for a channel, an option or a name.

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

### Requirement: What count() may follow
`count()` after anything but a list of values SHALL be refused by `enable`, with an error that names the type and says that `count()` is for a list and a set: a text, a number, a record and a variable that is neither a list nor a set among them. Nothing SHALL follow `count()` but `into<T>()` (see "What may follow a cast"). After a list the bot keeps (`$friends`, `$groups` and `$nearby.avatars`) it stands as "The count of a list the bot keeps" says.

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
- **WHEN** `handler greet filter add $friends.count() > 10` is run and `greet` is enabled
- **THEN** both succeed

#### Scenario: A method that is none
- **WHEN** `handler greet filter add $ev.permissions.size() > 2` is run
- **THEN** the command is answered with an error that lists the methods, `count()` among them

#### Scenario: After count of a list the bot keeps
- **WHEN** `handler greet filter add $friends.count().name == x` is run and `greet` is enabled
- **THEN** `enable` is answered with an error saying that nothing follows `count()` but `into<T>()`

### Requirement: Arguments of a method
Between the brackets of a method in braces the arguments SHALL be separated by commas, and the spaces and tabs around each left out. An argument that starts with `$` SHALL be a value; any other a word written out, between double quotes or without, with `\"` and `\\` inside the quotes. A method SHALL be given as many arguments as it takes, each of the kind it asks for: `zone()` takes one, written out; `find()` and `find_quick()` take two, a field written out and a value that is written out or a `$` value (see "The arguments of find()"); and every other method none. Any other call SHALL be refused when the command is run.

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

### Requirement: A braced value as show gives it
`handler NAME show` SHALL give a value in the form that reads as the same value. A value with no call that needs braces SHALL be given without them, though it was written in them: the zone of a `zone()` without its quotes and without the blanks around it, and `into<T>()` as it was written. A value with a `find()` or a `find_quick()` SHALL be given in braces, with a comma and a space between the two arguments, FIELD without quotes, a VALUE that was written out between double quotes, with `\"` and `\\` inside them, and a VALUE that is a `$` value as that value is given.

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

### Requirement: Where a method may stand
`quick()`, `get()`, `must()` and `ready()` SHALL be written after a lazy field and nowhere else, in a filter test, a pause key and a command of an action alike; `lower()` stands where "Text in lower case" says, `count()` where "The count of a list" and "The count of a list the bot keeps" say, `find()` and `find_quick()` where "Finding an element of a list" says, and `into<T>()` where "Casting a value" says. A name before `()` that is none of these SHALL be refused when the test or the command is added, and a method after a field that is not lazy, and a field after `ready()`, by `enable`. The value of `quick()`, `get()` and `must()` SHALL have the type of the field's value.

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

### Requirement: Writing the avatars nearby
`$nearby.avatars` SHALL be written whole: `$nearby` alone, `$nearby` with another field, and a field after `avatars` SHALL be refused when the test or the command is added, with an error naming `$nearby.avatars`. Like every list the bot keeps it SHALL be no value by itself: it stands on the right of `in` and `not in` and on the left of `is empty` and `is not empty`, `is null` does not ask it, and no pause key and no command takes it. `count()`, `find()` and `find_quick()` after it give values, which stand where values do.

#### Scenario: Nearby alone
- **WHEN** `handler here filter add $ev.sender in $nearby` is run
- **THEN** the command is answered with an error naming `$nearby.avatars`

#### Scenario: Objects are not built
- **WHEN** `handler here filter add $ev.sender in $nearby.objects` is run
- **THEN** the command is answered with an error saying that `$nearby` has the field `avatars` and no other

#### Scenario: No field of the list
- **WHEN** `handler here filter add $ev.sender.name in $nearby.avatars.name` is run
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
- **THEN** the command is answered with an error naming `$nearby.avatars`
