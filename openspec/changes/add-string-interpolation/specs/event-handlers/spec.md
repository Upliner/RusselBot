## ADDED Requirements

### Requirement: A template
`$"TEXT"` SHALL stand for TEXT with the values written in it put in: a `string`. In TEXT `${`, a value without its `$`, and `}` SHALL be a value, read when the template is; everything else SHALL be text as it is written, a `$` with no `{` after it too. A template SHALL stand wherever a value that is a `string` may, SHALL be one argument, and SHALL NOT be read again as text. A text between double quotes without the `$` in front SHALL stay text.

#### Scenario: A greeting
- **WHEN** `greet` for `im:avatar` has the action `im $ev.sender $"Hello, ${ev.sender.name}!"` and Jane Doe sends the avatar `hi`
- **THEN** Jane Doe receives the one message `Hello, Jane Doe!`

#### Scenario: Without the dollar
- **WHEN** `greet` has the action `im $ev.sender "Hello, ${ev.sender.name}!"` and Jane Doe sends the avatar `hi`
- **THEN** Jane Doe receives `Hello, ${ev.sender.name}!`, as before

#### Scenario: Blanks are kept
- **WHEN** a handler for `im:avatar` has the action `say $"a   b: ${ev.text}"` and the message is `hi`
- **THEN** the avatar says `a   b: hi`, with the three blanks

#### Scenario: A dollar that starts no value
- **WHEN** a handler has the parameter `n` of the type `int` with the value `5` and the action `say $"costs $${params.n}, or L$5 for you"`
- **THEN** the avatar says `costs $5, or L$5 for you`

#### Scenario: Among other words
- **WHEN** `greet` has the action `im $ev.sender $"Hi, ${ev.sender.name}." how are you` and Jane Doe sends the avatar a message
- **THEN** Jane Doe receives `Hi, Jane Doe. how are you`

#### Scenario: In a test
- **WHEN** a handler for `im:avatar` has the test `$ev.text == $"hello ${me.name}"` and the bot's avatar is Russel Bot
- **THEN** the test holds for the message `hello Russel Bot`, and for no other

#### Scenario: In braces
- **WHEN** `greet` has the action `im ${ev.sender} ${"Hello, ${ev.sender.name}!"}` and Jane Doe sends the avatar `hi`
- **THEN** Jane Doe receives `Hello, Jane Doe!`

#### Scenario: In a pause key
- **WHEN** `handler greet pause key $"${ev.sender.uuid}/${ev.text}"` is run and `greet`, which is for `im:avatar`, is enabled
- **THEN** both succeed, and the key is a `string`

#### Scenario: Written into a variable
- **WHEN** `note` for `im:avatar` has the parameter `last` of the type `string` and the action `handler this param last set $"${ev.sender.name}: ${ev.text}"`, and Jane Doe sends the avatar `hi`
- **THEN** `last` holds `Jane Doe: hi`

#### Scenario: The argument of a lookup
- **WHEN** a handler for `im:avatar` has the action `im ${grid.avatars.by_name($"${ev.text} Resident")} hello` and John Roe sends it `jane`
- **THEN** the avatar named `jane Resident` is looked up, and receives `hello`

#### Scenario: Not read again
- **WHEN** a handler for `im:avatar` has the action `say $"${ev.text}"` and the message is `${me.name} --type busy`
- **THEN** the avatar says `${me.name} --type busy`

### Requirement: The values of a template
A value of a template SHALL be a `string`, or of a type `into<string>()` casts, put in as that cast gives it. A lazy value SHALL be read as `get()` reads it where no method is written after it. Where a value is null the template SHALL be null. `enable` SHALL refuse a template with a value of another type, naming the type and saying that a template takes text, and one with a value the handler's event does not have.

#### Scenario: A number
- **WHEN** a handler has the parameter `n` of the type `int` with the value `-3` and the action `say $"n is ${params.n}"`
- **THEN** the avatar says `n is -3`, as with `${params.n.into<string>()}`

#### Scenario: A UUID
- **WHEN** a handler for `im:avatar` has the action `say $"from ${ev.sender.uuid}"`
- **THEN** the avatar says `from ` and the sender's UUID in its 36 characters

#### Scenario: A count
- **WHEN** a handler has the action `say $"${friends.count()} friends"` and the avatar has 12 friends
- **THEN** the avatar says `12 friends`

#### Scenario: A record
- **WHEN** a handler for `im:avatar` has the action `say $"Hello, ${ev.sender}"` and is enabled
- **THEN** `enable` is answered with an error naming `Avatar`, and saying that a template takes text, as `${ev.sender.name}`

#### Scenario: A bool
- **WHEN** a handler has the action `say $"ready: ${friends.ready()}"` and is enabled
- **THEN** `enable` is answered with an error naming `bool`

