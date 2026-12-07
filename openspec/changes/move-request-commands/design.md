## Context

See `proposal.md` for the motivation, and the designs of `add-async-runtime`, `move-avatar-lookup`, `move-inventory-commands`, `move-scan-commands`, `move-payment-commands` and `move-group-commands` (archived) for the runtime and for how a family moves onto it: a task is polled by its owner, touches its owner's state through closures the owner runs, and waits for a value that is sent into its wait. What shapes this change:

- `accept_command` reads the kind and whom, needs the grid, takes the one request out of the waiting ones (`requests.take`), and asks the restrictions of the command's giver whether it may be accepted. Then `accept` does what a viewer does. A teleport offer is accepted, the move noted, and the command waits for the teleport on the place every teleport waits on (`wait_teleport`, which begins the task `teleport_ended`). A script's request is granted and a request to be teleported is answered with an offer, both at once. An inventory offer and a friendship offer go through `file`. Refused anywhere, the request is pushed back and keeps its number and its place. What was accepted at once, the teleport offer included, is written `control: accept <kind>: ...: accepted` right there, unless the command is a handler's.
- `decline_command` takes the request the same way and is held to no restriction. A teleport offer, a friendship offer and a script's request are declined at once, a request to be teleported by sending nothing; an inventory offer names the Trash, which is asked for first.
- `file` hands the inventory worker a job that finds a folder (`inventory::LIMIT`) and parks a `Filing` under the job's id: the request, the reply, whose command it is, whether it declines, the deadline. `inventory_answered` finds it by the id and sends the answer that names the folder: `accept_inventory`; `decline_inventory` and, for what an avatar gave, the move into the Trash; `answer_friendship`. `filed` ends it: the line and the answer, or the request pushed back, noted in `put_back` where a handler's `accept` left it waiting, and the refusal.
- A filing ends without a folder in three more places. `tick` gives the worker up `JOB_GRACE` after the deadline. `fail_jobs` refuses with its reason when the avatar changes simulator and when the session is lost. `session_lost` has a loop over `filing` after it called `fail_jobs`, which has emptied the table by then.
- `addfriend` is a task since `move-avatar-lookup`. It asks for the Calling Cards folder with `folder_of_type`, which hands the worker the same kind of job and gives a wait kept in `folders` (`FolderWait`), ended by `inventory_answered`, `tick` and `fail_jobs` with the folder or with why there is none.
- The inventory's own commands wait on `ask_inventory`, which gives a wait kept in `jobs` (`InventoryWait`: the deadline and the sender of a `JobAnswer`: answered, given up, or dropped with a reason).
- `tick` and `fail_jobs` go through the three in one order: the waits in `jobs`, and the tasks driven; then the filings, each ended by `filed` in the order the hash map gives them; then the waits in `folders`, and the tasks driven.
- `accept` is also called without a reply, by `decide`, for a script's request that asks only for what RLV has the bot grant. Nothing else calls it so: a teleport offer RLV has the bot accept is accepted in `teleport_offer`, and the rules of the handlers accept with the `accept` command. So `accept` reaches neither the teleport nor `file` without a reply.
- Whose these commands are: the operator's, through `ctl`, the page and the startup script; and a handler's, the one that decides requests, which is quiet.
- A request that is not decided yet waits elsewhere. One that came from an object waits in `undecided` for who owns the object, for its owner's name or for what an experience is called, with what it still needs and a deadline; `settle` and `requests_due` decide it. An invitation waits in `inviting` for its group's name and its inviter's UUID; `invitations_due` decides it.

## Goals / Non-Goals

**Goals:**

- `accept` and `decline` are each one `async fn` that reads from top to bottom.
- One wait and one table for an inventory job, whoever waits for it.
- Nothing observable changes, the order of what one call refuses included, and no existing test changes its body.

**Non-Goals:**

- The requests that wait to be decided. See "The requests that are not decided yet stay rows".
- `accept group` and `decline group`, which `move-group-commands` settled.
- Evening out how these commands are written to the operator log. What is uneven today stays so, and is listed under "What is kept as found".
- A change to the runtime. `rt.rs` has what this needs.

## Decisions

### `accept` and `decline` as tasks

`handle_through` begins `accept` and `decline` where it calls `accept_command` and `decline_command` today, and drives them. Each takes the handle of the runtime, whose command it is, the kind, whom, and its reply.

The first closure of each is what the command does today in the call that gives it, whole: the kind and whom read, the grid, the request taken out, the restriction, the answer sent or the folder asked for, the request pushed back where any of that is refused, and the line of what was accepted or declined at once. It gives one of three things: the command is answered; it waits for a teleport; or it waits for a folder, and then the request goes with the wait.

