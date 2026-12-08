# Design

## Context

Two things hold what the operator gives a handler to read, and they were built in two changes with nothing in common.

- A **parameter** is a `Param { name, ty, value: Option<Value> }` in `Handler::params` (`russel-handlers/src/scripted.rs`). `param add PARAM [TYPE]` makes it, with one of the eight types of `Type::PARAMETERS`, `any` when the type is left out; `param set` reads the words, joined, as the type. `Word::Param { name, lower }` reads it, wherever a value may stand. `enable` asks every parameter for a value, read or not, and `param add` is refused on an enabled handler.
- A **list** is a `List { name, ty, values, written }` in `scripted/lists.rs`, kept in `Handlers::lists`. The `list` command (`ListRequest` and `ListForm` in `russel-core/src/control.rs`) makes and changes it at any time. Its type is the type of its elements, one of 21, `any` until `type` sets one; `add` drops a value the list holds. A test names it by a bare word on the right of `in` (`Listed::Named`), and nothing else can read it. `delete`, and a `type` that changes the type, are refused while an enabled handler has a test on it (`Test::named_list`).

The auto-accept rules (`scripted/rules.rs`) are a short form over both: a handler `accept-KIND` and up to six lists for a kind, `accept-KIND`, `accept-KIND-objects`, `except-KIND` and so on, which the rule reads back to answer `perms status`.

The types are `Type` of `russel-core/src/events.rs`, a `Copy` enum with `List(&'static Type)`, whose `name()` knows `list<RequestKind>` and `list<string>` only: the two lists an event carries. A `Vector` has no written form. `control::split` takes `<` and `>` as any character, so `set<Avatar>` is one word in a startup script; a shell needs it in quotes.

The second change of the pair lets an action write a variable and adds `this`, `parent` and `$parent.params.NAME`. This one is laid out so that it adds to it and takes nothing back.

## Goals / Non-Goals

**Goals:**

- One thing, a variable, with one set of forms, kept in a handler or globally, and read the same way from both.
- A handler with a list of its own, and a text or a number that several handlers share.
- `set<T>` beside `list<T>`.
- Every reference to a global written out: `$globals.NAME`.
- A parameter changed while its handler is enabled.
- The auto-accept rules with nothing global.

**Non-Goals:**

- An action that writes a variable; `this` and `parent`; `$parent.params.NAME`. They are the next change.
- A field after a variable, a `Location` or a `time` as a variable's type, a count of a list, variables saved over a restart.
- The old forms kept working beside the new.
- Anything of the lists the bot keeps, `$friends`, `$groups` and `$nearby.avatars`, but one sentence of their requirement.

## Decisions

### One type for both, and one function for the forms

`scripted/lists.rs` becomes `scripted/vars.rs`: a `Var { name, ty, value, written }` and `Vars`, the variables of one place in the order they were made. `Handler::params` is a `Vars`, and `Handlers::globals` is a `Vars` where `Handlers::lists` was. One function carries out a form on a `Vars`; it is given how the place is said in an answer and an error (`handler greet param message`, `global greeting`) and a function that names an enabled handler that reads a variable, and knows nothing else of where it is. That the two "work exactly the same way" is then not something to test twice but something that cannot differ.

`value` is `Option<Value>`: `None` for a variable that was never set, `Some(Value::List(..))` from the start for a list or a set. A set is a `Value::List` like a list: what differs is `add` and `set`, which drop what is held, and nothing that reads.

The alternative was to keep `Param` and `List` and give each the other's forms. They would have drifted again with the next form.

### The forms are read once, in `control.rs`

`VarForm` (`Type`, `Set`, `Add`, `Remove`, `Clear`, `Show`, `Delete`) is read by one function from the words after the name. `HandlerForm::Param { param, form }` and `HandlerForm::Params` take the place of `ParamAdd` and `ParamSet`; `Request::Global(GlobalRequest)` takes the place of `Request::List`, with `changes()` as `ListRequest` has it; `startup.rs` counts `global` among the setting commands.

