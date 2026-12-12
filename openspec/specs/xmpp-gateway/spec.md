# xmpp-gateway Specification

## Purpose

Lets the operator use the bot from an ordinary XMPP (Jabber) client: the bot connects to an XMPP server on the same host as an external component, every avatar it exchanges instant messages with becomes a contact, local chat, script dialogs and each of the avatar's groups are contacts of their own, and a further contact takes the commands that `rslbot ctl` takes. The contacts that are the gateway's own carry a `$` in their addresses and can be switched on and off.

## Requirements

### Requirement: Component connection
When the config has an `[xmpp]` table, the bot SHALL connect to the XMPP server at its `server` address as an external component (XEP-0114) for the domain `component`, authenticating with `secret`. The bot SHALL start connecting before its first login attempt and SHALL keep the component connected until it exits, whether or not the avatar is connected to a grid. When the connection cannot be made, is refused, or is lost, the bot SHALL write one line to its operator log with the reason and SHALL try again after a delay that starts at 5 seconds and doubles with every failure in a row up to 5 minutes; the delay SHALL start again at 5 seconds after a connection the server accepted. A refusal of the handshake, such as a wrong secret or another component already holding the domain, SHALL be treated the same way and SHALL NOT end the bot. When the bot stops, a connected component SHALL send the owners unavailable presence for its addresses and close the stream before the bot exits. Without an `[xmpp]` table the bot SHALL NOT open any XMPP connection.

#### Scenario: Server up at startup
- **WHEN** the bot starts with an `[xmpp]` table and the XMPP server accepts the component
- **THEN** the operator log says the component is connected, with its domain, before or during the first login

#### Scenario: Server comes up later
- **WHEN** the bot starts while nothing listens on the `server` address, and the XMPP server is started two minutes later
- **THEN** the avatar logs in and stays online meanwhile, the operator log shows the failed attempts at growing intervals, and the component is connected within 5 minutes of the server starting

#### Scenario: Wrong secret
- **WHEN** the XMPP server refuses the handshake
- **THEN** the operator log names the domain and the server's reason without the secret, the bot keeps running, and it tries again after the delay

#### Scenario: Server restarted
- **WHEN** the XMPP server is restarted while the bot runs
- **THEN** the bot connects again within 10 seconds of the server accepting connections, without the avatar logging out

#### Scenario: Bot stopped
- **WHEN** the bot is stopped while its component is connected
- **THEN** the owners see the bot's addresses go offline

### Requirement: The gateway never disturbs the bot
Connecting, reading and writing the component connection SHALL NOT delay the bot's simulator traffic. A slow, silent or misbehaving XMPP server or client SHALL NOT make the bot exit, lose its session, or stop recording messages and answering the control socket. A failure on the component connection SHALL be reported in the operator log at most.

#### Scenario: XMPP server stalls
- **WHEN** the XMPP server stops reading from the component connection while chat keeps arriving
- **THEN** the avatar stays connected and seated, chat is still logged, and `rslbot ctl status` is still answered

#### Scenario: Malformed stanza
- **WHEN** the server sends something the bot cannot read as XML
- **THEN** the bot closes that connection, logs the reason, connects again after the delay, and the avatar stays connected

### Requirement: Only owners use the gateway
The bot SHALL carry out messages and subscription requests only from an entity whose bare address, compared without regard to letter case, is one of `owners`; the resource of the sender SHALL NOT matter. A message from anyone else SHALL be answered with a `forbidden` error and SHALL NOT reach the grid, a subscription request from anyone else SHALL be answered with `unsubscribed`, and the operator log SHALL get one line naming the sender. Service discovery and ping requests SHALL be answered to anyone. An error stanza SHALL never be answered.

#### Scenario: Stranger writes to a contact
- **WHEN** `someone@elsewhere.org` sends `hello` to `jane.doe@russel.sl.example.org`
- **THEN** they get a `forbidden` error, Jane Doe receives nothing, and the operator log names `someone@elsewhere.org`

#### Scenario: Stranger sends a command
- **WHEN** `someone@elsewhere.org` sends `quit` to `$control@russel.sl.example.org`
- **THEN** they get a `forbidden` error and the bot keeps running

#### Scenario: Stranger answers a dialog
- **WHEN** a dialog waits and `someone@elsewhere.org` sends `1` to `$dialogs@russel.sl.example.org`
- **THEN** they get a `forbidden` error and the dialog still waits

#### Scenario: Owner from any device
- **WHEN** `Me@Example.org/phone` sends a message and `me@example.org` is an owner
- **THEN** the message is carried out

### Requirement: Contact addresses
Each avatar SHALL have a contact address in the component's domain whose local part is made from its legacy name, in lower case: `first` when the last name is `Resident`, and `first.last` otherwise, with the characters that XMPP does not allow in a local part escaped as XEP-0106 escapes them. The local part SHALL instead be the avatar's UUID, in lower case with hyphens, when the avatar's name is not known or when the name would give `local`, a UUID, or a local part with a `$` in it.

Every other address of the bot SHALL have a `$` in its local part: `$control`, `$local`, `$dialogs` and `$objects` (see "Service channels"); an object's address, `obj$<uuid>` with the object's UUID (see "Object instant messages in the mode separate"); and the groups' addresses, which start with `group$` (see "Group addresses"). The bare domain SHALL be the gateway's own address and no contact: an owner's message with a body to it SHALL be answered with an error that names `$control@<domain>` and SHALL carry out nothing. A local part that has a `$` and is none of these addresses, and the local part `local`, SHALL stand for nobody: an owner's message to it SHALL be answered with an `item-not-found` error and SHALL NOT reach the grid, and the error for `local` SHALL name `$local@<domain>`.

The bot SHALL remember, while it runs, the UUID behind every avatar address it has used. A message an owner sends to an avatar address SHALL go to:
1. the avatar of the UUID, when the local part is a UUID;
2. the remembered UUID, when the bot has used that address;
3. otherwise the avatar the `im` command finds for the name the local part stands for, after undoing the XEP-0106 escapes, with the rules and answers of `message-send` ("Instant message recipients").

#### Scenario: Ordinary name
- **WHEN** an IM arrives from `Jane Doe`
- **THEN** it comes from `jane.doe@<domain>`

#### Scenario: Resident
- **WHEN** an IM arrives from `bob Resident`
- **THEN** it comes from `bob@<domain>`

#### Scenario: Hypergrid visitor
- **WHEN** an IM arrives from an avatar whose first name is `Ann.Lee` and last name `@osgrid.org:8002`
- **THEN** it comes from `ann.lee.\40osgrid.org\3a8002@<domain>`, and the owner's reply to that address reaches the same avatar though the grid's search does not know the name

