## Context

See `proposal.md` for the motivation. What shapes the approach:

- The rules are held by `autoaccept::Accepter`, a handler of `bot-handlers` that `russel-handlers` puts before the scripted handlers in the list `rslbot` makes its bot with. It keeps a `perms::Rules`, read from the config's `[perms]` tables, answers `perms autoaccept`, `perms revoke` and the rule lines of `perms status`, is handed every `request` event, and gives `accept KIND #NUMBER` for a request that `covers` says the rules accept. The bot adds the `waiting:` lines to `perms status` and answers `perms waiting` itself.
- `stands_for` and `covers` in that file are the rules as code: an entry against the fields of a `request` event, and a kind's rule with its exceptions. A test holds them against `perms::Request::matched_by`, which the operator's `accept KIND WHO` uses.
- The scripted handlers (`scripted::Handlers`) are one handler of `bot-handlers`. They keep the handlers the operator makes, in the order they were made, and the lists of `value-lists` (`scripted/lists.rs`). They answer `handler`, `list` and `autoreply`, the last as a short form that makes the handler `autoreply` when there is none and then changes it as `handler` commands would; `Handlers::from_config` runs that short form for the config's deprecated `[autoreply]` table before anything else.
- A list has one type. An `Avatar` list takes names and UUIDs; an `Object`, a `Group` and an `Experience` list take UUIDs. A test is one comparison, and the tests of a handler all have to hold: no handler can say "this object or its owner".
- `$ev.sender.person` is the avatar that sent a request or that the grid confirmed as the owner of the object that sent it, and is absent otherwise. A test on an absent value never holds, with `not in` as with `in`.
- A handler named `A:B` depends on `A`: it is made only when `A` exists and acts only while both are enabled.
- A `request:script` event has `permissions`, every permission asked for, and `kind`, which is `multiple` when there are several. `LIST in NAME` holds when every value of the list is in the named list.
- A handler has a rate limit of 50 firings in a minute, and since `add-scripted-movement` the `region` and `teleport` events of a teleport that an `accept $ev` began are held back from the scripted handlers.

## Goals / Non-Goals

**Goals:**

- One way to say who is accepted: handlers and lists the operator can read, change and switch off with the commands they already know.
- `perms autoaccept`, `perms revoke`, `perms status` and the `[perms]` tables keep their forms and answers, so a startup script and a config that work today still load and say what they said.
- The handlers never accept a request that the rules as they were written would not. Where an ordinary test cannot say what an entry said, the request waits.

**Non-Goals:**

- Accepting exactly what the rules accepted. `proposal.md` lists where the handlers are stricter; closing those gaps needs `filter expression`, a list of mixed types or a test on `permissions` less those RLV grants, each a change of its own.
- A second copy of the rules. What `perms status` prints is read off the handlers and lists, so a list the operator changes by hand changes the rule.
- Guarding the handlers against the operator. A handler `accept-tp` whose action the operator rewrote does what it then says.

## Decisions

### A rule is a shape of handlers and lists, not a script of steps

The short form has one function per kind that reads the kind's rule off its handlers and lists, and one that brings them to the shape `permission-requests`, "Auto-accept rules", gives for a rule: which handlers exist and are enabled, which of the tests that name the kind's own lists each has, and what the lists hold. `perms autoaccept` and `perms revoke` read the rule, change it as the command's table says, and write the shape; `perms status` only reads. The tests are recognised by the list they name, so a test the operator added is neither read nor removed.

Alternative considered: carry each command out as a fixed run of `handler` and `list` commands, as `autoreply` does. `autoreply` sets its handler up once and then changes a parameter; a rule needs tests added and taken away as lists fill and empty, which a fixed run cannot say.

### What the lists hold

A name goes into `accept-KIND` or `except-KIND` as an avatar by name. A UUID goes into that list as an avatar by UUID and into every other list the kind has, since the bot does not look an entry up and cannot know whether it names an avatar, an object, a group or an experience. An avatar's UUID in a list of objects matches nothing, and the other way round. When the rule is read back, a UUID that several lists hold is one entry, in the place it has in the first of them.

`perms autoaccept KIND all` and `perms revoke KIND all` empty the kind's lists of entries, as the rule they replace is gone today; the lists of exceptions stay.

### `all`

For a kind with one event of its own the rule `all` is the handler `accept-KIND` without its test on `accept-KIND`. Its dependent handlers stay as they are: they come after it and find the request answered.

The four script permissions share one event, and "every permission asked for is accepted from everyone" is one test on one list: `$ev.permissions in accept-script-kinds`. So their `all` is membership in that list, and `accept-script` is the one handler that reads it. The handlers `accept-KIND` of those kinds carry `$ev.kind == KIND`, which does not hold for a request of several permissions; without it `accept-anim` would accept a request for `anim` and `attach` whole.

Alternatives considered: a handler for each set of permissions, which accepts what the rules accept for avatars at the cost of up to fifteen handlers; and no handler for several permissions at all. The user chose the one in between.

### Exceptions

