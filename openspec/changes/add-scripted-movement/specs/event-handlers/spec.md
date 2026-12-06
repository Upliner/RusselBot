## MODIFIED Requirements

### Requirement: Commands an action may use
An action SHALL use only `im` (see `message-send`); `say`, `shout` and `whisper` (see "Chat in an action"); `group chat` (see "Group chat in an action"); `accept` and `decline` with a request (see "Answering a request"); `pay` (see "Pay in an action"); `dialog answer` and `dialog ignore` with a dialog (see "Answering a dialog"); `tp`, `sit`, `stand` and `home` (see "Movement in an action"); and the forms `pause start` and `pause reset` of `handler` on a handler of its own family. Any other command, any other form of `group` or of `dialog`, `handler` on another family and any other form of `handler` SHALL be answered with an error when the action is set. A handler for a `sent` event whose action uses `im`, `say`, `shout`, `whisper` or `group chat` SHALL be refused by `enable`, since what it sent would fire it, or another handler for a `sent` event, again. A handler for a `money` event other than `money:received`, the family `money` among them, whose action uses `pay` SHALL be refused by `enable`, since its payment would fire it, or another such handler, again. A handler for a `dialog_closed` event whose action uses `dialog answer` or `dialog ignore` SHALL be refused by `enable`, since the dialog it tells of is closed.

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
- **WHEN** `handler greet action tplm Home` or `handler greet action persist` is run
- **THEN** the command is answered with an error naming the command and the commands an action may use

### Requirement: What an action causes
An event that a command of an action causes SHALL be handed to no handler of this capability, with these exceptions. A `sent` event, the `money` event of a payment that a `pay` of an action sent and the `dialog_closed` event of a dialog that a command of an action answered or ignored SHALL be handed on, each with `by` as `handler`. The `moved` and `state` events that a command of an action causes SHALL fire as `bot-events` says, a `moved` event with `by` as `handler` and the handler's name. Of the avatar's own events (see `bot-events`, "The avatar's own events fire whatever caused them"), the `teleport`, `region` and `sit` events SHALL be held back as "Events of an action's movement" says, and the `session`, `attachment` and `friend` events and `alert` SHALL be handed on.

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

### Requirement: Whose commands an action's are
A command of an action SHALL be carried out as the control socket carries out the same command, as the handler's and not the operator's. RLV restrictions SHALL apply to it as to what the bot does by itself. It SHALL NOT be the command that `rlv mode override` exempts and SHALL leave the override in place. It SHALL change the placement mode only where it moves the avatar: a `tp`, a `sit`, a `stand` and an `accept` of a teleport offer that is carried out SHALL put the bot in manual mode, as the operator's does (see `avatar-commands`, "Commands that suspend automatic placement"), and `home` SHALL put it in holding mode. A command that is refused, and every other command of an action, SHALL leave the mode as it is.

#### Scenario: Held back by RLV
- **WHEN** a collar holds `sendim`, and `greet` fires with the action `im $ev.sender hello` for Jane Doe's message
- **THEN** Jane Doe receives nothing, and the operator log names `greet`, Jane Doe, `sendim` and the collar

#### Scenario: Override not used up
- **WHEN** `rlv mode override` is in force and a handler's action sends an instant message
- **THEN** the message is held to the restrictions, and the override is still in force for the operator's next command

#### Scenario: Manual after a handler's teleport
- **WHEN** the bot holds a seat in `Target` and the handler `club` teleports the avatar to `Club` with `tp 128 128 25 Club`
- **THEN** `status` prints `mode: manual`, and the bot does not take the avatar back by itself

#### Scenario: Holding again
- **WHEN** a handler then acts with `home`
- **THEN** `status` prints `mode: holding`, and the bot teleports the avatar to the held location and seats it there

#### Scenario: A message changes nothing
- **WHEN** the bot holds a seat and a handler acts with `im $ev.sender hello`
- **THEN** `status` still prints `mode: holding`

