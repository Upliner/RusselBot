## MODIFIED Requirements

### Requirement: Commands an action may use
An action SHALL use only `im` (see `message-send`); `say`, `shout` and `whisper` (see "Chat in an action"); `group chat` (see "Group chat in an action"); `accept` and `decline` with a request (see "Answering a request"); `pay` (see "Pay in an action"); `dialog answer` and `dialog ignore` with a dialog (see "Answering a dialog"); `tp`, `sit`, `stand` and `home` (see "Movement in an action"); `tplm`, `requesttp` and `sendtp` (see "Teleports with others in an action"); `touch` (see "Touch in an action"); `addfriend` and `group invite` (see "Offers in an action"); `attach`, `wear`, `detach`, `anim` and `sound` (see "The inventory in an action"); and the forms `pause start` and `pause reset` of `handler` on a handler of its own family. Any other command, any other form of `group` or of `dialog`, `handler` on another family and any other form of `handler` SHALL be answered with an error when the action is set. A handler for a `sent` event whose action uses `im`, `say`, `shout`, `whisper` or `group chat` SHALL be refused by `enable`, since what it sent would fire it, or another handler for a `sent` event, again. A handler for a `money` event other than `money:received`, the family `money` among them, whose action uses `pay` SHALL be refused by `enable`, since its payment would fire it, or another such handler, again. A handler for a `dialog_closed` event whose action uses `dialog answer` or `dialog ignore` SHALL be refused by `enable`, since the dialog it tells of is closed.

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

### Requirement: Whose commands an action's are
A command of an action SHALL be carried out as the control socket carries out the same command, as the handler's and not the operator's. RLV restrictions SHALL apply to it as to what the bot does by itself. It SHALL NOT be the command that `rlv mode override` exempts and SHALL leave the override in place. It SHALL change the placement mode only where it moves the avatar: a `tp`, a `tplm`, a `requesttp`, a `sit`, a `stand` and an `accept` of a teleport offer that is carried out SHALL put the bot in manual mode, as the operator's does (see `avatar-commands`, "Commands that suspend automatic placement"), and `home` SHALL put it in holding mode. A command that is refused, and every other command of an action, SHALL leave the mode as it is.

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

#### Scenario: Manual after asking for a teleport
- **WHEN** the bot holds a seat and a handler acts with `requesttp $ev.sender`
- **THEN** `status` prints `mode: manual`, as after the operator's `requesttp`

#### Scenario: An offer changes nothing
- **WHEN** the bot holds a seat and a handler acts with `sendtp $ev.sender`, `touch` or `attach`
- **THEN** `status` still prints `mode: holding`

### Requirement: Events of an action's movement
While a `tp`, a `tplm` or a `sit` of an action, or its `accept` of a teleport offer, is being carried out, from its start until it is answered, the `teleport`, `region` and `sit` events that fire SHALL be handed to no handler of this capability, the event of the command's outcome among them. Nor SHALL the next `sit:stood` event of an avatar that was seated when such a command, or a `stand` of an action, began. A handler of `bot-handlers` SHALL be handed them all.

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

#### Scenario: By a landmark
- **WHEN** a handler teleports the avatar with `tplm Landmarks/Club`, and `log` is for `region:entered` with the action `im "Rig Owner" $ev.region`
- **THEN** Rig Owner receives nothing for that arrival

#### Scenario: A teleport that was asked for
- **WHEN** a handler acts with `requesttp "Jane Doe"`, Jane Doe sends her offer a minute later and the bot follows it
- **THEN** `log` is handed the `region:entered` event of that arrival, since the `requesttp` was answered when it was sent

## ADDED Requirements

### Requirement: Teleports with others in an action
`tplm ITEM`, `requesttp AVATAR [WORD...]` and `sendtp AVATAR [WORD...]` in an action SHALL be carried out and answered as the commands of those names in `avatar-commands` are. AVATAR SHALL be one word, written out as `im` in an action takes its recipient, or a value that is an `Avatar`; the words after it, each written out or a `$` value of the type `string`, SHALL be the message, joined with single spaces. "The inventory in an action" says how ITEM is given.

