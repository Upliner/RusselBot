# Spec Delta

## ADDED Requirements

### Requirement: Sleep in an action
An action SHALL use `sleep DURATION` (see `command-timing`), with DURATION written out or a value of the type `duration`. A written duration that does not read SHALL be refused when the action is set, and a value of another type by `enable`. `spawn` in front of a `sleep` SHALL be refused when the action is set. `try` in front of a `sleep` SHALL be accepted and change nothing.

#### Scenario: A moment before the answer
- **WHEN** `greet` has the action of the two commands `sleep 3s` and `im $ev.sender hello`, and Jane Doe sends the avatar a message
- **THEN** Jane Doe receives `hello` three seconds or more after her message arrived

#### Scenario: A duration as a value
- **WHEN** `greet` has the parameter `delay` of the type `duration` with the value `10s`, and its action starts with `sleep $params.delay`
- **THEN** `handler greet enable` succeeds, a firing sleeps ten seconds, and after `handler greet param set delay 1m` the next firing sleeps a minute

#### Scenario: Not a duration
- **WHEN** `handler greet action sleep soon` is run
- **THEN** the command is answered with an error that gives the form of a duration

#### Scenario: A value of another type
- **WHEN** the handler `greet` for `im:avatar` has the action `sleep $ev.text` and `handler greet enable` is run
- **THEN** the command is answered with an error naming `string` and `duration`

#### Scenario: A sleep that is spawned
- **WHEN** `handler greet action spawn sleep 5s` is run
- **THEN** the command is answered with an error saying that a `sleep` is not spawned

### Requirement: A sleeping firing
While a firing sleeps, its handler SHALL carry out no other: further firings SHALL wait their turn as behind any command. A `sleep` SHALL go on over a lost session and a login, and the command after it SHALL be carried out or refused as it is at that moment. A `sleep` SHALL write no line to the operator log, and SHALL neither start nor lengthen a pause.

#### Scenario: Firings wait behind a sleep
- **WHEN** `greet` has no pause and the action `sleep 10s` and `im $ev.sender hello`, and Jane Doe and John Roe send a message in the same second, Jane Doe first
- **THEN** Jane Doe receives `hello` ten seconds later and John Roe twenty seconds later

#### Scenario: Kicked in a sleep
- **WHEN** a firing of `greet` is in its `sleep 10s`, the avatar is kicked, and the bot is not in a region when the sleep ends
- **THEN** the `im` is refused as the control socket refuses it between logins, the action has failed, and no pause starts

#### Scenario: Other handlers go on
- **WHEN** a firing of `greet` sleeps and an event fires that the handler `log` is for
- **THEN** `log` acts on it without waiting for `greet`

### Requirement: Spawn in an action
A command of an action marked with `spawn` SHALL be carried out as the same command without the mark, and the action SHALL NOT wait for an answer that does not come at once: it SHALL go on with its next command, or end as one that was carried out to its end. An answer that comes at once SHALL count as it does without `spawn`: a refusal ends the action unless the command is marked with `try`.

#### Scenario: Not waited for
- **WHEN** `radio` has the action `spawn attach "Bot gear/Radio"` and `im "Rig Owner" "putting it on"`, and fires
- **THEN** Rig Owner receives `putting it on` before the Radio shows on the avatar


#### Scenario: Refused at once
- **WHEN** a collar holds `tploc` and the same action is carried out
- **THEN** the operator log names `club`, the `tp` and `tploc`, Rig Owner receives nothing, and the action has failed

#### Scenario: Refused at once under try
- **WHEN** a collar holds `tploc` and the first command of the action is `try spawn tp 128 128 25 Club`
- **THEN** Rig Owner receives `leaving`, and the action has succeeded

#### Scenario: A command that waits for nothing
- **WHEN** an action has the command `spawn say hello`
- **THEN** it is carried out, answered and logged as `say hello` is

