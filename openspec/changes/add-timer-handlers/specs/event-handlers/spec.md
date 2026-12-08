## MODIFIED Requirements

### Requirement: Setting the pace
`handler NAME rate pace DURATION` SHALL set the pace of a handler for `state` or for `timer` to DURATION. For `state` it SHALL be `0` or longer; with `0` the handler SHALL be handed every `state` event that fires while it is free. For `timer` it SHALL be as "The pace of a handler for timer" says. The answer SHALL give the pace. For a handler that is for another event the command SHALL be answered with an error that names the handler's event and says that only a handler for `state` or `timer` has a pace, and SHALL change nothing.

#### Scenario: Set
- **WHEN** `rslbot ctl handler fall rate pace 5s` is run for `fall`, which is for `state`
- **THEN** the command exits with status 0 with a text that gives the pace as `5s`, and `fall` is handed at most one `state` event in five seconds

#### Scenario: Every event
- **WHEN** `fall` has the pace `0`, no test and the action `im "Rig Owner" moved`, and the bot fires three `state` events, each after the firing for the one before has ended
- **THEN** `fall` acts on all three

#### Scenario: Not for state
- **WHEN** `rslbot ctl handler greet rate pace 5s` is run for `greet`, which is for `im:avatar`
- **THEN** the command exits with status 1 with a text that names `im:avatar`, `state` and `timer`, and nothing is changed

#### Scenario: Not a duration
- **WHEN** `rslbot ctl handler fall rate pace soon` is run
- **THEN** the command exits with status 1 with a text that names `soon`, and the pace is unchanged

#### Scenario: No argument
- **WHEN** `rslbot ctl handler fall rate pace` is run
- **THEN** the command exits with status 1 with a text that says what `rate pace` takes

#### Scenario: For a timer
- **WHEN** `rslbot ctl handler hourly rate pace 1h` is run for `hourly`, which is for `timer`
- **THEN** the command exits with status 0 with a text that gives the pace as `1h`

### Requirement: Enabling a handler
`handler NAME enable` SHALL be answered with an error, and leave the handler disabled, unless: the handler has an action; every parameter has a value; a handler for `timer` has a pace; every field its tests, pause key and action name exists on its event; every test and every command of the action fits its types; every list its tests name exists and has a type other than `any`; and, for every enabled handler of its family, the values of each `pause start` fit the pause key of the handler it names. `enable` on an enabled handler SHALL succeed and say that nothing changed.

#### Scenario: Parameter without a value
- **WHEN** `greet` has the parameter `message` with no value and `handler greet enable` is run
- **THEN** the command is answered with an error naming `message` and `param set`

#### Scenario: No action
- **WHEN** `greet` has an event and no action and `handler greet enable` is run
- **THEN** the command is answered with an error naming `action`

#### Scenario: Family checked
- **WHEN** `greet` has the pause key `$ev.sender` and `$ev.text`, `greet:pause` has the action `handler greet pause start $ev.to`, and `handler greet enable` is run
- **THEN** the command is answered with an error naming `greet:pause` and the two values of the key

#### Scenario: No such list
- **WHEN** `tp` for `request:tp` has the test `$ev.sender in trusted`, there is no list `trusted`, and `handler tp enable` is run
- **THEN** the command is answered with an error naming `trusted` and `list trusted type`

#### Scenario: A list without a type
- **WHEN** the list `trusted` was made by `list trusted add "Jane Doe"` alone, `tp` has the test `$ev.sender in trusted`, and `handler tp enable` is run
- **THEN** the command is answered with an error saying that `trusted` needs a type

#### Scenario: A timer without a pace
- **WHEN** `hourly` for `timer` has the action `say Still here.` and no pace, and `handler hourly enable` is run
- **THEN** the command is answered with an error naming `handler hourly rate pace`, and after `handler hourly rate pace 1h` it succeeds

### Requirement: Showing handlers
`handler list` SHALL answer with one line for each handler, in the order they were made: its name, its event, and whether it is enabled, disabled, or disabled by its rate limit. `handler NAME show` SHALL answer with all of the handler: its state, event, parameters with their types and values, numbered tests and expressions, pause period, pause key and how many pauses are running, rate limit, the pace where the handler is for `state` or `timer`, given as `none` for a timer that has none, and action. Neither SHALL change anything.

#### Scenario: List
- **WHEN** the handlers `greet` and `greet:pause` exist and `rslbot ctl handler list` is run
- **THEN** the answer has two lines, `greet` first

#### Scenario: No handlers
- **WHEN** no handler exists and `rslbot ctl handler list` is run
- **THEN** the command exits with status 0 and says that there are none

#### Scenario: Disabled by the rate limit
- **WHEN** `greet` was disabled by its rate limit and `handler greet show` is run
- **THEN** the answer says so and gives the limit

