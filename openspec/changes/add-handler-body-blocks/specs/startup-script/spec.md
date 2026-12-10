# Spec Delta

## MODIFIED Requirements

### Requirement: Script lines
The script SHALL be read as commands, one per line. A line end inside double quotes SHALL belong to the argument it is in, and the command goes on in the next line. A carriage return in front of a line feed SHALL be ignored. A blank line, and a line whose first character after spaces and tabs is `#`, SHALL be skipped, unless it is inside double quotes. A line that opens a block (see `handler-bodies`) SHALL be one command with every line up to the `end` that closes it, and SHALL count for the line it opens on; the lines of the block SHALL NOT be read as commands of the script. The line `handler NAME action -` SHALL be refused, naming the line. A script without commands is valid and carries out nothing.

#### Scenario: Comments and blank lines
- **WHEN** the script is a `# settings` line, the line `rlv mode on`, an empty line and the line `persist`
- **THEN** the bot carries out `rlv mode on` and `persist`, and nothing else

#### Scenario: Number sign inside a command
- **WHEN** the script has the line `say #1 is here`
- **THEN** the avatar says `#1 is here` in local chat

#### Scenario: Argument of two lines
- **WHEN** the script has `autoreply message "I am a bot.` on one line and `Nobody reads this."` on the next
- **THEN** the autoreply text is those two sentences with a line end between them, and the script has one command

#### Scenario: Only comments
- **WHEN** the script holds nothing but `#` lines
- **THEN** the bot starts and carries out no command by itself

#### Scenario: A block in the script
- **WHEN** the script has `handler test event im` on line 1, the block `handler test action` on line 2 with the line `say hi` and `end` on line 4, and `handler test enable` on line 5
- **THEN** the script has three commands, the second of which sets the action of `test` to `say hi`

#### Scenario: A comment inside a block
- **WHEN** a block of the script holds the line `# tell them` before `say hi`
- **THEN** the action has the one command `say hi`

#### Scenario: The body read from elsewhere
- **WHEN** the script has the line `handler test action -`
- **THEN** the bot rejects its config, naming the line and saying that the body follows the opening line in a script
