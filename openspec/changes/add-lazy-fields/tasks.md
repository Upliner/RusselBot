# Tasks

## 1. The type and the lazy value (`russel-core`: `events.rs`)

- [x] 1.1 Run `cargo test --workspace` before anything is changed and write the number of tests it runs at the end of this line, for 6.1; verify that the number is here: 2738
- [x] 1.2 `Type::Lazy`, named `lazy<T>`, and the fields that are lazy in the tables of `Avatar`, `Object`, `Group`, `Experience` and `Sender`, as `design.md`, "The type and the value", says; verify with tests that each of the seven fields of `docs/objects.md`, "Lazy fields", resolves to `lazy<T>` with the `T` the table gives, that no other field does, and that `lazy<T>` is no type of a list or of a handler parameter
- [x] 1.3 `Value::Lazy` with what it is ready with and its `events::Lookup`, made by the builders of the events where they write an absent name, owner or person today; verify with tests as the events' records read for every scenario of `bot-events` "Lazy values", "A name that is lazy" of "Who and what", an object without a UUID, whose owner has no lookup, and that every existing test of what an event carries passes with the ready value read where it read the field
- [x] 1.4 `docs/objects.md`: the marks `T? -> lazy<T>` become `lazy<T>`, "Lazy fields" says built, and the head lists the type among what is built; verify that the document names no field as lazy that 1.2 does not, and the other way round

## 2. Lookups a handler asks for (`russel-core`: `handler.rs`, `bot.rs`)

- [x] 2.1 `Act::Lookup` and `View::looked_up`, with the bot's table of lookups under way, each with the deadline of `msglog::NAME_WAIT`, joined by a second asker and counted in `Bot::next_deadline`; verify with bot tests, using the recording handler, for every scenario of `bot-handlers` "Looking a value up", and that the handlers are asked for their next step when a lookup is answered and when it runs out
- [x] 2.2 The four lookups answered from what the bot takes in today: an avatar's names from the recorder's cache and `names_resolved`, a group's name from its profile, an experience's name from `experience_named`, an object's owner from `ObjectOwner`; what was told is kept for later events as `design.md`, "The bot's side", says; verify with bot tests for every scenario of `bot-events` "Lookups behind a lazy value", "Ready the next time" of "A value is looked up once for an event", that the message log, `group info`, the requests and the payments get the answers they got, and that a lookup without a session fails at once

## 3. Reading a lazy value (`russel-handlers`: `scripted.rs`)

- [x] 3.1 A method as a step of a path: `Word::read` takes `quick()`, `get()`, `must()` and `ready()` and refuses any other name before `()`; `check` types a path through lazy fields and methods; `handler NAME show` gives a path back as written; verify with tests in `scripted/tests/lazy.rs` for every scenario of `event-handlers` "Where a method may stand", "A method at the end of a path" of "Values in a command", and that a path with a method in its middle is shown as written
- [x] 3.2 Reading a word with the outcomes of an event's lookups, as `design.md`, "Reading a value can wait", says: a value, a lookup that is needed, or a `must()` that cannot give its value; verify with tests of the reading alone, with outcomes given by hand, for every scenario of "Methods of a lazy value", "Through a lazy field" and "A type after a lookup" of "A lazy value read without a method", and "Null after a lookup" of "Null tests"
- [x] 3.3 A comparison with an avatar written by name, and a membership test on a list that holds one by name, need the names where they were undecided; verify with tests for every scenario of "An avatar compared by name" and the changed "A name the bot does not know" of "A membership test that cannot be decided", and that a list of UUIDs needs no lookup

## 4. Filters and firings that wait (`russel-handlers`: `scripted.rs`)

