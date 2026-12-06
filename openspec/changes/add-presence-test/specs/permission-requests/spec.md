## MODIFIED Requirements

### Requirement: Exceptions of a rule
An exception SHALL be an element of the kind's lists `except-KIND`, `except-KIND-objects`, `except-group-groups` and `except-experience-ids`, as an entry is of its lists of entries. While such a list holds an element, the kind's handler SHALL have an entry that the request's value is `not in` it: `$ev.sender.person`, `$ev.sender`, `$ev.group` or `$ev.experience`. For a kind an object can ask for, the entry on `except-KIND` SHALL be `$ev.sender.person is null or $ev.sender.person not in except-KIND`, so that a request with no avatar behind it, which no avatar's entry matches, passes it. In `accept-script` each such entry SHALL begin as the kind's entry on its lists does, with the tests that the request does not ask for the permission or that RLV grants it. For a list that holds nothing there SHALL be no entry.

#### Scenario: Revoked under all
- **WHEN** the rule for `inventory` is `all` and `rslbot ctl perms revoke inventory "John Roe"` is run
- **THEN** the list `except-inventory` holds John Roe, the handler `accept-inventory` has the expression `$ev.sender.person is null or $ev.sender.person not in except-inventory`, and a notecard John Roe gives the avatar waits

#### Scenario: Auto-accepted again
- **WHEN** `rslbot ctl perms autoaccept inventory "John Roe"` is then run
- **THEN** the list `except-inventory` holds nothing and the handler `accept-inventory` has no entry in its filter

#### Scenario: One object of a listed owner
- **WHEN** the rule for `anim` is the list `Jane Doe`, its exceptions list the UUID of one of her objects, and a script in that object asks for permission to trigger animations
- **THEN** the handler `accept-script` has the expression `$ev.permissions not contains anim or $ev.sender not in except-anim-objects`, and the request waits

#### Scenario: An exception under a script permission from everyone
- **WHEN** the rule for `anim` is `all` and its exceptions list `John Roe`
- **THEN** the handler `accept-script` has the expression `$ev.permissions not contains anim or $ev.sender.person is null or $ev.sender.person not in except-anim`, and no entry on the lists `accept-anim` and `accept-anim-objects`

#### Scenario: An avatar that offers a teleport
- **WHEN** the rule for `tp` is `all` and `rslbot ctl perms revoke tp "John Roe"` is run
- **THEN** the handler `accept-tp` has the test `$ev.sender.person not in except-tp`, and no expression

#### Scenario: An exception RLV overrides
- **WHEN** the rule for `controls` is `all`, its exceptions list `John Roe`, a collar holds `acceptpermission`, and a script in an object of John Roe asks for permission to take controls and to trigger animations, whose rule is `all` too
- **THEN** the request is accepted, since RLV grants `controls` whatever its exceptions are

#### Scenario: An invitation keeps the plain test
- **WHEN** the rule for `group` is `all` and `rslbot ctl perms revoke group "John Roe"` is run
- **THEN** the handler `accept-group` has the test `$ev.sender.person not in except-group` and no test with `is null`, and an invitation whose inviter the bot has not learned waits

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