### Requirement: Commands after a spawned teleport
A command of an action after a spawned teleport SHALL be carried out while the avatar travels, and refused as it is then: one that talks to the grid, an instant message or a line of chat among them, SHALL be refused as between logins until the avatar has arrived.

#### Scenario: Talking while the avatar travels
- **WHEN** `club` has the action `spawn tp 128 128 25 Club` and `im "Rig Owner" leaving`, and fires
- **THEN** the `im` is refused as the control socket refuses it between logins, and the action has failed

### Requirement: A spawned command that ends later
A spawned command of an action that is refused after the action has gone on SHALL NOT end the action or change whether it succeeded. The operator log SHALL then have the line that "Handlers appear in the operator log" gives a refused command of an action. The command SHALL go on to its end when its handler is disabled meanwhile, and whether or not the handler has begun another firing.

#### Scenario: A teleport that fails later
- **WHEN** `club` has the action `spawn tp 128 128 25 Nowhere`, and the grid reports that the teleport failed
- **THEN** the action has succeeded and its pause has started, and the operator log has a line with `club`, the `tp` and the grid's reason

#### Scenario: Disabled meanwhile
- **WHEN** `handler club disable` is run while a spawned `tp` of `club` is under way
- **THEN** the avatar arrives all the same

#### Scenario: The next firing
- **WHEN** a spawned `tp` of `club` is under way, its action has ended, and another event of `club` has waited its turn
- **THEN** `club` begins that firing without waiting for the teleport to end

### Requirement: Events of a spawned command
A spawned command SHALL hold back from the handlers of this capability the events the same command holds back when it is waited for (see "Events of an action's movement" and "Events of an action's attachments"), from its start until it has ended, however far its action has got by then.

#### Scenario: The arrival of a spawned teleport
- **WHEN** `club` teleports the avatar with `spawn tp 128 128 25 Club`, its action has ended, and `log` is for `region:entered` with the action `im "Rig Owner" $ev.region`
- **THEN** Rig Owner receives nothing for that arrival, and receives `Target` when the operator then runs `rslbot ctl tp 128 128 25 Target`

#### Scenario: Taken off its seat
- **WHEN** the avatar is seated on a bench, `club` gives `spawn tp 128 128 25 Club`, and `stood` is for `sit:stood`
- **THEN** `stood` is not handed the `sit:stood` event of that teleport

#### Scenario: A spawned attach
- **WHEN** a handler gives `spawn attach $ev.item`, its action has ended, and `worn` is for `attachment:attached`
- **THEN** `worn` is not handed the event of that item showing on the avatar

## MODIFIED Requirements

### Requirement: Action
`handler NAME action COMMAND...` SHALL set what the handler does. With several arguments they SHALL be the words of one command. With one argument it SHALL be read as the startup script is read (see `startup-script`, "Script lines" and "Arguments of a command"): one command per line. The word `try` in front of a command SHALL mark it as one whose refusal does not stop the action. The word `spawn` in front of a command SHALL mark it as one whose answer the action does not wait for (see "Spawn in an action"); a command with both marks SHALL have `try` first.

#### Scenario: One command
- **WHEN** `handler greet action im $ev.sender $params.message` is run
- **THEN** the action is the one command `im` with two values

#### Scenario: Several commands
- **WHEN** the startup script has `handler greet action "` followed by the lines `try im $ev.sender hello`, `im $ev.sender $params.message` and `"`
- **THEN** the action has two commands, the first marked with `try`

#### Scenario: Both marks
- **WHEN** `handler club action try spawn tp 128 128 25 Club` is run
- **THEN** the action is the one command `tp`, marked with `try` and with `spawn`, and `handler club show` gives it back as written

#### Scenario: The marks the other way round
- **WHEN** `handler club action spawn try tp 128 128 25 Club` is run
- **THEN** the command is answered with an error saying that `try` comes first

