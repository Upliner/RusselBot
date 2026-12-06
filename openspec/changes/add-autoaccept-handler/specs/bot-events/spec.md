## MODIFIED Requirements

### Requirement: Event names
An event's name SHALL be a path of words joined with `:`, from its family to its most specific type. The events of this capability are `im:avatar`, `im:object`, `im:system`, `sent:im`, `state`, `moved:tp`, `moved:sit`, `moved:stand`, `teleport:arrived`, `teleport:failed`, `placement`, `placed`, `request:tp`, `request:tprequest`, `request:friend`, `request:inventory`, `request:group`, `request:script` and `request:experience`. A name that is the beginning of others, `im`, `sent`, `moved`, `teleport` or `request`, SHALL stand for every event whose name starts with it and a `:`. No other name SHALL be an event. The `handler` command (see `event-handlers`) SHALL accept `im`, `sent` and the names they stand for, and `placed`; the other names are for the handlers of `bot-handlers` only.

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
- **WHEN** `rslbot ctl handler x event request:tp` and `rslbot ctl handler x event request` are run
- **THEN** each exits with status 1 with a text that lists the events, and no `request` is among them

#### Scenario: State is not for the handler command
- **WHEN** `rslbot ctl handler x event state` is run
- **THEN** the command exits with status 1 with a text that lists the events, and `state` is not among them

#### Scenario: Placed is for the handler command
- **WHEN** `rslbot ctl handler back event placed` is run
- **THEN** the command exits with status 0 and the handler `back` is made for `placed`

#### Scenario: Movements are not for the handler command
- **WHEN** `rslbot ctl handler x event moved:tp` and `rslbot ctl handler x event placement` are run
- **THEN** each exits with status 1 with a text that lists the events, `placed` among them and neither `moved` nor `placement`

### Requirement: Enum types
A closed set of names SHALL be a type with a name of its own, and its written form SHALL be the bare name. `EntityKind` SHALL hold `avatar`, `object`, `group` and `system`. `SentBy` SHALL hold `operator`, `handler`, `rlv` and `bot`; a `sent:im` event gives `operator` or `handler`, and a `moved` event any of the four. `RequestKind` SHALL hold the kinds of `permission-requests`, "Kinds of request", and `multiple`. A name outside the set SHALL NOT read as a value of the type.

#### Scenario: A name of the set
- **WHEN** a handler for `sent:im` gets the filter test `$ev.by == operator`
- **THEN** the test is accepted

#### Scenario: A name outside the set
- **WHEN** a handler for `sent:im` gets the filter test `$ev.by == owner` and is enabled
- **THEN** `enable` is answered with an error naming `owner` and `SentBy`

### Requirement: Whose movement it was
A `moved` event SHALL carry `by`, a `SentBy`: `operator` for a command of the operator or a module, `rlv` for a forced RLV command, `handler` for a command of a handler, `bot` for what the bot does by itself. With `handler` it SHALL name the handler, and with `rlv` the sender of the forced command.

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
- **THEN** a `moved:tp` event fires with `by` as `handler`, naming the handler that holds the auto-accept rules

#### Scenario: An offer accepted for RLV
- **WHEN** a collar holds `accepttp`, Jane Doe offers the avatar a teleport, and the acceptance is handed to the simulator
- **THEN** a `moved:tp` event fires with `by` as `bot`

## ADDED Requirements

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
