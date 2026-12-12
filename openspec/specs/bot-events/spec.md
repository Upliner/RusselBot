# bot-events Specification

## Purpose

Defines the events the bot hands to event handlers: their names and how the names nest, when each event fires, the fields it carries, and the types of the values in those fields.

## Requirements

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

### Requirement: What every event carries
Every event SHALL carry `type`, a `string` that holds its full name, and `time`, a `time`: the moment the bot learned of what happened.

#### Scenario: Type of an event
- **WHEN** Jane Doe sends the avatar an instant message and a handler for `im` is handed the event
- **THEN** the event's `type` is `im:avatar`

### Requirement: Instant message events
The bot SHALL fire one `im` event for every instant message it records as kind `im` or `object` (see `message-log`, "Read instant messages"): `im:avatar` for one an avatar sent, `im:object` for one a script sent, and `im:system` for one with neither an avatar nor an object behind it. It SHALL fire the event when the message arrives, without waiting for any name.

#### Scenario: Message of an avatar
- **WHEN** Jane Doe sends the avatar the instant message `hi`
- **THEN** one `im:avatar` event fires

#### Scenario: Message of an object
- **WHEN** a scripted object sends the avatar an instant message with `llInstantMessage`
- **THEN** one `im:object` event fires

#### Scenario: Stored message
- **WHEN** `fetch_offline_im = true` and the bot fetches a message Jane Doe sent while the avatar was offline
- **THEN** one `im:avatar` event fires, and its `offline` is `true`

### Requirement: Instant messages that fire no event
The bot SHALL fire no `im` event for an instant message that RLV blocks (see `rlv-restrictions`, "Instant messages the avatar receives"), nor for the instant-message traffic that `message-log` does not record: group and conference lines, typing notices, offers, and automatic responses of other viewers and bots.

#### Scenario: Blocked by RLV
- **WHEN** a collar holds `recvim` and Jane Doe sends the avatar `hi`
- **THEN** no `im` event fires

#### Scenario: Automatic response of another bot
- **WHEN** another bot answers the avatar's instant message with an automatic response
- **THEN** no `im` event fires

### Requirement: Fields of an instant message event
An `im` event SHALL carry `sender`, a `Sender`; `text`, a `string`; `offline`, a `bool` that is `true` for a message stored while the avatar was offline; and `sent_at`, a `time` that is present only for such a message. On `im:avatar` the type of `sender` SHALL be `Avatar`, on `im:object` `Object`, and on `im:system` `System`.

#### Scenario: Text and sender
- **WHEN** Jane Doe sends the avatar `hi`
- **THEN** the event's `text` is `hi`, its `offline` is `false`, its `sent_at` is absent, and its `sender.name` is `Jane Doe`

#### Scenario: Display name not known yet
- **WHEN** an avatar the bot has never looked up sends the avatar an instant message
- **THEN** the event's `sender.name` is present and its `sender.display_name` is absent

### Requirement: Sent instant message events
The bot SHALL fire one `sent:im` event for every instant message that an `im` command hands to the simulator connection (see `message-send`), whichever interface or handler gave the command. It SHALL carry `to`, an `Avatar`; `text`, a `string`; `auto`, a `bool` that is `true` for an automatic response; and `by`, a `SentBy`. The reply RLV viewers send to a blocked message SHALL fire no `sent:im` event.

#### Scenario: Operator's message
- **WHEN** `rslbot ctl im "Jane Doe" one moment` is run and the message goes out
- **THEN** one `sent:im` event fires with Jane Doe as `to`, `auto` as `false` and `by` as `operator`

#### Scenario: Owner's message through XMPP
- **WHEN** an owner sends `brb` to `jane.doe@<domain>` and the message goes out
- **THEN** one `sent:im` event fires with `by` as `operator`

#### Scenario: Message of a handler
- **WHEN** a handler's action sends Jane Doe an instant message
- **THEN** one `sent:im` event fires with `auto` as `true` and `by` as `handler`

#### Scenario: Refused message
- **WHEN** an `im` command is refused because the recipient's name is unknown
- **THEN** no `sent:im` event fires

### Requirement: Scalar types
A value SHALL have one of these types or one of the types the other requirements name: `string`, any text; `int`, a whole number of 64 bits; `float`, a number of 32 bits that may have a fraction, written in digits with `-` in front of a negative one and, where it has a fraction, a `.` and digits after it; `bool`, `true` or `false`; `uuid`; `duration`, in the form `bot-config` gives; `time`, a moment, which has no written form; `amount`, a sum of L$ from 0 to 2147483647, written in digits; `channel`, a chat channel, which is a whole number of 32 bits with a sign, written in digits with `-` in front of a negative one; and `any`, a value whose type is not given.

#### Scenario: Written forms
- **WHEN** a handler parameter of the type `duration` is set to `90s`, and one of the type `bool` to `true`
- **THEN** both values are accepted

#### Scenario: A word that does not read
- **WHEN** a handler parameter of the type `int` is set to `soon`
- **THEN** the command is answered with an error naming the type

#### Scenario: An amount
- **WHEN** a handler for `request:group` gets the filter test `$ev.fee == 0` and is enabled
- **THEN** `0` is read as an `amount` and `enable` succeeds, and with `$ev.fee == free` it is answered with an error naming `free` and `amount`

#### Scenario: A channel
- **WHEN** a handler for `sent:chat` gets the filter test `$ev.channel == -5` and is enabled
- **THEN** `-5` is read as a `channel` and `enable` succeeds, and with `$ev.channel == public` it is answered with an error naming `public` and `channel`

#### Scenario: A float
- **WHEN** a handler parameter of the type `float` is set to `-0.5`, and another to `25`
- **THEN** both values are accepted, and `1e3`, `.5`, `5.`, `+1` and `inf` are each answered with an error naming `float`

### Requirement: Enum types
A closed set of names SHALL be a type with a name of its own, and its written form SHALL be the bare name. `EntityKind` SHALL hold `avatar`, `object`, `group` and `system`. `SentBy` SHALL hold `operator`, `handler`, `rlv` and `bot`; a `sent:im` event gives `operator` or `handler`, and a `moved` event any of the four. `RequestKind` SHALL hold the kinds of `permission-requests`, "Kinds of request", and `multiple`. `ItemType` SHALL hold the names `inventory-list` gives the types of items and folders, `other` among them. `TransactionKind` SHALL hold the kinds of `transaction-log`, "Kinds of transaction": `paid`, `unconfirmed`, `failed`, `received` and `spent`. `DialogKind` SHALL hold `buttons` and `text`. `Sitting` SHALL hold `object`, `ground` and `none`. `PlacementMode` SHALL hold `holding` and `manual`. `HeldSit` SHALL hold `object`, `ground`, `stand` and `unchanged`. `Weekday` SHALL hold `mon`, `tue`, `wed`, `thu`, `fri`, `sat` and `sun`. A name outside the set SHALL NOT read as a value of the type.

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

#### Scenario: A day of the week
- **WHEN** a handler for `timer` gets the filter test `$ev.time.zone(UTC).weekday == sat` and is enabled
- **THEN** `enable` succeeds, and with `$ev.time.zone(UTC).weekday == saturday` it is answered with an error naming `saturday` and `Weekday`

### Requirement: Who and what
An `Avatar` SHALL have `uuid`, `name` (the legacy name; lazy) and `display_name` (lazy). An `Object` SHALL have `uuid` (optional), `name`, `owner` (an `Avatar` or a `Group`; lazy, ready only when the grid has said who owns the object) and `claimed_owner` (a `string`; optional). A `Group` SHALL have `uuid` and `name` (lazy). A `System` SHALL have `name`. An `Item` SHALL have `uuid` (optional), `name` and `type`, an `ItemType`. An `Experience` SHALL have `uuid` and `name` (lazy). "Lazy values" says what a lazy field is.

#### Scenario: Object with an owner
- **WHEN** an object whose message names its owner's UUID sends the avatar an instant message
- **THEN** the event's `sender.owner.uuid` is that UUID

#### Scenario: Object without a UUID
- **WHEN** an object's instant message does not say which object sent it
- **THEN** the event's `sender.uuid` is absent and its `sender.name` is the object's name

#### Scenario: Item of an object's offer
- **WHEN** an object gives the avatar the notecard `Rules`
- **THEN** the event's `item.name` is `Rules` and its `item.uuid` is absent

#### Scenario: A name that is lazy
- **WHEN** a handler for `im:avatar` reads `$ev.sender.display_name.ready()` and an avatar the bot has never looked up sends the avatar an instant message
- **THEN** the value is `false`, and `$ev.sender.name.ready()` is `true`

### Requirement: Sender
A `Sender` SHALL be an `Avatar`, an `Object` or a `System`. It SHALL have `kind`, an `EntityKind`; `name` and `uuid`, those of the member, `uuid` absent for a `System` and `name` lazy as an avatar's is; and `person`, a `lazy<Avatar?>`: the sender itself when it is an avatar, the owner of an object when the grid has said that an avatar owns it, and null otherwise. `person` SHALL be ready where the sender is an avatar or a `System` and where the `owner` of the object is ready, a `System` and a group's object ready with null.

#### Scenario: Person of an avatar
- **WHEN** Jane Doe sends the avatar an instant message
- **THEN** the event's `sender.kind` is `avatar` and its `sender.person.uuid` is Jane Doe's UUID

#### Scenario: Person of an object
- **WHEN** an object that the grid says Jane Doe owns sends the avatar an instant message
- **THEN** the event's `sender.kind` is `object` and its `sender.person.uuid` is Jane Doe's UUID

#### Scenario: Object of a group
- **WHEN** an object owned by a group sends the avatar an instant message
- **THEN** the event's `sender.person` is null, and `sender.person.ready()` is `true`

#### Scenario: A person that is looked up
- **WHEN** a handler for `im:object` reads `$ev.sender.person` and the instant message of an object does not say who owns it
- **THEN** the simulator is asked who owns the object, and the value is Jane Doe when it answers that she does

#### Scenario: A person the grid did not give
- **WHEN** the instant message of an object does not say who owns it, and the simulator does not answer who does within 5 seconds
- **THEN** `$ev.sender.person.get()` is null, and `$ev.sender.person.ready()` is `false`, as it was before the lookup

### Requirement: Fields of some members
A field that only some members of a `Sender` have SHALL read as absent on the others. A member's name in a path, `Avatar`, `Object` or `System`, SHALL narrow the value to that member: it reads as the value when the value is that member and as absent otherwise. A field that no member has SHALL be refused when the handler is checked.

