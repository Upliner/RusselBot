# Design

## Context

See proposal.md for the motivation. What shapes the approach:

- **Addresses today** (`src/xmpp/address.rs`). `contact()` turns the `to` of a stanza into one of four: the bare domain (commands), `local` (local chat), a local part starting with `obj-` (an object), and anything else (an avatar, by remembered UUID or by name). An avatar whose name would give `local`, a UUID or `obj-...` gets its UUID as local part.
- **Objects' instant messages today** (`src/xmpp/chat.rs`, `delivery`). A record of kind `object` goes out from `obj-<uuid>` with the object's name as nickname, or from the bare domain with the name in front when the simulator gave no UUID. Scripts cannot receive an instant message, so these contacts only ever speak, and a message to one is refused. A viewer shows such a message in nearby chat, not in a conversation of its own.
- **What a local part may hold.** RFC 7622 forbids `"`, `&`, `'`, `/`, `:`, `<`, `>` and `@` in a local part, and XEP-0106 escapes those and the space. `$` is none of them, needs no escape in an attribute, and is not changed by case mapping. Second Life names are letters and digits; OpenSim and hypergrid names can be anything, so "impossible for avatars" has to be made true by the bot and cannot be assumed.
- **Presence today** (`src/xmpp/presence.rs`) is a struct of two fields, the bare domain's and `local`'s, worked out from the region and the stopping flag; `Gateway::update_presence` sends what differs from what was sent last.
- **Answers today** (`Gateway::answer`). A request carries `Pending { control: bool }`: the control contact answers everything with a message, every other contact answers only an error, with an error stanza.
- **Dialogs** (`src/dialogs.rs`) tell the rest of the bot one thing, a flag that something changed, which the page turns into a new `dialog list`. Group messages (`grouplog::GroupMessage`) pass through `write_recorded` in `src/main.rs` beside the instant messages, with the comment "Not for the owners of the XMPP gateway". The groups (`src/groups.rs`) raise a flag when the list changes.
- **Commands** from the gateway reach the bot as a `control::Request` through `Bot::control_as(.., Interface::Xmpp, ..)`, the same way for the control contact, for `local` (`Request::Say`) and for an avatar (`Request::Im`).
- **The startup script's head** is carried out in `main` before `Bot::start_gateway`, so a setting command of the script runs while `Bot::xmpp` is still `None`.

## Goals / Non-Goals

**Goals:**

- No address of the gateway's own can be an avatar's, and that holds on a grid that lets a name be anything.
- The dialogs channel and the group channels add no second way of doing what a command does: each message becomes the `dialog` or `group chat` request the control socket would have got, so the rules, the errors, the RLV checks and the log lines are those commands' own.
- A channel that is off costs nothing and leaks nothing: what happens meanwhile is neither sent nor queued.
- The gateway stays one module the main loop feeds, with everything testable against the fake server of `xmpp::conn::tests`.

**Non-Goals:**

- Multi-user chat. A group and local chat stay one-to-one conversations with a contact, with the speaker's name in the body, as `local` has been.
- A config key. The channels' state is a runtime setting with a default, like the RLV mode set by `rlv mode`; the startup script is where it is made lasting.
- Keeping the old addresses working. They answer with an error that names the new address, which is enough to find the way and cannot be mistaken for the thing still working.

## Decisions

### `$` marks what is the gateway's own, and the bot keeps it out of avatars' addresses

Service channels start with `$` (`$control`, `$local`, `$dialogs`); a group's address starts with `group$`. `avatar_local` falls back to the UUID for any name whose local part has a `$` anywhere, so the rule a reader can rely on is simply: a `$` in the local part means it is not an avatar.

*Why `$`.* It is legal in a local part, is not one of the ten characters XEP-0106 escapes (so a name never gains one by escaping), sorts before letters in a contact list, and is typed with one key on phone keyboards. `#` and `!` would do as well; `+` and `_` occur in real names; a prefix word such as `svc-` is what `obj-` already is and is what this change wants to get away from.

*Why `group$<name>` and not `$group-<name>`.* The request names it so, and it reads as a kind followed by a name. The cost is that "starts with `$`" is not the whole test, which is why the avatar rule is "has a `$`".

An object's own address becomes `obj$<uuid>`, so that every address that is not an avatar has a `$`. `obj-` then means nothing: `avatar_local` no longer avoids it, and a message to an old `obj-<uuid>` address is read as one to an avatar of that name, which `im` refuses to find. No guard as for `local` is kept, because nothing was ever sent to those addresses: they refused every message.

### The bare domain stops being a contact

The bare domain keeps what belongs to a component as such: service discovery, ping, and the grid's own instant messages, which have no sender to give an address to. It has no presence and takes no commands; an owner's message to it is answered with an error naming `$control@<domain>`.

