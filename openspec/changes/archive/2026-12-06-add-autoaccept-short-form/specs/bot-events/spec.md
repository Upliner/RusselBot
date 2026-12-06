## MODIFIED Requirements

### Requirement: Whose movement it was
A `moved` event SHALL carry `by`, a `SentBy`: `operator` for a command of the operator or a module, `rlv` for a forced RLV command, `handler` for a command of a handler, `bot` for what the bot does by itself. With `handler` it SHALL name the handler, and with `rlv` the sender of the forced command.

#### Scenario: Whose command
- **WHEN** an object the avatar owns says `@unsit=force` to its owner and the stand is handed to the simulator
- **THEN** a `moved:stand` event fires with `by` as `rlv`, naming that object as the sender

#### Scenario: A handler's own
- **WHEN** the handler that holds the placement gives `sit <uuid>`
- **THEN** a `moved:sit` event fires with `by` as `handler`, naming that handler

#### Scenario: The operator through a module
- **WHEN** an owner sends `stand` to the XMPP gateway's control address and the stand is handed to the simulator
- **THEN** a `moved:stand` event fires with `by` as `operator`

#### Scenario: An offer the rules accept
- **WHEN** the rule for `tp` is `all`, Jane Doe offers the avatar a teleport, and the acceptance is handed to the simulator
- **THEN** a `moved:tp` event fires with `by` as `handler`, naming `accept-tp`

#### Scenario: An offer accepted for RLV
- **WHEN** a collar holds `accepttp`, Jane Doe offers the avatar a teleport, and the acceptance is handed to the simulator
- **THEN** a `moved:tp` event fires with `by` as `bot`
