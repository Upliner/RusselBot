## MODIFIED Requirements

### Requirement: Interfaces that may pay
A command reaches the bot through one of four interfaces: `ctl`, the control socket and the startup script; `xmpp`, the control contact of the XMPP gateway; `web`, the page of the web interface and its console; `handler`, a command that a handler gives (see `bot-handlers`, "Commands of a handler"), whichever interface made the handler or set its action. `pay`, `prices` and `payees` SHALL be carried out only for an interface that `payments.perms` lists, and SHALL otherwise be refused with an error naming the interface. The same SHALL hold for a `group join` and an `accept group` that would pay a fee (see "Fee for joining a group"): without a `[payments]` table, and for an interface that is not listed, they SHALL be refused with that error and SHALL send nothing.

#### Scenario: Interface not listed
- **WHEN** the config has `perms = ["ctl"]` and the operator types `pay 10 avatar "Jane Doe"` into the page's console
- **THEN** the answer is an error saying that payments are not enabled for `web`, and nothing is paid

#### Scenario: Interface listed
- **WHEN** the config has `perms = ["ctl"]` and `rslbot ctl pay 10 avatar "Jane Doe"` is run
- **THEN** Jane Doe is paid L$10

#### Scenario: Startup script
- **WHEN** the config has `perms = ["web"]` and the startup script has the line `pay 10 avatar "Jane Doe"`
- **THEN** the line is refused as one from `rslbot ctl` is, and the script stops there

#### Scenario: Nobody listed
- **WHEN** the config has `perms = []`
- **THEN** `pay` is refused from every interface, as without the table

#### Scenario: Fee from an interface that is not listed
- **WHEN** the config has `perms = ["ctl"]` and an owner sends `group join <uuid> --pay 250` over XMPP for a group that costs L$250 to join
- **THEN** the answer is an error saying that payments are not enabled for `xmpp`, and the avatar neither joins nor pays

#### Scenario: Handlers not listed
- **WHEN** the config has `perms = ["ctl"]`, the startup script makes the handler `refund` for `money:received` with the action `pay $ev.amount avatar $ev.party.Avatar`, and Jane Doe pays the avatar L$50
- **THEN** the handler's `pay` is refused with an error saying that payments are not enabled for `handler`, and Jane Doe is paid nothing

#### Scenario: Handlers listed
- **WHEN** the config has `perms = ["handler"]` and the same payment arrives
- **THEN** Jane Doe is paid L$50, and `rslbot ctl pay 10 avatar "Jane Doe"` is refused with an error naming `ctl`

### Requirement: One payment at a time
While a payment waits for the grid's answer, the bot SHALL refuse a further `pay` from `ctl`, `xmpp` or `web` with an error saying that a payment is under way, and SHALL send nothing for it. A `pay` of a handler SHALL wait instead (see "A handler's payment waits its turn").

#### Scenario: Two at once
- **WHEN** `pay 10 avatar "Jane Doe"` has been sent and is not yet answered, and `pay 10 avatar "John Roe"` arrives
- **THEN** the second is refused at once, and John Roe is not paid

#### Scenario: The operator's payment while a handler's waits
- **WHEN** a payment is under way, a handler's `pay` waits for it, and `rslbot ctl pay 10 avatar "John Roe"` is run
- **THEN** the operator's command is refused at once, and the handler's payment is sent when the first has been answered

### Requirement: Fee for joining a group
The fee the avatar pays when it joins a group that costs L$, by `group join` (see `groups`, "Joining a group with a fee") or by `accept group` (see `permission-requests`, "Paying the fee of an invitation"), SHALL be a payment of that amount to that group, and everything this capability says of a payment SHALL hold for it: the interface (see "Interfaces that may pay"), the lists (see "Whom a payment goes to", "Blacklist", "Whitelist"), the limit and its period, the balance (see "Paying more than the avatar has"), and "The limit needs its record". These SHALL be checked once the fee is known and immediately before the join or the acceptance is sent, and when one of them refuses, nothing SHALL be sent to the grid: the avatar SHALL NOT join. While a payment or a fee waits for the grid's answer, a further fee SHALL be refused as "One payment at a time" says of the operator's `pay`, whichever interface it comes through; a `pay` while a fee waits SHALL be refused or SHALL wait as that requirement says of one while a payment waits. The grid, not the bot, takes the fee: the bot sends the join or the acceptance and no payment of its own, so that a fee is never paid twice. A join or an acceptance without a fee is no payment and SHALL NOT be held to this capability.

#### Scenario: Within the limit
- **WHEN** `limit = 1000`, L$700 are counted in the period, and `rslbot ctl group join <uuid> --pay 250` is run for a group that costs L$250
- **THEN** the join is sent and L$50 are left

#### Scenario: Over the limit
- **WHEN** `limit = 1000`, L$900 are counted in the period, and `rslbot ctl group join <uuid> --pay 250` is run for a group that costs L$250
- **THEN** the command exits with status 1 saying that L$100 are left, and the avatar does not join

#### Scenario: Blacklisted group
- **WHEN** `blacklist` has the UUID of `Builders` and `rslbot ctl accept group Builders --pay 250` is run for an invitation with a fee of L$250
- **THEN** the command exits with status 1 saying that the group is on the blacklist, nothing is sent, and the invitation still waits

#### Scenario: Not enough money
- **WHEN** the avatar has L$100 and `rslbot ctl group join <uuid> --pay 250` is run for a group that costs L$250
- **THEN** the command exits with status 1 saying that the avatar has L$100, and nothing is sent