#### Scenario: Owner of an avatar
- **WHEN** a handler for `im` reads `$ev.sender.owner` and Jane Doe sends the avatar an instant message
- **THEN** the value is absent

#### Scenario: Narrowed to a member
- **WHEN** a handler for `im` reads `$ev.sender.Avatar.uuid`
- **THEN** the value is the sender's UUID for a message of an avatar and absent for one of an object

#### Scenario: No such field
- **WHEN** a handler for `im` has the filter test `$ev.sender.colour == red` and is enabled
- **THEN** `enable` is answered with an error naming `colour`

### Requirement: Absent values
A field this capability calls optional, and a field that reads as absent under "Fields of some members", SHALL have no value at times. A field of an absent value SHALL be absent too. `event-handlers` says what a filter test and an action do with an absent value.

#### Scenario: Field of an absent value
- **WHEN** a handler for `im` reads `$ev.sender.owner.uuid` and an avatar sends the message
- **THEN** the value is absent

### Requirement: Equality
Two values SHALL be equal when they have one type and are the same: texts letter for letter; an `Avatar`, an `Object`, a `Group` or an `Experience` by UUID, an `Object` without a UUID being equal to nothing. An avatar written by name SHALL equal the avatar whose legacy name is the same as `message-send`, "Recipient resolution", compares names. A value of a union SHALL equal a value of one of its members only when it is that member and equal to it: a `Sender` SHALL equal an `Avatar` only when it is that avatar.

#### Scenario: Avatar by name
- **WHEN** a handler for `im:avatar` has the filter test `$ev.sender == jane.doe` and Jane Doe sends the avatar an instant message
- **THEN** the test holds

#### Scenario: Object of the avatar
- **WHEN** a handler for `im` has the filter test `$ev.sender.person == "Jane Doe"` and an object Jane Doe owns sends the avatar an instant message
- **THEN** the test holds, and a test `$ev.sender.Avatar == "Jane Doe"` does not

#### Scenario: Text
- **WHEN** a handler for `im` has the filter test `$ev.text == Hello` and the message is `hello`
- **THEN** the test does not hold

#### Scenario: Experience
- **WHEN** a handler for `request:experience` has the filter test `$ev.experience == 11111111-2222-3333-4444-555555555555` and a script asks the avatar into the experience of that UUID
- **THEN** the test holds

### Requirement: Avatar state
An `AvatarState` SHALL say where the bot's avatar is and how it sits: `region`, a `string`; `position`, a `Vector`, where it is in the region, optional; `raw`, a `Vector`, the position as the simulator last reported it, optional; `sitting`, a `Sitting`; and `seat`, an `Object`, present only while `sitting` is `object`. A `Vector` SHALL have `x`, `y` and `z`, each a `float`: metres east, north and up.

#### Scenario: Standing
- **WHEN** the avatar stands at 128, 128, 25 in the region `Blue Lagoon`
- **THEN** its state has `region` as `Blue Lagoon`, `position` and `raw` as 128, 128, 25, `sitting` as `none`, and no `seat`

#### Scenario: Seated on an object
- **WHEN** the simulator has confirmed the avatar's sit on a prim and has told where that prim is
- **THEN** its state has `sitting` as `object`, `seat.uuid` as the prim's UUID, `position` as the avatar's place in the region, and `raw` as its place relative to the prim

#### Scenario: Seated on the ground
- **WHEN** the bot has sat the avatar on the ground
- **THEN** its state has `sitting` as `ground` and no `seat`

#### Scenario: The numbers of a position
- **WHEN** the avatar stands at 128, 64, 25.5 in the region `Blue Lagoon`
- **THEN** its state has `position.x` as 128, `position.y` as 64 and `position.z` as 25.5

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

### Requirement: Request events
The bot SHALL fire one `request` event for every request of `permission-requests` that begins to wait, once the request has its number: `request:tp` for a teleport offer, `request:tprequest` for a request to be teleported to the avatar, `request:friend` for a friendship offer, `request:inventory` for an inventory offer, `request:group` for an invitation, `request:experience` for an experience request, and `request:script` for any other script permission request.

#### Scenario: A teleport offer
- **WHEN** Jane Doe offers the avatar a teleport
- **THEN** one `request:tp` event fires

#### Scenario: After the lookups
- **WHEN** a script asks for permission to trigger animations and the simulator says who owns its object two seconds later
- **THEN** the `request:script` event fires then, and not when the request arrived

#### Scenario: An experience
- **WHEN** a script asks the avatar to take part in an experience
- **THEN** one `request:experience` event fires, and no `request:script`

### Requirement: Requests that fire no event
No `request` event SHALL fire for a request that does not begin to wait: one RLV has the bot drop, one RLV has the bot accept, a teleport offer that answers a `requesttp`, and a script's request for a permission the bot never grants. A request that waits again after an `accept` could not be carried out SHALL fire no second event. A request that no longer waits when the bot comes to fire its event SHALL fire none.

#### Scenario: Dropped for RLV
- **WHEN** a collar holds `tplure` and Jane Doe offers the avatar a teleport
- **THEN** no `request` event fires

#### Scenario: Accepted for RLV
- **WHEN** a collar holds `acceptpermission` and its script asks for permission to take controls
- **THEN** the bot grants it and no `request` event fires

#### Scenario: Asked for
- **WHEN** `rslbot ctl requesttp "Jane Doe"` has been carried out and Jane Doe sends her offer
- **THEN** no `request` event fires

#### Scenario: Put back
- **WHEN** an inventory offer waits, `rslbot ctl accept inventory` is run, and the folder for it cannot be found
- **THEN** the offer waits again and no second `request:inventory` event fires

#### Scenario: Replaced before its event
- **WHEN** a script asks for permissions twice before the bot has fired the event of its first request
- **THEN** one `request:script` event fires, for the later request

### Requirement: What a request event carries
A `request` event SHALL carry `number`, an `int`: the number the request waits under (see `permission-requests`, "Numbers of waiting requests"). It SHALL carry `kinds`, a list of `RequestKind` with every kind of the request and never `multiple`; `kind`, a `RequestKind`, the one kind of `kinds` or `multiple` when there are several; `sender`, a `Sender`, absent only as "Who sent an invitation" says; and `text`, a `string`, optional: what the offer or request says.

#### Scenario: Number
- **WHEN** Jane Doe's teleport offer begins to wait as request 7
- **THEN** the `request:tp` event's `number` is 7

#### Scenario: One kind
- **WHEN** a script asks for permission to trigger animations
- **THEN** the event's `kind` is `anim` and its `kinds` holds `anim` alone

#### Scenario: Several kinds
- **WHEN** a script asks for permission to trigger animations and to take controls in one request
- **THEN** the event's `kind` is `multiple` and its `kinds` holds `anim` and `controls`

#### Scenario: Text
- **WHEN** Jane Doe offers friendship with the words `hello there`
- **THEN** the `request:friend` event's `text` is `hello there`

### Requirement: What a sort of request adds
A `request:inventory` event SHALL carry `item`: its `name`, its `type` as `inventory-list` names asset types, and its `uuid` where the offer says which item or folder it is. A `request:group` event SHALL carry `group`, a `Group`; `fee`, an `amount`, 0 for none; and `inviter_name`, a `string`. A `request:script` event SHALL carry `permissions`, the same list as `kinds`. A `request:experience` event SHALL carry `experience`: its `uuid` and, once the grid has told it, its `name`.

#### Scenario: A notecard
- **WHEN** Jane Doe gives the avatar the notecard `Rules`
- **THEN** the event's `item.name` is `Rules` and its `item.type` is `notecard`

#### Scenario: An invitation with a fee
- **WHEN** Jane Doe invites the avatar into `Builders`, which costs L$250 to join
- **THEN** the event's `group.name` is `Builders`, its `fee` is 250 and its `inviter_name` is `Jane Doe`

### Requirement: Who sent a request
The `sender` of a `request` event SHALL be an `Avatar` for a teleport offer, a request to be teleported, a friendship offer and an avatar's inventory offer, and an `Object` for a script's request and an object's inventory offer, without `uuid` for the latter. The object's `owner` SHALL be present only when the grid has confirmed it; an owner the request only names SHALL be in `claimed_owner`.

#### Scenario: Owner confirmed
- **WHEN** a script's request names `Jane Doe` as its object's owner and the simulator confirms an avatar owns the object
- **THEN** the event's `sender.owner` is the avatar Jane Doe, and `sender.claimed_owner` is absent

#### Scenario: Owner not confirmed
- **WHEN** the simulator does not say who owns the object within 10 seconds
- **THEN** the event's `sender.owner` is absent and `sender.claimed_owner` is `Jane Doe`

#### Scenario: An object's offer
- **WHEN** an object owned by Jane Doe gives the avatar an item
- **THEN** the event's `sender` is an object without `uuid`, whose `owner` is the avatar Jane Doe

### Requirement: Who sent an invitation
The `sender` of a `request:group` event SHALL be the inviter as an `Avatar`, and SHALL be absent when the grid did not find the inviter. Its `inviter_name` SHALL be the inviter's name as the invitation gives it, either way.

#### Scenario: Inviter found
- **WHEN** Jane Doe invites the avatar into a group and the grid finds her
- **THEN** the event's `sender` is the avatar Jane Doe with her UUID

#### Scenario: Inviter not found
- **WHEN** Jane Doe invites the avatar into a group and the grid finds no avatar of that name
- **THEN** the event's `sender` is absent and its `inviter_name` is `Jane Doe`

### Requirement: Permissions RLV grants
A `request:script` event SHALL carry `granted`, a list of `RequestKind`: those of its `permissions` that RLV has the bot grant whatever a handler decides, which are `attach` and `controls` while `acceptpermission` is in force (see `rlv-restrictions`, "Acceptances that RLV switches on"). It SHALL be empty otherwise.

#### Scenario: Controls under acceptpermission
- **WHEN** a collar holds `acceptpermission` and a script asks for permission to trigger animations and to take controls in one request
- **THEN** the `request:script` event's `permissions` holds `anim` and `controls`, and its `granted` holds `controls`

#### Scenario: Without RLV
- **WHEN** RLV is off and the same request arrives
- **THEN** the event's `granted` is empty

