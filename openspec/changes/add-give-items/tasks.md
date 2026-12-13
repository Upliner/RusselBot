# Tasks

## 1. Baseline

- [x] 1.1 Run `cargo test --workspace` on the unchanged tree; verify that it passes and write the number of tests at the end of this line: 4190

## 2. Permissions in the inventory (`russel-protocol`: `inventory.rs`)

- [x] 2.1 `Item` and `Entry` get `owner_mask: Option<u32>`, read from `permissions.owner_mask` of the grid's description and `None` where the description has no such key; the worker copies it from an item into its listing entry. Verify with tests on the LLSD the module's tests already hold: an item with `owner_mask` 647168 reads as that, the description with `owner_id` only reads as `None`, and a link keeps its own mask.
- [x] 2.2 `listing` prints the sixth field of `inventory-list`, "Listing format". Verify with tests for its scenarios "An attached object", "A folder", "An item that cannot be copied", "An item that can only be kept", "A link" and "Description without permissions", and by updating the existing tests of `listing` to six fields.
- [x] 2.3 Fix every reader of the listing in the workspace that the new field breaks, the test helpers among them. Verify with `cargo test --workspace` and with `grep` that no test or code still asserts a line of five fields.
- [x] 2.4 README, "Inventory": six fields, the row for field 6 in the table, and the example line. README, "Upgrading": the sixth field. Verify by reading the section against `inventory-list`, "Listing format".

## 3. The offer on the wire (`russel-protocol`: `udp/messages.rs`, `session.rs`)

- [x] 3.1 `messages::inventory_offered` builds the instant message of `design.md`, "Send what a viewer sends": dialog 4, the transaction as the id, the item's name as the text, and the bucket of the asset type and the item's UUID. Verify with a test that decodes the built message and compares the dialog, the id, the text and the 17 bytes of the bucket.
- [x] 3.2 `Session::give_item` sends it reliably and refuses while the avatar is not in a region; the helper that makes a transaction UUID in `inventory.rs` is made public for it. Verify with a `session.rs` test that the message goes out once, and that the call is refused between logins.
- [x] 3.3 `Session::instant_message_in` reports dialogs 5 and 6 as `SessionEvent::InventoryAnswer { from, name, accepted }`. Verify with a `session.rs` test for each dialog, and that neither is recorded as a message.

## 4. The restriction (`russel-core`: `rlv.rs`)

- [x] 4.1 Move `share` and `share_sec` from the kept list to the enforced one, and add `Limits::give(to)`, built as the check of `sendim` against a recipient is. Verify with `rlv.rs` tests for the scenarios "No giving", "Exception" and "Secure restriction" of `rlv-restrictions`, "Giving inventory", for `permissive`, for a restriction of the operator, and that `rlv status` no longer lists `share` as having no effect.
- [x] 4.2 README, "RLV": `share` and `share_sec` among the restrictions with an effect, and what they refuse. README, "Upgrading": a collar that holds `share` now stops gives. Verify by reading the section against `rlv-restrictions`.

## 5. The command (`russel-core`: `control.rs`, `commands.rs`, `bot.rs`)

- [x] 5.1 `Request::Give { to, item }`: `control.rs` reads `give AVATAR ITEM`, refuses any other number of arguments with the form, names it `give`, lists it in the usage text and in `COMMANDS`. Verify with `control.rs` tests: the encoded and decoded request, one and three arguments refused with `give AVATAR ITEM` in the error, and the usage line.
- [x] 5.2 The `Grid` trait gets `give_item`; `bot.rs` passes it to the session, and the test grid of `commands/testing.rs` records it as a call. Verify with `cargo test -p russel-core`.
- [x] 5.3 The task `give` of `design.md`, "The avatar first, then the item, then every check in one closure", with the answer and the operator log lines of `inventory-give`. Verify with `commands.rs` tests for these scenarios of `inventory-give`:
  - "By name and path", "By UUIDs" and "Through a link";
  - "Unknown avatar" (no inventory job is started), "Item not found" and "A folder";
  - "No transfer", "Attached" and "To itself";
  - "Description without permissions";
  - "No copy" and "Copyable": the texts of the two answers;
  - "Between logins" and "While holding a place".
