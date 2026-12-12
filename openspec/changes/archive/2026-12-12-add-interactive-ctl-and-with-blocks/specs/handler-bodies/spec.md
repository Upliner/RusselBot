# Spec Delta

## MODIFIED Requirements

### Requirement: Closing a block
A line whose words are `end` SHALL close the innermost open block, a body block or a with block (see `with-blocks`). A line whose words are `end action` SHALL close the innermost open body block, and `end with` the innermost open with block, each together with every block opened inside it. A line that starts with `end` followed by other words SHALL be refused, with a text naming `end`, `end action` and `end with`. A line that closes a kind of block none of which is open SHALL be refused, with a text saying so, but at the prompt of `rslbot ctl`, where `end` with no block open leaves the prompt (see `ctl-shell`, "Leaving the prompt"). Blocks still open at the end of a script, of a body, or of standard input that is no terminal SHALL close there.

#### Scenario: Both ways of closing
- **WHEN** one block closes with `end` and another with `end action`
- **THEN** both are read alike

#### Scenario: Something else after end
- **WHEN** a block has the line `end handler`
- **THEN** the line is refused with a text naming `end`, `end action` and `end with`

#### Scenario: A comment after end
- **WHEN** a block closes with the line `end action # done`
- **THEN** it is read as `end action`

#### Scenario: End action closes the with blocks inside
- **WHEN** a body block in the startup script holds `with touch <uuid> --prim`, `with "Eyes buttons" --face` and `.. 7`, and the next line is `end action`
- **THEN** the body block and both with blocks close, and the line after `end action` is a command of the script

#### Scenario: End with closes a body inside it
- **WHEN** the startup script has `with handler sttc`, `. action`, `say hi` and `end with`, and then `. enable`
- **THEN** the action of `sttc` is `say hi`, and `. enable` is refused with a text saying that no with block is open

#### Scenario: End with nothing open
- **WHEN** the startup script has the line `end` outside any block
- **THEN** the bot rejects its config as `bot-config` says, naming the line and saying that no block is open

#### Scenario: A block that does not close
- **WHEN** the startup script ends inside a block opened on line 4
- **THEN** the block closes at the end of the script, and the command of line 4 is carried out with the lines after it as its body

#### Scenario: End action with no body open
- **WHEN** only a with block is open and the line `end action` follows
- **THEN** the line is refused with a text saying that no body block is open

### Requirement: The lines of a body
The lines of a body SHALL be read as the startup script reads its lines (see `startup-script`, "Script lines" and "Arguments of a command"). Blanks at the start of a line SHALL NOT count, so a body MAY be indented as the writer likes. Each line SHALL be one command of an action (see `event-handlers`, "Commands an action may use"). A line that is not SHALL be refused, with the reason the action would give.

#### Scenario: Indented lines
- **WHEN** a block holds the lines `    say one` and `\tsay two`
- **THEN** the action has the commands `say one` and `say two`

#### Scenario: A command that is not for an action
- **WHEN** a block holds the line `shutdown`
- **THEN** the line is refused with a text naming `shutdown` and the commands an action may use

#### Scenario: A comment after a line
- **WHEN** a block holds the line `say one # first`
- **THEN** the action has the command `say one`

### Requirement: Writing a body with rslbot ctl
`rslbot ctl handler NAME action` with no further argument SHALL check NAME and that the bot has a handler NAME, then print `write the handler body` and ask for the body one line at a time. The prompt SHALL be `> ` and SHALL have one `>` more for each block open inside the body, a with block among them, such as `>> `. The prompt, the text and the errors SHALL go to standard error.

#### Scenario: The first prompt
- **WHEN** the bot has a handler `test` and `rslbot ctl handler test action` is run in a terminal
- **THEN** it prints `write the handler body` and the prompt `> `

#### Scenario: Inside a nested block
- **WHEN** the line `handler timer1 action` has been entered
- **THEN** the next prompt is `>> `, and after the line `end action` it is `> ` again

#### Scenario: Inside a with block
- **WHEN** the line `with touch <uuid> --prim` has been entered
- **THEN** the next prompt is `>> `, and after the line `end with` it is `> ` again

#### Scenario: No such handler
- **WHEN** there is no handler `test` and `rslbot ctl handler test action` is run
- **THEN** it prints the error `handler test show` would give and exits with status 1 without asking for a body

### Requirement: Each line is checked as it is entered
`rslbot ctl` SHALL check each line of the body when it is entered: its quotes and braces, its dots (see `with-blocks`), its command and the form of its arguments, and whether an action may use it (see "The lines of a body"). A wrong line SHALL print an error and offer the same line again for editing, with the cursor where it was. A line that was taken SHALL NOT be offered again.

#### Scenario: An unknown command
- **WHEN** the line `sya hello` is entered
- **THEN** an error naming `sya` is printed, and the prompt shows `sya hello` with the cursor at its end

#### Scenario: Too many dots
- **WHEN** one with block is open in the body and the line `.. 7` is entered
- **THEN** an error saying that one with block is open is printed, and the line is offered again

#### Scenario: A line that ends inside quotes
- **WHEN** the line `say "hello` is entered
- **THEN** an error about the quote is printed and the line is offered again, since a line of a body written this way is complete in itself

### Requirement: A body from standard input that is no terminal
When the standard input of `rslbot ctl handler NAME action` is not a terminal, its lines SHALL be read and checked as in a terminal, but with no prompt. The first wrong line SHALL print its error with its line number, and `rslbot ctl` SHALL exit with status 1 and send nothing. An input that ends before the outer block is closed SHALL close every open block there and send the body.

#### Scenario: A wrong line from a pipe
- **WHEN** `printf 'say hi\nshutdown\nend\n' | rslbot ctl handler test action` is run
- **THEN** an error naming line 2 and `shutdown` is printed, nothing is sent, and the status is 1

#### Scenario: No end
- **WHEN** `printf 'say hi\n' | rslbot ctl handler test action` is run for the disabled handler `test`
- **THEN** the action of `test` is `say hi`, and the status is 0

### Requirement: The body read with rslbot ctl and -
`rslbot ctl handler NAME action -` SHALL read standard input to its end, as it is, and send `handler NAME action BODY` with it as BODY. The body SHALL be read as the one-argument form is read, with no `end` for the outer block. A body that is too long for a command SHALL be refused before anything is sent.

#### Scenario: From a file
- **WHEN** `handler.rsl` holds the body of the example in "Nested blocks" and `rslbot ctl handler test action - < handler.rsl` is run
- **THEN** the action of `test` is as in that example, and the status is 0

#### Scenario: A wrong line in the file
- **WHEN** the third line of `handler.rsl` is `shutdown`
- **THEN** the bot's error names line 3 of the action and `shutdown`, and the status is 1

### Requirement: A body in one field on the web console
The console line `handler NAME action -` SHALL turn the box into a field of several lines, under the strip. In it, Enter SHALL start a new line, and only the Send button SHALL send the field as BODY. An error SHALL be shown with the field and its text kept. Success SHALL turn the box back into a command line.

#### Scenario: Enter in the field
- **WHEN** the operator has sent `handler test action -` and presses Enter after `say hello`
- **THEN** nothing is sent, and the field has a new line

#### Scenario: Sent with the button
- **WHEN** the field holds `say hello` and `say again`, and the operator presses Send
- **THEN** the action of `test` has those two commands, and the box is a command line again

#### Scenario: An error in the field
- **WHEN** the field holds `shutdown` and the operator presses Send
- **THEN** the error naming `shutdown` is shown, and the field still holds `shutdown`

