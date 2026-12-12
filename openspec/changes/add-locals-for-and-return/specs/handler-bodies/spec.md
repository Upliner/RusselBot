# Spec Delta

## MODIFIED Requirements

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
