# Spec Delta

## MODIFIED Requirements

### Requirement: Kinds of request
While connected, the bot SHALL read every teleport offer an avatar sends its avatar, every inventory offer an avatar or an object sends it, every script permission request a script makes of it, every invitation to a group it gets, every request of an avatar to be teleported to the bot's avatar, and every offer of friendship an avatar makes it. Each request SHALL have one or more kinds:

| Kind | Request |
|---|---|
| `tp` | a teleport offer from an avatar |
| `inventory` | an inventory offer, of an item or of a folder, from an avatar or from an object |
| `anim` | a script asks for permission to trigger animations on the avatar, or to override its animations |
| `attach` | a script asks for permission to attach its object to the avatar |
| `controls` | a script asks for permission to take the avatar's controls |
| `camera` | a script asks for permission to track the avatar's camera, or to control it |
| `group` | an invitation to join a group, sent by a member of that group |
| `tprequest` | an avatar asks to be teleported to the bot's avatar |
| `friend` | an offer of friendship from an avatar |
| `experience` | a script asks the avatar to take part in an experience |

A script permission request that names an experience SHALL have the kind `experience` and no other, and what it may ask for is said in "Experience requests". Any other script permission request SHALL have the kind of every permission it asks for, and one that asks for a permission without a kind in this table (to take money from the avatar, to teleport it, or any other) SHALL NOT be accepted, by itself or on command, and SHALL NOT be kept; no answer SHALL be sent for it. An invitation that carries nothing by which it can be answered SHALL NOT be kept either, and the operator log SHALL say so. Messages of other sorts that a viewer shows as a dialog (group notices, script dialogs) are not requests of this capability and SHALL be left unanswered; group notices are read as `group-chat` says.

#### Scenario: Request with two kinds
- **WHEN** a script asks for permission to trigger animations and to take controls in one request
- **THEN** the request has the kinds `anim` and `controls`

#### Scenario: Animation override
- **WHEN** a script asks for permission to override the avatar's animations
- **THEN** the request has the kind `anim`

#### Scenario: Request for money
- **WHEN** a script asks for permission to take money from the avatar and to trigger animations in one request
- **THEN** the bot sends no answer, the request cannot be accepted with `accept`, and the operator log says which permission stands in the way

#### Scenario: Folder offered
- **WHEN** an avatar offers the bot's avatar a folder
- **THEN** the bot has read a request of kind `inventory`

#### Scenario: Invitation
- **WHEN** Jane Doe invites the bot's avatar into the group `Builders`
- **THEN** the bot has read a request of kind `group`

#### Scenario: Friendship offered
- **WHEN** Ann Poe offers the bot's avatar friendship
- **THEN** the bot has read a request of kind `friend`

#### Scenario: Experience
- **WHEN** a script asks the avatar to take part in an experience
- **THEN** the bot has read a request of kind `experience`, and of no other kind

#### Scenario: Request to be teleported
- **WHEN** Jane Doe asks to be teleported to the bot's avatar
- **THEN** the bot has read a request of kind `tprequest`

### Requirement: Whom an entry stands for
An entry SHALL match a request as this table says, and in no other way:

| Request | A UUID entry matches when it is | A name entry matches when it is the name of |
|---|---|---|
| Teleport offer | the offering avatar's UUID | the offering avatar |
| Inventory offer from an avatar | the giving avatar's UUID | the giving avatar |
| Inventory offer from an object owned by an avatar | the owner's UUID | the owner |
| Inventory offer from an object owned by a group | never | never |
| Script permission request from an object owned by an avatar | the object's UUID or the owner's UUID | the owner |
| Script permission request from an object owned by a group | the object's UUID | never |
| Invitation to a group | the group's UUID or the inviter's UUID | the inviter |
| Request to be teleported to the bot's avatar | the asking avatar's UUID | the asking avatar |
| Friendship offer | the offering avatar's UUID | the offering avatar |
| Experience request from an object owned by an avatar | the experience's UUID, the object's UUID or the owner's UUID | the owner |
| Experience request from an object owned by a group | the experience's UUID or the object's UUID | never |

An avatar's name SHALL be compared as the grid gives it with the request, normalised as entries are, so that `Jane Resident`, `jane.resident` and `jane` are one name. The bot SHALL NOT look an entry up on the grid, and an entry that names no avatar or object the grid knows SHALL simply match nothing. An inventory offer from an object does not say which object sent it, so an object's UUID SHALL NOT match an inventory offer. A group's name SHALL NOT match an entry: a group is entered in a rule by its UUID. An experience's name SHALL NOT match an entry either: an experience is entered in a rule by its UUID.

#### Scenario: Owner by name
- **WHEN** the rule for `anim` is the list `Jane Doe` and a script in an object Jane Doe owns asks for permission to trigger animations
- **THEN** the entry matches the request

