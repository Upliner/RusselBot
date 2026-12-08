## Context

The bot keeps the state of its avatar as `events::AvatarState`: `region`, `position` and `raw` as `Option<Vector3>`, `sitting` as an `events::SitKind`, and `seat` as an `Option<events::Object>`. Two things read it:

- The `state` event (`events::StateChange`), which `Bot::look_at_state` fires for every change. `Event::record` gives no record for it, so no scripted handler is made for it.
- `View::state`, which a handler written in Rust asks. It answers with `Bot::present_state`: the state as it is now, and none while there is no session, before the avatar has entered a region, and while `Session::present` fails, which is during a teleport, one inside the region among them, and during a logout. `Bot::with_handlers` refreshes it before every call of a handler.

The scripted handlers know none of it. The table of types (`events::Type`) has no number with a fraction and no record for a position or a state. `$me` is `Word::Me(path)`, typed by `events::resolve(Type::Avatar, path)` and read from `Values::me`, the value `Handlers::fire` takes from `View::me` once for an event. `Handlers::fire` also takes two flags there, `friends_ready` and `groups_ready`; the first is `View::friend(..).is_some()`, which is true exactly while there is a session.

What the types of a filter can do is spread over a few functions of `events.rs`: `Type::name`, `fields`, `names`, `comparable`, `ordered`, `read` for a written word, `equal`, `order`, `key` with the enum `Key`, `Value::show` and `article`.

## Goals / Non-Goals

**Goals:**

- `$me.state` and `$me.online` in a test, a pause key and an action, read once for an event as `$me` is.
- `float`, `Vector`, `Sitting` and `AvatarState` in the table of types, in the form the `state`, `moved` and `placement` events will need them when they are opened to the `handler` command.
- No new question to the bot: `View` stays as it is.

**Non-Goals:**

- Any event for the `handler` command. `state` still gives no record.
- `Location`, `PlacementMode` and the held sit state.
- `state` and `online` of an avatar other than the bot's own, and the fields `placement` and `distance` of an `Object`.
- A `float` as an argument of a command, a coordinate of `tp` among them, and a `float` as text.
- A margin for comparing `float`s, and arithmetic.

## Decisions

### `float` is an `f32`

`Type::Float` and `Value::Float(f32)`. Every number with a fraction the bot has is an `f32`: a `Vector3` is three of them, and so will a distance be. A written `float` is read into an `f32` too, so a word and a number of the simulator that print the same compare as equal.

The written form is strict: digits, an optional `-` in front, and an optional `.` with digits after it. `read` checks the form itself and then parses, and refuses a number that does not fit an `f32`. `1e3`, `.5`, `5.`, `+1`, `inf` and `nan` are no `float`s. This is the form of `amount` and `channel`, digits and nothing else, with a fraction added. `Value::show` gives a `float` as Rust prints an `f32`: `25`, `100.5`.

Alternative: an `f64`. It would hold every `f32` and every `int` up to 2^53, and would let an `int` be compared with a `float` later. But a written `0.1` read as an `f64` is not the `f32` the simulator sends for `0.1`, so `==` against a written number would fail where it looks as if it should hold. Rejected.

### Equality, order and keys of a `float`

`Type::Float` is `comparable` and `ordered`. `equal` compares two `f32` with `==`, and `order` with `partial_cmp`. A number that is no number, which a simulator could send, equals nothing and has no place in the order: `equal` says no, so `!=` holds for it, and `order` says that it is not decided, so none of the four comparisons holds.

There is no margin. `docs/events.md` says the same of the `state` event: the comparison is exact. `$me.state.position.z == 25` is accepted and rarely holds; the README says so and shows `>` and `<`.

A `float` is a value of a pause key, since a pause key takes what `==` takes. `Key` derives `Eq` and `Hash`, so `Key::Float(u32)` holds the bits of the number, with `-0.0` kept as `0.0`. Alternative: refuse a `float` in a pause key. That is a rule of its own for one type, where the bits are four lines. Rejected.

`float` joins `Type::PARAMETERS`. It does not join `lists::TYPES`: `value-lists` names the types of a list one by one, `float` is not among them, and `in` over numbers that are compared exactly is of no use.

### Three more types

- `Type::Vector`, a record with the fields `x`, `y` and `z`, each a `Type::Float`. It is not `comparable`, has no written form and fits no argument. `Value::show` gives it as `X, Y, Z`.
- `Type::Sitting`, an enum whose names are those of `SitKind::name`: `object`, `ground` and `none`. It goes where the other enums are: `Type::names`, the arm of `read`, and `lists::TYPES`, since `value-lists` gives a list every enum of `bot-events`. `Type::DialogKind` is not in `lists::TYPES` though the same sentence covers it; it is added in the same task. The Rust enum keeps the name `SitKind`.
- `Type::AvatarState`, a record with `region` (`string`), `position` and `raw` (`Vector`, optional), `sitting` (`Sitting`) and `seat` (`Object`, optional). Not `comparable`, no written form, fits no argument.

