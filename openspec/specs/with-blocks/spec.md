# with-blocks Specification

## Purpose

Lets the operator open a `with` block whose words a line can repeat with leading dots, so that many commands sharing their first words are written once, wherever commands are read: the startup script, handler bodies, `rslbot ctl`, the web console and the XMPP control contact.

## Requirements

### Requirement: Opening a with block
A line whose first word is `with`, followed by one word or more, SHALL open a with block that holds those words as they are read (see `startup-script`, "Arguments of a command"). The line SHALL carry out nothing. The line `with` alone SHALL be refused, with a text saying that `with` takes the words later lines repeat. `try` or `spawn` in front of `with` SHALL be refused.

#### Scenario: Nothing carried out
- **WHEN** the startup script has the line `with handler greet`
- **THEN** no command is carried out for that line

#### Scenario: With alone
- **WHEN** a line is `with`
- **THEN** it is refused with a text naming `with` and the words it takes

#### Scenario: Words in quotes
- **WHEN** a with block opens with `with touch 1b85a31d-7074-3b45-93c4-791145313286 --prim "Eyes buttons" --face`
- **THEN** it holds five words, the fourth of which is `Eyes buttons`

### Requirement: Dots stand for the words of with blocks
A line whose first word is made of dots only SHALL be a command. For N dots, the command SHALL be the words of the N outermost open with blocks, outermost first, followed by the words after the dots. A line whose first word has more dots than with blocks are open SHALL be refused, with a text saying how many with blocks are open. A word that has dots and other characters, such as `..7`, SHALL NOT be dots.

#### Scenario: Two levels
- **WHEN** `with handler` and then `with imding` are open and the line `.. event im` follows
- **THEN** the command is `handler imding event im`

#### Scenario: The outer level alone
- **WHEN** `with touch 1b85a31d-7074-3b45-93c4-791145313286 --prim` and then `with "Eyes buttons" --face` are open and the line `. staticposeF --face 4` follows
- **THEN** the command is `touch 1b85a31d-7074-3b45-93c4-791145313286 --prim staticposeF --face 4`

#### Scenario: Both levels
- **WHEN** the same two with blocks are open and the line `.. 7` follows
- **THEN** the command is `touch 1b85a31d-7074-3b45-93c4-791145313286 --prim "Eyes buttons" --face 7`, which touches face 7 of the prim `Eyes buttons`

#### Scenario: Dots alone
- **WHEN** `with handler greet enable` is open and the line `.` follows
- **THEN** the command is `handler greet enable`

#### Scenario: Too many dots
- **WHEN** one with block is open and the line `.. enable` follows
- **THEN** the line is refused with a text saying that one with block is open

#### Scenario: Dots with no with block
- **WHEN** no with block is open and the line `. enable` follows
- **THEN** the line is refused with a text saying that no with block is open

### Requirement: Nested with blocks
A with block opened inside another SHALL hold its own words after the words of the blocks around it, so that its level adds to theirs. With blocks SHALL nest to any depth.

#### Scenario: Three levels
- **WHEN** `with handler`, `with sttc` and `with param` are open and the line `... count type int` follows
- **THEN** the command is `handler sttc param count type int`

### Requirement: Other lines in a with block
A line inside a with block whose first word is not made of dots SHALL be read and carried out as it would be outside any with block.

#### Scenario: A sleep between touches
- **WHEN** a with block for `touch <uuid> --prim` is open and the lines `. BTN_Free`, `sleep 1s` and `. BTN_Free` follow in a handler body
- **THEN** the action touches `BTN_Free`, sleeps one second, and touches it again

### Requirement: The command a dotted line stands for
The command a dotted line stands for SHALL be read, checked and carried out as the same command written out in full would be: it opens a body block when it is `handler NAME action`, and is a setting command where that one would be. `try` or `spawn` in front of the dots SHALL stand in front of the command. The command SHALL count for the line the dots are on, and SHALL be refused when it is longer than a command may be.

#### Scenario: A body opened with dots
- **WHEN** `with handler` and `with sttc` are open and the line `.. action` follows, then `say hi` and `end action`
- **THEN** the action of `sttc` is set to `say hi`

#### Scenario: An action on one line
- **WHEN** `with handler` and `with imding` are open and the line `.. action ding bell.ogg local web` follows
- **THEN** the action of `imding` is set to `ding bell.ogg local web`

#### Scenario: Try in front
- **WHEN** a handler body has `with touch <uuid> --prim` open and the line `try . BTN_Free` follows
- **THEN** the action has the command `touch <uuid> --prim BTN_Free`, marked with `try`

#### Scenario: A wrong command
- **WHEN** `with sya` is open on line 1 of the startup script and line 2 is `. hello`
- **THEN** the bot rejects its config, naming line 2 and the unknown command `sya`

### Requirement: A handler body is a scope of its own
The with blocks open around a body block or a sub block SHALL NOT count inside the body. Dots in the body SHALL count only the with blocks opened in that body, and the with blocks of the body SHALL close at its end, whichever way it ends. After the body, the with blocks around it SHALL be open as they were. The body of a sub (see `subroutines`) SHALL be a body in this sense.

