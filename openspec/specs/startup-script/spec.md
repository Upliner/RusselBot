# startup-script Specification

## Purpose

Defines the startup script: commands from the config that the bot carries out by itself when it starts. It says where the script comes from, how it is written, which commands run before the first login and which wait until the avatar is in place, and what a refused command does.

## Requirements

### Requirement: Script source
The startup script SHALL be the text of the config key `startup`, or the contents of the file the config key `startup_file` names (see `bot-config`). The bot SHALL read it once, when it starts. A bot whose config has neither key SHALL carry out no script.

#### Scenario: Script in the config
- **WHEN** the config contains `startup` with the two lines `rlv mode on` and `persist`
- **THEN** the bot carries out those two commands by itself, as this capability says

#### Scenario: Script in a file
- **WHEN** the config contains `startup_file = "startup.rsl"` and that file holds the same two lines
- **THEN** the bot behaves as with those lines under `startup`

#### Scenario: File changed while the bot runs
- **WHEN** the file `startup_file` names is changed after the bot has started
- **THEN** nothing happens until the bot is stopped and started again

#### Scenario: No script
- **WHEN** the config has neither `startup` nor `startup_file`
- **THEN** the bot carries out no command by itself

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

### Requirement: Script commands are the operator's
A script command SHALL be carried out as the control socket carries out the same command, with the same effects, and SHALL count as a command of the operator and of the interface `ctl` (see `payments`, "Interfaces that may pay"), whether or not the control socket is enabled: RLV restrictions apply to it and `rlv mode override` exempts it as they do the operator's, and it changes the placement mode as the operator's does. The script SHALL need no other way of sending commands to be enabled: it SHALL be carried out with and without the control socket.

#### Scenario: No socket
- **WHEN** the config has a script and no `socket = true`
- **THEN** the script is carried out all the same

#### Scenario: Command that moves the avatar
- **WHEN** the script's last command is `tp 128 128 25 Home` and it is carried out
- **THEN** the avatar is in `Home`, the bot is in manual mode, and it does not teleport the avatar back by itself

#### Scenario: Restricted command
- **WHEN** an attachment has said `@sendchat=n` to its owner before the script's command `say hello` is due, and RLV is on
- **THEN** the command is refused as `rslbot ctl say hello` would be

#### Scenario: Paying from the script
- **WHEN** `payments.perms` has `ctl`, the config has no `socket = true`, and the script's command `pay 10 avatar "Jane Doe"` is due
- **THEN** Jane Doe is paid L$10, within the limit and the lists as a payment from `rslbot ctl` is

### Requirement: Order of the commands
The commands SHALL be carried out in the order the script has them, one at a time: a command SHALL start only when the one before it has been answered. The script SHALL be carried out at most once in a run of the bot; it SHALL NOT start again, or go on, because of a session loss or a later login.

#### Scenario: Teleport, then sit
- **WHEN** the script has `tp 128 128 25 Home` followed by `sit <uuid>` with an object in `Home`
- **THEN** the sit request is sent only after the avatar has arrived in `Home`, and the avatar ends up seated on the object

#### Scenario: Not again after a kick
- **WHEN** the script has been carried out to its end, the avatar is kicked and the bot logs in again
- **THEN** no script command is carried out after that login

### Requirement: Setting commands run before the first login
The setting commands are every `perms` command, every `autoreply` command, every `handler` command, every `global` command, every `sub` command, every `local` command, every `xmpp` command, and every `rlv` command other than `rlv cmd`. A call and an if block SHALL be no setting command, whatever they hold. The setting commands at the head of the script, those in front of its first command that is not a setting command, SHALL be carried out when the bot starts, before it contacts any server and so before the first login. One of them that is refused SHALL stop the bot as a config error (see `bot-config`).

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

#### Scenario: A local of the script before the first login
- **WHEN** the script starts with `local vips type set<Avatar>`, `local vips add "Jane Doe"` and `handler greet event im:avatar`
- **THEN** the three lines are carried out before the first login

### Requirement: The rest waits for the config placement
The rest of the script, from its first command that is not a setting command on, SHALL start the first time the config placement is reached (see `placement-persist`, "Config persist setting applied after startup"), right after the bot has applied the config's `persist` setting or switched to manual mode there. When the avatar has just been seated on an object for the config placement, the rest SHALL NOT start before the seated position is known or 10 seconds have passed.

#### Scenario: Persist after sitting
- **WHEN** the config has `region`, `position` and `sit` with the UUID of an object, and the script is the one line `persist`
- **THEN** after sitting the bot holds the avatar's seated position and the prim the simulator seated it on, and `status` shows both on its `persist` line

#### Scenario: Persist of the config placement
- **WHEN** the same config has the script `persist cfg cfg`
- **THEN** the bot holds the configured `position` and `sit`, before and after the command is carried out

#### Scenario: Account alone
- **WHEN** the config names neither `region` nor `sit` and the script is the one line `say hello`
- **THEN** the avatar says `hello` as soon as it is connected to the region the login put it in