### Requirement: Lists of values
A field SHALL be able to hold a list of values of one type, in order: `kinds`, `permissions` and `granted` of a `request` event are lists of `RequestKind`, and `buttons` of a `dialog` event is a list of `string`. A list of values SHALL have no written form and no fields. A filter SHALL read it only on the left of `in` and `not in` (see `event-handlers`, "Membership of a list of values") and of `contains` and `not contains` (see `event-handlers`, "A value among a list's values"), A pause key SHALL take none, and a command of an action SHALL take one only as the value of a for block (see `for-blocks`), as the argument of a call for a parameter that is a list (see `subroutines`, "A list or a set as an argument"), and as a kind to grant after `accept` (see `event-handlers`, "Granting part of a request").

#### Scenario: Not compared as one value
- **WHEN** a handler for `request:script` gets the filter test `$ev.kinds == anim` and is enabled
- **THEN** `enable` is answered with an error naming `$ev.kinds` and `in`

#### Scenario: No pause key
- **WHEN** a handler for `request:script` gets the pause key `$ev.permissions` and is enabled
- **THEN** `enable` is answered with an error naming `$ev.permissions`

#### Scenario: No label
- **WHEN** a handler for `dialog:buttons` has the action `dialog answer $ev $ev.buttons` and is enabled
- **THEN** `enable` is answered with an error naming `$ev.buttons`

#### Scenario: Gone through by a for block
- **WHEN** a handler for `dialog:buttons` has the block `for label in $ev.buttons` with `say $locals.label`, and a menu with the buttons `Yes` and `No` arrives
- **THEN** the avatar says `Yes` and then `No`

### Requirement: The request as a value
In a handler for `request` or for one of its events, `$ev` SHALL be a value of the type `Request`: the request the event tells of, which `accept` and `decline` in an action take (see `event-handlers`, "Answering a request"). An event of any other name SHALL NOT be a `Request`. A `Request` SHALL have no written form, and no filter test and no pause key SHALL take one as a whole.

#### Scenario: A request
- **WHEN** a handler for `request:friend` has the action `decline $ev` and is enabled
- **THEN** `enable` succeeds

#### Scenario: Not a request
- **WHEN** a handler for `im:avatar` has the action `accept $ev` and is enabled
- **THEN** `enable` is answered with an error naming `$ev` and `Request`

### Requirement: Types of a request's fields
For a filter, a pause key and an action, the fields of a `request` event SHALL have these types: `number` an `int`; `kind` a `RequestKind`; `kinds`, `permissions` and `granted` lists of `RequestKind`; `text` a `string`, optional; `item` an `Item`; `group` a `Group`; `fee` an `amount`; `inviter_name` a `string`; and `experience` an `Experience`.

#### Scenario: A free invitation
- **WHEN** a handler for `request:group` has the filter test `$ev.fee == 0` and Jane Doe invites the avatar into a group that costs nothing to join
- **THEN** the test holds, and it does not hold for an invitation into a group that costs L$250

#### Scenario: The inviter's name
- **WHEN** a handler for `request:group` has the filter test `$ev.inviter_name == "Jane Doe"` and Jane Doe invites the avatar into a group
- **THEN** the test holds

#### Scenario: A pause for each request
- **WHEN** a handler for `request` has the pause key `$ev.number`
- **THEN** `enable` succeeds, and each request has a pause of its own

### Requirement: Type of a request's sender
The `sender` of a `request` event SHALL have the type `Avatar` on `request:tp`, `request:tprequest`, `request:friend` and `request:group`, the type `Object` on `request:script` and `request:experience`, and the type `Sender` on `request:inventory` and on the family `request`. It SHALL be optional on `request:group` and on the family, where an invitation's inviter may be absent (see "Who sent an invitation").

#### Scenario: Narrowed by the event
- **WHEN** a handler for `request:tp` has the action `im $ev.sender "on my way"` and is enabled
- **THEN** `enable` succeeds

#### Scenario: Sender of the family
- **WHEN** a handler for `request` has the action `im $ev.sender "on my way"` and is enabled
- **THEN** `enable` is answered with an error naming `Sender` and `Avatar`

#### Scenario: Inviter not found
- **WHEN** a handler for `request:group` has the action `im $ev.sender thanks`, and an invitation arrives whose inviter the grid did not find
- **THEN** the firing is given up, as `event-handlers`, "An absent value in a firing", says

### Requirement: Fields of some events of a family
A handler made for a family SHALL be able to read a field that only some of the family's events carry. Such a field SHALL be optional there: it reads as absent on an event that does not carry it. A field that none of the family's events carries SHALL be refused when the handler is checked.

#### Scenario: A field of one sort
- **WHEN** a handler for `request` has the filter test `$ev.fee == 0`
- **THEN** `enable` succeeds, the test holds for an invitation that costs nothing, and it does not hold for a teleport offer, which has no `fee`

#### Scenario: No such field
- **WHEN** a handler for `request` has the filter test `$ev.price == 0` and is enabled
- **THEN** `enable` is answered with an error naming `price`

### Requirement: Order of values
A value of the type `int`, `float`, `amount`, `channel`, `duration` or `time` SHALL have an order: of two numbers the lesser is the smaller, of two spans the shorter, and of two moments the earlier. Two values SHALL be put in order only when they have one type. No other type SHALL have an order: not a `string`, a `bool`, a `uuid` or an enum, nor an `Avatar`, an `Object`, a `Group`, an `Experience`, a `Vector` or an `AvatarState`.

#### Scenario: Amounts
- **WHEN** a handler for `request:group` has the filter test `$ev.fee > 100` and Jane Doe invites the avatar into a group that costs L$250 to join
- **THEN** the test holds, and it does not hold for an invitation into a group that costs L$100

#### Scenario: Spans
- **WHEN** a handler has the parameter `wait` of the type `duration` with the value `90s` and the filter test `$params.wait < 2m`
- **THEN** the test holds, and with the value `2m` it does not

#### Scenario: Moments
- **WHEN** a handler for `im` has the filter test `$ev.sent_at < $ev.time` and the grid hands the avatar a message that was stored an hour before
- **THEN** the test holds

#### Scenario: A type without an order
- **WHEN** a handler for `im` has the filter test `$ev.text < b` and is enabled
- **THEN** `enable` is answered with an error naming `string`

#### Scenario: Channels
- **WHEN** a handler for `sent:chat` has the filter test `$ev.channel > 0` and `rslbot ctl say /5 open` is run
- **THEN** the test holds, and it does not hold for `rslbot ctl say hello`

#### Scenario: Floats
- **WHEN** a handler has the filter test `$me.state.position.z > 100` and the avatar stands at 128, 128, 250.5
- **THEN** the test holds, and it does not hold while the avatar stands at 128, 128, 25

### Requirement: Chat events
The bot SHALL fire one `chat` event for every line of local chat it records under the kind `whisper`, `say`, `shout`, `debug`, `region`, `owner` or `direct` (see `message-log`, "Read local chat"), named `chat:` and that kind. It SHALL fire the event when the line arrives, without waiting for any name. The event SHALL carry `sender`, a `Sender`, and `text`, a `string`: the line as it was said.

#### Scenario: An avatar speaks
- **WHEN** Jane Doe says `hello` within chat range
- **THEN** one `chat:say` event fires, its `text` is `hello` and its `sender.name` is `Jane Doe`

#### Scenario: Volume
- **WHEN** Jane Doe shouts `over here` and then whispers `psst`
- **THEN** a `chat:shout` event fires and then a `chat:whisper` event

#### Scenario: A script speaks to its owner
- **WHEN** an object the avatar owns says `ready` with `llOwnerSay`
- **THEN** one `chat:owner` event fires, and its `sender.kind` is `object`

#### Scenario: An RLV command is chat too
- **WHEN** RLV is on and a collar says `@sendim=n` to its owner
- **THEN** the restriction is kept as it is without a handler, and one `chat:owner` event fires with the text `@sendim=n`

#### Scenario: The family
- **WHEN** a handler is made for `chat`, Jane Doe says `hello` and an object says `tick` to the avatar alone with `llRegionSayTo`
- **THEN** the handler is handed a `chat:say` event and a `chat:direct` event

### Requirement: Chat that fires no event
The bot SHALL fire no `chat` event for a line the avatar itself said, which the simulator sends back to it; for a line RLV keeps from the avatar (see `rlv-restrictions`, "Chat the avatar hears"); for a line of a chat type the bot does not know; nor for what `message-log` does not record: typing notices, lines without text and lines the simulator marks as not audible.

#### Scenario: The avatar's own line
- **WHEN** `rslbot ctl say hello` is run and the simulator sends the line back to the avatar
- **THEN** the line is recorded, no `chat` event fires, and one `sent:chat` event has fired

#### Scenario: What a handler said
- **WHEN** the handler `greet` for `chat:say` has the action `say hello`, and Jane Doe says `hi`
- **THEN** `greet` acts once: the `hello` the simulator sends back hands it no event

#### Scenario: Hidden by RLV
- **WHEN** a collar holds `recvchat` and Jane Doe says `hello`
- **THEN** no `chat` event fires

#### Scenario: A chat type the bot does not know
- **WHEN** the simulator delivers a line of chat type 42, which is recorded under the kind `type-42`
- **THEN** no `chat` event fires

### Requirement: Who said a line of chat
The `sender` of a `chat` event SHALL be an `Avatar` for a line of an avatar, with the name the line gives; an `Object` for a line of an object, with its UUID and its name; and a `System` otherwise. The `owner` of such an `Object` SHALL be an `Avatar` of the UUID the simulator gives as the object's owner, and absent when it gives none. Chat does not say whether a group owns an object, so a group's UUID is read as an avatar's there.

#### Scenario: An object of an avatar
- **WHEN** an object Jane Doe owns says `tick` in local chat
- **THEN** the event's `sender.name` is the object's name and its `sender.person.uuid` is Jane Doe's UUID

#### Scenario: An object of a group
- **WHEN** an object deeded to a group says `tick`, and a handler for `chat` has the filter test `$ev.sender.person in $friends`
- **THEN** the event's `sender.owner.uuid` is the group's UUID, and the test does not hold

#### Scenario: Display name not known yet
- **WHEN** an avatar the bot has never looked up says `hello`
- **THEN** the event's `sender.name` is present and its `sender.display_name` is absent

### Requirement: Sent chat events
The bot SHALL fire one `sent:chat` event for every line of chat that a `say`, `shout` or `whisper` command hands to the simulator connection (see `message-send`), whichever interface or handler gave the command. It SHALL carry `text`, a `string`: the line as it went out; `channel`, a `channel`: where it was said; `auto`, a `bool` that is `false`; and `by`, a `SentBy`: `operator` or `handler`. It SHALL carry no `to`.

