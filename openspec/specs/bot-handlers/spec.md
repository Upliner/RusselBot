# bot-handlers Specification

## Purpose

Defines what the bot offers a handler: a part of the program, written in Rust, that is handed the events it asks for and acts on them by giving the bot commands. It says which events a handler is handed and in what order, how its commands are carried out, and how a handler comes to answer control commands of its own.

## Requirements

### Requirement: The handlers of a bot
A bot SHALL be made with a list of handlers and SHALL keep them, in the order of that list, for as long as it runs. No handler SHALL be added or removed while it runs. `rslbot` SHALL make its bot with the handlers that carry out `event-handlers` and `im-autoreply`.

#### Scenario: The program's handlers
- **WHEN** `rslbot` is started and `rslbot ctl handler list` is run
- **THEN** the command is answered by the handlers of `event-handlers`

#### Scenario: A bot without handlers
- **WHEN** a bot is made with an empty list of handlers and is given the command `handler list`
- **THEN** the command is answered with an error naming `handler`

### Requirement: The events a handler is handed
A handler SHALL say, for the full name of an event (see `bot-events`, "Event names"), whether it wants that event. When an event fires, the bot SHALL hand it to every handler that wants it, in the handlers' order, and to no other handler. What a handler wants MAY change while the bot runs.

#### Scenario: Two handlers for one event
- **WHEN** two handlers want `state` and the avatar enters a region
- **THEN** both are handed the `state` event, the first of the list before the second

#### Scenario: An event a handler does not want
- **WHEN** a handler wants `im:avatar` only and an `im` command sends an instant message
- **THEN** the handler is not handed the `sent:im` event

#### Scenario: Wanted from now on
- **WHEN** `rslbot ctl handler greet event im:avatar` and `rslbot ctl handler greet enable` are run after an action was set, and Jane Doe then sends the avatar an instant message
- **THEN** the handlers of `event-handlers` are handed the `im:avatar` event

### Requirement: The event as a handler gets it
A handler SHALL be handed an event as typed values: which event it is, when the bot learned of it, and each of its fields with the type `bot-events` gives it. An optional field SHALL be told apart from one that has a value.

#### Scenario: Fields of an instant message
- **WHEN** Jane Doe sends the avatar `hi` and a handler that wants `im` is handed the event
- **THEN** the handler reads that the event is `im:avatar`, that its sender is the avatar Jane Doe, and that its text is `hi`

#### Scenario: An absent field
- **WHEN** a handler is handed the `state` event of a login
- **THEN** it reads that `old` has no value

### Requirement: Commands of a handler
A handler SHALL act by giving the bot control commands, one at a time, whenever the bot asks it for the next. The bot SHALL carry each of them out as `event-handlers`, "Whose commands an action's are", says of a command of an action, and SHALL give the handler the answer the command got.

#### Scenario: A command and its answer
- **WHEN** a handler gives the command `im "Jane Doe" hello` and the message goes out
- **THEN** Jane Doe receives `hello` as an automatic response, and the handler gets the answer that the command succeeded

#### Scenario: A refused command
- **WHEN** a collar holds `sendim` and a handler gives the command `im "Jane Doe" hello`
- **THEN** Jane Doe receives nothing, and the handler gets the answer that the command was refused, with the reason

#### Scenario: The override is left alone
- **WHEN** `rlv mode override` is in force and a handler gives a command
- **THEN** the command is held to the restrictions, and the override is still in force for the operator's next command

### Requirement: Commands a handler answers
A handler SHALL be able to answer control commands of its own. The bot SHALL offer such a command to the handlers in their order, SHALL take the first answer one of them gives as the command's answer, and SHALL tell the handler whether the operator gave the command or a module by itself. A command no handler answers SHALL be answered with an error naming the command.

#### Scenario: A command of the scripted handlers
- **WHEN** `rslbot ctl autoreply message "back soon"` is run
- **THEN** the handlers of `event-handlers` answer it, and the answer is the one `im-autoreply` gives

#### Scenario: Through a module
- **WHEN** an owner sends `handler list` to the XMPP gateway's control address
- **THEN** the same handlers answer it as answer `rslbot ctl handler list`

### Requirement: What a handler writes to the operator log
The bot SHALL write to the operator log every line a handler gives it for that log, in the order the handler gave them, after the handler was handed an event or was asked for its next command.

#### Scenario: An action of a scripted handler
- **WHEN** the handler `greet` of `event-handlers` acts on Jane Doe's instant message
- **THEN** the operator log has the line that names `greet` and `im:avatar` (see `event-handlers`, "Handlers appear in the operator log")
