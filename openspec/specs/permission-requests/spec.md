# permission-requests Specification

## Purpose

Answering what avatars and scripted objects ask of the bot's avatar and a viewer answers with a dialog: teleport offers and requests to be teleported, inventory offers, friendship offers, invitations to groups, and the requests of scripts for permissions and for experiences. The capability defines the kinds of request, the rules by which the bot accepts requests by itself, the requests that wait for the operator and their numbers, and the `perms`, `accept` and `decline` commands.

## Requirements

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

### Requirement: Auto-accept rules
For every kind the bot SHALL have an auto-accept rule, which is either `all` or a list of entries, and a list of exceptions, which are entries too. An entry SHALL be a UUID or an avatar's name. A name SHALL be accepted as `First Last`, as `first.last`, or as a single word, which stands for last name `Resident`; names SHALL be compared without regard to letter case. Two entries SHALL be the same entry when they are the same UUID or, compared that way, the same name; a name and a UUID SHALL be different entries even when they belong to one avatar.

A rule SHALL be kept as a handler of `event-handlers`, with the action `accept $ev` (for `accept-script` the action of "The action of accept-script"), and as parameters of that handler, each a set (see `variables`):

| Kind | Handler | Event | Entries of its filter it always has | The entry on the kind's sets |
|---|---|---|---|---|
| `tp`, `tprequest`, `friend`, `inventory` | `accept-KIND` | the kind's `request` event | none | `$ev.sender.person in $params.avatars` |
| `group` | `accept-group` | `request:group` | `$ev.fee == 0` | `$ev.sender.person in $params.avatars or $ev.group in $params.groups` |
| `experience` | `accept-experience` | `request:experience` | none | `$ev.sender.person in $params.avatars or $ev.sender in $params.objects or $ev.experience in $params.experiences` |
| `anim`, `attach`, `controls`, `camera` | `accept-script` | `request:script` | none | one for each of the four, in the condition of its if block, as "The action of accept-script" says |

The parameter `avatars` SHALL have the type `set<Avatar>`, `objects` the type `set<Object>`, `groups` the type `set<Group>` and `experiences` the type `set<Experience>`. In `accept-script` each permission SHALL have sets of its own, named with the permission and `_` in front: `anim_avatars` and `anim_objects`, and so for `attach`, `controls` and `camera`. A name entry SHALL be an element of the kind's set of avatars, and a UUID entry an element of every set of entries the kind has. The rule of a kind SHALL be `all` when its handler exists and has no entry on the kind's sets of entries: in its filter, and for a script permission in the condition of the permission's if block. "Exceptions of a rule" says how exceptions are kept. A handler SHALL be made when a rule first needs it, with every parameter its kinds keep entries and exceptions in: a kind whose rule and exceptions were never anything but empty SHALL have none, but for the script permissions, which share a handler. A rule SHALL go with its handler: a kind whose handler is deleted has an empty list and no exceptions. The rules SHALL make no global variable.

The bot SHALL start with the rules and exceptions its config gives (see `bot-config`), set up before the first command of the startup script is carried out, which without a `perms` table are an empty list and no exceptions for every kind. The `perms` commands SHALL change them while the bot runs; such a change SHALL last until the bot process ends, across session losses and logins, and SHALL NOT be written to the config.

#### Scenario: No perms table
- **WHEN** the config has no `perms` table
- **THEN** the rule of every kind is an empty list, and the bot accepts no request by itself except a teleport offer it asked for with `requesttp`

#### Scenario: Rules survive a session loss
- **WHEN** `rslbot ctl perms autoaccept anim all` has been carried out, the session is lost and the bot logs in again
- **THEN** the rule for `anim` is still `all`

#### Scenario: Rules are not saved
- **WHEN** `rslbot ctl perms autoaccept anim all` has been carried out and the bot is restarted with a config that has no `perms` table
- **THEN** the rule for `anim` is an empty list

#### Scenario: The handler of a list
- **WHEN** the config has no `perms` table and `rslbot ctl perms autoaccept tp "Jane Doe"` is run
- **THEN** `handler list` names `accept-tp`, enabled, `handler accept-tp show` gives the event `request:tp`, the test `$ev.sender.person in $params.avatars` and the action `accept $ev`, and `handler accept-tp param avatars show` gives the type `set<Avatar>` and Jane Doe

#### Scenario: Everyone
- **WHEN** `rslbot ctl perms autoaccept inventory all` is run
- **THEN** `handler accept-inventory show` gives the event `request:inventory`, no test and the action `accept $ev`

#### Scenario: A UUID in every list
- **WHEN** `rslbot ctl perms autoaccept experience 01234567-9abc-defe-dcba-987654321000` is run
- **THEN** the parameters `avatars`, `objects` and `experiences` of `accept-experience` each hold that UUID, and the handler is enabled with the expression that names the three

#### Scenario: No rule, no handler
- **WHEN** the config has no `perms` table and no `perms` command was run
- **THEN** `handler list` names no handler that starts with `accept-`, and `global` answers that there are no globals

#### Scenario: Rules of the config
- **WHEN** the config says `tp = ["Jane Doe"]` under `[perms.autoaccept]` and the startup script's first line is `handler list`
- **THEN** that line's answer already names `accept-tp`

#### Scenario: The sender or the group
- **WHEN** `rslbot ctl perms autoaccept group "Jane Doe"` is run
- **THEN** `handler accept-group show` gives the test `$ev.fee == 0` and the expression `$ev.sender.person in $params.avatars or $ev.group in $params.groups`, and `handler list` names no `accept-group:group`

#### Scenario: The parameters of a rule's handler
- **WHEN** the config has no `perms` table and `rslbot ctl perms autoaccept tp "Jane Doe"` is run
- **THEN** `handler accept-tp param` names `avatars`, a `set<Avatar>` with one element, and `except_avatars`, a `set<Avatar>` with none, and `global` answers that there are no globals

#### Scenario: Deleted with its handler
- **WHEN** the rule for `tp` is the list `Jane Doe` and `rslbot ctl handler accept-tp delete` is run
- **THEN** `perms status` prints `tp: none`, and Jane Doe's teleport offer waits

### Requirement: Whom an entry stands for
An entry SHALL match a request as this table says, and in no other way; "Where a rule's handlers accept less" says which of these matches the handlers of a rule leave waiting all the same:

| Request | A UUID entry matches when it is | A name entry matches when it is the name of |
|---|---|---|
| Teleport offer | the offering avatar's UUID | the offering avatar |
| Inventory offer from an avatar | the giving avatar's UUID | the giving avatar |
| Inventory offer from an object owned by an avatar | the owner's UUID | the owner |
| Inventory offer from an object owned by a group | never | never |
| Script permission request from an object owned by an avatar | the object's UUID or the owner's UUID | the owner |
| Script permission request from an object owned by a group | the object's UUID | never |
| Invitation to a group | the group's UUID or the inviter's UUID | the inviter, once the bot has learned who that is (see "Learning the group and the inviter of an invitation") |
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

