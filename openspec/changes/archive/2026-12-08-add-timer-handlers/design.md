# Design

## Context

The scripted handlers (`crates/russel-handlers/src/scripted.rs`) are one handler of the bot. The bot hands them every event they want through `Handlers::fire`, asks them for what to do next through `Handlers::act`, and wakes its main loop at `Handlers::deadline`, beside its other deadlines (`bot.rs`, where `self.handlers.deadline()` is one of them). Each of the three is given `now`, an `Instant`.

Two things in there already run on time alone:

- a `sleep` of an action, which the mailbox of the runtime ends (`self.mailbox.earliest()` in `deadline`);
- the pace of a handler for `state` (`add-state-handlers`): `Handler::pace`, `handed` (when it was last handed its event), `owed` (the state it has not been handed yet), `Handler::due`, `Handler::pace_ends`, and `Handlers::hand_due`, which makes an `Event::State` for that one handler and hands it over with `Handlers::hand`. `act` calls `hand_due` for every handler before and after it goes on with its firings, and `deadline` takes the earliest `pace_ends`.

`handler NAME rate pace DURATION` (`Handlers::rate_pace`) sets the pace and refuses a handler that is not for `state` (`Handler::paced`, the constant `PACED`). `Handlers::show` gives the pace of such a handler, and `Handler::new` gives every handler `DEFAULT_PACE`, `1s`, which only one for `state` reads.

An event's name has to be in the table `EVENTS` of `russel-core/src/events.rs`, 71 entries today, for `handler NAME event` to take it (`events::event`, `events::event_names`), and `Event::record` gives the values a handler reads. `Event::Placed { time }` is the one event that carries nothing but its time. Durations are whole seconds (`autoreply::parse_duration`), with `0` read apart. The handlers read the wall clock where they need a `time` for an event of their own: `wall_clock()`, which the handler that holds the placement uses for `placed`.

The user chose, for this change, that a timer's period is the handler's pace, set with the form that exists, over a form of its own and over timers the bot keeps by name.

## Goals / Non-Goals

**Goals**

- A handler acts because time has passed, with nothing happening around the avatar.
- No new form of the `handler` command, and no rule for a timer that a pace does not already have where one fits.
- A mistake is safe: no timer runs at a pace nobody chose, and one that runs too quickly is stopped by the rate limit.

**Non-Goals**

- A time of day, a day of the week, or anything read off a calendar.
- A timer with a name, one that several handlers share, or one a handler written in Rust is handed.
- A timer an action starts, stops or sets, and one that fires once.
- A pace shorter than a second, and a pace for any event but `state` and `timer`.
- Keeping a count over a restart of the bot.

## Decisions

### The event in the table

`EVENTS` gains one entry, `plain("timer", &TIMER)`, after `alert`, with the two fields every event has; it has 72 entries then. `Event` gains `Timer { time: u64 }`, written as `Placed` is, with its arms in `Event::name`, `time` and `record`. The name has no `:` and nothing below it, so `events::covers` needs nothing.

The event is in `russel-core` although the bot never fires it, because that is where the names and the types of `$ev` live: `enable` checks a handler's paths against the `EventDef`, and `Handlers::values` reads a `Record`. Making the record by hand in the handlers would leave `timer` as the one name `events::event` finds without an `Event` that has it.

Alternative, not taken: no entry in the table, and `timer` known to the `handler` command alone. `event_names`, the error of an unknown event and the README's table of events would each need the one exception.

### A handler for timer has a pace, and the pace is all it has

`Handler::paced` stays what it is, "for `state`". A second question, whether the handler ticks, is asked by the event's name too (a constant `TIMED`, `timer`). The two share `pace` and `handed` and nothing else: a handler for `state` is owed a state and handed it no sooner than its pace allows; one for `timer` is owed nothing and handed an event as soon as its pace has passed.

For a handler that ticks, `handed` is the moment its count runs from: when it began to act, and after that the moment of its last event. It is `None` while the handler does not act.

- **Keeping the count** (one function, called at the start of `act` and at the end of `Handlers::command`, both of which have `now`): for each handler that ticks, `handed = None` where it is not active (`Handlers::active`, which has the handler it depends on in it), and `handed = Some(now)` where it is active and has none. So an `enable`, of the handler or of the one it depends on, starts the count in the same call, and `deadline`, which has no `now`, finds it there. A handler disabled by its rate limit, inside `advance`, is found inactive at the next call.
- **Handing over** (beside `hand_due` in `act`, in both places): where the handler is active, free (`Handler::free`, as for `state`), has a pace, and `now >= handed + pace`, make `Event::Timer { time: wall_clock() }`, hand it with `Handlers::hand` as `hand_due` does, and move `handed` on (below). The loop of `act` that hands a `state` handler its next event after a firing ended does the same for a timer.
- **The deadline**: `handed + pace` for each active, free handler that ticks and has both. A busy one needs none: what frees it has the handlers go on.

`Handlers::fire` returns at once for an `Event::Timer` handed to it from outside, as it sends `Event::State` its own way: nothing raises one, and a handler for `timer` is to be handed it by its pace alone.

Alternative, not taken: the bot fires `timer` each second, or each minute, and a handler's pause thins it out. Every handler for it would be woken at the bot's rhythm, a pause is started by an action and so says nothing about a filter that turned the event away, and the rate limit would count against a tick nobody asked for.

