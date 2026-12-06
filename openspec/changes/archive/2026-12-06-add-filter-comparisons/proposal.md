# Proposal

## Why

A filter of a scripted handler can say that a value equals another and that it is in a list, and no more. It cannot say that an invitation costs more than L$100, that a message starts with `!help`, or that a message does not come from the bot's own avatar. `docs/events.md` has decided all three under "Filters" and `docs/objects.md` under "Order and text" and "`$me`", and names them first among what waits after `add-scripted-requests`. They finish the filter language as it is designed, before further events and commands give it more to test.

## What Changes

- Four filter operators that compare numbers: `<`, `<=`, `>` and `>=`. The left side is a value of a type that has an order: `int`, `amount`, `duration` or `time`. The right side is written out and read as the left side's type, or is a `$` value of the same type. A `time` has no written form, so it is compared with another `$` value only.
- Six filter operators that test text: `contains`, `starts`, `ends`, `not contains`, `not starts` and `not ends`. Both sides are a `string`, the right one written out or a `$` value, and the text is compared letter for letter. An empty text written on the right is refused when the test is added, and an empty text that a `$` value gives on the right holds under no operator.
- A new value, `$me`: the bot's own avatar, of the type `Avatar`, with `$me.uuid`, `$me.name` and `$me.display_name`. It stands wherever a value may stand: in a test, a pause key and an action. It is absent until the first login has told the bot its UUID, and a test that reads it then does not hold.
- `==` and `!=` take a union on the left when the right side is a `$` value of one of its members, so that `$ev.sender != $me` and `$ev.sender.owner == $me` can be written. The equality is the one `bot-events` already gives: a `Sender` equals an `Avatar` only when it is that avatar. A union against a written value stays refused, since a union has no written form.
- A handler parameter can have the type `amount`, so that `$ev.fee <= $params.limit` has a value of the left side's type on its right.
- A handler written in Rust can ask the bot for its own avatar.
- The usage texts, `docs/events.md`, `docs/objects.md` and the README say what is built.

Not in this change: `float` and `channel`, which no event of the `handler` command carries yet; text compared without regard to case, and patterns; a test that a field is present or absent; `handler NAME filter expression`; casts, so an `int` is still not compared with an `amount`; `$me.state` and `$me.online`; `$nearby`; further events and further commands for an action; and making `perms autoaccept` a short form over scripted handlers.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `bot-events`: which types have an order and which of two values is the smaller.
- `event-handlers`: the operators that compare numbers and test text; `$me` as a value; a union on the left of `==` and `!=`; the type `amount` for a parameter.
- `bot-handlers`: a handler can ask the bot for its own avatar.

## Impact

- `crates/russel-core`: `control.rs` gets the ten operators of `filter add` and the usage text; `events.rs` gets the order of values, the test of a text against another, and `amount` among the types of a parameter; `handler.rs` gets one question on `View`, which `bot.rs` answers from the UUID of the login and the name of the config, and which `handler::testing::Sight` and the bots of the tests answer too.
- `crates/russel-handlers`: `scripted.rs` reads `$me`, checks the new operators at `enable` and evaluates them when an event arrives; a firing keeps the bot's own avatar as it was when its event arrived.
- `crates/russel-web`, `crates/russel-xmpp`: nothing; a `handler` command passes through them as before.
- `README.md`, `docs/events.md`, `docs/objects.md`, `docs/test-rig.md`.
- Nothing is saved, so nothing is migrated. Every handler that enables today still does, with the same behaviour.
