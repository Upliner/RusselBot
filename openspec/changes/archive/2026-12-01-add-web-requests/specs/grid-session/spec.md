# Spec Delta

## MODIFIED Requirements

### Requirement: Detect session loss
The bot SHALL treat the session as lost, and report this to the reconciler with the cause, when any of these happens: the simulator kicks the avatar; the simulator reports the avatar logged out; the current simulator tells the bot it is closing the connection; nothing is received from the current simulator for 60 seconds; a reliable packet remains unacknowledged after all retransmissions; the simulator's event channel reports that the session no longer exists, or cannot be reached for 60 seconds. A request to the event channel that ends with nothing to report SHALL count as the channel reached, as a viewer takes it: one that the bot's own time limit ends, one answered with HTTP 502, and one that the simulator held for at least 10 seconds and then answered with HTTP 499, 500, 503 or 504 or ended by closing the connection. After a session is lost the bot SHALL stop sending to that simulator.

#### Scenario: Kicked by an administrator
- **WHEN** an administrator kicks the avatar
- **THEN** the bot reports the session as lost within 5 seconds, including the kick reason

#### Scenario: Simulator process dies
- **WHEN** the simulator stops responding without any goodbye
- **THEN** the bot reports the session as lost no later than 60 seconds after the last packet it received

#### Scenario: Event channel gone while UDP still flows
- **WHEN** the simulator's event channel answers that the session does not exist while packets still arrive
- **THEN** the bot reports the session as lost

#### Scenario: Quiet region whose event channel closes its requests
- **WHEN** nothing happens in the region for five minutes and the simulator ends every request to its event channel after 30 seconds, by closing the connection or with HTTP 500
- **THEN** the session is not reported as lost

#### Scenario: Event channel that fails at once
- **WHEN** every request to the event channel is answered with HTTP 500 within a second, for 60 seconds, while packets still arrive
- **THEN** the bot reports the session as lost
