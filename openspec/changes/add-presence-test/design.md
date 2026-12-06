## Context

See `proposal.md` for the motivation. What shapes the approach:

- A test is `Test { left, op, right }` in `scripted.rs`: LEFT a `$` value, an operator of one word or `not` and a word, and one word on the right. `check` at `enable` resolves LEFT's type on the handler's event, reads a written right side as that type, and keeps what the test compares against. For an event, a test whose left side is absent does not hold, whatever its operator. The reader of an expression takes a test as three words, or four when the second is `not`.
- `events::Value::Absent` is what a path gives for an optional field without a value, for a field of an absent value, and for a member a union is not. The specs call that an absent value; `docs/objects.md` says that such a field "reads as null". They are one thing under two names.
- A record value knows its type (`Record::ty`), and `Type::kind` gives `avatar`, `object`, `group` or `system` for the four types that are members of a union. `Type::members` lists a union's members, and a field an event has narrowed keeps the union it was narrowed from (`Field::of`).
- The short form of `perms` writes, for a kind an object can ask for, the entry `$ev.sender.owner.kind == group or $ev.sender.person not in except-KIND` on an exception list of avatars, with the permission's tests in front in `accept-script`. It recognises its own entries by the list they name. `$ev.sender.owner.kind == group` lets a group's object through and not an object whose owner the grid has not confirmed, which has no `owner`.
- `covers`, the measure of what the rules as written accept, takes an exception that is an avatar to match only an avatar that sent the request or that the grid confirmed as the owner. For an invitation it compares a name entry with the name the invitation gives, whether the bot has learned the inviter or not.

## Goals / Non-Goals

**Goals:**

- A filter can say that a value is there or is not, and of what sort it is, in the words SQL has for it.
- Every other operator keeps failing on an absent value, so no filter that works today changes its meaning.
- The short form accepts what `covers` accepts for a request with no avatar behind it.

**Non-Goals:**

- `null` as a value. `$ev.x == null` is refused with a pointer to `is null`; a `null` that `==`, `in` and `<` could take would need an answer from each of them, and would be a second way to let an absent value through.
- Three-valued logic. A test holds or it does not; `is not Avatar` on an absent value does not hold, as `!=` does not, and only `is null` holds for one.
- Emptiness, and `is` with a type that is no member of a union: a scalar is told by its field, an enum by `==`.

## Decisions

### `absent` and `null`

The specs keep the word "absent" for the value, as `bot-events`, "Absent values", has it, and `null` is how a filter writes it. Nothing else in the language writes it: not `==`, not a list, not an action.

### `is` and `is not` as operators

Two operators join the table: `is`, and `is not` with the `not` after it, as SQL has it and unlike `not in`. The right side is one written word: `null`, or the name of a type. The reader of an expression learns one more shape of four words: `LEFT is not WORD`. A `$` value on the right, any other word, and `not is` are refused when the test is added, each with what `is` takes.

Alternatives considered:

- *`is absent` and `is present`*, as the first draft of this change had. They need no `not`, but the user asked for the SQL words, and `is not` is needed for types in any case.
- *`not is null`*, to keep `not` in front as the other operators have it. Nobody writes it so.

### How a null test holds

`is null` and `is not null` are answered before the rule that an absent left side fails is applied: `Value::Absent` on the left gives `is null`, anything else `is not null`. No other operator's path changes, which task 1.4 verifies with the tests that exist; so "A test on an absent value" changes by its exception alone, and an expression inherits it through its tests.

`check` resolves LEFT as for any test and asks nothing of its type. It does not refuse a value that is never absent: the table of events knows which fields are optional, but a path through a union or a narrowed member can be absent where no field on it is marked so, and a wrong refusal would be worse than a test that never holds.

### How a type test holds

TYPE is one of the four types `Type::kind` knows. For a record on the left, `is TYPE` holds when the record's type is TYPE, and `is not TYPE` when it is another; for an absent left side neither holds, through the rule every operator but `is null` is under. So `$ev.sender is not Avatar` is `$ev.sender.Avatar is null and $ev.sender is not null`, in one test.

`check` refuses a TYPE the left side can never be: LEFT's resolved type has to be TYPE, a union that has TYPE as a member, or a type an event narrowed from such a union. That catches `$ev.text is Avatar` and `$ev.sender is Group`, and lets `$ev.sender is Object` stand in a handler for `im:avatar`, where it never holds, since the same test is right in a handler for `im`.

### The short form's entry

Where the short form writes `$ev.sender.owner.kind == group or ...` it writes `$ev.sender.person is null or ...`: for `inventory`, `experience` and, behind the permission's tests, the script permissions. `person` is absent for a group's object and for an object whose owner the grid has not confirmed, which are the two requests `covers` lets past an exception that is an avatar. The entry is recognised by the list it names, as before, so a handler read back gives the same rule, and since the handlers live for one run of the bot nothing is migrated.

`group` keeps `$ev.sender.person not in except-group`. An invitation whose inviter the bot has not learned has no `sender`, and `covers` still matches an excepted name against the name the invitation gives; letting it through would accept what the rules refuse.

## Risks / Trade-offs

- [A request from an object whose owner the grid has not confirmed is accepted again beside an avatar exception, and that owner may be the excepted avatar] → That is what the rules as written say, and what the bot did before `add-autoaccept-short-form`: an exception that is an avatar is matched against a confirmed owner only. The README's "Upgrading" says it, and an operator who wants such requests to wait adds the test `$ev.sender.person is not null` to the handler.
- [`is null` in a filter by hand can let through what a plain test kept out] → Only where the operator writes it. The README shows it next to the test it loosens and says what each form lets through.
- [Someone who knows SQL expects `is not Avatar` to hold for a null value, or `== null` to work] → The first is a scenario and a line in the README; the second is refused with the hint.
- [`not` stands before `in` and `contains` and after `is`] → Both are how the words are said. `not is` is refused naming `is not`.
- [A typo in a path is caught, a value that is never absent is not] → `$ev.text is null` is accepted and never holds. The README says that `enable` checks the field, not whether it can be absent.

## Migration Plan

Nothing to migrate: `is` was refused as an operator before, and the short form's handlers are made again at each start. A bot whose rules have an avatar as an exception accepts, from the first start with the new build, the requests the proposal names.
