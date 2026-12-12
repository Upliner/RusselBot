# Tasks

## 1. Baseline

- [x] 1.1 Run `cargo test --workspace` on the unchanged tree; verify that it passes and write the number of tests at the end of this line: 4104 (and 1 ignored)

## 2. The block reader (`russel-core`: `body.rs`)

- [x] 2.1 `Frame::For` with `kind()` reading `for NAME in VALUE`, `end for` (`Close::For`), and the refusals of a malformed `for` line and of `try`/`spawn` in front of it, as in `design.md`, "The block reader gets `For`". The `end …` refusal names `end for`. Verify with unit tests in `body.rs` for "Opening a for block" and "Closing a for block" (`for-blocks`) and the changed scenarios of "Closing a block" (`handler-bodies`)
- [x] 2.2 `local` and `return` outside every block: refused unless the reader runs for the startup script (where only `local` is taken), with `try`/`spawn return` and `return WORDS` refused everywhere. Verify with unit tests for "Local outside a block" (`local-variables`), "The return command" and "Alone at the prompt" (`return-command`)
- [x] 2.3 A top-level `for` becomes a `Pending` (`["for", TEXT]`), and `prompt`, `open_lines`, `heads` and `LineChecker` count `For` frames. Verify with unit tests that read the request's `for` example and "The prompts" (`for-blocks`) into the expected command and prompts

## 3. Requests and the startup script (`russel-core`: `control.rs`, `startup.rs`, `bot.rs`)

- [x] 3.1 `Request::For(text)`, refused with more than one argument, and `Request::Local { name, form }`. The help list and `CTL_USAGE` name `for`, `local` and `return`. Verify with `control.rs` tests for "A for block on the control socket" (`for-blocks`) and "On the control socket" (`local-variables`)
- [x] 3.2 `local` is a setting command, and `Handler::in_script` marks the script's commands for the handlers module, the head and the rest alike, with `Handler::script_ended` called after the last line and when a refusal stops the script. Verify with `startup.rs` / bot tests for "A local of the script before the first login" (`startup-script`), with the existing startup tests passing unchanged

## 4. Locals (`russel-handlers`: `scripted.rs`, `scripted/vars.rs`, `scripted/template.rs`)

