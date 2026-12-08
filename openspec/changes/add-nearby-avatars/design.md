## Context

`add-lazy-kept-lists` built the lists the bot keeps as lazy values. `$friends` and `$groups` stand on the right of `in` and `not in`, alone or with `quick()`, `get()` or `must()`; `ready()` of either is a `bool`; and behind each is a lookup without a UUID (`Lookup::Friends`, `Lookup::Groups`) in the table of the handlers' lookups, with its 5 seconds, its lines and its one lookup for an event. `docs/objects.md`, "`$nearby`", decided a third such list for later: `$nearby.avatars`, every avatar in the region, unknown until the simulator's first list after an arrival, while RLV holds `shownearby`, and whenever RLV hides any avatar's name.

What the bot has for it:

- `Session::avatars` gives the avatars in the region other than the bot's own: those the simulator has described, and those of its list of the region's avatars (the "coarse" list, `sim.coarse`). `Session::avatars_known` says whether that list has come since the avatar entered the region; entering a region empties it, and what the region left behind still sends is not read. `scan avatars` reads both (`Commands::look_avatars`).
- The session reports no event when the list comes. `scan avatars` polls for it.
- `rlv::Limits` answers `nearby()` for `shownearby` and `hides(avatar)` for `shownames`, `shownames_sec` and `shownametags` with their exceptions. `Origin::limits` gives the limits a command is held to; for what the bot does by itself that is every holder's restrictions.
- `Session::present` fails while a teleport or a logout is under way. `View::state` is absent then, and a `moved:tp` event arrives in that time.
- `lookups::Table` keeps an answered lookup for `NAME_WAIT` so that every handler that waited reads it, and `forget_lists` drops the found list lookups when the session ends.

In `scripted.rs` a kept list is `Listed::Friends` or `Listed::Groups`, read by `Listed::kept(base)` where `base` is the argument up to its first `.`. That is the one place where a name with a field does not fit yet.

## Goals / Non-Goals

**Goals:**

- `$nearby.avatars` as a third list the bot keeps, with everything the two have: the three methods, `ready()`, the lookup, the lines, one lookup for an event.
- The list is never given in part: RLV that hides one avatar hides the list.
- No change to `russel-protocol`, and none to what `scan avatars` does.

**Non-Goals:**

- `state` and `online` of another avatar, and with them the distance to one. The list says who is in the region and nothing about where.
- `$nearby.objects`.
- The list as a value: in a command, with `contains`, or counted.
- An event for an avatar that arrives or leaves.

## Decisions

### A kept list whose name has a field

`Listed` gets `Nearby`, written `$nearby.avatars`, and the reading of the right side of `in` takes the longest name of a kept list the argument starts with before it looks for a method: `$nearby.avatars`, `$nearby.avatars.quick()`, `$nearby.avatars.ready()`. `Word::read` and `Listed::read` both go through one function that splits an argument into the kept list and what follows it, so that `ready()` and `no_value` see the same name.

`$nearby` followed by anything else has an error of its own, since "is no list" would be a poor answer to `$nearby.objects`:

```
`$nearby` has the field `avatars` and no other: `$nearby.avatars` is the list of the avatars in the region
```

The errors that name the lists the bot keeps take the names from one constant, so that the next list is one line: `only $friends, $groups and $nearby.avatars take a method`, and the right side of `in` as "a list's name, `$friends`, `$groups` or `$nearby.avatars`".

Alternative considered: `$nearby` as a root like `$me`, with `avatars` as a field of the type `list<Avatar>`. That is what the table of `docs/objects.md` draws, and it is where the value is headed once a list can be a value. Today a kept list is no value and is read through the `View` when the test is read; a root with one field that may stand in one place would be a second way to write what `Listed` already is. The spelling is the same either way, so nothing is closed.

### What the list holds

What `Session::avatars` gives: the other avatars the simulator's list names and those it has described, by UUID. The bot's own avatar is not in it, as it is in no listing of `scan avatars`. No distance is asked: the simulator's list covers the region, and an avatar it has only listed has a rough place and no more.

The list is as the simulator last told. An avatar that arrived a moment ago is in it from the simulator's next list on, which is a matter of a second or so; the bot does not wait for that.

Alternative considered: the avatars within chat range, or within a distance given as an argument. A handler that wants "close" wants a number, and that needs `state` of another avatar and arithmetic, both of which wait. "In the region" needs neither and is what the simulator's list is.

### When the bot knows the list

One function of `Bot` answers in three ways, and everything else reads it:

- **not known**: no session; `Session::present` fails, which covers a teleport and a logout under way and the time before the avatar has entered a region; or `Session::avatars_known` is false;
- **hidden**, with the restriction: `Limits::nearby()` refuses, or `Limits::hides` holds for one of `Session::avatars`;
- **known**, with the avatars.

`View::nearby(avatar) -> Option<bool>` is `None` for the first two, as `View::friend` and `View::member` are `None` where the bot does not know. `Handlers::kept_known` and the flag for `ready()` ask it with the nil UUID, as they ask the other two.

The stand-in grid of the tests has `avatars()`, `avatars_known` and `restrictions()` already, and `offline` for "no session".

### RLV hides the whole list

The limits are those of the bot's own doing: `Limits::new(self.rlv.in_force(), None)`, every holder's restrictions, none while RLV is off. A filter test is not a command, so it has no standing and is never the exempt command of an override. `events.md` says the same of everything a handler does: `rlv mode override` exempts nothing.

