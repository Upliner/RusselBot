# Tasks

## 1. The handler interface (`russel-core`)

- [x] 1.1 Run `cargo test --workspace` before anything is changed and write the number of tests it runs at the end of this line, for 6.1 (the sources have 1711 `#[test]` attributes when this was planned); verify that the number is here: **1704** (1703 passed, 1 ignored; 124 in `russel-bot`, 986 in `russel-core`, 382 in `russel-protocol`, 89 and 123 in the two modules)
- [x] 1.2 `handler.rs`: the trait `Handler` as `design.md` gives it, `Job` moved here from `handlers.rs`, and `Set` with `fire`, `next`, `command` and `take_log` in the handlers' order; exported from `lib.rs`; verify with `cargo build -p russel-core`
- [x] 1.3 A recording handler under the `testing` feature: it wants the names it is given, keeps the events it is handed, gives out the `Job`s it is told to and keeps their answers, and answers the commands it is told to own; verify with tests of `Set` for the scenarios of `bot-handlers` "The events a handler is handed" (two handlers in order, an event not wanted) and for `next` and `command` taking the first handler that gives something
- [x] 1.4 `control.rs`: `Handlers::changes` becomes `HandlerRequest::changes`; verify that the tests of `control.rs` and `handlers.rs` pass

## 2. Typed events (`russel-core/src/events.rs`)

- [x] 2.1 Structs for `Avatar`, `Object`, `Group`, `System`, the enums `Sender` and `Owner`, the structs `Im` and `SentIm`, and `Event` as an enum with `name()`, `time()` and `record()`; `events::im` and `events::sent_im` return it, and `record()` builds the tree with the `Value` constructors that exist; verify that every test of `events.rs` passes reading its fields through `record()`, and add one for the scenario "Fields of an instant message" of `bot-handlers` "The event as a handler gets it" that reads the typed event
- [x] 2.2 `handlers.rs`, still in core: take the record of an event when it fires and keep it where the `Event` is kept today (the filter, the waiting firings, the firing being carried out); verify that the 56 tests of `handlers/tests.rs` pass unchanged

## 3. The bot goes through the set (`russel-core/src/bot.rs`)

- [x] 3.1 `Handlers` implements `Handler`: `wants` for a name an active handler's event covers, `fire`, `next`, `take_log`, and `command` for `Request::Handler`; `Bot::new` takes `handlers: Vec<Box<dyn Handler>>` after the modules and keeps a `Set`; `Bot::im_received`, `record_sent`, `service_handlers` and `handler_job` go through it; every caller of `Bot::new` in the workspace passes the scripted handlers; verify that `cargo test --workspace` passes
- [x] 3.2 `Bot::carry_out`: the arms for `Request::Handler` and `Request::Autoreply` ask the set, passing `Origin::Page` for a module's own request and `Origin::Operator` otherwise, keep their operator log lines, and refuse a command no handler answers with an error naming it; verify with a bot test for the scenario "A bot without handlers" of `bot-handlers` "The handlers of a bot", and one with the recording handler for "Commands a handler answers" that checks the origin it was told
- [x] 3.3 The `autoreply` short form (`autoreply_form`, `autoreply_set_up`, `autoreply_status`, `AUTOREPLY`) leaves `Bot` and becomes what the scripted handlers answer `Request::Autoreply` with; the scripted handlers are made from the config and carry the `[autoreply]` table out then, with the log line `Bot::new` writes today when it fails; verify that every autoreply test of `bot.rs` passes unchanged
- [x] 3.4 `Bot::handler_job` drops the flag a movement command sets (`Commands::take_manual`) after carrying the command out; verify with a bot test in which the recording handler gives `stand`, the operator then runs a command that moves nothing, and the bot is still holding its placement
- [x] 3.5 Bot tests with the recording handler for the scenarios of `bot-handlers` "Commands of a handler" (a command and its answer, a refused command, the override left alone) and "What a handler writes to the operator log"; verify with `cargo test -p russel-core`

## 4. The `russel-handlers` crate

