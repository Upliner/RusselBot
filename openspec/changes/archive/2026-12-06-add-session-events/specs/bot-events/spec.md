## MODIFIED Requirements

### Requirement: Event names
An event's name SHALL be a path of words joined with `:`, from its family to its most specific type. The events of this capability are `im:avatar`, `im:object`, `im:system`, `chat:whisper`, `chat:say`, `chat:shout`, `chat:debug`, `chat:region`, `chat:owner`, `chat:direct`, `group:chat`, `group:notice`, `sent:im`, `sent:chat`, `sent:group`, `state`, `moved:tp`, `moved:sit`, `moved:stand`, `teleport:arrived`, `teleport:failed`, `placement`, `placed`, `request:tp`, `request:tprequest`, `request:friend`, `request:inventory`, `request:group`, `request:script`, `request:experience`, `money:received`, `money:spent`, `money:paid`, `money:failed`, `money:unconfirmed`, `dialog:buttons`, `dialog:text`, `dialog_closed:answered`, `dialog_closed:ignored`, `session:login`, `session:lost`, `region:entered`, `region:left`, `sit:seated`, `sit:stood`, `sit:failed`, `attachment:attached`, `attachment:detached`, `friend:begun`, `friend:ended`, `friend:online`, `friend:offline` and `alert`. A name that is the beginning of others, `im`, `chat`, `group`, `sent`, `moved`, `teleport`, `request`, `money`, `dialog`, `dialog_closed`, `session`, `region`, `sit`, `attachment` or `friend`, SHALL stand for every event whose name starts with it and a `:`. No other name SHALL be an event. The `handler` command (see `event-handlers`) SHALL accept `im`, `chat`, `group`, `sent`, `request`, `money`, `dialog`, `dialog_closed`, `teleport`, `session`, `region`, `sit`, `attachment`, `friend` and the names they stand for, and `placed` and `alert`; the other names are for the handlers of `bot-handlers` only.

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
- **WHEN** `rslbot ctl handler x event moved:tp` and `rslbot ctl handler x event placement` are run
- **THEN** each exits with status 1 with a text that lists the events, `placed` among them and neither `moved` nor `placement`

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

## ADDED Requirements

### Requirement: Session events
The bot SHALL fire `session:login`, with `region`, a `string`: the region's name, when the avatar is in a region for the first time after a login. It SHALL fire `session:lost`, with `reason`, a `string`, when a session ends that the bot did not end itself. A session that ends while the bot logs out SHALL fire no `session:lost`, and a confirmed logout SHALL fire no event.

#### Scenario: Login
- **WHEN** the bot logs in and the avatar is in `Target`
- **THEN** one `session:login` event fires with `region` as `Target`

#### Scenario: Kicked
- **WHEN** the avatar is logged off the grid
- **THEN** one `session:lost` event fires whose `reason` says so, and a `session:login` event when the bot has logged in again

#### Scenario: Nothing to send with
- **WHEN** a handler for `session:lost` has the action `im "Rig Owner" lost` and the session is lost
- **THEN** the `im` is refused since the avatar is not connected, the action has failed, and the handler stays enabled

#### Scenario: Stopped
- **WHEN** `rslbot ctl quit` is run and the logout is confirmed
- **THEN** neither a `session:lost` nor any other `session` event fires

#### Scenario: A teleport is no login
- **WHEN** the avatar teleports from `Target` to `Home`
- **THEN** no `session:login` event fires

### Requirement: Region events
The bot SHALL fire `region:entered`, with `region`, a `string`: the region's name, each time the avatar has arrived in a region: after a login, a teleport to another region or a crossing. It SHALL fire `region:left`, which carries nothing of its own, when the avatar leaves a region for another. After a login `session:login` SHALL fire before `region:entered`. A teleport inside a region SHALL fire neither.

#### Scenario: Another region
- **WHEN** the avatar teleports from `Target` to `Home`
- **THEN** a `region:left` event fires, and then a `region:entered` event with `region` as `Home`

#### Scenario: After a login
- **WHEN** the bot logs in and the avatar is in `Target`
- **THEN** a `session:login` event and then a `region:entered` event fire, each with `region` as `Target`, and no `region:left`

