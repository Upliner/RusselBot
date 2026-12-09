# variables Specification

## Purpose

Defines variables: named, typed values that a handler keeps as its parameters and that the bot keeps as globals. It says how a variable is made, typed, set, added to, removed from, cleared, shown and deleted with the `handler H param` and `global` commands, how a handler reads them as `$params.NAME` and `$globals.NAME`, and that the old `list` command is gone.

## Requirements

### Requirement: Variables
A variable SHALL have a name, a type and a value. A parameter of a handler (see `event-handlers`, "Parameters") SHALL be a variable of that handler, which the handlers that depend on it read too, and a global variable SHALL belong to no handler. Both SHALL be made, changed and shown with the same forms, and read by a handler in the same way: its own parameter as `$params.NAME`, one of the handler it depends on as `$parent.params.NAME`, and a global as `$globals.NAME`. The action of a handler MAY change a parameter of its family and a global with the forms `set`, `add`, `remove` and `clear` (see `event-handlers`, "Writing a variable in an action"), and what it changes SHALL be changed as by the operator's command. A name SHALL be 1 to 32 letters, digits and `_`, and SHALL NOT be the word of a form.

#### Scenario: The same forms
- **WHEN** `handler tp param trusted type set<Avatar>` and `global trusted type set<Avatar>` are run, and then `handler tp param trusted add "Jane Doe"` and `global trusted add "John Roe"`
- **THEN** the parameter `trusted` of `tp` holds Jane Doe and the global `trusted` holds John Roe, and the two are told apart as `$params.trusted` and `$globals.trusted`

#### Scenario: One name in two handlers
- **WHEN** `tp` and `friend` each have a parameter `trusted`, and `handler tp param trusted add "Jane Doe"` is run
- **THEN** the parameter `trusted` of `friend` holds what it held

#### Scenario: Bad name
- **WHEN** `rslbot ctl global my-list type string` is run
- **THEN** the command exits with status 1 with a text that says what a name is made of

#### Scenario: The word of a form as a name
- **WHEN** `rslbot ctl handler greet param add message string` is run
- **THEN** the command exits with status 1 with a text saying that `add` is a form and no name, and that the name comes first, as in `handler greet param message type string`

#### Scenario: Changed by an action as by the operator
- **WHEN** an action has carried out `global words add yes` twice on the global `words` of the type `list<string>`, and the operator runs `rslbot ctl global words add yes`
- **THEN** the list holds `yes` three times, and on a `set<string>` once

### Requirement: Forms of a variable
After `handler NAME param PARAM` and after `global NAME` SHALL stand one of the forms `type TYPE`, `set VALUE...`, `add VALUE...`, `remove VALUE...`, `clear`, `show` and `delete`. A command with no form, an unknown form or arguments its form does not take SHALL be answered with an error that names the forms, and SHALL change nothing. Every form but `type` SHALL be answered with an error naming `type` where there is no variable of that name.

#### Scenario: Unknown form
- **WHEN** `rslbot ctl global trusted append "Jane Doe"` is run
- **THEN** the command exits with status 1 with a text that lists the forms

#### Scenario: No form
- **WHEN** `rslbot ctl global trusted` is run
- **THEN** the command exits with status 1 and nothing is changed

#### Scenario: No such global
- **WHEN** `rslbot ctl global trusted show` is run and there is no global `trusted`
- **THEN** the command exits with status 1 with a text that names `trusted` and `global trusted type`

#### Scenario: No such parameter
- **WHEN** `rslbot ctl handler greet param message set Away` is run and `greet` has no parameter `message`
- **THEN** the command exits with status 1 with a text that names `message` and `handler greet param message type`, and no parameter is made

### Requirement: Types of a variable
`type TYPE` SHALL make the variable when there is none, with no value, or as a list or a set that holds nothing. TYPE SHALL be `string`, `int`, `float`, `bool`, `uuid`, `duration`, `amount`, an enum of `bot-events`, `Avatar`, `Object`, `Group`, `Experience`, `Vector`, or `list<T>` or `set<T>` with T any of these but `Vector`. The type SHALL change only while the variable holds nothing: with a value the error SHALL name `delete`, and with elements `clear`.

