# handler-bodies Specification

## Purpose

Lets the operator write the action of a handler as a block of lines, which opens with `handler NAME action` and closes with `end`, with no quotes to escape, and lets each way of sending commands take such a block: the startup script, `rslbot ctl` interactively or from standard input, the web console and the XMPP control contact.

## Requirements

### Requirement: A block
A line whose words are exactly `handler NAME action` SHALL open a block for the handler NAME. The lines after it, up to the line that closes it, SHALL be the body of the block, and the block SHALL be the command `handler NAME action BODY` with BODY as its one argument (see `event-handlers`, "Action"). A block SHALL be one command wherever it stands, and SHALL count for the line it opens on.

#### Scenario: A block in the startup script
- **WHEN** the startup script has the lines `handler greet action`, `try im $ev.sender hello`, `im $ev.sender $params.message` and `end`
- **THEN** the action of `greet` has two commands, the first marked with `try`, as with the same two lines in double quotes after `handler greet action`

#### Scenario: Quotes inside a block
- **WHEN** a block holds the line `say "she said \"hi\""` and the line `say it's "fine"`
- **THEN** the action has the two commands as written, and no quote had to be put around the body

### Requirement: Closing a block
A line whose words are `end` SHALL close the innermost open block, a body block, a with block (see `with-blocks`), an if block (see `if-blocks`), a for block (see `for-blocks`) or a sub block (see `subroutines`). A line whose words are `end action` SHALL close the innermost open body block, `end with` the innermost open with block, `end if` the innermost open if block, `end for` the innermost open for block and `end sub` the innermost open sub block, each together with every block opened inside it. A line that starts with `end` followed by other words SHALL be refused, with a text naming `end`, `end action`, `end with`, `end if`, `end for` and `end sub`. A line that closes a kind of block none of which is open SHALL be refused, with a text saying so, but at the prompt of `rslbot ctl`, where `end` with no block open leaves the prompt (see `ctl-shell`, "Leaving the prompt"). Blocks still open at the end of a script, of a body, or of standard input that is no terminal SHALL close there.

#### Scenario: Both ways of closing
- **WHEN** one block closes with `end` and another with `end action`
- **THEN** both are read alike

#### Scenario: Something else after end
- **WHEN** a block has the line `end handler`
- **THEN** the line is refused with a text naming `end`, `end action`, `end with`, `end if`, `end for` and `end sub`

#### Scenario: End action closes an if block inside it
- **WHEN** a body block holds `if $ev.text == one` and `say 1`, and the next line is `end action`
- **THEN** the if block and the body block close

#### Scenario: End action closes a for block inside it
- **WHEN** a body block holds `for av in $friends` and `im $locals.av hi`, and the next line is `end action`
- **THEN** the for block and the body block close

#### Scenario: End if with no if block open
- **WHEN** only a body block is open and the line `end if` follows
- **THEN** the line is refused with a text saying that no if block is open

#### Scenario: End for with no for block open
- **WHEN** only a body block is open and the line `end for` follows
- **THEN** the line is refused with a text saying that no for block is open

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

### Requirement: Nested blocks
Inside a body, a line whose words are exactly `handler OTHER action`, or `try` followed by those words, SHALL open a nested block. Its lines SHALL be the body of OTHER and not commands of the body around it. In it, `this` SHALL name OTHER and `parent` the handler OTHER depends on. `spawn` in front of such a line SHALL be refused. Blocks SHALL nest to any depth within the size of a command.

#### Scenario: A handler that sets up a timer
- **WHEN** the body of `test` holds `say "starting timer"`, `handler timer1 event timer`, `handler timer1 rate pace 1m`, the block `handler timer1 action` with the lines `say "tick tock"`, `sleep 1s` and `say "tock tick"` closed by `end action`, and then `handler timer1 enable`
- **THEN** the action of `test` has five commands, the fourth of which sets the action of `timer1` to its three lines

#### Scenario: This in a nested block
- **WHEN** a nested block for `timer1` inside the body of `test` holds `handler this disable`
- **THEN** that command disables `timer1`, not `test`

#### Scenario: A spawned block
- **WHEN** a body holds the line `spawn handler timer1 action`
- **THEN** the line is refused with a text saying that a block is not spawned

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

### Requirement: The body from a file or a message
`handler NAME action -` SHALL be the form that takes the whole body at once: from standard input with `rslbot ctl`, from a multi-line field on the web console, or from the next message over XMPP. It SHALL be taken only as a command of its own in those places. In the startup script and inside a body it SHALL be refused, with a text saying where the form is taken.

#### Scenario: Refused in the script
- **WHEN** the startup script has the line `handler greet action -`
- **THEN** the bot rejects its config, naming the line and saying that the body follows the opening line in a script

#### Scenario: Refused inside a body
- **WHEN** a body holds the line `handler timer1 action -`
- **THEN** the line is refused with the same text

### Requirement: The forms of a body on the control socket
A control socket line of `handler NAME action` with no further argument, or with the one argument `-`, SHALL be answered with an error saying that `rslbot ctl` asks for the body, or reads it from standard input with `-`. Nothing SHALL be changed.

