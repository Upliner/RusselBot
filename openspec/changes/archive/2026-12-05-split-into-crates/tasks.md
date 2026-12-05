# Tasks

Groups 1 to 6 change the one crate in place; the files move in group 7. After every task `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test` are clean, and the number of tests run is not below the baseline of 1.1.

## 1. Baseline

- [x] 1.1 Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test` on the untouched tree and note the number of tests passed, as the figure later tasks compare against; verify all three are clean.

## 2. The protocol's own events and login values

- [x] 2.1 Add `NetEvent` (the grid variants of `net::Event`) and `Sink` with `Sink::channel` in `net.rs`, and make `net::Event` carry them as `Net(NetEvent)` with `From<NetEvent>`; verify the bot's `handle` matches on the new shape and `cargo test` passes.
- [x] 2.2 Make `RealNet`, `names::spawn`, `names::spawn_search`, `profile::spawn`, `inventory::spawn`, `caps::spawn_take_up` and `caps::spawn_experience_names` take a `Sink` instead of `Sender<Event>`; verify `grep -n 'net::Event' src/{caps,names,profile,inventory,session}.rs` finds nothing outside tests.
- [x] 2.3 Add `login::Credentials`, make `login::request_xml` and `login::login` take it instead of `&Config`, and move `hash_password` from `config.rs` to `login.rs`; verify `login.rs` no longer uses `crate::config` and its tests build their request without parsing a config.

## 3. Dividing the modules the session leans on

- [x] 3.1 Move `avatars::Seen`, `scan::Sighting`, `dialogs::Received`, `persist::Location` and `reconciler::same_region` into a small module beside the session, `surroundings.rs`, re-exported from their old modules; verify `session.rs` and `login.rs` no longer use `crate::{avatars, scan, dialogs, persist, reconciler}`.
- [x] 3.2 Move `groups::Membership`, `groups::Profile`, the power constants and the reading of a group notice's bucket (`grouplog::notice`) to `udp/messages.rs`, re-exported from `groups` and `grouplog`; verify `udp/messages.rs`, `caps.rs` and `session.rs` no longer use `crate::groups`.
- [x] 3.3 Move `impl World for Session<N>` from `session.rs` to `persist.rs`, as a delegation to methods of the session's own (`here`, `sitting`, `region_of`) so that their tests stay with the session, `Sitting` going down to `surroundings.rs`; verify it compiles against the session's public methods only and `session.rs` no longer names `World` or `persist`.
- [x] 3.4 Split `profile::text` and `Friends::listing` off as functions of new modules `profile_text` and `friends_list` (to become `russel-core`'s `profile` and `friends`), giving `Friends` the public accessors the listing needs; verify `profile.rs` and `friends.rs` no longer use `crate::escape` and the tests of both listings pass unchanged.
- [x] 3.5 Verify the protocol set is closed: `grep -nE 'crate::[a-z_]+' ` over `udp/`, `xml.rs`, `caps.rs`, `login.rs`, `session.rs`, `net.rs`, `names.rs`, `profile.rs`, `inventory.rs`, `friends.rs`, `log.rs`, `escape.rs` and `surroundings.rs`, test modules included, names only modules of that same set.

## 4. The module interface

- [x] 4.1 Add `module.rs` with `Module`, `View`, `Asked`, `Change` and `Port` as in design.md Decision 6, and `Event::Module { from, event }` in place of `Event::Xmpp` and `Event::Web`; verify it compiles with nothing implementing it yet besides a test double whose calls a unit test records.
- [x] 4.2 Move `Channel` and `ObjectsMode` from `xmpp/channels.rs` to `control.rs`; verify `control.rs` no longer uses `crate::xmpp` and the `xmpp` command's parsing tests pass unchanged.
- [x] 4.3 Implement `Module` for the XMPP gateway in `xmpp/` (record, group message, dialog changes, groups, presence on `turn`, its events through a `Port`, `answered`, the `xmpp` request with its log lines, start and stop); verify with unit tests in `xmpp/` that drive it through the trait alone.
- [x] 4.4 Implement `Module` for the web interface in `web/`, owning both the listener and the hub (records, transactions, group messages, the three "changed" words, status on `turn` only while a page is open, `Command` and `Subscribe` events, stop closing the streams and the listener); verify with unit tests in `web/` that drive it through the trait alone.
- [x] 4.5 Replace the `xmpp` and `web` fields of `Bot` with `modules: Vec<Box<dyn Module>>` passed to `Bot::new`, implement `View` for `Bot`, and turn every gateway and hub call into a call through the trait in today's order; verify `grep -nE '\b(xmpp|web)::' src/main.rs` matches only where `run_bot` and the tests build the modules, and all 155 tests of `main.rs` pass.

## 5. Config as plain data

- [x] 5.1 Move `XmppConfig` to `xmpp/` and `WebConfig` to `web/`, drop the `xmpp` and `web` fields from `Config`, and make loading return `Loaded { config, web, xmpp }`; verify `run_bot` builds the modules from `Loaded` and the config tests for both tables pass against it.
- [x] 5.2 Split `config.rs` into the types the bot runs from (`config.rs`) and the TOML reading with its checks, error texts and tests (`config_file.rs`); verify `config.rs` uses neither `toml` nor `serde` and no module other than `main.rs` uses `config_file`.
- [x] 5.3 Move the "`web` may pay and `[web]` has no `password`" warning and the `allow_money` decision out of `Bot` into `run_bot`, which gives them to the web module when it makes it; verify the payments start-line tests and the transactions-on-the-stream tests pass.
- [x] 5.4 Make the bot's tests build their `Config` without TOML: `full()` returns the struct and its variants set fields; verify `grep -n 'Config::parse\|config_file' ` over the bot's tests finds only the tests that are about reading the file, which are gathered in one test module of their own.

## 6. The bot out of `main.rs`

- [x] 6.1 Move `Bot`, its `impl`, `Live`, `Inventory`, `Lookups`, `run_loop`, the free functions they use and their tests to `bot.rs`, leaving the command line, `USAGE`, `hash_command`, the signal handler, `run_bot` and the file-reading tests in `main.rs`; verify `main.rs` is under 400 lines without its tests and the test count is unchanged.
- [x] 6.2 Move `mod gateway` (21 tests) into `xmpp/` and `mod web_interface` (16 tests) into `web/`, making every helper of the bot's tests they use `pub(crate)` and reaching the module inside the bot through a test-only downcasting accessor; verify both sets pass from their new place.
- [x] 6.3 Verify the layering by grep, test modules left out: nothing destined for `russel-core` (design.md Decision 2) uses `crate::xmpp`, `crate::web` or `crate::config_file`; `xmpp/` and `web/` do not use each other.

## 7. The workspace

- [x] 7.1 Turn the root `Cargo.toml` into a virtual workspace (`members = ["crates/*"]`, `resolver = "2"`, `[workspace.package]`, `[workspace.dependencies]` at today's versions) and create `crates/russel-protocol`: `git mv` its modules, add the `testing` feature for `udp::messages::testing`, and list `ureq`, `uuid`, `roxmltree` and `md-5`; verify `cargo test -p russel-protocol` passes and `cargo tree -p russel-protocol` lists no other workspace crate.
- [x] 7.2 Create `crates/russel-core` with the modules of design.md Decision 2 (`profile_text` and `friends_list` becoming `profile` and `friends`), re-exporting `info!`, `debug!` and the divided types under their old paths, and add its `testing` feature for the helpers of Decision 10; verify `cargo test -p russel-core` passes and `cargo tree -p russel-core` lists `russel-protocol` and none of the other three.
- [x] 7.3 Create `crates/russel-xmpp` and `crates/russel-web` (with `assets/`), each depending on `russel-core` and `russel-protocol` and enabling `testing` in `[dev-dependencies]` only; verify `cargo test -p russel-xmpp -p russel-web` passes, including the tests moved in 6.2, and neither crate lists the other in `cargo tree`.
- [x] 7.4 Create `crates/russel-bot` with the binary `rslbot`, `main.rs` and the TOML reading as `config.rs`, depending on all four and on `toml`, `serde`, `ctrlc` and `rpassword`; delete the root `src/`; verify `cargo build --release` leaves `target/release/rslbot`, `cargo run -- --help` prints the usage, and `cargo test` at the root runs at least the baseline number of tests.
- [x] 7.5 Update `README.md` (the build section: the workspace, where each crate is and what it is for) and the commands `docs/test-rig.md` quotes; verify every command the two files quote runs as written from the root.

## 8. Optional modules

- [x] 8.1 Add the features `web` and `xmpp` to `russel-bot`, both in `default`, each pulling its crate in as an optional dependency, and put `#[cfg(feature)]` around the two table parsers, the making of the two modules and the web payment warning; verify `cargo build -p russel-bot` succeeds with `--no-default-features`, with `--features web`, with `--features xmpp` (both with `--no-default-features`) and by default, and that `cargo tree -p russel-bot --no-default-features` lists neither module crate.
- [x] 8.2 Refuse a config that has the key of a module the program is built without, before any other check, with the error of design.md Decision 8 naming every such table; verify with tests under `#[cfg(not(feature = ...))]` for each scenario of spec `bot-config`, "Tables of modules the program is built without", run with `cargo test -p russel-bot` under all four feature combinations.
- [x] 8.3 Verify a build without modules by hand: `rslbot` built with `--no-default-features` exits with status 2 and the error on a config with `[xmpp]`, and with a config without the tables `rslbot ctl --help` prints the same text as a default build.
- [x] 8.4 Document the modules in `README.md`: the two features, how to build without one, and what such a build says to a config that has the table; verify the build commands in the section run as written.

