## Context

See `proposal.md` for the motivation, and the designs of `add-async-runtime` and `move-avatar-lookup` (archived) for the runtime and for how a family moves onto it: a task is polled by its owner, touches its owner's state through closures the owner runs, and waits for a value that is sent into its wait. What shapes this change:

- `Commands::start` hands the inventory worker a job, under an id of the counter `job_ids` and with a deadline, and puts the command into `jobs` as a `Pending`: its name, whose it is, its reply, its deadline, and what comes after the answer, a `Then`.
- `Commands::go_on` is the second half of all seven commands: one `match` over `Then` and the worker's `Outcome`. `inventory_answered` enters it, with `self.origin` set to the command's own for the time.
- A command's deadline is `inventory::LIMIT` after it was given, for every job it takes: `wear` of a piece of clothing and `detach` of one take a second job, with the deadline of the first.
- A wait for a job ends in three places. `inventory_answered` has the worker's answer; a failure among them is the command's refusal, worded by `Then::failure`, and is written to the operator log as `refuse_from` writes it, which is not at all for a handler's command. `tick` gives a worker up that has not answered `JOB_GRACE` after the deadline, and `fail_jobs` drops every job when the simulator changes or the session is lost; these two refuse through `refuse`, which writes the line for a handler's command too.
- `attach`, and `wear` of an object, wait a second time, in `attaching`: for `attached` (the simulator shows the object), `attach_failed` (it did not within `ATTACH_LIMIT`, which the session counts), a newer `attach` of the same item, or `session_lost`. `alert` leaves what the simulator said with each attach that waits, for the refusal. All of these refusals are written as `control`, whoever gave the command. `restore_missing` reads `attaching` so as not to double an attach that is under way.
- `detach` of an object, or of what is on a point, waits a second time, in `detaching`: one command for several objects. `detached` and `detach_failed` move each object from `waiting` to `gone` or `stuck`, and `settle_detaches` answers the commands that have nothing left to wait for, naming the objects in the order they went.
- After an attach or a detach of the bot's own the Current Outfit folder is brought up to date by a job nobody waits for (`notes`).
- `tplm`, once its landmark is found, begins a teleport and waits for its end through `wait_teleport`, which is a task since `add-async-runtime`.
- `job_ids` also numbers the jobs of `notes`, of the comparison after a login (`Restore::Reading`), of the requests being filed (`filing`) and of `addfriend`'s folder (`folders`). `inventory_answered` looks for an id among those first, and in `jobs` last.

## Goals / Non-Goals

**Goals:**

- Each of the seven commands is one `async fn` that reads from top to bottom.
- A question to the inventory is one function, which the requests that file what they accept can call when they move.
- Nothing observable changes, and no existing test changes its body.

**Non-Goals:**

- `notes`, the comparison after a login, `filing` and `folders`. They stay as they are, beside the tasks.
- Evening out how a refused command is written to the operator log. What is uneven today stays so, and is listed under "What is kept as found".
- A change to the runtime. `rt.rs` has what this needs.
- A time limit kept by the runtime's timer. A wait ends by a value, and the sweep sends it, as before.

## Decisions

### The wait for a job

One function of `Commands` asks the worker: it takes the next id, hands the job to the grid with the command's deadline, and gives the wait for its end. The table `jobs` becomes a table of those waits: for each job a command waits for, the deadline and the sender of the wait.

The wait ends with one of three values: what the worker answered, an outcome or a failure; that the worker was given up on; that the job was dropped, with the reason. `inventory_answered` sends the first where it finds the id in `jobs`, `tick` the second into the waits whose deadline and grace have passed, `fail_jobs` the third into all. `next_deadline` reads the table as it does now.

A command that is refused by the end of such a wait is refused as today: for the worker's own failure through `refuse_from`, for the two others through `refuse` with the tag of whose command it is. The words for a time-out, the worker's or the bot's giving up, depend on what was asked, as `Then::failure` has them: a listing, the names of what is on a point, a change of the outfit, the lookup of an item as the command named it. Each wait is begun with which of the four it is.

`folders` stays a table of its own. `fail_jobs` and `tick` end the commands' jobs, then the requests being filed, then `addfriend`'s folder, and that order is kept by leaving the three apart until the requests move.

*Alternative: `folders` folded into `jobs` now.* One table less, and an `addfriend` that loses its folder to a change of simulator would be refused before a request being filed is put back, where it is after today.

### What a command does with an answer, in one closure

What follows the answer of a job is one closure on `Commands` and the grid: the checks, the call to the simulator, the line in the log, and then either the command's answer or the start of its next wait. So nothing of another command comes between a command's step and its answer, as nothing does today.

A refusal that needs neither `Commands` nor the grid, which is one that follows a wait ending without an answer to work on, is written where the task is polled.

### The seven commands

Each is an `async fn` taking the handle of the runtime, whose command it is, its arguments and its reply. `handle_through` begins the task where it calls `inventory`, `find`, `find_for_attach` or `detach` today. The first round trip of each does what is done today before the worker is asked, in today's order, so a command that is refused there is refused in the call that gave it.

