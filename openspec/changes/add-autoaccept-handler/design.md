# Design

## Context

See `proposal.md` for the motivation. The archived design of `add-pluggable-handlers` reserved one line for this change: typed `request` events fired where `Commands::decide` is called, with the kinds RLV grants left out of what is to be decided. This design builds it, and says where reading the code changed it.

What accepts requests by the rules today, all in `russel-core`:

- `perms::Rules`: a rule and a list of exceptions for each kind, `autoaccept`, `revoke`, `status`, and `decide`, which says whether every kind of a `perms::Request` is covered.
- `Commands::decide`, the one place the rules are asked. It is reached from six readers (`teleport_offer`, `teleport_requested`, `friendship_offered`, `inventory_offer`, `permission_request`, `group_invitation`), some of them only after a lookup has answered or run out (`Commands::undecided`, `GroupState::inviting`). In order it: drops a script's request RLV bars; leaves `attach` and `controls` out of the kinds while `acceptpermission` is in force; makes an invitation with a fee wait; asks the rules; and accepts with `Commands::accept` as `Origin::Bot`, with no reply channel, or makes the request wait with `Commands::wait`.
- `Commands::perms`, which carries out all four `perms` commands, and `Commands::set_rules`, which the bot calls with the config's rules.
- A request gets its number in `perms::Waiting::push`, so one that is accepted at once never has one.

What the two changes before left: `handler::Handler` with `wants`, `fire`, `next`, `command`, `deadline` and `take_log`; `Act` with `Command`, `Raise` and `Look`; `Job` with a `Standing`; `View`; typed `events::Event`; `Bot::handler_command`, which offers a command to the handlers; `Bot::fire_moves`, which turns what `Commands` noted into events after the fact.

## Goals / Non-Goals

**Goals:**

- The rules and every decision by them in `russel-handlers`, acting through the `accept` command only.
- A `request` event that carries what `docs/objects.md` gives a `Request`, so that opening it to the `handler` command later adds no field.
- RLV's part in a request stays where it is: a bot without the handler still drops what RLV forbids and accepts what RLV switches on.

**Non-Goals:**

- `request` for the `handler` command, `accept $ev`, lists, `in`, or any filter test.
- A `request_closed` event.
- Any change to `accept`, `decline` or `perms waiting` as the operator uses them.
- A new method of `View`: the handler needs none.

## Decisions

### Where the line goes

| Stays in `russel-core` | Moves to `russel-handlers/src/autoaccept.rs` |
|---|---|
| Reading a request and learning who is behind it (`Undecided`, `inviting`) | |
| `perms::Waiting`, the numbers, `accept`, `decline`, `perms waiting`, the `waiting:` lines of `perms status` | |
| What RLV says of a request: dropping it, accepting it for `accepttp`, `accepttprequest` and `acceptpermission`, refusing an `accept` | |
| `perms::Rules` as a type, with `autoaccept`, `revoke` and `status`: the config is read into one (`Config::perms`) | The rules the bot runs with, and `perms autoaccept`, `perms revoke` and the rule lines of `perms status` |
| `Entry::matches` and `Request::matched_by`, which `accept KIND WHO` uses | Whether the rules cover a request: `Rules::decide` goes, and the handler decides from the fields of the event |
| That `accept group` refuses an invitation with a fee unless `--pay` covers it | That the rules never try one |

`Commands` loses `rules` and `set_rules`. `Bot::new` no longer hands the config's rules to the commands; `russel_handlers::all` makes the handler from `config.perms`.

### A request begins to wait, and then its event fires

`docs/events.md` decided the order: a request has its number when its event fires, and a handler's `accept` takes it out of the waiting ones again. So `Commands::decide` no longer asks anything. After RLV has had its say (see below), it calls `wait`, which pushes the request as today and notes an arrival: the number, the typed event built from the stored request, and the words the operator log is to say if it stays (`waits`, `waits, as joining costs L$250`, `cannot be accepted now: ...`).

The bot takes the arrivals as it takes the movements (`Bot::fire_moves`), in one function called wherever a request can have begun to wait: after the session's events of a pass are applied, after a lookup answered (`names_resolved`, `avatars_found`, `experience_named`), and after the commands' timeouts. It is always called before `pass_changes`, so a module hears of the waiting requests only after the handlers have acted. For each arrival, in order:

1. If the request no longer waits (a newer one of the same avatar or script replaced it in the same pass, or the session ended), nothing more is done.
2. `Event::Request` is fired, and the handlers are asked until none has more to do (`service_handlers`).
3. If the request still waits, the line of the arrival is written, as today's: what it is, the words, and the `accept` command that accepts it.

