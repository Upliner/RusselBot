# Design

## Context

See proposal.md for the motivation, and `docs/events.md` and `docs/objects.md` for the design of the whole event system, of which this change builds the first part. What shapes the approach:

- **The bot is one synchronous state machine.** `Bot::control_as` carries out a `control::Request` and answers on a `Sender<Response>`. Most commands answer inside that call. Some are parked and answered later: `im` to an avatar given by name waits for the name lookup, up to 10 seconds. `im` to a UUID answers at once (`Commands::with_avatar`, `Commands::act`).
- **Commands are stringly typed.** `Request::decode` reads tab-separated fields, and most variants keep their arguments as strings "still to be read". There is no table of command signatures.
- **Whose command it is** is `commands::Origin` (`Operator`, `Exempt`, `Rlv`, `Bot`, `Page`). It decides the RLV limits, the tag in the operator log and how a refusal is worded. `Bot::control_as` picks it, and uses up an `rlv mode override` on the way.
- **Autoreply is written into `Bot::im_received`.** It asks `autoreply::Autoreply` for the text, checks RLV, sends with `Session::autoresponse`, records `im_auto` and starts the pause, all in one step. `Bot::record_sent` records every `im` that went out as `im_out` and starts the recipient's pause, whether autoreply is on or off.
- **The startup script already runs commands by itself.** `startup::Script` hands out one command, keeps the `Receiver<Response>` of the command in flight, and `Bot::startup_rest` polls it from the main loop. The setting commands at its head run before the first login and must answer at once.
- **Pure modules.** `perms.rs`, `dialogs.rs` and `groups.rs` hold what the bot knows without I/O, and the bot calls into them. Their scenarios are unit tests.

## Goals / Non-Goals

**Goals:**

- Autoreply behaves as `im-autoreply` says after it has become a handler, apart from the two changes the proposal marks as breaking.
- A value from an event reaches a command without ever being text that a parser reads. That is the safety property of the whole system, and it has to hold from the first change.
- Everything a handler is (its checks, filter, pauses, rate limit and compiled action) lives in modules without I/O and is tested without a grid.
- The places a later change extends are tables: the events and their fields, the commands an action may use.

**Non-Goals:**

- A signature for every command. Only `im` and two forms of `handler` get one.
- Saving handlers, or showing them in the web interface. The Console tab and the XMPP control contact take the `handler` command as they take any other.
- A general expression language. A filter is a set of `==` and `!=` tests.

## Decisions

### Two modules without I/O: `events.rs` and `handlers.rs`

`events.rs` holds the types, the values and the event table. `handlers.rs` holds the handlers: their definitions, the checks of `enable`, the filter, the pauses, the rate limit, the compiled actions and the firings that wait. Neither sends anything. `Bot` builds an event, hands it to `handlers.rs`, and gets back what to carry out.

*Why two.* The event table grows with every later change (`request`, `chat`, `money`), while the handler machinery should not have to change for a new event. `bot-events` and `event-handlers` are split the same way.

### Events are described by a table, values are a tree

