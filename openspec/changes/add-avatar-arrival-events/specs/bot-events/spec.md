## MODIFIED Requirements

### Requirement: Event names
An event's name SHALL be a path of words joined with `:`, from its family to its most specific type. The events of this capability are `im:avatar`, `im:object`, `im:system`, `chat:whisper`, `chat:say`, `chat:shout`, `chat:debug`, `chat:region`, `chat:owner`, `chat:direct`, `group:chat`, `group:notice`, `sent:im`, `sent:chat`, `sent:group`, `state`, `moved:tp`, `moved:sit`, `moved:stand`, `teleport:arrived`, `teleport:failed`, `placement`, `placed`, `request:tp`, `request:tprequest`, `request:friend`, `request:inventory`, `request:group`, `request:script`, `request:experience`, `money:received`, `money:spent`, `money:paid`, `money:failed`, `money:unconfirmed`, `dialog:buttons`, `dialog:text`, `dialog_closed:answered`, `dialog_closed:ignored`, `session:login`, `session:lost`, `region:entered`, `region:left`, `sit:seated`, `sit:stood`, `sit:failed`, `attachment:attached`, `attachment:detached`, `friend:begun`, `friend:ended`, `friend:online`, `friend:offline`, `avatar:arrived`, `avatar:left` and `alert`. A name that is the beginning of others, `im`, `chat`, `group`, `sent`, `moved`, `teleport`, `request`, `money`, `dialog`, `dialog_closed`, `session`, `region`, `sit`, `attachment`, `friend` or `avatar`, SHALL stand for every event whose name starts with it and a `:`. No other name SHALL be an event. The `handler` command (see `event-handlers`) SHALL accept `im`, `chat`, `group`, `sent`, `moved`, `request`, `money`, `dialog`, `dialog_closed`, `teleport`, `session`, `region`, `sit`, `attachment`, `friend`, `avatar` and the names they stand for, and `state`, `placement`, `placed` and `alert`. A handler made with it for `state` SHALL be handed the `state` events at its pace (see `event-handlers`, "The pace of a handler for state").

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

## ADDED Requirements

### Requirement: Avatar arrival events
Each time the bot has taken in what the simulators sent it, it SHALL fire `avatar:arrived` for each avatar that the list of the avatars in the region (`$nearby.avatars` of `value-lists`) holds and did not hold when the bot last knew it, and `avatar:left` for each that it held then and holds no longer. Each SHALL carry `avatar`, an `Avatar`, whose names are present only when the bot knows them already. Neither SHALL fire for the bot's own avatar.

#### Scenario: Someone arrives
- **WHEN** Jane Doe arrives in the region the bot's avatar is in, and the simulator's list of the region's avatars names her
- **THEN** one `avatar:arrived` event fires whose `avatar.uuid` is Jane Doe's

#### Scenario: Someone leaves
- **WHEN** Jane Doe then leaves the region or logs out, and the simulator lists the region's avatars without her
- **THEN** one `avatar:left` event fires whose `avatar.uuid` is Jane Doe's

#### Scenario: Two at once
- **WHEN** the simulator's list names Jane Doe and John Roe, neither of whom the list before it named
- **THEN** two `avatar:arrived` events fire, one for each

#### Scenario: Far away
- **WHEN** Jane Doe arrives in the region 200 metres from the bot's avatar
- **THEN** an `avatar:arrived` event fires for her

#### Scenario: In another region
- **WHEN** Jane Doe arrives in a region next to the one the bot's avatar is in
- **THEN** no `avatar` event fires

#### Scenario: Nothing changed
- **WHEN** the simulator lists the region's avatars again, and the list names the avatars it named before, each at another position
- **THEN** no `avatar` event fires

#### Scenario: Names
- **WHEN** Jane Doe, whose names the bot has looked up before, arrives, and then Ann Poe, of whom the bot knows nothing
- **THEN** `avatar.name` of the first event is ready with `Jane Doe`, and `avatar.name` of the second is not ready until it is looked up