#### Scenario: Object by UUID
- **WHEN** the rule for `anim` lists the UUID of a dance ball and a script in that dance ball asks for permission to trigger animations
- **THEN** the entry matches the request, whoever owns the dance ball

#### Scenario: Owner by UUID
- **WHEN** the rule for `attach` lists Jane Doe's UUID and a script in an object she owns asks for permission to attach
- **THEN** the entry matches the request

#### Scenario: Single-word name
- **WHEN** the rule for `tp` is the list `sitbot` and the avatar `sitbot Resident` offers a teleport
- **THEN** the entry matches the request

#### Scenario: Group with an avatar's name
- **WHEN** the rule for `anim` is the list `Jane Doe` and a script in an object owned by a group named `Jane Doe` asks for permission to trigger animations
- **THEN** the entry does not match the request

#### Scenario: Object UUID and an inventory offer
- **WHEN** the rule for `inventory` lists the UUID of a vendor object and that object gives the avatar a notecard
- **THEN** the entry does not match the request

#### Scenario: Object's owner and an inventory offer
- **WHEN** the rule for `inventory` is the list `Jane Doe` and an object Jane Doe owns gives the avatar a notecard
- **THEN** the entry matches the request

#### Scenario: Group by UUID
- **WHEN** the rule for `group` lists the UUID of the group `Builders` and John Roe invites the avatar into `Builders`
- **THEN** the entry matches the request, whoever sent the invitation

#### Scenario: Inviter by name
- **WHEN** the rule for `group` is the list `Jane Doe` and Jane Doe invites the avatar into a group
- **THEN** the entry matches the request, whichever group it is

#### Scenario: Group with an avatar's name and an invitation
- **WHEN** the rule for `group` is the list `Jane Doe` and John Roe invites the avatar into a group named `Jane Doe`
- **THEN** the entry does not match the request

#### Scenario: Friend by name
- **WHEN** the rule for `friend` is the list `Ann Poe` and Ann Poe offers the avatar friendship
- **THEN** the entry matches the request

#### Scenario: Experience by UUID
- **WHEN** the rule for `experience` lists the UUID of an experience and a script of any object asks the avatar to take part in that experience
- **THEN** the entry matches the request, whoever owns the object

#### Scenario: Experience with an avatar's name
- **WHEN** the rule for `experience` is the list `Jane Doe` and a script in an object John Roe owns asks the avatar to take part in an experience named `Jane Doe`
- **THEN** the entry does not match the request

### Requirement: Requests that wait
A request that was not accepted by itself SHALL wait until it is accepted with `accept`, declined with `decline` or forgotten. The bot SHALL keep the latest teleport offer of each avatar, the latest request of each avatar to be teleported to the bot's avatar, the latest friendship offer of each avatar, the latest permission request of each script, an experience request among them, and every inventory offer, and for each of these five sorts at least the 100 it received last; when it forgets a request to keep to such a bound it SHALL forget the oldest. A request SHALL be forgotten once it has been accepted or declined, a waiting request to be teleported also when the bot sends that avatar a teleport offer for another reason, `sendtp` among them, and a waiting script permission request also when the same script asks again, whatever becomes of its newer request. All waiting requests SHALL be forgotten when the session ends, and a waiting script permission request also when the avatar leaves the region it was made in. A change of the rules SHALL NOT accept a request that is already waiting.

#### Scenario: Newer request of the same script
- **WHEN** a script whose permission request waits asks again
- **THEN** one request of that script waits, the later one

#### Scenario: Newer request that is accepted
- **WHEN** a script's request for permission to take controls waits, the script then asks for permission to trigger animations, and that request is accepted by itself
- **THEN** no request of that script waits

#### Scenario: Several offers of one avatar
- **WHEN** an avatar that is not auto-accepted gives the bot's avatar three items
- **THEN** three inventory offers wait

#### Scenario: Session lost
- **WHEN** requests wait and the session is lost
- **THEN** after the next login no request waits

#### Scenario: Rule added later
- **WHEN** a teleport offer from Jane Doe waits and `rslbot ctl perms autoaccept tp "Jane Doe"` is carried out
- **THEN** the avatar stays where it is, and the offer still waits for `accept tp`

#### Scenario: Declined
- **WHEN** Jane Doe's teleport offer waits and `rslbot ctl decline tp` is carried out
- **THEN** no teleport offer waits

#### Scenario: Friendship offered twice
- **WHEN** Ann Poe offers the avatar friendship twice and neither offer is accepted by itself
- **THEN** one friendship offer of Ann Poe waits, the later one

