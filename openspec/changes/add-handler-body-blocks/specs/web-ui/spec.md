# Spec Delta

## MODIFIED Requirements

### Requirement: Console tab
The Console tab SHALL have a box for a command line and, above it, what was sent and answered since the page was loaded: each line the operator sent, followed by the answer's text, `ok` for an answer without a text, or `error: ` and the error's text, in a fixed-width font with line ends and tab characters kept. Sending, with a button or the Enter key, SHALL send the line as a console line (see `web-server`, "Console lines"), or, while a body is written, as a line of the body. In the field of several lines that `handler NAME action -` brings, only the button SHALL send, and Enter SHALL start a new line (see `handler-bodies`). The page SHALL send an empty line nowhere.

#### Scenario: Status
- **WHEN** the operator sends `status`
- **THEN** the tab shows `status` and under it the lines `rslbot ctl status` prints

#### Scenario: A listing
- **WHEN** the operator sends `scan 10`
- **THEN** the fields of each line stand in columns as their tab characters put them

#### Scenario: Command refused
- **WHEN** the operator sends `sit ground` while the bot is between logins
- **THEN** the tab shows `error: ` and the bot's reason

#### Scenario: Help
- **WHEN** the operator sends `help`
- **THEN** the tab shows the list of commands

#### Scenario: Empty line
- **WHEN** the operator presses Enter in a box holding three spaces
- **THEN** nothing is sent

#### Scenario: A body line
- **WHEN** the operator has sent `handler test action` and sends `say hello`
- **THEN** the tab shows `say hello` after its prompt under `handler test action`, and no answer of its own

#### Scenario: Enter in the field of a body
- **WHEN** the operator has sent `handler test action -` and presses Enter in the field
- **THEN** nothing is sent
