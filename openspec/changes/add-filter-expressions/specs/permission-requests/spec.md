## MODIFIED Requirements

### Requirement: Auto-accept rules
For every kind the bot SHALL have an auto-accept rule, which is either `all` or a list of entries, and a list of exceptions, which are entries too. An entry SHALL be a UUID or an avatar's name. A name SHALL be accepted as `First Last`, as `first.last`, or as a single word, which stands for last name `Resident`; names SHALL be compared without regard to letter case. Two entries SHALL be the same entry when they are the same UUID or, compared that way, the same name; a name and a UUID SHALL be different entries even when they belong to one avatar.

A rule SHALL be kept as a handler of `event-handlers` and lists of `value-lists`, the handler with the action `accept $ev`:

| Kind | Handler | Event | Entries of its filter it always has | The entry on the kind's lists |
|---|---|---|---|---|
| `tp`, `tprequest`, `friend`, `inventory` | `accept-KIND` | the kind's `request` event | none | `$ev.sender.person in accept-KIND` |
| `group` | `accept-group` | `request:group` | `$ev.fee == 0` | `$ev.sender.person in accept-group or $ev.group in accept-group-groups` |
| `experience` | `accept-experience` | `request:experience` | none | `$ev.sender.person in accept-experience or $ev.sender in accept-experience-objects or $ev.experience in accept-experience-ids` |
| `anim`, `attach`, `controls`, `camera` | `accept-script` | `request:script` | none | one for each of the four, as "Script requests for several permissions" says |

The list `accept-KIND` SHALL have the type `Avatar`, a list of objects the type `Object`, `accept-group-groups` the type `Group` and `accept-experience-ids` the type `Experience`. A name entry SHALL be an element of `accept-KIND`, and a UUID entry an element of `accept-KIND` and of every other list of entries the kind has. The rule of a kind SHALL be `all` when its handler exists and has no entry on the kind's lists of entries. "Exceptions of a rule" says how exceptions are kept. A handler SHALL be made when a rule first needs it, with every list its filter names: a kind whose rule and exceptions were never anything but empty SHALL have none, but for the script permissions, which share a handler.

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
- **THEN** the lists `accept-experience`, `accept-experience-objects` and `accept-experience-ids` each hold that UUID, and the one handler `accept-experience` is enabled with the expression that names the three lists

#### Scenario: No rule, no handler
- **WHEN** the config has no `perms` table and no `perms` command was run
- **THEN** `handler list` names no handler that starts with `accept-`, and `list` no list that starts with `accept-` or `except-`

#### Scenario: Rules of the config
- **WHEN** the config says `tp = ["Jane Doe"]` under `[perms.autoaccept]` and the startup script's first line is `handler list`
- **THEN** that line's answer already names `accept-tp`

#### Scenario: The sender or the group
- **WHEN** `rslbot ctl perms autoaccept group "Jane Doe"` is run
- **THEN** `handler accept-group show` gives the test `$ev.fee == 0` and the expression `$ev.sender.person in accept-group or $ev.group in accept-group-groups`, and `handler list` names no `accept-group:group`

### Requirement: Script requests for several permissions
The handler `accept-script`, for `request:script`, SHALL have one entry for each of `anim`, `attach`, `controls` and `camera` whose rule is not `all`: `$ev.permissions not contains KIND or $ev.sender.person in accept-KIND or $ev.sender in accept-KIND-objects`, and for `attach` and `controls` with `or $ev.granted contains KIND` after its first test. A request SHALL so be accepted by itself when, for every permission it asks for, the rule is `all`, an entry of the rule matches the request, or RLV grants the permission (see `rlv-restrictions`, "Acceptances that RLV switches on").

#### Scenario: Both from everyone
- **WHEN** `perms autoaccept anim all` and `perms autoaccept controls all` were run, and a script asks for permission to trigger animations and to take controls in one request
- **THEN** `accept-script` has an entry for `attach` and one for `camera` and none for `anim` or `controls`, and accepts the request

#### Scenario: One permission from everyone
- **WHEN** the rule for `anim` is `all` and a script asks for permission to trigger animations
- **THEN** `accept-script` accepts the request

#### Scenario: One of them from a list
- **WHEN** the rule for `anim` is `all`, the rule for `controls` is the list `Jane Doe`, and a script in an object of Jane Doe asks for both in one request
- **THEN** `accept-script` accepts the request, and the same request from an object of John Roe waits

#### Scenario: Both from lists
- **WHEN** the rules for `anim` and `controls` are both the list `Jane Doe` and a script in an object of Jane Doe asks for both in one request
- **THEN** `accept-script` accepts the request

#### Scenario: Back to a list
- **WHEN** the rule for `anim` is `all` and `rslbot ctl perms revoke anim all` is run
- **THEN** `accept-script` has the entry `$ev.permissions not contains anim or $ev.sender.person in accept-anim or $ev.sender in accept-anim-objects` again, and `perms status` prints `anim: none`

#### Scenario: On one list and not on the other
- **WHEN** the rule for `anim` is the list `Jane Doe`, the rule for `controls` is the list `John Roe`, and a script in an object of Jane Doe asks for both in one request
- **THEN** the request waits, and a request of the same object for animations alone is accepted

