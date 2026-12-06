## Why

A handler hears what others say to the avatar, ask of it and pay it, and nothing of what happens to the avatar itself: that it has logged in, arrived in a region, sat down, lost an attachment, that a friend came online, or that the simulator announced a restart. `docs/events.md` lists these under "The avatar and its session"; the bot knows every one of them today and hands none to a handler. With "Messages", "Requests" and "Money" built, they are the last events of the plan that need no new type.

## What Changes

- **`session:login` and `session:lost`**, with the family `session`. The first fires when the avatar is in a region for the first time after a login and carries `region`; the second when a session ends that the bot did not end itself, and carries `reason`.
- **`region:entered` and `region:left`**, with the family `region`: each arrival in a region, with `region`, and each leaving of one for another.
- **`teleport:arrived` and `teleport:failed` for the `handler` command.** They fire already, for handlers written in Rust; `teleport:failed` carries `reason`.
- **`sit:seated`, `sit:stood` and `sit:failed`**, with the family `sit`: `object` and `requested` on the first, `reason` on the last. `sit:stood` fires only for an avatar that was seated on an object.
- **`attachment:attached` and `attachment:detached`**, with the family `attachment`, each with `item` and `point`. The bot remembers what the avatar wears from region to region, so an arrival in another region fires none for what stayed on.
- **`friend:begun`, `friend:ended`, `friend:online` and `friend:offline`**, with the family `friend`, each with `avatar`. The last two fire when a notice of the simulator changes whether a friend counts as online, the notices after a login among them.
- **`alert`**, with `text`: every text the simulator sends for the avatar's user to read.
- **They fire whatever caused them**, as `state` does: the simulator, another avatar, the operator, RLV, a handler or the bot itself. None carries `by`.

Not in this change: `session:logout`, since the bot exits when a logout is confirmed and nothing could carry an action out; `state`, `moved` and `placement` for the `handler` command, which need `float`, `Location` and a rate limit of their own; an attachment as an `Item` with its name; the seat as an `Object`; a `friend:begun` for an offer the bot accepts, which was a `request:friend` event; commands of an action that move the avatar; `perms autoaccept` as a short form.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `bot-events`: the events of the families `session`, `region`, `sit`, `attachment` and `friend`, and `alert`, join the event names, with when each fires and what it carries; the `handler` command accepts them and `teleport`.
- `event-handlers`: these events fire for what a command of an action causes, as `state` does.

## Impact

- `crates/russel-core/src/events.rs`: the events with their names, records and rows of `EVENTS`, the rows of `teleport` among them.
- `crates/russel-core/src/bot.rs`: fires them where it applies the session's events; what it keeps to tell a login from another arrival, a seated avatar from a standing one, and a new attachment from one it is shown again.
- `crates/russel-protocol/src/friends.rs`, `crates/russel-protocol/src/session.rs`: the session says which friends a notice made online or offline; it keeps that to itself today.
- `crates/russel-handlers/src/scripted.rs`: nothing but tests; the events are read through the table of `events.rs`.
- `README.md`, `docs/events.md`, `docs/objects.md`, `docs/test-rig.md`.
- No startup script that works today changes its meaning: every one of these names was refused by `handler NAME event` before.
