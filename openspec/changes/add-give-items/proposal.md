# Proposal

## Why

The bot can take what others give its avatar, and it can attach, wear and list what it has, but it cannot hand an item to anyone. An operator who wants to pass a notecard, a landmark or an object to another avatar has to log in with a viewer. A `give` command, and Give buttons on the page of the web interface, close that gap.

## What Changes

- A new command `give AVATAR ITEM`:
  - It gives one item of the avatar's inventory to another avatar, as a viewer does when an item is dropped on an avatar.
  - AVATAR is one argument, a name or a UUID, as `im` takes one. ITEM is one argument, a UUID or a path, as `attach` takes one.
  - It is answered once the offer has been handed to the simulator. The answer does not say that the recipient kept the item.
  - It is refused for an item the avatar may not transfer, for an object that is attached now, and for the avatar itself as the recipient.
  - An item the avatar may not copy is given without a question; the answer says that it has left the inventory.
  - The recipient's acceptance or refusal, which the grid reports later, goes to the operator log.
- The listing of `inventory` gets a sixth field after the path: what the avatar may not do with the item (`nocopy`, `nomod`, `notransfer`), or `-`. The five fields before it stay as they are. A consumer that takes everything after the fourth tab as the path has to stop at the next tab.
- The RLV restrictions `share` and `share_sec` take effect: while one is in force against the recipient, `give` is refused. Today the bot keeps them without an effect, since it gives nothing.
- The page of the web interface:
  - **IM tab:** a conversation with an avatar gets a Give button. It shows the Inventory tab in a giving mode: a bar on top says `You are giving an item to AVATAR` and has a cross that cancels the mode.
  - **Inventory tab:** every item that can be given gets a Give button. In the giving mode it gives the item to the bar's avatar at once. Outside it, it first asks for the recipient in a dialog: a name or a UUID, or a friend chosen from the list.
  - **No copy:** before the page gives an item the avatar may not copy, a second dialog says that the item will leave the inventory, and gives only when the operator confirms.
  - Entries show what the avatar may not do with them: no copy, no modify, no transfer.
  - A `give` typed into the Console tab is sent as it is, without a dialog, as a typed `pay` is.

## Capabilities

### New Capabilities
- `inventory-give`: the `give` command: how the recipient and the item are named, what is sent, what it refuses, how an item that cannot be copied is treated, what the operator log says, and what the bot does with the recipient's answer.

### Modified Capabilities
- `inventory-list`: "Listing format" gains the sixth field with the item's permissions.
- `rlv-restrictions`: "Restrictions and their holders" moves `share` and `share_sec` to the restrictions with an effect. A new requirement says that they refuse `give`.
- `web-ui`:
  - "Inventory entries" shows what the avatar may not do with an item.
  - "Inventory actions" names the Give button as offered beside the actions.
  - New requirements cover the Give button of a conversation, the giving mode of the Inventory tab, the Give button of an entry, the dialog that asks for the recipient, the confirmation for an item that cannot be copied, and typed gives.

## Impact

- `russel-protocol`:
  - `udp/messages.rs` builds the inventory offer.
  - `session.rs` sends it, and reports the recipient's answer instead of dropping it.
  - `inventory.rs` reads the owner's permission mask of an item and prints the sixth field of the listing.
- `russel-core`:
  - `control.rs` reads `give` and lists it in the usage text.
  - `commands.rs` carries it out: the avatar, the item, the checks, the offer.
  - `rlv.rs` moves `share` and `share_sec` and answers whether giving to an avatar is allowed.
  - `bot.rs` passes the offer to the session and logs the recipient's answer.
- `russel-web`: `assets/index.html`, `app.js` and `style.css` for the buttons, the bar and the dialog. The server side is unchanged: `give` is a command like any other.
- README: the control socket's table, the Inventory section (the sixth field and `give`), the RLV section (`share`) and the web interface's tabs. `docs/test-rig.md`: a run of the gives.
- **Compatibility:**
  - The listing of `inventory` has one more field at the end of each line.
  - `give` becomes a command word, so a sub can no longer be named `give`.
  - A collar that holds `share` now stops the bot from giving, where before it changed nothing.
- No config key changes. `give` is not a command of a handler's action in this change.
