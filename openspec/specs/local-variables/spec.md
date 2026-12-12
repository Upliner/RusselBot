# local-variables Specification

## Purpose

Lets a body keep values of its own: local variables, declared with `local`, read as `$locals.NAME`, living until the end of the block that declares them, and never shared with another firing, call or block.

## Requirements

### Requirement: Declaring a local
`local NAME type TYPE` SHALL declare a local variable NAME of the type TYPE in the innermost block it stands in. NAME SHALL be made as a variable's name is, and TYPE SHALL be a type a variable may have (see `variables`, "Variables" and "Types of a variable"). A local SHALL start with no value, or, as a list or a set, holding nothing.

#### Scenario: A set of avatars
- **WHEN** an action holds `local seen type set<Avatar>` and then `say $"${locals.seen.count()} seen"`
- **THEN** a firing says `0 seen`

#### Scenario: Never set
- **WHEN** an action holds `local note type string` and then `say $locals.note`
- **THEN** the `say` is given up as for an absent value, and the operator log names `$locals.note`

#### Scenario: No such type
- **WHEN** an action is set with the line `local n type number`
- **THEN** the action is refused with a text that lists the types a variable may have

#### Scenario: Bad name
- **WHEN** an action is set with the line `local my-list type string`
- **THEN** the action is refused with a text that says what a name is made of

### Requirement: The forms of a local
After `local NAME` SHALL stand `type TYPE`, `set VALUE...`, `add VALUE...`, `remove VALUE...` or `clear`. Each form but `type` SHALL change the local as the same form changes a global (see `variables`, from "Setting a value" to "A result the type cannot hold"), and a VALUE MAY be a `$` value of the type, as in `global NAME set` in an action. `show` and `delete`, and any other form, SHALL be refused when the body is set, naming the forms.

#### Scenario: Counted
- **WHEN** an action holds `local n type int`, `local n set 1`, `local n add 2` and `say $"n=${locals.n}"`
- **THEN** a firing says `n=3`

#### Scenario: Added from the event
- **WHEN** a handler for `im:avatar` has the lines `local who type set<Avatar>`, `local who add $ev.sender` and `local who add $ev.sender`
- **THEN** the set holds the sender once

#### Scenario: Show in a body
- **WHEN** an action is set with the lines `local n type int` and `local n show`
- **THEN** the action is refused with a text that names `type`, `set`, `add`, `remove` and `clear`

### Requirement: The block a local lives in
A local SHALL be read and written from the line after its declaration to the end of the block it was declared in: a handler's body, a sub's body, a branch of an if block, the body of a for block (see `for-blocks`), or a top-level block. Blocks inside that block SHALL see it. After the end of its block the local SHALL be gone. A body block for another handler inside the block (see `handler-bodies`, "Nested blocks") SHALL NOT see it.

#### Scenario: In a branch
- **WHEN** an action holds `if $ev.text == hi`, `local greeting type string`, `local greeting set hello`, `say $locals.greeting`, `end if`
- **THEN** a firing for `hi` says `hello`

#### Scenario: After its block
- **WHEN** an action holds `if $ev.text == hi`, `local greeting type string`, `end if` and then `say $locals.greeting`
- **THEN** `enable` is refused with a text naming `greeting` and saying that no local of that name is in scope on that line

#### Scenario: In an inner block
- **WHEN** an action holds `local n type int`, `local n set 2`, `if $ev.text == hi`, `say $"${locals.n}"` and `end if`
- **THEN** a firing for `hi` says `2`

#### Scenario: Not in a nested handler body
- **WHEN** an action holds `local n type int` and the block `handler tick action` with the line `say $"${locals.n}"`
- **THEN** the action is refused when `tick` is enabled, with a text naming `n`

### Requirement: Read before it is declared
A `$locals.NAME` or a `local NAME` form other than `type` on a line where no local NAME is in scope SHALL be refused when the body is checked: by `enable` for an action, when a sub is defined, and when a top-level block is sent. The text SHALL name NAME and `local NAME type TYPE`.

#### Scenario: Used first
- **WHEN** a sub's body holds `local n set 1` and then `local n type int`
- **THEN** the definition is refused with a text naming `n` and `local n type`

### Requirement: One name once in scope
`local NAME type TYPE` SHALL be refused when a local NAME is already in scope on its line, in its own block or in a block around it, with a text naming NAME and the line it was declared on. Two blocks of which neither holds the other MAY each declare a local NAME, of the same type or not.

#### Scenario: Twice in one body
- **WHEN** an action holds `local n type int` and later `local n type string`
- **THEN** `enable` is refused with a text naming `n` and the line of the first declaration

#### Scenario: Shadowed in an inner block
- **WHEN** an action holds `local n type int` and then a branch that holds `local n type int`
- **THEN** `enable` is refused with a text naming `n`

