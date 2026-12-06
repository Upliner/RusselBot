# Design

## Context

See `proposal.md` for the motivation. The archived design of `add-pluggable-handlers` reserved shapes for this change under "Reserved for the next two changes"; this design builds them, and says where reading the code changed them.

What holds the placement today, all in `russel-core`:

- `persist::Book`: the held placement, what `last` remembers, and what the arguments of `persist` stand for.
- `reconciler::Reconciler`: one decision function and one memory for login, teleport and sit, with their backoffs.
- `Bot`, in `bot.rs`: `persist`, `persist_command`, `set_manual`, `go_manual`, `follow_commands`, `sync_goal`, `reconcile`, `held_back`, `owed_stand`, `in_place`, `apply_startup`, `startup_reached`, `hold_seat`, `after_forced`, and the fields `book`, `startup`, `startup_wait`, `follow`, `follow_seat`, `seat_sender`, `exempt_placement`, `stand_owed`, `held_step`, `held_stand`. The bot's own teleport and sit call the session directly (`start_teleport`, `start_sit`, `sit_ground`, `stand`).
- `Commands`: `went_manual`, set by every command that moves the avatar and taken by the bot after it (`take_manual`, twelve call sites of `Bot::follow_commands`), and `last_tp` and `last_sit` for `last_cmd`.
- `rlv::Follow`, and `Bot::rlv_force`, which turns a followed forced movement into persists.

What the first change left: `handler::Handler` with `wants`, `fire`, `next`, `command` and `take_log`; `handler::Set`; `Job` with a request and a reply channel; typed `events::Event` with `Im`, `SentIm` and `State`; `Bot::look_at_state`; `russel_handlers::all`.

## Goals / Non-Goals

**Goals:**

- Every placement decision in `russel-handlers`, acting through commands and events only.
- The decision rules, the backoffs and the persist logic moved, not rewritten: the same functions fed from other inputs.
- An operator sees the placement behave as `placement-persist`, `presence-reconciler` and `rlv-commands` say, but for the two changes the proposal names.

**Non-Goals:**

- Auto-accept, the `request` events, or any event not named here.
- `moved`, `placement`, `teleport:arrived` and `teleport:failed` for the `handler` command.
- A rewrite of the login.

## Decisions

### Where the line goes

| Stays in `russel-core` | Moves to `russel-handlers/src/placement/` |
|---|---|
| `reconciler.rs`, cut down to the login: rule 1 of "Converge on the desired state", the login backoff, refused logins, giving up | Rules 2 to 6, the teleport and sit backoffs, the three failed sits, the ground sit bookkeeping |
| `persist.rs`: `Location`, `SitState`, `Placement`, the parsers, `World` (config, `status` and tests use them) | `persist::Book`, and the bot's `persist` with what it resets |
| `rlv.rs`: the restrictions, `own_step`, `Verdict`, the force commands | `rlv::Follow`, `hold_seat`, `after_forced`, `seats_sought` |
| `startup::Script` and when its rest runs | `apply_startup`, `startup_reached`, `startup_due` |
| `Bot::status`, `status_text` | What they print of the placement, handed over in the `placement` event |

Core keeps a copy of the placement mode and the held placement, set from the config when the bot is made and replaced by every `placement` event. The login reads it where it reads `book.held()` and `is_manual()` today, and so does `status`. A bot made without handlers logs in as the config says and holds nothing by itself.

### The interface grows by four things

```rust
pub trait Handler {
    // as before, with a view on the three that act:
    fn fire(&mut self, event: &Event, view: &dyn View, now: Instant);
    fn next(&mut self, view: &dyn View, now: Instant) -> Option<Act>;
    fn command(&mut self, request: &Request, origin: Origin, view: &dyn View, now: Instant) -> Option<Result<String, String>>;
    /// When to be asked again though no event came. `None` by default.
    fn deadline(&self) -> Option<Instant> { None }
}

pub enum Act {
    Command(Job),
    Raise(Event),
    /// Look for an object the simulator has not described.
    Look(Uuid),
}

pub trait View {
    fn state(&self) -> Option<&AvatarState>;
    /// What RLV says of a step of the handler's own, as `rlv::own_step`.
    fn step(&self, step: &Step, standing: Standing) -> Verdict;
    /// The current region's name, if `object` has been learned in it.
    fn region_of(&self, object: Uuid) -> Option<String>;
    /// Whether a forced RLV movement is to be followed.
    fn follows(&self) -> bool;
}
```

