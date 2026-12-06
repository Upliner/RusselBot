## Why

`perms autoaccept` is the last feature that `docs/events.md` set out to replace (question 8). It is a handler written in Rust with rules of its own, beside scripted handlers that can now answer every request: two ways to say who is accepted, of which only one can be read with `handler list`, given a pause or a further command, or switched off for one kind. The `autoreply` command went the same way in the first change of the plan.

## What Changes

- **`perms autoaccept` and `perms revoke` become a short form** over scripted handlers and lists of `value-lists`, as `autoreply` is over the handler `autoreply`. For a kind they make, when there is none, a handler `accept-KIND` for the kind's `request` event with the action `accept $ev`, and keep the kind's entries in lists that its tests name: `accept-KIND` for avatars, and beside it lists for objects, groups and experiences where the kind has them, each with a dependent handler such as `accept-anim:object`. Exceptions are lists named `except-...` and `not in` tests.
- **The rule `all`** is a handler `accept-KIND` without its test on the list. For the four script permissions it is the kind's name in the list `accept-script-kinds`, which the one handler `accept-script` tests with `$ev.permissions in accept-script-kinds`: a request that asks for several permissions is accepted when every one of them has the rule `all`.
- **`perms status` reads the rules off the handlers and lists**, in the form it has today, and says when a handler a rule needs is disabled.
- **The `[perms]` tables of the config** set the same handlers and lists up before the startup script runs.
- **The handler written in Rust that held the rules is removed.** `rslbot` makes its bot without it.
- **BREAKING: what is accepted changes where an ordinary test is stricter than an entry was.**
  - A script request for several permissions of which one has a list as its rule waits, also when the sender is on every list.
  - While `acceptpermission` is in force, a request that asks for `attach` or `controls` together with another permission is no longer accepted because the other one is auto-accepted; it needs every permission it asks for to have the rule `all`.
  - An exception of one script permission with the rule `all` keeps its sender out of every request `accept-script` accepts.
  - Once a kind has an exception that is an avatar, a request with no avatar behind it (a group's object, an object whose owner the grid has not confirmed) waits.
  - A name entry no longer matches an invitation whose inviter the grid did not find.
  - Each of the handlers has the rate limit of 50 firings in a minute and is disabled when it reaches it.
  - The arrival of an auto-accepted teleport offer is held back from the scripted handlers, as that of any `accept $ev` is.
- **The operator log** names the handler that accepted a request, `handler accept-tp: ...`, where it said `autoaccept:`.

Not in this change: `filter expression`, which would let one handler say "this object or its owner"; a list that holds values of several types; a test that reads `permissions` without those RLV grants; the `accept` and `decline` commands of the operator, `perms waiting`, and what RLV does to a request, which stay as they are.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `permission-requests`: the auto-accept rules are kept as scripted handlers and lists; `perms autoaccept`, `perms revoke` and `perms status` work on them; a request is accepted by itself when one of those handlers accepts it, and where that is less than an entry said.
- `bot-handlers`: `rslbot` makes its bot without a handler for the rules; the handlers of `event-handlers` answer the `perms` commands.
- `event-handlers`: the handlers of the rules are scripted handlers and take their turn in the order they were made.
- `bot-events`: a teleport offer the rules accept names the scripted handler in its `moved:tp` event.
- `rlv-restrictions`: under `acceptpermission` the bot grants by itself only a request that asks for nothing but `attach` and `controls`.

## Impact

- `crates/russel-handlers/src/scripted.rs` and its `lists.rs`: the short form for `perms autoaccept`, `perms revoke` and the rule lines of `perms status`, and the rules of the config applied at the start.
- `crates/russel-handlers/src/autoaccept.rs` with its tests: removed, but for `stands_for` and `covers`, which stay as the tests' measure of what the rules accepted.
- `crates/russel-bot`: the bot is made without the handler; `crates/russel-handlers/src/lib.rs` no longer exports it.
- `crates/russel-core/src/perms.rs`, `config.rs`: `Rules` stays as what the config is read into; nothing else changes there.
- `README.md` (the `perms` commands, "Event handlers", "Upgrading"), `docs/events.md`, `russelbot.example.toml`, `docs/test-rig.md`.
- An operator whose bot accepts requests by rules has to read "Upgrading": the cases above wait where they were accepted, and `handler list` and `list` show handlers and lists named `accept-...` and `except-...` that the operator did not make by hand. A handler or a list of the operator's that already has one of those names makes the short form fail with that handler's or list's own error.
