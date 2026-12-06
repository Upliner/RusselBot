# payments Specification

## Purpose

Lets the operator have the avatar pay avatars and objects in L$, through the interfaces the config allows and within a spending limit and lists of who may be paid, and tells the operator the avatar's balance and what is left of the limit.

## Requirements

### Requirement: Payments are off without the payments table
Without a `[payments]` table in the config (see `bot-config`) the bot SHALL refuse `pay`, `prices` and `payees` from every interface with an error saying that payments are not enabled, and SHALL send the grid nothing for them.

#### Scenario: No table
- **WHEN** the config has no `[payments]` table and `rslbot ctl pay 10 avatar "Jane Doe"` is run
- **THEN** the command exits with status 1 with an error naming `[payments]`, and nothing is sent to the grid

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

### Requirement: Forms of the pay command
`pay` SHALL take `<amount> avatar <avatar>`, where the words of the avatar's name may be separate arguments, optionally followed by `-d` or `--desc` and a description (see "Description of a payment to an avatar"), or `<amount> object <uuid>`. Any other form, `-d` with `object` included, SHALL be refused with an error that shows both forms, and nothing SHALL be sent.

#### Scenario: Name in two words
- **WHEN** `rslbot ctl pay 10 avatar Jane Doe` is run
- **THEN** it is read as a payment of L$10 to the avatar `Jane Doe`

#### Scenario: Name in two words and a description
- **WHEN** `rslbot ctl pay 10 avatar Jane Doe -d for the hat` is run
- **THEN** it is read as a payment of L$10 to the avatar `Jane Doe` with the description `for the hat`

#### Scenario: Description for an object
- **WHEN** `rslbot ctl pay 10 object <uuid> -d thanks` is run
- **THEN** the command exits with status 1 with an error showing the forms, and nothing is paid

#### Scenario: No kind of payee
- **WHEN** `rslbot ctl pay 10 "Jane Doe"` or `rslbot ctl pay 10` is run
- **THEN** the command exits with status 1 with an error showing `pay AMOUNT avatar AVATAR` and `pay AMOUNT object UUID`

#### Scenario: Object that is no UUID
- **WHEN** `rslbot ctl pay 10 object "Tip Jar"` is run
- **THEN** the command exits with status 1 saying that an object is given by its UUID

### Requirement: Amounts
An amount SHALL be a whole number of L$ from 1 to 2147483647, written in digits only. `pay` with any other amount SHALL be refused with an error naming the amount, and nothing SHALL be sent.

#### Scenario: Not a whole positive number
- **WHEN** `pay` is given the amount `0`, `-5`, `10.5`, `L$10`, `ten` or `3000000000`
- **THEN** it is refused with an error naming the amount, and nothing is paid

### Requirement: Paying needs the avatar in a region
`pay`, `prices` and `payees` SHALL be answered with an error and send nothing when the avatar is not connected to a region or is in the middle of a teleport or a logout.

#### Scenario: Between logins
- **WHEN** `rslbot ctl pay 10 avatar "Jane Doe"` is run while the bot is waiting to log in again
- **THEN** the command exits with status 1 saying that the avatar is not connected, and nothing is paid later

### Requirement: Paying an avatar
`pay <amount> avatar <avatar>` SHALL take the avatar as `im` takes its recipient (see `message-send`): a UUID, or a login name that the bot resolves on the grid, where only an exact match of the full name counts. It SHALL pay that avatar the amount as a viewer's Pay on an avatar does, without a message.

#### Scenario: By name
- **WHEN** `rslbot ctl pay 25 avatar jane.doe` is run and the grid knows Jane Doe
- **THEN** Jane Doe receives L$25 from the bot's avatar

#### Scenario: By UUID
- **WHEN** `rslbot ctl pay 25 avatar <uuid>` is run with Jane Doe's UUID
- **THEN** Jane Doe receives L$25, and the answer names her