#### Scenario: A permission RLV grants
- **WHEN** the rule for `anim` is `all`, the rule for `attach` is an empty list, a collar holds `acceptpermission`, and a script asks for permission to trigger animations and to attach in one request
- **THEN** the entry for `attach` holds by `$ev.granted contains attach`, and `accept-script` accepts the request

#### Scenario: The handler as it is shown
- **WHEN** the config has no `perms` table and `rslbot ctl perms autoaccept anim "Jane Doe"` is run
- **THEN** `handler list` names `accept-script` and no `accept-anim`, `handler accept-script show` gives four expressions, one for each script permission, and `list accept-anim show` gives Jane Doe

### Requirement: Exceptions of a rule
An exception SHALL be an element of the kind's lists `except-KIND`, `except-KIND-objects`, `except-group-groups` and `except-experience-ids`, as an entry is of its lists of entries. While such a list holds an element, the kind's handler SHALL have an entry that the request's value is `not in` it: `$ev.sender.person`, `$ev.sender`, `$ev.group` or `$ev.experience`. For a kind an object can ask for, the entry on `except-KIND` SHALL be `$ev.sender.owner.kind == group or $ev.sender.person not in except-KIND`. In `accept-script` each such entry SHALL begin as the kind's entry on its lists does, with the tests that the request does not ask for the permission or that RLV grants it. For a list that holds nothing there SHALL be no entry.

#### Scenario: Revoked under all
- **WHEN** the rule for `inventory` is `all` and `rslbot ctl perms revoke inventory "John Roe"` is run
- **THEN** the list `except-inventory` holds John Roe, the handler `accept-inventory` has the expression `$ev.sender.owner.kind == group or $ev.sender.person not in except-inventory`, and a notecard John Roe gives the avatar waits

#### Scenario: Auto-accepted again
- **WHEN** `rslbot ctl perms autoaccept inventory "John Roe"` is then run
- **THEN** the list `except-inventory` holds nothing and the handler `accept-inventory` has no entry in its filter

#### Scenario: One object of a listed owner
- **WHEN** the rule for `anim` is the list `Jane Doe`, its exceptions list the UUID of one of her objects, and a script in that object asks for permission to trigger animations
- **THEN** the handler `accept-script` has the expression `$ev.permissions not contains anim or $ev.sender not in except-anim-objects`, and the request waits

#### Scenario: An exception under a script permission from everyone
- **WHEN** the rule for `anim` is `all` and its exceptions list `John Roe`
- **THEN** the handler `accept-script` has the expression `$ev.permissions not contains anim or $ev.sender.owner.kind == group or $ev.sender.person not in except-anim`, and no entry on the lists `accept-anim` and `accept-anim-objects`

#### Scenario: An avatar that offers a teleport
- **WHEN** the rule for `tp` is `all` and `rslbot ctl perms revoke tp "John Roe"` is run
- **THEN** the handler `accept-tp` has the test `$ev.sender.person not in except-tp`, and no expression

#### Scenario: An exception RLV overrides
- **WHEN** the rule for `controls` is `all`, its exceptions list `John Roe`, a collar holds `acceptpermission`, and a script in an object of John Roe asks for permission to take controls and to trigger animations, whose rule is `all` too
- **THEN** the request is accepted, since RLV grants `controls` whatever its exceptions are

### Requirement: Where a rule's handlers accept less
The handlers of a rule SHALL accept no request that the rule's entries and exceptions do not. They SHALL leave waiting these that an entry matches: a request from an object whose owner the grid has not confirmed, once the kind has an exception that is an avatar; an invitation whose inviter the bot has not learned, once `group` has such an exception; and an invitation that a name entry matches by an inviter the grid does not know (see "Whom an entry stands for").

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
- **THEN** the request waits, and without the exception it is accepted

### Requirement: A rule's handler that the operator changes
A handler or a list of a rule SHALL be one like any other: the operator MAY add tests and commands to the handler, give it a pause, disable it or delete it, and change the list. The short form SHALL add and remove only the entries of the filter that name the kind's own lists, tests and expressions alike, and SHALL make again a handler or a list that is gone when a command needs it.

#### Scenario: A further command
- **WHEN** the rule for `tp` is the list `Jane Doe`, the operator sets the action of `accept-tp` to `accept $ev` followed by `im $ev.sender "I am here"`, and Jane Doe offers the avatar a teleport
- **THEN** the avatar arrives where she offered, and she receives `I am here`

#### Scenario: A further test
- **WHEN** the operator has added the test `$ev.sender in $friends` to `accept-tp` and `rslbot ctl perms autoaccept tp "John Roe"` is run
- **THEN** the handler still has that test, the list `accept-tp` holds John Roe, and John Roe's offer is accepted only while he is a friend

#### Scenario: Deleted and made again
- **WHEN** the operator has run `handler accept-tp delete` and `rslbot ctl perms autoaccept tp "Jane Doe"` is run
- **THEN** the handler `accept-tp` is made as "Auto-accept rules" has it, and the list `accept-tp` holds what it held and Jane Doe

#### Scenario: An expression of the operator's
- **WHEN** the operator has added the expression `$ev.sender in $friends or $ev.text contains please` to `accept-tp`, and `rslbot ctl perms revoke tp "John Roe"` is run under the rule `all`
- **THEN** the handler has that expression and the test `$ev.sender.person not in except-tp`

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
- **THEN** the request is accepted, and without `acceptpermission` it waits
