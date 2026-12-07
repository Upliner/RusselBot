## Context

See `proposal.md` for the motivation, and `docs/objects.md`, "Lazy fields", for the type as it was decided with the user: the four methods, the conversion through `get()`, the fields, and the points settled since (`must()` ends the firing, a filter waits, `ready()` is true only where the field is ready, with a value or, for `person`, with null, a lookup has 5 seconds and is made once for an event). What shapes the approach:

- An event reaches the scripted handlers as a `Record` that `Event::record` builds when the event fires. A field the bot does not know then is `Value::Absent`; the names come from a closure the bot hands the event's builder (`Recorder::known`, then `Commands::names_of`).
- `Handlers::fire` reads a handler's filter at once, with the `View` it is lent, and queues a `Fired` for each handler the event passed. Reading a value (`Word::get`) is a plain function of the record, the bot's own avatar and the parameters.
- Since `add-async-runtime` a firing is a task, `firing(cx)`, polled inside `Handler::next`. It reaches the handlers' state through `cx.with(|lent| ...)`, where it is lent the `View` and `now`, and waits by `cx.sleep`, `cx.later` and `rt::ready`. `next` gives the bot an `Act`: a command, an event to raise, or `Look(uuid)` for an object the simulator has not described, whose outcome the handler learns by asking the `View` again.
- The bot already makes every lookup this change needs, each for a purpose of its own: the names of an avatar for the message log (`Recorder`, with a cache, `NAME_WAIT` of 5 seconds, and the thread that asks the grid, answered by `NetEvent::Names`); a group's profile (`ask_group_profile`, answered by `SessionEvent::GroupProfile`); an experience's name (`ask_experience`, `Commands::experience_named`); an object's owner (`request_object_owner`, `SessionEvent::ObjectOwner`). A `request` event waits for the owner and the experience's name before it fires.
- A handler written in Rust is handed an event as typed values (`events::Avatar` with `name: Option<String>`), which `bot-handlers` fixes.

## Goals / Non-Goals

**Goals:**

- A handler reads a value the grid has yet to give by waiting for it, and says so, or not, in the path.
- A filter with no lazy field, and every handler that reads none, behaves to the moment as it does today: the existing tests pass with their bodies unchanged but for those the proposal names as breaking.
- One lookup serves everyone who waits for a value, and nobody waits longer than 5 seconds for one.

**Non-Goals:**

- A change to the typed values a handler written in Rust is handed. It gets a way to have the bot look a value up, and asks.
- Lazy lists (`$friends`, `$groups`), lazy fields that no event carries yet, and a lazy parameter.
- Firings of one handler side by side. A handler's events are still acted on one at a time.

## Decisions

### The type and the value

`Type::Lazy(&'static Type)`, named `lazy<T>`. A field's table entry says that it is lazy; `Type::fits`, `comparable` and `ordered` are asked of the `T` once a method or the conversion has taken the `lazy` away.

`Value::Lazy` holds what the field is ready with: a value, null for a `lazy<T?>` that is ready with none, or nothing where it is not ready; and what would be looked up: an `events::Lookup`, one of the names of an avatar, the name of a group, the name of an experience, the owner of an object, each with the UUID it asks about; or none, for a field no lookup can give, such as the owner of an object without a UUID. The builders of the events make it from what they use today: where they wrote `Absent` for a name they do not know, they write a lazy value that is not ready and names its lookup.

`Sender.name` and `Sender.person` are worked out from the member, so they are lazy where the member's field is: `person` of an object is its `owner` narrowed to an avatar. It is a `lazy<Avatar?>`: ready with null where the owner is a group, and for a `System`, so that `ready()` tells a sender that has no person from one whose person the bot does not know. A failed lookup of the owner leaves it not ready, and `must()` ends the firing only there.

### A path with methods

A step of a `Word`'s path is a field or a method. `Word::read` takes `name()` as a method and refuses a name that is none of the four when the word is read, which is when the test or the command is added. `check` walks the path with the types: a method needs a lazy field before it, `quick()`, `get()` and `must()` give `T`, `ready()` gives `bool` and ends the path, and a lazy field with no method after it is converted as `get()` would. What `check` gives for the whole path is what it gives today for a `T?`.

### Reading a value can wait