#### Scenario: Inside the region
- **WHEN** `rslbot ctl tp 10 10 25` is run and the avatar arrives
- **THEN** a `teleport:arrived` event fires, and neither `region` event

#### Scenario: Only one region
- **WHEN** a handler for `region:entered` has the filter test `$ev.region == Home`
- **THEN** the test holds for an arrival in `Home` and not for one in `Target`

#### Scenario: Session lost
- **WHEN** the session is lost while the avatar is in `Target`
- **THEN** no `region:left` event fires

### Requirement: Sit events
The bot SHALL fire `sit:seated` each time the simulator confirms a sit on an object, with `object`, a `uuid`: the prim the simulator named, and `requested`, a `uuid` present only for a sit the bot asked for: the object it asked for. It SHALL fire `sit:stood` when the avatar, which was seated on an object, no longer is, and `sit:failed`, with `reason`, a `string`, when a sit the bot asked for fails.

#### Scenario: A sit on command
- **WHEN** `rslbot ctl sit` is run with the UUID of a bench and the simulator confirms the sit
- **THEN** one `sit:seated` event fires whose `object` and `requested` are the bench

#### Scenario: Another prim of the linkset
- **WHEN** the bot asks to sit on the root prim of a sofa and the simulator seats the avatar on its cushion
- **THEN** the event's `object` is the cushion and its `requested` is the root prim

#### Scenario: Seated by a script
- **WHEN** a script seats the avatar on its object without a sit of the bot's
- **THEN** one `sit:seated` event fires, and its `requested` is absent

#### Scenario: Stood up
- **WHEN** the avatar is seated on a bench and `rslbot ctl stand` is run
- **THEN** one `sit:stood` event fires

#### Scenario: Never seated
- **WHEN** the bot logs in and the avatar stands, and it then arrives in another region standing
- **THEN** no `sit:stood` event fires

#### Scenario: On the ground
- **WHEN** `rslbot ctl sit ground` is run and the avatar sits on the ground
- **THEN** no `sit` event fires

#### Scenario: A sit that fails
- **WHEN** the bot asks to sit on an object that has no room and the simulator refuses
- **THEN** one `sit:failed` event fires whose `reason` says so

#### Scenario: Session lost while seated
- **WHEN** the session is lost while the avatar is seated
- **THEN** no `sit:stood` event fires

### Requirement: Attachment events
The bot SHALL fire `attachment:attached` when an item of the inventory shows on the avatar that the bot did not know to be on it, and `attachment:detached` when one is gone from it. Each SHALL carry `item`, a `uuid`: the inventory item, and `point`, an `int`: the attachment point's number. What the avatar wears SHALL stay known from region to region, and SHALL be forgotten without an event when the session ends.

#### Scenario: Attached on command
- **WHEN** `rslbot ctl attach` puts a collar of the inventory on the avatar
- **THEN** one `attachment:attached` event fires with the collar's item and its attachment point

#### Scenario: Worn at login
- **WHEN** the bot logs in and the simulator shows a collar and a HUD on the avatar
- **THEN** two `attachment:attached` events fire

#### Scenario: Another region
- **WHEN** the avatar, wearing the collar, teleports to another region and the simulator there shows the collar on it
- **THEN** no `attachment` event fires

#### Scenario: Detached
- **WHEN** the collar is taken off, by `rslbot ctl detach` or by its own script
- **THEN** one `attachment:detached` event fires with the collar's item and the point it was on

#### Scenario: A point to test
- **WHEN** a handler for `attachment:detached` has the filter test `$ev.point == 39`
- **THEN** the test holds for an item that was on point 39 and for no other

#### Scenario: After a new login
- **WHEN** the session is lost while the avatar wears the collar, and the bot logs in again
- **THEN** no `attachment:detached` event fires for the loss, and one `attachment:attached` event fires when the simulator shows the collar again

### Requirement: Friendship events
The bot SHALL fire `friend:begun` when an avatar's acceptance of a friendship offer the avatar made arrives, and `friend:ended` when a friend ends the friendship (see `friend-list`, "Friendships that end or begin while the bot runs"). Each SHALL carry `avatar`, an `Avatar`, whose names are present only when the bot knows them already. An offer that the bot accepts SHALL fire no `friend:begun`.

