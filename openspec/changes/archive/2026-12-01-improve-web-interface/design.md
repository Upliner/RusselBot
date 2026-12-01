# Design

## Context

See proposal.md for the motivation. What shapes the approach:

- **The object scan** (`src/scan.rs`, `src/commands.rs`, `src/session.rs`). `Session::sightings()` gives every described prim as a `Sighting` with its distance, flags, and the two booleans `attachment` and `child`, which it works out from `lineage()`, the chain of parents kept in `sim.parents`. `Query::reachable` decides from those what a `scan` reaches before any property is known, and `scans_due` asks the simulator for the properties of exactly those prims. A listing has no field that says what a prim is a part of, so `scan -c` cannot be narrowed to one linkset by its reader.
- **An attachment by its inventory item.** `touch` already takes the UUID of an attached inventory item: when `grid.thing(uuid)` is unknown it uses `grid.attachment_prims(uuid).first()`, the attachment's root prim.
- **Teleports.** `Session::accept_teleport` sends `TeleportLureRequest` and sets `self.teleport` with an empty region name; the outcome arrives as `TeleportFinish`, `TeleportLocal` or `TeleportFailed`, whoever asked. `Commands::park_teleport` keeps the reply until then. `tp` checks `limits.teleport(sitting, local)` first and sets `went_manual`.
- **Landmarks.** An inventory `Item` carries `asset_id`; `inventory::type_name` already says `landmark` (asset type 3). The viewer teleports to a landmark with `TeleportLandmarkRequest` (Low 65: `AgentID`, `SessionID`, `LandmarkID`, the landmark's asset), and the simulator reads the asset itself; OpenSimulator handles the same message. The message with a nil `LandmarkID` means "teleport home". `src/udp/messages.rs` does not have it yet.
- **Commands that need an inventory item** run as `What::Find(item)` with a `Then::…` that says what to do once it is found; a link is followed to its item there.
- **RLV.** `tplm` is in the list of restrictions that are kept and have no effect. RLVa refuses a landmark teleport while `tplm` is in force, or while the avatar sits and `unsit` is in force, and does not hold it to `tploc`.
- **The page** (`src/web/assets/app.js`). `renderObjects` and `renderAvatars` build their rows from an answer and keep nothing but the DOM, which survives a change of tab because tabs are hidden, not rebuilt. The inventory is the opposite: `state.inventory` holds entry objects (`open`, `children`), and `renderInventory` rebuilds the whole tree from them after every answer. `addChat` appends a record to `state.chat` and a node to the log, and trims both to `MAX_CHAT_LINES`. `addIm` sorts records into conversations with `conversationOf`, which gives an object `o:<uuid>`.
- **The event stream** (`src/web/hub.rs`) sends `chat` and `im` events with the same nine fields, and its replay merges the kept rings by the number of recording, so a page gets chat and instant messages in the order they happened, also when it opens late.
- **The theme** is the one thing the page keeps in the browser, in `localStorage` behind a `try`, because storage may be refused.

## Goals / Non-Goals

**Goals:**

- Opening a row adds no second way of knowing objects: it is a `scan`, with a scan's waiting, its RLV rules and its log line, and the page reads the same lines it reads already.
- A landmark teleport is a teleport like the others once it is requested: one outcome, one waiting reply, the same following of the session.
- Moving objects' instant messages is a change of the page alone. The bot records and sends what it did.
- Filters hide and never drop: what is hidden comes back in its place.

**Non-Goals:**

- A tree of everything around. A row opens to its direct parts, by one request, when the operator asks.
- Reading landmark assets. The bot does not learn where a landmark points; the simulator does.
- Filters on the bot's side, in the event stream or in what is kept.

## Decisions

### `--of` is a filter of `scan`

`scan --of <uuid>` lists the prims directly under one thing. It joins `Query` as `of: Option<Uuid>`, and `Sighting` gains `parent: Option<Uuid>`: the UUID of what is directly above the prim, the linkset's root for a child prim, the wearer for an attachment's root, and nothing for a root prim in the world. `sightings()` has `lineage()` at hand and fills it in. In `reachable`, a query with `of` passes a sighting when `sighting.parent == query.of` and leaves the `attachments` and `children` switches out of it; distance and flag filters apply as before. Because the test sits in `reachable`, `scans_due` asks for the properties of those prims only, with no change of its own.

The inventory item's UUID is turned into the attachment's root prim in `Commands::scan`, by the rule `touch` uses, before the query is parked.

*Why not a command of its own (`parts <uuid>`).* It would need the scan's waiting for the simulator, its properties, its owners' names, its listing and its RLV rules again. As a filter it also combines: `scan -t --of <uuid>` is "what can I press on this".

*Why not `scan -c` with the parent as a new field.* It changes the format of every listing for every reader, and the page would fetch all child prims of the neighbourhood to show those of one object.

*Why not mark linksets in the first listing, so that single prims get no control.* It would take a new flag word or field in every line of `scan`. A row that opens to "no parts" costs one request when the operator asks; the mark would cost every scan.

### Direct parts only, and no implied distance

An avatar opens to its attachments and an attachment opens to its child prims, each by its own request. One listing of everything under an avatar would need a way to say which prim belongs to which attachment, which is the field rejected above.

The page gives `--of` no distance, so the listing reaches as far as the object scan does in the region. The avatar scan lists the whole region, so the row of a far avatar can open to nothing; the row then says that nothing that avatar wears is known. Passing the row's distance was considered and rejected: a `scan` raises the object scan's distance for the rest of the stay, and a click on a far avatar would quietly make the simulator describe everything within hundreds of metres.

### `--of` and hidden names

With `shownames` and its kin, `scan avatars` writes `?` for a hidden avatar's UUID but still gives its distance and position. `scan --of <uuid>` would let someone who knows a UUID from elsewhere ask "is this one here, and how far": the listing's distances answer it. So `--of` naming a hidden avatar is refused, with the refusal `-o` gets. `Commands::scan` can tell: the UUID is one of `grid.avatars()`, is not `grid.own_id()`, and `limits.hides(uuid)`. A UUID that is an object's, the bot's own, or an excepted avatar's goes through, so that opening an object or one's own HUD keeps working under these restrictions, which is when a bot's operator needs it.

### `tplm` asks the simulator, with the landmark's asset

`tplm <landmark>` runs as `What::Find(item)` with a new `Then::Landmark`. When the item is found: refuse what is not a landmark, naming its type; refuse a landmark whose `asset_id` is nil; check the restrictions; then `grid.teleport_landmark(asset_id, now)`, `went_manual = true` and `park_teleport(reply)`. `Session::teleport_landmark` is `accept_teleport` with another message: it sends `TeleportLandmarkRequest` reliably and sets `self.teleport` with an empty region and `TeleportPhase::Requested`. Everything after that is the existing teleport: the region arrived in comes from the handover, the 60 seconds are `TELEPORT_LIMIT`.

*Why the nil check.* A nil `LandmarkID` is the viewer's "teleport home". A broken item must not send the avatar there.

*Why not read the asset and use `tp`.* The bot has no way to fetch an asset today, a landmark of another grid names a gatekeeper that `tp` cannot express, and the simulator does all of it for one message.

*Why a command of its own and not `tp landmark <item>`.* The rules differ: `tploc` and `tplocal` hold `tp` and not a landmark, `tplm` the reverse, and `tp` counts for `last_cmd` because it knows its destination, which `tplm` does not. One name per set of rules keeps the specs and the refusals readable, and the name is the restriction's.

`last_tp` is left alone, as `accept tp` leaves it.

### The restriction `tplm`

`tplm` moves to the restrictions with an effect in `src/rlv.rs`. `Limits` gets a check for a landmark teleport: refused by `tplm`, and by `unsit` while the avatar sits; nothing else. `tp`'s own check does not look at `tplm`.

### Rows that open, on the page

One helper makes the control and the place for the parts, and is given the UUID to ask about and what to say when the answer is empty ("no parts", or "nothing this avatar wears is known"). It sends `run(['scan', '--of', id], false)`, not marked as the page's own, and renders each line of the answer (the seven fields of a `scan` without `--position`) as a part: name, description, flags, a Touch button when the flags have `touch`, and, when the flags have `attachment` and not `child`, the same helper again for its own parts.

- **World tab.** The state of an opened row lives where the row's own state lives today, in the DOM and the row's closure. A new scan clears the list, which closes everything; a change of tab keeps it. That is what the spec asks, with no new field in `state`.
- **Inventory tab.** The tree is rebuilt from `state.inventory` after every answer, so the opened state goes on the entry object (`parts: {open, lines, error, loading}`), and `loadFolder` and `loadAttached` carry it over to the entry of the same UUID in the new listing while that entry is attached, as `loadFolder` carries open folders over. It is not asked for again there.

### Objects' instant messages are lines of the one chat log

In the `im` event's handler a record of kind `object` goes to `addChat` and not to `addIm`. `chatLine` writes it as `<name> [im]: <text>`, without the `/me` rule, as `xmpp/chat.rs` does for the mode `local`; a record with `offline` set gets the mark the IM tab uses. `conversationOf` and everything that handled the conversation kind `object` (its title, the "object" tag in the list, the read-only note) go away; the grid's conversation stays for records of the avatars' kinds without an avatar's UUID.

The order is right without sorting: live events arrive in the order of recording, and the replay is merged by the hub.

Marks follow from the move: `addChat` marks the Local chat tab, and `addIm` no longer sees these records.

### Filters hide nodes; they do not rebuild the log

Each record gets its kind (`obj-im`, `obj-owner`, `obj-nearby` or `avatar`) and a speaker key when it is added: the avatar's or the object's UUID, or the name with a prefix when there is none. `state.chatFilters` holds, per kind, whether it is on and the chosen speaker's key. One function says whether a record is shown. A new line's node is appended with `hidden` set by it; a change of a switch or a list walks the nodes once and sets `hidden`. The log is not rebuilt, so the scroll position holds and a thousand lines cost a thousand assignments.

A map per kind from speaker key to the label and the number of lines held feeds the drop-down lists; it is counted up in `addChat` and down where lines are trimmed, and an entry with no line left is removed unless it is the chosen one. The count of hidden lines is kept the same way. An object's label is its name and, after `of`, its owner's name when a line gave one (`Collar of Jane Doe`, as the World tab writes whose an object is); two entries of a list whose labels come out the same, as two boxes of one name and one owner do, each get the first eight characters of their UUID added, so that they can be told apart.

*Why not CSS classes on the log (`.no-obj-owner .line.obj-owner {display: none}`).* It would do for the four switches and not for one speaker, and two mechanisms would have to agree on what is hidden for the count and for the marks.

The switches are labelled with the kinds' names, `avatar`, `obj-nearby`, `obj-im` and `obj-owner`, each with a title that says it in words. Each sits with its list in one unbreakable pair, and the pairs wrap, two to a row at 360 pixels.

The kinds that are off are kept in `localStorage` under one key, as a list of names, read and written behind a `try` like the theme; a name that is none of the four is ignored. The chosen speakers are not kept: a speaker's key means something only among the lines of this load.

### Nothing changes on the bot's side for chat

The hub keeps objects' instant messages in the ring of instant messages, as now. A page that opens later therefore gets the newest 500 lines of local chat and, among the newest 500 instant messages, those of objects; the two reach back to different times. Moving the records to the chat ring would make the log one window, and would change a requirement of `web-server` and the catch-up arithmetic of `Hub::after` for a difference an operator will rarely see. It is left for a change of its own if it turns out to matter.

## Risks / Trade-offs

- [The first `scan --of` in a region starts the object scan and waits for the simulator to settle, three seconds at least] → The row says that it is being read; later ones in the same region are answered within a second, as a second `scan` is.
- [Parts shown under a row can be stale: a script may rename or relink prims] → Closing and opening asks again; the Inventory tab closes an entry that is no longer attached.
- [A hidden kind still takes room among the 1000 lines the page holds, so an object that floods its owner pushes older chat out even while `obj-owner` is off] → Accepted for now; the count of hidden lines shows that something is filling the log. Trimming hidden kinds first would make "switched on again, in their places" untrue.
- [With `avatar` off the operator's own line does not appear after sending it] → The box is emptied as the spec says and the count of hidden lines goes up; the switch is visibly off beside the log.
- [`TeleportLandmarkRequest` may be answered differently by Second Life and OpenSimulator for a landmark in the avatar's own region, a `TeleportLocal` or a full teleport to the same simulator] → Both ends are handled already for `tp` and for accepted offers; the rig and a run on Second Life check the landmark case.
- [A landmark whose region is gone, or whose asset the grid has lost] → The simulator answers `TeleportFailed` with its reason, which is the command's error; without an answer the 60 seconds end it.
- [Operators used to finding an object's messages on the IM tab] → The README says where they went; the Local chat tab's label is marked for them.

## Migration Plan

Nothing to migrate: no config key, no file format and no event changes. A page loaded before the upgrade keeps working against the new bot until it is loaded again, and a page of the new build against an old bot would get an error for `scan --of` and `tplm`, shown where every command's error is shown.

## Open Questions

- Whether Second Life answers a landmark teleport inside the current region with `TeleportLocal`. It decided nothing here: the session handles both answers. Answered on 2026-12-01: it does, after a `TeleportStart` and one `TeleportProgress` (`docs/test-rig.md`, item 464).
