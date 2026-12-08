## MODIFIED Requirements

### Requirement: What an action causes
An event that a command of an action causes SHALL be handed to no handler of this capability, with these exceptions. A `sent` event, the `money` event of a payment that a `pay` of an action sent, the `dialog_closed` event of a dialog that a command of an action answered or ignored and the `moved` event of a movement that a command of an action began SHALL be handed on, each with `by` as `handler`, and a `moved` event with the handler's name as `handler`. A `placement` event SHALL be handed on whatever changed the mode or what is held. The `state` events that a command of an action causes SHALL fire as `bot-events` says, and SHALL be handed to the handlers for `state` as any other `state` event is, the handler that gave the command among them (see "The pace of a handler for state"). Of the avatar's own events (see `bot-events`, "The avatar's own events fire whatever caused them"), the `teleport`, `region` and `sit` events SHALL be held back as "Events of an action's movement" says, and the `session`, `attachment` and `friend` events and `alert` SHALL be handed on. The `avatar` events of `bot-events` SHALL be handed on: an avatar comes and goes by its own doing, whatever a handler sent it before.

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

#### Scenario: An avatar a handler invited
- **WHEN** `lift` offers Jane Doe a teleport with `sendtp $ev.sender`, she accepts and arrives in the region, and `greet` is for `avatar:arrived`
- **THEN** `greet` is handed the `avatar:arrived` event of her arrival

## ADDED Requirements

### Requirement: Handlers for avatars that come and go
A handler for `avatar`, `avatar:arrived` or `avatar:left` SHALL be handed every event its name stands for that is raised while it is enabled. `$ev.avatar` SHALL be an `Avatar`: a filter reads its `uuid` and its lazy names, and it SHALL stand where an avatar is asked for, as the recipient of `im`, on the left of `in` and as a pause key. Each event SHALL count against the rate limit as any other.

#### Scenario: A greeting
- **WHEN** `greet` for `avatar:arrived` has the action `im $ev.avatar Welcome`, and Jane Doe arrives in the region
- **THEN** Jane Doe receives `Welcome`

#### Scenario: Once an hour
- **WHEN** `greet` has the pause key `$ev.avatar` and a pause of `1h` besides, and Jane Doe arrives, leaves and arrives again within the hour
- **THEN** she receives `Welcome` once

#### Scenario: Friends only
- **WHEN** `greet` has the test `$ev.avatar in $friends`, and Jane Doe, a friend, and Ann Poe, who is none, arrive
- **THEN** Jane Doe receives `Welcome` and Ann Poe nothing

#### Scenario: By name
- **WHEN** `hello` for `avatar:arrived` has the action `say Welcome, $ev.avatar.name`, and Ann Poe, whose names the bot does not know, arrives
- **THEN** the bot asks the grid for her names, and says `Welcome, Ann Poe` once they have come

#### Scenario: Gone
- **WHEN** `gone` for `avatar:left` has the test `$ev.avatar in staff` and the action `im "Rig Owner" $ev.avatar.name`, and Jane Doe, who is in the list `staff`, leaves the region
- **THEN** Rig Owner receives `Jane Doe`

#### Scenario: The family
- **WHEN** `door` for `avatar` has the test `$ev.type == avatar:left`
- **THEN** the test holds for an avatar that leaves and not for one that arrives

#### Scenario: As the list has it
- **WHEN** a handler for `avatar:arrived` has the test `$ev.avatar in $nearby.avatars`, and one for `avatar:left` the test `$ev.avatar not in $nearby.avatars`
- **THEN** each test holds for its event

#### Scenario: No state of another avatar
- **WHEN** a handler for `avatar:arrived` has the test `$ev.avatar.state.sitting == none` and `handler NAME enable` is run
- **THEN** the command is answered with an error naming `state` and `$me`

#### Scenario: A crowd
- **WHEN** `greet` has the rate limit of 50 in `1m`, and 60 avatars arrive in the region within a minute
- **THEN** `greet` greets 50 of them and is disabled, as "Reaching the rate limit" says
