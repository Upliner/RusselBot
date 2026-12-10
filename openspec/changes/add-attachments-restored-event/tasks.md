# Tasks

## 1. Baseline

- [x] 1.1 Run `cargo test --workspace` on the unchanged tree; verify that it passes and write the number of tests at the end of this line: 3881

## 2. The event (`russel-core`: `events.rs`)

- [x] 2.1 `Event::AttachmentsRestored(AttachmentsRestored { time, missing: Vec<Uuid>, compared: bool })`, named `attachments_restored`, with its record and the table entry `plain("attachments_restored", &ATTACHMENTS_RESTORED)` (`type`, `time`, `missing: list<uuid>`, `compared: bool`); `covers` treats it as a name of its own (no family); verify with tests in `events.rs` beside the `placed` ones: the name, the table's fields, the record's values, `covers("attachments_restored", ..)`, and that `attachment` does not cover it
- [x] 2.2 The `handler` command accepts `attachments_restored` and refuses `attachments_restored:done` with the list of events; `enable` accepts `$ev.missing` and `$ev.compared` in a filter and refuses `$ev.by`; verify with tests in `russel-handlers` for the scenarios "Attachments restored is for the handler command" and "Nothing below attachments restored" of `bot-events`, "Event names", and "The fields" of "Attachments restored event"

## 3. When the outfit is complete (`russel-core`: `commands.rs`)

- [x] 3.1 `Restore` split into the read (`Unread`, `Reading(job)`, `Listed(items)`, `Unlisted`) and the comparison (`Due(at)`, `Compared`) as `design.md` says: the read is due at the first region entry after a login and issued by `restore_due` once the grid is ready; the comparison stays 20 s after each region entry until made, and waits for a read under way; `Unlisted` for `restore_attachments = false`, no outfit service, and a failed read (with today's log line); verify that every existing test of "restoring attachments after login" passes unchanged apart from when the folder is asked for, and with new tests for "The folder is read at the login" and the modified "Teleported before the comparison" of `avatar-outfit`
- [x] 3.2 `outfit_check` and `take_outfit_complete`: complete as soon as every listed item is attached and none is being attached by a command; else, once compared, when `restoring` is empty, with `missing` in folder order; for `Unlisted`, when the 20 s have passed, with `compared` false; once per login, reset by `session_lost`; called after the folder's answer, in `attached`, `attach_failed`, `restore_missing` and `restore_due`; verify with tests in `commands.rs` using `FakeGrid` (`outfit = true`) for every scenario of `bot-events`, "When the outfit is complete", "An outfit that stays incomplete", "An outfit without the folder" and "Once per login": the simulator bringing everything (complete before 20 s), a dropped object restored, a restore that does not come (`missing` holds the item, 30 s after the attach), a restore refused by RLV, nothing listed, no outfit service and `restore_attachments = false` (20 s, `compared` false), a teleport after it fired, a late arrival, and each login having its own

## 4. Firing it (`russel-core`: `bot.rs`, `handler.rs`)

- [x] 4.1 The bot takes `take_outfit_complete` after the folder's answer, `SessionEvent::Attached` (after `fire_attachment`), `AttachFailed` and `restore_attachments`, fires `attachments_restored` with `fire_own`, and keeps it in `outfit_event` until the session is dropped; `handler::View::attachments_restored` gives it (`None` in `Sight`); verify with a bot test where the folder lists two items, the simulator shows them 2 s and 4 s after the region entry, and a recording handler gets `attachment:attached`, `attachment:attached`, `attachments_restored` in that order, with `missing` empty, before 20 s
- [x] 4.2 A bot test with the startup script `touch <item uuid> --prim Play` moved into a handler: the head makes and enables `hud` for `attachments_restored` with that action, the HUD is restored by the bot 20 s after the region entry; verify that one `ObjectGrab` for `Play` is sent right after the HUD shows and none before (in the file that holds the startup script's bot tests)

## 5. Handed at enabling (`russel-handlers`: `scripted.rs`)

- [x] 5.1 `enable` and the short form that makes and enables mark the handler as owed the event when its event covers `attachments_restored`; the handlers' next step hands it the event of `view.attachments_restored()` alone, through `Fired` and `hand` as `hand_tick` does, and the firing clears the mark; verify with tests in `scripted/tests` (with a `View` that has an event) for every scenario of `event-handlers`, "Handlers for attachments restored": enabled before the login, after it fired, again, before it fired, a filter on what is missing, and a new login

## 6. Documentation and the rig

- [x] 6.1 README: "Attachments" says when `attachments_restored` fires, with `missing` and `compared`, and that the folder is now read at the region entry; "Touching objects" replaces the advice to `sleep` before touching a restored HUD with a handler example: `handler hud event attachments_restored`, `handler hud action touch <item uuid> --prim Play`, `handler hud enable`; the events table lists it; verify that every command line given there is one a test of groups 2 to 5 runs
- [x] 6.2 `docs/events.md`: `attachments_restored` in the table of "The avatar and its session" with its fields, and a "Decided" entry for when it fires, why it is no member of `attachment`, and the handing at enabling; verify that the fields match the table of 2.1
- [x] 6.3 On the rig: `Bot gear/Radio` worn on HUD Center, a handler for `attachments_restored` with the filter `$ev.compared == false` and `say $"restored ${ev.missing.count()}"` enabled in the startup script's head, then log in; then `rslbot ctl handler late enable` for a second such handler a minute later; verify that `restored 0` is said 20 s after the region entry (no outfit service on the rig, `docs/test-rig.md` item 105) and once more at the late enabling, and nothing after a `ctl tp` to `Home`
- [x] 6.4 `docs/test-rig.md`: a section "Attachments restored" with the rows of 6.3 and their results, and what the rig cannot cover (the `compared = true` path, which needs the outfit service); verify that every row has its result

## 7. Through the whole

- [x] 7.1 Run `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check` and `openspec validate add-attachments-restored-event --strict`; verify that all pass, and write the number of tests at the end of this line, the number of 1.1 plus the new ones: 3894 (3881 + 13)

## Workflow follow-up

- Archive the change once it is reviewed, so that the deltas are merged into `bot-events`, `avatar-outfit` and `event-handlers`.