#### Scenario: An offer of the avatar's is accepted
- **WHEN** `rslbot ctl addfriend "Ann Poe"` was run and Ann Poe accepts
- **THEN** one `friend:begun` event fires whose `avatar.uuid` is Ann Poe's

#### Scenario: Ended by the friend
- **WHEN** Jane Doe removes the avatar from her friends
- **THEN** one `friend:ended` event fires whose `avatar.uuid` is Jane Doe's

#### Scenario: An offer the bot accepts
- **WHEN** Ann Poe offers the avatar friendship and `rslbot ctl accept friend` is carried out
- **THEN** a `request:friend` event has fired and no `friend:begun` event fires

#### Scenario: A word to a new friend
- **WHEN** a handler for `friend:begun` has the action `im $ev.avatar "Thank you"` and Ann Poe accepts the avatar's offer
- **THEN** Ann Poe receives `Thank you` as an automatic response

### Requirement: Friend status events
The bot SHALL fire `friend:online` when a notice of the simulator makes a friend count as online that did not, and `friend:offline` when one makes a friend that counted as online count as offline (see `friend-list`, "Who is online"), each with `avatar`, an `Avatar`. The notices that follow a login SHALL fire as any other. A lost session and the end of a friendship SHALL fire neither.

#### Scenario: A friend comes online
- **WHEN** Jane Doe, a friend, logs in to the grid while the bot is connected
- **THEN** one `friend:online` event fires whose `avatar.uuid` is Jane Doe's

#### Scenario: A friend goes offline
- **WHEN** Jane Doe then logs out
- **THEN** one `friend:offline` event fires

#### Scenario: Online at login
- **WHEN** the bot logs in while Jane Doe and John Roe, both friends, are online, and the simulator sends its notice of that
- **THEN** two `friend:online` events fire

#### Scenario: A notice that changes nothing
- **WHEN** Jane Doe counts as online and the simulator sends another notice that she is online
- **THEN** no `friend` event fires

#### Scenario: A stranger
- **WHEN** the simulator sends a notice that an avatar who is not a friend is online
- **THEN** no `friend` event fires

#### Scenario: A friend that hides its status
- **WHEN** a friend that does not let the avatar see when it is online logs in to the grid
- **THEN** no `friend:online` event fires

#### Scenario: Session lost
- **WHEN** the session is lost while Jane Doe counts as online
- **THEN** no `friend:offline` event fires, and a `friend:online` event fires when the notice comes after the next login

#### Scenario: Welcome back
- **WHEN** a handler for `friend:online` has the pause key `$ev.avatar`, a pause of `1h` and the action `im $ev.avatar "Welcome back"`, and Jane Doe logs in twice within the hour
- **THEN** she receives `Welcome back` once

### Requirement: Alert events
The bot SHALL fire one `alert` event, with `text`, a `string`, for every text the simulator sends for the avatar's user to read, as it writes that text to the operator log.

#### Scenario: A restart is announced
- **WHEN** the simulator announces that the region restarts in five minutes, and a handler for `alert` has the filter test `$ev.text contains restart` and the action `im "Rig Owner" $ev.text`
- **THEN** Rig Owner receives the simulator's text

#### Scenario: Any alert
- **WHEN** the simulator tells the avatar why a sit was refused
- **THEN** one `alert` event fires with that text

### Requirement: The avatar's own events fire whatever caused them
The `session`, `region`, `teleport`, `sit`, `attachment` and `friend` events and `alert` SHALL fire whatever caused what they tell of: the simulator, another avatar, a command of the operator, a forced RLV command, a command of a handler, or a step the bot takes by itself. None of them SHALL carry `by`.

#### Scenario: A step of the bot's
- **WHEN** the bot, holding a seat, sits the avatar on it after a login
- **THEN** one `sit:seated` event fires

#### Scenario: A forced command
- **WHEN** a collar sends `@sit:<uuid>=force` and the avatar is seated
- **THEN** one `sit:seated` event fires

#### Scenario: A handler's command
- **WHEN** a handler of `event-handlers` accepts Jane Doe's teleport offer with `accept $ev` and the avatar arrives in her region
- **THEN** a `region:left` and a `region:entered` event fire

#### Scenario: No field for whose doing
- **WHEN** a handler for `sit` has the filter test `$ev.by == operator` and is enabled
- **THEN** `enable` is answered with an error naming `by`
