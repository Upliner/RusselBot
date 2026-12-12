# Spec Delta

## MODIFIED Requirements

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

## ADDED Requirements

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
