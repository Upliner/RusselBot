# Spec Delta

## MODIFIED Requirements

### Requirement: Event names
An event's name SHALL be a path of words joined with `:`, from its family to its most specific type. The events of this capability are `im:avatar`, `im:object`, `im:system`, `sent:im` and `state`. A name that is the beginning of others, `im` or `sent`, SHALL stand for every event whose name starts with it and a `:`. No other name SHALL be an event. The `handler` command (see `event-handlers`) SHALL accept every one of these names but `state`, which is for the handlers of `bot-handlers` only.

#### Scenario: A family
- **WHEN** a handler is made for the event `im`
- **THEN** it is handed `im:avatar`, `im:object` and `im:system` events

#### Scenario: A subtype
- **WHEN** a handler is made for the event `im:avatar` and a scripted object sends the avatar an instant message
- **THEN** the handler is not handed that event

#### Scenario: Not an event yet
- **WHEN** `rslbot ctl handler x event request:tp` is run
- **THEN** the command exits with status 1 with a text that lists the events

#### Scenario: State is not for the handler command
- **WHEN** `rslbot ctl handler x event state` is run
- **THEN** the command exits with status 1 with a text that lists the events, and `state` is not among them

## ADDED Requirements

### Requirement: Avatar state
An `AvatarState` SHALL say where the bot's avatar is and how it sits: `region`, a `string`; `position`, where it is in the region, optional; `raw`, the position as the simulator last reported it, optional; `sitting`, one of `object`, `ground` and `none`; and `seat`, an `Object`, present only while `sitting` is `object`. A position SHALL be three numbers: metres east, north and up.

#### Scenario: Standing
- **WHEN** the avatar stands at 128, 128, 25 in the region `Blue Lagoon`
- **THEN** its state has `region` as `Blue Lagoon`, `position` and `raw` as 128, 128, 25, `sitting` as `none`, and no `seat`

#### Scenario: Seated on an object
- **WHEN** the simulator has confirmed the avatar's sit on a prim and has told where that prim is
- **THEN** its state has `sitting` as `object`, `seat.uuid` as the prim's UUID, `position` as the avatar's place in the region, and `raw` as its place relative to the prim

#### Scenario: Seated on the ground
- **WHEN** the bot has sat the avatar on the ground
- **THEN** its state has `sitting` as `ground` and no `seat`

### Requirement: State of a seated avatar
While the avatar sits on an object, `position` SHALL be worked out from where that object is and how it is turned, and SHALL be absent until the simulator has told where the object is. The `uuid` of `seat` SHALL be absent for a seat the simulator has not named, and the `name` of `seat` SHALL be empty until the simulator has told it.

#### Scenario: Seat not placed yet
- **WHEN** the simulator shows the avatar seated and has not yet described the object it sits on
- **THEN** the state's `position` is absent and its `raw` is the position the simulator reported

#### Scenario: Seat not named
- **WHEN** the simulator shows the avatar attached to an object and has confirmed no sit on it
- **THEN** the state's `sitting` is `object` and its `seat.uuid` is absent

### Requirement: No state outside a region
The avatar SHALL have no state while there is no session, and from a login until the avatar has entered a region.

#### Scenario: Between sessions
- **WHEN** the session is lost and the bot waits for its next login
- **THEN** the avatar has no state

### Requirement: State event
The bot SHALL look at the avatar's state each time it has taken in what the simulators sent it, and SHALL fire one `state` event when the state is not what it was at the last look: when it has come to be or ceased to be, or when any of its fields has another value. The event SHALL carry `state`, the state as it is, and `old`, the state as it was at the last look; each SHALL be an `AvatarState`, or absent where the avatar has none.

#### Scenario: Login
- **WHEN** the avatar enters the region `Blue Lagoon` after a login
- **THEN** one `state` event fires whose `old` is absent and whose `state.region` is `Blue Lagoon`

#### Scenario: Lost session
- **WHEN** the session is lost while the avatar stands in `Blue Lagoon`
- **THEN** one `state` event fires whose `state` is absent and whose `old.region` is `Blue Lagoon`

#### Scenario: Moved
- **WHEN** the simulator reports that the avatar, which stood at 128, 128, 25, is now at 130, 128, 25
- **THEN** one `state` event fires whose `old.position` is 128, 128, 25 and whose `state.position` is 130, 128, 25

#### Scenario: Sat down
- **WHEN** the simulator confirms the avatar's sit on a prim
- **THEN** a `state` event fires whose `old.sitting` is `none` and whose `state.sitting` is `object`

#### Scenario: Carried by its seat
- **WHEN** the object the avatar sits on moves and the avatar's place on it stays
- **THEN** a `state` event fires whose `state.position` differs from `old.position` and whose `state.raw` equals `old.raw`

#### Scenario: Nothing changed
- **WHEN** the simulators send the bot chat and nothing about the avatar's region, position or seat
- **THEN** no `state` event fires

#### Scenario: Several reports before a look
- **WHEN** the simulator reports two positions of the avatar before the bot looks at its state again
- **THEN** one `state` event fires, and its `state.position` is the later of the two

### Requirement: What changes the state
A `state` event SHALL fire whatever changed the state: the simulator, a command of the operator, a forced RLV command, a command of a handler, or a step the bot takes by itself.

#### Scenario: The operator's command
- **WHEN** `rslbot ctl stand` is run while the avatar sits on a prim, and the simulator reports the avatar standing
- **THEN** a `state` event fires whose `state.sitting` is `none`

#### Scenario: A handler's command
- **WHEN** a handler gives the command `stand` while the avatar sits on a prim, and the simulator reports the avatar standing
- **THEN** a `state` event fires and is handed to that handler too, if it wants `state`
