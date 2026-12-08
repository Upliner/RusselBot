## ADDED Requirements

### Requirement: A variable as a value
`$params.NAME` and `$globals.NAME` SHALL stand for the value of a variable that is neither a list nor a set, with the variable's type, wherever a value of that type may stand. Nothing SHALL follow the name but `lower()` after a `string`. A variable that is a list or a set SHALL be no value for a command or a pause key, and `enable` SHALL refuse it there.

#### Scenario: A number two handlers share
- **WHEN** the global `floor` of the type `amount` is L$100, and `thanks` and `big` for `money:received` each have a test on `$ev.amount` against `$globals.floor`
- **THEN** both read L$100, and both read L$500 for the next payment after `global floor set 500`

#### Scenario: An enum
- **WHEN** `scripts` for `request:script` has the parameter `wanted` of the type `RequestKind` with the value `anim` and the test `$ev.kind == $params.wanted`
- **THEN** the test holds for a request to trigger animations and not for one to take controls

#### Scenario: A field after a variable
- **WHEN** `handler club filter add $params.spot.x > 100` is run
- **THEN** the command is answered with an error saying that nothing follows a parameter or a global but `lower()`

#### Scenario: A set where a value is asked for
- **WHEN** `tp` has the parameter `trusted` of the type `set<Avatar>` and the action `im $params.trusted hello`, and `handler tp enable` is run
- **THEN** the command is answered with an error naming `set<Avatar>` and `Avatar`

### Requirement: An avatar kept in a variable
A variable of the type `Avatar` SHALL be compared as the avatar it was written as is: by its UUID, or by its name as "An avatar compared by name" says. A command that asks for an avatar SHALL be handed that UUID, or that name as it is handed a name written out. `enable` SHALL refuse it as a value of a pause key and of `pause start`, since an avatar kept by name has no UUID to tell pauses by.

#### Scenario: The owner by name
- **WHEN** `relay` for `im:avatar` has the parameter `boss` of the type `Avatar`, set with `handler relay param boss set "Jane Doe"`, the test `$ev.sender != $params.boss` and the action `im $params.boss $ev.text`
- **THEN** John Roe's message is sent on to Jane Doe, as `im "Jane Doe"` would send it, and her own is not

#### Scenario: The owner by UUID
- **WHEN** `boss` is set to Jane Doe's UUID
- **THEN** the test is decided with no lookup of a name, and the message goes to that UUID

#### Scenario: As a pause key
- **WHEN** `relay` has the pause key `$params.boss` and `handler relay enable` is run
- **THEN** the command is answered with an error naming `$params.boss` and saying that an avatar kept in a variable is no pause key

### Requirement: A position kept in a variable
A variable of the type `Vector` SHALL stand where a command takes a position as one value: as POSITION of `tp` (see "The place of an action's teleport"). No test SHALL compare it, and no field SHALL be read off it.

#### Scenario: A place to go
- **WHEN** `club` has the parameter `spot` of the type `Vector`, set with `handler club param spot set 128 128 25`, and the action `tp $params.spot Club`
- **THEN** a firing teleports the avatar to 128, 128, 25 in `Club`

#### Scenario: Moved while the handler is enabled
- **WHEN** `handler club param spot set 60 200 30` is run while `club` is enabled
- **THEN** the next firing teleports the avatar to 60, 200, 30 in `Club`

#### Scenario: A position in a test
- **WHEN** `club` has the test `$params.spot == $me.state.position` and is enabled
- **THEN** `enable` is answered with an error naming `Vector`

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
- **WHEN** `scripts` for `request:script` has the test `$ev.kind == anim` and the expression `$ev.sender in $params.balls or $ev.sender.person in $params.trusted`
- **THEN** `scripts` acts on a request for animations from an object in `balls` and on one from an object Jane Doe, who is in `trusted`, owns, and on no request for controls

#### Scenario: An expression removed by number
- **WHEN** `scripts` has that test as entry 1 and that expression as entry 2, and `handler scripts filter remove 2` is run on the disabled handler
- **THEN** the handler has the one test, and acts on every request for animations

### Requirement: A test on an absent value
A test that reads an absent value SHALL NOT hold, whatever its operator, but for `is null`, which holds for it and for nothing else (see "Null tests"). The handler SHALL NOT act on the event, and nothing SHALL be written to the operator log for it.

#### Scenario: Not equal and absent
- **WHEN** `greet` for `im` has the test `$ev.sender.person != jane.doe` and an object with no known owner sends the avatar an instant message
- **THEN** `greet` does not act on it

#### Scenario: Not in and absent
- **WHEN** `greet` for `im` has the test `$ev.sender.person not in $params.banned` and an object with no known owner sends the avatar an instant message
- **THEN** `greet` does not act on it, and with the expression `$ev.sender.person is null or $ev.sender.person not in $params.banned` in its place it does

### Requirement: Showing handlers
`handler list` SHALL answer with one line for each handler, in the order they were made: its name, its event, and whether it is enabled, disabled, or disabled by its rate limit. `handler NAME show` SHALL answer with all of the handler: its state, event, parameters with their types and values, numbered tests and expressions, pause period, pause key and how many pauses are running, rate limit, the pace where the handler is for `state` or `timer`, given as `none` for a timer that has none, and action. Neither SHALL change anything.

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
- **WHEN** `handler scripts filter expression ( $ev.sender in $params.balls || $ev.sender.person in $params.trusted ) && $ev.text != ""` was run
- **THEN** `handler scripts show` gives the entry as `( $ev.sender in $params.balls or $ev.sender.person in $params.trusted ) and $ev.text != ""`

#### Scenario: The pace of a handler for state
- **WHEN** `fall` is for `state`, `greet` is for `im`, and `handler fall show` and `handler greet show` are run
- **THEN** the first answer gives the pace as `1s`, and the second names no pace

#### Scenario: The pace of a handler for timer
- **WHEN** `hourly` is made for `timer`, `handler hourly show` is run, and again after `handler hourly rate pace 1h`
- **THEN** the first answer gives the pace as `none` and the second as `1h`

### Requirement: A membership test that cannot be decided
A membership test SHALL NOT hold, whatever its operator, when LEFT is absent, when LIST is a list the bot keeps that is not ready and is read with `quick()`, or one whose lookup has failed (see `value-lists`), or when LEFT equals no element while the list holds an avatar by name and the lookup of the name of the avatar on the left has failed (see "An avatar compared by name"). The handler SHALL NOT act on the event, and nothing SHALL be written to the operator log for it but the line of a lookup that failed.

#### Scenario: No confirmed owner
- **WHEN** `scripts` has the test `$ev.sender.person not in $params.banned` and a script asks for permissions whose object has no owner the grid has confirmed
- **THEN** the test does not hold

#### Scenario: Groups not listed yet
- **WHEN** a handler for `request:group` has the test `$ev.group not in $groups.quick()` and an invitation arrives before the grid has listed the avatar's groups
- **THEN** the test does not hold, nothing is waited for, and the operator log has no line

#### Scenario: A name the bot does not know
- **WHEN** the parameter `banned` holds `John Roe` by name, a handler for `im` has the test `$ev.sender.person not in $params.banned`, an object sends the avatar a message whose owner the bot knows by UUID and not by name, and the lookup of the owner's name fails
- **THEN** the test does not hold, and the operator log has the line of the failed lookup

#### Scenario: Groups that do not come
- **WHEN** a handler for `request:group` has the test `$ev.group not in $groups`, an invitation arrives before the grid has listed the avatar's groups, and the list does not come within 5 seconds
- **THEN** the test does not hold, and the operator log has the line of the failed lookup

### Requirement: Answering a request
`accept VALUE` and `decline VALUE` in an action SHALL accept or decline the request VALUE stands for, as the `accept` and `decline` commands of `permission-requests` do for the request of that number, with what "Whose commands an action's are" says. VALUE SHALL be a value of the type `Request` (see `bot-events`, "The request as a value"). A written word in its place, a kind and any further argument SHALL be answered with an error when the action is set.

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
- **WHEN** the parameter `words` of the type `set<string>` holds `Help`, and the handler `help` for `im` has the test `$ev.text.lower() in $params.words`
- **THEN** the test does not hold for the message `help`, and holds for it after `rslbot ctl handler help param words add help`

### Requirement: Answering a dialog
`dialog answer DIALOG LABEL [INDEX]` in an action SHALL answer the dialog DIALOG stands for as the `dialog answer` command of `script-dialogs` does for the dialog of that number, with what "Whose commands an action's are" says. DIALOG SHALL be a value of the type `Dialog` (see `bot-events`, "The dialog as a value"). A written word in its place and any other number of arguments SHALL be answered with an error when the action is set.

