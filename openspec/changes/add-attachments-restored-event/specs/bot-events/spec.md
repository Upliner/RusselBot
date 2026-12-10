## MODIFIED Requirements

### Requirement: Event names
An event's name SHALL be a path of words joined with `:`, from its family to its most specific type. The events of this capability are `im:avatar`, `im:object`, `im:system`, `chat:whisper`, `chat:say`, `chat:shout`, `chat:debug`, `chat:region`, `chat:owner`, `chat:direct`, `group:chat`, `group:notice`, `sent:im`, `sent:chat`, `sent:group`, `state`, `moved:tp`, `moved:sit`, `moved:stand`, `teleport:arrived`, `teleport:failed`, `placement`, `placed`, `request:tp`, `request:tprequest`, `request:friend`, `request:inventory`, `request:group`, `request:script`, `request:experience`, `money:received`, `money:spent`, `money:paid`, `money:failed`, `money:unconfirmed`, `dialog:buttons`, `dialog:text`, `dialog_closed:answered`, `dialog_closed:ignored`, `session:login`, `session:lost`, `region:entered`, `region:left`, `sit:seated`, `sit:stood`, `sit:failed`, `attachment:attached`, `attachment:detached`, `friend:begun`, `friend:ended`, `friend:online`, `friend:offline`, `avatar:arrived`, `avatar:left`, `alert`, `attachments_restored` and `timer`. A name that is the beginning of others, `im`, `chat`, `group`, `sent`, `moved`, `teleport`, `request`, `money`, `dialog`, `dialog_closed`, `session`, `region`, `sit`, `attachment`, `friend` or `avatar`, SHALL stand for every event whose name starts with it and a `:`. No other name SHALL be an event. The `handler` command (see `event-handlers`) SHALL accept `im`, `chat`, `group`, `sent`, `moved`, `request`, `money`, `dialog`, `dialog_closed`, `teleport`, `session`, `region`, `sit`, `attachment`, `friend`, `avatar` and the names they stand for, and `state`, `placement`, `placed`, `alert`, `attachments_restored` and `timer`. A handler made with it for `state` SHALL be handed the `state` events at its pace (see `event-handlers`, "The pace of a handler for state"), and one made for `timer` SHALL be handed `timer` events by its pace alone (see `event-handlers`, "Handlers for a timer").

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

#### Scenario: Attachments restored is for the handler command
- **WHEN** `rslbot ctl handler hud event attachments_restored` is run
- **THEN** the command exits with status 0 and the handler `hud` is made for `attachments_restored`

#### Scenario: Nothing below attachments restored
- **WHEN** `rslbot ctl handler x event attachments_restored:done` is run, which names no event
- **THEN** the command exits with status 1 with a text that lists the events, `attachments_restored` among them


## ADDED Requirements

### Requirement: Attachments restored event
The bot SHALL fire `attachments_restored` once per login, when the avatar wears what it is going to wear after that login. It SHALL carry `missing`, a `list<uuid>`: the inventory items of the objects the Current Outfit folder lists that the simulator does not show on the avatar when the event fires, in the order of the folder; and `compared`, a `bool`: whether the folder was compared with the avatar. It SHALL carry no `by`.

#### Scenario: The fields
- **WHEN** a handler for `attachments_restored` has the test `$ev.compared == true` and the action `say $"missing ${ev.missing.count()}"`
- **THEN** `enable` accepts it, and a test on `$ev.by` is refused by `enable`

### Requirement: When the outfit is complete
Where the bot reads the Current Outfit folder after the login (see `avatar-outfit`, "Restoring attachments after a login"), `attachments_restored` SHALL fire with `compared` true as soon as every object the folder lists is shown on the avatar, whether the simulator brought it or the bot restored it; an object whose attach a command asked for and the simulator has not shown yet SHALL NOT count as shown. It SHALL fire after the `attachment:attached` event of the object that completed the outfit.

#### Scenario: The simulator brings everything
- **WHEN** the Current Outfit folder lists a collar and a HUD, and the simulator shows both on the avatar 4 seconds after the login
- **THEN** one `attachments_restored` event fires right after the HUD's `attachment:attached`, with `missing` empty and `compared` true, without waiting for 20 seconds in the region

#### Scenario: A dropped object is restored
- **WHEN** the folder lists a collar and a HUD, the simulator shows only the collar, and the bot restores the HUD 20 seconds after the region was entered
- **THEN** no `attachments_restored` event fires before the HUD shows, and one fires right after its `attachment:attached`, with `missing` empty

#### Scenario: Nothing listed
- **WHEN** the folder lists no object
- **THEN** one `attachments_restored` event fires as soon as the folder has been read, with `missing` empty

### Requirement: An outfit that stays incomplete
Where the folder was read and an object it lists is still not shown when the bot compares the folder with the avatar, `attachments_restored` SHALL fire once each object the bot then asked the simulator to attach has been shown or has not been shown within 30 seconds, and at once where the bot asked for none because each request was refused. `missing` SHALL name what is still not shown then.

#### Scenario: A restore that does not come
- **WHEN** the bot asked the simulator to attach the HUD and the simulator has not shown it within 30 seconds
- **THEN** one `attachments_restored` event fires then, whose `missing` holds the HUD's item

#### Scenario: A restore that is refused
- **WHEN** the HUD is missing at the comparison and RLV refuses the bot's attach of it
- **THEN** one `attachments_restored` event fires at the comparison, whose `missing` holds the HUD's item

### Requirement: An outfit without the folder
Where the bot compares nothing, with `restore_attachments = false`, on a grid without the outfit service, or because the folder could not be read, `attachments_restored` SHALL fire with `compared` false and `missing` empty the first time the avatar has been in one region for 20 seconds after the login. A change of region before that SHALL start the 20 seconds anew.

#### Scenario: Without the outfit service
- **WHEN** the bot logs in to a grid without the outfit service
- **THEN** one `attachments_restored` event fires 20 seconds after the avatar entered the region, with `compared` false and `missing` empty

#### Scenario: Switched off
- **WHEN** the config has `restore_attachments = false`
- **THEN** the bot asks the grid nothing about the folder, and `attachments_restored` fires 20 seconds after the region was entered, with `compared` false

### Requirement: Once per login
`attachments_restored` SHALL NOT fire again in the same login: not after a teleport or a crossing, and not when an object named in `missing` arrives later. A session that ends before the event fired SHALL fire none for that login, and the next login SHALL fire its own. It SHALL NOT be held back from the scripted handlers while an `attach`, `wear` or `detach` of an action waits for its answer.

#### Scenario: A teleport after it fired
- **WHEN** `attachments_restored` has fired and the avatar teleports to another region, where the simulator shows the collar and the HUD again
- **THEN** no further `attachments_restored` event fires in this login

#### Scenario: A late arrival
- **WHEN** the event fired with the HUD in `missing`, and the simulator shows the HUD a minute later
- **THEN** `attachment:attached` fires for the HUD and no further `attachments_restored`

#### Scenario: Each login has its own
- **WHEN** the session is lost after `attachments_restored` fired, and the bot logs in again
- **THEN** one more `attachments_restored` event fires for the new login
