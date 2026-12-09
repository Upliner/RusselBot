# Design

## Context

See `proposal.md` for why. What the code has now:

- **The protocol asks for one group at a time.** `Session::ask_group_profile` sends a `GroupProfileRequest` and a `SessionEvent::GroupProfile` follows; `messages.rs` in `russel-protocol` reads the reply into a `Profile`. There is no search for groups. The search for avatars is `Session::find_avatar`, an `AvatarPickerRequest` with a query UUID of the caller's, answered by `SessionEvent::AvatarsFound` with the same query.
- **The bot has the names of some groups.** `Commands::group_names` gives the avatar's own groups with their names, as the grid listed them since the login. `Told::groups` in `bot.rs` maps a UUID to the name of every group whose profile came in this session; it is emptied when the session ends. `Lookup::Group(uuid)` is the lookup behind the `name` of a `Group`: `Bot::look_up` answers it from these two and otherwise asks for the profile, and `Bot::group_event` answers it with `Found::Name` when the profile comes. A UUID that is no group's gets no profile, and the lookup fails after the 5 seconds of `Bot::wanted`.
- **A lookup of the directory is a root of a `Word`**, since `add-avatar-directory`: `Word::Grid(Box<GridRoot>)` in `scripted.rs` holds which of the three lookups it is (`GridLookup`), its argument as an `Arg`, the method it is read with, the steps after it and whether it was written as a cast. It is read in the order argument, which lookup (`Whom`), what the `View` has, the event's outcome, `Read::Needs`. `GridRoot::read_rest` refuses every field of `$grid` but `avatars`. `by_name`, `by_uuid` and `lookup` are rows of `METHOD_TABLE` with one argument of `Kind::Lookup`.
- **A lookup by name is one `Copy` value.** `Lookup::Avatar(AvatarName)` holds the lower-case full name inside it, at most 63 bytes, and the empty name for a text that is none; `Found::Avatar` is what it finds. `Bot::name_searches` pairs the query of a search under way with the name it is for, and is emptied when the session ends.
- **`into<Avatar>()` is rewritten by the reader** into that root with `lookup()` and the mark of a cast; the table of casts in `events.rs` has `string` and `uuid` into `Avatar` so that errors list them. `into<Group>()` is refused by `enable` with the error naming both types, and a test pins that.
- **A group is named in commands by the avatar's own groups** (`groups`, "Naming a group"): the whole name, whatever the case, and an error where two of them have it. `group join` and `group info` take a UUID for any other group.

What the grid has, read in the sources under `test-rig/opensim` and `references/`:

- **`DirFindQuery`**, Low 31: `AgentData` with `AgentID` and `SessionID`, and `QueryData` with `QueryID`, `QueryText` (Variable 1), `QueryFlags` (U32) and `QueryStart` (S32). The flag for groups is `DFQ_GROUPS`, bit 4; the three ratings are bits 24, 25 and 26 (`llqueryflags.h`).
- **`DirGroupsReply`**, Low 38: `AgentData` with `AgentID`, `QueryData` with `QueryID`, and `QueryReplies`, a variable block of `GroupID`, `GroupName` (Variable 1), `Members` (S32) and `SearchOrder` (F32).
- **OpenSim answers it** in `BasicSearchModule`, which is on unless the configuration names another search module, through the groups module's `FindGroups`. The rig's store (`RigGroupsData.RetrieveGroups`) gives the listed groups whose name contains the text, whatever the case; the module leaves out groups without members, sends at most 101 of them, cuts each name to 35 bytes, sends an answer with no entry where it found none, and keeps an answer for 30 seconds. An answer of many groups goes out as several messages of one query.
- **The viewer** (`fsfloatersearch.cpp`) takes the entries of every message of its query as they come, reads an entry with a null `GroupID` as "nothing found", and strips the words of one and two letters from the text before it sends it.
- **A group's name** has 4 to 35 bytes on Second Life (`lldbstrings.h`). It is unique there, and OpenSim's groups service refuses a second group of a name.

Decided with the user earlier: `$grid.groups` follows `$grid.avatars`, a call with arguments is written in braces, `into<T>()` follows a `$` value only, and the protocol work for the search of groups is part of the plan.

## Goals / Non-Goals

**Goals:**

- The protocol sends a search for groups and reads its answers.
- A name or a UUID turned into a `Group`, in the form `$grid.avatars` has: three lookups, the four methods, and `into<Group>()`.
- A name found without the grid where the bot has it: among the avatar's groups and the names the grid gave in the session.
- Nothing changed for a handler that is written, but for `$grid.groups` and `into<Group>()` no longer being refused.

**Non-Goals:**

