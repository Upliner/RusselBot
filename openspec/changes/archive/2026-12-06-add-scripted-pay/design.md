## Context

See `proposal.md` for the motivation. What shapes the approach:

- `payments::Interface` has `Ctl`, `Xmpp` and `Web`. `PaymentsConfig` keeps which of them may pay as an array by `Interface::index`, and `Commands::money_command` is called only for an interface that may. `Bot::carry_out_job` carries every handler's command out as `Origin::Handler(standing)` through `Interface::Ctl`, so a handler written in Rust that gave `pay` today would pay as the control socket does. None gives one.
- `Commands::pay` refuses a payment while `money.pay` holds one, and otherwise makes a `Wait` with the origin, the interface and the reply, and starts it with `begin`. A payment goes through stages: finding the avatar, asking the object, `Sent`. `money_report` answers it when the grid reports it, `money_due` when it waited too long, and `money_again` takes a stage further on each pass of the main loop.
- A payment's lines in the operator log start with its interface: `ctl: pay L$25 to ...: sent`. A refused command writes `ctl: pay refused: ...`, which a quiet origin, `Origin::Handler` among them, leaves out; the scripted handlers write their own line for a command that was refused.
- The scripted handlers read a command of an action in `Handlers::read_step`, check its values in `check` at `enable`, and build the `Request` in `step`, where a value that is absent gives the firing up. `Request::Pay { amount: u32, payee: PayTo, description }` is read in full already: the amount a number, the payee a name as text or an object's UUID.
- The `money` events are built by `events::money` from a `txlog::Transaction`, which does not say whose command the payment was. `Wait::origin` does.
- A handler runs one action at a time and an action one command at a time, so a handler has at most one `pay` unanswered.

## Goals / Non-Goals

**Goals:**

- A handler pays only where the operator wrote `handler` into `payments.perms`, and then under every limit and list the operator's own payments are under.
- Two payments never collide because one of them is a handler's: a handler's waits.
- Nothing an event carries is read as an amount, a payee or an option unless the action hands it over with its type.

**Non-Goals:**

- A limit, a whitelist or a period for handlers alone. One ledger counts every payment.
- Arithmetic on an amount. `docs/events.md` (question 9) keeps the language without it; a share of a payment is for a program outside the bot.
- A queue for the operator's `pay`. It is refused at once, as it is today, so that an operator at a prompt learns that a payment is under way.

## Decisions

### The interface

`Interface::Handler`, named `handler`, joins `Interface::ALL`, and `Bot::carry_out_job` hands it to `Commands::handle_through` in place of `Interface::Ctl`. The commands keep the interface (`Commands::via`) to decide who may pay: for the payment commands and for the fee of a `group join` and of an `accept group`. So nothing but paying changes for a handler; task 1.2 verifies that with the handlers' existing tests.

The config reads `"handler"` in `payments.perms` as it reads the other three. `payments_start` names it in the start line, and adds the warning when it may pay while the limit is `"unlimited"`.

Alternative considered: a key of its own, `payments.handlers = true`. `perms` already is the list of who may pay, and `docs/events.md` decided on an interface.

### The command of an action

`Command::Pay { amount: Word, to: PayWord, description: Vec<Word> }`, with `PayWord::Avatar(Word)` or `PayWord::Object(Word)`. `read_step` reads `pay` by position: the amount, `avatar` or `object`, one word for the payee, and for an avatar optionally a written `-d` or `--desc` with at least one word. A written amount is read with the reader of the `pay` command, and a written object as a UUID, so that a mistake shows when the action is set.

`check` asks for an `amount` in the amount's place, an `Avatar` or an `Object` in the payee's, and a `string` for every `$` value of the description. `step` puts the values in: an amount as its number, an avatar as its UUID in text, which `pay` takes as `im` does, an object as its UUID, and the description's words joined with single spaces. An absent value, an `Object` without a UUID among them, gives the firing up. The job's standing is `Standing::Held`, as for every command of a scripted handler.

