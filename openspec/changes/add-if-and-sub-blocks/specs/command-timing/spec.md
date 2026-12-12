# Spec Delta

## MODIFIED Requirements

### Requirement: Where sleep is taken
`sleep` SHALL be a command of the startup script (see `startup-script`), of the action of a handler (see `event-handlers`, "Sleep in an action"), of the body of a sub (see `subroutines`) and of a branch of an if block (see `if-blocks`), and of `rslbot ctl` at its prompt and in a script from standard input, where `rslbot ctl` carries it out itself (see `ctl-shell`), and of nothing else. A sleep in a sub or in an if block SHALL be carried out by the bot as part of the call or the block, through whichever interface that came. Sent on its own through the control socket, the web interface or the XMPP gateway, it SHALL be answered at once with an error that names the startup script and the action of a handler, and no time SHALL pass for it.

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

#### Scenario: In a sub called from the page
- **WHEN** the sub `slow` has the commands `sleep 5s` and `say done`, and the console line is `call slow`
- **THEN** the avatar says `done` five seconds later, and the answer of the call comes then
