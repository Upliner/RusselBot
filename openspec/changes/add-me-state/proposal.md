## Why

A handler cannot ask where the avatar is or how it sits. The bot keeps that as an `AvatarState` and shows it to a handler written in Rust, but no filter reads it: `$me.state` and `$me.online` are refused by `enable`, and the types the state is made of, `float` and `Vector` among them, are no types a filter knows. So a handler that is to answer only at home, only while the avatar stands, or only above a height cannot be written. `docs/events.md` lists these types first among what waits, and the `state`, `moved` and `placement` events for the `handler` command need them too.

## What Changes

- **`float` is a scalar type**: a number of 32 bits that may have a fraction, written in digits with `-` in front of a negative one and a `.` before its fraction. It has equality and an order, so `==`, `!=`, `<`, `<=`, `>` and `>=` take it, compared exactly as the numbers are. A word on the right is read as a `float`; an `int` value against a `float` is refused, as any two types are.
- **`float` is a type of a handler parameter**, so that a height or a distance a filter compares with can be set with `param set`.
- **`Vector`, `Sitting` and `AvatarState` are types a filter knows**: a `Vector` with `x`, `y` and `z`, each a `float`; the enum `Sitting` with `object`, `ground` and `none`; and `AvatarState` with `region`, `position`, `raw`, `sitting` and `seat`, as the `state` event carries it for a handler written in Rust.
- **`$me.state`** is the state of the bot's own avatar: where it is and how it sits. It is absent where the avatar has no state, and during a teleport and a logout. A test, a pause key and an action read it as it was when the event arrived, as they read `$me`.
- **`$me.online`** is a `bool`: true while there is a session, false while there is none, and never absent, not before the first login either.
- **`$me.state.seat` is an `Object` as any other**: it fits `touch` and `sit` of an action, and its `owner` is lazy and looked up by the seat's UUID.
- **A state and a position are read through their fields**: neither is compared as a whole, stands in a pause key or fits an argument of a command; `is null` and `is not null` test either. A `float` fits no argument of a command yet.
- **`state` and `online` are read of `$me` only**: of another avatar, such as `$ev.sender.state`, they are refused by `enable`.

Nothing a handler does today changes: every path this change accepts was refused before.

Not in this change: the `state`, `moved` and `placement` events for the `handler` command, the first of which needs a rate limit of its own; `Location`, `PlacementMode` and the held sit state as types; `state` and `online` of another avatar; `placement` and `distance` of an `Object`; a coordinate of `tp` as a value, and a `float` in any other argument; a `float` as text in a message, which needs a cast; a list of `float`s; a margin for comparing two `float`s; arithmetic, and with it a distance between two positions; the name of a region compared without regard to case.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `bot-events`: `float` among the scalar types and among the types with an order, the enum `Sitting`, and the avatar's state with its positions as `Vector`s.
- `event-handlers`: `$me.state` and `$me.online`, the seat as an `Object`, a `float` in a test and as the type of a parameter, what a state, a position and a `float` may stand in, and `state` and `online` of another avatar refused.

## Impact

- `crates/russel-core/src/events.rs`: `Type::Float`, `Type::Vector`, `Type::Sitting` and `Type::AvatarState` with their fields and names; `Value::Float` with its written form, its equality, its order and its key; the state as a value; and the type of a path from `$me`.
- `crates/russel-handlers/src/scripted.rs`: `$me.state` and `$me.online` read from what `Handlers::fire` takes from the `View` for an event, and the errors of the checks that list the types with an order.
- `crates/russel-handlers/src/scripted/lists.rs`: `Sitting` as a type of a list, which `value-lists` gives every enum of `bot-events`. `DialogKind` is missing from that table today though the same sentence covers it, and is added with it.
- `README.md` ("Values", "Comparisons", "The bot's own avatar", the types of a parameter and of a list), `docs/objects.md`, `docs/events.md`, `docs/test-rig.md`.
- `crates/russel-core/src/handler.rs` and `bot.rs` stay as they are: `View::state` already gives the state a handler is shown, and `View::friend` already tells whether there is a session.
- The `state` event stays for handlers written in Rust, and `handler x event state` stays refused.