#### Scenario: Dots inside a body
- **WHEN** `with handler` and `with sttc` are open, `.. action` opens the body of `sttc`, and the body has `with touch <uuid> --prim` and the line `. BTN_Free`
- **THEN** the action has the command `touch <uuid> --prim BTN_Free`, and not one that starts with `handler`

#### Scenario: Dots inside a sub
- **WHEN** `with handler` is open in the startup script, a sub block opens, and its first line is `. list`
- **THEN** the line is refused with a text saying that no with block is open in the body

#### Scenario: The outer blocks after the body
- **WHEN** the body of the scenario above closes with `end action` and the line `.. enable` follows
- **THEN** the command is `handler sttc enable`

#### Scenario: Outer dots in a body
- **WHEN** `with handler greet` is open, a body block opens inside it, and the body's first line is `. enable`
- **THEN** the line is refused with a text saying that no with block is open in the body

### Requirement: Closing a with block
The line `end with` SHALL close the innermost open with block, together with every block opened inside it, a body block among them (see `handler-bodies`, "Closing a block"). The line `end` SHALL close the innermost open block, whether it is a with block, a body block, an if block or a sub block. The lines `elif`, `else` and `end if` SHALL close the with blocks opened in the branch they end (see `if-blocks`); an if block SHALL be no scope of its own, so dots in a branch count the with blocks open around the if block as well. With blocks still open at the end of the startup script, of a body, of a sub, or of what `rslbot ctl` reads from standard input SHALL close there.

#### Scenario: End with
- **WHEN** `with handler` and `with imding` are open and the line `end with` follows
- **THEN** `with handler` is still open, and `. list` is the command `handler list`

#### Scenario: Left open at the end
- **WHEN** the startup script ends with `with handler greet` and `. event im` and no `end`
- **THEN** the bot takes the config, and `handler greet event im` is carried out

#### Scenario: End with and nothing to close
- **WHEN** no with block is open and the line `end with` follows
- **THEN** the line is refused with a text saying that no with block is open

#### Scenario: Else closes the with block of its branch
- **WHEN** a body holds `if $ev.text == one`, `with say`, `. 1`, `else` and `. many`
- **THEN** the line `. many` is refused with a text saying that no with block is open in the body

#### Scenario: Dots in a branch count the blocks around the if block
- **WHEN** a body holds `with say`, then `if $ev.text == one` and `. 1`
- **THEN** the branch has the command `say 1`

### Requirement: With blocks are not kept in a body
A body SHALL hold the commands that its dotted lines stand for. `handler NAME show` and the answer to `handler NAME action` SHALL give each command written out in full, without the `with` lines, the dots or the comments of the body.

#### Scenario: Shown in full
- **WHEN** the body of `sttc` has the lines `with touch <uuid> --prim`, `. BTN_Free # the free button` and `sleep 1s`, and `handler sttc show` is run
- **THEN** the action is given as `touch <uuid> --prim BTN_Free` and `sleep 1s`

### Requirement: With blocks in rslbot ctl
In the interactive `rslbot ctl` (see `ctl-shell`) and when writing a body with `rslbot ctl handler NAME action` (see `handler-bodies`), each open with block SHALL add one `>` to the prompt, as a body block does. A dotted line outside a body SHALL be sent as the command it stands for, as soon as it is entered.

#### Scenario: The prompt in a with block
- **WHEN** the interactive `rslbot ctl` has `with handler greet` entered
- **THEN** the next prompt is `> `, and after `. enable` the bot has been sent `handler greet enable` and the prompt is still `> `

### Requirement: With blocks on the web console
A console line `with WORDS…` SHALL open a with block for that page. The strip above the command box SHALL show the open `with` lines, and the prompt beside the box SHALL show one `>` for each open block. A dotted console line outside a body SHALL be carried out as the command it stands for and answered under its line. The strip's cancel control SHALL close every open block, giving up a body being written.

#### Scenario: A with block on the page
- **WHEN** the operator sends `with handler greet` and then `. enable` on the Console tab
- **THEN** the strip shows `with handler greet`, the prompt is `>`, and the answer of `handler greet enable` appears under `. enable`

#### Scenario: Closing on the page
- **WHEN** the operator then sends `end with`
- **THEN** the strip goes away and the box takes plain command lines again

### Requirement: With blocks over XMPP
An owner's message `with WORDS…` to the control contact SHALL open a with block for that owner and be answered with the prompt for the next line. While one is open, a command SHALL be answered with its answer and the prompt on its own line. A line that closes only with blocks SHALL be answered with the prompt, or `ok` when no block is left open. An owner's with blocks SHALL close after 10 minutes without a message.

#### Scenario: Over XMPP
- **WHEN** an owner sends `with handler greet`, then `. enable`
- **THEN** the answers are `>`, then the answer of `handler greet enable` with `>` on the next line

#### Scenario: Closed over XMPP
- **WHEN** the owner then sends `end with`
- **THEN** the answer is `ok`, and the owner's next message is read with no with block open

#### Scenario: Another owner
- **WHEN** one owner has a with block open and another owner sends `. enable`
- **THEN** the other owner's line is refused with a text saying that no with block is open
