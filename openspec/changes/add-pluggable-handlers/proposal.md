# Proposal

## Why

The bot can only react to events through the handlers an operator scripts with the `handler` command. What it does by itself in Rust, holding the placement and auto-accepting requests, is wired into the main loop instead and cannot be told of an event at all. Before the event system grows further, the bot needs one way for a piece of Rust code to subscribe to events and act on them, so that those two systems can become handlers in the changes that follow this one.

## What Changes

- A handler becomes something written in Rust that plugs into the bot: it names the events it wants, is handed them, and acts by giving the bot commands that are carried out as a handler's. A handler may also own control commands, as the scripted handlers own `handler` and `autoreply`.
- A sixth crate, `russel-handlers`, holds the handlers. It depends on `russel-core` and `russel-protocol`, and `russel-bot` puts its handlers into the bot. It is no optional module: every build of `rslbot` has it.
- The scripted handlers and the `autoreply` short form move from `russel-core` into `russel-handlers` as the first such handler, with their tests. An operator notices nothing: the `handler` and `autoreply` commands, the `[autoreply]` table, their answers and their log lines stay as they are.
- A new event, `state`, fires whenever the avatar's own state changes: its region, its position, the position the simulator reported, whether and how it sits, and its seat. It carries the state as it is now and as it was. It is for handlers written in Rust only; the `handler` command does not accept it yet.
- `docs/objects.md` gains `AvatarState`, the optional `Avatar.state`, `Avatar.online`, `$nearby.avatars` and the reserved `$nearby.objects`. `docs/events.md` gains `state` and says what of all this is built.

Not in this change, and planned as the two changes after it: the placement the bot holds (`persist`, `home`, the reconciler's teleport and sit) as a handler, and auto-accept as a handler with the `request` events it needs.

## Capabilities

### New Capabilities
- `bot-handlers`: what the bot offers a handler written in Rust: which events it is handed and in what order, how the commands it gives are carried out, and how it comes to answer control commands of its own.

### Modified Capabilities
- `workspace-crates`: the workspace has six crates, `russel-handlers` among them; what it may depend on, who may depend on it, and that it is part of every build.
- `bot-events`: the `state` event, when it fires, the `AvatarState` it carries, and that the `handler` command does not accept its name.

## Impact

- `crates/russel-core`: `handlers.rs` and its tests leave; a new module holds the handler interface and what hands events to the handlers; `events.rs` gets typed events with the record a filter reads made from them; `bot.rs` loses the `autoreply` short form and its handler tests, takes its handlers when it is made, and fires `state`.
- `crates/russel-handlers`: new. The scripted handlers, the `autoreply` short form, and the tests that drive them through a bot.
- `crates/russel-protocol`: the session tells the position the simulator last reported for the avatar, which it keeps to itself today.
- `crates/russel-bot`: builds the handlers from the config and gives them to the bot.
- `crates/russel-web`, `crates/russel-xmpp`: their tests that run `handler` and `autoreply` through a bot need the handlers, as a dependency for tests only.
- `Cargo.toml` of the workspace, `README.md` (the table of crates), `docs/objects.md`, `docs/events.md`.
- No config key, no control command and no log line changes.
