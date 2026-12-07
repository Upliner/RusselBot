## Context

See `proposal.md` for the motivation, and the designs of `add-async-runtime`, `move-avatar-lookup` and `move-inventory-commands` (archived) for the runtime and for how a family moves onto it: a task is polled by its owner, touches its owner's state through closures the owner runs, and waits for a value that is sent into its wait. What shapes this change:

- The four commands wait for what the bot is told bit by bit, and for none of it by an event of its own: the objects the simulator describes and their properties, its list of the avatars in the region, the names the name service gives, a profile. So they are looked at again and again. `scans_due`, which the main loop calls in every pass with the grid, looks when `scan_poll` says so: the next time it is called after one of the four is given, and every `SCAN_POLL` (a quarter of a second) for as long as any of them waits.
- A command that waits is an entry in one of four tables, `scanning`, `avatar_scans`, `friend_lists` and `profiles`: what it asked for, whose it is, its reply and its deadline. One look goes through the tables in that order, and through each in the order its commands began to wait. A command that is complete is answered there, and so is one whose time is up, with what is known: `SCAN_LIMIT` (30 s) for an object scan, `LOOKUP_LIMIT` (10 s) for the others.
- What a look does for one command. An object scan asks the simulator for the properties it lacks and the name service for the owners, and is complete when the surroundings have settled and nothing is missing. A `scan avatars` is complete with the simulator's list and the names; one that is looked at while the avatar has no position is refused as not connected. A `friends` is complete with the names. A `profile` is answered once its profile has come and the names are known or its time is up, and is refused when its time is up without a profile.
- `profile` is a task up to where its avatar is known, since `move-avatar-lookup`; `profile_of` then asks the grid and puts the command into `profiles`. `profile_received` puts a profile that arrives into the entries that wait for that avatar and have none, and answers nothing: the next look does. `profile_failed` refuses those entries at once.
- `fail_scans`, for a change of simulator and for a lost session, refuses the object scans, the avatar scans and the profiles, in that order. A `friends` outlasts a change of simulator, and `session_lost` refuses it after the three.
- The names are kept in `owners`, asked for through `wanted_names`, and those the service did not give are forgotten after a look that leaves nothing waiting. The restrictions a listing is held to are those in force at the look that answers it, by whose command it is.
- `tick` comes before `scans_due` in the main loop, and has no grid.

## Goals / Non-Goals

**Goals:**

- Each of the four commands is one `async fn` that shows what it waits for; `profile` is one from the name to the answer.
- Nothing observable changes, the order of what one look answers included, and no existing test changes its body.

**Non-Goals:**

- A wait that ends when what it waits for arrives. The bot goes on looking four times a second; a name or a profile that arrives answers nothing by itself.
- The names the listings keep, and when they are forgotten.
- Evening out what the operator log gets of a handler's command. What is uneven today stays so, and is listed under "What is kept as found".
- A change to the runtime. `rt.rs` has what this needs.
- `touch`, which waits in `looking` for an object to be described: it moves with the payments.

## Decisions

### A turn at the poll

Each of the four tables becomes a table of waits: for each command that waits, the sender of its wait, and for a `profile` the avatar and its profile beside it. A wait ends with one of two values: it is the command's turn to look, or the wait is over, with the reason.

`scans_due` stays the poll, with `scan_poll` and its two conditions. When a look is due it empties each table in today's order and gives every wait its turn, one at a time: it sends the turn and drives the tasks with the grid it was given, and only then goes on to the next. A command that has looked and must wait on puts a new wait into its table, which is then in the order it was, as it is today where `scans_due` pushes back what still waits. After the four tables `scans_due` does what it does now: the next look in a quarter of a second if any table holds a wait, and otherwise the names the service did not give are forgotten. `next_deadline` reads `scan_poll` as it does.

*Alternative: a sleep of the runtime in each command, a quarter of a second between two looks.* No table would be needed for a turn. But a sleep ends in whichever call sets the clock first, which is `tick`, and `tick` has no grid to lend; each command would look at moments of its own, where a new command has all of them looked at now; and what ends a command otherwise needs a sender still, since the runtime has no wait for the first of two.

*Alternative: the tables keep what they hold, and the poll makes each command's listing and sends it into the wait.* The fewest lines move. The command's function would say nothing of what it waits for, and `scans_due` would stay the one place where four commands are carried out.

*Alternative: the turns of a table sent together, and the tasks driven once.* Tasks are polled in the order they were begun, which is the order of a table for the two scans and for `friends`, and is not for `profile`: one given by a name waits for its search first and enters `profiles` after one given later by a UUID. Two profiles answered by one look would change places in the log.

### What a look does, in one closure

A look is one closure on `Commands` and the grid, and does what the loop of today does for one entry: it asks for what is missing, finds the command complete, late or neither, and then writes the line and answers, or refuses, or puts the wait for the next turn into the table and gives it to the task. So the line and the answer of a command come together and before anything of the next, as they do now.

What a loop works out once for a whole table (what the simulator has described, whether the surroundings have settled, how many friends lack a name) each look works out for its own command. Nothing a look does changes any of it, so the commands of one table still see the same.

Only `scans_due` sends a turn, and it has a grid. A look that is lent none refuses its command as not connected; nothing does that today, and it is there so that no command is left waiting.

### The four commands

Each is an `async fn` taking the handle of the runtime, whose command it is, its arguments and its reply. The first round trip of each does what is done today before the command waits, in today's order, so a command that is refused there is refused in the call that gave it. The first look comes with the next `scans_due`, as now.

