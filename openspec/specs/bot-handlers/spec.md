# bot-handlers Specification

## Purpose

Defines what the bot offers a handler: a part of the program, written in Rust, that is handed the events it asks for and acts on them by giving the bot commands. It says which events a handler is handed and in what order, how its commands are carried out, and how a handler comes to answer control commands of its own.

## Requirements

### Requirement: The handlers of a bot
A bot SHALL be made with a list of handlers and SHALL keep them, in the order of that list, for as long as it runs. No handler SHALL be added or removed while it runs. `rslbot` SHALL make its bot with the handlers that carry out `event-handlers`, `im-autoreply` and the auto-accept rules of `permission-requests`, which are one handler of this capability, and with the handler that holds the placement as `placement-persist` and `presence-reconciler` say.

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

#### Scenario: The rules are a handler's
- **WHEN** `rslbot` is started and `rslbot ctl perms autoaccept tp "Jane Doe"` is run
- **THEN** the handlers of `event-handlers` answer it, with the answer `permission-requests` gives

#### Scenario: A request the rules accept
- **WHEN** the rule for `anim` is `all` and a dance ball's script asks for permission to trigger animations
- **THEN** the handlers of `event-handlers` are handed the `request:script` event, and for their handler `accept-script` give the bot the `accept` command that names the request by its number

#### Scenario: A bot without the rules
- **WHEN** a bot is made with an empty list of handlers, its config's `perms` table makes the rule for `tp` `all`, and Jane Doe offers the avatar a teleport
- **THEN** the offer waits, `perms waiting` lists it and `accept tp` accepts it, and `perms autoaccept` and `perms status` are answered with an error naming `perms`

#### Scenario: RLV without the rules
- **WHEN** a bot is made with an empty list of handlers, a collar holds `acceptpermission`, and the collar's script asks for permission to take controls
- **THEN** the bot grants it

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
A handler SHALL be handed an event as typed values: which event it is, when the bot learned of it, and each of its fields with the type `bot-events` gives it. An optional field SHALL be told apart from one that has a value. A lazy field (see `bot-events`, "Lazy values") SHALL be handed over as what it is ready with as the event fires, or as having no value.

#### Scenario: Fields of an instant message
- **WHEN** Jane Doe sends the avatar `hi` and a handler that wants `im` is handed the event
- **THEN** the handler reads that the event is `im:avatar`, that its sender is the avatar Jane Doe, and that its text is `hi`

#### Scenario: An absent field
- **WHEN** a handler is handed the `state` event of a login
- **THEN** it reads that `old` has no value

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
A handler SHALL be able to answer control commands of its own. The bot SHALL offer such a command to the handlers in their order, SHALL take the first answer one of them gives as the command's answer, and SHALL tell the handler whose command it is: the operator's, the one command `rlv mode override` exempts, one a module gave by itself, or one a handler gave. A command that a handler gives SHALL be offered to the handlers in the same way before the bot carries it out itself, and one that a handler answers SHALL be answered to the handler that gave it; it SHALL NOT be the exempt command and SHALL NOT use the override up. A command no handler answers SHALL be answered with an error naming the command.

#### Scenario: A command of the scripted handlers
- **WHEN** `rslbot ctl autoreply message "back soon"` is run
- **THEN** the handlers of `event-handlers` answer it, and the answer is the one `im-autoreply` gives

#### Scenario: Through a module
- **WHEN** an owner sends `handler list` to the XMPP gateway's control address
- **THEN** the same handlers answer it as answer `rslbot ctl handler list`

#### Scenario: The exempt command
- **WHEN** `rlv mode override` is in force and `rslbot ctl home` is run
- **THEN** the handler that answers `home` is told that this is the exempt command, and the override is used up

#### Scenario: A handler's home
- **WHEN** a handler gives the command `home` while the bot is in manual mode
- **THEN** the handler that holds the placement answers it, is told that the command is a handler's, and the handler that gave it gets the answer `placement-persist` gives

#### Scenario: A handler's command during an override
- **WHEN** `rlv mode override` is in force and a handler gives the command `home`
- **THEN** the command is carried out as one that restrictions hold, and the override is still in force for the operator's next command

#### Scenario: A handler's command nobody answers
- **WHEN** a bot is made with one handler that answers no commands, and that handler gives the command `home`
- **THEN** the handler gets an error naming `home`

### Requirement: What a handler writes to the operator log
The bot SHALL write to the operator log every line a handler gives it for that log, in the order the handler gave them, after the handler was handed an event or was asked for its next command.

