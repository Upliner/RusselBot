# Design

## Context

A filter test of a scripted handler is read in three places.

- `control.rs` splits `handler NAME filter add LEFT OP RIGHT` into `HandlerForm::FilterAdd { left, op, right }`. `FilterOp` has `Eq`, `Ne`, `In` and `NotIn`; `not in` is two words, so the form has five or six.
- `scripted.rs` keeps it as a `Test { left: Word, op, right: Right }`. A `Word` is `Literal`, `Ev(path)` or `Param(name)`. `Handlers::check`, which `enable` runs, turns each test into a `Check` whose right side is `Against::Written(Value)`, `Against::Value(Word)` or `Against::List(Listed)`, and refuses what does not fit its types.
- `Handlers::fire` evaluates the checks when an event arrives: `events::equal` for `==` and `!=`, `is_member` for the lists. Both give "not decided" for an absent value, and then the test does not hold.

`events.rs` has the types (`Type`), the values (`Value`), `equal`, and `read`, which reads a written word as a type. `Type::comparable` says what `==` takes on its left, and leaves the unions `Sender` and `Owner` out. `Type::parameter` gives a parameter one of six types.

A handler asks the bot through `handler::View`, which `Bot` implements and `handler::testing::Sight` stands in for. The bot's own UUID comes with the login (`login::Outcome::Success`), and its name is `first_name` and `last_name` of the config.

Of the types that have an order, the events of the `handler` command carry an `int` (`number` of a request), an `amount` (`fee`) and a `time` (`time`, `sent_at`). No event carries a `duration`; a parameter can.

## Goals / Non-Goals

**Goals:**

- The operators of `docs/events.md`, "Filters", that are not built: `<`, `<=`, `>`, `>=`, and `contains`, `starts`, `ends` with their `not` forms.
- `$me`, as `docs/objects.md` decides it, with the fields an `Avatar` has today.
- The two tests the plan gives as the use of `$me`, `$ev.sender != $me` and `$ev.sender.owner == $me`, can be written as they stand there.
- Every handler that enables today enables still and acts as before.

**Non-Goals:**

- `float` and `channel`. No event of the `handler` command carries one, and each comes with the event that does (`state`, `dialog`).
- Casts. An `int` is not compared with an `amount`, and no number with a text.
- Case-insensitive text, patterns, a test for presence, `filter expression`.
- `$me.state`, `$me.online`, `$nearby`.
- Anything an action can do. The commands of an action stay `im`, `accept`, `decline` and the two `handler` forms.

## Decisions

### The operators are one flat enum, with a kind

`FilterOp` gets `Lt`, `Le`, `Gt`, `Ge`, `Contains`, `Starts`, `Ends`, `NotContains`, `NotStarts` and `NotEnds`, and a function that says which of four kinds an operator is: equality, membership, order or text. `membership()` stays as a reading of it. `name()` gives the operator as it is written, `not contains` as two words, so that `handler NAME show` and the answer to `filter add` show a test as it was added.

`control.rs` reads the five-word form for an operator of one word and the six-word form for `not` before `in`, `contains`, `starts` or `ends`. The two cannot be mixed up: a right side that is the word `not` makes five words. `FilterOp::NAMES` and the usage text of `filter add` list all fourteen.

Alternative considered: `Text(Place, bool)` and `Order(Ordering, bool)` as two variants with data. It saves six names and costs a match in every place that only wants the operator's name. The flat enum keeps `control.rs` a table.

### Order and text live beside `equal`

`events.rs` gets `Type::ordered` (`Int`, `Amount`, `Duration`, `Time`), `order(left, right) -> Option<Ordering>`, and `within(text, part, place) -> Option<bool>` for the three places of a text test. Each gives `None` for an absent side, as `equal` does, and `order` for two values of different variants too, which `enable` has already refused. `within` gives `None` when `part` is empty. So every operator has the same three answers, and `fire` holds a test only on `Some` of what the operator asks for. That is what makes `not contains` on an absent text fail closed without a case of its own.

`float` and `channel` join `ordered` when they exist; nothing else has to change for them.

### What `enable` checks

`Handlers::check` goes by the operator's kind.

