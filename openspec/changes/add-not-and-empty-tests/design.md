# Design

## Context

See `proposal.md` for the why. What is there today, in `crates/russel-handlers/src/scripted.rs`:

- **An expression as written** is `Expr`: `Test`, `And`, `Or`, `Bracket`. `Reader` reads the words of `filter expression`: terms joined by `or`, factors joined by `and`, a factor a bracket or a test of three words, or four with `not` or `is not`. `not` where a factor starts is refused with the text `NO_NOT`. `Display` gives the words back, and what it gives is read to the same `Expr`.
- **An expression as an enabled handler reads it** is `Reading`: `Test(Check)`, `All`, `Any`. `Handlers::check_expr` makes it at `enable`.
- **Reading a filter** is `filter_holds` over `entry_holds` over `test_holds`, each giving `Got<bool>`: `Is(bool)`, `Needs(Need)` for a lookup to wait for, or `Must(word)` for a `must()` that cannot give its value. `All` stops at the first part that is not `Is(true)`, `Any` at the first that is not `Is(false)`.
- **A test has two outcomes there, but three underneath.** `events::equal`, `events::order` and `events::within` give `Option`, as do `among` and `Handlers::member`: yes, no, or not decided. `decided`, `is_member`, `kept_list` and `Is::holds` fold "not decided" into `false`. `docs/objects.md` already says it: "each of the three says yes, no, or that it is not decided, and a test holds only on a yes or a no that its operator asks for".
- **`is`** has `enum Is { Null, Type(Type) }` on the right, read by `Is::read`, with the operators `FilterOp::Is` and `FilterOp::IsNot` of `russel-core`'s `control.rs`. The left side of every test is a `Word`, and `Word::read` refuses a list the bot keeps unless it ends with `ready()`.
- **A list the bot keeps** is `Listed::{Friends, Groups, Nearby}`, with a method in `ListSide`, and stands on the right of `in` and `not in` only. `kept_list` says what a membership test comes to before the elements are read: a lookup that failed, a list the bot knows, `quick()`, or a lookup to make. The elements are asked of `View` one at a time: `friend(uuid)`, `member(uuid)`, `nearby(uuid)`, each `Option<bool>`. Nothing tells how many there are.
- `View` (`russel-core`, `handler.rs`) is implemented by `Bot` (`bot.rs`), by the stand-in `Sight` of `handler.rs` for tests, and by `Counting` of `scripted/tests/comparisons.rs`.

The user chose two things before this was written: `not` leaves a part that is not decided as it is, and the test for empty is `is empty`, which reads a list the bot keeps too.

## Goals / Non-Goals

**Goals:**

- `not` that cannot open what a test keeps shut: an absent value passes no filter but through `is null`, written so.
- No expression that exists reads or waits differently.
- No lookup made for a part that cannot change the outcome, with `not` as without.
- `is empty` with the words and the checks `is null` has.

**Non-Goals:**

- A new operator in `FilterOp`, or a new form of the `handler` command.
- A count as a value of the language. `View` gives numbers; no `$` value reads them yet.
- `not` anywhere but in an expression.

## Decisions

### `not` is a factor of the reader, and a member of `Expr` and `Reading`

`Reader::factor` takes `not` or `!` and then one more factor: a bracket, a test, or another `not`. `Expr::Not(Box<Expr>)` holds what follows, and `Display` writes `not ` and it, so `not ( A or B )` and `not A` come back as they were written and `!` comes back as `not`, as `&&` comes back as `and`. `Reading::Not(Box<Reading>)` is what `check_expr` makes of it. `Expr::tests` goes through it, so `enable` checks the tests under a `not`, and an enabled handler names their lists, with no further code.

Binding before `and` falls out of the grammar: a factor is what `and` joins. Two in a row are read as written; refusing `not not` would need a rule and an error for something harmless.

The errors: where `not` is the last word, or the next word is `)`, `and`, `or` or one of their other spellings, "a test or a `(` is expected after `not`". A word that starts with `!` and is longer, where a factor starts, is refused as a bracket inside a word is: "`!` is a word of its own". Only there: on the right of an operator `!help` is a text someone compares with, and `!=` is an operator. The text `NO_NOT` goes.

