# for-blocks Specification

## Purpose

Lets the operator carry out commands once for each element of a list with a `for` block: `for NAME in VALUE` up to `end for`, over list and set variables, the lists the bot keeps and the lists of values of an event, in handler bodies, in sub bodies and as a command of its own at top level.

## Requirements

### Requirement: Opening a for block
A line whose words are `for`, a name, `in` and one value SHALL open a for block. The name SHALL be made as a variable's name is. Any other line whose first word is `for` SHALL be refused, with a text giving the form `for NAME in VALUE`. `try` or `spawn` in front of `for` SHALL be refused, with a text saying that a block is neither tried nor spawned.

#### Scenario: A for block in a body
- **WHEN** a body block holds the lines `for av in $nearby.avatars`, `say $"Hello, ${locals.av.display_name}!"` and `end for`
- **THEN** the action has one for block over `$nearby.avatars`, with the loop variable `av` and one command

#### Scenario: No in
- **WHEN** a body holds the line `for av $nearby.avatars`
- **THEN** the line is refused with a text naming `for NAME in VALUE`

#### Scenario: Spawned
- **WHEN** a body holds the line `spawn for av in $nearby.avatars`
- **THEN** the line is refused with a text saying that a block is neither tried nor spawned

### Requirement: Closing a for block
The line `end for` SHALL close the innermost open for block, together with every block opened inside it. The line `end` SHALL close it when it is the innermost open block. A for block still open at the end of a script, a body or standard input that is no terminal SHALL close there (see `handler-bodies`, "Closing a block").

#### Scenario: End for closes an if block inside it
- **WHEN** a for block holds `if $locals.av in $friends`, `say friend` and then the line `end for`
- **THEN** the if block and the for block close, and the next line is a command after the for block

### Requirement: What a for block goes through
VALUE SHALL be a variable that is a list or a set (`$params.NAME`, `$globals.NAME`, `$parent.params.NAME` or `$locals.NAME`), a list the bot keeps (`$friends`, `$groups`, `$nearby.avatars`, `$nearby.objects`, the last with a `scan()` or without, each with a method or without), or a list of values of the event (`$ev.kinds`, `$ev.permissions`, `$ev.granted`, `$ev.buttons`). Any other value SHALL be refused when the body is checked, naming its type.

#### Scenario: A set of the handler's own
- **WHEN** `greet` has the parameter `vips` of the type `set<Avatar>` holding Jane Doe and John Roe, and the block `for av in $params.vips` with `im $locals.av hello`
- **THEN** a firing sends Jane Doe and John Roe `hello`

#### Scenario: The permissions asked for
- **WHEN** a handler for `request:script` has the block `for kind in $ev.permissions` with `if $locals.kind == anim`, `say animations`, `else`, `say other` and `end if`, and a script asks for permission to trigger animations and to take controls
- **THEN** the avatar says `animations` and then `other`

#### Scenario: A value that is no list
- **WHEN** a handler for `im:avatar` has the block `for word in $ev.text`
- **THEN** `enable` is refused with a text naming `$ev.text`, `string` and the values a for block goes through

### Requirement: The loop variable
The loop variable SHALL be a local of the for block's body (see `local-variables`), of the type of VALUE's elements: T for `list<T>` and `set<T>`, `Avatar` for `$friends` and `$nearby.avatars`, `Group` for `$groups`, `Object` for `$nearby.objects`, and the element type of a list of values. It SHALL be read as `$locals.NAME` and MAY be written. A local of its name in scope SHALL make the line be refused.

#### Scenario: An element of the avatars nearby
- **WHEN** a body holds `for av in $nearby.avatars` and `im $locals.av hello`
- **THEN** `enable` succeeds, since `$locals.av` is an `Avatar`

#### Scenario: A name in use
- **WHEN** an action holds `local av type Avatar` and then `for av in $friends`
- **THEN** `enable` is refused with a text naming `av` and the line it was declared on

### Requirement: When the elements are read
The elements SHALL be read once, when the for block is reached, in the order the value gives them (see `value-lists`, "The order of a kept list"), and the body SHALL be carried out once for each, in that order. A change to the variable, or to the list the bot keeps, while the block runs SHALL NOT change which elements it goes through. A value that holds nothing SHALL carry out the body no time, and the commands after the block SHALL follow.

#### Scenario: A set changed meanwhile
- **WHEN** `greet` has the block `for av in $globals.vips` with `sleep 5s` and `im $locals.av hello`, `vips` holds Jane Doe and John Roe, and `global vips remove "John Roe"` is run while the firing sleeps
- **THEN** both receive `hello`

#### Scenario: Nothing to go through
- **WHEN** `vips` holds nothing and the action is `for av in $globals.vips`, `im $locals.av hello`, `end for` and `say done`
- **THEN** no IM is sent and the avatar says `done`

### Requirement: A kept list in a for block
A list the bot keeps SHALL be read as on the right of `in` (see `event-handlers`, "Methods of a list the bot keeps"): without a method and with `get()` the block SHALL wait for the list where it is not ready, with `quick()` it SHALL go through no element where it is not ready, and with `must()` the action, the sub or the top-level block SHALL fail where the list does not come. A list that does not come with `get()` SHALL be read as one that holds nothing, with a line in the operator log.

#### Scenario: Waited for
- **WHEN** a body holds `for av in $nearby.avatars` and the simulator lists the region's avatars a second after the block is reached
- **THEN** the block goes through the avatars of that list