#### Scenario: Name not known
- **WHEN** an IM arrives from an avatar whose name the grid did not give within 5 seconds
- **THEN** it comes from `<uuid>@<domain>` and replies to that address reach the avatar

#### Scenario: Avatar called local
- **WHEN** an IM arrives from `local Resident`
- **THEN** it comes from the avatar's UUID address, not from `local@<domain>`

#### Scenario: Name with a dollar sign
- **WHEN** an IM arrives from an avatar whose first name is `$control` and last name `Resident`, and from one named `group$builders Resident`
- **THEN** each comes from the avatar's UUID address

#### Scenario: Name that starts with obj-
- **WHEN** an IM arrives from `obj-x Resident`
- **THEN** it comes from `obj-x@<domain>`, which is an avatar's address like any other

#### Scenario: Owner starts a conversation
- **WHEN** an owner sends `hi` to `jane.doe@<domain>`, an address the bot has not used, and the grid knows Jane Doe
- **THEN** Jane Doe receives the IM `hi`

#### Scenario: Command sent to the bare domain
- **WHEN** an owner sends `status` to `russel.sl.example.org`
- **THEN** the message is answered with an error naming `$control@russel.sl.example.org`, and no command is carried out

#### Scenario: Message to the old local chat address
- **WHEN** an owner sends `hello` to `local@<domain>` and the grid knows an avatar `local Resident`
- **THEN** the message is answered with an error naming `$local@<domain>`, the avatar says nothing, and `local Resident` receives nothing

#### Scenario: No such channel
- **WHEN** an owner sends `hello` to `$friends@<domain>`
- **THEN** the message is answered with an `item-not-found` error and nothing is sent to the grid

### Requirement: Instant messages to the owners
While the component is connected, every instant message the message log records as received, of kind `im`, SHALL be sent to every owner's bare address as a message of type `chat` with the text as body, as soon as it is recorded, in the order of recording. A message from an avatar SHALL come from that avatar's contact address and carry as nickname (XEP-0172) the display name, or the legacy name when there is no display name. One from the grid itself SHALL come from the bare domain with the sender's name and `: ` in front of the text. Neither SHALL depend on a channel being on. An instant message of an object, of kind `object`, SHALL be sent as "Object instant messages" says. An instant message stored while the avatar was offline SHALL carry the time it was sent as a delay (XEP-0203). Instant messages the bot sent (`im_out`) SHALL NOT be sent to the owners.

#### Scenario: IM from an avatar
- **WHEN** Jane Doe, display name `Janey`, sends the avatar `hello`
- **THEN** each owner receives `hello` from `jane.doe@<domain>` with the nickname `Janey`

#### Scenario: IM from an object
- **WHEN** an object named `Collar` sends the avatar an IM with `locked`, and nothing was switched since the bot started
- **THEN** each owner receives `Collar [im]: locked` from `$local@<domain>`, and nothing from an address of the object's own

#### Scenario: IM from the grid itself
- **WHEN** the grid sends the avatar the instant message `Your object has been returned` under the name `Second Life`, and `control` is off
- **THEN** each owner receives `Second Life: Your object has been returned` from the bare domain

#### Scenario: Offline IM
- **WHEN** the bot fetches an IM that Jane Doe sent at 09:00 while the avatar was offline
- **THEN** the owners receive it from `jane.doe@<domain>` marked as sent at 09:00

#### Scenario: IM sent through the control socket
- **WHEN** the operator runs `rslbot ctl im "Jane Doe" hi`
- **THEN** no message is sent to the owners

### Requirement: Instant messages from the owners
A message with a body that an owner sends to an avatar address SHALL be sent as an instant message to the avatar that address stands for, as the `im` command sends it, with the body as text; it SHALL be recorded as kind `im_out` as `message-log` describes. When the `im` command would answer with an error, the bot SHALL answer the owner's message with an error stanza holding that error's text and send nothing. A message to an object's address or to `$objects@<domain>` SHALL be answered with an error saying that objects cannot receive instant messages, in every objects mode and whether the `objects` channel is on or off. Messages without a body, such as chat state notifications, SHALL be ignored.

#### Scenario: Reply to an avatar
- **WHEN** an owner sends `see you` to `jane.doe@<domain>` while the avatar is in a region
- **THEN** Jane Doe receives the IM `see you` and the IM log gets an `im_out` row for Jane Doe

#### Scenario: Avatar not in a region
- **WHEN** an owner sends a message to `jane.doe@<domain>` while the bot is between logins
- **THEN** the owner's client shows the message as failed with the reason, and nothing is sent

#### Scenario: Unknown name
- **WHEN** an owner sends a message to `no.body@<domain>` and the grid knows no such avatar
- **THEN** the message is answered with an error naming `no.body` and nothing is sent

#### Scenario: Reply to an object
- **WHEN** an owner sends a message to `obj$<uuid>@<domain>`
- **THEN** the message is answered with an error and nothing is sent to the grid

#### Scenario: Reply to the objects channel
- **WHEN** an owner sends a message to `$objects@<domain>`
- **THEN** the message is answered with the same error and nothing is sent to the grid

#### Scenario: Typing notification
- **WHEN** an owner's client sends a chat state without a body to `jane.doe@<domain>`
- **THEN** nothing is sent to the grid and nothing is answered

### Requirement: Local chat contact
While the component is connected and the `local` channel is on, every local chat message the message log records SHALL be sent to every owner's bare address from `$local@<domain>`, as a message of type `chat`, as soon as it is recorded and in order. The body SHALL be the speaker's name, `: ` and the text. The speaker's name SHALL be the display name followed by the legacy name in parentheses when both are known and differ, the legacy name otherwise, and the object's name for an object. A message of kind `whisper` or `shout` SHALL have ` whispers` or ` shouts` after the name; a message of another kind than `say` SHALL have the kind in square brackets after the name, such as `Collar [owner]: text`. A text that starts with `/me ` or `/me'` SHALL be written as the name followed by what comes after `/me`, without `: `. Chat the avatar itself said SHALL be sent like any other chat it hears.

A message with a body that an owner sends to `$local@<domain>` while the channel is on SHALL be carried out as the `say` command with the body as its message, so that the chat-bar forms of `message-send` apply. When `say` would answer with an error, the owner's message SHALL be answered with an error stanza holding that text.

#### Scenario: Chat heard
- **WHEN** Jane Doe, display name `Janey`, says `hi all` near the avatar
- **THEN** the owners receive `Janey (Jane Doe): hi all` from `$local@<domain>`

