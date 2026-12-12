# Tasks

## 1. Baseline

- [x] 1.1 Run `cargo test --workspace` on the unchanged tree; verify that it passes and write the number of tests at the end of this line: 3997

## 2. Fields after entity variables (`russel-handlers`: `scripted.rs`, `scripted/vars.rs`)

- [x] 2.1 The path reader accepts a field after `$params.N`, `$globals.N` and `$parent.params.N`. For an `Avatar`, `Object` or `Group` variable, the value is read as the matching cast reads what the variable holds (by UUID or by name, a lazy value with its methods), and `uuid` of a value kept by UUID needs no lookup. Another type is refused when the variable exists as the command is added or set, and by `enable` otherwise. Verify with tests in `scripted/tests/` for every scenario of "An avatar, an object or a group kept in a variable, with a field", "A field after a variable", "A field after an avatar", "A field after it" and "A field after a text" (`event-handlers`)
- [x] 2.2 Document fields after `Avatar` / `Object` / `Group` variables in `docs/events.md` and the `README.md` handler section, with the note on one-word accounts and `Resident`; verify that each documented example is one that a test of 2.1 runs

## 3. The block reader (`russel-core`: `body.rs`)

- [x] 3.1 `Frame::If { has_else }` and `Frame::Sub { name }`, with `kind()` reading `if`, `elif`, `else`, `sub`, `end if` and `end sub`, as in `design.md`, "Two more frame kinds". Branch lines close the `with` blocks of their branch, `try` / `spawn` in front of `if` is refused, `sub` is refused unless the stack is empty, the `end …` refusal texts name all five forms, and dots scope to body or sub frames. Verify with unit tests in `body.rs` for the scenarios of `if-blocks` from "Opening an if block" to "Closing an if block", "Closing a sub block" (`subroutines`), the changed "Closing a block" (`handler-bodies`) and the new scenarios of `with-blocks`
- [x] 3.2 Top-level `if` and `sub` blocks become `Pending` commands: `["if", TEXT]`, and `["sub", NAME, PARAM…, BODY]`, with `-` refused as for bodies. `prompt`, `open_lines`, `heads` and `finish()` follow. `LineChecker` writes any outer block kind and gives its opening line. Verify with unit tests that read the request's example and the scenarios "In the startup script" (`if-blocks`) and "A sub block" (`subroutines`) into the expected commands, and that the prompts for "The prompts" (`if-blocks`) come out as `>`

## 4. Requests and the startup script (`russel-core`: `control.rs`, `startup.rs`)

- [x] 4.1 `Request::Sub` (list / show / delete / define, telling a body from a parameter), `Request::Call { name, args, explicit }` and `Request::If(text)`. An unknown first word that reads as a sub name decodes to `Call { explicit: false }`, and `if` with more than one argument is refused. `name()`, `CTL_USAGE` and the help list cover the new commands. Verify with decode tests for "One line" and "No body on the socket" (`subroutines`), "Sent as one argument" and "Words of a condition" (`if-blocks`), and the unknown-command text naming `call`
- [x] 4.2 `startup::read_as` settles bare calls against the subs that earlier lines define, counts `sub` as a setting command and `if` / `call` as none, and refuses `sub … -`. Verify with `startup.rs` tests for the new and changed scenarios of `startup-script`, "Script lines", "Commands the script takes" and "Setting commands run before the first login" ("A sub and its call", "A call before the sub", "An if block in the script", "Subs from the start", "An if block ends the head")

## 5. Steps as a tree (`russel-handlers`: `scripted.rs`, `scripted/rules.rs`)

- [x] 5.1 `Command::If` and `Command::Call`, and `Step.line`. `read_body` builds them, reusing the `filter expression` parser for conditions, refusing `$ev` / `$parent.params` / `this` / `parent` in sub mode, and resolving bare sub names through a lookup the caller hands in. `check_step` takes `if` blocks and calls, and refuses `sub` in an action. `Step::lines` indents recursively and writes calls with `call`. Verify with tests in `scripted/tests/blocks.rs` for "An if block shown", "Not as written" (`if-blocks`), "A call shown" (`subroutines`), the two new show scenarios of `handler-bodies`, "An if block in an action" and "A sub is not defined by an action" (`event-handlers`)
- [x] 5.2 The firing's index becomes a `Cursor` of frames, with flat actions running through a single frame and no `If` or `Call` yet (`design.md`, "One engine"). Verify that `cargo test --workspace` passes with the test count from 1.1 and no test changed

## 6. If blocks in actions (`russel-handlers`)

- [x] 6.1 The cursor reads an `If` step: conditions in order with the filter's three outcomes and its `Need` lookups through `resolve`, values read as a command at that place reads them, the chosen branch pushed as a frame, and `must()` failing the run. Verify with tests in a new `scripted/tests/ifs.rs` for every scenario of "Which branch is carried out", "When a condition is read", "A failed lookup in a condition" and "The commands of a branch" (`if-blocks`)
- [x] 6.2 `enable` checks conditions against the event, and the event restrictions over every branch. A global that a condition names counts as read. Verify with tests for "An if block in a handler body" (`if-blocks`), "A message in a branch for every message", "A condition that does not fit" and "A global an if block names" (`event-handlers`)
- [x] 6.3 Document `if` blocks in actions in `README.md` and `docs/events.md`: branches, conditions as filter expressions, not-decided conditions passing on, and how `show` gives them; verify that each documented example is one that a test of 6.1 or 6.2 runs

