# if-blocks Specification

## Purpose

Lets the operator choose between commands with an `if` block: branches opened by `if`, `elif` and `else` with conditions written as filter expressions, in handler bodies, in sub bodies and as a command of its own at top level.

## Requirements

### Requirement: Opening an if block
A line whose first word is `if`, followed by one word or more, SHALL open an if block. The words after `if` SHALL be the condition of its first branch. The line `if` alone SHALL be refused, with a text saying that `if` takes a condition. `try` or `spawn` in front of `if` SHALL be refused, with a text saying that a block is neither tried nor spawned.

#### Scenario: An if block in a body
- **WHEN** a body block holds the lines `if $ev.text == hello`, `say hi` and `end if`
- **THEN** the action has one `if` block, whose first branch has the condition `$ev.text == hello` and the command `say hi`

#### Scenario: If alone
- **WHEN** a body holds the line `if`
- **THEN** the line is refused with a text saying that `if` takes a condition

#### Scenario: Try in front
- **WHEN** a body holds the line `try if $ev.text == hello`
- **THEN** the line is refused with a text saying that a block is neither tried nor spawned

### Requirement: Branches of an if block
In an if block, a line whose first word is `elif`, followed by a condition, SHALL start a further branch with that condition. The line `else` SHALL start the last branch, which has no condition. Each branch SHALL hold the lines up to the next `elif`, `else` or the line that closes the block. A branch MAY hold no line.

#### Scenario: Three branches
- **WHEN** a body holds `if $ev.text == one`, `say 1`, `elif $ev.text == two`, `say 2`, `else`, `say many` and `end if`
- **THEN** the if block has three branches, the last without a condition

#### Scenario: An empty branch
- **WHEN** a body holds `if $ev.text == quiet`, `else`, `say hello` and `end if`
- **THEN** the block is taken, and its first branch carries out nothing

### Requirement: Branch lines in the wrong place
`elif` and `else` SHALL be refused outside an if block, and after the `else` of their block, with a text saying so. `elif` alone SHALL be refused, with a text saying that `elif` takes a condition. `else` followed by words SHALL be refused, naming `elif` when the first of them is `if`. A comment after `else` SHALL NOT count.

#### Scenario: Else outside an if block
- **WHEN** a body holds the line `else` and no if block is open
- **THEN** the line is refused with a text saying that `else` stands in an if block

#### Scenario: Elif after else
- **WHEN** an if block has had its `else` line and the line `elif $ev.text == two` follows
- **THEN** the line is refused with a text saying that `else` is the last branch

#### Scenario: Else if
- **WHEN** an if block holds the line `else if $ev.text == two`
- **THEN** the line is refused with a text naming `elif`

#### Scenario: A comment after else
- **WHEN** an if block holds the line `else # anything else`
- **THEN** it starts the last branch

### Requirement: Closing an if block
The line `end if` SHALL close the innermost open if block, together with every block opened inside it. The line `end` SHALL close it when it is the innermost open block. An if block still open at the end of a script, a body or standard input that is no terminal SHALL close there (see `handler-bodies`, "Closing a block").

#### Scenario: End if
- **WHEN** a body holds `if $ev.text == one`, `with say`, `. 1` and `end if`, and then `say done`
- **THEN** the if block and the with block close, and `say done` is a command of the body after the if block

#### Scenario: Closed by the end of the body
- **WHEN** the last lines of a body are `if $ev.text == one` and `say 1`
- **THEN** the body has the if block with its one branch

### Requirement: A condition is a filter expression
A condition SHALL be written and read as an expression of `handler NAME filter expression` is (see `event-handlers`, "Filter expressions" and "Not in an expression"): tests joined with `and` and `or`, with `not` and brackets. A condition that does not read so SHALL be refused when its line is read, with the error the expression would give.

#### Scenario: Tests joined
- **WHEN** a body holds `if $ev.sender in $params.trusted or $ev.text == "!go"`
- **THEN** the condition has two tests joined with `or`

#### Scenario: A bracket not closed
- **WHEN** a body holds `if ( $ev.text == one`
- **THEN** the line is refused with a text saying that a `)` is missing

### Requirement: Which branch is carried out
An if block SHALL carry out the commands of the first branch whose condition holds, and of `else` when none holds. A condition that does not hold, or is not decided (see `event-handlers`, "The three outcomes of a test"), SHALL pass on to the next branch. When no branch is carried out, the block SHALL carry out nothing. The block itself SHALL write no line to the operator log.

#### Scenario: The first that holds
- **WHEN** the if block of "Three branches" is carried out for the message `two`
- **THEN** the avatar says `2` and nothing else

#### Scenario: Else
- **WHEN** it is carried out for the message `three`
- **THEN** the avatar says `many`

