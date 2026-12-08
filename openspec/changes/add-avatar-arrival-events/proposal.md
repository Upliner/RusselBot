# Proposal

## Why

A handler can ask whether an avatar is in the region, with `$ev.sender in $nearby.avatars`, and nothing tells it when one comes. Every event a handler is made for today starts with something done to the bot's avatar or sent to it: a message, a request, a payment, a movement. An operator who wants the bot to greet a visitor, or to tell someone that a member of staff has left, has no event to hang the handler on. `docs/events.md` lists `avatar:arrived` and `avatar:left` among the candidates nothing raises yet; the list they are read off is kept since `add-nearby-avatars`.

## What Changes

- **Two new events, `avatar:arrived` and `avatar:left`, and their family `avatar`.** The bot fires `avatar:arrived` for an avatar that is in the region with the bot's avatar and was not when the bot last knew who is there, and `avatar:left` for one that was and is no longer. Each carries `avatar`, an `Avatar` with its UUID and its lazy names. The `handler` command accepts the three names.
- **They are read off `$nearby.avatars`.** An avatar counts as in the region exactly when that list holds it: anywhere in the region, however far away, and never in a region next to it. The bot's own avatar fires neither.
- **The avatars already there do not arrive.** The first list the bot learns after its own avatar has arrived in a region, by a login, a teleport to another region or a crossing, fires nothing, and the avatars of a region the bot's avatar leaves fire no `avatar:left`, nor does a lost session. A teleport of the bot's avatar inside the region starts nothing anew.
- **Nothing fires while RLV hides the list.** When it is known again in the same region, the bot compares it with the list it last knew there, so an avatar that came or went meanwhile fires then. `rlv mode override` exempts nothing, as for the list.
- **A handler for them is a handler as any other.** `im $ev.avatar Welcome` greets, a pause key `$ev.avatar` greets once in a while, `$ev.avatar in $friends` picks the friends, and `$ev.avatar.name` is looked up where the bot does not know it. Many arrivals at once count against the rate limit as any event does. An avatar's arrival is handed on whatever a handler did before, an offer of a teleport among it.
- **A handler written in Rust is handed them too**, with the avatar as `events::Avatar`.

Not in this change: an arrival within a distance of the bot's avatar, which needs arithmetic or a threshold; the place of the avatar that arrived, which waits with the state of another avatar; an event for each avatar already in a region the bot arrives in; a wait before an avatar counts as gone; `$nearby.objects` and `object:gone`; and a `timer` event.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `bot-events`: "Event names" names `avatar:arrived`, `avatar:left` and the family `avatar`; when the two events fire and what they carry; what the avatars already in a region, a region left and a lost session fire; what fires under RLV.
- `event-handlers`: handlers for the three names and what they read; "What an action causes" says that the `avatar` events are handed on.

## Impact

- `russel-core`: `events.rs` (three entries of the table of events, `Event::Nearby` with its kind, name, time and record); `bot.rs` (the list as the bot last knew it in the region, a look at it in `Bot::service_session`, forgetting it where the bot learns of a region entered or left and of a session dropped; tests in the module `nearby`).
- `russel-handlers`: no code but tests, in `scripted/tests/` and `bot_tests/nearby.rs`: the scripted handlers hand on an event of the table as it is.
- `russel-protocol`, `View`, `bot-handlers`, `value-lists` and `rlv-restrictions` are not changed: the events are what `Session::avatars` and the restrictions already give, compared between two looks.
- `README.md`, `docs/events.md`, `docs/objects.md` and `docs/test-rig.md`.
- No config key, no new dependency, and no change to a handler that exists.