#### Scenario: Shout and emote
- **WHEN** `bob Resident` shouts `HEY` and then says `/me waves`
- **THEN** the owners receive `bob Resident shouts: HEY` and then `bob Resident waves`

#### Scenario: Object speaking to its owner
- **WHEN** an object named `Collar` sends the avatar `llOwnerSay` text `ready`
- **THEN** the owners receive `Collar [owner]: ready` from `$local@<domain>`

#### Scenario: Owner speaks in local chat
- **WHEN** an owner sends `hello everyone` to `$local@<domain>`
- **THEN** the avatar says `hello everyone` on channel 0, and the owners then receive the avatar's own line as the simulator delivers it

#### Scenario: Chat bar forms
- **WHEN** an owner sends `/shout come here` and then `/7 open` to `$local@<domain>`
- **THEN** the avatar shouts `come here` on channel 0 and then says `open` on channel 7

#### Scenario: Too long
- **WHEN** an owner sends a message of 2000 bytes to `$local@<domain>`
- **THEN** the message is answered with an error and nothing is said

### Requirement: Control contact
A message with a body that an owner sends to `$control@<domain>` while the `control` channel is on SHALL be read as one command line, but while that owner writes the body of a handler, when it SHALL be read as `handler-bodies` says, and carried out as the control socket carries out the same command (see `control-socket` and the capabilities its commands belong to), with the same answers and the same effects, but as a command of the interface `xmpp` (see `payments`, "Interfaces that may pay"): `payments.perms` says for `xmpp` on its own whether `pay`, `prices` and `payees` are carried out and whether `status` has its money lines. The body SHALL be split into the command name and its arguments at spaces, tabs and line feeds; a part between double quotes SHALL be one argument and keep its spaces, and inside it `\"` SHALL stand for a double quote and `\\` for a backslash. An argument that starts with `${` or with `$"` SHALL be read as a startup script reads it (see `startup-script`, "Arguments of a command"): up to its closing `}` or its closing quote, and kept as it is written. A comment SHALL end the command as it ends a command of a startup script, and a body that holds nothing but a comment SHALL be answered with `ok` and carry out nothing. The dots of a with block SHALL be expanded, and a `with` line SHALL be answered as `with-blocks` says. The arguments SHALL then be passed on as `rslbot ctl` passes on its own, so that the words of a `say` message or of an `im` message are joined with single spaces. The bot SHALL answer every command line with one message from `$control@<domain>`: the answer's text when it has one, `ok` when it has none, and `error: ` followed by the text for an error. A command that was taken while the channel was on SHALL be answered also when the channel has been switched off since. A body that ends inside double quotes, or is longer than 8192 bytes, SHALL be answered with an error and carry out nothing. The body `help` SHALL be answered with the list of commands. Commands from several messages SHALL be carried out in the order they arrive, and an answer that takes time, such as a teleport's, SHALL NOT hold back the messages of the other contacts; at most 16 commands SHALL wait for their answers at once, and a further one SHALL be answered with an error saying the bot is busy.

#### Scenario: Status
- **WHEN** an owner sends `status` to `$control@russel.sl.example.org`
- **THEN** the owner receives the text `rslbot ctl status` prints, with the `balance` and `limit` lines when `payments.perms` has `xmpp` and without them when it does not

#### Scenario: Name with a space
- **WHEN** an owner sends `im "Jane Doe" see you later`
- **THEN** Jane Doe receives the IM `see you later` and the owner receives the answer naming Jane Doe

#### Scenario: Command refused
- **WHEN** an owner sends `sit ground` while the bot is between logins
- **THEN** the owner receives `error: ` followed by the reason the control socket would give

#### Scenario: Unclosed quote
- **WHEN** an owner sends `im "Jane Doe hi`
- **THEN** the owner receives an error about the quote and nothing is sent to the grid

#### Scenario: Teleport while chatting
- **WHEN** an owner sends `tp 128 128 25 Home` and, while the teleport goes on, sends `hi` to `jane.doe@<domain>`
- **THEN** the IM is carried out or refused at once as the `im` command would be during a teleport, and the teleport's answer arrives when it ends

#### Scenario: Quit
- **WHEN** an owner sends `quit`
- **THEN** the owner receives `error: ` with a text that names `shutdown`, and the bot keeps running

#### Scenario: Shutdown
- **WHEN** an owner sends `shutdown`
- **THEN** the owner receives `ok`, the bot logs out, and its addresses go offline

#### Scenario: Paying over XMPP
- **WHEN** `payments.perms` is `["xmpp"]` and an owner sends `pay 10 avatar "Jane Doe"`
- **THEN** Jane Doe is paid L$10 and the owner receives the answer, while `rslbot ctl pay 10 avatar "Jane Doe"` is refused

#### Scenario: Teleport answered after control was switched off
- **WHEN** an owner sends `tp 128 128 25 Home` to `$control@<domain>` and `rslbot ctl xmpp disable control` is run while the teleport goes on
- **THEN** the owner receives the teleport's answer when it ends

#### Scenario: A comment
- **WHEN** an owner sends `say hello # to everyone`
- **THEN** the avatar says `hello`, and the owner receives the answer

#### Scenario: A value in braces
- **WHEN** an owner sends `handler morning filter add ${ev.time.zone( "UTC" ).hour} == 8`
- **THEN** `morning` has the test `$ev.time.zone(UTC).hour == 8` and the owner receives the answer `rslbot ctl` prints for the same command

#### Scenario: Braces that are not closed
- **WHEN** an owner sends `say the price is ${5 or so`
- **THEN** the avatar says `the price is ${5 or so` in local chat and the owner receives the answer, as before

#### Scenario: A template
- **WHEN** an owner sends `handler greet action im $ev.sender $"Hello,  ${ev.sender.name}!"`
- **THEN** the action of `greet` has the template as its one word of text, with its two blanks, and the owner receives the answer

#### Scenario: A body opened
- **WHEN** an owner sends `handler test action` and the bot has a handler `test`
- **THEN** the owner receives `write the handler body` and `>`, and the owner's next message `say hi` is a line of the body and not a command

### Requirement: Presence and subscriptions
The bot SHALL approve a subscription request from an owner to any address of its domain with `subscribed`, and SHALL answer an owner's unsubscription with `unsubscribed`. It SHALL send presence to every owner for `$control@<domain>`, `$local@<domain>`, `$dialogs@<domain>`, `$objects@<domain>` and the address of every group the avatar is in when the component connects and when it stops, SHALL send the presence of each such address whenever what the table below gives for it changes, and SHALL answer an owner's presence probe with the current state:

| Bot state | `$control` | `$local` | `$dialogs`, `$objects`, a group's address |
|---|---|---|---|
| The avatar is in a region | available, with the region's name as status | available | available |
| Any other state while the bot runs | away, with status `not in a region` | unavailable | available |
| The bot stopping | unavailable | unavailable | unavailable |

So `$dialogs@<domain>` SHALL be available whenever the `dialogs` channel is on, `$objects@<domain>` whenever the `objects` channel is on and the objects mode is `channel`, and a group's address whenever the `groups` channel is on and the bot knows the group as one of the avatar's, in a region or not. An address of a channel that is off SHALL be unavailable in every state (see "A channel that is off"), and `$objects@<domain>` SHALL be unavailable as well while the objects mode is not `channel`. What the bot knows of the groups ends with the session (see `groups`, "The avatar's groups"), and the groups' addresses with it: when the avatar leaves a group, when a group's address changes (see "Group addresses"), and when the session ends, the address a group had SHALL be sent as unavailable. The bare domain, avatar and object addresses, and every other address SHALL be answered as unavailable.

#### Scenario: Adding the bot
- **WHEN** an owner adds `$control@russel.sl.example.org` to their contacts while the avatar is in region `Home`
- **THEN** the subscription is approved and the contact shows as online with the status `Home`

#### Scenario: Teleport
- **WHEN** the avatar teleports from `Home` to `Away`
- **THEN** the status of `$control@<domain>` changes to `Away` once the avatar has arrived

#### Scenario: Grid lost
- **WHEN** the grid session is lost and the bot waits to log in again, with all five channels on
- **THEN** `$control@<domain>` shows as away with `not in a region`, `$local@<domain>` and the groups' addresses, which the bot no longer knows, as offline, and `$dialogs@<domain>` stays online

#### Scenario: Before the first login
- **WHEN** the component connects while the bot has not logged in yet, with nothing switched
- **THEN** `$dialogs@<domain>` shows as online, `$control@<domain>` as away, and `$local@<domain>` as offline

#### Scenario: Groups during a teleport
- **WHEN** `groups` is on, the avatar is in `Builders` and teleports to another region
- **THEN** `group$builders@<domain>` stays online throughout, while `$local@<domain>` is offline until the avatar has arrived

#### Scenario: Bare domain
- **WHEN** an owner who has `russel.sl.example.org` among the contacts asks for its presence while the avatar is in a region
- **THEN** it is answered as unavailable

#### Scenario: Group joined
- **WHEN** `groups` is on and the avatar joins `Dancers`
- **THEN** the owners see `group$dancers@<domain>` come online

#### Scenario: Group left
- **WHEN** `groups` is on and the avatar leaves `Dancers`
- **THEN** the owners see `group$dancers@<domain>` go offline

#### Scenario: Objects mode
- **WHEN** `objects` is on and `xmpp objects channel` is carried out, and later `xmpp objects local`
- **THEN** the owners see `$objects@<domain>` come online and then go offline, whether or not the avatar is in a region

#### Scenario: An object's own address
- **WHEN** an owner's client probes `obj$<uuid>@<domain>` in the mode `separate`
- **THEN** it is answered as unavailable

#### Scenario: Channel off
- **WHEN** `dialogs` was switched off and an owner's client probes `$dialogs@<domain>` while the avatar is in a region
- **THEN** it is answered as unavailable

### Requirement: Messages wait while the component is disconnected
Messages for the owners that arise while the component is not connected, recorded instant messages, those of objects among them, local chat, group messages, dialogs and their reports, and answers to commands alike, SHALL be kept, up to the newest 500, and SHALL be sent in their order as soon as the component is connected again, each carrying as a delay (XEP-0203) the time it was recorded, or for an offline IM or a stored notice the time it was sent. A message of a channel SHALL be kept only when the channel was on as it arose. When messages are dropped for the bound, the operator log SHALL say how many, once for each time the connection was down.

#### Scenario: XMPP server restart during chat
- **WHEN** the XMPP server is down for a minute during which Jane Doe sends two IMs
- **THEN** after the component is connected again the owners receive both IMs in order, each marked with the time it arrived

#### Scenario: Long outage
- **WHEN** 600 chat lines are heard while the XMPP server is down
- **THEN** the owners receive the newest 500 once it is up, and the operator log says 100 were dropped

#### Scenario: Dialog during an outage
- **WHEN** `dialogs` is on and a dialog begins to wait while the XMPP server is down
- **THEN** the owners receive the dialog's message once the component is connected again, marked with the time the dialog arrived

### Requirement: Service discovery and ping
The bot SHALL answer a service discovery information request (XEP-0030) to the bare domain with an identity of category `gateway` and the features it supports, a ping (XEP-0199) to any of its addresses with a result, and any other request of type `get` or `set` with a `service-unavailable` error.

#### Scenario: Client discovers the gateway
- **WHEN** an XMPP client asks the bare domain for its disco information
- **THEN** it receives an identity of category `gateway` and a feature list that includes ping

#### Scenario: Unknown request
- **WHEN** an owner's client sends a vCard request to `jane.doe@<domain>`
- **THEN** it receives a `service-unavailable` error

### Requirement: Service channels
The gateway SHALL have five service channels, each on or off: `control`, the address `$control@<domain>`; `local`, `$local@<domain>`; `dialogs`, `$dialogs@<domain>`; `objects`, the instant messages of objects (see "Object instant messages"); and `groups`, the addresses of all the avatar's groups (see "Group addresses"). When the bot starts, `control`, `local`, `dialogs` and `objects` SHALL be on and `groups` off. A state SHALL last until an `xmpp` command changes it or the bot exits.

#### Scenario: Fresh start
- **WHEN** the bot starts with an `[xmpp]` table and no startup script
- **THEN** `xmpp status` gives `control`, `local`, `dialogs` and `objects` as `on` and `groups` as `off`

#### Scenario: Kept across a login and a reconnection
- **WHEN** `dialogs` was switched on, the session is lost and the avatar logs in again, and the XMPP server is restarted
- **THEN** `dialogs` is still on

#### Scenario: Not kept across a restart
- **WHEN** `groups` was switched on with a command and the bot is stopped and started again without a startup script
- **THEN** `groups` is off

