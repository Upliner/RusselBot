# subroutines Specification

## Purpose

Lets the operator name a body of commands with typed parameters, a sub, which the bot keeps and which handler actions, other subs and the operator call by name.

## Requirements

### Requirement: Sub command
The control socket SHALL accept the command `sub`, with the forms `sub list`, `sub NAME show`, `sub NAME delete` and the definition of a sub (see "Defining a sub"). It SHALL be carried out whether or not the bot is in a region, SHALL NOT be refused by any RLV restriction, and SHALL NOT be the command `rlv mode override` exempts. Every change SHALL be written to the operator log.

#### Scenario: Between logins
- **WHEN** the bot is between logins and `rslbot ctl sub list` is run
- **THEN** the command exits with status 0

#### Scenario: Override kept
- **WHEN** `rlv mode override` is in force and the operator defines a sub
- **THEN** the override is still in force after it

### Requirement: Subs are not saved
The bot SHALL keep its subs while it runs, and SHALL save none of them: a restarted bot SHALL have the subs its startup script defines.

#### Scenario: After a restart
- **WHEN** the operator defines the sub `wave` with `rslbot ctl` and the bot is restarted with a startup script that defines no sub
- **THEN** `rslbot ctl sub list` gives no sub

### Requirement: Defining a sub
A line whose words are `sub`, a name and parameters (see "Parameters of a sub") SHALL open a sub block. Its lines, up to the line that closes it, SHALL be the sub's body, and the block SHALL be the command that defines the sub NAME with those parameters. A sub of that name SHALL be replaced, and keep its place among the subs.

#### Scenario: A sub block
- **WHEN** the startup script has `sub wave who:Avatar`, `anim play "Animations/Wave"`, `im $params.who hello` and `end sub`
- **THEN** the bot has the sub `wave` with the parameter `who` and two commands

#### Scenario: Replaced
- **WHEN** `wave` exists and a block `sub wave who:Avatar` with the one line `im $params.who hi` is sent
- **THEN** `wave` has the one command, and `sub list` gives it where it was

### Requirement: Closing a sub block
The line `end sub` SHALL close the innermost open sub block, together with every block opened inside it, and the line `end` SHALL close it when it is the innermost open block. A sub block still open at the end of a script or of standard input that is no terminal SHALL close there.

#### Scenario: End sub closes the if block in it
- **WHEN** a sub block holds `if $params.n > 1`, `say many` and then the line `end sub`
- **THEN** the if block and the sub block close, and the next line is a command of the script

### Requirement: A sub defined in one command
`sub NAME PARAM... BODY` SHALL define the sub with BODY as its one last argument, read as the lines of a block (see `handler-bodies`, "The lines of a body"), when that argument is not a parameter. On the control socket, `sub NAME PARAM...` with no body, and with `-` as its last argument, SHALL be answered with an error saying that `rslbot ctl` asks for the body or reads it with `-`.

#### Scenario: One line
- **WHEN** `rslbot ctl sub hello who:Avatar "im \$params.who hello"` is run
- **THEN** the bot has the sub `hello` with the one command `im $params.who hello`

#### Scenario: No body on the socket
- **WHEN** a client sends the fields `sub`, `hello` and `who:Avatar` separated by tabs
- **THEN** the bot answers with an error naming `rslbot ctl sub hello who:Avatar`, and no sub is made

### Requirement: The name of a sub
The name of a sub SHALL be 1 to 32 letters, digits, `_` and `-`. It SHALL NOT be the name of a command of the bot, and SHALL NOT be `list`, `call`, `if`, `elif`, `else`, `end`, `with`, `try`, `spawn`, `this`, `parent`, `for`, `local`, `locals` or `return`. A name that is refused SHALL be answered with an error saying what a name is made of or which command it is, and nothing SHALL change.

#### Scenario: A command's name
- **WHEN** the operator sends a block that opens with `sub say text:string`
- **THEN** it is refused with a text saying that `say` is a command

#### Scenario: Bad name
- **WHEN** the operator sends a block that opens with `sub "my sub"`
- **THEN** it is refused with a text saying what a name is made of

