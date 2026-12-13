# Local OpenSim test rig

RusselBot is verified against a local OpenSimulator standalone with two regions:

```
 OpenSim standalone (SQLite, http://127.0.0.1:9000)
 +------------------+   +------------------+
 | Region "Home"    |   | Region "Target"  |
 | default landing  |   | [prim to sit on] |
 +------------------+   +------------------+
```

The tables below record checks as they were run. Rows from before
2026-12-12 say `quit` for the command that is now `shutdown`; `quit` is
refused since then, so run them with `shutdown`.

## Build and start

Requirements: the .NET 8 SDK (`dotnet --list-sdks` must list an 8.x entry) and
an OpenSim source checkout at `references/opensim` (or anywhere, via
`OPENSIM_SRC`).

```sh
test-rig/setup.sh                       # clone, build, configure; safe to re-run
cd test-rig/opensim/bin && ./opensim.sh # starts the simulator and its console
```

`setup.sh` clones the checkout into `test-rig/opensim/` (git-ignored) so the
original stays untouched, builds it, creates `OpenSim.ini` and
`StandaloneCommon.ini` from the shipped examples, and installs
`test-rig/config/Regions.ini`. The first start creates an estate owned by the
account `Rig Owner` (password `rigowner`) without asking questions, and takes
about a minute.

On macOS the simulator does not start without `libgdiplus`, which its
module for drawing on textures loads (Homebrew: `mono-libgdiplus`). The rig
needs none of what that module does; without the library, add this to the
end of `test-rig/opensim/bin/OpenSim.ini`, as was done for the run of
[Web interface](#web-interface):

```ini
[Modules]
    Setup_VectorRenderModule = disabled

[Map]
    GenerateMaptiles = false
```

On the OpenSim console, `show regions` must list `Home` and `Target`.

To drive the console from scripts, start the simulator with its input on a
named pipe instead:

```sh
mkfifo /tmp/sim.in; sleep infinity > /tmp/sim.in &
cd test-rig/opensim/bin && dotnet OpenSim.dll -console=basic < /tmp/sim.in > /tmp/sim.log 2>&1 &
echo 'show regions' > /tmp/sim.in
```

## Bot user and seat

1. On the OpenSim console create the bot account. With all six arguments it
   asks nothing (the unknown model name falls back to the default avatar):

   ```
   create user Sit Bot secret sitbot@example.com 7e570000-0000-4000-8000-0000000000b0 default
   ```

2. Rez the seat prim in `Target`. Either run the helper, which logs in as
   `Rig Owner`, rezzes a box at 130, 128 and prints its UUID and position
   (`test-rig/rezprim.py Home` rezzes one in the other region):

   ```sh
   test-rig/rezprim.py
   ```

   or log in with a viewer as `Rig Owner` / `rigowner` (login URI
   `http://127.0.0.1:9000/`), rez a prim in `Target` and copy its UUID
   (Build > Edit > General > Copy Keys).
3. Create `russelbot.toml` from `russelbot.example.toml`: keep `login_url`, `user` and
   `password`, set `sit` to the UUID and `position` to a spot next to the
   prim (`[128.0, 128.0, 25.0]` for the helper's prim), and add
   `persist = "cfg"`: the checklists below expect the bot to return to that
   place and sit again, which it does not do without `persist`.

Run the bot with `cargo run -- russelbot.toml`. Add `--verbose` to see every
message name it receives and sends.

OpenSim seats an avatar on a prim from any distance in the region, so the
"too far to sit" case cannot be produced on this rig; the repositioning
teleport is exercised by deleting the prim instead (item 8).

## XMPP server (Prosody)

The XMPP gateway is tried against a local Prosody (tested with 13.0.7;
Arch/Manjaro: `sudo pacman -S prosody`). `test-rig/setup.sh` writes its
config to `test-rig/prosody/prosody.cfg.lua` (git-ignored) from
`test-rig/config/prosody.cfg.lua.in` and registers two accounts on the
virtual host `rig.test`, each with its name as password:

| Account | Role |
|---|---|
| `owner@rig.test` | owner of the bot |
| `stranger@rig.test` | anyone else |

and the component `bot.rig.test` with the secret `rigsecret` on
`127.0.0.1:5347`. Clients connect to `127.0.0.1:5222` without TLS. Start it
in the foreground, as your own user:

```sh
prosody --config test-rig/prosody/prosody.cfg.lua -F
```

`prosodyctl --config test-rig/prosody/prosody.cfg.lua check config` must end
with "All checks passed". (The full `check` also complains about DNS and
certificates, which the rig has none of.)

Prosody also offers STARTTLS, with a certificate for `rig.test` signed by
a CA of the rig's own, `test-rig/prosody/certs/rig-ca.crt`, which
`setup.sh` makes once. Desktop clients need it:

- Gajim: add the account `owner@rig.test` (password `owner`), and under
  the account's connection settings set the host `127.0.0.1`, port 5222.
  It asks once whether to trust the certificate.
- Dino insists on STARTTLS, accepts only certificates the system trusts and
  has no field for the server's address. So `rig.test` has to resolve and
  the CA has to be trusted, which takes root (undo with the same commands,
  `trust anchor --remove` and deleting the line):

  ```sh
  echo '127.0.0.1 rig.test' | sudo tee -a /etc/hosts
  sudo trust anchor test-rig/prosody/certs/rig-ca.crt
  ```
- Conversations on an Android phone: Prosody listens on `127.0.0.1` only,
  so the phone reaches it over USB. With USB debugging on and the phone
  plugged in, `adb reverse tcp:5222 tcp:5222` makes the phone's own
  `127.0.0.1:5222` the rig's, until the cable is pulled. In Conversations,
  switch on "Extended connection settings" in the settings and add the
  account `owner@rig.test` (password `owner`) with the hostname `127.0.0.1`
  and the port 5222.

`test-rig/xmpp.py ACCOUNT [ACTION...]` is a minimal client for the
checklists: it logs in, sends presence, carries out actions such as
`'msg:$control@bot.rig.test:status'` or `'sub:$control@bot.rig.test'` (in
single quotes, for the shell's sake of the `$`), and prints every stanza it
receives. Any desktop client works too, with the account and server
`127.0.0.1`, port 5222, encryption off.

The bot's config gets the table:

```toml
[xmpp]
component = "bot.rig.test"
secret = "rigsecret"
owners = ["owner@rig.test"]
```

## Payments

OpenSimulator has no money of its own, so the rig brings a money module,
`test-rig/money/RigMoneyModule.cs`. `setup.sh` copies it with its
`prebuild.xml` into `test-rig/opensim/addon-modules/RigMoney/` and builds
it with the simulator, and the `OpenSim.ini` it creates selects it. An
`OpenSim.ini` from before needs the line by hand, under `[Economy]` (where
the example has `; economymodule = BetaGridLikeMoneyModule`):

```ini
[Economy]
    economymodule = RigMoneyModule
```

and `test-rig/setup.sh` has to be run again, with the simulator stopped: it
rebuilds the simulator when the module is missing from `bin` or has
changed. The start log then has `[RIG MONEY]: enabled; every avatar starts
with L$1000`.

The module keeps balances in memory only: every avatar has L$1000 when the
module first meets it, and a restart of the simulator forgets everything.
It answers `MoneyBalanceRequest` with the balance (a `MoneyBalanceReply`
whose `TransactionInfo` is all zeros) and `RequestPayPrice` with the root
prim's pay price, as OpenSimulator's sample module does. A
`MoneyTransferRequest` of type 5001 (gift to an avatar) or 5008 (pay an
object) moves the money, and both parties, when online, get a
`MoneyBalanceReply` with `TransactionInfo` filled in as Second Life does:
the type, the payer as source, the avatar paid as destination (for an
object, its owner), the amount, and as item the request's description
(empty: `Payment` for a gift, the object's name for an object). A payment
to an object goes to its owner and starts the `money` event of its
scripts. A payer with too little money, an unknown avatar or object, an
amount below L$1 or another type gets a `MoneyBalanceReply` with
`TransactionSuccess` false and a description saying why; nothing moves. The
simulator marks objects with a `money` event as taking money by itself.

Console commands of the module:

| Command | Does |
|---|---|
| `rigmoney show` | every balance the module knows, and whether it is silent |
| `rigmoney show Rig Alt` | one avatar's balance |
| `rigmoney set Rig Alt 50` | sets an avatar's balance |
| `rigmoney silent on` | transfers still move the money, but nobody gets a `MoneyBalanceReply` about them, nor about refused ones: a payment that is never confirmed |
| `rigmoney silent off` | back to telling both parties |

A third account, `Rig Alt` (password `rigalt`), stands in for the owner's
second avatar, so that money can go between two avatars other than the
bot. Create it on the OpenSim console:

```
create user Rig Alt rigalt rigalt@example.com 7e570000-0000-4000-8000-0000000000a1 default
```

`test-rig/payee.py` rezzes a box that takes money: it logs in as `Rig
Owner` (`--as alt` or `--as bot` for the others), uploads a script with
`llSetPayPrice` and a `money` event, puts it into a box named `Payee box`
(`--name`) at 130, 131 in `Target`, next to the bot's place, and prints
the box's UUID and position and the pay price the simulator gives for it.
The prices are arguments: `--price` for the price box and up to four
buttons, each L$, `hide` or `default`; buttons not given are hidden. When
paid, the box says in local chat (and with `--channel N` on channel N as
well) `paid L$<amount> by <name> (<UUID>)`. `--help` has the rest.

```sh
test-rig/payee.py --price hide 100 250   # no price box; buttons L$100 and L$250
```

A box from an earlier run stays: delete it on the OpenSim console with
`delete object name "Payee box"` and answer `y`.

`test-rig/pay.py` logs in as `Rig Owner` (`--as alt`, `--as bot`), asks for
its balance, pays and prints every `MoneyBalanceReply` and `PayPriceReply`
it gets and what is said in local chat, for three seconds (`--wait`).
`--hex` adds each money message sent and received as hex, from the message
number on.

```sh
test-rig/pay.py 100                     # Rig Owner gives Sit Bot L$100 (type 5001)
test-rig/pay.py 100 "Rig Alt"           # ... Rig Alt
test-rig/pay.py --as alt --object 36424416-7b9e-4620-a3a0-1ec0e53bff49 100
                                        # Rig Alt pays the box (type 5008), after RequestPayPrice
test-rig/pay.py --balance --wait 30     # Rig Owner's balance, then 30 s of what it is told
```

The box's UUID is the one `payee.py` printed. With the box owned by `Rig
Owner`, the third command printed for `Rig Alt` (after its balance; the
box's line and the reply come in either order)

```
PayPriceReply: object=36424416-7b9e-4620-a3a0-1ec0e53bff49 default=-1 buttons=[100, 250, -1, -1]
paid L$100 to 36424416-7b9e-4620-a3a0-1ec0e53bff49 (type 5008)
MoneyBalanceReply: success=True balance=L$1000 transaction=102b7c8e-... description='You paid Payee box (Rig Owner) L$100.'
  TransactionInfo: type=5008 (pay object) source=Rig Alt dest=Rig Owner amount=L$100 item='Payee box'
chat: Payee box: paid L$100 by Rig Alt (7e570000-0000-4000-8000-0000000000a1)
```

while the fourth, running alongside as `Rig Owner`, got the other side of
it, `description='Rig Alt paid you L$100.'` with the same transaction, and
`rigmoney show` had `Rig Owner` L$100 richer.

## Groups

The rig runs OpenSim's Groups V2 with a store of its own,
`test-rig/groups/RigGroupsData.cs`, which keeps the groups in memory (the
rig is on SQLite, for which OpenSim has no groups store): **groups are
gone when the simulator stops**, and `test-rig/group.py` makes them again.
`setup.sh` builds the store as an addon module next to the money module
and writes the lines below into a new `OpenSim.ini`. A rig set up before
needs `setup.sh` run again and these lines added by hand to
`test-rig/opensim/bin/OpenSim.ini`, which `setup.sh` never overwrites:
right under the line `[Groups]`,

```ini
    Enabled = true
    Module = "Groups Module V2"
    StorageProvider = "RigGroupsData.dll"
    ServicesConnectorModule = "Groups Local Service Connector"
    LocalService = local
    MessagingEnabled = true
    MessagingModule = "Groups Messaging Module V2"
    MessageOnlineUsersOnly = true
    NoticesEnabled = true
```

and at the end of the file (the groups service otherwise looks for the
grid-user store in the groups store):

```ini
[GridUserService]
    StorageProvider = "OpenSim.Data.SQLite.dll"
```

The start log then has `Initializing Groups Module V2` and
`GroupsMessagingModule enabled`. The money module takes a group's fee
when Groups V2 lets an avatar join (`ApplyCharge`), and reports it as
transaction type 1004 with the avatar as payer.

`test-rig/group.py` logs in as `Rig Owner` (`as=alt` for `Rig Alt`) and
does one thing; `group.py` alone prints its usage:

```sh
test-rig/group.py create Builders open             # prints the new group's UUID
test-rig/group.py create Dancers fee=250 open      # with a fee of L$250
test-rig/group.py invite Builders                  # invites the bot; `invite Builders alt` Rig Alt
test-rig/group.py say Builders hello all           # starts the session and says a line
test-rig/group.py notice Builders Meeting "Tonight at eight" item   # with the item Agenda attached
test-rig/group.py eject Builders                   # ejects the bot
test-rig/group.py as=alt join <uuid>               # Rig Alt joins, and prints the fee's MoneyBalanceReply
test-rig/group.py as=alt leave Builders            # Rig Alt leaves, and prints the LeaveGroupReply
test-rig/group.py profile Builders
test-rig/group.py listen 60                        # prints the group chat, notices and IMs it gets
```

Only one run per account at a time: a second login of the same account
is refused while the first lasts. `dump` prints the group messages as hex
and the events as LLSD; `test-rig/captures/groups.txt` holds such
captures, which the unit tests read.

What Groups V2 does not do, so the rig cannot show it: an invitation with
a fee (it always says there is no cost, and takes none on acceptance),
refusing a join for closed enrollment (it checks neither enrollment nor
an invitation; the bot refuses that itself), and stored notices. OpenSim
also sends every notice marked as stored, with the time it was sent (the
bot counts one that is less than a minute old as live), marks the lines
of a group's chat as from the group, delivers a speaker's own line back,
has no `ChatSessionRequest`, and makes a group the avatar joins its
active group. Every group member starts in the role Everyone, without the
right to invite.

## Failure-injection checklist

Console commands are typed on the OpenSim console. The console command
`restart` is disabled in current OpenSim; use `region restart notice`.

| # | Inject | Expected | Result (2026-11-18, OpenSim 9d00a55552) |
|---|---|---|---|
| 1 | Start the bot with the rig running | Login, lands in `Target`, `seated on <uuid>` | Pass: seated within 1 s of login |
| 2 | Leave it for 30 minutes with `--verbose` | Still online and seated; no errors; exactly one `AgentRequestSit` | Pass, and longer than planned: 8 h 52 min seated, one `AgentRequestSit`, 31927 agent updates, no resends or dropped packets, no errors; resident memory 8 MB (debug build); Ctrl-C then logged out with status 0 |
| 3 | `stand user name Sit Bot` (the same simulator call as a script's `llUnSit`) | `unseated; sitting again in 5 s`, then `seated` | Pass |
| 4 | Repeat 3 a few seconds after each re-sit | Delays grow 5, 10, 20, 40 s and stop at 60 s | Pass for 5, 10, 20, 40 s; the 60 s cap is covered by unit tests only |
| 5 | `kick user Sit Bot bye` | `session lost: kicked: ...` within 5 s, login after 10 s, seated again | Pass: loss logged in under 1 s |
| 6 | `change region Target`, then `region restart notice "restart" 5` | Session loss with its cause, login after the delay, seated again | Pass: `kicked: The simulator is going down.`, back and seated 10 s later |
| 7 | `shutdown`, wait, start OpenSim again | `login failed (network)` at 10, 20, 40, 80 ... s intervals; recovers after the restart | Pass: delays of 10 s after the loss, then 20, 40, 80 s; recovered on the first attempt after the restart |
| 8 | `change region Target`, then `delete object id <uuid>` | `unseated`, then `sit failed` at growing intervals; after three failures a teleport to the configured position; no re-login | Pass: failures at 10, 20, 40 s delays, then `teleport arrived at the configured position` |
| 9 | `teleport user Sit Bot Home/128/128/25` while the bot is seated | `connected, in region "Home" (not the target region)`, a teleport back to `Target` without a new login, then seated | Pass: back in `Target` and seated 5 s later |
| 10 | Config: `region = "Nowhere"` | Lands in `Home`; `teleport failed: region "Nowhere" not found` at growing intervals; avatar stays online | Pass: retried at 10, 20, 40 s |
| 11 | Config: wrong `password` | At most two login attempts, `giving up: credentials rejected ...`, exit status 1 | Pass: two attempts, exit 1, no password or hash in the log |
| 12 | Ctrl-C while seated | `stop requested; logging out`, `logged out`, exit status 0 within 6 s; an immediate restart logs in without "already logged in" | Pass: logged out in under 1 s; restart 3 s later logged in |
| 13 | Ctrl-C while waiting to retry (rig stopped) | Exits at once with status 0 | Pass |
| 14 | `kill -9` the OpenSim process while the bot is seated | Session loss no later than 60 s after the kill | Pass: `nothing received from the simulator for 60 s`, exactly 60 s after the kill |
| 15 | `alert-user Sit Bot hello`, then `alert hello` | `simulator alert: /hello` (OpenSim adds the slash), then `simulator alert: hello`; the bot stays seated | Pass |

## Chat and IM logging

`test-rig/talk.py` logs in as `Rig Owner` four metres from the bot and talks
to it: four lines of local chat (say, whisper, shout, and one containing a
tab, a line break and a backslash), one instant message, and one line from a
prim it rezzes with the simulator's default script. Run the bot with
`log_chat` and `log_im` set, wait for `seated`, then run the helper.

| # | Inject | Expected | Result (2026-11-18, OpenSim 9d00a55552) |
|---|---|---|---|
| 16 | `talk.py` with `log_chat = "chat.tsv"` and `log_im = "im.tsv"` | One standard-error line and one row per message; chat only in `chat.tsv`, the IM only in `im.tsv`; header row first; seven fields per row | Pass: 5 chat rows, 1 IM row, kinds `say`, `whisper`, `shout`, `im` |
| 17 | The avatar lines of 16 | `avatar_name` and `display_name` filled, object columns empty | Pass: `Rig Owner` in both (OpenSim's display name is the avatar name) |
| 18 | The scripted prim's line of 16 | Owner in the avatar columns, `Object` and the prim's UUID in the object columns | Pass |
| 19 | The line `one<TAB>two<LF>three \ four` of 16 | One row whose text is `one\ttwo\nthree \\ four`; one line on standard error | Pass |
| 20 | Ctrl-C the bot while `talk.py` is still talking | Every chat message the bot received before the signal is in `chat.tsv`; exit status 0 | Pass at three different moments: 2, 3 and 3 messages received, logged and written |
| 21 | `fetch_offline_im` absent, then `true`, with `--verbose` | No `RetrieveInstantMessages` sent; then exactly one, after entering the region, and the bot sits as usual | Pass |
| 22 | Start with `log_im` in a directory that does not exist | Error naming `log_im`, exit status 2, no login attempt | Pass |

Not covered on this rig: an instant message from a script (`llInstantMessage`;
the helper cannot upload a script of its own), and delivery of stored offline
IMs (OpenSim keeps them only with a MySQL/PostgreSQL store or an external
service, neither of which the rig has). Both were checked on Second Life
instead.

## Control socket

`test-rig/listen.py` logs in as `Rig Owner` four metres from the bot, prints
the local chat it hears and the instant messages it gets, and answers each
instant message with `pong: <text>`. It also prints where it sees the bot's
avatar and what the avatar is attached to, what is attached to the bot's
avatar and on which point, the animations it plays and the sounds it
triggers, grants the bot's teleport
requests, prints the bot's teleport offers, and with its `prim` and
`offer=N` arguments rezzes a box that says `Touched.` when clicked and
sends the bot an unasked teleport offer. Run the bot with `socket = true`,
`log_chat` and `log_im` set and `--verbose`, wait for `seated`, start the
helper, then use `rslbot ctl`.

| # | Inject | Expected | Result (2026-11-18, OpenSim 9d00a55552) |
|---|---|---|---|
| 23 | `ctl say hello there`, `/shout over here`, `/whisper psst`, `/me waves`, `-v is not an option here` | Status 0; the helper hears each with its volume; one `control: said ...` line and one `chat` row each | Pass |
| 24 | `ctl say /1 test message`, then `ctl say //second on one` | Status 0; `control: said on channel 1: ...` twice; a `ChatFromViewer` sent for each; nothing heard by the helper and no `chat` row | Pass. What a script listening on channel 1 receives was not observed: the rig has no such script |
| 25 | `ctl say /5` | `there is no text to send`, status 1, nothing sent | Pass |
| 26 | `ctl im "Rig Owner" are you there?`, then `ctl im rig.owner second message` | `sent to Rig Owner <uuid>`, status 0; the helper gets both in one conversation (id = both agent ids combined); one name lookup for the two | Pass, both ways of looking a name up: through the `AvatarPickerSearch` capability, which the bot uses when the simulator offers it (OpenSim does), and through `AvatarPickerRequest`, checked with a build that did not ask for the capability |
| 27 | The helper's `pong` answers to 26 | `im.tsv` has each `im_out` row followed by its `im` row, all with `Rig Owner` in the avatar columns | Pass |
| 28 | `ctl im "Nobody Here" hello`, `ctl im Rig hello` | `the grid knows no avatar named ...`, status 1, no instant message, no row | Pass (`Rig` alone would be `Rig Resident`) |
| 29 | `ctl im <the bot's own UUID> note to self` | `sent to <uuid>`, status 0; an `im_out` row with the name filled in by the lookup | Pass |
| 30 | `ctl dance`, `ctl im "Rig Owner"`, `ctl` | `unknown command`, `takes 2 arguments`, status 1; usage and status 2 for the last | Pass |
| 31 | `kick user Sit Bot bye`, then `ctl say ...` and `ctl im ...` before the next login | `the avatar is not connected to a region`, status 1; nothing said after the bot is back | Pass; `ctl say` works again after the re-login |
| 32 | Start a second bot with the same socket | It exits with status 2 naming `socket`; the first keeps answering | Pass |
| 33 | Ctrl-C the bot, then `ctl say ...` | The socket file is gone; `cannot reach the bot at <path>`, status 1 | Pass |
| 34 | `RUSSELBOT_SOCK` in a directory that does not exist; no `HOME` and no `RUSSELBOT_SOCK`; `socket = "yes"` | Error naming `socket`, status 2, no login attempt | Pass, all three |
| 35 | No `socket` key | No socket file is created | Pass |

### Movement, teleport offers and touch

Run the helper as `test-rig/listen.py 120 prim offer=45`; `<prim>` below is
the UUID it prints.

| # | Inject | Expected | Result (2026-11-19, OpenSim 9d00a55552) |
|---|---|---|---|
| 36 | `ctl status` while seated | `connected: yes`, `region: Target`, a position, `seat: target`, `mode: holding` | Pass |
| 37 | `ctl touch <prim>`, twice | Status 0 each; the box says `Touched.` each time; with `--verbose`, no `RequestMultipleObjects` before the first `touch` | Pass |
| 38 | `ctl touch` with a UUID that does not exist | `scanning for objects within 32 m` in the log, then status 1 naming the object and 32 m | Pass |
| 39 | `ctl stand`, wait, `ctl status` | The helper sees the avatar detached; `placement: manual` in the log; `seat: none`, `mode: manual`; no sit follows | Pass |
| 40 | `ctl sit ground` | Status 0 | Pass as far as the rig shows: the command is accepted and sent. The helper does not decode animations, so the sitting itself was not seen |
| 41 | `ctl sit <prim>` | `seated on <prim>`, status 0; the helper sees the avatar attached; `seat: object <prim>` | Pass |
| 42 | `ctl sit` with a UUID that does not exist, while seated on the box | Status 1 after 15 s; the avatar stays on the box | Pass |
| 43 | `ctl sit chair`, `ctl tp north 1` | Status 1 naming the argument; nothing sent | Pass |
| 44 | `ctl tp 100 120`, then `ctl tp 110 120 40` | `arrived in Target` twice; `position: 100, 120, <height as before>` after the first | Pass |
| 45 | `ctl tp 128 128 25 Home`, `ctl tp 128 128 25 Nowhere`, `ctl tp 120 126 Target` | `arrived in Home` without a new login; `region "Nowhere" not found`, status 1; `arrived in Target` | Pass |
| 46 | `ctl requesttp "Rig Owner" please bring me over` | `asked Rig Owner <uuid> for a teleport`; the helper gets the request and offers; the log says the offer was accepted as requested; the avatar is at the helper's position | Pass |
| 47 | `ctl sendtp rig.owner come and see` | `offered Rig Owner <uuid> a teleport`; the helper prints the offer with the text | Pass |
| 48 | `ctl accept tp "Rig Owner"` with no offer waiting (`accepttp "Rig Owner"` is the same command under its older name) | `there is no teleport offer from Rig Owner`, status 1 | Pass (as `accepttp`; run again on 2026-11-20 as item 138) |
| 49 | The helper's unasked offer, then `ctl accept tp "Rig Owner"` twice | The log notes the offer and that `rslbot ctl accept tp` accepts it; the avatar stays; the first `accept tp` prints `arrived in Target`; the second is refused | Pass (as `accepttp`; run again on 2026-11-20 as items 138 and 139, with `accept tp` and with `accepttp`) |
| 50 | `kick user Sit Bot bye` in manual mode | Login after 10 s with `start: last`; no teleport and no sit afterwards; `mode: manual` | Pass |
| 51 | `ctl home` in the target region, and again after `ctl tp 128 128 25 Home` | `placement: holding`; the bot sits, or teleports to `Target` and sits; `seat: target`, `mode: holding` | Pass, both |
| 52 | `ctl shout over here`, `ctl whisper psst` | The helper hears the shout; `chat [shout]` and `chat [whisper]` rows from the echo | Pass; the whisper was out of the helper's earshot at 20 m |
| 53 | `ctl quit` | Status 0; `logged out`; the bot exits and the socket file is gone | Pass |
| 54 | `scan_distance = 64`, then `ctl touch` with a UUID that does not exist, 14 s after the start | `scanning for objects within 64 m` on entering the region; status 1 at once, naming 64 m | Pass |
| 55 | `scan_distance = 5000`; `requesttp_timeout = 0` | Error naming the key, status 2 | Pass, both |
| 56 | Items 3 and 9 again, with no command given since `home` | The bot sits again and teleports back as before | Pass |

Not covered on this rig: what the scan costs and finds. In these runs
OpenSim described every object in full and none as cached, so the bot had
nothing to ask about and sent no `RequestMultipleObjects` even after a scan
started; that path, and the effect of the scan distance, are covered by
unit tests only until tried on Second Life. (OpenSim does mention an object
as cached once it has stood unchanged for five minutes, though never an
attachment; no scan was run against such objects.) Also not covered: an avatar's request to be
teleported to the bot (unit tests only). A ground sit as seen by others
is covered by item 57.

### Landmarks: `tplm`

Run on 2026-12-01 with the debug build against OpenSim feccd9cc53, with
the config of [Parts of one thing](#parts-of-one-thing-scan---of) and no
seat. `stock.py` had put `Rig landmark`, a landmark of 120, 120, 25 in
`Target`, into `Bot gear`.

| # | Inject | Expected | Result (2026-12-01, OpenSim feccd9cc53) |
|---|---|---|---|
| 423 | `ctl inventory "Bot gear"` | A line for `Bot gear/Rig landmark` with the type `landmark` | Pass |
| 424 | In `Target` at 128, 128: `ctl persist`, then `ctl tplm "Bot gear/Rig landmark"`, `ctl status` | `arrived in Target`, on the same simulator; `position: 120, 120, ...`; `mode: manual`; in the log the landmark by name and UUID, the switch to manual mode and the outcome | Pass, answered in 0.2 s. The log: `control: teleporting to the landmark "Rig landmark" <uuid>`, `placement: manual; ...`, `teleport arrived`. OpenSimulator answers a landmark inside the avatar's own region with `TeleportLocal`, as it answers a `tp` there |
| 425 | `ctl tp 128 128 25 Home`, five seconds later `ctl tplm "Bot gear/Rig landmark"`; three times in a row | `arrived in Target` without a new login each time | Pass, each within a second; the log ends with `connected, in region "Target"` |
| 426 | `ctl tplm <uuid>` with the UUID item 423 printed for the landmark | As item 425 | Pass |
| 427 | In `Home`: `ctl persist`, `ctl tplm "Bot gear/Rig landmark"`, `ctl status`; five seconds later `ctl home` | `mode: manual` in `Target`; then the bot teleports back to `Home` by itself, `mode: holding` | Pass: back at 128, 128 in `Home` ten seconds after `home` |
| 428 | `ctl tplm "Bot gear/Radio"`; `ctl tplm "Bot gear/Nowhere"`; `ctl tplm`; `ctl tplm Bot gear` | Status 1 each, and the avatar stays: the radio is an object, not a landmark; no item `Nowhere` in `Bot gear`; `tplm` takes 1 argument | Pass, all four; the mode stays `holding` |
| 429 | `ctl rlv mode on`, `ctl rlv cmd @tplm=n`, `ctl tplm <uuid>`; `ctl tp 100 100 26` | The first refused naming `tplm` and the operator; the `tp` carried out | Pass, both |
| 430 | `ctl rlv cmd @tplm=y`, `@tploc=n` and `@tplocal=n`; `ctl tp 110 110 26`; `ctl tplm <uuid>` | The `tp` refused naming `tploc`; the landmark teleport carried out | Pass: `arrived in Target` |
| 431 | `ctl sit ground`, `ctl rlv cmd @unsit=n`, `ctl tplm <uuid>`; `ctl rlv mode override`, `ctl tplm <uuid>` | Refused naming `unsit`; under the override carried out, and `rlv: on again; \`tplm\` was exempt` in the log | Pass, both |

Found on this run: a `tplm` given in the same second as the arrival of a
teleport out of the landmark's own region, `ctl tp 128 128 25 Home` from
`Target` and at once `ctl tplm` back into `Target`, lost the session once
out of two tries (`simulator handshake timed out`). OpenSimulator was still
ending the first teleport (`Found presence Sit Bot unexpectedly still child
in Home`, 25 seconds later) and did not complete the second. Five plain
`tp` hops between the two regions without a pause all arrived: `tp` asks
the map for the region first, which gives the simulator its time, and
`tplm` asks nothing. With five seconds between the hops (item 425) every
landmark teleport arrived. A viewer's user is not that fast; a script that
chains teleports should wait for a moment after an arrival.

Not covered on this rig: a link to a landmark (unit tests of the inventory
lookup), a landmark whose region is gone, and Second Life.

### Touching a prim by its name

Run on 2026-12-10 with the debug build against OpenSim feccd9cc53, with
a config of the account alone (no place, no seat) and `socket = true`.
`stock.py` had put `Radio` into `Bot gear`: a linkset of three prims, the
root `Radio`, `Volume up`, whose script says `Volume up.`, and `Case`. The
avatar wore `RLV gear/Relay` on the chest throughout. `listen.py` printed
the chat.

| # | Inject | Expected | Result (2026-12-10, OpenSim feccd9cc53) |
|---|---|---|---|
| 1060 | `ctl touch <radio item> --prim "Volume up"` while `Radio` is not attached | Status 1 after 10 s: the item is not attached, and was not within 10 s; nothing sent | Pass, after 10.0 s. The log has `touch: waiting for <item> to be attached` |
| 1061 | `ctl touch <bell item>` (a sound) and `ctl touch <unknown uuid>` | Refused as before, as an object not known to the bot: the inventory says neither is an object item, so neither waits for an attachment | Pass. The first took 10 s: it started the object scan and waited for it, as a `touch` of an unknown UUID did before this change; the second came after that scan and was refused at once |
| 1062 | `ctl attach "Bot gear/Radio" HUD Center`, `ctl scan --of <radio item>` | The child prims listed with their names | Pass: `Volume up` (`scripted,touch,attachment,child`) and `Case`; the root is the object itself and is not listed |
| 1063 | `ctl touch <radio item> --prim "Volume up" --face 3`; then `--prim "  volume UP "` | Status 0 each; the helper prints `chat 1 Volume up: Volume up.` each time; the log has `control: touched <uuid of Volume up>` | Pass, the first in 0.26 s (the names were asked for), the second in 7 ms |
| 1064 | `ctl touch <radio item> --prim Radio`; `ctl touch <uuid of Case> --prim "Volume up"` | The root prim is touched by its name; a child prim given as the object stands for the whole linkset | Pass: `touched <root>` and `touched <uuid of Volume up>`, which said `Volume up.` |
| 1065 | `ctl touch <radio item> --prim Nowhere` | Status 1: `no prim of <radio item> is named "Nowhere"`; nothing sent | Pass. The first run named the root prim's UUID instead of the item the command gave; fixed, and run again with the fix |
| 1066 | `Radio` worn on HUD Center, `ctl quit`, the config's `startup` set to `touch <radio item> --prim "Volume up" --face 3` and `say ready`, then start the bot with `listen.py` listening | The touch waits for the HUD the simulator brings back, clicks `Volume up`, and only then the script says `ready` | Pass: `waiting for <item> to be attached` at 23:10:59, `item <item> is on HUD Center` in the same second, `touched <uuid>` and `said on channel 0: ready` at 23:11:00. The helper printed `Volume up.` before `ready`. `Volume up` had a new UUID after the login, as HUD prims do |
| 1067 | `rezprim.py name=Twin child=Button childtouch where east=3`; `ctl touch <root> --prim button --face 2 --at 0.25,0.75` | The child prim's script says where it was touched | Pass: `Touched face 2 at 25,75.` |
| 1068 | `rezprim.py name=Twin child=Twin east=4`; `ctl touch <root> --prim twin` | Status 1: `2 prims of <root> are named "twin"`; nothing sent | Pass, in 0.26 s (the names were asked for first). The linkset of item 1067, whose root alone is named `Twin`, was touched by that name |

Not covered on this rig: names that never come (a simulator that answers
ObjectSelect always sends them here; unit tests cover it), the session lost
or the region changed while a touch waits, and Second Life.

### Attachments restored

Run on 2026-12-10 with the debug build against OpenSim feccd9cc53, with
a config of the account alone (no place, no seat) and `socket = true`.
The avatar wore `Bot gear/Radio` on HUD Center and `RLV gear/Relay` on the
chest. The startup script's head made and enabled `restored` for
`attachments_restored`, with the filter `$ev.compared == false` and the
action `say $"restored ${ev.missing.count()}"`, and `hud` for it with the
action `touch <radio item> --prim "Volume up" --face 3`; its rest said
`ready`. The rig has no outfit service (item 105), so the bot has no
folder to compare and the event comes with `compared` false.

| # | Inject | Expected | Result (2026-12-10, OpenSim feccd9cc53) |
|---|---|---|---|
| 1069 | Start the bot | `restored 0` said 20 s after the region entry, once; `hud` clicks `Volume up` then, and not before | Pass: in `Target` at 01:08:36, both attachments shown in that second, `restored` and `hud` acting at 01:08:56; `touched <uuid of Volume up>`, which said `Volume up.` |
| 1070 | 12 s later: `ctl handler late event attachments_restored`, `... action say $"late ${ev.missing.count()}"`, `... enable`; 2 s later `disable` and `enable` again | `late 0` said at each enabling, and `restored` and `hud` act no more | Pass: `late 0` at 01:09:08 and 01:09:10, nothing else acting |
| 1071 | `ctl handler late disable`, `... filter add '$ev.compared' == true`, `... enable` | The event goes through the filter at the enabling: nothing said | Pass |
| 1072 | `ctl tp 128 128 25 Home`, then 28 s | No handler acts: the event is once per login | Pass: `arrived in Home`, both attachments shown again, nothing acting until the bot was stopped |

Not covered on this rig: the event with `compared` true, which needs the
Current Outfit folder of a grid with the outfit service (unit and bot
tests cover the folder read at the region entry, the event before 20 s,
a restored object, one given up on, and one refused under RLV), and a
new login after a lost session.

## Optional region, seat and start

These configs leave out `region`/`position` or the seat. `listen.py` prints
`bot ground sit: yes|no` from the animations the bot's avatar plays. The
bot account's home was never set on this rig; a login asking for `home`
then lands at 128, 128 in `Home`, the grid's default region.

| # | Inject | Expected | Result (2026-11-19, OpenSim 9d00a55552) |
|---|---|---|---|
| 57 | `ctl sit ground`, then `ctl stand`, with `listen.py` running | `bot ground sit: yes`, then `no` | Pass |
| 58 | Config with only the account and `socket = true`; `ctl tp 100 100 25 Home`, `ctl home`, then five minutes left alone | `start: last`; `connected, in region "Target"` without "target region"; no teleport or sit of the bot's own; `seat: none`, `mode: holding`; after `home` still in `Home` | Pass: `placement: holding; no region or seat is configured, the avatar stays where it is` |
| 59 | Avatar left in `Target`; `start = "latest"`, quit, then `start = "home"` | First `start: last` and `Target` at the position it left; then `start: home` and `Home` | Pass: 60, 70 in `Target`, then 128, 128 in `Home` |
| 60 | `region`, `position` and `sit = "ground"`, with `listen.py` running; then `ctl stand`, `ctl home`, `ctl tp 100 100 25 Home`, `ctl home` | `sitting on the ground` once after login and `bot ground sit: yes`; `no` after `stand`; `yes` after `home`; after the second `home` a teleport to `Target` and a ground sit there; `seat: none` while sitting on the ground | Pass. The ground sit sent in the same second as the region entry took effect both after the login and after the teleport |
| 61 | `sit = <uuid>` without `region`, avatar last in `Target` | `start: last`, no teleport, `seated on <uuid>`, `seat: target` | Pass: seated within 1 s |
| 62 | The same config, avatar last in `Home` | Sit attempts fail at growing intervals; never a teleport | Pass: four failures, delays 5, 10, 20, 40 s, still in `Home` |
| 63 | The config of item 1 with `object`; then with that key renamed to `sit` | Same behaviour; one line `` `object` is deprecated; write the same value as `sit` `` with the first only | Pass |
| 64 | `start = "last"`; `start = "home"` with `region`/`position`; `sit` with `object` | Error naming the keys, status 2 | Pass, all three |

Covered by unit tests only: a refused login with `start = "home"` falling
back to the last location, the single login attempt with a wrong password
and no `region`, the ground sit after standing up from an object, and the
sit backoff's one-minute cap without a region. Not tried on Second Life:
any of the above, in particular whether a ground sit sent right at region
entry takes effect there.

## Holding a place: `persist`

Since `add-persist-command` the bot holds a placement that `persist` in the
config and `rslbot ctl persist` choose. The items above were run with what
is now `persist = "cfg"`; items 58, 61 and 62 describe the behaviour before
this change and are superseded by items 71 and 72.

Items 65, 67, 71 and 72 were run without a `persist` key, when that meant
`persist = "cur"`; the key is written out below, as it has to be now. A
config without `persist` has since become the same as `persist = "off"`
(item 69). That default was not run on the rig again: the key being
absent is covered by unit tests only.

The configs here have `position = [120.0, 120.0, 25.0]`, ten metres from
the seat prim (at 130, 128, 25.55 in `Target`), so that a held position
shows whether it is the configured one or the seated one. `rezprim.py Home`
rezzed a second prim, at 130, 128, 25.2 in `Home`; `<home prim>` below.
Where a position is compared, the other side is `listen.py`'s
`bot at ...` line (the avatar's offset on its seat, or its place in the
region when it stands) and the prim's location from the console's
`show object id`.

| # | Inject | Expected | Result (2026-11-19, OpenSim 9d00a55552) |
|---|---|---|---|
| 65 | `region`, `position`, `sit`, `persist = "cur"`; then `ctl status` | After `seated`: `config: persist cur cur` and `placement: holding` with the seated position and the seat; the same on the `persist` line; `seat: target` | Pass: `Target/129.33/127.6/26.45 <uuid>`, persisted in the second of the sit. The simulator answered the request about the seat with an `ObjectUpdateCompressed` |
| 66 | `ctl stand`, `ctl sit <uuid>`, `ctl status`, with `listen.py` running | The bot's position is the prim's plus the offset the helper sees | Pass: the helper saw `-0.7 -0.2 0.9` on the prim; 130, 128, 25.55 plus that is the bot's `129.33, 127.85, 26.45`. Standing, the helper's one full update said z 27.1 and the bot, following the avatar down, 26.01 |
| 67 | `kick user Sit Bot bye` after item 65 | Login asking for the persisted location, then seated again | Pass: `start: uri:Target&129&128&26`, seated in the same second |
| 68 | `persist = "cfg"`; items 3, 5 and 9 again; then the same config with a `sit` UUID that does not exist (in place of item 8, which deletes the prim) | Holds `Target/120/120/25 <uuid>` before and after sitting; re-sit after 5 s; login at `uri:Target&120&120&25`; return from `Home` to 120, 120, 25; three failed sits, then a teleport to 120, 120, 25, and no `config: persist` line | Pass, all of it |
| 69 | `persist = "off"`; `stand user`, `kick user`, then `ctl home` | Sits once, `the avatar is in place and persist is off`, `mode: manual`; no re-sit; login with `start: last` and no sit; `home` sits on the configured object | Pass |
| 70 | `persist = ["cfg", "cur"]`; a `[persist]` table with `position = "cur"`, `sit = "cfg"` | `config: persist cfg cur` holding `Target/120/120/25 ...`; `config: persist cur cfg` holding the seated position | Pass, both; with the array, `teleport user ... Home/...` was answered by a teleport to 120, 120, 25 and a sit |
| 71 | Account and `persist = "cur"` only, avatar last in `Target` (was item 58) | `start: last`; holds the place it arrived at with `stand`; teleports back after `teleport user ... Home/...`; after a kick logs in asking for that place; never sits | Pass: `persist: Target/129.33/127.6/26.45 stand`. The location is the one the login reported; the avatar then settled 0.5 m lower |
| 72 | `sit = <uuid>` and `persist = "cur"` without `region`: avatar last in `Target` (was item 61), then last in `Home` (was item 62) | In `Target`: sits, holds the seated position, returns and sits again after `teleport user`. In `Home`: holds `Home/...`, three failed sits, then a teleport to that place, and sitting goes on | Pass, both: failures at 15 s with delays of 5, 10 and 20 s, then `teleporting to "Home" at 128, 128, 25.96` |
| 73 | During item 72 in `Home`: `ctl tp 128 128 25 Target`, `ctl sit <uuid>` | `mode: manual`, and no `config: persist` line afterwards although the avatar now sits on the configured object | Pass |
| 74 | `ctl tp 100 100 25 Home`, `ctl sit <home prim>`, `ctl persist`; then `teleport user Sit Bot Target/128/128/25` | The command prints the place in `Home` and the prim, exit status 0, no new sit request; the bot teleports back to `Home` and sits again | Pass: `Home/129.33/127.53/26.34 <home prim>` |
| 75 | From `Home`, seated: `ctl persist "Target/128/128/25" ground`, with `listen.py` running | Status 0 at once; `standing up`, a teleport to `Target`, `sitting on the ground`; `bot ground sit: yes` | Pass |
| 76 | In `Target` at 128, 128: `ctl persist Target/10/10/25 stand` | The avatar stands up from the ground and is not moved | Pass: `bot ground sit: no`, position still 128, 128 |
| 77 | Seated: `ctl persist cur stand`; seated again: `ctl persist cur unchanged`, then `stand user`; seated: `ctl persist cur ground` | Stands up; stays seated, and after the simulator unseats it no sit request follows; stands up and then sits on the ground | Pass: no `AgentRequestSit` after the unseat; the helper saw the avatar leave the prim and then `bot ground sit: yes` |
| 78 | `kick user`, then before the next login `ctl persist`, `ctl persist cfg cfg` | The first: `the avatar is not connected to a region`, status 1, nothing changed. The second: status 0, and the login that follows asks for the configured position and sits | Pass |
| 79 | After item 74: `ctl tp 128 128 25 Target`, `ctl home` | `home` prints the persisted place in `Home` and the bot goes there and sits, not to the configured `Target` | Pass |
| 80 | `ctl sit <uuid>`, `ctl tp 110 120 30`, `ctl persist "Home/100/100/25" stand`, then `ctl persist last_cmd last_cmd` | Prints `Target/110/120/30 <uuid>`; the bot teleports there and sits | Pass |
| 81 | Seated in `Target`: `ctl persist "Home/128/128/25" cur`; `ctl persist cur <home prim>`; with the last `tp` in `Home` and the last `sit` in `Target`: `ctl persist last_cmd last_cmd` | Status 1 naming both regions each time; `persist` line and `mode` unchanged | Pass, all three |
| 82 | `ctl persist Target/128/128 stand`, `ctl persist cur chair`, `ctl persist Blue Lagoon/128/128/25 stand` (unquoted), `ctl home now` | Status 1 naming the argument and its accepted forms; for the third, that a region name of several words has to be quoted | Pass |
| 83 | `--verbose` without `scan_distance`, over all the runs above | One `RequestMultipleObjects` each time the avatar becomes seated, none otherwise | Pass: 15 of 15, 3 of 3, 2 of 2, 2 of 2, 1 of 1, and none in the runs where the avatar never sat |

Not covered on this rig: a seat in a linkset (the prims here are single, so
the prim the simulator names is the one asked for; the difference is in
unit tests only), a seat that is turned or that moves, and an avatar pushed
by a script (unit tests only). OpenSim answered the request about the seat
at once; the 10-second wait and the fallback to the position before the
sit are covered by unit tests only. Not tried on Second Life: any of this,
in particular whether the simulator there answers the request about the
seat and in which form, and the positions in its terse updates.

## Inventory, attachments, animations and sounds

`test-rig/stock.py` gives the bot account something to work with. It logs
in as `Sit Bot`, so the bot has to be stopped while it runs, makes the
folder `Bot gear` at the top of My Inventory (a `Bot gear` from an earlier
run goes to the Trash and is deleted first) and puts five items into it:
the objects `Radio` and `Watch` (boxes it rezzes and takes), the animation
`Dance` (a copy of the library's `tpose2`), the sound `Bell` (OpenSim's
click sound, uploaded as a new asset) and the landmark `Rig landmark` of
where the helper stands, which is 120, 120 in `Target` unless a region is
named. `Radio` is a linkset of three prims since 2026-12-01: its child
prims are `Volume up`, whose script says `Volume up.` for all to hear and
`volume: up` to its owner when it is touched, and `Case`; the script's own inventory item goes to the Trash. The account
also has what OpenSim gives every new one, among it
`Clothing/Default Shirt`.

```sh
test-rig/stock.py                 # prints: stocked Bot gear/ (<uuid>) with Radio, Watch, Dance, Bell and Rig landmark, ...
```

`listen.py` prints, besides what is described above,
`bot attachment <item> on point <N>` and `bot attachment <item> gone` from
the object updates and kills it gets, `bot plays <asset>` and
`bot stops <asset>` from the bot avatar's animation list, and
`bot sound <asset> at <x> <y> <z> gain <g>` for a sound the bot triggers.
OpenSim describes the bot's avatar to the helper only when something about
it changes, so the helper takes an attachment on any avatar but its own to
be the bot's: the rig has just the two.

The items below were run with the config of item 1 plus `socket = true`,
`--verbose`, the release build, and `listen.py` running four metres away.
`<radio>`, `<watch>` and `<gear>` are the UUIDs `inventory` prints for the
two objects and the folder.

| # | Inject | Expected | Result (2026-11-19, OpenSim 9d00a55552) |
|---|---|---|---|
| 84 | `ctl inventory` | One line of five tab-separated fields per entry, in the order of the paths, folders with a `/` at the end; the Library is not in it; status 0; one log line with the count and no line per entry | Pass: 39 entries, among them `Bot gear/` with its four items, `Clothing/Default Shirt` as `clothing shirt`, the body parts as `bodypart` with `shape`, `skin`, `hair`, `eyes`, and the six links of `Current Outfit/` as `link`. With `--verbose`: four requests, of 1, 10, 10 and 1 folders |
| 85 | `ctl inventory "Bot gear"`, `ctl inventory -n Clothing`, `ctl inventory <gear>`, `ctl inventory -n /` | The four items; the two pieces of clothing; the same four lines with their full paths; the folders at the top | Pass, all four |
| 86 | `ctl inventory -a` before and after `ctl attach "Bot gear/Radio" left hand`; `ctl inventory -a Clothing` | Nothing and status 0; then the one line `<radio> object Left Hand attached Bot gear/Radio`; nothing | Pass |
| 87 | `ctl inventory Nowhere`, `ctl inventory "Bot gear/Radio"`, `ctl inventory -x`, `ctl inventory Objects Clothing` | Status 1: `no folder named "Nowhere" was found in My Inventory`; `no folder named "Radio" was found in "Bot gear"`; the option named; `takes one folder`. Nothing asked of the grid for the last two | Pass |
| 88 | `ctl attach "Bot gear/Radio" left hand` | `"Radio" <uuid> is attached to Left Hand`, status 0, within a second; the helper prints `bot attachment <radio> on point 5`; the log has the request and the outcome | Pass |
| 89 | `ctl attach <watch> 5` while the radio is on the left hand | Attached to `Left Hand` as well; `inventory -a` lists both; the helper sees both on point 5 | Pass: nothing was taken off to make room |
| 90 | `ctl attach "Bot gear/Radio" Chest` while it is attached; `ctl attach "Bot gear/Dance"`; `ctl attach "Bot gear/Radio" elbow`; `ctl attach "Bot gear"`; `ctl attach /` | Status 1: `is attached to Left Hand already`; `is an animation, not an object`; `"elbow" is not an attachment point`; `no item named "Bot gear"`; `My Inventory itself is a folder`. Nothing sent to the simulator | Pass, all five |
| 91 | `ctl detach left hand` with both attached | One answer naming `Radio` and `Watch`, status 0; the helper prints `gone` for both; `inventory -a` prints nothing | Pass |
| 92 | `ctl attach "Bot gear/Radio"` (no body part) after it was on the left hand, and again after it was on the chest | Attached where it was last | Pass: `Left Hand`, then `Chest`. OpenSim keeps the last point with the object, not in the inventory item, so the listing shows `-` for it while it is not attached |
| 93 | `ctl detach "Bot gear/Radio"`; `ctl wear "Bot gear/Radio"`; `ctl unwear "Bot gear/Radio"` | Detached; attached as by `attach`; detached | Pass |
| 94 | `ctl detach "Bot gear/Watch"` (not attached), `ctl detach Chest` (nothing on it) | Status 1: `is not attached`; `nothing is attached to Chest` | Pass |
| 95 | `ctl attach "Bot gear/Radio" HUD Center`, `ctl tp 128 128 25 Home`, `ctl inventory -a`, `ctl home`, `ctl inventory -a` once seated again | `is attached to HUD Center`; in `Home` and back in `Target` the listing shows the radio on `HUD Center`; the log has `attachment: item <radio> is on HUD Center` after each arrival | Pass. OpenSim described the attachment in full after each teleport. Commands given while the teleport back was under way (it took 12 s) answered `the avatar is not connected to a region` |
| 96 | `ctl attach "Bot gear/Radio" right hand`, 20 s later `ctl quit`, then start the bot | Without any command: `attachment: item <radio> is on Right Hand` in the log, and `inventory -a` lists it | Pass. With the bot stopped within a second of the attach, OpenSim had not saved the attachment yet and the avatar came back without it (`attachments show Sit Bot` on the console: none), which the bot reported correctly |
| 97 | `ctl anim play "Bot gear/Dance"`, `ctl anim stop "Bot gear/Dance"`, and `stop` once more | `playing "Dance" <uuid>`, `stopped ...`, `stopped ...`, status 0 each; the helper prints `bot plays 01645eeb-...` (the animation's asset) and then `bot stops` it | Pass |
| 98 | `ctl anim play "Bot gear/Radio"`, `ctl anim pause "Bot gear/Dance"`, `ctl anim play` | Status 1: `is an object, not an animation`; the two forms of `anim` named, twice | Pass |
| 99 | `ctl sound "Bot gear/Bell"`; `ctl sound "Bot gear/Dance"` | `played "Bell" <uuid>`, status 0, and the helper prints `bot sound <asset> at <the bot's position> gain 1.0`; then status 1, `is an animation, not a sound` | Pass. A first version of `stock.py` made the sound item without an asset; `sound` refused that one with `the inventory does not give the bot the sound itself` |
| 100 | `ctl wear "Clothing/Default Shirt"`, `ctl unwear shirt`, `ctl unwear skin`, `ctl wear "Bot gear/Bell"` | Status 1: twice `this grid makes the avatar's appearance in the viewer, which the bot cannot do; ...`; `skin can only be replaced, with wear`; `is a sound, which cannot be worn`. `inventory "Current Outfit"` unchanged | Pass |
| 101 | Seated in holding mode: all of the above but item 95 | `ctl status` still shows `seat: target` and `mode: holding` | Pass |
| 102 | `kick user Sit Bot bye`, then before the next login `ctl inventory`, `attach`, `wear`, `detach` of an item and of a body part, `unwear shirt`, `anim play`, `sound` | Status 1, `the avatar is not connected to a region`, for each; nothing is done after the bot is back | Pass, all eight; `inventory -a` after the re-login printed nothing |
| 103 | Two folders `Bot gear` at the top (left by an earlier `stock.py`), `ctl inventory "Bot gear"` | Status 1; the error lists the folders' UUIDs | Pass, with three of them, while `stock.py` did not yet clear up after itself (debug build): `My Inventory holds 3 folders named "Bot gear": ...; name one by its UUID` |
| 104 | `--verbose`, no inventory command given: items 1, 3 and 9 | As before; no line starting `inventory:` in the log (each request to the inventory service writes one), and no message sent that was not sent before | Pass: login, seated; re-sit after `stand user`; back from `Home` and seated. Sent: `AgentUpdate`, `CompletePingCheck`, `UseCircuitCode`, `CompleteAgentMovement`, `RegionHandshakeReply`, `AgentThrottle`, `AgentRequestSit`, `AgentSit`, `RequestMultipleObjects` (one per sit), `MapNameRequest`, `TeleportLocationRequest` |
| 105 | What loses an attachment on Second Life (README, Status): `attach "Bot gear/Radio" Right Hand`, 20 s, `quit`; log in; `attach "Bot gear/Watch" Right Hand`, 15 s, `detach "Bot gear/Watch"`, 20 s, `quit`; log in; `inventory -a` | `Radio` is listed on `Right Hand` at both logins | Pass: listed both times, and `attachment: item ... is on Right Hand` in each login's log. OpenSim does not lose it |
| 106 | `attach "Bot gear/Watch" Left Hand` and `quit` within the same second; log in; `inventory -a` | As in item 96: OpenSim has not saved it | `Watch` is not attached after the login, twice out of two tries (the other with `Radio`). OpenSim saves a changed appearance five seconds after the change (`DelayBeforeAppearanceSave`), and a logout before that loses it. Not a fault of the bot, and not what `restore_attachments` is for |
| 107 | `restore_attachments` at its default (on), `--verbose`: items 1, 3 and 9, half a minute without a command after the login, then items 88 to 94 and 96 | As before. OpenSim offers no outfit service, so nothing is restored: no line starting `inventory:` before the first command, and none with `restor` at all | Pass: seated at login, again 5 s after `stand user`, back from `Home` and seated 10 s after the teleport; the log's only word on the matter is `the simulator has no outfit service`. Attach and detach answers as in items 88 to 94 (`attach` of the attached radio, of an animation and to `elbow` refused; both objects on `Left Hand` detached by body part). After item 96's new login the radio was reported on `Right Hand` and 31 s passed without an `inventory:` line until `inventory -a` was run |

Not covered on this rig, because OpenSim has neither service: wearing and
taking off clothing and body parts, and the bookkeeping in the Current
Outfit folder after an attach or a detach (unit tests against a local HTTP
listener only; what the bot sends is taken from viewer source). For the
same reason the rig cannot show an attachment being restored after a login,
or an attach that arrives late getting its link: unit tests only until
tried on Second Life. Also not
covered: an attachment described in the compressed form or as a cached
object (OpenSim describes attachments in full; unit tests only for the
compressed form, and a cached one the bot would not learn of), an
attachment detached by its own script, an attach the simulator refuses
(the 30-second error and the simulator's alert in it are in unit tests
only), a listing that takes longer than 50 seconds, and a link in a path
(OpenSim's default inventory has links only in `Current Outfit`, where they
were listed as `link`). What was tried on Second Life is under Status in
`README.md`.

## RLV

`test-rig/relay.py` gives the bot account what nothing else on the rig
has: scripted objects of its own that say RLV commands to their owner. It
logs in as `Sit Bot`, so the bot has to be stopped while it runs, uploads
one script, rezzes the box `Relay box` with it two metres from the bot's
landing point and puts a second one, `Relay`, into the folder `RLV gear`
at the top of My Inventory (an `RLV gear` from an earlier run goes to the
Trash and is deleted first). The script says to its owner what its owner
says on channel 77, and repeats on channel 0, as `heard on 5: ...`, what
its owner says on channel 5:

```sh
test-rig/relay.py                 # prints the box's UUID and: stocked RLV gear/ (<uuid>) with Relay
rslbot ctl say /77 @versionnew=5  # the box tells the bot `@versionnew=5`; the bot answers on channel 5
```

A `Relay box` from an earlier run stays in the region and would say every
command a second time: delete it first on the OpenSim console with
`change region Target`, `delete object name "Relay box"` and `y`.

The items below were run with the config of item 1 plus `socket = true`,
`rlv = true`, `log_chat` and `--verbose`, the release build, a
`RUSSELBOT_SOCK` of the run's own, and a second prim `<bench>` rezzed with
`rezprim.py` beside the seat. `say /77 X` stands for
`rslbot ctl say /77 X`, which makes the box say `X` to the bot.

| # | Inject | Expected | Result (2026-11-19, OpenSim 9d00a55552) |
|---|---|---|---|
| 108 | `rlv status`; `say /77 @versionnew=5`; `say /77 @version=5,versionnum=5` | `rlv: on`, `persist: drop`; one `rlv: Relay box <uuid>: ...: said "..." on channel 5` line per query; the box repeats each reply | Pass: `RestrainedLove viewer v0.1.0 (RusselBot 0.1.0)`, `RestrainedLife viewer v0.1.0 (RusselBot 0.1.0)` and `10000`, each heard back from the box as `heard on 5: ...`. `chat.tsv` has the `@` lines as kind `owner` and the box's echoes as `say` |
| 109 | Holding the seat (`persist = "cfg"`): `say /77 @unsit=force`, `status`, `home` | `rlv: ...: as \`stand\``, `rlv: standing up`, `placement: manual`; `seat: none`, `mode: manual`, the seat still on the `persist` line; `home` sits again | Pass |
| 110 | `say /77 @sit:<bench>=force`; `say /77 @sitground=force` | Seated on the bench, `mode: manual`; the ground sit is sent | Pass. The ground sit changes nothing while the avatar sits on an object, as with `ctl sit ground` |
| 111 | `say /77 @detach=n,getstatus=5,nonsense` | Two `not supported` lines and one `malformed: it has no \`=\``; nothing said on channel 5, nothing changed | Pass |
| 112 | `say /77 @sit:<a UUID that is no object>=force` | `rlv: sit refused: the simulator did not confirm the sit within 15 s` and `sit failed: ...` 15 s later | Pass |
| 113 | `say "/77 @tpto:Home/128/100/25;1.57=force"`; in `Home`, `rlv cmd @tpto:256384/256128/25=force` | The avatar arrives in `Home` at 128, 100; then in `Target` at 128, 128 (`Target` is at 1001, 1000, so its corner is 256256, 256000); `mode: manual` | Pass, both; the second logs `rlv: teleporting to 128, 128, 25 in the region at 256256, 256000` |
| 114 | `rlv cmd @tpto:Nowhere/1/2/3=force,versionnum=5`; `rlv cmd @tpto:north/128=force`; `rlv cmd @detachme=force` | `ok` for the teleport and `the avatar is not connected to a region` for the query behind it, status 1; `rlv: tp refused: region "Nowhere" not found` seven seconds later; the other two refused with their reasons, status 1 | Pass |
| 115 | `rlv cmd @versionnum=5`; `rlv cmd @versionnum=5,detach=n` | `versionnum=5: 10000`, status 0; both lines on standard error, the second `detach=n: not supported`, status 1 | Pass |
| 116 | `attach "RLV gear/Relay" left hand`, `say "/77 @detach:left hand=force"`; `attach ... HUD Center`, `say "/77 @remattach:center=force"`; `attach ... chest`, `say "/77 @detachme=force,remoutfit:shirt=force,detach:chin=force"` | `Relay` is detached each time; from the worn relay `@detachme` is carried out as `detach <its item>`, from the box it is refused as `the sender is not attached`; `remoutfit` is refused for want of the outfit service; `nothing is attached to Chin` | Pass. Worn and rezzed relay both hear channel 77, so every command is dealt with twice; the second detach of the same item finds it gone already |
| 117 | `rlv mode off`; `say /77 @versionnew=5,unsit=force`; `rlv cmd @unsit=force`; `rlv mode on` | Nothing answered or done, no `rlv:` line but the two for the switch; `rlv cmd` refused naming `rlv mode on`; the `@` line is in `chat.tsv` | Pass |
| 118 | `rlv persist follow`; standing in manual mode, `say /77 @sit:<bench>=force`; `status` at once and ten seconds later | `rlv: ...: persist cur <bench>` and `placement: holding Target/<where it stood> <bench>`; the bot sits; `rlv: following: persist cur cur` and `placement: holding Target/<the seat> <bench>`; `mode: holding` | Pass: 128/128/26.03 first, 129.33/128/26.34 within the second |
| 119 | Then `stand`, `home`; `kick user Sit Bot bye` | Manual mode; `home` sits on the bench; after the kick the bot logs in and sits on the bench | Pass |
| 120 | `say /77 @unsit=force`; `say /77 @sitground=force` | `rlv: following: persist cur stand` and `... ground`; `mode: holding` after each, the `persist` line ending in `stand`, then `ground` | Pass |
| 121 | `say "/77 @tpto:Home/100/120/30=force"`; `rlv cmd @sit:<bench>=force`; `kick user Sit Bot bye` | `placement: holding Home/100/120/30 stand` on arrival; the sit refused naming `Target` and `Home`, nothing changed; the next login is in `Home` | Pass |
| 122 | `rlv cmd @tpto:Nowhere/1/2/3=force`; then `rlv cmd @tpto:256384/256128/25=force` | Manual mode while the teleport is under way; `rlv: not following: the teleport failed; back to holding as before` and the `Home` placement unchanged; then `holding Target/128/128/... stand` | Pass |
| 123 | `say /77 @sit:<a UUID that is no object>=force`; forty seconds; `home`; `persist cur stand` | The UUID is held at once and the sit is tried again after 5 and 10 seconds; `home` holds the same and tries again; `persist cur stand` ends it | Pass |
| 124 | The bot started with a `[persist]` table of `atstart = true` and `rlv = "follow"`; with only `rlv = "follow"`; with `atstart = false` and `sit = "cfg"` | `config: persist cur cur` after the first sit, `persist: follow`; manual mode after the first sit, `persist: follow`; rejected naming `persist.atstart` and `persist.sit` | Pass, all three |

Not covered here: RLV commands that arrive during a login or a teleport
(the relay only says what the bot says, and the bot cannot talk then; the
keeping and its limit are unit-tested), an attachment that asks for the
version by itself when it is rezzed, `@remoutfit` carried out (OpenSim
offers no outfit service), a region larger than 256 metres for the global
`@tpto`, and `@detachme` from a child prim. Nothing of RLV has been tried on
Second Life.

## Permission requests

`test-rig/asker.py` gives the rig what asks the bot for things. It logs in
as `Rig Owner`, uploads one script and rezzes two boxes with it next to
the seat, `Asker box` and `Asker box 2`, which stay in the region. Each
does what anyone tells it on its channel, 78 for the first box and 79 for
the second, to whoever spoke:

```sh
test-rig/asker.py              # prints the two boxes' UUIDs
rslbot ctl say /78 ask 16      # the first box asks the bot for permission to trigger animations
rslbot ctl say /79 give        # the second box gives the bot a copy of its script
test-rig/asker.py 14 give=4 nobox   # Rig Owner itself gives the bot the script, and prints the answer
rslbot ctl say /78 dialog -7700 Red Green Blue   # the first box shows the bot a dialog with three buttons on channel -7700
rslbot ctl say /79 textbox -7701   # the second box shows the bot a text box on channel -7701
rslbot ctl say /78 im locked       # the first box sends the bot the instant message `locked`
```

The number after `ask` is the permission bits: 16 trigger animations, 4
take controls, 32 attach, 2 debit. A box says `granted: <bits>` on channel
0 when the bot has answered, which the bot hears and logs. A dialog's text
is `Pick one` and `of these` on two lines, and its buttons are the words
after the channel; a text box asks `Type a text`. After either, the box
listens on that channel as well and says `heard <channel>: <message> from
<name>` on channel 0 for what is said there, which is how the bot's answer
to a dialog shows; on channel 0 itself it does not listen, since an answer
there is chat everyone hears. `im` sends the speaker the words after it
with `llInstantMessage`, an instant message from an object. `Rig Owner`
cannot be logged in twice, so `asker.py` and `listen.py` take turns. Boxes
from an earlier run have to go first, or every request is made twice: on
the OpenSim console `change region Target`, `delete object name "Asker
box"`, `y`, and the same for `"Asker box 2"`.

The items below were run with the config of item 1 plus `socket = true`,
`log_chat`, `--verbose`, the release build, a `RUSSELBOT_SOCK` of the
run's own, and these tables, `<box 2>` being the second box's UUID:

```toml
[perms.autoaccept]
tp = ["Rig Owner"]
anim = ["Rig Owner"]
inventory = ["Rig Owner"]

[perms.except]
anim = ["<box 2>"]
```

`say /78 X` stands for `rslbot ctl say /78 X`, and the other commands for
`rslbot ctl` with them.

| # | Inject | Expected | Result (2026-11-20, OpenSim 9d00a55552) |
|---|---|---|---|
| 125 | `perms status` | `tp: Rig Owner`, `inventory: Rig Owner`, `anim: Rig Owner except <box 2>`, `attach: none`, `controls: none`, `camera: none` | Pass |
| 126 | `say /78 ask 16` | With `--verbose`: `received ScriptQuestion`, `sending RequestObjectPropertiesFamily`, `received ObjectPropertiesFamily`, `sending ScriptAnswerYes`. `permission request (anim) from Asker box <uuid> of Rig Owner <uuid>: accepted by itself`; the box says `granted: 16`; the bot stays seated, `mode: holding` | Pass, all four messages within the second |
| 127 | `say /79 ask 16` (the excepted box); `perms status`; `accept anim` | `...: waits; \`rslbot ctl accept anim\` accepts it`; a `waiting: anim from Asker box 2 <uuid> of Rig Owner <uuid>` line; `granted Asker box 2 ...: trigger animations`, and the box says `granted: 16` | Pass |
| 128 | `say /78 ask 20` (animations and controls); `accept anim Nobody`; `accept controls "Rig Owner"`; `accept anim` | `permission request (anim, controls) ...: waits, as controls is not auto-accepted for it`; status 1 for `Nobody`; `granted ...: take controls, trigger animations` and `granted: 20` from the box; status 1, `no request of kind \`anim\` waits` | Pass |
| 129 | `say /78 ask 18` (debit and animations) | `... cannot be accepted: it asks for permission to take money from the avatar, which the bot never grants`; nothing is sent, and nothing waits | Pass |
| 130 | `perms autoaccept anim "Rig Owner"`; `perms revoke anim rig.owner`; `perms revoke anim <box 1>`; `perms autoaccept anim <box 1>`; `perms autoaccept money all`; `perms autoaccept anim all "Rig Owner"`; `perms revoke anim`; then `say /78 ask 16` | `warning: Rig Owner was auto-accepted for anim already`, status 0; `anim: rig.owner is not auto-accepted any more`; `warning: <box 1> was not auto-accepted for anim already`; `anim: <box 1> is auto-accepted`; status 1 naming the kinds; status 1, `\`all\` stands alone`; status 1 with the usage; the box, now listed by its UUID, is granted | Pass |
| 131 | `perms autoaccept controls all`; `perms autoaccept anim all`; `say /78 ask 20`; `say /79 ask 16` | `anim: everyone is auto-accepted except <box 2>`; the first box gets `granted: 20` by itself; the second box's request waits | Pass |
| 132 | `perms autoaccept anim <box 2>`; `say /79 ask 4`; `perms revoke controls <box 2>`; `say /79 ask 4`; `perms status` | The exception to `anim` is gone; `granted: 4` by itself; `controls: <box 2> is not auto-accepted any more (an exception to \`all\`)`; the second request waits; `controls: all except <box 2>` | Pass |
| 133 | With `controls` not accepted: `say /78 ask 4`, then `say /78 ask 16` | The first waits; the second is accepted by itself, and no request of that script waits any more | Pass. An earlier build of the same day kept a script's older request waiting when a newer one was accepted (seen after item 132, where `anim` from the second box still waited); fixed before this item was run |
| 134 | `say /78 give` | `inventory offer from the object "Asker box" of Rig Owner <uuid> (script 'Asker script'. ...): accepted by itself`; `inventory` lists `Scripts/Asker script` | Pass: the owner's name was looked up, the top level of the inventory read, and the answer sent, within the second |
| 135 | `test-rig/asker.py 14 give=4 nobox` | `inventory offer from Rig Owner <uuid> (script Asker script): accepted by itself`; the helper prints `answer 5 from Sit Bot`; a second `Scripts/Asker script` | Pass |
| 136 | `perms revoke inventory all`, twice; `say /78 give`; `say /79 give`; `accept inventory "Somebody Else"`; `accept inventory "Rig Owner"`; `accept inventory` | `inventory: nothing is auto-accepted any more`, then the warning; two `waiting: inventory from the object "..." of Rig Owner <uuid>` lines; status 1; the second box's offer accepted, then the first's | Pass, in two runs. With an earlier build of the same day the owner's name was looked up only where a rule had a name in it: both offers waited as `of the avatar <uuid>`, `accept inventory "Rig Owner"` found nothing, and `accept inventory <owner's uuid>` and `accept inventory` accepted them. The name is now always looked up; with that build one offer from the first box waited with its owner's name and was accepted with `accept inventory "Rig Owner"` |
| 137 | `test-rig/listen.py 16 offer=5`; `status`; `home` | `teleport offer from Rig Owner <uuid>: accepted by itself`, `placement: manual`, `teleport arrived`; the avatar is at the helper's position, `seat: none`, `mode: manual`, the seat still on the `persist` line; `home` sits again | Pass |
| 138 | `perms revoke tp all`; `accept tp`; `accepttp "Rig Owner"`; the helper's offer; `accept tp "Nobody Here"`; `accept tp`, twice | `no teleport offer waits`, status 1; `there is no teleport offer from Rig Owner`, status 1; the offer `waits`, the avatar stays seated; status 1 for `Nobody Here` at once; `arrived in Target`, `mode: manual`; the second is refused | Pass |
| 139 | `home`; the helper's offer; `accepttp rig.owner`; `accepttp` | `arrived in Target`; `no teleport offer waits`, status 1 | Pass |
| 140 | With a script's request and an inventory offer waiting: `kick user Sit Bot` on the console | The bot logs in again and sits; `perms status` shows the rules as the commands left them and no `waiting:` line | Pass |
| 141 | With a script's request and an inventory offer waiting: `tp 100 100 25 Home`; `perms status`; `accept inventory`; `home` | The script's request is gone; the inventory offer still waits and is accepted from `Home` | Pass |

Not covered here: an object owned by a group (no rig helper deeds one), a
simulator that does not answer the question about an object's owner, a
grid that does not know or does not give the owner's name, a simulator
without an inventory service, more than 100 requests waiting, and the
`attach` and `camera` kinds, which go the way of `anim` and `controls`.
All of these are unit-tested. OpenSim sends the debit request of item 129
to an avatar that is not the object's owner; whether Second Life does is
not known. Nothing of this has been tried on Second Life.

## RLV restrictions

Run on 2026-11-20 with the debug build, the config of item 1 plus
`socket = true`, `rlv = true`, `persist = "cfg"` and `log_chat`, a
`RUSSELBOT_SOCK` of the run's own, the `Relay box` and the wearable
`Relay` of `test-rig/relay.py`, and the prim `<bench>` of `rezprim.py`.
`say /77 X` makes every relay that hears it say `X` to the bot, so the box
and the worn relay each become the holder of what is said. `console: X` is
typed on the OpenSim console.

| # | Inject | Expected | Result (2026-11-20, OpenSim 9d00a55552) |
|---|---|---|---|
| 142 | Seated: `rlv status`; `say /77 @unsit=n`; `rlv status`; `stand`; `tp 128 128 25 Home` | Four lines ending in `restrictions: none`; then `restrictions: 1` and `Relay box <uuid>: unsit`; both commands refused with status 1, naming `unsit`, the box and `rlv mode override`; the avatar stays seated, `mode: holding` | Pass |
| 143 | `rlv cmd @sendim=n,getstatus=5`; `im "Rig Owner" hi`; `rlv cmd @clear`; `rlv status` | `sendim=n: ok` and `getstatus=5: /sendim`; the `im` refused naming `sendim, held by the operator`; `clear: ok`; the box's `unsit` is still listed | Pass |
| 144 | `rlv mode override`; `stand`; `rlv status` | `rlv: override`; the avatar stands; `rlv: on again; \`stand\` was exempt`; `placement: manual`; `rlv: on` | Pass |
| 145 | `say /77 @clear`; `say /77 @getstatus=5`; `say /77 @sendchat=n,chatshout=n,touchworld=n,fartouch=n`; `say /77 @getstatus=5` | `clear: lifted 1 restriction`; the reply `""` is said on channel 5; then `/sendchat/chatshout/touchworld/fartouch` | Pass. The simulator delivers the empty reply: the box says `heard on 5: ` with nothing after it, then `heard on 5: /sendchat/chatshout/touchworld/fartouch` |
| 146 | With those four held: `say hello there`; `say /me nods slowly. Then she speaks at length`; `touch <bench>`; `say /77 @touchworld:<bench>=add,fartouch=y`; `touch <bench>`; `say /77 @sendchat=y`; `shout over here`; `rlv reset` | Refused naming `sendchat`; `/me nods slowly` is said and the answer is `shortened to "/me nods slowly", because of sendchat, ...`; refused naming `touchworld`; touched; `over here` at normal volume with `said at normal volume instead of shouted, because of chatshout, ...`; `rlv reset: 3 restrictions cleared` | Pass |
| 147 | `home`; `attach "RLV gear/Relay" chest`; `say /77 @detach=n`; `detach "RLV gear/Relay"`; `detach chest` | The box and the worn relay each hold `detach`; the first refused naming `detach, held by Relay <uuid>`, the second with `"Relay" <item> stayed on: refused by RLV: detach, ...`; nothing is detached | Pass |
| 148 | `say /77 @detach:left hand=n,addattach=n`; `rlv mode override`; `detach "RLV gear/Relay"`; `rlv status`; `attach "RLV gear/Relay" chest` | The relay is detached; `rlv: dropped 3 restrictions of Relay <uuid>: the object is gone`; the box's three are still listed; the attach is refused naming `addattach` and the box | Pass |
| 149 | `rlv reset`; `attach "RLV gear/Relay" chest`; `say /77 @tploc=n`; `console: teleport user Sit Bot Home/128/128/25`; `rlv status`; `status`; `say /77 @tploc=y` | `rlv: dropped 1 restriction of Relay box <uuid>: the avatar left its region`; the worn relay keeps `tploc`; one line `rlv: holding back the teleport to "Target": tploc, held by Relay <uuid>`, no teleport, the avatar stays in `Home`; after the lift `no longer holding back ...`, the teleport, `seated` | Pass: the relay had the same UUID in `Home`; back and seated 4 s after the lift |
| 150 | `say /77 @tploc=n,sit=n`; `console: teleport ... Home`; `rlv persist override tp`; in `Target`, `say /77 @sit=y`; `rlv persist override none` | Held back; then `rlv: the teleport to "Target" goes ahead although tploc, held by Relay <uuid>: persist override tp`; in `Target`, `rlv: holding back the sit on <seat>: sit, held by Relay <uuid>`; after the lift the avatar sits at once | Pass |
| 151 | With `tploc` held by the worn relay: `console: teleport ... Home`; `rlv mode override`; `home`; when seated, `console: teleport ... Home` again; `say /77 @tploc=y` | Held back; `rlv: on again; \`home\` was exempt`, the teleport and the sit; the second time the teleport is held back again until the lift | Pass |
| 152 | Seated: `say /77 @unsit=n`; `persist cur stand`; `status`; `rlv persist override sit` | The persist is answered with status 0 and `... stand`; `rlv: holding back the stand: unsit, held by Relay <uuid>`, the avatar stays seated, `mode: holding`; then `rlv: standing up although unsit, ...: persist override sit` and `seat: none` | Pass |
| 153 | Config: a `[persist]` table with `position = "cfg"`, `sit = "cfg"` and `override = "tp"`. `rlv status`; `say /77 @tploc=n`; `console: teleport ... Home` | `rlv: persist override: tp` at startup and `persist override: tp` in the status; `goes ahead although tploc ...` at once, back in `Target` | Pass |
| 154 | Item 153 with `rlv cmd @sittp=n` given first; then `console: kick user Sit Bot bye`; `rlv status`; `rlv cmd @clear` | In `Target`: `rlv: holding back the sit on <seat>: sittp, held by the operator (the bot does not know how far the object is)`; after the kick `rlv: dropped 1 restriction of 1 object: the session ended`, a login 10 s later that nothing holds back, `operator: sittp` still listed and the sit still held back; after the clear the avatar sits | Pass, as built at the time. Without `scan_distance` the simulator did not describe the seat to the bot after an arrival, so `sittp` held the sit back for as long as it was in force (item 157). The bot now looks for the seat; see item 158 |
| 155 | The box alone: `say /77 @unsit=n`; `stand`; `say /77 @unsit=force` | The operator's `stand` is refused; the box's own force command is carried out: `rlv: Relay box <uuid>: unsit=force: as \`stand\``, the avatar stands, `placement: manual` | Pass |
| 156 | `say /77 @sendchat=n`; `say hello`; `rlv mode off`; `say hello`; `say /77 @sendchat=y`; `rlv cmd @clear`; `rlv status`; `rlv mode on`; `say hello` | Refused; said; the lift is not read while off; `rlv cmd` refused naming `rlv mode on`; the status lists `Relay box <uuid>: sendchat` under `rlv: off`; once on, refused again | Pass |
| 157 | Config of item 1 plus `scan_distance = 64`: `rlv cmd @sittp:20=n`; a login (see the result); then `rlv cmd @clear,sittp=n`; `stand`; `sit <seat>` | After the arrival `holding back the sit ... (the bot does not know how far the object is)`, and as soon as the scan has described the seat `no longer holding back ...` and `seated`; with the plain `sittp` the `sit` is refused with `(the object is 2.0 m away)` | Pass: held back and released within the same second. The teleport to `Home` that was to bring this about ended in `session lost: event queue reports no such session` 4 s after the bot started its teleport back, so the arrival was that of the next login. That loss was seen this once and not looked into; items 149 to 153 made the same teleport five times without `scan_distance` and without a loss |
| 158 | Config of item 1 with `socket`, `rlv` and `persist = "cfg"`, no `scan_distance`. Seated: `rlv cmd @sittp:20=n`; `console: teleport user Sit Bot Home/128/128/25` | On the return to `Target`: `scanning for objects within 32 m`, `rlv: holding back the sit on <seat>: sittp:20, held by the operator (the bot does not know how far the object is)`, then `no longer holding back ...` and `seated` | Pass: all four lines in the second of the arrival |
| 159 | `rlv cmd @clear,sittp=n`; `stand`; `tp 126 128 25`; `sit <seat>` | Refused with status 1: `sittp, held by the operator (the object is 4.0 m away)` | Pass. Right after the `stand` the avatar is within 1.5 m of the seat and the benches, and `sit` on them is carried out |
| 160 | `tp 128 128 25 Home`; `rlv cmd @clear,sittp:5=n`; `sit <Home prim>`; eleven seconds later `stand` and `sit <a UUID that is no object>` | The first `sit` starts the scan (`control: sit: looking for <prim> first: sittp:5, ...`), and once the prim is described the avatar sits and the command exits with status 0; the second is refused at once, saying that the bot does not know how far the object is | Pass: answered 0.08 s after it was given; the second within 0.01 s |
| 161 | `rlv cmd @clear,sittp:20=n`; `tp 128 128 25 Target`; `say /77 @sit:<bench>=force` (the `Relay box`) | `rlv: Relay box <uuid>: sit:<bench>=force: as \`sit <bench>\``, `scanning ...`, `rlv: sit: looking for <bench> first: ...`, then `rlv: sitting on <bench>` and `seated` | Pass, in the same second |
| 162 | In `Home`, wearing `Relay`: `persist cur stand`; `say /77 @sit:<Home prim>=force` | `mode: holding` until the prim is described; then the sit, `placement: manual` | Pass |
| 163 | `rlv persist follow`; in a fresh visit to `Home`, `persist cur stand`; `say /77 @sit:<Home prim>=force` | `rlv: Relay <uuid>: sit:<prim>=force: looking for <prim> first: ...`; nothing persisted until the prim is described; then `persist cur <prim>`, the sit, `following: persist cur cur`, `mode: holding` | Pass |
| 164 | `rlv persist drop`; `rlv cmd @clear,touchattach=n,sittp=n`; `tp 128 128 25 Target`; `touch <bench>`; `sit <a UUID that is no object>`; then `rlv reset`, a fresh visit to `Home` and `sit <Home prim>` | `control: touch: looking for <bench> first: touchattach, ...`, the scan, `control: touched <bench>`; the `sit` refused with status 1 when the scan has had its 10 seconds, saying that the bot does not know how far the object is; without restrictions the `sit` goes out at once and no scan starts | Pass: the touch answered in 0.08 s; the `sit` refused 9.9 s after it was given, the scan having started with the touch; no `scanning` line in `Home` |

Not covered on this rig: a region restart that leaves the avatar in a hub
(OpenSim's restart ends the session), teleport offers and requests under
`tplure`, `accepttp`, `tprequest` and `accepttprequest`, script permission
requests under `acceptpermission` and `denypermission`, clothing (no
outfit service), a restriction set from a child prim of an attachment, the
heads-up display and other avatars' attachments, and instant messages
under `startim`. All of these are unit-tested. Nothing of this has been
tried on Second Life.

## XMPP gateway

Run on 2026-11-20 with the debug build, Prosody 13.0.7 as described in
[XMPP server (Prosody)](#xmpp-server-prosody), the config of item 1 without
`sit` plus `socket = true`, `log_chat`, `log_im`, a `RUSSELBOT_SOCK` of the
run's own and the `[xmpp]` table given there. The owner's side is
`test-rig/xmpp.py owner ...`, the stranger's `test-rig/xmpp.py stranger
...`; `listen.py` answers the bot's IMs with `pong: <text>`, `talk.py`
speaks as `Rig Owner` (address `rig.owner@bot.rig.test`).

| # | Inject | Expected | Result (2026-11-20, OpenSim 9d00a55552, Prosody 13.0.7) |
|---|---|---|---|
| 165 | Prosody stopped; start the bot; start Prosody after about 40 s | the avatar logs in at once; `cannot connect` lines with `next attempt in` 5, 10, 20, 40 s; `component bot.rig.test connected` at the next attempt after Prosody is up | Pass: attempts at 03:30:46, :51, 03:31:01, :21; Prosody up at 03:31:28; connected at 03:32:01, the avatar in `Target` from 03:30:46 on |
| 166 | Owner: `sub:bot.rig.test sub:local@bot.rig.test` | `subscribed` for both, then the domain available with status `Target` and `local@` available | Pass |
| 167 | Owner: `msg:bot.rig.test:status` | one message from the domain with the text `rslbot ctl status` prints | Pass: `connected: yes`, `region: Target`, ... `mode: manual` |
| 168 | `listen.py 40`; owner: `msg:rig.owner@bot.rig.test:hello from xmpp` | Rig Owner gets the IM; `im_out` in the log; the `pong` comes back from `rig.owner@bot.rig.test` with the nickname `Rig Owner` | Pass |
| 169 | Owner to `local@bot.rig.test`: `hello everyone`, `/shout come here`, `/5 open` | said, shouted, and said on channel 5; the owner gets the bot's own lines from `local@` | Pass: `listen.py` heard say and shout; the two relays answered `heard on 5: open`, and all four lines came back from `local@` as `Sit Bot: hello everyone`, `Sit Bot shouts: come here`, `Relay: heard on 5: open`, `Relay box: heard on 5: open` |
| 170 | Owner to `obj-<uuid>@bot.rig.test`: `hi` | an error `feature-not-implemented` with a text; nothing to the grid | Pass |
| 171 | `talk.py` while the owner is online | `Rig Owner: hello from the rig`, `Rig Owner whispers: psst`, `Rig Owner shouts: HEY`, the line with a tab and a line break as it was, `are you there?` from `rig.owner@` with nickname, `Object: Script running` | Pass |
| 172 | Stranger: `msg:jane.doe@bot.rig.test:hello`, `msg:bot.rig.test:quit`, `sub:bot.rig.test` | two `forbidden` errors, `unsubscribed`; log lines naming `stranger@rig.test/rig`; the bot keeps running | Pass |
| 173 | Owner: `tp 128 128 25 Home`, then `tp 128 128 25 Target` | an answer to each when the teleport ends; the domain's status follows the region | Pass: `arrived in Home`, `arrived in Target`; during each teleport the domain shows away `not in a region` and `local@` offline for a moment, as the presence table has it for a bot between regions |
| 174 | Stop Prosody; `talk.py`; start Prosody, the owner online | the six messages after reconnecting, in order, each with a delay stamp of the time it was heard | Pass: all six with stamps 03:34:01 to 03:34:05. Prosody was down 35 s, so the delay had grown to 40 s and the component came back 40 s after Prosody |
| 175 | Prosody stopped and started again 7 s later | connected again within 10 s of Prosody accepting connections; the avatar stays online | Pass: Prosody up at 03:38:41, connected at 03:38:48 |
| 176 | Owner: `msg:bot.rig.test:quit` | `ok`, then unavailable presence from both addresses; the bot logs out and exits 0 | Pass (before a fix the same day, the unavailable presence went out twice) |
| 177 | Config with a wrong `secret` | `the server refused: not-authorized (...)` naming `bot.rig.test`, retried after 5 and 10 s; the secret nowhere in the log; `rslbot ctl status` answered | Pass |
| 178 | Owner: `im "Rig Owner" see you later` and `help` to the domain | `sent to Rig Owner <uuid>` once the name is found; the command list | Pass |

### Service channels

Items 166 to 178 above were run with the addresses of that time: the bare
domain for commands, `local@` for local chat and `obj-<uuid>@` for an
object. Since `add-xmpp-service-channels` these are `$control@`, `$local@`
and, in the objects mode `separate`, `obj$<uuid>@`; the items below are the
runs with the new addresses.

Before anything was built on the `$`, the build of the day before was asked
whether Prosody carries such addresses at all:

| # | Inject | Expected | Result (2026-12-01, OpenSim feccd9cc53, Prosody 13.0.7) |
|---|---|---|---|
| 387 | The build before the change; owner: `'msg:$control@bot.rig.test:x'`, `'msg:group$a\20b@bot.rig.test:x'`, `'msg:obj$<a uuid>@bot.rig.test:x'` | each stanza reaches the component with its local part as it was sent, and the bot's error comes back from that same address | Pass: the bot (which then took each for an avatar's name) logged `im refused: the grid knows no avatar named "$control"`, `"group$a b"` and `"obj$1111...5555"`, and the three `item-not-found` errors came back from `$control@bot.rig.test`, `group$a\20b@bot.rig.test` and `obj$1111...5555@bot.rig.test` |

The runs below were made with the debug build, the config of item 1
without `sit` plus `socket = true`, `[logs]` with `im` and `chat`, the
`[xmpp]` table of [XMPP server (Prosody)](#xmpp-server-prosody) and a
`RUSSELBOT_SOCK` of the run's own. The owner's side is
`test-rig/xmpp.py owner`, kept logged in while the commands were given;
`<box>` is the first asker box's UUID.

| # | Inject | Expected | Result (2026-12-01, OpenSim feccd9cc53, Prosody 13.0.7) |
|---|---|---|---|
| 388 | Owner: `'sub:$control@bot.rig.test' 'sub:$local@bot.rig.test'` | `subscribed` for both; `$control@` available with status `Target`, `$local@` available | Pass |
| 389 | Owner: `msg:bot.rig.test:status`, `msg:local@bot.rig.test:hello`, `'msg:$friends@bot.rig.test:hello'` | an error for each, naming `$control@bot.rig.test` for the domain and `$local@bot.rig.test` for `local@`; no command carried out, nothing said, no IM sent | Pass: `service-unavailable` `the domain itself takes no messages; commands go to $control@bot.rig.test`; `item-not-found` `this address is nobody's; write to $local@bot.rig.test`; `item-not-found` ``$friends@bot.rig.test is no address of this bot; `xmpp status` lists them`` |
| 390 | Owner: `'msg:$control@bot.rig.test:xmpp status'` | one message from `$control@` with `connected: yes`, the three addresses, `objects: on local`, `groups: off` | Pass |
| 391 | `ctl xmpp disable local`, then `ctl xmpp enable local`, the owner online | `local is off`, `local is on`; unavailable and then available presence from `$local@` | Pass |
| 392 | Owner to `$control@`: `xmpp disable control`, then `status`; `ctl xmpp enable control`; owner: `xmpp status` | the answer `control is off` and `$control@` offline; an error naming `xmpp enable control`; online again with status `Target`; the status | Pass. The unavailable presence reaches the owner before the answer does |
| 393 | `ctl say /78 im locked one` (the objects mode `local`, as the bot starts) | `Asker box [im]: locked one` from `$local@` | Pass |
| 394 | `ctl xmpp disable local`; `ctl say /78 im locked two`; `ctl xmpp enable local` | nothing for the owner; the IM in `im.tsv` | Pass |
| 395 | `ctl xmpp objects channel`; `ctl say /78 im locked three` | `$objects@` comes online; `Asker box: locked three` from it | Pass |
| 396 | `ctl xmpp objects separate`; `ctl say /78 im locked four` | `$objects@` goes offline; `locked four` from `obj$<box>@bot.rig.test` with the nickname `Asker box` | Pass |
| 397 | `ctl xmpp disable objects`; `ctl say /78 im locked five` | nothing for the owner; `im.tsv` has all five as kind `object` | Pass |
| 398 | Owner: `'msg:$objects@bot.rig.test:hi'`, `'msg:obj$<box>@bot.rig.test:hi'` | `feature-not-implemented` with `objects cannot receive instant messages` for both | Pass |
| 399 | The config with `startup` holding the one line `xmpp enable dialogs groups`; start the bot; `ctl xmpp status` | the script's line and its answer in the log before the component connects; `dialogs: on`, `groups: on` | Pass: `startup: line 1 answered: dialogs is on, groups is on`, then `component bot.rig.test connected` |

Dialogs, with the bot of item 388 (`dialogs` off as it starts):

| # | Inject | Expected | Result (2026-12-01) |
|---|---|---|---|
| 400 | `ctl say /79 dialog -7702 A B`; two seconds later `ctl xmpp enable dialogs` | nothing while the channel is off; then the message of dialog 1 from `$dialogs@` | Pass: `#1 Asker box 2, owned by Rig Owner`, `Pick one`, `of these`, `1. A`, `2. B` |
| 401 | `ctl say /78 dialog -7700 Red Green Blue`; owner to `$dialogs@`: `2` | the message of dialog 2 with `1. Red`, `2. Green`, `3. Blue`; `#2 Asker box: answered with "Green"`; the box says `heard -7700: Green from Sit Bot` | Pass |
| 402 | The same dialog again; owner: `0` | `#3 Asker box: ignored`; the box hears nothing | Pass |
| 403 | The same dialog again; owner: `.Blue` | `#4 Asker box: answered with "Blue"`; `heard -7700: Blue` | Pass |
| 404 | Owner: `1:1` (dialog 1 of the second box still waits) | `#1 Asker box 2: answered with "A"`; `heard -7702: A` | Pass |
| 405 | `ctl say /79 textbox -7701`; owner: `1`, then `.open sesame` | the message of dialog 5 ending `(text box: answer with a dot and the text)`; an `error: ` message for `1`; `#5 Asker box 2: answered with "open sesame"`; `heard -7701: open sesame` | Pass: ``error: dialog 5 is a text box and has no buttons: `dialog answer 5 TEXT` ``, the `dialog` command's wording, which was changed after this run (item 415) |
| 406 | `ctl say /78 dialog -7700 Red Green Blue`; owner: `9`, then `Green` | an `error: ` message for each, to the sender only; dialog 6 still waits | Pass: `error: "8" is not the place of a button: dialog 6 has 3 buttons, counted from 0`, the `dialog` command's wording, which counts from 0 and was changed after this run (item 414), and `error: "Green" is no answer to a dialog: ...` with the forms |
| 407 | `ctl dialog answer 6 Red` | the answer on the control socket; `#6 Asker box: answered with "Red"` on `$dialogs@`; `heard -7700: Red` | Pass |

The refusals of items 405 and 406 spoke as the `dialog` command does. They
were reworded for who answers on the channel, and run again with a bot
started anew (so the numbers begin at 1) and `dialogs` on:

| # | Inject | Expected | Result (2026-12-01) |
|---|---|---|---|
| 414 | `ctl say /78 dialog -7700 Red Green Blue`; owner to `$dialogs@`: `9`, `.`, `.green`, then `3` | an `error: ` message for each of the first three, with the buttons counted from 1 and no form of the `dialog` command; the dialog still waits and `3` answers it | Pass: `error: dialog 1 has 3 buttons: there is no button 9`; `error: a dot alone is the empty text, which only a text box takes: dialog 1 has 3 buttons; answer with a button's number, or a dot and its label`; `error: dialog 1 has no button "green"; its buttons are "Red", "Green", "Blue"`; then `#1 Asker box: answered with "Blue"` and `heard -7700: Blue from Sit Bot` |
| 415 | `ctl say /79 textbox -7701`; owner: `1`, then `.open sesame` | an `error: ` message that says how a text box is answered; then the answer | Pass: `error: dialog 2 is a text box and has no buttons: answer with a dot and the text`; `#2 Asker box 2: answered with "open sesame"` |

After these runs `dialogs` was made a channel that is on as the bot
starts (items 399 and 400 were run while it started off), and `$dialogs`,
`$objects` and the groups' addresses were made to show as online for as
long as their channel is on, not only while the avatar is in a region:

| # | Inject | Expected | Result (2026-12-01) |
|---|---|---|---|
| 416 | The bot started with `xmpp enable groups` as its startup script, in the group `Night Owls`; `ctl xmpp status`; owner: probes of `$dialogs@`, `$objects@` and `group$night\20owls@`; `ctl xmpp objects channel`; `ctl tp 128 128 25 Home` and back | `dialogs: on` without a command; `$dialogs@` and the group available, `$objects@` unavailable and then available with the mode `channel`; during the teleports only `$control@` (away, then the region) and `$local@` (offline, then online) change | Pass |

Groups. On this machine the rig had been built before the groups store
existed: `setup.sh` was run again and the `[Groups]` and
`[GridUserService]` lines of [Groups](#groups) added to `OpenSim.ini`. The
bot ran with the startup script of item 399.

| # | Inject | Expected | Result (2026-12-01) |
|---|---|---|---|
| 408 | `group.py create Builders open`; `ctl group join <uuid>`, the owner online | `group$builders@bot.rig.test` comes online; `xmpp status` ends with that address, a tab and `Builders` | Pass |
| 409 | `group.py say Builders hello all` | `Rig Owner: hello all` from `group$builders@` with the nickname `Builders` | Pass |
| 410 | `group.py notice Builders Meeting "Tonight at eight" item` | `[notice] Rig Owner: Meeting`, `Tonight at eight`, `[attachment: Agenda]` from the same address | Pass |
| 411 | Owner to `group$builders@bot.rig.test`: `see you at eight` | said in the group; `Sit Bot: see you at eight` comes back from the group's address | Pass |
| 412 | `group.py create builders open`, for a second group of the name | both groups get `group$<uuid>@` | Not possible here: OpenSim answers `A group with the same name already exists`. Unit tests only |
| 413 | `ctl group leave Builders`, the owner online; owner to `group$builders@` and to `group$<uuid>@`: a line each | the address goes offline; `item-not-found` for both, with the command's reason | Pass: `the avatar is in no group named "builders"` and `the avatar is not in the group <uuid>`. In the first run the condition was `service-unavailable`; it was changed and the item run again |

Not covered on this rig: a real client with the `$` addresses (the items
under "Desktop clients" below were run before them), an object's IM
without a UUID, a stored notice, a group name with characters an address
cannot carry (unit tests for all three), and anything of this on Second
Life.

### Desktop clients

Tried on 2026-11-20 with Gajim 2.6.0 and Dino 0.5.1, both logged in as
`owner@rig.test` over STARTTLS at once, while the rig bot ran in `Target`
and `listen.py` answered IMs as Rig Owner. The owner, by hand: presence of
`bot.rig.test` and `local@`, `status`, `hi` to `rig.owner@bot.rig.test`,
`hi` to `no.body@bot.rig.test`, `test` to `local@`, `tp 128 128 25 Home`.
Then Prosody was stopped at 03:57:27, the bot sent Rig Owner two IMs
whose pongs were recorded at 03:57:27 and 03:57:30, and Prosody was started
again at 03:58:25; both clients were logged in again before the component
reconnected at 03:58:41.

| Client | What it showed |
|---|---|
| Gajim 2.6.0 | Everything as the specification describes, by the owner's account of it: presence, the answers, the nickname, the failed message, the delayed pongs |
| Dino 0.5.1 | Received the messages. Could not send: Dino starts every new conversation with OMEMO on (its default encryption) and refuses to send to an address that publishes no OMEMO devices, which no address of the gateway does. Switching the conversation to "Unencrypted" with the lock icon in the message box is Dino's way round it. After that, by the owner's account and the bot's log: an IM to Rig Owner (in Cyrillic) went out and its pong came back with the nickname `Rig Owner`, a line in local chat was said, and `hi` to `no.body@bot.rig.test` showed as failed with the reason (`im refused: the grid knows no avatar named "no.body"` at 04:03:37) |
| Conversations | Not tried (Android) |

Tried again on 2026-12-01 with the addresses that carry a `$`
(`add-xmpp-service-channels`), the rig bot in `Target` with `dialogs` and
`groups` switched on and in the group `Night Owls`. The owner, by hand:
conversations with `$control@`, `$local@`, `$dialogs@`, `$objects@` and
`group$night\20owls@bot.rig.test`; `xmpp disable local` and `xmpp enable
local`, `say /78 im locked`, a text box answered with `.some text`, and
`group.py say "Night Owls" hello all`.

| Client | What it showed |
|---|---|
| Gajim 2.7.0 | Takes every address with a `$` as it is: `$control`, `$local`, `$dialogs` and `$objects` are listed under those names, and the answers (`local is on`), the object's IM (`Asker box [im]: locked`) and the report of the dialog (`#4 Asker box 2: answered with "some text"`) arrived in their conversations. The group's line arrived as `Rig Owner: hello all`, the conversation titled with the nickname and the address, `Night Owls (group$night\20owls@bot.rig.test)`: Gajim shows the escape `\20` as it is and does not turn it back into a space. `$control@` and `$local@`, which were on the contact list, showed as online; the others were not on the list (no subscription request reached the bot) and showed as offline, so their presence was not seen |

Later that day, on the build that has `dialogs` on from the start and shows
`$dialogs@`, `$objects@` in the mode `channel` and the groups' addresses as
online, the bot started with `xmpp enable groups`. The owner added the
contacts by hand (the bot asks nobody for a subscription) and tried, by
hand: `xmpp objects channel` and `xmpp objects separate` with `say /78 im
test2` and `say /78 im test3` after them, a text box answered with `.some
text`, a line typed into the group's conversation, and `group.py say "Night
Owls" hello phone`. The phone was a Galaxy A16 with Android 16, reaching
Prosody over USB (`adb reverse`, see "XMPP server (Prosody)" above).

| Client | What it showed |
|---|---|
| Dino 0.5.1 | Takes every address with a `$` as it is and lists the conversations by their addresses: `$control@`, `$local@`, `$dialogs@`, `$objects@`, `obj$4760805b-…@` and `group$night\20owls@bot.rig.test`, the escape `\20` shown as it is. It titles a conversation with the address, not with the nickname the messages carry. Arrived, each in its conversation: `the objects mode is separate`, `Asker box: test2` from `$objects@`, `test3` from the object's own address, `#2 Asker box 2: answered with "some text"`, and the owner's `test from dino` in the group came back as `Sit Bot: test from dino`. The group's conversation was unencrypted (an open padlock in the message box); whether it had to be switched, as on 2026-11-20, was not noted. Everything else was fine, by the owner's account |
| Conversations 2.21.2 | Takes the group's address as it is and titles the conversation with it, `group$night\20o…`, the escape shown as it is. `Rig Owner: hello phone` arrived, and the owner's `Test hello`, sent twice, came back each time as `Sit Bot: Test hello`. The conversation was unencrypted (the message box read "Unencrypted message"); whether it started so was not noted. Everything else was fine, by the owner's account |

No client of the three turns `\20` back into a space. The owner accepts
that: the escape stays (XEP-0106), and a client that knows it would show the
space.

Not covered on this rig: a hypergrid visitor's address, an IM from a
script, offline IMs (which the rig cannot produce), an avatar with a display name of its
own, a server that stops reading (unit tests only), and more than 500
messages waiting (unit tests only).


Not covered: Windows, where the socket is TCP. On Second Life, looking a
name up through `AvatarPickerRequest` found nobody (2026-11-18, an avatar
that had just messaged the bot); the capability is what viewers use there,
and with the bot using it too, `ctl im` by name reached that avatar
(checked by hand, 2026-11-19).

Seen in a viewer as well: the avatar seated on the prim in `Target`. Not covered on this rig:
a region that stays offline while the
rest of the grid is up, and anything specific to Second Life.

## Autoreplies

Run on 2026-11-20 with the debug build, the config of item 1 plus
`persist = "cfg"`, `socket = true`, `rlv = true`, `log_im = "im.tsv"` and

```toml
[autoreply]
message = "Hello, I'm bot. I won't respond to you in next 2 minutes"
pause = "2m"
```

and a `RUSSELBOT_SOCK` of the run's own. `test-rig/listen.py` with
`im=T1,T2,...` sends the bot `hello <T>` that many seconds after it starts
listening, prints the automatic answers it gets as `autoresponse` lines
(dialog 20), and never answers those. `ctl` is `rslbot ctl` on that socket.

| # | Inject | Expected | Result (2026-11-20, OpenSim 9d00a55552) |
|---|---|---|---|
| 179 | `listen.py 135 im=3,8,128` | `hello 3` answered with the text as an `autoresponse` in the conversation of a plain IM; `hello 8` not answered; `hello 128`, after the pause, answered; `im.tsv` has each `im` row and after the first and third an `im_auto` row | Pass. OpenSim passes dialog 20 on; the answer's conversation id is the two avatar ids combined (`...001a`), as for a plain IM |
| 180 | `ctl autoreply refresh`; an IM | `forgot the pauses of 0 avatars` (the pause of 179 had run out); the IM answered | Pass |
| 181 | `ctl im "Rig Owner" one moment`, then the helper's `pong` and an IM | Neither is answered | Pass. Checked again on its own (`refresh`, then `ctl im "Rig Owner" brb`, then an IM): no answer to the `pong` or the IM |
| 182 | `ctl autoreply off`; an IM | `autoreply: off`; not answered | Pass |
| 183 | `ctl autoreply on`; `ctl autoreply refresh`; `ctl rlv cmd @recvim=n`; an IM | The helper gets "The Resident you messaged is currently prevented from reading your instant messages at the moment, please try again later." as an `autoresponse`; `im.tsv` has `(blocked by RLV: recvim)` in place of the text, then the `im_auto` row | Pass |
| 184 | `ctl rlv cmd @recvim=y,sendim=n`; an IM | Recorded with its text, not answered; `autoreply: not sent to Rig Owner <uuid>: sendim is in force, held by the operator` | Pass. The `autoreply: not sent` line comes before the `im` line on standard error: the message waits the moment its names take, the log line does not |
| 185 | `ctl rlv cmd @sendim=y`; an IM; `ctl autoreply status` | Answered (the held-back answer started no pause); the status lists `on`, the text, `pause: 2m` and the avatars in their pause | Pass |

Not covered on this rig: a viewer showing the answer (no viewer was at
hand), stored offline IMs (the rig cannot produce them), IMs from
scripts, and two bots with autoreply on (both unit-tested: a bot drops
dialog 20 unread). Nothing of this has been tried on Second Life.

## Area scan

Run on 2026-11-21 with the debug build and `--verbose`: `rslbot ctl scan`
and the `seat name` line of `status`. The config is that of item 1 plus
`persist = "cfg"` and `socket = true`, without `scan_distance` unless a row
says so, and a `RUSSELBOT_SOCK` of the run's own. `ctl` is `rslbot ctl` on
that socket. The seat was rezzed with `rezprim.py Target name=Seat`.

`rezprim.py` rezzes what the rows name, beside the seat (give each run its
own `east=` so the prims do not stack):

```sh
test-rig/rezprim.py Target name="Park Bench" desc="Sit here" east=3            # <bench>
test-rig/rezprim.py Target name=Button desc=Teleporter touch east=5            # <button>
test-rig/rezprim.py Target name=Sofa child=Cushion childtouch east=8           # <sofa>, child <cushion>
test-rig/rezprim.py Target name="Far lamp" east=90                             # <lamp>
```

| # | Inject | Expected | Result (2026-11-21, OpenSim feccd9cc53) |
|---|---|---|---|
| 186 | `ctl scan`, the first command of the bot's stay | `scanning for objects within 32 m` in the log; answered no sooner than 3 s; one line each for the seat, `<bench>`, `<button>` and `<sofa>`, nearest first, each with seven tab-separated fields, owner `Rig Owner` and its UUID; no line for `<lamp>`, `<cushion>` or an avatar; with `--verbose`, `ObjectSelect` and `ObjectDeselect` once each and one `AgentThrottle` after the scan started | | Pass: answered after 3.0 s with the four lines. The seat was not selected: its name was known from the sit |
| 187 | `ctl scan` again | The same lines within a second; no `ObjectSelect` | | Pass: 0.01 s |
| 188 | `ctl scan 5`; `ctl scan 200` | Only what is within 5 m; then `scan distance raised to 200 m` in the log and `<lamp>` listed with a distance near 90 | | Pass: three lines; then 3.0 s and `<lamp>` at 84.7. Raising the distance made OpenSimulator offer the neighbouring region (`EnableSimulator`), which the bot ignores |
| 189 | `ctl touch <lamp>` after item 188; `ctl scan` | The touch is answered at once; the scan without a distance lists `<lamp>` | | Pass, both |
| 190 | `ctl scan -n bench`; `ctl scan --name "park b"`; `ctl scan -d tele` | `<bench>` alone, twice; `<button>` alone | | Pass, all three |
| 191 | `ctl scan -o "rig owner"`; `ctl scan -o <Rig Owner's UUID>`; `ctl scan -o "Nobody Here"` | Everything, twice; then nothing, status 0 | | Pass, all three |
| 192 | `ctl scan -t`; `ctl scan -s` | `<button>` with `scripted,touch`. Record whether `<sofa>` is listed too, that is, whether OpenSimulator marks the root prim for a script in the child | | Pass. OpenSimulator marks only the prim that holds the script: `<sofa>` is listed by neither, and `-c` (item 193) lists `<cushion>` with `scripted,touch,child` |
| 193 | `ctl scan -c -n cushion`; `ctl scan -n cushion`; `ctl scan -c -t` | `<cushion>` with the sofa's distance and `child` in its flags; nothing; `<button>` and `<cushion>` | | Pass, all three |
| 194 | `ctl attach "Bot gear/Radio"` (see `stock.py`), then `ctl scan -a` and `ctl scan` | The radio with distance `0.0` and `attachment`; not listed without `-a` | | Pass; with `-a -c` likewise |
| 195 | `ctl scan -x`; `ctl scan -n`; `ctl scan 0`; `ctl scan 10 20` | Status 1 each, naming the argument; with `--verbose` nothing is sent | | Pass, all four |
| 196 | `ctl scan 96 &` and at once `ctl tp 128 128 25 Home` | The scan exits with status 1 saying the avatar left the region; `ctl scan` in `Home` reaches 32 m again | | Pass, with the first `scan` of a stay given 18 s after arriving. Sooner than that the scan was answered first: a teleport by region name took about 10 s, as OpenSimulator sends the map's answer behind the terrain, which it sends at 1000 bytes a second. That is so without a scan too |
| 197 | Stop the bot's session with `kick user Sit Bot bye`, and `ctl scan` before the next login | Status 1, `the avatar is not connected to a region` | | Pass |
| 198 | `ctl rlv mode on`, `ctl rlv mode override`, `ctl scan`, `ctl rlv status` | The scan is answered; `rlv: override` still | | Pass |
| 199 | `ctl status` while seated on the configured seat, named `Seat` in a viewer or rezzed with `name=Seat` | `seat: target`, then `seat name: Seat`; with `--verbose`, one `RequestObjectPropertiesFamily` after the sit and no `ObjectSelect` | | Pass. A `status` in the moment after the sit has no `seat name` line yet |
| 200 | `ctl sit <cushion>`, `ctl status`; `ctl stand`, `ctl status` | `seat: object` with the prim OpenSimulator names and `seat name: Sofa`; then `seat: none` and no `seat name` line | | Pass. OpenSimulator names the root prim for a sit on the child: `seat: object <sofa>`. No request for the name: the scan had it |
| 201 | Rename `<bench>` in a viewer, `ctl scan -n bench`; then `ctl tp 128 128 25 Home`, `ctl home`, `ctl scan` | The old name still; the new one after the round trip | | Pass, renamed with `ObjectName` from a script instead of a viewer |
| 202 | `scan_distance = 64`, wait a minute, `ctl scan` | Answered within a second or two (only the properties are asked for); with `--verbose`, no `ObjectSelect` before the command | | Pass: asked 11 s after the login, answered in the second the properties were asked for |

Found on this run, and the same with the bot as it was before `scan`: with
`scan_distance = 64`, a teleport back into the region next door lost the
session. That is fixed since; see "Teleports next door" below.

Not covered on this rig: Second Life, where the distance decides what the
simulator describes at all; a region with more objects than fit one
`ObjectSelect`; the 30 second limit; an owner the name service does not
know and objects owned by a group (unit tests only; the rig has groups
now, see [Groups](#groups), but no helper deeds an object to one).

### Parts of one thing: `scan --of`

Run on 2026-12-01 with the debug build against OpenSim feccd9cc53. The
config is that of item 1 with `socket = true` and a `[web]` table, without
`scan_distance`. Rezzed beside the bot:
`rezprim.py Target name=Vendor child=Buy childtouch east=4` (`<vendor>`,
child `<buy>`), and the inventory stocked anew with `stock.py`, whose
`Radio` has the child prims `Volume up` and `Case` now.

| # | Inject | Expected | Result (2026-12-01, OpenSim feccd9cc53) |
|---|---|---|---|
| 417 | `ctl scan`, then `ctl scan --of <vendor>` | The vendor as one line; then one line, for `<buy>`: its own UUID and name, the vendor's distance, `child` in its flags, and no line for the vendor | Pass: `<buy> 1.8 scripted,touch,child ... Rig Owner Buy`; the log has `scan --of <vendor>: 1 listed within 32 m` |
| 418 | `ctl scan -t --of <vendor>`; `ctl scan --position --of <vendor>` | The line of `<buy>` both times, the second with eight fields and the vendor's position as the third | Pass: `128,128,26` |
| 419 | `ctl scan --of <buy>` | Nothing, status 0 | Pass |
| 420 | `ctl scan --of chair`; `ctl scan 20 --of`; `ctl scan avatars --of <vendor>` | Status 1 each: `--of` takes the UUID of an object or an avatar; `scan avatars` has no option `--of`. A `scan refused` line in the log each | Pass, all three |
| 421 | `ctl attach "Bot gear/Radio" "left hand"`; `ctl scan --of <item>` with the UUID `inventory -a` prints for `Radio`; `ctl scan --of <the bot's own UUID>`; `ctl scan --of <item of Watch>`, which is not attached | `Volume up` and `Case`, each `0.0` and `attachment,child` at the end of its flags, `Volume up` with `scripted,touch` in front; then the radio's root prim with `attachment`; then nothing, status 0 | Pass, all three |
| 422 | `ctl touch <Volume up>`, the prim's own UUID from item 421 | Status 0; the script of the child prim hears the touch | Pass: `chat [say] Volume up <uuid>, owner Sit Bot (Sit Bot): Volume up.` The line carries the child prim's name and UUID, not the radio's |

Not covered on this rig: `--of` for another avatar's UUID and its refusal
under `shownames` (unit tests; the page's check is in
[Web interface](#web-interface)).

## Teleports next door

Run on 2026-11-21 with the debug build and `--verbose`, the config of item
1 plus `persist = "cfg"` and `socket = true`, and a `RUSSELBOT_SOCK` of the
run's own; `ctl` is `rslbot ctl` on that socket. `Home` and `Target` are
neighbours, and the avatar is moved between their middles.

With a draw distance of 64 m or more there, this OpenSimulator counts the
neighbouring region as in view (it adds 64 m to the draw distance) and
keeps the avatar's presence in the region it leaves as a child agent,
together with the client and the UDP address the bot had there. A bot that
came back from another port (`Handling UseCircuitCode request ... from IP
127.0.0.1:<new port>`) had that presence closed under it (`Close has been
called for Sit Bot attached to scene Target`, then an exception in
`HandleUseCircuitCode`) and lost the session: `event queue reports no such
session` or `simulator handshake timed out`, a login refused as "already
logged in", and about a minute offline. The bot now sends on one UDP port
for the whole session, keeps the connection to a region it left alive
until the simulator closes it, and returns over it.

A round trip is `ctl tp 128 128 25 Home`, 20 seconds, `ctl home`, then
waiting for `seated on`.

| # | Inject | Expected | Result (2026-11-21, OpenSim feccd9cc53) |
|---|---|---|---|
| 203 | `scan_distance = 64`: three round trips in a row | Each ends `seated`; one login in the whole log and no `session lost`; at each return the simulator logs `Reusing existing child scene presence for Sit Bot ... in Target` and neither `Handling UseCircuitCode request` for `Target` nor `Close has been called ... scene Target` | Pass, three of three. `Home` closes its own presence when the avatar is back in `Target` (`Close has been called ... scene Home`; the bot logs `the simulator at 127.0.0.1:9000 closed the circuit the avatar left`), and the next trip opens a new connection to it from the same port |
| 204 | `scan_distance = 128`: three round trips in a row | As 203 | Pass, three of three. At this distance both regions keep the presence: `Reusing existing child scene presence` at every arrival from the second on, one `Handling UseCircuitCode request` for `Home` in the whole run and no `Close has been called`; the bot logs `continuing the circuit to 127.0.0.1:9000` and `...:9001` |
| 205 | `scan_distance = 64`: `ctl tp 128 128 25 Home`, five minutes, `ctl home` | The simulator logs no `No packets received from child agent`; the return is as in 203 | Pass: the bot answered the pings of `Target` for the five minutes and was seated one second after `home` |
| 206 | `ctl status` and `ctl scan` after a return of 203 | `region: Target`, `seat: target`, `seat name: Seat`; the scan lists the objects by the seat | Pass. The owner's name came out as `?` in every line, and did so with the bot built from the commit before as well, without any teleport: the simulator had been started for this run and `Rig Owner` had not logged in since |
| 207 | Item 9 with `scan_distance = 64`: `teleport user Sit Bot Home/128/128/25` on the console while the bot holds its seat | `connected, in region "Home" (not the target region)`, a teleport back without a new login, `seated` | Pass: back in `Target` and seated 5 s later. This is the return that lost the session before |
| 208 | Items 44, 45 and 51 again, without `scan_distance` | As recorded there | Pass, all three. At 32 m neither region keeps the presence: each closes it once the avatar has arrived next door, as before |

Tried with builds that were not kept, to see what the simulator needs
(`scan_distance = 64`, one round trip): with one UDP port but packet
numbers starting again at 1, the simulator took the return for old packets
(`Received a duplicate (not marked as resend) of packet #2, type
CompleteAgentMovement`) and the session was lost; with the old connection's
numbering carried on but the connection left unanswered while the avatar
was away, the first round trip passed and the second lost the session,
because the bot had not heard `Home` close the connection.

Not covered on this rig: Second Life; a region that restarts while it
keeps the avatar's presence; walking or flying across a region border,
which the bot does not follow.

## Startup script

Run on 2026-11-21 with the debug build, the config of item 1 plus
`socket = true`, and a `RUSSELBOT_SOCK` of the run's own; `ctl` is
`rslbot ctl` on that socket. The script is given as `startup = '''...'''`;
its lines are shown here separated by `;`. The configs of items 209 to 216
have none of the deprecated keys unless the row says so.

| # | Inject | Expected | Result (2026-11-21, OpenSim feccd9cc53) |
|---|---|---|---|
| 209 | Script: `rlv mode on`; `rlv persist follow`; `perms autoaccept tp "Jane Doe"`; `perms autoaccept anim all`; `perms revoke anim <uuid>`; `autoreply message Away from the keyboard`; `autoreply pause 2h`; `persist`; `say in place`. `ctl rlv status`, `ctl perms status` and `ctl autoreply status` 0.3 s after the start | A `startup: line N: ...` and a `startup: line N answered: ...` line for each of the seven setting commands, all before `logging in`; the three answers show the settings while the login is under way | Pass: `rlv: on`, `persist: follow`; `tp: Jane Doe`, `anim: all except <uuid>`; `autoreply: on`, the text, `pause: 2h` |
| 210 | The same run, after `seated`; then `ctl status` | `startup: the avatar is in place; carrying out the rest of the startup script`, `placement: manual`, `startup: line 10: persist`, `placement: holding` with the seated position and the seat, `startup: line 11: say in place`, `startup: the script is done`; the same placement on the `persist` line, `mode: holding` | Pass: `Target/129.33/128/26.45 <uuid>`, in the second of the sit. A config with `persist = "cur"` in place of the script ended with the same `persist` line (item 65) |
| 211 | Script: `persist cfg cfg`; and, in its place, `persist = "cfg"` | Both end with `persist: Target/128/128/25 <uuid>` and `mode: holding` | Pass, both; the key also logged `` `persist` is deprecated; write the startup script command `persist cfg cfg` instead `` |
| 212 | Script: `rlv mode on`; `say first`; `sit <a UUID that is no object>`; `persist`; `say never`. Then `ctl status`, `ctl rlv status` | `say first` is carried out, the sit is refused after 15 s, and the log says that the script stops and two commands are left out; the bot stays connected, in manual mode, with RLV on | Pass: `startup: line 3 refused: the simulator did not confirm the sit within 15 s; the startup script stops here: 2 commands after it will not be carried out` |
| 213 | `sit` set to a UUID that is no object; script: `rlv mode on`; `say hello`; `persist`. After the first failed sit, `ctl tp 128 128 25 Home`; in another run, `ctl persist cur stand` | The rest is given up with a line that counts the commands; RLV stays on; the bot is where the command put it | Pass: `startup: the avatar was moved before it was in place; 2 commands of the startup script, from line 2 on, will not be carried out`, `region: Home`, `mode: manual`, `rlv: on`. With `persist`: `a placement was persisted before the avatar was in place; 1 command ...` |
| 214 | `rlv = true` and `persist = "cfg"` with the script `rlv mode off`; `say hello`. `ctl rlv status` 0.3 s after the start | The two deprecation lines, `rlv: on`, then `startup: line 1: rlv mode off` and `rlv: off` before `logging in`; after `seated`, `config: persist cfg cfg` and `placement: holding`, then `startup: line 2: say hello` | Pass, in that order; `rlv: off` from the socket during the login |
| 215 | Script: `rlv mode on`; `perms autoaccept money all`; `say hello` | Exit status 2, an error naming `startup`, line 2 and the kinds, and no `logging in` line | Pass: ``rslbot: h.toml: `startup`: line 2: `money` is no kind of request; the kinds are `tp`, `inventory`, `anim`, `attach`, `controls` and `camera` `` |
| 216 | Script: `rlv mode on`; `autoreply message "Away.` / `Back tomorrow."` (one command on two lines); `persist`; `say in place`. When it is done, `kick user Sit Bot` on the console | The autoreply text has two lines; after the kick the bot logs in and sits again, and the log has no further `startup:` line | Pass: ten `startup:` lines before the kick and none after it; `seated` again after the next login, `mode: holding` |
| 217 | No script: `persist = "cfg"`, `rlv = true` and an `[autoreply]` table, with the build from the commit before this change and with the new one. After `config: persist cfg cfg`: `ctl rlv status`, `ctl autoreply status`, `ctl status`, `kick user Sit Bot`, and `ctl status` once seated again | The same answers and the same log from both, but for three deprecation lines at the start of the new one | Pass: the answers are identical, and the new log has the three lines for `persist`, `rlv` and `autoreply` and is otherwise the old one, except that one `attachment: item ... is on Left Hand` line, which follows the simulator's timing, came before the second `seated` in one run and after it in the other |

Not covered on this rig: a script command that RLV restrictions refuse; a
`startup_file` (unit tests read one); the XMPP gateway together with a
script.

## Avatars, friends and profiles

Run on 2026-11-22 with the debug build and `--verbose`: `scan avatars`,
`friends`, `profile` and the RLV restrictions on the two scans. The config
is the account, `region = "Target"`, `position = [128.0, 128.0, 25.0]` and
`socket = true`, with a `RUSSELBOT_SOCK` of the run's own; `ctl` is
`rslbot ctl` on that socket. The bot stands at 128, 128, 26. The objects
are those the area scan rezzed. The second avatar is `Rig Owner`, through
`listen.py SECONDS at=X,Y,Z`, which logs in at that place in `Target`.

Profiles need the simulator's profile service: `setup.sh` turns it on
(`ProfileServiceURL` under `[UserProfiles]` in `OpenSim.ini`, `Enabled =
true` under `[UserProfilesService]` in `StandaloneCommon.ini`). A rig set
up before that answers no profile: its `[UserProfiles]` section, present
but without a URL, switches both of OpenSimulator's profile modules off.
Set the two by hand there.

`test-rig/friend.py` makes and changes the friendship between `Sit Bot`
and `Rig Owner`: `make` (with the bot offline) has the first offer and the
second accept, `end` ends it, `hide` and `show` take away and give back the
bot's right to see `Rig Owner` online. Three more of its commands talk to
the running bot, each logging in as `Rig Owner` for up to a minute:

```sh
test-rig/friend.py offer be my friend   # offers the bot friendship; prints `accepted`, `declined` or `no answer within a minute`
test-rig/friend.py await                # waits for the bot's `addfriend` and accepts it
test-rig/friend.py tprequest may I come over?   # asks to be teleported to the bot; prints the offer that comes back, or that none came
```

`offer` and `tprequest` take the message after them and have one of their
own without. `Rig Owner` cannot be logged in twice, so these, `listen.py`
and `asker.py` take turns, and one that was killed leaves the account
"already logged in" for about a minute. The checks of [Requests on the
page](#requests-on-the-page) use them together with the asker box of
[Permission requests](#permission-requests): its `ask` for script
permissions, its `give` for an object's inventory offer, and `asker.py
give=N nobox` for an avatar's.

| # | Inject | Expected | Result (2026-11-22, OpenSim feccd9cc53) |
|---|---|---|---|
| 218 | `friend.py make` | `Sit Bot`'s next login lists `Rig Owner` in `buddy-list`; the bot logs `the grid lists 1 friend of the avatar` | Pass, both |
| 219 | Alone in the region: `ctl scan avatars`; `ctl friends`; `ctl profile "Rig Owner"` | Nothing, status 0; one line `offline`; the profile with `online: no` and `friend: yes`, over UDP (`the simulator has no profile service`) | Pass. The names were `?` in both, and the profile had no `name` lines: right after a simulator start this OpenSimulator names nobody who has not logged in since (as in item 206) |
| 220 | `listen.py 600 at=131,128,25`; `ctl scan avatars` twice; `ctl friends` | One line: UUID, `3.0`, `131,128,26`, `Rig Owner`, `Rig Owner`; the second within a second; `online` | Pass: 0.26 s, then 0.01 s |
| 221 | `ctl scan avatars whisper`, `chat`, `shout`, `50`, `2` | Listed by the first four, not by `2` | Pass |
| 222 | `ctl profile "Rig Owner"`; `ctl profile <its UUID>` | `id`, `name`, `display name`, `online: yes`, `friend: yes`, `born` as `YYYY-MM-DD`; one `AvatarPropertiesRequest` each; no `name` search for the UUID | Pass: `born: 2026-11-21`; three requests for the three `profile` commands of the run, nothing else |
| 223 | `ctl profile Nobody Here` | Status 1 naming `Nobody Here`, no profile asked | Pass |
| 224 | `scan avatars` in items 219 to 221 | With `--verbose`, no `scanning for objects`, no `ObjectSelect`, no raised distance; only the circuit's own messages sent | Pass |
| 225 | Stop `listen.py`; `ctl friends`; `ctl scan avatars` | `offline` once the simulator's notice is in; the avatar gone from `scan avatars` with the next list | Pass: `OfflineNotification` when it logged out; `scan avatars` still listed it a moment from the list, by the next list (within 5 s) not |
| 226 | `listen.py 240 at=200,40,25`; `ctl scan avatars`, `shout`, `100`, `120`, `chat` | One line about 114 m away at `200,40,`*height*; listed by the bare scan and `120` only | Pass: `113.7`, `200,40,25`. OpenSimulator describes every avatar of the region to every agent (`SendOtherAgentsAvatarFullToMe`), so the position is the exact one, not the list's; also with `ObjectsCullingByDistance = true`, tried for item 233 |
| 227 | `ctl rlv mode on`, `rlv cmd @shownames=n`; `ctl scan avatars`; `ctl scan`; `ctl scan -o "Rig Owner"` | `?`, distance, position, `?`, `?`; the objects with `?` as owner UUID and name; `-o` refused naming `shownames` | Pass, all three |
| 228 | `rlv cmd @shownames:<Rig Owner>=add`; `ctl scan avatars`; `ctl scan 3`; `ctl scan -o "Rig Owner"` | `Rig Owner` in full in both scans; `-o` still refused | Pass |
| 229 | `rlv cmd @clear`, `@shownearby=n`, `ctl scan avatars chat`; `@clear`, `@showminimap=n`, `ctl scan avatars` | Refused naming `shownearby`; then `?` as the position, distance and names kept | Pass, both |
| 230 | `ctl scan objects`; `ctl scan` | The same lines | Pass: the five objects of the area scan |
| 231 | `rlv cmd @camdrawmax:5=n`; `ctl scan`; `ctl scan 96`; `ctl scan avatars`; `rlv cmd @camdrawalphamax:0.5=n`; `ctl scan` | Nothing beyond 5 m and `cut to 5 m by camdrawmax` in the log, for both; no raised distance; `scan avatars` lists `Rig Owner` at 113.7; then the five objects again | Pass, all of it |
| 232 | `rlv cmd @shownearby=n,shownames=n`, `ctl rlv mode override`, `ctl scan avatars`, `ctl rlv status`, `ctl scan avatars` | Listed in full; `rlv: on`; refused naming `shownearby` | Pass |
| 233 | `ObjectsCullingByDistance = true` in `OpenSim.ini`; `listen.py at=200,40,25`; start the bot and give `ctl scan avatars` the moment it logs `connected` | The command waits for the simulator's list of the region's avatars and lists `Rig Owner` | Pass: answered after 1.76 s, the first `CoarseLocationUpdate` having come 2 s after the arrival (52 bytes: both avatars with their ids). `Rig Owner` had dropped to the ground, `200,40,1`, a height the list cannot hold below 4 m; listed exactly, being described all the same (see 226) |
| 234 | `friend.py hide`; `ctl friends`; `friend.py show`; `ctl friends` | `?`; `offline` | Pass, each after one `ChangeUserRights` |
| 235 | `ctl profile "Rig Owner"` right after item 234's `hide`, with `Rig Owner` just logged out | What the simulator says | `online: yes`: this OpenSimulator answers from its friends cache, which still had `Rig Owner` online, and does not apply the right it took away. A minute later, after `show`, `online: no` |
| 236 | `friend.py end`; `ctl friends`; `ctl profile "Rig Owner"` | Nothing; `<uuid> ended the friendship with the avatar` in the log; `friend: no` | Pass. The profile said `online: yes` again for the moment after `friend.py` logged out, as in 235 |

The rig was left without the friendship, as it was before (item 236).

Not covered on this rig: an avatar known by the simulator's list only
(OpenSimulator describes every avatar in the region), and so the list's
heights, its 60-avatar limit and var regions; the `AgentProfile` service,
which OpenSimulator does not have; a friendship accepted while the bot
runs, and friends online when the bot logs in; Second Life.

## Web interface

Run on 2026-11-22 with the debug build on macOS, against the rig set up
anew there (`setup.sh`, the `OpenSim.ini` lines of
[Build and start](#build-and-start), `create user Sit Bot ...`,
`rezprim.py name="Park Bench" desc="Sit here" touch`, `stock.py`,
`friend.py make`), and a second prim rezzed to try hostile text:
`rezprim.py name='<img src=x onerror=alert(1)>' desc='<b>bold</b> & "quoted"' east=9 touch`.
The bot's config is that of item 1 with `socket = true`, the startup script
`persist cfg cfg` and

```toml
[web]
listen = "127.0.0.1:8088"
```

`test-rig/web.py [--at HOST:PORT] [--password P] [--wait SECONDS] ACTION...`
is a client for the web interface without a browser: it sends what the
page sends and prints the answers. `cmd:NAME:ARG:...` is a command,
`own:...` the same marked as the page's own refresh, `line:TEXT` a console
line, `events` and `events:LAST` the event stream, `raw:METHOD:PATH` a
request without the page's marker, `host:NAME` another `Host` header. Its
default address is `127.0.0.1:8080`; the items below ran with
`--at 127.0.0.1:8088`.

The server:

| # | Inject | Expected | Result (2026-11-22, OpenSim feccd9cc53, macOS) |
|---|---|---|---|
| 237 | `web.py session cmd:status` with the avatar seated | `200: open`; the text `rslbot ctl status` prints | Pass: `connected: yes`, `region: Target`, `seat: target`, `seat name: Park Bench`, `mode: holding` |
| 238 | `web.py "line:scan --position 20"`; `ctl scan --position 20`; `ctl scan avatars --position` | Eight fields a line, the position third; the same from both; the last refused | Pass: `130,128,26` for the bench and `133,128,26` for the other prim; `` `scan avatars` has no option `--position` `` |
| 239 | `web.py cmd:scan:avatars own:friends "cmd:inventory:-n"` | Nothing (alone in the region); the friend's line; the 19 folders of My Inventory and nothing below them | Pass |
| 240 | `web.py --wait 3 events "cmd:say:first line" "cmd:say:second line"`; `events:<id of the first>`; `events:5-1` | What was kept, the status, then each line as it is heard; only `second line` and the status; `reset` and everything kept | Pass: ids `<start>-12` and `-13`; the replay after `-12` was `-13` alone |
| 241 | `line:rlv mode on`, `line:rlv cmd @shownearby=n,showinv=n,tploc=n`; `own:scan:avatars:chat`; `line:rlv mode override`; `own:scan:avatars:chat`, `own:friends`; `line:rlv status`; `cmd:scan:avatars:chat`; `line:rlv status`; `cmd:scan:avatars:chat`, `cmd:inventory:-n`, `cmd:tp:128:128:25` | The page's own scan refused naming `shownearby`, before and after the override; `rlv: override` still; the operator's scan answered and `rlv: on`; then the three refused naming `shownearby`, `showinv` and `tploc` | Pass, all of it |
| 242 | `web.py own:say:hello own:scan:20` | Refused: only `scan avatars` and `friends` can be the page's own; nothing said | Pass, and `web: bad command` in the log for each |
| 243 | `web.py raw:POST:/api/command raw:POST:/api/console raw:OPTIONS:/api/command` | 403, 403, 405; nothing said; a log line for each 403 with the address and the path | Pass: `web: refused a request from 127.0.0.1 for "127.0.0.1:8088/api/command": it was not sent by the page of the web interface` |
| 244 | `web.py host:bot.attacker.example:8088 session cmd:say:hello` | 403 with the text about IP addresses and `password`; nothing said; a log line naming the host | Pass, both |
| 245 | Start a second bot with the same `listen` | It exits with status 2 naming `web.listen`, the address and the reason; the first keeps serving | Pass: `` `web.listen`: cannot listen on 127.0.0.1:8088: Address already in use (os error 48) `` |
| 246 | Leave the page open on its Local chat tab through items 250 to 258; count the `scan avatars chat` lines of the log | Only the ones the operator gave: the refresh button and the command of item 241 | Pass: 2 lines in that run of the bot; none for `friends` |
| 247 | `ctl attach "Bot gear/Radio"`; `ctl inventory -a`; `ctl touch <the item's UUID>`; `ctl detach <it>`; `ctl touch <it>` again | The attachment touched at once, the log naming its root prim; after the detach, status 1 saying the object is not known | Pass: `control: touched 56a51ecf-...`, the prim and not the item; then `object eac8f033-... is not known to the bot` |
| 248 | A bot with `password` in `[web]` (not logged in to the grid): a wrong password, the right one, a logout, from the page | `web: wrong password from 127.0.0.1`, `web: login from 127.0.0.1`, `web: logout from 127.0.0.1`; neither password in the log | Pass |
| 249 | Resident memory of the bot seated in `Target`, with `[web]` and a page open, and without `[web]` | About the same | 12,272 KB and 12,192 KB (`ps -o rss`, debug build) |
| 264 | Two event streams, one of which is never read; 1200 `say` commands of 1000 bytes each through the web interface, as fast as they are answered | None refused; the reading stream gets every line; the bot closes the other's stream; the avatar stays connected and seated | Pass: 1200 lines in 0.5 s, all 1200 on the reading stream; 840,314 bytes were waiting on the stream that was not read when the bot closed it; `ctl status` answered at once afterwards |

The page, in the built-in browser of the Claude desktop app (Chromium), at
its desktop width and with the viewport set to 360 by 740 pixels:

| # | Inject | Expected | Result (2026-11-22) |
|---|---|---|---|
| 250 | Open `/`, `/#console`, `/#inventory`; type in the chat box, switch tabs and come back; every tab at 360 pixels | World first; the tab of the address; the text still there; no tab wider than the screen | Pass: `scrollWidth` 360 on all six, also with scan rows listed |
| 251 | The status panel while seated, after "Stand up", after a teleport, after "Sit", and with the bot between logins | `Target`, the position, `Park Bench (the held seat)`, `holding`; each change without loading the page; `not connected` | Pass |
| 252 | Teleport form: `12o` as X; then `128`, `128` | The X box marked and nothing sent; `arrived in Target` | Pass |
| 253 | "Scan objects" within 20; "Touch", "Teleport" and "Sit" on the rows | Two rows, the bench first; `Touched.` from the prim in local chat; `arrived in Target`; `seated on <uuid>` and the seat in the status panel | Pass |
| 254 | The prim named `<img src=x onerror=alert(1)>` in the object scan, in local chat (it speaks when touched) and in the notices | The name and the description letter by letter; no element made of them; nothing loaded | Pass: no `img` and no `b` element under the list. Not seen in an instant message: the rig has no object that sends one |
| 255 | `listen.py 240 at=131,128,25`; "Scan avatars"; "Teleport" and "IM" on the row | `Rig Owner`, `1.8 m`, `at 131,128,26`; `arrived in Target`; the IM tab with the conversation `Rig Owner` open | Pass |
| 256 | Local chat while `talk.py` runs; then `hello everyone` and `/shout come here` from the box; scroll to the top and say another line | `Rig Owner: hello from the rig`, `Rig Owner whispers: psst`, `Rig Owner shouts: HEY`, the line with a tab and a line end as those characters, `Object: Script running`; the avatar's own lines as heard, the box emptied; `Rig Owner 6.7 m` in the chat-range list while it is there; the view stays at the top and "New lines" shows | Pass |
| 257 | IM: the message `talk.py` sends; open it; answer `see you`; "Open" with `rig.owner`; "Open" with `Nobody Here` and send `hi`; `autoreply message ...` in the Console and `talk.py` again | The tab marked and `1` at the conversation, gone when it is opened; `see you` set apart as sent; the same conversation, not a second one; the error naming `Nobody Here` with `hi` still in the box; the autoreply under the message, marked as sent by the bot itself | Pass. The friend list showed `Rig Owner` as `offline`; it was not looked at while `Rig Owner` was online |
| 258 | Inventory: open the tab; open `Bot gear`; "Attach" on `Radio`; "Touch"; "Attached only"; back; "Detach" | 19 entries, folders only; `Bell`, `Dance`, `Radio`, `Watch` with their types; `Radio` then `Left Hand`, `attached`, with "Detach" and "Touch"; `done`; the one entry `Bot gear/Radio`; the folder still open; "Attach" again | Pass |
| 259 | Items 252, 255, 256 and 258 with `rlv cmd @shownearby=n,showinv=n,tploc=n` held | The teleport and the avatar scan refused naming `tploc` and `shownearby`, the avatar list unchanged; the chat-range list empty naming `shownearby`, chat still said; the inventory tab with the error naming `showinv` in place of the tree | Pass |
| 260 | Console: `tp 128 128 25` and at once `status`; `scan 10`; with the bot between logins `sit ground`, `im "Jane Doe hi`, three spaces, `help`, the up arrow | Each answer under its own line; the listing's fields in columns (`white-space: pre`, tabs of 8); `error: ` and the reason; the error about the quote; nothing sent; the command list; `help` in the box | Pass |
| 261 | Settings: light, dark, as the browser asks for; then the browser's own scheme switched to light | The page follows each choice and keeps it over a reload; with the browser's, it turns light without being loaded again | Pass |
| 262 | The bot of item 248: open `/#inventory`; a wrong password; the right one; reload; "Log out" | The login box and nothing else; `The password is wrong.` and an empty box; the tabs; still logged in; the login box again, with nothing of the console's output left | Pass. Which tab was shown right after the login was not read off; after the reload it was the one of the address |
| 263 | Stop the bot with the page open; press "Stand up"; start the bot | The page says that the bot cannot be reached; the error says so too and nothing is sent later; the bar is gone by itself | Pass: found again 3 s after the start |

What the rig has nobody to send was looked at in the same browser with the
page's own files served by a stand-in that answers every command and the
event stream with fixed text (item 265, not on the rig):

| # | Inject | Expected | Result (2026-11-22) |
|---|---|---|---|
| 265 | Events: an instant message stored offline from `Jane Doe` (`Janey`), one from an object named `Collar <i>x</i>` with the text `locked <script>alert(1)</script>`, one with neither UUID, chat of kind `owner` and a `/me`. Answers: three friends, `online`, `offline` and `?`; an inventory with clothing, a body part, a link, an attached object named `Radio\/TV`; an error for `detach`; a `scan avatars` with a hidden avatar and one at `128,64,?` | Three conversations, newest first, none marked as new; the object's and the grid's without a box and saying that they cannot be answered; the stored one marked; the texts letter by letter; `Collar <i>x</i> [owner]: ready` and `Janey (Jane Doe) waves`; the friends in that order with their status, and a click sends `im` with the UUID; "Wear" and "Take off" on clothing and the link, "Wear" on the body part, "Detach" and "Touch" on `Radio/TV`; the error of "Take off" shown; `Someone (hidden)` without an IM button; `tp 103 100 25` and `tp 128 64` | Pass, all of it. The commands the page sent by itself, `friends` and `scan avatars chat`, carried its mark, and no other did |

`listen.py` printed nothing but `listening` in this run, on macOS, though
its avatar was in the region (item 255) and the bot saw it; its `im=`
message did not arrive. `talk.py` worked as described.

Not covered: a phone and browsers other than the one above; a
seventeenth waiting command, which only the unit tests produce; on the
rig itself, what item 265 stands in for; an inventory of thousands of
folders; two windows of one browser at a logout; a reverse proxy in front
of the bot, so the nginx and Caddy examples of the README are untried;
Second Life.

### Second run: Firefox, a phone, nginx and Caddy

Run on 2026-11-23 with the debug build on Linux (Manjaro), against the rig
of [Build and start](#build-and-start) as it was left there (the seat
`Seat` at 130, 128, `friend.py make` done, `stock.py`'s inventory), with
the hostile prim of the first run rezzed again at 133, 128. The bot's
config is the first run's with `sit` set to `Seat` and

```toml
[web]
listen = "192.168.0.70:8088"   # the machine's address on the home network
password = "..."
```

so that a phone on the same network reaches it. Firefox 160 ran headless
and was driven over WebDriver BiDi (`--remote-debugging-port`) from a
Python script, which clicked the page's own controls and read what they
showed; the viewport was 360 by 740 pixels except where noted.

| # | Inject | Expected | Result (2026-11-23, Firefox 160, Linux) |
|---|---|---|---|
| 266 | Open `/` without a session; a wrong password; the right one; `/#inventory` | The login box and nothing else; `The password is wrong.` and an empty box; the tabs; the Inventory tab | Pass, and `web: wrong password from 192.168.0.70`, `web: login from 192.168.0.70` |
| 267 | With the login box shown, change the address to `/#inventory`; log in | Nothing asked of the bot behind the box; after the login the 19 folders | **Failed first**: the tab asked for its folder behind the box, got 401, and after the login showed `the session has ended; log in again` and no tree until "Refresh". The page now asks nothing while the login box is up (`route` in `app.js`); after that change, pass. The same happens in every browser, not only Firefox |
| 268 | World: the status panel; `12o` as X; "Scan objects" within 20; on the rows "Touch" (the hostile prim), "Teleport" (`Garden Seat`), "Sit" (`Seat`); "Stand up"; `listen.py 240 at=131,128,25`, "Scan avatars", "Teleport" and "IM" on its row | `Target`, `Seat (the held seat)`, `holding`; the X box marked and nothing sent; six rows, the hostile name and description letter by letter; `done`, `arrived in Target`, `seated on <uuid>`, `done`; `Rig Owner`, `2.3 m`, `at 131,128,26`; `arrived in Target`; the IM tab with `Rig Owner` open | Pass: no `img`, `b` or `script` element under the list; `listen.py` heard `<img src=x onerror=alert(1)>: Touched.` |
| 269 | Local chat while `talk.py` runs; `hello everyone` and `/shout come here` from the box | The lines of item 256, the one with a tab and a line end as those characters; `Sit Bot: hello everyone`, `Sit Bot shouts: come here`, the box emptied; the IM tab marked | Pass |
| 270 | IM: open `Rig Owner`'s conversation; answer `see you`; "Open" with `rig.owner`; "Open" with `Nobody Here` and send `hi` | `are you there?` and the mark gone; `see you` set apart as sent; still one conversation; the error naming `Nobody Here` with `hi` still in the box; the friend list with `Rig Owner`, `offline` | Pass |
| 271 | Inventory: open `Bot gear`; on `Radio` (attached) "Touch", "Detach", "Attach"; "Attached only"; back | `done`; `detached "Radio"` and "Attach" in place of "Detach"; `is attached to Left Hand` and "Detach" and "Touch" again; the one entry `Bot gear/Radio`; the tree again | Pass |
| 272 | Console: `tp 128 128 25 Home` and at once `status`; `scan 10`; `im "Jane Doe hi`; three spaces; `help`; the up arrow | `status` answered with `region: Target` while the teleport was still under way, each answer under its own line; the listing in columns (`white-space: pre`, `tab-size: 8`, a monospace font); the error about the quote; nothing sent; the command list; `help` in the box | Pass |
| 273 | Settings with Firefox set to light: the browser's, light, dark; reload; Firefox restarted set to dark (`layout.css.prefers-color-scheme.content-override`); light; the browser's | Light, light, dark; dark kept over the reload; light; dark | Pass, and still logged in after the restart of Firefox |
| 274 | `rlv mode on`, `rlv cmd @shownearby=n,showinv=n,tploc=n`, `rlv mode override` from the Console; the Local chat tab for 6 s and the IM tab; `rlv status`; `rlv mode on`; the teleport form, "Scan avatars", the Inventory tab | The chat-range list refused naming `shownearby`; `rlv: override` still; the three refused naming `tploc`, `shownearby` and `showinv` | Pass |
| 275 | Stop the bot with the page open; "Stand up"; start the bot | The bar saying the bot cannot be reached; `the bot cannot be reached; nothing was sent`; the bar gone by itself | Pass: found again 8 s after the start; no `stand` in the bot's log |
| 276 | Every tab at 360 pixels | No tab wider than the screen | Pass: `scrollWidth` 348 on all six, the rest being headless Firefox's scroll bar |

No difference between Firefox and the Chromium of the first run showed,
in behaviour or in layout.

On an Android phone, on the same network, by the operator (its browser
was not noted), with the page open at `http://192.168.0.70:8088/`:

| # | Inject | Expected | Result (2026-11-23, Android phone) |
|---|---|---|---|
| 280 | Log in; World; Local chat while `talk.py` runs; IM: open `Rig Owner`'s conversation and answer `yes` | The tabs; the status panel and the teleport form within the screen; the lines of item 256 as they are said and `Rig Owner` in the chat-range list; the IM tab marked, `are you there?`, `yes` set apart as sent | Pass, from the operator's screenshots: no tab wider than the screen, the line with a tab and a line end shown as those characters; `web: login from 192.168.0.55` and `im [im_out] Rig Owner (Rig Owner): yes` in the log. **Partial**: a wrong password, the scans and their buttons, speaking from the chat box, the Inventory and Console tabs, the theme and losing and finding the bot were not tried on the phone; nothing of them reached the bot's log |

The README's reverse proxy examples, with nginx 1.30 and Caddy 2.11 run
as an ordinary user from a scratch directory, each with a self-signed
certificate for `bot.example.org` and `localhost` (`curl --resolve` sends
the name to 127.0.0.1). The nginx `server` block is the README's with
`listen 8443 ssl`, the two `ssl_` lines and the bot's address in
`proxy_pass`, inside a minimal `nginx.conf` (`pid`, the logs and the
temporary paths in the scratch directory). The Caddyfile is the README's
with the port, a `tls` line naming the certificate, and, in the global
options, `auto_https disable_redirects` and `admin off`, since an
ordinary user cannot take port 80 for the redirect:

| # | Inject | Expected | Result (2026-11-23) |
|---|---|---|---|
| 277 | Through each proxy with `curl`: `/`; `/api/session`; log in; `status`; a `POST` without `X-Rslbot`; the event stream while `say` runs | The page; `login`; a session cookie; the status; 403; the said line on the stream as it is said | Pass, both: the line arrived 0.03 s after the `say` was answered, so nginx's `proxy_buffering off` is enough and Caddy needs nothing |
| 278 | The page in Firefox at `https://localhost:8443/` and `https://localhost:8444/`: log in, say a line from Local chat | The line comes back on the page's stream; no bar | Pass, both |
| 279 | A second bot without `password`, `listen = "127.0.0.1:8090"` and a `login_url` nobody answers at, behind one more site of each proxy; `/api/session` as `bot.example.org` and as `localhost` | Behind nginx, `open` under both names (nginx sends the upstream's address as `Host`); behind Caddy, `open` for `localhost` and the refusal naming IP addresses and `password` for `bot.example.org`, as the README says | Pass, and `web: refused a request from 127.0.0.1 for "bot.example.org:8446"` |

Behind a proxy the bot's log names the proxy's address, not the
browser's: the logins of items 277 and 278 were all logged as from
`192.168.0.70`, the machine the proxies ran on.

The checks of the change on the same machine:

| # | Inject | Expected | Result (2026-11-23, Linux) |
|---|---|---|---|
| 281 | `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`, `openspec validate add-web-interface --strict` | All clean | Pass: 1117 tests passed, 1 ignored; the two control-socket tests that fail on macOS pass here |
| 282 | Resident memory (`ps -o rss`, debug build) of the bot seated in `Target` 185 s after its start, with `[web]` and two pages open (Firefox and the phone of item 280), and without `[web]` | About the same | 12,276 KB and 11,580 KB |

### Third run: rows that open, landmarks and the chat filters

Run on 2026-12-01 with the debug build on Linux, against OpenSim
feccd9cc53, in the browser pane of the Claude desktop app (Chromium), at
its own width and at 360 by 740, dark and light. The bot's config is that
of item 1 with `socket = true` and

```toml
[web]
listen = "127.0.0.1:8091"
```

and, for items 458 and 459, a `password` as well. What stood in `Target`:
the `Vendor` of item 417 with its child `Buy`, the two asker boxes, the
hostile prim of the first run, and `stock.py`'s inventory with the
three-prim `Radio` and `Rig landmark`. The helpers got what the run
needed:

* `listen.py wear` rezzes a box `Hat` with the child prim `Feather`, which
  holds the touch script, and wears it, so that the bot sees another
  avatar with an attachment that has a part; `at=X,Y,Z` puts that avatar
  where the row says. `listen.py bare` takes off whatever that avatar
  wears. A hat left on by a run that was killed is rezzed again at every
  login of `Rig Owner`, and `rezprim.py` then takes it for the prim it
  made and names and scripts the hat instead: that happened once on this
  run, and `listen.py 4 bare`, twice, put it right.
* `rezprim.py ... rename=NAME wait=N` gives its prim another name after N
  seconds, so that one object speaks under two names.
* The script of the radio's `Volume up` says `Volume up.` for all to hear
  and `volume: up` to its owner, a line of each kind from one touch.

World tab, with `listen.py 1500 wear at=126,131,25` running:

| # | Do | Expected | Result (2026-12-01, OpenSim feccd9cc53) |
|---|---|---|---|
| 432 | "Scan objects", then "▸ Parts" on `Vendor`; on `Garden Seat`, a single prim | `Buy` under the vendor with its flags and a "Touch" button; `Garden Seat has no parts.`; a `scan --of <uuid>` line in the bot's log for each | Pass: `Buy`, `scripted, touch, child`, "Touch" |
| 433 | "Touch" on `Buy` | One touch of the child prim: `touched <buy>` in the log, `Buy: Touched.` on the Local chat tab, whose label is marked | Pass |
| 434 | "Scan avatars", "▸ Attachments" on `Rig Owner`; "▸ Parts" on its `Hat`; "Touch" on `Feather` | `Hat` with the flag `attachment` and a control of its own; `Feather` with `scripted, touch, attachment, child`, "Touch" and no control; `Feather: Touched.` | Pass, all three |
| 435 | Look at the Inventory tab and come back; press "▾ Parts" of `Vendor`; press it again | The rows still open with the same parts and nothing sent meanwhile; closing sends nothing; opening again sends a new `scan --of` | Pass: the count of `scan --of` lines in the log stayed at 11 through the first two |
| 436 | "Scan objects" again with rows open | Every row closed | Pass |
| 437 | `ctl rlv mode on`, `ctl rlv cmd @shownames=n`, then close and open the row of `Rig Owner`, listed before | The error naming `shownames` in the row, no parts | Pass |
| 438 | "Scan avatars" under `shownames`; then `ctl rlv cmd @shownames:<Rig Owner>=add` and "Scan avatars" again, "▸ Attachments" | `Someone (hidden)` with "Teleport" alone; then `Rig Owner` with the control, which shows `Hat` | Pass, both |
| 439 | `listen.py 60 wear at=200,200,25`, "Scan avatars", "▸ Attachments" | `Rig Owner` at 101.3 m; `Nothing that Rig Owner wears is known.` | Pass |
| 440 | `rezprim.py name=Markup "child=<img src=x onerror=alert(2)>" childtouch`, "Scan objects", "▸ Parts" on `Markup` | The child's name letter by letter, no image element on the page, nothing run | Pass |

Inventory tab:

| # | Do | Expected | Result |
|---|---|---|---|
| 441 | Open `Bot gear` with `Radio` attached and `Watch` not | `Radio` with "▸ Parts", "Detach" and "Touch"; `Watch` with "Attach" alone; `Rig landmark` with "Teleport" | Pass |
| 442 | "▸ Parts" on `Radio`; "Touch" on `Volume up` | `Volume up` with "Touch" and `Case` without; `scan --of <the radio's inventory UUID>` and then `touched <prim>` in the log, and no `inventory` line after it | Pass |
| 443 | "Touch" on `Radio` itself; then "Detach" | The folder is listed again and `Radio` is still open with its parts, with no second `scan --of`; after "Detach" it is closed and has "Attach" alone | Pass, both |
| 444 | `ctl attach` both, tick "Attached only", "▸ Parts" on each | The radio's two parts; `Watch has no parts.` | Pass |
| 445 | "Teleport" on `Rig landmark`, pressed twice at once | One `tplm`: `teleporting to the landmark "Rig landmark" <uuid>` once in the log; `arrived in Target` under the tabs; the status panel at 120, 120; no `inventory` line after it | Pass |
| 446 | `ctl rlv cmd @tplm=n`, "Teleport" | The error naming `tplm`, which stays; the avatar stays | Pass |

Local chat and IM tabs:

| # | Do | Expected | Result |
|---|---|---|---|
| 447 | `ctl say hello from the bot`, `ctl say /78 im locked`, `ctl say /79 im second box here`, touch `Volume up` | In this order: `Sit Bot: hello from the bot`, `Asker box [im]: locked`, `Asker box 2 [im]: second box here`, `Volume up: Volume up.`, `Volume up [owner]: volume: up`; no conversation on the IM tab | Pass: "None yet." on the IM tab |
| 448 | The lists of the four filters | `avatar`: Sit Bot; `obj-nearby`: `Buy of Rig Owner`, `Feather of Rig Owner`, `Volume up of Sit Bot`; `obj-im`: the two boxes; `obj-owner`: `Volume up of Sit Bot` | Pass. The radio had been attached twice, and each attaching gave `Volume up` a new UUID: two entries, `Volume up of Sit Bot · 3ea8dd01` and `· ea21736f` |
| 449 | Untick `obj-owner`; then `obj-nearby` too, show the World tab, touch `Volume up` | The owner lines gone and `2 lines are hidden by the filters.`; then no mark on any tab for the two hidden lines, and the count up by two | Pass |
| 450 | On the World tab: `ctl say /78 im while away` | The Local chat tab's label marked, the IM tab's not | Pass |
| 451 | Choose `Asker box 2 of Rig Owner` in the list of `obj-im`; tick both filters again | Of the instant messages only that box's; then every line back where it stood | Pass |
| 452 | Untick `avatar`, type a line into the box and press Enter | The avatar says it, the box is emptied, the line is not shown and the count goes up | Pass |
| 453 | Load the page again with `avatar` off and a speaker chosen | `avatar` still off, every list at `everyone`, the kept instant messages of the boxes among the chat lines in the order they happened, no tab marked | Pass |
| 454 | Scrolled back with `obj-im` off: `ctl say /78 im ...`; then touch a prim | The hidden line does not move the view and raises no notice, the count goes up; the line that is shown raises "New lines" and does not move the view | Pass, both |
| 455 | `rezprim.py name=Twin touch`, twice, and `rezprim.py "name=Door (closed)" touch "rename=Door (open)" wait=10`, touched before and after the renaming | Two entries `Twin of Rig Owner · <start of the UUID>`, and choosing one shows that one's line; one entry `Door (open) of Rig Owner`, and choosing it shows `Door (closed): Touched.` and `Door (open): Touched.` | Pass |
| 456 | `talk.py`; choose `Rig Owner` in the list of `avatar` | Its four lines and no line of `Sit Bot`; the objects' lines as before; on the IM tab one conversation, `Rig Owner`, with its instant message | Pass |
| 457 | Choose `Door (open) of Rig Owner`, then `ctl say line N` 1040 times | The page holds 1000 lines, none of the door; the door is still chosen and still in its list, and the speakers without a line left are gone from theirs | Pass |
| 458 | With a `password`: log in, leave `obj-owner` off, choose `Twin`, "Log out"; log in again | The login box and nothing of the bot behind it: no line, every list with `everyone` alone; after the login `obj-owner` still off and every list at `everyone` | Pass |
| 459 | Tick and untick the four filters while watching what the page sends; again with the browser's storage made to refuse (`Storage.prototype.setItem` and `getItem` throwing) | Nothing sent but the page's own `scan avatars chat`; the filters work without storage and the console stays empty | Pass, both |
| 460 | The three tabs at 360 by 740, dark and light, with rows open | No sideways scrolling; the four filters two to a row; the parts under their rows | Pass: `scrollWidth` 360 on each |

| 461 | With the page's `EventSource` wrapped so that events can be handed to its own handlers: an `owner` line of `Collar`, an `im` event of kind `object` from it, a `say` of Jane Doe; an `im` event of kind `object` named `Vendor` without a UUID; one with the offline flag and yesterday's time; an `im` event of kind `im` without an avatar's UUID; one of kind `object` whose name and text are markup | `Collar [owner]: ready`, `Collar [im]: locked`, `Jane Doe: hi` in this order; `Vendor [im]: sold` on the Local chat tab; the stored one with yesterday's date and `stored while offline`; `The grid` as the one conversation of the IM tab; the markup letter by letter and no image element | Pass, all of them |
| 462 | `web.py --password ... events` while `ctl say /78 im nine fields` and `ctl say plain chat` are given | The object's message as an `im` event of kind `object` with its nine fields, as before this change | Pass: `im [..-2] <time> \| object \| \| \| \| <uuid> \| Asker box \| 0 \| nine fields` |

The speaker lists wrote an object as `Name (Owner)` on this run, which
gave `Collar (JD (Jane Doe))` for an owner with a display name (item 461);
they write `Name of Owner` since, and the rows above say it that way.

Not covered on this rig: an object's instant message that the grid itself
stored while the avatar was offline (item 461 hands the page such an
event); a link to a landmark on the Inventory tab; the
avatar teleported away while a row is being read (the error is shown by
the path item 437 shows); a real private window, for which item 459 stood
in; a second browser open at the same time. Firefox and a phone were not
used on this run.


### The web improvements on Second Life

From the log of a run on Second Life by the operator on 2026-12-01,
`test/an/log_neweb.txt`: the debug build with `--verbose`, the bot as
`AnnaNovykova99` in Porten Hill, RLV off, without a password on the page,
everything done from the page. The avatar wore 20 attachments, among them
three HUDs, a collar, cuffs and a relay. What the page showed is the
operator's word, "everything works fine"; what the bot did is read from
the log.

| # | Do | Expected | Result (2026-12-01, Second Life) |
|---|---|---|---|
| 463 | Inventory tab: "Teleport" on the landmark `Albatraz Prison`, which points into another region | The avatar arrives there without a new login; nothing of the inventory is listed again | Pass: `teleporting to the landmark "Albatraz Prison" <uuid>`, `TeleportStart`, three `TeleportProgress` (`sending_landmark`, `resolving`, `Sending to destination.`), and `connected, in region "Obsidian Sands"` one second after the request. No `inventory` line followed |
| 464 | "Teleport" on `Albatraz2`, a landmark in the region the avatar is in now | The avatar is moved inside the region, on the same simulator | Pass, in one second. Second Life answers a landmark in the avatar's own region with `TeleportStart`, one `TeleportProgress` (`sending_landmark`) and `TeleportLocal`, as OpenSimulator does without the first two: `teleport arrived` |
| 465 | "Attached only", then "▸ Parts" on a HUD (`HUD Bottom Right`) and "Touch" on one of its parts | The HUD's child prims; one touch of the part | Pass: `scanning for objects within 32 m`, the first scan of the stay, and four seconds later `scan --of <item>: 2 listed`; `ObjectGrab` and `ObjectDeGrab`, `touched <prim>` |
| 466 | "▸ Parts" on an attachment of the right upper arm, and on a HUD of 203 child prims (`HUD Bottom Left`); "Touch" on two of its parts, twice each | The parts of each; the touches | Pass: `4 listed`; then `203 listed` in the second its one `ObjectSelect` went out, which is the largest selection a scan has made so far; four `touched <prim>` lines |
| 467 | The Local chat tab with what the avatar's attachments say to their owner, 17 lines of a cuff, a collar, a relay HUD and an object named `RLV`: `obj-owner` off and on, and one of them chosen from its list | The lines hidden and shown again; only the chosen object's lines | Pass by the operator's word. The log has the 17 `chat [owner]` lines and nothing the filters would send |

Not tried on Second Life: the rows of the World tab (an object's parts,
another avatar's attachments, `scan --of` under `shownames`); an object's
instant message on the Local chat tab, as none arrived in the run; the
filters `avatar`, `obj-nearby` and `obj-im`, for the same reason; `tplm`
under the restriction `tplm`; a landmark whose region is gone. A touch of
a HUD's part brought no line of chat, so that the script heard it is the
operator's word as well.


## Payments

Run on 2026-11-24 with the debug build on Linux, against the rig with the
money module of [Payments](#payments) (OpenSim 4b95147c48). In `Target`:
`Hat Vendor` of `Rig Owner` (`payee.py --name "Hat Vendor" --price hide
--east 4 --north 0 100 250`), `Tip Jar` of `Rig Alt` (`payee.py --name "Tip
Jar" --as alt --east 8 --north 0`), the `Payee box` of the section above,
and a plain prim (`rezprim.py name="Bench" east=2`). The bot's config, with
`RUSSELBOT_SOCK` set to a scratch path:

```toml
login_url = "http://127.0.0.1:9000/"
user = "Sit Bot"
password = "secret"
region = "Target"
position = [126.0, 126.0, 25.0]
socket = true

[web]
listen = "127.0.0.1:8088"

[logs]
transactions = "tx.tsv"

[payments]
limit = 1000
limit_renew = "3m"
perms = ["ctl", "web"]
```

Later items change `[payments]` as they say. `rigmoney` commands were
typed on the simulator's console.

| # | Inject | Expected | Result (2026-11-24, OpenSim 4b95147c48, Linux) |
|---|---|---|---|
| 283 | Start the bot | The start line naming `ctl` and `web`, L$1000 every 3m, L$1000 left; the warning naming `web.password`; with `--verbose`, one `MoneyBalanceRequest` after the login, and none with a config without `[payments]` | Pass: `payments: `ctl` and `web` may pay, with a limit of L$1000 every 3m, L$1000 left`; one request and its reply; none without the table |
| 284 | `ctl status` | `avatar: Sit Bot` second; `balance` as `rigmoney show` has it; `limit: L$1000` | Pass: `balance: L$1100`, the module's L$1100 |
| 285 | `ctl pay 25 avatar rig.alt`; `ctl pay 25 avatar <Rig Alt's UUID>`; `ctl pay 1 avatar Rig Owner` | Each paid, the answer naming the avatar and the new balance | Pass: `paid L$25 to Rig Alt <7e57...a1>; the balance is L$1075`, then L$1050; the name in two words read as one |
| 286 | `ctl pay 10 object <Tip Jar>` | Paid; the jar says it was paid by `Sit Bot`; the answer names the jar and its owner | Pass: `paid L$10 to Tip Jar <b459...> of Rig Alt <7e57...a1>`; `Tip Jar: paid L$10 by Sit Bot (7e57...b0)` in the log |
| 287 | `ctl pay 120 object <Hat Vendor>`; `ctl pay 250 object <Hat Vendor>` | Refused naming L$100 and L$250; then paid, the vendor saying so | Pass: `... does not take L$120: it offers L$100, L$250 and no other amount`; `paid L$250 to Hat Vendor ... of Rig Owner ...` |
| 288 | `ctl prices` of the vendor and of the jar | The four lines | Pass: `object: Hat Vendor`, `owner: Rig Owner`, `prices: 100, 250`, `other amounts: no`; the jar `prices: 1, 5, 10, 20`, `other amounts: yes` |
| 289 | `ctl scan --pay` | The three objects that take money, flags `scripted,pay`; not the Bench | Pass |
| 290 | `ctl pay 10 object <Bench>`, `ctl prices <Bench>`; an object that does not exist; `pay 10 avatar "Sit Bot"`; `pay 10 avatar "Nobody Here"`; `pay 10 avatar <Tip Jar>` | Refused: no money; not known, with the scan distance; cannot pay itself; no such avatar; no avatar by that UUID, pointing at `pay AMOUNT object UUID` | Pass, each, with nothing paid |
| 291 | `ctl pay 2000 avatar rig.alt` with L$790; `pay 0 ...`, `pay 10.5 ...`, `pay 10 rig.alt`, `pay 10 object "Tip Jar"` | Refused naming L$790; the amount; the two forms; the UUID | Pass |
| 292 | `ctl pay 700 avatar rig.alt` with L$690 left; the same after the renewal time | Refused naming L$690 and the renewal; then paid, and a new period | Pass: refused at 00:23:33 naming 00:25:01; paid at 00:25:03; `limit: L$300 (renews to L$1000 on 2026-11-24T00:28:03Z)` |
| 293 | `ctl quit` and start again before the renewal | The start line and `status` with what was left | Pass: `L$690 (renews to L$1000 on 2026-11-24T00:25:01Z) left` |
| 294 | `rigmoney silent on`; `ctl pay 15 avatar rig.alt` | After 15 s an error saying it was sent and counts as paid; an `unconfirmed` row; L$15 less left | Pass: exit after 15.0 s; `limit: L$675`; the row with an empty balance and counted 15 |
| 295 | `pay.py 50` (Rig Owner pays the bot) | A `received` row with the new balance; `status` shows it without asking | Pass: `received 50 825 0`, `Rig Owner paid you L$50.` |
| 296 | `rigmoney set Sit Bot 5000`; restart with `limit = 100`, `perms = ["web"]`, `whitelist = ["Rig Owner", "<Hat Vendor>", "<Rig Alt>"]`, `blacklist = ["rig.alt"]`, `unlimited_list = ["rig.owner"]` | The start line with L$0 left (L$1025 counted without a renewal); `ctl status` without money lines and `ctl pay` refused naming `ctl`; through `web.py`: `status` with them, `payees`, Rig Alt and its jar refused for the blacklist, L$500 to Rig Owner and L$250 to the vendor paid as unlimited | Pass, each; `payees` printed `?`, `Rig Owner`, `whitelist,unlimited` and Rig Alt's UUID line |
| 297 | `web.py --wait 3 events "cmd:pay:7:avatar:Rig Owner"` | The rows of the file as `money` events, then the payment's, then a status with the new balance | Pass: 12 kept, then `money [..-12] ... paid | 7 | 4238 | 0 ...` and `balance: L$4238` |
| 298 | Prosody running; `perms = ["xmpp"]` and an `[xmpp]` table; `xmpp.py owner "msg:bot.rig.test:status" "msg:bot.rig.test:pay 3 avatar \"Rig Owner\""`; `ctl pay 3 avatar rig.owner` | The status with its money lines; paid over XMPP; refused over `ctl` | Pass |
| 299 | A fresh transactions file; `ctl pay 5 ...`, at once `chmod 444` on the file, `ctl pay 6 ...`, `ctl pay 7 ...`, `chmod 644`, `ctl pay 8 ...` | The first row cannot be written: the next payments refused naming the file; then the waiting row written first and the payment made | Pass: the L$5 row was still waiting for its names when the file became read-only, so L$6 and L$7 were refused; `wrote 1 row(s) that waited`, L$8 paid; the file has the L$5 and L$8 rows |
| 300 | `rigmoney silent on`; `ctl pay 9 ...`; two seconds later `ctl quit` | The `pay` answered as not confirmed, the bot stopped; an `unconfirmed` row in the file | Pass: `... the bot stopped before the grid confirmed it; it counts as paid ...` and the row |

The page, in the built-in browser of the Claude desktop app, with the
first config and `whitelist = ["Rig Owner", "<Rig Alt's UUID>"]`, and
`friend.py make`:

| # | Inject | Expected | Result (2026-11-24) |
|---|---|---|---|
| 301 | Open `/#money` | The Money tab between Inventory and Console; the header with the avatar, the balance and what is left; the friend; `Rig Owner` (by name) and `Rig Alt` under Whitelist; the transactions of the file, newest first, the unconfirmed one saying so | Pass |
| 302 | Choose `Rig Alt`; type `5`, press Enter; "Pay L$5" | The dialog with `Pay L$5 to Rig Alt?` and the UUID, Cancel focused; paid; the amount box emptied; header and list updated without a reload; the renewal in local time | Pass: `paid L$5 to Rig Alt ...; the balance is L$4199`, `Left of the limit L$995`, `(renews to L$1000 on 24 листопада 2026 р. о 02:33)` |
| 303 | Type `Rig Owner` and `2000`; "Pay"; "Pay L$2000" | `As typed.` in the dialog; the refusal for the limit shown; both boxes kept | Pass. A click beside the dialog before that closed it and sent nothing |
| 304 | World: "Scan objects"; "Pay" on the vendor, `L$250`, "Pay the object", confirm; "Pay" on the jar | "Pay" on the three objects that take money only; `L$100`, `L$250` and no other amount; the dialog naming the object and its owner; the answer in the row; the jar's four amounts and "Another amount" with its box | Pass |
| 305 | `talk.py`; IM: open `Rig Owner`; "Pay" | The Money tab with `Rig Owner` as payee by UUID, the amount empty with the cursor in it | Pass |
| 306 | 360 by 740 pixels: World, Money, IM | No tab wider than the screen | Pass: `scrollWidth` 360 each |
| 307 | Restart with `perms = ["ctl"]`; open `/#money`; the console line `pay 5 avatar "Rig Owner"` | Six tabs, World shown, no "Pay" anywhere; the console's refusal naming `web` | Pass |

The rig's OpenSim names an avatar by UUID only after the region has looked
it up by name: after a restart of the bot, `payees` left `Rig Alt`'s UUID
entry out and `pay 1 avatar <Rig Alt's UUID>` was refused as no avatar,
until `profile rig.alt` had found it by name. Second Life's name service
knows every account; the bot reports what the service says.

On Second Life, by the operator, on 2026-11-24 with `--verbose`, in
Porten Hill: an account of the operator's with L$2, `[payments]` with
`limit = 1000`, `limit_renew = "1h"` and `perms = ["ctl", "web"]`, and the
three files under `[logs]`. The tip jar is a scripted object of the other
avatar's that says thanks in an IM when paid.

| # | Inject | Expected | Result (2026-11-24, Second Life) |
|---|---|---|---|
| 308 | Start the bot | The start line; one `MoneyBalanceRequest` after the login, answered | Pass |
| 309 | `ctl pay 1 avatar <the other avatar>` | Paid, confirmed by the grid; a `paid` row | Pass: confirmed in the second it was sent; `paid 1 1 1 5001`, text `You paid AnnaNovykova99 Resident L$1.` |
| 310 | `ctl pay 1 object <the tip jar>` | `RequestPayPrice` answered; paid, confirmed; the jar's script told; a `paid` row with the jar and its owner | Pass: confirmed in the second it was sent; `paid 1 0 1 5008` with the jar's name and UUID and its owner as the party; the jar's IM `Thanks for the L$1 tip!`. The grid's text names the owner, not the object: `You paid AnnaNovykova99 Resident L$1.` |
| 311 | The other avatar pays the bot L$20 | A `received` row with the new balance | Pass: `received 20 20 0 5001`, `AnnaNovykova99 Resident paid you L$20.` |

The verbose log names messages and their sizes only, so the destination
Second Life put into `TransactionInfo` for the payment to the jar was not
read off; the grid's text points at the owner, as on the rig, and the bot
does not compare it. A refused payment was not tried: the bot does not
send one larger than the balance it knows, so the grid never sees an
overdraft, and a refusal for another reason would end the payment as
`unconfirmed` after 15 s. Confirmation works as on the rig, and the
README's wording stands.

The description of a payment, on the rig, with the config of items 301 to
306 and `test-rig/pay.py --as alt --balance --wait 60` running alongside
as `Rig Alt`, which prints what the module tells the payee:

| # | Inject | Expected | Result (2026-11-24, OpenSim 4b95147c48, Linux) |
|---|---|---|---|
| 312 | The page: payee `rig.alt`, `3`, description `for the hat`; "Pay"; "Pay L$3" | `Description: for the hat` in the dialog; paid; the amount and description boxes emptied; the log line naming the description; `Rig Alt` told of it | Pass: `web: pay L$3 to Rig Alt <...>: sent, with the description "for the hat"`; `pay.py` printed `item='for the hat'` in the payee's `TransactionInfo` |
| 313 | `ctl rlv mode on`, `ctl rlv cmd @sendim=n`; `ctl status`; the page; `ctl pay 2 avatar rig.alt -d blocked text` | `pay description: blocked by RLV` last in `status`; the page shows `Payment description is blocked by RLV` in place of the box, without a reload; paid without the description, the answer beginning with the warning | Pass: `warning: Payment description is blocked by RLV` then `paid L$2 to Rig Alt ...`; the log line `sent, without its description, which RLV holds back`; `pay.py` printed `item='Payment'`, the module's word for none |
| 314 | `ctl rlv reset`, `ctl rlv mode off` | The line gone from `status`; the description box back on the page | Pass |
| 315 | After the record's text became the viewer's (task 11.7): `ctl pay 2 avatar rig.alt -d rig check` | The row's text `You paid Rig Alt L$2: rig check` | Pass |

Until task 11.7 the bot's own `paid` rows kept the grid's text alone
(`You paid Rig Alt L$3.`); since then the text is the viewer's, with the
description, as item 315 shows. Second Life: item 316.

On Second Life, by the operator, the same day, as items 308 to 311:

| # | Inject | Expected | Result (2026-11-24, Second Life) |
|---|---|---|---|
| 316 | `ctl pay 3 avatar <the other avatar> -d test payment` | Paid with the description; the log line naming it; the other avatar sees it with the payment | Pass: `sent, with the description "test payment"`, confirmed in a second; the payer's viewer showed `You paid AnnaNovykova99 Resident L$3: test payment.` The grid's text in the reply was `You paid AnnaNovykova99 Resident L$3.`, without the description, so the row of that run (before task 11.7) had only that. The verbose log names messages and sizes only, so whether the reply's `ItemDescription` carried `test payment` was not read off; the bot now composes the text from it, or from what it sent when it does not |

## Groups

On the rig with groups (see [Groups](#groups)), the bot `Sit Bot` with
`[logs]` including `group`, `[payments]` with `limit = 1000` and
`perms = ["ctl", "web"]`, and `[web]`. `Rig Owner` created `Builders` (open,
free) with `group.py`.

| # | Inject | Expected | Result (2026-11-24, rig) |
|---|---|---|---|
| 317 | Start the bot | The list after login in the log; `ctl group list` | Pass: `groups: the grid lists 0 groups of the avatar`; empty answer |
| 318 | `group.py invite Builders` | The invitation waits, with the group's name and the inviter's UUID; `group invitations`, `perms status` | Pass: `invitation from Rig Owner <...aa> into "Builders" <...>: waits; ...accept group <uuid>...`; the line `<uuid> 0 <...aa> Rig Owner Builders`; `group: none` and the `waiting:` line |
| 319 | `ctl accept group builders`; `group list` | Joined; the list | Pass: `joined "Builders" <...>, invited by Rig Owner <...aa>`; Builders `active,notices` (OpenSim made it active) |
| 320 | `ctl group activate Builders`; `ctl group info Builders` | Confirmed with the title; the profile lines | Pass: `... is the active group now, with the title "Member of Builders"`; `founder: Rig Owner`, `fee: none`, `enrollment: open`, `member: yes`, the charter (`members: 1`: the profile kept from the invitation) |
| 321 | `group.py listen`; `ctl group chat Builders hello from the bot`, then `second line` | The bot enters the session; the listener gets both lines; two `chat_out` rows | Pass: the first line reached the listener as `ChatterBoxInvitation`, the second over UDP; `chat_out` rows with `Sit Bot` |
| 322 | `group.py as=alt join` Builders; `as=alt say Builders anyone around?`, then `say hello` | Two `chat` rows of Rig Alt, the first line an event; nothing said back | Pass: both recorded; nothing said |
| 323 | `group.py notice Builders Meeting "Tonight at eight"`; then with `item` | Two `notice` rows, the second naming `Agenda`; nothing accepted | Pass: `group [notice] Builders: Rig Owner, subject "Meeting": Tonight at eight`, then `... attachment "Agenda": See the notecard`; not marked stored |
| 324 | `group.py create Dancers fee=250 open`; `as=alt join` it | `MoneyBalanceReply` type 1004, L$250, balance lower by the fee | Pass: `balance=L$750 description='You paid L$250 to join the group Dancers.'`, `type=1004 source=Rig Alt amount=L$250` |
| 325 | `ctl group join Dancers`; `ctl group join <uuid>`; `--pay 100`; `--pay 300` | By name refused; the fee and `--pay` named; too little refused; the last joins and pays | Pass: `a group is joined by its UUID`; `costs L$250; give --pay 250`; `more than the L$100`; `joined "Dancers" <...>; the fee of L$250 counts as paid, as the grid has not reported it yet`, the report arriving in the same second: a `paid` row `250 750 250 1004 <Dancers>`, `limit: L$750` |
| 326 | `ctl group join <Fishers, L$900> --pay 900`; `<Closed>`; `<Dancers>` | The balance refuses; enrollment refuses; already a member | Pass: `the avatar has L$750, less than L$900`; `takes an invitation`; `already` |
| 327 | `ctl perms autoaccept group "Rig Owner"`; `group.py invite Free` | Accepted by itself, confirmed by the list | Pass: `bot: accepted by itself: invitation from Rig Owner ... into "Free" <...>: confirmed` |
| 328 | `ctl perms revoke group all`; `group.py invite Closed`; `ctl decline group closed` | Waits; declined; none waits | Pass |
| 329 | `group.py eject Builders` | The list without Builders; the log line | Pass: `groups: the avatar is no longer in "Builders" <...>` |
| 330 | `ctl group invite Free "Rig Alt"`; `ctl group chat Nonexistent hi` | Refused for the right to invite; refused naming the group | Pass |
| 331 | `ctl quit`, start again; `group list` | The groups from the grid | Pass: Dancers `active,notices`, Free `notices` |
| 332 | The page at `/#groups` with an invitation waiting, a line `hello <b>bold</b> & co` and a two-line notice in Free | The tab between IM and Inventory, marked; the invitation row; the list with the active one and Builders set apart; Free's chat with the markup as text and the notice set apart with its lines | Pass |
| 333 | Type `hi from the page`, Enter; "Info"; "Reject" on the row; 360 px wide; "Activate" on Dancers | The line as the avatar's own; the info with the title; the row gone and the mark with it; no sideways scroll; Dancers marked active | Pass |

Not on the rig: an invitation with a fee, and the fee rows of the page
(tried against a stand-in server with the page); a join the grid refuses;
the limit refusing a fee (the bot's balance is the one the grid last
reported); the bot inviting someone, as no rig group gives it the right.

### Leaving groups

The same bot and rig, with a simulator started for this run; `Rig Owner`
created `Builders` and `Dancers` (open, free) and `Leavers` (open, free).

| # | Inject | Expected | Result (2026-11-27, rig) |
|---|---|---|---|
| 334 | `group.py as=alt join <Leavers>`; `group.py as=alt dump leave Leavers` | `LeaveGroupReply` with success, then the drop, no active group and an empty list | Pass: in that order (OpenSim had made `Leavers` active on the join); the reply is in `test-rig/captures/groups.txt` |
| 335 | `ctl group join` Builders and Dancers; the page at `/#groups`, Dancers active: "Leave", then Escape; "Leave", then "Cancel"; "Leave" and the dialog's "Leave" | The dialog names the group and its UUID, says that joining again may take an invitation or a fee, and has "Cancel" focused; Escape and "Cancel" send nothing; then the notice of the answer, Dancers set apart as not a member, without "Leave" | Pass: no `group leave` line in the log until the dialog's "Leave", then `control: group leave "Dancers" <...>: sent` and `confirmed` in the same second. The first build showed the group by its UUID once it was left, as the page knew its name only from messages; it now keeps the name from the list |
| 336 | `group.py invite Dancers`; `ctl accept group Dancers` | Joined again, by invitation | Pass: `joined "Dancers" <...>, invited by Rig Owner <...aa>` |
| 337 | The page 360 px wide in the light theme: "Leave" on Builders and the dialog's "Leave"; then the Money tab's form, L$5 to `Rig Alt`, and Escape | The dialog fits without sideways scroll; Builders kept by its name as not a member; the payment dialog with its own title and "Pay L$5", "Cancel" focused, and nothing paid | Pass: page width 360; `Confirm the payment`, `Pay L$5 to Rig Alt?`; no `pay` line in the log |
| 338 | `ctl group join <Builders>` (OpenSim makes it active); `group chat Builders before leaving`; `group leave Builders`; at once `group list` | `left "Builders" <...>`; the list without Builders and with no `active` | Pass. With the first build the list right after the answer still had Builders `active`: OpenSim sends `LeaveGroupReply` before the drop, and the bot now takes a successful reply as the drop, as a viewer does. `listen.py` does not show group tags; the grid's update with no active group (item 334) stands for the tag being gone |
| 339 | `group.py say Builders said after the leave`; `ctl group join <Builders>`; `ctl group chat Builders back again` | No row for the line in `group.tsv`; joined; the session entered anew | Pass: no row; `entering the chat session of "Builders"` a second time, then `in the chat session` |
| 340 | `ctl group leave Build`; `ctl group leave <a UUID of no group>`; `ctl group leave` | Status 1 each | Pass: `no group named "Build"`; `not in the group <uuid>`; `` `group leave` takes a group `` |
| 341 | `ctl rlv mode on`; `ctl rlv cmd @setgroup=n`; `ctl group activate none`; `ctl group leave Dancers` | The activation refused naming `setgroup`; the leave carried out | Pass |
| 342 | `ctl group join <Dancers> && ctl group activate Dancers`, a few seconds after the last group command | The activation finds the group | Pass. Before, `group join` was answered on the `JoinGroupReply`, which OpenSim sends before the new list, and an activation straight after a join (in a second run of item 338) was refused with `no group named "Builders"`; the join is now answered by the list |
| 343 | Three times in a row, with no pause: `ctl group join <Dancers>`; `group activate Dancers`; `group leave Dancers` | Each command finds the group | Fail at first, in the second round: the join was confirmed, then `groups: the avatar is no longer in "Dancers"`, `... is in ... now` and `... no longer in` again within the same second, and the activation and the leave were refused. A leave and a join given within milliseconds of each other make OpenSim send lists and drops that arrive out of order. The bot now keeps to a confirmed join or leave for 5 seconds and then asks for the list again: five rounds in a row with `--verbose` passed, with four late lists and drops held back (`... which the grid confirmed otherwise a moment ago; asking for the list again`), `AgentDataUpdateRequest` sent 5 s after the last leave, and `group list` then with Builders alone and nothing active, as on the grid |

### Ejections on Second Life

From the logs of runs on Second Life in `test/mvf` (2026-11-27): the bot
`MichaelVFox`, a second account the officer of the group `Anna Slavic
rock`, which costs L$1 or nothing to join as the officer set it.

| # | Inject | Expected | Result (2026-11-27, Second Life) |
|---|---|---|---|
| 344 | The officer ejects the bot | The list without the group | Fail: the grid sent the bot nothing but an instant message, `You have been ejected from 'Anna Slavic rock' by AnnaNovykova99 Resident.`, from the officer; no `AgentDropGroup`, no list. The bot held the avatar in the group until an unrelated `group activate` brought a list 11 s later |
| 345 | After 344: `ctl group leave "Anna Slavic rock"`; `ctl group join <uuid>` | Leave and join as for a group the avatar is not in | Fail, with the build before: the alert `Unable to leave group. Ejectee is not in the group`, a `LeaveGroupReply` without success, and `the grid refused to let the avatar leave`; the join refused by the bot, `the avatar is in ... already`. Since, a refused leave or join asks for the list and is answered by it, and `group join` asks first; covered by unit tests, and tried in items 354 to 356 |
| 346 | The bot, in the group, gets a second invitation into it, with a fee of L$1, and accepts it with `--pay 1` (`groups_test.log`) | The grid's refusal reported | The grid refused the join with `Unable to join group. You are already a member of that group.`; the fee was recorded `failed`, and the acceptance was not confirmed after 15 s. Since, the refusal asks for the list, and a list with the group answers the acceptance as `in the group already`, the fee not paid |
| 347 | `ctl group leave`, then 5 s later `ctl group join --pay 1` of the group with its fee (`groups_test4.log`) | Left; joined, paid | Pass: `LeaveGroupReply` with success first, the drop after it found the group gone; the fee `paid` and `spent` rows |
| 348 | The officer invites the bot with a fee of L$1 (`groups_test2.log`) | The invitation waits, with the fee, the group's name and the inviter's UUID | Pass: `invitation from annanovykova99 <77d15740-...> into "Anna Slavic rock" <f4ae23e2-...>, which costs L$1 to join: waits, as joining costs L$1`, with the `--pay` form of the command. Second Life names the inviter by the username, `annanovykova99`, neither `First Last` nor `first.last`; the name lookup found the UUID |
| 349 | After 348: `ctl decline group` | Declined, nothing paid | Pass: `decline group: invitation ... which costs L$1 to join: declined`; no transaction |
| 350 | A first invitation with the fee: `ctl accept group f4ae23e2-... --pay 1` | Joined, the fee paid and recorded | Pass: `JoinGroupReply` and `You have been added to the group.`, the list, `confirmed`, then the report: `fee of L$1 ...: made, balance L$16` and a `paid` row of type 1004 with the group's UUID as `party_uuid` and the text `You paid Anna Slavic rock L$1.` Second Life sent a second, identical `MoneyBalanceReply` for the fee, recorded as a `spent` row of the same L$1 (counted 0, so the limit is right); the same in item 347 and not for the gifts of items 308 to 311. Since, a report whose transaction id is among the last 30 is recorded once, as viewers show it once (unit-tested). The logs do not show the ids; that the repeat carries the first report's id is read from viewers, which suppress repeats by id, and is to be seen at the next paid join on Second Life. On the rig (2026-11-27) `group join <Fishers> --pay 5` still left one `paid` row of L$5, the limit L$5 lower |
| 351 | An invitation without a fee; `ctl accept group f4ae23e2-...` | Waits; joined | Pass: `waits; rslbot ctl accept group <uuid> accepts it`; `confirmed` once the list had the group. Second Life answers an acceptance with a `JoinGroupReply` too, and makes the group active |
| 352 | `ctl group chat "Anna Slavic rock" test message` and the officer's lines, then `jjj` and `ttt` (`groups_test3.log`; again in `groups_test5.log`) | The session entered; `chat_out` and `chat` rows | Pass: `entering` and `in the chat session` within a second; the officer's `test 3` and `ttt` recorded. Alone in the session, Second Life answers a line with `You are the only participant in this IM session...`, recorded as a `chat` line of `Second Life`. In `groups_test5.log` an instant message of 129 bytes arrived in the second after `test message` was sent and was not recorded, which fits the bot dropping its own line delivered back (the debug log does not say so) |
| 353 | The officer sends a notice without an attachment (`groups_test3.log`) | A `notice` row | Pass: `group [notice] Anna Slavic rock: AnnaNovykova99 Resident, subject "test notice ": text text text` |
| 354 | With this change: `ctl group join <uuid>` while in the group (`groups_test5.log`) | The grid asked first; refused as already in | Pass: `asking the grid whether the avatar is still in "Anna Slavic rock"`, `AgentDataUpdateRequest`, then `the avatar is in ... already` |
| 355 | The officer ejects the bot; `ctl group leave "Anna Slavic rock"` | Refused by the grid, the list asked for; succeeds | Pass: `Unable to leave group. Ejectee is not in the group`, `AgentDataUpdateRequest` in the same second, `groups: the avatar is no longer in ...`, `group leave ...: confirmed`, no group active; then a free `group join`, confirmed |
| 356 | The officer ejects the bot again; `ctl group join <uuid>` | The grid asked first; joined | Pass: `asking the grid whether ...`, the list without the group (`no longer in`), `JoinGroupRequest`, `confirmed` within a second; a line said and one received after it (item 352) |


## Script dialogs

Run with the config of `test/groups-rig` (RLV off, the web interface on
`127.0.0.1:8091`), the debug build with `--verbose`, the bot standing five
metres from the two asker boxes of [Permission requests](#permission-requests),
whose script now shows a dialog or a text box on command and says what it
hears on the dialog's channel. The box's lines are read from the bot's own
log of local chat; `listen.py` was not run. Dialog numbers are those of
the run and start at 1 with each start of the bot.

| # | Inject | Expected | Result (2026-11-27, rig) |
|---|---|---|---|
| 357 | `ctl say /78 dialog -7700 Red Green Blue`; `ctl dialog list` | With `--verbose`: `received ScriptDialog`; a log line with the number, the box, its owner and the channel; one line of the list | Pass: `dialog 1 of Asker box <uuid>, owned by Rig Owner <...aa>, on channel -7700: waits; ...dialog answer 1 answers it`; the line `1 waiting buttons <box> -7700 <...aa> avatar Rig Owner Asker box Pick one\nof these`, an empty field, `Red Green Blue`. OpenSim sends the owner's UUID |
| 358 | `ctl dialog answer 1 Green`; again `ctl dialog answer 1 Red` | The box hears `Green`; the second is refused | Pass: `answered dialog 1 of Asker box <uuid> with "Green"`, the box says `heard -7700: Green from Sit Bot`; `dialog 1 was answered`, status 1 |
| 359 | The menu again; `ctl dialog answer 2 "" 2` | The third button | Pass: `with "Blue"`, the box hears `Blue` |
| 360 | The menu again; `ctl dialog answer <box>:-7700 Red` | The dialog of that object and channel | Pass: dialog 3 answered, the box hears `Red` |
| 361 | The menu twice in a row (dialogs 4 and 5, the second with `A B`); `ctl dialog answer 4 Red` | The stale number refused, 5 waits | Pass: `no dialog 4 waits`; the list has 5 only |
| 362 | `ctl dialog answer 5 a`; `... 5 A 1`; `... last "" 2` | Each refused with what is wrong | Pass: `dialog 5 has no button "a"; its buttons are "A", "B"`; `the button at place 1 of dialog 5 is "B", not "A"`; `"2" is not the place of a button: dialog 5 has 2 buttons, counted from 0` |
| 363 | `ctl say /79 textbox -7701`; `ctl dialog answer 6 "" 0`; `ctl dialog answer 6 "open sesame"` | The index refused for a text box; the text heard | Pass: `dialog 6 is a text box and has no buttons`; the second box says `heard -7701: open sesame from Sit Bot` |
| 364 | A text box again; `ctl dialog answer 7 ""` | An empty text is sent | Pass: `with ""`, and the box says `heard -7701:  from Sit Bot` |
| 365 | `ctl dialog ignore 5`; `ctl dialog list`; `ctl dialog list all` | Nothing sent; the list empty; the history with states and what was sent | Pass: `ignored dialog 5 ...`; no text; six lines, 1 to 3 `answered` with `Green`, `Blue`, `Red`, 5 `ignored`, 6 and 7 `answered` as `text` with `open sesame` and nothing. Dialog 4, replaced, is not among them |
| 366 | `ctl rlv mode on`; `ctl rlv cmd @sendchat=n` (the operator's own restriction; no object of the rig can hold one); a dialog on channel 0 and one on -7702; `ctl dialog answer 8 Yes`; `... 8 yes`; `... 9 Yes` | Channel 0 refused naming `sendchat`; the wrong label told first; the other channel answered | Pass: `refused by RLV: sendchat, held by the operator; ...rlv mode override... lets one command through`, status 1, dialog 8 still listed; `dialog 8 has no button "yes"`; dialog 9 answered and heard |
| 367 | `ctl rlv mode override`; `ctl dialog list`; `ctl dialog answer 8 Yes` | The list leaves the override; the answer uses it | Pass: `rlv: override` after the list; the answer sent, then `rlv: on`. The avatar said `Yes` on channel 0 |
| 368 | The page opened on World while three dialogs wait; then the Dialogs tab | The tab's label marked; three rows, the newest on top; the buttons three to a row from the bottom up | Pass: the tabs are World, Local chat, IM, Groups, Dialogs, Inventory, Money, Console, Settings; `Sit` and `Stand` above `<<`, `Back` and `>>`; a text box with its box and Send |
| 369 | `open` typed into a text box; `ctl say /78 dialog -7703 Yes No`; ` sesame` typed on; Enter | The new row appears by itself; the box keeps its text and the cursor; the text is sent | Pass: the row of the new dialog within two seconds; `open sesame` sent, the row gone |
| 370 | The `>>` button of a menu | `dialog answer` with the number, an empty label and the place | Pass: the answer `answered dialog 1 ... with ">>"` shown where answers are, the row gone, the Local chat tab marked by the box's line |
| 371 | With the page's own requests held back for 12 s in the browser: the box sends the menu again, and "Yes" is pressed in the row of the older dialog | The bot's error; nothing answered; then the row of the new dialog | Pass: `no dialog 5 waits` in the row, then, once the list came, the row of dialog 6 and the error where messages are |
| 372 | "Ignore" in a row; "Show answered" ticked | The row gone; the closed dialogs below, set apart, with nothing to press | Pass: `ignored dialog 3 ...`; three closed rows, `>>` marked among the buttons of dialog 1, `open sesame` under the text box, `Ignored: nothing was sent.`; no button, box or link in them |
| 373 | `sendchat` held and a dialog on channel 0: its "Yes" in the page | The error in the row, the dialog still waiting | Pass: `refused by RLV: sendchat, held by the operator; ...` under the row |
| 374 | Three presses at once in one row: two buttons and Ignore | One command | Pass: one `dialog answer 6 "" 1` |
| 375 | The page loaded again, 360 px wide | The checkbox unticked, the label marked for a dialog that waited before; no sideways scroll | Pass |
| 376 | In the browser, the answer of `dialog list all` replaced by one whose object name, owner, text and labels are markup, with twelve buttons, one of 24 characters, at 360 px | Shown as text; four rows of buttons | Pass: no element was made of any of it and no script ran; the long label wraps; the answered dialog's `<b onclick=x>` is marked as sent |
| 377 | Text typed into a text box, the World tab, back | The text and the tick of "Show answered" are kept | Pass |
| 378 | `ctl dialog ignore 7` and `ctl dialog answer 8 "from ctl"` while the tab is shown | The rows gone and the mark off within two seconds | Pass: `No dialog waits.` |

Not run: the line the tab shows while the avatar is not connected.

### Dialogs on Second Life

From the logs of two runs on Second Life by the operator on 2026-12-01,
the debug build with `--verbose`, RLV off, the commands given with
`rslbot ctl`: `test/mvf/test_dlg.log`, the bot `MichaelVFox` standing in
Porten Hill beside a second avatar that wears an OpenCollar collar and
cuffs, and `test/an/test_dlg1.log`, the bot as that second account,
`AnnaNovykova99`, wearing the collar itself. Whether an object heard an
answer is read from what it did next: a line of chat, or its next menu
within the same second. The logs hold no positions; the distance in item
384 and the leaving in item 386 are the operator's word.

| # | Inject | Expected | Result (2026-12-01, Second Life) |
|---|---|---|---|
| 379 | `ctl touch` on an object in the region that another avatar owns (`Slaughter Altar [M]`); `ctl dialog answer 1 OK` | The dialog waits, with the owner; the answer sent | Pass as far as seen: `dialog 1 of Slaughter Altar [M] <uuid>, owned by Mikey Orcenhall <uuid>, on channel -844458113: waits`, then `answered dialog 1 ... with "OK"`. The object did nothing that shows it heard. Second Life sends the owner's UUID, in all 39 dialogs of both runs, and a Resident's name as `AnnaNovykova99 Resident` |
| 380 | `ctl say /1 an menu`, which the other avatar's collar and cuffs both answer; `ctl dialog answer` by number and label through the collar's menus, 21 times | A dialog of each object, each with its number; the objects hear the labels | Pass: dialogs 3 and 4 in the same second, of `Collar` and `Hera Cuffs`, both owned by the wearer; after `Grab`, `Unleash` and `LOCK` the collar said `You grab ...'s leash`, `You unleash ...` and `Access Denied`, and its next menu came within a second of each answer that leads to one. `LOCK` drew `Access Denied` alone and the cuffs' `Close` nothing, as they should; one `Grab` drew nothing: item 386. Each menu of the collar has a channel of its own; the cuffs keep one |
| 381 | The collar's `Set Title`, a text box: `ctl dialog answer 20 test`; twice more with `""` | The text heard, with the index 0 the bot sends; an empty text sent | Pass: `answered dialog 20 ... with "test"` and, for 22 and 25, `with ""`; the collar's next menu in the same second each time. The title itself was not looked at |
| 382 | `ctl dialog answer 23 "☑ Show"` | A label that is not ASCII is matched and heard | Pass: answered, the next menu in the same second |
| 383 | The bot wearing the collar: `ctl touch` on it, two answers, and dialog 3 left waiting in Porten Hill; `ctl tp Azimunga 127 127`; four seconds after arriving, `ctl dialog answer 3 Settings` | The worn object hears the answer in the other region | Pass: `connected, in region "Azimunga"`, `answered dialog 3 of Collar <uuid> with "Settings"`, and dialog 4 of the same UUID in the same second. The simulator that got the answer had not sent the dialog |
| 384 | `ctl touch` on an object in the region that another avatar owns (`Gantry Trapdoors x 6`), two answers, and dialog 8 left waiting; `ctl tp Azimunga 80 127`, about 47 m away and more than 20 m from the object; `ctl dialog answer 8 Utilities` and three answers more | The object hears the answers from there | Pass: `teleport arrived` within the region, then each of the four answers followed by the object's next menu within a second. The object used one channel for all its menus, so each replaced the one before |
| 385 | `ctl dialog ignore 5` and `ctl dialog ignore 12` | Nothing sent | Pass: `ignored dialog 5 of Collar <uuid>` and no `ScriptDialogReply` in the log; the same for 12 |
| 386 | In the first run: the avatar that wears the collar leaves while dialog 15 waits, and comes back half a minute later; `ctl dialog answer 15 Grab` in between | The command succeeds; the collar is not there to hear it | Pass: a `KillObject` at 05:30:53, `answered dialog 15 of Collar <uuid> with "Grab"` at 05:31:00 and neither a line of chat nor a menu after it, where the three `Grab` before each drew both within a second; at 05:31:26 a `KillObject`, two `AvatarAppearance` and some thirty `ObjectUpdate`, and at 05:31:40 the collar answered `/1 an menu` again. That the avatar left is the operator's word; the log shows it only so |

Not tried on Second Life: a text box answered from more than 20 metres or
after a teleport; an answer to an object left behind in another region,
and to one that has moved more than 20 metres within the region since it
showed the dialog; an object of a group; the RLV rule for channel 0; the Dialogs tab. Not determined: what
the grid does with the object's UUID in an answer, as every answer carried
the one the dialog gave (OpenSim ignores it and has the avatar say the
label on the channel, heard in the whole region). Which index a viewer
sends for a text box was read from the viewers' source and is 0, as the
bot sends (`design.md` of `add-script-dialogs`, Open Questions).

## Requests on the page

Run on 2026-12-01 with the debug build and `--verbose`, the config of item
1 plus `socket = true` and a `[web]` table on `127.0.0.1:8765`, the bot
standing in `Target` five metres from the asker boxes of [Permission
requests](#permission-requests), and the page in a browser. `ctl` is
`rslbot ctl` on the run's socket. The second avatar is `Rig Owner`,
through `friend.py`, `listen.py` and `asker.py`, one at a time. Request
numbers are those of the run and start at 1 with each start of the bot.

| # | Inject | Expected | Result (2026-12-01, rig) |
|---|---|---|---|
| 468 | Before the change: `friend.py offer hello there` | The offer is dropped | `ignoring instant message with dialog 38` in the bot's debug output, as the change set out to end |
| 469 | The same with the change; `ctl perms waiting`; `ctl accept friend`; `ctl friends` | The offer waits with its message; the helper sees the acceptance; a friend | Pass: `friendship offer from Rig Owner <...aa>: waits; `rslbot ctl accept friend` accepts it`; the line `2 <time> friend avatar <...aa> Rig Owner` with `hello there` as its eleventh field; `sending AcceptFriendship`; the helper prints `accepted`; `friends` lists `Rig Owner` as `online` |
| 470 | After a restart of the bot with the offer of item 468 never answered | What the grid does with it | OpenSimulator sends the pending offer again at the bot's login, with the text `Will you be my friend?`; it waits as request 1, and the newer offer of item 469 took its place |
| 471 | `friend.py end`; `friend.py offer be my friend`; `ctl decline friend` | The grid is told; no friend; the helper sees what OpenSimulator passes on | Pass: `declined the friendship offer from Rig Owner <...aa>`; the helper prints `declined` (OpenSimulator sends the offering avatar dialog 40, which a viewer does not show); `friends` prints nothing |
| 472 | `friend.py tprequest`; `ctl perms waiting`; `ctl accept tprequest '#3'` | The request waits; accepting by number offers the teleport | Pass: `request of Rig Owner <...aa> to be teleported here: waits; `rslbot ctl accept tprequest` accepts it`; the line of request 3 with `may I come over?`; `offered Rig Owner <...aa> a teleport`; the helper prints `teleport offer: "Join me in Target"` |
| 473 | `ctl perms autoaccept tprequest "Rig Owner"`; `friend.py tprequest` | The bot offers by itself | Pass: the helper prints the offer without a command; nothing waits |
| 474 | `ctl perms revoke tprequest all`; `friend.py tprequest second`; `ctl decline tprequest` | Nothing is sent | Pass: `declined the request of Rig Owner <...aa> to be teleported here`; nothing waits; the helper prints `no teleport offer within a minute` |
| 475 | The page opened on IM with `listen.py 240 offer=3`, `ctl say /78 ask 20` and `ctl say /78 give` done | The labels of IM, Dialogs and Inventory marked; a conversation with `Rig Owner`, who never wrote, first in the list and marked | Pass, all three marks and the `!` on the conversation |
| 476 | The conversation opened | The offer as a line of the conversation with its message, the time, Accept and Decline; "Request teleport" in the title, and no "Add friend" for a friend | Pass: `Rig Owner offers a teleport.`, `Join me, unasked` |
| 477 | "Decline" in that line | `decline tp` with the number; the line stays without buttons | Pass: the notice `declined the teleport offer from Rig Owner <...aa>`; the line says `The offer was declined.`; the mark of the IM label gone. OpenSimulator does not pass the decline on to the offering avatar, so `listen.py` printed nothing |
| 478 | `listen.py 150 im=2,14 offer=8` with the conversation shown | The offer's line between the two messages, by itself | Pass: the declined line of item 477, `hello 2`, the new line with its buttons, `hello 14`, in this order |
| 479 | "Accept" in the new line | The teleport; the line says so | Pass: the notice `arrived in Target`; `The offer was accepted.`, no button; `teleport arrived` in the log |
| 480 | `ctl decline tp '#5'` for a later offer while the page is open | The line says that it no longer waits | Pass: `declined the teleport offer from Rig Owner <...aa>` |
| 481 | `friend.py offer`; the conversation at 360 px wide; "Accept" in the row | A row above the messages with the message, the time and two buttons; "Add friend" beside "Request teleport" while not a friend; no sideways scroll; then a friend in the list without a press of Refresh | Pass: `Offers friendship`, `Will you be my friend?`; the scroll width equals the 360 px; after the press the row is gone, `Rig Owner` is in the friend list as `online` and "Add friend" is gone |
| 482 | `friend.py end`; Refresh of the friend list; `friend.py await`; "Add friend" | `addfriend` with the UUID; the helper accepts; a friend | Pass: the notice `offered <...aa> friendship`; the helper prints `accepted the offer "Will you be my friend?" (ID <the bot's UUID>)`; the log has `<...aa> accepted the avatar's offer of friendship`; the list has `Rig Owner` |
| 483 | `friend.py tprequest may I come over?` with the conversation shown; "Accept" | The request's line by itself, then the offer | Pass: `Rig Owner asks to be teleported to the avatar.` with the message within a few seconds; after the press `The request was accepted.`, and the helper prints `teleport offer: "Join me in Target"` |
| 484 | `listen.py 100`, which answers a request with an offer; "Request teleport" | `requesttp` with the UUID; the bot goes when the offer comes | Pass: the notice `asked <...aa> for a teleport`; `teleport offer from Rig Owner <...aa>: accepted, as requested`, `teleport arrived` |
| 485 | The Dialogs tab with the request of item 475; "Accept" | The row above "No dialog waits." with the number, the box, its owner and what is asked; `accept anim` with the number | Pass: `#1 Asker box`, `owned by Rig Owner`, `The script wants to animate the avatar and to take the avatar's controls.`; the box says `granted: 20` |
| 486 | `ctl say /78 ask 16` twice, the second while the row of the first is shown; `ctl decline anim '#4'` | The newer request in the older's place; the row gone by itself; the script told | Pass: the row of request 4 in place of 3 within seconds; after the decline the row is gone within two seconds and the box says `granted: 0` |
| 487 | The Inventory tab with the offer of item 475; "Decline" | The row above the tree with what is offered, the box and its owner; the item in the Trash | Pass: `script 'Asker script'. (Asker box is located at Target <133, 128, 25.550001>)`, `offered by the object Asker box of Rig Owner`; after the press `ctl inventory -n Trash` lists `Trash/Asker script` |
| 488 | `ctl say /78 give`; `ctl accept inventory` | The item in Scripts | Pass: `Scripts/Asker script` |
| 489 | `asker.py 50 give=4 nobox`; "Decline" in the row above the conversation's messages | The giver is told; the item in the Trash | Pass: the helper prints `answer 6 from Sit Bot`; a second `Trash/Asker script`, and none in Scripts |
| 490 | `asker.py 30 give=4 nobox`; `ctl accept inventory '#8'` | The giver is told; the item in Scripts | Pass: `answer 5 from Sit Bot`; a second `Scripts/Asker script` |
| 491 | In the browser, the answer of `perms waiting` replaced by one with two experience requests (one named `Linden Realms`, one with `?`), a request with four kinds of a group's object, one whose owner has a UUID and no name, one not confirmed, an object named `<b onclick=x>`, a group's inventory offer, and, of one avatar, a teleport offer with the message `<img src=x onerror=alert(1)>`, a notecard and a friendship offer of two lines | Each row as `web-ui` says; markup shown as text | Pass: `The avatar is asked to take part in the experience Linden Realms.` and the UUID for the other; `owned by a group`, `owned by 11111111-...`, `owned by Jane Doe (not confirmed)`; four phrases joined for the four kinds; the highest number on top; a conversation made for the avatar, first in the list, with the notecard's row before the friendship's and the offer's line in the log; no `img` or `b` element was made |
| 492 | With that built list: "Accept" in the line of an offer the bot does not have | The bot's error in the row | Pass: `no request #21 of kind `tp` waits` under the buttons; when the real list came, the error moved to where messages are |

Not run as one press: a row that is no longer current because a newer
request took its place between the page's refresh and the press. Its two
halves were: item 492 for the error in the row, item 486 for the newer row
taking the older's place. An attempt to hold the page's refresh back for
one answer did not hold, as the box's second request made the page ask
twice.

Not covered on this rig: experience requests from a grid (OpenSimulator
has no experiences; item 491 draws their rows, and unit tests cover what
the bot does with one); what Second Life does with the item of a declined
avatar's offer, for which see [Requests on Second
Life](#requests-on-second-life); a friendship offered while the bot was
offline on Second Life; the offering viewer's notice of a declined
teleport offer, which OpenSimulator drops.

### Requests on Second Life

From the log of the operator's run on Second Life on 2026-12-01
(`test/mvf/test.log`), with `--verbose`: the bot as `MichaelVFox` in
`Porten Hill`, the other avatar `AnnaNovykova99` with a viewer. Where the
item was afterwards is the operator's word; the log holds no listing of
the folders that names it.

| # | Inject | Expected | Result (2026-12-01, Second Life) |
|---|---|---|---|
| 493 | The other avatar gives the bot the object `Mars Relay`; `decline inventory` | The giver is told; the item in the Trash | The answer went out and was acknowledged: `inventory offer from AnnaNovykova99 Resident <uuid> (object Mars Relay): waits`, then `inventory: asking for the contents of 1 folder(s)`, `sending ImprovedInstantMessage`, `control: decline inventory: ...: declined`. **The item stayed in Objects.** Second Life does not move a declined item on the answer, whatever folder it names; OpenSimulator does (item 489). This is what the bot's own move to the Trash was added for (item 496) |
| 494 | The other avatar ends the friendship and offers it again, with the bot online; `decline friend` | The grid is told | Pass as far as the log goes: `received TerminateFriendship`, `<uuid> ended the friendship with the avatar`; `friendship offer from AnnaNovykova99 Resident <uuid>: waits`; `sending DeclineFriendship` |
| 495 | The offer again; `accept friend` | A friend | Pass: `sending AcceptFriendship` after the look for the Calling Cards folder, `control: accept friend: ...: accepted`, and an `OnlineNotification` one second later |

After that run the bot was changed to move what an avatar offered to the
Trash itself when the offer is declined, with the messages a viewer
sends. On the rig again, with the debug build and `--verbose`:

| # | Inject | Expected | Result (2026-12-01, rig) |
|---|---|---|---|
| 496 | `asker.py 30 give=4 nobox`; `ctl decline inventory` | The decline, then the move; the item out of Scripts and in the Trash | Pass: `sending ImprovedInstantMessage`, `sending MoveInventoryItem`, `control: decline inventory: inventory offer from Rig Owner <...aa> (script Asker script): declined, and moved to the Trash`; the answer `declined script Asker script from Rig Owner <...aa>, and moved it to the Trash`; Scripts went from three entries to two and the Trash got a third `Asker script`; the helper prints `answer 6 from Sit Bot`. OpenSimulator would have moved the item on the answer alone, so the rig shows that the move is sent and does no harm, not that it is needed |

Not tried on Second Life: the move to the Trash of item 496, which is
what item 493 calls for; a folder declined; where an object's declined
item ends up; a declined teleport offer; a friendship offered while the
bot was offline; an experience request, with its permission bits and the
name the grid gives.

### A touch that says where it lands

`rezprim.py name="Where box" where east=3` rezzes a box whose script says
`Touched face <n> at <u>,<v>.` with what `llDetectedTouchFace` and
`llDetectedTouchST` give it, the point in hundredths, and `Touched
nowhere.` for a click that names no face. Run on 2026-12-01 with the debug
build and `--verbose`, the bot standing a metre from the box; the box's
lines are read from the bot's log of local chat.

| # | Inject | Expected | Result (2026-12-01, rig) |
|---|---|---|---|
| 497 | `ctl touch <box>` | The middle of face 0 | Pass: `Touched face 0 at 50,50.` |
| 498 | `ctl touch <box> --face 2 --at 0.5,0.9`; `ctl touch --at 0.25,0.75 <box>` | The face and the point given, the options before or after the object | Pass: `Touched face 2 at 50,90.`; `Touched face 0 at 25,75.` |
| 499 | `ctl touch <box> --face 12`; `ctl touch <box> --at 0.5` | Status 1 naming the option; nothing sent | Pass: `"12" is not the number of a face: `--face` takes a whole number from 0 to 8`; `"0.5" is not a point on a face: `--at` takes two numbers from 0 to 1, across and up, as in `0.5,0.9``; the box said nothing |

Not shown on the rig: what the box said to a touch of the build before,
which sent no face (that build was not kept); it follows from the message
alone. The other repair of that day, an idle request to the event queue
that the simulator ends by closing the connection or with HTTP 500, cannot
be shown here either: OpenSimulator ends its idle requests with HTTP 502,
which the bot always took for "no events". It is covered by unit tests,
and by the next run in a quiet region on Second Life. From the run that
showed it (`test/mvf/test2.log`, the region `Orca Pointe`): `event queue:
io: Peer disconnected` and `event queue: HTTP 500` 30 seconds apart, and
`session lost: event queue unreachable for 60 s` three times in four
minutes.

The same log has, on Second Life, with `OlgaRiver` as the other avatar: a
friendship offer accepted; a teleport offer declined (`sending
ImprovedInstantMessage`, `control: decline tp: ...: declined`) and one
accepted (`teleport finishing`, `connected, in region "Orca Pointe"`); and
a request to be teleported declined, for which nothing was sent. Five
touches of the `Directory Teleporter` and its child prims, without a face,
brought no `ScriptQuestion` and no dialog: no experience request was seen.

### Experiences on Second Life

From the log of the operator's third run on Second Life on 2026-12-01
(`test/mvf/test3.log`), with the two repairs above: the bot as
`MichaelVFox`, taken to `Orca Pointe` by a landmark another avatar gave
it, and the `Directory Teleporter 1126` there, an object of another
avatar that offers the experience `LunaMare Gadgets`.

| # | Inject | Expected | Result (2026-12-01, Second Life) |
|---|---|---|---|
| 500 | The other avatar gives the bot a landmark; `accept inventory`; `tplm` to it | The item filed; the avatar in the other region | Pass: `inventory offer from AnnaNovykova99 Resident <uuid> (landmark NEXT Nuda Veritas): waits`, `control: accept inventory: ...: accepted`; `teleporting to the landmark "NEXT Nuda Veritas"`, `connected, in region "Orca Pointe"` |
| 501 | `touch <teleporter>`, plainly | With a face in the click, the script asks for its experience; the request waits, named | Pass: `received ScriptQuestion (105 bytes)` in the second of the touch, then `request from Directory Teleporter 1126 <uuid> of Ethan Darkward <uuid> to take part in the experience "LunaMare Gadgets" <7a9502f6-a9dd-11eb-9c2b-0242ac110003>: waits; `rslbot ctl accept experience` accepts it`. The same touch without a face brought nothing in the run before (`test2.log`) |
| 502 | `decline experience` | The script is told that it was granted nothing | Pass: `sending ScriptAnswerYes`, `control: decline experience: ...: declined`; a second touch asked anew, so nothing was remembered against the experience |
| 503 | `touch` again; `accept experience` | The script is granted what it asked for, as the mask came, and goes on | Pass: `sending ScriptAnswerYes`, `control: accept experience: ...: accepted`, and in the same second `TeleportStart`, `teleport progress: sending_landmark` and `TeleportLocal`: the teleporter moved the avatar within the region. A `GenericMessage` (Low 261, 205 bytes) came with it, which the bot does not read |

The owner's name and the experience's name both came within the second,
so the look-ups of `permission-requests`, "Learning who is behind a
request" and "Learning the name of an experience", work on Second Life.
The log does not print the permission bits of the request; that the
script teleported the avatar on the answer shows the echoed mask held the
teleport. The run was too short, a minute in `Orca Pointe`, to show the
event queue's repair: no `event queue:` line and no lost session, where
the run before lost its first after two minutes.

Three more runs of the same evening (`test4.log` to `test6.log`), with
`AnnaNovykova99` as the other avatar; what the other viewer and the
folders showed is the operator's word:

| # | Inject | Expected | Result (2026-12-01, Second Life) |
|---|---|---|---|
| 504 | The other avatar gives the bot the object `Lexi's Dance HUD (FP)`; `decline inventory` | With the bot's own move, the item in the Trash | Pass: `sending ImprovedInstantMessage`, `sending MoveInventoryItem`, `control: decline inventory: ...: declined, and moved to the Trash`; the operator found the item in the Trash. This is what item 493 lacked |
| 505 | The other avatar offers friendship while the bot is offline; the bot logs in | The offer waits | **It did not appear.** The config of the run has no `fetch_offline_im`, so the bot did not ask the grid for what it stored (no `RetrieveInstantMessages` in the log), as `message-log` says it does not. Second Life keeps such an offer with the stored instant messages and does not send it by itself at login, unlike OpenSimulator (item 470). Not tried: the same with `fetch_offline_im = true` |
| 506 | The offer again with the bot online; `accept friend` | A friend | Pass: `friendship offer from AnnaNovykova99 Resident <uuid>: waits`, `sending AcceptFriendship`, `control: accept friend: ...: accepted` |
| 507 | A teleport offer declined (items of `test2.log`): what the offering viewer shows | A notice, or nothing | Nothing is shown to the avatar that offered. The viewer's source has no notice for it either; the answer only tells the grid |

And once more with `fetch_offline_im = true` in the config
(`test7.log`):

| # | Inject | Expected | Result (2026-12-01, Second Life) |
|---|---|---|---|
| 508 | The other avatar offers friendship while the bot is offline; the bot logs in; `accept friend` | The stored offer arrives and waits; the answer by the simulator message with the ID the offer came with makes a friend | Pass: `sending RetrieveInstantMessages` at login; one second later three lines `friendship offer from AnnaNovykova99 Resident <uuid>: waits`, the offers of this run and of the two before it, of which the latest waits; `sending AcceptFriendship`, `control: accept friend: ...: accepted`, and an `OnlineNotification` in the same second. The operator saw the friendship made. So a stored offer can be answered as a live one is, without the service viewers use for it |

Still not tried on Second Life: a quiet region for several minutes; what
the bot's placement does when it holds a place and an experience
teleports the avatar away.


## The workspace of crates

Run after the sources became a workspace of five crates (`split-into-crates`),
to see that the program built from them is the bot it was. The debug build
with its default features, the config of `test/dialogs-rig` with `sit` on a
box of `rezprim.py`, `persist = "cfg"`, the `[xmpp]` table of
[XMPP server (Prosody)](#xmpp-server-prosody) and the web interface on
`127.0.0.1:8091`; the owner's client is `test-rig/xmpp.py`, the page was
driven in a browser.

| # | Inject | Expected | Result (2026-12-01, rig) |
|---|---|---|---|
| 509 | Start the bot | It listens for the page, connects the component, logs in and sits on the box | Pass: `web: listening on http://127.0.0.1:8091/`, `xmpp: component bot.rig.test connected`, `connected, in region "Target"`, `seated on <box>`, `placement: holding Target/128/128/25 <box>`; `ctl status` says `seat: target`, `mode: holding` |
| 510 | `listen.py 22`; `ctl say hello from the bot`; `ctl im "Rig Owner" ping from the bot` | The owner hears the line and gets the IM; its answer is logged | Pass: `listen.py` prints `chat 1 Sit Bot: hello from the bot` and the IM; `im.tsv` has `im_out` and `im	Rig Owner	...	pong: ping from the bot` |
| 511 | `ctl say /78 dialog -7700 Red Green Blue`; `ctl dialog list`; `ctl dialog answer 1 Green` | The dialog waits as number 1 and the box hears the answer | Pass: listed as `1	waiting	buttons`, `answered dialog 1 of Asker box <uuid> with "Green"`, and the box says `heard -7700: Green from Sit Bot`, which is in `chat.tsv` |
| 512 | `ctl xmpp status` | The channels with their addresses | Pass: `connected: yes`, `control`, `local` and `dialogs` on with their `$` addresses, `objects: on local`, `groups: off` |
| 513 | The owner logs in and sends `status` to `$control`, `hello through the gateway` to `$local` and `say /78 dialog -7700 One Two` to `$control` | What it missed arrives, the status is answered, the line is said and the box shows a second dialog | Pass: the stored chat, the IM and both reports of dialog 1 arrive with their delays; `$control` answers `connected: yes ...`; `chat.tsv` has `Sit Bot ... hello through the gateway`; dialog 2 waits |
| 514 | Open the page; its Local chat tab; in the Console `say hello from the page` and `dialog list` | The status and the chat so far; `ok`, the line said, and dialog 2 | Pass: avatar, region, position, seat and mode shown; the three lines of chat so far; the console answers `ok` and lists `2	waiting	buttons ... One	Two`; `chat.tsv` and the bot's log have the line |
| 515 | `kill -INT` the bot while the owner's client is connected | Logged out within seconds, the addresses offline, nothing left behind | Pass: `stop requested; logging out`, `logged out` in the same second; the owner's client gets `unavailable` from `$control`, `$local`, `$dialogs` and `$objects`; the socket file is gone and port 8091 is closed |

A build without the modules, and the library by itself:

| # | Inject | Expected | Result (2026-12-01) |
|---|---|---|---|
| 516 | `cargo build -p russel-bot --no-default-features`; start it with a config that has an `[xmpp]` table, and one that has `[web]` and `[xmpp]` | Refused with status 2, naming the tables and both ways out, before anything is contacted | Pass: `rslbot: xmpp.toml: the config has an `[xmpp]` table, but this rslbot is built without the `xmpp` module: remove the table, or use an rslbot built with `xmpp``, status 2; with both, `` `[web]` and `[xmpp]` tables ... the `web` and `xmpp` modules``, status 2. The login URL of both configs is one nothing listens on |
| 517 | `rslbot ctl --help` of that build and of the default build | The same text | Pass: the 236 lines are identical |
| 518 | `echo secret \| target/debug/examples/hear http://127.0.0.1:9000/ "Sit Bot" 45`, the example of `russel-protocol`, and `talk.py` meanwhile | It logs in, prints the local chat it hears and logs out | Pass: `* in Target`, `Rig Owner: hello from the rig`, `psst`, `HEY`, the line with a tab and a break, `Object: Script running`, `* logged out`, status 0 |
| 519 | `cargo fmt --check`, `cargo clippy --workspace --all-targets`, `cargo test --workspace`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate split-into-crates --strict` | All clean | Pass: 1604 tests in the default build (1582 before the change), 105, 114 and 116 in `russel-bot` without the modules, with the web interface only and with the gateway only |

## Event handlers

Run on 2026-12-05 after autoreply became an event handler
(`add-event-handlers`), with the debug build and a `RUSSELBOT_SOCK` of the
run's own; `ctl` is `rslbot ctl` on that socket. The avatar stands at
128, 128 in `Target`; no seat is configured. The other avatar is
`test-rig/listen.py`, whose `im=T,...` sends the bot `hello <T>` and which
prints an automatic answer (dialog 20) as an `autoresponse` line, and
`test-rig/talk.py` for item 538.

The items of [Autoreplies](#autoreplies) again, with the config of that
section (`persist = "cfg"`, `rlv = true`, `log_im` and the `[autoreply]`
table with a pause of `2m`):

| # | Inject | Expected | Result (2026-12-05, OpenSim feccd9cc53) |
|---|---|---|---|
| 520 | Start the bot; `ctl autoreply status`; `ctl handler list` | The answers of before, and the two handlers the table makes | Pass: `autoreply: on`, the text, `pause: 2m`, `avatars in their pause: 0`; `autoreply im:avatar enabled` and `autoreply:pause sent:im enabled` |
| 521 | Item 179: `listen.py 135 im=3,8,128` | `hello 3` answered as an `autoresponse`, `hello 8` not, `hello 128` answered; `im.tsv` has an `im_auto` row after the first and the third `im` row | Pass, as item 179. The log has `handler autoreply: acting on im:avatar` and `handler autoreply:pause: acting on sent:im` for each answer and nothing for `hello 8` |
| 522 | Item 180: `ctl autoreply refresh`; an IM | The pauses forgotten; the IM answered | Pass: `autoreply: forgot the pause of 1 avatar` (the pause of `hello 128` was still running), and the IM answered |
| 523 | Item 181: `ctl im "Rig Owner" one moment`, then the helper's `pong` and an IM | Neither is answered: the operator's `im` starts the pause through `autoreply:pause` | Pass: `handler autoreply:pause: acting on sent:im` in the second of the `im`; `im.tsv` has `im_out`, the `pong` and the IM, and no `im_auto` |
| 524 | Item 182: `ctl autoreply off`; an IM | `autoreply: off`; not answered | Pass |
| 525 | Item 183: `ctl autoreply on`; `ctl autoreply refresh`; `ctl rlv cmd @recvim=n`; an IM | The RLV viewers' reply as an `autoresponse`; `(blocked by RLV: recvim)` and an `im_auto` row; no handler acts | Pass; the log has no `handler` line for it |
| 526 | Item 184: `ctl rlv cmd @recvim=y,sendim=n`; an IM | Recorded with its text, not answered, and a line that names the avatar, the restriction and its holder | Pass. The line is the handler's now: `handler autoreply: im Rig Owner <uuid> Hello, I'm bot. ... refused: sendim, held by the operator`, where item 184 had `autoreply: not sent to Rig Owner <uuid>: sendim is in force, held by the operator` |
| 527 | Item 185: `ctl rlv cmd @sendim=y`; an IM; `ctl autoreply status` | Answered (the held-back answer started no pause); the status as before | Pass: `autoreply: on`, the text, `pause: 2m`, `avatars in their pause: 1` |

A handler of one's own. The config has `socket = true`, a `[logs]` table
with `im`, and the script `rlv mode on`; `handler greet event im:avatar`;
`handler greet param message type string`; `handler greet param message set
Hello from greet, see you in 30 seconds`; `handler greet filter add
$ev.offline == false`; `handler greet filter add $ev.sender == rig.owner`;
`handler greet pause period 30s`; `handler greet pause key $ev.sender`;
`handler greet action im $ev.sender $params.message`; `handler greet
enable`; `persist cfg cfg`:

| # | Inject | Expected | Result (2026-12-05, OpenSim feccd9cc53) |
|---|---|---|---|
| 528 | Start the bot | A `startup: line N` and a `startup: line N answered` line for each of the ten setting commands, all before `logging in` | Pass: lines 2 to 11, the last `handler greet: enabled`; `persist cfg cfg` after `the avatar is in place` |
| 529 | `ctl handler list`; `ctl handler greet show` | One line; the state, the event, the parameter with its value, two numbered tests, the pause with its key, the rate limit and the action | Pass: `greet im:avatar enabled`; `message (string) = Hello from greet, see you in 30 seconds`, `1. $ev.offline == false`, `2. $ev.sender == rig.owner`, `pause: 30s, key: $ev.sender, running: 0`, `rate limit: 50 in 1m`, `im $ev.sender $params.message` |
| 530 | `listen.py 12 im=2,7` | `hello 2` answered with the parameter's text as an `autoresponse`; `hello 7`, within the pause, not | Pass |
| 531 | `ctl handler greet filter clear` | Refused, status 1, naming `handler greet disable`; the filter unchanged | Pass: ``the handler `greet` is enabled, and its filter can be changed only while it is disabled: `handler greet disable` first`` |
| 532 | `ctl handler greet disable`; `filter remove 2`; `filter add '$ev.sender' != rig.owner`; `enable`; `pause reset`; an IM | `removed test 2: $ev.sender == rig.owner`; `forgot 1 pause`; the IM is not answered and the log has no line for it | Pass |
| 533 | `disable`; `filter remove 2`; `pause period 0`; `rate limit 2`; `enable`; `listen.py 12 im=2,4,6`; `ctl handler list` | Two answers; the third IM disables the handler | Pass: `handler greet: disabled by its rate limit of 2 in 1m; `handler greet enable` switches it on again` in the log, and `greet im:avatar disabled by its rate limit of 2 in 1m` |
| 534 | `listen.py 10`; `ctl im --type autoresponse "Rig Owner" back in an hour` | The helper prints it as an `autoresponse`; an `im_auto` row | Pass: `sent to Rig Owner <uuid>`, `autoresponse Sit Bot ...: back in an hour`, `im_auto` in the IM log |
| 535 | The commands of the README's "Event handlers" as written, in a shell: `ctl handler greet action im '$ev.sender' hello`; `filter add '$ev.sender' != jane.doe`; `pause key '$ev.sender'`; `pause on sent:im '$ev.to'`; `enable`; `show`; `list` | Each answers with what it changed; `pause on` names `greet:pause` | Pass: `handler greet:pause: made, enabled, for sent:im: handler greet pause start $ev.to`; the list has `greet` and `greet:pause`, both enabled. The action was set on the handler the rate limit had disabled |
| 536 | The commands of the README's "Autoreplies": `ctl autoreply message "New autoreply from the bot"`; `autoreply pause 30m`; `handler autoreply disable`; `handler autoreply filter add '$ev.sender' != jane.doe`; `enable`; `show`; `handler autoreply rate limit 500`; `autoreply status` | The first command makes the handler; the status reads it | Pass: `show` has the two tests, `pause: 30m, key: $ev.sender` and `im $ev.sender $params.message`; `rate limit 500 in 1m`; the status `on`, the new text, `pause: 30m` |
| 537 | `ctl handler greet action im $nothing hello`, unquoted, on the enabled handler | Refused, status 1 | Pass, with the error of an enabled handler. On a disabled one the shell's empty word leaves `im hello`, which is refused for the missing avatar (unit-tested) |
| 538 | `talk.py`, with `greet` (action `im $ev.sender hello`) and `autoreply` both enabled | Both answer its IM, in the order they were made, and both pauses start | Pass: `im_auto` rows `hello` and `New autoreply from the bot` after the `im` row; `handler greet:pause` acted once and `handler autoreply:pause` twice, once for each answer |
| 539 | A config whose script is `handler greet event im:avatar`; `handler greet enable` | Exit status 2, naming the line and `action`, and no `logging in` line | Pass: ``rslbot: d.toml: `startup`: line 2: the handler `greet` has no action; `handler greet action COMMAND...` sets one`` |
| 540 | The script of the README's "Event handlers" (nine `handler greet` lines, with `$ev.sender != jane.doe` and a pause of `2h`); `ctl handler list`; `listen.py 10 im=2,5` | The handler is enabled before the login; the first IM is answered, the second not | Pass: 18 `startup:` lines, `greet im:avatar enabled`, one `autoresponse` with `Hello! Jane Doe looks after this bot.` |
| 541 | `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check`, `openspec validate add-event-handlers --strict` | All four pass | Pass |

Not covered on this rig: instant messages of scripts and of the grid
(`im:object`, `im:system`) and stored messages, which the rig cannot
produce; a handler whose action waits for a name lookup; the rate limit of
50 with 51 avatars; an owner's message through the XMPP gateway starting a
pause (all unit-tested). Nothing of this has been tried on Second Life,
and no viewer was at hand to show an answer as automatic.

## Handlers that plug in

Run on 2026-12-06 after the scripted handlers and autoreply became the
first handler behind the handler interface, in the crate `russel-handlers`
(`add-pluggable-handlers`). An operator is to notice nothing of it, so the
items of [Event handlers](#event-handlers), which hold those of
[Autoreplies](#autoreplies), were run again with the debug build and
compared with their recorded results; `ctl` is `rslbot ctl` on the run's
own socket, and the other avatar is `test-rig/listen.py`, or
`test-rig/talk.py` for item 538.

| # | Inject | Expected | Result (2026-12-06, OpenSim feccd9cc53) |
|---|---|---|---|
| 542 | Items 520 to 527, with their config: the `[autoreply]` table with a pause of `2m`, `persist = "cfg"`, `rlv = true` and an IM log | The answers and the operator log lines those items record | Pass, each as recorded: the two handlers the table makes; `hello 3` and `hello 128` answered and `hello 8` not, with `handler autoreply: acting on im:avatar` and `handler autoreply:pause: acting on sent:im` for each answer; `forgot the pause of 1 avatar`; the operator's `im` starts the pause through `autoreply:pause`; `autoreply: off`; the RLV viewers' reply under `recvim` with no `handler` line; `handler autoreply: im Rig Owner <uuid> Hello, I'm bot. ... refused: sendim, held by the operator`; and `avatars in their pause: 1` |
| 543 | Items 528 to 537, with their config and script | The same | Pass, each as recorded: the ten setting commands on lines 2 to 11 before `logging in`; `show` and `list`; one answer within the pause of `30s`; `filter clear` refused on the enabled handler; `removed test 2`, `forgot 1 pause` and no answer; two answers and then `handler greet: disabled by its rate limit of 2 in 1m; ...`; `im --type autoresponse` shown as an `autoresponse`; the README's commands of "Event handlers" and of "Autoreplies" with their answers; the unquoted `$nothing` refused with status 1. `pause reset` says `forgot 0 pauses` when it is run more than 30 seconds after the answer of item 530, as it was the first time through |
| 544 | Item 538: `talk.py`, with `greet` and `autoreply` both enabled | Both answer its IM, in the order they were made, and both pauses start | Pass: `im_auto` rows `hello` and `New autoreply from the bot` after the `im` row. `handler greet:pause` and `handler autoreply:pause` act twice each, once for each of the two answers; item 538 records one for `greet:pause`. See item 548 |
| 545 | Items 539 and 540 | Exit status 2 with the line and `action`, and no login; the README's script enables the handler before the login, and the first IM is answered and the second not | Pass: ``rslbot: d.toml: `startup`: line 2: the handler `greet` has no action; `handler greet action COMMAND...` sets one``, status 2; 18 `startup:` lines, `greet im:avatar enabled`, one `autoresponse` with `Hello! Jane Doe looks after this bot.` |
| 546 | `ctl handler x event state`; `ctl handler list` | Refused with status 1 and the list of the events, `state` not among them; no handler is made | Pass: `` `state` is no event; the events are `im`, `im:avatar`, `im:object`, `im:system`, `sent`, `sent:im` ``, the text `request:tp` gets but for the name; the log has `control: handler refused: ...`; the list is as before |
| 547 | `cargo build -p russel-bot --no-default-features`; start it with a config whose script is `autoreply message Away`; `ctl handler list`; `ctl autoreply status`; `listen.py 8 im=2`; then the default build with the same config | Both builds give the same answers, and the IM is answered with `Away` | Pass, the same from both: `autoreply im:avatar enabled` and `autoreply:pause sent:im enabled`; `autoreply: on`, `message: Away`, `pause: 1h`, `avatars in their pause: 0`; `autoresponse Sit Bot ...: Away`. The build without modules answers `ctl xmpp status` with `there is no XMPP gateway: the config has no `[xmpp]` table` |
| 548 | The build of the commit before this change (`0a59869`) and the new one, each through the same steps: the config of item 528, items 530 and 532, the settings of 533, items 535 and 536, and item 538; what `ctl` and the helper print, and the `handler` lines of the log without their times, compared | Nothing differs | Pass: the two outputs are identical, the six lines of item 538 among them (`greet`, `greet:pause`, `autoreply`, `greet:pause`, `autoreply:pause`, `autoreply:pause`). So `greet:pause` acting twice in item 544 is what the bot did before this change too, and the `once` of item 538 was a slip of that record |
| 549 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-pluggable-handlers --strict` | All pass, and the default build runs the tests of before and the new ones | Pass: 1736 tests in the default build (1704 before the change, 32 new), 94 of them in `russel-handlers`; 106, 115 and 117 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy` |

Not covered on this rig: the `state` event. Nothing an operator can run
subscribes to it yet, so the rig has no way to show that it fires; it is
unit-tested with a handler that records what it is handed and a stand-in
for the avatar's surroundings, and `Session::raw_position` with the
session's own tests. Neither is a handler written in Rust other than the
scripted ones, of which there is none yet, nor `handler` and `autoreply`
through the XMPP gateway and the page's Console, which the tests of
`russel-xmpp` and `russel-web` run with the handlers of `russel-handlers`.
Nothing of this has been tried on Second Life.

## The placement as a handler

Run on 2026-12-06 after the placement became a handler in
`russel-handlers` (`add-placement-handler`): `persist`, `home`, the steps
that bring the avatar back, the config's `persist` setting and the
following of forced RLV movements. An operator is to notice two things
only, a followed forced sit that is tried by the forced command first and
a few lines of the log, so the checklists that are about the placement
were run again with the debug build and compared with their recorded
results. The seat, the bench and the prim in `Home` are fresh boxes of
`rezprim.py`, at 130, 128 and 132, 128 in `Target` and at 130, 128 in
`Home`; the configs have `position = [128.0, 128.0, 25.0]`, and
`[120.0, 120.0, 25.0]` where an item of
[Holding a place](#holding-a-place-persist) says so; `ctl` is `rslbot ctl`
on the run's own socket and `console:` is typed on the OpenSim console,
with `change region root` given first: `kick user` and `teleport user` find
an avatar only in the region the console has selected.

| # | Inject | Expected | Result (2026-12-06, OpenSim feccd9cc53) |
|---|---|---|---|
| 550 | The build of the commit before this change (`7e4a825`) and the new one, each through the same steps: the config of item 1 with `persist = "cfg"` and `socket = true`; `console: kick user Sit Bot bye`; `console: stand user name Sit Bot`; `ctl stand`; `ctl home`; `ctl status`. The two logs without their times, and the two answers, compared | Every line of the old log has its counterpart; the lines of the bot's own steps say `handler:` | Pass. The new log differs in three things: `placement: holding Target/128/128/25 <seat>` comes once before `logging in` and no longer after `config: persist cfg cfg`, which changed nothing; `sitting on <seat>` is `handler: sitting on <seat>`, four times; and `not seated on the target` comes before that line and not after it. `status` is the same but for a centimetre of the position. The README's "Upgrading" has the table |
| 551 | [Failure-injection checklist](#failure-injection-checklist), items 1, 3 to 7, 9 to 13 and 15 | As recorded | Pass, each as recorded: seated in the second of the login; `unseated; sitting again in 5 s`, then 10, 20 and 40 s; after the kick `next login in 10 s` and seated again; after `region restart notice` `kicked: The simulator is going down.` and seated again 10 s later; with the simulator shut down `login failed (network)` and `next login in 10 s`, 20 s, 40 s, and seated on the first login after it was started again; `teleport user ... Home` answered by `handler: teleporting to "Target" at 120, 120, 25` and a sit; `region = "Nowhere"` retried at 10, 20, 40 s with `teleport failed: region "Nowhere" not found; next attempt in ...`; two logins and `giving up: credentials rejected ...`, status 1, no password in the log; `kill -INT` while seated logged out in the same second, and while waiting to retry the bot was gone 0.05 s later; both alerts logged |
| 552 | Item 2: left alone for 30 minutes with `--verbose` | Still seated; no errors; exactly one `AgentRequestSit` | Pass: 31 minutes seated, `seat: target` and `mode: holding` at the end, one `AgentRequestSit`, 1887 agent updates, no resends or dropped packets, no errors; resident memory 13 MB (debug build); `kill -INT` then logged out in the same second |
| 553 | Item 8, as item 68 ran it: `sit` set to a UUID that is no object, `persist = "cfg"` | Three failed sits at growing intervals, then a teleport to the configured position, and no `config: persist` line | Pass: `sit failed: the simulator did not confirm the sit within 15 s; next attempt in 5 s`, then 10 s and 20 s, then `handler: teleporting to "Target" at 120, 120, 25` and `teleport arrived`. The repositioning teleport starts with the third failure and does not wait for the sit's delay, as before |
| 554 | Item 14: `kill -9` of the simulator while the bot is seated | Session loss no later than 60 s after the kill | Pass: `session lost: nothing received from the simulator for 60 s; next login in 10 s`, 60 s after the kill |
| 555 | [Optional region, seat and start](#optional-region-seat-and-start), items 57, 59, 60, 63 and 64 (58, 61 and 62 are superseded by 71 and 72) | As recorded | Pass: `bot ground sit: yes` and `no` after `ctl sit ground` and `ctl stand`; `start: last` and `Target` where the avatar left it, then `start: home` and `Home`; with `sit = "ground"` the helper saw `no`, `yes`, `no`, `yes` over `stand`, `home`, `tp 100 100 25 Home`, `home`, with a teleport to `Target` before the last; the deprecation line for `object` once, and the avatar seated; the three config errors, status 2. With `sit = "ground"` and `persist = "cfg"` the ground sit goes out twice at the start, before and after `config: persist cfg cfg`; the build of `7e4a825` does the same |
| 556 | [Holding a place](#holding-a-place-persist), items 65, 67 to 82 | As recorded | Pass, all of them: `config: persist cur cur` and `Target/129.33/127.6/26.45 <seat>`, the login after the kick at `uri:Target&129&128&26`; with `cfg` the re-sit after 5 s, the login at `uri:Target&120&120&25` and the return from `Home`; with `off` the sit, `the avatar is in place and persist is off`, `mode: manual`, no re-sit, `start: last`, and `home` sitting again; `config: persist cfg cur` and `config: persist cur cfg`; the account alone holding `Target/129.33/127.6/26.45 stand`, teleporting back and logging in there; `sit` without `region` in `Target` and in `Home`, with three failed sits and `handler: teleporting to "Home" at 128, 128, 26.03` there; `mode: manual` and no `config: persist` line after `ctl tp` and `ctl sit`; `ctl persist` in `Home` on the prim and the return there from `Target`; `persist ... ground`, `stand`, `unchanged`; `the avatar is not connected to a region`, status 1, and `persist cfg cfg` before the next login; `home` to the persisted place; `last_cmd last_cmd` printing `Target/110/120/30 <seat>`; the three refusals that name both regions; the four malformed commands, status 1 |
| 557 | Item 66, with `listen.py`; item 83, with `--verbose` | The helper's offset on the prim is the bot's position; one `RequestMultipleObjects` for each time the avatar becomes seated | Pass: the helper saw `-0.7 0.0 0.9` on the prim and the bot says `129.33, 128, 26.45`; 3 of 3 |
| 558 | [RLV](#rlv), items 108 to 117 and 124, with forced movements dropped | As recorded, where restrictions have not changed the item since | Pass: the version replies; `@unsit=force` as `stand`, `placement: manual`, the seat still on the `persist` line, `home` sitting again; the forced sit on the bench with `mode: manual`; `rlv: sit refused: the simulator did not confirm the sit within 15 s` for a UUID that is no object; both forced teleports, `mode: manual`; `tp refused: region "Nowhere" not found`; the detaches of item 116; nothing read while RLV is off; the three `[persist]` tables. Item 111 is as [RLV restrictions](#rlv-restrictions) has made it: `detach=n: set` and `getstatus=5: said "/detach"`, with `nonsense: malformed` |
| 559 | Item 118: `rlv persist follow`; standing in manual mode, `say /77 @sit:<bench>=force`; `status` at once and ten seconds later | The forced sit goes out first: `rlv: ...: as \`sit <bench>\``, `rlv: sitting on <bench>`, then `rlv: following: persist cur <bench>` and `placement: holding Target/<where it stood> <bench>`; seated; `rlv: following: persist cur cur` and `placement: holding Target/<the seat> <bench>`; `mode: holding` | Pass, in that order: `Target/130.81/128/25.94 <bench>`, then `Target/131.33/128/26.45 <bench>` within the second. This is the order the changed `rlv-commands` gives; item 118 records the old one, with the persist first |
| 560 | Items 119 and 120 | As recorded | Pass: manual mode after `stand`, `home` sits on the bench, and after the kick the bot logs in at `uri:Target&131&128&26` and sits on it; `rlv: following: persist cur stand` and `... ground`, `mode: holding` after each |
| 561 | Item 121: `say "/77 @tpto:Home/100/120/30=force"`; `rlv cmd @sit:<bench>=force`; `console: kick user Sit Bot bye` | `placement: holding Home/100/120/30 stand` on arrival; the forced sit is handed to the simulator and fails there, the log names `Target` and `Home` as the reason nothing is held, and nothing changes; the next login is in `Home` | Pass: `rlv: sitting on <bench>`, `rlv: following: persist cur <bench> refused: the object <bench> is in region "Target", but the location is in "Home"; the placement stays as it was`, and 15 s later `rlv: sit refused: the simulator did not confirm the sit within 15 s`; the command exits with status 0 where item 121 records a refusal; `start: uri:Home&100&120&30` |
| 562 | Item 122: `rlv cmd @tpto:Nowhere/1/2/3=force`; then, seated in `Target`, `rlv cmd @tpto:256384/256128/25=force` | Manual mode while the teleport is under way; `rlv: not following: the teleport failed; back to holding as before`; then the place of arrival held with `stand` | Pass: `mode: manual` until the failure, the `Home` placement unchanged; after the second, `placement: holding Target/128/128/26.05 stand` |
| 563 | Item 123: `rlv cmd @sit:<a UUID that is no object>=force`; forty seconds; `home`; `persist cur stand` | The UUID is held at once; the forced sit is tried first and the bot's own after 5 seconds; `home` holds the same and tries again; `persist cur stand` ends it | Pass: `rlv: sitting on <uuid>`, `rlv: following: persist cur <uuid>`, 5 s later `handler: sitting on <uuid>` and `rlv: sit refused: superseded by a newer sit command`, then `sit failed: ...; next attempt in 5 s` and `10 s` |
| 564 | [RLV restrictions](#rlv-restrictions), items 142 to 164 | As recorded | Pass, each as recorded. Of the bot's own steps: `rlv: holding back the teleport to "Target": tploc, held by Relay <uuid>` once, and `no longer holding back ...`, the teleport and the sit after the lift (149); `rlv: the teleport to "Target" goes ahead although tploc, ...: persist override tp` and `rlv: holding back the sit on <seat>: sit, held by Relay <uuid>` (150, 153); the exempt `home` and the teleport held back again the second time (151); `rlv: holding back the stand: unsit, ...` and `rlv: standing up although unsit, ...: persist override sit` (152); the sit held back for want of the seat's distance, `scanning for objects within 32 m`, and released or held back with `(the object is 2.7 m away)` (154, 157, 158). Items 157 and 159: right after a `stand` the avatar is within 1.5 m of the seat, so the `sit` of item 157 was carried out; from 126, 128 it was refused with `(the object is 4.0 m away)` |
| 565 | Item 163 with forced movements followed: in a fresh visit to `Home`, `persist cur stand`; `say /77 @sit:<Home prim>=force` | Looked for first; nothing persisted until the prim is described; then the sit, `persist cur <prim>`, `following: persist cur cur`, `mode: holding` | Pass: `rlv: sit: looking for <prim> first: ...`, `rlv: sitting on <prim>`, `rlv: following: persist cur <prim>`, `placement: holding Home/128/128/26.03 <prim>`, `seated`, `rlv: following: persist cur cur`, `placement: holding Home/129.33/128/26.45 <prim>` |
| 566 | [Startup script](#startup-script), items 209 to 216 | As recorded | Pass: the three answers during the login; `the avatar is in place and persist is off`, `startup: the avatar is in place; carrying out the rest of the startup script`, `placement: manual`, `startup: line 8: persist` and `placement: holding Target/129.32/128/26.44 <seat>`; `persist cfg cfg` by script and by key; `startup: line 3 refused: ...; the startup script stops here: 2 commands after it will not be carried out`, manual mode, RLV on; `the avatar was moved before it was in place; 2 commands ...` and `a placement was persisted before the avatar was in place; 2 commands ...`; `rlv: off` before `logging in` and `config: persist cfg cfg` before `startup: line 2: say hello`; status 2 for the bad script; ten `startup:` lines before the kick and none after it. Item 217 is item 550 here |
| 567 | Script: `handler back event placed`; `handler back action im "Rig Owner" The avatar is back in its place.`; `handler back enable`; `persist cfg cfg`; with `listen.py` running. When seated, `console: stand user name Sit Bot` | The README's handler is made before the login; `Rig Owner` gets the message when the avatar is seated, and again when it is seated again after the unseating | Pass: `back placed enabled`; `handler back: acting on placed` and `autoresponse Sit Bot ...: The avatar is back in its place.` at the first sit and again 5 s after the unseating, twice in all. The script's `persist cfg cfg`, which takes the bot from manual mode back to holding what it held, with the avatar in its place, raises none |
| 568 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-placement-handler --strict` | All pass, and the default build runs the tests of before and the new ones | Pass: 1823 tests in the default build, 1 of them ignored (1736 before the change), 855 in `russel-core` and 249 in `russel-handlers`, where each of the 92 tests that left `russel-core` has one of its name; 106, 115 and 117 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy` |

Two things the rig showed that the unit tests had not, both about a
followed forced teleport and both mended before the rows above were run:

- Between two simulators the session names no region. The bot fired a
  `state` event without a state for that moment, the handler took it for
  a lost session, gave the forced teleport up and went back to what it
  held before. The avatar's state is now the one it had until it has
  entered the next region.
- Right after a teleport inside the region the session still has the
  avatar on the seat it left, with no position for it, and the persist
  that follows took the seat's place. The avatar now stands where it
  arrived until the simulator reports it again.

Not covered on this rig: the 10-second wait for the seated position before
`placed` (OpenSim answers the request about the seat at once), a seat in a
linkset, a region restart that leaves the avatar in a hub, a `moved`,
`teleport` or `placement` event as such (nothing an operator can run
subscribes to them; they are unit-tested with a handler that records what
it is handed), and a bot without the placement handler, which `rslbot`
cannot be started as. Nothing of this has been tried on Second Life.

## Auto-accept as a handler

Run on 2026-12-06 after auto-accept became a handler in `russel-handlers`
(`add-autoaccept-handler`): the `perms` rules, held by the handler
`autoaccept`, which is handed a `request` event for every request that
begins to wait and accepts with an `accept` command. An operator is to
notice the log lines of an auto-accepted request and that such a request
has a number, so the checklists about requests were run again with the
debug build and compared with their recorded results. The seat and the
two asker boxes are those left in `Target` by earlier runs; `Rig Owner`
is the second avatar through `asker.py`, `listen.py`, `friend.py` and
`group.py`; `ctl` is `rslbot ctl` on the run's own socket, and `console:`
is typed on the OpenSim console. Request numbers are those of a run and
start at 1 with each start of the bot.

| # | Inject | Expected | Result (2026-12-06, OpenSim feccd9cc53) |
|---|---|---|---|
| 569 | [Permission requests](#permission-requests), items 125 to 133, with the tables of that section | As recorded, but for the lines of a request the rules accept and of one of several kinds | Pass. `autoaccept: permission request (anim) from Asker box <uuid> of Rig Owner <uuid>: accepted` where the line ended in `accepted by itself` (126, 130 to 133), the same four messages within the second and `granted: 16` from the box; the excepted box's request `waits; \`rslbot ctl accept anim\` accepts it` and is granted on command (127); for `ask 20` the two lines `autoaccept: permission request (anim, controls) ...: controls is not auto-accepted for it` and `permission request (anim, controls) ...: waits; \`rslbot ctl accept anim\` accepts it`, then status 1 for `Nobody`, `granted ...: take controls, trigger animations` and `no request of kind \`anim\` waits` (128); the debit request refused, with nothing waiting (129); every answer of `perms autoaccept` and `perms revoke` letter for letter as recorded, the errors with status 1 (130 to 132); the newer request of a script accepted by the rules and the older one of that script gone (133) |
| 570 | Items 134 to 136 | As recorded | Pass: `autoaccept: inventory offer from the object "Asker box" of Rig Owner <uuid> (script 'Asker script'. ...): accepted` and one more `Scripts/Asker script`; `autoaccept: inventory offer from Rig Owner <uuid> (script Asker script): accepted` and `answer 5 from Sit Bot` from the helper; after `perms revoke inventory all` both boxes' offers wait with their owner's name, status 1 for `Somebody Else`, the second box's offer accepted with `accept inventory "Rig Owner"` and the first's with `accept inventory`. See item 571 for the first run of 134 |
| 571 | Item 134 right after the simulator was started, before `Rig Owner` had logged in | The owner's name looked up, and the offer accepted | The offer waited as `inventory offer from the object "Asker box" of the avatar <uuid> ...: waits`, and the rule `inventory = ["Rig Owner"]` did not match. The simulator answers the name lookup for an avatar that has not logged in since it started with that avatar among the unknown ones (seen with a debug line on the answer: `found=[] missing=[<uuid>]`), and the bot then lets the offer wait without the name, as `permission-requests` says. Once `Rig Owner` had logged in (`asker.py`), the same offer was accepted by the rule in five runs out of five, the name was there on four more offers that waited, and the build of the commit before this change (`99e32f1`) accepted it as well. After a second start of the simulator the offer waited without the name again. Not a matter of this change; item 134 was recorded after `asker.py` had run |
| 572 | Item 137: `listen.py 16 offer=5` with `tp = ["Rig Owner"]`; `status`; `home` | The offer accepted by the rule; the avatar at the helper's place, in manual mode, the seat still on the `persist` line; `home` sits again | Pass: `placement: manual; the avatar stays where commands put it until \`persist\` or \`home\``, `teleport arrived`, then `autoaccept: teleport offer from Rig Owner <uuid>: accepted`, which comes when the teleport has ended; `seat: none`, `mode: manual`; after `home`, `placement: holding ...`, `handler: sitting on <seat>`, `seat: target` and `mode: holding`. The placement handler does not teleport back in between |
| 573 | Items 138 to 141 | As recorded | Pass: `no teleport offer waits` and `there is no teleport offer from Rig Owner`, status 1; the helper's offer `waits`, the avatar seated; status 1 for `Nobody Here`; `arrived in Target`, `mode: manual`; the second `accept tp` refused; `accepttp rig.owner` after `home`; after `console: kick user Sit Bot bye` the bot logs in and sits again, `perms status` shows the rules as the commands left them and no `waiting:` line; after `tp 100 100 25 Home` the script's request is gone, the inventory offer still waits and is accepted from `Home` |
| 574 | The numbers: through items 126 to 133 with `perms waiting` after them; then `rlv mode on`, `rlv cmd @accepttp=add`, the helper's offer, `say /78 ask 4`, `perms waiting` | Every request that began to wait has a number, an auto-accepted one too; one accepted for RLV has none | Pass: of the first ten requests five were accepted by the rules (1, 4, 5, 7 and 10), and the one that still waited after item 133 was number 8; with requests 22 and 23 waiting, the offer accepted for `accepttp` took no number and the next request was 24 |
| 575 | [RLV restrictions](#rlv-restrictions), which that section could not show for want of a holder: with `rlv mode on` and `anim` auto-accepted for everyone, `rlv cmd @acceptpermission=add`; `say /78 ask 4`; `say /78 ask 20`; `perms revoke anim all`; `say /78 ask 20`; `perms status` | The bot grants what `acceptpermission` grants by itself; a request with another kind besides goes to the rules without the granted kind; the rules are what they were | Pass: `permission request (controls) from Asker box <uuid> of Rig Owner <uuid>: accepted for RLV, which holds \`acceptpermission\`` and `granted: 4`, with no `autoaccept:` line; `autoaccept: permission request (anim, controls) ...: accepted` and `granted: 20`; with nothing auto-accepted for `anim` the request `waits; \`rslbot ctl accept anim\` accepts it`, in one line, as one kind is left to the rules; `controls: none ...` in the status |
| 576 | `rlv cmd @denypermission=add`; `say /79 ask 4`; `say /79 ask 16`; `accept controls` for the request of item 575 | Dropped; animations are not its business; the `accept` refused, and the request waits on | Pass: `...: dropped: denypermission, held by the operator`; the `anim` request waits; `refused by RLV: denypermission, held by the operator; ...`, status 1 |
| 577 | `rlv reset`; `rlv cmd @accepttp=add`; the helper's offer; `home`; `rlv cmd @tplure=n`; `perms autoaccept tp all`; the helper's offer; `accept tp` | Accepted for RLV as the bot's own doing, manual mode; under `tplure` dropped, whatever the rule, and nothing waits | Pass: `teleport offer from Rig Owner <uuid>: accepted for RLV, which holds \`accepttp\``, `placement: manual`, `teleport arrived`, `mode: manual`; `teleport offer from Rig Owner <uuid>: dropped: tplure, held by the operator`, `seat: target`, `mode: holding`, and `no teleport offer waits` |
| 578 | [Groups](#groups-1), items 318, 319, 327 and 328, with the groups made again by `group.py create` | As recorded, but for the line of the invitation the rule accepts | Pass: `autoaccept: invitation from Rig Owner <uuid> into "Free" <uuid>: accepted` after `groups: the avatar is in "Free" <uuid> now`, where the line was `bot: accepted by itself: invitation ...: confirmed`, and `Free` in `group list`; with nothing auto-accepted the invitation into `Closed` waits with the `accept group <uuid>` command, `group invitations` lists it, and `decline group closed` leaves none; the invitation into `Builders` waits, `perms status` has `group: none` and the `waiting: group from Rig Owner <uuid>: "Builders" <uuid>` line, and `accept group builders` answers `joined "Builders" <uuid>, invited by Rig Owner <uuid>` |
| 579 | [Requests on the page](#requests-on-the-page), items 469 and 471 to 474, with a `[web]` table on `127.0.0.1:8765` | As recorded, but for the line of item 473 | Pass: the friendship offer waits as request 1 with `hello there` as its eleventh field, `accept friend` and the helper's `accepted`, `Rig Owner` `online` in `friends`; `declined the friendship offer ...` and the helper's `declined`; the request to be teleported waits with `may I come over?`, and `accept tprequest '#3'` answers `offered Rig Owner <uuid> a teleport`, the helper printing `teleport offer: "Join me in Target"`; with `perms autoaccept tprequest "Rig Owner"` the helper gets the offer without a command, the log has `autoaccept: request of Rig Owner <uuid> to be teleported here: accepted` and nothing waits; after the revoke `decline tprequest` and `no teleport offer within a minute` |
| 580 | Items 475 to 477, 485 and 487, the page in a browser: `listen.py 240 offer=3`, `ctl say /78 ask 20` and `ctl say /78 give` done; the conversation; "Decline" in its line; "Accept" in the row of the Dialogs tab; "Decline" in the row of the Inventory tab | As recorded | Pass: the labels of IM, Dialogs and Inventory marked and `Rig Owner` first in the list with `!`; `Rig Owner offers a teleport.`, `Join me, unasked`, Accept and Decline; after the press `The offer was declined.` and the IM mark gone, with `control: decline tp: ...` in the log; `#7 Asker box`, `owned by Rig Owner`, `The script wants to animate the avatar and to take the avatar's controls.`, and after "Accept" `No dialog waits.` and `control: accept anim: ...: accepted`; the offer's row above the tree, and after "Decline" the row gone, `control: decline inventory: ...` in the log and `Asker script` in the Trash |
| 581 | Items 486 and 488 from the socket: `ctl say /78 ask 16` twice; `ctl decline anim '#11'`; `ctl say /78 give`; `ctl accept inventory` | The newer request in the older's place; the script told; the item in Scripts | Pass: one request of the script waits, number 11; `declined the permission request (anim) from Asker box ...`; `accepted script 'Asker script'. ... from the object "Asker box" of Rig Owner <uuid>` |
| 582 | Not seen waiting: the page open, `ctl perms autoaccept anim all`, `ctl say /78 ask 16`, then the Dialogs tab and `ctl perms waiting` | The request is accepted and the page never lists it | Pass: `autoaccept: permission request (anim) ...: accepted`; `No dialog waits.` on the page, and `perms waiting` prints nothing |
| 583 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-autoaccept-handler --strict`; `cargo tree -p russel-core` | All pass; `russel-core` depends on `russel-protocol` alone; the default build runs the tests of before and the new ones | Pass: 1884 tests in the default build, 1 of them ignored (1824 before the change), 855 in `russel-core`, 309 in `russel-handlers` and 90 in `russel-web`; each of the 27 test and helper names that left `russel-core` is in `russel-handlers`; 106, 115 and 117 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy`; `cargo tree -p russel-core` lists `russel-protocol` and no other crate of the workspace |

Not run again: items 468 and 470 (the build before the friendship offers,
and an offer stored while the bot was offline), items 478 to 484 and 489
to 492 of the page (the lines and rows of a conversation, "Add friend",
"Request teleport", and the list built in the browser), which this change
does not touch: the page reads `perms waiting` and sends `accept` and
`decline` as before.

Not covered on this rig: a `request` event as such (nothing an operator
can run subscribes to one; they are unit-tested with a handler that
records what it is handed), a request that a newer one of the same
script replaces before its event has fired, an `accept` of the handler
that fails after its folder was looked for (the inventory service of the
rig always answers), an invitation with a fee (Groups V2 sends none), an
experience request (OpenSimulator has no experiences), an object owned
by a group, a restriction held by an object rather than by the operator
for `accepttp`, `tplure`, `acceptpermission` and `denypermission` (the
relay's script repeats what the bot says on channel 77, which would do
it, and was not attached in this run), and a bot without the auto-accept
handler, which `rslbot` cannot be started as. All of these are
unit-tested. Nothing of this has been tried on Second Life.

## Scripted handlers for requests

Run on 2026-12-06 after the `request` events became events a scripted
handler can be made for (`add-scripted-requests`): the `list` command,
the filter tests `in` and `not in` with `$friends`, and `accept $ev` and
`decline $ev` in an action. An operator is to notice the lines `handler
NAME: <request>: accepted` and `: declined`, and that a request a
handler answered has no line saying that it waits. The debug build, the
seat and the two asker boxes left in `Target` by earlier runs, and
`Rig Owner` as the second avatar through `listen.py`, `friend.py`,
`asker.py` and `group.py`; `ctl` is `rslbot ctl` on the run's own
socket. The friendship of the two accounts was made with `friend.py
make` before the bot was started.

Items 584 to 589 were run with the config of item 1 plus `socket = true`
and this startup script, which is the example of the README's
"Requests" with `Rig Owner` in the place of `Jane Doe`:

```toml
startup = '''
global trusted type set<Avatar>
global trusted add "Rig Owner"
global harmless type set<RequestKind>
global harmless add anim controls
handler tp event request:tp
handler tp filter add $ev.sender in $friends
handler tp action accept $ev
handler tp enable
handler scripts event request:script
handler scripts filter add $ev.permissions in $globals.harmless
handler scripts filter add $ev.sender.person in $globals.trusted
handler scripts action accept $ev
handler scripts enable
handler nofriends event request:friend
handler nofriends action decline $ev
handler nofriends enable
persist cur cfg
'''
```

| # | Inject | Expected | Result (2026-12-06, OpenSim feccd9cc53) |
|---|---|---|---|
| 584 | The start of the bot | The lists and the handlers are made before the login, and the list of friends is there with it | Pass: `control: list trusted: made, of the type Avatar`, `control: list trusted: added 1 value; it holds 1 value`, the same two for `harmless` with `added 2 values`, each handler `enabled`, all before `logging in as Sit Bot`; then `the grid lists 1 friend of the avatar` |
| 585 | A friend's offer: `listen.py 16 offer=5`; `ctl status`; `ctl perms waiting` | The handler `tp` accepts it; the avatar goes, in manual mode; no line that the offer waits | Pass: `handler tp: acting on request:tp`, `placement: manual; ...`, `teleport arrived`, then `handler tp: teleport offer from Rig Owner <uuid>: accepted`, which comes when the teleport has ended; `seat: none`, `mode: manual`; nothing waits. `ctl home` sits again |
| 586 | The rules first: `ctl perms autoaccept tp all`; `listen.py 16 offer=5`; `ctl handler tp show`; `ctl perms revoke tp all`; `ctl home` | The rules accept the offer, and the scripted handler writes no line | Pass: `autoaccept: teleport offer from Rig Owner <uuid>: accepted` and no line of `handler tp`; `handler tp: enabled` with `running: 0` |
| 587 | Harmless permissions: `ctl say /78 ask 16`; `ctl say /78 ask 20`; `ctl say /78 ask 48`; `ctl perms waiting` | Animations, and animations with controls, are accepted through `$ev.permissions in harmless`; a request that adds `attach` waits | Pass: `handler scripts: acting on request:script` and `handler scripts: permission request (anim) from Asker box <uuid> of Rig Owner <uuid>: accepted`, the box saying `granted: 16`; for `ask 20` the line `autoaccept: permission request (anim, controls) ...: anim is not auto-accepted for it` of the rules, which a request of several kinds gets, and then `handler scripts: ... (anim, controls) ...: accepted` and `granted: 20`; for `ask 48` the same line of the rules and `permission request (anim, attach) ...: waits; \`rslbot ctl accept anim\` accepts it`, as request 5 with `anim,attach`. The avatar stays seated, `mode: holding` |
| 588 | A stranger's offer: `friend.py end`; `listen.py 14 offer=4`; `ctl perms waiting` | The bot hears that the friendship ended; `$ev.sender in $friends` does not hold, and the offer waits | Pass: `<uuid> ended the friendship with the avatar`; `teleport offer from Rig Owner <uuid>: waits; \`rslbot ctl accept tp\` accepts it` and no line of `handler tp`; request 6 in `perms waiting` |
| 589 | A friendship offer: `friend.py offer be my friend`; `ctl perms waiting`; `ctl friends` | The handler `nofriends` declines it, and the other viewer is told | Pass: `handler nofriends: acting on request:friend` and `handler nofriends: friendship offer from Rig Owner <uuid>: declined`, with no `control: decline` line; the helper prints `declined`; no friendship offer waits and `friends` prints nothing. See item 590 for the first run |
| 590 | Item 589 with the helper as it was | The helper prints `declined` | The helper printed `no answer within a minute`, while the bot's log had the two lines of item 589. `friend.py offer` read and threw away whatever came in the two seconds after its offer, and a handler's answer comes within the second; with `nofriends` disabled and `ctl decline friend` given 14 seconds after the offer, the same helper printed `declined`. The helper now waits for the answer from the moment it has offered (`offer_friendship(..., settle=0)`), and item 589 was run again with it. Not a matter of the bot |
| 591 | An invitation: `ctl handler clubs event request:group`, `filter add $ev.fee == 0`, `action accept $ev`, `enable`; `group.py create Free open`; `group.py create Dancers fee=250 open`; `group.py invite Free`; `group.py invite Dancers`; `ctl group list` | The free invitation is accepted by the handler; one with a fee would wait | The first passes: `handler clubs: acting on request:group`, `groups: the avatar is in "Free" <uuid> now`, `handler clubs: invitation from Rig Owner <uuid> into "Free" <uuid>: accepted`. The second cannot be shown here: Groups V2 tells the invited avatar that there is no cost whatever the group's fee is (see [Groups](#groups)), so the invitation into `Dancers` had `fee` 0, passed the test and was accepted in the same way |

Items 592 to 596 were run with the same build and no scripted handler:
the config and the two `perms` tables of [Permission
requests](#permission-requests), a `[web]` table on `127.0.0.1:8765`,
and `--verbose`. They are the items of [Auto-accept as a
handler](#auto-accept-as-a-handler), whose results are the ones to
compare with.

| # | Inject | Expected | Result (2026-12-06, OpenSim feccd9cc53) |
|---|---|---|---|
| 592 | Items 569, 570, 572 and 573: items 125 to 141 of [Permission requests](#permission-requests) | As recorded there | Pass, line for line: the `autoaccept:` lines of the requests the rules accept (126, 130 to 135, 137), the two lines for `ask 20` (128), the debit request refused (129), every answer and status of `perms autoaccept` and `perms revoke` (130 to 132, 136), the newer request of a script in the older's place (133), the offers of the two boxes waiting with their owner's name and accepted on command (136), `answer 5 from Sit Bot` (135), the teleport offers (137 to 139), the rules kept and nothing waiting after `kick user Sit Bot bye` (140), and the inventory offer accepted from `Home` (141) |
| 593 | Items 574 to 577: the numbers, and `acceptpermission`, `denypermission`, `accepttp` and `tplure` held by the operator | As recorded | Pass: `accepted for RLV, which holds \`acceptpermission\``, `dropped: denypermission, held by the operator`, `refused by RLV: denypermission, ...` with status 1, `accepted for RLV, which holds \`accepttp\`` with `mode: manual`, `dropped: tplure, held by the operator` with `mode: holding`; requests 26 and 27 began to wait with the offer accepted for `accepttp` and the dropped ones between them and no number left out |
| 594 | Item 578: the invitations into `Builders`, `Free` and `Closed` | As recorded | Pass: the invitation into `Builders` waits and is in `group invitations` and `perms status`, `accept group builders` answers `joined "Builders" <uuid>, invited by Rig Owner <uuid>`; `autoaccept: invitation from Rig Owner <uuid> into "Free" <uuid>: accepted`; `declined the invitation of Rig Owner <uuid> into "Closed" <uuid>` and none waits |
| 595 | Items 579 and 581: the friendship offers and the requests to be teleported from the socket; a script's two requests and its inventory offer | As recorded | Pass: `hello there` on the line of the waiting offer, `accept friend` and the helper's `accepted`, `Rig Owner` `online`; `decline friend` and the helper's `declined`; `accept tprequest '#33'` and the helper's `teleport offer: "Join me in Target"`; with the rule `autoaccept: request of Rig Owner <uuid> to be teleported here: accepted`; `decline tprequest` and `no teleport offer within a minute`; one request of the script waiting, declined by its number; `accepted script 'Asker script'. ...` |
| 596 | Items 580 and 582: the page in the desktop app's browser, with a teleport offer, a script's request for animations and controls, and an object's inventory offer waiting | As recorded | Pass: the labels of IM, Dialogs and Inventory marked; `Rig Owner offers a teleport.`, `Join me, unasked`, Accept and Decline, and after "Decline" `The offer was declined.` and the IM mark gone; `#40 Asker box`, `owned by Rig Owner`, `The script wants to animate the avatar and to take the avatar's controls.`, and after "Accept" `No dialog waits.`; the offer's row above the tree, gone after "Decline", with `Asker script` in the Trash; `control: decline tp`, `control: accept anim` and `control: decline inventory` in the log. With `perms autoaccept anim all` the next request is accepted by the rules, the Dialogs tab says `No dialog waits.` and `perms waiting` prints nothing |
| 597 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-scripted-requests --strict`; `cargo tree -p russel-core` | All pass; `russel-core` depends on `russel-protocol` alone; the default build runs the tests of before and the new ones | Pass: 1991 tests in the default build, 1 of them ignored (1884 before the change), 881 in `russel-core`, 388 in `russel-handlers`, 125 in `russel-bot`, 90 in `russel-web` and 124 in `russel-xmpp`; 107, 116 and 118 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy`; `cargo tree -p russel-core` lists `russel-protocol` and no other crate of the workspace |

Not covered on this rig: an invitation with a fee, which Groups V2 does
not send (item 591), and so that an action pays nothing; `$groups`, for
want of an object owned by a group and of an invitation into a group
the avatar is in already; `$friends` and `$groups` while the bot does
not know them, which takes an event between the login and the grid's
list of groups (see "Lazy kept lists": `session:login` comes there on
this rig, and no stored invitation or notice does); a request of an experience and the `item` of an
inventory offer in a filter; a handler's `accept` held back by a
restriction, such as `unsit` on a seated avatar; two scripted handlers
for one request; a request the
operator answers while an action runs; and the `list` command through
the XMPP control contact and the Console tab. All of these are
unit-tested. Nothing of this has been tried on Second Life.

## Filters: numbers, text and `$me`

Run on 2026-12-06 after the filter got its comparisons of numbers, its
tests on text and `$me` (`add-filter-comparisons`). An operator is to
notice that a test is shown as it was added, that a handler whose test
does not hold writes no line, and the name the bot logs in with in an
answer. The debug build, the avatar standing at 128, 128 in `Target`
with no seat configured, and the `Asker box` of `Rig Owner` left there
by earlier runs; `ctl` is `rslbot ctl` on the run's own socket.

Two helpers were extended for it. `listen.py` takes `text=TEXT`, which
is sent as each instant message of `im=`, and `as=alt`, which logs in as
`Rig Alt`. `asker.py` takes `as=bot`, which rezzes its boxes as `Sit Bot`
while the bot does not run, and `name=NAME`, which names them. `Rig Alt`
was not among the simulator's accounts any more and was made again with
the `create user` line of [Build and start](#build-and-start). Before
the bot was started:

```sh
test-rig/asker.py as=bot 'name=Bot box'    # two boxes of the bot's own, on channels 78 and 79
test-rig/group.py create Free open
test-rig/group.py create Dancers fee=250 open
```

so that one `say /78 ask N` has a box of each owner ask: `Asker box` of
`Rig Owner` and `Bot box` of `Sit Bot`. The config is `login_url`,
`user`, `password`, `region = "Target"`, `position = [128.0, 128.0,
25.0]`, `socket = true`, the three logs, and this startup script:

```toml
startup = '''
global trusted type set<Avatar>
global trusted add "Rig Owner"
handler club event request:group
handler club filter add $ev.fee > 100
handler club action decline $ev
handler club enable
handler help event im:avatar
handler help filter add $ev.text starts "!help"
handler help filter add $ev.sender in $globals.trusted
handler help action im $ev.sender $me.name can: !help
handler help enable
handler mine event request:script
handler mine filter add $ev.sender.person == $me
handler mine action accept $ev
handler mine enable
'''
```

| # | Inject | Expected | Result (2026-12-06, OpenSim feccd9cc53) |
|---|---|---|---|
| 598 | The start of the bot | The list and the three handlers are made and enabled before the login, the tests with `$me` among them | Pass: `control: handler club: test 1: $ev.fee > 100`, `control: handler help: test 1: $ev.text starts !help`, `control: handler mine: test 1: $ev.sender.person == $me` and `enabled` for each of the three, all before `logging in as Sit Bot` |
| 599 | An invitation with a fee and a free one: `group.py invite Dancers`; `group.py invite Free`; `ctl group invitations` | `club` declines the invitation into `Dancers` and leaves the one into `Free` waiting | The second half passes; the first cannot be shown here. Groups V2 tells the invited avatar that there is no cost whatever the group's fee is (item 591), so both invitations had `fee` 0: both wait, `group invitations` lists both with `0`, and `club` writes no line, since `$ev.fee > 100` does not hold for them |
| 600 | The comparison on the amount the grid does give: `ctl handler cheap event request:group`, `filter add '$ev.fee' '<=' 100`, `action decline '$ev'`, `enable`; `ctl decline group <Free>`; `group.py invite Free`; `ctl group invitations` | `cheap` declines the invitation, whose fee is not greater than L$100; `club` still does not | Pass: `handler cheap: test 1: $ev.fee <= 100`; `handler cheap: acting on request:group` and `handler cheap: invitation from Rig Owner <uuid> into "Free" <uuid>: declined`; no line of `club`; the invitation into `Dancers` still waits |
| 601 | The text and the sender: `listen.py 8 im=2 'text=!help me'` | `help` answers `Rig Owner`, who is on the list, with the name the bot logs in with | Pass: `handler help: acting on im:avatar`; the helper prints `autoresponse Sit Bot ...: Sit Bot can: !help`; `im.tsv` has the `im` row and an `im_auto` row with that text |
| 602 | A text that only contains it: `listen.py 8 im=2 'text=please !help'` | Not answered: `!help` is not at its start | Pass: the `im` row, no `handler` line and no answer |
| 603 | Another avatar: `listen.py 8 as=alt im=2 'text=!help'` | Not answered: `Rig Alt` is not on the list | Pass: `im [im] Rig Alt (Rig Alt): !help` and its row in `im.tsv`, no `handler` line and no answer |
| 604 | The bot's own object: `ctl say /78 ask 16`; `ctl perms waiting` | `mine` grants the script in `Bot box`, and the request of the script in `Asker box` waits | Pass: `permission request (anim) from Asker box <uuid> of Rig Owner <uuid>: waits; ...`, then `handler mine: acting on request:script` and `handler mine: permission request (anim) from Bot box <uuid> of Sit Bot <7e57...b0>: accepted`; `Bot box` says `granted: 16`; `perms waiting` has the request of `Asker box` alone, as request 4 |
| 605 | Not the bot itself: `ctl handler help disable`; `ctl handler who event im:avatar`, `filter add '$ev.sender' '!=' '$me'`, `filter add '$ev.text' not starts '!'`, `action im '$ev.sender' '$me.name' is a bot.`, `enable`; `ctl im "Sit Bot" note to self`; `listen.py 10 im=2,5 text=hi`; `listen.py 6 im=2 'text=!where'` | The grid hands the bot its own message, and `who` does not act on it; each `hi` of `Rig Owner` is answered; `!where` is not | Pass: `handler who: test 2: $ev.text not starts !`; `im [im_out] Sit Bot (Sit Bot): note to self` and `im [im] Sit Bot (Sit Bot): note to self` with no `handler` line; `handler who: acting on im:avatar` and `autoresponse Sit Bot ...: Sit Bot is a bot.` for each `hi`; the row of `!where` and nothing else |
| 606 | A session that ends: `ctl handler mine disable`; `ctl handler owned event request:script`, `filter add '$ev.sender.owner' == '$me'`, `action accept '$ev'`, `enable`; `kick user Sit Bot bye` on the console; after the login `ctl say /78 ask 4`; `ctl perms waiting` | The bot logs in again and still knows its avatar: `owned` grants the script in `Bot box` through the owner, and the other waits | Pass: `session lost: kicked: bye ; next login in 10 s`, `login accepted`; `handler owned: permission request (controls) from Bot box <uuid> of Sit Bot <uuid>: accepted` and `granted: 4`; the request of `Asker box` waits as request 6 |
| 607 | What is refused: `ctl handler who disable`; `ctl handler who filter add '$ev.text' contains ''`; `filter add '$ev.text' '<' b` and `enable`; `filter remove 3`, `filter add '$me.online' == true` and `enable`; `filter add '$ev.text' matches 'h.*'`; `ctl handler who show` | Each refused with status 1 and its reason; `show` gives the tests as they were added | Pass: `the right side of \`contains\` is empty, and every text contains the empty text: the test would say nothing`; `test 3 of \`who\`: \`$ev.text\` is a \`string\`, which has no order: \`<\` compares an \`int\`, an \`amount\`, a \`duration\` or a \`time\``; `test 3 of \`who\`: \`$me.online\`: an \`Avatar\` has no field \`online\``; the error of `matches` lists the fourteen operators; `show` has `1. $ev.sender != $me`, `2. $ev.text not starts !` and `3. $me.online == true`, and `who` is disabled |
| 608 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-filter-comparisons --strict` | All pass, and the default build runs the tests of before and the new ones | Pass: 2033 tests in the default build, 1 of them ignored (1991 before the change), 892 in `russel-core`, 419 in `russel-handlers`, 125 in `russel-bot`, 90 in `russel-web` and 124 in `russel-xmpp`; 107, 116 and 118 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy` |

Not covered on this rig: an invitation whose fee is above a limit, which
Groups V2 does not send (item 599), and so the README's handler `club`
declining one; a comparison of two moments, `$ev.sent_at < $ev.time`,
which takes a message stored while the avatar was offline; a comparison
of an `int` or a `duration`, and a parameter of the type `amount` on the
right; `contains`, `ends` and their `not` forms, and an empty value on
the right; `$me.display_name`; `$me` in a pause key; an event that
arrives before the first login, which no session gives; and an object
owned by a group against `$me`. All of these are unit-tested. The two
boxes of `Sit Bot` were deleted on the console after the run (`delete
object name "Bot box"`, and `"Bot box 2"`), since they would make every
request of [Permission requests](#permission-requests) twice. Nothing of
this has been tried on Second Life.

## Handlers for local chat

Run on 2026-12-06 after local chat became an event and an action learnt
to speak (`add-scripted-chat`). An operator is to notice the line of a
handler's chat, which starts with `handler` where their own starts with
`control`, that a handler is quiet for a line RLV hides while the chat
file still has it, and that the avatar's own line comes back and fires
nothing. The debug build, the avatar standing at 128, 128 in `Target`
with no seat configured; `ctl` is `rslbot ctl` on the run's own socket.
Left there by earlier runs and used here: the `Asker box` of `Rig Owner`
(channel 78), the `Relay box` of `Sit Bot`, and the `Relay` of `RLV
gear`, which the avatar wore on its chest when it logged in. `say /77 X`
makes both relays say `X` to the bot, so each becomes a holder of what
is said.

One helper was extended for it. `listen.py` takes `say=T,...`, which
says `hello <T>`, or the text of `text=`, in local chat on channel 0,
`T` seconds after it starts to listen; with `as=alt` it is `Rig Alt`
(`7e570000-0000-4000-8000-0000000000a1`) who speaks. The text goes out
as it is, so `/78 ask 1` is a line on channel 0, where a viewer's chat
bar would say `ask 1` on channel 78. The config is `login_url`, `user`,
`password`, `region = "Target"`, `position = [128.0, 128.0, 25.0]`,
`socket = true`, the chat and the IM log, and this startup script:

```toml
startup = '''
rlv mode on
handler ping event chat:say
handler ping filter add $ev.text contains "!ping"
handler ping action say you said !ping
handler ping enable
handler box event chat:say
handler box filter add $ev.text == "!box"
handler box action say /78 im pong $ev.sender.name
handler box enable
handler count event sent:chat
handler count filter add $ev.by == operator
handler count action handler count pause reset
handler count enable
handler parrot event chat:say
handler parrot filter add $ev.text starts "/78"
handler parrot action say $ev.text
handler parrot enable
'''
```

| # | Inject | Expected | Result (2026-12-06, OpenSim feccd9cc53) |
|---|---|---|---|
| 609 | The start of the bot | The four handlers are made and enabled before the login, the three that speak among them | Pass: `control: handler ping: action: say you said !ping`, `control: handler box: action: say /78 im pong $ev.sender.name`, `control: handler parrot: action: say $ev.text` and `enabled` for each of the four, all before `logging in as Sit Bot` |
| 610 | A line of another avatar, with a test on its text: `listen.py 12 as=alt say=3 'text=!ping'` | `ping` answers in chat, and the line of its chat is the handler's | Pass: `handler ping: acting on chat:say` and `handler: said on channel 0: you said !ping`; the helper prints `chat 1 Sit Bot: you said !ping`; `chat.tsv` has a `say` row of `Rig Alt` with `!ping` and one of `Sit Bot` with the answer |
| 611 | The answer of item 610, which contains `!ping` too, comes back from the simulator | The bot records it and `ping` does not act a second time | Pass: `chat [say] Sit Bot (Sit Bot): you said !ping` after the two lines of item 610, and no `handler` line after it |
| 612 | An answer on a channel a script listens to: `listen.py 10 as=alt say=3 'text=!box'` | `box` says `im pong Rig Alt` on channel 78, and the `Asker box` does what it is told | Pass: `handler box: acting on chat:say` and `handler: said on channel 78: im pong Rig Alt`; a second later `im [object] Asker box <uuid>: pong Rig Alt`, with its `object` row in `im.tsv`; the helper hears nothing of it, and `chat.tsv` has only the `!box` of `Rig Alt` |
| 613 | The operator's chat as an event: `ctl say hello there`; `ctl say /5 open`; `ctl shout over here` | `count` acts on each, and it did not act on the lines of items 610 and 612, which a handler said | Pass: `handler count: acting on sent:chat` after each of `control: said on channel 0: hello there`, `control: said on channel 5: open` and `control: shouted on channel 0: over here`, and none before; both relays say `heard on 5: open` |
| 614 | Chat hidden by a worn object: `ctl say /77 @recvchat=n`; `ctl rlv status`; `listen.py 10 as=alt say=3 'text=!ping'` | The worn `Relay` and the `Relay box` each hold `recvchat`, listed as a restriction with an effect; `ping` is quiet; the chat file has the line | Pass: `rlv: Relay <uuid>: recvchat=n: set` and the same for `Relay box`; `restrictions: 2` with `Relay <uuid>: recvchat` and `Relay box <uuid>: recvchat`, neither marked `(no effect)`; `chat [say] Rig Alt (Rig Alt): !ping` and its row in `chat.tsv`, no `handler` line, and the helper hears no answer. The two `@recvchat=n` lines are in `chat.tsv` as kind `owner` |
| 615 | An exception: `ctl say "/77 @recvchat:<alt>=add"`; `listen.py 10 as=alt say=3 'text=!ping'`; then `Rig Owner`, who is not excepted: `listen.py 10 say=3 'text=!ping'` | `ping` answers `Rig Alt` again and not `Rig Owner`; both lines are recorded | Pass: `recvchat:7e57...a1=add: set` for both relays; `handler ping: acting on chat:say`, `handler: said on channel 0: you said !ping` and `chat 1 Sit Bot: you said !ping` for `Rig Alt`; for `Rig Owner` only `chat [say] Rig Owner: !ping` and its row |
| 616 | An emote under `recvchat`: `listen.py 10 say=3 'text=/me asks for a !ping'` | `recvchat` does not hide an emote: `ping` answers `Rig Owner` | Pass: `handler ping: acting on chat:say`, `handler: said on channel 0: you said !ping`, and the helper prints `chat 1 Sit Bot: you said !ping` |
| 617 | A value that looks like a channel: `ctl perms waiting`; `listen.py 10 as=alt say=3 'text=/78 ask 1'`; `ctl perms waiting`; then, for the difference, `ctl say /78 ask 16` | `parrot` says `/78 ask 1` on channel 0 and no box asks for anything; its own line, which starts with `/78` too, fires it no second time; the operator's `say /78 ask 16` does make the box ask | Pass: `handler parrot: acting on chat:say`, `handler: said on channel 0: /78 ask 1`, `chat 1 Sit Bot: /78 ask 1` at the helper, and `chat [say] Sit Bot (Sit Bot): /78 ask 1` with no `handler` line after it; `perms waiting` prints nothing before and after. Then `control: said on channel 78: ask 16` and `permission request (anim) from Asker box <uuid> of Rig Owner <uuid>: waits; ...` |
| 618 | An action held back by RLV: `ctl say /77 @sendchat=n`; `listen.py 10 as=alt say=3 'text=!ping'` | `ping` acts, its line is refused with the restriction and its holder, and nothing is said | Pass: `handler ping: acting on chat:say` and `handler ping: say you said !ping refused: sendchat, held by Relay <uuid>`; the helper hears no answer, and `chat.tsv` has only the `!ping` |
| 619 | What is refused: `ctl handler door event chat:say`; `ctl handler door action say //again`; `action say /5`; `action say`; `ctl handler echo event sent:chat`, `action say again`, `enable`; `ctl handler echo event group:chat`; then `ctl handler door action say /5 open '$ev.sender.name'` and `show` | Each refused with status 1 and its reason; `show` gives the action as it was written | Pass: `\`//\` stands for the channel the operator's \`say\` used last, which an action neither uses nor changes: write the channel out, as in \`say /5 ...\``; `there is no text to say after \`/5\`: \`say /5 WORD...\``; `\`say\` takes a message: \`say WORD...\``; `the action of \`echo\`: \`say again\`: a handler for \`sent\` says nothing: what it said would fire it, or another handler for \`sent\`, again`; `\`group:chat\` is no event; the events are ...` with `chat`, its seven and `sent:chat` among them; `show` ends in `action:` and `say /5 open $ev.sender.name` |
| 620 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-scripted-chat --strict` | All pass, and the default build runs the tests of before and the new ones | Pass: 2088 tests in the default build, 1 of them ignored (2033 before the change), 919 in `russel-core`, 447 in `russel-handlers`, 125 in `russel-bot`, 90 in `russel-web` and 124 in `russel-xmpp`; 107, 116 and 118 in `russel-bot` without the modules, with the web interface only and with the gateway only, and 125 with either feature beside the defaults; no warning of `clippy` |

Not covered on this rig: a handler for a whisper, a shout, `chat:region`,
`chat:direct` and `chat:debug`, and one for `chat:owner`, though the
relays' `@` lines were recorded under that kind; an object's chat hidden
by `recvchat`; `recvchatfrom`, `recvemote`, `recvemotefrom` and the
`_sec` forms; a line RLV redirects, as the `sent:chat` events of its
channels; a line too long; a handler for the family `sent` that reads
`$ev.to`; an object deeded to a group as the speaker; a display name in
a line; and two speakers that answer each other until the rate limit
ends it. All of these are unit-tested. After the run `ctl say /77
@clear` lifted what the relays held (`restrictions: none`) and `ctl
decline anim` the request of item 617; the run rezzed nothing, and the
`Relay` is still worn. Nothing of this has been tried on Second Life.

## Handlers for group chat

Run on 2026-12-06 after group chat and notices became events and an
action learnt to speak in a group (`add-scripted-group-chat`). An
operator is to notice that a handler's line in a group has no `control:`
line and is in the group file as `chat_out` like their own, that a
handler is quiet for a line RLV blocks while a notice still reaches it,
and that the avatar's own line, which OpenSim delivers back, fires
nothing. The debug build, the avatar standing at 128, 128 in `Target`
with no seat configured; `ctl` is `rslbot ctl` on the run's own socket.
The simulator was started for this run, so `Rig Owner` made `Builders`
anew (`group.py create Builders open`), and the bot joined it with `ctl
group join <uuid>` (`control: group join "Builders" <uuid>: confirmed`).
Left there by earlier runs and used here: the `Relay box` of `Sit Bot`
and the `Relay` of `RLV gear`, which the avatar wore on its chest when it
logged in. `say /77 X` makes both relays say `X` to the bot, so each
becomes a holder of what is said.

No helper was changed for it: `group.py say`, `notice`, `listen` and
`eject` as `Rig Owner`, and `listen.py as=alt` for a line of local chat
and an instant message of `Rig Alt`. The config is `login_url`, `user`,
`password`, `region = "Target"`, `position = [128.0, 128.0, 25.0]`,
`socket = true`, the chat, the IM and the group log, and this startup
script:

```toml
startup = '''
rlv mode on
handler help event group:chat
handler help filter add $ev.text contains "!help"
handler help action group chat $ev.group I answer !help
handler help enable
handler notices event group:notice
handler notices filter add $ev.offline == false
handler notices action im "Rig Owner" $ev.group.name has a notice: $ev.subject
handler notices enable
handler count event sent:group
handler count filter add $ev.by == operator
handler count action handler count pause reset
handler count enable
handler door event chat:say
handler door filter add $ev.text == "!group"
handler door action group chat Builders somebody asked for the group
handler door enable
'''
```

| # | Inject | Expected | Result (2026-12-06, OpenSim feccd9cc53) |
|---|---|---|---|
| 621 | The start of the bot | The four handlers are made and enabled before the login, the two that speak in a group among them | Pass: `control: handler help: action: group chat $ev.group I answer !help`, `control: handler door: action: group chat Builders somebody asked for the group` and `enabled` for each of the four, all before `logging in as Sit Bot` |
| 622 | A line in a group nobody has spoken in since the login, with the group written out: `group.py listen 22`; `listen.py 10 as=alt say=3 'text=!group'` | `door` acts, the bot enters the session, and the line is said once the grid has let the avatar in | Pass: `handler door: acting on chat:say`, `groups: entering the chat session of "Builders" <uuid>`, a second later `groups: in the chat session of "Builders" <uuid>` and `group [chat_out] Builders: Sit Bot (Sit Bot): somebody asked for the group`; the listener prints `group chat Builders: Sit Bot: somebody asked for the group (first line, as an event)`; no `control:` line for it |
| 623 | A line of another avatar in the group, with a test on its text: `group.py wait=8 say Builders '!help'` | `help` answers in the group | Pass: `handler help: acting on group:chat`, `group [chat] Builders: Rig Owner (Rig Owner): !help` and `group [chat_out] Builders: Sit Bot (Sit Bot): I answer !help`; the helper prints `group chat Builders: Sit Bot: I answer !help`; `group.tsv` has the `chat` row of `Rig Owner` and the `chat_out` row of `Sit Bot` |
| 624 | The answer of item 623, which contains `!help` too. OpenSim delivers a line back to who said it: the helper prints its own `group chat Builders: Rig Owner: !help` | `help` does not act a second time, and the answer is recorded once | Pass: no `handler` line after the answer, and one `chat_out` row for it |
| 625 | A notice: `group.py wait=8 notice Builders Meeting "Tonight at eight"` | `notices` sends `Rig Owner` an instant message with the subject | Pass: `handler notices: acting on group:notice`, `group [notice] Builders: Rig Owner, subject "Meeting": Tonight at eight` and `im [im_auto] Rig Owner (Rig Owner): Builders has a notice: Meeting`; the helper prints `im 20 from Sit Bot <uuid>: Builders has a notice: Meeting`; OpenSim marks the notice as stored, and the bot takes it for a live one |
| 626 | A notice with an item: `group.py wait=8 notice Builders Agenda "See the notecard" item` | The same, and the group file names the attachment; nothing is taken | Pass: `group [notice] Builders: Rig Owner, subject "Agenda", attachment "Agenda": See the notecard`, `im [im_auto] ...: Builders has a notice: Agenda`, and the `notice` row with `Agenda` in both columns |
| 627 | The operator's line as an event: `ctl group chat Builders hello from the operator`; `ctl group chat Builders second line` | `count` acts on each, and it did not act on the lines of items 622 and 623, which a handler said | Pass: `control: group chat in "Builders" <uuid>: sent` and `handler count: acting on sent:group` for each, and no line of `count` before |
| 628 | A line blocked by a worn object: `ctl say /77 @recvim=n`; `ctl rlv status`; `group.py wait=6 say Builders '!help'` | The worn `Relay` and the `Relay box` each hold `recvim`; `help` is quiet; the group file has the line without its text | Pass: `restrictions: 2` with `Relay <uuid>: recvim` and `Relay box <uuid>: recvim`; `group [chat] Builders: Rig Owner (Rig Owner): (blocked by RLV: recvim)` and its row, no `handler` line, and the helper hears no answer |
| 629 | A notice under `recvim`: `group.py wait=6 notice Builders Blocked "Not for RLV"` | A notice is never blocked: `notices` acts | Pass: `handler notices: acting on group:notice` and `im 20 from Sit Bot <uuid>: Builders has a notice: Blocked` at the helper |
| 630 | An exception for the group: `ctl say "/77 @recvim:<group>=add"`; `group.py wait=6 say Builders '!help'` | `help` answers again | Pass: `recvim:<group>=add: set` for both relays; `handler help: acting on group:chat` and `group chat Builders: Sit Bot: I answer !help` at the helper |
| 631 | An action held back by RLV: `ctl say /77 @sendim=n`; `group.py wait=6 say Builders '!help'` | `help` acts, its line is refused with the restriction and its holder, and nothing is said | Pass: `handler help: acting on group:chat` and `handler help: group chat Builders <uuid> I answer !help refused: nothing said in "Builders" <uuid>: sendim, held by Relay <uuid>`; the helper hears no answer, and `group.tsv` has only the `!help`. `ctl say /77 @clear` then lifted three restrictions from each relay |
| 632 | What is refused: `ctl handler echo event sent:group`, `action group chat '$ev.to' again`, `enable`; `ctl handler club event group:chat`, `action group leave '$ev.group'`; `action group chat '$ev.group'`; `action group chat '$ev.sender' hello`, `enable`; `ctl handler old event sent`, `action handler old pause reset`, `pause key '$ev.to'`, `enable`; `ctl handler x event money:received` | Each refused with status 1 and its reason | Pass: `the action of \`echo\`: \`group chat $ev.to again\`: a handler for \`sent\` says nothing: what it said would fire it, or another handler for \`sent\`, again`; `\`group leave\` is no command for an action; an action may use \`im\`, \`say\`, \`shout\` and \`whisper\`, \`group chat\`, ...`; `\`group chat\` takes a group and a message: \`group chat GROUP MESSAGE...\``; `the action of \`club\`: \`group chat $ev.sender hello\`: \`$ev.sender\` is an \`Avatar\`, and a \`Group\` is asked for there`; `the pause key of \`old\`: \`$ev.to\` is an \`Avatar \| Group\`, which cannot be a value of a pause key`; `\`money:received\` is no event; the events are ...` with `group`, `group:chat`, `group:notice` and `sent:group` among them |
| 633 | Values in the line, in a handler made while the bot runs: `ctl handler tell event im:avatar`; `ctl handler tell action group chat Builders '$ev.sender.name' wrote: '$ev.text'`; `show`; `enable`; `group.py listen 16`; `listen.py 8 as=alt im=2 'text=hi there'` | `show` gives the action as it was written; the avatar says who wrote and what | Pass: `show` ends in `action:` and `group chat Builders $ev.sender.name wrote: $ev.text`; `handler tell: acting on im:avatar` and `group [chat_out] Builders: Sit Bot (Sit Bot): Rig Alt wrote: hi there`; the listener prints `group chat Builders: Sit Bot: Rig Alt wrote: hi there` |
| 634 | The first answer after a login: `ctl quit`, start the bot again; `group.py wait=8 say Builders 'is !help there?'` | The grid offers the session with its first line; `help` answers in it without entering it first | Pass: `groups: the grid lists 1 group of the avatar; the active group is "Builders" <uuid>`; then `handler help: acting on group:chat` and `group [chat_out] ...: I answer !help`, with no `entering the chat session` line; the helper prints `group chat Builders: Sit Bot: I answer !help` |
| 635 | A group the avatar has left: `group.py wait=4 eject Builders`; `listen.py 8 as=alt say=2 'text=!group'` | `door` acts, its line is refused naming the group, and nothing is said | Pass: `groups: the avatar is no longer in "Builders" <uuid>`; `handler door: acting on chat:say` and `handler door: group chat Builders somebody asked for the group refused: the avatar is in no group named "Builders"` |
| 636 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-scripted-group-chat --strict` | All pass, and the default build runs the tests of before and the new ones | Pass: 2143 tests in the default build, 1 of them ignored (2088 before the change), 949 in `russel-core`, 472 in `russel-handlers`, 125 in `russel-bot`, 90 in `russel-web` and 124 in `russel-xmpp`; 107, 116 and 118 in `russel-bot` without the modules, with the web interface only and with the gateway only, and 125 with either feature beside the defaults; no warning of `clippy` |

After the run `group.tsv` had 15 rows: 5 of kind `chat`, one of them
blocked, 7 `chat_out` and 3 `notice`, one row for each line and notice
above and none twice.

Not covered on this rig: a notice the grid stored while the avatar was
offline, as OpenSim marks every notice as stored and the bot tells them
apart by their age; a notice that does not give its sender's UUID, and
one of a group the bot does not list; a line of a conference; a session
the grid refuses or does not open within 10 seconds; a line that waits
behind another firing of its handler; the owner's line through the XMPP
gateway and the page's as `sent:group` events; `recvimfrom`, `sendimto`
and the `_sec` forms; a display name in a line; a handler for the family
`sent` that narrows `$ev.to`; and two bots in one group that answer each
other until the rate limit ends it. All of these are unit-tested, the
stored notice and the refused session through a bot on a stand-in for
the simulator. After the run nothing was held (`restrictions: none`),
the run rezzed nothing, the `Relay` is still worn, and `Sit Bot` is no
longer in `Builders`, which is gone with the simulator. Nothing of this
has been tried on Second Life.

## Handlers for money

Run on 2026-12-06 after the avatar's transactions became events
(`add-scripted-money`). An operator is to notice that a handler acts on
a payment before the transaction's line, which waits for the names, is
written; that the operator's `pay` is answered before a handler acts on
it; that a payment the grid never confirms fires `money:unconfirmed`
when the wait ends; and that `status`, the balance asked for at the
login and the rows of the transactions file read back at a restart fire
nothing. The debug build, the avatar standing at 128, 128 in `Target`;
`ctl` is `rslbot ctl` on the run's own socket. The `OpenSim.ini` of the
rig had lost `economymodule = RigMoneyModule` under `[Economy]` and got
it back by hand, as [Payments](#payments) says; the start log then had
`[RIG MONEY]: enabled; every avatar starts with L$1000`. `payee.py`
rezzed the `Payee box` of `Rig Owner` for the run, and it was deleted on
the console after it.

The config is `login_url`, `user`, `password`, `region = "Target"`,
`position = [128.0, 128.0, 25.0]`, `socket = true`, the transactions,
chat and IM logs, a fresh transactions file, `[payments]` with
`perms = ["ctl"]` and `limit = 1000`, and this startup script:

```toml
startup = '''
handler thanks event money:received
handler thanks filter add $ev.amount >= 10
handler thanks pause period 1h
handler thanks pause key $ev.party.Avatar
handler thanks action im $ev.party.Avatar "Thank you for the tip!"
handler thanks enable
handler paid event money:paid
handler paid action say paid: $ev.text
handler paid enable
handler box event money:paid
handler box filter add $ev.object.name starts Payee
handler box action say the box $ev.object.name was paid
handler box enable
handler late event money:unconfirmed
handler late action say not confirmed: $ev.text
handler late enable
handler all event money
handler all action handler all pause reset
handler all enable
'''
```

| # | Inject | Expected | Result (2026-12-06, OpenSim feccd9cc53) |
|---|---|---|---|
| 637 | The start of the bot, the login and `ctl status` | The five handlers made and enabled before the login; the balance asked for and shown; no handler acts | Pass: `enabled` for each of the five before `logging in as Sit Bot`; `balance: L$1000`, `limit: L$1000`; no `acting on` line |
| 638 | `test-rig/pay.py 100`: `Rig Owner` pays the bot L$100 | `thanks` and `all` act on `money:received`; `Rig Owner` gets `Thank you for the tip!` as an automatic response | Pass: `handler thanks: acting on money:received` and `handler all: ...` before `transaction [received] L$100 from Rig Owner (Rig Owner) <...>, balance L$1100: Rig Owner paid you L$100.`; then `im [im_auto] Rig Owner (Rig Owner): Thank you for the tip!` |
| 639 | `pay.py 5`; `pay.py 50` within the hour | `thanks` quiet for L$5, by its test, and for L$50, by its pause; `all` acts on each | Pass: only `handler all: acting on money:received` before each `transaction [received]` line, L$5 and L$50, and no `im_auto` |
| 640 | `ctl pay 5 avatar "Rig Owner"` | The answer first; then `paid` says a line in local chat, and `box` does not act | Pass: `paid L$5 to Rig Owner <...>; the balance is L$1150`; `ctl: pay ...: made, balance L$1150`, then `handler paid: acting on money:paid` and `handler: said on channel 0: paid: You paid Rig Owner L$5.`; no line of `box` |
| 641 | `payee.py`; `ctl pay 7 object <Payee box>` | `paid` and `box` act; `box` names the object | Pass: `handler box: acting on money:paid` and `handler: said on channel 0: the box Payee box was paid`; the box said `paid L$7 by Sit Bot (...)` |
| 642 | `rigmoney silent on`; `ctl pay 3 avatar "Rig Owner"`; `rigmoney silent off` | After 15 s the command's error; then `late` acts on `money:unconfirmed` | Pass: exit 1 after 15.0 s; `ctl: pay ...: not confirmed: the grid has not confirmed it within 15 s`, then `handler late: acting on money:unconfirmed` and `handler: said on channel 0: not confirmed:`. The record of a payment to an avatar without a description has an empty text, so the line ends there |
| 643 | `ctl status`; the transactions file; `ctl quit` | No handler acts for `status`; one row for every `money` event, in their order | Pass: no line in the log for `status`; 6 lines `handler all: acting on`, and 6 rows: `received` 100, 5 and 50, `paid` 5 and 7 (the second with code 5008 and the box), `unconfirmed` 3 |
| 644 | The bot started again on the same file | The limit restored from the rows; no handler acts on them | Pass: `payments: \`ctl\` may pay, with a limit of L$1000, L$985 left`; no `acting on` line after the login |
| 645 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-scripted-money --strict` | All pass, and the default build runs the tests of before and the new ones | Pass: 2195 tests in the default build, 1 of them ignored (2142 before the change, and 53 new: 14 of the event in `russel-core`, 15 of the bot there, 17 of the scripted handlers and 7 through a bot in `russel-handlers`); 107, 116 and 118 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy` |

Not covered on this rig: a `money:failed` the bot does not refuse
first, as the module refuses nothing the bot sends while it knows the
balance; a payment by a group, which the module cannot make; a report
the grid sends twice, which Second Life does for a group's fee and the
module never does; `money:spent` from a viewer on the same account; a
fee to join a group, which this run did not pay; a payment confirmed
late, after `money:unconfirmed`; the name of a payer the bot had not
met, as `Rig Owner` was looked up by the first payment's record before
the later ones; and a handler that reaches its rate limit on L$1
payments. All of these are unit-tested, through a bot on a stand-in for
the simulator where the bot takes part. Nothing of this has been tried
on Second Life.

## Handlers that pay

Run on 2026-12-06 after `pay` became a command of an action
(`add-scripted-pay`). An operator is to notice that a handler pays only
when `payments.perms` lists `handler`, and then under the same limit as
everything else; that a handler's payment carries its description to the
payee; that two handlers' payments go out one after the other, the
second only once the first has been answered, also when that takes the
15 seconds of a payment the grid never confirms; that a handler for
`money:paid` can tell a handler's payment from the operator's by `by`;
and that `enable` refuses a handler for `money:paid` that pays. The debug
build, the avatar standing at 128, 128 in `Target`, the rig's money
module enabled (`[RIG MONEY]: enabled; every avatar starts with L$1000`);
`ctl` is `rslbot ctl` on the run's own socket. Three runs, each with a
fresh transactions file: the first with `perms = ["ctl"]`, the second
with `perms = ["ctl", "handler"]` and `limit = 100`, the third with
`perms = ["ctl", "handler"]` and `limit = 1000`. The first two had this
startup script:

```toml
startup = '''
handler refund event money:received
handler refund action pay $ev.amount avatar $ev.party.Avatar
handler refund enable
'''
```

and the third this one, to which the rows added handlers with `ctl`:

```toml
startup = '''
handler forward event money:received
handler forward action pay $ev.amount avatar "Rig Alt" -d passed on: $ev.text
handler forward enable
handler mine event money:paid
handler mine filter add $ev.by == handler
handler mine action say handler paid: $ev.text
handler mine enable
handler first event money:received
handler first action pay 3 avatar $ev.party.Avatar
handler second event money:received
handler second action pay 4 avatar "Rig Owner"
'''
```

| # | Inject | Expected | Result (2026-12-06, OpenSim feccd9cc53) |
|---|---|---|---|
| 646 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-scripted-pay --strict` | All pass, and the default build runs the tests of before and the new ones | Pass: 2255 tests in the default build (2195 before the change, and 60 new: 13 of the waiting payments and the amount 0, 2 of fees beside them, 1 of the money event's `by`, 5 of `by` through the bot and 2 of the interface and the start line in `russel-core`, 1 of the config in `russel-bot`, 20 of the scripted handlers and 16 through a bot in `russel-handlers`, with two old tests that refused `pay` turned round); 108, 117 and 119 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy` |
| 647 | First run: `test-rig/pay.py 20` | `refund` acts, and its `pay` is refused naming `handler`; nothing is paid back | Pass: `handler refund: acting on money:received`, then `handler refund: pay 20 avatar 7e570000-...-0000000000aa refused: payments are not enabled for \`handler\`: \`perms\` in the config's \`[payments]\` table does not list it`; no `handler:` line of a payment, and the file has the `received` row only |
| 648 | Second run: the start line; `pay.py 20` six times | `handler` named among those who may pay; `Rig Owner` gets L$20 back five times, `pay.py` printing both balances; the sixth refused for the limit | Pass: `payments: \`ctl\` and \`handler\` may pay, with a limit of L$100, L$100 left`; `pay.py` printed `balance=L$960 ... You paid Sit Bot L$20.` and then `balance=L$980 ... Sit Bot paid you L$20.`; five pairs of `handler: pay L$20 to Rig Owner <...>: sent, counted against the limit (left: L$80)` down to `(left: L$0)` and `...: made`; the sixth `handler refund: pay 20 avatar Rig Owner <...> refused: L$20 is more than what is left of the limit: L$0`. 11 rows: 6 `received`, 5 `paid` with 20 counted |
| 649 | Third run: `pay.py --as alt --balance --wait 30` in the background; `pay.py 10 --description "for the hat"` | `forward` passes L$10 on to `Rig Alt` with the description; `mine` says a line for it | Pass: `Rig Alt` was told `Sit Bot paid you L$10.` with `item='passed on: Rig Owner paid you L$10: for the hat'`; the log `handler: pay L$10 to Rig Alt <...>: sent, with the description "passed on: Rig Owner paid you L$10: for the hat", ...`, `...: made`, then `handler mine: acting on money:paid` and `handler: said on channel 0: handler paid: You paid Rig Alt L$10: passed on: ...` |
| 650 | `ctl handler forward disable`; `ctl pay 5 avatar "Rig Owner"` | Paid; `mine` does not act, as `by` is `operator` | Pass: `paid L$5 to Rig Owner <...>; the balance is L$1035`, `ctl: pay ...: sent` and `...: made`; no line of `mine` |
| 651 | `ctl handler x event money:paid`, `ctl handler x action pay 1 avatar '$ev.party.Avatar'`, `ctl handler x enable`; then `handler x event money:received` and `enable` again | Refused for `money:paid`, enabled for `money:received` | Pass: exit 1 with `the action of \`x\`: \`pay 1 avatar $ev.party.Avatar\`: only a handler for \`money:received\` pays among the handlers for \`money\`: ...`; then `handler x: enabled` (and disabled again) |
| 652 | `payee.py`; the handler `jar` for `im:avatar` with the test `$ev.text == box` and the action `pay 5 object <Payee box>`; `listen.py 10 im=2 text=box` | The box is paid L$5 and says so | Pass: `handler jar: acting on im:avatar`, `handler: pay L$5 to Payee box <...> of Rig Owner <...>: sent, ...` and `...: made`; in local chat `Payee box: paid L$5 by Sit Bot (...)`; the row has type 5008 |
| 653 | `first` and `second` enabled, `jar` and `mine` disabled; `pay.py 10` | Both act on the payment; `second`'s payment is sent after `first`'s is made | Pass: `first` sent L$3; `second: acting on money:received`; `pay L$3 ...: made`, and only then `pay L$4 ...: sent` and `...: made`; `pay.py` printed `Sit Bot paid you L$3.` and then `L$4.` |
| 654 | `first` and `second` made for `im:avatar` (`first` paying `rig.owner`), the handler `late` for `money:unconfirmed` saying a line; `rigmoney silent on`; `listen.py 4 im=1 text=go`; 35 s; `rigmoney silent off` | `first`'s action fails 15 s after its payment was sent; `second`'s payment goes out only then, and fails 15 s later; `late` acts on each | Pass: `pay L$3 ...: sent` at 17:12:49 with `second: acting on im:avatar` beside it; at 17:13:04 `pay L$3 ...: not confirmed`, `pay L$4 ...: sent` and `handler first: pay 3 avatar rig.owner refused: the payment of L$3 ... was sent, but the grid has not confirmed it within 15 s; ...`; at 17:13:19 the same for L$4 and `second`; `handler late: acting on money:unconfirmed` after each. (A first try had `first` refused at once for a payee `ctl` had been given in literal quotes, `"\"Rig Owner\""`, which the grid knows no avatar by: a mistake of the shell line, not of the bot) |
| 655 | `ctl quit`; the transactions files | A row for every payment that was sent | Pass: the second run's 5 `paid` rows for its 5 `sent` lines; the third run's 10 rows, 2 `received` and 8 of the bot's payments, `paid` 10, 5, 5 (type 5008), 3 and 4 and `unconfirmed` 4, 3 and 4, for its 8 `sent` lines |

`payee.py`'s box was deleted on the console after the run.

Not covered on this rig: a payment the grid refuses after it was sent,
since the module refuses nothing the bot sends while it knows the
balance, so a handler's action that fails for the grid's reason (the
`try` before it, and the instant message after it that does not go out);
a description that RLV holds back, which needs a worn object to hold
`sendim` and was not set up; a handler's payment that waits when the
avatar is logged off, or when the bot stops; a `money:spent` that
confirms a handler's payment late; two bots that pay each other; a
payment to an object that does not say which it is. All of these are
unit-tested, through a bot on a stand-in for the simulator where the bot
takes part. Nothing of this has been tried on Second Life.

## Handlers for dialogs

Run on 2026-12-06 after dialogs became events and an action learnt to
answer them (`add-scripted-dialogs`). An operator is to notice that a
handler answers a menu or a text box of a trusted owner's object as they
would, with `handler` where their own line says `control`; that a second
handler for the same menu leaves it alone; that a handler for
`dialog_closed` hears of their answers and the handlers' alike and can
tell them apart by `by`; that RLV holds a handler's answer on channel 0
back as it holds theirs; and that the page and the XMPP gateway show a
handler's answer as they show theirs. The debug build, the avatar
standing at 128, 128 in `Target`, RLV on, Prosody running with the
`[xmpp]` table of [XMPP server (Prosody)](#xmpp-server-prosody), the web
interface on `127.0.0.1:8088`; `ctl` is `rslbot ctl` on the run's own
socket. Left there by earlier runs and used here: the two asker boxes of
`Rig Owner` (`Asker box` on channel 78, `Asker box 2` on 79), and the
`Relay` the avatar wears with the `Relay box` beside it (`say /77`). The
owner's side was `test-rig/xmpp.py owner` subscribed to
`$dialogs@bot.rig.test` after `ctl xmpp enable dialogs`; `listen.py 400`
stood in for `Rig Owner` and printed the instant messages; the page's
side was `web.py --at 127.0.0.1:8088 events`. The startup script:

```toml
startup = '''
rlv mode on
global trusted type set<Avatar>
global trusted add "Rig Owner"
handler pick event dialog:buttons
handler pick filter add $ev.object.owner in $globals.trusted
handler pick filter add $ev.buttons contains Green
handler pick action dialog answer $ev Green
handler pick enable
handler again event dialog:buttons
handler again filter add $ev.buttons contains Green
handler again action dialog answer $ev Green
handler again enable
handler door event dialog:text
handler door param code type string
handler door param code set "open sesame"
handler door action dialog answer $ev $params.code
handler door enable
handler strangers event dialog
handler strangers filter add $ev.object.name == "Asker box 2"
handler strangers action dialog ignore $ev
handler strangers enable
handler told event dialog_closed:answered
handler told action im "Rig Owner" answered: $ev.dialog.object.name $ev.answer
handler told enable
handler mine event dialog_closed:answered
handler mine filter add $ev.by == operator
handler mine action im "Rig Owner" by you: $ev.answer
handler mine enable
'''
```

| # | Inject | Expected | Result (2026-12-06, OpenSim feccd9cc53) |
|---|---|---|---|
| 656 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-scripted-dialogs --strict` | All pass, and the default build runs the tests of before and the new ones | Pass: 2316 tests in the default build, 1 of them ignored (2255 before the change, and 61 new: 9 of the events and their types, 2 of whose command closed a dialog, 9 through a bot (the module's order and the question whether a dialog waits among them) and 1 of that question on a set of handlers in `russel-core`; 25 of the scripted handlers and 15 through a bot, one of them the README's handlers, in `russel-handlers`, with two old tests that refused `dialog answer` in an action and `contains` on a list turned round); 108 in `russel-bot` without the modules and 126 with the web interface only and with the gateway only; no warning of `clippy` |
| 657 | The start of the bot | The six handlers made and enabled before the login | Pass: `control: handler pick: action: dialog answer $ev Green`, `control: handler door: action: dialog answer $ev $params.code` and `enabled` for each of the six, all before `logging in as Sit Bot` |
| 658 | `ctl say /78 dialog -7700 Red Green Blue` | `pick` answers `Green`, the box says what it heard; `again` neither acts nor writes a line; `told` tells `Rig Owner`, `mine` does not | Pass: `dialog 1 of Asker box <uuid>, owned by Rig Owner <...aa>, on channel -7700: waits; ...`, `handler pick: acting on dialog:buttons`, `handler: dialog answer: answered dialog 1 of Asker box <uuid> with "Green"`, `handler told: acting on dialog_closed:answered`; no line of `again` or `mine`; `listen.py` printed `answered: Asker box Green` and `chat 1 Asker box: heard -7700: Green from Sit Bot`; `dialog list all` has dialog 1 `answered` with `Green` |
| 659 | `ctl say /78 dialog -7701 Yes No`; `ctl dialog list`; `ctl dialog answer 2 Yes` | No handler acts on the menu, which waits; the operator's answer fires `told` and `mine` | Pass: the line of dialog 2 and no `handler` line; `2 waiting buttons ...`; then `control: dialog answer: answered dialog 2 ... with "Yes"`, `handler told: acting on dialog_closed:answered`, `handler mine: acting on dialog_closed:answered`, and `Rig Owner` got `answered: Asker box Yes` and `by you: Yes` |
| 660 | `ctl say /78 textbox -7700` | `door` answers with the parameter's text of two words | Pass: `handler door: acting on dialog:text`, `handler: dialog answer: answered dialog 3 of Asker box <uuid> with "open sesame"`; the box said `heard -7700: open sesame from Sit Bot`; `told` sent `answered: Asker box open sesame` |
| 661 | `ctl say /79 dialog -7702 A B`; `ctl say /79 dialog -7705 Yes No`; `ctl dialog list`; `ctl dialog list all` | `strangers` ignores the menus of the second box; nothing sent; listed as `ignored` | Pass: `handler strangers: acting on dialog:buttons` and `handler: dialog ignore: ignored dialog 4 of Asker box 2 <uuid>`, the same for dialog 8; no line of the box; the list empty, the history with 4 and 8 `ignored`. Between the two, `ctl say /79 dialog -7703 Red Green Blue` (dialog 5) was answered `Green` by `pick`, which was made before `strangers`: the firing of `strangers` was dropped without a line, as the dialog no longer waited |
| 662 | `ctl say /77 @sendchat=n`; `ctl rlv status`; `ctl say /78 dialog 0 Red Green Blue` | The worn `Relay` holds `sendchat`; the answer on channel 0 refused, naming the restriction and its holder; the dialog waits | Pass: `restrictions: 2` with `Relay <uuid>: sendchat` and `Relay box <uuid>: sendchat`; `handler pick: dialog answer 6 Green refused: sendchat, held by Relay <uuid>`, then the same for `again`, whose firing found the dialog still waiting; `dialog list` has 6 `waiting` on channel 0; nothing was said |
| 663 | `ctl say /77 @clear`; with `web.py events` running, `ctl say /78 dialog -7704 Red Green Blue`, then `ctl dialog answer 6 Green` | The page and the dialogs contact are told of the handler's answer as of the operator's | Pass: the page's stream had `dialogs -` after each, and nothing else that tells them apart; `$dialogs@` sent `#7 Asker box: answered with "Green"` for `pick`'s answer and `#6 Asker box: answered with "Green"` for the operator's, each after the message of its dialog, as items 658 to 661 had `#1`, `#2`, `#3` and `#5 ...: answered with ...` and `#4 Asker box 2: ignored`. The operator's answer on channel 0 was said in local chat (`Sit Bot [region]: Green` on `$local@`) |
| 664 | `ctl quit` | The bot logs out | Pass |

Not covered on this rig: a dialog without the owner's UUID, which
OpenSim always sends, so a handler that tests the owner and leaves such
a dialog waiting; an object of a group; a dialog that is replaced while
a handler's earlier action runs, and one the operator answers while the
action runs; a session lost in the middle of an action; a script that
sends a menu for every answer until the rate limit stops the handler;
and an answer that `redirchat` holds back. All of these are unit-tested,
through a bot on a stand-in for the simulator where the bot takes part.
The run rezzed nothing; the `Relay` is still worn and holds nothing.
Nothing of this has been tried on Second Life.

## Handlers for the avatar's own events

Run on 2026-12-06 after the avatar's own events became events for every
handler (`add-session-events`). An operator is to notice that a login
fires `session:login` before `region:entered`, and a teleport next door
`region:left` and `region:entered` but no login; that a sit, a stand and
an attachment each fire once, and the other region, which shows the
attachments again, nothing; that friends coming online and going offline
fire, at a login too; that a lost session fires `session:lost`, whose
handler can send nothing; and that a quit fires nothing. The debug
build, a fresh simulator started on a pipe, the avatar standing at 128,
128 in `Target` and wearing the `Relay` of earlier runs on its chest
(item `88f8dfc8-...`); `ctl` is `rslbot ctl` on the run's own socket.
`Rig Owner` was no friend of the bot at the start. The config is
`login_url`, `user`, `password`, `region = "Target"`, `position =
[128.0, 128.0, 25.0]`, `socket = true` and this startup script:

```toml
startup = '''
handler login event session:login
handler login action say login $ev.region
handler login enable
handler lost event session:lost
handler lost action im "Rig Owner" lost: $ev.reason
handler lost enable
handler entered event region:entered
handler entered action say entered $ev.region
handler entered enable
handler left event region:left
handler left action say $ev.type
handler left enable
handler tp event teleport
handler tp action say $ev.type
handler tp enable
handler sit event sit
handler sit action say $ev.type
handler sit enable
handler worn event attachment
handler worn action say $ev.type
handler worn enable
handler friend event friend
handler friend action say $ev.type
handler friend enable
handler alert event alert
handler alert action im "Rig Owner" alert: $ev.text
handler alert enable
'''
```

| # | Inject | Expected | Result (2026-12-06, OpenSim feccd9cc53) |
|---|---|---|---|
| 665 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-session-events --strict` | All pass, and the default build runs the tests of before and the new ones | Pass: 2359 tests pass in the default build and 1 is ignored (2316 before the change, and 43 new: 4 of the events and their table in `russel-core`, 1 of `Friends` and 1 of the session's notices in `russel-protocol`, 22 through a bot in `russel-core`; 8 of the scripted handlers and 7 through a bot, three of them the README's handlers, in `russel-handlers`; seven old tests that named `session:login` or `teleport` as no event, and one of the session that now sees `FriendOnline`, changed); 108, 117 and 119 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy` |
| 666 | The start of the bot | `session:login` and then `region:entered`, each with `Target`; the worn `Relay` fires `attachment:attached`; the standing avatar fires no `sit:stood` | Pass: `handler login: acting on session:login`, `handler: said on channel 0: login Target`, then `handler entered: ...` and `entered Target`; `not seated on an object` and no `sit` line; `attachment: item 88f8dfc8-... is on Chest` and `handler worn: acting on attachment:attached` |
| 667 | `kick user Sit Bot bye` on the console | `session:lost` with its `im` refused in the log; after the next login both again, and the `Relay` once more | Pass: `session lost: kicked: bye ; next login in 10 s`, `handler lost: acting on session:lost`, `handler lost: im Rig Owner lost: kicked: bye refused: the avatar is not connected to a region`; 10 s later the lines of item 666 again |
| 668 | `ctl tp 128 128 25 Home`; then `ctl tp 100 100 25` | `region:left` and `region:entered` with `Home`, no `session:login`, no `attachment` event; inside the region `teleport:arrived` only | Pass: `handler left: acting on region:left`, then `handler entered: ...` and `entered Home`; the simulator showed the `Relay` again (`attachment: item ... is on Chest`) and no handler acted on it; then `teleport arrived`, `handler tp: acting on teleport:arrived` and nothing else. `left`'s `say region:left` was refused: `the avatar is not connected to a region`, as the avatar is between the two regions when the event fires; the README and `docs/events.md` say so now |
| 669 | In `Target`: `ctl sit` on the `Garden Seat`, `ctl stand`, `ctl sit ground`, `ctl stand` | `sit:seated`, `sit:stood`, then nothing | Pass: `handler sit: acting on sit:seated` with the sit, `handler sit: acting on sit:stood` with the stand; no `sit` line for the sit on the ground nor for standing up from it |
| 670 | `ctl detach 88f8dfc8-...`; `ctl attach 88f8dfc8-... chest`; `ctl tp 128 128 25 Home` and back to `Target` | One event each, the commands answered as before; none for what stays on | Pass: `detached "Relay" <...>` and `handler worn: acting on attachment:detached`; `"Relay" <...> is attached to Chest` and `handler worn: acting on attachment:attached`; across both teleports `region:left` and `region:entered` and no `attachment` line of a handler |
| 671 | `test-rig/friend.py await` and `ctl addfriend "Rig Owner"`; then `friend.py end` | `friend:begun` on the acceptance; `friend:ended` when it ends, and no `friend:offline` | Pass: `... accepted the avatar's offer of friendship` as before, then `handler friend: acting on friend:begun`; when `end` logged `Rig Owner` in as a friend, `friend:online`; then `... ended the friendship with the avatar` as before and `handler friend: acting on friend:ended`, and no `friend:offline` |
| 672 | `friend.py make` while the bot runs | Nothing of `friend`, as the offer goes | Pass: the helper's login as `Sit Bot` ended the bot's session (`session lost: kicked: New login detected`, `session:lost` with its `im` refused) and was itself refused as already logged in; no friendship came of it and no `friend` event fired; the bot logged in again 20 s later with `session:login` and `region:entered` |
| 673 | `friend.py await` and `ctl addfriend "Rig Owner"` again; `listen.py 15` | `friend:online` when `Rig Owner` logs in, `friend:offline` when it logs out | Pass: `handler friend: acting on friend:online` and, 16 s later, `... friend:offline`; `ctl friends` then lists `Rig Owner` as `offline` |
| 674 | `listen.py 60` running; `ctl quit`; the bot started again | No event on the way out; `friend:online` after the new login | Pass: `stop requested; logging out`, `logged out` and no `handler` line; after the start `the grid lists 1 friend of the avatar`, `session:login`, `region:entered`, `handler friend: acting on friend:online` and the `Relay`'s `attachment:attached` |
| 675 | `listen.py 25` running; `alert hello` on the console | `alert`, and `Rig Owner` gets its text | Pass: `simulator alert: hello` as before, `handler alert: acting on alert`, `im [im_auto] Rig Owner (Rig Owner): alert: hello`; `listen.py` printed `autoresponse Sit Bot ...: alert: hello`. When `listen.py` logged out, `friend:offline` |
| 676 | `friend.py end`; `ctl friends`; `ctl quit` | The rig as it was found: no friendship | Pass: `ctl friends` empty; the bot and the simulator stopped |

Not covered on this rig: a sit a script forces, which no object of the
rig does, and `sit:failed`, which no sit of this run met; a
`teleport:failed`; an attachment lost between two simulators, which
OpenSim's two regions on one process never lost; a friend that hides
its status; more than 50 friends or attachments at a login, against the
rate limit; and a session lost while the avatar is seated. All of these
are unit-tested, through a bot on a stand-in for the simulator where the
bot takes part. The run rezzed nothing; the `Relay` is still worn.
Nothing of this has been tried on Second Life.

## Handlers that move the avatar

Run on 2026-12-06 after `tp`, `sit`, `stand` and `home` became commands of
an action (`add-scripted-movement`). An operator is to notice that a
handler's teleport puts the bot in manual mode and its `home` back in
holding mode; that the arrival, the seat and the stand-up a handler's own
movement brings about fire no scripted handler, while the same events of
the operator's commands do; that a teleport that fails fails the action;
and that RLV and the filter hold a handler's movement back. The debug
build, a fresh simulator started on a pipe, the bot holding the `Seat`
in `Target` (`d26dc640-...`) and wearing the `Relay` of earlier runs on
its chest; the `Relay box` of earlier runs is still rezzed in `Target`.
`<home prim>` is `Home prim PH` (`ca01799e-...`) in `Home`. `ctl` is
`rslbot ctl` on the run's own socket; `Rig Owner` and `Rig Alt` send
their messages with `listen.py ... im=2 text=...` (and `as=alt`). The
config is `login_url`, `user`, `password`, `region = "Target"`,
`position = [128.0, 128.0, 25.0]`, `sit` the `Seat`, `persist = "cfg"`,
`rlv = true`, `socket = true` and this startup script, with `stood`
left disabled until item 681:

```toml
startup = '''
global trusted type set<Avatar>
global trusted add "Rig Owner"
handler go event im:avatar
handler go filter add $ev.sender in $globals.trusted
handler go filter add $ev.text == "go next"
handler go action "
  tp 128 128 25 Home
  im $ev.sender arrived
"
handler go enable
handler back event im:avatar
handler back filter add $ev.sender in $globals.trusted
handler back filter add $ev.text == "go home"
handler back action home
handler back enable
handler nowhere event im:avatar
handler nowhere filter add $ev.sender in $globals.trusted
handler nowhere filter add $ev.text == "go nowhere"
handler nowhere action tp 128 128 25 Nowhere
handler nowhere enable
handler up event im:avatar
handler up filter add $ev.sender in $globals.trusted
handler up filter add $ev.text == "stand up"
handler up action stand
handler up enable
handler arrived event region:entered
handler arrived action im "Rig Owner" entered $ev.region
handler arrived enable
handler sofa event region:entered
handler sofa filter add $ev.region == Home
handler sofa action sit <home prim>
handler sofa enable
handler seated event sit:seated
handler seated action im "Rig Owner" seated
handler seated enable
handler stood event sit:stood
handler stood action sit <home prim>
'''
```

| # | Inject | Expected | Result (2026-12-06, OpenSim feccd9cc53) |
|---|---|---|---|
| 677 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-scripted-movement --strict` | All pass, and the default build runs the tests of before and the new ones | Pass: 2398 tests pass in the default build and 1 is ignored (2359 before the change, and 39 new: 2 of a handler's command that a handler answers in `russel-core`; 1 of a handler's `home` in the placement, 22 of the scripted handlers and 14 through a bot, three of them the README's examples, in `russel-handlers`; four old tests that refused `tp` and `stand` in an action or heard the arrival of an accepted offer, changed); 108, 126 and 126 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy` |
| 678 | Seated and holding: `Rig Owner` sends `go next`; `ctl status` | `go` teleports the avatar to `Home`, and `Rig Owner` gets `arrived` after the arrival; `arrived` and `sofa` act on nothing; `mode: manual` | Pass: `handler go: acting on im:avatar`, `handler: teleporting to "Home" at 128, 128, 25`, `placement: manual; ...`; 5 s later `unseated` and `connected, in region "Home"` in the same second, then `im [im_auto] Rig Owner (Rig Owner): arrived`, which `listen.py` printed; no `acting on` of `arrived`, `sofa` or `seated`; `region: Home`, `seat: none`, `mode: manual` |
| 679 | `Rig Owner` sends `go home`; `ctl status` | `back` gives `home`: holding again, back in `Target` and seated; `arrived` speaks for that arrival | Pass in part: `handler back: acting on im:avatar`, `placement: holding Target/128/128/25 <seat>`, the teleport, `handler arrived: acting on region:entered`, the sit and `seated on <seat>`; `region: Target`, `seat: target`, `mode: holding`. `arrived`'s `im` was refused, `the avatar is not connected to a region`: on the arrival the handler that holds the placement teleported the avatar once more inside `Target`, and the message went out while that teleport was under way. The operator's `ctl home` (item 680) does the same, so it is no doing of this change. Fixed in 6d5616f and run again as item 686: Pass |
| 680 | `ctl tp 128 128 25 Home`; `ctl status`; then `ctl home` | `arrived` speaks: `entered Home`; `sofa` seats the avatar on `<home prim>`, and `seated` is silent for that sit | Pass: `handler arrived: acting on region:entered`, `handler sofa: acting on region:entered`, `handler: sitting on <home prim>`, `im ...: entered Home`, `seated on <home prim>, which is not the target`, and no `acting on` of `seated`; `seat name: Home prim PH`, `mode: manual`. `ctl home` then showed the second teleport of item 679: `connected, in region "Target"`, `handler: teleporting to "Target" at 128, 128, 25` again, and `arrived`'s `im` refused as not connected. Run again after the fix as item 687: Pass |
| 681 | In `Target`, seated: `ctl handler stood action sit <seat>`, `ctl handler stood enable`; `ctl stand`; then `Rig Owner` sends `stand up` | After `ctl stand`, `stood` seats the avatar again; after `up`'s `stand`, `stood` is silent and the avatar stays standing | Pass: `control: standing up`, `handler stood: acting on sit:stood`, `handler: sitting on <seat>`, `seated on <seat>`, and no `acting on` of `seated` for `stood`'s sit; then `handler up: acting on im:avatar`, `handler: standing up`, `unseated`, nothing of `stood`, `seat: none`. `stood` was disabled again |
| 682 | `Rig Owner` sends `go nowhere` | The action fails with the reason in the log, and nothing else is sent | Pass: `handler nowhere: acting on im:avatar`, `handler: teleporting to "Nowhere" at 128, 128, 25`, `handler nowhere: tp 128 128 25 Nowhere refused: region "Nowhere" not found`; still in `Target` |
| 683 | `ctl home`; `ctl say /77 @tploc=n`; `Rig Owner` sends `go next`; `ctl status`; `ctl say /77 @tploc=y` | The `tp` refused naming `tploc` and the holder; `mode: holding` | Pass: the `Relay box` and the worn `Relay` both held `tploc`, and the log named the first, `handler go: tp 128 128 25 Home refused: tploc, held by Relay box <c9bac0b5-...>`; `seat: target`, `mode: holding` |
| 684 | Item 683 in `Home`, where only the worn `Relay` hears: `ctl tp 128 128 25 Home` (`sofa` seats the avatar), `ctl persist`, `ctl say /77 @tploc=n`, `go next`, `ctl status`, `@tploc=y`, `ctl persist cfg cfg` | As 683, naming the worn `Relay` | Pass: `rlv status` listed `Relay <29ca00f7-...>: tploc` alone; `handler go: tp 128 128 25 Home refused: tploc, held by Relay <29ca00f7-...>`; `mode: holding`; then back on the `Seat` in `Target` |
| 685 | `Rig Alt`, who is not in `trusted`, sends `go next`; `ctl status`; `ctl quit` | Nothing moves; `mode: holding` | Pass: only `im [im] Rig Alt (Rig Alt): go next` in the log, no `acting on`; `region: Target`, `seat: target`, `mode: holding`; the bot logged out |
| 686 | Item 679 again with 6d5616f (the handler that holds the placement ends its teleport to another region on the `state` event that names it, not on the answer to the `tp`), on a fresh simulator, after `go next` as in item 678 | As item 679, with one teleport: `arrived` speaks for the arrival | Pass: `handler back: acting on im:avatar`, `placement: holding Target/128/128/25 <seat>`, one `handler: teleporting to "Target" at 128, 128, 25`, `connected, in region "Target"`, `handler arrived: acting on region:entered`, `handler: sitting on <seat>`, `im [im_auto] Rig Owner (Rig Owner): entered Target`, which `listen.py` printed, and `seated on <seat>`; no second teleport and no `teleport arrived`; `region: Target`, `seat: target`, `mode: holding` |
| 687 | Item 680 again with 6d5616f: `ctl tp 128 128 25 Home`; `ctl status`; then `ctl home` | As item 680; `ctl home` brings the avatar back with one teleport, and `arrived` speaks: `entered Target` | Pass: as item 680 up to `seated on <home prim>, which is not the target`; then `control: home`, one `handler: teleporting to "Target" at 128, 128, 25`, `connected, in region "Target"`, `handler arrived: acting on region:entered`, the sit, `im ...: entered Target`, `seated on <seat>`; `listen.py` printed `entered Home`, `entered Target` and `seated`; `region: Target`, `seat: target`, `mode: holding`. The simulator began the transfer 9 seconds after the `tp` (2 seconds in item 680); the bot arrived as soon as it did |

When this simulator reports the avatar as standing after a teleport out of
a seat: in item 678 the `unseated` line, which comes with the `sit:stood`
event, was written in the same second as the arrival in `Home` and before
`connected, in region "Home"`, so it fell inside the wait of the action's
`tp` and the owed `sit:stood` was spent there. After the operator's
teleport of item 680, out of the same seat, no stand-up was reported at
all before `sofa`'s sit seated the avatar again.

Not covered on this rig: a sit the simulator refuses, which no object of
the rig does (OpenSim seats an avatar on any prim in the region); a
simulator that reports the stand-up only after the arrival, which this one
did not do, and so the `sit:stood` owed after the wait; an `accept $ev` of
a teleport offer that moves the avatar, run here in no item; a handler for
`alert` during a teleport; and an override of the operator's while a
handler moves. All of these are unit-tested, and the first three through
a bot on a stand-in for the simulator. The run rezzed nothing; the `Relay`
is still worn and the `Relay box` still stands in `Target`. Nothing of
this has been tried on Second Life.

## Auto-accept as a short form

Run on 2026-12-06 after `perms autoaccept` and `perms revoke` became a
short form over scripted handlers and lists (`add-autoaccept-short-form`),
with the debug build. The rows of [Auto-accept as a handler](#auto-accept-as-a-handler)
were run again with the same config (that of [Permission requests](#permission-requests),
with its `[perms]` tables, `socket = true`, a `[logs]` `chat` file and a
`[web]` table on `127.0.0.1:8765`), the seat `Seat` and the two asker boxes
left in `Target` by earlier runs, and `Rig Owner` through `asker.py`,
`listen.py`, `friend.py` and `group.py`; then the rows of the change
itself. `ctl` is `rslbot ctl` on the run's own socket. The groups were made
again with `group.py create` after the simulator was started. Request
numbers are those of this run.

| # | Inject | Expected | Result (2026-12-06, OpenSim feccd9cc53) |
|---|---|---|---|
| 688 | Start with the config's `[perms]` tables; `perms status`; `handler list`; `global` | The rules as before; the handlers and lists they make, and the log says so | Pass: `the config's rule for tp made the list accept-tp, the handler accept-tp`, the same for `inventory`, and for `anim` the lists `accept-anim`, `accept-anim-objects`, `except-anim`, `except-anim-objects` and the handlers `accept-anim`, `accept-anim:object`; `perms status` as item 125 (`anim: Rig Owner except <box 2>`); the four handlers `enabled` and the six lists with their types |
| 689 | Item 569 again: items 126 to 133 | As item 569, with the lines of the handler that accepts, and with the request of several kinds of item 128 waiting in one line | Pass. `handler accept-anim: acting on request:script` and `handler accept-anim: permission request (anim) from Asker box <uuid> of Rig Owner <uuid>: accepted` where item 569 had `autoaccept: ...: accepted`, and `granted: 16` (126); the excepted box's request waits and is granted on command (127); for `ask 20` only `permission request (anim, controls) ...: waits; \`rslbot ctl accept anim\` accepts it`, with no line of a handler before it, then status 1 for `Nobody`, `granted ...: take controls, trigger animations`, `granted: 20` and `no request of kind \`anim\` waits` (128); the debit request refused (129); every answer of `perms autoaccept` and `perms revoke` letter for letter as recorded, the errors with status 1, and the box listed by its UUID accepted by `accept-anim:object` (130); `anim: everyone is auto-accepted except <box 2>`, `ask 20` of the first box accepted by `accept-script`, the second box's `ask 16` waiting (131); the exception gone, `granted: 4` by `accept-script`, `controls: <box 2> is not auto-accepted any more (an exception to \`all\`)`, the next `ask 4` waiting, `controls: all except <box 2>` and in `handler accept-script show` the tests `$ev.sender.person not in except-controls` and `$ev.sender not in except-controls-objects` (132); the script's older request gone when the newer was accepted (133) |
| 690 | Item 570 again: items 134 to 136 | As item 570, with the lines of `accept-inventory` | Pass: `handler accept-inventory: inventory offer from the object "Asker box" of Rig Owner <uuid> (script 'Asker script'. ...): accepted`, the helper's own offer accepted and `answer 5 from Sit Bot`; after `perms revoke inventory all` (and its warning the second time) both boxes' offers wait with their owner's name, status 1 for `Somebody Else`, the second box's offer accepted by name and the first's with `accept inventory`. `asker.py` had run once before the bot started, so the item 571 case did not come up |
| 691 | Item 572 again: item 137 | As item 572, with the lines of `accept-tp` | Pass: `handler accept-tp: acting on request:tp`, `placement: manual; ...`, `teleport arrived`, then `handler accept-tp: teleport offer from Rig Owner <uuid>: accepted`; `seat: none`, `mode: manual`; after `home` seated again and `mode: holding` |
| 692 | Item 573 again: items 138 to 141 | As item 573 | Pass: `no teleport offer waits` and `there is no teleport offer from Rig Owner`, status 1; the offer waits, the avatar seated; status 1 for `Nobody Here`; `arrived in Target`, `mode: manual`, and the second `accept tp` refused; `accepttp rig.owner` after `home`; after `kick user Sit Bot bye` the bot logged in and sat again, and `perms status` showed the rules as the commands had left them (`anim: all`, `controls: none except <box 2>`) and no `waiting:` line; after `tp 100 100 25 Home` the script's request was gone and the inventory offer accepted from `Home` |
| 693 | Item 574 again: the numbers | Every request that began to wait has a number, an auto-accepted one too; one accepted for RLV has none | Pass: what waited had the numbers 8, 18, 21, 23, 24, 31, 34, 36, 40, 41 and 44, the requests in between having been accepted by the handlers of the rules; the offer accepted for `accepttp` in item 696 took none |
| 694 | Item 575 again, with the change's case: `rlv mode on`, `rlv cmd @acceptpermission=add` with `anim` from everyone and `controls` none; `say /78 ask 4`; `say /78 ask 20`; `perms autoaccept controls all`; `say /78 ask 20`; `perms revoke controls all`; `perms revoke anim all`; `say /78 ask 20`; `perms status` | `ask 4` accepted for RLV; `ask 20` now waits (scenario "Other kinds from everyone"), and is accepted once `controls` is `all` too; the rules are what they were | Pass: `permission request (controls) ...: accepted for RLV, which holds \`acceptpermission\`` and `granted: 4`; `permission request (anim, controls) ...: waits; \`rslbot ctl accept anim\` accepts it` where item 575 had it accepted by the rules; with `controls` from everyone `handler accept-script: ...: accepted` and `granted: 20`; with neither, the request waits; `anim: none` and `controls: none except <box 2>` |
| 695 | Item 576 again | As item 576 | Pass: `dropped: denypermission, held by the operator`; the `anim` request waits; `accept controls` refused by RLV, status 1 |
| 696 | Item 577 again | As item 577 | Pass: `accepted for RLV, which holds \`accepttp\``, `placement: manual`, `teleport arrived`, `mode: manual`; after `home`, `tplure=n` and `perms autoaccept tp all`, `dropped: tplure, held by the operator`, `seat: target`, `mode: holding`, and `no teleport offer waits` |
| 697 | Item 578 again: items 327, 328, 318 and 319 | As item 578, with the lines of `accept-group` | Pass: `handler accept-group: acting on request:group`, `groups: the avatar is in "Free" <uuid> now`, then `handler accept-group: invitation from Rig Owner <uuid> into "Free" <uuid>: accepted`, and `accept-group` and `accept-group:group` in `handler list`; with nothing auto-accepted the invitation into `Closed` waits, is listed and declined; the one into `Builders` waits, `group: none` and its `waiting:` line, and `accept group builders` answers `joined "Builders" <uuid>, invited by Rig Owner <uuid>` |
| 698 | Item 579 again: items 469 and 471 to 474 | As item 579, with the line of `accept-tprequest` | Pass: the friendship offer waits with `hello there` as its eleventh field, is accepted and the helper prints `accepted`, `Rig Owner` `online`; the second offer declined, the helper prints `declined`, no friend; the request to be teleported waits, `accept tprequest '#36'` offers the teleport and the helper prints `teleport offer: "Join me in Target"`; under the rule `handler accept-tprequest: ...: accepted` and nothing waits; after the revoke `decline tprequest` and `no teleport offer within a minute` |
| 699 | Item 580 again, the page in the built-in browser | As item 580 | Pass: IM, Dialogs and Inventory marked and `Rig Owner` with `!`; `Rig Owner offers a teleport.`, `Join me, unasked`, Accept and Decline, and after "Decline" `The offer was declined.` and the mark gone; `#40 Asker box`, `owned by Rig Owner`, `The script wants to animate the avatar and to take the avatar's controls.`, and after "Accept" `control: accept anim: ...: accepted` and `granted: 20`; the offer's row above the tree, and after "Decline" `control: decline inventory: ...: declined` and `Trash/Asker script`. The conversation also showed two `I am here` lines `sent by the bot itself`, those of item 703 and of an offer `accept-tp` accepted while this item was being set up |
| 700 | Item 581 again | As item 581 | Pass: one request of the script waits, number 44; declined, and the box says `granted: 0`; the script accepted into the inventory |
| 701 | Item 582 again: `perms autoaccept anim "Rig Owner"` (taking the exception of item 702 back), `say /78 ask 16`, the Dialogs tab, `perms waiting` | Accepted, never seen waiting | Pass: `handler accept-script: ...: accepted`, `granted: 16`; `No dialog waits.` and `perms waiting` printed nothing |
| 702 | The change's rows: `handler list` and `global`; `perms autoaccept anim all` and `controls all`, `say /78 ask 20`; `controls` as the list `Rig Owner`, `say /78 ask 20`, then `say /78 ask 4`; `perms revoke anim "Rig Owner"` under `all`, `say /78 ask 16`, `handler accept-script show` | What the rules made; `accept-script` accepts both permissions from everyone; with one of them a list the request waits and one for that one alone is accepted by its own handler; an exception of `anim` under `all` is a `not in` test of `accept-script` | Pass: `accept-tp`, `accept-inventory`, `accept-anim`, `accept-anim:object`, `accept-script`, `accept-group` and `accept-group:group`, all `enabled`, and eleven lists among them `accept-script-kinds RequestKind` and `except-controls Avatar 1`; `handler accept-script: permission request (anim, controls) ...: accepted`, `granted: 20`; then `...: waits; \`rslbot ctl accept anim\` accepts it`, and `handler accept-controls: permission request (controls) ...: accepted`, `granted: 4`; `anim: Rig Owner is not auto-accepted any more (an exception to \`all\`)`, the `ask 16` waits, and the filter of `accept-script` is `$ev.permissions in accept-script-kinds` and `$ev.sender.person not in except-anim` |
| 703 | `perms revoke tp all`; `perms autoaccept tp "Rig Owner"`; `handler accept-tp disable`; `perms status`; the action of `accept-tp` set to `accept $ev` and `im $ev.sender "I am here"`, enabled; `listen.py 18 offer=3`; `home`; then `handler accept-tp disable`, the helper's offer, `perms status`, `decline tp`, `handler accept-tp enable` | `tp: Rig Owner (off: accept-tp)`; the offer accepted by `accept-tp`, and the message sent after the arrival; disabled, the offer waits | Pass: `tp: Rig Owner (off: accept-tp)`; `handler accept-tp: action: accept $ev; im $ev.sender "I am here"`; `handler accept-tp: acting on request:tp`, `teleport arrived`, `handler accept-tp: teleport offer from Rig Owner <uuid>: accepted` and `im [im_auto] Rig Owner (Rig Owner): I am here`, `mode: manual`; disabled, `teleport offer from Rig Owner <uuid>: waits; ...`, the status line with `(off: accept-tp)` and a `waiting: tp` line, and the offer declined |
| 704 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-autoaccept-short-form --strict` | All pass | Pass: 2425 tests in the default build, 1 of them ignored (2400 before the change): 15 went with `autoaccept.rs`, 3 of which live on in the tests of `scripted` as the measure of the old rules, and 37 are new; 651 in `russel-handlers`; 108, 117 and 119 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy` with `-D warnings` |

Not covered on this rig: the rate limit of a rule's handler (51 requests
within a minute; the asker boxes answer one at a time), an object owned by
a group, before and after an avatar is excepted, an inviter the grid does
not find, an invitation with a fee (Groups V2 sends none), an experience
request, and a list or a handler of the operator's that already has one
of the names the rules take. All of these are unit-tested, and the first
four through a bot on a stand-in for the simulator. The `I am here` action
of item 703 stays on `accept-tp` only until the bot ends: nothing is
saved. The run rezzed nothing; it made the groups `Builders`, `Free` and
`Closed` again, in which the bot now is but for `Closed`. Nothing of this
has been tried on Second Life.

## Filter expressions and the short form on them

Run on 2026-12-06 after `handler NAME filter expression` was added and
the short form of `perms` was rebuilt on it (`add-filter-expressions`),
with the debug build and the config of [Auto-accept as a short form](#auto-accept-as-a-short-form):
its `[perms]` tables (`tp`, `anim` and `inventory` from `Rig Owner`, `anim`
except `<box 2>`), `socket = true`, a `[logs]` `chat` file and a `[web]`
table. The seat and the two asker boxes were those left in `Target`, and
`asker.py 1 nobox` logged `Rig Owner` in once before the bot started, so
that the name is known. `ctl` is `rslbot ctl` on the run's own socket;
`<box 1>` is `Asker box`, `<box 2>` `Asker box 2`.

| # | Inject | Expected | Result (2026-12-06, OpenSim feccd9cc53) |
|---|---|---|---|
| 705 | Start; `perms status`; `handler list`; `global`; `handler accept-script show` | The rules as before; one handler for each kind with a rule, and `accept-script` made with the eight lists of entries; no `accept-anim`, no `accept-anim:object`, no `accept-script-kinds` | Pass: `the config's rule for anim made the list accept-anim, the list accept-anim-objects, the list accept-attach, ..., the list except-anim, the list except-anim-objects, the handler accept-script`; `anim: Rig Owner except <box 2>` as in item 688; `accept-tp`, `accept-inventory` and `accept-script`, all `enabled`; twelve lists; the filter of `accept-script` is the entry of `anim` on its lists, its two exception entries (`... or $ev.sender.owner.kind == group or $ev.sender.person not in except-anim` and `... or $ev.sender not in except-anim-objects`), and the entries of `attach`, `controls` and `camera` on their empty lists |
| 706 | `handler accept-script disable`; the lists `boxes` (`Object`, `<box 1>`) and `trusted` (`Avatar`, `"Rig Owner"`); `handler mine event request:script`; `handler mine filter expression ( '$ev.sender' in boxes '\|\|' '$ev.sender.person' in trusted ) '&&' '$ev.permissions' not contains attach`; the same with `( ... or ...` and no `)`; `action accept '$ev'`, `enable`, `show` | The expression stored and shown with `or` and `and`; the second refused | Pass: `handler mine: expression 1: ( $ev.sender in boxes or $ev.sender.person in trusted ) and $ev.permissions not contains attach`, the same line under `filter:` in `show`; status 1, `a \`)\` is missing: a \`(\` is not closed`, and the filter unchanged |
| 707 | `say /78 ask 20`; `say /79 ask 16`; `say /78 ask 48`; `global trusted remove "Rig Owner"`; `say /79 ask 16`; `say /78 ask 16` | `mine` accepts the first box by `boxes` and the second by its owner; a request for `attach` waits; without the owner in `trusted` the second box waits and the first is accepted | Pass: `handler mine: permission request (anim, controls) from Asker box <uuid> of Rig Owner <uuid>: accepted`, `granted: 20`; the same for `Asker box 2`, `granted: 16`; `permission request (anim, attach) ...: waits`; then `Asker box 2 ...: waits` and `Asker box ...: accepted`, `granted: 16`. Then `mine`, `boxes` and `trusted` deleted and `accept-script` enabled again |
| 708 | `perms autoaccept anim all` (and the exception taken back); `perms autoaccept controls "Rig Owner"`; `say /78 ask 20` | Accepted by `accept-script` (scenario "One of them from a list"); in item 702 it waited | Pass: `handler accept-script: permission request (anim, controls) from Asker box ...: accepted`, `granted: 20` |
| 709 | `perms revoke anim all`; `perms autoaccept anim "Rig Owner"`; `say /78 ask 20` | Both from lists: accepted ("Both from lists") | Pass: `handler accept-script: ...: accepted`, `granted: 20` |
| 710 | `perms revoke controls "Rig Owner"`; `perms autoaccept controls <box 2>`; `say /78 ask 20`; `say /79 ask 20` | `controls` a list without `Rig Owner`: the first box waits; the second, listed by UUID for `controls` and owned by `Rig Owner` for `anim`, is accepted | Pass: `permission request (anim, controls) from Asker box ...: waits; \`rslbot ctl accept anim\` accepts it`; `handler accept-script: ... Asker box 2 ...: accepted`, `granted: 20` |
| 711 | `perms autoaccept controls all`; `perms revoke controls "Rig Owner"`; `say /78 ask 16`; `say /78 ask 4`; `handler accept-script show` | The exception of `controls` keeps out the request for controls only ("Excepted for another permission"); in item 702 the exception of `anim` held for every request | Pass: `controls: all except Rig Owner`; `handler accept-script: permission request (anim) ...: accepted`, `granted: 16`; `permission request (controls) ...: waits; \`rslbot ctl accept controls\` accepts it`; the entry `$ev.permissions not contains controls or $ev.granted contains controls or $ev.sender.owner.kind == group or $ev.sender.person not in except-controls` |
| 712 | `perms autoaccept anim all`, `attach` none; `say /78 ask 48`; `decline anim`; `rlv mode on`, `rlv cmd @acceptpermission=add`; `say /78 ask 48`; `say /78 ask 32`; `perms revoke anim all`; `say /78 ask 48`; `perms status` | Without RLV the request for both waits; under `acceptpermission` `accept-script` reads `attach` as granted and accepts it ("Another permission beside those RLV grants"; it waited in item 694); `attach` alone is the bot's; with `anim` empty it waits; the rules unchanged | Pass: `permission request (anim, attach) ...: waits`; `acceptpermission=add: ok`, `handler accept-script: permission request (anim, attach) ...: accepted`, `granted: 48`; `permission request (attach) ...: accepted for RLV, which holds \`acceptpermission\``, `granted: 32`; `...: waits`; `anim: none`, `attach: none`. Then declined, `rlv reset` and `rlv mode off` |
| 713 | A rule and an exception for each of `group`, `experience`, `tprequest`, `friend`, `attach` and `camera`, `experience` from everyone but `<box 2>`; `handler list`; `handler accept-group show`; `handler accept-experience show` | One handler for each kind and no dependent one; `accept-group` with `$ev.fee == 0` and its expression; the exceptions of `experience` as an expression and two tests | Pass: `accept-tp`, `accept-inventory`, `accept-script`, `accept-group`, `accept-experience`, `accept-tprequest` and `accept-friend`, all `enabled`, no name with a `:`; `1. $ev.fee == 0` and `2. $ev.sender.person in accept-group or $ev.group in accept-group-groups`; `1. $ev.sender.owner.kind == group or $ev.sender.person not in except-experience`, `2. $ev.sender not in except-experience-objects`, `3. $ev.experience not in except-experience-ids` |
| 714 | The rules put back as the config has them; `perms status`; `perms waiting` | As in item 705; nothing waits | Pass: `anim: Rig Owner except <box 2>` and the rest `none`, `tp` and `inventory` `Rig Owner`; `perms waiting` printed nothing |
| 715 | Items 126 to 128 again | As item 689, with `accept-script` where it had `accept-anim` | Pass: `handler accept-script: permission request (anim) from Asker box ...: accepted`, `granted: 16`; the excepted box's request waits and is granted on command; `ask 20` waits, as `controls` is `none`, and `accept anim` grants it, `granted: 20` |
| 716 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-filter-expressions --strict` | All pass | Pass: 2461 tests in the default build, 1 of them ignored (2425 before the change, item 704); 687 in `russel-handlers`, 20 of them in `scripted/tests/expressions.rs`; 108, 126 and 126 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy` |

Not covered on this rig: an object whose owner the grid does not confirm
(the one case the short form still leaves waiting once its kind has an
exception that is an avatar), an object a group owns, an inviter the grid
does not find, an experience request, the shared rate limit of
`accept-script` (51 requests within a minute), and an expression of the
operator's on a rule's handler. All of these are unit-tested, the first
four and the rate limit through a bot on a stand-in for the simulator.
`acceptpermission` was held by the operator with `rlv cmd`, as in item
694, not by a worn object. The run rezzed nothing and left the boxes and
the seat in `Target`; the bot's rules end as the config has them, and
nothing is saved. Nothing of this has been tried on Second Life.

## Tests with is

Run on 2026-12-07 after `is null`, `is not null` and `is` with a type
were added to filters and the short form of `perms` was changed to use
`is null` (`add-presence-test`), with the debug build. The config was that
of item 1 with the seat `Seat`, `socket = true` and the startup script
`persist cfg cfg`, and no `[perms]` tables. `asker.py as=alt name="Alt
box"` rezzed two boxes of `Rig Alt` beside the two asker boxes of `Rig
Owner` left in `Target`, on the same channels, and `asker.py 1 nobox`
logged `Rig Owner` in once before the bot started. `ctl` is `rslbot ctl`
on the run's own socket.

| # | Inject | Expected | Result (2026-12-07, OpenSim feccd9cc53) |
|---|---|---|---|
| 717 | `handler objs event im`, `filter add '$ev.sender' is not Avatar`, `action say not an avatar: '$ev.text'`, `enable`; `handler avs` the same with `is Avatar` and `say an avatar: ...`; `say /79 im hello`; `listen.py 6 im=1 text=howdy` | The boxes' messages answered by `objs` only, `Rig Owner`'s by `avs` only (scenarios "Which sort of sender" and "Not that sort") | Pass: `handler objs: test 1: $ev.sender is not Avatar`, and `show` gives it back so; `handler objs: acting on im:object` twice, for `Asker box 2` of `Rig Owner` and `Alt box 2` of `Rig Alt`, and `Sit Bot: not an avatar: hello` twice; then `handler avs: acting on im:avatar` and `Sit Bot: an avatar: howdy`, and nothing of `objs` |
| 718 | The bot restarted, so that it knows no names; `handler named event im:avatar`, `filter add '$ev.sender.display_name' is not null`, `action say hello '$ev.sender.display_name'`, `enable`; `listen.py 6 im=1 text=first as=alt`; the same with `text=second` | The first message of `Rig Alt`, whose display name the bot does not know yet, passes no test and gives no firing up; once the bot knows the name, `named` answers with it (scenario "A name the bot knows") | Pass: for `first` only `im [im] Rig Alt (Rig Alt): first`, no line of `named` and no `gave up`; for `second` `handler named: acting on im:avatar` and `Sit Bot: hello Rig Alt`. Before the restart `Rig Owner`'s name was known and `named` answered `hello Rig Owner` at once |
| 719 | `handler bad event im`; `filter add '$ev.sender.owner' is missing`; `filter add '$ev.sender.owner' not is null`; `filter add '$ev.sender.owner' == null`, an action and `enable` | Each refused with its hint: the first two when the test is added, `== null` at `enable` | Pass, status 1 each: `` `missing`: `is` takes `null` or a type written out, one of `Avatar`, `Object`, `System` and `Group` ``; `` `not is` is no operator: `not` comes after `is`, as in `$ev.sender.owner is not null` ``; `== null` added as test 1 and `enable` answered `` test 1 of `bad`: an absent value is tested with `is null` and `is not null`, as in `$ev.sender.owner is null`: `null` stands after `is` and `is not` only ``, the handler left disabled |
| 720 | `perms autoaccept anim all`; `perms revoke anim "Rig Alt"`; `handler accept-script show`; `say /78 ask 16`; `perms waiting`; `decline anim` | The exception's entry with `is null`; the box of `Rig Owner` accepted, the box of `Rig Alt` waiting ("Revoked under all" for a script permission) | Pass: `anim: Rig Alt is not auto-accepted any more (an exception to \`all\`)`; entry 4 of `accept-script` is `$ev.permissions not contains anim or $ev.sender.person is null or $ev.sender.person not in except-anim`; `permission request (anim) from Alt box <uuid> of Rig Alt <uuid>: waits; \`rslbot ctl accept anim\` accepts it`, and `handler accept-script: permission request (anim) from Asker box <uuid> of Rig Owner <uuid>: accepted` with `granted: 16` from the box; `perms waiting` lists the `Alt box` request, which `decline anim` declined |
| 721 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-presence-test --strict` | All pass | Pass: 2485 tests in the default build, 1 of them ignored (2461 before the change, item 716): 22 in `scripted/tests/is.rs`, and 2 more in `scripted/tests/autoaccept.rs`; 711 in `russel-handlers`; 108, 126 and 126 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy` |

Not covered on this rig: an object whose owner the simulator does not
confirm, which is the case the change lets through beside an avatar
exception (OpenSim answers every `RequestObjectPropertiesFamily` of the
boxes with their owner); an object a group owns; an inviter the grid does
not find; `$ev.party is Group` of a group's fee (Groups V2 sends none);
the grid's own message for `is System`; and a text box answered with the
empty text. All of these are unit-tested, the unconfirmed owner, the
group's object and the inviter also through a bot on a stand-in for the
simulator. The run rezzed the two boxes of `Rig Alt` and deleted them at
its end, leaving the asker boxes of `Rig Owner` and the seat in `Target`;
nothing is saved. Nothing of this has been tried on Second Life.

## More commands in an action

Run on 2026-12-07 after `tplm`, `requesttp`, `sendtp`, `touch`,
`addfriend`, `group invite`, `attach`, `wear`, `detach`, `anim` and
`sound` became commands of an action (`add-scripted-commands`), with the
debug build on a fresh simulator started on a pipe. Before the bot
started, `stock.py Home` stocked `Bot gear/` with `Rig landmark`, a
landmark of 120, 120, 25 in `Home`, the region next door; `group.py
as=bot create Builders` made the group with the bot's avatar as its owner;
and the old asker boxes were deleted and rezzed again by `asker.py`, whose
box script now has `say TEXT...` and answers a touch with `touched by
<name>` on channel 0 (added for item 726). `listen.py` now prints a group
invitation (added for item 727). The bot held the `Seat` in `Target`
(`d26dc640-...`) and wore the `Relay` of earlier runs. `ctl` is `rslbot
ctl` on the run's own socket; `Rig Owner` and `Rig Alt` sent their
messages with `listen.py ... im=3 text=...` (and `as=alt`). The config
was `login_url`, `user`, `password`, `region = "Target"`, `position =
[128.0, 128.0, 25.0]`, `sit` the `Seat`, `persist = "cfg"`, `socket =
true` and this startup script:

```toml
startup = '''
global trusted type set<Avatar>
global trusted add "Rig Owner"
handler lift event im:avatar
handler lift filter add $ev.sender in $globals.trusted
handler lift filter add $ev.text == "take me"
handler lift action sendtp $ev.sender "This way"
handler lift enable
handler fetch event im:avatar
handler fetch filter add $ev.sender in $globals.trusted
handler fetch filter add $ev.text == "come here"
handler fetch action requesttp $ev.sender
handler fetch enable
handler club event im:avatar
handler club filter add $ev.sender in $globals.trusted
handler club filter add $ev.text == "go club"
handler club action "
  tplm \"Bot gear/Rig landmark\"
  im $ev.sender arrived
"
handler club enable
handler arrived event region:entered
handler arrived action im "Rig Owner" entered $ev.region
handler arrived enable
handler press event chat
handler press filter add $ev.sender is Object
handler press filter add $ev.text == "touch me"
handler press action touch $ev.sender.Object
handler press enable
handler join event im:avatar
handler join filter add $ev.sender in $globals.trusted
handler join filter add $ev.text == "invite me"
handler join action group invite Builders $ev.sender
handler join enable
handler keep event attachment:detached
handler keep action attach $ev.item
handler keep enable
handler worn event attachment:attached
handler worn action im "Rig Owner" attached
handler worn enable
handler dance event im:avatar
handler dance filter add $ev.sender in $globals.trusted
handler dance filter add $ev.text == dance
handler dance action anim play "Bot gear/Dance"
handler dance enable
handler still event im:avatar
handler still filter add $ev.sender in $globals.trusted
handler still filter add $ev.text == stop
handler still action anim stop "Bot gear/Dance"
handler still enable
handler bell event im:avatar
handler bell filter add $ev.sender in $globals.trusted
handler bell filter add $ev.text == bell
handler bell action sound "Bot gear/Bell"
handler bell enable
'''
```

| # | Inject | Expected | Result (2026-12-07, OpenSim feccd9cc53) |
|---|---|---|---|
| 722 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-scripted-commands --strict` | All pass, and the default build runs the tests of before and the new ones | Pass: 2524 tests pass in the default build and 1 is ignored (2485 before the change, and 39 new, all in `russel-handlers`: 26 in `scripted/tests/commands.rs` and 13 through a bot in `bot_tests/commands.rs`, two of them the README's examples; one test of `scripted/tests/movement.rs` that refused `tplm`, `requesttp`, `sendtp` and `touch` in an action rewritten, and three others that used them, or `group invite`, as commands an action refuses, changed); 108, 126 and 126 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy` |
| 723 | Seated and holding: `Rig Owner` sends `take me`; `ctl status` | `lift` offers `Rig Owner` a teleport with `This way`; `mode: holding` | Pass: `handler lift: acting on im:avatar`, `control: offered 7e570000-...-0000000000aa a teleport`; `listen.py` printed `teleport offer from Sit Bot: This way`; `mode: holding` |
| 724 | `Rig Owner` sends `come here`; `ctl status` | `fetch` asks `Rig Owner` for a teleport; `mode: manual` | Pass: `handler fetch: acting on im:avatar`, `control: asked 7e570000-...-0000000000aa for a teleport`, `placement: manual; ...`; `listen.py` printed `teleport request from Sit Bot:` and answered with an offer, which the bot accepted (`accepted, as requested`, `teleport arrived` inside `Target`); `seat: none`, `mode: manual` |
| 725 | `ctl home`; `Rig Owner` sends `go club`; `ctl status` | `club` teleports by the landmark into `Home` and sends `arrived` after the arrival; `arrived` is silent for that arrival; `mode: manual` | Pass: `handler club: acting on im:avatar`, `handler: teleporting to the landmark "Rig landmark" <f3f75583-...>`, `placement: manual; ...`, `unseated`, `connected, in region "Home"`, then `im [im_auto] Rig Owner (Rig Owner): arrived`, which `listen.py` printed; no `acting on` of `arrived`; `region: Home`, `mode: manual`. The `ctl home` that followed brought the avatar back, and `arrived` spoke for that arrival (`entered Target`) |
| 726 | `ctl say /78 say touch me` | The `Asker box` says `touch me`, `press` touches it, and the box says `touched by Sit Bot` | Pass: `handler press: acting on chat:say`, `control: touched 0100a463-...` (the box), and the chat `touched by Sit Bot`, which `listen.py` heard too |
| 727 | `Rig Owner` sends `invite me` | `join` invites `Rig Owner` into `Builders` | Pass: `handler join: acting on im:avatar`; `listen.py` printed `group invitation from Sit Bot: Sit Bot has invited you to join a group called Builders. ...`. A first try, before `listen.py` printed invitations, showed only the `acting on` line: the bot has no line of its own for an invitation sent |
| 728 | `ctl attach "Bot gear/Radio"`; then `ctl detach "Bot gear/Radio"` | `worn` speaks for the operator's attachment; after the detach `keep` attaches the Radio again, and `worn` is silent for that | Pass: `"Radio" <d1f17afb-...> is attached to Left Hand`, `handler worn: acting on attachment:attached` and `attached` to `Rig Owner`; then `detached "Radio"`, `handler keep: acting on attachment:detached`, `control: attaching "Radio" ... to the point it was last on`, `is attached to Left Hand`, and no `acting on` of `worn`; `listen.py` printed the attachment, `gone`, and the attachment again, and one `attached` |
| 729 | `Rig Owner` sends `dance`, `stop` and `bell` | `dance` starts `Bot gear/Dance`, `still` stops it, `bell` plays `Bot gear/Bell` | Pass: `control: playing "Dance" <74cb2ff0-...>` and `listen.py` printed the animation's asset beside the seat's; `control: stopped "Dance"`, and only the seat's animation was left; `control: played "Bell" <6000edde-...>` and `bot sound c6b545f1-... gain 1.0`. A first `dance` found `Rig Owner` still logged in by the `listen.py` of item 728 and was sent again |
| 730 | `Rig Alt`, who is not in `trusted`, sends `take me`, `come here`, `go club`, `invite me`, `dance` and `bell`; `ctl status` | Nothing of it | Pass: six `im [im] Rig Alt (Rig Alt): ...` lines and no `acting on`; `listen.py` printed no offer, request, invitation or sound; `region: Target`, `seat: target`, `mode: holding` |

The log lines of a handler's `sendtp`, `requesttp`, `touch`, `attach`,
`anim` and `sound` are those of the operator's command, with `control:`;
those of its `tplm` say `handler:`, as for `tp`.

Not covered on this rig: `addfriend`, which no item ran (`friend.py
await` would accept it; the bot and `Rig Owner` were not friends and the
run made no friendship); `wear`, which the rig's items do not exercise
apart from `attach` (the simulator has no outfit service the bot uses);
`detach` by a body part; a `touch --face` or `--at` of an action; a
landmark that is not there, an object the bot has not learned of, a group
the avatar may not invite into, an attachment RLV locks, and an inventory
offer whose item a handler wears; a `tplm` out of a seat whose stand-up
comes after the arrival. All of these are unit-tested, and the refusals
and the inventory offer also through a bot on a stand-in for the
simulator. The run left the `Builders` group of the bot (in memory, gone
with the simulator), the new asker boxes in `Target` in place of the old
ones, and `Bot gear/` stocked anew; the Radio was taken off at the end.
Nothing of this has been tried on Second Life.

## Sleep and spawn

Run on 2026-12-07 after the startup script, the firings of the scripted
handlers and `tp` and `sit` moved onto a runtime of the bot's own, and
`sleep` and `spawn` came with it (`add-async-runtime`), with the debug
build on a fresh simulator started on a pipe; `Rig Owner` and `Rig Alt`
logged in once with `listen.py` before the bot did. The bot did not hold
a seat: the config had `login_url`, `user`, `password`, `region =
"Target"`, `position = [128.0, 128.0, 25.0]`, `socket = true` and this
startup script (with `persist = "cfg"` and the `Seat` as `sit`, the
script's own `sit` on the seat the avatar was already on got no
confirmation and was refused after 15 s, as a `sit` without this change
is):

```toml
startup = '''
handler hop event im:avatar
handler hop filter add $ev.text == hop
handler hop action tp 128 128 25 Home
handler hop enable
handler arrived event region:entered
handler arrived action im "Rig Owner" entered $ev.region
handler arrived enable
handler greet event im:avatar
handler greet filter add $ev.text == hi
handler greet pause period 10s
handler greet pause key $ev.sender
handler greet action "
  sleep 3s
  im $ev.sender hello
"
handler greet enable
handler slow event im:avatar
handler slow filter add $ev.text == slow
handler slow action "
  sleep 1m
  im $ev.sender late
"
handler slow enable
handler club event im:avatar
handler club filter add $ev.text == club
handler club action "
  spawn tp 128 128 25 Home
  im $ev.sender leaving
"
handler club enable
sit d26dc640-c1fa-4b34-9e63-ba9a0c38c3d9
sleep 5s
touch 0100a463-8a08-4313-813a-68442728325c
'''
```

The second run (items 745 and 746) had the README's `radio` handler, and
as the rest `sleep 10s`, `detach "Bot gear/Radio"`, `spawn attach "Bot
gear/Radio"` and `say ready`: without the sleep, the `detach` came before
the simulator had shown what the avatar wears after the login, and was
refused as `is not attached`.

| # | Inject | Expected | Result (2026-12-07, OpenSim feccd9cc53) |
|---|---|---|---|
| 731 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-async-runtime --strict` | All pass; the default build runs the 2524 tests of before and the new ones; no `unsafe` and no new dependency | Pass: 2597 tests pass and 1 is ignored: 126 in `russel-bot`, 1089 in `russel-core` (1050 before), 779 in `russel-handlers` (750), 385 in `russel-protocol`, 93 in `russel-web` (90) and 125 in `russel-xmpp` (123). No test body of before changed, but for two unit tests of `startup.rs` that drove `Script::sent` and `answered`, which are gone, rewritten. 108, 117 and 119 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy`; `Cargo.lock` unchanged |
| 732 | `ctl tp 128 128 25 Home`, then `ctl tp 128 128 25 Target` | Each answers on arrival | Pass: `arrived in Home` after 1 s, `arrived in Target` after 4 s; `arrived` spoke for both arrivals |
| 733 | `ctl sit` on the `Seat` | Answers once seated | Pass: `seated on d26dc640-...` within 1 s |
| 734 | `ctl stand`, then two `ctl sit` on the `Seat` 50 ms apart | The first is refused as superseded, the second answers | Pass: `rslbot: superseded by a newer sit command` (status 1) and `control: sit refused: superseded by a newer sit command`; the second `seated on d26dc640-...` |
| 735 | `Rig Owner` sends `hop` | `hop` teleports the avatar to `Home`; `arrived` is silent for that arrival | Pass: `handler hop: acting on im:avatar`, `handler: teleporting to "Home"`, `connected, in region "Home"`, and no `acting on` of `arrived`; `listen.py` got no message; `mode: manual` |
| 736 | The startup script's rest: `sit` the `Seat`, `sleep 5s`, `touch` the `Asker box` | The touch five seconds after the sit; the script ends with the lines it had | Pass: `line 31 answered: seated on ...` at 08:18:56, `line 32: sleep 5s`, `line 32 done` and `control: touched 0100a463-...` at 08:19:01, then `the script is done`; the box said `touched by Sit Bot`. The lines of the head (`line N: ...`, `line N answered: ...`) and of the rest are those of item 210 |
| 737 | `ctl sleep 5s` | Refused at once | Pass: status 1 within 5 ms, `` rslbot: `sleep` is a command of the startup script and of the action of a handler only; sent as a command, it lets no time pass ``, and `control: sleep refused: ...` in the log |
| 738 | `ctl spawn tp 128 128 25 Home` | `spawned` at once; the avatar arrives | Pass: `spawned` (status 0) within 4 ms; `region: Home` once the teleport had ended, some seconds later |
| 739 | In `Home`: `ctl spawn tp 128 128 25 Nowhere` | `spawned`; the log has the refusal | Pass: `spawned`, and in the same second `control: tp refused: region "Nowhere" not found` and `teleport failed: region "Nowhere" not found`. A first try, sent while the teleport of item 738 was still under way, was refused at once: `the avatar is not connected to a region` |
| 740 | `ctl spawn say hello`, then `ctl say hello` | The same answer | Pass: both `ok` with no text, and a `control: said on channel 0: hello` each |
| 741 | `ctl spawn tp 128 128 25 Target`, and `ctl say leaving` and `ctl im "Rig Owner" leaving` right after it | The `say` and the `im` refused while the avatar travels | Pass: `spawned`, then `the avatar is not connected to a region` for both; `region: Target` 4 s later |
| 742 | `Rig Owner` sends `hi`; 20 s later `Rig Owner` and `Rig Alt` send `hi` in the same second | `hello` 3 s after the message; to the two 3 s and 6 s after theirs | Pass: `hi` at 08:20:56 and `hello` at 08:20:59; `hi` of both at 08:21:19, `hello` to `Rig Owner` at 08:21:22 and to `Rig Alt` at 08:21:25 (`handler greet: acting on im:avatar` at 08:21:19 and 08:21:22); both helpers printed the automatic answer |
| 743 | `Rig Owner` sends `slow`; 6 s later `ctl handler slow disable`; 70 s | Nothing is sent | Pass: `handler slow: acting on im:avatar` at 08:21:42, `control: handler slow: disabled` at 08:21:48, and no `late` in the log or at `listen.py` |
| 744 | `Rig Owner` sends `club` | The avatar teleports to `Home`, `arrived` is silent for that arrival, and the `im` after the `spawn tp` is refused while the avatar travels | Pass: `handler club: acting on im:avatar`, `handler: teleporting to "Home"`, then in the same second `handler club: im Rig Owner <7e570000-...> leaving refused: the avatar is not connected to a region`; `connected, in region "Home"` 1 s later and no `acting on` of `arrived`. The run first expected `leaving` before the arrival: the session refuses chat and instant messages while a teleport is under way, which the stand-in of the tests does not model. The specs and the README now say so, and spawn an `attach` before a message (items 745 and 746) |
| 745 | The second run's rest: `sleep 10s`, `detach "Bot gear/Radio"`, `spawn attach "Bot gear/Radio"`, `say ready` | `ready` is said before the Radio shows | Pass: `line 10 answered: spawned`, `control: said on channel 0: ready`, `the script is done`, and only then `control: attaching "Radio" ...` and `is attached to Left Hand`, all at 08:30:38 |
| 746 | `ctl detach "Bot gear/Radio"`; `Rig Owner` sends `radio` (the README's handler) | `putting it on` before the Radio shows | Pass: `handler radio: acting on im:avatar`, `im [im_auto] Rig Owner (Rig Owner): putting it on`, then `control: attaching "Radio" ...` and `is attached to Left Hand`; `listen.py` printed the answer and the attachment |

Not covered on this rig: a `sleep` over a lost session and a login, and
`quit` during a script's `sleep` (unit-tested with `now` set by hand); a
spawned command of a handler that is refused later other than a
teleport; `spawn` through the web interface and the XMPP gateway, which
hand the line on as `ctl` does (tested through a bot with both); a
spawned `sit`. A sit on the seat the avatar already sits on gets no
confirmation from this simulator, with or without this change. Nothing of
this has been tried on Second Life.

## The avatar lookup on the runtime

Run on 2026-12-07 after `im`, `requesttp`, `sendtp`, `addfriend`,
`profile` and `group invite` moved onto the runtime of the bot's own
(`move-avatar-lookup`), with the debug build on a fresh simulator started
on a pipe; `Rig Owner` and `Rig Alt` logged in once with `listen.py`
before the bot did, `group.py as=bot create Builders` made the group, and
`friend.py end` left the bot and `Rig Owner` no friends. The searches the
bot made were counted on the simulator's console with `debug http in 3`,
which logs each `GET .../?page_size=100&names=...` of the
`AvatarPickerSearch` capability; the bot's own log does not show them.
`ctl` is `rslbot ctl` on the run's own socket. The config was
`login_url`, `user`, `password`, `region = "Target"`, `position =
[128.0, 128.0, 25.0]`, `socket = true`, `[logs]` with `im = "im.tsv"`,
and as its startup script the `lift`, `fetch` and `join` handlers of
[More commands in an action](#more-commands-in-an-action), with the list
`trusted` of `Rig Owner`. The bot was restarted before item 751 so that
it knew no name.

Item 754 ran on two more bots, one of this build and one of the commit
before the change (`e11e6eb`), each started fresh, with no handlers and
this startup script, while `listen.py 40 as=alt` was logged in:

```toml
startup = '''
rlv mode on
rlv cmd @sendim=n
spawn im "Rig Alt" one
sendtp rig.alt come over
'''
```

| # | Inject | Expected | Result (2026-12-07, OpenSim feccd9cc53) |
|---|---|---|---|
| 747 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate move-avatar-lookup --strict` | All pass; the default build runs the 2597 tests of before and the new ones; no test body of before changed; no `unsafe` and no new dependency | Pass: 2612 tests pass and 1 is ignored: 126 in `russel-bot`, 1104 in `russel-core` (1089 before; 13 written first against the code as it was, and passing there, and 2 after the move), 779 in `russel-handlers`, 385 in `russel-protocol`, 93 in `russel-web` and 125 in `russel-xmpp`. No line of a test of before changed. 108, 126 and 126 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy` (`cargo clippy -p russel-core` alone has the one of `bot.rs` it had before, from the build without the feature `testing`); `Cargo.lock` unchanged |
| 748 | `ctl im "Rig Owner" are you there?`, `ctl im rig.owner second message`, `ctl im "Nobody Here" hello`, `ctl im` to `Rig Owner`'s UUID | The first two sent, the third refused naming the avatar; the one by UUID sent without a search | Pass: `sent to Rig Owner <7e570000-...-0000000000aa>` twice, `rslbot: the grid knows no avatar named "Nobody Here"` (status 1) and `control: im refused: ...`, `sent to 7e570000-...-0000000000aa`; `listen.py` printed the three messages |
| 749 | `ctl requesttp "Rig Owner" please bring me over`; `ctl sendtp rig.owner come and see` | Asked, and the helper's offer accepted as requested; the offer shows at the helper | Pass: `asked Rig Owner <...> for a teleport`, `teleport offer from Rig Owner <...>: accepted, as requested`, `teleport arrived`; `offered Rig Owner <...> a teleport`, and `listen.py` printed `teleport request from Sit Bot: please bring me over` and `teleport offer from Sit Bot: come and see` |
| 750 | `ctl profile "Rig Owner"`; `ctl spawn im "Rig Owner" known`; `ctl spawn im "Rig Alt" not met`; `ctl group invite Builders "Rig Alt"` | The profile; the `spawn` to the known name answers as `im`, the one to a name not met `spawned`; the invitation answered as sent | Pass: the profile (`id`, `name: Rig Owner`, `online: yes`, `friend: no`, `born: 2026-11-21`) and `control: profile of Rig Owner <...>`; `sent to Rig Owner <...>` and `spawned`, then `im [im_out] Rig Alt (Rig Alt): not met` in the same second; `invited Rig Alt <7e570000-...-0000000000a1> into "Builders" <a43a03de-...>; the grid does not report whether the invitation arrived` |
| 751 | Restarted: `ctl im "Rig Owner" are you there?` and `ctl im rig.owner second message` sent at the same moment | Both reach the helper; one search between them | Pass: both `sent to Rig Owner <...>`, one `GET .../?page_size=100&names=rig%20owner` on the console; `listen.py` printed both. The bot read `second message` first (two clients raced), and sent and logged them in that order |
| 752 | `friend.py await`, and `ctl addfriend "Rig Owner" hello friend` once it waits; `ctl friends`; `ctl addfriend rig.owner again` | The offer goes out and is accepted; the second is refused | Pass: `offered Rig Owner <...> friendship`, `accepted the offer "hello friend"` at the helper and `... accepted the avatar's offer of friendship` in the log; `friends` listed `Rig Owner`; `rslbot: Rig Owner <...> is a friend already` (status 1). A first try sent the offer while `listen.py` still held `Rig Owner`'s session, before `friend.py await` was logged in, and it was not seen |
| 753 | `Rig Owner` sends `take me`, `come here` and `invite me` (`listen.py 12 im=3 text=...`) | `lift` offers a teleport, `fetch` asks for one, `join` invites into `Builders` | Pass: `handler lift: acting on im:avatar`, `control: offered 7e570000-... a teleport` and `teleport offer from Sit Bot: This way` at the helper; `handler fetch: acting on im:avatar`, `control: asked ... for a teleport`, the helper's offer `accepted, as requested`; `handler join: acting on im:avatar` and `group invitation from Sit Bot: ... Builders` at the helper |
| 754 | The startup script above on a bot that has not met `Rig Alt`, of this build and of the one before | The refusal of the `im` naming `sendim` before the line that `Rig Alt` was offered a teleport; one search; the same lines in the same order on both builds | Pass, on both: `startup: line 3 answered: spawned`, `startup: line 4: sendtp rig.alt come over`, `control: im refused: refused by RLV: sendim, held by the operator; ...`, `control: offered Rig Alt <7e570000-...-0000000000a1> a teleport`, `startup: line 4 answered: ...`, all in one second, and one `names=rig%20alt` on the console for each. `listen.py as=alt` printed `teleport offer from Sit Bot: come over` for this build; for the build before, it had not logged in again yet (`already logged in`) |
| 755 | `im.tsv` | An `im_out` row for every message that went out | Pass: `are you there?`, `second message`, `by uuid`, `known` and `not met` (to `Rig Alt`) of the first bot, and the two of item 751, each an `im_out` row; the helper's `pong` answers and the handlers' triggers as `im` rows |

Not covered on this rig: a search that fails or that the grid does not
answer, a Calling Cards folder that does not come or comes after the
session or the simulator changed, and a session lost while a command
waits for a search, its folder or a profile; all of these are
unit-tested, each for all six commands, and the order of three commands
behind one search too. `addfriend "Rig Alt"`, as the plan had it: the
rig's `friend.py await` logs in as `Rig Owner` only, so `addfriend` was
run on `Rig Owner`, and the friendship was ended again at the end. The
run left the `Builders` group of the bot (in memory, gone with the
simulator). Nothing of this has been tried on Second Life.

## The inventory commands on the runtime

Run on 2026-12-07 after `inventory`, `attach`, `wear`, `detach`, `anim`,
`sound` and `tplm` moved onto the runtime of the bot's own
(`move-inventory-commands`), with the debug build on a fresh simulator
started on a pipe. `stock.py` stocked `Bot gear/` before the bot started,
with `Rig landmark` a landmark of 120, 120, 25 in `Target`, and
`listen.py 1500` stood beside the bot for items 758 to 764 (as `Rig
Owner`, which also made the name known to the grid). The bot held no seat
and wore the `Relay` of earlier runs on `Chest`. `ctl` is `rslbot ctl` on
the run's own socket. The config was `login_url`, `user`, `password`,
`region = "Target"`, `position = [128.0, 128.0, 25.0]`, `socket = true`,
and as its startup script the list `trusted` of `Rig Owner` and the
handlers `keep`, `worn`, `dance`, `still` and `bell` of [More commands in
an action](#more-commands-in-an-action), defined but not enabled until
items 764 and 765.

Items 766 and 767 ran on two more bots, one of this build and one of the
commit before the change (`c74473b`, built in a worktree of its own), each
started fresh with no handlers and this startup script, and each stopped
after it was done with the Radio taken off and ten seconds for OpenSim to
save that:

```toml
startup = '''
sleep 10s
attach "Bot gear/Radio" left hand
sleep 3s
anim play "Bot gear/Dance"
anim stop "Bot gear/Dance"
sound "Bot gear/Bell"
inventory -a "Bot gear"
detach left hand
sleep 3s
tplm "Bot gear/Rig landmark"
sleep 5s
spawn attach "Bot gear/Radio"
say ready
'''
```

| # | Inject | Expected | Result (2026-12-07, OpenSim feccd9cc53) |
|---|---|---|---|
| 756 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate move-inventory-commands --strict` | All pass; the default build runs the 2612 tests of before and the new ones; no `unsafe` and no new dependency | Pass: 2639 tests pass and 1 is ignored: 126 in `russel-bot`, 1131 in `russel-core` (1104 before; 25 written first against the code as it was, and passing there, 24 in `commands.rs` and 1 in `bot.rs`, and 2 after the move), 779 in `russel-handlers`, 385 in `russel-protocol`, 93 in `russel-web` and 125 in `russel-xmpp`. 108, 126 and 126 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy` (`cargo clippy -p russel-core` alone has the one of `bot.rs` it had before, from the build without the feature `testing`); `Cargo.lock` unchanged |
| 757 | `git diff` against `c74473b` | No line of a test of before changed in `russel-core`, `russel-handlers`, `russel-web` or `russel-xmpp`; `README.md` and `openspec/specs` untouched | Pass: in `commands.rs` the one change inside the test module is the block of new tests at its end, `bot.rs` gains one test and loses no line, and nothing else under `crates/` changed. The test modules were also compared after each group of the move with their state at the end of the tests written first: the same |
| 758 | Items 84, 85 and 87: `ctl inventory`; `ctl inventory "Bot gear"`, `-n Clothing`, by the folder's UUID, `-n /`; `ctl inventory Nowhere`, `"Bot gear/Radio"`, `-x`, `Objects Clothing` | As those rows | Pass: 92 entries, among them `Bot gear/` with its five items, `Clothing/Default Shirt` as `clothing shirt` and the links of `Current Outfit/`, and `control: inventory: listed 92 entries under My Inventory`; the four listings; the four refusals with status 1, the last two without a job |
| 759 | Items 86 and 88 to 90: `ctl inventory -a "Bot gear"` before and after `ctl attach "Bot gear/Radio" left hand`, `ctl inventory -a Clothing`; `ctl attach <watch> 5`; `ctl attach "Bot gear/Radio" Chest`, `"Bot gear/Dance"`, `"Bot gear/Radio" elbow`, `"Bot gear"`, `/` | As those rows | Pass: nothing, then `<radio> object Left Hand attached Bot gear/Radio`, then nothing; `"Watch" <...> is attached to Left Hand` and both listed on it, the helper printing `bot attachment ... on point 5` for each; the five refusals (`attached to Left Hand already`, `is an animation, not an object`, `"elbow" is not an attachment point`, `no item named "Bot gear" was found in My Inventory`, `My Inventory itself is a folder, not an item`) |
| 760 | Items 91 to 94: `ctl detach left hand` with both on it; `ctl attach "Bot gear/Radio"` after the left hand and after the chest; `ctl detach`, `wear` and `unwear "Bot gear/Radio"`; `ctl detach "Bot gear/Watch"`, a point with nothing on it | As those rows | Pass: `detached "Radio" <...>, "Watch" <...>` in one answer and `gone` for both at the helper; `Left Hand`, then `Chest`; detached, attached to `Chest`, detached; `is not attached`, and `nothing is attached to Spine`. `Chest`, the row's point, had the `Relay` on it on this account, and `detach Chest` took that off as it should (`detached "Relay" <...>`); it was put back with `attach` |
| 761 | Items 97 to 99: `ctl anim play`, `anim stop` twice; `anim play "Bot gear/Radio"`, `anim pause ...`, `anim play`; `ctl sound "Bot gear/Bell"`, `sound "Bot gear/Dance"` | As those rows | Pass: `playing "Dance" <...>`, `stopped ...` twice, and `bot plays 01645eeb-...` then `bot stops 01645eeb-...` at the helper; the three refusals; `played "Bell" <...>` and `bot sound c883968d-... at 128.0 128.0 27.3 gain 1.0`, then `is an animation, not a sound` |
| 762 | Item 102: `kick user Sit Bot bye`, then before the next login `inventory`, `attach`, `wear`, `detach` of an item, of `skin` and of `Body Parts/Default Skin`, `unwear shirt`, `anim play`, `sound`, `tplm` | Each refused, and nothing done after the bot is back | Pass: `the avatar is not connected to a region` for each but `detach skin`, which is refused with `the avatar cannot be without skin; ...`: a kind of body part is refused before the avatar is looked at, as in the build before (the code of that check did not move in front of anything). After the login `inventory -a` listed only what was on before the kick, and the log had no `attaching`, `detaching` or `playing` |
| 763 | Items 424 and 428: in `Target` at 128, 128, `ctl persist`, `ctl tplm "Bot gear/Rig landmark"`, `ctl status`; then, holding again after `ctl home`, `ctl tplm "Bot gear/Radio"`, `"Bot gear/Nowhere"`, `tplm` with no and with two arguments | As those rows | Pass: `arrived in Target`, `position: 120, 120, 24.77`, `mode: manual`, and in the log `control: teleporting to the landmark "Rig landmark" <...>`, `placement: manual; ...`, `teleport arrived`; the four refusals, and `mode: holding` after them |
| 764 | Item 728: `ctl handler keep enable`, `ctl handler worn enable`; `ctl attach "Bot gear/Radio"`, then `ctl detach "Bot gear/Radio"` | `worn` speaks for the operator's attachment; after the detach `keep` attaches the Radio again, and `worn` is silent for that | Pass: `is attached to Chest`, `handler worn: acting on attachment:attached` and `autoresponse ...: attached` at the helper; then `detached "Radio"`, `handler keep: acting on attachment:detached`, `control: attaching "Radio" ... to the point it was last on`, `is attached to Chest`, and no second `acting on` of `worn` |
| 765 | Item 729: `dance`, `still` and `bell` enabled; `Rig Owner` sends `dance`, `stop` and `bell` (`listen.py 6 im=1 text=...`, one after the other) | `dance` starts `Bot gear/Dance`, `still` stops it, `bell` plays `Bot gear/Bell` | Pass: `handler dance: acting on im:avatar`, `control: playing "Dance" <...>` and `bot plays 01645eeb-...` at the helper beside the standing animation; `control: stopped "Dance"` and only the standing animation left; `control: played "Bell" <...>` and `bot sound c883968d-... gain 1.0` |
| 766 | Item 745, as the end of the script above: `spawn attach "Bot gear/Radio"`, `say ready` | `ready` is said before the Radio shows | Pass, on both builds: `line 12 answered: spawned`, `control: said on channel 0: ready`, `the script is done`, then `control: attaching "Radio" ...` and `is attached to Left Hand` |
| 767 | The script above on a bot of this build and on one of the build before | The same lines of `control:`, `handler:` and `startup:` in the same order | Pass: the same 42 lines on both, from `startup: the avatar is in place` through the attach to `Left Hand`, the animation, the sound, the one-line listing, `detaching "Radio" ... from Left Hand`, `teleporting to the landmark ...` and `line 10 answered: arrived in Target`, to the spawned attach and the `detach` of the cleanup. A first try stopped at line 2 on both builds alike, `is attached to Chest already`: the Radio had been taken off just before the bot quit, and OpenSim had not saved that yet |
| 768 | `ctl inventory`, `ctl anim play "Bot gear/Dance"` and `ctl sound "Bot gear/Bell"` sent at the same moment | Each answered with its own answer | Pass: the 92 entries with status 0, `playing "Dance" <...>` and `played "Bell" <...>`, and their three `control:` lines |

Not covered on this rig: a worker that fails, is slow or is given up on;
a simulator that changes or a session that is lost while a command waits
for its job, its object or its objects; an attach the simulator does not
carry out, or that a newer one supersedes; clothing and body parts, which
OpenSim leaves to the viewer, and with them the second job of `wear` and
of `detach`; and the link in the Current Outfit folder. All of these are
unit-tested, each way a wait for a job ends for each of the eleven waits,
and a lost session at every wait of the seven commands. Nothing of this
has been tried on Second Life.

## The scans, friends and profiles on the runtime

Run on 2026-12-07 after `scan`, `scan avatars`, `friends` and `profile`
moved onto the runtime of the bot's own (`move-scan-commands`), with the
debug build on a fresh simulator started on a pipe. `listen.py 5` logged
`Rig Owner` in once before the bot did, so that the grid knew the name,
and `friend.py make` made the friendship for items 218 to 236. `ctl` is
`rslbot ctl` on the run's own socket. The config was `login_url`, `user`,
`password`, `region = "Target"`, `position = [128.0, 128.0, 25.0]`,
`socket = true` and a `[web]` table with `listen`, run with `--verbose`
for items 771 to 781. The region held the prims of the earlier runs:
thirteen within 32 m of the bot (among them `Vendor` with its child
`Buy`, `Garden Seat` described `Sit here`, `Bench PH`, `Button`
described `Teleporter`, `Sofa`, and a `Relay box` of `Sit Bot`'s) and
`Far lamp` 86 m away; they stand for the bench, the button, the sofa and
the lamp of the rows. The bot wore the `Relay` of earlier runs on `Chest`.

Item 782 ran on two more bots, one of this build and one of the commit
before the change (`336eddc`, built in a worktree of its own), each
started fresh with no handlers and this startup script, while `listen.py
1500 at=131,128,25` stood beside the bot and the bot and `Rig Owner` were
friends:

```toml
startup = '''
scan 10
scan avatars
friends
profile "Rig Owner"
spawn scan 96
say ready
'''
```

| # | Inject | Expected | Result (2026-12-07, OpenSim feccd9cc53) |
|---|---|---|---|
| 769 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate move-scan-commands --strict` | All pass; the default build runs the 2639 tests of before and the new ones; no `unsafe` and no new dependency | Pass: 2657 tests pass and 1 is ignored: 126 in `russel-bot`, 1149 in `russel-core` (1131 before; 16 written first against the code as it was, and passing there, 15 in `commands.rs` and 1 in `bot.rs`, and 2 after the move), 779 in `russel-handlers`, 385 in `russel-protocol`, 93 in `russel-web` and 125 in `russel-xmpp`. 108, 126 and 126 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy` (`cargo clippy -p russel-core` alone has the one of `bot.rs` it had before, from the build without the feature `testing`); `Cargo.lock` unchanged |
| 770 | `git diff` against `336eddc` | No line of a test of before changed in `russel-core`, `russel-handlers`, `russel-web` or `russel-xmpp`; `README.md` and `openspec/specs` untouched | Pass with one line, agreed before it was made: `the_six_commands_end_with_the_session_at_each_of_their_waits` counted one task where `addfriend` waits for its folder and `profile` for the grid's answer, the profile then waiting in a table of its own; `profile` is a task to its end now, and the count is 2. What that test checks of the two commands is unchanged. Otherwise the one change inside the test module of `commands.rs` is the block of new tests at its end, `bot.rs` gains one test and loses no line, and nothing else under `crates/` changed. The test modules were also compared after group 2 of the move with their state at the end of the tests written first: the same |
| 771 | Items 186 to 191: the first `ctl scan` of the stay, `ctl scan` again; `ctl scan 5`, `ctl scan 200`; `ctl touch <lamp>`, `ctl scan`; `ctl scan -n bench`, `--name "garden s"`, `-d tele`; `ctl scan -o "rig owner"`, `-o <Rig Owner's UUID>`, `-o "Nobody Here"` | As those rows | Pass: the first answered after 3.0 s with the thirteen lines, after one `AgentThrottle`, one `ObjectSelect` and one `ObjectDeselect`, and no avatar; the second in 0.01 s; eight lines within 5 m; `scan distance raised to 200 m` and `Far lamp` at 86.0 after 3.0 s; `touched`, and the bare scan lists the lamp; `Bench PH`, `Garden Seat`, `Button`; thirteen lines twice (all but the bot's own `Relay box`), then nothing, status 0 |
| 772 | Items 194 and 195: `ctl attach "Bot gear/Radio" "left hand"`, `ctl scan -a`, `ctl scan`, `ctl scan -a -c`; `ctl scan -x`, `-n`, `0`, `10 20` | As those rows | Pass: the radio at `0.0` with `attachment` after 2.3 s, the scan waiting for the properties of what was just attached; not listed without `-a`; with `-a -c` its parts `Volume up` and `Case` too. Status 1 for each of the four, naming the argument, `control: scan refused: ...` in the log, and nothing sent but the `AgentUpdate`s |
| 773 | Item 196: in `Home` 20 s after a teleport there, `ctl scan 96 &` and at once `ctl tp 128 128 25 Target`; `ctl scan` in `Target` | As that row | Pass: `scanning for objects within 32 m`, `scan distance raised to 96 m`, the teleport, then `control: scan refused: the avatar left the region` and status 1; in `Target` `scan: 13 listed within 32 m` |
| 774 | Item 197: `kick user Sit Bot bye`, then before the next login `ctl scan`, `scan 96 -s`, `friends`, `scan avatars` and `profile <Rig Owner's UUID>`. After the login, `ctl scan`, the first of the stay, and `kick user Sit Bot bye` half a second later | Status 1, `the avatar is not connected to a region`, each; then the waiting scan refused as the session goes | Pass: the five refusals and their five `refused` lines; `control: scan refused: the session was lost` and status 1, 0.5 s after the scan was given, then `session lost: kicked: bye` |
| 775 | Item 198: `ctl rlv mode on`, `ctl rlv mode override`, `ctl scan`, `ctl rlv status` | The scan is answered; the mode as on the build before | Pass: the thirteen lines, and `rlv: on`. The row's `rlv: override` still is of 2026-11-21: a scan uses the override up since the restrictions on scans came. The build before (`336eddc`) gives `rlv: on` too |
| 776 | Items 417 to 421: `ctl scan --of <vendor>`; `-t --of`, `--position --of`; `--of <buy>`; `--of chair`, `20 --of`, `scan avatars --of <vendor>`; the Radio on the left hand, `--of` its item, the bot's own UUID, and the item of `Watch`, which is not attached | As those rows | Pass: `<buy> 1.8 scripted,touch,child ... Rig Owner Buy`; that line twice, the second with `128,128,26`; nothing; the three refusals; `Volume up` and `Case` with `attachment,child`; the radio's root prim and the `Relay`; nothing, status 0 |
| 777 | Items 218 and 219: the login after `friend.py make`; alone in the region `ctl scan avatars`, `ctl friends`, `ctl profile "Rig Owner"` | As those rows | Pass: `the grid lists 1 friend of the avatar`; nothing; `offline`, named (the name was known from the scans' owners); the profile with `online: no`, `friend: yes` and `born: 2026-11-21`, over UDP (`the simulator has no profile service`) |
| 778 | Items 220 to 223: `listen.py 900 at=131,128,25`; `ctl scan avatars` twice, `ctl friends`; `scan avatars whisper`, `chat`, `shout`, `50`, `2`; `ctl profile "Rig Owner"`, `ctl profile <its UUID>`; `ctl profile Nobody Here` | As those rows | Pass: `3.3 131,128,26 Rig Owner Rig Owner` twice in 0.01 s; `online`; listed by the first four, not by `2`; both profiles with `online: yes`, `friend: yes` in 0.26 s, three `AvatarPropertiesRequest` in all for the three profiles of items 777 and 778; `the grid knows no avatar named "Nobody Here"` with no request |
| 779 | Item 225: stop `listen.py`; `ctl friends`; `ctl scan avatars` | As that row | Pass: `offline` once `OfflineNotification` came, 58 s after the helper was killed without logging out; gone from `scan avatars` 3 s after that, with the `KillObject` |
| 780 | Items 227 to 229 and 232: `@shownames=n`, `scan avatars`, `scan 3`, `scan -o "Rig Owner"`; `@shownames:<Rig Owner>=add` and the same three; `@clear`, `@shownearby=n`, `scan avatars chat`; `@clear`, `@showminimap=n`, `scan avatars`; `@clear`, `@shownearby=n,shownames=n`, `rlv mode override`, `scan avatars`, `rlv status`, `scan avatars` | As those rows | Pass: `? 3.3 131,128,26 ? ?`, the objects with `?` owners, `-o` refused naming `shownames`; `Rig Owner` in full in both scans, `-o` still refused; refused naming `shownearby`; `?` as the position, the names kept; listed in full, `rlv: on`, refused naming `shownearby` |
| 781 | Item 236: `friend.py end`; `ctl friends`; `ctl profile "Rig Owner"` | As that row | Pass: `... ended the friendship with the avatar`; nothing; `friend: no` (and `online: yes`, as in that row) |
| 782 | The script above on a bot of this build and on one of the build before | The same lines of `control:` and `startup:` in the same order | Pass: the same 20 lines on both: each line given and answered, `control: scan 10: 13 listed within 10 m`, `scan avatars: 1 listed`, `friends: 1 listed, 1 online`, `profile of Rig Owner <...>`, `line 5 answered: spawned`, `said on channel 0: ready`, `the script is done`, and then `control: scan 96: 14 listed within 96 m` |
| 783 | Once a first `ctl scan` of the stay is answered, `ctl scan`, `ctl scan avatars`, `ctl friends` and `ctl profile "Rig Owner"` sent at the same moment | Each answered with its own answer; one line each in the log | Pass: the thirteen lines, `Rig Owner` at 3.3, `online`, the profile; `control: scan`, `scan avatars`, `friends` and `profile of` once each, all in one second |
| 784 | The page of the web interface open on its Local chat tab for a minute, then on its IM tab for a minute | The page's own `scan avatars` and `friends` are answered, and the log has no line for them | Pass: ten commands of the page's own on Local chat, answered with `Rig Owner`'s line, and two on IM, answered with the friend `online`; nothing in the log in those two minutes. The page was in a hidden pane of the browser, as a background page |

The rig was left as it was before: the Radio taken off again, and no
friendship between the bot and `Rig Owner`.

Not covered on this rig: a simulator that does not settle or gives no
properties within the thirty seconds; a name service that does not
answer; a grid that does not answer for a profile; a session lost while
a `scan avatars`, a `friends` or a `profile` waits (the object scan's is
item 774; the other three are answered at their first look on this rig,
before a kick can come); and a handler's command of the four, which
nothing gives today. All of these are unit-tested: each of the four
ended by a lost session before its first look and after one, `profile`
at the search for its name too, the order in which one look answers and
one call refuses the four kinds, and what a handler's and the page's
commands write. Nothing of this has been tried on Second Life.

## The payments and the touch on the runtime

Run on 2026-12-07 after `pay`, `prices`, `payees` and `touch` moved onto
the runtime of the bot's own (`move-payment-commands`), with the debug
build on a fresh simulator started on a pipe, the money module enabled
(`[RIG MONEY]: enabled; every avatar starts with L$1000`). `listen.py 3`
logged `Rig Owner` and `Rig Alt` in once before the bot did, so that the
grid knew their names. `ctl` is `rslbot ctl` on the run's own socket. In
`Target`, rezzed for the run and deleted on the console after it: `Hat
Vendor` of `Rig Owner` (`payee.py --name "Hat Vendor" --price hide --east
4 --north 0 100 250`), `Tip Jar` of `Rig Alt` (`payee.py --name "Tip Jar"
--as alt --east 8 --north 0 1 5 10 20`), the `Payee box` of `payee.py`, a
plain prim `Bench` (`rezprim.py name="Bench" east=2`), a `Touch box`
(`rezprim.py name="Touch box" touch east=-2`) for the box of item 37 and
a `Where box` (`rezprim.py name="Where box" where east=-4`) for the box of
items 497 and 498. The bot wore the `Relay` of earlier runs on `Chest`.

Items 787 to 795 ran on one bot of this build, with `--verbose`: the
config `login_url`, `user`, `password`, `region = "Target"`, `position =
[128.0, 128.0, 25.0]`, `socket = true`, a fresh transactions file,
`[payments]` with `perms = ["ctl", "handler"]` and `limit = 5000`, and as
startup script the handlers `paid`, `box` and `late` of [Handlers for
money](#handlers-for-money); the handlers of items 790 and 791 were made
with `ctl`.

Items 796 and 797 each ran on two more bots, one of this build and one of
the commit before the change (`fa27268`, built in a worktree of its own),
each started fresh, with `perms = ["ctl"]`, no handlers and a fresh
transactions file. For item 796 `rigmoney set` gave `Sit Bot`, `Rig Alt`
and `Rig Owner` L$1000 each before each bot started, and the startup
script was this one (the UUIDs of the vendor and the jar written out):

```toml
startup = '''
pay 25 avatar "Rig Alt"
pay 25 avatar 7e570000-0000-4000-8000-0000000000aa
prices <Hat Vendor>
pay 10 object <Tip Jar>
payees
touch <Hat Vendor>
spawn pay 5 avatar rig.alt
say ready
'''
```

| # | Inject | Expected | Result (2026-12-07, OpenSim feccd9cc53) |
|---|---|---|---|
| 785 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate move-payment-commands --strict` | All pass; the default build runs the 2657 tests of before and the new ones; no `unsafe` and no new dependency | Pass: 2689 tests pass and 1 is ignored: 126 in `russel-bot`, 1181 in `russel-core` (1149 before; 29 written first against the code as it was, and passing there, 22 in `commands/pay/tests.rs`, 5 in `commands.rs` and 2 in `bot.rs`, and 3 after the move, in `commands/pay/tests.rs`), 779 in `russel-handlers`, 385 in `russel-protocol`, 93 in `russel-web` and 125 in `russel-xmpp`. 108, 117 and 119 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy` (`cargo clippy -p russel-core` alone has the one of `bot.rs` it had before, from the build without the feature `testing`); `Cargo.lock` unchanged |
| 786 | `git diff` against `fa27268` | No line of a test of before changed in `russel-core`, `russel-handlers`, `russel-web` or `russel-xmpp`; `README.md` and `openspec/specs` untouched | Pass: the test modules gain the new tests at their ends and lose no line; under `crates/` only `bot.rs`, `commands.rs`, `commands/group.rs` (the fee of a group no longer hands its reply to `pay_fee`), `commands/pay.rs` and `commands/pay/tests.rs` changed. The 29 tests written first were later given type aliases for `clippy` and formatted by `cargo fmt`; what they check is unchanged |
| 787 | Items 285 and 640: `ctl pay 25 avatar rig.alt`, `ctl pay 25 avatar <Rig Alt's UUID>`, `ctl pay 1 avatar Rig Owner` | As those rows | Pass: `paid L$25 to Rig Alt <7e57...a1>; the balance is L$975`, then L$950, then `paid L$1 to Rig Owner <7e57...aa>; the balance is L$949`, the name in two words read as one; for each `ctl: pay ...: sent`, `...: made`, then `handler paid: acting on money:paid` and its line in local chat; no line of `box` |
| 788 | Items 286 to 288 and 641: `ctl pay 10 object <Tip Jar>`; `ctl pay 120` and `ctl pay 250 object <Hat Vendor>`; `ctl prices` of the vendor and of the jar; `ctl pay 7 object <Payee box>` | As those rows | Pass: `paid L$10 to Tip Jar <...> of Rig Alt <...>` and the jar's `paid L$10 by Sit Bot (...)`; `... does not take L$120: it offers L$100, L$250 and no other amount`, then `paid L$250 to Hat Vendor ... of Rig Owner ...`; the vendor's four lines with `prices: 100, 250`, `other amounts: no`, the jar's with `prices: 1, 5, 10, 20`, `other amounts: yes`; L$7 paid, `handler box: acting on money:paid` and `the box Payee box was paid` |
| 789 | Items 290 and 291: `ctl pay 10 object <Bench>`, `ctl prices <Bench>`; an object that does not exist; `pay 10 avatar "Sit Bot"`, `"Nobody Here"`, `<Tip Jar>`; `pay 2000 avatar rig.alt` with L$682; `pay 0 ...`, `pay 10.5 ...`, `pay 10 rig.alt`, `pay 10 object "Tip Jar"` | As those rows | Pass, each, with nothing paid: `does not take money` twice; after `scanning for objects within 32 m`, 10.0 s, `... is not known to the bot; it must exist and be within 32 m of the avatar`; `cannot pay itself`; `no avatar named "Nobody Here"`; `no avatar by the UUID ...; an object is paid with \`pay AMOUNT object UUID\``; `the avatar has L$682, less than L$2000`; the two amounts, the two forms and the UUID as `control: bad command: ...` |
| 790 | Items 294 and 654: `rigmoney silent on`; `ctl pay 15 avatar rig.alt`; then `first` and `second` made for `im:avatar`, paying L$3 and L$4 to `rig.owner`; `listen.py 4 im=1 text=go`; 30 s | As those rows | Pass: status 1 after 15.0 s, `... was sent, but the grid has not confirmed it within 15 s; it counts as paid ...`, `limit: L$4667`, an `unconfirmed` row with an empty balance and 15 counted, `handler late: acting on money:unconfirmed`. Then `pay L$3 ...: sent` at 19:48:54 with `second: acting on im:avatar` beside it; at 19:49:09 `pay L$3 ...: not confirmed`, `pay L$4 ...: sent`, `late` acting, and `handler first: pay 3 avatar rig.owner refused: the payment of L$3 ... was sent, but the grid has not confirmed it within 15 s; ...`; at 19:49:24 the same for L$4 and `second` |
| 791 | Items 652 and 653: `rigmoney silent off`; `first` and `second` disabled; the handler `jar` for `im:avatar` with the test `$ev.text == box` and the action `pay 5 object <Payee box>`, `listen.py 4 im=1 text=nope`, then `text=box`; `jar` disabled, `first` and `second` made for `money:received` (`first` paying `$ev.party.Avatar` L$3, `second` `rig.owner` L$4); `pay.py 10` | As those rows | Pass: nothing for `nope`; for `box` `handler jar: acting on im:avatar`, `handler: pay L$5 to Payee box <...> of Rig Owner <...>: sent, ...` and `...: made`, the box saying `paid L$5 by Sit Bot (...)`, a row of type 5008. Then both act on the payment; `pay L$3 ...: made`, and only then `pay L$4 ...: sent` and `...: made`; `pay.py` printed `Sit Bot paid you L$3.` and then `L$4.` |
| 792 | Item 300: `rigmoney silent on`; `ctl pay 9 avatar rig.alt`; two seconds later `ctl quit` | As that row | Pass: status 1 after 2.0 s, `... was sent, but the bot stopped before the grid confirmed it; it counts as paid ...`; `ctl: pay ...: not confirmed: the bot stopped before the grid confirmed it` and `late` acting before `stop requested; logging out`; the `unconfirmed` row |
| 793 | Items 37, 38, 497 and 498: `ctl touch <Touch box>` twice; `ctl touch` with a UUID that does not exist; `ctl touch <Where box>`, `... --face 2 --at 0.5,0.9`, `ctl touch --at 0.25,0.75 <Where box>` | As those rows | Pass: status 0 twice, `Touched.` each time; the one `RequestMultipleObjects` of the stay was sent for the scan of item 789, before the touches, and none for them; status 1, `... is not known to the bot; it must exist and be within 32 m of the avatar` (the stay's scan had been made by item 789, so no new one); `Touched face 0 at 50,50.`, `Touched face 2 at 50,90.`, `Touched face 0 at 25,75.` |
| 794 | Item 247: `ctl attach "Bot gear/Radio"`; `ctl inventory -a`; `ctl touch <the item's UUID>`; `ctl detach <it>`; `ctl touch <it>` again | As that row | Pass: `control: touched f23fce24-...`, the radio's root prim and not the item; then `object 41bf5439-... is not known to the bot` |
| 795 | With `first` and `second` disabled and the module talking: two `ctl pay`, L$6 to `rig.alt` and L$8 to `rig.owner`, sent at the same moment | One paid; the other refused naming it | Pass: `paid L$6 to Rig Alt <...>; the balance is L$637`; `a payment is under way: L$6 to Rig Alt <7e57...a1>; wait for its answer`, status 1, and `ctl: pay refused: ...` between the first one's `sent` and `made` |
| 796 | The script above on a bot of this build and on one of the build before | The same lines of the script's commands in the same order; the transactions files the same but for their times | Pass: the same 36 lines of `startup:`, `ctl:`, `control:`, `scanning` and `transaction` on both: the two avatars paid, `scanning for objects within 32 m` for the `prices`, its four fields on one line, the jar paid, `ctl: payees: listed 0`, `control: touched <Hat Vendor>`, `line 7 answered: spawned`, `said on channel 0: ready`, `the script is done`, then the L$5 made. The whole logs differed only in the circuit code and in where `groups: the grid lists 0 groups ...`, which the grid answers in its own time, fell between two lines of the first payment. The five rows the same but for the time |
| 797 | On a bot of each build, fresh, as its first command `ctl touch <Touch box>`, then the refusals of item 789 | The same answers and the same log lines on both | Pass: the same answers and statuses, and the same 15 lines: `scanning for objects within 32 m`, `control: looking for <Touch box> to touch it`, `control: touched ...`; the refusals as in item 789, but for `pay 2000` (`ctl: pay L$2000 to Rig Alt <...> refused: ...`, as `rig.alt` was searched for first) and the object that does not exist (`ctl: pay refused: ...`, the stay's scan being made by then) |

The rig was left as it was before: the six objects deleted on the
console, and the Radio back in the inventory. The money module's
balances are forgotten when the simulator stops.

Not covered on this rig: a search or a name service that does not answer
(the rig's answers within the second); an object described late or never
within the look; a simulator that does not say what an object offers (the
rig answers every `RequestPayPrice`); a session lost while a `pay`, a
`prices`, a `payees` or a `touch` waits (each is answered before a kick
can come); a restriction that changes while a `touch` looks; and the fee
of a group, which this change leaves as it is. All of these but the fee
are unit-tested: each wait of the three payment commands and of `touch`
ended by each of its ends, a session lost at every wait, a stop, the
order in which one report, one name, one deadline or one lost session
answers the commands that wait on it, a `touch` decided by the
restrictions in force when its object is described, and what a handler's
and the page's commands write. Nothing of this has been tried on Second
Life.

## The groups on the runtime

Run on 2026-12-07 after the `group` commands and `accept group` moved onto
the runtime of the bot's own (`move-group-commands`), with the debug build
on a fresh simulator started on a pipe, the money module enabled. The
simulator being new, `Rig Owner` made the groups again with `group.py
create`: `Builders` (open, free), `Dancers` (open, L$250), `Fishers`
(open, L$900), `Closed` (closed, free) and `Free` (open, free). `ctl` is
`rslbot ctl` on the run's own socket.

Items 800 to 810 ran on one bot of this build: the config `login_url`,
`user`, `password`, `region = "Target"`, `position = [128.0, 128.0,
25.0]`, `socket = true`, `[web]` on 127.0.0.1 without a password, the
four log files, `[payments]` with `limit = 1000` and `perms = ["ctl",
"web"]`, and as startup script the handler `door` of [Handlers for group
chat](#handlers-for-group-chat). Free groups stand in for `Dancers` where
the rows of before left and joined it free: `Free` in items 808 and 812.

Items 811 and 812 each ran on two more bots, one of this build and one of
the commit before the change (`0aa5fc0`, built in a worktree of its own),
each started fresh, with `perms = ["ctl"]`, no handlers and fresh log
files. Before each, the avatar was in `Builders` alone (`group.py eject
Free`) and `rigmoney set Sit Bot 1000` gave it its L$1000. The startup
script (the UUIDs of `Fishers`, `Free` and `Dancers` written out):

```toml
startup = '''
group list
group info Builders
group info <Fishers>
group join <Free>
group join <Dancers> --pay 250
group activate Dancers
group chat Builders first line of the script
group chat Builders second line of the script
group leave Free
group leave Dancers
spawn group join <Free>
say ready
'''
```

| # | Inject | Expected | Result (2026-12-07, OpenSim feccd9cc53) |
|---|---|---|---|
| 798 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate move-group-commands --strict` | All pass; the default build runs the 2689 tests of before and the new ones; no `unsafe` and no new dependency | Pass: 2715 tests pass and 1 is ignored: 126 in `russel-bot`, 1207 in `russel-core` (1181 before; 24 written first against the code as it was, and passing there, 23 in `commands/group/tests.rs` and 1 in `bot.rs`, and 2 after the move, in `commands/group/tests.rs`), 779 in `russel-handlers`, 385 in `russel-protocol`, 93 in `russel-web` and 125 in `russel-xmpp`. 108, 117 and 119 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy` (`cargo clippy -p russel-core` alone has the one of `bot.rs` it had before); `Cargo.lock` unchanged |
| 799 | `git diff` against `0aa5fc0` | No line of a test of before changed in `russel-core`, `russel-handlers`, `russel-web` or `russel-xmpp`; `README.md`, `rt.rs` and `openspec/specs` untouched | Pass: the test modules gain the new tests at their ends and lose no line; under `crates/` only `bot.rs`, `commands.rs`, `commands/group.rs`, `commands/group/tests.rs` and `commands/pay.rs` changed, the last in `pay_fee` alone (it takes the origin and the interface of the command it pays for). The `via` of `Commands`, which nothing read any more, is gone |
| 800 | Items 317 to 320: the start; `group.py invite Builders`, `ctl group invitations`, `ctl perms status`; `ctl accept group builders`, `ctl group list`; `ctl group activate Builders`, `ctl group info Builders` | As those rows | Pass: `groups: the grid lists 0 groups of the avatar; no group is active` and an empty list; the invitation waiting with `rslbot ctl accept group <uuid>`, its line in `group invitations`, `group: none` and the `waiting:` line; `control: accept group: invitation from Rig Owner <...aa> into "Builders" <...>: sent`, the list, then `...: confirmed` and `joined "Builders" <...>, invited by Rig Owner <...aa>`, Builders `active,notices`; `... is the active group now, with the title "Member of Builders"` and the profile lines, `members: 1`, `member: yes` |
| 801 | Items 321 and 322: `group.py listen 20`; `ctl group chat Builders hello from the bot`, then `second line`; `group.py as=alt join <Builders>`, `as=alt say Builders anyone around?`, then `hello` | As those rows | Pass: `groups: entering the chat session of "Builders" <...>`, a second later `in the chat session`, then `control: group chat in "Builders" <...>: sent` for each line; the listener printed the first `(first line, as an event)` and the second plain; two `chat_out` rows and two `chat` rows of `Rig Alt`, nothing said back |
| 802 | Items 325 and 326: `ctl group join Dancers`; `ctl group join <Dancers>`; `--pay 100`; `--pay 300`; `ctl group join <Fishers> --pay 900`; `<Closed>`; `<Dancers>` | As those rows | Pass: `a group is joined by its UUID, not "Dancers"` as a bad command; `costs L$250; give --pay 250`; `more than the L$100 of --pay`; `ctl: join, paying L$250 to the group "Dancers" <...>: sent, counted against the limit (left: L$750)`, the report, the list and `ctl: group join ...: confirmed`, answered `joined "Dancers" <...>; paid L$250, the balance is L$750` (the report came before the list this time); a `paid` row `250 750 250 1004 <Dancers>`; `the avatar has L$750, less than L$900`; `takes an invitation: its enrollment is closed`; `the avatar is in "Dancers" <...> already`, each with its `control: group join refused:` line |
| 803 | Items 327 to 330 and the first half of 697: `ctl perms autoaccept group "Rig Owner"`, `group.py invite Free`; `ctl perms revoke group all`, `group.py invite Closed`, `ctl decline group closed`; `group.py eject Builders`; `ctl group invite Free "Rig Alt"`; `ctl group chat Nonexistent hi` | As those rows | Pass: `handler accept-group: acting on request:group`, `groups: the avatar is in "Free" <...> now`, `handler accept-group: invitation from Rig Owner <...aa> into "Free" <...>: accepted`; the invitation into `Closed` waits, is listed and declined (`control: decline group: ...: declined`), none listed after; the ejection's instant message and `groups: the avatar is no longer in "Builders" <...>`, the list with Dancers and Free; `the avatar may not invite into "Free" <...>`; `the avatar is in no group named "Nonexistent"` |
| 804 | Item 331: `ctl quit`, start again; `ctl group list` | As that row | Pass: `groups: the grid lists 2 groups of the avatar; no group is active`, Builders and Free |
| 805 | Items 332 and 333 at `/#groups`: an invitation into `Closed` waiting, `group.py say Free 'hello <b>bold</b> & co'` and a notice in Free with two lines; `hi from the page` and Enter; "Info"; "Reject"; 360 px wide; "Activate" on Dancers | As those rows | Pass: the tab marked `An invitation waits`, the row with "Accept" and "Reject", Free `active`; the markup as text, the notice set apart with its two lines; the line as the avatar's own and a `chat_out` row, with `control: group chat in "Free" <...>: sent`; the info with `Title: Member of Free`; the row and the mark gone, `control: decline group: ...: declined`; page width 360; Dancers marked active and `control: group activate "Dancers" <...>: the active group now` |
| 806 | Item 335: "Leave" on Dancers, Escape; "Leave", "Cancel"; "Leave" and the dialog's "Leave" | As that row | Pass: the dialog names Dancers and its UUID, says joining again may take an invitation or a fee, "Cancel" focused; no `group leave` line until the dialog's "Leave", then `control: group leave "Dancers" <...>: sent`, the drop and `...: confirmed` in the same second; Dancers kept by its name as `not a member`, without "Leave" |
| 807 | Items 338 to 340: `ctl group chat Builders before leaving`, `ctl group leave Builders` and at once `ctl group list`; `group.py say Builders said after the leave`, `ctl group join <Builders>`, `ctl group chat Builders back again`; `ctl group leave Build`, `<a UUID of no group>`, `ctl group leave` | As those rows | Pass: `left "Builders" <...>` and the list without Builders and nothing `active`; no row for the line said after the leave; `joined "Builders" <...>` and `entering the chat session` anew, then `in the chat session`; `the avatar is in no group named "Build"`, `the avatar is not in the group <uuid>`, `` `group leave` takes a group ``, status 1 each |
| 808 | Items 341 to 343: `ctl rlv mode on`, `ctl rlv cmd @setgroup=n`, `ctl group activate none`, `ctl group leave Free`, `ctl rlv reset`; `ctl group join <Free> && ctl group activate Free` seven seconds after it; three rounds of `group join <Free>`, `group activate Free`, `group leave Free` with no pause | As those rows | Pass: `refused by RLV: setgroup, held by the operator`, the leave carried out; joined and activated; each command of the three rounds answered as carried out, the joins, activations and leaves logged as `sent` and `confirmed` within the second they were given, and `group list` 8 s later without Free and with nothing active, as on the grid |
| 809 | Item 622: `group.py listen 22`; `listen.py 10 as=alt say=3 'text=!group'` | As that row | Pass: `handler door: acting on chat:say`, `groups: entering the chat session of "Builders" <...>`, `in the chat session` and `group [chat_out] Builders: Sit Bot (Sit Bot): somebody asked for the group`; the listener printed it `(first line, as an event)`; no `control:` line for it |
| 810 | The rest of item 697: items 318 and 319 with `accept-group` made by item 803 | As that row | Pass: `accept-group` in `handler list`; with nothing auto-accepted the invitation into `Builders` waits, `group: none`, and `accept group builders` answers `joined "Builders" <...>, invited by Rig Owner <...aa>` |
| 811 | The script above on a bot of this build and on one of the build before | The same lines of the script's commands in the same order; the group and transactions files the same but for their times | Pass: the same 87 lines from the login on, but for the circuit code and for one line, `groups: the active group is "Free" <...> now`, which the grid sends in its own time, before the list on one build and after it on the other. On both: `line 4 answered: joined "Free" <...>`, the fee `sent`, the list, `confirmed` and `line 5 answered: joined "Dancers" <...>; the fee of L$250 counts as paid, as the grid has not reported it yet`, the report after it; `entering` and `in the chat session of "Builders"` once for the two lines; `line 11 answered: spawned`, `said on channel 0: ready`, `the script is done`, then the spawned join `confirmed`. The two `chat_out` rows and the `paid` row of L$250 the same but for the time |
| 812 | On each of those bots after the script, the avatar in `Free` by the spawned join: three rounds of `ctl group join <Free>`, `ctl group activate Free` and `ctl group leave Free` with no pause | The same answers on both | Pass: the same nine answers and statuses: `the avatar is in "Free" <...> already` (status 1) first, then activated, left, and twice joined, activated, left; the same 21 log lines in the same order |

The simulator was stopped after the run, and its groups with it.

Not covered on this rig: a grid that does not list the groups or does not
answer for the active group (the rig answers each within the second); a
join or a leave the grid refuses (OpenSim refuses neither: items 345 and
346 met them on Second Life); an invitation with a fee and a fee the grid
fails (Groups V2 offers none and takes the fee whenever it lets an avatar
join); a session the grid does not let the avatar into (OpenSim lets the
avatar into every session of its groups); a session lost while a command
waits (each is answered before a kick can come); and an ejection the grid
does not tell of, which is Second Life's (item 344). All of these are
unit-tested: each wait of the `group` commands and of `accept group`
ended by each of its ends, a session lost at every wait, the order in
which one list, one profile, one deadline or one lost session answers the
commands that wait on it, the lines that wait for a session said or
refused in the order they were given, and what a handler's and the page's
commands write. Nothing of this has been tried on Second Life.

## The requests on the runtime

Run on 2026-12-07 after `accept` and `decline` of every kind but `group`
moved onto the runtime of the bot's own, and `addfriend` came to wait for
its folder on the same wait as the inventory commands
(`move-request-commands`). The debug build was used on the simulator of
earlier runs, started on a pipe, with the two asker boxes left in `Target`
and `Rig Owner` as the second avatar through `listen.py`, `friend.py` and
`asker.py`. `ctl` is `rslbot ctl` on the run's own socket. The config is
`login_url`, `user`, `password`, `region = "Target"`, `position = [128.0,
128.0, 25.0]`, `socket = true` and `[web]` on 127.0.0.1 without a
password, with no startup script.

Items 815 to 826 ran on one bot of this build. Items 827 and 828 each ran
on two more bots, one of this build and one of the commit before the
change (`b11c29b`, built in a worktree of its own), each started fresh
with the same config and a fresh log file, one after the other. Each ran
the same script, which made every offer with a helper or a box before the
command that answers it.

| # | Inject | Expected | Result (2026-12-07, OpenSim feccd9cc53) |
|---|---|---|---|
| 813 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate move-request-commands --strict` | All pass; the default build runs the 2715 tests of before and the new ones; no `unsafe` and no new dependency | Pass: 2738 tests pass and 1 is ignored: 126 in `russel-bot`, 1230 in `russel-core` (1207 before; 20 written first against the code as it was, and passing there, 19 in `commands/tests/requests.rs` and 1 in `bot.rs`, and 3 after the move, in `commands/tests/requests.rs`), 779 in `russel-handlers`, 385 in `russel-protocol`, 93 in `russel-web` and 125 in `russel-xmpp`. 108, 117 and 119 in `russel-bot` without the modules, with the web interface only and with the gateway only. `clippy` gives no warning (`cargo clippy -p russel-core` alone has the one of `bot.rs` it had before). One line of a test written first was changed for `clippy` after the move, without changing what it tests: `[line.clone()]` became `std::slice::from_ref(&line)`. `Cargo.lock` unchanged |
| 814 | `git diff` against `b11c29b` | No line of a test of before changed but the one of `nothing_waits`; `README.md`, `rt.rs`, `commands/group.rs`, `commands/pay.rs` and `openspec/specs` untouched | Pass: under `crates/` only `bot.rs` (a test in `mod payments`), `commands.rs` and the new `commands/tests/requests.rs` changed; the old test module of `commands.rs` gains `mod requests;` and changes only the line of `nothing_waits`, which asks the new `befriending()` in place of the folder waits of before. `Filing`, `FolderWait`, `folder_of_type`, `accept_command`, `decline_command`, `file` and the `accept` with an optional reply are gone |
| 815 | Items 48, 49, 138 and 139: `ctl accept tp`; `ctl accepttp "Rig Owner"`; `ctl accept tp "Rig Owner"`; `listen.py 14 offer=3`; `ctl perms waiting`; `ctl accept tp "Nobody Here"`; `ctl accept tp`, twice | As those rows | Pass: `no teleport offer waits` and `there is no teleport offer from Rig Owner` (twice), status 1 each, with their `control: accept refused:` lines; the offer waits as request 1 with `Join me, unasked`; `there is no teleport offer from Nobody Here`, status 1; the first `accept tp` answered `arrived in Target` after `control: accept tp: teleport offer from Rig Owner <...aa>: accepted`, `teleport started` and `teleport arrived`, the mode `manual`; the second `no teleport offer waits`, status 1 |
| 816 | Items 127 and 128: `ctl say /79 ask 16`; `ctl accept anim`; `ctl say /78 ask 20`; `ctl accept anim Nobody`; `ctl accept controls "Rig Owner"`; `ctl accept anim` | As those rows | Pass: `permission request (anim) from Asker box 2 <...> of Rig Owner <...aa>: waits`, answered `granted Asker box 2 ...: trigger animations` and `granted: 16` from the box; for `ask 20` `no request of kind \`anim\` from Nobody waits`, status 1; `granted Asker box ...: take controls, trigger animations` and `granted: 20`; `no request of kind \`anim\` waits`, status 1 |
| 817 | Item 136, nothing auto-accepted: `ctl say /78 give`, `ctl say /79 give`; `ctl accept inventory "Somebody Else"`; `ctl accept inventory "Rig Owner"`; `ctl accept inventory` | As that row | Pass: both offers wait, the second box's first; `no request of kind \`inventory\` from Somebody Else waits`, status 1; the latest of `Rig Owner`, the first box's, accepted, then the other, each `control: accept inventory: ...: accepted` after a line `inventory: asking for the contents of 1 folder(s)`. Two more scripts in `Scripts` |
| 818 | Item 141: `ctl say /78 ask 16`, `ctl say /79 give`; `ctl tp 100 100 25 Home`; `ctl perms waiting`; `ctl accept inventory`; `ctl home` | As that row | Pass: both wait; after `arrived in Home` the script's request is gone and the offer is left, accepted from `Home` (`control: accept inventory: ...: accepted`), then `home` back to `Target`; one more script in `Scripts`. See item 826 for what this left in the first box |
| 819 | Items 469 and 471: `friend.py offer hello there`; `ctl perms waiting`; `ctl accept friend`; `ctl friends`; `friend.py end`; `friend.py offer be my friend`; `ctl decline friend`; `ctl friends` | As those rows | Pass: the offer waits with `hello there` as its message; `accepted the friendship offer from Rig Owner <...aa>` and `control: accept friend: ...: accepted`; the helper prints `accepted`; one friend online. Then `ended the friendship`, the second offer waits, `declined the friendship offer ...`, the helper prints `declined`, no friend |
| 820 | Items 472 and 474: `friend.py tprequest may I come over?`; `ctl perms waiting`; `ctl accept tprequest '#10'`; `friend.py tprequest second`; `ctl decline tprequest` | As those rows | Pass: request 10 with `may I come over?`; `offered Rig Owner <...aa> a teleport` and `control: accept tprequest: ...: accepted`; the helper prints `teleport offer: "Join me in Target"`. The second answered `declined the request of Rig Owner <...aa> to be teleported here`, nothing waits |
| 821 | Items 488, 490 and 496: `ctl say /78 give`, `ctl accept inventory`; `asker.py 30 give=4 nobox`, `ctl accept inventory '#14'`; `asker.py 30 give=4 nobox`, `ctl decline inventory` | As those rows | Pass: the object's offer accepted into `Scripts`; the avatar's offer accepted by its number, `answer 5 from Sit Bot` from the helper and one more `Scripts/Asker script`; the second declined with `control: decline inventory: inventory offer from Rig Owner <...aa> (script Asker script): declined, and moved to the Trash` and the answer `declined script Asker script from Rig Owner <...aa>, and moved it to the Trash`, `answer 6` to the helper and one more `Trash/Asker script`. The first `asker.py` of item 490 got a login reply without an inventory root, a Rig Owner login of before still closing, and was run again |
| 822 | `friend.py await`; `ctl addfriend "Rig Owner"`; `ctl friends`, as "Avatars, friends and profiles" has it | The offer goes out once the Calling Cards folder is known; the helper accepts | Pass: `offered Rig Owner <...aa> friendship`; the helper prints `accepted the offer "Will you be my friend?"`; `<...aa> accepted the avatar's offer of friendship`; one friend |
| 823 | The first rows of "Scripted handlers for requests", made with `ctl`: `handler tp` (`request:tp`, `$ev.sender in $friends`, `accept $ev`), `handler gifts` (`request:inventory`, `accept $ev`), `handler nofriends` (`request:friend`, `decline $ev`), each enabled; `listen.py 16 offer=5`; `ctl say /78 give`; `asker.py 25 give=4 nobox`; `friend.py end`; `friend.py offer be my friend` | The teleport, both offers and the friendship offer answered by the handlers, none waiting | Pass: `handler tp: acting on request:tp`, the teleport, then `handler tp: teleport offer from Rig Owner <...aa>: accepted` when it ended; `handler gifts: inventory offer from the object "Asker box" ...: accepted` and `handler gifts: inventory offer from Rig Owner <...aa> (script Asker script): accepted`, with `answer 5` to the helper and two more scripts in `Scripts`; `handler nofriends: friendship offer from Rig Owner <...aa>: declined`, the helper printing `declined`; no `control:` line and nothing waiting |
| 824 | Item 477 with the handlers disabled: `listen.py 40 offer=3`; IM tab, the conversation of `Rig Owner`, "Decline" | `decline tp` with the number; the line stays without buttons | Pass: `control: decline tp: teleport offer from Rig Owner <...aa>: declined`; the line says `The offer was declined.` |
| 825 | Item 482: `friend.py await`; "Add friend" in that conversation; Refresh of the friend list | `addfriend` with the UUID; the helper accepts; a friend | Pass: `control: addfriend: offered <...aa> friendship`, the helper's `accepted the offer "Will you be my friend?"`, `<...aa> accepted the avatar's offer of friendship` and `Rig Owner` in the list. The first try had the helper refused at login (`You appear to be already logged in`) while `listen.py` of item 824 was still on; the bot's offer went out all the same |
| 826 | Item 485: the Dialogs tab with `ctl say /78 ask 20` waiting; "Accept"; then `ctl say /79 ask 20` and "Accept" again | The row with the number, the box, its owner and what is asked; `accept anim` with the number; the box says `granted: 20` | Pass for the bot: `#22 Asker box`, `owned by Rig Owner`, `The script wants to animate the avatar and to take the avatar's controls.`; `control: accept anim: ...: accepted` and `sending ScriptAnswerYes`, and `No dialog waits.` after it. The first box said nothing back, here, to `ctl accept anim` and on both builds of items 827 and 828, although it still spoke on `ctl say /78 say touch me`: its script has had no `run_time_permissions` since it asked across the teleport of item 818, which looks like OpenSimulator's (not looked into further). The second box, which never asked across a teleport, said `granted: 20` to the page's "Accept" |
| 827 | On a bot of this build and one of `b11c29b`: `ctl say /79 give`, `ctl accept inventory`; `asker.py 22 give=4 nobox`, `ctl decline inventory`; `friend.py end`, `friend.py offer hello there`, `ctl accept friend`; `friend.py end`, `friend.py offer second`, `ctl decline friend`; `listen.py 18 offer=4`, `ctl accept tp`, `ctl home`; `ctl say /79 ask 20`, `ctl accept anim`; `ctl say /78 ask 16`, `ctl accept anim`; `friend.py await`, `ctl addfriend "Rig Owner"`; `ctl spawn accept inventory`, `ctl say /79 give`, `ctl spawn accept inventory` | The same lines for these commands in the same order on both; the inventory changed the same way | Pass: the same 35 lines of requests, answers, teleports and chat from the login on, those of item 828 with them, in the same order, and the same answers and statuses to every command (`accepted script ...`, `declined script ... and moved it to the Trash`, `accepted the friendship offer ...`, `declined the friendship offer ...`, `arrived in Target`, the two `granted ...`, `offered Rig Owner <...aa> friendship`, then for the spawns `no request of kind \`inventory\` waits` with status 1 and `spawned`, the offer accepted after it). On each build `Scripts` gained three scripts, `Trash` one and `Calling Cards` two. The helpers printed the same: `answer 6`, `accepted`, `declined` and the acceptance of `await` |
| 828 | On both bots after item 827: `ctl say /79 give`; two `ctl accept inventory` at the same moment | One accepts, the other is told that none waits | Pass on both: one answered `accepted script 'Asker script'. ...` with status 0, the other `no request of kind \`inventory\` waits` with status 1 (which of the two `ctl` got the acceptance differed between the builds, as it goes by which connects first); in the log `control: accept refused: no request of kind \`inventory\` waits` and then `control: accept inventory: ...: accepted` on both |

Not covered on this rig: an inventory that names no folder, or names it
too late (OpenSim names each folder within the second); a grid that
refuses the answer to an offer (the bot's sending fails only when it is
not connected); a simulator that changes, or a session lost, while a
folder is looked for (each folder comes before a teleport or a kick can);
and several requests refused in one call, which only RLV restrictions
over several kinds would give. All of these are unit-tested: each way a
request's wait for its folder ends, for each of `accept inventory`,
`decline inventory`, `accept friend` and `addfriend`; the five commands
that wait ended by a lost session and by a changed simulator at each of
their waits; requests answered out of the order they were given; and the
refusals of one call written kind by kind. Nothing of this has been tried
on Second Life.

## Lazy fields

Run on 2026-12-07 after the fields a handler may have to look up became
lazy values (`add-lazy-fields`): a name, an owner, a group's or an
experience's name, read with `get()` by default, with `quick()` for what
the bot holds already, with `must()` to give the firing up when the
lookup fails, and tested with `ready()`. The debug build was used on the
simulator of earlier runs, started on a pipe, with the two asker boxes
left in `Target`, `Rig Owner` as the second avatar through `listen.py`,
`pay.py` and `asker.py`, and `Rig Alt` as a third avatar through
`listen.py ... as=alt`. `ctl` is `rslbot ctl` on the run's own socket.
The config is `login_url`, `user`, `password`, `region = "Target"`,
`position = [128.0, 128.0, 25.0]` and `socket = true`; items 833 and 834
ran on a bot started fresh with a startup script that made the list and
the two handlers before the login.

The name service of OpenSim cannot be stopped on its own, so item 832
stood in for it by stopping the whole simulator with `kill -STOP` for 9
seconds and resuming it with `kill -CONT`. A lookup that gives no answer
then is the same to the bot as one the name service does not answer.

| # | Inject | Expected | Result (2026-12-07, OpenSim feccd9cc53) |
|---|---|---|---|
| 829 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-lazy-fields --strict` | All pass; the default build runs the tests of before and the new ones | Pass: 2796 tests in the default build (2738 before the change, 58 new, 20 of them in `scripted/tests/lazy.rs` and 7 in `bot_tests/lazy.rs`); the 26 tests of before that read a lazy field as it was ready now say `.quick()`, and the two whose scenario the change rewrote (a failed lookup under `not`, and a name the bot does not know in a request) expect the lookup's line; 108, 126 and 126 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy`; the change is valid |
| 830 | Handlers `named` (`im:avatar`, `im $ev.sender $ev.sender.display_name`) and `plain` (`im:avatar`, `im $ev.sender plain`), both enabled; `listen.py 8 im=1 text=hello as=alt`, `Rig Alt` not seen by the bot since its start | Both act; `plain` answers at once, `named` once the name has come | Pass: `handler named: acting on im:avatar` and `handler plain: acting on im:avatar` in the same second; the helper gets `plain` first and `Rig Alt` after it; no `lookup of` line |
| 831 | Handler `quick` (`im:avatar`, `im $ev.sender $ev.sender.display_name.quick()`); `listen.py 9 im=1,5 text=hi` | The first firing is given up at once; the second sends the name | Pass: `handler quick: gave up on im:avatar: \`$ev.sender.display_name.quick()\` is absent` in the second of the first `hi`, nothing sent; four seconds later `im [im_auto] Rig Owner (Rig Owner): Rig Owner` |
| 832 | Handler `frozen` (`sent:im`, pause key `$ev.to.Avatar.display_name.must()`, pause 1m, `sleep 1s`) on a bot started fresh; the simulator stopped with `kill -STOP`; `ctl im <the UUID of Rig Alt> are you there`; the simulator resumed with `kill -CONT` 9 seconds after it was stopped | The firing is given up 5 seconds after the IM, with its line | Pass: `im [im_out] : are you there` and `handler frozen: gave up on sent:im: \`$ev.to.Avatar.display_name.must()\` is absent` in the same second, 5 seconds after `ctl im`; `ctl im` answered `sent to <...a1>`. A first try with `im:object` and `$ev.sender.owner.display_name.must()` said `Rig Owner`: the message log had looked up the owner's name before the handler read it, so the name was ready, as it should be |
| 833 | A bot started fresh with `global trusted type set<Avatar>`, `global trusted add "Rig Owner"` and handler `thank` (`money:received`, filter `$ev.party in $globals.trusted`, `im $ev.party.Avatar thanks`) in its startup script; `pay.py 5` ten seconds after the login | The handler acts and thanks the payer | Pass: `handler thank: acting on money:received`, `transaction [received] L$5 from Rig Owner (Rig Owner) <...aa>`, and `im [im_auto] Rig Owner (Rig Owner): thanks` in the same second; no `lookup of` line |
| 834 | On that bot, handler `boxes` (`im:object`, filter `$ev.sender.person in $globals.trusted`, `say box of a trusted owner`) from the startup script; `ctl say /78 im hello` | The handler acts on the box's IM, whose owner is in the list | Pass: `handler boxes: acting on im:object`, `im [object] Asker box <...>, owner Rig Owner (Rig Owner): hello`, and the bot says `box of a trusted owner` |
| 835 | On handler `quick` of item 831, disabled: a test `$ev.sender.owner.quick().name.ready() == false` and the pause key `$ev.sender.person.quick()` added with `ctl handler quick ...`; `ctl handler quick show`; then a command with `$ev.sender.display_name.fetch()` | The test, the key and the action come back with their methods as written; a method that is not one is refused | Pass: `test 1: $ev.sender.owner.quick().name.ready() == false`, the key `$ev.sender.person.quick()`, and the action `im $ev.sender $ev.sender.display_name.quick()`; status 1, `` `fetch()` is no method; the methods of a lazy field are `quick()`, `get()`, `must()` and `ready()` `` |
| 836 | On the bot of items 833 and 834: `ctl perms autoaccept anim Rig Owner`; `ctl say /78 ask 16`; `ctl say /79 ask 16` | Both requests accepted by the rules as before, with no lookup | Pass: `handler accept-script: permission request (anim) from Asker box <...> of Rig Owner <...aa>: accepted` and the box's `granted: 16`, the same for `Asker box 2`; no `lookup of` line in the whole log. A first try passed `"Rig Owner"` with its quotes through `ctl`, so the rule named `"Rig Owner"` and both requests waited, as they should for that name |

Not covered on this rig: an experience's name, as OpenSim has no
experiences; a name service that fails on its own while the simulator
answers everything else; and a group's name looked up for a group the
bot is not in. Each of these is unit-tested: each of the four lookups
answered, failed and run out of time, for `get()`, `must()` and a field
read with no method; one lookup shared by every handler of an event; a
filter that waits while another handler acts; and a request whose own
wait for a name or an owner failed, which its handlers read as a failed
lookup and do not look up again. Nothing of this has been tried on
Second Life.

## Lazy kept lists

Run on 2026-12-08 after the lists the bot keeps became lazy values
(`add-lazy-kept-lists`): a test on `$groups` waits for the grid's list of
the avatar's groups where it is not ready, `quick()`, `get()` and
`must()` stand after `$friends` and `$groups`, and `$friends.ready()` and
`$groups.ready()` are `bool` values. The debug build was used on a
simulator started fresh on a pipe, with `Rig Owner` as the second avatar
through `group.py` and `listen.py`, and two groups made for the run by
`Rig Owner`: `Lazy In`, open, which the bot's account joined with
`group.py as=bot join` before the bot started, and `Lazy Out`, which it
is not in. `ctl` is `rslbot ctl` on the run's own socket. The config is
`login_url`, `user`, `password`, `region = "Target"`, `position =
[128.0, 128.0, 25.0]` and `socket = true`, and a startup script that
makes, before the login, the handlers `early` and `late` (`session:login`,
filters `$groups.ready() == false` and `$groups.ready() == true`, actions
`say early` and `say late`), `clubs` (`request:group`, `$ev.group not in
$groups`, `say clubs acted`), `notices` (`group:notice`, `$ev.group in
$groups`, `say notice acted`) and `tp` (`request:tp`, `$ev.sender in
$friends.quick()`, `accept $ev`).

| # | Inject | Expected | Result (2026-12-08, OpenSim feccd9cc53) |
|---|---|---|---|
| 837 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-lazy-kept-lists --strict` | All pass; the default build runs the tests of before and the new ones | Pass: 2841 tests in the default build (2800 before the change, 41 new: 27 in `scripted/tests/lazy_lists.rs`, 6 in `bot_tests/lazy_lists.rs`, 7 in `bot.rs` and 1 in `lookups.rs`); the two tests of before that read a kept list the bot did not know now say `.quick()`; 108, 126 and 126 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy`; the change is valid |
| 838 | The bot started with the startup script above, twice | `early` or `late` acts, and says which of the two the rig's grid makes true | `early`, both times: `handler early: acting on session:login` and `chat [say] Sit Bot (Sit Bot): early` in the second of `connected, in region "Target"`, and `groups: the grid lists 1 group of the avatar` after them, in the same second the first time and a second later the second; `late` never acted. On this grid `session:login` comes before the list of groups |
| 839 | On that bot, after the list: `group.py invite <Lazy Out> bot`; then `group.py invite <Lazy In> bot` | `clubs` acts on the invitation into `Lazy Out`, which the avatar is not in, and not on one into `Lazy In`, which it is in | Pass for `Lazy Out`: `handler clubs: acting on request:group`, the bot says `clubs acted`, and the invitation waits for `ctl accept group <uuid>`; no `lookup of` line. Not run for `Lazy In`: the helper said `invited Sit Bot into Lazy In`, and the grid sent the bot nothing, as Groups V2 does not invite a member |
| 840 | `ctl handler shown event request:group`; the tests `$ev.group not in $groups`, `$ev.group not in $groups.quick()` and `$ev.group in $groups.must()` added with `ctl handler shown filter add`, each word its own argument; `ctl handler shown show`; then `$ev.group in $groups.ready()` | The three come back as written; `ready()` is refused | Pass: `1. $ev.group not in $groups`, `2. $ev.group not in $groups.quick()`, `3. $ev.group in $groups.must()`; status 1, ``` `$groups.ready()`: `ready()` gives a `bool`, and the right of `in` and `not in` is a list: `$groups` alone, or with `quick()`, `get()` and `must()` ``` |
| 841 | `listen.py 14 offer=4` with `tp` on `$ev.sender in $friends.quick()`; `ctl handler tp filter clear`, the test `$ev.sender in $friends` and `ctl home`; `listen.py 14 offer=4` again | `Rig Owner`, a friend, has the offer accepted both times | Pass: `handler tp: acting on request:tp`, `teleport arrived` and `handler tp: teleport offer from Rig Owner <...aa>: accepted` both times, in the second of the offer |
| 842 | The bot stopped; `group.py invite <Lazy Out> bot` and `group.py notice <Lazy In> "While away" ...` while it was away; the bot started again | An invitation or a notice the grid delivers at the login before its list of groups is acted on after the list | Not run: the grid delivered neither at the login. The log has the login, `early`, and the list of groups a second later, and no invitation and no notice: OpenSim keeps no offline message on this rig (see item 21) |

Not covered on this rig: an invitation or a notice that arrives between
a login and the grid's list of groups, which is the case the change is
for, since the rig delivers no stored message, and an invitation into a
group the avatar is in, which Groups V2 does not send; a list that does
not come within 5 seconds; `must()` turning an event away; and a lookup
of `$friends` without a session. Each is unit-tested, through the
handlers and through a bot on the stand-in grid: an invitation that
waits for the list and is acted on when it comes a second later, one
into a group of the list that is not, the line after the time limit, an
event `must()` turns away, `quick()` deciding at once, one lookup for
two handlers, and the short forms looking neither list up. Nothing of
this has been tried on Second Life.

## The avatar's state as a value

Run on 2026-12-08 after the state of the bot's own avatar became a value
a filter reads (`add-me-state`): `$me.state` with `region`, `position`,
`raw`, `sitting` and `seat`, `$me.online`, and `float` as a scalar with
its order. The debug build was used on a simulator started fresh on a
pipe, with `Rig Owner` as the second avatar through `listen.py`. `ctl`
is `rslbot ctl` on the run's own socket. The config is `login_url`,
`user`, `password`, `region = "Target"`, `position = [128.0, 128.0,
25.0]` and `socket = true`, and a startup script that makes, before the
login, the handlers `reg` (`im:avatar`, `$me.state.region == Target`,
`im $ev.sender $me.state.region`); `obj`, `gnd` and `none` (`im:avatar`,
`$me.state.sitting == object`, `== ground` and `== none`, each answering
its name); `high` (`im:avatar`, `$me.state.position.z > 100`); `owner`
(`im:avatar`, `$me.state.seat.owner == $ev.sender`); `press`
(`im:avatar`, `$me.state.sitting == object`, `touch $me.state.seat`);
`left-null` (`region:left`, `$me.state is null` and `$me.online ==
true`) and `left-some` (`region:left`, `$me.state is not null`);
`arr-null` (`teleport:arrived`, `$me.state is null`) and `arr-some`
(`teleport:arrived`, `$me.state is not null` and `$me.online == true`),
each of these four with `try say` of its name; and `lost`
(`session:lost`, `$me.online == false`, `try say lost`). Every message
of the rows below is `Rig Owner`'s, sent by `listen.py ... im=T
text=...`, and the answers are the helper's `autoresponse` lines.

| # | Inject | Expected | Result (2026-12-08, OpenSim feccd9cc53) |
|---|---|---|---|
| 843 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-me-state --strict` | All pass; the default build runs the tests of before and the new ones | Pass: 2874 tests in the default build (2841 before the change, 33 new: 21 in `scripted/tests/state.rs`, 4 in `bot_tests/state.rs`, 7 in `events.rs` and 1 in `scripted/tests/lists.rs`); of the tests of before, the four that expected `$me.state` and `$me.online` refused, seven types of a parameter, the error that lists them, and four lines in the README's block of comparisons now expect what the change gives, and the two that build a `Values` by hand (`lazy.rs`, `lazy_lists.rs`) give it `state` and `online` for `friends_ready`; 108, 126 and 126 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy`; the change is valid |
| 844 | The bot started with the startup script above | Every handler is made and enabled before the login | Pass: each `handler NAME: enabled` in the second before `connected, in region "Target"`, and `ctl handler list` lists the twelve as enabled |
| 845 | A message in `Target`; `ctl tp 128 128 25 Home`; a message there | `reg` answers `Target` in `Target` and does not act in `Home` | Pass: `Target` and `none` the first time; only `none` in `Home` |
| 846 | The two teleports of item 845, between the regions | `region:left` finds no state and a session; nothing else | `left-null` acted on both (`handler left-null: acting on region:left`, then `say left-null refused: the avatar is not connected to a region`); `left-some` never acted |
| 847 | `listen.py 45 prim im=15,35 text=hi` and `ctl sit <the box>` on the helper's box, owned by `Rig Owner`; `ctl stand` before the second message | Seated: `obj`, `owner` and `press` act and the box is clicked; standing: `none` | Pass: `Target`, `object` and `owner`, `control: touched <the box>` and the box's `Touched.` in the second of the first `hi`; `Target` and `none` after the stand. `owner` waited for the lookup of the seat's owner and nothing failed |
| 848 | Handler `seatname` (`im:avatar`, `$me.state.seat.name == ...`, `im $ev.sender "seat named"`) added with `ctl`; item 847 again | It acts while the avatar sits on a box of that name | Pass with `== Object`: `seat named` beside `object` and `owner`. The first try said `== Primitive`, and `seatname` did not act: `ctl status` gives the box's name as `Object`, as the test then held |
| 849 | `ctl sit ground`; a message; `ctl stand` | `gnd` acts | Pass: `Target` and `ground` |
| 850 | `ctl tp 128 128 250 Target`, a message two seconds later, and one after the avatar has landed | `high` acts above 100 metres and not at the ground | Pass: `ctl status` gave 239.59 a second and a half after the teleport, and the message got `Target`, `none` and `high`; twenty seconds later, at 27.35, `Target` and `none`. A first try sent the message eight seconds after the teleport, and `high` did not act: the avatar does not fly and falls from 245 to 56 metres in ten seconds |
| 851 | The teleports inside `Target` of item 850 | `teleport:arrived` finds a state and a session | `arr-some` acted on both (`handler arr-some: acting on teleport:arrived`); `arr-null` never acted |
| 852 | `kick user Sit Bot` on the simulator's console | `lost` acts on the lost session | Pass: `session lost: kicked: You have been logged out by an administrator.`, `handler lost: acting on session:lost` and `say lost refused: the avatar is not connected to a region` in that second; the login ten seconds later fired nothing of the run's handlers |

Not covered on this rig: an event during a teleport to another region,
other than `region:left`, which is the case where `$me.state` is absent
while `$me.online` is `true` (the handlers' unit tests read it with a
`View` that has a session and no state); a seat the simulator has not
placed, which gives no `position`, as OpenSim places the seat in the
same message that seats the avatar; a seat without a UUID; a state read
after a `sleep` in another region, which is unit-tested with a `View`
that moves the avatar while the firing sleeps; and `$me.online` before
the first login. A position compared with `==` was not tried: the
simulator's heights here were not round numbers. Nothing of this has
been tried on Second Life.

## Handlers for movements and the placement

Run on 2026-12-08 after the `moved` events and `placement` became events
of the `handler` command (`add-moved-placement-events`), with `Location`,
`PlacementMode` and `HeldSit` as types a filter knows. The debug build
was used on a simulator started fresh on a pipe, the bot holding the
`Seat` in `Target` (`d26dc640-...`) and wearing the `Relay` of earlier
runs on its chest (`47ec53e4-...`); the `Relay box` of earlier runs is
still rezzed in `Target`. `<home prim>` is `Home prim PH`
(`ca01799e-...`) in `Home`. `ctl` is `rslbot ctl` on the run's own
socket. The config is `login_url`, `user`, `password`, `region =
"Target"`, `position = [128.0, 128.0, 25.0]`, `sit` the `Seat`, `persist
= "cfg"`, `rlv = true`, `socket = true`, and a startup script whose head
makes these handlers, each with the action `sleep 10s` and then `say` of
its own name, so that a firing shows in the log at once as `acting on`
and in chat after the arrival: `watch` (`moved`); `forced` (`moved:tp`,
`$ev.by == rlv`); `unsent` (`moved:tp`, `$ev.by == rlv` and `$ev.sender
is null`); `away` (`moved:tp`, `$ev.to.region == Home`); `own`
(`moved`, `$ev.handler == placement`); `accepted` (`moved:tp`,
`$ev.handler == accept-tp`); `flying` (`moved:tp`, `$me.state is
null`); `holding` and `manual` (`placement`, `$ev.mode == holding` and
`== manual`); `stands` (`placement`, `$ev.sit == stand` and `$ev.seat is
null`); and `gone` (`moved:tp`, with the action `say gone` alone).

| # | Inject | Expected | Result (2026-12-08, OpenSim feccd9cc53) |
|---|---|---|---|
| 853 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-moved-placement-events --strict` | All pass; the default build runs the tests of before and the new ones | Pass: 2915 tests in the default build (2874 before the change, 41 new: 25 in `scripted/tests/moved.rs`, 7 in `bot_tests/moved.rs`, 8 in `events.rs` and 1 in `scripted/tests/lists.rs`); of the tests of before, the three that expected `moved:tp`, `moved` and `placement` refused by the `handler` command (`events.rs`, `scripted/tests.rs`, `scripted/tests/session.rs`) now expect them taken and `state` alone refused, and the table's 62 entries are 67; 108, 126 and 126 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy`; the change is valid |
| 854 | The bot started with the startup script above | Every handler enabled before the login; the first `placement` fires no handler | Pass: `placement: holding Target/128/128/25 d26dc640-...` is the sixth line of the log, before the first `handler` command; no `acting on placement` at the start. The bot's own sit on the `Seat` after the login fired `watch` and `own` (`acting on moved:sit`), each saying its name ten seconds later |
| 855 | `ctl tp 128 128 25 Home` | `watch`, `away` and `flying` act once; `gone`'s `say` refused as not connected; `manual` acts | Pass: `acting on moved:tp` of `watch`, `away`, `flying` and `gone`, `acting on placement` of `manual`, and `handler gone: say gone refused: the avatar is not connected to a region`, all in the second of `teleporting to "Home"`; `connected, in region "Home"` a second later, and the four says ten seconds after the firing |
| 856 | `ctl sit <home prim>` | `watch` acts once; `flying` does not | Pass: `seated on <home prim>`; `watch` alone acted |
| 857 | `ctl sit ground` | Likewise | Pass |
| 858 | `ctl stand` | `watch` acts on `moved:stand` once | Pass |
| 859 | `ctl say /77 @tpto:Home/128/100/25=force`, which the worn `Relay` says back | `forced` acts and `unsent` does not | Pass: `rlv: Relay <47ec53e4-...>: tpto:Home/128/100/25=force: as \`tp 128 100 25 Home\``, and `watch`, `forced`, `away`, `flying` and `gone` acted; `gone` refused again. A forced `@tpto` is a `tp` command, so `to` is there and `away` acts. `flying` acts on a teleport inside the region too |
| 860 | `ctl rlv cmd @tpto:Home/128/110/25=force` | `forced` and `unsent` both act | Pass: `rlv: operator: tpto:...: as \`tp 128 110 25 Home\``, and `unsent` beside the five of item 859 |
| 861 | `ctl home` | `own` acts for each step the bot gives; `holding` once | Pass: `placement: holding ...`, then `handler: teleporting to "Target"` with `own`, `watch`, `flying` and `gone` acting on its `moved:tp` and `holding` on the `placement`; the bot's sit on the `Seat` fired `own` and `watch` again, whose firings waited until the first had said their names |
| 862 | `ctl stand` | `manual` acts | Pass: `placement: manual; ...` and `handler manual: acting on placement`; `watch` on `moved:stand` |
| 863 | `ctl perms autoaccept tp all`; `listen.py 25 offer=4` | The offer accepted by `accept-tp`; `accepted` acts | Pass: `handler accept-tp: acting on request:tp`, and `watch`, `accepted`, `flying` and `gone` on the `moved:tp` of its acceptance; `listen.py` heard `watch`, `accepted` and `flying` from `Sit Bot` after the arrival. `away` did not act: the acceptance has no `to` |
| 864 | `ctl persist Home/128/128/25 stand` | `stands` acts | Pass: `placement: holding Home/128/128/25 stand`, and `holding` and `stands` acted; the bot then teleported to `Home` by itself, which fired `own`, `watch`, `away`, `flying` and `gone` |
| 865 | `ctl handler back event moved:tp`; `ctl handler back action home`; `ctl handler back enable` | `enable` refused, the handler stays disabled | Pass: `rslbot: the action of \`back\`: \`home\`: a handler for \`moved\` does not move the avatar: its movement would fire it, or another handler for \`moved\`, again` with status 1; `handler back: disabled` |

Not covered on this rig: a `moved:tp` of `tplm`, `requesttp` or a teleport
to a place on the map, whose `to` is absent as an accepted offer's is (the
bot tests have `requesttp`); the `moved` event of a scripted handler's own
movement and the `placement` it brings about, and a handler for
`placement` with `home` in its action, which the bot tests in
`bot_tests/moved.rs` drive; the bot's sit after a failed one again every
10, 20 and 40 seconds, as the `Seat` was always there; a region written
in another letter case than the simulator's; and the forced stand of
`@unsit=force` from an object, which item 109 shows as a stand. Nothing
of this has been tried on Second Life.

## Text in lower case

Run on 2026-12-08 after a `string` got the method `lower()`
(`add-lower-method`), which gives the text in lower case wherever a value
may stand. The debug build was used on a simulator started fresh on a
pipe, with `Rig Owner` as the second avatar through `listen.py`. `ctl` is
`rslbot ctl` on the run's own socket. The config is `login_url`, `user`,
`password`, `region = "Target"`, `position = [128.0, 128.0, 25.0]` and
`socket = true`, and a startup script that makes, before the login, the
global `words` of the type `set<string>` holding `help`, and the handlers `help`
(`im:avatar`, `$ev.text.lower() starts "!help"`, `im $ev.sender
$ev.text.lower()`); `dn` (`im:avatar`, `$ev.sender.display_name.lower()
contains rig`, `im $ev.sender dn`); `hi` (`im:avatar`, `$ev.text.lower()
== hello`, the pause `1m` with the key `$ev.text.lower()`, `im $ev.sender
hi`); `home` (`moved:tp`, the parameter `home` of the type `string` set
to `TARGET`, `$ev.to.region.lower() == $params.home.lower()`, `try say
home`); and `words` (`im:avatar`, `$ev.text.lower() in $globals.words`, `im
$ev.sender listed`). Every message of the rows below is `Rig Owner`'s,
sent by `listen.py 7 im=2 text=...`, a run of the helper for each, and
the answers are the helper's `autoresponse` lines.

| # | Inject | Expected | Result (2026-12-08, OpenSim feccd9cc53) |
|---|---|---|---|
| 866 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-lower-method --strict` | All pass; the default build runs the tests of before and the new ones | Pass: 2937 tests in the default build (2915 before the change, 22 new: 18 in `scripted/tests/lower.rs` and 4 in `events.rs`); of the tests of before, the one that reads `$params.message` (`scripted/tests.rs`) now expects a parameter without `lower()`; 108, 126 and 126 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy`; the change is valid |
| 867 | The bot started with the startup script above | The list and every handler made and enabled before the login | Pass: `handler words: enabled` in the second before `logging in as Sit Bot`, and `ctl handler list` lists the five as enabled |
| 868 | `!HELP Me`, the first message of the run | `help` answers `!help me`; `dn` acts after the lookup of the name | Pass: `!help me` and `dn`, with `handler help: acting on im:avatar` and `handler dn: acting on im:avatar` in the second of the message. That `dn` waited for the name is item 874 |
| 869 | `please !help` | `help` does not act | Pass: `dn` alone |
| 870 | `Hello`, and `HELLO` nine seconds later | `hi` acts on the first and not on the second | Pass: `hi` for `Hello`; for `HELLO` only `dn`, and `ctl handler hi show` gives `pause: 1m, key: $ev.text.lower(), running: 1` |
| 871 | `HELP` | `words` acts: `help` is in the list | Pass: `listed` beside `dn` |
| 872 | `ctl tp 128 128 25 target` | `home` acts | Pass: `control: teleporting to "target" at 128, 128, 25`, then `handler home: acting on moved:tp` and `handler home: say home refused: the avatar is not connected to a region` in that second; `arrived in Target` |
| 873 | `ctl handler x event im`; `ctl handler x action say x`; `ctl handler x filter add '$ev.text.lower()' contains Help`; `ctl handler x enable` | `enable` refused naming `help` | Pass: ``rslbot: test 1 of `x`: `$ev.text.lower()` is in lower case, so it never has `Help`: write `help` `` with status 1; `ctl handler list` gives `x` as disabled |
| 874 | `ctl quit`; the bot started again with, beside the handlers above, `dq` (`im:avatar`, `$ev.sender.display_name.quick().lower() contains rig`, `im $ev.sender dq`); `first`, and then `second` | `dn` acts on both, `dq` on the second only: the bot does not have the display name at the first message of a run | Pass: `dn` alone for `first`, `dn` and `dq` for `second` |

Not covered on this rig: a lookup of a name that fails, so `must().lower()`
giving its firing up, which the handlers' unit tests drive with a `View`
whose lookups they answer; letters of other alphabets, which the unit
tests have in Cyrillic and Greek; `$me.state.region.lower()` against a
region the simulator gives in other capitals than a command wrote, as
`enable` is the only thing tried with it here; a parameter of the type
`any` with `lower()`, refused by `enable` in the unit tests; and a list
that holds a capital against a text in lower case, which the unit tests
show holding for nothing. Nothing of this has been tried on Second Life.

## The avatars nearby

Run on 2026-12-08 after `$nearby.avatars` became a third list the bot
keeps (`add-nearby-avatars`): the other avatars in the avatar's region,
ready once the simulator has listed them since the avatar entered the
region, waited for where it is not ready, and hidden whole while RLV
holds `shownearby` or hides an avatar in it. The debug build was used on
a simulator started fresh on a pipe, with `Rig Owner` as the second
avatar through `listen.py`, which logs in to `Target`; every message of
the rows below is `Rig Owner`'s, sent by `listen.py 10 im=4 text=...`,
and the answers are the helper's `autoresponse` lines. The RLV
restrictions are sent to the avatar by the `Relay box` of earlier runs,
rezzed in `Target`, and by the worn `Relay`, both of which say back what
`ctl say /77 ...` says. `ctl` is `rslbot ctl` on the run's own socket.
The config is `login_url`, `user`, `password`, `region = "Target"`,
`position = [128.0, 128.0, 25.0]`, `rlv = true` and `socket = true`, and
a startup script that makes, before the login, the handlers `early` and
`late` (`session:login`, `$nearby.avatars.ready() == false` and `==
true`, `try say early` and `try say late`), `here` (`im:avatar`,
`$ev.sender in $nearby.avatars`, `im $ev.sender here`), `away`
(`im:avatar`, `$ev.sender not in $nearby.avatars`, `im $ev.sender away`)
and `quiet` (`im:avatar`, `$ev.sender in $nearby.avatars.quick()`, `im
$ev.sender quiet`).

| # | Inject | Expected | Result (2026-12-08, OpenSim feccd9cc53) |
|---|---|---|---|
| 875 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-nearby-avatars --strict` | All pass; the default build runs the tests of before and the new ones | Pass: 2988 tests in the default build (2937 before the change, 51 new: 18 in `scripted/tests/nearby.rs`, 14 in `bot_tests/nearby.rs`, 18 in `bot.rs` and 1 in `lookups.rs`); of the tests of before, the two answers that name the lists the bot keeps (`scripted/tests/lazy_lists.rs`, `scripted/tests/requests.rs`) now name `$nearby.avatars` too, the README's block of membership tests has 8 lines where it had 7 (`bot_tests/requests.rs`), the test of the short forms (`bot_tests/lazy_lists.rs`) has the simulator not list the region's avatars, so that a lookup of them would show, and the two that build a `Values` by hand (`lazy.rs`, `lazy_lists.rs`) give it `nearby_ready`; 108, 126 and 126 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy`; the change is valid |
| 876 | The bot started with the startup script above | Every handler enabled before the login; `early` or `late` acts, and says which of the two the rig makes true at the login | `early`: `handler early: acting on session:login` and `chat [say] Sit Bot (Sit Bot): early` in the second of `connected, in region "Target"`; `late` did not act. On this simulator `session:login` comes before its list of the region's avatars |
| 877 | A message, with `Rig Owner` in `Target` beside the bot | `here` answers; `away` does not | Pass: `here` and `quiet`, with `handler here: acting on im:avatar` and `handler quiet: acting on im:avatar`; no `lookup of` line |
| 878 | `ctl tp 128 128 25 Home`; a message five seconds later from `Rig Owner` in `Target` | `away` answers | Pass: `away` alone. The rig cannot have `Rig Owner` send a message while logged out, so the bot's avatar was moved instead: `Rig Owner` in the other region is the same test |
| 879 | `ctl tp 128 128 25 Target` 0.3 s before a message from `Rig Owner` in `Target` | The message is answered once the simulator has listed `Target`'s avatars | Pass: `connected, in region "Target"` and the message in the same second, 09:49:51; `handler here: acting on im:avatar` at 09:49:54, three seconds later, and the answer `here`; `quiet` did not act, the list not being ready as the message arrived; no `lookup of` line |
| 880 | `ctl handler shown event im:avatar`; the tests `$ev.sender in $nearby.avatars.quick()`, `$ev.sender not in $nearby.avatars.get()`, `$ev.sender in $nearby.avatars.must()` and `$nearby.avatars.ready() == true` added with `ctl handler shown filter add`, each word its own argument; `ctl handler shown show`; then `$ev.sender in $nearby` and `$ev.sender in $nearby.objects` | The four come back as written; the two are refused | Pass: `1.` to `4.` as written; status 1 for both, with ``rslbot: `$nearby`: `$nearby` has the field `avatars` and no other: `$nearby.avatars` is the list of the avatars in the region`` and the same for `` `$nearby.objects` `` |
| 881 | `ctl say /77 @shownearby=n`; a message from `Rig Owner` in `Target` | `here` and `away` both silent; the log names `shownearby`; `quiet` writes nothing | Pass: `rlv: Relay box <c9bac0b5-...>: shownearby=n: set` and the same for `Relay <43ddc4b7-...>`; no answer, and the one line `handler here: lookup of \`$nearby.avatars\` failed: RLV hides the avatars nearby (shownearby)`. `away` writes none: the lookup is the event's, and `away` reads that it failed (see the unit test `hidden_by_rlv` of `bot_tests/nearby.rs`) |
| 882 | `ctl say /77 @clear`, `ctl say /77 @shownames=n`; a message from `Rig Owner` in `Target` | The same: `Rig Owner`, whose name is hidden, is in the region | Pass: no answer, and `handler here: lookup of \`$nearby.avatars\` failed: RLV hides the avatars nearby (shownames)` |
| 883 | `ctl say /77 @shownames:<Rig Owner>=add`; a message | `here` answers again | Pass: `rlv status` lists `shownames` and `shownames:7e570000-...-0000000000aa` of both relays; `here` and `quiet` answered, and no `lookup of` line |
| 884 | `ctl say /77 @clear`, `ctl say /77 @shownearby=n`, `ctl rlv mode override`; a message; `ctl rlv status`; `ctl scan avatars`; `ctl rlv status` | The list still hidden, the override left in place; the scan lets it through | Pass: no answer, `handler here: lookup of \`$nearby.avatars\` failed: RLV hides the avatars nearby (shownearby)`, and `rlv: override` after the message; the scan listed `Rig Owner` in full and `rlv status` then said `rlv: on` |

Not covered on this rig: a list that does not come within 5 seconds,
since the simulator lists a region's avatars within about three seconds
of an arrival; a session lost while a filter waits for the list; a
message from an avatar that has just logged out, which the rig cannot
send, replaced by moving the bot's avatar to the other region (item 878);
an avatar that arrives in the region while `shownames` hides it after
the list was ready with nobody in it; `shownametags`, `shownames_sec` and
`showminimap`, which act through the same `Limits` as `shownames` and
`scan avatars`; `rlv mode off`; and a restriction held by an object other
than the two relays, which repeat every command, so that each was held
twice. Each is unit-tested, through the handlers with a `View` whose
lookups the tests answer, and through a bot on the stand-in grid. Nothing
of this has been tried on Second Life.

## Handlers for the state

Run on 2026-12-08 after `state`, the event of a change of the bot's own
avatar's state, became an event of the `handler` command
(`add-state-handlers`): `$ev.state` and `$ev.old`, a pace for each
handler for `state` (`rate pace`, 1 second unless set), changes within
the pace folded into one event, and one event at a time for each
handler. The debug build was used on a simulator started fresh on a
pipe, with `Rig Owner` as the second avatar through `listen.py 1500
prim`, which logs in to `Target` and rezzes the box `<the box>`
(`9437a186-...`), deleted after the run. `ctl` is `rslbot ctl` on the
run's own socket. The config is `login_url`, `user`, `password`,
`region = "Target"`, `position = [128.0, 128.0, 25.0]` and `socket =
true`, and a startup script that makes, before the login, these
handlers for `state`, each saying its own name on channel 5 unless said
otherwise: `first` (`$ev.old is null`); `gone` (`$ev.state is null`,
`try say`); `ground` (`$ev.state.sitting == ground`); `region`
(`$ev.state.region != $ev.old.region`, `im "Rig Owner"
$ev.state.region`); `low` (`$ev.state.position.z < 100` and
`$ev.old.position.z >= 100`); `watch` (no test, `rate limit 500`);
`every` (no test, `rate pace 0`, `rate limit 5000`); `flood` (no test,
`rate pace 0` and the limit of 50 in a minute); `slow` (`rate pace 1m`,
`$ev.state.position.z < 30`); and `tell` (no test, `sleep 30s` and then
the `say`). The firings are counted in the operator log, one `handler
NAME: acting on state` line each; the worn `Relay` and the `Relay box`
of earlier runs say back what they hear on channel 5, which the log
shows too.

| # | Inject | Expected | Result (2026-12-08, OpenSim feccd9cc53) |
|---|---|---|---|
| 885 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-state-handlers --strict` | All pass; the default build runs the tests of before and the new ones | Pass: 3029 tests in the default build (2988 before the change, 41 new: 37 in `scripted/tests/pace.rs`, 4 in `bot_tests/pace.rs`, and in `events.rs` two in place of the one that held `state` for Rust only, while `moved.rs` lost the one that expected `state` refused by the `handler` command); of the tests of before, those that expected `state` refused (`bot_tests.rs`, `scripted/tests.rs`, `scripted/tests/session.rs`) now expect it taken and `state:position` refused, the table's 67 entries are 68, every test that fires an event gives it the time, and the README's test of the handler for `placed` (`placement/bot_tests.rs`) reads its own block only, the README now having another `handler back`; 108, 126 and 126 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy`; the change is valid |
| 886 | The bot started with the startup script above | Every handler enabled before the login; the login fires `first` once | Pass: `handler tell: enabled` in the second before `logging in as Sit Bot`; in the second of `connected, in region "Target"`, `first` acted once, and so did `watch`, `slow` and `tell`, while `every` and `flood` acted three times on the states of the login |
| 887 | `ctl sit ground`; `ctl stand` four seconds later | `ground` acts once on the sit, and not on the stand | Pass: `handler ground: acting on state` once, after `control: sitting on the ground`; after `control: standing up` only `watch`, `every` and `flood` |
| 888 | Handler `up` (`$ev.state.sitting == ground`, `stand`) made and enabled with `ctl`; `ctl sit ground`; `ctl status`; `ctl handler up disable` | The avatar is left standing; `up` has acted once | Pass: `handler up: acting on state` and `handler: standing up` in the second of the sit, and `seat: none` in `ctl status` five seconds later; `up` acted once |
| 889 | Handler `back` (`$ev.old.sitting == object` and `$ev.state.sitting == none`, `sit $ev.old.seat`) made and enabled with `ctl`; `ctl sit <the box>`; `ctl stand`; `ctl status`; `ctl handler back disable` | The avatar is seated on the box again | Pass: `control: standing up`, then `handler back: acting on state`, `handler: sitting on <the box>` and `seated on <the box>` in that second; `ctl status` gave `seat: object <the box>` six seconds later. `back` did not act on the sit before it, nor on the sit it brought about |
| 890 | `ctl tp 128 128 25 Home`, seated on the box | `Rig Owner` gets `Home` | Pass: `autoresponse Sit Bot ...: Home` in `listen.py`'s output, and `region` acted once, a second after `teleporting to "Home"`. The stand that the teleport begins with is a state too: `watch`, `every` and `flood` were handed it and their `say` refused as not connected; no handler was handed a state between the regions |
| 891 | `ctl tp 128 128 250 Target`, with no firing of `slow` or `tell` running and none of `flood` in the minute before; the operator log for 75 seconds | `low` acts once; `watch` about once a second and `every` several times as often; `flood` disabled by its rate limit within the fall; `tell` acts at the start and once more after its sleep with no firing in between; `slow` acts once, a minute after the teleport | Pass: `ctl status` gave 232.91 m two seconds after the teleport and 27.35 six seconds later. `region` acted once (`Target` to `Rig Owner`); `low` once, at 11:23:22, six seconds after the teleport; `watch` nine times, once in each second from 11:23:16 to 11:23:24; `every` 73 times, 11 or 12 in each second of the fall; `flood` 50 times, and `handler flood: disabled by its rate limit of 50 in 1m` five seconds after the teleport; `tell` at 11:23:16 and 11:23:46, saying `tell` at 11:23:46 and at 11:24:16; `slow` once, at 11:24:16, sixty seconds after the teleport and forty-four after the avatar had landed. `first`, `gone` and `ground` did not act |
| 892 | `ctl tp 128 128 250 Target` again; `ctl handler watch rate pace 5s` a second later; `ctl handler watch show` | `watch` slows to one firing in five seconds; `show` gives the pace | Pass: `watch` acted at 11:24:40 and 11:24:41, then at 11:24:46 and 11:24:51 after `handler watch: pace 5s`, and no more; `show` gave `pace: 5s` after `rate limit: 500 in 1m`. `every` acted 102 times in this fall |
| 893 | `ctl handler greet event im:avatar`; `ctl handler greet rate pace 5s`; `ctl handler x event state:position` | Both refused with their errors | Pass, each with status 1: ``rslbot: the handler `greet` is for `im:avatar`: only a handler for `state` has a pace``, and ``rslbot: `state:position` is no event; the events are ...``, whose list has `state` between `sent:group` and `moved`; `x` was not made |
| 894 | `kick user Sit Bot` on the simulator's console | `gone` acts, its `say` refused as not connected | Pass: `session lost: kicked: You have been logged out by an administrator.`, `handler gone: acting on state` and `handler gone: say /5 gone refused: the avatar is not connected to a region` in that second; the login ten seconds later fired `first` again, its `old` being absent after the lost session |

How many `state` events the bot fired in the first fall (item 891), from
the teleport at 11:23:16 to the landing at 11:23:23, beside how many
each handler was handed: the operator log has no line for an event, nor
for an event a filter turned away, so the count of events is read from
`every`, whose pace is 0 and whose `say` is done before the next event,
so that it was handed each one: 73, about eleven a second, as the
simulator reports a falling avatar. The handlers without a test were
handed: `watch` 9, at its pace of a second; `flood` 50, until its rate
limit disabled it; `tell` 2, the arrival and then the states that came
while it slept, folded into one. Of the handlers with a test, `region`
was handed the arrival and acted on it; `low` about as many as `watch`,
at the same pace, and acted on one; `slow` 2, the arrival, which its
test turned away at 250 m, and a minute later the landed state into
which all the others had folded. The second fall (item 892) gave 102.

Not covered on this rig: a seat that carries the avatar, as no object
here moves, which would make a state at every report of the seat's
place, folded by the pace as the fall's are; a state that returns
within the pace to what a handler was handed, so that the handler is
handed nothing at the pace's end, which the handlers' unit test
`back_where_it_was` drives with a sit on the ground and a stand within
half a second; and a seat the simulator has not placed, whose state has
no `position`, as OpenSim places the seat in the same message that
seats the avatar. A handler written in Rust beside a scripted one, which
is handed every state while the scripted one is handed its pace, is
driven by the bot tests of `bot_tests/pace.rs`, and a handler for
`state` with a `pause` by the unit tests of `scripted/tests/pace.rs`.
Nothing of this has been tried on Second Life.

## A teleport to a value

Run on 2026-12-08 after the place of an action's `tp` could be a value
(`add-tp-to-values`): `tp LOCATION`, `tp POSITION [REGION...]` and `tp X
Y [Z] [REGION...]` with `float` values among the coordinates, the form
picked by the type of the first argument and checked by `enable`; and a
`tp` that waits for a teleport under way. The debug build was used on a
simulator started fresh on a pipe, with `Rig Owner` as the second avatar
through `listen.py`, which sends the bot an instant message. `ctl` is
`rslbot ctl` on the run's own socket. The config is `login_url`, `user`,
`password`, `region = "Target"`, `position = [128.0, 128.0, 25.0]` and
`socket = true`; `persist` is off, so the bot starts in manual mode with
`Target/128/128/25` held, and `ctl home` makes it hold that place. The
startup script makes, before the login, `keep` (`placement`, `$ev.mode
== manual`, `tp $ev.location`); `back` (`state`, `$ev.old.region ==
Target` and `$ev.state.region != Target`, `tp $ev.old.position
$ev.old.region`); `floor` (`im:avatar`, the `float` parameters `x`, `y`
and `z` as 100, 120 and 30, `tp $params.x $params.y $params.z`); `named`
(`im:avatar`, the `string` parameter `place` as `Home`, `tp 128 128
$params.place`); and `first` (`state`, `$ev.old is null`, `tp
$ev.old.position`), of which only `first` is enabled; each of the others
is enabled with `ctl` for its row only. Where the avatar is, is read with
`ctl status`.

The first run, without the wait, found item 897 failing: `keep` acted and
handed over `tp 128 128 25 Target`, which was refused with `the avatar is
not connected to a region`, the `placement` event of the operator's `tp`
coming as that teleport begins. With `sleep 12s` before its `tp` the same
handler brought the avatar back. The change then made a `tp` wait for a
teleport under way (`View::teleporting`), and every row below was run
again on that build.

| # | Inject | Expected | Result (2026-12-08, OpenSim feccd9cc53) |
|---|---|---|---|
| 895 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-tp-to-values --strict` | All pass; the default build runs the tests of before and the new ones | Pass: 3061 tests in the default build (3029 before, 32 new: 23 in `scripted/tests/movement.rs`, besides "A location in a teleport", which moved there from `moved.rs` and now expects success, and the test that takes the place of the one that refused a value among the coordinates; 8 in `bot_tests/movement.rs`; 1 in `commands.rs` for `teleporting`); 108, 126 and 126 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy`; the change is valid |
| 896 | The bot started with the startup script above | The login gives `first` up with its line, and no teleport | Pass: `handler first: acting on state` and ``handler first: gave up on state: `$ev.old.position` is absent`` in the second of `connected, in region "Target"`, and no `teleporting` after it; on both runs |
| 897 | `ctl home`; `keep` enabled; `ctl tp 128 128 25 Home`; `ctl status` 15 seconds later | The avatar ends at 128, 128, 25 in `Target` | Pass on the build with the wait: `handler keep: acting on placement` in the second of `control: teleporting to "Home"`, then `connected, in region "Home"` and `handler: teleporting to "Target" at 128, 128, 25` in that second, and `connected, in region "Target"` four seconds later; `ctl status` gave `Target`, 128, 128, 27.35 (the ground), `mode: manual`. No refusal |
| 898 | `back` enabled; `ctl tp 100 120 25 Target`; `ctl tp 128 128 25 Home` six seconds later | The avatar ends near 100, 120 in `Target`; `back` has acted once | Pass: `handler back: acting on state` a second after `control: teleporting to "Home"`, and `handler: teleporting to "Target" at 100, 120, 17.56`, the height where the first teleport had landed it; `ctl status` gave `Target`, 100, 120, 17.55. `back` acted once, not on the event of the teleport to `Target` before, nor on that of its own arrival |
| 899 | `floor` enabled; `listen.py 45 im=10,30 text=up`; `ctl handler floor param z set 250` between the two messages; `ctl status` a second after each firing | 100, 120, 30, then 100, 120, 250 | Pass: `handler: teleporting to "Target" at 100, 120, 30`, and 25.51 a second later, falling; after `handler floor: z = 250`, `handler: teleporting to "Target" at 100, 120, 250`, and 246.97 a second later. A parameter's value is set while the handler is enabled |
| 900 | `named` enabled, the avatar landed at 100, 120, 17.55; `listen.py 25 im=10 text=go` | The avatar goes to `Home` at the height it had | Pass: `handler: teleporting to "Home" at 128, 128, 17.55`; `ctl status` gave `Home`, 128, 128, 26.03, the ground there |
| 901 | `ctl handler keep action tp '$ev.location' Home` and `ctl handler keep enable`; `who` for `im:avatar` with `tp '$ev.sender'`, enabled; `floor` made again with `x` of the type `int`, enabled | The action is set; each `enable` refused with its error | Pass: `handler keep: action: tp $ev.location Home`, then, each with status 1, ``rslbot: the action of `keep`: `tp $ev.location Home`: a `Location` is the whole place of a `tp`: nothing follows `$ev.location` ``, ``rslbot: the action of `who`: `tp $ev.sender`: `$ev.sender` is an `Avatar`, and a place is asked for there: a `tp` starts with a `Location`, a `Vector`, or X and Y as numbers or `float` values`` and ``rslbot: the action of `floor`: `tp $params.x $params.y $params.z`: `$params.x` is an `int`, and a `float` is asked for there`` |

Not covered on this rig: a placement with nothing held, as the config
names a region and the bot holds it from the start, which the unit test
`nowhere_to_go` drives; a position the simulator would not take, as
OpenSim keeps the avatar above its ground and a `state` event therefore
never carries a negative height here, which the unit test
`a_coordinate_the_command_refuses` and the bot test
`a_position_below_the_ground_is_refused_by_the_command` drive; and a
seat the simulator has not placed, whose state has no `position`, as
OpenSim places the seat in the same message that seats the avatar. A
`tp` that waits for a teleport that fails is driven by the bot test
`a_teleport_under_way_is_waited_for_until_it_fails`. Nothing of this has
been tried on Second Life.

## Avatars that come and go

Run on 2026-12-08 after `avatar:arrived` and `avatar:left` became events
of the `handler` command (`add-avatar-arrival-events`): read off
`$nearby.avatars` between two looks, the first list after an arrival of
the bot's avatar in a region taken in without an event, and the list
kept while RLV hides it. The debug build was used on a simulator started
fresh on a pipe, with `Rig Owner` as the second avatar through
`listen.py`, which logs in to `Target` at 124, 128 and logs out when its
time is up. `ctl` is `rslbot ctl` on the run's own socket. The config is
`login_url`, `user`, `password`, `region = "Target"`, `position = [128.0,
128.0, 25.0]` and `socket = true`, and a startup script that makes,
before the login, `greet` (`avatar:arrived`, `im $ev.avatar Welcome`),
`named` (`avatar:arrived`, `say /5 came $ev.avatar.name`), `bye`
(`avatar:left`, `say /5 left $ev.avatar.name`), `door` (`avatar`, `say /5
$ev.type`), `friends` (`avatar:arrived`, `$ev.avatar in $friends`, `say
/5 friend`), `paused` (`avatar:arrived`, pause key `$ev.avatar`, pause
`10m`, `say /5 once`) and `agree` (`avatar:arrived`, `$ev.avatar in
$nearby.avatars`, `say /5 agree`), and then `rlv mode on`. The firings are
read off the operator log, one `handler NAME: acting on ...` line each,
with what the handler said; the RLV restrictions of items 910 to 913 are
held by the worn `Relay` of earlier runs, the bot's avatar being at 10,
10 by then, out of the `Relay box`'s hearing.

| # | Inject | Expected | Result (2026-12-08, OpenSim feccd9cc53) |
|---|---|---|---|
| 902 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-avatar-arrival-events --strict` | All pass; the default build runs the tests of before and the new ones | Pass: 3096 tests in the default build (3061 before the change, 35 new: 3 in `events.rs`, 18 in the module `nearby` of `bot.rs`, 9 in `scripted/tests/arrivals.rs` and 5 in `bot_tests/nearby.rs`); of the tests of before, the three that count the table's entries count 71; 108, 126 and 126 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy`; the change is valid |
| 903 | `listen.py 100`, and the bot started while `Rig Owner` is in `Target` | Every handler enabled before the login; none acts on the login | Pass: `connected, in region "Target"` at 14:54:47 and no `acting on` line until `Rig Owner` left |
| 904 | `listen.py` ends, logging `Rig Owner` out | `bye` with `Rig Owner` and `door` with `avatar:left` | Pass: the helper ended at 14:56:23, and `handler bye: acting on avatar:left`, `said on channel 5: left Rig Owner`, `handler door: acting on avatar:left` and `said on channel 5: avatar:left` at 14:56:25 |
| 905 | `listen.py 30`: `Rig Owner` logs in, and out 30 seconds later | `greet`, whose `Welcome` the helper prints; `named` with `Rig Owner`; `door` with `avatar:arrived`; `agree`; `paused`; `friends` if the two are friends on this grid. On the logout `bye` and `door` | Pass but for the helper's print: in the second of `Rig Owner`'s `Complete movement` (14:56:36) `greet`, `named` (`came Rig Owner`), `door` (`avatar:arrived`), `friends` (`friend`: the grid lists `Rig Owner` as the bot's one friend), `paused` (`once`) and `agree` acted, and the log has `im [im_auto] Rig Owner (Rig Owner): Welcome`; the helper printed nothing of it. `listen.py` keeps nothing but object updates of what it hears before it prints `listening`, and the IM comes within that second. A handler `late` with `sleep 4s` before the same `im`, made with `ctl` for item 907, had its `Welcome late` printed by the helper as `autoresponse Sit Bot ...`, as did the `Welcome` of item 910, which came 8 seconds after the login. The logout at 14:57:08 fired `bye` and `door` at 14:57:11 |
| 906 | `listen.py 20` again, within the ten minutes | `greet` again, and not `paused` | Pass: at 14:57:24 `greet`, `named`, `door`, `friends` and `agree`, no `paused`; the logout at 14:57:46 fired `bye` and `door` at 14:57:47 |
| 907 | `listen.py 80`; `ctl tp 128 128 25 Home` 8 seconds after it listens, and `ctl tp 128 128 25 Target` 15 seconds after that, `Rig Owner` staying in `Target` | No handler acts in either region | Pass: the login fired the handlers of item 906 and `late`; then `connected, in region "Home"` at 14:58:24 and `connected, in region "Target"` at 14:58:39, with no `acting on` line until the helper's logout at 14:59:36, which fired `bye` and `door` in that second |
| 908 | `ctl tp 10 10 25`, and `listen.py 15` started at once | `greet` acts after the teleport has ended | Pass on the second try: `control: teleporting to "Target" at 10, 10, 25` and `teleport arrived` at 15:00:22, then the handlers of item 906, `greet` first, in that second. The simulator's log has `Complete movement of Rig Owner` between the start of the bot's teleport (its neighbour told of the agent) and its end (`Completed inform Sit Bot`). On the first try, with the helper started 0.2 s before the `tp`, the login was complete before the teleport began |
| 909 | `ctl handler x event avatar:near` | Refused with the list of the events | Pass: status 1, ``rslbot: `avatar:near` is no event; the events are ...``, whose list ends with `friend:offline`, `avatar`, `avatar:arrived`, `avatar:left`, `alert`; `x` was not made |
| 910 | `ctl say /77 @shownearby=n`; `listen.py 30`; `ctl say /77 @clear` 8 seconds after it listens | Nothing acts on the login; `greet` acts on the `@clear` | Pass: `rlv: Relay <cd4b8aef-...>: shownearby=n: set` at 15:00:51, the login at 15:00:55 and no `acting on` line; `clear: lifted 1 restriction` at 15:01:03 and in that second `greet`, `named`, `door`, `friends` and `agree`, and the helper printed `Welcome`. The logout at 15:01:25 fired `bye` and `door` in that second |
| 911 | `ctl say /77 @shownearby=n`; `listen.py 10`, a login and a logout; `ctl say /77 @clear` 6 seconds after | Nothing acts | Pass: no `acting on` line from 15:01:31 to after `clear: lifted 1 restriction` at 15:01:51 |
| 912 | `ctl say /77 @shownames=n`; `listen.py 12`; `ctl say /77 @shownames:<Rig Owner>=add`; `listen.py 12`; `ctl say /77 @clear` | Nothing acts for the first login; `greet` acts for the second | Pass: no `acting on` line for the first login and logout; `rlv status` listed `shownames` and `shownames:7e570000-...-0000000000aa` of the `Relay`, and the second login fired `greet`, `named`, `door`, `friends` and `agree` at 15:02:28, its logout `bye` and `door` at 15:02:42 |
| 913 | `ctl say /77 @shownearby=n`; `ctl rlv mode override`; `listen.py 12`; `ctl rlv status`; `ctl say /77 @clear` | Nothing acts | Pass: no `acting on` line; `rlv status` still said `rlv: override` after the logout, and the `say` of the `@clear` then gave `rlv: on again; `say` was exempt` |

How long after the helper's login and logout the events fired: an
arrival in the second of the simulator's `Complete movement` of `Rig
Owner`, the first list that names it coming within that second; a
leaving from the same second to three seconds after the helper ended,
as the simulator drops the avatar from its list.

Not covered on this rig: a third avatar, and so two arrivals in one
look, the four steps of "One hidden avatar" and a crowd, which the bot
tests and the module `nearby` of `bot.rs` drive; an avatar that crosses
the border on foot, which the rig's helper cannot do; a list that the
simulator cuts short, which needs more avatars than a
`CoarseLocationUpdate` carries; and `paused` acting again once its ten
minutes are over. Nothing of this has been tried on Second Life.

## Timers

Run on 2026-12-08 after `timer` became an event of the `handler` command
(`add-timer-handlers`): a handler for it is handed a `timer` event each
time its pace has passed, `rate pace` setting it, none until it is set;
the count starts when the handler begins to act, goes on without a
session, and hands one event at a time. The debug build was used on a
simulator started fresh on a pipe, with `Rig Owner` as the second avatar
through `listen.py 600`, whose output was stamped with the local time to
the millisecond. `ctl` is `rslbot ctl` on the run's own socket. The config
is `login_url`, `user`, `password`, `region = "Target"`, `position =
[128.0, 128.0, 25.0]` and `socket = true`, and a startup script that
makes, before the login: `tick` (pace `5s`, `say tick`), `online` (pace
`5s`, `$me.online == true`, `say online`), `early` (pace `2s`,
`$me.online == false`, `try say early`), `slow` (pace `5s`, `sleep 12s`
and `say slow`) and `nopace` (no pace, `say nopace`), each for `timer`
and enabled but `nopace`; then `sleep 0` and `handler nopace enable`, the
last line. The handlers say their lines on channel 0, not on channel 5 as
the task had it, since `listen.py` hears channel 0 only. The firings are
read off the operator log, one `handler NAME: acting on timer` line each,
and the moments of the lines off the helper's output.

| # | Inject | Expected | Result (2026-12-08, OpenSim feccd9cc53) |
|---|---|---|---|
| 914 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-timer-handlers --strict` | All pass; the default build runs the tests of before and the new ones | Pass: 3132 tests in the default build (3096 before the change, 36 new: 2 in `events.rs`, 29 in `scripted/tests/timer.rs` and 5 in `bot_tests/timer.rs`); of the tests of before, the four that count the table's entries count 72, and two of `scripted/tests/pace.rs` expect the error of `rate pace` naming `state` and `timer`; 108, 126 and 126 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy`; the change is valid |
| 915 | The bot started with `handler nopace enable` as the last line of the head instead, right after the lines that make `nopace` | Refused, naming `rate pace` | Pass, but not as the task had it: the head's refusal is a config error, as the README says of every setting command there, so the bot wrote ``rslbot: a.toml: `startup`: line 7: the handler `nopace` is for `timer` and has no pace; `handler nopace rate pace DURATION` gives it one`` and exited with status 2, before any login. The rest of the script cannot go on after a refused line of the head; item 916 has the `enable` in the rest |
| 916 | The bot started with the startup script above | Every handler but `nopace` enabled before the login; `nopace`'s `enable` refused naming `rate pace`, and the rest goes on | Pass: `handler slow: enabled` at 19:34:08.38, `logging in` at 19:34:08.40; in the second of `connected, in region "Target"` the script's rest began, and ``startup: line 25 refused: the handler `nopace` is for `timer` and has no pace; `handler nopace rate pace DURATION` gives it one; it was the last command of the startup script``. `ctl handler nopace show` gave `pace: none`. The other handlers acted from 19:34:13 on |
| 917 | `listen.py 600`; its output for 25 seconds | `tick` and `online` five seconds apart; `slow` twelve or more | Pass: `tick` at 19:34:28.300, 33.303, 38.304, 43.302, 48.302, 53.300 and 58.302, `online` 2 to 6 ms after each; `slow` at 19:34:25.302, 37.302 and 49.301, 12.0 seconds apart: its sleep ends a whole pace late, so it is handed its next event at once and the count goes on from then |
| 918 | `ctl handler tick show`; `ctl handler tick rate pace 0` | `pace: 5s`; the second refused | Pass: `pace: 5s` after `rate limit: 50 in 1m`; status 1, ``rslbot: `0` is no pace for `tick`: the pace of a handler for `timer` is longer than `0`, `1s` or more`` |
| 919 | `ctl handler tick rate pace 20s` | The next `tick` twenty seconds after the last | Pass: the command at 19:34:59.851, the last `tick` at 58.302, the next at 19:35:18.307 and 38.302 |
| 920 | `ctl handler tick rate pace 5s`; `ctl handler tick disable` seven seconds later, and `ctl handler tick enable` four seconds after that | The next `tick` a whole pace after the `enable` | Pass: the pace set at 19:35:49.270, more than five seconds after the `tick` of 38.302, so `tick` was handed one at once (49.269) and the next at 54.268; `disable` at 19:35:56.290, `enable` at 19:36:00.308, and `tick` at 19:36:05.309, 5.0 seconds after it |
| 921 | `ctl handler tick rate pace 1s` | `tick` disabled within a minute, with the line of the rate limit | Pass: the command at 19:36:12.368, and ``handler tick: disabled by its rate limit of 50 in 1m; `handler tick enable` switches it on again`` at 19:37:00.466, on its 51st firing in the period that began with its `tick` of 19:36:05; `handler list` gave `tick	timer	disabled by its rate limit of 50 in 1m` |
| 922 | `ctl handler x event timer:hour` | Refused with the list of the events | Pass: status 1, ``rslbot: `timer:hour` is no event; the events are ...``, whose list ends with `avatar:left`, `alert`, `timer`; `x` was not made |
| 923 | `ctl handler greet event im`; `ctl handler greet rate pace 5s` | Refused, naming `state` and `timer` | Pass: status 1, ``rslbot: the handler `greet` is for `im`: only a handler for `state` or `timer` has a pace`` |
| 924 | `ctl handler tick rate pace 5s`, `ctl handler tick enable`; `kick user Sit Bot` on the simulator's console 19 seconds later | `online` does not act while there is no session; `tick` is refused with one line of the operator log a pace; both go on after the login | Pass: `session lost: kicked` at 19:37:55.449; `tick` at 55.976 and 19:38:00.974, each with `handler tick: say tick refused: the avatar is not connected to a region`; no `online` line in between, its events of 58.3 and 03.3 turned away by its test; `early` acted at 56.306 and every two seconds after, its `say` refused, and `slow`, kicked in its sleep, had its `say slow refused` at 19:38:01.307. The login at 19:38:05.646 was followed by `tick` at 05.976 and `online` at 08.303, every five seconds, and by no `early` |
| 925 | The bot and the simulator stopped (`ctl quit`, `quit`); the bot started again with the same script, the simulator 18 seconds later | `early` acts before the first login and not after it; nothing of `online` until the login | Pass: `login failed (network): io: Connection refused` at 19:38:42.427, and `early` from 19:38:44.315 every two seconds, each with `say early refused: the avatar is not connected to a region`, `tick` every five seconds and `slow` every twelve, the same; the login at 19:39:12.327, `connected` at 19:39:14.009, the last `early` at 19:39:12.319 and none after; `online` acted first at 19:39:17.318, with `tick` |

`early` did not act before the login of item 916: the login took 0.6
seconds, less than its pace, and `$me.online` was true from the friends
list of 19:34:08.634 on. Item 925 stands for the row, with the simulator
stopped while the bot started; item 924 shows the same handler on a lost
session.

How the moments came out: the lines `listen.py` printed for `tick` were
4.998 to 5.003 seconds apart for as long as the pace was `5s`, and those
of `slow` 11.998 to 12.003, so the main loop's lateness, a few
milliseconds a pass, did not add up over the run. One pair, the `online`
and `slow` of 19:37:13, the helper printed at 19:37:15.07 and the
stamping pipe wrote at 19:37:15.23, while the bot's own log has them in
the second of 13: a stall of this machine outside the bot, after which
`online` was back at 19:37:18.302. The stamps of the operator log are
those of a pipe through `date`, some milliseconds behind; the helper's
are nearer the simulator.

Not covered on this rig: a pace of an hour or longer, and a day of ticks
without drift, which the unit tests of `scripted/tests/timer.rs` drive on
a clock the test moves (`every_hour_and_not_at_once`, `a_late_pass`); a
machine that sleeps, which `the_bot_did_not_run` stands for with a pass
four hours late; and a handler written in Rust that wants `timer`, which
`bot_tests/timer.rs` drives. Nothing of this has been tried on Second
Life.

## `not` and tests for empty

Run on 2026-12-08 after `not` and `!` came into expressions and `is
empty` and `is not empty` into tests (`add-not-and-empty-tests`): `not`
over a test or a bracket, which leaves a test that is not decided as it
is, and the test for empty on a text, a list of values and a list the
bot keeps. The debug build was used on a simulator started fresh on a
pipe, with `Rig Owner` as the second avatar through `listen.py`, and the
two asker boxes of `Rig Owner` left in `Target` (`Asker box` on channel
78, `Asker box 2` on 79). `asker.py 1 nobox` and `listen.py 3 as=alt`
logged both helper accounts in once before the bot started, so that the
grid knows their names. `ctl` is `rslbot ctl` on the run's own socket. The
config is `login_url`, `user`, `password`, `region = "Target"`,
`position = [128.0, 128.0, 25.0]` and `socket = true`, with no `[perms]`
table, so that no `accept-script` is made, and this startup script:

```toml
startup = '''
rlv mode on
global banned type set<Avatar>
global banned add "Rig Alt"
global dangerous type set<RequestKind>
global dangerous add attach
handler alone event timer
handler alone rate pace 5s
handler alone filter add $nearby.avatars.quick() is empty
handler alone action say /5 alone
handler alone enable
handler company event timer
handler company rate pace 5s
handler company filter add $nearby.avatars.quick() is not empty
handler company action say /5 company
handler company enable
handler notbanned event request:script
handler notbanned filter expression not ( $ev.sender.person in $globals.banned )
handler notbanned action accept $ev
handler notbanned enable
handler some event request:script
handler some filter expression not ( $ev.permissions not in $globals.dangerous )
handler some action decline $ev
handler some enable
handler box event dialog
handler box filter add $ev.buttons is empty
handler box action im "Rig Owner" textbox
handler box enable
'''
```

The firings are read off the operator log, one `handler NAME: acting on
...` line each, stamped through `ts`.

| # | Inject | Expected | Result (2026-12-08, OpenSim feccd9cc53) |
|---|---|---|---|
| 926 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web` and with `--features xmpp`; `openspec validate add-not-and-empty-tests --strict` | All pass; the default build runs the tests of before and the new ones | Pass: 3204 tests in the default build (3132 before the change, 72 new: 55 added to the test files there were, among them `scripted/tests/expressions.rs`, `is.rs`, `lazy_lists.rs` and `nearby.rs`, the `View` counts in `handler.rs` and `bot.rs` and `filter add not` in `control.rs`, 12 in `scripted/tests/outcomes.rs`, one for each row of the table of outcomes, and 5 in `bot_tests/empty.rs`); of the tests of before, the one that expected the refusal of `not` was rewritten to the new errors, and those that quoted the errors of `is` and of a list the bot keeps on the left expect the new words; 108, 126 and 126 in `russel-bot` without the modules, with the web interface only and with the gateway only; no warning of `clippy`; the change is valid |
| 927 | The bot started with the script above, nobody else in `Target` | Every handler enabled before the login; `alone` acts every five seconds, `company` not | Pass: the expressions stored as `not ( $ev.sender.person in banned )` and `not ( $ev.permissions not in dangerous )`, every `enabled` before `logging in`; `connected, in region "Target"` at 19:19:29, and `handler alone: acting on timer` at 19:19:34, 39, 44 and 49, with `said on channel 5: alone` |
| 928 | `listen.py 30`: `Rig Owner` logs in to `Target`, and out 30 seconds later | `company` acts while `Rig Owner` is in the region and `alone` does not; the other way round once it has left | Pass: the helper listened at 19:19:50.78; `company` acted at 19:19:54, 59, 19:20:04, 09, 14 and 19, and no `alone` in between; the helper ended at 19:20:21.9, and `alone` acted from 19:20:24 on, no `company` |
| 929 | `ctl handler alone rate pace 1s`, the same for `company`; `ctl tp 128 128 25 Home`; the paces back to `5s` four seconds later | Neither acts between the arrival in `Home` and the simulator's list of its avatars | Pass: `teleporting to "Home"` at 19:20:42.818, `connected, in region "Home"` at 43.194; the events of 43, 44, 45 and 46, the first in the teleport, acted on nothing and wrote no line, and `alone` acted at 47 once the list had come. The paces were made `1s` for this row only, so that an event falls into the second or so the list takes: at `5s` one falls there one time in five |
| 930 | `ctl tp 128 128 25 Target`; `ctl rlv cmd @shownearby=n` | With `shownearby` held neither acts, and no line is written | Pass: `rlv: operator: shownearby=n: set` at 19:21:03.70, `rlv status` with `operator: shownearby`; the events of 07, 12 and 17 acted on nothing and wrote nothing |
| 931 | Both handlers disabled, their filters cleared and written without `quick()`, `$nearby.avatars is empty` and `$nearby.avatars is not empty`, and enabled again | Each event writes the line naming `shownearby`, and neither acts | Pass: at 19:21:29, 34, 39 and 44 ``handler alone: lookup of `$nearby.avatars` failed: RLV hides the avatars nearby (shownearby)`` and the same of `company`, and no `acting on` line |
| 932 | `ctl rlv cmd @clear`, the tests with `quick()` again; `listen.py 25`; `ctl say /79 textbox -7701`; `ctl say /78 dialog -7700 Red Green`; `ctl dialog list` | `box` sends its message for the text box and not for the menu | Pass: `clear: lifted 1 restriction`; `dialog 1 of Asker box 2 ...: waits`, `handler box: acting on dialog:text` and `im [im_auto] Rig Owner (Rig Owner): textbox`, which the helper printed as `autoresponse Sit Bot ...: textbox`; for dialog 2, the menu, no `handler` line, and `dialog list` had both `waiting`. Both were then ignored with `ctl dialog ignore` |
| 933 | `ctl handler notbanned show`; `ctl handler x event request:script`; `ctl handler x filter expression '!' '(' '$ev.kind' == anim ')'`, `show`; `ctl handler x filter expression not`; `... expression '!(' '$ev.kind' == anim ')'`; `... filter add not '$ev.kind' == anim`; `... filter add trusted is empty`; `... filter add '$friends' is null`; `handler y` for `request:script` with `filter add '$ev.sender' is empty`, an action, and `enable` | The expression with `not`; `x` stored and shown with `not`; the next five refused with their words; `enable` of `y` refused | Pass: `filter:` / `1. not ( $ev.sender.person in banned )`; `handler x: expression 1: not ( $ev.kind == anim )`, the same in `show`; status 1 each: ``a test or a `(` is expected after `not` ``; `` `!(`: `!` is a word of its own, with a space after it, as in `! ( ... )`; a text that starts with `!` stands on the right of an operator ``; ``` `handler NAME filter add` takes one test and no `not` before it: a test with `not` before it is written in an expression, `handler x filter expression not LEFT OP RIGHT` ```; `` `trusted` is no value: the left side of a test is `$ev.FIELD`, `$params.PARAM` or `$me` ``; `` `$friends` is a list the bot keeps and no value: it stands on the right of `in` and `not in` and on the left of `is empty` and `is not empty` only, and `$friends.ready()` is a `bool` ``; `x` kept its one entry; `y` took the test and `enable` gave status 1, ``test 1 of `y`: `$ev.sender` is an `Object`, and a `string` is asked for there: `is empty` asks about a text or a list``. Both deleted |
| 934 | `ctl friends`; `ctl group list`; four handlers for `im:avatar` that `say` a line: `fe` with `$friends is empty`, `fs` with `$friends is not empty`, `ge` with `$groups is empty`, `gs` with `$groups is not empty`; `listen.py 6 im=1 text=hi` | Each holds or not as the two lists say | Pass: `friends` printed `Rig Owner` and `group list` nothing (the grid listed 0 groups at the login, the simulator having forgotten them); on `hi` the helper heard `Sit Bot: friends-some` and `Sit Bot: groups-empty`, and neither `fe` nor `gs` acted |
| 935 | `asker.py as=alt name="Alt box"`, two boxes of `Rig Alt` on the same channels; `ctl say /78 ask 16`; `ctl perms waiting` | `notbanned` accepts the request of `Rig Owner`'s box; that of `Rig Alt`'s box waits | Pass: `handler notbanned: permission request (anim) from Asker box <...> of Rig Owner <...aa>: accepted` and the box's `granted: 16`; `permission request (anim) from Alt box <...> of Rig Alt <...a1>: waits`, the one line of `perms waiting`. Then `ctl decline anim` |
| 936 | `ctl handler notbanned disable`; `ctl say /79 ask 48`; `ctl say /79 ask 16`; `ctl perms waiting` | `some` declines a request for animations and attaching, and not one for animations alone | Pass: `handler some: permission request (anim, attach) from Asker box 2 ...: declined` and the same for `Alt box 2`, each box saying `granted: 0`; for `ask 16` no `handler` line, and both requests waited. `notbanned` was disabled so that the two handlers did not race for one request; both requests were declined at the end |
| 937 | An object that a group owns, or one whose owner the simulator does not name, asks for permissions | Neither `notbanned` nor a handler with `$ev.sender.person not in banned` accepts it, and one with `$ev.sender.person is null or not ( $ev.sender.person in banned )` does | Not run: the rig has no such object. No helper deeds an object to a group, and OpenSim names the owner of every box. The scenarios "No avatar behind it", "Let through on purpose" and "Not over an absent value" stand for the row, in `scripted/tests/outcomes.rs` and `expressions.rs`, and `not_over_an_owner_that_is_no_avatar` of `bot_tests/empty.rs` through a bot on a stand-in for the simulator |

Not covered on this rig: an avatar with no friend and in no group at
once, since `Rig Owner` is the bot's friend here; a list that does not
come within 5 seconds, which the simulator always sends in time, and
`must()` turning an event away for it; the counts of `View` read by a
handler written in Rust; and an object with no avatar behind it, as item
937 says. All of these are unit-tested, the list that does not come and
`$groups is empty` waiting for it also through a bot on a stand-in for
the simulator. The run rezzed the two boxes of `Rig Alt` and deleted them
at its end, leaving the asker boxes of `Rig Owner` in `Target`; nothing
is saved. Nothing of this has been tried on Second Life.

## The time of day

Run on 2026-12-08 after `zone(ZONE)` came to a `time` (`add-local-time`):
the parts of a moment in `UTC`, `SLT`, `local`, an offset or a zone by
name, a `localtime` read through its fields, the enum `Weekday`, and the
Cargo feature `timezones`, without which a build reads `UTC` and offsets
only. The debug build was used on a simulator started fresh on a pipe,
with `Rig Owner` as the second avatar through `listen.py 200`. The host
is set to `Europe/Kiev` (+02:00). `ctl` is `rslbot ctl` on the run's own
socket. The config is `login_url`, `user`, `password`, `region =
"Target"`, `position = [128.0, 128.0, 25.0]` and `socket = true`, and a
startup script that makes, each for `timer` with the pace `5s`, the
parameters `h` and `m` of the type `int` and the action `say /5 NAME`:
`clock` with the tests `$ev.time.zone(local).hour == $params.h` and
`$ev.time.zone(local).minute == $params.m`, and `slt`, `warsaw` and
`india` likewise on `zone(SLT)`, `zone("Europe/Warsaw")` and
`zone(+05:30)`; and `days`, with the global `today` of the type
`set<Weekday>` and the test `$ev.time.zone(UTC).weekday in $globals.today`. `h` and `m` of each
were written into the script as it was made, from `date`, `TZ=...
date` of the zone, a minute ahead. The firings are read off the operator
log, one `said on channel 5: NAME` line each.

| # | Inject | Expected | Result (2026-12-08, OpenSim feccd9cc53) |
|---|---|---|---|
| 938 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo test -p russel-core -p russel-handlers` and `cargo clippy` of the two, which build without `timezones`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`, with `--features web`, with `--features xmpp` and with `--no-default-features --features timezones`; `openspec validate add-local-time --strict` | All pass; the default build runs the tests of before and the new ones; the tests of the three refused forms run without the feature | Pass: 3258 tests in the default build (3204 before the change, 54 new: 1 in `log.rs`, 13 in `zones.rs`, 11 in `events.rs`, 25 in `scripted/tests/zones.rs` and 4 in `bot_tests/zones.rs`); no test of before changed. 2522 in `russel-core` and `russel-handlers` without the feature, among them `without_the_feature_the_database_zones_are_refused` of `zones.rs` and `without_the_feature` and `what_it_still_reads` of `scripted/tests/zones.rs`; 108, 126, 126 and 108 in `russel-bot` without the modules, with the web interface, with the gateway and with time zones alone; no warning of `clippy`; the change is valid |
| 939 | The default build started with the script above at 20:23:07 UTC, `h` and `m` set to 22:24 (`local`), 12:24 (`SLT`), 21:24 (Warsaw) and 01:54 (India) | Each of `clock`, `slt`, `warsaw` and `india` says its line in that minute and in no other | Pass: every handler enabled before `logging in`, `connected` at 20:23:08; each of the four said its line twelve times, from 20:24:02 to 20:24:57, and at no other moment of the run, which went on to 20:26 |
| 940 | `ctl global today add tue` (`date -u` gave Tuesday) at 20:23:22; `ctl global today clear` and `ctl global today add sat` twelve seconds later | `days` acts with `tue` and not with `sat` | Pass: `day` at 20:23:22, 27 and 32, and none after the list held `sat` |
| 941 | `ctl handler warsaw show` | The test without quotes | Pass: `1. $ev.time.zone(Europe/Warsaw).hour == $params.h` and `2. ... .minute == $params.m` |
| 942 | `ctl handler x filter add '$ev.time.zone(Mars/Olympus).hour' == 8`, the same with `zone(+1)` and with `zone()` | Each refused with its words when run | Pass: status 1 each; `` `Mars/Olympus` is no time zone the time zone database has: a zone is `UTC`, `SLT`, `local`, an offset such as `+01:00` or a name such as `Europe/Warsaw` ``; `` `+1` is no time zone: an offset is `+HH:MM` or `-HH:MM`, with HH from 00 to 23 and MM from 00 to 59, as `+01:00` ``; `` `zone()` takes a zone between its brackets, as `zone(UTC)`; ... ``, each after the value written out; `x` had no test |
| 943 | `ctl handler x filter add '$ev.time.hour' == 8`, a pace, an action and `enable` | The test added, and `enable` refused naming `zone()` | Pass: `handler x: test 1: $ev.time.hour == 8`; status 1, ``test 1 of `x`: `$ev.time.hour`: a `time` has no `hour`: the parts of a moment are read in a time zone, with `zone()`, as in `$ev.time.zone(UTC).hour` `` |
| 944 | `ctl handler x filter clear`, `filter add '$ev.time.zone(UTC)' == 8`, `enable` | `enable` refused naming `localtime` | Pass: ``test 1 of `x`: `$ev.time.zone(UTC)` is a `localtime`, which no test compares`` |
| 945 | `ctl global today add monday` | Refused naming `Weekday` | Pass: status 1, `` `monday` is not a `Weekday`: the names are `mon`, `tue`, `wed`, `thu`, `fri`, `sat`, `sun` `` |
| 946 | The bot stopped, and started again with `TZ=Asia/Tokyo` and `clock`'s `h` and `m` from `TZ=Asia/Tokyo date`, 05:27 | `clock` acts on the hour of Tokyo | Pass: `connected` at 20:26:12, and `clock` twelve times from 20:27:01 to 20:27:56 UTC, which is 05:27 in Tokyo; by the host's own zone it would have been 22:27 |
| 947 | `rslbot` built with `--no-default-features`, the same script with `sleep 0` as its first line | The commands with `zone(local)`, `zone(SLT)` and `zone("Europe/Warsaw")` refused, each naming `timezones`, and the rest carried out | Pass, but not as the task had it: a refused command of the rest stops the startup script, as the README says of every command there (and of the head, where it is a config error with status 2; `sleep 0` was put first for that). The first such command, `clock`'s test on `zone(local)` in line 8, was refused with `` `$ev.time.zone(local).hour`: `local` needs the time zone database, and this `rslbot` was built without the feature `timezones`: it reads `UTC` and an offset such as `-08:00` only; the startup script stops here: 39 commands after it will not be carried out ``. The other two forms, and `local` again, through `ctl handler y filter add`, each gave status 1 with the same words naming `SLT` and `Europe/Warsaw`, the last written with its quotes as one shell word; `ctl handler y filter add '$ev.time.zone(UTC).weekday' == mon` was added. Item 949 has the script without the three |
| 948 | `ctl handler x event timer`, `filter add '$ev.time.zone(-08:00).hour' == 8`, a pace, an action, `enable` | Added and enabled | Pass: `handler x: test 1: $ev.time.zone(-08:00).hour == 8`, `handler x: enabled` |
| 949 | The same build started again with the script less the lines of `clock`, `slt` and `warsaw`, `india` at 01:59; `ctl global today add tue` | `india` and `days` act as in items 939 and 940 | Pass: `connected` at 20:28:52; `day` from 20:28:56 every five seconds, and `india` twelve times in the minute 20:29 UTC, 01:59 in India, and in no other |

Not covered on this rig: the night the clock is put forward or back,
which `second_life_time_is_los_angeles_all_year` of `zones.rs` stands for
with the moments of 8 March and 1 November 2026 by the time of Second
Life; a host without a time zone database, which
`no_such_name_and_no_database_are_told_apart` stands for with an empty
database of `jiff`; a host whose `local` is `Europe/Warsaw`, which
`at_night` of `scripted/tests/zones.rs` reads off the host and names the
zone where it is not; Windows, where `jiff` brings its own copy of the
database; and Second Life. Nothing is saved; the simulator was stopped at
the end.

## Variables

Run on 2026-12-08 after the lists became variables
(`replace-lists-with-variables`): a handler's parameters and the globals,
made and changed with one set of forms, the name before the form; `set<T>`
beside `list<T>`; `$globals.NAME`; a `Vector` as the place of `tp`; and the
sets of the rules of `perms` among the parameters of their handlers. The
commands of the earlier sections of this file were brought to the new
forms where a reader would run them again: a list became a global of the
type `set<T>`, read as `$globals.NAME`, and `param add` and `param set`
put the name first. What those sections recorded as results keeps the
words of its time. The debug build was used on a simulator started fresh
on a pipe, with `Rig Owner` as the second avatar through `listen.py` and
`friend.py`. `ctl` is `rslbot ctl` on the run's own socket. The config is
`login_url`, `user`, `password`, `region = "Target"`, `position =
[128.0, 128.0, 25.0]` and `socket = true`, and a startup script that
makes `tp` (`request:tp`, the parameter `trusted` of the type
`set<Avatar>` holding `"Rig Owner"`, `$ev.sender in $params.trusted`,
`accept $ev`); the global `greeting`, a `string` set to `Hello from the
rig`, and `greet` (`im:avatar`, `im $ev.sender $globals.greeting`);
`club` (`im:avatar`, the parameter `spot` of the type `Vector` set to `120
130 25`, `$ev.text == "go"`, `tp $params.spot Target`); and `perms
autoaccept friend "Rig Owner"`. The messages are `Rig Owner`'s, sent by
`listen.py 8 im=2` or `listen.py 10 im=2 text=go`, and the answers are the
helper's `autoresponse` lines.

| # | Inject | Expected | Result (2026-12-08, OpenSim feccd9cc53) |
|---|---|---|---|
| 950 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo test -p russel-core -p russel-handlers`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`; `openspec validate replace-lists-with-variables --strict` | All pass; the default build runs the tests of before, less those the change named, and the new ones | Pass: 3289 tests and 1 ignored in the default build (3258 before the change; 38 test functions taken out or renamed, and 69 new or renamed, among them 28 in `scripted/tests/variables.rs`, 16 in `scripted/vars.rs` and 8 in `bot_tests/variables.rs`); 108 in `russel-bot` without the modules; no warning of `clippy`; the change is valid |
| 951 | The bot started with the startup script above | Every line carried out before the login | Pass: lines 1 to 21 answered at 22:58:17, among them `handler tp param trusted: added 1 value; it holds 1 value`, `global greeting = Hello from the rig`, `handler club param spot = 120, 130, 25` and `friend: Rig Owner is auto-accepted`, before `logging in as Sit Bot`; `connected` at 22:58:18 |
| 952 | `listen.py 15 offer=4` | `tp` accepts the offer | Pass: `handler tp: acting on request:tp` and `handler tp: teleport offer from Rig Owner <...aa>: accepted` at 22:58:36 |
| 953 | `ctl handler tp param trusted remove "Rig Owner"` while `tp` is enabled; `listen.py 15 offer=4`; `ctl perms waiting` | Removed; the next offer waits | Pass: `handler tp param trusted: removed 1 value; it holds nothing`, `tp` still enabled; `teleport offer from Rig Owner <...aa>: waits; ...` at 22:58:57, and `perms waiting` lists it. Written `'"Rig Owner"'`, the quotes go in as part of the name, since each shell word is one argument already: `nothing removed; it holds 1 value` |
| 954 | A message; `ctl global greeting set Good evening from the rig`; a message | `Hello from the rig`, then the new text | Pass: `autoresponse Sit Bot ...: Hello from the rig` at 22:59:19, `global greeting = Good evening from the rig`, then `autoresponse ...: Good evening from the rig` at 22:59:29 |
| 955 | `go`; `ctl status`; `ctl handler club param spot set 60 200 30`; `go`; `ctl status` | The avatar at `spot`, and then at the new place | Pass: `handler: teleporting to "Target" at 120, 130, 25` and `position: 120, 130, 25.35`; `handler club param spot = 60, 200, 30` while `club` was enabled; `handler: teleporting to "Target" at 60, 200, 30` and `position: 60, 200, 1.23`, the ground below the point, as a teleport there puts an avatar that does not fly |
| 956 | `ctl global greeting delete`; `ctl handler tp param trusted delete`; `ctl handler greet disable` and `ctl handler tp disable`, and each `delete` again | Each refused naming the handler while it is enabled, and done after `disable` | Pass: status 1, `` the enabled handler `greet` reads the global `greeting`, which is deleted only while no enabled handler reads it: `handler greet disable` first ``, and the same for `tp` and its parameter `trusted`; after `disable` status 0, `global greeting: deleted` and `handler tp param trusted: deleted`; `ctl global` then said `there are no globals` |
| 957 | `ctl global greeting type string` and `set Hello from the rig` again; `ctl handler accept-friend param`; `... param avatars show`; `ctl perms status`; `ctl global`; `friend.py end`, then `friend.py offer` | The rule's sets in its handler; `friend: Rig Owner`; `greeting` alone among the globals; the offer accepted | Pass: `avatars	set<Avatar>	1` and `except_avatars	set<Avatar>	0`; `avatars	set<Avatar>	1` and `rig owner`; `friend: Rig Owner`; `greeting	string	Hello from the rig` alone; `handler accept-friend: friendship offer from Rig Owner <...aa>: accepted` at 23:00:27, and `friend.py` printed `accepted` |
| 958 | `ctl handler accept-friend delete`; `ctl perms status` | The rule goes with its handler | Pass: `handler accept-friend: deleted`, then `friend: none` |
| 959 | `ctl list`; `ctl handler greet param set x y`; `ctl handler tp filter add '$ev.sender' in trusted` | Each refused with its words | Pass: status 1 each: `` there is no `list` command: a list is a variable now, `global NAME FORM` for one that several handlers read and `handler NAME param PARAM FORM` for one a handler reads, ... ``; `` `set` is a form and no name: the name comes first and the form after it, as in `handler greet param x set y` ``; `` `trusted` is no list: a parameter or a global is written out, `$params.trusted` or `$globals.trusted`; ... ``, and the filter of `tp` unchanged |
| 960 | A second run directory: the bot started with a script of `handler greet event im:avatar`, `list trusted type Avatar` and `list trusted add "Rig Owner"` | Exit with status 2 naming line 2, before any login | Pass: `` rslbot: cfg.toml: `startup`: line 2: there is no `list` command: ... ``, status 2, and no login |

Not covered on this rig: a set of many hundred avatars, which nothing on
the rig makes; and a name in every form Second Life's display names
take, which the rig's three accounts cannot show. A variable is read by
`enable` and by the firings as the tests of `scripted/tests/variables.rs`
show, and is not saved; the simulator was stopped at the end, and the
friendship of `Rig Owner` and `Sit Bot` was left as it was found.

## An action that writes, and the handler depended on

Run on 2026-12-08 after actions could write variables
(`add-variable-writes-and-parent`): `set`, `add`, `remove` and `clear` of
`handler TARGET param PARAM` and of `global NAME` in an action, `this`
and `parent` in place of a handler's name inside an action, and
`$parent.params.NAME` in a dependent handler. The debug build was used
on a simulator started fresh on a pipe, with `Rig Owner` as the second
avatar through `listen.py`. `ctl` is `rslbot ctl` on the run's own
socket. The config is `login_url`, `user`, `password`, `region =
"Target"`, `position = [128.0, 128.0, 25.0]` and `socket = true`, and a
startup script that makes `greet` (`im:avatar`, the parameter `seen` of
the type `set<Avatar>`, the parameter `message`, a `string` set to `Hello
from the rig`, `$ev.sender not in $params.seen`, and the commands `im
$ev.sender $params.message` and `handler this param seen add
$ev.sender`); `greet:again` (`im:avatar`, `$ev.sender in
$parent.params.seen`, `im $ev.sender $parent.params.message again`); the
global `last`, a `string`; and `note` (`im:avatar`, `global last set
$ev.text`). The messages are `Rig Owner`'s, sent by `listen.py 14
im=2,8` or `listen.py 8 im=2` with a `text=`, and the answers are the
helper's `autoresponse` lines.

| # | Inject | Expected | Result (2026-12-08, OpenSim feccd9cc53) |
|---|---|---|---|
| 961 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo test -p russel-core -p russel-handlers`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`; `openspec validate add-variable-writes-and-parent --strict` | All pass; the default build runs the tests of before and the new ones | Pass: 3347 tests and 1 ignored in the default build (3289 before the change, and 58 new: 34 in `scripted/tests/writes.rs`, 14 in `scripted/tests/family.rs`, 7 in `bot_tests/writes.rs`, and one each in `scripted/tests.rs`, `bot_tests.rs` and `scripted/vars.rs`); 108 in `russel-bot` without the modules; no warning of `clippy`; the change is valid |
| 962 | The bot started with the startup script above | Every line carried out before the login | Pass: lines 1 to 18 answered at 23:57:00, among them `handler greet: action: im $ev.sender $params.message; handler this param seen add $ev.sender` and `handler note: action: global last set $ev.text`, before `logging in as Sit Bot`; `connected` in the same second |
| 963 | Two messages, 6 s apart | The first answered with the greeting alone, the second with `again` | Pass: `autoresponse Sit Bot ...: Hello from the rig` with `greet` and `note` acting at 23:57:07, then `autoresponse ...: Hello from the rig again` with `greet:again` and `note` at 23:57:13. The log has the line of each action and none for the writes |
| 964 | `ctl handler greet param seen show`; `ctl handler greet param seen remove` with the UUID it gave; a message | `Rig Owner`'s UUID; 1 removed; greeted anew | Pass: `seen	set<Avatar>	1` and `7e570000-0000-4000-8000-0000000000aa`; `handler greet param seen: removed 1 value; it holds nothing`; `autoresponse ...: Hello from the rig` at 23:57:27 |
| 965 | `ctl global last show` | The text of the last message | Pass: `last	string	second time`, the text `listen.py` had sent |
| 966 | `ctl handler greet param message set Good evening from the rig`; a message; `ctl handler greet param seen clear`; a message | Both handlers send the new text | Pass: `autoresponse ...: Good evening from the rig again` from `greet:again` at 23:57:41; `cleared of 1 value; its type is still set<Avatar>`; `autoresponse ...: Good evening from the rig` from `greet` at 23:57:51 |
| 967 | `ctl handler greet param seen delete`, `ctl global last delete`; `handler greet disable` and `delete` again; `handler greet:again disable` and `delete` again; `handler note disable` and `global last delete` again | Each refused naming a handler, and done once the handlers named are disabled | Pass: status 1, `` the enabled handler `greet` reads the parameter `seen` of `greet`, which is deleted only while no enabled handler reads or writes it: `handler greet disable` first `` and `` the enabled handler `note` writes the global `last`, ... ``; after `greet` was disabled the same naming `greet:again`, which reads it as `$parent.params.seen`; after that one too, `handler greet param seen: deleted`, and after `note`, `global last: deleted` and `there are no globals` |
| 968 | `ctl handler greet pause on sent:im '$ev.to'`, with `greet` disabled | Answered with `handler parent pause start $ev.to` | Pass once `greet` has a pause key. Without one, as the script above left it, status 1: `` the action of `greet:pause`: `handler parent pause start $ev.to`: the pause key of `greet` has no values, and `handler greet pause start` was given 1 ``, and no `greet:pause`. On a second run of the same script, at 00:02:52 on 2026-12-09, after `pause key '$ev.sender'` and `pause period 1h`: `handler greet:pause: made, enabled, for sent:im: handler parent pause start $ev.to`, and `show` gave that action; with `greet` enabled, `ctl im` to `Rig Owner` had `greet:pause` act, and his next message was answered by no one, `note` alone acting |
| 969 | `ctl handler this show`; `ctl handler greet action handler parent pause reset` | Each refused with its words | Pass: status 1 each: `` `this` names no handler here: `this` and `parent` name a handler inside an action only, ... ``; `` `parent` is the handler that `greet` depends on, and `greet` depends on no handler: `parent` stands in the action of a handler named `A:B`, for `A` ``, and the action of `greet` unchanged |

Not covered on this rig: an object, a group and an experience kept by an
action, which the tests of `scripted/tests/writes.rs` show by their
UUIDs; and two events arriving before the first action, which the rig's
helpers cannot send close enough together and which the test
`two_events_before_the_first_is_acted_on` shows. No variable is saved;
the simulator was stopped at the end of each run.

## Counters and counts

Run on 2026-12-09 after numbers could be counted and lists counted
(`add-counters-and-counts`): `add` and `remove` on an `int`, a `float` and
an `amount`, for the operator and in an action, and `count()` after a
variable that is a list or a set and after a list of values of an event.
The debug build was used on a simulator started fresh on a pipe, with
`Rig Owner` as the second avatar through `listen.py`. `ctl` is `rslbot
ctl` on the run's own socket. The config is `login_url`, `user`,
`password`, `region = "Target"`, `position = [128.0, 128.0, 25.0]` and
`socket = true`, and a startup script that makes the global `guests`, a
`set<Avatar>`; `greet` (`im:avatar`, the parameter `n`, an `int` set to
`0`, `$params.n < 2`, and the commands `im $ev.sender Hello from the rig`
and `handler this param n add 1`); `full` (`im:avatar`,
`$globals.guests.count() >= 1`, `im $ev.sender full`); and `door`
(`im:avatar`, `$ev.sender not in $globals.guests`, `global guests add
$ev.sender`). The messages are `Rig Owner`'s, sent by `listen.py 16
im=2,6,10`, `listen.py 8 im=2` or `listen.py 12 im=2,7`, and the answers
are the helper's `autoresponse` lines.

| # | Inject | Expected | Result (2026-12-09, OpenSim feccd9cc53) |
|---|---|---|---|
| 970 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo test -p russel-core -p russel-handlers`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`; `openspec validate add-counters-and-counts --strict` | All pass; the default build runs the tests of before and the new ones | Pass: 3388 tests and 1 ignored in the default build (3347 before the change, and 41 new: 17 in `scripted/tests/counts.rs`, 12 in `scripted/tests/writes.rs`, 5 in `scripted/vars.rs`, 4 in `bot_tests/counts.rs` and 3 in `events.rs`); 108 in `russel-bot` without the modules; no warning of `clippy`; the change is valid |
| 971 | The bot started with the startup script above | Every line carried out before the login | Pass: lines 1 to 18 answered at 00:39:36, among them `handler greet param n = 0`, `handler full: test 1: $globals.guests.count() >= 1` and `handler door: action: global guests add $ev.sender`, before `logging in as Sit Bot`; `connected` in the same second |
| 972 | Three messages, 4 s apart | The first two greeted and the third not; `full` from the second on | Pass: `Hello from the rig` at 00:39:46 with `greet` and `door` acting; `Hello from the rig` and `full` at 00:39:50 with `greet` and `full`; `full` alone at 00:39:54 |
| 973 | `ctl handler greet param n show`; `ctl global guests show` | `2`; `Rig Owner`'s UUID once | Pass: `n	int	2`; `guests	set<Avatar>	1` and `7e570000-0000-4000-8000-0000000000aa` |
| 974 | `ctl handler greet param n remove 1`; a message; `ctl handler greet param n show` | `= 1`; the message greeted; `2` | Pass: `handler greet param n = 1`; `Hello from the rig` and `full` at 00:40:10; `n	int	2` |
| 975 | `ctl global guests clear`; two messages, 5 s apart; `ctl global guests show` | No `full` for the first, which `door` counts again, and `full` for the second; the UUID once | Pass: `global guests: cleared of 1 value; its type is still set<Avatar>`; at 00:40:24 `door` alone acted and nothing was answered; at 00:40:29 `full`; `guests	set<Avatar>	1` and the UUID |
| 976 | `ctl handler greet param n add 1 2`, `ctl handler greet param n add x` and `ctl handler greet param n clear`; `ctl handler greet param n show` | Each refused with its words, and `n` unchanged | Pass: status 1 each: `` the parameter `n` of `greet` is an `int`, which is counted on by one value, not 2 ``; `` `x` is not an `int`: a whole number ``; `` the parameter `n` of `greet` is an `int`, and `clear` is for a list and a set: `handler greet param n set VALUE...` gives it a value, and `handler greet param n delete` removes it ``; then `n	int	2` |
| 977 | `ctl handler greet disable`; `ctl handler greet filter add '$ev.text.count()' '>' 3`; `ctl handler greet enable` | The test is taken, and `enable` refused naming `string` | Pass: `handler greet: test 2: $ev.text.count() > 3`; status 1, `` test 2 of `greet`: `$ev.text.count()`: `count()` gives how many values a list holds, and is for a list and a set: `text` is a `string` ``, and `greet` stayed disabled |

Not covered on this rig: a payment counted into an `amount`, which the
rig's accounts have no money for, and which the tests of
`scripted/tests/writes.rs` and `bot_tests/counts.rs` show with L$100 and
L$250; and two events arriving before the first is counted, which the
rig's helpers cannot send close enough together and which the test
`two_messages_before_the_first_is_counted` shows, with the pause that
keeps the count exact. No variable is saved; the simulator was stopped
at the end of the run.

## Value expressions and casts

Run on 2026-12-09 after values could be written in braces and cast
(`add-value-expressions`): `${...}` as one argument of a line, with blanks
and quotes inside, on the control socket, the web console, the XMPP
control contact and the startup script; and `into<T>()` after a value of
an event, of the avatar's state and of a part of a moment. The debug build
was used on a simulator started fresh on a pipe, with `Rig Owner` as the
second avatar through `listen.py 8 im=2 text=TEXT`, one run for each
message, and Prosody 13.0.7 with the rig's accounts. `ctl` is `rslbot ctl`
on the run's own socket. The config is `login_url`, `user`, `password`,
`region = "Target"`, `position = [128.0, 128.0, 25.0]`, `socket = true`, a
`[web]` table on `127.0.0.1:8091` without a password, the `[xmpp]` table of
[XMPP server (Prosody)](#xmpp-server-prosody), and a startup script that
makes, each for `im:avatar`: `age` with the test `${ev.text.into<int>()} >=
18` and the action `im $ev.sender You said
$ev.text.into<int>().into<string>()`; `clock` with the test `$ev.text ==
time` and the action `im $ev.sender It is ${ev.time.zone( "UTC"
).hour.into<string>()} UTC`; and `high` with the test `$ev.text == height`
and the action `im $ev.sender $me.state.position.z.into<int>().into<string>()`.
The answers are the helper's `autoresponse` lines; the web console is
`test-rig/web.py --at 127.0.0.1:8091 line:...`, the control contact
`test-rig/xmpp.py owner 'msg:$control@bot.rig.test:...'`.

| # | Inject | Expected | Result (2026-12-09, OpenSim feccd9cc53, Prosody 13.0.7) |
|---|---|---|---|
| 978 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`; `openspec validate add-value-expressions --strict` | All pass; the default build runs the tests of before and the new ones | Pass: 3451 tests and 1 ignored in the default build (3388 before the change, and 63 new, among them `scripted/tests/braces.rs`, `scripted/tests/casts.rs`, `bot_tests/casts.rs`, the casts of `events.rs`, the braces of `control.rs` and `startup.rs`, and one each beside the gateway's and the console's own tests of a control line); 108 in `russel-bot` without the modules; no warning of `clippy` but one of `russel-bot` without the modules, `unwrap_or_else` on `None` in `russel-core/src/bot.rs`, which this change does not touch; the change is valid |
| 979 | The bot started with the startup script above | Every line carried out before the login, the braced ones as one argument each | Pass: lines 1 to 12 answered at 09:45:13, among them `handler age: test 1: $ev.text.into<int>() >= 18` and `handler clock: action: im $ev.sender It is $ev.time.zone(UTC).hour.into<string>() UTC`, before `logging in as Sit Bot`; the component connected in the same second |
| 980 | The messages `21`, `7` and `hello` | `21` answered, `7` and `hello` not, and no log line for `hello` | Pass: `You said 21` at 09:45:23 with `handler age: acting on im:avatar`; for `7` (09:45:36) and `hello` (09:45:50) only the `im [im]` line of the message, no handler acting and no error |
| 981 | The message `time` | The hour of the clock in UTC | Pass: `It is 9 UTC` at 09:46:03 UTC |
| 982 | The message `height`; `ctl status` | The height towards zero, against the status | Pass: `27` at 09:46:16; `position: 128, 128, 27.35` |
| 983 | `ctl handler age show`; `handler clock show` as a line of the web console and to the control contact | The tests and actions written without braces | Pass: `1. $ev.text.into<int>() >= 18` and `im $ev.sender You said $ev.text.into<int>().into<string>()`; from both, `im $ev.sender It is $ev.time.zone(UTC).hour.into<string>() UTC` (to the contact with `<` and `>` escaped in the XML) |
| 984 | The console line `handler morning filter add ${ev.time.zone( "UTC" ).hour} == 8` after `handler morning event timer`; to the control contact the same for `noon` with `12`, and `say the price is ${5 or so` | The braces one argument in both; the unclosed ones text, as before | Pass: `ok: handler morning: test 1: $ev.time.zone(UTC).hour == 8`; `handler noon: test 1: $ev.time.zone(UTC).hour == 12`; `ok`, then `Sit Bot: the price is ${5 or so` from `$local@` and in the log |
| 985 | `ctl handler x filter add '$ev.text.into<bool>()' == true`, an action and `enable`; the test removed, `filter add '$ev.text.into<string>()' == a` and `enable`; `filter add '${ev.text.lower()}.lower()' == a` | The two casts taken and `enable` refused for each; the last refused when run | Pass: status 1 at `enable`, ``test 1 of `x`: `$ev.text.into<bool>()`: there is no cast of a `string` into a `bool`; the casts are ...`` and ``... there is no cast of a `string` into a `string`: it is a `string` already; the casts are ...``, each with the table; status 1, ``the braces hold the whole value, and nothing follows the `}` ...`` |

Not covered on this rig: a payment cast into an `int`, which the rig's
accounts have no money for, and which `a_sum_paid_is_counted_as_a_number`
of `bot_tests/casts.rs` and `a_sum_counted_as_a_number` of
`scripted/tests/writes.rs` show with a total of 100 and a payment of
L$250, which make 350; and a `float` beyond
an `int`, which no value of the rig gives and which
`numbers_cast_into_each_other` of `events.rs` shows to be absent. Nothing
is saved; the simulator and Prosody were stopped at the end of the run.

## List values and find()

Run on 2026-12-09 after the lists the bot keeps could be counted and
searched (`add-list-values-and-find`): `count()` after `$friends`,
`$groups` and `$nearby.avatars`, and `find()` and `find_quick()` of an
element by a field, with the names of the list looked up for `find()`.
The debug build was used on a simulator started fresh on a pipe, with
`Rig Owner` as the second avatar through `listen.py 8 im=4 text=TEXT`
(one run for each message) and `Rig Alt` as a third through `listen.py 30
as=alt`, and a group made for the run by `Rig Owner`, `Find Club`, open,
which the bot's account joined with `group.py as=bot join` before the bot
started. `ctl` is `rslbot ctl` on the run's own socket. The config is
`login_url`, `user`, `password`, `region = "Target"`, `position = [128.0,
128.0, 25.0]` and `socket = true`, and a startup script that makes, each
for `im:avatar`: `fetch` with the test `${nearby.avatars.find(name,
$ev.text)} is not null` and the action `im $ev.sender found
${nearby.avatars.find(name, $ev.text).uuid.into<string>()}`; `quick` the
same with `find_quick`; `crowd` with the test `$ev.text == count` and the
action `im $ev.sender $nearby.avatars.count().into<string>() here and
$friends.count().into<string>() friends`; and `club` with the test
`$ev.text == club` and the action `im $ev.sender ${groups.find(name, "Find
Club").uuid.into<string>()}`. The answers are the helper's `autoresponse`
lines; `fetch` and `quick` were enabled and disabled with `ctl handler`
so that each message went to the one the row names.

The bot logs no names request, so the simulator counted them: `debug http
in 3` on its console logs every HTTP request, and a request for names is
the one with `?ids=` (the simulator's log is in local time, two hours
ahead of the bot's). A first start of the bot was given up: `ctl friends`,
run to look, asked for `Rig Owner`'s names, so the bot was started again
at 13:57:31 and nothing asked for a name before item 988.

| # | Inject | Expected | Result (2026-12-09, OpenSim feccd9cc53) |
|---|---|---|---|
| 986 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`; `openspec validate add-list-values-and-find --strict` | All pass; the default build runs the tests of before and the new ones | Pass: 3516 tests and 1 ignored in the default build (3451 before the change, and 65 new: 32 in `scripted/tests/find.rs`, 12 in `scripted/tests/counts.rs`, 14 in `bot.rs`, 5 in `bot_tests/find.rs`, and one each beside the gateway's and the console's own tests of a control line); 108 in `russel-bot` without the modules; no warning of `clippy`; the change is valid |
| 987 | The bot started with the startup script above | Every line carried out before the login, the searches as one argument each | Pass: lines 1 to 16 answered at 13:57:31, among them `handler fetch: test 1: ${nearby.avatars.find(name, $ev.text)} is not null`, before `logging in as Sit Bot`; `connected` and `the grid lists 1 group of the avatar` in the same second |
| 988 | `fetch` disabled; `Rig Owner` sends `Rig Owner` | `quick` answers nothing: the bot does not have the names as the event arrives | Pass: `im [im] Rig Owner (Rig Owner): Rig Owner` at 13:57:46, no handler acting, nothing sent, no log line; one names request, `?ids=7e570000-0000-4000-8000-0000000000aa` in the same second, which is the message log's for the sender |
| 989 | `quick` disabled, `fetch` enabled; `Rig Owner` again | `fetch` answers with `Rig Owner`'s UUID | Pass: `handler fetch: acting on im:avatar` and `found 7e570000-0000-4000-8000-0000000000aa` at 13:58:02; no names request, the bot having the names since item 988 |
| 990 | `fetch` disabled, `quick` enabled; `Rig Owner` again | `quick` answers now | Pass: `handler quick: acting on im:avatar` and `found 7e570000-0000-4000-8000-0000000000aa` at 13:58:17 |
| 991 | `fetch` enabled beside `quick`; `Rig Alt` in the region, never seen by the bot; `Rig Owner` sends `Rig Alt` | The search asks for the names it lacks, once, and `fetch` finds her; `quick` does not | Pass: one names request, `?ids=7e570000-0000-4000-8000-0000000000a1` alone, at 13:58:42; `handler fetch: acting on im:avatar` and `found 7e570000-0000-4000-8000-0000000000a1` in the same second; `quick` did not act |
| 992 | `Nobody Here` | Nothing sent, no log line | Pass: `im [im] Rig Owner (Rig Owner): Nobody Here` at 13:59:00 and nothing else |
| 993 | `count`; while `Rig Owner` was in the region again, `ctl scan avatars` and `ctl friends`, and `count` | The two counts, against the scan and the friends | Pass: `1 here and 1 friends` at 13:59:10 and again; the scan lists `Rig Owner` alone, at 4.3 m, and `friends` lists `Rig Owner`, `online` |
| 994 | `club`; `ctl group list` | The UUID of `Find Club`, as the group list has it | Pass: `8b36ee30-b9b6-411c-b80f-49c6363dba65` at 13:59:21; `8b36ee30-b9b6-411c-b80f-49c6363dba65	active,notices	Find Club` |
| 995 | `ctl handler fetch show`; `ctl handler club show` | The searches in braces, as they were written | Pass: `1. ${nearby.avatars.find(name, $ev.text)} is not null` and `im $ev.sender found ${nearby.avatars.find(name, $ev.text).uuid.into<string>()}`; `im $ev.sender ${groups.find(name, "Find Club").uuid.into<string>()}` |

No `lookup of`, `gave up`, `turned away` or error line was written in the
whole run. Not covered on this rig: a name that does not come within the
time limit, which `names_that_do_not_come` of `scripted/tests/find.rs` and
`names_that_do_not_come_write_the_line_of_the_failed_lookup` of
`bot_tests/find.rs` show with the line after 5 seconds; two avatars of one
display name, which the rig's two accounts do not have and which
`two_avatars_of_one_display_name` shows, the lower UUID first; and a list
of friends long enough for more than one names request, for which the rig
has one friend. Nothing is saved; the simulator was stopped at the end of
the run.

## The avatar directory

Run on 2026-12-09 after the grid's avatars could be looked up
(`add-avatar-directory`): `${grid.avatars.by_name(...)}`,
`${grid.avatars.lookup(...)}` and `into<Avatar>()`'s lookup, read with
`quick()` and without a method, and a lookup that fails. The debug build
was used on a simulator started fresh on a pipe, with `Rig Owner` as the
second avatar through `listen.py 8 im=2 text=TEXT` (9 seconds for the
`who` messages), one run for each message, and `Rig Alt`, which was not
logged in during the run, as the account looked up by name. `ctl` is
`rslbot ctl` on the run's own socket. The config is `login_url`, `user`,
`password`, `region = "Target"`, `position = [128.0, 128.0, 25.0]` and
`socket = true`, and a startup script that makes, each for `im:avatar`:
`who` with the action `im $ev.sender
${grid.avatars.lookup($ev.text).uuid.into<string>()}`; `quick` with the
parameter `name` of the type `string` set to `Rig Alt`, the test
`$ev.text == quick` and the action `im $ev.sender
${grid.avatars.by_name($params.name).quick().uuid.into<string>()}`; and
`ask` the same with the text `ask` and without `quick()`. The answers are
the helper's `autoresponse` lines. `who` was disabled with `ctl handler`
while `quick` and `ask` were sent, so that it did not look up their
texts.

The simulator was to show the searches in its log: `set log level debug`
makes `HandleAvatarPickerRequest for NAME` a line of it. On this rig that
line never came, not for a handler's search and not for `ctl im "Nobody
Atall" hi`, which the grid answered (item 1001); the simulator's console
has no `debug lludp packet` either. Whether a message was searched for is
read off the bot's line instead: a search the grid answered fails with
`the grid knows nobody named`, a text that is no name with `the text is
no avatar's name`, which is made before any lookup.

| # | Inject | Expected | Result (2026-12-09, OpenSim feccd9cc53) |
|---|---|---|---|
| 996 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`; `openspec validate add-avatar-directory --strict` | All pass; the default build runs the tests of before and the new ones | Pass: 3584 tests and 1 ignored in the default build (3516 before the change, and 68 new: 36 in `scripted/tests/grid.rs`, 9 in `scripted/tests/casts.rs`, 13 in `bot.rs`, 3 in `events.rs`, 5 in `bot_tests/grid.rs`, and one each beside the gateway's and the console's own tests of a control line); 108 in `russel-bot` without the modules; no warning of `clippy`; the change is valid |
| 997 | The bot started with the startup script above | Every line carried out before the login, the lookups as one argument each | Pass: lines 1 to 15 answered at 15:15:12, among them `handler who: action: im $ev.sender ${grid.avatars.lookup($ev.text).uuid.into<string>()}`, before `logging in as Sit Bot`; `connected` in the same second |
| 998 | `who` disabled; `quick` | Nothing sent: the bot does not know `Rig Alt` | Pass: `handler quick: acting on im:avatar` and ``handler quick: gave up on im:avatar: `${grid.avatars.by_name($params.name).quick().uuid.into<string>()}` is absent`` at 15:15:28, nothing sent, no lookup line |
| 999 | `ask` | `Rig Alt`'s UUID, after a search | Pass: `7e570000-0000-4000-8000-0000000000a1` at 15:15:38, in the second of the message |
| 1000 | `quick` again | The UUID `ask` gave, without a search | Pass: `7e570000-0000-4000-8000-0000000000a1` at 15:15:48 |
| 1001 | The bot stopped and started again (15:16:33 and 15:16:40; a `pkill` meant for the bot also ended the shell of the next step); `ctl im "Nobody Atall" hi` | Refused by the grid's answer; the search in the simulator's log | Partly: `rslbot: the grid knows no avatar named "Nobody Atall"`, and no `HandleAvatarPickerRequest` line in the simulator's log at the level `DEBUG` (see above) |
| 1002 | To `who`: `Rig Owner`, `rig.owner`, `7e570000-0000-4000-8000-0000000000aa`; `ctl scan avatars` during the first | The UUID of `Rig Owner` for each, as the scan gives it | Pass: `7e570000-0000-4000-8000-0000000000aa` at 15:18:35, 15:18:46 and 15:18:57; the scan `7e570000-0000-4000-8000-0000000000aa	4.3	124,128,26	Rig Owner	Rig Owner` |
| 1003 | To `who`: `Nobody Here` | Nothing sent; the line of a failed lookup, after the grid's answer | Pass: at 15:19:08 ``handler who: lookup of `${grid.avatars.lookup($ev.text).uuid.into<string>()}` failed: the grid knows nobody named `nobody here` `` and the `gave up` line, in the second of the message |
| 1004 | To `who`: `three words here` | Nothing sent; the line of a failed lookup, without a search | Pass: at 15:19:19 ``... failed: the text is no avatar's name: a name is `First Last`, `first.last` or one word``, the line made before any lookup, and the `gave up` line |
| 1005 | `ctl handler who show`; `ctl handler quick show` | The lookups in braces, as they were written | Pass: `im $ev.sender ${grid.avatars.lookup($ev.text).uuid.into<string>()}`; `name (string) = Rig Alt` and `im $ev.sender ${grid.avatars.by_name($params.name).quick().uuid.into<string>()}` |

The line of a failed lookup names the whole value the action reads,
`.uuid.into<string>()` included, as for any value read in an action.
Not covered on this rig: a search the grid does not answer within the
time limit, which `a_search_not_answered_in_time_has_failed` of `bot.rs`
and `a_silent_grid_gives_the_firing_up_after_5_seconds` of
`bot_tests/grid.rs` show with the line after 5 seconds; a name with more
matches than the search returns, for which the rig has too few accounts
(OpenSim returns up to 500); and the search seen in the simulator's log,
as said above. Nothing is saved; the simulator was stopped at the end of
the run.

## The group directory

Run on 2026-12-09 after the grid's groups could be looked up
(`add-group-directory`): the directory's search for groups, as
`group.py find` sends it and as the bot sends it for
`${grid.groups.by_name(...)}`, `${grid.groups.lookup(...)}` and
`into<Group>()`'s lookup, read with `quick()` and without a method, a
lookup that fails, and a handler that accepts the invitations into a group
named. The debug build was used on a simulator started fresh on a pipe.
`Rig Owner` made the groups `Builders`, `Home Builders` and `Night Owls`
with `group.py create` (each listed in search, `Rig Owner` its one
member), and `group.py as=bot list` showed `Sit Bot` in none of them.
`Rig Owner` was the second avatar through `listen.py 6 im=2 text=TEXT`
(one run for each message); the answers are the helper's `autoresponse`
lines. `ctl` is `rslbot ctl` on the run's own socket. The config is
`login_url`, `user`, `password`, `region = "Target"`, `position = [128.0,
128.0, 25.0]` and `socket = true`, and a startup script that makes: `find`
for `im:avatar` with the action `im $ev.sender
${grid.groups.lookup($ev.text).uuid.into<string>()}`; `quick` for
`im:avatar` with the parameter `name` of the type `string` set to
`Builders`, the test `$ev.text == quick` and the action `im $ev.sender
${grid.groups.by_name($params.name).quick().uuid.into<string>()}`; and
`club` for `request:group` with the test `$ev.group ==
${grid.groups.by_name("Night Owls")}` and the action `accept $ev`. `find`
was disabled with `ctl handler` while `quick` was sent, so that it did not
look up the text `quick`.

The simulator does not log a search for groups, as it does not log one
for avatars (see "The avatar directory"). Whether a message was searched
for is read off the bot's line: a search the grid answered fails with
`the grid knows no group named`, and a text that is no group's name with
`the text is no group's name`, which is made before any lookup.

| # | Inject | Expected | Result (2026-12-09, OpenSim feccd9cc53) |
|---|---|---|---|
| 1006 | `group.py dump find build`, `find builders`, `find "home builders"`, `find nosuchclub`, as `Rig Owner` | Each request sent with the flags of groups and the three ratings; the answers name the groups whose names hold the text, and the answer for a text no name holds is one message without a group | Pass at 16:13 (UTC): `build` and `builders` found `Builders` and `Home Builders`, one member each, in one `DirGroupsReply`; `home builders` found `Home Builders` alone; `nosuchclub` was answered with one `DirGroupsReply` of no entry (`found ...: nothing`), as `design.md` says. The flags read `0x07000010`; one request and the answers of two groups and of none are in `test-rig/captures/groups.txt`, which the tests of `messages.rs` read |
| 1007 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`; `openspec validate add-group-directory --strict` | All pass; the default build runs the tests of before and the new ones | Pass: 3660 tests and 1 ignored in the default build (3584 before the change, and 76 new: 3 in `messages.rs`, 2 in `session.rs`, 5 in `events.rs`, 18 in `bot.rs`, 30 in `scripted/tests/grid.rs`, 10 in `scripted/tests/casts.rs`, 6 in `bot_tests/grid.rs`, and one each beside the gateway's and the console's own tests of a control line); 108 in `russel-bot` without the modules; no warning of `clippy`; the change is valid |
| 1008 | The bot started with the startup script above | Every line carried out before the login, the lookups as one argument each | Pass: lines 1 to 13 answered at 16:34:04, among them `handler club: test 1: $ev.group == ${grid.groups.by_name("Night Owls")}`, before `logging in as Sit Bot`; `connected` and `the grid lists 0 groups of the avatar` within the second |
| 1009 | `find` disabled; `quick` | Nothing sent: the bot does not know `Builders` | Pass: `handler quick: acting on im:avatar` and ``handler quick: gave up on im:avatar: `${grid.groups.by_name($params.name).quick().uuid.into<string>()}` is absent`` at 16:34:16, nothing sent, no lookup line |
| 1010 | `find` enabled; to `find`: `builders`, `BUILDERS`, `Home Builders`, `c1d4f88c-3951-4d09-b2e9-7fdfaec7d996` | The UUIDs `group.py create` printed: of `Builders`, `Builders`, `Home Builders` and `Builders` | Pass: `c1d4f88c-3951-4d09-b2e9-7fdfaec7d996` at 16:34:31 and 16:34:39, `f95032cc-0d93-49f2-b2c2-5b8fb9a64300` at 16:34:48, `c1d4f88c-3951-4d09-b2e9-7fdfaec7d996` at 16:34:56, each in the second of the message |
| 1011 | To `find`: `Build` | Nothing sent; the line of a failed lookup a second after the answer, which names no group of the name | Pass: the message at 16:35:04, ``handler find: lookup of `${grid.groups.lookup($ev.text).uuid.into<string>()}` failed: the grid knows no group named `build` `` and the `gave up` line at 16:35:05 |
| 1012 | To `find`: `No Such Club` | Nothing sent; the line of a failed lookup on the grid's empty answer | Pass: at 16:35:13, the second of the message, ``... failed: the grid knows no group named `no such club` `` and the `gave up` line |
| 1013 | To `find`: a text of 40 letters | Nothing sent; the line of a failed lookup, without a search | Pass: at 16:35:21 ``... failed: the text is no group's name: a name has 1 to 35 bytes``, the line made before any lookup, and the `gave up` line |
| 1014 | `find` disabled; `quick` again | The UUID `find` gave for `Builders`, without a search | Pass: `c1d4f88c-3951-4d09-b2e9-7fdfaec7d996` at 16:35:36 |
| 1015 | `group.py invite "Night Owls"`, then `group.py invite Builders` | The bot joins `Night Owls`; the invitation into `Builders` waits | Pass: at 16:35:43 `handler club: acting on request:group`, `groups: the avatar is in "Night Owls" <1dd46411-2719-4b92-a4b5-b72e8de0e8dc> now` and `handler club: invitation from Rig Owner <...> into "Night Owls" <...>: accepted`; at 16:35:52 `invitation from Rig Owner <...> into "Builders" <c1d4f88c-...>: waits`, and `ctl perms status` lists it as `waiting: group from Rig Owner` |
| 1016 | `ctl handler club show`; `ctl handler quick show` | The lookups in braces, as they were written | Pass: `1. $ev.group == ${grid.groups.by_name("Night Owls")}` and `accept $ev`; `name (string) = Builders` and `im $ev.sender ${grid.groups.by_name($params.name).quick().uuid.into<string>()}` |

The invitation into `Night Owls` was decided without a search: the bot
asks for the profile of the group of an invitation before the handlers
have it, and the profile names `Night Owls` for the lookup of `club`, as
`the_profile_of_the_group_invited_into_names_it_without_a_search` of
`bot_tests/grid.rs` shows. The invitation into `Builders` was decided
from the name the search of row 1010 gave.

Not covered on this rig: Second Life's search, which `design.md`,
"Open Questions", leaves to a run with an account there; an answer of
several messages, which OpenSim does not send: it puts every group found
into one `DirGroupsReply` (`LLClientView.SendDirGroupsReply`); a search the grid does not answer,
which `a_silent_grid_gives_the_lookup_up_after_5_seconds` of
`bot_tests/grid.rs` shows with the line after 5 seconds; and two groups
of one name, which OpenSim's Groups service refuses to make (`A group
with that name already exists`, `GroupsService.CreateGroup`; not tried
on this run) and which the tests of `bot.rs` show with the line that says
how many have the name. Nothing is saved; the simulator was stopped at
the end of the run.

## The objects nearby

Run on 2026-12-09 after the objects around the avatar could be read
(`add-nearby-objects`): `$nearby.objects` looked up by a handler, read with
`find_quick()` and without a method, within a distance with `scan()`,
counted and compared with `rslbot ctl scan`, and an object touched by what
a search found; and `placement` and `distance` of an object that sends an
instant message. The debug build was used on a simulator started fresh on
a pipe. `rezprim.py name="Radio box" touch` rezzed two boxes in `Target`,
`east=7` and `east=20` (3.5 and 16.1 metres from the bot, as `scan` later
printed), and one in `Home`, `east=7`. `Rig Owner` was the second avatar
through `listen.py 8 im=2 text=TEXT` (40 seconds for `where` and `far`; one
run for each message); the answers are the helper's `autoresponse` lines.
`ctl` is `rslbot ctl` on the run's own socket. The config is `login_url`,
`user`, `password`, `region = "Target"`, `position = [128.0, 128.0,
25.0]` and `socket = true`, without `scan_distance`, and a startup script
that makes, each for `im:avatar` with the test `$ev.text == NAME`: `count`
with the action `im $ev.sender ${nearby.objects.count().into<string>()}`;
`quick` with `im $ev.sender ${nearby.objects.find_quick(name, "Radio
box").distance.into<string>()}`; `where` with the same action with
`find`; `far` with `im $ev.sender
${nearby.objects.scan(96).count().into<string>()}`; and `touch` with
`touch ${nearby.objects.find(name, "Radio box")}`. The bot wore one
attachment, on `Chest`, all through the run. Times are UTC.

| # | Inject | Expected | Result (2026-12-09, OpenSim feccd9cc53) |
|---|---|---|---|
| 1017 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`; `openspec validate add-nearby-objects --strict` | All pass; the default build runs the tests of before and the new ones | Pass: 3731 tests and 1 ignored in the default build (3660 before the change, and 71 new: 26 in `bot.rs`, 8 in `events.rs`, 2 in `lookups.rs`, 1 in `scan.rs`, 27 in `scripted/tests/objects.rs`, 5 in `bot_tests/objects.rs`, and one each beside the gateway's and the console's own tests of a control line); 108 in `russel-bot` without the modules; no warning of `clippy`; the change is valid |
| 1018 | The bot started with the startup script above | Every line carried out before the login | Pass: lines 1 to 20 answered at 17:46:42, before `logging in as Sit Bot`; `connected, in region "Target"` in the same second, and no line of an object scan. `count`'s action was echoed as `im $ev.sender $nearby.objects.count().into<string>()`, without braces, as a value without a search or an argument is shown |
| 1019 | `quick` | Nothing sent, and no scan started | Pass: at 17:47:02 `handler quick: acting on im:avatar` and ``handler quick: gave up on im:avatar: `${nearby.objects.find_quick(name, "Radio box").distance.into<string>()}` is absent``; no `scanning for objects` line |
| 1020 | `where` | The scan started; between 3 and 30 seconds later the distance of the nearer box | Pass: the message and `scanning for objects within 32 m` at 17:47:15, the answer `3.4975429` at 17:47:18, 3 seconds later; `scan` prints `3.5` for that box, `642a4972-...` |
| 1021 | `quick` again | The same distance at once, without a scan | Pass: `3.4975429` at 17:48:01, the second of the message, no scan line |
| 1022 | `count`; `ctl scan`; `ctl scan 96` | The lines of `scan` and the one attachment; `scan 96` one line more, the box in `Home` in neither | Pass: `16` at 17:48:11; `scan` listed 15 objects within 32 m, the two `Radio box` among them, and `scan 96` 16 within 96 m, `Far lamp` at 86.0 the one more (`scan distance raised to 96 m`, by the command); the box in `Home` was in neither |
| 1023 | `far`; `count` | The lines of `scan 96` and the attachment; `count` the same after it | Pass: `17` at 17:48:30, in the second of the message, and `17` for `count` at 17:49:13. The scan reached 96 m already, from row 1022, so no line of a scan was made: the bot was restarted and `far` sent first. Then: `scanning for objects within 32 m` and `scan distance raised to 96 m` at 17:49:58, the second of the message, the answer `17` at 17:50:02, and `17` for `count` at 17:50:41 without a scan |
| 1024 | `touch` | The nearer box touched | Pass: at 17:49:23 `control: touched 642a4972-d867-4839-99ef-26deab56bc19` and the box's `Touched.`, which the helper printed as `chat 1 Radio box: Touched.` |
| 1025 | `ctl handler far show` | The scan in braces, as it was written | Pass: `im $ev.sender ${nearby.objects.scan(96).count().into<string>()}` |
| 1026 | A second run: the handler `near` for `im:object` with the tests `$ev.sender.placement == in_world` and `$ev.sender.distance < 5.5` and the action `say near $ev.sender.distance.into<string>()`; `ctl say /78 im hello` and `ctl say /79 im hello`, which have `asker.py`'s two boxes, 5.1 and 6.1 metres away, send the bot an instant message | The first box passes both tests and the bot says how far it is; the second, beyond 5.5 metres, passes none | Pass: at 17:52:01 `im [object] Asker box <0100a463-...>: hello`, `handler near: acting on im:object` and `said on channel 0: near 5.0714025` in the second of the message; at 17:52:07 `Asker box 2 <301d2eab-...>` sent `hello` and no handler acted |

Not covered on this rig: a HUD and something worn by the bot or by
another avatar, which `rezprim.py` and `listen.py wear` do not make an
object that speaks, and which the tests of `bot.rs` and
`scripted/tests/objects.rs` show with `hud`, `worn` and `worn_by`; a
region that does not settle within 30 seconds, which
`a_simulator_that_does_not_finish` of `bot.rs` shows for the list (and
`a_region_that_does_not_settle` for one object, after 5 seconds); and the vision limit of RLV, which `the_vision_limit_cuts_the_list`
of `bot_tests/objects.rs` shows with `@camdrawmax:10=n`. The three `Radio
box` were deleted on the console at the end of the first run (`delete
object id`), and the simulator was stopped after each run.

## The objects nearby, looked up

Run on 2026-12-09 after one object nearby could be looked up
(`add-object-lookups`): `by_name()` read with `quick()` and waited for,
the further of two boxes by its UUID through `into<Object>()`, a box
touched by its name, a child prim touched by its UUID, and a name that
is not there, with `must()` and without. The debug build was used on a
simulator started fresh on a pipe. Port 9000 was taken by another
program on the host, so the simulator listened on 9100 for this run
(`http_listener_port` and `PublicPort` in the rig's own `OpenSim.ini`,
put back after it) and the helpers were run from copies whose `LOGIN`
named 9100; the regions' UDP ports were left as they are.
`rezprim.py name="Radio box" touch` rezzed two boxes in `Target`,
`east=7` and `east=20` (3.5 and 16.1 metres from the bot, as `scan`
printed), and `rezprim.py name=Door child=Handle childtouch east=10` a
door of two prims, 6.3 metres away, whose child `Handle` says
`Touched.`. `Rig Owner` was the second avatar through `listen.py 8 im=2
text=TEXT`, one run for each message; the answers are the helper's
`autoresponse` lines. `ctl` is `rslbot ctl` on the run's own socket. The
config is `login_url`, `user`, `password`, `region = "Target"`,
`position = [128.0, 128.0, 25.0]` and `socket = true`, without
`scan_distance`, and a startup script that makes, each for `im:avatar`:
`quick` with the tests `$ev.text == quick` and
`${nearby.objects.by_name("radio box").quick()} is not null` and the
action `im $ev.sender known`; `far` with the test `$ev.text == far` and
the action `im $ev.sender ${nearby.objects.by_name("radio
box").distance.into<string>()}`; `touch` with the test `$ev.text ==
touch` and the action `touch ${nearby.objects.by_name("Radio box")}`;
`who` with the parameter `box` of the type `uuid`, set to the UUID of the
further box, the test `$ev.text == who` and the action `im $ev.sender
$params.box.into<Object>().distance.into<string>()`; `none` with the test
`$ev.text == none` and the action `im $ev.sender ${nearby.objects.by_name("No
such thing").must().name}`; and `part` with the test
`$ev.text.into<uuid>() is not null` and the action `touch
$ev.text.into<Object>()`. Times are UTC.

| # | Inject | Expected | Result (2026-12-09, OpenSim feccd9cc53) |
|---|---|---|---|
| 1027 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`; `openspec validate add-object-lookups --strict` | All pass; the default build runs the tests of before and the new ones | Pass: 3782 tests in the default build (3731 before the change, and 51 new: 20 in `bot.rs`, 3 in `events.rs`, 2 in `lookups.rs`, 19 in `scripted/tests/objects.rs`, 5 in `bot_tests/objects.rs`, and one each beside the gateway's and the console's own tests of a control line); 108 in `russel-bot` without the modules; no warning of `clippy`; the change is valid |
| 1028 | The bot started with the startup script above | Every line carried out before the login | Pass: the 27 lines answered at 18:46:03, before `logging in as Sit Bot`; `connected, in region "Target"` in the same second, and no line of an object scan |
| 1029 | `quick` | Nothing sent, and no scan started | Pass: at 18:46:12 the message and no other line, no `handler quick: acting` and no `scanning for objects` |
| 1030 | `far` | The scan started, and the distance `scan` prints for one of the two boxes | Pass: `handler far: acting on im:avatar` and `scanning for objects within 32 m` at 18:46:25, the answer `3.4975429` at 18:46:26, a second later and before the surroundings had settled; `ctl scan` printed `3.5` for that box, `01106a57-...`, and `16.1` for the other, `4f8b194f-...` |
| 1031 | `quick` again | `known` at once | Pass: `known` at 18:46:51, the second of the message, with no line of a scan |
| 1032 | `touch` | A box touched | Pass: at 18:47:01 `control: touched 01106a57-2026-4d41-ba55-7529d96da545`, the nearer box, and its `Touched.`, which the helper printed as `chat 1 Radio box: Touched.` |
| 1033 | `who` | The distance `scan` prints for the further box | Pass: `16.100708` at 18:47:14, the second of the message |
| 1034 | `none` | Nothing sent, and the firing given up | Pass: at 18:47:29 ``handler none: gave up on im:avatar: `${nearby.objects.by_name("No such thing").must().name}` is absent``, in the second of the message, the list being known. As `event-handlers` says of `must()` on every lazy value, that line has neither the name looked for nor the metres; the line of row 1035 has both |
| 1035 | `ctl handler miss` for `im:avatar` with the test `$ev.text == miss` and the action `im $ev.sender ${nearby.objects.by_name("No such thing").name}`, enabled; `miss` | Nothing sent, and the line of a failed lookup with the name and the metres | Pass: at 18:48:03 ``handler miss: lookup of `${nearby.objects.by_name("No such thing").name}` failed: no object within 32 m is named `no such thing` ``, then the firing given up as its value is absent |
| 1036 | The UUID of `Handle`, the door's child prim | The handle touched, by its UUID | Pass: at 18:47:43 `handler part: acting on im:avatar`, `control: touched 1e35602c-1873-4f63-91c1-5d4819a4facb` and `Handle`'s `Touched.` |
| 1037 | `ctl handler touch show`; `ctl handler who show` | The lookup in braces; the cast without | Pass: `touch ${nearby.objects.by_name("Radio box")}` and `im $ev.sender $params.box.into<Object>().distance.into<string>()` |

Not covered on this rig: what another avatar wears looked up by its
UUID, not tried in this run, which `the_object_of_a_uuid_as_the_bot_has_it`
of `bot.rs` shows with `worn_by`; two objects of one name named in the
wrong order, which the simulator does not do on demand and
`before_the_list_is_complete_the_nearest_named` of `bot.rs` shows; a
region that does not finish within 30 seconds, which
`a_simulator_that_does_not_finish_fails_a_lookup_by_a_name` of `bot.rs`
shows; and the vision limit of RLV, which
`the_vision_limit_hides_an_object_from_a_lookup` of
`bot_tests/objects.rs` shows with `@camdrawmax:10=n`. The three objects
were deleted on the console at the end of the run (`delete object id`),
and the simulator was stopped.

## Templates

Run on 2026-12-09 after a text could carry values
(`add-string-interpolation`): a template written in an action, a plain
quoted text beside it, and a template kept in a parameter and changed
through the socket while the handler ran, once to a text that does not
read and once back to one that does. The debug build was used on a
simulator started fresh on a pipe. As in the run before, port 9000 was
taken by another program on the host, so the simulator listened on 9100
(`http_listener_port` and `PublicPort` in the rig's own `OpenSim.ini`,
put back after it) and `listen.py` was run from a copy whose `LOGIN`
named 9100; the regions' UDP ports were left as they are. `Rig Owner`
was the second avatar through `listen.py 8 im=2 text=TEXT`, one run for
each message; the answers are the helper's `autoresponse` lines. `ctl` is
`rslbot ctl` on the run's own socket, each argument as the shell gives
it. The config is `login_url`, `user`, `password`, `region = "Target"`,
`position = [128.0, 128.0, 25.0]` and `socket = true`, and a startup
script that makes, each for `im:avatar`: `hello` with the test
`$ev.text == hello` and the action `im $ev.sender $"Hello,
${ev.sender.name}!  You are ${ev.sender.uuid}."`, with two blanks after
the `!`; `plain` with the test `$ev.text == plain` and the action `im
$ev.sender "Hello, ${ev.sender.name}!"`; and `kept` with the parameter
`message_template` of the type `string` set to `"Kept: ${ev.sender.name}
wrote ${ev.text}"`, the test `$ev.text contains kept` and the action `im
$ev.sender $$params.message_template`. Times are UTC.

| # | Inject | Expected | Result (2026-12-09, OpenSim feccd9cc53) |
|---|---|---|---|
| 1038 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features`; `openspec validate add-string-interpolation --strict` | All pass; the default build runs the tests of before and the new ones | Pass: 3827 tests in the default build (3782 before the change, and 45 new: 4 in `control.rs`, 31 in `scripted/tests/templates.rs`, 6 in `bot_tests/templates.rs`, and two each beside the gateway's and the console's own tests of a control line); 108 in `russel-bot` without the modules; no warning of `clippy`; the change is valid |
| 1039 | The bot started with the startup script above | Every line carried out before the login, the templates as written | Pass: the 14 lines answered at 19:41:43, before `logging in as Sit Bot`; `connected, in region "Target"` at 19:41:44. The log line of `hello`'s action has one blank after the `!`, as every log line squeezes its blanks (`one_line` of `russel-protocol`'s `log.rs`, older than this change); the handler keeps both, as rows 1040 and 1045 show |
| 1040 | `hello` | The name, the two blanks and the UUID | Pass: `Hello, Rig Owner!  You are 7e570000-0000-4000-8000-0000000000aa.` at 19:41:57, the second of the message, with both blanks |
| 1041 | `plain` | The text and its braces as written | Pass: `Hello, ${ev.sender.name}!` at 19:42:07 |
| 1042 | `kept one` | The name and `kept one`, through the kept template | Pass: `Kept: Rig Owner wrote kept one` at 19:42:18 |
| 1043 | `ctl handler kept param message_template set 'Now: ${ev.sendr.name}'`; `kept two`; `kept three` | The text set, since a `string` takes it; neither message answered; a line for each naming `kept`, the variable and `sendr` | Pass: `handler kept param message_template = Now: ${ev.sendr.name}` at 19:42:40; no answer to either; at 19:42:43 ``handler kept: `$$params.message_template` holds `Now: ${ev.sendr.name}`, which does not read as a template: `$ev.sendr.name`: an `im:avatar` event has no field `sendr` ``, then ``gave up on im:avatar: `$$params.message_template` is absent``, and the same two lines for `kept three` at 19:42:54 |
| 1044 | `ctl handler kept param message_template set 'Now: ${ev.text}'`; `kept ${params.message_template}`; `kept $"${ev.sender.uuid}"` | The text of each message sent back as it came, its markup not read | Pass: set at 19:43:07; `Now: kept ${params.message_template}` at 19:43:10 and `Now: kept $"${ev.sender.uuid}"` at 19:43:21 |
| 1045 | `ctl handler hello show`; `ctl handler kept show`; `ctl handler kept param message_template show` | The written template as written; the kept one as `$$params.NAME`, its text with the parameters | Pass: `im $ev.sender $"Hello, ${ev.sender.name}!  You are ${ev.sender.uuid}."`, with both blanks; `im $ev.sender $$params.message_template` and `message_template (string) = Now: ${ev.text}`; `message_template`, `string` and `Now: ${ev.text}` between tabs |
| 1046 | `ctl handler kept disable`; `set 'Bad: ${ev.sendr}'`; `ctl handler kept enable`; `set 'Kept again: ${ev.text}'`; `enable` | The first `enable` refused with what the text says; the second taken | Pass, all at 19:43:38: ``the action of `kept`: `im $ev.sender $$params.message_template`: `$$params.message_template` holds `Bad: ${ev.sendr}`, which does not read as a template: `$ev.sendr`: an `im:avatar` event has no field `sendr` ``, then `handler kept: enabled` |
| 1047 | With `plain` disabled, its action set to `im $ev.sender` and each of `$"a ${ev.nope}"`, `$${params.message_template}`, `$"open`, `$"Plain: ${$\"x\"}"` and `$"Plain: ${$kept.message_template}"`; `say` and `$"to ${grid.avatars.by_name($\"${ev.text} Resident\").name}"`; then `enable` | An unknown field refused at `enable`, as for any value; each other refused when it is run, saying why | Pass, at 19:43:47 to 19:44:26: `$"a ${ev.nope}"` taken, then `enable` refused with ``$ev.nope`: an `im:avatar` event has no field `nope` ``; `$${params.message_template}` answered that a kept template in braces is written `${$params.message_template}`; `$"open` that a template is closed with a double quote; `${$"x"}` and `${$kept.message_template}` that they are no value, the second that a kept template is a parameter or a global; the lookup that a value of a template holds no template. `plain` was then put back with the argument `Hello, ${ev.sender.name}!` and answered as in row 1041 at 19:44:29 |

Not covered on this rig: `$$globals.NAME` and `$$parent.params.NAME`,
which `a_global_and_a_parameter_of_the_handler_depended_on` of
`scripted/tests/templates.rs` shows; a value that has not come yet,
which `a_template_waits_for_the_display_name` of
`bot_tests/templates.rs` shows; a null value and a kept variable with no
value, which `a_null_value_makes_a_template_null` and
`a_kept_template_without_a_value_is_null` show; a template in a test, a
key, a write, a lookup and a search, which
`a_template_in_a_test_a_key_and_a_write` and
`a_template_is_an_argument_of_a_lookup_and_of_a_search` show; and a
template given to the bot through XMPP or the web console, which the
gateway's and the console's own tests show. In row 1047 a first try put
`plain`'s text back as one argument in double quotes, which `ctl` takes
as written, so `plain` answered `"Hello, ${ev.sender.name}!"` with the
quotes at 19:44:01 until it was set again. The bot and the simulator
were stopped at the end of the run.

## Dings

Run on 2026-12-09 after `ding` could play a sound file on the bot's
machine and in the open pages (`add-ding-notifications`). The debug
build was used on a simulator started fresh on a pipe. Port 9000 was
still taken by another program on the host, so the simulator listened on
9100 as in "Templates" (its `OpenSim.ini` put back after the run) and
`listen.py` was run from a copy whose `LOGIN` named 9100. The config is
`login_url`, `user`, `password`, `region = "Target"`, `position =
[128.0, 128.0, 25.0]`, `socket = true`, `sounds_dir =
"/usr/share/sounds/oxygen/stereo"` and `[web]` with `listen =
"127.0.0.1:8091"`. The host plays sound through PipeWire, with its
PulseAudio server. The page was opened in the desktop app's browser
pane, where a hook on `HTMLMediaElement.prototype.play`, installed from
the developer tools for this run only, recorded what each ding asked the
browser to play and how it ended. `ctl` is `rslbot ctl` on the run's own
socket. Times are UTC.

| # | Inject | Expected | Result (2026-12-09, OpenSim feccd9cc53) |
|---|---|---|---|
| 1048 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo fmt --check`; `cargo clippy` and `cargo test` of `russel-bot` with `--no-default-features` and with `--no-default-features --features local-sound`; `openspec validate add-ding-notifications --strict` | All pass | Pass: 3868 tests in the default build (3827 before the change, and 41 new); 113 in `russel-bot` without its default features, 116 with `local-sound` alone; no warning of `clippy` in any of the three builds; the change is valid |
| 1049 | `ctl ding bell.ogg local` | The bell heard; `dinged bell.ogg: local`, and the same line in the log | Fail: answered at 21:04:23 and logged, but nothing reached the speakers; see row 1059 |
| 1050 | `ctl ding desktop-login-long.ogg local`, then `ctl ding camera-shutter.wav local` half a second later; `pactl list sink-inputs` while they play | Each answered at once, the shutter heard over the long sound; the bot's own stream listed | Fail: both answered at 21:04:25 and the stream `PipeWire ALSA [rslbot]`, `ALSA Playback`, listed uncorked, but the long Ogg sound played as silence; only the WAV could have been heard (row 1059) |
| 1051 | `kick user Sit Bot bye` on the simulator's console; `ctl ding bell.ogg local` three seconds later | The bell heard while the bot waits to log in again | Pass for the answer: `session lost` at 21:04:33, `dinged bell.ogg: local` at 21:04:36, `connected: no` in `status` at that time; the login at 21:04:43. The bell itself was silent (row 1059) |
| 1052 | `ctl ding ../stereo/bell.ogg local`; `ctl ding nope.ogg local web` | Each refused with its reason, exit 1, and a log line; nothing heard, nothing sent to the pages | Pass, at 21:04:28: ``control: ding refused: `../stereo/bell.ogg`: FILE is a file name in the sounds directory, not a path`` and ``control: ding refused: `nope.ogg` is not in the sounds directory`` |
| 1053 | The page opened, not clicked; `ctl ding message-new-instant.ogg web` | The page fetches `/sounds/message-new-instant.ogg` and plays it, or shows the note if the browser blocks it | Pass: played at 21:05:02 without a click. The browser pane lets a page play sound before any click (`navigator.userActivation.hasBeenActive` was `false`), so it never blocks a ding, and the note was tried as in row 1054 |
| 1054 | The hook made to refuse every `play()` with a `NotAllowedError`, as a browser that blocks sounds does; `ctl ding message-new-instant.ogg web` and `ctl ding bell.ogg web`; then the refusal taken off and the page clicked; `ctl ding message-new-instant.ogg web` | One note ``Dings: The browser blocks sounds until you click this page.`` for both dings; the note gone at the click; the next ding played | Pass: both refused at 21:05:18 and one note shown, at the top of the page; it went at the click; the ding of 21:05:28 played |
| 1055 | On the Settings tab, `Play dings in this browser` unticked; `ctl ding message-new-instant.ogg web`; the page loaded again | Nothing played; the choice kept | Pass: the ding of 21:05:36 asked the browser for nothing; `localStorage` has `dings-off` = `1`, and the box was unticked after the reload. It was ticked again afterwards |
| 1056 | A second tab opened after all the dings above | Nothing of them played there | Pass: no request for `/sounds/` in the new tab's network log |
| 1057 | `ctl handler imding event im:avatar`, `action ding message-new-instant.ogg local web`, `enable`; `listen.py 8 im=2 text=ding-me` | The sound heard on the machine and played in both tabs | Pass for the pages: `handler imding: acting on im:avatar` at 21:06:07, and both tabs played `/sounds/message-new-instant.ogg`. No `dinged` line was written for it: a handler's ding was then quiet, as its other commands are. Row 1058 tells of the build that writes it |
| 1058 | The bot built again with a handler's ding written to the log, on the simulator started anew; `imding` as in row 1057, and `gone` for `im:avatar` with the action `ding gone.ogg local`; `listen.py 8 im=2 text=ding-me` | A line `handler imding: dinged ...`; the refusal of `gone` written by the handler | Pass, at 21:12:50: `handler imding: dinged message-new-instant.ogg: local, web` (its local half silent, row 1059), and ``handler gone: ding gone.ogg local refused: `gone.ogg` is not in the sounds directory`` |

| 1059 | The operator found that local dings make no sound while web ones do. The bot started without a simulator; the sink's monitor recorded with `pw-record -P '{ stream.capture.sink=true }' --target <the HDMI sink>` for 3 s around each sound, and its loudest sample read; then the same with temporary tests of the player, and with the bot built again after the fix | The cause found; after the fix, every file loud on the monitor | `paplay bell.ogg`: peak 4584. The bot's `ding bell.ogg local`: peak 0, with its stream at 100%. Through the player's own `open()`: a 440 Hz sine, peak 19661; `camera-shutter.wav`, 16517; `bell.ogg` as decoded, 0; `bell.ogg` collected and handed over as a `SamplesBuffer`, 4584. The decoded samples were all there (75136, peak 0.140), but before its first packet rodio 0.23's Ogg Vorbis decoder gives `current_span_len` as `Some(0)`, and the mixer reads that as the end of the sound. Fixed with a wrapper that tells an empty span as none (`Spanned` in `player.rs`), and the test `an_ogg_file_is_heard_through_the_mixer`, which failed with 0 samples before. Pass after the fix: `bell.ogg` 4584, `message-new-instant.ogg` 5539, `camera-shutter.wav` 16517. The operator then ran `ctl ding bell.ogg local` and `ctl ding camera-shutter.wav local` on that build and heard both. A sound heard was never checked in rows 1049 to 1058: a stream listed by `pactl` and an answer of `dinged` do not show one |

Not covered on this rig: a machine with no audio device, a device
unplugged between two dings, and a ding that the device answers after
the deadline, which `a_player_that_says_nothing_is_given_up_at_its_deadline`
and the player's tests show only with a stand-in; and Safari, which
plays no Ogg Vorbis. The bot keeps its output stream open from the first
local ding until it stops (`pactl` listed it while nothing played; it
was gone once the bot stopped at 21:06:46). The bot and the simulator
were stopped at the end of the run.


## Handler bodies

Run on 2026-12-10 after `add-handler-body-blocks`: a handler's action
written as a block, the lines after `handler NAME action` up to `end`,
nested blocks among them; every form of `handler` that changes a handler
as a command of an action, on any handler; and a body written a line at a
time with `rslbot ctl`, the web console and XMPP, or whole with `-`. The
debug build was used on a simulator started fresh on a pipe, with `Rig
Owner` as the second avatar through `listen.py`, whose output was stamped
with the local time. The config is `login_url`, `user`, `password`,
`region = "Target"`, `position = [128.0, 128.0, 25.0]`, `socket = true`,
`[web]` with `listen = "127.0.0.1:8088"` and `startup_file` naming the
script of the README's "Handlers that make handlers": `test` for `im`,
filtered on `$ev.text == "start"`, whose block makes `timer1` (pace `1m`)
with a block of its own (`say "tick tock"`, `sleep 1s`, `say "tock
tick"`) and enables it. The interactive `rslbot ctl` was driven through a
pseudo-terminal (Python's `pty`), so that its line editor had a terminal
of its own.

| # | Inject | Expected | Result (2026-12-10, OpenSim feccd9cc53) |
|---|---|---|---|
| 1073 | `cargo test --workspace`, `cargo clippy --workspace --all-targets` | All pass, more tests than the 3894 of before | Pass: 3951 tests; no warning of `clippy` |
| 1074 | The bot started with the script above | The block is one command, on the line it opens on; `test` enabled before the login | Pass: `startup: line 3: handler test action\nsay "starting timer"\n...\nend action`, answered `handler test: action: say "starting timer"; handler timer1 event timer; handler timer1 rate pace 1m; handler timer1 action; say "tick tock"; sleep 1s; say "tock tick"; end action; handler timer1 enable`; `startup: line 14: handler test enable` next |
| 1075 | `listen.py 140 im=3,75 text=start` | `starting timer`; `tick tock` a minute later and `tock tick` a second after, each minute; the operator log has the changes under `handler test:` | Pass: the IM at 04:48:56.264, `starting timer` at 56.291; `handler test: handler timer1: made, disabled, for timer`, `…: pace 1m`, `…: action: say "tick tock"; sleep 1s; say "tock tick"` and `…: enabled` at 56.284 to 56.288; `tick tock` at 04:49:56.282 and 04:50:56.282, `tock tick` at 04:49:57.282 and 04:50:57.282 |
| 1076 | The second `start` of item 1075 | `starting timer`, then the action fails at `handler timer1 event timer`; `timer1` ticks on | Pass: `starting timer` at 04:50:08.190, ``handler test: handler timer1 event timer refused: the handler `timer1` is enabled, and its event can be changed only while it is disabled: `handler timer1 disable` first``; the next `tick tock` at 04:50:56.282, on the pace |
| 1077 | `ctl handler test2 event im`; `ctl handler test2 action` in the terminal: `say hello`, `sya tick`, the line cleared and `say tick`, `handler timer2 action`, `say "inner`, `"` typed after what is offered again, `end action`, `end` | `write the handler body`; prompts `> ` and `>> `; each wrong line with its error and offered again; the body set | Pass: the prompts `> `, `> `, `> `, `>> `, `>> `, `>> `, `> `; `` `sya` is no command for an action `` with `sya tick` offered again; ``the command ends inside double quotes; close the quote with "`` with `say "inner` offered again; `handler test2: action: say hello; say tick; handler timer2 action; say inner; end action`, status 0 |
| 1078 | The same with `say bye`, `handler timer2 action` and Ctrl-D at `>> ` | Nothing sent; status 1 | Pass: `rslbot: nothing was set`, status 1; `ctl handler test2 show` gave the action of item 1077 |
| 1079 | `ctl handler test2 action - < body.rsl`, the file holding `say from a file`, a block for `timer4` indented, `end action` | The body set as it is | Pass: `handler test2: action: say from a file; handler timer4 action; say four; end action`, status 0 |
| 1080 | The Console tab: `handler test2 action`, `say from the page`, `end`; then `handler test2 action -`, `say one`, Enter, `say two` and Send | The strip and the prompt; the line under the opening line after its prompt; the answer; the field of several lines, Enter making a new line | Pass: `> say from the page`, `> end`, `handler test2: action: say from the page`; `say one` and `say two` under `handler test2 action -`, `handler test2: action: say one; say two`, the box a command line again |

Not covered on this rig: XMPP, as the rig had no XMPP server running;
`bot_tests.rs` of `russel-xmpp` drives the scenarios of `xmpp-gateway`
and `handler-bodies` through the gateway and a stand-in server, the
10-minute give-up with a shortened wait. The wrong lines, the nested
prompt, the error in the field and giving up on the web console were
tried in the browser against a bot between logins on the same build, at
a phone width too. A handler that deletes itself, and one an action
deletes while it sleeps, are driven by `scripted/tests/blocks.rs` only.
Nothing of this has been tried on Second Life. The bot and the simulator
were stopped at the end of the run.

## With blocks, comments and the interactive `rslbot ctl`

Run on 2026-12-12 after `add-interactive-ctl-and-with-blocks`: `with`
blocks and their dots, `end with` and `end action`, blocks that close at
the end of what is read, `#` comments, `rslbot ctl` with no command at a
prompt and from a pipe, and `quit` renamed `shutdown`. The debug build was
used on a simulator started fresh on a pipe. The config is `login_url`,
`user`, `password`, `region = "Target"`, `position = [128.0, 128.0,
25.0]`, `socket = true`, `sounds_dir` with a `bell.ogg`, `[web]` with
`listen = "127.0.0.1:8089"` and `startup_file` naming the example of the
README's "With blocks" (the handlers `imding` and `sttc`). The interactive
`rslbot ctl` was driven through a pseudo-terminal (Python's `pty`).

| # | Inject | Expected | Result (2026-12-12, OpenSim feccd9cc53) |
|---|---|---|---|
| 1081 | `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `openspec validate add-interactive-ctl-and-with-blocks --strict` | All pass, more tests than the 3951 of before | Pass: 3997 tests; no warning of `clippy`; the change is valid. Two timing tests of `russel-xmpp` (`a_forgotten_body_is_given_up`, `the_xmpp_command_needs_the_gateway_and_no_grid`) failed once each in some full runs under load, and pass alone and in the runs after |
| 1082 | The bot started with the example as its startup script | Each dotted line logged as the command it stands for, the body as one command on the line it opens on; both handlers enabled before the login | Pass: `startup: line 3: handler imding event im`, `line 4: handler imding action ding bell.ogg local web`, `line 5: handler imding enable`, `line 8: handler sttc event attachments_restored`, `line 9: handler sttc action\nsleep 3s\nwith touch … --prim\nwith "Eyes buttons" --face\n.. 7…end action`, answered with eight touches written out in full, and `line 30: handler sttc enable` |
| 1083 | `ctl handler sttc show` | The action written out in full, with no `with` lines, dots or comments | Pass: `sleep 3s`, then `touch 1b85a31d-7074-3b45-93c4-791145313286 --prim "Eyes buttons" --face 7` twice, `--face 4` twice, `--prim staticposeF --face 4`, `--prim staticposeG --face 2` and `--prim BTN_Free` twice, a `sleep 1s` between each two |
| 1084 | The login | `attachments_restored`, and `sttc` acting on it | Pass: `handler sttc: acting on attachments_restored` 20 s after the login, its first `touch` 3 s later (`looking for 1b85a31d-… first`); the rig has no such HUD, so the presses themselves are driven by the bot test `the_with_example_presses_the_buttons_of_the_hud_one_second_apart` |
| 1085 | `rslbot ctl < setup.rsl`: `with handler greet` with a forgotten `end with`, then `with say`, `. one` | The first wrong line stops it, naming the line | Pass: the three `handler greet` commands answered, then `rslbot: line 6: ``handler`` takes …`, status 1: `. one` stood for `handler greet one`, the `with say` nested in the open block |
| 1086 | The same with `end with` after `. enable`, and `sleep 2s` between `. one` and `. two` | Everything sent in order, the sleep in `rslbot ctl`; status 0 | Pass: `said on channel 0: one` at 15:56:16 and `two` at 15:56:18; the comment after `. action im $ev.sender hello` left out; status 0 |
| 1087 | Piped `say three`, `end`, `say four`; `say five`, `quit`, `say six`; `handler greet disable`, `handler greet action`, `  say hi` with no `end` | A stray `end` refused; `quit` ends the script; the body sent at the end of the input | Pass: `three` said, ``line 2: `end` closes a block, and no block is open…``, status 1, no `four`; `five` said, status 0, no `six`; `handler greet: action: say hi`, status 0 |
| 1088 | `rslbot ctl` in the terminal: `help`, `with handler greet`, `. show # all of it`, `end`, `handler greet action`, `say via the prompt`, `end`, `sya hi`, the line cleared and `say hi`, the up arrow, `sleep 2s`, `status`, `quit` | The prompts `rslbot> `, `> `; the list of commands with no `rslbot ctl`; the wrong line offered again and not sent; status 0 at `quit` | Pass: as listed, the show of `greet` under `. show`, `handler greet: action: say via the prompt`, ``rslbot: unknown command `sya` `` with `sya hi` offered again, `hi` said and no `sya` in the bot's log; the status of the bot under `status`; exit status 0 |
| 1089 | The Console tab: `with handler greet`, `. enable`, `. disable`, `. action`, `with say`, `. from the page`, `end action`, `end with` | The strip with the open lines and the prompt with a `>` for each open block; the answers under their lines; the strip gone after `end with` | Pass: the strip `with handler greet`, then `with handler greet` and `. action`; the prompts `>`, `>>`, `>>>`; `handler greet: enabled`, `disabled`, `handler greet: action: say from the page` under their lines; the box a command line again |
| 1090 | At a phone width: `with handler`, `with greet`, `.. action`, `say hello`, the strip's ✕, `handler greet show` | Three lines in the strip, the prompt `>>>`; the body given up, the action as it was | Pass: `the body was given up; nothing was set`; the action still `say from the page` |
| 1091 | `ctl quit`; `ctl shutdown` | `quit` refused naming `shutdown`; `shutdown` logs out and stops the bot | Pass: ``rslbot: `quit` is now `shutdown`…``, status 1, the bot running; `control: shutdown`, `logged out`, the bot's exit status 0 and its socket removed |

Not covered on this rig: XMPP, as the rig had no XMPP server running;
`bot_tests.rs` of `russel-xmpp` drives "Over XMPP", "Closed over XMPP",
"Another owner" and "A comment" through the gateway and a stand-in
server. Ctrl-C during a `sleep` at the prompt was not tried. Nothing of
this has been tried on Second Life. The bot and the simulator were
stopped at the end of the run.

## If blocks, subs and calls

Run on 2026-12-12 after `add-if-and-sub-blocks`: `if`/`elif`/`else`
blocks in actions and at top level, subs with typed parameters, calls of
subs from an action, by the operator and spawned, and both written line by
line with `rslbot ctl`, at its prompt and on the web console. The debug
build was used on a simulator started fresh on a pipe, with `Rig Owner`
(`7e570000-0000-4000-8000-0000000000aa`) as the second avatar through
`listen.py`, and the group `Riggers` made by `group.py as=bot create
Riggers` before the bot's login, so that `Sit Bot` owns it. The config is
`login_url`, `user`, `password`, `region = "Target"`, `position = [128.0,
128.0, 25.0]`, `socket = true`, `[web]` with `listen = "127.0.0.1:8091"`
and `startup_file` naming this script:

```
global mode type string
global mode set quiet
sub invite_if_name_matches av:Avatar name:string
    if $params.av.name == $params.name
        group invite Riggers $params.av
end sub
sub twice
  say one
  say two
end sub
sub slow
  sleep 100s
  say done
end sub
handler inv event im:avatar
handler inv action
  if $ev.text == join
    call invite_if_name_matches $ev.sender "Rig Owner"
    im $ev.sender invited
  else
    im $ev.sender send join
  end if
end action
handler inv enable
if $globals.mode == quiet
  say ready
else
  shout ready
end if
```

The interactive `rslbot ctl` was driven through a pseudo-terminal
(Python's `pty`).

| # | Inject | Expected | Result (2026-12-12, OpenSim feccd9cc53) |
|---|---|---|---|
| 1092 | `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `openspec validate add-if-and-sub-blocks --strict` | All pass, more tests than the 3997 of before | Pass: 4103 tests; no warning of `clippy`; the change is valid. `a_forgotten_body_is_given_up` of `russel-xmpp` failed once in a full run under load, and passes alone |
| 1093 | The bot started with the script above | Each sub one command on the line it opens on, its `end sub` closing the `if` block too; `inv` enabled before the login; the top-level `if` carried out after it | Pass: `startup: line 4: sub invite_if_name_matches av:Avatar name:string\nif $params.av.name == $params.name\ngroup invite Riggers $params.av\nend sub`, answered `sub invite_if_name_matches: defined, 1 command`; `handler inv: enabled` before `logging in`; `startup: line 26: if $globals.mode == quiet…`, `control: said on channel 0: ready` and `startup: the script is done` after the avatar was in place |
| 1094 | `ctl sub list`; `ctl sub invite_if_name_matches show`; `ctl handler inv show` | The three subs; the sub with its `if` block closed by `end if`; the action as blocks, the call written with `call` | Pass: `invite_if_name_matches av:Avatar name:string`, `twice`, `slow`; the sub with `end if` and `end sub`; `if $ev.text == join` … `else` … `end if` |
| 1095 | `ctl sub invite_if_name_matches delete` while `inv` is enabled | Refused naming `inv` | Pass: status 1, ``the enabled handler `inv` calls `invite_if_name_matches`, which is deleted only while no enabled handler calls it: `handler inv disable` first`` |
| 1096 | `listen.py 12 im=3 text=join`; `listen.py 10 im=3 text=hello` | `Rig Owner`'s two-word name matches: the invitation, then `invited`; `send join` for the other text | Pass: `group invitation from Sit Bot: … Riggers …` and `autoresponse Sit Bot …: invited` at 20:34:43; `send join` at 20:34:57 |
| 1097 | With `listen.py` logged in: `ctl spawn call invite_if_name_matches 7e57…aa "Rig Owner"`; `ctl invite_if_name_matches 7e57…aa "Rig Owner"` (no `call`); the same with `"Rig Alt"` | `spawned` at once and the invitation; the bare call answered with the answer of `group invite`; nothing for `Rig Alt` | Pass: `spawned`; two invitations at the helper; `invited 7e570000-… into "Riggers" <ffbe9fca-…>; the grid does not report whether the invitation arrived` and `control: group invite … sent` twice; status 0 and no text for `Rig Alt` |
| 1098 | `ctl call twice`; `ctl twice`; `ctl call nosuch` | `one` and `two` said each time; the unknown sub refused | Pass: `control: said on channel 0: one` and `two`, twice, status 0 (a `say` answers with no text); ``rslbot: `call nosuch`: there is no sub `nosuch`…``, status 1 |
| 1099 | `ctl if` with `$globals.mode == loud` and `say loud` as one argument; then with `$ev.text == x` | `no branch was taken`; the second refused naming `$ev` | Pass: `no branch was taken`, status 0; ``rslbot: line 1 of the block: `$ev` stands outside every handler here: … has no event and no parent…``, status 1 |
| 1100 | `ctl call slow`, timed | It waits past 90 seconds and ends once `done` is said | Pass: `control: said on channel 0: done` 100 s after the call, `rslbot ctl` returning then (`real 1m40,005s`) with no error |
| 1101 | A sub `named av:Avatar` (`if $params.av.name == "Rig Owner"`, `say yes`, `else`, `say $params.av.name`) called with `Rig Owner`'s UUID | `yes`, after the name is looked up | Pass: `chat 1 Sit Bot: yes` at the helper. Called first with the bot's own UUID by mistake, the lookup ran out: `handler : lookup of $params.av.name failed: the grid did not answer within 5s`, a line that named no handler; it now says `control:` (bot test `a_lookup_of_the_operator_s_call_that_fails`) |
| 1102 | `rslbot ctl` in the terminal: `sub wave who:Avatar`, `im $params.who wave`, `end sub`, `sub list`, `wave 7e57…aa`, `sya hi`, the line cleared and `if $globals.mode == quiet`, `say from the prompt`, `else`, `else`, the line cleared and `end if`, `if $globals.mode == loud`, `say x`, `cancel`, `quit` | The prompts `rslbot> ` and `> `; the sub defined and called without `call`; `sya` refused naming `call`; the second `else` refused and offered again; the block sent at `end if`; `cancel` giving the other up; status 0 | Pass: as listed, `sub wave: defined, 1 command`, `sent to 7e570000-…`, ``rslbot: unknown command `sya`: no command and no sub has that name; `call NAME ARG...` calls a sub…`` with `sya hi` offered again, ``rslbot: `else` comes after `else`…`` with `else` offered again, `control: said on channel 0: from the prompt`, `rslbot: nothing was set`, no `x` said; status 0 |
| 1103 | `rslbot ctl sub wave2 who:Avatar` in the terminal: `im $params.who wave two`, `twice`, `end sub` | `write the sub body`, the prompt `> `; the bare `twice` taken as a call | Pass: `sub wave2: defined, 2 commands`, status 0; `ctl sub wave2 show` gives `call twice` |
| 1104 | The Console tab: `sub hi who:Avatar`, `im $params.who hi from the page`, `end sub`, `hi 7e57…aa`; then `if $globals.mode == quiet`, `say should not be said` and the strip's cancel control, then `status` | The strip with the opening line and the prompt `>`; the sub defined; the bare call answered; the `if` block given up with nothing said, and the box taking commands again | Pass: `sub hi: defined, 1 command`, `sent to 7e570000-…`, `im [im_out] Rig Owner (Rig Owner): hi from the page`; the strip `if $globals.mode == quiet`, then `the body was given up; nothing was set` and the status under `status`; nothing in the log said `should not be said` |

Not covered on this rig: XMPP, as the rig had no XMPP server running;
`bot_tests.rs` of `russel-xmpp` drives "Over XMPP" and a sub written over
XMPP and then called, the whole body with `-` and the 10-minute give-up
(with a shortened wait), through the gateway and a stand-in server. RLV
refusals and the override of an operator call are driven by
`bot_tests/subs.rs` only, as the rig's avatar wears no RLV relay. Nothing
of this has been tried on Second Life. The bot and the simulator were
stopped at the end of the run.

## Locals, for blocks and return

Run on 2026-12-13 after `add-locals-for-and-return`: locals in an action
and in the startup script, `for` blocks over a set handed to a sub and
over `$nearby.avatars`, an early `return`, and `accept-script` granting
part of a request. The debug build was used on a simulator started fresh
on a pipe, with `Rig Owner` and `Rig Alt` logged in once through
`listen.py` before the bot, so that their names were known, and the boxes
of `asker.py` left in the region by an earlier run. The config is
`login_url`, `user`, `password`, `region = "Target"`, `position = [128.0,
128.0, 25.0]`, `socket = true` and `startup_file` naming this script:

```
sub greet avis:set<Avatar>
  for av in $params.avis
    im $locals.av "Greetings to our faithful subscriber"
  end for
end sub
handler hello event im:avatar
handler hello action
  local n type int
  local n set 0
  for av in $nearby.avatars
    say $"Hello, ${locals.av.display_name}!"
    local n add 1
  end for
  if $ev.text == stop
    return
  end if
  im $ev.sender $"I greeted ${locals.n}."
end action
handler hello enable
perms autoaccept anim all
sleep 0
local subscribe_list type set<Avatar>
local subscribe_list add "Rig Owner" "Rig Alt"
sleep 15s
call greet $locals.subscribe_list
```

| # | Inject | Expected | Result (2026-12-13, OpenSim feccd9c) |
|---|---|---|---|
| 1105 | `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check`, `openspec validate add-locals-for-and-return --strict` | All pass, more tests than the 4104 of before | Pass: 4181 tests (1 ignored); no warning of `clippy`; the change is valid |
| 1106 | The bot started with the script above | The sub one command with its `for` block; `hello` enabled before the login; the script's locals made after it, and the call handing the sub the set | Pass: `startup: line 1: sub greet avis:set<Avatar>\nfor av in $params.avis\n…\nend for\nend sub`, `sub greet: defined, 1 command`; `handler hello: enabled` and `anim: everyone is auto-accepted` before `logging in`; `local subscribe_list: made, of the type set<Avatar>` and `added 2 values; it holds 2 values` after `the avatar is in place`; `startup: line 25 answered: sent to Rig Owner <7e570000-…aa>; sent to Rig Alt <7e570000-…a1>`, and an `im_out` line `Greetings to our faithful subscriber` for each |
| 1107 | `listen.py 12 im=4 text=hi` | The `for` block over `$nearby.avatars` greets each avatar by display name, and the count comes back | Pass: `chat 1 Sit Bot: Hello, Rig Owner!` and `autoresponse Sit Bot …: I greeted 1.` at the helper (the bot's own avatar is not in `$nearby.avatars`) |
| 1108 | `listen.py 12 im=4 text=stop` | The greeting, then `return`, and no instant message | Pass: `chat 1 Sit Bot: Hello, Rig Owner!` and nothing more at the helper; no `im_auto` line in the log |
| 1109 | With `listen.py` logged in, `ctl say /78 ask 20` (animations and controls) | Animations alone granted; the log names both | Pass: `chat 1 Asker box: granted: 16`; `handler accept-script: acting on request:script` and `handler accept-script: permission request (anim, controls) from Asker box <0100a463-…> of Rig Owner <7e570000-…aa>: accepted, granted trigger animations; not granted: take controls` |
| 1110 | `ctl perms waiting`; `ctl accept controls` | The request no longer waits, and the rest cannot be granted | Pass: nothing listed, status 0; `rslbot: no request of kind \`controls\` waits`, status 1 |
| 1111 | `ctl say /78 ask 4`; `ctl perms waiting`; `ctl decline controls` | A request no rule covers waits whole, as before | Pass: `permission request (controls) from Asker box …: waits; \`rslbot ctl accept controls\` accepts it`, listed as number 2; declined, and the box said `granted: 0` |
| 1112 | `ctl perms status`; `ctl handler accept-script show` | `anim: all`; `filter: none` and the action of the short form, `anim`'s block with the bare condition | Pass: `anim: all` and `none` for the other kinds; the action as README shows it, with `if $ev.permissions contains anim` alone and `accept $ev $locals.grant` last |
| 1113 | `rslbot ctl` from a pipe: `for av in $friends`, `  say $"friend ${locals.av.name}"`, `end for`, `return` | The block carried out for the one friend; `return` at top level refused, stopping the script | Pass: `control: said on channel 0: friend Rig Owner`; `rslbot: line 4: \`return\` ends a body or a block: it stands in the action of a handler, in a sub, or in an \`if\` or \`for\` block`, status 1 |

Not covered on this rig: the interactive prompt and the web console with
`for` blocks, driven by the ctl tests (`a_for_block_at_the_prompt`,
`a_local_and_a_return_stand_inside_a_block`) and the `russel-web` bot test
`a_for_block_on_the_console`; XMPP, by `a_for_block_over_xmpp` of
`russel-xmpp` against a stand-in server. What RLV grants with a request
(`acceptpermission`) is driven by the bot tests of `bot_tests/autoaccept.rs`
only, as the rig's avatar wears no RLV relay; the operator's lines kept
in the action of `accept-script` by `the_operator_s_lines_in_accept_script`
of `scripted/tests/autoaccept.rs`. Nothing of this has been
tried on Second Life. The bot and the simulator were stopped at the end of
the run.

## The Scripts tab of the web interface

Run on 2026-12-13 after `add-web-scripts-tab`, in the built-in browser of
the Claude desktop app (Chromium) against the debug build. Rows 1114 to
1123 ran against a bot with no simulator, between logins, where every
`global`, `sub` and `handler` command works; rows 1124 to 1129 on a
simulator started fresh on a pipe, the bot logged in to `Target`. The
config is that of [Locals, for blocks and return](#locals-for-blocks-and-return)
with a `[web]` table, `listen = "127.0.0.1:8091"`, and this startup script
for the rig rows:

```
global greeting type string
global greeting set Hello
global trusted type set<Avatar>
global last type string
sub wave who:Avatar
  if $params.who == $params.who
    im $params.who hello
  else
    say no
  end if
end sub
handler hello event im:avatar
handler hello action
  for av in $nearby.avatars
    say $"Hello, ${locals.av.display_name}!"
  end for
  im $ev.sender hi
end action
handler hello enable
handler note event im:avatar
handler note action global last set $ev.text
handler note enable
```

| # | Inject | Expected | Result (2026-12-13, OpenSim feccd9c) |
|---|---|---|---|
| 1114 | `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check`, `openspec validate add-web-scripts-tab --strict` | All pass, more tests than the 4181 of before | Pass: 4190 tests (1 ignored); no warning of `clippy`; the change is valid |
| 1115 | Open `#scripts` on a bot with three globals, a sub with an `if` block, an enabled handler with parameters, a filter, a pause key and a `for` block, and a disabled one | Three sections in order; each row with its type and value or count, the sub's opening line, each handler with its event and state | Pass: `trusted set<Avatar> · 2 elements`, `greeting string · Hello`, `count int · no value`; `wave who:Avatar`; `greet im:avatar enabled`, `other im disabled` |
| 1116 | Open `greet` (enabled) | Parameters, the filter numbered, the pause line, the action without the two-blank indent; filter controls, the action field and Save not usable, with a line to disable it first | Pass: `message string · Away`, `known set<Avatar> · 0 elements`, `1. $ev.offline == false`, `key: $ev.sender · running: 0 · rate limit: 50 in 1m`, the `for` block with `say hi` two blanks in; Remove, Add, Clear and Save disabled, the field read-only, `Disable greet first to change its filter or its action.` |
| 1117 | Make `my-list` `string`, then `mode` `string`; Set `many` on `count` (`int`) | The name's error at the form, which keeps its text; `mode` listed and the form emptied; the type's error in the row, the box keeping `many` | Pass: `` `my-list` cannot be a variable's name: … `` with both boxes kept; `global mode: made, of the type string`, empty boxes; `` `many` is not an `int`: a whole number `` |
| 1118 | Clear on `trusted`, then Escape; Delete on `trusted` while the enabled `tp` reads it, confirmed | The dialog names `trusted` and its 2 elements, Cancel focused, nothing sent on Escape; the delete refused in the row | Pass: `Clear the global trusted?` / `It holds 2 elements.`, focus on Cancel, still 2 elements; `the enabled handler \`tp\` reads the global \`trusted\` … \`handler tp disable\` first`, the row kept |
| 1119 | Type into the box of `greeting`; `ctl global greeting set '<b>hi</b>'`, `ctl global extra type string`, `ctl handler greet pause period 5m`; then Load it; then `ctl global greeting delete` | The typed text kept with "Changed elsewhere", Load putting the bot's value; `extra` and `5m` shown unasked; the markup shown as text; the deleted row saying so and keeping its text | Pass: box still `typed by me`, `Changed elsewhere. Load it`, Load gave `<b>hi</b>` as text; `extra` listed and the pause box `5m` within 2 s; `The global greeting no longer exists.` with `again typed` kept |
| 1120 | Disable `greet`; add `$ev.text starts "hi there"`; Remove entry 1; Set pause `soon`; Save `sya hello`; Save two `im` lines; Enable | Each answer in the row; the test split as a console line; entries renumbered; both errors with the text kept; the action saved; Enable usable again only while disabled | Pass: `expression 2: $ev.text starts "hi there"`, then the second entry shown as `1.`; `` `soon` is not a duration … `` with `soon` kept; `` `sya` is no command for an action … `` with `sya hello` kept; `action: im $ev.sender hello; im $ev.sender again`; `enabled`, Enable disabled |
| 1121 | Define `for` / `say one`, then `twice` / `say one` and `say two`; Save `wave` unchanged, then with `hello again`; make handlers `greet2` for `imm`, `greet:extra` for `im`; Delete `greet`, confirmed | The bot's error for `for`, the form kept; `twice` listed; the `if` block unchanged through Save; the event's error at the form; the dialog naming `greet:extra`; neither left in the list | Pass: `` `for` is a command, and no sub is named as a command is ``; `sub twice: defined, 2 commands`; the body identical after Save, then with `hello again`; `` `imm` is no event; the events are … ``; `Deleted with it: greet:extra.`; the list `other,tp` |
| 1122 | Make the parameter `note` `string` and add `John Roe` to `known` of the enabled `greet`; type into the action of `other`, show World and come back; `ctl handler other action 'say hi'`; Refresh of Event Handlers | Both while `greet` stays enabled; the row open and the typed line kept; "Changed elsewhere" on the field; Refresh's reads sent without the page's own mark | Pass: `note string · no value`, `john roe`, `enabled`; `say typed line` kept; Load gave `say hi`; `handler list`, `handler other show`, `handler other param` without `X-Rslbot-Own`, and no log line for any read |
| 1123 | 360 × 780 pixels, with an action and a filter test of long lines and a global holding a 92-character word; a `timer` handler with `rate pace 1s`, `rate limit 1` and `global ticks set 1`; `perms autoaccept anim all`, then on the tab disable `accept-script`, add `say "accepted by rule"` after `accept $ev $locals.grant`, Save, Enable, then `ctl perms autoaccept attach 'Jane Doe'` | No sideways scroll; the rate-limited handler set apart; the action's line kept by the next `perms` | Pass: `scrollWidth` 360, no element past the right edge; `tick timer disabled by its rate limit of 1 in 1m` in the error colour and `ticks int · 1` unasked; the action of `accept-script` (16 parameters, 20 lines) still ends with `say "accepted by rule"` |
| 1124 | The bot started with the script above; open `#scripts` | The lists as the script made them | Pass: `greeting string · Hello`, `trusted set<Avatar> · 0 elements`, `last string · no value`; `wave who:Avatar`; `hello` and `note` for `im:avatar`, enabled |
| 1125 | Typed and clicked: make `mode` `string`, Set `Back in an hour`, add `Rig Owner` and `Rig Alt` to `trusted`, Remove `rig alt`, Delete `mode` through the dialog | Each a command of the operator's, logged | Pass: `rig owner` left in `trusted`, `mode` gone; `control: global trusted: removed 1 value; it holds 1 value`, `control: global mode: deleted` |
| 1126 | Open `wave`, add the line `say waved` at the end of the field, Save | `sub wave show` gives the `if` block and the new line | Pass: `sub wave: replaced, 2 commands`; the block as written, then `  say waved`, `end sub` |
| 1127 | Open `hello`; Disable; add the test `$ev.text != stop`; Set pause `30s`; append ` from the tab` to the action's last line; Save; Enable | The handler as edited, each step logged | Pass: `ctl handler hello show` gives `1. $ev.text != stop`, `pause: 30s`, the `for` block and `im $ev.sender hi from the tab`; six `control: handler hello: …` lines |
| 1128 | `listen.py 10 im=2 text="hello from the rig"` | `hello` acts with the new action; `note` writes `last`, which the open tab shows unasked | Pass: `chat 1 Sit Bot: Hello, Rig Owner!` and `autoresponse … hi from the tab` at the helper; the row `last string · hello from the rig` |
| 1129 | `ctl global away type string` with the tab shown | `away` listed within two seconds | Pass: listed 9 ms after the command began |

Not covered on this rig: the event held back to one a second under many
changes, and a page opened later getting none, driven by the hub test
`a_change_of_the_scripts_is_sent_once_a_second_at_most_and_not_kept` and
the `russel-web` bot test `the_pages_are_told_when_the_scripts_change`;
the exact lines the page parses, pinned by `the_lines_the_scripts_tab_parses`.
The hour of a quiet log was not waited out: no read of the tab left a line
in the log during the run, and the bot test checks that none does. Other
browsers and a real phone were not tried. Nothing of this has been tried
on Second Life. The bot and the simulator were stopped at the end of the
run.

## Giving items

Run on 2026-12-13 after `add-give-items`, with the debug build against a
simulator started fresh on a pipe, the bot logged in to `Target`. The
config is that of item 1 with `socket = true`, `rlv = true` and a `[web]`
table, `listen = "127.0.0.1:8092"`. The inventory was stocked with
`test-rig/stock.py --give`: `Bot gear/` as for the other runs plus the
notecard `Bot gear/Rules`, and two objects `Rig Owner` gives the bot,
which land in `Objects/`: `Hat`, whose next owner may not copy it, and
`Collar`, whose next owner may neither modify nor transfer it. The listing
gave them as `nocopy` and `nomod,notransfer`. OpenSimulator gives an
owner's mask back its bits right after the owner takes one away
(`AdjustChildPrimPermissions`), so an item of the bot's own making cannot
lose copy or transfer: the limits have to come from a next owner's
permissions, as on a grid. `stock.py Target --gifts` runs the gift part
alone, with the bot online. `test-rig/listen.py SECONDS take=accept` (or
`take=decline`) prints each inventory offer that reaches `Rig Owner` and
answers it.

| # | Inject | Expected | Result (2026-12-13, OpenSim feccd9c) |
|---|---|---|---|
| 1130 | `listen.py 150 take=accept`; `ctl give "Rig Owner" "Bot gear/Rules"`; then `ctl give <owner> <uuid of Rules>` | Status 0 each, naming the item and the avatar; one offer each at the helper, of type 7 and named `Rules`; the answer in the operator log | Pass: `gave "Rules" <…> to Rig Owner <…00aa>`, then `… to 7e570000-…-0000000000aa` with no name looked up; the helper printed `inventory offer from Sit Bot …: type 7 … name Rules` twice and accepted each; the log has `Rig Owner <…00aa> accepted an inventory offer of the avatar's` after each. The offer's id at the helper is the recipient's new copy, not the bot's transaction: OpenSimulator puts the copy's id there (`InventoryTransferModule`) |
| 1131 | `ctl give "Rig Owner" Objects/Hat`; `ctl inventory Objects` | Status 0, the answer saying that `Hat` cannot be copied and has left the inventory; the listing without `Hat` | Pass: `…; "Hat" cannot be copied and has left the avatar's inventory`; the offer at the helper was of type 6; only `Objects/Collar` listed |
| 1132 | `ctl give "Rig Owner" Objects/Collar`; `give "Nobody Here" "Bot gear/Rules"`; `give "Rig Owner" "Bot gear/Nothing"`; `give "Rig Owner" "Bot gear"`; `give "Sit Bot" "Bot gear/Rules"` | Status 1 each, nothing offered: no transfer naming `Collar`; the unknown avatar named; the part of the path not found; the folder not found; not to itself | Pass: `"Collar" <…> cannot be transferred: the avatar may not give it away`, `the grid knows no avatar named "Nobody Here"`, `no item named "Nothing" was found in "Bot gear"`, `no item named "Bot gear" was found in My Inventory`, `the avatar cannot give to itself`; each logged as `control: give refused: …`; no offer at the helper |
| 1133 | `ctl attach "Bot gear/Watch" "left hand"`; `ctl give "Rig Owner" "Bot gear/Watch"`; `ctl detach "Bot gear/Watch"` | Refused naming `Watch` and the point; the watch stays on until the detach | Pass: `"Watch" <…> is attached to Left Hand; detach it before giving it`, status 1 |
| 1134 | `rlv cmd @share=n`; give `Rules`; `rlv cmd @share:<owner>=add`; give; `@share:<owner>=rem`; `rlv mode override`; give; `rlv status`; `im "Rig Owner" still allowed`; `rlv cmd @clear` | Refused naming `share` and the operator; given under the exception; given once under the override, `share` still held after it; the IM sent | Pass: `refused by RLV: share, held by the operator; …`; `gave "Rules" …` twice, the second with `rlv: on again; \`give\` was exempt`; the status listed `operator: share` after it; `sent to Rig Owner`, and the helper's `pong` came back |
| 1135 | The helper gone; `ctl give "Rig Owner" "Bot gear/Rules"` | Status 0: the bot waits for nothing; what the simulator says goes to the log | Pass: `gave "Rules" …`, then `simulator alert: User not online. Inventory has been saved` in the same second |
| 1136 | `listen.py 25 take=decline`; give `Rules` | The decline in the operator log | Pass: `declined inventory offer …` at the helper; `Rig Owner <…00aa> declined an inventory offer of the avatar's` |
| 1137 | `ctl give "Rig Owner" Objects/Hat` twice at once, on a new `Hat` | One given, one refused by the bot | Pass: one `gave "Hat" …`, the other `no item named "Hat" was found in "Objects"`: the bot drops the item from its listing at the give, so the second never reached the simulator |

Then the page, in the built-in browser of the Claude desktop app
(Chromium), with `listen.py 600 take=accept` running as `Rig Owner`, a
friend of the bot's:

| # | Inject | Expected | Result (2026-12-13, OpenSim feccd9c) |
|---|---|---|---|
| 1138 | Open `Bot gear` and `Objects` in the Inventory tab | `no copy` at `Hat`, `no modify` and `no transfer` at `Collar` and no Give button there; a Give button at every other item, none at a folder | Pass: `Collar` has Attach only; `Hat`, `Rules`, `Bell`, `Radio`, `Watch` and the landmark each have Give |
| 1139 | Outside the giving mode: Give at `Rules`; Give with the box empty; type `Rig Owner`, Give | The dialog naming `Rules`, the box focused, `Rig Owner` listed online; the empty box marked and nothing sent; the give by the typed name, its answer in a notice, the folder listed again | Pass: `Give Rules to:`; the box marked `bad`, the dialog open, no line in the log; `gave "Rules" … to Rig Owner <…00aa>`, accepted at the helper, then `inventory: listed 6 entries under <Bot gear>` |
| 1140 | "Attached only" on; in the IM tab the conversation with `Rig Owner`, Give; then the cross | The Inventory tab with the bar `You are giving an item to Rig Owner` above the tree and "Attached only" off; the cross hides the bar, the tab stays | Pass, both |
| 1141 | Give again; Give at `Hat`; Cancel; Give at `Hat`, Give in the confirmation | The confirmation names `Objects/Hat` and says it leaves the inventory, Cancel focused; nothing sent and the mode on after Cancel; after Give the answer, the mode over and `Objects` listed without `Hat` | Pass: `Give Hat to Rig Owner? The avatar may not copy it: …`; the notice `gave "Hat" <…> to 7e570000-…; "Hat" cannot be copied and has left the avatar's inventory`, the bar hidden, `Hat` gone |
| 1142 | Give from the conversation, then Give at `Bell` | Given with no confirmation, the mode over | Pass: `gave "Bell" <…> to 7e570000-…`, the bar hidden |
| 1143 | Give at `Rules`, choose `Rig Owner` among the friends; type a letter and delete it; Give | The box showing the name and `Given by the UUID …`; that line gone while the box holds something else; the give by the UUID | Pass: the line hidden at `Rig Ownerx`, back at `Rig Owner`; `gave "Rules" <…> to 7e570000-…-0000000000aa` |
| 1144 | `rlv cmd @share=n`; Give from the conversation, Give at `Rules`; `rlv cmd @clear` | The refusal in an error notice that stays; the mode on | Pass: `Give Rules refused by RLV: share, held by the operator; …`, the bar still shown |
| 1145 | Give at `Rules`, then Escape; again, then a click beside the dialog; again, then Cancel | The dialog closed each time, nothing sent | Pass: no `give` line in the log for any of the three |
| 1146 | In the Console tab: `give "Rig Owner" Objects/Hat`, on a new `Hat` | No confirmation; the answer in the console | Pass: `gave "Hat" <…> to Rig Owner <…00aa>; "Hat" cannot be copied …`, the confirmation never opened |
| 1147 | The page's own answer to `inventory -n` rewritten in the browser so that `Rules` ends in `?`; Give at `Rules` to `Rig Owner` | No label at `Rules`; the confirmation saying that the bot does not know whether the avatar may copy it; Cancel sends nothing | Pass: `Give Rules to Rig Owner? The bot does not know whether the avatar may copy it: …` |
| 1148 | 360 × 740 pixels, dark and light: the bar with a recipient of 80 characters, the recipient dialog with a 52-character name typed, the confirmation with a long name and a long path | No sideways scroll; the bar's and the dialogs' text wraps | Pass: `scrollWidth` 360 in each; both dialogs 14 to 346 pixels. The long names were put into the page by script: the rig has no avatar with such a name |

Not covered on this rig: OpenSimulator's alert for an item that is gone,
`Item not found: <uuid>.` (`Scene.GiveInventoryItem`), since the bot
drops a no-copy item from its listing as soon as it gives it and never
names a gone item (item 1137); the alert path itself was seen in item
1135. A `?` from a grid (OpenSimulator always gives the owner's
permissions; item 1147 put one in by hand). Second Life's throttle on
inventory offers, which a burst of gives runs into. A give of worn
clothing, which the bot does not check for, was not tried. Other
browsers and a real phone were not tried. Nothing of this has been tried
on Second Life.
`cargo test --workspace` passed with 4218 tests (1 ignored), up from 4190;
`cargo clippy --workspace --all-targets` gave no warning, and `openspec
validate add-give-items --strict` found the change valid. The bot and the
simulator were stopped at the end of the run.
