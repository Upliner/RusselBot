## ADDED Requirements

### Requirement: Whose payment a money event is
A `money` event of a payment of the bot SHALL carry `by`, a `SentBy`: `handler` for a payment a handler gave, and `operator` for one given through `ctl`, `xmpp` or `web`, the fee of a group the avatar joins on such a command among them. On every other `money` event `by` SHALL be absent, a `money:spent` that confirms a payment late among them.

#### Scenario: The operator's payment
- **WHEN** `rslbot ctl pay 25 avatar "Jane Doe"` is run and the grid confirms the payment
- **THEN** the `money:paid` event's `by` is `operator`

#### Scenario: A handler's payment
- **WHEN** the handler `refund` of `event-handlers` pays Jane Doe L$50 and the grid confirms the payment
- **THEN** the `money:paid` event's `by` is `handler`

#### Scenario: A handler's payment that fails
- **WHEN** the grid reports that the payment of `refund` failed
- **THEN** the `money:failed` event's `by` is `handler`

#### Scenario: Money that came in
- **WHEN** Jane Doe pays the avatar L$50 and a handler for `money` has the filter test `$ev.by != handler`
- **THEN** the `money:received` event's `by` is absent and the test does not hold

#### Scenario: Confirmed late
- **WHEN** a payment of a handler is not confirmed within 15 seconds and the grid confirms it a minute later
- **THEN** the `money:unconfirmed` event's `by` is `handler` and the `money:spent` event's `by` is absent

#### Scenario: The operator's payments only
- **WHEN** a handler for `money:paid` has the filter test `$ev.by == operator`
- **THEN** the test holds for the operator's payment and not for the payment of `refund`

#### Scenario: A failed payment of a viewer
- **WHEN** the grid reports as failed a payment that a viewer made on the same account
- **THEN** the `money:failed` event's `by` is absent
