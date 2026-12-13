RusselBot is a lightweight bot software for Second Life and OpenSimulator written in Rust,
replacement for heavy .NET/Mono bots. Requires just about a dozen MBs of memory which makes it possible
to run even on cheapest VPS machines without requiring to run heavy Mono runtime.

Left alone, the bot follows one simple scenario:
* Connect to the grid, connect to the region
* If current region is not the target region, issue teleport command to the target destination
* Issue "sit" command on a target object.
* Keep the avatar alive, respond all necessary server queries to keep it online.

Through its [control socket](#control-socket) it can also be told to talk,
stand, sit elsewhere, teleport, exchange teleport offers and touch objects,
and to use what the avatar owns: list its inventory, attach and detach
objects, play animations and sounds, and (on Second Life) change clothing.
With [RLV](#rlv) switched on, scripted objects the avatar owns can ask for
some of the same: sit, stand, teleport, take things off. They can also
hold the avatar to restrictions, which then bind the bot and your commands
alike. And it can answer
what a viewer answers with a dialog: teleport offers, inventory offers and
scripts' requests for permissions are [accepted by
itself](#permission-requests) from the avatars and objects the config
names, and wait for a command otherwise. As an [XMPP gateway](#xmpp-gateway)
it puts the avatar's instant messages, local chat and commands into an
ordinary Jabber client, and as a [web interface](#web-interface) it serves
a page of its own, with the world around the avatar, chat, instant messages
and the inventory, to any browser.

## Status

Verified by unit tests and against a local OpenSim, including kicks, region
restarts, simulator outages and being unseated or teleported away; see
`docs/test-rig.md` for the rig and the results. Chat and IM logging is
verified there too, except IMs from scripts and delivery of offline IMs,
which the rig cannot produce. The control socket and its commands are verified there as well,
and `ctl im` by avatar name was checked by hand on Second Life on 2026-11-19.
The `scan` command and the `seat name` line of `status` are verified there
too (2026-11-21); nothing of them has been tried on Second Life, where the
distance decides what the simulator describes at all.
`scan avatars`, `friends` and `profile`, and the RLV restrictions on the
two scans, are verified there too (2026-11-22), with profiles read over the
simulator connection. The three commands were tried once on Second Life
too (2026-11-22, a busy region, the avatar on a platform at 610 m):
`scan avatars` listed 20 avatars with their names, those nearby at the
positions the simulator described and those farther away at the list's
whole metres and steps of 4 m, and eleven on platforms above 1020 m with
`?` as distance and height; `friends` listed the two friends with their
names; `profile` printed a stranger's profile with `online: unknown`. That
profile came through the profile service (`AgentProfile`) as far as can be
told: its about text was 516 bytes, more than the simulator connection
carries, and the run was not logged verbosely. The RLV restrictions on the
scans have not been tried on Second Life.
Script dialogs, the `dialog` commands, the RLV rule for answers on channel
0 and the Dialogs tab are verified there too (2026-11-27). On Second Life
(2026-12-01, two accounts, 39 dialogs) the `dialog` commands were tried:
menus of objects in the region and of things worn by the bot's avatar and
by another were answered and the objects reacted, as they did to a text
box's text, to an empty one and to a label that is not ASCII; an answer was
heard from more than 20 metres from the object, and one to a dialog of a
worn collar after a teleport to another region; one to the collar of an
avatar that had left was not. Not tried there: a text box answered
from afar or after a teleport, an object of a group, the RLV rule and the
Dialogs tab. What the grid does with the object's UUID an answer names is
not known: every answer named the right one.
The movement, teleport-offer and touch commands have not been tried on
Second Life yet, and neither has `persist` with the position tracking under
it: whether Second Life answers the bot's question about a seat, and the
seated position that results, are unverified there. Nothing has been tried
on Windows. On Second Life, checked by hand on 2026-11-18:
login, sitting, logging of chat and IMs from avatars and from objects, and
fetching offline IMs (delivered with the time they were sent). Multi-factor login is not supported: an account that has it enabled
makes the bot exit with an error.

[Event handlers](#event-handlers), and autoreply as one of them, are
verified by unit tests and on the local OpenSim (`docs/test-rig.md`, items
520 to 541, 2026-12-05). Handlers for the instant messages of scripts and
of the grid are unit-tested only, since the rig cannot produce those, and
nothing of the handlers has been tried on Second Life. Handlers for
[requests](#requests), with the lists (now [variables](#variables)) and `$friends`, were run
there on 2026-12-06 (items 584 to 597): a friend's teleport offer
accepted and a stranger's left waiting, a script's permissions accepted
by a list of harmless ones, a friendship offer declined, and the rules
of `perms autoaccept` coming first. An invitation with a fee and a
handler held back by RLV are unit-tested only. `$groups` and `$friends`
as lazy values were run there on 2026-12-08 (items 837 to 842): an
invitation into a group the avatar is not in acted on, `session:login`
firing before the grid lists the groups, and a friend's teleport offer
accepted with `$friends` and with `$friends.quick()`; an event that
arrives before the list, and `$groups` waited for, are unit-tested only,
since the rig delivers no stored message.
The [comparisons](#comparisons), the [tests on text](#tests-on-text) and
[`$me`](#the-bots-own-avatar) were run there on 2026-12-06 too (items 598
to 608): `!help` answered for one avatar and not for another, a script in
the bot's own object granted while another's waited, the bot's name sent
in an answer, and `$me` kept through a lost session. A fee above a limit
and a comparison of two moments are unit-tested only.
Handlers for [local chat](#local-chat) were run there on 2026-12-06 as
well (items 609 to 620): a line said nearby answered in chat and on a
channel a script listens to, the bot's own answer coming back without
firing anything, the operator's `say` counted through `sent:chat`, a
handler quiet under `@recvchat=n` from a worn object and answering again
for an avatar the restriction excepts, with every line in the chat file,
and `say $ev.text` repeating `/78 ask 1` on channel 0 where no script
heard it. The other kinds of chat, `recvemote` and a redirected line are
unit-tested only.
Handlers for [group chat](#group-chat) were run there on 2026-12-06 too
(items 621 to 636): `!help` answered in the group and once after a new
login, the bot's own answer coming back without firing anything, a line
said in a group nobody had spoken in once the session was entered, two
notices passed on by instant message, the operator's `group chat`
counted through `sent:group`, and a handler quiet under `@recvim=n` from
a worn object and answering again with an exception for the group, with
every line in the group file. A stored notice, a refused session and a
conference are unit-tested only.

[RLV](#rlv) is verified by unit tests and on the local OpenSim
(`docs/test-rig.md`, items 108 to 124, 2026-11-19), with a script of the
bot's own that says to it what it is told: the version queries, the force
commands, `drop` and `follow`, and the `[persist]` table. On Second Life,
checked by hand on 2026-11-19 in three logins of two to fifteen minutes,
with `rlv = true`, wearing a collar and a relay, near objects named
`corestat` that seat an avatar and put handcuffs on it, and with `rlv cmd`:

- The version queries, at every login. The collar asked `@versionnew` ten
  seconds after the region was entered, the bot answered, and the collar
  reported "RLV ready!" four seconds later. Each `corestat` asked
  `@versionnew` and went on to force a sit. The handcuffs asked the old
  `@version`, got the `RestrainedLife viewer v0.1.0 (...)` text, and set
  their restrictions in the same second, so that text was taken as well;
  the specification does not quote it.
- `@sit:UUID=force` with the setting `drop`, five times from such objects:
  carried out as `sit`, and four of them confirmed by the simulator within
  a second, on another prim than the one named, as happens in a linkset.
  The fifth came in the same second as another from a second object, which
  took its place. The first of all switched a holding bot to manual mode.
- `rlv cmd @sitground=force` and `rlv cmd @unsit=force`: handed to the
  simulator. The log does not show what the avatar then did.
- `rlv cmd @tpto:Polasido/219/112/612=force`, inside the region the avatar
  was in: arrived within the second. A teleport to another region was not
  tried.
- `rlv cmd @tpto:219/102/611=force`, three numbers that were coordinates
  inside the region and not global ones: the bot asked for a region at
  0, 0, the grid did not answer, and the teleport ended after 60 seconds,
  during which the bot refused other commands as it does during any
  teleport. Such coordinates are refused since, before anything is sent.
  The global form with global coordinates was not tried.
- The setting `follow`, with a forced sit: `persist cur UUID` at once, the
  avatar seated within the second on another prim than the one named, and
  `persist cur cur` in the same second with the seat's position, 16 metres
  from where the avatar had stood. So Second Life answers the bot's
  question about a seat fast enough. The object then unseated the avatar
  three times within a minute, by itself and not with `@unsit=force`, and
  the bot sat it down again after 5, 10 and 20 seconds, as it does on any
  held seat: an object that lets the avatar go that way does not get rid
  of a following bot. `rlv persist drop` given meanwhile changed nothing,
  as it applies to later movements only; `rslbot ctl stand` would have.
- `rlv cmd @remattach:skull=force`: the two attachments on the skull were
  detached within a second. `@remattach` with a UUID was answered as not
  supported; that form was added afterwards and has unit tests only.
- `rlv cmd @remoutfit:shoes=force`: the shoes the avatar wore were taken
  off in two seconds. With an item's UUID in place of the kind it was
  refused.
- What is not supported yet. Over the three logins the objects sent 1,337
  commands the bot noted as not supported, nearly all of them restrictions
  and their exceptions; the handcuffs alone sent 71 messages of three
  exceptions each within two seconds. The `corestat` objects asked
  `@getstatus` eight times, after `@unsit=n`, and got no answer. A bare
  `@clear` was noted as
  malformed in these runs, wrongly; it is read as a command since.

RLV restrictions are verified by unit tests and on the local OpenSim
(`docs/test-rig.md`, items 142 to 157, 2026-11-20): restrictions held by a
rezzed and by a worn object and by `rlv cmd`, commands refused for them,
`@getstatus`, a locked attachment, the three modes, `rlv reset`, the bot's
own teleport and sit held back and released, and the persist override
setting from the config and by command. Nothing about restrictions has
been tried on Second Life: the collar, the handcuffs and the `corestat`
objects of the runs below now hold the avatar to what they send.

Not tried there: `@detach` and `@detachme` (on the local OpenSim only,
`docs/test-rig.md`, item 116), `@tpto` to another region and by global
coordinates, the setting `follow` with a forced stand, ground sit or
teleport, and commands that arrive while the avatar logs in: the first
ones came two to four seconds after the region was entered, and none had
to wait.

The inventory commands (`inventory`, `attach`, `wear`, `detach`, `anim`,
`sound`) are verified by unit tests and on the local OpenSim, where the
clothing commands can only be refused. On Second Life, checked by hand on
2026-11-19 in one region, in two runs, the second with `--verbose`:

- `attach` of three objects, by UUID and by path, without a body part: each
  answered within a second with the point the simulator chose. All three
  went to `Right Hand` and stayed there together.
- `detach` of two of them by item: each answered within a second.
- The Current Outfit folder: a link was added after each `attach` and
  removed after each `detach`, and the grid took both. An item that already
  had a link there got no second one.
- `wear` and `unwear` of a piece of clothing (shoes), three times: the grid
  took the link and the request for the new appearance and answered in two
  seconds. The log does not show what the avatar then looked like.
- What is attached: at login the bot learned of the avatar's attachments
  from the simulator, five or six of them with their points. But one that
  it had reported at one login, and that the Current Outfit folder still
  listed, it did not report at the next login seven minutes later, and an
  `attach` of that item was then carried out and confirmed, not refused. So
  on Second Life an attachment can be missing after a login, and
  `inventory -a`, `detach BODY PART` and the refusal to attach a thing twice
  are only as good as what the simulator shows.
- Six more logins in the same region later that day, all with `--verbose`,
  to find out why. They were made with a build that asked the simulator at
  once about objects it only mentions, as ones a viewer has cached, and
  marks as the account's own; the miss was first taken for such a mention.
  At each login the simulator mentioned more than 2,100 objects that way
  and marked none of them as the account's own, so that was not the cause,
  and the bot does not ask so any more.
- In the first two of them, a minute and a half apart, the bot reported
  the same five attachments within four seconds each time, all described
  by the simulator without being asked. The object missed in the first
  check had been taken off in between, so its absence was right; beyond
  that the five were not compared with what a viewer shows. `inventory`
  listed 338 entries in three seconds and `inventory -a` the five
  attachments; `attach` of one of them was refused as attached already;
  `detach` by body part answered within a second, and the link was removed
  from the Current Outfit folder.
- The other four show the gap again and what goes before it. An object was
  attached to `Right Hand` and was reported at the next two logins. Then
  another object was attached to the same point and detached again, and at
  the login after that the first one was not reported. The miss in the
  first check had come about the same way. Most likely the simulator
  itself no longer has the object on the avatar after such a login: in the
  first check it attached that object again when asked. Why it loses it is
  not known. A viewer attaches at every login whatever the Current Outfit
  folder lists and the simulator did not bring, which would hide this. The
  bot now does the same (`restore_attachments`, see
  [Attachments](#attachments)).
- Two logins with that, the same evening, `--verbose`. At the first the
  object lost before was still missing; 20 seconds after the region was
  entered the bot read the Current Outfit folder, asked for it, and the
  simulator showed it on `Right Hand` a second later. An `attach` of it
  was then refused as attached already. Meanwhile another object had been
  attached to the same point by command, and it was detached before the
  logout. At the second login the simulator brought the restored object by
  itself, so this time the same sequence lost nothing; whether that was the
  order of the attaches or chance, two logins do not tell.
- One thing in those two logins is not understood. The folder also lists an
  object that the simulator showed at no login that day. The bot asked for
  it both times, the simulator showed it on `Chin` within the second, where
  another object already was, and at the next login it was missing again.
  The avatar looked right afterwards, with nothing doubled. Whether it
  then wears two things there or one under two inventory items the log
  does not tell, and `inventory -a` was not run to see. So the bot sends
  one request at every login that changes nothing to the eye; a viewer
  would ask for the same object at every login.
- Also seen there: at the first of the two logins the simulator took 12
  seconds to show the avatar's attachments, not four as before, which
  leaves 8 of the 20 seconds the bot waits.
- In those four also: the simulator took 21 and 15 seconds to carry out an
  `attach`. The bot waits 15, so the first was answered as refused; the
  object came six seconds later and was reported, and got no link in the
  Current Outfit folder. The bot now waits 30 seconds and gives an object
  that comes later still its link; unit tests only so far.

Not tried there, or not recorded: the listing of `inventory` against what a
viewer shows, `attach` with a body part named, `unwear` by kind of
clothing, `wear` of a body part, a grid that refuses the new outfit,
`anim`, `sound`, the points the bot reported compared with a viewer, a
viewer login afterwards to see whether it finds the avatar as the bot left
it, whether an object missing after a login is on the avatar for other
people, a login with `restore_attachments = false`, a login at which the
folder lists nothing that is missing, and an `attach` the simulator takes
longer than 15 seconds over, now that the bot waits 30.

[Permission requests](#permission-requests) are verified by unit tests and
on the local OpenSim (`docs/test-rig.md`, items 125 to 141, 2026-11-20),
with scripted boxes of another avatar that ask the bot for script
permissions and give it inventory: the rules from the config and from the
`perms` commands, exceptions, a request for two permissions at once, a
request for money that is never granted, inventory offers from an object
and from an avatar accepted by rule and by hand, teleport offers accepted
by rule, with `accept tp` and with `accepttp`, and what a lost session and
a change of region do to the requests that wait. Not produced on the rig
and covered by unit tests only: an object owned by a group, a simulator
that does not say who owns an object, a grid that does not know an owner's
name, a simulator without an inventory service, and more than 100 requests
waiting. Nothing of this has been tried on Second Life: that it takes the
bot's answers to an inventory offer and to a script's permission request
as the bot builds them is known from the viewer's source only.

The [web interface](#web-interface) is verified by unit tests, among them
the server over real connections and the bot with its pages' event
streams, and on the local OpenSim (`docs/test-rig.md`, items 237 to 265,
2026-11-22) with `test-rig/web.py` and in one browser, at desktop width
and at 360 pixels: the six tabs, teleports, both scans with their buttons,
local chat and instant messages as they happen, the inventory with attach,
touch and detach, the console, the theme, the login box, the page losing
and finding the bot, the RLV refusals `tploc`, `shownearby` and `showinv`
on the page, and an override left in place by the page's own refreshes.
`scan --position` and `touch` with the UUID of an attached item were tried
there too. On 2026-11-23 (items 266 to 282) the same went through Firefox
on Linux without a difference; on an Android phone, the login, the World
tab, local chat and an instant message answered; and the nginx and Caddy
examples below, over TLS with the page and its live updates. Not tried:
the rest of the page on a phone, Safari, and anything of it on Second
Life.

The [XMPP gateway](#xmpp-gateway) is verified by unit tests, against a fake
component server in the tests, and on the local OpenSim with a local
Prosody 13 (`docs/test-rig.md`, items 165 to 178, 2026-11-20): starting
before the server, IMs and local chat both ways, commands, a stranger
refused, messages kept while Prosody was down and delivered with their
times, a restart, a wrong secret and `quit` (now `shutdown`); and, with
the addresses that carry a `$` (items 387 to 416, 2026-12-01): the channels
switched on and
off, an object's instant message in each of the three modes, script dialogs
arriving and answered, and a group's chat both ways. The rig's client is a
minimal script of the project's own; Gajim 2.6.0 and Dino 0.5.1 were tried
on the rig too, with the addresses of before the `$`. Gajim showed everything as described. Dino showed everything as
well, but sends only once a conversation is switched to unencrypted (see
"Encryption" under [XMPP gateway](#xmpp-gateway)). Conversations,
ejabberd and Second Life have not been tried.

## Build

Needs Rust 1.100 (pinned in `rust-toolchain.toml`; rustup picks it up).

```sh
cargo build --release      # binary: target/release/rslbot
cargo test
```

On Linux the default build needs the ALSA development library for
[dings](#dings) on the bot's machine (`alsa-lib` on Arch and Manjaro,
`libasound2-dev` on Debian and Ubuntu, `alsa-lib-devel` on Fedora); see
[Building without local sounds](#building-without-local-sounds) for a build
that does not.

The repository is one Cargo workspace; both commands, run at its root, build
and test all of it. Its crates are in `crates/`:

| Crate | What it is |
|---|---|
| `russel-protocol` | A library that talks to a Second Life or OpenSimulator grid: login, the simulator circuit and its messages, capabilities, a session, and the workers that ask the grid for names, profiles and inventory. It needs nothing of the bot, reads no config and writes no file. |
| `russel-core` | The bot itself: its main loop and the login, the control commands and their socket, the [permission requests](#permission-requests) it reads and keeps waiting, the events it fires and what a handler of them plugs into, payments, RLV and the logs. |
| `russel-handlers` | The handlers: what the bot does by itself when an event fires. The placement is one: it [holds the avatar's place](#holding-a-place), answers `persist` and `home`, and brings the avatar back with commands it gives the bot. The [event handlers](#event-handlers) of the `handler` command are the other: they keep the lists, [autoreply](#autoreplies), and the auto-accept rules of [permission requests](#permission-requests) as handlers and lists of theirs, answering `perms autoaccept`, `perms revoke` and the rule lines of `perms status`. |
| `russel-xmpp` | The [XMPP gateway](#xmpp-gateway). |
| `russel-web` | The [web interface](#web-interface). |
| `russel-bot` | The `rslbot` program: the command line, the config file, and putting the bot together with its handlers and its modules. |

`russel-protocol` depends on none of the others and `russel-core` only on it.
`russel-handlers`, the XMPP gateway and the web interface each depend on those
two; the gateway and the web interface do not depend on each other, and need
`russel-handlers` for their tests only. Only `russel-bot` depends on the
gateway and the web interface, and it depends on `russel-handlers` in every
build: no Cargo feature leaves the handlers out.

### Building without a module

The XMPP gateway and the web interface are optional modules of `rslbot`, the
Cargo features `xmpp` and `web` of `russel-bot`. Both are on unless the build
says otherwise:

```sh
cargo build --release -p russel-bot --no-default-features                  # neither
cargo build --release -p russel-bot --no-default-features --features web   # the web interface only
cargo build --release -p russel-bot --no-default-features --features xmpp  # the XMPP gateway only
```

### Building without time zones

The time zones of the world are the Cargo feature `timezones` of
`russel-bot`, on by default too. It brings in one crate, `jiff`, which reads
the time zone database: the host's own (`/usr/share/zoneinfo`) on Linux and
macOS, a copy built into the program on Windows. A handler then reads the
time of day in `UTC`, `SLT`, `local`, an offset or a zone by name (see [The
time of day](#the-time-of-day)). A build without it leaves the crate out and
reads `UTC` and an offset only; it refuses the other three forms where they
are written:

```sh
cargo build --release -p russel-bot --no-default-features --features web,xmpp  # both modules, no time zones
cargo build --release -p russel-bot --no-default-features --features timezones # time zones, no module
```

```
`$ev.time.zone(SLT).hour`: `SLT` needs the time zone database, and this `rslbot` was built without the feature `timezones`: it reads `UTC` and an offset such as `-08:00` only
```

The feature has nothing to do with the two modules, and nothing else differs
between the builds.

A build without a module is the same bot in everything else: the control
socket, its commands and `rslbot ctl --help` do not change, `handler` and
`autoreply` work as in a default build, and an `xmpp` command is answered as
it is when the config has no `[xmpp]` table. Such a
build still knows the module's table. A config that has it is refused before
the bot contacts any server, with exit status 2:

```
rslbot: russelbot.toml: the config has an `[xmpp]` table, but this rslbot is built without the `xmpp` module: remove the table, or use an rslbot built with `xmpp`
```

### Building without local sounds

Playing a [ding](#dings) on the bot's own machine is the Cargo feature
`local-sound` of `russel-bot`, on by default. It brings in `rodio`, with
`cpal` for the audio device and `symphonia` for WAV and Ogg Vorbis, and on
Linux it needs the ALSA development library to build. A build without it
leaves those crates out and needs no audio library; it refuses the sink
`local` and plays `web` dings as any build does:

```sh
cargo build --release -p russel-bot --no-default-features --features web,xmpp,timezones  # all but local sounds
```

```
the sink `local` needs local sounds, and this rslbot is built without them (the feature `local-sound`)
```

`sounds_dir` is read in every build, and `rslbot ctl --help` does not change.

## Run

```sh
cp russelbot.example.toml russelbot.toml   # then edit it
target/release/rslbot               # reads ./russelbot.toml
target/release/rslbot path/to/other.toml
target/release/rslbot --verbose     # also log every simulator message
```

The bot logs in, takes the avatar to the place the config describes, and
keeps it online: it logs in again after a kick, a region restart or a
network outage, with growing delays between attempts. Everything it does is
logged to standard error with UTC timestamps.

One of the signs of a lost session is the simulator's event queue, which
the bot asks over HTTP, failing for 60 seconds. A request that the
simulator holds for a while and then ends without events is no failure,
however it ends it: with HTTP 502, as OpenSimulator does, with 499, 500,
503 or 504, or by closing the connection, as some of Second Life's
simulators do after about 30 seconds in a quiet region. Viewers read it
the same way. (Until 2026-12-01 the bot took the last two for failures and
logged in anew every minute and a half in such a region.)

The place is a placement: a location (a region and coordinates in it) and a
sit state (an object, the ground, standing, or "leave it alone"). The
config describes it like this:

* `region` and `position`: the bot logs in there and teleports there when
  the login lands in another region. Without them the first login goes
  where `start` says, and the place it arrives at is the location.
* `sit` with an object's UUID: the bot sits on that object, trying again
  with growing delays when a sit fails. After three failed sits it
  teleports to the location and tries from there.
* `sit = "ground"`: the bot sits the avatar on the ground. The simulator
  does not confirm a ground sit, so the bot sends it once each time the
  avatar arrives somewhere, stands up from an object, or a placement is
  persisted, and cannot tell whether the avatar still sits.
* Without `sit` the bot does not sit the avatar.

Once the avatar is there (logged in, and seated when `sit` names an
object), the bot carries out the rest of its [startup script](#startup-script),
and a `persist` command in it decides whether the bot holds a placement
from then on, and which:

* Without one: none. The bot goes to manual mode and leaves the avatar
  alone; it only keeps it logged in. An avatar that is unseated or moved
  away stays that way, and after a kick the bot logs in at the avatar's
  last location.
* `persist cfg cfg`: `position` and `sit` exactly as the config has them.
* `persist` (which is `persist cur cur`): the position and the seat the
  simulator reported at that moment. The position is where the avatar
  really is, on its seat when it sits, and the seat is the prim the
  simulator sat it on, which in a linkset may not be the one `sit` names.

A bot that holds a placement keeps working towards "in the region it
holds" and "seated as it holds": it logs in there after a kick, teleports
back when the avatar is moved to another region, and sits again when
unseated, each with growing delays between attempts. Inside the region it
holds, it does not put the avatar back where it was: it reacts to a change
of region, and to being unseated from a held object. `rslbot ctl persist`
sets or changes the held placement while the bot runs, see
[Holding a place](#holding-a-place). Nothing of it is saved: a restarted
bot starts from the config and its startup script again.

Stop it with Ctrl-C or SIGTERM: it logs out and exits. A second signal exits
immediately.

| Exit status | Meaning |
|---|---|
| 0 | Stopped by a signal |
| 1 | Gave up: the grid rejected the credentials, or demands something the bot cannot supply |
| 2 | Bad command line or config file |

## Config

One TOML file; see `russelbot.example.toml`.

| Key | Required | Meaning |
|---|---|---|
| `login_url` | no | Grid login URL. Default: `https://login.agni.lindenlab.com/cgi-bin/login.cgi` (Second Life) |
| `user` | yes | `First Last`, or a single word (last name `Resident`) |
| `password` | one of the two | Plain password |
| `password_hash` | one of the two | Output of `rslbot hash` |
| `region` | no, but only with `position` | Region the avatar starts out in; the bot logs in there, and returns there when a `persist cfg` says to hold the configured place |
| `position` | no, but only with `region` | `[x, y, z]` inside the region; pick a spot close to the object to sit on |
| `start` | no, and only without `region` and `position` | Where the first login puts the avatar: `"home"` (its home location) or `"latest"` (where it was last). Default: `"latest"` |
| `sit` | no | What to sit on at the start: the UUID of an object, or `"ground"`. Default: the avatar stands, and the bot does not sit it |
| `object` | no | Deprecated spelling of `sit`, for a UUID only; the bot logs a warning. Not together with `sit` |
| `logs` | no | A table, `[logs]`, with the paths of the log files: `chat`, `im` and `transactions`, see [Chat and IM logs](#chat-and-im-logs). Default: no log file |
| `fetch_offline_im` | no | `true` to also fetch IMs stored while the avatar was offline. Default: `false` |
| `socket` | no | `true` to listen on the control socket, see [Control socket](#control-socket). Default: `false` |
| `requesttp_timeout` | no | Minutes after `requesttp` during which the asked avatar's teleport offer is accepted. Default: `10` |
| `scan_distance` | no | Metres (1 to 1024) within which objects are learned from the start, for `touch` and `scan`; see [Touching objects](#touching-objects). Default: learn within 32 m when `touch` or `scan` is first used, or when an RLV restriction such as `sittp` needs an object the bot does not know |
| `restore_attachments` | no | `false` to keep the bot from attaching again, after each login, what the Current Outfit folder lists and the simulator did not bring; see [Attachments](#attachments). Default: `true` |
| `sounds_dir` | no | The directory of the sound files `ding` plays, see [Dings](#dings); a relative path is relative to the working directory. The bot refuses to start when it is not a directory. Default: `ding` is refused |
| `startup` | no, and not with `startup_file` | The [startup script](#startup-script): commands the bot carries out by itself when it starts, one per line. Default: none |
| `startup_file` | no, and not with `startup` | A file that holds the startup script; a relative path is relative to the working directory |
| `xmpp` | no | A table, `[xmpp]`, that makes the bot an XMPP component, see [XMPP gateway](#xmpp-gateway). Default: no XMPP connection |
| `web` | no | A table, `[web]`, that makes the bot serve a web page to use it from, see [Web interface](#web-interface). Default: no web interface |
| `payments` | no | A table, `[payments]`, that lets the bot pay, see [Payments](#payments). Default: the bot pays nothing |
| `persist`, `rlv`, `perms`, `autoreply` | no | Deprecated: what the startup script says with commands, see [Deprecated keys](#deprecated-keys) |
| `log_chat`, `log_im` | no | Deprecated spellings of `chat` and `im` in the `[logs]` table, see [Deprecated keys](#deprecated-keys) |

### Startup script

What `rslbot ctl` changes in a running bot is not saved. What the bot is
to start with goes into the startup script: the same commands, without
`rslbot ctl` in front, which the bot carries out by itself when it starts.

```toml
startup = '''
# Settings: before the first login.
rlv mode on
rlv persist follow
perms autoaccept tp "Jane Doe"
perms autoaccept anim all
perms revoke anim 01234567-9abc-defe-dcba-987654321000
autoreply message Hello, I'm bot. I won't respond to you in next 2 hours
autoreply pause 2h
xmpp enable groups
xmpp objects channel
# The rest: once the avatar is in place.
persist cur cfg
'''
```

Write it as a TOML literal string, between `'''` and `'''`: there a
backslash and a double quote are the script's own, where a string between
`"""` would want them escaped. Like every key, `startup` has to come
before the tables (`[xmpp]`) at the end of the file. `startup_file =
"startup.rsl"` names a file with the same content instead.

* One command per line, any command of the [control socket](#control-socket).
  An argument with spaces goes in double quotes; inside them `\"` is a
  double quote and `\\` a backslash. A line end inside double quotes
  belongs to the argument, so an autoreply text can have several lines.
  An argument that starts with `${` is a [value in braces](#values): it
  goes on to the first `}` that is not between double quotes, and is kept
  as it is written, with its spaces, its quotes and its backslashes, so
  `handler morning filter add ${ev.time.zone( "UTC" ).hour} == 8` has the
  one argument `${ev.time.zone( "UTC" ).hour}` before `==`. A `${` with no
  `}` after it in the command, one in the middle of a word and one between
  double quotes are text as any other: `say the price is ${5 or so` says
  `the price is ${5 or so`.
* **Comments**: a `#` that starts a word, outside double quotes, and is
  followed by a blank or the end of the line begins a comment, which runs
  to the end of the line: `say hello # to everyone` says `hello`, and a
  line that holds nothing but a comment is skipped, as a blank line is. A
  `#` that the next character touches is text, so `accept tp #7` still
  names request 7, `attach #RLV/Collar` is a folder and `say #1 is here`
  says `#1 is here`; so is a `#` in double quotes, in `${…}` or in the
  middle of a word. Comments work the same in the body of a handler, at
  the prompt of `rslbot ctl`, on the web console and over XMPP. (Before
  this, only whole lines were comments: `say hi # there` said
  `hi # there`, and now says `hi`. Put such a text in double quotes.)
* **A block** writes the action of a handler on the lines after
  `handler NAME action`, up to a line `end` (or `end action`), with no
  quotes to escape: it is the one command `handler NAME action BODY`,
  and counts for the line it opens on. Inside it, `handler OTHER action`
  opens a block of its own, see [Actions](#actions). `handler NAME action
  -` is refused here: it is the form of `rslbot ctl`, the web console and
  XMPP that takes the whole body at once. A block still open at the end
  of the script closes there, see [With blocks](#with-blocks).
* **A `with` block** saves writing the same first words again and again:
  after `with WORDS...`, a line that starts with a dot is those words
  followed by the rest of the line, see [With blocks](#with-blocks).
* The **setting commands** at the head of the script are carried out
  before the first login: `perms`, `autoreply`, `handler`, `global`,
  `xmpp`, and `rlv` other than `rlv cmd`. RLV is then on, the rules, the
  [global variables](#variables) and the [event handlers](#event-handlers)
  with their parameters are there, and
  the channels of the
  [XMPP gateway](#xmpp-gateway) are as you want them, when the avatar
  arrives. (`xmpp` in a config without an `[xmpp]` table is a config error.) The head ends at the first other command, so put the setting
  commands first: one further down waits with the rest.
* **The rest** starts once the avatar is at the place the config describes
  (logged in, and seated when `sit` names an object; after sitting the bot
  waits up to 10 seconds to learn where the seat is). Without `persist` in
  it, the bot is in manual mode from then on, as described under [Run](#run).
  The commands are carried out in order, one at a time: each after the
  answer of the one before, so a `sit` after a `tp` is sent when the avatar
  has arrived.
* **`sleep DURATION`** lets time pass between two commands: a whole number
  and a unit for each of `d`, `h`, `m` and `s` that is needed, in that
  order and without spaces (`5s`, `2m`, `1h30m`), or `0`, at most 365
  days. It is the script's own: the control socket, the web interface and
  the XMPP gateway refuse it. It is no setting command, so the head ends in
  front of it. It needs no session: a kick in the middle neither ends nor
  lengthens it, and the command after it is carried out, or refused, as it
  is when it is due. RLV holds no sleep back, and an `rlv mode override`
  stays for the command after it. `shutdown` ends a sleep at once.
* **`spawn COMMAND...`** has a command carried out without its end being
  waited for (see [Not waiting: spawn](#not-waiting-spawn)): when it is
  answered `spawned`, the next command starts at once, and a refusal that
  comes later is in the operator log and does not stop the script. One
  that is refused at once stops it as without `spawn`. A setting command
  stays one behind `spawn`.
* The script is checked before the bot contacts any server. An unknown
  command, a wrong number of arguments, an unclosed quote, and a setting
  command at the head that is refused (`perms autoaccept money all`,
  `handler greet enable` for a handler that has no action, or a `global
  NAME add` with a value that does not read as the type of its elements)
  are
  config errors: the bot names the line and exits with status 2.
* A command of the rest that is refused when it is due (`sit` on an object
  that is not there) stops the script: the commands after it are not
  carried out, the bot keeps running, and the log says how many were left
  out. The script does not wait for a lost connection to come back.
* The script is carried out once. It does not start again after a kick, a
  region restart or a network outage.
* If you move the avatar (`tp`, `sit`, `stand`, an accepted teleport
  offer) or run `persist` or `home` before the avatar is in place, the
  rest is not carried out, as the bot then no longer goes to that place.
  The setting commands have been carried out by then. Once the rest has
  started, your commands do not stop it.
* The script's commands count as yours: [RLV restrictions](#restrictions)
  apply to them, and a `tp`, `sit` or `stand` in it puts the bot in manual
  mode. `shutdown` at the end makes a bot that logs in, does its commands
  and leaves.

The log shows each command with the line it starts on, and what came of it:

```
startup: line 2: rlv mode on
startup: line 2 answered: rlv: on
...
startup: the avatar is in place; carrying out the rest of the startup script
startup: line 10: persist cur cfg
startup: line 10 answered: Target/129.33/127.6/26.45 11111111-2222-3333-4444-555555555555
startup: the script is done
```

A rest that sits down, waits five seconds once seated, and then touches a
button:

```
sit 09090909-0909-0909-0909-090909090909
sleep 5s
touch 0a0a0a0a-0a0a-0a0a-0a0a-0a0a0a0a0a0a
```

```
startup: line 1: sit 09090909-0909-0909-0909-090909090909
startup: line 1 answered: seated on 09090909-0909-0909-0909-090909090909
startup: line 2: sleep 5s
startup: line 2 done
startup: line 3: touch 0a0a0a0a-0a0a-0a0a-0a0a-0a0a0a0a0a0a
startup: line 3 done
startup: the script is done
```

A command of the rest that is spawned is answered `spawned` in the log
(`startup: line 1 answered: spawned`) when it goes on by itself.

### Deprecated keys

`persist`, `rlv`, `perms` and `autoreply` are the older way to say what
the startup script says. They still work as they did, and what they set is
in place before the script's first command; the `persist` setting is
applied when the avatar is in place, before the rest of the script. For
each of them a config uses, the bot logs at startup what to write instead:

| Deprecated | In the startup script |
|---|---|
| `persist = "cur"`, `persist = "cfg"`, `persist = ["cfg", "cur"]`, and `position` and `sit` under `[persist]` | `persist cur cur`, `persist cfg cfg`, `persist cfg cur`: the same two words, after the setting commands |
| `persist = "off"`, `persist = false` | Nothing: leave the key out |
| `rlv = "follow"` under `[persist]` | `rlv persist follow` |
| `override = ["sit", "tp"]` under `[persist]` | `rlv persist override sit tp` |
| `rlv = true` | `rlv mode on` |
| `anim = "all"`, `tp = ["Jane Doe"]` under `[perms.autoaccept]` | `perms autoaccept anim all`, `perms autoaccept tp "Jane Doe"` |
| `anim = [...]` under `[perms.except]` | `perms revoke anim ...`, after `perms autoaccept anim all` |
| `[autoreply]` with `message` and `pause` | `autoreply message ...` and `autoreply pause ...` |

`log_chat` and `log_im` are the older spellings of `chat` and `im` in the
`[logs]` table. They still work, and the bot logs at startup the line to
write under `[logs]` instead:

```toml
# was: log_chat = "chat.tsv"
[logs]
chat = "chat.tsv"
```

A config may not name one file both ways: `log_chat` together with `chat`
under `[logs]` is an error. Like every table, `[logs]` goes after the keys
that are not in a table.

`[perms.except]` was meant for kinds whose rule is `"all"`. The table also
takes an exception for a kind whose rule is a list (one object of an
avatar that is listed), and no command sets that; the bot says so when a
config has one.

The deprecated `persist` takes these forms:

| Form | Meaning |
|---|---|
| `"off"` or `false` | Hold nothing: manual mode once the avatar is in place. The same as leaving `persist` out |
| `"cfg"` | Keep holding `position` and `sit` as configured |
| `"cur"` | Hold the position and the seat the simulator reported |
| `["cfg", "cur"]` | An array of two, each `"cur"` or `"cfg"`: the first for the position, the second for the seat |
| `[persist]` | A table with any of the keys below. As a TOML table it has to come after all other keys |

| Key of `[persist]` | Meaning |
|---|---|
| `atstart` | `true` or `false`: whether the bot holds anything once the avatar is at the place above. Default: `true` when the table has `position` or `sit`, `false` otherwise. `atstart = true` alone is `persist = "cur"`; `atstart = false` together with `position` or `sit` is an error |
| `position`, `sit` | Each `"cur"` or `"cfg"`, as in the array; one that is left out is `"cur"` |
| `rlv` | `"drop"` or `"follow"`: what a sit, stand or teleport forced through [RLV](#rlv) does to the place the bot holds. Default: `"drop"`. It says nothing about `atstart`, so a table with only `rlv = "follow"` holds nothing at the start |
| `override` | `"sit"`, `"tp"` or an array of both: what the bot does by itself towards the place it holds whatever RLV restrictions say, see [What the bot does by itself](#what-the-bot-does-by-itself). Default: nothing. Like `rlv`, it says nothing about `atstart` |

### Upgrading

Configs written for earlier versions still load, but these things changed:

* **A sub cannot be named `give`**, the word of the new command (see
  [Giving items](#giving-items)); a startup script that defines one stops
  at that line with an error that names the word.
* **With `rlv = true`, `share` and `share_sec` take effect**: a collar
  that holds `share` now refuses [`give`](#giving-items), where before
  it was kept with no effect. Its exceptions, `share:UUID`, name the
  avatars the bot may still give to.
* **The listing of `inventory` has a sixth field**, after the path: what
  the avatar may not do with the item (see [Inventory](#inventory)). The
  first five fields are as they were, so `cut -f5` and a split on tabs
  keep working; a script that takes everything after the fourth tab as
  the path has to stop at the next tab.
* **`accept-script` grants a script's request the permissions its rules
  cover.** A request for `anim`, whose rule is `all`, and `controls`,
  which has none, waited whole; now the script is granted animations
  alone, the request no longer waits, and `accept controls` cannot grant
  the rest. The rules live in the `if` blocks of the action of
  `accept-script` now (see [The handlers and sets of the
  rules](#the-handlers-and-sets-of-the-rules)): its filter has no entry
  of the short form, `handler accept-script show` gives the blocks where
  it gave four expressions, and the handler fires for every script's
  request, which counts towards its rate limit. To keep requests with a
  permission waiting whole, add a test to the handler while it is
  disabled; with this one a request that asks for `controls` waits for
  you, as before:

  ```
  rslbot ctl handler accept-script disable
  rslbot ctl handler accept-script filter add $ev.permissions not contains controls
  rslbot ctl handler accept-script enable
  ```

  Tests and expressions you added to the filter of `accept-script` stay,
  and they are yours. An action you gave it gets the short form's lines
  in front of it.
* **A sub cannot be named `for`, `local`, `locals` or `return`**, the
  words of the new [blocks](#locals-for-blocks-and-return); a startup
  script that defines one stops at that line with an error that names the
  word.

* **A handler cannot be named `this` or `parent`.** Inside an action the
  two words name the handler whose action it is and the one it depends
  on (see [Dependent handlers](#dependent-handlers)); a startup script
  that makes a handler of either name stops at that line with an error
  that says so. The handler `pause on` makes now has the action
  `handler parent pause start KEY...`, so `handler greet:pause show`
  gives `parent` where it gave `greet`; it does what it did, and so does
  `autoreply`. An action that spells the names out works as before.
* **The `list` command is gone**, and so are `param add` and `param set`:
  a handler's parameters and the global variables are
  [variables](#variables) now, made and changed with one set of forms,
  the name first and the form after it. A startup script that has a
  `list` line stops there with an error that names the new commands, and
  one with `param add` or `param set` stops with one that says what to
  write. Nothing was saved, so nothing is converted; rewrite the script:

  | Before | Now |
  |---|---|
  | `handler H param add P TYPE` | `handler H param P type TYPE` |
  | `handler H param add P` | the same with the type it needs; there is no `any` |
  | `handler H param set P VALUE...` | `handler H param P set VALUE...` |
  | `list L type TYPE`, read by one handler | `handler H param L type set<TYPE>` |
  | `list L type TYPE`, read by several | `global L type set<TYPE>` |
  | `list L add ...`, `remove ...`, `clear`, `show`, `delete` | the same after `handler H param L` or `global L` |
  | `list` | `global`, and `handler H param` |
  | `... in L` | `... in $params.L` or `... in $globals.L` |
  | a list named with `-` | the name with `_` |
  | `list accept-tp add "Jane Doe"` | `handler accept-tp param avatars add "Jane Doe"`, or `perms autoaccept tp "Jane Doe"` as before |

  The rules of `perms` keep their entries in sets among the parameters
  of their handlers (see
  [The handlers and sets of the rules](#the-handlers-and-sets-of-the-rules)),
  and **a rule goes with its handler**: `handler accept-tp delete` leaves
  `tp: none`, where the lists `accept-tp` and `except-tp` used to stay. A
  parameter nothing reads no longer holds `enable` back, and every form
  of `param` works on an enabled handler, but `delete` and a `type` that
  changes the type of a variable an enabled handler reads.

* With `rlv = true`, the restrictions that objects set are obeyed now.
  Earlier versions noted every one of them as not supported; a collar or a
  piece of furniture that sent them all along now holds the avatar, your
  `rslbot ctl` commands and the bot's own return to its place. See
  [Restrictions](#restrictions); `rslbot ctl rlv status` shows what is
  held, `rlv reset` and `rlv mode off` are the ways out, and
  `override = "tp"` in the `[persist]` table keeps the bot returning to
  its place.

* The bot used to hold `position` and the `sit` UUID for as long as it
  ran: it teleported back when the avatar was moved to another region and
  sat again when unseated. Now it goes there and sits once, and then
  leaves the avatar alone unless `persist` is set. Add `persist = "cfg"`
  to keep the old behaviour.
* A config without `region` used to mean "never teleport". With `persist`
  set, the bot now returns to the place the first login arrived at when
  the avatar is moved to another region, and logs in there after a kick.
  Without `persist` it still does not move the avatar by itself, but it
  does not sit it again either.
* `rslbot ctl home` returns to the last persisted placement, which need not
  be the configured one; `rslbot ctl persist cfg cfg` returns to the config.
* A `[persist]` table holds something at the start only when it has
  `position`, `sit` or `atstart = true`. An empty `[persist]` table used to
  mean `"cur"` for both; write `atstart = true` into it to keep that.
* `rslbot ctl accepttp AVATAR` is now `rslbot ctl accept tp [AVATAR]`. The
  old name still works. Under either name the avatar is no longer looked
  up on the grid: it is compared with the avatars whose offers wait, so a
  name nobody offered under is answered with "there is no teleport offer
  from ..." where it used to be "the grid knows no avatar named ...".
* With `rlv = true`, `recvim`, `recvim_sec` and `recvimfrom`, which the
  bot used to keep without an effect, now hide the instant messages they
  name and answer their senders, as an RLV viewer does. A restriction an
  object holds takes effect as soon as the new version runs.
* With `rlv = true`, `recvchat`, `recvemote` and their variants, which the
  bot used to keep without an effect, now decide what an [event
  handler](#local-chat) hears: a line of local chat they hide from the
  avatar fires no `chat` event. The chat log, the XMPP gateway and the web
  page show every line as before.
* A handler made for the family `sent` is handed the lines of chat the bot
  says on command too, as `sent:chat` events, which carry no `to`. One
  that reads `$ev.to` in its pause key or its action gives such a firing
  up, with a line in the log, for every line the bot says. Make it for
  `sent:im` to keep it to instant messages, as `autoreply` and
  `handler NAME pause on sent:im` do.
* A handler made for the family `sent` is handed the lines the bot says
  in a group as well, as `sent:group` events, and its `to` is an `Avatar`
  or a `Group` from now on. One that compares `$ev.to` in a test, has it
  in its pause key or hands it to `handler NAME pause start` as an avatar
  is refused by `enable`, with `Avatar | Group` in the error; in the
  startup script that is a config error. Make it for `sent:im`, or write
  `$ev.to.Avatar`, to keep it as it was. `autoreply` and
  `handler NAME pause on sent:im` are made for `sent:im` and are
  untouched.
* Inventory offers and scripts' requests for permissions, which the bot
  used to drop unread, are written to the log and wait for
  `rslbot ctl accept`. Nothing is accepted by itself without `perms
  autoaccept` commands in the startup script.
* `persist`, `rlv`, `[perms]` and `[autoreply]` are deprecated in favour of
  the [startup script](#startup-script). They still work; the bot logs
  what to write instead, see [Deprecated keys](#deprecated-keys).
* `log_chat` and `log_im` are deprecated in favour of the `[logs]` table,
  which also takes the new transactions file. They still work; the bot
  logs what to write instead.
* Autoreply is an [event handler](#event-handlers) now, which the
  `autoreply` command and the `[autoreply]` table set up. It answers as it
  did, but for two things. An `im` you send while autoreply is off no
  longer starts the recipient's pause: after `rslbot ctl im "Jane Doe" ...`
  and then `autoreply on`, Jane Doe's next message is answered. And
  autoreply has a rate limit: when it would answer more than 50 avatars
  within a minute it switches itself off, says so in the log and in
  `autoreply status`, and stays off until `autoreply on`.
  `rslbot ctl handler autoreply rate limit 500` raises the limit. See
  [Autoreplies](#autoreplies).
* `status` has a second line, `avatar`, with the avatar's name, and, for
  an interface that may pay, two lines `balance` and `limit` at its end. A
  script that reads `status` by line number needs adjusting.
* With `rlv persist follow`, a forced `@sit` is carried out as the sit it
  is, and the bot holds the seat from the moment that sit has gone out.
  Until now the bot held the seat first and sat the avatar with a step of
  its own in place of the forced sit. What you see of it: the log has
  `rlv: sitting on UUID` before `rlv: following: persist cur UUID`, the
  bot's own first try at a seat that the forced sit missed comes 5 seconds
  later, and a forced sit on an object the bot knows to be in another
  region is no longer refused before it is tried. It goes out, fails at
  the simulator, and the log says that nothing is held for it. See [Forced
  movement and the place the bot
  holds](#forced-movement-and-the-place-the-bot-holds).
* The placement is a [handler](#event-handlers) now, and the teleports,
  sits and stands the bot does by itself to keep the avatar in its place
  are commands it gives. `persist`, `home` and `status` answer as they
  did, and the bot holds its place as it did. The log differs in these
  lines:

  | Before | Now |
  |---|---|
  | `teleporting to "Target" at 128, 128, 25` | `handler: teleporting to "Target" at 128, 128, 25` |
  | `sitting on UUID`, `sitting on the ground`, `standing up` | `handler: sitting on UUID`, `handler: sitting on the ground`, `handler: standing up` |
  | `rlv: Collar <...>: sit:UUID=force: persist cur UUID` | `rlv: following: persist cur UUID`, after the lines of the forced sit |
  | `placement: holding ...` after every `persist` and `home` | Only when the mode or what is held has changed, and once when the bot starts |
  | `placement: holding ...`, then `connected, in region "Home" (the target region)`, at the first login of a config without `region` | `connected, in region "Home"`, then `placement: holding ...` |
  | `sitting on UUID`, then `not seated on the target`, after an arrival | `not seated on the target`, then `handler: sitting on UUID` |

  The other lines of the placement keep their text: `seated on UUID`,
  `unseated; sitting again in 5 s`, `sit failed: ...; next attempt in 5
  s`, `teleport failed: ...; next attempt in 10 s`, `config: persist cur
  cur`, `the avatar is in place and persist is off`, the `rlv: holding
  back ...` lines and `placement: manual; ...`. With a `sit` in the
  config, `persist = "off"` or no `persist` at all, and no startup script,
  the bot used to go to manual mode the moment the avatar was seated; it
  now waits for the seated position first, for at most 10 seconds, as it
  always did with `persist = "cur"`.

* Auto-accept is a handler now too. It holds the `perms` rules, is handed
  every request once the request waits, and accepts one the rules cover
  with the `accept` command you would give. `perms autoaccept`, `perms
  revoke`, `perms status`, `perms waiting`, `accept` and `decline` answer
  as they did, and the same requests are accepted. These things differ:

  * Every request the bot does not drop has a number, also one the rules
    accept at once. Such a request used to have none, so the numbers of
    the requests that wait now skip one for each request that was
    auto-accepted in between: after requests 1 and 2 and an auto-accepted
    offer, the next to wait is request 4. A request RLV has the bot
    accept (`accepttp`, `accepttprequest`, `acceptpermission`) still has
    no number.
  * A request the rules accept takes its place among the waiting ones
    first. So a teleport offer, a friendship offer or a request to be
    teleported that is auto-accepted replaces an older one of the same
    avatar that waited; it used to leave the older one waiting.
  * A teleport offer the rules accept is a command of the handler: the
    line that says it was accepted comes when the teleport has ended.
  * The log differs in these lines:

  | Before | Now |
  |---|---|
  | `<request>: accepted by itself` | `autoaccept: <request>: accepted` |
  | `<request>: cannot be accepted now: <reason>; \`rslbot ctl accept tp\` accepts it`, for a request the rules accept | `autoaccept: <request>: cannot be accepted now: <reason>`, then `<request>: waits; \`rslbot ctl accept tp\` accepts it` |
  | `<request>: waits, as controls is not auto-accepted for it; \`rslbot ctl accept anim\` accepts it` | `autoaccept: <request>: controls is not auto-accepted for it`, then `<request>: waits; \`rslbot ctl accept anim\` accepts it` |
  | `<request>: accepted by itself`, for a script's request under `acceptpermission` | `<request>: accepted for RLV, which holds \`acceptpermission\`` |
  | `bot: accepted by itself: invitation from ... into ...: confirmed` | `autoaccept: invitation from ... into ...: accepted` |

  The lines of a request that waits, of one RLV drops, and of your own
  `perms`, `accept` and `decline` commands keep their text.

* The auto-accept rules are [handlers and lists](#the-handlers-and-sets-of-the-rules)
  now, kept by `perms autoaccept` and `perms revoke` as a short form. A
  config and a startup script load as they are, and `perms status`
  answers as it did; on the first start the log says what the config's
  rules made, and `handler list` shows handlers named `accept-...` that
  you did not make, whose entries are kept as the first note above says.
  Those names are taken. The handler written in Rust that held the rules is
  gone, and its lines in the log with it: `autoaccept: <request>:
  accepted` is now `handler accept-tp: acting on request:tp` and
  `handler accept-tp: <request>: accepted`, and a refused `accept` is
  `handler accept-tp: accept tp #1 refused: <reason>`. A request of
  several kinds that waits has no line of a handler before the bot's.

  The handlers can say less than the rules did, and where they cannot say
  it the request waits. A handler of your own accepts each case again:

  * A name no longer matches an invitation whose inviter the grid did not
    find, and once `group` has an exception that is an avatar, such an
    invitation waits. `handler clubs filter add $ev.inviter_name == "Jane
    Doe"`, with `$ev.fee == 0`, accepts it by the name as the invitation
    gives it.

  * Each of the handlers has the rate limit of 50 firings in a minute and
    is switched off when it reaches it; the requests after that wait.
    `perms status` shows it as `(off: accept-...)`, and `perms
    autoaccept` for the kind switches it on again. The four script
    permissions share the limit of `accept-script`. `handler
    accept-script rate limit 200` raises it.

  * The arrival of a teleport offer the rules accept is held back from
    the other handlers, as that of any `accept $ev` is. Put what is to
    follow it into the action of `accept-tp`, after `accept $ev` (see
    [Requests](#requests)).

* The short form has one handler for a kind, on
  [filter expressions](#expressions), and these are no longer made:
  `accept-anim`, `accept-attach`, `accept-controls` and `accept-camera`,
  which `accept-script` takes the place of; every `accept-KIND:object`,
  `accept-group:group` and `accept-experience:experience`, which are
  expressions of `accept-KIND` now; and the list `accept-script-kinds`.
  The entries and the exceptions are sets among the parameters of their
  handler now (see the change above). A line of a startup script that
  names one of the handlers fails with the error for a handler that does
  not exist, and the script stops there, as a line that adds to
  `accept-script-kinds` does:

  | Before | Now |
  |---|---|
  | `handler accept-anim rate limit 200`, and the like for the other script permissions | `handler accept-script rate limit 200` |
  | `handler accept-anim:object ...`, `accept-group:group ...`, `accept-experience:experience ...` | the same for `accept-KIND` |
  | `anim` added to `accept-script-kinds` | `perms autoaccept anim all` |

  These requests, which waited since the short form came, are accepted
  again as the rules say:

  * a script's request for several permissions when the sender is
    accepted for each of them, by a list or by `all`;
  * under `acceptpermission`, a request for `attach` or `controls`
    together with another permission that is auto-accepted;
  * the request of a sender who is an exception of a script permission
    the request does not ask for;
  * a group's object, for a kind that has an avatar as an exception.

  Handlers you wrote for them, as this section said before
  (`janes-dances`, `rlv-anim`, `anim-only`, `deeded`), may go: a request
  that two handlers accept is accepted once.

* Filters have [tests with `is`](#tests-with-is): `is null` and `is not
  null`, and `is` with a type. `is` was no operator before, so a filter
  that worked works unchanged; `null` on the right of any other operator,
  as in `$ev.sender.owner == null`, is refused by `enable` now, with a
  pointer to `is null`.
* For the kinds an object can ask for, the entry of an exception that is
  an avatar is `$ev.sender.person is null or $ev.sender.person not in
  $params.except_avatars` now (`$params.KIND_except_avatars` in
  `accept-script`), in place of `$ev.sender.owner.kind == group or ...`.
  **A request from an object whose owner the grid has not confirmed is
  accepted again** beside such an exception, under `all` or when a list
  holds the object, as the rules say and as the bot did before the short
  form: an exception that is an avatar matches no request with no avatar
  behind it. The owner nobody confirmed may be the avatar the exception
  names. To keep such requests waiting, add the test to the kind's
  handler while it is disabled; it keeps a group's object waiting too, as
  it has no avatar behind it either:

  ```
  rslbot ctl handler accept-script disable
  rslbot ctl handler accept-script filter add $ev.sender.person is not null
  rslbot ctl handler accept-script enable
  ```

  A handler you wrote to accept them by a list of your own, as this
  section said before (`known`, whose test was that `$ev.sender` is in
  that list), may go.

* A handler written in Rust that gives `pay` pays now only when
  `payments.perms` lists `"handler"`, whichever interface set it up; it
  used to pay as `ctl` does. No handler of this repository gives one.
  Scripted handlers may use `pay` in an action, see
  [Pay in an action](#pay-in-an-action).
* A handler of the startup script for `region`, `teleport` or `sit`
  events no longer hears the arrival of a teleport offer that another
  handler accepted with `accept $ev`: the events of an action's movement
  are held back, see [Movement in an action](#movement-in-an-action).
  Put what it did into the accepting action, after `accept $ev`, which
  goes on once the avatar has arrived. A handler written in Rust still
  hears it.
* The names of avatars, groups and experiences, the owner of an object and
  the `name` and `person` of a sender are [lazy fields](#lazy-fields) now:
  a handler that reads one waits for the grid to give it. Where
  `$ev.sender.display_name` read as absent for an avatar the bot had not
  looked up, it now waits for the name, up to 5 seconds: a test on it can
  hold where it did not, an action that was given up sends, a failed
  lookup writes a line, and the handler's later events wait behind the
  lookup. Write `.quick()` after the field to keep what it did:
  `$ev.sender.display_name.quick()`. `autoreply` and the handlers of
  `perms autoaccept` read no such field and are unchanged.
* `$friends` and `$groups` are lazy too, see [Lists the bot
  keeps](#lists-the-bot-keeps). A test on `$groups` right after a login,
  before the grid has listed the avatar's groups, waits for the list up to
  5 seconds and is then decided, where it did not hold, `not in` included;
  the handler's later events wait behind it. A test on a list whose
  lookup fails, as without a session, writes a line where it wrote none.
  Write `.quick()` after the list to keep what the test did:
  `$ev.group not in $groups.quick()`. `autoreply` and the handlers of
  `perms autoaccept` test neither list and are unchanged. Rolling back to
  an older build means dropping such a method: it refuses one.

To keep the plain password out of the file:

```sh
target/release/rslbot hash          # type the password; prints $1$...
printf 'secret\n' | target/release/rslbot hash
```

Put the printed value in `password_hash` and leave `password` out.

## Chat and IM logs

The bot reads local chat the avatar hears and instant messages sent to it,
from avatars and from objects, and writes each one to standard error. It
talks only when told to through the [control socket](#control-socket) or
the [XMPP gateway](#xmpp-gateway), or by an [event
handler](#event-handlers) you gave an action that speaks, and answers
instant messages by itself
only with an [autoreply](#autoreplies) or another
[event handler](#event-handlers), and when RLV `recvim` hides them
(see [Restrictions](#restrictions)). The instant messages it sends as
plain messages are recorded too, as kind `im_out`, and those it sends as
automatic responses as kind `im_auto`, whoever gave the command. The chat and the notices of the avatar's groups are
recorded apart, as [group messages](#group-chat-and-notices). Offers
(teleport offers and requests included; those appear on standard error
only), invitations, conferences and typing notifications are not
recorded.

The `[logs]` table names the files the bot appends to:

```toml
[logs]
chat = "chat.tsv"
im = "im.tsv"
group = "group.tsv"
transactions = "transactions.tsv"
```

With `chat` and/or `im` set, each message is also appended to that file as
one tab-separated line (UTF-8). The file is created when missing and gets a
header line when it is empty; relative paths are relative to the directory
the bot is started in. A file that cannot be opened makes the bot exit with
status 2 before it logs in. `group` and `transactions` are described
[below](#group-chat-and-notices).

| Column | Content |
|---|---|
| `time` | UTC, `YYYY-MM-DDTHH:MM:SSZ`: when the bot received the message, or when it was sent for an IM stored offline |
| `kind` | Chat: `whisper`, `say`, `shout`, `region`, `owner`, `direct`, `debug`. IM: `im` (from an avatar), `object` (from a script), `im_out` (sent by the bot on command), `im_auto` (an automatic answer the bot sent) |
| `avatar_name` | The speaker; for an object, its owner; for `im_out` and `im_auto`, the recipient |
| `display_name` | That avatar's display name |
| `object_name` | The object's name; empty for an avatar |
| `object_uuid` | The object's UUID; empty for an avatar |
| `text` | The message |

Inside a field, tab, line feed, carriage return and backslash are written as
`\t`, `\n`, `\r` and `\\`. Display names and owners' names are looked up on
the grid; a name the grid does not supply within 5 seconds is left empty, as
are the owner columns of a group-owned object.

An instant message the bot sends is one `im_out` row whose avatar columns
name the recipient, for example (tabs shown as `<TAB>`):

```
2026-11-18T17:04:23Z<TAB>im_out<TAB>Jane Doe<TAB>JD<TAB><TAB><TAB>are you there?
```

An automatic answer follows the row of the message it answers:

```
2026-11-20T10:00:00Z<TAB>im<TAB>Jane Doe<TAB>JD<TAB><TAB><TAB>hi
2026-11-20T10:00:00Z<TAB>im_auto<TAB>Jane Doe<TAB>JD<TAB><TAB><TAB>back later
```

Chat the bot says on channel 0 comes back from the simulator and is logged
as heard, like anyone else's. Chat on other channels is not heard by
avatars, so it appears on standard error only.

`fetch_offline_im = true` makes the bot ask, after each login, for the IMs
stored while the avatar was offline. Fetching removes them from the grid: a
viewer logging in as this avatar afterwards will not see them.

The bot logs in with `agree_to_tos` set, so it accepts a grid's terms of
service on the account's behalf, including changed terms, without showing
them to anyone.

### Group chat and notices

Every line of chat in the session of a group the avatar is in, every line
the bot says there with [`group chat`](#groups), and every group notice is
a group message. Each one is written to standard error as one line, and,
with `group` set under `[logs]`, appended to that file as a row of nine
tab-separated columns, with the same time, escaping and header as the
other files:

```
time	kind	group_name	group_uuid	avatar_name	display_name	subject	attachment	text
```

| Column | Content |
|---|---|
| `time` | UTC: when the bot received the message or said the line; for a notice stored while the avatar was offline, when it was sent |
| `kind` | `chat` (heard), `chat_out` (said by the bot on command) or `notice` |
| `group_name`, `group_uuid` | The group |
| `avatar_name`, `display_name` | Who said or sent it; for `chat_out` the bot's own avatar. A notice that does not give its sender's UUID has no display name |
| `subject`, `attachment` | A notice's subject and the name of the item attached to it; empty for chat |
| `text` | The line, or the notice's text |

A notice's attachment is named, never taken. A line the grid delivers back
that the bot said itself, as OpenSim and, by all signs, Second Life do, is
not recorded twice. Lines of conferences
(ad-hoc sessions) are not recorded. The bot answers no group message by
itself: only an [event handler](#group-chat) you made does. The owners of the [XMPP gateway](#xmpp-gateway) get the group
messages from an address for each group, and can speak in a group there,
once its `groups` channel is switched on (`xmpp enable groups`; see
"Groups" there); otherwise none is passed to them. Under [RLV](#restrictions) `recvim`, a
line is recorded as `(blocked by RLV: recvim)`.

### Transactions

The bot records the avatar's L$ transactions: every payment it makes (see
[Payments](#payments)) and every transaction the grid reports to the avatar
while it is online: a payment received, an object's payout, a fee. Each one
is written to standard error, with or without a `[payments]` table, and,
with `transactions` set under `[logs]`, appended to that file as one row of
twelve tab-separated fields, with the same escaping, header line and
appending as the chat and IM files:

```
time	kind	amount	balance	counted	type	party_uuid	avatar_name	display_name	object_name	object_uuid	text
```

| Column | Content |
|---|---|
| `time` | UTC, `YYYY-MM-DDTHH:MM:SSZ`: when the bot learned how it ended |
| `kind` | `paid` (the bot's payment, confirmed by the grid), `unconfirmed` (the bot's payment, neither confirmed nor refused within 15 s), `failed` (the grid reports it failed), `received` (the avatar was paid), `spent` (the avatar paid, and it was no payment of the bot's: a fee, a purchase in a viewer, a confirmation that came too late) |
| `amount` | Whole L$ |
| `balance` | The balance the grid reported with it; empty for `unconfirmed` |
| `counted` | How much of the amount counts against the limit: the amount for a `paid` or `unconfirmed` payment that counts, 0 for everything else |
| `type` | The grid's number for the kind of transaction (5001 a gift to an avatar, 5008 paying an object, ...) |
| `party_uuid` | The avatar or group that paid or was paid; for a payment to an object, its owner |
| `avatar_name`, `display_name` | That avatar's names, looked up as for messages; empty for a group |
| `object_name`, `object_uuid` | For a payment of the bot to an object: the object |
| `text` | What the grid said about it. For a gift with a description, as a viewer shows it: `You paid Jane Doe L$3: test payment`, `Jane Doe paid you L$5: for the hat`; for the bot's own payment, the description it sent when the grid does not repeat it |

A payment of the bot and the grid's confirmation of it are one row. The
grid has no request by which a viewer, or the bot, can fetch past
transactions: what happens while the avatar is offline shows in the
balance only.

The transactions file is also the record of the [spending
limit](#payments): at startup the bot reads it, and the rows with
`counted` greater than zero give what was spent in the current period, so
a restart does not renew the limit. Moving, truncating or editing the file
does: that is the operator's decision to make. A row that is cut short or
cannot be read is skipped, and the bot says how many it skipped; a file
whose first line is not the header above is a config error. When a row
cannot be written (a full disk, a file made read-only), it waits, and the
bot refuses every further payment that counts until it is written; it
tries again at each `pay`.

## Control socket

With `socket = true` in the config, a running bot takes commands on a local
socket, and `rslbot ctl` sends them:

```sh
target/release/rslbot ctl say hello there          # local chat, channel 0
target/release/rslbot ctl say /1 test message      # channel 1
target/release/rslbot ctl shout over here
target/release/rslbot ctl im "Jane Doe" are you there?
target/release/rslbot ctl stand
target/release/rslbot ctl tp 128 128 25 Blue Lagoon
target/release/rslbot ctl status
target/release/rslbot ctl scan 20 -n bench          # what is around, by name
target/release/rslbot ctl scan avatars chat         # who hears local chat
target/release/rslbot ctl friends                   # the friends, and who is online
target/release/rslbot ctl profile "Jane Doe"        # who an avatar is
target/release/rslbot ctl persist                   # stay here, like this
target/release/rslbot ctl home
target/release/rslbot ctl inventory "Bot gear"      # what the avatar owns there
target/release/rslbot ctl attach "Bot gear/Radio" left hand
target/release/rslbot ctl anim play "Bot gear/Dance"
target/release/rslbot ctl rlv mode on               # let owned objects steer the avatar
target/release/rslbot ctl rlv cmd @versionnum=5     # an RLV command, by hand
```

| Command | Does |
|---|---|
| `say MESSAGE...` | Local chat, read the way a viewer's chat bar reads it (below) |
| `shout MESSAGE...`, `whisper MESSAGE...` | Local chat on channel 0, shouted or whispered; the message is sent as it is |
| `im [--type TYPE] AVATAR MESSAGE...` | Instant message. `--type autoresponse` sends it as an automatic response; see [Talking](#talking) |
| `stand`, `unsit` | Stand up (two names for the same command) |
| `sit UUID` | Sit on that object. Answers when the simulator has confirmed, or after 15 s with an error |
| `sit ground` | Sit on the ground |
| `tp X Y [Z] [REGION...]` | Teleport. Without `REGION`, inside the current region; without `Z`, at the current height. Answers on arrival or with the reason it failed |
| `tplm LANDMARK` | Teleport to where a landmark of the inventory points. `LANDMARK` is one argument, a path or a UUID as the [inventory](#inventory) commands take an item. Answers on arrival or with the reason it failed |
| `requesttp AVATAR [MESSAGE...]` | Ask the avatar to teleport the bot to them; when they agree, the bot goes |
| `accept KIND [WHO]` | Accept a request that waits: `accept tp` a teleport offer (and go), `accept tprequest` an avatar's request to be teleported to the bot, `accept inventory` an inventory offer, `accept friend` a friendship offer, `accept anim`, `attach`, `controls` or `camera` a script's request for permissions, `accept experience` its request to take part in an experience. Without `WHO`, the one that came last; `#` and a number names one. See [Permission requests](#permission-requests) |
| `decline KIND [WHO]` | Turn such a request down as a viewer's user does, and forget it. See [Declining](#declining) |
| `addfriend AVATAR [MESSAGE...]` | Offer an avatar friendship. See [Friends](#friends) |
| `accepttp [AVATAR]` | The older name of `accept tp [AVATAR]`; deprecated |
| `sendtp AVATAR [MESSAGE...]` | Offer the avatar a teleport to the bot |
| `touch UUID [--prim NAME] [--face N] [--at U,V]` | Click that object once, in the middle of its face 0, or the prim of it named NAME, on the face and the point given. See [Touching objects](#touching-objects) |
| `scan [objects] [DISTANCE] [FILTER...]` | List the objects around the avatar with their UUID, distance, owner and name. `DISTANCE` is metres, or `shout` (100), `chat` (20) or `whisper` (10). See [Scanning for objects](#scanning-for-objects) |
| `scan avatars [DISTANCE]` | List the other avatars in the region, or those within `DISTANCE`, with their UUID, distance, position and names. See [Scanning for avatars](#scanning-for-avatars) |
| `friends` | List the avatar's friends with their UUID, whether they are online, and their names. See [Friends](#friends) |
| `profile AVATAR` | Print an avatar's profile. See [Profiles](#profiles) |
| `inventory [-a] [-n] [FOLDER]` | List the avatar's inventory: everything, or what is under `FOLDER`. See [Inventory](#inventory) |
| `attach ITEM [BODY PART...]` | Attach an object from the inventory, to the named attachment point or else to the one it was last on. See [Attachments](#attachments) |
| `wear ITEM` | For an object, the same as `attach ITEM`. For clothing or a body part, put it on; only where the grid makes the avatar's appearance. See [Clothing](#clothing) |
| `give AVATAR ITEM` | Give an item of the inventory to another avatar, as a viewer does when an item is dropped on an avatar. Answers once the offer is sent, not once it is accepted. See [Giving items](#giving-items) |
| `detach WHAT...`, `unwear WHAT...` | Take off an item, everything on a body part, or all clothing of one kind (two names for the same command) |
| `anim play ITEM`, `anim stop ITEM` | Start or stop an animation from the inventory. See [Animations and sounds](#animations-and-sounds) |
| `sound ITEM` | Play a sound from the inventory once, where the avatar is |
| `ding FILE SINK [SINK...]` | Play a sound file of `sounds_dir` once on the bot's machine (`local`) and in the open pages (`web`). Needs no grid. See [Dings](#dings) |
| `persist [LOCATION] [SIT]` | Hold a place from now on: return to `LOCATION` whenever the avatar is in another region, and sit as `SIT` says. Without arguments: where the avatar is and how it sits now. See [Holding a place](#holding-a-place) |
| `home` | The same as `persist last last`: hold the place last persisted again, or the configured one when nothing was persisted |
| `perms autoaccept KIND WHO...`, `perms revoke KIND WHO...` | Add to, or take away from, the requests of a kind the bot accepts by itself; `WHO` is `all`, or avatars and objects. See [Permission requests](#permission-requests) |
| `perms status` | Print what is accepted by itself for each kind, and the requests that wait |
| `perms waiting` | List the requests that wait, with their numbers, one line of tab-separated fields each |
| `rlv mode on`, `rlv mode off` | Switch [RLV](#rlv) on or off. Off keeps the restrictions and applies none |
| `rlv mode override` | Let the next command through whatever the [restrictions](#restrictions) say; see [Override](#override) |
| `rlv persist follow`, `rlv persist drop` | What a sit, stand or teleport forced through RLV does to the place the bot holds |
| `rlv persist override none`, `sit`, `tp`, `sit tp` | What the bot does by itself whatever the restrictions say; see [What the bot does by itself](#what-the-bot-does-by-itself) |
| `rlv status` | Print the RLV mode, the two `rlv persist` settings, and the restrictions that are kept |
| `rlv reset` | Forget every restriction |
| `rlv cmd COMMAND...` | Carry out RLV commands as if an object had sent them, and print what became of each. Restrictions given this way are held apart from every object's |
| `autoreply message TEXT...`, `autoreply pause DURATION`, `autoreply refresh`, `on`, `off`, `status` | Answer instant messages by itself. See [Autoreplies](#autoreplies) |
| `handler list`, `handler NAME ...` | Say what the bot does by itself when something happens: an event, a filter, a pause and an action. See [Event handlers](#event-handlers) |
| `global`, `global NAME type TYPE`, `global NAME set VALUE...`, `global NAME add VALUE...`, `global NAME remove VALUE...`, `global NAME clear`, `show`, `delete` | Keep global variables, a value or a list or set of values, for every handler to read as `$globals.NAME`; `add` and `remove` count on a number; an action may `set`, `add`, `remove` and `clear` them. See [Variables](#variables) |
| `xmpp enable CHANNEL...`, `xmpp disable CHANNEL...` | Switch channels of the [XMPP gateway](#xmpp-gateway) on or off: `control`, `local`, `dialogs`, `objects`, `groups`. See [Channels](#channels) |
| `xmpp objects MODE` | Where the instant messages of objects go on the gateway: `local`, `channel` or `separate` |
| `xmpp status` | Print whether the gateway is connected, each channel with its state and address, and the address of each group |
| `status` | Print where the avatar is and what it sits on |
| `pay AMOUNT avatar AVATAR... [-d DESCRIPTION...]`, `pay AMOUNT object UUID` | Pay an avatar, with a description if you like, or an object nearby. Only with a `[payments]` table; see [Payments](#payments) |
| `prices UUID` | Print what an object offers to be paid |
| `payees` | List the avatars the whitelist and the unlimited list name |
| `shutdown` | Log out and stop the bot, like Ctrl-C. It used to be `quit`, which is now refused with an error naming `shutdown` |
| `spawn COMMAND...` | Carry out the command without waiting for its end: answered as the command is when that comes at once, otherwise `spawned`. See [Not waiting: spawn](#not-waiting-spawn) |

`AVATAR` is one argument: `"First Last"` (quoted), `first.last`, a single
word (last name `Resident`), or a UUID. A name is looked up on the grid and
must match an avatar's full name exactly, in any letter case; the bot does
not guess from partial matches. A UUID is used as it is.

### The prompt, and scripts from standard input

`rslbot ctl` with no command, in a terminal, asks for commands one at a
time with the prompt `rslbot> `, sends each one and prints its answer, and
asks again:

```
$ rslbot ctl
rslbot> say hello # to everyone
rslbot> sya hi
rslbot: unknown command `sya`: no command and no sub has that name; `call NAME ARG...` calls a sub, and `sub list` lists the subs
rslbot> sya hi
```

The wrong line stays at the prompt, here to be corrected to `say hi`. A
first word that is no command is the name of a [sub](#subs) where the bot
has one: `rslbot ctl` asks the bot once in a run, and sends `wave "Jane
Doe"` as `call wave "Jane Doe"`. A sub sent in the run makes it ask again.

A line is read as a line of the [startup script](#startup-script) is,
comments and [`with` blocks](#with-blocks) among them, and it is checked
before anything is sent: a wrong one prints its error and is offered
again for editing, the cursor at its end. A line is complete in itself, so
one that ends inside double quotes is wrong. A command the bot refuses
prints the bot's error, and the prompt comes again. The arrow keys bring
back the lines entered before in the same run.

* `help` lists the commands, without `rslbot ctl` in front of them.
* `sleep DURATION` waits in `rslbot ctl` itself, and sends nothing; Ctrl-C
  ends it early.
* `exit`, `quit`, `end` while no block is open, and Ctrl-D leave, with
  status 0. None of them reaches the bot, which keeps running: `shutdown`
  stops it. Ctrl-C empties the line.
* `with WORDS...` opens a block and adds a `>` to the prompt: `> `.
  `handler NAME action` asks the bot whether it has the handler, and then
  takes the body a line at a time, as [Writing a body](#writing-a-body)
  says; the line that closes the body sends it. `cancel`, Ctrl-C and
  Ctrl-D in a body give it up, close every block and print `rslbot:
  nothing was set`; Ctrl-D in a `with` block closes the blocks.
* `sub NAME PARAM...`, `if CONDITION` and `for NAME in VALUE` open
  their blocks with no question to the bot, and are taken as a body is:
  each line is checked, an `elif` or an `else` where no `if` block is
  open among them, and the line that closes the outer block sends it, a
  sub as its definition and an `if` or a `for` block as one command.
  `cancel` gives them up as it gives up a body. `local` and `return`
  stand only inside a block, and are offered again at `rslbot> `. The
  web console and the XMPP gateway take the same blocks a line at a
  time.

```
rslbot> sub wave who:Avatar
> im $params.who hello
> end sub
sub wave: defined, 1 command
rslbot> if $globals.mode == quiet
> say ready
> end if
no branch was taken
rslbot> wave "Jane Doe"
sent to Jane Doe <1a1a1a1a-1a1a-1a1a-1a1a-1a1a1a1a1a1a>
```

A call and an `if` block are answered when they have ended (see [Calls
and if blocks of your own](#calls-and-if-blocks-of-your-own)), and
`rslbot ctl` waits for them as long as that takes, where it gives up on
any other command after 90 seconds: `rslbot ctl call slow` for a sub that
sleeps two minutes exits with status 0 when it has ended.

`rslbot ctl sub NAME PARAM...`, with no body, asks for the body in a
terminal with `write the sub body`, and reads it line by line from a pipe,
as `rslbot ctl handler NAME action` does (see [Writing a
body](#writing-a-body)); `rslbot ctl sub NAME PARAM... - < FILE` sends the
whole file as the body.

```
rslbot> with handler greet
> . event im:avatar
handler greet: made, disabled, for im:avatar
> . action
>> im $ev.sender hello
>> end action
handler greet: action: im $ev.sender hello
> . enable
handler greet: enabled
> end
rslbot> quit
```

From anything else than a terminal, `rslbot ctl` reads standard input as
a startup script, with no prompt: each command is sent as soon as it is
complete, and the next line is read once it is answered. Blocks still
open at the end of the input close there. The first line that does not
read, and the first command the bot refuses, print their error with the
line the command starts on and end `rslbot ctl` with status 1; nothing
after it is sent. `exit` and `quit` end the script with status 0, and a
line `end` with no block open is refused, as in the startup script.

```sh
rslbot ctl < setup.rsl
printf 'say one\nsleep 5s\nsay two\n' | rslbot ctl
```

### Not waiting: spawn

`spawn` in front of a command has it carried out as it is without `spawn`:
as yours, through the interface it came through, held to the same
[RLV restrictions](#restrictions), and the command an
[override](#override) lets through. What differs is the answer:

* A command that is answered as soon as it is carried out, because it
  waits for nothing from the grid, gets that answer, success or error:
  `spawn say hello` answers as `say hello` does, and `spawn sit ground`
  between logins with the error `sit ground` gets.
* Any other is answered `spawned` at once, and goes on by itself. Nobody
  is answered when it ends. One that is refused later, a teleport to a
  region that is not there, is in the operator log with the line it gets
  without `spawn`:

```sh
rslbot ctl spawn tp 128 128 25 Nowhere     # spawned
```

```
control: tp refused: the region "Nowhere" was not found
```

What `spawn` answers depends on what the bot knows. Once the bot has
looked up "Jane Doe", `spawn im "Jane Doe" again` is answered as `im`
is, `sent to Jane Doe <1a1a1a1a-1a1a-1a1a-1a1a-1a1a1a1a1a1a>`;
`spawn im "John Roe" hi` for a name it has not learned is answered
`spawned`, and the message goes out once the grid has answered the
lookup.

A spawned command does not count among the commands of the web interface
or of the XMPP gateway that wait for their answers. Do not spawn a command
that the next one needs to have ended: `spawn tp` followed by `sit` sends
the sit while the teleport is under way. While the avatar travels it does
not talk: `say` and `im` after a `spawn tp` are refused with `the avatar
is not connected to a region` until it has arrived. `spawn` takes no `spawn` behind
it, nor `sleep`, which is the startup script's and an action's.

### Talking

`say` reads its message the way a viewer's chat bar does:

| Message starts with | Meaning |
|---|---|
| `/` and a number | Said on that channel: `/1 test message`, `/42open` |
| `//` | Said on the channel the previous `say` used |
| `/shout ` or `/whisper ` | Shouted or whispered on channel 0 |
| anything else | Said on channel 0 as it is, `/me waves` included |

The words of a message are joined with single spaces; quote the message to
keep other spacing. A message can be 1023 bytes long. Everything after
`ctl` belongs to the command, so a message may start with `-`. Mind the
shell: quote what it would expand, and in Git Bash on Windows write `//1`
for a leading `/1`, which it would otherwise turn into a path.

`im` takes `--type TYPE` in front of the avatar, which says how the
message goes out:

| `--type` | The message goes out as |
|---|---|
| `regular` | A plain instant message |
| `autoresponse` | An automatic response, the way a viewer's Do Not Disturb autoresponse goes out: viewers show it as automatic, and neither viewers nor this bot answer one |
| `default` | What an `im` without `--type` is: plain, and automatic when it is a command of an [event handler](#event-handlers)'s action |

```sh
rslbot ctl im --type autoresponse "Jane Doe" back in an hour
```

`--type` anywhere else is part of the message, and another type is
refused. An automatic response is recorded as kind `im_auto`, a plain
message as `im_out`.

### Moving, and staying put

A bot that holds a place, because the config has `persist` or a `persist`
or `home` command was given, returns to the region and the seat it holds
whenever it finds the avatar elsewhere. `stand`, `unsit`, `sit`, `tp`,
`tplm`, `requesttp` and `accept tp` switch that off, and so does a teleport
offer the bot accepts by itself. From then on the bot is in
manual mode, as it is without a `persist` in the startup script once the
avatar has got to the configured place: it stays logged in, and logs in again after a
kick or an outage (at the avatar's last location), but it no longer
teleports or sits by itself. `persist` and `home` switch holding on, and
the bot acts at once. `home` is not the avatar's home location: it is the place the bot
held last. Manual mode ends with the bot process too; a restarted bot
starts from its config and startup script. `sendtp`, `touch`, `scan`, `friends`, `profile`, the talking commands and
the inventory commands (`inventory`, `attach`, `wear`, `detach`, `anim`,
`sound`) leave the mode alone.

`tplm` teleports to a landmark of the avatar's inventory:

```sh
rslbot ctl tplm "Landmarks/Club entrance"   # by its path
rslbot ctl tplm <uuid>                      # by the UUID `inventory` prints for it
```

The simulator reads the landmark and takes the avatar where it points, in
the region the avatar is in or in another; the bot does not learn the
place beforehand, so `tplm` does not count for the `last_cmd` of
[`persist`](#holding-a-place) as `tp` does. A link to a landmark stands for
the landmark. An item that is not a landmark is refused with its type, and
a teleport the grid refuses, to a region that is gone for instance, fails
with the grid's reason and leaves the avatar where it was.

A sit, stand or teleport that a scripted object forces through [RLV](#rlv)
counts as the command it is carried out as: it switches holding off too.
With `rlv persist follow` the bot holds the result instead; see
[Forced movement and the place the bot holds](#forced-movement-and-the-place-the-bot-holds).

With RLV on, the bot's own steps towards the place it holds are held to
the RLV restrictions as your commands are: it waits where a restriction
forbids the teleport or the sit, unless `rlv persist override` says
otherwise. See [What the bot does by itself](#what-the-bot-does-by-itself).

### Holding a place

`persist [LOCATION] [SIT]` tells the bot what to hold from now on, and
switches holding on. A typical use is to put the avatar somewhere by hand
and then make it stay:

```sh
target/release/rslbot ctl tp 128 128 25 Blue Lagoon
target/release/rslbot ctl sit 11111111-2222-3333-4444-555555555555
target/release/rslbot ctl persist
```

`LOCATION` is `REGION/X/Y/Z` as one argument; quote it when the region's
name has spaces: `"Blue Lagoon/128/128/25"`. `SIT` is one of:

| `SIT` | The bot |
|---|---|
| an object's UUID | keeps the avatar seated on that object, sitting again when it is unseated |
| `ground` | sits the avatar on the ground, once each time it arrives or gets up from an object |
| `stand` | stands the avatar up if it sits, and then leaves sitting and standing alone |
| `unchanged` | leaves sitting and standing alone |

Both arguments can also be one of these words; an argument left out is
`cur`, so plain `persist` is `persist cur cur`:

| Word | As `LOCATION` | As `SIT` |
|---|---|---|
| `cur` | Where the avatar is now | The prim it sits on now, `ground` if the bot last sat it on the ground, else `stand` |
| `cfg` | `region` and `position` from the config; without them, where the first login of this run arrived | `sit` from the config, or `stand` |
| `last` | The location last persisted, or as `cfg` | The seat last persisted, or as `cfg` |
| `last_cmd` | Where the last `tp` command went, or as `last` | What the last `sit` command named, or as `last` |

The command answers at once with what it now holds, for example
`Blue Lagoon/128.5/131/25.2 11111111-2222-3333-4444-555555555555`; the
teleport or sit that follows happens afterwards and is in the log.

What holding means:

* When the avatar is in another region than `LOCATION`, now or later, the
  bot teleports it to `LOCATION`. After a kick or an outage it logs in
  there.
* Inside that region the bot does not move the avatar, wherever it is:
  `persist Target/10/10/25 stand` given in `Target` changes nothing until
  the avatar leaves the region. Use `tp` to go to the spot first. The one
  exception is a held object the bot cannot sit on: after three failed sits
  it teleports to `LOCATION` and tries from there.
* `cur` needs the avatar in a region; between logins and during a teleport
  `persist` and `persist cur ...` fail. The other words and full values
  work at any time, so `home` and `persist cfg cfg` do too.
* `persist` refuses a seat it knows to be in another region than the
  location, such as `persist "Home/128/128/25" cur` while sitting in
  `Target`. It knows that of objects the avatar sat on in this run and of
  objects it has learned in the current region.
* `last_cmd` goes by the commands as given, whether or not the teleport or
  sit succeeded. `stand`, `requesttp` and `accept tp` do not count, and
  neither does anything carried out for [RLV](#rlv).
* With `rlv persist follow`, a sit, stand or teleport forced through RLV
  is a persist of its own: it replaces what the bot holds, and `home`
  returns to it.
* Nothing is saved. A restarted bot starts from its config and the
  `persist` command in its startup script.

In `tp`, a third argument that is a number is `Z`, and anything else starts
the region's name, which may be several words. A region whose name starts
with a number therefore needs `Z` given: `tp 128 128 25 7 Seas`. Without
`Z` the bot uses the avatar's current height.

The bot follows where the avatar is from what the simulator reports about
it: on arrival, after a teleport, and whenever it moves or is moved. While
the avatar sits on an object the simulator gives its place relative to the
seat, so the bot asks about the seat once and works the position out from
where the seat is and how it is turned. Until the simulator has answered,
the position is the last one from before the sit. That position is what
`status` prints, what `tp` without `Z` takes the height from, and what
`persist` means by the current location.

`status` prints, for example:

```
connected: yes
avatar: Sit Bot
region: Target
position: 130, 128, 25.9
seat: target
seat name: Park Bench
persist: Target/130/128/25.9 11111111-2222-3333-4444-555555555555
mode: holding
balance: L$1200
limit: L$750 (renews to L$1000 on 2026-12-08T12:00:00Z)
```

`avatar` is the avatar's name as the config gives it (a single word with
`Resident`).

`seat` is `target` (the object the bot holds as the seat), `object <uuid>`
(another object, named by the prim the simulator sat the avatar on),
`other` (attached to something the simulator did not name), `none` or
`unknown`. A ground sit, by command or held, shows as `none`: the bot
cannot see it. `seat name` is what the object the avatar sits on is called:
the name of its linkset's root prim, also when the avatar sits on a child
prim. The bot asks the simulator for it each time the avatar sits down, so
the line is missing for the moment that takes, and whenever the avatar
does not sit on an object. `persist` is the placement the bot holds, written the way
the `persist` command takes it; in manual mode it is what `home` goes back
to, and its location is `unknown` until the first login of a config
without `position`. `mode` is `holding` or `manual`.
`balance` and `limit` are there only for an interface that may pay (see
[Payments](#payments)): `balance` is the newest balance the grid reported,
`unknown` before it has; `limit` is what is left of the limit, `unlimited`,
and, while part of a renewing limit is used, when it renews. Without a
`[payments]` table, and for `rslbot ctl` when `perms` does not list
`ctl`, neither line is printed. With them, while RLV holds `sendim`, a
third line `pay description: blocked by RLV` follows, which is what the
web page goes by.
While the avatar is not in a region, only `connected: no`, `avatar`,
`persist`, `mode` and the money lines are printed.

### Teleport offers

`requesttp AVATAR` sends the request a viewer sends with "Request
Teleport". If that avatar answers with an offer within `requesttp_timeout`
minutes (10 unless configured), the bot accepts it and goes; one request,
one acceptance. `persist` and `home` cancel the wait.

Any other teleport offer is for the rules of [Permission
requests](#permission-requests) to decide. From an avatar that `tp` is
auto-accepted for, the bot accepts it and goes, and is in manual mode from
then on, as after `accept tp`: it stays where it was brought until
`persist` or `home`. Any other offer is noted on standard error and kept,
the latest one per avatar, until the session ends. `accept tp` accepts the
offer that came last, `accept tp AVATAR` that avatar's; the avatar is
compared with the names the offers came with and is not looked up on the
grid. Whether an old offer still works is up to the grid, and its refusal
is what the command prints. `accepttp` is the older name of `accept tp`.

When an avatar asks to be teleported to the bot, that is a request of the
kind `tprequest` (see [Permission requests](#permission-requests)): it is
noted on standard error and waits, the latest one per avatar, unless
`tprequest` is auto-accepted for that avatar. `accept tprequest AVATAR`
answers it with a teleport offer, as `sendtp AVATAR` without a message
does; `sendtp AVATAR` with a message of your own answers it as well; and
`decline tprequest AVATAR` drops it without a word, as a viewer does. The
bot's avatar stays where it is either way.

### Touching objects

The simulator takes a touch by its own short-lived number for the object,
not by UUID, so the bot can only touch objects it has been told about.
Much of that it picks up from what the simulator sends anyway. For the
rest it has to ask (a scan), and that costs traffic, so it asks only when
there is a reason:

- Without `scan_distance`, nothing extra is sent until `touch` names an
  object the bot does not know, a [`scan`](#scanning-for-objects) command
  is given, or an RLV restriction such as `sittp` or `fartouch` has to be
  applied to an object the bot does not know (see
  [Restrictions](#restrictions)). The first of these starts a scan of the
  objects within 32 m; a `touch` waits up to 10 seconds for its object to
  turn up, and later ones answer at once. A new region starts over.
- With `scan_distance = N`, the bot scans from the moment it enters a
  region and asks the simulator to describe objects within N metres, so
  `touch` answers at once and reaches further, at the price of that
  traffic all the time.

`touch` also takes the UUID of an inventory item, as
[`inventory`](#inventory) prints it, when that item is attached to the
avatar: it then clicks the attachment, with no scan and no wait, and under
the RLV restrictions that hold a touch of that attachment.

```sh
rslbot ctl inventory -a             # what is attached, with the items' UUIDs
rslbot ctl touch <item uuid>        # click that attachment
```

An object item that is not attached yet is waited for: `touch` asks the
inventory whether the UUID is one of its objects and, where it is, waits
up to 10 seconds for the simulator to show it on the avatar. A startup
script without `sit` starts as soon as the avatar is in the region, often
before its HUDs are shown, and its `touch` of a HUD lands all the same. An
item that is not worn is refused once the 10 seconds are up; any other
UUID the bot does not know is refused as before, as soon as the inventory
has said it is no object of it. An attachment the simulator dropped comes
back later than that, 20 seconds after the login (see
[Attachments](#attachments)). Rather than a `sleep` before the touch, a
handler for `attachments_restored` made in the startup script's head
touches it once the outfit is complete:

```
handler hud event attachments_restored
handler hud action touch <item uuid> --prim Play
handler hud enable
```

A click says where it lands, as a viewer's does: which face of the prim,
and the point on that face. Scripts can ask for both
(`llDetectedTouchFace`, `llDetectedTouchST`), and one that picks what to
do from them, such as a board of buttons drawn on one texture or a
teleporter's directory, ignores a click that says neither. A plain
`touch` clicks the middle of face 0. `--face N` names another face, 0 to
8, and `--at U,V` another point: two numbers from 0 to 1, across the face
from the left and up it from the bottom.

```sh
rslbot ctl touch <uuid> --face 2 --at 0.5,0.9   # face 2, in the middle, near the top
```

Many objects are a linkset of several prims, and a script often listens
in one of them: a button of a HUD, the buy button of a vendor. `--prim
NAME` clicks the prim of the object's linkset that has that name, the root
prim among them, however the object is given: by its UUID, by that of any
of its prims, or by the inventory item of an attachment. A HUD's prims get
new UUIDs with every login, while its item keeps its UUID, so this is how
a startup script presses a button of a HUD:

```sh
rslbot ctl scan --of <item uuid>                    # the HUD's prims, with their names
rslbot ctl touch <item uuid> --prim Play --face 3   # face 3 of the prim named Play
```

The name is matched as a whole, whatever the case of its letters and the
blanks around it. A name that no prim of the object has is refused, and so
is one that two or more prims share: the bot never picks one of several,
so a button among prims that are all named `Object` cannot be pressed by
its name. Where the bot does not have the names of the prims yet, it
starts the object scan, asks the simulator for them, and waits for them up
to 10 seconds; once it has them, a `touch` with `--prim` sends nothing
else.

Which face is which, and where on it a row or a button is, the bot cannot
tell you: it does not see textures. Try the faces in turn, or read them
off in a viewer's edit window with "Select Face". (Until 2026-12-01 a
touch said neither, which such scripts took for no click at all.)

A handler touches an object by its name with
`${nearby.objects.by_name(...)}`, and one whose UUID a variable keeps
through the cast, `touch $params.box.into<Object>()`, which waits for
the object where the bot has not been told of it yet (see [The objects nearby, looked
up](#the-objects-nearby-looked-up)).

An object the bot has not learned of is an error naming the distance. On
OpenSimulator the distance makes little difference: it describes objects
regardless. `scan` with a larger distance widens the scan until the avatar
leaves the region, and `touch` then reaches that far too.

Two requests are made regardless of all this: each time the avatar becomes
seated on an object, the bot asks the simulator about that one object, to
know where the avatar is, and for its name, which `status` prints.

### Scanning for objects

```sh
rslbot ctl scan                     # everything within 32 m, or `scan_distance`
rslbot ctl scan 20 -n bench         # within 20 m, with "bench" in the name
rslbot ctl scan -t                  # what handles touches
rslbot ctl scan --pay               # what takes money
rslbot ctl scan 96 -o "Jane Doe"    # Jane Doe's objects within 96 m
rslbot ctl scan -a -c -o <uuid>     # an avatar's or a group's, worn ones and child prims too
rslbot ctl scan --position 20       # within 20 m, each with where it is
rslbot ctl scan --of <uuid>         # the child prims of one object, or what one avatar wears
```

`scan [objects] [DISTANCE] [FILTER...]` lists the objects around the avatar
the way a viewer's area search does, nearest first, one line each. The word
`objects` changes nothing: `scan objects 20 -n bench` is `scan 20 -n bench`
(and `scan avatars` is [another command](#scanning-for-avatars)).

```
0c1b2f6e-...   3.2   scripted,touch   7d9a41c0-...   Jane Doe   Park Bench   Sit here
```

The seven fields are separated by tabs, and there is no header line:

| Field | |
|---|---|
| 1 | The prim's UUID, which is what `touch`, `sit` and `persist` take |
| 2 | Its distance from the avatar in metres |
| 3 | Its flags, separated by commas: `scripted`, `touch` (it handles touches), `pay` (it takes money), `physical`, `temporary`, `phantom`, `attachment` (an avatar wears it), `child` (not the root prim of its linkset); `-` when it has none |
| 4 | Its owner's UUID; the group's when a group owns it |
| 5 | Its owner's name, or `(group)` |
| 6 | Its name |
| 7 | Its description, which is often empty |

A tab, line feed, carriage return or backslash in a name or description is
written as `\t`, `\n`, `\r` and `\\`. Where the bot does not know a field
from the fourth on, it prints `?`.

| Filter | Lists only |
|---|---|
| `-n TEXT`, `--name TEXT` | prims with `TEXT` in their name, in any letter case |
| `-d TEXT`, `--desc TEXT` | prims with `TEXT` in their description |
| `-o WHO`, `--owner WHO` | prims of that avatar (`"First Last"`, `first.last`, one word, or a UUID) or of the group with that UUID |
| `-s`, `--scripted` | scripted prims |
| `-t`, `--touch` | prims that handle touches |
| `--pay` | prims that take money: what `pay ... object` and `prices` take |
| `-p`, `--physical` | physical prims |
| `--temporary` | temporary prims |
| `--phantom` | phantom prims |

Two switches list more: `-a` (`--attachments`) adds what avatars wear, the
bot's own avatar included, and `-c` (`--children`) the child prims of
linksets, each with its own name. Without them a linkset is one line, for
its root prim, and nothing worn is listed. Avatars, trees and grass are
never listed. Filters and switches combine in any order, and a prim has to
meet all the filters.

`--of UUID` lists the prims directly under one thing, and nothing else:

```sh
rslbot ctl scan --of <object>       # the child prims of that linkset
rslbot ctl scan -t --of <object>    # those of them that handle touches
rslbot ctl scan --of <avatar>       # what that avatar wears: the root prim of each attachment
rslbot ctl scan --of <attachment>   # the child prims of one of those
rslbot ctl scan --of <item>         # the child prims of an attachment of the bot's avatar,
                                    # by the UUID `inventory -a` prints for it
```

The thing itself is not listed, and `-a` and `-c` change nothing of such a
listing. The distance and every other filter apply as always, so what an
avatar wears is listed only as far as the bot looks for objects. An object
of one prim, a child prim, and a UUID of nothing the simulator has
described give an empty listing. The UUID of an inventory item stands for
its attachment as it does for [`touch`](#touching-objects): when no object
in the region has that UUID and the item is attached to the bot's avatar.
What is not a UUID, and a second `--of`, are refused.

`--position` adds a field to every line, between the distance and the
flags: where the object is in the region, as `X,Y,Z` in whole metres, which
is what `tp` takes to go there. It is the position the distance is
measured to, so a child prim has its root's. The lines then have eight
fields; without the switch they are the seven above.

```
0c1b2f6e-...   3.2   103,100,25   scripted,touch   7d9a41c0-...   Jane Doe   Park Bench   Sit here
```

The distance is measured from the avatar to the object's root prim; a
child prim counts as being where its root is, and what an avatar wears as
being where that avatar is. Without `DISTANCE` the listing reaches as far
as the bot looks for objects: `scan_distance`, or 32 m. `DISTANCE` is a
number of metres from 1 to 1024, or one of the words `shout`, `chat` and
`whisper`, in lower case, for 100, 20 and 10 metres. A larger `DISTANCE`
makes the bot look that far from then on, until the avatar leaves the
region; a smaller one only shortens the listing.

On OpenSimulator a distance that reaches towards a neighbouring region (64
m or more from the middle of a region) makes the simulator count that
region as in view, and it then keeps the avatar's presence in a region it
leaves for the one next door, together with the connection the bot had
there. The bot keeps that connection up, as a viewer does: it answers the
region's pings and acknowledges what it sends, without reading it, until
the region closes the connection, and a teleport back into the region goes
over it. That is so for `scan_distance` as well; see "Teleports next door"
in `docs/test-rig.md`. The bot still opens no connection to a region the
avatar has not been in.

A scan asks the simulator what each object in reach is called and whose it
is, which it does the way the viewer does: by selecting the object and
ending the selection at once. A physical object the avatar owns stops for
that moment. The owners' names come from the grid's name service. Both are
asked for once: a second `scan` of the same objects answers at once, and a
renamed object keeps its old name in the listing until the avatar has left
the region and come back.

The answer comes when the simulator has described nothing new for 3
seconds and everything in reach is named: after about 3 seconds for the
first scan in a region or after a larger `DISTANCE`, at once later on. It
comes after 30 seconds at the latest, with `?` for what is still missing; a
second `scan` then goes on where the first stopped. A scan that waits when
the avatar leaves the region fails.

`-s` and `-t` go by what the simulator says of the listed prim itself. Where
it marks only the child prim that holds the script, the root prim's line
lacks the flag: add `-c` when an object you expect is missing.

`scan` moves nothing. While [RLV](#rlv) is on, it is held to what limits
a viewer's area search and sight, and to nothing else:

* Under `shownames`, `shownames_sec` or `shownametags` the owner's UUID and
  name are `?` for an object of an avatar those restrictions hide; an
  exception (`shownames:UUID`, `shownametags:UUID`) shows that avatar, and
  the bot's own avatar and groups are always shown. `-o` is refused while
  any of the three is held, whoever it names. `--of` is refused when it
  names an avatar those restrictions hide, so that what an avatar wears
  does not tell where it is; for an object, for the bot's own avatar and
  for an avatar an exception names it lists as always.
* `camdrawmax:DISTANCE` is a fog the avatar cannot see through: nothing
  farther away is listed, the bot does not look farther for objects on
  account of a larger `DISTANCE`, and the operator log says the scan was cut
  to that distance by `camdrawmax`. The smallest held counts, and none while
  a `camdrawalphamax` below 0.99 is held (the largest such counts), which
  makes the fog thin enough to see through.

Under an [override](#override) a `scan` is listed as with no restriction
kept, and uses the override up like any other command.

### Scanning for avatars

```sh
rslbot ctl scan avatars             # everyone in the region
rslbot ctl scan avatars chat        # who hears local chat: within 20 m
rslbot ctl scan avatars 50          # within 50 m
```

`scan avatars [DISTANCE]` lists the other avatars in the avatar's region,
nearest first, one line each:

```
7d9a41c0-...   3.2   103,100,25   Jane Doe   JD
```

The five fields are separated by tabs, and there is no header line: the
avatar's UUID, its distance from the bot's avatar in metres, its position
in the region as `X,Y,Z` in whole metres, its name (`First Last`) and its
display name. A tab, line feed, carriage return or backslash in a name is
written as `\t`, `\n`, `\r` and `\\`. Without `DISTANCE` everyone in the
region is listed, however far; with it (metres, or `shout`, `chat` or
`whisper` as for `scan`) only those known to be within it. Avatars in
neighbouring regions are not listed.

The bot asks the simulator nothing for this: it uses what the simulator
tells every viewer unasked, so `scan avatars` does not start the object
scan or widen it, and the only traffic is the name lookups. An avatar the
simulator has described to the bot is where the simulator says, and a
seated one where its seat is; Second Life describes what is within the
distance the bot looks for objects (`scan_distance`, or 32 m), and
OpenSimulator every avatar in the region. Every other avatar is where the
simulator's list of the region's avatars puts it, as a viewer's minimap
does: in whole metres, and in steps of 4 m in height. That list cannot hold
a height above about 1020 m: such an avatar is listed with `?` as its
distance and its height, and is left out when a `DISTANCE` is given. So is
one at a height of 0 to 4 m that is not described, which is rare. A name
the name service does not give is `?`.

On OpenSimulator the list holds at most 60 avatars, and regions larger
than 256 m (var regions) do not fit its coordinates; as OpenSimulator
describes every avatar in the region, neither limit shows in the listing.

The answer comes once the simulator has sent its list since the avatar
entered the region, which it does every few seconds, and the names are
there: at once for a second `scan avatars`. It comes after 10 seconds at
the latest, with what is known by then. A `scan avatars` that waits when
the avatar leaves the region fails.

`scan avatars` moves nothing. While [RLV](#rlv) is on, it is held to what
limits a viewer's radar and minimap:

* Under `shownames`, `shownames_sec` or `shownametags` an avatar those
  restrictions hide has a line with its distance and position, and `?` as
  its UUID, name and display name; the bot does not ask the name service
  about it. An exception (`shownames:UUID`, `shownametags:UUID`) shows that
  avatar.
* `shownearby` refuses `scan avatars`.
* `showminimap` makes every position `?`; distances, the order and
  `DISTANCE` are as without it.
* `shownearby`, and `shownames`, `shownames_sec` or `shownametags` while
  they hide an avatar in the region, make the handlers'
  [`$nearby.avatars`](#lists-the-bot-keeps) unknown.

`camdrawmax` does not cut `scan avatars`. Under an [override](#override) it
lists as with no restriction kept, and uses the override up.

### Friends

```sh
rslbot ctl friends
```

`friends` lists the avatar's friends, one line each, online ones first,
then by name:

```
11111111-2222-3333-4444-555555555555	online	Jane Doe	JD
22222222-3333-4444-5555-666666666666	online	John Roe	John Roe
33333333-4444-5555-6666-777777777777	offline	Ann Poe	Annie
44444444-5555-6666-7777-888888888888	?	Zed Low	Zed
```

The four fields are separated by tabs: the friend's UUID, its status, its
name and its display name, `?` for a name the name service does not give.
The status is `online` or `offline`, or `?` for a friend that does not let
the avatar see whether it is online (it has not given the right to see
it).

The list is the one the grid gives at login, kept up to date while the bot
runs: from the simulator's notices that friends come online and go
offline, from a friend ending the friendship, from an avatar accepting a
friendship the avatar offered, and from the bot accepting one. Right
after a login a friend that is online may show as
`offline` for a moment, until the simulator's notice has come. The names
are looked up at the first `friends`, which with many friends can take
until its 10-second limit; what is missing then is `?`, and the next
`friends` has it. `friends` is not held to RLV restrictions and does not
use up an [override](#override).

```sh
rslbot ctl addfriend "Ann Poe"                      # offers friendship
rslbot ctl addfriend "Ann Poe" we met at the club   # with a message of your own
rslbot ctl accept friend "Ann Poe"                  # accepts her offer
rslbot ctl decline friend "Ann Poe"                 # declines it
```

`addfriend AVATAR [MESSAGE...]` offers an avatar friendship, with `Will you
be my friend?` when no message is given. It is answered when the offer has
gone out; the avatar is a friend once it accepts, which the log notes, and
a decline is not told to anybody. It is refused for an avatar that is a
friend already and for the bot's own.

A friendship offered to the avatar is a request of the kind `friend` (see
[Permission requests](#permission-requests)): it waits, the latest of each
avatar, until `accept friend` or `decline friend`, unless a `perms
autoaccept friend` rule accepts it. Accepting makes the avatar a friend at
once. Both the offer and the acceptance name the Calling Cards folder, as
a viewer's do, so the bot reads the top level of the inventory first: on a
simulator without an inventory service neither is sent, and an offer made
to the avatar keeps waiting. The bot does not end a friendship or change
what friends may do. No RLV restriction applies to any of this.

An offer made while the bot was offline is another matter. OpenSimulator
sends it again when the avatar logs in, and it then waits like any other.
Second Life keeps it with the instant messages it stored, and the bot
asks for those only with [`fetch_offline_im = true`](#chat-and-im-logs):
without it such an offer is not seen at all, and the other avatar has to
offer again while the bot is online. With it the offer arrives with the
stored messages right after the login and is answered like any other.

### Profiles

```sh
rslbot ctl profile "Jane Doe"
rslbot ctl profile 11111111-2222-3333-4444-555555555555
```

`profile AVATAR` prints the profile of an avatar given as for `im`:

```
id: 11111111-2222-3333-4444-555555555555
name: Jane Doe
display name: JD
online: yes
friend: yes
born: 2010-03-14
partner: 22222222-3333-4444-5555-666666666666
about: Builder.
first life: Not telling.
```

`id`, `online` and `friend` are always there. `name` and `display name`
are left out when the name service does not give them, `born` when the
grid does not tell it, `partner` when there is none, `about` and `first
life` when they are empty. A line feed in a text is written as `\n`, as
in the listings. `born` is `YYYY-MM-DD`, or as the grid wrote it when it
is not a day.

`online` is `yes` when the grid says the avatar is online, and otherwise
`no` for a [friend](#friends) that lets the avatar see whether it is
online, and `unknown` for everyone else: the grid answers for an avatar
that hides its status as it does for one that is offline.

The grid is asked anew for every `profile`: through its profile service
where the simulator offers one (Second Life), and otherwise on the
simulator connection (OpenSimulator). The answer comes within 10 seconds
of the avatar being found, or the command fails naming the avatar. An
avatar the grid does not know fails at once where there is a profile
service, and after the 10 seconds otherwise. `profile` is not held to RLV
restrictions, `shownames` included, and does not use up an
[override](#override).

### Groups

```sh
rslbot ctl group list
rslbot ctl group activate Builders           # or: group activate none
rslbot ctl group invite Builders "Jane Doe"
rslbot ctl group chat "Night Owls" see you at eight
rslbot ctl group info 01234567-9abc-defe-dcba-987654321000
rslbot ctl group join 01234567-9abc-defe-dcba-987654321000 --pay 250
rslbot ctl group leave Dancers
rslbot ctl group invitations
```

The bot asks the grid for the avatar's groups after each login and
follows every change the grid reports: a group joined, one the avatar was
ejected from, the active group. `group list` prints one line per group,
by name: the UUID, the flags `active` (the group whose tag the avatar
wears), `invite` (the avatar may invite into it) and `notices` (it gets
the group's notices), or `-`, and the name, separated by tabs. A command
that comes right after a login, before the grid has told the groups,
waits for them for up to 10 seconds.

`GROUP` is one argument: the group's UUID, or the name of one of the
avatar's groups in any letter case, as a whole. A command does not search
the grid for a group the avatar is not in; a handler does, with
`${grid.groups.by_name(NAME)}` (see [The groups of the
grid](#the-groups-of-the-grid)). When two of the avatar's
groups have that name the command does nothing and lists both with their
UUIDs:

```
$ rslbot ctl group chat Friends hello
error: the avatar is in 2 groups named "Friends"; give the UUID of one: 11111111-... "Friends", 22222222-... "Friends"
```

`group activate` makes a group the active one, and is answered when the
grid says so (within 10 seconds) with the title the avatar wears there;
the words of a name may be separate arguments. `group invite` invites an
avatar, as `im` names one, into the group's role Everyone; the avatar
needs the right to invite. Neither grid tells the inviter whether the
invitation arrived, and the answer says so. `group chat` says a line in a
group's chat; the first line after a login enters the group's session
first, as a viewer does when its chat window opens, and fails with the
grid's reason when the grid refuses that. `group info` prints a group's
profile as `name: value` lines (`name`, `group`, `founder`, `fee`,
`enrollment`, `members`, `roles`, `listed`, `mature`, `member`, `title`,
`charter`), of any group by its UUID.

`group join` joins a group by its UUID, when its enrollment is open. A
group that costs L$ to join is joined only with `--pay` and a sum not
below its fee; the fee, not the sum, is paid, and only as
[Payments](#payments) allows: from an interface `payments.perms` lists,
within the limit and the lists. Without `--pay`, or with too little,
nothing is sent and the error names the fee:

```
$ rslbot ctl group join 01234567-9abc-defe-dcba-987654321000
error: joining "Builders" <01234567-...> costs L$250; give `--pay 250` to pay it
```

The join is answered when the grid lists the group, within 15 seconds.

`group leave` leaves a group, as a viewer's Leave does, and is answered
when the grid says the avatar has left it (within 15 seconds); the words
of a name may be separate arguments. Leaving the active group leaves
none active. When a leave and a join of one group follow each other
closely, the grid's lists can arrive out of order: for 5 seconds after a
join or a leave is confirmed the bot keeps to it, and then asks the grid
for the groups again. Second Life tells an avatar it ejected only by an
instant message, so the bot may still hold it in the group: when the grid
refuses a leave or a join, the bot asks for the groups and answers by
them (a leave from a group no longer listed succeeds, saying the avatar
was not in it any more), and `group join` of a group the bot holds the
avatar in asks the grid before it refuses. The bot does not check, as a viewer does, whether the
avatar is the group's only owner: the grid refuses that, and the
command fails with that refusal. Nothing is paid or refunded, and joining
again may take an invitation or the fee once more. `setgroup` does not
hold it back, as it does not in viewers.

`group invitations` lists the [invitations that wait](#invitations-to-groups).
`group list`, `group info` and `group invitations` only read: no RLV
restriction applies to them, and they never use up an
[override](#override). No group command moves the avatar.

Not there: creating a group, ejecting members, roles and
titles, sending notices, taking a notice's attachment, conferences,
searching groups by name, and `@setgroup:NAME=force` and `@getgroup`.

### Inventory

```sh
target/release/rslbot ctl inventory                    # all of My Inventory
target/release/rslbot ctl inventory "Bot gear"         # everything under that folder
target/release/rslbot ctl inventory -n Clothing        # its direct children only
target/release/rslbot ctl inventory -a                 # what is attached now
```

`inventory [-a] [-n] [FOLDER]` prints one line for each entry under
`FOLDER`, or under My Inventory when none is given, with six fields
separated by tabs and no header:

```
b14608d3-f78e-4bf5-adde-d27c3c286c04	object	Left Hand	attached	Bot gear/Radio	-
5d0c1f2e-4b7a-4c39-9e21-0a6f3b8d2c71	object	Skull	-	Bot gear/Hat	nocopy
```

| Field | Is |
|---|---|
| 1 | The entry's UUID |
| 2 | Its type: `folder`, `object`, `clothing`, `bodypart`, `animation`, `sound`, `gesture`, `texture`, `notecard`, `script`, `landmark`, `callingcard`, `link` (a link to another item or folder), or `other` |
| 3 | For an object, the attachment point it is on now, or else the one it was last on, or `-` when the inventory records none (OpenSimulator's does not: there the point shows only while the object is attached). For clothing and body parts, the kind (`shirt`, `skin`, ...). `-` for everything else |
| 4 | `attached` when the item is attached to the avatar now, else `-` |
| 5 | Its path from the top of My Inventory, with a `/` at the end for a folder |
| 6 | What the avatar may not do with the item: those of `nocopy`, `nomod` and `notransfer` that apply, in that order and separated by commas. `-` when it may copy, modify and transfer it, and always for a folder and a link; `?` when the grid described the item without its owner's permissions |

The lines are in the order of their paths. `-n` (or `--no-recurse`) lists
only what is directly in the folder; without it, everything below is listed
too. `-a` (or `--attached`) keeps only the items attached to the avatar now.
The flags can stand before or after the folder. A folder with nothing to
list prints nothing, with exit status 0. The folder itself is not listed,
and neither is the Library: My Inventory is the only tree these commands
see.

`ITEM` and `FOLDER` are always one argument, in one of two forms:

* a UUID, as `inventory` prints it in the first field;
* a path from the top of My Inventory, such as `"Bot gear/Radio"`: names
  separated by `/`. Quote a path with spaces. Names have to match exactly,
  letter case included.

In a path, `\/` is a `/` inside a name and `\\` is a backslash; `inventory`
prints paths that way, along with `\t`, `\n` and `\r` for a tab and line
breaks in a name, and reads them back the same. A `/` at the start or end
of a path is ignored, which is how to name something that would otherwise
be read differently: `/-n` is a folder called `-n`, and `detach /Chest`
means an item called `Chest`, not the body part. When two entries in one
folder have the same name, a path through them is refused and the error
lists their UUIDs, which always work. A link stands for the item it points
to: `attach "Outfits/Work/Radio"` attaches the item the link leads to. The
last name of a path means an item for every command but `inventory`, where
it means a folder, so an item and a folder with one name do not get in each
other's way.

Nothing is kept: every command asks the grid for the folders it needs, one
folder for each name of a path, and a bot that is never given one of these
commands asks the grid nothing about the inventory, except once after each
login for the Current Outfit folder where `restore_attachments` applies
(see [Attachments](#attachments)). A change made with a
viewer is seen by the next command. A folder given by UUID is looked for
from the top of My Inventory, to print the paths, so on a large inventory a
path is the quicker way to name one.

The grid has 50 seconds to answer everything one command needs. A whole
inventory of many thousands of items may not be listed in that time, and
the error then says to name a folder; `inventory -a` looks through the same
folders and has the same limit. The simulator's inventory service is
needed: on a grid without it the commands say so.

#### Giving items

```sh
target/release/rslbot ctl give "Jane Doe" "Bot gear/Rules"
target/release/rslbot ctl give jane.doe 5d0c1f2e-4b7a-4c39-9e21-0a6f3b8d2c71
target/release/rslbot ctl give 01010101-0101-0101-0101-010101010101 "Outfits/Work/Radio"
```

`give AVATAR ITEM` offers the avatar one item of the inventory, as a
viewer does when an item is dropped on an avatar. `AVATAR` is one
argument, a name or a UUID as `im` takes one; `ITEM` is one argument, a
path or a UUID as the other commands take an item. A link stands for the
item it points to. Only items are given: a path that ends at a folder is
not found, and a folder cannot be given by its UUID either.

The command is refused, and nothing is offered, when:

* it has other than two arguments (the error gives the form);
* the grid knows no such avatar, or the inventory no such item; an
  unknown name asks the inventory nothing;
* the avatar is the bot's own;
* the avatar may not transfer the item (the sixth field of `inventory`
  says `notransfer`);
* the item is an object attached to the avatar now: detach it first;
* `share` is in force against that avatar (see [RLV](#rlv)).

An item the avatar may not copy (`nocopy`) is given like any other,
without a question: the grid moves it, the avatar's inventory no longer
has it, and the answer says so, as in
`gave "Hat" <...> to Jane Doe <...>; "Hat" cannot be copied and has left
the avatar's inventory`. Where the grid described the item without its
owner's permissions (`?`), the bot refuses nothing for them and leaves it
to the grid.

Success means that the offer was sent to the simulator: not that the grid
carried the transfer out, nor that the avatar kept the item. An avatar who
is offline gets the offer when they next log in. The grid confirms nothing
to the giver; when it refuses a give, it says so in an alert, which the
operator log has as `simulator alert: ...` (OpenSimulator says `Can't find
item to give. Nothing given.`). When the recipient accepts or declines,
the operator log has a line such as `Jane Doe <...> declined an inventory
offer of the avatar's`; nothing ties that line to a give, and the bot does
nothing else on it. Every give, and every refused one with its reason,
has a `control:` line in the operator log.

Two things a viewer checks are left to the grid: the bot knows which
objects are attached and not which clothing and body parts are worn, so
it does not refuse to give worn clothing; and Second Life throttles a
burst of inventory offers, which then end in alerts. `give` needs the
avatar in a region and changes nothing of where it is or what it wears.

### Attachments

```sh
target/release/rslbot ctl attach "Bot gear/Radio" left hand
target/release/rslbot ctl detach "Bot gear/Radio"
target/release/rslbot ctl attach "Bot gear/Radio"      # where it was last
target/release/rslbot ctl detach left hand             # everything on that point
target/release/rslbot ctl wear "Bot gear/Radio"        # an object: the same as attach
```

`attach ITEM [BODY PART...]` attaches an object to the named attachment
point. Without one the simulator puts it where the inventory says it was
attached last, and chooses for itself when the inventory records nothing.
The command answers with the item and the point once the simulator shows
the object on the avatar, or with an error after 30 seconds. (An object
that arrives later still is noted in the log, and in the Current Outfit
folder like any other the bot attached.) Nothing is taken off to make room: several objects can share a point, so repeating an
`attach` with other items piles them up; `inventory -a` shows what is on
and `detach BODY PART` clears a point. An item that is attached already is
refused, with the point it is on. `wear ITEM` on an object does exactly what
`attach ITEM` does.

`detach WHAT...` (or `unwear`, the same command) takes off, in this order
of reading: the item with that UUID; everything attached to that body part;
all clothing of that kind (see [Clothing](#clothing)); the item at that
path. It answers with what was detached once the simulator shows the
objects gone, or with an error after 15 seconds; taking everything off a
point is answered once, naming each item.

`BODY PART` is the name viewers show for an attachment point, in any letter
case, with `HUD ` in front for the points of the heads-up display, or the
point's number from 1 to 127. Its words need no quotes:

| | | | |
|---|---|---|---|
| 1 `Chest` | 2 `Skull` | 3 `Left Shoulder` | 4 `Right Shoulder` |
| 5 `Left Hand` | 6 `Right Hand` | 7 `Left Foot` | 8 `Right Foot` |
| 9 `Spine` | 10 `Pelvis` | 11 `Mouth` | 12 `Chin` |
| 13 `Left Ear` | 14 `Right Ear` | 15 `Left Eyeball` | 16 `Right Eyeball` |
| 17 `Nose` | 18 `R Upper Arm` | 19 `R Forearm` | 20 `L Upper Arm` |
| 21 `L Forearm` | 22 `Right Hip` | 23 `R Upper Leg` | 24 `R Lower Leg` |
| 25 `Left Hip` | 26 `L Upper Leg` | 27 `L Lower Leg` | 28 `Stomach` |
| 29 `Left Pec` | 30 `Right Pec` | 31 `HUD Center 2` | 32 `HUD Top Right` |
| 33 `HUD Top` | 34 `HUD Top Left` | 35 `HUD Center` | 36 `HUD Bottom Left` |
| 37 `HUD Bottom` | 38 `HUD Bottom Right` | 39 `Neck` | 40 `Avatar Center` |
| 41 `Left Ring Finger` | 42 `Right Ring Finger` | 43 `Tail Base` | 44 `Tail Tip` |
| 45 `Left Wing` | 46 `Right Wing` | 47 `Jaw` | 48 `Alt Left Ear` |
| 49 `Alt Right Ear` | 50 `Alt Left Eye` | 51 `Alt Right Eye` | 52 `Tongue` |
| 53 `Groin` | 54 `Left Hind Foot` | 55 `Right Hind Foot` | |

A point without a name is printed as its number.

The bot knows what is attached from what the simulator tells it about the
objects on the avatar, which it does without being asked; nothing is sent
to find out. So the bot also knows of things attached before it started, or
attached and detached by a script, and notes on standard error whatever
comes or goes without a command of its own. After a teleport to another
region or a new login it learns it again from the new simulator, which may
take a moment.

On Second Life an attachment that was there at one login can be missing at
the next: seen each time after another object had been attached to the same
point and detached again (see [Status](#status)). A viewer makes up for
that at every login, and so does the bot. It reads the Current Outfit
folder as soon as the avatar is in a region after a login, and once the
avatar has been in a region for 20 seconds, it asks the simulator to attach
every object the folder lists that is not on the avatar, to the point it
was last on. It takes nothing off,
whether the folder lists it or not, and it does this once: not again after
a teleport, and not a second time for an object the simulator does not
bring within 30 seconds. The log says what it asked for and what came of
it:

```
attachment: restoring "Radio" <UUID>, listed in the Current Outfit folder and not on the avatar
attachment: restored "Radio" <UUID> to Left Hand
```

So the folder is what counts: an object taken off by something that does
not update it, a script for instance, is back after the next login.
`restore_attachments = false` in the config switches all of this off; the
bot then asks the grid nothing about the folder unless a command needs it.
On a grid without the outfit service (see [Clothing](#clothing)) the option
does nothing either way, because the bot does not keep the folder there.
That is the case on the local OpenSimulator, where the loss was not seen
either (`docs/test-rig.md`, item 105), so there it makes no difference
whether the option is on or off.

Until that moment, and until a restored object has arrived, the bot treats
an attachment the simulator does not show as not attached.

The event `attachments_restored` says when the outfit is complete, once
per login, so a script need not guess how long that takes. It fires as
soon as the simulator shows every object the folder lists, which is often
well before the 20 seconds, or else once the restore has ended: each
object it asked for has come, or been given up on after 30 seconds, or was
refused under RLV. `missing` lists the objects of the folder that are not
on the avatar then, in the folder's order, and `compared` is `true`.
Without the folder (no outfit service, as on the local OpenSimulator, the
folder could not be read, or `restore_attachments = false`) the bot cannot
tell, and it fires 20 seconds after the region entry with `missing` empty
and `compared` `false`. A teleport or a crossing fires it no more; the next
login does. An object that comes after it fired is an
`attachment:attached` like any other.

A handler enabled after it fired, such as with `rslbot ctl handler NAME
enable` later in the session, is handed the event of this login once at
its enabling, through its filter as any event; enabled again, it is handed
it again. One enabled before it fired, in the startup script's head for
instance, is handed it when it fires.

None of these commands moves the avatar or changes whether the bot is
holding its place.

### Clothing

Second Life makes an avatar's appearance on its servers from the avatar's
Current Outfit folder. There, `wear ITEM` puts on a piece of clothing or a
body part by adding it to that folder and asking the grid for the new
appearance, and `unwear` takes clothing off the same way:

| Command | Does |
|---|---|
| `wear "Clothing/Blue shirt"` | Adds the shirt to what the avatar wears; nothing is taken off |
| `wear "Body Parts/Tanned skin"` | Replaces the skin: an avatar wears exactly one shape, skin, hair and eyes |
| `unwear "Clothing/Blue shirt"` | Takes that piece off |
| `unwear shirt` | Takes off every piece of that kind: `shirt`, `pants`, `shoes`, `socks`, `jacket`, `gloves`, `undershirt`, `underpants`, `skirt`, `alpha`, `tattoo`, `physics`, `universal` |

They answer when the grid has accepted the new outfit. When it refuses, the
bot puts the folder back as it was and prints the grid's reason; should
that fail too, the error says the folder now differs from what the avatar
wears, and `unwear` or a viewer puts it right. A body part cannot be taken
off, only replaced: `unwear skin` and `unwear` of a body part item are
refused.

On the same grid the bot also notes in the Current Outfit folder what its
`attach`, `wear` and `detach` commands attached and detached, as viewers
do, so that a viewer logging in to the account later finds the avatar as
the bot left it. That happens after the command has answered; if the grid
refuses it, a line on standard error says so and the attachment itself is
not affected.

OpenSimulator has no such service: it expects the viewer to paint the
avatar's skin and clothing into textures and upload them, which the bot
cannot do. There `wear` and `unwear` of clothing and body parts fail with
`this grid makes the avatar's appearance in the viewer, which the bot
cannot do; ...`, and the Current Outfit folder is left alone. Objects are
not affected: `attach`, `wear` on an object and `detach` work on both.

On Second Life `wear` and `unwear` of one piece of clothing and the notes
in the Current Outfit folder have been tried; the rest of this section has
not. See [Status](#status).

### Animations and sounds

```sh
target/release/rslbot ctl anim play "Bot gear/Dance"
target/release/rslbot ctl anim stop "Bot gear/Dance"
target/release/rslbot ctl sound "Bot gear/Bell"
```

`anim play ITEM` starts an animation from the inventory on the avatar, on
top of whatever else it is playing, and `anim stop ITEM` stops it; stopping
one that is not playing is not an error. `sound ITEM` plays a sound from
the inventory once, at full volume, where the avatar is, for those nearby
to hear. All three answer as soon as the request has been handed to the
simulator connection. `ITEM` has to be in My Inventory: an animation or
sound cannot be played by its asset's UUID, and the built-in animations
have no names here.

An animation plays until it is stopped, ends by itself, or the session
ends. The bot does not remember it: after a kick or an outage it logs in
again without starting the animation again.

### Dings

`sound` is heard in the world. A ding is heard by the operator: a sound
file played on the machine the bot runs on, in the open pages of the [web
interface](#web-interface), or both. It needs `sounds_dir` in the config:

```toml
sounds_dir = "/usr/share/sounds/oxygen/stereo"
```

```sh
target/release/rslbot ctl ding bell.ogg local web
target/release/rslbot ctl ding camera-shutter.wav local
```

`FILE` is the name of a file in that directory, read when the ding is
given, so a file copied there while the bot runs is found. It is a name,
not a path, does not start with `.`, ends in `.wav`, `.ogg` or `.oga` in any
letter case, and is at most 8 MiB. WAV and Ogg Vorbis are played.

A `SINK` is `local`, the default audio output device of the bot's machine,
or `web`, every page of the web interface open at that moment; a sink
named twice counts once. The ding is checked whole before anything plays:
an unknown sink, `web` without a `[web]` table, `local` in a [build
without local sounds](#building-without-local-sounds), a file that is not
there, and a `local` file that cannot be decoded or a missing audio device
all refuse it, and no sink plays. The answer comes as soon as the sound
plays and names the file and the sinks, such as `dinged bell.ogg: local,
web`; it does not wait for the sound to end. A ding needs no grid: it
works between logins and during a teleport, and RLV restrictions do not
hold it.

`local` opens the audio device at the first ding, and again after the
device failed, so a bot that never dings never touches audio. A ding that
starts while another plays plays over it. A bot run as a system service
often cannot reach the desktop's sound server (PulseAudio or PipeWire):
`local` is then refused with the device's error. Run the bot as the
desktop user, or use `web`.

`web` sends the pages the file's name; each plays the file, which the bot
serves at `/sounds/FILE` behind the same password as the rest of the
page. A page that is opened later does not play it. Browsers play no sound
in a page nobody has clicked yet: the page then says that dings are
blocked until it is clicked. The Settings tab has a switch that turns dings
off in that browser. Safari on iOS plays no Ogg Vorbis; use `.wav` files
there.

A handler dings like any other command:

```
handler imding event im:avatar
handler imding action ding message-new-instant.ogg local web
handler imding enable
```

### RLV

RLV, the RestrainedLove API, is how scripted objects steer an avatar:
the object says a line starting with `@` to its owner (`llOwnerSay`), and
a viewer that implements the API carries it out. Collars, furniture,
relays and many games work this way, and most of them first ask for the
version and do nothing for an avatar that does not answer.

RLV is off unless the [startup script](#startup-script) has `rlv mode on`
or `rslbot ctl rlv mode on` was given. While it is off the bot does not read such lines at all, and
nothing below applies. **While it is on, every object the avatar owns,
worn or rezzed in the region, can make the avatar sit, stand and teleport,
can take attachments and clothing off it, and can forbid it, the bot and
you most of what the bot does, without the operator.**
That is what RLV is for; switch it on only for an avatar whose objects you
trust.

```sh
target/release/rslbot ctl rlv mode on
target/release/rslbot ctl rlv status       # rlv: on / persist: drop / persist override: none / restrictions: none
target/release/rslbot ctl rlv mode off
```

The switch is not saved: a restarted bot starts from its config, with RLV
on when the startup script has `rlv mode on`. There it belongs among the
setting commands at the head, which are carried out before the first
login: attachments say their restrictions in the first seconds after it.

What the bot implements is a part of the API, and it says so: it reports
version 0.1.0, far below any viewer's, so that a script that looks at the
number sees an incomplete implementation. Restrictions are kept, and those
that concern something the bot does are enforced; see
[Restrictions](#restrictions). The others are kept and have no effect, and
some queries, `@notify` and the shared `#RLV` folder are missing. A script
that reads back its restrictions with `@getstatus` gets what it set.

A message is read as RLV commands when an object says it to its owner and
it starts with `@`. Several commands follow the one `@`, separated by
commas, each as `behaviour[:option]=param`. They are dealt with in order
and each on its own. The behaviour and the param may be in any letter
case; a space anywhere makes another command of it, as in a viewer. The
line stays in the chat log like any other chat of kind `owner`.

These queries are answered, by saying the reply on the channel named
(any channel but 0, negative ones included):

| Command | Reply |
|---|---|
| `@version=CHANNEL` | `RestrainedLife viewer v0.1.0 (RusselBot 0.1.0)`, with the bot's own version in the parentheses |
| `@versionnew=CHANNEL` | `RestrainedLove viewer v0.1.0 (RusselBot 0.1.0)` |
| `@versionnum=CHANNEL` | `10000` |
| `@getstatus=CHANNEL` | The restrictions the asking object holds, each with a `/` in front: `/detach/sendim`. `@getstatus:PART;SEPARATOR=CHANNEL` leaves out those that do not contain `PART` and puts `SEPARATOR` in place of the `/` |
| `@getstatusall=CHANNEL` | The same for the restrictions of every holder |

These commands are carried out, each the way the `rslbot ctl` command
beside it is, with the same checks and refusals:

| RLV command | Carried out as |
|---|---|
| `@sit:UUID=force` | `sit UUID` |
| `@sitground=force` | `sit ground` |
| `@unsit=force` | `stand` |
| `@tpto:REGION/X/Y/Z=force` | `tp X Y Z REGION` |
| `@tpto:X/Y/Z=force` | A teleport to that point of the grid, X and Y in metres from the grid's origin. `rslbot ctl tp` has no such form |
| `@detach:POINT=force`, `@remattach:POINT=force` | `detach POINT` |
| `@detach:UUID=force`, `@remattach:UUID=force` | `detach` of the attachment with that UUID |
| `@remoutfit:KIND=force` | `unwear KIND` |
| `@detachme=force` | `detach` of the item the object that says it was attached from |

`POINT` is an attachment point by the names of [Attachments](#attachments)
or by the names RLV has for some of them: `center 2`, `top right`, `top`,
`top left`, `center`, `bottom left`, `bottom`, `bottom right` for the
points of the heads-up display, and `root` for `Avatar Center`. A number
is not taken as a point. `UUID` for `@detach` and `@remattach` is the
attached object's own, which is what a script knows; the bot also takes
the UUID of the inventory item, as `inventory -a` prints it, since the RLV
specification does not say which is meant. What follows a `;` in `@tpto` (a direction to
look in) is ignored. Nobody waits for the outcome of these commands: it is
in the log, as it is for the commands they stand for. None of them counts
as the last `tp` or `sit` command for `persist last_cmd`.

What is left is noted in the log as not supported and has no effect:
restrictions the API does not have, `@notify`, the other queries
(`@getsitid`, `@getoutfit`, `@getattach`, `@getinv`, `@versionnumbl`, ...),
everything that names inventory folders (`@attach:...`, `@detachall:...`,
`@detach:FOLDER`), and `@detach=force` and `@remoutfit=force` without an
option, which would take everything off. An instant message that says
`@version` is not answered either. Two limits of what is carried out:

* `@tpto:X/Y/Z` takes regions to be 256 metres square, which they are on
  Second Life. On a grid with larger regions use the form with the
  region's name. X and Y are global, counted from the grid's origin; on
  Second Life they run into the hundreds of thousands. Numbers that are
  both below 256 are refused, as they are most likely meant for a place
  inside a region, which is `@tpto:REGION/X/Y/Z`.
* Commands that arrive while the avatar cannot act, during the login or a
  teleport, are kept (up to 64 messages) and carried out in order once it
  is in a region. They are dropped when the session is lost and when RLV
  is switched off.

#### Restrictions

A restriction is an RLV command that ends in `=n` or `=add`; `=y` or `=rem`
lifts it again. `@sendim=n` forbids instant messages, `@sendim:UUID=add` is
an exception to that for one avatar, and `@clear` lifts everything its
sender set (`@clear=tp` everything with `tp` in it). The bot keeps
restrictions the way a viewer does:

* Each belongs to the object that set it, its *holder*. What two objects
  both set holds until both have lifted it, and no object can lift or
  clear another's.
* An object's restrictions end with the object: when it is detached or
  deleted, when the avatar leaves the region without wearing it, and when
  the session is lost. Scripts set theirs again when they are rezzed or
  attached, as the API tells them to. An attachment keeps its restrictions
  through a teleport.
* Nothing is saved: a restarted bot keeps no restriction.

While RLV is on, the restrictions apply to everything the bot does for the
avatar: to your `rslbot ctl` commands, to what the bot does by itself, and
to RLV force commands. A command that a restriction forbids does nothing
and exits with status 1:

```
$ rslbot ctl stand
refused by RLV: unsit, held by Collar <2f1a...>; `rslbot ctl rlv mode override` lets one command through
```

`rslbot ctl rlv status` lists what is kept, each restriction with its
holder; see [When the bot is held](#when-the-bot-is-held) for the ways out.

These restrictions have an effect:

| Restriction | Effect |
|---|---|
| `sendchat` | `say`, `shout` and `whisper` on channel 0 are refused. An emote (`/me ...`) and other text starting with `/` still go out, cut off at the first `.` and to 30 and 15 characters, and are refused when they contain one of `()"-*=_^`. `emote` held by anyone leaves emotes whole. `dialog answer` for a dialog on channel 0 is refused |
| `chatshout`, `chatwhisper`, `chatnormal` | On channel 0 a shout, or a whisper, is said at normal volume; with `chatnormal` everything is whispered. The command succeeds and its answer says what was changed |
| `redirchat:CHANNEL`, `rediremote:CHANNEL` | Text, or an emote, for channel 0 is said on that channel instead. While a `redirchat` is held, `dialog answer` for a dialog on channel 0 is refused |
| `sendchannel`, `sendchannel_sec`, `sendchannel_except:CHANNEL` | Chat on other channels than 0 is refused, except on a channel that `sendchannel:CHANNEL` names; or on the one channel named. The bot's own replies to RLV queries always go out, and so does an answer to a dialog on such a channel |
| `sendim`, `sendim_sec`, `sendimto:UUID` | `im` is refused, for everyone but those `sendim:UUID` names, or for the one avatar. [`group chat`](#groups) is refused too, unless an exception names the group (`sendim:GROUP`, by its UUID or its name without `,` and `;`) or is `sendim:allgroups`; `sendimto:GROUP` and `sendimto:allgroups` refuse it for that group or all |
| `startim`, `startimto:UUID` | `im` is refused to an avatar the bot has not exchanged an instant message with since the login |
| `recvim`, `recvim_sec`, `recvimfrom:UUID` | An instant message from an avatar, from everyone but those `recvim:UUID` names or from the one avatar, is hidden: it is recorded, and passed to the XMPP owners, as `(blocked by RLV: recvim)`, and the sender gets the answer RLV viewers send, "The Resident you messaged is currently prevented from reading your instant messages at the moment, please try again later.", in place of any [autoreply](#autoreplies). A message stored while the avatar was offline is hidden too, but not answered. Messages from objects are not hidden. A line of group chat is hidden the same way, without an answer, unless an exception names the group or is `recvim:allgroups`, or names the speaker (and no `recvimfrom:UUID` does); `recvimfrom:GROUP` and `recvimfrom:allgroups` hide a group's lines. Group notices are never hidden |
| `recvchat`, `recvchat_sec`, `recvchatfrom:UUID` | A line of local chat that another avatar or an object says, by everyone but those `recvchat:UUID` names or by the one speaker, is kept from the [event handlers](#event-handlers): it fires no `chat` event. `recvchatfrom:UUID` hides what an object of that avatar says too. The message log, the XMPP gateway and the web page show the line as it was said. An emote (`/me ...`) is not hidden, and neither is what a script says to its owner (`llOwnerSay`) or to the avatar alone (`llRegionSayTo`). Where a viewer still shows what the avatar's own attachments say in chat, the bot hides it like any object's |
| `recvemote`, `recvemote_sec`, `recvemotefrom:UUID` | The same for emotes, lines that start with `/me ` or `/me'`, and for nothing else: `recvemote:UUID` names the exceptions. A hidden emote is hidden whole, where a viewer shows its start |
| `setgroup` | [`group activate`](#groups) is refused. The avatar's groups are still read, invitations accepted, joins made and groups left |
| `unsit` | While the avatar sits: `stand`, `sit` (which leaves the seat), `tp`, `tplm` and `accept tp` are refused |
| `sit` | `sit UUID` and `sit ground` are refused |
| `sittp`, `sittp:DISTANCE` | `sit UUID` is refused when the object is farther than 1.5 m, or the distance given, from the avatar |
| `interact` | `sit UUID` and every `touch` are refused |
| `tploc` | `tp` is refused |
| `tplocal`, `tplocal:DISTANCE` | `tp` inside the region the avatar is in is refused, unless every holder gives a distance and the destination is within the smallest |
| `tplm` | `tplm` is refused. It does not hold `tp`, and `tploc` and `tplocal` do not hold `tplm` |
| `tplure`, `tplure_sec` | Teleport offers are dropped as they arrive, also the answer to a `requesttp`, and one that waits cannot be accepted; `tplure:UUID` names avatars whose offers are still taken |
| `accepttp`, `accepttp:UUID` | The bot accepts teleport offers by itself, from anyone or from that avatar, whatever the `perms` rules say |
| `tprequest`, `tprequest_sec` | A request to be teleported to the avatar is dropped; `tprequest:UUID` names exceptions |
| `accepttprequest`, `accepttprequest:UUID` | The bot answers such a request with a teleport offer by itself |
| `touchall`, `touchworld`, `touchthis:UUID`, `touchattach`, `touchattachself`, `touchattachother`, `touchhud`, `fartouch`, `touchfar` | `touch` is refused according to what the object is: rezzed in the region, attached to the avatar or to another, on the HUD, or farther than 1.5 m (or the distance given). `touchworld:UUID` and `touchme`, held by the object itself, are exceptions |
| `detach`, held by an attachment | That attachment cannot be detached |
| `detach:POINT`, `remattach`, `remattach:POINT`, `addattach`, `addattach:POINT` | Nothing can be detached from, or attached to, that attachment point, or any |
| `addoutfit`, `addoutfit:KIND`, `remoutfit`, `remoutfit:KIND` | No clothing, or none of that kind, can be put on, or taken off |
| `acceptpermission`, `denypermission` | A script's request to attach or to take controls is granted by itself, or dropped, whatever the `perms` rules say |
| `showinv` | `inventory` is refused; items can still be named in other commands |
| `share`, `share_sec` | [`give`](#giving-items) is refused, to everyone but those `share:UUID` names. What others give the avatar is accepted and declined as without it, and `attach`, `wear` and `detach` are not refused for it |
| `shownames`, `shownames_sec`, `shownametags` | [`scan avatars`](#scanning-for-avatars) writes `?` for the UUID and names of the avatars they hide, and [`scan`](#scanning-for-objects) for such an owner; `scan -o` is refused, and so is `scan --of` naming an avatar they hide. While they hide an avatar in the region, a handler's [`$nearby.avatars`](#lists-the-bot-keeps) is unknown, and an element of `$nearby.objects` that avatar owns has no `owner`. `shownames:UUID` and `shownametags:UUID` are exceptions, each to its own restriction |
| `shownearby` | `scan avatars` is refused, and a handler's `$nearby.avatars` is unknown |
| `showminimap` | `scan avatars` writes `?` for every position |
| `camdrawmax:DISTANCE`, `camdrawalphamax:ALPHA` | `scan` lists nothing farther than the smallest `camdrawmax`, unless the largest `camdrawalphamax` held is below 0.99, and neither does a handler's `$nearby.objects`, whose `scan()` raises the object scan no further; an object beyond it has no `placement` or `distance` |
| `permissive` | Every restriction counts only the exceptions of its own holder, as the `_sec` ones always do |

A few notes on these. An exception counts whoever holds it, except against
a `_sec` restriction and under `permissive`, where it has to come from the
holder of the restriction. `detach POINT` takes off what it may and
answers with an error naming what stayed on. `attach` without a body part
puts an object where it was last; when the inventory records no such
point and some point is closed, it is refused, since the bot cannot tell
where the simulator would put it. Distances are measured to the object's
own position, where a viewer measures to the spot that was clicked.

Under `sittp` and the touch restrictions the bot has to know how far an
object is and what it is, which it knows only of objects the simulator has
described to it; without `scan_distance` in the config that is few of
them. So when one of these restrictions has to be applied to an object the
bot does not know, it looks for the object first: it starts the scan of
[Touching objects](#touching-objects), if none is running in the region,
and gives the object until 10 seconds after the start of that scan. A
`sit` or `touch` command, and a forced `@sit`, wait for that and are then
decided by what the object turns out to be; `rlv cmd` answers a forced
`@sit` with `ok` at once. An object that is not described in that time,
because it does not exist or is beyond the scan's 32 m (or
`scan_distance`), counts as too far, and once the scan has had its 10
seconds such an object is decided at once. The bot's own sit on the seat
it holds is held back until the seat is described, which after an arrival
takes about a second, and has no time limit. Without such a restriction
nothing is looked for, and a `sit` goes out at once as it always has.
Nothing is sent to an avatar whose offer, request or message was dropped,
where a viewer would tell them.

All other restrictions of the API are kept and reported, and have no
effect: `rlv status` marks them `(no effect)`. They are about what a viewer
shows its user, or about things the bot does not do: `showloc`, the
world map, hovertext
and the other camera restrictions, `fly`, `edit`, `rez`, `sendgesture`,
`standtp`, `defaultwear`, `setdebug`, `setenv`, and
everything about the shared `#RLV` folder. Apart from what `recvim` hides,
the message log, `status`, `friends` and `profile` are yours and are never
censored: `recvchat` and `recvemote` decide what a handler hears and leave
the message log alone. The name restrictions hide names from the two scans only. A restriction the API does not have,
and `@notify`, are not kept and are noted in the log as not supported.

Two things a viewer does for restrictions the bot does not: it does not
put a locked attachment back on when a script kicks it off, and it does
not take off again what a script attaches to a locked point.

RLV force commands are held to restrictions too: `@sit` by `sit`,
`interact`, `sittp` and a seated `unsit`; `@sitground` by `sit`; `@unsit`
by `unsit`; `@tpto` by `tploc` and a seated `unsit`; `@detach`,
`@remattach` and `@detachme` leave locked attachments on; `@remoutfit` by
`remoutfit`. **An object's own restrictions never stand in the way of its
own force commands**: a chair that holds `unsit` can still unseat the
avatar, and a cage that holds `sittp` can still seat it from afar.

#### Override

```sh
target/release/rslbot ctl rlv mode override
target/release/rslbot ctl stand              # carried out, whatever is held
```

`rlv mode override` exempts your next command from every restriction. RLV
is on again the moment that command arrives, whatever becomes of it: a
command that fails for a reason of its own, or that no restriction
concerns, uses the override up as well. Only `status`, `perms`,
`friends`, `profile`, `shutdown` and the `rlv` commands never do. (`scan`
used to be among them; now that restrictions apply to it, it uses the
override up like any other command.) For `requesttp` the exemption includes
accepting the one offer that answers it; for `persist` and `home` it
includes the bot's own way to the place they name, until the avatar is
there for the first time.

Override changes nothing else. What objects send is read as before, their
force commands and `rlv cmd` are held to the restrictions, offers are
dropped and accepted as before. It has no time limit: `rlv status` shows
`rlv: override` until a command has used it, or `rlv mode on` takes it
back. It cannot be had while RLV is off.

#### What the bot does by itself

A bot that [holds a place](#holding-a-place) is held to the restrictions
like you are: it does not teleport back while `tploc` is in force, does not
sit down again under `sit` or beyond `sittp`, and does not stand up under
`unsit`. It stays in holding mode and waits; a step that is held back is
not a failed attempt, so no delay grows. The log says once what waits and
for which restriction, and once when it no longer does:

```
rlv: holding back the teleport to "Target": tploc, held by Cage <8c40...>
rlv: no longer holding back the teleport to "Target"
```

`persist` and `home` are never refused: they change what the bot holds,
and its way there is held back or not as above. A login is never held
back. [Restoring attachments](#attachments) leaves out what an `attach`
would be refused for.

That is what restrictions are for, and it is often not what a bot is for.
After a region restart the avatar finds itself in a hub, still wearing a
collar that holds `tploc`, and the place it is to hold is the region whose
objects restrict it. The **persist override setting** takes a sort of step
out of the restrictions for good:

```sh
target/release/rslbot ctl rlv persist override tp       # or: sit, sit tp, none
```

or, to have it from the start, `rlv persist override sit tp` in the
[startup script](#startup-script).

| Word | The bot does by itself, whatever is held |
|---|---|
| `tp` | Teleport to the place it holds |
| `sit` | Sit on the seat it holds or on the ground, and stand up when what it holds is `stand` |

It is empty unless the startup script or a command says otherwise, a value
given by `rslbot ctl` is not saved, and `rlv status` shows it as `persist override:`.
It covers the bot's own steps only: your `tp` is still refused under
`tploc`, and so is a forced `@tpto`. The log names each restriction a step
went past. Do not confuse it with `rlv mode override`, which exempts one
command of yours, once.

#### When the bot is held

```sh
target/release/rslbot ctl rlv status          # what is held, and by whom
target/release/rslbot ctl rlv mode override   # one command through...
target/release/rslbot ctl home                # ...for instance back to the held place
target/release/rslbot ctl rlv reset           # forget every restriction
target/release/rslbot ctl rlv mode off        # or apply none, and keep them
```

`rlv reset` clears everything, in any mode, and tells the objects nothing:
one that sets a restriction afterwards holds it. `rlv mode off` keeps what
is stored, applies none of it, and reads no further commands; when RLV is
switched on again the stored restrictions are in force as they are, which
may no longer be what the objects think.

#### Forced movement and the place the bot holds

A bot that holds a place puts the avatar back there within seconds, which
would undo a forced stand or teleport at once. What happens instead is a
setting, `drop` or `follow`:

```sh
target/release/rslbot ctl rlv persist follow
target/release/rslbot ctl rlv persist drop
```

or, to have it from the start, as `rlv persist follow` in the
[startup script](#startup-script). Like the RLV switch, a setting given by
`rslbot ctl` is not saved.

With `drop`, the default, `@sit`, `@sitground`, `@unsit` and `@tpto`
switch holding off, as the `rslbot ctl` commands they stand for do. The
bot is in manual mode from then on and keeps what it held for `home`.

With `follow`, the result of the forced movement becomes what the bot
holds, whether or not it held anything before:

| Forced movement | The bot carries out | When |
|---|---|---|
| `@sit:UUID=force` | `persist cur UUID` | when the sit has gone out |
| | `persist cur cur` | when the avatar sits on that object and its seated position is known, or 10 seconds after it sat down |
| `@sitground=force` | `persist cur ground` | when the ground sit has gone out |
| `@unsit=force` | `persist cur stand` | when the stand has gone out |
| `@tpto:...=force` | `persist cur stand` | when the avatar has arrived |

The forced sit is carried out as the `sit` it is, and the seat is held
from the moment it has gone out, with the place the avatar was at. From
then on the bot seats the avatar there the way it does on any held seat:
when the forced sit fails it tries again, first after 5 seconds and then
with growing delays, and what it held before is gone, also when the
object does not exist or cannot be sat on. A
`persist` of something else (`persist cur stand`, `persist cfg cfg`) or
any `rslbot ctl` command that moves the avatar ends that; `home` does not,
since the forced seat is what it returns to. Once
the avatar sits, the seat's own position becomes the place the bot returns
to. A forced sit that is refused, as the `sit` command would be, changes
nothing. One on an object the bot knows to be in another region is tried
and fails at the simulator; the bot then holds nothing for it, keeps the
place and the mode it had, and says so in the log.

A forced teleport that fails leaves everything as it was: the bot goes
back to holding, or to manual mode, whichever it was in before. When the
operator gives a command that moves the avatar, or `persist` or `home`,
before a forced movement has been persisted, the operator's command
decides and nothing more is persisted for the forced one. `@detach`,
`@remattach`, `@remoutfit`, `@detachme` and the queries never change what
the bot holds.

With `follow`, an object the avatar owns decides where the bot returns to
after a kick or a region restart, for as long as the bot runs or until the
operator persists another place.

#### RLV commands by hand

`rlv cmd` carries out RLV commands as if an object had sent them, to try
what an object would get. The leading `@` may be left out, and the words of
the command are joined with single spaces:

```sh
target/release/rslbot ctl rlv cmd @versionnum=5
target/release/rslbot ctl rlv cmd @tpto:Blue Lagoon/128/128/25=force
target/release/rslbot ctl rlv cmd @sendim=n,getstatus=5
target/release/rslbot ctl rlv cmd @clear
```

It prints one line per command: the command, and the reply that was said
for a query, `ok` for a restriction and for a force command that was
carried out or begun, or the reason it was not. The first example prints
`versionnum=5: 10000` and says `10000` on channel 5 as well; the third
prints `sendim=n: ok` and `getstatus=5: /sendim`. The exit status is 0 when
every command was carried out and 1 otherwise. `rlv cmd` does not wait for
a sit, a teleport or a detach to end; that is in the log.

Like the RLV console of a viewer, `rlv cmd` is a holder of its own:
restrictions given with it are held by `operator`, apart from every
object's. `rlv cmd @clear` clears those and no object's, no object's
`@clear` touches them, and they last until they are lifted, `rlv reset`,
or the end of the bot process, across logins. Its force commands are held
to the restrictions of the objects and not to its own. It is refused while
RLV is off, and `@detachme` has no meaning in it.

### Permission requests

Avatars and scripted objects ask an avatar for things that a viewer
answers with a dialog. The bot reads three sorts of them, and each request
has one or more kinds:

| Kind | Request |
|---|---|
| `tp` | An avatar offers a teleport |
| `inventory` | An avatar or an object offers an inventory item or a folder |
| `anim` | A script asks for permission to animate the avatar (trigger or override animations) |
| `attach` | A script asks for permission to attach its object to the avatar |
| `controls` | A script asks for permission to take the avatar's controls |
| `camera` | A script asks for permission to track or control the camera |
| `group` | A member of a group invites the avatar into it |
| `tprequest` | An avatar asks to be teleported to the bot's avatar |
| `friend` | An avatar offers friendship |
| `experience` | A script asks the avatar to take part in an experience |

A script may ask for several permissions at once, and such a request has
all their kinds. A script that asks for anything else (to take money from
the avatar, to teleport it, ...) is never granted anything, by itself or
on command; the log says which permission stood in the way.

A request made for an experience (Second Life has them, OpenSimulator does
not) is different: it has the one kind `experience`, whatever permissions
the experience brings, the teleport among them. Accepting it grants the
script what it asked for, as a viewer's Yes does, and the grid then
remembers that the avatar allowed the experience. The bot asks the grid
what the experience is called, for the log and the lists; a rule names an
experience by its UUID. A request that names an experience and asks to
take money or for privileged access to land is no experience request, as
in a viewer, and is refused like any other that asks for those.

The three kinds at the end of the table came after the config's `perms`
table was replaced by the startup script: they are set with `perms`
commands only.

With [RLV](#rlv) on, restrictions come before all of this: `tplure` drops
teleport offers, `denypermission` drops a script's request to attach or to
take controls, `accepttp` has the bot accept every teleport offer and
`acceptpermission` every script's request that asks for nothing but to
attach and to take controls, and a seated avatar under `unsit` goes
nowhere. A request that asks for another permission beside those is left
to the rules, which read every permission it asks for. The rules themselves are not changed by any of it. See
[Restrictions](#restrictions).

Without `perms` commands the bot accepts nothing by itself, except a
teleport offer it asked for with `requesttp`. Every request is written to
the log and waits. `perms autoaccept` and `perms revoke`, in the
[startup script](#startup-script) or through `rslbot ctl`, say what is
accepted without you. What these rules cannot say, such as "accept the
teleport offers of my friends" or "decline every friendship offer", an
[event handler](#event-handlers) for the `request` events can: see
[Requests](#requests). The rules are handlers too, and a request they do
not accept waits for your handlers as well as for you.

```toml
startup = '''
perms autoaccept tp "Jane Doe"
perms autoaccept inventory "Owner Resident" 11111111-2222-3333-4444-555555555555
perms autoaccept anim all
perms revoke anim 01234567-9abc-defe-dcba-987654321000
perms autoaccept attach all
'''
```

`perms autoaccept KIND` takes `all`, or avatars and objects, which are
added to the kind's list. `perms revoke KIND` takes them off the list
again, `all` for the whole list; for a kind that accepts `all` it names the
exceptions: avatars and objects that are never accepted by themselves.

An entry is an avatar's name (`"First Last"`, `first.last` or a single
word) or a UUID:

| Request from | A name matches | A UUID matches |
|---|---|---|
| An avatar (teleport offer, inventory offer) | that avatar | that avatar |
| An object that gives inventory | its owner | its owner |
| An object whose script asks for permissions | its owner | the object, or its owner |
| A member who invites into a group | the inviter | the group, or the inviter |
| An avatar that asks for a teleport or offers friendship | that avatar | that avatar |
| An object whose script asks for an experience | its owner | the experience, the object, or its owner |

So an avatar's name or UUID stands for the avatar and for everything it
owns, and an object's UUID for that object. Names are compared, in any
letter case, with the name the grid gives with the request; they are not
looked up, so a misspelt name simply matches nobody. An avatar that
changes its name keeps its UUID.

Two things follow from what the grid tells the bot:

* An inventory offer from an object does not say which object it came
  from, only who owns it and what the object is called. An object's UUID
  under `inventory` therefore never matches; name the owner.
* A script's request names the owner as text, and for an object deeded to
  a group that text is the group's name. Before the bot decides, it asks
  the simulator who owns the object, and only an avatar counts: a group
  that calls itself like an avatar you trust gets nothing. An object owned
  by a group is matched by the object's own UUID, or by `"all"`. When the
  simulator does not answer within 10 seconds the same holds.

A request with several kinds is accepted by itself only when every one of
them is auto-accepted from everyone (`all`), and then whole. The bot never
grants part of what a script asked for: a dance ball that asks to animate
the avatar and to take its controls needs `perms autoaccept anim all` and
`perms autoaccept controls all`. While one of them is a list, such a
request waits, also when its sender is on every list; a request for one
permission alone is accepted by the list.

#### The handlers and sets of the rules

`perms autoaccept` and `perms revoke` are a short form, as `autoreply` is:
they keep a kind's rule as an [event handler](#event-handlers) and sets
among its [parameters](#variables), which they make the first time a rule
needs them, and change with what `handler` commands would do. A kind has
one handler, with the action `accept $ev`, and the four script
permissions share one:

| Kind | Handler | Event | Its own entry | The entry on the kind's sets |
|---|---|---|---|---|
| `tp`, `tprequest`, `friend`, `inventory` | `accept-KIND` | `request:KIND` | | `$ev.sender.person in $params.avatars` |
| `group` | `accept-group` | `request:group` | `$ev.fee == 0` | `$ev.sender.person in $params.avatars or $ev.group in $params.groups` |
| `experience` | `accept-experience` | `request:experience` | | `$ev.sender.person in $params.avatars or $ev.sender in $params.objects or $ev.experience in $params.experiences` |
| `anim`, `attach`, `controls`, `camera` | `accept-script` | `request:script` | | one for each of the four, see below |

A name goes into the parameter `avatars`, a `set<Avatar>`; a UUID into
that set and every other set of entries of the kind (`objects`, a
`set<Object>`, `groups`, a `set<Group>`, `experiences`, a
`set<Experience>`), since the bot does not look an entry up to learn
what it is. In `accept-script` each permission has sets of its own,
named with the permission in front: `anim_avatars` and `anim_objects`,
and so for `attach`, `controls` and `camera`. `all` is the handler
without its entry on the kind's sets. The exceptions are sets of the
same handler named with `except_` in front (`except_avatars`,
`anim_except_objects`); while one holds something, the handler has an
entry that the request is `not in` it, and none for a set that holds
nothing. For the kinds an object can ask for, `inventory`, `experience`
and the four script permissions, that entry on the exceptions of avatars
lets a request with no avatar behind it through, since an avatar among
them matches no such request: `$ev.sender.person is null or
$ev.sender.person not in $params.except_avatars` (see
[Tests with is](#tests-with-is)). That is a group's object, and an object
whose owner the grid has not confirmed. `tp`, `tprequest`, `friend` and
`group` keep the plain test `$ev.sender.person not in
$params.except_avatars`: no object asks for those, and an invitation
whose inviter the bot has not learned has no `person`, so it waits beside
an exception of `group`, since the rules match an inviter by the name
the invitation gives.

The handler is made with every set its kinds keep entries and
exceptions in, empty or not, and a rule makes no
[global](#variables). **A rule goes with its handler**: after `handler
accept-tp delete`, `perms status` prints `tp: none`, and the next
`perms autoaccept tp` makes the handler again with only what it names.

`accept-script` reads a request permission by permission, and **grants
a request the permissions its rules cover**. Its filter has no entry of
the short form: its action builds the set of permissions to grant in a
[local](#locals-for-blocks-and-return), with an [`if`
block](#if-blocks) for each of the four, and grants what the set holds
with `accept $ev $locals.grant`:

```
$ rslbot ctl perms autoaccept anim "Jane Doe"
anim: Jane Doe is auto-accepted
$ rslbot ctl handler accept-script show
handler accept-script: enabled
event: request:script
parameters:
  anim_avatars (set<Avatar>) = jane doe
  anim_except_avatars (set<Avatar>): empty
  anim_objects (set<Object>): empty
  anim_except_objects (set<Object>): empty
  attach_avatars (set<Avatar>): empty
  attach_except_avatars (set<Avatar>): empty
  attach_objects (set<Object>): empty
  attach_except_objects (set<Object>): empty
  controls_avatars (set<Avatar>): empty
  controls_except_avatars (set<Avatar>): empty
  controls_objects (set<Object>): empty
  controls_except_objects (set<Object>): empty
  camera_avatars (set<Avatar>): empty
  camera_except_avatars (set<Avatar>): empty
  camera_objects (set<Object>): empty
  camera_except_objects (set<Object>): empty
filter: none
pause: 0, key: none, running: 0
rate limit: 50 in 1m
action:
  local grant type set<RequestKind>
  if $ev.permissions contains anim and ( $ev.sender.person in $params.anim_avatars or $ev.sender in $params.anim_objects )
    local grant add anim
  end if
  if $ev.permissions contains attach and ( $ev.sender.person in $params.attach_avatars or $ev.sender in $params.attach_objects )
    local grant add attach
  end if
  if $ev.permissions contains controls and ( $ev.sender.person in $params.controls_avatars or $ev.sender in $params.controls_objects )
    local grant add controls
  end if
  if $ev.permissions contains camera and ( $ev.sender.person in $params.camera_avatars or $ev.sender in $params.camera_objects )
    local grant add camera
  end if
  if $locals.grant is empty
    return
  end if
  for kind in $ev.granted
    local grant add $locals.kind
  end for
  accept $ev $locals.grant
```

The condition of a permission's block is that the request asks for it
and, where its rule is not `all`, that the object's owner or the object
itself is one of the rule's entries: `perms autoaccept anim all` leaves
`$ev.permissions contains anim` alone, and `perms revoke anim all` puts
the rest back. An exception of the permission is joined with `and`:
`$ev.permissions contains anim and ( $ev.sender.person is null or
$ev.sender.person not in $params.anim_except_avatars )`, so it keeps its
sender out of the requests for that permission only.

When no rule covers a permission of the request, the action ends at its
`return` and the request waits whole, whatever RLV grants. Otherwise
what RLV grants (`attach` and `controls`, while a collar holds
`acceptpermission`, see [What the bot does by
itself](#what-the-bot-does-by-itself)) is added, and the script is
granted those permissions and no other. With `anim` from everyone and
`controls` from Jane Doe, her ball's request for both is granted both,
and John Roe's is granted animations alone; the log names what was not
granted:

```
handler accept-script: permission request (anim, controls) from Ball <uuid> of John Roe <uuid>: accepted, granted trigger animations; not granted: take controls
```

The rest of such a request is not granted later: the request no longer
waits, and `accept controls` finds none. `accept $ev KIND...`, which
names the kinds to grant (see [Requests](#requests)), is how the action
does it, and you can write it in a handler of your own. Lines you add
after `accept $ev $locals.grant` are yours, and the short form keeps
them; an action of yours without that line follows the short form's
lines whole, and a line of the short form's you changed is written anew.

**`accept-script` fires for every script's request**, also one it grants
nothing: each writes the handler's line `acting on request:script` and
counts towards its rate limit.

```
$ rslbot ctl perms autoaccept tp "Jane Doe"
tp: Jane Doe is auto-accepted
$ rslbot ctl handler accept-tp show
handler accept-tp: enabled
event: request:tp
parameters:
  avatars (set<Avatar>) = jane doe
  except_avatars (set<Avatar>): empty
filter:
  1. $ev.sender.person in $params.avatars
pause: 0, key: none, running: 0
rate limit: 50 in 1m
action:
  accept $ev
$ rslbot ctl handler accept-tp param
avatars	set<Avatar>	1
except_avatars	set<Avatar>	0
$ rslbot ctl handler accept-tp param avatars show
avatars	set<Avatar>	1
jane doe
```

They are handlers like any other: `handler list` shows them, and you can
add a test, an expression or a command, give one a pause, disable it, or
change a set by hand (`handler accept-tp param avatars add "John Roe"`);
`perms status` reads the rules back off them. The short form adds and
removes only the tests and expressions that name the kind's own sets
(for `accept-script`, the lines of its action that come before `accept
$ev $locals.grant`), enables the
kind's handler, and makes a handler or a parameter again that you
deleted. Keep your own sets for your own tests: an expression of yours
that names `$params.avatars` in `accept-tp` is taken for the short
form's own, and replaced. The names of those parameters are taken: a
parameter of yours of such a name and another type makes the `perms`
command fail with an error naming the parameter and both types, a
handler of yours that cannot take the rule's tests makes it fail with
the error `handler NAME enable` gives, and either changes nothing.

Every request first takes its place among the
[requests that wait](#requests-that-wait), with a number; the handlers
are then handed it, in the order they were made, and one of the rules
accepts it with the `accept` command you would give, held to the RLV
restrictions as what the bot does by itself. Their lines in the log are
those of any handler: one that it acts, and one that the request was
accepted, when the answer has gone out (for a teleport offer, when the
teleport has ended):

```
handler accept-inventory: acting on request:inventory
handler accept-inventory: inventory offer from Jane Doe <uuid> (notecard Rules): accepted
```

When the `accept` is refused, the handler says why, and the request waits
like any other:

```
handler accept-tp: acting on request:tp
handler accept-tp: accept tp #1 refused: unsit, held by Chair <uuid>
teleport offer from Jane Doe <uuid>: waits; `rslbot ctl accept tp` accepts it
```

Each of them has the [rate limit](#rate-limit) of any handler, 50 firings
in a minute: a flood of requests switches it off, the requests after that
wait, and `perms status` shows the rule as off until `perms autoaccept`
for the kind, or `handler NAME enable`, switches it on again. **The four
script permissions share the limit of `accept-script`**: 50 requests in a
minute for all of them together, and `perms status` shows every script
permission with a rule as `(off: accept-script)` when it is reached.
`handler accept-script rate limit 200` raises it.

A request RLV has the bot accept is not the handlers': the bot answers it
itself, and says so in a line of its own:

```
permission request (controls) from Collar <uuid> of Jane Doe <uuid>: accepted for RLV, which holds `acceptpermission`
```

What accepting does:

* A teleport offer: the bot goes, and is in manual mode from then on (see
  [Teleport offers](#teleport-offers)).
* An inventory offer: the giver is told it was accepted, and the item is
  filed in the folder for its type (Objects, Notecards, Scripts, ...) at
  the top of My Inventory, as a viewer does. The grids put the item into
  the inventory when it is offered, so one that is never accepted is there
  all the same; accepting is the answer to the giver. The bot reads the
  top level of the inventory for this, so a simulator without an inventory
  service leaves the offer waiting.
* A script's request: the script is granted every permission it asked for.
* A request to be teleported to the bot: that avatar is sent a teleport
  offer.
* A friendship offer: the avatar becomes a friend (see [Friends](#friends)).
* An experience's request: the script is granted what it asked for.

Only the first moves the avatar or changes what the bot holds.

#### Invitations to groups

An invitation names its group by UUID and its inviter by name only (on
Second Life the username, such as `annanovykova99`). Before
the rules decide it, the bot asks the grid for the group's profile, for
its name, and looks the inviter's name up for the UUID; it waits for both
for up to 10 seconds and then decides with what it has. A group's name
matches no entry: enter a group in a rule by its UUID. An invitation into
a group that costs L$ to join is never accepted by itself, also under
`all`; it waits, and the log gives the command with `--pay`:

```
invitation from Jane Doe <uuid> into "Builders" <uuid>, which costs L$250 to join: waits, as joining costs L$250; `rslbot ctl accept group <uuid> --pay 250` accepts it
```

Accepting answers the invitation as a viewer's Join does; the bot takes
it as accepted when the grid lists the group. No RLV restriction applies
to an invitation. The latest invitation into each group waits, at most
100 of them; one is forgotten when a newer one into its group comes, when
it is answered, when the avatar joins the group another way, and with the
session.

```sh
rslbot ctl group invitations                 # group, fee, inviter's UUID or ?, inviter, group's name or ?
rslbot ctl accept group Builders             # by the group's name or UUID,
rslbot ctl accept group "Jane Doe"           # or by the inviter
rslbot ctl accept group Builders --pay 250   # one with a fee
rslbot ctl decline group Builders
```

Unlike the other kinds, `accept group` and `decline group` take the one
invitation that `WHO` names: when it names two, or `WHO` is left out while
two wait, the command answers nothing and lists them with their groups'
UUIDs. An acceptance joins a group and may cost money, so the latest is
not good enough. `accept group` is answered when the grid lists the group
(within 15 seconds); a fee is paid as for `group join`, and one the bot
refuses to pay leaves the invitation waiting.

#### Requests that wait

A request that was not accepted by itself is kept until the session ends:
the latest teleport offer, the latest request to be teleported and the
latest friendship offer of each avatar, every inventory offer, and the
latest request of each script, which is also forgotten when the script
asks again or the avatar leaves the region. The log names the command
that accepts it:

```
permission request (anim, controls) from Dance Ball <uuid> of Jane Doe <uuid>: waits; `rslbot ctl accept anim` accepts it
```

```sh
rslbot ctl accept anim                    # the latest request that asks for anim
rslbot ctl accept anim "Jane Doe"         # the latest from an object of Jane Doe's
rslbot ctl accept attach 01234567-9abc-defe-dcba-987654321000   # from that object
rslbot ctl accept inventory               # the latest inventory offer
rslbot ctl accept tp                      # the latest teleport offer
```

`WHO` is one argument, and matches as an entry does. A script's request
is found under each of its kinds, and accepting it grants everything it
asked for; the answer says what that was.

Every request that waits has a number, counted up from 1 for as long as
the bot runs and never used twice. A request the rules accept has waited
for a moment and has a number too, so the numbers of what waits are not
consecutive: after requests 1 and 2 and an auto-accepted offer, the next
to wait is request 4. `perms waiting` lists what waits with
its numbers, and `#` and a number in place of `WHO` names that one
request, which is how one of three items from the same giver is told
apart. A shell takes an unquoted `#` for a comment, so quote it:

```sh
rslbot ctl perms waiting
rslbot ctl accept inventory '#5'
rslbot ctl decline tp '#7'
```

`perms waiting` prints one line per request, invitations left out (they
are in `group invitations`), with eleven fields separated by tabs:

| # | Field |
|---|---|
| 1 | the number |
| 2 | when it arrived, in seconds since 1970 |
| 3 | its kinds, separated by commas: `tp`, `anim,controls`, ... |
| 4 | `avatar` or `object`: who sent it |
| 5 | the sender's UUID; `?` for the object of an inventory offer, which does not say |
| 6 | the sender's name |
| 7 | for an object, `avatar` or `group`, as its owner is, or `?` when the simulator did not confirm the owner; empty for an avatar |
| 8 | the owner's UUID, or `?` |
| 9 | the owner's name, or `?` |
| 10 | the type of what an inventory offer offers (`notecard`, ...), or the UUID of an experience |
| 11 | the message of a teleport offer, a request to be teleported or a friendship offer; the name of what is offered; the name of the experience, or `?` |

A tab, a line end and a backslash inside a field are written as `\t`,
`\n`, `\r` and `\\`. The command works between logins, when it prints
nothing, and it does not use up an [override](#override).

#### Declining

`decline KIND [WHO]` turns down the request that `accept KIND [WHO]` would
accept, and forgets it. The bot declines nothing by itself. What is sent
is what a viewer sends when its user declines:

| Request | What declining does |
|---|---|
| Teleport offer | the offering avatar is told that the offer was declined (OpenSimulator does not pass this on) |
| Inventory offer of an avatar | the giver is told, and the bot moves the item or the folder to the Trash |
| Inventory offer of an object | the item is sent to the Trash, as a viewer's Discard does it |
| Request to be teleported | nothing is sent: a viewer sends nothing either |
| Friendship offer | the grid is told; the offering avatar hears nothing from the bot |
| A script's request, an experience's among them | the script is told that it was granted nothing |
| Invitation to a group | see [above](#invitations-to-groups) |

The grids put an offered item into the inventory when it is offered, so
declining is about where it goes. OpenSimulator moves an avatar's item to
the Trash on the bot's answer; Second Life leaves it where it delivered it
(an object in Objects, say), whatever the answer names. So after the
answer the bot moves what the avatar offered to the Trash itself, as a
viewer does. An object's offer does not say which item it is, so there
the answer that sends it to the Trash has to do. The bot moves nothing
else and deletes nothing, and it has to find the Trash folder first: on a
simulator without an inventory service an inventory offer cannot be
declined and keeps waiting. No RLV restriction keeps a request from being
declined.

#### Changing the rules while the bot runs

```sh
rslbot ctl perms autoaccept anim all
rslbot ctl perms autoaccept inventory 01234567-9abc-defe-dcba-987654321000 Avatar1
rslbot ctl perms revoke inventory all
rslbot ctl perms revoke anim 01234567-9abc-defe-dcba-987654321000
rslbot ctl perms status
```

`perms autoaccept KIND` adds avatars and objects to a kind's list, or with
`all` accepts everyone; an entry that was an exception stops being one.
`perms revoke KIND` takes entries off the list, or with `all` empties it.
While a kind accepts everyone, revoking an entry makes it an exception.
Each is answered with one line per entry. An entry that was in that state
already gets a line starting with `warning:`, and the command still
succeeds:

```
$ rslbot ctl perms autoaccept inventory Avatar1
warning: Avatar1 was auto-accepted for inventory already
```

An exception to a list (one object of an avatar that is listed) can be
written in the config only. `perms status` prints one line per kind, and
then the requests that wait, oldest first:

```
tp: Jane Doe
inventory: none
anim: all except 01234567-9abc-defe-dcba-987654321000
attach: none
controls: none
camera: none
group: none
tprequest: none
friend: none
experience: none
waiting: tp from John Roe <uuid>
```

A rule whose handler is disabled or gone ends with the handler's name, as
`tp: Jane Doe (off: accept-tp)`: what `perms status` prints is the rule as
the lists say it, and `handler NAME show` is where to look for what the
handler does beside it.

These commands work whether or not the avatar is connected. Like `rlv
mode`, they are not saved: a restarted bot starts from its config and the
`perms` commands in its startup script. A
change of the rules does not accept what waits already, and it does not
take back what a script was granted. The log has a line for each change,
and for a command that was refused:

```
control: perms: anim: nothing is auto-accepted any more
control: perms refused: `money` is no kind of request; the kinds are ...
```

### Script dialogs

A scripted object talks to an avatar through dialogs: a menu of buttons
(`llDialog`) or a box to type into (`llTextBox`). The bot reads every one
that is shown to its avatar and keeps it until you answer or ignore it. It
answers none by itself, but an [event handler](#dialogs) you make can.

```sh
rslbot ctl dialog list                    # the dialogs that wait
rslbot ctl dialog list all                # and the last 100 that were answered or ignored
rslbot ctl dialog answer 6 Green          # press the button "Green" of dialog 6
rslbot ctl dialog answer 6 "" 2           # press its third button, whatever its label
rslbot ctl dialog answer last "open sesame"   # the text of a text box
rslbot ctl dialog ignore 6                # close it without an answer
```

A dialog carries no identifier of its own, so the bot numbers them: 1 for
the first after it starts, and no number is used twice while the bot runs.
The log names the number when a dialog arrives:

```
dialog 6 of Vendor <uuid>, owned by Jane Doe <uuid>, on channel -7700: waits; `rslbot ctl dialog list` shows it and `rslbot ctl dialog answer 6` answers it
```

`WHICH` is one argument, read as the first of these that fits:

| `WHICH` | The dialog |
|---|---|
| `6` | the dialog with that number |
| `last` | the waiting dialog that arrived last |
| `OBJECT-UUID:CHANNEL` | the waiting dialog of that object on that chat channel; at most one |
| a UUID | the last waiting dialog of that object, or of an object of that owner |
| a name | the last waiting dialog of an object that avatar owns: `"Jane Doe"`, `jane.doe`, or one word for a Resident |

An avatar whose name is all digits, or `last`, is written `12345.resident`.
A group's name names nothing; use the UUID.

`dialog list` prints one line per dialog, in the order of the numbers,
with these fields separated by tabs: the number; `waiting`, `answered` or
`ignored`; `buttons` or `text` (a text box); the object's UUID; the chat
channel; the owner's UUID, or `?` when the simulator did not give it;
`avatar` or `group`; the owner's name; the object's name; the dialog's
text; what was sent, for an answered dialog; and then the buttons, one
field each, in the dialog's order. A line end in the text is written `\n`,
as in the other listings.

`dialog answer` with a label presses the button that has exactly that
label, letter case included; of two buttons with one label, the first.
With an empty label and a number it presses the button at that place,
counted from 0 in the order `dialog list` gives: that is the way to press
a button whose label cannot be typed. (No button has an empty label, so
`""` cannot be mistaken for one.) Given both, the label and the place
have to name the same button. For a text box the label is the text to
send, up to 254 bytes, and may be empty. An answer needs the avatar in a
region; what was wrong with a refused one is said, and the dialog keeps
waiting.

What waits: the latest dialog of each object and channel, so a menu that is
sent again replaces the one before, whose number then names nothing; at
least the last 100; all of them until the session ends. An object that
stays where it is hears the answer however far the avatar has gone from it
within the region. A dialog of something the avatar wears can still be
answered after a teleport. One of an object left behind can be answered
too, and the command succeeds, but the object is not there to hear it. The
100 dialogs answered or ignored last are kept, for `dialog list all` and
the page, until the bot stops; they cannot be answered again.

While [RLV](#rlv) is on, an answer on channel 0 is refused while `sendchat`
or a `redirchat` is held, as RLV viewers do, since it is chat the avatar
says in public. Answers on other channels are held to nothing.

The owners of the [XMPP gateway](#xmpp-gateway) get each dialog as a
message and answer it with a number, unless its `dialogs` channel is
switched off (`xmpp disable dialogs`; see "Dialogs" there).

Answering by rule is for an [event handler](#dialogs): its log lines
say `handler` where yours say `control`. Not there: the other things a
script can pop up (`llLoadURL`, `llMapDestination`).

### Event handlers

A handler says what the bot does by itself when something happens. It
names an event, a filter, a pause and an action, and is set up with
`handler` commands, usually in the [startup script](#startup-script):

```toml
startup = '''
handler greet event im:avatar
handler greet param message type string
handler greet param message set Hello! Jane Doe looks after this bot.
handler greet filter add $ev.offline == false
handler greet filter add $ev.sender != jane.doe
handler greet pause period 2h
handler greet pause key $ev.sender
handler greet action im $ev.sender $params.message
handler greet enable
'''
```

This handler answers every avatar but Jane Doe that sends the bot an
instant message, once in two hours for each avatar.

| Form | Does |
|---|---|
| `handler NAME event EVENT` | Makes the handler `NAME`, disabled, when there is none, and sets the event it is for |
| `handler NAME action COMMAND...` | Sets what it does: one command, or several, see [Actions](#actions) |
| `handler NAME action`, `handler NAME action -` | Asks for the body a line at a time, or takes it whole, see [Writing a body](#writing-a-body); in the startup script the lines after `handler NAME action` up to `end` are the body |
| `handler NAME param PARAM type TYPE` | Gives it the parameter `PARAM`, a [variable](#variables) of the type `TYPE`, which it reads as `$params.PARAM` |
| `handler NAME param PARAM set VALUE...`, `add VALUE...`, `remove VALUE...`, `clear`, `show`, `delete` | Sets, changes, shows or deletes the parameter, as `global` does a global; see [Variables](#variables). An action may use all but `show`, see [An action that writes](#an-action-that-writes) |
| `handler NAME param` | Lists its parameters: a line for each with its name, its type, and its value or how many elements it holds |
| `handler NAME filter add LEFT == RIGHT`, `handler NAME filter add LEFT != RIGHT` | Adds a test; see [Filters](#filters) |
| `handler NAME filter add LEFT in LIST`, `handler NAME filter add LEFT not in LIST` | Adds a test against a list or a set, `$params.NAME` or `$globals.NAME` (see [Variables](#variables)), or a list the bot keeps; see [Membership tests](#membership-tests) |
| `handler NAME filter add LEFT < RIGHT`, and likewise with `<=`, `>` and `>=` | Adds a test that compares two numbers; see [Comparisons](#comparisons) |
| `handler NAME filter add LEFT contains RIGHT`, and likewise with `starts` and `ends`, each alone or after `not` | Adds a test on a text; see [Tests on text](#tests-on-text). With a list of values on the left, `contains` and `not contains` test its values; see [One of a list's values](#one-of-a-lists-values) |
| `handler NAME filter add LEFT is null`, `LEFT is empty`, `LEFT is TYPE`, and each with `is not` | Adds a test for an absent value, for an empty text or list, or for the sort of a value; see [Tests with is](#tests-with-is) |
| `handler NAME filter expression EXPRESSION...` | Adds tests joined with `and` and `or`, with `not` before a test or a bracket, of which the filter takes the whole as one entry; see [Expressions](#expressions). `filter add` takes one test and no `not` before it |
| `handler NAME filter remove N`, `handler NAME filter clear` | Removes the test or expression `show` gives the number `N`, or all of them |
| `handler NAME pause period DURATION` | How long the handler does not act again after it has acted; `0`, which a new handler has, for no pause |
| `handler NAME pause key VALUE...` | The values that have a pause each; see [Pauses](#pauses) |
| `handler NAME pause start [KEY...]`, `handler NAME pause reset` | Starts a pause by hand, or forgets every pause and says how many were running |
| `handler NAME pause on EVENT [KEY...]` | Makes a handler that starts `NAME`'s pause when `EVENT` fires; see [Dependent handlers](#dependent-handlers) |
| `handler NAME rate period DURATION`, `handler NAME rate limit NUMBER` | How often the handler may act; see [Rate limit](#rate-limit) |
| `handler NAME rate pace DURATION` | For a handler for `state`: at most one `state` event within DURATION, `1s` unless set; see [The avatar's state as an event](#the-avatars-state-as-an-event). For a handler for `timer`: one `timer` event each DURATION, `1s` or longer, and none until it is set; see [Timers](#timers) |
| `handler NAME enable` | Checks the handler and switches it on |
| `handler NAME disable` | Switches it off and keeps everything else: its values, its filter, its pauses |
| `handler NAME delete` | Removes it, and the handlers that depend on it |
| `handler NAME show`, `handler list` | Prints one handler in full, or a line for each: name, event, and whether it is `enabled`, `disabled` or `disabled by its rate limit` |

A name is 1 to 32 letters, digits, `_` and `-`, or two such words joined
by one `:` for a [dependent handler](#dependent-handlers), and not
`list`, `this` or `parent`: in an action, `this` and `parent` name the
handler whose action it is and the one it depends on, and outside an
action they name no handler, so `handler this show` is refused.

`event`, `action`, `filter`, `pause key` and `pause on` change a
disabled handler only: `handler greet disable` first. Events arrive
between two commands, and a handler whose filter has just been cleared
would act on everyone. `param`, `pause period`, `rate period`, `rate
limit` and `rate pace` work on an enabled handler and apply at once, but
for `param PARAM delete` and a `param PARAM type` that changes the type
of a parameter the handler reads (see [Variables](#variables)). `enable`
checks what can be checked without an event: that there is an action,
that every parameter and global it reads exists and, where it is no list
or set, has a value, that every one its action writes exists, that a
handler for `timer` has a pace, that every
field named exists, and that every value has the type its place asks
for, a list or a set on the right of `in` among them. A parameter it does
not read is asked nothing. What does not fit is named, and the handler
stays disabled. In the startup script that is a config error, as with
every setting command.

`handler` commands work whether or not the avatar is connected, no RLV
restriction refuses them, and they do not use up an
[override](#override). Nothing of a handler is saved: a restarted bot has
the handlers its startup script makes. The [XMPP control
contact](#channels) and the Console tab of the [web
interface](#web-interface) take them as they are written here. A shell
would put something of its own in place of `$ev`, so quote it there:

```sh
rslbot ctl handler greet action im '$ev.sender' hello
rslbot ctl handler greet filter add '$ev.sender' != jane.doe
rslbot ctl handler greet show
```

#### Events

| Event | Fires for |
|---|---|
| `im:avatar` | An instant message an avatar sent the bot |
| `im:object` | An instant message a script sent it (`llInstantMessage`) |
| `im:system` | An instant message with neither an avatar nor an object behind it |
| `chat:whisper`, `chat:say`, `chat:shout` | A line of local chat the avatar heard, by its volume: an avatar's, or a script's (`llWhisper`, `llSay`, `llShout`) |
| `chat:region`, `chat:owner`, `chat:direct`, `chat:debug` | A line a script said to the whole region (`llRegionSay`), to its owner (`llOwnerSay`), to the avatar alone (`llRegionSayTo`), or on the debug channel. See [Local chat](#local-chat) |
| `group:chat` | A line of the chat of a group the avatar is in. See [Group chat](#group-chat) |
| `group:notice` | A group notice |
| `sent:im` | An instant message an `im` command sent, whoever gave it: you, an XMPP owner, or a handler |
| `sent:chat` | A line of local chat a `say`, `shout` or `whisper` command said, whoever gave it |
| `sent:group` | A line a `group chat` command said in a group's chat, whoever gave it |
| `moved:tp`, `moved:sit`, `moved:stand` | A command that moves the avatar was handed to the simulator, whoever gave it: you, an XMPP owner, a forced RLV command, the bot itself or a handler. See [Movements and the placement](#movements-and-the-placement) |
| `placement` | The placement mode, or what the bot holds the avatar to, changed. See [Movements and the placement](#movements-and-the-placement) |
| `placed` | The bot, [holding a place](#holding-a-place), found the avatar there: in the held region, and seated as it is to be |
| `request:tp`, `request:tprequest`, `request:friend`, `request:inventory`, `request:group`, `request:script`, `request:experience` | A [request](#permission-requests) began to wait: a teleport offer, an avatar's request to be teleported to the bot, a friendship offer, an inventory offer, an invitation into a group, a script's request for permissions, its request to take part in an experience. See [Requests](#requests) |
| `money:received`, `money:spent`, `money:paid`, `money:failed`, `money:unconfirmed` | A [transaction](#payments) the bot recorded, by its kind: the avatar was paid, it paid and not by `pay`, the bot's payment was confirmed, a transaction failed, the bot's payment was neither confirmed nor refused in time. See [Money](#money) |
| `dialog:buttons`, `dialog:text` | A [script dialog](#script-dialogs) began to wait: a menu of buttons, or a box to type into. See [Dialogs](#dialogs) |
| `dialog_closed:answered`, `dialog_closed:ignored` | A dialog was answered or ignored, by you, an XMPP owner, the page or a handler |
| `session:login`, `session:lost` | The avatar is in a region after a login; a session ended that the bot did not end. See [The avatar and its session](#the-avatar-and-its-session) |
| `region:entered`, `region:left` | The avatar arrived in a region, after a login too; it left one for another |
| `teleport:arrived`, `teleport:failed` | A teleport inside the region finished; a teleport failed |
| `sit:seated`, `sit:stood`, `sit:failed` | The simulator confirmed a sit on an object; the avatar, seated before, stood up; a sit the bot asked for failed |
| `attachment:attached`, `attachment:detached` | An item came on the avatar; an item went from it |
| `attachments_restored` | The outfit is complete after a login, with `missing` and `compared`; once per login, and to a handler enabled after it at its enabling. See [Attachments](#attachments) |
| `friend:begun`, `friend:ended`, `friend:online`, `friend:offline` | An avatar accepted the avatar's offer of friendship; a friend ended the friendship; a friend came online; a friend went offline |
| `avatar:arrived`, `avatar:left` | Another avatar came into the region the avatar is in; another avatar left it. See [Avatars that come and go](#avatars-that-come-and-go) |
| `alert` | The simulator sent a text for the avatar's user to read, such as that the region restarts |
| `state` | The avatar's state changed: its region, its position, how it sits or its seat. A handler is handed it at its pace; see [The avatar's state as an event](#the-avatars-state-as-an-event) |
| `timer` | The handler's pace has passed. Nothing happened: each handler for it is handed its own, and no other handler; see [Timers](#timers) |

`placed` fires once for each time the avatar comes to be in its place:
after a login, after a `persist` or `home` that changed what is held, and
after the bot has brought it back. It does not fire while the avatar
stays there, nor in manual mode. Right after a sit on an object it waits
until the bot knows the seated position, for at most 10 seconds. It
carries nothing but `type` and `time`. This handler tells Jane Doe each
time the avatar is back:

```toml
startup = '''
handler back event placed
handler back action im "Jane Doe" The avatar is back in its place.
handler back enable
'''
```

`im` stands for the three events that start with it, `chat` for the
seven, `group` for `group:chat` and `group:notice`, `sent` for `sent:im`,
`sent:chat` and `sent:group`, `moved` for `moved:tp`, `moved:sit` and
`moved:stand`, `request` for the seven
that start with it, `money` for the five, `dialog` for `dialog:buttons`
and `dialog:text`, and `dialog_closed` for its two, which are no `dialog`
events. `session`, `region`, `teleport`, `sit`, `attachment`, `friend`
and `avatar` each stand for the events that start with them. An `im` event fires for every message the bot records as `im`
or `object` in the [IM log](#chat-and-im-logs), at once, without waiting
for a name. It does not fire for a message RLV `recvim` hides, nor for
what is not recorded there: group chat, which has events of its own,
typing notices, offers, and the
automatic responses of other viewers and bots. The reply RLV viewers send
to a hidden message fires no `sent:im`.

| Field | Type | On | Holds |
|---|---|---|---|
| `type` | `string` | every event | The event's full name, such as `im:avatar` |
| `time` | `time` | every event | When the bot learned of it |
| `sender` | `Sender` | `im`, `chat` | Who sent the message: an `Avatar` on `im:avatar`, an `Object` on `im:object`, a `System` on `im:system`. On a `chat` event, whoever said the line: any of the three, whatever its kind |
| `sender` | `Avatar` | `group` | Who said the line or sent the notice; absent when the message does not give their UUID, as many a notice does not |
| `group` | `Group` | `group` | The group whose chat or notice it is |
| `text` | `string` | `im`, `chat`, `group`, `sent` | The message, the line as it was said, or the notice's text. On `sent:chat`, the line as it went out |
| `subject`, `attachment` | `string` | `group:notice` | The notice's subject, and the name of the item attached to it; each absent for a notice without one |
| `offline` | `bool` | `im`, `group:notice` | `true` for a message or a notice stored while the avatar was offline (`fetch_offline_im`) |
| `sent_at` | `time` | `im`, `group:notice` | When such a message or notice was sent; absent otherwise |
| `to` | `Avatar` | `sent:im` | The recipient |
| `to` | `Group` | `sent:group` | The group the line was said in |
| `channel` | `channel` | `sent:chat` | The channel the line was said on |
| `auto` | `bool` | `sent` | `true` for an automatic response; always `false` on `sent:chat` and `sent:group` |
| `by` | `SentBy` | `sent` | `operator` for a command of yours, `handler` for one of a handler's action |
| `kind`, `amount`, `balance`, `party`, `object`, `text`, `code` | | `money` | See [Money](#money) |
| `number`, `object`, `text`, `channel`, `kind`, `buttons` | | `dialog` | See [Dialogs](#dialogs) |
| `dialog`, `answer`, `by` | | `dialog_closed` | See [Dialogs](#dialogs) |
| `by`, `handler`, `sender`, `to`, `object` | | `moved` | See [Movements and the placement](#movements-and-the-placement) |
| `mode`, `location`, `sit`, `seat` | | `placement` | See [Movements and the placement](#movements-and-the-placement) |
| `region`, `reason`, `object`, `requested`, `item`, `point`, `avatar`, `text` | | `session`, `region`, `teleport`, `sit`, `attachment`, `friend`, `alert` | See [The avatar and its session](#the-avatar-and-its-session) |
| `avatar` | `Avatar` | `avatar` | Another avatar that came or went; see [Avatars that come and go](#avatars-that-come-and-go) |
| `state`, `old` | `AvatarState` | `state` | The avatar's state as it is and as it was; see [The avatar's state as an event](#the-avatars-state-as-an-event) |

A handler for the family `sent` can read both `to` and `channel`: each is
absent on the event that does not carry it. Its `to` is an `Avatar` or a
`Group`, by the event: `$ev.to.kind` is `avatar` or `group`, and
`$ev.to.Avatar` and `$ev.to.Group` narrow it as a member's name narrows a
sender, each absent when `to` is the other. By itself it fits no place
that asks for an `Avatar` or for a `Group`, and no test compares it:
`enable` refuses `handler greet pause start $ev.to` in a handler for
`sent`, and takes it in one for `sent:im`, or as `$ev.to.Avatar`. `party` of a `money` event is the same union on every
one of the five. A
handler for the family `group` reads what only a notice has, `subject`,
`attachment`, `offline` and `sent_at`, as fields that are absent on a
line of chat.

| Type | Fields |
|---|---|
| `Avatar` | `uuid`; `name`, the name as `First Last`, and `display_name`, both [lazy](#lazy-fields) |
| `Object` | `uuid`, absent when the message does not say which object it was; `name`; `owner`, an `Avatar` or a `Group`, lazy: ready when the message names an owner, and otherwise asked of the simulator. Local chat does not say whether a group owns an object, so on a `chat` event the owner is always an `Avatar`: for a group's object, one with the group's UUID, which equals no avatar. `placement`, a `Placement`, `hud`, `worn`, `worn_by` or `in_world`, and `distance`, a `float`, the metres from the avatar, both lazy: where the object is as the simulator has described it (see [Lazy fields](#lazy-fields)); an object without a UUID has neither |
| `Group` | `uuid`; `name`, lazy |
| `System` | `name` |
| `Sender` | One of `Avatar`, `Object` and `System`: `kind` (`avatar`, `object` or `system`), `name`, lazy as an avatar's, `uuid`, and `person`, a `lazy<Avatar?>`: the sender itself, or the avatar that owns the object. A group's object and the grid have no `person`: it is null, and ready |

A field is reached with a path: `$ev.sender.name`, `$ev.sender.owner.uuid`.
A field that only some senders have, such as `owner`, is absent on the
others. A member's name in a path narrows the value to that member:
`$ev.sender.Avatar` is the sender when it is an avatar and absent
otherwise, so `$ev.sender.Avatar.uuid` is the UUID of an avatar only.

#### Values

In a test, a pause key and an action, an argument that is `$ev`,
`$ev.FIELD`, `$params.PARAM`, `$globals.NAME`, `$parent.params.PARAM`,
`$me` or `$me.FIELD` stands for a value. `$params.PARAM` is a parameter
of the handler itself, `$globals.NAME` a global variable (see
[Variables](#variables)), and `$parent.params.PARAM` a parameter of the
handler a handler named `A:B` depends on, `A` (see [Dependent
handlers](#dependent-handlers)); a global is always written out so, and a
parameter and a global of one name are two variables. Nothing follows either but `lower()`,
`count()` and `into<T>()`, and one that is a list or a set stands on the right of `in`
and `not in` and on the left of `in`, `contains` and `is empty`, and is
no value for a command or a pause key; its `count()` is one. A word
that starts with `$"` is a template, a text with values put in, and one
that starts with `$$` and a letter a template kept in a variable (see
[Templates](#templates)). Any other word that starts with `$` and a letter,
with `${`, with `$"` or with `$$` and a letter or a `{`, is refused; `$$5`
and `$$` alone are words. `$friends`,
`$groups`, `$nearby.avatars` and `$nearby.objects` are no values but lists the bot keeps:
they stand on the right of `in` and `not in` and nowhere else, so
`im $friends hello` is refused. What is read of one is a value:
`$friends.ready()` a `bool`, `$friends.count()` an `int`, and
`${friends.find(name, "Jane Doe")}` an `Avatar` (see [Lists the bot
keeps](#lists-the-bot-keeps)). `$grid.avatars` is no value either, but
the grid's directory, of which one avatar at a time is looked up:
`${grid.avatars.by_name("Jane Doe")}` is an `Avatar` (see [The avatars of
the grid](#the-avatars-of-the-grid)).

A value that is a `string` takes `lower()`, which gives the text with
every letter in lower case: `$ev.text.lower()`,
`$ev.sender.display_name.lower()`, `$params.word.lower()`,
`$globals.word.lower()`. It stands
wherever a value does, and nothing follows it but `into<T>()` (see
[Casts](#casts)).

A list of values takes `count()`, which gives how many values it holds,
as an `int`: `$ev.permissions.count()`, `$ev.buttons.count()`,
`$params.seen.count()`, `$globals.guests.count()`,
`$parent.params.seen.count()`. It stands wherever an `int` does, and
nothing follows it but `into<T>()`. See [Counters and counts](#counters-and-counts).

A value that is a `time` takes `zone(ZONE)`, which gives that moment as
the calendar and the clock of the time zone ZONE show it: a `localtime`,
read through its fields as a `Vector` is. `$ev.time.zone(SLT).hour` is the
hour by the time of Second Life. A `localtime` has `year`, `month` (1 to
12), `day` (1 to 31), `hour` (0 to 23), `minute` and `second` (0 to 59),
each an `int`, and `weekday`, a `Weekday`: `mon`, `tue`, `wed`, `thu`,
`fri`, `sat` or `sun`. See [The time of day](#the-time-of-day). `enable` refuses it after
any other type, an `Avatar`, a number, a list of values or a parameter
of such a type among them: `` `$ev.sender.lower()`: `lower()` gives a text
in lower case, and `sender` is an `Avatar`, not a `string` ``. See [Tests on
text](#tests-on-text).

A value may also be written in braces: `${ev.sender}` is `$ev.sender`,
and `im ${ev.sender} ${params.message}` does what `im $ev.sender
$params.message` does, in a test, a pause key and an action, and for a
list the bot keeps (`$ev.sender in ${friends}`). The braces hold the
whole argument: `${ev.text}.lower()` is refused, and is written
`${ev.text.lower()}`. In braces a value may hold blanks and double quotes,
which a command line otherwise splits at and takes away (see [Startup
script](#startup-script)), so a method that takes something between its
brackets can be given it with blanks around it or in quotes:
`${ev.time.zone( "UTC" ).hour}` is `$ev.time.zone(UTC).hour`, and `show`
gives it so. Between the brackets of a method in braces the arguments are
separated by commas; one that starts with `$` is a value, and any other a
word written out, in double quotes or without, a comma between the quotes
being part of it. `zone()` takes one zone, written out, `find()` and
`find_quick()` a field and a value, `by_name()`, `by_uuid()` and
`lookup()` one value, and every other method nothing:
`${ev.time.zone(UTC, SLT)}`, `${ev.text.lower(x)}`,
`${ev.time.zone($params.tz)}` and `${groups.find(name)}` are each refused
with what the method takes. Blanks between the brackets need the braces:
without them `$ev.time.zone( UTC ).hour` is three words. A call that
takes two arguments always needs them: `$groups.find(name,Builders)` is
refused, and is written `${groups.find(name, Builders)}`. `rslbot ctl`
passes its arguments on as the shell gives them, so there a value in
braces goes in single quotes, as a `$` value does:

```
rslbot ctl handler morning filter add '${ev.time.zone( "UTC" ).hour}' == 8
rslbot ctl handler fetch filter add '${nearby.avatars.find(name, $ev.text)}' is not null
```

`show` gives a value without braces where it needs none, and a search
in them, with a comma and a space between the two arguments, the field
bare and a value written out in double quotes:
`${groups.find( "name",Builders )}` is shown as
`${groups.find(name, "Builders")}`.

In a test, a pause key and an action an argument that starts with `${`
is a value, in double quotes or not, and one that is none is refused,
`say ${hello}` among them; a `${` in the middle of a word is a word, and
`say a${b c}` says `a${b c}`. There is no way to write a word that starts
with `${` in a handler's command, as there is none for one that starts
with `$` and a letter.

A value goes into a command as one argument whatever it holds, and is
never read again as text: not split at its spaces, and not read for an
option, a channel or a name. An avatar who sends the bot `--type regular
hello` or a text with quotes and tabs cannot change what the command is;
`im $ev.sender $ev.text` sends that text back as it is.

For the same reason a value has a type, and its type has to be the one
its place takes. `im` takes an `Avatar` and then text:
`im $ev.sender.uuid hello` is refused by `enable`, since a `uuid` is not
an `Avatar`, and so is `im $ev.sender hello` in a handler for `im`, whose
sender may be an object. In a handler for `im:avatar` the sender is an
`Avatar`, and `$ev.sender.person` and `$ev.sender.Avatar` are avatars
under every event. A parameter or a global has its type from the start,
and fits where that type does: one of the type `Avatar` goes to `im`,
handed on by its UUID or, kept by name, as that name, and one of the
type `Vector` is a position for `tp`. A parameter that does not exist is
refused by `enable`, naming `handler NAME param PARAM type`.

`$me` is the bot's own avatar, an `Avatar` like any other: `$me.uuid` is
the UUID the login gave, `$me.name` the name the bot logs in with, as the
config writes it, and `$me.display_name` its display name, once the bot
has looked its own avatar up. The bot knows its avatar from its first
login on and keeps knowing it when a session ends. Beside these,
`$me.state` is where the avatar is and how it sits, and `$me.online`
whether there is a session. A test, a pause key and an action read `$me`,
`$me.state` and `$me.online` as they were when their event arrived. See
[The bot's own avatar](#the-bots-own-avatar).

A value can be absent: the owner of an avatar, `$me` before the first
login, a display name whose lookup failed (see [Lazy
fields](#lazy-fields)). A test that reads an absent value does not hold,
whatever its operator but `is null`, which holds for it and for nothing
else (see [Tests with is](#tests-with-is)), and nothing is logged. An
action or a pause key that reads one gives that firing up, with a line
in the log that names the value; nothing is sent in its place and the
handler stays enabled.

#### Casts

`into<T>()` after a value gives it as a value of the type T, which then
stands wherever a value of that type does: `say Received
$ev.amount.into<string>()` says how much was paid, where `say Received
$ev.amount` is refused, since an `amount` is no text. The casts there are:

| From | Into | Gives |
|---|---|---|
| `int` | `float` | The nearest `float`: exact up to 16777216 |
| `float` | `int` | The whole number towards zero: `25.9` is `25`, `-0.5` is `0` and `-25.9` is `-25` |
| `amount` | `int` | The sum |
| `int` | `amount` | The sum, for 0 to 2147483647 |
| `int`, `float`, `amount`, `uuid`, `duration` | `string` | What `handler NAME show` writes: `-3`, `100.5`, `25`, `250`, a UUID in its 36 characters, `1h30m` |
| `string` | `int`, `float`, `uuid` | The text read as a word written out of that type is read: `21`, `-0.5`; no blank, no `+` before a `float`, no `1e3` |
| `string`, `uuid` | `Avatar` | The avatar of that name or UUID, looked up: see below |
| `string`, `uuid` | `Group` | The group of that name or UUID, looked up: see below |
| `string`, `uuid` | `Object` | The object nearby of that name or UUID, looked up: see below |

A value that does not convert gives null: a text that is no number, an
`int` below 0 or past 2147483647 as an `amount`, a `float` that is no
number or past what an `int` holds. A test on it does not hold, and
nothing is logged; `is null` asks whether it converted. An action or a
pause key that reads it gives that firing up, as for any absent value.
This handler answers a number of 18 or more, and says it back:

```
handler age event im:avatar
handler age filter add ${ev.text.into<int>()} >= 18
handler age action im $ev.sender You said $ev.text.into<int>().into<string>()
handler age enable
```

`21` is answered `You said 21`; `7` and `hello` are not, and `hello`
leaves no line in the log. `$ev.text.into<uuid>() is null` holds for a
message that is no UUID.

* A lazy value is read as `get()` reads it before it is cast:
  `$ev.sender.display_name.into<int>()` has the bot look the names up
  first.
* What follows a cast is what follows its type:
  `$ev.sender.uuid.into<string>().lower()`, and another cast,
  `$ev.amount.into<int>().into<float>()`. A cast follows a field, a
  method, `lower()`, `count()` and a part of a `localtime`:
  `$params.seen.count().into<string>()`.
* A cast follows a `$` value only. After a word written out it is part of
  the word: `say 5.into<string>()` says `5.into<string>()`.
* `enable` refuses a cast the table does not have, naming both types: a
  record (`$ev.sender.into<string>()`), a list or a set, and a type into
  itself, `$ev.amount.into<amount>()`. A T that is no type is refused when
  it is written, and so are `into()` and `into<int>` without its brackets.
* The shell reads `<`, `>` and `(`, so `rslbot ctl` wants a cast in single
  quotes: `rslbot ctl handler thanks action say Received
  '$ev.amount.into<string>()'`.

**`into<Avatar>()`, `into<Group>()` and `into<Object>()` are the casts that wait.**
`into<Avatar>()` is the lookup
`${grid.avatars.lookup(...)}` of the value before it (see [The avatars of
the grid](#the-avatars-of-the-grid)): a text that is a UUID is looked up
by UUID, any other text by name, and a `uuid` by UUID. It gives the
avatar as a lazy field does, so `quick()`, `get()`, `must()` and
`ready()` may follow it, and without a method it is read with `get()`:
the handler waits for the grid's search where the bot does not know the
avatar. This handler sends whoever a message names a message of its own,
and nothing where nobody has the name:

```
handler relay event im:avatar
handler relay action im $ev.text.into<Avatar>().must() "you were asked for"
handler relay enable
```

An avatar that is not found is a lookup that failed, with its line in
the log, and not a value that did not convert: with `must()` the firing
is given up,

```
handler relay: gave up on im:avatar: `$ev.text.into<Avatar>().must()` is absent
```

and `quick()` after the cast asks nothing:
`$ev.text.into<Avatar>().quick() is not null` holds for a name the bot
already knows. A field of the avatar follows the cast, after its method
or without one: `$ev.text.lower().into<Avatar>().must().name`. `show`
gives the cast back as it was written.

`into<Group>()` is the lookup `${grid.groups.lookup(...)}` of the value
before it, as `into<Avatar>()` is of the avatars (see [The groups of the
grid](#the-groups-of-the-grid)), with the same methods after it, and the
fields of a `Group`. A group's name kept in a parameter names the group
of an invitation:

```
handler club event request:group
handler club param name type string
handler club param name set Builders
handler club filter add $ev.group == $params.name.into<Group>()
handler club action accept $ev
```

`$ev.text.into<Group>() in $groups` holds for a message that is the name
of one of the avatar's groups, and `$ev.text.into<Group>().quick() is not
null` for the name of a group the bot has, without asking the grid.

`into<Object>()` is the lookup `${nearby.objects.lookup(...)}` of the
value before it (see [The objects nearby, looked
up](#the-objects-nearby-looked-up)), with the same methods after it and
the fields of an `Object`. It stands as the object of `touch` and `sit`:
this handler sits on the object a message names, by its name or by its
UUID,

```
handler seat event im:avatar
handler seat action sit $ev.text.into<Object>()
handler seat enable
```

and `touch $params.box.into<Object>()` touches the object whose UUID the
parameter `box` holds.

#### Templates

A template is a text with values put in: `$"TEXT"`, a `string` that
stands wherever one does. In TEXT, `${`, a value without its `$`, and `}`
is a value; everything else is text as it is written, blanks and line
ends among it:

```
handler greet action im $ev.sender $"Hello, ${ev.sender.name}!"
```

sends Jane Doe the one message `Hello, Jane Doe!`, where `im $ev.sender
Hello, $ev.sender.name` could not put the `!` against the name. A
template is one argument beside the others, which are joined with single
blanks as always: `im $ev.sender $"Hi, ${ev.sender.name}." how are you`
sends `Hi, Jane Doe. how are you`. In braces it is `${"TEXT"}`, by the
rule every value in braces follows, and `show` gives it as `$"TEXT"`.

* **A value** of a template is a `string`, or a value `into<string>()`
  casts (an `int`, a `float`, an `amount`, a `uuid` or a `duration`), put
  in as that cast gives it: `say $"n is ${params.n}"` says `n is -3`, and
  `$"${friends.count()} friends"` is `12 friends`. A lazy value is read as
  `get()` reads it, so `$"Hello, ${ev.sender.display_name}!"` has the bot
  look the names up first; `quick()`, `must()` and the other methods may
  follow it as anywhere. `enable` refuses any other value, naming its
  type: `$"Hello, ${ev.sender}"` is refused, an `Avatar` being no text,
  and `${ev.sender.name}` puts the name in.
* **A null value** makes the template null: a test on it does not hold but
  `is null`, and an action or a pause key that reads it gives the firing
  up, as for any absent value.
* **Where it stands**: an argument of a command, either side of a test
  (`$ev.text == $"hello ${me.name}"`), a pause key
  (`$"${ev.sender.uuid}/${ev.text}"`), a value an action writes into a
  variable (`handler this param last set $"${ev.sender.name}: ${ev.text}"`)
  and the argument of a method
  (`${grid.avatars.by_name($"${ev.text} Resident")}`). Nothing follows it,
  no method and no cast: `$"Hello".lower()` is refused.
* **Quotes and dollars**: a template goes to the double quote that closes
  it, and inside it `\"` is a double quote and `\\` a backslash, as
  between any double quotes: `say $"she said \"${ev.text}\" and left"`.
  A `$` that no `{` follows is text, so `say $"costs $${params.n}, or L$5
  for you"` says `costs $5, or L$5 for you`, and `\$` is a `$` that starts
  no value: `say $"write \${ev.text} for the text"` says `write ${ev.text}
  for the text`. A value with a quoted argument has its quotes written
  `\"`: `$"Her UUID is ${grid.avatars.by_name(\"Jane Doe\").uuid}"`. A
  backslash right before a value cannot be written: put a blank between
  them.
* **Not read again**: what a value puts in is text. A message that holds
  `${me.name}` is sent back as it is by `say $"${ev.text}"`.
* **Refused when the command is run**: a template that is not closed, a
  `${` without its `}`, braces around no value (`${5}`), anything after
  the closing quote, and a value that is a template or holds one.

A text between double quotes without the `$` is text and is never
touched: `im $ev.sender "Hello, ${ev.sender.name}!"` sends `Hello,
${ev.sender.name}!` as it is written.

**A template kept in a variable** is written `$$params.NAME`,
`$$globals.NAME` or `$$parent.params.NAME`, or in braces `${$params.NAME}`:
the text the variable holds is read as the TEXT of a template each time
the value is read, so the operator changes the message without touching
the action. The variable is a `string`:

```
handler greet param message_template type string
handler greet param message_template set "Hello, ${ev.sender.name}!"
handler greet action im $ev.sender $$params.message_template
handler greet enable
```

answers Jane Doe `Hello, Jane Doe!`, and after

```
handler greet param message_template set "Bye, ${ev.sender.name}."
```

the next message is answered `Bye, Jane Doe.`, the action as it was. In
the text a variable holds, a value's quoted argument has plain quotes,
and `\$` is still a `$` as text. `$params.message_template`, with one `$`,
sends the text as it is held.

`enable` refuses a kept template whose variable is no `string`, and reads
the text the variable holds then as a written template would be read: a
text that would be refused is refused, naming the variable. A variable
without a value passes. A text that is changed later and does not read is
found when a firing reads it: the template is null, the firing is given
up, and the log says why, once for the firing:

```
handler greet: `$$params.message_template` holds `Hello, ${ev.sendr.name}`, which does not read as a template: `$ev.sendr.name`: an `im:avatar` event has no field `sendr`
handler greet: gave up on im:avatar: `$$params.message_template` is absent
```

The handler stays enabled, and the next text that reads is used.

Only a variable is a kept template: `$$ev.text` and `$$me.name` are
refused, and so is a template inside one. The text of an event is
somebody else's, and read as a template it would let whoever wrote it
read the handler's variables and start lookups. **Do not copy the text of
an event into a variable that is read as a template**: an action such as
`handler this param message_template set $ev.text` hands that text to
whoever writes to the avatar.

A shell reads `$"..."` and `${...}` itself, so `rslbot ctl` wants a
template in single quotes, as a `$` value:

```
rslbot ctl handler greet action im '$ev.sender' '$"Hello, ${ev.sender.name}!"'
```

#### Lazy fields

Some fields hold what the grid may not have said yet when an event
arrives. They are lazy, `lazy<T>` in [`docs/objects.md`](docs/objects.md):
ready where the message carries the value or the bot has learned it
before, and otherwise looked up when a handler reads them.

| Field | Looked up |
|---|---|
| `name` and `display_name` of an `Avatar` | By the avatar's UUID, with the names the message log looks up |
| `name` of a `Group` | By the group's profile |
| `name` of an `Experience` | By the service that names experiences |
| `owner` of an `Object` | By asking the simulator who owns the object; an object without a UUID has none |
| `placement` and `distance` of an `Object` | By what the simulator has described of the object: the [object scan](#scanning-for-objects) of the region is started where it has not been, and the lookup fails once the surroundings have settled without the object. Ready on an element of [`$nearby.objects`](#lists-the-bot-keeps); an object without a UUID has neither |
| `name` and `person` of a `Sender` | As the member's `name`, and as the object's `owner`; `person` is ready with null for a group's object and the grid |

A [lookup of the grid](#the-avatars-of-the-grid),
`${grid.avatars.by_name($ev.text)}`, and a cast into an avatar,
`$ev.text.into<Avatar>()`, are read as a lazy field is, an `Avatar` the
bot has or looks up by its name or its UUID.

An avatar's message carries its `name`, and chat the owner of an object;
a `request` waits for the owner and the owner's name before it fires, and
what did not come counts as a lookup that failed. An instant message of
an object that names no owner leaves `owner` and `person` to be asked.

A lazy field takes one of four methods, written after it with `()`:

* `quick()` gives the value where the bot has it, and an absent value
  otherwise. It never waits and never asks the grid.
* `get()` looks the value up where the bot does not have it, and waits; it
  gives an absent value where the lookup fails.
* `must()` does as `get()`, and where it cannot give the value the firing
  is given up, or the filter turns the event away, with a line in the log.
* `ready()` gives a `bool`: `true` exactly where the field is ready. That
  is where `quick()` gives a value, and for `$ev.sender.person` also
  where the bot knows there is no person: a group's object and the grid.
  A lookup that fails or runs out of time leaves it `false`.

`lower()`, the method of a text, follows a lazy field whose value is a
`string`, and the methods above: `$ev.sender.display_name.lower()` reads
the name as `get()` does and waits for it,
`$ev.sender.display_name.quick().lower()` takes it as it is, and
`must().lower()` gives the firing up where `must()` does. It does not
follow `ready()`, which gives a `bool`.

`$ev.sender.person` is a `lazy<Avatar?>`: null, and ready, for a group's
object and the grid, so that `quick()`, `get()` and `must()` give null
for them without a lookup, and `$ev.sender.person.must() is null` holds
for a group's object. `must()` turns an event away only where the owner
of the object is not known and its lookup fails, or there is none.

**A lazy field read without a method is read with `get()`**: in a test, a
pause key and an action, and where a path goes on through it, so that
`$ev.sender.owner.name` asks the simulator for the owner and then the
grid for the owner's name. `$ev.sender.owner.quick().name` takes the
owner as it is and looks up its name. A method stands after a lazy
field, a [list the bot keeps](#lists-the-bot-keeps), a [lookup of the
grid](#the-avatars-of-the-grid) and a cast into an avatar only: `enable`
refuses `$ev.text.get()` and a field after `ready()`, and `filter add`
refuses a name before `()` that is no method: `` `$ev.sender.display_name.fetch()`: `fetch()` is
no method; the methods are `quick()`, `get()`, `must()` and `ready()` of a
lazy field, `lower()` of a text, `count()` of a list or a set, `find()`
and `find_quick()` of a list the bot keeps, `scan()` of `$nearby.objects`,
`by_name()`, `by_uuid()` and `lookup()` of `$grid.avatars` and
`$grid.groups`, `zone(ZONE)` of a `time`, and `into<T>()` of a value ``. `show` gives a path back as it was written.

This handler greets an avatar by its display name, waiting for the name
where the bot has not looked the avatar up:

```
handler greet event im:avatar
handler greet action im $ev.sender $ev.sender.display_name.must()
handler greet enable
```

Where the grid does not give the name, nothing is sent and the log says:

```
handler greet: acting on im:avatar
handler greet: gave up on im:avatar: `$ev.sender.display_name.must()` is absent
```

**A lookup has 5 seconds.** One the grid answers with an error or with
nothing, one it does not answer within 5 seconds, and one made without a
session have failed: the value reads as absent. For `get()`, and for a
field read without a method, the log says so, once for each handler that
waited for it; `quick()` writes nothing:

```
handler greet: lookup of `$ev.sender.display_name` failed: the grid did not answer within 5s
```

A value is looked up once for an event: every handler it is handed and
every later command of an action read what the lookup gave, without a
wait, and a lookup that failed is not made again for it. A later event
may find the value ready, as the bot keeps what the grid told it.

**A filter waits for its lookups.** Its entries are read in their order,
and the parts of an expression from left to right, and no further than
the outcome is known, so a lookup behind a test that no longer matters is
not made: `$ev.sender in $params.boxes or $ev.sender.person in $params.trusted` asks
nothing for an object in `boxes`. An avatar compared with one written by
name, on the right of `==` and `!=` or in a list that holds one by name,
has its `name` looked up where no element was equal by UUID. A handler's
events are filtered in the order they arrived: one that waits holds back
that handler's later events, and no other handler's. An event turned away
after a wait is turned away as any other, but where `must()` turned it
away:

```
handler greet: turned away im:avatar: `$ev.sender.display_name.must()` is absent
```

To keep a filter instant, read the field with `quick()`. This one holds
only where the bot already knows the display name, and is not `JD`; it
never waits and writes nothing. Write it so for a handler of local chat,
which hears every stranger nearby:

```
handler greet filter add $ev.sender.display_name.quick() != JD
```

#### Filters

A handler acts on an event only when every test of its filter holds, and
on every event it is handed when it has none. A test has a value on its
left, an operator, and a value or a word on its right:

| Operator | Left | Right | Holds when |
|---|---|---|---|
| `==`, `!=` | A value that can be compared, see below | A value of the same type, or a word, read as that type | The two are equal; with `!=`, when they are not |
| `in`, `not in` | A value, or a list of values | A list | The value is in the list, or is not; see [Membership tests](#membership-tests) |
| `<`, `<=`, `>`, `>=` | An `int`, an `amount`, a `channel`, a `duration` or a `time` | A value of the same type, or a word, read as that type | The left side is smaller, not greater, greater, or not smaller; see [Comparisons](#comparisons) |
| `contains`, `starts`, `ends` | A `string` | A `string`, or a word, taken as it is | The text on the right is in the one on the left, at its start, or at its end; see [Tests on text](#tests-on-text) |
| `not contains`, `not starts`, `not ends` | A `string` | The same | It is not |
| `contains`, `not contains` | A list of values, such as `$ev.buttons` | A value of the type of its values, or a word, read as that type | One of the values is the right side; with `not`, none is. See [One of a list's values](#one-of-a-lists-values) |
| `is`, `is not` | Any value | `null`, or one of the types `Avatar`, `Object`, `System` and `Group`, written out | The value is absent, or of that type; with `is not`, it is there, or of another type. See [Tests with is](#tests-with-is) |

The simplest test is one comparison with `==` or `!=`:

```
handler greet filter add $ev.offline == false
handler greet filter add $ev.sender != jane.doe
handler greet filter add $ev.sender.person == "Jane Doe"
handler greet filter add $ev.text == $params.word
handler greet:pause filter add $ev.by == operator
```

* The left side is a value: a `string`, an `int`, a `bool`, a `uuid`, a
  `duration`, a `time`, a `channel`, one of the kinds (`$ev.sender.kind`,
  `$ev.by`), an `Avatar`, an `Object` or a `Group`.
* The right side is a value of the same type, or a word, which is read as
  the left side's type: `false` as a `bool`, `operator` as a `SentBy`. An
  avatar is written as a UUID or a name (`"Jane Doe"`, `jane.doe`, one
  word for the last name `Resident`), an object and a group as a UUID. A
  `time` has no written form.
* Text is compared letter for letter; `$ev.text.lower() == "come home"`
  holds whatever the capitals (see [Tests on text](#tests-on-text)). An
  avatar, an object and a group are compared by UUID; an avatar written by name by the name the event
  carries, in any letter case. An object without a UUID equals nothing.
* A `Sender` is not compared with a word: `$ev.sender == "Jane Doe"` in a
  handler for `im` is refused by `enable`. `$ev.sender.Avatar` is Jane Doe
  herself and no object of hers; `$ev.sender.person` is Jane Doe and
  everything she owns.
* A `Sender`, and the owner of an object, is compared with a value that is
  one of the things it can be: `$ev.sender != $me` holds for every avatar
  but the bot's own and for every object, and `$ev.sender.owner == $me`
  for an object the bot's avatar owns and for none a group owns. Only that
  way round: `$me == $ev.sender` is refused.
* An avatar's instant message carries its name. An object's message does
  not carry its owner's, and an `im` to a UUID not the recipient's: where
  the bot has not looked the avatar up before, a test of
  `$ev.sender.person` or `$ev.to` against a name waits for the name to be
  looked up (see [Lazy fields](#lazy-fields)), and does not hold,
  whatever its operator, where the lookup fails. A UUID on the right is
  decided at once.

`show` numbers the tests, and the expressions among them (see
[Expressions](#expressions)), and `filter remove N` takes the number.

#### Comparisons

`<`, `<=`, `>` and `>=` compare two values of one type that has an order:
an `int`, a `float`, an `amount`, a `channel`, a `duration` or a `time`.
Of two numbers the lesser
is the smaller, of two spans the shorter, of two moments the earlier.

```
handler club filter add $ev.fee > 100
handler club filter add $ev.fee <= $params.limit
handler late filter add $ev.sent_at < $ev.time
handler late filter add $params.wait >= 2m
handler high filter add $me.state.position.z > 100
```

* The right side is a value of the left side's type, or a word, which is
  read as that type: `100` as an `amount` beside `$ev.fee`, `2m` as a
  `duration`. A `time` has no written form, so it is compared with another
  `time` only: `$ev.sent_at < $ev.time` holds for a message that was
  stored before the bot was handed it.
* The two sides have one type. An `int` is not compared with an `amount`:
  a parameter that is to stand beside `$ev.fee` has the type `amount`. A
  `channel` is written in digits, with `-` in front of a negative one, and
  is no type of a variable: a test writes the number out, as in
  `$ev.channel > 0`.
* A `float` is a number that may have a fraction, such as a coordinate of
  `$me.state.position`. It is written in digits, with `-` in front of a
  negative one and a `.` before its fraction: `25`, `-0.5`, `100.5`; not
  `1e3`, `.5`, `5.` or `+1`. An `int` is no `float`: a parameter that is
  to stand beside a height has the type `float`, and
  `$me.state.position.z > $params.floor` with `floor` an `int` is refused
  with `` `$me.state.position.z` is a `float` and `$params.floor` an `int`;
  the two sides of a test have one type ``.
* **Two `float`s are compared exactly**, with no margin: `$me.state.position.z
  == 25` holds at a height of 25 and not at 25.004, and a position the
  simulator sends is rarely a round number. Compare a position with `<`
  and `>`.
* Nothing else has an order: `$ev.text < b` is refused by `enable`, and so
  is a comparison of a `bool`, a `uuid`, a kind or an avatar.
* A comparison with an absent value does not hold: `$ev.fee >= 0` in a
  handler for `request` holds for an invitation into a group and for no
  other request, since no other has a fee.

This handler declines every invitation into a group that costs more than
L$100 to join, and leaves the others waiting:

```toml
startup = '''
handler club event request:group
handler club param limit type amount
handler club param limit set 100
handler club filter add $ev.fee > $params.limit
handler club action decline $ev
handler club enable
'''
```

#### Tests on text

`contains`, `starts` and `ends` test whether the text on the right is in
the text on the left, at its start, or at its end. With `not` in front a
test holds when it is not.

```
handler help filter add $ev.text starts "!help"
handler help filter add $ev.text contains home
handler help filter add $ev.text ends "?"
handler help filter add $ev.text not starts "!"
handler help filter add $ev.sender.name starts "Jane "
```

* Both sides are a `string`: a value, or on the right a word, which is
  taken as it is. A name is text through its field: `$ev.sender.name
  starts "Jane "`, and not `$ev.sender starts Jane`, which `enable`
  refuses.
* Text is compared letter for letter: `$ev.text contains Help` does not
  hold for `help me`. To disregard capitals, write the text with `lower()`.
* Every text contains the empty text, so `filter add` refuses one written
  on the right: `$ev.text contains ""`. A value on the right that is empty
  when the event arrives, such as a parameter set to `""`, holds under
  none of the six.
* With an absent text on either side a test does not hold, with `not` or
  without: `$ev.sender.display_name not contains x` does not hold for an
  avatar whose display name the grid did not give.

**A test on text chooses among messages, not among senders.** Anyone who
can send the avatar an instant message can write `!help`, and a handler
whose only test is on `$ev.text` acts for all of them. Put a test on the
sender beside it:

```toml
startup = '''
handler help event im:avatar
# Those who may ask.
handler help param trusted type set<Avatar>
handler help param trusted add "Jane Doe"
handler help filter add $ev.text starts "!help"
handler help filter add $ev.sender in $params.trusted
handler help action im $ev.sender Commands: !help
handler help enable
'''
```

This handler answers Jane Doe's `!help me`, and neither her `hi` nor John
Roe's `!help`.

**`lower()` compares text whatever its capitals.** It gives a text with
every letter in lower case, Cyrillic and Greek among them, and an absent
text stays absent:

```
handler help filter add $ev.text.lower() starts "!help"
handler home filter add $ev.text.lower() == "come home"
handler away filter add $ev.to.region.lower() == $params.home.lower()
handler echo action im $ev.sender $ev.text.lower()
```

The first holds for `!help me`, `!Help` and `!HELP ME`, and not for
`please !help`. `echo` answers `Hello THERE` with `hello there`.

* A word written against a text in lower case has to be in lower case:
  with a capital the test could never hold, and `enable` refuses it for
  `==`, `!=`, `contains`, `starts` and `ends`, with `not` or without:
  `` `$ev.text.lower()` is in lower case, so it never has `Help`: write
  `help` ``.
* A value on the right is read as it is. With the parameter `word` set to
  `Help`, `$ev.text.lower() contains $params.word` holds for no message,
  and `enable` cannot see it; write `$params.word.lower()`, as a
  parameter takes `lower()` itself.
* A list on the right of `in` is read as it is too, and has no
  `lower()`: keep a list that a text in lower case is tested against in
  lower case yourself (see [Membership tests](#membership-tests)).

#### The bot's own avatar

`$me` is the avatar the bot logs in: an `Avatar`, with `$me.uuid`,
`$me.name` and `$me.display_name`. It stands wherever a value may: in a
test, in a pause key, and in an action.

```toml
startup = '''
handler mine event request:script
handler mine filter add $ev.sender.person == $me
handler mine action accept $ev
handler mine enable
handler who event im:avatar
handler who filter add $ev.sender != $me
handler who pause period 1h
handler who pause key $ev.sender
handler who action im $ev.sender $me.name is a bot.
handler who enable
'''
```

`mine` grants the scripts in the bot's own objects what they ask for, and
leaves the scripts in everyone else's waiting. `who` tells every avatar
that writes to the bot what it is, once an hour, and never the bot
itself.

* `$me` is compared by UUID, as every avatar is. `$me.name` is the name as
  the config writes it, which may differ in letter case from the one the
  grid gives; only a test on the text of the name sees that.
* The bot learns its UUID from its first login. Until then `$me` is
  absent: a test that reads it does not hold, and an action that reads it
  gives its firing up. `enable` does not need it, so the startup script
  can set such handlers up before the first login. A session that ends
  leaves `$me` as it is.

`$me.state` is the state of the avatar, an `AvatarState` with five
fields:

| Field | Type | |
|---|---|---|
| `region` | `string` | The name of the region it is in, as the simulator gives it |
| `position` | `Vector`, optional | Where it is in the region: `x`, `y` and `z`, each a `float`, metres east, north and up. Absent while it sits on an object the simulator has not placed yet |
| `raw` | `Vector`, optional | The position as the simulator last reported it: relative to the seat while the avatar sits on an object |
| `sitting` | `Sitting` | `object`, `ground` or `none` |
| `seat` | `Object`, optional | What it sits on, while `sitting` is `object` |

`$me.online` is a `bool`: `true` while there is a session, `false` while
there is none, and never absent, not before the first login either.

```toml
startup = '''
handler home event im:avatar
handler home filter add $me.state.region == "Blue Lagoon"
handler home filter add $me.state.sitting == none
handler home action im $ev.sender $me.state.region
handler home enable
handler high event im:avatar
handler high param floor type float
handler high param floor set 100
handler high filter add $me.state.position.z > $params.floor
handler high action im $ev.sender above the floor
handler high enable
'''
```

`home` tells who writes to the bot where it is, while it stands in `Blue
Lagoon`, and `high` answers only above a height of 100 metres.

* `$me.state` is absent while there is no session, and while the avatar is
  on its way out of a region: during a teleport, one inside the region
  among them, and during a logout. `$me.online` is `true` then. So a
  handler for `region:left` finds `$me.state is null`, and one that tests
  `$me.state.region` acts only where its action can be carried out.
* Both are read as the event arrived, as `$me` is: an action that sleeps
  and then sends `$me.state.region` sends the region the avatar was in
  when the message came, wherever it is by then. An action that wants the
  state after its own `tp` cannot have it; a handler for
  `teleport:arrived`, `region:entered` or
  [`state`](#the-avatars-state-as-an-event) can.
* A state and a position are read through their fields. Neither is
  compared as a whole or stands in a pause key:
  `$me.state.position == $me.state.raw` is refused naming `Vector`, and
  `pause key $me.state` naming `AvatarState`, where `pause key
  $me.state.region` is taken. `is null` and `is not null` test either. A
  position is the place of a `tp` in an action, see [Movement in an
  action](#movement-in-an-action), and fits no other argument: `sit
  $ev.old.position` is refused naming `Vector` and `Object`. A state fits
  none.
* A `float` stands in a test, in a pause key and as a coordinate of a
  `tp` in an action, and fits no other argument of a command: `im
  $ev.sender $me.state.position.z` is refused naming `float` and
  `string`.
* `$me.state.seat` is an `Object` as any other: `touch $me.state.seat`
  clicks it, and a firing while the avatar stands is given up, since there
  is no seat. Its `owner` is lazy and looked up by the seat's UUID, so
  `$me.state.seat.owner == $ev.sender` waits for the lookup, and
  `$me.state.seat.owner.quick() == $ev.sender` waits for nothing.
* `state` and `online` are read of `$me` only. Of another avatar they are
  refused by `enable`: `$ev.sender.state.region` with `` `$ev.sender.state.region`:
  an `Avatar` has no field `state`; of the avatars only `$me` has `state`
  and `online` ``. Beside them `$me` has the fields of an `Avatar` and no
  others.
* `$me.state.region` is compared letter for letter, while the grid takes a
  region's name without regard to case: write it as `status` shows it, or
  compare `$me.state.region.lower()` with a name in lower case.

#### Membership tests

`in` and `not in` test a value against a list or a set: a
[variable](#variables) that is one, a parameter of the handler written
`$params.NAME`, a global written `$globals.NAME` or a parameter of the
handler depended on written `$parent.params.NAME`, or one of the four
lists the bot keeps itself, `$friends` (the avatar's friends), `$groups`
(the groups the avatar is in), `$nearby.avatars` (the other avatars in
the avatar's region) and `$nearby.objects` (the objects around the
avatar). A bare name is refused there, naming both ways to
write it.

```
handler tp filter add $ev.sender in $params.trusted
handler tp filter add $ev.sender not in $globals.banned
handler scripts filter add $ev.sender.person in $params.trusted
handler scripts filter add $ev.permissions in $params.harmless
handler tp filter add $ev.sender in $friends
handler deeded filter add $ev.sender.owner in $groups
handler clubs filter add $ev.group not in $groups
handler here filter add $ev.sender in $nearby.avatars
```

A list is read as it is, so one that a text in lower case is tested
against is kept in lower case. Where the parameter `words`, of the type
`set<string>`, holds `help`, this test holds for `HELP`:

```
handler help filter add $ev.text.lower() in $params.words
```

| Left | Right | `in` holds when | `not in` holds when |
|---|---|---|---|
| A value of the type of the list's elements: an `Avatar` for a `set<Avatar>`, for `$friends` and for `$nearby.avatars`, a `Group` for `$groups`, an `Object` for `$nearby.objects`, `$ev.kind` for a `set<RequestKind>` | The list | The value equals one of its elements | It equals none of them |
| A value that is one of several types, the list's type among them: a `Sender` (`$ev.sender` in a handler for `request`) or the owner of an object (`$ev.sender.owner`) | The list | The value is of the list's type and equals an element | It equals none: an object is in no list of avatars |
| A list of values: `$ev.kinds`, `$ev.permissions`, `$ev.granted`, or a variable that is a list or a set | A list or a set of its type, such as a `set<RequestKind>` | Every one of them is in the list | None of them is in the list |

* Membership is the equality of `==`: nothing stands for anything else.
  `$ev.sender in $params.trusted` is the avatar itself and no object of
  it; `$ev.sender.person in $params.trusted` is the avatar and everything
  it owns.
* With a list of values on the left, `not in` is not the opposite of `in`:
  for a script that asks to animate the avatar and to attach, neither
  `$ev.permissions in $params.dangerous` nor `$ev.permissions not in
  $params.dangerous` holds when `dangerous` holds `attach`. A list that holds no value, such
  as `$ev.granted` while RLV is off, passes both.
* `enable` refuses a test whose variable does not exist, whose variable
  is neither a list nor a set, or whose left side is of another type than
  its elements. A list of values is read by these two operators, by
  `contains` and `not contains` and by `is empty` only: `$ev.kinds ==
  anim` is refused.
* `$friends`, `$groups`, `$nearby.avatars` and `$nearby.objects` are compared by UUID, and
  read as they are when the test is read. `global` and `param` cannot
  make, change or show them.

A membership test may be undecided, and then it does not hold, whether it
says `in` or `not in`; the handler does not act and nothing is logged but
the line of a lookup that failed:

* The left side is absent: `$ev.sender.person` of an object whose owner
  the grid has not confirmed. `is null` lets such a value through: see
  [Tests with is](#tests-with-is).
* The list is one the bot keeps, read with `quick()` while it is not
  ready: `$groups` from a login until the grid has listed the avatar's
  groups, `$nearby.avatars` from an arrival until the simulator has listed
  the region's avatars and while RLV hides it, `$nearby.objects` until a
  handler has looked it up in the region, and all four while the avatar is
  not connected. Read with `get()` or without a method, it is
  undecided only where it did not come (see [Lists the bot
  keeps](#lists-the-bot-keeps)).
* The list holds an avatar by name, the left side equals no element, and
  the lookup of the name of the avatar on the left has failed. With
  `John Roe` in the parameter `banned` of `others`,

  ```
  handler others filter add $ev.sender.person not in $params.banned
  ```

  waits for the name of the owner of an object that the bot knows by UUID
  only, and does not hold where the grid does not give it: the bot cannot
  tell that the owner is not John Roe. The log has the line of the failed
  lookup. List a UUID where that matters; a UUID is decided at once, and
  a list of UUIDs makes no lookup.

#### Lists the bot keeps

`$friends`, `$groups`, `$nearby.avatars` and `$nearby.objects` are lazy,
as a [lazy field](#lazy-fields) is: a list the bot has, can wait for, or
cannot get.
`$friends` is ready whenever the avatar is connected, from the login on.
`$groups` is ready once the grid has listed the avatar's groups since the
login, which it does by itself a moment after it. `$nearby.avatars` is
ready once the simulator has listed the avatars of the region the avatar
is in (see below), and `$nearby.objects` once a handler has looked it up
in that region (see "The objects nearby" below). None is ready while the
avatar is not connected. The bot asks the grid nothing for the first
three: `$groups` and `$nearby.avatars` wait for the list the grid sends.

On the right of `in` and `not in`, a list the bot keeps takes one of
three methods:

* `quick()` reads the list as it is. Where it is not ready, the test does
  not hold, whatever its operator; it never waits and writes nothing.
* `get()` waits for the list where it is not ready, up to the 5 seconds
  every lookup has, and then reads it.
* `must()` does as `get()`, and turns the event away where the list does
  not come.

**A list written without a method is read with `get()`.** This handler

```
handler clubs filter add $ev.group not in $groups
```

acts on an invitation that the grid delivers at a login, before it has
listed the avatar's groups, once the list has come and the group is not
in it. Its later events wait behind it, as behind any lookup; no other
handler's do. A test whose left side is absent waits for nothing, and
neither does one an expression no longer needs: `$ev.group in $params.clubs or
$ev.group in $groups` asks nothing for a group in `clubs`. A test on a
list that is ready is decided as the event arrives.

Where the list does not come within 5 seconds, the test does not hold and
the log says so; with `must()` the event is turned away:

```
handler clubs: lookup of `$groups` failed: the grid did not answer within 5s
handler clubs: turned away request:group: `$groups.must()` is absent
```

A list is looked up once for an event: a lookup that failed is not made
again for it, and the next event finds the list ready once the grid has
listed it. Without a session the lookup fails at once, and the line ends
in `there is no session`. To keep a test instant, as it was before lists
were lazy, write `.quick()`:

```
handler clubs filter add $ev.group not in $groups.quick()
```

`$friends.ready()`, `$groups.ready()` and `$nearby.avatars.ready()` are
values of the type `bool`, `true` where the list was ready as the event
arrived, and stand wherever
a `bool` may: in a test, a pause key and an action. They never wait.
`$groups.ready() == false` says that the event came before the list, and
holds for it also in a filter that is read after the list has come:

```
handler clubs filter add $groups.ready() == true
```

**How many.** `count()` after a list the bot keeps gives how many it
holds, as an `int` (see [Counters and counts](#counters-and-counts)):
`$friends.count()`, `$groups.count()`, `$nearby.avatars.count()`. The
list is read as on the right of `in`: without a method and with `get()`
the count waits for a list that is not ready, up to 5 seconds, and with
`must()` the event is turned away where it does not come. After
`quick()` it waits for nothing, and is null where the list is not ready.
A count is of the list as the bot knows it when the value is read: an
action that counts after a `sleep` counts who is there then. This
handler answers nobody while ten other avatars are in the region:

```
handler busy event im:avatar
handler busy filter add $nearby.avatars.count() >= 10
handler busy action im $ev.sender "not now"
handler busy enable
```

and this one tells the sender how many there are, as a text:

```
handler here action im $ev.sender $nearby.avatars.count().into<string>() here
```

A count of a list that does not come is null, so a test on it does not
hold, with the line of the failed lookup; `$groups.quick().count() >= 0`
does not hold before the grid has listed the groups.

**Finding one.** `find(FIELD, VALUE)` after a list the bot keeps gives
its first element whose field FIELD equals VALUE, as `==` compares the
two, and null where there is none. An element of `$friends` and of
`$nearby.avatars` is an `Avatar`, with `uuid`, `name` and
`display_name`; one of `$groups` is a `Group`, with `uuid` and `name`.
A search is written in braces (see [Values](#values)), FIELD written out
and VALUE a word or a `$` value of the field's type. This handler sends
the avatar named in a message a word, where that avatar is in the
region:

```
handler fetch event im:avatar
handler fetch filter add ${nearby.avatars.find(name, $ev.text)} is not null
handler fetch action im ${nearby.avatars.find(name, $ev.text)} "you are wanted"
handler fetch enable
```

The list is read as for `count()`: without a method and with `get()` it
is waited for, with `must()` the event is turned away where it does not
come, and after `quick()` the search is null where it is not ready. The
value is read first, a lazy one as `get()` reads it, and a null value
gives null without waiting for the list. `name` and `display_name` are
lazy: `find()` by one of them has the bot ask the grid for the names it
lacks of every element, once for the event, and searches when they have
come. Where some do not come within 5 seconds the search is made with
the names the bot has, and the log has the line of the failed lookup:

```
handler fetch: lookup of `${nearby.avatars.find(name, $ev.text)}` failed: the grid did not answer within 5s
```

`find_quick(FIELD, VALUE)` asks for no names: an element whose names the
bot does not have does not match. It still waits for the list as `find()`
does, but for `$nearby.objects`, whose lookup starts the object scan:
there it reads the list as `quick()` does (see "The objects nearby"). A search by `uuid`, and one of `$groups`, whose names come with
the list, asks the grid for nothing either way. The comparison is letter
for letter: `jane doe` finds no `Jane Doe`. Where several elements
match, the first is the one with the lowest UUID, the same for as long as
the list holds it. What follows the search is what follows a value of
the element's type: `${groups.find(name, "Builders").uuid.into<string>()}`
is the group's UUID as a text, and `${friends.find(name,
$ev.text).display_name.get()}` looks the display name up where the bot
does not have it. A search is of the list as the bot knows it when the
value is read. It is refused after anything but a list the bot keeps,
`$ev.buttons`, `$ev.sender` and a variable among them; a list you made
is searched with `in`.

**Where such a list stands.** A list the bot keeps stands on the right
of `in` and `not in`, and on the left of `is empty` and `is not empty`
(see [Tests with is](#tests-with-is)), with the same three methods in
both places. `filter add` refuses `ready()` on the right of `in` and `not
in`, since it gives a `bool`, any other name before `()`, a method after
a list you made, and anything after the method; `count()` there is
refused too, since a count is no list. A list the bot keeps is no value
otherwise: `im $friends.get() hello`, `$friends.quick() is null` and
`$nearby.avatars == $me` are refused. What is read of it is:
`ready()`, a `bool`, `count()`, an `int`, and `find()` and `find_quick()`,
an element; an element is no list, so `$ev.sender in ${friends.find(name,
"Jane Doe")}` is refused. `show` gives the list back as it was written: `$groups` as
`$groups`, `$groups.get()` as `$groups.get()`.

**The avatars nearby.** `$nearby.avatars` holds every other avatar in the
region the avatar is in, however far from it: those the simulator lists
for the region and those it has described, which are the avatars `scan
avatars` lists. The bot's own avatar is not in it, and neither is anyone
in another region. This handler answers only those who are in the region:

```
handler here event im:avatar
handler here filter add $ev.sender in $nearby.avatars
handler here action im $ev.sender come over, I am right here
handler here enable
```

and `$ev.sender not in $nearby.avatars` answers those who are not. The
list is ready while the avatar is in a region and not on its way out of
it, once the simulator has listed the region's avatars since the avatar
entered it, which it does by itself about a second after an arrival. A
test right after a login or a teleport waits for that list, up to 5
seconds; nothing is asked of the simulator. What the lookup found is of
one region: after the next arrival the list is waited for again, and
during a teleport `$nearby.avatars.ready()` is `false`. The list is the
simulator's of a moment ago: an avatar that sends a message as it
arrives may not be in it yet, and the bot does not wait for the next
list. `$nearby` has the fields `avatars` and `objects` and no other:
`$nearby` alone and `$nearby.plants` are refused.

While [RLV](#rlv) is on, the list is held to what limits a viewer's radar,
and is hidden whole, never given in part: it is not ready while
`shownearby` is held, and while `shownames`, `shownames_sec` or
`shownametags` hides any avatar in the region (an exception such as
`shownames:UUID` shows that avatar, as in `scan avatars`). Its lookup then
fails at once, neither `in` nor `not in` holds, and the log says which
restriction hides it:

```
handler here: lookup of `$nearby.avatars` failed: RLV hides the avatars nearby (shownearby)
```

An [override](#override) exempts nothing of it, as it exempts nothing a
handler does; `showminimap` does not change it. A handler that is to
write no such line while a restriction hides the list writes `.quick()`
after it, or has a test of its own that lets nothing through then:

```
handler here filter add $nearby.avatars.ready() == true
```

**The objects nearby.** `$nearby.objects` holds the objects the
simulator has described around the avatar, within the distance of the
[object scan](#scanning-for-objects) in the region: the root prims in the
world that `scan` lists without a switch, and the root prims of what the
bot's own avatar wears, its HUDs among them. Nothing another avatar
wears, no child prim and no avatar is in it. An element is an `Object`
with its `uuid`, the `name` the simulator gave (empty where it gave
none), its `owner`, and its `placement` and `distance`, both ready. The
elements are read nearest first, and in the order of their UUIDs where
two are equally far. This handler touches the nearest box of a name:

```
handler tune event im:avatar
handler tune action touch ${nearby.objects.find(name, "Radio box")}
handler tune enable
```

and `$ev.sender in $nearby.objects` holds for a message of an object
nearby. **A first read costs time.** The list is ready once a handler
has looked it up since the avatar entered the region; that lookup starts
the object scan of the region where none runs, asks the simulator for the
names of the objects it lacks them for, and is answered once nothing new
was described for 3 seconds and every object is named, or after 30
seconds with what the bot has then, with a line in the log. A filter
that reads the list first in a region waits so, between 3 and 30 seconds;
it does not wait for the owners' names. After that the list is read at
once, as the simulator describes the objects then, for as long as the
avatar stays in the region; after an arrival it is looked up again, and
during a teleport it is not ready. A lookup made without a session, or
left by a teleport while it waits, has failed. Where a command of an
action reads the list after a `tp`, it is looked up in the new region.
To read what the bot has without starting anything, write `quick()` or
`find_quick()`: `${nearby.objects.find_quick(name, Bench)} is not null`
holds only where the list was looked up in the region, and starts no
scan; `$nearby.objects.get().find_quick(...)` waits for the list as
`find()` does. With
[`scan_distance`](#config) the object scan runs from every arrival, and
only the names are waited for.

A search of the objects takes three fields: `uuid`, `name`, compared
letter for letter with the whole name (`Radio` and `radio box` find no
`Radio box`), and `placement`, one of the four words or a `$` value that
is a `Placement`. `enable` refuses a search by `distance`, by `owner` and
by `claimed_owner`. A name is the one the simulator gave in this stay: an
object renamed since is found by its old name, as `scan` gives it.

**Within a distance.** `scan(DISTANCE)` directly after `$nearby.objects`
stands for the list within DISTANCE metres, and is read and followed as
the list is: `${nearby.objects.scan(96).find(name, "Radio box")}`,
`${nearby.objects.scan(chat).count()} > 0`, `$ev.sender in
${nearby.objects.scan($params.reach).quick()}`. DISTANCE is a whole
number from 1 to 1024, `shout`, `chat` or `whisper` (100, 20 and 10
metres), or a `$` value that is an `int`; with a distance the value is
written in braces. A distance further than the object scan reaches raises
it, as `scan 96` does, once; a nearer one only shortens the list.
`scan()` without a distance is the list. `scan()` after another list, a
second `scan()`, and a field after it are refused.

An object of an event has `placement` and `distance` too, looked up as
[lazy fields](#lazy-fields): `$ev.sender.distance < 10` holds for a
message of an object 5 metres away; for one the simulator has not
described within the scan's distance, as in another region, the lookup
fails and the test does not hold, with the line of the failed lookup.
`$ev.sender.placement == hud` holds for a HUD of the bot's own avatar.
Read so, they start the object scan of the region as a `touch` does;
`$ev.sender.distance.quick()` is null on the object of an event, and
starts nothing. RLV's `camdrawmax` cuts the list to what the avatar sees,
and an owner `shownames` hides is left out of an element.

#### The avatars of the grid

`$grid.avatars` is the grid's directory of avatars. It is no list: the
bot cannot read the avatars of a grid, and looks one up at a time, by
one of three lookups, each with one argument between its brackets and
written in braces:

| Lookup | Its argument | Finds |
|---|---|---|
| `${grid.avatars.by_name(NAME)}` | A `string` | The avatar whose name it is |
| `${grid.avatars.by_uuid(UUID)}` | A `uuid` | The avatar of that UUID, with its names |
| `${grid.avatars.lookup(TEXT)}` | A `string` or a `uuid` | By UUID where the text is one, and by name otherwise |

The argument is written out, in double quotes or without, or is a `$`
value: `${grid.avatars.by_name("Jane Doe")}`,
`${grid.avatars.by_name($ev.text)}`, `${grid.avatars.by_uuid($params.boss)}`.
A lookup gives an `Avatar`, which stands wherever one does. This handler
sends whoever a message names a message of its own:

```
handler relay event im:avatar
handler relay action im ${grid.avatars.by_name($ev.text)} "you were asked for"
handler relay enable
```

`Jane Doe`, `jane.doe` and `JANE DOE` all send it to Jane Doe. A name is
written as `im` takes one: `First Last` or `first.last`, in any case, or
one word, which is the name with the last name `Resident`. A text of
three words or more, or of more than 63 bytes, is no avatar's name: its
lookup fails at once, and the grid is asked nothing.

What is read after the lookup is read as after any `Avatar`:

```
handler relay param boss type uuid
handler relay action im $ev.sender ${grid.avatars.by_uuid($params.boss).name}
```

answers with the name of the avatar `boss` holds.

**A lookup is read as a [lazy field](#lazy-fields) is**, and takes its
four methods, written after the call: `quick()` gives the avatar where the
bot has it and an absent value otherwise, and asks nothing; `get()`
searches where the bot does not have it, and waits; `must()` does as
`get()` and gives the firing up, or turns the event away, where nobody
is found; and `ready()` gives `true` exactly where `quick()` gives the
avatar. A lookup without a method is read with `get()`, as
`${grid.avatars.by_name($ev.text).must().display_name}` reads the display
name of the avatar found, after a search where it needs one.

**The bot searches what it knows first.** By name: the names it
resolved for a command such as `im "Jane Doe" hello`, and the avatars
whose names it learned in the last hour, from their messages and its
lookups, whatever the case. By UUID: the names it has of that avatar, as
for `$ev.sender.name`. Where neither has the avatar, the bot asks the
grid's search, the one `im` uses for a name, and a name found is kept
for the next command and the next lookup. A command and a handler that
want one name at once make one search.

**An avatar that is not found is a lookup that failed**, as for any lazy
field: nobody of that name, a UUID that is no avatar's, a search the grid
does not answer within 5 seconds, and a lookup without a session. The
value is absent, `is null` holds, and the log says so, once for an event:

```
handler relay: lookup of `${grid.avatars.by_name($ev.text)}` failed: the grid knows nobody named `nobody here`
```

With `must()` the firing is given up instead, or the event turned away.
Nothing is remembered of a name nobody has: the next event that reads it
asks the grid again.

**Test the text before it is looked up.** A handler that looks up
whatever anyone sends has the grid searched for every message of one
or two words. The filter is read in its order, so a test before the
lookup spares the search where it does not hold:

```
handler relay filter add $ev.sender in $friends
```

and `quick()` asks nothing at all:
`${grid.avatars.by_name($ev.text).quick()} in $friends` holds only for a
friend the bot already knows by that name.

`$grid` has the fields `avatars` and `groups` and no other (see [The
groups of the grid](#the-groups-of-the-grid)), and each is followed by
one of its three lookups: `$grid`, `$grid.avatars` alone, a call without
braces and a call with another number of arguments are refused when they
are written, and so is `$grid.avatars` on the right of `in`. `show` gives
a lookup back in braces, with a name written out in double quotes.

#### The groups of the grid

`$grid.groups` is the grid's directory of groups, as `$grid.avatars` is
its directory of avatars: no list, and looked up one group at a time by
the same three lookups, each with one argument and written in braces:

| Lookup | Its argument | Finds |
|---|---|---|
| `${grid.groups.by_name(NAME)}` | A `string` | The group whose name it is |
| `${grid.groups.by_uuid(UUID)}` | A `uuid` | The group of that UUID, with its name |
| `${grid.groups.lookup(TEXT)}` | A `string` or a `uuid` | By UUID where the text is one, and by name otherwise |

A lookup gives a `Group`, which stands wherever one does: beside
`$ev.group`, on the left of `in $groups` and of a `set<Group>`, in a
pause key, kept in a variable by its UUID, and as the group of `group
chat` and `group invite` in an action. This handler accepts the
invitations into `Builders`, a group the avatar is not in, and no other:

```
handler club event request:group
handler club filter add $ev.group == ${grid.groups.by_name("Builders")}
handler club action accept $ev
handler club enable
```

The bot asks for the profile of the group of an invitation before the
handlers have it, so an invitation into `Builders` names `Builders`
itself; the grid is searched for the name on an invitation into another
group, once a session.

**A name is matched as a whole, whatever the case**: `builders`,
`BUILDERS` and `Builders` find `Builders`, and the blanks around a name
do not count; `Build` finds neither `Builders` nor `Home Builders`. A
group's name has at most 35 bytes: a longer text, and an empty one, is
no group's name, and its lookup fails at once without asking the grid.
What follows the lookup is what follows a `Group`, and its four methods
are those of `$grid.avatars`:

```
handler find event im:avatar
handler find action im $ev.sender ${grid.groups.by_name($ev.text).uuid.into<string>()}
handler find enable
```

answers whoever sends a group's name with the group's UUID, and
`${grid.groups.by_uuid($params.club).name}` gives the name of the group
whose UUID `club` holds.

**The bot searches what it knows first.** By name: the avatar's own
groups, and the groups the grid named in this session, in a profile
(`group info`) or in an earlier lookup; by UUID, the name it has of that
group, as for `$ev.group.name`. So
`${grid.groups.by_name($ev.text)} in $groups` holds for the name of one
of the avatar's groups without the grid being asked. Where the bot does
not have it, it asks the grid: the directory's search for groups for a
name, and the group's profile for a UUID. A group found is kept for the
rest of the session, so the next lookup of the name asks nothing.

**What the search finds.** It is the search of a viewer's directory, for
groups of every rating:

* Only a group listed in search is found by its name. A group that is
  not is found by its UUID.
* Only the first page of an answer is read, up to a hundred groups or
  so: a name that is part of the names of more groups than that may not
  be found.
* A text that is part of some names and the whole of none, as `Build`,
  costs a second: the grid does not mark its last answer, and the bot
  waits for a second without one before it gives up.
* Two groups of one name, among the avatar's own or in an answer, are no
  answer: the lookup fails and says how many have the name, as a `group`
  command refuses such a name.
* The search is tested on OpenSim, whose search finds a part of a name
  whatever its case. It is not yet tested on Second Life.

**A group that is not found is a lookup that failed**, as for an avatar:
no group of that name, a UUID that is no group's, an answer that does
not come within 5 seconds, and a lookup without a session. The value is
absent and the log says so, once for an event; with `must()` the firing
is given up, or the event turned away:

```
handler club: lookup of `${grid.groups.by_name("No Such Club")}` failed: the grid knows no group named `no such club`
```

Nothing is remembered of a failure. `$grid.groups` alone, after `in`,
with `count()` or `find()`, and a lookup without braces are refused as
for `$grid.avatars`.

#### The objects nearby, looked up

`$nearby.objects` is a list (see [Lists the bot keeps](#lists-the-bot-keeps)),
and one object of it is also looked up by itself, as an avatar of
`$grid.avatars` is, by the same three lookups, each with one argument and
written in braces:

| Lookup | Its argument | Finds |
|---|---|---|
| `${nearby.objects.by_name(NAME)}` | A `string` | The nearest object of the list whose name it is |
| `${nearby.objects.by_uuid(UUID)}` | A `uuid` | The object of that UUID the simulator has described |
| `${nearby.objects.lookup(TEXT)}` | A `string` or a `uuid` | By UUID where the text is one, and by name otherwise |

A lookup gives an `Object`, with its `uuid`, `name`, `owner`, `placement`
and `distance`, which stands wherever one does: as the object of `touch`
and `sit`, beside `$ev.sender`, in a pause key, and kept in a variable by
its UUID. This handler touches the box named `Radio box`:

```
handler knob event im:avatar
handler knob action touch ${nearby.objects.by_name("Radio box")}
handler knob enable
```

and `im $ev.sender ${nearby.objects.by_name(Bench).owner.name}` answers
with the name of the bench's owner. `scan(DISTANCE)` may come before the
lookup, as before the list (see [Within a
distance](#lists-the-bot-keeps)): `touch
${nearby.objects.scan(96).by_name(Sign)}` looks within 96 metres, and
raises the object scan that far where it reaches less. Without a
`scan()`, and after `scan()` without a distance, a lookup looks as far as
the object scan of the region reaches.

**What a name matches.** A name is matched as a whole, whatever the case,
and the blanks around it do not count: `radio box` and ` RADIO BOX ` find
`Radio box`, and `Radio` finds neither `Radio box` nor `Radio Box 2`. It
is looked for among the elements of `$nearby.objects`: the root prims in
the world and what the bot's own avatar wears, its HUDs among them, and
not what another avatar wears nor a child prim. Where two have the name,
the nearer is found. An object's name has at most 63 bytes: a longer
text, and an empty one, is no object's name, and its lookup fails at once
without asking the simulator.

**What a UUID reaches.** By its UUID an object is found wherever the
simulator has described it within the distance: a root prim, a child
prim (as the button of a door, with the distance of the door), something
the bot's avatar wears, and something another avatar wears, with the
placement `worn_by`. `touch ${nearby.objects.by_uuid($params.button)}`
touches the button whose UUID the parameter `button` holds, and `im
$ev.sender ${nearby.objects.lookup($ev.text).name}` answers a UUID with
the name of its object.

**A first read costs a little time, and less than the list's.** Where the
bot has the object, described, within the distance and with its name,
the lookup is answered at once. Otherwise it starts the object scan of
the region where none runs, asks the simulator for the properties it
lacks (by a name, those of the list; by a UUID, those of that one
object), and is answered as soon as it has the object, without waiting
for the rest of the list or for the name of the owner. A lookup is made
once for an event, and the object is read as it is when the value is
read. After a `tp` in an action the lookup is made again in the new
region.

The four methods are those of a lazy field: `quick()` gives the object
where the bot has it and asks nothing, so `${nearby.objects.by_name("Radio
box").quick().distance} < 10` holds only where the box was described and
named already; `get()`, and the lookup without a method, waits for it;
`must()` waits, and gives the firing up or turns the event away where
it does not come; `ready()` is true where `quick()` gives it.

**An object that is not found is a lookup that failed**: a name no object
within the distance has, once the list is complete; a UUID the simulator
has not described once the surroundings have settled; no answer within
30 seconds; no session, a teleport while it waits, and a distance out of
1 to 1024. The value is null and the log says so, once for an event:

```
handler near: lookup of `${nearby.objects.by_name("No such thing")}` failed: no object within 32 m is named `no such thing`
```

and with `must()` the firing is given up, or the event turned away.
Nothing is remembered of a failure: the next event looks again.

**`find()` or `by_name()`.** Both find an object by its name, and differ
in what they wait for and how they fail:

| | `${nearby.objects.find(name, NAME)}` | `${nearby.objects.by_name(NAME)}` |
|---|---|---|
| Waits for | The whole list: every object described and named | The object of the name alone |
| The name | Compared letter for letter with the whole name | The whole name, whatever the case and the blanks around it |
| Two of the name | The nearest | The nearest of those named when it is answered: the further, where the simulator named it first |
| Nothing found | Null, without a line in the log | A failed lookup, with its line |
| By UUID | `find(uuid, ...)`, among the list | `by_uuid()`, a child prim and what another avatar wears too |

A handler that expects to find nothing reads with `find()` or with
`quick()`, which write no line. `$nearby.objects.by_name(Bench)` without
braces, a lookup of `$nearby.avatars`, and a lookup after a method of the
list are refused.

#### One of a list's values

`contains` and `not contains` with a list of values on the left ask
whether one of its values is the right side:

```
handler seat filter add $ev.buttons contains Yes
handler seat filter add $ev.buttons not contains Cancel
handler scripts filter add $ev.permissions contains attach
```

* The right side is a word, read as the type of the list's values, or a
  value of that type: `Yes` as a `string` beside `$ev.buttons`, `attach`
  as a `RequestKind` beside `$ev.permissions`, where `teleport` is
  refused by `enable`.
* The values are compared as `==` compares them: a label letter for
  letter, and whole. **On a list `contains` means "one of", where on a
  text it means "a part of"**: `$ev.buttons contains Ye` does not hold
  for a menu with the button `Yes`, and `$ev.text contains Ye` holds for
  the text `Yes`.
* `not contains` holds when none of the values is the right side, and so
  for a list that holds none: `$ev.buttons not contains Cancel` holds for
  a text box.
* `starts` and `ends` take no list: `$ev.buttons starts Yes` is refused.

Beside `in` on a list of values: `$ev.permissions in $params.harmless` asks that
every permission asked for is in the set `harmless`, and
`$ev.permissions contains attach` that one of them is `attach`.

#### Tests with is

A test on an absent value does not hold, whatever its operator, but
`is null` (see [Values](#values)). `is null` asks for an absent value on
purpose, and `is TYPE` asks of which sort a value is:

```
handler seen filter add $ev.sender.person is null
handler greet filter add $ev.sender.display_name is not null
handler seen filter add $ev.sender is Avatar
handler seen filter add $ev.sender is not Avatar
handler seen filter add $ev.sender.owner is Group
```

**`null` is how an absent value is written.** `LEFT is null` holds when
LEFT is absent, and `LEFT is not null` when it has a value. A value is
absent where the event does not carry it: a field written `T?` in
[`docs/objects.md`](docs/objects.md) that has no value; a lazy field whose
lookup failed, such as the `display_name` of an avatar the grid did not
name in time, which `is null` waits for; a field of an
absent value, such as `$ev.sender.owner.uuid` of an avatar, which has no
owner; a member a union is not, such as `$ev.sender.Object` of an
avatar's message; the `person` of an object that a group owns or whose
owner the grid has not confirmed; and `$me` before the first login. A
list that holds nothing and a text that is empty are not null:
`$ev.buttons is not null` holds for a text box, and `$ev.answer is not
null` for a text box answered with nothing.

**`is TYPE` asks which sort of thing a value is**, one of `Avatar`,
`Object`, `System` and `Group`, written so, with a capital. In a handler
for `im`, `$ev.sender is Avatar` holds for an avatar's message and for
no object's or the grid's own, as `$ev.sender.kind == avatar` does, and
`$ev.sender is not Avatar` for an object's and the grid's. In a handler
for `money:paid`, `$ev.party is Group` holds for the fee of a group the
avatar joined. **An absent value is of no type**: `$ev.sender.owner is
not Avatar` holds for a group's object and not for one whose owner the
simulator does not name when it is asked, which has no owner at all. Ask
that with `is null`.

**`is empty` asks whether a text or a list holds anything.** `LEFT is
empty` holds for a text of no characters and a list that holds nothing,
and `LEFT is not empty` for a text or a list that holds something:

```
handler box filter add $ev.buttons is empty
handler answered filter add $ev.answer is not empty
handler help filter add $params.word is empty
```

`$ev.buttons is empty` holds for a text box and not for a menu, and
`$ev.answer is empty` for a text box answered with nothing. **An absent
value is not empty**: neither test holds for it, so neither holds for a
dialog that was ignored, which has no `answer`, and `$ev.answer is null`
does. A text that is looked up, such as `$ev.sender.display_name`, is
waited for as `is null` waits for it.

* `enable` asks for a `string` or a list of values on the left, and
  refuses any other type, naming it: `$ev.sender is empty` and `$ev.fee
  is empty` are refused with a reason that ends in "`is empty` asks about
  a text or a list". A parameter or a global needs the type `string`, or
  is a list or a set: `$params.trusted is empty` holds while the set
  `trusted` holds nothing.
* `empty` means this after `is` and `is not` only. After any other
  operator it is the word it is: `$ev.text == empty` holds for the
  message `empty`, and not for a message with no text.
  `$ev.buttons == empty` is refused, naming the tests a list of values
  takes, `is empty` among them.
* A bare name is no value here either: `trusted is empty` is refused,
  naming `trusted`; write `$params.trusted` or `$globals.trusted`.

**A list the bot keeps on the left.** `$friends`, `$groups` and
`$nearby.avatars` stand before `is empty` and `is not empty`, alone or
with a method, and the test asks whether the list holds anything as the
bot knows it when the test is read. The methods do what they do on the
right of `in` (see [Lists the bot keeps](#lists-the-bot-keeps)): written
alone, or with `get()`, the test waits for the list up to 5 seconds;
with `must()` the event is turned away where it does not come. **Where
the bot does not know the list, neither `is empty` nor `is not empty`
holds**, as for an absent value. This handler has the avatar say a line
each minute while nobody else is in the region:

```
handler alone event timer
handler alone rate pace 1m
handler alone filter add $nearby.avatars is empty
handler alone action say alone
handler alone enable
```

For a handler for `timer`, write the test with `quick()`:

```
handler alone filter add $nearby.avatars.quick() is empty
```

A timer fires whether or not the list can be had. Without `quick()`,
each event while there is no session or while RLV hides the list writes
a line to the operator log, such as

```
handler here: lookup of `$nearby.avatars` failed: RLV hides the avatars nearby (shownearby)
```

and right after an arrival each event waits for the simulator's list.
With `quick()` the test does not hold then, waits for nothing and writes
nothing; the next event finds the list.

* `null` is written after `is` and `is not` and nowhere else. `enable`
  refuses `$ev.sender.owner == null` and its like with a pointer to `is
  null`, and `not` comes after `is`: `$ev.sender.owner not is null` is
  refused, naming `$ev.sender.owner is not null`, and `$ev.buttons not
  is empty` naming `is not empty`.
* The word after `is` is written out: `$ev.sender is $params.what` is
  refused, and so is a type of another name, `avatar` or `Robot`.
* `enable` checks a test with `is` as it checks any: the field has to be
  one the event has, so `$ev.sender.colour is null` is refused, and
  `$friends is not null` is refused, naming `is empty`, the one test with
  `is` a list the bot keeps takes. It does not ask whether the field can be absent: `$ev.text is
  null` is accepted and holds for no message.
* `enable` refuses a type the value can never be: `$ev.sender is Group` in
  a handler for `im`, whose sender is an `Avatar`, an `Object` or a
  `System`, and `$ev.text is Avatar`. A sender an event has narrowed keeps
  its union, so `$ev.sender is Object` stands in a handler for
  `im:avatar`, where it holds for no message.
* `is` is for a filter only. A pause key and an action that read an absent
  value give the firing up as before; `is not null` in front of them keeps
  the firing from starting.

An object with no avatar behind it, such as one a group owns, is in no
list of avatars, and `not in` does not hold for it. This handler lets it
through on purpose, and keeps out what John Roe owns:

```toml
startup = '''
handler seen event request:inventory
handler seen param banned type set<Avatar>
handler seen param banned add "John Roe"
handler seen filter expression $ev.sender.person is null or $ev.sender.person not in $params.banned
handler seen action im jane.doe seen
handler seen enable
'''
```

This one answers with the display name, and only where the bot knows it
already: with `quick()` the test never waits, and for an avatar the bot
has not looked up it does not hold, so no firing is given up:

```toml
startup = '''
handler greet event im:avatar
handler greet filter add $ev.sender.display_name.quick() is not null
handler greet action im $ev.sender $ev.sender.display_name
handler greet enable
'''
```

#### Expressions

The tests of a filter all have to hold. Where one of several will do,
`filter expression` adds them as one entry, joined with `and` and `or`:

```
handler scripts event request:script
handler scripts filter add $ev.kind == anim
handler scripts filter expression $ev.sender in $params.balls or $ev.sender.person in $params.trusted
handler scripts action accept $ev
handler scripts enable
```

`scripts` accepts a request for animations from an object in the list
`balls`, whoever owns it, and from every object of an avatar in
`trusted`. `show` gives the filter as

```
filter:
  1. $ev.kind == anim
  2. $ev.sender in $params.balls or $ev.sender.person in $params.trusted
```

and `filter remove 2` takes the expression away as a whole.

* A test in an expression is written as `filter add` takes it, `LEFT OP
  RIGHT`, and `enable` checks it as it checks one: a field the event does
  not have, a list that does not exist or a type that does not fit is
  refused, with the number of the entry and the test. A list an
  expression names cannot be deleted while the handler is enabled.
* `and` binds before `or`: `$ev.fee == 0 and $ev.sender in $params.trusted or
  $ev.group in $params.clubs` holds for every invitation into a group in `clubs`,
  whatever it costs. `( ` and ` )` put a part together: `$ev.fee == 0 and
  ( $ev.sender in $params.trusted or $ev.group in $params.clubs )` holds only for one that
  costs nothing.
* **A bracket is a word of its own**, with a space on each side:
  `($ev.sender` is refused. A text with a bracket at its edge is compared
  with `filter add`.
* `&&` may be written for `and` and `||` for `or`. `show` gives the words
  `and` and `or` either way, and the brackets where they were written; a
  line `show` gives can be added again as it is.
* The word after an operator is always the right side of its test:
  `$ev.text == or or $ev.text == and` holds for the messages `or` and
  `and`.
* **A test on an absent value does not hold in an expression either.** It
  leaves the outcome to the other parts: `$ev.sender in $params.balls or
  $ev.sender.person in $params.trusted` holds for an object in `balls` that a
  group owns, which has no person, and `$ev.sender.person in $params.trusted or
  $ev.sender.person not in $params.banned` holds for no such object. A list the
  bot keeps that is read with `quick()` while it is not ready is the
  same: before the grid has listed the avatar's groups, `$ev.group in
  $groups.quick() or $ev.group in $params.clubs` holds for an invitation into a
  group in `clubs`.
* A test with `is not` has four words, as one with `not in` has:
  `$ev.sender is not Avatar and $ev.sender.owner is not null` is two
  tests.
* An expression stands in a filter only: a pause key and a command of an
  action take values, and `and`, `or`, `not` and a bracket are none.

**`not`** stands before a test or a bracket, as a word of its own, and
turns it about. `!` may be written for it:

```
handler scripts filter expression not ( $ev.sender in $params.balls or $ev.sender.person in $params.trusted )
```

accepts a request from an object that is not in `balls` and whose owner
is not in `trusted`. `show` gives the word `not` wherever either was
written: after

```
handler scripts filter expression ! ( $ev.sender in $params.balls || $ev.sender.person in $params.trusted ) && ! $ev.kind == anim
```

it gives the entry as

```
not ( $ev.sender in $params.balls or $ev.sender.person in $params.trusted ) and not $ev.kind == anim
```

* **`not` takes the one test or the one bracket after it**, and so binds
  before `and`: `not $ev.kind == anim and $ev.sender in $params.balls` is
  `( not $ev.kind == anim ) and $ev.sender in $params.balls`. Put a bracket where
  more is meant.
* `not $ev.sender not in $params.balls` is `not` over the test of four words
  `$ev.sender not in $params.balls`; `not not` is read as written.
* `!` is a word of its own, with a space after it: `!(` and `!$ev.kind`
  are refused, naming the word. On the right of an operator `not` and
  `!` are values as any word: `$ev.text == not or $ev.text == !` holds
  for the messages `not` and `!`.
* Nothing but a test or a `(` may follow `not`: `filter expression not`,
  `... and not` and `not or ...` are refused with "a test or a `(` is
  expected after `not`".
* `filter add` takes one test and no `not` before it: `handler scripts
  filter add not $ev.sender in $params.balls` is refused, naming `handler scripts
  filter expression`. The forms an operator has of its own, `not in`,
  `not contains`, `not starts`, `not ends` and `is not`, are as they were.

**A test holds, does not hold, or is not decided.** It is not decided
where it cannot be answered: its value is absent, a list it needs is one
the bot does not know, or the text on the right of `contains` is empty.
An entry lets an event through only where it holds. `not` over a test
that is not decided is not decided either, so `not` never lets through
what the test alone would have kept out:

* `and` does not hold when one part does not hold; otherwise it is not
  decided when one part is not, and holds when every part does.
* `or` holds when one part holds; otherwise it is not decided when one
  part is not, and does not hold when no part does.
* `is null` and `is not null` are always decided.

Over a test on one value, `not` so holds where the operator's own form
holds: `not ( $ev.text starts "!" )` is `$ev.text not starts "!"`.
**`not ( $ev.sender.person in $params.banned )` keeps out an object with no
avatar behind it**, such as one a group owns, as `$ev.sender.person not
in $params.banned` does. To let it through, say so:

```
handler scripts filter expression $ev.sender.person is null or not ( $ev.sender.person in $params.banned )
```

Over a list of values `not` says what no operator says.
`$ev.permissions in $params.dangerous` holds where every permission asked for is
in `dangerous`, and `$ev.permissions not in $params.dangerous` where none is;
for a request with one of each, both are decided and neither holds. So

```
handler scripts filter expression not ( $ev.permissions not in $params.dangerous )
```

holds where one of them is listed: with `attach` in `dangerous`, for a
request for animations and attaching, and not for one for animations
alone.

Expressions are read from left to right, and a part that cannot change
the outcome is not read, so it makes no lookup: `not ( $ev.sender in
boxes or $ev.sender.person in $params.banned )` asks nothing about the owner of
an object in `boxes`.

#### Variables

A variable has a name, a type and a value: a text a handler sends, the
avatars it trusts, a place it goes to. A handler's own are its
**parameters**, which it reads as `$params.NAME` and which go with it
when it is deleted; the **globals** are every handler's to read, as
`$globals.NAME`. Both are made and changed with the same forms, the name
first and the form after it:

```
global trusted type set<Avatar>
global trusted add "Jane Doe" 11111111-2222-3333-4444-555555555555
handler scripts event request:script
handler scripts param harmless type set<RequestKind>
handler scripts param harmless add anim controls
global trusted remove jane.doe
global trusted show
global
handler scripts param
global greeting type string
global greeting set Hello there
global trusted clear
global trusted delete
```

| Form, after `global NAME` or `handler HANDLER param NAME` | Does |
|---|---|
| `type TYPE` | Makes the variable, of the type `TYPE`, with no value; on one there is, changes the type while it holds nothing |
| `set VALUE...` | Gives it a value: the words joined with single spaces and read as its type; for a list or a set, the words as its elements, in place of those it held |
| `add VALUE...` | Adds the values to a list or a set, in the order given; a set drops one it holds. Says how many were added and how many it holds. On a number, adds one value to it: see below |
| `remove VALUE...` | Takes out of a list or a set every element written as one of the values, and says how many. A value it does not hold is no error. On a number, takes one value away from it |
| `clear` | Takes out every element of a list or a set, and keeps it and its type |
| `show` | Prints its name, type and value, or the number of elements and then the elements, one on a line; separated by tabs |
| `delete` | Removes it |

`global` alone prints a line for each global, and `handler NAME param`
one for each parameter of the handler, in the order they were made: the
name, the type, and the value or how many elements it holds. A name is 1
to 32 letters, digits and `_`; the word of a form is no name, so
`handler greet param set message Away`, the order `param` had before, is
refused, saying to write `handler greet param message set Away`. Every
form but `type` needs the variable to exist, and the error names the
`type` that makes it.

| `TYPE` | A value is written as |
|---|---|
| `string` | Any words; a list or a set of them takes each word as an element |
| `int`, `float`, `bool`, `uuid`, `duration`, `amount` | As on the right of `==`; an `amount` is a sum of L$ in digits |
| `Avatar` | A UUID, or a name: `"Jane Doe"`, `jane.doe`, one word for the last name `Resident` |
| `Object`, `Group`, `Experience` | A UUID |
| `RequestKind` | `tp`, `tprequest`, `friend`, `inventory`, `group`, `anim`, `attach`, `controls`, `camera`, `experience` or `multiple` |
| `ItemType` | `notecard`, `object`, `folder`, `landmark`, ... as [`inventory`](#inventory) prints the type |
| `TransactionKind` | `paid`, `unconfirmed`, `failed`, `received`, `spent` |
| `DialogKind`, `Sitting` | `buttons`, `text`; `object`, `ground`, `none` |
| `PlacementMode`, `HeldSit` | `holding`, `manual`; `object`, `ground`, `stand`, `unchanged` |
| `Weekday` | `mon`, `tue`, `wed`, `thu`, `fri`, `sat`, `sun` |
| `EntityKind`, `SentBy` | `avatar`, `object`, `group`, `system`; `operator`, `handler`, `rlv`, `bot` |
| `Vector` | A position: three numbers, metres east, north and up, each written as a `float` is: `set 128 128 25.5` |
| `list<T>`, `set<T>` | With `T` any type above but `Vector`: values of `T`, one word each. A `list<T>` keeps a value as often as it is added; a `set<T>` holds each once |

A shell takes `<` and `>` for its own, so `rslbot ctl` needs the type in
quotes: `rslbot ctl global trusted type 'set<Avatar>'`. A startup script
takes it as it is. A `time`, a `Location` and a `localtime` are no type
of a variable, and there is no `any`: a variable has its type from the
start.

* A value is read as the variable's type when it is given. When one of
  them does not read, `set` and `add` are refused and change nothing.
* The type changes only while the variable holds nothing: a list or a
  set after `clear`, any other after `delete` and `type`.
* An avatar given by name is kept as that name and is not looked up on
  the grid, so these commands work before the first login, and a
  misspelt name matches nobody. It is compared with the name an event
  carries, as a name on the right of `==` is, and goes to a command as
  that name. An avatar by name and the same avatar by UUID are two
  values, and `remove` takes the one written the same. Such a variable is
  no pause key, and no value of `pause start`.
* A list and a set are read alike by `in`, `not in`, `contains` and `is
  empty` (see [Membership tests](#membership-tests)); a `list<T>` that
  holds a value twice holds it.
* `set`, `add`, `remove` and `clear` work at any time, and a handler
  reads the variable as it is when an event arrives, or, in an action,
  when the command is carried out. `delete`, and a `type` that would
  change the type, are refused while an enabled handler reads the
  variable or [writes it](#an-action-that-writes), naming the handler
  and whether it reads or writes: `handler NAME disable` first. A
  parameter is so held by its own handler and by every handler of its
  family that reads it as `$parent.params.NAME` or writes it. A global
  that no enabled handler reads or writes, and a parameter no enabled
  handler of its family reads or writes, are free.
* `global` and `param` commands work whether or not the avatar is
  connected, no RLV restriction refuses them, and they do not use up an
  [override](#override). Every change is written to the log.
* No variable is saved. A restarted bot has the variables its
  [startup script](#startup-script) makes, where `global` and `handler`
  commands are setting commands and run before the first login.

**A field after an avatar, an object or a group.** A variable of the type
`Avatar`, `Object` or `Group` takes the fields of its type, read off what
`into<Avatar>()`, `into<Object>()` or `into<Group>()` gives for what it
holds (see [Casts](#casts)): the one kept by name is looked up by that
name, and the one kept by UUID by its UUID, a lazy value with its methods.
`$params.boss.uuid` of a `boss` kept by UUID is read with no lookup.

```
handler relay param boss type Avatar
handler relay param boss set "Jane Doe"
handler relay action im $ev.sender $params.boss.uuid.into<string>()
handler relay filter add $globals.boss.display_name.quick() is not null
```

This holds for `$params.NAME`, `$globals.NAME` and
`$parent.params.NAME`. A field after a variable of any other type is
refused, saying what may follow it: `` `$params.spot.x`: nothing follows
a parameter or a global but `lower()`, `count()`, `into<T>()`, and a
field after an `Avatar`, an `Object` or a `Group` ``. That is said as the
test or the command is added where the variable is there, and by
`enable` otherwise.

**A number is counted with `add` and `remove`.** On a variable of the
type `int`, `float` or `amount`, `add` adds one value of that type to
what it holds and `remove` takes one away, and the answer gives the new
value, as that of `set` does:

```
global seen type int
global seen set 4
global seen add 1
global tips type amount
global tips set 100
global tips add 250
```

`global seen add 1` answers `global seen = 5`, and `global tips add 250`
`global tips = 350`.

* The step is one value of the variable's type, read as `set` reads it:
  `add 0.5` on an `int` and `add -5` on an `amount` are refused, as `set`
  refuses them, and so is `add 1 2`: `` the global `seen` is an `int`,
  which is counted on by one value, not 2 ``. An `int` takes a minus, so
  `add -1` is `remove 1`; an `amount` has none, and only `remove` lowers
  it.
* A number that was never set is not counted on: `` the global `seen` has
  no value to count on: `global seen set VALUE` gives it one ``.
* A result the type cannot hold is refused, and the value stays as it
  was: an `amount` below nothing or above the largest sum, an `int` past
  the largest or the smallest whole number of 64 bits, a `float` that is
  no finite number. With L$350 in `tips`, `global tips remove 400` is
  answered `` the global `tips` is an `amount`, which cannot hold 350 -
  400: it is still 350 ``. Nothing is cut off at nothing, so that a
  budget does not hide that more was taken than there was.
* `clear` is for a list and a set, and on a number it is refused, naming
  `set` and `delete`. On a variable that is neither a list, a set nor a
  number, `add` and `remove` are refused too, saying what they are for.
* A counter is an `int`. A `float` is a number of 32 bits, and one
  counted many times drifts.

#### An action that writes

An action may change a variable with four of the forms above, the same
commands the operator runs: `set VALUE...`, `add VALUE...`, `remove
VALUE...` and `clear`, after `handler NAME param PARAM` for any handler,
named or as `this` or `parent` (see [Dependent
handlers](#dependent-handlers)), or after `global NAME`. `type` and
`delete` of a parameter may stand in an action too; `show`, and `type`
and `delete` of a global, stay yours, and are refused when the action is
set.
A value is a word written out or a `$` value, so a handler can keep what
it has seen. This one greets every avatar once:

```
handler greet event im:avatar
handler greet param seen type set<Avatar>
handler greet filter add $ev.sender not in $params.seen
handler greet action "
  im $ev.sender hello
  handler this param seen add $ev.sender
"
handler greet enable
```

and `handler greet param seen clear` makes it greet them all again.
`global last set $ev.text` keeps the last text a handler was sent, for
every handler to read as `$globals.last`; `global asked add
$ev.permissions` adds every value of a list.

* `enable` checks what an action writes as it checks the rest: the
  variable has to exist, `add`, `remove` and `clear` need a list or a
  set, and every value has to fit. A `string` takes words and `string`
  values, joined with single spaces; a `Vector` three numbers or one
  `Vector` value; any other variable that is no list or set one value; a
  list or a set of T values of T, or `$` values that are lists of T, each
  value of which is taken. A parameter an action only writes needs no
  value to be enabled.
* An avatar, an object, a group and an experience taken from an event
  are kept by their UUID, as if the UUID were written out, so `show`
  gives the UUID and your `remove` with it finds the value. A name you
  added and the UUID the action added are two values; `in` holds with
  either. A value read from another variable is kept as that variable
  keeps it. A value that has no UUID has the command refused, and one
  that does not come, such as a name the grid could not find, gives the
  firing up.
* A write is carried out when the firing comes to it, in the order of the
  action, and the commands after it read what it wrote. A refused command
  before it, without `try`, ends the action, and the write is not carried
  out; a `try im` that [RLV](#restrictions) holds back is no reason not
  to. No RLV restriction refuses a write, it does not change the
  placement mode, and it writes no line of its own to the log: the line
  of the action stands for it.
* A filter is read when an event arrives. Two messages of one avatar
  that arrive before the first is acted on both pass a test against
  `seen`, and both are answered; `pause key $ev.sender` with a pause
  keeps it to one, since a firing looks at its pause when its turn
  comes (see [Pauses](#pauses)).
* A variable an enabled handler writes is in use, as one it reads is:
  see [Variables](#variables).

#### Counters and counts

An action counts on a number with `add` and `remove` as you do (see
[Variables](#variables)), by one value: a number written out, or a `$`
value of the variable's type. This handler answers the first three
messages and no more:

```
handler greet event im:avatar
handler greet param n type int
handler greet param n set 0
handler greet filter add $params.n < 3
handler greet action "
  im $ev.sender hello
  handler this param n add 1
"
handler greet enable
```

`handler greet param n show` says how many it answered, and `handler
greet param n set 0` starts it again. `global tips add $ev.amount` in a
handler for `money:received` adds up what was paid, where `tips` is an
`amount`; where it is an `int`, `global total add $ev.amount.into<int>()`
does (see [Casts](#casts)).

`count()` gives how many values a list or a set holds, a value held
twice by a list counted twice, as an `int`. This one greets every avatar
once, until twenty have written:

```
handler greet event im:avatar
handler greet param seen type set<Avatar>
handler greet filter add $ev.sender not in $params.seen
handler greet filter add $params.seen.count() < 20
handler greet action "
  im $ev.sender hello
  handler this param seen add $ev.sender
"
handler greet enable
```

A count stands wherever an `int` does: on either side of a test,
`$params.room > $globals.guests.count()`; as a pause key; and as a value
an action writes, `handler this param n set $globals.guests.count()`. A
list that holds nothing counts `0`, and a list an event may lack, such
as `$ev.permissions` of a teleport offer, has no count: a test on it
does not hold.

* `enable` checks a count as it checks the rest. The step has the
  variable's type: `global paid add $ev.amount` is refused on an `int`,
  since an `amount` is no `int`. A number an action counts on has to have
  a value, as one a handler reads does; one it only sets needs none, and
  `count()` asks a list for no value.
* A step that cannot be taken refuses the command as the operator's is
  refused, and the value stays: without `try` the action ends there, with
  the line of the command in the log; with `try` it goes on.
* A filter is read when an event arrives, as for a set an action fills.
  Two messages that arrive before the first is counted both pass
  `$params.n < 3`, and a fourth may be answered; `handler greet pause
  period 10s` keeps it to three, since a firing looks at its pause when
  its turn comes (see [Pauses](#pauses)).
* `count()` counts a list of values and nothing else: `enable` refuses
  it after a text, a number and a record with `` test 1 of `greet`:
  `$ev.text.count()`: `count()` gives how many values a list holds, and
  is for a list and a set: `text` is a `string` ``. The lists the bot
  keeps, `$friends`, `$groups` and `$nearby.avatars`, have a count too,
  alone or after `quick()`, `get()` or `must()`: `$friends.count() > 10`.
  It waits for a list that is not ready, as a test with `in` does, and
  `$groups.quick().count()` does not (see [Lists the bot
  keeps](#lists-the-bot-keeps)). `$friends is empty` asks the same as
  `$friends.count() == 0`.
* Nothing follows `count()` but `into<T>()`, and a count is no text:
  `im $ev.sender $params.seen.count()` is refused, as any number in a
  message is, and `$nearby.avatars.count().into<string>()` is a text.

#### Pauses

While a pause is running the handler does not act. Without a pause key it
has one pause; with a key it has one for each key it met:
`pause key $ev.sender` gives every sender a pause of its own, and
`pause key $ev.text.lower()` one for each text whatever its capitals, so
`Hello` and `HELLO` share one.

* A pause starts when an action has succeeded, and when `pause start`
  names it. An action that was refused starts none, and neither does an
  event the handler did not act on.
* A pause is running while less than the current `pause period` has passed
  since it started, so a new period applies at once to every pause.
* A firing looks at its pause when its turn comes. Of two messages that
  arrive together, the second finds the pause the first answer started.
* `handler NAME pause start KEY...` takes as many values as the key has,
  of the same types, and an avatar as a UUID. `pause reset` forgets every
  pause.
* Pauses are kept across logins and while the handler is disabled. They
  are forgotten when the bot stops, on `pause reset`, when the handler is
  deleted, and when its pause key is set anew.

#### Dependent handlers

A handler named `A:B` depends on the handler `A`. It can be made only
when `A` exists, it has an `enable` of its own, and it acts only while it
and `A` are both enabled. `handler A delete` deletes it too.

In the `handler` commands of an action, `this` names the handler whose
action it is and `parent` the handler it depends on, so that an action
need not spell either name: `handler this pause reset`, `handler parent
param seen add $ev.to`. The action keeps the word as written and `show`
gives it so. `parent` in a handler that depends on none is refused when
the action is set, and outside an action neither word names a handler.
An action reaches any handler, see [Handlers that make
handlers](#handlers-that-make-handlers).

`$parent.params.PARAM` reads a parameter of the handler depended on,
wherever `$params.PARAM` may stand: as a value, on the right of `in`, on
the left of `contains` and `is empty`. `enable` asks of it what it asks
of the handler's own, and refuses it in a handler that depends on none.
A handler reads the parameters of no other handler:

```
handler greet event im:avatar
handler greet param message type string
handler greet param message set Away until eight
handler greet action im $ev.sender $params.message
handler greet:again event im:avatar
handler greet:again filter add $ev.text == "again"
handler greet:again action im $ev.sender $parent.params.message
```

`handler greet param message set ...` changes what both send. And a
dependent handler fills a set of its parent's: with

```
handler greet:seen event sent:im
handler greet:seen action handler parent param seen add $ev.to
```

beside the `greet` of [An action that writes](#an-action-that-writes),
an avatar you wrote to first is not greeted.

This is how an event other than a handler's own starts its pause.
`pause on` makes such a handler, enabled, and says its name:

```
handler greet pause on sent:im $ev.to
```

does what these three lines do:

```
handler greet:pause event sent:im
handler greet:pause action handler parent pause start $ev.to
handler greet:pause enable
```

With it, an `im` you send an avatar starts that avatar's pause in
`greet`, so that the bot does not answer an avatar you are talking to. A
second `pause on` makes `greet:pause2`. What it made is a handler like
any other: `handler greet:pause filter add $ev.by == operator` narrows it
to your own messages. Enabling `greet` checks that what its family passes
to `pause start` fits its pause key.

#### Rate limit

Every handler has a rate limit, 50 firings in `1m` unless `rate limit`
and `rate period` set another. A firing counts when its action starts;
what the filter or a pause turns away does not count. The firing that
would be one too many is not carried out: the handler is disabled
instead, the log says so, and `show` and `handler list` say `disabled by its rate
limit`. It stays so until `enable`, which starts the count again. A
dependent handler has a limit of its own and is disabled alone.

A handler for `state` has a pace beside its rate limit, `1s` unless
`rate pace` sets another: it is handed at most one `state` event within
it. A handler for `timer` has a pace too, and none until `rate pace`
sets one: it is handed a `timer` event each time it has passed. For
either, the pace decides how often it is handed an event, the rate limit
how often it may act. See [The avatar's state as an
event](#the-avatars-state-as-an-event) and [Timers](#timers).

#### Actions

An action is one command:

```
handler greet action im $ev.sender $params.message
```

or several, as a block: the lines after `handler NAME action`, up to a
line `end` (or `end action`), in the startup script and wherever a body
is written (see [Writing a body](#writing-a-body)):

```
handler greet action
  try im $ev.sender hello
  im $ev.sender $params.message
end
```

The lines of one quoted argument, `handler greet action "..."`, are read
the same way and give the same action. Indentation is yours to choose, and
each line is read as a line of the startup script, its quotes included.

The commands are carried out in order, each after the answer of the one
before. A command that is refused ends the action, which has then failed
and starts no pause; a command with `try` in front may be refused without
ending it. A command with `spawn` in front is not waited for, see [Sleep
and spawn in an action](#sleep-and-spawn-in-an-action); with both, `try`
comes first: `try spawn tp 128 128 25 Club`. A handler carries out one
action at a time, and further firings wait their turn.

An action may use:

| Command | In an action |
|---|---|
| `im [--type TYPE] AVATAR MESSAGE...` | The avatar is a value of the type `Avatar`, or written out as for `rslbot ctl im`. The message is words and `string` values, joined with single spaces. Without `--type` the message is an automatic response, see [Talking](#talking) |
| `say WORD...`, `shout WORD...`, `whisper WORD...` | One line of local chat: words and `string` values, joined with single spaces, said as the command of that name says it. The first word of `say`, when it is written out, is read as [the chat bar reads it](#talking): `say /5 open` speaks on channel 5. See [Local chat](#local-chat) |
| `group chat GROUP MESSAGE...` | One line in a group's chat. The group is a value of the type `Group`, such as `$ev.group`, or written out as for `rslbot ctl group chat`. The message is words and `string` values, joined with single spaces. `group invite` is the one other form of `group` for an action. See [Group chat](#group-chat) |
| `handler NAME pause start KEY...`, `handler NAME pause reset` | On any handler; `NAME` may be `this` or `parent`, see [Dependent handlers](#dependent-handlers) |
| `handler NAME param PARAM set VALUE...`, `add VALUE...`, `remove VALUE...`, `clear` | Changes a parameter of any handler, `NAME` as for `pause`; `add` and `remove` count on a number. See [An action that writes](#an-action-that-writes) and [Counters and counts](#counters-and-counts) |
| `handler NAME event`, `action`, `filter`, `rate`, `pause`, `param PARAM type` and `delete`, `enable`, `disable`, `delete` | Every other form of `handler` that changes a handler, on any handler, carried out as yours is: a handler made, given an action, enabled or deleted by a firing. See [Handlers that make handlers](#handlers-that-make-handlers) |
| `global NAME set VALUE...`, `add VALUE...`, `remove VALUE...`, `clear` | Changes a global; `add` and `remove` count on a number. See [An action that writes](#an-action-that-writes) and [Counters and counts](#counters-and-counts) |
| `accept $ev`, `decline $ev` | In a handler for a `request` event: accepts or declines the request the event tells of. See [Requests](#requests) |
| `pay AMOUNT avatar AVATAR [-d DESCRIPTION...]`, `pay AMOUNT object OBJECT` | Pays as `rslbot ctl pay` does, when `payments.perms` lists `handler`. See [Pay in an action](#pay-in-an-action) |
| `dialog answer $ev LABEL [INDEX]`, `dialog ignore $ev` | In a handler for a `dialog` event: answers or ignores the dialog the event tells of. See [Dialogs](#dialogs) |
| `tp LOCATION`, `tp POSITION [REGION...]`, `tp X Y [Z] [REGION...]`, `sit OBJECT`, `sit ground`, `stand`, `home` | Moves the avatar as the command of that name does, and waits for where it ends up. See [Movement in an action](#movement-in-an-action) |
| `tplm`, `requesttp`, `sendtp`, `addfriend`, `group invite`, `touch` | Teleports by a landmark, asks for or offers a teleport, offers friendship, invites into a group, or clicks an object, as the command of that name does. See [More commands in an action](#more-commands-in-an-action) |
| `attach`, `wear`, `detach`, `anim play`, `anim stop`, `sound` | Changes what the avatar wears, plays or stops an animation, or plays a sound, as the command of that name does. See [More commands in an action](#more-commands-in-an-action) |
| `sleep DURATION` | Lets the time pass before the next command: written out, `3s` or `1h30m`, or a value of the type `duration`, such as `$params.delay`. See [Sleep and spawn in an action](#sleep-and-spawn-in-an-action) |
| `if CONDITION`, `elif CONDITION`, `else`, `end if` | Carries out the commands of the first branch whose condition holds, a [filter expression](#expressions). See [If blocks](#if-blocks) |
| `call SUB ARG...`, `SUB ARG...` | Carries out the commands of a sub with these arguments. See [Subs](#subs) |

Every other command is refused when the action is set, `prices`,
`payees` and `dialog list` among them, and so are `persist`, `type`,
`delete` and `show` of `global`, `show` of `param`, the forms of
`handler` that only answer (`handler list`, `show` and `param` alone),
the forms of `group` that join, leave or activate, and the commands that
only answer with text, such as `inventory`, `scan` and `status`: an
action cannot read an answer. The rules below hold for the commands of
every branch of an [`if` block](#if-blocks) as well. A handler for a `sent` event may use none of `im`,
`say`, `shout`, `whisper` and `group chat`: what it sent would fire it,
or another handler for a `sent` event, again. For the same reason only a
handler for `money:received` may use `pay` among the handlers for
`money`, see [Pay in an action](#pay-in-an-action), and a handler for
`dialog_closed` uses neither `dialog` command.

**`accept $ev` pays no fee.** An invitation into a group that costs L$
to join is left waiting, whether or not handlers may pay, see
[Requests](#requests).

A command of an action is the handler's, not yours. [RLV
restrictions](#restrictions) apply to it as to what the bot does by
itself, it is never the command an [override](#override) lets through,
and it leaves the override as it is. It changes the placement mode only
where it moves the avatar, see [Movement in an action](#movement-in-an-action).

#### Handlers that make handlers

An action may change any handler as you would: make one, give it an
action, a filter, a pace or a pause, enable, disable or delete it. Its
words are taken as they were written when the action was set, and `this`
and `parent` name the handler whose action it is and the one that one
depends on. A block inside a block is the action of the handler it
names, so a handler can set up a timer of its own:

```
handler test event im
handler test filter add $ev.text == "start"
handler test action
    say "starting timer"
    handler timer1 event timer
    handler timer1 rate pace 1m
    handler timer1 action
       say "tick tock"
       sleep 1s
       say "tock tick"
    end action
    handler timer1 enable
end action
handler test enable
```

An instant message `start` makes `timer1` and enables it: a minute later
the avatar says `tick tock`, a second after that `tock tick`, and so each
minute. Inside the inner block, `this` is `timer1`. A second `start`
fails at its second command: `handler timer1 event timer` is refused, as
`timer1` is enabled, and the log says so; `timer1` ticks on. Write `try`
in front of a command whose refusal is to be let go.

Each change is in the operator log under the firing handler:
`handler test: handler timer1: enabled`. When the action is set, its
`pause start` and parameter writes are checked against the handler they
name only when that handler is of its own family, and a block is checked
as an action, against its own event, when its handler is enabled; any
other is found, or refused, when the command is carried out. A handler
that deletes itself ends its firing there.

#### If blocks

In an action, a line `if CONDITION` opens an `if` block, and `end if`
closes it. The condition is written as a [filter
expression](#expressions): tests joined with `and`, `or` and `not`, and
brackets. A line `elif CONDITION` starts another branch, and `else`
the last one:

```
handler greet event im
handler greet action
  if $ev.text == one
    say 1
  elif $ev.text == two
    say 2
  else
    say many
  end if
end action
handler greet enable
```

An instant message `two` makes the avatar say `2` and nothing else, and
`three` makes it say `many`. The conditions are read in order when the
block is reached, with the values a command at that place would read, so
what the commands before it wrote counts; a condition after the one that
holds is not read, and nothing is looked up for it. A condition that does
not hold passes on to the next branch, and so does one that is [not
decided](#expressions):

```
handler scripts event request:script
handler scripts param banned type set<Avatar>
handler scripts param banned add "John Roe"
handler scripts action
  if $ev.sender.person in $params.banned
    decline $ev
  else
    accept $ev
  end if
end action
handler scripts enable
```

A script in an object that a group owns has no avatar behind it, and is
accepted. With no branch that holds and no `else`, the block carries out
nothing, and the commands after it follow. A branch may be empty, and
the block writes no line of its own to the operator log.

A condition waits for its lookups as a filter does: `if
$ev.sender.display_name == JD` waits for the sender's name. A lookup that
fails is logged and read as absent; where `must()` cannot give its
value, the action fails there, and no branch is carried out. The
commands of a branch are those of any action, `if` blocks included, and
`try` and `spawn` count as they do outside: a branch command that is
refused ends the action. `try` and `spawn` do not stand in front of
`if`, `elif` is written as one word, and `else` stands alone.

`enable` checks each condition as a test of the filter, against the
handler's event, and the commands of every branch as the other commands
of the action: a handler for `sent:im` with `im $ev.to again` in its
`else` branch is refused, though a firing might never get there. A
global a condition names is read by the handler, as one its filter names.

`handler greet show` gives the block back indented, with `not`, `and`
and `or` however they were written, so `! $ev.text == one || $ev.text ==
two` is shown as `not $ev.text == one or $ev.text == two`:

```
action:
  if $ev.text == one
    say 1
  elif $ev.text == two
    say 2
  else
    say many
  end if
```

The answer to the command that sets the action gives the block on one
line, its lines joined with `; `: `if $ev.text == hello; say hi; else;
say what; end if`.

#### Subs

A sub is a body of commands with a name and typed parameters, which
actions, other subs and you call. A line `sub NAME PARAM...` opens its
block, outside every other block, and `end sub` (or `end`) closes it:

```
sub hello who:Avatar
  im $params.who hello
end sub
handler greet event im:avatar
handler greet action call hello $ev.sender
handler greet enable
```

A parameter is written `NAME:TYPE`, with a type a variable may have, a
list and a set among them, and a call gives one argument for each, in
their order (see [Lists and sets handed to a
sub](#lists-and-sets-handed-to-a-sub)).
In the body, `$params.NAME` is the argument, with its type, wherever a
variable of that type may stand; `$globals`, `$me`, the lists the bot
keeps and the lookups of the grid read as they do in an action. A sub has
no event and belongs to no handler: `$ev`, `$parent.params`, and `this`
and `parent` in the sub's own commands are refused. A handler body
inside it reads `this` as its own handler, as everywhere.

Its commands are those of an action, `if` and `for` blocks, calls,
`local` and `return` included (see [Locals, for blocks and
return](#locals-for-blocks-and-return)). The
example of the request reads a field of an avatar parameter, as
a field after an avatar kept in a variable (see
[Variables](#variables)) does, and its `end sub` closes the `if` block too:

```
sub invite_if_name_matches av:Avatar name:string
    if $params.av.name == $params.name
        group invite MyGroup $params.av
end sub
```

`call NAME ARG...` carries the sub out; where the first word is no
command and the bot has a sub of that name as the line is read, `call`
may be left out, and `handler NAME show` gives it with `call` all the
same. A written argument is read as a value of its type is written for a
variable, a `Vector` as one argument of three numbers: `call goto "128
128 25" Club`; in an action an argument may be a `$` value of the type.
The commands of the sub are carried out in order as those of an action,
as the calling handler's. One that is refused without `try` ends the sub,
and the call is refused with its error; the log names the handler, the
sub and the line: `handler greet: hello: line 1: im ... refused: ...`.
`try call` lets that go, and `spawn call` does not wait for the sub,
which goes on to its end by itself while the action goes on. A call
carries out the sub as it was when the call started, and `handler NAME
disable` ends a firing that sleeps in a call.

What is checked when:

* **Defining a sub** checks its parameters and every command against
  their types and the globals as they are then: `sleep $params.n` with
  `n:int` is refused, and so is `say $globals.motd` while there is no
  global `motd`. Commands on handlers are looked at when they are carried
  out. The subs a sub calls must exist, and no sub calls itself, directly
  or through others.
* **`enable`** checks each call: the sub exists, the arguments fit, and
  every command reached, through the subs those call too, is one the
  handler's event allows. A handler for `sent:im` that calls a sub that
  sends an `im` is refused, naming the sub. The globals a called sub reads
  are read by the handler, so `global motd delete` is refused while it is
  enabled.
* **Replacing a sub** checks the subs and the enabled handlers that call
  it, and **`sub NAME delete`** is refused while an enabled handler or
  another sub calls it.

`sub list` gives each sub's opening line, in the order they were made,
and `sub NAME show` the sub as `handler NAME show` gives an action. A sub
of a name already there is replaced, in its place. Subs are not saved: a
restarted bot has those its startup script defines. A sub may not be named
as a command of the bot, nor `list`, `call`, `if`, `elif`, `else`,
`end`, `with`, `try`, `spawn`, `this`, `parent`, `for`, `local`, `locals`
or `return`.

#### Locals, for blocks and return

A local is a variable of the block that declares it: `local NAME type
TYPE` declares one, with the types a global may have, and `local NAME
set`, `add`, `remove` and `clear` write it as `global` does. It lives
from its line to the end of its block (the action, a sub, a branch of an
`if` block or the body of a `for` block), and the lines after it there
read it as `$locals.NAME`, in the blocks inside its own too. It starts
with nothing: a list or a set empty, any other type with no value, so
`local n set 0` comes before `local n add 1`. Each firing, and each
call, has locals of its own. `for NAME in VALUE` opens a block that goes
through the elements of a list, and `end for` closes it; `return` ends
the action, or the sub, there. The request's example:

```
handler hello event im:avatar
handler hello action
  local n type int
  local n set 0
  for av in $nearby.avatars
    say $"Hello, ${locals.av.display_name}!"
    local n add 1
  end for
  if $locals.n == 0
    return
  end if
  im $ev.sender $"I greeted ${locals.n}."
end action
handler hello enable
```

With Jane Doe and John Roe in the region, an instant message makes the
avatar say `Hello, JD!` and `Hello, John Roe!` (their display names,
looked up as the line needs them) and answer `I greeted 2.`; with
nobody there, it says nothing and answers nothing.

**Locals.** `$locals.NAME` stands where a global of its type may: as a
value, on the right of `in`, with `count()`, a field after an avatar,
and `${locals.NAME}` in a template. A name declared again while its
local is in scope is refused, naming the line of the first; one of a
block that has ended is free again. A local is not seen by a sub the
block calls (a call hands the sub what it needs as arguments), nor in a
handler body inside the action, nor by a filter, a pause key or a
template kept in a variable, which are read outside every block.
`local` outside every block is refused, but in the startup script: a
local declared there, outside every block, lives to the end of the
script, and the script's own top-level `for` and `if` blocks and calls
read it, though the sub bodies and handler bodies it writes do not.
`local NAME show` and `delete` are no forms: the block's end deletes it.

**For blocks.** VALUE is a list or a set: a variable, a parameter or a
local that is one, `$friends`, `$groups` or `$nearby.avatars` with or
without `quick()`, `get()` and `must()`, or a list of the event, as
`$ev.permissions` and `$ev.buttons`. The elements are read once, when
the block is reached, a list the bot keeps as the right of `in` reads it
(waited for, as it is, or with `must()` given up on), and the body is
carried out for each in order, with `$locals.NAME` the element, of the
element type, and the body's other locals made anew each time. A change
to the list while the body runs does not change what it goes through.
With no element, the body is not carried out. A command of the body that
is refused ends the action, as anywhere; `try` and `spawn` do not stand
in front of `for`. `enable` checks the body as the rest of the action,
so a handler for `sent:im` with an `im` in a `for` block is refused.

**Return.** `return` takes no value, and is neither tried nor spawned.
In an action it ends the firing with success, so its pause starts; in a
`for` block it leaves the block and the action; in a sub it ends the
sub, and the caller goes on after the call, or a spawned call ends.

`handler NAME show` gives the blocks indented, as an `if` block:

```
action:
  local n type int
  local n set 0
  for av in $nearby.avatars
    say $"Hello, ${locals.av.display_name}!"
    local n add 1
  end for
  if $locals.n == 0
    return
  end if
  im $ev.sender $"I greeted ${locals.n}."
```

#### Lists and sets handed to a sub

A parameter of a sub may be a `list<T>` or a `set<T>`. It takes a `$`
value that is a list of T: a variable, a parameter or a local that is a
list or a set, a list the bot keeps whose elements are T, or a list of
the event. A call hands the sub a copy of the elements as they are when
it is made, each once for a set, so a change to the list after the call,
or in the sub, touches the other side not at all. A word written out is
refused: `call greet "Jane Doe"` names `avis` and says that it takes a
`$` value. In the body, the parameter stands where a variable that is a
list or a set may: on the right of `in`, with `count()`, as the value of
a `for` block and as the argument of a call. In the startup script:

```
sub greet avis:set<Avatar>
  for av in $params.avis
    im $locals.av "Greetings to our faithful subscriber"
  end for
end sub
local subscribe_list type set<Avatar>
local subscribe_list add "Jane Doe" "John Roe"
call greet $locals.subscribe_list
```

Jane Doe and John Roe each receive the message.

#### Calls and if blocks of your own

You call a sub, and write an `if` or a `for` block, outside every body too: in the
[startup script](#startup-script), at the [prompt of `rslbot
ctl`](#the-prompt-and-scripts-from-standard-input), on the console of the
[web interface](#web-interface) and to the control contact of the [XMPP
gateway](#xmpp-gateway). Their commands are carried out as yours, through
the interface you used: RLV holds them back as it holds your own
commands, with the same hint, a teleport among them makes the placement
mode `manual`, and the operator log has a line for each. Where `rlv mode
override` is on, a call or a block is the one command it lets through,
and every command in it is free. In the startup script:

```
global mode type string
global mode set quiet
sub twice
  say one
  say two
end sub
if $globals.mode == quiet
  say ready
else
  shout ready
end if
call twice
```

The avatar says `ready`, then `one` and `two`. An `if` block outside a
body is one command, read up to its `end if` and checked as a whole when
it is sent; a call, or a condition, there reads what needs no event and
no handler: `$globals`, `$me`, the lists the bot keeps and lookups of the
grid, and in the startup script its own locals. `$ev`, `$params` and `$parent.params` are refused, so `if $me.state.sitting
!= none`, `stand` and `end if` stands the avatar up where it sits, and
`call hello $globals.boss` greets the avatar the global holds.

A call is answered when the sub has ended, with the answers of its
commands one per line, or with the error of the command that ended it,
naming the sub and the line: `goto: line 1: tp 128 128 25 Club refused:
refused by RLV: tploc, ...`. An `if` block is answered when its branch
has ended, in the same way, with `line 3 of the block: ...` for a
refusal, or with `no branch was taken`. A `for` block is answered when it
has gone through its elements, or with `the for block went through no
element`; a refusal names the line, the loop variable and the element it
was at, as `line 2 of the block (av at element 1 of 2, ...): tp ...
refused: ...` with the variable in backquotes and the element as `show`
gives it. `return` in a block at top level ends it, with the answers so
far. Until then the call waits, and
holds what it came through: `rslbot ctl` waits for it as long as it
takes, the console of the page takes no other line, and it is one of the
16 commands the XMPP gateway carries out at once. `spawn call NAME`
answers `spawned` at once, and the sub goes on to its end by itself.

On the control socket, an `if` block is the command `if` with one
argument: the lines of the block, the condition of its first branch
first, joined with line feeds, and without `end if`. A `for` block is the
command `for` with one argument in the same way: `av in $friends`, then
its lines, without `end for`.

#### With blocks

A line `with WORDS...` opens a `with` block and carries out nothing. In
it, a line whose first word is dots and nothing else stands for a
command: `.` for the words of the outer `with` block open, `..` for those
of the two outer ones, and so on, and then the rest of the line. `try` and
`spawn` may stand in front of the dots: `try . BTN_Free`. Any other line
is read as it is. The words of `with` are read as any command's, so `with
"Eyes buttons" --face` gives two words, the first with its blank.

```
with handler greet
. event im
. action im $ev.sender hello # handler greet action im $ev.sender hello
. enable
end with
```

A body is a scope of its own: in the body of a handler the dots count
only the `with` blocks opened in that body, and those of the lines
around the body are back once it closes. `with` is read wherever
commands are: in the startup script, in a body, at the prompt of
`rslbot ctl`, on the web console and over XMPP.

Three lines close blocks:

* `end` closes the innermost block, a body or a `with` block;
* `end action` closes the innermost body, with every `with` block opened
  in it;
* `end with` closes the innermost `with` block, with every body opened
  in it.

Any other words after `end` are refused, and so is a line that closes a
kind of block none of which is open. Blocks still open at the end of the
startup script, of a body, or of what a pipe gives `rslbot ctl` close
there. A body, and `show`, hold the commands the dots stood for, written
out in full; the `with` lines, the dots and the comments are not kept.

A startup script that makes a handler which rings on an instant message
and one which presses the buttons of a HUD once the outfit is complete:

```
with handler
    with imding
    .. event im
    .. action ding bell.ogg local web
    .. enable
    end with
    with sttc
    .. event attachments_restored
    .. action
        sleep 3s
        with touch 1b85a31d-7074-3b45-93c4-791145313286 --prim
        with "Eyes buttons" --face
        .. 7
        sleep 1s
        .. 7
        sleep 1s
        .. 4
        sleep 1s
        .. 4
        sleep 1s
        . staticposeF --face 4
        sleep 1s
        . staticposeG --face 2
        sleep 1s
        . BTN_Free
        sleep 1s
        . BTN_Free
      end action # all statement blocks close automatically at the end of the handler or script
      # so "end action" is possible without "end with"
    .. enable
    end with
end with
```

Inside the body of `sttc`, `.. 7` is `touch
1b85a31d-7074-3b45-93c4-791145313286 --prim "Eyes buttons" --face 7`,
and `. BTN_Free` is `touch 1b85a31d-7074-3b45-93c4-791145313286 --prim
BTN_Free`. `end action` closes the two `with` blocks of the body with it,
and the `.. enable` after it is `handler sttc enable` again. `handler
sttc show` gives the action as `sleep 3s` and then eight touches, with a
`sleep 1s` between each two.

#### Writing a body

A body can be written a line at a time wherever you give commands:

* **`rslbot ctl handler NAME action`**, with nothing after `action`, in a
  terminal: it prints `write the handler body` and asks for each line
  with `> `, one `>` more inside each nested block (`>> `). Each line is
  checked as it is entered; a wrong one prints its error and is offered
  again for editing, the cursor at its end. `end` (or `end action`)
  sends the body, and the answer is printed as for any command. `cancel`,
  Ctrl-C and Ctrl-D give the body up, and nothing is set. From a pipe the
  lines are read with no prompt, the first wrong one ends it with an
  error, and the blocks still open at the end of the input close there.
  At [the prompt of `rslbot ctl`](#the-prompt-and-scripts-from-standard-input)
  a body is written the same way.
* **`rslbot ctl handler NAME action -`** reads standard input to its end
  as the body, with no `end`: `rslbot ctl handler test action - <
  handler.rsl`.
* **The Console tab** of the [web interface](#web-interface): after
  `handler NAME action`, a strip above the box shows that line, and the
  box takes the body a line at a time, with the prompt beside it. A wrong
  line shows its error and stays in the box. `end` sets the body; the
  strip's ✕ or the line `cancel` gives it up. `handler NAME action -`
  turns the box into a field of several lines, in which Enter starts a
  new line and only Send sets the body.
* **XMPP**: after `handler NAME action` to the control contact, each
  message is a line (or several lines, read one after another) of the
  body, answered with the prompt `>`, or with `error: ` and the prompt.
  `end` sets the body. After `handler NAME action -` the next message is
  the whole body. `cancel` gives it up, and so do 10 minutes without a
  message; each owner writes a body of their own.

#### Requests

A `request` event fires when a [request](#permission-requests) has begun
to wait: once for each request, after the bot has learned who is behind
it. The handlers are handed it in the order they were made, the
[handlers of the `perms` rules](#the-handlers-and-sets-of-the-rules)
among them. A handler for one can answer it:

```toml
startup = '''
# Teleport offers of friends.
handler tp event request:tp
handler tp filter add $ev.sender in $friends
handler tp action accept $ev
handler tp enable

# Harmless permissions, for the objects of those you trust.
handler scripts event request:script
handler scripts param trusted type set<Avatar>
handler scripts param trusted add "Jane Doe"
handler scripts param harmless type set<RequestKind>
handler scripts param harmless add anim controls
handler scripts filter add $ev.permissions in $params.harmless
handler scripts filter add $ev.sender.person in $params.trusted
handler scripts action accept $ev
handler scripts enable

# Decline every friendship offer.
handler nofriends event request:friend
handler nofriends action decline $ev
handler nofriends enable
'''
```

`accept $ev` and `decline $ev` take the request as one value and nothing
else: no kind, no name, no `--pay`. They are carried out as your own
[`accept`](#requests-that-wait) and [`decline`](#declining) of that
request are, with what holds for every command of an [action](#actions):
RLV restrictions apply as to what the bot does by itself, so an offer the
avatar may not follow is left waiting and the log says which restriction
stood in the way. `$ev` is a request only in a handler for a `request`
event; `accept $ev` in a handler for `im` is refused by `enable`. An
action can answer and write:

```
handler tp action "
  accept $ev
  try im $ev.sender coming
"
```

| Field | Type | On | Holds |
|---|---|---|---|
| `number` | `int` | every request | The number it waits under, as `perms waiting` lists it |
| `kind` | `RequestKind` | every request | What is asked for: `tp`, `tprequest`, `friend`, `inventory`, `group`, `anim`, `attach`, `controls`, `camera` or `experience`; `multiple` for a script that asks for several permissions at once |
| `kinds` | `list<RequestKind>` | every request | Every kind of the request: one, but for such a script. Never `multiple` |
| `sender` | see below | every request | Who sent it |
| `text` | `string` | every request | What the offer or request says; absent when it says nothing |
| `item` | `Item` | `request:inventory` | What is offered: `uuid`, absent for an object's offer; `name`; `type`, an `ItemType` such as `notecard`, `object` or `folder` |
| `group` | `Group` | `request:group` | The group of the invitation |
| `fee` | `amount` | `request:group` | What joining costs in L$; `0` for nothing |
| `inviter_name` | `string` | `request:group` | The inviter as the invitation names them |
| `permissions` | `list<RequestKind>` | `request:script` | The permissions asked for: the same as `kinds` |
| `granted` | `list<RequestKind>` | `request:script` | Those of them [RLV](#rlv) has the bot grant whatever a handler decides: `attach` and `controls` under `acceptpermission`, and none otherwise |
| `experience` | `Experience` | `request:experience` | The experience: `uuid`; `name`, once the grid has told it |

`sender` is an `Avatar` on `request:tp`, `request:tprequest`,
`request:friend` and `request:group`, an `Object` on `request:script` and
`request:experience`, and a `Sender` on `request:inventory` and on
`request`, where it may be either. So `im $ev.sender coming` fits a
handler for `request:tp` and is refused in one for `request`, which takes
`$ev.sender.person`. The sender of an invitation is absent when the grid
found no avatar of the inviter's name; `inviter_name` is there all the
same.

A handler for `request` can read every field of the table. One that only
some requests carry is absent on the others, and a test on it does not
hold there: `$ev.fee == 0` in a handler for `request` holds for a free
invitation and for nothing else. With one handler for every sort,

```
handler all event request
handler all param trusted type set<Avatar>
handler all param trusted add "Jane Doe"
handler all filter add $ev.sender.person in $params.trusted
handler all action accept $ev
handler all enable
```

accepts whatever those in its set `trusted` and their objects send.

What to keep in mind:

* **A handler with no filter answers every request of its event.**
  `handler x event request` with the action `accept $ev` accepts
  friendship offers, inventory, and every permission a script may be
  granted, from anyone. What stays out of its reach is what the commands
  refuse to everyone: a script that asks to take money never becomes a
  request, and RLV restrictions hold.
* **An accepted invitation pays no fee.** An invitation into a group that
  costs L$ to join is refused to `accept $ev` as it is to `accept group`
  without `--pay`, and goes on waiting, even when `payments.perms` lists
  `handler`; the log names the handler and the fee.
  `handler clubs filter add $ev.fee == 0` keeps a handler from trying.
* **The handlers made first come first.** The handlers of the `perms`
  rules are handlers like yours, and the rules of the config and the
  `perms` commands at the head of the startup script make theirs before
  any of yours. A request one of them accepts is gone when your handler's
  turn comes: it does not act, counts nothing towards its rate limit and
  writes no line. The same holds for the second of two handlers when the
  first has answered the request, and for a request you answered yourself
  meanwhile. A handler you made before a rule's first `perms autoaccept`
  has its turn before the rule's. A bot that is to be steered by handlers
  alone has no `perms autoaccept` rules. Nothing but a `decline`, yours or
  a handler's, tells a sender that a request was turned down.
* **A rule's handler can do more.** The arrival of a teleport offer that
  `accept-tp` accepted is held back from the other handlers, as that of
  any `accept $ev` is (see [Movement in an action](#movement-in-an-action)),
  so what is to follow it goes into the action of `accept-tp`, after
  `accept $ev`:

  ```sh
  rslbot ctl handler accept-tp disable
  rslbot ctl handler accept-tp action '
  accept $ev
  im $ev.sender "I am here"
  '
  rslbot ctl handler accept-tp enable
  ```

  `perms autoaccept tp` and `perms revoke tp` change its test on the list
  and leave the action as you wrote it.
* **A name is the name the request carries.** `global trusted add "Jane
  Doe"` trusts whoever the grid names so, as a rule of `perms autoaccept`
  does. Use UUIDs where that matters.

#### Local chat

A `chat` event fires for every line of local chat the bot records in the
[chat log](#chat-and-im-logs) under one of its seven kinds, when the line
arrives, and carries who said it as `sender` and the line as `text`. An
action can answer in chat:

```toml
startup = '''
handler help event chat:say
handler help filter add $ev.text == "!help"
handler help pause period 1m
handler help pause key $ev.sender.person
handler help rate limit 10
handler help action say I answer !help and !time
handler help enable
'''
```

When somebody nearby says `!help`, the avatar says `I answer !help and
!time` on channel 0, and no more than once a minute for the same person:
the avatar that spoke, or the one whose object did.

No `chat` event fires for:

* **What the avatar itself said.** The simulator sends the avatar's own
  chat back to it, and the chat log has the line; a handler is not handed
  it. `sent:chat` stands for it, so a handler for `chat` never hears what
  its own action, another handler or you said.
* **Chat RLV keeps from the avatar.** `recvchat`, `recvemote` and their
  variants hide a line from the handlers as they would from a viewer's
  user; the chat log still has it. See [Restrictions](#restrictions).
* A line of a chat type the bot does not know, which the log records as
  `type-N`, and what the log does not record at all: typing notices and
  lines the simulator marks as not audible.

What a script says to its owner fires `chat:owner` also when RLV reads it
as commands: a handler sees `@sendim=n` as the text it is, after RLV has
dealt with it.

`sent:chat` fires for every line a `say`, `shout` or `whisper` command
hands to the simulator, with the `channel` it went out on: a line RLV
redirects to two channels fires two, and a refused one none. What the bot
says without such a command fires none: its replies to RLV queries and
its answers to dialogs.

```
handler count filter add $ev.channel > 0
handler count filter add $ev.by == operator
```

**The first word of `say` chooses the channel, and nothing an event
carries can.** In an action, the first word of `say` is read as the chat
bar reads the start of a message when it is written out: `/5` and `/5open`
for a channel, `/shout` and `/whisper` for the volume. `//` is refused,
since the channel your own `say` used last is yours: an action neither
uses nor changes it. A `$` value is said as it is, and so is every word
of `shout` and `whisper`:

```
handler door action say /5 open $ev.sender.name
handler parrot action say $ev.text
```

The first says `open Jane Doe` on channel 5. The second says `/1 unlock`
on channel 0 when somebody says `/1 unlock`, and nothing on channel 1.
The line is checked as `say` checks it, so one that comes out empty or
longer than 1023 bytes is refused and the action has failed, and it is
held to RLV as an `im` of an action is: under `sendchat` nothing is said
on channel 0.

**Anyone within chat range can fire a handler for `chat`**, a script as
well as an avatar, and with an action such as `say $ev.text` make the
avatar repeat words on channel 0, where scripts listen too. Test who
speaks, `$ev.sender` or `$ev.sender.person`, beside what is said. Chat has
no mark of an automatic response, which is what ends a loop between two
instant messages: two bots, or the bot and a script, that answer each
other in chat go on until the [rate limit](#rate-limit) disables the
handler, 50 lines later. Give a handler that speaks in public a pause
keyed on the speaker and a lower rate limit, as the one above has.

#### Group chat

A `group:chat` event fires for every line the bot records as `chat` in
the [group file](#group-chat-and-notices), when the line arrives, and a
`group:notice` event for every notice. Both carry the group as `group`,
who said or sent it as `sender` and the line or the notice's text as
`text`. An action can answer in the group:

```toml
startup = '''
handler help event group:chat
handler help filter add $ev.text == "!help"
handler help pause period 1m
handler help pause key $ev.group
handler help rate limit 10
handler help action group chat $ev.group I answer !help
handler help enable
'''
```

When somebody says `!help` in the chat of a group the avatar is in, the
avatar says `I answer !help` there, and no more than once a minute in
each group.

A notice has its `subject` and the name of its `attachment` as well, each
absent for a notice without one, `offline`, and `sent_at` for a stored
one. This handler passes the notices on by instant message:

```toml
startup = '''
handler notices event group:notice
handler notices filter add $ev.offline == false
handler notices action im "Jane Doe" $ev.group.name has a notice: $ev.subject
handler notices enable
'''
```

The notices the grid stored while the avatar was offline all arrive at
the login, each with `offline` as `true`, and the test keeps them out.
OpenSim marks every notice as stored: the bot takes one sent less than a
minute ago for a live one, as the group file does. A notice without a
subject gives its firing up, with a line in the log, since the action
reads `$ev.subject`; `$ev.text` is there on every notice. The attachment
is named, never taken.

No `group` event fires for:

* **A line RLV blocks.** Under `recvim` a line of group chat is recorded
  as `(blocked by RLV: recvim)`, and no handler is handed it; with an
  exception for the group, `recvim:GROUP`, it is heard again. A notice is
  never blocked. See [Restrictions](#restrictions).
* **What the avatar itself said.** A grid delivers the avatar's own line
  back to it; the bot records it once, as `chat_out`, and `sent:group`
  stands for it, so a handler for `group:chat` never hears what its own
  action, another handler or you said.
* Lines of conferences (ad-hoc sessions), which the bot does not record,
  typing notices and the grid's messages about who is in a session.

`sent:group` fires for every line a `group chat` command hands to the
simulator, whoever gave the command: you, an XMPP owner through the
group's address, the web page, or a handler. Its `to` is the group. A
line that waits while the bot enters the group's session fires when it
has gone out, and a refused one fires none.

```
handler count filter add $ev.to.name == Builders
handler count filter add $ev.by == operator
```

**The word after `group chat` names the group, and nothing an event
carries can unless the action hands it over as a `Group`.** Written out,
the group is what `rslbot ctl group chat` takes: its UUID, or its whole
name, in quotes when it has several words. It is read when the action is
carried out, not by `enable`, as the avatar's groups are not known before
the first login and change afterwards: a name that no group of the avatar
has, or that two have, is then a refused command. A value has to be a
`Group`, `$ev.group` in a handler for a `group` event, and names its
group by the UUID. No word of the message is read for a group:

```
handler tell action group chat "Night Owls" $ev.sender.name wrote: $ev.text
handler parrot action group chat $ev.group $ev.text
```

The first, in a handler for `im:avatar`, says `Jane Doe wrote: hi` in
`Night Owls` when Jane Doe sends the bot `hi`. The second says `Dancers
hello` in `Builders` when somebody says `Dancers hello` there, and
nothing in `Dancers`. The line is checked as `group chat` checks it, so
one that comes out empty or longer than 1023 bytes is refused and the
action has failed, and it is held to RLV as the command is: under
`sendim` nothing is said, unless an exception names the group. In a
group nobody has spoken in since the login the bot enters the chat
session first, which takes up to 10 seconds: the action waits for the
command's answer, its next command starts after that, and the handler's
other firings wait behind it.

**Every member of a group can fire a handler for `group:chat`**, and a
group can have many. Test the group and who speaks, `$ev.group` and
`$ev.sender`, beside what is said, and give a handler that speaks in a
group a pause and a lower rate limit, as the one above has. Group chat
has no mark of an automatic response: two bots in one group that answer
each other go on until the [rate limit](#rate-limit) disables the
handler, 50 lines later. A test on `$ev.group.name` does not hold for a
notice of a group the bot does not list, whose name it does not know;
`$ev.group in $groups` and a test by the UUID need no name.

#### Money

A `money` event fires for every transaction the bot records in the
[transactions file](#payments), with or without a `[payments]` table:
`money:received` when the avatar was paid, `money:spent` when it paid
otherwise than by `pay` (from a viewer on the same account, say),
`money:paid` for the bot's payment or a group's fee that the grid
confirmed, `money:failed` for a transaction the grid reports as failed,
and `money:unconfirmed` for the bot's payment that the grid neither
confirmed nor refused within 15 seconds. It fires when the bot learns the
outcome, after the answer of `pay`, and does not wait for a name.

| Field | Type | Holds |
|---|---|---|
| `kind` | `TransactionKind` | `paid`, `unconfirmed`, `failed`, `received` or `spent`: the last word of the event's name |
| `amount` | `amount` | The sum |
| `balance` | `int` | The balance the grid reported with it; absent on `money:unconfirmed` |
| `party` | `Avatar` or `Group` | Who paid the avatar or was paid by it: for a payment to an object, its owner. Absent when the transaction names nobody, as a fee for an upload does |
| `object` | `Object` | The object the bot paid, on `money:paid`, `money:failed` and `money:unconfirmed` of a payment to an object only; its `owner` is the `party` |
| `text` | `string` | The line of the transactions file: the grid's, such as `Jane Doe paid you L$5: for the hat`, with the payer's description |
| `code` | `int` | The grid's number for the kind of transaction: `5001` a gift, `5008` a payment to an object, `1004` a group's fee |
| `by` | `SentBy` | Whose command the bot's payment was: `operator` for one through `rslbot ctl`, XMPP or the web interface, a group's fee among them, and `handler` for the `pay` of an action. Absent on every other `money` event, also on a `money:spent` that confirms a payment late |

`party` is an `Avatar` or a `Group`, as `to` of a `sent` event is:
`$ev.party.kind` is `avatar` or `group`, `$ev.party.Avatar` and
`$ev.party.Group` narrow it, and `$ev.party in $friends` takes it as it
is. An avatar's `name` is there only when the bot knows it already: from
a `pay` that found it, or from a message or a lookup before; a group's
when it is one of the avatar's groups. The row the file gets a few
seconds later has the names the lookup found.

This handler thanks an avatar that tips the bot L$10 or more, once an
hour for each avatar:

```toml
startup = '''
handler tips event money:received
handler tips filter add $ev.amount >= 10
handler tips filter add $ev.party.kind == avatar
handler tips pause period 1h
handler tips pause key $ev.party.Avatar
handler tips action im $ev.party.Avatar "Thank you for the tip!"
handler tips enable
'''
```

And this one tells Jane Doe of every transaction, with the line the
transactions file gets:

```toml
startup = '''
handler ledger event money
handler ledger action im "Jane Doe" $ev.text
handler ledger enable
'''
```

When John Roe pays the avatar L$5 with the description `for the hat`,
Jane Doe gets `John Roe paid you L$5: for the hat`.

No `money` event fires for the answer to a request for the balance, for
a report the grid sends twice, for a `pay` that is refused before
anything is sent, for the rows of the transactions file read back at
startup, nor for a payment recorded as `unconfirmed` because the bot
stops.

**Anyone can fire a handler for `money:received` by paying the avatar
L$1**, and one that answers answers every payment. Test `$ev.amount`,
give it a pause keyed by `$ev.party.Avatar`, as `tips` has, and keep the
[rate limit](#rate-limit), which disables it at 50 firings in a minute.
Further cautions:

* **The payer's name is often absent.** `$ev.party.name` is there only
  for an avatar the bot has met; an action that reads it gives the
  firing up. `$ev.text` names the payer on Second Life.
* **A group can pay the avatar.** `im $ev.party.Avatar ...` then gives
  the firing up, with a line in the log; the test `$ev.party.kind ==
  avatar` keeps the handler quiet instead. `im $ev.party ...` is refused
  by `enable`.
* **One payment can be two events.** A payment that is not confirmed in
  time is `money:unconfirmed`, and `money:spent` when the grid confirms
  it late, as the file has two rows for it. A handler that adds sums up
  should not add both.
* **A handler for `money` sees the bot's own payments too**, and fees
  for uploads and groups: `money:received` is the only one that is
  money coming in. `$ev.by == handler` tells a handler's payment from
  yours, and `$ev.by == operator` yours from a handler's.

#### Pay in an action

An action pays with `pay`, as `rslbot ctl pay` does, only when
`payments.perms` lists `"handler"`:

```
pay AMOUNT avatar AVATAR [-d DESCRIPTION...]
pay AMOUNT object OBJECT
```

* `AMOUNT` is written in digits, or a value of the type `amount`, such
  as `$ev.amount` or a parameter of that type. An `int` is refused by
  `enable`, and a value of 0, such as the `fee` of a free group, is
  refused when the action comes to it.
* `AVATAR` is one word: written out as `im` takes its recipient
  (`rig.owner`, `"Rig Owner"` in quotes, a UUID), or a value of the type
  `Avatar`, such as `$ev.party.Avatar`. `$ev.party`, which may be a
  group, and a `uuid` such as `$ev.party.uuid` are refused by `enable`.
* `OBJECT` is a UUID written out or a value of the type `Object`, such as
  `$ev.sender` of an `im:object` event. An object that does not say
  which it is gives the firing up.
* `-d` or `--desc`, written out after the avatar, starts a description:
  the words after it, written out or `string` values, joined with single
  spaces, at most 127 bytes. A value is never read as that option, and a
  payment to an object takes no description.

Every check of [Payments](#payments) holds: the lists, the limit, the
balance and the transactions file, and RLV holds the description back as
it would an instant message. One limit counts your payments and the
handlers' together.

This handler passes on to Rig Owner whatever the avatar receives, with
the payer's line as the description, and pays nobody else and no more
than L$1000 a day:

```toml
startup = '''
handler forward event money:received
handler forward action pay $ev.amount avatar "Rig Owner" -d passed on: $ev.text
handler forward enable
'''

[logs]
transactions = "transactions.tsv"

[payments]
limit = 1000
limit_renew = "1d"
perms = ["ctl", "handler"]
whitelist = ["Rig Owner"]
```

When Jane Doe pays the avatar L$5 with the description `for the hat`,
Rig Owner is paid L$5 with the description `passed on: Jane Doe paid you
L$5: for the hat`. And this one gives every payer the money back, and
says so once the grid has confirmed it:

```
handler refund event money:received
handler refund action "
  pay $ev.amount avatar $ev.party.Avatar
  im $ev.party.Avatar back
"
handler refund enable
```

The action **waits for the payment**, as `rslbot ctl pay` does, and goes
on when the grid has confirmed it. A payment the grid refuses, or does
not confirm within 15 seconds, is a refused command: the action has
failed and starts no pause, unless the `pay` has `try` in front. A
payment that was not confirmed may have gone all the same: a
`money:unconfirmed` event fires, and a `money:spent` when the grid
confirms it later.

**A handler's payment waits its turn.** While a payment or a group's fee
waits for the grid, a handler's `pay` is held, and carried out when that
one is answered, with every check made then: a limit that was free when
the handler gave it may be used up by then. Two handlers that pay for one
event pay one after the other. Your own `pay` meanwhile is refused at
once, as before. A `pay` that still waits when the avatar is logged off
is refused, and one that waits when the bot stops is dropped unsent.

**Only a handler for `money:received` pays among the handlers for
`money`.** A payment of the bot fires `money:paid`, `money:failed`,
`money:unconfirmed` or `money:spent`, and a handler for one of these, or
for the family `money`, would pay again for its own payment: `enable`
refuses it, saying that only a handler for `money:received` pays among
the handlers for `money`. A handler's own payment fires its `money`
event, with `by` as `handler`.

Cautions:

* **Anyone who can cause a handler's event can make it pay**: with an
  instant message, a line of chat, a payment of L$1. Keep a `limit`, and
  a `whitelist` where the payee is always the same; with `handler` in
  `perms` and `limit = "unlimited"` the bot warns at startup.
* **Two bots that give money back to each other pay each other without
  end**, until the rate limit disables the handler at 50 firings in a
  minute or the limit runs out. Do not give money back to an avatar that
  may be a bot.
* **A handler that pays what it received keeps none of it**, and two such
  handlers pay twice what one payment brought in.
* **A handler's `pay` can wait long**: up to 15 seconds for every payment
  before it that the grid does not confirm. Its further firings wait their
  turn meanwhile.

#### Dialogs

`dialog:buttons` fires for a menu a script shows the avatar
(`llDialog`), and `dialog:text` for a box to type into (`llTextBox`):
one event for every dialog the bot reads, when it begins to wait (see
[Script dialogs](#script-dialogs)), whatever RLV holds. `dialog` stands
for both. `dialog_closed:answered` and `dialog_closed:ignored` fire when
a dialog is answered or ignored, whoever did it: you, an XMPP owner, the
page or a handler; `dialog_closed` stands for both, and is no `dialog`
event. A dialog that a newer one of its object and channel replaced, or
that went with the session, fires no `dialog_closed`, nor does an answer
that was refused.

| Field | Type | On | Holds |
|---|---|---|---|
| `number` | `int` | `dialog` | The dialog's number, as `dialog list` gives it |
| `object` | `Object` | `dialog` | The object that showed it: `uuid`; `name`; `claimed_owner`, the owner's name as the dialog gives it; and `owner`, an `Avatar` or a `Group`, present only when the dialog gives the owner's UUID |
| `text` | `string` | `dialog` | What the dialog says, line ends included |
| `channel` | `channel` | `dialog` | Where the answer is said |
| `kind` | `DialogKind` | `dialog` | `buttons` or `text` |
| `buttons` | `list<string>` | `dialog` | The labels, in the dialog's order; none for a text box |
| `dialog` | `Dialog` | `dialog_closed` | The dialog, with the fields above: `$ev.dialog.object.name` |
| `answer` | `string` | `dialog_closed` | What was sent; absent for an ignored dialog. The empty text a text box was answered with is an answer |
| `by` | `SentBy` | `dialog_closed` | `handler` for a handler's command, `operator` for any other |

In a handler for a `dialog` event `$ev` is the dialog itself, a value of
the type `Dialog`. It has no written form, and no test and no pause key
takes it as a whole: a pause is keyed by one of its fields, such as
`$ev.object`. An action answers it, or closes it without an answer:

```
dialog answer $ev LABEL [INDEX]
dialog ignore $ev
```

* The dialog is `$ev` and nothing else: `dialog answer 6 Yes` and
  `dialog answer last Yes` are refused when the action is set, since a
  number, `last` or an object can name another dialog than the one the
  event tells of. The bot answers the dialog by its number.
* `LABEL` is one word, written out or a `string` value: a button's label,
  or the text for a text box. `INDEX`, the button's place counted from 0,
  is written in digits or is an `int` value. They are read as `rslbot ctl
  dialog answer` reads them: `dialog answer $ev "" 0` presses the first
  button. A label of two words is quoted: `dialog answer $ev open sesame`
  is refused, since `sesame` is no index. `$ev.buttons` is no label, and
  an `int` parameter neither.
* RLV holds an answer back as it holds yours, on channel 0 while
  `sendchat` or a `redirchat` is held. `dialog ignore` sends nothing and
  is held to nothing.
* An answer that is refused, for no button of that label or for RLV,
  ends the action, and the dialog goes on waiting for you.
* **A dialog that no longer waits when the firing's turn comes drops
  the firing**: you or another handler answered it, or its object sent a
  newer one on the same channel, which fires again. The firing leaves no
  line and does not count towards the rate limit, so of two handlers
  that answer one menu the first does. A dialog that stops waiting while
  the action runs has its `dialog answer` refused: `dialog 6 was
  answered`.
* A handler for `dialog_closed` uses neither command: `enable` refuses
  it, saying that a handler for `dialog_closed` answers no dialog.
* A handler's answer fires `dialog_closed:answered` with `by` as
  `handler`; `$ev.by == operator` tells your answers from the handlers'.

These handlers sit the avatar down when a seat of Jane Doe's asks, give
her door its code, and tell Rig Owner of every dialog that is left for
you:

```toml
startup = '''
global trusted type set<Avatar>
global trusted add "Jane Doe"

handler seat event dialog:buttons
handler seat filter add $ev.object.owner in $globals.trusted
handler seat filter add $ev.buttons contains Yes
handler seat action dialog answer $ev Yes
handler seat enable

handler door event dialog:text
handler door param code type string
handler door param code set "open sesame"
handler door filter add $ev.object.owner in $globals.trusted
handler door filter add $ev.text contains code
handler door action dialog answer $ev $params.code
handler door enable

handler ask event dialog
handler ask action im "Rig Owner" $ev.object.name asks: $ev.text
handler ask enable
'''
```

`ask` comes after the other two, and its firing for a dialog that one of
them answered is dropped: Rig Owner hears of a menu of John Roe's, of
one of Jane Doe's without `Yes`, and of one whose answer RLV held back,
and of none that was answered. The operator log has, for the seat:

```
handler seat: acting on dialog:buttons
handler: dialog answer: answered dialog 6 of Bench <...> with "Yes"
```

Cautions:

* **Any object near the avatar can show it a dialog**, and a handler that
  answers `Yes` to every menu agrees to whatever a script asks. Test the
  owner and the buttons, as `seat` does. A simulator that does not give
  the owner's UUID leaves `$ev.object.owner` absent: the test does not
  hold, and the dialog waits for you.
* **A script that answers every answer with a new menu fires the handler
  without end**, until the rate limit disables it at 50 firings in a
  minute. A pause keyed by the object answers its first menu only:

  ```
  handler seat pause period 1m
  handler seat pause key $ev.object
  ```
* **An answer on channel 0 is said in local chat**, where everyone near
  hears it, and RLV may refuse it: the refusal is the handler's line in
  the log, and the dialog goes on waiting.
* **`contains` on `buttons` is "one of"**: `$ev.buttons contains Ye` does
  not hold for the button `Yes` (see [One of a list's
  values](#one-of-a-lists-values)).
* **A menu sent again is another dialog**: the handler acts on the newer
  one, and the firing for the one it replaced is dropped.

#### The avatar and its session

These events tell what happened to the avatar itself. They fire whatever
caused it: the simulator, another avatar, you, an XMPP owner, a forced
RLV command, a handler, or a step the bot takes by itself, such as
sitting the avatar back on its seat. None of them carries `by`, and
`enable` refuses a test on `$ev.by` in a handler for them. The
`teleport`, `region` and `sit` events of a movement an action began are
the one exception: they are handed to no handler of the startup script,
see [Movement in an action](#movement-in-an-action).

| Event | Fires | Fields |
|---|---|---|
| `session:login` | When the avatar is in a region for the first time after a login, before `region:entered` | `region`, a `string`: the region's name |
| `session:lost` | When a session ends that the bot did not end itself: the avatar was logged off the grid, the simulator went away. Not when the bot stops | `reason`, a `string` |
| `region:entered` | Each time the avatar has arrived in a region: after a login, a teleport to another region or a crossing | `region`, a `string` |
| `region:left` | When the avatar leaves a region for another; not when the session is lost | none |
| `teleport:arrived` | When a teleport inside the region has finished; one to another region fires `region:left` and `region:entered` instead | none |
| `teleport:failed` | When the grid says a teleport failed | `reason`, a `string` |
| `sit:seated` | Each time the simulator confirms a sit on an object, a sit on the same seat again among them | `object`, a `uuid`: the prim the simulator named, which in a linkset may be another than the one asked for; `requested`, a `uuid`: the object the bot asked to sit on, absent for a sit that was not the bot's own, such as one a script forced |
| `sit:stood` | When the avatar, which was seated on an object, no longer is; not after a sit on the ground, which fires no `sit` event | none |
| `sit:failed` | When a sit the bot asked for fails | `reason`, a `string` |
| `attachment:attached` | When an item of the inventory shows on the avatar that the bot did not know to be on it: one for each attachment at a login | `item`, a `uuid`: the inventory item; `point`, an `int`: the attachment point's number, as `attach` takes it |
| `attachment:detached` | When such an item is gone from it, by `detach` or by its own script | `item`, `point` |
| `friend:begun` | When an avatar accepts the avatar's offer of friendship (`addfriend`); not for an offer the bot accepts, which is a `request:friend` | `avatar`, an `Avatar` |
| `friend:ended` | When a friend ends the friendship | `avatar` |
| `friend:online` | When the simulator says a friend that shows its status came online: one for each such friend at a login | `avatar` |
| `friend:offline` | When it says such a friend went offline | `avatar` |
| `alert` | For every text the simulator sends for the avatar's user to read, as the log writes `simulator alert: ...` | `text`, a `string` |

A handler made for a family reads what only some of its events carry as
a field that is absent on the others: `$ev.reason` of `teleport` is
absent on `teleport:arrived`, and `$ev.object` of `sit` on `sit:stood`.
The bot remembers what the avatar wears from region to region, so the
other region, which shows the attachments again, fires no event for
what stayed on. It forgets that, whether the avatar was seated and who
was online when the session ends, and fires nothing for it. A friend's
`$ev.avatar.name` is there only when the bot has met the avatar before.

This handler tells your own account, here `Rig Owner`, when the
simulator announces a restart of the region:

```toml
startup = '''
handler restart event alert
handler restart filter add $ev.text contains restart
handler restart action im "Rig Owner" $ev.text
handler restart enable
'''
```

This one greets a friend who comes online, at most once an hour for each
friend:

```toml
startup = '''
handler welcome event friend:online
handler welcome pause key $ev.avatar
handler welcome pause period 1h
handler welcome action im $ev.avatar "Welcome back"
handler welcome enable
'''
```

And this one says a line in local chat after each login, and none after
a teleport:

```toml
startup = '''
handler hello event session:login
handler hello action say back in $ev.region
handler hello enable
'''
```

Cautions:

* **A login fires many events at once**: one `friend:online` for each
  friend online and one `attachment:attached` for each attachment worn.
  A handler that acts on every one of them reaches the [rate
  limit](#rate-limit) with more than 50 and is disabled, and the log
  says `handler count: disabled by its rate limit of 50 in 1m; ...`.
  Give it a pause keyed by `$ev.avatar`, a filter, or a `handler NAME
  rate limit` of its own.
* **A handler for `session:lost` can send nothing**: the avatar is not
  connected. Its `im` is refused, the log says
  `handler lost: im Rig Owner lost refused: the avatar is not connected to a region`,
  and the handler stays enabled. It can still reset a pause with
  `handler NAME pause reset`, and a handler written in Rust can act on it.
  **Nor can one for `region:left`**: the avatar is between two regions
  when it fires, and a `say` or an `im` is refused the same way. Act on
  the `region:entered` that follows instead.
* **`session:login` and `region:entered` both fire after a login**, in
  that order: make a handler for the first to hear of logins, for the
  second to hear of every arrival.
* **`sit:seated` fires for each confirmation**, a second sit on the same
  seat among them. A pause keyed by `$ev.object` keeps a handler to the
  changes.
* **An attachment that goes while the avatar changes region is not
  reported as gone**, by the grid nor by a viewer: no
  `attachment:detached` fires for it, and the bot counts it as worn until
  the session ends.
* **These events fire for what a handler caused**, but for the
  movements of an action: a handler that accepts a teleport offer with
  `accept $ev` fires no `region:left` and `region:entered` for the
  handlers when the avatar arrives, see [Movement in an
  action](#movement-in-an-action). Nor does an action's `attach`, `wear`
  or `detach` fire `attachment` events for the handlers while it waits,
  see [More commands in an action](#more-commands-in-an-action). No
  command of an action ends a friendship.

#### Avatars that come and go

These two events tell of the other avatars in the region. They are read
off [`$nearby.avatars`](#lists-the-bot-keeps): an avatar has arrived when
that list has come to hold it, and has left when it holds it no longer.

| Event | Fires | Fields |
|---|---|---|
| `avatar:arrived` | When another avatar is in the list of the region's avatars and was not when the bot last knew the list | `avatar`, an `Avatar`: the avatar that came |
| `avatar:left` | When another avatar was in that list and is no longer: it left the region or logged out | `avatar`: the avatar that went |

`avatar` stands for both. As the list is, they are for the whole region,
however far from the avatar, and for no region next to it; the bot's own
avatar fires neither. `$ev.avatar.name` and `$ev.avatar.display_name` are
ready when the bot knows the avatar's names already. Otherwise a handler
that reads them waits for the grid, as for any [lazy
field](#lazy-fields), and gives the firing up when the lookup fails. Of
another avatar there is no state: `enable` refuses `$ev.avatar.state`,
which only `$me` has. Since the events agree with the list,
`$ev.avatar in $nearby.avatars` holds on `avatar:arrived`, and
`$ev.avatar not in $nearby.avatars` on `avatar:left`.

The avatars already in a region when the avatar arrives there, by a
login, a teleport to another region or a crossing, fire nothing: the
first list the bot learns there is only taken in. Those it leaves behind
fire no `avatar:left`, and neither do those of the region it was in when
its session was lost. A teleport inside the region starts nothing anew:
who came or went while it was under way fires once it has ended.

While [RLV](#rlv) hides the list, by `shownearby` or by a `shownames`,
`shownames_sec` or `shownametags` that hides an avatar in the region,
neither event fires, and an [override](#override) exempts nothing of it.
Once the list is known again in the same region, the bot compares it with
the list it knew last: an avatar that came meanwhile fires
`avatar:arrived` then, which may be minutes after it came, and one that
went fires `avatar:left`. One that came and went meanwhile fires
nothing. Under RLV the event tells when the bot was let know, not when
the avatar came.

This handler greets each avatar that arrives, at most once an hour for
each:

```toml
startup = '''
handler greet event avatar:arrived
handler greet pause key $ev.avatar
handler greet pause period 1h
handler greet action im $ev.avatar Welcome
handler greet enable
'''
```

The pause matters: an avatar that walks back and forth over the border of
the region arrives each time it comes back, and so does one whose viewer
crashed and logged in again. `handler greet filter add $ev.avatar in
$friends` greets your friends only, and an action that names the avatar
waits for its name:

```
handler hello event avatar:arrived
handler hello action say Welcome, $ev.avatar.name
handler hello enable
```

asks the grid for the names of an avatar the bot does not know, and says
`Welcome, Ann Poe` once they have come. This one tells your own account
when a member of staff, in its set `staff`, leaves the region:

```
handler gone event avatar:left
handler gone param staff type set<Avatar>
handler gone param staff add jane.doe
handler gone filter add $ev.avatar in $params.staff
handler gone action im "Rig Owner" $ev.avatar.name
handler gone enable
```

Cautions:

* **Many arrivals at once count against the [rate limit](#rate-limit)**:
  each avatar is an event of its own. A greeter without a pause that 60
  avatars arrive for within a minute greets 50 of them and is disabled,
  and the log says
  `handler greet: disabled by its rate limit of 50 in 1m; ...`.
* **An avatar that walks over the border fires each time**, as above; a
  pause keyed by `$ev.avatar` is the answer.
* **They fire whatever a handler did before**: an avatar a handler offered
  a teleport with `sendtp` fires `avatar:arrived` when it comes, and a
  handler for it acts on it.

#### The avatar's state as an event

`state` fires each time the bot finds the avatar's state another than it
was: another region, another position, sitting otherwise or on another
seat. It says what is, not what happened, and fires several times a
second while the avatar falls or a seat carries it. A handler is made for
it as for any event, `handler fall event state`, and reads two fields,
each an `AvatarState` as [`$me.state`](#the-bots-own-avatar) is, or
absent:

| Field | Holds |
|---|---|
| `state` | The avatar's state as it is. Absent when the session is lost |
| `old` | The state of the event the handler was last handed. Absent on the event of a login |

They are read through their fields: `$ev.state.sitting == ground`,
`$ev.state.position.z < 20`, `$ev.state.region != $ev.old.region`,
`$ev.state.seat.owner == $me`. As a whole they are compared with nothing
and stand in no pause key: `$ev.state == $ev.old` and `pause key
$ev.state` are refused by `enable` naming `AvatarState`, where `pause key
$ev.state.region` is taken. `is null` and `is not null` test either.

**The pace.** A handler for `state` is handed at most one `state` event
within its pace, `1s` unless `handler NAME rate pace DURATION` sets
another. An event that fires when it was handed none within its pace is
handed to it at once. The changes that come sooner are not lost: when
the pace has passed, the handler is handed one event with the state as
it then is, though no event fires then. `rate pace 0` hands it every
event that fires while it is free. The command works on an enabled
handler too, and is refused for a handler of an event that is neither
`state` nor [`timer`](#timers):

```sh
rslbot ctl handler fall rate pace 5s
```

```
handler fall: pace 5s
```

```
the handler `greet` is for `im:avatar`: only a handler for `state` or `timer` has a pace
```

`handler NAME show` gives the pace of a handler for `state` after its
rate limit, as `pace: 1s`, and that of a handler for `timer`; it names
none for a handler of another event.

* **`old` is what the handler was last handed**, not the state of the
  bot's last look. The changes within a pace fold into one event, whose
  `old` is the state of the event before it, so a test of `$ev.old`
  against `$ev.state` sees every change that lasted: a fall past 20
  metres between two events is seen by `$ev.state.position.z < 20` with
  `$ev.old.position.z >= 20`. `$ev.time` is when the bot saw the last
  change the event tells of.
* **A change that did not last is not seen.** When the state is back,
  within the pace, to the one the handler was last handed, it is handed
  nothing: a sit on the ground and a stand within a second are not seen.
  `sit:seated`, `sit:stood` and `moved:sit` tell what happened.
* **One event at a time.** While an event a handler was handed waits for
  its filter, waits its turn or is carried out, a `sleep` of its action
  among it, the handler is handed no other. It gets the state as it is
  once it is free and its pace has passed, not every state on the way. A
  command of its action that went on by itself (`spawn`) does not keep it
  waiting.
* **`$ev.state` and `$me.state` differ during a teleport**: `$me.state`
  is absent while the avatar is between regions, and `$ev.state` is what
  the event says. Read `$ev.state` in a handler for `state`.
* **A test on a field of an absent state does not hold.**
  `$ev.state.region != $ev.old.region` does not hold on the event of a
  login, whose `old` is absent. `filter expression $ev.old is null or
  $ev.state.region != $ev.old.region` holds there too.
* **A handler that does not act forgets.** `disable`, its rate limit and
  a disabled handler it depends on make it forget the state it was last
  handed and the event it was owed. Enabled again, it is handed the next
  event at once, with the bot's `old`, and nothing of what changed
  meanwhile.
* A handler written in Rust is handed every `state` event.

These handlers tell Rig Owner when the avatar sits down on the ground and
when it drops below 20 metres:

```toml
startup = '''
handler ground event state
handler ground filter add $ev.state.sitting == ground
handler ground action im "Rig Owner" ground
handler ground enable
handler low event state
handler low filter add $ev.state.position.z < 20
handler low filter add $ev.old.position.z >= 20
handler low action im "Rig Owner" low
handler low enable
'''
```

**A handler for `state` may move the avatar**: `tp`, `tplm`,
`requesttp`, `sit`, `stand` and `home` are taken in its action, unlike in
one for `moved`. It is handed the state its own command brought about,
after its firing has ended, so it needs a filter on the state it wants
to end. `up` stands the avatar up whenever it sits on the ground, and
does not act on the state its stand brings about; `back` sits it again
on the seat it was taken off:

```toml
startup = '''
handler up event state
handler up filter add $ev.state.sitting == ground
handler up action stand
handler up enable
handler back event state
handler back filter add $ev.old.sitting == object
handler back filter add $ev.state.sitting == none
handler back action sit $ev.old.seat
handler back enable
'''
```

Two handlers that undo each other, or one without such a filter, act for
as long as they keep the avatar moving, at most once in a pace each,
until you disable one or a rate limit does; each firing has its line in
the log. **With the defaults, a handler without a test acts on up to 60
events a minute while the avatar keeps moving, so its rate limit of 50
disables it within the minute.** Give it a filter, `rate pace 2s`, or a
`rate limit` of its own.

#### Timers

`timer` fires because time has passed, and nothing else: a handler for it
is handed a `timer` event each time its pace has passed. The pace is set
with `rate pace`, as for a handler for `state`. This handler says a line
every hour while the avatar is online:

```toml
startup = '''
handler hourly event timer
handler hourly rate pace 1h
handler hourly filter add $me.online == true
handler hourly action say Still here.
handler hourly enable
'''
```

The event carries `type` and `time` and nothing else: `enable` refuses
`$ev.sender` in such a handler, naming `sender` and `timer`. The filter,
the pause, the parameters, the lists and the action read `$me` and the
rest as any handler's do, as they are when the event is handed over.

* **The first event comes a pace after `enable`**, not at it: `hourly`
  enabled at noon says its line at one, at two and at three o'clock. A
  startup script enables its handlers before the login, and an operator
  who disables and enables a handler would set it off each time. For
  something done at once there are `session:login`, `region:entered` and
  `placed`.
* **No pace until one is set.** A handler made for `timer` has none,
  `show` gives `pace: none`, and `enable` refuses it:

  ```
  the handler `hourly` is for `timer` and has no pace; `handler hourly rate pace DURATION` gives it one
  ```

  ```sh
  rslbot ctl handler hourly rate pace 1h
  ```

  ```
  handler hourly: pace 1h
  ```

  `0` is refused, and the shortest pace is `1s`:

  ```
  `0` is no pace for `hourly`: the pace of a handler for `timer` is longer than `0`, `1s` or more
  ```

  A pace set on an enabled handler applies at once: the next event comes
  when the new pace has passed since the last one, or since the handler
  began to act, and at once where that has passed already. A handler whose
  event is changed to `timer`, or away from it, has the pace a new handler
  for its new event has: none for `timer`, `1s` for `state`.
* **Each handler has its own timer.** Two handlers with the same pace
  count each from when it began to act; none is shared, and none has a
  name.
* **It counts without a session**: before the first login, while the
  session is lost, and over a login. The event is handed over there too,
  and an action that needs the avatar is refused as the control socket
  refuses it between logins; the action has failed, the log says so, and
  the next event comes a pace later:

  ```
  handler hourly: say Still here. refused: the avatar is not connected to a region
  ```

  That is what the test `$me.online == true` above is for; a test on
  `$me.state` serves as well.
* **What stops the count.** `disable`, its rate limit and a disabled
  handler it depends on make it forget the count, and any event that
  waits. Enabled again, it waits a whole pace: `hourly` enabled at noon,
  disabled at 12:50 and enabled at 12:55 acts first at 13:55. Nothing of
  it is kept when the bot stops: a restarted bot counts from when its
  startup script enabled the handler.
* **One event at a time.** While an event a handler was handed waits for
  its filter, waits its turn or is carried out, a `sleep` of its action
  among it, the handler is handed no other. Free again with its pace
  passed, it is handed one event, not one for each pace that passed: the
  missed ones are not made up. A command of its action that went on by
  itself (`spawn`) does not keep it waiting. A pass of the bot that comes
  a little late does not move the events after it: a handler enabled at
  12:00:00 with the pace `1m` and handed its event at 12:01:02 is handed
  the next at 12:02:00. One that comes a whole pace late or more, behind
  a slow action or after the machine slept, is handed over once, and the
  count goes on from then.
* **Once a day where the avatar is**: a short pace, a test and a pause.
  `daily` looks each minute whether the avatar is in `Club`, greets it on
  the first event there, and not again for a day:

  ```toml
  startup = '''
  handler daily event timer
  handler daily rate pace 1m
  handler daily pause period 1d
  handler daily filter add $me.state.region == Club
  handler daily action say Hello, Club.
  handler daily enable
  '''
  ```

* **The pace against the rate limit.** Each event the filter lets
  through counts against the [rate limit](#rate-limit) as any firing
  does. With the default limit of 50 in `1m`, a pace of `1s` disables the
  handler on its 51st event, and the log names it and its limit. Give it
  a longer pace or a `rate limit` of its own.
* **A pace is no time of day.** A pace of `1d` counts from `enable`, not
  from midnight. `$ev.time` says when the event was handed over, and
  `zone()` reads its hour: see [The time of day](#the-time-of-day).
* A handler written in Rust is handed no `timer` event: it keeps time
  through its deadline.

#### The time of day

A `time`, the `time` of every event and the `sent_at` of a stored message,
is a moment and has no hour of its own: the hour depends on where the clock
stands. `zone(ZONE)` after it reads it in a time zone, and a field after
that is a part of it, an `int` or a `Weekday`, that stands wherever a value
of its type does: in a test, in an expression and as a pause key.

This handler says good morning once a day at eight by the time of Second
Life. It looks each minute, and its pause keeps it from saying it again
within the hour:

```toml
startup = '''
handler morning event timer
handler morning rate pace 1m
handler morning filter add $ev.time.zone(SLT).hour == 8
handler morning pause period 1h
handler morning action say Good morning
handler morning enable
'''
```

It says it at the first event from 08:00 on: after 16:00 UTC in winter and
after 15:00 UTC in summer. More:

```
# At night where the host is: an answer of its own.
handler night filter expression $ev.time.zone(local).hour >= 22 or $ev.time.zone(local).hour < 6

# Only on working days.
handler office param workdays type set<Weekday>
handler office param workdays add mon tue wed thu fri
handler office filter add $ev.time.zone(UTC).weekday in $params.workdays

# Once a day for each avatar: the day is a pause key.
handler greet pause key $ev.sender $ev.time.zone(UTC).day
handler greet pause period 1d

# A message stored while the avatar was offline, sent before 06:00.
handler early filter add $ev.sent_at.zone(UTC).hour < 6

# The hour in a message.
handler clock action say It is $ev.time.zone(SLT).hour.into<string>() o'clock
```

A zone is written in one of five forms:

| ZONE | Is |
|---|---|
| `UTC` | The time the logs are written in |
| `SLT` | The time of Second Life, which is that of `America/Los_Angeles` |
| `local` | The zone the host the bot runs on is set to (`TZ`, or `/etc/localtime`), read each time the value is read |
| `+HH:MM`, `-HH:MM` | An offset from UTC: `+01:00`, `-08:00`, `+05:30`. HH is 00 to 23 and MM 00 to 59 |
| A name | A name of the time zone database: `Europe/Warsaw`, `Asia/Tokyo` |

* **Written out, quotes or not.** `zone(SLT)` and `zone("SLT")` are the
  same, and `show` gives the zone without quotes. In [braces](#values) it
  may have blanks around it, `${ev.time.zone( "UTC" ).hour}`. A zone is no `$` value,
  so `zone($params.tz)` is refused, and neither is `zone()`, empty.
* **Checked where it is written.** A zone that is none is refused by the
  command that writes it, in a test, a pause key and an action alike, and
  the handler is left as it was:

  ```
  `$ev.time.zone(Mars/Olympus).hour`: `Mars/Olympus` is no time zone the time zone database has: a zone is `UTC`, `SLT`, `local`, an offset such as `+01:00` or a name such as `Europe/Warsaw`
  ```

  ```
  `$ev.time.zone(+1).hour`: `+1` is no time zone: an offset is `+HH:MM` or `-HH:MM`, with HH from 00 to 23 and MM from 00 to 59, as `+01:00`
  ```

* **Summer time.** `SLT`, `local` and a named zone follow summer time as
  the database has it; `UTC` and an offset are the same all year. On the
  night the clock goes forward an hour is skipped, and a handler on that
  hour does not act that day; on the night it goes back an hour comes
  twice, and a handler on it with a pause of an hour acts twice. That is
  what the clock on the wall does. A handler that must not care uses `UTC`
  or an offset.
* **No part without a zone.** `$ev.time.hour` is added, and `enable`
  refuses it:

  ```
  test 1 of `y`: `$ev.time.hour`: a `time` has no `hour`: the parts of a moment are read in a time zone, with `zone()`, as in `$ev.time.zone(UTC).hour`
  ```

  `zone()` follows a `time` only, one field of a `localtime` follows it,
  and nothing follows that field.
* **A local time as a whole** is tested with `is null` and `is not null`
  only: for a message that was not stored, `$ev.sent_at.zone(UTC) is
  null` holds. `==`, a pause key and an argument of an action refuse it;
  compare its parts.

  ```
  test 1 of `b`: `$ev.time.zone(UTC)` is a `localtime`, which no test compares
  ```

* **A `Weekday` has no order**: `==`, `!=`, `in` and `not in` take it,
  `<` does not. A list of the type `Weekday` holds the seven names, and
  `list workdays add monday` is refused:

  ```
  `monday` is not a `Weekday`: the names are `mon`, `tue`, `wed`, `thu`, `fri`, `sat`, `sun`
  ```

* **No hour as text yet.** A part is an `int`: `hour == eight` is
  refused, and so is an action that says it, since `say` asks for a
  `string`:

  ```
  the action of `hour`: `say $ev.time.zone(UTC).hour`: `$ev.time.zone(UTC).hour` is an `int`, and a `string` is asked for there
  ```

  A time such as "08:30" is no value either, and "before 08:30" is two
  tests: `hour < 8`, or `hour == 8` and `minute < 30`.
* **A host without a time zone database**, such as a bare container,
  reads `UTC` and offsets only, and refuses the others where they are
  written, saying so:

  ```
  `$ev.time.zone(SLT).hour`: `SLT`: the host the bot runs on has no time zone database, so no `SLT` and no zone by name; a zone here is `UTC` or an offset such as `-08:00`
  ```

  Installing the host's `tzdata` package cures it. An `rslbot` built
  without the feature `timezones` reads the same two forms (see [Building
  without time zones](#building-without-time-zones)).

#### Movement in an action

`tp`, `sit`, `stand` and `home` in an action move the avatar as the
commands of those names do, see [Moving, and staying
put](#moving-and-staying-put) and [Holding a place](#holding-a-place):

| Command | In an action |
|---|---|
| `tp LOCATION` | A value of the type `Location`, such as `$ev.location` of `placement`: the region and the position. It is the whole place, and nothing follows it |
| `tp POSITION [REGION...]` | A value of the type `Vector`, such as `$ev.old.position` of `state`, as X, Y and Z, then the region |
| `tp X Y [Z] [REGION...]` | X and Y each written out, and read as `rslbot ctl tp` reads them, or a value of the type `float`, such as `$params.x`. The third argument is Z when it is a number written out or a `float` value, and starts the region's name otherwise, a `string` value among it. A region without Z is reached at the height the avatar has |
| `sit OBJECT`, `sit ground` | The object is a UUID written out or a value of the type `Object`, such as `$ev.sender` of `im:object`. A name, and a `uuid` value such as `$ev.object` of `sit:seated`, are refused. An object that does not say its UUID gives the firing up |
| `stand`, `home` | Take no argument |

**The first argument of a `tp` picks its form, by its type.** In each
form the region is the words after the position, each written out or a
`string` value, joined with single spaces: `tp 128 128 25 $params.place`,
`tp $ev.old.position $ev.old.region`. Without a region the avatar stays
in the one it is in. The value after X and Y is read by its type, never
by what it holds: with `place` a `float` of `25`, `tp 128 128
$params.place` goes to the height 25 in the region the avatar is in; with
`place` a `string` of `25`, to the region named `25` at the height the
avatar has.

What is written out is checked when the action is set, where X is
written out: `tp north 128`, `tp 128` and `tp` are refused there with the
error `rslbot ctl tp` gives. The types of the values are known when the
handler is enabled, and `enable` checks them: it refuses a `tp` whose
values make none of the three forms, naming the value, its type and what
is asked for there.

```
$ rslbot ctl handler keep action tp '$ev.location' Home
handler keep: action: tp $ev.location Home
$ rslbot ctl handler keep enable
rslbot: the action of `keep`: `tp $ev.location Home`: a `Location` is the whole place of a `tp`: nothing follows `$ev.location`
```

An `int` is no coordinate: `tp $params.x 128 25` with `x` of the type
`int` is refused with `` `$params.x` is an `int`, and a `float` is asked
for there ``. `tp $ev.sender` in a handler for `im:avatar` is refused
with `` `$ev.sender` is an `Avatar`, and a place is asked for there: a
`tp` starts with a `Location`, a `Vector`, or X and Y as numbers or
`float` values ``, and `tp $ev.old`, a whole state, naming
`AvatarState`.

`position` of a state is the place in the region; `raw` is not: on a
seat it is relative to the seat, and `tp $me.state.raw` would go to that
place read as a place in the region. Take `position`.

A value that is absent gives the firing up, as everywhere:
`$ev.location` while the bot holds no place, `$ev.old.position` on the
event of a login, which has no old state, and on a seat the simulator has
not placed. The log names the handler and the value: `` handler first:
gave up on state: `$ev.old.position` is absent ``. The numbers are
handed to the `tp` command as the values have them, and it answers for
them as it does for the same numbers written out: a position below the
ground fails the action with its error, `` handler step: tp 128 128 -3
refused: `z` must be a number that is not negative, not "-3" ``.

**A `tp` waits for a teleport under way.** When a firing comes to a
`tp` while the avatar is being teleported, by your `tp`, another
handler's, an accepted offer or RLV, it waits until that teleport has
arrived or failed, 60 seconds at most, and then hands its own over; the
place, and the height of a `tp` without Z, are read then. A `placement`
event of your `tp` comes as that teleport begins, so `keep` below takes
the avatar back once it has arrived. The wait writes no line, and
`disable` ends it. `tplm`, `sit`, `stand`, `home` and `requesttp` do not
wait.

The next command of the action waits for where the avatar ends up:
after a `tp` until it has arrived or the teleport has failed, 60 seconds
at most, and after a `sit` on an object until the simulator has seated
it or refused, 15 seconds at most. A teleport that fails and a sit that
is refused fail the action, with the reason in the log. `stand`,
`sit ground` and `home` are answered at once; `home` when the bot holds
its placement again, before the avatar is back.

**A handler's movement puts the bot in manual mode**, as yours does: a
`tp`, a `sit`, a `stand`, and an `accept $ev` of a teleport offer, once
they are carried out, and a `tplm` and a `requesttp` (see [More commands
in an action](#more-commands-in-an-action)). The bot then leaves the avatar where the handler
put it, and `rslbot ctl status` prints `mode: manual`. `home` in an
action puts it in holding mode again, and the bot takes the avatar back
to the held place and seat. A movement that RLV refuses leaves the mode
as it was. RLV holds a handler's movement as it holds what the bot does
by itself, and an override of yours does not let it through.

**The events of an action's movement are held back.** From the moment
an action's `tp`, `sit` on an object or `accept $ev` of a teleport offer
starts until it is answered, no handler of the startup script is handed
a `teleport`, `region` or `sit` event, the one that tells of its own
arrival, seat or failure among them. Nor is the next `sit:stood` after
such a command, or a `stand` of an action, took the avatar off a seat,
whether the simulator reports it before the arrival or after it. What is
held back is not counted towards a rate limit, does not wait and has no
line in the log. Everything else goes on: an `alert` that comes during a
teleport is handed on. A handler written in Rust, the one that holds the
placement among them, is handed every event. The arrival that `home`
brings about is the bot's own and is handed on. So is the `moved` event
of every movement an action begins, with `by` as `handler` and the
handler's name as `handler`, and the `placement` event it brings about:
see [Movements and the placement](#movements-and-the-placement).

This handler takes the avatar to the club when a trusted avatar asks,
and says so when it is there; another one sends it back:

```toml
startup = '''
# Those who may move the avatar.
global trusted type set<Avatar>
global trusted add "Jane Doe"
handler club event im:avatar
handler club filter add $ev.sender in $globals.trusted
handler club filter add $ev.text == "go club"
handler club action "
  tp 128 128 25 Club
  im $ev.sender I am there
"
handler club enable
handler homeward event im:avatar
handler homeward filter add $ev.sender in $globals.trusted
handler homeward filter add $ev.text == "go home"
handler homeward action home
handler homeward enable
'''
```

This one leaves a region that announces its restart; `rslbot ctl home`,
or `homeward` above, brings the avatar back once the region is up:

```toml
startup = '''
handler leave event alert
handler leave filter add $ev.text contains restart
handler leave action tp 128 128 25 Home
handler leave enable
'''
```

This one takes the avatar to the place the bot holds whenever something
puts the bot in manual mode, your own `tp` among it:

```toml
startup = '''
handler keep event placement
handler keep filter add $ev.mode == manual
handler keep action tp $ev.location
handler keep enable
'''
```

This one takes it back to where it stood in `Target` whenever it leaves
the region:

```toml
startup = '''
handler back event state
handler back filter add $ev.old.region == Target
handler back filter add $ev.state.region != Target
handler back action tp $ev.old.position $ev.old.region
handler back enable
'''
```

**Test a handler that goes back to an old state against a written
region.** With `$ev.state.region != $ev.old.region` in place of the two
tests, `back` would act on the event of its own teleport too, since that
changes the region again, and send the avatar back where it was before
it. Written out as above, the event of its arrival in `Target` does not
pass the second test.

And this one sits on the sofa whenever the avatar arrives in `Home`:

```toml
startup = '''
handler sofa event region:entered
handler sofa filter add $ev.region == Home
handler sofa action sit 0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0
handler sofa enable
'''
```

Cautions:

* **Anyone who can fire the handler can move the avatar.** Nothing but
  RLV holds a handler's movement back: test who sent the message
  against a list, as `club` does, and not only what it says.
* **After a handler has moved the avatar, the bot stays in manual
  mode**, which is what keeps it from taking the avatar straight back.
  Pair every handler that moves the avatar with a way home: a handler
  with `home`, as `homeward` above, or `rslbot ctl home`.
* **A handler that reports every arrival is silent for the arrivals an
  action caused.** Put the report into the action, after its `tp`, as
  `club` does with its message.
* **A `tp` keeps its handler busy for up to 60 seconds**, and its
  further firings wait their turn. The rate limit counts a firing when
  its action starts.
* **A sit the simulator refuses may come as an `alert` as well.** A
  handler for `alert` that sits the avatar would be fired by its own
  refusal until its rate limit disables it: test the alert's text, as
  `leave` does.
* **The stand-up owed to a teleport out of a seat can hide a later
  one.** When the simulator never reports the avatar standing after such
  a teleport, the next `sit:stood`, of your own `stand` say, is held
  back in its place. A `sit:seated` and a lost session make the bot
  forget it.

#### Movements and the placement

A `moved` event fires each time a command that moves the avatar has been
handed to the simulator, whatever comes of it: `moved:tp` for `tp`,
`tplm`, `requesttp`, a teleport to a place on the map and an accepted
teleport offer, `moved:sit` for a sit on an object or on the ground, and
`moved:stand` for a stand. A `placement` event fires when the [placement
mode](#holding-a-place), or what the bot holds the avatar to, is not what
the last one said: after a `persist`, after a movement of yours or a
handler's that puts the bot in manual mode, and after a `home` that puts
it in holding mode again.

| Event | Field | Type | Holds |
|---|---|---|---|
| `moved` | `by` | `SentBy` | Whose command it was: `operator` for yours, an XMPP owner's or the web page's; `rlv` for a forced RLV command; `handler` for a handler's; `bot` for what the bot does by itself, such as accepting an offer for RLV's `accepttp` |
| `moved` | `handler` | `string`, optional | With `by` as `handler`, the name of the handler that gave the command: `placement` for the bot's own steps towards its place, `accept-tp` for an offer the [rules](#permission-requests) accept |
| `moved` | `sender` | `uuid`, optional | With `by` as `rlv`, the object that sent the forced command; absent for your own `rlv cmd` |
| `moved:tp` | `to` | `Location`, optional | Where a `tp` command goes, as it resolved the place; absent on every other teleport: a landmark, an offer, a `requesttp` |
| `moved:sit` | `object` | `uuid`, optional | What the sit is on; absent for a sit on the ground |
| `placement` | `mode` | `PlacementMode` | `holding` or `manual` |
| `placement` | `location` | `Location`, optional | The held location; absent while none is held, before the first login of a config without `region` |
| `placement` | `sit` | `HeldSit` | The held sit state: `object`, `ground`, `stand` or `unchanged` |
| `placement` | `seat` | `uuid`, optional | The held seat, while `sit` is `object` |

A handler for the family `moved` reads `to` and `object` as fields that
are absent on the events without them. In a handler for `moved:stand`,
`$ev.to.region` is refused by `enable`: `` a `moved:stand` event has no
field `to` ``. `object`, `sender` and `seat` are UUIDs: compare them with
a UUID written out, or with `$me.state.seat.uuid`.

A `Location` is a place in a region: `region`, a `string`, and `x`, `y`
and `z`, each a `float`, metres east, north and up. It is read through
its fields, as a `Vector` is: `$ev.location == Home/128/128/25` is
refused naming `Location`, and so is `pause key $ev.location`, where
`$ev.location.region == Home` and `pause key $ev.location.region` are
taken. It is the whole place of a `tp` in an action, `tp $ev.location`
(see [Movement in an action](#movement-in-an-action)), and fits no other
argument: `im "Rig Owner" $ev.location` is refused naming `Location` and
`string`. `is null` and `is not null` test it.

```toml
startup = '''
handler forced event moved:stand
handler forced filter add $ev.by == rlv
handler forced action im "Rig Owner" stood up
handler forced enable
handler alone event placement
handler alone filter add $ev.mode == manual
handler alone action im "Rig Owner" manual
handler alone enable
handler far event placement
handler far filter add $ev.location.region != $me.state.region
handler far action im "Rig Owner" $ev.location.region
handler far enable
'''
```

`forced` tells your account when a collar or a relay stands the avatar
up, and nothing of your own `rslbot ctl stand`. `alone` tells it when the
bot stops holding the avatar in its place, and nothing when a `home`
makes it hold again. `far` tells it when a `persist` holds a place in
another region than the avatar's.

Cautions:

* **A `moved` event comes before the movement is done**: as soon as the
  command has been handed to the simulator. In a handler for `moved:tp`
  the teleport is under way, so `$me.state` is absent, and an `im` or a
  `say` of the action is refused with `the avatar is not connected to a
  region`. An action that is to tell of a teleport sleeps first:

  ```toml
  startup = '''
  handler gone event moved:tp
  handler gone filter add $ev.by == rlv
  handler gone action "
    sleep 10s
    im \"Rig Owner\" teleported by RLV
  "
  handler gone enable
  '''
  ```

  A `requesttp` moves nothing yet, and a sit and a stand have no such
  gap. The same holds for a `placement` event that a teleport brought
  about. A handler that wants to know where the avatar arrived is made for
  `region:entered` or `teleport:arrived`.
* **The bot's own steps are `moved` events too**: each sit and teleport
  the bot gives to bring the avatar back to its place, a sit that fails
  again every 10, 20 and 40 seconds among them, with `handler` as
  `placement`. `$ev.handler is null or $ev.handler != placement` leaves
  them out; `$ev.handler != placement` alone does not hold for a movement
  that has no handler, such as yours.
* **A handler for `moved` moves nothing**: its movement would fire it, or
  another handler for `moved`, again. `enable` refuses `tp`, `tplm`,
  `requesttp`, `sit`, `stand` and `home` in its action, whatever its
  filter: `` the action of `back`: `home`: a handler for `moved` does not
  move the avatar: its movement would fire it, or another handler for
  `moved`, again ``. `sendtp`, `touch` and `im` are taken. A handler that
  is to bring the avatar back is made for `placement`, `teleport:arrived`
  or `region:entered`.
* **A handler for `placement` may move the avatar.** One with `home`
  ends by itself: the bot holds again, the next event has `mode` as
  `holding`, and a second `home` changes nothing. Two that undo each
  other, one with `home` and one with `stand`, go round until the [rate
  limit](#rate-limit) disables one of them.
* **The first `placement` of a run reaches no handler of the startup
  script**: the bot raises it before any of them is enabled. A handler
  learns what is held at the start from `placed` or `session:login`, with
  `$me.state`.
* **`$ev.to.region` and `$ev.location.region` are the region's name as
  the command or the config wrote it**, and `$me.state.region` the name
  the simulator gives. They can differ in letter case, and a test that
  compares them sees that: write the region in the config and in commands
  as `status` shows it, or compare both with `lower()`:
  `$ev.to.region.lower() == $me.state.region.lower()`.
* **A scripted handler named `placement`** gives movements that read as
  the bot's own. Give your handlers other names.

#### More commands in an action

These commands of yours can stand in an action as well, and are carried
out and answered as the commands of those names are:

| Command | In an action | The action goes on |
|---|---|---|
| `tplm ITEM` | Teleports by a landmark of the inventory, see [Moving, and staying put](#moving-and-staying-put) | When the avatar has arrived, or the teleport has failed: 60 seconds at most |
| `requesttp AVATAR [WORD...]` | Asks the avatar for a teleport; the words are the message | When the request is sent |
| `sendtp AVATAR [WORD...]` | Offers the avatar a teleport to where the bot's avatar is, see [Teleport offers](#teleport-offers) | When the offer is sent |
| `addfriend AVATAR [WORD...]` | Offers the avatar friendship; the words are the offer's text, see [Friends](#friends) | When the offer is sent |
| `group invite GROUP AVATAR` | Invites the avatar into the group, which the bot's avatar needs the right to invite into, see [Groups](#groups) | When the invitation is sent |
| `touch OBJECT [--prim NAME] [--face N] [--at U,V]` | Clicks the object, or the prim of it named NAME, once, see [Touching objects](#touching-objects) | When the click is sent |
| `attach ITEM [BODY PART...]` | Attaches the item, to the body part or else to the point the inventory records for it, see [Attachments](#attachments) | When the object shows on the avatar: 30 seconds at most |
| `wear ITEM` | Wears the item, see [Clothing](#clothing) | When the outfit has changed |
| `detach WHAT...` | Takes off an item, what is on an attachment point, or a kind of clothing | When it is gone: 15 seconds at most |
| `anim play ITEM`, `anim stop ITEM` | Starts or stops an animation of the inventory, see [Animations and sounds](#animations-and-sounds) | When the animation is started or stopped |
| `sound ITEM` | Plays a sound of the inventory | When the sound is played |

How their arguments are given:

* **AVATAR** is one word: written out as for `rslbot ctl im`, a name in
  quotes or a UUID, or a value of the type `Avatar`, such as
  `$ev.sender` of `im:avatar` or `$ev.party.Avatar` of `money:received`,
  which goes as its UUID. `$ev.sender` of `im` and of `chat` is a
  `Sender`, which `enable` refuses: it can be an object.
* **The words of a message** are written out or `string` values, joined
  with single spaces: `requesttp "Jane Doe" $params.note now`.
* **GROUP** is given as `group chat` takes it: written out, a name or a
  UUID, or a value of the type `Group`, such as `$ev.group`.
* **OBJECT** is a UUID written out, or a value of the type `Object`, such
  as `$ev.sender.Object` of `chat`. One that does not say its UUID gives
  the firing up.
* **ITEM** is one word written out, a path such as `Objects/Collar` or a
  UUID, or a value of the type `uuid`, such as `$ev.item` of
  `attachment`, or `Item`, such as `$ev.item` of `request:inventory`. A
  `string` is refused: `wear $ev.text` would put on whatever a message
  names. An `Item` that does not say its UUID, as an object's inventory
  offer does not, gives the firing up.
* **The options of `touch`, a body part, a point or kind for `detach`,
  and `play` or `stop`** are written out: `touch $ev.sender.Object --face
  $params.face`, `touch $ev.sender.Object --prim $ev.text` and `anim
  $params.what Dance` are refused when the action is set, and the options
  are read there as `rslbot ctl touch` reads them.

**`tplm` and `requesttp` put the bot in manual mode**, as `tp` does; the
others leave the mode as it is. A `requesttp` is answered when it is sent:
the teleport comes when the other avatar offers it and the bot follows,
up to ten minutes later.

**Events of an action's commands are held back.** A `tplm` holds back the
`teleport`, `region` and `sit` events as a `tp` does, see [Movement in an
action](#movement-in-an-action). From the moment an action's `attach`,
`wear` or `detach` starts until it is answered, no handler of the startup
script is handed an `attachment` event, the one of its own outcome among
them: a handler that puts back what comes off does not fire one that
takes off what goes on. What is held back is not counted towards a rate
limit and has no line in the log. A handler written in Rust is handed
every event. Nothing is held back for a `requesttp` and the teleport
that follows it, a `touch` and what the object does then, an offer, an
animation or a sound.

This handler puts the collar back on when it comes off the neck:

```toml
startup = '''
handler keep event attachment:detached
handler keep filter add $ev.point == 39
handler keep action attach $ev.item
handler keep enable
'''
```

These invite a trusted avatar into `Builders` when it asks, and offer it
a teleport:

```toml
startup = '''
# Those who may ask for an invitation and a teleport.
global trusted type set<Avatar>
global trusted add "Jane Doe"
handler join event im:avatar
handler join filter add $ev.sender in $globals.trusted
handler join filter add $ev.text == "invite me"
handler join action group invite Builders $ev.sender
handler join enable
handler lift event im:avatar
handler lift filter add $ev.sender in $globals.trusted
handler lift filter add $ev.text == "take me"
handler lift action sendtp $ev.sender "This way"
handler lift enable
'''
```

Cautions:

* **`sendtp`, `requesttp`, `addfriend` and `group invite` reach other
  people.** A stranger who can fire such a handler can have the avatar
  offer teleports and friendship and send invitations into its groups.
  Test who asks against a list, as `join` and `lift` do, and not only
  what the message says. The rate limit bounds a flood, at 50 firings a
  minute for each handler unless you set another.
* **Anyone who can fire a handler can make the avatar touch, and change
  what it wears.** Nothing but RLV holds those back.
* **`wear $ev.item` after `accept $ev` puts on what was given.** Test the
  sender: an object worn can hold RLV restrictions over the avatar.
* **A touch starts whatever the object's script does**: a dialog, a
  teleport offer, a payment request. Those come as events of their own,
  to handlers with filters of their own; nothing is held back for a
  touch.
* **An attachment that shows while an action's `attach` runs is held
  back with it**, whatever brought it: the window is 30 seconds at most.
  A handler written in Rust is handed it.
* **What RLV locks on stays on, and what it locks off stays off**, as for
  your own command without an override; the refusal is the handler's
  line in the log.
* **A `tplm` keeps its handler busy for up to 60 seconds, and an `attach`
  for up to 30**, and further firings wait their turn.

#### Sleep and spawn in an action

`sleep` lets time pass between two commands of an action. A handler that
answers an avatar three seconds after its message, and each avatar once a
minute at most:

```
handler greet event im:avatar
handler greet pause period 1m
handler greet pause key $ev.sender
handler greet action "
  sleep 3s
  im $ev.sender hello
"
handler greet enable
```

The duration is written out, or is a value of the type `duration`:
`sleep $params.delay` with `handler greet param delay type duration` sleeps
as long as `delay` says when the firing gets to it. A sleep needs no
session and no RLV restriction holds it back: a kick in the middle neither
ends nor lengthens it, and the command after it is carried out, or
refused, as it is then. It writes no line, and starts no pause.

While a firing sleeps, its handler carries out no other: the firings that
fire meanwhile wait their turn, as behind any command, and each then
sleeps in its turn; other handlers go on. `handler NAME disable` and
`delete` end a sleep at once, and no command of that firing is carried out
after it; a firing that waits for an answer ends after it, as before.

**A long sleep holds its handler's queue.** Every event that passes the
filter meanwhile waits behind it, and then sleeps too: two messages in a
row are answered after three and six seconds. Give a handler that sleeps a
pause with the sender as its key, as `greet` has, so that the firings that
waited are turned away when their turn comes, or `disable` it to drop
what waits.

`spawn` in front of a command has the action go on without waiting for
an answer that does not come at once:

```
handler radio event im:avatar
handler radio filter add $ev.text == radio
handler radio action "
  spawn attach \"Bot gear/Radio\"
  im $ev.sender \"putting it on\"
"
handler radio enable
```

`radio` answers before the Radio shows on the avatar, and its action has
succeeded, and its pause started, with the attach still under way. An
answer that comes at once counts as without `spawn`: an attach that RLV
refuses ends the action, unless it is `try spawn attach ...`. One that is
refused later ends nothing: the log has the handler's line for it, as
`handler club: tp 128 128 25 Nowhere refused: ...` for a `spawn tp` to a
region that is not there. The command goes on to its end when its handler
is disabled meanwhile, and the handler's next firing does not wait for
it. What it holds back from the scripted handlers, the events of a
movement or of what the avatar wears, it holds back until it has ended,
however far its action has got: a `spawn tp` of one handler keeps a
`region:entered` handler silent for that arrival.

**Nothing after a spawned teleport talks before the arrival.** While the
avatar travels, an `im` or a `say` of the action is refused as between
logins, and the action fails there, unless it is marked with `try`. Do
not spawn a command that the next one needs to have ended: a `sit` after a
spawned `tp` is sent while the avatar travels.

#### Handlers in the log

```
handler greet: acting on im:avatar
handler greet: im Jane Doe <11111111-...> hello refused: sendim, held by Collar <...>
handler greet: gave up on im:avatar: `$ev.sender.display_name.must()` is absent
handler greet: lookup of `$ev.sender.display_name` failed: the grid did not answer within 5s
handler greet: turned away im:avatar: `$ev.sender.display_name.must()` is absent
handler greet: disabled by its rate limit of 50 in 1m; `handler greet enable` switches it on again
handler tp: teleport offer from Jane Doe <11111111-...>: accepted
handler nofriends: friendship offer from John Roe <22222222-...>: declined
handler tp: accept tp #7 refused: unsit, held by Collar <...>
handler help: acting on chat:say
handler: said on channel 0: I answer !help and !time
handler help: say hello refused: sendchat, held by Collar <...>
handler help: acting on group:chat
handler help: group chat Builders <...> hello refused: nothing said in "Builders" <...>: sendim, held by Collar <...>
handler tell: group chat Builders hello refused: the avatar is in no group named "Builders"
handler notices: gave up on group:notice: `$ev.subject` is absent
handler tips: acting on money:received
handler tips: gave up on money:received: `$ev.party.Avatar` is absent
handler refund: acting on money:received
handler: pay L$50 to Jane Doe <11111111-...>: sent, counted against the limit (left: unlimited)
handler: pay L$50 to Jane Doe <11111111-...>: made, balance L$1000
handler refund: pay 50 avatar 11111111-... refused: payments are not enabled for `handler`: `perms` in the config's `[payments]` table does not list it
handler refund: pay 50 avatar 11111111-... refused: L$50 is more than what is left of the limit: L$20
handler seat: acting on dialog:buttons
handler: dialog answer: answered dialog 6 of Bench <...> with "Yes"
handler strangers: acting on dialog:buttons
handler: dialog ignore: ignored dialog 7 of Box <...>
handler seat: dialog answer 8 Yes refused: dialog 8 has no button "Yes"; its buttons are "Red", "Green"
handler seat: dialog answer 9 Yes refused: sendchat, held by Collar <...>
handler ask: dialog answer 6 Yes refused: dialog 6 was answered
handler club: acting on im:avatar
handler club: tp 128 128 25 Club refused: region "Club" not found
handler club: tp 128 128 25 Club refused: tploc, held by Collar <...>
handler seat: sit bebebebe-... refused: no room
handler seat: gave up on im:object: `$ev.sender` does not say which object it is: it has no UUID
handler club: tplm Landmarks/Club refused: no item named "Club" was found in "Landmarks"
handler press: touch 6b6b6b6b-... refused: object 6b6b6b6b-... is not known to the bot
handler press: gave up on chat:say: `$ev.sender.Object` does not say which object it is: it has no UUID
handler join: group invite Builders Jane Doe <11111111-...> refused: the avatar may not invite into "Builders" <...>
handler keep: acting on attachment:detached
handler strip: detach c0c0c0c0-... refused: detach, held by Collar <...>
handler dress: wear Clothing/Hat refused: no item named "Hat" was found in "Clothing"
handler gift: gave up on request:inventory: `$ev.item` does not say which item it is: it has no UUID
```

The log has a line for every action a handler starts, for every request
an action accepted or declined, when the answer has gone out (for a
teleport offer, when the teleport has ended), for every command of an
action that is refused, with the values that went into it, for every
firing given up, for a lookup of `get()` that failed (see [Lazy
fields](#lazy-fields)), and for a handler its rate limit disabled. It has
none for an event that a filter or a pause turned away, but where
`must()` in the filter turned it away, nor for a request that no longer
waited when the handler's turn came. A request a handler
answered has no line of the bot's own: neither that it waits nor
`control: accept` or `control: decline`. A line of chat an action says
has the line your own `say` gets, with `handler` in place of `control`.
A line an action says in a group has no line of the handlers' beside
`acting on`: it is in the [group log](#group-chat-and-notices) as
`chat_out`, like your own. A payment of an action has the lines your own
`pay` gets, with `handler` in place of `ctl`; one that is refused before
anything is sent has the handler's line only. A dialog an action answered
or ignored has the line your own `dialog answer` or `dialog ignore` gets,
with `handler` in place of `control`, and one that is refused the
handler's line only; a firing dropped since its dialog no longer waited
has none. A movement of an action has the line your own command gets,
with `handler` in place of `control`; one that is refused or fails has
the handler's line with the reason; and nothing is written for the
events it held back. A command of [More commands in an
action](#more-commands-in-an-action) has the line your own command of
that name gets, `control: touched ...` or `control: playing ...`, beside
the handler's `acting on`, and a `tplm` the movement line with `handler`;
one that is refused or fails has the handler's line with the reason.

### Autoreplies

With an autoreply text the bot answers an avatar that sends it an instant
message, and then leaves that avatar alone for the pause. In the
[startup script](#startup-script):

```toml
startup = '''
autoreply message Hello, I'm bot. I won't respond to you in next 2 hours
autoreply pause 2h
'''
```

The pause is a whole number and a unit for each of `d`, `h`, `m` and `s`
that is needed, in that order and without spaces: `90s`, `30m`, `2h`,
`1h30m`, at most 365 days. `0` answers every message. Without `autoreply
pause` it is one hour. A text of several lines goes in double quotes.

* Only instant messages from avatars are answered. Objects, the grid,
  group chats, and messages stored while the avatar was offline get no
  answer.
* An avatar's pause starts when the bot answers it, and, while autoreply
  is on, when the bot sends it an instant message on command:
  `rslbot ctl im`, or an owner's message through the
  [XMPP gateway](#xmpp-gateway). An avatar you are talking to is not told
  the bot will not answer. Messages from the avatar during its pause do
  not make the pause longer. An `im` sent while autoreply is off starts
  no pause.
* The answer goes out the way a viewer's Do Not Disturb autoresponse does:
  viewers show it as automatic, and neither viewers nor this bot answer
  one, so two bots cannot answer each other forever.
* It is recorded as kind `im_auto`, see [Chat and IM logs](#chat-and-im-logs),
  and not passed to the XMPP owners.
* With RLV on, `sendim` and `sendimto` hold an answer back; the log says
  so, and the avatar's pause does not start. A message `recvim` hides gets
  the RLV viewers' answer instead, see [Restrictions](#restrictions).

While the bot runs:

```sh
rslbot ctl autoreply message "New autoreply from the bot"
rslbot ctl autoreply pause 30m
rslbot ctl autoreply refresh    # forget every avatar's pause
rslbot ctl autoreply off
rslbot ctl autoreply on         # with the text it had
rslbot ctl autoreply status
```

`autoreply message` also switches autoreply on; `on` is refused while
there is no text. A new pause applies at once, also to the avatars already
answered. `status` prints:

```
autoreply: on
message: New autoreply from the bot
pause: 30m
avatars in their pause: 2
```

These commands work whether or not the avatar is connected, no RLV
restriction refuses them, and they are not saved: a restarted bot starts
from its config and the `autoreply` commands in its startup script. The
pauses are kept across logins until the bot stops.

`autoreply` is a short form over an [event handler](#event-handlers)
named `autoreply`. The first `autoreply` command other than `status`
makes that handler, as these lines would:

```
handler autoreply event im:avatar
handler autoreply param message type string
handler autoreply filter add $ev.offline == false
handler autoreply pause period 1h
handler autoreply pause key $ev.sender
handler autoreply pause on sent:im $ev.to
handler autoreply action im $ev.sender $params.message
```

| `autoreply` | Is `handler autoreply` |
|---|---|
| `message TEXT...` | `param message set TEXT...`, then `enable` |
| `pause DURATION` | `pause period DURATION` |
| `refresh` | `pause reset` |
| `on`, `off` | `enable`, `disable` |
| `status` | Reads the handler: without one, autoreply is off |

After that the handler is one like any other, and you may change it:

```sh
rslbot ctl handler autoreply disable
rslbot ctl handler autoreply filter add '$ev.sender' != jane.doe   # not Jane Doe
rslbot ctl handler autoreply enable
rslbot ctl handler autoreply show
```

`autoreply` does not change a handler `autoreply` that exists. A form
that the handler no longer takes, because you gave it another shape, is
answered with the error of the `handler` command it stands for.

The handler's [rate limit](#rate-limit) applies: when autoreply would
answer more than 50 avatars within a minute it switches itself off. The
log says so, `autoreply status` shows `autoreply: off, switched off by
its rate limit of 50 in 1m`, and `autoreply on` or `autoreply message`
switches it on again. `rslbot ctl handler autoreply rate limit 500`
raises the limit.

### Payments

The bot can pay avatars and objects in L$, as a viewer's Pay does, and say
what an object offers to be paid. Nothing is paid without a `[payments]`
table in the config:

```toml
[logs]
transactions = "transactions.tsv"

[payments]
limit = 1000
limit_renew = "7d"
perms = ["ctl", "web"]
whitelist = ["Jane Doe", "11111111-2222-3333-4444-555555555555"]
blacklist = ["john.roe"]
unlimited_list = ["Owner Resident"]
```

| Key of `[payments]` | Required | Meaning |
|---|---|---|
| `limit` | yes | What the bot may pay in one period: a whole number of L$ from 0 to 2147483647, or `"unlimited"`. A number needs `transactions` under `[logs]` |
| `perms` | yes | The interfaces that may pay: any of `"ctl"` (`rslbot ctl` and the startup script), `"xmpp"` (the [XMPP gateway](#xmpp-gateway)'s control contact, `$control@...`) and `"web"` (the [web interface](#web-interface) and its console) and `"handler"` (the `pay` of an [event handler's](#event-handlers) action, see [Pay in an action](#pay-in-an-action)). `[]` lets none pay |
| `limit_renew` | no | The length of a period: `7d`, `12h`, `1d12h`, up to 365 days. Without it the limit never renews |
| `whitelist` | no | With it, only who is on it, or on `unlimited_list`, can be paid. `[]` lets only `unlimited_list` be paid |
| `blacklist` | no | Who is on it is never paid, whatever the other lists say |
| `unlimited_list` | no | A payment to who is on it does not count against the limit, and goes through also when nothing is left |

The **limit** is what the bot may pay in one period. A period starts with
the first payment that counts while none runs, and ends `limit_renew`
later: then the whole limit is back, whatever was paid in between. A
payment counts from the moment it is sent, and stops counting only when
the grid reports that it failed. The bot keeps what was paid in the
[transactions file](#transactions) and reads it back when it starts, so
stopping and starting the bot does not renew the limit; this is why a
`limit` that is a number needs that file. The limit is against the
interfaces, not against whoever can edit the config or the file.

An entry of the **lists** is an avatar's UUID or login name (`First Last`,
`first.last`, or one word for a `Resident`), or an object's UUID. A name is
compared with the account's name the grid gives, never with a display
name, which anybody can set to anything. An avatar on a list stands for
the objects it owns too; an object a group owns is matched by its own UUID
only. Login names change only by the grid's hand, but a UUID is the stable
form. When a list holds a name and the grid does not say within 5 seconds
whose the payee or the object is, the payment is refused.

```sh
rslbot ctl pay 25 avatar jane.doe          # an avatar, by name or UUID
rslbot ctl pay 25 avatar Jane Doe          # the words of a name may be separate
rslbot ctl pay 25 avatar Jane Doe -d for the hat   # with a description
rslbot ctl prices <uuid>                   # what an object offers
rslbot ctl pay 250 object <uuid>           # pay a vendor one of its prices
rslbot ctl scan --pay                      # what takes money nearby
rslbot ctl payees                          # who the lists name
```

`pay AMOUNT avatar AVATAR` pays an avatar, found as `im` finds one; the
bot's own avatar is not a payee. `pay AMOUNT object UUID` pays an object
in the region, as a viewer's Pay on it does: the object's script is told
that the bot's avatar paid it. The object has to be one the bot can find,
as for `touch`, and one that takes money: the simulator marks it (or the
root prim of its linkset) so, and `scan` shows it with the flag `pay`. It
takes only an amount it offers: one of its quick-pay amounts, or any
amount when it has a box for one. `AMOUNT` is a whole number of L$, at
least 1.

`-d DESCRIPTION...` (or `--desc`) after the avatar sends a description
with the payment, as a viewer's Pay Resident dialog does: everything after
it, the words joined by single spaces, one line of at most 127 bytes. The
payee sees it with the payment. It is for avatars only: for an object,
that field carries the object's name. The payee reads it as a message, so
while the [RLV restrictions](#restrictions) hold back an instant message to
that avatar (`sendim`, `sendimto`, `startim` for a new conversation), the
payment is made without the description, and the answer begins with
`warning: Payment description is blocked by RLV`. Nothing else of RLV
applies to payments.

Before it sends a payment the bot checks, in this order: the object's
amounts, the lists, the balance (it does not pay more than the avatar has,
as a viewer does not), the record of the limit, and the limit. One payment
waits for the grid at a time: a second `pay` meanwhile is refused, and
the `pay` of an [event handler](#pay-in-an-action) waits its turn.

`pay` is answered when the grid reports the payment: with the amount, the
payee and the new balance, or with the grid's reason when it failed. When
the grid says nothing within 15 seconds, or the session ends first, the
answer is an error saying that the payment was sent and is **not
confirmed**, and it counts as paid. Do not simply pay again: look at the
balance in `status` first, which shows whether the L$ left. The bot never
pays anything again by itself. A grid that reports nothing about payments,
such as OpenSim with its stock money module, makes every payment end
unconfirmed.

`prices UUID` prints what an object offers, for example:

```
object: Hat Vendor
owner: Jane Doe
prices: 100, 250
other amounts: no
```

`owner` is the owner's login name, its UUID when the grid does not name it
within 5 seconds, or `group` and the group's UUID. `other amounts` is
`yes`, `yes, suggested 50` or `no`.

`payees` lists the avatars of `whitelist` and `unlimited_list`, one line
each, tab-separated: the UUID (`?` for an entry by name), the login name,
and the lists (`whitelist`, `unlimited` or `whitelist,unlimited`). Objects
and UUIDs the grid does not know as avatars are left out.

Every `pay` is written to the bot's log with the interface it came through,
the amount, the payee, and what became of it. When the bot starts with a
`[payments]` table it logs who may pay, the limit and what is left, and
warns when `web` may pay and the `[web]` table has no `password`, and when
`handler` may pay while `limit` is `"unlimited"`: whoever can cause a
handler's event, with an instant message, a line of chat or a payment of
L$1, then sets off payments that nothing bounds.

None of the three commands moves the avatar or touches the place the bot
holds, no RLV restriction applies to them, and `rlv mode override` is not
used up by them.

#### Fees for joining a group

The fee of a group, paid with [`group join --pay`](#groups) or
[`accept group --pay`](#invitations-to-groups), is a payment of the fee
to the group: the interface has to be in `perms`, the lists are matched
against the group's UUID only (neither its name nor the inviter's matches
an entry), the balance and the limit are checked, and it is the one
payment that may be under way. The grid takes the fee when it gets the
join or the acceptance; the bot sends no payment of its own. The fee
counts against the limit from the moment the join is sent. The bot then
waits up to 15 seconds for two things: the grid's word that the avatar is
in the group, which answers the command, and the grid's report of the
fee, which settles the transaction:

| Within 15 seconds the grid | The fee | The command |
|---|---|---|
| reports the fee and lists the group | `paid`, counts | succeeds, with the new balance when the report came first |
| lists the group, reports no fee | `unconfirmed`, counts | succeeds, saying the fee was not reported and counts as paid |
| reports the fee, does not list the group | `paid`, counts | fails when the time is up, saying the fee was paid |
| refuses the join, or reports the fee as failed | `failed`, stops counting | fails with the grid's reason |
| says nothing, or the session is lost | `unconfirmed`, counts | fails, saying the join was sent and the fee counts as paid |

The record has the group's UUID as `party_uuid`, type 1004, and the grid's
text (on Second Life `You paid <group> L$<fee>.`) or `Fee to join` and the
group's name. Second Life reports a fee twice, with one transaction id;
as a viewer shows such a report once, the bot records any transaction
whose id it saw among the last 30 once. Should the fee change between
the profile and the join, the grid takes what it takes: the bot's record
says `unconfirmed` for the fee it knew and the grid's report is recorded
as `spent`.

Not there: paying a group other than its fee, buying objects, land or
passes, a description with a payment to an object, letting a script take money from the
avatar (always refused), the transaction history of the Second Life web
site, transactions over XMPP, and changing the limit or the lists while
the bot runs.

### Exit status and limits

| Exit status of `rslbot ctl` | Meaning |
|---|---|
| 0 | Done: the message was handed to the simulator, the avatar arrived, sat, and so on. For `im`, `requesttp` and `sendtp` this does not mean the other avatar is online, has read it or agreed |
| 1 | The bot refused or the action failed, and the reason is printed: not in a region right now, unknown avatar or region, no answer to a name lookup within 10 s, a sit not confirmed within 15 s, a teleport without outcome after 60 s, an unknown object, a seat known to be in another region than the location to persist, an inventory item or folder that was not found or is of the wrong type, an inventory that did not answer within 50 s, an attach or detach the simulator did not show within 15 s, clothing on a grid without the outfit service, a bad argument, an unknown command. Or no bot is listening on the socket |

A command is carried out at once or not at all: one sent while the bot is
logged out or teleporting fails and is not kept for later. `rslbot ctl`
waits up to 90 seconds for the answer, since a teleport may take a minute.

### The socket

The socket is the Unix domain socket `~/russelbot-ctl`, accessible only to
the user running the bot, and is removed when the bot exits. Set the
environment variable `RUSSELBOT_SOCK` to another path, for the bot and for
`rslbot ctl` alike, to put it elsewhere or to run several bots as one user.
A second bot on the same socket exits with status 2, as does a bot that
cannot create it.

On Windows the socket is TCP on `127.0.0.1:47115` instead, and
`RUSSELBOT_SOCK` takes `host:port`. Any user of the machine can connect to
it and speak as the avatar, so enable it only on a machine you do not
share. The Windows side has not been run or compiled: this project is
built and tested on Linux.

## XMPP gateway

The bot can be an XMPP (Jabber) gateway: it connects to an XMPP server on
the same host as an external component (XEP-0114) and owns a domain there,
such as `russel.sl.example.org`. The owners' XMPP accounts then use the
avatar from any XMPP client, on any device: every avatar it exchanges
instant messages with is a contact, and so are local chat, the bot's
commands, the dialogs scripts show the avatar, and each of its groups. The
XMPP server keeps the history and the offline
messages and pushes to phones, as for any other contact. Several bots, on
one grid or several, are several components with domains of their own on
the same server, and can share one owner account.

### Setting it up

1. Add the component to the XMPP server. For Prosody:

   ```lua
   component_interfaces = { "127.0.0.1" }
   Component "russel.sl.example.org"
       component_secret = "a long random secret"
   ```

   For ejabberd, a `ejabberd_service` listener does the same:

   ```yaml
   listen:
     -
       port: 5347
       ip: "127.0.0.1"
       module: ejabberd_service
       hosts:
         "russel.sl.example.org":
           password: "a long random secret"
   ```

   The component connection is plain TCP authenticated by the shared
   secret, without encryption: keep the component port on `127.0.0.1`. The
   bot refuses a `server` that is not on this host.

2. Add the `[xmpp]` table at the end of the bot's config:

   ```toml
   [xmpp]
   component = "russel.sl.example.org"
   secret = "a long random secret"
   owners = ["me@example.org"]
   ```

   | Key of `[xmpp]` | Required | Meaning |
   |---|---|---|
   | `component` | yes | The domain the component owns; letter case does not matter |
   | `server` | no | `host:port` of the server's component port; the host must be `localhost` or a loopback address. Default: `127.0.0.1:5347` |
   | `secret` | yes | The server's secret for the component. It never appears in the bot's log or errors |
   | `owners` | yes | Bare addresses (`user@domain`, no resource) of the accounts that may use the gateway |

3. Restart the bot, and add `$control@russel.sl.example.org` and
   `$local@russel.sl.example.org` to the owner's contacts. Messages arrive
   without that too, but most clients show presence, and some show
   messages, only for contacts on the list. `xmpp status`, sent to
   `$control@...`, lists every address there is.

The component connects when the bot starts, before the first login, and
stays connected whether or not the avatar is on a grid. When the server is
not there, refuses the secret or drops the connection, the bot logs why and
tries again after 5 seconds, doubling the delay up to 5 minutes, and back
to 5 seconds after a connection the server accepted. None of this ever
holds up the grid session.

### Addresses

| Address | What it is |
|---|---|
| `jane.doe@russel.sl.example.org` | The avatar Jane Doe; `bob@...` for `bob Resident` |
| `<uuid>@russel.sl.example.org` | An avatar by UUID: one whose name is not known, has a `$` in it, or is `local` |
| `$control@russel.sl.example.org` | The bot: commands, and the bot's state as presence |
| `$local@russel.sl.example.org` | Local chat |
| `$dialogs@russel.sl.example.org` | The dialogs scripts show the avatar |
| `$objects@russel.sl.example.org` | The instant messages of all objects, in the objects mode `channel` |
| `obj$<uuid>@russel.sl.example.org` | One object that sent an IM, in the objects mode `separate` |
| `group$builders@russel.sl.example.org` | The group `Builders`; `group$<uuid>@...` when the name will not do |
| `russel.sl.example.org` | The gateway itself: service discovery, and the grid's own messages. No contact, and it takes no messages |

Whatever is not an avatar has a `$` in its address, and no avatar has one:
an avatar whose name has a `$` gets its UUID as address. An avatar's
address is made from its legacy name in lower case, `first` or
`first.last`, with the characters an address cannot hold escaped as
XEP-0106 says: a hypergrid visitor `Ann.Lee @osgrid.org:8002` is
`ann.lee.\40osgrid.org\3a8002@...`.

**Coming from the addresses without the `$`.** Until December 2026
commands went to the domain itself, local chat was `local@...`, and each
object had `obj-<uuid>@...`. Add `$control@...` and `$local@...` to your
contacts and remove the old ones: a message to the domain or to
`local@...` now comes back with an error that names the new address, and
is not carried out. Objects' instant messages arrive in local chat unless
you choose otherwise (`xmpp objects separate` is what it was before).

**Instant messages.** An IM to the avatar comes from the sender's address,
with the display name as nickname, as soon as the bot records it (see
[Chat and IM logs](#chat-and-im-logs)). Offline IMs fetched at login carry
the time they were sent. A message to an avatar's address is sent to it as
`im` sends it, and the reply goes to the UUID the address came from, so
avatars the grid's search does not know, such as hypergrid visitors, can be
answered. To start a conversation, write to `first.last@...`: the name is
looked up as `im` looks it up. A refused or failed IM comes back as an
error with the reason, which most clients show on the message. An IM from
the grid itself comes from the domain.

**Objects.** A script can send the avatar an instant message and cannot
receive one, so what objects send only ever arrives. Where it arrives is
the objects mode, set with `xmpp objects MODE`:

| Mode | An IM `locked` from the object `Collar` arrives |
|---|---|
| `local`, as the bot starts | from `$local@...`, among the chat, as `Collar [im]: locked`; a viewer shows it there too |
| `channel` | from `$objects@...`, as `Collar: locked`: one conversation for all objects |
| `separate` | from `obj$<uuid>@...`, as `locked`, with `Collar` as nickname: a conversation for each object |

A message to `$objects@...` or to an object's address comes back with an
error, in every mode. `xmpp disable objects` stops the IMs of objects
altogether, whatever the mode; in the mode `local` they also stop with
`xmpp disable local`, since they come from that contact. What an object
says in chat (`llSay`, `llOwnerSay`) is local chat, not an IM, and none of
this applies to it.

**Local chat.** Every line the avatar hears arrives from `$local@...` as
`Name: text`: the display name with the legacy name in parentheses,
` shouts` or ` whispers` after the name, `[owner]` and the like for other
kinds (`Collar [owner]: ready`), and `/me` emotes as `Name waves`. A
message to `$local@...` is said as `say` says it, so `/shout`, `/whisper`,
`/7 text` and `//` work as in a viewer's chat bar. The avatar's own lines
come back as the simulator delivers them.

**Commands.** A message to `$control@...` is one command line, read as
`rslbot ctl` reads its arguments: `status`, `tp 128 128 25 Home`,
`im "Jane Doe" see you later`. An argument with spaces goes in double
quotes; inside them `\"` is a double quote and `\\` a backslash. An
argument that starts with `${` goes on to its closing `}` and is kept as
it is written, and `# ` starts a comment, as in the
[startup script](#startup-script). Every
command is answered with one message: its text, `ok`, or `error: ` and the
reason. `help` lists the commands. A command that takes time, such as a
teleport, is answered when it ends and does not hold up the other
contacts; at most 16 commands wait for their answers at once. Commands
here are those of the interface `xmpp`: `status` has its `balance` and
`limit` lines, and `pay`, `prices` and `payees` are carried out, only when
`perms` in `[payments]` lists `xmpp` (see [Payments](#payments)).

**Dialogs.** Every [script dialog](#script-dialogs) that begins to wait
arrives from `$dialogs@...` (unless you `xmpp disable dialogs`)
with its number, the object and its owner, the text, and the buttons
numbered from 1:

```
#6 Vendor, owned by Jane Doe
Pick a colour
1. Red
2. Green
3. Blue
```

A message to `$dialogs@...` answers:

| You send | It does |
|---|---|
| `2` | Presses button 2 of the dialog that arrived last |
| `0` | Ignores that dialog |
| `.Green` | Presses the button labelled `Green`. For a text box, a dot and the text sends the text; a dot alone sends the empty text |
| `5:2`, `5:0`, `5:.Green` | The same for dialog 5, whichever arrived last |

The number in front of the colon is the dialog's number, the one `dialog
list` and the page show. A label needs its dot: a bare word presses
nothing, so a reply typed into the wrong conversation does no harm. An
answer is carried out as `dialog answer` or `dialog ignore` is, and a
refusal comes back as `error: ` and the reason, such as `dialog 6 has 3
buttons: there is no button 9`. When a dialog is answered or
ignored, here, from `rslbot ctl` or on the page, the conversation gets one
line, `#6 Vendor: answered with "Green"` or `#6 Vendor: ignored`, so it
always shows what still waits. A dialog that is forgotten, because the
object sent its menu again or the session ended, gets no line. When the
channel is switched on, the dialogs that wait then are sent.

**Groups.** With `xmpp enable groups`, each group the avatar is in has an
address, `group$` and its name in lower case, escaped like an avatar's:
`group$builders@...`, `group$night\20owls@...`. A group gets `group$` and
its UUID instead when another of the avatar's groups has the same name,
or when the name has characters an address cannot carry (an emoji, say).
`xmpp status` lists the address of every group. What is said in a group's
chat arrives from its address as `Name: text`, like local chat, with the
group's name as nickname; the avatar's own lines arrive too, whoever had
it say them. A notice arrives as

```
[notice] Jane Doe: Meeting
Tonight at eight
[attachment: Agenda]
```

A message to a group's address is said in that group's chat as [`group
chat`](#groups) says it, and a refusal comes back as an error on the
message. The group channels are off when the bot starts: group chat can
be a lot, and it shares the 500 messages that wait while the component is
not connected with everything else.

### Channels

`$control`, `$local`, `$dialogs`, the IMs of objects and the groups'
addresses are five channels that can each be switched on and off, from
`rslbot ctl`, from the page's console or from `$control@...` itself:

```sh
rslbot ctl xmpp enable groups
rslbot ctl xmpp disable dialogs local
rslbot ctl xmpp objects channel
rslbot ctl xmpp status
```

| Channel | What it is | As the bot starts |
|---|---|---|
| `control` | `$control@...`: commands | on |
| `local` | `$local@...`: local chat | on |
| `dialogs` | `$dialogs@...`: script dialogs | on |
| `objects` | The IMs of objects, wherever the objects mode sends them | on, mode `local` |
| `groups` | All the groups' addresses | off |

A channel that is off shows as offline, passes nothing on, keeps nothing
for later, and answers a message with an error that says how to switch it
on. Instant messages with avatars are no channel and cannot be switched
off. `xmpp disable control`, sent to `$control@...`, is answered and then
leaves no way back through XMPP: `rslbot ctl xmpp enable control` or the
page's console brings it back. `xmpp status` prints the lot:

```
connected: yes
control: on $control@russel.sl.example.org
local: on $local@russel.sl.example.org
dialogs: on $dialogs@russel.sl.example.org
objects: on local
groups: off
group$builders@russel.sl.example.org	Builders
```

None of this is saved. To start with other channels than these, begin the
[startup script](#startup-script) with the commands:

```toml
startup = '''
xmpp enable groups
xmpp objects channel
'''
```

**Presence.** `$control@...` is online with the region's name as status
while the avatar is in a region, away with `not in a region` otherwise,
and offline once the bot stops. `$local@...` is online while the avatar
is in a region. `$dialogs@...` is online for as long as its channel is on,
`$objects@...` for as long as `objects` is on and the objects mode is
`channel`, and a group's address for as long as `groups` is on and the
avatar is in the group, wherever the avatar is; between logins the bot
does not know the groups, and their addresses are offline. The domain,
avatars' and objects' addresses always show as offline. A client shows
all this only for an address that is on its contact list.

**Who may use it.** Only the `owners`, from any of their devices. Anyone
else gets an error for every message, a refusal for every subscription,
and a line in the bot's log. Service discovery and ping are answered to
anyone.

**Encryption.** The gateway cannot take OMEMO-encrypted messages: it is
not an end of the conversation that holds keys, so its addresses publish
none. Clients that turn OMEMO on by themselves must be told to send
unencrypted to these addresses. Dino starts every new conversation with
OMEMO and then refuses to send; switch the conversation to "Unencrypted"
with the lock icon in the message box (or make that Dino's default). The
messages travel between the owner's client and the server over TLS as
usual, and between the server and the bot over the loopback interface.

Messages for the owners that come while the component is not connected
wait, the newest 500 of them, and are delivered with their time once it is
connected again; the log says how many were dropped.

Not supported yet: the friends list and friends' online status, a chat
room (XEP-0045) for local chat or for a group, the avatars nearby, profile
pictures, ad-hoc command forms, delivery receipts, IMs sent with
`rslbot ctl` in the XMPP conversation, a list of the channels in the
client's service discovery, a config key for the channels the bot starts
with, TLS on the component connection, and a server on another host.

## Web interface

The bot can serve a web page to use it from: the status of the avatar,
teleports, scans of the avatars and objects around it with buttons to go
there, sit and touch, local chat and instant messages as they happen, the
inventory as a tree, the bot's scripts, and a console for everything else. The page is part
of the `rslbot` binary and loads nothing from anywhere else; there is
nothing to install beside the bot, and it works on a phone.

Everything the page does is one of the commands of the
[control socket](#control-socket), carried out the same way: the same
answers, the same RLV restrictions, the same lines in the log. The page can
do nothing `rslbot ctl` cannot.

### Setting it up

```toml
[web]
listen = "127.0.0.1:8080"
password = "choose one"
```

`listen` is the address the page is served at, `host:port`, here
`http://127.0.0.1:8080/`. The host is `localhost` or an IP address; several
bots on one machine need a port each. The bot starts listening before its
first login, and an address it cannot listen on, such as one another
program has, is a config error. Like every table, `[web]` comes after the
plain keys of the config.

`password` is optional. With it, the page shows a login box and nothing
else, and the bot carries out nothing and shows nothing, until the password
is given. A browser that gave it stays logged in until you log out in the
Settings tab, for 30 days without use at most, and until the bot is
restarted. After five wrong passwords within a minute every login is
refused for a minute. Without `password`, whoever can reach the address
controls the avatar: that is meant for `127.0.0.1` on a machine of your
own, and the bot says so in its log when it is asked to listen elsewhere
without one.

**The connection is not encrypted.** Keep `listen` on `127.0.0.1`. To use
the page from another machine, either forward the port over SSH
(`ssh -L 8080:127.0.0.1:8080 yourserver`, then open
`http://127.0.0.1:8080/` at home), or put a web server with TLS in front
of it and set a password:

```nginx
server {
    listen 443 ssl;
    server_name bot.example.org;
    # ssl_certificate ...; ssl_certificate_key ...;
    location / {
        proxy_pass http://127.0.0.1:8080;
        proxy_http_version 1.1;
        proxy_buffering off;          # the page's live updates are one long answer
        proxy_read_timeout 1h;
    }
}
```

```
bot.example.org {
    reverse_proxy 127.0.0.1:8080
}
```

The first is for nginx, the second a whole Caddyfile.

Two things keep other web sites away from the bot while your browser has
them open. A request that changes anything is carried out only when the
page itself sent it, which a form or a script on another site cannot
imitate. And without a password the bot answers only when it is opened by
IP address or as `localhost`, never under a host name, since a name can be
made to point at your machine by whoever owns it; behind a proxy that
passes your own host name on, as Caddy does, set a password. Both
refusals are logged with the address they came from, which behind a proxy
is the proxy's.

### The tabs

**World.** The status: the avatar's name, region, position, what it sits on, and
whether the bot holds a place or leaves the avatar where commands put it
(see [Holding a place](#holding-a-place)). It follows the bot by itself. A
teleport form with a box each for X, Y, Z and the region; an empty Z keeps
the height and an empty region stays in this one. "Stand up". "Scan
avatars" lists everyone in the region, or within the distance you give,
with a button to teleport to each and one to open an IM. "Scan objects"
lists the objects around the avatar, within a distance and with a part of
the name if you like, each with "Teleport", "Sit" and "Touch", and "Pay"
for an object that takes money (see the Money tab). A list stays as it is
until you scan again, and says when it was made.

A row opens. "▸ Parts" on an object shows its child prims, each with its
name, description and flags; "▸ Attachments" on an avatar shows what that
avatar wears, and an attachment shown there has "▸ Parts" of its own. A
part that handles touches (the flag `touch`) has "Touch", which clicks
that very prim: the button of a vendor, one lock of a cuff. Opening a row
is a [`scan --of`](#scanning-for-objects) of yours, with a line in the
bot's log, and it is sent when you open the row and not otherwise: an
opened row shows what it was told until you close it or scan again. What
an avatar wears is known only as far as the bot looks for objects, 32 m or
`scan_distance` or what a larger scan made it, so the row of a far avatar
says that nothing it wears is known; scan the objects with a larger
distance first. An avatar whose name RLV hides has no "Attachments".

**Local chat.** The same status, the avatars within chat range (kept up to
date every 15 seconds while you look at the tab), and local chat as it is
heard, one line each as the [XMPP gateway](#xmpp-gateway) writes them.
What you type is said as a viewer's chat bar would say it: `/shout`,
`/whisper`, `/7 text` and `//` work. The avatar's own lines appear when
the simulator delivers them back.

The instant messages of objects are here too, among the chat and in order
with it, as a viewer shows them and as the gateway's objects mode `local`
writes them:

```
15:58  Collar [owner]: ready
15:58  Collar [im]: locked
15:59  Jane Doe: hi
```

Above the log are four filters, one for each kind of line:

| Filter | Lines |
|---|---|
| `avatar` | what avatars say, your own lines among them |
| `obj-nearby` | what objects say for all to hear: said, whispered, shouted, to the region or to the avatar alone |
| `obj-im` | the instant messages of objects |
| `obj-owner` | what objects say to their owner (`llOwnerSay`) |

Unticking a filter hides its lines; ticking it shows them again where they
stood. The list beside each narrows it to one speaker, of those that have
lines of that kind: an avatar by name, an object by its name and its
owner's. Objects are told apart by their UUID, so two collars of one name
are two entries (with the start of the UUID where even the owner is the
same), and an object that renames itself stays one. An attachment gets a
new UUID whenever it is attached again, so a collar that was taken off and
put on is a new entry. While lines are hidden the tab says how many, and a hidden line
neither moves the view nor marks the tab as having new lines. The filters
are the page's own: nothing is sent to the bot, and another browser shows
what it showed.

**IM.** One conversation for each avatar the bot has
exchanged instant messages with, the newest first, with a count of the
messages you have not seen. Messages the bot sent, from here or with
`rslbot ctl im` or by its [autoreply](#autoreplies), are in the
conversation too. To write to someone new, type a name (`Jane Doe`,
`jane.doe`, one word) or a UUID into the box and press "Open"; the name is
looked up when the first message is sent. The friend list shows who is
online, and a click on a friend opens the conversation. An object's
instant messages are not here: they are lines of the Local chat tab, as an
object cannot be answered. (Until 2026-12-01 each object had a
conversation of its own on this tab.) A conversation with an avatar has
"Pay", which shows the Money tab with that avatar as the payee, "Request
teleport", which is `requesttp` (the bot goes when that avatar answers
with an offer), "Give", which shows the Inventory tab in its giving mode
with that avatar as the one to give to (see below), and, for an avatar
that is not a friend, "Add friend", which is `addfriend`. A conversation
opened by a name has no "Give" until its first message has found the
avatar.

What an avatar asks or offers and the bot did not accept by itself is in
its conversation too, each with "Accept" and "Decline" (see [Permission
requests](#permission-requests)). A teleport offer and a request to be
teleported to the bot stand among the messages, where their time puts
them, as a viewer shows them; once answered, from here or anywhere else,
the line stays without its buttons and says what became of it, until the
page is loaded again. Friendship offers and inventory offers stand above
the messages and go when they are answered. An avatar of whom something
waits has a conversation even if it never wrote, such conversations come
first in the list, and the tab's label is marked while one waits.

**Groups.** On top, the invitations that wait, each with its group, the
inviter, the fee, "Accept" and "Reject"; one with a fee is confirmed in
the dialog of the Money tab first, and has no "Accept" while the web
interface may not pay. Below, the avatar's groups, the active one marked,
each with the number of messages you have not seen, and the chosen
group's chat and notices in one list. A notice stands out on its own
background, with its subject, its sender and the name of what is attached
to it, which the page cannot take. The box says a line in the group;
"Activate", "Invite" (for a group you may invite into: a name, a UUID or a
friend), "Info" and "Leave" do what `group activate`, `group invite`,
`group info` and `group leave` do; "Leave" asks first, in a dialog that
names the group, with "Cancel" chosen. A group you have messages of and are no longer in stays in the
list, set apart. The tab's label is marked while an invitation waits or a
group has new messages.

**Dialogs.** The [dialogs](#script-dialogs) scripts have shown the avatar
and that wait, the newest on top: the object, its owner, the chat channel,
the text, and the buttons laid out as a viewer lays them out, three to a
row from the bottom up, or a box and "Send" for a text box. A button
presses that button of that very dialog: if the object has sent its menu
again meanwhile, the press is refused and the new menu is shown. "Ignore"
closes a dialog without an answer. "Show answered" adds the last 100 that
were answered or ignored, with what was sent and nothing to press; it is
off again when the page is loaded anew. Above the dialogs are the requests
of scripts that wait: for permission to animate the avatar, to attach to
it, to take its controls or to use the camera, and to take part in an
experience, each with its number, the object, its owner, what is asked
for, "Accept" and "Decline". The tab's label is marked while a dialog or
such a request waits.

**Inventory.** My Inventory as a tree. A folder is read when you open it,
so a large inventory costs nothing until you look into it. An object has
"Attach", and once attached "Detach" and "Touch"; clothing has "Wear" and
"Take off", a body part "Wear". "Attached only" shows what the avatar
wears now, in place of the tree. An attached object also has "▸ Parts",
which shows the child prims of the attachment as the World tab shows an
object's, with "Touch" on those that handle touches: the buttons of a HUD.
It stays open, with what it showed, while the object stays attached. A
landmark has "Teleport", which is [`tplm`](#moving-and-staying-put): the
avatar goes where the landmark points and the bot leaves it there. A link
to a landmark has no button; use `tplm` with its path in the Console.
Above the tree are the items objects have offered and the bot did not
accept by itself, each with the object, its owner, "Accept" and
"Decline"; the tab's label is marked while one waits. (What avatars offer
is in their conversations on the IM tab.) The tree is not listed again
after an answer: open the folder anew to see what came.

An item that the listing gives as `nocopy`, `nomod` or `notransfer` says
so beside its type: "no copy", "no modify", "no transfer". Every item that
is neither a folder nor a link, is not attached now and may be
transferred has "Give", which is [`give`](#giving-items) with the item's
UUID. Pressed in the tree as it is, "Give" asks whom to give the item to:
type a name or a UUID, as `give` takes one, or choose one of your friends,
whom it then gives to by the UUID; "Give" there gives, "Cancel", Escape or
a click beside the box gives nothing. "Give" in a conversation of the IM
tab puts the tab in its giving mode instead: a bar above the tab says
"You are giving an item to" and the avatar's name, "Attached only" goes
off and the tree is shown, and "Give" at an item gives it to that avatar
at once. The mode ends with the bar's ×, or when a give of the mode
succeeds; a refused give leaves it on. It lasts while the page is open,
on whichever tab, and is gone when the page is loaded again. An item the
avatar may not copy, or whose permissions the grid did not say (`?`), is
given only after a second question that names the item and the avatar
and says the avatar keeps no copy; "Cancel" is the button that has the
focus. A `give` typed into the Console is sent as it is, without that
question. The answer of a give comes in a notice at the top of the page,
and after a success the item's folder is listed again, so an item that
has left the inventory is no longer shown.

**Money.** There only while the web interface may pay: with a
`[payments]` table whose `perms` lists `web` (see [Payments](#payments));
otherwise the page has no Money tab and no "Pay" button anywhere. At the
top: the avatar, its "Balance", and what is "Left of the limit", with when
it renews, in your time zone. "Send money" takes a "Payee", a name or a
UUID as `pay` takes one, an "Amount L$", and an optional "Description
(optional)" sent with the payment; while RLV holds `sendim` the form says
"Payment description is blocked by RLV" in its place. Beside it, the "Friends" and
the avatars of the config's "Whitelist" and "Unlimited list" (what
`payees` lists); choosing one makes it the payee, paid by its UUID, or by
name for a list entry given by name. Below, the "Transactions": the ones
recorded since the bot started and the newest 500 of the [transactions
file](#transactions), newest first, a failed or unconfirmed payment set
apart and saying so.

"Pay" on a row of the object scan asks the object what it offers and
shows its amounts in a list, with "Another amount" and a box when it takes
other amounts, and "Pay the object". Every payment a button sends is
confirmed first in a dialog that names the amount and the payee, for an
object its name and its owner: nothing is sent until "Pay L$..." is
pressed, and "Cancel", Escape or a click beside the dialog send nothing.
`pay` typed into the Console is sent at once, as every typed command is.
Without a `password` in `[web]`, whoever reaches the page can pay, within
the limit; the bot warns about that when it starts.

**Scripts.** The [global variables](#variables), the
[subs](#subs) and the [handlers](#event-handlers), in three
sections, each with a list, "Refresh" and a form that makes a new entry. A
row opens in place:

- **A global:** a box with its value and "Set", or, for a list or a set,
  its elements, each with "Remove", a box with "Add", and "Clear". Every
  global has "Delete". A value you type goes to the bot as one argument,
  blanks and quotes and all.
- **A sub:** its name and parameters in a box, its body in a field without
  the indent of `sub NAME show`, "Save" and "Delete".
- **A handler:** "Enable", "Disable" and "Delete" (which names the
  dependent handlers deleted with it). Below are its parameters, which open
  as the globals do and get a form that makes one, and its filter, each
  test with "Remove", plus a box for a new test written as on the console,
  `$ev.offline == false`. Then come its pause period with "Set" (its pause
  key, running pauses and rate limit are shown, not changed), and its
  action in a field with "Save".

The filter and the action change only while the handler is disabled, as
on the console. While it is enabled the page says so and offers neither,
and its parameters and pause period stay changeable. "Clear" and "Delete"
ask first, in the dialog of the Money tab. Every change is a command of
yours, with its line in the log, as on the console, and the bot's answer
or error is shown in the row. The tab follows changes made elsewhere, by `rslbot ctl`, another
page or an action that writes a variable, at most once a second, and only
while it is shown. A box you have typed into keeps your text: the row then
says that the value changed elsewhere, with "Load it" to take the bot's.
Pause keys, rate limits and paces are left to the Console.

**Console.** A command line that takes what `rslbot ctl` takes, without
`rslbot ctl` in front and with double quotes around an argument that holds
spaces, as the XMPP control contact does: `status`, `scan 20 -n bench`,
`im "Jane Doe" see you later`, `help`. An argument that starts with `${`
goes on to its closing `}` and is kept as it is written, and `# ` starts
a comment, as in the [startup script](#startup-script). The page and its console are the
interface `web`: their `status` has the `balance` and `limit` lines, and
`pay`, `prices` and `payees` are carried out, only when `perms` in
`[payments]` lists `web`. The arrow keys bring back earlier
lines. Everything the tabs have no button for is here: `persist` and
`home`, `accept` and `perms`, `rlv`, `autoreply`, `anim` and `sound`,
`profile`, `shutdown`.

**Settings.** The theme of the page: as the browser asks for (the
default), light, or dark. The choice is kept in that browser, as is which
filters of the Local chat tab are off; whom a filter is narrowed to is
not, and is everyone again when the page is loaded. With a password, the
button to log out.

What a button did, or why it could not, is shown under the tabs on every
tab; an error stays until you dismiss it.

### What the page keeps

The bot keeps the newest 500 lines of local chat, the newest 500
instant messages and the newest 500 group messages in memory, from the moment it starts, so that a page you
open later, or open again, has them. The instant messages of objects count
among the instant messages there, though the page shows them on the Local
chat tab, so that tab can reach back further for the one kind than for the
other. A page that lost its connection gets
what it missed when it is back, and says meanwhile that it cannot reach
the bot. Nothing of this is written to disk for the page: after a restart
of the bot the IM tab is empty. `log_chat` and `log_im` are the record
that lasts (see [Chat and IM logs](#chat-and-im-logs)).

The lists the page keeps up to date by itself are ordinary commands:
- `scan avatars chat` for the avatars in chat range;
- `friends` for the friends;
- `group list` and `group invitations` for the Groups tab;
- `dialog list` for the Dialogs tab;
- `global`, `sub list`, `handler list` and the `show` and `param` reads of
  the opened rows for the Scripts tab.

They differ from yours in two ways: they get no line in the bot's log, and they never
use up an RLV [override](#override), which stays for the next command you
give yourself. Their "Refresh" buttons are commands of yours like any
other.

At most 32 connections are served at once, 8 of them open pages; a ninth
page says that the bot cannot be reached until one of the others is
closed.

Not there yet: a panel for the teleport offers and permission requests
that wait (the console has `perms status` and `accept`; invitations to
groups are on the Groups tab), conferences,
pictures, a map, history from before the bot started, several accounts or
read-only access, browser notifications, and TLS in the bot itself.
