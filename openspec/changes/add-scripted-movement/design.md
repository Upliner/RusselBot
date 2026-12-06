## Context

See `proposal.md` for the motivation. What shapes the approach:

- `Request::Tp(Vec<String>)` carries its arguments still to be read: X, Y, an optional third that is Z when it is a number, and the region's words. `Request::Sit(String)` carries a UUID or `ground`. `Request::Stand` and `Request::Home` carry nothing. `tp` and `accept tp` are answered when the avatar has arrived or the teleport has failed, within 60 seconds; `sit` on an object when the simulator has confirmed or refused it, within 15; `stand`, `sit ground` and `home` at once.
- A handler's command is a `Job` that `Bot::handler_job` carries out with `Origin::Handler(standing)`. It goes to `Commands::handle_through` and is never offered to the handlers, so a handler cannot give a command that a handler answers. `home` is such a command: `placement::Keeper::command` answers it, and reads the origin only to tell the exempt command.
- The placement mode follows the `moved` events. The keeper goes to manual mode for a `moved` event of the operator, of the bot or of a handler other than itself, and `fire_moves` names the handler for a handler's command. So a scripted handler's `accept $ev` of a teleport offer already puts the bot in manual mode, whatever `event-handlers` says.
- The scripted handlers are one handler of `bot-handlers`. Every event passes through them on its way to the handlers the operator made, and they know which command of which action waits for its answer (`Flight`). `handler::View::state` gives them the avatar's state, with whether and on what it sits and at what height it is.
- Since `add-session-events` the `teleport`, `region` and `sit` events fire whatever caused them and are handed to the scripted handlers too. The session reports a standing avatar once in each new simulator, so the `sit:stood` of a teleport out of a seat can fire after the arrival, when the `tp` has been answered.
- `Word::read` and `check` give a command of an action its typed arguments; an absent value gives the firing up.

## Goals / Non-Goals

**Goals:**

- A handler can take the avatar somewhere, seat it, stand it up and send it back to its place, and nothing an event carries is read as a coordinate or a seat unless the action hands it over with its type.
- No action can fire itself, or another scripted handler, through the movement it began.
- The handler that holds the placement sees every movement as before, so the bot never fights a handler over where the avatar is.

**Non-Goals:**

- Hiding events from handlers written in Rust, or giving the events a `by`. The keeper needs them as they are, and `add-session-events` decided that they carry none.
- Stopping loops that someone else closes: an object that greets every arrival and a handler that teleports on every greeting. The rate limit and the operator's filters are for those.
- A coordinate as a value. There is no `float`, and a place worked out from an event needs `Location`.

## Decisions

### The commands of an action

`Command::Tp { place: Vec<String>, region: Vec<Word> }`, `Command::Sit(Seat)` with `Seat::Object(Word)` or `Seat::Ground`, `Command::Stand` and `Command::Home`. `read_step` reads the written coordinates with the reader of the `tp` command, so that `tp north 128` is refused when the action is set with the command's own error; the first `$` value ends the coordinates. `check` asks for a `string` for each value of the region and an `Object` for a seat that is a value.

`step` builds the requests the operator's commands build. For `tp` with a region and no written Z it puts in the height the avatar has, from `View::state`, as the command itself would; that keeps a region whose name reads like a number from being taken for Z, and without a state the command is given as written and answers that the avatar is not connected. A seat that is a value goes as its UUID. The standing is `Standing::Held`.

Alternative considered: a typed `Request::Tp`. Every interface builds the request from words today, and the reading of Z is the only place where a value could be read again.

### A handler's command that a handler answers

`Bot::handler_job` offers the job's request to the handlers first, with `Origin::Handler(standing)`, as `carry_out` offers the operator's; an answer goes to the job's reply, and without one the bot carries the command out itself as today. The handlers are out of the bot while a job is carried out, so the handler that gave the command can be offered it too, and declines.

`Keeper::command` treats an origin that is a handler's as one that is not exempt. The scripted handlers build `home` and no other command a handler answers; `persist`, `perms` and `handler` stay refused in an action by `read_step`.

### The placement mode