- [x] 4.1 `Home::Locals` and the `locals` root in `Word::read` and templates. `$locals` is refused in a filter, a pause key and a kept template. Verify with tests for "A local in a filter" (`event-handlers`) and for a kept template that names `${locals.x}`
- [x] 4.2 `Command::Local` with `LocalForm` (`type` and the action's write forms), read and shown. `LocalScope` is threaded through `check_steps` and `check_expr`, with a child per block, an empty one for a nested handler body and for a called sub, and the refusals for a name not in scope and a name declared twice (`design.md`, "Locals: a static scope in checking"). Verify with tests for every scenario of "Declaring a local", "The forms of a local", "The block a local lives in", "Read before it is declared", "One name once in scope", "A local is checked by its type" and "A local shown" (`local-variables`), and "A local as a value" (`event-handlers`)
- [x] 4.3 `Frame.locals` at run time: a `type` declares in the top frame, a read or write searches down to the first `called` frame, and popping a frame drops its locals. Verify with tests for "Locals of one run" and "Locals are no variables of the bot" (`local-variables`)
- [x] 4.4 The startup script's locals: `script_locals` for the commands `in_script` marks, `Request::Local` at top level, top-level calls and blocks of the script checked and run with them, and dropped on `script_ended`. Verify with bot tests for "Locals of the startup script" (`local-variables`) and "A local of the script" (`subroutines`)
- [x] 4.5 Document locals in `README.md` and `docs/events.md`: the forms, the block a local lives in, `$locals` in templates, the startup script's locals, and where `local` is refused. Verify that each documented example is one that a test of 4.2–4.4 runs

## 5. `return` (`russel-handlers`)

- [x] 5.1 `Command::Return` and `Cursor::ret()` as in `design.md`, "`return`": out of an action with success and the pause, out of a sub to the caller, out of a spawned call alone, and out of a top-level block with its answers so far. Verify with tests for every scenario of "Return from an action", "Return from a sub", "Return from a top-level block" and "Return shown" (`return-command`)
- [x] 5.2 Document `return` in `README.md` and `docs/events.md`; verify that the documented example is one that a test of 5.1 runs

## 6. `for` blocks (`russel-handlers`)

- [x] 6.1 `Command::For { var, over, body }`: `over` read for list and set variables (locals too), kept lists with their methods, and lists of values. Checked by `enable`, at sub definition and for a top-level block, with the loop variable typed from the elements and a global it names counting as read. `Step::deep` walks the body. Verify with tests for "What a for block goes through", "The loop variable", "A for block in a handler body", "A for block in a sub body" and "A for block shown" (`for-blocks`), "Commands an action may use" (`event-handlers`, the two new scenarios) and "Lists of values" (`bot-events`, the new scenario)
- [x] 6.2 The looping frame (`Frame.each`): elements read once, `Needs` for a kept list that is not ready, `quick()`/`get()`/`must()` as the spec says, locals reset each time round, and `advance` repeating the frame. Verify with tests for "When the elements are read", "A kept list in a for block" and "The body of a for block" (`for-blocks`), and "Out of a loop" (`return-command`)
- [x] 6.3 Top-level `for` blocks through `command_later`, answered as `for-blocks` says, with `$ev` and `$params` refused. Verify with bot tests for "A for block at top level" and "The answer of a top-level for block" (`for-blocks`) and "A local of the block around it" (`if-blocks`)
- [x] 6.4 Document `for` blocks in `README.md` and `docs/events.md`, with the request's `$nearby.avatars` example; verify that the example is one that a test of 6.2 runs

## 7. Lists and sets as sub parameters (`russel-handlers`)

- [x] 7.1 Sub parameters of `list<T>` and `set<T>` (not `Vector`), and the reserved sub names `for`, `local`, `locals` and `return`. `check_args` accepts list arguments of the element type and refuses written ones. `step_call` copies the elements (deduplicated for a set) and waits for a kept list. Verify with tests for every scenario of "Parameters of a sub", "The name of a sub", "The commands of a sub", "A list or a set as an argument", "What a list argument hands the sub" and "A list parameter in a sub's body" (`subroutines`)
- [x] 7.2 Document list and set parameters in `README.md` and `docs/events.md`, with the request's `greet` example written with `$locals.av`; verify that the example is one that a test of 7.1 runs

## 8. Granting part of a request (`russel-core`: `control.rs`, `commands.rs`, `perms.rs`; `russel-handlers`)

- [x] 8.1 `Request::Accept { only }` and `Commands::grant` cutting the mask down to the kinds in `only`. An empty intersection is refused with the request put back, and the answer names what was granted and what was not. Verify with `commands.rs` tests for the mask of each kind (`anim` with both of its bits), for "Part of a request granted" (`permission-requests`), and that `accept anim` of the operator still grants the whole request
- [x] 8.2 `Command::Accept { request, kinds }` in actions: written kinds checked when the action is set, `enable` refusing kinds on a handler for no script request, and the values resolved at run time. Verify with tests for "Granting part of a request" and "Nothing left to grant" (`event-handlers`)

## 9. `accept-script` as a script (`russel-handlers`: `scripted/rules.rs`)

- [x] 9.1 The short form writes the action of "The action of accept-script" (`permission-requests`) as `Step`s, with one if block per script permission whose condition is built as "The condition of a script permission" says. No entry of the short form goes in the filter. `read_rule` and `entries_in` read a script kind from its condition, and the operator's lines after `accept $ev $locals.grant` are kept. Verify with tests for "The action of accept-script", "The condition of a script permission", "The operator's lines in accept-script", "Script requests for several permissions" and "Exceptions of a rule" (`permission-requests`), and that `perms status` prints what it printed before for every rule in `scripted/tests/autoaccept.rs`
- [x] 9.2 Bot tests through the stand-in grid in `bot_tests/autoaccept.rs` for the changed scenarios of "Deciding a request", "Accepting a request" and "Script requests for several permissions", "Nothing but what RLV grants" among them. Rerun the `covers` table of `scripted/tests/measure.rs` with a per-permission reading: verify that the handler grants no permission that `covers` refuses for that permission, and update the table's marks where a request now gets part of what it asked for
- [x] 9.3 Document the new `accept-script` in `README.md`: the shape `handler accept-script show` gives, that a request is granted the permissions its rules cover, the cost of a firing per script request, and an "Upgrading" entry with the filter test that brings back all-or-nothing for a permission and the sub names that are now refused. Verify that the shown action is the one the test of 9.1 compares against

## 10. `rslbot ctl`, web console and XMPP (`russel-bot`, `russel-web`, `russel-xmpp`)

- [x] 10.1 `rslbot ctl` checks `for`, `local` and `return` lines as they are entered and counts `for` blocks in its prompt. `--help` names them. Verify with the ctl tests for "The prompts" (`for-blocks`), "A for line without in" (`handler-bodies`) and "At the prompt" (`local-variables`), and with the "Usage" test
- [x] 10.2 The web console and the XMPP gateway take a top-level `for` block like an `if` block, and their help lists change. Verify with a `russel-web` bot test that writes and cancels a for block on the page, and a `russel-xmpp` bot test that sends one line by line

## 11. Integration

- [x] 11.1 Run `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check` and `openspec validate add-locals-for-and-return --strict`; verify that all pass and that the test count has grown from 1.1: 4181 (and 1 ignored)
- [x] 11.2 On the test rig (see `docs/test-rig.md`): a startup script with the request's `greet` sub and script locals, a handler with the request's `for` over `$nearby.avatars`, a handler with an early `return`, and the rule `anim all` with `controls` unlisted. Have a scripted object ask for animations and controls, and check that only animations are granted and the log line names both. Record the rows and their results in a new section of `docs/test-rig.md`, and what the rig cannot show

## Workflow follow-up

- Archive the change after review, and check that the archived `permission-requests` spec reads well around "Script requests for several permissions" and the three requirements on `accept-script` that this change adds.
