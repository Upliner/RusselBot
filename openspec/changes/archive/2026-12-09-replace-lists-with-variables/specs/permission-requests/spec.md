## MODIFIED Requirements

### Requirement: Auto-accept rules
For every kind the bot SHALL have an auto-accept rule, which is either `all` or a list of entries, and a list of exceptions, which are entries too. An entry SHALL be a UUID or an avatar's name. A name SHALL be accepted as `First Last`, as `first.last`, or as a single word, which stands for last name `Resident`; names SHALL be compared without regard to letter case. Two entries SHALL be the same entry when they are the same UUID or, compared that way, the same name; a name and a UUID SHALL be different entries even when they belong to one avatar.

A rule SHALL be kept as a handler of `event-handlers`, with the action `accept $ev`, and as parameters of that handler, each a set (see `variables`):

| Kind | Handler | Event | Entries of its filter it always has | The entry on the kind's sets |
|---|---|---|---|---|
| `tp`, `tprequest`, `friend`, `inventory` | `accept-KIND` | the kind's `request` event | none | `$ev.sender.person in $params.avatars` |
| `group` | `accept-group` | `request:group` | `$ev.fee == 0` | `$ev.sender.person in $params.avatars or $ev.group in $params.groups` |
| `experience` | `accept-experience` | `request:experience` | none | `$ev.sender.person in $params.avatars or $ev.sender in $params.objects or $ev.experience in $params.experiences` |
| `anim`, `attach`, `controls`, `camera` | `accept-script` | `request:script` | none | one for each of the four, as "Script requests for several permissions" says |

The parameter `avatars` SHALL have the type `set<Avatar>`, `objects` the type `set<Object>`, `groups` the type `set<Group>` and `experiences` the type `set<Experience>`. In `accept-script` each permission SHALL have sets of its own, named with the permission and `_` in front: `anim_avatars` and `anim_objects`, and so for `attach`, `controls` and `camera`. A name entry SHALL be an element of the kind's set of avatars, and a UUID entry an element of every set of entries the kind has. The rule of a kind SHALL be `all` when its handler exists and has no entry on the kind's sets of entries. "Exceptions of a rule" says how exceptions are kept. A handler SHALL be made when a rule first needs it, with every parameter its kinds keep entries and exceptions in: a kind whose rule and exceptions were never anything but empty SHALL have none, but for the script permissions, which share a handler. A rule SHALL go with its handler: a kind whose handler is deleted has an empty list and no exceptions. The rules SHALL make no global variable.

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

### Requirement: Script requests for several permissions
The handler `accept-script`, for `request:script`, SHALL have one entry for each of `anim`, `attach`, `controls` and `camera` whose rule is not `all`: `$ev.permissions not contains KIND or $ev.sender.person in $params.KIND_avatars or $ev.sender in $params.KIND_objects`, and for `attach` and `controls` with `or $ev.granted contains KIND` after its first test. A request SHALL so be accepted by itself when, for every permission it asks for, the rule is `all`, an entry of the rule matches the request, or RLV grants the permission (see `rlv-restrictions`, "Acceptances that RLV switches on").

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
- **THEN** `accept-script` has the entry `$ev.permissions not contains anim or $ev.sender.person in $params.anim_avatars or $ev.sender in $params.anim_objects` again, and `perms status` prints `anim: none`

#### Scenario: On one list and not on the other
- **WHEN** the rule for `anim` is the list `Jane Doe`, the rule for `controls` is the list `John Roe`, and a script in an object of Jane Doe asks for both in one request
- **THEN** the request waits, and a request of the same object for animations alone is accepted

#### Scenario: A permission RLV grants
- **WHEN** the rule for `anim` is `all`, the rule for `attach` is an empty list, a collar holds `acceptpermission`, and a script asks for permission to trigger animations and to attach in one request
- **THEN** the entry for `attach` holds by `$ev.granted contains attach`, and `accept-script` accepts the request

#### Scenario: The handler as it is shown
- **WHEN** the config has no `perms` table and `rslbot ctl perms autoaccept anim "Jane Doe"` is run
- **THEN** `handler list` names `accept-script` and no `accept-anim`, `handler accept-script show` gives four expressions, one for each script permission, and `handler accept-script param anim_avatars show` gives Jane Doe

### Requirement: Exceptions of a rule
An exception SHALL be an element of the kind's sets of exceptions, as an entry is of its sets of entries: parameters of the kind's handler named as those are, with `except_` in front, `except_avatars`, `except_objects`, `except_groups` and `except_experiences`, and in `accept-script` `KIND_except_avatars` and `KIND_except_objects`. While such a set holds an element, the kind's handler SHALL have an entry that the request's value is `not in` it: `$ev.sender.person`, `$ev.sender`, `$ev.group` or `$ev.experience`. For a kind an object can ask for, the entry on the set of avatars SHALL be `$ev.sender.person is null or $ev.sender.person not in $params.except_avatars`, so that a request with no avatar behind it, which no avatar's entry matches, passes it. In `accept-script` each such entry SHALL begin as the kind's entry on its lists does, with the tests that the request does not ask for the permission or that RLV grants it. For a set that holds nothing there SHALL be no entry.

#### Scenario: Revoked under all
- **WHEN** the rule for `inventory` is `all` and `rslbot ctl perms revoke inventory "John Roe"` is run
- **THEN** the parameter `except_avatars` of `accept-inventory` holds John Roe, the handler has the expression `$ev.sender.person is null or $ev.sender.person not in $params.except_avatars`, and a notecard John Roe gives the avatar waits

#### Scenario: Auto-accepted again
- **WHEN** `rslbot ctl perms autoaccept inventory "John Roe"` is then run
- **THEN** `except_avatars` holds nothing and the handler `accept-inventory` has no entry in its filter

#### Scenario: One object of a listed owner
- **WHEN** the rule for `anim` is the list `Jane Doe`, its exceptions list the UUID of one of her objects, and a script in that object asks for permission to trigger animations
- **THEN** the handler `accept-script` has the expression `$ev.permissions not contains anim or $ev.sender not in $params.anim_except_objects`, and the request waits

#### Scenario: An exception under a script permission from everyone
- **WHEN** the rule for `anim` is `all` and its exceptions list `John Roe`
- **THEN** the handler `accept-script` has the expression `$ev.permissions not contains anim or $ev.sender.person is null or $ev.sender.person not in $params.anim_except_avatars`, and no entry on `anim_avatars` and `anim_objects`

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
A handler of a rule SHALL be one like any other, and so SHALL its parameters: the operator MAY add tests and commands to the handler, give it a pause, disable it or delete it, and change what its parameters hold. The short form SHALL add and remove only the entries of the filter that name the kind's own parameters, tests and expressions alike, and SHALL make again a handler or a parameter that is gone when a command needs it.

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
