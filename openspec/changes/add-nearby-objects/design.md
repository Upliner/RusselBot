# Design

## Context

See `proposal.md` for why. What the code has now:

- **The session knows the objects the simulator has described.** `Session::sightings` in `russel-protocol` gives every prim whose place is known as a `surroundings::Sighting`: its UUID, its local id, its distance and position, whether an avatar wears it, whether it is a child prim, what it is a part of, and its `Properties` (name, description, owner) once the simulator has given them. `Session::thing(uuid)` gives the `Placement` of one object (`Hud`, `Worn`, `WornBy`, `InWorld`, `Unknown`) and its distance. `Session::scan` starts the object scan of the region, `Session::reach(distance)` starts it and raises its distance, `Session::settled_at` says when the surroundings count as all described (nothing new for `SCAN_QUIET`, 3 seconds, counted from the start and from the last raise), and `Session::ask_properties` asks for the properties of prims.
- **The `scan` command is a task that looks every 250 ms.** `Commands::start_object_scan` cuts the distance to RLV's vision limit and calls `reach`; `Commands::look_objects` takes the sightings the `Query` reaches, asks for the properties of those without, counts the owners without a name, and answers when the surroundings have settled and nothing is wanting, or at its deadline, `SCAN_LIMIT`, 30 seconds, with a line in the operator log. `scan::Query::reachable` says what a scan lists: without a switch the root prims in the world.
- **A `touch` of an object the bot does not know starts the scan and waits** for the object to be described (`Session::look`, with `sought`).
- **A list the bot keeps is a `Listed` of `scripted.rs`**: `Friends`, `Groups` or `Nearby`, read at the root of a `Word` as a `ListRoot` with its method and what is read of it (`Of`). The elements, the count and the membership come from the `View` when the value is read (`View::nearby_avatars`, `nearby_count`, `nearby`), `None` where the bot does not know the list. Behind each is a `Lookup` (`Friends`, `Groups`, `Nearby`), answered with `Found::Listed`, which carries no elements. `Bot::look_up` forgets a `Nearby` found lately where the list is no longer known, so that what was found holds for one region.
- **Every lookup has one time limit.** `lookups::Table::ask` notes `now + NAME_WAIT`, 5 seconds, and `Table::due` fails what is past it. `Lookup` is `Copy`, `Eq` and `Hash`.
- **An `Object` value is made in one place**, `Value::object(uuid, name, owner, claimed_owner)` in `events.rs`, from an `events::Object`; its `owner` is a lazy field behind `Lookup::Owner(uuid)`. An enum is a `Type` of its own with its words, as `Type::Sitting`, and its value a `Value::Enum`.
- **A method with an argument is a row of `METHOD_TABLE`** with a `Kind` for each argument; a call with arguments is written in braces. `$nearby.objects` is refused by `Listed::split` with the error that names `$nearby.avatars`, and a test pins that.

Decided with the user earlier: the collection is one, under `$nearby`, with `Object.placement` telling a HUD from what is worn and from the world; `scan()` gives a `lazy<list<Object>>`; a call with arguments is written in braces; `find()` looks up what it needs first and `find_quick()` does not.

Proposed earlier and not objected to, taken here: the list holds the root prims in the world and the bot's own attachments, and nothing another avatar wears; a scan has 30 seconds where every other lookup has 5; what a lookup of objects found does not outlast the stay in the region.

## Goals / Non-Goals

**Goals:**

- `$nearby.objects` read as the three lists are, with the object scan behind it, so that `touch ${nearby.objects.find(name, "Radio box")}` works.
- `scan(DISTANCE)` for a list further or nearer than the region's object scan.
- `placement` and `distance` on every `Object`, those of an event among them.
- The `scan` command, `touch` and the three lists unchanged.

**Non-Goals:**

- `by_name()`, `by_uuid()` and `lookup()` after `$nearby.objects`, and `into<Object>()`: the next change. They are a search of this list with a failure of its own, as the directory lookups are of the grid's.
- What other avatars wear and child prims as elements: asking for the properties of everything everyone wears is traffic no handler asked for.
- The description, the flags, the position and the wearer of an object as fields; a search by a part of a name, by owner or by distance.
- A quiet read of what the bot has of an event's object: `quick()` gives null there until the event has looked it up.

