## MODIFIED Requirements

### Requirement: A request that no longer waits
When the turn of a firing for a `request` event comes and its request no longer waits, the bot SHALL drop the firing before it looks at the pause: it SHALL NOT carry out the action, start a pause, count the firing towards the rate limit or write a line to the operator log. The handlers of the auto-accept rules (see `permission-requests`, "Auto-accept rules") SHALL be handlers like any other, and SHALL have their turn in the order in which the handlers were made.

#### Scenario: Accepted by the rules first
- **WHEN** the rule for `tp` was made `all` before the handler `note` was made, `note` is for `request:tp` with the action `im $ev.sender "one moment"`, and Jane Doe offers the avatar a teleport
- **THEN** `accept-tp` accepts the offer, `note` sends nothing, and the operator log has no line of `note`

#### Scenario: Two handlers for one request
- **WHEN** the handlers `first` and `second` are both for `request:friend` with the action `accept $ev`, and Jane Doe offers friendship
- **THEN** `first` accepts the offer, and `second` neither acts nor writes a line

#### Scenario: Answered while the action runs
- **WHEN** the handler `tp` has the action `im $ev.sender "on my way"` followed by `accept $ev`, and the operator declines the offer before the `accept` is carried out
- **THEN** the `accept` is refused as that of a request that does not wait, and the operator log names `tp` and the reason

#### Scenario: Made before the rule
- **WHEN** `note` was made before `rslbot ctl perms autoaccept tp all` was first run, and Jane Doe offers the avatar a teleport
- **THEN** `note` sends `one moment`, and `accept-tp` then accepts the offer
