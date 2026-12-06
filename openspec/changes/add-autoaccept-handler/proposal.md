# Proposal

## Why

Two of the three things the bot does by itself in Rust are handlers now: the scripted handlers and the placement. The third, accepting requests by the auto-accept rules, is still inside `Commands::decide`, where the rules are asked in the middle of reading a request and nothing outside can take part. Making it a handler is the last of the three changes `docs/events.md` plans, and it brings the `request` events, which the scripted handlers are to get later, into the bot with a first client that proves they carry enough.

## What Changes

- New events, for handlers written in Rust: `request:tp`, `request:tprequest`, `request:friend`, `request:inventory`, `request:group`, `request:script` and `request:experience`. One fires when a request begins to wait, with the request as typed values: its number, its kinds, who sent it as far as the grid has confirmed, and what its sort adds (the item, the group and the fee, the experience). The `handler` command does not accept them yet.
- Auto-accept becomes a handler in `russel-handlers`. It holds the rules, answers `perms autoaccept`, `perms revoke` and the rule lines of `perms status`, is handed every `request` event, and accepts a request the rules cover with an `accept` command it gives the bot.
- `russel-core` keeps the requests: reading them, learning who is behind them, the ones that wait and their numbers, `accept`, `decline` and `perms waiting`, and everything RLV says of a request. What RLV drops fires no event; what RLV has the bot accept (`accepttp`, `accepttprequest`, a script that asks only for what `acceptpermission` grants) is accepted by the bot as before.
- **BREAKING**: every request the bot does not drop gets a number, also one the rules accept at once. Until now such a request had none, so the numbers of the requests that wait are no longer consecutive when requests are auto-accepted in between.
- **BREAKING**: a request the rules accept takes its place among the waiting ones first. A newer teleport offer, friendship offer or request to be teleported of the same avatar that is auto-accepted therefore replaces an older one of that avatar that waited, which it left waiting before.
- The operator log: a request that is auto-accepted is written by the handler, as `autoaccept:` and what was accepted, where the line said `accepted by itself`. A request that waits keeps its line. A `moved:tp` of an auto-accepted teleport offer says `handler`, where it said `bot`.
- The invitation with a fee is still never accepted by the rules: the handler leaves it, and `accept group` without `--pay` refuses it for every handler as it does for the operator.
- `docs/events.md` and `docs/objects.md` say what of the `request` events is built; the README's log examples and "Upgrading" follow.

Not in this change: `request` events for the `handler` command, `accept $ev`, lists and the other filter tests a scripted handler would need to replace `perms autoaccept`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `bot-events`: the seven `request` events, what they carry, when one fires and when none does; `RequestKind`; and whose movement an auto-accepted teleport offer is.
- `bot-handlers`: the handler that holds the auto-accept rules is one of the bot's handlers, and what a bot without it does.
- `permission-requests`: every request begins to wait before the rules are asked, which changes the numbers, which request replaces which, and the operator log lines.

## Impact

- `crates/russel-handlers`: a new module `autoaccept` with the handler, the deciding of a request from the fields of its event, and the tests of the rules that move there; `all` gives three handlers.
- `crates/russel-core`: `events.rs` gets `Event::Request` and the types `Item` and `Experience`; `commands.rs` loses the rules (`rules`, `set_rules`, `perms autoaccept` and `perms revoke`, the rule part of `decide`) and keeps a list of the requests that began to wait for the bot to hand out; `perms.rs` loses `Rules::decide`; `bot.rs` offers the `perms` commands to the handlers and hands out the `request` events.
- `crates/russel-web`, `crates/russel-xmpp`: nothing but tests that rely on a rule accepting a request, if any does.
- `README.md`, `docs/events.md`, `docs/objects.md`, `docs/test-rig.md`.
- No config key and no control command changes. The answers of `perms autoaccept`, `perms revoke`, `perms status`, `perms waiting`, `accept` and `decline` stay as they are.