#### Scenario: Bring me to you
- **WHEN** the handler `fetch` for `im:avatar` has the tests `$ev.sender in trusted` and `$ev.text == "come here"` and the action `requesttp $ev.sender`, and Jane Doe, who is in `trusted`, sends the avatar `come here`
- **THEN** Jane Doe is asked for a teleport, and the bot follows the offer she then sends

#### Scenario: Come to me
- **WHEN** the handler `lift` has the test `$ev.text == "take me"` and the action `sendtp $ev.sender "This way"`
- **THEN** the avatar that sent the message is offered a teleport to the bot's avatar with the message `This way`

#### Scenario: By a landmark, and then a word
- **WHEN** the handler `club` has the commands `tplm Landmarks/Club` and `im $ev.sender "I am there"`
- **THEN** the instant message goes out when the avatar has arrived at the landmark's place, and not before

#### Scenario: A landmark that is not there
- **WHEN** the inventory has no `Landmarks/Club` and `club` fires
- **THEN** the `tplm` is refused, no instant message goes out, and the operator log names `club` and the reason

#### Scenario: Not an avatar
- **WHEN** a handler for `im` has the action `sendtp $ev.sender` and is enabled
- **THEN** `enable` is answered with an error naming `Sender` and `Avatar`

#### Scenario: A message from a value
- **WHEN** a handler has the parameter `note` of the type `string` with the value `please come` and the action `requesttp "Jane Doe" $params.note now`
- **THEN** Jane Doe is asked with the message `please come now`

### Requirement: Touch in an action
`touch OBJECT [--face N] [--at U,V]` in an action SHALL click an object as the `touch` command of `avatar-commands` does. OBJECT SHALL be a UUID written out or a value that is an `Object`. `--face` and `--at`, with what each takes, SHALL be written out: a `$` value SHALL NOT be read as an option or as what one takes. A value of another type SHALL be refused by `enable`, and an `Object` that has no UUID SHALL give the firing up as an absent value does.

#### Scenario: The object that spoke
- **WHEN** the handler `press` for `chat` has the tests `$ev.sender is Object` and `$ev.text == "touch me"` and the action `touch $ev.sender.Object`, and a box nearby says `touch me`
- **THEN** the box is clicked once

#### Scenario: A face written out
- **WHEN** a handler has the action `touch ` followed by a door's UUID and `--face 2`
- **THEN** a firing clicks face 2 of the door

#### Scenario: A sender is no object
- **WHEN** a handler for `chat` has the action `touch $ev.sender` and is enabled
- **THEN** `enable` is answered with an error naming `Sender` and `Object`

#### Scenario: A value for an option
- **WHEN** `handler press action touch $ev.sender.Object --face $params.face` is run
- **THEN** the command is answered with an error saying that what `--face` takes is written out

#### Scenario: An object the bot has not learned of
- **WHEN** `press` fires for an object outside the scan distance
- **THEN** the `touch` is refused as the operator's is, and the operator log names `press` and the reason

### Requirement: Offers in an action
`addfriend AVATAR [WORD...]` and `group invite GROUP AVATAR` in an action SHALL be carried out as the commands of those names in `friend-list` and `groups` are. GROUP SHALL be given as `group chat` in an action takes its group, and AVATAR and the words of a message as "Teleports with others in an action" says. `group chat` and `group invite` SHALL be the only forms of `group` an action uses.

#### Scenario: An invitation for who asks
- **WHEN** the handler `join` for `im:avatar` has the test `$ev.text == "invite me"` and the action `group invite Builders $ev.sender`, and Jane Doe sends the avatar `invite me`
- **THEN** Jane Doe is invited into `Builders`

#### Scenario: A group the avatar may not invite into
- **WHEN** the avatar has no right to invite into `Builders` and `join` fires
- **THEN** nothing is sent, the action has failed, and the operator log names `join` and the reason

