# Proposal

## Why

`add-pluggable-handlers` gave the bot a way for Rust code to be handed events and act on them, and only the scripted handlers use it. The placement the bot holds, which is what the program is for, is still wired into the main loop: the reconciler, the `persist` command, the following of forced RLV movements and the config's `persist` setting reach into the bot in a dozen places and call the session directly. Making it a handler puts every placement decision in one place, and is the test of the interface while it has one client and is cheap to change.

## What Changes

- The placement becomes a handler in `russel-handlers`. It holds the placement, answers `persist` and `home`, brings the avatar back with `tp`, `sit` and `stand` commands it gives the bot, keeps the backoffs between its attempts, applies the config's `persist` setting once the avatar is in place, and follows forced RLV movements.
- `russel-core` keeps logging in: the login, its backoff and giving up stay where they are. It learns the placement mode and the held placement from the handler.
- The handler interface gains what the placement needs: a moment to be asked again, answers about the avatar and about what RLV would hold back, a way to give a command that RLV restrictions do not hold, and a way to raise events.
- New events:
  - `moved:tp`, `moved:sit` and `moved:stand`, when a command that moves the avatar has been handed to the simulator connection, saying whose command it was. For handlers written in Rust.
  - `teleport:arrived` and `teleport:failed`, how a teleport ended, which the handler needs for a forced teleport it did not give itself. For handlers written in Rust.
  - `placement`, when the placement mode or the held placement changes. For handlers written in Rust.
  - `placed`, when the bot finds the avatar where it holds it. The `handler` command accepts it: it is the first event of this work that a scripted handler can be made for.
- `last_cmd` of `persist` keeps its meaning. The handler remembers it from `moved` events; `Commands` no longer keeps it.
- **BREAKING**: with `[persist] rlv = "follow"`, a forced `@sit` is carried out as the forced sit it is, and the bot holds the seat from the moment that sit is handed to the simulator. Until now the bot held the seat first and sat the avatar with a step of its own in place of the forced sit. A followed forced sit on an object the bot knows to be in another region is now tried and fails at the simulator, where it was refused before it was tried; the placement stays what it was in both cases.
- The operator log lines of a teleport, a sit or a stand the bot does by itself are the lines of the handler's commands, and say so.
- `docs/events.md` and `docs/objects.md` say what of this is built; the README shows `placed`.

Not in this change: auto-accept as a handler and the `request` events, which is the change after this one.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `bot-handlers`: when a handler is asked again without an event, what a handler can ask the bot, a command RLV restrictions do not hold, and events a handler raises.
- `bot-events`: the events `moved:tp`, `moved:sit`, `moved:stand`, `placement` and `placed`, which of them the `handler` command accepts, and that `by` now also says `rlv` and `bot`.
- `rlv-commands`: how a followed forced `@sit` is carried out and when its result becomes the held placement.

## Impact

- `crates/russel-handlers`: a new module for the placement, with the book of placements, the decisions for teleport and sit, the following of forced movements and the config's setting, and the tests that drive them through a bot.
- `crates/russel-core`: `bot.rs` loses the placement (some ten fields, `persist`, `hold_seat`, `after_forced`, `apply_startup`, `reconcile`'s teleport and sit, `held_back`, `owed_stand`) and its tests; `reconciler.rs` keeps the login only; `persist.rs` keeps the types the config and `status` use; `handler.rs` and `events.rs` grow as above; `commands.rs` fires `moved` where it sets `went_manual` today and drops `went_manual`, `last_tp` and `last_sit`; `rlv.rs` loses `Follow`.
- `crates/russel-web`, `crates/russel-xmpp`: nothing but tests that rely on the bot holding a placement, which get the handlers they already build their bots with.
- `README.md`, `docs/events.md`, `docs/objects.md`, `docs/test-rig.md`.
- No config key and no control command changes. The answers of `persist`, `home` and `status` stay as they are.
