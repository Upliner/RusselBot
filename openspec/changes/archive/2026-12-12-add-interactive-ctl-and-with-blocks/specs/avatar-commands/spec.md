# Spec Delta

## RENAMED Requirements

- FROM: `### Requirement: Quit command`
- TO: `### Requirement: Shutdown command`

## MODIFIED Requirements

### Requirement: Shutdown command
`shutdown` SHALL be answered with success and SHALL then stop the bot the way a termination signal does: no new actions, a clean logout if connected, exit status 0. `quit` SHALL NOT be a command: it SHALL be answered with an error that names `shutdown`, wherever a command is taken, and SHALL stop nothing.

#### Scenario: Shutdown while seated
- **WHEN** `rslbot ctl shutdown` is run while the avatar is seated
- **THEN** the command exits with status 0, the avatar goes offline on the grid, and the bot process exits with status 0 within 6 seconds

#### Scenario: Quit while seated
- **WHEN** `rslbot ctl quit` is run while the avatar is seated
- **THEN** it exits with status 1 and an error that names `shutdown`, the avatar stays seated, and the bot keeps running

#### Scenario: Quit in the startup script
- **WHEN** the startup script has the line `quit`
- **THEN** the bot rejects its config, naming the line and `shutdown`