#### Scenario: A word of a block
- **WHEN** the operator sends a block that opens with `sub for`
- **THEN** it is refused with a text naming `for`

### Requirement: Parameters of a sub
A parameter SHALL be written `NAME:TYPE`, NAME made as a variable's name (see `variables`, "Variables") and TYPE one a variable may have (see `variables`, "Types of a variable"), a list and a set among them. Two parameters SHALL NOT have one name. The parameters SHALL be in the order of a call's arguments. A sub MAY have none.

#### Scenario: Two parameters
- **WHEN** a block opens with `sub invite av:Avatar group:Group`
- **THEN** the sub `invite` takes an avatar, then a group

#### Scenario: A set
- **WHEN** a block opens with `sub greet avis:set<Avatar>`
- **THEN** the sub `greet` takes a set of avatars, and `sub list` gives `greet avis:set<Avatar>`

#### Scenario: A list of positions
- **WHEN** a block opens with `sub visit spots:list<Vector>`
- **THEN** it is refused with a text saying that a list and a set hold no `Vector`

#### Scenario: One name twice
- **WHEN** a block opens with `sub pair a:int a:int`
- **THEN** it is refused with a text naming `a`

### Requirement: The commands of a sub
A sub's body SHALL hold the commands an action may use (see `event-handlers`, "Commands an action may use"), calls, if blocks (see `if-blocks`), for blocks (see `for-blocks`), `local` (see `local-variables`) and `return` (see `return-command`), with `try` and `spawn` as in an action. Another line SHALL be refused when the sub is defined, with the reason an action would give. A sub block SHALL NOT stand inside another block, and `sub` SHALL be no command of an action.

#### Scenario: Not for a sub
- **WHEN** a sub's body holds the line `persist`
- **THEN** the definition is refused with a text naming `persist` and the commands an action may use

#### Scenario: A sub inside a body
- **WHEN** a handler body holds the line `sub inner`
- **THEN** the line is refused with a text saying that a sub is defined outside every block

#### Scenario: A loop and a local
- **WHEN** a sub's body holds `local n type int`, `local n set 0`, `for av in $friends`, `local n add 1`, `end for` and `return`
- **THEN** the sub is defined

### Requirement: A sub has no event and no handler
A sub SHALL read no event and belong to no handler. `$ev`, `$parent.params`, and `this` and `parent` in place of a handler's name in the body of the sub itself, SHALL be refused when the sub is defined, with a text saying that a sub has no event and no handler. A handler body block inside the sub SHALL read `this` and `parent` as `handler-bodies` says.

#### Scenario: The event in a sub
- **WHEN** a sub's body holds `im $ev.sender hello`
- **THEN** the definition is refused with a text naming `$ev` and saying that a sub has no event

#### Scenario: This in a sub
- **WHEN** a sub's body holds `handler this disable`
- **THEN** the definition is refused with a text saying that a sub has no handler

#### Scenario: This in a block inside a sub
- **WHEN** a sub's body holds the block `handler tick action` with the line `handler this disable`
- **THEN** the sub is defined, and a call of it sets the action of `tick` to disable `tick`

### Requirement: The parameters in a sub's body
In a sub's body, `$params.NAME` SHALL stand for the argument of the parameter NAME, with its type, wherever a variable of that type may stand. `$globals`, `$me`, the lists the bot keeps and the lookups of the grid SHALL read as they do in an action.

#### Scenario: A parameter as a value
- **WHEN** the sub `hello` has the parameter `who` of the type `Avatar` and the command `im $params.who hello`, and `call hello "Jane Doe"` is run
- **THEN** Jane Doe receives `hello`

#### Scenario: No such parameter
- **WHEN** a sub with no parameter `text` has the command `say $params.text`
- **THEN** the definition is refused with a text naming `text`

### Requirement: Checking a sub
When a sub is defined, every value its commands and conditions read SHALL be checked against the types of its parameters and of the globals as they are then: each `$params.NAME` SHALL name a parameter, each global SHALL exist, and each command and test SHALL fit its types. A command on a handler SHALL be checked when it is carried out. A sub that does not check SHALL be refused, and nothing SHALL change.

