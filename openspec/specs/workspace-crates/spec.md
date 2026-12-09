# workspace-crates Specification

## Purpose

Defines the crates the project is made of, which of them may depend on which, what the grid protocol library offers on its own, and which parts of the `rslbot` program are optional modules that a build may leave out.

## Requirements

### Requirement: The crates of the project
The project SHALL be one Cargo workspace of six crates: `russel-protocol`, `russel-core`, `russel-handlers`, `russel-web`, `russel-xmpp` and `russel-bot`. They SHALL be built and tested together from the root of the repository, and `russel-bot` SHALL produce the one program of the workspace, `rslbot`.

#### Scenario: Building from the root
- **WHEN** `cargo build --release` is run at the root of the repository
- **THEN** all six crates are built and the program is at `target/release/rslbot`

#### Scenario: Testing from the root
- **WHEN** `cargo test` is run at the root of the repository
- **THEN** the tests of all six crates run

#### Scenario: Running from the root
- **WHEN** `cargo run -- russelbot.toml` is run at the root of the repository
- **THEN** `rslbot` starts with that config

### Requirement: What each crate depends on
`russel-protocol` SHALL depend on no other crate of the workspace. `russel-core` SHALL depend on `russel-protocol` and on no other. `russel-handlers` SHALL depend on `russel-core` and `russel-protocol` and on no other. `russel-web` and `russel-xmpp` SHALL depend on `russel-core` and `russel-protocol`, SHALL NOT depend on each other, and SHALL depend on `russel-handlers` for their tests only. Only `russel-bot` SHALL depend on `russel-web` and `russel-xmpp`, and it SHALL depend on `russel-handlers`.

#### Scenario: The protocol library stands alone
- **WHEN** `cargo tree -p russel-protocol` is run
- **THEN** it lists no other crate of the workspace

#### Scenario: The bot's logic knows no module
- **WHEN** `cargo tree -p russel-core` is run
- **THEN** it lists `russel-protocol` and none of `russel-handlers`, `russel-web`, `russel-xmpp` and `russel-bot`

#### Scenario: The modules do not know each other
- **WHEN** `cargo tree -p russel-web` and `cargo tree -p russel-xmpp` are run
- **THEN** neither lists the other

#### Scenario: The handlers know no module
- **WHEN** `cargo tree -p russel-handlers` is run
- **THEN** it lists `russel-core` and `russel-protocol` and none of `russel-web`, `russel-xmpp` and `russel-bot`

#### Scenario: The modules need the handlers for their tests only
- **WHEN** `cargo tree -p russel-web -e normal` and `cargo tree -p russel-xmpp -e normal` are run
- **THEN** neither lists `russel-handlers`

### Requirement: The protocol library is usable without the bot
A program that depends on `russel-protocol` alone SHALL be able to log an avatar in to a grid, hold its session with the simulators, send what the session can send and receive what the simulators tell. The library SHALL read no config file, SHALL open no control socket and SHALL write no file; what it needs to log in SHALL be given to it as values.

#### Scenario: A program of its own
- **WHEN** a program that depends only on `russel-protocol` is given a login URL, an avatar's name, its password hash and a start location
- **THEN** it logs the avatar in, completes the handshake with the simulator and receives the local chat the avatar hears

#### Scenario: The example of the library
- **WHEN** `cargo build -p russel-protocol --examples` is run
- **THEN** the example program that logs an avatar in and prints what it hears is built from `russel-protocol` alone

### Requirement: Optional modules of the program
The web interface and the XMPP gateway SHALL be optional modules of `rslbot`: the Cargo features `web` and `xmpp` of `russel-bot`, both on by default. A build with a feature off SHALL leave that module's crate out of the program.

#### Scenario: Default build
- **WHEN** `rslbot` is built without any feature flag
- **THEN** it has both the web interface and the XMPP gateway

#### Scenario: Neither module
- **WHEN** `cargo build -p russel-bot --no-default-features` is run
- **THEN** `rslbot` is built without `russel-web` and `russel-xmpp`

#### Scenario: One module
- **WHEN** `cargo build -p russel-bot --no-default-features --features web` is run
- **THEN** `rslbot` has the web interface and no XMPP gateway

### Requirement: A program without a module
An `rslbot` built without a module SHALL behave, with a config that has no table of that module, as an `rslbot` with every module behaves with the same config. The control commands, their help and their errors SHALL be the same in every build.

#### Scenario: Bot without modules
- **WHEN** an `rslbot` built with neither module is started with a config that has no `[web]` and no `[xmpp]` table
- **THEN** it logs in, keeps the avatar in place and answers the control socket as a default build does

#### Scenario: Xmpp command without the gateway module
- **WHEN** `rslbot ctl xmpp status` is run against an `rslbot` built without `xmpp`
- **THEN** the command exits with status 1 naming `[xmpp]`, as it does when a default build's config has no `[xmpp]` table

#### Scenario: Help is the same
- **WHEN** `rslbot ctl --help` is run with an `rslbot` built without `xmpp`
- **THEN** it prints the same text as a default build, the `xmpp` commands included

#### Scenario: Payment interfaces
- **WHEN** an `rslbot` built without `web` is started with `perms = ["ctl", "web"]` in its `[payments]` table and no `[web]` table
- **THEN** it accepts the config, as a default build does

### Requirement: The handlers are in every build
`russel-handlers` SHALL be part of `rslbot` in every build: no Cargo feature of `russel-bot` SHALL leave it out. A build without the web interface and the XMPP gateway SHALL carry out the `handler` and `autoreply` commands as a default build does.

#### Scenario: Neither module
- **WHEN** `cargo build -p russel-bot --no-default-features` is run and the `rslbot` it built is given `rslbot ctl handler list`
- **THEN** the command is answered as a default build answers it

#### Scenario: Autoreply without modules
- **WHEN** an `rslbot` built with neither module has `autoreply message Away` in its startup script and Jane Doe sends the avatar an instant message
- **THEN** Jane Doe receives `Away`

### Requirement: Time zones are an optional part of the program
Knowing the time zones of the world SHALL be an optional part of `rslbot`: the Cargo feature `timezones` of `russel-bot`, on by default, which brings in the one crate that reads the time zone database. A build with the feature off SHALL leave that crate out of the program and SHALL read `UTC` and offsets only (see `event-handlers`, "Time zones a build has"). Nothing else SHALL differ between the two builds, and the feature SHALL NOT depend on `web` or `xmpp`.

#### Scenario: Default build with time zones
- **WHEN** `rslbot` is built without any feature flag
- **THEN** it reads `SLT`, `local` and named zones

#### Scenario: Without time zones
- **WHEN** `cargo build -p russel-bot --no-default-features` is run
- **THEN** `rslbot` is built without the time zone crate, and `cargo tree -p russel-bot --no-default-features` does not list it

#### Scenario: Time zones alone
- **WHEN** `cargo build -p russel-bot --no-default-features --features timezones` is run
- **THEN** `rslbot` reads named zones, and has neither the web interface nor the XMPP gateway

#### Scenario: A module without time zones
- **WHEN** `cargo build -p russel-bot --no-default-features --features web` is run
- **THEN** `rslbot` has the web interface and reads `UTC` and offsets only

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
