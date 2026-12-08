## MODIFIED Requirements

### Requirement: Lists the bot keeps
The bot SHALL keep three lists of its own, written with `$`: `$friends`, of the type `Avatar`, the avatar's friends as `friend-list` knows them; `$groups`, of the type `Group`, the groups the avatar is in as `groups` last learned them; and `$nearby.avatars`, of the type `Avatar`, the other avatars in the region the avatar is in (see "The avatars nearby"). Their elements SHALL be compared by UUID. No command SHALL make, change or show them: they are no variables of `variables`, and are read as lists of the types `list<Avatar>` and `list<Group>` are. Each SHALL be a lazy value (see `bot-events`, "Lazy values"): a list that the bot has, or can wait for, or cannot get. A filter SHALL read the elements as they are when the test on the list is read.

#### Scenario: A friend
- **WHEN** Jane Doe is a friend of the avatar and a handler for `request:tp` has the test `$ev.sender in $friends`
- **THEN** the test holds for her teleport offer and not for John Roe's, who is no friend

#### Scenario: A friendship that ended
- **WHEN** Jane Doe ends the friendship and then offers the avatar a teleport
- **THEN** the test `$ev.sender in $friends` does not hold for the offer

#### Scenario: A group of the avatar
- **WHEN** the avatar is in the group `Builders` and a handler for `request:group` has the test `$ev.group not in $groups`
- **THEN** the test does not hold for an invitation into `Builders`

#### Scenario: An avatar in the region
- **WHEN** Jane Doe is in the region with the avatar, John Roe is in another region, and a handler for `im:avatar` has the test `$ev.sender in $nearby.avatars`
- **THEN** the test holds for a message of Jane Doe and not for one of John Roe

## REMOVED Requirements

### Requirement: List command
**Reason**: The `list` command is gone: a named list is a variable now, a parameter of a handler or a global.
**Migration**: `global NAME FORM` for a list several handlers read, and `handler NAME param PARAM FORM` for one a single handler reads (see `variables`, "Forms of a variable"). `list` is answered with an error naming both.

### Requirement: Where the list command works
**Reason**: It described the `list` command.
**Migration**: `variables`, "Where the global command works", says the same of `global`; a parameter is changed where the `handler` command works.

### Requirement: Making and naming a list
**Reason**: A variable is made by its type alone, and its name has no `-`.
**Migration**: `global NAME type set<TYPE>` before the first `add`; a name such as `accept-list` becomes `accept_list` (see `variables`, "Variables" and "Types of a variable").

### Requirement: Type of a list
**Reason**: A list had the type of its elements and could be of the type `any`; a variable that holds many values has the type `list<T>` or `set<T>`, and `any` is no type.
**Migration**: `list NAME type Avatar` becomes `global NAME type set<Avatar>`, which holds each value once as the list did (see `variables`, "Types of a variable" and "Lists and sets").

### Requirement: Adding values
**Reason**: Adding is a form of every variable that is a list or a set.
**Migration**: `global NAME add VALUE...` (see `variables`, "Adding values"). A `set<T>` drops a value it holds, as a list did; a `list<T>` keeps it.

### Requirement: Written forms of a list's values
**Reason**: The written forms are those of a variable.
**Migration**: `variables`, "Written forms of a variable's values", which says the same.

### Requirement: Removing values and clearing
**Reason**: Removing and clearing are forms of every variable that is a list or a set.
**Migration**: `global NAME remove VALUE...` and `global NAME clear` (see `variables`, "Removing values and clearing").

### Requirement: Showing lists
**Reason**: Showing is a form of every variable.
**Migration**: `global` alone and `global NAME show` (see `variables`, "Global command" and "Showing a variable").

### Requirement: A list an enabled handler names
**Reason**: A handler names a variable, not a list, and the rule holds for parameters too.
**Migration**: `variables`, "A variable an enabled handler reads", which says the same of `delete` and `type`.
