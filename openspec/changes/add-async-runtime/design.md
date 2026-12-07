## Context

See `proposal.md` for the motivation. What shapes the approach:

- The main loop (`bot::run_loop`) is a reactor already. Worker threads (the UDP reader, the caps poll, the name and profile workers, the control socket's connections, the web interface, the XMPP connection) send into one `std::sync::mpsc` channel; the loop waits on it with `recv_timeout` until the earliest deadline anything in the bot has named, and then makes a pass over everything.
- Time is passed in. Nearly every method takes `now: Instant`, and the 2,532 tests of the workspace set it by hand to make ten seconds pass.
- A handler is polled. `Handler::next` gives the next thing to do or `None`, `Handler::deadline` names when to ask again, a command of a handler travels as a `Job` with a `Sender<Response>`, and the handler reads the answer with `try_recv` when it is next asked. In the scripted handlers the frame of that coroutine is `Running { next, flight }`, advanced by `advance`, `step` and `settle`.
- The startup script is the same shape: `Script::next_rest`, `sent`, `answered`, driven by `Bot::startup_rest`.
- A command is a `Request` and a `Sender<Response>`. `Commands::handle_through` answers at once or parks the sender: `pending_sit` and `pending_teleport` hold one waiter each, and a newer one refuses the older; `looking` holds `sit` and `touch` commands that are carried out again once their object is described; ten more tables hold the rest. `Commands::session_lost` refuses each table in turn, `tick` expires them, `next_deadline` chains their deadlines.
- The teleport slot is shared: `tp`, `tplm` (after its inventory lookup), an `accept` of a teleport offer and RLV's `tp_global` all park in `pending_teleport`.
- The grid is lent per call. Every method of `Commands` that needs it takes `Option<&mut G>`, because the session may be gone or another one by the next call; the scripted handlers are lent a `&dyn View` the same way. The bot takes its handlers out of itself for the length of a call (`with_handlers`).
- The reply is sent where the wait ends, and read later. `Commands::seated` sends into the channel inside the call; the handler that gave the command reads it at its next `next`. The rule that a movement's events are held back "until the command is answered" (`event-handlers`, "Events of an action's movement") rests on that gap, and so does "A request that no longer waits": the first handler's `accept` is carried out before the second handler's firing begins.
- The toolchain is pinned to Rust 1.100. `Waker::noop`, `std::pin::pin!` and `std::future::poll_fn` are stable there; `Context::ext` is not, so nothing can be handed to a future through its `Context`. The workspace has no `unsafe` and eleven dependencies, and earlier designs (`add-sit-bot`, `add-web-interface`) turned tokio down.

## Goals / Non-Goals

**Goals:**

- What waits is written as code that waits: an `async fn` with the wait where it happens.
- Nothing observable changes for what is moved: the order of answers, events and log lines stays, and the existing tests pass with their bodies as they are.
- The remaining families of commands can move one at a time, each beside the ones that have not moved.
- `sleep` and `spawn` as `command-timing` and the deltas say.

**Non-Goals:**

- Async I/O. The threads and their blocking sockets stay; the runtime has no reactor.
- A change to the `Handler` trait or to what `bot-handlers` says. A handler written in Rust is polled as before.
- Firings of one handler side by side.
- A general scheduler: priorities, fairness, a `select`.

## Decisions

### A runtime of the bot's own

A module `rt` in `russel-core`, on the standard library alone and without `unsafe`: a task (a boxed future with what it needs to be polled), a mailbox, a one-shot wait, a single-occupant slot and a timer. A few hundred lines with their tests.

What an outside crate would give that the bot can use is the task and the one-shot wait. What is hard to write in a runtime, the reactor, timers on a clock of its own and wake-ups across threads, is what the bot would not use: the clock is the `now` that is passed in, and the loop already wakes on one channel.

*Alternative: tokio (`current_thread` with a `LocalSet`).* It wants to own the loop and the clock; its timers would be a second notion of time beside the `now` the tests set. *Alternative: `futures` with `LocalPool`.* The one outside executor of the right shape, without a reactor or a clock; it would add three crates for what is some eighty lines here. *Alternative: smol's `LocalExecutor`.* Its `try_tick` fits, its timer is on real time.

### A task is polled by its owner

There is no executor that runs in the main loop. Each part of the bot that waits keeps its own tasks and polls them where it advances its state by hand today:

- `Commands` polls its tasks at the end of every entry point that can end a wait (`handle_through`, `described`, `not_described`, `seated`, `sit_failed`, `arrived`, `teleport_failed`, `stood_up`, `session_lost`, `tick`), with the grid that entry point was given.
- The scripted handlers poll the task of each handler's firing inside `Handler::next`, in the handlers' order, where `advance` runs today.
- The bot polls the task of the startup script in `startup_rest`.

A reply is therefore still sent inside the call that ends the wait, and still read at the handler's next `next`, so the gap the specs rest on is kept by construction and not by care.

*Alternative: one executor, run at set points of the loop.* A task of a command would then be resumed after the event that ended its wait had been handed to the handlers, and the held-back events of a movement would leak; and a task would need a way to the state of whoever it belongs to.

### How a task touches state: the mailbox

A task holds no reference to the bot. Where it needs its owner's state it hands the owner a closure and awaits the result: `cx.with(move |commands, grid, now| …).await`. The closure goes into a queue the task shares with its owner; after each poll the owner runs the queued closures with the `&mut` state it has at that moment, the grid or the view it was lent, and `now`, and polls again. A closure cannot contain an `.await`, so no borrow of the state lives across a wait, and the borrow rules are the ones the code has today.

The context a closure is lent has a lifetime, so a task is generic over a family of context types, given as a trait with a generic associated type.

A task that needs the state several times between two waits makes several round trips within one call of its owner; nothing else runs in between.

*Alternative: the state in `Rc<RefCell<…>>`.* Session, commands, RLV and the lookups would move into shared cells, every access of the bot to its own fields with them, and a borrow that overlaps would be a panic at run time. *Alternative: a pointer published for the length of a poll in a thread-local.* The least ceremony, and the first `unsafe` of the workspace.

### Polling without wakers

A task is polled with `Waker::noop()`. Its owner polls it, runs its mailbox, and polls again for as long as that made progress: a closure ran, a wait was completed, a timer came due. An owner polls its tasks whenever it is called, which the loop does in every pass.

The seams between owners are `std::sync::mpsc` receivers, which wake nobody: a firing awaits the answer of its command by `try_recv`, as today. Real wakers would have nothing to hook into there. The tasks are few, a firing for each handler and the commands under way, so polling them all costs nothing that matters.

*Alternative: wakers of `Arc<impl Wake>` with a flag for each task.* Correct for futures that wake, which these are not, and a wake-up that is missed would stall a task for good where polling again cannot.

### Time

Each owner keeps a clock, a cell that it sets to `now` before it polls. `sleep` is a future that is ready when the clock has reached its moment, and that registers the moment with the owner. The earliest registered moment joins what the owner names already: `Commands::next_deadline`, `Handler::deadline` of the scripted handlers (which they do not name today), and `Bot::next_deadline` for the script. A task that is dropped takes its moments with it. Tests go on setting `now`.

### Waits end by what is sent into them

A wait is a one-shot channel of the runtime, and every way a wait can end is a value sent into it: the avatar is seated, the sit failed with this reason, a newer command took the slot, the avatar was told to stand, the session was lost. The command words its answer from that value, with the texts it has today. There is no `select`: a time limit is the owner sending "timed out" from its sweep, as `tick` does now.

No task is dropped while somebody waits for its answer. `session_lost` sends into every wait; a wait whose sender is dropped all the same reads as "the command got no answer", which is what a dropped reply reads as today.

### `tp` and `sit` on the runtime

- **The slots.** `pending_teleport` and `pending_sit` become slots of the runtime: taking one sends "superseded" to whoever held it. `arrived`, `teleport_failed`, `seated`, `sit_failed`, `stood_up` and `session_lost` send the end into the slot.
- **`tp`** is an `async fn`: the checks and the request to the simulator in one closure, as `Commands::tp` has them, then the wait on the slot, then the answer.
- **`sit`** is an `async fn` with a loop: the check; where the object has to be looked for first, a wait for `described` or `not_described` and the check again, by the restrictions in force then; then the request and the wait on the slot. `looking` keeps `touch`, and the payments keep their own look.
- **The others that park a teleport**, `tplm`, an `accept` of a teleport offer and `tp_global`, stay as they are up to the point where they park, and then spawn a task of three lines that waits on the slot and answers. One slot serves every teleport.
- **The names and signatures of the entry points stay.** They are what the tests call. The ambient `self.origin` and `self.via` become arguments of the two `async fn`s.

### The reply channel stays the seam

`Sender<Response>` remains what a command is answered on, towards the control socket, the web interface, the XMPP gateway, the startup script and the handlers. A task of `Commands` ends by sending into it. A command that has moved and one that has not are told apart only inside `handle_through`, which is what lets the families move one at a time.

*Alternative: a firing awaits the command's future directly.* It would cross from one owner's tasks into another's, and take the gap away that the specs rest on.

### The startup script as a task

The rest of the script is one task of the bot: for each line, the log line, the command handed to `Bot::control` through the mailbox, the wait for its answer, the log line of the answer; a refusal ends it with the lines `startup_rest` writes today. `Script` keeps the head, the stage and the giving up; `sent` and `answered` go.

`sleep` is a request, `Request::Sleep(Duration)`, so that `startup::parse` reads it as it reads every line. The task carries it out itself, with the runtime's timer. Anywhere else the bot answers it with the error of `command-timing`, "Where sleep is taken": from an interface, and from a handler written in Rust, which has `deadline` for that. `startup::is_setting` says no for it. The bot stopping drops the task, which ends a sleep.

### A firing as a task

Each handler has at most one task, its firing; the events that wait stay in its queue. `Handlers::next` goes through the handlers in their order as it does now: begin a firing where none runs, poll the task, and return as soon as one has a `Job` to give. It does not poll past that handler, so a command is still carried out before a later handler's firing begins.

The task is a loop over the commands of the action. Reading a command with its values and building the request stays what `step` does, in a closure, since it reads the handler and the view; what it returns says whether to give a job and wait, to sleep, that the command was carried out there (`pause start`, `pause reset`), or that the firing is given up. `settle` runs in a closure after the wait. `Running`, `Flight` as a place for the receiver, and `advance` go.

### `sleep` in an action

`Command::Sleep`, with the duration a written one, read when the action is set, or a `Word` that `check` asks to be a `duration`. The task awaits the timer. `disable` and `delete` drop the task of a handler whose firing is in a sleep, and leave one that waits for an answer to end after it, as now. The scripted handlers name the earliest sleep in `Handler::deadline`, so that the loop wakes for it.

### `spawn`

`Request::Spawn(Box<Request>)`, read by `Request::decode` in front of any command but `sleep` and `spawn`, with the inner command's own errors. The bot takes the wrapper off before anything looks at the request, in `control_as` and where a handler's job is carried out, so that the RLV override, the interface and the placement mode see the command itself. It carries the command out with a channel of its own and looks into it when the call returns: an answer that is there is passed on as it is; otherwise the answer is `spawned`, and the receiver is dropped. The refusal of an operator's command is logged where it is refused, whoever reads the reply, so a late one is in the log without more.

"At once" is thereby exact: answered by the time the call that carried the command out returns, which for a moved command includes every round trip its task makes without waiting.

An interface counts a command as waiting until its answer comes, so one that is answered with `spawned` leaves that count at once.

**In an action** there is no wrapper. A step carries the mark; the firing gives the job as for any command, and when it is next asked, which is right after the bot carried the job out, it reads the answer if there is one and settles as usual. If there is none it moves the receiver, with what the flight holds back, to a list of detached flights of the handler and goes on. The detached flights are looked at whenever the handlers are asked: one that is answered with an error writes the handler's line for a refused command; one that is answered either way stops holding events back. `holds_back` reads the families off the detached flights as it does off the one in the air, and the `sit:stood` that is owed is noted as for a command that is waited for. They outlive a `disable` and go with a `delete`.

`startup::is_setting` looks through the wrapper.

## Risks / Trade-offs

- [The order of answers, events and log lines shifts somewhere, unnoticed] → Tasks run where the state machines ran, by construction. The tests of what moves are the tripwire: their bodies are not edited in groups 2 to 4 of the tasks, only the rigs that drive them, and the count of tests is compared before and after.
- [A task ends without answering, and a `ctl` client waits out its 75 seconds] → Every wait is ended by a value, `session_lost` sends into all of them, and a dropped sender reads as an answer. A test loses the session with each moved command under way.
- [Two styles of waiting live side by side until the last family has moved] → The seam is one `match` in `handle_through`, and the order of the later changes is written down in `tasks.md`.
- [A closure of the mailbox must own what it captures, so some values are cloned that were borrowed] → Words of a command and UUIDs; nothing large.
- [What `spawn` answers depends on what the bot knows: `spawn im "Jane Doe" hi` answers as `im` does once the name is known, and `spawned` while it has to be looked up] → It is the rule the operator asked for, and the README says it with this example.
- [`spawn tp` followed by `sit` in a script or an action runs the sit in the middle of the teleport] → The writer's choice; the README says that a command which needs the avatar to have arrived is not spawned.
- [The session refuses chat and instant messages while a teleport is under way (`Session::present`), so `spawn tp` followed by `im` or `say` has that command refused; the rig showed it, the stand-in grid of the tests does not model it] → Kept as it is: letting talk through mid-teleport would change every `say` and `im`, which is for a change of its own. The specs say that a command after a spawned teleport is refused as it is then, and the examples spawn an `attach` before a message instead.
- [A long `sleep` holds its handler's queue: every event that passes the filter meanwhile waits, and each then sleeps in turn] → `disable` drops what waits and ends the sleep; a pause turns the waiting firings away when their turn comes; the README pairs the example of a sleep with a pause and its key. See the open question.
- [A firing that sleeps over a lost session acts on an event from before it] → The command after the sleep is carried out or refused as it is then; a request or a dialog that no longer waits is refused by its own command.

## Migration Plan

Nothing to migrate for the operator: `sleep` and `spawn` were unknown commands, and nothing else changes its meaning.

The families of commands that stay parked move in later changes, each with no delta to a spec: the avatar lookup (`im`, `requesttp`, `sendtp`, `addfriend`, `profile`, `group invite`); the inventory with `attach`, `wear` and `detach`; `scan`, `friends` and `profile`; the payments; the groups; and the requests that wait with what they file. `touch` moves with the first of them that suits. When the last has moved, `Then`, `After` and the tables go.

## Open Questions

- Whether the queue of firings that wait behind a handler needs a bound, now that a `sleep` can hold it for long. Nothing bounds it today, where a command takes a minute at most. A bound would be a requirement of its own in `event-handlers` and changes nothing in this design.