- [x] 4.1 A firing reads its pause key and the words of its commands through the loop that asks for a lookup and waits; the outcomes are kept with the event and shared by the handlers it was handed to; verify with tests that drive the handlers with typed events and a `View` whose lookups the test answers, for "In an action" and "A pause key" of "A lazy value read without a method", the three scenarios of "An absent value in a firing", "Two handlers, one lookup", "Read twice in one action" and "Failed once" of `bot-events` "A value is looked up once for an event"
- [x] 4.2 The filter task of a handler, as `design.md`, "The filter as a task", says: read at once where no lookup is needed and none of the handler's events waits to be filtered, in order otherwise, and no lookup behind a test that no longer matters; verify with tests for every scenario of "A filter that waits" and "Events behind a filter that waits", the changed "Not and absent" of "Tests on text", that a filter with no lazy field is read inside `fire` as before, and that a handler disabled or deleted while its filter waits drops the events that waited
- [x] 4.3 What a failed lookup does: the line for `get()` and for a field read without a method, the firing given up or the event turned away for `must()`, and no line for `quick()`; verify with tests for every scenario of "A lookup that fails", with the exact lines
- [x] 4.4 Bot tests in `russel-handlers/src/bot_tests/lazy.rs`, through a bot with the stand-in grid: "Waited for" of "Methods of a lazy value" with the grid answering a second later; "A line for a failed lookup" with the clock moved past the time limit; "A payer by name" of "An avatar compared by name"; "A person that is looked up" of `bot-events` "Sender"; "Another handler does not wait"; and that the handlers of `perms autoaccept` and of `autoreply` make no lookup; verify that each has a test

## 5. What the operator reads

- [x] 5.1 README, "Event handlers": lazy fields and which they are, the four methods, what a field read without one does, a filter that waits and how to keep one instant, what a failed lookup writes, and examples that greet by display name with `must()` and that test a name with `quick()`; "Upgrading": the breaking change and `.quick()`; verify that every command, answer and log line the README quotes is one a test of 3.1 to 4.4 expects
- [x] 5.2 `docs/events.md`: rule 3 of "What a handler sees" with the lazy fields as built, the notes on names in the tables, and this change among the built ones with lazy lists and lazy fields of later events among what waits; verify that nothing the document marks as built is missing from the four specs

## 6. End to end

- [x] 6.1 Run `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-lazy-fields --strict`; verify that all pass and that the default build runs the number of tests of 1.1 plus the new ones
- [x] 6.2 On the rig, with the new build: a handler for `im:avatar` that answers with `$ev.sender.display_name` sends the name to an avatar the bot has not seen since its start, a moment later than a second handler without the field answers; the same with `.quick()` gives the firing up at once the first time and sends the name the second time; a handler with `must()` on the name of an avatar while the name service is stopped is given up after 5 seconds with its line; a handler for `money:received` with `$ev.party in trusted`, the list holding `Rig Owner` by name, acts on `pay.py 5` right after the bot's start; a handler for `im:object` with `$ev.sender.person in trusted` acts on the asker box's `say /78 im hello`; `handler NAME show` gives the methods back as written; the handlers of `perms autoaccept` accept as before with no lookup in the log; verify that each row behaves as said
- [x] 6.3 `docs/test-rig.md`: a section "Lazy fields" with the rows of 6.1 and 6.2, their results, and what the rig cannot show, such as an experience's name; verify that every row has its result

## 7. `person` as `lazy<Avatar?>`

- [x] 7.1 `Value::Lazy` tells "ready with null" from "not ready"; `Sender.person` is typed and named `lazy<Avatar?>`, ready with null for a `System` and for an object whose owner is a group, and not ready for an object whose owner is not known, with or without a lookup; `ready()` is true where the field is ready; `must()` gives null for a field ready with null or looked up as null, and ends the firing only where the field is not ready and its lookup fails or there is none; verify with tests for "Object of a group" and "A person the grid did not give" of `bot-events` "Sender", "Ready with null" and "Must with null" of `event-handlers` "Methods of a lazy value", and that every test of before passes
- [x] 7.2 `docs/objects.md`: the `Sender.person` rows as `lazy<Avatar?>`, and the decision on `ready()` as "true where the field is ready"; `README.md`'s `ready()` and its list of the lazy fields; `docs/events.md` where it says the same; verify that no document says `ready()` is true only with a value
- [x] 7.3 Run the checks of 6.1 again; verify that all pass and that the default build runs the tests of 6.1 plus the new ones

## Workflow follow-up

- Archive the change once it is reviewed, so that the deltas are merged into `bot-events`, `event-handlers`, `bot-handlers` and `value-lists`.
- What `docs/objects.md` leaves for later comes next: the lists the bot keeps as lazy values, and `state`, `placement` and `distance` as lazy fields when an event carries them.
