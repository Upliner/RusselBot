# Spec Delta

## ADDED Requirements

### Requirement: Tables of modules the program is built without
Every build of the program SHALL recognise the `web` and `xmpp` keys of the config. When the config has one whose module the program is built without, the bot SHALL refuse the config whatever the key holds: it SHALL print an error that names each such table and says to remove it or to use an `rslbot` built with that module, and SHALL exit with status 2 without contacting any server.

#### Scenario: XMPP table without the gateway module
- **WHEN** an `rslbot` built without `xmpp` is started with a config that has an `[xmpp]` table
- **THEN** it prints an error that names `[xmpp]`, says to remove the table or to use an `rslbot` built with `xmpp`, and exits with status 2 without contacting the login server

#### Scenario: Web table without the web module
- **WHEN** an `rslbot` built without `web` is started with a config that has a `[web]` table
- **THEN** it prints an error that names `[web]`, says to remove the table or to use an `rslbot` built with `web`, exits with status 2 and listens on no address

#### Scenario: Both tables, neither module
- **WHEN** an `rslbot` built with neither module is started with a config that has both tables
- **THEN** the error names `[web]` and `[xmpp]`

#### Scenario: Not an unknown key
- **WHEN** an `rslbot` built without `xmpp` is started with a config that has an `[xmpp]` table
- **THEN** the error does not call `xmpp` an unknown key

#### Scenario: The table is not looked into
- **WHEN** an `rslbot` built without `web` is started with a config whose `[web]` table has `listen = 8080`
- **THEN** the error is about the missing module and not about `web.listen`

#### Scenario: The other module is built in
- **WHEN** an `rslbot` built with `web` and without `xmpp` is started with a config that has both tables
- **THEN** the error names `[xmpp]` only

#### Scenario: No such table
- **WHEN** an `rslbot` built with neither module is started with a config that has no `[web]` and no `[xmpp]` table
- **THEN** it accepts the config

#### Scenario: Default build
- **WHEN** a default build of `rslbot` is started with a config that has both tables
- **THEN** it reads and checks both tables as before
