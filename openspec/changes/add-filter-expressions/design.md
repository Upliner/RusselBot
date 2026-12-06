## Context

See `proposal.md` for the motivation. What shapes the approach:

- A handler's filter is a list of `Test { left, op, right }` in `scripted.rs`, each added by `handler NAME filter add LEFT OP RIGHT`, shown numbered by `handler NAME show`, and removed by its number. `check` at `enable` resolves each side's type, reads a written right side as the left side's type, and asks that a named list exists with a type; an enabled handler keeps the result (`Against`) and reads it for each event. A test on an absent value, and a membership test that cannot be decided, does not hold, whatever its operator.
- The left of a test is always a `$` value; an operator is one word or `not` and a word; the right is one word. So a test is three or four words, and where it ends is known without looking ahead.
- `value-lists` refuses to delete or retype a list that an enabled handler's test names.
- Since `add-autoaccept-short-form` the `perms` commands keep a rule as handlers and lists. The short form reads a rule off the tests that name the kind's own lists and writes those tests back; it changes a handler's filter while the handler stays enabled, which `handler` commands of the operator cannot.
- That shape needs a handler for every alternative: `accept-anim` and `accept-anim:object`, `accept-group` and `accept-group:group`, three for `experience`. For the four script permissions it has the per-kind handlers, which accept a request for one permission only, and `accept-script` with the list `accept-script-kinds` for requests whose permissions all have the rule `all`.
- A `request:script` event carries `permissions` and `granted`, both lists of `RequestKind`; `contains` and `not contains` take a list on the left. An `Object` has `owner`, an avatar or a group, whose `kind` says which.

## Goals / Non-Goals

**Goals:**

- One handler can say an alternative, in the words the filter already uses.
- The safety of the tests carries over: nothing that an absent value kept out gets in because the test stands in an expression.
- The short form of `perms` accepts what the rules as written accept, wherever tests with `and` and `or` can say it, with one handler for a kind.

**Non-Goals:**

- `not` over an expression. Every operator has its negative form, so nothing is lost; and `not ( $ev.sender.person in banned )` would hold for a request with no avatar behind it, which `$ev.sender.person not in banned` keeps out on purpose.
- A test that a value is absent. It would close the last gap of the short form, and is a question of its own: what `absent` is to `==`, to a list and to `not in`.
- Expressions anywhere but in a filter.

## Decisions

### A filter's entries

`enum Entry { Test(Test), Expression(Expr) }`, with `Expr` a tree: a test, `And(Vec<Expr>)` or `Or(Vec<Expr>)`, and the brackets kept where they were written so that `show` gives them back. `filter add` makes an `Entry::Test` as today; `filter expression` makes an `Entry::Expression`; `filter remove N` and the numbers of `show` count entries.

Alternative considered: let `filter add` take an expression. One command would do, but `docs/events.md` and the user named `filter expression`, and a line that starts with `filter add` stays one comparison, which is what its errors assume.

### Reading an expression

A recursive reader over the command's words: an expression is terms joined by `or` or `||`; a term is factors joined by `and` or `&&`; a factor is `(` expression `)` or a test. A test is read by the reader of `filter add`, which takes the next three words, or four when the second is `not`. Since the reader knows whether it expects a test or a joining word, a word such as `or` in a test's right side is a value. A word that starts or ends with a bracket and is longer than the bracket is refused with the hint that a bracket stands alone, since `(hi)` may be a text someone compares with. `not` where a test is expected is refused by name.

Both spellings are stored as one, so `show` gives `and` and `or`.

### How an expression holds

Each test gives what it gives today: it holds or it does not, with "does not" for an absent value and for a membership that cannot be decided. `And` holds when every part does, `Or` when one does. With no `not` over them, `and` and `or` can only turn a test that does not hold into an expression that does not hold, or leave the outcome to the other branch; so there is no third value to carry, and "absent fails closed" is kept by construction. The spec's scenario "Absent on every branch" is the test of it.

