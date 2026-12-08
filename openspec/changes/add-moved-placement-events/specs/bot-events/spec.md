## MODIFIED Requirements

### Requirement: Event names
An event's name SHALL be a path of words joined with `:`, from its family to its most specific type. The events of this capability are `im:avatar`, `im:object`, `im:system`, `chat:whisper`, `chat:say`, `chat:shout`, `chat:debug`, `chat:region`, `chat:owner`, `chat:direct`, `group:chat`, `group:notice`, `sent:im`, `sent:chat`, `sent:group`, `state`, `moved:tp`, `moved:sit`, `moved:stand`, `teleport:arrived`, `teleport:failed`, `placement`, `placed`, `request:tp`, `request:tprequest`, `request:friend`, `request:inventory`, `request:group`, `request:script`, `request:experience`, `money:received`, `money:spent`, `money:paid`, `money:failed`, `money:unconfirmed`, `dialog:buttons`, `dialog:text`, `dialog_closed:answered`, `dialog_closed:ignored`, `session:login`, `session:lost`, `region:entered`, `region:left`, `sit:seated`, `sit:stood`, `sit:failed`, `attachment:attached`, `attachment:detached`, `friend:begun`, `friend:ended`, `friend:online`, `friend:offline` and `alert`. A name that is the beginning of others, `im`, `chat`, `group`, `sent`, `moved`, `teleport`, `request`, `money`, `dialog`, `dialog_closed`, `session`, `region`, `sit`, `attachment` or `friend`, SHALL stand for every event whose name starts with it and a `:`. No other name SHALL be an event. The `handler` command (see `event-handlers`) SHALL accept `im`, `chat`, `group`, `sent`, `moved`, `request`, `money`, `dialog`, `dialog_closed`, `teleport`, `session`, `region`, `sit`, `attachment`, `friend` and the names they stand for, and `placement`, `placed` and `alert`; `state` is for the handlers of `bot-handlers` only.

#### Scenario: A family
- **WHEN** a handler is made for the event `im`
- **THEN** it is handed `im:avatar`, `im:object` and `im:system` events

#### Scenario: A subtype
- **WHEN** a handler is made for the event `im:avatar` and a scripted object sends the avatar an instant message
- **THEN** the handler is not handed that event

#### Scenario: Not an event yet
- **WHEN** `rslbot ctl handler x event session:logout` is run
- **THEN** the command exits with status 1 with a text that lists the events

#### Scenario: Requests are not for the handler command
- **WHEN** `rslbot ctl handler x event request:money` is run, which names no event
- **THEN** the command exits with status 1 with a text that lists the events, the seven `request` events among them

#### Scenario: Requests are for the handler command
- **WHEN** `rslbot ctl handler x event request:tp` and `rslbot ctl handler y event request` are run
- **THEN** each exits with status 0, `x` is handed teleport offers only, and `y` every request that begins to wait

#### Scenario: State is not for the handler command
- **WHEN** `rslbot ctl handler x event state` is run
- **THEN** the command exits with status 1 with a text that lists the events, and `state` is not among them

#### Scenario: Placed is for the handler command
- **WHEN** `rslbot ctl handler back event placed` is run
- **THEN** the command exits with status 0 and the handler `back` is made for `placed`

#### Scenario: Movements are not for the handler command
- **WHEN** `rslbot ctl handler x event moved:walk` is run, which names no event
- **THEN** the command exits with status 1 with a text that lists the events, the three `moved` events and `placement` among them

#### Scenario: Chat is for the handler command
- **WHEN** `rslbot ctl handler x event chat:say` and `rslbot ctl handler y event chat` are run
- **THEN** each exits with status 0, `x` is handed what is said at normal volume only, and `y` every line of local chat that fires an event

#### Scenario: Group messages are for the handler command
- **WHEN** `rslbot ctl handler x event group:notice` and `rslbot ctl handler y event group` are run
- **THEN** each exits with status 0, `x` is handed group notices only, and `y` the lines of group chat as well

#### Scenario: Money is for the handler command
- **WHEN** `rslbot ctl handler x event money:received` and `rslbot ctl handler y event money` are run
- **THEN** each exits with status 0, `x` is handed what the avatar is paid only, and `y` every transaction that fires an event