#### Scenario: Two branches
- **WHEN** one branch of an if block holds `local n type int` and the `else` branch holds `local n type string`
- **THEN** the action is enabled

### Requirement: A local is checked by its type
A `$locals.NAME` SHALL stand for the value of the local NAME in scope on its line, with that local's type, wherever a variable of that type may stand (see `event-handlers`, "A variable as a value"), with what may follow a variable: on the right of `in`, in an empty test, with `count()`, with `lower()`, a field of an `Avatar`, `Object` or `Group`, and `into<T>()`. What does not fit SHALL be refused when the body is checked, as for a global.

#### Scenario: A type that does not fit
- **WHEN** an action holds `local n type int` and `sleep $locals.n`
- **THEN** `enable` is refused with a text naming `int` and `duration`

#### Scenario: A membership test
- **WHEN** an action holds `local friends_here type set<Avatar>`, `local friends_here add $ev.sender`, `if $ev.sender in $locals.friends_here`, `say yes` and `end if`
- **THEN** a firing says `yes`

#### Scenario: A field of an avatar
- **WHEN** an action holds `local who type Avatar`, `local who set $ev.sender` and `im $locals.who $"Hello, ${locals.who.display_name}"`
- **THEN** the sender receives `Hello, ` and their display name

### Requirement: Locals of one run
Each firing of a handler, each call of a sub, each spawned call and each top-level block SHALL have locals of its own, made as their declarations are carried out. A sub SHALL NOT see the locals of the body that calls it, and the body SHALL NOT see the sub's. Two firings of one handler, and two calls of one sub, SHALL NOT share a local.

#### Scenario: Two firings
- **WHEN** `greet` for `im:avatar` has the lines `local n type int`, `local n set 1`, `sleep 5s` and `say $"${locals.n}"`, and two messages arrive one second apart
- **THEN** the avatar says `1` twice

#### Scenario: Not in the sub
- **WHEN** an action declares `local n type int` and calls the sub `show_n`, whose body holds `say $"${locals.n}"`
- **THEN** the definition of `show_n` is refused with a text naming `n`

### Requirement: Locals are no variables of the bot
No command of the operator SHALL show, list or change a local. `global` and `handler NAME param` SHALL list no local, and a local SHALL keep no `global` or parameter from being deleted. Locals SHALL NOT be saved, and SHALL NOT be written to the operator log when they change.

#### Scenario: Not listed
- **WHEN** a firing of `greet` sleeps after `local n type int`, and `rslbot ctl global` is run
- **THEN** the answer names no `n`

### Requirement: Locals of the startup script
At the top level of the startup script, outside every block, `local` SHALL declare a local of the script, which the later lines of the script read and write as `$locals.NAME` until the script ends. A line that reads them SHALL be checked when it is carried out. A top-level call, if block and for block of the script SHALL see them as blocks inside the script; a body block and a sub block, which define what runs later, SHALL NOT.

#### Scenario: A set handed to a sub
- **WHEN** the startup script has `sub greet avis:set<Avatar>` with a body that sends each avatar an IM, then `local subscribe_list type set<Avatar>`, `local subscribe_list add "Bob" "Alice"` and `call greet $locals.subscribe_list`
- **THEN** Bob Resident and Alice Resident each receive the IM once the bot has logged in

#### Scenario: In a top-level for block
- **WHEN** the startup script declares `local hello type string`, sets it to `hi`, and then has `for av in $globals.vips`, `im $locals.av $locals.hello` and `end for`
- **THEN** each avatar of `vips` receives `hi`

#### Scenario: Read in a sub's body
- **WHEN** the startup script declares the local `n` and then defines a sub whose body holds `say $"${locals.n}"`
- **THEN** the bot rejects its config, naming the line and `n`

### Requirement: Local outside a block
`local` outside every block SHALL be refused anywhere but the startup script: at the prompt of `rslbot ctl` and in what it reads from standard input, on the web console, over XMPP and on the control socket. The text SHALL say that a local lives in a body or a block, and name `if` and `for`. Nothing SHALL be changed.

#### Scenario: At the prompt
- **WHEN** `local n type int` is entered at the prompt `rslbot> ` of `rslbot ctl`
- **THEN** an error saying that a local lives in a body or a block is printed, and the line is offered again

#### Scenario: On the control socket
- **WHEN** a client sends the fields `local`, `n`, `type` and `int`
- **THEN** the bot answers with the same error

### Requirement: A local shown
`handler NAME show` and `sub NAME show` SHALL give each `local` line with its form and its values as they were written, at the depth of the block it stands in.

#### Scenario: Shown
- **WHEN** `greet` has the lines `local n type int` and `local n add 1` in a branch and `handler greet show` is run
- **THEN** the branch is shown with `local n type int` and `local n add 1` two blanks further in than its `if`