#### Scenario: An inviter the grid does not know
- **WHEN** the rule for `group` is the list `Jane Doe` and an invitation names the inviter `Jane Doe`, of whom the grid finds no avatar
- **THEN** the entry does not match the request, and the invitation waits

### Requirement: Learning who is behind a request
A script permission request names its object and, as text only, the object's owner. Before it decides such a request the bot SHALL ask the simulator who owns the object, and SHALL take the owner to be an avatar with the name the request gave only when the simulator's answer names an avatar as the owner. When the simulator has not answered within 10 seconds the bot SHALL decide the request with the owner unknown: only the object's UUID can then match. An inventory offer from an object owned by an avatar names the owner by UUID only; the bot SHALL look that avatar's name up on the grid before it decides the offer, so that a name entry, and an `accept` command that names the owner, can match it. When the grid has not answered within 10 seconds, or has no service to ask, the bot SHALL decide the offer with the name unknown: only the owner's UUID can then match. Neither lookup SHALL delay the bot's simulator traffic or the answer to any command.

#### Scenario: Owner confirmed
- **WHEN** a script permission request says its object is owned by `Jane Doe` and the simulator answers that the object's owner is an avatar
- **THEN** the request is decided as one from an object of the avatar `Jane Doe` with that avatar's UUID

#### Scenario: Simulator does not answer
- **WHEN** the rule for `anim` is the list `Jane Doe`, a script in her object asks for permission to trigger animations, and the simulator does not say who owns the object within 10 seconds
- **THEN** the request is not accepted by itself and waits for the operator

#### Scenario: Owner's name looked up
- **WHEN** the rule for `inventory` is the list `Jane Doe` and an object owned by her gives the avatar an item
- **THEN** the bot looks the owner's name up and accepts the offer by itself

#### Scenario: Owner named for an offer that waits
- **WHEN** nothing is auto-accepted for `inventory` and an object owned by Jane Doe gives the avatar an item
- **THEN** the offer waits with its owner's name known, and `rslbot ctl accept inventory "Jane Doe"` accepts it

#### Scenario: Grid does not name the owner
- **WHEN** the rule for `inventory` lists Jane Doe's UUID, an object owned by her gives the avatar an item, and the grid does not answer the name lookup within 10 seconds
- **THEN** the offer is accepted by itself all the same

### Requirement: Deciding a request
A request SHALL be accepted by itself when a handler of a rule (see "Auto-accept rules") accepts it: the request's event is the handler's, every test of the handler holds, and its `accept $ev` is carried out, which RLV restrictions hold as they hold what the bot does by itself. The tests of a kind's handlers SHALL hold for a request of that kind when the kind's rule is `all` or one of the rule's entries matches the request, and none of the kind's exceptions matches it, but for what "Script requests for several permissions" and "Where a rule's handlers accept less" say. The handlers SHALL be handed a request once, when it has begun to wait (see "Requests that wait"), in the order they were made among the handlers of `event-handlers`. A request SHALL be accepted whole or not at all, but for a script permission request, which `accept-script` grants the permissions its rules cover and no other (see "Script requests for several permissions"). A request that no handler accepts SHALL go on waiting for the operator. The bot SHALL NOT send a refusal for a request unless a `decline` command says so: the operator's, or one of a handler's action (see `event-handlers`, "Answering a request"). A teleport offer from an avatar the bot asked with `requesttp` SHALL be accepted as `avatar-commands` says, whatever the rules and exceptions of `tp` are.

#### Scenario: Listed avatar
- **WHEN** the rule for `tp` is the list `Jane Doe` and Jane Doe offers the bot a teleport
- **THEN** the bot accepts the offer by itself

#### Scenario: Unlisted avatar
- **WHEN** the rule for `tp` is the list `Jane Doe` and John Roe offers the bot a teleport
- **THEN** the avatar stays where it is and the offer waits

#### Scenario: All with an exception
- **WHEN** the rule for `anim` is `all`, its exceptions list the UUID of one dance ball, and a script in that dance ball asks for permission to trigger animations
- **THEN** the request is not accepted by itself and waits

#### Scenario: Exception for one object of a listed owner
- **WHEN** the rule for `anim` is the list `Jane Doe`, its exceptions list the UUID of one of her objects, and a script in that object asks for permission to trigger animations
- **THEN** the request is not accepted by itself, while a request from another of her objects is

#### Scenario: Two kinds, both auto-accepted
- **WHEN** the rules for `anim` and `controls` are `all` and a script asks for permission to trigger animations and to take controls in one request
- **THEN** the bot grants both permissions

#### Scenario: Two kinds, one auto-accepted
- **WHEN** the rule for `anim` is `all`, the rule for `controls` is an empty list, and a script asks for permission to trigger animations and to take controls in one request
- **THEN** the bot grants the permission to trigger animations by itself and not the one to take controls, and the request no longer waits

#### Scenario: Exception and requesttp
- **WHEN** the exceptions of `tp` list `Jane Doe`, `rslbot ctl requesttp "Jane Doe"` has been carried out and Jane Doe sends her offer a minute later
- **THEN** the bot accepts the offer

#### Scenario: Asked once
- **WHEN** John Roe's teleport offer waits, `rslbot ctl perms autoaccept tp all` is carried out, and the avatar then enters another region
- **THEN** the offer still waits: the rules are not asked about it again

#### Scenario: Left to a scripted handler
- **WHEN** the rule for `tp` is an empty list, the handler `tp` of `event-handlers` is for `request:tp` with the test `$ev.sender in $friends` and the action `accept $ev`, and Jane Doe, a friend, offers the bot a teleport
- **THEN** no handler of the rules accepts the offer, and the handler `tp` accepts it

#### Scenario: Declined by a scripted handler
- **WHEN** the rule for `friend` is an empty list, the handler `nofriends` of `event-handlers` is for `request:friend` with the action `decline $ev`, and John Roe offers the bot friendship
- **THEN** the bot declines the offer as `rslbot ctl decline friend` would

#### Scenario: No refusal without a decline
- **WHEN** no handler has `decline` in its action and John Roe offers the bot friendship
- **THEN** the offer waits and John Roe's viewer is told nothing

### Requirement: Accepting a request
Accepting a request, by itself or on command, SHALL do what a viewer does when its user accepts the dialog:

- A teleport offer SHALL be accepted and the teleport followed, and the bot SHALL be put in manual mode before it acts (see `avatar-commands`, "Commands that suspend automatic placement"). When the offer cannot be accepted at that moment, for instance because another teleport is under way, an offer the bot was about to accept by itself SHALL wait for the operator instead.
- An inventory offer SHALL be answered as accepted, naming as the destination the folder directly under the top of My Inventory that the grid marks as the system folder for the offered item's type, or the top of My Inventory when there is no such folder or a folder was offered. The bot SHALL read the top level of the inventory to find that folder (see `inventory-list`, "Inventory is read on demand"). When the folder cannot be found (the simulator offers no inventory service, the avatar is in the middle of a teleport, or the grid does not answer in time) the offer SHALL NOT be answered: one the bot was about to accept by itself SHALL wait for the operator, and an `accept` command SHALL be answered with an error and leave the offer waiting.
- A script permission request SHALL be answered by granting the script every permission it asked for, or, where the `accept` of an action names the kinds to grant (see `event-handlers`, "Granting part of a request"), those of them that it asked for, and no other.

