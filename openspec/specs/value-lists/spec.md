# value-lists Specification

## Purpose

Lets the operator keep named lists of values that the filters of event handlers test against with `in` and `not in`, and defines the lists the bot keeps itself: the avatar's friends and its groups.

## Requirements

### Requirement: List command
The control socket SHALL accept the command `list`. With no argument it SHALL answer with the lists. Otherwise its first argument SHALL be a list's name, followed by one of the forms `type TYPE`, `add VALUE...`, `remove VALUE...`, `clear`, `show` and `delete`. A command with no form, an unknown form or arguments its form does not take SHALL be answered with an error that names the forms, and SHALL change nothing.

#### Scenario: Unknown form
- **WHEN** `rslbot ctl list trusted append "Jane Doe"` is run
- **THEN** the command exits with status 1 with a text that lists the forms of `list`

#### Scenario: No form
- **WHEN** `rslbot ctl list trusted` is run
- **THEN** the command exits with status 1 and nothing is changed

### Requirement: Where the list command works
The `list` command SHALL be carried out whether or not the bot is in a region. It SHALL NOT be refused by any RLV restriction and SHALL NOT be the command that `rlv mode override` exempts. It SHALL be accepted through every interface that takes commands, and SHALL be answered by the handlers of `event-handlers`. Every change SHALL be written to the operator log. No list SHALL be saved: a restarted bot has the lists its startup script makes.

#### Scenario: Between logins
- **WHEN** the bot is between logins and `rslbot ctl list trusted add "Jane Doe"` is run
- **THEN** the command exits with status 0

#### Scenario: Through XMPP
- **WHEN** an owner sends `list trusted show` to the control contact
- **THEN** the owner receives the list's type and its elements

#### Scenario: Override kept
- **WHEN** `rlv mode override` is in force and `rslbot ctl list` is run
- **THEN** the override is still in force after it

#### Scenario: Not saved
- **WHEN** `rslbot ctl list trusted add "John Roe"` is run and the bot is restarted with the same config
- **THEN** the list `trusted` is as the startup script makes it

#### Scenario: A bot without handlers
- **WHEN** a bot is made with an empty list of handlers and is given the command `list`
- **THEN** the command is answered with an error naming `list`

### Requirement: Making and naming a list
`list NAME type TYPE` and `list NAME add VALUE...` SHALL make the list NAME when there is none. Every other form SHALL be answered with an error for a NAME that names no list. A name SHALL be 1 to 32 letters, digits, `_` and `-`.

#### Scenario: Made by its type
- **WHEN** `rslbot ctl list trusted type Avatar` is run and there is no list `trusted`
- **THEN** there is an empty list `trusted` of the type `Avatar`

#### Scenario: No such list
- **WHEN** `rslbot ctl list trusted show` is run and there is no list `trusted`
- **THEN** the command exits with status 1 with a text that names `trusted` and `list trusted type`

#### Scenario: Bad name
- **WHEN** `rslbot ctl list '$friends' add "Jane Doe"` is run
- **THEN** the command exits with status 1 with a text that says what a name is made of

### Requirement: Type of a list
A list SHALL have a type, `any` until `list NAME type TYPE` sets one. TYPE SHALL be `string`, `int`, `bool`, `uuid`, `duration`, `amount`, an enum of `bot-events`, `Avatar`, `Object`, `Group`, `Experience` or `any`. The type SHALL change only while the list is empty: for a list with elements, a TYPE other than the one it has SHALL be answered with an error naming `clear`.

#### Scenario: Type set
- **WHEN** `rslbot ctl list harmless type RequestKind` is run
- **THEN** `list harmless show` gives the type `RequestKind`

#### Scenario: Fixed while it has elements
- **WHEN** the list `trusted` of the type `Avatar` holds Jane Doe and `rslbot ctl list trusted type Group` is run
- **THEN** the command exits with status 1 with a text that names `list trusted clear`, and the type is unchanged

#### Scenario: No such type
- **WHEN** `rslbot ctl list trusted type time` is run
- **THEN** the command exits with status 1 with a text that lists the types a list may have

### Requirement: Adding values
`list NAME add VALUE...` SHALL read every VALUE as the list's type and add those the list does not hold yet, in the order given. A list of the type `any` SHALL keep each word as text. When one VALUE does not read as the type, the command SHALL be answered with an error naming it and the type, and SHALL add nothing. The answer SHALL say how many values were added and how many the list holds.

#### Scenario: Two avatars
- **WHEN** `rslbot ctl list trusted add "Jane Doe" 11111111-2222-3333-4444-555555555555` is run on the empty list `trusted` of the type `Avatar`
- **THEN** the list holds the avatar named Jane Doe and the avatar of that UUID, and the answer says that 2 were added