- **`deadline`.** The main loop takes the earliest of the handlers' deadlines into its `wake`, beside the session's and the recorder's.
- **`View`.** `Bot` implements it. `Step` is `Teleport(Location)`, `Sit(Uuid)`, `SitGround` or `Stand`; the bot works out the distances `rlv::OwnStep` wants from the session, as `Bot::held_back` does today. `Verdict` is `Go`, `LetThrough(String)` or `HeldBack { why: String, look: bool }`, the texts being what the log names. Asking first is why no typed refusal has to be threaded through `Commands`: a handler's `tp` and the bot's own step go through the same check.
- **`Standing`** is on `Job`: `Held` (the default, what `Origin::Handler` is today), `Exempt` (no restriction holds the command) or `ExemptFrom(Who)` (all but that sender's). `Origin::Handler` carries it and `Origin::limits` reads it. The scripted handlers always give `Held`: nothing in the `handler` command can name another.
- **`Act::Raise`.** The bot hands a raised event to every handler that wants it, and looks at it itself (see "What core does with the events"). **`Act::Look`** starts the object scan, which the placement needs for a seat that is held back only because its distance is not known (`presence-reconciler`, "Steps that RLV restrictions forbid are held back").

Alternative considered for `Look`: letting the view start the scan when it gives such a verdict. Refused: a view that changes the session would have to be mutable everywhere it is passed.

The bot asks every handler for its next act once before the first login decision, so that what a handler has to say at the start is known by then.

### Movement events take the place of `went_manual`

`Commands` keeps a list of the movements its commands began, in place of the flag: each where `went_manual = true` is today, with the origin of the command. The bot takes the list where it calls `follow_commands` today and in `Bot::handler_job`, and fires one event for each:

| Event | Commands | Fields beside `by` |
|---|---|---|
| `moved:tp` | `tp`; a teleport by map position; a landmark teleport; an accepted teleport offer; a `requesttp` that was sent, which `avatar-commands` puts in manual mode like the others; the offer that answers it fires none | `to`, a `Location`, for `tp` only |
| `moved:sit` | `sit` | `object`, absent for the ground |
| `moved:stand` | `stand` | |

`by` is `Origin::sent_by()`. With `by` as `handler` the event names the handler (`Job::handler`); with `rlv` it names the sender (`rlv::Who`). An event fires when the command has been handed to the simulator connection, whatever comes of it, as the flag is set today.

`last_tp`, `last_sit` and `went_manual` leave `Commands`. The placement handler keeps `last_cmd` from the `moved:tp` events that have a `to` and the `moved:sit` events, leaving out those of a handler; this is what `placement-persist` says counts.

Two more events are needed, because the handler has to know how a forced teleport it did not give ended: `teleport:arrived`, fired for `SessionEvent::TeleportArrived`, and `teleport:failed` with `reason`, fired for `TeleportFailed`. `docs/events.md` already designs both under these names. An arrival in another region shows as a `state` whose region is not the old one, and a lost session as a `state` with none.

### What the placement handler does with what it is handed

It wants `state`, `moved`, `teleport` and nothing else.

| Input | Was |
|---|---|
| `state` with a region where there was none, or another region | `Reconciler::region_entered`, `Book::first_location`, `Follow::arrived` |
| `state` with none | The placement half of `Reconciler::session_lost`, `Follow::failed` |
| `state` whose `sitting` or `seat` changed | `seated`, `seated_elsewhere`, `standing`, `Book::seated` |
| The answer of its own `tp` | `teleport_arrived` when it succeeded, `teleport_failed` when not |
| The answer of its own `sit` | `sit_failed` when not; a success is taken from `state` |
| `moved` of the operator or the bot | `Bot::go_manual` |
| `moved` with `by` as `rlv` | `go_manual` under `drop`; the table of `rlv-commands`, "Forced movement and the held placement", under `follow` |
| `teleport:arrived`, `teleport:failed` | `Follow::arrived`, `Follow::failed` |
| `persist`, `home` through `command` | `Bot::persist_command` |

A seat is the target when the simulator named the held object, or when the handler's own `sit` on the held object was answered well and the avatar has sat since without standing up. This is `Sat::is_on` without the session's `requested`.

`next` is `Bot::reconcile` without the login: the stand a persist calls for, then `decide`; it asks `View::step` before a step, gives the command with `Standing::Exempt` where the verdict is `LetThrough` or the placement was set by an exempt command, with `ExemptFrom` towards a seat a forced sit made the held one, and returns `Act::Look` where the verdict says so. A step that is held back is asked about again on every pass, as today. Its own commands are `tp REGION X Y Z`, `sit UUID`, `sit ground` and `stand`.

`command` is told `Origin::Exempt` for a `persist` or `home` that `rlv mode override` exempts; `Bot::carry_out` passes it, as it works it out for other commands.

### A followed forced sit

The forced `@sit` is carried out as the `sit` command it is (`rlv::deal` no longer returns `Step::HoldSeat` or `Step::Sought`; a seat that has to be looked for first is looked for by `Commands::sit`, as for any forced sit). On its `moved:sit` the handler does what `hold_seat` does: `persist cur <object>`, the second persist armed, the sender remembered. It then waits one first sit delay before a sit of its own, so that it does not give the same sit twice.

When that first persist is refused (the object is known to be in another region) the handler leaves the mode and the held placement as they were and writes the reason. Alternative considered: keeping the order of today through a command the handler gives RLV. Refused when the user chose that the handler follows: it would keep placement knowledge in the RLV code.

### `placed`, and the config's setting

The handler raises `placed` when, holding a placement, it finds the avatar in place (`Bot::in_place`) after a login, after the held placement changed, or after it had found it out of place. While the avatar sits on an object it waits for the seated position, for at most 10 seconds from the sit (`SEAT_POSITION_WAIT`). The first `placed` of a run comes before the config's setting is applied: the handler raises `placed`, then persists as the setting says or goes manual when it is off, and raises `placement`.

Today the wait for the seated position depends on whether the startup script has a rest (`startup_due`'s `rest`). The handler does not know the script, so it always waits; with a `cfg` setting and no rest this delays the persist by up to 10 seconds, and changes nothing that is held.

`placed` gets an entry in `EVENTS` and a record with `type` and `time`, so `handler NAME event placed` works. It is the only one of the new events with a record.

### What core does with the events

`Bot` looks at an event before it hands it on:

- `placement`: replaces its copy of the mode and the held placement, and writes the `placement:` line the bot writes today.
- `placed`: releases the rest of the startup script (`Script::release`), the first time.
- `moved` with `by` other than `handler`, and an operator's `persist` or `home` that was carried out: gives the script up when it still waits (`give_up_script`), and forgets the teleports asked for with `requesttp` after a persist (`Commands::forget_requests`), as `Bot::persist` and `go_manual` do today.

### Tests

The tests of `reconciler.rs`, `persist.rs` and `rlv::Follow` move with their code. The bot tests of the placement in `bot.rs` (from `persist_while_disconnected_takes_values_that_need_no_simulator` on: persist, home, manual mode, held-back steps, the override, following, the config's setting, the startup script's wait) move to `russel-handlers/src/placement/bot_tests.rs`. The tests of the login stay. Core's `bot::testing` lets a test hand the bot a session event and a state, read the acts of a handler, and read core's copy of the placement.

Core tests the new parts of the interface with the recording handler of `handler::testing`: the deadline, each `Standing`, each `Act`, the view's verdicts, and every `moved` event with its `by`.

### What the docs say

`docs/events.md`: `moved`, `placement`, `placed`, `teleport:arrived` and `teleport:failed` with their fields and when they fire; which are built and for whom; rule 5 with `moved` among the events that say whose doing they are. `docs/objects.md`: `Placement` and `PlacementMode` as types, `Location` as built for handlers written in Rust. README: `placed` among the events of "Event handlers" with an example, and the crates table saying where the placement is.

## Risks / Trade-offs

- [The placement is the heart of the program, and it moves] → The decision functions move unchanged with their tests; the bot tests move unchanged in what they assert; the rig runs of "Placement", "RLV" and "The startup script" in `docs/test-rig.md` are repeated.
- [An event comes a pass later than a direct call did] → `Bot` fires `moved` right after the command, inside the same call, and serves the handlers there, as it does for `im`; the placement goes manual before anything else is decided.
- [The handler's `tp` and `sit` are commands, with what commands do: a `sit` supersedes a `sit` that waits] → The handler goes manual on an operator's movement before it gives a step, and waits a sit delay after a forced sit.
- [Core's copy of the placement is stale between a change and its event] → The handler raises `placement` in the same `next` in which it changed it, and the bot serves the handlers until none has more to say before it decides a login.
- [Always waiting for the seated position delays `placed`] → At most 10 seconds, once per sit, and only on an object.
- [Five events at once, four of them with no reader but one handler] → Each is designed in `docs/events.md` already, and each has a test that reads it.

## Migration Plan

One visible change needs a line under "Upgrading" in the README: with `rlv = "follow"` a forced sit is tried by the forced command first. Nothing in a config has to change. Going back is reverting the change.

## Open Questions

None that change the specs or the tasks. Whether `moved`, `placement` and the two `teleport` events are opened to the `handler` command is for the change that gives the type table a `Location`.
