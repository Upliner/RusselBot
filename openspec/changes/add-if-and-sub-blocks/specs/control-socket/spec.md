# Spec Delta

## MODIFIED Requirements

### Requirement: Control client subcommand
The bot SHALL provide a `ctl` subcommand that takes a command name and its arguments, sends them to the control socket and waits for the answer. Arguments after `ctl` SHALL be passed on as given, including arguments that start with `-`, `/`, `#` or `.`, but for `handler NAME action` with no further argument and `handler NAME action -`, whose body `rslbot ctl` asks for or reads from standard input as `handler-bodies` says, and for `sub NAME PARAM...` with no body and `sub NAME PARAM... -`, whose body it asks for or reads likewise (see `subroutines`, "Writing a sub at each interface"). On a success answer it SHALL print the answer's text, if any, on standard output and exit with status 0. On an error answer it SHALL print the text on standard error and exit with status 1. When it cannot connect or gets no answer within 90 seconds it SHALL print the address and the reason on standard error and exit with status 1; for `call`, a call of a sub by its name and an if block, which may sleep, it SHALL wait for the answer for as long as the bot keeps the connection. When no command name is given it SHALL take commands from standard input as `ctl-shell` says. The `ctl` subcommand SHALL NOT read the config file.

#### Scenario: Command accepted
- **WHEN** `rslbot ctl say hello` is run while the bot is connected to a region
- **THEN** it exits with status 0

#### Scenario: Command refused
- **WHEN** `rslbot ctl say hello` is run while the bot is between logins
- **THEN** it prints the bot's error on standard error and exits with status 1

#### Scenario: No bot running
- **WHEN** `rslbot ctl say hello` is run and nothing listens on the socket address
- **THEN** it prints an error naming the address and exits with status 1

#### Scenario: Message that looks like an option
- **WHEN** `rslbot ctl say -v is not an option here` is run
- **THEN** the avatar says `-v is not an option here`

#### Scenario: No command
- **WHEN** `rslbot ctl` is run without further arguments in a terminal
- **THEN** it shows the prompt `rslbot> ` as `ctl-shell` says

#### Scenario: Number sign as an argument
- **WHEN** `rslbot ctl say '#1' is here` is run
- **THEN** the avatar says `#1 is here`

#### Scenario: Usage
- **WHEN** `rslbot ctl --help` is run
- **THEN** it prints usage, with `shutdown` among the commands, and exits with status 0

#### Scenario: Command that takes a while
- **WHEN** `rslbot ctl tp 128 128 25 Home` is run and the teleport takes 40 seconds
- **THEN** the command waits and exits with status 0 when the avatar has arrived

#### Scenario: A body asked for
- **WHEN** `rslbot ctl handler test action` is run in a terminal and the bot has a handler `test`
- **THEN** it asks for the body as `handler-bodies` says before it sends anything

#### Scenario: A sub body asked for
- **WHEN** `rslbot ctl sub wave who:Avatar` is run in a terminal
- **THEN** it prints `write the sub body` and asks for the body before it sends anything

#### Scenario: A call that takes longer than 90 seconds
- **WHEN** the sub `slow` has the commands `sleep 2m` and `say done`, and `rslbot ctl call slow` is run
- **THEN** the command waits, and exits with status 0 once the avatar has said `done`