### Requirement: A channel that is off
While a channel is off, its addresses SHALL show as unavailable, the bot SHALL send the owners nothing from them for what happens meanwhile, and SHALL NOT keep it to send later. An owner's message with a body to such an address SHALL be answered with a `service-unavailable` error that names the channel and the command that switches it on, and SHALL carry out nothing. Instant messages to and from avatars SHALL NOT depend on any channel.

#### Scenario: Local chat while local is off
- **WHEN** `local` is off and Jane Doe says `hi all` near the avatar
- **THEN** the line is recorded as usual, the owners receive nothing, and they do not receive it when `local` is switched on later

#### Scenario: Message to a channel that is off
- **WHEN** `local` is off and an owner sends `hello` to `$local@<domain>`
- **THEN** the message is answered with an error naming `local` and `xmpp enable local`, and the avatar says nothing

#### Scenario: Control switched off
- **WHEN** `control` is off and an owner sends `status` to `$control@<domain>`
- **THEN** the message is answered with an error and no command is carried out, while `rslbot ctl status` is answered as before

#### Scenario: Instant messages with every channel off
- **WHEN** all five channels are off and Jane Doe sends the avatar `hello`
- **THEN** the owners receive `hello` from `jane.doe@<domain>`, and an owner's reply reaches Jane Doe

### Requirement: Channel commands
`xmpp enable <channel>...` SHALL switch the named channels on and `xmpp disable <channel>...` SHALL switch them off, each `<channel>` being `control`, `local`, `dialogs`, `objects` or `groups`. The command SHALL be answered with success and the state of each named channel, also when nothing changed, and the owners SHALL be sent the presence of every address whose state changed. Without a channel, or with a word that is none, it SHALL be answered with an error and SHALL change nothing.

#### Scenario: Group channels switched on
- **WHEN** the avatar is in `Builders`, in a region, and `rslbot ctl xmpp enable groups` is run
- **THEN** the command exits with status 0 saying that `groups` is on, and the owners see `group$builders@<domain>` come online

#### Scenario: Local chat switched off
- **WHEN** `rslbot ctl xmpp disable local` is run while the avatar is in a region
- **THEN** the owners see `$local@<domain>` go offline

#### Scenario: Control switched off through itself
- **WHEN** an owner sends `xmpp disable control` to `$control@<domain>`
- **THEN** the owner receives the answer, `$control@<domain>` goes offline, and `rslbot ctl xmpp enable control` brings it back

#### Scenario: Object messages switched off
- **WHEN** `rslbot ctl xmpp disable objects` is run and an object then sends the avatar an instant message
- **THEN** the message is recorded and the owners receive nothing of it, in any objects mode

#### Scenario: Several channels
- **WHEN** `rslbot ctl xmpp enable dialogs groups` is run
- **THEN** both are on and the answer names both

#### Scenario: Already on
- **WHEN** `rslbot ctl xmpp enable control` is run while `control` is on
- **THEN** the command exits with status 0 saying that `control` is on, and no presence is sent

#### Scenario: Not a channel
- **WHEN** `rslbot ctl xmpp enable dialogs friends` is run
- **THEN** the command exits with status 1 naming `friends` and the five channels, and `dialogs` is as it was

### Requirement: Xmpp commands need the gateway and no grid
Every `xmpp` command SHALL be carried out whether or not the avatar is connected to a grid and whether or not the component is connected. When the config has no `[xmpp]` table it SHALL be answered with an error naming `[xmpp]`. No RLV restriction SHALL be applied to an `xmpp` command, and none SHALL move the avatar or change the bot's placement mode or the held placement.

#### Scenario: No gateway
- **WHEN** the config has no `[xmpp]` table and `rslbot ctl xmpp enable groups` is run
- **THEN** the command exits with status 1 naming `[xmpp]`

#### Scenario: Between logins
- **WHEN** the bot is waiting to log in again and `rslbot ctl xmpp disable local` is run
- **THEN** the command exits with status 0 and `local` is off after the next login

#### Scenario: XMPP server down
- **WHEN** the component is not connected and `rslbot ctl xmpp enable groups` is run
- **THEN** the command exits with status 0, and the group channels are on once the component connects

### Requirement: Malformed xmpp commands
`xmpp` without a further word, with a word other than `enable`, `disable`, `objects` and `status`, or `xmpp status` with a further argument, SHALL be answered with an error that names the forms. `xmpp objects` without a mode, with a word that is none of the three modes, or with more than one word SHALL be answered with an error that names the three. Nothing SHALL be changed by either.

#### Scenario: Unknown form
- **WHEN** `rslbot ctl xmpp restart` is run
- **THEN** the command exits with status 1 and its error gives the forms of `xmpp`

#### Scenario: No word
- **WHEN** `rslbot ctl xmpp` is run
- **THEN** the command exits with status 1 and its error gives the forms of `xmpp`

#### Scenario: Not a mode
- **WHEN** `rslbot ctl xmpp objects merged` is run
- **THEN** the command exits with status 1 naming `merged` and the three modes, and the objects mode is as it was

#### Scenario: No mode
- **WHEN** `rslbot ctl xmpp objects` is run
- **THEN** the command exits with status 1 naming the three modes

### Requirement: Xmpp status command
`xmpp status` SHALL only read and SHALL be answered with success and these lines: `connected: yes` or `connected: no`, as the component is; a line for each of `control`, `local` and `dialogs` with its name, `: `, `on` or `off`, a space and its address; a line for `objects` with `on` or `off`, a space and the objects mode; a line for `groups` with `on` or `off`; and, while the bot knows the avatar's groups, a line for each group with its address, a tab and its name, in the order of `group list`.

#### Scenario: Default state with one group
- **WHEN** the component `bot.example.org` is connected, nothing was switched, and the avatar is in `Builders` only
- **THEN** `xmpp status` prints `connected: yes`, `control: on $control@bot.example.org`, `local: on $local@bot.example.org`, `dialogs: on $dialogs@bot.example.org`, `objects: on local`, `groups: off`, and `group$builders@bot.example.org`, a tab and `Builders`

#### Scenario: Groups listed while their channel is off
- **WHEN** `groups` is off and the avatar is in `Builders`
- **THEN** `xmpp status` still has the line of `group$builders@<domain>`

#### Scenario: Groups not known
- **WHEN** `xmpp status` is run while the bot is waiting to log in again
- **THEN** the answer ends with the line of `groups`

### Requirement: Channel switches appear in the operator log
The bot SHALL write a line to its operator log for every channel an `xmpp` command switches on or off, naming the channel and its new state, for every change of the objects mode, naming the mode, and for every `xmpp enable`, `xmpp disable` and `xmpp objects` it refuses, with the reason. It SHALL write no line for `xmpp status` and none for a command that changed nothing.

