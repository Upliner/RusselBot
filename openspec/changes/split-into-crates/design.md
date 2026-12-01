# Design

## Context

See proposal.md for the motivation. What shapes the approach is how the one crate is tied together today:

- **One event type for everything.** `net::Event` is what every thread sends to the main loop: the UDP reader, the event-queue pollers, the name, profile and inventory workers, the control socket, the XMPP connection, the web server and the signal handler. It names `control::Request`, `xmpp::conn::XmppEvent` and `web::WebEvent`, so the lowest layer knows the highest.
- **The bot lives in `main.rs`.** `struct Bot` and its 1,850-line `impl` are the main loop. It holds `xmpp: Option<Gateway>` and `web: Option<Hub>` and calls them at about twenty places (records, transactions, group messages, dialog and group changes, presence, status, their events, start and stop).
- **The session leans on bot modules.** `session.rs` uses `avatars::Seen`, `friends::Friends`, `groups::{Membership, Profile}`, `scan::Sighting`, `dialogs::Received`, `profile::Profile`, `persist::{Location, Sitting, World}` and `reconciler::same_region`. Most of those modules also parse command arguments and word answers for the operator.
- **Login takes the whole config.** `login::login(agent, &Config, ...)`, and `login.rs` uses `persist::Location`.
- **The control vocabulary names XMPP types.** `control::XmppRequest` carries `xmpp::channels::{Channel, ObjectsMode}`.
- **Config parsing knows everything.** `config.rs` parses `[xmpp]` and `[web]` into `XmppConfig` and `WebConfig` and calls into `autoreply`, `perms`, `payments` and `startup`.
- **Tests share helpers across modules** through `#[cfg(test)]` items: `udp::messages::testing`, `commands::tests::FakeGrid`, `dialogs::tests`, `groups::tests`, `grouplog::tests`, `Logs::none`, the `world` and `grid` fields of `Bot`. `main.rs` holds 155 tests; 37 of them drive the bot together with the gateway or the web interface.

`web` and `xmpp` do not use each other today, and neither is used by anything but `main.rs`, `net::Event`, `config.rs` and `control.rs`.

## Goals / Non-Goals

**Goals:**
- The dependency direction of the specs (`workspace-crates`, "What each crate depends on"), enforced by the compiler.
- A default build that behaves exactly as today: no change to wire traffic, config, commands, log lines or exit statuses.
- Every existing test kept, living in the crate of the code it tests.
- A tree that builds and passes its tests after every step of the work.

**Non-Goals:**
- A polished or stable API for `russel-protocol`, or publishing it. It becomes usable on its own; it is not redesigned.
- Replacing the stderr logger with a pluggable one, or making anything asynchronous.
- Breaking up large files that stay in one crate (`commands.rs`, `session.rs`, `rlv.rs`, `inventory.rs`).
- New commands or output, such as listing the built-in modules in `--help`.
- Further optional modules (control socket, RLV, payments).

## Decisions

### 1. A virtual workspace under `crates/`

The root `Cargo.toml` holds only `[workspace]` with `members = ["crates/*"]`, `resolver = "2"`, `[workspace.package]` (version, edition) and `[workspace.dependencies]` (every external crate, at the versions of today). No `default-members`: `cargo build`, `cargo test`, `cargo clippy` and `cargo fmt` at the root act on all crates, and `cargo run` finds the one binary.

*Alternative:* keep the root as the `rslbot` package with the libraries beside it. Rejected: `cargo test` at the root would test the binary crate only, and the root `src/` would suggest it is still the whole program.

### 2. What goes where

The rule: **`russel-protocol` is what a session needs to exist and what talks to a grid; whatever reads the operator's commands or words an answer for the operator is `russel-core`.**

| Crate | Modules |
|---|---|
| `russel-protocol` | `udp::{packet, circuit, messages}`, `xml`, `caps`, `login`, `session`, `net`, `names`, `profile` (wire part), `inventory`, `friends` (tracker), `log`, `escape`, and the plain types the session hands out (below) |
| `russel-core` | `bot` (the `Bot` of `main.rs`), `event`, `module`, `config` (types only), `control`, `commands` with `dialog`, `group`, `pay`, `startup`, `persist`, `reconciler`, `backoff`, `perms`, `payments`, `autoreply`, `rlv`, `dialogs`, `groups`, `scan`, `avatars`, `friends` (listing), `profile` (text), `msglog`, `grouplog`, `txlog` |
| `russel-web` | `auth`, `http`, `hub`, the listener and `WebEvent`, `assets/`, `WebConfig`, the module |
| `russel-xmpp` | `address`, `answer`, `channels` (the `Channels` state), `chat`, `conn`, `gateway`, `presence`, `queue`, `stanza`, `stream`, `XmppConfig`, the module |
| `russel-bot` | `main` (command line, usage, `hash`, signal handler, putting the bot together), `config` (reading and checking the TOML) |

