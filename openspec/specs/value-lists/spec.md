# value-lists Specification

## Purpose

Defines the lists the bot keeps itself, which the filters of event handlers test against with `in` and `not in`: the avatar's friends, its groups and the avatars nearby. It says how each is looked up, when it is ready, and what a test on a list the bot cannot get gives. The operator's own lists are variables (see `variables`).

## Requirements

### Requirement: Lists the bot keeps
The bot SHALL keep four lists of its own, written with `$`: `$friends`, of the type `Avatar`, the avatar's friends as `friend-list` knows them; `$groups`, of the type `Group`, the groups the avatar is in as `groups` last learned them; `$nearby.avatars`, of the type `Avatar`, the other avatars in the region the avatar is in (see "The avatars nearby"); and `$nearby.objects`, of the type `Object`, the objects around the avatar (see "The objects nearby"). Their elements SHALL be compared by UUID. No command SHALL make, change or show them: they are no variables of `variables`, and are read as lists of the types `list<Avatar>`, `list<Group>` and `list<Object>` are. Each SHALL be a lazy value (see `bot-events`, "Lazy values"): a list that the bot has, or can wait for, or cannot get. A filter SHALL read the elements as they are when the test on the list is read.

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

#### Scenario: An object around the avatar
- **WHEN** a bench stands 5 metres from the avatar, a HUD the avatar does not wear sends it a message from another region, and a handler for `im:object` has the test `$ev.sender in $nearby.objects`
- **THEN** the test holds for a message of the bench and not for the other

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

### Requirement: The elements of a kept list
An element of `$friends` and of `$nearby.avatars` SHALL be an `Avatar` with its UUID and the names the bot has for it when the list is read, each name lazy as in an event. An element of `$groups` SHALL be a `Group` with its UUID and its name, which the bot has with the list. `count()`, `find()` and `find_quick()` of `event-handlers` SHALL read the elements as they are when the value is read, and none where the bot does not know the list then.

#### Scenario: The name of a group
- **WHEN** the avatar is in `Builders`, the grid has listed the avatar's groups, and a handler has the test `${groups.find_quick(name, "Builders")} is not null`
- **THEN** the test holds as the event arrives, and the grid is asked nothing

#### Scenario: A name the bot has
- **WHEN** Jane Doe wrote to the avatar ten minutes ago, is in the region, and a handler has the test `${nearby.avatars.find_quick(name, "Jane Doe")} is not null`
- **THEN** the test holds

#### Scenario: A name the bot does not have
- **WHEN** Sam Poe is a friend whose names the bot has never asked for, and a handler for `im:avatar` has the action `im $ev.sender ${friends.find(uuid, $params.sam).name.get()}`, with Sam Poe's UUID in `sam`
- **THEN** a firing asks the grid for Sam Poe's names, as for the name of an avatar an event carries, and the sender receives `Sam Poe`

#### Scenario: A friendship that ended
- **WHEN** Jane Doe ends the friendship
- **THEN** `${friends.find(name, "Jane Doe")} is null` holds for the next event, and `$friends.count()` is one less

#### Scenario: Read when the value is read
- **WHEN** three other avatars are in the region as a message arrives, Jane Doe leaves, the simulator lists the region without her, and the action of the handler then reads `$nearby.avatars.count()` after a `sleep`
- **THEN** the count is `2`

#### Scenario: A list the bot no longer knows
- **WHEN** the session ends between an event and the reading of `$friends.count()` in the action of its handler
- **THEN** the count is null, and the command that needs it is given up

### Requirement: The order of a kept list
The elements of `$friends`, `$groups` and `$nearby.avatars` SHALL be read in the order of their UUIDs, the lowest first, so that the first of several elements a search matches is the same for as long as the list holds them. The elements of `$nearby.objects` SHALL be read nearest first (see "The elements of the objects nearby").

#### Scenario: Two avatars of one display name
- **WHEN** Jane Doe and John Roe are in the region, both have the display name `JD`, and Jane Doe's UUID is the lower
- **THEN** `${nearby.avatars.find(display_name, JD)}` is Jane Doe for every event, and John Roe once Jane Doe has left the region

#### Scenario: Two objects of one name
- **WHEN** two objects named `Radio box` stand 4 and 12 metres from the avatar, and the UUID of the further is the lower
- **THEN** `${nearby.objects.find(name, "Radio box")}` is the nearer

### Requirement: The names of a kept list
The bot SHALL have a lookup for the names of every element of `$friends`, and one for `$nearby.avatars`. It SHALL be answered at once where the bot has each element's names or knows the grid has none. Otherwise the bot SHALL ask the grid for the names it lacks, as for those the message log wants, and answer the lookup when the last has come. It SHALL have failed where the bot does not know the list, when the session ends while it waits, and when a name has not come within 5 seconds.

