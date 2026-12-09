# Design

## Context

`replace-lists-with-variables` made one kind of variable, kept in two places: the parameters of a handler and the globals. Only the operator changes one. A handler reads its own parameters as `$params.NAME` and the globals as `$globals.NAME`, and nothing else.

What the code has now, in `crates/russel-handlers/src/scripted.rs` and `scripted/vars.rs`:

- `Vars::command(place, name, form: VarForm, user)` carries out a form of the operator's on a `Vars`. Its `set`, `add` and `remove` read their words with `events::read` and then change the variable; `user` names an enabled handler that reads the variable, for `delete` and a changing `type`.
- An action's `handler` command is read in `Handlers::read_step` from `["handler", target, form @ ..]`. It checks `base(target) == base(name)` and knows two forms, `Command::PauseStart { handler: String, keys }` and `Command::PauseReset { handler: String }`. There is no `global` among the commands of an action.
- `Handlers::step` carries out `PauseStart` in place, without a job for the bot: it reads the values of its words, gives the firing up where one is absent, and hands the outcome to `next_or_over`, which writes the line of a refused command.
- `Scope { handler, params, globals }` is what a word is read against; `Scope::new(handler, &self.globals)` is written in 32 places. `Home` is `Params` or `Globals`, and `Word::Var { home, name, lower }` is a variable as a value.
- `Handler::reads(home, name)` and `Handler::variables()` go over the tests, the pause key and `Command::words()` of every step.
- `pause_on` makes `A:pause` by handing the words `handler A pause start KEY...` to `read_step`.
- `check_name` refuses the name `list`.

The user's request for this change: aliases `this` and `parent` inside handlers, `handler this param message set test` as a command of an action, and a child handler reading `$parent.params.<param>`. Two questions were put to the user: there is no `$this.params.NAME`, since `$params.NAME` is that; and the pause helper writes `handler parent pause start`.

## Goals / Non-Goals

**Goals:**

- An action changes a parameter of its family and a global with `set`, `add`, `remove` and `clear`, with written words and `$` values, and `enable` checks the command as it checks any other.
- What an action writes is what the operator would have written: the same variable, the same rules for a list and a set, and a value the operator's `remove` and a test with `in` find.
- `this` and `parent` in an action's `handler` command, kept and shown as written.
- `$parent.params.NAME` wherever `$params.NAME` may stand.
- No variable a handler was enabled against goes away or changes its type under it.

**Non-Goals:**

- `$this.params.NAME`; reading the parameters of a sibling or of another family.
- `type`, `delete` and `show` in an action.
- Arithmetic on a variable, so a counter; a count of a list.
- A `Location` or a `time` as a variable's type.
- Variables saved over a restart.
- An event for a variable that changed.
- A lock that makes a test and a write one step. A pause key does that already (see "A filter reads before the action writes").

## Decisions

### A write is a command of its own, with the words it was written in

`Command::Write { place: WritePlace, name: String, form: WriteForm }`, where `WritePlace` is `Param(Target)` or `Global`, and `WriteForm` is `Set(Vec<Word>)`, `Add(Vec<Word>)`, `Remove(Vec<Word>)` or `Clear`. `read_step` reads it from `["handler", target, "param", param, form @ ..]` and from a new arm `["global", name, form @ ..]`. A form that is `type`, `delete`, `show` or nothing is refused there, with the four forms named. `Display` gives the command back as it was written, and `Command::words()` gives the words of the form, so that the values a write reads are found by `Handler::reads` and `Handler::variables()` and are looked up where they are lazy, with no code of their own.

The alternative was to keep a `VarForm` with its `Vec<String>` and read `$` values out of the strings when the command is carried out. Every other command keeps `Word`s, and `enable` types them; a write should not be the one that does not.

### `Target` for the handler an action names

`enum Target { This, Parent, Named(String) }` replaces the `String` in `PauseStart` and `PauseReset` and is the handler of `WritePlace::Param`. `read_step(name, words)` knows the handler whose action it reads, so it refuses `parent` where `base(name) == name`, and a `Named` of another family as before. `Target::of(&self, own: &str) -> &str` gives the name: `own`, `base(own)`, or the name written. Everything that took the `String` (`check`, `check_pause_starts`, `step`) asks `Target::of` first. `Display` writes `this`, `parent` or the name.