Accepting an inventory offer or a script permission request SHALL NOT move the avatar and SHALL NOT change the bot's placement mode.

#### Scenario: Teleport offer accepted by rule
- **WHEN** the bot holds a place and sits there, the rule for `tp` is the list `Jane Doe`, and Jane Doe offers the bot a teleport
- **THEN** the avatar arrives where Jane Doe offered, and the bot is in manual mode and does not return by itself

#### Scenario: Notecard accepted
- **WHEN** the rule for `inventory` is `all` and an avatar gives the bot's avatar a notecard
- **THEN** the giver is told the offer was accepted, and the notecard is in the avatar's Notecards folder

#### Scenario: No inventory service
- **WHEN** the rule for `inventory` is `all`, the simulator offers no inventory service, and an avatar gives the bot's avatar a notecard
- **THEN** no answer is sent, the offer waits, and the operator log says why it was not accepted

#### Scenario: Animation permission accepted
- **WHEN** the rule for `anim` is `all` and a dance ball's script asks for permission to trigger animations
- **THEN** the script is granted the permission and can animate the avatar

#### Scenario: Seated bot stays seated
- **WHEN** the bot is in holding mode with the avatar seated and a script permission request is accepted by itself
- **THEN** the avatar stays seated and the bot stays in holding mode

#### Scenario: Part of a request granted
- **WHEN** the rule for `anim` is `all`, the rule for `camera` is an empty list, and a script asks for permission to trigger animations and to track the camera
- **THEN** the script is granted the permission to trigger animations and not the one to track the camera, and its object can animate the avatar

### Requirement: Requests that wait
Every request the bot reads SHALL begin to wait, but one that RLV has the bot drop or accept (see "RLV restrictions come before the rules") and a teleport offer that answers a `requesttp`. It SHALL wait until it is accepted, by the rules or with `accept`, declined with `decline`, or forgotten. The bot SHALL keep the latest teleport offer of each avatar, the latest request of each avatar to be teleported to the bot's avatar, the latest friendship offer of each avatar, the latest permission request of each script, an experience request among them, and every inventory offer, and for each of these five sorts at least the 100 it received last; when it forgets a request to keep to such a bound it SHALL forget the oldest. A request SHALL be forgotten once it has been accepted or declined, a waiting request to be teleported also when the bot sends that avatar a teleport offer for another reason, `sendtp` among them, and a waiting script permission request also when the same script asks again, whatever becomes of its newer request. All waiting requests SHALL be forgotten when the session ends, and a waiting script permission request also when the avatar leaves the region it was made in. A change of the rules SHALL NOT accept a request that is already waiting.

#### Scenario: Newer request of the same script
- **WHEN** a script whose permission request waits asks again
- **THEN** one request of that script waits, the later one

#### Scenario: Newer request that is accepted
- **WHEN** a script's request for permission to take controls waits, the script then asks for permission to trigger animations, and that request is accepted by itself
- **THEN** no request of that script waits

#### Scenario: Newer offer that the rules accept
- **WHEN** Jane Doe's teleport offer waits, `rslbot ctl perms autoaccept tp "Jane Doe"` is carried out, and she sends another offer
- **THEN** the later offer is accepted by itself, and no teleport offer of Jane Doe waits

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

#### Scenario: Not seen waiting
- **WHEN** the rule for `anim` is `all`, a page of the web interface shows the waiting requests, and a dance ball's script asks for permission to trigger animations
- **THEN** the page never lists that request

### Requirement: Perms autoaccept and revoke commands
The control socket SHALL take `perms autoaccept <kind> <who>...` and `perms revoke <kind> <who>...`, where `<kind>` is one of the kinds and each `<who>` is one argument holding an entry, a UUID or an avatar's name, or the single argument `all`. They SHALL be a short form: each SHALL make the handler the kind's rule needs when there is none, with its parameters, enable it, and change the rule by what `handler` commands would do to it, as "Auto-accept rules" keeps a rule. A parameter of the handler that is gone SHALL be made again. A command that a parameter of that name no longer fits, being of another type, SHALL be answered with an error naming the parameter, its type and the type the rule keeps in it; one that a handler of that name no longer fits SHALL be answered with the error `handler NAME enable` gives for it. Either SHALL change nothing. They SHALL be carried out whether or not the avatar is connected, and SHALL change the rules as follows:

| Command | Effect | Warning when |
|---|---|---|
| `perms autoaccept <kind> all` | the kind's rule becomes `all`; its exceptions stay | the rule was `all` already |
| `perms autoaccept <kind> <who>` | the entry is taken out of the kind's exceptions, and is added to the rule when the rule is a list that does not hold it | neither changed anything |
| `perms revoke <kind> all` | the kind's rule becomes an empty list; its exceptions stay | the rule was an empty list already |
| `perms revoke <kind> <who>` | the entry is taken out of the rule when the rule is a list that holds it, and is added to the kind's exceptions when the rule is `all` | the rule is a list that does not hold the entry, or the entry was an exception already |

A command that is carried out SHALL be answered with success and one line for each `<who>`, saying what changed; the line for a `<who>` that the table gives a warning for SHALL start with `warning:` and say that it was auto-accepted, or not auto-accepted, already. The command SHALL be answered with an error, and SHALL change nothing, when the kind is not one of the kinds, when no `<who>` is given, when a `<who>` is neither `all`, a UUID nor a name of one or two words, and when `all` is given together with another `<who>`. A `perms` command SHALL NOT change the bot's placement mode.

#### Scenario: Adding an object and an avatar
- **WHEN** `rslbot ctl perms autoaccept inventory 01234567-9abc-defe-dcba-987654321000 Avatar1` is run and the rule for `inventory` is an empty list
- **THEN** the rule holds both entries and the command exits with status 0 with one line for each

#### Scenario: Already in the list
- **WHEN** `rslbot ctl perms autoaccept inventory Avatar1` is run and the rule for `inventory` already holds `Avatar1`
- **THEN** the command exits with status 0, prints a line starting with `warning:` that says `Avatar1` was auto-accepted already, and the rule is unchanged

#### Scenario: Everyone
- **WHEN** `rslbot ctl perms autoaccept anim all` is run
- **THEN** the rule for `anim` is `all`

#### Scenario: Revoking everything
- **WHEN** `rslbot ctl perms revoke inventory all` is run while the rule for `inventory` holds three entries
- **THEN** the rule is an empty list and no inventory offer is accepted by itself

#### Scenario: Revoking one of a list
- **WHEN** `rslbot ctl perms revoke anim 01234567-9abc-defe-dcba-987654321000` is run and the rule for `anim` is a list holding that UUID
- **THEN** the rule no longer holds it

#### Scenario: Revoking under all
- **WHEN** `rslbot ctl perms revoke anim 01234567-9abc-defe-dcba-987654321000` is run and the rule for `anim` is `all`
- **THEN** the UUID is an exception of `anim`, and requests from that object are no longer accepted by themselves

