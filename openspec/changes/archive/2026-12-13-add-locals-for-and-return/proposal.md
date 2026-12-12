# Proposal

## Why

Handler and sub bodies can now choose between commands, but they cannot keep a value of their own, go through the elements of a list, or stop early. Anything a body works out has to go into a global or a handler's parameter, which every other firing then shares. Acting on each avatar nearby, or on each element of a set, takes one handler per element or is not possible at all. A sub cannot take a set of avatars, so a list of people has to sit in a global under an agreed name. The auto-accept of script permissions has the same limit: it is a filter, so a request that asks for one permission with a rule and one without waits whole. The user wants such a request to get the permissions its rules cover.

## What Changes

- **Local variables**: `local NAME type TYPE` declares a variable of the innermost block it stands in: a handler or sub body, an `if` branch or a `for` body. It lives until that block ends. `local NAME set|add|remove|clear ...` changes it as `global NAME ...` changes a global, and `$locals.NAME` reads it wherever `$globals.NAME` may stand, in templates too (`${locals.NAME}`). Locals are typed when the body is checked (`enable`, sub definition, top-level block), so a `$locals.NAME` that names no local in scope is refused there. Each firing, call and top-level block has its own locals, and no command outside the block sees them. At the top level of the startup script a local belongs to the script and lives until the script ends, and `local` is a setting command there. Outside every block anywhere else (the prompt of `rslbot ctl`, the web console, XMPP, the control socket) `local` is refused.
- **`return`**: ends the handler action, the sub or the top-level block it stands in. The action, the call or the block has then succeeded. A `return` in a sub ends only the sub: its caller goes on after the call. `try` and `spawn` do not stand in front of `return`, and it takes no value.
- **`for` blocks**: `for NAME in VALUE` opens a block that `end for` (or `end`) closes. Its lines are carried out once for each element of VALUE, in order, with the element in the local `NAME`. VALUE may be a list or a set variable (`$params`, `$globals`, `$parent.params`, `$locals`), a list the bot keeps (`$friends`, `$groups`, `$nearby.avatars`, `$nearby.objects`, which the loop waits for as a filter does), or a list of values of the event (`$ev.permissions`, `$ev.granted`, `$ev.kinds`, `$ev.buttons`). The elements are read once, when the loop starts. A `for` block stands wherever an `if` block does: in bodies, and at top level, where it is one command.
- **Lists and sets as sub parameters**: `sub greet avis:set<Avatar>` is allowed. A call hands such a parameter a copy of a list or a set value of the same element type: a variable, a local, a list the bot keeps or a list of values of the event. A list given for a set loses its repeated elements. A written argument is refused for such a parameter.
- **`accept` with the permissions to grant**: in an action, `accept $ev KIND...` grants a script permission request only the kinds it names that the request asks for. A KIND may be written out, or be a `RequestKind`, or a list or set of them. The rest of the request is not granted, and the request is answered and forgotten. With no kind left, the command is refused and the request goes on waiting.
- **Auto-accept of script permissions grants what the rules cover.** The handler `accept-script` no longer turns away a request that one of its permissions' rules does not cover. Its action, which the short form writes, builds the set of permissions whose rules match, with one `if` block per permission into a local. It ends with `return` when the set is empty, adds what RLV grants with a `for` over `$ev.granted`, and then does `accept $ev $locals.grant`. **BREAKING:** a request for `anim` (rule `all`) and `controls` (no rule) used to wait whole, and is now granted `anim` alone. The operator can no longer grant the rest of it with `accept`. `handler accept-script show` gives the action's `if` blocks where it gave filter expressions. `accept-script` now fires for every script request, which counts towards its rate limit and writes its line to the operator log.

The request's examples, as they will work:

```
for av in $nearby.avatars
   say $"Hello, ${locals.av.display_name}!"
end for

sub greet avis:set<Avatar>
   for av in $params.avis
       im $locals.av "Greetings to our faithful subscriber"
   end for
end sub

local subscribe_list type set<Avatar>     # in the startup script
local subscribe_list add "Bob" "Alice"
call greet $locals.subscribe_list
```