#### Scenario: A lazy value
- **WHEN** `greet` has the action `im $ev.sender $"Hello, ${ev.sender.display_name}!"`, and an avatar whose display name the bot does not know sends a message that the grid answers with `JD` a second later
- **THEN** the avatar receives `Hello, JD!`, a second or more after its message

#### Scenario: A lookup that fails
- **WHEN** `greet` has that action and the lookup of the display name fails
- **THEN** no instant message goes out, and the operator log names `greet` and the template

#### Scenario: A value read as it is
- **WHEN** `greet` has the action `im $ev.sender $"Hello, ${ev.sender.display_name.quick()}!"` and an avatar whose display name the bot does not know sends a message
- **THEN** no lookup is waited for, and no instant message goes out

#### Scenario: Null in a test
- **WHEN** a handler for `request` has the test `$"offer: ${ev.text}" is null` and a teleport offer without a text arrives
- **THEN** the test holds

#### Scenario: A value the event does not have
- **WHEN** a handler for `im:avatar` has the action `say $"paid ${ev.amount}"` and is enabled
- **THEN** `enable` is answered with an error naming `amount`

### Requirement: Writing a template
A written template SHALL go on to the double quote that closes it, with `\"` and `\\` inside as in any part between double quotes, and `\$` SHALL stand for a `$` that starts no value. A `${` without its `}`, braces that hold no value, a template in a value of a template, a template that is not closed and anything after the closing quote SHALL be refused when the command is run, with an error naming the template.

#### Scenario: A quote inside
- **WHEN** a handler for `im:avatar` has the action `say $"she said \"${ev.text}\" and left"` and the message is `hi`
- **THEN** the avatar says `she said "hi" and left`

#### Scenario: A dollar and a brace as text
- **WHEN** a handler has the action `say $"write \${ev.text} for the text"`
- **THEN** the avatar says `write ${ev.text} for the text`

#### Scenario: A quoted argument in a value
- **WHEN** a handler has the action `im $ev.sender $"Her UUID is ${grid.avatars.by_name(\"Jane Doe\").uuid}"`
- **THEN** a firing looks Jane Doe up, and the sender receives `Her UUID is ` and her UUID

#### Scenario: A line end inside
- **WHEN** a startup script has `handler greet action im $ev.sender $"Hello, ${ev.sender.name}.` on one line and `I am a bot."` on the next
- **THEN** the action has one command, and Jane Doe receives the two sentences with a line end between them

#### Scenario: Braces that are not closed
- **WHEN** `handler greet action say $"Hello, ${ev.sender.name"` is run
- **THEN** the command is answered with an error naming the template, saying that the braces of a value are closed with `}` and that `\$` writes a `$` as text, and `greet` has no new command

#### Scenario: Braces around no value
- **WHEN** `handler greet action say $"costs ${5}"` is run
- **THEN** the command is answered with an error naming `${5}`, and saying what a value is

#### Scenario: Something after the quote
- **WHEN** `handler greet action say $"Hello".lower()` or `handler greet action say ${"Hello".lower()}` is run
- **THEN** each is answered with an error saying that nothing follows a template

#### Scenario: A template in a template
- **WHEN** `handler greet action say $"to ${grid.avatars.by_name($\"${ev.text} Resident\").name}"` is run
- **THEN** the command is answered with an error saying that a value of a template holds no template

#### Scenario: Not closed
- **WHEN** `rslbot ctl` is given the argument `$"Hello` as the text of `handler greet action say`
- **THEN** the command is answered with an error saying that a template is closed with a double quote

### Requirement: A template kept in a variable
`$$params.NAME`, `$$globals.NAME` and `$$parent.params.NAME` SHALL each stand for the template whose TEXT is the text the variable holds when the value is read: read, typed and standing as a written template is. In braces it is `${$params.NAME}`. The variable SHALL be a `string`, which `enable` checks. Anything else after `$$`, a path after the name, and `$${` SHALL be refused when the command is run. Where the variable has no value the template SHALL be null.

#### Scenario: A message kept in a parameter
- **WHEN** `greet` for `im:avatar` has the parameter `message_template` of the type `string` with the value `Hello, ${ev.sender.name}!` and the action `im $ev.sender $$params.message_template`, and Jane Doe sends the avatar `hi`
- **THEN** Jane Doe receives `Hello, Jane Doe!`

#### Scenario: With one dollar
- **WHEN** `greet` has the action `im $ev.sender $params.message_template` instead
- **THEN** Jane Doe receives `Hello, ${ev.sender.name}!`, the text as the parameter holds it

#### Scenario: The text as it is set
- **WHEN** `handler greet param message_template set "Hello, ${ev.sender.name}!"` is run
- **THEN** the parameter holds `Hello, ${ev.sender.name}!`: a part between double quotes is text

