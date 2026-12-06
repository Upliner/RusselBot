# Design

## Context

See `proposal.md` for the motivation. `docs/events.md` ("Filters", "Requests", "The changes") and `docs/objects.md` ("Lists", "Request") decided the behaviour; this design says how it is built on what the four changes before left.

What is there:

- `russel-core/src/events.rs` has two views of an event. Typed values (`Event`, with `Event::Request(Request)` carrying `number`, `kinds`, `sender`, `text` and `Asked`) are what a handler written in Rust gets. The table (`Type`, `Field`, `EventDef`, the static `EVENTS`) and the tree of values (`Record`, `Value`, `equal`, `key`, `read`) are what the scripted handlers check and read. `Event::record` returns `None` for a `request` event, and `EVENTS` has no row for one.
- `russel-handlers/src/scripted.rs` keeps the operator's handlers. A test is `Test { left, equal, right }`, read at `enable` into a `Check`; `fire` reads the checks and queues a `Fired { name, record }`; `next` gives the bot one `Job` at a time, built in `step` from a `Command` (`Im`, `PauseStart`, `PauseReset`). `fire` and `next` do not use the `View` they are called with.
- `russel-handlers/src/autoaccept.rs` accepts a request with `Request::Accept { kind, who: "#N" }`, or `accept group <uuid>` for an invitation, and is in front of the scripted handlers in `russel_handlers::all`.
- `handler::View` answers `state`, `step`, `region_of` and `follows`. `Bot` implements it; `handler::testing::Sight` stands in for it in tests.
- `control.rs` reads `filter add LEFT ==|!= RIGHT` into `HandlerForm::FilterAdd { left, equal, right }`. `startup::is_setting` and the list in `Bot::control_as` of commands that leave `rlv mode override` alone name `Request::Handler`.
- `Commands::accept_command` writes no `control:` line for a quiet origin; `decline_command` writes one whoever gave the command.

## Goals / Non-Goals

**Goals:**

- A scripted handler can say what a rule of `perms autoaccept` says, and what it cannot: friends, the avatar's groups, declining.
- A scripted handler answers a request in no other way than the operator can: with the `accept` and `decline` commands.
- One reading of a request's fields: the record a filter reads is made from the same `events::Request` the handler written in Rust gets.

**Non-Goals:**

- Parameters of the new types, and a list as an argument of a command.
- `Item` as a value a test compares; its fields are compared.
- A `request_closed` event, or an event for a request the rules accepted.
- Changing `autoaccept::Accepter`, beyond sharing how a request is named in a command.

## Decisions

### The types of the table

`events::Type` gets `Amount`, `RequestKind`, `ItemType`, `Item`, `Experience`, `Request` and `List(&'static Type)`. `Type` stays `Copy`: the only lists an event carries are of `RequestKind`, and a reference to a static element type is enough for that and for whatever comes later.

| Type | Value | Written | Compared |
|---|---|---|---|
| `amount` | `Value::Amount(u32)`, at most `payments::MAX_AMOUNT` | digits | `==`, `!=`; never with an `int` |
| `RequestKind` | `Value::Enum`, the names of `perms::Kind` and `multiple` | the name | `==`, `!=` |
| `ItemType` | `Value::Enum`, the names `inventory::type_name` gives | the name | `==`, `!=` |
| `Experience` | a record with `uuid` and `name` | a UUID | by UUID |
| `Item` | a record with `uuid`, `name` and `type` | none | not as a whole |
| `list<T>` | `Value::List(Vec<Value>)` | none | left of `in` and `not in` only |
| `Request` | the event's own record | none | not at all |

`Type::comparable` takes `Amount`, the two enums and `Experience`, so they can be a pause key too. `Type::names` gives the names of the two new enums from the code that already has them, so that a kind added to `perms::Kind` is in `RequestKind` without a second list.

Alternative considered: `amount` as an `int`. Refused: `docs/objects.md` keeps the two apart, and a later change that compares numbers has to refuse an `amount` against an `int`.

### The rows of the `request` events

`EVENTS` gets eight rows: the family and the seven events. Each of the seven has the common fields (`type`, `time`, `number`, `kind`, `kinds`, `sender`, `text`) and what its sort adds. `Field` gets what `sender` of `request:group` needs: a field can be narrowed and optional at once.