#### Scenario: Every name known
- **WHEN** the bot has the names of every avatar in the region and the names of `$nearby.avatars` are looked up
- **THEN** the lookup is answered at once, and the grid is asked nothing

#### Scenario: Some names lacking
- **WHEN** five avatars are in the region, the bot has the names of three, and the names of `$nearby.avatars` are looked up
- **THEN** the bot asks the grid for the names of the other two, once, and the lookup is answered when both have come

#### Scenario: An avatar the grid does not know
- **WHEN** the avatar has a friend whose account is gone, and the grid answers the names of `$friends` with every name but that one, saying that it knows no such avatar
- **THEN** the lookup is answered, that friend has no name, and no `find()` by a name matches it

#### Scenario: A name that does not come
- **WHEN** the grid answers with the names of one of the two avatars and not of the other within 5 seconds
- **THEN** the lookup has failed, and the name that came is one the bot has from then on

#### Scenario: Many friends
- **WHEN** the avatar has 300 friends, the bot has the names of none, and the names of `$friends` are looked up
- **THEN** the bot asks the grid for all 300, in as many requests as it sends that many names in, and the lookup is answered when the last has come

#### Scenario: The next event
- **WHEN** the names of `$friends` were looked up for one event and a second event arrives five minutes later
- **THEN** the lookup is answered at once for the second, and the grid is asked nothing

#### Scenario: A list the bot does not know
- **WHEN** a collar holds `shownearby` and the names of `$nearby.avatars` are looked up
- **THEN** the lookup fails at once, and the grid is asked nothing

#### Scenario: The avatar's groups
- **WHEN** a handler searches `$groups` by `name`
- **THEN** no lookup is made: the names came with the list

### Requirement: The objects nearby
`$nearby.objects` SHALL hold the objects the simulator has described around the avatar, within the distance of the object scan in the region (see `avatar-commands`, "Object scan"): the root prims of objects in the world, which a `scan` of `area-scan` lists without a switch, and the root prims of what the bot's own avatar wears, its HUDs among them. It SHALL hold no child prim, nothing another avatar wears, no avatar, no tree and no grass, and no prim whose place the simulator has not told.

#### Scenario: Objects around the avatar
- **WHEN** a bench stands 3 metres and a lamp 10 metres from the avatar, and the list has been looked up
- **THEN** `$nearby.objects` holds both, and `$nearby.objects.count()` is `2` where the avatar wears nothing

#### Scenario: What the bot's avatar wears
- **WHEN** the avatar wears a radio on its hand and a HUD
- **THEN** the list holds both, the radio with the placement `worn` and the HUD with `hud`, each at the distance `0.0`

#### Scenario: What another avatar wears, and parts
- **WHEN** another avatar wearing a hat stands beside a chair of four linked prims
- **THEN** the list holds the chair by its root prim, and neither the hat, the avatar nor a child prim of the chair

#### Scenario: Further than the object scan reaches
- **WHEN** `scan_distance` is not configured, no distance was raised in the region, and a sign stands 40 metres from the avatar
- **THEN** the list does not hold the sign

### Requirement: When the objects nearby are known
`$nearby.objects` SHALL be ready while there is a session, the avatar is in a region and not on its way out of it, and a lookup of the list (see "The lookup of the objects nearby") has been answered since the avatar entered the region. Otherwise it SHALL be unknown, as a list that is not ready is (see "A list the bot does not know"). Once ready it SHALL be read as the simulator has described the objects when it is read: one it has described since is in it, and one that is gone is not.

#### Scenario: Before anything looked the list up
- **WHEN** the avatar has arrived in a region and no handler has looked the list up there
- **THEN** `$nearby.objects.ready()` is `false`, and `$nearby.objects.quick() is empty` does not hold, though `scan_distance` is configured and the simulator has described objects

#### Scenario: After a lookup
- **WHEN** a filter read `$nearby.objects` for one event and the lookup was answered
- **THEN** `$nearby.objects.ready()` is `true` for every later event until the avatar leaves the region or the session ends

#### Scenario: An object rezzed since
- **WHEN** the list is ready and a box is rezzed 5 metres from the avatar
- **THEN** `$nearby.objects.quick()` holds the box once the simulator has described it, with an empty name until the list is looked up again

#### Scenario: On the way to another region
- **WHEN** a handler for `moved:tp` has the test `$nearby.objects.ready() == false` and the avatar is teleported to another region
- **THEN** the test holds

### Requirement: The lookup of the objects nearby
The lookup of `$nearby.objects` SHALL start the object scan of the region where none has started, SHALL ask the simulator for the properties of the objects of the list it has none for, and SHALL be answered as a `scan` without arguments is (see `area-scan`, "Waiting for the simulator"): once nothing new was described for 3 seconds and every object of the list is named, or 30 seconds after it was made, with what the bot knows then. It SHALL NOT wait for the names of owners.