#### Scenario: A type that does not fit
- **WHEN** a sub with the parameter `n` of the type `int` has the command `sleep $params.n`
- **THEN** the definition is refused with a text naming `int` and `duration`

#### Scenario: A global that is not there
- **WHEN** a sub has the command `say $globals.motd` and there is no global `motd`
- **THEN** the definition is refused with a text naming `motd` and `global motd type`

#### Scenario: A handler that is not there yet
- **WHEN** a sub has the command `handler timer1 enable` and there is no handler `timer1`
- **THEN** the sub is defined, and a call of it is refused at that command while there is none

### Requirement: Calling a sub
`call NAME ARG...` SHALL carry out the sub NAME with the arguments ARG. A command whose first word is no command of the bot SHALL be the call of the sub of that name, as with `call` in front, when the bot has that sub as the line is read. Otherwise it SHALL be refused as an unknown command, with a text naming `call`.

#### Scenario: With call
- **WHEN** the bot has the sub `hello` and `rslbot ctl call hello "Jane Doe"` is run
- **THEN** Jane Doe receives `hello`

#### Scenario: Without call
- **WHEN** the operator sends `hello "Jane Doe"` on the web console
- **THEN** Jane Doe receives `hello`, as with `call hello "Jane Doe"`

#### Scenario: An unknown word
- **WHEN** the bot has no sub `helo` and `rslbot ctl helo "Jane Doe"` is run
- **THEN** the command exits with status 1 with a text naming `helo` as an unknown command and naming `call`

### Requirement: A call of a sub that is not there yet
In a body, `call NAME ARG...` SHALL be taken when the bot has no sub NAME as the line is read, and the sub SHALL be looked for when the call is checked: by `enable` in an action, and when the sub is defined in a sub. Outside a body, a call of a sub the bot does not have SHALL be refused with a text naming `sub list`.

#### Scenario: Defined later
- **WHEN** the action of `greet` is set to `call hello $ev.sender` before the sub `hello` exists, and `hello` is defined before `handler greet enable` is run
- **THEN** `enable` succeeds

#### Scenario: Still not there
- **WHEN** `handler greet enable` is run while there is no sub `hello`
- **THEN** the command is answered with an error naming `hello` and `sub list`

### Requirement: The arguments of a call
A call SHALL have one argument for each parameter of the sub, in their order. A written argument SHALL be read as a value of the parameter's type is written for a variable (see `variables`, "Written forms of a variable's values"). A `Vector` SHALL be one argument of three numbers. In a body an argument MAY be a `$` value of the parameter's type. A call that does not fit SHALL be refused, naming the parameter. "A list or a set as an argument" says what a parameter that is a list or a set takes.

#### Scenario: Too few
- **WHEN** the sub `invite` has two parameters and `rslbot ctl call invite "Jane Doe"` is run
- **THEN** the command exits with status 1 with a text naming `group` and the parameters of `invite`

#### Scenario: A value of the firing
- **WHEN** `greet` for `im:avatar` has the action `call hello $ev.sender`
- **THEN** `enable` succeeds, and a firing sends the sender `hello`

#### Scenario: A value of another type
- **WHEN** `greet` for `im:avatar` has the action `call hello $ev.text`
- **THEN** `enable` is answered with an error naming `who`, `string` and `Avatar`

#### Scenario: A position
- **WHEN** the sub `goto` has the parameters `spot:Vector` and `region:string`, and `rslbot ctl call goto "128 128 25" Club` is run
- **THEN** the avatar is teleported to 128, 128, 25 in `Club`

### Requirement: Values in a call at top level
A call outside every body SHALL take as arguments only values that need no event and no handler, as the condition of an if block at top level does (see `if-blocks`, "What a top-level condition reads"). `$ev`, `$params` and `$parent.params` SHALL be refused there. In the startup script, and in a top-level block, `$locals` SHALL read the locals in scope there (see `local-variables`).

#### Scenario: A global as an argument
- **WHEN** the global `boss` of the type `Avatar` holds Jane Doe and `call hello $globals.boss` is entered at the prompt of `rslbot ctl`
- **THEN** Jane Doe receives `hello`

