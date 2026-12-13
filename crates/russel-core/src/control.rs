//! The control socket: a local socket on which a running bot takes one
//! command per connection, and the `ctl` subcommand that sends one. The
//! socket threads only pass requests to the main loop and write its answers.

use crate::autoreply::{parse_duration, DURATION_FORM};
use crate::event::Event;
use russel_protocol::escape::{escape, unescape};
use russel_protocol::udp::messages::Click;
use std::io::{self, ErrorKind, Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

/// Names the socket address for both the bot and `ctl`.
pub const ADDRESS_VARIABLE: &str = "RUSSELBOT_SOCK";
/// The socket file's name in the home directory.
#[cfg(unix)]
const DEFAULT_FILE: &str = "russelbot-ctl";
#[cfg(not(unix))]
const DEFAULT_TCP_ADDRESS: &str = "127.0.0.1:47115";

/// The longest request line, with its line ending.
const MAX_LINE: usize = 8192;
/// How long a client has to send its line.
const READ_LIMIT: Duration = Duration::from_secs(5);
/// How long a connection waits for the main loop's answer. A teleport may
/// take a minute to end one way or the other.
const ANSWER_LIMIT: Duration = Duration::from_secs(75);
/// How long `ctl` waits for the bot's answer.
const CLIENT_LIMIT: Duration = Duration::from_secs(90);
const MAX_CONNECTIONS: usize = 16;
/// How long a client turned away for that has to send its line.
const BUSY_READ_LIMIT: Duration = Duration::from_secs(1);

pub const CTL_USAGE: &str = "\
Usage: rslbot ctl
       rslbot ctl < FILE
       rslbot ctl say MESSAGE...
       rslbot ctl shout MESSAGE...
       rslbot ctl whisper MESSAGE...
       rslbot ctl im AVATAR MESSAGE...
       rslbot ctl im --type TYPE AVATAR MESSAGE...
       rslbot ctl stand | unsit
       rslbot ctl sit UUID | ground
       rslbot ctl tp X Y [Z] [REGION...]
       rslbot ctl tplm LANDMARK
       rslbot ctl requesttp AVATAR [MESSAGE...]
       rslbot ctl accept KIND [WHO]
       rslbot ctl accept group [WHO] [--pay SUM]
       rslbot ctl decline KIND [WHO]
       rslbot ctl decline group [WHO]
       rslbot ctl accepttp [AVATAR]
       rslbot ctl sendtp AVATAR [MESSAGE...]
       rslbot ctl touch UUID [--prim NAME] [--face N] [--at U,V]
       rslbot ctl scan [objects] [DISTANCE] [FILTER...]
       rslbot ctl scan avatars [DISTANCE]
       rslbot ctl friends
       rslbot ctl addfriend AVATAR [MESSAGE...]
       rslbot ctl profile AVATAR
       rslbot ctl group list | invitations
       rslbot ctl group activate GROUP | none
       rslbot ctl group invite GROUP AVATAR
       rslbot ctl group chat GROUP MESSAGE...
       rslbot ctl group info GROUP
       rslbot ctl group join UUID [--pay SUM]
       rslbot ctl group leave GROUP
       rslbot ctl dialog list [all]
       rslbot ctl dialog answer WHICH LABEL [INDEX]
       rslbot ctl dialog ignore WHICH
       rslbot ctl inventory [-a] [-n] [FOLDER]
       rslbot ctl attach ITEM [BODY PART...]
       rslbot ctl give AVATAR ITEM
       rslbot ctl wear ITEM
       rslbot ctl detach | unwear ITEM | BODY PART... | KIND
       rslbot ctl anim play | stop ITEM
       rslbot ctl sound ITEM
       rslbot ctl ding FILE SINK [SINK...]
       rslbot ctl persist [LOCATION] [SIT]
       rslbot ctl home
       rslbot ctl status
       rslbot ctl pay AMOUNT avatar AVATAR... [-d DESCRIPTION...]
       rslbot ctl pay AMOUNT object UUID
       rslbot ctl prices UUID
       rslbot ctl payees
       rslbot ctl perms autoaccept KIND all | WHO...
       rslbot ctl perms revoke KIND all | WHO...
       rslbot ctl perms status
       rslbot ctl perms waiting
       rslbot ctl rlv mode on | off | override
       rslbot ctl rlv persist follow | drop
       rslbot ctl rlv persist override none | sit | tp | sit tp
       rslbot ctl rlv status
       rslbot ctl rlv reset
       rslbot ctl rlv cmd COMMAND...
       rslbot ctl autoreply message TEXT...
       rslbot ctl autoreply pause DURATION
       rslbot ctl autoreply refresh | on | off | status
       rslbot ctl handler list
       rslbot ctl handler NAME event EVENT
       rslbot ctl handler NAME action COMMAND...
       rslbot ctl handler NAME action
       rslbot ctl handler NAME action - < FILE
       rslbot ctl handler NAME param
       rslbot ctl handler NAME param PARAM type TYPE
       rslbot ctl handler NAME param PARAM set | add | remove VALUE...
       rslbot ctl handler NAME param PARAM clear | show | delete
       rslbot ctl handler NAME filter add LEFT == | != RIGHT
       rslbot ctl handler NAME filter add LEFT in | not in LIST
       rslbot ctl handler NAME filter add LEFT < | <= | > | >= RIGHT
       rslbot ctl handler NAME filter add LEFT [not] contains|starts|ends RIGHT
       rslbot ctl handler NAME filter add LEFT is | is not null|empty|TYPE
       rslbot ctl handler NAME filter remove N
       rslbot ctl handler NAME filter clear
       rslbot ctl handler NAME pause period DURATION
       rslbot ctl handler NAME pause key VALUE...
       rslbot ctl handler NAME pause start [KEY...]
       rslbot ctl handler NAME pause reset
       rslbot ctl handler NAME pause on EVENT [KEY...]
       rslbot ctl handler NAME rate period DURATION
       rslbot ctl handler NAME rate limit NUMBER
       rslbot ctl handler NAME rate pace DURATION
       rslbot ctl handler NAME enable | disable | delete | show
       rslbot ctl global
       rslbot ctl global NAME type TYPE
       rslbot ctl global NAME set | add | remove VALUE...
       rslbot ctl global NAME clear | show | delete
       rslbot ctl xmpp enable | disable CHANNEL...
       rslbot ctl xmpp objects local | channel | separate
       rslbot ctl xmpp status
       rslbot ctl sub list
       rslbot ctl sub NAME [PARAM:TYPE...] BODY
       rslbot ctl sub NAME [PARAM:TYPE...]
       rslbot ctl sub NAME [PARAM:TYPE...] - < FILE
       rslbot ctl sub NAME show | delete
       rslbot ctl call NAME [ARG...]
       rslbot ctl NAME [ARG...]
       rslbot ctl if TEXT
       rslbot ctl for TEXT
       rslbot ctl shutdown
       rslbot ctl spawn COMMAND...

Sends a command to a running bot that has `socket = true` in its config.
Without a command, `rslbot ctl` asks for commands at the prompt `rslbot> `
in a terminal, and reads them from standard input otherwise, one per line
as the config's `startup` is: each command is sent when it is complete and its
answer printed. A word `#` followed by a blank starts a comment, to the end
of the line. `with WORDS...` opens a block in which a line that starts
with `.` stands for WORDS and the rest of the line, `..` for the words of
the two outer `with` blocks, and so on; `end` closes the innermost block,
`end with` and `end action` the innermost of their kind, and blocks still
open at the end of the input close there. `sleep DURATION` waits in
`rslbot ctl` itself. At the prompt each line is checked before it is sent
and a wrong one is offered again; `help` lists the commands, and `exit`,
`quit`, `end` with no block open and Ctrl-D leave. From standard input the
first line that is wrong or refused stops `rslbot ctl` with status 1.
`handler NAME action`, `sub NAME [PARAM:TYPE...]`, `if CONDITION` and
`for NAME in VALUE` open blocks that are sent as one command at the line
that closes them; a first
word that is no command is a call where the bot has a sub of that name.

`sub NAME [PARAM:TYPE...]` with no body asks for it as `handler NAME
action` does, and with `-` reads it from standard input. `call NAME` (or
`NAME`) carries the sub out as your commands, `if TEXT` the lines of an
`if` block, the condition first, and `for TEXT` those of a `for` block,
`NAME in VALUE` first; they are answered when they have ended, however
long that takes, and `spawn call NAME` answers at once. `local NAME type
TYPE` declares a local of a block, read as `$locals.NAME`, and `return`
ends the block; at the prompt both stand only inside a block.

`say` speaks in local chat; MESSAGE is read as a viewer's chat bar reads it,
so `/1 hello` goes to channel 1. `im` sends an instant message. AVATAR is
one argument: \"First Last\", first.last, a single word or a UUID. `--type`
in front of AVATAR says how it goes out: `regular` as a plain instant
message, `autoresponse` as an automatic response, as a viewer in Do Not
Disturb mode answers, and `default` as an `im` without it does: plain,
and automatic in the action of a handler.

`stand`, `sit`, `tp`, `tplm`, `requesttp` and `accept tp` move the avatar,
and the bot then leaves it where it is until `persist` or `home`. `tp`
without REGION stays in the current region, and without Z keeps the current
height. `tplm` teleports to where a landmark of the inventory points;
LANDMARK is one argument, a path or a UUID as ITEM is.
`requesttp` asks AVATAR to teleport the bot to them; `sendtp` offers AVATAR
a teleport to the bot. `touch` clicks an object; the UUID of an inventory
item that is attached to the avatar clicks that attachment. The click lands
in the middle of face 0 of the prim, or on the face N (0 to 8) and at the
point U,V on it, across and up, each from 0 to 1. `status` shows
where the avatar is and what it sits on; `shutdown` logs out and stops the bot.

`scan` (or `scan objects`) lists the objects within DISTANCE metres of the
avatar, nearest first: one line each with the UUID, the distance, flags,
the owner's UUID and name, the name and the description, separated by
tabs, with `?` for what the simulator has not told. DISTANCE is a number of
metres or `shout` (100), `chat` (20) or `whisper` (10). Without DISTANCE it
lists as far as the bot looks for objects; a larger one makes it look that
far until the avatar leaves the region. FILTERs: `-n TEXT` (`--name`) and
`-d TEXT` (`--desc`) for a part of the name or the description; `-o WHO`
(`--owner`) for the objects of an AVATAR or of a group given by its UUID;
`-s` (`--scripted`), `-t` (`--touch`), `-p` (`--physical`), `--temporary`
and `--phantom` for prims the simulator flags so; `-a` (`--attachments`) to
list what avatars wear as well, and `-c` (`--children`) the child prims of
linksets; `--of UUID` for the prims directly under one thing only, the
child prims of an object or what an avatar wears, with the UUID of an
attached inventory item standing for that attachment; `--position` to add
each object's position in the region, X,Y,Z in whole metres, as a field
after the distance. `scan avatars` lists the
other avatars in the region, or those within DISTANCE: UUID, distance,
position, name and display name.

`friends` lists the avatar's friends: UUID, `online`, `offline` or `?` (a
friend that does not show it), name and display name. `profile` prints the
profile of AVATAR as `name: value` lines.

`group list` lists the avatar's groups: UUID, flags (`active`, `invite`,
`notices`) and name. GROUP is one argument: a UUID, or the name of one of
the avatar's groups in any letter case; when two have that name, give the
UUID. `group activate` makes GROUP the one whose tag the avatar wears.
`group invite` invites AVATAR into GROUP; the grid does not say whether
the invitation arrived. `group chat` says a line in GROUP's chat, and
`group info` prints a group's profile, of any group by its UUID. `group
join` joins an open group by its UUID; one that costs L$ is joined only
with `--pay` and a SUM not below the fee, and only as `pay` may pay. `group
leave` leaves GROUP; joining it again may take an invitation or a fee.
`group invitations` lists the invitations that wait.

`dialog list` lists the dialogs scripts have shown the avatar and that
wait: number, state, kind (`buttons` or `text`), the object's UUID, the
chat channel, the owner's UUID, `avatar` or `group`, the owner's name, the
object's name, the text, what was sent, and then the buttons; `dialog list
all` lists the last 100 that were answered or ignored as well. `dialog
answer` presses the button LABEL of the dialog WHICH, or sends LABEL as
the text of a text box; with an empty LABEL and INDEX it presses the
button at that place, counted from 0. `dialog ignore` closes a dialog
without an answer. WHICH is one argument: the dialog's number, `last`,
OBJECT-UUID:CHANNEL, the UUID of the object or of its owner, or the
owner's name.

`accept` accepts a request that waits because the bot did not accept it by
itself. KIND is what was asked: `tp` (a teleport offer), `tprequest` (an
avatar asks to be teleported to the bot, and accepting offers that),
`inventory` (an inventory offer), `friend` (a friendship offer), what a
script asked permission for: `anim`, `attach`, `controls`, `camera`,
`experience` (to take part in an experience), or `group` (an invitation).
Without WHO the request received last is accepted, with WHO the last one
from that avatar, that object, or an object of that avatar. WHO is one
argument, an avatar as above, an object's or an experience's UUID, or `#`
and a request's number as `perms waiting` lists it, which a shell needs
quoted: '#7'. A script that asked for several permissions is granted all of
them. `decline` turns such a request down as a viewer's user does, and
forgets it. `accept group` and `decline group` take the one
invitation WHO names: its group by name or UUID, or its inviter; when WHO
names more than one, or is left out while several wait, they list them.
`accepttp [AVATAR]` is the older name of `accept tp [AVATAR]` and is
deprecated.

`perms autoaccept` and `perms revoke` change which requests of a KIND the
bot accepts by itself: `all`, or the avatars and objects named. An avatar
stands for its objects too. While everyone is accepted, revoking a WHO
makes it an exception. `perms status` prints what is accepted for each
kind, and the requests that wait. These changes are not saved; the config's
startup script (`startup`) is where the rules a bot starts with are written.

`persist` tells the bot what to hold from now on: it returns to LOCATION
when the avatar ends up in another region, and keeps it seated as SIT says.
LOCATION is REGION/X/Y/Z as one argument, such as \"Blue Lagoon/128/128/25\".
SIT is an object's UUID, `ground`, `stand` (stand up) or `unchanged` (leave
sitting and standing alone). Either can also be `cur` (where the avatar is
and what it sits on now; the default), `cfg` (what the config says), `last`
(what was last persisted) or `last_cmd` (where the last `tp` went, what the
last `sit` named). `home` is `persist last last`.

`pay` pays AMOUNT L$ to an avatar, or to an object nearby, as a viewer's
Pay does; an object takes only an amount it offers. `-d` (`--desc`) adds a
description of up to 127 bytes to a payment to an avatar; while RLV holds
back instant messages to the avatar, it is paid without one. `prices`
prints what an object offers: its name, its owner, its quick-pay amounts
and whether it takes other amounts. `payees` lists the avatars of the
config's whitelist and unlimited list. These three work only with a
`[payments]` table in the config, and only through an interface its
`perms` names: `ctl` for this socket and the config's `startup`, `xmpp`
and `web` for the others. A payment is answered once the grid confirms or
refuses it; one the grid has not confirmed within 15 seconds counts as
paid against the limit. Do not pay it again before `status` shows whether
the balance went down.

`inventory` lists what is under FOLDER, or all of My Inventory: one line
per entry with its UUID, type, attach or wear point, `attached` or `-`, and
path, separated by tabs. `-n` (`--no-recurse`) lists the folder's direct
children only, `-a` (`--attached`) only what is attached to the avatar now.
ITEM and FOLDER are one argument: a UUID as `inventory` prints it, or a
path from the top of My Inventory such as \"Objects/Bot gear/Radio\". In a
path, `\\/` is a `/` inside a name and `\\\\` a backslash; a `/` in front makes
a path of what would otherwise be read as an option, a UUID or a body part.

`attach` attaches an object to BODY PART (`Left Hand`, `HUD Center`, or a
number), or without one to the point it was last on. `wear` does the same
for an object, and puts on clothing or a body part (shape, skin, hair,
eyes) where the grid makes the avatar's appearance (Second Life). `detach`
takes off an item, everything on a body part, or all clothing of a KIND
(`shirt`, `pants`, ...). `anim play` and `anim stop` start and stop an
animation from the inventory, and `sound` plays a sound from it once. None
of these moves the avatar.

`ding` plays FILE, a file of the config's `sounds_dir` ending in `.wav`,
`.ogg` or `.oga`, once on each SINK: `local` on the default audio device of
the bot's machine, `web` in the open pages of the web interface. It needs
no grid.

`rlv mode` switches RLV on and off: while it is on, the bot reads the `@`
commands that objects the avatar owns say to their owner, answers their
queries, carries out forced sits, stands, teleports and detaches, and holds
itself and these commands to the restrictions the objects set. `rlv mode
override` lets the next command through whatever the restrictions say, and
RLV is on again after it. `rlv mode off` keeps the restrictions and applies
none; `rlv reset` clears them all. `rlv persist` says what a forced movement
does to the place the bot holds: `drop` makes it stop holding, `follow`
makes the result the place it holds. `rlv persist override` names what the
bot does by itself whatever the restrictions say: `tp` its teleports to the
place it holds, `sit` its sits there, `none` neither. `rlv status` prints
all of this and the restrictions. `rlv cmd` carries out RLV commands as if
an object had sent them, such as `rlv cmd @versionnum=5` or
`rlv cmd @tpto:Blue Lagoon/128/128/25=force`, and prints what became of
each; its restrictions are its own, apart from every object's, and it is
refused while RLV is off. None of the switches is saved; the config's startup
script sets them at every start.

`autoreply message` sets the text the bot answers an avatar's instant
message with, and switches autoreply on. After answering an avatar, or
after `im` to it, the bot does not answer it again for the pause, which
`autoreply pause` sets: `90s`, `30m`, `2h`, `1h30m`, or `0` to answer every
message. `autoreply refresh` forgets every avatar's pause; `autoreply on`
and `off` switch it on with the text it has and off; `autoreply status`
prints all of this. None of it is saved; the config's startup script sets
it at every start. `autoreply` is a short form: it makes the handler
`autoreply` and steers it, and `handler` commands can change that handler.

