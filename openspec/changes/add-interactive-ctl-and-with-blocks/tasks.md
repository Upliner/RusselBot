# Tasks

## 1. Baseline

- [x] 1.1 Run `cargo test --workspace` on the unchanged tree; verify that it passes and write the number of tests at the end of this line: 3951

## 2. `quit` becomes `shutdown` (`russel-core`, `russel-handlers`, `russel-web`, `russel-xmpp`)

- [x] 2.1 Rename `Request::Quit` to `Request::Shutdown` in `control.rs`, decode `shutdown`, and answer `quit` with an error naming `shutdown`; update every match on it (`commands.rs`, `bot.rs`, `startup.rs`), the RLV exemption lists, `CTL_USAGE` and every test that sends `quit`; verify with decode tests for "Shutdown while seated" and "Quit while seated" (`avatar-commands`), a startup-script test for "Quit in the startup script" and "Quit at the end", and that `cargo test --workspace` passes
- [x] 2.2 `check_step` and the action checker name `shutdown` among the commands an action may not use; verify with the tests for "Not for an action" (`event-handlers`) and "A command that is not for an action" (`handler-bodies`)
- [x] 2.3 The web and XMPP bot tests that stop the bot send `shutdown`; add a test each that `quit` is refused with an error naming `shutdown` and the bot keeps running ("Quit" of `web-server` and of `xmpp-gateway`); verify that they pass
- [x] 2.4 Replace `quit` with `shutdown` in `README.md` (command table, RLV lists, sleep and startup-script paragraphs), `docs/events.md` and `docs/test-rig.md` (keeping past results as they were run, with a note on the rename); verify with `grep -rn '\bquit\b' README.md docs` that every hit left is about the rename or the interactive `rslbot ctl`

## 3. `#` comments (`russel-core`: `control.rs`, `startup.rs`)

- [x] 3.1 One helper that finds where a line's comment starts (a `#` that starts a word and is followed by a blank or the end of the line, outside quotes, `${…}` and `$"…"`), used by `control::split` to stop there and by `startup::ends_quoted` so that a quote after the comment is ignored; verify with `split` tests for `say hello # x`, `say issue#1`, `say "#1"`, `accept tp #7`, `attach #RLV/Collar`, `say ${a # b} c # d` and `# only`, and a scanner test for `say hi # it's "odd`
- [x] 3.2 `commands_of` skips lines that are blank once the comment is removed, and a comment after the closing quote of a two-line argument ends the command; verify with `startup.rs` tests for every new and changed scenario of `startup-script`, "Script lines" and "Arguments of a command" (`say #1 is here` still says `#1 is here`)
- [x] 3.3 Search the repository's configs, example scripts, test-rig scripts, README examples and tests for a word-start `#` followed by a blank inside commands, and quote them; verify that `cargo test --workspace` passes and `grep` finds no such `#` in a command example
- [x] 3.4 Document comments in `README.md` (startup script, handler bodies, console, XMPP), with the BREAKING note, `say hi # there` and `accept tp #7`; verify that the README examples read under the new rule

## 4. The block reader (`russel-core`: `body.rs`, `startup.rs`)

- [x] 4.1 `body::Reader` as in `design.md`, "One block reader": `With` and `Body` frames, a scope per body, dot expansion with `try`/`spawn` in front, `with` refusals (`with` alone, `try with`), `end` / `end action` / `end with` closing down to the innermost frame of their kind, the refusal texts, and `finish()`; verify with unit tests in `body.rs` for every scenario of `with-blocks` from "Opening a with block" to "Closing a with block", and of `handler-bodies`, "Closing a block"
- [x] 4.2 Move the word-quoting helper from `scripted::written` into `russel-core` and use it for the text of an expanded command; verify that the `scripted` tests that show actions still pass
- [x] 4.3 `startup::read_as` runs its commands through a `Reader`, numbers a dotted line by its own line, logs expanded text, and closes open blocks at the end of the script in place of the "has no `end`" error; verify with tests for "A block left open" and "A with block in the script" (`startup-script`), "A block that does not close", "End action closes the with blocks inside" and "End with closes a body inside it" (`handler-bodies`), "Left open at the end", "A wrong command" and "Too many dots" (`with-blocks`), and the example of the proposal
- [x] 4.4 `LineChecker` wraps the `Reader`: the prompt has one `>` per open frame, `StepCheck` runs on expanded commands, and the body keeps its lines as written; verify with unit tests for "Inside a with block" and "Too many dots" (`handler-bodies`)

## 5. `with` in handler bodies (`russel-handlers`: `scripted.rs`)