#### Scenario: Friendship for a payer
- **WHEN** a handler for `money:received` has the test `$ev.amount >= 1000` and the action `addfriend $ev.party.Avatar "Thank you"`
- **THEN** an avatar that pays L$1000 is offered friendship with the text `Thank you`

#### Scenario: Joining is not for an action
- **WHEN** `handler club action group join 01234567-9abc-defe-dcba-987654321000` or `handler club action group activate Builders` is run
- **THEN** the command is answered with an error naming the form and the commands an action may use

### Requirement: The inventory in an action
`attach ITEM [BODY PART...]`, `wear ITEM`, `detach WHAT...`, `anim play ITEM`, `anim stop ITEM` and `sound ITEM` in an action SHALL be carried out and answered as the commands of those names in `avatar-outfit` and `animation-sound` are. ITEM SHALL be one word written out, a UUID or a path, or a `$` value of the type `uuid` or `Item`; a `string` SHALL NOT be read as a path. A body part, and a WHAT that is no item, SHALL be written out. An `Item` that has no UUID SHALL give the firing up.

#### Scenario: Back on
- **WHEN** the handler `keep` for `attachment:detached` has the test `$ev.point == 2` and the action `attach $ev.item`, and the item on point 2 comes off
- **THEN** the item is attached again, to the point the inventory records for it

#### Scenario: A dance on request
- **WHEN** a handler has the test `$ev.text == dance` and the action `anim play Animations/Dance`, and another the test `$ev.text == stop` and the action `anim stop Animations/Dance`
- **THEN** the animation starts for the first message and stops for the second

#### Scenario: A sound for a payment
- **WHEN** a handler for `money:received` has the action `sound Sounds/Coin`
- **THEN** the sound plays once for each payment the avatar receives

#### Scenario: A body part written out
- **WHEN** a handler has the action `attach Objects/Collar neck` and another the action `detach left hand`
- **THEN** the first attaches the collar to the neck, and the second takes off what is on the left hand

#### Scenario: What was just given
- **WHEN** a handler for `request:inventory` has the test `$ev.sender in trusted` and the commands `accept $ev` and `try wear $ev.item`, and Jane Doe gives the avatar an object
- **THEN** the offer is accepted and the object is attached, and for an offer that does not say which item it is the `wear` gives the firing up after the offer was accepted

#### Scenario: A text is no path
- **WHEN** a handler for `im` has the action `wear $ev.text` and is enabled
- **THEN** `enable` is answered with an error naming `string` and `uuid`

#### Scenario: Held back by RLV
- **WHEN** a collar holds `detach` on itself and `keep` or any handler acts with `detach` and the collar's item
- **THEN** the collar stays on, and the operator log names the handler and the restriction

#### Scenario: Not found
- **WHEN** a handler acts with `wear Clothing/Hat` and the inventory has no such item
- **THEN** the command is refused as the operator's is, and the action has failed

### Requirement: Events of an action's attachments
While an `attach`, a `wear` or a `detach` of an action is being carried out, from its start until it is answered, the `attachment` events that fire SHALL be handed to no handler of this capability, the event of the command's outcome among them. A handler of `bot-handlers` SHALL be handed them all.

#### Scenario: Its own attachment
- **WHEN** `keep` attaches an item again, and `worn` is for `attachment:attached` with the action `im "Rig Owner" attached`
- **THEN** Rig Owner receives nothing for that attachment

#### Scenario: The operator's attachment
- **WHEN** `rslbot ctl attach Objects/Collar` is then run
- **THEN** `worn` is handed the `attachment:attached` event, and Rig Owner receives `attached`

#### Scenario: Two handlers that undo each other
- **WHEN** `keep` attaches whatever comes off, and `strip` is for `attachment:attached` with the action `detach $ev.item`, and the operator takes an item off
- **THEN** `keep` attaches it once and `strip` is not handed that attachment, so the item stays on

#### Scenario: An animation holds nothing back
- **WHEN** an `anim play` of an action is being carried out and the operator attaches an item
- **THEN** `worn` is handed the `attachment:attached` event
