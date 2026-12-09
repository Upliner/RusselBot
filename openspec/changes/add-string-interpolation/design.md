# Design

## Context

See `proposal.md` for why. What the code has now:

- **A command line is split by `control::split`** (`russel-core`), for the startup script, the XMPP control contact and the web console: at blanks, with a part between double quotes as one argument, its quotes taken off and `\"` and `\\` read. An argument that starts with `${` is kept as it is written up to the first `}` that is not between double quotes (`braced_end`). `rslbot ctl` passes its own arguments on as they are. After the split an argument is a `String`: whether it stood between quotes is not known any more.
- **An argument of a handler's test, pause key or command is a `Word`** of `scripted.rs`. `Word::read` takes one that starts with `$` and a letter as a value, and one that starts with `${` through `unbraced`, which gives `$` and what the braces hold and has it read as if written without them. Anything else is a `Word::Literal`. So `"Hello ${ev.sender.name}"` arrives as the text `Hello ${ev.sender.name}` and is a literal.
- **The text of a message is a list of words** (`Command::Im { text: Vec<Word> }` and its like), each a literal or a value, joined with single spaces when the command is carried out.
- **A method's arguments are read by the reader of calls**: split at commas outside double quotes; one that starts with `$` goes to `Word::read`, any other is a word written out, unquoted by `unescape`.
- **`enable` types every `Word`** for the handler's event (`Word::ty`), and a command checks it with `Handlers::fits`. `into<string>()` casts an `int`, a `float`, an `amount`, a `uuid` and a `duration`, and gives what `show` writes for the value.
- **A value that is absent in a firing gives the firing up**, with a line in the operator log that names the handler and the value. A value that needs a lookup gives `Read::Needs`, and is read again when the lookup is answered.

Decided by the user: a text with values in it is marked with a `$` in front, `$"..."`, and `${"..."}` is acceptable beside it; a template kept in a variable is written `$$params.NAME`.

## Goals / Non-Goals

**Goals:**

- `$"TEXT"` as a `string` wherever one may stand.
- `$$params.NAME` for a text the operator changes without touching the action.
- A quoted text without the `$` reads exactly as before.
- Mistakes found when the command is run or by `enable`, as for every other value.

**Non-Goals:**

- A value without braces inside a template. `$"Hello $ev.sender.name."` does not say where the value ends.
- A method or a cast after a template, and a template inside one.
- Formats for numbers and times.
- The text of an event read as a template.

## Decisions

### Both forms, by the rules there are

`$"TEXT"` is the form, and `show` gives it. `${"TEXT"}` needs nothing of its own: `unbraced` turns it into `$"TEXT"`, and `control::split` already keeps it whole, since `braced_end` passes over a `}` between double quotes.

`control::split` gets one rule beside that of `${`: an argument that starts with `$"` outside double quotes is kept as it is written, up to the quote that closes it and on to the next blank. Without it the quotes would be taken off and the template would arrive as `$Hello, ...`.

Alternative not taken: **the braced form only.** It would leave the splitter alone, and make every message carry two more characters for no gain in reading.

### Two layers: the quotes, then the template

1. A written template is first read as a part between double quotes: from `$"` to the closing quote, `\"` a quote and `\\` a backslash (`unescape`). What is left is its TEXT.
2. TEXT is cut into pieces, the same way for a written template and for the text a variable holds: `${` starts a value that goes to the `}` `braced_end` finds, and is read by `Word::read` with its braces; `\$` is a `$` as text; everything else is text.

A value with a quoted argument is therefore written with `\"` in a written template (`${grid.avatars.by_name(\"Jane Doe\")}`), and with plain quotes in the text of a variable.

A `$` that no `{` follows is text. `L$${ev.amount}` is `L$` and a value, which is why `$$` is not the way to write a `$`: `\$` is.

Alternative not taken: **quotes that nest inside the braces of a written template.** The splitter would have to follow values inside text inside values to find where an argument ends.

### One `Word`, two sources

`Word::Template(Template)`, with `Template::Written(Vec<Piece>)` and `Template::Var { home, name }`; a `Piece` is a text or a `Word`. `Word::read` takes an argument that starts with `$"`, and one that starts with `$$` and a letter. `$$` is followed by a variable only (`VAR_HOMES`), with no path. `$${` and `$$` before another root are refused with an error that names the forms. `$$` before anything else stays a literal, as it is today.

No piece is a template or holds one, in the arguments of its methods either. The reader of pieces checks it for a written template and for a kept text alike, which is also what keeps a kept template from reading itself.

### Typing

A written template is typed by `enable` as every `Word` is: each value for the handler's event, a `string` or a type that casts into one (the table `into<string>()` uses); the template is a `string`.

A kept template is typed as a `string` if its variable is one. `enable` then reads the text the variable holds at that moment and types it as a written one, so that a slip in the text is refused there. A variable without a value is passed.

### Reading

Pieces are read left to right. A value that needs a lookup gives its `Read::Needs` for the whole template, which is read again when the lookup is answered; several are looked up one after another. A value is put in as `into<string>()` gives it. A null value makes the template null, and the firing is given up by the rule for an absent value.

A kept template reads its variable, cuts the text into pieces and types them for the event, each time the value is read. Where that fails the template is null and the reason goes to the operator log with the handler and the variable, once for a firing. The pieces of the last text read are kept beside the word, so that a firing that is read again after a lookup does not cut the same text again.

What a value puts in is text and is not cut into pieces again: the message of an event that holds `${...}` is sent as it is.

### Only a variable is a kept template

`$$ev.text` would let whoever writes to the avatar read every variable the handler can read, start lookups of the grid and raise the object scan. A variable is set by the operator, or by an action the operator wrote. An action can still copy `$ev.text` into a parameter that is read as a template; the README says not to.

Alternative not taken: **`$$` before any `string` value.** One more character for the operator who knows what they do, and an open door for the one who does not.

### `show`

`Display` writes a written template as `$"`, its pieces and `"`: a text with `\\` for a backslash, `\"` for a quote and `\$` for a `$` before a `{`; a value as `${` and the value without its `$`, with the same two escapes for the quotes and backslashes of its arguments. A kept template is `$$` and the variable.

## Risks / Trade-offs

- **`$"..."` read otherwise than before**: it was the text with a `$` in front → Nothing useful was written that way; said in the README.
- **A shell reads `$"..."` and `${...}` itself**: bash takes `$"..."` for a translated text and drops the `$` → A template given to `rslbot ctl` goes between single quotes, as a value in braces does; the README says so beside the first example.
- **A kept text that is changed to one that does not read fails only when a firing reads it** → A line in the operator log that names the variable and the slip; `enable` catches it for the text held then.
- **Several lazy values in one template are looked up one after another**, each up to its time limit → As several values in one command are today.
- **A backslash directly before a value cannot be written**, since `\$` is the `$` as text → A blank between them, or the backslash through a value.
- **A `$` before a `{` in a text that was fine before now needs `\$`**, in a template only: a text between plain quotes is untouched.

## Migration Plan

None beyond the one reading above. No handler that is written changes: a text between double quotes, and `$$` before anything that is no variable, read as before.

## Open Questions

- Whether a value without braces should be read inside a template later (`$"Hello $ev.sender.name"`), with a rule for where it ends.
- Whether setting a `string` variable that an enabled handler reads as a template should check the new text.