#### Scenario: As it is
- **WHEN** a body holds `for av in $nearby.avatars.quick()` and the list is not ready
- **THEN** the body is carried out no time, and nothing is waited for

#### Scenario: Must
- **WHEN** a body holds `for g in $groups.must()` and the list does not come
- **THEN** the action fails there, and the commands after the block are not carried out

### Requirement: The body of a for block
The body SHALL hold what a branch of an if block holds (see `if-blocks`, "The commands of a branch"). Each time round, the body's commands SHALL be carried out as commands at the place of the block, and its locals SHALL start anew. A refused command not marked with `try` SHALL end what the block stands in, and so SHALL `return` (see `return-command`). The block itself SHALL write no line to the operator log.

#### Scenario: Locals start anew
- **WHEN** a for block over two elements holds `local n type int`, `local n set 0`, `local n add 1` and `say $"${locals.n}"`
- **THEN** the avatar says `1` twice

#### Scenario: A refusal in the body
- **WHEN** a for block over three avatars holds `im $locals.av hello`, and the IM to the second is refused
- **THEN** the third receives nothing, and the action has failed

#### Scenario: Tried
- **WHEN** the same body holds `try im $locals.av hello`
- **THEN** the first and the third receive `hello`

### Requirement: A for block in a handler body
A for block in the action of a handler SHALL be one command of the action. `enable` SHALL check its value against the handler's event, and the commands of its body as the other commands of the action, with the loop variable as a local of its element type. Its value SHALL count as read by the handler, as a value of a command does (see `variables`, "A variable an enabled handler reads").

#### Scenario: A global in use
- **WHEN** the enabled `greet` has the block `for av in $globals.vips`, and `global vips delete` is run
- **THEN** the command is answered with an error naming `greet` and `handler greet disable`

### Requirement: A for block in a sub body
A for block in a sub SHALL be one command of the sub. Its value MAY be a parameter of the sub that is a list or a set (see `subroutines`, "Parameters of a sub"), and SHALL be checked when the sub is defined.

#### Scenario: Over a parameter
- **WHEN** the sub `greet` has the parameter `avis` of the type `set<Avatar>` and the block `for av in $params.avis` with `im $locals.av "Greetings to our faithful subscriber"`, and `call greet $globals.subscribers` is carried out
- **THEN** each avatar of `subscribers` receives the IM

### Requirement: A for block at top level
A for block outside every body, in the startup script, at the prompt or in a script of `rslbot ctl`, on the web console or over XMPP, SHALL be one command, read up to the line that closes it, checked as a whole when it is sent, and carried out as a top-level if block is (see `if-blocks`, "An if block at top level"). Its value SHALL read only what a top-level condition reads (see `if-blocks`, "What a top-level condition reads").

#### Scenario: At the prompt
- **WHEN** `for av in $friends`, `im $locals.av "back online"` and `end for` are entered at the prompt of `rslbot ctl`
- **THEN** each friend receives `back online`

#### Scenario: An event at top level
- **WHEN** the operator sends the block `for k in $ev.permissions`, `say $"${locals.k}"` and `end for`
- **THEN** the command is refused with a text naming `$ev` and saying that a block outside a body has no event

### Requirement: The answer of a top-level for block
A top-level for block SHALL be answered when it has ended: with success and the texts of the answers of its commands, one per line, in order, or, where it went through no element, with a text saying so. A refused command SHALL make the block's answer its error, naming the line of the block it stands on and the element it was at.

#### Scenario: Nothing to go through
- **WHEN** the operator sends `for av in $globals.vips`, `im $locals.av hello` and `end for`, and `vips` holds nothing
- **THEN** the answer is a success saying that the block went through no element

### Requirement: A for block on the control socket
On the control socket a for block SHALL be the command `for` with one argument: the lines of the block as written, starting with `NAME in VALUE` and without the line that closes it. `for` with more than one argument SHALL be answered with an error saying that `rslbot ctl`, the web console and XMPP take a for block line by line, and nothing SHALL be carried out.

#### Scenario: Sent as one argument
- **WHEN** a client sends `for` and the one argument `av in $friends`, a line feed and `im $locals.av hi`
- **THEN** the bot carries out the block as the operator's

### Requirement: Writing a for block at each interface
A for block at top level SHALL be written at the prompt of `rslbot ctl`, on the web console and over XMPP line by line, as an if block is (see `if-blocks`, "Writing an if block at each interface"): each line checked as it is entered, one `>` in the prompt for each open block, `cancel` giving it up, and the line that closes the outer for block sending it.

#### Scenario: The prompts
- **WHEN** `for av in $friends` is entered at the prompt `rslbot> `, then `if $locals.av in $nearby.avatars`, `im $locals.av hi`, `end if` and `end for`
- **THEN** the prompts after the first line are `> `, `>> `, `>> ` and `> `, and after `end for` the answer is printed

### Requirement: A for block shown
`handler NAME show` and `sub NAME show` SHALL give a for block as its `for` line, the lines of its body two blanks further in, and `end for`. The answer of `handler NAME action` SHALL give the same lines unindented and joined with `; `.

#### Scenario: Shown
- **WHEN** `greet` has the block `for av in $nearby.avatars` with `say hi` and `handler greet show` is run
- **THEN** the action is shown as `for av in $nearby.avatars`, `  say hi` and `end for`
