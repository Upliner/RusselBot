## Context

The bot fires `state` from `Bot::look_at_state`, once for each pass of the main loop in which the avatar's state is not what it was at the last look: `events::StateChange` with `state` and `old`, each an `Option<AvatarState>`. The handler that holds the placement reads every one. The `handler` command refuses the name: `state` is not in `events::EVENTS`, and `Event::record` gives no record for `Event::State`, which is how `Handlers::fire` leaves it out.

`add-me-state` built what a filter on the event reads: `Type::AvatarState`, `Vector`, `Sitting` and `float`, read through their fields and refused as a whole. `docs/events.md` left the event closed for one reason: it fires on every change of position, several times a second while the avatar falls or a seat carries it, and a handler made for it "would reach the rate limit of 50 in a minute at once", so that it "needs a rate limit of its own for it, or a threshold".

Three facts of the code shape the answer:

- The rate limit counts firings whose action starts, and disables the handler. A filter that turns the events away keeps a handler under it, but a filter such as `$ev.state.position.z < 20` holds for every event while the avatar is below 20 metres and moves.
- One firing of a handler runs at a time; the others wait in `Handler::waiting`, which has no bound. With an action that sleeps, every `state` event that passed the filter would wait behind it.
- A pause does not help: the events inside it are dropped, so a handler would never learn where the avatar came to rest.

`state` differs from every other event in that it says what is, not what happened: nobody needs each position on the way. So the events can fold.

The scripted handlers are one handler of `bot-handlers`: `Handlers::fire` is handed every event any of the operator's handlers wants, `Handlers::act` is called with the time whenever something may go on, and `Handlers::deadline` tells the bot when to call again.

## Goals / Non-Goals

**Goals:**

- `handler NAME event state`, with `$ev.state` and `$ev.old` read as `$me.state` is.
- A handler for `state` that cannot be drowned: bounded in how often it is handed an event, and in how many of them wait.
- Nothing lost that lasted: the state the avatar ends in reaches the handler, and `old` joins each event to the one before it.
- No change to what the bot fires, to `View`, to the handlers written in Rust or to `russel-protocol`.

**Non-Goals:**

- A threshold in metres, a distance, or a margin for two `float`s: the language has no arithmetic.
- A pace for any other event. Two instant messages cannot fold into one.
- A pace shorter than a second: a duration is whole seconds everywhere (`parse_duration`).
- `state` of another avatar.
- Keeping a handler for `state` from moving the avatar.

## Decisions

### The event in the table

`EVENTS` gets `plain("state", &STATE)`, 68 entries, with `STATE` as `type`, `time`, `may("state", Type::AvatarState)` and `may("old", Type::AvatarState)`. `Event::record` gives `Event::State` those fields, each from `AvatarState::value` or `Value::Absent`. `state` is a name of its own and no family; `state:position` names nothing.

Everything else about reading it is built: `resolve` follows `state.position.z` through `AVATAR_STATE` as it does for `$me.state`, `Type::AvatarState` is not `comparable`, so a state as a whole is refused by `enable`, and `$ev.state.seat.owner` is the lazy owner of an `Object` with a UUID.

A test that reads a field of an absent state does not hold, as "A test on an absent value" says. `$ev.state.region != $ev.old.region` therefore does not hold for the event of a login, whose `old` is absent. The README says so and gives `$ev.old is null or ...`.

### A pace, and not a threshold or the event as it is

The user chose the pace over three alternatives:

- *A threshold in metres.* No timer, but a fast seat still floods, and it needs a distance the language cannot name elsewhere.
- *Not for position alone.* Naturally bounded, but `$ev.state.position` would be tested only when something else changed too.
- *As it is.* Nothing to learn, but the firings that wait have no bound.

A handler for `state` has a pace, a `Duration`, `1s` when the handler is made: it is handed at most one `state` event within it. The pace is the handler's, not the scripted handlers': one handler may want a second and another a minute.

The pace comes before the filter. A handler is *handed* an event when its filter begins to read it; what the filter turns away has been handed over, and starts the pace. Pacing after the filter would make `old` depend on the filter, and a test of `$ev.old` against `$ev.state` would then test against itself.

### What a handler keeps

For each handler for `state`:

- `seen: Option<Option<AvatarState>>`: the `state` of the event it was last handed. The outer `None` is "none since it began to act".
- `handed: Option<Instant>`: when that was.
- `owed: Option<(Option<AvatarState>, u64)>`: the state as the bot last told it, with the time of that event, where it differs from `seen` and was not handed over.

When the bot fires a `StateChange`, for every handler for `state` that acts:

1. If `seen` is the outer `None`, `seen` becomes the event's `old`: the first event the handler is handed carries the bot's `old`.
2. `owed` becomes the event's `state` and `time`, or nothing where that state equals `seen`.
3. The handler is handed what it is owed if it is due (below).

A handler is *due* when it is owed an event, it is free, and `handed` is none or at least its pace ago. Handing over makes the record with `state` from `owed` and `old` from `seen`, sets `seen` to that state and `handed` to now, clears `owed`, and puts the event through the path every event takes: the filter at once, or the queue of events that wait to be filtered.

`Handlers::act` hands over what is due before it goes on with a handler, and again after `advance` when the handler's firing ended in that call, so that a handler which became free is not left until the next event. `Handlers::deadline` is the earlier of the mailbox's and the earliest `handed + pace` among the handlers that are owed an event and free. A handler that is owed one and busy needs no deadline: the answer or the end of the sleep that frees it calls `act`.