#### Scenario: Switched on
- **WHEN** `rslbot ctl xmpp enable groups` switches `groups` on
- **THEN** the log has a line saying that the XMPP channel `groups` is on

#### Scenario: Nothing changed
- **WHEN** `rslbot ctl xmpp enable control` is run while `control` is on
- **THEN** the log gets no line

### Requirement: Objects mode
The gateway SHALL have an objects mode that says where the instant messages of objects go: `local`, `channel` or `separate`. It SHALL be `local` when the bot starts. `xmpp objects <mode>` SHALL set it and SHALL be answered with success and the mode, also when it was that mode already; the mode SHALL last until the next such command or until the bot exits.

#### Scenario: Fresh start
- **WHEN** the bot starts with an `[xmpp]` table and no startup script
- **THEN** `xmpp status` has the line `objects: on local`

#### Scenario: Mode set
- **WHEN** `rslbot ctl xmpp objects channel` is run
- **THEN** the command exits with status 0 naming `channel`, and `xmpp status` has the line `objects: on channel`

#### Scenario: Set while the channel is off
- **WHEN** `objects` is off and `rslbot ctl xmpp objects separate` is run
- **THEN** the mode is `separate`, `objects` stays off, and the owners receive no object's message until `xmpp enable objects`

### Requirement: Object instant messages
While the component is connected and the `objects` channel is on, every instant message of an object the message log records, of kind `object`, SHALL be sent to every owner's bare address as one message of type `chat`, as soon as it is recorded and in the order of recording, from the address and with the body the objects mode gives. One stored while the avatar was offline SHALL carry the time it was sent as a delay (XEP-0203).

#### Scenario: Channel off
- **WHEN** `objects` is off and an object named `Collar` sends the avatar an IM with `locked`
- **THEN** the message is recorded and the owners receive nothing

#### Scenario: Mode changed between two messages
- **WHEN** `Collar` sends `locked` in the mode `local`, `xmpp objects separate` is carried out, and `Collar` sends `unlocked`
- **THEN** the owners receive the first from `$local@<domain>` and the second from the object's own address

#### Scenario: Object chat is not an instant message
- **WHEN** `objects` is off and `Collar` says `ready` with `llOwnerSay`
- **THEN** the owners receive `Collar [owner]: ready` from `$local@<domain>` as before

### Requirement: Object instant messages in the mode local
In the objects mode `local`, an object's instant message SHALL be sent from `$local@<domain>`, among the local chat and in order with it, with the body made of the object's name as "Local chat contact" names an object, ` [im]: ` and the text. It SHALL be sent only while the `local` channel is on as well.

#### Scenario: Merged into local chat
- **WHEN** the mode is `local` and an object named `Collar` sends the avatar an IM with `locked`
- **THEN** each owner receives `Collar [im]: locked` from `$local@<domain>`

#### Scenario: Local chat off
- **WHEN** the mode is `local`, `local` is off and `objects` is on, and `Collar` sends an IM
- **THEN** the owners receive nothing

### Requirement: Object instant messages in the mode channel
In the objects mode `channel`, an object's instant message SHALL be sent from `$objects@<domain>` with the body made of the object's name, `: ` and the text, whether or not the `local` channel is on.

#### Scenario: One channel for all objects
- **WHEN** the mode is `channel`, and `Collar` sends `locked` and then `Vendor` sends `sold`
- **THEN** each owner receives `Collar: locked` and then `Vendor: sold`, both from `$objects@<domain>`

#### Scenario: Local chat off
- **WHEN** the mode is `channel` and `local` is off
- **THEN** an object's IM is still received from `$objects@<domain>`

### Requirement: Object instant messages in the mode separate
In the objects mode `separate`, an object's instant message SHALL be sent from the object's own address, `obj$<uuid>@<domain>` with the object's UUID in lower case with hyphens, with the text as body and the object's name as nickname (XEP-0172). One from an object whose UUID the simulator did not give SHALL be sent as the mode `channel` sends it.

#### Scenario: An address for each object
- **WHEN** the mode is `separate` and an object named `Collar` sends the avatar an IM with `locked`
- **THEN** each owner receives `locked` from `obj$<uuid>@<domain>` with the nickname `Collar`

#### Scenario: Object without a UUID
- **WHEN** the mode is `separate` and the simulator delivers an IM of `Collar` without the object's UUID
- **THEN** each owner receives `Collar: locked` from `$objects@<domain>`

### Requirement: Dialogs are sent to the owners
While the `dialogs` channel is on, every script dialog that begins to wait (see `script-dialogs`, "Dialogs that wait") SHALL be sent to every owner's bare address from `$dialogs@<domain>` as one message of type `chat`, as soon as it waits and in the order of the numbers. When the channel is switched on, the dialogs that wait at that moment SHALL be sent the same way. The bot SHALL send the grid nothing on account of this.

#### Scenario: Dialog arrives
- **WHEN** `dialogs` is on and `Vendor` sends the avatar a dialog that becomes dialog 6
- **THEN** each owner receives one message from `$dialogs@<domain>` for dialog 6, and nothing is sent to the grid

#### Scenario: Channel off
- **WHEN** `dialogs` was switched off and a dialog arrives
- **THEN** the dialog waits and `dialog list` shows it, and the owners receive nothing

#### Scenario: Switched on while dialogs wait
- **WHEN** dialogs 4 and 6 wait and `xmpp enable dialogs` is carried out
- **THEN** the owners receive the message of 4 and then that of 6

#### Scenario: Menu sent again
- **WHEN** dialog 6 of `Vendor` waits and `Vendor` sends its menu again on the same channel
- **THEN** the owners receive the message of dialog 7

### Requirement: Body of a dialog message
The body of a dialog's message SHALL have, on lines of their own: first `#`, the dialog's number, a space, the object's name, `, owned by ` and the owner's name, with `the group ` in front of a group's; then the dialog's text with its line ends; then, for a dialog with buttons, each button in the dialog's order as its number counted from 1, `. ` and its label, and for a text box the one line `(text box: answer with a dot and the text)`.

#### Scenario: Menu
- **WHEN** dialog 6 of `Vendor`, owned by Jane Doe, has the text `Pick a colour` and the buttons `Red`, `Green` and `Blue`
- **THEN** its body is the five lines `#6 Vendor, owned by Jane Doe`, `Pick a colour`, `1. Red`, `2. Green` and `3. Blue`

