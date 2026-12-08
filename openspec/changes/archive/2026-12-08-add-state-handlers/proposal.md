# Proposal

## Why

`state` is the last event of the tables that only a handler written in Rust is handed: `handler x event state` is refused. The types a filter on it reads, `AvatarState`, `Vector`, `Sitting` and `float`, are built since `add-me-state`. What kept the event closed is that it fires on every change of position, several times a second while the avatar falls or its seat carries it, so a handler made for it would reach its rate limit of 50 in a minute at once. An operator who wants to act when the avatar comes to sit on the ground, is unseated or drops below a height has no event for it: a ground sit fires no `sit` event, and a position fires nothing else.

## What Changes

- **`state` is an event of the `handler` command.** `handler NAME event state` makes a handler for it. The event carries `state`, the avatar's state as it is, and `old`, the state as it was; each is an `AvatarState` or null. A filter reads them through their fields, as it reads `$me.state`: `$ev.state.sitting == ground`, `$ev.state.position.z < 20`, `$ev.state.region != $ev.old.region`, `$ev.old is null`.
- **A handler for `state` has a pace.** It is handed at most one `state` event within its pace, `1s` unless set. `handler NAME rate pace DURATION` sets it, also while the handler is enabled; `0` hands over every event. The command is refused for a handler that is for another event, and `handler NAME show` gives the pace of a handler for `state`.
- **Changes in between fold into one.** A change that comes within the pace is not lost: when the pace has passed, the handler is handed one event with the state as it then is. Its `old` is the state the handler was last handed, so a test of `$ev.old` against `$ev.state` sees every change that lasted. Where the state is back to what the handler was last handed, nothing is handed over.
- **One `state` event at a time.** While an event the handler was handed waits for its filter, waits its turn or is carried out, the handler is handed no other. It gets the state as it is once it is free. `state` firings therefore never pile up behind a slow action.
- **Whatever changed the state.** A handler for `state` is handed the changes its own action brought about, and may move the avatar: `sit`, `stand`, `tp` and `home` are accepted in its action. Such a handler ends by its filter; one that does not is disabled by its rate limit, which counts as it does for every handler.
- **A handler written in Rust is handed every `state` event**, as before. The bot looks at the state as it did, and nothing of `russel-protocol` changes.

Not in this change: a threshold in metres, a distance between two positions and a margin for comparing two `float`s, which need arithmetic the language does not have; `state` of another avatar; a pace for any other event, none of which says what is rather than what happened; a pace shorter than a second; an event for the bot finding the avatar out of its place; and `session:logout`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `bot-events`: "Event names" names `state` among the events the `handler` command accepts.
- `event-handlers`: handlers for `state` and what they read; the pace of a handler for `state`, how changes fold, what `old` is and when a handler is handed nothing; the command `rate pace`; "Changing a handler" and "Showing handlers" name the pace; "What an action causes" says that a handler for `state` is handed the changes an action brought about.

## Impact

- `russel-core`: `events.rs` (the entry `state` in the table of events with its two fields, and the record of `Event::State`); `control.rs` (the form `rate pace` of `handler`).
- `russel-handlers`: `scripted.rs` (the pace of a handler, the state it was last handed and the one it is owed, handing a `state` event over, the deadline of a pace, `rate pace`, `show`); tests in `scripted/tests/state.rs` and `bot_tests/state.rs`.
- `Bot`, `View`, `bot-handlers` and `russel-protocol` are not changed: the scripted handlers pace what the bot hands them.
- `README.md`, `docs/events.md`, `docs/objects.md` and `docs/test-rig.md`.
- No config key, no new dependency, and no change to a handler that exists: no handler could be made for `state` before.
