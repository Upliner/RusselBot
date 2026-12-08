## MODIFIED Requirements

### Requirement: Parameters
`handler NAME param add PARAM [TYPE]` SHALL give the handler a parameter. TYPE SHALL be `string`, `int`, `float`, `bool`, `duration`, `uuid`, `amount` or `any`, and `any` when it is left out. `handler NAME param set PARAM VALUE...` SHALL set its value: the arguments joined with single spaces, read as the parameter's type. A value that does not read as the type, a parameter that exists already on `add`, and one that does not exist on `set` SHALL be answered with an error.

#### Scenario: Text of several words
- **WHEN** `handler greet param add message string` and `handler greet param set message back in  an hour` are run
- **THEN** the value of `message` is `back in an hour`

#### Scenario: Wrong type
- **WHEN** the parameter `count` has the type `int` and `handler greet param set count many` is run
- **THEN** the command is answered with an error naming `int`, and the value is unchanged

#### Scenario: An amount
- **WHEN** `handler club param add limit amount` and `handler club param set limit 100` are run
- **THEN** the value of `limit` is L$100, and `handler club param set limit -5` is answered with an error naming `amount`

#### Scenario: A float
- **WHEN** `handler high param add floor float` and `handler high param set floor 100.5` are run
- **THEN** the value of `floor` is 100.5, and `handler high param set floor high` is answered with an error naming `float`

### Requirement: The bot's own avatar
`$me` SHALL be the bot's own avatar, of the type `Avatar`: its `uuid` the one the login gave, its `name` the name the bot logs in with, and its `display_name` lazy, as every avatar's is. It SHALL have `state` and `online` beside them (see "The state of the bot's own avatar" and "Whether the bot's own avatar is online"). A test, a pause key and an action SHALL read it as it is when the event arrives. It SHALL be absent until a login has succeeded, and SHALL stay known when a session ends.

#### Scenario: Who answers for the sender
- **WHEN** `mine` for `request:script` has the test `$ev.sender.person == $me` and the action `accept $ev`, and a script in an object the bot's own avatar owns asks for permission to trigger animations
- **THEN** the bot grants it, and the request of a script in Jane Doe's object is left waiting

#### Scenario: A field of the avatar
- **WHEN** a handler has the test `$ev.sender.uuid != $me.uuid`
- **THEN** `enable` succeeds

#### Scenario: A field of a later change
- **WHEN** a handler has the test `$me.state.seat.distance < 5` and is enabled
- **THEN** `enable` is answered with an error naming `distance`

#### Scenario: Before the first login
- **WHEN** an event arrives before any login has succeeded and a handler for it has the test `$ev.sender != $me`
- **THEN** the test does not hold

## ADDED Requirements

### Requirement: The state of the bot's own avatar
`$me.state` SHALL be the state of the bot's own avatar, an `AvatarState` (see `bot-events`, "Avatar state"). It SHALL be absent where the avatar has no state, and while the avatar is on its way out of a region: during a teleport and during a logout. A test, a pause key and an action SHALL read it as it was when the event arrived, as they read `$me`.

#### Scenario: Where the avatar is
- **WHEN** `home` for `im:avatar` has the test `$me.state.region == "Blue Lagoon"` and Jane Doe sends the avatar a message
- **THEN** the test holds while the avatar is in `Blue Lagoon`, and does not hold while it is in `Sandbox`

#### Scenario: How it sits
- **WHEN** a handler for `im:avatar` has the test `$me.state.sitting == none`
- **THEN** the test holds while the avatar stands, and does not hold while it sits on a prim, for which `$me.state.sitting == object` holds

#### Scenario: No state
- **WHEN** a handler for `session:lost` has the test `$me.state is null`, and another the test `$me.state.region != "Blue Lagoon"`
- **THEN** the first holds for a session that was lost, and the second does not

#### Scenario: On the way to another region
- **WHEN** a handler for `region:left` has the test `$me.state is null` and the avatar teleports to another region
- **THEN** the test holds

#### Scenario: As the event arrived
- **WHEN** `where` for `im:avatar` has the action of the two commands `sleep 30s` and `im $ev.sender $me.state.region`, Jane Doe sends the avatar a message while it is in `Blue Lagoon`, and the avatar is teleported to `Sandbox` ten seconds later
- **THEN** Jane Doe receives `Blue Lagoon`

### Requirement: Whether the bot's own avatar is online
`$me.online` SHALL be a `bool`: `true` while there is a session and `false` while there is none. It SHALL never be absent: it is `false` before the first login too, where `$me` is absent. A test, a pause key and an action SHALL read it as it was when the event arrived.

#### Scenario: A session that was lost
- **WHEN** a handler for the family `session` has the test `$me.online == false`
- **THEN** the test holds for a `session:lost` event and does not hold for a `session:login` event

#### Scenario: Online and without a state
- **WHEN** an event arrives while a teleport of the avatar is under way
- **THEN** `$me.online` is `true` and `$me.state` is absent