#### Scenario: Operator's line
- **WHEN** `rslbot ctl say hello there` is run and the line goes out
- **THEN** one `sent:chat` event fires with the text `hello there`, `channel` as `0`, `auto` as `false` and `by` as `operator`

#### Scenario: On a channel
- **WHEN** `rslbot ctl say /5 open` is run
- **THEN** one `sent:chat` event fires with the text `open` and `channel` as `5`

#### Scenario: Line of a handler
- **WHEN** a handler's action says `hello` in local chat
- **THEN** one `sent:chat` event fires with `by` as `handler`

#### Scenario: Redirected by RLV
- **WHEN** a collar holds `redirchat:8` and `rslbot ctl say hello` is run
- **THEN** one `sent:chat` event fires with `channel` as `8`, and none with `channel` as `0`

#### Scenario: Refused line
- **WHEN** `rslbot ctl say hello` is run while the bot is between logins
- **THEN** no `sent:chat` event fires

#### Scenario: A field of the other sent event
- **WHEN** a handler for `sent` reads `$ev.to` and `$ev.channel`, `rslbot ctl say hello` is run and then `rslbot ctl im "Jane Doe" hello`
- **THEN** `to` is absent and `channel` is `0` for the first event, and `to` is Jane Doe and `channel` is absent for the second

### Requirement: Chat the bot says without a command
The bot SHALL fire no `sent:chat` event for chat that no `say`, `shout` or `whisper` command said: what it says on a channel in answer to an RLV query (see `rlv-commands`), and what it says to answer a script's dialog (see `script-dialogs`).

#### Scenario: Answer to a query
- **WHEN** RLV is on, a collar says `@versionnew=2222` to its owner and the bot answers on channel 2222
- **THEN** no `sent:chat` event fires

#### Scenario: Answer to a dialog
- **WHEN** dialog 6 waits with the button `Green`, `rslbot ctl dialog answer 6 Green` is run and the bot says `Green` on the dialog's channel
- **THEN** no `sent:chat` event fires

### Requirement: Group chat events
The bot SHALL fire one `group:chat` event for every line it records as a group message of kind `chat` (see `group-chat`, "Read group chat"), when the line arrives and without waiting for any name. It SHALL carry `group`, a `Group`: the group whose chat it is, with the name the bot knows for it; `sender`, an `Avatar`: who said the line, with the name the line gives, absent when the line names nobody; and `text`, a `string`.

#### Scenario: Someone speaks in a group
- **WHEN** the avatar is in `Builders` and Jane Doe says `anyone around?` in the group's chat
- **THEN** one `group:chat` event fires, its `group.name` is `Builders`, its `sender.name` is `Jane Doe` and its `text` is `anyone around?`

#### Scenario: First line of a session
- **WHEN** nobody has spoken in `Builders` since the bot logged in, and Jane Doe then says `hello` and `anyone?`
- **THEN** two `group:chat` events fire, in that order

#### Scenario: Display name not known yet
- **WHEN** an avatar the bot has never looked up speaks in `Builders`
- **THEN** the event's `sender.name` is present and its `sender.display_name` is absent

### Requirement: Group notice events
The bot SHALL fire one `group:notice` event for every group notice it records (see `group-chat`, "Read group notices"). It SHALL carry `group`, `sender` and `text` as a `group:chat` event does, `sender` absent when the notice does not give its sender's UUID; `subject` and `attachment`, each a `string` that is absent for a notice without one; `offline`, a `bool` that is `true` for a stored notice; and `sent_at`, a `time` present only for such a notice.

#### Scenario: Notice
- **WHEN** Jane Doe sends the group `Builders` a notice with the subject `Meeting` and the text `Tonight at eight`
- **THEN** one `group:notice` event fires with `subject` as `Meeting`, `text` as `Tonight at eight`, `offline` as `false`, and `attachment` and `sent_at` absent

#### Scenario: Notice with an attachment
- **WHEN** a notice carries the notecard `Agenda`
- **THEN** the event's `attachment` is `Agenda`

#### Scenario: Notice without a subject
- **WHEN** a notice's text holds no subject, and a handler for `group:notice` has the filter test `$ev.subject not contains meeting`
- **THEN** the event's `subject` is absent and the test does not hold

#### Scenario: Stored notice
- **WHEN** a notice was sent at 09:00 while the avatar was offline and the bot fetches it at 10:00
- **THEN** the event's `offline` is `true`, its `sent_at` is 09:00 and its `time` is 10:00

#### Scenario: Sender not named
- **WHEN** a notice does not give its sender's UUID
- **THEN** the event's `sender` is absent, and its `group` is present

### Requirement: Group messages that fire no event
The bot SHALL fire no `group` event for a line of group chat that RLV blocks (see `rlv-restrictions`, "Group chat the avatar receives"), nor for what `group-chat` does not record: a line of a conference, a line the avatar itself said that the grid delivers back, typing notices and the grid's messages about who is in a session.

#### Scenario: Blocked by RLV
- **WHEN** a collar holds `recvim` and Jane Doe says `hello` in `Builders`
- **THEN** the line is recorded with the text `(blocked by RLV: recvim)` and no `group:chat` event fires

#### Scenario: A group excepted
- **WHEN** a collar holds `recvim` and `recvim:Builders`, and Jane Doe says `hello` in `Builders`
- **THEN** one `group:chat` event fires with the text `hello`

#### Scenario: A notice is never blocked
- **WHEN** a collar holds `recvim` and Jane Doe sends `Builders` a notice
- **THEN** one `group:notice` event fires

#### Scenario: Conference
- **WHEN** Jane Doe starts a conference with the avatar and John Roe and says `hi both`
- **THEN** no `group` event fires

#### Scenario: The avatar's own line comes back
- **WHEN** the bot says `hi` in `Builders` on command and the grid delivers that line back to the avatar
- **THEN** one `sent:group` event has fired and no `group:chat` event fires

### Requirement: Sent group chat events
The bot SHALL fire one `sent:group` event for every line that a `group chat` command hands to the simulator connection (see `group-chat`, "Group chat command"), whichever interface or handler gave the command. It SHALL carry `to`, a `Group`: the group the line was said in; `text`, a `string`; `auto`, a `bool` that is `false`; and `by`, a `SentBy`: `operator` or `handler`.

#### Scenario: Operator's line
- **WHEN** `rslbot ctl group chat Builders see you at eight` is run and the line goes out
- **THEN** one `sent:group` event fires with `to.name` as `Builders`, the text `see you at eight`, `auto` as `false` and `by` as `operator`

#### Scenario: Owner's line through XMPP
- **WHEN** the `groups` channel is on, an owner sends `brb` to the address of `Builders` and the line goes out
- **THEN** one `sent:group` event fires with `by` as `operator`

#### Scenario: Line of a handler
- **WHEN** a handler's action says a line in `Builders`
- **THEN** one `sent:group` event fires with `by` as `handler`

#### Scenario: After the session was entered
- **WHEN** nobody has spoken in `Builders` since the bot logged in and `rslbot ctl group chat Builders hello` is run
- **THEN** no `sent:group` event fires while the bot enters the session, and one fires when the line has been sent

#### Scenario: Refused line
- **WHEN** a `group chat` command is refused because the avatar is not in the group, or because a collar holds `sendim`
- **THEN** no `sent:group` event fires

### Requirement: Whom a sent event went to
For a handler made for the family `sent`, `to` SHALL be an `Avatar` or a `Group`: the avatar on a `sent:im` event, the group on a `sent:group` event, and absent on a `sent:chat` event. Its `kind` SHALL say which, and a member's name in a path, `Avatar` or `Group`, SHALL narrow it, as "Fields of some members" says of a `Sender`. On `sent:im` the type of `to` SHALL be `Avatar`, and on `sent:group` `Group`.

#### Scenario: Which of the two
- **WHEN** a handler for `sent` has the filter test `$ev.to.kind == group`
- **THEN** the test holds for a line the bot said in `Builders`, and it holds neither for an instant message to Jane Doe nor for a line of local chat

#### Scenario: Narrowed to the avatar
- **WHEN** a handler for `sent` reads `$ev.to.Avatar.uuid`
- **THEN** the value is Jane Doe's UUID for an instant message to her and absent for a line said in `Builders`

#### Scenario: No avatar by itself
- **WHEN** `greet` for `im:avatar` has the pause key `$ev.sender`, `greet:seen` is for `sent` and has the action `handler greet pause start $ev.to`, and `handler greet:seen enable` is run
- **THEN** the command is answered with an error naming `greet:seen`, `Avatar | Group` and `Avatar`; with `greet:seen` made for `sent:im` it succeeds

### Requirement: Money events
The bot SHALL fire one `money` event for every transaction it records (see `transaction-log`), with or without a `[payments]` table: `money:received`, `money:spent`, `money:paid`, `money:failed` or `money:unconfirmed`, as the record's kind is. It SHALL fire when the bot learns the outcome, without waiting for the record's names, and its `time` SHALL be the record's.

#### Scenario: Payment received
- **WHEN** Jane Doe pays the bot's avatar L$50
- **THEN** one `money:received` event fires, before the grid has answered the lookup of her display name

#### Scenario: The bot's payment
- **WHEN** `rslbot ctl pay 25 avatar "Jane Doe"` is run and the grid confirms the payment
- **THEN** exactly one `money` event fires, and it is `money:paid`

#### Scenario: Refused by the grid
- **WHEN** the same command is sent and the grid reports that the payment failed
- **THEN** one `money:failed` event fires

#### Scenario: Not confirmed, then confirmed late
- **WHEN** a payment of L$25 is not confirmed within 15 seconds, and the grid confirms it a minute later
- **THEN** a `money:unconfirmed` event fires when the wait ends, and a `money:spent` event when the report comes

#### Scenario: Spent from a viewer
- **WHEN** the grid reports that the avatar paid L$10 for an upload that a viewer made on the same account
- **THEN** one `money:spent` event fires

#### Scenario: Payments switched off
- **WHEN** the config has no `[payments]` table and Jane Doe pays the avatar L$50
- **THEN** one `money:received` event fires all the same

#### Scenario: A group's fee
- **WHEN** the bot joins `Builders` for L$250 on the operator's command and the grid reports the fee as paid
- **THEN** exactly one `money:paid` event fires for it

### Requirement: Transactions that fire no event
The bot SHALL fire no `money` event for what `transaction-log` does not record: a report that carries a balance and no transaction, a report the grid sends a second time, and a payment that is refused before it is sent. It SHALL fire none for a row it reads back from the transactions file, nor for a payment it records as `unconfirmed` because the bot stops.

