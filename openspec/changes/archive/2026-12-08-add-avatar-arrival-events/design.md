## Context

`add-nearby-avatars` gave the handlers `$nearby.avatars`: the other avatars in the region the bot's avatar is in. The bot does not keep that list. `Bot::nearby_avatars` works it out each time it is asked, from `Session::avatars` (the avatars the simulator has described, then those its `CoarseLocationUpdate` names) and from the restrictions in force, as one of three:

- `Nearby::Unknown`: no session, the avatar not in a region or on its way out of it (`Session::present` fails, during a teleport inside the region too), or no list from the simulator since the avatar entered the region (`Session::avatars_known`);
- `Nearby::Hidden(rule)`: RLV holds `shownearby`, or hides an avatar the list would hold;
- `Nearby::Known(Vec<Uuid>)`.

Nothing watches it. `docs/events.md`, "Candidates nothing raises yet", has `avatar:arrived` and `avatar:left` as "new: `scan avatars` reads `surroundings::Seen` on demand, nothing watches it".

The model for an event that the bot reads off a state between two looks is `state`: `Bot::look_at_state` runs in `Bot::service_session` after the session's events were applied, compares the avatar's state with `Bot::state`, and fires once when they differ. The model for an event that carries one avatar is the family `friend`: `Bot::fire_friend` makes an `events::Avatar` with the names the bot knows (`recorder.known`, `commands.names_of`) and fires without waiting for the others.

The session tells the bot of a region change with `SessionEvent::RegionEntered` and `RegionLeft`, and of a lost session with `Lost`; `Bot::apply` takes each before the look of the same pass, and `Bot::drop_session` is where a session ends for the bot.

Two decisions are the user's: the events are for the region, as the list is, and the avatars already in a region the bot's avatar arrives in fire nothing.

## Goals / Non-Goals

**Goals:**

- `handler NAME event avatar:arrived`, `avatar:left` and `avatar`, with `$ev.avatar` an `Avatar`.
- An event that agrees with `$nearby.avatars`: an avatar has arrived exactly when the list has come to hold it.
- No flood when the bot's own avatar arrives somewhere, and nothing told that RLV hides.
- No change to `russel-protocol`, to `View`, or to the scripted handlers' code.

**Non-Goals:**

- A distance. The list has none, and the language has no arithmetic to make one.
- Where the avatar that arrived is, or whether it sits: that is the state of another avatar.
- A wait before an avatar counts as gone, or as come. A handler has a pause for that.
- An event for an avatar already in the region.
- `$nearby.objects`, `object:gone` and `timer`, the other candidates.

## Decisions

### The events in the table

`EVENTS` gets three entries after the `friend` ones, 71 in all:

```rust
plain("avatar", &AVATAR),
plain("avatar:arrived", &AVATAR),
plain("avatar:left", &AVATAR),
```

with `AVATAR` as `type`, `time` and `has("avatar", Type::Avatar)`, the fields of `FRIEND`. Both events carry the same, so the family has no optional field.

The names are those `docs/events.md` reserved. Everywhere else in the specs "the avatar" is the bot's own; the requirement texts therefore say "the bot's avatar" for that one wherever both appear. `nearby:arrived` was considered, to match `$nearby.avatars`; it would leave no room for `$nearby.objects` later, which wants `object:gone` beside it.

In the code: `Event::Nearby(NearbyChange { time, kind, avatar })` with `NearbyKind::Arrived` and `Left`, since `events::Avatar` is taken by the avatar itself. `Event::name`, `time` and `record` get an arm each, `record` as `Event::Friend` has it. `Told::fill` has nothing to add: the names come from `Bot::fire_friend`'s two sources, moved into a function both use.

### What the bot keeps, and when it looks

One field, beside `Bot::state`:

```rust
/// The avatars in the region as the bot last knew them since its avatar
/// entered it: what `avatar:arrived` and `avatar:left` are read off.
around: Option<Vec<Uuid>>,
```

`Bot::look_at_nearby(now)` runs in `service_session` after `look_at_state` and before `settle_nearby`:

| `nearby_avatars()` | `around` is `None` | `around` is `Some(before)` |
|---|---|---|
| `Unknown` | nothing | nothing; `before` is kept |
| `Hidden(_)` | nothing | nothing; `before` is kept |
| `Known(now)` | `around = Some(now)`, no event | `around = Some(now)`; `avatar:left` for each of `before` not in `now`, then `avatar:arrived` for each of `now` not in `before` |

The events of one look fire in the order of the UUIDs within each kind, so that tests have one order; the spec promises none. Each is fired with `fire`, and `service_handlers` runs once after the last, as `look_at_state` does after its one.

`around` is forgotten, set to `None`, in three places, each before the look of its pass:

- the arm `SessionEvent::RegionEntered` of `Bot::apply`;
- the arm `SessionEvent::RegionLeft`;
- `Bot::drop_session`.

