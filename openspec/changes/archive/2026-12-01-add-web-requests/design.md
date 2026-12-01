# Design

## Context

See proposal.md for the motivation. What exists and shapes the approach:

- `src/perms.rs` holds the kinds, the rules and `Waiting`, the store of requests that wait. A `Request` is a `Sender` and an `Ask` (`Tp`, `Inventory`, `Script`, `Group`) and already carries `seq`, its place among the waiting ones, counted by `Waiting::last_seq`. `Waiting::clear()` empties the list and keeps the counter.
- `src/commands.rs` feeds session events into the rules (`teleport_offer`, `inventory_offer`, `permission_request`, `decide`, `wait`) and writes one operator log line per outcome through `tell`. Requests that need a lookup first sit in `undecided` with a 10 second deadline.
- `src/session.rs:2342` (`instant_message_in`) maps instant message dialogs to session events. Dialog 38, the friendship offer, falls into the catch-all and is dropped. Dialog 39, the acceptance of an offer the avatar made, is read.
- `ScriptQuestion` is decoded with or without its `Experience` block, but the block's content is not kept, and `perms::script_kinds` refuses every request with a bit it has no kind for, the teleport bit among them.
- The web interface has one pattern for things that wait, used twice (invitations, dialogs): a "something changed" event without content on the stream, and a list command the page sends marked as its own (`http::may_be_own`).
- Protocol facts were read from the Firestorm and OpenSim sources under `references/`; the ones that decide something are cited in the decisions below.

## Goals / Non-Goals

**Goals:**

- One store, one list command and one event for every request that waits, whatever tab shows it.
- Every answer the bot sends is one a viewer sends, on both Second Life and OpenSim, without the bot having to tell the grids apart.
- The page never guesses which request a button means: every button names a number.

**Non-Goals:**

- Deleting anything in the inventory, or moving anything but what a declined avatar's offer names; listing the inventory on account of an answered offer.
- The capabilities Second Life offers for offline friendship offers (`AcceptFriendship`, `DeclineFriendship`, `ReadOfflineMsgs`) and for remembering a choice about an experience (`ExperiencePreferences`).
- A change to how invitations are listed, named or shown.

## Decisions

### The new kinds live in `perms.rs` like the old ones

`Kind` gets `TpRequest`, `Friend` and `Experience`, after `Group` in `Kind::ALL`, so `perms status` prints them last and every loop over the kinds takes them along. `Ask` gets `TpRequest { text }` and `Friend { transaction, text }`; `Ask::Tp` gets the offer's `text`, which the session event drops today; `Ask::Script` gets `experience: Option<Experience>` with the UUID and, once learned, the name. `Request::kinds` returns `[Experience]` when the experience is set and what `script_kinds` gives otherwise.

Alternative: a store of its own for friendship offers, as dialogs have. Rejected: the rules, the waiting, the 100 bound, `accept` and `perms status` are exactly what `Waiting` already does.

### The config's table keeps its seven kinds

`Kind::parse` serves the commands. `config.rs` reads the deprecated `perms` table through a list of the seven kinds it has always taken, with its own text for the error, so that `friend = "all"` or `tprequest = "all"` there is refused as `money = "all"` is. The table is deprecated; widening it would mean widening `bot-config` for a key the README tells people to leave.

### The number is the `seq` the store already has

`seq` is given in `Waiting::push` and survives `clear()`, so it already has the properties the spec asks of a number. It becomes public as `number()`. `accept` and `decline` read `<who>` into a small enum, `Who::Entry(Entry)` or `Who::Number(u64)`, where a word of `#` and digits is the number; `Waiting::take(kind, who)` matches a number against `seq` and still requires the kind. A name cannot start with `#`, so the form collides with nothing.

Invitations draw from the same counter and are not named by it: `accept group` has its own reading of `<who>` and stays as it is.

`#` starts a comment in a shell, so `rslbot ctl accept tp '#7'` needs its quotes; the README says so. The Console tab, the XMPP gateway and the startup script do not treat a `#` inside a line as special (`startup.rs` skips only lines that start with one).

### One list and one event, not one per tab

`perms waiting` lists every waiting request but invitations; the hub gets `requests_changed()` and the event `requests`, raised by a change flag in `Commands` as `take_dialogs_changed` is. The page keeps the list once and draws its rows in three places by the kind and the sender of each line.

Alternatives considered:

- A list command per tab. Three commands and three events for one store, and a request with two homes would need a rule for each.
- Recording offers in the message log as instant messages of new kinds, so that they arrive in the conversation by themselves. Rejected: the message log feeds the TSV files and the XMPP owners, a record cannot stop waiting, and a page that opens later would show offers that are long gone.
- Folding invitations into the new list. They have their command, their event and their rows, and their fee and group fields fit none of the eleven.

