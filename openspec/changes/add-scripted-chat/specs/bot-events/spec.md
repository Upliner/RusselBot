# Spec Delta

## MODIFIED Requirements

### Requirement: Event names
An event's name SHALL be a path of words joined with `:`, from its family to its most specific type. The events of this capability are `im:avatar`, `im:object`, `im:system`, `chat:whisper`, `chat:say`, `chat:shout`, `chat:debug`, `chat:region`, `chat:owner`, `chat:direct`, `sent:im`, `sent:chat`, `state`, `moved:tp`, `moved:sit`, `moved:stand`, `teleport:arrived`, `teleport:failed`, `placement`, `placed`, `request:tp`, `request:tprequest`, `request:friend`, `request:inventory`, `request:group`, `request:script` and `request:experience`. A name that is the beginning of others, `im`, `chat`, `sent`, `moved`, `teleport` or `request`, SHALL stand for every event whose name starts with it and a `:`. No other name SHALL be an event. The `handler` command (see `event-handlers`) SHALL accept `im`, `chat`, `sent`, `request` and the names they stand for, and `placed`; the other names are for the handlers of `bot-handlers` only.

#### Scenario: A family
- **WHEN** a handler is made for the event `im`
- **THEN** it is handed `im:avatar`, `im:object` and `im:system` events

#### Scenario: A subtype
- **WHEN** a handler is made for the event `im:avatar` and a scripted object sends the avatar an instant message
- **THEN** the handler is not handed that event

#### Scenario: Not an event yet
- **WHEN** `rslbot ctl handler x event group:chat` is run
- **THEN** the command exits with status 1 with a text that lists the events

#### Scenario: Requests are not for the handler command
- **WHEN** `rslbot ctl handler x event request:money` is run, which names no event
- **THEN** the command exits with status 1 with a text that lists the events, the seven `request` events among them

#### Scenario: Requests are for the handler command
- **WHEN** `rslbot ctl handler x event request:tp` and `rslbot ctl handler y event request` are run
- **THEN** each exits with status 0, `x` is handed teleport offers only, and `y` every request that begins to wait

#### Scenario: State is not for the handler command
- **WHEN** `rslbot ctl handler x event state` is run
- **THEN** the command exits with status 1 with a text that lists the events, and `state` is not among them

#### Scenario: Placed is for the handler command
- **WHEN** `rslbot ctl handler back event placed` is run
- **THEN** the command exits with status 0 and the handler `back` is made for `placed`

#### Scenario: Movements are not for the handler command
- **WHEN** `rslbot ctl handler x event moved:tp` and `rslbot ctl handler x event placement` are run
- **THEN** each exits with status 1 with a text that lists the events, `placed` among them and neither `moved` nor `placement`

#### Scenario: Chat is for the handler command
- **WHEN** `rslbot ctl handler x event chat:say` and `rslbot ctl handler y event chat` are run
- **THEN** each exits with status 0, `x` is handed what is said at normal volume only, and `y` every line of local chat that fires an event

### Requirement: Scalar types
A value SHALL have one of these types or one of the types the other requirements name: `string`, any text; `int`, a whole number of 64 bits; `bool`, `true` or `false`; `uuid`; `duration`, in the form `bot-config` gives; `time`, a moment, which has no written form; `amount`, a sum of L$ from 0 to 2147483647, written in digits; `channel`, a chat channel, which is a whole number of 32 bits with a sign, written in digits with `-` in front of a negative one; and `any`, a value whose type is not given.

#### Scenario: Written forms
- **WHEN** a handler parameter of the type `duration` is set to `90s`, and one of the type `bool` to `true`
- **THEN** both values are accepted

#### Scenario: A word that does not read
- **WHEN** a handler parameter of the type `int` is set to `soon`
- **THEN** the command is answered with an error naming the type

#### Scenario: An amount
- **WHEN** a handler for `request:group` gets the filter test `$ev.fee == 0` and is enabled
- **THEN** `0` is read as an `amount` and `enable` succeeds, and with `$ev.fee == free` it is answered with an error naming `free` and `amount`