#### Scenario: A seat that asks
- **WHEN** the parameter `trusted` of the type `set<Avatar>` holds Jane Doe, the handler `seat` for `dialog:buttons` has the tests `$ev.object.owner in $params.trusted` and `$ev.buttons contains Yes` and the action `dialog answer $ev Yes`, and a bench of Jane Doe sends the avatar a menu with `Yes` and `No`
- **THEN** the simulator is sent an answer with the bench, the menu's channel, the place 0 and the label `Yes`, and the dialog is closed as answered with `Yes`

#### Scenario: A number written out
- **WHEN** `handler seat action dialog answer 6 Yes` or `handler seat action dialog answer last Yes` is run
- **THEN** the command is answered with an error saying that `dialog answer` in an action takes the dialog, `$ev`

#### Scenario: No button of that label
- **WHEN** `seat` has no test on the buttons and fires for a menu with the buttons `Red` and `Green`
- **THEN** nothing is sent, the dialog still waits, the action has failed, and the operator log names `seat` and `Yes`

#### Scenario: Held back by RLV
- **WHEN** a collar holds `sendchat` and `seat` fires for a menu on channel 0
- **THEN** nothing is sent, the dialog still waits, and the operator log names `seat`, `sendchat` and the collar

#### Scenario: Not connected any more
- **WHEN** the session is lost while a command before `dialog answer $ev Yes` in the action is carried out
- **THEN** the `dialog answer` is refused and nothing is sent after the next login

### Requirement: Ignoring a dialog
`dialog ignore DIALOG` in an action SHALL close the dialog DIALOG stands for as ignored, as the `dialog ignore` command of `script-dialogs` does, and SHALL send nothing. DIALOG SHALL be a value of the type `Dialog`, and a written word in its place or any further argument SHALL be answered with an error when the action is set.

#### Scenario: Menus of strangers
- **WHEN** the handler `strangers` for `dialog` has the test `$ev.object.owner not in $params.trusted` and the action `dialog ignore $ev`, and an object of John Roe, who is not in `trusted`, sends the avatar a menu
- **THEN** nothing is sent, `dialog list` does not list the menu, and `dialog list all` lists it as `ignored`

#### Scenario: Not held back by RLV
- **WHEN** a collar holds `sendchat` and `strangers` fires for a menu on channel 0
- **THEN** the menu is closed as ignored

### Requirement: Movement in an action
`tp`, `sit`, `stand` and `home` in an action SHALL be carried out as the commands of those names in `avatar-commands` are, with what "Whose commands an action's are" says, and SHALL be answered as those are: `tp` when the avatar has arrived or the teleport has failed, and `sit` on an object when the simulator has confirmed or refused the sit. `stand` and `home` SHALL take no argument, and one written with an argument SHALL be answered with an error when the action is set.

#### Scenario: Come when called
- **WHEN** the parameter `trusted` holds Jane Doe, the handler `club` for `im:avatar` has the tests `$ev.sender in $params.trusted` and `$ev.text == "go club"` and the commands `tp 128 128 25 Club` and `im $ev.sender "I am there"`, and Jane Doe sends the avatar `go club`
- **THEN** the avatar is teleported to 128, 128, 25 in `Club`, and Jane Doe receives `I am there` after it has arrived and not before

#### Scenario: A teleport that fails
- **WHEN** the grid has no region `Club` and `club` fires
- **THEN** the `tp` is refused saying that the region was not found, no instant message goes out, the action has failed, and the operator log names `club` and the reason

#### Scenario: Back to its place
- **WHEN** the handler `back` for `im:avatar` has the tests `$ev.sender in $params.trusted` and `$ev.text == "go home"` and the action `home`, and Jane Doe sends the avatar `go home`
- **THEN** the bot holds its last placement again and takes the avatar there

#### Scenario: Stand up
- **WHEN** a handler has the action `stand` and fires while the avatar is seated on a bench
- **THEN** the avatar stands, and the action has succeeded

#### Scenario: Held back by RLV
- **WHEN** a collar holds `tploc` and `club` fires
- **THEN** the avatar stays where it is, and the operator log names `club`, `tploc` and the collar

#### Scenario: An argument for stand
- **WHEN** `handler x action stand now` or `handler x action home Target` is run
- **THEN** the command is answered with an error saying that the command takes no argument

### Requirement: The seat of an action's sit
`sit OBJECT` in an action SHALL take a UUID written out or a value that is an `Object`, and `sit ground` the word written out. Any other written word SHALL be answered with an error when the action is set, a value of another type SHALL be refused by `enable`, and an `Object` that has no UUID SHALL give the firing up as an absent value does (see "An absent value in a firing").

#### Scenario: A seat written out
- **WHEN** a handler for `region:entered` has the test `$ev.region == Home` and the action `sit ` followed by the UUID of a sofa, and the operator teleports the avatar to `Home`
- **THEN** the avatar sits on the sofa

#### Scenario: The object that asked
- **WHEN** the handler `seat` for `im:object` has the tests `$ev.sender.owner in $params.trusted` and `$ev.text == "sit on me"` and the action `sit $ev.sender`, and a bench of Jane Doe sends the avatar that instant message
- **THEN** the avatar sits on the bench

#### Scenario: On the ground
- **WHEN** a handler has the action `sit ground` and fires while the avatar stands
- **THEN** the avatar sits on the ground

#### Scenario: A UUID as a value
- **WHEN** a handler for `sit:seated` has the action `sit $ev.object` and is enabled
- **THEN** `enable` is answered with an error naming `uuid` and `Object`

#### Scenario: An object that does not say which it is
- **WHEN** `seat` fires for an instant message that does not give its object's UUID
- **THEN** nothing is sent, and the operator log names `seat` and `$ev.sender`

#### Scenario: A name written out
- **WHEN** `handler seat action sit sofa` is run
- **THEN** the command is answered with an error saying that a seat is a UUID or `ground`

#### Scenario: A sit the simulator refuses
- **WHEN** `seat` fires and the bench has no room
- **THEN** the `sit` is refused with the simulator's reason within 15 seconds, and the action has failed

### Requirement: Filter expressions
An expression SHALL be tests joined with `and` and `or`, with `(` and `)` around a part of it and `not` before a test or a bracket (see "Not in an expression"), each a word of its own. `&&` SHALL be read as `and` and `||` as `or`, and `and` SHALL bind before `or`. A test in an expression SHALL be written as one that `filter add` takes. An expression that does not read so SHALL be answered with an error when it is added, naming the word it stopped at, and SHALL change nothing.

#### Scenario: This object or its owner
- **WHEN** `handler scripts filter expression $ev.sender in $params.balls or $ev.sender.person in $params.trusted` is run
- **THEN** the filter has one entry, which holds for a request from an object in `balls` and for one from an object whose owner is in `trusted`

#### Scenario: And before or
- **WHEN** the expression is `$ev.fee == 0 and $ev.sender in $params.trusted or $ev.group in $params.clubs`
- **THEN** it holds for an invitation into a group in `clubs` that costs L$250, and with brackets around `$ev.sender in $params.trusted or $ev.group in $params.clubs` it does not

#### Scenario: The other spelling
- **WHEN** `handler scripts filter expression $ev.sender in $params.balls || $ev.sender.person in $params.trusted` is run
- **THEN** the entry is the one the words `or` would give

#### Scenario: A word that is a value
- **WHEN** the expression is `$ev.text == or or $ev.text == and`
- **THEN** it holds for the message `or` and for the message `and`, since the word after an operator is the test's right side

#### Scenario: A bracket that is not closed
- **WHEN** `handler scripts filter expression ( $ev.sender in $params.balls or $ev.sender.person in $params.trusted` is run
- **THEN** the command is answered with an error saying that a `)` is missing, and the filter is unchanged

#### Scenario: Two tests with nothing between
- **WHEN** `handler scripts filter expression $ev.sender in $params.balls $ev.sender.person in $params.trusted` is run
- **THEN** the command is answered with an error naming `$ev.sender.person` and saying that `and` or `or` is expected

#### Scenario: A bracket inside a word
- **WHEN** `handler scripts filter expression ($ev.sender in $params.balls)` is run
- **THEN** the command is answered with an error naming `($ev.sender` and saying that a bracket is a word of its own