Kept as written and not resolved when read, since `show` must give the action back as the operator wrote it, and a startup script written with `this` should read the same after `handler NAME show`.

`this` and `parent` are refused as a handler's name in two places: `check_name`, so that none is made, and the start of `Handlers::carry_out`, before the form is looked at, so that `handler this show` says that the words belong to an action and not that there is no such handler. `greet:this` stays a name: only the whole name is compared.

### The operator's forms and an action's share the part that changes the variable

`Vars::command` is split. The part that changes a variable takes values that are already read: `Vars::write(place, name, change: Change) -> Result<String, String>`, with `Change::Set(Vec<Kept>)`, `Add(Vec<Kept>)`, `Remove(Vec<Kept>)`, `Clear`, where `Kept` is a `Value` and how a name was written. `Vars::command` reads its words into `Kept`s, as it does now, and calls it; an action makes its `Kept`s from the values of its words and calls it, and drops the answer. So a list keeps a value twice, a set once, `remove` takes out every element written the same and `clear` empties, by the same lines for both. The error for `add`, `remove` and `clear` on a variable that is neither a list nor a set is made by one function, which `enable` calls too.

### What `enable` checks of a write

In `Handlers::check`, beside the arm for `PauseStart`:

1. The handler `Target::of` names exists (`find`), for a parameter.
2. The variable exists there; if not, the error is `Place::none`, which names `handler H param P type TYPE` or `global N type TYPE`.
3. `add`, `remove` and `clear` are for a list or a set.
4. The values, by the variable's type:
   - a list or a set of T: each written word is read with `events::read(T, word)`; each `$` value has a type that fits T (`Type::fits`, the rule of every command), or is a list or a set whose element fits T;
   - `string`: every `$` value fits `string`, as the text of `im` is checked; the words are free;
   - anything else: either written words only, which are joined with single spaces and read as the type, as the operator's `set` reads them, so `set Jane Doe` and `set 128 128 25` work; or one `$` value that fits and nothing beside it.

A written word is read again when the command is carried out; `enable` reads it to refuse what cannot be read. A parameter that is only written is not asked for a value: `Handler::variables()` lists what is read, and the name of a written variable is not a `Word`.

### What a value is kept as

When a write is carried out, each value becomes a `Kept`:

- a written word: `events::read(T, word)`, with the word as how it was written;
- a value read from a variable (`Word::Var`): the value as it is, with `Scope::written` for a name, so a name stays a name and is shown as it was typed;
- an `Avatar`, `Object`, `Group` or `Experience` from an event or from `$me`: `events::read(T, UUID)` of its UUID, so that it equals the one the operator writes as that UUID. A value without a UUID has the command refused;
- any other value: the value `events::read(T, ...)` gives for the same thing written out. Where the value of an event and the value read from a word are already the same `Value`, it is kept as it is; where they are not, it is read from its written form. The invariant is the equality, since `push` on a set, `take_out` and a test with `in` compare with `==`; the task has a test for every type of the table.

A `$` value that is a list gives one `Kept` for each of its values, by the same rules.

By the UUID and not by the name, since a name read from an event may be absent, may be a display name and may change, and the set would hold one avatar twice. The cost is that `show` gives a UUID, and that the name the operator typed and the UUID an action added stand side by side in one set; both match the avatar in a test.

### A write is carried out in `step`, in place

Like `PauseStart`: the values of the words are read with `Word::get`, an absent one gives the firing up through `give_up`, the variable is changed, and the outcome goes to `next_or_over` with the step's `try`. No job is made, so nothing of the RLV checks, of the placement mode or of the operator log is touched; a refused write has the line `next_or_over` writes for every refused command. The values are read before the variable is borrowed to be changed, since the handler whose step it is and the handler whose parameter it is may be the same.

### A filter reads before the action writes

A handler carries out one action at a time, and a firing waits its turn; its filter was read when its event arrived. So `filter add $ev.sender not in $params.seen` with `handler this param seen add $ev.sender` lets two messages through that arrive before the first action runs. This is left so and said in the spec, the README and `docs/events.md`: the pause key `$ev.sender` with a pause is what turns the second away, and a set is for what a pause is not: remembering for good, and remembering what another handler reads.