#### Scenario: A client that sends the form
- **WHEN** a client sends the line `handler` `greet` `action` `-` separated by tabs
- **THEN** the bot answers with an error naming `rslbot ctl handler greet action -`, and the action of `greet` is unchanged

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
`rslbot ctl` SHALL check each line of the body when it is entered: its quotes and braces, its dots (see `with-blocks`), its command and the form of its arguments, whether an action may use it (see "The lines of a body"), where `elif` and `else` stand (see `if-blocks`), and the form of a `for` line (see `for-blocks`), a `local` line (see `local-variables`) and `return` (see `return-command`). For a line whose first word is no command, `rslbot ctl` SHALL ask the bot whether it has a sub of that name, and take the line as a call when it has (see `subroutines`, "Calling a sub"). A wrong line SHALL print an error and offer the same line again for editing, with the cursor where it was. A line that was taken SHALL NOT be offered again.

#### Scenario: An unknown command
- **WHEN** the bot has no sub `sya` and the line `sya hello` is entered
- **THEN** an error naming `sya` and `call` is printed, and the prompt shows `sya hello` with the cursor at its end

#### Scenario: A sub's name
- **WHEN** the bot has the sub `wave` and the line `wave $ev.sender` is entered
- **THEN** the line is taken as `call wave $ev.sender`

#### Scenario: Call of a sub that is not there yet
- **WHEN** the bot has no sub `wave` and the line `call wave $ev.sender` is entered
- **THEN** the line is taken, and the bot checks the call when the handler is enabled

#### Scenario: Else in the wrong place
- **WHEN** no if block is open in the body and the line `else` is entered
- **THEN** an error saying that `else` stands in an if block is printed, and the line is offered again

#### Scenario: Too many dots
- **WHEN** one with block is open in the body and the line `.. 7` is entered
- **THEN** an error saying that one with block is open is printed, and the line is offered again

#### Scenario: A line that ends inside quotes
- **WHEN** the line `say "hello` is entered
- **THEN** an error about the quote is printed and the line is offered again, since a line of a body written this way is complete in itself

#### Scenario: A for line without in
- **WHEN** the line `for av $friends` is entered
- **THEN** an error naming `for NAME in VALUE` is printed, and the line is offered again

### Requirement: The end of a body written with rslbot ctl
The line that closes the outer block SHALL send `handler NAME action BODY` to the bot, BODY being the lines taken, as they were written. `rslbot ctl` SHALL then print the answer and exit as it does for any command (see `control-socket`, "Control client subcommand").

#### Scenario: The body set
- **WHEN** the lines `say hello` and `end` are entered for the disabled handler `test`
- **THEN** the action of `test` is `say hello`, the answer is printed on standard output, and the status is 0

#### Scenario: The bot refuses the body
- **WHEN** the body of the enabled handler `test` is closed with `end`
- **THEN** the error naming `handler test disable` is printed on standard error, and the status is 1

### Requirement: Giving up a body in the terminal
The line `cancel`, Ctrl-C and Ctrl-D SHALL give up a body that is still being written in `rslbot ctl`. Nothing SHALL be sent to the bot. `rslbot ctl` SHALL print that nothing was set and exit with status 1.

#### Scenario: Ctrl-D
- **WHEN** Ctrl-D is pressed at the prompt `>> `
- **THEN** nothing is sent, the action of the handler is as it was, and the status is 1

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

### Requirement: Writing a body on the web console
A console line `handler NAME action` SHALL, when NAME names a handler, put a strip above the command box with that line in a smaller font, and the box SHALL take body lines one at a time. A prompt beside the box SHALL show `>`, with one `>` more for each nested block that is open. A line NAME does not name SHALL be answered with the error `handler NAME show` gives, with no strip.

#### Scenario: The strip
- **WHEN** the operator sends `handler test action` on the Console tab and the bot has a handler `test`
- **THEN** a strip with `handler test action` in a smaller font stands above the box, and the prompt `>` stands beside it

#### Scenario: A nested block on the page
- **WHEN** the operator then sends `handler timer1 action`
- **THEN** the prompt is `>>` until the operator sends `end`

### Requirement: Each line on the web console is checked
The bot SHALL check each body line sent from the page as "Each line is checked as it is entered" says. A line that was taken SHALL appear in the console output under the opening line, after its prompt, and the box SHALL be emptied. A wrong line SHALL show its error and the box SHALL keep its text.

#### Scenario: A wrong line
- **WHEN** the operator sends `sya hello` as a body line
- **THEN** an error naming `sya` is shown, and the box still holds `sya hello`

### Requirement: The end of a body on the web console
The line that closes the outer block SHALL carry out `handler NAME action BODY` as a command of the page. Its answer SHALL be shown under the opening line, and the strip SHALL go away whatever the answer.

#### Scenario: Set from the page
- **WHEN** the operator sends `say hello` and `end` after `handler test action`
- **THEN** the action of `test` is `say hello`, the answer is shown, and the box takes commands again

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

