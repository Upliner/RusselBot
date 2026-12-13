# Tasks

## 1. Baseline

- [x] 1.1 Run `cargo test --workspace` on the unchanged tree; verify that it passes and write the number of tests at the end of this line: 4181 (and 1 ignored)
- [x] 1.2 Check the answers the page will parse, against a bot in the `russel-web` rig, and record any that differ from `design.md` there before going on:
  - `global`, `global NAME show`;
  - `handler list`, `handler NAME show` (with parameters, an empty filter, two entries, a pause key, and an action with a `for` block);
  - `handler NAME param`, `param PARAM show`;
  - `sub list`, `sub NAME show`;
  - `handler NAME filter expression $ev.offline == false`, a single test as an expression.

## 2. The event of the scripts (`russel-handlers`, `russel-core`, `russel-web`: `hub.rs`, `lib.rs`)

- [x] 2.1 The scripted handlers raise a `changed` flag on every change named in `design.md`, "One scripts changed flag": a `global`, `sub`, `handler` or `perms` request that changed something, an action that writes a variable, and the rate limit disabling a handler. No read, firing, sleep or pause raises it. `Handler::take_changed` returns and clears it. Verify with `scripted/tests` tests: each kind of change raises it once, and `show`, `list`, a firing that writes nothing and a pause raise none.
- [x] 2.2 `Bot` polls `take_changed` of its handlers after a turn, beside the other flags, and tells the modules `Change::Scripts`. Verify with a `russel-handlers` bot test that a module sees `Change::Scripts` after `global x type int` and after an action's `global x set 1`.
- [x] 2.3 `Hub::scripts_changed` publishes the `scripts` event at once, or at the end of the second since the last one, and keeps none for later pages. Verify with `hub.rs` tests for "Many changes at once", "Page opened later" and an event that comes one second late at most, and with a `russel-web` bot test for "Changed from elsewhere" and "Written by an action" (`web-server`).

## 3. The page's own reads (`russel-web`: `http.rs`, `lib.rs`; `russel-core`: `control.rs`)

- [x] 3.1 `may_be_own` accepts the reads of `web-server`, "Requests the page makes by itself", and refuses the changes, with `HandlerRequest` given a predicate like `GlobalRequest::changes`. The refusal text lists every command the spec names. Verify with `tests.rs` cases for each accepted read, for `global trusted add "Jane Doe"`, `sub twice delete` and `handler greet enable` refused when marked, and the scenario "A read of the Scripts tab".
- [x] 3.2 A bot test pins the lines the page parses (`design.md`, "Risks"). Through `/api/command` and marked as the page's own, it reads:
  - a handler with two parameters (one a set), two filter entries, a pause key and a `for` block in its action;
  - a sub with an `if` block;
  - two globals.
  
  It asserts the state line, the `  N. ` entries and `filter: none`, the pause line, the `action:` block, `end sub`, and the tab-separated listings. It also checks that `global trusted remove` with `jane doe`, as `show` gives it, removes the element added as `"Jane Doe"`.

## 4. The tab and the Global variables section (`russel-web`: `assets/index.html`, `app.js`, `style.css`)

- [x] 4.1 The Scripts tab in the order of `web-ui`, "Tabs", with its three sections, refresh buttons and empty texts. The reads of "Reading what the tab shows" and "Reading an opened row", marked as the page's own, follow the `scripts` event. Rows and typed text are kept across tabs. Add a `tests.rs` test that the served page has the tab links in the order of "Tabs", Scripts among them. Verify in the built-in browser against a test-rig bot: "A bot with no scripts", "Typed and kept", "Changed from rslbot ctl" and "Quiet log".
- [x] 4.2 The globals: the list, the form that makes one (types offered from a `<datalist>`), the opened value with Set, the elements with Remove and Add, Clear and Delete behind the tab's confirmation (the payment modal, reused). Every value is shown with `textContent`. Verify in the browser:
  - every scenario of "The list of globals", "Making a variable", "The value of an opened variable", "The elements of an opened list or set", "Clearing a list or a set" and "Deleting a variable";
  - "Confirmations of the Scripts tab";
  - "Script text is shown as text".
- [x] 4.3 Unsaved text kept over a re-read, with "changed elsewhere" and a control that loads the new value, and "no longer exists" for a deleted entry, as `design.md` says. Verify in the browser with the two scenarios of "Edits are not overwritten", on a global's box.

## 5. The Subroutines section (`russel-web`: `app.js`)

- [x] 5.1 The list of subs, the opened sub (box and field, body without the two-blank indent), Save, the form that defines one, and Delete behind the confirmation. Verify in the browser:
  - the scenarios of "The list of subs", "An opened sub", "Saving a sub", "Defining a sub on the tab" and "Deleting a sub";
  - that a sub with an `if` block round-trips unchanged through open and Save;
  - "Edits are not overwritten" on a body.

## 6. The Event Handlers section (`russel-web`: `app.js`)

- [x] 6.1 The list of handlers with their state (rate-limited set apart), the form that makes one (events offered from a `<datalist>`), Enable and Disable, and Delete with its confirmation naming the dependent handlers. Verify in the browser with the scenarios of "The list of handlers", "Making a handler on the tab", "An opened handler", "Enabling and disabling on the tab" and "Deleting a handler".
- [x] 6.2 Parameters of an opened handler, with the controls of the globals and the form that makes one, usable while the handler is enabled. Verify in the browser with "A set of an enabled handler" and "A parameter made".
- [x] 6.3 The filter, the pause period and the action, with the enabled state locking the filter and the action. Verify in the browser with the scenarios of:
  - "The filter on the tab", "The filter of an enabled handler" and "The pause period on the tab";
  - "The action on the tab", "Saving an action" and "The action of an enabled handler";
  - "The tab's changes are the operator's commands".
  
  Also check that the action of `accept-script` opens, and that a line added after `accept $ev $locals.grant` and saved is kept by the next `perms autoaccept`.
- [x] 6.4 The page fits a 360-pixel screen with the Scripts tab open (`web-ui`, "The page fits a phone"). Verify in the built-in browser at the mobile preset, with an opened handler whose action has long lines.

## 7. Documentation and integration

- [x] 7.1 README, in the web interface's section, covers the Scripts tab:
  - its three sections and what each can change;
  - that the action and the filter are changed only while a handler is disabled;
  - that the tab follows changes made elsewhere, at most once a second.
  
  Where the README speaks of the page's own refreshes ("an override left in place by the page's own refreshes"), name the tab's reads among them. Verify by reading it against `web-scripts` and `web-server`.
- [x] 7.2 Run `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check` and `openspec validate add-web-scripts-tab --strict`; verify that all pass and that the test count has grown from 1.1.
- [x] 7.3 On the test rig (see `docs/test-rig.md`), drive the Scripts tab in the built-in browser against a bot whose startup script has a global set, a sub with an `if` block and an enabled handler with a `for` block:
  - make, set, add to, remove from and delete a global;
  - edit and save a sub;
  - disable a handler, edit its filter and action, set its pause, and enable it again;
  - watch a change made with `rslbot ctl` appear.
  
  Record the rows and their results in a new section of `docs/test-rig.md`, with what the rig cannot show.

## Workflow follow-up

- Archive the change with `/opsx:archive` once every task is done.
