## MODIFIED Requirements

### Requirement: Looking a value up
A handler SHALL be able to have the bot look up the names of an avatar, the name of a group, the name of an experience and the owner of an object, as `bot-events`, "Lookups behind a lazy value", says, and the lists of the avatar's friends, of its groups and of the avatars nearby, as `value-lists`, "The lookup behind a list the bot keeps" and "The lookup of the avatars nearby", say, the names of every friend and of every avatar nearby, as `value-lists`, "The names of a kept list", says, and an avatar by a name, as `bot-events`, "The lookup of an avatar", says; by a UUID it has the bot look up the avatar's names. It SHALL be able to have the bot look up a group by a name too, as `bot-events`, "The lookup of a group", says; by a UUID it has the bot look up the group's name. It SHALL be able to have the bot look up the objects nearby, as far as the object scan reaches or within a distance, and an object by its UUID, as `value-lists`, "The lookup of the objects nearby" and "The objects within a distance", and `bot-events`, "The lookup of an object", say. It SHALL be able to have the bot look an object nearby up by a name and by a UUID, as far as the object scan reaches or within a distance, as `bot-events`, "The lookup of an object nearby", says, and SHALL be given the object as the bot has it when it asks for it. Asked what has come of a lookup, the bot SHALL say the value, or of a list and of the names of a list that the bot has them, that there is none, or that it is still asking. The bot SHALL ask the grid once for a value that several handlers have it look up, and SHALL ask the handlers for their next step when a lookup has been answered or has failed.

#### Scenario: A name looked up for a handler
- **WHEN** a handler has the bot look up the names of an avatar it knows by UUID, and the grid answers
- **THEN** the handler is asked for its next step, and is told the legacy name and the display name

#### Scenario: Still asking
- **WHEN** a handler asks what has come of a lookup the grid has not answered yet
- **THEN** it is told that the bot is still asking

#### Scenario: Failed
- **WHEN** the grid has not answered a lookup within 5 seconds
- **THEN** the handler is asked for its next step, and is told that there is no value

#### Scenario: Known already
- **WHEN** a handler has the bot look up the names of an avatar whose names the bot has
- **THEN** it is told the names without the grid being asked

#### Scenario: The groups looked up for a handler
- **WHEN** a handler has the bot look the avatar's groups up after a login and before the grid has listed them, and the list comes
- **THEN** the handler is asked for its next step, is told that the bot has the list, and is told yes or no when it then asks whether a group is one of the avatar's

#### Scenario: Friends without a session
- **WHEN** a handler has the bot look the avatar's friends up while there is no session
- **THEN** it is told that there is no value, without a wait

#### Scenario: The avatars nearby looked up for a handler
- **WHEN** a handler has the bot look the avatars nearby up after an arrival and before the simulator has listed the region's avatars, and the list comes
- **THEN** the handler is asked for its next step, is told that the bot has the list, and is told yes or no when it then asks whether an avatar is in the region

#### Scenario: The avatars nearby under a restriction
- **WHEN** a collar holds `shownearby` and a handler has the bot look the avatars nearby up
- **THEN** it is told that there is no value, without a wait

#### Scenario: The names of the avatars nearby looked up for a handler
- **WHEN** a handler has the bot look up the names of the avatars nearby while the bot lacks Jane Doe's, and the grid answers
- **THEN** the handler is asked for its next step, is told that the bot has the names, and is given Jane Doe with her names when it then asks for the avatars in the region

#### Scenario: Names that do not come
- **WHEN** the grid has not answered for a name of a friend within 5 seconds
- **THEN** the handler is asked for its next step, and is told that there is no value

#### Scenario: An avatar looked up by name for a handler
- **WHEN** a handler has the bot look up the avatar named `jane doe`, the bot has never heard of her, and the grid's search answers
- **THEN** the handler is asked for its next step, and is told Jane Doe with her UUID and her name

#### Scenario: Nobody of that name
- **WHEN** a handler has the bot look up the avatar named `nobody here` and the grid's search finds none of that name
- **THEN** the handler is asked for its next step, and is told that there is no value

#### Scenario: A group looked up by name for a handler
- **WHEN** a handler has the bot look up the group named `builders`, the bot has never heard of it, and the grid's search answers with `Builders`
- **THEN** the handler is asked for its next step, and is told `Builders` with its UUID and its name

#### Scenario: No group of that name
- **WHEN** a handler has the bot look up the group named `no such club` and the grid's search finds none
- **THEN** the handler is asked for its next step, and is told that there is no value

#### Scenario: The objects nearby looked up for a handler
- **WHEN** a handler has the bot look the objects nearby up in a region where nothing has started the object scan, and the simulator describes and names a bench
- **THEN** the handler is asked for its next step once the surroundings have settled, is told that the bot has the list, and is given the bench with its name, its placement and its distance when it then asks for the objects nearby

#### Scenario: An object looked up by its UUID for a handler
- **WHEN** a handler has the bot look up an object by its UUID and the simulator has described it 5 metres from the avatar
- **THEN** it is told the placement `in_world` and the distance without a wait

#### Scenario: An object that is not around
- **WHEN** a handler has the bot look up an object by a UUID the simulator describes no object of, and the surroundings settle
- **THEN** the handler is asked for its next step, and is told that there is no value

#### Scenario: An object nearby looked up by its name for a handler
- **WHEN** a handler has the bot look up the object named `radio box` in a region where nothing has started the object scan, and the simulator describes and names `Radio box` 4 metres away
- **THEN** the handler is asked for its next step when the box is named, is told that the bot has the object, and is given the box with its UUID, its name, its placement and its distance when it then asks for the object of that name

#### Scenario: An object nearby looked up by its UUID for a handler
- **WHEN** a handler has the bot look up a child prim by its UUID and the simulator has described it and given its properties
- **THEN** it is told without a wait that the bot has the object, and is given it with the child prim's name

#### Scenario: No object of the name
- **WHEN** a handler has the bot look up the object named `No such thing` and the list is complete without one
- **THEN** the handler is asked for its next step, and is told that there is no value
