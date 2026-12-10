# Tasks

## 1. Baseline

- [ ] 1.1 Run `cargo test --workspace` on the unchanged tree; verify that it passes and write the number of tests at the end of this line (3894 when this change was planned):

## 2. The block reader (`russel-core`: `startup.rs`, a new `body.rs`, `control.rs`)

- [ ] 2.1 The `Block` tracker of `design.md`, "A block reader in `russel-core`": openers (`handler X action`, `try` in front inside a body), `end` / `end action`, the refusals (`end` with other words, `end` with nothing open, `spawn` before an opener, an opener with `-`), and `Done(body)` with the lines joined as written; verify with unit tests in `body.rs` for every scenario of `handler-bodies`, "Closing a block" and "Nested blocks" (the depth after each line, and the refusal texts)
- [ ] 2.2 `startup::read` gathers a block into one `Written` command `["handler", NAME, "action", BODY]` numbered by its opening line, refuses a script that ends inside a block (naming the opening line) and `handler NAME action -`; verify with tests in `startup.rs` for "A block in the script", "A comment inside a block", "The body read from elsewhere" (`startup-script`) and "A block that does not close" and "End with nothing open" (`handler-bodies`)
- [ ] 2.3 `control::handler_request` answers `["action"]` and `["action", "-"]` with errors naming `rslbot ctl handler NAME action [-]`; make it `pub` for `read_step`; verify with a decode test for "A client that sends the form" of `handler-bodies`
- [ ] 2.4 `StepCheck` and `LineChecker` (the block tracker, `control::split`, `Request::decode` on the words without `try`/`spawn`, and the injected check with the innermost handler's name); a line ending inside quotes is an error; verify with unit tests driving a `LineChecker` with a stub `StepCheck` through a nested body, a wrong line that leaves the depth unchanged, and `cancel` left to the caller

## 3. Blocks and handler forms in actions (`russel-handlers`: `scripted.rs`)

- [ ] 3.1 `read_action` reads the one-argument form with blocks; `read_step` turns `handler X action BODY` into `Command::Handler` after checking BODY with `read_action(X, ..)`, and refuses a spawned block; verify with tests for "A block as the one argument" (`event-handlers`), "Quotes inside a block", "Indented lines", "A command that is not for an action", "This in a nested block" and "A spawned block" (`handler-bodies`)
- [ ] 3.2 `read_step` takes every changing `HandlerForm` on any target through `control::handler_request`, keeps `PauseStart` and `Write` for the forms that read values, refuses `list`, `show`, `param` alone and `param P show`; `Target::read` no longer limits targets to the family; update the tests that asserted "an action reaches its own family only"; verify with tests for "Another family", "A form that only answers", "A form that is the operator's" and "The handler by another word"
- [ ] 3.3 Carrying out `Command::Handler` through `carry_out` as the firing handler's, logging `handler <firing>: <answer>`, and a refusal handled with `try`; after the step the firing finds its handler again by name and stops if it is gone; verify with tests for "A handler made by an action" (with a fake clock: `tick tock`, then `tock tick` a second later, each minute), "A second firing of the same action", "Words taken as written", "A handler that deletes itself", "A parameter of another family" and "…that is not there", and "Enabled by an action" (the log line)
- [ ] 3.4 `enable` limits its write and `pause start` checks to the family, and checks a block's lines only when its own handler is enabled; verify with tests for "A parameter of another handler that is not there yet" and "A block checked against its own event", and that every existing scenario of "Enabling a handler" still passes
- [ ] 3.5 `show` gives a nested block indented with `end action`, and the answer to `action` gives the lines joined with `; `; verify with a test for "Shown" (`handler-bodies`) and that "Both marks" still gives the action back as written
- [ ] 3.6 Export `check_step(handler, words)`; verify with a unit test that it accepts and refuses what `read_step` does for `quit`, `say hi` and `handler this pause reset`
- [ ] 3.7 A bot test with the startup script of the proposal (with `$ev.text` and `sleep 1s`), an im `start` from Jane Doe, and a minute of fake time: `starting timer`, then `tick tock` and `tock tick`; verify that it passes (beside the startup script's handler bot tests)

## 4. `rslbot ctl` (`russel-bot`: `main.rs`, `Cargo.toml`)

- [ ] 4.1 Add `rustyline` to the workspace and to `russel-bot` with the smallest feature set that has `readline_with_initial`; verify that `cargo build -p russel-bot` succeeds and `cargo tree -p russel-bot` shows it only there
- [ ] 4.2 Catch `handler NAME action` and `handler NAME action -` in the `ctl` arguments; for the first check the name and probe `handler NAME show`, then run the `LineChecker` with `check_step` in a `rustyline` loop (prompt `">"×depth + " "`, wrong line offered again, `cancel` / Ctrl-C / Ctrl-D → `nothing was set`, status 1), and send the body at the outer `end`; verify with tests on a function that drives the loop through an injected line source for "The first prompt", "Inside a nested block", "No such handler", "An unknown command", "A line that ends inside quotes", "The body set", "The bot refuses the body" and "Ctrl-D"
- [ ] 4.3 With stdin not a terminal, read lines without prompts and stop at the first wrong line or at the end of input with a block open; verify with tests for "A wrong line from a pipe" and "No end"
- [ ] 4.4 `-` reads stdin to its end and sends it as the one argument, refusing one that is too long before connecting; verify with tests for "From a file" and "A wrong line in the file", and that `rslbot ctl --help` names both forms

## 5. Web console (`russel-web`: `lib.rs`, `http.rs`, `assets/`)

- [ ] 5.1 `russel_web::start` takes a `StepCheck`, and `russel-bot` passes `check_step`; `/api/console` answers `handler NAME action[ -]` with `{ ok, body: { handler, whole } }` after an own `handler NAME show`; the new route `/api/console/body` replays the taken lines plus the new one and answers an error, the depth, or the answer of the carried-out command; verify with tests in `tests.rs` / `bot_tests.rs` for "The strip", "A nested block on the page" (the depth), "A wrong line", "Set from the page", and a NAME that is no handler
- [ ] 5.2 `app.js`, `index.html`, `style.css`: the strip with the opening line in a smaller font and a cancel control, the prompt label, body lines in the output after their prompt, the box kept on an error, `cancel` as a line, and for `-` a `<textarea>` in which Enter starts a new line and only Send posts to `/api/command`, kept with its text on an error; verify in the browser pane against a running bot (or the page tests, where they exist) for "Enter in the field", "Sent with the button", "An error in the field", "Given up", "A body line" and "Enter in the field of a body" of `web-ui`, on a phone width too

## 6. XMPP control contact (`russel-xmpp`: `gateway.rs`, `lib.rs`)

- [ ] 6.1 `russel_xmpp::start` takes a `StepCheck`, and `russel-bot` passes `check_step`; the per-owner `Writing` state of `design.md`, opened after an own `handler NAME show`, fed line by line per message with one answer per message, `cancel`, the 10-minute give-up on the gateway's tick, and `-` taking the next message whole; verify with tests in `bot_tests.rs` for "Lines over XMPP", "A wrong line over XMPP", "A pasted body", "Closed over XMPP", "The next message", "Another owner's command", "Forgotten" and "A body opened" (`xmpp-gateway`)

## 7. Documentation

- [ ] 7.1 README: "Startup script" shows a block; "Actions" (around line 5614) replaces the quoted multi-line example with a block, keeps a line saying that the one-argument form reads the same, and gives the timer example of the proposal with `$ev.text` and `sleep 1s`, including what a second firing does; a new subsection on writing a body with `rslbot ctl` (interactive and `-`), the web console and XMPP, with `cancel`; "More commands in an action" lists every changing `handler` form on any handler; verify that every command line the README gives for blocks is one a test of groups 2 to 6 runs
- [ ] 7.2 `docs/events.md` (where it lists the commands of an action, if it does): every changing `handler` form, on any handler, and the block; verify that it matches `ACTION_COMMANDS` in `scripted.rs`

## 8. Integration

- [ ] 8.1 `cargo test --workspace` and `cargo clippy --workspace --all-targets`; verify both pass and that the test count is above the baseline of 1.1
- [ ] 8.2 On the rig (see the rig run recipe): the startup script of 3.7, an IM `start`, a few ticks seen in local chat; then `rslbot ctl handler test2 action` typed in a terminal with a wrong line fixed in place, a nested block, and `end`; `rslbot ctl handler test2 action - < body.rsl`; the same body on the web console in both modes, and over XMPP if the rig has the component; verify each answer and the operator log lines `handler test: handler timer1: …`, and record the rows in `docs/test-rig.md` under "Handler bodies", with what the rig did not cover