#### Scenario: Unknown name
- **WHEN** `rslbot ctl pay 25 avatar "Nobody Here"` is run and the grid has no such avatar
- **THEN** the command exits with status 1 naming `Nobody Here`, and nothing is paid

### Requirement: Description of a payment to an avatar
A description SHALL be the words after `-d` or `--desc`, joined by single spaces, and SHALL be sent with the payment as a viewer's Pay Resident dialog sends one. A description that is empty, is longer than 127 bytes or holds a line break SHALL be refused with an error naming the limit, and nothing SHALL be sent. When, at the moment the payment is sent, the RLV restrictions in force would refuse an `im` to the payee (see `rlv-restrictions`), the payment SHALL be sent without the description, and the answer, whatever it is, SHALL begin with the line `warning: Payment description is blocked by RLV`.

#### Scenario: With a description
- **WHEN** `rslbot ctl pay 25 avatar jane.doe -d for the hat` is run
- **THEN** Jane Doe receives L$25 with the description `for the hat`

#### Scenario: Too long
- **WHEN** the description is 128 bytes long
- **THEN** the command exits with status 1 naming 127 bytes, and nothing is paid

#### Scenario: Blocked by RLV
- **WHEN** an object has said `@sendim=n` to its owner, RLV is on, and `rslbot ctl pay 25 avatar jane.doe -d for the hat` is run
- **THEN** Jane Doe receives L$25 without a description, and the answer begins with `warning: Payment description is blocked by RLV`

### Requirement: Payees that cannot be paid as avatars
`pay <amount> avatar` SHALL be refused, and nothing SHALL be sent, when the avatar is the bot's own, when the grid knows no avatar by the UUID given, and when the grid has not said within 5 seconds whether it knows one.

#### Scenario: The avatar itself
- **WHEN** `pay 10 avatar` is run with the name or the UUID of the bot's own avatar
- **THEN** it is refused with an error saying that the avatar cannot pay itself

#### Scenario: UUID of an object
- **WHEN** `pay 10 avatar <uuid>` is run with the UUID of an object
- **THEN** it is refused with an error saying that the grid knows no avatar by that UUID, and that an object is paid with `pay AMOUNT object UUID`

### Requirement: Paying an object
`pay <amount> object <uuid>` SHALL pay the object with that UUID in the avatar's region as a viewer's Pay on that object does, so that the object's script is told of the payment by the bot's avatar. The bot SHALL learn of the object as `touch` does (see `avatar-commands`, "Touch command"), the scan and its wait of up to 10 seconds included, and SHALL refuse to pay an object it has not learned of.

#### Scenario: Tip jar
- **WHEN** `rslbot ctl pay 10 object <uuid>` names a nearby tip jar whose script takes any amount
- **THEN** the script's money event fires once with the bot's avatar as the payer and 10 as the amount

#### Scenario: Object out of range or unknown
- **WHEN** `rslbot ctl pay 10 object <uuid>` names an object outside the scan distance or one that does not exist
- **THEN** the command exits with status 1 saying the object is not known and naming the scan distance, and nothing is paid

### Requirement: Only objects that take money
The bot SHALL refuse `pay <amount> object` and `prices`, and send no payment, for an object that the simulator marks as taking money neither in the prim itself nor in the root prim of its linkset.

#### Scenario: Plain object
- **WHEN** `rslbot ctl pay 10 object <uuid>` names a bench without a script
- **THEN** the command exits with status 1 saying that the object does not take money

#### Scenario: Child prim of a vendor
- **WHEN** `rslbot ctl pay 10 object <uuid>` names a child prim of a linkset whose root prim takes money
- **THEN** the payment is sent for that prim

### Requirement: Amounts an object offers
An object offers up to four quick-pay amounts and says whether any other amount may be paid, with or without a suggested one. The bot SHALL read them as a viewer shows them: a quick-pay amount the object hides is left out; one it leaves at the default is 1, 5, 10 or 20, by its place among the four; other amounts may be paid unless the object hides the amount field.