#### Scenario: Revoking what was not auto-accepted
- **WHEN** `rslbot ctl perms revoke anim 01234567-9abc-defe-dcba-987654321000` is run and the rule for `anim` is a list without that UUID
- **THEN** the command exits with status 0, prints a line starting with `warning:` that says it was not auto-accepted, and nothing changes

#### Scenario: Auto-accepting an exception again
- **WHEN** the rule for `anim` is `all` with one exception, and `rslbot ctl perms autoaccept anim` is run with that entry
- **THEN** `anim` has no exceptions

#### Scenario: Unknown kind
- **WHEN** `rslbot ctl perms autoaccept money all` is run
- **THEN** the command exits with status 1 naming the kinds, and nothing changes

#### Scenario: All among others
- **WHEN** `rslbot ctl perms autoaccept anim all Avatar1` is run
- **THEN** the command exits with status 1 and nothing changes

#### Scenario: Between logins
- **WHEN** `rslbot ctl perms autoaccept tp "Jane Doe"` is run while the bot is waiting to log in again
- **THEN** the command exits with status 0 and the rule applies from the next login on

#### Scenario: A name that is taken
- **WHEN** the operator has made the handler `accept-tp` with the parameter `avatars` of the type `string`, and `rslbot ctl perms autoaccept tp "Jane Doe"` is run
- **THEN** the command exits with status 1 with an error that names the parameter `avatars` and the types `string` and `set<Avatar>`, and the handler and its parameter are as they were

#### Scenario: From everyone to a list
- **WHEN** the rule for `tp` is `all` and `rslbot ctl perms revoke tp all` and then `rslbot ctl perms autoaccept tp "Jane Doe"` are run
- **THEN** the handler `accept-tp` has the test `$ev.sender.person in $params.avatars` again, and `avatars` holds Jane Doe only

#### Scenario: A parameter that is gone
- **WHEN** the operator has run `handler accept-tp disable` and `handler accept-tp param except_avatars delete` under the rule `all`, and `rslbot ctl perms revoke tp "John Roe"` is run
- **THEN** the parameter `except_avatars` is made again and holds John Roe, and the handler is enabled

### Requirement: Perms status command
`perms status` SHALL take no arguments and SHALL be carried out whether or not the avatar is connected. It SHALL answer with one line for every kind, in the order `tp`, `inventory`, `anim`, `attach`, `controls`, `camera`, `group`, `tprequest`, `friend`, `experience`: the kind, a colon, and the rule as `all`, as `none` for an empty list, or as its entries separated by commas, followed by the word `except` and the exceptions separated by commas when the kind has exceptions. A rule and its exceptions SHALL be read off the handlers of "Auto-accept rules" and their parameters, a UUID that several sets of the kind hold being one entry. When the handler of the kind's rule is disabled, the kind's line SHALL end with `(off: `, the handler's name and `)`. After these it SHALL print one line for every waiting request, oldest first, that starts with `waiting:` and gives the request's kinds, who sent it and, for an inventory offer, what is offered; for an experience request it gives the experience by its UUID and, once known, its name; for an invitation it gives the group by name and UUID, the inviter and, when joining costs L$, the fee.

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

#### Scenario: A handler switched off
- **WHEN** the rule for `tp` is the list `Jane Doe` and `rslbot ctl handler accept-tp disable` is run
- **THEN** `perms status` prints `tp: Jane Doe (off: accept-tp)`, and Jane Doe's teleport offer waits

#### Scenario: A list changed by hand
- **WHEN** the rule for `tp` is the list `Jane Doe` and `rslbot ctl handler accept-tp param avatars add "John Roe"` is run
- **THEN** `perms status` prints `tp: Jane Doe, John Roe`, and John Roe's teleport offer is accepted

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

### Requirement: Requests appear in the operator log
The bot SHALL write a line to its operator log for every request it reads, saying who sent it (an avatar with its name and UUID; an object with its name, its UUID where the request gives it, and its owner) and what it asks for (for an inventory offer what is offered, for a script permission request the kinds), and what became of it: that it waits, with the `rslbot ctl accept` command that accepts it, that RLV had the bot drop or accept it, or that it cannot be accepted, with the permission that stands in the way. The line of a request that waits SHALL be written when the handlers have been handed the request's event and have acted on it, and only if the request still waits then. For a request that a handler of a rule accepts, the lines `event-handlers`, "Handlers appear in the operator log", asks for SHALL take the place of the bot's: they SHALL start with `handler` and the handler's name, say who sent the request and what it asks for as the bot's lines do, and say that it was accepted, or, when the `accept` was refused, why. The bot SHALL write a line for every `perms autoaccept`, `perms revoke` and `accept` command of the operator it carries out, saying what changed or what was accepted, and for every such command it refuses, with the reason.

#### Scenario: Request that waits
- **WHEN** a dance ball owned by Jane Doe asks for permission to trigger animations and `anim` is not auto-accepted for it
- **THEN** the log has a line naming the dance ball, its UUID, Jane Doe and `anim`, and saying that `rslbot ctl accept anim` accepts it

#### Scenario: Request accepted by rule
- **WHEN** the rule for `inventory` is `all` and an avatar gives the bot's avatar a notecard
- **THEN** the log has a line that starts with `handler accept-inventory`, names the avatar and the notecard and says the offer was accepted, and no line saying that the offer waits

#### Scenario: Rule changed
- **WHEN** `rslbot ctl perms revoke anim all` is carried out
- **THEN** the log has a line saying that nothing is auto-accepted for `anim` any more

#### Scenario: Accept refused
- **WHEN** the rule for `tp` is `all`, a chair holds `unsit` while the avatar sits on it, and Jane Doe offers the bot a teleport
- **THEN** the log has a line that starts with `handler accept-tp`, names Jane Doe's offer and `unsit`, and after it the line saying that the offer waits and `rslbot ctl accept tp` accepts it

#### Scenario: One kind of several
- **WHEN** the rule for `anim` is `all`, the rule for `controls` is an empty list, and a script asks for both in one request
- **THEN** the log has no line of a handler for the request, since no handler's tests hold for it, and the line saying that it waits

#### Scenario: Accepted for RLV
- **WHEN** a collar holds `acceptpermission` and its script asks for permission to take controls
- **THEN** the log has a line of the bot naming the request and `acceptpermission`, and none of a handler

### Requirement: RLV restrictions come before the rules
While RLV restrictions are in force (see `rlv-restrictions`, "When restrictions are in force"), they SHALL be looked at before the auto-accept rules, before the wait for the operator and before the `accept` command, whatever "Deciding a request", "Requests that wait" and "Accept command" say:

- A teleport offer that `tplure` forbids SHALL be dropped when it arrives: it SHALL NOT be accepted, also not as the answer to a `requesttp`, and SHALL NOT wait for the operator. An offer that waits already SHALL NOT be accepted with `accept tp` while `tplure` forbids it, or while the avatar sits and `unsit` is in force, and SHALL keep waiting. An offer that the rules, a `requesttp` or `accepttp` would have the bot accept by itself while the avatar sits and `unsit` is in force SHALL wait for the operator instead.
- A script permission request with the kind `attach` or `controls` SHALL be dropped while `denypermission` is in force: it SHALL NOT be accepted, by itself or with `accept`, and SHALL NOT wait.
- A teleport offer for which `accepttp` is held SHALL be accepted by the bot itself, and the kinds `attach` and `controls` SHALL count as auto-accepted while `acceptpermission` is in force, whatever the rules and exceptions of `tp`, `attach` and `controls` are: the bot itself SHALL accept a request that asks for nothing else, and the handler of the rules one that asks for more (see `rlv-restrictions`, "Acceptances that RLV switches on").

The bot SHALL send no refusal for a request it drops. The rules and exceptions themselves SHALL NOT be changed by any restriction, and `perms status` SHALL show them as they are. Inventory offers SHALL be decided and accepted as they are without RLV. Restrictions SHALL be looked at when a request arrives and when it is to be accepted: a request that waits is not dropped or accepted because a restriction is set or lifted later. While RLV is off none of this SHALL apply.

#### Scenario: Auto-accepted avatar under tplure
- **WHEN** the rule for `tp` is `all`, a collar holds `tplure`, and Jane Doe offers the bot a teleport
- **THEN** the avatar stays where it is, the offer does not wait, and the operator log says it was dropped because of `tplure`

#### Scenario: Accept on command
- **WHEN** Jane Doe's offer waits, a collar then holds `tplure`, and `rslbot ctl accept tp "Jane Doe"` is run
- **THEN** the command exits with status 1 naming `tplure`, and the offer still waits

#### Scenario: Seated and held
- **WHEN** the rule for `tp` is `all`, a chair holds `unsit` while the avatar sits on it, and Jane Doe offers the bot a teleport
- **THEN** the avatar stays seated and the offer waits for the operator

#### Scenario: Accepted for RLV
- **WHEN** the rule for `controls` is an empty list, a collar holds `acceptpermission`, and the collar's script asks for permission to take controls
- **THEN** the bot grants it, and `rslbot ctl perms status` shows the rule for `controls` as an empty list

#### Scenario: Denied for RLV
- **WHEN** the rule for `attach` is `all`, a collar holds `denypermission`, and a script asks for permission to attach its object
- **THEN** the bot sends no answer and `rslbot ctl accept attach` finds no request

#### Scenario: Inventory offers are untouched
- **WHEN** a collar holds `tplure` and `denypermission`, the rule for `inventory` is `all`, and Jane Doe offers the bot a notecard
- **THEN** the bot accepts the notecard

#### Scenario: Set while a request waits
- **WHEN** a script's request for controls waits for the operator and a collar then says `@acceptpermission=add` to its owner
- **THEN** the request still waits, and the same script's next request is granted

#### Scenario: Another permission beside those RLV grants
- **WHEN** the rule for `anim` is `all`, the rule for `attach` is an empty list, a collar holds `acceptpermission`, and a script asks for permission to trigger animations and to attach in one request
- **THEN** the request is accepted whole, and without `acceptpermission` it is granted animations alone

### Requirement: Learning the group and the inviter of an invitation
An invitation names its group by UUID only and its inviter by name only, and says what joining costs. Before it decides an invitation the bot SHALL ask the grid for the group's profile (see `groups`, "Asking the grid for a group's profile"), for the group's name, and SHALL look the inviter's name up on the grid, where only an exact match of the full name counts, for the inviter's UUID. It SHALL wait for both for up to 10 seconds and SHALL then decide the invitation with what it has: without the inviter's UUID only the group's UUID and the inviter's name can match an entry, and an invitation whose group's name is not known is shown and named by the group's UUID. The fee of an invitation SHALL be the one the invitation itself gives, as a viewer shows it. Neither lookup SHALL delay the bot's simulator traffic or the answer to any command.

#### Scenario: Inviter by UUID
- **WHEN** the rule for `group` lists Jane Doe's UUID and Jane Doe invites the avatar into `Builders`
- **THEN** the bot looks her name up, finds her UUID, and accepts the invitation by itself

#### Scenario: Grid does not find the inviter
- **WHEN** the rule for `group` lists Jane Doe's UUID, she invites the avatar, and the grid does not answer the lookup of her name within 10 seconds
- **THEN** the invitation is not accepted by itself and waits for the operator, named by its group and by `Jane Doe`

#### Scenario: Group's name for an invitation that waits
- **WHEN** nothing is auto-accepted for `group` and John Roe invites the avatar into `Builders`
- **THEN** the invitation waits with the group's name known, and `rslbot ctl accept group Builders` accepts it

### Requirement: Invitations with a fee are not accepted by themselves
Whatever "Deciding a request" says, the bot SHALL accept an invitation by itself only when the invitation gives no fee: an invitation into a group that costs L$ to join SHALL wait for the operator, also when the rule for `group` is `all` or an entry matches it. The operator log SHALL say that the fee is why it waits.

#### Scenario: Free group of a listed inviter
- **WHEN** the rule for `group` is the list `Jane Doe` and Jane Doe invites the avatar into a group that costs nothing to join
- **THEN** the bot accepts the invitation by itself and the avatar is in the group

#### Scenario: Paid group under all
- **WHEN** the rule for `group` is `all` and Jane Doe invites the avatar into a group that costs L$250 to join
- **THEN** nothing is sent, nothing is paid, and the invitation waits; the log names the fee and the `rslbot ctl accept group` command with `--pay`

### Requirement: Accepting and declining an invitation
Accepting an invitation, by itself or on command, SHALL answer it as a viewer does when its user presses Join, and declining one SHALL answer it as a viewer does when its user presses Decline. Neither SHALL move the avatar or change the bot's placement mode, and no RLV restriction SHALL be applied to an invitation, when it arrives, when it is decided or when it is answered. The bot SHALL take an invitation as accepted when the grid lists the group among the avatar's groups (see `groups`, "The avatar's groups"): an invitation the bot accepted by itself whose group is not listed within 15 seconds SHALL be noted in the operator log as not confirmed, and SHALL NOT be answered a second time.

#### Scenario: Seated bot stays seated
- **WHEN** the bot is in holding mode with the avatar seated and an invitation is accepted by itself
- **THEN** the avatar stays seated, the bot stays in holding mode, and `group list` lists the group

#### Scenario: RLV does not apply
- **WHEN** a collar holds `recvim`, `sendim` and `setgroup`, the rule for `group` is `all`, and Jane Doe invites the avatar into a group without a fee
- **THEN** the bot accepts the invitation

### Requirement: Invitations that wait
An invitation that was not accepted by itself SHALL wait until it is accepted with `accept group`, declined with `decline group`, or forgotten. The bot SHALL keep the latest invitation into each group, and at least the 100 it received last; when it forgets one to keep to that bound it SHALL forget the oldest. A waiting invitation SHALL be forgotten when a newer one into the same group arrives, once it has been accepted or declined, when the avatar becomes a member of its group in another way, and when the session ends. A change of the rules SHALL NOT accept an invitation that is already waiting.

