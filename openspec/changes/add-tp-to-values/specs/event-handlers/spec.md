## MODIFIED Requirements

### Requirement: The place of an action's teleport
`tp` in an action SHALL name its place in one of three forms, picked by the first argument. `tp LOCATION`: one `$` value of the type `Location`, the region and the position, with nothing after it. `tp POSITION [REGION...]`: a `$` value of the type `Vector` as the position, then the region. `tp X Y [Z] [REGION...]`: X and Y each written out, as the `tp` command reads them, or a `$` value of the type `float`; the third argument SHALL be Z when it is a number written out or a `$` value of the type `float`, and SHALL start the region's name otherwise. The region SHALL be the words after the position, each written out or a `$` value of the type `string`, joined with single spaces; without one the avatar stays in the region it is in. A coordinate written out in the third form, with X written out, SHALL be checked when the action is set. `enable` SHALL refuse a `tp` whose values make none of the three forms, naming the value, its type and the type asked for there. A firing SHALL give the `tp` command the numbers as the values have them, and the command SHALL answer for them as it does for the same numbers written out. A firing that comes to a `tp` while a teleport is under way SHALL wait until that teleport has arrived or failed, and SHALL then read the place and hand the `tp` to the command.

#### Scenario: A region from a parameter
- **WHEN** `club` has the parameter `place` of the type `string` with the value `Blue Lagoon` and the action `tp 128 128 25 $params.place`
- **THEN** a firing teleports the avatar to 128, 128, 25 in `Blue Lagoon`

#### Scenario: Without a height
- **WHEN** the action is `tp 128 128 $params.place` and the avatar is at height 31
- **THEN** a firing teleports the avatar to 128, 128, 31 in `Blue Lagoon`

#### Scenario: A region that reads like a number
- **WHEN** the parameter `place` has the value `25` and the action is `tp 128 128 $params.place`
- **THEN** the teleport goes to the region named `25` at the avatar's height, and not to the height 25 in the region it is in

#### Scenario: Inside the region
- **WHEN** a handler has the action `tp 100 120` and fires while the avatar is in `Target`
- **THEN** the avatar is at 100, 120 in `Target`, at the height it had

#### Scenario: A value for a coordinate
- **WHEN** `club` has the parameters `x` and `y` of the type `float` with the values `100` and `120.5`, and the action `tp $params.x $params.y 25 Club`
- **THEN** `handler club enable` succeeds, and a firing teleports the avatar to 100, 120.5, 25 in `Club`

#### Scenario: Not a number
- **WHEN** `handler club action tp north 128` or `handler club action tp 128` is run
- **THEN** the command is answered with the error the `tp` command gives for those coordinates

#### Scenario: A value that is no text
- **WHEN** the parameter `place` has the type `int`, the action is `tp 128 128 25 $params.place`, and `handler club enable` is run
- **THEN** the command is answered with an error naming `int` and `string`, and for the action `tp 128 128 $params.place` with one naming `int`, `float` and `string`

#### Scenario: The held location
- **WHEN** `keep` for `placement` has the test `$ev.mode == manual` and the action `tp $ev.location`, the bot holds 128, 128, 25 in `Home`, and the operator's `tp` to `Target` makes the mode `manual`
- **THEN** `keep` teleports the avatar to 128, 128, 25 in `Home` once the operator's teleport has arrived in `Target`

#### Scenario: Back where it was
- **WHEN** `back` for `state` has the tests `$ev.old.region == Target` and `$ev.state.region != Target` and the action `tp $ev.old.position $ev.old.region`, the avatar stands at 100, 120, 25 in `Target`, and a script teleports it to `Home`
- **THEN** `back` teleports the avatar to 100, 120, 25 in `Target`, and does not act on the event of that teleport, whose `state.region` is `Target`

#### Scenario: A position in the region it is in
- **WHEN** `step` for `state` has the tests `$ev.state.sitting == none` and `$ev.old.sitting == ground` and the action `tp $ev.old.position`, and the avatar is in `Target`
- **THEN** a firing teleports the avatar inside `Target` to the position it had on the ground

#### Scenario: A position and a written region
- **WHEN** a handler for `state` has the action `tp $ev.old.position Blue Lagoon`
- **THEN** a firing teleports the avatar to the old position in `Blue Lagoon`, at the height of that position and not at the avatar's

#### Scenario: A height from a value
- **WHEN** `club` has the parameter `floor` of the type `float` with the value `250` and the action `tp 128 128 $params.floor Club`
- **THEN** a firing teleports the avatar to 128, 128, 250 in `Club`, and not to a region named `250`