#### Scenario: Experience after a permission request
- **WHEN** a script's request for permission to take controls waits and the same script then asks the avatar to take part in an experience
- **THEN** one request of that script waits, of the kind `experience`

#### Scenario: Asked twice
- **WHEN** Jane Doe asks twice to be teleported to the bot's avatar and neither request is accepted by itself
- **THEN** one such request of Jane Doe waits, the later one

### Requirement: Perms status command
`perms status` SHALL take no arguments and SHALL be carried out whether or not the avatar is connected. It SHALL answer with one line for every kind, in the order `tp`, `inventory`, `anim`, `attach`, `controls`, `camera`, `group`, `tprequest`, `friend`, `experience`: the kind, a colon, and the rule as `all`, as `none` for an empty list, or as its entries separated by commas, followed by the word `except` and the exceptions separated by commas when the kind has exceptions. After these it SHALL print one line for every waiting request, oldest first, that starts with `waiting:` and gives the request's kinds, who sent it and, for an inventory offer, what is offered; for an experience request it gives the experience by its UUID and, once known, its name; for an invitation it gives the group by name and UUID, the inviter and, when joining costs L$, the fee.

#### Scenario: Rules from the config
- **WHEN** the config says `tp = ["Jane Doe"]` and `anim = "all"` under `[perms.autoaccept]` and `anim = ["01234567-9abc-defe-dcba-987654321000"]` under `[perms.except]`, and `rslbot ctl perms status` is run
- **THEN** it prints `tp: Jane Doe`, `inventory: none`, `anim: all except 01234567-9abc-defe-dcba-987654321000`, `attach: none`, `controls: none`, `camera: none`, `group: none`, `tprequest: none`, `friend: none` and `experience: none`, one to a line

#### Scenario: Waiting request shown
- **WHEN** a dance ball's request for permission to trigger animations and to take controls waits and `rslbot ctl perms status` is run
- **THEN** the answer has a line starting with `waiting:` that names `anim` and `controls`, the dance ball with its UUID, and its owner

#### Scenario: Between logins
- **WHEN** `rslbot ctl perms status` is run while the bot is waiting to log in again
- **THEN** it prints the ten rule lines and exits with status 0

#### Scenario: Waiting invitation shown
- **WHEN** Jane Doe's invitation into `Builders`, which costs L$250 to join, waits and `rslbot ctl perms status` is run
- **THEN** the answer has a line starting with `waiting:` that names `group`, `Builders` with its UUID, Jane Doe and `L$250`

#### Scenario: Waiting friendship offer shown
- **WHEN** Ann Poe's friendship offer waits and `rslbot ctl perms status` is run
- **THEN** the answer has a line starting with `waiting:` that names `friend` and Ann Poe with her UUID

### Requirement: Accept command
`accept <kind> [<who>]` SHALL accept one waiting request of that kind. For every kind but `group` that is: without `<who>` the one received last, and with `<who>`, an entry given as one argument, the one received last among those the entry matches (see "Whom an entry stands for"), or, when `<who>` is `#` and a number, the request with that number (see "Numbers of waiting requests"). For `group`, which invitation is accepted, what `<who>` may be, and the further argument `--pay` are said in "Accept group command", and what this requirement says of `<who>` and of more than one `<who>` SHALL NOT apply. The bot SHALL NOT look `<who>` up on the grid. A script permission request SHALL be found under each of its kinds, and accepting it SHALL grant everything it asks for, whichever of its kinds the command named. The command SHALL be answered with an error when the avatar is not connected to a region, when the kind is not one of the kinds, when `<who>` is neither a UUID, a name of one or two words nor `#` and a number, when more than one `<who>` is given, and when no request of that kind waits, or none from `<who>`; the last error SHALL name the kind and `<who>`. It SHALL be answered:

- for `tp` as `avatar-commands` says ("Accept a teleport offer on command");
- for `inventory` with success once the answer has been handed to the simulator connection, saying what was accepted and from whom, and with an error that leaves the offer waiting when the destination folder cannot be found;
- for `anim`, `attach`, `controls` and `camera` with success once the answer has been handed to the simulator connection, naming the object, its owner, and every permission that was granted;
- for `group` as "Accept group command" and "Paying the fee of an invitation" say;
- for `tprequest` as "Accepting a request to be teleported" says;
- for `friend` as "Accepting a friendship offer" says;
- for `experience` as "Accepting an experience request" says.

A request the command accepted SHALL be forgotten. `accept inventory`, `accept tprequest`, `accept friend`, `accept experience` and `accept` of a script permission request SHALL NOT change the bot's placement mode.

#### Scenario: Latest animation request
- **WHEN** two scripts' requests for permission to trigger animations wait and `rslbot ctl accept anim` is run
- **THEN** the script that asked last is granted the permission, the other request still waits, and the command exits with status 0

