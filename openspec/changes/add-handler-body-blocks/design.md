## Context

See proposal.md for why. What the code does today:

- `startup::read` (`russel-core/src/startup.rs`) splits a script into commands, one per line. A line end inside double quotes joins the next line, and `#` lines and blank lines are skipped. `startup::parse` then decodes each command with `Request::decode`. `Handlers::read_action` (`russel-handlers/src/scripted.rs`) reuses `startup::read` for the one-argument form of `handler NAME action`, and turns each command into a `Step` with `Handlers::read_step(name, words)`. `read_step` is an associated function: it needs the handler's name (for `this`/`parent`) and nothing else.
- In an action, `read_step` accepts only `handler T pause start|reset` and `handler T param P set|add|remove|clear`, and `Target::read` limits `T` to the action's family. These are carried out inside `Handlers` (`start_from_action`, `pause_reset`, `write_from_action`), not handed to the bot.
- Operator `handler` commands reach `Handlers::command(HandlerRequest)` → `carry_out`, which dispatches every `HandlerForm`. `control::handler_request` decodes the words into a `HandlerForm`. `["action"]` with no words is an error there today.
- `rslbot ctl` (`russel-bot/src/main.rs`) sends one tab-separated line per connection and prints the one-line answer. `russel-bot` depends on `russel-core` and `russel-handlers`.
- The web console posts a raw line to `/api/console`. The server splits it with `control::split` and carries it out. `app.js` `wireConsole` has a single-line `<input>`, history on the arrow keys, and an answer placed under each line.
- The XMPP control contact splits each message body with `control::split` and carries it out, keeping no state per owner.
- `russel-web` and `russel-xmpp` depend on `russel-core` only (`russel-handlers` is a dev-dependency there).

## Goals / Non-Goals

**Goals:**
- One reader for blocks, shared by the startup script, the one-argument action form, `ctl -`, the web field and the XMPP `-` message, so that every way of writing a body gives the same action.
- One line checker, shared by the three interactive front ends, that checks exactly what `read_step` checks when the action is set.
- An action may run any changing `handler` form by going through the same `carry_out` the operator uses, so its checks and answers match the operator's.

**Non-Goals:**
- No new control flow (`if`, loops). Blocks are only the bodies of `handler NAME action`.
- No line continuation in the interactive modes. A line typed interactively that ends inside quotes is an error. Multi-line text arguments still work in the `-` form, in the script and in the one-argument form.
- No line editing in the web box or over XMPP beyond what each already has.
- No `global NAME type|delete` from actions.

## Decisions

### A block reader in `russel-core`

`startup::read` becomes block-aware. A new `Block` tracker sits beside it (a small `body` module in `russel-core`). It is fed one complete command at a time — the words already split, plus the text as written — and answers one of:

- `Command(depth)` — an ordinary line at this nesting depth
- `Opened(depth)` — `handler X action`, with `try` allowed in front inside a body
- `Closed(depth)` — `end` or `end action`
- `Done(body)` — the outer block closed, with the lines in between joined by `\n` exactly as written

It also refuses `end …` with other words, `end` with nothing open, `spawn` in front of an opener, and an opener followed by `-`. In the script, and in the one-argument body, an opener collects lines until its matching `end` and yields one `Written` command `["handler", NAME, "action", BODY]`, numbered by its opening line. A script or body that ends with a block open is refused, naming the opening line. A body keeps its inner blocks as text, so the one-argument form and the block form give the same string, and re-reading the body finds the nested blocks again.

*Alternative:* store nested blocks as a parsed tree and send it over the socket. Rejected: the socket carries words, and text keeps the one-argument form as the single wire format.

### A nested block is a step that sets an action