`set` keeps its words apart, since a list reads each as one value; a variable that is no list joins them with single spaces, as `param set` did. A name that is the word of a form is refused before anything else, so that `handler greet param add message string` and `param set message Away`, the old order, are answered with what to write. The word `list` stays known to `Request::decode`, and decodes to an error that names `global` and `handler NAME param`: a startup script written for the lists stops at its first such line with that text, where an unknown command would say only that.

### `Type::Set`, and names for every list and set

`Type::Set(&'static Type)` beside `List`. `element()` answers for both, so everything that reads a list of values reads a set. `name()` returns `&'static str`, so the names `list<T>` and `set<T>` are written out for every T an element may be, in one table that is also what reads a type from a word and what an error lists. The 21 types of `lists.rs`, less `any` and with `float`, are the element types, and those and `Vector` the types of a variable that is no list.

`any` goes. It was the type of a parameter without one and of a list made by `add`, and `enable` refused both: a state that existed to be refused. A variable is now made by `type` alone, and `set` and `add` on a name that names nothing say so.

### A variable's type changes only while it holds nothing

A list could change type while empty. The same rule serves a variable that is no list: it changes type until it is first set, and after that `delete` and `type` make another. There is no form that takes a value away again, so a variable that an enabled handler reads cannot lose its value under it: `enable` checked that it has one, `delete` is refused, `clear` is for a list or a set, and `set` gives another.

### A position is written as three numbers

`events::read` for `Type::Vector` splits its word at spaces and reads three `float`s. Only `set` hands it more than one word, joined; nowhere else is a `Vector` written, and `tp X Y Z` goes on reading its own three words. A list or a set of positions is refused: an element is one word, and nothing compares two positions, so `in` and `remove` would have no meaning.

### `$globals.NAME`, and a variable on the right of `in`

`Word::Param { name, lower }` becomes `Word::Var { home, name, lower }` with `home` either the handler's parameters or the globals, and `Listed::Named(String)` becomes `Listed::Var { home, name }`. `Word::ty`, `value_in` and `get` take the two `Vars` where they took `&[Param]`.

On the right of `in`, `Listed::read` takes `$params.NAME` and `$globals.NAME`; a bare word is refused there, when the test is written, with both forms in the error. Reading a global through a bare name, or `$params.NAME` falling back to a global, was not taken: a name then means one thing or another by what else exists, and the operator asked for every reference to a global to be written out.

A variable that is a list or a set has the type `List(T)` or `Set(T)`, so on the left of `in`, of `contains` and of `is empty` it goes through the code that reads `$ev.kinds` there, with no branch of its own. As an argument and as a pause key its type fits nothing, and `enable` says so as it does for `$ev.kinds`.

Nothing follows a variable but `lower()`. A path after it (`$params.spot.x`, `$params.boss.name`) would have to answer what the fields of an avatar kept by name are; it waits.

### What `enable` asks, and what is refused while a handler is enabled

`Handler::reads(home, name)` walks every word of the handler: both sides of every test, the pause key, the action. It takes the place of `Test::named_list`, which knew the right of `in` only. `enable` checks, for each variable so read, that it exists, that it has a value where it is no list, and that its type fits where it stands. `delete`, and a `type` that would change the type, ask `reads` of every enabled handler: for a parameter, of its own handler; for a global, of all.

So a parameter that nothing reads no longer holds `enable` back, and one can be made on an enabled handler, where it is certainly read by nothing. `Handler::open` is no longer asked by any form of `param`.

### An avatar in a variable is a name or a UUID, as it was in a list

`events::read(Type::Avatar, ..)` gives a `Value::Name` for a name and an avatar with a UUID otherwise, and keeps doing so. In a test, a `Value::Name` from a variable is compared as one written on the right of `==` is (`Handlers::named`). In a command, the closure `named` of `Handlers::request` hands a written word on as it is and a value by its UUID; it gains the case of a `Value::Name`, handed on as the name. A pause key cannot take it: `events::key` has none for a name, and `enable` refuses an `Avatar` variable there and in `pause start` rather than have a key that exists or not by how the avatar was written.