#### Scenario: Balance only
- **WHEN** the grid answers the bot's request for the balance
- **THEN** no `money` event fires

#### Scenario: Reported twice
- **WHEN** the grid reports that Jane Doe paid the avatar L$50 and sends the same report again with the same transaction id
- **THEN** one `money:received` event fires

#### Scenario: Refused before it was sent
- **WHEN** a `pay` command is refused for the limit
- **THEN** no `money` event fires

#### Scenario: Rows of the file
- **WHEN** the bot starts with a transactions file that holds a `received` row of an hour ago, and a handler for `money` is enabled by the startup script
- **THEN** the handler is handed no event for that row

#### Scenario: Stopped while a payment waits
- **WHEN** the bot is stopped two seconds after it sent a payment that the grid has not confirmed
- **THEN** the payment is recorded as `unconfirmed` and no `money:unconfirmed` event fires

### Requirement: What a money event carries
Every `money` event SHALL carry `kind`, a `TransactionKind`: the record's kind, which is the last word of the event's name; `amount`, an `amount`; `balance`, an `int` that is absent when the record has no balance; `text`, a `string`: the record's text; and `code`, an `int`: the grid's number for the kind of transaction, the record's `type`. The five events SHALL have the same fields.

#### Scenario: Payment with a description
- **WHEN** Jane Doe pays the avatar L$5 with the description `for the hat`, leaving it L$1005
- **THEN** the event's `kind` is `received`, its `amount` is 5, its `balance` is 1005, its `text` is `Jane Doe paid you L$5: for the hat` and its `code` is 5001

#### Scenario: No balance
- **WHEN** a payment of L$25 is not confirmed, and a handler for `money` has the filter test `$ev.balance < 100`
- **THEN** the `money:unconfirmed` event's `balance` is absent and the test does not hold

#### Scenario: A sum to compare
- **WHEN** a handler for `money:received` has the filter test `$ev.amount >= 100`, and Jane Doe pays the avatar L$50 and then L$100
- **THEN** the test holds for the second payment only

#### Scenario: The kind in a family
- **WHEN** a handler for `money` has the filter test `$ev.kind != failed`
- **THEN** the test holds for a payment the avatar received and does not hold for a payment the grid refused

#### Scenario: A group's fee by its number
- **WHEN** a handler for `money:paid` has the filter test `$ev.code == 1004` and the bot joins `Builders` for L$250
- **THEN** the test holds, and it does not hold for a payment to Jane Doe

### Requirement: The other party of a transaction
A `money` event SHALL carry `party`, an `Avatar` or a `Group`: the record's other party, the owner for a payment to an object, and absent when the record names none. Its `kind` SHALL say which of the two it is, and a member's name in a path, `Avatar` or `Group`, SHALL narrow it, as "Whom a sent event went to" says of `to`.

#### Scenario: An avatar that paid
- **WHEN** Jane Doe pays the avatar L$50
- **THEN** the event's `party.kind` is `avatar` and its `party.uuid` is Jane Doe's UUID

#### Scenario: A payout from an object
- **WHEN** an object of Jane Doe pays the avatar L$10
- **THEN** the event's `party` is Jane Doe and its `object` is absent

#### Scenario: A group
- **WHEN** the bot joins `Builders` for L$250 and the grid reports the fee
- **THEN** the event's `party.kind` is `group`, its `party.uuid` is the group's UUID and its `party.Avatar` is absent

#### Scenario: A friend's payment
- **WHEN** a handler for `money:received` has the filter test `$ev.party in $friends`, and Jane Doe, a friend, and John Roe, who is none, each pay the avatar
- **THEN** the test holds for Jane Doe's payment only

#### Scenario: Thanks to an avatar
- **WHEN** the handler `tips` for `money:received` has the action `im $ev.party.Avatar "Thank you!"` and Jane Doe pays the avatar L$50
- **THEN** Jane Doe receives `Thank you!` as an automatic response

#### Scenario: No avatar by itself
- **WHEN** `tips` has the action `im $ev.party "Thank you!"` and `handler tips enable` is run
- **THEN** the command is answered with an error naming `Avatar | Group` and `Avatar`

#### Scenario: Paid by a group
- **WHEN** `tips` has the action `im $ev.party.Avatar "Thank you!"` and a group pays the avatar L$10
- **THEN** the firing is given up as `event-handlers`, "An absent value in a firing", says, and no instant message goes out

### Requirement: Names of the other party
The `name` of a `party` that is an avatar SHALL be present only when the bot knows it as the event fires: the login name a payment of the bot found for whom it pays, or a name the bot has looked up before. Its `display_name` SHALL be present only when the bot has looked it up before. The `name` of a `party` that is a group SHALL be present only when the group is one of the avatar's groups.

#### Scenario: Name not known yet
- **WHEN** Jane Doe, whose names the bot has not looked up, pays the avatar L$50
- **THEN** the event's `party.name` and `party.display_name` are absent, and the record that is written later has both

#### Scenario: Name known
- **WHEN** Jane Doe has sent the avatar an instant message before and then pays it L$50
- **THEN** the event's `party.name` is `Jane Doe`

#### Scenario: The bot's payment
- **WHEN** `rslbot ctl pay 25 avatar jane.doe` is run, the bot finds the avatar `Jane Doe` for that name, and the grid confirms the payment
- **THEN** the `money:paid` event's `party.name` is `Jane Doe`

#### Scenario: One of the avatar's groups
- **WHEN** the grid reports that `Builders`, a group the avatar is in, paid the avatar L$10
- **THEN** the event's `party.name` is `Builders`

### Requirement: The object of a payment
A `money` event SHALL carry `object`, an `Object`, only when it is the event of a payment of the bot to an object: `money:paid`, `money:failed` or `money:unconfirmed`. Its `uuid` and `name` SHALL be the object's as the record has them, and its `owner` SHALL be the event's `party`. On every other `money` event `object` SHALL be absent.

#### Scenario: Payment to a vendor
- **WHEN** `rslbot ctl pay 100 object <uuid>` pays the vendor `Hat Vendor` of Jane Doe
- **THEN** the `money:paid` event's `object.name` is `Hat Vendor`, its `object.uuid` is the vendor's, and its `object.owner` and its `party` are Jane Doe

#### Scenario: Payment to an avatar
- **WHEN** `rslbot ctl pay 25 avatar "Jane Doe"` is run and the grid confirms the payment
- **THEN** the event's `object` is absent

#### Scenario: Only payments to objects
- **WHEN** a handler for `money` has the filter test `$ev.object.name starts Hat`
- **THEN** the test holds for the payment to `Hat Vendor`, and it does not hold for a payment to an avatar nor for one the avatar received

### Requirement: Whose payment a money event is
A `money` event of a payment of the bot SHALL carry `by`, a `SentBy`: `handler` for a payment a handler gave, and `operator` for one given through `ctl`, `xmpp` or `web`, the fee of a group the avatar joins on such a command among them. On every other `money` event `by` SHALL be absent, a `money:spent` that confirms a payment late among them.

#### Scenario: The operator's payment
- **WHEN** `rslbot ctl pay 25 avatar "Jane Doe"` is run and the grid confirms the payment
- **THEN** the `money:paid` event's `by` is `operator`

#### Scenario: A handler's payment
- **WHEN** the handler `refund` of `event-handlers` pays Jane Doe L$50 and the grid confirms the payment
- **THEN** the `money:paid` event's `by` is `handler`

#### Scenario: A handler's payment that fails
- **WHEN** the grid reports that the payment of `refund` failed
- **THEN** the `money:failed` event's `by` is `handler`

#### Scenario: Money that came in
- **WHEN** Jane Doe pays the avatar L$50 and a handler for `money` has the filter test `$ev.by != handler`
- **THEN** the `money:received` event's `by` is absent and the test does not hold

#### Scenario: Confirmed late
- **WHEN** a payment of a handler is not confirmed within 15 seconds and the grid confirms it a minute later
- **THEN** the `money:unconfirmed` event's `by` is `handler` and the `money:spent` event's `by` is absent

#### Scenario: The operator's payments only
- **WHEN** a handler for `money:paid` has the filter test `$ev.by == operator`
- **THEN** the test holds for the operator's payment and not for the payment of `refund`

#### Scenario: A failed payment of a viewer
- **WHEN** the grid reports as failed a payment that a viewer made on the same account
- **THEN** the `money:failed` event's `by` is absent

### Requirement: Dialog events
The bot SHALL fire one `dialog` event for every dialog it reads (see `script-dialogs`, "Read script dialogs"), when the dialog begins to wait: `dialog:buttons` for a menu and `dialog:text` for a text box. It SHALL fire whatever RLV restrictions are in force, and SHALL ask the grid nothing before it fires.

#### Scenario: Menu
- **WHEN** the object `Vendor` sends the avatar a dialog with the buttons `Red`, `Green` and `Blue`
- **THEN** one `dialog:buttons` event fires

#### Scenario: Text box
- **WHEN** an object sends the avatar a text box asking for a door code
- **THEN** one `dialog:text` event fires

#### Scenario: Menu sent again
- **WHEN** dialog 5 of `Vendor` on channel -7700 waits and `Vendor` sends another dialog on that channel
- **THEN** a second `dialog:buttons` event fires, for dialog 6

#### Scenario: Under restrictions
- **WHEN** a collar holds `recvim` and `recvchat` and `Vendor` sends the avatar a dialog
- **THEN** one `dialog:buttons` event fires

### Requirement: What a dialog event carries
A `dialog` event SHALL carry `number`, an `int`: the dialog's number; `text`, a `string`, with its line ends; `channel`, a `channel`; `kind`, a `DialogKind`; and `buttons`, a list of `string`: the labels in the dialog's order, which holds nothing for a text box.

#### Scenario: A menu's fields
- **WHEN** `Vendor` sends a dialog that becomes dialog 6, with the text `Pick a colour`, the channel -7700 and the buttons `Red`, `Green` and `Blue`
- **THEN** the event's `number` is 6, its `text` is `Pick a colour`, its `channel` is -7700, its `kind` is `buttons`, and its `buttons` holds `Red`, `Green` and `Blue` in that order

#### Scenario: A text box has no buttons
- **WHEN** a text box arrives and a handler for `dialog` has the filter test `$ev.buttons contains Yes`
- **THEN** the event's `kind` is `text`, its `buttons` holds nothing, and the test does not hold

