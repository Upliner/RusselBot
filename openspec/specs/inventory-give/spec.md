# inventory-give Specification

## Purpose

Lets the operator give an item of the avatar's inventory to another avatar with the `give` command, as a viewer does when an item is dropped on an avatar. Defines how the recipient and the item are named, what the command refuses, how an item that cannot be copied is treated, and what the operator log says of a give and of the recipient's answer.

## Requirements

### Requirement: Give command
`give <avatar> <item>` SHALL offer the avatar the item of the bot's inventory, as a viewer's inventory offer does. The avatar SHALL be one argument, given and resolved as for `im` (see `message-send`). The item SHALL be one argument, named as `inventory-list` says ("Naming an inventory item or folder"). The command SHALL be answered with success, naming the item and the avatar, once the offer is handed to the simulator connection.

#### Scenario: By name and path
- **WHEN** `rslbot ctl give "Jane Doe" "Notecards/Rules"` is run and both exist
- **THEN** Jane Doe is offered the notecard `Rules`, and the command prints the item's name and UUID and Jane Doe's, and exits with status 0

#### Scenario: By UUIDs
- **WHEN** `rslbot ctl give <jane> <uuid>` is run with Jane Doe's UUID and the UUID `rslbot ctl inventory` printed for `Rules`
- **THEN** Jane Doe is offered `Rules`, without a lookup of a name

#### Scenario: Through a link
- **WHEN** `rslbot ctl give "Jane Doe" "Outfits/Work/Radio"` names a link to the object `Objects/Radio`
- **THEN** Jane Doe is offered `Objects/Radio`

#### Scenario: Recipient offline
- **WHEN** `rslbot ctl give "Jane Doe" "Notecards/Rules"` is run while Jane Doe is offline
- **THEN** the command exits with status 0, and the grid keeps the offer for her

### Requirement: Success of a give is not the recipient's consent
The success answer of `give` SHALL NOT mean that the recipient kept the item or that the grid carried the transfer out: the bot SHALL NOT wait for either. What the grid says of a give later, as a simulator alert, SHALL go to the operator log as every alert does.

#### Scenario: Recipient declines
- **WHEN** `rslbot ctl give "Jane Doe" "Notecards/Rules"` has exited with status 0 and Jane Doe then declines the offer in her viewer
- **THEN** nothing more is printed, and the operator log says that she declined (see "The recipient's answer")

#### Scenario: Grid refuses
- **WHEN** the grid answers a give with the alert `Can't find item to give. Nothing given.`
- **THEN** the command had exited with status 0, and the operator log has the alert's text

### Requirement: What give refuses
`give` SHALL be answered with an error, and SHALL send the simulator no offer, when it has fewer or more than two arguments, in which case the error gives the form; when the avatar or the item is not found; when the avatar is the bot's own; when the avatar may not transfer the item; and when the item is an object attached to the avatar now. The last two errors SHALL name the item.

#### Scenario: Wrong number of arguments
- **WHEN** `rslbot ctl give "Jane Doe"` or `rslbot ctl give Jane Doe Notecards/Rules` is run
- **THEN** the command exits with status 1 with an error that gives `give AVATAR ITEM`

#### Scenario: Unknown avatar
- **WHEN** `rslbot ctl give "Nobody Here" "Notecards/Rules"` is run and the grid knows no such avatar
- **THEN** the command exits with status 1 naming `Nobody Here`, and the inventory is not asked for

#### Scenario: Item not found
- **WHEN** `rslbot ctl give "Jane Doe" Notecards/Nowhere` is run and the folder `Notecards` has no item `Nowhere`
- **THEN** the command exits with status 1 saying which part of the path was not found

#### Scenario: A folder
- **WHEN** `rslbot ctl give "Jane Doe" Objects` is run and `Objects` is a folder
- **THEN** the command exits with status 1 saying that `Objects` was not found: only items are given

#### Scenario: No transfer
- **WHEN** `rslbot ctl give "Jane Doe" Objects/Collar` names an object the avatar may not transfer
- **THEN** the command exits with status 1 naming `Collar` and saying that it cannot be transferred, and nothing is offered

#### Scenario: Attached
- **WHEN** `rslbot ctl give "Jane Doe" Objects/Radio` is run while `Radio` is attached to the left hand
- **THEN** the command exits with status 1 naming `Radio` and saying that it is attached, and `Radio` stays attached

#### Scenario: To itself
- **WHEN** `rslbot ctl give <uuid> "Notecards/Rules"` is run with the UUID of the bot's own avatar
- **THEN** the command exits with status 1 saying that the avatar cannot give to itself

### Requirement: Permissions the grid did not give
When the grid's description of an item carries no permissions of its owner, `give` SHALL NOT refuse the item for its permissions and SHALL leave the decision to the grid.

#### Scenario: Description without permissions
- **WHEN** `rslbot ctl give "Jane Doe" Objects/Odd` names an item whose description has no permissions
- **THEN** the offer is sent and the command exits with status 0

### Requirement: Items that cannot be copied
`give` SHALL give an item the avatar may not copy as it gives any other, without a question: the grid then moves the item, and the avatar's inventory no longer has it. The success answer SHALL say so. For an item the avatar may copy the answer SHALL say nothing of the kind.

#### Scenario: No copy
- **WHEN** `rslbot ctl give "Jane Doe" Objects/Hat` names an object the avatar may transfer and may not copy
- **THEN** the command exits with status 0, its text says that `Hat` cannot be copied and has left the inventory, and the next `rslbot ctl inventory Objects` does not list `Hat`

#### Scenario: Copyable
- **WHEN** `rslbot ctl give "Jane Doe" "Notecards/Rules"` names a notecard the avatar may copy
- **THEN** the answer says nothing about copies, and `Rules` is still listed afterwards

### Requirement: Give leaves the avatar where it is
`give` SHALL need the avatar in a region, as the commands of `inventory-list` do, and SHALL be answered with an error and send nothing otherwise. It SHALL NOT move the avatar, SHALL NOT change the placement mode or the held placement, and SHALL change nothing of what is attached or worn.

#### Scenario: Between logins
- **WHEN** `rslbot ctl give "Jane Doe" "Notecards/Rules"` is run while the bot is waiting to log in again
- **THEN** it prints that the avatar is not connected to a region and exits with status 1

#### Scenario: While holding a place
- **WHEN** the bot holds a place and sits there, and a `give` is carried out
- **THEN** the avatar stays seated and the bot stays in holding mode

### Requirement: The recipient's answer
When the grid tells the bot that an avatar accepted or declined an inventory offer of the bot's avatar, the bot SHALL write a line to its operator log that names that avatar and says which. It SHALL send nothing and change nothing on that account.

#### Scenario: Accepted
- **WHEN** Jane Doe accepts the notecard the bot gave her
- **THEN** the operator log says that Jane Doe accepted an inventory offer

#### Scenario: Declined
- **WHEN** Jane Doe declines the notecard the bot gave her
- **THEN** the operator log says that Jane Doe declined an inventory offer, and the bot sends her nothing

### Requirement: Gives appear in the operator log
The bot SHALL write a line to its operator log for every `give` it carries out, naming the item by its name and UUID and the recipient, and saying when the item cannot be copied; and for every `give` it refuses, with the reason.

#### Scenario: Reading the log after a give
- **WHEN** the operator has given Jane Doe the no-copy object `Hat`, and a give of `Collar` was refused
- **THEN** the log has a line that names `Hat`, its UUID and Jane Doe and says that `Hat` cannot be copied, and a line with the reason `Collar` was not given
