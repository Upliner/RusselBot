## MODIFIED Requirements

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
