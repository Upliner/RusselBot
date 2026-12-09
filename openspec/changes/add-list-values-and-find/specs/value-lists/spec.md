# Spec Delta

## ADDED Requirements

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
The elements of a list the bot keeps SHALL be read in the order of their UUIDs, the lowest first, so that the first of several elements a search matches is the same for as long as the list holds them.

#### Scenario: Two avatars of one display name
- **WHEN** Jane Doe and John Roe are in the region, both have the display name `JD`, and Jane Doe's UUID is the lower
- **THEN** `${nearby.avatars.find(display_name, JD)}` is Jane Doe for every event, and John Roe once Jane Doe has left the region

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