#### Scenario: A local of the script
- **WHEN** the startup script has `local boss type Avatar`, `local boss set "Jane Doe"` and `call hello $locals.boss`
- **THEN** Jane Doe receives `hello`

### Requirement: Carrying out a call
A call SHALL carry out the commands of the sub in order, as the commands of an action are carried out (see `event-handlers`, "Carrying out an action"). A refused command not marked with `try` SHALL end the sub, and the call SHALL then be refused with that command's error, naming the sub and the line of its body. A sub carried out to its end SHALL have succeeded.

#### Scenario: Refused inside
- **WHEN** the second command of the sub `hello` is refused
- **THEN** the third is not carried out, and the call is refused with the second's error, naming `hello` and line 2

### Requirement: The sub a call carries out
A call SHALL carry out the sub as it is when the call starts. A change to the sub, or its deletion, while the call is under way SHALL NOT change that call.

#### Scenario: Changed meanwhile
- **WHEN** a call of `hello` sleeps in its first command and the operator then replaces `hello`
- **THEN** the call goes on with the commands it started with, and the next call carries out the new ones

### Requirement: Try and spawn in front of a call
`try` in front of a call SHALL keep its refusal from ending what the call stands in. `spawn` in front of a call SHALL NOT wait for the sub: what the call stands in SHALL go on as with any spawned command (see `event-handlers`, "Spawn in an action"), and the sub SHALL go on to its end by itself.

#### Scenario: Spawned in an action
- **WHEN** `greet` has the commands `spawn call wave $ev.sender` and `say done`, and `wave` starts with `sleep 5s`
- **THEN** the avatar says `done` at once, and `wave` carries on five seconds later

#### Scenario: Refused after it went on
- **WHEN** a spawned call is refused after its action has gone on
- **THEN** the action has succeeded, and the operator log has the line of the refused command, naming the handler and the sub

### Requirement: A call from an action
A call in an action SHALL be carried out as the handler's: the commands of the sub SHALL be the handler's commands, held to the RLV restrictions and changing the placement mode as the action's own (see `event-handlers`, "Whose commands an action's are"). Their lines in the operator log SHALL name the handler and the sub. A handler SHALL carry out no other firing until the call has ended, unless it was spawned.

#### Scenario: Held back by RLV
- **WHEN** a collar holds `sendim` and `greet` calls `hello` for Jane Doe's message
- **THEN** Jane Doe receives nothing, and the operator log names `greet`, `hello` and `sendim`

#### Scenario: Disabled during a call
- **WHEN** `handler greet disable` is run while a call of `greet` sleeps
- **THEN** the firing ends there, as a sleeping firing does

### Requirement: Enabling a handler that calls a sub
`enable` SHALL check each call of the action: that its sub exists, that its arguments fit the parameters, and, for the subs it calls and those they call in turn, what "Commands an action may use" checks for the handler's event. The globals a called sub reads SHALL count as read by the handler.

#### Scenario: A message for every message, through a sub
- **WHEN** `echo` for `sent:im` has the action `call hello $ev.to`, and `hello` sends an `im`
- **THEN** `handler echo enable` is answered with the error saying that a handler for `sent` sends no instant message, naming `hello`

#### Scenario: A global read through a sub
- **WHEN** the enabled `greet` calls a sub that reads `$globals.motd`, and `global motd delete` is run
- **THEN** the command is answered with an error naming `greet` and `handler greet disable`

### Requirement: A call by the operator
A call the operator gives SHALL carry out the sub's commands as the operator's, through the interface it came from: held to the RLV restrictions and changing the placement mode as the same commands of the operator (see `rlv-restrictions`, "Operator commands under restrictions"). A call that is the exempt command of `rlv mode override` SHALL exempt every command of the sub.

#### Scenario: Refused by RLV
- **WHEN** a collar holds `tploc` and `rslbot ctl call goto "128 128 25" Club` is run
- **THEN** the command exits with status 1 with the error of the `tp`, naming `tploc`, `goto` and line 1