#### Scenario: Not decided
- **WHEN** a handler for `request:script` has the block `if $ev.sender.person in $params.banned`, `decline $ev`, `else` and `accept $ev`, and a script in an object that a group owns asks for permissions
- **THEN** the request is accepted, since the condition is not decided

#### Scenario: No branch and no else
- **WHEN** a block with the one branch `if $ev.text == one` is carried out for the message `two`
- **THEN** nothing is carried out, and the commands after the block follow

### Requirement: When a condition is read
A condition SHALL be read when it is reached, with the values a command at that place reads: what earlier commands wrote, and the lists the bot keeps as they are then. Conditions after the one that held SHALL NOT be read. A condition SHALL wait for its lookups and read only the parts that can matter, as a filter does (see `event-handlers`, "A filter that waits").

#### Scenario: What the command before wrote
- **WHEN** an action has `global last set $ev.text` and then `if $globals.last == hello` with `say hi`, and Jane Doe sends `hello`
- **THEN** the avatar says `hi`

#### Scenario: A later condition is not read
- **WHEN** the block has `if $ev.text == one` and `elif $ev.sender.display_name == JD`, and the message is `one`
- **THEN** the grid is not asked for the sender's display name

#### Scenario: A condition that waits
- **WHEN** the block has `if $ev.sender.display_name == JD` and the bot has not looked up the sender's name
- **THEN** the action waits for the lookup, and carries out the branch when the grid answers `JD`

### Requirement: A failed lookup in a condition
A lookup in a condition that fails SHALL be logged and read as absent, as in a filter (see `event-handlers`, "A lookup that fails"). When `must()` in a condition cannot give its value, the condition SHALL be given up as a command is: the action, the sub or the top-level block SHALL fail there, and no branch SHALL be carried out.

#### Scenario: Must in a condition
- **WHEN** an action has `if $ev.sender.display_name.must() == JD`, `say hi` and `end if`, then `say done`, and the lookup fails
- **THEN** the avatar says neither, the action has failed, and the handler stays enabled

### Requirement: The commands of a branch
A branch SHALL hold the commands an action may use (see `event-handlers`, "Commands an action may use"), calls of subs (see `subroutines`), nested if blocks, for blocks (see `for-blocks`), `local` (see `local-variables`) and `return` (see `return-command`), wherever the if block stands. Each SHALL be carried out as a command at the place of the block: `try` and `spawn` count as they do there, and a refusal SHALL end what the block stands in.

#### Scenario: A refusal in a branch
- **WHEN** a branch holds `im $ev.sender hello`, which is refused, and the action has `say done` after the block
- **THEN** the avatar does not say `done`, and the action has failed

#### Scenario: Nested
- **WHEN** a branch holds the block `if $ev.text starts "!"`, `say command` and `end if`
- **THEN** the inner block is carried out when the outer branch is

#### Scenario: A command for no branch
- **WHEN** a branch holds the line `shutdown`
- **THEN** the line is refused with a text naming `shutdown` and the commands an action may use

#### Scenario: A loop in a branch
- **WHEN** a branch holds the block `for av in $friends`, `im $locals.av hi` and `end for`
- **THEN** the friends receive `hi` when the branch is carried out

### Requirement: An if block in a handler body
An if block in the action of a handler SHALL be one command of the action. `enable` SHALL check each of its conditions as it checks the tests of the filter, against the handler's event, and the commands of every branch as the other commands of the action. A firing SHALL read the conditions with the values of its event.

#### Scenario: A field the event does not have
- **WHEN** `greet` for `im` has an if block with the condition `$ev.price == 0`, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `price`

#### Scenario: A branch that is not checked until enable
- **WHEN** `greet` for `sent:im` has an if block whose `else` branch holds `im $ev.to again`, and `handler greet enable` is run
- **THEN** the command is answered with the error saying that a handler for `sent` sends no instant message

### Requirement: An if block in a sub body
An if block in a sub SHALL be one command of the sub. Its conditions SHALL read the sub's parameters as `$params.NAME`, and SHALL be checked against their types when the sub is defined (see `subroutines`, "Checking a sub").

#### Scenario: A parameter in a condition
- **WHEN** the sub `greet` has the parameter `who` of the type `Avatar` and the block `if $params.who in $friends`, `im $params.who "hi friend"` and `end if`
- **THEN** `call greet "Jane Doe"` sends Jane Doe `hi friend` when she is a friend, and nothing otherwise

### Requirement: An if block at top level
An if block outside every body, in the startup script, at the prompt or in a script of `rslbot ctl`, on the web console or over XMPP, SHALL be one command, read up to the line that closes it. It SHALL be checked as a whole when it is sent, and carried out as the operator's call of a sub without parameters would be (see `subroutines`, "A call by the operator").

#### Scenario: In the startup script
- **WHEN** the rest of the startup script has `if $globals.mode == quiet`, `say ready` on the next line, `else`, `shout ready` and `end if`
- **THEN** the script has one command for the five lines, and the avatar says or shouts `ready` as the global `mode` is

