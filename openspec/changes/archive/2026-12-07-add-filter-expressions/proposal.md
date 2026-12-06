## Why

A filter is tests that all have to hold, and what would be an alternative is a second handler. That was enough until `perms autoaccept` became a short form over such handlers: "this object or its owner", and "every permission asked for is accepted from this sender", take one handler for each alternative or cannot be said at all, and requests wait that the rules as they were written accept. `docs/events.md` left `handler NAME filter expression` for a later change from the start, and names it as what closes those gaps.

## What Changes

- **`handler NAME filter expression EXPRESSION...`** adds an expression to a handler's filter: tests joined with `and` and `or`, with `(` and `)` around a part, each a word of its own. `&&` is read as `and` and `||` as `or`; `and` binds before `or`. A filter is then a numbered set of tests and expressions that all have to hold, and `filter remove N` and `filter clear` take either.
- **A test in an expression is a test like any other**: written, checked at `enable` and read as one that `filter add` takes. One that reads an absent value does not hold, and the expression holds only where it holds without that test. An expression has no `not` of its own, since every operator has its negative form and `not` over an absent value would let through what the tests keep out.
- **`handler NAME show` gives an expression back** with the words `and` and `or` and the brackets as they were written.
- **The `perms autoaccept` short form is rebuilt on expressions.** A kind has one handler: `accept-group` and `accept-experience` say "the sender, or the group", "the owner, the object, or the experience" in one expression, and their dependent handlers go. The four script permissions share the one handler `accept-script`, which reads a request permission by permission: for each permission whose rule is not `all`, the request does not ask for it, or RLV grants it, or the sender is in that permission's lists.
- **What the short form accepts comes back to what the rules say** in these cases, which have waited since `add-autoaccept-short-form`:
  - a script request for several permissions, when the sender is accepted for each of them, by a list or by `all`;
  - under `acceptpermission`, a request that asks for `attach` or `controls` beside another permission that is auto-accepted;
  - a sender who is an exception of a script permission the request does not ask for;
  - a group's object, for a kind that has an avatar as an exception.
- **BREAKING for a startup script that names what the short form made before**: the handlers `accept-anim`, `accept-attach`, `accept-controls` and `accept-camera`, every handler `accept-KIND:object`, `accept-group:group` and `accept-experience:experience`, and the list `accept-script-kinds` are no longer made. The lists of entries and of exceptions keep their names.

Not in this change: a test that a value is present or absent, so an object whose owner the grid has not confirmed still waits once its kind has an avatar as an exception; a name entry for an inviter the grid does not find; `not` over an expression; an expression in a pause key or an action.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `event-handlers`: a filter holds expressions beside tests; how an expression is written, checked, read and shown.
- `permission-requests`: the handlers and lists a rule is kept as, with one handler for a kind and one for the script permissions; exceptions as tests and expressions; where the handlers still accept less than an entry says.
- `rlv-restrictions`: under `acceptpermission`, `attach` and `controls` count as auto-accepted again in a request that asks for more.

## Impact

- `crates/russel-handlers/src/scripted.rs`: a filter's entries, the reader of an expression, its check at `enable`, how it holds for an event, and how it is shown; the lists an enabled handler names read from expressions too.
- `crates/russel-handlers/src/scripted` (the short form of `perms`): the shape of a rule in handlers and lists, read and written with expressions; the handlers and the list that are no longer made.
- `crates/russel-core`: nothing; `events.rs` already has `permissions`, `granted` and an object's `owner` as a filter reads them.
- `README.md` (filters, the `perms` commands, "Upgrading"), `docs/events.md`, `russelbot.example.toml`, `docs/test-rig.md`.
- A filter that works today works unchanged. An operator who wrote handlers by hand for the cases above, as "Upgrading" advised, may delete them: the short form accepts those requests again, and a request that two handlers accept is accepted once.