#### Scenario: Exempt
- **WHEN** RLV is in override and `rslbot ctl call goto "128 128 25" Club` is run
- **THEN** the teleport is carried out, and RLV is on again

#### Scenario: Manual after a teleport
- **WHEN** the bot holds a seat and the operator calls `goto`
- **THEN** `status` prints `mode: manual`

### Requirement: The answer of a call by the operator
A call the operator gives SHALL be answered when the sub has ended: with success and the texts of the answers of its commands, one per line, in order, or with the error of the command that ended it. A spawned call SHALL be answered as a spawned command is (see `command-timing`).

#### Scenario: Two answers
- **WHEN** the sub `twice` has the commands `say one` and `say two`, and `rslbot ctl call twice` is run
- **THEN** the command prints the answers of both `say` commands and exits with status 0

#### Scenario: Spawned
- **WHEN** `rslbot ctl spawn call goto "128 128 25" Club` is run
- **THEN** the command exits at once with the answer `spawned`, and the avatar is teleported

### Requirement: No cycle of calls
A sub SHALL NOT call itself, directly or through the subs it calls. A definition that would make such a cycle SHALL be refused with a text naming the subs of the cycle, and nothing SHALL change.

#### Scenario: Itself
- **WHEN** a block `sub again` holds the line `call again`
- **THEN** the definition is refused with a text naming `again`

#### Scenario: Through another
- **WHEN** `a` calls `b`, and a block `sub b` with the line `call a` is sent
- **THEN** it is refused with a text naming `a` and `b`, and `b` is as it was

### Requirement: Changing a sub that enabled handlers call
A definition that replaces a sub SHALL be checked for every sub that calls it, as that sub's definition checks its calls, and for every enabled handler that calls it, directly or through other subs, as `enable` of that handler would. Where one fails, the definition SHALL be refused with that error, naming the sub, or the handler and `handler NAME disable`, and nothing SHALL change.

#### Scenario: A parameter more
- **WHEN** the enabled `greet` has the action `call hello $ev.sender` and a block `sub hello who:Avatar text:string` is sent
- **THEN** it is refused with a text naming `greet`, `text` and `handler greet disable`

#### Scenario: Only disabled callers
- **WHEN** the same block is sent while `greet` is disabled
- **THEN** `hello` is replaced, and `handler greet enable` is then refused, naming `text`

### Requirement: Deleting a sub
`sub NAME delete` SHALL delete the sub. It SHALL be refused while an enabled handler calls it, directly or through other subs, with a text naming the handler and `handler NAME disable`, and while another sub calls it, naming that sub. A NAME that names no sub SHALL be answered with an error naming `sub list`.

#### Scenario: Deleted
- **WHEN** no handler and no sub calls `wave`, and `rslbot ctl sub wave delete` is run
- **THEN** `wave` no longer exists

#### Scenario: Called by an enabled handler
- **WHEN** the enabled `greet` calls `hello` and `rslbot ctl sub hello delete` is run
- **THEN** the command exits with status 1 with a text naming `greet` and `handler greet disable`

### Requirement: Listing the subs
`sub list` SHALL answer with one line for each sub, in the order they were made: its name and its parameters as they are written in its opening line. With no sub it SHALL answer with a text saying that there is none.

#### Scenario: Two subs
- **WHEN** the bot has the subs `wave` with `who:Avatar` and then `twice` with no parameter, and `rslbot ctl sub list` is run
- **THEN** the answer is the lines `wave who:Avatar` and `twice`

### Requirement: Showing a sub
`sub NAME show` SHALL give the opening line of the sub, the lines of its body two blanks further in, and `end sub`. Each command SHALL be written out in full, the dots of `with` expanded and comments left out, and a block inside SHALL be shown as `handler-bodies` and `if-blocks` say.

#### Scenario: Shown
- **WHEN** `wave` was defined with `sub wave who:Avatar`, `with im $params.who`, `. hello # first` and `end sub`, and `rslbot ctl sub wave show` is run
- **THEN** the answer is `sub wave who:Avatar`, `  im $params.who hello` and `end sub`

### Requirement: A call shown
`handler NAME show`, `sub NAME show` and the answer of `handler NAME action` SHALL give a call with `call` in front, however it was written, and its arguments as they were written.

