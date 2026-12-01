# Spec Delta

## MODIFIED Requirements

### Requirement: Friendships that end or begin while the bot runs
When the simulator tells the bot that a friend has ended the friendship, that avatar SHALL no longer be a friend. When an avatar's acceptance of a friendship offer the avatar made arrives, whether the offer was made with `addfriend` or from a viewer, that avatar SHALL be a friend that lets the avatar see when it is online. A friendship offer made to the avatar SHALL be a request of the kind `friend` (see `permission-requests`): when the bot accepts it, by itself or on command, the offering avatar SHALL be a friend that lets the avatar see when it is online, and an offer that waits or was declined SHALL make no friend.

#### Scenario: Friendship ended by the friend
- **WHEN** Jane Doe removes the avatar from her friends while the bot is connected
- **THEN** `rslbot ctl friends` has no line for her

#### Scenario: Offer accepted while the bot runs
- **WHEN** the avatar offered Ann Poe friendship from a viewer, and Ann Poe accepts while the bot is connected
- **THEN** `rslbot ctl friends` has a line for Ann Poe, with the status `online` once the simulator's notice of that has arrived

#### Scenario: Offer made to the avatar
- **WHEN** Ann Poe offers the avatar friendship while the bot is connected and `friend` is not auto-accepted for her
- **THEN** the bot sends no answer, the offer waits, and `rslbot ctl friends` has no line for her

#### Scenario: Offer accepted by the bot
- **WHEN** Ann Poe's offer waits and `rslbot ctl accept friend` is carried out
- **THEN** `rslbot ctl friends` has a line for Ann Poe, and Ann Poe's viewer lists the avatar among her friends

#### Scenario: Offer declined by the bot
- **WHEN** Ann Poe's offer waits and `rslbot ctl decline friend` is carried out
- **THEN** `rslbot ctl friends` has no line for her

### Requirement: Friends reads only
`friends` SHALL NOT send the simulator anything, SHALL NOT move the avatar and SHALL NOT change the bot's placement mode or the held placement. No RLV restriction SHALL be applied to it, and it SHALL NOT be the exempt command of an RLV override (see `rlv-restrictions`, "Override exempts one command"). `friends` SHALL NOT offer, accept, decline or end a friendship. The bot SHALL offer friendship only for `addfriend`, SHALL accept and decline offers as `permission-requests` says, and SHALL NOT end a friendship or change what the avatar lets its friends do.

#### Scenario: During an override
- **WHEN** `rslbot ctl rlv mode override` has been carried out and `rslbot ctl friends` is run
- **THEN** the listing is printed and `rlv status` still prints `rlv: override`

#### Scenario: In holding mode
- **WHEN** `rslbot ctl friends` is run in holding mode
- **THEN** `status` still prints `mode: holding`

## ADDED Requirements

### Requirement: Offer friendship command
`addfriend <avatar> [<message>]` SHALL send that avatar an offer of friendship, with the message when one is given and with the text `Will you be my friend?` otherwise. The avatar SHALL be given and resolved as for the `im` command. The command SHALL be answered with success, naming the avatar, once the offer has been handed to the simulator connection; success does not mean that the avatar agreed. The avatar SHALL be a friend once its acceptance arrives.

#### Scenario: Offer accepted
- **WHEN** `rslbot ctl addfriend "Ann Poe"` is run and Ann Poe accepts the offer in her viewer
- **THEN** `rslbot ctl friends` has a line for Ann Poe without another command

#### Scenario: With a message
- **WHEN** `rslbot ctl addfriend "Ann Poe" we met at the club` is run
- **THEN** Ann Poe's viewer shows the offer with `we met at the club`

#### Scenario: Offer not answered
- **WHEN** `rslbot ctl addfriend "Ann Poe"` was answered with success and Ann Poe does nothing
- **THEN** `rslbot ctl friends` has no line for her

#### Scenario: Unknown avatar
- **WHEN** `rslbot ctl addfriend "Nobody Here"` is run and the grid has no such avatar
- **THEN** the command exits with status 1 naming `Nobody Here` and no offer is sent

### Requirement: What addfriend refuses
`addfriend` SHALL be answered with an error and SHALL send nothing when the avatar is not connected to a region, when no avatar is given, when the avatar named is the bot's own or is a friend already, and when the avatar's Calling Cards folder, which the offer names as a viewer's does, cannot be found (see `permission-requests`, "A friendship offer that cannot be answered").

#### Scenario: Already a friend
- **WHEN** Jane Doe is a friend and `rslbot ctl addfriend "Jane Doe"` is run
- **THEN** the command exits with status 1 saying that she is a friend already, and nothing is sent

#### Scenario: Itself
- **WHEN** `rslbot ctl addfriend` is run with the UUID of the bot's own avatar
- **THEN** the command exits with status 1 and nothing is sent

#### Scenario: Between logins
- **WHEN** `rslbot ctl addfriend "Ann Poe"` is run while the bot is waiting to log in again
- **THEN** it prints that the avatar is not connected to a region and exits with status 1

#### Scenario: No avatar
- **WHEN** `rslbot ctl addfriend` is run
- **THEN** it exits with status 1 with an error about the arguments of `addfriend`

### Requirement: addfriend leaves the avatar and the restrictions alone
`addfriend` SHALL NOT move the avatar and SHALL NOT change the bot's placement mode or the held placement, and no RLV restriction SHALL be applied to it. The bot SHALL write a line to its operator log for every `addfriend` it carries out, naming the avatar, and for every one it refuses, with the reason.

#### Scenario: In holding mode
- **WHEN** `rslbot ctl addfriend "Ann Poe"` is run in holding mode with the avatar seated
- **THEN** the avatar stays seated and `status` still prints `mode: holding`

#### Scenario: Under sendim
- **WHEN** a collar holds `sendim` and `rslbot ctl addfriend "Ann Poe"` is run
- **THEN** the offer is sent as without the restriction

#### Scenario: Reading the log
- **WHEN** `rslbot ctl addfriend "Ann Poe"` has been carried out
- **THEN** the log has a line that says friendship was offered to Ann Poe, with her UUID