`handler` sets up event handlers: what the bot does by itself when
something happens. `handler NAME event EVENT` makes the handler NAME,
disabled, for an event: `im:avatar`, `im:object` or `im:system` (an instant
message of an avatar, of a script, of the grid; `im` for all three),
`chat:whisper`, `chat:say`, `chat:shout`, `chat:region`, `chat:owner`,
`chat:direct` or `chat:debug` (a line of local chat the avatar heard, by
its kind; `chat` for all seven; never a line the avatar said itself, nor
one RLV hides from it), `sent:im` (an instant message the bot sent) or
`sent:chat` (a line of chat it said on command; `sent` for both),
`moved:tp`, `moved:sit` or `moved:stand` (a command that moves the
avatar was handed to the simulator, whoever gave it; `moved` for all
three), `placement` (the placement mode or what the bot holds changed),
`placed` (the avatar is in
the place the bot holds), or a request that begins to wait: `request:tp`,
`request:tprequest`, `request:friend`, `request:inventory`,
`request:group`, `request:script` or `request:experience` (`request` for
all seven). `action` sets what it does:
one command, or several as the lines of one quoted argument, of which a
line that starts with `try` may be refused without ending the action.
`handler NAME action` alone asks for the body one line at a time, with
the prompt `> `, checks each line as it is entered, and sends the body at
the line `end` (or `end action`); `cancel`, Ctrl-C and Ctrl-D give it up.
A line `handler OTHER action` in it opens a block, the action of OTHER,
with one `>` more, up to its own `end`. `handler NAME action -` reads the
whole body from standard input, with no `end`. An
action may use `im`; `say`, `shout` and `whisper`, where only the first
word of `say`, when it is written out, is read for a channel or a volume,
as in `say /5 open`, and `//` is refused; `accept $ev` and `decline $ev`
in a handler for a
request, which answer that request and never pay a fee; every form of
`handler NAME` that changes a handler, on any handler, blocks among them,
with `handler NAME param PARAM` and `pause start` taking `$` values, as in
`handler this param seen add $ev.sender`; and `global NAME` with `set`,
`add`, `remove` or `clear`, whose values may be `$` values. In such a
`handler` command `this` stands for the handler whose action it is and
`parent` for the handler that one
depends on; outside an action neither names a handler, and no handler is
named either. A
handler for a `sent` event neither sends nor says anything, and one for
a `moved` event moves nothing. In
an action, a test and a
pause key, `$ev.FIELD` stands for a value of the event, such as
`$ev.sender` and `$ev.text`, `$me` for the bot's own avatar, with
`$me.uuid`, `$me.name` and `$me.display_name`, which it knows from its
first login on, `$me.state` (`region`, `position`, `raw`, `sitting`,
`seat`) and `$me.online`, `$params.PARAM` for a parameter of the handler,
`$parent.params.PARAM` for one of the handler it depends on and
`$globals.NAME` for a global variable (see `global`).
`param PARAM type TYPE` makes a parameter, and the other forms of
`global` change it; `param` alone lists them. A
value is one argument whatever it holds, and its type has to be the one
the command takes. `filter add` adds a test every event has to pass, such as
`$ev.offline == false`, `$ev.sender != jane.doe` or `$ev.sender != $me`.
`LEFT in LIST` holds
when the value is in a list, and `LEFT not in LIST` when it is not: LIST
is a parameter or a global that is a list or a set, such as
`$params.trusted`, `$friends` (the avatar's friends) or `$groups`
(the groups it is in). `<`, `<=`, `>` and `>=` compare two values of one
type that has an order, an `int`, a `float`, an `amount`, a `channel`, a
`duration` or a `time`, as in `$ev.fee > 100` and
`$me.state.position.z > 100`. `contains`,
`starts` and `ends`, each alone or
after `not`, test a text letter for letter, as in
`$ev.text starts \"!help\"`; anyone can send such a text, so a test on the
sender belongs beside it. A test on a value that is absent does not hold.
`filter remove` takes
the number `show` gives a test. `pause period` is how long the handler
does not act again after it has acted, and `pause key` the values that
have a pause each, such as `$ev.sender`; `pause start` starts a pause by
hand, with an avatar as its UUID, and `pause reset` forgets them all.
`rate period` and `rate limit` say how often the handler may act: 50
times in `1m` unless set; one more disables it until `enable`. `enable`
checks the handler and switches it on, `disable` switches it off and
keeps everything, `delete` removes it with its parameters. `event`,
`action`, `filter` and `pause key` change a disabled handler only. A
handler named `A:B` depends on `A` and acts only while both are enabled;
`pause on` makes one for EVENT that starts NAME's pause, so that
`handler greet pause on sent:im $ev.to` starts the pause of an avatar the
bot has written to. `handler list` lists the handlers and `show` prints
one. A shell needs the `$` quoted: 'handler greet action im $ev.sender hi'.
None of it is saved; the config's startup script sets it at every start.

`global` keeps the global variables, which every handler reads as
`$globals.NAME`; a handler's parameters take the same forms after
`handler NAME param PARAM`. `global NAME type TYPE` makes the variable
NAME: a `string`, `int`, `float`, `bool`, `uuid`, `duration`, `amount`, an
enum such as `RequestKind`, an `Avatar`, `Object`, `Group`, `Experience`,
a `Vector` (three numbers), or `list<T>` or `set<T>` of any of these but a
`Vector`, quoted for a shell: 'set<Avatar>'. A set holds a value once, a
list as many times as it was added. `set` gives the value, `add` adds
values to a list or a set, read as its type: an avatar as a UUID or a
name, which is not looked up, an object, a group and an experience as a
UUID. `remove` takes values out, `clear` all of them, `show` prints the
variable, `delete` removes it, and `global` alone lists them. The type
changes only while the variable holds nothing, and a variable an enabled
handler reads or writes is neither deleted nor given another type. An
action keeps an avatar, an object, a group and an experience of an event
by its UUID. No variable is saved; the config's startup script makes them
at every start.

`xmpp enable` and `xmpp disable` switch channels of the XMPP gateway on and
off: `control` (commands, at `$control@...`), `local` (local chat, at
`$local@...`), `dialogs` (script dialogs, at `$dialogs@...`), `objects` (the
instant messages of objects) and `groups` (an address for each of the
avatar's groups, `group$NAME@...`). A channel that is off shows as offline
and passes nothing on. `xmpp objects` says where the instant messages of
objects go: `local` among the local chat, `channel` to the one contact
`$objects@...`, `separate` to a contact for each object, `obj$UUID@...`.
`xmpp status` prints the channels with their addresses. The bot starts with
all but `groups` on and the mode `local`. None of it is saved; the config's
startup script sets it at every start.

`sub NAME PARAM:TYPE... BODY` keeps a sub, a body of commands with typed
parameters, until the bot stops; without BODY, or with `-`, the body is
asked for or read from standard input, as for `handler NAME action`, and
at the prompt the lines up to `end sub` are its body. `call
NAME ARG...` carries it out with one argument for each parameter, as the
operator's commands, and prints their answers; `call` may be left out
where no command has the name. `if CONDITION` at the prompt opens a
block of branches, `elif CONDITION`, `else` and `end if`, with conditions
written as a filter expression of a handler; it reads `$globals`, `$me`
and the lists the bot keeps, and carries out the commands of the first
branch whose condition holds. On the control socket `if TEXT` takes the
block's lines as one argument, its first line the condition. `for NAME in
VALUE` opens a block whose lines are carried out once for each element of
VALUE, a list, a set or a list the bot keeps, with the element in
`$locals.NAME`, up to `end for`; on the control socket `for TEXT` takes the
lines as one argument, `NAME in VALUE` first. `local NAME type TYPE` in a
block declares a local that lives until the block ends, changed with the
forms of `global` and read as `$locals.NAME`; `return` ends the block.
`call`, a sub by its name, `if` and `for` are waited for as long as they
take.

`spawn` in front of any of these commands carries it out as it is carried
out without `spawn`, and does not wait for its end: a command that is
answered at once, because it waits for nothing from the grid, is answered
as it is without `spawn`; any other is answered `spawned` and goes on by
itself, and a refusal that comes later is in the operator log only.

The same commands, without `rslbot ctl` in front, are the lines of the
config's startup script (`startup`), which the bot carries out when it
starts. The socket address is taken from the environment variable
RUSSELBOT_SOCK when it is set.";

#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// Local chat, still to be read the way a chat bar reads it.
    Say(String),
    /// Local chat, shouted as it is.
    Shout(String),
    /// Local chat, whispered as it is.
    Whisper(String),
    /// Local chat an action of a handler says: on this channel, at this
    /// volume (0 whisper, 1 say, 2 shout), the text as it is. No
    /// interface sends it: `decode` reads no line as this.
    Chat {
        channel: i32,
        volume: u8,
        text: String,
    },
    Im {
        to: String,
        text: String,
        /// `--type TYPE`: how the message goes out.
        kind: ImType,
    },
    Stand,
    /// A UUID or `ground`, still to be read.
    Sit(String),
    /// `x y [z] [region words]`, still to be read.
    Tp(Vec<String>),
    AskTp {
        to: String,
        message: String,
    },
    /// `accept KIND [WHO]`, both still to be read. `accepttp [AVATAR]` is
    /// `accept tp [AVATAR]`.
    Accept {
        kind: String,
        who: Option<String>,
        /// `--pay SUM`, for an invitation with a fee.
        pay: Option<u32>,
        /// The kinds of a script's request to grant, and no other: what
        /// `accept $ev KIND...` of an action names. No text form gives it.
        only: Option<Vec<crate::perms::Kind>>,
    },
    /// `decline KIND [WHO]`, both still to be read; `decline group [WHO]`
    /// names an invitation as `accept group` does.
    Decline {
        kind: String,
        who: Option<String>,
    },
    /// `addfriend AVATAR [MESSAGE...]`.
    AddFriend {
        to: String,
        message: String,
    },
    Group(GroupRequest),
    Dialog(DialogRequest),
    SendTp {
        to: String,
        message: String,
    },
    /// A landmark of the inventory, as a path or a UUID, still to be read.
    Tplm(String),
    /// A UUID, still to be read.
    /// `touch UUID [--prim NAME] [--face N] [--at U,V]`: the object,
    /// still to be read, and where the click lands.
    Touch(String, Aim),
    /// `[objects] [DISTANCE] [FILTER...]` or `avatars [DISTANCE]`, still
    /// to be read.
    Scan(Vec<String>),
    Friends,
    /// An avatar, still to be read.
    Profile(String),
    /// `[-a] [-n] [folder]`, still to be read.
    Inventory(Vec<String>),
    /// An inventory item and, when given, the words of a body part.
    Attach {
        item: String,
        part: Option<String>,
    },
    /// An inventory item, still to be read.
    Wear(String),
    /// `give AVATAR ITEM`: an avatar and an inventory item, both still to
    /// be read.
    Give {
        to: String,
        item: String,
    },
    /// An inventory item, a body part or a kind of clothing, still to be
    /// read. `unwear` is the same request.
    Detach(String),
    /// `anim play` or `anim stop` and an inventory item.
    Anim {
        stop: bool,
        item: String,
    },
    /// An inventory item, still to be read.
    Sound(String),
    /// A file of the sounds directory, still to be checked, and where to
    /// play it: each sink once, in the order first given.
    Ding {
        file: String,
        sinks: Vec<crate::ding::Sink>,
    },
    /// A location and a sit state, still to be read; what is left out
    /// stands for `cur`.
    Persist {
        location: Option<String>,
        sit: Option<String>,
    },
    Home,
    Status,
    /// A payment, read in full: the amount is a number of L$ the grid
    /// takes, the payee one of its two forms.
    Pay {
        amount: u32,
        payee: PayTo,
        /// The description sent with a payment to an avatar.
        description: Option<String>,
    },
    /// An object's UUID, still to be read.
    Prices(String),
    Payees,
    Rlv(RlvRequest),
    Perms(PermsRequest),
    Autoreply(AutoreplyRequest),
    Handler(HandlerRequest),
    Global(GlobalRequest),
    Xmpp(XmppRequest),
    Shutdown,
    /// `sleep DURATION`: a wait of the startup script or of an action,
    /// which is no command of an interface.
    Sleep(Duration),
    /// `spawn COMMAND...`: the command, carried out without its answer
    /// being waited for.
    Spawn(Box<Request>),
    /// `sub list`, `sub NAME show`, `sub NAME delete` and the definition
    /// of a sub.
    Sub(SubRequest),
    /// `call NAME ARG...`, or `NAME ARG...` where NAME is no command and
    /// may be a sub's: `explicit` says whether `call` was written. Whoever
    /// knows the subs settles a call without it.
    Call {
        name: String,
        args: Vec<String>,
        explicit: bool,
    },
    /// `if TEXT`: an `if` block, its condition the first line of TEXT and
    /// the lines of its branches after it.
    If(String),
    /// `for TEXT`: a `for` block, `NAME in VALUE` the first line of TEXT
    /// and the lines of its body after it.
    For(String),
    /// `local NAME FORM`: a local of the startup script, which only the
    /// script declares outside a block.
    Local {
        name: String,
        form: VarForm,
    },
}

/// The `sub` commands.
#[derive(Debug, Clone, PartialEq)]
pub enum SubRequest {
    List,
    Show(String),
    Delete(String),
    /// `sub NAME PARAM... BODY`: the parameters as they are written,
    /// `NAME:TYPE`, and the body's lines.
    Define {
        name: String,
        params: Vec<String>,
        body: String,
    },
}

impl Request {
    /// Whether the bot answers the command when what it began has ended,
    /// however long that takes: a call of a sub and an `if` block, which
    /// nobody waits for with a time limit.
    pub fn answered_later(&self) -> bool {
        matches!(self, Request::Call { .. } | Request::If(_) | Request::For(_))
    }
}

impl SubRequest {
    /// Whether the command changes anything, for the operator log.
    pub fn changes(&self) -> bool {
        matches!(self, SubRequest::Delete(_) | SubRequest::Define { .. })
    }
}

/// The words that are commands of the bot, which no sub is named.
pub const COMMANDS: &[&str] = &[
    "accept",
    "accepttp",
    "addfriend",
    "anim",
    "attach",
    "autoreply",
    "call",
    "decline",
    "detach",
    "dialog",
    "ding",
    "for",
    "friends",
    "give",
    "global",
    "group",
    "handler",
    "home",
    "if",
    "im",
    "inventory",
    "list",
    "local",
    "pay",
    "payees",
    "perms",
    "persist",
    "prices",
    "profile",
    "quit",
    "requesttp",
    "return",
    "rlv",
    "say",
    "scan",
    "sendtp",
    "shout",
    "shutdown",
    "sit",
    "sleep",
    "sound",
    "spawn",
    "stand",
    "status",
    "sub",
    "touch",
    "tp",
    "tplm",
    "unsit",
    "unwear",
    "wear",
    "whisper",
    "xmpp",
];

/// The words of blocks and actions, which no sub is named either.
const BLOCK_WORDS: &[&str] = &["elif", "else", "end", "with", "try", "this", "parent", "chat", "locals"];

/// The longest name of a sub.
pub const MAX_SUB_NAME: usize = 32;

/// Checks the name of a sub: 1 to 32 letters, digits, `_` and `-`, and
/// no command's or block word's.
pub fn check_sub_name(name: &str) -> Result<(), String> {
    let made = (1..=MAX_SUB_NAME).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if !made {
        return Err(format!(
            "`{name}` cannot be a sub's name: a name is 1 to {MAX_SUB_NAME} letters, digits, `_` and `-`"
        ));
    }
    if COMMANDS.contains(&name) {
        return Err(format!("`{name}` is a command, and no sub is named as a command is"));
    }
    if BLOCK_WORDS.contains(&name) {
        return Err(format!("`{name}` is a word of blocks and actions, and no sub is named so"));
    }
    Ok(())
}

/// Where the line `words` would be a call written without `call`: the
/// place of its first word, after `try` and `spawn`, which is no command
/// and may name a sub.
pub fn bare_call(words: &[String]) -> Option<usize> {
    let at = words.iter().position(|word| word != "try" && word != "spawn")?;
    let word = words[at].as_str();
    (!COMMANDS.contains(&word) && check_sub_name(word).is_ok()).then_some(at)
}

/// The error for a word that is no command and no sub's name the bot
/// has.
pub fn unknown_command(word: &str) -> String {
    format!(
        "unknown command `{word}`: no command and no sub has that name; `call NAME ARG...` calls a sub, and \
         `sub list` lists the subs"
    )
}

impl Request {
    /// The command as the operator log names it.
    pub fn name(&self) -> &'static str {
        match self {
            Request::Say(_) => "say",
            Request::Shout(_) => "shout",
            Request::Whisper(_) => "whisper",
            // Named as the command that says the same.
            Request::Chat { volume: 0, .. } => "whisper",
            Request::Chat { volume: 2, .. } => "shout",
            Request::Chat { .. } => "say",
            Request::Im { .. } => "im",
            Request::Stand => "stand",
            Request::Sit(_) => "sit",
            Request::Tp(_) => "tp",
            Request::AskTp { .. } => "requesttp",
            Request::Accept { .. } => "accept",
            Request::Decline { .. } => "decline",
            Request::AddFriend { .. } => "addfriend",
            Request::Group(group) => group.name(),
            Request::Dialog(dialog) => dialog.name(),
            Request::Perms(_) => "perms",
            Request::Autoreply(_) => "autoreply",
            Request::Handler(_) => "handler",
            Request::Global(_) => "global",
            Request::Xmpp(_) => "xmpp",
            Request::SendTp { .. } => "sendtp",
            Request::Tplm(_) => "tplm",
            Request::Touch(..) => "touch",
            Request::Scan(_) => "scan",
            Request::Friends => "friends",
            Request::Profile(_) => "profile",
            Request::Persist { .. } => "persist",
            Request::Home => "home",
            Request::Status => "status",
            Request::Pay { .. } => "pay",
            Request::Prices(_) => "prices",
            Request::Payees => "payees",
            Request::Rlv(_) => "rlv",
            Request::Shutdown => "shutdown",
            Request::Sleep(_) => "sleep",
            Request::Spawn(_) => "spawn",
            Request::Sub(_) => "sub",
            Request::Call { .. } => "call",
            Request::If(_) => "if",
            Request::For(_) => "for",
            Request::Local { .. } => "local",
            Request::Inventory(_) => "inventory",
            Request::Attach { .. } => "attach",
            Request::Wear(_) => "wear",
            Request::Give { .. } => "give",
            Request::Detach(_) => "detach",
            Request::Anim { stop: false, .. } => "anim play",
            Request::Anim { stop: true, .. } => "anim stop",
            Request::Sound(_) => "sound",
            Request::Ding { .. } => "ding",
        }
    }
}

/// The `group` commands, with their arguments as far as they can be read
/// without the avatar's groups.
#[derive(Debug, Clone, PartialEq)]
pub enum GroupRequest {
    List,
    /// A group, or `none`.
    Activate(String),
    Invite {
        group: String,
        avatar: String,
    },
    Chat {
        group: String,
        text: String,
    },
    Info(String),
    Join {
        group: uuid::Uuid,
        pay: Option<u32>,
    },
    Leave(String),
    Invitations,
}

impl GroupRequest {
    pub fn name(&self) -> &'static str {
        match self {
            GroupRequest::List => "group list",
            GroupRequest::Activate(_) => "group activate",
            GroupRequest::Invite { .. } => "group invite",
            GroupRequest::Chat { .. } => "group chat",
            GroupRequest::Info(_) => "group info",
            GroupRequest::Join { .. } => "group join",
            GroupRequest::Leave(_) => "group leave",
            GroupRequest::Invitations => "group invitations",
        }
    }
}

/// The `dialog` commands, with `<which>` still to be read.
#[derive(Debug, Clone, PartialEq)]
pub enum DialogRequest {
    /// The dialogs that wait, and with `all` the closed ones too.
    List {
        all: bool,
    },
    Answer {
        which: String,
        /// A button's label or a text box's text; may be empty.
        label: String,
        /// A button's place, counted from 0, still to be read.
        index: Option<String>,
    },
    Ignore(String),
    /// An answer from the XMPP dialogs contact: a button by its number
    /// counted from 1, or a text. No command line is read as this.
    Reply {
        which: String,
        reply: crate::dialogs::Reply,
    },
}

impl DialogRequest {
    pub fn name(&self) -> &'static str {
        match self {
            DialogRequest::List { .. } => "dialog list",
            DialogRequest::Answer { .. } | DialogRequest::Reply { .. } => "dialog answer",
            DialogRequest::Ignore(_) => "dialog ignore",
        }
    }
}

/// The forms of `dialog`, for its errors.
const DIALOG_FORMS: &str = "`dialog list [all]`, `dialog answer WHICH LABEL [INDEX]` (`dialog answer WHICH \"\" INDEX` \
                            presses the button at a place, counted from 0) or `dialog ignore WHICH`";

/// The forms of `group`, for its errors.
const GROUP_FORMS: &str = "`group list`, `group activate GROUP|none`, `group invite GROUP AVATAR`, \
                           `group chat GROUP MESSAGE...`, `group info GROUP`, `group join UUID [--pay SUM]`, \
                           `group leave GROUP` or `group invitations`";

/// Reads the sum of `--pay`: digits only, from 0 to the most the grid
/// takes.
pub fn parse_sum(text: &str) -> Result<u32, String> {
    let max = crate::payments::MAX_AMOUNT;
    let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    match text.parse::<u32>() {
        Ok(sum) if digits && sum <= max => Ok(sum),
        _ => Err(format!("the sum \"{text}\" of `--pay` is not a whole number of L$ from 0 to {max}")),
    }
}

/// Takes `--pay SUM` out of `args`, wherever it is.
fn take_pay(command: &str, args: &mut Vec<String>) -> Result<Option<u32>, String> {
    let Some(at) = args.iter().position(|arg| arg == "--pay") else {
        return Ok(None);
    };
    if at + 1 >= args.len() {
        return Err(format!("`{command}`: `--pay` needs the sum of L$ after it"));
    }
    let sum = parse_sum(&args[at + 1]).map_err(|e| format!("`{command}`: {e}"))?;
    args.drain(at..at + 2);
    if args.iter().any(|arg| arg == "--pay") {
        return Err(format!("`{command}`: `--pay` is given once"));
    }
    Ok(Some(sum))
}

/// Whom `pay` pays.
#[derive(Debug, Clone, PartialEq)]
pub enum PayTo {
    /// An avatar, still to be read as `im` reads one.
    Avatar(String),
    Object(uuid::Uuid),
}

/// The two forms of `pay`, for its errors.
pub const PAY_FORMS: &str = "`pay AMOUNT avatar AVATAR [-d DESCRIPTION]` or `pay AMOUNT object UUID`";

/// The longest description of a payment, in bytes, as a viewer takes one.
pub const MAX_DESCRIPTION: usize = 127;

/// Reads the description of a payment.
pub fn check_description(text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("`pay`: `-d` needs a description after it".to_string());
    }
    if text.contains(['\n', '\r']) {
        return Err("`pay`: a description is one line".to_string());
    }
    if text.len() > MAX_DESCRIPTION {
        return Err(format!(
            "`pay`: the description is {} bytes long; the limit is {MAX_DESCRIPTION}",
            text.len()
        ));
    }
    Ok(text.to_string())
}

/// Reads an amount of L$: digits only, from 1 to the most the grid takes.
pub fn parse_amount(text: &str) -> Result<u32, String> {
    let max = crate::payments::MAX_AMOUNT;
    let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    match text.parse::<u32>() {
        Ok(amount) if digits && (1..=max).contains(&amount) => Ok(amount),
        _ => Err(format!("the amount \"{text}\" is not a whole number of L$ from 1 to {max}")),
    }
}

/// Where a `touch` lands: the prim of the object's linkset that `--prim`
/// names, if one does, and the face and the point of the click.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Aim {
    /// The name of the prim, trimmed: matched whatever its case.
    pub prim: Option<String>,
    pub click: Click,
}

impl From<Click> for Aim {
    /// That click on the object given.
    fn from(click: Click) -> Aim {
        Aim { prim: None, click }
    }
}

/// The arguments of `touch`: the object, with `--prim NAME` the prim of
/// it to click, and with `--face N` and `--at U,V` where the click lands,
/// which without them is the middle of face 0.
fn touch_arguments(fields: Vec<String>) -> Result<(String, Aim), String> {
    const USAGE: &str =
        "`touch` takes an object's UUID and, if wanted, which prim of it and where the click lands: `touch UUID [--prim NAME] [--face N] [--at U,V]`";
    let mut click = Click::default();
    let mut prim = None;
    let (mut object, mut face, mut at) = (None, false, false);
    let mut fields = fields.into_iter();
    while let Some(field) = fields.next() {
        match field.as_str() {
            "--prim" if prim.is_some() => return Err(format!("`--prim` is given twice: it takes one name; {USAGE}")),
            "--prim" => {
                let given = fields.next().unwrap_or_default();
                let name = given.trim();
                if name.is_empty() {
                    return Err(format!("`--prim` takes one name, the name of a prim of the object; {USAGE}"));
                }
                prim = Some(name.to_string());
            }
            "--face" if face => return Err(format!("`--face` is given twice; {USAGE}")),
            "--face" => {
                let given = fields
                    .next()
                    .ok_or_else(|| format!("`--face` takes the number of a face; {USAGE}"))?;
                let digits = !given.is_empty() && given.bytes().all(|byte| byte.is_ascii_digit());
                click.face = match given.parse::<i32>() {
                    Ok(number) if digits && number <= MAX_FACE => number,
                    _ => {
                        return Err(format!(
                            "\"{given}\" is not the number of a face: `--face` takes a whole number from 0 to {MAX_FACE}"
                        ))
                    }
                };
                face = true;
            }
            "--at" if at => return Err(format!("`--at` is given twice; {USAGE}")),
            "--at" => {
                let given = fields.next().ok_or_else(|| format!("`--at` takes a point on the face; {USAGE}"))?;
                let wrong = || {
                    format!("\"{given}\" is not a point on a face: `--at` takes two numbers from 0 to 1, across and up, as in `0.5,0.9`")
                };
                let parts: Vec<&str> = given.split(',').collect();
                let [u, v] = parts[..] else {
                    return Err(wrong());
                };
                let read = |text: &str| text.trim().parse::<f32>().ok().filter(|value| (0.0..=1.0).contains(value));
                click.at = match (read(u), read(v)) {
                    (Some(u), Some(v)) => [u, v],
                    _ => return Err(wrong()),
                };
                at = true;
            }
            _ if object.is_none() => object = Some(field),
            _ => return Err(format!("`touch` takes one object, not also \"{field}\"; {USAGE}")),
        }
    }
    let object = object.ok_or_else(|| format!("`touch` takes 1 argument, not 0; {USAGE}"))?;
    Ok((object, Aim { prim, click }))
}

/// The highest face a prim has: nine faces at the most, counted from 0.
const MAX_FACE: i32 = 8;

/// The `perms` commands. Kinds and entries are still to be read.
#[derive(Debug, Clone, PartialEq)]
pub enum PermsRequest {
    /// `perms autoaccept KIND all|WHO...`
    Autoaccept {
        kind: String,
        who: Vec<String>,
    },
    /// `perms revoke KIND all|WHO...`
    Revoke {
        kind: String,
        who: Vec<String>,
    },
    Status,
    /// `perms waiting`
    Waiting,
}

/// The `autoreply` commands.
#[derive(Debug, Clone, PartialEq)]
pub enum AutoreplyRequest {
    /// `autoreply message TEXT...`: the words joined with spaces, still to
    /// be checked.
    Message(String),
    /// `autoreply pause DURATION`, still to be read.
    Pause(String),
    Refresh,
    On,
    Off,
    Status,
}

/// How an `im` goes out: its `--type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ImType {
    /// An automatic response for a command of a handler's action, a
    /// plain instant message for every other.
    #[default]
    Default,
    /// A plain instant message.
    Regular,
    /// An automatic response, as a viewer in Do Not Disturb mode sends.
    Autoresponse,
}

impl ImType {
    pub const ALL: [ImType; 3] = [ImType::Regular, ImType::Autoresponse, ImType::Default];

    /// The names of the types, as an error lists them.
    pub const NAMES: &'static str = "`regular`, `autoresponse` and `default`";

    pub fn name(self) -> &'static str {
        match self {
            ImType::Default => "default",
            ImType::Regular => "regular",
            ImType::Autoresponse => "autoresponse",
        }
    }

    pub fn named(word: &str) -> Result<ImType, String> {
        let found = ImType::ALL.into_iter().find(|kind| kind.name() == word);
        found.ok_or_else(|| format!("\"{word}\" is no type of `im --type`; the types are {}", ImType::NAMES))
    }
}

/// The `handler` commands: `handler list`, or a handler's name and one
/// of the forms.
#[derive(Debug, Clone, PartialEq)]
pub enum HandlerRequest {
    List,
    On { name: String, form: HandlerForm },
}

impl HandlerRequest {
    /// Whether the command changes anything, for the operator log.
    pub fn changes(&self) -> bool {
        !matches!(
            self,
            HandlerRequest::List
                | HandlerRequest::On {
                    form: HandlerForm::Show | HandlerForm::Params | HandlerForm::Param { form: VarForm::Show, .. },
                    ..
                }
        )
    }
}

/// The operator of a filter test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterOp {
    /// `==`
    Eq,
    /// `!=`
    Ne,
    /// `in`
    In,
    /// `not in`
    NotIn,
    /// `<`
    Lt,
    /// `<=`
    Le,
    /// `>`
    Gt,
    /// `>=`
    Ge,
    /// `contains`
    Contains,
    /// `starts`
    Starts,
    /// `ends`
    Ends,
    /// `not contains`
    NotContains,
    /// `not starts`
    NotStarts,
    /// `not ends`
    NotEnds,
    /// `is`: `null` or a type on its right.
    Is,
    /// `is not`
    IsNot,
}

/// What an operator of a filter test asks of its two sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpKind {
    /// `==` and `!=`: whether two values are equal.
    Equality,
    /// `in` and `not in`: whether a value is in a list.
    Membership,
    /// `<`, `<=`, `>` and `>=`: which of two values is the smaller.
    Order,
    /// `contains`, `starts` and `ends`, alone or after `not`: whether a
    /// text is in another.
    Text,
    /// `is` and `is not`: whether a value is absent, or of a type.
    Is,
}

impl FilterOp {
    /// Every operator, in the order an error lists them.
    pub const ALL: [FilterOp; 16] = [
        FilterOp::Eq,
        FilterOp::Ne,
        FilterOp::In,
        FilterOp::NotIn,
        FilterOp::Lt,
        FilterOp::Le,
        FilterOp::Gt,
        FilterOp::Ge,
        FilterOp::Contains,
        FilterOp::Starts,
        FilterOp::Ends,
        FilterOp::NotContains,
        FilterOp::NotStarts,
        FilterOp::NotEnds,
        FilterOp::Is,
        FilterOp::IsNot,
    ];

    /// The operators, as an error lists them.
    pub const NAMES: &'static str = "`==`, `!=`, `in`, `not in`, `<`, `<=`, `>`, `>=`, `contains`, `starts`, `ends`, \
         `not contains`, `not starts`, `not ends`, `is` and `is not`";

    /// The operator as it is written: one word, or `not` and one more.
    pub fn name(self) -> &'static str {
        match self {
            FilterOp::Eq => "==",
            FilterOp::Ne => "!=",
            FilterOp::In => "in",
            FilterOp::NotIn => "not in",
            FilterOp::Lt => "<",
            FilterOp::Le => "<=",
            FilterOp::Gt => ">",
            FilterOp::Ge => ">=",
            FilterOp::Contains => "contains",
            FilterOp::Starts => "starts",
            FilterOp::Ends => "ends",
            FilterOp::NotContains => "not contains",
            FilterOp::NotStarts => "not starts",
            FilterOp::NotEnds => "not ends",
            FilterOp::Is => "is",
            FilterOp::IsNot => "is not",
        }
    }

    /// What the operator asks of its two sides.
    pub fn kind(self) -> OpKind {
        match self {
            FilterOp::Eq | FilterOp::Ne => OpKind::Equality,
            FilterOp::In | FilterOp::NotIn => OpKind::Membership,
            FilterOp::Lt | FilterOp::Le | FilterOp::Gt | FilterOp::Ge => OpKind::Order,
            FilterOp::Contains | FilterOp::Starts | FilterOp::Ends | FilterOp::NotContains | FilterOp::NotStarts | FilterOp::NotEnds => {
                OpKind::Text
            }
            FilterOp::Is | FilterOp::IsNot => OpKind::Is,
        }
    }

    /// Whether the operator asks for a list on its right.
    pub fn membership(self) -> bool {
        self.kind() == OpKind::Membership
    }

    /// The operator these words write: one word, `not` and one more, or
    /// `is not`.
    pub fn written(words: &[&str]) -> Option<FilterOp> {
        FilterOp::ALL.into_iter().find(|op| op.name().split(' ').eq(words.iter().copied()))
    }

    /// What the operator writes where `not is` was written: `not` comes
    /// after `is`, as in `is not null`.
    pub fn not_is(left: &str, right: &str) -> String {
        format!("`not is` is no operator: `not` comes after `is`, as in `{left} is not {right}`")
    }
}

/// The forms of `handler NAME`. What may hold values of an event, and
/// what is read as a type the handler gives, stays words.
#[derive(Debug, Clone, PartialEq)]
pub enum HandlerForm {
    /// `event EVENT`
    Event(String),
    /// `action COMMAND...`: the words of one command, or one argument
    /// with a command on each line.
    Action(Vec<String>),
    /// `param PARAM FORM`: a form of a variable on a parameter.
    Param {
        param: String,
        form: VarForm,
    },
    /// `param`: the handler's parameters.
    Params,
    /// `filter add LEFT OP RIGHT`: a value or a word on the right, and a
    /// list on the right of `in` and `not in`.
    FilterAdd {
        left: String,
        op: FilterOp,
        right: String,
    },
    /// `filter expression EXPRESSION...`: the words of the expression,
    /// still to be read.
    FilterExpression(Vec<String>),
    /// `filter remove N`, still to be read.
    FilterRemove(String),
    FilterClear,
    /// `pause period DURATION`, still to be read.
    PausePeriod(String),
    /// `pause key VALUE...`
    PauseKey(Vec<String>),
    /// `pause start [KEY...]`
    PauseStart(Vec<String>),
    PauseReset,
    /// `pause on EVENT [KEY...]`
    PauseOn {
        event: String,
        keys: Vec<String>,
    },
    /// `rate period DURATION`, still to be read.
    RatePeriod(String),
    /// `rate limit NUMBER`, still to be read.
    RateLimit(String),
    /// `rate pace DURATION`, still to be read: for a handler for `state`.
    RatePace(String),
    Enable,
    Disable,
    Delete,
    Show,
}

/// The forms of `handler`, as an error lists them.
pub const HANDLER_FORMS: &str = "`handler` takes `list`, or a handler's name and one of `event EVENT`, `action COMMAND...`, \
     `param`, `param PARAM type|set|add|remove|clear|show|delete ...`, `filter add LEFT ==|!=|in|not in|<|<=|>|>=|[not] contains|[not] starts|[not] ends|is|is not RIGHT`, \
     `filter expression EXPRESSION...`, `filter remove N`, `filter clear`, `pause period DURATION`, `pause key VALUE...`, `pause start [KEY...]`, `pause reset`, \
     `pause on EVENT [KEY...]`, `rate period DURATION`, `rate limit NUMBER`, `rate pace DURATION`, `enable`, `disable`, `delete` or `show`";

/// What `handler NAME filter add` takes, as an error says it.
const FILTER_ADD: &str = "a test with one of the operators `==`, `!=`, `in`, `not in`, `<`, `<=`, `>`, `>=`, `contains`, `starts`, \
     `ends`, `not contains`, `not starts`, `not ends`, `is` and `is not`: `handler NAME filter add LEFT OP RIGHT`, with a list \
     on the right of `in` and `not in`: `handler NAME filter add LEFT in LIST`, and `null`, `empty` or a type on the right of `is` \
     and `is not`: `handler NAME filter add LEFT is not null`; a value of several words has to be quoted";

/// Reads the arguments of `handler`.
/// Why `handler NAME action` with no command, or with `-`, is refused
/// where it came as a command line: `rslbot ctl` and the other interfaces
/// ask for the body or read it, and send it as the one argument.
fn body_asked(name: &str) -> String {
    format!(
        "`handler {name} action` takes a command, or the body as one argument: `rslbot ctl handler {name} action` asks \
         for the body line by line, and `rslbot ctl handler {name} action -` reads it from standard input"
    )
}