### Requirement: Giving up a body on the web console
The strip SHALL have a control that gives up the body, and so SHALL the body line `cancel`. Nothing SHALL be set, the console output SHALL say that the body was given up, and the box SHALL take commands again.

#### Scenario: Given up
- **WHEN** the operator has sent `handler test action` and `say hello` and then presses the strip's cancel control
- **THEN** the action of `test` is as it was, and the box takes commands again

### Requirement: Writing a body over XMPP
A message `handler NAME action` from an owner to the control contact SHALL, when NAME names a handler, be answered with `write the handler body` and the prompt `>` on its own line. The owner's next messages to the control contact SHALL then be body lines, checked as "Each line is checked as it is entered" says. Each SHALL be answered with the prompt for the next line, `>` with one more `>` for each open nested block, or with `error: ` and the reason followed by that prompt.

#### Scenario: Lines over XMPP
- **WHEN** an owner sends `handler test action`, `say hello` and `handler timer1 action`
- **THEN** the answers are `write the handler body` with `>`, then `>`, then `>>`

#### Scenario: A wrong line over XMPP
- **WHEN** the owner then sends `sya hi`
- **THEN** the answer is `error: ` with a reason naming `sya`, and `>>` on the next line

### Requirement: A message of several lines while a body is written
A message of several lines while a body is written over XMPP SHALL be read as its lines entered one after another. The first wrong line SHALL be answered with its error and prompt, and the lines after it SHALL be dropped.

#### Scenario: A pasted body
- **WHEN** the owner sends one message with the lines `say one`, `say two` and `end` after `handler test action`
- **THEN** the action of `test` has the two commands, and the owner receives the answer of the command

### Requirement: The end of a body over XMPP
The line that closes the outer block SHALL carry out `handler NAME action BODY` as a command of the interface `xmpp`, and SHALL be answered with its answer as the control contact answers a command. The owner's messages SHALL then be commands again.

#### Scenario: Closed over XMPP
- **WHEN** the owner sends `end` to close the outer block
- **THEN** the owner receives the command's answer, and the next message `status` is carried out as a command

### Requirement: A body in one message over XMPP
A message `handler NAME action -` from an owner to the control contact SHALL be answered with a text asking for the body in the next message. The owner's next message to the control contact SHALL be BODY, whatever it holds, and SHALL be answered with the command's answer. The owner's messages SHALL then be commands again.

#### Scenario: The next message
- **WHEN** an owner sends `handler test action -` and then a message of the lines `say "one"` and `say "two"`
- **THEN** the action of `test` has those two commands, and the owner receives the answer

### Requirement: Bodies of several owners over XMPP
Each owner SHALL write a body of their own. A body that one owner writes SHALL NOT change how the messages of another owner, or the messages to other contacts, are read. The message `cancel` SHALL give up the owner's body and be answered with a text saying that nothing was set. A body with no message from its owner for 10 minutes SHALL be given up, and the owner told so.

#### Scenario: Another owner's command
- **WHEN** one owner writes a body and another owner sends `status` to the control contact
- **THEN** the other owner receives the status

#### Scenario: Forgotten
- **WHEN** an owner sends `handler test action` and nothing more for 10 minutes
- **THEN** the owner receives a message saying that the body was given up and nothing was set, and the owner's next message is a command

### Requirement: A body with blocks shown
`handler NAME show` SHALL give a nested block as its opening line, its lines indented two blanks further, and `end action`, an if block as `if-blocks` says ("An if block shown"), and a for block as `for-blocks` says ("A for block shown"). Blocks inside blocks SHALL be indented two blanks further for each. The answer to `handler NAME action` SHALL give the same lines, unindented and joined with `; `.

#### Scenario: Shown
- **WHEN** `test` has the action of the example in "Nested blocks" and `handler test show` is run
- **THEN** the action is given as `handler timer1 action`, the three lines under it two blanks further in, and `end action`, between `handler timer1 rate pace 1m` and `handler timer1 enable`

#### Scenario: An if block in a nested block
- **WHEN** the body of `test` holds the block `handler timer1 action` with the lines `if $globals.ticks > 3`, `handler this disable` and `end if`, closed by `end action`
- **THEN** `handler test show` gives `handler timer1 action`, `  if $globals.ticks > 3`, `    handler this disable`, `  end if` and `end action`

#### Scenario: On one line
- **WHEN** `handler greet action` is run with one argument of the lines `if $ev.text == hello`, `say hi`, `else` and `say what`
- **THEN** the answer gives the action as `if $ev.text == hello; say hi; else; say what; end if`

#### Scenario: A for block in an if block
- **WHEN** the action of `greet` holds `if $ev.text == all`, `for av in $friends`, `im $locals.av hi`, `end for` and `end if`, and `handler greet show` is run
- **THEN** the action is shown as `if $ev.text == all`, `  for av in $friends`, `    im $locals.av hi`, `  end for` and `end if`
