# Design

## Context

A variable is kept as a parameter of a handler or as a global, and the operator and an action change it with the same forms (`replace-lists-with-variables`, `add-variable-writes-and-parent`). A number in one can only be set. `docs/events.md` lists "a counter, which needs arithmetic, and a count of a list as a value" among what waits, and question 9 of that document keeps the language free of control flow and of expressions in an argument.

What the code has now:

- `Vars::write(place, name, change: Change)` in `crates/russel-handlers/src/scripted/vars.rs` carries out `Set`, `Add`, `Remove` and `Clear` on values that are already read (`Kept`). For a variable that is neither a list nor a set, every `Change` but `Set` is refused through `neither_list_nor_set`.
- `Vars::command` reads the operator's words into `Kept`s; its closure `each` refuses `add` and `remove` on a variable without an element.
- `Handlers::check_write` in `scripted.rs` checks a write of an action for `enable`: for a variable without an element it lets `WriteForm::Set` through and refuses the rest.
- `Handlers::step` makes a `Given` of each word of a write, written or a value, and `Handlers::kept(ty, given)` turns them into `Kept`s of the variable's type.
- `Word::Var { home, name, lower: bool }` is a variable as a value; `Word::variable` reads it and lets nothing follow the name but `lower()`.
- `events.rs` has `LOWER`, `METHODS` and `METHOD_NAMES`; `walk_to` types a path, with `lower()` as a last step after a `string`, and `Value::read` reads one, mapping the value at hand for `lower()`.
- A number does not fit the text of a message: `Type::fits` knows the same type and the members of a union.
- `Value::Int` is an `i64`, `Value::Float` an `f32`, `Value::Amount` a `u32`.

The user chose `add N` and `remove N` for the counter, over `sub` and over `incr`/`decr`, and `count()` on variables and on the lists an event carries, with the lists the bot keeps left out.

## Goals / Non-Goals

**Goals:**

- A number in a variable counted up and down by the operator and by an action, with a written number or a `$` value.
- How many values a list or a set holds as an `int`, readable wherever an `int` is.
- Both checked by `enable` as every other value and write is.
- No new form and no new reserved word.

**Non-Goals:**

- Arithmetic in a test or an argument (`$params.n + 1`, `$ev.amount * 2`).
- `count()` of `$friends`, `$groups` and `$nearby.avatars`, which are lazy; the length of a text.
- `add` and `remove` on a `duration`, a `time` or a `Vector`.
- A number in the text of a message; it waits with the casts.
- A counter for each avatar.
- Saving a counter over a restart.

## Decisions

### `add` and `remove` mean counting where the variable is a number

`Vars::write` decides by the variable's type: a list or a set as before; `int`, `float` and `amount` count; anything else is refused. A predicate on `Type`, `counts()`, names the three, so that `Vars::command`, `Vars::write` and `check_write` ask one place. `Change::Add` and `Change::Remove` stay as they are: for a number they carry one `Kept`, the step.

`neither_list_nor_set` becomes the error for a form a variable does not take, and says what the form is for: `add` and `remove` for a list, a set and a number, `clear` for a list and a set.

`remove` for taking away, as the user chose: the two forms that fill and empty a set are the two that raise and lower a number, and no name a variable might have is lost to a new form.

### The step has the variable's type

The step is one value of the variable's own type: an `int` is counted by an `int`, an `amount` by an `amount`, a `float` by a `float`. The operator's word is read with `events::read(ty, word)`, as `set` reads it, so `add 0.5` on an `int` and `add -5` on an `amount` are refused by the reader that refuses them for `set`. An action's `$` value has to fit by `Type::fits`, so `global paid add $ev.amount` on an `int` is refused by `enable`: there is no cast, and this change adds none.

An `int` takes a negative step, since an `int` is read with a minus; `add -1` and `remove 1` are the same. An `amount` has no negative, so only `remove` lowers one.

### What cannot be held is refused, not clipped

`i64::checked_add` and `checked_sub`, `u32::checked_add` and `checked_sub`, and for an `f32` the sum checked with `is_finite`. A result that fails has the command refused with the variable and its type named, and the value stays. An `amount` that would fall below nothing is not set to nothing: a budget that silently stops at zero hides that more was taken than there was, and an action can put `try` in front where it wants to go on.