- A command that searches (`group find`), and `group info`, `group join` and the like by the name of a group the avatar is not in. They would use the same search; they are their own change, with their own answers and waits.
- The list of what a search gives, and the number of members as a field of a `Group`.
- The second page of a search.
- A search for events, places, classifieds or people through `DirFindQuery`: the message is built for groups only.
- `into<Object>()`, `into<Experience>()`, `$nearby.objects`.

## Decisions

### The search in the protocol is one request and an event for each answer

`messages::dir_find_query(agent, query, text, flags, start)` builds the message, and `Incoming::DirGroupsReply { query, groups }` is what the reply is read into: a `FoundGroup` with `id`, `name` and `members` for each entry, in the order of the message, an entry with a null `GroupID` left out. `SearchOrder` is read over and not kept. `Session::find_group(query, text, now)` refuses where the avatar is in no region (`present()`), and otherwise sends the request reliably with the flags of groups and of the three ratings and the start 0. `SessionEvent::GroupsFound { query, groups }` is pushed for each reply, with an empty list for one that found none. The session keeps nothing of a search: whose query it is, is the bot's to know.

Why the three ratings: a group marked mature or adult is left out of a search that does not ask for its rating, and a handler names a group by its name without knowing its rating. The viewer asks for the ratings the account may see; what a grid does with a rating the account may not see is not verified (see "Open Questions").

Why the text as it is, and not without its short words as the viewer sends it: OpenSim matches the text as a part of the name, so `Club of Fun` sent as `Club Fun` finds nothing there.

Alternative not taken: **a general `DirFindQuery` with the reply types of people, events and places.** Only groups have a use here, and each reply is a message of its own to read and to test.

### One new lookup, by name, that stays `Copy`; by UUID the one there is

`Lookup::GroupNamed(GroupName)` is the lookup of a group by its name, and `Found::Group(events::Group)` what it finds. `GroupName` is made as `AvatarName` is, the two from one inline text of 63 bytes: the name without the blanks around it and in lower case. `GroupName::of(text)` gives the empty name, which no group has, for a text that is empty or longer than `MAX_GROUP_NAME`, 35 bytes, as it is written; the 63 bytes have room for the few bytes a text may gain in lower case. `Bot::look_up` fails the empty name at once, before it looks for a session, as it does for an avatar's.

By a UUID the root asks for `Lookup::Group(uuid)`, the lookup of a group's name, and makes the `Group` of the UUID and the `Found::Name` it gives. Nothing new is asked of the grid for it, and a UUID that is no group's fails as the `name` of such a group fails today: no profile within 5 seconds.

Alternative not taken: **`Lookup` holding a `String`.** `Lookup` is copied and hashed all over `events.rs`, `bot.rs` and `scripted.rs`; `add-avatar-directory` kept it `Copy` for that, and a group's name is shorter than an avatar's.

### The bot answers from what it knows, and otherwise searches

For `Lookup::GroupNamed(name)`, `Bot::look_up`:

- takes the groups of the avatar's whose name is the name whatever the case (`Commands::group_names`): one answers the lookup, and more than one fail it, saying how many groups of the avatar's have the name;
- otherwise takes the groups of `Told::groups` with that name, likewise;
- otherwise makes a query UUID, has the `Grid` send the search (`Grid::find_group`, which is `Session::find_group`, and the stand-in grid of the tests notes it), and notes the search in `Bot::group_searches`: the query, the name, and when its last answer came, if one has.

`Bot::groups_found(query, groups, now)` takes a `SessionEvent::GroupsFound`. An answer whose query is no search under way is dropped. Otherwise the groups of the message whose name is the name, without the blanks around it and whatever the case, are counted:

- one: the lookup is answered with it, its name goes into `Told::groups`, and the search is done;
- more than one: the lookup fails, saying how many groups have the name;
- none, in a message without a group, where no message of the search listed one: the lookup fails at once, with the reason that no group has that name;
- none otherwise: the time of the answer is noted, and the search goes on.

Where the bot checks the limits of its lookups, a search whose last answer is `GROUP_SEARCH_SETTLE`, one second, old is failed with the reason that no group has that name, and a search whose lookup `Bot::wanted` no longer waits for is forgotten. `Bot::wanted` fails the lookup after its 5 seconds where no answer came at all. `group_searches` is emptied where `name_searches` is, when the session ends.

Two handlers that look one name up for one event are one `Lookup` value, which `Bot::wanted` asks once.

Why a second of quiet, and not the first answer: the grid marks no last message, and an answer of many groups comes as several. Failing on the first message without the name would fail a lookup whose group is in the second. Why not the 5 seconds: a text that is part of some names and the whole of none, `Build` beside `Builders`, would hold its event for 5 seconds every time, where the messages of one answer come within the same moment.