Nothing is added: a `tp`, `sit` or `stand` of a scripted handler fires `moved` with `by` as `handler` and the handler's name, and the keeper goes to manual mode for it. `home` puts it back in holding mode by what it is. The delta of `event-handlers` only makes the requirement say what happens.

### The specs that say otherwise

Read against the deltas when the change was built:

- `bot-events`, "The avatar's own events fire whatever caused them", reads true as it stands. The bot still fires every `teleport`, `region` and `sit` event of an action's movement; the scripted handlers hold them back themselves, and a handler written in Rust is handed them. Its scenario "A handler's command" passes as `bot_tests::movement::an_arrival_a_handler_caused_is_heard_by_handlers_written_in_rust`.
- `avatar-commands`, "Commands that suspend automatic placement", is not contradicted but is incomplete. Its list of commands that put the bot in manual mode does not say whose they are, so a handler's `tp`, `sit`, `stand` and `accept tp` are among them, and `home` ends manual mode whoever gives it. But the sentence "Besides those commands, given by the operator or carried out for RLV, and the teleport offers it accepts by itself, the bot enters manual mode by itself only once" names the operator and RLV as the only givers. That was already so for `accept $ev` before this change. The change leaves `avatar-commands` as it is: `event-handlers`, "Whose commands an action's are", says what a handler's command does to the mode. A later change that touches `avatar-commands` can name a handler among the givers.

### Events that are held back

The scripted handlers hold them back themselves, where they are handed an event, before any of their handlers is looked at:

- **The window.** While a flight of a `tp`, of a `sit` on an object or of an `accept` whose request is a teleport offer waits for its answer, an event of the families `teleport`, `region` and `sit` is dropped. The event that tells of the command's outcome fires in the same pass of the main loop as the command is answered, and it has to be inside the window whichever of the two the handlers see first; task 2.4 verifies that with an arrival and with a failed teleport.
- **The seat.** When a `tp`, a `sit` on an object, a `stand` or such an `accept` starts and `View::state` says that the avatar sits on an object, the handlers note that a `sit:stood` is owed. The next `sit:stood` is dropped and the note cleared. The note is also cleared when the command is refused or fails, when a `sit:seated` event arrives outside a window, and when the session is lost.

A dropped event is not counted, not queued and not written to the operator log.

Alternatives considered:

- *Hold them back in the bot.* The bot would have to know which handlers are scripted, and handlers written in Rust must keep getting the events.
- *Refuse movement in handlers for `teleport`, `region` and `sit` events.* "On arrival, sit" could not be written.
- *Fire them with `by` and leave it to filters.* A handler without the test moves the avatar in circles, more slowly than the rate limit notices.

## Risks / Trade-offs

- [Anyone who can cause a handler's event can move the avatar] → The README's examples test who sent the message against a list of avatars, and say that a handler's movement is held to RLV but to nothing else.
- [After a handler moved the avatar the bot is in manual mode and stays there] → That is what keeps it from taking the avatar straight back. The README pairs every example that moves with one that gives `home`, and `status` shows the mode.
- [A scripted handler that reports every arrival is silent for arrivals an action caused] → The action runs on after the arrival and can report it itself. This is the breaking part of the change, and the README's "Upgrading" says it.
- [The note that a `sit:stood` is owed can outlive its teleport when the simulator never reports the avatar as standing, and then hides one later stand-up] → It is cleared by the next `sit:seated` and with the session, so at most one event is lost, and only after such a miss. `docs/test-rig.md` records what the rig's simulator reports.
- [A handler for `alert` that sits the avatar on a seat the simulator refuses is fired again by the refusal's alert] → That loop is as fast as the simulator answers, so the rate limit ends it; the README says to test the alert's text.
- [A `tp` keeps its handler busy for up to 60 seconds, and its further firings wait] → As for any command that takes time. The rate limit counts a firing when its action starts.
- [Every command a handler answers can now be given by a handler written in Rust] → Only `home` is reachable from an action. A handler written in Rust is the program's own code.

## Migration Plan

A startup script with a handler for `region`, `teleport` or `sit` events that was to hear what a scripted handler's `accept $ev` of a teleport offer brings about no longer hears it: the commands that reported it move into the accepting action, after the `accept`. Nothing else changes for a script that works today.