#### Scenario: Nothing in the brackets
- **WHEN** `handler scripts filter expression ( )` or `handler scripts filter expression` is run
- **THEN** the command is answered with an error saying that a test is expected

### Requirement: When an expression holds
`A and B` SHALL hold when both parts hold, and `A or B` when at least one does. A test that does not hold for the reason "A test on an absent value" or "A membership test that cannot be decided" gives SHALL not hold in an expression either, and SHALL be not decided there (see "The three outcomes of a test"): neither it nor `not` over it holds, so that an expression holds only where it would hold whichever way that test had come out. Nothing SHALL be written to the operator log for an event an expression turns away.

#### Scenario: The other branch
- **WHEN** the expression is `$ev.sender in $params.balls or $ev.sender.person in $params.trusted` and an object in `balls` that a group owns asks for permissions
- **THEN** the expression holds, though `$ev.sender.person` is absent

#### Scenario: Absent on every branch
- **WHEN** the expression is `$ev.sender.person in $params.trusted or $ev.sender.person not in $params.banned` and an object that a group owns asks for permissions
- **THEN** the expression does not hold

#### Scenario: A list the bot does not know
- **WHEN** the expression is `$ev.group in $groups.quick() or $ev.group in $params.clubs`, the grid has not listed the avatar's groups yet, and an invitation arrives into a group that the parameter `clubs` holds
- **THEN** the expression holds

#### Scenario: No not
- **WHEN** the expression has no `not`, as `$ev.sender.person in $params.banned and $ev.kind == anim` has none, and a script in an object that a group owns asks for permissions
- **THEN** the first test, which is not decided, is as one that does not hold: the expression does not hold, whatever the script asks for

#### Scenario: Not over an absent value
- **WHEN** the expression is `not ( $ev.sender.person in $params.banned )` and an object that a group owns asks for permissions
- **THEN** the expression does not hold, as the test `$ev.sender.person not in $params.banned` does not

### Requirement: Null tests
`LEFT is null` SHALL hold when LEFT is absent, and `LEFT is not null` when it has a value (see `bot-events`, "Absent values"): `null` SHALL be how an absent value is written, and SHALL be written after `is` and `is not` only. LEFT SHALL be a value of any type. A list that holds nothing and a text that is empty SHALL NOT be null.

#### Scenario: No avatar behind it
- **WHEN** a handler for `request:script` has the test `$ev.sender.person is null`
- **THEN** the test holds for a script in an object that a group owns and for one whose owner the grid has not confirmed, and does not hold for an object Jane Doe owns

#### Scenario: A name the bot knows
- **WHEN** `greet` for `im:avatar` has the test `$ev.sender.display_name.quick() is not null` and the action `im $ev.sender $ev.sender.display_name`
- **THEN** `greet` acts on the message of an avatar whose display name the bot knows, and for one it does not know the test does not hold and no firing is given up

#### Scenario: A field of an absent value
- **WHEN** a handler for `im` has the test `$ev.sender.owner.uuid is null` and Jane Doe sends the avatar an instant message
- **THEN** the test holds, since an avatar has no `owner`

#### Scenario: An empty list is not null
- **WHEN** a handler for `dialog` has the test `$ev.buttons is not null`
- **THEN** the test holds for a text box, whose `buttons` holds nothing

#### Scenario: An empty text is not null
- **WHEN** a handler for `dialog_closed:answered` has the test `$ev.answer is not null` and a text box is answered with the empty text
- **THEN** the test holds, and for an ignored dialog, which has no `answer`, a handler for `dialog_closed` with that test does not act

#### Scenario: In an expression
- **WHEN** a handler for `request:inventory` has the expression `$ev.sender.person is null or $ev.sender.person not in $params.banned`
- **THEN** it holds for an offer from a group's object and for one from Jane Doe, who is not in `banned`, and not for one from John Roe, who is

#### Scenario: Null after another operator
- **WHEN** a handler for `im` has the test `$ev.sender.owner == null` and is enabled
- **THEN** `enable` is answered with an error saying that an absent value is tested with `is null`

#### Scenario: Null after a lookup
- **WHEN** a handler for `im:avatar` has the test `$ev.sender.display_name is null`
- **THEN** the test waits for the lookup of the name, holds when the lookup fails, and does not hold when the grid gives a name

### Requirement: Teleports with others in an action
`tplm ITEM`, `requesttp AVATAR [WORD...]` and `sendtp AVATAR [WORD...]` in an action SHALL be carried out and answered as the commands of those names in `avatar-commands` are. AVATAR SHALL be one word, written out as `im` in an action takes its recipient, or a value that is an `Avatar`; the words after it, each written out or a `$` value of the type `string`, SHALL be the message, joined with single spaces. "The inventory in an action" says how ITEM is given.

#### Scenario: Bring me to you
- **WHEN** the handler `fetch` for `im:avatar` has the tests `$ev.sender in $params.trusted` and `$ev.text == "come here"` and the action `requesttp $ev.sender`, and Jane Doe, who is in `trusted`, sends the avatar `come here`
- **THEN** Jane Doe is asked for a teleport, and the bot follows the offer she then sends

#### Scenario: Come to me
- **WHEN** the handler `lift` has the test `$ev.text == "take me"` and the action `sendtp $ev.sender "This way"`
- **THEN** the avatar that sent the message is offered a teleport to the bot's avatar with the message `This way`

#### Scenario: By a landmark, and then a word
- **WHEN** the handler `club` has the commands `tplm Landmarks/Club` and `im $ev.sender "I am there"`
- **THEN** the instant message goes out when the avatar has arrived at the landmark's place, and not before

#### Scenario: A landmark that is not there
- **WHEN** the inventory has no `Landmarks/Club` and `club` fires
- **THEN** the `tplm` is refused, no instant message goes out, and the operator log names `club` and the reason

#### Scenario: Not an avatar
- **WHEN** a handler for `im` has the action `sendtp $ev.sender` and is enabled
- **THEN** `enable` is answered with an error naming `Sender` and `Avatar`

#### Scenario: A message from a value
- **WHEN** a handler has the parameter `note` of the type `string` with the value `please come` and the action `requesttp "Jane Doe" $params.note now`
- **THEN** Jane Doe is asked with the message `please come now`

### Requirement: The inventory in an action
`attach ITEM [BODY PART...]`, `wear ITEM`, `detach WHAT...`, `anim play ITEM`, `anim stop ITEM` and `sound ITEM` in an action SHALL be carried out and answered as the commands of those names in `avatar-outfit` and `animation-sound` are. ITEM SHALL be one word written out, a UUID or a path, or a `$` value of the type `uuid` or `Item`; a `string` SHALL NOT be read as a path. A body part, and a WHAT that is no item, SHALL be written out. An `Item` that has no UUID SHALL give the firing up.

#### Scenario: Back on
- **WHEN** the handler `keep` for `attachment:detached` has the test `$ev.point == 2` and the action `attach $ev.item`, and the item on point 2 comes off
- **THEN** the item is attached again, to the point the inventory records for it

#### Scenario: A dance on request
- **WHEN** a handler has the test `$ev.text == dance` and the action `anim play Animations/Dance`, and another the test `$ev.text == stop` and the action `anim stop Animations/Dance`
- **THEN** the animation starts for the first message and stops for the second

#### Scenario: A sound for a payment
- **WHEN** a handler for `money:received` has the action `sound Sounds/Coin`
- **THEN** the sound plays once for each payment the avatar receives

#### Scenario: A body part written out
- **WHEN** a handler has the action `attach Objects/Collar neck` and another the action `detach left hand`
- **THEN** the first attaches the collar to the neck, and the second takes off what is on the left hand

#### Scenario: What was just given
- **WHEN** a handler for `request:inventory` has the test `$ev.sender in $params.trusted` and the commands `accept $ev` and `try wear $ev.item`, and Jane Doe gives the avatar an object
- **THEN** the offer is accepted and the object is attached, and for an offer that does not say which item it is the `wear` gives the firing up after the offer was accepted

#### Scenario: A text is no path
- **WHEN** a handler for `im` has the action `wear $ev.text` and is enabled
- **THEN** `enable` is answered with an error naming `string` and `uuid`

#### Scenario: Held back by RLV
- **WHEN** a collar holds `detach` on itself and `keep` or any handler acts with `detach` and the collar's item
- **THEN** the collar stays on, and the operator log names the handler and the restriction

#### Scenario: Not found
- **WHEN** a handler acts with `wear Clothing/Hat` and the inventory has no such item
- **THEN** the command is refused as the operator's is, and the action has failed