## 9. The library on its own

- [x] 9.1 Add `crates/russel-protocol/examples/hear.rs`, which logs an avatar in from command-line arguments, drives one session from a `Receiver<NetEvent>` and prints the local chat it hears until interrupted; verify `cargo build -p russel-protocol --examples` succeeds and, against the test rig's OpenSim, that it logs in and prints a line said next to the avatar.
- [x] 9.2 Describe `russel-protocol` in a crate-level doc comment (what it offers, that it reads no config and writes no file, and the example); verify `cargo doc -p russel-protocol --no-deps` builds without warnings.

## 10. Integration

- [x] 10.1 Run `cargo fmt --check`, `cargo clippy --workspace --all-targets` and `cargo test --workspace` by default, and `cargo clippy -p russel-bot --all-targets` and `cargo test -p russel-bot` for the three other feature combinations; verify all are clean and the default test count is at least the baseline plus the tests this change added.
- [x] 10.2 Run the default build on the test rig (OpenSim, Prosody, a browser): login and sit, local chat and an IM in both directions, a script dialog answered from the control socket, `xmpp status` and a message through the gateway, the web page's stream and a command from it, a clean stop; verify each behaves as before the change.
- [x] 10.3 Record the checks of 8.3, 9.1 and 10.2 in `docs/test-rig.md` and run `openspec validate split-into-crates --strict`; verify it passes.

## Workflow follow-up

- Archive the change once the checks of group 10 are recorded.