The answer of `pay` may begin with the warning that RLV held the description back. The command has succeeded all the same, and the handlers do not write the warning: the payment's own line in the operator log says it.

### Which handlers may pay

`check` refuses `pay` in a handler whose event is `money` or any `money` event but `money:received`, beside the rule for `sent`. A payment of the bot fires `money:paid`, `money:failed` or `money:unconfirmed`, and `money:spent` when it is confirmed late; `money:received` is the only one that no payment of the bot fires.

### A handler's payment waits

`Commands` keeps the payments of handlers that wait: a list of `Wait` in the stage `Start`, in the order they arrived. `Commands::pay` puts a payment there, and does not refuse it, when its origin is a handler and a payment is under way or the list is not empty. Nothing is checked then but that the avatar is connected.

`money_again`, which `money_due` runs on the passes of the main loop, starts the first of the list with `begin` whenever `money.pay` is empty, and goes on to the next when that one was refused or answered on the spot. Without a grid it refuses every payment of the list as not connected. So a payment that waited is checked for the lists, the limit and the balance when it starts, as one that arrives then.

`Commands::money_stop` drops the list: the replies are dropped with it, which a handler reads as its command being answered with an error, and nothing was sent, so nothing is recorded.

The main loop already wakes for the deadline of the payment under way, and a report of the grid is an event of the session that is followed by a pass, so no new deadline is needed; task 2.2 verifies that the next payment starts in the pass after the report.

Alternatives considered:

- *Refuse, and have the scripted handlers give the command again.* The handlers would have to tell that refusal from every other by its text, and a handler written in Rust would have to do the same.
- *Hold the command in the handlers until no payment is under way.* The handlers cannot see the payment under way, and `handler::View` would grow a question for it that only this needs.

### Whose payment a record is

`Commands::take_transactions` gives each record with an `Option<SentBy>`: the `sent_by` of the `Wait`'s origin for a record that `money_report`, `unconfirmed` or `fee_reported` pushes for a payment of the bot, and none for any other report. `events::money` takes it and puts it into `by`, a field of `MONEY` that may be absent, and `events::Money` carries it. The transactions file and what a module is handed are unchanged.

Alternative considered: a field of `txlog::Transaction`. The file has no column for it, and the record is read back from the file without it.

## Risks / Trade-offs

- [Anyone can make a handler pay by causing its event: an instant message, a line of chat, a payment of L$1] → No handler pays until the config names `handler`. Then the limit, the whitelist and the blacklist bound it, and the start line warns of `handler` with no limit. The README shows a handler that pays with a whitelist and a limit beside it.
- [Two bots that give money back to each other pay each other without end] → The rate limit disables a handler at 50 firings in a minute, and the limit of `payments` ends it sooner. The README says not to give money back to an avatar that may be a bot.
- [A handler for `money:received` that pays what it received keeps none of it, and pays twice what one event gave if two handlers do so] → That is the operator's script. The rule of `enable` only keeps a payment from firing a payment.
- [A handler's `pay` can wait a long time: 15 seconds for each payment before it that is not confirmed] → The handler's further firings wait their turn meanwhile, as they do for any command that takes time; the rate limit counts a firing when its action starts, so it does not grow.
- [A payment that waited is refused for a limit that was free when the handler gave it] → That is what "checked when its turn comes" means, and the line in the operator log names the limit.
- [A payment the grid does not confirm makes the action fail though the money may have gone] → As for the operator, whose command is answered with an error then. A `money:unconfirmed` event fires, and a `money:spent` when the grid confirms late.

## Migration Plan

Nothing to migrate for a config or a startup script that works today: `pay` in an action was refused when the action was set, and `handler` in `perms` was refused at startup. To let handlers pay, the operator adds `"handler"` to `payments.perms`; taking it out again stops them at the next start.