#### Scenario: Made by its type
- **WHEN** `rslbot ctl global greeting type string` is run and there is no global `greeting`
- **THEN** there is a global `greeting` of the type `string` with no value

#### Scenario: A set of avatars
- **WHEN** `rslbot ctl handler tp param trusted type 'set<Avatar>'` is run
- **THEN** `tp` has the parameter `trusted`, a set of avatars that holds nothing

#### Scenario: An enum
- **WHEN** `rslbot ctl global wanted type RequestKind` and `rslbot ctl global wanted set anim` are run
- **THEN** the global `wanted` has the value `anim`

#### Scenario: Fixed while it has elements
- **WHEN** the global `trusted` of the type `set<Avatar>` holds Jane Doe and `rslbot ctl global trusted type 'set<Group>'` is run
- **THEN** the command exits with status 1 with a text that names `global trusted clear`, and the type is unchanged

#### Scenario: Fixed once it has a value
- **WHEN** the parameter `count` of `greet` has the type `int` and the value 3, and `rslbot ctl handler greet param count type string` is run
- **THEN** the command exits with status 1 with a text that names `handler greet param count delete`, and the type is unchanged

#### Scenario: The type it has
- **WHEN** `rslbot ctl global trusted type 'set<Avatar>'` is run on the global of that type, which holds Jane Doe
- **THEN** the command exits with status 0 and says that nothing changed

#### Scenario: No such type
- **WHEN** `rslbot ctl global trusted type time` or `rslbot ctl global trusted type any` is run
- **THEN** the command exits with status 1 with a text that lists the types a variable may have, and no variable is made

#### Scenario: A list of positions
- **WHEN** `rslbot ctl global spots type 'list<Vector>'` is run
- **THEN** the command exits with status 1 with a text saying that a list and a set hold no `Vector`

### Requirement: Lists and sets
A variable of the type `list<T>` SHALL hold values of the type T in the order they were added, a value as many times as it was added. One of the type `set<T>` SHALL hold each value once, in the order they were first added: two values SHALL be one where they are written the same (see "Written forms of a variable's values"). A handler SHALL read the two alike.

#### Scenario: Twice in a list
- **WHEN** `global words type list<string>` and then `global words add yes no yes` are run
- **THEN** the list holds `yes`, `no` and `yes`, three values

#### Scenario: Once in a set
- **WHEN** `global words type set<string>` and then `global words add yes no yes` are run
- **THEN** the set holds `yes` and `no`, and the answer says that 2 were added

#### Scenario: Read alike
- **WHEN** `tp` has the test `$ev.sender in $params.trusted`, and `trusted` holds Jane Doe
- **THEN** the test holds for Jane Doe's offer whether `trusted` is a `list<Avatar>` or a `set<Avatar>`

### Requirement: Setting a value
`set VALUE...` SHALL give the variable its value. For a variable that is neither a list nor a set the arguments SHALL be joined with single spaces and read as its type. For a list or a set each argument SHALL be read as one value of T, and they SHALL take the place of what it held, a set keeping the first of two that are the same. A value that does not read SHALL be answered with an error naming it and the type, and SHALL change nothing.

#### Scenario: A text of several words
- **WHEN** `global greeting type string` and `global greeting set back in  an hour` are run
- **THEN** the value of `greeting` is `back in an hour`

#### Scenario: A value of another type
- **WHEN** the global `floor` has the type `amount` and the value L$100, and `rslbot ctl global floor set -5` is run
- **THEN** the command exits with status 1 with a text that names `-5` and `amount`, and the value is still L$100

#### Scenario: A list set anew
- **WHEN** the global `words` of the type `list<string>` holds `yes` and `rslbot ctl global words set no maybe no` is run
- **THEN** the list holds `no`, `maybe` and `no`

#### Scenario: A set set anew
- **WHEN** the global `words` of the type `set<string>` holds `yes` and `rslbot ctl global words set no maybe no` is run
- **THEN** the set holds `no` and `maybe`

