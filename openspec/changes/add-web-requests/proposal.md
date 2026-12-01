# Proposal

## Why

Of everything an avatar or a script can ask the bot's avatar, the page shows two: invitations to groups and script dialogs. A teleport offer, an offered item and a script's request for permissions wait where only `perms status` typed into the Console tab finds them, and can only be accepted, never turned down. A friendship offer is dropped unread, and an experience's request is thrown away because it asks for a permission the bot never grants. The operator who wants to answer any of these logs in with a viewer, which throws the bot off the grid.

## What Changes

- **Three new kinds of request**, with rules like the other kinds:
  - `tprequest`: an avatar asks to be teleported to the bot's avatar. Today such a request is a line of the operator log and nothing else; now it waits, the latest of each avatar, and accepting it sends that avatar a teleport offer.
  - `friend`: an avatar offers the bot's avatar friendship. The bot reads the offer and keeps it, the latest of each avatar.
  - `experience`: a script asks the avatar to take part in an experience. Such a request has this one kind, whatever permissions the experience brings with it, and is no longer thrown away for them.
- **Every waiting request has a number**, counted up from 1 and never used twice while the bot runs. `accept` and `decline` take `#<number>` where they take an avatar or an object, so one request among several of one sender can be named.
- **`decline <kind> [<who>]` for every kind.** Today only `decline group` exists. Declining tells the sender what a viewer tells it when its user declines, and forgets the request. The bot still declines nothing by itself.
- **`accept tprequest`, `accept friend` and `accept experience`.** Accepting a request to be teleported offers the teleport, as `sendtp` does; accepting a friendship offer makes the avatar a friend; accepting an experience's request allows the experience as a viewer's Allow does.
- **`addfriend <avatar> [<message>]`** offers an avatar friendship. The avatar is a friend once it accepts, as it already is when the offer was made from a viewer.
- **`perms waiting`** lists the waiting requests, one line each with tab-separated fields, for the page and for scripts. `perms status` keeps its form and gets the three new kinds.
- **Web interface:**
  - **IM tab:** the conversation with an avatar shows what that avatar asks and what waits, each with Accept and Decline. Teleport offers and requests to be teleported stand among the messages, where their time puts them, as in a viewer, and stay there without buttons once answered, for as long as the page is open; inventory offers and friendship offers stand above the messages. An avatar of whom one waits has a conversation also without a message, and such conversations come first. A conversation gets a button that asks the avatar for a teleport (`requesttp`) and one that offers it friendship (`addfriend`).
  - **Inventory tab:** the inventory offers of objects that wait, above the tree, each with Accept and Decline.
  - **Dialogs tab:** the script permission requests (`anim`, `attach`, `controls`, `camera`) and the experience requests that wait, above the dialogs, each with the object, its owner, what is asked for, Accept and Decline.
  - The label of each of the three tabs is marked, on every tab, while one of its requests waits.
- **Web server:** an event says that the waiting requests have changed, and `perms waiting` joins the commands accepted as the page's own.
- The rig's helpers learn to offer the bot friendship and to answer the bot's offer.
- **Two repairs the check on Second Life called for**, without which an experience's request never reaches the bot there:
  - **A quiet region no longer costs the session.** Some simulators end an idle request to their event channel by closing the connection or with HTTP 500, which the bot took for the channel failing and, after 60 seconds, for the session being lost. Such an end now counts as "nothing to report", as a viewer takes it.
  - **A touch says where it lands.** `touch` sent a click without the face and the point on it, which scripts that ask for them see as no valid click at all. A click now names face 0 and its middle, and `touch UUID --face N --at U,V` names another.

Not in this change: a button that offers a teleport to an avatar who has not asked; ending a friendship and changing what a friend may do; blocking or forgetting an experience; taking the attachment of a group notice; passing waiting requests on to the owners of the XMPP gateway (the commands work there); recording requests in the message log or a log file, so that an answered teleport offer's line is gone when the page is loaded again; a history of answered requests; listing the inventory again after an offer was accepted; the new kinds in the deprecated `perms` table of the config.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `permission-requests`: the kinds `tprequest`, `friend` and `experience`; whom an entry stands for with them; numbers of waiting requests and the `#<number>` form; `decline` for every kind; accepting a request to be teleported, a friendship offer and an experience's request; `perms waiting`; `perms status` with ten kinds.
- `friend-list`: a friendship offer made to the avatar is kept and can be accepted or declined; the avatar becomes a friend when the bot accepts; the new `addfriend` command; `friends` alone still only reads.
- `avatar-commands`: a remembered teleport offer is also forgotten when it is declined, and can be named by its number; a request to be teleported to the bot's avatar waits. `touch` says which face it clicks and where, with `--face` and `--at`.
- `grid-session`: a request to the event channel that ends with nothing to report, in any of the ways simulators end one, does not count towards losing the session.
- `web-server`: `perms waiting` among the page's own commands; the event for changes of the waiting requests.
- `web-ui`: the requests in a conversation and the order of the conversations; the two buttons of a conversation; the offers on the Inventory tab; the permission and experience requests on the Dialogs tab; answering a request from the page; refreshing; the marks on the three labels.

## Impact

- `src/udp/messages.rs`: the friendship offer's dialog, `AcceptFriendship` and `DeclineFriendship`, the instant messages that decline a teleport offer and an inventory offer, the experience block of `ScriptQuestion` (decoded today only as far as its presence).
- `src/session.rs`, `src/commands.rs` (the `Grid` trait and its fake): the offer and the experience as session events; the answers and `addfriend` as calls.
- `src/perms.rs`: the three kinds, the number of a request, `#<number>`, the listing of `perms waiting`, a change flag for the web interface.
- `src/friends.rs`: a friend made by the bot's acceptance.
- `src/caps.rs`: what an experience's name and its Allow take, on grids that have experiences.
- `src/control.rs`: `decline` for every kind, `addfriend`, `perms waiting`.
- `src/config.rs`: the deprecated `perms` table keeps its seven kinds.
- `src/web/hub.rs`, `src/web/http.rs`, `src/main.rs`: the event and the command accepted as the page's own.
- `src/web/assets/` (`index.html`, `app.js`, `style.css`): the three tabs.
- `test-rig/friend.py`, `test-rig/asker.py`, `docs/test-rig.md`, `README.md`.
- No new dependency and no new config key. The XMPP gateway and the Console tab take the commands as they take any other.
