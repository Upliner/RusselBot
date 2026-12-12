# Spec Delta

## MODIFIED Requirements

### Requirement: Script lines
The script SHALL be read as commands, one per line. A line end inside double quotes SHALL belong to the argument it is in, and the command goes on in the next line. A carriage return in front of a line feed SHALL be ignored. A comment (see "Arguments of a command") SHALL end the command of its line. A blank line, and a line that holds nothing but a comment, SHALL be skipped, unless it is inside double quotes. A line that opens a body block (see `handler-bodies`), a sub block (see `subroutines`) or an if block (see `if-blocks`) SHALL be one command with every line up to the `end` that closes it, and SHALL count for the line it opens on; the lines of the block SHALL NOT be read as commands of the script. The lines of a with block (see `with-blocks`) SHALL be the commands they stand for. Blocks still open at the end of the script SHALL close there. The line `handler NAME action -` SHALL be refused, naming the line, and so SHALL a line `sub NAME PARAM... -`. A line whose first word is no command SHALL be a call of the sub of that name where an earlier line of the script defines that sub, and SHALL be refused as an unknown command otherwise. A script without commands is valid and carries out nothing.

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

#### Scenario: A sub and its call
- **WHEN** the script has the sub block `sub wave who:Avatar` on lines 1 to 3 and the line `wave "Jane Doe"` on line 4
- **THEN** the script has two commands, the definition of `wave` of line 1 and its call of line 4

#### Scenario: A call before the sub
- **WHEN** the script has the line `wave "Jane Doe"` on line 1 and the sub block `sub wave who:Avatar` on line 2
- **THEN** the bot rejects its config, naming line 1 and `wave` as an unknown command, and `call`

#### Scenario: An if block in the script
- **WHEN** the script has `if $globals.mode == quiet` on line 5, `say ready`, `else`, `shout ready` and `end if`
- **THEN** the script has one command for the five lines, which counts for line 5

#### Scenario: The body read from elsewhere
- **WHEN** the script has the line `handler test action -`
- **THEN** the bot rejects its config, naming the line and saying that the body follows the opening line in a script

### Requirement: Commands the script takes
The script SHALL take every command the control socket takes, written without `rslbot ctl` in front, `call` and if blocks among them, the calls of its subs by their names (see "Script lines"), and `sleep` (see `command-timing`), and no other. A command longer than 8192 bytes, or one that ends inside double quotes, is not in its form; `bot-config` says what the bot does with a script that has a command it does not take or one that is not in its form.

#### Scenario: Any command of the control socket
- **WHEN** the script has the lines `anim play "Animations/Wave"` and `scan 20 -s`
- **THEN** both are carried out as `rslbot ctl` with the same arguments would be

#### Scenario: Help is no command
- **WHEN** the script has the line `help`
- **THEN** the bot rejects its config as `bot-config` says, naming the line and `help` as an unknown command

#### Scenario: Written as for a shell
- **WHEN** the script has the line `rslbot ctl rlv mode on`
- **THEN** the bot rejects its config, naming the line and `rslbot` as an unknown command

#### Scenario: A sleep between two commands
- **WHEN** the rest of the script is `sit <uuid>` with an object the avatar can sit on, `sleep 5s`, and `touch <uuid>` with another object
- **THEN** the second object is touched five seconds or more after the avatar was seated

### Requirement: Setting commands run before the first login
The setting commands are every `perms` command, every `autoreply` command, every `handler` command, every `global` command, every `sub` command, every `xmpp` command, and every `rlv` command other than `rlv cmd`. A call and an if block SHALL be no setting command, whatever they hold. The setting commands at the head of the script, those in front of its first command that is not a setting command, SHALL be carried out when the bot starts, before it contacts any server and so before the first login. One of them that is refused SHALL stop the bot as a config error (see `bot-config`).

#### Scenario: RLV on from the start
- **WHEN** the script starts with `rlv mode on`, and an attachment says `@sendim=n` to its owner in the second the avatar arrives
- **THEN** the bot keeps that restriction

#### Scenario: Rules there at the first login
- **WHEN** the script starts with `perms autoaccept tp "Jane Doe"`, the config has `sit` with an object that does not exist, and Jane Doe offers the bot a teleport after the login
- **THEN** the bot accepts the offer by itself, although the config placement was never reached

#### Scenario: Autoreply from the start
- **WHEN** the script starts with `autoreply message Away` and `autoreply pause 2h`, and an avatar sends an instant message right after the login
- **THEN** the bot answers `Away`

#### Scenario: Handler from the start
- **WHEN** the script starts with `handler greet event im:avatar`, `handler greet action im $ev.sender hello` and `handler greet enable`, and an avatar sends an instant message right after the login
- **THEN** the bot answers `hello`

#### Scenario: Handler that cannot be enabled
- **WHEN** the script starts with `handler greet event im:avatar` and `handler greet enable`
- **THEN** the bot prints an error naming the line of `enable` and `action`, and exits with status 2 without contacting the login server

#### Scenario: Lists from the start
- **WHEN** the script starts with `handler tp event request:tp`, `handler tp param trusted type set<Avatar>`, `handler tp param trusted add "Jane Doe"`, `handler tp filter add $ev.sender in $params.trusted`, `handler tp action accept $ev` and `handler tp enable`, and Jane Doe offers the bot a teleport right after the login
- **THEN** the bot accepts the offer by itself

#### Scenario: A value that does not read
- **WHEN** the script starts with `global harmless type set<RequestKind>` and `global harmless add dance`
- **THEN** the bot prints an error naming the line of `add` and `RequestKind`, and exits with status 2 without contacting the login server

#### Scenario: XMPP channels from the start
- **WHEN** the config has an `[xmpp]` table and the script starts with `xmpp enable groups` and `xmpp disable local`, and a line of a group's chat arrives in the second the grid has told the avatar's groups
- **THEN** the owners receive the line from the group's address, and `$local@<domain>` has shown as offline since the component connected

#### Scenario: Setting command further down
- **WHEN** the script has `say hello` followed by `rlv mode on`
- **THEN** RLV is off during the login, and is switched on once `say hello` has been answered

#### Scenario: Refused at the head
- **WHEN** the script starts with `perms autoaccept money all`
- **THEN** the bot prints an error and exits with status 2 without contacting the login server

#### Scenario: XMPP command without a gateway
- **WHEN** the config has no `[xmpp]` table and the script starts with `xmpp enable groups`
- **THEN** the bot prints an error naming the line and `[xmpp]` and exits with status 2 without contacting the login server

#### Scenario: A global from the start
- **WHEN** the script starts with `global greeting type string` and `global greeting set Hello there`, followed by a handler for `im:avatar` with the action `im $ev.sender $globals.greeting`, enabled, and an avatar sends an instant message right after the login
- **THEN** the bot answers `Hello there`

#### Scenario: A script written for the lists
- **WHEN** the script starts with `list trusted type Avatar`
- **THEN** the bot prints an error naming the line and `global`, and exits with status 2 without contacting the login server

#### Scenario: Subs from the start
- **WHEN** the script starts with a sub block `sub hello who:Avatar`, then `handler greet event im:avatar`, `handler greet action call hello $ev.sender` and `handler greet enable`
- **THEN** all four are carried out before the first login, and `greet` acts on the first message after it

#### Scenario: An if block ends the head
- **WHEN** the script starts with `rlv mode on`, then an if block, then `perms autoaccept tp "Jane Doe"`
- **THEN** only `rlv mode on` is carried out before the first login, and the rest waits for the config placement
