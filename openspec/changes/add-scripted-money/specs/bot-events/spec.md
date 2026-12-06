## MODIFIED Requirements

### Requirement: Event names
An event's name SHALL be a path of words joined with `:`, from its family to its most specific type. The events of this capability are `im:avatar`, `im:object`, `im:system`, `chat:whisper`, `chat:say`, `chat:shout`, `chat:debug`, `chat:region`, `chat:owner`, `chat:direct`, `group:chat`, `group:notice`, `sent:im`, `sent:chat`, `sent:group`, `state`, `moved:tp`, `moved:sit`, `moved:stand`, `teleport:arrived`, `teleport:failed`, `placement`, `placed`, `request:tp`, `request:tprequest`, `request:friend`, `request:inventory`, `request:group`, `request:script`, `request:experience`, `money:received`, `money:spent`, `money:paid`, `money:failed` and `money:unconfirmed`. A name that is the beginning of others, `im`, `chat`, `group`, `sent`, `moved`, `teleport`, `request` or `money`, SHALL stand for every event whose name starts with it and a `:`. No other name SHALL be an event. The `handler` command (see `event-handlers`) SHALL accept `im`, `chat`, `group`, `sent`, `request`, `money` and the names they stand for, and `placed`; the other names are for the handlers of `bot-handlers` only.

#### Scenario: A family
- **WHEN** a handler is made for the event `im`
- **THEN** it is handed `im:avatar`, `im:object` and `im:system` events

#### Scenario: A subtype
- **WHEN** a handler is made for the event `im:avatar` and a scripted object sends the avatar an instant message
- **THEN** the handler is not handed that event

#### Scenario: Not an event yet
- **WHEN** `rslbot ctl handler x event session:login` is run
- **THEN** the command exits with status 1 with a text that lists the events

#### Scenario: Requests are not for the handler command
- **WHEN** `rslbot ctl handler x event request:money` is run, which names no event
- **THEN** the command exits with status 1 with a text that lists the events, the seven `request` events among them

#### Scenario: Requests are for the handler command
- **WHEN** `rslbot ctl handler x event request:tp` and `rslbot ctl handler y event request` are run
- **THEN** each exits with status 0, `x` is handed teleport offers only, and `y` every request that begins to wait

#### Scenario: State is not for the handler command
- **WHEN** `rslbot ctl handler x event state` is run
- **THEN** the command exits with status 1 with a text that lists the events, and `state` is not among them

#### Scenario: Placed is for the handler command
- **WHEN** `rslbot ctl handler back event placed` is run
- **THEN** the command exits with status 0 and the handler `back` is made for `placed`

#### Scenario: Movements are not for the handler command
- **WHEN** `rslbot ctl handler x event moved:tp` and `rslbot ctl handler x event placement` are run
- **THEN** each exits with status 1 with a text that lists the events, `placed` among them and neither `moved` nor `placement`

#### Scenario: Chat is for the handler command
- **WHEN** `rslbot ctl handler x event chat:say` and `rslbot ctl handler y event chat` are run
- **THEN** each exits with status 0, `x` is handed what is said at normal volume only, and `y` every line of local chat that fires an event

#### Scenario: Group messages are for the handler command
- **WHEN** `rslbot ctl handler x event group:notice` and `rslbot ctl handler y event group` are run
- **THEN** each exits with status 0, `x` is handed group notices only, and `y` the lines of group chat as well

#### Scenario: Money is for the handler command
- **WHEN** `rslbot ctl handler x event money:received` and `rslbot ctl handler y event money` are run
- **THEN** each exits with status 0, `x` is handed what the avatar is paid only, and `y` every transaction that fires an event

### Requirement: Enum types
A closed set of names SHALL be a type with a name of its own, and its written form SHALL be the bare name. `EntityKind` SHALL hold `avatar`, `object`, `group` and `system`. `SentBy` SHALL hold `operator`, `handler`, `rlv` and `bot`; a `sent:im` event gives `operator` or `handler`, and a `moved` event any of the four. `RequestKind` SHALL hold the kinds of `permission-requests`, "Kinds of request", and `multiple`. `ItemType` SHALL hold the names `inventory-list` gives the types of items and folders, `other` among them. `TransactionKind` SHALL hold the kinds of `transaction-log`, "Kinds of transaction": `paid`, `unconfirmed`, `failed`, `received` and `spent`. A name outside the set SHALL NOT read as a value of the type.

#### Scenario: A name of the set
- **WHEN** a handler for `sent:im` gets the filter test `$ev.by == operator`
- **THEN** the test is accepted

#### Scenario: A name outside the set
- **WHEN** a handler for `sent:im` gets the filter test `$ev.by == owner` and is enabled
- **THEN** `enable` is answered with an error naming `owner` and `SentBy`

