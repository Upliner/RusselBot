# Design

## Context

See `proposal.md` for why. What the code has now:

- **A command finds an avatar by name.** `Commands::look_up` in `crates/russel-core/src/commands.rs` reads a recipient (`parse_recipient`, which takes a UUID or a name through `russel_protocol::names::full_name`: `First Last`, `first.last` or one word, in lower case, one word with the last name `resident`). A name it resolved before is in `Commands::known`, lower-case full name to UUID and the name as the grid spells it, kept while the bot runs. Otherwise `Commands::search` joins the search under way for that name or starts one (`Grid::find_avatar`, which is `Session::find_avatar`, an `AvatarPickerRequest` with `search_text`), and the command waits as a `NameWait` with `LOOKUP_LIMIT`, 10 seconds. `Commands::avatars_found` ends the waits of a query with `exact_match`, and `lookup_failed` and `tick` fail them.
- **A handler's lookup is one value of `events::Lookup`**, which is `Copy`, `Eq` and `Hash`: four with a UUID (`Names`, `Group`, `Experience`, `Owner`) and five of the lists the bot keeps. `Bot::look_up` answers from what the bot knows or asks; `Bot::wanted` keeps the lookups under way and those answered in the last 5 seconds, and fails one after `msglog::NAME_WAIT`, 5 seconds. What a lookup found is a `Found`: `Names`, `Name`, `Owner` or `Listed`. The outcome is kept with the event (`Values::keep`).
- **The names of an avatar are kept by UUID** in the recorder of `msglog.rs` for an hour (`Recorder::known`), with the grid's "no such avatar" (`Recorder::answered`). `Lookup::Names(uuid)` reads it, then `Commands::names_of`, then asks with `Recorder::want`.
- **A value that the bot gives is read at the root of a `Word`.** Since `add-list-values-and-find`, `Word::Kept(ListRoot)` in `scripted.rs` reads a list the bot keeps with its method and what is read of it, from the `View`, with the lookups it needs one after the other; `Word::value_in` and `Word::get` take the `View`. A search holds its value as an `Arg`, a `Word` or a word written out.
- **A method is a row of `METHOD_TABLE`**: its name and a `Kind` for each argument, `Written`, `Field` or `Value`. `Display` of a `Word` writes a search in braces, a written value between double quotes.
- **A lazy field is a `Value::Lazy`**: what the bot has as the event fires, the `Lookup` behind it and the `Pick` that says which part of what is found it is. `Value::read` in `events.rs` reads `quick()`, `get()`, `must()` and `ready()` after it out of the event's outcomes, and knows nothing of the bot beyond them.
- **A cast is a step, `Step::Into(Type)`**, typed and read in `events.rs` over one table of pairs. No cast waits. `enable` refuses `string` into `Avatar` with the error that names both types.
- **A written avatar is a `Value::Name`** where it is a name and no UUID: an element of a `set<Avatar>` the operator wrote by name. It has no UUID, and is compared by name.

Decided with the user earlier: `into<T>()` follows a `$` value only, a call with arguments is written in braces, and `into<Avatar>()` gives a `lazy<Avatar>`.

## Goals / Non-Goals

**Goals:**

- A name or a UUID turned into an `Avatar` with a UUID, by the search the bot already has for commands.
- One way to read it, that of a lazy field, so that `quick()`, `get()`, `must()` and `ready()` mean what they mean everywhere.
- A cast that is the same lookup and no second mechanism.
- A shape for `$grid` that `$grid.groups` takes without a new reader.

**Non-Goals:**

- A list of the avatars the grid's search gives. The search matches the start of a name; the directory gives the one avatar whose name it is.
- A time limit of its own for a lookup. Every handler's lookup has 5 seconds.
- Remembering that nobody has a name.
- Anything RLV. A search by name tells nothing of who is near.

## Decisions

### A lookup of the directory is a root of a `Word`

