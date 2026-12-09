# Design

## Context

See `proposal.md` for why. What the code has now:

- **A lookup of a collection is a `GridRoot`** of `scripted.rs`, at the root of a `Word::Grid`: the `Collection` (`Avatars` or `Groups`), the `GridLookup` (`ByName`, `ByUuid`, `Either`), its `Arg`, the method it is read with, the steps after it, and whether it was written as a cast. `GridRoot::read` takes a value that starts with `$grid`. `quick()` asks the `View` (`avatar_named`, `avatar_of`, `group_named`, `group_of`); `get()` gives `Read::Needs` with `Lookup::Avatar`, `Lookup::GroupNamed`, `Lookup::Names` or `Lookup::Group`, and reads the value out of the `Found` the bot answered with. `into<Avatar>()` and `into<Group>()` after a value make the same root.
- **`$nearby.objects` is a `Listed::Objects(Scan)`**, read at the root of a `Word::Kept` as a `ListRoot`. `Scan` is the distance of a `scan()` after it: `Region`, `Bare`, `Written`, `Value` (a `$` value, an `int`) or `Reached`. What follows a list is `Of::List`, `Ready`, `Count` and `Find`; a lookup after it is refused.
- **The bot answers the list from its `ObjectsHere`**: `ask_objects` starts the scan, raises its distance within RLV's vision limit (`reach_for_list`) and notes the list as under way; `ask_object` does it for `Lookup::Object(uuid)`, the placement and the distance of an event's object. `settle_objects` looks at both where the scans of the commands are looked at (`look_at_objects`, every `SCAN_POLL`): a list is answered with `Found::Listed` once the surroundings have settled and nothing of it lacks properties, or at its limit; an object once described, and it fails once settled without it. `objects_gone` fails and forgets all of it when the avatar leaves the region. `Lookup::limit()` gives 30 seconds for `Objects` and 5 for the rest; `Lookup::is_of_objects()` says what `objects_gone` reaches.
- **`View` gives the list** within a `Reach`: `nearby_objects`, `nearby_object_count` and `near_object`, `None` until a lookup of the list was answered in this stay. Each element is an `events::Object` with its `described`, so that `placement` and `distance` are ready on it. An owner RLV hides is left out.
- **A name is held inline in a `Lookup`**, so that it stays `Copy`: `AvatarName` and `GroupName` wrap an `Inline` of up to 63 bytes. The name of an object is at most 63 bytes.
- **`touch` and `sit` take an `Object`**: a UUID written out, or a `$` value typed `Object`. A `uuid` is none, so the UUID of a parameter cannot be touched.

Decided with the user at the start of the sequence: the lookups are `by_name()`, `by_uuid()` and `lookup()`; they first take what the bot has and scan where that is needed; they give a `lazy<T>`; a call with arguments is written in braces; `into<T>()` is the lookup written as a cast.

## Goals / Non-Goals

**Goals:**

- The three lookups after `$nearby.objects`, read and written as those of the grid.
- An answer as soon as the bot has the object, without waiting for the whole list.
- A UUID of a variable or of a message that can be touched and sat on: `into<Object>()`.
- `find()`, the list and the lookups of the grid unchanged.

**Non-Goals:**

- A part of a name, a pattern, or a search by owner.
- What other avatars wear and child prims found by a name: the bot asks for the properties of the list's objects only.
- `into<Experience>()`, and a lookup of `$nearby.avatars`.

## Decisions

### By a name among the list, by a UUID among everything described

A name is looked for among the objects of `$nearby.objects`: the bot has names for those only, since it asks for the properties of the list and of nothing else. A UUID names one prim, so the bot can ask for that prim's properties alone, and it takes whatever the simulator has described under that UUID: a child prim and what another avatar wears too. That is what `touch` with the UUID written out reaches, and a button of a linkset is what a kept UUID most often is.

The price is that `${nearby.objects.by_uuid(X)}` may give an object that `in $nearby.objects` does not hold. A scenario of `event-handlers` says so.

Alternative not taken: **by a UUID among the list only.** It is the tidier rule, and it would leave `touch $params.button.into<Object>()` failing for the commonest case.

### A name is compared whole, whatever its case

`ObjectName` is a third inline name: the text without the blanks around it and in lower case, none where it is empty or longer than 63 bytes. This is the rule of `by_name()` of a group, and the one a name typed into a message needs. `find(name, ...)` stays the comparison letter for letter. Of several objects of one name the nearest is taken, then the lowest UUID, as the list is ordered; unlike a group's name, an object's is often shared, and failing there would make the lookup useless for a row of chairs.

### Answered as soon as the bot has the object

