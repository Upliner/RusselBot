# Spec Delta

## ADDED Requirements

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

## MODIFIED Requirements

### Requirement: Commands the script takes
The script SHALL take every command the control socket takes, written without `rslbot ctl` in front, and `sleep` (see `command-timing`), and no other. A command longer than 8192 bytes, or one that ends inside double quotes, is not in its form; `bot-config` says what the bot does with a script that has a command it does not take or one that is not in its form.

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
