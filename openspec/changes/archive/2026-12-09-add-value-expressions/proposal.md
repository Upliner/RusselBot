# Value expressions

## Why

A value in a handler is a root and a flat path of steps, and a command line is split into words before any value is read. So a method cannot take an argument with a space or a quote in it, a value of one type cannot be turned into another, and `docs/objects.md` and `docs/events.md` list one thing after another as waiting "until there are casts": an `int` against a `float`, an `amount` added to an `int`, a number in the text of a message. The lookups by name and the lists as values that are planned next (`$grid.avatars.by_name("John Doe")`, `$nearby.objects.find(name, "Radio box")`) need both, so this change builds the ground they stand on, with the casts that need no lookup as its first use.

## What Changes

- **A value may be written in braces**: `${ev.sender.name}` stands for what `$ev.sender.name` stands for, wherever a value may stand. Everything written today keeps its meaning without braces.
- **A braced value is one argument, kept as it is written.** Where an argument starts with `${`, the line is not split and its double quotes are not taken away up to the `}` that closes it: spaces, quotes and brackets inside belong to the value. This holds for the startup script, the action of a handler, the XMPP control contact and the console of the web page alike. `rslbot ctl` passes its arguments on as the shell gives them, so there the value is put in single quotes, as `'$ev.sender'` is today.
- **A method call with arguments is written in braces only.** Inside the brackets of a call the arguments are separated by commas; an argument that starts with `$` is a value, and any other is a word written out, in double quotes or without, read as the type the method asks for. `enable` refuses an argument of another type.
- **`zone(ZONE)` is the one method with an argument today**, and keeps its bare form. In braces its zone may be quoted with spaces around it, as any argument: `${ev.time.zone("America/Los_Angeles").hour}`. Its zone is still written out and no `$` value.
- **`into<T>()` turns a value into one of the type T**: `$ev.amount.into<int>()`, `$me.state.position.z.into<string>()`. It follows a `$` value only, never a word written out, and needs no braces. What follows it is what follows a T: `$ev.amount.into<string>().lower()` is taken as any `string` with `lower()` is.
- **The casts of this change need no lookup and never wait**:
  - `int` to `float` and `float` to `int`; `amount` to `int` and `int` to `amount`;
  - `int`, `float`, `amount`, `uuid` and `duration` to `string`, as `handler NAME show` and the operator log write them;
  - `string` to `int`, `float` and `uuid`, read as a word written out of that type is.
- **A value that does not convert gives null**: a text that is no number, an `int` below nothing or past what an `amount` holds. A test on it does not hold and a firing that needs it is given up, as for any absent value. A lazy value is read as `get()` reads it before it is cast.
- **A cast between two types that has no rule is refused by `enable`**, naming the two types and the casts there are. So is a T that is no type.
- **`into<T>()` follows a parameter and a global too**: `$params.limit.into<float>()`. A variable that is a list or a set takes none.
- **`handler NAME show` gives a value in a form that reads again**: with braces where it was written with a call that needs them, and without where it needs none.
- **BREAKING**: in a filter test, a pause key and an action, an argument that starts with `${` was a word and is a value now, in double quotes or not, as one that starts with `$` and a letter is: the action `say ${x}` said `${x}`, and is now refused unless `x` is a value. A command given outright still says it, but the blanks and the double quotes between `${` and `}` are now kept as written: `say ${a  "b"}` said `${a b}` and now says `${a  "b"}`. A `${` that is not closed, and one in the middle of a word, is text as before.

Left to the design: what a `float` with a fraction gives as an `int`, null or the whole number towards zero; and what an `int` too long for a `float` to hold exactly gives.

Not in this change: a cast that needs a lookup, `into<Avatar>()`, `into<Group>()` and `into<Object>()` among them, and `$grid` and `$nearby.objects`, which later changes build on this one; `into()` with its type left out; a cast after a word written out; a `time`, a `Location` and a `Vector` as text, which wait for the form of a moment; `string` to `bool`, `duration`, `amount` or an enum; a list as a value, `find()` and `filter()`; a zone as a `$` value; a value put inside the text of an argument, as `"Hello ${ev.sender.name}"`; arithmetic between two values.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `event-handlers`: a value written in braces; a call with arguments and how its arguments are read; `into<T>()`, the casts it has, what it gives where a value does not convert and what `enable` refuses; what may follow a variable; how a zone is written inside braces; how `show` writes a value back.
- `startup-script`: an argument that starts with `${` goes to its closing `}` and is kept as written, in a script and in the action of a handler.
- `xmpp-gateway`: the same for a line of the control contact.
- `web-server`: the same for a line of the console.

## Impact

- `crates/russel-core/src/control.rs`: `split`, which a line of the startup script, of an action, of the XMPP control contact and of the web console goes through; `rslbot ctl` does not use it. `crates/russel-core/src/startup.rs`: `ends_quoted`, which has to agree with it on where a command ends.
- `crates/russel-handlers/src/scripted.rs`: `Word` and `Word::read`, a tree in place of a root and a list of steps; `path_steps`; how a value is typed, read and shown. `Word::variable` goes into the same reader.
- `crates/russel-core/src/events.rs`: `resolve`, `own` and `walk_to` for a step that is a call; the type and the value of `into<T>()`; the names of the types a cast takes, read as `variables` reads a type; the list of methods an error names.
- `bot-events` is untouched: no type is added, and two values are still compared only where they have one type. A cast is a way to write a value of the other type.
- `variables` is untouched: `global paid add $ev.amount.into<int>()` writes an `int` as any value of that type is written.
- No new dependency. The control protocol's forms do not change.
- `README.md` ("Event handlers": "Values", "The time of day"), `russelbot.example.toml`, `docs/events.md`, `docs/objects.md`, `docs/test-rig.md`.
