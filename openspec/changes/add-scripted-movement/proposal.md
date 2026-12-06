## Why

A handler can answer, pay and press a dialog's button, and it hears where the avatar is and what it sits on, but it cannot move the avatar: an owner's "come to the club", a region that announces its restart, or a seat that asks to be sat on all end with a message to the operator. `docs/events.md` leaves "commands of an action that move the avatar" for a later change, with a rule that keeps such an action from firing itself. This is that change.

## What Changes

- **`tp`, `sit`, `stand` and `home` in an action.** `tp X Y [Z] [REGION...]` takes its coordinates written out and its region as written words or `string` values; `sit OBJECT` takes a UUID written out or a value that is an `Object`, and `sit ground` the word; `stand` and `home` take nothing. Each is carried out and answered as the operator's command of that name, held to RLV as what the bot does by itself.
- **An action waits for where the avatar ends up**: `tp` is answered when the avatar has arrived or the teleport has failed, `sit` when the simulator has confirmed or refused it, so the next command of the action runs after that.
- **A handler's movement puts the bot in manual mode**, as the operator's does, and `home` in an action puts it back in holding mode. `event-handlers` said that no command of an action changes the placement mode; that was already not so for `accept $ev` of a teleport offer.
- **Events of an action's movement are held back.** While a `tp` or a `sit` of an action, or its `accept` of a teleport offer, is being carried out, the `teleport`, `region` and `sit` events that fire are handed to no scripted handler; nor is the `sit:stood` of an avatar that such a command, or a `stand`, took off its seat. Handlers written in Rust are handed them all.
- **BREAKING for a scripted handler that waits for the arrival of an accepted teleport offer**: `add-session-events` handed `region:left` and `region:entered` to the scripted handlers for a teleport that `accept $ev` began. They are held back now. The accepting action itself goes on after the arrival and can say what such a handler said.
- **A handler can give a command that another handler answers.** `home` is answered by the handler that holds the placement, which is told that the command is a handler's.

Not in this change: a coordinate as a value, which needs `float`; a teleport to where an avatar or an object is, which needs `Location` and the state of others; `tplm`, `requesttp`, `sendtp`, `touch`, `persist`, and the attachment and animation commands in an action; `state`, `moved` and `placement` for the `handler` command; `perms autoaccept` as a short form.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `event-handlers`: `tp`, `sit`, `stand` and `home` join the commands an action may use, with how their arguments are read and what the action waits for; a movement of an action changes the placement mode; the events of an action's movement are held back from the scripted handlers.
- `bot-handlers`: a command a handler gives is offered to the handlers that answer commands, which are told that it is a handler's.

## Impact

- `crates/russel-handlers/src/scripted.rs`: the four commands of an action, their check at `enable`, the requests they build, and the events held back while one of them runs.
- `crates/russel-core/src/bot.rs`: a handler's command is offered to the handlers before the bot carries it out itself.
- `crates/russel-handlers/src/placement.rs`: `home` given by a handler, held to RLV and never the exempt command.
- `crates/russel-core/src/handler.rs`: nothing new is asked of the bot; the scripted handlers read the avatar's state through `View` as they can today.
- `README.md`, `docs/events.md`, `docs/test-rig.md`.
- A startup script with a handler for `region` or `teleport` events that relied on hearing the arrival of a teleport another handler accepted no longer hears it. No other script changes its meaning: the four commands were refused in an action before.
