## Context

`Commands` restores attachments after a login (`commands.rs`, "restoring attachments after login"). `Restore` goes `Idle` → `Due(at)` (set by `entered_region`, `RESTORE_DELAY` = 20 s after each region entry until compared) → `Reading(job)` (the Current Outfit folder's objects, `What::OutfitObjects`, asked by `restore_due` only where `grid.outfit_service()`) → `Done`. `restore_missing` compares the folder with `grid.attached()` and asks the simulator to attach what is missing; each such item sits in `restoring` until `attached` (logs "restored ... to ...") or `attach_failed` (after `ATTACH_LIMIT`, 30 s; logs "did not restore ..."). `session_lost` sets `Restore::Idle` and clears `restoring`. `Bot::restore_attachments` calls `restore_due` from the main loop.

Events are fired by `Bot::fire_own`; `Event` (`events.rs`) has a bare `Placed { time }`, the pattern for an event without a family, and the event table `EVENTS` gives each name its fields (`PLACED`). Scripted handlers learn of the bot through `handler::View`; `Handler::command` already receives a `view`, which `Handlers::command` does not pass on yet. `hand_tick` shows how a scripted handler is handed an event of its own (`Fired` plus `self.hand(index, ..)`).

`add-touch-prim` made `touch` wait 10 s for an attachment by its item, which covers the simulator's own showing of a HUD on most logins but not the bot's restore at 20 s.

## Goals / Non-Goals

**Goals:**
- One `attachments_restored` per login, as early as the outfit is known to be complete, never later than the end of the restore.
- No new grid traffic: the one folder read per login moves earlier.
- A handler enabled late still learns of it, once per enabling.

**Non-Goals:**
- A `wait` for events in the startup script.
- Telling a late arrival of a given-up object (`gave_up`) to handlers beyond its `attachment:attached`.
- Changing what is restored, when, or what is logged about it.

## Decisions

### The folder is read at the region entry, compared at 20 s

`entered_region` keeps setting the comparison time, and on the first entry after a login also makes the read due at once. `Restore` becomes two pieces of state: the read (`Unread` → `Reading(job)` → `Listed(Vec<Item>)` or `Unlisted`, the last for no outfit service, `restore_attachments = false`, or a failed read) and the comparison (`Due(at)` → `Compared`). `restore_due` issues the read when it is due and the grid is ready (retrying each second between regions, as now), and compares when `Due(at)` has passed and the folder is `Listed`; a read still under way at 20 s compares when its answer comes, as `Reading` → `restore_missing` does today. A failed read writes the line it writes today and becomes `Unlisted`.

Alternative considered: keep reading at 20 s and fire then. Rejected by the user: the event would never come sooner than 20 s, which is the wait the change is meant to shorten.

### Completion is checked where the outfit can change

`Commands` gets `fn outfit_check(&mut self, grid)`, called after the folder's answer, at the end of `attached` (after the touch waits and the restore bookkeeping), at the end of `attach_failed`, after `restore_missing`, and in `restore_due`. It decides, at most once per login (`fired: bool`, cleared by `session_lost`):
- `Listed(items)` and every item is in `grid.attached()` and not in `attaching` → complete, `missing` empty;
- `Listed(items)`, compared, and `restoring` is empty → complete, `missing` = the listed items not in `grid.attached()`, in folder order;
- `Unlisted` and `Due(at)` has passed → complete, `compared` false, `missing` empty.

It needs the grid for `attached()`; where it is called without one (between regions) it waits for the next call. An item refused by RLV or by `grid.attach` in `restore_missing` is never put in `restoring`, so it counts as missing at once.

The outcome is put in `Commands::outfit_complete: Option<OutfitComplete { missing: Vec<Uuid>, compared: bool }>`, which the bot takes after each call that can produce it (`take_outfit_complete`), as it takes moves and arrivals.

### The event, and the bot keeps it for the login

`Event::AttachmentsRestored(AttachmentsRestored { time, missing, compared })`, named `attachments_restored`, with the table entry `plain("attachments_restored", &ATTACHMENTS_RESTORED)`: `type`, `time`, `missing: list<uuid>`, `compared: bool`. The bot fires it with `fire_own` after the `attachment:attached` of the same `SessionEvent::Attached` (the order of `Bot::apply`'s arm: commands, then `fire_attachment`, then the take), and keeps a copy in `Bot::outfit_event`, cleared where the session is dropped. `handler::View` gains `fn attachments_restored(&self) -> Option<&events::AttachmentsRestored>`, given by `Bot` from that copy and `None` in the test `Sight`.

It is no member of the `attachment` family on purpose: a handler for `attachment` written today would otherwise start to get it, and the holding back of `attachment` events during an action's `attach` would hold it back too.

### Handed at enabling

`enable` (and the short form that makes and enables) marks a handler whose event covers `attachments_restored` as owed the event of this login. `Handlers::command` keeps its signature: the command has no view to look at, and the bot asks the handlers for a step (`act`, with itself as the view) right after it answers the command. At that step, before `hand_due` and `hand_tick`, a handler that is owed it and acts is handed `view.attachments_restored()` when that is `Some(event)`, alone, the way `hand_tick` hands a `timer`: `Fired` from the event's record and `self.hand(index, fired, view)`, so the filter, pause and rate limit apply. The mark is cleared at that step whether or not there was an event, and the firing of the event clears it on every handler, so a handler enabled just before the event fires is handed it once. Enabling in the startup script's head happens before any login, when the view has no event, and hands nothing.

### Timing, and `touch`

`touch`'s 10 s wait for an attachment stays as it is. The README's advice to `sleep` before touching a restored HUD is replaced by a handler for `attachments_restored` whose action is the `touch`.

## Risks / Trade-offs

- [Reading the folder right at the region entry, while the simulator is busy sending the avatar's surroundings] → It is one inventory request, sent over the capability the inventory worker already uses; a read that fails or times out falls back to `compared = false` at 20 s, with today's log line.
- [An outfit that the simulator never completes and nothing is restored, such as a folder link to an object the inventory has but the simulator refuses] → Restore asks for it at 20 s and gives up at 30 s more, so the event comes at about 50 s at the latest, with `missing` naming it.
- [A command attaches or detaches something between the read and the comparison] → Items being attached by a command count as not shown; a detach by command makes a listed item missing, which the restore then puts back, as today.
- [The event fires where nothing needed restoring, on every login] → Intended: "complete" is what a handler waits for, restore or not.

## Migration Plan

No config change. Logs change only in timing: the folder is read at the region entry. `docs/test-rig.md` item 105 (no outfit service on the rig) means the rig shows the `compared = false` path at 20 s; the `compared = true` path is covered by unit tests with `FakeGrid`'s outfit service.

## Open Questions

None.
