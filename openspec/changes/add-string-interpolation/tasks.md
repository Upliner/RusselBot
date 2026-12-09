# Tasks

## 1. Before anything is changed

- [x] 1.1 Run `cargo test --workspace` and write the number of tests it runs at the end of this line, for 2.2, 3.2, 5.3 and 8.3; verify that the number is here: 3782
- [x] 1.2 List every test under `crates/` that pins a reading this change rewords, with its file and line, at the end of this line, for 2.1 and 3.1: an argument that starts with `$"` split with its quotes taken off, an argument that starts with `$$` read as a literal, and the error for an argument that starts with `$` and is no value; verify that the list is here: no test splits an argument that starts with `$"`; `scripted/tests.rs:692` (`$$ev` read as a literal, which is now refused); the error for an argument that starts with `$` and is no value keeps its words, so `scripted/tests/grid.rs:265` and `scripted/tests/family.rs:239`, which pin its start, stay as they are

## 2. The command line (`russel-core`: `control.rs`)

- [x] 2.1 `control::split` keeps an argument that starts with `$"` outside double quotes as it is written, up to the quote that closes it, with `\"` and `\\` inside, and on to the next blank; one that is not closed is the error of a command that ends inside double quotes; verify with tests in `control.rs` for the four scenarios this change adds to `startup-script`, "Arguments of a command", that `${"a } b"}` is still one argument, and with a test beside those of the XMPP control contact and of the web console for the scenario this change adds to `xmpp-gateway`, "Control contact"
- [x] 2.2 Run `cargo test --workspace`; verify that it passes with the number of 1.1 plus the tests of 2.1, and that no other expectation of `split` changed

## 3. Reading a template (`russel-handlers`: `scripted.rs`)

- [x] 3.1 `Word::Template` with its two sources, as `design.md`, "One `Word`, two sources", says; the reader of a written one: the quotes, then the pieces, with `\$`, and the refusals of "Writing a template"; the reader of `$$` and a variable, with its refusals; no template in a piece, in the arguments of its methods either; verify with tests in a new `scripted/tests/templates.rs` for the scenarios of "Writing a template" and of "A template kept in a variable" that are answered when a command is run, for "In braces" of "A template" and of "A template kept in a variable", for the three this change adds to "Values in a command", and that a template is read as an argument of `by_name()` and of `find()`
- [x] 3.2 Run `cargo test --workspace`; verify that it passes with the number of 2.2 plus the tests of 3.1, and that the tests listed in 1.2 are the only ones reworded

## 4. Typing (`russel-handlers`: `scripted.rs`)

- [x] 4.1 `enable` types a written template: each value for the handler's event, a `string` or a type `into<string>()` casts, the template a `string` that fits wherever one does; verify with tests in `templates.rs` for the scenarios of "The values of a template" that `enable` answers, and for "In a pause key", "In a test", "Written into a variable" and "The argument of a lookup" of "A template" as far as `enable` goes
- [x] 4.2 `enable` types a kept template: its variable a `string`, and the text it holds then read and typed as a written one, a variable without a value passed; verify with tests in `templates.rs` for "Not a text" of "A template kept in a variable" and for "Refused by enable" and "A template that reads itself" of "A kept template that does not read"

## 5. Reading the value (`russel-handlers`: `scripted.rs`)

- [x] 5.1 A written template read: pieces left to right, a value put in as `into<string>()` gives it, a lazy one as `get()` reads it, `Read::Needs` of a value for the whole, null where a value is null; one word of a command's text, joined with the others by single blanks, and not read again; verify with tests in `templates.rs` for every remaining scenario of "A template" and "The values of a template" and for "A quote inside", "A dollar and a brace as text", "A quoted argument in a value" and "A line end inside" of "Writing a template"
- [x] 5.2 A kept template read: the variable's text cut and typed each time, the pieces of the last text kept beside the word, null with a line in the operator log where it does not read, once for a firing, and null where the variable has no value, with only the line of an absent value; verify with tests in `templates.rs` for every remaining scenario of "A template kept in a variable" and "A kept template that does not read"
- [x] 5.3 Run `cargo test --workspace`; verify that it passes with the number of 3.2 plus the tests of 4.1 to 5.2

