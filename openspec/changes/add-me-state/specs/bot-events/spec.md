## MODIFIED Requirements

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
A closed set of names SHALL be a type with a name of its own, and its written form SHALL be the bare name. `EntityKind` SHALL hold `avatar`, `object`, `group` and `system`. `SentBy` SHALL hold `operator`, `handler`, `rlv` and `bot`; a `sent:im` event gives `operator` or `handler`, and a `moved` event any of the four. `RequestKind` SHALL hold the kinds of `permission-requests`, "Kinds of request", and `multiple`. `ItemType` SHALL hold the names `inventory-list` gives the types of items and folders, `other` among them. `TransactionKind` SHALL hold the kinds of `transaction-log`, "Kinds of transaction": `paid`, `unconfirmed`, `failed`, `received` and `spent`. `DialogKind` SHALL hold `buttons` and `text`. `Sitting` SHALL hold `object`, `ground` and `none`. A name outside the set SHALL NOT read as a value of the type.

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
