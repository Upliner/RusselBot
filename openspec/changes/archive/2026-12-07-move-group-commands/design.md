## Context

See `proposal.md` for the motivation, and the designs of `add-async-runtime`, `move-avatar-lookup`, `move-inventory-commands`, `move-scan-commands` and `move-payment-commands` (archived) for the runtime and for how a family moves onto it: a task is polled by its owner, touches its owner's state through closures the owner runs, and waits for a value that is sent into its wait. What shapes this change:

- `group_command` needs the grid and the avatar in a region, answers `group invitations`, and parks every other command as an `Early` (the request, whose it is, its interface, its reply, `GROUPS_LIMIT`) while the grid has not listed the avatar's groups. `groups_listed` takes the early ones in the order they came: it sets whose command it is, carries the request out with `group_now`, answers with `finish`, and drives the tasks, so that a `group invite` looks for its avatar before the next command does anything. While it does, `fresh` is set.
- `group_now` is the command once the groups are known. `group list` answers. `group invite` checks the group and the right to invite and begins the one task this family has, `group_invite`. `group activate` asks and parks an `Activating`. `group leave` asks and parks a `Leaving`. `group chat` says the line, or parks a `Line` with the session it enters or is entering. `group info` and `group join` go through `with_profile`. A `group join` of a group the avatar is in is refused when `fresh` is set; otherwise the grid may have ejected the avatar without saying so, and the command is parked as an `Early` again, with the list asked for by the next `groups_due`.
- `with_profile` uses a profile the grid answered for less than `PROFILE_FRESH` ago, or asks (`ask_profile`, never twice within `PROFILE_LIMIT`) and parks a `ForProfile`. `group_profile` carries each one out in order, `profiled`, with whose command it is set and reset around it, and then decides the invitations that waited for the group's name. For `group info` that is the answer, or an `InfoWait` for the founder's name (`FOUNDER_LIMIT`, and then answered without it). For `group join` it is `join`: the checks, then `join_group` or, for a group with a fee, `pay_fee`, and a `Joining`.
- `accept group` takes the one invitation named out of the requests, sends `answer_invitation` or `pay_fee`, and parks a `Joining` too; refused, the invitation is put back.
- A `Joining` is changed while it waits. `joined` marks it as granted, or as refused, and then gives the fee back (`fee_refused`), counts `GROUPS_LIMIT` anew and has the list asked for. `fee_paid` notes the balance the grid reported. It ends in `groups_listed` (the group is listed: joined, or in it already where the grid refused; refused and not listed: refused), in `fee_failed`, in `groups_due` (`JOIN_LIMIT`) and in `groups_lost`. A `Leaving` is marked by `left` and ends in `group_dropped`, which a successful `left` is, in `groups_listed`, in `groups_due` (`LEAVE_LIMIT`) and in `groups_lost`. Both leave a `Settled` behind where the grid confirmed them, and `contradicted` reads the two tables to know that a group is being joined or left.
- An `Activating` ends in `active_group` when the grid names its group as the active one, which also writes `groups: the active group is ... now` unless it wrote the line of a command. The lines of a session end in `group_session`, said in the order they were given or refused with the grid's reason. A group the avatar is no longer in loses its session, lines and all.
- `groups_due` asks for the list where it is to be asked again, then goes through the early commands, the activations, the profiles, the founders' names, the joins, the leaves and the sessions, and at last the invitations. It is called in every pass of the main loop, from `requests_due`, and from `names_failed`, which every answer of the name service ends in. `groups_lost` goes through the same tables in the same order; `groups_deadline` reads their deadlines.
- Whose these commands are: the operator's, through `ctl`, the page, the XMPP gateway and the startup script; the page's own `group list` and `group invitations`; a handler's `group chat` and `group invite` in an action, and `accept group` and `decline group` of the handler that decides requests. The last two origins are quiet.
- The fee, since `move-payment-commands`: `pay_fee` runs every check of a payment, sends the join or the acceptance as the payment, and puts an entry of its own kind into the place of the one payment under way, with whose command it was read from the command of the moment. The payments record it when the grid reports it, when its time is up, when the grid refuses the join, when the session is lost and when the bot stops, and tell the join through `fee_paid` and `fee_failed`. The fee may be reported after the command is answered.
- An invitation waits in `inviting` for its group's name, which a profile brings, and for its inviter's UUID, which a search of its own brings (`inviter_found`, `inviter_lookup_failed`), both at once and no longer than `INVITATION_LIMIT`. `invitations_due` decides those that have both, or whose time is up, wherever it is called.

## Goals / Non-Goals

**Goals:**

- `group` is one `async fn` that reads from top to bottom for each of its commands, and so is `accept_group`.
- Nothing observable changes, the order of what one call answers included, and no existing test changes its body.

**Non-Goals:**