- A teleport: the closure takes the place of the teleport as `wait_teleport` does, and the task goes on as `teleport_ended` does.
- A folder: the task waits for the job, and one closure follows: the folder or why there is none, the answer to the grid that names it, and `filed`.

`filed` takes the request, the reply, whose command it is and whether it declines as arguments, and does what it does: the line and the answer, or the request pushed back, the note for a handler's `accept`, and the refusal.

*Alternative: one function for both, with a flag.* They share the taking of the request and the end of a filing, which are functions both call. What lies between is different for each kind of request, and reads better apart.

### A request being answered waits for an inventory job

The first closure asks with `ask_inventory`, and the wait it gives is the one the inventory's commands have. The closure that follows reads its end in the words of today:

| The wait ends | The request is |
|---|---|
| answered with a folder, and there is a grid | answered to the grid, and then accepted or declined, or refused with the grid's error |
| answered with a folder, without a grid | refused as not connected |
| answered with something else | refused: the inventory answered something else than a folder |
| answered with a failure | refused with the failure's words, `no_folder` |
| given up | refused as not said within `inventory::LIMIT`, `no_folder` |
| dropped | refused with the reason: the simulator changed, the session was lost |

`Filing` and `filing` go, with their branches in `inventory_answered`, `tick`, `fail_jobs` and `next_deadline`. The request is in no table while its folder is looked for, as today: it is the task's, and comes back to the waiting ones when the answer cannot be sent.

`inventory_answer` drives the tasks after `inventory_answered`, as it does, so the answer to the grid goes out in the call that brought the folder.

### `addfriend` waits for its folder the same way

`befriend` asks with `ask_inventory`, and the closure of `addfriend` that follows the wait reads its end by the same table, as an error where the request is refused. `folder_of_type`, `FolderWait` and `folders` go.

One helper of the test module reads `folders`: `nothing_waits`, which the tests of the avatar lookup use to say that no task, no search and no folder waits. It reads `jobs` for a wait of an offer of friendship in its place. It is the one line of the test module of before that changes; no test's body does.

### Three kinds of wait, ended one after the other

`InventoryWait` gains whose wait it is: a command of the inventory, a request being answered, or an offer of friendship. `tick` and `fail_jobs` end the waits of the first kind and drive the tasks, then those of the second and drive, then those of the third and drive: what they refuse comes in the order of today. `inventory_answered` looks in one table.

Several requests being answered that end in one call are refused in the order their commands were given, as tasks are polled. Today it is the order a hash map gives its entries, which is none in particular; any order is one of today's.

*Alternative: one pass over `jobs`.* A lost session with an `inventory`, an `accept inventory` and an `addfriend` under way would refuse them in the order they were given, where today the `inventory` comes first whatever was given first. The mark is one field.

*Alternative: `filing` and `folders` stay, as tables of the same wait.* Three tables for one thing, and three places to look in for every answer of the worker. The order is all they are kept for, and the mark keeps it.

### What nothing reaches goes

`accept` without a reply is called for a script's request alone, and grants it. So these go: the move of a teleport accepted without a command, noted as the bot's own; `Filing` without a reply, and the two arms of `filed` for it; and the loop of `session_lost` over `filing`. `decide` calls what grants a script's request, which the first closure of `accept` calls too.

### The requests that are not decided yet stay rows

`undecided`, `settle` and `requests_due` stay as they are, and so do `inviting`, `invitations_due`, `inviter_found` and `inviter_lookup_failed`.

They are not commands. Nobody waits for an answer, there is no reply, no giver whose restrictions apply and no `spawn` in front of them; what this series set out to move is the commands that wait. The bot has other waits of its own that are rows and stay rows: the comparison of the outfit folder after a login, and the notes of what was written to it.

Each of them waits for several things at once, and is decided when the last of them is there or when its time is up. The runtime has no way to wait for several things at once, by the decision of `add-async-runtime`, and a row with what it still needs says exactly that. As a task, a request would wait for one thing after the other, each on a wait of its own with a row behind it to end it, and the three places that bring an answer would send a value where they change the request today. That is more parts for the same thing. For an invitation it would also move the moment it is decided when the search for its inviter fails, which is only noted today.

`move-group-commands` left the invitations for this change, to decide once for both how a request waits for who is behind it. This is the decision: as a row, both.

*Alternative: one table for both, with the group's name and the inviter among the things a request may need.* It would take `inviting`, `invitations_due` and their deadline away. It is no move onto the runtime, and it changes when an invitation is decided; it can be weighed on its own.

### Whose command it is

`accept` and `decline` take whose command it is as an argument: the restriction that bars a request is the giver's, the move of a teleport is noted as the giver's, the lines are left out for a quiet giver, and a request a handler's `accept` left waiting is noted for it. Nothing reads the command of the moment.

