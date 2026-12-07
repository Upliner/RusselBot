## MODIFIED Requirements

### Requirement: Lists the bot keeps
The bot SHALL keep two lists of its own, written with `$`: `$friends`, of the type `Avatar`, the avatar's friends as `friend-list` knows them; and `$groups`, of the type `Group`, the groups the avatar is in as `groups` last learned them. Their elements SHALL be compared by UUID. The `list` command SHALL NOT make, change or show them: a name with `$` is no list's name. Each SHALL be a lazy value (see `bot-events`, "Lazy values"): a list that the bot has, or can wait for, or cannot get. A filter SHALL read the elements as they are when the test on the list is read.

#### Scenario: A friend
- **WHEN** Jane Doe is a friend of the avatar and a handler for `request:tp` has the test `$ev.sender in $friends`
- **THEN** the test holds for her teleport offer and not for John Roe's, who is no friend

#### Scenario: A friendship that ended
- **WHEN** Jane Doe ends the friendship and then offers the avatar a teleport
- **THEN** the test `$ev.sender in $friends` does not hold for the offer

#### Scenario: A group of the avatar
- **WHEN** the avatar is in the group `Builders` and a handler for `request:group` has the test `$ev.group not in $groups`
- **THEN** the test does not hold for an invitation into `Builders`

### Requirement: A list the bot does not know
`$groups` SHALL be ready once the grid has listed the avatar's groups since the login, and `$friends` whenever there is a session. A list that is not ready SHALL be unknown: `$groups` from a login until the grid has listed the avatar's groups, and `$friends` and `$groups` both while there is no session. `event-handlers`, "Methods of a list the bot keeps", says how a handler reads one, and "A membership test that cannot be decided" what a test on an unknown list does.

#### Scenario: Groups not listed yet
- **WHEN** an invitation arrives after a login and before the grid has listed the avatar's groups
- **THEN** `$groups` is not ready, and neither `$ev.group in $groups.quick()` nor `$ev.group not in $groups.quick()` holds for it

#### Scenario: Friends from the login on
- **WHEN** a login has succeeded and the grid has not listed the avatar's groups yet
- **THEN** `$friends.ready()` is `true` and `$groups.ready()` is `false`

#### Scenario: Groups once they are listed
- **WHEN** the grid has listed the avatar's groups
- **THEN** `$groups.ready()` is `true` until the session ends

## ADDED Requirements

### Requirement: The lookup behind a list the bot keeps
The lookup of `$groups` SHALL wait for the list of the avatar's groups that the grid sends after a login, and SHALL ask the grid nothing. `$friends` SHALL have nothing to wait for. Either lookup SHALL have failed when there is no session and when the session ends while it waits, and that of `$groups` when the list has not come within 5 seconds, the time `bot-events`, "Lookups behind a lazy value", gives every lookup.

#### Scenario: The list comes
- **WHEN** a handler for `request:group` has the test `$ev.group not in $groups`, an invitation into `Builders` arrives before the grid has listed the avatar's groups, and the list comes a second later with `Builders` in it
- **THEN** the test is decided when the list has come, and does not hold

#### Scenario: The list does not come
- **WHEN** the grid does not list the avatar's groups within 5 seconds of the invitation
- **THEN** the lookup has failed, and the test does not hold

#### Scenario: No session
- **WHEN** a handler's test on `$friends` is read while there is no session
- **THEN** the lookup fails at once, and nothing is waited for

#### Scenario: Nothing asked
- **WHEN** a filter waits for `$groups`
- **THEN** the bot sends the grid nothing for it

### Requirement: A kept list is looked up once for an event
What the lookup of a list the bot keeps came to SHALL hold for every later reading of that list for the same event, by any handler: a list that came SHALL NOT be waited for again, and a lookup that failed SHALL NOT be made again. Readers that wait for one list at one time SHALL wait for one lookup. A later event SHALL find the list ready once the grid has listed it.

#### Scenario: Two handlers, one wait
- **WHEN** two handlers for `request:group` each have a test on `$groups` and an invitation arrives before the grid has listed the avatar's groups
- **THEN** both are decided when the list comes

#### Scenario: Failed once
- **WHEN** a handler has the expression `$ev.group in $groups or $ev.group not in $groups` and the lookup of `$groups` fails for an invitation
- **THEN** the second test does not hold at once, the list is not waited for again, and the operator log has one line for the failed lookup

#### Scenario: Ready the next time
- **WHEN** the lookup of `$groups` failed for one invitation, the grid lists the groups after that, and a second invitation arrives
- **THEN** the test on `$groups` is decided at once for the second