### Requirement: A filter that waits
A filter SHALL wait for the lookups its tests need. Its entries SHALL be read in their order and the parts of an expression from left to right, and a test whose outcome cannot change whether the filter holds SHALL NOT be read, so that it makes no lookup.

#### Scenario: No lookup that is not needed
- **WHEN** a handler for `im:object` has the expression `$ev.sender in $params.boxes or $ev.sender.person in $params.trusted` and an object in `boxes` that does not say who owns it sends a message
- **THEN** the expression holds, and the simulator is not asked who owns the object

#### Scenario: An entry that already fails
- **WHEN** a handler has the tests `$ev.text == "!name"` and `$ev.sender.display_name != JD`, and an avatar the bot has never looked up sends `hello`
- **THEN** the event is turned away at once, and nothing is asked of the grid

### Requirement: An avatar compared by name
Where an `Avatar` is compared with an avatar written by name, on the right of `==` or `!=` or in a list that holds one by name, the `name` of the avatar on the left SHALL be read with `get()` when no element was equal by UUID. A list that holds avatars by UUID only SHALL make no lookup.

#### Scenario: A payer by name
- **WHEN** the parameter `trusted` holds `Jane Doe` by name, a handler for `money:received` has the test `$ev.party in $params.trusted`, and Jane Doe, whose names the bot has not looked up, pays the avatar
- **THEN** her name is looked up, and the test holds

#### Scenario: Equal to a written name
- **WHEN** a handler for `friend:online` has the test `$ev.avatar == jane.doe` and Jane Doe, whose name the event does not carry, comes online
- **THEN** her name is looked up, and the test holds

#### Scenario: A list of UUIDs
- **WHEN** the parameter `trusted` holds avatars by UUID only
- **THEN** a test `$ev.party in $params.trusted` is decided at once, and nothing is asked of the grid

### Requirement: A kept list read without a method
A list the bot keeps that is written without a method SHALL be read with `get()`. A filter SHALL wait for it as "A filter that waits" and "Events behind a filter that waits" say of every lookup. A test whose LEFT is absent SHALL NOT wait for the list.

#### Scenario: Without a method
- **WHEN** a handler for `request:group` has the test `$ev.group not in $groups`, an invitation into a group the avatar is not in arrives before the grid has listed the avatar's groups, and the list comes a second later
- **THEN** the handler acts on the invitation when the list has come

#### Scenario: Events behind it
- **WHEN** a second invitation arrives while the filter waits for `$groups`
- **THEN** the handler's filter reads it after the first, and a handler with no test on `$groups` acts on both as they arrive

#### Scenario: An absent left side
- **WHEN** a handler for `im:object` has the test `$ev.sender.owner.quick() in $groups`, and an object that does not say who owns it sends a message before the grid has listed the avatar's groups
- **THEN** the test does not hold at once, `$groups` is not waited for, and the operator log has no line

#### Scenario: No wait that is not needed
- **WHEN** a handler has the expression `$ev.group in $params.clubs or $ev.group in $groups` and an invitation into a group in `clubs` arrives before the grid has listed the avatar's groups
- **THEN** the expression holds at once, and `$groups` is not waited for

### Requirement: Handlers for avatars that come and go
A handler for `avatar`, `avatar:arrived` or `avatar:left` SHALL be handed every event its name stands for that is raised while it is enabled. `$ev.avatar` SHALL be an `Avatar`: a filter reads its `uuid` and its lazy names, and it SHALL stand where an avatar is asked for, as the recipient of `im`, on the left of `in` and as a pause key. Each event SHALL count against the rate limit as any other.

#### Scenario: A greeting
- **WHEN** `greet` for `avatar:arrived` has the action `im $ev.avatar Welcome`, and Jane Doe arrives in the region
- **THEN** Jane Doe receives `Welcome`

#### Scenario: Once an hour
- **WHEN** `greet` has the pause key `$ev.avatar` and a pause of `1h` besides, and Jane Doe arrives, leaves and arrives again within the hour
- **THEN** she receives `Welcome` once

#### Scenario: Friends only
- **WHEN** `greet` has the test `$ev.avatar in $friends`, and Jane Doe, a friend, and Ann Poe, who is none, arrive
- **THEN** Jane Doe receives `Welcome` and Ann Poe nothing

#### Scenario: By name
- **WHEN** `hello` for `avatar:arrived` has the action `say Welcome, $ev.avatar.name`, and Ann Poe, whose names the bot does not know, arrives
- **THEN** the bot asks the grid for her names, and says `Welcome, Ann Poe` once they have come

#### Scenario: Gone
- **WHEN** `gone` for `avatar:left` has the test `$ev.avatar in $params.staff` and the action `im "Rig Owner" $ev.avatar.name`, and Jane Doe, whom the parameter `staff` holds, leaves the region
- **THEN** Rig Owner receives `Jane Doe`

#### Scenario: The family
- **WHEN** `door` for `avatar` has the test `$ev.type == avatar:left`
- **THEN** the test holds for an avatar that leaves and not for one that arrives

#### Scenario: As the list has it
- **WHEN** a handler for `avatar:arrived` has the test `$ev.avatar in $nearby.avatars`, and one for `avatar:left` the test `$ev.avatar not in $nearby.avatars`
- **THEN** each test holds for its event

#### Scenario: No state of another avatar
- **WHEN** a handler for `avatar:arrived` has the test `$ev.avatar.state.sitting == none` and `handler NAME enable` is run
- **THEN** the command is answered with an error naming `state` and `$me`

#### Scenario: A crowd
- **WHEN** `greet` has the rate limit of 50 in `1m`, and 60 avatars arrive in the region within a minute
- **THEN** `greet` greets 50 of them and is disabled, as "Reaching the rate limit" says

### Requirement: Not in an expression
In an expression, `not` SHALL stand before a test or before a `(`, as a word of its own, and `!` SHALL be read as `not`. It SHALL take the one test or the one bracket after it, and so bind before `and`. `handler NAME show` SHALL give the word `not` wherever either was written. An expression in which neither a test nor a `(` follows `not` SHALL be answered with an error when it is added, and SHALL change nothing.

#### Scenario: Over a bracket
- **WHEN** `handler scripts filter expression not ( $ev.sender in $params.balls or $ev.sender.person in $params.trusted )` is run on the handler for `request:script`
- **THEN** the filter has one entry, which holds for a request from an object that is not in `balls` and that John Roe owns, who is not in `trusted`, and holds neither for one from an object in `balls` nor for one from an object of Jane Doe, who is in `trusted`

#### Scenario: Before a test
- **WHEN** the expression is `not $ev.kind == anim and $ev.sender in $params.balls`
- **THEN** it holds for a request for controls from an object in `balls` and for no request for animations, since `not` takes the first test alone

#### Scenario: The other spelling of not
- **WHEN** `handler scripts filter expression ! ( $ev.sender in $params.balls || $ev.sender.person in $params.trusted )` is run
- **THEN** the entry is the one the word `not` would give

#### Scenario: Not as it is shown
- **WHEN** `handler scripts filter expression ! ( $ev.sender in $params.balls || $ev.sender.person in $params.trusted ) && ! $ev.kind == anim` was run
- **THEN** `handler scripts show` gives the entry as `not ( $ev.sender in $params.balls or $ev.sender.person in $params.trusted ) and not $ev.kind == anim`, and that line is read back to the same expression

#### Scenario: Twice
- **WHEN** the expression is `not not $ev.kind == anim`
- **THEN** it holds for a request for animations and for no other, and `show` gives both words

#### Scenario: Before an operator's own not
- **WHEN** the expression is `not $ev.sender not in $params.balls`
- **THEN** it is `not` over the test of four words `$ev.sender not in $params.balls`, and holds for a request from an object in `balls`

#### Scenario: Not as a value
- **WHEN** a handler for `im` has the expression `$ev.text == not or $ev.text == !`
- **THEN** it holds for the message `not` and for the message `!`, since the word after an operator is the test's right side

#### Scenario: Nothing after it
- **WHEN** `handler scripts filter expression not`, `handler scripts filter expression $ev.kind == anim and not` or `handler scripts filter expression not or $ev.kind == anim` is run
- **THEN** the command is answered with an error saying that a test or a `(` is expected after `not`, and the filter is unchanged

#### Scenario: Not inside a word
- **WHEN** `handler scripts filter expression !( $ev.sender in $params.balls )` or `handler scripts filter expression !$ev.kind == anim` is run
- **THEN** the command is answered with an error naming the word and saying that `!` is a word of its own

