## Context

Two events are fired today that no scripted handler is handed:

- `Event::Moved(events::Moved)`, fired by `Bot::fire_moves` for each `commands::Move` the commands began: `kind` (`MoveKind::Tp`, `Sit`, `Stand`), `by` (`SentBy`), `handler: Option<String>`, `sender: Option<rlv::Who>`, `to: Option<surroundings::Location>` and `object: Option<Uuid>`.
- `Event::Placement(events::PlacementChange)`, raised by the handler that holds the placement (`placement::Keeper::announce`): `mode` (`PlacementMode`), `location: Option<Location>` and `sit` (`persist::SitState`: `Object(Uuid)`, `Ground`, `Stand`, `Unchanged`).

What keeps them from the scripted handlers is the table of events alone. `EVENTS` in `events.rs` has no entry for `moved`, its three names or `placement`, so `handler x event moved:tp` is refused, and `Event::record` gives no record for the two, so `Handlers::fire` returns at once. Everything else is in place: `Handlers::fire` hands an event to every handler whose name covers it, and `holds_back` keeps back the families `teleport`, `region`, `sit` and `attachment` only.

`add-me-state` built `float` and the records `Vector` and `AvatarState`. A `Location` is a `surroundings::Location`, a region's name and a `Vector3`.

The handler that holds the placement gives its commands under the name `placement` (`placement::NAME`), so a `moved` event of one of its steps has `by` as `handler` and `handler` as `placement`. A scripted handler's command carries that handler's name, `accept-tp` for an offer the rules accept.

## Goals / Non-Goals

**Goals:**

- `moved`, `moved:tp`, `moved:sit`, `moved:stand` and `placement` as events of the `handler` command, with every field typed.
- No change to when either event fires, to the handler that holds the placement, or to what a handler written in Rust is handed.
- No handler that fires itself without end.

**Non-Goals:**

- The `state` event for the `handler` command.
- A `Location`, or a `float`, as an argument of a command.
- An `Object` where the events carry a UUID: `object`, `seat` and `sender`.
- A type for the held placement as a whole.

## Decisions

### Three types

- `Type::Location`, a record with `region` (`string`) and `x`, `y`, `z` (`float`), as `docs/objects.md` has it: flat, not a `Vector` under a field. It is not `comparable`, has no written form and fits no argument; `Value::show` gives it as `Location` prints, `Region/X/Y/Z`. A free function of `events.rs` makes the record from a `surroundings::Location`, which is a type of another crate.
- `Type::PlacementMode`, an enum with the names of `PlacementMode::name`.
- `Type::HeldSit`, an enum with `object`, `ground`, `stand` and `unchanged`.

The two enums go where the others are: `Type::names`, the arm of `read`, and `lists::TYPES`, since `value-lists` gives a list every enum of `bot-events`.

### The held sit state is an enum and a UUID

`persist::SitState` is a UUID or one of three words, and the type rules have no form for that. The `placement` event carries it as two fields: `sit`, a `HeldSit`, and `seat`, a `uuid` that is present only while `sit` is `object`. This is the shape `AvatarState` has for the same thing, `sitting` and `seat`.

The enum is named `HeldSit` and not `SitState`, the name of the code: beside `Sitting`, which says how the avatar sits, a name that says "what is held" is harder to mix up. The Rust enum keeps its name.

Alternative: one field of the type `string`, holding the UUID as text or one of the words. A test could then compare it with anything, a misspelt word among it, and `enable` would say nothing. Rejected.

### Who keeps the name `Placement`

`docs/objects.md` left open whether `Placement` names the enum for where an object is (`hud`, `worn`, `worn_by`, `in_world`) or the record the code calls `persist::Placement`. This change needs no type for the record: the event carries its parts as fields, and nothing else hands the record to a handler. So the name stays with the enum of `Object.placement`, which a later change builds, and the documents call the record "the held placement", as they do now.

### UUIDs stay UUIDs

`object` of a `moved:sit`, `seat` of a `placement` and `sender` of a forced movement are `uuid` values, as `docs/events.md` has them and as `object` and `requested` of `sit:seated` are. An `Object` made from a UUID alone would have an empty `name`, which reads as a name the simulator gave. A test compares them with a UUID written out or with `$me.state.seat.uuid`. That `sit` and `touch` of an action take an `Object` and not a `uuid` is left as it is.

`sender` is absent for `rlv::Who::Operator`, the operator's own `rlv cmd`, and for every `by` but `rlv`.

### The table of events and the records

Five entries join `EVENTS`, which grows from 62 to 67:

| Event | Fields beside `type` and `time` |
|---|---|
| `moved:tp` | `by`, `handler?`, `sender?`, `to?` |
| `moved:sit` | `by`, `handler?`, `sender?`, `object?` |
| `moved:stand` | `by`, `handler?`, `sender?` |
| `moved` | `by`, `handler?`, `sender?`, `to?`, `object?` |
| `placement` | `mode`, `location?`, `sit`, `seat?` |

