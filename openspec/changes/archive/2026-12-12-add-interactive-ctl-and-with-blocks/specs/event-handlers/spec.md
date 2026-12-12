# Spec Delta

## MODIFIED Requirements

### Requirement: Commands an action may use
An action SHALL use only `im` (see `message-send`); `say`, `shout` and `whisper` (see "Chat in an action"); `group chat` (see "Group chat in an action"); `accept` and `decline` with a request (see "Answering a request"); `pay` (see "Pay in an action"); `dialog answer` and `dialog ignore` with a dialog (see "Answering a dialog"); `tp`, `sit`, `stand` and `home` (see "Movement in an action"); `tplm`, `requesttp` and `sendtp` (see "Teleports with others in an action"); `touch` (see "Touch in an action"); `addfriend` and `group invite` (see "Offers in an action"); `attach`, `wear`, `detach`, `anim` and `sound` (see "The inventory in an action"); `ding` (see "Ding in an action"); `sleep` (see "Sleep in an action"); every form of `handler` that changes a handler, on any handler, by its name or as `this` or `parent` (see "This and parent in an action", "Writing a variable in an action" and "Changing handlers in an action"), a block among them (see `handler-bodies`); and `global NAME` with `set`, `add`, `remove` or `clear`. Any other command, any other form of `group` or of `dialog`, `handler list`, the forms `show` and `param` of `handler` with nothing after `param`, `param PARAM show`, and any other form of `global` SHALL be answered with an error when the action is set. A handler for a `sent` event whose action uses `im`, `say`, `shout`, `whisper` or `group chat` SHALL be refused by `enable`, since what it sent would fire it, or another handler for a `sent` event, again. A handler for a `money` event other than `money:received`, the family `money` among them, whose action uses `pay` SHALL be refused by `enable`, since its payment would fire it, or another such handler, again. A handler for a `dialog_closed` event whose action uses `dialog answer` or `dialog ignore` SHALL be refused by `enable`, since the dialog it tells of is closed. A handler for a `moved` event, the family `moved` among them, whose action uses `tp`, `tplm`, `requesttp`, `sit`, `stand` or `home` SHALL be refused by `enable`, since its movement would fire it, or another handler for a `moved` event, again.

#### Scenario: Not for an action
- **WHEN** `handler greet action shutdown` is run
- **THEN** the command is answered with an error naming `shutdown` and the commands an action may use

#### Scenario: Another family
- **WHEN** `handler greet action handler other pause reset` is run
- **THEN** the action is accepted, and a firing of `greet` forgets the pauses of `other`

#### Scenario: A form that only answers
- **WHEN** `handler greet action handler other show` or `handler greet action handler list` is run
- **THEN** the command is answered with an error naming the form and saying that an action changes handlers and does not show them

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

#### Scenario: A ding is for an action
- **WHEN** `handler greet action ding message-new-instant.ogg local web` is run
- **THEN** the action is accepted, and `handler greet show` gives it back as written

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

#### Scenario: The handler by another word
- **WHEN** `handler greet:seen action handler parent pause start $ev.to` is run
- **THEN** the action is accepted, as with `greet` written in the place of `parent`

#### Scenario: The globals listed by an action
- **WHEN** `handler greet action global` is run
- **THEN** the command is answered with an error naming the forms of `global` an action may use