#### Scenario: Vendor with two prices
- **WHEN** an object's script sets no amount field and the quick-pay amounts 100 and 250, hiding the other two
- **THEN** the object offers 100 and 250 and no other amount

#### Scenario: Object that sets nothing
- **WHEN** an object takes money and its script sets no pay prices
- **THEN** it offers 1, 5, 10 and 20 and any other amount

### Requirement: Asking an object for what it offers
Before it pays an object or answers `prices`, the bot SHALL ask the simulator for the amounts the object offers and for its name and owner, and SHALL wait up to 10 seconds for them. When they have not come by then, or the avatar leaves the region or the session is lost first, the command SHALL be answered with an error, and nothing SHALL be paid.

#### Scenario: Simulator does not answer
- **WHEN** `rslbot ctl pay 10 object <uuid>` is run and the simulator does not say what the object offers
- **THEN** the command exits with status 1 after 10 seconds, and nothing is paid

### Requirement: Only an amount the object offers
`pay <amount> object` SHALL be refused, and nothing SHALL be sent, when the amount is none of the object's quick-pay amounts and the object does not take other amounts. The error SHALL list the amounts the object offers.

#### Scenario: Wrong price
- **WHEN** a vendor offers 100 and 250 and no other amount, and `rslbot ctl pay 120 object <uuid>` is run
- **THEN** the command exits with status 1 naming 100 and 250, and nothing is paid

#### Scenario: Any amount
- **WHEN** a tip jar offers 1, 5, 10 and 20 and any other amount, and `rslbot ctl pay 37 object <uuid>` is run
- **THEN** L$37 is paid

### Requirement: Prices command
`prices <uuid>` SHALL be answered with success and four lines: `object: ` and the name of the object's linkset; `owner: ` and the owner's login name, its UUID when the grid does not supply the name within 5 seconds, or `group` and the group's UUID; `prices: ` and the quick-pay amounts, separated by a comma and a space, or `none`; `other amounts: ` and `yes`, `yes, suggested <amount>` or `no`. It SHALL pay nothing.

#### Scenario: Vendor
- **WHEN** `rslbot ctl prices <uuid>` names the vendor `Hat Vendor` of Jane Doe, which offers 100 and 250 only
- **THEN** it prints `object: Hat Vendor`, `owner: Jane Doe`, `prices: 100, 250` and `other amounts: no`, and exits with status 0

#### Scenario: Suggested amount
- **WHEN** an object's script hides all four quick-pay amounts and suggests 50
- **THEN** `prices` prints `prices: none` and `other amounts: yes, suggested 50`

#### Scenario: Name with a tab
- **WHEN** the object's name holds a tab or a line feed
- **THEN** the `object` line has `\t` or `\n` in its place and stays one line

### Requirement: Whom a payment goes to
A payment to an avatar goes to that avatar. A payment to an object goes to the object and to its owner. An entry of `whitelist`, `blacklist` or `unlimited_list` SHALL match a payment when it is the UUID of the avatar, of the object, or of the avatar that owns the object, or the login name of the avatar or of that owner. An object that a group owns SHALL be matched by its own UUID only. The fee for joining a group goes to that group: an entry SHALL match it when it is the group's UUID, and no name SHALL match it, neither the group's nor that of the avatar that sent an invitation.

#### Scenario: Object of a listed avatar
- **WHEN** `blacklist` has `Jane Doe` and `pay 10 object <uuid>` names a tip jar Jane Doe owns
- **THEN** the entry matches the payment

#### Scenario: Object by its own UUID
- **WHEN** `whitelist` has the UUID of one vendor of Jane Doe and nothing else
- **THEN** a payment to that vendor is matched, and a payment to Jane Doe or to another of her objects is not

#### Scenario: Group's object
- **WHEN** an object is owned by a group and the lists hold avatars only
- **THEN** no entry matches a payment to it