## Decisions

### `$nearby.objects` is the fourth `Listed`, and `scan()` a part of its root

`Listed` gets `Objects`, and `ListRoot` the reach of a `scan()`: none, the region's distance, or an `Arg`, a word written out or a `$` value. `Listed::split` takes `objects` beside `avatars` after `$nearby` and names both in its errors. `scan` is a row of `METHOD_TABLE` with a new `Kind`, a distance, which takes one argument or none; the reader takes it only directly after `$nearby.objects` and before a method of the list. What follows is what follows the list: `Of::List`, `Ready`, `Count` and `Find`.

A distance written out is read when the command is run, by the rule `scan::Command::parse` has for `<distance>`, kept to whole numbers; a `$` value is typed an `int` by `enable` and read when the value is read, before the list. Where it is null the list is unknown and nothing is asked; where it is no distance the lookup is made with the reach that stands for none and fails at once.

A search of the objects takes `uuid`, `name` and `placement`; the reader refuses `owner`, `distance` and `claimed_owner` where it reads the field of a search of this list. A `name` is compared as text, as it is, which is what `find()` does for the name of a group.

Alternative not taken: **`scan()` as a step of a path that gives a list value.** A list is no value yet (`add-list-values-and-find` kept the lists at the root), and a step cannot ask the `View`.

### Two lookups, both `Copy`

- `Lookup::Objects(Reach)`: the list within a reach. `Reach` is a `u16`: `0` for the distance of the object scan in the region, 1 to 1024 for metres, and one value that stands for a distance that is none. It is a list lookup (`is_list`), answered with `Found::Listed`.
- `Lookup::Object(Uuid)`: what the simulator has described of one object, answered with `Found::Described`, a placement and a distance. `Pick::Placement` and `Pick::Distance` say which part a lazy field is.

`Value::object` gives every object with a UUID the two lazy fields behind `Lookup::Object`, as it gives `owner` behind `Lookup::Owner`. `events::Object` gets what is described of it, which only the `View` fills for an element of the list; the fields are ready there.

`Type::Placement` is an enum with the four words. `Placement::Unknown` of the session is no word: an object that is not described has no placement, and the lookup has failed.

Why lazy fields, where `docs/objects.md` had them as plain fields "there once the simulator has described the object": without a scan in the region the simulator has described nothing, so a plain field would be absent for every object of an event until the operator ran `scan` or configured `scan_distance`. Lazy, a read starts the scan as a `touch` does, and `quick()` says so where that is not wanted.

Alternative not taken: **fill the two fields when the event is made.** It would make `quick()` useful on the object of an event, and it needs what the session knows at every place an `events::Object` is made. Left for a later change (see "Open Questions").

### A lookup has the time limit of its kind

`Lookup::limit()` gives `SCAN_LIMIT`, 30 seconds, for `Objects` and `NAME_WAIT` for every other; `lookups::Table::ask` notes `now + lookup.limit()`. `too_late` takes the limit it names. At its limit a lookup of the list is answered and not failed, by the bot, before `Table::due` comes to it (see the next decision).

Alternative not taken: **the 5 seconds for the list too.** A first scan in a region is not settled before 3 seconds have passed without anything new, and a region with many objects takes longer; the list would fail in exactly the regions it is wanted in.

### The bot answers a list as a scan is answered

`Commands::look_objects` is split: the part that takes the sightings a `Query` reaches within a distance, asks for the properties of those without and says what is still wanting is a function of its own, and the command keeps the owners' names, the listing and its log line. The lookup uses that function with a `Query` that reaches what the list holds: the root prims in the world within the reach, and the root prims of what the bot's own avatar wears.

For `Lookup::Objects(reach)`, `Bot::look_up`:

- fails it at once without a session, while the avatar is in no region, and for the reach that is none;
- cuts the reach to RLV's vision limit, as `start_object_scan` does, and calls `Grid::reach`, which starts the scan and raises its distance;
- looks at once, and then where the scans of the commands are looked at (`SCAN_POLL`): answered with `Found::Listed` when the surroundings have settled and no object of the list wants properties, and at the lookup's limit, then with a line in the operator log that says how many objects have no properties.

