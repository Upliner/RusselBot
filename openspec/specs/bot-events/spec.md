# bot-events Specification

## Purpose

Defines the events the bot hands to event handlers: their names and how the names nest, when each event fires, the fields it carries, and the types of the values in those fields.

## Requirements

### Requirement: Event names
An event's name SHALL be a path of words joined with `:`, from its family to its most specific type. The events of this capability are `im:avatar`, `im:object`, `im:system` and `sent:im`. A name that is the beginning of others, `im` or `sent`, SHALL stand for every event whose name starts with it and a `:`. No other name SHALL be an event.

#### Scenario: A family
- **WHEN** a handler is made for the event `im`
- **THEN** it is handed `im:avatar`, `im:object` and `im:system` events

#### Scenario: A subtype
- **WHEN** a handler is made for the event `im:avatar` and a scripted object sends the avatar an instant message
- **THEN** the handler is not handed that event

#### Scenario: Not an event yet
- **WHEN** `rslbot ctl handler x event request:tp` is run
- **THEN** the command exits with status 1 with a text that lists the events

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
