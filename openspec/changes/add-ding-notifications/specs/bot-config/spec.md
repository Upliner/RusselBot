## ADDED Requirements

### Requirement: The sounds directory key
The config SHALL accept, in every build, a root key `sounds_dir`, not required: the path of the directory `ding` looks its files up in (see `sound-notifications`), a non-empty string. A relative `sounds_dir` SHALL be taken relative to the directory the bot was started in. Without the key every `ding` is refused.

#### Scenario: The example directory
- **WHEN** the config has `sounds_dir = "/usr/share/sounds/oxygen/stereo"`
- **THEN** the bot starts, and `ding bell.ogg local` plays `/usr/share/sounds/oxygen/stereo/bell.ogg`

#### Scenario: Relative directory
- **WHEN** the bot is started in `/home/bot` with `sounds_dir = "sounds"`
- **THEN** `ding bell.ogg local` plays `/home/bot/sounds/bell.ogg`

#### Scenario: A build without local sounds
- **WHEN** an `rslbot` built without local sounds is started with a `sounds_dir`
- **THEN** it accepts the config

### Requirement: The sounds directory is checked at startup
The bot SHALL reject a `sounds_dir` that is not a non-empty string, and one that does not exist or is not a directory, as it rejects the other keys of "Config validation before any network activity": with a message naming `sounds_dir` and the reason, and exit status 2 before contacting any server. The files in the directory SHALL NOT be looked at then.

#### Scenario: No such directory
- **WHEN** the config has `sounds_dir = "/usr/share/sounds/nope"` and that directory does not exist
- **THEN** the bot prints an error naming `sounds_dir` and exits with status 2 without contacting the login server

#### Scenario: A file, not a directory
- **WHEN** `sounds_dir` names the file `/usr/share/sounds/oxygen/stereo/bell.ogg`
- **THEN** the bot prints an error naming `sounds_dir` saying that it is not a directory, and exits with status 2

#### Scenario: Not a string
- **WHEN** the config has `sounds_dir = 5`
- **THEN** the bot prints an error naming `sounds_dir` and exits with status 2

#### Scenario: An empty directory
- **WHEN** `sounds_dir` names an empty directory
- **THEN** the bot starts, and every `ding` is refused for its file