The row of the family has the common fields, with `sender` as an optional `Sender`, and every field of a sort as optional. This is what "Fields of some events of a family" asks for, and it keeps `EventDef::resolve` as it is: a field is looked up in one row. The family row is written out as a constant beside the others, and a test checks it against the seven so that a field added to one of them cannot be forgotten.

`EventDef` gets the type of the event as a whole: `Type::Request` for the eight rows and `Type::Event` for every other. `resolve` of an empty path returns it, so `accept $ev` is checked like any other argument.

Alternative considered: no fields of the sorts on the family, so that `$ev.fee` needs a handler for `request:group`. Refused: `docs/events.md` checks a field against "the handler's event type or a subtype of it", and the one handler for every sort (`handler all event request`) would have nothing but the sender to test.

### The record of a request, and what answers it

`Event::record` builds the record of an `Event::Request` from the typed `events::Request`: the sender through the existing `Avatar::value` and `Object::value`, `kind` from `Request::kind`, the three lists as `Value::List`, and the fields of `Asked`.

The record is for filters, pause keys and `im`. What `accept` and `decline` need is kept beside it, not read out of it: `Fired` gets `request: Option<Answer>`, with the number, the words of the command and the request as the operator log names it (`events::Request::describe`). The words are those `autoaccept::Accepter` builds today: the first kind and `#NUMBER`, or `group` and the group's UUID for an invitation. That pair moves to a function of `events::Request`, which both handlers call, so the two cannot name a request differently.

`Command` gets `Accept(Word)` and `Decline(Word)`. `read_step` takes exactly one argument for each, which has to be a value; `check` asks that its type is `Type::Request`; `step` builds `Request::Accept { kind, who, pay: None }` or `Request::Decline { kind, who }` from the firing's `Answer`, with `Standing::Held`.

Alternative considered: a command of its own that takes a number (`Request::AcceptNumber`). Refused for the reason `add-autoaccept-handler` gave: a handler answers a request as the operator can, and `accept KIND #N` is that.

### A firing whose request is gone

`Handlers::fire` and `Handlers::next` take the `View` their trait methods are called with. In `begin`, before the pause is looked at, a firing with an `Answer` asks `view.waits(number)`, and is dropped without a line when the request does not wait.

This is what makes the rules come first without any word between the two handlers. `Set::next` asks the handlers in their order, so `autoaccept` gives its `accept` before `scripted` is asked, and `Commands::accept_command` takes the request out of the waiting ones before the command is answered, also when the command is parked. A request that an `accept` puts back later waits again, but the firing that was dropped does not come back: `docs/events.md` gives a request one event.

A request that stops waiting later, while an action runs, is not looked for: the `accept` is then refused by the commands with their own words, and the line is written as for any refused command.

Alternative considered: letting every `accept` of a request that is gone be refused, and keeping that refusal out of the log by its text. Refused: the scripted handlers would read an error message, and the firing would have counted towards the rate limit and written its `acting on` line first.

### Lists are the scripted handlers'

`scripted::Handlers` keeps the lists, in a submodule `scripted/lists.rs` with the `list` command and its texts. `control.rs` gets `Request::List(ListRequest)`: `ListRequest::All`, or a name with a `ListForm` (`Type`, `Add`, `Remove`, `Clear`, `Show`, `Delete`), the values still words. `Handler::command` of the scripted handlers answers it, and `Bot::carry_out` offers it to the handlers as it offers `Request::Handler`, writing a `control:` line for the forms that change something.

An element is a `Value` as `events::read` gives it for the list's type, so `list add` and the right side of `==` read a word in one way. An avatar by name is a `Value::Name`, one by UUID a record. Two elements are the same element when they were written the same: `add` and `remove` compare a `Value::Name` with a `Value::Name` and a record with a record by UUID, and never a name with a UUID.

`delete` and a change of type look through the checks of the enabled handlers for the list's name.

Alternative considered: the lists in `russel-core`, for every handler and command. Refused for now: only filters read them, and `docs/objects.md` says no command takes a list yet. Moving them is a change of where a `Vec` lives.

### `in` and `not in`

`HandlerForm::FilterAdd` carries the operator as an enum (`Eq`, `Ne`, `In`, `NotIn`) in place of `equal: bool`; `control.rs` reads `not in` as two words. `Test` and `Check` carry the same operator. The right side of a membership test is not a `Word`: it is a list's name, `$friends` or `$groups`, read when the test is added, so that `$ev.x` there is refused at once. `Word::read` goes on refusing `$friends` everywhere else.

