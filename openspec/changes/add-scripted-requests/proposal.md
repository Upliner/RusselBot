# Proposal

## Why

The `request` events are in the bot, and the handler written in Rust that holds the auto-accept rules is handed them. A handler the operator scripts cannot be made for them yet: the `handler` command refuses their names, a filter can test only `==` and `!=` against one written value, and an action can use only `im`. So the operator still cannot say "accept teleport offers from my friends" or "decline every friendship offer", which `docs/events.md` plans as the next step after the three handlers written in Rust.

## What Changes

- The `handler` command accepts `request` and its seven events. A filter reads what a request carries: its number, its kinds, who sent it, and what its sort adds (the item, the group, the fee and the inviter's name, the permissions, the experience). A field that only some of the seven carry reads as absent on the others.
- New types for the filters: `amount`, the enums `RequestKind` and `ItemType`, the records `Item` and `Experience`, lists of values (`list<RequestKind>`), and `Request`, which is what `$ev` is in a handler for a `request` event.
- A new command, `list`, keeps named lists of values: `list NAME type TYPE`, `list NAME add VALUE...`, `list NAME remove VALUE...`, `list NAME clear`, `list NAME show`, `list NAME delete`, and `list` alone, which lists them. A list has a type, a value is read as that type when it is added, and an avatar added by name is not looked up. Lists are not saved; the startup script makes them.
- Two lists the bot keeps itself: `$friends`, the avatar's friends, and `$groups`, the groups the avatar is in. A test on one of them does not hold while the bot does not know the list.
- Two filter operators, `in` and `not in`, with a list on the right: one the operator made, by its name, or `$friends` or `$groups`. The left side is one value, or a list of values, of which `in` asks that every one is in the list and `not in` that none is.
- Two commands for an action, `accept $ev` and `decline $ev`. Each takes the request as one value and no kind. They are carried out as the handler's `accept` and `decline` commands: held to RLV as what the bot does by itself, and never paying the fee of an invitation.
- A firing whose request no longer waits when its turn comes is dropped without a line in the operator log: another handler, the rules or the operator answered it first.
- `perms autoaccept` and the handler that holds its rules stay as they are and are handed each request before the scripted handlers. A request the rules accept is no longer waiting when a scripted handler's turn comes.
- A handler written in Rust can ask the bot three more things: whether an avatar is a friend, whether a group is one of the avatar's, and whether a request still waits.
- `list` commands are setting commands of the startup script.
- `docs/events.md`, `docs/objects.md` and the README say what is built.

Not in this change: `$me`, the comparisons of numbers and the tests on text, `filter expression`, `state` and the other events for the `handler` command, a handler's own right to pay, casts, and making `perms autoaccept` a short form over scripted handlers.

## Capabilities

### New Capabilities
- `value-lists`: the `list` command, the types a list may have, how a value is read and compared, and the lists the bot keeps itself.

### Modified Capabilities
- `bot-events`: the `request` events are for the `handler` command; the types `amount`, `ItemType`, `Item`, `Experience`, lists of values and `Request`; the type of `sender` on each `request` event; fields that only some events of a family carry.
- `event-handlers`: the operators `in` and `not in`; `$friends` and `$groups` as the right side of a test; `accept` and `decline` in an action; a firing for a request that no longer waits; what `enable` checks of a list; the lines of the operator log.
- `bot-handlers`: what a handler can ask the bot.
- `permission-requests`: a request the rules do not accept waits for the scripted handlers as well as for the operator, and the bot declines a request when a handler's action says so.
- `startup-script`: `list` commands are setting commands.

## Impact

- `crates/russel-core`: `events.rs` gets the new types, the `request` rows of the table of events and the record of a `request` event; `control.rs` gets `Request::List`, the operators of `filter add` and the usage text; `handler.rs` gets three questions on `View`, which `bot.rs` answers from the session's friends, the commands' groups and the waiting requests; `startup.rs` counts `list` as a setting command; `commands.rs` writes no `control:` line for a handler's `decline`.
- `crates/russel-handlers`: `scripted.rs` keeps the lists and answers `list`, reads `in` and `not in`, checks lists at `enable`, and carries out `accept $ev` and `decline $ev`; the handler that holds the rules is unchanged.
- `crates/russel-web`, `crates/russel-xmpp`: nothing but that `list` passes through them as every command does.
- `README.md`, `docs/events.md`, `docs/objects.md`, `docs/test-rig.md`.
- No config key changes. `handler NAME filter add` accepts two more operators, and the texts that list the events and the operators change.
