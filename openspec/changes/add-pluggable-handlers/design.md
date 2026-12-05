# Design

## Context

See `proposal.md` for the motivation. What is there today:

- `russel-core/src/handlers.rs` keeps the scripted handlers (`Handlers`). The bot calls `Handlers::fire(&Event)` in two places (`Bot::im_received`, `Bot::record_sent`) and then pulls commands out with `Handlers::next(now) -> Option<Job>` (`Bot::service_handlers`). A `Job` is a `control::Request` and the channel its answer goes to; the bot carries it out as `Origin::Handler` (`Bot::handler_job`), and the handlers read the answer from the channel the next time they are asked.
- `russel-core/src/events.rs` describes events as records: a static table of six names (`EVENTS`), and an `Event` that is a name and a tree of `Value`s built by `events::im` and `events::sent_im`.
- The `autoreply` command is a short form in `Bot` (`autoreply_form`, `autoreply_set_up`, `autoreply_status`) that runs `handler` commands on the handler `autoreply`. `Bot::new` runs it for the deprecated `[autoreply]` table.
- A module (`module::Module`) is how the XMPP gateway and the web interface plug in: `russel-bot` builds them and hands them to `Bot::new`. A module answers a command of its own through `Module::xmpp`.
- The session changes the avatar's position without telling anyone: `Session::moved` and `update_position` raise no `SessionEvent`. The position the simulator reported, before it is worked out from the seat, is the private `Sim::own_offset`.

Constraints:

- `workspace-crates` lets `russel-core` depend on `russel-protocol` only, so the handlers' crate has to sit above core.
- The tests of `russel-web` and `russel-xmpp` build a bot with `Bot::new` and run `handler` and `autoreply` commands through it.
- This is the first of three changes. The second makes the placement a handler and the third auto-accept. The interface is designed against all three and built only as far as this change uses it.

## Goals / Non-Goals

**Goals:**

- One interface a handler written in Rust implements, and one place in the bot that hands events to the handlers and carries out what they ask.
- The scripted handlers as the first handler behind that interface, in a crate of their own, with no change an operator can see.
- The `state` event, fired and tested, with nothing subscribing to it yet.
- The interface's later needs written down here, so that the next two changes extend it and do not reshape it.

**Non-Goals:**

- Moving `persist`, `home`, the reconciler or `perms autoaccept`. Their code is not touched.
- Opening `state` to the `handler` command: it needs `float`, a vector, a new enum and a record in the type table of `events.rs`, and comparisons of numbers to be of use.
- `$me`, `$nearby`, `Avatar.state` and `Avatar.online` as values a filter can read. They are written into the docs as design.
- Any event beyond `state`.

## Decisions

### The interface: `russel_core::handler::Handler`

A new module `handler.rs` in core holds the trait, `Job` (moved from `handlers.rs`) and the set of handlers the bot keeps.

```rust
pub trait Handler {
    /// For the operator log and for errors.
    fn name(&self) -> &'static str;
    /// Whether the handler is handed the event of this full name.
    fn wants(&self, event: &str) -> bool;
    fn fire(&mut self, event: &Event, now: Instant);
    /// The next command the bot is to carry out as this handler's.
    fn next(&mut self, now: Instant) -> Option<Job>;
    /// A control command of the handler's own: `None` for any other.
    fn command(&mut self, request: &Request, origin: Origin, now: Instant) -> Option<Result<String, String>>;
    /// Lines for the operator log since this was last asked.
    fn take_log(&mut self) -> Vec<String>;
}
```

It keeps the pull model the bot has: `fire` only takes note, `next` is asked until it gives nothing, and an answer comes back over the channel in the `Job`. `Bot::service_handlers` and `Bot::handler_job` stay as they are and go through the set.

Alternative considered: a context handed to `fire` that the handler sends commands into. Refused: the bot carries a command out with `&mut self`, so a handler called from inside the bot cannot have it carried out at once anyway, and the pull loop already exists and is tested.

`wants` takes a name and not a list, because the scripted handlers' subscriptions change with every `handler NAME event` command.