A value is an enum: text, whole number, truth value, UUID, duration, moment, enum name with its type, a record (its type's name and its fields), or absent. An event is a record. A static table gives, for every event name, its fields and their types, and what a subtype narrows (`sender` on `im:avatar`). Record types (`Avatar`, `Object`, `Sender`) are entries of the same table.

A path such as `$ev.sender.person.uuid` is resolved against the table when the handler is enabled, which gives its type and the error for a field that does not exist. At a firing the same path is walked over the value tree and yields a value or absent. A member's name in a path (`.Avatar`) is a step that yields the value or absent by its `kind`.

*Why not Rust structs with accessor code per field.* Every later event would add code to the path resolver. With a table, a new event is data plus the code that builds its value.

### An action is compiled to typed commands, never to a command line

`handler NAME action ...` keeps the words as written. `enable` compiles them: each command is looked up in the table of commands an action may use, and each argument becomes a literal or a path with a type that is checked against the argument's. A firing builds a `control::Request` straight from the compiled command and the event's values:

- `im`: an `Avatar` value becomes the UUID in `Request::Im.to`, which `Commands::with_avatar` uses as it is, without a lookup. `string` values and literal words are joined with single spaces into `Request::Im.text`, which nothing parses. A literal avatar keeps today's reading (a name is looked up).
- `handler A pause start`: the key values go into the request as values, not as words.

*Why not render the command to a line and decode it.* That is the path where `$ev.text` holding `--type regular` or a tab would change the command. The typed path cannot be reached by text at all. The scenario "Text that looks like an option" in `event-handlers` holds by construction.

*Why only `im` in this change.* `say` reads its message as a chat bar does, so it needs a second, unparsed entry before it can take a value safely. Each further command is such a decision. The table is where they are added.

### `handler` and `--type` in `control.rs`

`Request::Handler(HandlerRequest)` has one variant for each form, decoded in `Request::decode` with the errors that name what a form takes. Arguments that may hold values (tests, pause keys, actions, `pause start`) stay words until `enable` or, for `pause start` from the operator, until the command is carried out and the key's types are known.

`Request::Im` gets a field for the type: `Default`, `Regular` or `Autoresponse`. `--type` is read only as the first argument after `im`. `request_line` joins the message words after the avatar, so it has to skip `--type TYPE` when it counts.

### `Origin::Handler`

A new origin beside `Bot`. Its log tag is `handler`, its RLV limits are those of `Bot`, it is not the operator's (a refusal is worded without the way past it), and it resolves the type `Default` of `im` to an automatic response. The bot hands an action's command to `Commands::handle_through` with this origin through an entry of its own, beside `Bot::control_as`, so that it never reaches `Rlv::take_override` and never switches the placement mode.

An action's `handler` command goes to the handlers directly and not through `Commands`.

### An automatic response through the `im` command

`After::Im` carries whether the message is an automatic response. The `Grid` trait gets the automatic-response send that `Session::autoresponse` and the test grid already have. `SentIm` gains `auto` and who sent it. `Bot::record_sent` records `im_auto` or `im_out` by `auto`, and fires `sent:im`.

`Bot::answer` stays for the reply RLV viewers send to a blocked message. It does not go through `record_sent`, so it fires no `sent:im` and starts no pause, as `im-autoreply` asks.

The RLV check of an autoreply moves from `Bot::im_received` to `Commands::act`, which already makes the same check for every `im`: `limits.im(id, talking)`, with the sender among those the avatar is talking with since `Commands::im_received`. So `sendim` holds an autoreply back and `startim` does not, as today. The refused command's log line names the avatar as `commands::whom` does, so the line `im-autoreply` asks for stays.

### Firings are carried out as the startup script is

`Bot::im_received` (after the RLV check and the record) and `Bot::record_sent` build an event and give it to the handlers, which read the filters at once and queue a firing for each handler that passed. Then, and from the main loop beside `Bot::startup_rest`, the bot services the handlers: for each handler with no command in flight it takes the next firing, looks at the pause and the rate limit, and hands over the action's first command with a channel for its answer. An answer that is already there is taken in the same pass, so an action of `im` to a UUID runs to its end inside the call that delivered the event. Autoreply answers "at once", as today.

The pause is looked at when the firing's turn comes, which is what keeps two messages of one avatar that arrive together from being answered twice.

A firing is taken out of the handlers before its command is handed over, since that command can come back into them: `handler A pause start` changes a pause, and an `im` fires `sent:im`, which queues firings for other handlers. The service pass repeats until nothing more can start.

*Why not carry an action out inline where the event is built.* An `im` to a literal name is parked for a lookup. One mechanism that waits for an answer covers both cases, and the startup script has shown it.

### Pauses and the rate limit

A handler's pauses are a map from the key's values to the moment the pause started. A key value is kept in a form that can be hashed: an `Avatar` as its UUID, which is why `pause start` written out takes a UUID and no name. Whether a pause is running is computed from the current period, so a new period applies at once. Pauses that have run out are dropped when a pause starts, as `Autoreply::sent` does today.

The rate limit is one moment and one count. A firing whose turn comes after the period has ended starts a new period.

### No instant message from a handler for `sent`

What an action causes fires no event, `sent` events excepted. So the one loop this change could have is a handler for `sent:im` whose action is `im`. The rate limit would stop it, but only after 50 messages to somebody. `enable` refuses such a handler. A later change that lets an action use more commands has to look at this again.

### `autoreply` is a short form in the bot, `Autoreply` goes

`Bot::autoreply_command` keeps its checks and its answers and calls the same functions of `handlers.rs` that the `handler` command calls. It makes the handler when there is none, for every form but `status`, so that `autoreply pause 30m` in front of `autoreply message` works as it does today.

The `[autoreply]` table is carried out through the short form when the bot starts, in front of the head of the startup script, where `bot-config` says the deprecated keys take effect.

`autoreply::Autoreply` and its tests go. `parse_duration`, `format_duration` and `check_message` stay where they are, since the config and `payments` use them.

### `handler` commands are setting commands

`startup::is_setting` takes `Request::Handler`. Every form answers at once and works without a session, which is what a setting command is. A handler that cannot be enabled then stops the bot as a config error, with the line.

## Risks / Trade-offs

- **An `im` sent while autoreply is off starts no pause any more.** The dependent handler that starts it is off with autoreply. → Specified in `im-autoreply`, said in the README under "Upgrading".
- **The rate limit can switch autoreply off.** A bot that 51 avatars message within a minute stops answering until `autoreply on`. → The log says so, `autoreply status` says so, and `handler autoreply rate limit` raises it. The README names the limit.
- **Firings that wait have no bound.** A flood of events for a handler whose action is parked (an `im` to a name the grid is slow to resolve) grows the queue. → Accepted as decided. An action with values answers at once, so autoreply never waits. Disabling the handler drops the queue.
- **`$` in a shell.** `rslbot ctl handler greet action im $ev.sender hello` has the shell put in an empty word. → The README shows the quoted form, and an action without an avatar is refused when it is set. The startup script, the Console tab and XMPP have no shell.
- **Today's autoreply tests go through a new path.** `bot.rs`, `russel-xmpp` and `russel-web` have tests that name autoreply. → They are kept and must pass unchanged, apart from the two specified changes. That is the proof of parity.
- **`handler list` is not a handler's name.** The name `list` is refused. → Any later word of this kind has to be reserved the same way, so `show` and the other forms come after the name.

## Migration Plan

Nothing is saved, so there is nothing to convert. A config with `[autoreply]` and a startup script with `autoreply` commands work as before. To go back, revert the change: no file on disk knows of handlers.

## Open Questions

- The exact text of `handler NAME show` and `handler list` beyond what `event-handlers` asks them to contain. It is settled while writing them and does not change a requirement.
