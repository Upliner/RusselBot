## Why

An event fires at once and does not wait for what the grid has yet to say: an avatar's display name, the name of a payer or of a group, who owns an object. A handler finds such a field absent, and a firing that reads it is given up, though the bot would have the value seconds later. `docs/objects.md` put a `lazy` type off until something could wait for it. Since `add-async-runtime` a firing is a task that can wait, and `docs/objects.md` now has the type, its four methods and the fields it is for.

## What Changes

- **The type `lazy<T>`**: a `T` that the bot has as the event fires, or can ask the grid for, or cannot get. The fields marked in `docs/objects.md` become lazy: `name` and `display_name` of an `Avatar`, `name` of a `Group` and of an `Experience`, `owner` of an `Object`, and `name` and `person` of a `Sender`. `person` is a `lazy<Avatar?>`: ready with null for a `System` and for an object a group owns.
- **Four methods**, written with `()` after the field: `quick()`, the value when the bot has it already and null otherwise, which never waits; `get()`, which looks the value up first and gives null when the lookup fails; `must()`, which does the same and ends the firing where it cannot give the value; and `ready()`, a `bool` that is true where the bot has the value without asking, which for `person` may be null. A lookup that failed or ran out of time leaves `ready()` false.
- **A lazy field read without a method is read with `get()`**, in a filter test, a pause key and a command of an action alike, and where a path goes on through it: `$ev.sender.owner.name` asks for the owner and then for the owner's name.
- **A filter waits for its lookups.** A handler's events are filtered in the order they arrived, each waiting for the lookups its tests need; a test whose outcome no longer matters is not read and makes no lookup.
- **A lookup is answered within 5 seconds or has failed.** A failed lookup of `get()` is a line in the operator log, and the value reads as null. `must()` gives the firing up, or in a filter turns the event away, with a line.
- **An avatar is compared by name with its name looked up.** A test against an avatar written by name, or against a list that holds one by name, waits for the name where it could not be decided before. What a `request` waited for and did not get counts as a lookup that failed, and is not looked up again.
- **A handler written in Rust can have the bot look a value up**, and is handed a lazy field as what it is ready with, as today.
- **BREAKING for a handler that reads a lazy field and relies on it being absent**: `$ev.sender.display_name` waits for the name where it read as absent, so a test on it holds for avatars it did not hold for, an action that was given up now sends, and the handler's later events wait behind the lookup. Writing `.quick()` after the field keeps what it did.

Not in this change: `state` of another avatar and `placement` and `distance` of an object as lazy fields; the lists the bot keeps, which read as unknown until the grid has listed them; a lazy parameter; casts; a longer or a configured time limit.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `bot-events`: the lazy fields and what each is ready with as an event fires; the lookup behind each, its time limit and what counts as failed.
- `event-handlers`: the four methods and where they are written; a lazy field read without one; a filter that waits; what a failed lookup does; an avatar compared by name.
- `bot-handlers`: a handler can have the bot look a value up and ask what came of it; a lazy field as a handler written in Rust gets it.
- `value-lists`: a filter reads a list when its test is read, which may be after the event arrived.

## Impact

- `crates/russel-core/src/events.rs`: `lazy<T>` among the types, a lazy value with what it is ready with and what would be looked up, and the fields that become lazy.
- `crates/russel-core/src/handler.rs`, `bot.rs`: a lookup a handler asks for and what a handler is told of it; the bot's lookups of names, a group's profile, an experience's name and an object's owner answering it, each within the time limit.
- `crates/russel-handlers/src/scripted.rs`: a method at the end of a field, the check at `enable`, a value read by a task that can wait, the filter read by the handler's task in the order of its events, and the lines of a failed lookup.
- `README.md` ("Event handlers", "Upgrading"), `docs/events.md`, `docs/objects.md` (the marks `T? -> lazy<T>` become `lazy<T>`), `docs/test-rig.md`.
- The short forms are untouched: `autoreply` reads no lazy field, and the handlers of `perms autoaccept` read `$ev.sender.person` of a `request` event, which waits for the owner before it fires and is ready, and compare it by name with no lookup, since what the request did not get counts as a failed lookup.