(The request writes `im $av`. Locals are read only as `$locals.NAME`, as the user confirmed. At the prompt of `rslbot ctl` the last three lines need a block around them, such as an `if` or a `for`.)

Not in this change: `break` and `continue`; `while`; values that a sub or `return` gives back; locals read as a bare `$NAME`; `local` or `for` in a filter or a pause key; `accept KIND --only ...` for the operator; granting part of a request that also asks for a permission with no kind (to take money, to teleport), which stays unkept; a change to what RLV's `acceptpermission` accepts by itself.

## Capabilities

### New Capabilities
- `local-variables`: `local NAME type TYPE` and its other forms, the block a local lives in, `$locals.NAME` in values and templates, typing at check time, and where `local` is refused.
- `for-blocks`: the `for NAME in VALUE` / `end for` block: what it may go through, when the elements are read, its loop variable, where it stands, how it is checked, carried out, shown and written through each interface.
- `return-command`: `return` in actions, subs and top-level blocks, and what it ends.

### Modified Capabilities
- `subroutines`: "Parameters of a sub" allows lists and sets. "The arguments of a call" says what such a parameter takes. "The name of a sub" reserves `for`, `local`, `return` and `locals`. "The commands of a sub" takes `for` blocks, `local` and `return`.
- `if-blocks`: "The commands of a branch" takes `for` blocks, `local` and `return`. "What a top-level condition reads" lets a condition read the locals of the block around it.
- `handler-bodies`: "Closing a block" adds `end for`. "Each line is checked as it is entered" checks `for` lines. "A body with blocks shown" shows `for` blocks.
- `startup-script`: "Setting commands run before the first login" adds `local`.
- `event-handlers`: "Commands an action may use" adds `for` blocks, `local` and `return`. "Values in a command" and "A variable as a value" add `$locals.NAME`. "Answering a request" adds `accept $ev KIND...`.
- `bot-events`: "Lists of values" lets `for` go through a list of values.
- `permission-requests`: "Auto-accept rules", "Deciding a request", "Accepting a request", "Script requests for several permissions", "Exceptions of a rule" and "A rule's handler that the operator changes" describe the new `accept-script` and its partial grant.

## Impact

- `crates/russel-core/src/body.rs`: a `For` frame, and `for`, `end for`, `local` and `return` in `kind()`. A top-level `for` becomes a `Pending` (`["for", TEXT]`). `end` error texts list `end for`.
- `crates/russel-core/src/control.rs`, `startup.rs`: a `For(String)` and a `Local` request. `local` is a setting command of the script, and `local` and `return` outside a block are refused with their own texts elsewhere. The handlers module keeps the locals of the startup script until the script ends. `Request::Accept` carries an optional set of kinds to grant.
- `crates/russel-core/src/commands.rs`, `perms.rs`: granting a mask cut down to the named kinds, and an answer that names what was granted and what was not.
- `crates/russel-handlers/src/scripted.rs`, `scripted/vars.rs`: `Command::For`, `Command::Local`, `Command::Return`, and `Command::Accept` with kinds. `Home::Locals`. A static stack of local types threaded through `check_steps`. Frames carry their locals and loop state. `Cursor` learns to repeat a loop frame and to return. Sub parameters of list and set types, with copying of list values into a call.
- `crates/russel-handlers/src/scripted/rules.rs`: `accept-script` is written as an action with one `if` block per script permission. Rules are read from those blocks' conditions instead of from the filter, and the operator's lines after the short form's `accept` are kept.
- `crates/russel-handlers/src/scripted/template.rs`: the `locals` root in `${...}`.
- `crates/russel-bot/src/ctl.rs`, `crates/russel-web`, `crates/russel-xmpp`: prompts and line checks count `for` blocks, and the help lists change.
- `README.md`, `docs/events.md`: locals, `for`, `return`, list parameters, `accept $ev KIND...`, and an "Upgrading" note for the auto-accept change.