#### Scenario: Nothing to set
- **WHEN** `rslbot ctl global words set` is run
- **THEN** the command exits with status 1 with a text that names `clear`, and the variable is unchanged

### Requirement: A position as a value
A variable of the type `Vector` SHALL be set with three numbers, metres east, north and up, each written as a `float` is (see `bot-events`). Anything else SHALL be answered with an error naming `Vector` and the three numbers. `show` SHALL give it as the bot writes a position.

#### Scenario: Three numbers
- **WHEN** `handler club param spot type Vector` and `handler club param spot set 128 128 25.5` are run
- **THEN** the value of `spot` is the position 128 east, 128 north and 25.5 up

#### Scenario: Two numbers
- **WHEN** `rslbot ctl handler club param spot set 128 128` is run
- **THEN** the command exits with status 1 with a text that names `Vector` and says that a position is three numbers, and `spot` is unchanged

### Requirement: Adding values
On a list or a set, `add VALUE...` SHALL read every VALUE as one value of T. A list SHALL take every one of them at its end, in the order given, and a set those it does not hold yet. When one VALUE does not read as T, the command SHALL be answered with an error naming it and the type, and SHALL add nothing. The answer SHALL say how many values were added and how many the variable holds. On a variable of the type `int`, `float` or `amount`, `add` SHALL count (see "Counting on a number"). On any other variable `add` SHALL be an error that names `set` and says that `add` is for a list, a set and a number.

#### Scenario: Two avatars
- **WHEN** `rslbot ctl global trusted add "Jane Doe" 11111111-2222-3333-4444-555555555555` is run on the empty global `trusted` of the type `set<Avatar>`
- **THEN** the set holds the avatar named Jane Doe and the avatar of that UUID, and the answer says that 2 were added

#### Scenario: A value that does not read
- **WHEN** `rslbot ctl global harmless add anim dance` is run on the global `harmless` of the type `set<RequestKind>`
- **THEN** the command exits with status 1 with a text that names `dance` and `RequestKind`, and `anim` is not added either

#### Scenario: Held by a set already
- **WHEN** `rslbot ctl global harmless add anim` is run and the set holds `anim` already
- **THEN** the set holds `anim` once, and the answer says that nothing was added

#### Scenario: Held by a list already
- **WHEN** `rslbot ctl global words add yes` is run and the global `words` of the type `list<string>` holds `yes` already
- **THEN** the list holds `yes` twice, and the answer says that 1 was added

#### Scenario: Added to a text
- **WHEN** `rslbot ctl global greeting add Hello` is run on the global `greeting` of the type `string`
- **THEN** the command exits with status 1 with a text that names `global greeting set`

#### Scenario: Added to a truth value
- **WHEN** `rslbot ctl global open add true` is run on the global `open` of the type `bool`
- **THEN** the command exits with status 1 with a text that names `global open set` and says that `add` is for a list, a set and a number

### Requirement: Written forms of a variable's values
A value SHALL be written for a variable as on the right of `==` in a filter test (see `event-handlers`, "Filter tests"): an `Avatar` as a UUID or a name, an `Object`, a `Group` and an `Experience` as a UUID, an enum as one of its names. An avatar given by name SHALL be kept as that name and SHALL NOT be looked up on the grid. An avatar by name and the same avatar by UUID SHALL be two values.

#### Scenario: Name before the first login
- **WHEN** the startup script has `global trusted type set<Avatar>` and `global trusted add jane.doe` at its head
- **THEN** both are carried out before the first login, and the set holds the avatar named Jane Doe

#### Scenario: A group by name
- **WHEN** `rslbot ctl global clubs add Builders` is run on the global `clubs` of the type `set<Group>`
- **THEN** the command exits with status 1 with a text that says a group is written as its UUID

#### Scenario: By name and by UUID
- **WHEN** `rslbot ctl global trusted add "Jane Doe"` and then `rslbot ctl global trusted add` with Jane Doe's UUID are run on the empty set
- **THEN** the set holds two values, and `rslbot ctl global trusted remove jane.doe` leaves the one of her UUID