#### Scenario: Invited twice into one group
- **WHEN** Jane Doe and then John Roe invite the avatar into `Builders` and neither invitation is accepted by itself
- **THEN** one invitation into `Builders` waits, John Roe's

#### Scenario: Joined another way
- **WHEN** an invitation into the open group `Dancers` waits and `rslbot ctl group join <uuid>` makes the avatar a member of `Dancers`
- **THEN** no invitation into `Dancers` waits

#### Scenario: Session lost
- **WHEN** an invitation waits and the session is lost
- **THEN** after the next login no invitation waits

### Requirement: Accept group command
`accept group [<who>]` SHALL accept the one waiting invitation that `<who>` names. `<who>` SHALL be one argument and SHALL name an invitation when it is the UUID of the invitation's group or of its inviter, when it is the name of its group, compared without regard to letter case and as a whole, or when it is the name of its inviter in one of the forms of an entry (see "Auto-accept rules"). Without `<who>` every waiting invitation is named. The command SHALL be answered with an error, and SHALL answer no invitation, when the avatar is not connected to a region, when no invitation waits or none that `<who>` names, and when more than one is named; the last error SHALL say so and list each invitation that is named, with its group's UUID, its group's name and its inviter, so that the command can be given again with a UUID.

An invitation without a fee SHALL be answered as accepted, and the command SHALL be answered with success, naming the group and the inviter, when the grid lists the group among the avatar's groups, and with an error saying that the grid has not confirmed it when the group is not listed within 15 seconds. The invitation SHALL be forgotten once the answer has been sent, whatever the grid then says. `accept group` SHALL NOT change the bot's placement mode.

#### Scenario: By group name
- **WHEN** invitations into `Builders` and `Dancers` wait and `rslbot ctl accept group builders` is run
- **THEN** the avatar joins `Builders`, the invitation into `Dancers` still waits, and the command exits with status 0 naming `Builders` and the inviter

#### Scenario: By inviter
- **WHEN** Jane Doe's invitation into `Builders` waits and `rslbot ctl accept group "Jane Doe"` is run
- **THEN** the avatar joins `Builders`

#### Scenario: Only one waits
- **WHEN** one invitation waits and `rslbot ctl accept group` is run
- **THEN** that invitation is accepted

#### Scenario: Inviter of two groups
- **WHEN** Jane Doe's invitations into `Builders` and into `Dancers` wait and `rslbot ctl accept group "Jane Doe"` is run
- **THEN** the command exits with status 1, its error lists both groups with their UUIDs, and neither invitation is answered

#### Scenario: Several wait and none is named
- **WHEN** two invitations wait and `rslbot ctl accept group` is run
- **THEN** the command exits with status 1 listing both, and neither is answered

#### Scenario: Two groups with one name
- **WHEN** invitations into two groups named `Friends` wait and `rslbot ctl accept group Friends` is run
- **THEN** the command exits with status 1 listing the UUIDs of both groups

#### Scenario: Nothing from that avatar
- **WHEN** `rslbot ctl accept group "Jane Doe"` is run and only an invitation from John Roe waits
- **THEN** the command exits with status 1 naming `group` and `Jane Doe`, and John Roe's invitation still waits

### Requirement: Paying the fee of an invitation
`accept group` SHALL take `--pay <sum>`, before or after `<who>`, where `<sum>` is a whole number of L$ from 0 to 2147483647 written in digits only; any other sum SHALL be refused with an error naming it. An invitation that gives a fee greater than zero SHALL be accepted only when `--pay` is given with a sum that is not less than the fee; otherwise the command SHALL be refused with an error that names the fee and `--pay`, nothing SHALL be sent, and the invitation SHALL keep waiting. The fee, not the sum, is what the avatar pays, and it SHALL be paid as `payments`, "Fee for joining a group", says: only from an interface that may pay, within the limit and the lists, and with its outcome as a payment's; an invitation whose fee the bot refuses to pay SHALL keep waiting. `--pay` given for an invitation without a fee SHALL have no effect.

#### Scenario: Fee covered
- **WHEN** `payments.perms` has `ctl`, an invitation into `Builders` with a fee of L$250 waits, and `rslbot ctl accept group Builders --pay 250` is run
- **THEN** the avatar joins `Builders`, pays L$250, and the answer names `Builders` and `L$250`

#### Scenario: No sum
- **WHEN** an invitation into `Builders` with a fee of L$250 waits and `rslbot ctl accept group Builders` is run
- **THEN** the command exits with status 1 naming `L$250` and `--pay`, nothing is sent, and the invitation still waits

#### Scenario: Refused for the limit
- **WHEN** L$100 are left of the limit and `rslbot ctl accept group Builders --pay 250` is run for an invitation with a fee of L$250
- **THEN** the command exits with status 1 saying that L$100 are left, and the invitation still waits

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

### Requirement: Group invitations command
`group invitations` SHALL take no further arguments and SHALL be answered with success and one line for each waiting invitation, oldest first. A line SHALL have five fields separated by tabs: the group's UUID; the fee in L$, in digits, `0` for none; the inviter's UUID, or `?` when the bot has not learned it; the inviter's name; and the group's name, or `?` when the bot has not learned it; with a tab, line feed, carriage return or backslash in a name written as `\t`, `\n`, `\r` and `\\`. The answer SHALL have no text when no invitation waits. The command SHALL be held to what `groups` says of `group` commands that only read.

#### Scenario: Two invitations
- **WHEN** Jane Doe's invitation into `Builders`, with a fee of L$250, and then John Roe's into the free group `Dancers` wait
- **THEN** `group invitations` prints a line with the UUID of `Builders`, `250`, Jane Doe's UUID, `Jane Doe` and `Builders`, and then one with the UUID of `Dancers`, `0`, John Roe's UUID, `John Roe` and `Dancers`

#### Scenario: None
- **WHEN** no invitation waits
- **THEN** `group invitations` is answered with success and no text

### Requirement: Invitations appear in the operator log
For an invitation, the line "Requests appear in the operator log" asks for SHALL name the group by its UUID and, once known, its name, the inviter, and the fee when there is one, and SHALL give `rslbot ctl accept group` with the group's UUID, and with `--pay` and the fee when there is one, as the command that accepts it. The bot SHALL write a line for every `accept group` and `decline group` command it carries out or refuses, with the reason.

#### Scenario: Invitation that waits
- **WHEN** Jane Doe invites the avatar into `Builders`, which costs L$250, and `group` is not auto-accepted for her
- **THEN** the log has a line naming `Builders`, its UUID, Jane Doe and `L$250`, and saying that `rslbot ctl accept group <uuid> --pay 250` accepts it

### Requirement: Numbers of waiting requests
The bot SHALL give every request a number when it begins to wait: 1 for the first after the bot starts, and one more for each that follows. A request the rules accept has begun to wait and has a number as any other. A number SHALL NOT be given a second time while the bot process lives, also not after a session was lost. As the `<who>` of `accept` and `decline` of every kind but `group`, `#` followed by a number in digits SHALL name the waiting request with that number when it has the command's kind, and no other request.

