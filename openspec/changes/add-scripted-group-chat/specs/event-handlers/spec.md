# Spec Delta

## MODIFIED Requirements

### Requirement: Commands an action may use
An action SHALL use only `im` (see `message-send`); `say`, `shout` and `whisper` (see "Chat in an action"); `group chat` (see "Group chat in an action"); `accept` and `decline` with a request (see "Answering a request"); and the forms `pause start` and `pause reset` of `handler` on a handler of its own family. Any other command, any other form of `group`, `handler` on another family and any other form of `handler` SHALL be answered with an error when the action is set. A handler for a `sent` event whose action uses `im`, `say`, `shout`, `whisper` or `group chat` SHALL be refused by `enable`, since what it sent would fire it, or another handler for a `sent` event, again.

#### Scenario: Not for an action
- **WHEN** `handler greet action tp 128 128 25` is run
- **THEN** the command is answered with an error naming `tp` and the commands an action may use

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

## ADDED Requirements

### Requirement: Group chat in an action
`group chat GROUP WORD...` in an action SHALL say one line in a group's chat, as the command of that name says it (see `group-chat`, "Group chat command"), with its answers and its limits on the text. The words SHALL be written out or `$` values of the type `string`, joined with single spaces. The command with no word SHALL be answered with an error when the action is set.

#### Scenario: An answer in the group
- **WHEN** the handler `help` for `group:chat` has the filter test `$ev.text == !help` and the action `group chat $ev.group I answer !help`, and Jane Doe says `!help` in `Builders`
- **THEN** the avatar says `I answer !help` in the chat of `Builders`

#### Scenario: No word
- **WHEN** `handler help action group chat $ev.group` is run
- **THEN** the command is answered with an error saying that `group chat` takes a group and a message

#### Scenario: A value that is no text
- **WHEN** the handler `help` for `group:chat` has the action `group chat $ev.group $ev.sender` and `handler help enable` is run
- **THEN** the command is answered with an error naming `Avatar` and `string`

### Requirement: The group of an action's group chat
The GROUP of `group chat` in an action SHALL be written out, and read when the action is carried out as `groups`, "Naming a group", reads it, or a `$` value of the type `Group`, which names the group by its UUID. No other word of the command SHALL be read for a group.

#### Scenario: A group written out
- **WHEN** the handler `tell` for `im:avatar` has the action `group chat "Night Owls" $ev.sender.name wrote: $ev.text`, and Jane Doe sends the avatar `hi`
- **THEN** the avatar says `Jane Doe wrote: hi` in the chat of `Night Owls`

#### Scenario: A value that is no group
- **WHEN** the handler `help` for `group:chat` has the action `group chat $ev.sender hello` and `handler help enable` is run
- **THEN** the command is answered with an error naming `Avatar` and `Group`

#### Scenario: A text that looks like a group
- **WHEN** the handler `help` for `group:chat` has the action `group chat $ev.group $ev.text`, and Jane Doe says `Dancers hello` in `Builders`
- **THEN** the avatar says `Dancers hello` in `Builders` and nothing in `Dancers`

#### Scenario: A group the avatar has left
- **WHEN** the action `group chat Builders hello` is carried out after the avatar left `Builders`
- **THEN** nothing is said, the action has failed, and the operator log names the handler and `Builders`

### Requirement: An action waits for a group's session
When the avatar is not in the session of the group an action's `group chat` names, the action SHALL wait for the command's answer as the operator's command waits (see `group-chat`, "Group chat command"), and its next command SHALL start when that answer has come. A session the grid refuses, or does not open in time, SHALL be a refused command of the action.

#### Scenario: First line after login
- **WHEN** nobody has spoken in `Builders` since the bot logged in, and an action has the commands `group chat Builders hello` and `im $ev.sender done`
- **THEN** the bot enters the session, says `hello`, and only then sends the instant message

#### Scenario: Session refused
- **WHEN** the grid does not let the avatar into the session of `Builders` and an action has the same two commands
- **THEN** nothing is said, no instant message is sent, the action has failed, and the operator log names the handler and the grid's reason

### Requirement: An action's group chat and RLV
A `group chat` of an action SHALL be held to the RLV restrictions as `rlv-restrictions`, "Group chat the avatar sends", says of the command, as every command of an action is (see "Whose commands an action's are").

#### Scenario: Held back by RLV
- **WHEN** a collar holds `sendim`, and `help` fires with the action `group chat $ev.group hello` for a line in `Builders`
- **THEN** nothing is said in `Builders`, the action has failed, and the operator log names `help`, `sendim` and the collar

#### Scenario: A group excepted
- **WHEN** a collar holds `sendim` and `sendim:Builders`, and the same action fires
- **THEN** `hello` is said in `Builders`
