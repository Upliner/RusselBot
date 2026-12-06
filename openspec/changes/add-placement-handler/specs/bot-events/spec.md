# Spec Delta

## MODIFIED Requirements

### Requirement: Event names
An event's name SHALL be a path of words joined with `:`, from its family to its most specific type. The events of this capability are `im:avatar`, `im:object`, `im:system`, `sent:im`, `state`, `moved:tp`, `moved:sit`, `moved:stand`, `teleport:arrived`, `teleport:failed`, `placement` and `placed`. A name that is the beginning of others, `im`, `sent`, `moved` or `teleport`, SHALL stand for every event whose name starts with it and a `:`. No other name SHALL be an event. The `handler` command (see `event-handlers`) SHALL accept `im`, `sent` and the names they stand for, and `placed`; the other names are for the handlers of `bot-handlers` only.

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

#### Scenario: Placed is for the handler command
- **WHEN** `rslbot ctl handler back event placed` is run
- **THEN** the command exits with status 0 and the handler `back` is made for `placed`

#### Scenario: Movements are not for the handler command
- **WHEN** `rslbot ctl handler x event moved:tp` and `rslbot ctl handler x event placement` are run
- **THEN** each exits with status 1 with a text that lists the events, `placed` among them and neither `moved` nor `placement`

### Requirement: Enum types
A closed set of names SHALL be a type with a name of its own, and its written form SHALL be the bare name. `EntityKind` SHALL hold `avatar`, `object`, `group` and `system`. `SentBy` SHALL hold `operator`, `handler`, `rlv` and `bot`; a `sent:im` event gives `operator` or `handler`, and a `moved` event any of the four. A name outside the set SHALL NOT read as a value of the type.

#### Scenario: A name of the set
- **WHEN** a handler for `sent:im` gets the filter test `$ev.by == operator`
- **THEN** the test is accepted

#### Scenario: A name outside the set
- **WHEN** a handler for `sent:im` gets the filter test `$ev.by == owner` and is enabled
- **THEN** `enable` is answered with an error naming `owner` and `SentBy`

## ADDED Requirements

### Requirement: Movement events
The bot SHALL fire one `moved` event when a command that moves the avatar has been handed to the simulator connection, whatever comes of it: `moved:tp` for `tp`, for a teleport to a landmark or a place on the map, for a teleport offer that is accepted, and for a `requesttp`; `moved:sit` for `sit`, on an object or the ground; `moved:stand` for `stand`. A command that is refused SHALL fire none.

#### Scenario: The operator's teleport
- **WHEN** `rslbot ctl tp 128 128 25 Home` is run and handed to the simulator
- **THEN** one `moved:tp` event fires

#### Scenario: A teleport that then fails
- **WHEN** `rslbot ctl tp 128 128 25 Nowhere` is run and the grid has no such region
- **THEN** a `moved:tp` event has fired, and a `teleport:failed` event follows

#### Scenario: Refused
- **WHEN** a collar holds `unsit`, the avatar sits, and `rslbot ctl stand` is run
- **THEN** no `moved` event fires

#### Scenario: An accepted offer
- **WHEN** Jane Doe offers a teleport and `rslbot ctl accept tp` is run
- **THEN** one `moved:tp` event fires

### Requirement: A request for a teleport is a movement
A `requesttp` moves nothing by itself. Its `moved:tp` SHALL fire when the request has been handed to the simulator connection, and SHALL stand for the teleport that follows: the offer that answers the request and is accepted for it (see `avatar-commands`, "Request a teleport from an avatar") SHALL fire no `moved` event.

#### Scenario: A request for a teleport
- **WHEN** `rslbot ctl requesttp "Jane Doe"` is run and handed to the simulator
- **THEN** one `moved:tp` event fires, though the avatar has not moved

#### Scenario: The answer to a request
- **WHEN** Jane Doe then answers the request with a teleport offer and the bot accepts it
- **THEN** no further `moved` event fires

### Requirement: Whose movement it was
A `moved` event SHALL carry `by`, a `SentBy`: `operator` for a command of the operator or a module, `rlv` for a forced RLV command, `handler` for a command of a handler, `bot` for what the bot does by itself. With `handler` it SHALL name the handler, and with `rlv` the sender of the forced command.

#### Scenario: Whose command
- **WHEN** an object the avatar owns says `@unsit=force` to its owner and the stand is handed to the simulator
- **THEN** a `moved:stand` event fires with `by` as `rlv`, naming that object as the sender

#### Scenario: A handler's own
- **WHEN** the handler that holds the placement gives `sit <uuid>`
- **THEN** a `moved:sit` event fires with `by` as `handler`, naming that handler