*Why the grid's messages stay there and do not move to `$control`.* They are instant messages, which the proposal keeps independent of every channel. From `$control` they would be lost, or come from a contact shown as offline, whenever `control` is off.

*Why not keep the bare domain as a second control contact.* Two addresses for one thing, one of which cannot be switched off, would make `xmpp disable control` mean less than it says.

### `local` stays reserved

`local@<domain>` used to be local chat. Without a guard it would now be read as the avatar `local Resident`, and an owner whose client still has the old contact would send what was meant for local chat to a stranger as an instant message. So `avatar_local` keeps refusing the name, and a message to `local@<domain>` is answered with `item-not-found` and a text naming `$local@<domain>`.

### One enum for what a stanza is addressed to

`Contact` becomes:

| Variant | Local part |
|---|---|
| `Gateway` | none (the bare domain) |
| `Control`, `Local`, `Dialogs`, `Objects` | `$control`, `$local`, `$dialogs`, `$objects` |
| `Group(rest)` | `group$` + rest |
| `Object` | `obj$` + anything |
| `Nobody(hint)` | any other local part with a `$`, and `local`; `hint` is the address to name in the error, if there is one |
| `Avatar(local)` | everything else |

A function gives the channel (`control`, `local`, `dialogs`, `objects`, `groups`) a contact belongs to, if any. `Objects` and `Object` are the exception to the gate: they answer every message with "objects cannot receive instant messages", on or off, since that is the more useful thing to be told. For the others the gate "is this channel on" is applied in one place, before a message becomes a request, and in one place for presence.

### The gateway is made with the bot and connected later, and holds the channels

A small `Channels` value (five booleans, all but `groups` true, and the objects mode, `local`) is a field of `Gateway`. The startup script's head runs before the component may be connected, so making the gateway and connecting it are two steps: `Gateway::new` in `Bot::new`, and `Gateway::connect` where `start_gateway` is called, after the head. An `xmpp` command of the head then sets the channels of a gateway that exists and is not connected yet. `Gateway::switch` and `Gateway::set_mode` change the state and return the command's answer, the lines for the operator log, and whether `dialogs` was switched on, upon which the main loop hands the waiting dialogs over to be announced; the presence that changed goes out with the next `update_presence`.

*Why not a copy of the state in `Bot`,* as first planned: it would be a second holder of the same thing, kept in step by hand, only to bridge the moment before the gateway is started.

`Request::Xmpp(XmppRequest::{Enable, Disable, Objects, Status})` is parsed in `src/control.rs` and carried out in `src/main.rs`, where `status` and `quit` are, since `Commands` knows nothing of the gateway. It is refused there when `config.xmpp` is `None`. `startup::is_setting` takes every `Request::Xmpp`.

*Why no config key.* The request asks for commands and a default. A key would be a second source for the same state and would cost a change to the config's one long requirement; the startup script already does "from the start", and a key can be added later without touching anything here (see Open Questions).

### Objects: one setting for where, one switch for whether

The request gives objects two controls, and they are kept apart: the objects mode says where an object's instant message goes, the `objects` channel says whether it goes anywhere. Setting the mode never switches the channel, and the other way round, so `xmpp disable objects` silences objects whatever the mode and `xmpp enable objects` brings back the mode that was set.

`chat::delivery` takes the mode and gives, for a record of kind `object`:

| Mode | From | Body | Nickname | Needs |
|---|---|---|---|---|
| `local` | `$local` | `Collar [im]: locked` | none | `objects` and `local` on |
| `channel` | `$objects` | `Collar: locked` | none | `objects` on |
| `separate` | `obj$<uuid>` | `locked` | `Collar` | `objects` on |

*Why `objects` is on from the start.* The mode the bot starts in would otherwise do nothing, and an object's messages reach the owners today; starting with them off would lose them silently on upgrade. `dialogs` is on from the start as well: a dialog is something an object wants of the avatar now, there are few of them, and an owner who has to switch the channel on first learns of the dialog too late. Only `groups` starts off, for the volume.

*Why `[im]` in the mode `local`.* Local chat already marks every line that is not plain speech with its kind in brackets (`Collar [owner]: ready`), and an owner has to be able to tell a script's instant message, which only the avatar got, from something said aloud. The record's own kind, `object`, would read as "said by an object", which every such line is.

*Why the mode `local` also needs `local` on.* The message is sent from `$local`, and a contact that is switched off sends nothing; an exception would make `xmpp disable local` leak. Whoever wants objects without local chat takes the mode `channel`.

*An object without a UUID in the mode `separate`* has no address of its own to come from, and is sent as the mode `channel` sends it. It used to come from the bare domain; moving it keeps everything of objects under the one switch.

