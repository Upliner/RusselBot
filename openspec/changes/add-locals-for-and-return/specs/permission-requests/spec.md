# Spec Delta

## MODIFIED Requirements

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


## ADDED Requirements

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
