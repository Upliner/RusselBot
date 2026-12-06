## MODIFIED Requirements

### Requirement: An action pays nothing
`accept` in an action SHALL NOT pay. An invitation into a group that costs L$ to join SHALL be refused as `accept group` without `--pay` is (see `permission-requests`, "Invitations with a fee are not accepted by themselves"), and SHALL go on waiting. `pay`, `prices` and `payees` SHALL NOT be commands of an action, whatever event the handler is for: each SHALL be answered with an error when the action is set, as "Commands an action may use" says.

#### Scenario: An invitation with a fee
- **WHEN** the handler `clubs` is for `request:group` with the action `accept $ev`, and Jane Doe invites the avatar into a group that costs L$250 to join
- **THEN** the avatar does not join, nothing is paid, the invitation waits, and the operator log names `clubs` and the fee

#### Scenario: Free invitations only
- **WHEN** `clubs` has the test `$ev.fee == 0` and the same invitation arrives
- **THEN** `clubs` does not act on it

#### Scenario: Money back
- **WHEN** `handler refund event money:received` was run and `handler refund action pay $ev.amount avatar $ev.party.Avatar` is run
- **THEN** the command is answered with an error naming `pay` and the commands an action may use