#### Scenario: An action of a scripted handler
- **WHEN** the handler `greet` of `event-handlers` acts on Jane Doe's instant message
- **THEN** the operator log has the line that names `greet` and `im:avatar` (see `event-handlers`, "Handlers appear in the operator log")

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
When a handler is handed an event, asked for its next step or given a command, it SHALL be able to ask the bot: the avatar's state (see `bot-events`, "Avatar state"); the bot's own avatar, which it has from the first login on (see `event-handlers`, "The bot's own avatar"); the region an object is known to be in; whether forced RLV movements are followed (see `rlv-commands`, "RLV persist setting"); what RLV says of a teleport, a sit, a ground sit or a stand it means to give; whether an avatar is a friend of the avatar, whether a group is one the avatar is in and whether an avatar is in the region with the avatar, each answered with yes, no, or that the bot does not know (see `value-lists`, "A list the bot does not know" and "When the avatars nearby are known"); how many friends the avatar has, how many groups it is in and how many other avatars are in the region with it, each answered with the number, or that the bot does not know while it does not know that list; the friends, the groups and the other avatars in the region themselves, each as `value-lists`, "The elements of a kept list" and "The order of a kept list", give them, or that the bot does not know that list; what has come of a lookup it had the bot make (see "Looking a value up"); whether the request of a number still waits; and whether the dialog of a number still waits.

#### Scenario: State without an event
- **WHEN** a handler is given the command `persist cur cur` while the avatar sits on a prim
- **THEN** it reads the avatar's region, position and seat from the bot

#### Scenario: No state
- **WHEN** a handler asks for the avatar's state while there is no session
- **THEN** it is told that the avatar has none

#### Scenario: A friend
- **WHEN** Jane Doe is a friend of the avatar and a handler that is handed her teleport offer asks whether she is one
- **THEN** it is told yes, and no for John Roe, who is no friend

#### Scenario: Groups not known
- **WHEN** a handler asks whether a group is one of the avatar's after a login and before the grid has listed the groups
- **THEN** it is told that the bot does not know

#### Scenario: A request that was answered
- **WHEN** request 7 was accepted and a handler then asks whether request 7 waits
- **THEN** it is told that it does not

#### Scenario: Its own avatar
- **WHEN** a handler asks for the bot's own avatar after a login, and again after that session was lost
- **THEN** it is told the avatar's UUID and name both times

#### Scenario: No avatar before the first login
- **WHEN** a handler asks for the bot's own avatar before any login has succeeded
- **THEN** it is told that the bot does not know it yet

#### Scenario: A dialog that was answered
- **WHEN** dialog 6 was answered and a handler then asks whether dialog 6 waits
- **THEN** it is told that it does not, and that dialog 7, which a script has just sent, does

#### Scenario: Someone in the region
- **WHEN** Jane Doe is in the region with the avatar, the simulator has listed the region's avatars, and a handler that is handed her message asks whether she is in the region
- **THEN** it is told yes, and no for John Roe, who is in another region

#### Scenario: The region not listed yet
- **WHEN** a handler asks whether an avatar is in the region after an arrival and before the simulator has listed the region's avatars
- **THEN** it is told that the bot does not know

#### Scenario: Hidden by RLV
- **WHEN** a collar holds `shownearby` and a handler asks whether Jane Doe, who is in the region, is in it
- **THEN** it is told that the bot does not know

#### Scenario: Alone in the region
- **WHEN** the simulator has listed the region's avatars, the list names none but the bot's own, and a handler asks how many other avatars are in the region
- **THEN** it is told none, and one once Jane Doe has arrived and the simulator has listed her

#### Scenario: How many friends
- **WHEN** the avatar has the friends Jane Doe and John Roe and a handler asks how many friends it has
- **THEN** it is told two

#### Scenario: How many, not known
- **WHEN** a handler asks how many groups the avatar is in after a login and before the grid has listed the groups, how many friends it has while there is no session, or how many avatars are in the region while a collar holds `shownearby`
- **THEN** it is told that the bot does not know

#### Scenario: The friends themselves
- **WHEN** the avatar has the friends Jane Doe, whose names the bot has, and Sam Poe, whose names it has not, and a handler asks for the friends
- **THEN** it is given the two in the order of their UUIDs, Jane Doe with her names and Sam Poe with his UUID alone

#### Scenario: The groups themselves
- **WHEN** the avatar is in `Builders` and the grid has listed the avatar's groups, and a handler asks for the groups
- **THEN** it is given `Builders` with its UUID and its name

#### Scenario: The lists themselves, not known
- **WHEN** a handler asks for the groups after a login and before the grid has listed them, for the friends while there is no session, or for the avatars in the region while a collar holds `shownearby`
- **THEN** it is told that the bot does not know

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

### Requirement: Looking a value up
A handler SHALL be able to have the bot look up the names of an avatar, the name of a group, the name of an experience and the owner of an object, as `bot-events`, "Lookups behind a lazy value", says, and the lists of the avatar's friends, of its groups and of the avatars nearby, as `value-lists`, "The lookup behind a list the bot keeps" and "The lookup of the avatars nearby", say, the names of every friend and of every avatar nearby, as `value-lists`, "The names of a kept list", says, and an avatar by a name, as `bot-events`, "The lookup of an avatar", says; by a UUID it has the bot look up the avatar's names. It SHALL be able to have the bot look up a group by a name too, as `bot-events`, "The lookup of a group", says; by a UUID it has the bot look up the group's name. It SHALL be able to have the bot look up the objects nearby, as far as the object scan reaches or within a distance, and an object by its UUID, as `value-lists`, "The lookup of the objects nearby" and "The objects within a distance", and `bot-events`, "The lookup of an object", say. It SHALL be able to have the bot look an object nearby up by a name and by a UUID, as far as the object scan reaches or within a distance, as `bot-events`, "The lookup of an object nearby", says, and SHALL be given the object as the bot has it when it asks for it. Asked what has come of a lookup, the bot SHALL say the value, or of a list and of the names of a list that the bot has them, that there is none, or that it is still asking. The bot SHALL ask the grid once for a value that several handlers have it look up, and SHALL ask the handlers for their next step when a lookup has been answered or has failed.

