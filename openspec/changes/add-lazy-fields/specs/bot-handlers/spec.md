## MODIFIED Requirements

### Requirement: The event as a handler gets it
A handler SHALL be handed an event as typed values: which event it is, when the bot learned of it, and each of its fields with the type `bot-events` gives it. An optional field SHALL be told apart from one that has a value. A lazy field (see `bot-events`, "Lazy values") SHALL be handed over as what it is ready with as the event fires, or as having no value.

#### Scenario: Fields of an instant message
- **WHEN** Jane Doe sends the avatar `hi` and a handler that wants `im` is handed the event
- **THEN** the handler reads that the event is `im:avatar`, that its sender is the avatar Jane Doe, and that its text is `hi`

#### Scenario: An absent field
- **WHEN** a handler is handed the `state` event of a login
- **THEN** it reads that `old` has no value

### Requirement: What a handler can ask the bot
When a handler is handed an event, asked for its next step or given a command, it SHALL be able to ask the bot: the avatar's state (see `bot-events`, "Avatar state"); the bot's own avatar, which it has from the first login on (see `event-handlers`, "The bot's own avatar"); the region an object is known to be in; whether forced RLV movements are followed (see `rlv-commands`, "RLV persist setting"); what RLV says of a teleport, a sit, a ground sit or a stand it means to give; whether an avatar is a friend of the avatar and whether a group is one the avatar is in, each answered with yes, no, or that the bot does not know (see `value-lists`, "A list the bot does not know"); what has come of a lookup it had the bot make (see "Looking a value up"); whether the request of a number still waits; and whether the dialog of a number still waits.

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

## ADDED Requirements

### Requirement: Looking a value up
A handler SHALL be able to have the bot look up the names of an avatar, the name of a group, the name of an experience and the owner of an object, as `bot-events`, "Lookups behind a lazy value", says. Asked what has come of a lookup, the bot SHALL say the value, that there is none, or that it is still asking. The bot SHALL ask the grid once for a value that several handlers have it look up, and SHALL ask the handlers for their next step when a lookup has been answered or has failed.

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
