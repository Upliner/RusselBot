# Design

## Context

See proposal.md for the motivation. The code this change builds on:

- `control::split` (`crates/russel-core/src/control.rs`) splits one command into words: quotes, `${…}` and `$"…"`. Every interface uses it for text input: the startup script, handler bodies (through `startup::read_body`), the web console (`console`, `body_form`) and the XMPP control contact. Tab-separated socket lines go through `Request::decode` and never reach `split`.
- `startup::commands_of` joins physical lines into commands where a line end falls inside quotes (`ends_quoted`), and skips blank and `#` lines. `startup::read_as` then groups body blocks with `body::Blocks`, a stack of handler names.
- `body::LineChecker` is the line-at-a-time reader that `rslbot ctl handler NAME action` (`crates/russel-bot/src/ctl.rs`), the web console (`body_line`, which is stateless and replays the lines the page sends each time) and the XMPP gateway (`Writing::Lines`, kept per owner) share.
- A stored action is the body text. `russel-handlers` reads it with `startup::read_body` and shows it from the parsed steps (`Step::lines`), not from the text. So anything that `read_body` expands or drops is expanded or dropped in `show` without further work.
- `rslbot ctl` already depends on `rustyline` for the body prompt.

## Goals / Non-Goals

**Goals:**
- One reader for blocks of both kinds, used by every interface, so that `with`, `end KIND`, comments and implicit closing behave the same everywhere.
- Keep the web console stateless on the server.

**Non-Goals:**
- A history file for the interactive `rslbot ctl` that outlives the process.
- Dots inside a `with` line (`with .. more`): a nested `with` already extends the levels around it.
- Comments in the tab-separated socket protocol, or in the arguments `rslbot ctl` gets from the shell.
- Keeping `quit` as an alias of `shutdown`.

## Decisions

### `#` ends the line inside `split`, and `ends_quoted` agrees with it

`split` stops at a `#` that starts a word and is followed by a blank or the end of the line, outside quotes, at the same place where it already decides that a word starts (`current.is_none()`). The blank is required because requests are named `#7` (`accept tp #7`): under bash's rule an unquoted `#7` would turn into a comment, and `accept tp` would silently accept the latest offer instead. `#RLV/…` folder paths stay text for the same reason. The `${…}` and `$"…"` branches already take a whole argument, so a `#` inside them is never looked at. `ends_quoted` in `startup.rs` must stop at the same `#`. If it did not, `say hi # it's "odd` would look like an open quote and swallow the next line. Both get one shared helper that finds where a line's comment starts, given whether the line starts inside quotes.

Alternative: strip comments in `commands_of` only. Rejected: the web console and XMPP never go through `commands_of`, and the user asked for comments in every interface.

`commands_of` skips a line that is empty once its comment is removed, which keeps the old rule for `#` lines. `scripted::written` already puts quotes around a word that starts with `#`, so `show` stays readable again.

### One block reader: a stack of frames

`body.rs` gets a `Reader` whose stack holds frames of two kinds:

- `With(words)`: the words of one `with` line.
- `Body { handler, lines }`: a body block, with the lines taken for it as written.

Each body frame starts a new scope: dots count only the `With` frames above the innermost `Body` frame. A line goes through these steps:

1. Split it, with comments removed. If nothing is left, the line does nothing.
2. Strip `try`/`spawn`. If the first word is all dots, expand it from the current scope's `With` frames, or refuse the line: too many dots, or none open.
3. Classify the words: `with …` opens a frame; `end`, `end action` or `end with` closes frames; `handler NAME action` opens a body (with `this`/`parent` resolved as `body::resolve` does now); anything else is a command.
4. If a `Body` frame is open, the line (as written) is added to the outermost open body's text. Only the outermost body emits a command, so the text of nested blocks stays inside it, as today. Otherwise the expanded command is emitted.

`end KIND` pops frames down to and including the innermost frame of that kind. If that pops the outermost `Body` frame, the body's command is emitted, and the closing line is not part of the body text. `finish()` pops everything left and emits the pending body, if any. This is the implicit closing at the end of a script, of a body, and of piped input.

`LineChecker` becomes a thin wrapper around `Reader`. It still runs `StepCheck` on each command line of a body and on the line that opens a nested body. `prompt()` is one `>` per open frame. `startup::read_as` runs its commands through a `Reader` and calls `finish()` at the end, in place of its own `Open` struct and the "has no `end`" error.

Alternatives considered:
- Expanding dots textually, before `split`. Rejected: the prefix words carry quoting (`"Eyes buttons"`), and re-quoting text is error-prone. Expanding at the word level keeps each word exactly as `split` read it.
- A separate with-preprocessor in front of the existing `Blocks`. Rejected: `end with` and `end action` have to see both kinds of frame in one stack. A body may also open through `.. action`, which is only known after the dots are expanded.

### A body keeps its lines as written; `show` gives them expanded

A body's text holds its `with` lines, dots and comments, as written. That matches the current "the lines taken, as they were written". When the action is set, `read_body` re-reads the text through the same `Reader`, so the parsed steps hold the expanded commands, and `show` gives them. The bot needs no new storage, and `show` needs no change.

