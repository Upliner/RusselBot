## MODIFIED Requirements

### Requirement: Event names
An event's name SHALL be a path of words joined with `:`, from its family to its most specific type. The events of this capability are `im:avatar`, `im:object`, `im:system`, `chat:whisper`, `chat:say`, `chat:shout`, `chat:debug`, `chat:region`, `chat:owner`, `chat:direct`, `group:chat`, `group:notice`, `sent:im`, `sent:chat`, `sent:group`, `state`, `moved:tp`, `moved:sit`, `moved:stand`, `teleport:arrived`, `teleport:failed`, `placement`, `placed`, `request:tp`, `request:tprequest`, `request:friend`, `request:inventory`, `request:group`, `request:script`, `request:experience`, `money:received`, `money:spent`, `money:paid`, `money:failed`, `money:unconfirmed`, `dialog:buttons`, `dialog:text`, `dialog_closed:answered`, `dialog_closed:ignored`, `session:login`, `session:lost`, `region:entered`, `region:left`, `sit:seated`, `sit:stood`, `sit:failed`, `attachment:attached`, `attachment:detached`, `friend:begun`, `friend:ended`, `friend:online`, `friend:offline`, `avatar:arrived`, `avatar:left`, `alert` and `timer`. A name that is the beginning of others, `im`, `chat`, `group`, `sent`, `moved`, `teleport`, `request`, `money`, `dialog`, `dialog_closed`, `session`, `region`, `sit`, `attachment`, `friend` or `avatar`, SHALL stand for every event whose name starts with it and a `:`. No other name SHALL be an event. The `handler` command (see `event-handlers`) SHALL accept `im`, `chat`, `group`, `sent`, `moved`, `request`, `money`, `dialog`, `dialog_closed`, `teleport`, `session`, `region`, `sit`, `attachment`, `friend`, `avatar` and the names they stand for, and `state`, `placement`, `placed`, `alert` and `timer`. A handler made with it for `state` SHALL be handed the `state` events at its pace (see `event-handlers`, "The pace of a handler for state"), and one made for `timer` SHALL be handed `timer` events by its pace alone (see `event-handlers`, "Handlers for a timer").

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
- **WHEN** `rslbot ctl handler x event state:position` is run, which names no event
- **THEN** the command exits with status 1 with a text that lists the events, `state` among them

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

#### Scenario: State is for the handler command
- **WHEN** `rslbot ctl handler x event state` is run
- **THEN** the command exits with status 0 and the handler `x` is made for `state`

#### Scenario: Avatars that come and go are for the handler command
- **WHEN** `rslbot ctl handler x event avatar:arrived` and `rslbot ctl handler y event avatar` are run
- **THEN** each exits with status 0, `x` is handed the avatars that arrive in the region only, and `y` those that leave it as well

#### Scenario: No other event of an avatar
- **WHEN** `rslbot ctl handler x event avatar:near` is run, which names no event
- **THEN** the command exits with status 1 with a text that lists the events, `avatar:arrived` and `avatar:left` among them

#### Scenario: A timer is for the handler command
- **WHEN** `rslbot ctl handler x event timer` is run
- **THEN** the command exits with status 0 and the handler `x` is made for `timer`

#### Scenario: Nothing below a timer
- **WHEN** `rslbot ctl handler x event timer:hour` is run, which names no event
- **THEN** the command exits with status 1 with a text that lists the events, `timer` among them

## ADDED Requirements

### Requirement: Timer event
A `timer` event SHALL carry nothing beside `type`, which is `timer`, and `time`, the moment it is handed over. The bot SHALL fire none. One SHALL be made for a single handler of `event-handlers` when that handler's pace has passed (see `event-handlers`, "Handlers for a timer"), and SHALL be handed to that handler and to no other, a handler written in Rust that wants `timer` included.

#### Scenario: What it carries
- **WHEN** the handler `tick` for `timer` has the action `im "Rig Owner" $ev.type` and its pace has passed
- **THEN** Rig Owner receives `timer`

#### Scenario: Each its own
- **WHEN** `quick` and `slow` are for `timer`, `quick` with the pace `1m` and `slow` with `1h`, and the pace of `quick` has passed
- **THEN** `quick` is handed a `timer` event and `slow` is not

#### Scenario: A handler written in Rust
- **WHEN** a handler written in Rust wants `timer`, and the scripted handler `tick` is handed a `timer` event
- **THEN** the handler written in Rust is handed none; it keeps time through its deadline (see `bot-handlers`)

#### Scenario: Nothing happened
- **WHEN** no handler for `timer` is enabled
- **THEN** no `timer` event is made, however long the bot runs