#### Scenario: Fee of a listed group
- **WHEN** `whitelist` has the UUID of the group `Builders` and nothing else, and `group join` is run with `--pay` for `Builders` and for another group with a fee
- **THEN** the fee of `Builders` is matched and paid, and the other join is refused as not on the whitelist

#### Scenario: Inviter on the unlimited list
- **WHEN** `unlimited_list` has `Jane Doe` and Jane Doe has invited the avatar into a group with a fee
- **THEN** no entry matches the fee, and it counts against the limit

### Requirement: Login names, not display names
A name on a list SHALL be compared, without regard to letter case, with the name the grid gives for the avatar's account, `First Last`, and SHALL NOT be compared with a display name.

#### Scenario: Display name set to a listed name
- **WHEN** `whitelist` has `Jane Doe`, and the avatar `John Roe` has set its display name to `Jane Doe`
- **THEN** a payment to John Roe is not matched by that entry

#### Scenario: Spellings of one name
- **WHEN** `whitelist` has `jane.doe` and the payee's account is `Jane Doe`
- **THEN** the entry matches

### Requirement: Blacklist
A payment that an entry of `blacklist` matches SHALL be refused with an error saying so, whatever the other lists and the limit say, and nothing SHALL be sent.

#### Scenario: Blacklisted avatar
- **WHEN** `blacklist` has `John Roe` and `rslbot ctl pay 1 avatar "John Roe"` is run
- **THEN** the command exits with status 1 saying that John Roe is on the blacklist, and nothing is paid

### Requirement: Whitelist
When the `[payments]` table has a `whitelist`, a payment that neither an entry of `whitelist` nor an entry of `unlimited_list` matches SHALL be refused with an error saying so, and nothing SHALL be sent. Without the key, every payment the blacklist does not refuse SHALL be allowed.

#### Scenario: Not on the whitelist
- **WHEN** `whitelist` has `Jane Doe` only and `rslbot ctl pay 1 avatar "John Roe"` is run
- **THEN** the command exits with status 1 saying that John Roe is not on the whitelist

#### Scenario: Empty whitelist
- **WHEN** the table has `whitelist = []` and `unlimited_list = ["Jane Doe"]`
- **THEN** Jane Doe can be paid and nobody else

#### Scenario: No whitelist
- **WHEN** the table has no `whitelist` and no `blacklist`
- **THEN** any avatar and any object that takes money can be paid, within the limit

### Requirement: Names the lists need
When a list has a name among its entries and the bot cannot learn, within 5 seconds, the login name of the avatar a payment goes to or of the avatar that owns the object, the payment SHALL be refused with an error saying that the lists could not be checked, and nothing SHALL be sent.

#### Scenario: Grid does not name the owner
- **WHEN** `blacklist` has `John Roe`, and the grid does not answer for the name of the owner of the object in `pay 10 object <uuid>`
- **THEN** the command exits with status 1 after 5 seconds, and nothing is paid

### Requirement: Limit
A payment that no entry of `unlimited_list` matches counts against the limit. While `limit` is a number, the bot SHALL refuse a payment that counts and whose amount is more than what is left: the limit less the amounts of the payments that count in the current period. The error SHALL name what is left. While `limit` is `"unlimited"` no payment SHALL be refused for the limit.

#### Scenario: Within the limit
- **WHEN** `limit = 1000`, L$900 are counted in the period, and `pay 100 avatar "Jane Doe"` is run
- **THEN** the payment is sent, and nothing is left

#### Scenario: Over the limit
- **WHEN** `limit = 1000`, L$900 are counted in the period, and `pay 101 avatar "Jane Doe"` is run
- **THEN** the command exits with status 1 saying that L$100 are left, and nothing is paid

#### Scenario: Limit of zero
- **WHEN** `limit = 0` and `unlimited_list = ["Jane Doe"]`
- **THEN** Jane Doe can be paid and a payment to anyone else is refused for the limit

