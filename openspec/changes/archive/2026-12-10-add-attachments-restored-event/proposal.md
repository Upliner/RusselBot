## Why

A startup script or a handler that presses a HUD's button has to wait until the HUD is on the avatar, and nothing says when that is. The simulator shows what the avatar wore at its own pace after a login, often within seconds and sometimes much later. An object the simulator dropped comes back only when the bot restores it: 20 seconds after the avatar entered the region, plus up to 30 seconds for the simulator to show it. A `sleep` in the script is either too long or, on a slow login, too short, and `touch` waits for an attachment for 10 seconds only (`add-touch-prim`).

## What Changes

- **A new event, `attachments_restored`**, fires once per login when the avatar wears what it is going to wear: every object the Current Outfit folder lists is shown on the avatar, or the bot's restoring of the missing ones has ended. It carries `missing`, a `list<uuid>` of the items the folder lists that are still not on the avatar, empty when everything came, and `compared`, a `bool`: whether the folder was compared with the avatar at all.
- **It fires as soon as everything is on.** The bot reads the Current Outfit folder at the login, no longer 20 seconds after it, so that it can tell when the simulator has shown everything; on a login where the simulator brings it all, the event fires as soon as the last object shows, without waiting for those 20 seconds. Missing objects are still restored as today, after the avatar has been in the region for 20 seconds, and the event then fires when each of them has come or has been given up on (30 seconds).
- **It fires even when something did not come**, naming it in `missing`, so that a handler never waits beyond the login. A handler that needs the object tests `$ev.missing`.
- **Without the folder it fires on time alone.** With `restore_attachments = false`, on a grid without the outfit service, and when the folder cannot be read, the bot compares nothing, and the event fires with `compared = false` 20 seconds after the avatar entered the region, as the restore would have looked.
- **A handler enabled late gets it at once.** A scripted handler for `attachments_restored` that is enabled after the event fired in this login is handed that event once, when it is enabled, with the `time` it fired at. So a handler enabled by an operator or by another handler's action still learns that the outfit is complete.
- The `handler` command accepts `attachments_restored`. The README ("Attachments", "Touching objects", where the advice to `sleep` before touching a restored HUD becomes a handler for this event) and `docs/events.md` describe it.

Not in this change: a wait for the event in the startup script itself (a handler for it can carry out the touch); a second event after a teleport, or when an object given up on arrives late; an event per restored object (`attachment:attached` fires for each already).

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `bot-events`: the event `attachments_restored`, when it fires and what it carries; the list of event names and of the names the `handler` command accepts gains it.
- `avatar-outfit`: the Current Outfit folder is read at the login instead of 20 seconds after it; the comparison and the restoring stay at 20 seconds.
- `event-handlers`: a handler for `attachments_restored` enabled after the event fired in this login is handed it once.

## Impact

- `russel-core`: `commands.rs` (the restore state reads the folder at the first region entry, follows the listed objects as they show, and says when the outfit is complete and what is missing), `events.rs` (the event, its record and its fields), `bot.rs` (firing it; keeping the last one of the login for the handlers' `View`), `handler.rs` (`View` gives the event of this login).
- `russel-handlers`: `scripted.rs` (the event name is accepted; a handler enabled after the event is handed it).
- The folder read moves from 20 seconds after the region entry to the region entry: one inventory request per login, as before.
- README, `docs/events.md`, `docs/test-rig.md`.