#### Scenario: A value that does not read
- **WHEN** `rslbot ctl list harmless add anim dance` is run on the list `harmless` of the type `RequestKind`
- **THEN** the command exits with status 1 with a text that names `dance` and `RequestKind`, and `anim` is not added either

#### Scenario: Added twice
- **WHEN** `rslbot ctl list harmless add anim` is run and the list holds `anim` already
- **THEN** the list holds `anim` once, and the answer says that nothing was added

### Requirement: Written forms of a list's values
A value SHALL be written for a list as it is written on the right of `==` in a filter test (see `event-handlers`, "Filter tests"): an `Avatar` as a UUID or a name, an `Object`, a `Group` and an `Experience` as a UUID, an enum as one of its names. An avatar added by name SHALL be kept as that name and SHALL NOT be looked up on the grid. An avatar by name and the same avatar by UUID SHALL be two elements.

#### Scenario: Name before the first login
- **WHEN** the startup script has `list trusted type Avatar` and `list trusted add jane.doe` at its head
- **THEN** both are carried out before the first login, and the list holds the avatar named Jane Doe

#### Scenario: A group by name
- **WHEN** `rslbot ctl list clubs add Builders` is run on the list `clubs` of the type `Group`
- **THEN** the command exits with status 1 with a text that says a group is written as its UUID

### Requirement: Removing values and clearing
`list NAME remove VALUE...` SHALL read every VALUE as `add` does and remove the elements written the same: a UUID removes the element of that UUID, and a name the element of that name. It SHALL answer with how many it removed, and a VALUE the list does not hold SHALL NOT be an error. `list NAME clear` SHALL remove every element and keep the list and its type.

#### Scenario: Removed by name
- **WHEN** the list `trusted` holds the avatar named Jane Doe and `rslbot ctl list trusted remove jane.doe` is run
- **THEN** the list is empty and the answer says that 1 was removed

#### Scenario: Not in the list
- **WHEN** `rslbot ctl list trusted remove "John Roe"` is run and the list does not hold him
- **THEN** the command exits with status 0 and says that nothing was removed

#### Scenario: Cleared
- **WHEN** `rslbot ctl list trusted clear` is run on the list of the type `Avatar` with two elements
- **THEN** the list is empty and its type is still `Avatar`

### Requirement: Showing lists
`list` with no argument SHALL answer with one line for each list, in the order they were made: its name, its type and how many elements it holds. `list NAME show` SHALL answer with the list's type and its elements, one on a line, in the order they were added. Neither SHALL change anything.

#### Scenario: The lists
- **WHEN** the lists `trusted` and `harmless` exist and `rslbot ctl list` is run
- **THEN** the answer has two lines, `trusted` first

#### Scenario: No lists
- **WHEN** no list exists and `rslbot ctl list` is run
- **THEN** the command exits with status 0 and says that there are none

#### Scenario: One list
- **WHEN** the list `trusted` of the type `Avatar` holds Jane Doe by name and one avatar by UUID, and `rslbot ctl list trusted show` is run
- **THEN** the answer gives `Avatar`, then the name, then the UUID

### Requirement: A list an enabled handler names
`list NAME delete` SHALL remove the list. While an enabled handler has a filter test that names the list, `delete` and a `type` that would change its type SHALL be answered with an error naming the handler and `handler NAME disable`. `add`, `remove` and `clear` SHALL work at any time, and a filter SHALL read the list as it is when the test on it is read: when the event arrives, or later where the filter waits for a lookup first (see `event-handlers`, "A filter that waits").

#### Scenario: Deleted
- **WHEN** no enabled handler names the list `trusted` and `rslbot ctl list trusted delete` is run
- **THEN** `rslbot ctl list trusted show` exits with status 1 after it

#### Scenario: In use
- **WHEN** the enabled handler `tp` has the test `$ev.sender in trusted` and `rslbot ctl list trusted delete` is run
- **THEN** the command exits with status 1 with a text that names `tp` and `handler tp disable`, and the list is kept

#### Scenario: Changed while in use
- **WHEN** the enabled handler `tp` has the test `$ev.sender in trusted`, `rslbot ctl list trusted add "John Roe"` is run, and John Roe then offers the avatar a teleport
- **THEN** the test holds for his offer