#### Scenario: A refused teleport
- **WHEN** a collar holds `tploc`, the bot holds a seat, and a handler's `tp 128 128 25 Club` is refused
- **THEN** `status` still prints `mode: holding`

## ADDED Requirements

### Requirement: Movement in an action
`tp`, `sit`, `stand` and `home` in an action SHALL be carried out as the commands of those names in `avatar-commands` are, with what "Whose commands an action's are" says, and SHALL be answered as those are: `tp` when the avatar has arrived or the teleport has failed, and `sit` on an object when the simulator has confirmed or refused the sit. `stand` and `home` SHALL take no argument, and one written with an argument SHALL be answered with an error when the action is set.

#### Scenario: Come when called
- **WHEN** the list `trusted` holds Jane Doe, the handler `club` for `im:avatar` has the tests `$ev.sender in trusted` and `$ev.text == "go club"` and the commands `tp 128 128 25 Club` and `im $ev.sender "I am there"`, and Jane Doe sends the avatar `go club`
- **THEN** the avatar is teleported to 128, 128, 25 in `Club`, and Jane Doe receives `I am there` after it has arrived and not before

#### Scenario: A teleport that fails
- **WHEN** the grid has no region `Club` and `club` fires
- **THEN** the `tp` is refused saying that the region was not found, no instant message goes out, the action has failed, and the operator log names `club` and the reason

#### Scenario: Back to its place
- **WHEN** the handler `back` for `im:avatar` has the tests `$ev.sender in trusted` and `$ev.text == "go home"` and the action `home`, and Jane Doe sends the avatar `go home`
- **THEN** the bot holds its last placement again and takes the avatar there

#### Scenario: Stand up
- **WHEN** a handler has the action `stand` and fires while the avatar is seated on a bench
- **THEN** the avatar stands, and the action has succeeded

#### Scenario: Held back by RLV
- **WHEN** a collar holds `tploc` and `club` fires
- **THEN** the avatar stays where it is, and the operator log names `club`, `tploc` and the collar

#### Scenario: An argument for stand
- **WHEN** `handler x action stand now` or `handler x action home Target` is run
- **THEN** the command is answered with an error saying that the command takes no argument

### Requirement: The place of an action's teleport
`tp X Y [Z] [REGION...]` in an action SHALL take X, Y and Z written out, as the `tp` command reads them, and the region as the words after them, each written out or a `$` value of the type `string`, joined with single spaces. A `$` value SHALL NOT be read as a coordinate: one in the place of X or Y SHALL be answered with an error when the action is set, and the first one after them SHALL start the region's name.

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
- **WHEN** `handler club action tp $params.x 128` is run
- **THEN** the command is answered with an error saying that a coordinate is written out

#### Scenario: Not a number
- **WHEN** `handler club action tp north 128` or `handler club action tp 128` is run
- **THEN** the command is answered with the error the `tp` command gives for those coordinates

#### Scenario: A value that is no text
- **WHEN** the parameter `place` has the type `int`, the action is `tp 128 128 25 $params.place`, and `handler club enable` is run
- **THEN** the command is answered with an error naming `int` and `string`

### Requirement: The seat of an action's sit
`sit OBJECT` in an action SHALL take a UUID written out or a value that is an `Object`, and `sit ground` the word written out. Any other written word SHALL be answered with an error when the action is set, a value of another type SHALL be refused by `enable`, and an `Object` that has no UUID SHALL give the firing up as an absent value does (see "An absent value in a firing").

#### Scenario: A seat written out
- **WHEN** a handler for `region:entered` has the test `$ev.region == Home` and the action `sit ` followed by the UUID of a sofa, and the operator teleports the avatar to `Home`
- **THEN** the avatar sits on the sofa

#### Scenario: The object that asked
- **WHEN** the handler `seat` for `im:object` has the tests `$ev.sender.owner in trusted` and `$ev.text == "sit on me"` and the action `sit $ev.sender`, and a bench of Jane Doe sends the avatar that instant message
- **THEN** the avatar sits on the bench

