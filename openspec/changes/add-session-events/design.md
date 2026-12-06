## Context

See `proposal.md` for the motivation. What shapes the approach:

- `Bot::apply` takes each `SessionEvent` in and does what the bot does about it. Those of this change are `RegionEntered(name)`, `Lost(reason)`, `LoggedOut`, `RegionLeft { worn }`, `Seated(Sat)`, `Standing`, `SitFailed(reason)`, `Attached { item, point }`, `Detached { item, point }`, `FriendshipBegun(id)`, `FriendshipEnded(id)` and `Alert(text)`. `TeleportArrived` and `TeleportFailed` already end in `Bot::teleport_ended`, which fires `Event::Teleport` and lets the handlers go on.
- What the session raises is not always what a handler should hear:
  - `RegionEntered` is the same for a login and for any other arrival.
  - `Standing` is raised once after the avatar is first described in a simulator, seated before or not (`seat_reported`).
  - A new simulator starts with an empty `Sim`, so every attachment the avatar wears is reported as `Attached` again after each arrival in another region, and none as `Detached` on leaving.
  - `Seated` is raised again for a sit the bot asked for that changes nothing.
- The friends are kept by `russel_protocol::friends::Friends` inside the session. `Incoming::FriendsOnline` and `FriendsOffline` set who counts as online and raise nothing; `status` gives `Unknown` for a friend that hides it.
- A lost session ends in `Bot::drop_session`. A confirmed logout, and a session lost while the bot is stopping, return `Flow::Exit`, after which nothing is carried out.
- `Event::record` gives no record for `Event::Teleport`, and `EVENTS` has no row for it: it is for handlers written in Rust. `EVENTS` has 40 rows.
- No command of an action moves the avatar, attaches anything or ends a friendship. `accept $ev` of a teleport offer is the one command of an action that leads to events of this change.

## Goals / Non-Goals

**Goals:**

- A handler is handed what happened to the avatar once for each occurrence, and not once more for each simulator that shows the same thing again.
- Nothing the bot does with a session event changes: the reconciler, the placement handler, RLV and the commands get what they got.

**Non-Goals:**

- New types. Every field is a `string`, a `uuid`, an `int` or an `Avatar`, as `docs/events.md` lists them.
- An event on the way out. `session:logout` is not built, and a session lost while stopping fires nothing, as the `money` events fire none then.
- Telling what a handler caused from what anything else caused. These events say what the simulator confirmed, and when a later change lets an action move the avatar, that change has to keep an action from firing itself.

## Decisions

### The events

One variant of `Event` for each family: `Event::Session`, `Event::Region`, `Event::Sit`, `Event::Attachment`, `Event::Friend` and `Event::Alert`, each a small struct with `time`, its kind and the fields of `docs/events.md`. `Event::Teleport` gets a record with `reason`, absent on `teleport:arrived`. The table gains 22 rows and then has 62: the five families, their thirteen events, `alert`, and `teleport` with its two.

A friend's `avatar` is made as every other `Avatar` is: the UUID, and the names the lookup of known names has.

### Where they fire

At the end of each arm of `Bot::apply`, after the bot has done what it does about the session's event: the handlers' event is fired and the handlers go on, as `teleport_ended` does. What needs telling apart is kept in the bot, not in the session, which serves the bot's other parts as it is:

- **Login or arrival.** A flag set where the session is made and cleared by the first `RegionEntered`: that one fires `session:login` and then `region:entered`, every later one `region:entered` alone.
- **Lost.** `session:lost` fires after `drop_session`, and not when the bot is stopping.
- **Stood.** The bot remembers whether the last `sit` event it fired was `sit:seated`. `Standing` fires `sit:stood` only then. The memory is cleared with the session.
- **Attachments.** The bot keeps the items it has fired `attachment:attached` for. `Attached` fires for an item that is not among them and adds it; `Detached` fires for one that is and removes it. The set outlives a change of region and is cleared with the session.

Alternative considered: have the session raise only what is new. The session is rebuilt per simulator on purpose, and the commands that wait for an attach to show (`Commands::attached`) rely on the report after an arrival.

### Friends that come online

`Friends::online` and `Friends::offline` return the friends whose `status` the notice changed, and the session raises `SessionEvent::FriendOnline(id)` and `SessionEvent::FriendOffline(id)` for them. A friend that hides its status has `Unknown` before and after, so it raises nothing; a notice that repeats what is known raises nothing either. The stand-in grid of the tests gets the same two calls.

The notices after a login fire like any other. A viewer shows a line for each of them too (`LLAvatarTracker::processNotify` makes no difference for the first notice), which is rule 1 of "What a handler sees"; and nothing in the notice tells the first from a later one.

### Nothing new for the scripted handlers

They read events through `EVENTS` and `Event::record`. `accept $ev` of a teleport offer already fires `moved:tp` and `state`; the events of this change fire for it the same way, and `event-handlers`, "What an action causes", says so.

## Risks / Trade-offs

- [A login can fire many events at once: one `friend:online` for each friend that is online, one `attachment:attached` for each attachment worn] → A handler for either that acts on every one reaches the rate limit of 50 in a minute with more than 50 of them and is disabled. The README says so beside both events and shows `handler NAME rate limit` and a filter; the operator log names the handler and the limit.
- [An attachment that goes while the avatar changes region is never reported as gone, so the bot goes on counting it as worn until the session ends] → No `attachment:detached` fires for it, and no second `attachment:attached` if it comes back. The transfer of attachments between simulators is the grid's; a viewer shows nothing either. `docs/test-rig.md` records what the rig shows.
- [A handler for `session:lost` can send nothing] → Its `im` is refused as not connected, with a line in the operator log. It is of use to a handler written in Rust and to `handler NAME pause reset`; the README says so.
- [`region:entered` and `session:login` both fire after a login] → A handler that wants every arrival is made for the first, one that wants the login for the second. The scenario pins the order.
- [`sit:seated` fires again for a sit asked for a second time on the same seat] → That is each confirmation of the simulator, as the requirement says; a handler that wants changes only has a pause keyed by `$ev.object`.
- [These events fire for what a handler's `accept $ev` of a teleport offer causes] → No command of an action can answer them with a movement, so nothing loops today. The change that brings such commands has to add the rule, as `sent`, `money` and `dialog_closed` each have one.

## Migration Plan

Nothing to migrate: the names were refused by `handler NAME event` before, and no command, file or log line of the operator's changes.