#### Scenario: A name looked up for a handler
- **WHEN** a handler has the bot look up the names of an avatar it knows by UUID, and the grid answers
- **THEN** the handler is asked for its next step, and is told the legacy name and the display name

#### Scenario: Still asking
- **WHEN** a handler asks what has come of a lookup the grid has not answered yet
- **THEN** it is told that the bot is still asking

#### Scenario: Failed
- **WHEN** the grid has not answered a lookup within 5 seconds
- **THEN** the handler is asked for its next step, and is told that there is no value

#### Scenario: Known already
- **WHEN** a handler has the bot look up the names of an avatar whose names the bot has
- **THEN** it is told the names without the grid being asked

#### Scenario: The groups looked up for a handler
- **WHEN** a handler has the bot look the avatar's groups up after a login and before the grid has listed them, and the list comes
- **THEN** the handler is asked for its next step, is told that the bot has the list, and is told yes or no when it then asks whether a group is one of the avatar's

#### Scenario: Friends without a session
- **WHEN** a handler has the bot look the avatar's friends up while there is no session
- **THEN** it is told that there is no value, without a wait

#### Scenario: The avatars nearby looked up for a handler
- **WHEN** a handler has the bot look the avatars nearby up after an arrival and before the simulator has listed the region's avatars, and the list comes
- **THEN** the handler is asked for its next step, is told that the bot has the list, and is told yes or no when it then asks whether an avatar is in the region

#### Scenario: The avatars nearby under a restriction
- **WHEN** a collar holds `shownearby` and a handler has the bot look the avatars nearby up
- **THEN** it is told that there is no value, without a wait

#### Scenario: The names of the avatars nearby looked up for a handler
- **WHEN** a handler has the bot look up the names of the avatars nearby while the bot lacks Jane Doe's, and the grid answers
- **THEN** the handler is asked for its next step, is told that the bot has the names, and is given Jane Doe with her names when it then asks for the avatars in the region

#### Scenario: Names that do not come
- **WHEN** the grid has not answered for a name of a friend within 5 seconds
- **THEN** the handler is asked for its next step, and is told that there is no value

#### Scenario: An avatar looked up by name for a handler
- **WHEN** a handler has the bot look up the avatar named `jane doe`, the bot has never heard of her, and the grid's search answers
- **THEN** the handler is asked for its next step, and is told Jane Doe with her UUID and her name

#### Scenario: Nobody of that name
- **WHEN** a handler has the bot look up the avatar named `nobody here` and the grid's search finds none of that name
- **THEN** the handler is asked for its next step, and is told that there is no value

#### Scenario: A group looked up by name for a handler
- **WHEN** a handler has the bot look up the group named `builders`, the bot has never heard of it, and the grid's search answers with `Builders`
- **THEN** the handler is asked for its next step, and is told `Builders` with its UUID and its name

#### Scenario: No group of that name
- **WHEN** a handler has the bot look up the group named `no such club` and the grid's search finds none
- **THEN** the handler is asked for its next step, and is told that there is no value

#### Scenario: The objects nearby looked up for a handler
- **WHEN** a handler has the bot look the objects nearby up in a region where nothing has started the object scan, and the simulator describes and names a bench
- **THEN** the handler is asked for its next step once the surroundings have settled, is told that the bot has the list, and is given the bench with its name, its placement and its distance when it then asks for the objects nearby

#### Scenario: An object looked up by its UUID for a handler
- **WHEN** a handler has the bot look up an object by its UUID and the simulator has described it 5 metres from the avatar
- **THEN** it is told the placement `in_world` and the distance without a wait

#### Scenario: An object that is not around
- **WHEN** a handler has the bot look up an object by a UUID the simulator describes no object of, and the surroundings settle
- **THEN** the handler is asked for its next step, and is told that there is no value

#### Scenario: An object nearby looked up by its name for a handler
- **WHEN** a handler has the bot look up the object named `radio box` in a region where nothing has started the object scan, and the simulator describes and names `Radio box` 4 metres away
- **THEN** the handler is asked for its next step when the box is named, is told that the bot has the object, and is given the box with its UUID, its name, its placement and its distance when it then asks for the object of that name

#### Scenario: An object nearby looked up by its UUID for a handler
- **WHEN** a handler has the bot look up a child prim by its UUID and the simulator has described it and given its properties
- **THEN** it is told without a wait that the bot has the object, and is given it with the child prim's name

#### Scenario: No object of the name
- **WHEN** a handler has the bot look up the object named `No such thing` and the list is complete without one
- **THEN** the handler is asked for its next step, and is told that there is no value