`enable` asks of a membership test: the list exists (for a named one) and its type `T` is not `any`; and the left side's type is `T`, a union with `T` among its members, or `List(T)`.

Membership has three answers, as `events::equal` has (`Option<bool>`):

| | Answer |
|---|---|
| The left equals an element | yes |
| It equals none, and every comparison was decided | no |
| It equals none, and one comparison was not decided (an avatar by name against an avatar whose name the bot does not know) | not decided |
| The left is absent, or the list is one the bot does not know | not decided |

`in` holds on yes and `not in` on no. For a `Value::List` on the left, `in` holds when every value's answer is yes and `not in` when every value's answer is no. A union on the left needs nothing more: `equal` already finds an object's record and an avatar's record unequal.

### The lists the bot keeps

`handler::View` gets three questions:

- `friend(avatar: Uuid) -> Option<bool>`: from the session's `Friends::is_friend`; `None` without a session.
- `member(group: Uuid) -> Option<bool>`: from the commands' `Groups`, `None` until `Groups::known`, and without a session.
- `waits(request: u64) -> bool`: `Commands::request_waits`.

`Bot` answers them, under the stand-in grid of the tests from what that grid holds. `handler::testing::Sight` gets a field for each, and the recording handler takes down the answers it is told to ask for, as it does for steps and objects.

The scripted handlers ask when the filter is read, which is when the event arrives, as `docs/objects.md` decided. `$friends` and `$groups` on the right become one of these two questions about the UUID of the left side; nothing is copied.

Alternative considered: handing a handler the lists themselves. Refused: a filter asks about one UUID, and a copy would have to be kept in step with the grid's notices.

### What the operator log says

The scripted handlers write, when the answer to an `accept` or a `decline` of an action has come and is a success: `handler NAME: ` and the request as `events::Request::describe` gives it, and `: accepted` or `: declined`. A refusal is written as for every command of an action.

`Commands::decline_command`, the filing of a declined inventory offer and `decline_group` write their `control: decline` line only for an origin that is not quiet, as `accept_command` does. A handler's decline then has one line, the handler's.

The line that a request waits is written by `Bot::take_arrivals` after the handlers have acted, if the request still waits. A firing that could not have its turn in that pass, because the handler was carrying out another one, acts later: the log then says that the request waits, and afterwards that the handler accepted it.

### Setting commands and the override

`startup::is_setting` takes `Request::List`. The commands that neither use up nor are exempted by `rlv mode override` (`Bot::control_as`) get it too. `CTL_USAGE` and `HANDLER_FORMS` get the `list` forms, the two operators, and `accept $ev` and `decline $ev` where the action's commands are named.

## Risks / Trade-offs

- [A handler with no filter and `accept $ev` accepts every request of its event, friendship offers and permissions to attach among them] → It is what the operator wrote, and `docs/events.md` says so. What bounds it stays in the commands: a fee is never paid, a script that asks to take money never becomes a request, and RLV bars what it bars. The README says it where the example is.
- [An avatar by name on a list is matched by the name an event carries] → The same trust `perms autoaccept NAME` has today. The README recommends UUIDs where it matters, and a name the bot does not know matches nothing and fails closed.
- [`not in` that is not decided does nothing, which can surprise] → It is the decided rule ("absent fails closed"), the README gives the case of an object whose owner has no known name, and `handler NAME show` shows the test as written.
- [The log can say that a request waits and, a moment later, that a handler accepted it] → Only when the handler was busy with another firing. Both lines are true when written.
- [The rules and a scripted handler can disagree: the rules accept what a handler would decline] → The rules come first, by the order of `russel_handlers::all`. A bot that is to be steered by scripted handlers alone has no `perms autoaccept` rules; the README says so.
- [The validator does not let a MODIFIED block drop a scenario] → "Requests are not for the handler command" of `bot-events`, "Event names", keeps its title with a body that is true now: a name under `request` that is no event is refused. The scenario beside it says that requests are for the command.

## Migration Plan

Nothing is saved and no config key changes. A startup script that worked goes on working: `handler NAME filter add` with `==` and `!=` reads as before, and no existing name becomes a command. The texts that list the events, the operators and the commands of an action change, which bears on nothing but a script that reads them.

## Open Questions

- The exact texts of `list` and `list NAME show`: tabs between the fields, as `handler list` has, are meant; the lines are for the implementation to settle with the README.