#### Scenario: Counting up
- **WHEN** the bot has just started, and a teleport offer and then an inventory offer begin to wait
- **THEN** they have the numbers 1 and 2

#### Scenario: Accepted by rule
- **WHEN** request 2 was the last to wait, an offer is then accepted by the rules, and another then begins to wait
- **THEN** that one has the number 4: the offer the rules accepted was request 3

#### Scenario: Accepted for RLV
- **WHEN** request 2 was the last to wait, a teleport offer is then accepted because a collar holds `accepttp`, and another request then begins to wait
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

### Requirement: Script requests for several permissions
The handler `accept-script`, for `request:script`, SHALL grant a request the permissions it asks for whose rule covers it: the rule is `all` or one of its entries matches the request, and none of the permission's exceptions matches it. What RLV grants (see `rlv-restrictions`, "Acceptances that RLV switches on") SHALL be granted with them. A request of which no permission's rule covers one SHALL be left waiting, whatever RLV grants. The other permissions of a request granted in part SHALL NOT be granted.

#### Scenario: Both from everyone
- **WHEN** `perms autoaccept anim all` and `perms autoaccept controls all` were run, and a script asks for permission to trigger animations and to take controls in one request
- **THEN** `accept-script` grants both

#### Scenario: One permission from everyone
- **WHEN** the rule for `anim` is `all` and a script asks for permission to trigger animations
- **THEN** `accept-script` accepts the request

#### Scenario: One of them from a list
- **WHEN** the rule for `anim` is `all`, the rule for `controls` is the list `Jane Doe`, and a script in an object of Jane Doe asks for both in one request
- **THEN** `accept-script` grants both, and the same request from an object of John Roe is granted animations alone

#### Scenario: Both from lists
- **WHEN** the rules for `anim` and `controls` are both the list `Jane Doe` and a script in an object of Jane Doe asks for both in one request
- **THEN** `accept-script` grants both

#### Scenario: Back to a list
- **WHEN** the rule for `anim` is `all` and `rslbot ctl perms revoke anim all` is run
- **THEN** the if block for `anim` in the action of `accept-script` has the condition `$ev.permissions contains anim and ( $ev.sender.person in $params.anim_avatars or $ev.sender in $params.anim_objects )` again, and `perms status` prints `anim: none`

#### Scenario: On one list and not on the other
- **WHEN** the rule for `anim` is the list `Jane Doe`, the rule for `controls` is the list `John Roe`, and a script in an object of Jane Doe asks for both in one request
- **THEN** the script is granted animations and not controls, and the request no longer waits

#### Scenario: A permission RLV grants
- **WHEN** the rule for `anim` is `all`, the rule for `attach` is an empty list, a collar holds `acceptpermission`, and a script asks for permission to trigger animations and to attach in one request
- **THEN** `accept-script` grants both, `attach` as `$ev.granted` holds it

#### Scenario: Nothing but what RLV grants
- **WHEN** the rules for `anim` and `attach` are empty lists, a collar holds `acceptpermission`, and a script asks for permission to trigger animations and to attach in one request
- **THEN** `accept-script` grants nothing, and the request waits

#### Scenario: Nothing covered
- **WHEN** the rule for `anim` is the list `Jane Doe` and a script in an object of John Roe asks for permission to trigger animations and to take controls
- **THEN** the request waits whole, and `accept anim` grants both

#### Scenario: The handler as it is shown
- **WHEN** the config has no `perms` table and `rslbot ctl perms autoaccept anim "Jane Doe"` is run
- **THEN** `handler list` names `accept-script` and no `accept-anim`, `handler accept-script show` gives no filter entry and the action of "The action of accept-script" with four if blocks, one for each script permission, and `handler accept-script param anim_avatars show` gives Jane Doe

### Requirement: Exceptions of a rule
An exception SHALL be an element of the kind's sets of exceptions, as an entry is of its sets of entries: parameters of the kind's handler named as those are, with `except_` in front, `except_avatars`, `except_objects`, `except_groups` and `except_experiences`, and in `accept-script` `KIND_except_avatars` and `KIND_except_objects`. While such a set holds an element, the kind's handler SHALL have an entry that the request's value is `not in` it: `$ev.sender.person`, `$ev.sender`, `$ev.group` or `$ev.experience`. For a kind an object can ask for, the entry on the set of avatars SHALL be `$ev.sender.person is null or $ev.sender.person not in $params.except_avatars`, so that a request with no avatar behind it, which no avatar's entry matches, passes it. In `accept-script` each such entry SHALL be a part of the condition of the permission's if block, joined to it with `and`. For a set that holds nothing there SHALL be no entry.

#### Scenario: Revoked under all
- **WHEN** the rule for `inventory` is `all` and `rslbot ctl perms revoke inventory "John Roe"` is run
- **THEN** the parameter `except_avatars` of `accept-inventory` holds John Roe, the handler has the expression `$ev.sender.person is null or $ev.sender.person not in $params.except_avatars`, and a notecard John Roe gives the avatar waits

#### Scenario: Auto-accepted again
- **WHEN** `rslbot ctl perms autoaccept inventory "John Roe"` is then run
- **THEN** `except_avatars` holds nothing and the handler `accept-inventory` has no entry in its filter

#### Scenario: One object of a listed owner
- **WHEN** the rule for `anim` is the list `Jane Doe`, its exceptions list the UUID of one of her objects, and a script in that object asks for permission to trigger animations
- **THEN** the if block for `anim` of `accept-script` has the condition `$ev.permissions contains anim and ( $ev.sender.person in $params.anim_avatars or $ev.sender in $params.anim_objects ) and ( $ev.sender.person is null or $ev.sender.person not in $params.anim_except_avatars ) and $ev.sender not in $params.anim_except_objects`, since the UUID is in both sets of exceptions, and the request waits

#### Scenario: An exception under a script permission from everyone
- **WHEN** the rule for `anim` is `all` and its exceptions list `John Roe`
- **THEN** the if block for `anim` of `accept-script` has the condition `$ev.permissions contains anim and ( $ev.sender.person is null or $ev.sender.person not in $params.anim_except_avatars )`, with no entry on `anim_avatars` and `anim_objects`

#### Scenario: An avatar that offers a teleport
- **WHEN** the rule for `tp` is `all` and `rslbot ctl perms revoke tp "John Roe"` is run
- **THEN** the handler `accept-tp` has the test `$ev.sender.person not in $params.except_avatars`, and no expression

#### Scenario: An exception RLV overrides
- **WHEN** the rule for `controls` is `all`, its exceptions list `John Roe`, a collar holds `acceptpermission`, and a script in an object of John Roe asks for permission to take controls and to trigger animations, whose rule is `all` too
- **THEN** the request is accepted, since RLV grants `controls` whatever its exceptions are

