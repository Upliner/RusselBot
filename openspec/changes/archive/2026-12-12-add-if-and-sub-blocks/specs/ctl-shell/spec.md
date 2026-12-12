# Spec Delta

## MODIFIED Requirements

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
