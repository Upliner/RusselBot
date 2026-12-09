# Design

## Context

See `proposal.md` for why. What the code has now:

- **A line is split before any value is read.** `control::split` in `crates/russel-core/src/control.rs` turns a line into arguments at blanks and takes the double quotes away. The startup script (`startup::read`), the action of a handler given as one script (`Handlers::read_action`), the XMPP control contact (`gateway.rs`) and the web console (`russel-web/src/lib.rs`) all go through it. `rslbot ctl` does not: it sends the arguments the shell made. `startup::ends_quoted` walks a line with the same quote rules to tell whether a command goes on in the next line.
- **A value is one argument, read by `Word::read`** in `crates/russel-handlers/src/scripted.rs`. `Word` is `Literal`, `Ev(Vec<String>)`, `Me(Vec<String>)`, `Var { home, name, method: Option<VarMethod> }` or `Ready(Listed)`. A path is a list of strings: a field's name, one of `quick()`, `get()`, `must()`, `ready()`, `lower()`, `count()`, or `zone(ZONE)` with the zone inside the string. `path_steps` splits it at each `.` outside brackets. `Word::variable` is a second reader for the three roots of a variable, with nothing after the name but `lower()` or `count()`.
- **A list the bot keeps is read apart**, by `Listed::split` and `Listed::read`, before `Word::read` looks at the text.
- **A path is typed and read in `crates/russel-core/src/events.rs`**: `resolve`, `own` and `walk_to` give its type from `&[String]`, with `is_method`, `zone_of`, `LOWER` and `COUNT` telling the steps apart by their text; `Value::read` walks the same strings at a firing, and `Value::at` does for a handler written in Rust, which reads fields only (`placement/book.rs` alone calls it some fifty times).
- **A type has a name and is read from one**: `Type::name`, and `Type::variable` for the type of a variable. `events::read(ty, word)` reads a word written out as a type, and `Value::show` writes a value as `handler NAME show` and the operator log give it.
- **`Value::Int` is an `i64`, `Value::Float` an `f32`, `Value::Amount` a `u32`** up to `payments::MAX_AMOUNT`.
- **`Type::fits` knows the same type and the members of a union**, so a number fits no text and an `int` no `float`: `say Received $ev.amount` is refused by `enable`.

Decided with the user before this change: `into<T>()` follows a `$` value only; a call with arguments is written in braces, bash-style, at least for now; the casts of this change are those that need no lookup. The changes planned on top of this one (`$grid.avatars.by_name(...)`, `find(FIELD, VALUE)` on a list, `into<Avatar>()` as a `lazy<Avatar>`) are what the shape below is chosen for.

## Goals / Non-Goals

**Goals:**

- One reader for a value, whatever its root, with typed steps in place of strings told apart by their text.
- A place in the line where a value may hold blanks, quotes and commas, found by the splitter without knowing which command it splits.
- A table of methods that says what each takes, so that the next method with an argument is a row and not a new reader.
- Casts typed by `enable` as every other value is, reading and failing as an absent value does.
- Everything written today reads, is typed, is shown and behaves as before.

**Non-Goals:**

- Reading an argument that is a value at a firing. No method takes one yet, so nothing could exercise it: the reader keeps such an argument in the tree and the method's row refuses it. The change that adds the first such method (`find`) builds the reading, with the lookups an argument may need.
- A value inside the text of an argument (`"Hello ${ev.sender.name}"`). The braces are chosen so that this can come later; nothing of it is built.
- Any cast that waits, and any new root.
- A way to write a word that starts with `${` in a handler's command. There is none for a word that starts with `$` and a letter today either.

## Decisions

### The braces are found by the splitter, and only at the start of an argument

`control::split` gets one new state. Where an argument starts with `${` outside double quotes, everything up to the first `}` that is not between double quotes is copied as it is written, quotes and backslashes included; the argument then goes on to the next blank as any other. Between `${` and `}` a double quote opens and closes as everywhere, with `\"` and `\\` inside it, so a `}` in a quoted argument does not close the value.

If no such `}` comes before the end of the line, the splitter goes back and reads `${` as two ordinary characters. A `${` in the middle of an argument and one between double quotes are not looked at.

Why here: the four ways a line comes in share this one function, and it runs before anyone knows whether the line is `say` or `handler ... filter add`. A reader of values that came after it could not get the quotes back.