- `scan`: the arguments, read where the task is first polled, since reading them needs nothing of the bot; then as one of the two below.
- An object scan: the grid, the owner filter under hidden names, the `--of` of a hidden avatar and of an attached item, the limit of what the avatar sees, the distance the simulator is asked to describe, and the deadline; then its turns. Each look as the first bullet of "Context" has it.
- `scan avatars`: the grid, the restriction on who is near, and the deadline; then its turns.
- `friends`: the grid and the deadline; then its turns.
- `profile`: the avatar, as today; then, in one closure, the question to the grid, the question for the names, the deadline counted from that moment, and the wait; then its turns. What refuses it before the avatar is known is written as today, through `finish`, and what refuses it afterwards as `control`.

`Scanning`, `AvatarScan` and `FriendsWait` go, and so do `profile_of` and the loops of `scans_due`, `avatar_scans_due`, `friends_due` and `profiles_due`, whose bodies become the looks. What a command asked for, whose it is, its deadline and its reply are the task's own.

### The profile that arrives

`profile_received` puts the profile into the entries of that avatar that have none, as it does, and drives nothing. The turn of a `profile` carries what its entry holds, and a `profile` that waits on puts it back with its new wait. `profile_failed` takes the entries of that avatar that have no profile out of the table, one at a time, ends each wait with the grid's reason and drives the tasks, so that the command is refused in that call, as now.

### What ends a command otherwise

`fail_scans` ends the waits of the object scans, of the avatar scans and of the profiles, in that order and one at a time, each with its reason, and drives the tasks after each; it clears `scan_poll` when no `friends` waits, as it does. `session_lost` then ends the waits of `friends` likewise, where it empties `friend_lists` today.

Each command writes its refusal as it is written today: an object scan through `refuse` with the tag of whose it is, a `scan avatars` and a `friends` through `refuse_from`, a `profile` through `refuse` as `control`.

### Whose command it is

Each function takes whose command it is as an argument. The first round trip takes the restrictions and the wording of a refusal from it, where `scan` reads `self.origin` today, and each look takes the restrictions in force at that moment from it and the grid, as the loops do. `friends` and `profile` are held to none.

### Where the tasks are driven

`handle_through`, for the first round trip; `scans_due`, after each turn, with the grid; `profile_failed`, `fail_scans` and `session_lost`, after each wait they end, without one.

### What is kept as found

Two things that look uneven and are what `Commands` does today for a handler's command. Nothing gives such a command now: the action of a scripted handler takes none of the four, and no handler of the bot's own sends one; a handler that plugs in could. The page's own commands are not among them: of the four it sends `scan avatars` and `friends` only, and those get no line. Each of the two gets a test that says so, written before anything moves:

- A handler's object scan is written to the operator log by `Commands`, `handler: scan: ...` when it is answered and `handler: scan refused: ...` when the avatar leaves the region or the session is lost while it waits. Its `scan avatars` and its `friends` are written in neither case.
- A handler's `profile` is written as the operator's once its avatar is known: `control: profile of ...` when it is answered, `control: profile refused: ...` when the grid has no profile, does not answer, or the avatar or the session goes.

## Risks / Trade-offs

- [What one look answers, or one call refuses, comes in another order] → Every table is gone through one wait at a time, the tasks driven after each. A test gives two of each of the four in a mixed order, the earlier `profile` by a name that is found after the later one was given, and reads the order of the lines for one look, for a change of simulator and for a lost session, against the code as it is.
- [A test written after the move agrees with the new code and not with the old] → The new tests are written first, against the code as it is, and pass there before anything moves (group 1 of the tasks).
- [A wait that nothing ends, and a `ctl` client that waits out its 75 seconds] → `session_lost` goes through each table; a test loses the session with each of the four under way, before its first look and after one, and finds no task left and `next_deadline` naming nothing.
- [A look that runs without a grid, in `tick` or between logins] → A turn is sent by `scans_due` alone, behind its two conditions. A test has `tick` and a `scans_due` without a grid pass over a command whose look is due, and finds it still waiting, with `next_deadline` still naming the look.
- [The simulator or the name service asked for more than today] → A test has two object scans and two `friends` share a look, and reads what was asked of the grid and of the name service: the properties once for each scan as today, each name once.
- [What the simulator has described is copied for each command at each look, not for each look] → Four times a second while a command waits, for as many commands as wait; a handful at most, and nothing between two commands.
- [A `profile` given by a name is given up on ten seconds after it was given, not after its avatar was known] → The closure that asks the grid reads the time it is lent; a test finds the name four seconds after the command and has it given up on ten seconds after that.
- [`spawn` in front of one of the four is answered `spawned` where it had a refusal] → What is refused before the command waits is refused in the first round trip, within the call that gave the command; a new test in `bot.rs` spawns a `scan` with an argument it does not take and one that waits.
- [A handler's command gets a line in the log that it did not have, or loses one] → "What is kept as found", with its tests.
- [An entry of the old shape and a wait of the new share a table's place in the order while the family moves] → The commands move a table at a time, and `scans_due` goes through each table as its command has it by then; the order test of group 1 passes after every step.
- [A closure owns what it captures, so what a scan asked for is shared between the task and its looks] → One query for each command, behind a counted pointer or cloned; nothing large.

## Migration Plan

Nothing to migrate: no command, config or log line changes.

What stays parked after this change, in the order it moves: the payments, with `touch` and their searches; the groups, with the searches of invitations; the requests that wait, with what they file, where `filing` and `folders` become waits for a job.

## Open Questions

None.