`Event::record` gets an arm for each of the two events, and its last arm is left with `Event::State` alone. The error of `handler x event` lists the names from `EVENTS` and needs nothing.

### A `moved` event of an action's own command is handed on

"What an action causes" hands no handler the events an action brings about, but for those that say whose they are: a `sent` event, the `money` event of a `pay` and the `dialog_closed` event of an answer, each with `by` as `handler`. A `moved` event says the same with `by` and names the handler besides, so it joins them.

The alternative, holding the `moved` event of an action's command back as the `teleport`, `region` and `sit` events are held back, would hide the movements an operator most wants to hear of: an offer that `perms autoaccept` accepted is accepted by the scripted handler `accept-tp`, so its `moved:tp` is an action's own.

Nothing is built for this: `holds_back` knows the families it holds, and `moved` is not among them.

### The event comes while the movement is under way

`Bot::fire_moves` fires a `moved` event as soon as the command has been handed to the simulator. For `tp`, `tplm` and an accepted offer the session has a teleport under way from then on, and `Session::present` fails until the avatar has arrived: `View::state` is none, so `$me.state` is absent in the event, and `im`, `say` and every other command that needs the avatar in a region is refused with `the avatar is not connected to a region`. An `im` whose recipient is written as a name looks the name up first and may be sent after the arrival, so whether it is refused depends on the grid; the spec promises neither. A `requesttp` has nothing under way, and neither have `moved:sit` and `moved:stand`.

This is left as it is. An action that is to tell of a teleport starts with `sleep`, and the spec has that as a scenario. Handing the event over later, when the teleport has ended, would make it another event: `teleport:arrived`, `region:entered` and `teleport:failed` are there for that, and the handler that holds the placement needs `moved` at once.

The same holds for the `placement` event that an operator's `tp` brings about, which is raised in the same pass. The stand-in world of the bot tests has no teleport under way, so the three scenarios of "A movement that is under way" are shown on the rig, and the reading alone with a `View` that has a session and no state.

### A handler for `moved` moves nothing

A handler for `moved:tp` with the action `tp` would fire itself. `enable` refuses it, as it refuses `im` to a handler for `sent`: a handler whose event `moved` covers is refused `tp`, `tplm`, `requesttp`, `sit`, `stand` and `home`, with `a handler for `moved` does not move the avatar: its movement would fire it, or another handler for `moved`, again`. The check stands beside the three that are there, in the loop over the action in `Handlers::check`.

`home` is among them though it moves nothing itself: it has the handler that holds the placement give its steps, each a `moved` event with `handler` as `placement`, and a second `home` while a step is under way is a race. A handler that is to bring the avatar back is made for `placement`, `teleport:arrived` or `region:entered`.

A filter does not lift the refusal, as none lifts it for `sent`: `$ev.by == operator` would be sound today and wrong the day another handler for `moved` is added.

### A handler for `placement` may move the avatar

A `placement` event fires only when the mode or what is held is not what the last one said. So a handler for it with `home` in its action ends by itself: the bot holds again, the next event has `mode` as `holding`, and a second `home` changes nothing. Two handlers that undo each other, one with `home` and one with `stand`, go round until the rate limit disables one of them, which is what the rate limit is for. Nothing is refused.

### The first `placement` of a run

`Keeper::announce` queues the first event when the handlers are first asked for their next step. That is at the end of the first command of the startup script's head, or before the first login where the script has no head. A scripted handler needs three commands to be enabled, so none is enabled by then. The spec says so, and the README says that a handler learns what is held at the start from `placed` or `session:login`, with `$me.state`.

## Risks / Trade-offs

- [A handler for `moved:tp` sends a message and the operator log says the avatar is not connected] → The README says that the event comes before the movement is done and shows the action with `sleep` in front; `moved:sit` and `moved:stand` have no such gap.
- [The steps of the handler that holds the placement fire a `moved` event each, a failing sit again every 10, 20 and 40 seconds] → They are few, and `$ev.handler` tells them apart. The README shows the expression that leaves them out, `$ev.handler is null or $ev.handler != placement`, since `!=` alone does not hold for a movement that has no handler.
- [A scripted handler named `placement` gives movements that read as the bot's own] → Nothing forbids the name today. The README says that `placement` is the name the bot's own steps carry; refusing the name is left for the change that needs it.
- [`$ev.to.region` and `$ev.location.region` are the name as the command or the config wrote it, and `$me.state.region` the name the simulator gives] → They can differ in letter case. The README says so beside "Held in another region"; text without regard to case is a later change.
- [A handler for `placement` and one for `moved` both act on one `tp` of the operator] → That is two events, and each handler is handed its own.

## Migration Plan

Nothing to migrate: the five names were refused before. A startup script that failed on `handler x event moved:tp` is now carried out.
