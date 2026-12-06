## Why

A test on an absent value never holds, whatever its operator. That keeps a filter safe, and it leaves one thing no filter can say: that a value is not there. `$ev.sender.person not in banned` turns away an object with no avatar behind it, and nothing can let it through on purpose; a handler that uses `$ev.sender.display_name` in its action cannot ask first whether the bot knows the name. It is also the last gap of the `perms autoaccept` short form: a request from an object whose owner the grid has not confirmed waits once its kind has an avatar as an exception, where the rules as written accept it. And what sort of thing a value is, an avatar or an object, a filter can ask only in a roundabout way, through `kind` or through a member's name in a path.

## What Changes

- **`LEFT is null` and `LEFT is not null`** as filter tests, alone or in an expression, as SQL has them. `null` is how an absent value is written: `docs/objects.md` already says that an absent field reads as null, and the two words mean one thing. LEFT is any value a test can read: a field of the event, a field of a field, a member a union is narrowed to, `$me`.
- **`is null` is the one test that holds for an absent value.** Every other operator stays as it is, and `null` is written nowhere but after `is` and `is not`. A list that holds nothing and a text that is empty are not null.
- **`LEFT is TYPE` and `LEFT is not TYPE`**, with TYPE one of `Avatar`, `Object`, `System` and `Group`: whether a value is of that sort. `$ev.sender is Avatar` says what `$ev.sender.kind == avatar` says. Neither holds for an absent value, as no test but `is null` does; `enable` refuses a type the value can never be.
- **`not` comes after `is`**, so a test with `is not` has four words, as one with `not in` has. `not is` is refused.
- **Checked at `enable` like any test**: LEFT has to be a field the handler's event has. A value that is never absent may be tested with `is null`; the test then never holds.
- **The short form of `perms` uses it.** In the kinds an object can ask for, the entry on an exception list of avatars becomes `$ev.sender.person is null or $ev.sender.person not in except-KIND`, in place of the test on the owner's `kind`: a request with no avatar behind it, a group's object or one whose owner the grid has not confirmed, is no avatar's and passes an exception that is an avatar, as the rules say.
- **BREAKING for a bot whose rules have an avatar as an exception**: a request from an object whose owner the grid has not confirmed is accepted again under the rule `all`, or when a list holds the object itself. It has waited since `add-autoaccept-short-form`.

Not in this change: `not` over an expression; `null` on the right of `==`, `in` or any operator but `is`; a test on whether a list or a text is empty; `is` with a scalar type, an enum or an event's name; an invitation whose inviter the bot has not learned, which still waits beside an avatar exception of `group`, since the rules match such an inviter by name; `lazy<string>`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `event-handlers`: `is` and `is not` join the operators of a test, with `null` or a type on their right; a test on an absent value does not hold but for `is null`.
- `permission-requests`: the entry of an exception that is an avatar lets through a request with no avatar behind it; such a request no longer waits.

## Impact

- `crates/russel-handlers/src/scripted.rs`: the operators `is` and `is not` in the reader of a test, with a test of four words that the reader of an expression has to know; their check at `enable`; how they hold for an event; how they are shown.
- `crates/russel-handlers/src/scripted` (the short form of `perms`): the entry it writes and recognises for an exception list of avatars.
- `crates/russel-core/src/events.rs`: at most a way to ask a value which member of a union it is, if `kind` does not already give it.
- `README.md` (filters, the `perms` commands, "Upgrading"), `docs/events.md`, `docs/objects.md`, `docs/test-rig.md`.
- A filter that works today works unchanged: `is` was no operator before.
