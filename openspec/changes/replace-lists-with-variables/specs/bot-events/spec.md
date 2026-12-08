## MODIFIED Requirements

### Requirement: What a request waited for
What a `request` event waited for before it fired and did not get, the names of an avatar it carries, the owner of its object or the name of its experience, SHALL count as a lookup that failed for the event (see "A value is looked up once for an event"), with the reason that the request waited for it and it did not come. A group's name, which a request does not wait for, SHALL NOT.

#### Scenario: What a request did not get
- **WHEN** the parameter `trusted` holds `Jane Doe` by name, a handler for `request:inventory` has the test `$ev.sender.person in $params.trusted`, and an object the simulator says Jane Doe owns offers the avatar a notecard while the grid does not give her name in the time the request waits
- **THEN** the grid is not asked for her name again, and the test does not hold
