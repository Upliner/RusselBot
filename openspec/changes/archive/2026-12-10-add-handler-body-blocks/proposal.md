# Proposal

## Why

An action of several commands can today only be written as one argument in double quotes, so every quote inside it has to be escaped, and nothing but the startup script can comfortably hold it. Statement blocks — a body that opens with `handler NAME action` and closes with `end` — make a multi-line action easy to write in every interface, let an action set up other handlers, nested blocks included, and are the ground later control flow can build on.

## What Changes

- A line that is exactly `handler NAME action` opens a **block**: the lines after it, up to a matching `end` or `end action`, are the handler's body. Blocks nest: a `handler OTHER action` line inside a body opens a block of its own, with the body of `OTHER`.
- The body of a block is the same as the one-argument form of `handler NAME action BODY` that exists today. That form also takes blocks now, so both ways of writing an action give the same handler.
- **Startup script**: a block may be written straight into the script, with no quotes.
- **`rslbot ctl handler NAME action`** (no further words) enters an interactive mode: it prints `write the handler body`, then prompts with `> `, or `>> ` and so on inside a nested block. Each line is checked when it is entered (syntax, command name and form, and whether an action may use it). A wrong line prints an error, and the user goes on editing that line where they left off. The outer `end` sends the whole body to the bot.
- **`rslbot ctl handler NAME action -`** reads the body raw from standard input, as in `rslbot ctl handler NAME action - < handler.rsl`.
- **Web console**: `handler NAME action` puts a small-type strip above the command box showing that line, and the box takes body lines one at a time. A wrong line shows an error and the box keeps its text. `handler NAME action -` turns the box into a multi-line field: Enter adds a new line, and only the Send button sends the body.
- **XMPP control contact**: `handler NAME action` gets the same prompts as the terminal. The bot answers each line with `>` (one per level of nesting) or with an error. `handler NAME action -` takes the next message as the whole body.
- The trailing `-` form is refused in the startup script and inside any body. It is accepted as a top-level command on the web console, over XMPP and as the `rslbot ctl` argument.
- `cancel` on a body line, Ctrl-C or Ctrl-D in the terminal, and a cancel control on the web strip drop a body that is still being written. Nothing is set.
- **Actions may manage handlers** (**BREAKING** for the error texts only): an action may now use every form of `handler` that changes a handler (`event`, `filter …`, `pause …`, `rate …`, `param PARAM …` including `type` and `delete`, `action` with a block, `enable`, `disable`, `delete`), on any handler, not only its own family. `handler list`, `show`, and the forms that only list parameters stay refused. The forms take their words as written, with no value of the firing put in, except where an action already reads values (`pause start` keys and the values a `param` write sets).
- `handler NAME show` shows a nested block indented, closed by `end action`.

## Capabilities

### New Capabilities
- `handler-bodies`: how a handler's body is written as a block — opener, `end`, nesting, the lines a body may hold — and how each interface takes one: the interactive and `-` forms of `rslbot ctl`, the web console strip and multi-line field, the XMPP prompts, cancelling, and how a body with blocks is shown.

### Modified Capabilities
- `event-handlers`: "Action" reads blocks in the one-argument form. "Commands an action may use" and "Writing a variable in an action" allow every changing form of `handler`, on any handler. "Enabling a handler" checks writes to handlers outside the family when they are carried out, not at `enable`.
- `startup-script`: "Script lines" takes a block as one command and refuses the `-` form.
- `control-socket`: "Control client subcommand" no longer passes `handler NAME action` and `handler NAME action -` on as given; `handler-bodies` says what happens instead.
- `web-ui`: "Console tab" sends with Enter except in the multi-line body field, and shows the body strip.
- `xmpp-gateway`: "Control contact" reads the messages of an owner who is writing a body as body lines, not as commands.

## Impact

- `crates/russel-core`: a new body reader in `startup.rs` (or a module beside it) that tracks blocks and is used by the script reader, the web server and the XMPP gateway. `control.rs` refuses `handler NAME action -` and the empty `action` over the socket with texts that point to the new forms.
- `crates/russel-handlers/src/scripted.rs`: `read_action` and `read_step` read nested blocks into a new step that sets another handler's action. A new step carries out any changing `handler` form from an action. `show` and the `action` answer render blocks. `enable` checks change as described.
- `crates/russel-bot/src/main.rs`: the interactive and `-` forms of `ctl`. A line-editing dependency (`rustyline`) for "go on editing where it ended".
- `crates/russel-web`: the console route answers `handler NAME action[ -]` with a body request, and a new route checks one body line. `app.js`, `index.html` and `style.css` get the strip, the prompt, the multi-line field and cancel.
- `crates/russel-xmpp/src/gateway.rs`: a per-owner body state for the control contact.
- The checker that says whether an action may use a command lives in `russel-handlers`. `russel-bot` hands it to the web and XMPP modules when it builds them, since those crates depend only on `russel-core`.