/// The `handler` command from its words after `handler`.
pub fn handler_request(mut fields: Vec<String>) -> Result<HandlerRequest, String> {
    if fields.first().map(String::as_str) == Some("list") {
        return match fields.len() {
            1 => Ok(HandlerRequest::List),
            _ => Err("`handler list` takes no arguments".to_string()),
        };
    }
    if fields.len() < 2 {
        return Err(HANDLER_FORMS.to_string());
    }
    let name = fields.remove(0);
    let words: Vec<&str> = fields.iter().map(String::as_str).collect();
    let text = |word: &str| word.to_string();
    let texts = |words: &[&str]| words.iter().map(|word| word.to_string()).collect::<Vec<String>>();
    let takes = |form: &str, what: &str| Err(format!("`handler NAME {form}` takes {what}"));
    let form = match words[..] {
        ["event", event] => HandlerForm::Event(text(event)),
        ["event", ..] => return takes("event", "1 argument, an event: `handler NAME event EVENT`"),
        ["action"] | ["action", "-"] => return Err(body_asked(&name)),
        ["action", ref command @ ..] => HandlerForm::Action(texts(command)),
        ["param"] => HandlerForm::Params,
        ["param", param, ref form @ ..] => HandlerForm::Param {
            param: text(param),
            form: var_form(&format!("handler {name} param"), param, form, true)?,
        },
        // A test turned around is written in an expression: `filter add`
        // takes one test, and `not` before it is said so before the words
        // are counted.
        ["filter", "add", word @ ("not" | "!"), ..] => {
            return Err(format!(
                "`handler NAME filter add` takes one test and no `{word}` before it: a test with `not` before it is \
                 written in an expression, `handler {name} filter expression not LEFT OP RIGHT`"
            ))
        }
        // An operator is one word, or `not` and one more: a right side
        // that is the word `not` makes five words, and is no operator.
        ["filter", "add", left, "not", "is", right] => return Err(FilterOp::not_is(left, right)),
        ["filter", "add", left, ref op @ .., right] => match FilterOp::written(op) {
            Some(op) => HandlerForm::FilterAdd {
                left: text(left),
                op,
                right: text(right),
            },
            None => return takes("filter add", FILTER_ADD),
        },
        ["filter", "add", ..] => return takes("filter add", FILTER_ADD),
        // The words are read by the handlers, which say where they stop.
        ["filter", "expression", ref words @ ..] => HandlerForm::FilterExpression(texts(words)),
        ["filter", "remove", number] => HandlerForm::FilterRemove(text(number)),
        ["filter", "remove", ..] => {
            return takes(
                "filter remove",
                "1 argument, the number of a test or an expression as `show` gives it",
            )
        }
        ["filter", "clear"] => HandlerForm::FilterClear,
        ["filter", "clear", ..] => return takes("filter clear", "no arguments"),
        ["filter", ..] => return takes("filter", "`add LEFT OP RIGHT`, `expression EXPRESSION...`, `remove N` or `clear`"),
        ["pause", "period", period] => HandlerForm::PausePeriod(text(period)),
        ["pause", "period", ..] => return takes("pause period", "1 argument, a duration such as `30m` or `2h`"),
        ["pause", "key", ref values @ ..] if !values.is_empty() => HandlerForm::PauseKey(texts(values)),
        ["pause", "key"] => return takes("pause key", "one value or more, such as `$ev.sender`"),
        ["pause", "start", ref keys @ ..] => HandlerForm::PauseStart(texts(keys)),
        ["pause", "reset"] => HandlerForm::PauseReset,
        ["pause", "reset", ..] => return takes("pause reset", "no arguments"),
        ["pause", "on", event, ref keys @ ..] => HandlerForm::PauseOn {
            event: text(event),
            keys: texts(keys),
        },
        ["pause", "on"] => {
            return takes(
                "pause on",
                "an event and the values of the pause key: `handler NAME pause on EVENT [KEY...]`",
            )
        }
        ["pause", ..] => {
            return takes(
                "pause",
                "`period DURATION`, `key VALUE...`, `start [KEY...]`, `reset` or `on EVENT [KEY...]`",
            )
        }
        ["rate", "period", period] => HandlerForm::RatePeriod(text(period)),
        ["rate", "period", ..] => return takes("rate period", "1 argument, a duration such as `1m`"),
        ["rate", "limit", limit] => HandlerForm::RateLimit(text(limit)),
        ["rate", "limit", ..] => return takes("rate limit", "1 argument, a number"),
        ["rate", "pace", pace] => HandlerForm::RatePace(text(pace)),
        ["rate", "pace", ..] => return takes("rate pace", "1 argument, a duration such as `5s`, or `0`"),
        ["rate", ..] => return takes("rate", "`period DURATION`, `limit NUMBER` or `pace DURATION`"),
        ["enable"] => HandlerForm::Enable,
        ["disable"] => HandlerForm::Disable,
        ["delete"] => HandlerForm::Delete,
        ["show"] => HandlerForm::Show,
        [form @ ("enable" | "disable" | "delete" | "show"), ..] => return takes(form, "no arguments"),
        _ => return Err(HANDLER_FORMS.to_string()),
    };
    Ok(HandlerRequest::On { name, form })
}

/// The `global` commands: `global` alone, or a global's name and one of
/// the forms of a variable.
#[derive(Debug, Clone, PartialEq)]
pub enum GlobalRequest {
    /// `global`: the global variables.
    All,
    On {
        name: String,
        form: VarForm,
    },
}

impl GlobalRequest {
    /// Whether the command changes anything, for the operator log.
    pub fn changes(&self) -> bool {
        !matches!(self, GlobalRequest::All | GlobalRequest::On { form: VarForm::Show, .. })
    }
}

/// The forms of a variable, after `global NAME` and after `handler NAME
/// param PARAM`. A type and the values are read by what keeps the
/// variables, and stay words.
#[derive(Debug, Clone, PartialEq)]
pub enum VarForm {
    /// `type TYPE`
    Type(String),
    /// `set VALUE...`: each word kept apart, since a list reads each as
    /// one value.
    Set(Vec<String>),
    /// `add VALUE...`
    Add(Vec<String>),
    /// `remove VALUE...`
    Remove(Vec<String>),
    Clear,
    Show,
    Delete,
}

impl VarForm {
    /// The words of the forms, each with what follows it.
    const FORMS: [(&'static str, &'static str); 7] = [
        ("type", "TYPE"),
        ("set", "VALUE..."),
        ("add", "VALUE..."),
        ("remove", "VALUE..."),
        ("clear", ""),
        ("show", ""),
        ("delete", ""),
    ];
}

/// The forms of a variable, as an error lists them.
pub const VAR_FORMS: &str = "`type TYPE`, `set VALUE...`, `add VALUE...`, `remove VALUE...`, `clear`, `show` and `delete`";

/// Reads the form of a variable from the words after its name. `place`
/// is how the place is said, `global` or `handler NAME param`, and
/// `param` whether it is a handler's parameters, where `add` was once the
/// form that made one.
pub fn var_form(place: &str, name: &str, words: &[&str], param: bool) -> Result<VarForm, String> {
    // A form's word where the name stands: the old order, `param add P`
    // and `param set P V`, or a name left out.
    if let Some((form, args)) = VarForm::FORMS.iter().find(|(form, _)| *form == name) {
        let example = match (*form, words) {
            ("add", [first, rest @ ..]) if param => {
                let ty = rest.first().copied().unwrap_or("TYPE");
                format!("{place} {first} type {ty}")
            }
            // The one word after `type` is the type.
            ("type", [ty]) => format!("{place} NAME type {ty}"),
            (_, []) => format!("{place} NAME {form} {args}"),
            (_, [first]) => format!("{place} {first} {form} {args}"),
            (_, [first, rest @ ..]) => format!("{place} {first} {form} {}", rest.join(" ")),
        };
        return Err(format!(
            "`{name}` is a form and no name: the name comes first and the form after it, as in `{}`",
            example.trim_end()
        ));
    }
    let texts = |words: &[&str]| words.iter().map(|word| word.to_string()).collect::<Vec<String>>();
    let takes = |form: &str, what: &str| Err(format!("`{place} {name} {form}` takes {what}"));
    Ok(match words {
        ["type", ty] => VarForm::Type(ty.to_string()),
        ["type", ..] => return takes("type", "1 argument, a type such as `string` or `set<Avatar>`"),
        ["set"] => {
            return takes(
                "set",
                &format!("a value; `{place} {name} clear` takes every element out of a list or a set"),
            )
        }
        ["set", values @ ..] => VarForm::Set(texts(values)),
        ["add", values @ ..] if !values.is_empty() => VarForm::Add(texts(values)),
        ["remove", values @ ..] if !values.is_empty() => VarForm::Remove(texts(values)),
        [form @ ("add" | "remove")] => return takes(form, "one value or more"),
        ["clear"] => VarForm::Clear,
        ["show"] => VarForm::Show,
        ["delete"] => VarForm::Delete,
        [form @ ("clear" | "show" | "delete"), ..] => return takes(form, "no arguments"),
        // No form or an unknown one.
        _ => return Err(format!("`{place} {name}` takes one of the forms {VAR_FORMS}")),
    })
}

/// Reads the arguments of `global`.
fn global_request(mut fields: Vec<String>) -> Result<GlobalRequest, String> {
    if fields.is_empty() {
        return Ok(GlobalRequest::All);
    }
    let name = fields.remove(0);
    let words: Vec<&str> = fields.iter().map(String::as_str).collect();
    let form = var_form("global", &name, &words, false)?;
    Ok(GlobalRequest::On { name, form })
}

/// Reads the arguments of `local`: a name and a form of a variable but
/// `show` and `delete`.
fn local_request(mut fields: Vec<String>) -> Result<Request, String> {
    if fields.is_empty() {
        return Err("`local` takes a name and a form: `local NAME type TYPE`, then `set`, `add`, `remove` or `clear`".to_string());
    }
    let name = fields.remove(0);
    let words: Vec<&str> = fields.iter().map(String::as_str).collect();
    let form = var_form("local", &name, &words, false)?;
    if let VarForm::Show | VarForm::Delete = form {
        return Err(format!("{}; {LOCAL_FORMS}", local_no_form(&words[0..1].join(""))));
    }
    Ok(Request::Local { name, form })
}

/// The forms of a local, as an error lists them.
pub const LOCAL_FORMS: &str = "a local takes the forms `type TYPE`, `set VALUE...`, `add VALUE...`, `remove VALUE...` and `clear`";

/// The error for a form of a variable that a local has not.
pub fn local_no_form(form: &str) -> String {
    format!("`{form}` is no form of a local: nothing shows or deletes a local, which ends with its block")
}

/// The answer to `list`, which is no command any more.
pub const NO_LIST: &str = "there is no `list` command: a list is a variable now, `global NAME FORM` for one that several \
     handlers read and `handler NAME param PARAM FORM` for one a handler reads, of the type `set<TYPE>` or `list<TYPE>`; \
     `global` and `handler NAME param` list them";

/// A service channel: contacts that are the gateway's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// `$control`: commands.
    Control,
    /// `$local`: local chat.
    Local,
    /// `$dialogs`: script dialogs.
    Dialogs,
    /// The instant messages of objects, wherever the mode sends them.
    Objects,
    /// The addresses of all the avatar's groups.
    Groups,
}

impl Channel {
    pub const ALL: [Channel; 5] = [
        Channel::Control,
        Channel::Local,
        Channel::Dialogs,
        Channel::Objects,
        Channel::Groups,
    ];

    /// The names of the channels, as an error lists them.
    pub const NAMES: &'static str = "`control`, `local`, `dialogs`, `objects` and `groups`";

    pub fn name(self) -> &'static str {
        match self {
            Channel::Control => "control",
            Channel::Local => "local",
            Channel::Dialogs => "dialogs",
            Channel::Objects => "objects",
            Channel::Groups => "groups",
        }
    }

    pub fn named(word: &str) -> Option<Channel> {
        Channel::ALL.into_iter().find(|channel| channel.name() == word)
    }
}

/// Where the instant messages of objects go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectsMode {
    /// Among the local chat, from `$local`.
    Local,
    /// All from the one contact `$objects`.
    Channel,
    /// Each object from an address of its own, `obj$<uuid>`.
    Separate,
}

impl ObjectsMode {
    pub const ALL: [ObjectsMode; 3] = [ObjectsMode::Local, ObjectsMode::Channel, ObjectsMode::Separate];

    /// The names of the modes, as an error lists them.
    pub const NAMES: &'static str = "`local`, `channel` and `separate`";

    pub fn name(self) -> &'static str {
        match self {
            ObjectsMode::Local => "local",
            ObjectsMode::Channel => "channel",
            ObjectsMode::Separate => "separate",
        }
    }

    pub fn named(word: &str) -> Option<ObjectsMode> {
        ObjectsMode::ALL.into_iter().find(|mode| mode.name() == word)
    }
}

/// The `xmpp` commands: the channels of the XMPP gateway.
#[derive(Debug, Clone, PartialEq)]
pub enum XmppRequest {
    /// `xmpp enable CHANNEL...` (`on`) or `xmpp disable CHANNEL...`.
    Switch {
        on: bool,
        channels: Vec<Channel>,
    },
    /// `xmpp objects MODE`: where the instant messages of objects go.
    Objects(ObjectsMode),
    Status,
}

/// The modes of RLV. Override is on, with the operator's next command
/// exempt from the restrictions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RlvMode {
    Off,
    On,
    Override,
}

