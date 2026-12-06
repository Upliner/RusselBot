## MODIFIED Requirements

### Requirement: Auto-accept rules
For every kind the bot SHALL have an auto-accept rule, which is either `all` or a list of entries, and a list of exceptions, which are entries too. An entry SHALL be a UUID or an avatar's name. A name SHALL be accepted as `First Last`, as `first.last`, or as a single word, which stands for last name `Resident`; names SHALL be compared without regard to letter case. Two entries SHALL be the same entry when they are the same UUID or, compared that way, the same name; a name and a UUID SHALL be different entries even when they belong to one avatar.

A rule SHALL be kept as handlers of `event-handlers` and lists of `value-lists`, each handler with the action `accept $ev`:

| Kind | Handler | Event | Tests it always has | Test on its entries |
|---|---|---|---|---|
| `tp`, `tprequest`, `friend`, `inventory` | `accept-KIND` | the kind's `request` event | none | `$ev.sender.person in accept-KIND` |
| `anim`, `attach`, `controls`, `camera` | `accept-KIND` | `request:script` | `$ev.kind == KIND` | `$ev.sender.person in accept-KIND` |
| | `accept-KIND:object` | `request:script` | `$ev.kind == KIND` | `$ev.sender in accept-KIND-objects` |
| `group` | `accept-group` | `request:group` | `$ev.fee == 0` | `$ev.sender.person in accept-group` |
| | `accept-group:group` | `request:group` | `$ev.fee == 0` | `$ev.group in accept-group-groups` |
| `experience` | `accept-experience` | `request:experience` | none | `$ev.sender.person in accept-experience` |
| | `accept-experience:object` | `request:experience` | none | `$ev.sender in accept-experience-objects` |
| | `accept-experience:experience` | `request:experience` | none | `$ev.experience in accept-experience-ids` |

The list `accept-KIND` SHALL have the type `Avatar`, a list of objects the type `Object`, `accept-group-groups` the type `Group` and `accept-experience-ids` the type `Experience`. A name entry SHALL be an element of `accept-KIND`, and a UUID entry an element of `accept-KIND` and of every other list of entries the kind has. The rule of `tp`, `tprequest`, `friend`, `inventory`, `group` or `experience` SHALL be `all` when its handler `accept-KIND` has no test on its entries; "Script requests for several permissions" says when that of a script permission is. "Exceptions of a rule" says how exceptions are kept. A handler and a list SHALL be made when a rule first needs them: a kind whose rule and exceptions were never anything but empty SHALL have none.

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
- **THEN** `handler list` names `accept-tp`, enabled, `handler accept-tp show` gives the event `request:tp`, the test `$ev.sender.person in accept-tp` and the action `accept $ev`, and `list accept-tp show` gives the type `Avatar` and Jane Doe

#### Scenario: Everyone
- **WHEN** `rslbot ctl perms autoaccept inventory all` is run
- **THEN** `handler accept-inventory show` gives the event `request:inventory`, no test and the action `accept $ev`

#### Scenario: A UUID in every list
- **WHEN** `rslbot ctl perms autoaccept experience 01234567-9abc-defe-dcba-987654321000` is run
- **THEN** the lists `accept-experience`, `accept-experience-objects` and `accept-experience-ids` each hold that UUID, and the handlers `accept-experience`, `accept-experience:object` and `accept-experience:experience` are enabled

#### Scenario: No rule, no handler
- **WHEN** the config has no `perms` table and no `perms` command was run
- **THEN** `handler list` names no handler that starts with `accept-`, and `list` no list that starts with `accept-` or `except-`

#### Scenario: Rules of the config
- **WHEN** the config says `tp = ["Jane Doe"]` under `[perms.autoaccept]` and the startup script's first line is `handler list`
- **THEN** that line's answer already names `accept-tp`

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

### Requirement: Deciding a request
A request SHALL be accepted by itself when a handler of a rule (see "Auto-accept rules") accepts it: the request's event is the handler's, every test of the handler holds, and its `accept $ev` is carried out, which RLV restrictions hold as they hold what the bot does by itself. The tests of a kind's handlers SHALL hold for a request of that kind when the kind's rule is `all` or one of the rule's entries matches the request, and none of the kind's exceptions matches it, but for what "Script requests for several permissions" and "Where a rule's handlers accept less" say. The handlers SHALL be handed a request once, when it has begun to wait (see "Requests that wait"), in the order they were made among the handlers of `event-handlers`. A request SHALL be accepted whole or not at all: a script permission request of which one kind is not auto-accepted is not accepted by itself. A request that no handler accepts SHALL go on waiting for the operator. The bot SHALL NOT send a refusal for a request unless a `decline` command says so: the operator's, or one of a handler's action (see `event-handlers`, "Answering a request"). A teleport offer from an avatar the bot asked with `requesttp` SHALL be accepted as `avatar-commands` says, whatever the rules and exceptions of `tp` are.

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
- **THEN** the bot grants neither permission by itself, and the request waits as one request with the kinds `anim` and `controls`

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

