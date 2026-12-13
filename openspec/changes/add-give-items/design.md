# Design

## Context

See `proposal.md` for the motivation. What shapes the approach:

- **The wire.** A viewer gives an item with one `ImprovedInstantMessage`: dialog 4 (`IM_INVENTORY_OFFERED`), a fresh transaction UUID as the id, the item's name as the text, and a binary bucket of 17 bytes, the asset type and the item's UUID (`references/phoenix-firestorm/indra/newview/llgiveinventory.cpp`, `commitGiveInventoryItem`). The simulator does the rest: it copies the item into the recipient's inventory, removes a no-copy item from the giver's, and passes the offer on (`references/opensim/.../InventoryTransferModule.cs`).
- **No answer to wait for.** The simulator confirms nothing to the giver. A failure comes back as an alert (`Can't find item to give. Nothing given.`), which the bot already logs as `simulator alert: …`. The recipient's answer comes back much later, or never, as an instant message with dialog 5 (accepted) or 6 (declined). `Session::instant_message_in` drops both today as `ignoring instant message with dialog N`.
- **The bot's side of offers exists.** `messages::instant_message_with` builds an instant message with an id and a bucket, and `Session::accept_inventory` and `decline_inventory` use it for the offers the bot receives.
- **Commands that name an avatar and commands that name an item** are async tasks in `commands.rs`: `avatar(&cx, to)` resolves a name or UUID, `named_item(&cx, …)` finds an item with links followed, and one `cx.with` closure then checks and acts. `give` is the first command that needs both.
- **Permissions.** `inventory::Item` keeps the group, everyone and next-owner masks, not the owner's mask, which is what says whether the avatar itself may copy or transfer. `inventory::Entry`, a line of the listing, keeps no permissions at all.
- **RLV.** `share` and `share_sec` are in the list of restrictions kept without an effect (`rlv.rs`). Restrictions with exceptions per avatar, `_sec` and `permissive` are already handled for `sendim` and `tplure`.
- **The page** is one `app.js` without a framework. It has a confirmation dialog (`confirmAction`), the Pay button of a conversation, which fills the Money tab and switches to it, and the group Invite form, which offers the friends to choose from.

## Goals / Non-Goals

**Goals:**
- Give exactly as a viewer does, so that Second Life and OpenSimulator treat the bot's gives as a viewer's.
- Let the page know before it sends anything whether an item can be copied, so that the confirmation needs no round trip and the Give button can be left off an item that cannot be transferred.
- Keep `give` a command like any other: the page sends it through `/api/command`, and nothing changes on the server side of the web interface.

**Non-Goals:**
- **Folders.** Giving a folder is another message, with every item of the folder in the bucket, and other limits. `give` takes items only.
- **`give` in a handler's action.** The commands of an action are a list of their own (`event-handlers`); adding to it is a change of its own.
- **Giving to objects, and group notices with attachments.**
- **A record in the message log.** A give is in the operator log; the IM tab shows no line for it.
- **Worn clothing.** A viewer refuses to give clothing and body parts that are worn. The bot knows which objects are attached, from the simulator, and not what the avatar wears as clothing, so it checks attachments only and leaves worn clothing to the grid.
- **An event for handlers** when the recipient accepts or declines.

## Decisions

### Send what a viewer sends, and answer when it is sent
`messages::inventory_offered(agent, from_name, to, position, transaction, asset_type, item, name)` builds the message with `instant_message_with`. `Session::give_item` sends it reliably and needs the avatar in a region, as the other senders do. The transaction UUID is random, from the helper `inventory.rs` already has for its own transactions, made public. The `Grid` trait gets `give_item`, and `bot.rs` passes it on.

`give` is answered with success once the message is handed to the connection, as `requesttp` and `sendtp` are.

**Alternative considered:** wait some seconds for an alert and turn it into the command's error. An alert carries nothing that ties it to a give, so a late alert about something else would fail a give that went through. The alert stays where it is, in the operator log and the `alert` event.

### The avatar first, then the item, then every check in one closure
The task is `give(cx, origin, to, given, reply)`:
1. `avatar(&cx, to)`: a name that the grid does not know ends the command here, before the inventory is asked for anything.
2. `named_item(&cx, (origin, "give"), given, deadline, &reply)`, with the usual 50 seconds. A link stands for its item, as for every command.
3. One `cx.with` closure, in this order:
   - the recipient is not the bot's own avatar;
   - the owner's mask allows a transfer, where the grid gave a mask;
   - the item is not an object that is attached now, from the same knowledge `attach` uses for "is attached already";
   - the restrictions allow giving to this avatar;
   - `grid.give_item`, the operator log line, and the answer.

Doing the checks and the send in one closure keeps the restrictions "looked at when the command acts", as `rlv-restrictions` requires, and keeps two gives from interleaving.

The answer is `gave ITEM to WHOM`, with ITEM as `Item::show` prints it and WHOM as `whom` prints an avatar. For an item without the copy bit it ends with a clause saying that the item cannot be copied and has left the inventory. The page shows the answer as it is and parses nothing of it.

### The owner's mask, read once and shown in the listing
`Item` and `Entry` get `owner_mask: Option<u32>`, read from `permissions.owner_mask` of the grid's description; `None` when the description has no such key. The bits are the viewer's: copy `0x8000`, modify `0x4000`, transfer `0x2000`.