- The invitations that wait to be decided, and the search for an inviter. See "An invitation stays in its table".
- The fee as a task, or as a wait of the join. See "A join, an acceptance and the fee".
- Evening out how these commands are written to the operator log. What is uneven today stays so, and is listed under "What is kept as found".
- A change to the runtime. `rt.rs` has what this needs.

## Decisions

### One task for the `group` commands, one for `accept group`

`handle_through` begins `group` for a `group` command and `accept_group` for an `accept group`, and drives them. Each takes the handle of the runtime, whose command it is, the interface, the name `handle_through` has for the command, its arguments and its reply. What is done today in the call that gives the command is done in that first drive: the grid, the region, `group invitations`, and, where the groups are known, everything up to the first thing the command has to wait for. `decline group` waits for nothing and stays as it is.

`group` reads:

- the list, where the bot has none yet;
- then by command. `group list`: the answer. `group invite`: the group and the right, then `group_invite` as it is. `group activate`: the restriction, the group, the question to the grid, the wait for the active group, the answer. `group leave`: the group, the question, the wait for the leave, the line and the answer. `group chat`: the text and the restriction, then the line said, or the wait for the session and the line said after it. `group info`: the group, its profile, the founder's name where the bot has to ask for it, the answer. `group join`: the list once more where the avatar is in the group by a list the command did not wait for; the profile; `join`; the wait for the join; the line and the answer.

`accept_group` reads: the invitation taken out, the acceptance or the fee sent, the invitation put back where that is refused; then the same wait and the same end as a `group join`.

A task takes several closures in a row where one call does several things today, for instance the list, the profile the bot still has, and the join. Nothing comes between them: every entry point ends one wait and drives the tasks before it ends the next (see "Where the tasks are driven"), so the only task that runs is the one whose wait ended.

*Alternative: keep `Early` as the request it is, and begin a task for each command in `group_now`.* The command would still be parked once as data and carried out again from the top, with whose command it is set and reset around it, which is what this change is to take away; and `group join` would still come back to `Early` for its second list.

*Alternative: a task for each command, `group_join`, `group_leave` and so on, begun by `handle_through`.* Each would begin with the same wait for the list and the same refusals. They are functions that `group` calls.

### The seven waits

Each table of `GroupState` stays where it is and keeps what the grid's events change or read while a command waits. Whose command it is, its reply and the words for its group move into the task.

| Table | An entry holds | Ended by | The wait gives |
|---|---|---|---|
| `early` | the deadline | `groups_listed`; `groups_due`; `groups_lost` | the list is there; too late; lost |
| `activating` | the group asked for, its words, whose command it is, the deadline | `active_group`; `groups_due`; `groups_lost` | the answer; too late; lost |
| `for_profile` | the group, the deadline | `group_profile`; `groups_due`; `groups_lost` | the profile; too late; lost |
| `infos` | the founder, the deadline | `groups_due`, named or too late; `groups_lost` | go on; lost |
| `joining` | the group, whether it pays a fee, the grid's report of it, granted, refused, the deadline | `groups_listed`; `fee_failed`; `groups_due`; `groups_lost` | in the group, with refused and the report; refused; the fee failed, with the reason; too late, with the report, granted and refused; lost |
| `leaving` | the group, refused, the deadline | `group_dropped`; `groups_listed`; `groups_due`; `groups_lost` | gone, with refused; still in the group; too late, with refused; lost |
| `sessions`, entering | the lines' waits in the order they were given, the deadline | `group_session`; `groups_due`; `groups_lost` | in the session; not let in, with the reason; too late; lost |

What follows a wait is the task's: the words of the answer or the refusal, the line of the operator log, and the reply, in the closure that follows the wait's end. `join_ended` and `leave_ended` become that closure for a join and a leave. A wait whose sender is dropped ends its task without an answer; that is what happens to the lines of a session when the avatar leaves its group, as today.

What stays with the entry point is what belongs to the event and not to the command: `settle_group`, before the wait is ended; the changes of the list and their lines; `fee_refused`; and the session marked as entered before the lines are said.

`groups_deadline` reads the same tables for the same deadlines. `contradicted` finds a group in `joining` or `leaving` from the moment the join or the leave is sent to the moment its wait is ended, as today.

*Alternative: the task waits twice for a join, for the grid's answer to it and then for the list.* The list may come first, the answer may not come at all, and a refusal is no end but a reason to ask for the list. The runtime has no way to wait for whichever comes first, and does not need one here: the entry is changed by what comes, and ended by what decides.

*Alternative: one task for each session, which says its lines.* A line is a command with its own reply, its own giver and its own place in the answers; a task that says the lines of several commands would answer for commands that are not its own.

### The list, and whether a command waited for it