`Word` gets a variant for it: which lookup (`by_name`, `by_uuid` or `lookup`), its argument as an `Arg`, the method it is read with (`quick()`, `get()`, `must()`, `ready()` or none), the steps after it, and whether it was written as a cast. The reader takes `$grid.avatars` with one of the three calls, bare for nothing and in braces for all of them, and gives the errors of "Writing the grid" for everything else that starts with `$grid`. The three names are rows of `METHOD_TABLE` with one `Kind::Value` argument; the reader refuses them after any other root.

It is read from the `View` and the event's outcomes, in this order, stopping at the first thing it needs:

1. **The argument.** A `$` value is read by `Word::value_in`, a lazy one as `get()` reads it; where it needs a lookup, so does this value. Where it is absent, the value is absent and nothing is asked.
2. **Which lookup.** `by_uuid` has a UUID. `by_name` passes its text through `full_name`. `lookup` tries the text as a UUID first, as `events::read` does for a written `Avatar`. A text that is neither is a lookup that failed, with its line.
3. **What the bot has.** The `View` is asked for the avatar of that name or of that UUID. Where it has one, that is the value, whatever the method.
4. **The lookup.** After `quick()` the value is absent. Otherwise the outcome kept with the event decides: none yet, and the lookup is needed (`Read::Needs`, with `must` for `must()`); found, and the avatar is the value; failed, and it is absent, or `Read::Must` for `must()`.
5. **The steps after it**, read by `Value::read` off the avatar.

`ready()` is whether step 3 has the avatar, and never goes on to step 4.

Why at the root, and not a lazy value in the core: `quick()` and `ready()` ask what the bot has now, by a name, and the core's `Value::Lazy` holds what the event carried. The argument is a `Word`, which the core does not know. `add-list-values-and-find` met the same two facts and put the search at the root; this follows it.

### `into<Avatar>()` is read as that root

Where the reader meets `into<Avatar>()` in a path, it makes the directory's root of it: the value before the cast becomes the argument of a `lookup`, and the steps after the cast become the steps after the root, with a mark that it was written as a cast, for `show`. `$ev.text.lower().into<Avatar>().must().name` is `lookup($ev.text.lower())`, read with `must()`, with the step `name`.

The table of casts in `events.rs` gets the two pairs, `string` and `uuid` into `Avatar`, so that the error for every other source lists them, and `enable` types the argument by them. `Value::read` never meets the step, since no `Word` holds it in a path any more.

Alternative not taken: **read the cast in the core, as the others are**, giving `Read::Needs` for the search. It would serve `get()` and `must()` and could not serve `quick()` and `ready()`, which need what the bot has without asking; the two halves of one cast would then live in two crates.

Not built: `into<lazy<Avatar>>()`. `into<Avatar>()` already gives the lazy value, and the methods say how it is read.

### One new lookup, by name, that stays `Copy`

By UUID the lookup is `Lookup::Names(uuid)`, which is there: what it finds are the avatar's names, the avatar is the UUID with them, and an event whose handlers read `$ev.sender.display_name` and `by_uuid($ev.sender.uuid)` asks once. It fails where the grid knows no such avatar, which is what `by_uuid()` should give for a group's UUID.

By name `Lookup` gets one value, and `Found` one, an avatar. The name is held inside the lookup as a short text of fixed size: the lower-case full name `full_name` gives, up to 63 bytes, which is the longest a first and a last name of 31 bytes each make with the blank between. A longer text is no avatar's name, and fails at step 2. So `Lookup` stays `Copy`, `Eq` and `Hash`, and nothing that passes one by value changes.

Alternatives not taken:

- **Give up `Copy` and hold a `String`.** Every match, every `given.contains(&lookup)` and every closure that moves a lookup would change, in three crates, for one variant.
- **A number that stands for the name**, with the text kept beside it. Two parties, the handlers and the bot, would have to agree on a table and on when an entry dies.

### The bot answers from what it knows, and otherwise joins the command's search

`Bot::look_up` for a name:

- fails at once without a session;
- answers at once from `Commands::known`, and from the recorder where it has an avatar whose legacy name is the name, whatever the case: a walk over the cache, which holds at most the avatars of an hour;
- otherwise has `Commands` start the search or join the one under way for that name (`Commands::search`), and notes the query beside the lookup.

