## Why

A handler can search the objects around the avatar with `${nearby.objects.find(name, "Radio box")}`, which waits until the bot has the whole list, compares the name letter for letter and gives null where nothing matches. It cannot do the two things the grid's collections do for avatars and groups: take an object as soon as the bot has it, and turn a name or a UUID somebody wrote or a variable holds into an `Object`. A UUID kept in a parameter cannot be touched at all, since `touch` takes an `Object` and only a UUID written out reads as one.

This is the last change of the sequence that began with `add-value-expressions`.

## What Changes

- **`$nearby.objects` gets the three lookups of a collection**, written in braces as those of `$grid.avatars` and `$grid.groups` are: `${nearby.objects.by_name(NAME)}`, `${nearby.objects.by_uuid(UUID)}` and `${nearby.objects.lookup(TEXT)}`, each a `lazy<Object>`. `lookup()` looks up by a UUID where TEXT reads as one and by a name otherwise. The argument is a word written out or a `$` value, typed as for the grid's lookups.
- **By a name** the lookup gives the nearest object of `$nearby.objects` whose whole name it is, whatever the case of its letters and the blanks around it. It is answered at once where the bot has such an object, described and named. Otherwise the bot does what a lookup of the list does, starts the object scan and asks for the names it lacks, and answers as soon as one of that name is named. It has failed when the list is complete without one, and after the 30 seconds of the list.
- **By a UUID** the lookup gives the object of that UUID that the simulator has described within the distance, whatever it is: a child prim and what another avatar wears too, as a `touch` with the UUID written out reaches them. The bot asks for the properties of that one object, so that it has its name and its owner. It has failed when the surroundings have settled without the object.
- **`scan(DISTANCE)` may stand before a lookup**: `${nearby.objects.scan(96).by_name("Radio box")}` looks within 96 metres, raising the object scan's distance as the list within a distance does.
- **`quick()`, `get()`, `must()` and `ready()` follow a lookup**, as they follow one of the grid: `quick()` gives the object where the bot has it, described and with its properties, and asks nothing; without a method the lookup is read as `get()` reads it.
- **`into<Object>()`** after a value that is a `string` or a `uuid` is `lookup()` of `$nearby.objects` for that value, written without braces: `touch $params.box.into<Object>()`, `sit $ev.text.into<Object>()`.
- **The object found** has its `uuid`, its `name`, its `owner`, and its `placement` and `distance` ready. It stands wherever an `Object` does: in `touch`, `sit` and `pay`, in a test, a pause key and a variable.
- **A lookup that finds nothing has failed**, as a lookup of the grid has: null and a line in the operator log with `get()`, the event turned away with `must()`. `find()` stays the search that gives null quietly.
- **RLV**: a lookup reaches no further than the avatar sees, and the `owner` of the object found is absent where the `scan` listing hides it.
- A handler written in Rust can have the bot make the two lookups.

Not in this change: a part of a name or a pattern as the name; the objects other avatars wear and child prims found by a name; a lookup among the objects of another region; `into<Experience>()`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `event-handlers`: the three lookups after `$nearby.objects`, with a `scan()` or without; how they are read; `into<Object>()`; where the lookups and the cast may stand and how `show` gives them.
- `bot-events`: the lookup of an object nearby by a name and by a UUID, what it finds and when it has failed.
- `bot-handlers`: a handler written in Rust has the bot look an object nearby up.
- `avatar-commands`: a lookup of an object nearby starts the object scan.
- `area-scan`: what properties a lookup of an object nearby asks for.
- `rlv-restrictions`: the lookups are held to the vision limit and to the hidden owners.

## Impact

- `russel-core`: `events.rs` (a name of an object held inline, two values of `Lookup` with their time limit, a `Found` that says the bot has the object), `bot.rs` (the two lookups asked, looked at with the lists and the objects under way, failed and forgotten with the stay), `handler.rs` (`View` gives the object of a name and of a UUID as far as the bot has it).
- `russel-handlers`: `scripted.rs` (the root of a lookup takes the objects nearby as a third collection, with the `scan()` before it; `into<Object>()`; the typing, the reading and `Display`), and every other `View` under `crates/`.
- Nothing new in `russel-protocol`: the sightings, the properties and the scan are there.
- README, `russelbot.example.toml`, `docs/objects.md`, `docs/events.md`, `docs/test-rig.md`.
- No handler that is written reads otherwise: the lookups after `$nearby.objects` and `into<Object>()` were refused until now.
