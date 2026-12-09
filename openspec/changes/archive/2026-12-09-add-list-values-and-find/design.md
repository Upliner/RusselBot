# Design

## Context

See `proposal.md` for why. What the code has now:

- **A list the bot keeps is read apart from a value.** In `crates/russel-handlers/src/scripted.rs`, `Listed` (`Friends`, `Groups`, `Nearby`, and `Var` for a variable), `ListMethod` (`quick()`, `get()`, `must()`) and `ListSide` are the right of `in` and the left of `is empty`; `Listed::split` and `Listed::read_bare` read them before `Word::read` sees the text. `Word::Ready(Listed)` is the one value of a kept list, a `bool`.
- **A test reads a kept list from the bot when it is read.** `Handlers::kept_list` decides whether the list is to be read, waited for or given up; `kept_empty` and `member` then ask the `View`: `friend(uuid)`, `member(uuid)`, `nearby(uuid)`, and `friend_count()`, `group_count()`, `nearby_count()`. The `View` gives no element.
- **A value is read without the `View`.** `Word::value_in(&Values, Scope)` reads the event's record, `$me` and a variable out of `Values`, which is what the bot knew as the event arrived, and the outcomes of the event's lookups. `Word::get` is called some thirty times in `Handlers::step`. Every place that reads a word is handed a `View` all the same: `act`, `next` and `step` take one, and the runner of an action has it as `Lent::view`.
- **A lookup is one value of `events::Lookup`**, which is `Copy`: `Names(Uuid)`, `Group(Uuid)`, `Experience(Uuid)`, `Owner(Uuid)`, `Friends`, `Groups`, `Nearby`. A value that needs one gives `Read::Needs { lookup, must }`, one at a time; the handler has the bot make it (`Act::Lookup`), the outcome is kept with the event (`Values::keep`), and the value is read again. `Found::Listed` says of a list that the bot has it, and carries no element. `Handlers::lookup_line` writes the line of a lookup that failed for anything but `must()`.
- **`Bot::look_up` answers from what the bot knows, and asks otherwise.** For `Lookup::Names` it asks `Recorder::known` and `Commands::names_of`, and wants the name with `Recorder::want` where neither has it. The names the recorder wants go to the names worker together (`Bot::service_messages`), which sends them in requests of `BATCH` ids (`russel-protocol/src/names.rs`). An answer, and the grid's "no such avatar", is kept for an hour (`msglog::CACHE_LIFETIME`). `Bot::wanted` keeps the lookups under way and those answered in the last 5 seconds, and fails one that is not answered within `msglog::NAME_WAIT`.
- **What the bot has of each list.** The friends are a `HashMap<Uuid, Friend>` in `russel-protocol/src/friends.rs`, with `ids()` and no order. The groups are a `Vec<Membership>` in `russel-core/src/groups.rs`, each with its name. The avatars nearby are `Nearby::Known(Vec<Uuid>)` in `bot.rs`, or `Unknown`, or `Hidden` by RLV.
- **A method is a row of `METHOD_TABLE`** in `scripted.rs`: its name and what it takes, nothing or one word written out (`zone`). `read_args` already splits the arguments of a call in braces into `Arg::Value(Word)` and `Arg::Written(String)`; a row refuses an `Arg::Value` today. A step of a path is `events::Step`, which `russel-core` types (`walk_to`) and reads (`Value::read`); it holds no `Word`, since a `Word` and its roots belong to `russel-handlers`.
- **`Display` of a `Word` writes the bare form**, with no braces.

Decided with the user: `find()` looks the names up first, and `find_quick()` is the search without that lookup.

## Goals / Non-Goals

**Goals:**

- A kept list read by the one reader of values, with everything written today reading, refusing and showing as before.
- The elements of the three lists for a handler, scripted or written in Rust, with what the bot knows of each.
- An argument that is a value read at a firing, with its lookups, by the path every word's lookups take.
- One lookup for the names of a whole list, made of what the bot has for one name.
- A shape that `$nearby.objects` and `$grid.avatars` fit into: a collection of the bot's at the root of a value, with calls on it.

**Non-Goals:**

- A list as a value a command or a variable takes. No command has an argument that is a list.
- `find()` on a list inside a record, which no event carries, and on a variable, whose elements are no records.
- Asking the grid for one element's field at a time, and a search that ends early where a match is among the names the bot has.
- More than the names. `state`, `online` and a distance of an avatar nearby wait, as `docs/objects.md` says.

## Decisions

### A kept list is a root of a `Word`, and what is read of it is part of that root