### Requirement: No not in filter add
`handler NAME filter add` SHALL take one test and no `not` before it: `handler NAME filter add not LEFT OP RIGHT`, and the same with `!`, SHALL be answered with an error naming `filter expression`, and SHALL change nothing. The forms an operator has of its own, `not in`, `not contains`, `not starts`, `not ends` and `is not`, SHALL stay as they are, in `filter add` and in an expression.

#### Scenario: Not before the test of filter add
- **WHEN** `handler scripts filter add not $ev.sender in $params.balls` is run
- **THEN** the command is answered with an error naming `handler scripts filter expression`, and `scripts` has no new test

#### Scenario: The operator's own form
- **WHEN** `handler scripts filter add $ev.sender not in $params.balls` is run
- **THEN** the test is added as before

### Requirement: The three outcomes of a test
A test SHALL come out in one of three ways: it holds, it does not hold, or it is not decided. It SHALL be not decided exactly where "A test on an absent value", "A membership test that cannot be decided", "An empty text on the right", "Empty tests" or "A kept list that is not known, in an empty test" says that it does not hold whatever its operator. A test with `is null` or `is not null` SHALL always be decided. An entry of a filter SHALL hold only where it comes out as holding.

#### Scenario: Each of the three
- **WHEN** the parameter `banned` holds John Roe, and a handler for `request:script` has the test `$ev.sender.person in $params.banned`
- **THEN** the test holds for a script in an object John Roe owns, does not hold for one in an object Jane Doe owns, and is not decided for one in an object that a group owns, for which `$ev.sender.person not in $params.banned` is not decided either

#### Scenario: Null is decided
- **WHEN** the expression is `not ( $ev.sender.person is null )`
- **THEN** it holds for a script in an object Jane Doe owns and not for one in an object that a group owns, as `$ev.sender.person is not null` does

#### Scenario: Neither form holds, and both are decided
- **WHEN** the parameter `dangerous` holds `attach`, and a script asks to trigger animations and to attach in one request
- **THEN** `$ev.permissions in $params.dangerous` and `$ev.permissions not in $params.dangerous` both do not hold and both are decided: `not` over either holds

### Requirement: What not gives
`not` over a part that holds SHALL NOT hold, and over a part that does not hold SHALL hold. Over a part that is not decided it SHALL be not decided, so that neither the part nor `not` over it lets an event through. `not` over a test on a single value SHALL therefore hold exactly where the negative form that the test's operator has of its own holds.

#### Scenario: No avatar behind it
- **WHEN** the parameter `banned` holds John Roe, and a handler for `request:script` has the expression `not ( $ev.sender.person in $params.banned )`
- **THEN** the expression holds for a script in an object Jane Doe owns, and holds neither for one in an object John Roe owns nor for one in an object that a group owns

#### Scenario: Let through on purpose
- **WHEN** the expression is `$ev.sender.person is null or not ( $ev.sender.person in $params.banned )`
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
- **WHEN** the parameter `dangerous` holds `attach`, and a handler for `request:script` has the expression `not ( $ev.permissions not in $params.dangerous )`
- **THEN** it holds for a script that asks to trigger animations and to attach, and not for one that asks to trigger animations only

#### Scenario: Not every one of them
- **WHEN** the parameter `harmless` holds `anim` and `controls`, and a handler for `request:script` has the expression `not ( $ev.permissions in $params.harmless )`
- **THEN** it holds for a script that asks to trigger animations and to attach, and not for one that asks to trigger animations and to take controls

### Requirement: And and or over a part that is not decided
`A and B` SHALL NOT hold when a part does not hold; otherwise it SHALL be not decided when a part is not decided, and SHALL hold when every part holds. `A or B` SHALL hold when a part holds; otherwise it SHALL be not decided when a part is not decided, and SHALL NOT hold when no part holds. Without a `not` above it, a part that is not decided SHALL so be as one that does not hold, as "When an expression holds" says.

#### Scenario: Decided by the other part of and
- **WHEN** the parameter `banned` holds John Roe, a handler for `request:script` has the expression `not ( $ev.sender.person in $params.banned and $ev.kind == anim )`, and a script in an object that a group owns asks to take controls
- **THEN** the expression holds, since the second test does not hold; and for the same object asking to trigger animations it does not hold, since the first test is not decided

#### Scenario: Decided by the other part of or
- **WHEN** the expression is `not ( $ev.sender.person in $params.banned or $ev.sender in $params.balls )`
- **THEN** it holds for a script in an object Jane Doe owns that is not in `balls`, and holds neither for one in a group's object that is in `balls`, where the `or` holds, nor for one in a group's object that is not, where the `or` is not decided

### Requirement: No part of an expression read that cannot matter
An expression with `not` SHALL be read as "A filter that waits" says of any: from left to right, and no part SHALL be read whose outcome cannot change whether the entry holds, so that it makes no lookup. A part that follows one that is not decided SHALL be read where it can still decide the entry, as inside a `not` over an `and`.

#### Scenario: Settled under not
- **WHEN** a handler for `im:object` has the expression `not ( $ev.sender in $params.boxes or $ev.sender.person in $params.banned )` and an object in `boxes` that does not say who owns it sends a message
- **THEN** the expression does not hold at once, and the simulator is not asked who owns the object

#### Scenario: Read on under not
- **WHEN** a handler for `im:object` has the expression `not ( $ev.sender.person.quick() in $params.banned and $ev.text == "!go" )` and an object whose owner the bot has not been told sends `hello`
- **THEN** the second test is read though the first is not decided, and the expression holds

#### Scenario: Not read without not
- **WHEN** a handler for `im:object` has the expression `$ev.sender.person.quick() in $params.banned and $ev.sender.owner in $groups`, and an object whose owner the bot has not been told sends a message before the grid has listed the avatar's groups
- **THEN** the expression does not hold at once, and `$groups` is not waited for

### Requirement: A time in a zone
`zone(ZONE)` after a value of the type `time` SHALL stand for that moment as a `localtime` in the time zone ZONE (see `bot-events`, "Local time", "Time zones" and "Summer time"), whose fields are read after it: `$ev.time.zone(SLT).hour`. For an absent time it SHALL be absent, and so SHALL its fields. A field of it SHALL stand wherever a value of that field's type may: in a test, in an expression and as a pause key.

#### Scenario: Once a day at eight
- **WHEN** `morning` for `timer` has the pace `1m`, the test `$ev.time.zone(SLT).hour == 8`, the pause period `1h` and the action `say Good morning`
- **THEN** the avatar says the line once a day, at the first of the handler's events from 08:00 by the time of Second Life on: after 16:00 UTC in December and after 15:00 UTC in July

#### Scenario: At night
- **WHEN** the host is set to `Europe/Warsaw`, and a handler for `im:avatar` has the expression `$ev.time.zone(local).hour >= 22 or $ev.time.zone(local).hour < 6`
- **THEN** it holds for a message that arrives at 2026-12-08 21:30:00 UTC, which is 22:30 there, and not for one at 12:00:00 UTC

#### Scenario: Working days
- **WHEN** the parameter `workdays` of the type `set<Weekday>` holds `mon`, `tue`, `wed`, `thu` and `fri`, and a handler for `im:avatar` has the test `$ev.time.zone(UTC).weekday in $params.workdays`
- **THEN** the test holds for a message of Tuesday 2026-12-08 and not for one of Saturday 2026-12-12

#### Scenario: A part as a pause key
- **WHEN** `greet` for `im:avatar` has the pause keys `$ev.sender` and `$ev.time.zone(UTC).day`, the pause period `1d` and the action `im $ev.sender hello`, and Jane Doe writes at 10:00 and at 15:00 UTC on 8 December and at 09:00 UTC on 9 December
- **THEN** she is answered at 10:00 on the 8th and at 09:00 on the 9th, and not at 15:00

#### Scenario: A moment other than the event's own
- **WHEN** a handler for `im` has the test `$ev.sent_at.zone(UTC).hour < 6`, and a message arrives that was stored at 2026-12-08 03:15:00 UTC while the avatar was offline
- **THEN** the test holds

#### Scenario: An absent moment
- **WHEN** the same handler is handed a message that was not stored, which has no `sent_at`
- **THEN** the test does not hold, and `$ev.sent_at.zone(UTC) is null` holds for it

