## Context

A path of a handler's value is a root and steps: `$ev.sender.display_name.quick()`. A step is a field or, with `()` after its name, a method. Three places know methods today:

- `Word::read` in `scripted.rs` splits the word and refuses, when the test or the command is added, a step with `()` whose name is none of `events::METHODS` (`quick()`, `get()`, `must()`, `ready()`). `$params.NAME` is `Word::Param(String)` and takes no step at all.
- `walk_to` in `events.rs` types a path. A method is accepted only after a field of the type `Type::Lazy(T)`: it gives `T`, or `bool` for `ready()`, after which nothing may follow. A lazy field at the end of a path stays `lazy<T>`, and `EventDef::resolve` and `events::resolve` read that as `T`.
- `Value::read` reads a path: where a step gives a `Value::Lazy`, the method that follows it, or none, goes to `Lazy::read`, which gives a value, a lookup that is needed first, or a `must()` that cannot give its value.

Text is compared in `events::equal` (`==`, `!=`, `in`) and `events::within` (`contains`, `starts`, `ends`), letter for letter. `Handlers::check_sides` reads a written right side as the left side's type at `enable`.

An avatar written by name is compared through `names::full_name`, which already lowers both. That is untouched.

## Goals / Non-Goals

**Goals:**

- One way to disregard capitals that serves every operator on text, a pause key and an action: a method that gives a text in lower case.
- No change to equality, to the operators, to the types or to the lists.
- A test that could never hold because of a capital written on its other side is refused, where the bot can see it.

**Non-Goals:**

- Patterns, `upper()`, trimming or any other method of a text.
- `lower()` of a `list<string>`.
- Checking what a parameter or a list holds.
- Folding accents, width or anything but letter case.

## Decisions

### `lower()` is a step that maps a `string`

`lower()` joins the steps `Word::read` accepts: `events::METHODS` stays the four methods of a lazy value, and a second constant holds the method of a text, with `events::METHOD_NAMES` naming all five for the error of an unknown name.

In `walk_to`, `lower()` is its own case before the lazy methods. The type at that point is read through `Type::read_as`, so a `lazy<string>` counts as a `string`; anything but `Type::String` is refused with `` `lower()` gives a text in lower case, and `FIELD` is `TYPE`, not a `string` ``. It gives `Type::String`, and a step after it is refused with ``nothing follows `lower()` ``, as after `ready()`. `ready().lower()` needs nothing: `ready()` already refuses what follows it.

In `Value::read`, a step `lower()` maps the value at hand: `Value::Text` to its `str::to_lowercase`, `Value::Absent` to itself. A lazy value never reaches it unread, since the loop reads a lazy step, with the method after it or as `get()`, before it goes on; so `display_name.lower()` waits as `display_name.get()` does, and `display_name.quick().lower()` does not.

`str::to_lowercase` is the lower case of Unicode, without a locale. It covers Cyrillic and Greek, and it is the same for every operator and for the check below.

Alternative: operators that disregard case (`~=`, `~contains`), or a word `nocase` after a test. Either leaves the pause key and the action without it, and adds a second form of every operator. The user chose the method.

### `$params.NAME.lower()`

`Word::Param` becomes a name and a flag. `Word::read` takes `$params.NAME` and `$params.NAME.lower()`, and refuses any other step after a parameter as it does today. `Word::ty` gives `string` for a lowered parameter of the type `string` and refuses any other type, `any` among them, with the error `walk_to` gives. `Word::value_in` lowers the value. `handler show` gives the word back as written.

Without this a parameter compared with a lowered text would have to be set in lower case, with nothing to say so when it is not.

### A written word with a capital is refused at `enable`

In `check_sides`, for `==`, `!=` and the three tests on text: where the left word ends with `lower()` and the right is a `Word::Literal` whose `to_lowercase` is not itself, the test is refused with `` `$ev.text.lower()` is in lower case, so it never has `Help`: write `help` ``. The left side of a test is always a value, so a written word is only ever on the right and the check has one direction.

At `enable` and not when the test is added, because that is where a written right side is read and where every other error of a test's two sides comes from.

`!=` is refused too: `$ev.text.lower() != Stop` holds for every text, which is as surely a mistake.

A `$` value on the right is not checked, since its value comes with the event or changes with `param set`. A list on the right of `in` and `not in` is not checked either: `add` works at any time, so a check at `enable` would hold for a moment. The README says that a list read with `lower()` on the left is kept in lower case. Alternative: lower the list's elements when the left ends with `lower()`. That would make `lower()` change what `in` does, where everywhere else it changes only the value it stands after. Rejected.

### Where it stands

Everywhere a word is read: a side of a test, a pause key, an argument of a command. Nothing is added for these: each reads its words through `Word::ty` and `Word::value_in`. A key of a pause is the lowered text, so `Hello` and `HELLO` share a pause.

## Risks / Trade-offs

- [A list or a parameter holds a capital and the test never holds, with no error] → The README says so beside the examples, and shows `$params.word.lower()`. The check covers what is written in the test itself.
- [`lower()` on a long text for every test of every handler] → A message is at most a few kilobytes, and the text is lowered only where a handler asks for it.
- [A letter whose lower case is more than one letter, or depends on a language] → Both sides go through the same function, so two texts that differ in capitals only still compare as equal. What a written word must look like is what the error prints.
- [`lower()` in the list of methods reads as a method of a lazy field] → The errors name it apart: the four of a lazy field, and `lower()` of a text.

## Migration Plan

Nothing to migrate: a step `lower()` was refused before, when the test or the command was added.
