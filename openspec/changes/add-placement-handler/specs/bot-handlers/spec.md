# Spec Delta

## MODIFIED Requirements

### Requirement: The handlers of a bot
A bot SHALL be made with a list of handlers and SHALL keep them, in the order of that list, for as long as it runs. No handler SHALL be added or removed while it runs. `rslbot` SHALL make its bot with the handlers that carry out `event-handlers` and `im-autoreply`, and with the handler that holds the placement as `placement-persist` and `presence-reconciler` say.

#### Scenario: The program's handlers
- **WHEN** `rslbot` is started and `rslbot ctl handler list` is run
- **THEN** the command is answered by the handlers of `event-handlers`

#### Scenario: A bot without handlers
- **WHEN** a bot is made with an empty list of handlers and is given the command `handler list`
- **THEN** the command is answered with an error naming `handler`

#### Scenario: The placement is a handler
- **WHEN** `rslbot` is started and `rslbot ctl persist cur stand` is run while the avatar is in a region
- **THEN** the handler that holds the placement answers it, with the answer `placement-persist` gives

#### Scenario: A bot without the placement
- **WHEN** a bot is made with an empty list of handlers and its config names a region and a seat
- **THEN** it logs in asking for the configured place, neither teleports nor sits the avatar by itself, and answers `persist` with an error naming `persist`

### Requirement: Commands of a handler
A handler SHALL act by giving the bot control commands, one at a time, whenever the bot asks it for the next. The bot SHALL carry each of them out as `event-handlers`, "Whose commands an action's are", says of a command of an action, but for what "Commands that restrictions do not hold" excepts, and SHALL give the handler the answer the command got.

#### Scenario: A command and its answer
- **WHEN** a handler gives the command `im "Jane Doe" hello` and the message goes out
- **THEN** Jane Doe receives `hello` as an automatic response, and the handler gets the answer that the command succeeded

#### Scenario: A refused command
- **WHEN** a collar holds `sendim` and a handler gives the command `im "Jane Doe" hello`
- **THEN** Jane Doe receives nothing, and the handler gets the answer that the command was refused, with the reason

#### Scenario: The override is left alone
- **WHEN** `rlv mode override` is in force and a handler gives a command
- **THEN** the command is held to the restrictions, and the override is still in force for the operator's next command

#### Scenario: A command that takes time
- **WHEN** a handler gives the command `tp 128 128 25 Home`
- **THEN** it gets the command's answer when the teleport has ended, well or not

### Requirement: Commands a handler answers
A handler SHALL be able to answer control commands of its own. The bot SHALL offer such a command to the handlers in their order, SHALL take the first answer one of them gives as the command's answer, and SHALL tell the handler whose command it is: the operator's, the one command `rlv mode override` exempts, or one a module gave by itself. A command no handler answers SHALL be answered with an error naming the command.

#### Scenario: A command of the scripted handlers
- **WHEN** `rslbot ctl autoreply message "back soon"` is run
- **THEN** the handlers of `event-handlers` answer it, and the answer is the one `im-autoreply` gives

#### Scenario: Through a module
- **WHEN** an owner sends `handler list` to the XMPP gateway's control address
- **THEN** the same handlers answer it as answer `rslbot ctl handler list`

#### Scenario: The exempt command
- **WHEN** `rlv mode override` is in force and `rslbot ctl home` is run
- **THEN** the handler that answers `home` is told that this is the exempt command, and the override is used up

## ADDED Requirements

### Requirement: Commands that restrictions do not hold
A handler SHALL be able to give a command that no RLV restriction holds, or that all restrictions hold but those of one sender. The bot SHALL carry such a command out as the handler's all the same: it SHALL NOT use up `rlv mode override` and SHALL NOT be written to the operator log as the operator's. The handlers of `event-handlers` SHALL NOT give such a command.