The listing gets a sixth field after the path: `nocopy`, `nomod`, `notransfer`, those that apply, joined by commas; `-` when none applies, and for folders and links; `?` for `None`. Naming what is *not* allowed keeps most lines at `-` and matches what viewers show (`(no copy)`).

**Alternatives considered:**
- **A check by the command:** the page sends `give --copyable-only`, and on a refusal shows the dialog and sends again. That makes the page tell one error text from another, costs a round trip before every dialog, and still cannot hide the Give button of a no-transfer item.
- **A new command that describes one item.** One more command and one more request for each press of Give, for what the listing can carry in a few bytes.
- **Flags in the fourth field** (`attached,nocopy`). It breaks every consumer that compares the field with `attached`, the page among them.
- **The new field before the path,** so that the path stays last. It moves the path from the fifth field to the sixth for every consumer. At the end, only a consumer that reads "everything after the fourth tab" is affected; paths never hold a tab, since the listing writes one as `\t`.

### `share` uses the machinery of `sendim`
`share` and `share_sec` move from the list without an effect to the list with one. `Limits` gets `give(to: Uuid)`, built as the check of `sendim` against a recipient is: in force when a holder holds `share` or `share_sec` without an option and no exception that counts names the recipient, with `_sec` and `permissive` deciding which exceptions count. The refusal names the restriction and a holder as every refusal does. Nothing else looks at `share`: receiving is untouched.

This follows RLVa (`RlvActions::canGiveInventory`, `references/phoenix-firestorm/indra/newview/rlvactions.cpp`).

### The recipient's answer becomes a session event and a log line
`Session::instant_message_in` turns dialogs 5 and 6 into `SessionEvent::InventoryAnswer { from, name, accepted }` instead of dropping them. `bot.rs` writes one operator line and does nothing else. It does not match the answer to a give: the bot keeps no list of what it gave, and the grids differ in what the answer carries.

### The page: one piece of state, one new dialog
- **State:** `state.giving`, `null` or `{ id, label }`. It lives in memory only, so a reload and a new session start without it.
- **IM tab:** a Give button beside Pay, shown as the teleport button is: for a conversation with an avatar whose UUID is known. It sets `state.giving`, turns `inventory.attachedOnly` off and sets the address to `#inventory`, as the Pay button does for `#money`.
- **The bar:** an element at the top of the Inventory tab in `index.html`, above the offers, shown while `state.giving` is set. Its cross clears the state.
- **Entries:** `inventoryEntries` reads the sixth field into `entry.perms`. `entryNode` shows the labels and adds the Give button for an item that is not a folder, not a link, not attached and not `notransfer`.
- **The give:** one function for both modes. It takes the recipient from `state.giving` or from the recipient dialog, asks with `confirmAction` when `entry.perms` has `nocopy` or is `?`, then sends through `act(button, 'inv:' + entry.id, …, ['give', who, entry.id], false)`, which already keeps a control from sending twice and shows the answer or the error. On success it clears `state.giving` and calls `loadFolder(entry.parent)`.
- **The recipient dialog:** a second `<dialog>` in `index.html` with a box, the friends (`friendNode`, as the Invite form and the payees use it) and two buttons. It is wired as `confirm-dialog` is: Escape and a click on the backdrop cancel. `confirmAction` cannot serve here, since it has no box.
- **Not the page's own:** `http::may_be_own` is unchanged, so a give from the page is logged and is the command an RLV override exempts, as a give from `rslbot ctl` is.

**The giving mode ends after one successful give.** The bar says "an item", and a mode that stayed on would turn every later press of Give into a give to the same avatar without a question. An error leaves the mode on, so the operator can try another item.

## Risks / Trade-offs

- **[A give that the grid drops is answered with success]** → The answer says what was done, the alert reaches the operator log and the `alert` event, and the README says so beside the command. The page lists the folder again after a give, so an item that left is seen to have left.
- **[The page's knowledge of the permissions is as old as its listing]** → A folder is listed when it is opened and after every action. If an item's permissions changed since, the dialog may be missing or shown needlessly; the command's answer and the new listing still tell what happened.
- **[A no-copy give cannot be undone]** → On the page it needs the confirmation, with the cancelling button focused. From `rslbot ctl` and the Console tab it does not, as a typed `pay` does not: the answer and the log name the loss.
- **[The sixth field breaks a consumer that reads the rest of the line as the path]** → Named in the proposal as a compatibility note and in the README's "Upgrading". `cut -f5` and every split on tabs keep working.
- **[A sub named `give` no longer loads]** → `control::COMMANDS` gains the word. The README's "Upgrading" names it; the error at the bot's start says that `give` is a command.
- **[Worn no-copy clothing can be given away]** → Left to the grid, as the Non-Goals say. The README names the limit.
- **[Second Life throttles inventory offers]** → A burst of gives ends in alerts from the grid. Nothing in this change gives in a loop.
- **[A grid that describes items without `owner_mask`]** → The field is `?`, `give` does not refuse, and the page asks for the confirmation as for a no-copy item.

## Migration Plan

No data is migrated and no config key changes. The three compatibility notes of the proposal go into the README's "Upgrading" section with the change. Rolling back is reverting the commit: nothing the change writes is kept anywhere.
