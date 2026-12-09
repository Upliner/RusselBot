# Tasks

## 1. Baseline

- [x] 1.1 Run `cargo test --workspace` on the unchanged tree; verify that it passes and write the number of tests at the end of this line: 3868

## 2. `--prim` in the arguments (`russel-core`: `control.rs`; `russel-handlers`: `scripted.rs`)

- [x] 2.1 `touch_arguments` returns `(String, Aim)` with `Aim { click, prim: Option<String> }`; `--prim` takes one non-empty name (trimmed), refused when missing, empty or given twice with texts naming `--prim`; `Request::Touch` carries the `Aim`; `help()` and the usage text give `touch UUID [--prim NAME] [--face N] [--at U,V]`; verify with tests beside `touch_arguments`' existing ones in `control.rs` for the scenarios "Malformed prim" and "Options in any order" of `avatar-commands`, and that `help_lists_the_commands_without_the_ctl_prefix` and the `touch UUID ...` help assertion are updated and pass
- [x] 2.2 `read_touch` accepts `--prim` with `--face` and `--at`, refuses a `$` value after it with "what `--prim` takes is written out", and `TOUCH_FORM` names `[--prim NAME]`; `show` gives the action back as written; verify with tests in `scripted/tests/objects.rs` (or the file that holds the existing `touch` action tests) for "A value for the prim" and "A prim name that is refused when the action is set" of `event-handlers`
- [x] 2.3 A startup script line `touch <uuid> --prim` is a form error and `touch <uuid> --prim Play --face 3` is not; verify with a test beside the startup script's form tests

## 3. Finding the prim (`russel-protocol`: `session.rs`; `russel-core`: `commands.rs`, `bot.rs`)

- [x] 3.1 `Session::prim_names(prims)` and `Grid::prim_names`, giving each prim's UUID, local id and name as far as the session has them; the `bot.rs` implementation and the `FakeGrid` of the command tests; verify with a unit test in `session.rs` for a linkset with some prims named and some not
- [x] 3.2 The prim step of the `touch` task as `design.md`, "The `touch` task becomes three steps", says: the linkset from `Grid::thing(object).prims`; where names are lacking, the scan started with `Grid::reach(None, ..)` and `ask_properties` for that linkset only, then waits on the `scanning` turns until all are named or 10 s from the command have passed; matching trimmed and lower-cased; the RLV check on the object given; `Session::touch` with the prim; verify with tests in `commands.rs` for every scenario of `avatar-commands`, "The prim a touch names", "A prim name that matches no prim or several" and "Names of the prims of a touch", and the two new scenarios of "Object scan" (a touch of a prim starts the scan; one whose names are known starts none and sends nothing)
- [x] 3.3 The operator log has `control: touched <prim>` as today, and a refusal names the prim's name and the object; verify in the tests of 3.2

## 4. Waiting for an attachment (`russel-core`: `commands.rs`)

- [x] 4.1 In `start_touch`, a UUID that is neither a known object nor an attached item asks the inventory service `What::Items(vec![uuid])` with the command's deadline; an object item goes into `attach_waits`; anything else (another asset type, no item, a failed or absent service, the deadline) falls back to today's path; verify with tests in `commands.rs` using `FakeGrid`'s inventory answers for "A UUID that is no object item" and "Without the inventory service"
- [x] 4.2 `Commands::attached` ends the waits for that item before what it does today, leaving its return value and log lines unchanged; `tick` ends waits past their deadline with "the item is not attached"; `session_lost` ends them with "the session was lost"; the touch then goes on with the prim step of 3.2 under the same deadline; verify with tests in `commands.rs` for "A HUD shown after the script started" (the item attached 3 s after the command, with `--prim`), "An item that is not attached in time", "Session lost while waiting", and the modified scenario "Inventory item that is not attached" of "Touch command"
- [x] 4.3 A bot test with the startup script `touch <item uuid> --prim Play --face 3` followed by `say ready`, a config without `sit`, and the HUD shown 3 s after the script started: one `ObjectGrab` for `Play` with face 3, then `say ready`; verify that the test passes (in the file that holds the startup script's bot tests)

## 5. Documentation and the rig

- [x] 5.1 README: "Touching objects" gains a paragraph on `--prim NAME` with the HUD example from the proposal and `rslbot ctl scan --of <item uuid>` to find a prim's name, the refusal of a name that is missing or shared, the wait for an attachment by its item (and that the 20-second restore is outside it, so a script relying on it needs a `sleep`), and the 10 s it now takes to refuse an unworn object item; the command tables (around line 1224 and the handlers' table around line 7165) give the new form; verify that every command line the README gives for `--prim` is one a test of groups 2 to 4 runs
- [x] 5.2 `docs/events.md`: `touch OBJECT [--prim NAME] [--face N] [--at U,V]` in the list of an action's commands, with `--prim` written out like the other options; verify that the form matches `TOUCH_FORM`
- [x] 5.3 On the rig (or the grid with the multi-prim HUDs of rows 465 and 466 of `docs/test-rig.md`): with a HUD of several named child prims, two of them sharing a name, run `ctl scan --of <item>`, `ctl touch <item> --prim <name> --face 3`, `--prim` with a name in other letter case, a missing name and the shared name, first in a fresh region without `scan_distance` and then again; then a startup script without `sit` whose rest is `touch <item> --prim <name>` and `say ready`, after a logout with the HUD worn; and `ctl touch <uuid of an unworn object item>`; verify each answer and log line (a scan started only when names were lacking, `ObjectSelect` only for the HUD's prims, the 10 s refusal of the unworn item, `ready` said after the touch)
- [x] 5.4 `docs/test-rig.md`: a section "Touching a prim by its name" with the rows of 5.3 and their results, and what the rig did not cover; verify that every row has its result

## 6. Through the whole

- [x] 6.1 Run `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check` and `openspec validate add-touch-prim --strict`; verify that all pass, and write the number of tests at the end of this line, the number of 1.1 plus the new ones: 3881 (3868 and 13 new)

## Workflow follow-up

- Archive the change once it is reviewed, so that the deltas are merged into `avatar-commands` and `event-handlers`.