*Not taken:* `not` only before a bracket. It would save explaining that `not A and B` is `( not A ) and B`, but `not $ev.kind == anim` is what one writes first, and every language with the word reads it so.

*Not taken:* `not` in `filter add`. `filter add` is one test, three words or four, which `control.rs` reads by counting; a leading `not` would make it five or six and put a second reader of `not` beside the expression's. `control.rs` gains one arm instead, for `filter add not ...` and `filter add ! ...`, whose error names `handler NAME filter expression`.

### A test gives one of three outcomes

`test_holds` gives `Got<Option<bool>>`: `Some(true)` holds, `Some(false)` does not, `None` is not decided. The folding into `false` moves up from the tests to the entry.

| Test | Not decided when |
|---|---|
| `==`, `!=` | `events::equal` gives `None`: an absent side, and what could not be compared after the name of an avatar was looked up |
| `<`, `<=`, `>`, `>=` | `events::order` gives `None`: an absent side, and a `float` that is no number, which has no place in the order |
| `contains`, `starts`, `ends` and their `not` forms, on a text | `events::within` gives `None`: an absent side, an empty text on the right |
| `contains`, `not contains` on a list of values | `among` gives `None` |
| `in`, `not in`, one value | `member_named` gives `None`, and where `kept_list` says today that the test does not hold |
| `in`, `not in`, a list of values on the left | no element decides it and one is not decided: for `in`, none is outside the list and one is not decided; for `not in`, none is inside and one is not decided |
| `is null`, `is not null` | never |
| `is TYPE`, `is not TYPE` | the value is absent |
| `is empty`, `is not empty` | the value is absent, or the list is one the bot keeps and does not know |

`decided` becomes a function to `Option<bool>` that asks the positive question and turns the answer for the negative operator, so that a pair such as `==` and `!=` cannot drift apart. `!=` on a `float` that is no number stays as it is, a yes: `equal` says no for it.

With a list of values on the left, `in` and `not in` are both decided "no" for a list of which one element is inside and one outside. That is why `not ( $ev.permissions not in dangerous )` says something no operator says: one of them is listed.

*Not taken:* two outcomes and `not` as the plain opposite. It is the hole `docs/events.md` describes, and the user ruled it out.

### What is asked of a part, so that nothing is read in vain

"A filter that waits" promises that a test whose outcome cannot change whether the filter holds is not read. With three outcomes that takes more than stopping at the first `false`: under `not ( A and B )` with `A` not decided, `B` still matters, since a "no" from `B` makes the `and` a "no" and the entry hold.

`entry_holds` therefore takes what is asked of the part: whether it holds, or whether it does not. An entry is asked whether it holds. `not` asks its part the other question. `and` and `or` ask their parts what they were asked.

| Asked | `and` stops at | `or` stops at |
|---|---|---|
| whether it holds | the first part that does not come out as holding (it cannot hold any more) | the first part that holds |
| whether it does not hold | the first part that does not hold | the first part that holds or is not decided (it cannot fail to hold any more) |

Where it stops, it gives that part's outcome. Where it does not, it gives "not decided" if a part was, and otherwise the outcome all parts share. Asked whether it holds, `and` and `or` stop exactly where `All` and `Any` stop today, so an expression without `not` reads the same tests and waits for the same lookups as before. `Needs` and `Must` go up unchanged from wherever they arise.

*Not taken:* reading every part under a `not`. Simpler by a parameter, and it would look up an owner or wait for `$groups` for nothing in `not ( $ev.sender in boxes or $ev.sender.person in banned )`.

### `empty` is a third word after `is`

`Is` gains `Empty`, and `Is::read` takes the word `empty`; its error lists `null`, `empty` and the four types. `FilterOp` is not touched, so `filter add LEFT is empty`, `LEFT is not empty`, `not is` and the expression's test of four words are read by what reads them for `null`.

At `enable`, `check_test` asks that the left side is a `string`, by `Handlers::fits` as a test on text asks it, which gives the error of a parameter without a type; or a list of values, `left.element()`. Anything else is refused, naming the type. Read against a value: a text with no character and a list with no element are empty, an absent value is not decided, and so is any other value, which `enable` has kept out.

