# Design

## Context

The page talks to the bot in two ways:
- **`/api/command`:** commands, as the control socket's request lines. A command marked with the page's own header leaves the log and an RLV override alone. `http::may_be_own` decides which commands may carry the mark, and `lib.rs` refuses the others with a text that lists them.
- **`/api/events`:** an event stream. Its "changed" events (`groups`, `dialogs`, `requests`) carry no data: the bot core polls `take_*_changed` flags after each turn and tells the modules a `Change`. The web module turns that into a hub event for every open page.

The scripting state lives in `russel-handlers` (`scripted.rs`, `scripted/vars.rs`, `scripted/rules.rs`), behind the `Handler` trait of `russel-core`. Its answers are text made for people:
- `global` and `handler NAME param` give one tab-separated line per variable;
- `global NAME show` and `param PARAM show` give a tab-separated head line, then one element to a line;
- `handler list` is tab-separated;
- `sub list` gives one opening line per sub;
- `handler NAME show` and `sub NAME show` give a fixed layout, with bodies indented by two blanks.

An empty listing is a sentence, not an empty answer: `there are no globals`, `there are no handlers`, `there are no subs; …` and ``the handler `NAME` has no parameters``. A scalar without a value is listed as `(no value)`. `handler NAME show` writes `parameters: none`, `filter: none` and `action: none` for what a handler lacks, and its first line is `handler NAME: STATE`. These were checked against the bot for task 1.2.

The page today is one `app.js` (about 4000 lines), with no framework, and builds every row with `textContent`.

## Goals / Non-Goals

**Goals:**
- Build the tab from commands that exist today, without a second, machine-only way to read the scripts.
- Keep every change of the tab a command the operator could type, logged as one.
- Keep the event from flooding the page when actions write a variable on every chat line.

**Non-Goals:**
- **Pause keys, rate limits and paces:** shown on the tab, not edited there; the Console tab still does that.
- **Locals:** they live in a firing and are not shown.
- **XMPP and `rslbot ctl`:** nothing changes for them.
- **Edits by several people at once:** two operators editing one action on two pages is resolved by the last Save, as on the console.

## Decisions

### Read with the existing commands, parsed on the page
The page parses the answers listed above. `handler NAME show` is read only for the filter entries (`  N. TEXT`), the pause line, the state line and the `action:` block. Parameters come from `handler NAME param` and `param PARAM show`, not from the `show` line `name (type) = a, b`, where a comma inside an element would be ambiguous.

**Alternative considered:** a new `script dump` command that answers JSON. It would mean a second format to keep in step with `show`, and a command nobody but the page uses. The `show` layouts are fixed by specs (`event-handlers`, "Showing handlers"; `subroutines`, "Showing a sub"; `handler-bodies`, "A body with blocks shown"). A bot test in `russel-web` pins the exact answers the page parses, so a change of layout fails there before it breaks the page.

### Read lazily: lists always, rows when open
The section lists cost three commands. An opened handler costs `show`, `param`, and one `param PARAM show` for each list or set; an opened global or sub costs one `show`. Only opened rows are read again on the event. This keeps a refresh cheap with many handlers, such as the four `accept-*` handlers and their 16 sets.

### Which reads may be the page's own
`http::may_be_own` gains these:
- `Global(All)` and `Global(On { form: Show })`;
- `Sub(List)` and `Sub(Show)`;
- `Handler(List)`, `Handler(On { form: Show })`, the `param` listing, and `param PARAM show`.

The existing `GlobalRequest::changes` and `SubRequest::changes` already tell reads from changes; the handler side gets the same predicate. The refusal text lists the commands as the spec does.

### One "scripts changed" flag, raised by the handlers
The scripted handlers keep a `changed` flag. It is set:
- in the one place each request is answered with success, for every `global`, `sub`, `handler` and `perms` request that changes something;
- where an action writes a variable;
- where the rate limit disables a handler.

The `Handler` trait gets `take_changed(&mut self) -> bool`, which returns false by default. `Bot` polls it with the others and tells the modules `Change::Scripts`. Firings, sleeps and pauses don't set the flag.

**Alternative considered:** compare `handler list`, `global` and so on before and after each turn. That costs work every turn and still misses changes inside one value.

### At most one event a second, sent by the hub
`Hub::scripts_changed` records that a change waits. It publishes `scripts` at once if none was sent in the last second; otherwise it publishes it when that second is over. The main loop may sleep for up to a minute, so the web module starts a short timer thread for the wait, which sends the module its own `ScriptsDue` event; changes during the wait start no second timer. So a burst of writes gives one event at its start and, at most, one more a second later. It is never more than one second late.

### Bodies in a textarea, saved as one command
The action and a sub's body are shown with the two-blank indent of `show` taken off each line once. Lines inside blocks keep their further indent. Saving sends the field as the body argument of `handler NAME action BODY` or `sub NAME PARAM... BODY`, the one-command forms the control socket takes. The bot checks the whole body and answers with the error of the first wrong line, so the page needs no line-by-line check of its own.

### Enabled handlers: no Save, no filter edit
The page reads the state from `show` and disables the action field, the Save button and the filter controls while the handler is enabled, with a line that says to disable it first. The bot refuses these forms anyway, so a stale page that sends one gets the bot's error. Parameters and the pause period stay usable, as the bot allows them.

### Unsaved edits win over a re-read
Each box and field remembers the value it was last filled with. A re-read fills it only if its text still equals that value. Otherwise the new value is kept aside, and the row shows "changed elsewhere" with a control that loads it. A row whose entry has gone shows "no longer exists" and keeps its text until it is closed.

### Confirmations reuse the payment dialog
The tab reuses the modal of "Confirmation before a payment" in `app.js`, which already focuses Cancel and swallows Escape and outside clicks, with its text given per action.

### Values sent as one argument
Set, Add and Remove send the box's text, or the element as `show` gave it, as one argument. A text with blanks or quotes then reaches the bot as it was typed. The filter box is different: its text is split as a console line splits it, because an expression is many words.

## Risks / Trade-offs

- **[The layout of `show` changes later]** → The page breaks quietly, as the project has no test harness for `app.js`. Mitigation: a `russel-web` bot test sends the tab's reads through the page's route and asserts the exact lines the parser relies on: the state line, `  N. ` entries, `filter: none`, the pause line, `action:` with a block, `sub NAME show` with `end sub`, and the tab-separated param listing. The tab itself is checked in the built-in browser on the test rig.
- **[A set's element as `show` gives it is not what `remove` takes]** → `show` gives an avatar's name lowered, `jane doe`. `remove` reads its values as `add` does, and that name names the same avatar as `Jane Doe` and `jane.doe` (see `variables`, "Removing values and clearing"). A UUID round-trips. A bot test removes both through the page's route.
- **[An action that writes a global on every event]** → With the tab shown, the page re-reads `global`, plus any open rows, once a second. That is three or four small reads a second, quiet in the log. Acceptable; when the tab is hidden the page reads nothing until it is shown again.
- **[The page parses `handler NAME show` of a handler made by `perms`]** → Its action has 25 lines of the short form. Editing it works as for any handler, and `rules.rs` keeps the operator's lines after `accept $ev $locals.grant`. Nothing special is needed.
- **[Opening the row of a handler with many large sets]** → One `param PARAM show` per set. The `accept-script` handler has 16, mostly empty. Acceptable.

## Migration Plan

Nothing to migrate: the tab only adds to the page, and a page left open from before the update keeps working without it until it is loaded again. Rollback is the previous build.