- [x] 4.1 `crates/russel-handlers` with its `Cargo.toml` (depends on `russel-core`, `russel-protocol` and `uuid`; `russel-core` with `testing` as a dev-dependency), the entry in the workspace's dependencies, and `all(&Config) -> Vec<Box<dyn Handler>>`; verify with `cargo build -p russel-handlers`
- [x] 4.2 Move `handlers.rs` and `handlers/tests.rs` to `russel-handlers/src/scripted.rs` and its tests, with the short form of 3.3; `russel-core` loses the module `handlers`, and what the scripted handlers use of `events.rs`, `startup.rs`, `autoreply.rs` and `control.rs` is public; verify that `cargo test -p russel-handlers` runs the 56 moved tests and that `cargo tree -p russel-core` does not list `russel-handlers`
- [x] 4.3 Core's `bot::testing`: `bot_with(config, handlers)` beside `bot(config)`, and what the moved tests call made reachable (`avatars_found`, `names_resolved`, `drop_session`, `startup_head`, `take_handler_lines`, and whether the bot holds its placement); verify with `cargo build -p russel-core --features testing`
- [x] 4.4 Move the bot tests of the scripted handlers and of autoreply from `bot.rs` to `russel-handlers/src/bot_tests.rs`, as `design.md`, "Tests", lists them; split the two `recvim` tests so that what RLV does stays in core; add one for the scenario "State is not for the handler command" of `bot-events` "Event names"; verify that no `#[test]` that left `russel-core` is missing from `russel-handlers`, by comparing the names
- [x] 4.5 `russel-bot`: depend on `russel-handlers` without a feature and make the bot with `russel_handlers::all(&config)`; verify with `cargo build -p russel-bot --no-default-features`, with `--features web` and with `--features xmpp`
- [x] 4.6 `russel-web` and `russel-xmpp`: `russel-handlers` as a dev-dependency, and their `bot_tests.rs` make the bot with `russel_handlers::all`; verify that `cargo test -p russel-web -p russel-xmpp` passes and that `cargo tree -p russel-web -e normal` and `cargo tree -p russel-xmpp -e normal` do not list `russel-handlers`
- [x] 4.7 README, "Building": `russel-handlers` in the table of crates, `russel-core`'s row without the event handlers and autoreply, and the sentence on what depends on what; verify that the table has six rows and that the sentence agrees with `workspace-crates` "What each crate depends on"

## 5. The `state` event

- [x] 5.1 `russel-protocol`: `Session::raw_position()`, the position the simulator last reported for the avatar; verify with session tests that it equals the position while the avatar stands, is the place on the seat while it sits, and has no value after a teleport until the next report
- [x] 5.2 `events.rs`: `AvatarState`, `SitKind`, `StateChange`, `Event::State` with the name `state` and no record, and a function that makes an `AvatarState` from plain values (region, position, reported position, whether the seat is placed, how the avatar sits, the seat's name); verify with tests for the scenarios of `bot-events` "Avatar state" and "State of a seated avatar"
- [x] 5.3 `bot.rs`: keep the state of the last look, build it after the session's events are taken in `Bot::service_session`, also when there is no session, and fire `state` when it differs; the test stand-in for the avatar's surroundings gives the values the state needs; verify with bot tests using the recording handler for every scenario of `bot-events` "State event", "No state outside a region" and "What changes the state"
- [x] 5.4 `docs/objects.md`: `AvatarState`, `Vector` and `Sitting`; `Avatar.state` and when it is null; `Avatar.online` marked as for later changes; `$nearby.avatars` and when it is null; `$nearby.objects` reserved; the "Built" and "Not built" lists; all as `design.md`, "What the docs say", has it; verify that each point of that section is in the document and that nothing it marks as built is missing from `bot-events`
- [x] 5.5 `docs/events.md`: `state` in the list of names and under "The avatar and its session", that it fires on every change of position, rule 5 with its exceptions, the "Built" list and the three changes under "The changes"; verify the same way against `design.md` and `bot-events`

## 6. End to end

- [x] 6.1 Run `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-pluggable-handlers --strict`; verify that all pass and that the default build runs the number of tests of 1.1 plus the new ones
- [x] 6.2 On the rig, with the new build: the items of "Event handlers" and of "Autoreplies" in `docs/test-rig.md` run again and give the same answers and the same operator log lines; `rslbot ctl handler x event state` is refused with the list of events; the same `handler list` and autoreply answer from an `rslbot` built with `--no-default-features`; verify by comparing with the recorded results
- [x] 6.3 `docs/test-rig.md`: a section for this change with the rows of 6.1 and 6.2 and what the rig cannot show (the `state` event, which nothing an operator can run subscribes to yet); verify that every row has its result

## Workflow follow-up

- Archive the change once it is reviewed, so that `bot-handlers` becomes a main spec and the two deltas are merged.
- The next change makes the placement a handler; `design.md`, "Reserved for the next two changes", is where it starts.