#### Scenario: Changed between two messages
- **WHEN** the operator sets `message_template` to `Bye, ${ev.sender.name}.` after Jane Doe's first message
- **THEN** her second message is answered with `Bye, Jane Doe.`, and the action is as it was

#### Scenario: A global, and a parameter of the handler depended on
- **WHEN** a handler has the action `say $$globals.motd` and another, which depends on `greet`, the action `say $$parent.params.message_template`
- **THEN** each says its variable's text with the values put in

#### Scenario: In braces
- **WHEN** `greet` has the action `im ${ev.sender} ${$params.message_template}`
- **THEN** Jane Doe receives `Hello, Jane Doe!`

#### Scenario: A text without values
- **WHEN** `message_template` is `back in an hour`
- **THEN** Jane Doe receives `back in an hour`

#### Scenario: The text of an event
- **WHEN** `handler greet action im $ev.sender $$ev.text` or `handler greet action say $$me.name` is run
- **THEN** each is answered with an error saying that a kept template is a parameter or a global, written `$$params.NAME`, `$$globals.NAME` or `$$parent.params.NAME`

#### Scenario: A path after the name
- **WHEN** `handler greet action say $$params.message_template.lower()` is run
- **THEN** the command is answered with an error saying that nothing follows a template

#### Scenario: The second dollar before a brace
- **WHEN** `handler greet action say $${params.message_template}` is run
- **THEN** the command is answered with an error naming `${$params.message_template}` as the form in braces

#### Scenario: Not a text
- **WHEN** a handler has the parameter `n` of the type `int` and the action `say $$params.n`, or the parameter `names` of the type `set<string>` and the action `say $$params.names`, and is enabled
- **THEN** `enable` is answered with an error naming the type and `string`

#### Scenario: No value
- **WHEN** `message_template` has no value and Jane Doe sends the avatar a message
- **THEN** no instant message goes out, and the operator log names `greet` and `$$params.message_template`

### Requirement: A kept template that does not read
`enable` SHALL read the text the variable of a kept template holds then, and SHALL refuse the handler where a written template of that text would be refused. Where the text does not read so when the value is read later, the template SHALL be null, and the operator log SHALL have a line naming the handler, the variable and what is wrong; the handler SHALL stay enabled. A value of a kept template SHALL hold no template, and what a value puts in SHALL NOT be read as a template.

#### Scenario: Refused by enable
- **WHEN** `message_template` is `Hello, ${ev.sender}` and `handler greet enable` is run
- **THEN** the command is answered with an error naming `$$params.message_template` and `Avatar`, and `greet` stays disabled

#### Scenario: Changed to a text that does not read
- **WHEN** `greet` is enabled, the operator sets `message_template` to `Hello, ${ev.sendr.name}`, and Jane Doe sends the avatar a message
- **THEN** no instant message goes out, the operator log names `greet`, `$$params.message_template` and `sendr`, and `greet` stays enabled

#### Scenario: Braces that are not closed
- **WHEN** the operator sets `message_template` to `Hello, ${ev.sender.name` while `greet` is enabled, and a message arrives
- **THEN** no instant message goes out, and the operator log says that the braces of a value are closed with `}`

#### Scenario: Put right again
- **WHEN** the operator then sets `message_template` to `Hello, ${ev.sender.name}!`
- **THEN** the next message is answered with `Hello, Jane Doe!`

#### Scenario: A template that reads itself
- **WHEN** `message_template` is `again: ${$params.message_template}` and `handler greet enable` is run
- **THEN** the command is answered with an error saying that a value of a template holds no template

#### Scenario: A dollar as text
- **WHEN** `handler greet param message_template set "costs \${5}"` is run and a message arrives
- **THEN** the sender receives `costs ${5}`

#### Scenario: A value that is looked up
- **WHEN** `message_template` is `Hello, ${ev.sender.display_name}!` and an avatar whose display name the bot does not know sends a message
- **THEN** the bot asks for the name first, as for a written template

#### Scenario: What somebody wrote
- **WHEN** `message_template` is `You wrote: ${ev.text}`, `greet` has the parameter `secret`, and Jane Doe sends the avatar `${params.secret}`
- **THEN** Jane Doe receives `You wrote: ${params.secret}`

## MODIFIED Requirements

