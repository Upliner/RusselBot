## Why

`add-async-runtime` gave the bot a runtime, and four families of commands have moved onto it since. The `group` commands and `accept group` still wait by hand, and they wait for more kinds of things than any other family: for the grid to list the avatar's groups, for it to say which group is active, for a group's profile, for the name of a group's founder, for the list to bear out a join or a leave, for the grid's word on a fee, and for the grid to let the avatar into a group's chat session. Each has a table of its own in `GroupState` with whose command it is, its reply and a deadline, and a `group join` passes through up to four of them: it is parked as the request it was, carried out again from the top when the list comes, parked again as a `ForProfile`, and once more as a `Joining`. This is the fifth of the families that `add-async-runtime` left parked.

## What Changes

- **The `group` commands become one task of the runtime**, and `accept group` another. A `group join` is written as one function that reads from top to bottom: the list, the list again where the grid may have ejected the avatar without saying so, the profile, the join or the fee, and what the grid makes of it.
- **Each of the seven waits is a wait of the runtime**: for the list, for the active group, for a profile, for a founder's name, for a join, for a leave, and for a chat session. The tables of `GroupState` stay, and hold those waits with what the grid's events change in them: whether the grid refused, what it reported of the fee, and the deadline.
- **Every entry point stays what ends a wait**: `groups_listed`, `group_dropped`, `active_group`, `group_profile`, `group_session`, `fee_failed`, `groups_due` and `groups_lost` go through the tables in the order they do today, end one wait at a time and drive the tasks after each.
- **A command knows by itself whether it waited for the list.** The flag `fresh`, which is set while the list lets the early commands through, goes; so does the setting and resetting of whose command it is around them.
- **`pay_fee` takes whose command it is**, as a task has no command of the moment to read it from. The fee keeps its place among the payments, as an entry with no task behind it, and tells the join what the grid reported as it does today.
- **What goes:** `Early` as a request kept to be carried out again, `ForProfile`, `InfoWait`, `Line`, `Activating`, `Joining` and `Leaving` as records of a command, `fresh`, and the join that nobody waits for, which nothing has made since the handlers took over accepting invitations.
- **No behaviour changes.** The answers, the refusals, the lines of the operator log and their order, what the grid is asked and when, the time limits, what is recorded of group chat and what fires for the handlers, the fee and its record, and what a `spawn` in front of one of these commands is answered with are the ones of today.

Not in this change: an invitation that waits for its group's name and its inviter's UUID before the rules decide. It is no command but a request that waits to know who is behind it, it waits for two answers at once, and it moves with the other requests that wait, in the change after this one; the search for an inviter stays where it is until then. Also not here: the fee as a task (it outlives the command that pays it), `decline group`, `group list` and `group invitations` beyond being begun as the others are, and evening out how these commands are written to the operator log.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. No requirement changes, and `.openspec.yaml` sets `skip_specs: true`. The requirements the moved commands are held to stay where they are: `groups`, `group-chat`, `permission-requests` ("Accept group command", "Group invitations command"), `payments` ("Fee for joining a group", "Outcome of a fee"), `transaction-log` ("Record of a group fee"), `rlv-restrictions` ("Group chat the avatar sends", "Active group under setgroup"), `event-handlers` ("An action waits for a group's session"), `bot-events` ("Sent group chat events") and `command-timing` ("Answer of a spawned command").

## Impact

- `crates/russel-core/src/commands/group.rs`: `group` and `accept_group` as `async fn`s, the seven waits, the tables of `GroupState` as tables of waits, and the entry points that end them; `group_command`, `group_now`, `with_profile`, `profiled`, `say_parked` and the records listed above go.
- `crates/russel-core/src/commands/pay.rs`: `pay_fee` takes whose command it is and the grid as the tasks are lent it. Nothing else of the payments changes.
- `crates/russel-core/src/commands.rs`: `handle_through` begins the two tasks; nothing but what a changed signature asks for elsewhere.
- No test of the workspace changes its body. New tests are for what the existing ones leave open: each way a wait can end for each command, the order of what one list, one profile, one pass of `groups_due` or one lost session answers, and the lines the operator log gets.
- No new dependency, no change to a config, to the startup script, to the group or the transactions file or to any interface.
- `docs/test-rig.md`: a section with the rig run.
