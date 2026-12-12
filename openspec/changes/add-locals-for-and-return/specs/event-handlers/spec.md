# Spec Delta

## MODIFIED Requirements

### Requirement: Commands an action may use
An action SHALL use only `im` (see `message-send`); `say`, `shout` and `whisper` (see "Chat in an action"); `group chat` (see "Group chat in an action"); `accept` and `decline` with a request (see "Answering a request"); `pay` (see "Pay in an action"); `dialog answer` and `dialog ignore` with a dialog (see "Answering a dialog"); `tp`, `sit`, `stand` and `home` (see "Movement in an action"); `tplm`, `requesttp` and `sendtp` (see "Teleports with others in an action"); `touch` (see "Touch in an action"); `addfriend` and `group invite` (see "Offers in an action"); `attach`, `wear`, `detach`, `anim` and `sound` (see "The inventory in an action"); `ding` (see "Ding in an action"); `sleep` (see "Sleep in an action"); every form of `handler` that changes a handler, on any handler, by its name or as `this` or `parent` (see "This and parent in an action", "Writing a variable in an action" and "Changing handlers in an action"), a block among them (see `handler-bodies`); `global NAME` with `set`, `add`, `remove` or `clear`; if blocks (see `if-blocks`); for blocks (see `for-blocks`); `local` (see `local-variables`); `return` (see `return-command`); and calls of subs (see `subroutines`). Any other command, `sub` among them, any other form of `group` or of `dialog`, `handler list`, the forms `show` and `param` of `handler` with nothing after `param`, `param PARAM show`, and any other form of `global` SHALL be answered with an error when the action is set. A handler for a `sent` event whose action uses `im`, `say`, `shout`, `whisper` or `group chat` SHALL be refused by `enable`, since what it sent would fire it, or another handler for a `sent` event, again. A handler for a `money` event other than `money:received`, the family `money` among them, whose action uses `pay` SHALL be refused by `enable`, since its payment would fire it, or another such handler, again. A handler for a `dialog_closed` event whose action uses `dialog answer` or `dialog ignore` SHALL be refused by `enable`, since the dialog it tells of is closed. A handler for a `moved` event, the family `moved` among them, whose action uses `tp`, `tplm`, `requesttp`, `sit`, `stand` or `home` SHALL be refused by `enable`, since its movement would fire it, or another handler for a `moved` event, again. An action SHALL use a command where a branch of one of its if blocks or the body of one of its for blocks holds it, and where a sub it calls holds it, directly or through the subs that one calls, whether or not a firing comes to it.

#### Scenario: Not for an action
- **WHEN** `handler greet action shutdown` is run
- **THEN** the command is answered with an error naming `shutdown` and the commands an action may use

#### Scenario: Another family
- **WHEN** `handler greet action handler other pause reset` is run
- **THEN** the action is accepted, and a firing of `greet` forgets the pauses of `other`

#### Scenario: A form that only answers
- **WHEN** `handler greet action handler other show` or `handler greet action handler list` is run
- **THEN** the command is answered with an error naming the form and saying that an action changes handlers and does not show them

#### Scenario: Its own family
- **WHEN** `handler greet:seen action handler greet pause start $ev.to` is run
- **THEN** the action is accepted

#### Scenario: A message for every message
- **WHEN** the handler `echo` is for `sent:im`, has the action `im $ev.to again`, and `handler echo enable` is run
- **THEN** the command is answered with an error saying that a handler for `sent` sends no instant message

#### Scenario: Answer and message
- **WHEN** the startup script has `handler tp action "` followed by the lines `accept $ev`, `try im $ev.sender coming` and `"`
- **THEN** the action has two commands, the second marked with `try`

#### Scenario: A line for every line
- **WHEN** the handler `echo` is for `sent:chat`, has the action `say again`, and `handler echo enable` is run
- **THEN** the command is answered with an error saying that a handler for `sent` says nothing

#### Scenario: From one sent event to the other
- **WHEN** the handler `relay` is for `sent:im`, has the action `say $ev.text`, and `handler relay enable` is run
- **THEN** the command is answered with an error saying that a handler for `sent` says nothing

#### Scenario: Another form of group
- **WHEN** `handler club action group leave $ev.group` is run
- **THEN** the command is answered with an error naming `group leave` and the commands an action may use

#### Scenario: A line in a group for every line
- **WHEN** the handler `echo` is for `sent:group`, has the action `group chat $ev.to again`, and `handler echo enable` is run
- **THEN** the command is answered with an error saying that a handler for `sent` says nothing

#### Scenario: A payment for every payment
- **WHEN** the handler `echo` is for `money:paid`, has the action `pay 1 avatar $ev.party.Avatar`, and `handler echo enable` is run
- **THEN** the command is answered with an error saying that only a handler for `money:received` pays among the handlers for `money`