#### Scenario: A kind of request
- **WHEN** a handler for `request:script` gets the filter test `$ev.kind == anim` and a script asks for permission to trigger animations
- **THEN** the test holds, and it does not hold for a script that asks for that and for the controls in one request, whose `kind` is `multiple`

#### Scenario: A type of item
- **WHEN** a handler for `request:inventory` gets the filter test `$ev.item.type == notecard` and Jane Doe gives the avatar a notecard
- **THEN** the test holds

#### Scenario: A kind of transaction
- **WHEN** a handler for `money` gets the filter test `$ev.kind == received` and Jane Doe pays the avatar L$50
- **THEN** the test holds, and with `$ev.kind == refunded` the handler's `enable` is answered with an error naming `refunded` and `TransactionKind`

## ADDED Requirements

### Requirement: Money events
The bot SHALL fire one `money` event for every transaction it records (see `transaction-log`), with or without a `[payments]` table: `money:received`, `money:spent`, `money:paid`, `money:failed` or `money:unconfirmed`, as the record's kind is. It SHALL fire when the bot learns the outcome, without waiting for the record's names, and its `time` SHALL be the record's.

#### Scenario: Payment received
- **WHEN** Jane Doe pays the bot's avatar L$50
- **THEN** one `money:received` event fires, before the grid has answered the lookup of her display name

#### Scenario: The bot's payment
- **WHEN** `rslbot ctl pay 25 avatar "Jane Doe"` is run and the grid confirms the payment
- **THEN** exactly one `money` event fires, and it is `money:paid`

#### Scenario: Refused by the grid
- **WHEN** the same command is sent and the grid reports that the payment failed
- **THEN** one `money:failed` event fires

#### Scenario: Not confirmed, then confirmed late
- **WHEN** a payment of L$25 is not confirmed within 15 seconds, and the grid confirms it a minute later
- **THEN** a `money:unconfirmed` event fires when the wait ends, and a `money:spent` event when the report comes

#### Scenario: Spent from a viewer
- **WHEN** the grid reports that the avatar paid L$10 for an upload that a viewer made on the same account
- **THEN** one `money:spent` event fires

#### Scenario: Payments switched off
- **WHEN** the config has no `[payments]` table and Jane Doe pays the avatar L$50
- **THEN** one `money:received` event fires all the same

#### Scenario: A group's fee
- **WHEN** the bot joins `Builders` for L$250 on the operator's command and the grid reports the fee as paid
- **THEN** exactly one `money:paid` event fires for it

### Requirement: Transactions that fire no event
The bot SHALL fire no `money` event for what `transaction-log` does not record: a report that carries a balance and no transaction, a report the grid sends a second time, and a payment that is refused before it is sent. It SHALL fire none for a row it reads back from the transactions file, nor for a payment it records as `unconfirmed` because the bot stops.

#### Scenario: Balance only
- **WHEN** the grid answers the bot's request for the balance
- **THEN** no `money` event fires

#### Scenario: Reported twice
- **WHEN** the grid reports that Jane Doe paid the avatar L$50 and sends the same report again with the same transaction id
- **THEN** one `money:received` event fires

#### Scenario: Refused before it was sent
- **WHEN** a `pay` command is refused for the limit
- **THEN** no `money` event fires

#### Scenario: Rows of the file
- **WHEN** the bot starts with a transactions file that holds a `received` row of an hour ago, and a handler for `money` is enabled by the startup script
- **THEN** the handler is handed no event for that row

#### Scenario: Stopped while a payment waits
- **WHEN** the bot is stopped two seconds after it sent a payment that the grid has not confirmed
- **THEN** the payment is recorded as `unconfirmed` and no `money:unconfirmed` event fires

### Requirement: What a money event carries
Every `money` event SHALL carry `kind`, a `TransactionKind`: the record's kind, which is the last word of the event's name; `amount`, an `amount`; `balance`, an `int` that is absent when the record has no balance; `text`, a `string`: the record's text; and `code`, an `int`: the grid's number for the kind of transaction, the record's `type`. The five events SHALL have the same fields.

#### Scenario: Payment with a description
- **WHEN** Jane Doe pays the avatar L$5 with the description `for the hat`, leaving it L$1005
- **THEN** the event's `kind` is `received`, its `amount` is 5, its `balance` is 1005, its `text` is `Jane Doe paid you L$5: for the hat` and its `code` is 5001

#### Scenario: No balance
- **WHEN** a payment of L$25 is not confirmed, and a handler for `money` has the filter test `$ev.balance < 100`
- **THEN** the `money:unconfirmed` event's `balance` is absent and the test does not hold

#### Scenario: A sum to compare
- **WHEN** a handler for `money:received` has the filter test `$ev.amount >= 100`, and Jane Doe pays the avatar L$50 and then L$100
- **THEN** the test holds for the second payment only