Why the name found goes into `Told::groups` and no memory of its own: it is where `Lookup::Group` reads a name, so the `name` of the group found is ready for the rest of the session and the next lookup of the name asks nothing, with one memory for both.

Alternative not taken: **every group of an answer into `Told::groups`.** It would make later lookups of those names quiet too, and would keep up to a hundred names for a search of one; nothing asks for them.

### `$grid.groups` is the same root with a second collection

`GridRoot` gets which collection it is of, avatars or groups. `GridRoot::read_rest` takes `groups` beside `avatars` and names both fields in the error for another; the errors that name the three lookups name them after the collection that was written. `Whom` is, for a group, a `GroupName` or a UUID: a text that reads as a UUID in `lookup()` is one, and any other text a name. The type is `lazy<Group>`, and the steps after it are typed as after a `Group`.

It is read in the order of an avatar's: the argument, a lazy one as `get()` reads it and null giving null; which lookup; what the `View` has; the event's outcome; `Read::Needs`. `View` gets two questions for the third step, answered by `Bot` and by every other `View` under `crates/`: the group of a name as far as the bot has it without asking, one of the avatar's or of `Told::groups` and none where two have the name; and the group of a UUID with its name, likewise. `quick()` and `ready()` are that step alone.

The three methods stay the three rows of `METHOD_TABLE`; `Kind::Lookup` says what it says, and the argument is typed by the lookup, not by the collection: a `string`, a `uuid`, or either.

Alternative not taken: **a second root, `Word::Groups`.** Reading, typing, the methods, the failure and `Display` are the same but for the type and the lookup, and a third collection is planned.

### `into<Group>()` is read as that root

As `into<Avatar>()`: the reader makes of it the root of `lookup()` of the groups whose argument is the value before the cast, marked as written as a cast, with the steps after it. The table of casts gets `string` and `uuid` into `Group`, so the error for any other source lists them. `Value::read` never meets the step, and a path built by hand with `Step::Into(Type::Group)` reads as absent, as one with `Type::Avatar` does.

A UUID written out where a `Group` stands is read as before, by `events::read`, without a lookup: `$ev.group == 3fa8...` asks nothing. The cast of a `uuid` value asks for the profile, since it gives the group with its name and fails for a UUID that is no group's.

The test that pins `into<Group>()` as the cast `enable` refuses for needing a lookup is reworded to `into<Object>()`, which stays refused.

### Not found, two of a name, and no memory of a failure

Not found is a lookup that failed, as for an avatar: null and one line in the operator log for `get()`, the event turned away for `must()`. Two groups of one name fail the lookup too, as a `group` command refuses the name: a handler that named one of them cannot be given the other. A failure is not remembered: the next event that reads the name searches again. The grid's own answer is kept by OpenSim for 30 seconds.

### `show`

`Display` writes the root as it does for an avatar, with `groups` for the collection: `${grid.groups.by_name("Builders").must()}`, and a cast as `$params.name.into<Group>().must()`. Both read again as the same `Word`.

## Risks / Trade-offs

- **Second Life may not answer `DirFindQuery` for groups as the viewer's old search expects, or may match words and refuse short ones** → Not verified; the rig is OpenSim. A lookup by name fails there after 5 seconds, with its line in the log, while the avatar's own groups and the names of the session are found without the grid, and `by_uuid()` does not use the search. The README says that the search is tested on OpenSim. See "Open Questions".
- **A group that is not listed in search is not found by name** → The grid's rule, said in the README; `by_uuid()` and the avatar's own groups do not depend on it.
- **Only the first page of a search is read**: where more than a hundred listed groups hold the text, the group whose whole name it is may not be on it → The README says so; a name is rarely a part of a hundred others.
- **A text that is part of some names and the whole of none costs a second** → The second of quiet. A handler that asks for names people type holds such an event for a second.
- **A handler that casts every line of chat into a group sends a search for each line of 35 bytes or less** → The README says to test the text first and shows `quick()`; a longer text asks nothing.
- **Two groups of one name fail a lookup that the grid's first answer would have served** → Only where a grid lets two groups have a name, which Second Life and OpenSim's service do not.
- **A name found is kept for the session, and a group can be deleted in it** → The `name` of a deleted group reads as before; commands on it are refused by the grid.

## Migration Plan

None. A value with `$grid.groups` and `into<Group>()` were refused until now; every handler that is written reads as before.

## Open Questions

- Whether Second Life answers the search for groups with the flags sent here, what it does with a rating the account may not see, and how it matches a text of several words or with a word of two letters. To be tried with an account there once the change is built; what is found goes into the README and, where the request has to change, into a change of its own.
- Whether `group info` and `group join` should take the name of any group through this search, and whether the operator wants a `group find`. Left out here.