Reading the filter again when the firing's turn comes was considered. It would change when every test is read, for every handler, and a request that waits would be answered by what the filter says later; not for this change.

### `$parent.params.NAME` is a third `Home`

`Home::Parent`, with `root()` `$parent.params`; `Word::read` reads it as it reads `$params.NAME`, and `Listed::Var` takes it with no change. `Scope` gains `parent: Option<(&'a str, &'a Vars)>`, the name and the parameters of the handler depended on. `Scope::new(handler, &self.globals)` cannot find that handler, so it becomes a method of `Handlers` that takes the handler's index, and the 32 places call that. `Scope::var(Home::Parent, name)` gives two errors: that the handler depends on none, and `Place::Params(parent).none(name)`, which is the error the parent's own `$params.NAME` has.

Checked by `enable`, not when it is written, as `$params.NAME` is: a parameter may be made after the test that reads it. `$parent.NAME` and `$this.params.NAME` are no values, and the error for a root that is none lists the five that are.

### What is in use

`Vars::command` asks `user(name)` for an enabled handler before `delete` and a changing `type`. The closure now answers for:

- a global: an enabled handler that reads it, or whose action writes it;
- a parameter P of H: H enabled and reading `$params.P`; an enabled dependent of H reading `$parent.params.P`; an enabled handler of the family whose action writes P of H, by H's name, by `this` in H or by `parent` in a dependent.

`Handler::writes(place, name)` goes over the steps; the family is resolved with `Target::of`. The error says `reads` or `writes` as it is. A dependent handler counts by its own `enable`, also while the handler it depends on is disabled: it acts again as soon as that one is enabled, with nothing checked in between.

A written variable is held because `enable` checked the write against the variable's type; a type changed afterwards would make the check a lie, and a deleted variable would fail every firing.

### The pause helper writes `parent`

`pause_on` hands `read_step` the words `handler parent pause start KEY...`. An action written with the handler's name keeps working and is shown with the name. The tests that expect the helper's answer and the action of the handler it made are changed: `scripted/tests.rs` (two places), `scripted/tests/pace.rs`, `bot_tests.rs` (two places, one of them `autoreply`).

### What stays as it is

The operator's commands and their answers; what `enable` asks of a variable that is read; `pause start` and `pause reset` but for `Target`; `autoreply` and the auto-accept rules, which write nothing in an action; the order and the pace of actions; `try`, `spawn` and `sleep` before a write, which are read as before any command (`spawn` on a write is carried out at once, as on `pause start`).

## Risks / Trade-offs

- [A value of an event and the same value read from a word may be different `Value`s for some type, and a set would then hold one thing twice] → The invariant is in the design, and one test goes over every type a variable may have: an action adds a value of an event, the operator adds the same written out, and the set holds one. Where they differ, the value is read from its written form.
- [A handler named `this` or `parent` in someone's startup script stops the bot] → The error says what the words are for. The names are unlikely, and the README lists them with `list`.
- [`show` gives UUIDs for avatars an action added] → Said in the README; a name beside each needs a lookup, which `show` has none of.
- [A test and a write are not one step, so a handler may act twice on two quick events] → Said where the pattern is shown, with the pause key that prevents it.
- [A set an action fills grows without end] → `clear` by the operator or by another handler of the family; nothing is saved, so a restart empties it. A limit waits until one is needed.
- [32 places change from `Scope::new` to the method] → A change of one line each, with no behaviour in it; the tests of `replace-lists-with-variables` run unchanged after it, which the task checks before anything else is built on it.
- [An action that writes a global every other handler reads makes the order of two handlers' actions matter] → Each handler carries out one action at a time and a write is one step; what is read is what was last written. Said in `variables`.

## Migration Plan

A startup script needs a change only where a handler is named `this` or `parent`: another name. A handler the pause helper makes is shown with `parent` in its action; one written by hand with the name keeps working. Rolling back is the old program; a script that uses the new commands stops it at the first of them.

## Open Questions

- Whether `handler NAME show` and `param PARAM show` should name an avatar kept by its UUID where the name is known already. They do not; it would be the first lookup in a `show`.
- Whether a variable should say when it changed, as an event. Nothing asks for it yet.
- Whether a set an action fills should be saved. It is the first thing a restart loses that the config cannot bring back.