#### Scenario: A channel
- **WHEN** a handler for `sent:chat` gets the filter test `$ev.channel == -5` and is enabled
- **THEN** `-5` is read as a `channel` and `enable` succeeds, and with `$ev.channel == public` it is answered with an error naming `public` and `channel`

### Requirement: Order of values
A value of the type `int`, `amount`, `channel`, `duration` or `time` SHALL have an order: of two numbers the lesser is the smaller, of two spans the shorter, and of two moments the earlier. Two values SHALL be put in order only when they have one type. No other type SHALL have an order: not a `string`, a `bool`, a `uuid` or an enum, nor an `Avatar`, an `Object`, a `Group` or an `Experience`.

#### Scenario: Amounts
- **WHEN** a handler for `request:group` has the filter test `$ev.fee > 100` and Jane Doe invites the avatar into a group that costs L$250 to join
- **THEN** the test holds, and it does not hold for an invitation into a group that costs L$100

#### Scenario: Spans
- **WHEN** a handler has the parameter `wait` of the type `duration` with the value `90s` and the filter test `$params.wait < 2m`
- **THEN** the test holds, and with the value `2m` it does not

#### Scenario: Moments
- **WHEN** a handler for `im` has the filter test `$ev.sent_at < $ev.time` and the grid hands the avatar a message that was stored an hour before
- **THEN** the test holds

#### Scenario: A type without an order
- **WHEN** a handler for `im` has the filter test `$ev.text < b` and is enabled
- **THEN** `enable` is answered with an error naming `string`

#### Scenario: Channels
- **WHEN** a handler for `sent:chat` has the filter test `$ev.channel > 0` and `rslbot ctl say /5 open` is run
- **THEN** the test holds, and it does not hold for `rslbot ctl say hello`

## ADDED Requirements

### Requirement: Chat events
The bot SHALL fire one `chat` event for every line of local chat it records under the kind `whisper`, `say`, `shout`, `debug`, `region`, `owner` or `direct` (see `message-log`, "Read local chat"), named `chat:` and that kind. It SHALL fire the event when the line arrives, without waiting for any name. The event SHALL carry `sender`, a `Sender`, and `text`, a `string`: the line as it was said.

#### Scenario: An avatar speaks
- **WHEN** Jane Doe says `hello` within chat range
- **THEN** one `chat:say` event fires, its `text` is `hello` and its `sender.name` is `Jane Doe`

#### Scenario: Volume
- **WHEN** Jane Doe shouts `over here` and then whispers `psst`
- **THEN** a `chat:shout` event fires and then a `chat:whisper` event

#### Scenario: A script speaks to its owner
- **WHEN** an object the avatar owns says `ready` with `llOwnerSay`
- **THEN** one `chat:owner` event fires, and its `sender.kind` is `object`

#### Scenario: An RLV command is chat too
- **WHEN** RLV is on and a collar says `@sendim=n` to its owner
- **THEN** the restriction is kept as it is without a handler, and one `chat:owner` event fires with the text `@sendim=n`

#### Scenario: The family
- **WHEN** a handler is made for `chat`, Jane Doe says `hello` and an object says `tick` to the avatar alone with `llRegionSayTo`
- **THEN** the handler is handed a `chat:say` event and a `chat:direct` event

### Requirement: Chat that fires no event
The bot SHALL fire no `chat` event for a line the avatar itself said, which the simulator sends back to it; for a line RLV keeps from the avatar (see `rlv-restrictions`, "Chat the avatar hears"); for a line of a chat type the bot does not know; nor for what `message-log` does not record: typing notices, lines without text and lines the simulator marks as not audible.

#### Scenario: The avatar's own line
- **WHEN** `rslbot ctl say hello` is run and the simulator sends the line back to the avatar
- **THEN** the line is recorded, no `chat` event fires, and one `sent:chat` event has fired