`Bot::avatars_found` answers the lookups of a query with `exact_match` before it hands the answer to `Commands`, as found or as failed with the reason that nobody has the name; `lookup_failed` fails them. A name that is found goes into `Commands::known`, so the next command by that name, and the next lookup, asks nothing. `Bot::wanted` fails the lookup after its 5 seconds, whether or not a command still waits out its 10 on the same search.

The `View` gets two questions for step 3 above, the avatar of a name and the avatar of a UUID as far as the bot has it without asking, answered from the same two places.

Why the command's search and not a second one: it is one request to the grid, with one way to match its answer, and `known` is one memory. A handler that looks up a name the operator just used asks nothing, and the other way round.

### Not found is a lookup that failed

`bot-events`, "Lookups behind a lazy value", already says that a lookup has failed when the grid answers with nothing. So nobody of that name, and no avatar of that UUID, read as every failed lookup: null, with the line, for `get()` and without a method; the firing given up or the event turned away for `must()`. `is null` holds, as it holds for a lazy field whose lookup gave nothing.

Alternative not taken: **a `lazy<Avatar?>`, for which "nobody" is an answer**: null with no line, and a `must()` that lets it through. It is quieter. It would make `must()` useless for the one thing it is for here, `im $ev.text.into<Avatar>().must() hello`, and give this lookup another rule than the display name of an avatar the grid does not know.

The line is one for an event, since the outcome is kept with the event. A handler that does not want it asks `quick()`.

### 5 seconds, and nothing remembered of a failure

The time limit is that of every handler's lookup. The command's 10 seconds are for an operator who waits for an answer; a filter that holds back the events behind it for 10 seconds is another matter, and `docs/objects.md` lists a longer or a configured limit as waiting for all lookups alike.

A name nobody has is asked for again for the next event that reads it. `Bot::wanted` keeps an answer for 5 seconds, which covers a burst. A memory of failures would need a lifetime and a way to forget an avatar that was made since; the cost it saves is one small request, and only for a handler that looks up what strangers type. That handler should test the text first.

### `show`

`Display` writes the root in braces, `${grid.avatars.by_name("jane.doe").must()}`, with the argument as the value of a search is written. One that was written as a cast is written as a cast, bare: `$ev.text.into<Avatar>().must()`. Both read again as the same `Word`.

## Risks / Trade-offs

- **A handler that casts every chat line into an avatar sends the grid a search for each line of one or two words** → Texts of three words and more fail without a request; the README says to test the text or the channel first, and shows `quick()`.
- **A failed lookup writes a line for each event** → One line an event, as for every lazy value; `quick()` and `ready()` write none.
- **The grid's search matches the start of a name and returns a page of results**: a very common first name may not have the exact avatar on the page → `search_text` sends the full name but for `Resident`, as commands do today, and the rig run covers a `Resident`. It is the commands' limit too.
- **A name in the recorder's cache may be an hour old** and the avatar renamed since → The UUID it gives is still that avatar's; `im "Jane Doe"` has the same memory, without a lifetime, in `Commands::known`.
- **A cast that waits is a new thing in a place that never waited**: a filter with `into<Avatar>()` holds back the events behind it, as any lookup does → The spec and the README call it the one cast that waits; `quick()` after it does not.
- **`Lookup` grows from a UUID to 64 bytes** → It is copied a handful of times an event.
- **`into<Avatar>()` no longer reaches `Value::read`**, so a `Word` built by hand in a test with `Step::Into(Type::Avatar)` reads as absent → The reader is the only maker of paths outside tests, and a test pins it.

## Migration Plan

Nothing is kept in a form that changes. A startup script written before this change reads as before: `into<Avatar>()` was refused by `enable` and is taken now, and `$grid` was no value. Rolling back is the previous build.

## Open Questions

- Whether a lookup of the directory should look among `$friends` and `$nearby.avatars` by display name where no legacy name matches. Left out: a display name is not unique, and `find()` over those lists says which list is meant.
