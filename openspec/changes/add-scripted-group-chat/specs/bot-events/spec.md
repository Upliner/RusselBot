# Spec Delta

## MODIFIED Requirements

### Requirement: Event names
An event's name SHALL be a path of words joined with `:`, from its family to its most specific type. The events of this capability are `im:avatar`, `im:object`, `im:system`, `chat:whisper`, `chat:say`, `chat:shout`, `chat:debug`, `chat:region`, `chat:owner`, `chat:direct`, `group:chat`, `group:notice`, `sent:im`, `sent:chat`, `sent:group`, `state`, `moved:tp`, `moved:sit`, `moved:stand`, `teleport:arrived`, `teleport:failed`, `placement`, `placed`, `request:tp`, `request:tprequest`, `request:friend`, `request:inventory`, `request:group`, `request:script` and `request:experience`. A name that is the beginning of others, `im`, `chat`, `group`, `sent`, `moved`, `teleport` or `request`, SHALL stand for every event whose name starts with it and a `:`. No other name SHALL be an event. The `handler` command (see `event-handlers`) SHALL accept `im`, `chat`, `group`, `sent`, `request` and the names they stand for, and `placed`; the other names are for the handlers of `bot-handlers` only.

#### Scenario: A family
- **WHEN** a handler is made for the event `im`
- **THEN** it is handed `im:avatar`, `im:object` and `im:system` events

#### Scenario: A subtype
- **WHEN** a handler is made for the event `im:avatar` and a scripted object sends the avatar an instant message
- **THEN** the handler is not handed that event

#### Scenario: Not an event yet
- **WHEN** `rslbot ctl handler x event money:received` is run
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

#### Scenario: Group messages are for the handler command
- **WHEN** `rslbot ctl handler x event group:notice` and `rslbot ctl handler y event group` are run
- **THEN** each exits with status 0, `x` is handed group notices only, and `y` the lines of group chat as well

## ADDED Requirements

### Requirement: Group chat events
The bot SHALL fire one `group:chat` event for every line it records as a group message of kind `chat` (see `group-chat`, "Read group chat"), when the line arrives and without waiting for any name. It SHALL carry `group`, a `Group`: the group whose chat it is, with the name the bot knows for it; `sender`, an `Avatar`: who said the line, with the name the line gives, absent when the line names nobody; and `text`, a `string`.

#### Scenario: Someone speaks in a group
- **WHEN** the avatar is in `Builders` and Jane Doe says `anyone around?` in the group's chat
- **THEN** one `group:chat` event fires, its `group.name` is `Builders`, its `sender.name` is `Jane Doe` and its `text` is `anyone around?`

#### Scenario: First line of a session
- **WHEN** nobody has spoken in `Builders` since the bot logged in, and Jane Doe then says `hello` and `anyone?`
- **THEN** two `group:chat` events fire, in that order

#### Scenario: Display name not known yet
- **WHEN** an avatar the bot has never looked up speaks in `Builders`
- **THEN** the event's `sender.name` is present and its `sender.display_name` is absent

### Requirement: Group notice events
The bot SHALL fire one `group:notice` event for every group notice it records (see `group-chat`, "Read group notices"). It SHALL carry `group`, `sender` and `text` as a `group:chat` event does, `sender` absent when the notice does not give its sender's UUID; `subject` and `attachment`, each a `string` that is absent for a notice without one; `offline`, a `bool` that is `true` for a stored notice; and `sent_at`, a `time` present only for such a notice.

#### Scenario: Notice
- **WHEN** Jane Doe sends the group `Builders` a notice with the subject `Meeting` and the text `Tonight at eight`
- **THEN** one `group:notice` event fires with `subject` as `Meeting`, `text` as `Tonight at eight`, `offline` as `false`, and `attachment` and `sent_at` absent

#### Scenario: Notice with an attachment
- **WHEN** a notice carries the notecard `Agenda`
- **THEN** the event's `attachment` is `Agenda`

#### Scenario: Notice without a subject
- **WHEN** a notice's text holds no subject, and a handler for `group:notice` has the filter test `$ev.subject not contains meeting`
- **THEN** the event's `subject` is absent and the test does not hold

#### Scenario: Stored notice
- **WHEN** a notice was sent at 09:00 while the avatar was offline and the bot fetches it at 10:00
- **THEN** the event's `offline` is `true`, its `sent_at` is 09:00 and its `time` is 10:00

