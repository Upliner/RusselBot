# Spec Delta

## MODIFIED Requirements

### Requirement: Record outgoing instant messages
The bot SHALL record every instant message it sends on command as a plain instant message (see `message-send`, "IM command") as an instant message of kind `im_out`, at the moment the message is handed to the simulator connection. The record's avatar name and display name SHALL be the recipient's, obtained and left empty under the same rules as the names of a received message; its object name and object UUID SHALL be empty; its text SHALL be the text sent. An `im_out` record SHALL be written to standard error and to the `log_im` file like any other recorded instant message, in order with the received ones. An instant message the bot refused to send SHALL NOT be recorded. Chat the bot sends on command SHALL NOT be recorded separately: it is recorded only when the simulator delivers it back as chat the avatar heard.

#### Scenario: IM sent on command
- **WHEN** `log_im` is set and the bot sends `Jane Doe` (display name `JD`) the instant message `are you there?` at 2026-11-18 17:04:23 UTC
- **THEN** the file gains the line `2026-11-18T17:04:23Z`, `im_out`, `Jane Doe`, `JD`, empty, empty, `are you there?`, separated by tabs

#### Scenario: Conversation order
- **WHEN** the bot sends an avatar an instant message and the avatar answers
- **THEN** the `log_im` file has the `im_out` row followed by the `im` row, both with that avatar's name

#### Scenario: Recipient given by UUID
- **WHEN** the bot sends an instant message to a UUID and the grid supplies no name for it within 5 seconds
- **THEN** an `im_out` row is still written, with empty avatar name and display name

#### Scenario: Refused command
- **WHEN** an `im` command fails because the recipient's name is unknown
- **THEN** no `im_out` row is written

#### Scenario: No IM log file
- **WHEN** `log_im` is not configured and the bot sends an instant message on command
- **THEN** standard error receives one line with the kind `im_out`, the recipient's name and the text

#### Scenario: Plain message of a handler
- **WHEN** a handler's action `im --type regular $ev.sender hello` sends Jane Doe `hello`
- **THEN** the message is recorded as kind `im_out`

### Requirement: Record autoreplies
The bot SHALL record every instant message it sends as an automatic response as an instant message of kind `im_auto`, at the moment the message is handed to the simulator connection: an autoreply (see `im-autoreply`), any other instant message an `im` command sends as an automatic response (see `message-send`, "IM command"), whether a handler's action or the operator gave the command, and the reply RLV viewers send to a blocked message (see `rlv-restrictions`, "Instant messages the avatar receives"). Its fields SHALL be filled as those of an `im_out` record (see "Record outgoing instant messages"), with the recipient's names and the text sent. An `im_auto` record SHALL be written to standard error and to the `log_im` file like any other recorded instant message, after the record of the message it answers. It SHALL NOT be sent to the XMPP owners. An autoreply the bot did not send SHALL NOT be recorded.

#### Scenario: Autoreply in the IM log
- **WHEN** `log_im` is set, autoreply is on with the text `back later`, and `Jane Doe` (display name `JD`) sends the avatar `hi` at 2026-11-20 10:00:00 UTC
- **THEN** the file gains the `im` row for `hi` followed by the line `2026-11-20T10:00:00Z`, `im_auto`, `Jane Doe`, `JD`, empty, empty, `back later`, separated by tabs

#### Scenario: Not sent to the owners
- **WHEN** the XMPP gateway is connected and the bot sends Jane Doe an autoreply
- **THEN** the owners receive Jane Doe's message and not the autoreply

#### Scenario: Autoreply not sent
- **WHEN** an autoreply to Jane Doe is not sent because a collar holds `sendim`
- **THEN** no `im_auto` row is written

#### Scenario: Automatic response by hand
- **WHEN** `rslbot ctl im --type autoresponse "Jane Doe" back in an hour` is run and the message goes out
- **THEN** the message is recorded as kind `im_auto`