A request that is put back after an `accept` failed keeps its number and is no arrival: no second event.

Alternative considered: firing the event before the request waits, and letting it wait only if no handler takes it. Refused: the request would have no number to name in `accept`, and a handler's answer would need a path of its own beside the `accept` command.

### What RLV leaves to the rules

`decide` keeps its first half, and gets one new branch:

- A script's request that `denypermission` bars is dropped, as today. No event.
- A script's request whose every kind `acceptpermission` grants (`attach`, `controls`, or both) is accepted by the bot itself, as `Origin::Bot`, with the line `...: accepted for RLV, which holds \`acceptpermission\``. Today the rules are asked with an empty list of kinds and say yes; the outcome is the same and no longer needs a handler. No event, unless the accept fails and the request waits.
- A script's request with other kinds besides goes on to wait, and its event carries `granted`: the kinds the rules are not asked about.
- A teleport offer and a request to be teleported are dropped or accepted for RLV in `teleport_offer` and `teleport_requested`, before `decide`, as today.

Any request that begins to wait fires its event, whatever made it wait: also an offer that `accepttp` would have accepted and the simulator refused. The handler then asks the rules as for any other, and an `accept` that is refused leaves it where it is.

### The event

```rust
pub struct Request {
    pub time: u64,
    pub number: u64,
    /// Every kind of the request; one, but for a script that asks for several.
    pub kinds: Vec<perms::Kind>,
    /// Absent only for an invitation whose inviter the grid did not find.
    pub sender: Option<Sender>,
    pub text: Option<String>,
    pub asked: Asked,
}

pub enum Asked {
    Tp,
    TpRequest,
    Friend,
    Inventory { item: Item },
    Group { group: Group, fee: u32, inviter_name: String },
    Script { granted: Vec<perms::Kind> },
    Experience { experience: Experience },
}
```