- `inventory`: the arguments, the grid, the restriction; the job; the listing and the answer.
- `anim` and `sound`: the item; the job; the asset, the call to the simulator and the answer.
- `tplm`: the item; the job; the asset, the restriction, the teleport and its slot; then the end of the teleport, in the function `tp` ends in.
- `attach`: the body part, the item; the job; the attach; the wait for the object to show; the answer.
- `wear`: the item; the job; for an object, what `attach` does without a body part; for clothing or a body part, the checks, a second job with the deadline of the first, and the answer.
- `detach`: by what it names. An item: the job; for an object, the check, the detach and the wait for it to go; for clothing, the checks and a second job. A point: what is on it, the job for the names, the detach of what no restriction holds, and the wait for those to go. A kind of clothing: the checks and the job.

The lookup of an item and the two waits for the simulator are functions that these share. `Then`, `Pending`, `start`, `find`, `find_for_attach` and `go_on` go; the functions `go_on` calls for one command (`attach`, `list`, `asset_of`) stay as what a closure calls.

### The wait for an object to show

`attaching` becomes a table of waits: the item, what the simulator said meanwhile, and the sender. The wait ends with one of four values: shown, on this point; not shown in time, with what the simulator said; superseded by a newer attach of the same item; the session is gone.

`attached` takes the entry out, sends the first and drives the tasks, so that the command is answered, and then asks for the link to the item in the Current Outfit folder, as it does today and as `detached` does for the link it takes out. `attach_failed` takes the entry out, remembers the item as given up on, and sends the second. A newer attach sends the third into the waits for its item where it refuses them today, after its own call to the simulator and its own line. `alert` and `restore_missing` read and write the table as they do now. The three refusals are written as `control`.

### The wait for objects to go

`detaching` stays one entry for one command: whose it is, the objects it still waits for, those gone and those stuck, and now the sender of its wait in the place of its reply. `detached` and `detach_failed` keep the count as they do, and `detached` writes the line for each object as it goes and asks for its link to be taken out of the Current Outfit folder. When an entry has nothing left to wait for, it is taken out and what went and what stuck is sent, in the order it happened; the task words the answer as `settle_detaches` does, with what a restriction kept on the point, which the task holds itself.

*Alternative: a wait for each object, taken one after the other.* The task would be simpler to read, and the answer would name the objects in the order they were asked for instead of the order they went. The runtime has no wait for all of several.

### Whose command it is

Each function takes whose command it is as an argument, and the restrictions, the wording of a refusal and the tag of a log line come from it. `inventory_answered` no longer sets `self.origin`. The lines themselves are today's, each with the tag it has today: `control:` in some, whoever gave the command (`control: attaching ...`, `control: playing ...`), and the tag of whose command it is in others (`detaching ...`, `teleporting to the landmark ...`, `wearing ... (shirt)`).

### Where the tasks are driven

Wherever a wait is ended: `inventory_answer` (which drives already, for `tplm`) with the grid it is given, `attached`, `attach_failed`, `detached`, `detach_failed`, `tick`, and `fail_jobs` for `simulator_changed` and `session_lost`. In `tick`, `fail_jobs` and `session_lost` each table's waits are ended, and the tasks driven, where the table is emptied today, so the families are refused in today's order: the jobs before the requests being filed, the attaches before the detaches.

### What is kept as found

Three things that look uneven and are what the bot does today. Each gets a test that says so, written before anything moves:

- A handler's command, or the page's, that the worker refuses is answered and not written to the operator log; one whose worker is given up on, or whose job is dropped, is written, with its tag.
- An `attach` or a `wear` that the simulator does not carry out, that a newer one supersedes, or that the session ends, is written as `control: attach refused` or `control: wear refused`, also for a handler's.
- A `tplm` whose teleport fails is refused as `tp`.

## Risks / Trade-offs

- [Several inventory commands refused by one call come in another order] → They come in the order they were given. Today `jobs` is a hash table, and the order is whatever it gives; no test and no reader of the log can have relied on it.
- [Two `detach` commands that the going of one object settles are answered in another order] → Today in the order they began to wait, which is the order the worker answered them; after the move in the order they were given. The two differ only when the worker answers the later command first, and then only in which of two refusals for stuck objects is written first.
- [A test written after the move agrees with the new code and not with the old] → The new tests are written first, against the code as it is, and pass there before anything moves (group 1 of the tasks).
- [A wait that nothing ends, and a `ctl` client that waits out its 75 seconds] → `session_lost` sweeps each table; a test loses the session with every moved command under way, at each of its waits, and finds no task left.
- [A handler's refused command gets a line in the log that it did not have, or loses one] → The first of "What is kept as found", with its test for each of the three ends of a wait.
- [`spawn` in front of one of the seven is answered `spawned` where it had a refusal] → What is refused before the worker is asked is refused in the first round trip, within the call that gave the command; a new test spawns an `attach` with a body part that is none and one whose item is looked up, and `the_readmes_radio_answers_before_the_radio_shows` of `russel-handlers` stays as it is.
- [The comparison after a login doubles an attach that is under way] → It reads the same table; `a_command_given_meanwhile_is_not_doubled_by_the_restore` stays as it is.
- [A job of the old shape and a wait of the new share the ids while the family moves] → One counter, as now; `inventory_answered` looks in both tables until `Pending` goes, and the tests take their ids from what the grid was asked.
- [A closure owns what it captures, so items and names are cloned that were borrowed] → An item and a few strings; nothing large.

## Migration Plan

Nothing to migrate: no command, config or log line changes.

What stays parked after this change, in the order it moves: `scan`, `friends` and the rest of `profile`; the payments, with `touch` and their searches; the groups, with the searches of invitations; the requests that wait, with what they file, where `filing` and `folders` become waits for a job.

## Open Questions

None.