`check` walks the tree and checks every test as it checks a test of the filter; the lists a handler names are those of its tests and of the tests in its expressions.

### The short form's new shape

`permission-requests`, "Auto-accept rules", "Script requests for several permissions" and "Exceptions of a rule" give it. In code the short form's two halves change, and nothing between them:

- **Writing a shape** makes one handler for a kind, with every list its filter names, and gives it the entries of the tables: a test where one comparison is enough (`tp`, `tprequest`, `friend`, `inventory`, and every `not in` on a list of objects, groups or experiences), an expression where there is an alternative.
- **Reading a rule** takes `all` from the absence of the entry on the kind's lists of entries, and the entries and exceptions from the lists, as before.

An entry is the short form's own when it names one of the kind's lists; for `accept-script`, the lists of the permission the entry is for. An entry the operator added that names such a list too would be taken for the short form's and replaced: the README says to keep one's own lists for one's own tests.

`accept-script` is made with the first script permission that gets a rule or an exception, with the eight lists of entries of the four permissions, and with an entry for each permission whose rule is not `all`. A permission nobody gave a rule has the empty lists, so its entry holds only for a request that does not ask for it, which is what an empty rule says.

The handlers `accept-anim`, `accept-attach`, `accept-controls`, `accept-camera`, the dependent handlers and the list `accept-script-kinds` are not made any more. Nothing has to be migrated at run time: the handlers and lists live for one run of the bot and are made again from the config and the startup script at the next.

### A group's object and an exception that is an avatar

`$ev.sender.person not in except-KIND` does not hold for an object that a group owns, since it has no avatar behind it; the rules accepted such a request. `$ev.sender.owner.kind == group or ...` in front lets it through, in the kinds an object can ask for. An object whose owner the grid has not confirmed has no `owner` at all: both tests read an absent value, the entry does not hold, and the request waits. That is the one gap left for a test of absence, and the safe side of it: the owner nobody confirmed may be the avatar the exception names.

### What RLV grants

`$ev.granted contains KIND` in the entries of `attach` and `controls` puts back what "Acceptances that RLV switches on" said before the short form: those two count as auto-accepted while `acceptpermission` is in force. `granted` is empty otherwise, so the test costs nothing then. The deltas of `rlv-restrictions` and of "RLV restrictions come before the rules" take the wording back to that.

## Risks / Trade-offs

- [A startup script names a handler or a list that is no longer made, such as `handler accept-anim rate limit 200` or `list accept-script-kinds add anim`] → The command fails with the error for a handler or a list that does not exist, and the startup script stops there, as it does for any refused command. "Upgrading" lists the names that went and what to write in their place.
- [The short form accepts more than it did since the last change: several permissions from a listed sender, a group's object beside an avatar exception] → It accepts what the rules as written say, and never more: the table of requests and rules that `covers` measures is run again, and the cases it marked as "accepted by the rules, left waiting" shrink to those the spec still names.
- [One handler for every script request shares one rate limit, where the per-kind handlers had one each] → 50 in a minute for all four permissions together. `perms status` shows the handler as off for each of them, and `handler accept-script rate limit` raises it. The README says so.
- [`handler accept-script show` is long: up to four expressions on entries and eight on exceptions] → Each starts with the permission it is for, and `perms status` stays the short reading. The README shows one and explains its three parts.
- [An operator's entry that names one of the short form's lists is taken for the short form's own] → The README says so; lists with other names are never touched.
- [Two spellings of the joining words] → `show` gives one, so what is read back is uniform; the README uses the words and mentions `&&` and `||` once.

## Migration Plan

A filter of tests needs nothing. A startup script that names a handler or a list the short form no longer makes has those lines changed as "Upgrading" says: what was said to `accept-anim` and its like is said to `accept-script`; what was added to `accept-script-kinds` is `perms autoaccept KIND all`. Handlers an operator wrote by hand for the cases the short form left waiting may stay or go; a request two handlers accept is accepted once.