Modules that are divided, and what goes down to `russel-protocol`:

- `avatars` → `Seen`. `scan` → `Sighting`. `dialogs` → `Received`. `groups` → `Membership`, `Profile` and the power constants. `grouplog` → `notice`, which reads a notice's binary bucket. These are what the session and `udp::messages` hand out; trackers, argument parsing and listings stay.
- `profile` → everything but `text`. `friends` → everything but `listing`, which becomes a function of `russel-core` over the tracker's public accessors.
- `persist` → `Location` and `Sitting`. The `World` trait stays in `russel-core`, and so does `impl World for Session<N>`, which only passes on to the session's own `here`, `sitting` and `region_of`, so that their tests stay with the session.
- `reconciler` → `same_region`, which the session needs; the rest is the bot's.

The types that go down land in a small module beside the session, `surroundings`, and, for the group types and the notice, in `udp::messages`; the `russel-core` modules re-export them under their old paths, so call sites change little.

`inventory` moves whole: its worker builds the escaped paths its outcomes carry, and dividing a module with 1,800 lines of tests buys nothing here. That is why `escape` (44 lines) goes down with it.

`log` goes to `russel-protocol` because the session, the capabilities and the workers write through `info!` and `debug!`. The macros already expand through `$crate`, so every crate uses them as `russel_protocol::{info, debug}`; `russel-core` re-exports them and the timestamp functions.

*Alternative:* a sixth crate for `log`, `escape` and `xml`. Rejected: three small files do not earn a crate, and the proposal names five.

### 3. The protocol's own event type and sink

`russel-protocol` gets `NetEvent` with the variants of today's `Event` that are its own (`Datagram`, `Caps`, `Names`, `NamesFailed`, `AvatarsFound`, `AvatarSearchFailed`, `ExperienceNamed`, `Profile`, `Inventory`), and

```rust
#[derive(Clone)]
pub struct Sink(Arc<dyn Fn(NetEvent) -> bool + Send + Sync>);   // false: nobody listens any more
impl Sink {
    pub fn channel<E: From<NetEvent> + Send + 'static>(events: Sender<E>) -> Sink;
}
```

`RealNet`, `names::spawn`, `names::spawn_search`, `profile::spawn`, `inventory::spawn`, `caps::spawn_take_up` and `caps::spawn_experience_names` take a `Sink` where they take `Sender<Event>` today. A program of its own passes `Sink::channel(tx)` for a `Sender<NetEvent>`.

`russel-core` defines the main loop's `Event`: `Net(NetEvent)`, `Control { request, reply }`, `Module { from: Interface, event: Box<dyn Any + Send> }` and `Signal`, with `From<NetEvent>`.

*Alternative:* make the workers generic over `Sender<E: From<NetEvent>>`. Rejected: the type parameter would spread to `RealNet` and from there to every `Session<RealNet>` in the bot.

### 4. Login takes credentials

`login::request_xml` and `login::login` take a `Credentials` of `russel-protocol` — the login URL, the names and the password hash — in place of `&Config`. `hash_password` moves from `config.rs` to `login`, and with it the `md-5` dependency. `russel-core` makes the `Credentials` from its `Config`.

### 5. The bot moves into `russel-core`

`struct Bot`, its `impl`, `Live`, `Inventory`, `Lookups`, `run_loop` and the free functions they use move from `main.rs` to `russel-core::bot`, with the tests that need no module: 118 of today's 155, less the few about the command line and about reading the file. What stays in `russel-bot` is `main`, `run_cli`, `USAGE`, `hash_command`, the signal handler and `run_bot`, which puts the parts together.

### 6. One interface for modules

`russel-core::module`:

```rust
pub trait Module {
    fn interface(&self) -> Interface;                 // Interface::Web or Interface::Xmpp
    fn start(&mut self) {}                            // after the head of the startup script, before the first login
    fn stop(&mut self) {}
    fn message(&mut self, _: &Record, _now: Instant) {}
    fn transaction(&mut self, _: &Transaction) {}
    fn group_message(&mut self, _: &GroupMessage) {}
    fn changed(&mut self, _: &Change) {}              // a dialog began or closed; the groups, dialogs or requests changed
    fn turn(&mut self, _: &dyn View) {}               // once per turn of the main loop: presence, status
    fn event(&mut self, event: Box<dyn Any + Send>, view: &dyn View) -> Option<Asked>;
    fn answered(&mut self) {}                         // the request `event` returned has been handed to the bot
    fn xmpp(&mut self, _: &XmppRequest, _: &dyn View) -> Option<Result<String, String>> { None }
    fn as_any(&mut self) -> &mut dyn Any;             // the module itself, for tests that know what it is
}

pub struct Asked {
    pub request: Request,
    pub reply: Sender<Response>,
    pub own: bool,        // the module asked by itself, not its operator
    pub at_once: bool,    // pass what it changed on at once, not with the next turn
}

pub enum Change<'a> {
    DialogBegan(&'a Dialog),
    DialogClosed(&'a Dialog, &'a Closing),
    Groups(&'a [(Uuid, String)]),
    Dialogs,
    Requests,
}

pub trait View {            // what a module may ask of the bot while it is called
    fn region(&self) -> Option<&str>;
    fn stopping(&self) -> bool;
    fn status(&self, via: Interface) -> String;       // put together only when asked for
    fn dialogs_waiting(&self) -> Vec<Dialog>;
}
```

`Bot` holds `modules: Vec<Box<dyn Module>>`, given to `Bot::new`, and implements `View`. Each `if let Some(xmpp)` / `if let Some(hub)` of today becomes a loop over the modules, in the order of today (XMPP before web). For a call that takes a `View`, the modules are taken out of the bot (`mem::take`) and put back after it, so the module is borrowed mutably while the bot is read.

A module sends its own events through a `Port` — the main loop's `Sender<Event>` and the module's `Interface` — which wraps them as `Event::Module`; the bot hands the event to the module with that interface, which downcasts it. An `Asked` that comes back is carried out with `control_as(request, reply, own, interface)`, as `xmpp_event` and `web_event` do today, followed by `answered()` and, when it says `at_once`, `pass_changes()`: the gateway reports what a request did to a dialog at once, the pages hear of it with the next turn, and the order of what each sends stays what it is today.

`Request::Xmpp` is offered to the modules through `xmpp()`; when none answers, the bot refuses with today's text, "there is no XMPP gateway: the config has no `[xmpp]` table". That stays true in a build without the gateway, because such a build refuses a config that has the table.

The names `web` and `xmpp` remain known to `russel-core` as words — the `Interface` that `payments.perms` names and the `xmpp` command — but none of their code does.

*Alternatives:* make `Bot` generic over its two front ends, or keep the fields and put `#[cfg(feature)]` around them in `russel-core`. Rejected: the first spreads two type parameters over 1,850 lines for no gain; the second leaves `russel-core` depending on both crates, which is what the split is to end.

### 7. The `xmpp` command's vocabulary belongs to the control commands

`Channel` and `ObjectsMode` (the enums, their names and `named`) move from `xmpp::channels` to `russel-core::control`, beside `XmppRequest`, which carries them. `russel-xmpp` keeps `Channels`, the state. Parsing, `rslbot ctl --help` and the errors of a malformed `xmpp` command are thus the same in every build (spec `workspace-crates`, "A program without a module").

*Alternative:* each module parses its own commands. Rejected: help and argument errors come from the `ctl` client and from the startup script's check, which run without any module, and would differ between builds.

### 8. Config: plain data in `russel-core`, TOML in `russel-bot`

- `russel-core::config` keeps the types the bot runs from (`Config` without its `xmpp` and `web` fields, `Place`, `Sit`, `Source`, `Persist`, `PersistOverride`, `RlvPersist`, `LogPath`, `LogPaths`, `AutoreplyConfig`, `Secret`, the default constants). No `toml`, no `serde`.
- `russel-web` owns `WebConfig` and `russel-xmpp` owns `XmppConfig`, as plain structs.
- `russel-bot::config` holds `Raw`, `Config::load`/`parse` (now functions returning a `Loaded { config, web, xmpp, deprecated }`, the notes on deprecated keys being the file's and not the bot's), every check and every error text, and the 1,570 lines of config tests. The two table parsers are compiled with their feature; all the wording of config errors stays in one file, and the module crates need no TOML.
- Without a feature, the table's parser is replaced by a check for the key alone. The keys present without their module are collected and refused in one `ConfigError`, checked as soon as the file is read as TOML and before any other part of the config, so that the answer does not depend on what else is wrong:

  ```
  rslbot: russelbot.toml: the config has an `[xmpp]` table, but this rslbot is built without the `xmpp` module: remove the table, or use an rslbot built with `xmpp`
  ```

  With both: "has `[web]` and `[xmpp]` tables … without the `web` and `xmpp` modules: remove the tables, or use an rslbot built with them".

*Alternative:* leave TOML parsing in `russel-core` and hand the raw tables to the modules. Rejected: the proposal puts config reading in `russel-bot`, and the bot's logic has no need of a file format. The cost is in the tests, see Decision 10.