A `not in` test on an exception list is in a handler only while the list holds something. With it there always, `$ev.sender.person not in except-anim` would fail for every object that has no avatar behind it, and a rule `all` without exceptions would stop accepting those. `accept-script` carries the tests of every script permission that is in `accept-script-kinds` and has exceptions; it cannot know which permissions a request asks for when it reads its filter, so an exception of one of those kinds holds for all of them.

### The handler in Rust goes

`russel-handlers` makes the bot's list without `Accepter`, and `Handlers::from_config` sets the rules of the config up, after the `[autoreply]` table and before the startup script, so the handlers of the rules are the first scripted handlers that are made, as the `Accepter` was asked before every scripted handler. `PermsRequest::Autoaccept`, `Revoke` and `Status` are answered by `Handlers::command`; the bot's part of `perms status` and `perms waiting` are untouched. `Rules` stays in `russel-core` as what the config is read into.

`stands_for` and `covers` move into the tests of `scripted` as the measure of what the rules accepted. A table of requests and rules, the one the `Accepter`'s tests have today with the cases of "Where a rule's handlers accept less" added, is run through both: whatever the handlers accept, `covers` accepts, and where `covers` accepts and the handlers do not, the case is one the spec names.

### The operator log

Nothing new: the scripted handlers write `handler accept-tp: request:tp` when the action starts and the line of the accepted or refused `accept`, as for any handler. The `Accepter`'s line for a request of which one kind was not auto-accepted has no successor, since a handler whose filter turns an event away writes nothing; the bot's line that the request waits still names every kind.

### Settled while building

- **A list of another type.** `perms autoaccept tp "Jane Doe"` against an operator's list `accept-tp` of the type `string` would succeed as a `list accept-tp add`, since a `string` list takes any word. The short form checks the type of every list it needs before it changes anything, and fails with an error naming the list and both types; nothing is made. A handler of the operator's that cannot take the rule's tests fails with the error `handler NAME enable` gives, and the command changes nothing either: the short form restores the lists and handlers it touched.
- **How a name is shown.** A list keeps an avatar's name as `names::full_name` gives it, `jane doe`, and `list NAME show` keeps printing that. The list also remembers how each name was written when it was added, by the short form or by `list NAME add`, and `perms status` prints that form, so that the answer for rules the short form wrote is the text `perms::Rules::status` gives.
- **A handler of the name for another event.** A handler `accept-tp` the operator made for another event is not read as the rule `all`: it accepts no teleport offer.
- **What `all` of a script permission makes.** It makes `accept-script` and `accept-script-kinds` only; the kind's own handlers and lists of entries are made when the rule first has an entry, or an exception lists something while they exist.
- **The config's rules in the log.** Setting up the config's rules writes one line for each kind that made something, `the config's rule for tp made the list accept-tp, the handler accept-tp`, so that the first start with the new build says what it made.
- **The unchanged scenarios.** Every scenario of `permission-requests`, `rlv-restrictions`, `bot-config` and `friend-list` that speaks of a rule and that this change leaves as it is has a test that passes: the parsing of the `perms` tables in `russel-core`, the bot tests of the removed handler, now in `bot_tests/autoaccept.rs` with the log lines of the handlers that take its place, and the tests of the short form in `scripted/tests/autoaccept.rs`.

## Risks / Trade-offs

- [Requests that were accepted wait: several permissions with a list among their rules, `attach` or `controls` under `acceptpermission` beside another permission, objects without an avatar once a kind has an avatar exception, an invitation whose inviter the grid does not find] → Each is a scenario, the README's "Upgrading" lists them with a handler the operator can write for each, and `perms waiting` shows what waits. Waiting is the safe side.
- [A flood of requests disables a handler at 50 in a minute, where the rules had no limit] → `perms status` shows the handler as off, the operator log names it, and `perms autoaccept` for the kind or `handler NAME rate limit` mends it. The README says so beside the command.
- [`handler list` and `list` grow by up to eighteen handlers and thirty-five lists the operator did not type, when every kind has entries and exceptions of every sort] → Only what a rule needs is made, and every name starts with `accept-` or `except-`. `handler list` in the README is shown with them.
- [An operator's own handler or list already has one of the names] → The short form fails with that handler's or list's own error and makes nothing; the README names the prefixes as taken.
- [A handler the operator changed makes `perms status` say less than what happens] → It reads the shape only. A handler that is disabled or gone is shown as off; a further test is not shown, and `handler NAME show` is where to look. The README says that `perms status` reads the rule, not the handler.
- [The handlers of the rules are scripted handlers, so the arrival of an auto-accepted teleport is held back from the others] → The operator adds what was to follow the arrival to the action of `accept-tp`, after `accept $ev`; the scenario "A further command" shows it.
- [The order of handlers decides who answers a request first, and a rule first set by a command at run time comes after the handlers that exist] → The config's rules and the setting commands at the head of the startup script come first, as before. The scenario "Made before the rule" pins what happens otherwise.

## Migration Plan

A config and a startup script load unchanged. On the first start with the new build the bot makes the handlers and lists its rules need, and the operator log lists them. An operator whose rules fall under a case of "Where a rule's handlers accept less", or of "Script requests for several permissions", reads "Upgrading" and adds a handler by hand; nothing has to be undone to go back to the old build, since nothing is written to the config.