Reading stays a function, of the record, the bot's avatar, the parameters and now also of what the lookups of this event have come to: `read(word, outcomes)` gives a value, or "needs this lookup", or "`must()` cannot give its value". Whoever reads loops: on "needs", ask the bot for the lookup and wait until it has an outcome, put the outcome among the event's, and read again. The outcomes are kept with the event, shared by every handler that was handed it, which is what makes a value looked up once for an event and a failure final for it.

`get()` and the conversion turn a failed outcome into `Absent` and note a line for the operator log; `quick()` and `ready()` never give "needs".

A comparison of an avatar with one written by name, and a membership test on a list that holds one by name, give "needs the names" where they are undecided today for want of the name.

### The filter as a task

Each handler gets a second task beside its firing: its filter. `Handlers::fire` still reads the filter at once when no earlier event of that handler waits to be filtered and the reading needs no lookup; that is every filter of today, at the moment of today. Otherwise the event joins the handler's queue of events to be filtered, and the filter task takes them in order: read the entries, wait for a lookup, read again, and at the end hand the event to the firings that wait, or drop it. An entry is read left to right and stops as soon as its outcome is known, as `all` and `any` do today, so a lookup behind a test that no longer matters is not made.

The filter task runs whether or not a firing of the handler is under way, so a slow action does not delay the filtering, only the acting, as today.

Alternative considered: filter in the firing's task, when the event's turn comes. Lists and `$me` would be read long after the event arrived for every handler with a queue, and an event the filter turns away would wait behind a running action first.

### The bot's side: one more thing a handler can ask for

`Act::Lookup(Lookup)` joins `Act::Look`, and `View` gets `looked_up(&Lookup)`, which says the value, that there is none, or that the bot is still asking. The bot keeps the lookups under way in one table, each with its deadline of `msglog::NAME_WAIT`, and feeds them from the answers it already takes in: `names_resolved` and the recorder's cache for names, the group's profile, `experience_named`, and `ObjectOwner`. A lookup that is asked for while the same one is under way joins it. The table's earliest deadline joins `Bot::next_deadline`, and an outcome has the bot ask the handlers again, as an answered command does.

What the bot keeps for later events is what it keeps today: the recorder's cache of names with its lifetime, the groups the avatar is in, and, new, the owners and the names of groups and experiences it was told in this session. The events' builders read all of it, so a later event finds the value ready.

Alternative considered: have the scripted handlers give the lookup as a command. There is no command for "who owns this object", and a command's answer is text.

### `must()` and the lines

Where `must()` cannot give its value, a command or a pause key gives the firing up through the path that an absent value takes today, with its line. In a filter the event is dropped with a line of the same shape, the one case in which a filter writes to the operator log. A failed lookup behind `get()` writes `handler NAME: lookup of VALUE failed: REASON` once for each handler that waited for it.

## Risks / Trade-offs

- [A handler that reads a lazy field without a method now waits, up to 5 seconds, and its later events wait behind it] → That is the conversion the user decided. "Upgrading" names `.quick()` as what keeps the old reading, and the README shows both. A handler that reads no lazy field is untouched.
- [A handler for local chat that tests the display name of every speaker asks the grid for every stranger] → The message log asks for the same names already, so the lookup is shared with it; what is new is the wait. The README advises `quick()` in a filter that is read often, and the rate limit still counts only firings that run.
- [`$ev.sender.person` asks the simulator who owns an object where the event does not say] → It is ready on every `request` event, which the short form of `perms` reads, and on chat, which carries the owner. It asks for an instant message of an object that names no owner. The README says which events carry the owner. Where the request waited for the owner or a name and did not get it, that counts as a failed lookup for the event, so the rules by name decide as before, without a second wait.
- [A filter can now write a line, for `must()` and for a failed `get()`] → One line for each event and handler that waited. `quick()` writes none.
- [The filter task reads lists and `$me` later than the event arrived] → Only where it waited for a lookup first; `value-lists` and "When a handler acts" say so.
- [Three notions of "not there": absent, not ready, and, for `person`, ready with null] → `is null` and every test read the value after the conversion, so a handler sees one. `ready()` and `quick()` are for the handler that wants to tell them apart.

## Migration Plan

A handler that reads `name` or `display_name` of an avatar, the `name` of a group or an experience, the `owner` of an object or the `person` of a sender, and that relied on the value being absent while the bot did not know it, writes `.quick()` after the field. Nothing else changes for a startup script; the short forms make no lookup: what they read is ready, or a request waited for it already.
