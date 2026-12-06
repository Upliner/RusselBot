## MODIFIED Requirements

### Requirement: What a handler can ask the bot
When a handler is handed an event, asked for its next step or given a command, it SHALL be able to ask the bot: the avatar's state (see `bot-events`, "Avatar state"); the bot's own avatar, which it has from the first login on (see `event-handlers`, "The bot's own avatar"); the region an object is known to be in; whether forced RLV movements are followed (see `rlv-commands`, "RLV persist setting"); what RLV says of a teleport, a sit, a ground sit or a stand it means to give; whether an avatar is a friend of the avatar and whether a group is one the avatar is in, each answered with yes, no, or that the bot does not know (see `value-lists`, "A list the bot does not know"); whether the request of a number still waits; and whether the dialog of a number still waits.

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