`$objects` shows as available only in the mode `channel`, where it is the place to look; in the other modes it is a contact that at most passes on the rare message without a UUID.

### A channel is online when it is on

`$dialogs`, `$objects` (in the mode `channel`) and the groups' addresses show as online for as long as their channel is on and the bot runs; only `$local` goes offline when the avatar is in no region, and `$control` says so in its status. The first cut tied all of them to the region, and so every teleport took every contact offline for a moment and brought it back, a group's too, though the avatar was in it all along. What an owner reads from the dot is "is this switched on", which the switch answers; whether the avatar is in a region is what `$control` is for. A group's address still goes offline when the session ends, because the bot forgets the groups then and so has no address to show.

### What is off is dropped where it arises, and answers always go out

The check is made where something for the owners comes into being: `record` for local chat and for objects' instant messages, the new `dialog` and `group` entry points, and `message` for what an owner sends. `Gateway::send` and the wait queue stay ignorant of channels. Two things follow, both wanted: an answer to a command taken while `control` was on is delivered after `xmpp disable control` (the command's own answer among them), and nothing that arose while a channel was off is delivered later.

### Presence is a map

`Presence` becomes an ordered map from a local part to `Shown`, and `changes(last, now)` gives every address whose entry differs, with `Unavailable` for one that is in `last` and not in `now`. The map is built from four inputs: the region and the stopping flag, which the main loop hands over as the bot's `State`, and the channels and the groups' addresses, which the gateway holds. A group that is left, or whose address changes because a second group of its name came or went, drops out of the map and is sent as unavailable by the same rule. The bare domain is not in the map.

The groups reach the gateway as a list of `(uuid, name)` whenever `Commands::take_groups_changed` fires and when the session ends (an empty list). The gateway keeps it to turn a group message's UUID into an address and for `xmpp status`.

### A group's address, and why the way back needs no table

`group_local(name, id, shared)` gives `group$` + the escaped lower-case name, or `group$` + the UUID when the name is shared (compared as `Groups::named` compares, in lower case), is empty, parses as a UUID, starts or ends with a space (which XEP-0106 does not allow an escaped local part, and which `Groups::named` would trim away on the way back), would make the local part longer than 1023 bytes, or has a character that is not alphanumeric, a space or printable ASCII.

*Why the last rule.* An XMPP server prepares a local part with PRECIS or nodeprep, which refuse symbols outside ASCII, emoji among them, and the stanza would be dropped by the server without a word to the bot. Letters and digits of any script pass both, so a Cyrillic group name keeps its name address.

For a message an owner sends, the part after `group$` is a UUID or is unescaped and handed to `group chat` as `<group>`. "Naming a group" then does the rest: it matches the whole name without regard to case, and answers a name that has become two groups with the list of UUIDs. Unlike avatars, whose names the grid may not be able to search, a group the avatar is in is always found by its name, so the gateway remembers nothing.

### Group lines: the avatar's own are sent too

A `chat_out` record, a line the bot said, goes to the owners like the others, so that what `rslbot ctl group chat` or the page said shows in the conversation, and so that a line an owner typed is seen to have gone out. The owner who typed it sees it twice, once as their own bubble and once as `Russel Bot: ...`; that is what `$local` has always done, and one rule for both is worth more than the saved line. Every group message carries the group's name as nickname, so a client that has not been told of the contact titles the conversation `Builders`.

`chat.rs` gets the bodies: a group line reuses the speaker and `/me` rules of `chat_line`, which today read a `msglog::Record`; the name logic is lifted to take the two names, so both callers share it.

### Dialogs: events out of `dialogs.rs`, requests in

`Dialogs` gains a list of what happened, beside its flag: `Began(Dialog)` when a dialog starts to wait and `Closed(Dialog, Closing)` when one is answered or ignored. A replacement, the bound of 100 and the end of a session add nothing to it. The list is bounded, so that a bot whose main loop never takes it (a test) does not grow one. The main loop drains the list after every step and hands each entry to the gateway, which sends the dialog's message or the report when `dialogs` is on. The flag and the page's event are untouched.

An owner's message is only translated:

| Body | Request |
|---|---|
| `[n:]0` | `DialogRequest::Ignore(which)` |
| `[n:]k`, k ≥ 1 | `DialogRequest::Reply { which, reply: Reply::Button(k) }` |
| `[n:].text` | `DialogRequest::Reply { which, reply: Reply::Text(text) }` |

with `which` the digits given or `last`. The gateway does not look at the dialogs to do this: `Reply` is carried out where `Answer` is, by the same steps (the dialog found, the answer checked against it, the RLV rule, the one call to the grid, the closing, the log line), so no rule of answering exists twice.

