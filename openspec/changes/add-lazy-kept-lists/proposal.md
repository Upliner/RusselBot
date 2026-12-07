## Why

`$groups` is unknown from a login until the grid has listed the avatar's groups, and a test on it does not hold in that time, `not in` included. That is the moment the grid delivers what was sent while the avatar was away, an invitation into a group among it, so a handler with `$ev.group not in $groups` lets pass what it would act on a second later. `add-lazy-fields` gave a field that the bot may have to wait for the type `lazy<T>` and left the lists the bot keeps as they were; `docs/objects.md` names them as the next thing to look at.

## What Changes

- **`$friends` and `$groups` are lazy values**: a lazy list of `Avatar` and a lazy list of `Group`. `$groups` is ready once the grid has listed the avatar's groups since the login, `$friends` whenever there is a session, and neither while there is none.
- **A kept list read without a method waits**, as a lazy field does: `$ev.group in $groups` is `$ev.group in $groups.get()`, and where the list is not ready the filter waits for the grid's list, up to the 5 seconds every lookup has.
- **The methods on the right of `in` and `not in`**: `quick()` reads the list as it is, so that the test does not hold where the list is not ready, as today, with no wait and no line; `get()` waits; `must()` waits and turns the event away with a line in the operator log where the list does not come.
- **`$friends.ready()` and `$groups.ready()`** are `bool` values, true where the list is ready, and stand where a value may: `$groups.ready() == true` is a test. They never wait.
- **A lookup that fails** is a line in the operator log, as for a lazy field, and the test does not hold. A list is looked up once for an event; its elements are read when the test is read.
- **Nothing is asked of the grid** for either list: the lookup of `$groups` waits for the list the grid sends after a login, and `$friends` has nothing to wait for, so its lookup fails at once without a session.
- **A handler written in Rust** can have the bot look the two lists up as it has it look a name up, and is still told yes, no or "not known" when it asks about one avatar or group.
- **BREAKING for a handler that relies on `$groups` not being known**: a test on `$groups` right after a login waits up to 5 seconds and is then decided, where it did not hold before; the handler's later events wait behind it. A test on a list whose lookup fails writes a line where it wrote none. Writing `.quick()` after the list keeps what the test did.

Not in this change: a kept list anywhere but on the right of `in` and `not in` (`$friends is null` stays refused, and no command takes one); `$nearby.avatars`, which is not built; the friends that are online as a list; asking the grid for the avatar's groups again when the list did not come; a longer or a configured time limit.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `value-lists`: the lists the bot keeps as lazy values, when each is ready, the lookup behind each, and that a list is looked up once for an event.
- `event-handlers`: the methods after `$friends` and `$groups`, a kept list read without one, `ready()` of a kept list as a value, and when a membership test on a kept list cannot be decided.
- `bot-handlers`: a handler can have the bot look the two lists up.

## Impact

- `crates/russel-core/src/events.rs`: two lookups without a UUID, the avatar's friends and its groups, and what such a lookup finds.
- `crates/russel-core/src/bot.rs`: the two lookups in `Bot::look_up`, the lookup of the groups answered when the grid lists them (`groups_listed`), and both failing when the session ends, as every lookup does.
- `crates/russel-handlers/src/scripted.rs`: a method after `$friends` and `$groups` (`Listed`, `Right::List`), `ready()` of a kept list as a word, the check at `enable`, a membership test that needs the list's lookup first, and the line of a failed one.
- `README.md` ("Event handlers", "Upgrading"), `docs/objects.md` ("Lists the bot keeps", "Lazy fields"), `docs/events.md`, `docs/test-rig.md`.
- `View::friend` and `View::member` of `crates/russel-core/src/handler.rs` stay as they are, and so do the `group` commands, which wait for the list on their own.
- The short forms are untouched: neither `autoreply` nor the handlers of `perms autoaccept` have a test on `$friends` or `$groups`.
