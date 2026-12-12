# Design

## Context

See proposal.md for the motivation and specs/ for the behaviour. This change builds on what `add-if-and-sub-blocks` put in place:

- `body::Reader` (`crates/russel-core/src/body.rs`) is the one block reader for every interface. Its stack has `Frame::With`, `Frame::Body`, `Frame::If { has_else }` and `Frame::Sub`. `kind()` classifies a line, and the outer block of a top-level `if` or `sub` becomes a `Pending` command (`["if", TEXT]`, `["sub", NAME, PARAM…, BODY]`). `LineChecker` drives line-at-a-time input for `rslbot ctl`, the web console and XMPP.
- `russel-handlers/src/scripted.rs` parses a body into `Vec<Step>`. `Command::If { branches, otherwise }` and `Command::Call { sub, args }` nest steps in `Arc<[Step]>`. Bodies are checked statically by `check_steps(steps, scope, fail)`: at `enable`, at sub definition and when a top-level block is sent. `Scope` carries the event definition, `params`, `parent`, `globals` and `sub`.
- A firing or a `Run` (a spawned call, or the operator's call or `if`) walks a `Cursor`: a stack of `Frame { steps, at, args, sub, called }`. `enter` pushes a branch, `call` pushes a sub (`called: true`), `advance` pops frames that ended, and `unwind` drops to the caller when a sub's step is refused. `scope_in(at)` builds the `Scope` for the frame on top.
- Variables are `Vars` of `Var { name, ty, value, written }` (`scripted/vars.rs`). `Home::{Params, Globals, Parent}` is the root a `Word::Var` reads, and `vars.write(place, name, Change)` carries out `set` / `add` / `remove` / `clear` for the operator and for actions alike.
- `accept $ev` in an action becomes `Request::Accept { kind, who: Some("#N"), pay: None }`, and the bot grants a script request with `grant_permissions(object, item, mask)`. The mask is the request's own (`Ask::Script { mask, .. }`), and `perms::permission_names(mask)` names it in the answer.
- `scripted/rules.rs` is the short form of `perms`. It keeps a kind's rule as entries (`Part`s) in the filter of `accept-KIND` / `accept-script`. `read_rule` reads `all` from the absence of the entry on the kind's sets, and `sync_entries` adds and removes the short form's parts while keeping the operator's.

## Goals / Non-Goals

**Goals:**
- Locals, `for` and `return` reuse the cursor and `check_steps`. A flat action, an `if` and a call behave exactly as today.
- Locals are typed statically, so that a body that names a local wrongly is refused when it is checked, as a wrong global is.
- The partial grant of `accept-script` is written in the scripting language itself. The only new primitive is `accept $ev KIND...`.

**Non-Goals:**
- `break`, `continue`, `while`, and `return VALUE`.
- Locals at the prompt or over a socket outside a block, which would need a lifetime tied to a client session.
- Lazy iteration: a `for` reads its elements once.
- Changing what RLV's `acceptpermission` accepts by itself, or keeping requests that ask for permissions with no kind.

## Decisions

### The block reader gets `For`, and knows `local` and `return`

`Frame::For` joins the stack. `kind()` reads `for NAME in VALUE` (exactly four words before a comment, NAME a variable name and `in` written out) as `Kind::OpensFor`. It reads `end for` as `Close::For`, and refuses `try`/`spawn` in front of `for` as it does for `if`. `for` is a block, not a scope for the dots of `with`, just as `if` is not. A top-level `for` becomes `["for", TEXT]`, where TEXT is `NAME in VALUE` and then the lines, like `["if", TEXT]`. The `end …` refusal text names `end for`.

`local` and `return` are ordinary lines inside a block. Outside every block, `kind()` gets a flag saying whether the reader runs for the startup script. Only the script takes `local` there, and `return` is refused everywhere outside a block. These checks sit in the reader so that `rslbot ctl`, the web console and XMPP refuse them as the line is entered.

Alternative: parse `for` in the handlers module only. Rejected: the prompts, `end for` and the checks as a line is entered all live in the reader.

### Steps: `For`, `Local`, `Return`, and `Accept` with kinds

`Command` gets:
- `For { var: String, over: Word, body: Arc<[Step]> }`, where `over` is read as a value word that may be a list: a list or set variable, a kept list with its method, or a list of values of `$ev`. `Word` already reads kept lists for `in`, so `over` reuses `ListSide` / `Listed` instead of a new reader.
- `Local { name: String, form: LocalForm }`, where `LocalForm` is `Type(Type)` or one of the `WriteForm`s that `global` uses in an action.
- `Return`.
- `Accept { request: Word, kinds: Vec<Word> }` in place of `Accept(Word)`. An empty `kinds` means the whole request, as today.

`Step::lines()` shows them as the specs say, and `Step::deep` walks the bodies of `For` as it walks the branches of `If`. So `Sub::calls_in`, `reads` and `writes_global` see inside loops with no further change.

### Locals: a static scope in checking, a frame property at run time

**Checking.** `Scope` gets `locals: &LocalScope`. `LocalScope` is a small persistent stack of `(name, Type, line)` with a marker per block. `check_steps` walks a block with its own child `LocalScope`. A `Local { Type }` adds to it and is refused when the name is already visible (see `local-variables`, "One name once in scope"). Any other `Local` form and every `$locals.NAME` look the name up. A `For` checks `over`, then checks the body with the loop variable declared in a fresh child. `If` branches each get a fresh child. A `Block` (a nested handler body) and a `Call` into a sub start from an empty `LocalScope`, because neither sees the caller's locals. `Word::ty` resolves `Home::Locals` through the scope, so templates (`${locals.x}`) and conditions (`check_expr`) type-check through the same path.

**Running.** `Frame` gets `locals: Vars`. `Cursor::enter` (a branch) and the for frame (below) push a frame with empty locals. A `$locals.NAME` read looks through the frames from the top down and stops at the first `called` frame, the sub's own, or at the bottom. A write goes to the frame where the name was found, and a `type` form puts the local in the top frame. `scope_in` gives `Scope` that view of the frames. Popping a frame drops its locals, so a local ends when its block ends.

**Startup script.** Today a command of the script reaches the handlers module as `Origin::Operator`, and nothing says it came from the script. `bot.rs` marks the script's commands: around each command of the script, the head and the rest alike, it calls `Handler::in_script(true)` and then `in_script(false)`, so that whatever the handlers module is handed in between, by `command` or by `command_later`, is known to be the script's. The origin stays `Operator`, and no other check changes. (A new `Origin::Script` was weighed: it would have to be matched as `Operator` in every check of `commands.rs` and the handlers, and `command_later` carries a `Standing`, not an `Origin`.) The handlers module keeps `script_locals: Vars` for those. A top-level `local` from the script arrives as a new `Request::Local { name, form }` and writes there. A top-level call, `if` or `for` of the script is checked and run with `script_locals` as the outermost frame's lookup target. The bot tells the handlers module when the script has ended (`Handler::script_ended`, called by `bot.rs` after the last command of the script, and when a refusal stops the script), and the locals are dropped then. `local` joins the setting commands in `startup.rs`.

Alternative: one flat `Vars` per run, with renaming for nested blocks. Rejected: block lifetimes would need bookkeeping on every `advance`, where frames already give them.

### `for`: a looping frame

`Frame` gets `each: Option<Each { var, elements: Arc<[Value]>, next: usize }>`. `step_for` reads `over` once. A list or set variable gives its values. A list of values of the event gives its `Value::List`. A kept list is read as a test on the right of `in` reads it: with `get()` (the default) or `must()` a list that is not ready gives `Stepped::Needs(need)`, so that the step is read again once the lookup ends, as a waiting `if` condition is; `quick()` gives an empty list; `must()` that fails gives up the run, and `get()` that fails logs a line and gives an empty list. With no elements the step goes on with `Next`. Otherwise it pushes a frame over the body with `each` set and the first element in its locals, and returns `Entered`.

`Cursor::advance` changes only where a frame ends. When the ended frame has `each` with elements left, it resets `at` to 0, clears its locals, puts the next element in the loop variable and stays. Otherwise it pops, as today. Refusals and `unwind` need no change: a refused step pops the loop frames with the rest.

### `return`

`Cursor::ret()` truncates the frames to below the innermost `called` frame and advances the caller past the call step. With no `called` frame it clears every frame, so `step()` gives `None` and the run ends with success. That is how a firing ends today when it runs out of steps, so the pause starts and the operator's run is answered. A spawned call's own frames start with a `called` frame, so `return` ends the spawned sub alone. `try` and `spawn` in front are refused by the reader.

### Lists and sets as sub parameters

The check in `define_sub` that refuses `list<T>`/`set<T>` goes. `check_args` accepts, for such a parameter, a word whose type is a list or set of the element type, a kept list of that element type, or a list of values. A written word is refused with the text of `subroutines`, "A list or a set as an argument". `step_call` reads such an argument into a `Value::List` and, for a set parameter, writes it through `vars.write(.., Change::Set(..))`, which drops repeats, instead of `vars.put`. A kept list argument may need a lookup, so `step_call` returns `Stepped::Needs` for it in the same way as `step_for`. Inside the sub, `$params.NAME` of a list type reads as any list variable does. Writes to a sub's parameters are already impossible, since an action writes only `handler … param` and `global`.

### `accept $ev KIND...` and the cut-down mask

`Request::Accept` gets `only: Option<Vec<perms::Kind>>`. The action's `Accept { kinds }` resolves its words at run time: written kinds, `RequestKind` values, and the elements of list values. They become `only`. `Commands::grant` intersects the request's mask with the bits of the kinds in `only`, using the bit table in `perms.rs` (`anim` = `0x10 | 0x8000`, and so on). It refuses an empty intersection before anything is sent, and puts the request back so that it goes on waiting. The answer names what was granted and what was not: `granted OBJECT: trigger animations; not granted: take controls`. The operator's text form of `accept` does not get the field, which is reachable only from an action (see proposal, "Not in this change").

### `accept-script` as a script

`rules.rs` stops keeping script permissions in the filter of `accept-script`. The kind's `Part`s move into the condition of one if block per permission, in the action that "The action of accept-script" gives:

```
local grant type set<RequestKind>
if $ev.permissions contains anim and ( $ev.sender.person in $params.anim_avatars or $ev.sender in $params.anim_objects )
  local grant add anim
end if
… attach, controls, camera …
if $locals.grant is empty
  return
end if
for kind in $ev.granted
  local grant add $locals.kind
end for
accept $ev $locals.grant
```

For each kind the condition is `$ev.permissions contains KIND` joined with `and` to the entry on the sets (left out for `all`) and the exception entries, each in brackets where it is an `or`. `read_rule` reads a script kind's rule from the condition of the if block that opens with `$ev.permissions contains KIND` instead of from `handler.filter`, and a kind with no such block has an empty list; `entries_in` reads the sets as before. `write_script_action` regenerates the short form's lines for all four permissions, each with its rule as it reads now, and keeps every step after the first `accept $ev $locals.grant`. If the operator removed that step, the short form's lines go in front. The lines are written as text, the kept steps as `show` writes them, and the whole is read by the reader of an action, so the line numbers and the brackets come out as for an action the operator writes. The result is checked by `check()` as any action is, so a mistake in the generator fails the short form's own tests at once.

Why this order: the empty test comes before what RLV adds, so that a request no rule covers waits whole, as it does for a bot without `accept-script` (see `permission-requests`, "Nothing but what RLV grants"). Dropping the `or $ev.granted contains KIND` that `attach` and `controls` had keeps RLV grants out of the decision.

Alternatives considered:
- Keep the entries in the filter as one big `or` expression and add the partial grant in the action. Rejected: the same conditions would sit in two places, and `perms status` would have to choose one of them.
- A fixed action with the rule `all` kept as data (for example a set `all_kinds`). Rejected: it changes how every rule is read, for the other kinds too, and the operator would see a parameter that no command fills.
- A filter that lets `accept-script` fire only when some rule covers the request. Rejected for the same reason as the first alternative. The cost is a firing, a log line and a count towards the rate limit for every script request (see Risks).

### Where the rest of `$locals` is refused

A filter test, a pause key and a kept template (`$$params.x` with `${locals.y}` inside) have no block, so `Word::read` takes the `locals` root and `check_filter` / the pause key check refuse it with the text of `event-handlers`, "A local in a filter". A kept template is typed as its value is read, when there is no static local scope, so a `locals` root inside it is refused at that point.

## Risks / Trade-offs

- [A request granted in part cannot be granted the rest later] → The user chose this. The operator log line names what was not granted. "Upgrading" in the README says so and shows how to get the old behaviour: a filter test on `accept-script`, such as `$ev.permissions not contains controls`, makes requests with that permission wait whole.
- [`accept-script` fires for every script request, so it writes a log line and counts towards its 50-a-minute limit even when it grants nothing] → Script requests are rare next to the limit. `perms status` shows the handler as off when the limit is reached, as today. The README names the trade-off.
- [Operator's own filter tests or action lines on `accept-script` from before this change] → Filter tests are kept, and they are the operator's now, since the short form owns none. An action the operator replaced gets the short form's lines in front of it. "Upgrading" says so.
- [`$nearby.objects` can be long, and a body with `sleep` over it runs for a long time] → It is one firing, and `handler NAME disable` ends it as it ends any sleeping firing. Nothing new is needed.
- [A local named like a later global or parameter] → They live in different roots (`$locals` and `$globals`), so there is no clash.
- [Subs or handlers named `for`, `local` or `return` that exist in startup scripts today] → They become refused names, and the script fails at that line with the name's error. "Upgrading" lists them.

## Migration Plan

Nothing is saved, so nothing is migrated at run time: at the next start the handlers are made again from the config and the startup script. A startup script that checks `handler accept-script show` output, or adds to the filter expressions that the short form used to write, needs the lines that "Upgrading" lists. Rollback is the previous build. The scripting features are additions and change nothing for bodies that do not use them.