#### Scenario: Request of a named object
- **WHEN** two scripts' requests for permission to trigger animations wait and `rslbot ctl accept anim` is run with the UUID of the object that asked first
- **THEN** that object's script is granted the permission and the other request still waits

#### Scenario: Request of a named owner
- **WHEN** `rslbot ctl accept attach "Jane Doe"` is run and a request to attach from an object Jane Doe owns waits
- **THEN** that request is granted

#### Scenario: Request with two kinds
- **WHEN** a request for permission to trigger animations and to take controls waits and `rslbot ctl accept anim` is run
- **THEN** both permissions are granted, the answer names both, and no request waits under `controls`

#### Scenario: Inventory offer accepted on command
- **WHEN** an avatar that is not auto-accepted has given the bot's avatar an object and `rslbot ctl accept inventory` is run
- **THEN** the giver is told the offer was accepted and the command exits with status 0 naming the object and the giver

#### Scenario: Nothing waits
- **WHEN** `rslbot ctl accept anim` is run and no request of kind `anim` waits
- **THEN** the command exits with status 1 saying no such request waits, and nothing is sent

#### Scenario: Nothing from that avatar
- **WHEN** `rslbot ctl accept inventory "Jane Doe"` is run and only an offer from John Roe waits
- **THEN** the command exits with status 1 naming `inventory` and `Jane Doe`, and John Roe's offer still waits

#### Scenario: Request used once
- **WHEN** `rslbot ctl accept anim` has been carried out and is run again without a new request
- **THEN** the second command exits with status 1

#### Scenario: Offer by its number
- **WHEN** John Roe's three inventory offers wait as requests 4, 5 and 6 and `rslbot ctl accept inventory '#5'` is run
- **THEN** the second item is accepted, and requests 4 and 6 still wait

#### Scenario: Number of another kind
- **WHEN** request 7 is a teleport offer and `rslbot ctl accept anim '#7'` is run
- **THEN** the command exits with status 1 naming `anim` and `#7`, and the offer still waits

### Requirement: Decline command
`decline <kind> [<who>]` SHALL decline one waiting request of that kind and forget it. For every kind but `group` the request SHALL be found as `accept <kind> [<who>]` finds one, with the same errors when the kind is not one of the kinds, when `<who>` cannot be read, when more than one is given and when none waits. `decline group [<who>]` SHALL decline the one waiting invitation that `<who>` names, with `<who>` read, and more than one or none named answered, as "Accept group command" says. Declining SHALL send what this table says:

| Request | What declining does |
|---|---|
| Teleport offer | the offering avatar is told that the offer was declined |
| Inventory offer of an avatar | the giver is told that the offer was declined, the answer names the avatar's Trash folder as the place for what was offered, and the bot then moves what was offered to that folder itself |
| Inventory offer of an object | the offer is answered as a viewer answers one its user discards: what was offered is to go to the avatar's Trash folder |
| Request to be teleported to the bot's avatar | nothing is sent, as a viewer sends nothing; the request is forgotten |
| Friendship offer | the grid is told that the avatar declines; the bot tells the offering avatar nothing |
| Script permission request, an experience request among them | the script is told that it was granted nothing |
| Invitation to a group | as "Accepting and declining an invitation" says |

The Trash folder SHALL be found as the folder of an accepted inventory offer is (see "Accepting a request"); when it cannot be found, `decline inventory` SHALL be answered with an error and the offer SHALL keep waiting. What an avatar offers is in the inventory before the offer is answered, and a grid may leave it there when the offer is declined: the bot SHALL move the item or the folder that the offer names to the Trash folder, as a viewer does when its user declines. It SHALL move nothing else and SHALL delete nothing. The command SHALL be answered with an error when the avatar is not connected to a region, and with success once the answer has been handed to the simulator connection, or at once where nothing is sent, saying what was declined and whose it was, for an invitation naming the group and the inviter. It SHALL pay nothing and SHALL take no `--pay`. It SHALL NOT move the avatar or change the bot's placement mode, and no RLV restriction SHALL be applied to it. The bot SHALL decline no request by itself. It SHALL write a line to its operator log for every `decline` it carries out, saying what was declined, and for every one it refuses, with the reason.

#### Scenario: Declined
- **WHEN** Jane Doe's invitation into `Builders` waits and `rslbot ctl decline group Builders` is run
- **THEN** the grid is told that the avatar declines, the avatar is not in `Builders`, no invitation waits, and the command exits with status 0

#### Scenario: Another kind
- **WHEN** Jane Doe's teleport offer waits and `rslbot ctl decline tp "Jane Doe"` is run
- **THEN** Jane Doe is told that the offer was declined, the avatar stays where it is, no teleport offer waits, and the command exits with status 0 naming Jane Doe