### A number has to have a value to be counted on

`add` on a number that was never set is refused, naming `set`. Counting from nothing as from zero was considered: it would save one line of a script, and a handler that also reads the number would still need the line, since `enable` asks a variable that is read for a value. One rule for both is simpler to say.

For an action, `check_write` asks the number to have a value when it is counted on. There is no form that takes a value away again but `delete`, and `delete` is refused for a variable an enabled handler writes, so what `enable` saw holds for every firing.

### One value for the step, in an action too

`check_write`, for a variable that counts and a form that is `Add` or `Remove`: exactly one word; a written one is read as the type, a `$` value has to fit it. `Handlers::kept` already gives one `Kept` for one `Given` of a variable without an element; `Vars::write` takes the one `Kept` out as `Set` does and counts.

A write is one step of an action and nothing else runs between its read and its write, so two handlers that count on one global lose no step.

### `count()` in a path is a last step, as `lower()` is

`events::COUNT`, beside `LOWER`. `walk_to` gives `int` for it after a field whose type, read through `lazy`, is a list, and refuses it after anything else with the type named; nothing follows it. `Value::read` maps the value at hand: a `Value::List` to a `Value::Int` of its length, an absent value to an absent one. `is_lazy_method` leaves it out as it leaves `lower()` out, so a lazy list before it is read with the method written before `count()`, or as `get()` reads it. `METHOD_NAMES` names it, and the step reader of `Word::read` accepts it.

### `count()` after a variable

`Word::Var { home, name, lower: bool }` becomes `Word::Var { home, name, method: Option<VarMethod> }`, with `VarMethod::Lower` and `VarMethod::Count`: the two exclude each other, and a second `bool` would allow a state that cannot be written. `Word::variable` reads either after the name and refuses anything after that. `Word::ty` gives `int` for `Count` on a list or a set and an error naming the variable and its type for any other; `Word::get` gives the number of its values. The thirteen places that match `Word::Var` and the uses of `lower` follow the type.

A counted variable is a `Word::Var`, so `Handler::reads` finds it and the variable is held against `delete` and a change of type with no new code. `enable` asks a list or a set for no value, so it asks none here.

### The lists the bot keeps stay as they are

`$friends.count()` is read by `Listed::split` before anything else and refused with the words it has for every method that is none of `quick()`, `get()`, `must()` and `ready()`. A count of one of those lists has to say what it is while the list is not known, which is the lazy `int` the documents speak of; not in this change.

### What stays as it is

`set`, `clear`, `type`, `show` and `delete`; `add` and `remove` on a list and a set, answer and all; `VarForm` and what `control.rs` reads; the rule that a filter is read when the event arrives, which holds for a test on a counter as for one on a set; what is in use.

## Risks / Trade-offs

- [`remove 1` on a number reads less plainly than `sub 1`] → Chosen by the user for the sake of no new word; the README shows the pair side by side, and the answer `global seen = 4` says what happened.
- [A test on a counter is read when the event arrives, so `$params.n < 3` lets a fourth through when two events arrive before the first is counted] → The rule and its remedy are the ones of a set an action fills: said again where the pattern is shown, with the pause that keeps it exact.
- [A `float` counted many times drifts] → An `f32` is what a `float` is everywhere; a counter is an `int`, and the README says so.
- [`Word::Var` changes its shape in thirteen places] → No behaviour changes with it: one task makes the change and runs the tests that were there before anything reads `Count`.
- [The answer of `add` now depends on the variable's type: `added 1 value; it holds 3 values` for a list, `= 5` for a number] → Each is the answer the variable's kind already has, for `add` and for `set`.
- [`count()` could be taken for the length of a text] → Refused by `enable` with the type and what `count()` is for.

## Migration Plan

Nothing to convert: a command that was refused is now carried out, and nothing that was carried out changes. Rolling back is the old program; a script that counts stops it at `enable`.

## Open Questions

- Whether `add` on a number with no step should mean one. It is refused; `add 1` is short enough.
- Whether a count of the lists the bot keeps is worth the lazy `int`. `is empty` covers the question asked most, whether anyone is there.