### Where the tasks are driven

`handle_through`, for the first drive. `inventory_answer`, as it does. `tick` and `fail_jobs`, after each of the three kinds. The teleport's wait is ended where every teleport's is.

### What is kept as found

Things that look uneven and are what the bot does today. Each gets a test that says so, written before anything moves:

- An `accept tp` is written as accepted in the call that gives it, when the offer is taken and before the avatar has gone anywhere. An `accept inventory` and an `accept friend` are written when the answer has gone out.
- An `accept tp` whose teleport fails is refused as a `tp`: `control: tp refused: ...`. The offer is not put back.
- A request that a handler's `accept` leaves waiting is noted for the log only when it fails after its folder was asked for. One refused in the call that gave the command is put back and not noted, and so is one a handler's `decline` leaves waiting.
- An `addfriend` that gets no folder is written as refused for a handler too, whose other refusals are not written.
- An `accept` or a `decline` whose folder is given up on is refused in the words of an offer, `the grid did not say within 50 s which folder the offer goes into`, a friendship offer too.

## Risks / Trade-offs

- [What one call refuses comes in another order] → The three kinds are ended one after the other. A test has an `inventory`, an `accept inventory`, a `decline inventory`, an `accept friend` and an `addfriend` wait for their jobs, given in an order that is not the order of the kinds, and reads the lines of the operator log and the answers for a `tick` in which every worker is given up on, for a simulator that changes and for a lost session, against the code as it is. Where two requests are being answered, it asserts what holds whichever comes first.
- [A request loses its place or its number, or is there twice] → It is taken out in the first closure and pushed back in the closure that refuses it, as today. `an_offer_that_cannot_be_accepted_now_is_kept`, `an_offer_whose_folder_cannot_be_found_keeps_waiting` and `a_request_put_back_by_a_failed_accept_is_no_arrival` stay as they are; a new test accepts the second of three offers, fails its folder in each of the ways, and reads `perms waiting`.
- [A second `accept` takes the request the first is answering] → The request is out of the waiting ones from the first closure on. A test gives two `accept inventory` with two offers waiting and with one, and reads which is answered and which is told that none waits.
- [The answer to the grid goes out in a later call, or with another folder] → `inventory_answer` drives the tasks before it returns. `an_inventory_offer_that_waits_asks_the_grid_nothing_until_it_is_accepted`, `a_declined_inventory_offer_names_the_trash`, `a_friendship_offer_waits_and_is_accepted_on_command` and `addfriend_offers_friendship_with_the_calling_cards_folder` stay as they are.
- [A handler is not told of the request it left waiting] → `filed` notes it where it does. The tests of `russel-handlers/src/bot_tests/autoaccept.rs` and `bot_tests/requests.rs` stay as they are.
- [A script's request RLV has the bot grant is no longer granted, or is written differently] → `decide` calls the same grant. `acceptpermission_grants_attach_and_controls_whatever_the_rules` and `a_script_request_arrives_with_the_kinds_rlv_grants` stay as they are.
- [What goes was reached after all] → A test written first, against the code as it is, has RLV accept a teleport offer and grant a script's request with an inventory offer and a friendship offer waiting, and reads that the move is the one `teleport_offer` notes and that no job is asked for; the tasks check by `grep` that `accept` has one caller without a reply.
- [The helper `nothing_waits` says less than it did, and a test that used it passes for the wrong reason] → It reads the same thing from the table that holds it now, the waits of an offer of friendship. The tests that call it stay as they are, and a new one has it say that a folder waits while an `addfriend` waits for one.
- [A test written after the move agrees with the new code and not with the old] → The new tests are written first, against the code as it is, and pass there before anything moves (group 1 of the tasks).
- [A wait that nothing ends, and a `ctl` client that waits out its 75 seconds] → Every wait for a job is in `jobs`, which `tick` and `fail_jobs` go through. A test loses the session with each command at its wait and finds each answered once, no task left and nothing for `next_deadline` to name.
- [`spawn` in front of one of these commands is answered `spawned` where it had a refusal] → What is refused in the call that gives the command is refused in the first closure. A new test in `bot.rs` spawns an `accept inventory` with none waiting, one with an offer waiting, and an `accept tp` that a restriction bars.

## Migration Plan

Nothing to migrate: no command, config, log line or row of a file changes.

No command waits by hand after this change. What is left of the plan of `add-async-runtime` is the clean-up the changes named as they went, each to be weighed on its own, as it changes the order in which commands are answered: one search for a name, shared by the commands, the payments and the invitations; one table for the commands that wait for an object to be described; one pass over the waits for a job; and one table for the requests that are not decided yet.

## Open Questions

None.