### Requirement: Removing values and clearing
On a list or a set, `remove VALUE...` SHALL read every VALUE as `add` does and take out every element written the same, from a list each time it holds it. It SHALL answer with how many it took out, and a VALUE that is not held SHALL NOT be an error. `clear` SHALL take out every element and keep the variable and its type. On a variable of the type `int`, `float` or `amount`, `remove` SHALL count (see "Counting on a number"). `clear` on such a variable, and both forms on any other variable that is neither a list nor a set, SHALL be an error naming `set` and `delete`.

#### Scenario: Removed by name
- **WHEN** the global `trusted` holds the avatar named Jane Doe and `rslbot ctl global trusted remove jane.doe` is run
- **THEN** the set is empty and the answer says that 1 was removed

#### Scenario: Not held
- **WHEN** `rslbot ctl global trusted remove "John Roe"` is run and the set does not hold him
- **THEN** the command exits with status 0 and says that nothing was removed

#### Scenario: Every time a list holds it
- **WHEN** the global `words` of the type `list<string>` holds `yes`, `no` and `yes`, and `rslbot ctl global words remove yes` is run
- **THEN** the list holds `no`, and the answer says that 2 were removed

#### Scenario: Cleared
- **WHEN** `rslbot ctl global trusted clear` is run on the global of the type `set<Avatar>` with two elements
- **THEN** the set is empty and its type is still `set<Avatar>`

#### Scenario: A text cleared
- **WHEN** `rslbot ctl global greeting clear` is run on the global `greeting` of the type `string`
- **THEN** the command exits with status 1 with a text that names `global greeting set` and `global greeting delete`, and the value is unchanged

#### Scenario: A number cleared
- **WHEN** `rslbot ctl global seen clear` is run on the global `seen` of the type `int` with the value `5`
- **THEN** the command exits with status 1 with a text that names `global seen set` and `global seen delete`, and the value is still `5`

#### Scenario: Taken out of a text
- **WHEN** `rslbot ctl global greeting remove Hello` is run on the global `greeting` of the type `string`
- **THEN** the command exits with status 1 with a text that names `global greeting set`, and says that `remove` is for a list, a set and a number

### Requirement: Counting on a number
On a variable of the type `int`, `float` or `amount` that has a value, `add VALUE` SHALL add VALUE, read as the variable's type, to that value, and `remove VALUE` SHALL take it away. The answer SHALL give the new value, as the answer of `set` does. One VALUE SHALL be given: several, and one that does not read as the type, SHALL be an error that changes nothing. On such a variable that has no value both forms SHALL be an error naming `set`.

#### Scenario: Counted up
- **WHEN** the global `seen` of the type `int` has the value `4` and `rslbot ctl global seen add 1` is run
- **THEN** the value is `5`, and the answer is `global seen = 5`

#### Scenario: Counted down
- **WHEN** the parameter `left` of `greet`, an `int`, has the value `3` and `rslbot ctl handler greet param left remove 2` is run
- **THEN** the value is `1`, and the answer is `handler greet param left = 1`

#### Scenario: Below nothing
- **WHEN** the global `seen` has the value `3` and `rslbot ctl global seen remove 10` is run
- **THEN** the value is `-7`, which an `int` holds

#### Scenario: A step written with a minus
- **WHEN** the global `seen` has the value `3` and `rslbot ctl global seen add -1` is run
- **THEN** the value is `2`

#### Scenario: A sum of money
- **WHEN** the global `tips` of the type `amount` has the value L$100 and `rslbot ctl global tips add 250` is run
- **THEN** the value is L$350

#### Scenario: A number with a fraction
- **WHEN** the global `level` of the type `float` has the value `1.5` and `rslbot ctl global level add 0.25` is run
- **THEN** the value is `1.75`

#### Scenario: Never set
- **WHEN** `global seen type int` was run and nothing else, and `rslbot ctl global seen add 1` is run
- **THEN** the command exits with status 1 with a text that names `global seen set`, and the variable still has no value

#### Scenario: Two steps at once
- **WHEN** `rslbot ctl global seen add 1 2` is run
- **THEN** the command exits with status 1 with a text saying that an `int` is counted on by one value, and the value is unchanged

