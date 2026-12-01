# Proposal

## Why

The bot is one crate of about 75,000 lines in which every module can reach every other: the grid protocol, the bot's own logic, the web interface and the XMPP gateway are told apart by file names only, and `main.rs` alone holds 2,800 lines of logic and 4,500 lines of tests. The parts have grown far enough apart to stand as crates: the protocol code is useful without the bot, and a bot without the web interface or the XMPP gateway should not have to carry them.

## What Changes

- The repository becomes a Cargo workspace of five crates:
  - `russel-protocol`: a library that talks to a Second Life or OpenSimulator grid — login, UDP circuits and messages, capabilities and the event queue, the session, and the HTTP workers for names, profiles and inventory. It depends on no other crate of the workspace and can be used without the bot.
  - `russel-core`: the bot — the main loop, the control commands and their socket, placement and its reconciler, permission requests, autoreply, payments, RLV, the message, group and transaction logs.
  - `russel-web`: the web interface.
  - `russel-xmpp`: the XMPP gateway.
  - `russel-bot`: the `rslbot` program — the command line, reading and checking the config file, and starting the bot with the modules it is built with.
- `russel-core` no longer names the web interface or the XMPP gateway: it offers one interface that both implement, and `russel-bot` hands it the modules the config asks for.
- The web interface and the XMPP gateway become optional modules of `russel-bot`, Cargo features `web` and `xmpp`, both on by default. A default build is the program it is today.
- A `rslbot` built without a module still recognises that module's config table: a config with `[web]` or `[xmpp]` whose module is missing is refused before anything touches the network, with an error that says to remove the table or to use an `rslbot` built with the module.
- Reading the config file moves to `russel-bot`; `russel-core` keeps the settings as plain data and has no TOML dependency. `russel-web` and `russel-xmpp` each own the settings of their table.
- Tests move with the code they test. The tests in `main.rs` that drive the bot together with the gateway or the web interface move to `russel-xmpp` and `russel-web`.
- No behaviour of a default build changes: the same config file, commands, logs, exit statuses and wire traffic. The binary is still `rslbot`, at `target/release/rslbot`.

## Capabilities

### New Capabilities
- `workspace-crates`: the crates the project is made of, which may depend on which, what the protocol library offers on its own, and the optional modules of the `rslbot` program.

### Modified Capabilities
- `bot-config`: a config table of a module the program is built without is refused, with an error that names the table and both ways out.

## Impact

- Every file under `src/` moves into `crates/<crate>/src/`; the root `Cargo.toml` becomes a workspace manifest. `Cargo.lock`, `rustfmt.toml` and `rust-toolchain.toml` stay at the root.
- New seams in the code: an event type of the protocol's own and a sink the workers send it to, login credentials that are not the bot's whole config, the module interface of `russel-core`, and a `testing` feature on `russel-protocol` and `russel-core` for the test helpers other crates use.
- Several modules that today both read the grid and word answers for the operator (`avatars`, `friends`, `groups`, `scan`, `dialogs`, `profile`, `persist`, `reconciler`) are divided between `russel-protocol` and `russel-core`.
- The package `russelbot` is replaced by `russel-bot`; nothing is published, so this matters only to `cargo -p` invocations.
- `README.md` (building, and building without a module) and `docs/test-rig.md` (the commands it quotes) are brought up to date. No new external dependency.