A lookup is looked at where the lists are: at once, and then every `SCAN_POLL`. Each look takes the object from what the bot has, and answers where it is there. Where it is not, a lookup by a name fails once its list is complete, by the test `settle_objects` has for a list, and one by a UUID once the surroundings have settled.

Why not wait for the whole list, as `find()` does: in a region that takes the simulator long to finish the list is answered after up to 30 seconds, while the one object wanted is usually named within the first. The price is that of two objects of one name the lookup may give the further one where its properties came first; `find()` waits and gives the nearest. A scenario of `bot-events` says so, and the README puts the two side by side.

Both lookups have the 30 seconds of the list (`Lookup::limit()`), since both may wait for a scan that has just started.

A lookup that runs to its end does not make the list ready: only a lookup of the list does, as `value-lists` says.

### Two lookups, answered without a value

- `Lookup::ObjectNamed(ObjectName, Reach)` and `Lookup::ObjectOf(Uuid, Reach)`, both `Copy`, both of objects (`is_of_objects`), neither a list.
- Both are answered with a `Found` that carries no object and says that the bot has it, as `Found::Listed` says of a list. The reader then takes the object from the `View`, as `quick()` does.

`View` gets two questions: the object of a name within a reach, and the object of a UUID within a reach, each as far as the bot has it: described, within the reach and RLV's vision limit, and with its properties. Each gives an `events::Object` with its `described`, its owner left out where the restrictions hide it. They do not ask whether the list was looked up in this stay: an object without properties is not given, so nothing nameless can be found.

Why no object in the `Found`: an answer the table keeps would be given to the next event though the object has moved or is gone. Read from the `View`, the distance is that of the moment, and what is gone is not there. `Lookup::Object(uuid)` keeps its `Found::Described`, for the placement and the distance of an event's object.

Where the `View` gives no object and the event keeps the lookup as found, the root drops what the event keeps and asks once more, as the list does after a teleport; a second none reads as a failed lookup.

Alternative not taken: **`Lookup::Object(uuid)` for `by_uuid()`.** It asks no properties, has no reach and fails after 5 seconds, and an event's object needs it that way.

### The bot's part

`Bot::look_up` for the two: fails at once for a name that is none and for a reach that is none; otherwise as `ask_objects`, through `reach_for_list`, and notes the lookup under way in `ObjectsHere` with its reach in metres. `look_at_objects` gets them beside the lists and the objects sought:

- by a name: asks for the properties the list within the reach lacks, as for a list, and says whether an object of the name is named and whether the list is complete;
- by a UUID: where the prim is described, within the reach and the vision limit, asks for its properties where it has none, and says whether they are there; it says too whether the surroundings have settled.

`settle_objects` answers, fails with the reason that names the name or the UUID and the metres, or keeps them. `objects_gone` reaches them through `is_of_objects`.

### The reader

`Collection` gets the objects nearby, and a `GridRoot` of that collection the `Scan` before the lookup. `ListRoot`'s reader hands a value over to it where `by_name(`, `by_uuid(` or `lookup(` follows `$nearby.objects` or its `scan()`; after anything else of the list a lookup is refused. `into<Object>()` after a value makes the same root with `Scan::Region`, as the other two casts do.

Reading it: the distance first, as the list reads it; then the argument; then the `View`; then `Read::Needs` with one of the two lookups, the kind chosen by `GridLookup` and, for `lookup()`, by whether the text reads as a UUID. Typing, the methods and what follows are those of a `GridRoot`, with `lazy<Object>`.

`Display` writes `$nearby.objects`, the `scan()` as the list writes it, and the lookup as that of the grid.

The errors that name where a lookup may follow name `$nearby.objects` beside the two collections of the grid.

## Risks / Trade-offs

- **Two objects of one name, and the further named first** → Said in the spec and the README; `find()` is the search that waits for the nearest.
- **A lookup by a UUID gives what the list does not hold** → Said in a scenario; the `placement` of what it gives tells a HUD and what another wears from the world.
- **A name that is not there holds the handler for up to 30 seconds in a busy region** → As a read of the list does; `quick()` beside it in the README.
- **A lookup that fails writes a line in the operator log for each event** → As every failed lookup; a handler that expects to find nothing reads with `find()` or with `quick()`.
- **Read from the `View` after the answer, the object may be another of the same name than the one that answered the lookup** → It is the nearest then, which is what the lookup stands for.
- **A scenario of `event-handlers`, "A cast that needs a lookup", pinned `into<Object>()` as refused** → It is reworded to `into<Experience>()`, which stays refused.

## Migration Plan

None. The lookups after `$nearby.objects` and `into<Object>()` were refused until now.

## Open Questions

- Whether a lookup by a name should also reach what other avatars wear, once there is a way to ask for their properties without asking for everybody's.