### Requirement: Period of the limit
With `limit_renew`, a period SHALL start at the moment of the first payment that counts while no period runs, and SHALL end `limit_renew` after it started: from then on the whole limit is left again, and the next payment that counts starts a new period. Without `limit_renew` there is one period, which never ends. An error for the limit SHALL name the time the limit renews, when it does.

#### Scenario: Renewal
- **WHEN** `limit = 1000` and `limit_renew = "7d"`, and L$1000 were paid on 1 December at 12:00 UTC
- **THEN** a payment on 8 December at 11:59 UTC is refused with an error naming 8 December 12:00 UTC, and one at 12:00 UTC is sent

#### Scenario: Later payments do not move the renewal
- **WHEN** a period started on 1 December at 12:00 UTC with `limit_renew = "7d"`, and a further payment is made on 5 December
- **THEN** the limit still renews on 8 December at 12:00 UTC

#### Scenario: No renewal
- **WHEN** `limit = 1000` without `limit_renew`, and L$1000 were paid a year ago
- **THEN** a payment that counts is refused

### Requirement: Unlimited list
A payment that an entry of `unlimited_list` matches SHALL NOT count against the limit and SHALL NOT be refused for it, also when nothing is left. It SHALL NOT start a period.

#### Scenario: Limit used up
- **WHEN** `limit = 100`, L$100 are counted, and `unlimited_list` has `Jane Doe`
- **THEN** `pay 5000 avatar "Jane Doe"` is sent, and what is left stays L$0

### Requirement: When a payment counts
A payment SHALL count against the limit from the moment it is handed to the simulator connection, and SHALL stop counting only when the grid reports that it failed. A payment the grid has neither confirmed nor refused SHALL keep counting. A payment the bot refused SHALL NOT count.

#### Scenario: Grid refuses
- **WHEN** `limit = 1000`, `pay 400 avatar "Jane Doe"` is sent, and the grid reports that it failed
- **THEN** L$1000 are left again

#### Scenario: Grid says nothing
- **WHEN** `limit = 1000` and `pay 400 avatar "Jane Doe"` is sent and never confirmed
- **THEN** L$600 are left

### Requirement: The limit outlasts the bot
The bot SHALL start with the period and the counted amounts that the transaction log holds (see `transaction-log`, "Reading the file back"), under the `limit` and `limit_renew` of the config it starts with. What is left SHALL NOT be less than zero when the limit was lowered.

#### Scenario: Restart
- **WHEN** `limit = 1000`, L$900 were paid an hour ago, and the bot is stopped and started again
- **THEN** `status` shows L$100 left, and `pay 101 avatar "Jane Doe"` is refused

#### Scenario: Limit lowered
- **WHEN** L$900 are counted in the period and the bot is started with `limit = 500`
- **THEN** `status` shows L$0 left

#### Scenario: Period over while the bot was down
- **WHEN** `limit_renew = "12h"`, the last period started a day ago, and the bot is started
- **THEN** the whole limit is left

### Requirement: The limit needs its record
While `limit` is a number and the row of a payment that counts could not be written to the transaction log, the bot SHALL refuse every further payment that counts, with an error naming the file, until that row is written; it SHALL try to write it again at each `pay`.

#### Scenario: Disk full
- **WHEN** the row of a payment of L$100 could not be written because the disk is full, and `pay 10 avatar "Jane Doe"` is run while it still is
- **THEN** the command exits with status 1 naming the transactions file, and nothing is paid

#### Scenario: Disk has room again
- **WHEN** the disk has room again and `pay 10 avatar "Jane Doe"` is run
- **THEN** the row of the earlier payment is written, and the payment is sent

### Requirement: Paying more than the avatar has
While the bot knows the avatar's balance (see "Balance"), a `pay` whose amount is more than that balance SHALL be refused with an error naming the balance, as a viewer refuses it, and nothing SHALL be sent. While the balance is unknown the payment SHALL be sent and the grid decides.

