# Proposal

## Why

An action's `tp` takes its coordinates written out, and a `$` value only as the region's name. The events that tell where a place is carry it as values: `placement` has the held `Location`, a `state` event has the `Vector` where the avatar was and the region it was in, and a parameter can be a `float`. None of them can be handed to `tp`, so a handler cannot take the avatar back to where it was, or to the place the bot holds, without the operator writing the numbers into the action. `docs/events.md` left this waiting until a `float` and a `Location` fit an argument; with `state` built for the `handler` command it is the one thing a handler for it lacks.

## What Changes

- **A `Location` as the whole place.** `tp LOCATION`, with one `$` value of the type `Location`, teleports the avatar to that region and position: `tp $ev.location` in a handler for `placement`.
- **A `Vector` as the position.** `tp POSITION [REGION...]`, with a `$` value of the type `Vector` in the place of X, Y and Z, teleports to that position, in the region the words after it name or, without them, in the region the avatar is in: `tp $ev.old.position $ev.old.region` in a handler for `state`.
- **A `float` as a coordinate.** In `tp X Y [Z] [REGION...]` each of X, Y and Z is written out or a `$` value of the type `float`: `tp $params.x $params.y 25 Home`. The third argument is the height when it is a number written out or a `float` value, and starts the region's name when it is anything else, a `string` value among it, as today.
- **The type picks the form, and `enable` checks it.** What an argument is depends on the types of the values, which are known when the handler is enabled. `enable` refuses a `tp` whose values make none of the three forms, with an error that names the value, its type and what is asked for there. What is written out is still checked when the action is set, where the form is known by then.
- **A `tp` waits for a teleport under way.** A firing that comes to a `tp` while a teleport is under way, the operator's among them, hands it to the bot once that teleport has arrived or failed. Without it a handler for `placement` that teleports, which fires as the operator's teleport begins, is refused as not connected to a region.
- **Nothing else changes about the teleport.** The command is carried out and answered as the `tp` command is: coordinates the command refuses, a negative one among them, fail the action with the command's error. An absent value gives the firing up, as everywhere. A handler for `moved` still moves nothing.
- **Elsewhere the three types stay as they are.** A `Location`, a `Vector` and a `float` fit no other argument of any command, and none of them is text in a message.

Not in this change: a `Location` written out, as a parameter's value or a list's type; an `AvatarState` as a place; an `int` in the place of a coordinate, which waits with the casts; arithmetic on a coordinate; a teleport to where another avatar or an object is; `persist` in an action; and a `Location` or a coordinate for the operator's own `tp`, which is written by hand.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `event-handlers`: "The place of an action's teleport" gets the three forms and says when each is checked; "What a state, a position and a float stand in" lets a `Location`, a `Vector` and a `float` stand in the place of a `tp` and nowhere else.

## Impact

- `russel-handlers`: `scripted.rs` (`Command::Tp` keeps its words as written, `read_tp`, the check of a `tp` in `Handlers::check`, and the making of the command's arguments in a firing); tests in `scripted/tests/movement.rs` and `bot_tests/movement.rs`.
- `russel-core`: `View::teleporting`, whether a teleport is under way, from the bot's slot for one. `Request::Tp` takes the words it took, and `commands::parse_tp` reads them.
- `README.md`, `docs/events.md`, `docs/objects.md` and `docs/test-rig.md`.
- An action that is accepted today is read as it was. `handler club action tp $params.x 128`, refused today when the action is set, is now accepted there and judged by `enable`.
