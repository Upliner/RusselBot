# Spec Delta

## MODIFIED Requirements

### Requirement: Script lines
The script SHALL be read as commands, one per line. A line end inside double quotes SHALL belong to the argument it is in, and the command goes on in the next line. A carriage return in front of a line feed SHALL be ignored. A comment (see "Arguments of a command") SHALL end the command of its line. A blank line, and a line that holds nothing but a comment, SHALL be skipped, unless it is inside double quotes. A line that opens a body block (see `handler-bodies`) SHALL be one command with every line up to the `end` that closes it, and SHALL count for the line it opens on; the lines of the block SHALL NOT be read as commands of the script. The lines of a with block (see `with-blocks`) SHALL be the commands they stand for. Blocks still open at the end of the script SHALL close there. The line `handler NAME action -` SHALL be refused, naming the line. A script without commands is valid and carries out nothing.

#### Scenario: Comments and blank lines
- **WHEN** the script is a `# settings` line, the line `rlv mode on`, an empty line and the line `persist`
- **THEN** the bot carries out `rlv mode on` and `persist`, and nothing else

#### Scenario: A comment after a command
- **WHEN** the script has the line `say hello # to everyone`
- **THEN** the avatar says `hello` in local chat

#### Scenario: Number sign inside a word
- **WHEN** the script has the line `say issue#1 is here`
- **THEN** the avatar says `issue#1 is here` in local chat

#### Scenario: Number sign in quotes
- **WHEN** the script has the line `say "#1 is here"`
- **THEN** the avatar says `#1 is here` in local chat

#### Scenario: Number sign inside a command
- **WHEN** the script has the line `say #1 is here`
- **THEN** the avatar says `#1 is here` in local chat, since the `#` touches the `1`

#### Scenario: A request by its number
- **WHEN** the script's rest has the line `accept tp #7 # the second offer`
- **THEN** the command accepts request 7, and the words after the second `#` are no part of it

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
- **WHEN** a block of the script holds the line `# tell them` before `say hi # now`
- **THEN** the action has the one command `say hi`

#### Scenario: A block left open
- **WHEN** the script's last lines are the block `handler test action` on line 4 and `say hi`, with no `end`
- **THEN** the bot takes the config, and the command of line 4 sets the action of `test` to `say hi`

#### Scenario: A with block in the script
- **WHEN** the script is `with handler test` on line 1, `. event im` on line 2, `. action say hi` on line 3 and `. enable` on line 4
- **THEN** the script has three commands, `handler test event im` of line 2, `handler test action say hi` of line 3 and `handler test enable` of line 4, and all three are setting commands

#### Scenario: The body read from elsewhere
- **WHEN** the script has the line `handler test action -`
- **THEN** the bot rejects its config, naming the line and saying that the body follows the opening line in a script

### Requirement: Arguments of a command
Each command SHALL be split into its name and arguments at spaces and tabs. A `#` that starts an argument, at the start of the line or after a space or a tab and not between double quotes, and that is followed by a space, a tab or the end of the line SHALL begin a comment: it and the rest of its line SHALL NOT be part of the command. A `#` followed by another character, a `#` between double quotes, in an argument that starts with `${` or `$"`, or after other characters of an argument SHALL be text. A part between double quotes SHALL be one argument and keep its spaces and line ends; inside it `\"` SHALL stand for a double quote and `\\` for a backslash. An argument that starts with `${` SHALL go on to the first `}` after it that is not between double quotes, and to the next space or tab after that, and SHALL be kept as it is written: with its spaces and tabs, its double quotes and its backslashes. An argument that starts with `$"` SHALL go on to the double quote that closes it, with `\"` and `\\` inside as in any part between double quotes, and to the next space or tab after that, and SHALL be kept as it is written likewise. A `${` with no such `}` after it in the command, one between double quotes and one that does not start an argument SHALL be text as any other. The arguments SHALL then be passed on as `rslbot ctl` passes on its own, so that the words of a message are joined with single spaces.

#### Scenario: Name of two words
- **WHEN** the script has the line `perms autoaccept tp "Jane Doe"`
- **THEN** the rule for `tp` holds the one entry `Jane Doe`