### What gets logged for a dotted line

`startup::Written` carries the text of each command for the `startup:` log lines. For a dotted line that text is the expanded command, made from its words with a quoting helper moved from `scripted::written` into `russel-core`. A log line `startup: line 7 . enable` would say nothing about what ran. A body block still logs its opening line, expanded, followed by its lines as written.

### Rename `Request::Quit` to `Request::Shutdown`

`decode` maps `shutdown` to the request. It answers `quit` with an error naming `shutdown`, so old scripts fail loudly at config load (every line of the script is decoded then) and not silently. The RLV exemption lists, `CTL_USAGE`, the web and XMPP help lists, and `check_step`'s list of commands an action may not use all follow the new name.

### `rslbot ctl` without a command: the shell in `ctl.rs`

`run_cli` sends `ctl` with no arguments to a new `ctl::shell`, which gets the same `Ask`, `Input` and stdout/stderr parameters as `write_body`, so it can be tested without a socket. In a terminal it is a loop over `rustyline`. With a pipe it reads line by line, through `commands_of`-style joining of quoted line ends, so that piped input is read exactly as a script is.

- Each top-level command is checked locally with `Request::decode(request_line(words))` before it is sent. That catches unknown commands and wrong forms, which lets a wrong line be offered again for editing, as a body line is. Commands that only the bot can refuse are sent.
- `exit`/`quit` (top level, also inside `with` blocks) and `help` are taken before decoding. `end` is taken as leaving only when the `Reader` has no open frame; otherwise it goes to the `Reader` as a closing line. In piped input it is never taken as leaving, so a stray `end` is refused as in a startup script: one `end` too many in a file must not silently skip the rest. `sleep` decodes to `Request::Sleep`, which the shell carries out with a local wait. In a terminal Ctrl-C ends the wait early: `rustyline` is not reading then, so the shell installs a SIGINT flag for the duration of the sleep only.
- A body opened at the prompt asks `handler NAME show` first, as `write_body` does, and then hands its lines to the same `Reader`. Giving the body up drops every open frame.
- Piped input streams: each command is sent as soon as it is complete, and the shell waits for the answer before it reads on. Alternative: read and check the whole input first, as the startup script is. Rejected: it would stop `tail -f commands | rslbot ctl` from working, and the first refusal stops the script anyway.

`rslbot ctl handler NAME action` from a pipe calls `finish()` at the end of input and sends the body, where it now fails with "has no `end`". In a terminal, Ctrl-D still gives the body up.

### Web console: the page keeps the open lines, the server replays them

The console route takes, besides the new line, the lines of the open blocks that the page holds: open `with` lines, a body's opening line and the body lines taken so far. On every request the server replays them through a fresh `Reader`, as `body_line` already does for body lines, then feeds the new line. The answer tells the page one of:

- A command to carry out: it is carried out and answered as now.
- A block opened or closed: the page updates the strip and the prompt depth.
- A body line taken (`more` and the depth).
- The body's command: it is carried out and answered.

The `Route::ConsoleBody` and `body_line` split is folded into this. `handler NAME action` still asks `show` first, before a body frame is opened. The strip lists the open `with` lines and the body opener. Its cancel control and `cancel` drop every frame on the page, and nothing is sent.

### XMPP: the per-owner `Writing::Lines` becomes a `Reader`

An owner's state is kept while any frame is open, not only while a body is being written. A command emitted while frames are open is carried out as today, and its answer is followed by the prompt line. When the 10-minute idle timer fires, it gives up a body with the existing message, and closes `with`-only state without a message. `Writing::Whole` (the `-` form) is unchanged.

## Risks / Trade-offs

- [The `#` rule changes the meaning of existing scripts and handler actions with a word-start `#` followed by a blank, such as `say a # b`.] → The change is marked BREAKING. A task searches the repository's example configs, test-rig scripts, README and tests for word-start `#` inside commands and fixes them. A stored action is only re-read when it is set again, so actions already set in a running bot keep working until the bot restarts.
- [`quit` in an existing startup script or XMPP habit now fails.] → The error names `shutdown`. `startup::parse` decodes every line at config load, so a script with `quit` anywhere is rejected before the first login, naming the line. Over the socket, the web console or XMPP, `quit` is refused and the bot keeps running, which is the safe side.
- [`end with` inside a body can close the body and the with block around it at once.] → This is the stack rule the specs state. It keeps `end action` and `end with` symmetric. The interactive prompt shows the depth, so the operator sees it happen.
- [The web console replays every open line on each request.] → A body is limited to 8192 bytes, so a replay costs microseconds.
- [Streaming piped input means a syntax error late in the file is found after earlier commands ran.] → The error names the line and the status is 1, as for a refused command. A user who wants an all-or-nothing check can put the commands in a body or in the startup script.

## Migration Plan

Before upgrading, operators replace `quit` with `shutdown` in startup scripts, in their own tooling around `rslbot ctl`, and in their XMPP habits, and quote any message argument that starts with `#`. No stored state changes format. To roll back, install the previous build; scripts that use `with`, `shutdown` or trailing comments then have to be reverted too.