#### Scenario: The channel
- **WHEN** a handler for `dialog` has the filter test `$ev.channel == -7700`
- **THEN** the test holds for the menu of `Vendor` on channel -7700 and not for its menu on -7701

#### Scenario: The text
- **WHEN** a handler for `dialog:buttons` has the filter test `$ev.text starts "Pick a"`
- **THEN** the test holds for the dialog with the text `Pick a colour`

### Requirement: The object of a dialog
A `dialog` event SHALL carry `object`, an `Object`: its `uuid` and `name` the object's, and its `claimed_owner` the owner's name as the dialog gives it. Its `owner` SHALL be present only when the dialog carries the owner's UUID: an `Avatar` of that UUID and that name when the dialog gives a first name, and a `Group` otherwise.

#### Scenario: An avatar's object
- **WHEN** `Vendor`, owned by Jane Doe, sends a dialog that carries her UUID
- **THEN** the event's `object.name` is `Vendor`, its `object.owner.kind` is `avatar`, its `object.owner.uuid` is Jane Doe's and its `object.claimed_owner` is `Jane Doe`

#### Scenario: A friend's object
- **WHEN** a handler for `dialog` has the filter test `$ev.object.owner in $friends` and Jane Doe is a friend
- **THEN** the test holds for the dialog of `Vendor`, and not for one of an object John Roe owns

#### Scenario: A group's object
- **WHEN** a dialog arrives with an empty first name, the last name `Builders` and the group's UUID
- **THEN** the event's `object.owner.kind` is `group` and its `object.owner.Avatar` is absent

#### Scenario: No owner UUID
- **WHEN** a simulator sends a dialog of an object of Jane Doe without the block that carries the owner's UUID, and a handler has the filter test `$ev.object.owner in $friends`
- **THEN** the event's `object.owner` is absent, its `object.claimed_owner` is `Jane Doe`, and the test does not hold

#### Scenario: The object itself
- **WHEN** a handler for `dialog` has the filter test `$ev.object == ` followed by the UUID of `Vendor`
- **THEN** the test holds for every dialog of `Vendor` and for no other object's

### Requirement: The dialog as a value
In a handler for `dialog` or one of its events, `$ev` SHALL be a value of the type `Dialog`: the dialog the event tells of, which `dialog answer` and `dialog ignore` in an action take. `dialog` of a `dialog_closed` event SHALL be a `Dialog` too, with the fields of a `dialog` event. A `Dialog` SHALL have no written form, and no filter test and no pause key SHALL take one as a whole.

#### Scenario: A dialog
- **WHEN** a handler for `dialog:buttons` has the action `dialog ignore $ev` and is enabled
- **THEN** `enable` succeeds

#### Scenario: Not a dialog
- **WHEN** a handler for `im:object` has the action `dialog ignore $ev` and is enabled
- **THEN** `enable` is answered with an error naming `$ev` and `Dialog`

#### Scenario: Fields of a closed dialog
- **WHEN** dialog 6 of `Vendor` is answered and a handler for `dialog_closed` reads `$ev.dialog.number` and `$ev.dialog.object.name`
- **THEN** the values are 6 and `Vendor`

#### Scenario: No pause key
- **WHEN** a handler for `dialog` gets the pause key `$ev` and is enabled
- **THEN** `enable` is answered with an error naming `$ev`, and with the pause key `$ev.object` it succeeds

### Requirement: Dialog closed events
The bot SHALL fire one `dialog_closed` event for every dialog that is closed (see `script-dialogs`, "History of closed dialogs"): `dialog_closed:answered` or `dialog_closed:ignored`. It SHALL carry `dialog`; `answer`, a `string`: what was sent, absent for an ignored dialog; and `by`, a `SentBy`: `handler` for a command of a handler and `operator` for any other. A dialog forgotten while it waited SHALL fire none.

#### Scenario: Answered by the operator
- **WHEN** `rslbot ctl dialog answer 6 Green` is carried out
- **THEN** one `dialog_closed:answered` event fires with `dialog.number` as 6, `answer` as `Green` and `by` as `operator`

#### Scenario: Ignored
- **WHEN** `rslbot ctl dialog ignore 6` is run
- **THEN** one `dialog_closed:ignored` event fires, and its `answer` is absent

#### Scenario: Answered by a handler
- **WHEN** a handler of `event-handlers` answers dialog 6 with `dialog answer $ev Green`
- **THEN** one `dialog_closed:answered` event fires with `by` as `handler`

#### Scenario: Answered through XMPP
- **WHEN** an owner answers dialog 6 on the dialogs contact of the XMPP gateway
- **THEN** one `dialog_closed:answered` event fires with `by` as `operator`

#### Scenario: An empty text
- **WHEN** a text box is answered with the empty text
- **THEN** the event's `answer` is present and is the empty text

#### Scenario: Replaced
- **WHEN** dialog 5 of `Vendor` waits and `Vendor` sends another dialog on the same channel
- **THEN** no `dialog_closed` event fires for dialog 5

#### Scenario: Session lost
- **WHEN** two dialogs wait and the session ends
- **THEN** no `dialog_closed` event fires

#### Scenario: A refused answer
- **WHEN** `rslbot ctl dialog answer 6 green` is refused since no button has that label
- **THEN** no `dialog_closed` event fires and dialog 6 still waits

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
- **WHEN** `rslbot ctl shutdown` is run and the logout is confirmed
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

### Requirement: Lazy values
A field this capability calls lazy SHALL have the type `lazy<T>`: a `T` that the bot has as the event fires, or can ask the grid for, or cannot get. It SHALL be ready when the bot has the value without asking. A `lazy<T?>` MAY be ready with null. Where a requirement of this capability says that a lazy field is present or absent on an event, it says what the field is ready with as the event fires. `event-handlers` says how a handler reads one.

#### Scenario: Ready at once
- **WHEN** Jane Doe sends the avatar an instant message
- **THEN** the event's `sender.name` is ready with `Jane Doe`, since the message carries it

#### Scenario: Not ready
- **WHEN** an avatar the bot has never looked up sends the avatar an instant message
- **THEN** the event's `sender.display_name` is not ready, and a handler that reads it with `quick()` reads an absent value

#### Scenario: Ready on a request
- **WHEN** a script asks for permissions and the simulator says that Jane Doe owns its object
- **THEN** the `request:script` event's `sender.owner` and `sender.person` are ready

#### Scenario: A payer's name
- **WHEN** Jane Doe, whose names the bot has not looked up, pays the avatar L$50
- **THEN** the event's `party.name` is not ready, and a handler that reads it with `get()` reads `Jane Doe` once the grid has answered

### Requirement: Lookups behind a lazy value
The bot SHALL look up an avatar's `name` and `display_name` by the avatar's UUID, a group's `name` by the group's profile, an experience's `name` by the service that names experiences, and an object's `owner` by asking the simulator who owns the object. A lookup SHALL have failed when the grid answers it with an error or with nothing, when it is not answered within 5 seconds, and when there is no session. An object without a `uuid` SHALL have no lookup: its `owner` is absent.

#### Scenario: A display name
- **WHEN** a handler reads the `display_name` of an avatar the bot has never looked up, and the grid answers `JD` a second later
- **THEN** the value is `JD`

#### Scenario: A group that is none of the avatar's
- **WHEN** a handler for `money:received` reads `$ev.party.Group.name` and a group the avatar is not in pays the avatar
- **THEN** the group's profile is asked for, and the value is the group's name

#### Scenario: No answer
- **WHEN** the grid does not answer the lookup of a display name within 5 seconds
- **THEN** the lookup has failed, and the value reads as absent

#### Scenario: No session
- **WHEN** a handler for `session:lost` reads the display name of an avatar the bot has never looked up
- **THEN** the lookup fails at once

#### Scenario: An object that does not say which it is
- **WHEN** an object gives the avatar a notecard, and a handler reads `$ev.sender.owner` of an event that does not carry the owner
- **THEN** nothing is asked, and the value is absent

### Requirement: A value is looked up once for an event
A value that a lookup gave SHALL be the field's value for every later reading of the same event, by any handler, and the bot SHALL ask the grid once for a value that several readers wait for. A lookup that failed SHALL NOT be made again for the same event. A later event MAY find the value ready: the bot keeps what the grid told it as it keeps the names of the message log.

#### Scenario: Two handlers, one lookup
- **WHEN** two handlers each read the display name of the avatar that sent one instant message
- **THEN** the grid is asked once, and both read the name it gives

#### Scenario: Read twice in one action
- **WHEN** an action has two commands that each read `$ev.sender.display_name`
- **THEN** the second reads the value the first waited for, without a wait

#### Scenario: Failed once
- **WHEN** the lookup of a display name has failed and a later command of the same action reads the field again
- **THEN** it reads an absent value at once, and the grid is not asked again

#### Scenario: Ready the next time
- **WHEN** an avatar's display name was looked up for one message and the avatar sends another a minute later
- **THEN** the second event's `sender.display_name` is ready

### Requirement: What a request waited for
What a `request` event waited for before it fired and did not get, the names of an avatar it carries, the owner of its object or the name of its experience, SHALL count as a lookup that failed for the event (see "A value is looked up once for an event"), with the reason that the request waited for it and it did not come. A group's name, which a request does not wait for, SHALL NOT.

#### Scenario: What a request did not get
- **WHEN** the parameter `trusted` holds `Jane Doe` by name, a handler for `request:inventory` has the test `$ev.sender.person in $params.trusted`, and an object the simulator says Jane Doe owns offers the avatar a notecard while the grid does not give her name in the time the request waits
- **THEN** the grid is not asked for her name again, and the test does not hold

### Requirement: Location
A `Location` SHALL be a place in a region: `region`, a `string`, the region's name as the command or the config gave it, and `x`, `y` and `z`, each a `float`: metres east, north and up inside the region. It SHALL have no written form and no order, and two of them SHALL NOT be compared as a whole.

#### Scenario: A held location
- **WHEN** the bot holds 128, 64, 25.5 in `Blue Lagoon`
- **THEN** the `location` of the `placement` event has `region` as `Blue Lagoon`, `x` as 128, `y` as 64 and `z` as 25.5

#### Scenario: Nothing held
- **WHEN** the config names no region and no login has succeeded yet
- **THEN** the `placement` event has no `location`, and its `location.region` is absent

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