#### Scenario: Exempt
- **WHEN** a collar holds `tploc` and a handler gives the command `tp 128 128 25 Home` as one no restriction holds
- **THEN** the avatar is teleported

#### Scenario: Held by default
- **WHEN** a collar holds `tploc` and a handler gives the same command without saying so
- **THEN** the command is refused naming `tploc`

#### Scenario: All but one sender's
- **WHEN** a bench holds `sittp`, a collar holds `sit`, and a handler gives `sit <bench>` as held by all restrictions but the bench's
- **THEN** the command is refused naming `sit` and the collar

#### Scenario: Scripted handlers
- **WHEN** a collar holds `sendim` and the handler `greet` of `event-handlers` acts with `im $ev.sender hello`
- **THEN** the message is held back, whatever the handler is set to

### Requirement: What a handler can ask the bot
When a handler is handed an event, asked for its next step or given a command, it SHALL be able to ask the bot: the avatar's state (see `bot-events`, "Avatar state"); the region an object is known to be in; whether forced RLV movements are followed (see `rlv-commands`, "RLV persist setting"); and what RLV says of a teleport, a sit, a ground sit or a stand it means to give.

#### Scenario: State without an event
- **WHEN** a handler is given the command `persist cur cur` while the avatar sits on a prim
- **THEN** it reads the avatar's region, position and seat from the bot

#### Scenario: No state
- **WHEN** a handler asks for the avatar's state while there is no session
- **THEN** it is told that the avatar has none

### Requirement: Asking about a step first
For a step a handler means to give, the bot SHALL answer as `presence-reconciler`, "Steps that RLV restrictions forbid are held back", decides for a step of the bot's own: that nothing holds it; that a restriction would, naming it and a holder, and the persist override setting lets it through; or that a restriction holds it back, and whether only because the bot does not know how far the object is.

#### Scenario: Held back
- **WHEN** a collar holds `tploc`, the persist override setting is empty, and a handler asks about a teleport to `Target`
- **THEN** it is told that the teleport is held back, with `tploc` and the collar

#### Scenario: Let through
- **WHEN** the same is asked while the persist override setting names `tp`
- **THEN** it is told that `tploc` would hold the teleport and the setting lets it through

#### Scenario: Not described
- **WHEN** a collar holds `sittp:20` and a handler asks about a sit on an object the simulator has only mentioned
- **THEN** it is told that the sit is held back for want of the object's distance

### Requirement: Looking for an object
A handler SHALL be able to have the bot look for an object the simulator has not described, with the object scan (see `rlv-restrictions`, "Objects the bot does not know").

#### Scenario: Seat not described yet
- **WHEN** a handler has the bot look for the seat it holds and the simulator then describes it
- **THEN** the handler's next question about the sit is answered with the seat's distance taken into account

### Requirement: Asking a handler again
The bot SHALL ask every handler for its next step whenever it has handed an event to any handler, whenever a command of a handler was answered, and in every pass of its main loop. A handler SHALL be able to name a moment, and the bot SHALL ask it again no later than then even when nothing else happens. The bot SHALL ask every handler once before its first login.

#### Scenario: A delay
- **WHEN** a handler says it is to be asked again in 10 seconds and no event comes
- **THEN** the bot asks it for its next step after 10 seconds

#### Scenario: Before the first login
- **WHEN** a handler raises an event the first time it is asked
- **THEN** the event has been handed on before the bot logs in

### Requirement: Events a handler raises
A handler SHALL be able to raise an event of `bot-events` in place of giving a command. The bot SHALL hand a raised event to every handler that wants it, the one that raised it included, in the handlers' order. The handlers of `event-handlers` SHALL NOT raise events.

#### Scenario: Raised and handed on
- **WHEN** the handler that holds the placement raises `placed` and the scripted handler `back` is for `placed`
- **THEN** `back` is handed the event and acts on it

#### Scenario: Order
- **WHEN** a handler raises two events one after the other
- **THEN** every handler that wants both is handed them in that order
