# Proposal

## Why

The bot has two kinds of named values that a handler reads, built apart and unlike each other. A parameter belongs to one handler, holds one scalar, is made with `param add` and set with `param set`, and is read as `$params.NAME`. A list belongs to nobody, holds many values, is made and changed with the `list` command, and is read by a bare word on the right of `in`, which is the only place it can stand. So a text or a number that two handlers share cannot be kept anywhere, a handler cannot have a list of its own, and the lists of every handler share one space of names: the auto-accept rules alone put up to thirty lists named `accept-...` and `except-...` beside the operator's.

Both are variables: a name, a type and a value. This change makes them one thing with one set of forms, kept in two places: a handler's parameters, which are its local variables, and the global variables. It is the first of two changes; the second lets a handler's action write variables and adds `this`, `parent` and `$parent.params.NAME`.

## What Changes

- **One kind of variable.** A variable has a name, a type and a value. Its type is a scalar (`string`, `int`, `float`, `bool`, `uuid`, `duration`, `amount`), an enum, `Avatar`, `Object`, `Group`, `Experience`, a position (`Vector`, written as three numbers), or `list<T>` or `set<T>` of any of these but a position.
- **A new type, `set<T>`.** It holds a value once: adding one it holds changes nothing. **`list<T>` keeps every value added, in order, repeated or not.** Until now a list dropped what it held already; that is what a set does now.
- **One set of forms**, the name first and then what is done: `type TYPE`, `set VALUE...`, `add VALUE...`, `remove VALUE...`, `clear`, `show` and `delete`.
- **BREAKING: `handler NAME param PARAM FORM`** takes the place of `param add PARAM [TYPE]` and `param set PARAM VALUE...`: `handler greet param message type string`, `handler greet param message set Away`, `handler tp param trusted add "Jane Doe"`. `handler NAME param` alone lists the handler's parameters.
- **BREAKING: the command `global NAME FORM`** takes the place of `list NAME FORM`, and `global` alone lists the global variables. The `list` command is gone and is answered with an error naming `global`. A global can be any type, not a list only: `global greeting type string`.
- **BREAKING: a global is read as `$globals.NAME`**, wherever `$params.NAME` may stand. A bare word on the right of `in` is no list any more: `$ev.sender in trusted` becomes `$ev.sender in $params.trusted` or `$ev.sender in $globals.trusted`, and the old form is refused where it is written with an error naming both.
- **A variable that is a list or a set** stands on the right of `in` and `not in`, and wherever a list of values of an event stands: on the left of `in`, of `contains` and of `is empty`.
- **A parameter is changed while its handler is enabled**, as a list always was: every form works at any time, and only `delete`, and a `type` that would change the type, are refused for a variable an enabled handler reads. A parameter can be made on an enabled handler.
- **BREAKING: a variable has a type from the start.** It is made by `type` alone; `set` and `add` no longer make one, and `any` is no type of a variable. `enable` asks for a value of every variable the handler reads, and no longer of a parameter it does not read.
- **BREAKING: a variable's name** is 1 to 32 letters, digits and `_`. A list's name could have `-`, which a name read after `$globals.` cannot.
- **BREAKING: the auto-accept rules keep their entries in parameters of the rule's handler**, each a set: `accept-tp` reads `$ev.sender.person in $params.avatars`, and its exceptions are `$params.except_avatars`. The global lists `accept-...` and `except-...` are no longer made, and those names are free. `perms autoaccept`, `perms revoke`, `perms status` and the config's `[perms]` table read and answer as before. A rule's entries are deleted with its handler.
- **The docs use a parameter wherever one handler alone reads the list**, and a global only where several do.

Not in this change, and planned as the next: an action that writes a variable (`handler this param seen add $ev.sender`, `global seen add $ev.sender`), `this` and `parent` in place of a handler's name, and `$parent.params.NAME` in a dependent handler. Also not in this change: a field after a variable (`$params.spot.x`, `$params.boss.name`); a `Location` or a `time` as a variable's type; a count of a list; variables saved over a restart; a list or a set of positions.

## Capabilities

### New Capabilities

- `variables`: what a variable is, its types, `list<T>` and `set<T>`, the forms that make, change, show and delete one, how its values are written, the command `global`, and what is refused while an enabled handler reads a variable.

### Modified Capabilities

- `value-lists`: the `list` command and the lists it made are removed; what stays is the lists the bot keeps, `$friends`, `$groups` and `$nearby.avatars`.
- `event-handlers`: `param PARAM FORM`; `$globals.NAME`; a variable on the right of `in`, on the left of `contains` and of `is empty`; what `enable` asks of the variables a handler reads; which forms work on an enabled handler; and every scenario that named a list by a bare word.
- `permission-requests`: the entries and exceptions of a rule as sets among the parameters of the rule's handler.
- `im-autoreply`: the forms of `handler autoreply param message` that the short form stands for.
- `startup-script`: `global` among the setting commands in place of `list`.
- `bot-events`: one scenario that named a list by a bare word.

## Impact

- `russel-core`: `events.rs`: `Type::Set`, the names of `list<T>` and `set<T>` for every type an element may have, a written form for a `Vector`; `control.rs`: the forms of a variable, read once for `handler NAME param PARAM` and for `global NAME`, the request `Global` in place of `List`, and `list` answered with its error.
- `russel-handlers`: `scripted/lists.rs` becomes the variables, which a handler's parameters and the globals both are; `scripted.rs`: `$globals.NAME` as a value, a variable on the right of `in` in place of a list's name, what `enable` checks, the forms of `param` on an enabled handler; `scripted/rules.rs`: the auto-accept rules on parameters of their handlers; the tests in `scripted/tests/` and `bot_tests/` that use lists and parameters.
- `README.md`, `russelbot.example.toml`, `docs/events.md`, `docs/objects.md` and `docs/test-rig.md`: every `list` command, every `param add` and `param set`, and every list named by a bare word.
- **A startup script written for the lists stops the bot at its first `list` line, at its first `param add`, or at the first test with a bare list name**, each with an error that says the new form. The README gets the table of old and new.
- No config key changes. `[perms]` and `[autoreply]` load as they did.