### The rules keep their sets in their handler

`rules.rs` names a parameter where it named a list: `avatars`, `objects`, `groups`, `experiences`, with `except_` in front for the exceptions, and in `accept-script`, which four kinds share, with the kind in front of that (`anim_avatars`, `anim_except_objects`). The filter entries read `$params.NAME`. A handler is made with all its parameters at once, exceptions too: an empty set costs nothing, and `handler accept-tp param` then shows the whole rule. The entry on a set of exceptions is still there only while the set holds something.

What changes with it: a rule's entries go with its handler. `handler accept-tp delete` was followed by `perms status` saying `(off: accept-tp)` and a `perms autoaccept` bringing the old entries back; now the rule is empty. The roll-back of `write_rule` copies the handlers' parameters where it copied `Handlers::lists`. `perms status` drops `or gone` from when it says `off`.

Globals named `accept_tp` were the other way. They keep the rule alive past its handler, and they are what the operator asked to avoid: a list one handler reads, kept where all can.

### What stays as it is

The lists the bot keeps and everything lazy about them. The config's `[perms]` and `[autoreply]` tables. `Handlers::param`, which `autoreply status` reads. The words of every answer that does not name a list. Whether a test waits, holds or is not decided.

## Risks / Trade-offs

- [Every startup script with a list, a parameter or `perms`-made list names stops the bot at its first such line] → Each of the three old forms is answered with the new one: `list` names `global`, `param add` and `param set` say that the name comes first, and a bare word after `in` names `$params.` and `$globals.`. The README has the table.
- [The tests: about thirty files, most of them in `scripted/tests/` and `bot_tests/`, write `param add`, `param set`, `list` or a bare list name] → One task rewrites them and nothing else, before any new test is added, and compares the number of tests with the count taken first.
- [`list<T>` now keeps a value twice, and a script that relied on a list dropping it would] → No script can: the `list` command is gone, and what it made is a `set<T>` in the table of old and new.
- [`set<Avatar>` in a shell is a redirection] → The README and every error that names a type in a command show it in quotes for `rslbot ctl`, and without in a startup script.
- [A rule's entries are deleted with its handler] → Said in the README where the rules' handlers are described; the config's rules come back at the next start as before.
- [`accept-script` has sixteen parameters] → `handler accept-script show` lists them; those that hold nothing are one short line each.
- [A parameter changed while a firing sleeps is read changed by the commands after the sleep] → That is the rule for a list already, and for `param set`; it is said in `variables` and tested.

## Migration Plan

Nothing is saved, so there is nothing to convert at a start; a startup script is rewritten by hand:

| Before | Now |
|---|---|
| `handler H param add P TYPE` | `handler H param P type TYPE` |
| `handler H param add P` | the same with the type it needs; there is no `any` |
| `handler H param set P VALUE...` | `handler H param P set VALUE...` |
| `list L type TYPE`, read by one handler | `handler H param L type set<TYPE>` |
| `list L type TYPE`, read by several | `global L type set<TYPE>` |
| `list L add ...`, `remove ...`, `clear`, `show`, `delete` | the same after `handler H param L` or `global L` |
| `list` | `global`, and `handler H param` |
| `... in L` | `... in $params.L` or `... in $globals.L` |
| a list named with `-` | the name with `_` |
| `list accept-tp add "Jane Doe"` | `handler accept-tp param avatars add "Jane Doe"`, or `perms autoaccept tp "Jane Doe"` as before |

Rolling back is the old program with the old script.

## Open Questions

- Whether `handler NAME show` should give a set of many elements in full or as a count; it gives them in full, as it gives a value, until one is long enough to matter.
- Whether variables should be saved. The auto-accept rules come from the config; a set a handler fills by itself, which the next change allows, has nowhere to come from after a restart.