#### Scenario: The family of money
- **WHEN** the handler `all` is for `money`, has the filter test `$ev.kind == received` and the action `pay $ev.amount avatar $ev.party.Avatar`, and `handler all enable` is run
- **THEN** the command is answered with the same error, and the same handler made for `money:received` is enabled

#### Scenario: Prices are not for an action
- **WHEN** `handler tips action prices $ev.object` is run
- **THEN** the command is answered with an error naming `prices` and the commands an action may use

#### Scenario: Listing is not for an action
- **WHEN** `handler menus action dialog list` is run
- **THEN** the command is answered with an error naming `dialog list` and the commands an action may use

#### Scenario: A closed dialog
- **WHEN** the handler `again` is for `dialog_closed`, has the action `dialog answer $ev.dialog Yes`, and `handler again enable` is run
- **THEN** the command is answered with an error saying that a handler for `dialog_closed` answers no dialog

#### Scenario: Other commands that move
- **WHEN** `handler greet action persist` or `handler greet action group join 01234567-9abc-defe-dcba-987654321000` is run
- **THEN** the command is answered with an error naming the command and the commands an action may use

#### Scenario: Commands that only answer
- **WHEN** `handler greet action inventory`, `handler greet action scan` or `handler greet action status` is run
- **THEN** the command is answered with an error naming the command and the commands an action may use

#### Scenario: Lists are not for an action
- **WHEN** `handler greet action list trusted add $ev.sender` is run
- **THEN** the command is answered with an error naming `list` and the commands an action may use

#### Scenario: A ding is for an action
- **WHEN** `handler greet action ding message-new-instant.ogg local web` is run
- **THEN** the action is accepted, and `handler greet show` gives it back as written

#### Scenario: A sleep is for an action
- **WHEN** `handler greet action sleep 3s` is run
- **THEN** the action is accepted, and `handler greet show` gives it back as written

#### Scenario: A movement for every movement
- **WHEN** the handler `back` is for `moved:tp`, has the action `home`, and `handler back enable` is run
- **THEN** the command is answered with an error saying that a handler for `moved` does not move the avatar, and so is a handler for `moved` whose action is `stand`

#### Scenario: A message for a movement
- **WHEN** the handler `watch` is for `moved`, has the action `im "Rig Owner" moved`, and `handler watch enable` is run
- **THEN** `enable` succeeds

#### Scenario: A movement for a change of the placement
- **WHEN** the handler `keep` is for `placement`, has the test `$ev.mode == manual` and the action `home`, and `handler keep enable` is run
- **THEN** `enable` succeeds

#### Scenario: The handler by another word
- **WHEN** `handler greet:seen action handler parent pause start $ev.to` is run
- **THEN** the action is accepted, as with `greet` written in the place of `parent`

#### Scenario: The globals listed by an action
- **WHEN** `handler greet action global` is run
- **THEN** the command is answered with an error naming the forms of `global` an action may use

#### Scenario: An if block in an action
- **WHEN** `handler greet action` is run with one argument of the lines `if $ev.text == hello`, `im $ev.sender hi` and `end if`
- **THEN** the action is accepted, and `handler greet show` gives the block

#### Scenario: A sub is not defined by an action
- **WHEN** `handler greet action` is run with one argument whose first line is `sub inner`
- **THEN** the command is answered with an error naming `sub` and the commands an action may use

#### Scenario: A message in a branch for every message
- **WHEN** the handler `echo` is for `sent:im`, its action is an if block whose `else` branch holds `im $ev.to again`, and `handler echo enable` is run
- **THEN** the command is answered with an error saying that a handler for `sent` sends no instant message, though no firing might come to that branch

#### Scenario: A movement through a sub
- **WHEN** the handler `back` is for `moved:tp`, has the action `call goto "128 128 25" Club`, and the sub `goto` has the command `tp $params.spot $params.region`
- **THEN** `handler back enable` is answered with an error saying that a handler for `moved` does not move the avatar, naming `goto`

#### Scenario: A loop, a local and a return in an action
- **WHEN** `handler greet action` is run with one argument of the lines `local n type int`, `local n set 0`, `for av in $nearby.avatars`, `local n add 1`, `end for`, `if $locals.n == 0`, `return`, `end if` and `say $"${locals.n} here"`
- **THEN** the action is accepted, and `handler greet show` gives the blocks

#### Scenario: A message in a loop for every message
- **WHEN** the handler `echo` is for `sent:im` and its action is a for block over `$friends` that holds `im $locals.av again`, and `handler echo enable` is run
- **THEN** the command is answered with an error saying that a handler for `sent` sends no instant message