#### Scenario: A step that is no number
- **WHEN** `rslbot ctl global seen add one` is run
- **THEN** the command exits with status 1 with a text that names `one` and `int`

#### Scenario: A step of another type
- **WHEN** `rslbot ctl global seen add 0.5` is run on the global `seen` of the type `int`
- **THEN** the command exits with status 1 with a text that names `0.5` and `int`

### Requirement: A result the type cannot hold
`add` and `remove` on a number SHALL be answered with an error naming the variable and its type, and SHALL leave the value as it was, where the result is one the type does not hold: an `amount` below nothing or above the largest amount, an `int` beyond the largest or the smallest whole number an `int` holds, and a `float` that is no finite number.

#### Scenario: More than there is
- **WHEN** the global `tips` of the type `amount` has the value L$100 and `rslbot ctl global tips remove 250` is run
- **THEN** the command exits with status 1 with a text that names `tips` and `amount`, and the value is still L$100

#### Scenario: Down to nothing
- **WHEN** the global `tips` has the value L$100 and `rslbot ctl global tips remove 100` is run
- **THEN** the value is L$0

#### Scenario: Past the largest whole number
- **WHEN** the global `seen` of the type `int` has the value `9223372036854775807` and `rslbot ctl global seen add 1` is run
- **THEN** the command exits with status 1 with a text that names `seen` and `int`, and the value is unchanged

#### Scenario: A negative amount as a step
- **WHEN** `rslbot ctl global tips add -5` is run
- **THEN** the command exits with status 1 with a text that names `-5` and `amount`, as `set -5` does

### Requirement: Showing a variable
`show` SHALL answer with the variable's type and its value: the elements of a list or a set one on a line, in order, and the value of any other variable, or that it has none. It SHALL change nothing.

#### Scenario: A set
- **WHEN** the global `trusted` of the type `set<Avatar>` holds Jane Doe by name and one avatar by UUID, and `rslbot ctl global trusted show` is run
- **THEN** the answer gives `set<Avatar>`, then the name, then the UUID

#### Scenario: A text
- **WHEN** the parameter `message` of `greet` has the value `back in an hour` and `rslbot ctl handler greet param message show` is run
- **THEN** the answer gives `string` and `back in an hour`

#### Scenario: No value yet
- **WHEN** `rslbot ctl global greeting show` is run on a global that was made and never set
- **THEN** the command exits with status 0 and says that `greeting` has no value

### Requirement: A variable an enabled handler reads
`delete` SHALL remove the variable. While an enabled handler reads it, in a test, a pause key or its action, or writes it in its action, `delete` and a `type` that would change its type SHALL be answered with an error naming the handler and `handler NAME disable`. A parameter SHALL so be held by its own handler and by every handler of its family that reads or writes it. `set`, `add`, `remove` and `clear` SHALL work at any time: a test SHALL read the variable as it is when the test is read, and an action as it is when the command that names it is carried out.

#### Scenario: Deleted
- **WHEN** no enabled handler reads the global `trusted` and `rslbot ctl global trusted delete` is run
- **THEN** `rslbot ctl global trusted show` exits with status 1 after it

#### Scenario: A global in use
- **WHEN** the enabled handler `tp` has the test `$ev.sender in $globals.trusted` and `rslbot ctl global trusted delete` is run
- **THEN** the command exits with status 1 with a text that names `tp` and `handler tp disable`, and the global is kept

#### Scenario: A parameter in use
- **WHEN** the enabled handler `greet` has the action `im $ev.sender $params.message` and `rslbot ctl handler greet param message delete` is run
- **THEN** the command exits with status 1 with a text that names `handler greet disable`, and the parameter is kept

#### Scenario: A parameter nothing reads
- **WHEN** the enabled handler `greet` has a parameter `spare` that neither its filter, its pause key nor its action names, and `rslbot ctl handler greet param spare delete` is run
- **THEN** the command exits with status 0 and `greet` stays enabled

