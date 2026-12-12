# command-timing Specification

## Purpose

Defines the two words that say when a command starts and whether its answer is waited for: the `sleep` command, which lets time pass between the commands of the startup script or of a handler's action, and the `spawn` prefix, which has a command carried out without its answer being waited for.

## Requirements

### Requirement: Sleep command
`sleep DURATION` SHALL let DURATION pass and then be answered with success. DURATION SHALL be a whole number with a unit for each of `d`, `h`, `m` and `s` that is needed, in that order and without spaces, or `0`, and at most 365 days. A `sleep` with no duration, with more than one argument or with a duration that does not read SHALL be refused with an error that gives the form.

#### Scenario: Time passes
- **WHEN** the rest of the startup script is `say one`, `sleep 5s` and `say two`
- **THEN** the avatar says `one`, and says `two` five seconds or more after it

#### Scenario: A sleep of no time
- **WHEN** the rest of the startup script is `sleep 0` and `say hello`
- **THEN** the avatar says `hello` as it would without the `sleep`

#### Scenario: Not a duration
- **WHEN** the startup script has the line `sleep soon`
- **THEN** the bot rejects its config, naming the line and the form of a duration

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

### Requirement: Spawn prefix
`spawn COMMAND...` SHALL be taken wherever a command is: by the control socket, the startup script, the web interface, the control contact of the XMPP gateway, and in the action of a handler (see `event-handlers`, "Spawn in an action"). COMMAND SHALL be a command that interface takes, in its form, and SHALL be carried out as it would be without `spawn`: as the same sender's, through the same interface, held to the same RLV restrictions, and with the same effects.

#### Scenario: Carried out as itself
- **WHEN** `rslbot ctl spawn tp 128 128 25 Home` is run while the bot holds a seat in `Target`
- **THEN** the avatar is teleported to `Home`, and `status` prints `mode: manual`

#### Scenario: The exempt command
- **WHEN** `rlv mode override` is in force, a collar holds `tploc`, and `rslbot ctl spawn tp 128 128 25 Home` is run
- **THEN** the avatar is teleported, and the override is used up

#### Scenario: The interface it came through
- **WHEN** `payments.perms` is `["xmpp"]` and `rslbot ctl spawn pay 10 avatar "Jane Doe"` is run
- **THEN** the command is refused as `rslbot ctl pay 10 avatar "Jane Doe"` is, and nothing is paid

### Requirement: What spawn does not take
`spawn` with no command behind it, `spawn spawn` and `spawn sleep` SHALL be refused with an error. A COMMAND that is unknown or not in its form SHALL be refused with the error it gets without `spawn`. Nothing of a refused line SHALL be carried out.

#### Scenario: Nothing to spawn
- **WHEN** `rslbot ctl spawn` is run
- **THEN** the command exits with status 1 with a text saying that `spawn` stands in front of a command

#### Scenario: A sleep
- **WHEN** the startup script has the line `spawn sleep 5s`
- **THEN** the bot rejects its config, naming the line and saying that a `sleep` is not spawned

#### Scenario: Not in its form
- **WHEN** `rslbot ctl spawn tp 128` is run
- **THEN** the command exits with status 1 with the error `rslbot ctl tp 128` gets, and nothing is sent to the grid

### Requirement: Answer of a spawned command
A spawned command that is answered as soon as it is carried out, because it waits for nothing from the grid, SHALL be answered with that answer, success or error. Any other SHALL be answered at once with success and the text `spawned`, and SHALL then go on as it does when its answer is waited for.

#### Scenario: A teleport
- **WHEN** `rslbot ctl spawn tp 128 128 25 Home` is run and the teleport takes 40 seconds
- **THEN** the command prints `spawned` and exits with status 0 at once, and the avatar arrives in `Home` 40 seconds later

#### Scenario: A command that waits for nothing
- **WHEN** `rslbot ctl spawn say hello` is run
- **THEN** the avatar says `hello`, and the command exits as `rslbot ctl say hello` does

#### Scenario: Refused at once
- **WHEN** `rslbot ctl spawn sit ground` is run while the bot is between logins
- **THEN** the command prints the error `rslbot ctl sit ground` gets and exits with status 1

#### Scenario: A name the bot knows
- **WHEN** `rslbot ctl im "Jane Doe" hi` has been answered and `rslbot ctl spawn im "Jane Doe" again` is run
- **THEN** the answer names Jane Doe as the answer of `im` does

#### Scenario: A name the grid is asked for
- **WHEN** `rslbot ctl spawn im "John Roe" hi` is run and the bot has not learned who John Roe is
- **THEN** the command prints `spawned`, and John Roe receives `hi` once the grid has answered the lookup

#### Scenario: A command that needs no grid
- **WHEN** `rslbot ctl spawn handler list` is run
- **THEN** the answer is the one `rslbot ctl handler list` gives

### Requirement: What becomes of a spawned command
Whoever sent a command that was answered with `spawned` SHALL get no further answer. The command SHALL end as it does otherwise: carried out, refused, or ended by a lost session or by its time limit. When it is refused after its answer, the operator log SHALL have the line it has for that refusal of the command without `spawn`. Such a command SHALL NOT count among the commands of an interface that wait for their answers.

#### Scenario: Refused later
- **WHEN** `rslbot ctl spawn tp 128 128 25 Nowhere` is run and the grid then reports that the teleport failed
- **THEN** the command has printed `spawned` and exited with status 0, and the operator log has the line of the refused `tp` with the grid's reason

#### Scenario: No second message
- **WHEN** an owner sends `spawn tp 128 128 25 Home` to the control contact and the avatar arrives
- **THEN** the owner has received `spawned`, and receives nothing when the teleport ends

#### Scenario: Not among the waiting
- **WHEN** 15 commands of the web interface wait for their answers and the page sends `spawn tp 128 128 25 Home` and then `say hi`
- **THEN** both are carried out, and neither is answered with the error saying that the bot is busy

#### Scenario: Session lost
- **WHEN** a spawned `tp` is under way and the avatar is kicked
- **THEN** the operator log has the line a `tp` that was waited for gets when the session is lost

#### Scenario: The avatar on its way
- **WHEN** `rslbot ctl spawn tp 128 128 25 Home` is run, and `rslbot ctl say hello` right after it
- **THEN** the `say` is refused as it is between logins: the avatar talks again once it has arrived