#### Scenario: An expression as it is shown
- **WHEN** `handler scripts filter expression ( $ev.sender in balls || $ev.sender.person in trusted ) && $ev.text != ""` was run
- **THEN** `handler scripts show` gives the entry as `( $ev.sender in balls or $ev.sender.person in trusted ) and $ev.text != ""`

#### Scenario: The pace of a handler for state
- **WHEN** `fall` is for `state`, `greet` is for `im`, and `handler fall show` and `handler greet show` are run
- **THEN** the first answer gives the pace as `1s`, and the second names no pace

#### Scenario: The pace of a handler for timer
- **WHEN** `hourly` is made for `timer`, `handler hourly show` is run, and again after `handler hourly rate pace 1h`
- **THEN** the first answer gives the pace as `none` and the second as `1h`

## ADDED Requirements

### Requirement: Handlers for a timer
A handler for `timer` that acts SHALL be handed a `timer` event when its pace has passed since it began to act, and one each time its pace has passed after that. Nothing else SHALL hand it an event. The event SHALL carry `type` and `time` only (see `bot-events`, "Timer event"); the handler's filter, pause key and action SHALL read `$me`, the parameters and the lists as those of any handler do, as they are when the event is handed over.

#### Scenario: Every hour
- **WHEN** `hourly` for `timer` has the pace `1h` and the action `say Still here.`, and is enabled at noon
- **THEN** the avatar says `Still here.` at one, at two and at three o'clock

#### Scenario: Not at once
- **WHEN** `hourly` is enabled at noon with the pace `1h`
- **THEN** it is handed no event before one o'clock

#### Scenario: Two timers
- **WHEN** `quick` has the pace `10s` and `slow` the pace `1m`, and both are enabled in the same moment
- **THEN** within the minute after it `quick` is handed six events and `slow` one

#### Scenario: Only where the avatar is
- **WHEN** `home` for `timer` has the pace `1m`, the test `$me.state.region == Home` and the action `say Here.`, and the avatar is teleported from `Home` to `Target` and back
- **THEN** `home` acts on the events that come while the avatar is in `Home`, and on none while it is in `Target` or a teleport is under way

#### Scenario: A pause on a timer
- **WHEN** `daily` for `timer` has the pace `1m`, the pause `1d`, the test `$me.state.region == Club` and the action `say Hello, Club.`, and the avatar stays in `Club` for an hour
- **THEN** `daily` acts on the first event that comes there and on none after it within the day

#### Scenario: Nothing but the time
- **WHEN** `tick` for `timer` has the action `im $ev.sender hello` and `handler tick enable` is run
- **THEN** the command is answered with an error naming `sender` and `timer`

#### Scenario: Quicker than its rate limit
- **WHEN** `tick` for `timer` has the pace `1s`, the rate limit 50 in `1m` and the action `say tick`
- **THEN** `tick` acts 50 times, is disabled by its rate limit on the event after them, and the operator log names `tick` and its limit

### Requirement: The pace of a handler for timer
A handler made for `timer` SHALL have no pace. `handler NAME rate pace DURATION` SHALL give it one, `1s` or longer; `0` SHALL be answered with an error saying that the pace of a handler for `timer` is longer than `0`, and SHALL change nothing. A pace set while the handler acts SHALL apply at once: its next event SHALL come when the new pace has passed since the one it was last handed, or since it began to act, and at once where that has passed already.

#### Scenario: Zero
- **WHEN** `rslbot ctl handler hourly rate pace 0` is run for `hourly`, which is for `timer` and has the pace `1h`
- **THEN** the command exits with status 1 with a text that names `timer` and `0`, and the pace is still `1h`

#### Scenario: A longer pace
- **WHEN** `tick` has the pace `1m`, was handed an event at 12:01:00, and `handler tick rate pace 10m` is run at 12:01:30
- **THEN** `tick` is handed its next event at 12:11:00

#### Scenario: A shorter pace
- **WHEN** `hourly` has the pace `1h`, was enabled at 12:00, and `handler hourly rate pace 10m` is run at 12:30
- **THEN** `hourly` is handed an event at once, and the next at 12:40

#### Scenario: Not a duration
- **WHEN** `rslbot ctl handler hourly rate pace often` is run
- **THEN** the command exits with status 1 with a text that names `often`, and the pace is unchanged

### Requirement: The pace when the event changes
`handler NAME event EVENT` that sets the event of a handler to `timer`, or from `timer` to another event, SHALL give the handler the pace a new handler for EVENT has: none for `timer`, and `1s` for `state`. Setting the event anew to the one the handler is for SHALL keep its pace.

#### Scenario: From state to timer
- **WHEN** the disabled handler `fall` is for `state` with the pace `5s`, and `handler fall event timer` is run
- **THEN** `fall` has no pace, and `handler fall enable` is answered with an error naming `rate pace`