- [x] 5.1 `read_body` (through `startup::read_body`) gives expanded steps, so `show` and the `action` answer give the commands written out in full, without `with` lines, dots or comments; verify with tests in `scripted/tests/blocks.rs` for "Shown in full", "Dots inside a body", "The outer blocks after the body", "Outer dots in a body", "Try in front" and "A sleep between touches" (`with-blocks`), and "A comment after a line" (`handler-bodies`)
- [x] 5.2 A bot test with the proposal's startup script (the `imding` and `sttc` handlers, `attachments_restored` fired by the fake rig): the touches go to `Eyes buttons` faces 7, 7, 4, 4, then `staticposeF` face 4, `staticposeG` face 2 and `BTN_Free` twice, one second apart; verify that it passes beside the other startup-script handler bot tests
- [x] 5.3 Document `with` blocks, `end with`, `end KIND`, and blocks closing at the end in the `README.md` sections on the startup script and handler bodies, with the proposal's example; verify that the example is the one the bot test of 5.2 runs

## 6. `rslbot ctl` (`russel-bot`: `ctl.rs`, `main.rs`)

- [x] 6.1 `rslbot ctl handler NAME action` from a pipe closes open blocks at the end of input and sends the body; verify with tests for "No end" and "A wrong line from a pipe" (`handler-bodies`)
- [x] 6.2 `ctl::shell` with an injected line source: the prompt `rslbot> ` and one `>` per open frame, the local check through `Request::decode` with the wrong line offered again, commands sent and answers printed, `help`, `exit` / `quit` / `end` with no block open / Ctrl-D leaving with status 0, Ctrl-C emptying the line, a body opened after a `handler NAME show` probe and given up by `cancel` / Ctrl-C / Ctrl-D, `handler NAME action -` refused, and the earlier lines; verify with tests for every scenario of `ctl-shell` from "The prompt" to "Help at the prompt", "End leaves the prompt" and "End closes a block first" among them, and "The prompt in a with block" (`with-blocks`)
- [x] 6.3 Piped input to `ctl::shell`: read as a script (quoted line ends, comments, blocks closed at the end), each command sent when it is complete, the first wrong line or refusal stopping with its line number and status 1, a stray `end` refused, `exit` / `quit` ending with status 0; verify with tests for "A file of commands", "A body that is not closed", "Refused by the bot", "A line that does not read", "A stray end in a script" and "Quit in a script"
- [x] 6.4 `sleep` carried out by the shell, at the prompt and from a pipe, and Ctrl-C ending a sleep at the prompt; verify with tests on an injected clock for "Sleep between commands" and "Not a duration" (`ctl-shell`) and "At the prompt of rslbot ctl" (`command-timing`)
- [x] 6.5 `run_cli` sends `ctl` with no arguments to the shell, and `rslbot ctl --help` and `CTL_USAGE` describe the shell, `with`, comments and `shutdown`; replace the test `ctl_without_a_command_is_a_usage_error`; verify with tests for "No command", "Number sign as an argument" and "Usage" (`control-socket`)
- [x] 6.6 Document the interactive and piped `rslbot ctl` in `README.md` (leaving, `help`, `sleep`, blocks at the prompt); verify that the documented session runs as written against the test rig

## 7. Web console (`russel-web`: `lib.rs`, `assets/`)

- [x] 7.1 The console route takes the open lines the page holds with each new line, replays them through a fresh `Reader`, and answers with a command's answer, a block opened or closed (with the open lines and the depth), a body line taken, or the body's command answered; fold `Route::ConsoleBody` / `body_line` into it, and treat a line that is only a comment as nothing; verify with tests in `tests.rs` / `bot_tests.rs` for "A comment" (`web-server`), "A with block on the page" and "Closing on the page" (`with-blocks`), and that the existing `handler-bodies` web scenarios still pass
- [x] 7.2 `app.js` keeps the open lines, shows them in the strip with the prompt depth, and the cancel control and `cancel` drop them all; verify in the browser pane against a running bot for "A with block on the page", "Closing on the page", a body opened with `.. action` under a with block, and "Given up", on a phone width too

## 8. XMPP control contact (`russel-xmpp`: `gateway.rs`)

- [x] 8.1 The per-owner `Writing::Lines` becomes a `Reader` kept while any frame is open: `with` lines answered with the prompt, commands answered with their answer and the prompt, `ok` when the last with block closes, a comment-only message answered `ok`, and the 10-minute timer giving up a body with its message and closing with blocks without one; verify with tests in `bot_tests.rs` for "Over XMPP", "Closed over XMPP" and "Another owner" (`with-blocks`), "A comment" (`xmpp-gateway`), and that the existing body scenarios still pass

## 9. Integration

- [x] 9.1 Run `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `openspec validate add-interactive-ctl-and-with-blocks --strict`; verify that all pass and that the number of tests has grown from 1.1
- [x] 9.2 On the test rig: start the bot with the proposal's script as `startup` and check the `startup:` log lines and `handler sttc show`; pipe a `with` script into `rslbot ctl`; use the interactive prompt for a body, `help`, `sleep 2s` and `quit`; and run `rslbot ctl shutdown`; record each check in `docs/test-rig.md`; verify that every row passes

## Workflow follow-up

- Archive the change after review, and check that the archived specs read well, especially the renamed `Shutdown command`.