`read_step` reads `handler X action BODY` (one argument) into `Command::Handler { target: X, form: HandlerForm::Action(vec![BODY]) }`. It first calls `read_action(X, [BODY])` once, to check the body at set time against X's name (for `this`/`parent`), and drops the result. When the step runs, it goes through `carry_out` like any other form, and that parses the body again for X. Display gives the block as lines. `show` indents nested lines two blanks further and closes with `end action`. The answer to `action` joins the unindented lines with `; `, as today.

### Every changing `handler` form runs through `carry_out`

`read_step` decodes `["handler", target, form...]` with `control::handler_request` (made `pub`). It refuses `List`, `Show`, `Params` and `Param { form: Show }`, and keeps the existing `PauseStart` and `Write` steps for the forms that read values of the firing. Everything else becomes `Command::Handler { target, form }`, whose words stay literal. `Target::read` no longer limits targets to the family, but still resolves `this` and `parent`. When the step runs, `Handlers` calls `carry_out(HandlerRequest::On { name: target.of(&handler.name), form })`. A refusal is handled as for any refused step (`next_or_over` with `attempt`). Success writes `handler <firing handler>: <answer>` to the operator log through `take_log`.

`enable`'s write checks (`writes`, `VarPlace::Params`) are limited to targets in the family. A write to a parameter outside the family is checked when it runs, as `write_from_action` already does for values.

*Alternative:* hand these steps to the bot as `Act::Command(Request::Handler…)` and let the bot loop back into `Handlers::command`. Rejected: `Handlers` is already the code that carries them out, and a loop through the bot would need a re-entrancy guard.

### Firing state survives handlers deleted under it

A `handler … delete` step can remove the running handler or shift the indices of others. Firings are tracked per handler index today. After a `Command::Handler` step, the running firing finds its handler again by name before it goes on, and stops if the handler is gone. This is the same guarantee `delete` gives operator commands in "Disabling and deleting".

### The line checker is injected into the web and XMPP modules

`russel-core` defines `pub type StepCheck = Arc<dyn Fn(&str /*handler*/, &[String] /*words*/) -> Result<(), String> + Send + Sync>`. `russel-handlers` exports `check_step` (a wrapper over `read_step` that discards the `Step`). `russel-bot` passes it to `russel_web::start` and `russel_xmpp::start` when it builds them, and calls it directly in `ctl`. A `LineChecker` in `russel-core` combines the `Block` tracker, `control::split` (quotes and braces) and the injected `StepCheck`, called with the innermost open block's handler name. The command name and the form of its arguments are checked by `StepCheck` alone: `Request::decode` reads the operator's forms, and would refuse what only an action takes, such as `pay $ev.amount …`.

*Alternative:* a public `handler NAME check LINE` form that every front end sends to the bot. Rejected: it adds a user-visible form nobody asked for, and its answers would have to be parsed for depth.

*Alternative:* move `read_step` into `russel-core`. Rejected: it pulls the whole action language into core.

### `rslbot ctl` interactive mode

In `main.rs`, the `ctl` arguments `[handler, NAME, action]` and `[handler, NAME, action, -]` are caught before anything is sent.

- **Interactive:** check the name form locally, then send `handler NAME show` and use only success or error, to tell whether NAME exists. Print `write the handler body` to stderr. Read lines with `rustyline`, using the prompt `">".repeat(depth) + " "`. A wrong line is printed and offered again with `readline_with_initial(prompt, (line, ""))`, which keeps the cursor at its end. `cancel`, `Interrupted` and `Eof` print `nothing was set` and exit 1. The outer `end` sends `handler NAME action BODY`, and the answer is printed as for any command.
- **Not a terminal** (`std::io::IsTerminal` on stdin): read lines with no prompt. The first wrong line, or input that ends with a block open, prints its error with the line number and exits 1.
- **`-`:** read stdin to its end, and check its length against the 8192-byte line limit after encoding. Send it as the one argument, and let the bot read and refuse it.

New dependency: `rustyline` (default features off, or the smallest set that still gives `readline_with_initial`), for `russel-bot` only.

