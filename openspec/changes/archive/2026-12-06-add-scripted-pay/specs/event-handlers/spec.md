## RENAMED Requirements

- FROM: `### Requirement: An action pays nothing`
- TO: `### Requirement: An accepted invitation pays no fee`

## MODIFIED Requirements

### Requirement: Commands an action may use
An action SHALL use only `im` (see `message-send`); `say`, `shout` and `whisper` (see "Chat in an action"); `group chat` (see "Group chat in an action"); `accept` and `decline` with a request (see "Answering a request"); `pay` (see "Pay in an action"); and the forms `pause start` and `pause reset` of `handler` on a handler of its own family. Any other command, any other form of `group`, `handler` on another family and any other form of `handler` SHALL be answered with an error when the action is set. A handler for a `sent` event whose action uses `im`, `say`, `shout`, `whisper` or `group chat` SHALL be refused by `enable`, since what it sent would fire it, or another handler for a `sent` event, again. A handler for a `money` event other than `money:received`, the family `money` among them, whose action uses `pay` SHALL be refused by `enable`, since its payment would fire it, or another such handler, again.

#### Scenario: Not for an action
- **WHEN** `handler greet action tp 128 128 25` is run
- **THEN** the command is answered with an error naming `tp` and the commands an action may use

#### Scenario: Another family
- **WHEN** `handler greet action handler other pause reset` is run
- **THEN** the command is answered with an error saying that an action reaches its own family only

#### Scenario: Its own family
- **WHEN** `handler greet:seen action handler greet pause start $ev.to` is run
- **THEN** the action is accepted

#### Scenario: A message for every message
- **WHEN** the handler `echo` is for `sent:im`, has the action `im $ev.to again`, and `handler echo enable` is run
- **THEN** the command is answered with an error saying that a handler for `sent` sends no instant message

#### Scenario: Answer and message
- **WHEN** the startup script has `handler tp action "` followed by the lines `accept $ev`, `try im $ev.sender coming` and `"`
- **THEN** the action has two commands, the second marked with `try`

#### Scenario: A line for every line
- **WHEN** the handler `echo` is for `sent:chat`, has the action `say again`, and `handler echo enable` is run
- **THEN** the command is answered with an error saying that a handler for `sent` says nothing

#### Scenario: From one sent event to the other
- **WHEN** the handler `relay` is for `sent:im`, has the action `say $ev.text`, and `handler relay enable` is run
- **THEN** the command is answered with an error saying that a handler for `sent` says nothing

#### Scenario: Another form of group
- **WHEN** `handler club action group leave $ev.group` is run
- **THEN** the command is answered with an error naming `group leave` and the commands an action may use

#### Scenario: A line in a group for every line
- **WHEN** the handler `echo` is for `sent:group`, has the action `group chat $ev.to again`, and `handler echo enable` is run
- **THEN** the command is answered with an error saying that a handler for `sent` says nothing

#### Scenario: A payment for every payment
- **WHEN** the handler `echo` is for `money:paid`, has the action `pay 1 avatar $ev.party.Avatar`, and `handler echo enable` is run
- **THEN** the command is answered with an error saying that only a handler for `money:received` pays among the handlers for `money`

#### Scenario: The family of money
- **WHEN** the handler `all` is for `money`, has the filter test `$ev.kind == received` and the action `pay $ev.amount avatar $ev.party.Avatar`, and `handler all enable` is run
- **THEN** the command is answered with the same error, and the same handler made for `money:received` is enabled

#### Scenario: Prices are not for an action
- **WHEN** `handler tips action prices $ev.object` is run
- **THEN** the command is answered with an error naming `prices` and the commands an action may use

### Requirement: An accepted invitation pays no fee
`accept` in an action SHALL NOT pay. An invitation into a group that costs L$ to join SHALL be refused as `accept group` without `--pay` is (see `permission-requests`, "Invitations with a fee are not accepted by themselves"), and SHALL go on waiting, whether or not `payments.perms` lists `handler`. `prices` and `payees` SHALL NOT be commands of an action: each SHALL be answered with an error when the action is set, as "Commands an action may use" says.

#### Scenario: An invitation with a fee
- **WHEN** the handler `clubs` is for `request:group` with the action `accept $ev`, and Jane Doe invites the avatar into a group that costs L$250 to join
- **THEN** the avatar does not join, nothing is paid, the invitation waits, and the operator log names `clubs` and the fee

#### Scenario: Free invitations only
- **WHEN** `clubs` has the test `$ev.fee == 0` and the same invitation arrives
- **THEN** `clubs` does not act on it