- [x] 5.4 `give` under restrictions. Verify with `commands.rs` tests for "No giving", "Exception", "Other reasons come first" and "Override" of `rlv-restrictions`, "Giving inventory", and that a refused give sends nothing.
- [x] 5.5 `bot.rs` writes the operator line of `inventory-give`, "The recipient's answer", for `SessionEvent::InventoryAnswer`, and sends nothing. Verify with a `bot.rs` test for "Accepted" and "Declined", and a test of "Receiving is not giving": an inventory offer that arrives while `share` is held is decided as without it.
- [x] 5.6 Check that the other interfaces take `give` without a change of their own: the web module's `/api/command` and its console line, the control contact of the XMPP gateway, and the startup script. Verify with one test in each of `russel-web` (`bot_tests.rs`) and `russel-xmpp` (`bot_tests.rs`) that sends `give` and sees the call, and that `http::may_be_own` refuses a `give` marked as the page's own.
- [x] 5.7 README: `give AVATAR ITEM` in the control socket's table, and a part of the "Inventory" section on giving:
  - how the avatar and the item are named, with examples;
  - what is refused;
  - that a no-copy item leaves the inventory without a question;
  - that success means sent, and where the grid's alert and the recipient's answer are logged;
  - that worn clothing is not checked, and that folders are not given.

  README, "Upgrading": a sub can no longer be named `give`. Verify by running each documented command line against the test rig or a test, and by reading the part against `inventory-give`.

## 6. The page: entries and the giving mode (`russel-web`: `assets/index.html`, `app.js`, `style.css`)

- [x] 6.1 `inventoryEntries` reads the sixth field, and an entry shows `no copy`, `no modify` and `no transfer` (`web-ui`, "Inventory entries"). Add a `tests.rs` test that the served page has the bar, the Give button of the IM tab and the recipient dialog by their ids. Verify the labels in the built-in browser against a test-rig bot whose inventory holds a no-copy and a no-transfer item.
- [x] 6.2 The Give button of a conversation and the giving mode: `state.giving`, the bar above the offers with its cross, the tree shown in place of the attached view, and the end of the mode. Verify in the built-in browser with the scenarios of "Give button of a conversation", "Giving mode of the Inventory tab" and "Ending the giving mode" ("After a give" and "Give refused" once 6.3 is done).
- [x] 6.3 The Give button of an entry in the giving mode: which entries have it, the command, the result at the entry, and the folder listed again. Verify in the browser with the scenarios of "Give button of an inventory entry" and "Inventory listed again after a give", and "Notecard" of "Inventory actions".

## 7. The page: the dialogs (`russel-web`: `assets/index.html`, `app.js`, `style.css`)

- [x] 7.1 The recipient dialog outside the giving mode: the box, the friends, the two buttons, the empty box marked, and cancelling. Verify in the browser with the scenarios of "Asking for the recipient of a give" and "The recipient dialog sends nothing by itself".
- [x] 7.2 The confirmation for an entry with `nocopy` or `?`, from both modes, with `confirmAction`. Verify in the browser with the scenarios of "Confirmation before giving an item that cannot be copied" and "Cancelling the confirmation of a give", and with "Console" of "Typed gives are not confirmed".
- [x] 7.3 The page fits a 360-pixel screen with the bar shown and each of the two dialogs open (`web-ui`, "The page fits a phone"), in both themes. Verify in the built-in browser at the mobile preset, with a recipient whose name is long.
- [x] 7.4 README, the web interface's tabs: the Give button of the IM tab, the giving mode and its bar, the Give button and the recipient dialog of the Inventory tab, the permission labels, and the confirmation for an item that cannot be copied. Verify by reading it against the `web-ui` delta.

## 8. Integration

- [x] 8.1 Run `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check` and `openspec validate add-give-items --strict`; verify that all pass and that the test count has grown from 1.1.
- [x] 8.2 Teach a rig helper to receive: `test-rig/listen.py` prints an inventory offer that reaches `Rig Owner`, with the item's type and name, and accepts or declines it on an option. Verify by running it against the bot of 8.3.
- [x] 8.3 On the test rig (see `docs/test-rig.md`), with the inventory `stock.py` makes plus a no-copy and a no-transfer object:
  - `rslbot ctl give` of a notecard by path and by UUID, to `Rig Owner` online and offline;
  - a no-copy object: the answer, and the listing afterwards;
  - a no-transfer object, an attached object, an unknown avatar and an unknown item;
  - a give under `@share=n`, with `@share:<owner>=add`, and with `rlv mode override`;
  - `Rig Owner` accepting and declining: the operator log lines;
  - what OpenSimulator's alert says for an item that is gone.

  Record the rows and their results in a new section of `docs/test-rig.md`, with what the rig cannot show (Second Life's throttle, worn clothing).
- [x] 8.4 On the same rig, drive the page in the built-in browser:
  - Give from a conversation, the bar, the cross;
  - a give of a copyable item in the giving mode;
  - a no-copy item with the confirmation cancelled and then confirmed;
  - Give outside the mode with a typed name and with a friend;
  - a give refused by `share`.

  Record the rows and their results in the same section.

## Workflow follow-up

- Archive the change with `/opsx:archive` once every task is done.
