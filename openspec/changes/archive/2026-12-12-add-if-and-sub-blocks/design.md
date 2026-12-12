# Design

## Context

See proposal.md for the motivation and specs/ for the behaviour. This change builds on the following code:

- `body::Reader` (`crates/russel-core/src/body.rs`) is the one block reader that every interface uses. Its stack holds `Frame::With(words)` and `Frame::Body(handler)`. The outer body becomes a `Pending` whose closing line yields `handler NAME action BODY`, with the body text as the last word. `LineChecker` wraps the reader for line-at-a-time input: `rslbot ctl`, the web console (stateless: the page replays its lines) and XMPP (state kept per owner). A `StepCheck` closure says whether a line may be a command of an action.
- A stored action is text. `russel-handlers` parses it into `Vec<Step>` (`scripted.rs`, `Command` enum, `Step { attempt, spawned, command }`) and shows it from the parsed steps (`Step::lines`). `Command::Block` already nests steps for `handler X action` blocks.
- A firing (`async fn firing`) walks `handler.action` with a flat index `at`. For each index, `resolve` waits for the lookups that the step's words need (`firing_needs`, `Need`, `looked_up`), then `turn` gives `Next`, `Answer(flight)`, `Sleep` or `Over`. Jobs carry `handler: String` and a `Standing`, and the bot carries them out as that handler's commands.
- Filters are `Vec<Entry>` of `Test` / `Expr` with three outcomes, read by `sifting` with the same lookup machinery. `filter expression` parses words into an `Expr` (`scripted.rs`, `Reader<'a>` for expressions).
- Operator commands reach the handlers module through `russel_core::handler::Handler::command`, which answers synchronously (`Option<Result<String, String>>`). `bot.rs::handler_command` sends that answer on the reply channel at once. `Request` (`control.rs`) is the parsed command, and an unknown first word is a parse error there.
- `rslbot ctl` gives up after 90 seconds without an answer (`crates/russel-bot/src/ctl.rs`). It already asks the bot `handler NAME show` before it opens a body block.

## Goals / Non-Goals

**Goals:**
- One block reader and one step tree for handler bodies, sub bodies and top-level `if` blocks, so that closing, dots, prompts and `show` behave alike everywhere.
- One engine that carries out steps for firings, spawned calls and the operator's calls and `if` blocks, so that `try`, `spawn`, `sleep`, lookups and logging are not written twice.
- Flat actions behave exactly as today.

**Non-Goals:**
- Loops (`while`, `for`), `return`, values that a sub gives back, local variables, default arguments and a variable number of arguments.
- Parameters that are lists or sets.
- Recursion, even with a depth limit.
- Saving subs across a restart, and defining a sub from inside an action or another block.
- Operator-only commands (`persist`, `perms`, `status`, `shutdown`, …) in sub bodies and top-level `if` branches. Both take the commands an action may use.
- `if` as a replacement for the filter. The filter stays the place where a handler turns an event away without a firing, a pause or a count towards the rate limit.

## Decisions

### Two more frame kinds in `body::Reader`

`Frame` gets `If { has_else: bool }` and `Sub { name: String }`. `kind()` reads:
- `if WORDS…`, which opens an if frame;
- `elif WORDS…` and `else`, which are branch lines, valid only while the innermost non-`with` frame is an `If`, and `elif` only while `has_else` is false;
- `sub NAME PARAM…`, which opens a sub frame and is valid only with an empty stack;
- `end if` and `end sub`, which join `Close::Action` and `Close::With` as `Close::If` and `Close::Sub`.

A branch line first truncates the stack to its `If` frame, so the `with` blocks opened in the branch close, then records `has_else`. Dots keep scoping to the innermost `Body` *or* `Sub` frame, since `scope()` starts after the last scope frame. An `If` frame is no scope.

The outer block of a top-level `if` or `sub` becomes a `Pending`, as a body does today:

- `sub NAME PARAM…` → `["sub", NAME, PARAM…, BODY]`
- `if COND…` → `["if", TEXT]`, where TEXT is the condition and then the lines as written, without the closing line.

