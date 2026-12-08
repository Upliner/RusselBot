## MODIFIED Requirements

### Requirement: Changing a handler
The forms `event`, `action`, `param add`, `filter add`, `filter expression`, `filter remove`, `filter clear`, `pause key` and `pause on` SHALL be answered with an error for an enabled handler, the error naming `disable`. The forms `param set`, `pause period`, `rate period`, `rate limit` and `rate pace` SHALL work on an enabled handler and apply at once.

#### Scenario: Filter of an enabled handler
- **WHEN** `greet` is enabled and `handler greet filter clear` is run
- **THEN** the command is answered with an error naming `handler greet disable`, and the filter is unchanged

#### Scenario: Value of an enabled handler
- **WHEN** `greet` is enabled and `handler greet param set message Away` is run
- **THEN** the next action of `greet` uses `Away`

#### Scenario: An expression for an enabled handler
- **WHEN** `handler scripts filter expression $ev.sender in balls or $ev.sender.person in trusted` is run while `scripts` is enabled
- **THEN** the command is answered with an error naming `disable`, and the filter is unchanged

#### Scenario: The pace of an enabled handler
- **WHEN** `fall` for `state` is enabled with the pace `1s`, and `handler fall rate pace 10s` is run
- **THEN** the command succeeds, and `fall` is handed its next `state` event no sooner than ten seconds after the one it was last handed

### Requirement: Showing handlers
`handler list` SHALL answer with one line for each handler, in the order they were made: its name, its event, and whether it is enabled, disabled, or disabled by its rate limit. `handler NAME show` SHALL answer with all of the handler: its state, event, parameters with their types and values, numbered tests and expressions, pause period, pause key and how many pauses are running, rate limit, the pace where the handler is for `state`, and action. Neither SHALL change anything.

#### Scenario: List
- **WHEN** the handlers `greet` and `greet:pause` exist and `rslbot ctl handler list` is run
- **THEN** the answer has two lines, `greet` first

#### Scenario: No handlers
- **WHEN** no handler exists and `rslbot ctl handler list` is run
- **THEN** the command exits with status 0 and says that there are none

#### Scenario: Disabled by the rate limit
- **WHEN** `greet` was disabled by its rate limit and `handler greet show` is run
- **THEN** the answer says so and gives the limit

#### Scenario: An expression as it is shown
- **WHEN** `handler scripts filter expression ( $ev.sender in balls || $ev.sender.person in trusted ) && $ev.text != ""` was run
- **THEN** `handler scripts show` gives the entry as `( $ev.sender in balls or $ev.sender.person in trusted ) and $ev.text != ""`

#### Scenario: The pace of a handler for state
- **WHEN** `fall` is for `state`, `greet` is for `im`, and `handler fall show` and `handler greet show` are run
- **THEN** the first answer gives the pace as `1s`, and the second names no pace

### Requirement: What an action causes
An event that a command of an action causes SHALL be handed to no handler of this capability, with these exceptions. A `sent` event, the `money` event of a payment that a `pay` of an action sent, the `dialog_closed` event of a dialog that a command of an action answered or ignored and the `moved` event of a movement that a command of an action began SHALL be handed on, each with `by` as `handler`, and a `moved` event with the handler's name as `handler`. A `placement` event SHALL be handed on whatever changed the mode or what is held. The `state` events that a command of an action causes SHALL fire as `bot-events` says, and SHALL be handed to the handlers for `state` as any other `state` event is, the handler that gave the command among them (see "The pace of a handler for state"). Of the avatar's own events (see `bot-events`, "The avatar's own events fire whatever caused them"), the `teleport`, `region` and `sit` events SHALL be held back as "Events of an action's movement" says, and the `session`, `attachment` and `friend` events and `alert` SHALL be handed on.

#### Scenario: A handler's own message
- **WHEN** `greet` answers Jane Doe with an instant message and `greet:pause` is for `sent:im`
- **THEN** `greet:pause` is handed the `sent:im` event of that answer

#### Scenario: An accepted teleport offer
- **WHEN** the handler `tp` accepts Jane Doe's teleport offer with `accept $ev` and the acceptance is handed to the simulator
- **THEN** a `moved:tp` event fires with `by` as `handler`, naming `tp`