#### Scenario: From timer to state
- **WHEN** the disabled handler `hourly` is for `timer` with the pace `1h`, and `handler hourly event state` is run
- **THEN** `handler hourly show` gives the pace as `1s`

#### Scenario: The same event
- **WHEN** the disabled handler `hourly` is for `timer` with the pace `1h`, and `handler hourly event timer` is run
- **THEN** its pace is still `1h`

### Requirement: When a timer counts
The pace of a handler for `timer` SHALL be counted from when the handler began to act: when it and the handler it depends on were both enabled. The count SHALL go on before the first login, over a lost session and over a login. A handler that stops acting, because it or the handler it depends on is disabled, by `disable` or by a rate limit, SHALL forget the count and any event that waits, and SHALL start the count anew when it acts again. Nothing of it SHALL be kept when the bot stops.

#### Scenario: Before the login
- **WHEN** the startup script enables `tick` with the pace `1m` and the test `$me.online == false`, and the bot has not logged in a minute later
- **THEN** `tick` is handed an event and its test holds

#### Scenario: Online only
- **WHEN** `hourly` has the pace `1m`, the test `$me.online == true` and the action `say Still here.`, and the session is lost for ten minutes
- **THEN** `hourly` is handed its events in that time and acts on none of them, and acts on the first one after the login

#### Scenario: Without a session
- **WHEN** `hourly` has the pace `1m`, no test and the action `say Still here.`, and an event comes while there is no session
- **THEN** the `say` is refused as the control socket refuses it between logins, the action has failed, and the next event comes a minute after that one

#### Scenario: Disabled and enabled
- **WHEN** `hourly` has the pace `1h` and is enabled at 12:00, disabled at 12:50 and enabled again at 12:55
- **THEN** it is handed its first event at 13:55

#### Scenario: The handler it depends on
- **WHEN** `greet:tick` for `timer` has the pace `1h`, and `handler greet disable` is run and, ten minutes later, `handler greet enable`
- **THEN** `greet:tick` is handed no event while `greet` is disabled, and its next an hour after `greet` was enabled

#### Scenario: After its rate limit
- **WHEN** `tick` was disabled by its rate limit and `handler tick enable` is run
- **THEN** `tick` is handed its next event when its pace has passed since that `enable`

#### Scenario: A restart
- **WHEN** `hourly` has the pace `1h` and was handed an event at 12:00, the bot is stopped at 12:50, and the startup script enables `hourly` at 12:52
- **THEN** `hourly` is handed its first event at 13:52

### Requirement: One timer event at a time
A handler for `timer` SHALL be handed no `timer` event while one it was handed waits for its filter, waits its turn as a firing or is being carried out, a `sleep` of its action included. Free again with its pace passed, it SHALL be handed one event, not one for each pace that passed. A command of its action that went on by itself (see "Spawn in an action") SHALL NOT keep it from being handed an event.

#### Scenario: A slow action
- **WHEN** `slow` for `timer` has the pace `1m` and the action `sleep 150s` and `say done`, and is handed an event at 12:01:00
- **THEN** no firing of `slow` waits at 12:02 or at 12:03, the avatar says `done` at 12:03:30, and `slow` is handed one event then and not two

#### Scenario: A filter that waits
- **WHEN** the filter of a handler for `timer` reads a value the bot has to look up, and the lookup takes longer than the handler's pace
- **THEN** the handler is handed no further event until the test is decided

#### Scenario: A spawned command
- **WHEN** `club` for `timer` has the pace `1m` and the one command `spawn tp 128 128 25 Club`, and the teleport is still under way a minute after the event
- **THEN** `club` is handed its next event then

#### Scenario: Other handlers go on
- **WHEN** a firing of `slow` sleeps and the pace of `quick`, another handler for `timer`, has passed
- **THEN** `quick` is handed its event without waiting for `slow`

### Requirement: The moments of a timer
The events of a handler for `timer` SHALL stay a pace apart, counted from the first: an event handed over late, by less than the pace, SHALL NOT move the ones after it. An event that comes a whole pace late or more, behind a slow action or because the bot did not run, SHALL be handed over once, and the count SHALL go on from that moment.

#### Scenario: A late pass
- **WHEN** `tick` has the pace `1m`, was enabled at 12:00:00, and the bot gets to it at 12:01:02
- **THEN** `tick` is handed an event then, and its next at 12:02:00

#### Scenario: The bot did not run
- **WHEN** `hourly` has the pace `1h` and was handed an event at 12:00, and the machine sleeps from 12:30 to 17:10
- **THEN** `hourly` is handed one event at 17:10 and its next at 18:10

#### Scenario: Behind a slow action
- **WHEN** `slow` has the pace `1m` and is handed an event at 12:03:30, two and a half minutes after the one before it
- **THEN** its next event is due at 12:04:30