### No pace until one is set

A new handler for `state` has `1s`, which is a limit and harmless. For a timer any default is somebody's surprise: a second disables the handler within a minute, a minute sends sixty messages an hour to whoever forgot the line. So a handler for `timer` has none, `enable` refuses it naming `handler NAME rate pace`, and `show` gives `pace: none`.

`pace` can stay a `Duration`: `0` is not a pace a timer can be given, so `Duration::ZERO` is free to mean "none" for a handler that ticks. `Handler::new` sets it by the event, and `set_event` on a handler that exists sets it anew where the event changes to `timer` or away from it, so that neither the `1s` of a former `state` handler becomes a timer's pace, nor a timer's `1h` the pace of a `state` handler. Setting the same event again changes nothing, as today.

A pace of `0` for a timer is refused in `rate_pace` with words of its own, since "every event" has no meaning without events. The shortest pace is then `1s`, which is what a duration can say.

### The first event comes a pace after the handler began to act

Not at `enable`. A startup script enables its handlers before the login, and an event at once would fire every timer into a bot with no session; and an operator who disables and enables a handler to change its action would set it off each time. Who wants something done at once has the events for it: `session:login`, `region:entered`, `placed`.

The count is forgotten whenever the handler stops acting, however short the stop, as a handler for `state` forgets what it was handed. Keeping it over a `disable` would make "an hour after it was enabled" depend on what happened before.

### Time goes on without a session

A timer counts before the first login and over a lost session, and its event is handed over there too. A `sleep` of an action already does this ("A sleeping firing"), and `$me.online` and `$me.state` are there to test. An action that needs the grid and runs without a session is refused as the control socket refuses the command, the firing fails, and the operator log has the line.

Alternative, not taken: no event while there is no session. A handler that tells its owner over XMPP, or one that only steers other handlers, would lose its timer for a reason that is not its own; and the rule would need a decision on a teleport under way, where there is a session and no state.

### One event at a time, and where the count goes on from

`Handler::free` is the test a handler for `state` has: nothing of it waits for its filter or its turn, and no firing is under way. A spawned command that went on by itself does not count, as there.

When an event is handed over at `now`, with `due = handed + pace`:

- `now - due < pace`: `handed = due`. The bot was a little late, or the handler was busy for less than a pace. The next event stays on the grid of moments the first one set, so lateness does not add up over a day of ticks.
- otherwise: `handed = now`. A whole pace or more was missed, behind a slow action, a filter that waited, or a machine that slept. One event is handed over and the count goes on from here: no burst, and no event that comes a moment after the one before it.

`rate pace` on an enabled handler changes `pace` and leaves `handed`, so the same rule gives "the new pace since the last event": a longer pace moves the next event out, a shorter one that has passed already hands one over at the next `act` and counts on from then.

Alternative, not taken: always `handed = now`. Simpler by a line, and each tick would be late by however long the main loop took to get there.

### What stays as it is

- The rate limit, the pause, the parameters, the filter, the lists, lazy values in a filter and every command of an action: `Handlers::hand` takes a `Fired` whatever made it. A pace of `1s` under the limit of 50 in `1m` disables the handler on its 51st event, by the rule that exists.
- Movement in an action: a handler for `timer` may move the avatar, as any handler but one for `moved` may. The events of that movement are held back from the scripted handlers as "Events of an action's movement" says, and its `state` events go to the handlers for `state`.
- `Fired::request` and `Fired::dialog` are `None`, so `accept $ev` and `dialog answer $ev` are refused by `enable` through the type of `$ev`, as for any event that is neither.
- `russel-core/src/bot.rs`, but for an arm wherever it matches on every `Event`; `View`; `russel-protocol`; the control socket's grammar of `handler`.

## Risks / Trade-offs

- **A timer with an action that needs the grid, and no test on `$me.online`, writes a refused command to the operator log each pace while the session is lost.** → It is one line a pace, it counts against the rate limit, and the README's example has the test.
- **`pace` now means two things**: at most one `state` event within it, and one `timer` event each. → The user chose the one form. The README and `show` say which it is by the handler's event, and `rate pace` on any other handler names both.
- **A `time` in `$ev` is read off the wall clock while the count runs on `Instant`.** A clock set back or forth changes `$ev.time` and not when the events come. → That is what `time` is for every event.
- **The count starts in `Handlers::command` and `act`, not at the moment of `enable` in the grammar.** A path that makes a handler active without either, were one added later, would start the count a pass late. → `act` runs on every pass of the main loop; the tests of "Disabled and enabled" and "The handler it depends on" pin the moment.
- **A handler for `timer` that depends on another, and whose own action enables or disables handlers**, can build a clockwork the rate limit is the only brake on. → So it is for every event; nothing here adds a way around the limit.

## Migration Plan

Nothing to migrate: no handler for `timer` exists, and no handler that exists changes. A startup script written for an older build is carried out as before. Going back means removing the handlers for `timer` from the startup script, which an older build refuses with the list of the events.

## Open Questions

- Whether a first event at `enable` is wanted as an option. Not asked for; `session:login` and `placed` cover the cases thought of.
- Whether a time of day is to be a second event (`clock`) or a filter on `$ev.time`, which needs the parts of a `time` as values. Left for a later change.
