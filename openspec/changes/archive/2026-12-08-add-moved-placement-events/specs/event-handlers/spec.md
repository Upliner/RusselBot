## MODIFIED Requirements

### Requirement: What an action causes
An event that a command of an action causes SHALL be handed to no handler of this capability, with these exceptions. A `sent` event, the `money` event of a payment that a `pay` of an action sent, the `dialog_closed` event of a dialog that a command of an action answered or ignored and the `moved` event of a movement that a command of an action began SHALL be handed on, each with `by` as `handler`, and a `moved` event with the handler's name as `handler`. A `placement` event SHALL be handed on whatever changed the mode or what is held. The `state` events that a command of an action causes SHALL fire as `bot-events` says. Of the avatar's own events (see `bot-events`, "The avatar's own events fire whatever caused them"), the `teleport`, `region` and `sit` events SHALL be held back as "Events of an action's movement" says, and the `session`, `attachment` and `friend` events and `alert` SHALL be handed on.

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

### Requirement: Commands an action may use
An action SHALL use only `im` (see `message-send`); `say`, `shout` and `whisper` (see "Chat in an action"); `group chat` (see "Group chat in an action"); `accept` and `decline` with a request (see "Answering a request"); `pay` (see "Pay in an action"); `dialog answer` and `dialog ignore` with a dialog (see "Answering a dialog"); `tp`, `sit`, `stand` and `home` (see "Movement in an action"); `tplm`, `requesttp` and `sendtp` (see "Teleports with others in an action"); `touch` (see "Touch in an action"); `addfriend` and `group invite` (see "Offers in an action"); `attach`, `wear`, `detach`, `anim` and `sound` (see "The inventory in an action"); `sleep` (see "Sleep in an action"); and the forms `pause start` and `pause reset` of `handler` on a handler of its own family. Any other command, any other form of `group` or of `dialog`, `handler` on another family and any other form of `handler` SHALL be answered with an error when the action is set. A handler for a `sent` event whose action uses `im`, `say`, `shout`, `whisper` or `group chat` SHALL be refused by `enable`, since what it sent would fire it, or another handler for a `sent` event, again. A handler for a `money` event other than `money:received`, the family `money` among them, whose action uses `pay` SHALL be refused by `enable`, since its payment would fire it, or another such handler, again. A handler for a `dialog_closed` event whose action uses `dialog answer` or `dialog ignore` SHALL be refused by `enable`, since the dialog it tells of is closed. A handler for a `moved` event, the family `moved` among them, whose action uses `tp`, `tplm`, `requesttp`, `sit`, `stand` or `home` SHALL be refused by `enable`, since its movement would fire it, or another handler for a `moved` event, again.

#### Scenario: Not for an action
- **WHEN** `handler greet action quit` is run
- **THEN** the command is answered with an error naming `quit` and the commands an action may use

#### Scenario: Another family
- **WHEN** `handler greet action handler other pause reset` is run
- **THEN** the command is answered with an error saying that an action reaches its own family only

#### Scenario: Its own family
- **WHEN** `handler greet:seen action handler greet pause start $ev.to` is run
- **THEN** the action is accepted

#### Scenario: A message for every message
- **WHEN** the handler `echo` is for `sent:im`, has the action `im $ev.to again`, and `handler echo enable` is run
- **THEN** the command is answered with an error saying that a handler for `sent` sends no instant message

#### Scenario: Answer and message
- **WHEN** the startup script has `handler tp action "` followed by the lines `accept $ev`, `try im $ev.sender coming` and `"`
- **THEN** the action has two commands, the second marked with `try`

#### Scenario: A line for every line
- **WHEN** the handler `echo` is for `sent:chat`, has the action `say again`, and `handler echo enable` is run
- **THEN** the command is answered with an error saying that a handler for `sent` says nothing

#### Scenario: From one sent event to the other
- **WHEN** the handler `relay` is for `sent:im`, has the action `say $ev.text`, and `handler relay enable` is run
- **THEN** the command is answered with an error saying that a handler for `sent` says nothing