`Handlers::fire` is given the time; the trait's `fire` has it and passed it on to nobody so far.

### Back where it was

Where the state returns within the pace to what the handler was last handed, step 2 clears `owed` and nothing is handed over. The comparison is `AvatarState`'s equality, the one `Bot::look_at_state` uses, so a position that differs in its last digit is another state. A sit on the ground and a stand within one pace are then not seen by that handler; `sit:seated` and `moved:sit` are the events for what happened.

### One event at a time

A handler is *free* when `filtering` and `waiting` are empty and `firing` is none. While it is not, it is handed nothing and its `owed` keeps the latest state. This bounds `waiting` of a handler for `state` at one, whatever its action takes, and it is what makes the latest state arrive after a slow action instead of twenty stale ones.

A spawned command that went on by itself (`detached`) does not count: the firing has ended, and the handler takes the next event.

The pace runs from the handing over, not from the end of the firing: a firing that took half a second leaves half a second of the pace.

### What is read when

`Values` of a paced event are made when it is handed over, for that handler alone: its record differs from the next handler's in `old`. `$me`, `$me.state` and the ready flags of the kept lists are read from `View` then. `Handlers::fire` makes `Values` once for an event and clones them today; the part that hands an event to one handler is split out, and the `state` path calls it with its own record.

`$ev.state` and `$me.state` are not the same value: `$me.state` is absent while a teleport or a logout is under way, and `$ev.state` is what the bot's event said. The README says which to read.

`time` is the time of the last `StateChange` folded into the event.

### `rate pace`

```
handler NAME rate pace DURATION
```

`control.rs` reads it into `HandlerForm::RatePace`, beside `rate period` and `rate limit`; the usage of `rate` names all three. `rate` is where it belongs: it is about how often the handler is given something to do, and `pause` already means something else.

- DURATION is read by `parse_duration`: `0`, or whole seconds up to 365 days.
- `0` is allowed and hands over every event that fires while the handler is free. It is the event as it is, for an operator who filters well.
- It works while the handler is enabled, as `rate period` does, and applies to the event that is owed.
- For a handler that is for another event it is refused:

```
the handler `greet` is for `im:avatar`: only a handler for `state` has a pace
```

The answer and `show`:

```
handler fall: pace 5s
```

```
rate limit: 50 in 1m
pace: 1s
```

`show` gives the line for a handler for `state` only. The pace is kept when `handler NAME event` changes the event of a disabled handler, and is read again if the event comes back to `state`; nothing shows it meanwhile.

A dependent handler that `pause on state KEY` makes is a handler for `state` like any other, with a pace of its own.

### A handler that does not act

`disable`, the rate limit and `delete` clear `seen`, `handed` and `owed`, and so does `fire` for a handler for `state` that does not act when a `StateChange` comes, which covers a dependent handler whose base is disabled. `enable` starts from nothing: the first event after it is handed over at once with the bot's `old`. A change while the handler did not act is not made up for: it was not there to see it, as with every event.

### Movement is allowed

`Handlers::check` refuses `tp`, `tplm`, `requesttp`, `sit`, `stand` and `home` to a handler for `moved`, since a `moved` event fires for the command whatever comes of it. `state` fires only when the state is another one, so a handler whose filter describes the state it does not want ends by itself: `$ev.state.sitting == ground` with `stand` acts once. `state` is not among the families a movement of an action holds back (`MOVEMENT`), and stays out: the handler is handed the state its own command brought about, after its firing has ended, since it is busy until then.

The rate limit stays what it is and is the breaker. With the defaults a handler that acts on every event it is handed reaches 50 in a minute, since the pace lets through 60.

### The lines

Nothing new in the operator log: `handler fall: acting on state` as for any event, and the line of the rate limit. An event folded away writes nothing, as an event the filter turns away writes nothing.

## Risks / Trade-offs

- **A slow loop the rate limit does not break.** Two handlers that undo each other, or one whose pace is longer than `1s`, can act for ever below 50 in a minute. → Each firing writes its line to the operator log; the README says that a handler for `state` that moves the avatar needs a filter on the state it wants to end. The alternative, refusing movement as for `moved`, would take away the one use that `sit:stood` and `moved` do not give: acting on what the avatar came to, whoever moved it.
- **With the defaults, an unfiltered handler is disabled after 50 seconds of continual movement.** → That is the rate limit doing its work. `rate pace 2s` or a limit of the handler's own avoids it; the README says so beside the defaults.
- **A change that did not last is not seen.** → Said in the spec ("Back where it was") and the README, with the events that tell what happened.
- **`old` is not the bot's `old`.** A handler written in Rust and a scripted one see different `old` states for the same change. → Each sees a chain without a gap, which is what `old` is for.
- **An event handed over late reads `$me` and the kept lists as they are then.** → It is the moment the handler is told; the spec says so.
- **A handler for `state` whose filter waits for a lookup is busy for up to 5 seconds.** → It is handed the latest state after it, which is the point of folding.

## Migration Plan

None. No handler for `state` exists, since the command refused the name, and no other handler has a pace.

## Open Questions

- Whether the default pace should be such that the default rate limit is never reached by events alone (`2s`). `1s` is what was chosen; the trade is a livelier handler against one more setting to know.
- Whether a handler for `state` should be refused movement after all, as one for `moved` is.
