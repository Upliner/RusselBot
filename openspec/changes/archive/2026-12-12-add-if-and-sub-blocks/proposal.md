# Proposal

## Why

A handler's action today is a straight list of commands, and the filter is the only place the bot decides anything. To act differently on one event, the operator has to split the logic across several handlers with copied filters. Commands that several handlers share have to be written out in each of them. This change adds `if` blocks to choose between commands, and subs: named bodies with typed parameters that actions and the operator call by name.

## What Changes

- **`if` blocks**: the line `if CONDITION` opens a block. Lines `elif CONDITION` and `else` split it into branches, and `end if` (or `end`) closes it. A condition is written as a filter expression is (`handler NAME filter expression`): tests joined with `and`, `or`, `not` and brackets, read with the same three outcomes. The first branch whose condition holds is carried out. A condition that does not hold, or is not decided, passes to the next branch, and `else` is carried out when none held. An `if` stands:
  - in a handler body, where its conditions read the firing's values and `enable` checks them against the event;
  - in a sub body, where its conditions read the sub's parameters;
  - at top level (startup script, `rslbot ctl`, web console, XMPP control contact, control socket), where the whole block is one command and its conditions may read only what needs no event or handler: `$globals`, `$me`, the lists the bot keeps and lookups of the grid.

  The branches take the commands an action may use, `call` and nested `if` blocks. `try` and `spawn` do not stand in front of `if`. `handler NAME show` and `sub NAME show` give an `if` block with its branches indented.
- **Subs**: `sub NAME PARAM:TYPE...` opens a block whose lines are the sub's body, closed by `end sub` (or `end`). The bot keeps subs as it keeps handlers: they are made, changed, listed (`sub list`), shown (`sub NAME show`) and deleted (`sub NAME delete`) through every interface, and they are not saved across a restart. A parameter's type is one that a variable takes, other than a list or a set. In the body, `$params.NAME` reads the argument. A sub has no event and no handler of its own, so `$ev`, `$parent.params`, `this` and `parent` are refused in it. The body is checked against the parameter types when the sub is defined. A sub may call only subs that exist, and a change that would make a cycle of calls is refused.
- **Calls**: `call NAME ARG...`, or just `NAME ARG...` when `NAME` is a sub the bot has, carries out the sub with one argument per parameter. An argument is written out and read as the parameter's type, or, in a body, is a `$` value of that type. `try` and `spawn` stand in front of a call as they do in front of any command. A call from an action is carried out as the handler's commands are, and `enable` checks its arguments and the sub's commands against the handler's event (for example, that a `sent` handler sends no `im` through a sub). A call from the operator is carried out as the operator's commands are, and is answered when the sub has ended. While an enabled handler calls a sub, deleting the sub, or changing it so that the handler would no longer be enabled, is refused, naming the handler. A sub's name is never a command's name. `call` lets a body name a sub that does not exist yet, and makes plain that the word is a sub.
- **Fields of an avatar, an object or a group kept in a variable**: a parameter, a global or a sub's parameter of the type `Avatar`, `Object` or `Group` may now be followed by a field and the methods of a lazy value, as `$params.boss.name`. The value is looked up as `into<Avatar>()`, `into<Object>()` or `into<Group>()` would look it up, and `uuid` is read without a lookup when the value is kept by UUID. Today only `lower()`, `count()` and `into<T>()` may follow a variable; that stays so for every other type.
- **Blocks and their closing words**: `end if` and `end sub` join `end action` and `end with`. `end KIND` closes the innermost block of its kind, together with every block opened inside it. `elif`, `else` and `end if` close the `with` blocks opened in the branch they end. A sub body is a scope of its own for the dots of `with`, as a handler body is. The prompts of `rslbot ctl`, the web console and XMPP count `if` and `sub` blocks, as they count the others.
- **Startup script**: `sub` is a setting command, so subs exist before the first login. A top-level `if` and a `call` are not setting commands. A line whose first word names a sub that an earlier line of the script defines is a call of it.
- **`rslbot ctl` and long answers**: `rslbot ctl` waits for the answer of a `call` or a top-level `if` without its 90-second limit, since a sub may sleep. A `sleep` inside a sub or an `if` block is carried out by the bot as part of that command, also when the command came through the control socket, the web console or XMPP.

The request's example, as it will work:

```
sub invite_if_name_matches av:Avatar name:string
    if $params.av.name == $params.name
        group invite MyGroup $params.av
end sub                       # closes the if block as well
spawn call invite_if_name_matches "Jane Doe" "Jane Doe"
```

(`$params.av.name` is the avatar's legacy name as the grid gives it. For a one-word account it may come back with a last name, `Resident`, that the written text does not have, so the scenarios use a two-word name.)

## Capabilities

### New Capabilities
- `if-blocks`: the `if` / `elif` / `else` / `end if` block: its lines, conditions as filter expressions, which branch is carried out, where it stands (bodies and top level), how it is checked, shown and written through each interface.
- `subroutines`: subs: defining (block and one-line forms), names and typed parameters, `sub list` / `show` / `delete`, checking at definition, calls with and without `call`, arguments, carrying out as the caller's commands, `try` and `spawn`, answers, the operator log, cycles, and changes while enabled handlers call a sub.

### Modified Capabilities
- `event-handlers`: "Commands an action may use" takes `if` blocks and calls, and its checks for `sent`, `money`, `dialog_closed` and `moved` handlers look into branches and called subs. "Enabling a handler" checks conditions and calls. "The tests of an expression" lets an `if` take an expression. "A variable as a value" lets a field follow an `Avatar`, `Object` or `Group` variable. A new requirement, "An avatar, an object or a group kept in a variable, with a field", covers that. "The parameters of the handler depended on" changes its field scenario.
- `handler-bodies`: "Closing a block" adds `end if` and `end sub`. "Each line is checked as it is entered" checks `elif` / `else` placement and asks the bot about a first word that may be a sub. "A body with blocks shown" shows `if` blocks.
- `with-blocks`: "A handler body is a scope of its own" covers sub bodies too. "Closing a with block" covers `if` branches and sub bodies.
- `startup-script`: "Script lines" takes `if` and `sub` blocks and calls by a sub's name. "Commands the script takes" adds `call` and `if`. "Setting commands run before the first login" adds `sub`.
- `ctl-shell`: "Blocks at the prompt" takes `sub` and `if` blocks. "Each line at the prompt is checked" asks the bot about a first word that may be a sub.
- `control-socket`: "Control client subcommand" asks for the body of `sub NAME PARAMS...`, reads it with `-`, and waits for `call` and `if` without the 90-second limit.
- `command-timing`: "Where sleep is taken" adds sub bodies and `if` branches.

## Impact

- `crates/russel-core/src/body.rs`: the block stack gets `If` frames (with their branch state) and `Sub` frames. `kind()` reads `if`, `elif`, `else`, `sub` and `end if` / `end sub`. Closing by kind, scopes for dots, prompts and `open_lines` follow. `LineChecker` writes sub bodies and top-level `if` blocks as well as handler bodies.
- `crates/russel-core/src/control.rs`: new requests `Sub` (define / list / show / delete), `Call` and `If`. An unknown first word becomes a call request for the handlers module to settle. `CTL_USAGE` and the help list change.
- `crates/russel-core/src/startup.rs`: the script reader knows the subs earlier lines define. `sub` is a setting command, and `if` and `call` are not.
- `crates/russel-core/src/bot.rs`, `handler.rs`: an operator's `call` or `if` is answered when the run ends. The `Handler` trait gets a way to answer a command later, and the run's commands are carried out as the operator's, with the RLV standing and override of the operator's command.
- `crates/russel-handlers/src/scripted.rs` (and `scripted/rules.rs`, `vars.rs`): `Step` gets `If` and `Call`. The firing's flat step index becomes a cursor over nested steps and call frames. Conditions reuse the filter's `Expr` reading with its lookups. Subs are kept beside the handlers, with checks at definition, at `enable` and on change or delete. Variables of entity types read fields through the lazy lookups that casts use.
- `crates/russel-bot/src/ctl.rs`: prompts and line checks for `if` / `sub` blocks, asking the bot whether a word names a sub, `-` for sub bodies, and no time limit for `call` / `if`.
- `crates/russel-web` (hub, `app.js`) and `crates/russel-xmpp/src/gateway.rs`: the per-page and per-owner block state takes `if` and `sub` blocks, the strip shows them, and the help list changes.
- `README.md`, `docs/events.md`: `if`, subs, calls, fields of variables.