#### Scenario: Text box of a group's object
- **WHEN** dialog 8 is a text box of `Door`, owned by the group `Builders`, with the text `Code?`
- **THEN** its body is `#8 Door, owned by the group Builders`, `Code?` and `(text box: answer with a dot and the text)`

#### Scenario: Two buttons with one label
- **WHEN** a dialog has the buttons `-`, `Up` and `-`
- **THEN** its body numbers them `1. -`, `2. Up` and `3. -`

### Requirement: Form of an answer on the dialogs channel
A message with a body that an owner sends to `$dialogs@<domain>` SHALL be read, without the white space at its ends, as `[<dialog>:]<answer>`. `<dialog>` SHALL be a dialog's number in digits; without it and its colon the dialog SHALL be the waiting dialog read last. `<answer>` SHALL be a number in digits, or a dot followed by a text that may be empty. A body that starts with a dot SHALL be an answer without `<dialog>`. A body in no such form SHALL be refused with an error that gives the forms.

#### Scenario: A number alone
- **WHEN** dialogs 5 and 6 wait and an owner sends `2`
- **THEN** it is button 2 of dialog 6

#### Scenario: A dialog named
- **WHEN** an owner sends `5:2` in the same state
- **THEN** it is button 2 of dialog 5

#### Scenario: A label with a colon
- **WHEN** an owner sends `.5:2`
- **THEN** it is the label `5:2` for the waiting dialog read last

#### Scenario: A label for a named dialog
- **WHEN** an owner sends `5:.Red`
- **THEN** it is the label `Red` for dialog 5

#### Scenario: Not an answer
- **WHEN** an owner sends `Green`
- **THEN** nothing is sent to the grid, every dialog waits as before, and the owner receives an error giving the forms, the dot in front of a label among them

### Requirement: What an answer on the dialogs channel does
An answer SHALL be carried out as a command of `script-dialogs`, with `<which>` the number given or else `last`: `0` as `dialog ignore <which>`; a number n from 1 as `dialog answer <which> "" <n-1>`, the button the dialog's message numbered n; and a dot with a text as `dialog answer <which> <text>`. It SHALL have that command's effects, RLV rule and log lines, and SHALL be a command of the interface `xmpp`.

#### Scenario: Button by number
- **WHEN** dialog 6 waits with the buttons `Red`, `Green` and `Blue` and an owner sends `2`
- **THEN** the simulator is sent an answer with the place 1 and the label `Green`, and dialog 6 is closed as answered with `Green`

#### Scenario: Ignore
- **WHEN** an owner sends `0` in the same state
- **THEN** nothing is sent to the grid and dialog 6 is closed as ignored

#### Scenario: Button by label
- **WHEN** an owner sends `.Blue` in the same state
- **THEN** the answer sent has the place 2 and the label `Blue`

#### Scenario: Text box
- **WHEN** a text box waits as dialog 8 and an owner sends `.open sesame`
- **THEN** the answer sent has the label `open sesame`

#### Scenario: Empty text
- **WHEN** an owner sends `.` for that text box
- **THEN** an answer with an empty label is sent

#### Scenario: Channel 0 under sendchat
- **WHEN** a collar holds `sendchat`, dialog 9 is on channel 0 and an owner sends `9:1`
- **THEN** the answer is refused as `rslbot ctl dialog answer 9 "" 0` would be, and the owner receives that error

### Requirement: Reasons of a refused answer on the dialogs channel
An answer that the command it stands for would refuse SHALL be refused with that command's reason. Where the reason is about the buttons or about how to answer, it SHALL instead be given in the channel's terms: the buttons counted from 1, as the dialog's message numbers them, and the channel's forms in place of the command's. No reason SHALL count a button from 0 or name a form of the `dialog` command. Nothing SHALL be sent to the grid, and the dialog SHALL keep waiting.

#### Scenario: Number past the buttons
- **WHEN** dialog 6 has three buttons and an owner sends `4`
- **THEN** nothing is sent, dialog 6 still waits, and the owner receives the error saying that dialog 6 has 3 buttons and that there is no button 4

#### Scenario: Number for a text box
- **WHEN** a text box waits as dialog 8 and an owner sends `1`
- **THEN** nothing is sent and the owner receives the error saying that dialog 8 is a text box without buttons, to be answered with a dot and the text

#### Scenario: A dot alone for a menu
- **WHEN** dialog 6 has three buttons and an owner sends `.`
- **THEN** nothing is sent and the owner receives the error saying that only a text box takes the empty text, and that dialog 6 has 3 buttons

#### Scenario: Label that is no button
- **WHEN** dialog 6 has the buttons `Red`, `Green` and `Blue` and an owner sends `.green`
- **THEN** nothing is sent and the owner receives the command's error, naming `green` and the three buttons

#### Scenario: Dialog already answered
- **WHEN** dialog 6 was answered from the page and an owner sends `6:1`
- **THEN** nothing is sent and the owner receives the error saying that dialog 6 was answered

### Requirement: Refused answers on the dialogs channel
A message to `$dialogs@<domain>` that is refused, for its form or by the command it stands for, SHALL be answered with one message from `$dialogs@<domain>` to its sender, holding `error: ` followed by the reason. A message that is carried out SHALL get no answer of its own: the report of "Closed dialogs are reported" says what was done.

#### Scenario: Nothing waits
- **WHEN** no dialog waits and an owner sends `1`
- **THEN** the owner receives `error: ` followed by the text saying that no dialog waits

#### Scenario: Between logins
- **WHEN** the bot is waiting to log in again and an owner sends `.Yes`
- **THEN** the owner receives `error: ` followed by the text saying that the avatar is not connected

#### Scenario: Carried out
- **WHEN** an owner's `2` answers dialog 6 with `Green`
- **THEN** the owner receives the report of dialog 6 and no other message

### Requirement: Closed dialogs are reported
While the `dialogs` channel is on, every dialog that is closed, answered or ignored through whatever interface, SHALL be reported to every owner's bare address with one message from `$dialogs@<domain>`: `#`, the dialog's number, a space, the object's name, and `: answered with "` with what was sent and `"`, or `: ignored`. A dialog that is forgotten while it waits SHALL NOT be reported.

#### Scenario: Answered from the channel
- **WHEN** an owner's `2` answers dialog 6 of `Vendor` with `Green`
- **THEN** every owner receives `#6 Vendor: answered with "Green"` from `$dialogs@<domain>`

#### Scenario: Answered from elsewhere
- **WHEN** `rslbot ctl dialog answer 6 Red` is carried out
- **THEN** every owner receives `#6 Vendor: answered with "Red"`

#### Scenario: Ignored
- **WHEN** dialog 6 is ignored from the page
- **THEN** every owner receives `#6 Vendor: ignored`