#### Scenario: Latest of a kind
- **WHEN** two scripts' requests for permission to trigger animations wait and `rslbot ctl decline anim` is run
- **THEN** the script that asked last is told that it was granted nothing, and the other request still waits

#### Scenario: Request with two kinds
- **WHEN** a request for permission to trigger animations and to take controls waits and `rslbot ctl decline controls` is run
- **THEN** the script is granted neither permission, and no request waits under `anim`

#### Scenario: Avatar's item declined
- **WHEN** John Roe has given the avatar the notecard `Rules`, the offer waits, and `rslbot ctl decline inventory` is run
- **THEN** John Roe is told that the offer was declined, the notecard is in the avatar's Trash folder, and the command exits with status 0 naming the notecard and John Roe

#### Scenario: Grid that leaves a declined item where it is
- **WHEN** the grid has put the object `Mars Relay` that an avatar offers into the avatar's Objects folder and does not move it when the offer is declined, and `rslbot ctl decline inventory` is run
- **THEN** `Mars Relay` is in the avatar's Trash folder and not in Objects

#### Scenario: Avatar's folder declined
- **WHEN** an avatar has offered the folder `Outfit`, the offer waits, and `rslbot ctl decline inventory` is run
- **THEN** the folder `Outfit` is in the avatar's Trash folder

#### Scenario: Object's item declined
- **WHEN** the object `Vendor` has given the avatar the notecard `Rules`, the offer waits, and `rslbot ctl decline inventory` is run
- **THEN** the notecard is in the avatar's Trash folder and no inventory offer waits

#### Scenario: No inventory service
- **WHEN** an inventory offer waits, the simulator offers no inventory service, and `rslbot ctl decline inventory` is run
- **THEN** the command exits with status 1 saying why, nothing is sent, and the offer still waits

#### Scenario: Friendship declined
- **WHEN** Ann Poe's friendship offer waits and `rslbot ctl decline friend` is run
- **THEN** the grid is told that the avatar declines, Ann Poe is not a friend, and no friendship offer waits

#### Scenario: By number
- **WHEN** John Roe's three inventory offers wait as requests 4, 5 and 6 and `rslbot ctl decline inventory '#5'` is run
- **THEN** the second offer is declined, and requests 4 and 6 still wait

#### Scenario: Nothing waits
- **WHEN** `rslbot ctl decline tp` is run and no teleport offer waits
- **THEN** the command exits with status 1 saying no such request waits, and nothing is sent

#### Scenario: Unknown kind
- **WHEN** `rslbot ctl decline money` is run
- **THEN** the command exits with status 1 naming the kinds, and nothing is sent

#### Scenario: Under tplure
- **WHEN** Jane Doe's offer waits, a collar then holds `tplure`, and `rslbot ctl decline tp` is run
- **THEN** the offer is declined as without the restriction

#### Scenario: Seated bot stays seated
- **WHEN** the bot is in holding mode with the avatar seated and `rslbot ctl decline tp` is carried out
- **THEN** the avatar stays seated and the bot stays in holding mode

## ADDED Requirements

### Requirement: Numbers of waiting requests
The bot SHALL give every request a number when it begins to wait: 1 for the first after the bot starts, and one more for each that follows. A number SHALL NOT be given a second time while the bot process lives, also not after a session was lost. As the `<who>` of `accept` and `decline` of every kind but `group`, `#` followed by a number in digits SHALL name the waiting request with that number when it has the command's kind, and no other request.

#### Scenario: Counting up
- **WHEN** the bot has just started, and a teleport offer and then an inventory offer begin to wait
- **THEN** they have the numbers 1 and 2

#### Scenario: Accepted by rule
- **WHEN** request 2 was the last to wait, an offer is then accepted by itself, and another then begins to wait
- **THEN** that one has the number 3

#### Scenario: After a new login
- **WHEN** request 3 was the last before the session was lost, and a request begins to wait after the next login
- **THEN** it has the number 4, and `rslbot ctl accept tp '#3'` is answered with an error

#### Scenario: Number that does not wait
- **WHEN** `rslbot ctl decline inventory '#12'` is run and no request 12 waits
- **THEN** the command exits with status 1 naming `inventory` and `#12`, and nothing is sent

### Requirement: Experience requests
A script permission request SHALL be an experience request when it names an experience and asks for none of the permissions a viewer warns of: to take money from the avatar, and privileged access to land. An experience request SHALL be kept whatever else it asks for, permission to teleport the avatar included. One that asks for a permission a viewer warns of SHALL be read as a script permission request that names no experience.

#### Scenario: Experience that may teleport
- **WHEN** a script asks, for an experience, for permission to take controls, to trigger animations, to attach and to teleport the avatar
- **THEN** the request is kept as one of the kind `experience`