#### Scenario: A value after the coordinates picks by its type
- **WHEN** `club` has the parameter `place` and the action `tp 128 128 $params.place`
- **THEN** with `place` of the type `float` and the value `25` a firing teleports to the height 25 in the region the avatar is in, and with `place` of the type `string` and the value `25` to the region named `25` at the avatar's height

#### Scenario: A teleport under way
- **WHEN** a handler for `im:avatar` has the action `tp 100 120 25 Target`, and Jane Doe's message comes while the operator's `tp` to `Home` is under way
- **THEN** no teleport is asked for until the avatar has arrived in `Home` or the teleport has failed, and then the handler's `tp` is, and the firing writes no line while it waits

#### Scenario: Something after a location
- **WHEN** a handler for `placement` has the action `tp $ev.location Home` and is enabled
- **THEN** `enable` is answered with an error saying that a `Location` is the whole place and nothing follows `$ev.location`

#### Scenario: One coordinate
- **WHEN** `club` has the parameter `x` of the type `float` and the action `tp $params.x`, and `handler club enable` is run
- **THEN** the command is answered with the error the `tp` command gives when Y is missing

#### Scenario: Not a place
- **WHEN** a handler for `im:avatar` has the action `tp $ev.sender` or `tp $ev.text 128`, and is enabled
- **THEN** `enable` is answered with an error naming the value, its type, and `Location`, `Vector` and `float` as what a place starts with

#### Scenario: A whole number as a coordinate
- **WHEN** `club` has the parameter `x` of the type `int` and the action `tp $params.x 128 25`, and `handler club enable` is run
- **THEN** the command is answered with an error naming `int` and `float`

#### Scenario: A word after a value
- **WHEN** `handler club action tp $params.x north` is run and `x` has the type `float`
- **THEN** the action is set, and `handler club enable` is answered with the error the `tp` command gives for `north` as Y

#### Scenario: Nowhere to go
- **WHEN** a handler for `placement` has the action `tp $ev.location` and an event arrives while no location is held, or a handler for `state` has the action `tp $ev.old.position` and the event is that of a login
- **THEN** the firing is given up, no teleport is asked for, and the operator log names the handler and the value

#### Scenario: A coordinate the command refuses
- **WHEN** a handler for `state` has the action `tp $ev.old.position` and the old position is 3 metres below the ground, at a height of -3
- **THEN** the `tp` is refused with the error the `tp` command gives for that height, the action has failed, and the operator log names the handler and the reason

#### Scenario: A handler for a movement
- **WHEN** a handler for `moved:tp` has the action `tp $ev.to` and is enabled
- **THEN** `enable` is answered with the error "Commands an action may use" gives a `tp` in a handler for `moved`

### Requirement: What a state, a position and a float stand in
An `AvatarState`, a `Vector` and a `Location` SHALL be read through their fields. `enable` SHALL refuse each as a whole on a side of a test, but for `is null` and `is not null`, and in a pause key. As an argument of a command, a `Location` and a `Vector` SHALL stand as the place of a `tp` (see "The place of an action's teleport") and SHALL be refused anywhere else, and an `AvatarState` SHALL be refused everywhere. A `float` SHALL stand in a test, in a pause key and as a coordinate of a `tp`, and SHALL fit no other argument of a command.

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

#### Scenario: A location as a whole
- **WHEN** a handler for `placement` has the test `$ev.location == Home/128/128/25` and is enabled
- **THEN** `enable` is answered with an error naming `Location`, and with `$ev.location.region == Home` it succeeds

#### Scenario: A location in a teleport
- **WHEN** `handler keep action tp $ev.location` is run for `keep`, which is for `placement`, and `handler keep enable` after it
- **THEN** both succeed, as "The place of an action's teleport" says of a `Location`

#### Scenario: A location in a message
- **WHEN** a handler for `placement` has the action `im "Rig Owner" $ev.location` and is enabled
- **THEN** `enable` is answered with an error naming `Location` and `string`, and with `$ev.location.region` it succeeds

#### Scenario: A position as a seat
- **WHEN** a handler for `state` has the action `sit $ev.old.position` and is enabled
- **THEN** `enable` is answered with an error naming `Vector` and `Object`

#### Scenario: A state as a place
- **WHEN** a handler for `state` has the action `tp $ev.old` and is enabled
- **THEN** `enable` is answered with an error naming `AvatarState`, and with `tp $ev.old.position $ev.old.region` it succeeds