`empty` after another operator is a word as before. The one error that changes is that of a list of values against `==` or `<`, which names the tests a list takes and now names `is empty` among them.

*Not taken:* a method `empty()` that gives a `bool`. It would stand in a pause key and an action too, where nothing asks for it, and `$ev.buttons.empty() == true` reads worse. *Not taken:* `count()`, the user's other option: a number out of a list the bot may have to wait for is a lazy `int`, which is more than this change.

### A list the bot keeps on the left, for this one test

The left side of a `Test` and of a `Check` becomes either a `Word` or a `ListSide` of a list the bot keeps. `Test::read` reads a list there only when the operator is `is` or `is not` and the right side is `empty`, with `Listed::read`, so the methods and their errors are those of the right of `in`; a list that ends with `ready()` stays the `bool` it is, a `Word`, which `enable` refuses as any value that is neither a text nor a list; a list the operator made is not read there, and `trusted is empty` stays "no value". For every other operator the left side is read by `Word::value` as before, whose error for a kept list says where such a list stands, now with the left of `is empty`.

Read against an event, the test goes the way of `kept_list`, which is taken apart so that both tests share it: a lookup that failed for the event is not made again; a list the bot knows is read; `quick()` does not wait; otherwise the lookup is needed; and `must()` turns the event away where the list does not come. Where the list is known, the test asks the count (next decision) and is decided. Like a membership test, it reads the list as it is when the test is read, not as it was when the event arrived: `ready()` is the value for that.

*Not taken:* `Word::Kept`, a kept list among the values. `Word` is what a pause key and every argument of an action are, and each of those would need to refuse it again.

### `View` tells how many

`View` gains `friend_count`, `group_count` and `nearby_count`, each `Option<usize>` with `None` exactly where `friend`, `member` and `nearby` give `None`. `Bot` answers them from where it answers those: the session's friends (`Friends::len`), the groups the commands keep once the grid has listed them (a count beside `Commands::member`), and `nearby_avatars()`, `Known` only. `Sight` and `Counting` answer from the sets they hold.

A number and not a yes or no: it costs the same, the three questions about one avatar or group cannot be turned into it, and a handler written in Rust may want it. Three methods and not one with an argument, since `View` has no type for "which list" and `Listed` belongs to the scripted handlers.

### What stays as it is

- `FilterOp`, `HandlerForm` and the words of `filter add`, but for the one new error.
- `scripted/rules.rs`: the short forms of `perms` and `autoreply` write tests and expressions without `not` and compare entries as written; a new member of `Expr` changes neither.
- A pause key and an action: an expression is no value, and `is` is for a filter only.
- `events.rs`, `russel-protocol`, the web interface and the XMPP gateway.

## Risks / Trade-offs

- [An operator expects `not ( X in banned )` to let through what has no avatar behind it] → It does not, by decision. The README says so beside the example that does it on purpose, `$ev.sender.person is null or not ( $ev.sender.person in banned )`.
- [`not A and B` read as `not ( A and B )`] → `show` gives the entry as written, the README states the binding, and a bracket is always available.
- [The refactoring of the outcomes changes an existing filter] → Every test of `scripted/tests/expressions.rs`, `is.rs`, `comparisons.rs`, `lists.rs`, `lazy_lists.rs` and `nearby.rs` passes unchanged but for the one that expects `NO_NOT`; task 2.1 asks for that before `not` is read at all.
- [A handler for `timer` with `$nearby.avatars is empty` writes a line of a failed lookup for every event while RLV hides the list or there is no session] → As a test with `in` does. The README gives the test with `quick()` for a timer.
- [`View` gains three methods without a default] → Its three implementations are in the workspace. A default of `None` would hide a forgotten one.

## Migration Plan

Nothing to migrate. An expression that was accepted is read as before; one that begins a part with `not` or `!` was refused and is now read.

## Open Questions

- A count of a list and the length of a text as values, `count()`: `View` has the numbers for the lists the bot keeps, and the language has no lazy `int` yet.
- `is empty` on a list the operator made. It would be the first bare name on the left of a test; no handler can change such a list, so nothing asks for it yet.
