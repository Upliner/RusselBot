# Spec Delta

## MODIFIED Requirements

### Requirement: Commands an action may use
An action SHALL use only `im` (see `message-send`); `say`, `shout` and `whisper` (see "Chat in an action"); `accept` and `decline` with a request (see "Answering a request"); and the forms `pause start` and `pause reset` of `handler` on a handler of its own family. Any other command, `handler` on another family and any other form of `handler` SHALL be answered with an error when the action is set. A handler for a `sent` event whose action uses `im`, `say`, `shout` or `whisper` SHALL be refused by `enable`, since what it sent would fire it, or another handler for a `sent` event, again.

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

## ADDED Requirements

### Requirement: Chat in an action
`say WORD...`, `shout WORD...` and `whisper WORD...` in an action SHALL say one line of local chat: their words, each written out or a `$` value of the type `string`, joined with single spaces. The line SHALL be said as the command of that name says it (see `message-send`), with its answers and its limits on the text. One of them with no word SHALL be answered with an error when the action is set.

#### Scenario: An answer in chat
- **WHEN** the handler `help` for `chat:say` has the filter test `$ev.text == !help` and the action `say I answer !help and !time`, and Jane Doe says `!help`
- **THEN** the avatar says `I answer !help and !time` on channel 0 with normal range

#### Scenario: A value in the line
- **WHEN** the handler `greet` for `chat:say` has the action `shout Welcome, $ev.sender.name`, and Jane Doe says `hi`
- **THEN** the avatar shouts `Welcome, Jane Doe` on channel 0

#### Scenario: No word
- **WHEN** `handler greet action say` is run
- **THEN** the command is answered with an error saying that `say` takes a message

#### Scenario: A value of another type
- **WHEN** the handler `greet` for `chat:say` has the action `say $ev.sender` and `handler greet enable` is run
- **THEN** the command is answered with an error naming `Sender` and `string`

#### Scenario: A line too long
- **WHEN** the action `say You said: $ev.text` is carried out for a line of 1020 bytes
- **THEN** the avatar says nothing, the action has failed, and the operator log names the handler and the limit

#### Scenario: Held back by RLV
- **WHEN** a collar holds `sendchat`, and `help` fires with the action `say hello` for Jane Doe's line
- **THEN** the avatar says nothing on channel 0, the action has failed, and the operator log names `help`, `sendchat` and the collar

### Requirement: The channel of an action's chat
The first word of `say` in an action, when it is written out, SHALL be read as "Chat-bar parsing of say messages" of `message-send` reads the start of a message: for a channel, `/shout` or `/whisper`. `//` there SHALL be answered with an error when the action is set. Nothing else SHALL be read that way: not a `$` value, and no word of `shout` or `whisper`. An action's chat SHALL neither use nor change the channel that the operator's `//` stands for.

#### Scenario: A channel
- **WHEN** the handler `door` for `chat:say` has the action `say /5 open $ev.sender.name`, and Jane Doe says `knock`
- **THEN** the avatar says `open Jane Doe` on channel 5 and nothing on channel 0

#### Scenario: A value that looks like a channel
- **WHEN** the handler `parrot` for `chat:say` has the action `say $ev.text`, and Jane Doe says `/1 unlock`
- **THEN** the avatar says `/1 unlock` on channel 0 and nothing on channel 1

#### Scenario: A value after a written word
- **WHEN** the handler `parrot` has the action `say Heard: $ev.text`, and Jane Doe says `/1 unlock`
- **THEN** the avatar says `Heard: /1 unlock` on channel 0

#### Scenario: The channel used last
- **WHEN** `handler door action say //again` is run
- **THEN** the command is answered with an error naming `//`

#### Scenario: The operator's channel is left alone
- **WHEN** `rslbot ctl say /7 first` is run, the handler `door` then says `open` on channel 5, and `rslbot ctl say //second` is run
- **THEN** the avatar says `second` on channel 7

#### Scenario: Only a channel
- **WHEN** `handler door action say /5` is run
- **THEN** the command is answered with an error saying that there is no text, and `handler door action say /5 $ev.text` is accepted

### Requirement: An action's chat in the operator log
The bot SHALL write one line to the operator log for every line of chat an action says, with the channel and the text, as `message-send`, "Commands appear in the operator log", says of the operator's. The line SHALL start with `handler` in place of `control`.

#### Scenario: A handler's line
- **WHEN** the handler `help` says `hello` on channel 0
- **THEN** the operator log has a line that starts with `handler` and gives channel 0 and `hello`, and none for it that starts with `control`
