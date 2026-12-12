# ctl-shell Specification

## Purpose

Lets the operator run `rslbot ctl` with no command: at a terminal it is a prompt that checks each line before sending it and offers a wrong one again, and from standard input it reads a script the way the startup script is read, stopping at the first line that is wrong or refused.

## Requirements

### Requirement: The prompt
`rslbot ctl` with no command and a terminal as standard input SHALL ask for command lines one at a time with the prompt `rslbot> `, and with one `>` for each open block instead while a block is open (see "Blocks at the prompt"). The prompt and the errors SHALL go to standard error. `rslbot ctl` SHALL NOT read the config file.

#### Scenario: The first prompt
- **WHEN** `rslbot ctl` is run in a terminal
- **THEN** it shows the prompt `rslbot> ` and sends nothing to the bot

### Requirement: A line at the prompt
A line entered at the prompt SHALL be read as a line of the startup script is (see `startup-script`, "Script lines" and "Arguments of a command"), comments and `with` blocks among them (see `with-blocks`). A command SHALL be sent to the bot as `rslbot ctl` with the same arguments sends it, and its answer printed as that prints it: a success's text on standard output, an error on standard error. The prompt SHALL then come again, whatever the answer was.

#### Scenario: A command and its answer
- **WHEN** `status` is entered at the prompt while the bot runs
- **THEN** the text `rslbot ctl status` prints is printed, and the prompt `rslbot> ` comes again

#### Scenario: A command refused
- **WHEN** `sit ground` is entered while the bot is between logins
- **THEN** the bot's error is printed on standard error, and the prompt comes again

#### Scenario: A comment
- **WHEN** `say hello # to everyone` is entered
- **THEN** the avatar says `hello`

#### Scenario: Blank line
- **WHEN** an empty line or a line of blanks is entered
- **THEN** nothing is sent, and the prompt comes again

#### Scenario: No bot running
- **WHEN** `status` is entered and nothing listens on the socket address
- **THEN** an error naming the address is printed, and the prompt comes again

### Requirement: Each line at the prompt is checked
`rslbot ctl` SHALL check each line when it is entered: its quotes and braces, its command and the form of its arguments, its dots, and where `elif` and `else` stand. For a line whose first word is no command, `rslbot ctl` SHALL ask the bot whether it has a sub of that name, and send the line as a call when it has. A line that ends inside double quotes SHALL be wrong, since a line at the prompt is complete in itself. A wrong line SHALL print an error, send nothing, and be offered again for editing with the cursor where it was.

#### Scenario: An unknown command
- **WHEN** the bot has no sub `sya` and `sya hello` is entered
- **THEN** an error naming `sya` and `call` is printed, nothing is sent, and the prompt shows `sya hello` with the cursor at its end

#### Scenario: A sub's name
- **WHEN** the bot has the sub `wave` and `wave "Jane Doe"` is entered
- **THEN** the bot is sent `call wave "Jane Doe"`, and its answer is printed

#### Scenario: An open quote
- **WHEN** `say "hello` is entered
- **THEN** an error about the quote is printed and the line is offered again

#### Scenario: A sub at the prompt
- **WHEN** `sub wave who:Avatar`, `im $params.who hello` and `end sub` are entered
- **THEN** the prompts are `rslbot> `, `> ` and `> `, the bot has the sub `wave`, and the prompt `rslbot> ` comes again

#### Scenario: An if block at the prompt
- **WHEN** `if $globals.mode == quiet`, `say ready` and `end if` are entered
- **THEN** nothing is sent before `end if`, and then the block is sent as one command and its answer printed

### Requirement: Leaving the prompt
The line `exit` or `quit`, the line `end` while no block is open, each with nothing after it but a comment, and Ctrl-D at the prompt `rslbot> ` SHALL end `rslbot ctl` with status 0. None of them SHALL be sent to the bot. Ctrl-C SHALL empty the line being entered and SHALL NOT end `rslbot ctl`.

#### Scenario: Quit leaves the prompt
- **WHEN** `quit` is entered at the prompt
- **THEN** `rslbot ctl` exits with status 0, and the bot keeps running

#### Scenario: End leaves the prompt
- **WHEN** `end` is entered at the prompt `rslbot> `
- **THEN** `rslbot ctl` exits with status 0 and sends nothing

#### Scenario: End closes a block first
- **WHEN** `with handler greet` and then `end` are entered
- **THEN** the prompt is `rslbot> ` again, and a second `end` ends `rslbot ctl` with status 0

#### Scenario: Ctrl-D
- **WHEN** Ctrl-D is pressed at the prompt `rslbot> `
- **THEN** `rslbot ctl` exits with status 0

#### Scenario: Ctrl-C
- **WHEN** `say hel` is typed and Ctrl-C is pressed
- **THEN** nothing is sent, and the prompt `rslbot> ` comes again with an empty line