### Requirement: Perms autoaccept and revoke commands
The control socket SHALL take `perms autoaccept <kind> <who>...` and `perms revoke <kind> <who>...`, where `<kind>` is one of the kinds and each `<who>` is one argument holding an entry, a UUID or an avatar's name, or the single argument `all`. They SHALL be a short form: each SHALL make the handlers and lists the kind's rule needs when there are none, enable the kind's handlers, and change the rule by what `handler` and `list` commands would do to them, as "Auto-accept rules" keeps a rule. A command that a handler or a list of that name no longer fits SHALL be answered with that handler's or list's own error. They SHALL be carried out whether or not the avatar is connected, and SHALL change the rules as follows:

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
- **WHEN** the operator has made the list `accept-tp` with the type `string`, and `rslbot ctl perms autoaccept tp "Jane Doe"` is run
- **THEN** the command exits with status 1 with the error `list accept-tp add` gives for that value, and no handler `accept-tp` is made

#### Scenario: From everyone to a list
- **WHEN** the rule for `tp` is `all` and `rslbot ctl perms revoke tp all` and then `rslbot ctl perms autoaccept tp "Jane Doe"` are run
- **THEN** the handler `accept-tp` has the test `$ev.sender.person in accept-tp` again, and the list holds Jane Doe only

### Requirement: Perms status command
`perms status` SHALL take no arguments and SHALL be carried out whether or not the avatar is connected. It SHALL answer with one line for every kind, in the order `tp`, `inventory`, `anim`, `attach`, `controls`, `camera`, `group`, `tprequest`, `friend`, `experience`: the kind, a colon, and the rule as `all`, as `none` for an empty list, or as its entries separated by commas, followed by the word `except` and the exceptions separated by commas when the kind has exceptions. A rule and its exceptions SHALL be read off the handlers and lists of "Auto-accept rules", a UUID that several lists of the kind hold being one entry. When a handler the kind's rule needs is disabled or gone, the kind's line SHALL end with `(off: `, the handler's name and `)`. After these it SHALL print one line for every waiting request, oldest first, that starts with `waiting:` and gives the request's kinds, who sent it and, for an inventory offer, what is offered; for an experience request it gives the experience by its UUID and, once known, its name; for an invitation it gives the group by name and UUID, the inviter and, when joining costs L$, the fee.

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
- **WHEN** the rule for `tp` is the list `Jane Doe` and `rslbot ctl list accept-tp add "John Roe"` is run
- **THEN** `perms status` prints `tp: Jane Doe, John Roe`, and John Roe's teleport offer is accepted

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
- A teleport offer for which `accepttp` is held SHALL be accepted by the bot itself, and a script permission request that asks for nothing but `attach` and `controls` SHALL be accepted by the bot itself while `acceptpermission` is in force, whatever the rules and exceptions of `tp`, `attach` and `controls` are; a request that asks for another permission too is left to the handlers of the rules, which read every permission it asks for (see `rlv-restrictions`, "Acceptances that RLV switches on").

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
- **THEN** the request waits, and with the rule for `attach` as `all` too it is accepted

## ADDED Requirements

### Requirement: Script requests for several permissions
The handler `accept-script`, for `request:script`, SHALL have the test `$ev.permissions in accept-script-kinds`. The list `accept-script-kinds`, of the type `RequestKind`, SHALL hold each of `anim`, `attach`, `controls` and `camera` whose rule is `all`. The handlers `accept-KIND` of those kinds SHALL accept only a request that asks for that one permission. A request for several permissions SHALL so be accepted by itself only when each of them has the rule `all`.

#### Scenario: Both from everyone
- **WHEN** `perms autoaccept anim all` and `perms autoaccept controls all` were run, and a script asks for permission to trigger animations and to take controls in one request
- **THEN** the list `accept-script-kinds` holds `anim` and `controls`, and `accept-script` accepts the request

#### Scenario: One permission from everyone
- **WHEN** the rule for `anim` is `all` and a script asks for permission to trigger animations
- **THEN** `accept-script` accepts the request

#### Scenario: One of them from a list
- **WHEN** the rule for `anim` is `all`, the rule for `controls` is the list `Jane Doe`, and a script in an object of Jane Doe asks for both in one request
- **THEN** the request waits, and a request of the same object for controls alone is accepted by `accept-controls`

#### Scenario: Both from lists
- **WHEN** the rules for `anim` and `controls` are both the list `Jane Doe` and a script in an object of Jane Doe asks for both in one request
- **THEN** the request waits

#### Scenario: Back to a list
- **WHEN** the rule for `anim` is `all` and `rslbot ctl perms revoke anim all` is run
- **THEN** the list `accept-script-kinds` no longer holds `anim`, and `perms status` prints `anim: none`