#### Scenario: Nothing left to run
- **WHEN** the config has `region`, `position` and `sit`, no `persist` key, and a script of setting commands only
- **THEN** the bot sits on the object once and then is in manual mode

#### Scenario: Session lost on the way
- **WHEN** the avatar is kicked before it has sat on the configured object
- **THEN** the bot logs in again and sits, and the rest of the script starts then

#### Scenario: Seat never reached
- **WHEN** the configured object does not exist
- **THEN** the bot keeps attempting the sit as the backoff allows, and the rest of the script is not carried out

### Requirement: The operator acts first
The rest of the script SHALL NOT be carried out when the config's `persist` setting is not applied (see `placement-persist`): when, before the config placement was reached, a `persist` or `home` command or a command that puts the bot in manual mode was carried out. The bot SHALL then write to the operator log that the rest is not carried out, and how many commands that is. Once the rest has started, a command of the operator's SHALL NOT stop it, however it reaches the bot.

#### Scenario: Teleported away before sitting
- **WHEN** the operator runs `rslbot ctl tp 128 128 25 Home` before the bot has sat on the configured object, and the script's rest is `say hello` and `persist`
- **THEN** neither command is carried out in this run, and the log says that two commands of the startup script are not carried out

#### Scenario: Settings stay
- **WHEN** the same happens with a script that starts with `rlv mode on`
- **THEN** RLV is on

#### Scenario: Operator command while the rest runs
- **WHEN** the script's `tp 128 128 25 Home` is on its way and the operator runs `rslbot ctl status`
- **THEN** `status` is answered, and the script goes on with its next command once the teleport has ended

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

### Requirement: The script appears in the operator log
For every script command it carries out, the bot SHALL write to the operator log a line starting with `startup:` that gives the line the command starts on and the command, and then the command's answer or the reason it was refused. When the script stops before its end, the log SHALL name the line that stopped it and how many commands were not carried out. Chat and instant messages a script command sends SHALL be recorded as those of the same command from the control socket are.

#### Scenario: Command and answer
- **WHEN** the script's line 4 is `persist cfg cfg` and it is carried out
- **THEN** the log has a `startup:` line naming line 4 and `persist cfg cfg`, and one with the placement the command answered with

#### Scenario: Stopped early
- **WHEN** the command in line 6 is refused and three commands follow it
- **THEN** the log has a `startup:` line with line 6 and the reason, saying that three commands are not carried out

#### Scenario: Instant message from the script
- **WHEN** the script's command `im "Jane Doe" I am back` is carried out and `log_im` is configured
- **THEN** the message is in the IM file as one sent with `rslbot ctl im` would be

### Requirement: Sleep is no setting command
A `sleep` SHALL NOT be a setting command (see "Setting commands run before the first login"): the head of the script ends in front of the first `sleep`, which waits for the config placement with the rest. A `sleep` of the rest SHALL be carried out when its turn comes, in every state of the bot, and SHALL appear in the operator log as any command of the script does.

#### Scenario: A sleep at the head
- **WHEN** the script is `rlv mode on`, `sleep 5s` and `perms autoaccept tp "Jane Doe"`
- **THEN** RLV is on during the login, and the sleep and the `perms` command are carried out once the config placement is reached

#### Scenario: In the log
- **WHEN** the script's line 3 is `sleep 5s` and it is carried out
- **THEN** the log has a `startup:` line naming line 3 and `sleep 5s`, and five seconds later one saying that line 3 is done

#### Scenario: Kicked in a sleep
- **WHEN** the rest is `sleep 30s` and `say back`, and the avatar is kicked during the sleep and is in no region when it ends
- **THEN** `say back` is refused when it is due, and the script stops as "A refused command stops the script" says

### Requirement: Spawn in the script
A command of the script with `spawn` in front (see `command-timing`) SHALL be a setting command when the command behind it is one. A command of the rest that is answered with `spawned` SHALL count as answered: the next command SHALL start at once, and a refusal of the spawned command that comes later SHALL NOT stop the script.

#### Scenario: Not waited for
- **WHEN** the rest is `spawn attach "Bot gear/Radio"` and `say ready`
- **THEN** the avatar says `ready` before the Radio shows on it

#### Scenario: Refused later
- **WHEN** the rest is `spawn tp 128 128 25 Nowhere`, `sleep 10s` and `say hello`, and the grid reports at once that the teleport failed
- **THEN** the avatar says `hello` ten seconds later, and the operator log has the line of the refused `tp`

#### Scenario: Refused at once
- **WHEN** the rest is `spawn sit chair` and `say hello`
- **THEN** `sit chair` is refused when it is due, and the avatar does not say `hello`

#### Scenario: A setting command behind spawn
- **WHEN** the script starts with `spawn rlv mode on`, and an attachment says `@sendim=n` to its owner in the second the avatar arrives
- **THEN** the bot keeps that restriction