#### Scenario: The kind in a family
- **WHEN** a handler for `money` has the filter test `$ev.kind != failed`
- **THEN** the test holds for a payment the avatar received and does not hold for a payment the grid refused

#### Scenario: A group's fee by its number
- **WHEN** a handler for `money:paid` has the filter test `$ev.code == 1004` and the bot joins `Builders` for L$250
- **THEN** the test holds, and it does not hold for a payment to Jane Doe

### Requirement: The other party of a transaction
A `money` event SHALL carry `party`, an `Avatar` or a `Group`: the record's other party, the owner for a payment to an object, and absent when the record names none. Its `kind` SHALL say which of the two it is, and a member's name in a path, `Avatar` or `Group`, SHALL narrow it, as "Whom a sent event went to" says of `to`.

#### Scenario: An avatar that paid
- **WHEN** Jane Doe pays the avatar L$50
- **THEN** the event's `party.kind` is `avatar` and its `party.uuid` is Jane Doe's UUID

#### Scenario: A payout from an object
- **WHEN** an object of Jane Doe pays the avatar L$10
- **THEN** the event's `party` is Jane Doe and its `object` is absent

#### Scenario: A group
- **WHEN** the bot joins `Builders` for L$250 and the grid reports the fee
- **THEN** the event's `party.kind` is `group`, its `party.uuid` is the group's UUID and its `party.Avatar` is absent

#### Scenario: A friend's payment
- **WHEN** a handler for `money:received` has the filter test `$ev.party in $friends`, and Jane Doe, a friend, and John Roe, who is none, each pay the avatar
- **THEN** the test holds for Jane Doe's payment only

#### Scenario: Thanks to an avatar
- **WHEN** the handler `tips` for `money:received` has the action `im $ev.party.Avatar "Thank you!"` and Jane Doe pays the avatar L$50
- **THEN** Jane Doe receives `Thank you!` as an automatic response

#### Scenario: No avatar by itself
- **WHEN** `tips` has the action `im $ev.party "Thank you!"` and `handler tips enable` is run
- **THEN** the command is answered with an error naming `Avatar | Group` and `Avatar`

#### Scenario: Paid by a group
- **WHEN** `tips` has the action `im $ev.party.Avatar "Thank you!"` and a group pays the avatar L$10
- **THEN** the firing is given up as `event-handlers`, "An absent value in a firing", says, and no instant message goes out

### Requirement: Names of the other party
The `name` of a `party` that is an avatar SHALL be present only when the bot knows it as the event fires: the login name a payment of the bot found for whom it pays, or a name the bot has looked up before. Its `display_name` SHALL be present only when the bot has looked it up before. The `name` of a `party` that is a group SHALL be present only when the group is one of the avatar's groups.

#### Scenario: Name not known yet
- **WHEN** Jane Doe, whose names the bot has not looked up, pays the avatar L$50
- **THEN** the event's `party.name` and `party.display_name` are absent, and the record that is written later has both

#### Scenario: Name known
- **WHEN** Jane Doe has sent the avatar an instant message before and then pays it L$50
- **THEN** the event's `party.name` is `Jane Doe`

#### Scenario: The bot's payment
- **WHEN** `rslbot ctl pay 25 avatar jane.doe` is run, the bot finds the avatar `Jane Doe` for that name, and the grid confirms the payment
- **THEN** the `money:paid` event's `party.name` is `Jane Doe`

#### Scenario: One of the avatar's groups
- **WHEN** the grid reports that `Builders`, a group the avatar is in, paid the avatar L$10
- **THEN** the event's `party.name` is `Builders`

### Requirement: The object of a payment
A `money` event SHALL carry `object`, an `Object`, only when it is the event of a payment of the bot to an object: `money:paid`, `money:failed` or `money:unconfirmed`. Its `uuid` and `name` SHALL be the object's as the record has them, and its `owner` SHALL be the event's `party`. On every other `money` event `object` SHALL be absent.

#### Scenario: Payment to a vendor
- **WHEN** `rslbot ctl pay 100 object <uuid>` pays the vendor `Hat Vendor` of Jane Doe
- **THEN** the `money:paid` event's `object.name` is `Hat Vendor`, its `object.uuid` is the vendor's, and its `object.owner` and its `party` are Jane Doe

#### Scenario: Payment to an avatar
- **WHEN** `rslbot ctl pay 25 avatar "Jane Doe"` is run and the grid confirms the payment
- **THEN** the event's `object` is absent

#### Scenario: Only payments to objects
- **WHEN** a handler for `money` has the filter test `$ev.object.name starts Hat`
- **THEN** the test holds for the payment to `Hat Vendor`, and it does not hold for a payment to an avatar nor for one the avatar received