When a lookup of the list is answered, the bot notes that the list was looked up in this stay; `View` gives the list where that holds. The note, the lookups of objects that were answered and the reach are forgotten when the avatar leaves the region or the session ends (`Table::forget_lists`, and a like call for `Lookup::Object`), and those under way fail with the reason that the avatar left the region.

For `Lookup::Object(uuid)`: answered at once from `Grid::thing` where the object is described and within the vision limit; otherwise `Grid::scan` starts the scan, and each look answers it once described, and fails it once `settled_at` has passed, with the reason that the simulator has described no such object within the scan's distance. `Table::due` fails it after 5 seconds otherwise. No properties are asked: the name of an event's object is the event's.

Why the note, and not "the scan has settled": with `scan_distance` configured the scan runs from the arrival and settles without a handler, with no object named, since properties are asked for a `scan` and a lookup only. A list that were ready then would give objects without names to `find_quick(name, ...)`. Ready after a lookup, `quick()` is what the user asked for: the result of the scan before, with what the simulator has described since.

### The `View` gives the list within a reach

`View` gets three questions, answered by `Bot` and by every other `View` under `crates/`: the objects nearby within a reach, nearest first and by UUID where equal, each an `events::Object` with its name, its owner and what is described of it; how many; and whether an object of a UUID is among them. Each is `None` where the list is not known. The owner of an element is left out where the restrictions hide it from the object scan (`limits.hides`), the bot's own avatar and a group never.

The order is that of `scan::listing_with`. The other lists stay in the order of their UUIDs.

### Once for an event, and one stay in a region

An outcome is kept with the event (`Values::keep`), so a filter and an action read one list lookup. `Found::Listed` carries no elements, so what is read after a `sleep` is the list as it is then. After a teleport in the action the `View` gives no list until it is looked up in the new region, and the kept outcome would say that it is there. So where the `View` gives none for the objects and the event keeps their lookup as found, the root drops what the event keeps and asks again (`Read::Needs`), once for a read; a second none reads as a list the bot does not know. The other three lists read as unknown there, as today.

### `show`

`Display` writes a `scan()` with a distance in braces, the distance without quotes, and one without a distance as it was written; the rest as for any list.

## Risks / Trade-offs

- **A filter that reads the list holds its handler for up to 30 seconds in a busy region, and at least 3 on the first read** → Said in the README, with `quick()` and `find_quick()` beside it, and `scan_distance` for a bot that should have the scan running from the arrival.
- **A handler now starts the object scan of a region by reading a field**, where only `touch`, `scan` and RLV did → The traffic is that of a `scan` without arguments; a handler that reads with `quick()` only starts nothing, and `avatar-commands`, "Object scan", says so.
- **`placement` and `distance` of an event's object are null with `quick()`** until the event has looked them up → Documented; see "Open Questions".
- **An object that is not around fails its lookup with a line in the log for each event** → A handler for messages of objects from anywhere tests something else first, or reads with `quick()` after `$nearby.objects` has put the scan in place. The line is that of every failed lookup.
- **In a region that never settles a lookup of one object fails after 5 seconds though the object may come** → The limit of every lookup; the next event asks again.
- **A name comes from the properties the simulator gave once in the stay** (`area-scan`, "Properties are kept for the stay"): an object renamed since is found by its old name → As `scan` has it.
- **`Reach` as a `u16` leaves out fractions of a metre**, which `scan 12.5` takes → Whole metres are enough for a list; the command is unchanged.

## Migration Plan

None. `$nearby.objects` was refused until now, and `placement` and `distance` were no fields of an `Object`; every handler that is written reads as before.

## Open Questions

- Whether the two fields should be filled as an event is made, where the simulator has described the object by then, so that `quick()` is of use on the object of an event. It asks for what the session knows where events are made.
- Whether what other avatars wear should be a list of its own (`$nearby.attachments`) or a switch of `scan()`.
