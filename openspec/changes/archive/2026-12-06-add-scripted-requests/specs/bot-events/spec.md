# Spec Delta

## MODIFIED Requirements

### Requirement: Event names
An event's name SHALL be a path of words joined with `:`, from its family to its most specific type. The events of this capability are `im:avatar`, `im:object`, `im:system`, `sent:im`, `state`, `moved:tp`, `moved:sit`, `moved:stand`, `teleport:arrived`, `teleport:failed`, `placement`, `placed`, `request:tp`, `request:tprequest`, `request:friend`, `request:inventory`, `request:group`, `request:script` and `request:experience`. A name that is the beginning of others, `im`, `sent`, `moved`, `teleport` or `request`, SHALL stand for every event whose name starts with it and a `:`. No other name SHALL be an event. The `handler` command (see `event-handlers`) SHALL accept `im`, `sent`, `request` and the names they stand for, and `placed`; the other names are for the handlers of `bot-handlers` only.

#### Scenario: A family
- **WHEN** a handler is made for the event `im`
- **THEN** it is handed `im:avatar`, `im:object` and `im:system` events

#### Scenario: A subtype
- **WHEN** a handler is made for the event `im:avatar` and a scripted object sends the avatar an instant message
- **THEN** the handler is not handed that event

#### Scenario: Not an event yet
- **WHEN** `rslbot ctl handler x event chat:say` is run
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

### Requirement: Scalar types
A value SHALL have one of these types or one of the types the other requirements name: `string`, any text; `int`, a whole number of 64 bits; `bool`, `true` or `false`; `uuid`; `duration`, in the form `bot-config` gives; `time`, a moment, which has no written form; `amount`, a sum of L$ from 0 to 2147483647, written in digits; and `any`, a value whose type is not given.

#### Scenario: Written forms
- **WHEN** a handler parameter of the type `duration` is set to `90s`, and one of the type `bool` to `true`
- **THEN** both values are accepted

#### Scenario: A word that does not read
- **WHEN** a handler parameter of the type `int` is set to `soon`
- **THEN** the command is answered with an error naming the type

#### Scenario: An amount
- **WHEN** a handler for `request:group` gets the filter test `$ev.fee == 0` and is enabled
- **THEN** `0` is read as an `amount` and `enable` succeeds, and with `$ev.fee == free` it is answered with an error naming `free` and `amount`

### Requirement: Enum types
A closed set of names SHALL be a type with a name of its own, and its written form SHALL be the bare name. `EntityKind` SHALL hold `avatar`, `object`, `group` and `system`. `SentBy` SHALL hold `operator`, `handler`, `rlv` and `bot`; a `sent:im` event gives `operator` or `handler`, and a `moved` event any of the four. `RequestKind` SHALL hold the kinds of `permission-requests`, "Kinds of request", and `multiple`. `ItemType` SHALL hold the names `inventory-list` gives the types of items and folders, `other` among them. A name outside the set SHALL NOT read as a value of the type.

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

### Requirement: Who and what
An `Avatar` SHALL have `uuid`, `name` (the legacy name; optional) and `display_name` (optional). An `Object` SHALL have `uuid` (optional), `name`, `owner` (an `Avatar` or a `Group`; optional, present only when the grid has said who owns the object) and `claimed_owner` (a `string`; optional). A `Group` SHALL have `uuid` and `name` (optional). A `System` SHALL have `name`. An `Item` SHALL have `uuid` (optional), `name` and `type`, an `ItemType`. An `Experience` SHALL have `uuid` and `name` (optional).

#### Scenario: Object with an owner
- **WHEN** an object whose message names its owner's UUID sends the avatar an instant message
- **THEN** the event's `sender.owner.uuid` is that UUID

#### Scenario: Object without a UUID
- **WHEN** an object's instant message does not say which object sent it
- **THEN** the event's `sender.uuid` is absent and its `sender.name` is the object's name

#### Scenario: Item of an object's offer
- **WHEN** an object gives the avatar the notecard `Rules`
- **THEN** the event's `item.name` is `Rules` and its `item.uuid` is absent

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

## ADDED Requirements

### Requirement: Lists of values
A field SHALL be able to hold a list of values of one type, in order: `kinds`, `permissions` and `granted` of a `request` event are lists of `RequestKind`. A list of values SHALL have no written form and no fields. A filter SHALL read it only on the left of `in` and `not in` (see `event-handlers`, "Membership of a list of values"), and neither a pause key nor a command of an action SHALL take one.

#### Scenario: Not compared as one value
- **WHEN** a handler for `request:script` gets the filter test `$ev.kinds == anim` and is enabled
- **THEN** `enable` is answered with an error naming `$ev.kinds` and `in`

#### Scenario: No pause key
- **WHEN** a handler for `request:script` gets the pause key `$ev.permissions` and is enabled
- **THEN** `enable` is answered with an error naming `$ev.permissions`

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