### The set of handlers and their order

`Bot::new` takes `handlers: Vec<Box<dyn Handler>>` after its modules. The bot keeps them in a `handler::Set` in that order:

- `Set::fire(&Event)` hands the event to every handler whose `wants` holds, in order.
- `Set::next(now)` asks the handlers in order and returns the first `Job`.
- `Set::command(&Request, origin, now)` asks them in order and returns the first answer that is not `None`.
- `Set::take_log()` gathers the lines in order.

The scripted handlers keep the order among themselves that they have today.

### `russel-handlers` sits above core and is part of every build

The crate depends on `russel-core` and `russel-protocol`. `russel-bot` depends on it without a feature and calls `russel_handlers::all(&Config) -> Vec<Box<dyn Handler>>`, which is the one place that says which handlers a bot has and in what order. In this change it returns the scripted handlers alone.

It is no feature because `handler` and `autoreply` are specified to behave the same in every build (`workspace-crates`, "A program without a module"), and because the next change puts the placement here, which is what the program is for.

`russel-web` and `russel-xmpp` get `russel-handlers` as a dev-dependency: their tests run `handler` and `autoreply` through a bot, and call `russel_handlers::all` to make it. Alternative considered: moving those tests to `russel-bot`. Refused: they use the rigs of the two crates, which are private to them.

### Events are typed, and the record is made from them

`events::Event` becomes an enum with one variant for each event, each holding a plain struct:

```rust
pub enum Event {
    Im(Im),          // im:avatar, im:object, im:system
    SentIm(SentIm),  // sent:im
    State(StateChange),
}
impl Event {
    pub fn name(&self) -> &'static str;
    pub fn time(&self) -> u64;
    /// What a filter reads; `None` for an event the `handler` command
    /// does not accept.
    pub fn record(&self) -> Option<Record>;
}
```

`Avatar`, `Object`, `Group`, `System` and `Sender` become structs and an enum of their own, and the `Value` constructors that exist (`Value::avatar`, `Value::object`, ...) are what `record()` builds the tree with. `events::im` and `events::sent_im` return the typed event. `EVENTS`, `EventDef::resolve`, `Type`, `Value`, `Key`, `read`, `equal` and `covers` stay in core and stay as they are: the tests of `events.rs` on fields and types go through `record()`.

The scripted handlers call `record()` when an event fires and keep the record for the filter, the pause key and the action, as they keep the `Event` today.

Alternative considered: keeping the record as the event and attaching a typed payload for `state` only. Refused: the next two changes need typed `request` events too, and two kinds of event would stay for good.

### The scripted handlers and `autoreply` move as one handler

`handlers.rs` and `handlers/tests.rs` move to `russel-handlers/src/scripted.rs` and its tests. `Handlers` implements `Handler`:

- `wants` holds for a name that an active scripted handler's event covers.
- `command` answers `Request::Handler` and `Request::Autoreply`. The short form (`autoreply_form`, `autoreply_set_up`, `autoreply_status`, the constant `AUTOREPLY`) moves out of `Bot` into the crate, beside the handlers it steers.
- The deprecated `[autoreply]` table is carried out when the scripted handlers are made from the config, with the log line `Bot::new` writes today when it fails.

