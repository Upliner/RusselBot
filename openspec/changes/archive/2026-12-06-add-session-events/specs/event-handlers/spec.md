## MODIFIED Requirements

### Requirement: What an action causes
An event that a command of an action causes SHALL be handed to no handler of this capability, `sent` events, the `money` event of an action's payment and the `dialog_closed` event of an action's answer excepted. A `sent` event of an action's command SHALL carry `by` as `handler`. The `moved` and `state` events that a command of an action causes SHALL fire as `bot-events` says, a `moved` event with `by` as `handler` and the handler's name; so SHALL the `session`, `region`, `teleport`, `sit`, `attachment` and `friend` events and `alert` (see `bot-events`, "The avatar's own events fire whatever caused them"). The `money` event of a payment that a `pay` of an action sent SHALL fire as `bot-events` says, with `by` as `handler`. The `dialog_closed` event of a dialog that a command of an action answered or ignored SHALL fire as `bot-events` says, with `by` as `handler`.

#### Scenario: A handler's own message
- **WHEN** `greet` answers Jane Doe with an instant message and `greet:pause` is for `sent:im`
- **THEN** `greet:pause` is handed the `sent:im` event of that answer

#### Scenario: An accepted teleport offer
- **WHEN** the handler `tp` accepts Jane Doe's teleport offer with `accept $ev` and the acceptance is handed to the simulator
- **THEN** a `moved:tp` event fires with `by` as `handler`, naming `tp`

#### Scenario: A handler's own payment
- **WHEN** `refund` pays Jane Doe her L$50 back, the grid confirms it, and `ledger` is for `money:paid` with the action `im "Rig Owner" $ev.text`
- **THEN** `ledger` is handed the `money:paid` event of that payment, whose `by` is `handler`, and `refund`, which is for `money:received`, is not handed it

#### Scenario: A handler's own answer
- **WHEN** `seat` answers dialog 6 with `dialog answer $ev Yes`, and `told` is for `dialog_closed:answered` with the action `im "Rig Owner" $ev.answer`
- **THEN** `told` is handed the `dialog_closed:answered` event of that answer, whose `by` is `handler`, and Rig Owner receives `Yes`

#### Scenario: An arrival a handler caused
- **WHEN** the handler `tp` accepts Jane Doe's teleport offer with `accept $ev`, the avatar arrives in `Home`, and `arrived` is for `region:entered` with the action `im "Rig Owner" $ev.region`
- **THEN** `arrived` is handed the `region:entered` event, and Rig Owner receives `Home`
