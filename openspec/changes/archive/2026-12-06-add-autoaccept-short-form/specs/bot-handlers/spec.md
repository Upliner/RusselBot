## MODIFIED Requirements

### Requirement: The handlers of a bot
A bot SHALL be made with a list of handlers and SHALL keep them, in the order of that list, for as long as it runs. No handler SHALL be added or removed while it runs. `rslbot` SHALL make its bot with the handlers that carry out `event-handlers`, `im-autoreply` and the auto-accept rules of `permission-requests`, which are one handler of this capability, and with the handler that holds the placement as `placement-persist` and `presence-reconciler` say.

#### Scenario: The program's handlers
- **WHEN** `rslbot` is started and `rslbot ctl handler list` is run
- **THEN** the command is answered by the handlers of `event-handlers`

#### Scenario: A bot without handlers
- **WHEN** a bot is made with an empty list of handlers and is given the command `handler list`
- **THEN** the command is answered with an error naming `handler`

#### Scenario: The placement is a handler
- **WHEN** `rslbot` is started and `rslbot ctl persist cur stand` is run while the avatar is in a region
- **THEN** the handler that holds the placement answers it, with the answer `placement-persist` gives

#### Scenario: A bot without the placement
- **WHEN** a bot is made with an empty list of handlers and its config names a region and a seat
- **THEN** it logs in asking for the configured place, neither teleports nor sits the avatar by itself, and answers `persist` with an error naming `persist`

#### Scenario: The rules are a handler's
- **WHEN** `rslbot` is started and `rslbot ctl perms autoaccept tp "Jane Doe"` is run
- **THEN** the handlers of `event-handlers` answer it, with the answer `permission-requests` gives

#### Scenario: A request the rules accept
- **WHEN** the rule for `anim` is `all` and a dance ball's script asks for permission to trigger animations
- **THEN** the handlers of `event-handlers` are handed the `request:script` event, and for their handler `accept-script` give the bot the `accept` command that names the request by its number

#### Scenario: A bot without the rules
- **WHEN** a bot is made with an empty list of handlers, its config's `perms` table makes the rule for `tp` `all`, and Jane Doe offers the avatar a teleport
- **THEN** the offer waits, `perms waiting` lists it and `accept tp` accepts it, and `perms autoaccept` and `perms status` are answered with an error naming `perms`

#### Scenario: RLV without the rules
- **WHEN** a bot is made with an empty list of handlers, a collar holds `acceptpermission`, and the collar's script asks for permission to take controls
- **THEN** the bot grants it