### Requirement: Values in a command
In a filter test, a pause key and an action, an argument that is `$ev`, `$ev.` with a path of fields, `$params.` with a parameter's name, `$globals.` with a global variable's name, `$parent.params.` with a parameter's name, `$locals.` with the name of a local in scope (see `local-variables`), or `$me`, alone or with a path of fields, SHALL stand for that value. A field of a path that is lazy MAY be followed by a method (see "Methods of a lazy value"), and a value that is a `string`, a parameter, a global and a parameter of the handler depended on among them, by `lower()` (see "Text in lower case"), a list of values, a variable that is a list or a set among them, by `count()` (see "The count of a list"), and a value that is a `time` by `zone(ZONE)` and a field of the `localtime` it gives (see "A time in a zone"). A value MAY be followed by `into<T>()`, which gives it as a value of another type (see "Casting a value"), and MAY be written in braces, as `${ev.sender}` (see "A value in braces"). "A variable as a value" says what a parameter, a global and a local stand for, "The parameters of the handler depended on" what `$parent.params.NAME` reads, and "Membership tests" where one that is a list or a set stands. On the right of `in` and `not in`, `$friends`, `$groups`, `$nearby.avatars` and `$nearby.objects` SHALL stand for the lists the bot keeps (see `value-lists`), alone or with a method, the last also with a `scan()` (see "The objects within a distance, as written"), and `ready()` after each SHALL stand for a `bool` wherever a value may stand (see "Methods of a list the bot keeps", "Whether a kept list is ready" and "Writing the lists of what is nearby"). A list the bot keeps MAY be followed by `count()`, `find(FIELD, VALUE)` and `find_quick(FIELD, VALUE)`, each of which gives a value (see "The count of a list the bot keeps", "Finding an element of a list" and "Finding without a lookup"). `$grid.avatars` and `$grid.groups` with `by_name()`, `by_uuid()` or `lookup()` SHALL stand for an avatar and for a group the bot looks up (see "The avatars of the grid", "The groups of the grid" and "Writing the collections of the grid"), and `$nearby.objects` with one of the three, after a `scan()` or without, for an object the bot looks up (see "The objects nearby, looked up"). An argument that starts with `$"` SHALL be a template, a text with values put in (see "A template"), and one that starts with `$$` and a letter the template a variable holds (see "A template kept in a variable"). An argument that starts with `$` and a letter, with `${`, with `$"` or with `$$` and a letter or a `{`, and is none of these SHALL be an error. A value SHALL be put in as one argument, with its type, and SHALL NOT be read again as text: not split into arguments, and not read for a channel, an option or a name.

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

#### Scenario: A local in a filter
- **WHEN** `handler greet filter add $locals.n > 1` is run
- **THEN** the command is answered with an error naming `$locals.n` and saying that a filter reads no local

### Requirement: A variable as a value
`$params.NAME`, `$globals.NAME`, `$parent.params.NAME` and `$locals.NAME` SHALL stand for the value of a variable that is neither a list nor a set, with the variable's type, wherever a value of that type may stand. Nothing SHALL follow the name but `lower()` after a `string`, `count()` after a list or a set, `into<T>()` after a variable that is neither a list nor a set, and a field after an `Avatar`, an `Object` or a `Group` (see "An avatar, an object or a group kept in a variable, with a field"), with what may follow each. A variable that is a list or a set SHALL be no value for a command or a pause key, and `enable` SHALL refuse it there; its count is one (see "The count of a list").

#### Scenario: A number two handlers share
- **WHEN** the global `floor` of the type `amount` is L$100, and `thanks` and `big` for `money:received` each have a test on `$ev.amount` against `$globals.floor`
- **THEN** both read L$100, and both read L$500 for the next payment after `global floor set 500`

#### Scenario: An enum
- **WHEN** `scripts` for `request:script` has the parameter `wanted` of the type `RequestKind` with the value `anim` and the test `$ev.kind == $params.wanted`
- **THEN** the test holds for a request to trigger animations and not for one to take controls

#### Scenario: A field after a variable
- **WHEN** `club` has the parameter `spot` of the type `Vector`, and `handler club filter add $params.spot.x > 100` is run
- **THEN** the command is answered with an error saying that nothing follows a parameter or a global but `lower()`, `count()`, `into<T>()`, and a field after an `Avatar`, an `Object` or a `Group`

#### Scenario: A field after an avatar
- **WHEN** `relay` has the parameter `boss` of the type `Avatar` and `handler relay filter add $params.boss.name == "Jane Doe"` is run
- **THEN** the test is added