The time a request arrived (the second field) is taken from the wall clock when the request is first read, and kept on the `Request`; the store's own ordering stays `seq`.

### What declining sends

| Request | Sent | Source |
|---|---|---|
| Teleport offer | instant message, dialog 24 (`IM_LURE_DECLINED`), to the offering avatar, ID the lure, empty text | `lure_callback`, `llviewermessage.cpp` |
| Inventory offer of an avatar | instant message, dialog 6, to the giver, ID the transaction, bucket the 16 bytes of the Trash folder | `send_decline_response`, Firestorm's legacy accept messages |
| Inventory offer of an object | instant message, dialog 10 (accepted), to the owner, ID the transaction, bucket the 16 bytes of the Trash folder | `inventory_task_offer_callback` |
| Request to be teleported | nothing | `teleport_request_callback`, the "No" case |
| Friendship offer | `DeclineFriendship` with the offer's ID as `TransactionID` | `friendship_offer_callback` |
| Script permission request, experience request | `ScriptAnswerYes` with `Questions` 0 | `script_question_cb` |
| Invitation | as today | |

Two rows are not what a stock viewer does word for word.

- For an avatar's offer the stock viewer sends nothing and moves the item, which the grid delivered before it asked, to the Trash itself. The bot sends dialog 6 with the Trash folder, which Firestorm sends when its legacy option is on and which tells the giver, and then moves the item as the viewer does: `MoveInventoryItem` (Low 268, `Stamp` set, the item and the Trash, no new name), or `MoveInventoryFolder` (Low 275) when a folder was offered. The item's UUID is the last 16 bytes of the offer's bucket, which the session event now keeps. OpenSim moves the item to the Trash on dialog 6 already, and the second move then changes nothing. Second Life does not: in the operator's run of 2026-12-01 the declined `Mars Relay` stayed in Objects, which is what this move was added for. The first plan was to move nothing, on the guess that dialog 6 would do on both grids.

  Both viewers' sources use these two simulator messages for a move to the Trash, on every grid, and not the inventory service, so the bot needs no HTTP for it and gets no answer to wait for: the command is answered when the messages have been handed over.
- For an object's offer the viewer's Discard is an acceptance into the Trash; dialog 11 is sent only when the object is blocked. The bot does as Discard does: it works on both grids and is what the grid sees every day.

An object's offer names no item (its bucket is the type alone), so there is nothing to move, and the Trash in the answer has to do.

The Trash and the Calling Cards folder are found the way the folder of an accepted inventory offer is found today, from the top level of the inventory by the system folder type; the lookup is the same code with another type. Unlike an accepted offer, a decline has no fallback folder: without the Trash it is refused.

### A request to be teleported is a kind, and accepting it is `sendtp`

`Commands::teleport_requested` only logs today, unless RLV drops the request or answers it. It now makes a `Request` of the kind `tprequest` and hands it to `decide`, after the two RLV checks it already has, in their order: `tprequest` drops, `accepttprequest` answers, and only what is left goes to the rules. Accepting calls `Grid::offer_teleport` without a message, as the spec of `accepttprequest` says the bot does; the `Join me in <region>` text the RLV path sends today goes with it. Declining sends nothing, because a viewer sends nothing, and exists so that the row can be taken off the page.

A kind with rules, and not a bare list entry, because the store, the number, `accept`, `decline` and the page's row then need no special case, and because "offer a teleport to these avatars whenever they ask" is a rule an operator of a bot at a venue wants. The kind is named as RLV names the same thing; the restriction `tprequest` and the kind `tprequest` are told apart in the specs by saying which is meant.

`sendtp` to an avatar whose request waits forgets the request: the operator answered it, with a message of their own.

### Friendship on the wire

- **Reading.** Dialog 38 becomes `SessionEvent::FriendshipOffered { from, name, transaction, text }`, where `transaction` is the message's ID. On Second Life the ID is a transaction the grid made up; on OpenSim it is the offering avatar's own UUID (`FriendsModule.cs`, "hack so we don't keep state"). The bot never looks inside it.
- **Accepting.** `AcceptFriendship` (Low 297): the offer's ID as `TransactionID` and one `FolderData` block with the Calling Cards folder. OpenSim reads the `TransactionID` as the friend's UUID and ignores the folder, so the same message is right on both. The bot then adds the avatar to `Friends` with the right to see it online, as it does when dialog 39 arrives for an offer of its own.
- **Offering.** Instant message, dialog 38, to the avatar, with the Calling Cards folder as the ID and the text as the message, as `LLAvatarActions::requestFriendship` builds it. The acceptance comes back as dialog 39, which the bot reads already. A decline never comes back in a form viewers read, so `addfriend` cannot report one.
- **Without the Calling Cards folder** nothing is sent, for the acceptance and for the offer alike. OpenSim would not need the folder, but a rule per grid is what the goals exclude.