#### Scenario: Replaced
- **WHEN** dialog 6 is forgotten because `Vendor` sent its menu again
- **THEN** the owners receive the message of dialog 7 and no report of dialog 6

#### Scenario: Session ends
- **WHEN** two dialogs wait and the session ends
- **THEN** the owners receive no report

### Requirement: Group addresses
Each group the avatar is in SHALL have the address `group$<name>@<domain>`, `<name>` being the group's name in lower case, escaped as XEP-0106 escapes. It SHALL have `group$<uuid>@<domain>` instead, with its UUID in lower case with hyphens, when another of the avatar's groups has the same name without regard to letter case, when the name is empty, is a UUID or starts or ends with a space, or when it has a character that is not a letter, a digit, a space or a printable ASCII character.

#### Scenario: Ordinary name
- **WHEN** the avatar is in `Builders`
- **THEN** the group's address is `group$builders@<domain>`

#### Scenario: Name with a space
- **WHEN** the avatar is in `Night Owls`
- **THEN** the group's address is `group$night\20owls@<domain>`

#### Scenario: Two groups with one name
- **WHEN** the avatar is in two groups named `Friends` and `friends`
- **THEN** each has the address `group$<uuid>@<domain>` with its own UUID, and `group$friends@<domain>` is the address of neither

#### Scenario: One of the two is left
- **WHEN** the avatar leaves one of those two groups
- **THEN** the other's address is `group$friends@<domain>` from then on

#### Scenario: Name that cannot be an address
- **WHEN** the avatar is in a group whose name has an emoji
- **THEN** the group's address is `group$<uuid>@<domain>`

### Requirement: Group messages are sent to the owners
While the `groups` channel is on, every group message the bot records (see `group-chat`), chat that was read, a line the bot said and a notice alike, SHALL be sent to every owner's bare address from the group's address as a message of type `chat`, as soon as it is recorded and in order, with the group's name as nickname (XEP-0172). A stored notice SHALL carry the time it was sent as a delay (XEP-0203).

#### Scenario: Someone speaks in a group
- **WHEN** `groups` is on, the avatar is in `Builders`, and Jane Doe, display name `Janey`, says `anyone around?` in its chat
- **THEN** each owner receives `Janey (Jane Doe): anyone around?` from `group$builders@<domain>` with the nickname `Builders`

#### Scenario: Channel off
- **WHEN** `groups` is off and a line of group chat and a notice arrive
- **THEN** both are recorded and the owners receive neither

#### Scenario: Line said from the control socket
- **WHEN** the avatar is `Russel Bot` and `rslbot ctl group chat Builders see you at eight` is carried out
- **THEN** the owners receive `Russel Bot: see you at eight` from `group$builders@<domain>`

#### Scenario: Stored notice
- **WHEN** the bot fetches a notice of `Builders` that was sent at 09:00 while the avatar was offline
- **THEN** the owners receive it from `group$builders@<domain>` marked as sent at 09:00

### Requirement: Group messages of a group the bot does not know
A group message of a group the bot does not know as one of the avatar's when the message is recorded, as a notice that comes before the grid has told the avatar's groups, SHALL be sent from `group$<uuid>@<domain>` with the group's UUID, and SHALL carry as nickname the group's name the message is recorded with, when it has one.

#### Scenario: Groups not told yet
- **WHEN** `groups` is on and a notice of `Builders` is recorded before the grid has told the avatar's groups
- **THEN** the owners receive it from `group$<uuid>@<domain>` with the UUID of `Builders`

### Requirement: Body of a group message
The body of a group chat line SHALL be written as "Local chat contact" writes a line of kind `say`: the speaker's name, `: ` and the text, and a `/me` text as the name followed by what comes after `/me`. The body of a notice SHALL be `[notice]`, then a space and the sender's name when the notice names one, then `: ` and the subject when it has one; after that line the notice's text; and, when it has an attachment, a last line `[attachment: <name>]`.

#### Scenario: Emote
- **WHEN** `bob Resident` says `/me waves` in a group's chat
- **THEN** the body is `bob Resident waves`

#### Scenario: Notice with an attachment
- **WHEN** Jane Doe sends a notice with the subject `Meeting`, the text `Tonight at eight` and the notecard `Agenda`
- **THEN** the body is the three lines `[notice] Jane Doe: Meeting`, `Tonight at eight` and `[attachment: Agenda]`

#### Scenario: Notice without a subject
- **WHEN** Jane Doe sends a notice with the text `Tonight` and no subject and no attachment
- **THEN** the body is the two lines `[notice] Jane Doe` and `Tonight`

### Requirement: Speaking in a group
A message with a body that an owner sends to a group's address SHALL be carried out as `group chat <group> <message>` (see `group-chat`) with the body as the message and, as `<group>`, the UUID of a `group$<uuid>` address and otherwise the name the local part stands for after undoing the XEP-0106 escapes. When the command would answer with an error, the owner's message SHALL be answered with an error stanza holding that text, and nothing SHALL be said.

#### Scenario: Owner speaks in a group
- **WHEN** `groups` is on and an owner sends `see you at eight` to `group$builders@<domain>`
- **THEN** the avatar says `see you at eight` in the chat of `Builders`, a `chat_out` group message is recorded, and the owners then receive that line from `group$builders@<domain>`

#### Scenario: Name with a space
- **WHEN** an owner sends `hello` to `group$night\20owls@<domain>`
- **THEN** `hello` is said in `Night Owls`

#### Scenario: By UUID
- **WHEN** the avatar is in two groups named `Friends` and an owner sends `hi` to the `group$<uuid>@<domain>` of one of them
- **THEN** `hi` is said in that group and not in the other

#### Scenario: Group the avatar is not in
- **WHEN** an owner sends `hi` to `group$dancers@<domain>` after the avatar left `Dancers`
- **THEN** the message is answered with an error naming `dancers` and nothing is said

#### Scenario: Name that became two groups
- **WHEN** the avatar is in two groups named `Friends` and an owner sends `hi` to `group$friends@<domain>`
- **THEN** the message is answered with the error that lists both UUIDs, and nothing is said in either

#### Scenario: Between logins
- **WHEN** an owner sends `hi` to `group$builders@<domain>` while the bot is waiting to log in again
- **THEN** the owner's client shows the message as failed with the reason, and nothing is said

#### Scenario: Typing notification
- **WHEN** an owner's client sends a chat state without a body to `group$builders@<domain>`
- **THEN** nothing is sent to the grid and nothing is answered
