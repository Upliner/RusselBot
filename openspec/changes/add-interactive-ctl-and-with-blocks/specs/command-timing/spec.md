# Spec Delta

## MODIFIED Requirements

### Requirement: Where sleep is taken
`sleep` SHALL be a command of the startup script (see `startup-script`), of the action of a handler (see `event-handlers`, "Sleep in an action"), and of `rslbot ctl` at its prompt and in a script from standard input, where `rslbot ctl` carries it out itself (see `ctl-shell`), and of nothing else. Sent through the control socket, the web interface or the XMPP gateway, it SHALL be answered at once with an error that names the startup script and the action of a handler, and no time SHALL pass for it.

#### Scenario: From the control socket
- **WHEN** `rslbot ctl sleep 5s` is run
- **THEN** the command exits at once with status 1 and a text that names the startup script and the action of a handler

#### Scenario: At the prompt of rslbot ctl
- **WHEN** `sleep 5s` is entered at the prompt of `rslbot ctl` and then `say hi`
- **THEN** the prompt comes again five seconds later, the bot was sent no `sleep`, and the avatar says `hi` when that line is entered

#### Scenario: Through XMPP
- **WHEN** an owner sends `sleep 5s` to the control contact
- **THEN** the owner receives `error: ` followed by the same text, at once

#### Scenario: From the console of the page
- **WHEN** the console line is `sleep 5s`
- **THEN** the answer is that error, and the next console line is carried out without delay

### Requirement: A sleep needs no grid
A `sleep` SHALL be carried out whether or not the avatar is in a region, and a session that is lost or begins meanwhile SHALL neither end nor lengthen it. No RLV restriction SHALL refuse it; it SHALL NOT be the command that `rlv mode override` exempts and SHALL leave the override in place. It SHALL NOT change the placement mode. A `sleep` SHALL end when the bot stops.

#### Scenario: Session lost meanwhile
- **WHEN** the rest of the startup script is `sleep 30s` and `say back`, and the avatar is kicked ten seconds into the sleep and the bot is in a region again ten seconds later
- **THEN** the avatar says `back` thirty seconds after the sleep began

#### Scenario: Override kept
- **WHEN** `rlv mode override` is in force and a `sleep` of the startup script is carried out
- **THEN** the override is still in force for the next command

#### Scenario: Mode kept
- **WHEN** the bot holds a seat and an action's `sleep 5s` is carried out
- **THEN** `status` still prints `mode: holding`

#### Scenario: Stopping
- **WHEN** `rslbot ctl shutdown` is run while the startup script is in a `sleep 10m`
- **THEN** the bot logs out and exits without waiting for the sleep to end

