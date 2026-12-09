## Why

A handler puts values into a message word by word: `im $ev.sender Hello, $ev.sender.name` sends the words joined with single spaces. A value cannot stand against punctuation (`Hello, Jane!`), a run of blanks is lost, and a text with a value in it cannot be one `string`: the right side of a test, a pause key, the value of a variable or the name a lookup takes. The text of a message cannot be kept in a parameter either and still name the sender.

A text between double quotes stays what it is, text: `"Hello ${ev.sender.name}"` is sent as it is written. Putting values into a text is asked for, with a `$` in front.

## What Changes

- **A template, `$"TEXT"`**, is a `string`: TEXT with the values written in it put in. `im $ev.sender $"Hello, ${ev.sender.name}!"` sends `Hello, Jane Doe!`. In braces it is `${"TEXT"}`, by the rule every value in braces follows.
- **Inside it only `${...}` is a value**, read as a value in braces is anywhere. Everything else is text as it is written, a `$` without a `{` after it too, so that `$"You paid L$${ev.amount}"` reads as it looks. `\"` and `\\` are as in any part between double quotes, and `\$` is a `$` that starts no value.
- **What a value of a template may be**: a `string`, or a value `into<string>()` casts (`int`, `float`, `amount`, `uuid`, `duration`), put in as that cast gives it. Anything else, a record among it, is refused by `enable`. A lazy value is read as `get()` reads it. Where a value is null the template is absent, and the firing is given up as for any absent value.
- **A template stands wherever a `string` value does**: an argument of a command, either side of a test, a pause key, a value an action writes into a variable, and the argument of a method. It is one argument and is not read again. Nothing follows it: no method and no cast.
- **A template kept in a variable, `$$params.NAME`**: the text of a `string` parameter or global is read as the TEXT of a template each time the value is read. `im $ev.sender $$params.message_template` with the parameter set to `Hello, ${ev.sender.name}!` sends the same message, and the operator changes the text without touching the action. `$$globals.NAME` and `$$parent.params.NAME` likewise; in braces `${$params.NAME}`.
- **Only a variable is read as a template.** `$$ev.text` is refused: the text of an event is somebody else's, and reading it as a template would let whoever wrote it read the handler's variables.
- **`enable` reads the text the variable holds then** and refuses a handler whose template does not read. A text that is changed later and does not read makes the value absent, with a line in the operator log that says what is wrong.
- **A template holds no template**: a value inside one that is itself a template, written or kept, is refused. A kept template cannot read itself.
- **The command line keeps a template whole**: an argument that starts with `$"` goes on to its closing quote and is kept as it is written, as a value in braces is, in a startup script, at the XMPP control contact and in the web console.
- **`show`** gives a written template as `$"TEXT"`, with its values in braces, and a kept one as `$$params.NAME`.

Not in this change: a method or a cast after a template; a value without braces inside one (`$"Hello $ev.sender"`); a format for a number or a time; a template inside a template; the text of an event read as a template.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `event-handlers`: the template and what it holds, where it stands, how it is written and refused, the template kept in a variable, and how `show` gives both.
- `startup-script`: an argument that starts with `$"` is kept as it is written.
- `xmpp-gateway`: the control contact splits such an argument as a startup script does.

## Impact

- `russel-core`: `control.rs` (`split` keeps an argument that starts with `$"` whole).
- `russel-handlers`: `scripted.rs` (a `Word` that is a template, written or kept: its reader, its typing, its reading with the lookups its values need, and `Display`).
- README (a section on templates, and the note that a shell needs single quotes around one), `russelbot.example.toml`, `docs/objects.md`, `docs/events.md`, `docs/test-rig.md`.
- One reading changes: an argument written `$"..."` was the text between the quotes with a `$` before it, and is a template now. `"..."` without the `$` reads as before.