#### Scenario: The operator through a module
- **WHEN** an owner sends `stand` to the XMPP gateway's control address and the stand is handed to the simulator
- **THEN** a `moved:stand` event fires with `by` as `operator`

### Requirement: Where a movement goes
A `moved:tp` of a `tp` command SHALL carry `to`, the region and position the command resolved to; any other `moved:tp` SHALL carry none. A `moved:sit` SHALL carry `object`, a `uuid`, absent for a sit on the ground.

#### Scenario: Object of a sit
- **WHEN** `rslbot ctl sit <uuid>` is handed to the simulator
- **THEN** the `moved:sit` event's `object` is that UUID

#### Scenario: Destination of a teleport
- **WHEN** `rslbot ctl tp 100 120 30 Home` is handed to the simulator
- **THEN** the `moved:tp` event's `to` is 100, 120, 30 in `Home`

#### Scenario: No destination
- **WHEN** a teleport offer is accepted
- **THEN** the `moved:tp` event has no `to`

#### Scenario: No destination for a request
- **WHEN** `rslbot ctl requesttp "Jane Doe"` is handed to the simulator
- **THEN** the `moved:tp` event has no `to`

#### Scenario: The ground
- **WHEN** `rslbot ctl sit ground` is handed to the simulator
- **THEN** the `moved:sit` event has no `object`

### Requirement: Teleport outcome events
The bot SHALL fire `teleport:arrived` when a teleport inside the region the avatar is in has finished, and `teleport:failed`, with `reason`, a `string`, when the grid reports that a teleport failed, whoever asked for the teleport. An arrival in another region SHALL show as a `state` event and fire no `teleport:arrived`.

#### Scenario: Inside the region
- **WHEN** `rslbot ctl tp 10 10 25` is run and the avatar arrives
- **THEN** one `teleport:arrived` event fires

#### Scenario: No such region
- **WHEN** a teleport to a region the grid does not have is asked for
- **THEN** one `teleport:failed` event fires whose `reason` says so

#### Scenario: Another region
- **WHEN** the avatar arrives in `Home` from `Target`
- **THEN** a `state` event fires whose `state.region` is `Home`, and no `teleport:arrived`

### Requirement: Placement event
A `placement` event SHALL be raised, by the handler that holds the placement, when the placement mode or the held placement is not what the last such event said (see `placement-persist`, "Held placement"). It SHALL carry `mode`, `holding` or `manual`; `location`, a region and position, absent while none is held; and `sit`, the held sit state. The first SHALL be raised before the bot's first login.

#### Scenario: At the start
- **WHEN** the bot starts with a configured region, position and seat
- **THEN** a `placement` event with `mode` as `holding`, that location and that seat has been raised before the first login

#### Scenario: Persist
- **WHEN** `rslbot ctl persist cur stand` is carried out
- **THEN** a `placement` event is raised whose `location` is where the avatar is and whose `sit` is `stand`

#### Scenario: Manual
- **WHEN** the bot is holding a placement and `rslbot ctl stand` is carried out
- **THEN** a `placement` event is raised with `mode` as `manual` and the held placement as it was

#### Scenario: Nothing changed
- **WHEN** `rslbot ctl home` is run while the bot holds its placement and the avatar is in place
- **THEN** no `placement` event is raised

### Requirement: Placed event
A `placed` event SHALL be raised when the bot, holding a placement, finds the avatar where it holds it: in the held region, and seated as the held sit state says. It SHALL be raised once for each time the avatar comes to be there: after a login, after the held placement changed, or after the bot had found it elsewhere. While the avatar has just sat on an object, the event SHALL wait until the seated position is known or 10 seconds have passed. It SHALL carry nothing beside `type` and `time`.

#### Scenario: After the start
- **WHEN** the config names a region and a seat and the avatar has sat on the seat
- **THEN** one `placed` event is raised, and the rest of the startup script starts (see `startup-script`, "The rest waits for the config placement")

#### Scenario: Back in place
- **WHEN** the bot holds a chair, the avatar is unseated, and the bot has seated it again
- **THEN** one more `placed` event is raised

#### Scenario: Staying in place
- **WHEN** the avatar sits on the held chair and nothing moves it
- **THEN** no further `placed` event is raised

#### Scenario: Manual mode
- **WHEN** the bot is in manual mode and the operator's `tp` takes the avatar to the held location
- **THEN** no `placed` event is raised

#### Scenario: Persist is off
- **WHEN** the config names a region and a seat and no `persist` setting, and the avatar has sat on the seat
- **THEN** one `placed` event is raised and the bot is in manual mode after it

#### Scenario: A scripted handler
- **WHEN** the handler `back` is for `placed` with the action `im "Jane Doe" back`, is enabled, and the bot seats the avatar on the held chair again
- **THEN** Jane Doe receives `back`
