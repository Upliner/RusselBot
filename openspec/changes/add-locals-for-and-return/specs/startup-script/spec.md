# Spec Delta

## MODIFIED Requirements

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
- **WHEN** the script starts with `local vips type set<Avatar>`, `local vips add "Jane Doe"` and `handler greet param vips type set<Avatar>`
- **THEN** the three lines are carried out before the first login
