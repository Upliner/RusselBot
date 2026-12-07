## Context

`add-lazy-fields` built `lazy<T>`: a field that the bot has, can ask the grid for, or cannot get, read with `quick()`, `get()`, `must()` or `ready()`, and with `get()` where no method is written. What it built is in three places:

- `russel-core/src/events.rs`: `Lookup` (`Names`, `Group`, `Experience`, `Owner`, each with a UUID), `Found`, `Outcome = Result<Found, String>`, and a reading that gives a value, `Read::Needs { lookup, must }` or `Read::Must`.
- `russel-core/src/lookups.rs` and `bot.rs`: `lookups::Table`, with a deadline of `msglog::NAME_WAIT` for each lookup under way, `Bot::look_up` for `Act::Lookup`, `Bot::answer_lookups` for what the grid says, and `fail_all` when the session is lost.
- `russel-handlers/src/scripted.rs`: `Values` with the outcomes of an event's lookups, `Got::Is | Needs | Must`, the filter task (`sifting`) that reads a handler's events in their order, and the lines `handler NAME: lookup of `WORD` failed: REASON` and `handler NAME: turned away EVENT: `WORD` is absent`.

The lists the bot keeps were left as they were. `Listed::Friends` and `Listed::Groups` stand on the right of `in` and `not in` only (`Right::List`), and `Handlers::member` asks `View::friend` and `View::member`, which answer `None` while the bot does not know the list. `None` makes the test undecided, so it does not hold, whatever its operator.

When each list is known today:

- `$friends`: whenever there is a session. The login gives the friends, so `Bot::friend` is `Some` from the login on.
- `$groups`: once the grid has sent its list of the avatar's groups (`SessionEvent::Groups`, `Groups::known`). The grid sends it by itself after a login. The `group` commands wait for it up to `GROUPS_LIMIT`, 10 seconds, with a wait of their own (`wait_for_list`), and ask the grid nothing.

So the one gap is `$groups` between a login and the list: the time the grid delivers what was sent while the avatar was away.

## Goals / Non-Goals

**Goals:**

- `$friends` and `$groups` read as lazy values: with `get()` by default, so that a test waits for the list, and with `quick()`, `must()` and `ready()` as a lazy field has them.
- One way to wait: the lookups table, the filter task and the lines of `add-lazy-fields`, with nothing new beside them.
- A handler whose lists are ready, which is nearly every event, reads its filter inside `Handlers::fire` as today.

**Non-Goals:**

- A kept list as a value: on the left of a test, in `is null`, in a pause key or in a command. `$friends.get()` gives nothing that can stand there.
- `lazy<list<T>>` as a type a field or a parameter can have. `Type::Lazy` stays what `add-lazy-fields` made it; the kept lists are no fields.
- Asking the grid for the groups (`ask_groups`) from a lookup, and a time limit other than `msglog::NAME_WAIT`.
- `$nearby.avatars`, which is not built, and the `group` commands' own wait for the list.

## Decisions

### Two lookups without a UUID

`events::Lookup` gets `Friends` and `Groups`, and `events::Found` gets `Listed`: the bot has the list. The outcome carries no elements. A test reads the elements from the `View` when it is read, as it does today, so a friendship that begins while a filter waits is seen, and nothing is copied.

Alternative considered: a wait of its own for the groups in `scripted.rs`, beside the lookups. It would need a second deadline, a second way for the bot to wake the handlers and a second place where the session's end fails what waits. The table has all three.

Alternative considered: an outcome that carries the list. It would make "looked up once for an event" a snapshot, and would copy up to a few hundred UUIDs into every event that waited. The operator's lists are read when the test is read (`value-lists`, "A list an enabled handler names"), and the kept lists now say the same.

### What the bot does for the two lookups

In `Bot::look_up`, after the check for a session that every lookup has:

- `Lookup::Friends`: answered at once with `Ok(Found::Listed)`. With no session it has failed already, with `there is no session`.
- `Lookup::Groups`: answered at once where `Commands::member` knows the groups (`Groups::known`); otherwise the entry stays `Asking` and nothing is sent.

`Bot::group_event` answers `Lookup::Groups` with `Ok(Found::Listed)` after `SessionEvent::Groups` has been taken in, through `answer_lookups`, which asks the handlers for their next step when one waited. A list that does not come runs into the table's deadline and fails with `lookups::too_late()`; a session that ends fails it with `fail_all`.

`lookups::Table` keeps an answered lookup for `NAME_WAIT`, so that every handler that waited reads it. For a name that is harmless. For a list it is not: a session lost and a login within 5 seconds would find `Done(Ok(Listed))` for the groups of the session before. So the table forgets the two list lookups when the session ends, after `fail_all` has failed those under way. A handler that still holds `Ok` for its event reads the `View`, which says `None`, and the test is undecided: see the next section.