Why fall back and not refuse: the control contact and the console are also where an operator types chat. `say the price is ${5 or so` is text today and stays text; an error would be a new way for a plain `say` to fail. A handler's command still refuses it, in `Word::read`, where a `${` that is no value is an error as a `$name` that is none is.

Alternatives not taken:

- **Follow the brackets of any word that starts with `$`**, with no braces. It needs no new syntax, but `say $ev.text (really)` and a `$5(a b)` in chat sit too close to it, and it gives no place for a value inside text later. Accepting the bare form later breaks nothing; taking the braces away later would.
- **A splitter of its own for the commands of a handler.** `handler NAME action` takes a whole script as one argument and `filter expression` takes words, so two splitters would have to agree on everything but the braces.
- **Nested braces.** No value needs a `}` outside quotes; the first one closes.

`startup::ends_quoted` needs no change: it counts double quotes, and between the braces they open and close as outside. A test pins the two together.

What this changes for a command given outright: the blanks and quotes between `${` and `}` are kept, so `say ${a  "b"}` says `${a  "b"}` where it said `${a b}`. Nothing else.

### One reader, two ways in

`Word::read` gets a reader that takes the text of a value without its `$` and gives a root and its steps. It is entered:

- **bare**, for an argument that starts with `$` and a letter: the text after the `$`, with the rules of today: no blank, and no argument but that of `zone()`;
- **braced**, for an argument that starts with `${`: the text between the braces, which must end the argument, with blanks allowed around an argument of a method.

The braced form is taken off first, also for a list the bot keeps: `Listed::split`, `Listed::read` and `Word::variable` see the value as if it had been written bare, or become entries of the one reader. Which of the two is the implementer's choice; the errors they give today stay.

Inside brackets the reader splits at commas outside double quotes, trims blanks, and makes of each argument a value (it starts with `$`; read by the same reader, bare) or a word written out (quotes taken away, with `\"` and `\\`).

Why one reader: `Word::variable` exists because a variable took other steps than a path of `$ev`. With `into<T>()` after every root that difference is gone, and a third reader for the braced form would have to repeat both.

### Typed steps in `russel-core`

`events.rs` gets a step as a type, in place of a string that `is_method`, `zone_of` and comparisons with `LOWER` and `COUNT` take apart again:

- a field, by name;
- a method of a lazy value: `quick()`, `get()`, `must()`, `ready()`;
- `lower()`, `count()`;
- `zone`, with its zone as read;
- `into`, with its `Type`.

`resolve`, `own`, `walk_to`, `EventDef::resolve`, `EventDef::narrowed_from` and `Value::read` take steps. `Word::Ev`, `Word::Me` and `Word::Var` hold them, and `Word::Var` takes the same list as the other two, so `VarMethod` goes. What may follow a variable is then said by the type of the path, not by the reader; the one rule the reader keeps is that a field after a variable is refused when it is written, with the error of today and `into<T>()` added to it.

`Value::at` keeps taking field names, for the handlers written in Rust: they read fields and nothing else, and fifty call sites gain nothing from a step type.

Why now, when a string would still do for `into<int>()`: the next methods carry arguments that are values, which no string can hold. Changing the type while every step still has a string form lets the existing tests show that nothing moved.

Alternative not taken: `into<T>()` as one more string step, as `zone(ZONE)` is. It is the smaller change, and the one after it would then change the path's type and add a method in one go.

### A table of methods

Each method has a row: its name, what it takes between its brackets, and whether it needs braces. Today's rows take nothing, but for `zone`, which takes one word written out and may be written bare. The reader checks the count and the kind of each argument against the row and gives the errors of "Arguments of a method"; `zone` keeps its own errors for no zone, a value as the zone and a zone that is none (`zones::ZONE_FORMS`).

`into` is no row: its type stands between `<` and `>`, not between the brackets, and the reader takes `into<T>()` as a step of its own. `into()`, `into<T>` without brackets and `into<T>(x)` are refused when they are written.

A row says "a word written out" or "a value of this type". The second kind has no user yet; the reader builds the argument and the row refuses it, with the method's own error.

### The type in `into<T>()`

T is read by name, as `Type::name` gives it: any type with a name is taken when the value is written, and a name that is none is refused there, listing the types a cast goes to. Whether there is a cast from the value's type to T is asked by `enable`, since the value's type depends on the handler's event and on the type of a variable.

Not `Type::variable`: it would refuse `Avatar` only by accident of what a variable may be, and the error for `into<Avatar>()` should be the one that names both types and the casts there are, which the later changes then lift.

