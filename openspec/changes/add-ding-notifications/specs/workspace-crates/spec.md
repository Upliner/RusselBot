## ADDED Requirements

### Requirement: Local sounds are an optional part of the program
Playing a ding on the bot's machine SHALL be an optional part of `rslbot`: the Cargo feature `local-sound` of `russel-bot`, on by default, which brings in the crates that decode WAV and Ogg Vorbis and play on an audio device. A build with the feature off SHALL leave those crates out and refuse the sink `local` (see `sound-notifications`); nothing else SHALL differ, and the feature SHALL NOT depend on `web`, `xmpp` or `timezones`.

#### Scenario: Default build
- **WHEN** `rslbot` is built without any feature flag
- **THEN** `ding bell.ogg local` plays on the machine

#### Scenario: Without local sounds
- **WHEN** `cargo build -p russel-bot --no-default-features` is run
- **THEN** `rslbot` is built without the audio crates, `cargo tree -p russel-bot --no-default-features` lists none of them, and the build needs no audio library of the system

#### Scenario: Local sounds alone
- **WHEN** `cargo build -p russel-bot --no-default-features --features local-sound` is run
- **THEN** `ding bell.ogg local` plays on the machine, and the program has neither the web interface nor the XMPP gateway

#### Scenario: Help is the same
- **WHEN** `rslbot ctl --help` is run with an `rslbot` built without `local-sound`
- **THEN** it prints the same text as a default build, `ding` and its sink `local` included

#### Scenario: The core knows no audio crate
- **WHEN** `cargo tree -p russel-core` is run
- **THEN** it lists none of the audio crates