## 6. `show`

- [x] 6.1 `Display` writes a written template as `$"TEXT"` with its escapes and its values in braces, and a kept one as `$$` and its variable; verify with tests in `templates.rs` for the three scenarios this change adds to "A braced value as show gives it", and that every template of the tests of groups 3 to 5 that was read is shown in a form that reads as the same `Word`

## 7. What the operator reads

- [x] 7.1 README: a section "Templates" beside "Casts": `$"TEXT"` and `${"TEXT"}`, what a value in it is and what it may be, `\"`, `\\` and `\$`, that a text between plain quotes is not touched, `$$params.NAME` with an example of setting the text and changing it, what `enable` checks and what the log says later, the warning not to copy the text of an event into a variable that is read as a template, and the note that a shell needs single quotes around a template given to `rslbot ctl`; `russelbot.example.toml`: one commented handler with a greeting kept in a parameter; verify that every example is a line of a test of groups 3 to 6
- [x] 7.2 `docs/objects.md`: the template among the forms of a value, with its two sources; `docs/events.md`: the decisions of `design.md` with the alternatives not taken, and what is open; verify that neither file still says that a text with values is to come

## 8. Through the bot, and end to end

- [x] 8.1 Bot tests in a new `russel-handlers/src/bot_tests/templates.rs`, through a bot with the handlers of `russel_handlers::all` on the stand-in grid: a startup script that makes `greet` for `im:avatar` with the action `im $ev.sender $"Hello, ${ev.sender.name}!  You wrote \"${ev.text}\"."`; a message is answered with the text, its two blanks and its quotes; `greet` with `$"Hello, ${ev.sender.display_name}!"` asks for the name and answers after it; a second handler with the parameter `message_template` and the action `im $ev.sender $$params.message_template` answers with the text as it is set, and with the new one after `handler NAME param message_template set` is run; set to a text that does not read it sends nothing and the operator log has the line; and a message that is `${params.secret}` is sent back as it is by `You wrote: ${ev.text}`; verify that the tests pass
- [x] 8.2 `handler greet show` through the control socket, the XMPP control contact and the web console gives the template as `$"TEXT"` and the kept one as `$$params.NAME`, and each of the three takes the line that sets the action; verify with a test beside each of the three for a control line
- [x] 8.3 Run `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`; `openspec validate add-string-interpolation --strict`; verify that all pass, and write the number of tests at the end of this line, the number of 1.1 plus the new ones: 3827
- [x] 8.4 On the rig, the bot in its region and `Rig Owner` as the second avatar through `listen.py`, with a startup script that makes these handlers for `im:avatar`: `hello` with the test `$ev.text == hello` and the action `im $ev.sender $"Hello, ${ev.sender.name}!  You are ${ev.sender.uuid}."`; `plain` with the test `$ev.text == plain` and the action `im $ev.sender "Hello, ${ev.sender.name}!"`; and `kept` with the parameter `message_template` of the type `string` set to `Kept: ${ev.sender.name} wrote ${ev.text}`, the test `$ev.text contains kept` and the action `im $ev.sender $$params.message_template`; send `hello`, `plain` and `kept one`; then run `rslbot ctl handler kept param message_template set` with the text `Now: ${ev.sendr.name}` between single quotes and send `kept two`; then set it to `Now: ${ev.text}` and send `kept ${params.message_template}`; verify that `hello` is answered with the name, the two blanks and the UUID, `plain` with the text and its braces as written, `kept one` with the name and `kept one`, that `kept two` is not answered and the bot's log names `kept`, the variable and `sendr`, that the last is answered with `Now: kept ${params.message_template}`, and that `handler hello show` and `handler kept show` give the two forms
- [x] 8.5 `docs/test-rig.md`: a section "Templates" with the rows of 8.4 and their results, and what the rig does not cover; verify that every row has its result

## Workflow follow-up

- Archive the change once it is reviewed, so that the deltas are merged into `event-handlers`, `startup-script` and `xmpp-gateway`.
