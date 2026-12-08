## Why

A handler can ask whether a sender is a friend (`$friends`) or whether a group is one of the avatar's (`$groups`), and cannot ask whether the sender is here: in the region with the avatar. That is the test for "answer only those who stand around", "accept a teleport request only from someone who is not here already" and "tell whoever messages from elsewhere where the avatar is". The bot has the answer, since `scan avatars` prints it, and `docs/objects.md` decided the value for it, `$nearby.avatars`, as a list the bot keeps and a lazy one from the start.

## What Changes

- **`$nearby.avatars` is a third list the bot keeps**, of the type `Avatar`: every other avatar in the region the avatar is in, as the simulator last told, the ones its list of the region names and the ones it has described. It stands on the right of `in` and `not in`, alone or with `quick()`, `get()` or `must()`, as `$friends` and `$groups` do, and its elements are compared by UUID and read when the test is read. The bot's own avatar is not in it.
- **It is ready** while the avatar is in a region and not on its way out of it, the simulator has listed the region's avatars since the avatar entered it, and RLV hides none of it. `$nearby.avatars.ready()` is a `bool` that says so as the event arrived.
- **Written without a method it waits**, as every kept list does: after a login or an arrival the filter waits for the simulator's first list, up to the 5 seconds every lookup has. Nothing is asked of the simulator. What the lookup found is of that region: after the next arrival the list is waited for again.
- **RLV hides the whole list**, not a part of it: while `shownearby` is in force, and while `shownames`, `shownames_sec` or `shownametags` hides any avatar the list would hold. The list is then unknown, its lookup fails at once with a line that names the restriction, and neither `in` nor `not in` holds. `rlv mode override` exempts nothing of it, as it exempts nothing a handler does.
- **`$nearby` has this one field**: `$nearby` alone, `$nearby.objects` and a field after `avatars` are errors when the test is added. Like the other kept lists it is no value: `is null` does not ask it and no command takes it.
- **A handler written in Rust** can ask whether an avatar is in the region, told yes, no or that the bot does not know, and can have the bot look the list up.

Not in this change: `state` and `online` of an avatar other than `$me`, of an element of the list among them; the distance to an avatar and a list of those within some distance; `$nearby.objects`; the list as a value, in a command or with `contains`; an event for an avatar that arrives in the region or leaves it; the name of a speaker that `shownames` hides in a `chat` event.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `value-lists`: the third list the bot keeps, what it holds, when it is known and the lookup behind it.
- `event-handlers`: `$nearby.avatars` on the right of `in` and `not in` with the methods of a kept list, `$nearby.avatars.ready()` as a value, and how the list is written.
- `bot-handlers`: a handler can ask the bot whether an avatar is in the region, and have it look the list up.
- `rlv-restrictions`: `shownearby` and the restrictions that hide avatars make the list unknown, and the requirement that the scan restrictions change nothing but the scans names the list.

## Impact

- `crates/russel-core/src/events.rs`: a third lookup without a UUID, `Lookup::Nearby`.
- `crates/russel-core/src/handler.rs`: `View::nearby`, beside `View::friend` and `View::member`.
- `crates/russel-core/src/bot.rs`: what the bot knows of the avatars nearby from the session and the restrictions in force, the lookup in `Bot::look_up`, and a look that answers it when the simulator's list has come, beside the look at the avatar's state.
- `crates/russel-core/src/lookups.rs`: a found list that the bot no longer has is forgotten before it is asked for again.
- `crates/russel-handlers/src/scripted.rs`: a kept list whose name has a field (`Listed`), its `ready()` as a word, its type at `enable`, its elements in `Handlers::member`, and the errors that name the lists the bot keeps.
- `README.md` ("Event handlers", the RLV tables), `docs/objects.md` ("Lists the bot keeps", "`$nearby`"), `docs/events.md`, `docs/test-rig.md`.
- `Session::avatars`, `Session::avatars_known` and `rlv::Limits::hides` are read as they are; `russel-protocol` does not change, and `scan avatars` does what it did.
- The short forms are untouched: neither `autoreply` nor the handlers of `perms autoaccept` have a test on the list.