### Why the list is forgotten there, and not when it is unknown

The simpler rule, "forget whenever the list is unknown", was considered and not taken, for two reasons.

A teleport of the bot's avatar inside the region makes the list unknown for its few seconds (`Session::present`). The simulator and its list stay, so the list after it is of the same stay; forgetting would lose whoever came meanwhile, for a bot whose handler teleports it back to its place each time something moves it.

And the unknown list may not be seen at all between two regions. The session takes in several packets in one `tick`; the hand-over to a new simulator and that simulator's first `CoarseLocationUpdate` can come within one pass, and the look after it would then compare the old region's avatars with the new region's and fire a `left` and an `arrived` for every one of them. `RegionEntered` is applied before the look, whatever came with it.

So a *stay* is from `RegionEntered` to `RegionLeft` or the end of the session, and `around` is the list as last known in the stay.

### The first list of a stay fires nothing

The user's choice. The alternatives were an event for each avatar already there, as `friend:online` fires for the notices after a login, with or without a `bool` field to tell them apart. Against them: an arrival in a region of 60 avatars would fire 60 events in one pass, and a greeter with the default rate limit of 50 in `1m` would be disabled by it; and `avatar:arrived` would no longer say that the avatar came.

What is lost: a handler cannot greet those who are there when the bot comes. It has no loop over a list either, so nothing else would give it that.

"Before the first list" of the spec follows from `Session::avatars_known`: an avatar the simulator described before its first list makes no list, since the list is `Unknown` until then.

### Under RLV the list is kept, not started anew

While the list is `Hidden` no event fires: an event would tell what the list may not. When it is `Known` again, the look compares it with `around`, the list from before it was hidden.

The alternative, a new start after every hiding, was not taken. `shownames` hides the list only while an avatar whose name is hidden is in the region, so with a few exceptions set the list goes hidden and known again as others pass through; a new start each time would drop the leaving of an avatar the handler was told had come, and a handler that keeps a pause or tells someone of both would be left with half. One rule, "compared with the list last known in the stay", covers `shownearby` and the three name restrictions alike.

What a late event tells is no more than the list tells at that moment: the avatar is in it or not. An avatar that came and went while the list was hidden is in neither list and fires nothing.

A list that is `Hidden` from the moment the bot's avatar arrives leaves `around` at `None`, so the first `Known` list is a first list. `rlv mode override` changes nothing: `Nearby::of` reads every holder's restrictions, as for the list.

### Nothing in the scripted handlers

`Handlers::fire` hands an event to every handler whose event `covers` its name, with the record `Event::record` gives. `$ev.avatar` is typed by the table, so `im $ev.avatar ...`, a pause key and `in $friends` are checked and read as for `friend:online`. `holds_back` names families of an action's movement and attachments, and `avatar` is none of them: the events are handed on whatever an action did. The delta to "What an action causes" says so, since that requirement lists what is handed on.

A handler written in Rust wants them by name as any event (`bot-handlers`).

### What is not guarded against

An avatar that walks back and forth over the border of the region fires each time. So does one whose viewer crashes and logs in again. A pause with the key `$ev.avatar` is the handler's answer, as "Welcome back" of `friend:online` has it, and the rate limit is the breaker.

The look costs one `Session::avatars` in each pass of the main loop, which walks the objects the simulator has described; `look_at_state` reads the session in each pass too. If a region with tens of thousands of prims shows it in a profile, the session can count the changes to its avatars and the look can skip a pass in which the count and the restrictions are as they were. Not built without that measurement.

## Risks / Trade-offs

- **A list the simulator cuts short** → in a region with more avatars than a `CoarseLocationUpdate` carries, the ones at the cut would fall out of the list and back in. OpenSimulator's code appears to cap the message at 60 entries; the avatars the simulator has described are in the list anyway, which covers those near the bot. Not handled; `docs/events.md` says it, and the rig cannot make it.
- **An avatar described, then out of sight, before the first list that names it** → it fires `arrived`, `left` and `arrived` within seconds. Rare, and the handler's pause covers it.
- **A late event after RLV** → `avatar:arrived` can fire minutes after the avatar came. The README says that under RLV the event tells when the bot was allowed to know.
- **The greeter's `im` to someone who left again** → sent to an avatar that is offline or elsewhere, which the grid stores or delivers; nothing new for `im`.
- **The name of the event** → `avatar` beside "the avatar" of every other text. The README's table says "another avatar" in each row.

## Migration Plan

Nothing to migrate: no handler could be made for these names, no config key changes, and the first list of each stay is taken as it comes. To roll back, the three entries and the look are removed; a startup script that names the events is then refused at its first line, as before this change.

## Open Questions

- Whether the events are wanted for a part of the region. That waits for arithmetic or a threshold, and is asked again when one is built.
- Whether a region whose list is cut short needs the bot to hold an avatar as present for a while. Asked again if it is seen on a grid.
