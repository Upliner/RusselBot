# Design

## Context

See `proposal.md` for the motivation. What shapes the approach:

- Group chat and notices reach the bot as `SessionEvent::GroupChat` and `SessionEvent::GroupNotice`. `Bot::group_event` hands them to `Commands::group_line` and `Commands::group_notice`, which push a `grouplog::GroupMessage` onto `Commands::group.records`. `Bot::take_transactions` takes that list and gives each record to the message log.
- `group_line` drops a line of a session that is none of the avatar's groups, which is how a conference is dropped, and asks `Limits::recv_group` about the rest. A blocked line is recorded with `(blocked by RLV: <restriction>)` as its text: the record itself does not say that it was blocked.
- A line the bot says is recorded by `Commands::say_in_group` as kind `chat_out` when it is handed to the grid. That is either at once, or when the grid has let the avatar into the group's session, for the lines that waited in `Chat::Entering` with the origin of their command. The grid does not deliver such a line back as a second record.
- `group chat` is `Request::Group(GroupRequest::Chat { group, text })`: the group as one word, a name or a UUID, and the text as a field of its own.
- A handler's command is quiet: `Origin::Handler` writes no `control:` line, and the scripted handlers write their own for an action that started and for a command that was refused.
- `events::EVENTS` has the family `sent` with `to` as an `Avatar` that may be absent, since `add-scripted-chat`. `Type::Owner` is the union of an `Avatar` and a `Group`, named `Avatar | Group`, which an object's `owner` has.

## Goals / Non-Goals

**Goals:**

- A handler, scripted or written in Rust, is handed what the avatar reads in its groups, as far as RLV lets it read, and never what the bot itself said there.
- An action can say a line in a group, and nothing an event carries can choose the group unless the action hands it over as a `Group`.

**Non-Goals:**

- Conferences. `docs/events.md` lists them under `group:chat`, but the bot does not record them, and an event for a line the log does not have would be the first of its kind.
- A new form for a `Group` in a filter test. It is written by its UUID, tested against `$groups` or a list of the type `Group`, or by `$ev.group.name` as text.

## Decisions

### The events

`events::GroupHeard { time, kind, group, sender, text, subject, attachment, offline, sent_at }` with a kind of `chat` or `notice`, as `Event::Group`, named `group:chat` or `group:notice`; and `events::SentGroup { time, to, text, by }` as `Event::SentGroup`. A notice's fields are empty on a line of chat.

`EVENTS` gains four rows. `group:chat` has `group`, `sender` and `text`; `group:notice` has those and `subject`, `attachment`, `offline` and `sent_at`; the family `group` has the fields of both, those of a notice as fields that may be absent. `sender` may be absent on both: a notice often does not give its sender's UUID, and one definition serves the two.

`sent_at` is not in the table of `docs/events.md`. An `im` event has it beside `offline`, the record has the time, and without it a handler cannot tell a notice of an hour ago from one of last week.

### The family `sent`

`to` becomes `Type::Owner` there, a field that may be absent; on `sent:im` it stays an `Avatar` and on `sent:group` it is a `Group`. The alternative, two fields `to` and `group`, would leave `docs/events.md` behind, which gives `sent` one `to` narrowed by the subtype, and would not spare a handler for the family the question which of the two it has.

This is the breaking part. A handler for the family `sent` that passes `$ev.to` where an `Avatar` is asked for is refused by `enable`, with the two type names in the error. `add-scripted-chat` already made such a handler give up a firing for every line of chat, and its README told operators to name `sent:im`; this change turns the quiet failure into a refusal.

### Where the events fire

`Commands` keeps, beside `group.records`, a list of what is to fire: the message as it was heard, for a line RLV did not block and for every notice, and the message as it was said with the origin of its command. `Bot::take_transactions` takes both lists, gives the records to the message log as today, then builds and fires the events, and lets the handlers go on. The builders are `events::group` and `events::sent_group`, which take the names the bot already knows, as `events::im` does.

Alternatives considered:

- *A field `blocked` and a field `by` on `GroupMessage`.* It is the row of the group file, and the XMPP gateway and the web interface read it and build it in their tests. Neither field is a column.
- *Read the event off the record in the bot.* The record of a blocked line has the replacement text, and a line whose real text is `(blocked by RLV: recvim)` would be taken for one.

The event's `time` is when the bot took the message, and `sent_at` is the record's time for a stored notice.

### `group chat` in an action

`Command::GroupChat { group: Word, text: Vec<Word> }`. `read_step` takes `group chat GROUP WORD...` with at least one word and refuses every other form of `group`. `check` wants a `$` value in the group's place to be a `Group` and every `$` value among the words to be a `string`, and refuses the command in a handler for a `sent` event, as it refuses `im` and `say`.

`step` builds `Request::Group(GroupRequest::Chat { group, text })`: the group is the written word, or the UUID of the value; the text is the words joined with single spaces. The request already keeps the two apart, so nothing of the text is read for a group, and no new request is needed.

A written group is resolved when the action is carried out, not at `enable`. The avatar's groups are not known before the first login and change afterwards, and a startup script makes its handlers before the bot has logged in. A name no group has, or two groups have, is then a refused command, with the answer the operator's command gets.

The command may be parked while the bot enters the group's session, and its answer comes up to 10 seconds later. The handler's `Flight` waits for it as it waits for any answer; later firings of the same handler wait their turn meanwhile.

### The operator log

Nothing new. The commands write no `control:` line for a handler's `group chat`; the line goes into the message log as `chat_out`; `groups: entering the chat session of ...` is the bot's own line and stays; a refusal is the handler's line, with the reason.

## Risks / Trade-offs

- [Every member of a group can fire a handler for `group:chat`, and a group can have many] → The README says so beside the events, with the advice to test `$ev.group` and `$ev.sender`, and to give a handler that speaks in a group a pause and a lower rate limit.
- [Two bots in one group that answer each other. Group chat has no mark of an automatic response] → The rate limit disables the handler at 50 firings in a minute.
- [A handler for the family `sent` that uses `$ev.to` as an avatar is refused by `enable`] → The error names the types, and the README's "Upgrading" says to name `sent:im` or `$ev.to.Avatar`. The `autoreply` short form is made for `sent:im`.
- [Stored notices fire at a login, perhaps many at once, each with `offline` as `true`] → As for a stored instant message: a handler that means live notices tests `$ev.offline == false`. The README's example has the test.
- [OpenSim marks every notice as stored; the bot takes one sent less than a set time ago for a live one] → Unchanged, and `offline` follows what the message log shows.
- [An action waits up to 10 seconds for a group's session, and the handler's other firings wait behind it] → Only the first line after a login pays this, and only in a group nobody has spoken in.
- [A blocked line fires nothing and its text is gone from the log, while a hidden line of local chat stays in the log] → Each follows what the log already did before handlers; `docs/events.md` keeps the question open for local chat.
- [`group.name` is absent for a notice of a group the bot does not list] → A test on the name does not hold then; `$ev.group in $groups` and a test by UUID do not need the name.

## Migration Plan

Nothing is saved, so there is nothing to convert. A startup script whose handler for `sent` uses `$ev.to` as an avatar is changed to `sent:im`, or to `$ev.to.Avatar`. Rolling back is running the previous build with the previous script.
