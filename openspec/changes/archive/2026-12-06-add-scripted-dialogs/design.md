## Context

See `proposal.md` for the motivation. What shapes the approach:

- `dialogs::Dialogs` keeps the dialogs that wait and those that were closed, and a queue of `dialogs::Event`: `Began(Dialog)` when one is read, `Closed(Dialog, Closing)` when one is answered or ignored. A dialog that is replaced, dropped for the bound or lost with the session leaves the list without an event. `Commands::take_dialog_events` drains the queue, and `Bot::pass_changes` does so once in a pass of the main loop and tells the modules (`Change::DialogBegan`, `Change::DialogClosed`), which is how the XMPP gateway and the page learn of a dialog.
- `Commands::dialog_command` answers and ignores. It finds the dialog with `Dialogs::named`, whose argument read as digits is the dialog's number and tells a closed dialog from one that never waited; asks `Limits::dialog_answer` about the channel; and writes its line with `Origin::tag`, which is `handler` for a handler's command. A refused command's line is left out for a quiet origin, a handler's among them.
- A `dialogs::Dialog` has the object's UUID and name, the owner as `Owner::Avatar(name)` or `Owner::Group(name)`, the owner's UUID where the dialog carries one, the text, the channel, and `Kind::Buttons(labels)` or `Kind::Text`.
- For requests the table of events already has what dialogs need: a row's `EventDef::ty` is `Type::Request` in place of `Type::Event`, which makes `$ev` the value `accept` takes, and the scripted handlers drop a firing whose request `handler::View::waits` no longer knows.
- `Type::List` exists for `RequestKind` only. A filter reads a list on the left of `in` and `not in`.
- `events::EVENTS` has 34 rows.

## Goals / Non-Goals

**Goals:**

- A handler is handed every dialog the operator would be shown, at once, and what became of every dialog that was closed.
- An action answers the dialog its event tells of and no other: nothing a script sends can name a dialog.
- The modules are told of dialogs exactly as before, in the same order.

**Non-Goals:**

- An event for a dialog that was replaced or dropped. The modules get none either, and a handler's firing for such a dialog is dropped.
- A dialog named in an action by number, `last`, object or owner. Those forms pick "the latest that fits", which another script's dialog can change between the event and the action.
- A value for one button of a list, such as `$ev.buttons.0`. An index answers by place.

## Decisions

### The events and their types

`events::DialogShown { time, number, object, text, channel, kind, buttons }` as `Event::Dialog`, named `dialog:buttons` or `dialog:text`, and `events::DialogClosed { time, dialog, answer, by }` as `Event::DialogClosed`, named `dialog_closed:answered` or `dialog_closed:ignored`. Six new rows of `EVENTS`, which then has 40: `dialog` and its two events with `ty` as `Type::Dialog`, and `dialog_closed` and its two as plain events with a field `dialog` of the type `Dialog`.

`Type::Dialog` is a record with the fields of a `dialog` event but `type` and `time`, so that `$ev.dialog.object.name` resolves on a `dialog_closed` event. Like `Type::Request` it is not comparable, has no order and no written form. `Type::DialogKind` is the enum. `Type::List(&Type::String)` is named `list<string>`.

`object` is made with `Value::object`: the UUID and the name, `claimed_owner` as the dialog's owner name, and `owner` only where `owner_id` is known, an `Avatar` with that name or a `Group`. An avatar's `display_name` comes from the lookup of known names, as for every other event.

### Whose command closed a dialog

`dialogs::Event::Closed` carries a `SentBy` beside the dialog and how it was closed. `Commands::dialog_command` knows the origin of the command it carries out and hands `Origin::sent_by` to `Dialogs::close`. `Change::DialogClosed` stays as it is: the bot leaves the third value out when it tells the modules.

### Where the events fire

The bot takes the dialogs' events in one helper, which it calls where it has read a dialog (`SessionEvent::Dialog`) and after every command it has carried out, the operator's and a handler's, beside `take_moves` and `take_transactions`. For each event it fires the handlers' event at once and lets the handlers go on, and it keeps the event in a list of its own. `Bot::pass_changes` tells the modules from that list, which has the events in the order they happened.

Alternative considered: fire in `pass_changes`. That is once in a pass, so a `dialog` event would come after later events of the same pass, and the `dialog_closed` of a handler's answer only in the next.

### A firing whose dialog no longer waits

`handler::View` gets a second question, whether the dialog of a number waits, answered from `Dialogs::waiting`. The scripted handlers keep the dialog's number with a firing for a `dialog` event, as they keep a request's, and ask where they ask `waits` today: when the firing's turn comes, before the pause. A `dialog_closed` event keeps no number, so it is never dropped.

### The commands of an action

`Command::DialogAnswer { dialog: Word, label: Word, index: Option<Word> }` and `Command::DialogIgnore(Word)`. `read_step` takes `dialog answer` with two or three words and `dialog ignore` with one, and refuses a written word in the dialog's place, a written index that is not digits, and every other form of `dialog`. `check` asks for a `Dialog`, a `string` and an `int`, and refuses both commands in a handler for a `dialog_closed` event.

`step` builds `DialogRequest::Answer { which, label, index }` and `DialogRequest::Ignore(which)` with the dialog's number in digits as `which`. That is the one form of `<which>` that cannot name another dialog, and it gives the answer "dialog 6 was answered" for one that was closed meanwhile. The standing is `Standing::Held`.

Nothing is added to the operator log by the handlers for an answer that was carried out: the line of `dialog_command` already starts with `handler`. This is as `pay` is, and unlike `accept`, whose line the handlers write.

### `contains` on a list

`check` lets `contains` and `not contains` through when LEFT is a list, and reads RIGHT as the type of its values. The test holds when one value equals RIGHT by the equality of `bot-events`, and with `not` when none does; an absent LEFT fails both, as for every test. `in` on a list stays "every value is listed".

Alternative considered: `Yes in $ev.buttons`. The right of `in` is a list's name or a list the bot keeps, and a written word on the left would be the only place where the left of a test is not a value.

## Risks / Trade-offs

- [Any object near the avatar, or any that can reach it, can show a dialog, and a handler that answers `Yes` to every menu agrees to whatever a script asks] → The README's examples test `$ev.object.owner` against a list of avatars and the buttons, and say why. A dialog whose owner's UUID the simulator does not give has no `owner`, so such a test does not hold and the dialog waits for the operator.
- [A script that answers every answer with a new menu fires the handler without end] → The rate limit disables the handler at 50 firings in a minute. The README shows a pause keyed by `$ev.object`.
- [An answer on channel 0 is said in local chat, and RLV may refuse it] → As for the operator. The refusal is the handler's line in the operator log, and the dialog goes on waiting.
- [`contains` means "a part of" for a text and "one of" for a list] → The scenario "Part of a label" pins it down, and the README says it where it shows the test on `buttons`.
- [A handler's turn can come after the dialog was replaced by a newer one, which fires again] → The stale firing is dropped and the handler acts on the newer dialog, which is what a viewer shows.
- [The purpose line of `script-dialogs` says that the bot answers nothing by itself] → It stays true as written: a handler is the operator's. The follow-up of `tasks.md` has the line reworded at the archive.

## Migration Plan

Nothing to migrate: the six names, `dialog` in an action and a list on the left of `contains` were refused before, and no command, file or answer of the operator's changes. The operator log gains lines that start with `handler: dialog` only where a handler answers.