#### Scenario: Not enough money
- **WHEN** the avatar has L$5 and `rslbot ctl pay 25 avatar "Jane Doe"` is run
- **THEN** the command exits with status 1 saying that the avatar has L$5, nothing is sent, and nothing counts against the limit

### Requirement: One payment at a time
While a payment waits for the grid's answer, the bot SHALL refuse a further `pay` from `ctl`, `xmpp` or `web` with an error saying that a payment is under way, and SHALL send nothing for it. A `pay` of a handler SHALL wait instead (see "A handler's payment waits its turn").

#### Scenario: Two at once
- **WHEN** `pay 10 avatar "Jane Doe"` has been sent and is not yet answered, and `pay 10 avatar "John Roe"` arrives
- **THEN** the second is refused at once, and John Roe is not paid

#### Scenario: The operator's payment while a handler's waits
- **WHEN** a payment is under way, a handler's `pay` waits for it, and `rslbot ctl pay 10 avatar "John Roe"` is run
- **THEN** the operator's command is refused at once, and the handler's payment is sent when the first has been answered

### Requirement: Outcome of a payment
The bot SHALL answer a `pay` it has sent when the grid reports the payment: with success and a text naming the amount, the payee and the new balance when it was made, and with an error holding the grid's reason when it failed.

#### Scenario: Paid
- **WHEN** `rslbot ctl pay 25 avatar "Jane Doe"` is run and the grid confirms the payment, leaving L$975
- **THEN** it prints a line with `L$25`, `Jane Doe` and `L$975`, and exits with status 0

#### Scenario: Grid refuses
- **WHEN** `rslbot ctl pay 25 avatar "Jane Doe"` is sent and the grid reports that the payment failed
- **THEN** the command exits with status 1 with the grid's reason, and the L$25 do not count against the limit

#### Scenario: Object
- **WHEN** `rslbot ctl pay 100 object <uuid>` pays the vendor `Hat Vendor` of Jane Doe
- **THEN** the answer names `L$100`, `Hat Vendor`, Jane Doe as its owner and the new balance

### Requirement: Payments the grid does not confirm
When the grid has reported nothing about a payment 15 seconds after it was sent, or the session is lost before, the bot SHALL answer the `pay` with an error saying that the payment was sent, that the grid has not confirmed it, and that it counts as paid.

#### Scenario: No report
- **WHEN** `rslbot ctl pay 25 avatar "Jane Doe"` is run on a grid that reports nothing about payments
- **THEN** the command exits with status 1 after 15 seconds, saying that the payment was sent and is not confirmed

#### Scenario: Kicked while waiting
- **WHEN** the avatar is logged off the grid two seconds after a payment was sent
- **THEN** the `pay` is answered at once with the same error, and the bot logs in again as it does after any kick

### Requirement: Payees command
`payees` SHALL be answered with success and one line for each entry of `whitelist` and `unlimited_list` that is an avatar: a name entry, and a UUID entry when the grid knows an avatar by that UUID. A line SHALL have three fields separated by tabs: the UUID, or `?` for a name entry; the login name; and `whitelist`, `unlimited` or `whitelist,unlimited`. It SHALL take no arguments, and SHALL have no text when there is no such entry.

#### Scenario: Names and UUIDs
- **WHEN** `whitelist` has `Jane Doe`, the UUID of John Roe and the UUID of a vendor, and `unlimited_list` has `jane.doe`
- **THEN** `payees` prints a line `?`, `Jane Doe`, `whitelist,unlimited` and a line with John Roe's UUID, `John Roe`, `whitelist`, and none for the vendor

#### Scenario: No lists
- **WHEN** the table has neither `whitelist` nor `unlimited_list`
- **THEN** `payees` is answered with success and no text

### Requirement: Balance
When the config has a `[payments]` table the bot SHALL ask the grid for the avatar's balance once after each login. The balance the bot shows SHALL be the newest one the grid has reported, alone or with a transaction, and SHALL be kept while the avatar is not connected. Without the table the bot SHALL NOT ask for the balance.