### 9. Putting the bot together

`run_bot` in `russel-bot` keeps today's order: load the config, open the logs, listen on the control socket, start the web module (which listens at once; a refused address is still the config error `` `web.listen` ``), install the signal handler, make the bot with its modules, start payments, run the head of the startup script, `start()` the modules (the gateway connects), run the loop, flush, `stop()` the modules.

Two pieces of `main.rs` that read a module's settings move with it: the warning that `web` may pay while `[web]` has no `password` is written by `russel-bot` under the `web` feature, and whether the hub keeps transactions (`allow_money`) is given to the web module when it is made.

### 10. Tests

- `russel-protocol` and `russel-core` each get a Cargo feature `testing`. What other crates' tests use is gathered in modules named `testing` (`bot::testing`, `commands::testing`, `config::testing`, and those of `dialogs`, `groups`, `grouplog` and the protocol's `profile`), compiled for tests and with the feature. Helpers that another crate's tests use change from `#[cfg(test)]` to `#[cfg(any(test, feature = "testing"))]` and become `pub`: `udp::messages::testing`; in `russel-core` the `FakeGrid` and `Call` of `commands`, the builders of `dialogs`, `groups` and `grouplog`, `Logs::none`, the `world` and `grid` seams of `Bot` and its test rig helpers (`bot`, `command`, `ok`, `refused`, ...). Helpers used within one crate stay `#[cfg(test)]`.
- The crates above enable the feature in `[dev-dependencies]` only; `russel-core`'s `testing` turns on `russel-protocol`'s. With resolver 2 a plain `cargo build` does not compile them in.
- `main.rs`'s `mod gateway` (21 tests) moves to `russel-xmpp` and `mod web_interface` (16 tests) to `russel-web`, each beside the fakes it uses (`conn::tests::Fake`, `web::tests`). They reach their module inside the bot through a `testing`-only accessor that downcasts it.
- The bot's tests build their config from TOML through one helper, `full(more)`, at about 60 places with nine distinct texts. In `russel-core` it returns the `Config` struct directly and the variants set fields (`rlv`, `persist`, `rlv_persist`, `persist_override`). Tests that are about reading the file (`open_logs` errors by key, the placement the config describes) move to `russel-bot`.
- The refusal of Decision 8 is tested in `russel-bot` under `#[cfg(not(feature = ...))]`, so the test suite is run for all four feature combinations.

### 11. An example keeps the standalone claim honest

`crates/russel-protocol/examples/hear.rs`: logs an avatar in from command-line arguments, drives one `Session<RealNet>` from a `Receiver<NetEvent>` and prints the local chat until interrupted. It is the only code in the workspace that uses the library without the bot, so `cargo build --examples` fails when the library starts to need something of the bot's.

### 12. Untangle first, move second

The seams (Decisions 3 to 8) are made inside the one crate, where each is an ordinary refactoring with the whole test suite behind it. Only then are the files moved, bottom-up, with `git mv` so that history follows them. A move that fails to compile then points at a dependency that was missed, not at a design question.

## Risks / Trade-offs

- [A behaviour slips during a "pure" restructuring] → no test is deleted or weakened; the full suite runs after every step; at the end the default build is run on the test rig (OpenSim, Prosody, a browser) through login, chat, a dialog, a payment refusal, XMPP and web.
- [`pub(crate)` items become `pub`, widening what each crate shows] → accepted for crates that are not published; the `testing` features keep test helpers out of normal builds.
- [`russel-protocol` writes to stderr in the bot's log format and holds `escape`, which a library user may not want] → accepted and written down as a non-goal; both are small and can be replaced later without touching the crate boundaries.
- [`Box<dyn Any>` events are checked at run time] → each module sends one event type through one `Port`; a failed downcast is logged and dropped, and the moved gateway and web tests cover the path.
- [Taking the modules out of the bot during a call hides them from that call] → no module call needs another module; `View` offers nothing of the modules.
- [Feature combinations rot when only the default is built] → the verification commands build, lint and test all four combinations; the README names them.
- [The order of calls to the gateway and the hub changes subtly when they become one loop] → the order of today (XMPP, then web) is the order of the `modules` vector, and the tests that assert on stanzas and stream events move unchanged.
- [`cargo test` rebuilds `russel-core` with `testing` on after a plain `cargo build`] → a one-time cost per profile; accepted.

## Migration Plan

Nothing is deployed or published, and no file the bot reads or writes changes. Operators rebuild with `cargo build --release` and find the binary where it was. The work lands as a series of commits on master, each building and passing its tests, so any step can be reverted on its own; until the files move (tasks group 7) the tree is still one crate.