#### Scenario: Experience that asks for money
- **WHEN** a script names an experience and asks for permission to take money from the avatar
- **THEN** the bot sends no answer, nothing waits, and the operator log says which permission stands in the way

#### Scenario: Grid without experiences
- **WHEN** a simulator sends a script permission request without the part that names an experience
- **THEN** the request has the kinds of its permissions, as before

### Requirement: Learning the name of an experience
Before it decides an experience request the bot SHALL ask the grid for the experience's name, and SHALL wait for it no longer than it waits for the object's owner (see "Learning who is behind a request"). A request whose experience's name the bot has not learned SHALL be decided and shown by the experience's UUID. The name SHALL NOT take part in the rules, and the lookup SHALL NOT delay the bot's simulator traffic or the answer to any command.

#### Scenario: Name learned
- **WHEN** nothing is auto-accepted for `experience` and a script asks the avatar to take part in the experience `Linden Realms`
- **THEN** the request waits, and `perms waiting` gives `Linden Realms` in its line

#### Scenario: Grid does not answer
- **WHEN** the rule for `experience` lists an experience's UUID and the grid does not name that experience within 10 seconds
- **THEN** the request is accepted by itself all the same

### Requirement: Accepting an experience request
Accepting an experience request, by itself or on command, SHALL do what a viewer does when its user allows the experience: it SHALL grant the script every permission the request asked for, and SHALL send the grid nothing else. `accept experience` SHALL be answered with success once the answer has been handed to the simulator connection, naming the experience, the object and its owner. It SHALL NOT move the avatar or change the bot's placement mode.

#### Scenario: Accepted on command
- **WHEN** an experience request of `Game Board`, owned by Jane Doe, waits and `rslbot ctl accept experience` is run
- **THEN** the script is granted everything it asked for, no request waits, and the command exits with status 0 naming the experience, `Game Board` and Jane Doe

#### Scenario: Accepted by rule
- **WHEN** the rule for `experience` lists an experience's UUID and a script asks the avatar to take part in that experience
- **THEN** the bot grants it by itself, and the operator log says so

#### Scenario: By another kind
- **WHEN** an experience request that asks for permission to trigger animations waits and `rslbot ctl accept anim` is run
- **THEN** the command exits with status 1 saying no such request waits, and the experience request still waits

### Requirement: Accepting a request to be teleported
Accepting a request of an avatar to be teleported to the bot's avatar, by itself or on command, SHALL send that avatar a teleport offer to the avatar's position, as `sendtp` does and without a message. `accept tprequest` SHALL be answered with success, naming the avatar, once the offer has been handed to the simulator connection; success does not mean that the avatar came. It SHALL NOT move the bot's avatar or change the bot's placement mode.

#### Scenario: Accepted on command
- **WHEN** Jane Doe's request to be teleported waits and `rslbot ctl accept tprequest "Jane Doe"` is run
- **THEN** Jane Doe gets a teleport offer, no such request waits, and the command exits with status 0 naming her

#### Scenario: Accepted by rule
- **WHEN** the rule for `tprequest` is the list `Jane Doe` and Jane Doe asks to be teleported to the bot's avatar
- **THEN** the bot sends her a teleport offer by itself, and the operator log says so

#### Scenario: Not listed
- **WHEN** the rule for `tprequest` is the list `Jane Doe` and John Roe asks to be teleported to the bot's avatar
- **THEN** no offer is sent and the request waits

#### Scenario: Answered with sendtp
- **WHEN** Jane Doe's request waits and `rslbot ctl sendtp "Jane Doe" come along` is carried out
- **THEN** Jane Doe gets the offer with `come along`, and no request of hers waits

#### Scenario: Declined
- **WHEN** Jane Doe's request waits and `rslbot ctl decline tprequest` is run
- **THEN** nothing is sent, no such request waits, and the command exits with status 0 naming her

#### Scenario: Seated bot stays seated
- **WHEN** the bot is in holding mode with the avatar seated and a request to be teleported is accepted
- **THEN** the avatar stays seated and the bot stays in holding mode

### Requirement: Requests to be teleported under RLV
While RLV restrictions are in force, a request to be teleported that `tprequest` forbids SHALL be dropped when it arrives and SHALL NOT wait, and one for which `accepttprequest` is held SHALL be answered by the bot itself, whatever the rules and exceptions of the kind `tprequest` are (see `rlv-restrictions`). A request that waits SHALL NOT be dropped or accepted because a restriction is set or lifted later, and `accept tprequest` and `decline tprequest` SHALL NOT be refused by any restriction.