#### Scenario: An invitation keeps the plain test
- **WHEN** the rule for `group` is `all` and `rslbot ctl perms revoke group "John Roe"` is run
- **THEN** the handler `accept-group` has the test `$ev.sender.person not in $params.except_avatars` and no test with `is null`, and an invitation whose inviter the bot has not learned waits

### Requirement: Where a rule's handlers accept less
The handlers of a rule SHALL accept no request that the rule's entries and exceptions do not. They SHALL leave waiting these that an entry matches: an invitation whose inviter the bot has not learned, once `group` has an exception that is an avatar; and an invitation that a name entry matches by an inviter the grid does not know (see "Whom an entry stands for").

#### Scenario: A group's object and no exception
- **WHEN** the rule for `anim` is `all` without exceptions and a script in an object that a group owns asks for permission to trigger animations
- **THEN** the request is accepted

#### Scenario: A group's object once an avatar is excepted
- **WHEN** the rule for `anim` is `all`, its exceptions list `John Roe`, and a script in an object that a group owns asks for permission to trigger animations
- **THEN** the request is accepted, since a group's object is no avatar's

#### Scenario: Excepted for another permission
- **WHEN** the rules for `anim` and `controls` are `all`, the exceptions of `controls` list `John Roe`, and a script in an object of John Roe asks for permission to trigger animations
- **THEN** the request is accepted, and one of the same object for controls waits

#### Scenario: Never more than the rule
- **WHEN** the rule for `anim` is the list `Jane Doe` and a script in an object John Roe owns says in its request that Jane Doe owns it
- **THEN** the request waits

#### Scenario: An owner that is not confirmed
- **WHEN** the rule for `anim` is `all`, its exceptions list `John Roe`, and a script asks for permission to trigger animations from an object of which the grid has not said who owns it
- **THEN** the request is accepted, as it is without the exception: an exception that is an avatar matches no request that has no avatar behind it

#### Scenario: An inviter the bot has not learned
- **WHEN** the rule for `group` is `all`, its exceptions list `John Roe`, and an invitation names an inviter of whom the grid finds no avatar
- **THEN** the invitation waits, since the rules match an inviter by the name the invitation gives

### Requirement: The rate limit of a rule's handlers
Each handler of a rule SHALL have the rate limit of `event-handlers`: 50 firings in one minute unless `handler NAME rate` sets another. A handler that reaches it SHALL be disabled as any handler is, the requests it would have accepted SHALL wait, and `perms status` SHALL show the handler as off until `handler NAME enable`, or a `perms autoaccept` for its kind, enables it again.

#### Scenario: A flood of requests
- **WHEN** the rule for `anim` is `all` and 51 scripts each ask for permission to trigger animations within one minute
- **THEN** 50 requests are accepted, the last waits, and `perms status` prints `anim: all (off: accept-script)`

#### Scenario: Enabled again by the command
- **WHEN** `rslbot ctl perms autoaccept anim all` is then run
- **THEN** the command warns that `anim` was auto-accepted already, the handler `accept-script` is enabled, and `perms status` prints `anim: all`

### Requirement: A rule's handler that the operator changes
A handler of a rule SHALL be one like any other, and so SHALL its parameters: the operator MAY add tests and commands to the handler, give it a pause, disable it or delete it, and change what its parameters hold. The short form SHALL add and remove only the entries of the filter that name the kind's own parameters, tests and expressions alike, and in `accept-script` the lines of "The action of accept-script", and SHALL make again a handler or a parameter that is gone when a command needs it.

#### Scenario: A further command
- **WHEN** the rule for `tp` is the list `Jane Doe`, the operator sets the action of `accept-tp` to `accept $ev` followed by `im $ev.sender "I am here"`, and Jane Doe offers the avatar a teleport
- **THEN** the avatar arrives where she offered, and she receives `I am here`

#### Scenario: A further test
- **WHEN** the operator has added the test `$ev.sender in $friends` to `accept-tp` and `rslbot ctl perms autoaccept tp "John Roe"` is run
- **THEN** the handler still has that test, its parameter `avatars` holds John Roe, and John Roe's offer is accepted only while he is a friend

#### Scenario: Deleted and made again
- **WHEN** the operator has run `handler accept-tp delete` and `rslbot ctl perms autoaccept tp "Jane Doe"` is run
- **THEN** the handler `accept-tp` is made as "Auto-accept rules" has it, and its parameter `avatars` holds Jane Doe alone, since what it held went with the handler

#### Scenario: An expression of the operator's
- **WHEN** the operator has added the expression `$ev.sender in $friends or $ev.text contains please` to `accept-tp`, and `rslbot ctl perms revoke tp "John Roe"` is run under the rule `all`
- **THEN** the handler has that expression and the test `$ev.sender.person not in $params.except_avatars`

### Requirement: The action of accept-script
The action of `accept-script` SHALL be: `local grant type set<RequestKind>`; for `anim`, `attach`, `controls` and `camera` in turn, an if block with the permission's condition and the one line `local grant add KIND`; the block `if $locals.grant is empty`, `return`, `end if`; the block `for kind in $ev.granted`, `local grant add $locals.kind`, `end for`; and `accept $ev $locals.grant`. Its filter SHALL have no entry of the short form.

#### Scenario: A fresh handler
- **WHEN** the config has no `perms` table and `rslbot ctl perms autoaccept camera all` is run
- **THEN** `handler accept-script show` gives that action, with the condition `$ev.permissions contains camera` for `camera` and conditions on the empty sets for the other three

#### Scenario: Every script's request fires it
- **WHEN** the rule for `anim` is `all` and a script asks for permission to take controls alone
- **THEN** `accept-script` fires, ends at its `return`, the request waits, and the firing counts towards the handler's rate limit

### Requirement: The condition of a script permission
The condition of the if block for a script permission KIND SHALL be `$ev.permissions contains KIND`, followed, where the rule is not `all`, by `and ( $ev.sender.person in $params.KIND_avatars or $ev.sender in $params.KIND_objects )`, and by `and` with each entry that "Exceptions of a rule" gives the permission. `perms status` SHALL read the rule and the exceptions of KIND from that condition, as it reads them from the filter of the other kinds' handlers.

#### Scenario: All with an exception
- **WHEN** the rule for `controls` is `all` and its exceptions list the UUID of one chair
- **THEN** the if block for `controls` has the condition `$ev.permissions contains controls and ( $ev.sender.person is null or $ev.sender.person not in $params.controls_except_avatars ) and $ev.sender not in $params.controls_except_objects`, the UUID being in both sets of exceptions, and `perms status` prints `controls: all` with that exception

### Requirement: The operator's lines in accept-script
When the short form writes the action of `accept-script`, it SHALL keep the lines after its line `accept $ev $locals.grant` as they are, as the operator's. Where the action holds no such line, the short form's lines SHALL be put in front of the action. Lines the operator changed among the short form's SHALL be written anew.

#### Scenario: A further command
- **WHEN** the operator has added the line `say "permissions granted"` after `accept $ev $locals.grant`, and `rslbot ctl perms autoaccept controls all` is then run
- **THEN** the action still ends with `say "permissions granted"`, and the if block for `controls` has the condition `$ev.permissions contains controls`