### Requirement: Sleep in an action
An action SHALL use `sleep DURATION` (see `command-timing`), with DURATION written out or a value of the type `duration`. A written duration that does not read SHALL be refused when the action is set, and a value of another type by `enable`. `spawn` in front of a `sleep` SHALL be refused when the action is set. `try` in front of a `sleep` SHALL be accepted and change nothing.

#### Scenario: A moment before the answer
- **WHEN** `greet` has the action of the two commands `sleep 3s` and `im $ev.sender hello`, and Jane Doe sends the avatar a message
- **THEN** Jane Doe receives `hello` three seconds or more after her message arrived

#### Scenario: A duration as a value
- **WHEN** `greet` has the parameter `delay` of the type `duration` with the value `10s`, and its action starts with `sleep $params.delay`
- **THEN** `handler greet enable` succeeds, a firing sleeps ten seconds, and after `handler greet param delay set 1m` the next firing sleeps a minute

#### Scenario: Not a duration
- **WHEN** `handler greet action sleep soon` is run
- **THEN** the command is answered with an error that gives the form of a duration

#### Scenario: A value of another type
- **WHEN** the handler `greet` for `im:avatar` has the action `sleep $ev.text` and `handler greet enable` is run
- **THEN** the command is answered with an error naming `string` and `duration`

#### Scenario: A sleep that is spawned
- **WHEN** `handler greet action spawn sleep 5s` is run
- **THEN** the command is answered with an error saying that a `sleep` is not spawned

### Requirement: Empty tests
`LEFT is empty` SHALL hold when LEFT is a text of no characters or a list or a set that holds nothing, and `LEFT is not empty` when LEFT is a text or a list that holds something. `empty` SHALL be written out, and SHALL have this meaning after `is` and `is not` only. For an absent LEFT neither SHALL hold, whatever the operator: an absent value is not empty, and is tested with `is null`.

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
- **THEN** the test holds while `word` is set to the empty text, and no longer once `handler help param word set hi` is run

#### Scenario: Empty in an expression
- **WHEN** a handler for `dialog` has the expression `$ev.buttons is empty or $ev.buttons contains OK`
- **THEN** it holds for a text box and for a menu with `OK` and `Cancel`, and not for a menu with `Yes` and `No`

#### Scenario: Empty under not
- **WHEN** a handler for `dialog_closed` has the expression `not ( $ev.answer is empty )`
- **THEN** it holds for a dialog answered with `hi`, and holds neither for a text box answered with the empty text nor for an ignored dialog

#### Scenario: A set of the handler's own
- **WHEN** `tp` has the parameter `trusted` of the type `set<Avatar>` and the test `$params.trusted is empty`
- **THEN** the test holds while `trusted` holds nothing, and no longer once `handler tp param trusted add "Jane Doe"` is run

### Requirement: Text in lower case
`lower()`, written after a value of the type `string`, SHALL give that text with every letter in lower case, and an absent value for an absent one. Its value SHALL be a `string`. It SHALL stand wherever a value may, in a filter test on either side, in a pause key and in a command of an action: after a field, after `quick()`, `get()` or `must()` of a lazy field, and after `$params.NAME` and `$globals.NAME`.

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

### Requirement: Whether a kept list is ready
`$friends.ready()`, `$groups.ready()` and `$nearby.avatars.ready()` SHALL be values of the type `bool`, true exactly where the list was ready as the event arrived, and SHALL stand wherever a `bool` may, as `ready()` of a lazy field does. They SHALL never wait. On the right of `in` and `not in`, `ready()` SHALL be refused when the test is added, and so SHALL any other name before `()`, a method after a parameter or a global, and a field after a method.

#### Scenario: Ready or not
- **WHEN** a handler for `request:group` has the test `$groups.ready() == false`
- **THEN** the test holds for an invitation that arrives before the grid has listed the avatar's groups and for none after that, and nothing is waited for

#### Scenario: As the event arrived
- **WHEN** a handler for `im:avatar` has the tests `$ev.sender.display_name != JD` and `$groups.ready() == false`, a message arrives before the grid has listed the avatar's groups, and the display name is answered after the list has come
- **THEN** the second test holds, though the list has come since

#### Scenario: Ready is no list
- **WHEN** `handler clubs filter add $ev.group in $groups.ready()` is run
- **THEN** the command is answered with an error saying that `ready()` gives a `bool`

#### Scenario: No such method
- **WHEN** `handler clubs filter add $ev.group in $groups.fetch()` is run
- **THEN** the command is answered with an error naming `fetch` and the methods of a list the bot keeps

#### Scenario: A list the operator made
- **WHEN** `handler tp filter add $ev.sender in $params.trusted.get()` is run
- **THEN** the command is answered with an error saying that only `$friends`, `$groups` and `$nearby.avatars` take a method

#### Scenario: Still no value
- **WHEN** `handler greet action im $friends.get() hello` or `handler greet filter add $friends.quick() is null` is run
- **THEN** the command is answered with an error naming `$friends`

#### Scenario: Nearby, ready or not
- **WHEN** a handler for `im:avatar` has the test `$nearby.avatars.ready() == true`
- **THEN** the test holds for a message that arrives once the simulator has listed the region's avatars, does not hold for one that arrives after an arrival and before that, and nothing is waited for

### Requirement: What an empty test may read
LEFT of `is empty` and `is not empty` SHALL be a value of the type `string`, a list of values, a parameter or a global that is a list or a set among them, or a list the bot keeps (see "Empty tests on a list the bot keeps"). `enable` SHALL refuse a LEFT of any other type, naming the type. After any other operator the word `empty` SHALL be the word it is, read as that operator reads its right side. `is empty` SHALL be for a filter only, as "What a test with is may read" says of `is`.

#### Scenario: Neither a text nor a list
- **WHEN** a handler for `request:group` has the test `$ev.sender is empty` or the test `$ev.fee is empty`, and is enabled
- **THEN** `enable` is answered with an error naming the value and its type, and saying that `is empty` asks about a text or a list

#### Scenario: A parameter without a type
- **WHEN** `help` has the test `$params.word is empty` and no parameter `word`, and is enabled
- **THEN** `enable` is answered with an error naming `word` and `handler help param word type`

#### Scenario: The word after another operator
- **WHEN** a handler for `im` has the test `$ev.text == empty`
- **THEN** the test holds for the message `empty` and not for a message with no text

#### Scenario: A list compared with the word
- **WHEN** a handler for `dialog` has the test `$ev.buttons == empty` and is enabled
- **THEN** `enable` is answered with an error naming `$ev.buttons` and the tests a list of values takes, `is empty` among them

#### Scenario: A list the operator made
- **WHEN** `handler tp filter add trusted is empty` is run
- **THEN** the command is answered with an error saying that `trusted` is no value, and `handler tp filter add $params.trusted is empty` is taken

#### Scenario: A number
- **WHEN** `help` has the parameter `count` of the type `int` and the test `$params.count is empty`, and is enabled
- **THEN** `enable` is answered with an error naming `int`, and saying that `is empty` asks about a text or a list

### Requirement: Parameters
`handler NAME param PARAM FORM` SHALL make, change, show and delete a parameter of the handler: a variable of `variables`, which says what its types and its forms are. `handler NAME param` with no further argument SHALL answer with one line for each parameter of the handler, in the order they were made: its name, its type, and its value or, for a list or a set, how many elements it holds. A parameter SHALL be read by its own handler only, as `$params.PARAM` (see "Values in a command"), and SHALL be deleted with its handler.

#### Scenario: Text of several words
- **WHEN** `handler greet param message type string` and `handler greet param message set back in  an hour` are run
- **THEN** the value of `message` is `back in an hour`

#### Scenario: Wrong type
- **WHEN** the parameter `count` has the type `int` and `handler greet param count set many` is run
- **THEN** the command is answered with an error naming `int`, and the value is unchanged

#### Scenario: An amount
- **WHEN** `handler club param limit type amount` and `handler club param limit set 100` are run
- **THEN** the value of `limit` is L$100, and `handler club param limit set -5` is answered with an error naming `amount`

#### Scenario: A float
- **WHEN** `handler high param floor type float` and `handler high param floor set 100.5` are run
- **THEN** the value of `floor` is 100.5, and `handler high param floor set high` is answered with an error naming `float`

#### Scenario: A set of the handler's own
- **WHEN** `handler tp param trusted type set<Avatar>` and `handler tp param trusted add "Jane Doe"` are run, and `tp` for `request:tp` has the test `$ev.sender in $params.trusted`
- **THEN** the test holds for Jane Doe's teleport offer and not for John Roe's