`AvatarState::value` makes the record from the Rust value, as `Avatar::value` does. The seat goes through `Object::value`, so its `owner` is a lazy value that is ready with nothing and carries `Lookup::Owner` with the seat's UUID, or no lookup for a seat without one. Nothing more is needed for `$me.state.seat.owner` to be looked up: `Word::value_in` reads a path from `$me` with the outcomes of the event, as it reads `$me.display_name`.

`Type::comparable` lists what is not comparable, so `Vector` and `AvatarState` are added to that list; the checks of a test, of a pause key (`key_types`) and of an argument (`Handlers::fits`) then refuse them with the errors they have.

### `state` and `online` are fields of a path from `$me`, not of `Avatar`

`docs/objects.md` puts `state` and `online` in the table of `Avatar`. For any avatar but the bot's own they would be absent on every event until a later change fills them, and a test on an absent value does not hold without a word: `$ev.sender.online == true` would pass `enable` and never act. So the fields are not added to `AVATAR`.

Instead a path from `$me` is typed by a function of its own, `events::own(path)`: a first step `state` gives `resolve(Type::AvatarState, rest)`, a first step `online` gives `resolve(Type::Bool, rest)`, and anything else `resolve(Type::Avatar, path)` as today. `Word::ty` calls it for `Word::Me`. `$me` alone is still an `Avatar` and fits what takes one.

`step_type` gets one more line: where an `Avatar` is asked for `state` or `online`, the error says `an `Avatar` has no field `state`; of the avatars only `$me` has `state` and `online``.

Alternative: a type `Me` with the five fields. `$me` would then have to fit an argument that takes an `Avatar`, and `$ev.sender == $me` would compare two types. Rejected.

### Where the two values come from

`Values` gets `state: Value` and `online: bool` beside `me`. `Handlers::fire` fills them where it fills `me`:

- `state` from `View::state()`, through `AvatarState::value`, or `Value::Absent`.
- `online` from `View::friend(..).is_some()`. That is the flag `friends_ready` already holds, so the one field `online` serves both `$me.online` and `$friends.ready()`, and `friends_ready` goes.

`Word::value_in` reads `Word::Me(path)` by its first step: `state` reads `values.state` with the rest of the path, `online` gives `Value::Bool(values.online)`, and any other path reads `values.me` as today. The two are kept beside `me` and not as fields of its record because `me` is absent before the first login, and `$me.online` is `false` then, not absent.

So both are what was so when the event arrived, for a filter that waited, for a pause key and for an action that slept. This is how `$me` and `$groups.ready()` are read. An action that wants the state after its own `tp` cannot have it; it waits for an event, `teleport:arrived` or `region:entered`, in another handler.

Alternative: a new `View::online`. `bot-handlers` would say so and every `View` of the tests would implement it, for what `View::friend` already tells. Rejected.

### What `$me.state` is during a teleport

`View::state` is none while `Session::present` fails. So `$me.state` is absent in a `region:left` event, in any event that arrives during a teleport, one inside the region among them, and during a logout, while `$me.online` is `true`. This is the state a handler written in Rust is shown, and it is the time in which the avatar can say and do nothing: a handler that tests `$me.state.region` acts only where its action can be carried out. The spec says it with "on its way out of a region".

The stand-in world of the bot tests has no teleport under way (`present_state` gives `avatar_state` for it), so "On the way to another region" and "Online and without a state" are shown on the rig and, for the reading alone, with a `View` of a test that has a session and no state.

### Errors that list types

The error of an order test on a type without an order lists the types that have one: `float` joins it, and `channel`, which the list left out. The error for an unknown type of a parameter (`param add`) writes the types out one by one, and `float` joins them there too. The error of `list NAME type` reads `lists::TYPES` and needs nothing.

## Risks / Trade-offs

- [A handler tests `==` on a `float` and never acts] → The README says that a position is compared with `<` and `>`, and shows the test of a height. Nothing is refused: `!=` and `==` against a parameter of the handler's own are sound.
- [`$me.state` in an action after a `sleep` or a movement is stale] → It is the rule of `$me`, and the spec has a scenario for it. The README says that a value is read as the event arrived.
- [`$me.state.region` is compared letter for letter, while a grid takes a region's name without regard to case] → The name is the one the simulator gives, so a test written as `status` shows it holds. Text without regard to case is a later change.
- [A test on `$me.state.seat.owner` asks the simulator on every event while the avatar sits] → It is one lookup for an event, as for any object's owner, and `quick()` reads without asking.
- [`state` and `online` of another avatar are refused now and accepted later] → A handler that is refused today is accepted then; no handler changes what it does.

## Migration Plan

Nothing to migrate: every path and every type this change accepts was refused before. A handler in a startup script that was refused for `$me.online` or `$me.state` is now made and enabled.