#### Scenario: Dropped
- **WHEN** the rule for the kind `tprequest` is `all`, a collar holds the restriction `tprequest`, and Jane Doe asks to be teleported to the bot's avatar
- **THEN** no offer is sent, nothing waits, and the operator log says the request was dropped because of `tprequest`

#### Scenario: Answered for RLV
- **WHEN** nothing is auto-accepted for the kind `tprequest`, a collar holds `accepttprequest`, and Jane Doe asks to be teleported to the bot's avatar
- **THEN** the bot sends her a teleport offer, nothing waits, and `perms status` shows the rule for `tprequest` as `none`

#### Scenario: Set while a request waits
- **WHEN** Jane Doe's request waits, a collar then holds the restriction `tprequest`, and `rslbot ctl accept tprequest` is run
- **THEN** Jane Doe gets a teleport offer

### Requirement: Accepting a friendship offer
Accepting a friendship offer, by itself or on command, SHALL answer it as a viewer does when its user accepts, naming the avatar's Calling Cards folder, which SHALL be found as the folder of an accepted inventory offer is. The offering avatar SHALL be a friend from then on (see `friend-list`). `accept friend` SHALL be answered with success once the answer has been handed to the simulator connection, naming the avatar. It SHALL NOT move the avatar or change the bot's placement mode.

#### Scenario: Accepted on command
- **WHEN** Ann Poe's friendship offer waits and `rslbot ctl accept friend "Ann Poe"` is run
- **THEN** the grid is told that the avatar accepts, `rslbot ctl friends` has a line for Ann Poe, and the command exits with status 0 naming her

#### Scenario: Accepted by rule
- **WHEN** the rule for `friend` is the list `Ann Poe` and Ann Poe offers the avatar friendship
- **THEN** the bot accepts by itself, and `rslbot ctl friends` has a line for Ann Poe

#### Scenario: Seated bot stays seated
- **WHEN** the bot is in holding mode with the avatar seated and a friendship offer is accepted
- **THEN** the avatar stays seated and the bot stays in holding mode

### Requirement: A friendship offer that cannot be answered
When the Calling Cards folder cannot be found (the simulator offers no inventory service, the avatar is in the middle of a teleport, or the grid does not answer in time) a friendship offer SHALL NOT be answered as accepted: one the bot was about to accept by itself SHALL wait for the operator, and `accept friend` SHALL be answered with an error and leave the offer waiting.

#### Scenario: No inventory service
- **WHEN** the rule for `friend` is `all`, the simulator offers no inventory service, and Ann Poe offers the avatar friendship
- **THEN** no answer is sent, the offer waits, and the operator log says why it was not accepted

#### Scenario: On command
- **WHEN** Ann Poe's offer waits, the simulator offers no inventory service, and `rslbot ctl accept friend` is run
- **THEN** the command exits with status 1 saying why, and the offer still waits

### Requirement: Rules of the kinds tprequest, friend and experience
The rules and exceptions of `tprequest`, `friend` and `experience` SHALL be changed with `perms autoaccept` and `perms revoke` as those of every kind are, and SHALL be empty when the bot starts. The deprecated `perms` table of the config (see `bot-config`) SHALL take none of the three: a config that names one of them there SHALL be refused as one that names an unknown kind is.

#### Scenario: Rule from the startup script
- **WHEN** the startup script has `perms autoaccept friend "Ann Poe"` and Ann Poe offers the avatar friendship
- **THEN** the bot accepts by itself

#### Scenario: Nothing by default
- **WHEN** no `perms` command was given and Ann Poe offers the avatar friendship
- **THEN** the offer waits

#### Scenario: In the config's table
- **WHEN** the config has `friend = "all"` under `[perms.autoaccept]`
- **THEN** the bot prints an error naming `perms.autoaccept.friend` and exits with status 2

### Requirement: Friendship offers and experience requests under RLV
No RLV restriction SHALL be applied to a friendship offer or to an experience request, when it arrives, when it is decided or when it is answered. `denypermission` SHALL NOT drop an experience request, and `acceptpermission` SHALL NOT have the bot accept one.

#### Scenario: Experience under denypermission
- **WHEN** a collar holds `denypermission`, nothing is auto-accepted for `experience`, and a script asks the avatar to take part in an experience that may attach objects
- **THEN** the request waits, and `rslbot ctl accept experience` accepts it

#### Scenario: Experience under acceptpermission
- **WHEN** a collar holds `acceptpermission` and a script asks the avatar to take part in an experience
- **THEN** the request waits

#### Scenario: Friendship under recvim
- **WHEN** a collar holds `recvim` and Ann Poe offers the avatar friendship
- **THEN** the offer is read and decided as without the restriction