#### Scenario: After login
- **WHEN** the avatar has L$1200 and the bot has logged in with a `[payments]` table whose `perms` has `ctl`
- **THEN** `rslbot ctl status` prints `balance: L$1200`

#### Scenario: Payment received
- **WHEN** Jane Doe pays the avatar L$50 while it has L$1200
- **THEN** `status` prints `balance: L$1250` without the bot having asked again

#### Scenario: No table
- **WHEN** the config has no `[payments]` table
- **THEN** the bot sends no request for the balance

### Requirement: Paying leaves the placement and RLV alone
`pay`, `prices` and `payees` SHALL NOT move the avatar and SHALL NOT change the bot's placement mode or the held placement. No RLV restriction SHALL be applied to them, but for the description of a payment (see "Description of a payment to an avatar"), and none of them SHALL be the exempt command of an RLV override (see `rlv-restrictions`, "Override exempts one command").

#### Scenario: Seated
- **WHEN** `rslbot ctl pay 10 object <uuid>` is run while the avatar is seated on the held object
- **THEN** the avatar stays seated and `status` still prints `mode: holding`

#### Scenario: During an override
- **WHEN** `rslbot ctl rlv mode override` has been carried out and `rslbot ctl prices <uuid>` is run
- **THEN** the prices are printed and `rlv status` still prints `rlv: override`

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

### Requirement: Outcome of a fee
A fee SHALL count against the limit, when no entry of `unlimited_list` matches it, from the moment the join or the acceptance is handed to the simulator connection. The bot SHALL then wait up to 15 seconds for two things: the grid's word on whether the avatar is in the group, which answers the command, and the grid's report of the fee, a transaction it reports with the avatar as payer and the fee as amount, which settles what became of the fee:

| Within the 15 seconds the grid | The fee | The command is answered |
|---|---|---|
| reports the fee as made, and says that the avatar is in the group | is made and keeps counting | with success, naming the group and the fee, and the new balance when the report came first |
| says that the avatar is in the group and reports no fee | is not confirmed and keeps counting | with success when the grid says so, naming the group and the fee and saying that the grid has not reported the fee and that it counts as paid |
| reports the fee as made and does not say that the avatar is in the group | is made and keeps counting | with an error when the time is up, saying that the fee was paid and that the grid has not confirmed the join |
| refuses the join, or reports the fee as failed | failed, and stops counting | with an error holding the grid's reason |
| says nothing, or the session is lost first | is not confirmed and keeps counting | with an error saying that the join was sent, that the grid has not confirmed it, and that the fee counts as paid |

A command that is answered before the report has come SHALL NOT end the wait for the report: until it comes or the 15 seconds are over, a further payment is refused as "One payment at a time" says.

#### Scenario: Reported and joined
- **WHEN** `rslbot ctl group join <uuid> --pay 250` is run for `Builders`, the grid says that the avatar has joined and reports that the avatar paid L$250, leaving L$750
- **THEN** the command exits with status 0 with a line naming `Builders`, `L$250` and `L$750`

#### Scenario: Grid refuses the join
- **WHEN** a join with a fee of L$250 is sent and the grid answers that the avatar has too little money
- **THEN** the command exits with status 1 with the grid's reason, and the L$250 do not count against the limit

#### Scenario: Grid that reports no fee
- **WHEN** a join with a fee of L$250 is sent on a grid that makes the avatar a member and reports nothing about money
- **THEN** the command exits with status 0 when the avatar is a member, saying that the fee was not reported and counts as paid, and L$250 less are left of the limit

#### Scenario: Nothing heard
- **WHEN** an acceptance with a fee of L$250 is sent and the grid says nothing for 15 seconds
- **THEN** the command exits with status 1 saying that it was sent and is not confirmed, and the L$250 keep counting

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
