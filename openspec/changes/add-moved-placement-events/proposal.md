## Why

The bot fires a `moved` event for every command that moves the avatar and a `placement` event whenever what it holds the avatar to changes, and only a handler written in Rust is handed them. So a scripted handler cannot tell its operator that a collar teleported the avatar, that an auto-accepted offer took it away, or that the bot has stopped holding it in its place. `docs/events.md` held both events back for want of types: `Location`, `PlacementMode` and a type for the held sit state. `add-me-state` built `float`, which was the last thing those types needed.

## What Changes

- **The `moved` events are for the `handler` command**: `moved:tp`, `moved:sit`, `moved:stand` and the family `moved`. A handler reads `by`, a `SentBy`; `handler`, the name of the handler that gave the command, a `string` present only with `by` as `handler`; `sender`, the `uuid` of the object that sent a forced RLV command; `to`, a `Location`, of a `tp` command; and `object`, the `uuid` a sit is on.
- **The `placement` event is for the `handler` command**, with `mode`, a `PlacementMode`; `location`, a `Location`, absent while none is held; `sit`, a `HeldSit`; and `seat`, a `uuid`, present only while `sit` is `object`.
- **`Location` is a type a filter knows**: `region`, a `string`, and `x`, `y` and `z`, each a `float`. It is read through its fields, as a `Vector` is: not compared as a whole, no pause key, no argument of a command.
- **Two enums**: `PlacementMode` with `holding` and `manual`, and `HeldSit` with `object`, `ground`, `stand` and `unchanged`. Both can be the type of a list.
- **A handler is handed every `moved` event, whoever gave the command**: the operator, a forced RLV command, the bot itself, the handler that holds the placement (`$ev.handler` is `placement`), and a scripted handler's own action, each told apart by `by` and `handler`. This is as the `sent` events are handed on.
- **A `moved` event comes before the movement is done**: it is handed over when the command has been handed to the simulator. In a handler for `moved:tp` the teleport is under way, so `$me.state` is absent and an `im` or a `say` is refused until the avatar has arrived; an action that is to tell of the teleport sleeps first.
- **A handler for a `moved` event moves nothing**: `enable` refuses `tp`, `tplm`, `requesttp`, `sit`, `stand` and `home` in its action, since the movement would fire it, or another handler for `moved`, again.
- **A handler is handed every `placement` event raised while it is enabled**, whatever changed the mode or what is held, an action of a handler among it. The first of a run is raised before any handler of the startup script is enabled, so none is handed that one.
- **The name `Placement`** stays with the enum `docs/objects.md` has for where an object is. The held placement is no type: the `placement` event carries its parts as fields.

Nothing a handler does today changes: `handler x event moved:tp` and `handler x event placement` were refused before.

Not in this change: the `state` event for the `handler` command, which needs a rate limit of its own; a `Location` as an argument of `tp`, and a coordinate of `tp` as a value; a teleport to where an avatar or an object is; the object of a sit, the held seat and the sender of a forced command as an `Object`; `persist` in an action; an event for the bot finding the avatar out of its place.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `bot-events`: the `moved` and `placement` events among those the `handler` command accepts, the types of their fields, `Location`, and the enums `PlacementMode` and `HeldSit`.
- `event-handlers`: handlers for `moved` and for `placement`, a `moved` event of an action's own command handed on with `by` as `handler`, the movement commands refused to a handler for `moved`, and a `Location` read through its fields.

## Impact

- `crates/russel-core/src/events.rs`: `Type::Location`, `Type::PlacementMode` and `Type::HeldSit`; the five entries of the event table with their fields; the records of `Event::Moved` and `Event::Placement`.
- `crates/russel-handlers/src/scripted.rs`: the check of `enable` that refuses a movement command to a handler for `moved`. Nothing else: the scripted handlers are handed every event that has a record, and hold back the `teleport`, `region` and `sit` families only.
- `crates/russel-handlers/src/scripted/lists.rs`: the two enums as types of a list.
- `README.md` ("Event handlers": "Events", "The avatar and its session", "Movement in an action"), `docs/events.md`, `docs/objects.md`, `docs/test-rig.md`.
- `crates/russel-core/src/bot.rs` and `crates/russel-handlers/src/placement.rs` stay as they are: the events are fired and raised as before.
- The `state` event stays for handlers written in Rust, and `handler x event state` stays refused.