#### Scenario: On the ground
- **WHEN** a handler has the action `sit ground` and fires while the avatar stands
- **THEN** the avatar sits on the ground

#### Scenario: A UUID as a value
- **WHEN** a handler for `sit:seated` has the action `sit $ev.object` and is enabled
- **THEN** `enable` is answered with an error naming `uuid` and `Object`

#### Scenario: An object that does not say which it is
- **WHEN** `seat` fires for an instant message that does not give its object's UUID
- **THEN** nothing is sent, and the operator log names `seat` and `$ev.sender`

#### Scenario: A name written out
- **WHEN** `handler seat action sit sofa` is run
- **THEN** the command is answered with an error saying that a seat is a UUID or `ground`

#### Scenario: A sit the simulator refuses
- **WHEN** `seat` fires and the bench has no room
- **THEN** the `sit` is refused with the simulator's reason within 15 seconds, and the action has failed

### Requirement: Events of an action's movement
While a `tp` or a `sit` of an action, or its `accept` of a teleport offer, is being carried out, from its start until it is answered, the `teleport`, `region` and `sit` events that fire SHALL be handed to no handler of this capability, the event of the command's outcome among them. Nor SHALL the next `sit:stood` event of an avatar that was seated when such a command, or a `stand` of an action, began. A handler of `bot-handlers` SHALL be handed them all.

#### Scenario: Its own arrival
- **WHEN** the handler `hop` for `region:entered` has the action `tp 128 128 25 Club`, and the operator teleports the avatar to `Home`
- **THEN** `hop` acts once: the avatar goes on to `Club`, and the `region:left` and `region:entered` events of that teleport are handed to no scripted handler

#### Scenario: Another handler's arrival
- **WHEN** `club` teleports the avatar to `Club`, and `log` is for `region:entered` with the action `im "Rig Owner" $ev.region`
- **THEN** Rig Owner receives nothing for that arrival

#### Scenario: On arrival, sit
- **WHEN** a handler for `region:entered` has the action `sit ` followed by a sofa's UUID, the operator teleports the avatar to `Home`, and `seated` is for `sit:seated`
- **THEN** the avatar sits on the sofa, and `seated` is not handed the `sit:seated` event of that sit

#### Scenario: Taken off its seat
- **WHEN** the avatar is seated on a bench, `club` teleports it to `Club`, and `stood` is for `sit:stood`
- **THEN** `stood` is not handed the `sit:stood` event of that teleport, whether it fires before the arrival or after it

#### Scenario: A stand of an action
- **WHEN** a handler acts with `stand` while the avatar is seated, and `stood` is for `sit:stood` with the action `sit ` followed by the bench's UUID
- **THEN** `stood` is not handed that `sit:stood` event, and the avatar stays standing

#### Scenario: The operator's stand afterwards
- **WHEN** the avatar is then seated again and `rslbot ctl stand` is run
- **THEN** `stood` is handed the `sit:stood` event and seats the avatar again

#### Scenario: A teleport that fails
- **WHEN** `club` gives `tp 128 128 25 Nowhere` and the grid reports that the teleport failed, and `failed` is for `teleport:failed`
- **THEN** `failed` is not handed the event, and the operator log has the line of `club` with the reason

#### Scenario: Other events go on
- **WHEN** the simulator announces a restart while a `tp` of an action is under way, and `warn` is for `alert`
- **THEN** `warn` is handed the `alert` event

#### Scenario: The handler that holds the placement
- **WHEN** the bot holds a seat, and a handler's `tp` takes the avatar away
- **THEN** the handler that holds the placement is handed the `moved:tp` event and what follows it, and goes to manual mode

#### Scenario: After home
- **WHEN** a handler acts with `home`, the bot teleports the avatar to the held location, and `log` is for `region:entered`
- **THEN** `log` is handed the `region:entered` event of that arrival, which the handler that holds the placement brought about