### An experience request is a script permission request with one kind

The `Experience` block's UUID is decoded; a null UUID, or no block, is no experience. A request with an experience and without the two bits a viewer warns of (`0x2` debit, `0x80000` privileged land access) is an experience request: its kind is `experience` alone, and `script_kinds` is not asked about its other bits. With one of the two bits the viewer shows its caution dialog and ignores the experience; the bot does the same and lets `script_kinds` refuse the request as it refuses it today.

Accepting sends `ScriptAnswerYes` with the mask as it came, declining with 0. The viewer makes no HTTP call for its Yes; the simulator records that the avatar allowed the experience. The sources do not say which bits Second Life puts into such a request, which is why the mask is echoed and not built.

Why one kind and not the kinds of the bits: an experience brings its permissions as a bundle, the teleport among them, which the bot grants to nothing else. An operator who allows `anim` for everybody has not thereby allowed an experience to teleport the avatar, and one who allows an experience expects it to work whole.

The name comes from the `GetExperienceInfo` capability (`GET <cap>/id/?page_size=1&public_id=<uuid>`, `experience_keys[0].name`), asked through `caps.rs` when the request arrives. The request sits in `undecided` until both the owner and the name are in or the 10 seconds are over, with a second `Needs` for the name. A simulator without the capability, every OpenSim among them, never sends an experience request in the first place.

### RLV

Nothing new is held back. `decline` sends refusals only; `addfriend` is not an instant message in RLV's sense; friendship offers and experience requests are decided by their rules alone. `denypermission` and `acceptpermission` keep acting on the kinds `attach` and `controls`, which an experience request does not have.

### Web

- `app.js` keeps `state.requests`, the parsed lines of `perms waiting`, refreshed on load, on the `requests` event and on finding the bot again, always marked as the page's own.
- One function builds a request's row (what it is, the detail, the time, Accept, Decline, the place for "under way" and the error) and is used by the three tabs; `act` already gives a button its "under way" and its notice.
- IM tab: conversations are keyed by the avatar's UUID already, so a request joins its conversation by the fifth field. Friendship offers and an avatar's inventory offers are rows in a strip above the log. Teleport offers and requests to be teleported are nodes of the log itself: the log is drawn from the conversation's messages and these lines merged by time (a message's record time, the request's second field), so a line keeps its place when the log is drawn again. When a `tp` or `tprequest` line's number is no longer in the list, the page keeps the line in the conversation's own state, without buttons and with the outcome it knows: "accepted" or "declined" when its own command was answered with success, "no longer waits" otherwise. That state is memory of the page and is lost on a reload, as the Console tab's output is. A conversation made for a request lives as long as the page; on a reload it is made again only for a request that still waits. The list sorts by "has a request" first, then by the newest of message and request times.
- The two buttons of a conversation sit beside Pay. The friendship button is hidden by a lookup in the friend list the page already holds.
- The mark of the Dialogs tab's label becomes "a dialog or a permission request waits"; the IM tab's adds "a request waits" to "new messages"; the Inventory tab gets a mark for the first time.
- `http::may_be_own` takes `perms waiting`; the refusal names eight commands.

### What ends an idle request to the event channel

`caps::classify_poll` took HTTP 502 and the bot's own timeout for "nothing to report" and everything else for a failure, and 60 seconds of failures lose the session. On Second Life on 2026-12-01 the simulator of `Orca Pointe` ended idle requests after about 30 seconds by closing the connection (`io: Peer disconnected`) or with HTTP 500, alternately, and the bot logged in anew every 90 seconds, forgetting what waited each time. `Porten Hill` showed one such end in an hour and was never quiet long enough for it to matter.

The viewer (`lleventpoll.cpp`) takes a timeout and HTTP 499, 500, 502, 503 and 504 for "no events" when the request was held at least 10 seconds, and for an error when it came back sooner. The bot does the same, measuring from when it sent the request, and adds the connection closed by the peer, which is how the proxy in front of the simulator ends a held request: an I/O error of the kinds `UnexpectedEof`, `ConnectionReset`, `ConnectionAborted` and `BrokenPipe`. HTTP 502 stays "nothing to report" at any age, as it is OpenSimulator's ordinary answer and the bot always took it so. A simulator that is really gone still loses the session: its requests fail at once, or are refused, and nothing arrives over UDP either.

