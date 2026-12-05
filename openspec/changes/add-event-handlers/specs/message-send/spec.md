# Spec Delta

## MODIFIED Requirements

### Requirement: IM command
The `im` command SHALL take an avatar and a message and send the message to that avatar as an instant message from the bot's avatar. The avatar SHALL be the first argument after `im`, or, when `im` is followed by `--type` and a TYPE, the first argument after those two; several arguments after it SHALL be joined with single spaces into one message. TYPE SHALL be `regular`, for a plain instant message; `autoresponse`, for an automatic response, sent as `im-autoreply`, "How an autoreply is sent", gives; or `default`, which an `im` without `--type` is too: `autoresponse` for a command of a handler's action (see `event-handlers`) and `regular` for every other. `--type` anywhere else SHALL be part of the message. The bot SHALL answer with success, naming the avatar the message went to, once the message has been handed to the simulator connection; success does not mean the recipient was online or has read it. It SHALL answer with an error and send nothing when the avatar is not connected to a region, when the message is empty or longer than 1023 bytes of UTF-8, when the recipient cannot be resolved, or when `--type` is followed by something that is none of the three types.

#### Scenario: Message to an online avatar
- **WHEN** `rslbot ctl im "Jane Doe" are you there?` is run while Jane Doe is online
- **THEN** Jane Doe receives the instant message `are you there?` from the bot's avatar and the command exits with status 0

#### Scenario: Reply lands in the same conversation
- **WHEN** Jane Doe answers the bot's instant message
- **THEN** the bot receives her answer as an instant message like any other

#### Scenario: Not connected
- **WHEN** `im` arrives while the bot has no simulator connection
- **THEN** the bot answers with an error and does not send the message later

#### Scenario: Automatic response by hand
- **WHEN** `rslbot ctl im --type autoresponse "Jane Doe" back in an hour` is run
- **THEN** Jane Doe's viewer shows `back in an hour` in her conversation with the avatar, marked as an automatic response

#### Scenario: Plain message from a handler
- **WHEN** a handler's action is `im --type regular $ev.sender hello` and the handler fires
- **THEN** the recipient receives `hello` as a plain instant message

#### Scenario: Default in a handler
- **WHEN** a handler's action is `im $ev.sender hello` and the handler fires
- **THEN** the recipient receives `hello` as an automatic response

#### Scenario: Unknown type
- **WHEN** `rslbot ctl im --type urgent "Jane Doe" hello` is run
- **THEN** the command exits with status 1 with a text that names the three types, and nothing is sent

#### Scenario: Option inside the message
- **WHEN** `rslbot ctl im "Jane Doe" use --type regular here` is run
- **THEN** Jane Doe receives `use --type regular here` as a plain instant message