#### Scenario: The parameters of a handler
- **WHEN** `tp` has the parameter `trusted`, a `set<Avatar>` with one element, and the parameter `note`, a `string` with the value `coming`, and `rslbot ctl handler tp param` is run
- **THEN** the answer has two lines, `trusted` first with its type and 1, then `note` with its type and `coming`

#### Scenario: The old order
- **WHEN** `rslbot ctl handler greet param set message Away` is run
- **THEN** the command exits with status 1 with a text saying that `set` is a form and no name, and that the name comes first, as in `handler greet param message set Away`

#### Scenario: Another handler's parameter
- **WHEN** `greet` has the parameter `message`, `note` has none of that name and the action `im $ev.sender $params.message`, and `handler note enable` is run
- **THEN** the command is answered with an error saying that `note` has no parameter `message`

#### Scenario: Deleted with its handler
- **WHEN** `handler greet delete` is run and a handler `greet` is made again
- **THEN** the new handler has no parameter

### Requirement: Values in a command
In a filter test, a pause key and an action, an argument that is `$ev`, `$ev.` with a path of fields, `$params.` with a parameter's name, `$globals.` with a global variable's name, or `$me`, alone or with a path of fields, SHALL stand for that value. A field of a path that is lazy MAY be followed by a method (see "Methods of a lazy value"), and a value that is a `string`, a parameter and a global among them, by `lower()` (see "Text in lower case"), and a value that is a `time` by `zone(ZONE)` and a field of the `localtime` it gives (see "A time in a zone"). "A variable as a value" says what a parameter and a global stand for, and "Membership tests" where one that is a list or a set stands. On the right of `in` and `not in`, `$friends`, `$groups` and `$nearby.avatars` SHALL stand for the lists the bot keeps (see `value-lists`), alone or with a method, and `$friends.ready()`, `$groups.ready()` and `$nearby.avatars.ready()` SHALL stand for a `bool` wherever a value may stand (see "Methods of a list the bot keeps", "Whether a kept list is ready" and "Writing the avatars nearby"). An argument that starts with `$` and a letter and is none of these SHALL be an error. A value SHALL be put in as one argument, with its type, and SHALL NOT be read again as text: not split into arguments, and not read for a channel, an option or a name.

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

### Requirement: Types of values in a command
A value's type SHALL be the type the command's argument asks for, or a member of it. A value of the type `any` SHALL fit no argument that asks for a type. A handler whose values do not fit SHALL be refused by `enable` (see "Enabling a handler").

#### Scenario: UUID is not an avatar
- **WHEN** the handler `greet` for `im:avatar` has the action `im $ev.sender.uuid hello` and `handler greet enable` is run
- **THEN** the command is answered with an error naming `uuid` and `Avatar`, and `greet` stays disabled

#### Scenario: Sender of the family
- **WHEN** the handler `greet` is for `im`, has the action `im $ev.sender hello`, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `Sender` and `Avatar`

#### Scenario: Narrowed by the event
- **WHEN** the handler `greet` is for `im:avatar`, has the action `im $ev.sender hello`, and is enabled
- **THEN** `enable` succeeds

#### Scenario: Parameter without a type
- **WHEN** `greet` has the action `im $ev.sender $params.message` and no parameter `message`, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `message` and `handler greet param message type`

#### Scenario: A parameter of another type
- **WHEN** `greet` has the parameter `count` of the type `int` and the action `im $ev.sender $params.count`, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `int` and `string`

### Requirement: Enabling a handler
`handler NAME enable` SHALL be answered with an error, and leave the handler disabled, unless: the handler has an action; a handler for `timer` has a pace; every field its tests, pause key and action name exists on its event; every parameter and every global they read exists and, where it is neither a list nor a set, has a value; every test and every command of the action fits its types; and, for every enabled handler of its family, the values of each `pause start` fit the pause key of the handler it names. A parameter the handler does not read SHALL NOT be asked for a value. `enable` on an enabled handler SHALL succeed and say that nothing changed.

#### Scenario: Parameter without a value
- **WHEN** `greet` has the parameter `message` with no value and the action `im $ev.sender $params.message`, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `message` and `handler greet param message set`

#### Scenario: No action
- **WHEN** `greet` has an event and no action and `handler greet enable` is run
- **THEN** the command is answered with an error naming `action`

#### Scenario: Family checked
- **WHEN** `greet` has the pause key `$ev.sender` and `$ev.text`, `greet:pause` has the action `handler greet pause start $ev.to`, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `greet:pause` and the two values of the key

#### Scenario: No such list
- **WHEN** `tp` for `request:tp` has the test `$ev.sender in $globals.trusted`, there is no global `trusted`, and `handler tp enable` is run
- **THEN** the command is answered with an error naming `trusted` and `global trusted type`

#### Scenario: A list without a type
- **WHEN** the global `trusted` has the type `Avatar`, which is no list, `tp` has the test `$ev.sender in $globals.trusted`, and `handler tp enable` is run
- **THEN** the command is answered with an error saying that `trusted` is an `Avatar`, and that the right of `in` is a list or a set

#### Scenario: A timer without a pace
- **WHEN** `hourly` for `timer` has the action `say Still here.` and no pace, and `handler hourly enable` is run
- **THEN** the command is answered with an error naming `handler hourly rate pace`, and after `handler hourly rate pace 1h` it succeeds

#### Scenario: A global without a value
- **WHEN** the global `greeting` of the type `string` was made and never set, `greet` has the action `im $ev.sender $globals.greeting`, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `greeting` and `global greeting set`

#### Scenario: A parameter nothing reads
- **WHEN** `greet` has the parameter `spare` with no value, which neither its filter, its pause key nor its action names, and `handler greet enable` is run
- **THEN** the command succeeds

#### Scenario: A set that holds nothing
- **WHEN** `tp` has the parameter `trusted` of the type `set<Avatar>`, which holds nothing, and the test `$ev.sender in $params.trusted`, and `handler tp enable` is run
- **THEN** the command succeeds, and the test holds for no offer

### Requirement: Changing a handler
The forms `event`, `action`, `filter add`, `filter expression`, `filter remove`, `filter clear`, `pause key` and `pause on` SHALL be answered with an error for an enabled handler, the error naming `disable`. The forms `pause period`, `rate period`, `rate limit` and `rate pace`, and every form of `param`, SHALL work on an enabled handler and apply at once, but for a `param PARAM delete` and a `param PARAM type` that `variables`, "A variable an enabled handler reads", refuses.

#### Scenario: Filter of an enabled handler
- **WHEN** `greet` is enabled and `handler greet filter clear` is run
- **THEN** the command is answered with an error naming `handler greet disable`, and the filter is unchanged

#### Scenario: Value of an enabled handler
- **WHEN** `greet` is enabled and `handler greet param message set Away` is run
- **THEN** the next action of `greet` uses `Away`

#### Scenario: An expression for an enabled handler
- **WHEN** `handler scripts filter expression $ev.sender in $params.balls or $ev.sender.person in $params.trusted` is run while `scripts` is enabled
- **THEN** the command is answered with an error naming `disable`, and the filter is unchanged

#### Scenario: The pace of an enabled handler
- **WHEN** `fall` for `state` is enabled with the pace `1s`, and `handler fall rate pace 10s` is run
- **THEN** the command succeeds, and `fall` is handed its next `state` event no sooner than ten seconds after the one it was last handed

#### Scenario: A set of an enabled handler
- **WHEN** `tp` is enabled with the test `$ev.sender in $params.trusted`, `handler tp param trusted add "John Roe"` is run, and John Roe then offers the avatar a teleport
- **THEN** the command succeeds, and the test holds for his offer

#### Scenario: A parameter made for an enabled handler
- **WHEN** `greet` is enabled and `handler greet param note type string` is run
- **THEN** the command succeeds, `greet` stays enabled, and it has the parameter `note` with no value

### Requirement: Membership tests
`LEFT in LIST` SHALL hold when LEFT equals one of the list's elements, and `LEFT not in LIST` when it equals none. LIST SHALL be `$params.NAME` or `$globals.NAME`, naming a variable that is a list or a set (see `variables`), or `$friends`, `$groups` or `$nearby.avatars`, each of the three alone or with `quick()`, `get()` or `must()` (see "Methods of a list the bot keeps"). A list and a set SHALL be read alike. LEFT SHALL be a value of the type of the list's elements, or of a union that has that type as a member, which equals an element only when it is that member. A word written out as LIST SHALL be refused when the test is written, with an error naming `$params.NAME` and `$globals.NAME`. Anything else on either side, a variable that does not exist and one that is neither a list nor a set SHALL be refused by `enable`.

