## Why

A handler hears of every payment the avatar receives and can do nothing with the money: it cannot pass it on to the avatar's owner, give it back, or pay for what was asked for. `docs/events.md` (question 3) settled how a handler may pay, once an action may pay at all: through an interface of its own that the config has to name. With the `money` events built, this is the step that makes them useful beyond a word of thanks.

## What Changes

- **`pay` in an action**: `pay AMOUNT avatar AVATAR [-d DESCRIPTION...]` and `pay AMOUNT object OBJECT`. AMOUNT is written in digits or a `$` value of the type `amount`, such as `$ev.amount`; AVATAR is one word, written as `im` takes its recipient, or a value that is an `Avatar`; OBJECT is a UUID or a value that is an `Object`. Only a written `-d` or `--desc` starts a description. `prices` and `payees` stay out of an action.
- **The interface `handler`** in `payments.perms`, beside `ctl`, `xmpp` and `web`. A payment that a handler gives, scripted or written in Rust, is carried out only when the config lists `handler`, whichever interface set the handler up. Everything else `payments` says of a payment holds for it: the lists, the limit, the balance, the transaction log.
- **A handler's payment waits its turn.** While a payment or a fee waits for the grid's answer, a `pay` of a handler is held and carried out when that one is answered, checked as one that arrives then. The operator's `pay` is still refused at once.
- **An action waits for its payment's outcome**, as the operator's command does: it goes on when the grid has confirmed the payment, and fails when the grid refuses it or does not confirm it.
- **A handler's own payment fires its `money` event.** `money` events of a payment of the bot carry `by`, a `SentBy`: `operator` or `handler`. A handler made for a `money` event other than `money:received` whose action uses `pay` is refused by `enable`, so that no handler's payment fires a payment again.
- **A warning at startup** when `handler` may pay and `limit` is `"unlimited"`.
- **`accept` in an action still pays no fee.** The requirement "An action pays nothing" of `event-handlers` is renamed for what it still says.
- **BREAKING for a handler written in Rust that gives `pay`**: its payment is held to `handler` in `payments.perms` and no longer to `ctl`. No handler of this repository gives one.

Not in this change: a share or a sum worked out from an amount, since an action has no arithmetic; a limit of its own for handlers; a fee paid by `accept $ev`; `prices` as a value an action can read; a parameter of the type `Avatar` or `Object`; the session's events and the dialogs.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `event-handlers`: `pay` joins the commands an action may use, with how its amount, its payee and its description are read, what the action waits for, and which handlers may not use it; a `money` event of an action's payment is handed to the handlers.
- `payments`: `handler` is a fourth interface; a handler's `pay` waits while a payment is under way; the operator log and the start line say what they say of a handler's payment.
- `bot-events`: a `money` event of a payment of the bot carries `by`.
- `bot-config`: `payments.perms` takes `"handler"`.

## Impact

- `crates/russel-core/src/payments.rs`: `Interface::Handler`, named `handler`, in `Interface::ALL` and in what `PaymentsConfig` holds.
- `crates/russel-bot/src/config.rs`: `payments.perms` reads `"handler"`, and its error names four interfaces.
- `crates/russel-core/src/bot.rs`: a handler's command is carried out for the interface `handler`; the start line and its new warning; the `money` event is given whose payment it was.
- `crates/russel-core/src/commands/pay.rs`: the payments of handlers that wait their turn, started when the one under way is answered; whose payment each record is.
- `crates/russel-core/src/events.rs`: `by` in the fields of the `money` events.
- `crates/russel-handlers/src/scripted.rs`: the command of an action, its check at `enable`, and the rule for a handler for a `money` event.
- `crates/russel-web`, `crates/russel-xmpp`: nothing but what follows from `Interface::ALL` having four members; neither shows a Money tab or a money line for `handler`.
- `README.md`, `docs/events.md`, `docs/objects.md`, `docs/test-rig.md`, and the example config where it lists `perms`.
- A config that works today works unchanged, and no handler pays until `handler` is added to `payments.perms`.