### The casts are one table in `events.rs`

Two functions over the same pairs, as `lower_of` and `Value::lower` are for `lower()`: one from two types to the result's type or the error, one from a value and a type to a value.

| From | To | How |
|---|---|---|
| `int` | `float` | the nearest `f32` |
| `float` | `int` | towards zero; null for a number that is none and for one beyond an `i64` |
| `amount` | `int` | always |
| `int` | `amount` | null below 0 and above `MAX_AMOUNT` |
| `int`, `float`, `amount`, `uuid`, `duration` | `string` | `Value::show` |
| `string` | `int`, `float`, `uuid` | `events::read`; null where it refuses |

A lazy value is read first, as `get()` reads it, by the walk that is there for `lower()`: `into` maps the value at hand. A value that is absent stays absent.

**A `float` with a fraction gives the whole number towards zero**, the open point of the proposal. Null was the other choice. A height, a distance and a coordinate nearly always have a fraction, so null would make the cast useless for the one thing it is for, a number to say or to count with. It is also what the cast of a `float` to an `integer` does in LSL, which the people who write handlers know. A `floor()` or a `round()` can come as methods of a `float` when someone needs the other answers.

**An `int` gives the nearest `float`**, exact or not. An `f32` holds whole numbers exactly up to 16777216; past that the value is rounded. No handler has an `int` of that size but a counter left running for years, and a null there would surprise more than a rounded number.

**As text, a value is what `show` writes.** One form for a value in the log, in `show` and in a message, and no second formatter. A `float` is then written by Rust's shortest form that reads back as the same `f32` (`100.5`, `25`), not rounded to a coordinate as a `Location` is.

**From text, a value is read as a word written out is.** `events::read` already says what an `int`, a `float` and a `uuid` look like, with its strictness (`1e3`, a blank and `5 apples` are no number). A second, looser reader would make `$ev.text.into<int>()` and `global n set WORD` disagree.

**A type into itself is refused.** It would cost nothing to let through, but it is always a mistake today: the value already fits wherever the cast's result would. If a later change lets the type be left out, it can let the cast to the same type through then.

### What follows what

The walk types a path step by step, so the rule is one line: `into<T>()` continues the path with a value of the type T. `lower()` and `count()` stop being last steps for `into` alone, and the field of a `localtime` too; every other step after them is refused as today, with `into<T>()` named in the error. `ready()` gives a `bool`, from which there is no cast, so nothing follows it still.

### How a value is shown

`Display` of a `Word` writes the bare form. Every value of this change has one: a zone has no blank and no comma, and `into<T>()` has nothing between its brackets. So `show` never writes braces yet, and a value written in braces comes back without them. The first method whose arguments need braces makes `Display` write them, with the arguments quoted as `quote` does.

## Risks / Trade-offs

- **A handler's command that starts an argument with `${` on purpose is refused now** → It could only have been text for `say`, `im` and the like. The error names the argument and says what a value is; `docs/test-rig.md` and the README say so where `$` is explained.
- **The typed step touches every place that builds a path, tests included** → It is done first and alone (see `tasks.md`), with the test count before and after as the check, and `Value::at` left as it is so that `placement/` does not move.
- **Errors that list the methods change their text** (`METHOD_NAMES`, "nothing follows a parameter or a global but ...") → The tests that pin those texts are found before the change and updated with it.
- **`rslbot ctl` needs quotes around `into<T>()`**: the shell reads `<` and `>` as redirections and `(` as its own. It already needs them around every `$` value and around `'set<Avatar>'` → The README says it beside the first example.
- **The splitter's fallback hides a forgotten `}` in a plain command** → Only where the text was valid before. In a handler's command the missing brace is an error.
- **A text cast to a number is whatever a stranger sent** → The cast is written out, never implied: `enable` still refuses `$ev.text` where an `int` is asked for. What a handler does with the number is the operator's choice, as with `$ev.text` in `say`.
- **`show` and `into<string>()` now share a form** → A change to how a value is shown changes what handlers say. The cast's tests pin the forms of the five types.

## Migration Plan

No data is kept in the old form: handlers are set up by the startup script each time. A script written before this change reads as before, unless a command of a handler starts an argument with `${`, which is then refused when the script runs, in the operator log with the line's number. Rolling back is the previous build.

## Open Questions

- Whether a call with arguments may one day be written without braces. Nothing here depends on it.