Alternative: the viewer's five minutes of tolerated errors in place of the bot's 60 seconds. Not needed for this, and it would change how fast a real loss is seen.

### A touch names a face and a point

`ObjectGrab` and `ObjectDeGrab` went out with no `SurfaceInfo` block. A script then reads `TOUCH_INVALID_FACE` and `TOUCH_INVALID_TEXCOORD`, and one that picks what to do from the face or the point (a board of buttons, a teleporter's directory) does nothing. Both messages now carry one block: `FaceIndex`, `UVCoord` and `STCoord` (the same point for both, as the bot knows no texture mapping), `Position` (where the object's topmost parent is in the region, which the session knows from the scan, or zero), and zero `Normal` and `Binormal`. Firestorm's own chat-line touch sends the same block with face 0 and the corner of the face; the bot's default is the middle, which is where one clicks a button.

`--face` and `--at` ride with the command as a small `Click` value, through the wait for an object that is still being looked for, so that the click that finally goes out is the one that was asked for. Whether this is why the teleporter of the operator's run stayed silent is not known: the simulator sent nothing at all after five touches, which fits, and the script is not ours to read.

### The rig

OpenSim has friendships, teleport offers, requests to be teleported, inventory offers and script permissions, and no experiences. `talk.py` or a viewer logged in as the owner sends the request to be teleported; if neither can, `friend.py` gets a `tprequest` command that does. `friend.py` gets `offer` (the owner offers the bot friendship and stays logged in until it sees the answer) and `await` (the owner waits for the bot's offer and accepts it). `asker.py` already asks for permissions and gives inventory. Experience requests are covered by unit tests on built bytes and by a check on Second Life.

## Risks / Trade-offs

- [An answered teleport offer's line is in the conversation until the page is loaded again and not after, and a second page shows only "no longer waits"] → A line that survives would have to be a record of the message log, which also feeds the TSV files, the XMPP owners, the autoreply and RLV's `recvim`; each of those needs a rule of its own. Left for a change of its own (see proposal.md, "Not in this change").

- [A move to the Trash has no answer, so the bot cannot tell that it failed] → The messages are sent reliably and are what viewers send; the Second Life check looks at the folder afterwards.
- [An object's declined item may stay in the inventory on Second Life] → Its offer names no item the bot could move. The answer is the one a viewer's Discard sends, so the grid sees nothing new; the Second Life check looks at the folder.
- [OpenSim drops dialog 24, so the offering avatar on the rig never sees a declined teleport offer] → The rig check reads the bot's sent message from its debug output; the Second Life check sees the viewer's notice.
- [A friendship offer made while the bot was offline is not seen on Second Life] → Seen on 2026-12-01: Second Life does not send such an offer at login; it is among the stored instant messages, which the bot asks for only with `fetch_offline_im`, off in that run. The README says so. With `fetch_offline_im = true` the offer arrives with the stored messages and is answered by UDP with the ID it comes with, as a live one is: tried the same day, and the friendship was made. The capability viewers use for such an offer is not needed.
- [The permission bits of an experience request are not known from the sources] → The mask is echoed. Should Second Life send none of the bits or a bit the viewer strips, the check on Second Life shows it before the README claims anything.
- [An experience request is not held back by `denypermission`] → Deliberate, and written into the spec with a scenario; an operator under such a collar keeps `experience` out of the rules and nothing is granted by itself.
- [`#7` unquoted is a comment to a shell] → Quoted in every example; the error for a missing `<who>` cannot tell, because `accept tp` without `<who>` is valid and means the latest. The README warns in the place where the form is introduced.
- [One more list the page asks for on every change] → The answer is a few lines, the request is the page's own and leaves no log line, and the event is raised only when the list did change.

## Open Questions

- Answered on 2026-12-01: a click that names a face makes the `Directory Teleporter` ask for its experience (`ScriptQuestion` in the second of the touch), where the click without one brought nothing. Accepting made it teleport the avatar at once.

- Answered on 2026-12-01: Second Life leaves the item of a declined avatar's offer where it delivered it (Objects, for an object), whatever folder dialog 6 names. The bot now moves it; see "What declining sends". Still to be seen on Second Life: that the move lands, and where an object's declined item ends up.
- Which permission bits does Second Life put into an experience request? Not recorded: the bot's log does not print the mask. Echoing it is enough, as the accepted request's script teleported the avatar on the answer; printing the bits with `--verbose` would settle the rest and changes nothing that is built.