### Requirement: Local time
A `localtime` SHALL be a moment as the calendar and the clock of one time zone show it. It SHALL have the fields `year`; `month`, from 1 to 12; `day`, from 1 to 31; `hour`, from 0 to 23; `minute` and `second`, from 0 to 59, each an `int`; and `weekday`, a `Weekday`. The calendar SHALL be the Gregorian one. A `localtime` SHALL have no written form, no equality and no order of its own: it is read through its fields, as a `Vector` is.

#### Scenario: The parts of a moment
- **WHEN** an event's `time` is 2026-12-08 16:30:05 UTC and its parts are read in the zone `UTC`
- **THEN** `year` is 2026, `month` 12, `day` 8, `hour` 16, `minute` 30, `second` 5 and `weekday` `tue`

#### Scenario: Another day in another zone
- **WHEN** an event's `time` is 2026-12-08 23:30:00 UTC and its parts are read in the zone `+01:00`
- **THEN** `day` is 9, `hour` 0, `minute` 30 and `weekday` `wed`, while in `UTC` `day` is 8 and `weekday` `tue`

#### Scenario: Another year in another zone
- **WHEN** an event's `time` is 2026-12-31 23:30:00 UTC and its parts are read in the zone `+01:00`
- **THEN** `year` is 2027, `month` 1, `day` 1 and `weekday` `fri`

#### Scenario: The last day of February
- **WHEN** an event's `time` is 2028-02-29 12:00:00 UTC and its parts are read in the zone `UTC`
- **THEN** `month` is 2, `day` 29 and `weekday` `tue`

### Requirement: Time zones
A time zone SHALL be written in one of five forms: `UTC`; `SLT`, the time of Second Life, which is the zone `America/Los_Angeles`; `local`, the zone the host the bot runs on is set to; an offset from UTC, `+HH:MM` or `-HH:MM` with HH from 00 to 23 and MM from 00 to 59; or a name of the IANA time zone database, such as `Europe/Warsaw`. Any other word SHALL be no time zone.

#### Scenario: Second Life time
- **WHEN** an event's `time` is 2026-12-08 16:30:00 UTC and its parts are read in the zone `SLT`
- **THEN** `hour` is 8 and `minute` 30, as in the zone `America/Los_Angeles`

#### Scenario: An offset
- **WHEN** the same moment is read in the zone `+05:30`, and in the zone `-08:00`
- **THEN** `hour` is 22 and `minute` 0 in the first, and `hour` 8 and `minute` 30 in the second

#### Scenario: A named zone
- **WHEN** the same moment is read in the zone `Europe/Warsaw`
- **THEN** `hour` is 17 and `minute` 30

#### Scenario: The host's zone
- **WHEN** the host the bot runs on is set to `Europe/Warsaw` and the same moment is read in the zone `local`
- **THEN** `hour` is 17, as in the zone `Europe/Warsaw`

#### Scenario: No time zone
- **WHEN** a zone is written as `Mars/Olympus`, `+1`, `01:00`, `+24:00` or `+01:60`
- **THEN** none of them is a time zone

### Requirement: Summer time
`SLT`, `local` and a named zone SHALL follow summer time, and every other change of the zone's offset, as the time zone database has it for the moment that is read. `UTC` and an offset SHALL be the same all year.

#### Scenario: Second Life time in summer
- **WHEN** an event's `time` is 2026-07-01 16:30:00 UTC and its parts are read in the zone `SLT`
- **THEN** `hour` is 9, an hour later by the clock than for 16:30:00 UTC in December

#### Scenario: A named zone in summer
- **WHEN** the same moment is read in the zone `Europe/Warsaw`
- **THEN** `hour` is 18

#### Scenario: An offset in summer
- **WHEN** the same moment is read in the zone `-08:00`
- **THEN** `hour` is 8, as in December

### Requirement: The lookup of an avatar
The bot SHALL look an avatar up by a name and by a UUID. By a name it SHALL first take the avatar it resolved that name to for a command and one whose names it has, and otherwise ask the grid's search for avatars and take the avatar whose full name is the name, whatever the case of its letters. By a UUID it SHALL take the avatar whose names it has, and otherwise ask the grid for them. What it finds SHALL be an `Avatar` with its UUID and its name, and with its display name where the bot has it.

#### Scenario: A name the grid finds
- **WHEN** the avatar named `jane doe` is looked up, the bot has never heard of her, and the grid's search answers with Jane Doe and Jane Doering
- **THEN** the lookup finds Jane Doe, with her UUID and the name `Jane Doe`

#### Scenario: A name resolved for a command
- **WHEN** the operator gave `im "Jane Doe" hello` earlier in the session and the avatar named `jane doe` is looked up
- **THEN** the lookup finds her at once, and the grid is asked nothing

#### Scenario: A name the bot has seen
- **WHEN** Jane Doe wrote to the avatar ten minutes ago and the avatar named `jane doe` is looked up
- **THEN** the lookup finds her at once, with her display name, and the grid is asked nothing

#### Scenario: One word
- **WHEN** the avatar named `sitbot` is looked up
- **THEN** the lookup is for `sitbot resident`, and finds the avatar the grid lists as `SitBot Resident`

#### Scenario: A UUID the bot has the names of
- **WHEN** the avatar of Jane Doe's UUID is looked up and the bot has her names
- **THEN** the lookup finds her at once, with both names

#### Scenario: A UUID the bot asks for
- **WHEN** the avatar of a UUID the bot has no names for is looked up, and the grid answers with `Sam Poe` and the display name `Sammy`
- **THEN** the lookup finds Sam Poe, with both names

#### Scenario: One search for two
- **WHEN** a handler has the bot look up the avatar named `sam poe` while a command `im "Sam Poe" hello` waits for the grid's search for that name
- **THEN** the grid is asked once, and the answer serves both

### Requirement: An avatar lookup that fails
A lookup of an avatar SHALL have failed when the grid's search finds no avatar of that full name, when the grid knows no avatar of the UUID, when the grid does not answer within 5 seconds, and when there is no session. For a text that is no name, none of `First Last`, `first.last` and one word, it SHALL fail at once and ask nothing. A name SHALL be read as a command reads one.

#### Scenario: Nobody of that name
- **WHEN** the avatar named `jane do` is looked up and the grid's search answers with Jane Doe and Jane Doering
- **THEN** the lookup has failed, with the reason that nobody has that name

#### Scenario: A UUID that is no avatar's
- **WHEN** the avatar of a group's UUID is looked up and the grid answers that it knows no such avatar
- **THEN** the lookup has failed

#### Scenario: No answer
- **WHEN** the grid does not answer the search within 5 seconds
- **THEN** the lookup has failed, with the time limit as the reason

#### Scenario: No session
- **WHEN** an avatar the bot does not have is looked up while there is no session
- **THEN** the lookup fails at once

#### Scenario: A text that is no name
- **WHEN** the avatar named `three words here` is looked up
- **THEN** the lookup fails at once, and the grid is asked nothing

#### Scenario: Asked again for a later event
- **WHEN** the lookup of `nobody here` failed for one event and the same name is looked up for an event a minute later
- **THEN** the grid's search is asked again

### Requirement: The lookup of a group
The bot SHALL look a group up by a name and by a UUID. By a name it SHALL first take the group of the avatar's that has the name, and one the grid named so in this session, and otherwise search the grid's directory (see `groups`, "Searching the grid for groups") for the group whose whole name it is, whatever the case of its letters and the blanks around it. By a UUID it SHALL take the group whose name it has, and otherwise ask for its profile. It SHALL find a `Group` with its UUID and its name.

#### Scenario: A name the grid finds
- **WHEN** the group named `builders` is looked up, the bot has never heard of it, and the grid's search answers with `Builders` and `Home Builders`
- **THEN** the lookup finds `Builders`, with its UUID and the name `Builders`

#### Scenario: A group of the avatar's
- **WHEN** the avatar is in `Dancers` and the group named `dancers` is looked up
- **THEN** the lookup finds it at once, and the grid is asked nothing

#### Scenario: A group named in a profile
- **WHEN** `group info <uuid>` printed `name: Builders` earlier in the session and the group named `Builders` is looked up
- **THEN** the lookup finds it at once, and the grid is asked nothing

#### Scenario: Found before
- **WHEN** the lookup of `builders` found the group for one event and the same name is looked up for an event a minute later
- **THEN** the lookup finds it at once, and the grid is asked nothing

#### Scenario: Found in the second message
- **WHEN** the grid answers the search for `builders` with two messages and the second lists `Builders`
- **THEN** the lookup finds `Builders` when the second has come

#### Scenario: A UUID the bot has the name of
- **WHEN** the group of the UUID of `Dancers`, which the avatar is in, is looked up
- **THEN** the lookup finds it at once, with its name

#### Scenario: A UUID the bot asks for
- **WHEN** the group of a UUID the bot has no name for is looked up, and the grid answers with the profile of `Builders`
- **THEN** the lookup finds `Builders`, with that UUID

#### Scenario: One search for two
- **WHEN** two handlers have the bot look up the group named `builders` for one event
- **THEN** the grid is asked once, and the answer serves both

### Requirement: A group lookup that fails
A lookup of a group SHALL have failed when the search found none; when its answers list no group of that name and none has come for one second; when more than one group has the name, among the avatar's or in the answers; when the grid gives no profile for the UUID, or no answer, within 5 seconds; and when there is no session. For a text that is empty or longer than 35 bytes it SHALL fail at once and ask nothing. A failure SHALL NOT be remembered.

#### Scenario: Nothing found
- **WHEN** the group named `no such club` is looked up and the grid's search finds none
- **THEN** the lookup has failed when the answer comes, with the reason that no group has that name

#### Scenario: Part of a name
- **WHEN** the group named `build` is looked up and the grid's search answers with `Builders` and `Home Builders`
- **THEN** the lookup has failed one second after the answer, with the reason that no group has that name

#### Scenario: Two of the avatar's groups with one name
- **WHEN** the avatar is in two groups named `Friends` and the group named `friends` is looked up
- **THEN** the lookup fails at once, saying that two groups have that name, and the grid is asked nothing

#### Scenario: Two of one name in the answer
- **WHEN** one message of the grid's search lists two groups named `Friends`
- **THEN** the lookup has failed, saying that two groups have that name

#### Scenario: A UUID that is no group's
- **WHEN** the group of an avatar's UUID is looked up and the grid gives no profile for it
- **THEN** the lookup has failed after 5 seconds

#### Scenario: No answer
- **WHEN** the grid does not answer the search within 5 seconds
- **THEN** the lookup has failed, with the time limit as the reason