The wait for the list is one function, used at the start of every command the list was not there for, and by `group join` for a group the avatar is in. A command that came through it decides by the list that ended it; one that did not, and finds the avatar in the group it is to join, asks for the list, as today, by setting when `groups_due` is to ask, and waits for it with `GROUPS_LIMIT` counted from then.

`fresh` goes. It is set today exactly while `groups_listed` lets the early commands through, and read by `group join` alone: it says that this command waited for the list. A task knows that.

`groups_listed` empties `early` as it does today, ends one wait and drives the tasks with the grid, and then the next. A `group invite` let through has asked for its search by then, and a `group join` has asked for its profile or sent its join, before the next early command is looked at. Without a grid the command is refused as not connected in the closure that follows, as today.

### A join, an acceptance and the fee

`join` and the first step of `accept_group` stay what they are, each in one closure: the checks, the fee or the request sent, the line, and the entry in `joining`. They give the wait. The end is shared: one closure with the answer or the error, `join_ended`'s line, and the reply.

`pay_fee` takes whose command it is as an argument, and the grid as the tasks are lent it. Nothing else of the payments changes: the fee stays an entry of its own kind in the place of the one payment under way, with no task and no sender, and `fee_paid`, `fee_failed` and `fee_refused` stay the three places where the payments and the groups meet. `fee_failed` ends the waits of the joins that paid a fee to the group, one at a time, and drives the tasks after each, between the line of the failed fee and its record, where `join_ended` is called today.

The join that nobody waits for goes: a `Joining` without a reply, written as `bot`, was what the bot made when it accepted an invitation by itself. Since the handlers accept invitations with `accept group`, nothing makes one.

*Alternative: the fee as a wait of the join's task.* The grid may report the fee before the list has the group or after the command is answered, and it is recorded, logged and counted when it is reported, whichever comes first. A task that waits for the join cannot also wait for the report. The fee outlives the command, and stays the payments'.

### The active group

`active_group` writes the line of a `group activate` it confirms, as today, and gives the wait the answer. It is the one line of a command that waited which its task does not write: `active_group` leaves its own line out when it wrote one, and has to know that before it goes on. The line of an activation that is not confirmed in time is the task's.

### A chat session

`Chat::Entering` holds the waits of its lines where it holds the lines today. `group chat` checks the text and the restriction in the call that gives it, as today, and then says the line, or adds its wait to the session it enters or is entering. `group_session` marks the session as entered, writes its line, and ends the waits one at a time, driving with the grid after each: each line is said, recorded, made an event and answered before the next, as `say_parked` has it. Not let in, or too late, the lines are refused one at a time with the words `group_session` and `groups_due` have for the group at that moment.

### An invitation stays in its table

`inviting`, `invitations_due`, `inviter_found` and `inviter_lookup_failed` stay as they are, and `group_profile` and `groups_due` call `invitations_due` last, after the tasks they drove.

An invitation is no command. It is a request that waits to know who is behind it before the rules decide, as the requests in `undecided` do, and it ends in `decide` as they do. It waits for two answers at once, the profile and the search, and `invitations_due` decides it wherever it is called once both are there: a search that failed is only noted, and the invitation is decided by the next call. A task that waits for one answer and then for the other would decide in the call that brought the second, which is another moment for a search that fails. A task with one wait, ended by `invitations_due`, would be the table of today with a task behind it.

`move-payment-commands` named the searches of invitations with this family. They move with the requests that wait, where how a request waits for who is behind it is decided once for both.

### Whose command it is

`group` and `accept_group` take whose command it is and the interface as arguments, and every function they call takes what it needs of them: the restrictions of `group activate` and `group chat` are those of the command's giver, the lines carry its tag, a fee is paid through its interface and recorded as its payment. `groups_listed` and `group_profile` no longer set and reset whose command is being carried out.

### Where the tasks are driven

`handle_through`, for the first drive. `groups_listed`, with the grid: after each join it confirms, each leave it confirms, each refused join and each refused leave the list bears out, and each early command, in that order. `group_dropped`, after each leave it confirms. `active_group`, after each activation it confirms. `group_profile`, with the grid, after each wait for the profile, before the invitations. `group_session`, with the grid, after each line. `fee_failed`, after each join. `groups_due`, with the grid, after each wait it ends, table by table in the order of today, before the invitations. `groups_lost`, after each wait it ends, in the order of today.

`joined`, `left` where the grid refuses, and `fee_paid` change an entry and end nothing.

### What is kept as found

Things that look uneven and are what the bot does today. Each gets a test that says so, written before anything moves:

- A join or an acceptance that pays a fee is written by its interface where it ends, `ctl: group join "Dancers" <...>: confirmed`, and one that pays none by whose command it is, `control: group join "Builders" <...>: confirmed`. An acceptance is written as sent by whose command it is in both cases. A `group join` with a fee has no line of its own that says it was sent: the payments write `ctl: join, paying L$250 to ...: sent`.
- What ends too late or with the session is written three ways. A join and a leave: `...: not confirmed: <why>`, and answered as an error with no line that says refused. A `group activate`: `control: group activate "Builders" <...>: not confirmed` when its time is up, and `control: group activate refused: the session was lost` when the session is. Everything else, a command that waits for the list, for a profile, for a founder's name or for a session: `control: <command> refused: <why>`.
- A command that waits for the list is refused as not connected when the session is lost; every other wait says that the session was lost.
- A line that waits for a session is not answered when the avatar leaves the group meanwhile: it is dropped, its reply with it.
- `groups: entering the chat session of ...` and `groups: in the chat session of ...` are written whoever gave the line, a handler too, whose own lines are not written.
- A profile that comes when the bot is handed no grid refuses the `group info` that waited for it as not connected, though it asks the grid for nothing.

## Risks / Trade-offs

- [What one list answers comes in another order] → `groups_listed` goes through its tables in the order of today and ends one wait at a time. A test has one list confirm a join, confirm a leave, bear out a refused join and a refused leave, and let through a `group list`, a `group invite` and a `group leave` that came before it, and reads the order of the lines, of the answers and of what the grid was asked, against the code as it is. Others do the same for one pass of `groups_due` in which the time of every wait is up, for a lost session, and for one profile that an info, a join and an invitation waited for.
- [A join is sent twice, or decided by a list that is not the one it asked for] → The wait for the list gives whether it was waited for. `a_join_into_a_group_the_avatar_was_ejected_from_asks_first`, `a_join_refused_for_a_group_the_avatar_is_in_succeeds` and `group_join_is_refused_for_a_closed_group_or_a_member` stay as they are; a new test gives a `group join` of a group the avatar is in before the list is there, and one after it, and reads what the grid was asked.
- [A list or a drop is held back, or not, where a join or a leave is under way] → An entry is in its table from the question to the grid to the end of its wait, and `settle_group` comes before that end. `left_and_joined_again`, `a_list_or_a_drop_from_before_a_rejoin_is_held_back`, `an_ejection_right_after_a_join_is_taken_once_asked_again` and `a_new_join_or_leave_is_not_held_back` stay as they are.
- [A fee is recorded as another's payment, or paid through an interface that may not pay, after the command has waited] → `pay_fee` is given both. A test gives a `group join --pay` through the page before the list is there, lets the list and the profile come, and reads the lines, the record and the refusal where the page may not pay.
- [The fee and the join answer each other in another order] → `fee_paid`, `fee_failed` and `fee_refused` stay where they are called; `a_fee_is_paid_by_joining_with_pay`, `a_fee_reported_and_no_join_is_an_error_when_the_time_is_up`, `a_refused_join_or_a_failed_fee_stops_counting`, `nothing_heard_of_a_fee_leaves_it_counting` and `one_payment_at_a_time_with_fees` stay as they are, and a new test reads the order of the lines for a fee the grid fails.
- [A line is said twice, out of order, or recorded without its event] → One wait for each line, ended in the order they were given. `the_first_line_enters_the_session_and_later_ones_go_at_once`, `parked_lines_fail_with_the_session` and `a_line_said_at_once_and_one_said_after_the_session_was_entered_each_leave_one_with_their_origin` stay as they are, and the tests of `russel-handlers` and `russel-xmpp` for a line in a group.
- [A test written after the move agrees with the new code and not with the old] → The new tests are written first, against the code as it is, and pass there before anything moves (group 1 of the tasks).
- [A wait that nothing ends, and a `ctl` client that waits out its 75 seconds] → `groups_lost` goes through the seven tables. A test loses the session with each command at each of its waits and finds each answered once, or dropped where it is dropped today, no task left and nothing for `next_deadline` to name.
- [`spawn` in front of one of these commands is answered `spawned` where it had a refusal] → What is refused in the call that gives the command is refused in the first drive. A new test in `bot.rs` spawns a `group leave` of a group the avatar is not in, a `group join` of a group whose profile the bot has and whose enrollment is closed, and a `group activate`.
- [An invitation is decided before the command that waited for the same profile is carried out] → `invitations_due` stays the last thing `group_profile` and `groups_due` do. `an_invitation_is_an_arrival_once_its_group_and_its_inviter_are_looked_up` stays as it is.
- [A closure owns what it captures, so the words and the reply of a command are moved into each closure and out again] → A few strings and a sender for each step; nothing large.

## Migration Plan

Nothing to migrate: no command, config, log line or row of a file changes.

What stays parked after this change: the requests that wait, with what they file, where `filing` and `folders` become waits for a job, and with the invitations, which are requests that wait to know who is behind them. After that, what the changes left apart can be put together where the order allows it: the searches (the payments' and the inviters' with the one the other commands share), and the waits for an object to be described.

## Open Questions

None.
