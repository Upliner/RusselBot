# Spec Delta

## MODIFIED Requirements

### Requirement: What a handler can ask the bot
When a handler is handed an event, asked for its next step or given a command, it SHALL be able to ask the bot: the avatar's state (see `bot-events`, "Avatar state"); the bot's own avatar, which it has from the first login on (see `event-handlers`, "The bot's own avatar"); the region an object is known to be in; whether forced RLV movements are followed (see `rlv-commands`, "RLV persist setting"); what RLV says of a teleport, a sit, a ground sit or a stand it means to give; whether an avatar is a friend of the avatar, whether a group is one the avatar is in and whether an avatar is in the region with the avatar, each answered with yes, no, or that the bot does not know (see `value-lists`, "A list the bot does not know" and "When the avatars nearby are known"); how many friends the avatar has, how many groups it is in and how many other avatars are in the region with it, each answered with the number, or that the bot does not know while it does not know that list; the friends, the groups and the other avatars in the region themselves, each as `value-lists`, "The elements of a kept list" and "The order of a kept list", give them, or that the bot does not know that list; what has come of a lookup it had the bot make (see "Looking a value up"); whether the request of a number still waits; and whether the dialog of a number still waits.

#### Scenario: State without an event
- **WHEN** a handler is given the command `persist cur cur` while the avatar sits on a prim
- **THEN** it reads the avatar's region, position and seat from the bot

#### Scenario: No state
- **WHEN** a handler asks for the avatar's state while there is no session
- **THEN** it is told that the avatar has none

#### Scenario: A friend
- **WHEN** Jane Doe is a friend of the avatar and a handler that is handed her teleport offer asks whether she is one
- **THEN** it is told yes, and no for John Roe, who is no friend

#### Scenario: Groups not known
- **WHEN** a handler asks whether a group is one of the avatar's after a login and before the grid has listed the groups
- **THEN** it is told that the bot does not know

#### Scenario: A request that was answered
- **WHEN** request 7 was accepted and a handler then asks whether request 7 waits
- **THEN** it is told that it does not

#### Scenario: Its own avatar
- **WHEN** a handler asks for the bot's own avatar after a login, and again after that session was lost
- **THEN** it is told the avatar's UUID and name both times

#### Scenario: No avatar before the first login
- **WHEN** a handler asks for the bot's own avatar before any login has succeeded
- **THEN** it is told that the bot does not know it yet

#### Scenario: A dialog that was answered
- **WHEN** dialog 6 was answered and a handler then asks whether dialog 6 waits
- **THEN** it is told that it does not, and that dialog 7, which a script has just sent, does

#### Scenario: Someone in the region
- **WHEN** Jane Doe is in the region with the avatar, the simulator has listed the region's avatars, and a handler that is handed her message asks whether she is in the region
- **THEN** it is told yes, and no for John Roe, who is in another region

#### Scenario: The region not listed yet
- **WHEN** a handler asks whether an avatar is in the region after an arrival and before the simulator has listed the region's avatars
- **THEN** it is told that the bot does not know

#### Scenario: Hidden by RLV
- **WHEN** a collar holds `shownearby` and a handler asks whether Jane Doe, who is in the region, is in it
- **THEN** it is told that the bot does not know

#### Scenario: Alone in the region
- **WHEN** the simulator has listed the region's avatars, the list names none but the bot's own, and a handler asks how many other avatars are in the region
- **THEN** it is told none, and one once Jane Doe has arrived and the simulator has listed her

#### Scenario: How many friends
- **WHEN** the avatar has the friends Jane Doe and John Roe and a handler asks how many friends it has
- **THEN** it is told two

#### Scenario: How many, not known
- **WHEN** a handler asks how many groups the avatar is in after a login and before the grid has listed the groups, how many friends it has while there is no session, or how many avatars are in the region while a collar holds `shownearby`
- **THEN** it is told that the bot does not know

#### Scenario: The friends themselves
- **WHEN** the avatar has the friends Jane Doe, whose names the bot has, and Sam Poe, whose names it has not, and a handler asks for the friends
- **THEN** it is given the two in the order of their UUIDs, Jane Doe with her names and Sam Poe with his UUID alone

#### Scenario: The groups themselves
- **WHEN** the avatar is in `Builders` and the grid has listed the avatar's groups, and a handler asks for the groups
- **THEN** it is given `Builders` with its UUID and its name

#### Scenario: The lists themselves, not known
- **WHEN** a handler asks for the groups after a login and before the grid has listed them, for the friends while there is no session, or for the avatars in the region while a collar holds `shownearby`
- **THEN** it is told that the bot does not know

### Requirement: Looking a value up
A handler SHALL be able to have the bot look up the names of an avatar, the name of a group, the name of an experience and the owner of an object, as `bot-events`, "Lookups behind a lazy value", says, and the lists of the avatar's friends, of its groups and of the avatars nearby, as `value-lists`, "The lookup behind a list the bot keeps" and "The lookup of the avatars nearby", say, and the names of every friend and of every avatar nearby, as `value-lists`, "The names of a kept list", says. Asked what has come of a lookup, the bot SHALL say the value, or of a list and of the names of a list that the bot has them, that there is none, or that it is still asking. The bot SHALL ask the grid once for a value that several handlers have it look up, and SHALL ask the handlers for their next step when a lookup has been answered or has failed.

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