#### Scenario: Dialogs are for the handler command
- **WHEN** `rslbot ctl handler x event dialog:text` and `rslbot ctl handler y event dialog` are run
- **THEN** each exits with status 0, `x` is handed text boxes only, and `y` menus as well and no `dialog_closed` event

#### Scenario: The avatar's own events are for the handler command
- **WHEN** `rslbot ctl handler x event friend:online`, `rslbot ctl handler y event sit` and `rslbot ctl handler z event alert` are run
- **THEN** each exits with status 0, `x` is handed friends that come online only, `y` every `sit` event, and `z` the simulator's alerts

#### Scenario: Teleports are for the handler command
- **WHEN** `rslbot ctl handler x event teleport:failed` and `rslbot ctl handler y event teleport` are run
- **THEN** each exits with status 0, `x` reads `$ev.reason`, and for `y` that field is absent on a `teleport:arrived` event

#### Scenario: Movements are for the handler command
- **WHEN** `rslbot ctl handler x event moved:tp`, `rslbot ctl handler y event moved` and `rslbot ctl handler z event placement` are run
- **THEN** each exits with status 0, `x` is handed teleports only, `y` every movement, and `z` every `placement` event

### Requirement: Enum types
A closed set of names SHALL be a type with a name of its own, and its written form SHALL be the bare name. `EntityKind` SHALL hold `avatar`, `object`, `group` and `system`. `SentBy` SHALL hold `operator`, `handler`, `rlv` and `bot`; a `sent:im` event gives `operator` or `handler`, and a `moved` event any of the four. `RequestKind` SHALL hold the kinds of `permission-requests`, "Kinds of request", and `multiple`. `ItemType` SHALL hold the names `inventory-list` gives the types of items and folders, `other` among them. `TransactionKind` SHALL hold the kinds of `transaction-log`, "Kinds of transaction": `paid`, `unconfirmed`, `failed`, `received` and `spent`. `DialogKind` SHALL hold `buttons` and `text`. `Sitting` SHALL hold `object`, `ground` and `none`. `PlacementMode` SHALL hold `holding` and `manual`. `HeldSit` SHALL hold `object`, `ground`, `stand` and `unchanged`. A name outside the set SHALL NOT read as a value of the type.

#### Scenario: A name of the set
- **WHEN** a handler for `sent:im` gets the filter test `$ev.by == operator`
- **THEN** the test is accepted

#### Scenario: A name outside the set
- **WHEN** a handler for `sent:im` gets the filter test `$ev.by == owner` and is enabled
- **THEN** `enable` is answered with an error naming `owner` and `SentBy`

#### Scenario: A kind of request
- **WHEN** a handler for `request:script` gets the filter test `$ev.kind == anim` and a script asks for permission to trigger animations
- **THEN** the test holds, and it does not hold for a script that asks for that and for the controls in one request, whose `kind` is `multiple`

#### Scenario: A type of item
- **WHEN** a handler for `request:inventory` gets the filter test `$ev.item.type == notecard` and Jane Doe gives the avatar a notecard
- **THEN** the test holds

#### Scenario: A kind of transaction
- **WHEN** a handler for `money` gets the filter test `$ev.kind == received` and Jane Doe pays the avatar L$50
- **THEN** the test holds, and with `$ev.kind == refunded` the handler's `enable` is answered with an error naming `refunded` and `TransactionKind`

#### Scenario: A kind of dialog
- **WHEN** a handler for `dialog` gets the filter test `$ev.kind == text`
- **THEN** the test holds for a text box and does not hold for a menu

#### Scenario: How an avatar sits
- **WHEN** a handler gets the filter test `$me.state.sitting == ground` and is enabled
- **THEN** `enable` succeeds, and with `$me.state.sitting == standing` it is answered with an error naming `standing` and `Sitting`

#### Scenario: What the bot holds
- **WHEN** a handler for `placement` gets the filter test `$ev.mode == manual` and is enabled
- **THEN** `enable` succeeds, and with `$ev.sit == sitting` it is answered with an error naming `sitting` and `HeldSit`

### Requirement: Whose movement it was
A `moved` event SHALL carry `by`, a `SentBy`: `operator` for a command of the operator or a module, `rlv` for a forced RLV command, `handler` for a command of a handler, `bot` for what the bot does by itself. With `handler` it SHALL carry `handler`, a `string`: the name of the handler that gave the command, which is `placement` for the handler that holds the placement. With `rlv` it SHALL carry `sender`, a `uuid`: the object that sent the forced command, absent for the operator's own `rlv cmd`. Neither SHALL be there otherwise.