#### Scenario: Written without call
- **WHEN** the action of `greet` was set with the line `wave $ev.sender` while the bot had the sub `wave`, and `handler greet show` is run
- **THEN** the action is shown as `call wave $ev.sender`

### Requirement: Writing a sub at each interface
A sub block SHALL be written with `rslbot ctl`, at its prompt, on the web console and over XMPP as a body block is (see `handler-bodies`): `sub NAME PARAM...` in place of `handler NAME action`, `write the sub body` in place of `write the handler body`, and `sub NAME PARAM... -` for the whole body at once. The line that closes the outer sub block SHALL send it.

#### Scenario: Written with rslbot ctl
- **WHEN** `rslbot ctl sub wave who:Avatar` is run in a terminal and `im $params.who hello` and `end sub` are entered
- **THEN** it printed `write the sub body` and the prompt `> `, and the bot has the sub `wave`

#### Scenario: From a file
- **WHEN** `rslbot ctl sub wave who:Avatar - < wave.rsl` is run
- **THEN** the body of `wave` is the content of `wave.rsl`

### Requirement: A list or a set as an argument
A parameter of the type `list<T>` or `set<T>` SHALL take a `$` value that is a list of T: a variable or a local that is a `list<T>` or a `set<T>`, a list the bot keeps whose elements are T, or a list of values of the event whose elements are T. Another type SHALL be refused, naming the parameter and both types. A written argument SHALL be refused, with a text saying that such a parameter takes a `$` value, as `$globals.NAME`.

#### Scenario: A local set
- **WHEN** an action has `local subscribe_list type set<Avatar>`, `local subscribe_list add "Bob" "Alice"` and `call greet $locals.subscribe_list`, and `greet` takes `avis:set<Avatar>`
- **THEN** `enable` succeeds, and a firing sends Bob Resident and Alice Resident the IM of `greet`

#### Scenario: The avatars nearby
- **WHEN** an action has `call greet $nearby.avatars`
- **THEN** `greet` goes through the avatars in the region as the bot knows them when the call is made

#### Scenario: Another element type
- **WHEN** an action has `call greet $groups`
- **THEN** `enable` is answered with an error naming `avis`, `Group` and `Avatar`

#### Scenario: Written out
- **WHEN** `rslbot ctl call greet "Jane Doe"` is run
- **THEN** the command exits with status 1 with a text naming `avis` and saying that it takes a `$` value

### Requirement: What a list argument hands the sub
A call SHALL hand a parameter that is a list or a set a copy of the argument's elements as they are when the call is made: a later change to the variable, the local or the list SHALL NOT change the parameter, and the sub SHALL NOT change the argument. A `set<T>` parameter SHALL hold each element once, the first of two that are the same, and a `list<T>` parameter every element in order. A list the bot keeps SHALL be read as a for block reads it (see `for-blocks`, "A kept list in a for block").

#### Scenario: A list for a set
- **WHEN** the global `words` of the type `list<string>` holds `yes`, `no` and `yes`, and the sub `tell` with `ws:set<string>` is called with `$globals.words`
- **THEN** `$params.ws.count()` is `2` in the sub

#### Scenario: Changed after the call
- **WHEN** a spawned call of `greet` with `$globals.vips` sleeps, and `global vips clear` is run
- **THEN** `greet` still goes through the avatars `vips` held when it was called

### Requirement: A list parameter in a sub's body
In a sub's body, a parameter that is a list or a set SHALL stand where a variable that is a list or a set may: on the right of `in` and `not in`, in an empty test, with `count()`, as the value of a for block, and as the argument of a call for a parameter that takes it. It SHALL be no value for any other command, and SHALL NOT be written.

#### Scenario: A count
- **WHEN** the sub `greet` has `say $"${params.avis.count()} subscribers"` and is called with a set of two avatars
- **THEN** the avatar says `2 subscribers`

#### Scenario: Handed on
- **WHEN** the sub `outer` with `avis:set<Avatar>` has the line `call greet $params.avis`
- **THEN** the sub `outer` is defined
