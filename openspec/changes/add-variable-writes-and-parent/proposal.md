# Proposal

## Why

A handler reads variables and cannot write one. So it cannot remember anything: whom it has greeted, what was last said to it, where the avatar stood before it went somewhere. A set that only the operator fills is a rule; a set the handler fills itself is a memory, and `replace-lists-with-variables` made the variables for it and left the writing to this change.

A handler also has no way to speak of itself or of the handler it depends on. An action that starts its own pause has to spell its own name, a dependent handler has to spell its parent's, and a dependent handler cannot read what its parent was given, so a text or a set that both need is written twice or made global.

## What Changes

- **An action writes variables.** Four forms of the two commands become commands of an action: `handler TARGET param PARAM set VALUE...`, `add VALUE...`, `remove VALUE...` and `clear`, on a handler of the action's own family, and the same after `global NAME`. They do what the operator's command does. `type`, `delete` and `show` stay the operator's.
- **A value written by an action is a word or a `$` value.** `handler this param seen add $ev.sender` puts the sender into a set of avatars; `global last set $ev.text` keeps a text. `enable` checks that the variable exists and that every value fits its type, as it checks every other command of an action.
- **An avatar, an object, a group or an experience taken from an event is kept by its UUID**, as one written as that UUID is, so the operator's `remove` and a test with `in` find it.
- **A `$` value that is itself a list** adds, removes or sets every value it holds: `global asked add $ev.permissions`.
- **`this` and `parent` in an action's `handler` command.** `handler this pause reset` is the handler's own pause, and `handler parent param message set ...` a parameter of the handler it depends on. They are kept as written and shown as written. Outside an action they name nothing.
- **BREAKING: a handler cannot be named `this` or `parent`.**
- **`$parent.params.NAME`** in a dependent handler reads a parameter of the handler it depends on, wherever `$params.NAME` may stand: as a value, on the right of `in`, on the left of `contains` and `is empty`. `enable` checks it as it checks the handler's own.
- **A parameter that a dependent handler reads, and a variable that an enabled handler writes, are in use**: `delete` and a change of type are refused for them as for a variable an enabled handler reads.
- **The pause helper writes `parent`.** `handler A pause on EVENT KEY...` makes `A:pause` with the action `handler parent pause start KEY...`. What it does is unchanged, and so is `autoreply`, which uses it.
- **A write says nothing by itself in the operator log.** The line of the action stands for it; a write that is refused has the line every refused command has.

Not in this change: `$this.params.NAME`, which `$params.NAME` already is; a handler reading the parameters of a handler other than its parent; `type` and `delete` in an action; a `Location` or a `time` kept in a variable; arithmetic, so a counter; a count of a list; variables saved over a restart; an event that fires when a variable changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `event-handlers`: the forms of `handler ... param` and of `global` an action may use; `this` and `parent` in an action; `$parent.params.NAME` as a value and as a list; what `enable` asks of the variables an action writes; the action the pause helper makes; the names a handler cannot have.
- `variables`: whose a parameter is, now that a dependent handler reads it and an action writes it; what counts as a variable in use.

## Impact

- `russel-handlers`: `scripted.rs`: the target of an action's `handler` command as `this`, `parent` or a name; the commands of an action that write a variable, read when the action is set, checked by `enable`, carried out by a firing; `$parent.params.NAME` as a third place a variable is read from; what `enable` and the forms `delete` and `type` ask of a family; the action `pause on` makes. `scripted/vars.rs`: a form carried out with values that are already read, beside the one that reads words. Tests in `scripted/tests/` and `bot_tests/`.
- `russel-core`: `control.rs`: `this` and `parent` refused as a handler's name where the `handler` command is read.
- `README.md`, `russelbot.example.toml`, `docs/events.md`, `docs/objects.md` and `docs/test-rig.md`.
- A handler named `this` or `parent` in a startup script stops the bot at the line that makes it. A script that reads `handler greet:pause show` finds `parent` where the name was; a handler written with the name spelled out works as before.
- No config key. No new dependency.