#### Scenario: What a handler said
- **WHEN** the handler `greet` for `chat:say` has the action `say hello`, and Jane Doe says `hi`
- **THEN** `greet` acts once: the `hello` the simulator sends back hands it no event

#### Scenario: Hidden by RLV
- **WHEN** a collar holds `recvchat` and Jane Doe says `hello`
- **THEN** no `chat` event fires

#### Scenario: A chat type the bot does not know
- **WHEN** the simulator delivers a line of chat type 42, which is recorded under the kind `type-42`
- **THEN** no `chat` event fires

### Requirement: Who said a line of chat
The `sender` of a `chat` event SHALL be an `Avatar` for a line of an avatar, with the name the line gives; an `Object` for a line of an object, with its UUID and its name; and a `System` otherwise. The `owner` of such an `Object` SHALL be an `Avatar` of the UUID the simulator gives as the object's owner, and absent when it gives none. Chat does not say whether a group owns an object, so a group's UUID is read as an avatar's there.

#### Scenario: An object of an avatar
- **WHEN** an object Jane Doe owns says `tick` in local chat
- **THEN** the event's `sender.name` is the object's name and its `sender.person.uuid` is Jane Doe's UUID

#### Scenario: An object of a group
- **WHEN** an object deeded to a group says `tick`, and a handler for `chat` has the filter test `$ev.sender.person in $friends`
- **THEN** the event's `sender.owner.uuid` is the group's UUID, and the test does not hold

#### Scenario: Display name not known yet
- **WHEN** an avatar the bot has never looked up says `hello`
- **THEN** the event's `sender.name` is present and its `sender.display_name` is absent

### Requirement: Sent chat events
The bot SHALL fire one `sent:chat` event for every line of chat that a `say`, `shout` or `whisper` command hands to the simulator connection (see `message-send`), whichever interface or handler gave the command. It SHALL carry `text`, a `string`: the line as it went out; `channel`, a `channel`: where it was said; `auto`, a `bool` that is `false`; and `by`, a `SentBy`: `operator` or `handler`. It SHALL carry no `to`.

#### Scenario: Operator's line
- **WHEN** `rslbot ctl say hello there` is run and the line goes out
- **THEN** one `sent:chat` event fires with the text `hello there`, `channel` as `0`, `auto` as `false` and `by` as `operator`

#### Scenario: On a channel
- **WHEN** `rslbot ctl say /5 open` is run
- **THEN** one `sent:chat` event fires with the text `open` and `channel` as `5`

#### Scenario: Line of a handler
- **WHEN** a handler's action says `hello` in local chat
- **THEN** one `sent:chat` event fires with `by` as `handler`

#### Scenario: Redirected by RLV
- **WHEN** a collar holds `redirchat:8` and `rslbot ctl say hello` is run
- **THEN** one `sent:chat` event fires with `channel` as `8`, and none with `channel` as `0`

#### Scenario: Refused line
- **WHEN** `rslbot ctl say hello` is run while the bot is between logins
- **THEN** no `sent:chat` event fires

#### Scenario: A field of the other sent event
- **WHEN** a handler for `sent` reads `$ev.to` and `$ev.channel`, `rslbot ctl say hello` is run and then `rslbot ctl im "Jane Doe" hello`
- **THEN** `to` is absent and `channel` is `0` for the first event, and `to` is Jane Doe and `channel` is absent for the second

### Requirement: Chat the bot says without a command
The bot SHALL fire no `sent:chat` event for chat that no `say`, `shout` or `whisper` command said: what it says on a channel in answer to an RLV query (see `rlv-commands`), and what it says to answer a script's dialog (see `script-dialogs`).

#### Scenario: Answer to a query
- **WHEN** RLV is on, a collar says `@versionnew=2222` to its owner and the bot answers on channel 2222
- **THEN** no `sent:chat` event fires

#### Scenario: Answer to a dialog
- **WHEN** dialog 6 waits with the button `Green`, `rslbot ctl dialog answer 6 Green` is run and the bot says `Green` on the dialog's channel
- **THEN** no `sent:chat` event fires