### Requirement: Exceptions of a rule
An exception SHALL be an element of the kind's lists `except-KIND`, `except-KIND-objects`, `except-group-groups` and `except-experience-ids`, as an entry is of its lists of entries. While such a list holds an element, every handler of the kind, and `accept-script` for a kind whose rule is `all`, SHALL have the test that the request's value is `not in` it: `$ev.sender.person`, `$ev.sender`, `$ev.group` or `$ev.experience`. For a list that holds nothing there SHALL be no test.

#### Scenario: Revoked under all
- **WHEN** the rule for `inventory` is `all` and `rslbot ctl perms revoke inventory "John Roe"` is run
- **THEN** the list `except-inventory` holds John Roe, the handler `accept-inventory` has the test `$ev.sender.person not in except-inventory`, and a notecard John Roe gives the avatar waits

#### Scenario: Auto-accepted again
- **WHEN** `rslbot ctl perms autoaccept inventory "John Roe"` is then run
- **THEN** the list `except-inventory` holds nothing and the handler `accept-inventory` has no test

#### Scenario: One object of a listed owner
- **WHEN** the rule for `anim` is the list `Jane Doe`, its exceptions list the UUID of one of her objects, and a script in that object asks for permission to trigger animations
- **THEN** the handlers `accept-anim` and `accept-anim:object` each have the test `$ev.sender not in except-anim-objects`, and the request waits

#### Scenario: An exception under a script permission from everyone
- **WHEN** the rule for `anim` is `all` and its exceptions list `John Roe`
- **THEN** the handler `accept-script` has the test `$ev.sender.person not in except-anim`

### Requirement: Where a rule's handlers accept less
The handlers of a rule SHALL accept no request that the rule's entries and exceptions do not. They SHALL leave waiting these that an entry matches: a request with no avatar behind it, a group's object or one whose owner the grid has not confirmed, once the kind has an exception that is an avatar; and, for `accept-script`, a request whose sender is an exception of any script permission with the rule `all`, also of one the request does not ask for.

#### Scenario: A group's object and no exception
- **WHEN** the rule for `anim` is `all` without exceptions and a script in an object that a group owns asks for permission to trigger animations
- **THEN** the request is accepted

#### Scenario: A group's object once an avatar is excepted
- **WHEN** the rule for `anim` is `all`, its exceptions list `John Roe`, and a script in an object that a group owns asks for permission to trigger animations
- **THEN** the request waits

#### Scenario: Excepted for another permission
- **WHEN** the rules for `anim` and `controls` are `all`, the exceptions of `controls` list `John Roe`, and a script in an object of John Roe asks for permission to trigger animations
- **THEN** the request waits

#### Scenario: Never more than the rule
- **WHEN** the rule for `anim` is the list `Jane Doe` and a script in an object John Roe owns says in its request that Jane Doe owns it
- **THEN** the request waits

### Requirement: The rate limit of a rule's handlers
Each handler of a rule SHALL have the rate limit of `event-handlers`: 50 firings in one minute unless `handler NAME rate` sets another. A handler that reaches it SHALL be disabled as any handler is, the requests it would have accepted SHALL wait, and `perms status` SHALL show the handler as off until `handler NAME enable`, or a `perms autoaccept` for its kind, enables it again.

#### Scenario: A flood of requests
- **WHEN** the rule for `anim` is `all` and 51 scripts each ask for permission to trigger animations within one minute
- **THEN** 50 requests are accepted, the last waits, and `perms status` prints `anim: all (off: accept-script)`

#### Scenario: Enabled again by the command
- **WHEN** `rslbot ctl perms autoaccept anim all` is then run
- **THEN** the command warns that `anim` was auto-accepted already, the handler `accept-script` is enabled, and `perms status` prints `anim: all`

### Requirement: A rule's handler that the operator changes
A handler or a list of a rule SHALL be one like any other: the operator MAY add tests and commands to the handler, give it a pause, disable it or delete it, and change the list. The short form SHALL add and remove only the tests that name the kind's own lists, and SHALL make again a handler or a list that is gone when a command needs it.

#### Scenario: A further command
- **WHEN** the rule for `tp` is the list `Jane Doe`, the operator sets the action of `accept-tp` to `accept $ev` followed by `im $ev.sender "I am here"`, and Jane Doe offers the avatar a teleport
- **THEN** the avatar arrives where she offered, and she receives `I am here`

#### Scenario: A further test
- **WHEN** the operator has added the test `$ev.sender in $friends` to `accept-tp` and `rslbot ctl perms autoaccept tp "John Roe"` is run
- **THEN** the handler still has that test, the list `accept-tp` holds John Roe, and John Roe's offer is accepted only while he is a friend

#### Scenario: Deleted and made again
- **WHEN** the operator has run `handler accept-tp delete` and `rslbot ctl perms autoaccept tp "Jane Doe"` is run
- **THEN** the handler `accept-tp` is made as "Auto-accept rules" has it, and the list `accept-tp` holds what it held and Jane Doe
