# The objects nearby

## Why

A handler has an `Object` only where an event carries one: the sender of a message, the object of a dialog, the seat. It cannot name an object by what the bot sees around the avatar, so `touch` and `sit` in an action take a UUID written out or the object of the event, and it cannot ask where an object is: whether the sender of a message is a HUD, something worn or an object in the world, and how far away. The bot has all of it for the operator: `scan` lists the objects around the avatar with their names, owners and distances, and the session knows the placement of every object the simulator has described. This change gives the language the fourth list the bot keeps, `$nearby.objects`, with the scan behind it, and `placement` and `distance` on every `Object`.

It is the first of two changes for objects. The lookups of one object, `by_name()`, `by_uuid()` and `lookup()` after `$nearby.objects`, and `into<Object>()`, follow in a change of their own, built on this one as `$grid.avatars` was built on the lists.

## What Changes

- **`$nearby.objects` is a list the bot keeps**, of the type `Object`: the root prims of the objects in the world that the simulator has described within the object scan's distance, and what the bot's own avatar wears, its HUDs among them. It holds no child prim, nothing another avatar wears, no avatar and no plant: what `scan` lists without a switch, and the bot's own attachments.
- **It is read as the other three lists are**: on the right of `in` and `not in`, on the left of `is empty`, with `quick()`, `get()`, `must()` and `ready()`, and with `count()`, `find()` and `find_quick()`, which give values: `touch ${nearby.objects.find(name, "Radio box")}`.
- **Behind it is the object scan.** `get()`, and the list read without a method, starts the scan of the region where none has started, asks the simulator for the names and owners of the objects of the list it lacks, and waits as a `scan` command without arguments waits: until the simulator has described nothing new for 3 seconds and all are named, and for 30 seconds at most, taking then what the bot knows. `quick()` reads the list as the bot has it, where it has looked it up since the avatar entered the region, and asks nothing.
- **`scan(DISTANCE)` after it gives the list within a distance**: `${nearby.objects.scan(64).find(name, "Radio box")}`. DISTANCE is a whole number of metres from 1 to 1024, one of `shout`, `chat` and `whisper`, or a `$` value that is an `int`; without it the distance is that of the object scan in the region. A distance beyond that raises it for the stay in the region, as `scan 64` does; a shorter one shortens the list. The four methods, `count()` and the searches follow it as they follow the list.
- **The elements are read nearest first**, by UUID where two are equally far, as `scan` lists them, so that a search gives the nearest object of a name. The other three lists stay in the order of their UUIDs.
- **An element is an `Object`** with its `uuid`, its `name`, its `owner` as the simulator gave it, and its `placement` and `distance`. A search takes the fields `uuid`, `name` and `placement`.
- **Every `Object` gets `placement` and `distance`**: `placement` is one of `hud`, `worn`, `worn_by` and `in_world`, a new enum `Placement`; `distance` is a `float`, the metres from the avatar as `scan` measures them. Both are lazy. They are ready on an element of `$nearby.objects`. On the object of an event they are looked up by the object's UUID: answered at once where the simulator has described the object, and otherwise the scan of the region is started, as for a `touch` of an object the bot does not know, and the lookup is answered when the object is described, and has failed when the surroundings have settled without it or 5 seconds have passed.
- **What a lookup of objects found holds for one stay in a region**, as that of the avatars nearby: after an arrival the list is looked up anew, and a lookup under way fails when the avatar leaves.
- **RLV holds them as it holds `scan`**: a limit on how far the avatar sees shortens the list and the distance of `scan()`, an object beyond it is not described to a handler, and the `owner` of an element is absent where the listing of `scan` hides it.
- **`handler NAME show` writes a `scan()` with a distance in braces**, and the list as it was written.
- **A handler written in Rust can have the bot make both lookups**, and reads the list from the bot as it reads the avatars nearby.

Left to the design: what "the bot has looked the list up" is kept as; how a lookup gets a time limit of its own where every lookup has 5 seconds; how `placement` and `distance` reach the elements and the object of an event.

Not in this change: `by_name()`, `by_uuid()` and `lookup()` after `$nearby.objects`, and `into<Object>()`, which are the next change; what other avatars wear, and child prims, as elements; the avatar that wears a `worn_by` object; a search by `distance`, by `owner` or by a part of a name; the description, the flags and the position of an object as fields; `$nearby.avatars` with a distance; a list as an argument of a command or written into a variable.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `value-lists`: `$nearby.objects` as the fourth list the bot keeps: what it holds, when it is known, the lookup behind it and the one with a distance, its elements and their order.
- `event-handlers`: writing `$nearby.objects` and `scan()`; what a search of it takes; `placement` and `distance` after an `Object`; how `show` writes them.
- `bot-events`: `placement` and `distance` among the fields of an `Object`, the enum `Placement`, and the lookup of an object by its UUID behind them.
- `bot-handlers`: the two lookups for a handler written in Rust, and the list as the bot gives it.
- `avatar-commands`: a lookup of objects a handler makes among what starts the object scan of a region.
- `area-scan`: a lookup of the objects nearby among what the bot asks the simulator for properties for.
- `rlv-restrictions`: the objects nearby held to the vision limit and to the hiding of owners.

## Impact

- `crates/russel-core/src/events.rs`: `Type::Placement`; `Object` gets the two fields, and `events::Object` what the simulator has described of it; `Lookup` gets the objects within a distance and an object by its UUID, `Found` what the simulator described, `Pick` the two fields.
- `crates/russel-core/src/lookups.rs` and `bot.rs`: a time limit for each lookup, 30 seconds for the list and 5 for the rest; `Bot::look_up` starts the scan, asks for properties and answers the list as `Commands::look_objects` decides that a scan is complete; what was found is forgotten when the avatar leaves the region.
- `crates/russel-core/src/commands.rs` and `scan.rs`: the part of `look_objects` that says what a scan reaches, what it lacks and whether it is complete, shared with the lookup. `scan` itself does not change.
- `crates/russel-core/src/handler.rs`: `View` gives the objects nearby within a distance, their count and whether an object is among them.
- `crates/russel-handlers/src/scripted.rs`: `Listed` gets the objects; `ListRoot` the distance of a `scan()`; `METHOD_TABLE` gets `scan`; `$nearby.objects` is no longer refused.
- Nothing new in the protocol: `Session::reach`, `sightings`, `settled_at`, `ask_properties` and `thing` are there. No new dependency. The control protocol's forms do not change.
- `README.md` ("Lists the bot keeps", "Lazy fields", the types), `russelbot.example.toml`, `docs/objects.md`, `docs/events.md`, `docs/test-rig.md`.