### Requirement: Lists the bot keeps
The bot SHALL keep three lists of its own, written with `$`: `$friends`, of the type `Avatar`, the avatar's friends as `friend-list` knows them; `$groups`, of the type `Group`, the groups the avatar is in as `groups` last learned them; and `$nearby.avatars`, of the type `Avatar`, the other avatars in the region the avatar is in (see "The avatars nearby"). Their elements SHALL be compared by UUID. The `list` command SHALL NOT make, change or show them: a name with `$` is no list's name. Each SHALL be a lazy value (see `bot-events`, "Lazy values"): a list that the bot has, or can wait for, or cannot get. A filter SHALL read the elements as they are when the test on the list is read.

#### Scenario: A friend
- **WHEN** Jane Doe is a friend of the avatar and a handler for `request:tp` has the test `$ev.sender in $friends`
- **THEN** the test holds for her teleport offer and not for John Roe's, who is no friend

#### Scenario: A friendship that ended
- **WHEN** Jane Doe ends the friendship and then offers the avatar a teleport
- **THEN** the test `$ev.sender in $friends` does not hold for the offer

#### Scenario: A group of the avatar
- **WHEN** the avatar is in the group `Builders` and a handler for `request:group` has the test `$ev.group not in $groups`
- **THEN** the test does not hold for an invitation into `Builders`

#### Scenario: An avatar in the region
- **WHEN** Jane Doe is in the region with the avatar, John Roe is in another region, and a handler for `im:avatar` has the test `$ev.sender in $nearby.avatars`
- **THEN** the test holds for a message of Jane Doe and not for one of John Roe

### Requirement: A list the bot does not know
`$groups` SHALL be ready once the grid has listed the avatar's groups since the login, and `$friends` whenever there is a session. A list that is not ready SHALL be unknown: `$groups` from a login until the grid has listed the avatar's groups, and `$friends` and `$groups` both while there is no session. `event-handlers`, "Methods of a list the bot keeps", says how a handler reads one, and "A membership test that cannot be decided" what a test on an unknown list does.

#### Scenario: Groups not listed yet
- **WHEN** an invitation arrives after a login and before the grid has listed the avatar's groups
- **THEN** `$groups` is not ready, and neither `$ev.group in $groups.quick()` nor `$ev.group not in $groups.quick()` holds for it

#### Scenario: Friends from the login on
- **WHEN** a login has succeeded and the grid has not listed the avatar's groups yet
- **THEN** `$friends.ready()` is `true` and `$groups.ready()` is `false`

#### Scenario: Groups once they are listed
- **WHEN** the grid has listed the avatar's groups
- **THEN** `$groups.ready()` is `true` until the session ends

### Requirement: The lookup behind a list the bot keeps
The lookup of `$groups` SHALL wait for the list of the avatar's groups that the grid sends after a login, and SHALL ask the grid nothing. `$friends` SHALL have nothing to wait for. Either lookup SHALL have failed when there is no session and when the session ends while it waits, and that of `$groups` when the list has not come within 5 seconds, the time `bot-events`, "Lookups behind a lazy value", gives every lookup.

#### Scenario: The list comes
- **WHEN** a handler for `request:group` has the test `$ev.group not in $groups`, an invitation into `Builders` arrives before the grid has listed the avatar's groups, and the list comes a second later with `Builders` in it
- **THEN** the test is decided when the list has come, and does not hold

#### Scenario: The list does not come
- **WHEN** the grid does not list the avatar's groups within 5 seconds of the invitation
- **THEN** the lookup has failed, and the test does not hold

#### Scenario: No session
- **WHEN** a handler's test on `$friends` is read while there is no session
- **THEN** the lookup fails at once, and nothing is waited for

#### Scenario: Nothing asked
- **WHEN** a filter waits for `$groups`
- **THEN** the bot sends the grid nothing for it

### Requirement: A kept list is looked up once for an event
What the lookup of a list the bot keeps came to SHALL hold for every later reading of that list for the same event, by any handler: a list that came SHALL NOT be waited for again, and a lookup that failed SHALL NOT be made again. Readers that wait for one list at one time SHALL wait for one lookup. A later event SHALL find the list ready once the grid has listed it.

#### Scenario: Two handlers, one wait
- **WHEN** two handlers for `request:group` each have a test on `$groups` and an invitation arrives before the grid has listed the avatar's groups
- **THEN** both are decided when the list comes

#### Scenario: Failed once
- **WHEN** a handler has the expression `$ev.group in $groups or $ev.group not in $groups` and the lookup of `$groups` fails for an invitation
- **THEN** the second test does not hold at once, the list is not waited for again, and the operator log has one line for the failed lookup

#### Scenario: Ready the next time
- **WHEN** the lookup of `$groups` failed for one invitation, the grid lists the groups after that, and a second invitation arrives
- **THEN** the test on `$groups` is decided at once for the second