#### Scenario: The bot's own avatar
- **WHEN** the simulator's list of the region's avatars names the bot's own avatar
- **THEN** no `avatar` event fires for it

### Requirement: Avatars already in a region
The first list of a region's avatars that the bot knows after its avatar has arrived there, by a login, a teleport to another region or a crossing, SHALL fire no event. The avatars of a region the bot's avatar leaves, and of the one it was in when its session was lost, SHALL fire no `avatar:left`. A teleport of the bot's avatar inside the region SHALL NOT start anew: who came or went while it was under way SHALL fire once it has ended.

#### Scenario: After a login
- **WHEN** the bot logs in and its avatar is in `Target`, where Jane Doe is, and John Roe arrives there a minute later
- **THEN** no `avatar` event fires for Jane Doe, and one `avatar:arrived` event fires for John Roe

#### Scenario: To another region
- **WHEN** the bot's avatar teleports from `Target`, where Jane Doe is, to `Home`, where John Roe is
- **THEN** neither an `avatar:left` event for Jane Doe nor an `avatar:arrived` event for John Roe fires

#### Scenario: Back again
- **WHEN** the bot's avatar then returns to `Target`, where Jane Doe still is
- **THEN** no `avatar` event fires

#### Scenario: Session lost
- **WHEN** the session is lost while Jane Doe is in the region, and she is still there after the next login
- **THEN** no `avatar:left` event fires when the session is lost, and no `avatar:arrived` event after the login

#### Scenario: Before the first list
- **WHEN** the bot's avatar has arrived in a region, the simulator has described Jane Doe, who stands beside it, and has not listed the region's avatars yet
- **THEN** no `avatar` event fires, nor when the list comes and names her

#### Scenario: Inside the region
- **WHEN** `rslbot ctl tp 10 10 25` is run, and Jane Doe arrives in the region while the teleport is under way
- **THEN** one `avatar:arrived` event fires for her once the teleport has ended

### Requirement: Avatar arrival events under RLV
While RLV hides `$nearby.avatars` (see `rlv-restrictions`, "The avatars nearby as a list"), neither event SHALL fire, and `rlv mode override` SHALL exempt nothing of this. When the list is known again in the same region, the bot SHALL compare it with the list it last knew there: an avatar that came or went meanwhile SHALL fire then, and one that came and went SHALL fire nothing. Where the bot knew no list in the region before, the list SHALL fire nothing, as a first list does.

#### Scenario: Hidden
- **WHEN** a collar holds `shownearby` and Jane Doe arrives in the region
- **THEN** no `avatar` event fires

#### Scenario: Shown again
- **WHEN** the collar then lifts `shownearby` while Jane Doe is still in the region
- **THEN** one `avatar:arrived` event fires for her

#### Scenario: Come and gone meanwhile
- **WHEN** a collar holds `shownearby`, Jane Doe arrives in the region and leaves it, and the collar then lifts the restriction
- **THEN** no `avatar` event fires

#### Scenario: Arrived under the restriction
- **WHEN** the bot's avatar arrives in a region while a collar holds `shownearby`, the collar lifts it while Jane Doe is there, and John Roe arrives afterwards
- **THEN** no `avatar` event fires for Jane Doe, and one `avatar:arrived` event fires for John Roe

#### Scenario: One hidden avatar
- **WHEN** a collar holds `shownames` and `shownames:<jane>`, Jane Doe arrives in the region, where nobody else is, then John Roe arrives, Jane Doe leaves, and John Roe leaves
- **THEN** an `avatar:arrived` event fires for Jane Doe as she arrives, nothing fires while John Roe is in the region, and one `avatar:left` event fires for Jane Doe once he has left; none fires for John Roe

#### Scenario: Override exempts nothing
- **WHEN** a collar holds `shownearby`, `rslbot ctl rlv mode override` has been carried out, and Jane Doe arrives in the region
- **THEN** no `avatar` event fires

#### Scenario: RLV off
- **WHEN** a collar holds `shownearby` and `shownames`, `rslbot ctl rlv mode off` has been run, and Jane Doe arrives in the region
- **THEN** one `avatar:arrived` event fires for her