### Requirement: Perms waiting command
`perms waiting` SHALL take no further arguments, SHALL be carried out whether or not the avatar is connected, and SHALL only read. It SHALL be answered with success and one line for each waiting request of another kind than `group`, in the order of their numbers, and with no text when none waits. A line SHALL have eleven fields separated by tabs, with a tab, line feed, carriage return or backslash in a field written as `\t`, `\n`, `\r` and `\\`.

#### Scenario: Two requests
- **WHEN** Jane Doe's teleport offer waits as request 7 and a dance ball's permission request as request 9
- **THEN** `perms waiting` prints two lines of eleven fields, that of 7 before that of 9

#### Scenario: None
- **WHEN** no request waits
- **THEN** `perms waiting` is answered with success and no text

#### Scenario: Invitation
- **WHEN** only an invitation into `Builders` waits
- **THEN** `perms waiting` is answered with no text, and `group invitations` lists the invitation

#### Scenario: Between logins
- **WHEN** `rslbot ctl perms waiting` is run while the bot is waiting to log in again
- **THEN** it prints nothing and exits with status 0

#### Scenario: With an argument
- **WHEN** `rslbot ctl perms waiting tp` is run
- **THEN** it exits with status 1 with an error about the arguments of `perms waiting`

### Requirement: What a line of perms waiting says of the request
The first field SHALL be the request's number, the second the time it arrived as seconds since 1970 in digits, and the third its kinds, separated by commas, in the order `perms status` has.

#### Scenario: Teleport offer
- **WHEN** Jane Doe's teleport offer waits as request 7
- **THEN** its line starts with `7`, the time it arrived and `tp`

#### Scenario: Two kinds
- **WHEN** a request for permission to trigger animations and to take controls waits
- **THEN** the third field of its line is `anim,controls`

### Requirement: What a line of perms waiting says is asked
The tenth field SHALL be the type of what an inventory offer offers, the UUID of an experience request's experience, and empty otherwise. The eleventh SHALL be the message of a teleport offer, of a request to be teleported or of a friendship offer, the name of what an inventory offer offers, the name of the experience or `?` when the bot has not learned it, and empty otherwise.

#### Scenario: Message of a teleport offer
- **WHEN** Jane Doe's teleport offer with the message `Join me in Ahern` waits
- **THEN** its line has an empty tenth field and `Join me in Ahern` as its eleventh

#### Scenario: Permission request
- **WHEN** a request for permission to trigger animations waits
- **THEN** the tenth and eleventh fields of its line are empty

#### Scenario: Inventory offer
- **WHEN** an offer of the notecard `Rules` waits
- **THEN** the tenth field of its line is `notecard` and the eleventh `Rules`

#### Scenario: Experience
- **WHEN** an experience request waits whose experience the grid has named `Linden Realms`
- **THEN** the third field of its line is `experience`, the tenth the experience's UUID and the eleventh `Linden Realms`

#### Scenario: Message of two lines
- **WHEN** a friendship offer's message has two lines
- **THEN** its line has the message with `\n` between them and stays one line

#### Scenario: Message of a request to be teleported
- **WHEN** Jane Doe's request to be teleported, with the message `may I come over?`, waits
- **THEN** the third field of its line is `tprequest` and the eleventh `may I come over?`

### Requirement: What a line of perms waiting says of the sender
The fourth field SHALL be `avatar` or `object`, as the sender is, the fifth the sender's UUID, or `?` for the object of an inventory offer, which the offer does not name, and the sixth the sender's name. For an object the seventh SHALL be `avatar` or `group`, as its owner is, or `?` while the simulator has not confirmed the owner the request names; the eighth the owner's UUID, or `?`; and the ninth the owner's name, or `?`. For an avatar these three SHALL be empty.

#### Scenario: Avatar
- **WHEN** Jane Doe's teleport offer waits
- **THEN** its line has `avatar`, Jane Doe's UUID and `Jane Doe` as its fourth to sixth fields, and its seventh to ninth are empty

#### Scenario: Object of an avatar
- **WHEN** the permission request of `Dance Ball`, owned by Jane Doe, waits
- **THEN** its line has `object`, the UUID of `Dance Ball`, `Dance Ball`, `avatar`, Jane Doe's UUID and `Jane Doe` as its fourth to ninth fields

#### Scenario: Object's inventory offer
- **WHEN** an object owned by Jane Doe has given the avatar a notecard and the offer waits
- **THEN** the fifth field of its line is `?`, and the seventh to ninth name Jane Doe as an avatar

#### Scenario: Object of a group
- **WHEN** the permission request of an object owned by a group waits
- **THEN** the seventh field of its line is `group`, and the eighth and ninth are `?`

#### Scenario: Owner not confirmed
- **WHEN** the simulator did not say who owns an object whose request names `Jane Doe` as its owner
- **THEN** the seventh and eighth fields of its line are `?` and the ninth is `Jane Doe`