### Requirement: Values in a command
In a filter test, a pause key and an action, an argument that is `$ev`, `$ev.` with a path of fields, `$params.` with a parameter's name, `$globals.` with a global variable's name, `$parent.params.` with a parameter's name, or `$me`, alone or with a path of fields, SHALL stand for that value. A field of a path that is lazy MAY be followed by a method (see "Methods of a lazy value"), and a value that is a `string`, a parameter, a global and a parameter of the handler depended on among them, by `lower()` (see "Text in lower case"), a list of values, a variable that is a list or a set among them, by `count()` (see "The count of a list"), and a value that is a `time` by `zone(ZONE)` and a field of the `localtime` it gives (see "A time in a zone"). A value MAY be followed by `into<T>()`, which gives it as a value of another type (see "Casting a value"), and MAY be written in braces, as `${ev.sender}` (see "A value in braces"). "A variable as a value" says what a parameter and a global stand for, "The parameters of the handler depended on" what `$parent.params.NAME` reads, and "Membership tests" where one that is a list or a set stands. On the right of `in` and `not in`, `$friends`, `$groups`, `$nearby.avatars` and `$nearby.objects` SHALL stand for the lists the bot keeps (see `value-lists`), alone or with a method, the last also with a `scan()` (see "The objects within a distance, as written"), and `ready()` after each SHALL stand for a `bool` wherever a value may stand (see "Methods of a list the bot keeps", "Whether a kept list is ready" and "Writing the lists of what is nearby"). A list the bot keeps MAY be followed by `count()`, `find(FIELD, VALUE)` and `find_quick(FIELD, VALUE)`, each of which gives a value (see "The count of a list the bot keeps", "Finding an element of a list" and "Finding without a lookup"). `$grid.avatars` and `$grid.groups` with `by_name()`, `by_uuid()` or `lookup()` SHALL stand for an avatar and for a group the bot looks up (see "The avatars of the grid", "The groups of the grid" and "Writing the collections of the grid"), and `$nearby.objects` with one of the three, after a `scan()` or without, for an object the bot looks up (see "The objects nearby, looked up"). An argument that starts with `$"` SHALL be a template, a text with values put in (see "A template"), and one that starts with `$$` and a letter the template a variable holds (see "A template kept in a variable"). An argument that starts with `$` and a letter, with `${`, with `$"` or with `$$` and a letter or a `{`, and is none of these SHALL be an error. A value SHALL be put in as one argument, with its type, and SHALL NOT be read again as text: not split into arguments, and not read for a channel, an option or a name.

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

#### Scenario: A template as an argument
- **WHEN** `handler greet action im $ev.sender $"Hello, ${ev.sender.name}!"` is run and `greet`, which is for `im:avatar`, is enabled
- **THEN** both succeed

#### Scenario: A kept template as an argument
- **WHEN** `greet` has the parameter `message_template` of the type `string` with the value `Hello, ${ev.sender.name}!`, and `handler greet action im $ev.sender $$params.message_template` and `handler greet enable` are run
- **THEN** both succeed

#### Scenario: Two dollars and no letter
- **WHEN** `handler greet action say that is $$5 or $$` is run
- **THEN** the command succeeds, and the avatar says `that is $$5 or $$` when the handler fires

### Requirement: A braced value as show gives it
`handler NAME show` SHALL give a value in the form that reads as the same value. A value with no call that needs braces SHALL be given without them, though it was written in them: the zone of a `zone()` without its quotes and without the blanks around it, and `into<T>()` as it was written. A value with a `find()` or a `find_quick()` SHALL be given in braces, with a comma and a space between the two arguments, FIELD without quotes, a VALUE that was written out between double quotes, with `\"` and `\\` inside them, and a VALUE that is a `$` value as that value is given. A value with a `by_name()`, a `by_uuid()` or a `lookup()` SHALL be given in braces, with its argument as the VALUE of a `find()` is given, and with the `scan()` before it as written below. A value with a `scan()` that has a distance SHALL be given in braces, a distance that was written out without quotes; a `scan()` without one is given as it was written. A template SHALL be given as `$"TEXT"`, though it was written in braces: with `\"` and `\\` for a double quote and a backslash of its text, `\$` for a `$` of its text that stands before a `{`, and each value in braces as that value is given. A kept template SHALL be given as `$$` and its variable.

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

#### Scenario: A template
- **WHEN** a startup script has the line `handler greet action im $ev.sender ${"Hello, ${ ev.sender.name }! \${x} \"hi\""}` and `handler greet show` is run
- **THEN** the action is shown as `im $ev.sender $"Hello, ${ev.sender.name}! \${x} \"hi\""`

#### Scenario: A value with a quoted argument in a template
- **WHEN** `greet` has the action `say $"to ${grid.avatars.by_name(\"Jane Doe\").uuid}"` and `handler greet show` is run
- **THEN** the action is shown as it was written

#### Scenario: A kept template
- **WHEN** `greet` has the action `im $ev.sender ${$params.message_template}` and `handler greet show` is run
- **THEN** the action is shown as `im $ev.sender $$params.message_template`
