# Proposal

## Why

Every handler acts on something that happened: a message, a request, a payment, a movement, an avatar that came. Nothing lets one act because time has passed. An operator who wants the bot to say a line in a group every hour, or to look every few minutes whether the avatar is still where it should be, has no event to hang the handler on. `docs/events.md` lists `timer`, "a period ran out", among the candidates nothing raises yet, and it is the one of them that needs nothing from the grid.

The scripted handlers already keep time for a handler: one for `state` has a pace, set with `handler NAME rate pace DURATION`, and is handed its event when the pace has passed. A timer is that pace with nothing but time behind it.

## What Changes

- **A new event, `timer`.** It carries `type` and `time` and nothing else. The `handler` command accepts the name; it has no family and nothing below it.
- **A handler for `timer` is handed the event by its pace.** `handler NAME rate pace DURATION` sets the pace, `1s` or longer. The handler is handed its first `timer` event when the pace has passed since it began to act, and one each time the pace has passed after that. No two handlers share a timer: each has its own pace and its own count.
- **A timer has no pace until one is set.** `enable` refuses a handler for `timer` without one, with an error naming `rate pace`. `handler NAME show` gives the pace, or says that there is none. A pace set on an enabled handler applies at once.
- **The count starts when the handler begins to act** and is forgotten when it stops, by `disable` or by a rate limit, its own or that of the handler it depends on. Enabled again, it waits a whole pace. Nothing of it is kept over a restart of the bot.
- **Time goes on without a session.** A timer counts before the first login, over a lost session and a login, as a `sleep` of an action does. A handler that needs the avatar tests `$me.online` or `$me.state`.
- **One event at a time.** A handler is handed no `timer` event while one it was handed waits for its filter or its turn or is being carried out. Free again, it is handed one event, not one for each pace that passed. Lateness of the bot does not add up: the events stay a pace apart unless one came a whole pace late.
- **Everything else is a handler as any other.** The filter, the pause, the rate limit, the parameters, the lists and every command of an action work as for any event. A pace shorter than the rate limit allows disables the handler, as any event that fires too often does.
- **The bot fires no `timer` event.** One is made by the scripted handlers for the one handler whose pace has passed. No other handler is handed it, and a handler written in Rust keeps time as before, through its deadline.

Not in this change: a time of day or a day of the week; a timer several handlers share, or one with a name; a timer that an action starts or stops, or that fires once; a first event at once when the handler is enabled; a pace shorter than a second; a pace for an event other than `state` and `timer`; and a timer that only counts while there is a session.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `bot-events`: "Event names" names `timer`; what a `timer` event carries and that the bot fires none.
- `event-handlers`: handlers for `timer` and when they are handed the event; the pace of such a handler, and "Setting the pace", "Enabling a handler" and "Showing handlers" for it; when the count starts and what forgets it; one `timer` event at a time.

## Impact

- `russel-core`: `events.rs` only: one entry of the table of events and `Event::Timer` with its name, time and record. `bot.rs` gains an arm where it matches on every event and nothing else: the bot's main loop already wakes at the handlers' deadline.
- `russel-handlers`: `scripted.rs`: a handler for `timer` among those that have a pace, the moment its count started, handing it the event in `Handlers::act`, its pace in `Handlers::deadline`, `rate pace`, `enable`, `show` and `event` for it; tests in `scripted/tests/` and `bot_tests/`.
- `russel-protocol`, `View`, `bot-handlers` and the `handler` command's forms are not changed.
- `README.md`, `docs/events.md` and `docs/test-rig.md`.
- No config key, no new dependency. A handler that exists is not changed: only `rate pace` for a handler that is for neither `state` nor `timer` answers with other words, naming both events.
