# Counters and counts

## Why

A handler can remember who it has seen, but it cannot count: a number in a variable is only ever set, and nothing says how many values a list or a set holds. So "answer the first three messages", "stop when twenty have joined" and "add up what was paid" cannot be written, although every piece but the number is there.

## What Changes

- **`add N` and `remove N` on a number.** On a variable of the type `int`, `float` or `amount`, `add` adds one value of that type to what the variable holds and `remove` takes one away: `handler greet param n add 1`, `global tips add 250`. The answer gives the new value. The two forms keep doing on a list and a set what they do today.
- **In an action too**, with a written number or a `$` value of the variable's type: `handler this param n add 1`, `global tips add $ev.amount`.
- **A number has to have a value to be counted on.** `add` and `remove` on a number that was never set are refused, naming `set`; `enable` asks a number an action counts on to have a value, as it asks of one the handler reads.
- **A result the type cannot hold is refused** and leaves the value as it was: an `amount` below nothing, a number past what the type holds.
- **`count()` gives how many values a list holds, as an `int`.** After a variable that is a list or a set, `$params.seen.count()`, `$globals.NAME.count()` and `$parent.params.NAME.count()`; and after a list of values an event carries, `$ev.permissions.count()`. It stands wherever an `int` may: on either side of a test, in a pause key, and as a value an action writes into a variable.
- **Nothing follows `count()`**, and it follows nothing but a list of values: after a text, a number or a record `enable` refuses it.
- **The error for `add` and `remove` on a variable that takes neither** (a `string`, a `bool`, an `Avatar` and the like) names what the two forms are for: a list, a set and a number.

Not in this change: a count of the lists the bot keeps (`$friends.count()`, `$groups.count()`, `$nearby.avatars.count()`), which may have to be waited for; the length of a text; arithmetic between two values in a test or an argument (`$params.n + 1`); `add` and `remove` on a `duration`; a number put into the text of a message, which waits with the casts; a counter for each avatar, which needs a map; variables saved over a restart.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `variables`: `add` and `remove` on a number, and what they answer and refuse.
- `event-handlers`: `add` and `remove` on a number in an action and what `enable` asks of them; `count()` after a variable that is a list or a set and after a list of values of an event.

## Impact

- `crates/russel-handlers/src/scripted/vars.rs`: `Vars::write` and `Vars::command` for `add` and `remove` on a number; the error for a form a variable does not take.
- `crates/russel-handlers/src/scripted.rs`: `Word::Var` with `count()`; what `enable` checks of a write to a number; what a handler is said to read.
- `crates/russel-core/src/events.rs`: `count()` as the last step of a path, its type and its value; the list of methods an error names.
- `README.md`, `russelbot.example.toml`, `docs/events.md`, `docs/objects.md`, `docs/test-rig.md`.
- No change to the control protocol's forms: `add` and `remove` are read as they are.