#### Scenario: Sender not named
- **WHEN** a notice does not give its sender's UUID
- **THEN** the event's `sender` is absent, and its `group` is present

### Requirement: Group messages that fire no event
The bot SHALL fire no `group` event for a line of group chat that RLV blocks (see `rlv-restrictions`, "Group chat the avatar receives"), nor for what `group-chat` does not record: a line of a conference, a line the avatar itself said that the grid delivers back, typing notices and the grid's messages about who is in a session.

#### Scenario: Blocked by RLV
- **WHEN** a collar holds `recvim` and Jane Doe says `hello` in `Builders`
- **THEN** the line is recorded with the text `(blocked by RLV: recvim)` and no `group:chat` event fires

#### Scenario: A group excepted
- **WHEN** a collar holds `recvim` and `recvim:Builders`, and Jane Doe says `hello` in `Builders`
- **THEN** one `group:chat` event fires with the text `hello`

#### Scenario: A notice is never blocked
- **WHEN** a collar holds `recvim` and Jane Doe sends `Builders` a notice
- **THEN** one `group:notice` event fires

#### Scenario: Conference
- **WHEN** Jane Doe starts a conference with the avatar and John Roe and says `hi both`
- **THEN** no `group` event fires

#### Scenario: The avatar's own line comes back
- **WHEN** the bot says `hi` in `Builders` on command and the grid delivers that line back to the avatar
- **THEN** one `sent:group` event has fired and no `group:chat` event fires

### Requirement: Sent group chat events
The bot SHALL fire one `sent:group` event for every line that a `group chat` command hands to the simulator connection (see `group-chat`, "Group chat command"), whichever interface or handler gave the command. It SHALL carry `to`, a `Group`: the group the line was said in; `text`, a `string`; `auto`, a `bool` that is `false`; and `by`, a `SentBy`: `operator` or `handler`.

#### Scenario: Operator's line
- **WHEN** `rslbot ctl group chat Builders see you at eight` is run and the line goes out
- **THEN** one `sent:group` event fires with `to.name` as `Builders`, the text `see you at eight`, `auto` as `false` and `by` as `operator`

#### Scenario: Owner's line through XMPP
- **WHEN** the `groups` channel is on, an owner sends `brb` to the address of `Builders` and the line goes out
- **THEN** one `sent:group` event fires with `by` as `operator`

#### Scenario: Line of a handler
- **WHEN** a handler's action says a line in `Builders`
- **THEN** one `sent:group` event fires with `by` as `handler`

#### Scenario: After the session was entered
- **WHEN** nobody has spoken in `Builders` since the bot logged in and `rslbot ctl group chat Builders hello` is run
- **THEN** no `sent:group` event fires while the bot enters the session, and one fires when the line has been sent

#### Scenario: Refused line
- **WHEN** a `group chat` command is refused because the avatar is not in the group, or because a collar holds `sendim`
- **THEN** no `sent:group` event fires

### Requirement: Whom a sent event went to
For a handler made for the family `sent`, `to` SHALL be an `Avatar` or a `Group`: the avatar on a `sent:im` event, the group on a `sent:group` event, and absent on a `sent:chat` event. Its `kind` SHALL say which, and a member's name in a path, `Avatar` or `Group`, SHALL narrow it, as "Fields of some members" says of a `Sender`. On `sent:im` the type of `to` SHALL be `Avatar`, and on `sent:group` `Group`.

#### Scenario: Which of the two
- **WHEN** a handler for `sent` has the filter test `$ev.to.kind == group`
- **THEN** the test holds for a line the bot said in `Builders`, and it holds neither for an instant message to Jane Doe nor for a line of local chat

#### Scenario: Narrowed to the avatar
- **WHEN** a handler for `sent` reads `$ev.to.Avatar.uuid`
- **THEN** the value is Jane Doe's UUID for an instant message to her and absent for a line said in `Builders`

#### Scenario: No avatar by itself
- **WHEN** `greet` for `im:avatar` has the pause key `$ev.sender`, `greet:seen` is for `sent` and has the action `handler greet pause start $ev.to`, and `handler greet:seen enable` is run
- **THEN** the command is answered with an error naming `greet:seen`, `Avatar | Group` and `Avatar`; with `greet:seen` made for `sent:im` it succeeds
