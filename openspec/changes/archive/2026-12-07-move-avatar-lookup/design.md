## Context

See `proposal.md` for the motivation, and the design of `add-async-runtime` (archived) for the runtime: a task is polled by its owner, touches its owner's state through closures the owner runs, and waits for a value that is sent into its wait. What shapes this change:

- `Commands::with_avatar` is the first half of six commands. It reads the avatar as a UUID or a name; a UUID, or a name the bot has resolved before, goes on at once; otherwise it starts a search on the grid, or joins one for the same name, and puts the command into `waiting` with what comes after it, an `After`.
- `Commands::act` is the second half of all six: one `match` over `After`. It is entered from `with_avatar` in the call that gave the command, and from `avatars_found` once the search has answered.
- A wait for a name ends in four places: `avatars_found` (found, or nobody of that name), `lookup_failed`, `tick` (ten seconds, counted for each command from when it was given) and `session_lost`.
- `avatars_found` goes through the commands that waited for the search in the order they were given, and for each does what the command does and answers it before it turns to the next.
- An `im` hands back the message it sent, a `SentIm`, for the message log and the `sent:im` event: `handle_through` returns one, `avatars_found` a list.
- `addfriend` waits a second time. With its avatar known it asks the inventory for the Calling Cards folder and waits in `befriending`, by the id of the inventory job; `inventory_answered`, `fail_jobs` (the simulator changed, or the session was lost) and `tick` end that.
- `profile`, with its avatar known, asks the grid for the profile and waits in `profiles`, which `scans_due` looks at together with `scan avatars` and `friends`.
- `group invite` gets to `with_avatar` from `group_now`, which runs in `handle_through` or, for a command that came before the avatar's groups were known, in `groups_listed`.
- Whose command is being carried out is ambient: `self.origin`, set by `handle_through` and again by `avatars_found` for each command it goes on with. `act` and `group::invite` read it.
- A payment (`pay.rs`, `Stage::Finding`) and an invitation into a group (`group.rs`, `Inviting::query`) start searches of their own and are fed by `money_found` and `inviter_found`, which `avatars_found` calls first.

## Goals / Non-Goals

**Goals:**

- Each of the six commands is one `async fn` that reads from top to bottom.
- The lookup of a name is one function, which the payments and the invitations can call when they move.
- Nothing observable changes, and no existing test changes its body.

**Non-Goals:**

- The searches of `pay` and of an invitation, the rest of `profile`, `touch`, and the requests that file what they accept. They stay parked, beside the tasks.
- A change to the runtime. `rt.rs` has what this needs.
- A time limit kept by the runtime's timer. A wait ends by a value, and the sweep sends it, as for `tp` and `sit`.

## Decisions

### The wait for an avatar

One function, `avatar`, gives a command its avatar: the UUID and the name as the grid spells it (empty for an avatar given by UUID), or the text the command is refused with. Its first round trip to `Commands` reads the recipient, asks for a grid, and looks the name up among those the bot knows; a search is started or joined only when that does not settle it, and then the function waits.

The table `waiting` becomes a table of those waits: for each command that waits, the query, the name in lower case, the command's own deadline and the sender of its wait. A command joins a search by taking the query of an entry with its name, as today. The wait ends with one of five values: the avatar, nobody of that name, the search failed with this reason, the time is up, the session is gone. `avatar` words the refusal from it, with the avatar as the command gave it and the texts of today.

`avatars_found` sends into the waits of its query, `lookup_failed` likewise, `tick` into those whose deadline has passed, `session_lost` into all, and each then drives the tasks. `next_deadline` reads the deadlines off the table as it does now. A name is remembered as resolved where it is today: when the search answers and a grid is there.

*Alternative: the search as a task of its own, with the commands waiting on it.* A second kind of wait, one with several waiters, for what a shared query id does already.

### What a command does with its avatar, and its answer, in one closure

A task that hands its owner two closures has the second run only after every other task has been polled once more. Two commands behind one search would then both act before either is answered, where today the first acts and is answered, and then the second. The operator log could show it: the line of the first command's refusal would come after the line of what the second did.

So, for each command, the step that follows the wait for the avatar is one closure: the checks, the call to the grid, the log line, and the answer on the reply channel. Closures run in the order the tasks handed them over, and tasks are polled in the order the commands were given, which is the order `waiting` had.

### The six commands

Each is an `async fn` that takes the handle on `Commands`, whose command it is, its arguments and the reply:

- **`im`**, **`requesttp`**, **`sendtp`**: `avatar`, then the closure with what their arm of `act` does.
- **`group invite`**: `group_now` checks the group and the right to invite as it does today and then begins the task: `avatar`, then `group::invite` in the closure. `groups_listed` joins the entry points that drive the tasks, since it can begin one.
- **`profile`**: `avatar`, then a closure that asks the grid for the profile and for the names and puts the command into `profiles`, with its reply, as the arm does today. The task ends there; the rest moves with `scan avatars` and `friends`.
- **`addfriend`**: `avatar`; a closure with the checks (not the bot's own avatar, not a friend already), the request to the inventory and the wait for the folder; that wait; and a closure that offers the friendship and answers.

The arms of `act` become functions of `Commands` that take the origin, and `After`, `act`, `with_avatar` and the struct `Waiting` go. What a command can be refused for before it needs anything, the length of its text, is checked in `handle_through` before the task is begun, so that the refusals keep their order.

### Whose command it is

The origin is an argument of each `async fn` and of every function it calls in a closure, `group::invite` among them. `self.origin` stays for the commands that have not moved: `handle_through` has set it back by the time it drives the tasks, so a task that read it would read the operator's.

### The instant message that was sent

The closure of `im` puts its `SentIm` on a list of `Commands`. `handle_through` and `avatars_found` hand out what is on it after they have driven the tasks, in the forms they return today. No other entry point can end with a message sent: a wait for a name ends as found in `avatars_found` alone.

### The wait for a folder

`befriending` becomes a table of waits for a folder of the inventory: by the id of the inventory job, the deadline and the sender. The wait ends with the folder or with the reason there is none. `inventory_answered` looks into it where it looks into `befriending` today and sends the folder, or the text it has today for an answer that is no folder; `fail_jobs` sends its reason; `tick` sends the text for a folder that did not come in time, at the moment it does now. `simulator_changed` drives the tasks after `fail_jobs`; `inventory_answer`, `tick` and `session_lost` do already.

The table is not `addfriend`'s own. The requests that file what they accept (`filing`) wait for a folder the same way, and take it over when they move.

### Where the tasks are driven

At the end of `avatars_found`, `lookup_failed`, `simulator_changed` and `groups_listed`, beside the entry points that drive them already. In `session_lost` each table's waits are ended where the table is emptied today, and the tasks are driven there, so that the refusals of a lost session are written in the order they are now.

### The seam

A command that has moved and one that has not are told apart where the command is begun: in `handle_through`, and in `group_now` for `group invite`. `Done::Parked` is what both give back there.

### `touch` stays

`add-async-runtime` left `touch` for the first family that suits. This is not it: `touch` waits for an object to be described, as a payment to an object does, and moves with the payments, where the look for an object becomes one wait for both.

## Risks / Trade-offs

- [Two commands behind one search are carried out or answered in another order] → One closure for each, as above. The tests see the calls to the grid in their order and the refusals in theirs, each on a list of its own, and not the one against the other: a new test holds both orders for three different commands behind one search, and a row of the rig run reads the log itself, with a startup script whose `spawn im` is refused by `sendim` and whose `sendtp` to the same name follows it at once.
- [A test written after the move agrees with the new code and not with the old] → The new tests are written first, against the code as it is, and pass there before anything moves (group 1 of the tasks).
- [A wait that nothing ends, and a `ctl` client that waits out its 75 seconds] → Each table is swept by `session_lost`; a test loses the session with every moved command under way, at each of its waits.
- [An `im` goes out and its `SentIm` is not handed on, so the message log and the `sent:im` event miss it] → `im_to_a_name_waits_for_the_lookup`, `two_commands_for_one_name_share_a_lookup` and the bot's tests of `sent:im` assert what is handed back, with their bodies as they are.
- [`spawn` in front of one of the six is answered `spawned` where it had its own answer] → A known name or a UUID is settled in round trips within the call that gave the command, which is what "at once" means; `a_spawned_im_answers_as_im_once_the_name_is_known` stays as it is.
- [Three shapes of a lookup of a name for a while: the tasks', the payment's, the invitation's] → `avatars_found` and `lookup_failed` feed all three in today's order; the other two take `avatar` when they move.
- [A closure owns what it captures, so texts and names are cloned that were borrowed] → A message and a name; nothing large.

## Migration Plan

Nothing to migrate: no command, config or log line changes.

What stays parked after this change, in the order it moves: the inventory with `attach`, `wear` and `detach`; `scan`, `friends` and the rest of `profile`; the payments, with `touch` and their searches; the groups, with the searches of invitations; the requests that wait, with what they file. `Then` and the remaining tables go with the last of them.

## Open Questions

None.