`Word` gets one variant for a kept list in place of `Ready(Listed)`: the list, the method it is read with (`quick()`, `get()`, `must()` or none), and what is read of it:

- nothing: the list itself, which is what the right of `in` and the left of `is empty` take, and no value;
- `ready()`: a `bool`, as today;
- `count()`, and the steps after it;
- a search, `find` or `find_quick`, with its field and its value, and the steps after it.

The steps after a count or a search are `events::Step`s, read by `Value::read` off the `int` or the element, so `into<T>()` after `count()` and a field or a lazy method after an element need nothing new. The reader of values takes the roots `$friends`, `$groups` and `$nearby` (with the one field `avatars`), bare or in braces; `Listed::split` and `Listed::read_bare` go into it, with the errors they give today. `ListSide` stays as what a test holds of a list: a variable, or the list and method of such a `Word`.

Why the search is no `events::Step`: its value is a `Word`, with a root and a scope of variables, and `russel-core` knows neither. A step that held one would pull the reader's types into the core, or need a second, poorer form of a value there. A search is also read from the bot, not from a value the event carries: it needs the `View` and two lookups of its own. At the root it has all three at hand, and the core keeps the two things that are its own: what a field of an element's type is, and whether an element matches.

Alternative not taken: **type the list as a `lazy<list<T>>` and let `enable` refuse it where no list may stand.** It is the more regular rule, and it would move a dozen errors from the command that writes the value to `enable`, the scenarios of "Writing the avatars nearby" and "Whether a kept list is ready" among them, for no gain: the list still fits nowhere a value stands.

What this leaves for later: a search after a list that an event carries, or after a variable, has no place in a path yet. When the first list of records appears inside a record, `find` becomes a step there as well; the rows of the method table and the checks of `enable` are written so that they serve both.

### Two rows of the method table that take a value

A row says what a method takes as a list of kinds: a word written out, or a word written out or a `$` value. `find` and `find_quick` take a field, written out, and a value of either kind; `zone` takes its one word. The reader checks the number of arguments and the kind of each against the row, with the errors of "What find() may follow, and what may follow it": a field that is a `$` value, and any number of arguments but two.

A call with arguments is written in braces, as `add-value-expressions` decided; `zone` alone keeps its bare form. So `$groups.find(name,Builders)` without braces is refused when it is written, though it has no blank.

`enable` checks the rest, where the handler's event and its variables are known: that the field is one of the element's type (`Type::fields`), that a value written out reads as the type of the field's value (`events::read`), and that a `$` value fits it (`Type::fits`). The type of a lazy field's value is the type inside the `lazy`.

### The value of a search is read first, then the list, then the names

Reading a search goes in this order, and stops at the first thing it needs:

1. **VALUE.** A `$` value is read by `Word::value_in`, a lazy one as `get()` reads it. Where it needs a lookup, the search needs that lookup. Where it is absent, the search is absent, and nothing else is asked.
2. **The list**, as `Handlers::kept_list` decides for a test today: read where the bot knows it; given up where its lookup failed for the event; not waited for after `quick()`; looked up otherwise; and with `must()` the event turned away where it does not come.
3. **The names**, for `find` on a lazy field only: the lookup of the names of the list (see below). Not yet made for the event, it is needed. Made, it is done with, whether it found the names or failed.
4. **The elements**, read from the `View`, the first whose field equals VALUE by `events::equal`.

Each step is the one lookup `Read::Needs` already carries, so the loop that makes a firing's lookups one after the other, and the filter that waits, serve as they are. `count()` is steps 2 and 4.

Why VALUE first: it is what a membership test does with its left side ("A test whose LEFT is absent SHALL NOT wait for the list"), and a search for nothing should cost nothing.

### Where the names do not come, the search is made with what the bot has

The open point of the proposal. The other choice was null. A list of friends may hold an account that is gone and never answers; with null, one such friend would make every `find()` by name over `$friends` fail for good. The grid's "no such avatar" answers the lookup, but a simulator that drops one request would do the same harm for an hour of events. So a failed lookup costs the wait and a line in the log, and the search still finds whoever the bot has a name for.

The line is the one every failed lookup has, with the handler, the value as written and the reason. It is written once for an event, since the outcome is kept with the event.

### One lookup for the names of a list

`events::Lookup` gets two values, the names of the friends and the names of the avatars nearby. They stay `Copy` and carry no UUIDs: like `Lookup::Friends`, they name a list of the bot's, and what they find is `Found::Listed`.

`Bot::look_up` for one of them:

- fails at once where the bot does not know the list, with the reason the list's own lookup would give;
- is answered at once where every element has names in the recorder's cache or with `Commands::names_of`, or is known to the recorder as one the grid has no name for;
- otherwise calls `Recorder::want` for each element that has neither, and leaves the lookup under way.

When names are resolved (`Bot::names_resolved`) or have failed (`Bot::names_failed`), the bot looks at each list lookup under way again and answers it once no element is left wanting. The 5 seconds of `Bot::wanted` fail it otherwise, as they fail every lookup.

`$groups` has no such lookup: `Membership` has the name.

Alternatives not taken:

- **A `Lookup::Names(uuid)` for each element.** It needs nothing new in the bot. A firing asks for one lookup at a time, so a region of forty avatars would be forty rounds; asking for all at once would change what `Read::Needs` is for every value.
- **A lookup that carries the UUIDs.** It would not be `Copy`, and it would not be one lookup for two handlers that read the list a moment apart with one avatar more in it.

How many names: the recorder hands the names worker everything it wants, and the worker sends them in requests of `BATCH`. A list of 300 friends is a handful of requests on the first search and none for the next hour. `MAX_PENDING` is about messages that wait and does not limit `want`. A list that changes while the lookup is under way is judged as it is when the answers come: an avatar that arrived in between is one more name wanted, and the lookup may run into its time limit.

What the lookup does not do: refresh a name that is about to expire. A name looked up 59 minutes ago is one the bot has.

### The `View` gives the elements, in the order of their UUIDs

`View` gets three questions beside the six it has: the friends, the groups and the avatars nearby, each `None` exactly where the count is. An avatar is an `events::Avatar` with its UUID and the names `Recorder::known` or `Commands::names_of` has; a group has its UUID and its name. `Bot` sorts each by UUID. The stand-in grid of the tests answers the same.

`Word::value_in` and `Word::get` take the `View`. Every caller has one.

Why read with the value, not with the event: `value-lists`, "Lists the bot keeps", already says that a filter reads the elements as they are when the test is read, and an action may read them seconds later, after a `sleep`. A copy made as the event arrives would be a second rule, and a cost for every event of every handler that never reads a list.

Why the order of UUIDs (the other open point): the friends have no order, and an order of arrival for the avatars nearby would change with each list the simulator sends. "First" only matters where several elements match, which a UUID and a legacy name never do and a display name may. Any fixed order serves; this one needs no state. The objects nearby may want the nearest first, and can say so for themselves.

### `show` writes braces where a call needs them

`Display` of a `Word` writes a search as `${ROOT.find(FIELD, VALUE)...}`: in braces, a comma and a space between the arguments, the field bare, a value written out between double quotes with `quote`'s escapes, and a `$` value as its own `Display` gives it, which is always bare inside the brackets. A value without a search is written bare, as before.

Always quoting the written value costs a pair of quotes on a UUID and saves a rule for when a word may go without: one that is empty, starts with `$`, or holds a blank, a comma, a bracket or a quote.

## Risks / Trade-offs

- **`find()` by name over `$friends` waits up to 5 seconds on the first event** where a name does not come → It is the wait every `get()` has. `find_quick()` is there for a handler that must not wait, and the line in the log names the value.
- **A search asks the grid for many names at once** → Only for those the bot lacks, once an hour at most, through the request the viewer itself uses. The rig run counts the requests.
- **A failed names lookup still finds a match**, so a handler cannot tell "nobody of that name" from "the name did not come" → The log line says which; `ready()` for a search is left for when someone needs it.
- **Two readings of one list in one command may differ**, the test of a filter and the action after it among them, since each reads the list as it is → So it is for `in` today. A handler that needs one answer keeps it: `pause key`, or a variable.
- **The names of friends are asked for whether or not RLV hides names nearby** → Nothing new is told: a handler can already look up the names of any avatar by its UUID (`Lookup::Names`), and `$nearby.avatars`, where a restriction decides, is hidden whole before a name is asked for.
- **`value_in` with a `View` touches some thirty call sites** → Done first and alone, with the test count as the check (see `tasks.md`).
- **The search at the root does not yet serve a list inside a record** → No event carries one. The table rows and the checks are shared when one does.

## Migration Plan

Nothing is kept in a form that changes. A startup script written before this change reads as before: `$friends.count()` was refused and is taken now, and no value that was taken is refused. Rolling back is the previous build.

## Open Questions

- Whether `find()` should end early where a match is among the names the bot has. It would spare the wait in the common case and give another element than the full search where two share a display name; left until a handler shows the need.