#### Scenario: Changed while in use
- **WHEN** the enabled handler `tp` has the test `$ev.sender in $globals.trusted`, `rslbot ctl global trusted add "John Roe"` is run, and John Roe then offers the avatar a teleport
- **THEN** the test holds for his offer

#### Scenario: Changed between two commands
- **WHEN** `greet` has the commands `im $ev.sender $params.message`, `sleep 10s` and `im $ev.sender $params.message`, `message` is `one`, and `rslbot ctl handler greet param message set two` is run while a firing sleeps
- **THEN** the sender receives `one` and then `two`

#### Scenario: A parameter a dependent handler reads
- **WHEN** the enabled handler `greet:seen` has the test `$ev.to in $parent.params.known`, `greet` is disabled, and `rslbot ctl handler greet param known delete` is run
- **THEN** the command exits with status 1 with a text that names `greet:seen` and `handler greet:seen disable`, and the parameter is kept

#### Scenario: A global an action writes
- **WHEN** the enabled handler `note` has the action `global last set $ev.text`, nothing reads the global `last`, and `rslbot ctl global last delete` is run
- **THEN** the command exits with status 1 with a text that names `note` and `handler note disable`

#### Scenario: Written by an action while it is read
- **WHEN** the enabled handler `tell` reads `$globals.last` and the action of `note` sets it
- **THEN** each firing of `tell` reads what `note` last wrote

### Requirement: Global command
The control socket SHALL accept the command `global`. With no argument it SHALL answer with one line for each global variable, in the order they were made: its name, its type, and its value or, for a list or a set, how many elements it holds. Otherwise its first argument SHALL be a variable's name, followed by a form of "Forms of a variable". It SHALL change nothing of a handler's parameters.

#### Scenario: The globals
- **WHEN** the globals `trusted`, a `set<Avatar>` with two elements, and `greeting`, a `string` with the value `Hello`, exist and `rslbot ctl global` is run
- **THEN** the answer has two lines, `trusted` first with its type and 2, then `greeting` with its type and `Hello`

#### Scenario: No globals
- **WHEN** no global exists and `rslbot ctl global` is run
- **THEN** the command exits with status 0 and says that there are none

#### Scenario: Parameters are not listed
- **WHEN** `tp` has the parameter `trusted`, no global exists, and `rslbot ctl global` is run
- **THEN** the answer says that there are none

### Requirement: Where the global command works
The `global` command SHALL be carried out whether or not the bot is in a region. It SHALL NOT be refused by any RLV restriction and SHALL NOT be the command that `rlv mode override` exempts. It SHALL be accepted through every interface that takes commands, and SHALL be answered by the handlers of `event-handlers`. Every change SHALL be written to the operator log. No variable SHALL be saved: a restarted bot has the variables its startup script makes.

#### Scenario: Between logins
- **WHEN** the bot is between logins and `rslbot ctl global trusted add "Jane Doe"` is run
- **THEN** the command exits with status 0

#### Scenario: Through XMPP
- **WHEN** an owner sends `global trusted show` to the control contact
- **THEN** the owner receives the variable's type and its elements

#### Scenario: Override kept
- **WHEN** `rlv mode override` is in force and `rslbot ctl global` is run
- **THEN** the override is still in force after it

#### Scenario: Not saved
- **WHEN** `rslbot ctl global trusted add "John Roe"` is run and the bot is restarted with the same config
- **THEN** the global `trusted` is as the startup script makes it

#### Scenario: A bot without handlers
- **WHEN** a bot is made with an empty list of handlers and is given the command `global`
- **THEN** the command is answered with an error naming `global`

### Requirement: No list command
The bot SHALL have no `list` command. `list`, with any arguments or none, SHALL be answered with an error that names `global` and `handler NAME param`, and SHALL change nothing.

#### Scenario: The old command
- **WHEN** `rslbot ctl list trusted add "Jane Doe"` is run
- **THEN** the command exits with status 1 with a text that names `global` and `handler NAME param`, and no variable is made

#### Scenario: Alone
- **WHEN** `rslbot ctl list` is run
- **THEN** the command exits with status 1 with a text that names `global`