#### Scenario: A handler's own payment
- **WHEN** `refund` pays Jane Doe her L$50 back, the grid confirms it, and `ledger` is for `money:paid` with the action `im "Rig Owner" $ev.text`
- **THEN** `ledger` is handed the `money:paid` event of that payment, whose `by` is `handler`, and `refund`, which is for `money:received`, is not handed it

#### Scenario: A handler's own answer
- **WHEN** `seat` answers dialog 6 with `dialog answer $ev Yes`, and `told` is for `dialog_closed:answered` with the action `im "Rig Owner" $ev.answer`
- **THEN** `told` is handed the `dialog_closed:answered` event of that answer, whose `by` is `handler`, and Rig Owner receives `Yes`

#### Scenario: An arrival a handler caused
- **WHEN** the handler `tp` accepts Jane Doe's teleport offer with `accept $ev`, the avatar arrives in `Home`, and `arrived` is for `region:entered` with the action `im "Rig Owner" $ev.region`
- **THEN** `arrived` is not handed the `region:entered` event of that arrival and Rig Owner receives nothing, and when the operator then runs `rslbot ctl tp 128 128 25 Target`, Rig Owner receives `Target`

#### Scenario: A handler's own movement
- **WHEN** `club` for `region:entered` teleports the avatar to `Club`, and `watch` is for `moved` with the test `$ev.handler == club`
- **THEN** `watch` is handed the `moved:tp` event of that teleport, whose `by` is `handler`, and its test holds

#### Scenario: The mode after a handler's movement
- **WHEN** the bot holds a seat, `club` teleports the avatar to `Club`, and `mode` is for `placement` with the test `$ev.mode == manual`
- **THEN** `mode` is handed the `placement` event the teleport brought about, and acts on it

#### Scenario: A state a handler brought about
- **WHEN** `up` for `state` has the test `$ev.state.sitting == ground` and the action `stand`, and `seen` for `state` has the test `$ev.old.sitting == ground` and the action `im "Rig Owner" up`, and the avatar is sat on the ground
- **THEN** `up` stands the avatar up, `seen` is handed the `state` event of that stand and Rig Owner receives `up`, and `up` is handed it too and does not act on it

## ADDED Requirements

### Requirement: Handlers for the state
A handler for `state` SHALL read `$ev.state`, the avatar's state as it is, and `$ev.old`, the state as it was, each an `AvatarState` or absent (see `bot-events`, "State event" and "Avatar state"). Each SHALL be read through its fields, as "What a state, a position and a float stand in" says of `$me.state`. A test that reads a field of an absent state SHALL NOT hold.

#### Scenario: Sat on the ground
- **WHEN** `ground` for `state` has the test `$ev.state.sitting == ground` and the action `im "Rig Owner" ground`, and `rslbot ctl sit ground` is carried out while the avatar stands
- **THEN** Rig Owner receives `ground`, and nothing when the avatar then stands up

#### Scenario: Below a height
- **WHEN** `low` for `state` has the tests `$ev.state.position.z < 20` and `$ev.old.position.z >= 20`, and the avatar falls from 250 metres to the ground at 18
- **THEN** `low` acts once, on the event whose `old` is at 20 metres or above and whose `state` is below, and on none after it

#### Scenario: Another region
- **WHEN** `moved` for `state` has the test `$ev.state.region != $ev.old.region`, and the avatar is teleported from `Target` to `Home`
- **THEN** `moved` acts on the event whose `state.region` is `Home`

#### Scenario: A login
- **WHEN** a handler for `state` has the test `$ev.old is null`, and another the test `$ev.state.region != $ev.old.region`, and the avatar enters `Target` after a login
- **THEN** the first acts on the event of the login, and the second does not, since it reads a field of an absent state

#### Scenario: A lost session
- **WHEN** a handler for `state` has the test `$ev.state is null` and the session is lost
- **THEN** the handler acts on the event, whose `old.region` is the region the avatar was in

#### Scenario: A state as a whole
- **WHEN** a handler for `state` has the test `$ev.state == $ev.old` and is enabled
- **THEN** `enable` is answered with an error naming `AvatarState`

#### Scenario: The seat
- **WHEN** a handler for `state` has the tests `$ev.state.sitting == object` and `$ev.state.seat.owner == $me`, and the avatar sits down on a prim the bot's own avatar owns
- **THEN** the handler acts once the owner of the seat has been looked up, and does not act for a prim Jane Doe owns