#### Scenario: A set where a value is asked for
- **WHEN** `tp` has the parameter `trusted` of the type `set<Avatar>` and the action `im $params.trusted hello`, and `handler tp enable` is run
- **THEN** the command is answered with an error naming `set<Avatar>` and `Avatar`

#### Scenario: A set by its count
- **WHEN** `tp` has the parameter `trusted` of the type `set<Avatar>` and the pause key `$params.trusted.count()`, and `handler tp enable` is run
- **THEN** the command succeeds, where the set itself as the key is refused

#### Scenario: A variable cast
- **WHEN** `club` has the parameter `floor` of the type `int` with the value `25` and the test `$me.state.position.z > $params.floor.into<float>()`, and `handler club enable` is run
- **THEN** the command succeeds

#### Scenario: A local as a value
- **WHEN** `greet` for `im:avatar` has the action `local who type Avatar`, `local who set $ev.sender` and `im $locals.who hello`, and Jane Doe sends a message
- **THEN** Jane Doe receives `hello`

### Requirement: Answering a request
`accept VALUE` and `decline VALUE` in an action SHALL accept or decline the request VALUE stands for, as the `accept` and `decline` commands of `permission-requests` do for the request of that number, with what "Whose commands an action's are" says. VALUE SHALL be a value of the type `Request` (see `bot-events`, "The request as a value"). A written word in its place, and a kind, SHALL be answered with an error when the action is set; further arguments of `accept` SHALL be the kinds to grant (see "Granting part of a request"), and `decline` SHALL take none.

#### Scenario: Offers of friends
- **WHEN** the handler `tp` is for `request:tp`, has the test `$ev.sender in $friends` and the action `accept $ev`, and Jane Doe, a friend, offers the avatar a teleport
- **THEN** the avatar is teleported to Jane Doe, and an offer of John Roe, who is no friend, waits

#### Scenario: Declined
- **WHEN** the handler `nofriends` is for `request:friend` with the action `decline $ev`, and John Roe offers the avatar friendship
- **THEN** John Roe's viewer is told that the offer was declined, and `perms waiting` does not list it

#### Scenario: Every sort with one handler
- **WHEN** the handler `all` is for `request`, has the test `$ev.sender.person in $params.trusted` and the action `accept $ev`, and Jane Doe, who is in `trusted`, gives the avatar a notecard and then offers a teleport
- **THEN** both are accepted

#### Scenario: A kind written out
- **WHEN** `handler tp action accept tp` is run
- **THEN** the command is answered with an error saying that `accept` in an action takes the request, `$ev`

#### Scenario: Held back by RLV
- **WHEN** a collar holds `unsit`, the avatar sits, and the handler `tp` fires with `accept $ev` for Jane Doe's teleport offer
- **THEN** the avatar stays, the offer waits, and the operator log names `tp`, `unsit` and the collar


## ADDED Requirements

### Requirement: Granting part of a request
`accept REQUEST KIND...` SHALL grant a script permission request only those of its kinds that a KIND names. Each KIND SHALL be one of `anim`, `attach`, `controls` and `camera` written out, a `RequestKind`, or a list or a set of `RequestKind`. The rest of the request SHALL NOT be granted, and the request SHALL be answered and forgotten as `accept` answers one. A kind the request does not ask for SHALL be passed over.

#### Scenario: One of two
- **WHEN** a handler for `request:script` has the action `accept $ev anim`, and a script asks for permission to trigger animations and to take controls
- **THEN** the script is granted animations and not controls, `perms waiting` lists the request no longer, and the operator log names the handler, what was granted and what was not

#### Scenario: From a local
- **WHEN** the action has `local grant type set<RequestKind>`, `local grant add camera`, `local grant add anim` and `accept $ev $locals.grant`, and a script asks for animations alone
- **THEN** the script is granted animations

### Requirement: Nothing left to grant
`accept REQUEST KIND...` where no KIND names a kind the request asks for SHALL be refused with a text saying that it grants nothing of the request, naming the kinds it asks for, and the request SHALL go on waiting. KIND SHALL be refused when the action is set where it is written out and is no script permission's kind, and by `enable` where the handler is for no `request` event that a script can make (`request` or `request:script`).

#### Scenario: None asked for
- **WHEN** the action is `accept $ev camera` and a script asks for animations
- **THEN** the `accept` is refused, the action has failed, and the request waits

#### Scenario: A teleport offer
- **WHEN** `handler tp action accept $ev anim` is run for the handler `tp` for `request:tp`, and `handler tp enable` is run
- **THEN** `enable` is answered with an error saying that kinds to grant are for a script's request

#### Scenario: Not a permission
- **WHEN** `handler s action accept $ev tp` is run
- **THEN** the command is answered with an error naming `tp` and the four kinds a script asks for
