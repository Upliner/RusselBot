# The avatar directory

## Why

A handler has an `Avatar` only where an event carries one or a list the bot keeps holds one. It cannot turn a name someone wrote, or a UUID kept in a variable, into the avatar: `im $ev.text hello` is refused by `enable`, since a text is no avatar, and `into<Avatar>()` is refused as a cast that needs a lookup. A command the operator gives finds an avatar by its name already (`im "Jane Doe" hello`), through the grid's search for avatars, so the bot has the lookup and the language has no way to ask for it. This change gives it one, as the first collection of `$grid`, and with it the first cast that waits.

## What Changes

- **`$grid` is a root, and `$grid.avatars` its one field**: the avatars of the grid, which the bot can look up and cannot list. It is no list and no value: `in`, `is empty`, `count()` and `find()` do not take it, and `$grid` alone, `$grid.avatars` alone and any other field are refused when they are written.
- **Three lookups stand after it**, each written in braces and each a `lazy<Avatar>`:
  - `${grid.avatars.by_name(NAME)}`: the avatar of that name, as a command reads a name: `First Last`, `first.last` or one word, whatever the case of its letters;
  - `${grid.avatars.by_uuid(UUID)}`: the avatar of that UUID, with its names;
  - `${grid.avatars.lookup(TEXT)}`: by UUID where the text reads as one, and by name otherwise.
- **The argument is a word written out or a `$` value**: a `string` for `by_name()`, a `uuid` for `by_uuid()`, either for `lookup()`. It is read first, a lazy one as `get()` reads it, and where it is null the lookup gives null and asks nothing. `enable` refuses an argument of another type.
- **The lookup is read as a lazy field is**: `quick()` gives the avatar where the bot has it without asking, and null otherwise; `get()` asks first; `must()` does too and turns the event away where the avatar does not come; `ready()` is a `bool`. Written without a method it is read with `get()`. What follows is what follows an `Avatar`: `${grid.avatars.by_name($ev.text).uuid}`.
- **What the bot knows is searched first.** A name is found without the grid where the bot resolved it for a command before, and where the bot has the names of an avatar of that name; a UUID where the bot has its names. Otherwise the bot asks the grid: the search for avatars for a name, which a command uses, and the names of the UUID.
- **An avatar that is not found is a lookup that failed**, as for every lazy value: the grid knows nobody of that name or no avatar of that UUID, or does not answer within the 5 seconds of every lookup, or there is no session. The value is then null, with the line of a failed lookup in the operator log; with `must()` the event is turned away. A text that is no name at all fails at once and asks nothing.
- **`into<Avatar>()` after a `string` or a `uuid` is the same lookup**, written without braces: `$ev.text.into<Avatar>()` stands for `${grid.avatars.lookup($ev.text)}`. It gives the `lazy<Avatar>`, so the four methods follow it: `im $ev.text.into<Avatar>().must() hello`. It is the first cast that waits; `enable` no longer refuses it.
- **The avatar found stands wherever an `Avatar` may**: as an argument of a command, in a test, in a pause key, on the left of `in`, and written into a variable, where it is kept by its UUID. Its `name` is ready; its `display_name` is ready where the lookup gave it and is looked up as that of any avatar otherwise.
- **A lookup is made once for an event**, as every lookup is, and one search serves every handler and command that waits for the same name at one time.
- **`handler NAME show` writes a lookup in braces**, with its argument as that of a `find()` is written, and `into<Avatar>()` as it was written.
- **A handler written in Rust can have the bot look an avatar up by name too**, and is told the avatar or that there is none; by UUID it has the names of an avatar looked up, as today.

Left to the design: how a lookup that carries a text is held where every lookup so far is a small value that is copied; and whether the bot remembers that nobody has a name.

Not in this change: `$grid.groups`, which needs a search the protocol does not have yet; `into<Group>()` and `into<Object>()`; a search that gives every avatar whose name starts with a text; a search by display name; a longer or a configured time limit for a lookup; `into()` with its type left out; `$nearby.objects`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `event-handlers`: `$grid` as a root and `$grid.avatars`; `by_name()`, `by_uuid()` and `lookup()`, their arguments, the methods after them and what `enable` refuses; `into<Avatar>()` among the casts, and what may follow it; how `show` writes a lookup.
- `bot-events`: the lookup of an avatar by a name and by a UUID among the lookups behind a lazy value: what the bot searches first, what it asks the grid, and when it has failed.
- `bot-handlers`: the lookup by name for a handler written in Rust, and what it is told.

## Impact

- `crates/russel-handlers/src/scripted.rs`: `Word` gets the root of a lookup of the directory, with its argument, the method it is read with and the steps after it; `METHOD_TABLE` gets `by_name`, `by_uuid` and `lookup`; a cast into `Avatar` is read as that root; `enable` types the argument; `Display` writes it.
- `crates/russel-core/src/events.rs`: `Lookup` gets an avatar by name, and `Found` an avatar; by UUID the lookup is that of an avatar's names, which is there. The table of casts gets `string` and `uuid` into `Avatar`.
- `crates/russel-core/src/bot.rs` and `commands.rs`: `Bot::look_up` answers from `Commands::known` and the recorder's names, and otherwise starts the search a command uses (`Commands::search`, `exact_match`), whose answer (`avatars_found`) and failure (`lookup_failed`) end the handlers' lookup as they end a command's wait.
- `crates/russel-core/src/msglog.rs`: the recorder is asked for an avatar by its name, where it is asked by UUID today. `crates/russel-core/src/handler.rs`: `View` gives the avatar of a name and of a UUID as far as the bot has it without asking, for `quick()` and `ready()`.
- Nothing new in the protocol: `Session::find_avatar` and the names request are there. No new dependency. The control protocol's forms do not change.
- `README.md` ("Values", "Casts", "Lazy fields", "Lists the bot keeps"), `russelbot.example.toml`, `docs/objects.md`, `docs/events.md`, `docs/test-rig.md`.