`Event::name` gives `request:tp` and so on from `asked`. `Item` (`uuid`, optional; `name`; `type`, the asset type's name) and `Experience` (`uuid`; `name`, optional) are new in `events.rs`. `kind` and `permissions` of `docs/objects.md` are read off `kinds`. The event has no record (`Event::record` gives none) and no entry in `EVENTS`, as `state` has none: the `handler` command refuses the names.

`sender` is built from `perms::Sender` by the rule `docs/events.md` calls rule 2: an object's `owner` is there only when it is `Owner::Avatar` or `Owner::Group`, and `Owner::Unconfirmed` becomes `claimed_owner`. An inviter with a UUID is an `Avatar`; one without leaves `sender` absent, and `inviter_name` says the name either way. What the answer has to name (the lure, the transactions, the invitation's id, the script's item) stays in `perms::Request`.

`events::Request::describe` gives the request as the operator log names it, from these fields, with the texts `perms::Request::describe` gives today. `perms::Request::describe` goes through it, so that one request reads the same in the bot's lines and the handler's.

### The handler

`autoaccept::Accepter`, named `autoaccept` in the log and in `moved` events. It wants every name that starts with `request:`.

Handed a request, it:

1. Leaves an invitation whose `fee` is not 0, and says nothing: the bot's line names the fee.
2. Takes `kinds` without `granted`, and looks for the first kind the rules do not cover. If there is one, it leaves the request, and writes `autoaccept: <request>: <kind> is not auto-accepted for it` when the request has more than one kind, which is what today's line says.
3. Otherwise queues `accept <first kind> #<number>`, or `accept group <group's uuid>` for an invitation (`accept group` takes no number), with `Standing::Held`. RLV holds it as it holds what the bot does by itself.

A kind is covered when its rule is `all` or an entry of its rule matches, and no entry of its exceptions matches. An entry matches by the event's fields alone:

| Entry | Matches |
|---|---|
| A UUID | `sender` when it is an avatar; `sender` when it is an object, and the avatar that owns it; `group` of an invitation; `experience` |
| A name | The name of `sender` when it is an avatar; the name of the avatar that owns the object; `inviter_name` |

A group that owns an object, a group's name, an experience's name and `claimed_owner` match nothing. This is `Entry::matches` and `Request::matched_by` said over again in the event's terms, and the table of `docs/events.md`, "What auto-accept needs", is what it is checked against.

`next` gives the queued commands one at a time and reads the answers that have come. An answer that the command succeeded is written as `autoaccept: <request>: accepted`; a refusal as `autoaccept: <request>: cannot be accepted now: <reason>`. An `accept tp` is answered when the teleport has ended, so its line comes then.

`command` answers `Request::Perms`: `Autoaccept` and `Revoke` with the code that is in `Commands::perms` today, `Status` with `Rules::status`, and `Waiting` not at all.

Alternative considered: handing the handler the `perms::Request` itself, and keeping `Rules::decide`. Refused: the event would then prove nothing about its fields, and the scripted handlers that are to replace the rules get only the fields.

### The `perms` commands

`Bot::carry_out` splits `Request::Perms`:

- `Autoaccept` and `Revoke` go to `Bot::handler_command`. The bot writes the `control: perms: ...` line for each line of the answer, and `control: perms refused: ...` for a refusal, as `Commands::perms` and `refuse` do today.
- `Status` goes to `handler_command` for the rule lines, and the bot adds the `waiting:` lines from the commands. With no handler that answers, it is refused naming `perms`, as `handler_command` refuses.
- `Waiting` goes to the commands as today.

`perms` stays among the commands that never use up `rlv mode override`, and among those the startup script carries out before the first login.

### What the operator log says

| What happened | Today | After |
|---|---|---|
| A request waits | `<request>: waits; \`rslbot ctl accept anim\` accepts it` | The same, written once the handlers have had the event |
| Several kinds, one not covered | `<request>: waits, as controls is not auto-accepted for it; ...` | `autoaccept: <request>: controls is not auto-accepted for it`, then the line above |
| An invitation with a fee | `<request>: waits, as joining costs L$250; ...` | The same |
| The rules accept it | `<request>: accepted by itself` | `autoaccept: <request>: accepted` |
| The rules accept it and the accept is refused | `<request>: cannot be accepted now: <reason>; ...` | `autoaccept: <request>: cannot be accepted now: <reason>`, then the line of a request that waits |
| RLV accepts a script's request | `<request>: accepted by itself` | `<request>: accepted for RLV, which holds \`acceptpermission\`` |

`accept_command`, `filed` and `accept_group` write their `control: accept ...` lines for the operator only: for an origin that is quiet (`Origin::quiet`) they write none, and `Filing` keeps the origin for that. This also mends the line a scripted handler's `accept` gets today, which says `control`.

### Whose movement an accepted offer is

`Commands::accept` notes the movement of a teleport offer with the origin of the command, and `Origin::Bot` when there is no command. The handler's `accept tp` is a command, so the `moved:tp` says `handler` and names `autoaccept`. The placement handler goes to manual mode for a movement of another handler as for one of the bot (`Keeper::moved`), so the avatar still stays where the offer took it. An offer accepted for `accepttp` keeps `bot`.

### Tests

- The tests of `Rules::decide` in `perms.rs` (`a_request_is_accepted_when_every_kind_is`, `exceptions_win_over_the_rule`, the entries of the newer kinds) move to the handler and are driven with events.
- The tests in `commands.rs`, `commands/group.rs` and `bot.rs` that set rules and expect a request accepted by itself move to `russel-handlers/src/autoaccept/bot_tests.rs` and run through a bot with the stand-in grid. What stays in core is tested there: that the request waits, that its arrival is noted, and RLV's part.
- `bot::testing` gets what such a test needs to make each sort of request arrive and to let a lookup answer.
- Core gets tests with the recording handler: the event of each sort, its fields, and the cases that fire none.

## Risks / Trade-offs

- [Whom an entry stands for is written twice: in the handler over the event, and in `Entry::matches` for `accept KIND WHO`] → The handler's tests are the moved tests of `Rules::decide`, which cover every row of `permission-requests`, "Whom an entry stands for"; a test runs both over the same requests and compares.
- [Numbers skip when requests are auto-accepted] → Said in the proposal and the README's "Upgrading". Numbers were never promised to be consecutive among what waits: a request that is accepted or declined leaves a gap today.
- [A hundred requests wait and an auto-accepted one arrives: the oldest is forgotten for a request that leaves at once] → Accepted. `permission-requests` asks for the hundred received last, and the new one is among them.
- [A request waits for a moment before it is accepted: a module could see it] → The arrivals are handed out before `pass_changes`. An `accept` that takes time (a teleport, an inventory folder to be found) has taken the request out of the waiting ones when it starts.
- [The handler's `accept` and an operator's `accept` of the same request] → The bot does one thing at a time; whichever comes second finds no such request and is refused, which the handler writes as any refusal.
- [The log line of an auto-accepted teleport comes when the teleport has ended] → Accepted: the `moved:tp` and the placement's line say at once that the avatar is on its way.

## Migration Plan

One commit on `master`, built and tested as a whole. The order of `tasks.md` keeps the workspace building after each group: the event first, fired beside the rules that still decide and with nothing subscribed; then the handler beside the code it replaces; then the switch. Rolling back is reverting the commit; nothing is stored in a new form.

## Open Questions

None.