### Requirement: The avatars nearby
`$nearby.avatars` SHALL hold every avatar in the region the bot's avatar is in, other than the bot's own: those the simulator's list of the region's avatars names and those it has described, which are the avatars `scan avatars` of `avatar-scan` lists without a distance. It SHALL hold them as the simulator last told, however far from the avatar they are, and SHALL NOT hold an avatar in another region.

#### Scenario: Far away in the region
- **WHEN** Jane Doe stands 200 metres from the avatar in the same region, and a handler for `im:avatar` has the test `$ev.sender in $nearby.avatars`
- **THEN** the test holds for her message

#### Scenario: Someone who left
- **WHEN** Jane Doe leaves the region, the simulator lists the region's avatars without her, and she then sends the avatar a message
- **THEN** the test `$ev.sender in $nearby.avatars` does not hold for the message, and `$ev.sender not in $nearby.avatars` does

#### Scenario: Nobody else in the region
- **WHEN** the simulator has listed the region's avatars and the list names none but the bot's own
- **THEN** `$ev.sender not in $nearby.avatars` holds for every message of an avatar, and `$ev.sender in $nearby.avatars` for none

#### Scenario: The bot's own avatar
- **WHEN** a handler has the test `$me not in $nearby.avatars` and the list is ready
- **THEN** the test holds

### Requirement: When the avatars nearby are known
`$nearby.avatars` SHALL be ready while there is a session, the avatar is in a region and not on its way out of it, the simulator has listed the region's avatars since the avatar entered it, and RLV hides none of the list (see `rlv-restrictions`, "The avatars nearby as a list"). Otherwise it SHALL be unknown, as a list that is not ready is (see "A list the bot does not know"). A list from the simulator that names no avatar is a list.

#### Scenario: After an arrival
- **WHEN** the avatar has arrived in a region and the simulator has not listed its avatars yet
- **THEN** `$nearby.avatars.ready()` is `false`, and neither `$ev.sender in $nearby.avatars.quick()` nor `$ev.sender not in $nearby.avatars.quick()` holds for a message that arrives then

#### Scenario: Once the simulator has listed them
- **WHEN** the simulator has listed the avatars of the region the avatar is in
- **THEN** `$nearby.avatars.ready()` is `true` until the avatar leaves the region or the session ends

#### Scenario: On the way to another region
- **WHEN** a handler for `moved:tp` has the test `$nearby.avatars.ready() == false` and the avatar is teleported to another region
- **THEN** the test holds: the avatars of the region the avatar leaves are not read

#### Scenario: No session
- **WHEN** a handler for `session:lost` has the test `$nearby.avatars.ready() == false`
- **THEN** the test holds

### Requirement: The lookup of the avatars nearby
The lookup of `$nearby.avatars` SHALL wait for the simulator's first list of the avatars of the region the avatar is in or arrives in, and SHALL ask the simulator nothing. It SHALL have failed when there is no session, when the session ends while it waits, when RLV hides the list, be that at once or once the list has come, and when the list has not come within 5 seconds. What it found SHALL hold for one region: after an arrival the list is waited for again.

#### Scenario: The list comes
- **WHEN** `here` for `im:avatar` has the test `$ev.sender not in $nearby.avatars`, Jane Doe's message arrives after an arrival and before the simulator has listed the region's avatars, and the list comes a second later with Jane Doe in it
- **THEN** the test is decided when the list has come, and does not hold

#### Scenario: The list does not come
- **WHEN** the simulator does not list the region's avatars within 5 seconds of the message
- **THEN** the lookup has failed, the test does not hold, and the operator log has a line with `here`, `$nearby.avatars` and the time limit

#### Scenario: Hidden by RLV
- **WHEN** a collar holds `shownearby` and Jane Doe's message arrives
- **THEN** the lookup fails at once, nothing is waited for, the test does not hold, and the operator log has a line with `here`, `$nearby.avatars` and `shownearby`

#### Scenario: Nothing asked
- **WHEN** a filter waits for `$nearby.avatars`
- **THEN** the bot sends the simulator nothing for it

#### Scenario: The next region
- **WHEN** the test was decided for a message in one region, the avatar is teleported to another region two seconds later, and a second message arrives there before the simulator has listed that region's avatars
- **THEN** the filter waits for that region's list, and the second message is decided by it

#### Scenario: Ready the next time
- **WHEN** the lookup failed for one message for want of the simulator's list, the list comes after that, and a second message arrives
- **THEN** the test is decided at once for the second