#### Scenario: Money back
- **WHEN** `handler refund event money:received` was run and `handler refund action pay $ev.amount avatar $ev.party.Avatar` is run
- **THEN** the action is accepted, as "Pay in an action" says

### Requirement: What an action causes
An event that a command of an action causes SHALL be handed to no handler of this capability, `sent` events and the `money` event of an action's payment excepted. A `sent` event of an action's command SHALL carry `by` as `handler`. The `moved` and `state` events that a command of an action causes SHALL fire as `bot-events` says, a `moved` event with `by` as `handler` and the handler's name. The `money` event of a payment that a `pay` of an action sent SHALL fire as `bot-events` says, with `by` as `handler`.

#### Scenario: A handler's own message
- **WHEN** `greet` answers Jane Doe with an instant message and `greet:pause` is for `sent:im`
- **THEN** `greet:pause` is handed the `sent:im` event of that answer

#### Scenario: An accepted teleport offer
- **WHEN** the handler `tp` accepts Jane Doe's teleport offer with `accept $ev` and the acceptance is handed to the simulator
- **THEN** a `moved:tp` event fires with `by` as `handler`, naming `tp`

#### Scenario: A handler's own payment
- **WHEN** `refund` pays Jane Doe her L$50 back, the grid confirms it, and `ledger` is for `money:paid` with the action `im "Rig Owner" $ev.text`
- **THEN** `ledger` is handed the `money:paid` event of that payment, whose `by` is `handler`, and `refund`, which is for `money:received`, is not handed it

## ADDED Requirements

### Requirement: Pay in an action
`pay AMOUNT avatar AVATAR` and `pay AMOUNT object OBJECT` in an action SHALL pay as the `pay` command of `payments` does, for the interface `handler`, with every check and answer that capability gives. AMOUNT, AVATAR and OBJECT SHALL each be one word. Any other form SHALL be answered with an error that shows both forms when the action is set.

#### Scenario: Money back to the payer
- **WHEN** `payments.perms` lists `handler`, the handler `refund` for `money:received` has the action `pay $ev.amount avatar $ev.party.Avatar`, and Jane Doe pays the avatar L$50
- **THEN** Jane Doe is paid L$50, and the transaction log has a `received` and a `paid` record

#### Scenario: Passed on
- **WHEN** the handler `forward` for `money:received` has the action `pay $ev.amount avatar "Rig Owner"` and Jane Doe pays the avatar L$50
- **THEN** Rig Owner is paid L$50

#### Scenario: A name in two words
- **WHEN** `handler forward action pay 10 avatar Rig Owner` is run
- **THEN** the command is answered with an error showing `pay AMOUNT avatar AVATAR` and `pay AMOUNT object OBJECT`

#### Scenario: Handlers may not pay
- **WHEN** `payments.perms` is `["ctl"]` and `refund` fires for Jane Doe's payment
- **THEN** nothing is paid, the action has failed, and the operator log names `refund`, the command and `handler`

#### Scenario: Not on the whitelist
- **WHEN** `payments.whitelist` holds `Rig Owner` only and `refund` fires for Jane Doe's payment
- **THEN** nothing is paid, and the operator log names `refund` and the whitelist

### Requirement: The amount of an action's payment
AMOUNT SHALL be written in digits, as `payments`, "Amounts", has it, or be a `$` value of the type `amount`. A written amount that is no such number SHALL be answered with an error when the action is set, and a value of another type SHALL be refused by `enable`. A value of 0 SHALL be refused when the command is carried out, as the `pay` command refuses that amount.

#### Scenario: The sum received
- **WHEN** `refund` has the action `pay $ev.amount avatar $ev.party.Avatar` and Jane Doe pays the avatar L$7
- **THEN** Jane Doe is paid L$7

#### Scenario: A parameter
- **WHEN** `tip` has the parameter `sum` of the type `amount` with the value `25` and the action `pay $params.sum avatar "Rig Owner"`
- **THEN** `enable` succeeds and a firing pays Rig Owner L$25

#### Scenario: A number is no amount
- **WHEN** `tip` has the parameter `sum` of the type `int` and the same action, and `handler tip enable` is run
- **THEN** the command is answered with an error naming `int` and `amount`

#### Scenario: Written in words
- **WHEN** `handler tip action pay ten avatar "Rig Owner"` is run
- **THEN** the command is answered with an error naming `ten`

#### Scenario: Nothing to pay
- **WHEN** the handler `fees` for `request:group` has the action `pay $ev.fee avatar $ev.sender` and Jane Doe invites the avatar into a group that costs nothing to join
- **THEN** the `pay` is refused naming the amount `0`, nothing is paid, and the action has failed

