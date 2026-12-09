# List values and find()

## Why

The lists the bot keeps, `$friends`, `$groups` and `$nearby.avatars`, are no values: a handler may ask whether an avatar is in one and whether one is empty, and nothing else. It cannot count them, and it cannot take an element out of one, since the bot answers a handler only "is this UUID in the list". `add-value-expressions` built the braces and the arguments of a method, and left out reading an argument that is a value, because no method took one. This change gives both their first use: a kept list becomes a value that can be counted and searched with `find(FIELD, VALUE)`, which is also what `$nearby.objects` and the lookups of `$grid` are planned on.

## What Changes

- **A list the bot keeps is read by the one reader of values**, as a lazy list of `Avatar`s (`$friends`, `$nearby.avatars`) or of `Group`s (`$groups`), bare or in braces. `$nearby` becomes a root with the one field `avatars`; `$nearby` alone and `$nearby.objects` stay refused. Everything written today keeps its meaning: the right of `in` and `not in`, the left of `is empty`, `quick()`, `get()`, `must()` and `ready()`. The list by itself is still no value for a command or a pause key; what is counted or found in it is.
- **`count()` follows a kept list**: `$friends.count()`, `$nearby.avatars.count()`, an `int`. The list is read as `get()` reads it first, so the count waits for a list the bot does not have yet as a membership test does; `$nearby.avatars.quick().count()` does not wait. Where the list does not come, the count is null.
- **`find(FIELD, VALUE)` after a list of records gives the first element whose field FIELD is VALUE**, and null where there is none: `${groups.find(name, "Builders")}`, `${nearby.avatars.find(name, $ev.text)}`. It has two arguments, so it is written in braces. FIELD is the name of a field of the element's type, written out. VALUE is a word written out, read as the type of that field, or a `$` value of that type. The two are compared as `==` compares them.
- **What follows `find()` and `find_quick()` is what follows an element**: `${groups.find(name, "Builders").uuid}`, `${nearby.avatars.find(name, $ev.text).display_name.get()}`. The element stands wherever a value of its type may: `im ${nearby.avatars.find(name, $ev.text)} hello`, and `${...} is not null` asks whether there is one.
- **`find()` looks up what it compares.** Where FIELD is lazy, as the `name` and the `display_name` of an avatar are, the bot first asks the grid for that field of every element it does not have it for, in one lookup for the whole list, and searches when the answers have come. That lookup is one of the handlers' lookups, with their time limit and their line in the operator log where it fails. The names of the avatar's own groups come with the list, so `$groups.find(name, ...)` asks nothing.
- **`find_quick(FIELD, VALUE)` is `find()` without that lookup.** It compares a lazy field where the bot has it, and an element whose field the bot does not have does not match; it never asks the grid for an element. On a field that is not lazy the two give the same. Both read the list itself as `get()` reads it, and after `quick()` as it is: `${nearby.avatars.quick().find_quick(name, $ev.text)}` waits for nothing.
- **The elements carry what the bot knows**: an `Avatar` of `$friends` and `$nearby.avatars` has its names ready where the bot's name cache has them, a `Group` of `$groups` its name. A lazy field of an element found is read as any lazy field is, with its lookup.
- **An argument that is a value is read at a firing**, with the lookups it needs asked for as those of any value: `find(name, $ev.sender.display_name)` waits for the display name as `get()` does. An argument whose value is null makes `find()` and `find_quick()` give null.
- **`enable` checks a `find()` and a `find_quick()`**: that it follows a list of records, that FIELD is a field of the element's type, and that VALUE fits the field's type. A list of texts or of enums, `$ev.buttons` and `$ev.permissions` among them, has no fields and takes neither; `in` and `contains` ask those.
- **`handler NAME show` writes a value with braces** where it has a call that needs them, with a written argument in double quotes where it holds a blank, a comma, a quote or a bracket.
- **A handler written in Rust is given the elements too**: beside `View::friend`, `View::member` and `View::nearby`, which answer about one UUID, the lists themselves, each `None` exactly where the count is.

Left to the design: the order of a kept list, which decides the "first" of several matches (the friends are kept without an order today); what `find()` gives where some of the names did not come within the time limit, null or what the names that came give; whether a list of many friends is asked for in parts; and whether the bot hands a handler the elements with the event or when the value is read.

Not in this change: `find()` after a variable that is a list or a set, whose elements are kept as they were written, a name or a UUID, and are no records; `filter()` and an element by its place (`[0]`); a `find()` that turns the event away as `must()` does; a kept list as an argument of a command or as a value written into a variable; `$nearby.objects`, `$grid` and a cast that needs a lookup, which later changes build on this one; `state`, `online` and a distance of an avatar nearby; the friends that are online as a list.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `event-handlers`: a kept list as a value and `$nearby` as a root; `count()` after a kept list; `find(FIELD, VALUE)` and `find_quick(FIELD, VALUE)`, what they may follow, what may follow them, how their arguments are read and what `enable` refuses; an argument that is a value and its lookups; how `show` writes a value that needs braces.
- `value-lists`: what the elements of the lists the bot keeps carry, and their order; the lookup of the names of every element of a list.
- `bot-handlers`: the elements of the kept lists, and the lookup of their names, for a handler written in Rust.

## Impact

- `crates/russel-handlers/src/scripted.rs`: `Listed::split` and `Listed::read_bare`, which read a kept list apart from a value today, go into the one reader; `Word` gets the root of a kept list, with what is read of it: the list, `ready()`, a count or a search; `METHOD_TABLE` gets the rows of `find` and `find_quick`, the first with an argument that may be a value; `firing_needs` and `Word::value_in` read the arguments of a call; `Display` of a `Word` writes braces.
- `crates/russel-core/src/events.rs`: `Lookup` gets the names of the elements of `$friends` and of `$nearby.avatars`; the type of a field of an element and the comparison of a search are asked of it (`Type::fields`, `events::read`, `events::equal`). A search is no `events::Step`: its value is a `Word`, which the core does not know.
- `crates/russel-core/src/handler.rs` and `bot.rs`: `View` gives the elements of the three lists, with the names the recorder (`msglog`) and `commands::names_of` know; `Bot::look_up` asks for the names of a whole list through `Recorder::want`, which already sends the names it wants to the grid together, and answers when the last has come; the stand-in grid of the tests gives the elements and the names too.
- `crates/russel-core/src/msglog.rs`: the recorder keeps a name for an hour and asks for at most 1000 at once (`CACHE_LIFETIME`, `MAX_PENDING`), which the design has to square with a long list of friends.
- `crates/russel-protocol/src/friends.rs`: an order for the friends, if the design takes one from there.
- Nothing new in the protocol: the names are asked for as the message log asks for them. No new dependency. The control protocol's forms do not change.
- `README.md` ("Lists the bot keeps", "Counters and counts", "Values"), `russelbot.example.toml`, `docs/objects.md` ("Lists the bot keeps", "`$nearby`", "Open questions"), `docs/events.md`, `docs/test-rig.md`.
