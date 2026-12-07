## MODIFIED Requirements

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

## ADDED Requirements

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
- **WHEN** the list `trusted` holds `Jane Doe` by name, a handler for `request:inventory` has the test `$ev.sender.person in trusted`, and an object the simulator says Jane Doe owns offers the avatar a notecard while the grid does not give her name in the time the request waits
- **THEN** the grid is not asked for her name again, and the test does not hold