*Alternative:* a hand-written raw-mode editor. Rejected: a lot of terminal code for one feature.

### Web console

`/api/console` recognises a line whose split words are `handler NAME action` or `handler NAME action -`. Instead of carrying it out, it asks the bot `handler NAME show` (with `own`, so it is not logged) and answers, as a control-socket answer line, `body\tNAME\tlines` or `body\tNAME\twhole`, or the show error. A new `/api/console/body` route takes the fields `NAME`, the lines taken so far, and the new line, tab-separated and escaped as a request line. It replays the taken lines through a fresh `LineChecker` and feeds it the new line, so the server keeps no state per page. It answers `refused\tREASON`, `more\tDEPTH` or, when the outer block closes, carries out `handler NAME action BODY` as a page command and answers with that command's `ok` or `error` line. The `whole` mode posts the field to `/api/command` as `handler\tNAME\taction\tBODY`. `cancel` is caught in the page. (The page's answers are the control socket's lines everywhere else, so these are too, rather than JSON.)

`app.js` keeps `state.body = { handler, whole, lines, depth }`. It shows a `.body-strip` element above the form (small font, the opening line and a ✕ cancel button) and a prompt label before the box. For `whole`, it swaps the `<input>` for a `<textarea>`, in which Enter is not intercepted and only the Send button submits. Body lines go into the console output with their prompt.

### XMPP control contact

`gateway.rs` keeps `HashMap<BareJid, Writing>`, where `Writing` is either `Lines { handler, checker, lines, since }` or `Whole { handler, since }`. A message from an owner who has an entry is routed to it before command parsing. For `Lines`, each line of the message is fed in turn and the gateway answers once per message: the prompt, the error and prompt, or the command's answer. For `Whole`, the body goes out as the command. Each message of a body arms a sleeping thread that sends an `Idle { owner, serial }` event after 10 minutes; the gateway drops the entry and tells the owner only if no later message has come (the gateway has no periodic tick of its own). The entry is opened after `handler NAME show` succeeds, the same check as on the web. Bodies are carried out through the same queue and 16-command limit as any command.

### The `-` form and the empty form on the socket

`control::handler_request` decodes `["action"]` and `["action", "-"]` into errors that name `rslbot ctl handler NAME action [-]`. Front ends catch these forms before decoding. So the startup script (via `startup::parse`) and a raw socket client both get a clear refusal, and the script's text says the body follows the opening line.

## Risks / Trade-offs

- [An action can now delete, disable and rewrite any handler, its own included] → It goes through the operator's checks (no change to an enabled handler but its params and rates), counts towards its own rate limit, and every change is logged under the firing handler's name.
- [Loops between handlers that enable each other] → Each firing still counts against its own handler's rate limit, which disables the handler when reached. Nothing new is needed.
- [The user's example as written uses `$ev.message` and `sleep 1`] → The im event carries `text`, and `sleep` needs a unit, so the specs use `$ev.text` and `sleep 1s`. The example otherwise works as written. Its second firing fails at `handler timer1 event timer`, since `timer1` is then enabled. That is the documented behaviour; `try handler timer1 disable` first, or `try` on the lines, avoids it.
- [`handler NAME show` used as an existence probe] → It only reads, and is sent as the module's own request on the web and XMPP, so the operator log is not cluttered. In `ctl` it is one more connection.
- [Replaying taken lines on each web check is O(n²)] → Bodies are at most 8192 bytes, so this is negligible.
- [Version skew: `ctl` checks lines locally with its own `read_step`] → `ctl` and the bot are the same binary. The bot re-checks the whole body when it arrives anyway.
- [Error texts for actions change (BREAKING)] → "an action reaches its own family only" goes away. Tests that assert it are updated.

## Migration Plan

None. Existing scripts and one-argument actions read the same. A script line that is exactly `handler NAME action` was refused before ("takes a command"), so no working config changes meaning. A line `end` was an unknown command before.