Inside a body (handler or sub), an `if` stays among the body's lines, as nested handler blocks do. The handlers module parses the body text into a tree, so the reader only has to track structure and validity.

Alternative: expand `if` into the reader's output as separate commands with jumps. Rejected: `show` must give the block back, and the stored action is text that is parsed again on every `action` set.

### Wire forms follow `handler NAME action BODY`

- `sub NAME PARAM… BODY`: the last argument is the body unless it reads as a parameter (`NAME:TYPE`, no blank). A one-line body that looks like `x:int` would be no valid command anyway, so nothing real is lost. `sub list`, `sub NAME show` and `sub NAME delete` are told apart because `list` is no sub name and `show` / `delete` are single words after NAME.
- `if TEXT`: exactly one argument. Several arguments are refused, so that a client cannot send a condition whose words are torn apart by tabs.

`Request` gets `Sub(SubRequest)`, `Call { name, args, explicit }` and `If(String)`. The parser turns an unknown first word that reads as a sub name into `Call { explicit: false }`. Whoever knows the subs then settles it: the handlers module at run time, and the startup-script loader against the subs that earlier lines define. Without the sub, the answer is the unknown-command error, now with a hint naming `call`.

### Steps become a tree; calls are always shown with `call`

`Command` gets:
- `If { branches: Vec<(Expr, Vec<Step>)>, otherwise: Option<Vec<Step>> }`;
- `Call { sub: String, args: Vec<Word> }`.

`Step` gets a `line: u32` (its line in the body), so that errors can name it. `Step::lines` indents recursively for `Block` and `If`. A call is always written with `call`, so a shown action reads back the same way even after the sub has gone. Conditions reuse the `filter expression` parser, and `Display` gives `not` / `and` / `or` as the filter does.

### One engine: a run with a cursor over frames

The firing's `at: usize` becomes a `Cursor`, a stack of `Frame { steps: Arc<[Step]>, at: usize, args: Option<Arc<Vars>>, sub: Option<String> }`:

- An `If` step reads its conditions in turn. It reuses the filter's three-outcome evaluation, with its `Need` lookups driven by the same `resolve` loop. It then pushes the chosen branch as a frame with the same `args`, or simply moves on.
- A `Call` step that is waited for snapshots the sub's steps (`Arc`) as the call starts ("The sub a call carries out"). It reads its argument words into a `Vars` typed by the parameters and pushes a frame. `$params` in that frame reads those `Vars`, so variables, fields and casts work there unchanged.
- When a frame ends it is popped, and when the stack is empty the run is over. A refusal not under `try` unwinds every frame up to the nearest `try`-marked call, or to the end of the run. The error is prefixed with the sub's name and the step's `line`.

A **run** is that cursor plus its owner: `Owner::Firing(handler index)`, `Owner::Spawned { handler }` or `Owner::Operator { reply, via, exempt }`. Firings keep their place in `Handler.firing`. Spawned calls and operator runs live in a new `Handlers.runs` list and are driven by the same task code. A spawned call's flights hold back events as `detached` flights do now ("Events of a spawned command").

Alternative: inline sub steps into the action at `enable`. Rejected: a call must see the sub as it is when the call starts, operator calls have no `enable`, and inlining hides which sub a failing line came from.

### The operator's runs are answered later

`Handler::command` gets a sibling that may keep the reply. For example, `command_later(&mut self, request, origin, reply, view, now) -> Option<Sender<Response>>` gives the sender back when the module does not take the request. Its default does not take it, so the placement and auto-accept modules are unchanged. `bot.rs::handler_command` tries it first for `Call` and `If`.

The jobs of an operator run carry a new job owner, so that the bot carries them out as the operator's commands through `carry_out`: operator RLV refusals with the override hint, operator log lines and placement mode as the operator's. When the call was the exempt command, every job gets `Standing::Free`. This matches "The exemption SHALL cover everything that command does until it is answered".