#### Scenario: Whose command
- **WHEN** an object the avatar owns says `@unsit=force` to its owner and the stand is handed to the simulator
- **THEN** a `moved:stand` event fires with `by` as `rlv`, naming that object as the sender

#### Scenario: A handler's own
- **WHEN** the handler that holds the placement gives `sit <uuid>`
- **THEN** a `moved:sit` event fires with `by` as `handler`, naming that handler

#### Scenario: The operator through a module
- **WHEN** an owner sends `stand` to the XMPP gateway's control address and the stand is handed to the simulator
- **THEN** a `moved:stand` event fires with `by` as `operator`

#### Scenario: An offer the rules accept
- **WHEN** the rule for `tp` is `all`, Jane Doe offers the avatar a teleport, and the acceptance is handed to the simulator
- **THEN** a `moved:tp` event fires with `by` as `handler`, naming `accept-tp`

#### Scenario: An offer accepted for RLV
- **WHEN** a collar holds `accepttp`, Jane Doe offers the avatar a teleport, and the acceptance is handed to the simulator
- **THEN** a `moved:tp` event fires with `by` as `bot`

#### Scenario: No handler and no sender
- **WHEN** `rslbot ctl tp 128 128 25 Home` is handed to the simulator
- **THEN** the `moved:tp` event has `by` as `operator`, no `handler` and no `sender`

#### Scenario: The name of the handler that holds the placement
- **WHEN** the bot holds a chair, the avatar is unseated, and the bot's sit on the chair is handed to the simulator
- **THEN** the `moved:sit` event has `by` as `handler` and `handler` as `placement`

#### Scenario: The operator's forced command
- **WHEN** the operator's own `rlv cmd` forces a stand and it is handed to the simulator
- **THEN** the `moved:stand` event has `by` as `rlv` and no `sender`

### Requirement: Where a movement goes
A `moved:tp` of a `tp` command SHALL carry `to`, a `Location` (see "Location"): the region and position the command resolved to; any other `moved:tp` SHALL carry none. A `moved:sit` SHALL carry `object`, a `uuid`, absent for a sit on the ground.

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

#### Scenario: The parts of a destination
- **WHEN** `rslbot ctl tp 100 120 30.5 Home` is handed to the simulator
- **THEN** the `moved:tp` event's `to.region` is `Home`, its `to.x` 100, its `to.y` 120 and its `to.z` 30.5

### Requirement: Placement event
A `placement` event SHALL be raised, by the handler that holds the placement, when the placement mode or the held placement is not what the last such event said (see `placement-persist`, "Held placement"). It SHALL carry `mode`, a `PlacementMode`; `location`, a `Location`, absent while none is held; `sit`, a `HeldSit`, the held sit state: `object`, `ground`, `stand` or `unchanged`; and `seat`, a `uuid`, the object of a `sit` that is `object`, absent otherwise. The first SHALL be raised before the bot's first login.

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

#### Scenario: A held seat
- **WHEN** the bot starts with a configured region, position and seat
- **THEN** the `placement` event raised before the first login has `sit` as `object` and `seat` as the seat's UUID

#### Scenario: No seat held
- **WHEN** `rslbot ctl persist cur stand` is carried out while the bot holds a chair
- **THEN** the `placement` event has `sit` as `stand` and no `seat`

## ADDED Requirements

### Requirement: Location
A `Location` SHALL be a place in a region: `region`, a `string`, the region's name as the command or the config gave it, and `x`, `y` and `z`, each a `float`: metres east, north and up inside the region. It SHALL have no written form and no order, and two of them SHALL NOT be compared as a whole.

#### Scenario: A held location
- **WHEN** the bot holds 128, 64, 25.5 in `Blue Lagoon`
- **THEN** the `location` of the `placement` event has `region` as `Blue Lagoon`, `x` as 128, `y` as 64 and `z` as 25.5

#### Scenario: Nothing held
- **WHEN** the config names no region and no login has succeeded yet
- **THEN** the `placement` event has no `location`, and its `location.region` is absent
