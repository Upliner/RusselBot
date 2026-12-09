# The group directory

## Why

A handler has a `Group` only where an event carries one or `$groups`, the list of the avatar's own groups, holds one. It cannot turn the name of a group the avatar is not in into the group: a handler that would accept an invitation into `Builders` has to be given the group's UUID, and `into<Group>()` is refused as a cast that needs a lookup. The bot cannot find a group by its name either: every `group` command names a group the avatar is in or takes a UUID, since the protocol has the request for a group's profile and no search. This change gives the protocol the grid's directory search for groups, and the language the second collection of `$grid`, built as `$grid.avatars` is.

## What Changes

- **The protocol can search the grid's directory for groups.** `russel-protocol` sends a `DirFindQuery` for groups with a text and takes the `DirGroupsReply` messages that answer it: for each group its UUID, its name and how many members it has. An answer may come in several messages; one with no group, or with the one entry of a null UUID that Second Life sends for nothing found, says that the search found none.
- **`$grid.groups` is the second field of `$grid`**: the groups of the grid, which the bot can look up and cannot list. As `$grid.avatars` it is no list and no value.
- **Three lookups stand after it**, each written in braces and each a `lazy<Group>`:
  - `${grid.groups.by_name(NAME)}`: the group whose name is NAME as a whole, whatever the case of its letters;
  - `${grid.groups.by_uuid(UUID)}`: the group of that UUID, with its name;
  - `${grid.groups.lookup(TEXT)}`: by UUID where the text reads as one, and by name otherwise.
- **The argument, the four methods and what follows are those of `$grid.avatars`**: a word written out or a `$` value, a `string` for `by_name()`, a `uuid` for `by_uuid()`, either for `lookup()`; `quick()`, `get()`, `must()` and `ready()`, and `get()` where none is written; then what follows a `Group`: `${grid.groups.by_name("Builders").uuid}`.
- **What the bot knows is searched first.** A name is found without the grid where a group of the avatar has it, and where the grid named a group so in this session, in a profile or in an earlier search. A UUID is found where the bot has the group's name. Otherwise the bot asks the grid: the directory search for a name, and the group's profile for a UUID, as the `name` of a `Group` is looked up today.
- **A group that is not found is a lookup that failed**, as for every lazy value: the search lists no group of that name, the grid gives no profile for the UUID, the grid does not answer within the 5 seconds of every lookup, or there is no session. A text that is no group's name, an empty one or one longer than the 35 bytes a group's name may have, fails at once and asks nothing. Where more than one group has the name, among the avatar's own or in one answer of the search, the lookup fails and says so, as a `group` command refuses such a name.
- **`into<Group>()` after a `string` or a `uuid` is the same lookup**, written without braces: `$ev.text.into<Group>()` stands for `${grid.groups.lookup($ev.text)}`. It is the second cast that waits; `enable` no longer refuses it.
- **The group found stands wherever a `Group` may**: in a test, as `$ev.group == ${grid.groups.by_name("Builders")}` in a handler for `request:group`; on the left of `in $groups` and of a `set<Group>`; in a pause key; written into a variable, where it is kept by its UUID; and as the group of `group chat` and `group invite` in an action. Its `name` is ready.
- **A lookup is made once for an event**, and one search serves every handler that waits for the same name at one time.
- **`handler NAME show` writes the lookup in braces** and `into<Group>()` as it was written, as it does for an avatar.
- **A handler written in Rust can have the bot look a group up by name too**, and is told the group or that there is none.

Left to the design: when a search whose answers list groups, and none of that name, has ended, since the grid marks no last message; which ratings the search asks for; and how the name is held in a lookup that is copied.

Not in this change: a command that searches for groups (`group find`), and `group info`, `group join` and the other `group` commands taking the name of a group the avatar is not in; the number of members as a field of a `Group`; a list of the groups a search gives; the second page of a search; `into<Object>()` and `$nearby.objects`; `into<Experience>()`; a longer or a configured time limit.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `groups`: the search of the grid's directory for groups: what the bot sends, what it takes from the answers, and when a search has found none.
- `event-handlers`: `$grid.groups` beside `$grid.avatars`; its three lookups, their argument, the methods after them and what `enable` refuses; `into<Group>()` among the casts, and what may follow it; how `show` writes them.
- `bot-events`: the lookup of a group by a name and by a UUID: what the bot searches first, what it asks the grid, and when it has failed.
- `bot-handlers`: the lookup of a group by name for a handler written in Rust, and what it is told.

## Impact

- `crates/russel-protocol/src/udp/messages.rs`: `DirFindQuery` (Low 31) is built and `DirGroupsReply` (Low 38) is read; `crates/russel-protocol/src/session.rs`: `Session::find_group` and a `SessionEvent` for the groups a search found.
- `crates/russel-core/src/events.rs`: `Lookup` gets a group by name, and `Found` a group; by UUID the lookup is that of a group's name, which is there. The table of casts gets `string` and `uuid` into `Group`.
- `crates/russel-core/src/bot.rs` and `commands.rs`: `Bot::look_up` answers a name from the avatar's groups and from the names the grid gave in the session, and otherwise sends the search; the answers end the lookup, found, failed, or failed once no further answer has come. `Grid` gets the search, and the stand-in grid of the tests too.
- `crates/russel-core/src/handler.rs`: `View` gives the group of a name and of a UUID as far as the bot has it without asking, for `quick()` and `ready()`.
- `crates/russel-handlers/src/scripted.rs`: the root of a lookup of the directory (`GridRoot`) gets the collection it is of; `$grid.groups` is read, typed and written as `$grid.avatars` is; a cast into `Group` is read as that root.
- No new dependency. The control protocol's forms do not change, and no command is added.
- `README.md` ("The avatars of the grid", "Casts", "Groups"), `russelbot.example.toml`, `docs/objects.md`, `docs/events.md`, `docs/test-rig.md`.
- Not verified before the change is built: that Second Life still answers `DirFindQuery` for groups, and how it matches a text of several words. The rig's OpenSim answers it (`BasicSearchModule`, with the groups module the rig runs) and matches a part of a name whatever the case.
