# Spec Delta

## MODIFIED Requirements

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

## ADDED Requirements

### Requirement: The handlers are in every build
`russel-handlers` SHALL be part of `rslbot` in every build: no Cargo feature of `russel-bot` SHALL leave it out. A build without the web interface and the XMPP gateway SHALL carry out the `handler` and `autoreply` commands as a default build does.

#### Scenario: Neither module
- **WHEN** `cargo build -p russel-bot --no-default-features` is run and the `rslbot` it built is given `rslbot ctl handler list`
- **THEN** the command is answered as a default build answers it

#### Scenario: Autoreply without modules
- **WHEN** an `rslbot` built with neither module has `autoreply message Away` in its startup script and Jane Doe sends the avatar an instant message
- **THEN** Jane Doe receives `Away`