#### Scenario: Words of a message
- **WHEN** the script has the line `autoreply message back in  an hour`
- **THEN** the autoreply text is `back in an hour`

#### Scenario: Quote inside an argument
- **WHEN** the script has the line `say "she said \"hi\" and left"`
- **THEN** the avatar says `she said "hi" and left` in local chat

#### Scenario: A value in braces
- **WHEN** the script has the line `handler morning filter add ${ev.time.zone( "UTC" ).hour} == 8`
- **THEN** the command has the five arguments `morning`, `filter`, `add`, `${ev.time.zone( "UTC" ).hour}` and `==` before the `8`, and the test is added

#### Scenario: A brace between quotes in braces
- **WHEN** the script has the line `say ${a "}" b} c`
- **THEN** the command has the two arguments `${a "}" b}` and `c`

#### Scenario: A number sign in braces
- **WHEN** the script has the line `say ${a # b} c # d`
- **THEN** the command has the two arguments `${a # b}` and `c`

#### Scenario: A comment after a quoted part of two lines
- **WHEN** the script has `say "one` on one line and `two" # three` on the next
- **THEN** the command has the one argument `one` and `two` with a line end between them

#### Scenario: Braces that are not closed
- **WHEN** the script has the line `say the price is ${5 or so`
- **THEN** the avatar says `the price is ${5 or so` in local chat, as before

#### Scenario: Braces in the middle of a word and between quotes
- **WHEN** the script has the lines `say a${b  c}` and `say "${b  c}"`
- **THEN** the first says `a${b c}` and the second `${b  c}`, as before

#### Scenario: Braces in the action of a handler
- **WHEN** the action of `thanks` is set to a script of the one line `say Received ${ev.amount.into<string>()}`
- **THEN** the action has the one command `say` with the words `Received` and `$ev.amount.into<string>()`

#### Scenario: A template
- **WHEN** the script has the line `handler greet action im $ev.sender $"Hello,  ${ev.sender.name}!" now`
- **THEN** the command has the arguments `$"Hello,  ${ev.sender.name}!"`, with its quotes and its two blanks, and `now` after `$ev.sender`

#### Scenario: A quote in a template
- **WHEN** the script has the line `say $"she said \"hi\" and left" twice`
- **THEN** the command has the two arguments `$"she said \"hi\" and left"`, with its backslashes, and `twice`

#### Scenario: A dollar and a quote in the middle of a word
- **WHEN** the script has the line `say a$"b  c"`
- **THEN** the avatar says `a$b  c`, as before

#### Scenario: A template that is not closed
- **WHEN** the script has the line `say $"Hello` and no double quote after it
- **THEN** the script is refused as one that ends inside double quotes is

### Requirement: A refused command stops the script
When a command of the rest is answered with an error, the bot SHALL NOT carry out the commands after it, and SHALL keep running. A command that gets no answer SHALL count as refused. The script SHALL NOT wait for the avatar to be connected again: a command that is due while the avatar is not in a region is refused as the control socket refuses it. A `shutdown` command SHALL stop the bot as it does from the control socket.

#### Scenario: Sit that fails
- **WHEN** the script's rest is `sit <uuid>` with an object that does not exist, followed by `persist`
- **THEN** `persist` is not carried out, the bot is in manual mode, and it stays connected

#### Scenario: Refused for its arguments
- **WHEN** the script's rest is `sit chair` followed by `say hello`
- **THEN** the bot starts, `sit chair` is refused when it is due, and the avatar does not say `hello`

#### Scenario: Kicked in the middle
- **WHEN** the avatar is kicked while the script's `tp 128 128 25 Home` is on its way, and `sit ground` follows it
- **THEN** `sit ground` is not carried out, neither when the teleport has been answered with an error nor after the next login, and the bot logs in again as its placement mode says

#### Scenario: Quit at the end
- **WHEN** the script's rest is `say done` followed by `quit`
- **THEN** the bot rejects its config, naming the line of `quit` and `shutdown`, and does not log in

#### Scenario: Shutdown at the end
- **WHEN** the script's rest is `say done` followed by `shutdown`
- **THEN** the avatar says `done`, and the bot logs out and exits with the status `rslbot ctl shutdown` gives it