#### Scenario: No session
- **WHEN** a group the bot does not have is looked up while there is no session
- **THEN** the lookup fails at once

#### Scenario: A text that is no name
- **WHEN** the group named with a text of 40 letters, or with an empty text, is looked up
- **THEN** the lookup fails at once, and the grid is asked nothing

#### Scenario: Asked again for a later event
- **WHEN** the lookup of `no such club` failed for one event and the same name is looked up for an event a minute later
- **THEN** the grid's search is asked again

### Requirement: Placement and distance of an object
An `Object` SHALL have the lazy fields `placement`, a `Placement`, and `distance`, a `float`. `placement` SHALL be `hud` for what is on the HUD of the bot's avatar, `worn` for what it wears elsewhere, `worn_by` for what another avatar wears and `in_world` for an object in the region. `distance` SHALL be the metres from the avatar (see `area-scan`, "Where an object is"). Both SHALL be ready on an element of `$nearby.objects`, and looked up on any other object (see "The lookup of an object").

#### Scenario: An object in the world
- **WHEN** a bench 3.24 metres from the avatar sends it a message and a handler for `im:object` reads `$ev.sender.placement` and `$ev.sender.distance`
- **THEN** the values are `in_world` and 3.24

#### Scenario: A HUD and something worn
- **WHEN** a HUD the bot's avatar wears and a radio on its hand each send the avatar a message
- **THEN** the placement is `hud` for the one and `worn` for the other, and the distance of both is 0

#### Scenario: Worn by another
- **WHEN** a collar Jane Doe wears, 4 metres from the avatar, sends it a message
- **THEN** the placement is `worn_by` and the distance 4, that of Jane Doe

#### Scenario: A child prim
- **WHEN** the cushion of a chair, a child prim, sends the avatar a message
- **THEN** the placement is `in_world`, and the distance is that of the chair's root prim

#### Scenario: Not ready as the event arrives
- **WHEN** a handler reads `$ev.sender.distance.quick()` of an object's message
- **THEN** the value is null, and nothing is asked of the simulator

#### Scenario: An object that does not say which it is
- **WHEN** an object gives the avatar a notecard, and a handler reads `$ev.sender.placement` of the offer, which carries no UUID
- **THEN** nothing is asked, and the value is absent

### Requirement: The lookup of an object
The bot SHALL look up what the simulator has described of an object, its placement and its distance, by the object's UUID. It SHALL be answered at once where the simulator has described the object. Otherwise the bot SHALL start the object scan of the region where none has started and answer when the object is described. The lookup SHALL have failed when the surroundings have settled without the object, after 5 seconds, without a session, and when the avatar is in no region or leaves it.

#### Scenario: Described already
- **WHEN** the object scan runs in the region and a bench 5 metres away, which the simulator has described, sends the avatar a message
- **THEN** a handler that reads `$ev.sender.distance` has the value at once, and nothing is asked of the simulator

#### Scenario: The first read in a region
- **WHEN** `scan_distance` is not configured, nothing has started the object scan, and a handler reads `$ev.sender.placement` of a message from a bench 5 metres away
- **THEN** the bot starts the scan, and the value is `in_world` once the simulator has described the bench

#### Scenario: An object that is not around
- **WHEN** an object in another region sends the avatar a message and a handler reads `$ev.sender.distance`
- **THEN** the lookup has failed once the simulator has described nothing new for 3 seconds, with the reason that the simulator has described no such object within the distance of the object scan

#### Scenario: A region that does not settle
- **WHEN** the simulator keeps describing new objects and has not described the object within 5 seconds
- **THEN** the lookup has failed, with the time limit as the reason

#### Scenario: No properties asked
- **WHEN** an object is looked up by its UUID
- **THEN** the bot asks the simulator for no properties for it

#### Scenario: Once for an event
- **WHEN** a handler reads `$ev.sender.placement` in its filter and `$ev.sender.distance` in its action
- **THEN** the object is looked up once, and both values are of that lookup

#### Scenario: Asked again for a later event
- **WHEN** the lookup failed for one message and the object has come within reach before its next
- **THEN** the second message's lookup is answered with the object as it is described then

### Requirement: The lookup of an object nearby
The bot SHALL look an object around the avatar up by a name and by a UUID, as far as the object scan of the region reaches or within a distance. By a name it SHALL find the nearest object of `$nearby.objects` whose whole name it is, whatever the case of its letters and the blanks around it. By a UUID it SHALL find the object of that UUID that the simulator has described, whatever it is. It SHALL find an `Object` with its `uuid`, `name`, `owner`, `placement` and `distance`.

#### Scenario: By its name
- **WHEN** an object named `Radio box` stands 4 metres from the avatar and the object named `Radio box` is looked up
- **THEN** the lookup finds it, with its UUID, the name `Radio box`, its owner, the placement `in_world` and the distance 4

#### Scenario: Whatever the case
- **WHEN** the object named `radio box`, or ` RADIO BOX ` with blanks around it, is looked up
- **THEN** the lookup finds `Radio box`

#### Scenario: The whole name
- **WHEN** the object named `Radio` is looked up and only `Radio box` stands near the avatar
- **THEN** the lookup has failed

#### Scenario: The nearest of two
- **WHEN** two objects named `Radio box` stand 4 and 12 metres from the avatar, and the bot has both with their names
- **THEN** the lookup finds the one 4 metres away

#### Scenario: Something the avatar wears
- **WHEN** the avatar wears a HUD named `Remote` and the object named `remote` is looked up
- **THEN** the lookup finds the HUD, with the placement `hud` and the distance 0

#### Scenario: What another avatar wears, by its name
- **WHEN** Jane Doe wears a collar named `Collar` and the object named `Collar` is looked up
- **THEN** the lookup has failed: the collar is no object of `$nearby.objects`

#### Scenario: A child prim, by its UUID
- **WHEN** the button of a door, a child prim named `Open`, is looked up by its UUID
- **THEN** the lookup finds it, with the name `Open`, the placement `in_world` and the distance of the door's root prim

#### Scenario: What another avatar wears, by its UUID
- **WHEN** the collar Jane Doe wears is looked up by its UUID
- **THEN** the lookup finds it, with the placement `worn_by`

#### Scenario: Within a distance
- **WHEN** `scan_distance` is not configured and the object named `Sign`, which stands 80 metres away, is looked up within 96 metres
- **THEN** the bot asks the simulator to describe objects within 96 metres, and the lookup finds the sign

#### Scenario: Beyond the distance
- **WHEN** a lamp stands 20 metres from the avatar and is looked up within 10 metres, by its name or by its UUID
- **THEN** the lookup has failed

### Requirement: How an object nearby is looked up
The lookup SHALL be answered at once where the bot has the object: described by the simulator, within the distance, and with its properties. Otherwise the bot SHALL start the object scan and raise its distance as a lookup of the list does, SHALL ask for the properties the list lacks where it looks up by a name and for those of the one object where by a UUID, and SHALL answer as soon as it has the object. It SHALL NOT wait for the name of the owner.

#### Scenario: Known already
- **WHEN** `$nearby.objects` was looked up a minute ago and the object named `Radio box` is looked up
- **THEN** the lookup is answered at once, and the simulator is asked nothing

#### Scenario: The first lookup in a region
- **WHEN** `scan_distance` is not configured, nothing has started the object scan in the region, and the object named `Radio box` is looked up
- **THEN** the bot starts the scan within 32 metres and asks for the properties of the objects described, and the lookup is answered when the simulator has named the box, though other objects are not named yet

#### Scenario: Before the list is complete
- **WHEN** two objects named `Radio box` stand 4 and 12 metres away, the bot has neither, and the simulator names the further one first
- **THEN** the lookup finds the further one, the nearest of those the bot has when it is answered

#### Scenario: A UUID the simulator has described
- **WHEN** `scan_distance = 64` is configured, the simulator has described a bench the bot has no properties of, and the bench is looked up by its UUID
- **THEN** the bot asks for the properties of the bench and of no other prim, and the lookup is answered when they come

#### Scenario: A UUID not described yet
- **WHEN** nothing has started the object scan in the region and an object 5 metres away is looked up by its UUID
- **THEN** the bot starts the scan, asks for the object's properties once the simulator has described it, and answers when they come

#### Scenario: One lookup for two
- **WHEN** two handlers have the bot look up the object named `Radio box` for one event
- **THEN** the properties are asked once, and both are told when the box is found

### Requirement: A lookup of an object nearby that fails
A lookup by a name SHALL have failed when the list within its distance is complete without an object of the name, and one by a UUID when the surroundings have settled without the object. Both SHALL have failed after 30 seconds, without a session, while the avatar is in no region, and when it leaves the region; and SHALL fail at once, asking nothing, for a name that is empty or longer than 63 bytes and for a distance out of 1 to 1024 metres. A failure SHALL NOT be remembered.

#### Scenario: No object of the name
- **WHEN** the object named `No such thing` is looked up in a region where nothing has started the object scan
- **THEN** the lookup has failed once the surroundings have settled and every object of the list is named, with the reason that no object within 32 metres has that name

#### Scenario: Nothing of the name, with the list known
- **WHEN** `$nearby.objects` was looked up a minute ago, nothing has changed, and the object named `No such thing` is looked up
- **THEN** the lookup has failed within a second, and the simulator is asked for no properties

#### Scenario: A UUID that is not around
- **WHEN** an object of another region is looked up by its UUID
- **THEN** the lookup has failed once the simulator has described nothing new for 3 seconds, with the reason that it has described no such object within the distance

#### Scenario: A simulator that does not finish
- **WHEN** the simulator has not named every object of the list within 30 seconds, and none it has named has the name
- **THEN** the lookup has failed, with the time limit as the reason

#### Scenario: A text that is no name
- **WHEN** the object named with a text of 70 letters, or with an empty text, is looked up
- **THEN** the lookup fails at once, and the simulator is asked nothing

#### Scenario: Teleported away while waiting
- **WHEN** an object is waited for and the avatar is teleported to another region
- **THEN** the lookup has failed, with the reason that the avatar left the region

#### Scenario: No session
- **WHEN** an object is looked up while there is no session
- **THEN** the lookup fails at once

#### Scenario: Asked again for a later event
- **WHEN** the lookup of `Radio box` failed for one event and a box of that name has been rezzed before the next
- **THEN** the second lookup asks the simulator again and finds the box

#### Scenario: The next region
- **WHEN** `Bell` was found in one region and the avatar has arrived in another that has a `Bell` of its own
- **THEN** a lookup there finds the bell of that region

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
