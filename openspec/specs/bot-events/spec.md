# bot-events Specification

## Purpose

Defines the events the bot hands to event handlers: their names and how the names nest, when each event fires, the fields it carries, and the types of the values in those fields.

## Requirements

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
A value SHALL have one of these types or one of the types the other requirements name: `string`, any text; `int`, a whole number of 64 bits; `bool`, `true` or `false`; `uuid`; `duration`, in the form `bot-config` gives; `time`, a moment, which has no written form; and `any`, a value whose type is not given.

#### Scenario: Written forms
- **WHEN** a handler parameter of the type `duration` is set to `90s`, and one of the type `bool` to `true`
- **THEN** both values are accepted

#### Scenario: A word that does not read
- **WHEN** a handler parameter of the type `int` is set to `soon`
- **THEN** the command is answered with an error naming the type

### Requirement: Enum types
A closed set of names SHALL be a type with a name of its own, and its written form SHALL be the bare name. `EntityKind` SHALL hold `avatar`, `object`, `group` and `system`. `SentBy` SHALL hold `operator`, `handler`, `rlv` and `bot`; of these, the events of this capability give `operator` and `handler` only. A name outside the set SHALL NOT read as a value of the type.

#### Scenario: A name of the set
- **WHEN** a handler for `sent:im` gets the filter test `$ev.by == operator`
- **THEN** the test is accepted

#### Scenario: A name outside the set
- **WHEN** a handler for `sent:im` gets the filter test `$ev.by == owner` and is enabled
- **THEN** `enable` is answered with an error naming `owner` and `SentBy`

### Requirement: Who and what
An `Avatar` SHALL have `uuid`, `name` (the legacy name; optional) and `display_name` (optional). An `Object` SHALL have `uuid` (optional), `name`, `owner` (an `Avatar` or a `Group`; optional, present only when the grid has said who owns the object) and `claimed_owner` (a `string`; optional). A `Group` SHALL have `uuid` and `name` (optional). A `System` SHALL have `name`.

#### Scenario: Object with an owner
- **WHEN** an object whose message names its owner's UUID sends the avatar an instant message
- **THEN** the event's `sender.owner.uuid` is that UUID

#### Scenario: Object without a UUID
- **WHEN** an object's instant message does not say which object sent it
- **THEN** the event's `sender.uuid` is absent and its `sender.name` is the object's name

### Requirement: Sender
A `Sender` SHALL be an `Avatar`, an `Object` or a `System`. It SHALL have `kind`, an `EntityKind`; `name` and `uuid`, those of the member, `uuid` absent for a `System`; and `person`, an `Avatar`: the sender itself when it is an avatar, the owner of an object when the grid has said that an avatar owns it, and absent otherwise.

#### Scenario: Person of an avatar
- **WHEN** Jane Doe sends the avatar an instant message
- **THEN** the event's `sender.kind` is `avatar` and its `sender.person.uuid` is Jane Doe's UUID

#### Scenario: Person of an object
- **WHEN** an object that the grid says Jane Doe owns sends the avatar an instant message
- **THEN** the event's `sender.kind` is `object` and its `sender.person.uuid` is Jane Doe's UUID

#### Scenario: Object of a group
- **WHEN** an object owned by a group sends the avatar an instant message
- **THEN** the event's `sender.person` is absent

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
Two values SHALL be equal when they have one type and are the same: texts letter for letter; an `Avatar`, an `Object` or a `Group` by UUID, an `Object` without a UUID being equal to nothing. An avatar written by name SHALL equal the avatar whose legacy name is the same as `message-send`, "Recipient resolution", compares names. A `Sender` SHALL equal an `Avatar` only when it is that avatar.

#### Scenario: Avatar by name
- **WHEN** a handler for `im:avatar` has the filter test `$ev.sender == jane.doe` and Jane Doe sends the avatar an instant message
- **THEN** the test holds

#### Scenario: Object of the avatar
- **WHEN** a handler for `im` has the filter test `$ev.sender.person == "Jane Doe"` and an object Jane Doe owns sends the avatar an instant message
- **THEN** the test holds, and a test `$ev.sender.Avatar == "Jane Doe"` does not

#### Scenario: Text
- **WHEN** a handler for `im` has the filter test `$ev.text == Hello` and the message is `hello`
- **THEN** the test does not hold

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
