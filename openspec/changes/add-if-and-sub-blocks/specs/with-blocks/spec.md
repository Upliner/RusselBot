# Spec Delta

## MODIFIED Requirements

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