#### Scenario: Another form of group
- **WHEN** `handler club action group leave $ev.group` is run
- **THEN** the command is answered with an error naming `group leave` and the commands an action may use

#### Scenario: A line in a group for every line
- **WHEN** the handler `echo` is for `sent:group`, has the action `group chat $ev.to again`, and `handler echo enable` is run
- **THEN** the command is answered with an error saying that a handler for `sent` says nothing

#### Scenario: A payment for every payment
- **WHEN** the handler `echo` is for `money:paid`, has the action `pay 1 avatar $ev.party.Avatar`, and `handler echo enable` is run
- **THEN** the command is answered with an error saying that only a handler for `money:received` pays among the handlers for `money`

#### Scenario: The family of money
- **WHEN** the handler `all` is for `money`, has the filter test `$ev.kind == received` and the action `pay $ev.amount avatar $ev.party.Avatar`, and `handler all enable` is run
- **THEN** the command is answered with the same error, and the same handler made for `money:received` is enabled

#### Scenario: Prices are not for an action
- **WHEN** `handler tips action prices $ev.object` is run
- **THEN** the command is answered with an error naming `prices` and the commands an action may use

#### Scenario: Listing is not for an action
- **WHEN** `handler menus action dialog list` is run
- **THEN** the command is answered with an error naming `dialog list` and the commands an action may use

#### Scenario: A closed dialog
- **WHEN** the handler `again` is for `dialog_closed`, has the action `dialog answer $ev.dialog Yes`, and `handler again enable` is run
- **THEN** the command is answered with an error saying that a handler for `dialog_closed` answers no dialog

#### Scenario: Other commands that move
- **WHEN** `handler greet action persist` or `handler greet action group join 01234567-9abc-defe-dcba-987654321000` is run
- **THEN** the command is answered with an error naming the command and the commands an action may use

#### Scenario: Commands that only answer
- **WHEN** `handler greet action inventory`, `handler greet action scan` or `handler greet action status` is run
- **THEN** the command is answered with an error naming the command and the commands an action may use

#### Scenario: Lists are not for an action
- **WHEN** `handler greet action list trusted add $ev.sender` is run
- **THEN** the command is answered with an error naming `list` and the commands an action may use

#### Scenario: A sleep is for an action
- **WHEN** `handler greet action sleep 3s` is run
- **THEN** the action is accepted, and `handler greet show` gives it back as written

#### Scenario: A movement for every movement
- **WHEN** the handler `back` is for `moved:tp`, has the action `home`, and `handler back enable` is run
- **THEN** the command is answered with an error saying that a handler for `moved` does not move the avatar, and so is a handler for `moved` whose action is `stand`

#### Scenario: A message for a movement
- **WHEN** the handler `watch` is for `moved`, has the action `im "Rig Owner" moved`, and `handler watch enable` is run
- **THEN** `enable` succeeds

#### Scenario: A movement for a change of the placement
- **WHEN** the handler `keep` is for `placement`, has the test `$ev.mode == manual` and the action `home`, and `handler keep enable` is run
- **THEN** `enable` succeeds

### Requirement: What a state, a position and a float stand in
An `AvatarState`, a `Vector` and a `Location` SHALL be read through their fields. `enable` SHALL refuse each as a whole on a side of a test, but for `is null` and `is not null`, and in a pause key and as an argument of a command. A `float` SHALL stand in a test and in a pause key, and SHALL fit no argument of a command.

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
- **WHEN** `handler keep action tp $ev.location` is run
- **THEN** the command is answered with an error, as "The place of an action's teleport" says of a value in the place of a coordinate

## ADDED Requirements

### Requirement: Handlers for movements
A handler for a `moved` event SHALL be handed every such event its name stands for, whoever gave the command: the operator, a forced RLV command, the bot itself, the handler that holds the placement or a handler of this capability. It SHALL tell them apart by `by` and `handler` (see `bot-events`, "Whose movement it was").