## 7. Subs and calls from actions (`russel-handlers`)

- [x] 7.1 `Handlers.subs` with define / replace (keeping its place) / list / show / delete, and the operator log lines. Check at definition: parameters and their types, the commands of a sub, `$params`, globals, called subs existing, no cycle. Verify with tests in a new `scripted/tests/subs.rs` for "Sub command", "Subs are not saved", "Defining a sub", "The name of a sub", "Parameters of a sub", "The commands of a sub", "A sub has no event and no handler", "The parameters in a sub's body", "Checking a sub", "No cycle of calls", "Listing the subs" and "Showing a sub" (`subroutines`)
- [x] 7.2 The cursor carries out a `Call` that is waited for: the sub snapshotted as the call starts, arguments read into typed `Vars` read as `$params`, a refusal unwound with the sub's name and line, `try`, and `disable` ending a sleeping call. `spawn call` starts a run of its own in `Handlers.runs`, which holds back the events of its flights. Verify with tests for "Carrying out a call", "The sub a call carries out", "Try and spawn in front of a call", "A call from an action", "The arguments of a call" ("A value of the firing", "A value of another type") and "An if block in a sub body" (`subroutines`, `if-blocks`)
- [x] 7.3 `enable` walks the transitive calls: the sub exists, its arguments fit, the event restrictions hold for every command reached, and the subs' globals join the read set. Replace and delete check enabled callers and calling subs. Verify with tests for "Enabling a handler that calls a sub", "A call of a sub that is not there yet", "Changing a sub that enabled handlers call", "Deleting a sub" (`subroutines`), and "A movement through a sub" and "A sub that is not there" (`event-handlers`)
- [x] 7.4 Document subs, `call`, bare calls, `try` / `spawn call`, and what is checked when, in `README.md` and `docs/events.md`, with the request's example; verify that the example is one that a test of 7.2 runs

## 8. The operator's calls and top-level if blocks (`russel-core`: `handler.rs`, `bot.rs`; `russel-handlers`)

- [x] 8.1 `Handler` gets a way to take a command and answer it later (`design.md`, "The operator's runs are answered later"), and `bot.rs` routes `Call` and `If` through it. The run's jobs are carried out as the operator's (RLV refusals with the override hint, the exempt call making every job free, placement mode, operator log lines), and its answer is the texts of the answers, or the error naming the sub or block and its line. Verify with bot tests for "A call by the operator", "The answer of a call by the operator", "Values in a call at top level" (`subroutines`), "An if block at top level", "What a top-level condition reads" and "The answer of a top-level if block" (`if-blocks`), and "In a sub called from the page" (`command-timing`)
- [x] 8.2 Document top-level `if` blocks and operator calls in `README.md` (startup script, console, XMPP, `rslbot ctl`), including that a long call holds its slot until `spawn call` is used; verify that the documented session runs in a bot test

## 9. `rslbot ctl` (`russel-bot`: `ctl.rs`)

- [x] 9.1 The line check asks the bot `sub NAME show` for a first word that is no command, caching per run, and sends the line as a call. `sub NAME PARAM…` with no body, or with `-`, takes the body with `write the sub body`. `if` blocks at the prompt and from a pipe are sent at their close. `call`, bare calls and `if` wait without the 90-second limit. Verify with tests on an injected line source and a fake socket for the changed scenarios of `ctl-shell` and `handler-bodies` ("An unknown command", "A sub's name", "Call of a sub that is not there yet", "Else in the wrong place", "A sub at the prompt", "An if block at the prompt"), "Writing a sub at each interface" (`subroutines`), and "A sub body asked for" and "A call that takes longer than 90 seconds" (`control-socket`)
- [x] 9.2 Update `rslbot ctl --help` and the `README.md` section on `rslbot ctl` for `sub`, `call` and `if` blocks; verify with the "Usage" test and by running the documented commands against the test rig

## 10. Web console and XMPP (`russel-web`, `russel-xmpp`)

- [x] 10.1 The console route and `app.js` take any outer block. The strip shows its opening line, the prompt counts `if` / `sub` frames, cancel gives it up, and a bare call is settled by the bot. Verify with `russel-web` bot tests for "Given up on the page" (`if-blocks`) and "Without call" (`subroutines`), and in the browser pane against a running bot for a sub block and an `if` block written line by line
- [x] 10.2 `Writing::Lines` in the XMPP gateway keeps any outer block, with prompts, the 10-minute expiry and `cancel`. Verify with `russel-xmpp` bot tests for "Over XMPP" (`if-blocks`) and a sub written over XMPP and then called

## 11. Integration

- [x] 11.1 Run `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `openspec validate add-if-and-sub-blocks --strict`; verify that all pass and that the test count has grown from 1.1
- [x] 11.2 On the test rig: start the bot with a startup script that defines the request's sub (with a two-word avatar), a handler that calls it from an `if` block, and a top-level `if` on a global. Check `sub list`, `sub NAME show` and `handler NAME show`, trigger the handler, run `rslbot ctl spawn call …`, and refuse a `sub NAME delete` while the handler is enabled. Record each check and its outcome in `docs/test-rig.md`

## Workflow follow-up

- Archive the change after review, and check that the archived `event-handlers` spec reads well around "A variable as a value" and its new field requirement.