What stays in core, since others use it: `autoreply.rs` (the duration form and `check_message`, which `russel-bot`'s config reading uses), `control.rs` with `HandlerRequest`, `HandlerForm` and `AutoreplyRequest`, and `startup.rs`. `Handlers::changes` becomes a method of `HandlerRequest` in `control.rs`, so that the bot can write its `control:` line without knowing the scripted handlers.

`Bot::carry_out` keeps the two arms for `Request::Handler` and `Request::Autoreply`, with their log lines, and asks the set where it asks `self.handlers` today. The origin it passes is the one it works out for other commands (`Page` for a module's own request, otherwise `Operator`; these two commands are never the exempt one). When no handler answers, the command is refused with a text that names the command; a bot made by `russel-bot` always has one that does.

### The `state` event

`StateChange` holds `time`, `state: Option<AvatarState>` and `old: Option<AvatarState>`.

```rust
pub struct AvatarState {
    pub region: String,
    pub position: Option<Vector3>,
    pub raw: Option<Vector3>,
    pub sitting: SitKind,        // Object, Ground, None
    pub seat: Option<Object>,
}
```

The enum is named `SitKind` in the code, since `russel_protocol::surroundings::Sitting` is in use all over core for what the session tells; the docs call the type `Sitting`.

- **Where it comes from.** `Bot::service_session` builds the state after the session's events are taken, compares it with the one the bot kept, and fires when they differ. Several updates of the simulator within one pass make one event. The comparison is exact; there is no threshold. Alternative considered: a `SessionEvent` for every update. Refused: it would fire once for each datagram, and the bot needs the state as a whole in any case.
- **No state.** It is `None` while there is no session or the avatar has not entered a region. A login fires with `old` as `None`, a lost session with `state` as `None`. The pass that finds the session gone fires it, so `service_session` no longer returns before this point when there is no session.
- **`position`** is `Session::position()`, and `None` while the avatar sits on an object whose place is not known yet (`!Session::seat_frame_known()`): until then the session still holds the position from before the sit, which would be handed out as true.
- **`raw`** is a new `Session::raw_position()` that gives `Sim::own_offset`. The session forgets it at times (after a teleport, on a new seat), so it is optional.
- **`sitting` and `seat`** come from `Session::sitting()`: `Object(uuid)` and `Unnamed` are `sitting` as `Object` with a seat, the seat's `uuid` absent for `Unnamed`; `Ground` and `Standing` have no seat. The seat's name is `Session::seat_name()`, empty until the simulator has told it.
- **Not open to scripts.** `state` gets no entry in `EVENTS` and `record()` gives `None` for it, so `handler NAME event state` is refused with the list of events as it is today, and the scripted handlers never want it.
- **Rule 5 of `docs/events.md`** ("not the handlers' own doing") does not hold a `state` event back: it says what is, not what was done. In this change no handler's command can change the state, so nothing has to be built for it.

In tests the bot has no session. The state is built by a function of plain values, tested by itself, and the bot's test stand-in for the avatar's surroundings (`persist::World`, kept in `Bot::world` under `testing`) gets the values it lacks, so that a test can move the avatar and see the event.

### A handler's command leaves the placement mode alone

`Commands` sets `went_manual` in `stand`, `sit`, `tp` and the commands that accept a teleport, whoever gave the command, and the bot acts on it after an operator's command (`Bot::follow_commands`). `Bot::handler_job` never looks at it, so a handler's `stand` would put the bot into manual mode at the operator's next command. Nothing can do that today, since a scripted action may only use `im`, but a handler written in Rust can give any command, and `event-handlers` says a handler's command does not change the placement mode.

`Bot::handler_job` therefore drops the flag after it has carried the command out (`Commands::take_manual`, with the result thrown away). What `last_cmd` stands for (`last_tp`, `last_sit`) is still set by a handler's command; that is left to the placement change, which is the first to give such commands.

### Tests

- The 56 tests of `handlers/tests.rs` move with the file.
- The tests in `bot.rs` that drive the scripted handlers or `autoreply` through a bot move to `russel-handlers/src/bot_tests.rs`: from `an_instant_message_is_answered_once_within_the_pause` to `autoreply_changed_as_a_handler_answers_whom_its_filter_lets_through`, and `a_line_of_group_chat_gets_no_autoreply_and_changes_no_pause`. The two about `recvim` (`recvim_hides_a_message_and_rlv_answers_it`, `recvim_answers_whether_autoreply_is_on_or_not`) are split: what RLV does stays in core, what autoreply does goes.
- Core's `bot::testing` makes what they call reachable: `Bot::avatars_found`, `names_resolved`, `drop_session`, `startup_head`, `take_handler_lines`, and whether the bot holds or is in manual mode. `testing::bot(config)` keeps making a bot with no handlers; a `testing::bot_with(config, handlers)` makes one with.
- Core gets a recording handler under `testing`: it wants the names it is given, keeps the events it is handed, and gives out the `Job`s it is told to. The tests of the set, of owned commands and of `state` use it.

### Reserved for the next two changes

Not built now. Written down so that this change's interface does not stand in their way:

| Need | Shape | Change |
|---|---|---|
| Backoff timers | `fn deadline(&self) -> Option<Instant>`, which the main loop wakes for | Placement |
| Whether RLV would hold a step back | A view handed to `fire` and `next` that answers as `rlv::own_step` does; the handler asks before it gives the command | Placement |
| A step exempt from RLV, or from one sender's restrictions | A standing on `Job` that only a handler written in Rust can set; the scripted handlers always give the plain one | Placement |
| The operator moved the avatar | An event for a movement command that was carried out, with `by` as `sent` has. `Commands` stops setting `last_tp` and `last_sit` for `Origin::Handler` | Placement |
| Telling the bot "placed", the placement mode and the held placement | `next` returns either a command or an event to raise; core subscribes like any handler | Placement |
| `request` events | Typed events fired where `Commands::decide` is called; the kinds RLV grants are left out of what is to be decided | Auto-accept |

Decided with these: login, its backoff and the fatal exit stay in core; a handler written in Rust may raise events and a scripted one may not; an event a handler raises goes to every subscriber.

### What the docs say

`docs/objects.md`:

- `AvatarState` with the fields above; `Vector` as a record of `x`, `y`, `z`; the enum `Sitting` with `object`, `ground`, `none`.
- `Avatar.state`, an `AvatarState?`. For `$me` it is present whenever the avatar is in a region and null otherwise. For another avatar it is present once the simulator has described that avatar, and null while only the simulator's list of the avatars in the region knows it, and null for an avatar RLV hides. A seated other avatar's `position` is where its seat's root is.
- `Avatar.online`, a `bool?`, marked as for later changes: true for an avatar the simulator lists in the region (unless RLV hides who it is), what the friend list says for a friend who lets the avatar see it, null otherwise. `$me.online` is true while there is a session and false otherwise, never null. A profile the grid marked online is no evidence for it.
- `$nearby.avatars`, a `list<Avatar>` of all avatars in the region; null until the simulator's first list has come, under `shownearby`, and whenever RLV hides any avatar's name. `$nearby.objects` is reserved.
- The "Built" and "Not built" lists at the top say that `AvatarState` is built as far as the `state` event carries it, for handlers written in Rust.

`docs/events.md`:

- `state` in the list of names and under "The avatar and its session": its two fields, when it fires, and that it fires on every change of position, so a scripted handler made for it would need a rate limit of its own.
- Rule 5 restated with its exceptions as they will be: `sent` and the movement event say whose doing it was, `state` always fires, and an event a handler written in Rust raises goes to every subscriber.
- The "Built" list names `state` for handlers written in Rust; "The changes" names the three changes.

## Risks / Trade-offs

- [The interface is shaped before its hardest client exists] → The table above is written against what the placement needs, from the code that holds it today; the placement is the next change, while the interface has one client and is cheap to change.
- [Moving some forty tests between crates loses one on the way] → Count the tests of the workspace before and after: every `#[test]` that left `russel-core` is in `russel-handlers`, and `cargo test` runs the same number plus the new ones.
- [`state` fires several times a second while the avatar moves, with no subscriber] → Building the state and comparing it is a few copies and compares once per pass of the main loop, with no allocation beyond the region's and the seat's name.
- [A dev-dependency from the modules' crates on `russel-handlers` blurs the rule that they know only core] → `workspace-crates` says it is for tests only, and its scenarios check the dependencies the program is built with.
- [`record()` for `im` and `sent:im` drifts from the typed structs] → The existing tests of `events.rs` read every field through `record()`.

## Migration Plan

Nothing for an operator: no config key, command, answer or log line changes. The change is one commit series on `master`; going back is reverting it.