#### Scenario: A forced stand
- **WHEN** `forced` for `moved:stand` has the test `$ev.by == rlv` and the action `im "Rig Owner" stood up`, and a collar's `@unsit=force` is handed to the simulator as a stand
- **THEN** Rig Owner receives `stood up`, and nothing for `rslbot ctl stand`

#### Scenario: An offer the rules accepted
- **WHEN** the rule for `tp` is `all`, `watch` for `moved:tp` has the test `$ev.handler == accept-tp`, and Jane Doe offers the avatar a teleport
- **THEN** the test holds for the `moved:tp` event of the acceptance

#### Scenario: Everything but the bot's own steps
- **WHEN** a handler for `moved` has the expression `$ev.handler is null or $ev.handler != placement`
- **THEN** it holds for the operator's `tp`, which has no `handler`, and for a movement of the handler `club`, and does not hold for a sit the bot gives to put the avatar back on the seat it holds

#### Scenario: Where a teleport goes
- **WHEN** a handler for `moved:tp` has the test `$ev.to.region == Home`
- **THEN** the test holds for `rslbot ctl tp 128 128 25 Home`, and does not hold for a teleport offer that is accepted, which has no `to`

#### Scenario: A field of some movements
- **WHEN** a handler for the family `moved` has the test `$ev.object is null`, and a handler for `moved:stand` the test `$ev.to.region == Home`
- **THEN** `enable` succeeds for the first, whose test holds for a teleport and for a sit on the ground, and is answered with an error naming `to` for the second

### Requirement: A movement that is under way
A `moved` event SHALL be handed to a handler when the command has been handed to the simulator, before the movement is done. While the teleport of a `moved:tp` event is under way, `$me.state` SHALL be absent, as "The state of the bot's own avatar" says, and a command of the action that needs the avatar in a region SHALL be refused as it is for anyone. The same SHALL hold for a `placement` event that a teleport brought about.

#### Scenario: No state during a teleport
- **WHEN** a handler for `moved:tp` has the test `$me.state is null`
- **THEN** the test holds for `rslbot ctl tp 128 128 25 Home`, and does not hold for `rslbot ctl requesttp "Jane Doe"`, which moves nothing yet

#### Scenario: A message after the arrival
- **WHEN** `gone` for `moved:tp` has the action of the two commands `sleep 10s` and `im "Rig Owner" gone`, and the operator's teleport ends within those ten seconds
- **THEN** Rig Owner receives `gone`

#### Scenario: A sit and a stand
- **WHEN** a handler for `moved:sit` has the test `$me.state is not null`, and the operator's `sit` on a prim is handed to the simulator
- **THEN** the test holds: no teleport is under way

### Requirement: Handlers for the placement
A handler for `placement` SHALL be handed every `placement` event raised while it is enabled, whatever changed the mode or what is held: a command of the operator, a forced RLV command, the bot itself or an action of a handler. The first `placement` event of a run is raised before a handler of the startup script is enabled, and SHALL be handed to none of them.

#### Scenario: Left alone
- **WHEN** `alone` for `placement` has the test `$ev.mode == manual` and the action `im "Rig Owner" manual`, the bot holds a placement, and `rslbot ctl stand` is carried out
- **THEN** Rig Owner receives `manual`, and nothing when `rslbot ctl home` then makes the bot hold its placement again

#### Scenario: What is held
- **WHEN** a handler for `placement` has the tests `$ev.sit == stand` and `$ev.seat is null`, and `rslbot ctl persist cur stand` is carried out while the bot holds a chair
- **THEN** both tests hold

#### Scenario: Held in another region
- **WHEN** a handler for `placement` has the test `$ev.location.region != $me.state.region`, the avatar is in `Target`, and `rslbot ctl persist Home/128/128/25 stand` is carried out
- **THEN** the test holds

#### Scenario: The first of a run
- **WHEN** the head of the startup script makes the handler `alone` for `placement` and enables it
- **THEN** `alone` is not handed the `placement` event the bot raises at its start, and is handed the next one
