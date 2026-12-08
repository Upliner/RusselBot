## ADDED Requirements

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