- **Order.** The left side's type has an order; otherwise the error names the type and the four that have one. A list of values on the left gets the error it gets under `==`. A written right side is read by `events::read` as the left side's type, which already refuses a `time` with the words that it is compared with another `$` value only. A `$` value on the right has exactly the left side's type.
- **Text.** The left side is a `string`, and a `$` value on the right is one too. A parameter of the type `any` is none: `any` fits nothing, here as in an action. A written right side is taken as it is.
- **Equality.** As today, and one case more: the left side is a union (`Sender`, `Owner`) and the right side is a `$` value whose type is a member of it (`Type::fits`). `events::equal` needs no change for it: a value of a union is a record of its member's type, and two records are equal only when they are of one type and one UUID. A union against a written word keeps today's errors, since a word cannot be read as a union.

The reverse, a member on the left and a union on the right, stays refused: one way to write the test is enough.

### An empty text on the right

A written empty right side is refused by `filter add`, by the operator alone, before any type is known. A `$` value can still be empty when an event arrives: a `string` parameter set to `""`, or a text field of an event. `within` gives `None` then, so the test does not hold, with `not` or without.

Alternative considered: refusing an empty parameter at `enable`. A parameter's value may be set while the handler is enabled, so the check would have to be made at `param set` as well and would still miss a field of the event.

### `$me` is a third root of a value

`Word` gets `Me(path)`, read from `$me` and `$me.FIELD...` as `Ev` is from `$ev`. Its type is `Avatar` and a path is resolved over an `Avatar`'s fields, with the walk `EventDef::resolve` does today, which becomes a function from a type and a path that both use. `$me.online` is refused there as a field an `Avatar` does not have.

`handler::View` gets `me() -> Option<events::Avatar>`. `Bot` keeps the UUID of the last successful login in a field of its own and answers with it, the config's `first_name` and `last_name` joined by a space as `name`, and the display name where the bot has looked its own avatar up. Before the first login it answers `None`. A session that ends leaves the field as it is. `Sight` gets a field for it.

`Handlers::fire` asks once for each event and keeps the value in the `Fired` it queues, beside the record. The tests read it at once, and the pause key and the action read it when the firing's turn comes: all three see the avatar as it was when the event arrived, as they see the event. `None` is `Value::Absent`, so a test does not hold and an action that reads it is given up, by the rules for an absent value.

`$me` may stand on either side of a test and in an action wherever a value may. No rule keeps it off the left side or out of a pause key: such a test is constant and harmless, and one rule for all roots is easier to say than three.

Alternative considered: a field `me` in the event's record. It would make `$ev.me` a name of every event and would have to be kept out of `handler show` and of the family rows.

### A parameter may be an `amount`

`Type::parameter` takes `amount` as a seventh name. `events::read` reads one already, for the right side of `$ev.fee == 0` and for a list. Without it the only `$` value of the type `amount` is `$ev.fee` itself, and "a `$` value of the same type" on the right of `<=` would have no use.

### What is told to the operator

The README gets the operators in the table of "Filters", `$me` beside `$ev` and `$params`, and the plan's caution on text: a test on text chooses among messages and not among senders, so a handler that acts on a text wants a test on the sender beside it. `docs/events.md` and `docs/objects.md` move "Order and text" and `$me` to what is built.

## Risks / Trade-offs

- **A text makes an instant message a trigger.** Anyone who can message the avatar can fire a handler whose only test is on `$ev.text`. → What it can cause is bounded by what an action may do (`im`, `accept`, `decline`), by RLV, and by the rate limit; the README says to pair it with a test on the sender.
- **`im $me ...` sends the bot a message from itself.** → `im "First Last"` with the bot's own name can do that today. If the grid delivers it, it is an `im:avatar` like any other, and the rate limit ends a loop. No rule is added for it.
- **`$me.name` is the config's spelling.** The grid's legacy name may differ in case. → `$me` is compared by UUID, and an avatar written by name is compared as `names::full_name` reads both. Only a text test on `$me.name` sees the difference.
- **There is little to compare yet.** `fee` is the one number of an event with a use, and `accept $ev` never pays. → The operators are the groundwork for `money`, `state` and `distance`; today they serve `decline` and handlers that tell someone.
- **A scenario cannot be dropped in a delta.** "Operator of a later change" of "Filter tests" used `contains` as its example. → It keeps its title with `matches` in its body, which stays true: patterns wait.
- **More ways for a test not to hold silently.** A `not` form on an absent text, an empty value on the right, `$me` before the first login. → All follow the one rule that is there already: what cannot be decided does not hold, and writes nothing.

## Migration Plan

Nothing is saved and nothing is renamed. A startup script written for the current build runs unchanged.

## Open Questions

- Should `$me.name` be the grid's spelling of the name once the bot has looked its own avatar up? The design takes the config's, which is there before any lookup.