Alternative considered: `ask_groups` from the lookup. The request needs the avatar in a region, which it may not be yet; the grid sends the list after every login by itself; and the `group` commands have relied on that since they were built. A lookup that asked would add a second list to take in and nothing else.

Alternative considered: 10 seconds, as `GROUPS_LIMIT`. One time limit for every lookup is what `docs/objects.md` decided, and the operator log names it in the line. A list that comes between 5 and 10 seconds after the event fails the lookup; the next event finds the list.

### A method after the list

`Listed::read` takes `$friends` and `$groups` alone or followed by `.quick()`, `.get()` or `.must()`. `Right::List` keeps the list and what was written, so that `handler NAME show` gives the test back as written: `$groups` stays `$groups`, not `$groups.get()`.

Refused when the test is added, by `Listed::read`: `ready()` there (`ready()` gives a `bool`); any other name before `()`; a method after an operator's list; anything after the `()`.

`check_member` types the test as today: the method changes when the list is read, not what it holds.

### `ready()` of a list as a word

`Word::read` takes `$friends.ready()` and `$groups.ready()` as a root of their own, of the type `bool`. Every other use of the two names as a word stays an error: `no_value` in `Word::read`, which today knows a kept list only when it stands alone, says of one with a method too that it is a list the bot keeps and no value. So `im $friends hello`, `im $friends.get() hello` and `$friends.quick() is null` are refused with the same text.

The value is taken when the event fires. `Values` holds the record, `$me` and the outcomes; it gets two flags beside `$me`, read from `View::friend` and `View::member` in `Handlers::fire`, where `me` is read. A word is then read without the `View`, as every word is, in a filter, a pause key and a command alike.

That makes `ready()` say what was so as the event arrived, also in a filter that reads it later. It is what `ready()` of a field does, which stays false after a lookup, and what `$me` does.

Alternative considered: reading `ready()` live. A word in a command and in a pause key is read without the `View` (`firing_needs`), so it would need the `View` passed through every reading for one word.

### Reading a membership test on a kept list

`Handlers::member` decides a kept list in this order:

1. LEFT absent: undecided, as today. Nothing is looked up.
2. The event's outcome for the list's lookup is a failure: undecided, or `Got::Must` for `must()`. This is "a lookup that failed is not made again".
3. The `View` knows the list: decided, whatever the method.
4. The `View` does not know it, and the method is `quick()`: undecided, with no line.
5. Otherwise, with no outcome yet: `Got::Needs` with the lookup, the word as written and whether it is `must()`. With `Ok` for an outcome and a `View` that says `None`, which is a session that ended since: undecided, or `Got::Must`.

`member_named`, which looks a name up for an operator's list, is not touched: both kept lists compare by UUID.

LEFT is read before the list, as it is written first: `$ev.sender.owner in $groups` asks for the owner and then waits for the groups.

The filter task and `Handlers::fire` need no change. `fire` reads the filter at once and queues the event for the task only on `Got::Needs`; step 3 is where a ready list ends, so a filter on `$friends`, and one on `$groups` after the list has come, is read inside `fire`.

### The lines

The lines are those of `add-lazy-fields`, with the list as written for the word:

```
handler clubs: lookup of `$groups` failed: the grid did not answer within 5s
handler clubs: turned away request:group: `$groups.must()` is absent
```

`the grid did not answer` is `lookups::too_late()`, which reads well enough for a list that did not come. The line for a lookup without a session ends in `there is no session`.

### A handler written in Rust

`Act::Lookup(Lookup::Groups)` and `View::looked_up` work as for a name. `Found::Listed` tells the handler that the bot has the list; it then asks `View::member`. `View::friend` and `View::member` keep their `Option<bool>`.

## Risks / Trade-offs

- A handler with a test on `$groups` waits up to 5 seconds on an event right after a login, and its later events wait behind it → that is the change; `$groups.quick()` keeps today's reading, and the README's "Upgrading" says so. No other handler waits.
- A test on a kept list while there is no session writes a line where it wrote none → only an event that fires without a session reaches it (`session:lost`), and `quick()` is silent. The line is the same one a lazy field writes there.
- `ready()` says what was so as the event arrived, and the membership test beside it reads the list as it is → by design, and written in the README: `$groups.ready() == false` is "this event came before the list", not "the list is not there now".
- The list comes between 5 and 10 seconds after the event: the `group` commands would still wait, the lookup has failed → accepted for one time limit; the line names the limit.
- A stale `Ok` in the table after a quick login → the table forgets the two list lookups when the session ends, and step 5 reads the `View` in any case.

## Migration Plan

No data is migrated. A startup script with a test on `$groups` or `$friends` loads and enables as before; what changes is the first seconds after a login. To keep a test instant, write `.quick()` after the list. Rolling back is the old binary: it refuses a method after a list, so a script that uses one has to drop it.