#### Scenario: A listed avatar
- **WHEN** the parameter `trusted` of the type `set<Avatar>` holds Jane Doe, `tp` for `request:tp` has the test `$ev.sender in $params.trusted`, and Jane Doe and John Roe each offer the avatar a teleport
- **THEN** the test holds for Jane Doe's offer only

#### Scenario: The sender itself, or who answers for it
- **WHEN** `scripts` for `request:script` has the test `$ev.sender.person in $params.trusted` and a script in an object the grid says Jane Doe owns asks for permissions
- **THEN** the test holds, and a test `$ev.sender in $params.trusted` in a handler for `request` does not hold for that request, since an object is no avatar

#### Scenario: Not in
- **WHEN** the parameter `banned` of the type `set<Avatar>` holds John Roe and `tp` has the test `$ev.sender not in $params.banned`
- **THEN** the test holds for Jane Doe's offer and not for John Roe's

#### Scenario: An empty list
- **WHEN** the parameter `trusted` holds nothing
- **THEN** `$ev.sender in $params.trusted` holds for no offer, and `$ev.sender not in $params.trusted` for every offer

#### Scenario: An object of one of the avatar's groups
- **WHEN** `deeded` for `request:script` has the test `$ev.sender.owner in $groups` and a script in an object that one of the avatar's groups owns asks for permissions
- **THEN** the test holds, and it does not hold for an object an avatar owns

#### Scenario: Wrong type
- **WHEN** `tp` has the test `$ev.text in $params.trusted`, the parameter `trusted` has the type `set<Avatar>`, and `handler tp enable` is run
- **THEN** the command is answered with an error naming `string` and `Avatar`

#### Scenario: A value on the right
- **WHEN** `handler tp filter add $ev.sender in $ev.kinds` is run
- **THEN** the command is answered with an error saying that the right of `in` is a parameter or a global that is a list or a set, `$friends`, `$groups` or `$nearby.avatars`

#### Scenario: A kept list with a method
- **WHEN** `tp` for `request:tp` has the test `$ev.sender in $friends.quick()`
- **THEN** the test holds for the offer of Jane Doe, a friend, and not for John Roe's, as `$ev.sender in $friends` does

#### Scenario: Someone who is here
- **WHEN** `here` for `im:avatar` has the test `$ev.sender in $nearby.avatars` and the action `im $ev.sender "come over"`, Jane Doe is in the region with the avatar and John Roe is not, and each sends the avatar a message
- **THEN** Jane Doe receives `come over`, and John Roe receives nothing

#### Scenario: An object is no avatar nearby
- **WHEN** a handler for `im` has the test `$ev.sender not in $nearby.avatars`, the list is ready, and an object in the region sends the avatar a message
- **THEN** the test holds, since an object is no avatar

#### Scenario: A list named by a bare word
- **WHEN** `handler tp filter add $ev.sender in trusted` is run
- **THEN** the command is answered with an error naming `$params.trusted` and `$globals.trusted`, and the filter is unchanged

#### Scenario: A global that two handlers read
- **WHEN** the global `trusted` of the type `set<Avatar>` holds Jane Doe, and `tp` for `request:tp` and `friend` for `request:friend` each have the test `$ev.sender in $globals.trusted`
- **THEN** the test holds for Jane Doe's teleport offer and for her friendship offer, and for neither of John Roe's

#### Scenario: Held twice
- **WHEN** the parameter `trusted` of the type `list<Avatar>` holds Jane Doe twice
- **THEN** `$ev.sender in $params.trusted` holds for her offer, as it does where the list holds her once

### Requirement: Membership of a list of values
When LEFT is a list of values, as `kinds` of a `request` event is and as a parameter or a global that is a list or a set is, `LEFT in LIST` SHALL hold when every value of LEFT is in the list, and `LEFT not in LIST` when none of them is. The values of LEFT SHALL have the list's type. For a LEFT that holds no value both SHALL hold.

#### Scenario: Every permission is listed
- **WHEN** the parameter `harmless` of the type `set<RequestKind>` holds `anim` and `controls`, `scripts` for `request:script` has the test `$ev.permissions in $params.harmless`, and a script asks for permission to trigger animations and to take controls in one request
- **THEN** the test holds

#### Scenario: One permission is not listed
- **WHEN** the same handler is handed the request of a script that asks to trigger animations and to attach
- **THEN** the test does not hold

#### Scenario: Not in is not the opposite
- **WHEN** the parameter `dangerous` holds `attach`, and a script asks to trigger animations and to attach in one request
- **THEN** neither `$ev.permissions in $params.dangerous` nor `$ev.permissions not in $params.dangerous` holds

#### Scenario: Nothing granted
- **WHEN** RLV is off and a handler for `request:script` has the test `$ev.granted in $params.harmless`
- **THEN** the test holds for every script's request, since `granted` holds nothing

#### Scenario: One variable in another
- **WHEN** the parameter `asked` of the type `list<RequestKind>` holds `anim` and `controls`, and the global `harmless` of the type `set<RequestKind>` holds `anim`, `controls` and `camera`
- **THEN** the test `$params.asked in $globals.harmless` holds, and no longer once `handler scripts param asked add attach` is run

### Requirement: A value among a list's values
`LEFT contains RIGHT`, with a list of values as LEFT, an event's or a parameter or a global that is a list or a set, SHALL hold when one of the list's values equals RIGHT, and `LEFT not contains RIGHT` when none does. RIGHT SHALL be written out and read as the type of the list's values, or be a value of that type. `starts` and `ends` SHALL NOT take a list, and a RIGHT of another type SHALL be refused by `enable`.

#### Scenario: A button
- **WHEN** a handler for `dialog:buttons` has the test `$ev.buttons contains Yes`
- **THEN** the test holds for a menu with the buttons `Yes` and `No`, and not for one with `Red` and `Green`

#### Scenario: Letter for letter
- **WHEN** the test is `$ev.buttons contains yes` and the menu has the buttons `Yes` and `No`
- **THEN** the test does not hold

#### Scenario: Part of a label
- **WHEN** the test is `$ev.buttons contains Ye` and the menu has the buttons `Yes` and `No`
- **THEN** the test does not hold, since no button is `Ye`

#### Scenario: Not among them
- **WHEN** a handler for `dialog` has the test `$ev.buttons not contains Cancel`
- **THEN** the test holds for a menu with `Yes` and `No` and for a text box, and not for a menu with `OK` and `Cancel`

#### Scenario: A permission
- **WHEN** a handler for `request:script` has the test `$ev.permissions contains attach`
- **THEN** the test holds for a script that asks to trigger animations and to attach, and not for one that asks to trigger animations only

#### Scenario: A value of another type
- **WHEN** a handler for `request:script` has the test `$ev.permissions contains teleport` and is enabled
- **THEN** `enable` is answered with an error naming `teleport` and `RequestKind`

#### Scenario: Starts takes no list
- **WHEN** a handler for `dialog` has the test `$ev.buttons starts Yes` and is enabled
- **THEN** `enable` is answered with an error naming `$ev.buttons` and `string`

#### Scenario: A set of the handler's own on the left
- **WHEN** `help` for `im` has the parameter `words` of the type `set<string>`, which holds `help` and `hello`, and the test `$params.words contains $ev.text`
- **THEN** the test holds for the message `help` and not for `hi`, as `$ev.text in $params.words` does

### Requirement: The tests of an expression
What this capability, `variables` and `value-lists` say of a handler's tests SHALL hold for the tests of its expressions: `enable` SHALL check each of them as "Enabling a handler" says, an enabled handler SHALL read the variables they name, and a `$` value in one SHALL be read as "Values in a command" says. An expression SHALL be no value: neither a pause key nor a command of an action SHALL take one.

#### Scenario: A field the event does not have
- **WHEN** `scripts` for `request:script` has the expression `$ev.sender in $params.balls or $ev.price == 0` and `handler scripts enable` is run
- **THEN** the command is answered with an error naming `price`

#### Scenario: A list that does not exist
- **WHEN** the expression names `$globals.balls`, and no global `balls` was ever made, and `handler scripts enable` is run
- **THEN** the command is answered with an error naming `balls`

#### Scenario: A list an expression names
- **WHEN** `scripts` is enabled with an expression that names `$globals.balls`, and `global balls delete` is run
- **THEN** the command is answered with an error naming `scripts` and `handler scripts disable`
