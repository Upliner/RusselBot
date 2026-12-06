## Why

A handler hears instant messages and local chat and can answer in both, but the chat and the notices of the avatar's groups reach no handler, and no action can say a line in a group. That is the last part of "Messages" in `docs/events.md`: with it a handler can answer a question asked in a group's chat, or pass a notice on to the operator by instant message.

## What Changes

- **The `group:chat` event**, one for every line of a group's chat the bot records, with the family `group`. It carries `group`, a `Group`; `sender`, an `Avatar`; and `text`. It fires when the line arrives, without waiting for a name.
- **The `group:notice` event**, one for every group notice the bot records. It carries `group`, `sender` and `text` too, and `subject` and `attachment`, each absent for a notice without one; `offline`, which is `true` for a notice the grid stored while the avatar was offline; and `sent_at`, when such a notice was sent.
- **No `group` event** for a line RLV blocks, which is recorded with its text replaced; for a line of a conference, which the bot does not record; nor for a line the avatar itself said that the grid delivers back.
- **The `sent:group` event**, for every line a `group chat` command hands to the simulator, whoever gave the command. It carries `to`, the `Group`; `text`; `auto`, which is `false`; and `by`, `operator` or `handler`.
- **`group chat` in an action**: `group chat GROUP WORD...`. GROUP is written out, as the operator writes it, or a `$` value of the type `Group`, such as `$ev.group`; the words are joined as those of `im` are. No other form of `group` is for an action. The command is held to RLV as the operator's is, and an action waits for its answer while the bot enters the group's session.
- **A handler for a `sent` event sends nothing**, `group chat` included.
- **BREAKING for a handler made for the family `sent`**: its `to` is an `Avatar` or a `Group` from now on. One that hands `$ev.to` to `im` or uses it as a pause key of avatars is refused by `enable`; `sent:im` in its place, or `$ev.to.Avatar`, keeps it as it was.
- **`group-chat` no longer says that the bot never answers a group message**: it answers one through a handler the operator made, and by nothing else.

Not in this change: conferences, which the bot still drops; a notice's attachment as an `Item`, or taking it; a `Group` written by its name in a filter test; sending a notice; the other `group` commands in an action; `money` and the session's events.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `bot-events`: `group:chat`, `group:notice` and `sent:group` join the event names, with when each fires, when none does, and what each carries; the family `sent` gets a `to` that is an `Avatar` or a `Group`.
- `event-handlers`: `group chat` joins the commands an action may use, with how its group and its words are read; a handler for a `sent` event does not use it.
- `group-chat`: the bot answers a group message through a handler, and speaks in a group on a handler's command as on the operator's.

## Impact

- `crates/russel-core/src/events.rs`: `Event::Group` and `Event::SentGroup` with their names, rows of `EVENTS` and records; the family `sent` with `to` as the union of an `Avatar` and a `Group`.
- `crates/russel-core/src/commands/group.rs`: beside each group message it records, what the bot needs to fire its event: that RLV blocked a line, and whose command said one.
- `crates/russel-core/src/bot.rs`: fires the events where it takes the group records.
- `crates/russel-handlers/src/scripted.rs`: the command of an action, its check at `enable`, and the rule for a handler for `sent`.
- `README.md`, `docs/events.md`, `docs/objects.md`, `docs/test-rig.md`, and the rig's `group.py` where a line or a notice has to come from another account.
- A startup script with a handler for the family `sent` that uses `$ev.to` as an avatar is refused at `enable` until it names `sent:im` or `$ev.to.Avatar`. The `autoreply` short form is made for `sent:im` and is untouched.