/// The `rlv` commands.
#[derive(Debug, Clone, PartialEq)]
pub enum RlvRequest {
    /// `rlv mode on`, `rlv mode off` or `rlv mode override`.
    Mode(RlvMode),
    /// `rlv persist follow` (true) or `rlv persist drop`.
    Persist(bool),
    /// `rlv persist override` with `none`, or with `sit`, `tp` or both.
    PersistOverride {
        sit: bool,
        tp: bool,
    },
    Status,
    /// `rlv reset`.
    Reset,
    /// RLV commands as an object would send them, still to be read.
    Cmd(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Response {
    Ok(Option<String>),
    Error(String),
}

/// One line of tab-separated, escaped fields, with its line ending, as
/// the control socket writes its answers.
pub fn line_of(fields: &[&str]) -> String {
    encode_line(fields)
}

/// The fields of a line `line_of` wrote.
pub fn fields_of(line: &str) -> Vec<String> {
    decode_line(line)
}

/// One line of tab-separated, escaped fields, with its line ending.
fn encode_line(fields: &[&str]) -> String {
    fields.iter().map(|field| escape(field)).collect::<Vec<_>>().join("\t") + "\n"
}

/// The fields of a line; its line ending is optional.
fn decode_line(line: &str) -> Vec<String> {
    let line = line.strip_suffix('\n').unwrap_or(line);
    let line = line.strip_suffix('\r').unwrap_or(line);
    line.split('\t').map(unescape).collect()
}

impl Request {
    /// Reads a request line as a client sent it.
    pub fn decode(line: &[u8]) -> Result<Request, String> {
        let line = std::str::from_utf8(line).map_err(|_| "the command is not valid UTF-8".to_string())?;
        Request::from_fields(decode_line(line))
    }

    /// Reads a request from its fields: the command, then its arguments.
    fn from_fields(mut fields: Vec<String>) -> Result<Request, String> {
        let command = fields.remove(0);
        let given = fields.len();
        let plural = |count: usize| if count == 1 { "" } else { "s" };
        let arguments = |wanted: usize| match given == wanted {
            true => Ok(()),
            false if wanted == 0 => Err(format!("`{command}` takes no arguments")),
            false => Err(format!("`{command}` takes {wanted} argument{}, not {given}", plural(wanted))),
        };
        let at_least = |wanted: usize| match given >= wanted {
            true => Ok(()),
            false => Err(format!(
                "`{command}` takes at least {wanted} argument{}, not {given}",
                plural(wanted)
            )),
        };
        // An avatar, then the words of an optional message.
        let avatar_and_message = |mut fields: Vec<String>| {
            let to = fields.remove(0);
            (to, fields.join(" "))
        };
        match command.as_str() {
            "say" => {
                arguments(1)?;
                Ok(Request::Say(fields.remove(0)))
            }
            "shout" => {
                at_least(1)?;
                Ok(Request::Shout(fields.join(" ")))
            }
            "whisper" => {
                at_least(1)?;
                Ok(Request::Whisper(fields.join(" ")))
            }
            "im" => {
                // `--type` is an option only in front of the avatar.
                let kind = match fields.first().map(String::as_str) {
                    Some("--type") => {
                        let Some(word) = fields.get(1) else {
                            return Err(format!("`im --type` takes a type: {}", ImType::NAMES));
                        };
                        let kind = ImType::named(word)?;
                        fields.drain(..2);
                        kind
                    }
                    _ => ImType::Default,
                };
                let [to, text] = <[String; 2]>::try_from(fields).map_err(|fields| {
                    format!(
                        "`im` takes 2 arguments, not {}: an avatar and a message; a name of two words has to be quoted",
                        fields.len()
                    )
                })?;
                Ok(Request::Im { to, text, kind })
            }
            "stand" | "unsit" => arguments(0).map(|()| Request::Stand),
            "sit" => {
                arguments(1)?;
                Ok(Request::Sit(fields.remove(0)))
            }
            "tp" => {
                at_least(2)?;
                Ok(Request::Tp(fields))
            }
            "tplm" => {
                arguments(1)?;
                Ok(Request::Tplm(fields.remove(0)))
            }
            "requesttp" => {
                at_least(1)?;
                let (to, message) = avatar_and_message(fields);
                Ok(Request::AskTp { to, message })
            }
            "accept" if fields.first().map(String::as_str) == Some("group") => {
                let mut rest: Vec<String> = fields[1..].to_vec();
                let pay = take_pay("accept group", &mut rest)?;
                if rest.len() > 1 {
                    return Err(
                        "`accept group` takes, if wanted, who sent the invitation or its group, and `--pay SUM`: \
                         `accept group [WHO] [--pay SUM]`; a name of two words has to be quoted"
                            .to_string(),
                    );
                }
                Ok(Request::Accept {
                    kind: "group".to_string(),
                    who: rest.pop(),
                    pay,
                    only: None,
                })
            }
            "accept" => {
                if given == 0 || given > 2 {
                    return Err(
                        "`accept` takes a kind of request and, if wanted, who sent it: `accept KIND [WHO]`; \
                                a name of two words has to be quoted"
                            .to_string(),
                    );
                }
                let mut fields = fields.into_iter();
                Ok(Request::Accept {
                    kind: fields.next().unwrap_or_default(),
                    who: fields.next(),
                    pay: None,
                    only: None,
                })
            }
            "decline" => match fields.first().map(String::as_str) {
                None => Err(
                    "`decline` takes a kind of request and, if wanted, who sent it: `decline KIND [WHO]`; \
                     a name of two words has to be quoted"
                        .to_string(),
                ),
                Some("group") if fields.iter().any(|arg| arg == "--pay") => {
                    Err("`decline group` pays nothing and takes no `--pay`".to_string())
                }
                Some("group") if given <= 2 => Ok(Request::Decline {
                    kind: "group".to_string(),
                    who: fields.get(1).cloned(),
                }),
                Some("group") => Err(
                    "`decline group` takes, if wanted, who sent the invitation or its group: `decline group [WHO]`; \
                     a name of two words has to be quoted"
                        .to_string(),
                ),
                Some(_) if given > 2 => Err(
                    "`decline` takes a kind of request and, if wanted, who sent it: `decline KIND [WHO]`; \
                     a name of two words has to be quoted"
                        .to_string(),
                ),
                Some(_) => {
                    let mut fields = fields.into_iter();
                    Ok(Request::Decline {
                        kind: fields.next().unwrap_or_default(),
                        who: fields.next(),
                    })
                }
            },
            "group" => {
                let mut rest: Vec<String> = fields.iter().skip(1).cloned().collect();
                let form = fields.first().map(String::as_str);
                let bare = |request: GroupRequest, name: &str, rest: &[String]| match rest.is_empty() {
                    true => Ok(Request::Group(request)),
                    false => Err(format!("`group {name}` takes no arguments")),
                };
                match form {
                    Some("list") => bare(GroupRequest::List, "list", &rest),
                    Some("invitations") => bare(GroupRequest::Invitations, "invitations", &rest),
                    Some("activate") if !rest.is_empty() => Ok(Request::Group(GroupRequest::Activate(rest.join(" ")))),
                    Some("activate") => Err("`group activate` takes a group, or `none`".to_string()),
                    Some("info") if !rest.is_empty() => Ok(Request::Group(GroupRequest::Info(rest.join(" ")))),
                    Some("info") => Err("`group info` takes a group".to_string()),
                    Some("leave") if !rest.is_empty() => Ok(Request::Group(GroupRequest::Leave(rest.join(" ")))),
                    Some("leave") => Err("`group leave` takes a group".to_string()),
                    Some("invite") => match <[String; 2]>::try_from(rest) {
                        Ok([group, avatar]) => Ok(Request::Group(GroupRequest::Invite { group, avatar })),
                        Err(_) => Err("`group invite` takes a group and an avatar: `group invite GROUP AVATAR`; \
                             a name with spaces has to be quoted"
                            .to_string()),
                    },
                    Some("chat") if rest.len() >= 2 => {
                        let group = rest.remove(0);
                        Ok(Request::Group(GroupRequest::Chat {
                            group,
                            text: rest.join(" "),
                        }))
                    }
                    Some("chat") => Err("`group chat` takes a group and a message: `group chat GROUP MESSAGE...`; \
                         a group's name with spaces has to be quoted"
                        .to_string()),
                    Some("join") => {
                        let pay = take_pay("group join", &mut rest)?;
                        let group = match &rest[..] {
                            [one] => uuid::Uuid::parse_str(one.trim()).map_err(|_| {
                                format!("a group is joined by its UUID, not \"{one}\"; `group info UUID` shows a group's profile")
                            })?,
                            _ => return Err("`group join` takes a group's UUID and, if wanted, `--pay SUM`".to_string()),
                        };
                        Ok(Request::Group(GroupRequest::Join { group, pay }))
                    }
                    _ => Err(format!("`group` takes {GROUP_FORMS}")),
                }
            }
            "dialog" => {
                let rest: Vec<String> = fields.iter().skip(1).cloned().collect();
                let dialog = |request| Ok(Request::Dialog(request));
                match (fields.first().map(String::as_str), &rest[..]) {
                    (Some("list"), []) => dialog(DialogRequest::List { all: false }),
                    (Some("list"), [all]) if all == "all" => dialog(DialogRequest::List { all: true }),
                    (Some("answer"), [which, label]) => dialog(DialogRequest::Answer {
                        which: which.clone(),
                        label: label.clone(),
                        index: None,
                    }),
                    (Some("answer"), [which, label, index]) => dialog(DialogRequest::Answer {
                        which: which.clone(),
                        label: label.clone(),
                        index: Some(index.clone()),
                    }),
                    (Some("ignore"), [which]) => dialog(DialogRequest::Ignore(which.clone())),
                    _ => Err(format!(
                        "`dialog` takes {DIALOG_FORMS}; a label or a name with spaces has to be quoted"
                    )),
                }
            }
            // The older name of `accept tp`.
            "accepttp" => {
                if given > 1 {
                    return Err(format!(
                        "`accepttp` takes at most 1 argument, an avatar, not {given}; a name of two words has to be quoted"
                    ));
                }
                Ok(Request::Accept {
                    kind: "tp".to_string(),
                    who: fields.pop(),
                    pay: None,
                    only: None,
                })
            }
            "perms" => {
                let usage = |command: &str| {
                    format!("`perms {command}` takes a kind of request and whom it is about: `perms {command} KIND all|WHO...`")
                };
                let mut fields = fields.into_iter();
                let perms = match fields.next().as_deref() {
                    Some("status") if given == 1 => PermsRequest::Status,
                    Some("status") => return Err("`perms status` takes no arguments".to_string()),
                    Some("waiting") if given == 1 => PermsRequest::Waiting,
                    Some("waiting") => return Err("`perms waiting` takes no arguments".to_string()),
                    Some(command @ ("autoaccept" | "revoke")) => {
                        let (Some(kind), who) = (fields.next(), fields.collect::<Vec<_>>()) else {
                            return Err(usage(command));
                        };
                        if who.is_empty() {
                            return Err(usage(command));
                        }
                        match command {
                            "autoaccept" => PermsRequest::Autoaccept { kind, who },
                            _ => PermsRequest::Revoke { kind, who },
                        }
                    }
                    _ => {
                        return Err(
                            "`perms` takes `autoaccept KIND all|WHO...`, `revoke KIND all|WHO...`, `status` or `waiting`".to_string(),
                        )
                    }
                };
                Ok(Request::Perms(perms))
            }
            "sendtp" => {
                at_least(1)?;
                let (to, message) = avatar_and_message(fields);
                Ok(Request::SendTp { to, message })
            }
            "addfriend" => {
                at_least(1)?;
                let (to, message) = avatar_and_message(fields);
                Ok(Request::AddFriend { to, message })
            }
            "touch" => {
                let (object, aim) = touch_arguments(fields)?;
                Ok(Request::Touch(object, aim))
            }
            "scan" => Ok(Request::Scan(fields)),
            "friends" => arguments(0).map(|()| Request::Friends),
            "profile" => {
                at_least(1)?;
                Ok(Request::Profile(fields.join(" ")))
            }
            "inventory" => Ok(Request::Inventory(fields)),
            "attach" => {
                at_least(1)?;
                let item = fields.remove(0);
                // A body part's name may be several words.
                let part = (!fields.is_empty()).then(|| fields.join(" "));
                Ok(Request::Attach { item, part })
            }
            "wear" => {
                arguments(1)?;
                Ok(Request::Wear(fields.remove(0)))
            }
            "give" => {
                let [to, item] = <[String; 2]>::try_from(fields).map_err(|_| {
                    format!("`give` takes 2 arguments, not {given}: give AVATAR ITEM; a name or a path with spaces has to be quoted")
                })?;
                Ok(Request::Give { to, item })
            }
            // An item is one argument; the words of a body part are joined.
            "detach" | "unwear" => {
                at_least(1)?;
                Ok(Request::Detach(fields.join(" ")))
            }
            "anim" => {
                let stop = match (fields.first().map(String::as_str), given) {
                    (Some("play"), 2) => false,
                    (Some("stop"), 2) => true,
                    _ => return Err("`anim` takes `play ITEM` or `stop ITEM`; an item path with spaces has to be quoted".to_string()),
                };
                Ok(Request::Anim {
                    stop,
                    item: fields.remove(1),
                })
            }
            "sound" => {
                arguments(1)?;
                Ok(Request::Sound(fields.remove(0)))
            }
            "ding" => {
                if given < 2 {
                    return Err(crate::ding::FORM.to_string());
                }
                let sinks = crate::ding::sinks(&fields[1..])?;
                Ok(Request::Ding {
                    file: fields.remove(0),
                    sinks,
                })
            }
            "persist" => {
                if given > 2 {
                    return Err(format!(
                        "`persist` takes at most 2 arguments, a location and a sit state, not {given}; \
                         a region name of several words has to be quoted"
                    ));
                }
                let mut fields = fields.into_iter();
                Ok(Request::Persist {
                    location: fields.next(),
                    sit: fields.next(),
                })
            }
            "rlv" => {
                let words: Vec<&str> = fields.iter().map(String::as_str).collect();
                let rlv = match words[..] {
                    ["mode", "on"] => RlvRequest::Mode(RlvMode::On),
                    ["mode", "off"] => RlvRequest::Mode(RlvMode::Off),
                    ["mode", "override"] => RlvRequest::Mode(RlvMode::Override),
                    ["mode", ..] => return Err("`rlv mode` takes `on`, `off` or `override`".to_string()),
                    ["persist", "override", "none"] => RlvRequest::PersistOverride { sit: false, tp: false },
                    ["persist", "override", ref sorts @ ..]
                        if !sorts.is_empty() && sorts.iter().all(|sort| matches!(*sort, "sit" | "tp")) =>
                    {
                        RlvRequest::PersistOverride {
                            sit: sorts.contains(&"sit"),
                            tp: sorts.contains(&"tp"),
                        }
                    }
                    ["persist", "override", ..] => {
                        return Err("`rlv persist override` takes `none`, or one or both of `sit` and `tp`".to_string())
                    }
                    ["persist", "follow"] => RlvRequest::Persist(true),
                    ["persist", "drop"] => RlvRequest::Persist(false),
                    ["persist", ..] => return Err("`rlv persist` takes `follow`, `drop` or `override`".to_string()),
                    ["status"] => RlvRequest::Status,
                    ["status", ..] => return Err("`rlv status` takes no arguments".to_string()),
                    ["reset"] => RlvRequest::Reset,
                    ["reset", ..] => return Err("`rlv reset` takes no arguments".to_string()),
                    ["cmd"] => return Err("`rlv cmd` takes an RLV command, such as `@versionnum=5`".to_string()),
                    ["cmd", ..] => RlvRequest::Cmd(words[1..].join(" ")),
                    _ => {
                        return Err(
                            "`rlv` takes `mode on|off|override`, `persist follow|drop`, `persist override none|sit|tp`, \
                                    `status`, `reset` or `cmd COMMAND`"
                                .to_string(),
                        )
                    }
                };
                Ok(Request::Rlv(rlv))
            }
            "autoreply" => {
                const FORMS: &str = "`autoreply` takes `message TEXT...`, `pause DURATION`, `refresh`, `on`, `off` or `status`";
                let mut fields = fields.into_iter();
                let form = fields.next();
                let rest: Vec<String> = fields.collect();
                let bare = |request: AutoreplyRequest, name: &str| match rest.is_empty() {
                    true => Ok(Request::Autoreply(request)),
                    false => Err(format!("`autoreply {name}` takes no arguments")),
                };
                match form.as_deref() {
                    Some("message") if rest.is_empty() => Err("`autoreply message` takes the text to answer with".to_string()),
                    Some("message") => Ok(Request::Autoreply(AutoreplyRequest::Message(rest.join(" ")))),
                    Some("pause") => match <[String; 1]>::try_from(rest) {
                        Ok([duration]) => Ok(Request::Autoreply(AutoreplyRequest::Pause(duration))),
                        Err(_) => Err("`autoreply pause` takes 1 argument, a duration such as `30m` or `2h`".to_string()),
                    },
                    Some("refresh") => bare(AutoreplyRequest::Refresh, "refresh"),
                    Some("on") => bare(AutoreplyRequest::On, "on"),
                    Some("off") => bare(AutoreplyRequest::Off, "off"),
                    Some("status") => bare(AutoreplyRequest::Status, "status"),
                    _ => Err(FORMS.to_string()),
                }
            }
            "handler" => handler_request(fields).map(Request::Handler),
            "global" => global_request(fields).map(Request::Global),
            "list" => Err(NO_LIST.to_string()),
            "xmpp" => {
                const FORMS: &str = "`xmpp` takes `enable CHANNEL...`, `disable CHANNEL...`, `objects MODE` or `status`";
                let mut fields = fields.into_iter();
                let form = fields.next();
                let rest: Vec<String> = fields.collect();
                match form.as_deref() {
                    Some(word @ ("enable" | "disable")) if rest.is_empty() => {
                        Err(format!("`xmpp {word}` takes the channels to switch: {}", Channel::NAMES))
                    }
                    Some(word @ ("enable" | "disable")) => {
                        let named = |name: &String| {
                            Channel::named(name)
                                .ok_or_else(|| format!("\"{name}\" is no channel of `xmpp`; the channels are {}", Channel::NAMES))
                        };
                        let channels = rest.iter().map(named).collect::<Result<Vec<Channel>, String>>()?;
                        Ok(Request::Xmpp(XmppRequest::Switch {
                            on: word == "enable",
                            channels,
                        }))
                    }
                    Some("objects") => match &rest[..] {
                        [mode] => match ObjectsMode::named(mode) {
                            Some(mode) => Ok(Request::Xmpp(XmppRequest::Objects(mode))),
                            None => Err(format!("\"{mode}\" is no objects mode; the modes are {}", ObjectsMode::NAMES)),
                        },
                        _ => Err(format!("`xmpp objects` takes 1 argument, the mode: {}", ObjectsMode::NAMES)),
                    },
                    Some("status") if rest.is_empty() => Ok(Request::Xmpp(XmppRequest::Status)),
                    _ => Err(FORMS.to_string()),
                }
            }
            "pay" => {
                let forms = || format!("`pay` takes {PAY_FORMS}; AVATAR is a name or a UUID");
                let [amount, kind, rest @ ..] = &fields[..] else {
                    return Err(forms());
                };
                if rest.is_empty() || !matches!(kind.as_str(), "avatar" | "object") {
                    return Err(forms());
                }
                let amount = parse_amount(amount).map_err(|e| format!("`pay`: {e}"))?;
                let option = rest.iter().position(|arg| arg == "-d" || arg == "--desc");
                let (rest, description) = match option {
                    Some(_) if kind == "object" => return Err(forms()),
                    Some(0) => return Err(forms()),
                    Some(at) => (&rest[..at], Some(check_description(&rest[at + 1..].join(" "))?)),
                    None => (rest, None),
                };
                let payee = match kind.as_str() {
                    "avatar" => PayTo::Avatar(rest.join(" ")),
                    _ => match rest {
                        [uuid] => PayTo::Object(uuid::Uuid::parse_str(uuid.trim()).map_err(|_| {
                            format!("`pay`: an object is given by its UUID, not \"{uuid}\"; `scan` lists the objects nearby")
                        })?),
                        _ => {
                            return Err(format!(
                                "`pay`: an object is given by its UUID, not \"{}\"; `scan` lists the objects nearby",
                                rest.join(" ")
                            ))
                        }
                    },
                };
                Ok(Request::Pay {
                    amount,
                    payee,
                    description,
                })
            }
            "prices" => {
                arguments(1)?;
                Ok(Request::Prices(fields.remove(0)))
            }
            "payees" => arguments(0).map(|()| Request::Payees),
            "home" => arguments(0).map(|()| Request::Home),
            "status" => arguments(0).map(|()| Request::Status),
            "shutdown" => arguments(0).map(|()| Request::Shutdown),
            "quit" => Err("`quit` is now `shutdown`: `shutdown` logs out and stops the bot".to_string()),
            "sleep" => {
                let form = || format!("`sleep` takes one duration: {DURATION_FORM}, such as `5s` or `1h30m`");
                let [duration] = <[String; 1]>::try_from(fields).map_err(|_| form())?;
                parse_duration(&duration).map(Request::Sleep)
            }
            "spawn" => match fields.first().map(String::as_str) {
                None => Err("`spawn` stands in front of a command: `spawn COMMAND...`".to_string()),
                Some("spawn") => Err("`spawn` stands in front of a command, and that is not `spawn` again".to_string()),
                Some("sleep") => Err("a `sleep` is not spawned: it is a wait of the startup script or of an action".to_string()),
                Some(_) => Request::from_fields(fields).map(|request| Request::Spawn(Box::new(request))),
            },
            "sub" => sub_request(fields).map(Request::Sub),
            "call" => match fields.first() {
                None => Err("`call` takes the name of a sub and its arguments: `call NAME ARG...`".to_string()),
                Some(name) => {
                    check_sub_name(name)?;
                    let name = fields.remove(0);
                    Ok(Request::Call {
                        name,
                        args: fields,
                        explicit: true,
                    })
                }
            },
            "if" => match given {
                0 => Err("`if` takes a condition: `if CONDITION`, written as a filter expression".to_string()),
                1 => Ok(Request::If(fields.remove(0))),
                _ => Err(
                    "`if` takes one argument on the control socket, the lines of the block with the condition \
                     first: `rslbot ctl`, the web console and XMPP take an `if` block line by line"
                        .to_string(),
                ),
            },
            "for" => match given {
                0 => Err(crate::body::FOR_FORM.to_string()),
                1 => Ok(Request::For(fields.remove(0))),
                _ => Err(
                    "`for` takes one argument on the control socket, the lines of the block with `NAME in VALUE` \
                     first: `rslbot ctl`, the web console and XMPP take a `for` block line by line"
                        .to_string(),
                ),
            },
            "local" => local_request(fields),
            "return" => Err(crate::body::RETURN_OUTSIDE.to_string()),
            "" => Err("no command given".to_string()),
            other => match check_sub_name(other) {
                Ok(()) => Ok(Request::Call {
                    name: other.to_string(),
                    args: fields,
                    explicit: false,
                }),
                Err(_) => Err(unknown_command(other)),
            },
        }
    }
}

/// Reads the fields after `sub`.
fn sub_request(mut fields: Vec<String>) -> Result<SubRequest, String> {
    let texts: Vec<&str> = fields.iter().map(String::as_str).collect();
    match texts[..] {
        [] => return Err("`sub` takes `list`, `NAME show`, `NAME delete` or `NAME PARAM:TYPE... BODY`".to_string()),
        ["list"] => return Ok(SubRequest::List),
        [name, "show"] => return Ok(SubRequest::Show(name.to_string())),
        [name, "delete"] => return Ok(SubRequest::Delete(name.to_string())),
        _ => {}
    }
    let name = fields.remove(0);
    check_sub_name(&name)?;
    let no_body = match fields.last() {
        None => true,
        Some(last) => last == "-" || crate::body::is_param(last),
    };
    if no_body {
        let params: Vec<&str> = fields.iter().map(String::as_str).filter(|word| *word != "-").collect();
        let written = std::iter::once(name.as_str()).chain(params).collect::<Vec<_>>().join(" ");
        return Err(format!(
            "`sub {name}` has no body: on the control socket the body is the last argument; `rslbot ctl sub \
             {written}` asks for it, and `rslbot ctl sub {written} -` reads it from standard input"
        ));
    }
    let body = fields.pop().expect("a body");
    if let Some(word) = fields.iter().find(|word| !crate::body::is_param(word)) {
        return Err(format!("`{word}` is no parameter of a sub: a parameter is written `NAME:TYPE`"));
    }
    Ok(SubRequest::Define {
        name,
        params: fields,
        body,
    })
}

impl Response {
    pub fn encode(&self) -> String {
        match self {
            Response::Ok(None) => encode_line(&["ok"]),
            Response::Ok(Some(text)) => encode_line(&["ok", text]),
            Response::Error(text) => encode_line(&["error", text]),
        }
    }

    pub fn decode(line: &str) -> Result<Response, String> {
        let fields = decode_line(line);
        match fields.iter().map(String::as_str).collect::<Vec<_>>()[..] {
            ["ok"] => Ok(Response::Ok(None)),
            ["ok", text] => Ok(Response::Ok(Some(text.to_string()))),
            ["error", text] => Ok(Response::Error(text.to_string())),
            _ => Err("the bot's answer makes no sense".to_string()),
        }
    }
}

/// The request line for `ctl`'s arguments. The message words of `say` and
/// `im` become one argument; the bot judges everything else.
pub fn request_line(args: &[String]) -> String {
    encode_line(&request_fields(args).iter().map(String::as_str).collect::<Vec<_>>())
}

/// The fields of `request_line`; `spawn` in front is a field of its own.
fn request_fields(args: &[String]) -> Vec<String> {
    let mut fields: Vec<String> = Vec::new();
    match args.first().map(String::as_str) {
        Some("spawn") if args.len() > 1 => {
            fields.push(args[0].clone());
            fields.extend(request_fields(&args[1..]));
        }
        Some("say") if args.len() > 1 => fields.extend([args[0].clone(), args[1..].join(" ")]),
        Some("im") => {
            // `--type TYPE` in front of the avatar is no word of the
            // message.
            let avatar = if args.get(1).map(String::as_str) == Some("--type") { 3 } else { 1 };
            match args.len() > avatar + 1 {
                true => {
                    fields.extend(args[..=avatar].iter().cloned());
                    fields.push(args[avatar + 1..].join(" "));
                }
                false => fields.extend(args.iter().cloned()),
            }
        }
        Some("group") if args.len() > 3 && args[1] == "chat" => {
            fields.extend([args[0].clone(), args[1].clone(), args[2].clone(), args[3..].join(" ")])
        }
        _ => fields.extend(args.iter().cloned()),
    }
    fields
}

/// The answer to `help` where commands are typed as lines, at the XMPP
/// control contact and in the web console: the command list of
/// `rslbot ctl` as commands to send there.
pub fn help() -> String {
    let mut out = String::from("Commands (an argument with spaces goes in double quotes):\n");
    let mut paragraphs = CTL_USAGE.split("\n\n");
    let usage = paragraphs.next().unwrap_or_default();
    for line in usage.lines() {
        let line = line.trim_start_matches("Usage:").trim_start();
        // The forms of `rslbot ctl` that take commands from standard
        // input are not commands.
        let Some(command) = line.strip_prefix("rslbot ctl ") else {
            continue;
        };
        if command.starts_with(|first: char| first.is_ascii_lowercase()) {
            out.push_str(command);
            out.push('\n');
        }
    }
    let rest: Vec<&str> = paragraphs.collect();
    // The last paragraph is about the socket's address, of no use here;
    // the first is about the socket and the prompt of `rslbot ctl`.
    for paragraph in rest.iter().take(rest.len().saturating_sub(1)).skip(1) {
        out.push('\n');
        out.push_str(&paragraph.replace("rslbot ctl ", ""));
        out.push('\n');
    }
    out.trim_end().to_string()
}

/// The longest command line.
pub const MAX_COMMAND: usize = 8192;

/// Splits a command line, as the XMPP control contact and the startup
/// script take it, into arguments at spaces, tabs and line feeds. A
/// part between double quotes keeps its spaces; inside it `\"` is a double
/// quote and `\\` a backslash, and every other backslash stays as it is.
/// An argument that starts with `${` outside double quotes is a value in
/// braces: it is kept as it is written, quotes and backslashes included,
/// up to the first `}` that is not between double quotes, and goes on
/// after it as any other. Where no such `}` follows, `${` is two
/// characters as any other. An argument that starts with `$"` outside
/// double quotes is a template: it is kept as it is written, its quotes
/// and backslashes included, up to the double quote that closes it, with
/// `\"` and `\\` inside as between any double quotes, and goes on after it
/// as any other. One that is not closed is a command that ends inside
/// double quotes. A `#` that starts an argument outside double quotes
/// and is followed by a blank or the end of the line starts a comment,
/// which runs to the end of its line and is no part of the command; see
/// `scan_line`.
pub fn split(body: &str) -> Result<Vec<String>, String> {
    if body.len() > MAX_COMMAND {
        return Err(format!("the command is {} bytes long; the limit is {MAX_COMMAND}", body.len()));
    }
    let mut args = Vec::new();
    let mut current: Option<String> = None;
    let mut quoted = false;
    let mut chars = body.char_indices().peekable();
    while let Some((at, ch)) = chars.next() {
        match ch {
            '$' if !quoted && current.is_none() && body[at..].starts_with("${") => match braced_end(&body[at..]) {
                Some(close) => {
                    current = Some(body[at..=at + close].to_string());
                    while chars.next_if(|(next, _)| *next <= at + close).is_some() {}
                }
                None => current = Some(ch.to_string()),
            },
            '$' if !quoted && current.is_none() && body[at..].starts_with("$\"") => match quoted_end(&body[at + 1..]) {
                Some(close) => {
                    let close = at + 1 + close;
                    current = Some(body[at..=close].to_string());
                    while chars.next_if(|(next, _)| *next <= close).is_some() {}
                }
                None => return Err(OPEN_QUOTE.to_string()),
            },
            '#' if !quoted && current.is_none() && comment_follows(&body[at + 1..]) => {
                while chars.next_if(|(_, next)| *next != '\n').is_some() {}
            }
            '"' => {
                quoted = !quoted;
                current.get_or_insert_with(String::new);
            }
            '\\' if quoted && matches!(chars.peek(), Some((_, '"' | '\\'))) => {
                current.get_or_insert_with(String::new).push(chars.next().expect("peeked").1);
            }
            ' ' | '\t' | '\n' | '\r' if !quoted => {
                if let Some(arg) = current.take() {
                    args.push(arg);
                }
            }
            _ => current.get_or_insert_with(String::new).push(ch),
        }
    }
    if quoted {
        return Err(OPEN_QUOTE.to_string());
    }
    args.extend(current);
    Ok(args)
}

/// One line of a command read as `split` reads it, starting inside
/// double quotes when `quoted` says so: where its comment starts, if it
/// has one, and whether it ends inside double quotes. A comment starts at
/// a `#` that starts an argument outside double quotes and is followed by
/// a blank or the end of the line, as `# note` is; `#7` and `#RLV` are
/// text, and so is a `#` between double quotes, in a value in braces or a
/// template, or after other characters of an argument.
pub fn scan_line(line: &str, mut quoted: bool) -> (Option<usize>, bool) {
    // Whether an argument may start here: at the start of a line that is
    // not inside double quotes, and after a blank outside them.
    let mut starts = !quoted;
    let mut chars = line.char_indices().peekable();
    while let Some((at, ch)) = chars.next() {
        let at_start = starts && !quoted;
        starts = false;
        let skip = |close: usize, chars: &mut std::iter::Peekable<std::str::CharIndices>| {
            while chars.next_if(|(next, _)| *next <= close).is_some() {}
        };
        match ch {
            '#' if at_start && comment_follows(&line[at + 1..]) => return (Some(at), false),
            '$' if at_start && line[at..].starts_with("${") => {
                if let Some(close) = braced_end(&line[at..]) {
                    skip(at + close, &mut chars);
                }
            }
            '$' if at_start && line[at..].starts_with("$\"") => {
                if let Some(close) = quoted_end(&line[at + 1..]) {
                    skip(at + 1 + close, &mut chars);
                }
            }
            '"' => quoted = !quoted,
            '\\' if quoted && matches!(chars.peek(), Some((_, '"' | '\\'))) => {
                chars.next();
            }
            ' ' | '\t' | '\r' | '\n' if !quoted => starts = true,
            _ => {}
        }
    }
    (None, quoted)
}

/// A word of a command as it was written, put back in double quotes
/// where it has to be to be read again as one word, as `split` reads it.
pub fn quoted(word: &str) -> String {
    let plain = !word.is_empty() && !word.contains([' ', '\t', '\n', '\r', '"', '\\']) && !word.starts_with('#');
    if plain || word.starts_with("${") || word.starts_with("$\"") {
        return word.to_string();
    }
    format!("\"{}\"", word.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Whether what follows a `#` that starts an argument makes it a
/// comment: a blank or the end of the line.
fn comment_follows(rest: &str) -> bool {
    matches!(rest.chars().next(), None | Some(' ' | '\t' | '\r' | '\n'))
}

/// The error for a command that ends inside double quotes.
const OPEN_QUOTE: &str = "the command ends inside double quotes; close the quote with \"";

/// Where the part between double quotes at the start of `text`, which
/// starts with `"`, ends: the place of the double quote that closes it,
/// with `\"` and `\\` inside. `None` where none comes.
pub fn quoted_end(text: &str) -> Option<usize> {
    let mut chars = text.char_indices().skip(1);
    while let Some((at, ch)) = chars.next() {
        match ch {
            '"' => return Some(at),
            '\\' if matches!(text[at + 1..].chars().next(), Some('"' | '\\')) => {
                chars.next();
            }
            _ => {}
        }
    }
    None
}

/// Where the value in braces at the start of `text`, which starts with
/// `${`, ends: the place of the first `}` that is not between double
/// quotes, with `\"` and `\\` inside them. `None` where none comes.
pub fn braced_end(text: &str) -> Option<usize> {
    let mut quoted = false;
    let mut chars = text.char_indices().skip(2);
    while let Some((at, ch)) = chars.next() {
        match ch {
            '"' => quoted = !quoted,
            '\\' if quoted && matches!(text[at + 1..].chars().next(), Some('"' | '\\')) => {
                chars.next();
            }
            '}' if !quoted => return Some(at),
            _ => {}
        }
    }
    None
}

/// The socket address from the environment: the override if there is one,
/// and the platform's default otherwise.
pub fn address_from(configured: Option<String>, home: Option<String>) -> Result<String, String> {
    if let Some(address) = configured.filter(|address| !address.is_empty()) {
        return Ok(address);
    }
    default_address(home)
}

#[cfg(unix)]
fn default_address(home: Option<String>) -> Result<String, String> {
    match home.filter(|home| !home.is_empty()) {
        Some(home) => Ok(format!("{}/{DEFAULT_FILE}", home.trim_end_matches('/'))),
        None => Err(format!("no home directory to put the socket in; set {ADDRESS_VARIABLE}")),
    }
}

#[cfg(not(unix))]
fn default_address(_home: Option<String>) -> Result<String, String> {
    Ok(DEFAULT_TCP_ADDRESS.to_string())
}

pub fn address() -> Result<String, String> {
    address_from(std::env::var(ADDRESS_VARIABLE).ok(), std::env::var("HOME").ok())
}

#[cfg(unix)]
mod sys {
    //! A Unix domain socket; the address is its file's path.
    use std::fs;
    use std::io::{self, ErrorKind};
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};
    pub use std::os::unix::net::{UnixListener as Listener, UnixStream as Stream};

    pub fn bind(address: &str) -> io::Result<Listener> {
        match fs::symlink_metadata(address) {
            Ok(found) if found.file_type().is_socket() => {
                if Stream::connect(address).is_ok() {
                    return Err(io::Error::new(ErrorKind::AddrInUse, "another process is listening on it"));
                }
                // Left behind by a bot that is gone.
                fs::remove_file(address)?;
            }
            Ok(_) => return Err(io::Error::new(ErrorKind::AlreadyExists, "the file exists and is not a socket")),
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        let listener = Listener::bind(address)?;
        fs::set_permissions(address, fs::Permissions::from_mode(0o600))?;
        Ok(listener)
    }

    pub fn connect(address: &str) -> io::Result<Stream> {
        Stream::connect(address)
    }

    pub fn remove(address: &str) {
        let _ = fs::remove_file(address);
    }
}

#[cfg(not(unix))]
mod sys {
    //! A TCP socket; the address is `host:port`.
    use std::io;
    pub use std::net::{TcpListener as Listener, TcpStream as Stream};

    pub fn bind(address: &str) -> io::Result<Listener> {
        Listener::bind(address)
    }

    pub fn connect(address: &str) -> io::Result<Stream> {
        Stream::connect(address)
    }

    pub fn remove(_address: &str) {}
}

/// The listening socket. Dropping it removes the socket file; the listener
/// thread lives until the process exits.
pub struct Server {
    address: String,
}

impl Drop for Server {
    fn drop(&mut self) {
        sys::remove(&self.address);
    }
}

/// Starts listening on `address`. Every request arrives on `events` as an
/// `Event::Control`, to be answered on the sender it carries.
pub fn listen(address: &str, events: Sender<Event>) -> Result<Server, String> {
    let listener = sys::bind(address).map_err(|e| format!("cannot listen on {address}: {e}"))?;
    let connections = Arc::new(AtomicUsize::new(0));
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = match stream {
                Ok(stream) => stream,
                Err(e) => {
                    crate::info!("control socket: cannot accept a connection: {e}");
                    // Whatever is wrong, do not spin on it.
                    thread::sleep(Duration::from_secs(1));
                    continue;
                }
            };
            if connections.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
                connections.fetch_sub(1, Ordering::SeqCst);
                // Hear the client out, briefly, so that the answer reaches it.
                read_line(&mut stream, BUSY_READ_LIMIT);
                let busy = Response::Error("too many control connections; try again".to_string());
                let _ = stream.write_all(busy.encode().as_bytes());
                continue;
            }
            let (events, connections) = (events.clone(), connections.clone());
            thread::spawn(move || {
                serve(stream, &events);
                connections.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
    Ok(Server {
        address: address.to_string(),
    })
}

/// What became of reading a client's line.
enum Line {
    Complete(Vec<u8>),
    TooLong,
    /// The client hung up, went quiet or the read failed.
    Missing,
}

fn read_line(stream: &mut sys::Stream, limit: Duration) -> Line {
    let deadline = Instant::now() + limit;
    let mut line = Vec::new();
    let mut too_long = false;
    let mut chunk = [0; 1024];
    loop {
        if let Some(end) = line.iter().position(|byte| *byte == b'\n') {
            line.truncate(end);
            return if too_long { Line::TooLong } else { Line::Complete(line) };
        }
        if line.len() >= MAX_LINE {
            // Read the rest of it all the same, and forget it: an answer
            // sent while the client is still writing would not reach it.
            too_long = true;
            line.clear();
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() || stream.set_read_timeout(Some(left)).is_err() {
            return Line::Missing;
        }
        match stream.read(&mut chunk) {
            Ok(0) => return Line::Missing,
            Ok(count) => line.extend(&chunk[..count]),
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => return Line::Missing,
        }
    }
}

/// Handles one connection: one request in, one answer out.
fn serve(mut stream: sys::Stream, events: &Sender<Event>) {
    let request = match read_line(&mut stream, READ_LIMIT) {
        Line::Complete(line) => Request::decode(&line),
        Line::TooLong => Err(format!("the command is longer than {MAX_LINE} bytes")),
        Line::Missing => return,
    };
    let response = match request {
        Ok(request) => {
            let (reply, answer) = mpsc::channel();
            let later = request.answered_later();
            match events.send(Event::Control { request, reply }) {
                Ok(()) if later => answer
                    .recv()
                    .unwrap_or_else(|_| Response::Error("the bot did not answer".to_string())),
                Ok(()) => answer
                    .recv_timeout(ANSWER_LIMIT)
                    .unwrap_or_else(|_| Response::Error("the bot did not answer".to_string())),
                Err(_) => Response::Error("the bot is shutting down".to_string()),
            }
        }
        Err(reason) => {
            crate::info!("control: bad command: {reason}");
            Response::Error(reason)
        }
    };
    // The client may be gone already; the command has been dealt with.
    let _ = stream.write_all(response.encode().as_bytes());
}

/// Sends one request line to the bot at `address` and reads its answer.
fn exchange(address: &str, line: &str, limit: Option<Duration>) -> Result<Response, String> {
    let failed = |what: &str, e: io::Error| format!("{what} the bot at {address}: {e}");
    let mut stream = sys::connect(address).map_err(|e| failed("cannot reach", e))?;
    stream.write_all(line.as_bytes()).map_err(|e| failed("cannot write to", e))?;
    stream.set_read_timeout(limit).map_err(|e| failed("cannot read from", e))?;
    let mut answer = String::new();
    match stream.read_to_string(&mut answer) {
        Ok(_) if answer.is_empty() => Err(format!("the bot at {address} closed the connection without answering")),
        Ok(_) => Response::decode(&answer),
        Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => Err(format!(
            "no answer from the bot at {address} within {} s",
            limit.map_or(0, |limit| limit.as_secs())
        )),
        Err(e) => Err(failed("cannot read from", e)),
    }
}

/// The `ctl` subcommand: sends `args` as one command to the bot listening
/// on `address` and reports the answer. Returns the exit status.
pub fn client(args: &[String], address: Result<String, String>, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match args.first().map(String::as_str) {
        None => {
            let _ = writeln!(err, "rslbot: ctl needs a command\n\n{CTL_USAGE}");
            return 2;
        }
        Some("-h" | "--help") => {
            let _ = writeln!(out, "{CTL_USAGE}");
            return 0;
        }
        Some(_) => {}
    }
    report(ask(args, address), out, err)
}

/// Sends `args` as one command to the bot listening on `address`, and
/// waits for its answer as `ctl` does.
pub fn ask(args: &[String], address: Result<String, String>) -> Result<Response, String> {
    let line = request_line(args);
    address.and_then(|address| exchange(&address, &line, client_limit(&line)))
}

/// How long `ctl` waits for the answer to `line`: a call and an `if`
/// block as long as they take.
fn client_limit(line: &str) -> Option<Duration> {
    let later = Request::decode(line.as_bytes()).is_ok_and(|request| request.answered_later());
    (!later).then_some(CLIENT_LIMIT)
}

/// Prints an answer as `ctl` does: the text of a success on `out`, an
/// error on `err`. Returns the exit status.
pub fn report(answer: Result<Response, String>, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match answer {
        Ok(Response::Ok(None)) => 0,
        Ok(Response::Ok(Some(text))) => {
            let _ = writeln!(out, "{text}");
            0
        }
        Ok(Response::Error(text)) | Err(text) => {
            let _ = writeln!(err, "rslbot: {text}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_and_an_if_block_are_waited_for_as_long_as_they_take() {
        // Scenario "A call that takes longer than 90 seconds".
        for line in ["call\tslow", "slow", "if\t$globals.mode == quiet\\nsay ready"] {
            assert_eq!(client_limit(line), None, "{line}");
        }
        for line in ["say\thi", "spawn\tcall\tslow", "sub\tslow\tshow"] {
            assert_eq!(client_limit(line), Some(CLIENT_LIMIT), "{line}");
        }
    }
    use crate::autoreply;

    #[test]
    fn names_are_read_exactly() {
        for channel in Channel::ALL {
            assert_eq!(Channel::named(channel.name()), Some(channel));
            assert!(Channel::NAMES.contains(&format!("`{}`", channel.name())));
        }
        for mode in ObjectsMode::ALL {
            assert_eq!(ObjectsMode::named(mode.name()), Some(mode));
            assert!(ObjectsMode::NAMES.contains(&format!("`{}`", mode.name())));
        }
        assert_eq!(Channel::named("friends"), None);
        assert_eq!(Channel::named("Control"), None);
        assert_eq!(ObjectsMode::named("merged"), None);
    }

    fn strings(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    fn text(word: &str) -> String {
        word.to_string()
    }

    #[test]
    fn requests_are_read_from_their_lines() {
        assert_eq!(Request::decode(b"say\thello there"), Ok(Request::Say("hello there".into())));
        assert_eq!(
            Request::decode(b"say\t/1 test message\r"),
            Ok(Request::Say("/1 test message".into()))
        );
        assert_eq!(
            Request::decode(b"im\tJane Doe\tare you there?"),
            Ok(Request::Im {
                to: "Jane Doe".into(),
                text: "are you there?".into(),
                kind: ImType::Default,
            })
        );
        // Escapes carry what a line cannot.
        assert_eq!(Request::decode(b"say\ta\\tb\\nc\\\\d"), Ok(Request::Say("a\tb\nc\\d".into())));
    }

    #[test]
    fn no_line_decodes_to_the_chat_of_an_action() {
        // `Request::Chat` is what an action of a handler says: no
        // interface can send it.
        for line in [
            "chat\t5\t1\thello",
            "chat\thello",
            "say\t/5 open",
            "say\t//again",
            "say\t/shout loud",
            "shout\thello",
            "whisper\thello",
        ] {
            let decoded = Request::decode(line.as_bytes());
            assert!(!matches!(decoded, Ok(Request::Chat { .. })), "{line}: {decoded:?}");
        }
        assert!(Request::decode(b"chat\t5\t1\thello").is_err());
        assert_eq!(Request::decode(b"say\t/5 open"), Ok(Request::Say("/5 open".into())));
    }

    #[test]
    fn movement_requests_are_read_from_their_lines() {
        let text = |s: &str| s.to_string();
        assert_eq!(Request::decode(b"stand"), Ok(Request::Stand));
        assert_eq!(Request::decode(b"unsit"), Ok(Request::Stand));
        assert_eq!(Request::decode(b"sit\tground"), Ok(Request::Sit(text("ground"))));
        assert_eq!(
            Request::decode(b"tp\t128\t128\t25\tBlue\tLagoon"),
            Ok(Request::Tp(vec![
                text("128"),
                text("128"),
                text("25"),
                text("Blue"),
                text("Lagoon")
            ]))
        );
        assert_eq!(
            Request::decode(b"requesttp\tJane Doe"),
            Ok(Request::AskTp {
                to: text("Jane Doe"),
                message: String::new()
            })
        );
        assert_eq!(
            Request::decode(b"sendtp\tJane Doe\tcome\tand see"),
            Ok(Request::SendTp {
                to: text("Jane Doe"),
                message: text("come and see")
            })
        );
        assert_eq!(
            Request::decode(b"accepttp\tjane.doe"),
            Ok(Request::Accept {
                kind: text("tp"),
                who: Some(text("jane.doe")),
                pay: None,
                only: None,
            })
        );
        assert_eq!(Request::decode(b"touch\tabc"), Ok(Request::Touch(text("abc"), Aim::default())));
        assert_eq!(Request::decode(b"home"), Ok(Request::Home));
        assert_eq!(Request::decode(b"persist"), Ok(Request::Persist { location: None, sit: None }));
        assert_eq!(
            Request::decode(b"persist\tcur"),
            Ok(Request::Persist {
                location: Some(text("cur")),
                sit: None
            })
        );
        assert_eq!(
            Request::decode(b"persist\tBlue Lagoon/128/128/25\tstand"),
            Ok(Request::Persist {
                location: Some(text("Blue Lagoon/128/128/25")),
                sit: Some(text("stand"))
            })
        );
        assert_eq!(Request::decode(b"status"), Ok(Request::Status));
        assert_eq!(Request::decode(b"shutdown"), Ok(Request::Shutdown));
        assert!(Request::decode(b"quit").unwrap_err().contains("`shutdown`"));
        assert_eq!(Request::decode(b"shout\tover\there"), Ok(Request::Shout(text("over here"))));
        assert_eq!(Request::decode(b"whisper\tpsst"), Ok(Request::Whisper(text("psst"))));
    }

    #[test]
    fn decodes_the_forms_of_pay() {
        let jane = uuid::Uuid::from_bytes([0x71; 16]);
        assert_eq!(
            Request::decode(b"pay\t10\tavatar\tJane\tDoe"),
            Ok(Request::Pay {
                amount: 10,
                payee: PayTo::Avatar(text("Jane Doe")),
                description: None
            })
        );
        assert_eq!(
            Request::decode(b"pay\t25\tavatar\tjane.doe"),
            Ok(Request::Pay {
                amount: 25,
                payee: PayTo::Avatar(text("jane.doe")),
                description: None
            })
        );
        assert_eq!(
            Request::decode(format!("pay\t10\tobject\t{jane}").as_bytes()),
            Ok(Request::Pay {
                amount: 10,
                payee: PayTo::Object(jane),
                description: None
            })
        );
        for bad in ["pay\t10\tJane Doe", "pay\t10", "pay", "pay\t10\tavatar", "pay\t10\tgroup\tx"] {
            let error = Request::decode(bad.as_bytes()).unwrap_err();
            assert!(
                error.contains("pay AMOUNT avatar AVATAR") && error.contains("pay AMOUNT object UUID"),
                "{bad}: {error}"
            );
        }
        let error = Request::decode(b"pay\t10\tobject\tTip Jar").unwrap_err();
        assert!(error.contains("an object is given by its UUID"), "{error}");
        assert_eq!(
            request_line(&strings(&["pay", "10", "avatar", "Jane", "Doe"])),
            "pay\t10\tavatar\tJane\tDoe\n"
        );
        // A description after the name, its words joined.
        assert_eq!(
            Request::decode(b"pay\t10\tavatar\tJane\tDoe\t-d\tfor\tthe\that"),
            Ok(Request::Pay {
                amount: 10,
                payee: PayTo::Avatar(text("Jane Doe")),
                description: Some(text("for the hat"))
            })
        );
        assert_eq!(
            Request::decode(b"pay\t10\tavatar\tjane.doe\t--desc\tfor the hat"),
            Ok(Request::Pay {
                amount: 10,
                payee: PayTo::Avatar(text("jane.doe")),
                description: Some(text("for the hat"))
            })
        );
        // Not for an object, and not without a payee.
        for bad in [
            format!("pay\t10\tobject\t{jane}\t-d\tthanks"),
            "pay\t10\tavatar\t-d\tthanks".to_string(),
        ] {
            let error = Request::decode(bad.as_bytes()).unwrap_err();
            assert!(error.contains("pay AMOUNT object UUID"), "{bad}: {error}");
        }
        assert_eq!(
            Request::Pay {
                amount: 1,
                payee: PayTo::Object(jane),
                description: None
            }
            .name(),
            "pay"
        );
    }

    #[test]
    fn descriptions_are_one_line_of_at_most_127_bytes() {
        let long = "x".repeat(MAX_DESCRIPTION + 1);
        let line = format!("pay\t10\tavatar\tjane.doe\t-d\t{long}");
        let error = Request::decode(line.as_bytes()).unwrap_err();
        assert!(error.contains("127"), "{error}");
        let just = "é".repeat(63) + "x";
        assert_eq!(just.len(), MAX_DESCRIPTION);
        assert!(Request::decode(format!("pay\t10\tavatar\tjane.doe\t-d\t{just}").as_bytes()).is_ok());
        for bad in [
            "pay\t10\tavatar\tjane.doe\t-d",
            "pay\t10\tavatar\tjane.doe\t-d\t  ",
            "pay\t10\tavatar\tjane.doe\t-d\ta\\nb",
        ] {
            assert!(Request::decode(bad.as_bytes()).is_err(), "{bad}");
        }
    }

    #[test]
    fn amounts_are_whole_positive_numbers_the_grid_takes() {
        for bad in ["0", "-5", "10.5", "L$10", "ten", "3000000000", "+5", " 5", ""] {
            let line = format!("pay\t{bad}\tavatar\tJane Doe");
            let error = Request::decode(line.as_bytes()).unwrap_err();
            assert!(error.contains(&format!("\"{bad}\"")), "{bad}: {error}");
        }
        assert_eq!(parse_amount("2147483647"), Ok(2_147_483_647));
        assert_eq!(parse_amount("007"), Ok(7));
    }

    #[test]
    fn decodes_prices_and_payees() {
        // `give AVATAR ITEM`: two arguments, each one field.
        let line = request_line(&["give".into(), "Jane Doe".into(), "Notecards/Rules".into()]);
        assert_eq!(line, "give\tJane Doe\tNotecards/Rules\n");
        let give = Request::Give {
            to: text("Jane Doe"),
            item: text("Notecards/Rules"),
        };
        assert_eq!(Request::decode(line.trim_end().as_bytes()), Ok(give.clone()));
        assert_eq!(give.name(), "give");
        for wrong in [&b"give\tJane Doe"[..], b"give\tJane\tDoe\tNotecards/Rules", b"give"] {
            let reason = Request::decode(wrong).unwrap_err();
            assert!(
                reason.contains("give AVATAR ITEM") && reason.starts_with("`give` takes 2 arguments"),
                "{reason}"
            );
        }
        assert!(CTL_USAGE.contains("rslbot ctl give AVATAR ITEM\n"));
        assert!(help().contains("\ngive AVATAR ITEM\n"));
        assert!(COMMANDS.contains(&"give") && check_sub_name("give").is_err());
        assert_eq!(Request::decode(b"prices\tabc"), Ok(Request::Prices(text("abc"))));
        assert!(Request::decode(b"prices").unwrap_err().contains("`prices` takes 1 argument"));
        assert_eq!(Request::decode(b"payees"), Ok(Request::Payees));
        assert!(Request::decode(b"payees\tall").unwrap_err().contains("`payees` takes no arguments"));
        assert_eq!((Request::Prices(text("x")).name(), Request::Payees.name()), ("prices", "payees"));
        for line in [
            "rslbot ctl pay AMOUNT avatar AVATAR... [-d DESCRIPTION...]",
            "rslbot ctl pay AMOUNT object UUID",
            "rslbot ctl prices UUID",
            "rslbot ctl payees",
        ] {
            assert!(CTL_USAGE.contains(&format!("{line}\n")), "{line}");
        }
    }

    #[test]
    fn movement_requests_with_the_wrong_arguments_are_refused() {
        assert!(Request::decode(b"stand\tup").unwrap_err().contains("`stand` takes no arguments"));
        assert!(Request::decode(b"shutdown\tnow").unwrap_err().contains("`shutdown`"));
        assert!(Request::decode(b"sit").unwrap_err().contains("`sit` takes 1 argument, not 0"));
        assert!(Request::decode(b"sit\ta\tb").unwrap_err().contains("`sit`"));
        assert!(Request::decode(b"tp\t128").unwrap_err().contains("at least 2 arguments, not 1"));
        assert!(Request::decode(b"requesttp").unwrap_err().contains("at least 1 argument, not 0"));
        assert!(Request::decode(b"sendtp").unwrap_err().contains("`sendtp`"));
        assert!(Request::decode(b"accepttp\ta\tb").unwrap_err().contains("`accepttp`"));
        assert!(Request::decode(b"touch").unwrap_err().contains("`touch`"));
        assert!(Request::decode(b"shout").unwrap_err().contains("`shout`"));
        assert!(Request::decode(b"home\tnow").unwrap_err().contains("`home` takes no arguments"));
        // An unquoted region name of two words makes three arguments.
        let reason = Request::decode(b"persist\tBlue\tLagoon/128/128/25\tstand").unwrap_err();
        assert!(
            reason.contains("`persist`") && reason.contains("not 3") && reason.contains("quoted"),
            "{reason}"
        );
    }

    #[test]
    fn scan_requests_keep_their_arguments_for_the_bot_to_read() {
        assert_eq!(Request::decode(b"scan"), Ok(Request::Scan(vec![])));
        assert_eq!(
            Request::decode(b"scan	96	-n	park bench	-s"),
            Ok(Request::Scan(strings(&["96", "-n", "park bench", "-s"])))
        );
        assert_eq!(Request::Scan(vec![]).name(), "scan");
        // The client passes options on as they are.
        assert_eq!(
            request_line(&strings(&["scan", "20", "--name", "park bench", "-a"])),
            "scan	20	--name	park bench	-a
"
        );
        assert!(CTL_USAGE.contains("rslbot ctl scan [objects] [DISTANCE] [FILTER...]"));
        assert!(CTL_USAGE.contains("rslbot ctl scan avatars [DISTANCE]"));
        assert_eq!(
            Request::decode(b"scan\tavatars\tchat"),
            Ok(Request::Scan(strings(&["avatars", "chat"])))
        );
        // `--of` and its UUID are passed on like every filter, and the
        // usage says what it is.
        assert_eq!(
            Request::decode(b"scan\t-t\t--of\t0c1b2f6e-0000-4000-8000-000000000001"),
            Ok(Request::Scan(strings(&["-t", "--of", "0c1b2f6e-0000-4000-8000-000000000001"])))
        );
        assert!(CTL_USAGE.contains("`--of UUID` for the prims directly under one thing only"));
    }

    #[test]
    fn tplm_takes_one_landmark() {
        // A path with a space is one field, from `ctl` and from a line.
        assert_eq!(
            Request::decode(b"tplm\tLandmarks/Club entrance"),
            Ok(Request::Tplm("Landmarks/Club entrance".into()))
        );
        assert_eq!(
            request_line(&strings(&["tplm", "Landmarks/Club entrance"])),
            "tplm\tLandmarks/Club entrance\n"
        );
        let typed = request_line(&split("tplm \"Landmarks/Club entrance\"").unwrap());
        assert_eq!(
            Request::decode(typed.as_bytes()),
            Ok(Request::Tplm("Landmarks/Club entrance".into()))
        );
        let uuid = "0c1b2f6e-0000-4000-8000-000000000001";
        assert_eq!(Request::decode(format!("tplm\t{uuid}").as_bytes()), Ok(Request::Tplm(uuid.into())));
        // None, and more than one.
        let none = Request::decode(b"tplm").unwrap_err();
        assert!(none.contains("`tplm` takes 1 argument, not 0"), "{none}");
        let two = Request::decode(b"tplm\tLandmarks\tClub").unwrap_err();
        assert!(two.contains("`tplm` takes 1 argument, not 2"), "{two}");
        assert_eq!(Request::Tplm("x".into()).name(), "tplm");
        // `rslbot ctl` and `help` list it with the commands that move.
        assert!(CTL_USAGE.contains("rslbot ctl tplm LANDMARK\n"));
        assert!(help().contains("tplm LANDMARK"));
        assert!(CTL_USAGE.contains("`stand`, `sit`, `tp`, `tplm`, `requesttp` and `accept tp` move the avatar"));
    }

    #[test]
    fn friends_takes_no_arguments() {
        assert_eq!(Request::decode(b"friends"), Ok(Request::Friends));
        assert_eq!(Request::Friends.name(), "friends");
        let error = Request::decode(b"friends\tonline").unwrap_err();
        assert!(error.contains("`friends` takes no arguments"), "{error}");
        assert!(CTL_USAGE.contains("rslbot ctl friends\n"));
    }

    #[test]
    fn profile_takes_an_avatar() {
        let text = |s: &str| s.to_string();
        assert_eq!(Request::decode(b"profile\tJane\tDoe"), Ok(Request::Profile(text("Jane Doe"))));
        assert_eq!(Request::decode(b"profile\tJane Doe"), Ok(Request::Profile(text("Jane Doe"))));
        assert_eq!(Request::decode(b"profile\tjane.doe"), Ok(Request::Profile(text("jane.doe"))));
        assert_eq!(Request::Profile(text("x")).name(), "profile");
        assert!(Request::decode(b"profile")
            .unwrap_err()
            .contains("`profile` takes at least 1 argument"));
        assert!(CTL_USAGE.contains("rslbot ctl profile AVATAR"));
    }

    #[test]
    fn inventory_requests_are_read_from_their_lines() {
        let text = |s: &str| s.to_string();
        assert_eq!(Request::decode(b"inventory"), Ok(Request::Inventory(vec![])));
        assert_eq!(
            Request::decode(b"inventory\t-a\tObjects/Bot gear\t-n"),
            Ok(Request::Inventory(vec![text("-a"), text("Objects/Bot gear"), text("-n")]))
        );
        assert_eq!(
            Request::decode(b"attach\tObjects/Radio"),
            Ok(Request::Attach {
                item: text("Objects/Radio"),
                part: None
            })
        );
        // The words after the item are the body part.
        assert_eq!(
            Request::decode(b"attach\tObjects/Radio\tleft\thand"),
            Ok(Request::Attach {
                item: text("Objects/Radio"),
                part: Some(text("left hand"))
            })
        );
        assert_eq!(
            Request::decode(b"attach\tObjects/Radio\t5"),
            Ok(Request::Attach {
                item: text("Objects/Radio"),
                part: Some(text("5"))
            })
        );
        assert_eq!(
            Request::decode(b"wear\tClothing/Blue shirt"),
            Ok(Request::Wear(text("Clothing/Blue shirt")))
        );
        assert_eq!(
            Request::decode(b"detach\tObjects/Radio"),
            Ok(Request::Detach(text("Objects/Radio")))
        );
        assert_eq!(Request::decode(b"detach\tleft\thand"), Ok(Request::Detach(text("left hand"))));
        // `unwear` is `detach` under another name.
        assert_eq!(Request::decode(b"unwear\tObjects/Radio"), Request::decode(b"detach\tObjects/Radio"));
        assert_eq!(Request::decode(b"unwear\tshirt"), Ok(Request::Detach(text("shirt"))));
        assert_eq!(
            Request::decode(b"anim\tplay\tAnimations/Dance"),
            Ok(Request::Anim {
                stop: false,
                item: text("Animations/Dance")
            })
        );
        assert_eq!(
            Request::decode(b"anim\tstop\tAnimations/Dance"),
            Ok(Request::Anim {
                stop: true,
                item: text("Animations/Dance")
            })
        );
        assert_eq!(Request::decode(b"sound\tSounds/Bell"), Ok(Request::Sound(text("Sounds/Bell"))));
        // A path's escapes arrive as the client wrote them.
        assert_eq!(
            Request::decode(b"sound\tSounds/Ding\\\\/Dong"),
            Ok(Request::Sound(text("Sounds/Ding\\/Dong")))
        );
    }

    #[test]
    fn a_ding_is_a_file_and_its_sinks() {
        use crate::ding::Sink;
        assert_eq!(
            Request::decode(b"ding\tbell.ogg\tlocal\tweb"),
            Ok(Request::Ding {
                file: text("bell.ogg"),
                sinks: vec![Sink::Local, Sink::Web]
            })
        );
        // A sink given twice counts once, where it first stands.
        assert_eq!(
            Request::decode(b"ding\tbell.ogg\tweb\tlocal\tweb"),
            Ok(Request::Ding {
                file: text("bell.ogg"),
                sinks: vec![Sink::Web, Sink::Local]
            })
        );
        // The file is checked when the ding is carried out.
        assert!(Request::decode(b"ding\t../x\tlocal").is_ok());
        assert_eq!(Request::decode(b"ding\tbell.ogg\tweb").unwrap().name(), "ding");
    }

    #[test]
    fn a_ding_without_a_sink_or_with_an_unknown_one_is_refused() {
        for bad in [&b"ding"[..], b"ding\tbell.ogg"] {
            let msg = Request::decode(bad).unwrap_err();
            assert!(msg.contains("`ding FILE SINK [SINK...]`"), "{msg}");
        }
        let msg = Request::decode(b"ding\tbell.ogg\tlocal\tphone").unwrap_err();
        assert!(msg.contains("`phone`") && msg.contains("`local`") && msg.contains("`web`"), "{msg}");
    }

    #[test]
    fn inventory_requests_with_the_wrong_arguments_are_refused() {
        assert!(Request::decode(b"attach")
            .unwrap_err()
            .contains("`attach` takes at least 1 argument"));
        assert!(Request::decode(b"wear").unwrap_err().contains("`wear` takes 1 argument, not 0"));
        assert!(Request::decode(b"wear\tBlue\tshirt").unwrap_err().contains("`wear`"));
        assert!(Request::decode(b"detach").unwrap_err().contains("`detach`"));
        assert!(Request::decode(b"unwear").unwrap_err().contains("`unwear`"));
        assert!(Request::decode(b"sound").unwrap_err().contains("`sound`"));
        assert!(Request::decode(b"sound\ta\tb").unwrap_err().contains("`sound`"));
        // `anim` is `play` or `stop` and one item, nothing else.
        for bad in [
            &b"anim"[..],
            b"anim\tplay",
            b"anim\tstop",
            b"anim\tpause\tAnimations/Dance",
            b"anim\tplay\tAnimations/Dance\tnow",
            b"anim\tAnimations/Dance\tplay",
            b"anim\tPlay\tAnimations/Dance",
        ] {
            let reason = Request::decode(bad).unwrap_err();
            assert!(reason.contains("`play ITEM`") && reason.contains("`stop ITEM`"), "{reason}");
        }
    }

    #[test]
    fn rlv_requests_are_read_from_their_lines() {
        let read = |line: &str| Request::decode(line.as_bytes());
        assert_eq!(read("rlv\tmode\ton"), Ok(Request::Rlv(RlvRequest::Mode(RlvMode::On))));
        assert_eq!(read("rlv\tmode\toff\n"), Ok(Request::Rlv(RlvRequest::Mode(RlvMode::Off))));
        assert_eq!(read("rlv\tmode\toverride"), Ok(Request::Rlv(RlvRequest::Mode(RlvMode::Override))));
        assert_eq!(read("rlv\treset"), Ok(Request::Rlv(RlvRequest::Reset)));
        let overridden = |sit, tp| Ok(Request::Rlv(RlvRequest::PersistOverride { sit, tp }));
        assert_eq!(read("rlv\tpersist\toverride\tnone"), overridden(false, false));
        assert_eq!(read("rlv\tpersist\toverride\tsit"), overridden(true, false));
        assert_eq!(read("rlv\tpersist\toverride\ttp"), overridden(false, true));
        assert_eq!(read("rlv\tpersist\toverride\ttp\tsit"), overridden(true, true));
        // A word given twice counts once.
        assert_eq!(read("rlv\tpersist\toverride\ttp\ttp"), overridden(false, true));
        assert_eq!(read("rlv\tpersist\tfollow"), Ok(Request::Rlv(RlvRequest::Persist(true))));
        assert_eq!(read("rlv\tpersist\tdrop"), Ok(Request::Rlv(RlvRequest::Persist(false))));
        assert_eq!(read("rlv\tstatus"), Ok(Request::Rlv(RlvRequest::Status)));
        assert_eq!(
            read("rlv\tcmd\t@versionnum=5"),
            Ok(Request::Rlv(RlvRequest::Cmd("@versionnum=5".to_string())))
        );
        // The words of a command are joined: a region name may have spaces.
        let line = request_line(&strings(&["rlv", "cmd", "@tpto:Blue", "Lagoon/128/100/25=force"]));
        assert_eq!(
            read(&line),
            Ok(Request::Rlv(RlvRequest::Cmd("@tpto:Blue Lagoon/128/100/25=force".to_string())))
        );
    }

    #[test]
    fn rlv_requests_with_the_wrong_arguments_are_refused() {
        let refused = |line: &str| Request::decode(line.as_bytes()).unwrap_err();
        for line in ["rlv", "rlv\trestrictions", "rlv\ton"] {
            let reason = refused(line);
            assert!(
                reason.contains("`mode on|off|override`") && reason.contains("`reset`") && reason.contains("`cmd COMMAND`"),
                "{line}: {reason}"
            );
        }
        for line in ["rlv\tmode", "rlv\tmode\tmaybe", "rlv\tmode\ton\toff", "rlv\tmode\tOn"] {
            assert_eq!(refused(line), "`rlv mode` takes `on`, `off` or `override`", "{line}");
        }
        for line in ["rlv\tpersist", "rlv\tpersist\tkeep", "rlv\tpersist\tfollow\tdrop"] {
            assert_eq!(refused(line), "`rlv persist` takes `follow`, `drop` or `override`", "{line}");
        }
        for line in [
            "rlv\tpersist\toverride",
            "rlv\tpersist\toverride\tstand",
            "rlv\tpersist\toverride\tnone\ttp",
            "rlv\tpersist\toverride\tsit\tnone",
            "rlv\tpersist\toverride\tTP",
        ] {
            let reason = refused(line);
            assert!(
                reason.contains("`none`") && reason.contains("`sit`") && reason.contains("`tp`"),
                "{line}: {reason}"
            );
        }
        assert_eq!(refused("rlv\treset\tall"), "`rlv reset` takes no arguments");
        assert_eq!(refused("rlv\tstatus\tnow"), "`rlv status` takes no arguments");
        assert!(refused("rlv\tcmd").contains("`rlv cmd` takes an RLV command"));
    }

    #[test]
    fn accept_and_perms_requests_are_read_from_their_lines() {
        let read = |line: &str| Request::decode(line.as_bytes());
        let accept = |kind: &str, who: Option<&str>| {
            Ok(Request::Accept {
                kind: kind.to_string(),
                who: who.map(str::to_string),
                pay: None,
                only: None,
            })
        };
        assert_eq!(read("accept\ttp"), accept("tp", None));
        assert_eq!(read("accept\ttp\tJane Doe\n"), accept("tp", Some("Jane Doe")));
        assert_eq!(
            read("accept\tanim\t01234567-9abc-defe-dcba-987654321000"),
            accept("anim", Some("01234567-9abc-defe-dcba-987654321000"))
        );
        // The kind is read later, where the kinds are known.
        assert_eq!(read("accept\tmoney"), accept("money", None));
        // The older name of `accept tp`, with its avatar optional now.
        assert_eq!(read("accepttp"), accept("tp", None));
        assert_eq!(read("accepttp\tJane Doe"), accept("tp", Some("Jane Doe")));

        assert_eq!(read("perms\tstatus"), Ok(Request::Perms(PermsRequest::Status)));
        assert_eq!(
            read("perms\tautoaccept\tinventory\t01234567-9abc-defe-dcba-987654321000\tAvatar1"),
            Ok(Request::Perms(PermsRequest::Autoaccept {
                kind: "inventory".to_string(),
                who: strings(&["01234567-9abc-defe-dcba-987654321000", "Avatar1"]),
            }))
        );
        assert_eq!(
            read("perms\trevoke\tanim\tall"),
            Ok(Request::Perms(PermsRequest::Revoke {
                kind: "anim".to_string(),
                who: strings(&["all"]),
            }))
        );
    }

    #[test]
    fn group_requests_are_read_from_their_lines() {
        let read = |line: &str| Request::decode(line.as_bytes());
        let group = |request| Ok(Request::Group(request));
        let uuid = "01234567-9abc-defe-dcba-987654321000";
        let id = uuid::Uuid::parse_str(uuid).unwrap();
        assert_eq!(read("group\tlist"), group(GroupRequest::List));
        assert_eq!(read("group\tinvitations"), group(GroupRequest::Invitations));
        assert_eq!(
            read("group\tactivate\tNight\tOwls"),
            group(GroupRequest::Activate("Night Owls".into()))
        );
        assert_eq!(
            read("group\tactivate\tNight Owls"),
            group(GroupRequest::Activate("Night Owls".into()))
        );
        assert_eq!(read("group\tactivate\tnone"), group(GroupRequest::Activate("none".into())));
        assert_eq!(
            read("group\tinvite\tBuilders\tJane Doe"),
            group(GroupRequest::Invite {
                group: "Builders".into(),
                avatar: "Jane Doe".into()
            })
        );
        assert_eq!(
            read("group\tchat\tNight Owls\tsee\tyou"),
            group(GroupRequest::Chat {
                group: "Night Owls".into(),
                text: "see you".into()
            })
        );
        assert_eq!(read("group\tinfo\tNight\tOwls"), group(GroupRequest::Info("Night Owls".into())));
        assert_eq!(read("group\tleave\tNight\tOwls"), group(GroupRequest::Leave("Night Owls".into())));
        assert_eq!(read("group\tleave\tNight Owls"), group(GroupRequest::Leave("Night Owls".into())));
        assert_eq!(read("group\tleave\tDancers").unwrap().name(), "group leave");
        assert_eq!(
            read(&format!("group\tjoin\t{uuid}")),
            group(GroupRequest::Join { group: id, pay: None })
        );
        assert_eq!(
            read(&format!("group\tjoin\t{uuid}\t--pay\t300")),
            group(GroupRequest::Join { group: id, pay: Some(300) })
        );
        assert_eq!(
            read(&format!("group\tjoin\t--pay\t0\t{uuid}")),
            group(GroupRequest::Join { group: id, pay: Some(0) })
        );
        assert!(read("group\tjoin\tx").unwrap_err().contains("by its UUID"));
        assert_eq!(read("group\tlist").unwrap().name(), "group list");
        // `ctl` makes one argument of a message's words, as for `im`.
        let line = request_line(&strings(&["group", "chat", "Night Owls", "see", "you"]));
        assert_eq!(line, "group\tchat\tNight Owls\tsee you\n");
    }

    #[test]
    fn malformed_group_requests_are_refused() {
        let refused = |line: &str| Request::decode(line.as_bytes()).unwrap_err();
        for line in ["group", "group\tfly", "group\tList"] {
            assert!(refused(line).contains("`group list`"), "{line}: {}", refused(line));
        }
        let uuid = "01234567-9abc-defe-dcba-987654321000";
        assert!(refused("group\tjoin\tDancers").contains("a group is joined by its UUID, not \"Dancers\""));
        assert!(refused(&format!("group\tjoin\t{uuid}\t--pay")).contains("`--pay` needs the sum"));
        let reason = refused(&format!("group\tjoin\t{uuid}\t--pay\t10.5"));
        assert!(reason.contains("\"10.5\""), "{reason}");
        assert!(refused(&format!("group\tjoin\t{uuid}\t--pay\t2147483648")).contains("2147483648"));
        assert!(refused("group\tchat\tBuilders").contains("a group and a message"));
        assert!(refused("group\tlist\tnow").contains("takes no arguments"));
        assert!(refused("group\tinvite\tBuilders").contains("a group and an avatar"));
        assert!(refused("group\tactivate").contains("a group"));
        assert!(refused("group\tinfo").contains("a group"));
        assert!(refused("group\tleave").contains("`group leave` takes a group"));
        assert!(refused("group\tfly").contains("`group leave GROUP`"));
    }

    #[test]
    fn dialog_commands_are_read() {
        let read = |line: &str| Request::decode(line.as_bytes());
        let dialog = |request| Ok(Request::Dialog(request));
        let answer = |which: &str, label: &str, index: Option<&str>| {
            Ok(Request::Dialog(DialogRequest::Answer {
                which: which.into(),
                label: label.into(),
                index: index.map(str::to_string),
            }))
        };
        assert_eq!(read("dialog\tlist"), dialog(DialogRequest::List { all: false }));
        assert_eq!(read("dialog\tlist\tall"), dialog(DialogRequest::List { all: true }));
        assert_eq!(read("dialog\tanswer\t6\tGreen"), answer("6", "Green", None));
        assert_eq!(read("dialog\tanswer\tlast\tNot now"), answer("last", "Not now", None));
        // An empty label is kept: it stands for the button at the index,
        // and alone for the empty text of a text box.
        assert_eq!(read("dialog\tanswer\t6\t\t2"), answer("6", "", Some("2")));
        assert_eq!(read("dialog\tanswer\t8\t"), answer("8", "", None));
        assert_eq!(read("dialog\tanswer\t6\tRed\t2"), answer("6", "Red", Some("2")));
        // A text with a line end travels escaped.
        assert_eq!(read("dialog\tanswer\t8\ta\\nb"), answer("8", "a\nb", None));
        assert_eq!(read("dialog\tignore\tjane.doe"), dialog(DialogRequest::Ignore("jane.doe".into())));
        assert_eq!(read("dialog\tlist").unwrap().name(), "dialog list");
        assert_eq!(read("dialog\tanswer\t6\tx").unwrap().name(), "dialog answer");
        assert_eq!(read("dialog\tignore\t6").unwrap().name(), "dialog ignore");
    }

    #[test]
    fn malformed_dialog_commands_name_the_forms() {
        let refused = |line: &str| Request::decode(line.as_bytes()).unwrap_err();
        for line in [
            "dialog",
            "dialog\tshow",
            "dialog\tlist\teverything",
            "dialog\tlist\tall\tall",
            "dialog\tanswer",
            "dialog\tanswer\t6",
            "dialog\tanswer\t6\tRed\t2\t3",
            "dialog\tignore",
            "dialog\tignore\t6\t7",
        ] {
            let reason = refused(line);
            for form in [
                "`dialog list [all]`",
                "`dialog answer WHICH LABEL [INDEX]`",
                "`dialog ignore WHICH`",
            ] {
                assert!(reason.contains(form), "{line}: {reason}");
            }
        }
    }

    #[test]
    fn ctl_passes_an_empty_label_on() {
        let line = request_line(&strings(&["dialog", "answer", "6", "", "2"]));
        assert_eq!(line, "dialog\tanswer\t6\t\t2\n");
        assert_eq!(
            Request::decode(line.as_bytes()),
            Ok(Request::Dialog(DialogRequest::Answer {
                which: "6".into(),
                label: String::new(),
                index: Some("2".into()),
            }))
        );
    }

    #[test]
    fn accept_group_and_decline_are_read() {
        let read = |line: &str| Request::decode(line.as_bytes());
        let accept = |who: Option<&str>, pay| {
            Ok(Request::Accept {
                kind: "group".into(),
                who: who.map(str::to_string),
                pay,
                only: None,
            })
        };
        assert_eq!(read("accept\tgroup"), accept(None, None));
        assert_eq!(read("accept\tgroup\tBuilders"), accept(Some("Builders"), None));
        assert_eq!(read("accept\tgroup\tBuilders\t--pay\t250"), accept(Some("Builders"), Some(250)));
        assert_eq!(read("accept\tgroup\t--pay\t250\tJane Doe"), accept(Some("Jane Doe"), Some(250)));
        assert_eq!(read("accept\tgroup\t--pay\t250"), accept(None, Some(250)));
        assert!(read("accept\tgroup\ta\tb")
            .unwrap_err()
            .contains("`accept group [WHO] [--pay SUM]`"));
        assert!(read("accept\tgroup\t--pay\tlots").unwrap_err().contains("\"lots\""));
        let decline = |kind: &str, who: Option<&str>| {
            Ok(Request::Decline {
                kind: kind.into(),
                who: who.map(str::to_string),
            })
        };
        assert_eq!(read("decline\tgroup"), decline("group", None));
        assert_eq!(read("decline\tgroup\tJane Doe"), decline("group", Some("Jane Doe")));
        assert!(read("decline\tgroup\t--pay\t5").unwrap_err().contains("no `--pay`"));
        assert!(read("decline\tgroup\ta\tb").unwrap_err().contains("`decline group [WHO]`"));
        assert_eq!(read("decline\tgroup").unwrap().name(), "decline");
    }

    #[test]
    fn touch_takes_a_face_and_a_point() {
        let read = |line: &str| Request::decode(line.as_bytes());
        let touch = |face, at| Ok(Request::Touch("abc".into(), Click { face, at }.into()));
        // Without them, the middle of face 0.
        assert_eq!(read("touch\tabc"), touch(0, [0.5, 0.5]));
        assert_eq!(read("touch\tabc\t--face\t2"), touch(2, [0.5, 0.5]));
        assert_eq!(read("touch\tabc\t--at\t0.5,0.9"), touch(0, [0.5, 0.9]));
        // Both, in either order, before or after the object.
        assert_eq!(read("touch\tabc\t--face\t8\t--at\t0,1"), touch(8, [0.0, 1.0]));
        assert_eq!(read("touch\t--at\t0.25, 0.75\t--face\t0\tabc"), touch(0, [0.25, 0.75]));
        for (line, said) in [
            ("touch", "takes 1 argument, not 0"),
            ("touch\ta\tb", "not also \"b\""),
            ("touch\tabc\t--face", "`--face` takes the number of a face"),
            ("touch\tabc\t--face\t9", "\"9\" is not the number of a face"),
            ("touch\tabc\t--face\t-1", "\"-1\" is not the number of a face"),
            ("touch\tabc\t--face\t+1", "\"+1\" is not the number of a face"),
            ("touch\tabc\t--face\ttwo", "from 0 to 8"),
            ("touch\tabc\t--face\t1\t--face\t2", "`--face` is given twice"),
            ("touch\tabc\t--at", "`--at` takes a point on the face"),
            ("touch\tabc\t--at\t0.5", "\"0.5\" is not a point on a face"),
            ("touch\tabc\t--at\t0.5,1.5", "two numbers from 0 to 1"),
            ("touch\tabc\t--at\t0.5,-0.1", "is not a point on a face"),
            ("touch\tabc\t--at\t0.5,x", "is not a point on a face"),
            ("touch\tabc\t--at\t1,2,3", "is not a point on a face"),
            ("touch\tabc\t--at\t0,0\t--at\t1,1", "`--at` is given twice"),
        ] {
            let error = read(line).unwrap_err();
            assert!(error.contains(said), "{line}: {error}");
        }
        assert!(help().contains("touch UUID [--prim NAME] [--face N] [--at U,V]\n"));
        assert_eq!(read("touch\tabc").unwrap().name(), "touch");
    }

    // Scenarios "Malformed prim" and "Options in any order" of
    // `avatar-commands`.
    #[test]
    fn touch_takes_the_name_of_a_prim() {
        let read = |line: &str| Request::decode(line.as_bytes());
        let aimed = |prim: &str, face| {
            let click = Click { face, ..Click::default() };
            Ok(Request::Touch(
                "abc".into(),
                Aim {
                    prim: Some(prim.into()),
                    click,
                },
            ))
        };
        assert_eq!(read("touch\tabc\t--prim\tPlay"), aimed("Play", 0));
        // Kept as written but for the blanks around it.
        assert_eq!(read("touch\tabc\t--prim\t Next Page "), aimed("Next Page", 0));
        assert_eq!(
            read("touch\t--face\t3\t--prim\tPlay\tabc"),
            read("touch\tabc\t--prim\tPlay\t--face\t3")
        );
        assert_eq!(read("touch\tabc\t--prim\tPlay\t--face\t3"), aimed("Play", 3));
        for (line, said) in [
            ("touch\tabc\t--prim", "`--prim` takes one name"),
            ("touch\tabc\t--prim\t", "`--prim` takes one name"),
            ("touch\tabc\t--prim\t  ", "`--prim` takes one name"),
            ("touch\tabc\t--prim\tA\t--prim\tB", "`--prim` is given twice"),
            ("touch\t--prim\tA", "takes 1 argument, not 0"),
        ] {
            let error = read(line).unwrap_err();
            assert!(error.contains(said), "{line}: {error}");
        }
    }

    #[test]
    fn decline_addfriend_and_perms_waiting_are_read() {
        let read = |line: &str| Request::decode(line.as_bytes());
        let decline = |kind: &str, who: Option<&str>| {
            Ok(Request::Decline {
                kind: kind.into(),
                who: who.map(str::to_string),
            })
        };
        // The kind and whom it names are read by the command, as `accept`'s.
        assert_eq!(read("decline\ttp"), decline("tp", None));
        assert_eq!(read("decline\ttp\tJane Doe"), decline("tp", Some("Jane Doe")));
        assert_eq!(read("decline\tinventory\t#5"), decline("inventory", Some("#5")));
        assert_eq!(read("decline\tmoney"), decline("money", None));
        for line in ["decline", "decline\ttp\tJane\tDoe"] {
            assert!(read(line).unwrap_err().contains("`decline KIND [WHO]`"), "{line}");
        }
        // A number reaches `accept` as it was written, from a line of the
        // control socket and from one the console or the gateway split.
        let accepted = Ok(Request::Accept {
            kind: "tp".into(),
            who: Some("#7".into()),
            pay: None,
            only: None,
        });
        assert_eq!(read("accept\ttp\t#7"), accepted);
        for line in ["accept tp #7", "accept tp \"#7\""] {
            let words = split(line).unwrap();
            assert_eq!(read(&words.join("\t")), accepted, "{line}");
        }

        let addfriend = |to: &str, message: &str| {
            Ok(Request::AddFriend {
                to: to.into(),
                message: message.into(),
            })
        };
        assert_eq!(read("addfriend\tAnn Poe"), addfriend("Ann Poe", ""));
        assert_eq!(
            read("addfriend\tAnn Poe\twe met\tat the club"),
            addfriend("Ann Poe", "we met at the club")
        );
        assert!(read("addfriend").unwrap_err().contains("`addfriend`"));
        assert_eq!(read("addfriend\tAnn Poe").unwrap().name(), "addfriend");

        assert_eq!(read("perms\twaiting"), Ok(Request::Perms(PermsRequest::Waiting)));
        assert!(read("perms\twaiting\ttp")
            .unwrap_err()
            .contains("`perms waiting` takes no arguments"));
        assert!(read("perms\tlist").unwrap_err().contains("`waiting`"));
        for line in ["decline KIND [WHO]", "addfriend AVATAR [MESSAGE...]", "perms waiting"] {
            assert!(help().contains(&format!("{line}\n")), "{line}");
        }
    }

    #[test]
    fn help_lists_the_group_lines() {
        let help = help();
        for line in [
            "group list | invitations",
            "group activate GROUP | none",
            "group invite GROUP AVATAR",
            "group chat GROUP MESSAGE...",
            "group info GROUP",
            "group join UUID [--pay SUM]",
            "group leave GROUP",
            "accept group [WHO] [--pay SUM]",
            "decline group [WHO]",
        ] {
            assert!(help.contains(&format!("{line}\n")), "{line}");
        }
    }

    #[test]
    fn autoreply_requests_are_read() {
        let read = |line: &str| Request::decode(line.as_bytes());
        let auto = |request| Ok(Request::Autoreply(request));
        assert_eq!(
            read("autoreply\tmessage\tNew autoreply from the bot"),
            auto(AutoreplyRequest::Message("New autoreply from the bot".to_string()))
        );
        assert_eq!(
            read("autoreply\tmessage\tback\tin\tan\thour"),
            auto(AutoreplyRequest::Message("back in an hour".to_string()))
        );
        assert_eq!(read("autoreply\tpause\t30m"), auto(AutoreplyRequest::Pause("30m".to_string())));
        assert_eq!(read("autoreply\trefresh"), auto(AutoreplyRequest::Refresh));
        assert_eq!(read("autoreply\ton"), auto(AutoreplyRequest::On));
        assert_eq!(read("autoreply\toff"), auto(AutoreplyRequest::Off));
        assert_eq!(read("autoreply\tstatus"), auto(AutoreplyRequest::Status));
        assert_eq!(read("autoreply\tstatus").unwrap().name(), "autoreply");
    }

    #[test]
    fn malformed_autoreply_requests_are_refused() {
        let refused = |line: &str| Request::decode(line.as_bytes()).unwrap_err();
        for line in ["autoreply", "autoreply\tclear", "autoreply\tOn"] {
            let reason = refused(line);
            assert!(
                reason.contains("`message TEXT...`") && reason.contains("`status`"),
                "{line}: {reason}"
            );
        }
        assert!(refused("autoreply\tmessage").contains("text"));
        for line in ["autoreply\tpause", "autoreply\tpause\t1h\t30m"] {
            assert!(refused(line).contains("`autoreply pause` takes 1 argument"), "{line}");
        }
        for form in ["refresh", "on", "off", "status"] {
            assert_eq!(
                refused(&format!("autoreply\t{form}\tnow")),
                format!("`autoreply {form}` takes no arguments")
            );
        }
    }

    #[test]
    fn malformed_accept_and_perms_requests_are_refused() {
        let refused = |line: &str| Request::decode(line.as_bytes()).unwrap_err();
        for line in ["accept", "accept\ttp\tJane\tDoe"] {
            assert!(refused(line).contains("`accept KIND [WHO]`"), "{line}");
        }
        assert!(refused("accepttp\ta\tb").contains("`accepttp` takes at most 1 argument"));
        for line in ["perms", "perms\tlist", "perms\tStatus"] {
            let reason = refused(line);
            assert!(
                reason.contains("`autoaccept KIND all|WHO...`") && reason.contains("`status`"),
                "{line}: {reason}"
            );
        }
        assert_eq!(refused("perms\tstatus\tnow"), "`perms status` takes no arguments");
        for line in ["perms\tautoaccept", "perms\tautoaccept\tanim"] {
            assert!(refused(line).contains("`perms autoaccept KIND all|WHO...`"), "{line}");
        }
        for line in ["perms\trevoke", "perms\trevoke\tanim"] {
            assert!(refused(line).contains("`perms revoke KIND all|WHO...`"), "{line}");
        }
    }

    #[test]
    fn bad_requests_are_refused_with_a_reason() {
        // A word that is no command is a call that whoever knows the subs
        // settles; one that is no sub's name is unknown at once.
        assert_eq!(
            Request::decode(b"dance\twith\tme"),
            Ok(Request::Call {
                name: "dance".to_string(),
                args: vec!["with".to_string(), "me".to_string()],
                explicit: false
            })
        );
        let error = Request::decode(b"da.nce").unwrap_err();
        assert!(error.contains("unknown command `da.nce`") && error.contains("`call"), "{error}");
        assert!(Request::decode(b"").unwrap_err().contains("no command"));
        assert!(Request::decode(b"say").unwrap_err().contains("1 argument,"));
        assert!(Request::decode(b"say\ta\tb").unwrap_err().contains("`say`"));
        assert!(Request::decode(b"im\tJane Doe").unwrap_err().contains("2 arguments, not 1"));
        assert!(Request::decode(b"im\ta\tb\tc").unwrap_err().contains("`im`"));
        assert!(Request::decode(b"say\t\xFF\xFE").unwrap_err().contains("UTF-8"));
    }

    #[test]
    fn responses_survive_the_wire() {
        let responses = [
            Response::Ok(None),
            Response::Ok(Some("sent to Jane Doe".into())),
            Response::Ok(Some(String::new())),
            Response::Error("line one\nline two\ttabbed \\ slashed".into()),
        ];
        for response in responses {
            let line = response.encode();
            assert_eq!(line.matches('\n').count(), 1, "{line:?}");
            assert_eq!(Response::decode(&line), Ok(response));
        }
        assert_eq!(Response::Ok(None).encode(), "ok\n");
        assert_eq!(Response::Error("no".into()).encode(), "error\tno\n");
        assert!(Response::decode("maybe\n").is_err());
        assert!(Response::decode("error\n").is_err());
    }

    /// What `rslbot ctl` with these arguments has the bot read.
    fn from_ctl(args: &[&str]) -> Result<Request, String> {
        Request::decode(request_line(&strings(args)).as_bytes())
    }

    #[test]
    fn sleep_takes_one_duration() {
        // Scenario "Not a duration" of "Sleep command", and the other forms
        // that are refused.
        for (args, wanted) in [
            (&["sleep"][..], "`sleep` takes one duration"),
            (&["sleep", "5s", "10s"], "`sleep` takes one duration"),
            (&["sleep", "5", "s"], "`sleep` takes one duration"),
            (&["sleep", "soon"], "`soon` is not a duration"),
            (&["sleep", "5 s"], "`5 s` is not a duration"),
            (&["sleep", "366d"], "longer than 365 days"),
        ] {
            let error = from_ctl(args).unwrap_err();
            assert!(error.contains(wanted), "{args:?}: {error}");
            assert!(error.contains(autoreply::DURATION_FORM), "{args:?}: {error}");
        }
        assert_eq!(from_ctl(&["sleep", "0"]), Ok(Request::Sleep(Duration::ZERO)));
        assert_eq!(from_ctl(&["sleep", "1h30m"]), Ok(Request::Sleep(Duration::from_secs(5400))));
        // The line `rslbot ctl` sends is the one the command was read from.
        assert_eq!(request_line(&strings(&["sleep", "1h30m"])), "sleep\t1h30m\n");
        assert_eq!(Request::Sleep(Duration::ZERO).name(), "sleep");
        // No interface takes it as a command: the usage does not list it.
        assert!(!CTL_USAGE.contains("ctl sleep"));
        assert!(!help().contains("sleep"));
    }

    #[test]
    fn spawn_stands_in_front_of_a_command() {
        let home = Request::Tp(strings(&["128", "128", "25", "Home"]));
        assert_eq!(
            from_ctl(&["spawn", "tp", "128", "128", "25", "Home"]),
            Ok(Request::Spawn(Box::new(home)))
        );
        assert_eq!(
            request_line(&strings(&["spawn", "tp", "128", "128", "25", "Home"])),
            "spawn\ttp\t128\t128\t25\tHome\n"
        );
        // The words of a message become one argument behind it too.
        assert_eq!(
            from_ctl(&["spawn", "say", "hello", "there"]),
            Ok(Request::Spawn(Box::new(Request::Say("hello there".into()))))
        );
        assert_eq!(
            from_ctl(&["spawn", "im", "Jane Doe", "are", "you there?"]),
            Ok(Request::Spawn(Box::new(Request::Im {
                to: "Jane Doe".into(),
                text: "are you there?".into(),
                kind: ImType::Default,
            })))
        );
        assert_eq!(request_line(&strings(&["spawn"])), "spawn\n");
    }

    #[test]
    fn what_spawn_does_not_take_is_refused_as_without_it() {
        // Scenario "Nothing to spawn".
        let error = from_ctl(&["spawn"]).unwrap_err();
        assert!(error.contains("`spawn` stands in front of a command"), "{error}");
        // Scenario "A sleep".
        let error = from_ctl(&["spawn", "sleep", "5s"]).unwrap_err();
        assert!(error.contains("a `sleep` is not spawned"), "{error}");
        let error = from_ctl(&["spawn", "spawn", "say", "hi"]).unwrap_err();
        assert!(error.contains("not `spawn` again"), "{error}");
        // Scenario "Not in its form": the error the command gets alone.
        assert_eq!(from_ctl(&["spawn", "tp", "128"]), from_ctl(&["tp", "128"]));
        assert!(from_ctl(&["tp", "128"]).is_err());
        assert_eq!(from_ctl(&["spawn", "da.nce"]), from_ctl(&["da.nce"]));
        assert!(from_ctl(&["spawn", "da.nce"]).unwrap_err().contains("unknown command `da.nce`"));
        assert!(matches!(from_ctl(&["spawn", "dance"]), Ok(Request::Spawn(call)) if matches!(*call, Request::Call { .. })));
    }

    #[test]
    fn the_usage_and_help_name_spawn() {
        assert!(CTL_USAGE.contains("       rslbot ctl spawn COMMAND...\n"));
        assert!(CTL_USAGE.contains("`spawn` in front of any of these commands"));
        let help = help();
        assert!(help.contains("\nspawn COMMAND...\n"), "{help}");
        assert!(help.contains("answered `spawned`"), "{help}");
    }

    #[test]
    fn ctl_arguments_become_one_request_line() {
        assert_eq!(request_line(&strings(&["say", "hello", "there"])), "say\thello there\n");
        assert_eq!(request_line(&strings(&["say", "-v", "/1", "x"])), "say\t-v /1 x\n");
        assert_eq!(
            request_line(&strings(&["im", "Jane Doe", "are", "you there?"])),
            "im\tJane Doe\tare you there?\n"
        );
        assert_eq!(request_line(&strings(&["say", "a\tb"])), "say\ta\\tb\n");
        // What is missing is for the bot to complain about.
        assert_eq!(request_line(&strings(&["say"])), "say\n");
        assert_eq!(request_line(&strings(&["im", "Jane Doe"])), "im\tJane Doe\n");
        assert_eq!(request_line(&strings(&["dance", "with", "me"])), "dance\twith\tme\n");
        // A quoted location stays one argument.
        assert_eq!(
            request_line(&strings(&["persist", "Blue Lagoon/128/128/25", "stand"])),
            "persist\tBlue Lagoon/128/128/25\tstand\n"
        );
        assert_eq!(request_line(&strings(&["persist"])), "persist\n");
        // Options and paths go to the bot as they are; a backslash is
        // escaped for the line and comes out of it again.
        assert_eq!(
            request_line(&strings(&["inventory", "-a", "Objects/Bot gear"])),
            "inventory\t-a\tObjects/Bot gear\n"
        );
        let line = request_line(&strings(&["attach", "Objects/Radio\\/TV", "left", "hand"]));
        assert_eq!(line, "attach\tObjects/Radio\\\\/TV\tleft\thand\n");
        assert_eq!(
            Request::decode(line.as_bytes()),
            Ok(Request::Attach {
                item: "Objects/Radio\\/TV".into(),
                part: Some("left hand".into())
            })
        );
    }

    #[test]
    fn address_comes_from_the_environment() {
        let set = |value: &str| Some(value.to_string());
        assert_eq!(address_from(set("/run/bot/ctl"), set("/home/bot")), Ok("/run/bot/ctl".to_string()));
        assert_eq!(address_from(set("/run/bot/ctl"), None), Ok("/run/bot/ctl".to_string()));
    }

    #[cfg(unix)]
    #[test]
    fn default_address_is_in_the_home_directory() {
        let set = |value: &str| Some(value.to_string());
        assert_eq!(address_from(None, set("/home/bot")), Ok("/home/bot/russelbot-ctl".to_string()));
        assert_eq!(address_from(set(""), set("/home/bot/")), Ok("/home/bot/russelbot-ctl".to_string()));
        for home in [None, set("")] {
            assert!(address_from(None, home).unwrap_err().contains("RUSSELBOT_SOCK"));
        }
    }

    #[test]
    fn xmpp_requests_are_read() {
        let read = |line: &str| Request::decode(line.as_bytes());
        let switch = |on, channels: &[Channel]| {
            Ok(Request::Xmpp(XmppRequest::Switch {
                on,
                channels: channels.to_vec(),
            }))
        };
        assert_eq!(read("xmpp\tenable\tgroups"), switch(true, &[Channel::Groups]));
        assert_eq!(read("xmpp\tdisable\tcontrol"), switch(false, &[Channel::Control]));
        // Several channels.
        assert_eq!(
            read("xmpp\tenable\tdialogs\tgroups"),
            switch(true, &[Channel::Dialogs, Channel::Groups])
        );
        assert_eq!(
            read("xmpp\tdisable\tcontrol\tlocal\tdialogs\tobjects\tgroups"),
            switch(false, &Channel::ALL)
        );
        for (word, mode) in [
            ("local", ObjectsMode::Local),
            ("channel", ObjectsMode::Channel),
            ("separate", ObjectsMode::Separate),
        ] {
            assert_eq!(
                read(&format!("xmpp\tobjects\t{word}")),
                Ok(Request::Xmpp(XmppRequest::Objects(mode)))
            );
        }
        assert_eq!(read("xmpp\tstatus"), Ok(Request::Xmpp(XmppRequest::Status)));
        assert_eq!(read("xmpp\tstatus").unwrap().name(), "xmpp");
        // As the XMPP control contact and the console split a line, and
        // as `rslbot ctl` passes its arguments on.
        let quoted = split("xmpp enable \"dialogs\" groups").unwrap();
        assert_eq!(read(&request_line(&quoted)), switch(true, &[Channel::Dialogs, Channel::Groups]));
    }

    #[test]
    fn malformed_xmpp_commands() {
        let refused = |line: &str| Request::decode(line.as_bytes()).unwrap_err();
        // No word, an unknown form, and `status` with an argument: the
        // forms.
        for line in ["xmpp", "xmpp\trestart", "xmpp\tstatus\tnow", "xmpp\tEnable\tlocal"] {
            let reason = refused(line);
            for form in ["`enable CHANNEL...`", "`disable CHANNEL...`", "`objects MODE`", "`status`"] {
                assert!(reason.contains(form), "{line}: {reason}");
            }
        }
        // Not a channel: the word and the five channels.
        let reason = refused("xmpp\tenable\tdialogs\tfriends");
        assert!(reason.contains("\"friends\""), "{reason}");
        for channel in Channel::ALL {
            assert!(reason.contains(&format!("`{}`", channel.name())), "{reason}");
        }
        // No channel.
        for line in ["xmpp\tenable", "xmpp\tdisable"] {
            assert!(refused(line).contains(Channel::NAMES), "{line}");
        }
        // Not a mode, no mode, and more than one word: the three modes.
        let reason = refused("xmpp\tobjects\tmerged");
        assert!(reason.contains("\"merged\"") && reason.contains(ObjectsMode::NAMES), "{reason}");
        for line in ["xmpp\tobjects", "xmpp\tobjects\tlocal\tchannel"] {
            assert!(refused(line).contains(ObjectsMode::NAMES), "{line}");
        }
    }

    #[test]
    fn the_usage_and_help_list_the_xmpp_forms() {
        let help = help();
        for line in [
            "xmpp enable | disable CHANNEL...",
            "xmpp objects local | channel | separate",
            "xmpp status",
        ] {
            assert!(CTL_USAGE.contains(&format!("rslbot ctl {line}\n")), "{line}");
            assert!(help.contains(&format!("\n{line}\n")), "{line}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn the_usage_points_at_the_startup_script_for_what_is_not_saved() {
        let flowed = CTL_USAGE.split_whitespace().collect::<Vec<_>>().join(" ");
        // Once each for `perms`, `rlv`, `autoreply`, `handler`, `global` and
        // `xmpp`, and once for what the script is.
        assert_eq!(flowed.matches("startup script").count(), 7);
        assert!(flowed.contains("without `rslbot ctl` in front, are the lines of the config's startup script (`startup`)"));
        // The deprecated tables are no longer where the operator is sent.
        for table in ["[perms.autoaccept]", "[perms.except]", "[autoreply]", "[persist]"] {
            assert!(!CTL_USAGE.contains(table), "{table}");
        }
        assert!(
            CTL_USAGE.lines().all(|line| line.len() <= 79),
            "a usage line is too long for a terminal"
        );
    }

    #[test]
    fn help_lists_the_commands_without_the_ctl_prefix() {
        let text = help();
        assert!(text.contains("\nsay MESSAGE...\n"), "{text}");
        assert!(text.contains("\nshutdown"), "{text}");
        assert!(text.contains("\nrlv cmd COMMAND...\n"), "{text}");
        assert!(text.contains("\nding FILE SINK [SINK...]\n"), "{text}");
        assert!(text.contains("`ding` plays FILE"), "{text}");
        assert!(!text.contains("rslbot ctl"), "{text}");
        assert!(!text.contains("RUSSELBOT_SOCK"), "{text}");
        assert!(!text.contains("socket = true"), "{text}");
        // What is not saved belongs in the startup script, not in the
        // deprecated tables; how `rslbot ctl` relates to it is left out.
        let flowed = text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(flowed.matches("the config's startup script").count(), 6);
        assert!(!text.contains("[autoreply]") && !text.contains("[perms."), "{text}");
        assert!(!text.contains("are the lines of"), "{text}");
        assert!(text.contains("`say` speaks in local chat"), "{text}");
    }

    // ----------------------------------------------- handler and im --type

    /// The request of a line as the Console tab, the XMPP control contact
    /// and the startup script read it.
    fn typed(line: &str) -> Result<Request, String> {
        Request::decode(request_line(&split(line).unwrap()).as_bytes())
    }

    fn on(name: &str, form: HandlerForm) -> Result<Request, String> {
        Ok(Request::Handler(HandlerRequest::On {
            name: name.to_string(),
            form,
        }))
    }

    #[test]
    fn the_forms_of_a_body_are_refused_on_the_socket() {
        // Scenario "A client that sends the form" of `handler-bodies`.
        for line in [&b"handler\tgreet\taction\t-"[..], b"handler\tgreet\taction"] {
            let refused = Request::decode(line).unwrap_err();
            assert!(refused.contains("`rslbot ctl handler greet action -`"), "{refused}");
            assert!(refused.contains("`rslbot ctl handler greet action`"), "{refused}");
        }
        // A `-` among other words is a word of a command, as before.
        assert_eq!(
            Request::decode(b"handler\tgreet\taction\tsay\t-"),
            on("greet", HandlerForm::Action(strings(&["say", "-"])))
        );
    }

    #[test]
    fn handler_requests_are_read_from_their_lines() {
        assert_eq!(Request::decode(b"handler\tlist"), Ok(Request::Handler(HandlerRequest::List)));
        assert_eq!(
            Request::decode(b"handler\tgreet\tevent\tim:avatar"),
            on("greet", HandlerForm::Event("im:avatar".into()))
        );
        assert_eq!(
            Request::decode(b"handler\tgreet\taction\tim\t$ev.sender\t$params.message"),
            on("greet", HandlerForm::Action(strings(&["im", "$ev.sender", "$params.message"])))
        );
        for (line, form) in [
            ("event im", HandlerForm::Event("im".into())),
            (
                "action im $ev.sender hello",
                HandlerForm::Action(strings(&["im", "$ev.sender", "hello"])),
            ),
            (
                "action \"try im $ev.sender hello\nim $ev.sender again\"",
                HandlerForm::Action(strings(&["try im $ev.sender hello\nim $ev.sender again"])),
            ),
            ("param", HandlerForm::Params),
            (
                "param message type string",
                HandlerForm::Param {
                    param: "message".into(),
                    form: VarForm::Type("string".into()),
                },
            ),
            (
                "param message set back in  an hour",
                HandlerForm::Param {
                    param: "message".into(),
                    form: VarForm::Set(strings(&["back", "in", "an", "hour"])),
                },
            ),
            (
                "filter add $ev.offline == false",
                HandlerForm::FilterAdd {
                    left: "$ev.offline".into(),
                    op: FilterOp::Eq,
                    right: "false".into(),
                },
            ),
            (
                "filter add $ev.sender != \"Jane Doe\"",
                HandlerForm::FilterAdd {
                    left: "$ev.sender".into(),
                    op: FilterOp::Ne,
                    right: "Jane Doe".into(),
                },
            ),
            (
                "filter add $ev.sender in $params.trusted",
                HandlerForm::FilterAdd {
                    left: "$ev.sender".into(),
                    op: FilterOp::In,
                    right: "$params.trusted".into(),
                },
            ),
            (
                "filter add $ev.sender not in $friends",
                HandlerForm::FilterAdd {
                    left: "$ev.sender".into(),
                    op: FilterOp::NotIn,
                    right: "$friends".into(),
                },
            ),
            (
                "filter expression ( $ev.sender in $params.balls || $ev.sender.person in $params.trusted ) && $ev.text != \"\"",
                HandlerForm::FilterExpression(strings(&[
                    "(",
                    "$ev.sender",
                    "in",
                    "$params.balls",
                    "||",
                    "$ev.sender.person",
                    "in",
                    "$params.trusted",
                    ")",
                    "&&",
                    "$ev.text",
                    "!=",
                    "",
                ])),
            ),
            ("filter expression", HandlerForm::FilterExpression(vec![])),
            ("filter remove 2", HandlerForm::FilterRemove("2".into())),
            ("filter clear", HandlerForm::FilterClear),
            ("pause period 2h", HandlerForm::PausePeriod("2h".into())),
            (
                "pause key $ev.sender $ev.text",
                HandlerForm::PauseKey(strings(&["$ev.sender", "$ev.text"])),
            ),
            ("pause start", HandlerForm::PauseStart(vec![])),
            ("pause start a b", HandlerForm::PauseStart(strings(&["a", "b"]))),
            ("pause reset", HandlerForm::PauseReset),
            (
                "pause on sent:im $ev.to",
                HandlerForm::PauseOn {
                    event: "sent:im".into(),
                    keys: strings(&["$ev.to"]),
                },
            ),
            (
                "pause on sent:im",
                HandlerForm::PauseOn {
                    event: "sent:im".into(),
                    keys: vec![],
                },
            ),
            ("rate period 1m", HandlerForm::RatePeriod("1m".into())),
            ("rate limit 50", HandlerForm::RateLimit("50".into())),
            ("rate pace 5s", HandlerForm::RatePace("5s".into())),
            ("rate pace 0", HandlerForm::RatePace("0".into())),
            ("enable", HandlerForm::Enable),
            ("disable", HandlerForm::Disable),
            ("delete", HandlerForm::Delete),
            ("show", HandlerForm::Show),
        ] {
            assert_eq!(typed(&format!("handler greet {line}")), on("greet", form), "{line}");
        }
        // The name is not read here: the handlers say what one is.
        assert_eq!(typed("handler \"my handler\" enable"), on("my handler", HandlerForm::Enable));
        assert_eq!(typed("handler greet:pause show"), on("greet:pause", HandlerForm::Show));
        assert_eq!(typed("handler list").unwrap().name(), "handler");
    }

    #[test]
    fn malformed_handler_requests_name_what_the_form_takes() {
        for line in [
            "handler",
            "handler greet",
            "handler greet start",
            "handler greet list",
            "handler greet events im",
        ] {
            let error = typed(line).unwrap_err();
            assert_eq!(error, HANDLER_FORMS, "{line}");
        }
        assert!(HANDLER_FORMS.contains("`event EVENT`") && HANDLER_FORMS.contains("`pause on EVENT [KEY...]`"));
        for (line, names) in [
            ("handler list all", "`handler list` takes no arguments"),
            ("handler greet event", "`handler NAME event EVENT`"),
            ("handler greet event im sent", "`handler NAME event EVENT`"),
            ("handler greet action", "`rslbot ctl handler greet action -`"),
            ("handler greet param message", VAR_FORMS),
            ("handler greet param add", "`handler greet param NAME add VALUE...`"),
            ("handler greet param message set", "`handler greet param message clear`"),
            (
                "handler greet filter",
                "`add LEFT OP RIGHT`, `expression EXPRESSION...`, `remove N` or `clear`",
            ),
            (
                "handler greet filter add $ev.text matches \"h.*\"",
                "`handler NAME filter add LEFT OP RIGHT`",
            ),
            // Scenario "Operator of a later change" of "Filter tests".
            ("handler greet filter add $ev.text matches \"h.*\"", FilterOp::NAMES),
            (
                "handler greet filter add $ev.text matches \"h.*\"",
                "`handler NAME filter add LEFT in LIST`",
            ),
            // `not` goes before `in`, `contains`, `starts` and `ends` only,
            // and an operator is written in lower case.
            ("handler greet filter add $ev.text not == hello", FilterOp::NAMES),
            ("handler greet filter add $ev.fee not < 100", FilterOp::NAMES),
            ("handler greet filter add $ev.text Contains help", FilterOp::NAMES),
            ("handler greet filter add $ev.text not contains", FilterOp::NAMES),
            ("handler greet filter add $ev.text starts a b", "has to be quoted"),
            ("handler greet filter add $ev.fee <", "LEFT OP RIGHT"),
            ("handler greet filter add $ev.sender not trusted", FilterOp::NAMES),
            ("handler greet filter add $ev.sender not in", FilterOp::NAMES),
            ("handler greet filter add $ev.sender in a b", "has to be quoted"),
            ("handler greet filter add $ev.sender not in a b", "has to be quoted"),
            ("handler greet filter add $ev.sender In trusted", FilterOp::NAMES),
            ("handler greet filter add $ev.text == a b", "has to be quoted"),
            ("handler greet filter add $ev.text ==", "LEFT OP RIGHT"),
            // `not` comes after `is`: scenario "Not before is" of "What a
            // test with is may read".
            (
                "handler greet filter add $ev.sender.owner not is null",
                "`$ev.sender.owner is not null`",
            ),
            ("handler greet filter remove", "the number of a test"),
            ("handler greet filter clear all", "no arguments"),
            ("handler greet pause", "`period DURATION`, `key VALUE...`"),
            ("handler greet pause period", "a duration"),
            ("handler greet pause period 1h 2h", "a duration"),
            ("handler greet pause key", "one value or more"),
            ("handler greet pause reset now", "no arguments"),
            ("handler greet pause on", "`handler NAME pause on EVENT [KEY...]`"),
            ("handler greet rate", "`period DURATION`, `limit NUMBER` or `pace DURATION`"),
            ("handler greet rate soon", "`period DURATION`, `limit NUMBER` or `pace DURATION`"),
            ("handler greet rate pace", "`handler NAME rate pace` takes 1 argument, a duration"),
            (
                "handler greet rate pace 1s 2s",
                "`handler NAME rate pace` takes 1 argument, a duration",
            ),
            ("handler greet rate period", "a duration"),
            ("handler greet rate limit", "a number"),
            ("handler greet enable now", "`handler NAME enable` takes no arguments"),
            ("handler greet show all", "`handler NAME show` takes no arguments"),
        ] {
            let error = typed(line).unwrap_err();
            assert!(error.contains(names), "{line}: {error}");
        }
    }

    #[test]
    fn the_usage_and_help_list_the_handler_forms() {
        let help = help();
        for line in [
            "handler list",
            "handler NAME event EVENT",
            "handler NAME action COMMAND...",
            "handler NAME param",
            "handler NAME param PARAM type TYPE",
            "handler NAME filter add LEFT == | != RIGHT",
            "handler NAME filter add LEFT in | not in LIST",
            "handler NAME filter add LEFT < | <= | > | >= RIGHT",
            "handler NAME filter add LEFT [not] contains|starts|ends RIGHT",
            "handler NAME filter remove N",
            "handler NAME filter clear",
            "handler NAME pause period DURATION",
            "handler NAME pause key VALUE...",
            "handler NAME pause start [KEY...]",
            "handler NAME pause reset",
            "handler NAME pause on EVENT [KEY...]",
            "handler NAME rate period DURATION",
            "handler NAME rate limit NUMBER",
            "handler NAME rate pace DURATION",
            "handler NAME enable | disable | delete | show",
            "im --type TYPE AVATAR MESSAGE...",
        ] {
            assert!(CTL_USAGE.contains(&format!("rslbot ctl {line}\n")), "{line}");
            assert!(help.contains(&format!("\n{line}\n")), "{line}");
        }
        let flowed = CTL_USAGE.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(flowed.contains("`handler` sets up event handlers"));
        assert!(flowed.contains("A shell needs the `$` quoted"));
        assert!(flowed.contains("`$me` for the bot's own avatar"));
        assert!(flowed.contains(
            "`$params.PARAM` for a parameter of the handler, `$parent.params.PARAM` for one of the handler it depends \
             on and `$globals.NAME` for a global"
        ));
        assert!(flowed.contains("`global NAME` with `set`, `add`, `remove` or `clear`, whose values may be `$` values"));
        assert!(flowed.contains("`this` stands for the handler whose action it is and `parent` for the handler that one depends on"));
        assert!(flowed.contains("a test on the sender belongs beside it"));
        assert!(flowed.contains("`regular` as a plain instant message, `autoresponse` as an automatic response"));
    }

    #[test]
    fn the_operators_of_a_test_are_written_as_they_are_named() {
        let names = [
            "==",
            "!=",
            "in",
            "not in",
            "<",
            "<=",
            ">",
            ">=",
            "contains",
            "starts",
            "ends",
            "not contains",
            "not starts",
            "not ends",
            "is",
            "is not",
        ];
        assert_eq!(FilterOp::ALL.map(FilterOp::name), names);
        let (equal, member, order, text, is) = (OpKind::Equality, OpKind::Membership, OpKind::Order, OpKind::Text, OpKind::Is);
        assert_eq!(
            FilterOp::ALL.map(FilterOp::kind),
            [equal, equal, member, member, order, order, order, order, text, text, text, text, text, text, is, is]
        );
        for op in FilterOp::ALL {
            assert_eq!(op.membership(), matches!(op, FilterOp::In | FilterOp::NotIn), "{}", op.name());
            // Every text that lists the operators names it.
            let named = format!("`{}`", op.name());
            assert!(FilterOp::NAMES.contains(&named), "{}", op.name());
            assert!(FILTER_ADD.contains(&named), "{}", op.name());
            let word = op.name().trim_start_matches("not ");
            let forms = HANDLER_FORMS.split_once("`filter add LEFT ").expect("the form `filter add`").1;
            let forms = forms.split_once(" RIGHT`").expect("the end of the form").0;
            let listed = |form: &str| form == op.name() || form.strip_prefix("[not] ") == Some(word);
            let listed = forms.split('|').any(listed);
            assert!(listed, "{}: {forms}", op.name());
            // Each is read back from the line that writes it.
            let line = format!("handler greet filter add $ev.sender {} trusted", op.name());
            let read = on(
                "greet",
                HandlerForm::FilterAdd {
                    left: "$ev.sender".into(),
                    op,
                    right: "trusted".into(),
                },
            );
            assert_eq!(typed(&line), read, "{line}");
        }
    }

    #[test]
    fn the_word_not_on_the_right_is_no_part_of_the_operator() {
        // Five words: the operator is one of them, and `not` the right
        // side.
        for (line, op) in [
            ("$ev.text contains not", FilterOp::Contains),
            ("$ev.text == not", FilterOp::Eq),
            ("$ev.sender in not", FilterOp::In),
            ("$ev.sender is not", FilterOp::Is),
        ] {
            let read = on(
                "greet",
                HandlerForm::FilterAdd {
                    left: line.split(' ').next().unwrap().to_string(),
                    op,
                    right: "not".into(),
                },
            );
            assert_eq!(typed(&format!("handler greet filter add {line}")), read, "{line}");
        }
        // Six words: `not` and the word after it are the operator.
        let read = on(
            "greet",
            HandlerForm::FilterAdd {
                left: "$ev.text".into(),
                op: FilterOp::NotContains,
                right: "not".into(),
            },
        );
        assert_eq!(typed("handler greet filter add $ev.text not contains not"), read);
        // An empty right side is an argument like any other.
        let read = on(
            "greet",
            HandlerForm::FilterAdd {
                left: "$ev.text".into(),
                op: FilterOp::Starts,
                right: String::new(),
            },
        );
        assert_eq!(typed("handler greet filter add $ev.text starts \"\""), read);
    }

    #[test]
    fn filter_add_takes_no_not_before_its_test() {
        // Scenario "Not before the test of filter add" of "No not in filter
        // add", with both spellings, however many words follow.
        for line in [
            "handler scripts filter add not $ev.sender in balls",
            "handler scripts filter add ! $ev.sender in balls",
            "handler scripts filter add not $ev.sender not in balls",
            "handler scripts filter add ! $ev.kind == anim",
            "handler scripts filter add not $ev.x is null",
            "handler scripts filter add not",
        ] {
            let error = typed(line).expect_err(line);
            assert!(
                error.contains("`handler scripts filter expression not LEFT OP RIGHT`"),
                "{line}: {error}"
            );
            assert!(error.contains("no `"), "{line}: {error}");
        }
        let error = typed("handler scripts filter add ! $ev.kind == anim").unwrap_err();
        assert!(error.contains("no `!` before it"), "{error}");
        // Scenario "The operator's own form": read as before.
        let read = on(
            "scripts",
            HandlerForm::FilterAdd {
                left: "$ev.sender".into(),
                op: FilterOp::NotIn,
                right: "balls".into(),
            },
        );
        assert_eq!(typed("handler scripts filter add $ev.sender not in balls"), read);
        let read = on(
            "scripts",
            HandlerForm::FilterAdd {
                left: "$ev.x".into(),
                op: FilterOp::IsNot,
                right: "null".into(),
            },
        );
        assert_eq!(typed("handler scripts filter add $ev.x is not null"), read);
        let error = typed("handler scripts filter add $ev.x not is null").unwrap_err();
        assert!(error.contains("`$ev.x is not null`"), "{error}");
        // `not` on the right is the word it is.
        let read = on(
            "scripts",
            HandlerForm::FilterAdd {
                left: "$ev.text".into(),
                op: FilterOp::Eq,
                right: "not".into(),
            },
        );
        assert_eq!(typed("handler scripts filter add $ev.text == not"), read);
    }

    // ------------------------------------------------ variables and global

    fn global(name: &str, form: VarForm) -> Result<Request, String> {
        Ok(Request::Global(GlobalRequest::On {
            name: name.to_string(),
            form,
        }))
    }

    fn param(form: VarForm) -> Result<Request, String> {
        on(
            "greet",
            HandlerForm::Param {
                param: "message".to_string(),
                form,
            },
        )
    }

    /// Every form, as written after a name, with what it is read as.
    fn forms() -> Vec<(&'static str, VarForm)> {
        vec![
            ("type string", VarForm::Type("string".into())),
            ("type set<Avatar>", VarForm::Type("set<Avatar>".into())),
            ("set Away", VarForm::Set(strings(&["Away"]))),
            // `set` keeps its words apart; a list reads each as a value.
            ("set back in  an hour", VarForm::Set(strings(&["back", "in", "an", "hour"]))),
            ("set \"Jane Doe\" jane.doe", VarForm::Set(strings(&["Jane Doe", "jane.doe"]))),
            (
                "add \"Jane Doe\" 11111111-2222-3333-4444-555555555555",
                VarForm::Add(strings(&["Jane Doe", "11111111-2222-3333-4444-555555555555"])),
            ),
            ("add anim", VarForm::Add(strings(&["anim"]))),
            ("remove jane.doe", VarForm::Remove(strings(&["jane.doe"]))),
            ("remove anim controls", VarForm::Remove(strings(&["anim", "controls"]))),
            ("clear", VarForm::Clear),
            ("show", VarForm::Show),
            ("delete", VarForm::Delete),
        ]
    }

    #[test]
    fn the_forms_of_a_variable_are_read_after_either_place() {
        assert_eq!(Request::decode(b"global"), Ok(Request::Global(GlobalRequest::All)));
        assert_eq!(typed("global"), Ok(Request::Global(GlobalRequest::All)));
        assert_eq!(typed("handler greet param"), on("greet", HandlerForm::Params));
        for (line, form) in forms() {
            assert_eq!(
                typed(&format!("global greeting {line}")),
                global("greeting", form.clone()),
                "{line}"
            );
            assert_eq!(typed(&format!("handler greet param message {line}")), param(form), "{line}");
        }
        // A name is checked by what keeps the variables.
        assert_eq!(
            typed("global my-list type string"),
            global("my-list", VarForm::Type("string".into()))
        );
        assert_eq!(typed("global").unwrap().name(), "global");
        assert_eq!(typed("global greeting show").unwrap().name(), "global");
        // What changes something is told apart from what only shows.
        let changes = |line: &str| match typed(line) {
            Ok(Request::Global(request)) => request.changes(),
            Ok(Request::Handler(request)) => request.changes(),
            other => panic!("{line}: {other:?}"),
        };
        for (line, form) in forms() {
            let shows = form == VarForm::Show;
            assert_eq!(changes(&format!("global a {line}")), !shows, "{line}");
            assert_eq!(changes(&format!("handler greet param a {line}")), !shows, "{line}");
        }
        assert!(!changes("global") && !changes("handler greet param"));
    }

    #[test]
    fn malformed_forms_of_a_variable_name_the_forms() {
        // Scenarios "Unknown form" and "No form" of "Forms of a variable".
        for (place, line) in [("global", "global trusted"), ("handler greet param", "handler greet param trusted")] {
            for form in ["append \"Jane Doe\"", "", "Show", "list"] {
                let error = typed(&format!("{line} {form}")).unwrap_err();
                assert_eq!(error, format!("`{place} trusted` takes one of the forms {VAR_FORMS}"), "{form}");
            }
            for (form, takes) in [
                ("type", "1 argument, a type"),
                ("type set<Avatar> string", "1 argument, a type"),
                ("add", "one value or more"),
                ("remove", "one value or more"),
                ("clear all", "no arguments"),
                ("show all", "no arguments"),
                ("delete now", "no arguments"),
            ] {
                let error = typed(&format!("{line} {form}")).unwrap_err();
                let verb = form.split(' ').next().unwrap();
                assert!(
                    error.starts_with(&format!("`{place} trusted {verb}` takes {takes}")),
                    "{form}: {error}"
                );
            }
            // Scenario "Nothing to set".
            let error = typed(&format!("{line} set")).unwrap_err();
            assert!(error.contains(&format!("`{place} trusted clear`")), "{error}");
        }
        for form in [
            "`type TYPE`",
            "`set VALUE...`",
            "`add VALUE...`",
            "`remove VALUE...`",
            "`clear`",
            "`show`",
            "`delete`",
        ] {
            assert!(VAR_FORMS.contains(form), "{form}");
        }
    }

    #[test]
    fn the_word_of_a_form_is_no_name() {
        // Scenarios "The word of a form as a name" of `variables` and "The
        // old order" of "Parameters".
        for (line, example) in [
            ("handler greet param add message string", "handler greet param message type string"),
            ("handler greet param add message", "handler greet param message type TYPE"),
            ("handler greet param set message Away", "handler greet param message set Away"),
            (
                "handler greet param set message back soon",
                "handler greet param message set back soon",
            ),
            ("handler greet param show message", "handler greet param message show"),
            ("global add x", "global x add VALUE..."),
            ("global type string", "global NAME type string"),
            ("global delete", "global NAME delete"),
        ] {
            let error = typed(line).unwrap_err();
            let form = line
                .split(' ')
                .find(|word| ["add", "set", "show", "type", "delete"].contains(word))
                .unwrap();
            assert_eq!(
                error,
                format!("`{form}` is a form and no name: the name comes first and the form after it, as in `{example}`"),
                "{line}"
            );
        }
    }

    #[test]
    fn there_is_no_list_command() {
        // Requirement "No list command" of `variables`.
        for line in [
            "list",
            "list trusted add \"Jane Doe\"",
            "list trusted type Avatar",
            "list trusted show",
        ] {
            let error = typed(line).unwrap_err();
            assert_eq!(error, NO_LIST, "{line}");
            assert!(
                error.contains("`global NAME FORM`") && error.contains("`handler NAME param"),
                "{line}"
            );
        }
        assert_eq!(Request::decode(b"list"), Err(NO_LIST.to_string()));
    }

    #[test]
    fn the_usage_and_help_list_the_forms_of_a_variable() {
        let help = help();
        for line in [
            "global",
            "global NAME type TYPE",
            "global NAME set | add | remove VALUE...",
            "global NAME clear | show | delete",
            "handler NAME param",
            "handler NAME param PARAM type TYPE",
            "handler NAME param PARAM set | add | remove VALUE...",
            "handler NAME param PARAM clear | show | delete",
        ] {
            assert!(CTL_USAGE.contains(&format!("rslbot ctl {line}\n")), "{line}");
            assert!(help.contains(&format!("\n{line}\n")), "{line}");
        }
        assert!(!CTL_USAGE.contains("rslbot ctl list"));
        assert!(!CTL_USAGE.contains("param add") && !CTL_USAGE.contains("param set"));
        let flowed = CTL_USAGE.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(flowed.contains("`global` keeps the global variables, which every handler reads as `$globals.NAME`"));
        assert!(flowed.contains("quoted for a shell: 'set<Avatar>'"));
        assert!(flowed.contains("`accept $ev` and `decline $ev` in a handler for a request"));
        assert!(flowed.contains("`$friends` (the avatar's friends) or `$groups` (the groups it is in)"));
        assert!(!flowed.contains("`list`"));
    }

    #[test]
    fn im_takes_a_type_in_front_of_the_avatar() {
        let im = |kind: ImType, text: &str| {
            Ok(Request::Im {
                to: "Jane Doe".into(),
                text: text.into(),
                kind,
            })
        };
        assert_eq!(
            typed("im --type autoresponse \"Jane Doe\" back in an hour"),
            im(ImType::Autoresponse, "back in an hour")
        );
        assert_eq!(typed("im --type regular \"Jane Doe\" hi"), im(ImType::Regular, "hi"));
        assert_eq!(typed("im --type default \"Jane Doe\" hi"), im(ImType::Default, "hi"));
        assert_eq!(typed("im \"Jane Doe\" hi"), im(ImType::Default, "hi"));
        // `rslbot ctl` joins the words after the avatar, with the option
        // and without it.
        let line = request_line(&strings(&["im", "--type", "autoresponse", "Jane Doe", "back", "in", "an", "hour"]));
        assert_eq!(line, "im\t--type\tautoresponse\tJane Doe\tback in an hour\n");
        assert_eq!(Request::decode(line.as_bytes()), im(ImType::Autoresponse, "back in an hour"));
        // Anywhere else the option is part of the message.
        assert_eq!(
            typed("im \"Jane Doe\" use --type regular here"),
            im(ImType::Default, "use --type regular here")
        );
        assert_eq!(typed("im \"Jane Doe\" --type regular"), im(ImType::Default, "--type regular"));
        // Another type is refused with the three there are.
        let error = typed("im --type urgent \"Jane Doe\" hello").unwrap_err();
        assert!(error.contains("\"urgent\"") && error.contains(ImType::NAMES), "{error}");
        assert!(typed("im --type").unwrap_err().contains(ImType::NAMES));
        assert!(typed("im --type regular").unwrap_err().contains("2 arguments, not 0"));
        assert!(typed("im --type regular \"Jane Doe\"").unwrap_err().contains("2 arguments, not 1"));
        // What is missing is still for the bot to complain about.
        assert_eq!(
            request_line(&strings(&["im", "--type", "regular", "Jane Doe"])),
            "im\t--type\tregular\tJane Doe\n"
        );
        assert_eq!(request_line(&strings(&["im", "--type"])), "im\t--type\n");
    }

    mod command_line {
        use super::*;

        fn words(list: &[&str]) -> Vec<String> {
            list.iter().map(|word| word.to_string()).collect()
        }

        #[test]
        fn name_with_a_space() {
            assert_eq!(
                split("im \"Jane Doe\" see you later").unwrap(),
                words(&["im", "Jane Doe", "see", "you", "later"])
            );
            let line = request_line(&split("im \"Jane Doe\" see you later").unwrap());
            assert_eq!(
                Request::decode(line.as_bytes()),
                Ok(Request::Im {
                    to: "Jane Doe".into(),
                    text: "see you later".into(),
                    kind: ImType::Default,
                })
            );
        }

        #[test]
        fn quotes_and_backslashes() {
            assert_eq!(split(r#"say "a \"b\" c\\d""#).unwrap(), words(&["say", r#"a "b" c\d"#]));
            // Outside quotes, and before anything else, a backslash is itself.
            assert_eq!(
                split(r#"attach "Objects/Radio\/TV" left hand"#).unwrap(),
                words(&["attach", r"Objects/Radio\/TV", "left", "hand"])
            );
            assert_eq!(split(r"x a\b").unwrap(), words(&["x", r"a\b"]));
            assert_eq!(split(r#"x a"b c"d """#).unwrap(), words(&["x", "ab cd", ""]));
            assert_eq!(split("tp\t128 128\n25  Home ").unwrap(), words(&["tp", "128", "128", "25", "Home"]));
        }

        #[test]
        fn a_filter_text_of_two_words_is_one_argument() {
            let line = request_line(&split("scan 20 --name \"park bench\" -s").unwrap());
            assert_eq!(
                Request::decode(line.as_bytes()),
                Ok(Request::Scan(words(&["20", "--name", "park bench", "-s"])))
            );
        }

        #[test]
        fn an_empty_label_in_quotes_is_an_argument() {
            let line = request_line(&split("dialog answer 6 \"\" 2").unwrap());
            assert_eq!(
                Request::decode(line.as_bytes()),
                Ok(Request::Dialog(DialogRequest::Answer {
                    which: "6".into(),
                    label: String::new(),
                    index: Some("2".into()),
                }))
            );
            let line = request_line(&split("dialog answer last \"Not now\"").unwrap());
            assert_eq!(
                Request::decode(line.as_bytes()),
                Ok(Request::Dialog(DialogRequest::Answer {
                    which: "last".into(),
                    label: "Not now".into(),
                    index: None,
                }))
            );
        }

        #[test]
        fn unclosed_quote() {
            let error = split("im \"Jane Doe hi").unwrap_err();
            assert!(error.contains("quote"), "{error}");
        }

        #[test]
        fn empty_body() {
            assert_eq!(split("").unwrap(), Vec::<String>::new());
            assert_eq!(split(" \n\t").unwrap(), Vec::<String>::new());
        }

        #[test]
        fn too_long() {
            assert!(split(&"x".repeat(MAX_COMMAND)).is_ok());
            let error = split(&"x".repeat(MAX_COMMAND + 1)).unwrap_err();
            assert!(error.contains("8192"), "{error}");
        }

        #[test]
        fn a_value_in_braces_is_one_argument_as_written() {
            // Scenario "A value in braces" of "Arguments of a command".
            assert_eq!(
                split(r#"handler morning filter add ${ev.time.zone( "UTC" ).hour} == 8"#).unwrap(),
                words(&["handler", "morning", "filter", "add", r#"${ev.time.zone( "UTC" ).hour}"#, "==", "8"])
            );
            // The argument goes on after the `}` as any other.
            assert_eq!(split(r#"x ${a}b"c d" e"#).unwrap(), words(&["x", "${a}bc d", "e"]));
            assert_eq!(split("x ${}").unwrap(), words(&["x", "${}"]));
        }

        #[test]
        fn a_brace_between_quotes_in_braces() {
            // Scenario "A brace between quotes in braces".
            assert_eq!(split(r#"say ${a "}" b} c"#).unwrap(), words(&["say", r#"${a "}" b}"#, "c"]));
            // `\"` and `\\` between quotes inside braces are kept as they are written.
            assert_eq!(split(r#"x ${a "b\"}\\" c} d"#).unwrap(), words(&["x", r#"${a "b\"}\\" c}"#, "d"]));
        }

        #[test]
        fn braces_that_are_not_closed_are_text() {
            // Scenario "Braces that are not closed".
            assert_eq!(
                split("say the price is ${5 or so").unwrap(),
                words(&["say", "the", "price", "is", "${5", "or", "so"])
            );
            // A quote left open inside braces is the error of an open quote.
            let error = split(r#"say ${a "b c}"#).unwrap_err();
            assert!(error.contains("quote"), "{error}");
            let error = split(r#"say ${a "}"#).unwrap_err();
            assert!(error.contains("quote"), "{error}");
        }

        #[test]
        fn braces_in_the_middle_of_a_word_and_between_quotes() {
            // Scenario "Braces in the middle of a word and between quotes".
            assert_eq!(split("say a${b  c}").unwrap(), words(&["say", "a${b", "c}"]));
            assert_eq!(split(r#"say "${b  c}""#).unwrap(), words(&["say", "${b  c}"]));
            assert_eq!(request_line(&split("say a${b  c}").unwrap()), "say\ta${b c}\n");
        }

        #[test]
        fn a_template_is_one_argument_as_written() {
            // Scenario "A template" of "Arguments of a command".
            assert_eq!(
                split(r#"handler greet action im $ev.sender $"Hello,  ${ev.sender.name}!" now"#).unwrap(),
                words(&[
                    "handler",
                    "greet",
                    "action",
                    "im",
                    "$ev.sender",
                    r#"$"Hello,  ${ev.sender.name}!""#,
                    "now"
                ])
            );
            // A template in braces is a value in braces, and a `}` between
            // its quotes does not end it.
            assert_eq!(split(r#"say ${"a } b"} c"#).unwrap(), words(&["say", r#"${"a } b"}"#, "c"]));
            // The argument goes on after the closing quote as any other.
            assert_eq!(split(r#"x $"a".lower() b"#).unwrap(), words(&["x", r#"$"a".lower()"#, "b"]));
            assert_eq!(split(r#"x $"a"b"c d" e"#).unwrap(), words(&["x", r#"$"a"bc d"#, "e"]));
            // A line end inside is kept.
            assert_eq!(split("say $\"a.\nb.\"").unwrap(), words(&["say", "$\"a.\nb.\""]));
        }

        #[test]
        fn a_quote_in_a_template() {
            // Scenario "A quote in a template".
            assert_eq!(
                split(r#"say $"she said \"hi\" and left" twice"#).unwrap(),
                words(&["say", r#"$"she said \"hi\" and left""#, "twice"])
            );
            // A backslash before the closing quote is written `\\`.
            assert_eq!(split(r#"x $"a\\" b"#).unwrap(), words(&["x", r#"$"a\\""#, "b"]));
        }

        #[test]
        fn a_dollar_and_a_quote_in_the_middle_of_a_word() {
            // Scenario "A dollar and a quote in the middle of a word".
            assert_eq!(split(r#"say a$"b  c""#).unwrap(), words(&["say", "a$b  c"]));
            // Between double quotes `$"` is text as before.
            assert_eq!(split(r#"say "x $\"y\"""#).unwrap(), words(&["say", r#"x $"y""#]));
        }

        #[test]
        fn a_template_that_is_not_closed() {
            // Scenario "A template that is not closed".
            let error = split(r#"say $"Hello"#).unwrap_err();
            assert!(error.contains("ends inside double quotes"), "{error}");
            let error = split(r#"say $"Hello \""#).unwrap_err();
            assert!(error.contains("ends inside double quotes"), "{error}");
        }

        #[test]
        fn a_number_sign_that_starts_an_argument_starts_a_comment() {
            assert_eq!(split("say hello # x \"y").unwrap(), words(&["say", "hello"]));
            assert_eq!(split("# only").unwrap(), Vec::<String>::new());
            assert_eq!(split("say hi #").unwrap(), words(&["say", "hi"]));
            // A number sign the next character touches is text: a request
            // `#7`, the `#RLV` folder.
            assert_eq!(split("accept tp #7").unwrap(), words(&["accept", "tp", "#7"]));
            assert_eq!(split("say #1 is here").unwrap(), words(&["say", "#1", "is", "here"]));
            assert_eq!(split("attach #RLV/Collar").unwrap(), words(&["attach", "#RLV/Collar"]));
            assert_eq!(split("say issue#1").unwrap(), words(&["say", "issue#1"]));
            assert_eq!(split("say \"#1\"").unwrap(), words(&["say", "#1"]));
            assert_eq!(split("say ${a # b} c # d").unwrap(), words(&["say", "${a # b}", "c"]));
            assert_eq!(split("say $\"# a\" # b").unwrap(), words(&["say", "$\"# a\""]));
            // A comment runs to the end of its line only.
            assert_eq!(split("say one # x\ntwo").unwrap(), words(&["say", "one", "two"]));
        }

        #[test]
        fn scan_line_finds_the_comment_and_the_open_quote() {
            assert_eq!(scan_line("say hi # it's \"odd", false), (Some(7), false));
            assert_eq!(scan_line("say \"hi # there", false), (None, true));
            assert_eq!(scan_line("still quoted # no\" # yes", true), (Some(19), false));
            assert_eq!(scan_line("# all", false), (Some(0), false));
            assert_eq!(scan_line("#", false), (Some(0), false));
            assert_eq!(scan_line("accept tp #7 # the second", false), (Some(13), false));
            assert_eq!(scan_line("a${b # c} # d", false), (Some(5), false));
            assert_eq!(scan_line("${b # c} # d", false), (Some(9), false));
        }

        #[test]
        fn braces_in_a_line_of_the_longest_length() {
            let line = format!("say ${{{}}}", "x".repeat(MAX_COMMAND - 7));
            assert_eq!(line.len(), MAX_COMMAND);
            let args = split(&line).unwrap();
            assert_eq!(args.len(), 2);
            assert_eq!(args[1].len(), MAX_COMMAND - 4);
            assert!(args[1].starts_with("${") && args[1].ends_with('}'));
        }

        #[test]
        fn words_of_a_message_are_joined_as_ctl_joins_them() {
            assert_eq!(request_line(&split("say a  b").unwrap()), "say\ta b\n");
            assert_eq!(request_line(&split("say a  b").unwrap()), request_line(&words(&["say", "a", "b"])));
        }
    }

    mod socket {
        use super::super::*;
        use super::strings;
        use std::fs;
        use std::os::unix::fs::{FileTypeExt, PermissionsExt};
        use std::os::unix::net::UnixStream;
        use std::path::PathBuf;
        use std::sync::mpsc::Receiver;

        /// A fresh directory for one test's socket.
        fn temp_dir(name: &str) -> PathBuf {
            let dir = std::env::temp_dir().join(format!("rslbot-ctl-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            dir
        }

        fn socket_path(name: &str) -> String {
            temp_dir(name).join("ctl").to_str().unwrap().to_string()
        }

        /// A listening server whose requests are answered by `answer`, as
        /// the main loop would.
        fn serving(name: &str, answer: fn(Request) -> Option<Response>) -> (Server, String) {
            let path = socket_path(name);
            let (events, incoming) = mpsc::channel();
            let server = listen(&path, events).unwrap();
            thread::spawn(move || answer_events(&incoming, answer));
            (server, path)
        }

        fn answer_events(incoming: &Receiver<Event>, answer: fn(Request) -> Option<Response>) {
            for event in incoming {
                if let Event::Control { request, reply } = event {
                    if let Some(response) = answer(request) {
                        let _ = reply.send(response);
                    }
                }
            }
        }

        fn echo(request: Request) -> Option<Response> {
            Some(match request {
                Request::Say(text) if text == "fail" => Response::Error("refused".to_string()),
                Request::Say(_) => Response::Ok(None),
                Request::Im { to, text, .. } => Response::Ok(Some(format!("sent to {to}: {text}"))),
                // The bot has no sub.
                Request::Call { name, explicit: false, .. } => Response::Error(unknown_command(&name)),
                other => Response::Ok(Some(format!("{other:?}"))),
            })
        }

        fn run(args: &[&str], address: &str) -> (i32, String, String) {
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let status = client(&strings(args), Ok(address.to_string()), &mut out, &mut err);
            (status, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
        }

        #[test]
        fn socket_file_is_private_and_removed_with_the_server() {
            let path = socket_path("private");
            let (events, _incoming) = mpsc::channel();
            let server = listen(&path, events).unwrap();
            let found = fs::symlink_metadata(&path).unwrap();
            assert!(found.file_type().is_socket());
            assert_eq!(found.permissions().mode() & 0o777, 0o600);
            drop(server);
            assert!(fs::symlink_metadata(&path).is_err());
        }

        #[test]
        fn stale_socket_file_is_replaced() {
            let path = socket_path("stale");
            // A listener that is gone leaves its file behind.
            drop(std::os::unix::net::UnixListener::bind(&path).unwrap());
            assert!(fs::symlink_metadata(&path).unwrap().file_type().is_socket());
            let (server, path) = {
                let (events, incoming) = mpsc::channel();
                let server = listen(&path, events).unwrap();
                thread::spawn(move || answer_events(&incoming, echo));
                (server, path)
            };
            assert_eq!(run(&["say", "hello"], &path), (0, String::new(), String::new()));
            drop(server);
        }

        #[test]
        fn live_socket_is_not_taken_over() {
            let (_server, path) = serving("live", echo);
            let (events, _incoming) = mpsc::channel();
            let refused = listen(&path, events).err().unwrap();
            assert!(refused.contains(&path) && refused.contains("another process"), "{refused}");
            // The first one still answers, and still has its file.
            assert_eq!(run(&["say", "hello"], &path).0, 0);
        }

        #[test]
        fn other_files_are_left_alone() {
            let path = socket_path("file");
            fs::write(&path, "precious").unwrap();
            let (events, _incoming) = mpsc::channel();
            let refused = listen(&path, events).err().unwrap();
            assert!(refused.contains("not a socket"), "{refused}");
            assert_eq!(fs::read_to_string(&path).unwrap(), "precious");
            // A directory that does not exist is an error naming the address.
            let missing = temp_dir("missing").join("no/such/ctl");
            let (events, _incoming) = mpsc::channel();
            let refused = listen(missing.to_str().unwrap(), events).err().unwrap();
            assert!(refused.contains("no/such/ctl"), "{refused}");
        }

        #[test]
        fn client_reports_the_bots_answer() {
            let (_server, path) = serving("client", echo);
            assert_eq!(run(&["say", "hello", "there"], &path), (0, String::new(), String::new()));
            assert_eq!(
                run(&["im", "Jane Doe", "are", "you", "there?"], &path),
                (0, "sent to Jane Doe: are you there?\n".to_string(), String::new())
            );
            assert_eq!(run(&["say", "fail"], &path), (1, String::new(), "rslbot: refused\n".to_string()));
            let (status, out, err) = run(&["dance"], &path);
            assert_eq!((status, out.as_str()), (1, ""));
            assert!(err.contains("unknown command `dance`"), "{err}");
            let (status, _, err) = run(&["im", "Jane Doe"], &path);
            assert!(status == 1 && err.contains("2 arguments"), "{err}");
        }

        #[test]
        fn client_fails_without_a_bot_or_a_command() {
            let path = socket_path("nobody");
            let (status, out, err) = run(&["say", "hello"], &path);
            assert_eq!((status, out.as_str()), (1, ""));
            assert!(err.contains(&path), "{err}");

            let (status, _, err) = run(&[], &path);
            assert!(status == 2 && err.contains("Usage"), "{err}");
            let (status, out, _) = run(&["--help"], &path);
            assert!(status == 0 && out.contains("Usage"), "{out}");

            // No address to be had at all.
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let status = client(&strings(&["say", "x"]), Err("no home directory".to_string()), &mut out, &mut err);
            assert_eq!(
                (status, String::from_utf8(err).unwrap().as_str()),
                (1, "rslbot: no home directory\n")
            );
        }

        #[test]
        fn over_long_lines_are_refused() {
            let (_server, path) = serving("long", echo);
            let (status, _, err) = run(&["say", &"x".repeat(MAX_LINE)], &path);
            assert!(status == 1 && err.contains("8192"), "{err}");
            // Just under the limit is a request like any other.
            assert_eq!(run(&["say", &"x".repeat(MAX_LINE - 5)], &path).0, 0);
        }

        #[test]
        fn silent_client_is_dropped_and_others_are_served() {
            let (_server, path) = serving("silent", echo);
            let mut silent = UnixStream::connect(&path).unwrap();
            let mut partial = UnixStream::connect(&path).unwrap();
            partial.write_all(b"say\thalf a li").unwrap();
            // Others are served while these two say nothing.
            assert_eq!(run(&["say", "hello"], &path).0, 0);
            let started = Instant::now();
            let mut rest = Vec::new();
            for stream in [&mut silent, &mut partial] {
                stream.set_read_timeout(Some(READ_LIMIT * 2)).unwrap();
                assert_eq!(stream.read_to_end(&mut rest).unwrap(), 0);
            }
            let waited = started.elapsed();
            assert!(
                waited >= READ_LIMIT - Duration::from_secs(1) && waited < READ_LIMIT * 2,
                "{waited:?}"
            );
        }

        #[test]
        fn client_that_leaves_early_still_has_its_command_carried_out() {
            let path = socket_path("early");
            let (events, incoming) = mpsc::channel();
            let _server = listen(&path, events).unwrap();
            let mut stream = UnixStream::connect(&path).unwrap();
            stream.write_all(b"say\thello\n").unwrap();
            drop(stream);
            match incoming.recv_timeout(Duration::from_secs(5)) {
                Ok(Event::Control { request, reply }) => {
                    assert_eq!(request, Request::Say("hello".into()));
                    reply.send(Response::Ok(None)).unwrap();
                }
                _ => panic!("the request did not arrive"),
            }
            // The server is none the worse for it.
            thread::spawn(move || answer_events(&incoming, echo));
            assert_eq!(run(&["say", "again"], &path).0, 0);
        }

        #[test]
        fn connections_beyond_the_limit_are_turned_away() {
            let (_server, path) = serving("crowd", echo);
            let idle: Vec<UnixStream> = (0..MAX_CONNECTIONS).map(|_| UnixStream::connect(&path).unwrap()).collect();
            // Give the listener time to take them all in.
            thread::sleep(Duration::from_millis(300));
            let (status, _, err) = run(&["say", "hello"], &path);
            assert!(status == 1 && err.contains("too many"), "{err}");
            drop(idle);
            thread::sleep(Duration::from_millis(300));
            assert_eq!(run(&["say", "hello"], &path).0, 0);
        }
    }

    // ------------------------------------------------------- sub, call, if

    #[test]
    fn the_forms_of_sub() {
        assert_eq!(from_ctl(&["sub", "list"]), Ok(Request::Sub(SubRequest::List)));
        assert_eq!(
            from_ctl(&["sub", "wave", "show"]),
            Ok(Request::Sub(SubRequest::Show("wave".into())))
        );
        assert_eq!(
            from_ctl(&["sub", "wave", "delete"]),
            Ok(Request::Sub(SubRequest::Delete("wave".into())))
        );
        // Scenario "One line".
        assert_eq!(
            from_ctl(&["sub", "hello", "who:Avatar", "im $params.who hello"]),
            Ok(Request::Sub(SubRequest::Define {
                name: "hello".into(),
                params: vec!["who:Avatar".into()],
                body: "im $params.who hello".into()
            }))
        );
        assert_eq!(
            from_ctl(&["sub", "twice", "say one\nsay two"]),
            Ok(Request::Sub(SubRequest::Define {
                name: "twice".into(),
                params: vec![],
                body: "say one\nsay two".into()
            }))
        );
        // Scenario "No body on the socket".
        for args in [&["sub", "hello", "who:Avatar"][..], &["sub", "hello", "who:Avatar", "-"]] {
            let error = from_ctl(args).unwrap_err();
            assert!(error.contains("`rslbot ctl sub hello who:Avatar`"), "{error}");
        }
        assert!(from_ctl(&["sub", "hello"]).unwrap_err().contains("`rslbot ctl sub hello`"));
        // Scenarios "A command's name" and "Bad name".
        assert!(from_ctl(&["sub", "say", "text:string", "say hi"])
            .unwrap_err()
            .contains("`say` is a command"));
        let error = from_ctl(&["sub", "my sub", "say hi"]).unwrap_err();
        assert!(error.contains("letters, digits, `_` and `-`"), "{error}");
        for word in ["call", "if", "elif", "else", "end", "with", "try", "spawn", "this", "parent"] {
            assert!(from_ctl(&["sub", word, "say hi"]).is_err(), "{word}");
        }
        assert!(from_ctl(&["sub", "pair", "a:int", "b", "say hi"]).unwrap_err().contains("`b`"));
        assert_eq!(Request::Sub(SubRequest::List).name(), "sub");
    }

    #[test]
    fn a_call_with_call_or_without() {
        assert_eq!(
            from_ctl(&["call", "hello", "Jane Doe"]),
            Ok(Request::Call {
                name: "hello".into(),
                args: vec!["Jane Doe".into()],
                explicit: true
            })
        );
        assert_eq!(
            from_ctl(&["hello", "Jane Doe"]),
            Ok(Request::Call {
                name: "hello".into(),
                args: vec!["Jane Doe".into()],
                explicit: false
            })
        );
        assert!(from_ctl(&["call"]).is_err());
        assert!(from_ctl(&["call", "say"]).unwrap_err().contains("`say` is a command"));
        // Scenario "An unknown word": what the bot answers with no sub.
        let error = unknown_command("helo");
        assert!(error.contains("`helo`") && error.contains("`call"), "{error}");
        assert_eq!(from_ctl(&["call", "x"]).unwrap().name(), "call");
    }

    #[test]
    fn an_if_block_is_one_argument() {
        // Scenario "Sent as one argument".
        let text = "$globals.mode == quiet\nsay ready\nelse\nshout ready";
        assert_eq!(from_ctl(&["if", text]), Ok(Request::If(text.to_string())));
        assert_eq!(Request::If(text.to_string()).name(), "if");
        // Scenario "Words of a condition".
        let error = Request::decode(b"if\t$globals.mode\t==\tquiet").unwrap_err();
        assert!(error.contains("`rslbot ctl`"), "{error}");
        assert!(from_ctl(&["if"]).unwrap_err().contains("takes a condition"));
    }

    #[test]
    fn a_for_block_is_one_argument() {
        // Scenario "Sent as one argument" of `for-blocks`.
        let text = "av in $friends\nim $locals.av hi";
        assert_eq!(from_ctl(&["for", text]), Ok(Request::For(text.to_string())));
        assert_eq!(Request::For(text.to_string()).name(), "for");
        assert!(Request::For(text.to_string()).answered_later());
        let error = Request::decode(b"for\tav\tin\t$friends").unwrap_err();
        assert!(error.contains("`rslbot ctl`") && error.contains("line by line"), "{error}");
        assert_eq!(from_ctl(&["for"]).unwrap_err(), crate::body::FOR_FORM);
    }

    #[test]
    fn local_and_return_as_requests() {
        // `local` decodes for the startup script, whose handlers take it.
        assert_eq!(
            from_ctl(&["local", "n", "type", "int"]),
            Ok(Request::Local {
                name: "n".into(),
                form: VarForm::Type("int".into())
            })
        );
        assert_eq!(
            from_ctl(&["local", "who", "add", "Bob", "Alice"]),
            Ok(Request::Local {
                name: "who".into(),
                form: VarForm::Add(vec!["Bob".into(), "Alice".into()])
            })
        );
        for form in ["show", "delete"] {
            let error = from_ctl(&["local", "n", form]).unwrap_err();
            assert!(error.contains(&format!("`{form}` is no form of a local")), "{error}");
        }
        assert!(from_ctl(&["local"]).is_err());
        // `return` outside a block, and the names no sub has.
        assert_eq!(from_ctl(&["return"]).unwrap_err(), crate::body::RETURN_OUTSIDE);
        for name in ["for", "local", "return", "locals"] {
            assert!(check_sub_name(name).is_err(), "{name}");
        }
    }

    #[test]
    fn the_usage_names_sub_call_and_if() {
        for line in ["sub list", "sub NAME show | delete", "call NAME [ARG...]", "if TEXT", "for TEXT"] {
            assert!(CTL_USAGE.contains(&format!("rslbot ctl {line}\n")), "{line}");
        }
        let text = help();
        assert!(text.contains("\ncall NAME [ARG...]\n"), "{text}");
    }
}