### Requirement: Commands an action may use
An action SHALL use only `im` (see `message-send`); `say`, `shout` and `whisper` (see "Chat in an action"); `group chat` (see "Group chat in an action"); `accept` and `decline` with a request (see "Answering a request"); `pay` (see "Pay in an action"); `dialog answer` and `dialog ignore` with a dialog (see "Answering a dialog"); `tp`, `sit`, `stand` and `home` (see "Movement in an action"); `tplm`, `requesttp` and `sendtp` (see "Teleports with others in an action"); `touch` (see "Touch in an action"); `addfriend` and `group invite` (see "Offers in an action"); `attach`, `wear`, `detach`, `anim` and `sound` (see "The inventory in an action"); `sleep` (see "Sleep in an action"); and the forms `pause start` and `pause reset` of `handler` on a handler of its own family. Any other command, any other form of `group` or of `dialog`, `handler` on another family and any other form of `handler` SHALL be answered with an error when the action is set. A handler for a `sent` event whose action uses `im`, `say`, `shout`, `whisper` or `group chat` SHALL be refused by `enable`, since what it sent would fire it, or another handler for a `sent` event, again. A handler for a `money` event other than `money:received`, the family `money` among them, whose action uses `pay` SHALL be refused by `enable`, since its payment would fire it, or another such handler, again. A handler for a `dialog_closed` event whose action uses `dialog answer` or `dialog ignore` SHALL be refused by `enable`, since the dialog it tells of is closed.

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

### Requirement: Carrying out an action
The commands of an action SHALL be carried out in order, one at a time, each starting when the one before it has been answered, or, where that one is marked with `spawn`, has been answered or has gone on by itself (see "Spawn in an action"). A refused command that is not marked with `try` SHALL end the action, and the action SHALL then have failed. An action that was carried out to its end SHALL have succeeded, also while a spawned command of it is still under way. A handler SHALL carry out one action at a time: further firings SHALL wait their turn, in the order their events arrived.

#### Scenario: Refused command
- **WHEN** an action has the commands `im $ev.sender hello` and `im $ev.sender again`, and the first is refused
- **THEN** the second is not carried out, the action has failed, and no pause starts

#### Scenario: Refused under try
- **WHEN** the first command is `try im $ev.sender hello` and is refused, and the second goes out
- **THEN** the action has succeeded and the pause starts

#### Scenario: Succeeded with a command under way
- **WHEN** the one command of an action is `spawn tp 128 128 25 Club` and the teleport has begun
- **THEN** the action has succeeded and the pause starts, before the avatar has arrived

### Requirement: Disabling and deleting
`handler NAME disable` SHALL stop the handler from acting, drop the firings that wait, and keep everything else: its parameters and their values, its filter, its pauses and its rate limit. A firing being carried out SHALL end after the command it is carrying out, and at once where that command is a `sleep`. `disable` on a disabled handler SHALL succeed and say that nothing changed. `handler NAME delete` SHALL remove the handler and its dependent handlers, enabled or not, and SHALL end a `sleep` of theirs at once.

#### Scenario: Disable keeps the values
- **WHEN** `greet` is disabled and enabled again
- **THEN** its parameter values, its filter and its pause period are as before

#### Scenario: Delete
- **WHEN** `handler greet delete` is run and `handler greet show` after it
- **THEN** the second command exits with status 1 with a text that names `greet`

#### Scenario: Disabled in its sleep
- **WHEN** `greet` has the action `sleep 10m` and `im $ev.sender hello`, a firing of it sleeps, and `handler greet disable` is run
- **THEN** no instant message goes out, neither then nor ten minutes later, and no pause starts

#### Scenario: Enabled again
- **WHEN** `greet` is then enabled again and Jane Doe sends a message
- **THEN** `greet` acts on that message, with a sleep of its own

#### Scenario: Deleted in its sleep
- **WHEN** a firing of `greet` sleeps and `handler greet delete` is run
- **THEN** no command of that firing is carried out after it