#### Scenario: The first lookup in a region
- **WHEN** `scan_distance` is not configured, nothing has started the object scan in the region, and a filter reads `$nearby.objects`
- **THEN** the bot starts the scan within 32 metres and asks for the properties of the objects described, and the filter is decided no sooner than 3 seconds and no later than 30 seconds after the event

#### Scenario: A second lookup
- **WHEN** the list was looked up a minute ago and nothing around the avatar has changed
- **THEN** a filter that reads `$nearby.objects` is decided within a second, and the simulator is asked for no properties

#### Scenario: A simulator that does not finish
- **WHEN** the simulator gives no properties for one object within 30 seconds
- **THEN** the lookup is answered then, the object is in the list with an empty name, and the operator log has a line saying that the simulator did not finish

#### Scenario: Not for the owners' names
- **WHEN** the objects of the list belong to avatars whose names the bot does not have
- **THEN** the lookup is answered without the name service being asked, and the `name` of an owner is looked up when a handler reads it

### Requirement: A lookup of the objects nearby that fails
A lookup of the objects nearby SHALL have failed without a session, while the avatar is in no region or on its way out of one, and when the avatar leaves the region or the session ends while it waits. What it found SHALL hold for one stay in a region: after an arrival the list is looked up anew.

#### Scenario: Teleported away while waiting
- **WHEN** a filter waits for `$nearby.objects` and the avatar is teleported to another region
- **THEN** the lookup has failed, with the reason that the avatar left the region

#### Scenario: The next region
- **WHEN** the list was looked up in one region and the avatar has arrived in another
- **THEN** a filter that reads `$nearby.objects` there looks it up anew, and the objects of the region it left are in no list

#### Scenario: No session
- **WHEN** a handler for `session:lost` reads `$nearby.objects`
- **THEN** the lookup fails at once

#### Scenario: After a teleport in an action
- **WHEN** a handler whose filter read `$nearby.objects` has the commands `tp Welcome` and `touch ${nearby.objects.find(name, Bell)}`, and the avatar has arrived in `Welcome`
- **THEN** the second command looks the list up in `Welcome`, and the bell it touches is one of that region

### Requirement: The objects within a distance
The bot SHALL have a lookup of the objects nearby within a distance of 1 to 1024 metres, which `scan(DISTANCE)` of `event-handlers` reads. A distance beyond that of the object scan in the region SHALL raise it as a `scan` command with that distance does (see `area-scan`, "Scan distance"); a shorter one SHALL only shorten the list. The lookup SHALL be answered as that of the list is, for the objects within the distance. A distance out of that range SHALL fail it at once.

#### Scenario: Further than the object scan reaches
- **WHEN** `scan_distance` is not configured, the list was looked up, and a handler reads `${nearby.objects.scan(96).count()}` while a sign stands 80 metres away
- **THEN** the bot asks the simulator to describe objects within 96 metres, the count has the sign in it, and `$nearby.objects` holds it until the avatar leaves the region

#### Scenario: Shorter than the object scan reaches
- **WHEN** `scan_distance = 64` is configured and a handler reads `${nearby.objects.scan(10).count()}`
- **THEN** only the objects within 10 metres are counted, properties are asked for those only, and the simulator is still asked to describe objects within 64 metres

#### Scenario: The same distance again
- **WHEN** `${nearby.objects.scan(96)}` was read a minute ago and is read for another event
- **THEN** the lookup is answered within a second

#### Scenario: No distance
- **WHEN** a handler has the parameter `reach` of the type `int` with the value `0` and reads `${nearby.objects.scan($params.reach).count()}`
- **THEN** the lookup fails at once, saying that a distance is from 1 to 1024 metres, and nothing is asked of the simulator

### Requirement: The elements of the objects nearby
An element of `$nearby.objects` SHALL be an `Object` with its `uuid`, the `name` the simulator gave, empty where it gave none, its `owner` as the simulator gave it, an `Avatar` or a `Group`, and its `placement` and `distance`, both ready (see `bot-events`, "Placement and distance of an object"). The elements SHALL be read as they are when the value is read, nearest first and in the order of their UUIDs where two are equally far.

#### Scenario: The nearest of two
- **WHEN** two objects named `Radio box` stand 4 and 12 metres from the avatar
- **THEN** `${nearby.objects.find(name, "Radio box")}` is the one 4 metres away

#### Scenario: After the avatar moved
- **WHEN** the avatar walks so that the other `Radio box` is the nearer, and the search is read for a later event
- **THEN** it gives that one, and its `distance` is the distance from where the avatar is then

#### Scenario: The owner
- **WHEN** Jane Doe's bench is in the list and a handler reads `${nearby.objects.find(name, Bench).owner.name}`
- **THEN** the owner is the `Avatar` of Jane Doe's UUID, and her name is looked up as that of any avatar

#### Scenario: A group's object
- **WHEN** a sign deeded to a group is in the list
- **THEN** its `owner` is the `Group` of that UUID