`shownearby` hides the list as it refuses `scan avatars`. An avatar that `shownames`, `shownames_sec` or `shownametags` hides, by `Limits::hides` with its exceptions, hides the list too: a list without the hidden ones would say of every sender it does not hold "this one is not here, or is one of the hidden", and a list with them would name who a viewer shows as nobody. With nobody hidden in the region the list is known, restriction or not, and that is what a viewer under `shownames` shows as well: an empty region, or only avatars whose names are excepted.

Alternative considered: unknown whenever one of the three restrictions is in force at all (`Limits::names_hidden`), whoever is in the region. It is simpler to say and does not change as avatars come and go. It also makes the list useless under a collar that holds `shownames` with exceptions for the people the avatar is to answer, which is what such exceptions are for. `Limits::hides` is the rule `scan avatars` already follows for each line.

`showminimap` hides where avatars are and not who they are. The list has no places.

### The lookup

`events::Lookup` gets `Nearby`, a list lookup (`is_list`), found as `Found::Listed`. In `Bot::look_up`, after the check for a session that every lookup has:

- known: answered at once with `Ok(Found::Listed)`;
- hidden: failed at once, with the restriction as the reason;
- not known: the entry stays `Asking`, and nothing is sent.

A look beside `Bot::look_at_state`, at the places where the bot has taken in what the session received, answers a `Lookup::Nearby` that is under way once the list is known or hidden. It costs one check of the table when no handler waits. A list that does not come runs into the table's deadline and fails with `lookups::too_late()`; a session that ends fails it with `fail_all`.

Failing at once under RLV matters more here than the wait does for `$groups`: a restriction lasts for hours, and a filter that waited 5 seconds for every message under `shownearby` would hold every later event of its handler behind it.

Alternative considered: a `SessionEvent` for the simulator's first list of a region, answered as `SessionEvent::Groups` answers `Lookup::Groups`. It would be one more event of `russel-protocol` for one reader, and it would not be enough: the list may come while `present` still fails at the end of a teleport, so the bot would have to look again when the avatar has arrived. The look covers both.

### A found list is of one region

The table keeps `Done(Ok(Listed))` for `NAME_WAIT`. For `$groups` that is right until the session ends. For the avatars nearby it is wrong as soon as the avatar leaves the region or a restriction arrives: a handler that looked the list up two seconds after a teleport would be told that the bot has it, would find `View::nearby` saying `None`, and its test would fail without the wait for the new region's list.

So `Bot::look_up` drops a found `Lookup::Nearby` from the table where the bot does not know the list now, and then asks as for a lookup nobody made. The handlers that waited for the old one have read it: their event keeps what its lookup came to (`Values::keep`).

Alternative considered: forgetting it at every moment the list stops being known, a teleport begun, a region entered, a restriction added. Those are many places, and one that is missed is a test that fails silently. At the lookup there is one.

For an event that already has `Ok` and then finds the list gone, as when the avatar is teleported while the handler's filter waits for a name, the last step of `Handlers::kept_list` holds as it is: the test is not decided, and `must()` turns the event away.

### `ready()` and the elements

`Values` gets a third flag beside `online` and `groups_ready`, taken in `Handlers::fire` from `view.nearby(nil).is_some()`. `Handlers::member` reads `view.nearby(avatar)` for a left side that is an avatar, and says no, where the bot knows the list, for one that is not: an object is no avatar nearby, as it is no friend. The type of the list at `enable` is `Avatar`.

### The lines

Those of the other kept lists, with the list as written:

```
handler here: lookup of `$nearby.avatars` failed: the grid did not answer within 5s
handler here: lookup of `$nearby.avatars` failed: RLV hides the avatars nearby (shownearby)
handler here: turned away im:avatar: `$nearby.avatars.must()` is absent
```

The reason of a hidden list names the restriction and not its holder: the line is for the operator log, where the handler's name already says whose test it was, and `rlv status` lists the holders.

### A handler written in Rust

`Act::Lookup(Lookup::Nearby)` and `View::looked_up` work as for the other two. `Found::Listed` says that the bot has the list; the handler then asks `View::nearby`.

## Risks / Trade-offs

- A handler with a bare `$nearby.avatars` writes one line for every event while a restriction hides the list. → That is what a failed lookup does everywhere, and it is the operator's sign that the handler is blind. README says to write `.quick()` where the list is not worth a line, and `$nearby.avatars.ready() == true` as a test of its own for a handler that is to stay silent.
- A test right after an arrival waits up to 5 seconds, and the handler's later events wait behind it. → As for `$groups` after a login; `quick()` does not wait.
- Whether the list is ready changes as avatars come and go under `shownames`. → The readiness says no more than a viewer shows: that somebody whose name is hidden is in the region. The alternative above trades that for a list that exceptions cannot open.
- The simulator's list is a moment old. An avatar that sends a message as it arrives may not be in it yet. → Said in README; the bot does not hold a message back for the next list.
- `View::nearby` builds the list for every test that reads it. → A region has tens of avatars and a filter a handful of tests; `scan avatars` does the same for every look.

## Migration Plan

Nothing to migrate: `$nearby` and everything after it is an error today, so no startup script has it. The archive merges the deltas into `value-lists`, `event-handlers`, `bot-handlers` and `rlv-restrictions`.

## Open Questions

None that block the change. Whether a restriction that hides names is to hide the list only where it hides somebody in the region, as decided here, or whenever it is in force, is the one decision above that a reviewer may want the other way; the difference is `Limits::hides` over the list against `Limits::names_hidden`, and two scenarios of `rlv-restrictions`.