*Why a request of its own and not `Answer` with the place counted down by one.* That was the first cut, and on the rig the owner who sent `9` to a menu of three read `"8" is not the place of a button ... counted from 0`, and one who sent a number to a text box was pointed at `dialog answer 5 TEXT`: right for who typed the command, wrong for who typed `9`. The reason has to be worded where the dialog is known, in `dialogs.rs`, and it can only be worded for the channel if the request says that it came from there. `Dialog::reply` does that for what is about the buttons or about how to answer; everything else (no such dialog, already answered, a label that is no button, the text too long, not connected, `sendchat` on channel 0) is the command's reason as it is, which reads the same from both sides. No command line is read as `Reply`.

*The dialog's ID is the number `script-dialogs` gives.* It is short, never reused while the bot runs, and already what `dialog list`, the page and the log show. A second numbering for XMPP would give one dialog two names.

*Why the dot.* A bare word in this conversation is far more likely a slip, a reply typed into the wrong chat, than a label; with the dot required, such a word presses nothing. It also keeps a label that is itself a number, or has a colon, sayable (`.5:2`).

*Why the body is trimmed.* Phone keyboards add a space after a completed word. A label that itself ends in a space cannot then be given by name, and is given by number.

### How a channel answers

`Pending.control: bool` becomes an enum:

| Style | Success | Error |
|---|---|---|
| `Message` (`$control`) | a message with the text or `ok` | a message with `error: ...` |
| `ErrorMessage` (`$dialogs`) | nothing | a message with `error: ...` |
| `ErrorStanza` (`$local`, a group, an avatar) | nothing | an error stanza |

*Why `$dialogs` sends its errors as messages.* "the dialog has 3 buttons" is the next line of a conversation about a menu; as an error stanza most clients would show it as a failed delivery of the owner's `4`, with the reason one tap away or not shown.

*Why a dialog's success gets no answer of its own.* The report of the closing goes to every owner whatever interface closed the dialog, and says the same thing. It exists because "the waiting dialog read last" is only safe to rely on when the conversation shows which dialogs still wait: a dialog answered from the page would otherwise stay the last menu on the owner's screen while a bare `2` goes to an older one.

### `Interface::Xmpp` is the whole gateway

What `$dialogs` and a group channel carry out goes through `control_as` with `Interface::Xmpp` like the rest, so it is logged with that origin and can be the exempt command of an RLV override, as a line to `$local` can today. No payment command can come from these channels, so `payments` needs no word about them.

## Risks / Trade-offs

- [An owner who had `local` switched off, or never added `$local`, no longer sees objects' instant messages after the upgrade] → It is the default the request asks for; the README's note for owners of the old addresses names `xmpp objects separate` and `xmpp objects channel`.
- [Every owner's two contacts stop working on upgrade] → The old addresses answer with an error that names the new one; the README's XMPP section gets the steps; the release note marks the change as breaking.
- [A client or a server that mishandles `$` in an address] → The rig run goes through Prosody with a real client added to the scripted one, before anything else is built on the addresses (task group 1). If one fails, the mark is one constant.
- [A server that folds case differently from Rust's `to_lowercase`, so that a group's address comes back changed] → The names that differ (`ß`, a final sigma) are rare in group names; the message then fails with the command's "no such group" error and the UUID address works. Not handled further.
- [Group chat is loud: with `groups` on, a busy group can fill the 500 waiting messages during an outage and push instant messages out] → `groups` is off by default; the README says so. A queue per channel is left until someone meets the problem.
- [`xmpp disable control` sent through `$control` leaves no XMPP way back] → It is what was asked for; the answer says so, and `rslbot ctl`, the page and the startup script still take `xmpp enable control`.
- [A bare `2` meant for a menu that has just been replaced presses button 2 of its successor] → That is the cost of "the latest dialog" as default, accepted with the request; the dialog's number is on the first line of every message, and `n:` in front names one dialog for certain.
- [Presence for many groups: up to some 70 stanzas per owner at every connection and every login] → Sent once per change, small, and only while `groups` is on.

## Migration Plan

1. The owner adds `$control@<domain>` and `$local@<domain>` to the contacts, and removes the bare domain, `local@<domain>` and the `obj-<uuid>` contacts. Until then a command sent to the old address comes back with the new address in the error.
2. To have groups from the start, or objects elsewhere than in local chat, a startup script begins with `xmpp enable groups` and `xmpp objects channel` or `xmpp objects separate`.
3. Going back is running the previous build: nothing is stored.

## Open Questions

- Is a `channels` key in `[xmpp]` wanted beside the startup script? It can be added on top of `Channels` without changing a requirement of this change.
- Whether `$dialogs` should show the number of waiting dialogs as its status. The presence map can carry it; nothing here depends on it.