#### Scenario: While a payment waits
- **WHEN** `pay 10 avatar "Jane Doe"` has been sent and is not yet answered, and `group join <uuid> --pay 250` arrives for a group with a fee
- **THEN** the join is refused at once with an error saying that a payment is under way

#### Scenario: Free group without the table
- **WHEN** the config has no `[payments]` table and `rslbot ctl group join <uuid>` names an open group without a fee
- **THEN** the avatar joins

### Requirement: Payments appear in the operator log
The bot SHALL write a line to its operator log for every `pay` command: the interface it came through, the amount, the payee by name and UUID, the description when one was given and whether RLV held it back, and what became of it: refused and why, sent, made, failed with the grid's reason, or not confirmed. For a payment of a handler the interface SHALL be `handler`. A `pay` of a handler that is refused before it is sent SHALL be written once, by the line `event-handlers`, "Handlers appear in the operator log", asks for, which names the handler; a line saying that a handler's `pay` waits for another payment SHALL NOT be required.

#### Scenario: Refused for the limit
- **WHEN** the page's console sends `pay 500 avatar "Jane Doe"` and L$100 are left
- **THEN** the log has a line with `web`, `L$500`, Jane Doe and the limit as the reason

#### Scenario: Made
- **WHEN** `rslbot ctl pay 25 avatar "Jane Doe"` is confirmed by the grid
- **THEN** the log has a line saying that it was sent and a line saying that it was made, both with `ctl`, `L$25` and Jane Doe's UUID

#### Scenario: A handler's payment
- **WHEN** the handler `refund` pays Jane Doe L$50 and the grid confirms it
- **THEN** the log has the line of `refund` starting its action, then a line saying that the payment was sent and a line saying that it was made, both with `handler`, `L$50` and Jane Doe's UUID

#### Scenario: A handler's payment refused
- **WHEN** L$20 are left of the limit and the handler `refund` gives `pay 50 avatar` for Jane Doe
- **THEN** the log has one line for the refusal, which names `refund`, the command and the limit as the reason

### Requirement: Payments at startup
When the config has a `[payments]` table the bot SHALL write a line to standard error at startup that names the interfaces that may pay, the limit, what is left of it and, when a renewal is due, its time. When `web` may pay and the `[web]` table has no `password`, it SHALL also write a warning that whoever reaches the web interface can pay. When `handler` may pay and `limit` is `"unlimited"`, it SHALL also write a warning that nothing bounds what the handlers pay.

#### Scenario: Start line
- **WHEN** the bot starts with `limit = 1000`, `limit_renew = "7d"`, `perms = ["ctl", "web"]` and L$250 counted since yesterday noon
- **THEN** standard error has a line naming `ctl` and `web`, L$1000, L$750 left and the renewal six days from now

#### Scenario: Web without a password
- **WHEN** `perms` has `web` and the `[web]` table has no `password`
- **THEN** standard error has a warning naming `web.password`

#### Scenario: Handlers without a limit
- **WHEN** the config has `perms = ["ctl", "handler"]` and `limit = "unlimited"`
- **THEN** standard error has a warning naming `handler` and `payments.limit`, and with `limit = 1000` it has none

## ADDED Requirements

### Requirement: A handler's payment waits its turn
A `pay` of a handler that arrives while a payment or a fee waits for the grid's answer, or while another handler's `pay` waits, SHALL be held and SHALL send nothing yet. When what was under way has been answered, the bot SHALL carry out the `pay` that has waited longest as one that arrives then, with every check of this capability made at that moment. A `pay` that waits SHALL be answered only then.

#### Scenario: Waits and is paid
- **WHEN** `rslbot ctl pay 10 avatar "Jane Doe"` has been sent and is not yet answered, and the handler `tips` gives `pay 5 avatar "John Roe"`
- **THEN** nothing is sent for John Roe until the grid has answered the first payment, and then John Roe is paid L$5

#### Scenario: Checked when its turn comes
- **WHEN** `limit = 1000`, L$900 are counted, a payment of L$100 is under way, and a handler gives `pay 50 avatar "John Roe"`
- **THEN** when the grid confirms the first payment the handler's `pay` is refused with an error saying that L$0 are left, and when the grid refuses the first instead, John Roe is paid L$50

#### Scenario: In the order they arrived
- **WHEN** a payment is under way, and the handlers `first` and `second` give a `pay` each, in that order
- **THEN** the payment of `first` is sent when the one under way is answered, and that of `second` when the payment of `first` is answered

#### Scenario: Waiting through a payment that is not confirmed
- **WHEN** a payment was sent on a grid that reports nothing about payments, and a handler gives a `pay` two seconds later
- **THEN** the handler's payment is sent when the first has been answered as not confirmed, 15 seconds after it was sent

### Requirement: A payment that waits and cannot be made
A handler's `pay` that waits SHALL be refused with the error of "Paying needs the avatar in a region" when the avatar is no longer connected to a region, and SHALL NOT be sent after a later login. A `pay` that still waits when the bot stops SHALL be dropped: nothing SHALL be sent and no transaction SHALL be recorded for it.

#### Scenario: Kicked while it waits
- **WHEN** a handler's `pay` waits for a payment under way and the avatar is logged off the grid
- **THEN** the payment under way is answered as not confirmed, the handler's `pay` is refused saying that the avatar is not connected, and nothing is paid after the bot has logged in again

#### Scenario: Stopped while it waits
- **WHEN** the bot is stopped while a handler's `pay` waits
- **THEN** the transactions file has a row for the payment that was under way and none for the one that waited