#### Scenario: Before the first login
- **WHEN** an event arrives before any login has succeeded and a handler for it has the test `$me.online == false`
- **THEN** the test holds, and so does a test `$me is null`

### Requirement: State and online of another avatar
`state` and `online` SHALL be read of `$me` only. A path that reads either of another avatar SHALL be refused by `enable`, with an error naming the field and `$me`.

#### Scenario: The state of a sender
- **WHEN** a handler for `im:avatar` has the test `$ev.sender.state.region == "Blue Lagoon"` and is enabled
- **THEN** `enable` is answered with an error naming `state` and `$me`

#### Scenario: Whether a friend is online
- **WHEN** a handler for `friend:begun` has the test `$ev.avatar.online == true` and is enabled
- **THEN** `enable` is answered with an error naming `online` and `$me`

### Requirement: The seat of the bot's own avatar
`$me.state.seat` SHALL be an `Object` as any other. It SHALL fit an argument of a command that takes an `Object`. Its `owner` SHALL be lazy: not ready as the event arrives, and looked up by the seat's UUID as the owner of any object is (see "Methods of a lazy value"). A seat without a UUID SHALL have no lookup.

#### Scenario: The seat by its name
- **WHEN** a handler for `im:avatar` has the test `$me.state.seat.name == Bench`
- **THEN** the test holds while the avatar sits on a prim named `Bench`, and does not hold while it stands, when there is no seat

#### Scenario: The seat in a command
- **WHEN** `press` for `im:avatar` has the action `touch $me.state.seat` and is enabled, and Jane Doe sends the avatar a message while it sits on a prim
- **THEN** `enable` succeeds and that prim is clicked once, and a firing while the avatar stands is given up as "An absent value in a firing" says

#### Scenario: Who owns the seat
- **WHEN** a handler for `im:avatar` has the test `$me.state.seat.owner == $ev.sender`, the avatar sits on a prim Jane Doe owns, and Jane Doe sends it a message
- **THEN** the filter waits for the lookup of the owner and then holds, and with `$me.state.seat.owner.quick() == $ev.sender` it does not hold and nothing is waited for

### Requirement: A float in a test
A `float` SHALL be compared with `==`, `!=`, `<`, `<=`, `>` and `>=`, exactly as the two numbers are, with no margin. RIGHT SHALL be another `float` value, or written out and read as a `float`. A value of another type on the right, an `int` among them, SHALL be refused by `enable`.

#### Scenario: Above a height
- **WHEN** `high` for `im:avatar` has the test `$me.state.position.z > 100`
- **THEN** `100` is read as a `float`, and the test holds while the avatar stands at 128, 128, 250.5 and not while it stands at 128, 128, 25

#### Scenario: A whole number against a float
- **WHEN** `high` has the parameter `floor` of the type `int` and the test `$me.state.position.z > $params.floor`, and `handler high enable` is run
- **THEN** the command is answered with an error naming `float` and `int`, and with `floor` of the type `float` it succeeds

#### Scenario: Exactly
- **WHEN** a handler has the test `$me.state.position.z == 25`
- **THEN** the test holds while the avatar's height is 25, and does not hold while it is 25.004

#### Scenario: No position
- **WHEN** a handler has the test `$me.state.position.z < 100` and the avatar sits on an object the simulator has not placed yet
- **THEN** the test does not hold, since there is no `position`

#### Scenario: Not a number
- **WHEN** `handler high filter add $me.state.position.z > high` is run and `high` is enabled
- **THEN** `enable` is answered with an error naming `high` and `float`

### Requirement: What a state, a position and a float stand in
An `AvatarState` and a `Vector` SHALL be read through their fields. `enable` SHALL refuse either as a whole on a side of a test, but for `is null` and `is not null`, and in a pause key and as an argument of a command. A `float` SHALL stand in a test and in a pause key, and SHALL fit no argument of a command.

#### Scenario: A position as a whole
- **WHEN** a handler has the test `$me.state.position == $me.state.raw` and is enabled
- **THEN** `enable` is answered with an error naming `Vector`

#### Scenario: Whether there is a position
- **WHEN** a handler has the test `$me.state.position is not null` and is enabled
- **THEN** `enable` succeeds, and the test holds while the avatar stands in a region

#### Scenario: A state as a key
- **WHEN** `handler greet pause key $me.state` is run and `greet` is enabled
- **THEN** `enable` is answered with an error naming `AvatarState`, and with the key `$me.state.region` it succeeds

#### Scenario: A float in a message
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender $me.state.position.z` and is enabled
- **THEN** `enable` is answered with an error naming `float` and `string`

#### Scenario: A region in a message
- **WHEN** a handler for `im:avatar` has the action `im $ev.sender $me.state.region` and is enabled
- **THEN** `enable` succeeds, and Jane Doe, who sends the avatar a message, receives the name of the region the avatar is in