#### Scenario: Refused as a whole
- **WHEN** the if block of the scenario above has `sya ready` in place of `say ready` at the prompt of `rslbot ctl`
- **THEN** that line is refused as it is entered, and nothing is sent

### Requirement: What a top-level condition reads
A condition of an if block at top level SHALL read only values that need no event and no handler: `$globals`, `$me`, the lists the bot keeps, the avatars, groups and objects the bot looks up (see `event-handlers`, "Values in a command"), and the locals in scope at the condition (see `local-variables`). `$ev`, `$params` and `$parent.params` SHALL be refused when the block is sent, with a text saying that an if block outside a body has no event and no parameters.

#### Scenario: The bot's own avatar
- **WHEN** the operator sends the block `if $me.state.sitting != none`, `stand` and `end if`
- **THEN** the avatar stands up when it sat, and nothing happens while it stands

#### Scenario: An event at top level
- **WHEN** the operator sends the block `if $ev.text == hello`, `say hi` and `end if`
- **THEN** the command is refused with a text naming `$ev` and saying that an if block outside a body has no event

#### Scenario: A local of the block around it
- **WHEN** the operator sends `for av in $friends`, `if $locals.av in $nearby.avatars`, `im $locals.av hi`, `end if` and `end for`
- **THEN** each friend in the region receives `hi`

### Requirement: The answer of a top-level if block
A top-level if block SHALL be answered when its branch has ended: with success and the texts of the answers of the branch's commands, one per line, or, where none was carried out, with a text saying that no branch was taken. A refused command SHALL make the block's answer its error, naming the line of the block it stands on.

#### Scenario: No branch taken
- **WHEN** the operator sends `if $globals.mode == quiet`, `say ready` and `end if`, and `mode` is `loud`
- **THEN** the answer is a success saying that no branch was taken

#### Scenario: Refused in a branch
- **WHEN** the branch carried out holds `tp 128 128 25 Club` on line 2 of the block and a collar holds `tploc`
- **THEN** the answer is the error of the `tp`, naming line 2

### Requirement: An if block on the control socket
On the control socket an if block SHALL be the command `if` with one argument: the lines of the block as written, starting with the condition of its first branch and without the line that closes it. `if` with more than one argument SHALL be answered with an error saying that `rslbot ctl`, the web console and XMPP take an if block line by line, and nothing SHALL be carried out.

#### Scenario: Sent as one argument
- **WHEN** a client sends `if` and the one argument `$globals.mode == quiet`, a line feed, `say ready`, a line feed, `else`, a line feed and `shout ready`
- **THEN** the bot carries out the block as the operator's

#### Scenario: Words of a condition
- **WHEN** a client sends the fields `if`, `$globals.mode`, `==` and `quiet` separated by tabs
- **THEN** the bot answers with an error naming `rslbot ctl`, and carries out nothing

### Requirement: Writing an if block at each interface
An if block at top level SHALL be written at the prompt of `rslbot ctl`, on the web console and over XMPP line by line, as a body block is (see `handler-bodies`). Each line SHALL be checked as it is entered, the prompt SHALL have one `>` for each open block, `cancel` SHALL give it up, and the line that closes the outer if block SHALL send it.

#### Scenario: The prompts
- **WHEN** `if $globals.mode == quiet` is entered at the prompt `rslbot> `, then `say ready` and `end if`
- **THEN** the prompts after the first line are `> ` and `> `, and after `end if` the answer is printed and the prompt is `rslbot> `

#### Scenario: Over XMPP
- **WHEN** an owner sends `if $globals.mode == quiet` to the control contact, then `say ready`, then `end`
- **THEN** the answers are `>`, then `>`, then the answer of the block

#### Scenario: Given up on the page
- **WHEN** the operator sends `if $globals.mode == quiet` on the Console tab and then presses the strip's cancel control
- **THEN** nothing is carried out, and the box takes commands again

### Requirement: An if block shown
`handler NAME show` and `sub NAME show` SHALL give an if block as its `if` line, the lines of each branch two blanks further in, each `elif` and `else` line at the depth of the `if`, and `end if`. A condition SHALL be shown as `handler NAME show` shows an expression. The answer of `handler NAME action` SHALL give the same lines unindented and joined with `; `.

#### Scenario: Shown
- **WHEN** `greet` has the if block of "Three branches" and `handler greet show` is run
- **THEN** the action is shown as `if $ev.text == one`, `  say 1`, `elif $ev.text == two`, `  say 2`, `else`, `  say many` and `end if`

#### Scenario: Not as written
- **WHEN** the block was written with `if ! $ev.text == one || $ev.text == two`
- **THEN** it is shown as `if not $ev.text == one or $ev.text == two`