Alternative: carry out operator calls in `bot.rs` without the handlers module. Rejected: subs, conditions, lookups and `sleep` already live in the handlers module, and a second engine would drift from it.

### Subs live beside the handlers

`Handlers` gets `subs: Vec<Sub { name, params: Vec<(String, Type)>, steps: Arc<[Step]>, text: String, calls: BTreeSet<String> }>`. Checks:

- **On definition.** The body is parsed with a reader in sub mode, where `this` / `parent` at the sub's own level, `$ev` and `$parent.params` are refused. Each step is then type-checked against an empty event and the parameters as `$params`, with the same checker that `enable` uses. Called subs must exist, and a DFS over `calls` refuses cycles. Commands on handlers are left to run time, as for handlers outside a family.
- **On `enable`.** The checker walks the transitive calls. It checks the arguments against the parameters, the event restrictions (`sent`, `money`, `dialog_closed`, `moved`) on every command reached, and adds the globals that the subs read to the handler's read set, so that `global X delete` is refused as today. The enabled handler records its transitive `calls`.
- **On replacement or delete.** Every enabled handler whose `calls` contains the sub, and every sub that calls it, is checked again against a tentative table. Any failure refuses the change with that error.

### Fields after entity variables

The path reader accepts fields after `$params.N`, `$globals.N` and `$parent.params.N`. When the variable is an `Avatar`, `Object` or `Group`, the value is read as the matching cast would read what the variable holds: by UUID or by name, giving a `lazy<T>`. `uuid` of a value kept by UUID is short-circuited. Where the variable exists when the command is added or set, a field after another type is refused then, as the current error is. Where it does not exist yet, `enable` refuses it, or the sub's definition does.

### Clients

- **`rslbot ctl`.** Its `StepCheck` asks the bot `sub NAME show` for a first word that is no command, caching the answer per run. `call` and `if` (and bare calls) wait without the 90-second limit. `sub NAME PARAM…` with no body, or with `-`, takes the body as `handler NAME action` does, with the text `write the sub body`.
- **Web console.** `body_line` generalises to any outer block. The strip shows the opening line of the outer block, which is now one of `handler N action`, `sub …` or `if …`.
- **XMPP.** `Writing::Lines` keeps any outer block, with the same 10-minute expiry and `cancel`.
- **Startup script.** `startup::read_as` collects the sub names that earlier lines define, to settle bare calls. `Request::Sub` counts as a setting command, while `Request::If` and `Request::Call` do not.

## Risks / Trade-offs

- [The firing loop is rewritten from an index to a cursor, and that loop carries pauses, rate limits, held-back events and `disable`.] → Keep `Cursor` with one frame equivalent to today's index. Land it first, with the whole existing suite green, before `If` and `Call` use it.
- [An operator's long `call` holds a web-console slot or one of the 16 XMPP slots until it ends.] → `spawn call` answers at once, and the spec says so.
- [A future bot version adds a command whose name a sub already has.] → A sub may never take a command's name, so an old startup script fails loudly at load (the definition is refused) instead of silently calling the command. `call NAME` keeps working.
- [Replacing a sub checks every enabled handler again.] → There are few handlers. The check is the same pure function `enable` runs.
- [`$params.boss.name` on an avatar kept by name makes a grid lookup that used to be refused outright.] → The lookup is lazy and has the same 5-second limit and logging, and `quick()` reads without one.
- [The `name` of a one-word account may come back with a last name (`Resident`) that the operator's written text does not have, as in the request's example.] → Documented in the proposal and in `docs/events.md`. Writers can compare with `lower()` or `starts`.

## Migration Plan

No data is migrated: subs are not saved, and existing scripts and actions read as before. Two error texts change: a field after a variable of a non-entity type, and the unknown-command error, which now names `call`. Rollback means deploying the previous binary. A startup script that uses `if` or `sub` would then be rejected at load as having unknown commands.

## Open Questions

- Whether `sub list` should also give each sub's number of commands. This is cosmetic and can follow the first implementation.
