# Proposal

## Why

A filter can say "this and that" and "this or that", and every operator has a negative form of its own. Two things it cannot say.

It cannot turn a part of an expression around. `$ev.permissions not in dangerous` asks that none of a script's permissions is in the list, and nothing asks that one of them is; "not from an object in `balls` nor from an owner in `trusted`" has to be rewritten test by test. `docs/events.md` left `not` out for one reason: read as the plain opposite of "does not hold", `not ( $ev.sender.person in banned )` would let through a request with no avatar behind it, which `$ev.sender.person not in banned` keeps out on purpose.

And it cannot ask whether a list holds anything. `$ev.buttons is not null` holds for a text box, whose list of buttons is there and holds nothing, and no test tells "nobody else is in the region" from "the bot does not know who is": `in` and `not in` ask about one avatar at a time. A handler for `timer` that is to act only while the avatar is alone, or only while someone is there, has nothing to test.

## What Changes

- **`not` in an expression.** `handler NAME filter expression` takes `not` before a test or before a bracket: `not ( $ev.sender in balls or $ev.sender.person in trusted )`. `!` is read as `not`, as `&&` is read as `and`. `not` binds before `and`. `show` gives the word where it was written. `filter add` still takes one test and no `not`, and says so.
- **Three outcomes inside an expression.** A test holds, does not hold, or is not decided: it is not decided exactly where it fails today whatever its operator, on an absent value, on a list the bot does not know, on an empty text on the right. `not` turns "holds" and "does not hold" around and leaves "not decided" as it is. `and` and `or` carry the third outcome, and an entry holds only where it comes out as holding. So `not ( $ev.sender.person in banned )` keeps out what `not in` keeps out, and a filter still fails closed.
- **Nothing changes for an expression without `not`.** With no `not` above it, a part that is not decided is as one that does not hold, as today.
- **`is empty` and `is not empty`.** `LEFT is empty` holds for a text of no characters and for a list that holds nothing, `LEFT is not empty` for a text or a list that holds something, and neither for an absent value. `empty` is written after `is` and `is not` only, as `null` is.
- **A list the bot keeps on the left of `is empty`.** `$nearby.avatars is empty` holds while no other avatar is in the region, `$friends is empty` and `$groups is empty` likewise. The list takes `quick()`, `get()` and `must()` there as on the right of `in`, and where the bot does not know the list the test is not decided. No other operator takes such a list on its left.
- **The bot tells a handler how many a kept list holds.** A handler can ask how many friends the avatar has, how many groups it is in and how many other avatars are in its region; each is a number, or that the bot does not know. Until now it could only ask about one avatar or one group.

Not in this change: `not` in `filter add`, in a pause key or in an action; `null` after any operator but `is`; `is` with a scalar type, an enum or an event's name; a count of a list or the length of a text as a value; `is empty` on a list the operator made; and a list the bot keeps as a value anywhere else.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `event-handlers`: `not` in a filter expression and what it gives over a part that is not decided; `and` and `or` over such a part; `is empty` and `is not empty` for a text, a list of values and a list the bot keeps; "Filter tests", "Filter expressions", "When an expression holds", "Type tests" and "What a test with is may read" brought in line.
- `bot-handlers`: "What a handler can ask the bot" gains how many friends, groups and avatars nearby there are.

## Impact

- `russel-handlers`: `scripted.rs`: the reader of expressions (`not` and `!`), a negated part in the expression as written and as read, the three outcomes of a test and of `and`, `or` and `not`, `empty` after `is`, a kept list on the left of it, and the errors of `enable` for both; tests in `scripted/tests/` and `bot_tests/`.
- `russel-core`: `handler.rs`: `View` gains the three counts, and `bot.rs` answers them from the friends, the groups and the avatars nearby as it knows them; `control.rs`: the error of `filter add` for a `not` before its test. Every type that implements `View` gains the three methods.
- `russel-protocol`, the events, the operators of `filter add` and the forms of the `handler` command are not changed.
- `README.md`, `docs/events.md`, `docs/objects.md` and `docs/test-rig.md`.
- No config key, no new dependency. A handler that exists is not changed: only an expression that begins a part with the word `not` or `!`, which was refused until now, is read.
