# Proposal

## Why

The page shows an object as one row, though what the operator wants to press is often a part of it: the button of a vendor, the drawer of a cabinet, one cuff's lock. Those parts are child prims, and today they can be reached only by typing `scan -c` into the console and copying a UUID. The same holds for what an avatar wears, which the World tab does not show at all. A landmark in the inventory is a place the avatar could go to and the page offers nothing for it. And the instant messages of objects sit on the IM tab as conversations that cannot be answered, one per object, between the conversations with people, while a viewer shows them in nearby chat where the objects' other lines are.

## What Changes

- **Rows that open.** On the World tab a row of the object scan opens to show the object's child prims, and a row of the avatar scan opens to show what that avatar wears; an attachment shown there opens in turn to show its child prims. On the Inventory tab an object that is attached opens to show the child prims of the attachment, in the tree and in the attached view. A part that handles touches has a Touch button of its own.
- **`scan --of <uuid>`**, which the page uses for this and which works from every interface: it lists the prims directly under one object or avatar, the child prims of a linkset or the attachments of an avatar, and nothing else. Given the UUID of an inventory item that is attached to the bot's avatar it lists the child prims of that attachment, as `touch` takes such a UUID.
- **Teleport button for landmarks.** A landmark on the Inventory tab has a Teleport button.
- **`tplm <landmark>`**, a new command that teleports the avatar to where a landmark of its inventory points. It is a command that moves the avatar: it puts the bot in manual mode, as `tp` and `accept tp` do.
- **The RLV restriction `tplm` gets an effect:** while it is in force, `tplm` is refused. Until now the bot kept the restriction and nothing came of it, because the bot could not use a landmark.
- **BREAKING (page only): an object's instant messages move to the Local chat tab**, among the chat and in order with it, as `Collar [im]: locked`, the way the XMPP gateway's mode `local` writes them. The IM tab has no conversation for an object any more. There are no modes as the gateway has: instead
- **the Local chat tab gets four filters**, `avatar`, `obj-nearby`, `obj-im` and `obj-owner`: what avatars say, what objects say for all to hear, what objects send as instant messages, and what objects say to their owner. Each can be switched off, and each has a drop-down list that narrows it to one avatar or one object. Which kinds are switched off is kept in the browser.

Not in this change: a Sit or Pay button for a child prim; opening a row to more than its direct parts in one step; an avatar's attachments beyond the distance the object scan reaches; a Teleport button for a link to a landmark, or a way to see where a landmark points before going; landmarks from the console of a viewer (creating, renaming); any change to what the XMPP gateway does with objects' instant messages or to its objects modes; any change to the event stream or to what the bot keeps for pages that open later.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `web-ui`: rows of the object scan, of the avatar scan and of attached inventory objects that open to their parts, with Touch on the parts that handle touches; a Teleport action for landmarks; instant messages of objects shown on the Local chat tab and no longer as conversations of the IM tab; the four filters of the Local chat tab with their lists of speakers, and what they mean for the marks of new lines.
- `area-scan`: the filter `--of <uuid>`, which lists the prims directly under one object or avatar.
- `avatar-commands`: the `tplm` command.
- `rlv-restrictions`: `tplm` moves from the restrictions without an effect to those with one and refuses the `tplm` command; `scan --of` naming a hidden avatar is refused, as `-o` is while names are hidden.

## Impact

- `src/scan.rs`: the `--of` argument, a prim's direct parent in `Sighting`, and what `reachable` lets through for it.
- `src/session.rs`: the parent of each sighting; `teleport_landmark`, which sends `TeleportLandmarkRequest` and ends as an accepted offer does.
- `src/udp/messages.rs`: the `TeleportLandmarkRequest` message (Low 65).
- `src/commands.rs`: `--of` with an inventory item's UUID, and its refusal under hidden names; the `tplm` command, with the inventory lookup that finds the landmark's asset and the checks before the teleport.
- `src/rlv.rs`: `tplm` among the restrictions with an effect, and the check a landmark teleport is held to.
- `src/control.rs`: `tplm` as a request and in the usage text that `rslbot ctl` and `help` print; the usage line of `scan`.
- `src/web/assets/app.js`, `index.html`, `style.css`: the rows that open, the Teleport action, objects' instant messages in the chat log, the filter bar.
- No change to `src/web/hub.rs` or `src/web/http.rs`: the events, what is kept, and the commands the page may mark as its own stay as they are. Opening a row is the operator's command and is logged as a `scan` is.
- `README.md` (the `scan` filters, the new command, the web interface's tabs), `docs/test-rig.md`.
- No new dependency and no new config key.
- An operator who looked for an object's messages on the IM tab finds them on the Local chat tab. Nothing changes for the control socket or for the XMPP gateway but the two additions, `scan --of` and `tplm`.