### Requirement: The pace of a handler for state
A handler for `state` SHALL have a pace, `1s` when it is made, and SHALL be handed at most one `state` event within it. An event that fires when the handler was handed none within its pace SHALL be handed to it at once. One that fires sooner SHALL be handed to it only as part of a later one: when the pace has passed, the handler SHALL be handed one event with the state as it then is, unless that is the state it was last handed.

#### Scenario: At once
- **WHEN** `watch` for `state` has not been handed an event for a minute and the avatar is sat on the ground
- **THEN** `watch` is handed the `state` event at once

#### Scenario: Folded into one
- **WHEN** `watch` has the pace `1s` and the avatar falls for half a second, in which the bot fires five `state` events
- **THEN** `watch` is handed the first at once and, one second after it, one event whose `state` is that of the fifth; it is handed two events and not five

#### Scenario: The last one arrives
- **WHEN** `watch` was handed an event, the avatar lands a quarter of a second later, and nothing changes after that
- **THEN** `watch` is handed an event with the position where the avatar landed when its pace has passed, though no `state` event fires then

#### Scenario: Back where it was
- **WHEN** `watch` was handed an event with the avatar standing, and within its pace the avatar is sat on the ground and stood up again at the same position
- **THEN** `watch` is handed nothing for the two changes

#### Scenario: Each its own
- **WHEN** `quick` for `state` has the pace `1s` and `slow` the pace `1m`, and the avatar falls for ten seconds
- **THEN** `quick` is handed about ten events and `slow` one at once and one a minute after it

#### Scenario: Written in Rust
- **WHEN** a handler written in Rust wants `state` and the bot fires five `state` events in half a second
- **THEN** that handler is handed all five (see `bot-handlers`)

### Requirement: What a handler's state event carries
A `state` event handed to a handler SHALL carry as `state` the state as it is when it is handed over, and as `old` the `state` of the event that handler was last handed. The first event a handler is handed after it began to act SHALL carry the `old` of the bot's event. `time` SHALL be when the bot saw the last change the event tells of. `$me`, `$me.state` and a list the bot keeps SHALL be read as they are when the event is handed over.

#### Scenario: Old is what it was handed
- **WHEN** `watch` has the pace `1s`, and the avatar is at 250 metres, then at 240, at 230 and at 220, each a quarter of a second after the one before
- **THEN** `watch` is handed an event whose `old.position.z` is 250 and whose `state.position.z` is 240, and then one whose `old.position.z` is 240 and whose `state.position.z` is 220

#### Scenario: Nothing in between is missed
- **WHEN** `low` has the tests `$ev.state.position.z < 20` and `$ev.old.position.z >= 20` and the pace `1s`, and the avatar passes 20 metres between two events `low` is handed
- **THEN** `low` acts on the second of them

#### Scenario: The first after enable
- **WHEN** the avatar stands at 128, 128, 25, `watch` is enabled, and the avatar is then moved to 130, 128, 25
- **THEN** `watch` is handed an event whose `old.position.x` is 128 and whose `state.position.x` is 130

#### Scenario: Two handlers, two old states
- **WHEN** `quick` has the pace `1s` and `slow` the pace `1m`, and the avatar is teleported from `Target` to `Home` and ten seconds later to `Club`
- **THEN** `quick` is handed an event from `Target` to `Home` and one from `Home` to `Club`, and `slow` one from `Target` to `Home` and, a minute after it, one whose `old.region` is `Home` and whose `state.region` is `Club`

### Requirement: One state event at a time
A handler for `state` SHALL be handed no `state` event while one it was handed waits for its filter, waits its turn as a firing or is being carried out, a `sleep` of its action included. The changes of that time SHALL fold into one event, handed to it once it is free and its pace has passed, as "The pace of a handler for state" says. A command of its action that went on by itself (see "Spawn in an action") SHALL NOT keep it from being handed an event.

#### Scenario: A slow action
- **WHEN** `tell` for `state` has the action `sleep 30s` and `im "Rig Owner" $me.state.region`, it acts on an event, and the avatar falls for twenty seconds while the firing sleeps
- **THEN** no firing of `tell` waits meanwhile, and when the firing has ended `tell` is handed one event whose `old` is the state it was last handed and whose `state` is where the avatar landed

#### Scenario: A filter that waits
- **WHEN** the filter of `mine` reads `$ev.state.seat.owner`, the avatar sits down on a prim whose owner the bot has not looked up, and the prim moves while the lookup is under way
- **THEN** `mine` is handed no event until the test is decided, and then one with the seat where it then is