### Requirement: Blocks at the prompt
A line that opens a body block SHALL first check that the bot has the handler, and print the error when it does not. A line that opens a sub block or an if block SHALL open it with no such check. The body SHALL then be taken as `handler-bodies`, "Writing a body with rslbot ctl", says, and the line that closes the outer body block SHALL send the command and print its answer. A sub block and an if block SHALL be taken alike (see `subroutines`, "Writing a sub at each interface", and `if-blocks`, "Writing an if block at each interface"), the line that closes the outer one sending it. `cancel`, Ctrl-C and Ctrl-D in a block SHALL give it up and close every open block. `handler NAME action -` and `sub NAME PARAM... -` SHALL be refused as in a script.

#### Scenario: A body at the prompt
- **WHEN** the bot has a disabled handler `test`, and `handler test action`, `say hello` and `end` are entered
- **THEN** the prompts are `rslbot> `, `> ` and `> `, the action of `test` is `say hello`, the answer is printed, and the prompt `rslbot> ` comes again

#### Scenario: Given up
- **WHEN** `handler test action` and `say hello` are entered and Ctrl-D is pressed
- **THEN** nothing is sent, a text saying that nothing was set is printed, `rslbot ctl` keeps running, and the prompt is `rslbot> `

#### Scenario: The dash form
- **WHEN** `handler test action -` is entered
- **THEN** the line is refused with the text a script gives for it, and offered again

### Requirement: Earlier lines
The up and down arrow keys at the prompt SHALL bring back the lines entered before in the same run of `rslbot ctl`.

#### Scenario: Again
- **WHEN** `status` has been entered and the up arrow is pressed at the empty prompt
- **THEN** the line holds `status`

### Requirement: Help at the prompt
The line `help` SHALL print the list of commands that `rslbot ctl --help` prints, with no `rslbot ctl ` in front of them, and SHALL send nothing to the bot.

#### Scenario: Help
- **WHEN** `help` is entered at the prompt
- **THEN** the list of commands is printed, and the prompt comes again

### Requirement: A script from standard input
`rslbot ctl` with no command and standard input that is not a terminal SHALL read standard input as a startup script is read, with no prompt. It SHALL send each command as soon as it is complete and wait for its answer before it reads on, and print each answer as at the prompt. Blocks still open at the end of the input SHALL close there. At the end of the input it SHALL exit with status 0.

#### Scenario: A file of commands
- **WHEN** `setup.rsl` holds `with handler greet`, `. event im:avatar`, `. action im $ev.sender hello` and `. enable`, and `rslbot ctl < setup.rsl` is run
- **THEN** the bot gets the three `handler greet` commands in that order, and `rslbot ctl` exits with status 0

#### Scenario: A body that is not closed
- **WHEN** the input ends inside the body of `handler test action` with the line `say hi`
- **THEN** the command `handler test action` with the body `say hi` is sent, and the status is 0 when the bot takes it

### Requirement: A refused line stops the script
In a script from standard input, the first line that cannot be read as a command, and the first command the bot refuses, SHALL print its error on standard error with the line the command starts on, and `rslbot ctl` SHALL exit with status 1 and send nothing more. The lines `exit` and `quit` SHALL end the script there with status 0. A line `end` while no block is open SHALL be refused as in a startup script.

#### Scenario: Refused by the bot
- **WHEN** `printf 'say one\nsit chair\nsay two\n' | rslbot ctl` is run
- **THEN** the avatar says `one`, an error naming line 2 is printed, the avatar does not say `two`, and the status is 1

#### Scenario: A line that does not read
- **WHEN** the second line of the input is `say "two`
- **THEN** the first command is sent, an error naming line 2 and the quote is printed, and the status is 1

#### Scenario: A stray end in a script
- **WHEN** the input is `say one`, `end` and `say two`
- **THEN** the avatar says `one`, an error naming line 2 and saying that no block is open is printed, the avatar does not say `two`, and the status is 1

#### Scenario: Quit in a script
- **WHEN** the input is `say one`, `quit` and `say two`
- **THEN** the avatar says `one` and not `two`, the bot keeps running, and the status is 0

### Requirement: Sleep in rslbot ctl
At the prompt and in a script from standard input, `sleep DURATION` SHALL be carried out by `rslbot ctl` itself, as `command-timing` says of a `sleep`, and SHALL send nothing to the bot. At the prompt, Ctrl-C SHALL end a sleep early, and the prompt SHALL come again.

#### Scenario: Sleep between commands
- **WHEN** the input is `say one`, `sleep 5s` and `say two`
- **THEN** the avatar says `two` five seconds or more after `one`, and the bot was sent no `sleep`

#### Scenario: Not a duration
- **WHEN** `sleep soon` is entered at the prompt
- **THEN** an error with the form of a duration is printed, and the line is offered again