### Requirement: The payee of an action's payment
AVATAR SHALL be written out, as `im` in an action takes its recipient, or be a value that is an `Avatar`. OBJECT SHALL be a UUID written out or a value that is an `Object`. A value of another type SHALL be refused by `enable`, and an `Object` that has no UUID SHALL give the firing up as an absent value does (see "An absent value in a firing").

#### Scenario: An avatar by name
- **WHEN** `forward` has the action `pay $ev.amount avatar rig.owner` and fires
- **THEN** the avatar the grid knows as `Rig Owner` is paid

#### Scenario: An avatar or a group is no avatar
- **WHEN** `refund` for `money:received` has the action `pay $ev.amount avatar $ev.party` and `handler refund enable` is run
- **THEN** the command is answered with an error naming `Avatar | Group` and `Avatar`

#### Scenario: A UUID is no avatar
- **WHEN** `refund` has the action `pay $ev.amount avatar $ev.party.uuid` and `handler refund enable` is run
- **THEN** the command is answered with an error naming `uuid` and `Avatar`

#### Scenario: The object that asked
- **WHEN** the handler `jar` for `im:object` has the test `$ev.text == "tip me"` and the action `pay 10 object $ev.sender`, and a tip jar nearby sends the avatar that instant message
- **THEN** the tip jar is paid L$10

#### Scenario: An object that does not say which it is
- **WHEN** the same handler fires for an instant message that does not give its object's UUID
- **THEN** nothing is paid, and the operator log names `jar` and `$ev.sender`

#### Scenario: An object by name
- **WHEN** `handler jar action pay 10 object "Tip Jar"` is run
- **THEN** the command is answered with an error saying that an object is given by its UUID

### Requirement: The description of an action's payment
A word `-d` or `--desc` written out after AVATAR SHALL start a description: the words after it, each written out or a `$` value of the type `string`, joined with single spaces and held to `payments`, "Description of a payment to an avatar". A value SHALL NOT be read as that option. `-d` after OBJECT, `-d` with no word after it and any other word after AVATAR SHALL be answered with an error when the action is set.

#### Scenario: With a description
- **WHEN** `forward` has the action `pay $ev.amount avatar "Rig Owner" -d passed on: $ev.text` and Jane Doe pays the avatar L$5 with the description `for the hat`
- **THEN** Rig Owner is paid L$5 with the description `passed on: Jane Doe paid you L$5: for the hat`

#### Scenario: A value in the option's place
- **WHEN** `handler forward action pay 5 avatar "Rig Owner" $params.note` is run
- **THEN** the command is answered with an error showing the forms, whatever `note` holds

#### Scenario: A value that reads like the option
- **WHEN** `forward` has the parameter `note` of the type `string` with the value `-d` and the action `pay 5 avatar "Rig Owner" -d $params.note $ev.text`
- **THEN** the description starts with `-d` and the text follows it

#### Scenario: Too long
- **WHEN** the description comes to 128 bytes when `forward` fires
- **THEN** the `pay` is refused naming 127 bytes, nothing is paid, and the action has failed

#### Scenario: Blocked by RLV
- **WHEN** a collar holds `sendim` and `forward` fires
- **THEN** Rig Owner is paid without the description, the action goes on, and the line of the operator log that says the payment was sent says that RLV held the description back

### Requirement: An action waits for its payment
A `pay` of an action SHALL be answered as `payments` answers the command: when the grid has reported the payment, or 15 seconds after it was sent, and after any wait for its turn (see `payments`, "A handler's payment waits its turn"). The action SHALL go on when the payment was made. A payment the grid refuses or does not confirm SHALL be a refused command.

#### Scenario: Thanks after the payment
- **WHEN** `refund` has the commands `pay $ev.amount avatar $ev.party.Avatar` and `im $ev.party.Avatar "Your money is back"`, and the grid confirms the payment a second after it was sent
- **THEN** the instant message goes out after the confirmation and not before

#### Scenario: Refused by the grid
- **WHEN** the grid reports that the payment of `refund` failed
- **THEN** the instant message does not go out, the action has failed, and the operator log names `refund` and the grid's reason

#### Scenario: Not confirmed
- **WHEN** the grid reports nothing about the payment of `refund`
- **THEN** the action has failed 15 seconds after the payment was sent, no pause starts, and a `money:unconfirmed` event has fired

#### Scenario: Under try
- **WHEN** the first command is `try pay $ev.amount avatar $ev.party.Avatar` and the grid refuses the payment
- **THEN** the instant message goes out and the action has succeeded

#### Scenario: Two payments in one action
- **WHEN** the handler `split` has the commands `pay 30 avatar "Rig Owner"` and `pay 20 avatar "Rig Alt"`
- **THEN** the second payment is sent when the first has been answered, and neither waits for the other's turn