#### Scenario: Free again
- **WHEN** the action of `tell` is `im "Rig Owner" moved`, a firing of it ends half a second after its event was handed over, and the avatar moved in that half second
- **THEN** `tell` is handed the next event when its pace of `1s` has passed, not when the firing ended

### Requirement: Setting the pace
`handler NAME rate pace DURATION` SHALL set the pace of a handler for `state` to DURATION, which SHALL be `0` or longer; with `0` the handler SHALL be handed every `state` event that fires while it is free. The answer SHALL give the pace. For a handler that is for another event the command SHALL be answered with an error that names the handler's event and says that only a handler for `state` has a pace, and SHALL change nothing.

#### Scenario: Set
- **WHEN** `rslbot ctl handler fall rate pace 5s` is run for `fall`, which is for `state`
- **THEN** the command exits with status 0 with a text that gives the pace as `5s`, and `fall` is handed at most one `state` event in five seconds

#### Scenario: Every event
- **WHEN** `fall` has the pace `0`, no test and the action `im "Rig Owner" moved`, and the bot fires three `state` events, each after the firing for the one before has ended
- **THEN** `fall` acts on all three

#### Scenario: Not for state
- **WHEN** `rslbot ctl handler greet rate pace 5s` is run for `greet`, which is for `im:avatar`
- **THEN** the command exits with status 1 with a text that names `im:avatar` and `state`, and nothing is changed

#### Scenario: Not a duration
- **WHEN** `rslbot ctl handler fall rate pace soon` is run
- **THEN** the command exits with status 1 with a text that names `soon`, and the pace is unchanged

#### Scenario: No argument
- **WHEN** `rslbot ctl handler fall rate pace` is run
- **THEN** the command exits with status 1 with a text that says what `rate pace` takes

### Requirement: A handler for state that stops acting
A handler for `state` that does not act, because it or the handler it depends on is disabled, by `disable` or by a rate limit, SHALL be handed no `state` event, and SHALL forget the state it was last handed and any event that was to be handed to it. When it acts again it SHALL be handed the next `state` event that fires at once, as the first after it began to act. A change of the state while it did not act SHALL NOT be handed to it.

#### Scenario: Disabled within its pace
- **WHEN** `watch` was handed an event, the avatar moves a quarter of a second later, and `handler watch disable` is run before the pace has passed
- **THEN** `watch` is handed nothing for that move, neither then nor after `handler watch enable`

#### Scenario: Enabled again
- **WHEN** `watch` is disabled while the avatar is in `Target`, the avatar is teleported to `Home`, `watch` is enabled, and the avatar is sat on the ground
- **THEN** `watch` is handed nothing for the teleport, and for the sit one event whose `old.region` and `state.region` are both `Home`

#### Scenario: Its rate limit
- **WHEN** `watch` has the rate limit 2 in `1m` and no test, and the avatar is moved three times, ten seconds apart
- **THEN** `watch` acts on the first two moves, is disabled by its rate limit on the third, and is handed nothing after it until it is enabled

### Requirement: Movement in a handler for state
A handler for `state` MAY move the avatar: `enable` SHALL accept `tp`, `tplm`, `requesttp`, `sit`, `stand` and `home` in its action, unlike in a handler for `moved`. The state such a command brings about SHALL be handed to it as "What an action causes" says, at its pace, and its firings SHALL count towards its rate limit as those of any handler do.

#### Scenario: Up from the ground
- **WHEN** `up` for `state` has the test `$ev.state.sitting == ground` and the action `stand`, and the avatar is sat on the ground
- **THEN** `handler up enable` had succeeded, `up` stands the avatar up, and does not act on the event of that stand, whose `state.sitting` is `none`

#### Scenario: Back to its seat
- **WHEN** `back` for `state` has the tests `$ev.old.sitting == object` and `$ev.state.sitting == none` and the action `sit $ev.old.seat`, and a script unseats the avatar
- **THEN** `back` sits the avatar on the seat it was unseated from, and does not act on the event of that sit

#### Scenario: A handler that does not end
- **WHEN** `flip` for `state` has no test, the action `sit ground`, the pace `1s` and the rate limit 50 in `1m`, `flop` for `state` has the test `$ev.state.sitting == ground` and the action `stand`, and the avatar is moved once
- **THEN** each acts on the state the other brought about, no more often than its pace allows, until the operator disables one of them or one reaches its rate limit
