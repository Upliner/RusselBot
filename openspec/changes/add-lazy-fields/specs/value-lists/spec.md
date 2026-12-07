## MODIFIED Requirements

### Requirement: A list an enabled handler names
`list NAME delete` SHALL remove the list. While an enabled handler has a filter test that names the list, `delete` and a `type` that would change its type SHALL be answered with an error naming the handler and `handler NAME disable`. `add`, `remove` and `clear` SHALL work at any time, and a filter SHALL read the list as it is when the test on it is read: when the event arrives, or later where the filter waits for a lookup first (see `event-handlers`, "A filter that waits").

#### Scenario: Deleted
- **WHEN** no enabled handler names the list `trusted` and `rslbot ctl list trusted delete` is run
- **THEN** `rslbot ctl list trusted show` exits with status 1 after it

#### Scenario: In use
- **WHEN** the enabled handler `tp` has the test `$ev.sender in trusted` and `rslbot ctl list trusted delete` is run
- **THEN** the command exits with status 1 with a text that names `tp` and `handler tp disable`, and the list is kept

#### Scenario: Changed while in use
- **WHEN** the enabled handler `tp` has the test `$ev.sender in trusted`, `rslbot ctl list trusted add "John Roe"` is run, and John Roe then offers the avatar a teleport
- **THEN** the test holds for his offer
