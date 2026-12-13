# rlv-restrictions Specification

## Purpose

Lets scripted objects the avatar owns hold it to RLV restrictions, as they would hold an avatar logged in with an RLV viewer: the bot keeps the restrictions and exceptions each object sets, applies them to the operator's commands, to what the bot does by itself and to RLV force commands, and tells scripts what it keeps. Defines who holds a restriction and how long it is kept, which restrictions have an effect and on what, the exemption of `rlv mode override`, the status queries, the acceptances RLV switches on, and `rlv reset`.

## Requirements

### Requirement: Restrictions and their holders
A restriction is an RLV command with one of the params `n`, `add`, `y` and `rem` (see `rlv-commands`, "Command syntax"). Its text is its behaviour, in lower case, followed by `:` and its option, as it was written, when it has an option. Two restrictions SHALL be the same when their behaviours are the same and both have no option or options that are equal without regard to letter case. Restrictions with an option that the RLV API calls exceptions (such as `sendim:<uuid>`) are restrictions here and SHALL be kept in the same way.

Every restriction has a holder: the object that sent it, known by its UUID, or the operator for a restriction given with `rlv cmd`. For every holder the bot SHALL keep the restrictions that holder has set, in the order they were set. `n` and `add` SHALL set the restriction for the sender; `y` and `rem` SHALL lift it for the sender. Setting a restriction the sender holds already and lifting one it does not hold SHALL change nothing and SHALL count as carried out. A command of one holder SHALL NOT set, lift or clear anything of another holder: a restriction two holders have set stays kept until both have lifted it. The operator SHALL be a holder apart from every object, also from an object that sends the same commands.

The bot SHALL keep every restriction whose behaviour is in one of these two lists, whatever its option:

- With an effect, as the requirements below say: `sendchat`, `emote`, `chatshout`, `chatnormal`, `chatwhisper`, `redirchat`, `rediremote`, `sendchannel`, `sendchannel_sec`, `sendchannel_except`, `sendim`, `sendim_sec`, `sendimto`, `startim`, `startimto`, `recvim`, `recvim_sec`, `recvimfrom`, `recvchat`, `recvchat_sec`, `recvchatfrom`, `recvemote`, `recvemote_sec`, `recvemotefrom`, `setgroup`, `unsit`, `sit`, `sittp`, `interact`, `tploc`, `tplocal`, `tplm`, `tplure`, `tplure_sec`, `tprequest`, `tprequest_sec`, `accepttp`, `accepttprequest`, `touchall`, `touchworld`, `touchthis`, `touchme`, `touchattach`, `touchattachself`, `touchattachother`, `touchhud`, `fartouch`, `touchfar`, `detach`, `addattach`, `remattach`, `addoutfit`, `remoutfit`, `acceptpermission`, `denypermission`, `showinv`, `share`, `share_sec`, `shownames`, `shownames_sec`, `shownametags`, `shownearby`, `showminimap`, `camdrawmax`, `camdrawalphamax`, `permissive`.
- Without an effect: `fly`, `temprun`, `alwaysrun`, `camzoommax`, `camzoommin`, `setcam_fovmin`, `setcam_fovmax`, `camdistmax`, `setcam_avdistmax`, `camdistmin`, `setcam_avdistmin`, `camdrawmin`, `camdrawalphamin`, `camdrawcolor`, `camunlock`, `setcam_unlock`, `camavdist`, `camtextures`, `setcam_textures`, `sendgesture`, `standtp`, `viewnote`, `viewscript`, `viewtexture`, `edit`, `editobj`, `editworld`, `editattach`, `rez`, `defaultwear`, `unsharedwear`, `unsharedunwear`, `sharedwear`, `sharedunwear`, `detachthis`, `detachallthis`, `attachthis`, `attachallthis`, `detachthis_except`, `detachallthis_except`, `attachthis_except`, `attachallthis_except`, `showworldmap`, `showloc`, `showhovertextall`, `showhovertext`, `showhovertexthud`, `showhovertextworld`, `setdebug`, `setenv`, `allowidle`.

A restriction of the second list SHALL be kept, lifted, cleared and reported like any other and SHALL change nothing else about the bot: in particular the message log and the `status` command SHALL show what they show without it. A restriction whose behaviour is in neither list, `notify` among them, is not supported (see `rlv-commands`, "Commands that are not supported") and SHALL NOT be kept. The bot SHALL keep at most 1024 restrictions in all; one that would be the 1025th SHALL NOT be kept, and the command SHALL count as refused.

#### Scenario: Set and lifted
- **WHEN** an attachment says `@sendim=n` to its owner and later `@sendim=y`
- **THEN** the bot keeps `sendim` for that attachment after the first message and keeps nothing for it after the second

#### Scenario: Add and rem
- **WHEN** an object the avatar owns says `@sendim:<uuid>=add` and later `@sendim:<uuid>=rem` to its owner
- **THEN** the exception is kept after the first message and gone after the second

#### Scenario: Two holders
- **WHEN** a collar and a cuff, both attached, have each said `@sendchat=n` to their owner, and the collar says `@sendchat=y`
- **THEN** `sendchat` is still kept for the cuff, and `rslbot ctl say hello` is refused

#### Scenario: Set twice
- **WHEN** an attachment says `@unsit=n` to its owner twice and then `@unsit=y` once
- **THEN** the bot keeps no `unsit` for it

#### Scenario: Letter case
- **WHEN** an attachment says `@Detach:Chest=N` to its owner and later `@detach:chest=y`
- **THEN** the restriction is kept with the text `detach:Chest` after the first message and gone after the second

#### Scenario: Kept without an effect
- **WHEN** an attachment says `@showloc=n,sendgesture=n` to its owner
- **THEN** both are kept and listed by `rlv status` as having no effect, `status` still prints the region, local chat is still recorded, and the operator log does not call either command unsupported

#### Scenario: Unknown behaviour
- **WHEN** an attachment says `@frobnicate=n` to its owner
- **THEN** nothing is kept and the operator log notes `frobnicate=n` as not supported

### Requirement: Clearing a holder's restrictions
`@clear` SHALL lift every restriction its sender holds. `@clear=<text>` SHALL lift those restrictions of its sender whose text contains `<text>`, compared without regard to letter case; an empty `<text>` lifts all of them. Either SHALL count as carried out also when nothing was lifted. Neither SHALL lift a restriction of another holder.

#### Scenario: Clear all
- **WHEN** a collar holds `detach`, `sendim` and `tplure:<uuid>` and says `@clear` to its owner
- **THEN** the bot keeps nothing for the collar

#### Scenario: Clear by text
- **WHEN** an object holds `tploc`, `tplure`, `tplure:<uuid>` and `sittp` and says `@clear=tpl` to its owner
- **THEN** it holds `sittp` only

#### Scenario: Only exceptions
- **WHEN** the same object holds `tplure` and `tplure:<uuid>` and says `@clear=tplure:` to its owner
- **THEN** it holds `tplure`

#### Scenario: Another holder's restrictions stay
- **WHEN** a collar and a cuff each hold `unsit` and the cuff says `@clear` to its owner
- **THEN** the collar still holds `unsit`

### Requirement: How long restrictions are kept
The restrictions of an object SHALL be dropped, all at once and without a command:

- when the simulator reports that the object is gone, which includes an attachment that is detached;
- when the avatar leaves the region and the object is not attached to the avatar at that moment, as an attachment or as a part of one;
- when the session is lost and when the bot logs out.

An attachment keeps its UUID through a teleport, so its restrictions SHALL stay kept from region to region. The restrictions of an object the simulator has not described to the bot SHALL be kept until one of the last two cases applies.

The restrictions of the operator SHALL be kept until they are lifted or cleared with `rlv cmd`, until `rlv reset`, or until the bot process ends, across session losses and logins.

All of this SHALL hold in every RLV mode, also while RLV is off. Nothing SHALL be saved: a restarted bot keeps no restriction.

#### Scenario: Attachment detached
- **WHEN** a collar holds `sendchat` and is detached from the avatar
- **THEN** the bot keeps nothing for the collar, and `rslbot ctl say hello` is carried out

#### Scenario: Rezzed object left behind
- **WHEN** a cage rezzed in the region holds `tplure` and `sittp`, and the avatar arrives in another region
- **THEN** the bot keeps nothing for the cage

#### Scenario: Attachment through a teleport
- **WHEN** a collar holds `sendim` and the avatar is teleported to another region
- **THEN** `sendim` is still kept for the collar after the arrival

#### Scenario: Part of an attachment
- **WHEN** a script in a child prim of an attached collar has said `@sendim=n` to its owner and the avatar is teleported to another region
- **THEN** `sendim` is still kept for that prim after the arrival

#### Scenario: Session lost
- **WHEN** a collar holds `unsit`, the operator has set `tploc` with `rlv cmd`, the avatar is kicked and the bot has logged in again
- **THEN** the bot keeps `tploc` for the operator and nothing for the collar's old UUID

#### Scenario: Gone while RLV is off
- **WHEN** a cage holds `sittp`, `rslbot ctl rlv mode off` is run, the cage is deleted, and `rslbot ctl rlv mode on` is run
- **THEN** the bot keeps nothing for the cage

#### Scenario: Not saved
- **WHEN** the operator has set `tploc` with `rlv cmd` and the bot is stopped and started again
- **THEN** the bot keeps no restriction

### Requirement: When restrictions are in force
A restriction the bot keeps is in force while RLV is on or in override (see `rlv-commands`, "RLV mode"), with the one exemption "Override exempts one command" gives. While RLV is off no restriction SHALL be in force: every command and every action of the bot SHALL be carried out as it is without this capability, and what is kept SHALL be in force again, as it then is, as soon as RLV is switched on, without any object sending it again.

Where a requirement below names a restriction with exceptions, the restriction SHALL be in force against a target (an avatar, an object or a channel) when a holder holds it without an option and no exception that counts names the target. An exception is the same behaviour with the target as its option. An exception SHALL count against a holder's restriction when any holder holds it; against a restriction whose behaviour ends in `_sec`, and against every restriction while a `permissive` restriction is in force, it SHALL count only when that same holder holds it. A restriction ending in `_sec` SHALL otherwise do what the restriction without that ending does, and its exceptions are those of the behaviour without the ending. An option that is to be a UUID, a channel number, a distance or a name and cannot be read as one SHALL leave the restriction kept and without an effect.

#### Scenario: Off lifts nothing and applies nothing
- **WHEN** a collar holds `sendchat`, `rslbot ctl rlv mode off` is run, and `rslbot ctl say hello` is run
- **THEN** the avatar says `hello`, and `rlv status` still lists `sendchat` for the collar

#### Scenario: Back on
- **WHEN** `rslbot ctl rlv mode on` is then run and `rslbot ctl say hello` is run again
- **THEN** the command is refused, naming `sendchat` and the collar

#### Scenario: Exception from another holder
- **WHEN** a collar holds `sendim`, a relay holds `sendim:<jane>`, and `rslbot ctl im <jane> hello` is run
- **THEN** the message is sent

#### Scenario: Secure restriction
- **WHEN** a collar holds `sendim_sec`, a relay holds `sendim:<jane>`, and `rslbot ctl im <jane> hello` is run
- **THEN** the command is refused; once the collar itself holds `sendim:<jane>`, the same command is carried out

#### Scenario: Permissive
- **WHEN** a collar holds `sendim` and `permissive`, a relay holds `sendim:<jane>`, and `rslbot ctl im <jane> hello` is run
- **THEN** the command is refused

### Requirement: Operator commands under restrictions
While a restriction is in force that the requirements below say refuses a control-socket command, that command SHALL be answered with an error and SHALL send nothing, move nothing and change neither the placement mode nor the held placement. The error SHALL name the restriction by its text, name one holder of it, as the object's name and UUID or as the operator, and say that `rslbot ctl rlv mode override` lets one command through. The restrictions SHALL be looked at when the command acts: for a command that first has to find an avatar or an inventory item, once that is found. A command that is refused for another reason before that SHALL be answered with that reason. The commands `status`, `perms`, `rlv`, `anim`, `sound`, `sendtp`, `persist`, `home` and `shutdown` SHALL NOT be refused by any restriction; what `persist` and `home` set in motion is held to restrictions as `presence-reconciler` says, where the persist override setting (see `rlv-commands`, "Persist override setting") can take the bot's own teleports and sits out of them.

#### Scenario: Refused command
- **WHEN** an attached collar named `Collar` holds `unsit`, the avatar sits on a chair, and `rslbot ctl stand` is run
- **THEN** the avatar stays seated, the placement mode does not change, and the command exits with status 1 with a text that names `unsit`, `Collar` with its UUID, and `rlv mode override`

#### Scenario: Restriction of the operator
- **WHEN** `rslbot ctl rlv cmd @tploc=n` has been carried out and `rslbot ctl tp 128 128 25 Home` is run
- **THEN** the command exits with status 1 naming `tploc` and the operator as its holder

#### Scenario: Other reasons come first
- **WHEN** a collar holds `sendim` and `rslbot ctl im "Nobody Here" hello` is run for a name the grid does not know
- **THEN** the command exits with status 1 saying the avatar was not found

#### Scenario: Never refused
- **WHEN** a collar holds `sendchat`, `sendim`, `unsit`, `tploc` and `showinv`, and `rslbot ctl status` and `rslbot ctl persist cur cur` are run
- **THEN** both are carried out

### Requirement: Chat the avatar sends
Restrictions SHALL apply to the `say`, `shout` and `whisper` commands (see `message-send`) after the message has been read as the chat bar reads it, in this order:

1. On channel 0, the volume: while `chatwhisper` is in force a whisper SHALL be said at normal volume; while `chatshout` is in force a shout SHALL be said at normal volume; then, while `chatnormal` is in force, what is to be said at normal volume or shouted SHALL be whispered. The text SHALL NOT be changed.
2. On channel 0, redirection. An emote is a text that starts with `/me ` or `/me'`. While a holder holds `rediremote:<channel>`, an emote SHALL be said on every channel so named and not on channel 0; while a holder holds `redirchat:<channel>`, a text that is no emote SHALL be. A named channel on which step 4 would not let the avatar chat SHALL be left out; when every named channel is left out, the command SHALL be refused.
3. On channel 0, for what was not redirected, `sendchat`: a text that does not start with `/` SHALL be refused. An emote, and any other text that starts with `/`, SHALL be refused when it contains one of the characters `(`, `)`, `"`, `-`, `*`, `=`, `_` and `^`; otherwise it SHALL be said cut off before its first `.` and then to its first 30 characters for an emote and its first 15 characters for other text. While an `emote` restriction is in force an emote SHALL NOT be cut off.
4. On any other channel: the command SHALL be refused while `sendchannel` is in force against that channel, with `sendchannel:<channel>` as its exceptions, and while a holder holds `sendchannel_except:<channel>` for it.

A command that is carried out with another volume, on other channels or with a shortened text SHALL be answered with success, and its answer and the operator log SHALL say what was changed and name the restriction. What the bot says by itself for RLV (the replies to queries) SHALL NOT be held to any of these.

#### Scenario: Chat refused
- **WHEN** a collar holds `sendchat` and `rslbot ctl say hello there` is run
- **THEN** nothing is said and the command exits with status 1 naming `sendchat`

#### Scenario: Emote goes through, shortened
- **WHEN** a collar holds `sendchat` and `rslbot ctl say /me nods slowly. Then she speaks at length` is run
- **THEN** the avatar says `/me nods slowly` on channel 0, and the answer says the text was shortened because of `sendchat`

#### Scenario: Emote with special signs
- **WHEN** a collar holds `sendchat` and `rslbot ctl say /me says "hello"` is run
- **THEN** nothing is said and the command exits with status 1

#### Scenario: Emote exception
- **WHEN** a collar holds `sendchat` and `emote`, and `rslbot ctl say /me walks all the way across the room and sits down` is run
- **THEN** the avatar says the whole text on channel 0

#### Scenario: Shout becomes normal
- **WHEN** a collar holds `chatshout` and `rslbot ctl shout over here` is run
- **THEN** the avatar says `over here` on channel 0 at normal volume, and the answer names `chatshout`

#### Scenario: Everything whispered
- **WHEN** a collar holds `chatnormal` and `rslbot ctl say hello` is run
- **THEN** the avatar whispers `hello` on channel 0

#### Scenario: Redirected chat
- **WHEN** a gag holds `redirchat:5` and `sendchat`, and `rslbot ctl say hello` is run
- **THEN** the avatar says `hello` on channel 5 and nothing on channel 0, and the command exits with status 0

#### Scenario: Private channel refused
- **WHEN** a collar holds `sendchannel` and `sendchannel:7`, and `rslbot ctl say /8 open` and `rslbot ctl say /7 open` are run
- **THEN** the first is refused naming `sendchannel`, and the second says `open` on channel 7

#### Scenario: Replies still go out
- **WHEN** a collar holds `sendchannel` and says `@versionnum=5` to its owner
- **THEN** the avatar says `10000` on channel 5

### Requirement: Instant messages the avatar sends
The `im` command (see `message-send`) SHALL be refused:

- while `sendim` is in force against the recipient, with `sendim:<uuid>` as its exceptions;
- while a holder holds `sendimto:<uuid>` with the recipient's UUID;
- when the bot has no conversation with the recipient, while `startim` is in force against the recipient, with `startim:<uuid>` as its exceptions, or a holder holds `startimto:<uuid>` with the recipient's UUID. The bot has a conversation with an avatar that has sent it an instant message since the last login, or to whom it has sent one since then.

Nothing SHALL be sent to the recipient in place of a refused message. An option of these restrictions that names a group SHALL have no effect.

#### Scenario: No instant messages
- **WHEN** a collar holds `sendim` and `rslbot ctl im "Jane Doe" hello` is run
- **THEN** Jane Doe receives nothing and the command exits with status 1 naming `sendim`

#### Scenario: One avatar barred
- **WHEN** a collar holds `sendimto:<jane>`, and `rslbot ctl im "Jane Doe" hello` and `rslbot ctl im "John Roe" hello` are run
- **THEN** the first is refused and the second is sent

#### Scenario: No new conversations
- **WHEN** a collar holds `startim`, Jane Doe has sent the bot an instant message since the login and John Roe has not, and `rslbot ctl im "Jane Doe" hi` and `rslbot ctl im "John Roe" hi` are run
- **THEN** the first is sent and the second is refused naming `startim`

### Requirement: Instant messages the avatar receives
An instant message of kind `im` that an avatar sends the avatar (see `message-log`, "Read instant messages") SHALL be blocked when it arrives while `recvim` is in force against the sender, with `recvim:<uuid>` as its exceptions, or while a holder holds `recvimfrom:<uuid>` with the sender's UUID. An option of these restrictions that names a group SHALL have no effect. Instant messages from objects and from the grid SHALL NOT be blocked.

For a blocked message the bot SHALL:

- record it with the sender's names as usual and with the text `(blocked by RLV: <restriction>)` in place of the text it had, where `<restriction>` is the text of the restriction that blocked it; the text that was sent SHALL NOT appear in the message log, on standard error, in a log file or at the XMPP owners;
- send the sender, as an autoresponse in the same way as an autoreply (see `im-autoreply`, "How an autoreply is sent"), the text `The Resident you messaged is currently prevented from reading your instant messages at the moment, please try again later.`, which is what RLV viewers send. This reply SHALL be sent for every blocked message, whether autoreply is on or off and whatever pause the sender is in, and SHALL NOT be held to `sendim` or `sendimto`. It SHALL NOT be sent for a message stored while the avatar was offline. It SHALL be recorded as an autoreply is, as kind `im_auto`;
- send no autoreply for that message and leave the sender's pause as it was.

#### Scenario: Instant messages blocked
- **WHEN** a collar holds `recvim` and Jane Doe sends the avatar `are you there?`
- **THEN** Jane Doe receives the RLV viewers' autoresponse, and the message log records an `im` from Jane Doe with the text `(blocked by RLV: recvim)` followed by an `im_auto` to her

#### Scenario: Exception
- **WHEN** a collar holds `recvim` and `recvim:<jane>`, and Jane Doe sends the avatar `hi`
- **THEN** the message is recorded with the text `hi` and no RLV reply is sent

#### Scenario: One sender blocked
- **WHEN** a collar holds `recvimfrom:<jane>`, and Jane Doe and John Roe each send the avatar `hi`
- **THEN** Jane Doe's message is blocked and answered with the RLV reply, and John Roe's is recorded as sent

#### Scenario: Blocked while autoreply is on
- **WHEN** autoreply is on, a collar holds `recvim`, and Jane Doe, who is not in her pause, sends the avatar `hi`
- **THEN** Jane Doe receives the RLV reply and not the autoreply, and a message she sends after the collar has lifted `recvim` is answered with the autoreply

#### Scenario: RLV off
- **WHEN** a collar holds `recvim`, RLV is switched off, and Jane Doe sends the avatar `hi`
- **THEN** the message is recorded with the text `hi` and no RLV reply is sent

#### Scenario: Object messages are not blocked
- **WHEN** a collar holds `recvim` and a scripted object sends the avatar an instant message
- **THEN** it is recorded with its text and no reply is sent

### Requirement: Sitting and standing
While the avatar sits, on an object or on the ground, and `unsit` is in force, the bot SHALL NOT make the avatar leave its seat: `stand` (and `unsit`) SHALL be refused, `sit` SHALL be refused, since it leaves the seat for another, and every teleport SHALL be refused, as "Teleports and teleport offers" says. While `sit` is in force, `sit <uuid>` and `sit ground` SHALL be refused. While `interact` is in force, `sit <uuid>` SHALL be refused. While `sittp` is in force, `sit <uuid>` SHALL be refused when the object is farther from the avatar than the smallest distance its holders give, a `sittp` without a readable distance giving 1.5 metres. An object the bot does not know SHALL be looked for first (see "Objects the bot does not know"); one whose place is not known after that SHALL count as too far.

#### Scenario: Cannot stand
- **WHEN** a chair's script holds `unsit` while the avatar sits on the chair, and `rslbot ctl stand` is run
- **THEN** the avatar stays seated and the command exits with status 1 naming `unsit`

#### Scenario: Unsit while standing
- **WHEN** a collar holds `unsit`, the avatar stands, and `rslbot ctl sit <chair>` is run
- **THEN** the avatar sits on the chair

#### Scenario: No changing seats
- **WHEN** a collar holds `unsit`, the avatar sits on a chair, and `rslbot ctl sit <bench>` is run
- **THEN** the avatar stays on the chair and the command is refused naming `unsit`

#### Scenario: Cannot sit
- **WHEN** a collar holds `sit`, and `rslbot ctl sit <chair>` and `rslbot ctl sit ground` are run
- **THEN** both are refused naming `sit`

#### Scenario: Sit from afar
- **WHEN** a cage holds `sittp`, and `rslbot ctl sit <uuid>` is run once for a chair 10 metres from the avatar and once for a stool 1 metre from it
- **THEN** the first is refused naming `sittp` and the avatar sits on the stool

#### Scenario: Smallest distance
- **WHEN** one object holds `sittp:5` and another `sittp:3`, and `rslbot ctl sit <uuid>` names a chair 4 metres from the avatar
- **THEN** the command is refused

#### Scenario: Object of unknown place
- **WHEN** a cage holds `sittp` and `rslbot ctl sit <uuid>` names an object the simulator does not describe to the bot within the time it is looked for
- **THEN** the command is refused, saying that the bot does not know how far the object is

### Requirement: Objects the bot does not know
Some restrictions are applied to an object by how far it is from the avatar or by what it is: `sittp`, and the rows of "Touching". The bot knows that only of objects the simulator has described to it, and without `scan_distance` it has few described (see `avatar-commands`, "Object scan"). When such a restriction is in force and has to be applied to an object the bot does not know, the bot SHALL look for the object before it decides: it SHALL start the object scan if none has started in the region, and SHALL give the object until 10 seconds after the start of that scan to be described.

- A `sit <uuid>` and a `touch <uuid>` command SHALL wait for it. The command SHALL be carried out or refused when the object has been described, by what is known of it and by the restrictions that are in force then, and SHALL be answered as it is without the wait. When the time passes without the object being described, a `sit` SHALL be refused as for an object that is too far, saying that the bot does not know how far the object is, and a `touch` as `avatar-commands` says for an unknown object. Once the scan has had its 10 seconds, an object the bot does not know SHALL be decided at once.
- A forced `@sit` SHALL wait in the same way, whether it is carried out as a `sit` command or, while the RLV persist setting is `follow`, through a persist. Nothing SHALL be persisted and the placement mode SHALL NOT change before it is carried out; a forced `@sit` that is refused after the wait SHALL change nothing. For `rlv cmd` a forced `@sit` that waits counts as begun: its line is `ok`, and what becomes of it is in the operator log.
- A sit of the bot's own on the seat it holds SHALL start the scan and stay held back until the seat is described (see `presence-reconciler`, "Steps that RLV restrictions forbid are held back"); it has no time limit.

An object that is described without a place the bot can read SHALL count as too far. A command that waits SHALL be answered with an error when the session is lost or the avatar leaves the region first. The bot SHALL NOT look for an object while no restriction that is in force needs it: without `sittp` a `sit` is carried out at once, as it is without this capability, and an exempt command (see "Override exempts one command") never waits for a restriction's sake.

#### Scenario: Sit that waits for its seat
- **WHEN** `scan_distance` is not configured, a collar holds `sittp:20`, and `rslbot ctl sit <uuid>` names a chair 3 metres from the avatar that the simulator has only mentioned
- **THEN** the bot scans, and once the chair is described the avatar is seated on it and the command exits with status 0

#### Scenario: Seat that turns out to be too far
- **WHEN** a collar holds `sittp` and `rslbot ctl sit <uuid>` names a chair 10 metres from the avatar that the simulator has only mentioned
- **THEN** once the chair is described the command exits with status 1 naming `sittp` and how far the chair is, and the avatar does not sit

#### Scenario: Seat that is never described
- **WHEN** a collar holds `sittp` and `rslbot ctl sit <uuid>` names an object that does not exist
- **THEN** the command exits with status 1 within 11 seconds, naming `sittp` and saying that the bot does not know how far the object is

#### Scenario: After the scan has had its time
- **WHEN** the same command is run again a minute later
- **THEN** it is refused at once

#### Scenario: No restriction, no wait
- **WHEN** no `sittp` is in force and `rslbot ctl sit <uuid>` names an object the bot does not know
- **THEN** the sit is handed to the simulator at once and no scan is started

#### Scenario: Touch under a restriction
- **WHEN** a collar holds `touchattach` and `rslbot ctl touch <uuid>` names a door rezzed in the region that the simulator has only mentioned
- **THEN** the bot scans, and once the door is described it is touched

#### Scenario: Forced sit that waits
- **WHEN** the RLV persist setting is `drop`, a collar holds `sittp:20`, and a bench the avatar owns says `@sit:<bench>=force` to its owner while the bot does not know the bench, which is 3 metres from the avatar
- **THEN** the bot scans, and once the bench is described the avatar is seated on it and the bot is in manual mode

#### Scenario: Followed sit that waits
- **WHEN** the same happens while the RLV persist setting is `follow`
- **THEN** the held placement stays what it was until the bench is described, and the bench then becomes the held seat

#### Scenario: Followed sit that is refused after the wait
- **WHEN** the RLV persist setting is `follow`, a collar holds `sittp`, and a bench 10 metres from the avatar that the bot does not know says `@sit:<bench>=force` to its owner
- **THEN** once the bench is described the operator log says the command was refused because of `sittp`, and the placement mode and the held placement are what they were

#### Scenario: By hand
- **WHEN** a collar holds `sittp:20` and `rslbot ctl rlv cmd @sit:<uuid>=force` names a chair the bot does not know
- **THEN** the command prints `sit:<uuid>=force: ok` without waiting for the chair to be described

#### Scenario: Region left while waiting
- **WHEN** a `sit` waits for its object to be described and the avatar is teleported to another region
- **THEN** the command exits with status 1

### Requirement: Teleports and teleport offers
While `tploc` is in force, `tp` SHALL be refused. While `tplocal` is in force, a `tp` to the region the avatar is in SHALL be refused, unless every holder's `tplocal` gives a distance and the destination is within the smallest of them from the avatar. While `tplm` is in force, the `tplm` command (see `avatar-commands`, "Teleport to a landmark") SHALL be refused; `tplm` SHALL NOT refuse a `tp`, and neither `tploc` nor `tplocal` SHALL refuse a `tplm`. While the avatar sits and `unsit` is in force, `tp`, `tplm` and `accept tp` (and `accepttp`) SHALL be refused.

While `tplure` is in force against an avatar, with `tplure:<uuid>` as its exceptions, a teleport offer from that avatar SHALL NOT be accepted, by command, by the auto-accept rules, after a `requesttp` or for `accepttp`: `accept tp` naming a remembered offer of that avatar SHALL be refused, and an offer that arrives SHALL be dropped: it SHALL NOT be kept for the operator, and the operator log SHALL say who offered and which restriction dropped it. The bot SHALL send the offering avatar nothing. `requesttp` and `sendtp` SHALL NOT be refused by any restriction.

While `tprequest` is in force against an avatar, with `tprequest:<uuid>` as its exceptions, a request of that avatar to be teleported to the bot's avatar SHALL be dropped: the operator log SHALL say so, and `accepttprequest` SHALL NOT answer it.

#### Scenario: No teleport by coordinates
- **WHEN** a collar holds `tploc` and `rslbot ctl tp 128 128 25 Home` is run
- **THEN** the avatar stays and the command exits with status 1 naming `tploc`

#### Scenario: No local teleport
- **WHEN** a cage holds `tplocal` and `rslbot ctl tp 200 200 25` is run without a region
- **THEN** the command is refused naming `tplocal`; a `tp` that names another region is carried out

#### Scenario: Local teleport within the distance
- **WHEN** a cage holds `tplocal:10`, the avatar is at 100, 100, 25, and `rslbot ctl tp 104 103 25` is run
- **THEN** the avatar is teleported

#### Scenario: Seated and held
- **WHEN** a chair holds `unsit`, the avatar sits on it, and `rslbot ctl tp 128 128 25 Home` is run
- **THEN** the command is refused naming `unsit`

#### Scenario: No teleport to a landmark
- **WHEN** a collar holds `tplm` and `rslbot ctl tplm "Landmarks/Club entrance"` is run
- **THEN** the avatar stays, no teleport is requested, and the command exits with status 1 naming `tplm`

#### Scenario: Landmarks and coordinates are held apart
- **WHEN** a collar holds `tploc` and `tplocal`, and `rslbot ctl tplm "Landmarks/Club entrance"` is run
- **THEN** the avatar is teleported to the landmark; and while a collar holds `tplm` only, `rslbot ctl tp 128 128 25 Home` is carried out

#### Scenario: Seated and held, by landmark
- **WHEN** a chair holds `unsit`, the avatar sits on it, and `rslbot ctl tplm "Landmarks/Club entrance"` is run
- **THEN** the command is refused naming `unsit`

#### Scenario: Landmark that is not found
- **WHEN** a collar holds `tplm` and `rslbot ctl tplm Landmarks/Nowhere` names no item
- **THEN** the command exits with status 1 saying which part of the path was not found

#### Scenario: Offer dropped
- **WHEN** a collar holds `tplure` and Jane Doe offers the bot a teleport
- **THEN** the avatar stays, `rslbot ctl accept tp` says no teleport offer waits, and the operator log names Jane Doe and `tplure`

#### Scenario: Offer from an excepted avatar
- **WHEN** a collar holds `tplure` and `tplure:<jane>`, and Jane Doe offers the bot a teleport
- **THEN** the offer is decided as it is without `tplure`

#### Scenario: Offer that waited
- **WHEN** Jane Doe's offer waits for the operator, a collar then sets `tplure`, and `rslbot ctl accept tp` is run
- **THEN** the command is refused naming `tplure`, and the offer still waits

#### Scenario: Asked for, and dropped
- **WHEN** a collar holds `tplure`, `rslbot ctl requesttp "Jane Doe"` is run, and Jane Doe offers a teleport
- **THEN** the request is sent, and the offer is dropped

### Requirement: Touching
The `touch <uuid>` command (see `avatar-commands`) SHALL be refused as this table says. A HUD is an attachment of the bot's avatar on one of the points of the heads-up display; an attachment is any other object attached to an avatar; every other object is in-world. An object is taken with the linkset it is part of: a restriction or exception that names the root or the touched prim applies.

| In force | Refused |
|---|---|
| `interact` | every touch |
| `touchall` | every touch but that of a HUD |
| `touchworld`, with `touchworld:<uuid>` as its exceptions | a touch of an in-world object |
| `touchthis:<uuid>` | a touch of that object |
| `touchattach` | a touch of an attachment |
| `touchattachself` | a touch of an attachment of the bot's avatar |
| `touchattachother` | a touch of another avatar's attachment |
| `touchattachother:<uuid>` | a touch of an attachment of that avatar |
| `touchhud` | a touch of a HUD |
| `touchhud:<uuid>` | a touch of that HUD |
| `fartouch` or `touchfar`, with or without a distance | a touch of an object farther from the avatar than the smallest distance given, 1.5 metres where none is given; an object on the bot's avatar counts as at no distance, and one whose place the bot does not know as too far |

An object that holds `touchme`, or a part of which holds it, SHALL be touchable whatever the rows of this table other than `interact` say. While a row of this table is in force, an object the bot does not know SHALL be looked for before any row is applied to it (see "Objects the bot does not know"), and the rows SHALL be applied to what it then is; one that is not described in that time SHALL be refused as a `touch` of an unknown object is (see `avatar-commands`, "Touch command").

#### Scenario: Nothing in-world
- **WHEN** a collar holds `touchworld` and `rslbot ctl touch <uuid>` names a door rezzed in the region
- **THEN** the door's script sees no touch and the command exits with status 1 naming `touchworld`

#### Scenario: Excepted object
- **WHEN** a collar holds `touchworld` and `touchworld:<door>`, and `rslbot ctl touch <door>` is run
- **THEN** the door is touched

#### Scenario: Touch me
- **WHEN** a collar holds `touchall`, a lever rezzed in the region holds `touchme`, and `rslbot ctl touch <lever>` is run
- **THEN** the lever is touched

#### Scenario: Own attachment
- **WHEN** a cuff holds `touchattachself` and `rslbot ctl touch <uuid>` names the collar the avatar wears
- **THEN** the command is refused naming `touchattachself`

#### Scenario: HUD under touchall
- **WHEN** a collar holds `touchall` and `rslbot ctl touch <uuid>` names an object attached to `HUD Center`
- **THEN** the object is touched

#### Scenario: Too far
- **WHEN** a cuff holds `fartouch` and `rslbot ctl touch <uuid>` names a button 6 metres from the avatar
- **THEN** the command is refused naming `fartouch`

#### Scenario: Interact
- **WHEN** a cage holds `interact`, and `rslbot ctl touch <lever>` and `rslbot ctl sit <chair>` are run for a lever that holds `touchme`
- **THEN** both are refused naming `interact`

### Requirement: Attachments and clothing
The `attach`, `wear` and `detach` commands (and `unwear`; see `avatar-outfit`) SHALL be held to these restrictions. An attachment point is named as `rlv-commands` ("Force commands") names one, and a kind of clothing or of body part as `avatar-outfit` names one.

| In force | Effect |
|---|---|
| `detach` without an option, held by an object attached to the avatar or by a part of one | that attachment cannot be detached |
| `detach:<point>` | nothing attached to that point can be detached, and nothing can be attached to it |
| `remattach` | no attachment can be detached |
| `remattach:<point>` | nothing attached to that point can be detached |
| `addattach` | nothing can be attached |
| `addattach:<point>` | nothing can be attached to that point |
| `addoutfit` | no clothing and no body part can be put on |
| `addoutfit:<kind>` | none of that kind can be put on |
| `remoutfit` | no clothing can be taken off, and no body part replaced |
| `remoutfit:<kind>` | none of that kind can be taken off or replaced |

A `detach` without an option whose holder is the operator, or an object that is not on the avatar, SHALL have no effect. An `attach`, or a `wear` of an object, SHALL be refused when nothing can be attached to the point the object would go to; when that point is not known before the simulator chooses it, the command SHALL be refused while any point is closed to attaching. A `wear` of clothing or of a body part SHALL be refused when its kind cannot be put on, and a `wear` of a body part also when its kind cannot be replaced. A `detach` of one attachment or of one piece of clothing SHALL be refused when that cannot be detached or taken off. A `detach` of an attachment point SHALL detach those attachments on the point that can be detached and leave the others; it SHALL be answered with an error that names the restriction and what stayed on when anything did, and SHALL send nothing when nothing on the point can be detached.

When the bot restores attachments after a login (see `avatar-outfit`, "Restoring attachments after a login"), it SHALL leave out every object that an `attach` of it would be refused for, and say so in the operator log. The bot SHALL NOT, for the sake of a restriction, put back an attachment that left the avatar, or take off one that came onto it.

#### Scenario: Locked attachment
- **WHEN** an attached collar holds `detach` and `rslbot ctl detach Objects/Collar` is run
- **THEN** the collar stays on and the command exits with status 1 naming `detach` and the collar

#### Scenario: Lock from a child prim
- **WHEN** a script in a child prim of the attached collar has said `@detach=n` to its owner and `rslbot ctl detach Objects/Collar` is run
- **THEN** the collar stays on

#### Scenario: Unlocked again
- **WHEN** the collar then says `@detach=y` to its owner and the command is run again
- **THEN** the collar is detached into the inventory

#### Scenario: Locked point
- **WHEN** a collar holds `detach:left hand`, `Watch` is attached to the left hand, and `rslbot ctl detach Objects/Watch` and `rslbot ctl attach Objects/Radio left hand` are run
- **THEN** both are refused naming `detach:left hand`

#### Scenario: Point with one locked attachment
- **WHEN** `Cuff` and `Watch` are attached to the left hand, `Cuff` holds `detach`, and `rslbot ctl detach left hand` is run
- **THEN** `Watch` is detached, `Cuff` stays on, and the command exits with status 1 naming `detach` and `Cuff`

#### Scenario: Nothing may be attached
- **WHEN** a collar holds `addattach` and `rslbot ctl attach Objects/Radio` is run
- **THEN** nothing is attached and the command is refused naming `addattach`

#### Scenario: Point not known beforehand
- **WHEN** a collar holds `addattach:chest`, the inventory records no attachment point for `Radio`, and `rslbot ctl attach Objects/Radio` is run without a body part
- **THEN** the command is refused, saying that the point is not known and naming `addattach:chest`; with `right hand` given, `Radio` is attached to the right hand

#### Scenario: Clothing held on
- **WHEN** a collar holds `remoutfit:shirt`, and `rslbot ctl unwear shirt` and `rslbot ctl unwear pants` are run
- **THEN** the first is refused naming `remoutfit:shirt` and the pants are taken off

#### Scenario: No new clothing
- **WHEN** a collar holds `addoutfit` and `rslbot ctl wear Clothing/Jacket` is run
- **THEN** the command is refused naming `addoutfit`

#### Scenario: Restoring after a login
- **WHEN** the operator has set `addattach:chest` with `rlv cmd`, the bot logs in again, and the Current Outfit folder lists `Badge` for the chest and `Watch` for the left hand, neither attached
- **THEN** `Watch` is attached, `Badge` is not, and the operator log says `Badge` was left out because of `addattach:chest`

### Requirement: Listing the inventory
While `showinv` is in force, the `inventory` command (see `inventory-list`) SHALL be refused. Naming an item by its path in another command SHALL NOT be refused for it.

#### Scenario: Inventory closed
- **WHEN** a collar holds `showinv`, and `rslbot ctl inventory Objects` and `rslbot ctl attach Objects/Radio` are run
- **THEN** the first is refused naming `showinv`, and `Radio` is attached

### Requirement: Acceptances that RLV switches on
While a holder holds `accepttp` without an option, the bot SHALL accept every teleport offer by itself, and while a holder holds `accepttp:<uuid>`, every offer of that avatar: as it accepts an offer under the auto-accept rules (see `permission-requests`, "Accepting a request"), whatever the rules and exceptions of `tp` are, and going to manual mode in the same way. `tplure` and a seated `unsit` come first, as "Teleports and teleport offers" says; an offer that a seated `unsit` keeps the bot from accepting SHALL wait for the operator.

While a holder holds `accepttprequest` without an option, the bot SHALL answer every request of an avatar to be teleported to the bot's avatar by sending that avatar a teleport offer, as `sendtp` does and without a message, and while a holder holds `accepttprequest:<uuid>`, every request of that avatar. `tprequest` comes first. The placement mode SHALL NOT change.

While `acceptpermission` is in force, the kinds `attach` and `controls` SHALL count as auto-accepted for every script permission request, whatever their rules and exceptions are: the bot SHALL accept by itself a request that asks for nothing but those two, and for a request that asks for another permission too the handler of the rules SHALL read them as granted (see `permission-requests`, "Script requests for several permissions"). While `denypermission` is in force, a script permission request that has the kind `attach` or `controls` SHALL NOT be accepted, by itself or with `accept`, and SHALL NOT be kept; `denypermission` comes before `acceptpermission`.

#### Scenario: Teleport offers accepted
- **WHEN** a collar holds `accepttp:<jane>`, the config has no `perms` table, and Jane Doe offers the bot a teleport
- **THEN** the bot's avatar arrives at the place Jane Doe offered, and the bot is in manual mode

#### Scenario: Accept from anyone
- **WHEN** a collar holds `accepttp` and John Roe offers the bot a teleport
- **THEN** the bot accepts it by itself

#### Scenario: Lure restriction comes first
- **WHEN** a collar holds `accepttp` and `tplure`, and John Roe offers the bot a teleport
- **THEN** the offer is dropped

#### Scenario: Teleport request answered
- **WHEN** a collar holds `accepttprequest` and Jane Doe asks to be teleported to the bot's avatar
- **THEN** Jane Doe receives a teleport offer from the bot's avatar, and the placement mode is what it was

#### Scenario: Teleport request dropped
- **WHEN** a collar holds `accepttprequest` and `tprequest`, and Jane Doe asks to be teleported to the bot's avatar
- **THEN** no offer is sent and the operator log says the request was dropped because of `tprequest`

#### Scenario: Permissions granted
- **WHEN** a collar holds `acceptpermission`, the config has no `perms` table, and a script asks for permission to attach its object and to take controls
- **THEN** the bot grants both

#### Scenario: Other kinds still follow the rules
- **WHEN** a collar holds `acceptpermission`, the rule for `anim` is an empty list, and a script asks for permission to take controls and to trigger animations
- **THEN** the request waits for the operator

#### Scenario: Other kinds from everyone
- **WHEN** a collar holds `acceptpermission`, the rule for `anim` is `all`, the rules for `attach` and `controls` are empty lists, and a script asks for permission to take controls and to trigger animations
- **THEN** the request is accepted, and with the rule for `anim` as an empty list it waits for the operator

### Requirement: Force commands under restrictions
An RLV force command (see `rlv-commands`, "Force commands"), from an object or from `rlv cmd`, SHALL be refused while one of these restrictions is in force, and the operator log SHALL name the restriction and a holder of it:

| Force command | Refused by |
|---|---|
| `@sit:<uuid>=force` | `sit`; `interact`; `sittp`, by its distance; `unsit` while the avatar sits |
| `@sitground=force` | `sit`; `unsit` while the avatar sits on an object |
| `@unsit=force` | `unsit` |
| `@tpto:...=force`, in either form | `tploc`; `unsit` while the avatar sits |
| `@detach` and `@remattach` with a point or a UUID, `@detachme=force` | for each attachment concerned, what keeps a `detach` of it from being carried out: the attachments that cannot be detached stay, and the command is refused when none can |
| `@remoutfit:<kind>=force` | `remoutfit`, `remoutfit:<kind>` |

For this, the restrictions that the sender of the force command itself holds SHALL NOT count: an object's own restrictions never stand in the way of its own force commands, and neither do the operator's restrictions in the way of `rlv cmd`. No other restriction SHALL refuse a force command. The check SHALL be made when the command is dealt with, or, for a forced `@sit` on an object the bot does not know, when that object has been looked for (see "Objects the bot does not know"). For as long as the object a followed `@sit` named is the held seat because of that command (see `rlv-commands`, "Forced movement and the held placement"), the restrictions its sender holds SHALL NOT count against the bot's steps towards that seat either.

#### Scenario: Another object's restriction
- **WHEN** a collar holds `unsit`, the avatar sits on a chair, and a bench the avatar owns says `@sit:<bench>=force` to its owner
- **THEN** the avatar stays on the chair and the operator log says the command was refused because of `unsit`, held by the collar

#### Scenario: The sender's own restriction
- **WHEN** a cage holds `sittp` and says `@sit:<uuid>=force` to its owner, naming a seat 20 metres from the avatar
- **THEN** the avatar is seated on that seat

#### Scenario: Release by the holder
- **WHEN** a chair holds `unsit`, the avatar sits on it, and the chair says `@unsit=force` to its owner
- **THEN** the avatar stands up

#### Scenario: Forced teleport inhibited
- **WHEN** a collar holds `tploc` and a teleporter the avatar owns says `@tpto:Home/128/100/25=force` to its owner
- **THEN** the avatar stays and the operator log names `tploc` and the collar

#### Scenario: Locked attachments stay
- **WHEN** `Cuff` and `Watch` are attached to the left hand, `Cuff` holds `detach`, and a relay says `@detach:left hand=force` to its owner
- **THEN** `Watch` is detached and `Cuff` stays on

#### Scenario: Operator's console
- **WHEN** the operator has set `unsit` with `rlv cmd`, the avatar sits, and `rslbot ctl stand` and then `rslbot ctl rlv cmd @unsit=force` are run
- **THEN** the first is refused naming `unsit` and the operator, and the second makes the avatar stand up

#### Scenario: Followed sit by the holder of sittp
- **WHEN** the RLV persist setting is `follow`, a cage holds `sittp` and says `@sit:<uuid>=force` to its owner, naming a seat 20 metres from the avatar
- **THEN** the seat becomes the held seat and the bot seats the avatar on it

### Requirement: Override exempts one command
While RLV is in override (see `rlv-commands`, "RLV mode"), the next control-socket command the bot receives other than `rlv`, `status`, `perms` and `shutdown` SHALL be the exempt command. For the exempt command no restriction SHALL be in force: it SHALL be carried out exactly as it would be with no restriction kept. RLV SHALL be `on` again at the moment the exempt command is taken up, before anything is known of its outcome and whatever its outcome is, also when it is refused for a reason that has nothing to do with RLV. A line the bot cannot read as a command SHALL NOT be the exempt command. A command the page of the web interface sent by itself (see `web-server`, "Requests the page makes by itself") SHALL NOT be the exempt command either, whatever command it is: it SHALL be carried out as while RLV is on and SHALL leave RLV in override.

The exemption SHALL cover everything that command does until it is answered, and in addition:

- for `requesttp`, the acceptance of the one offer that answers the request;
- for `persist` and `home`, the bot's steps towards the placement the command made the held one (see `presence-reconciler`), until the avatar is in that placement for the first time, or until the placement mode or the held placement is changed by anything else.

Override SHALL change nothing else. While RLV is in override, the commands objects send SHALL be read, kept and answered as while it is on; force commands SHALL be refused as "Force commands under restrictions" says; the acceptances and the drops of offers and requests SHALL be made as while it is on; the bot's own steps that do not belong to an exempt command SHALL be held back as while it is on; and `rlv cmd` SHALL be carried out as while it is on, SHALL NOT be the exempt command, and SHALL leave RLV in override.

#### Scenario: One command through
- **WHEN** a collar holds `unsit`, the avatar sits on a chair, and `rslbot ctl rlv mode override` and then `rslbot ctl stand` are run
- **THEN** the avatar stands up, and `rlv status` then prints `rlv: on`

#### Scenario: Only one
- **WHEN** the avatar is then seated on the chair again and `rslbot ctl stand` is run once more
- **THEN** the command is refused naming `unsit`

#### Scenario: Status does not use it up
- **WHEN** `rslbot ctl rlv mode override`, `rslbot ctl status` and `rslbot ctl rlv status` are run
- **THEN** the last prints `rlv: override`

#### Scenario: Used up by a command that fails
- **WHEN** `rslbot ctl rlv mode override` is run, and then `rslbot ctl sit <uuid>` naming no object in the region
- **THEN** the sit fails with the simulator's reason, and RLV is `on`

#### Scenario: Unrestricted command uses it up
- **WHEN** `rslbot ctl rlv mode override` and `rslbot ctl sendtp "Jane Doe"` are run
- **THEN** RLV is `on` after the second

#### Scenario: Force commands are not exempt
- **WHEN** a collar holds `unsit`, the avatar sits, `rslbot ctl rlv mode override` is run, and a bench the avatar owns says `@sit:<bench>=force` to its owner
- **THEN** the forced sit is refused because of `unsit`, and RLV is still in override

#### Scenario: rlv cmd is not exempt
- **WHEN** a collar holds `tploc`, and `rslbot ctl rlv mode override` and `rslbot ctl rlv cmd @tpto:Home/128/100/25=force` are run
- **THEN** the second is refused naming `tploc`, and `rlv status` prints `rlv: override`

#### Scenario: Offers are not exempt
- **WHEN** a collar holds `tplure`, `rslbot ctl rlv mode override` is run, and Jane Doe offers the bot a teleport
- **THEN** the offer is dropped, and RLV is still in override

#### Scenario: Requesting a teleport under override
- **WHEN** a collar holds `tplure`, and `rslbot ctl rlv mode override` and `rslbot ctl requesttp "Jane Doe"` are run, and Jane Doe then offers a teleport
- **THEN** the bot accepts that offer and goes; a second offer of hers is dropped

#### Scenario: Home under override
- **WHEN** the persist override setting is empty, the bot holds a chair in `Target`, the avatar is in `Home`, a collar holds `tploc` and `sittp`, and `rslbot ctl rlv mode override` and `rslbot ctl home` are run
- **THEN** the bot teleports the avatar to `Target` and seats it on the chair; when the avatar is unseated afterwards, the bot's next sit is held to `sittp`

#### Scenario: The page's own refresh does not use it up
- **WHEN** a collar holds `shownearby`, a page of the web interface shows its Local chat tab, `rslbot ctl rlv mode override` is run, and the page then refreshes its list of avatars by itself
- **THEN** that refresh is refused naming `shownearby`, and `rlv status` then still prints `rlv: override`

### Requirement: Status queries
While RLV is on or in override the bot SHALL answer `@getstatus[:<part>[;<separator>]]=<channel>` by saying, once and at normal volume on that channel, the restrictions its sender holds, and `@getstatusall` with the same option and param by saying the restrictions every holder holds, the operator included. The reply SHALL be, for each restriction in the order the holders first set one and each holder's in the order it set them, the separator followed by the restriction's text; a restriction two holders hold appears once for each. `<part>` SHALL leave out the restrictions whose text does not contain it, compared without regard to letter case. The separator SHALL be `/` when none is given or the one given is empty. The reply SHALL be sent as it is also when it is empty, and SHALL be cut off at 1023 bytes. The channel SHALL be as for the version queries (see `rlv-commands`, "Version queries"). Restrictions without an effect SHALL be part of the reply like the others.

#### Scenario: Own restrictions
- **WHEN** a collar holds `tploc`, `tplure`, `tplm` and `sittp`, a cuff holds `detach`, and the collar says `@getstatus=2222` to its owner
- **THEN** a script listening on channel 2222 hears the avatar say `/tploc/tplure/tplm/sittp`

#### Scenario: Part of a rule
- **WHEN** the same collar says `@getstatus:tpl=2222` to its owner
- **THEN** the avatar says `/tploc/tplure/tplm` on channel 2222

#### Scenario: Separator
- **WHEN** the same collar says `@getstatus:;#=2222` and then `@getstatus:;=2222` to its owner
- **THEN** the avatar says `#tploc#tplure#tplm#sittp` and then `/tploc/tplure/tplm/sittp` on channel 2222

#### Scenario: All holders
- **WHEN** the cuff says `@getstatusall=2222` to its owner
- **THEN** the avatar says `/tploc/tplure/tplm/sittp/detach` on channel 2222

#### Scenario: After a clear
- **WHEN** the collar says `@clear,getstatus=2222` to its owner
- **THEN** the reply on channel 2222 is empty

#### Scenario: By hand
- **WHEN** the operator has set `tploc` with `rlv cmd`, a collar holds `detach`, and `rslbot ctl rlv cmd @getstatus=5` is run
- **THEN** the command prints `getstatus=5: /tploc`

### Requirement: Reset command
`rlv reset` SHALL drop every restriction the bot keeps, of every object and of the operator. It SHALL work in every RLV mode and in every state of the bot, connected or not, and SHALL be answered with success and the text `rlv reset: <n> restrictions cleared`, `<n>` being how many were kept. It SHALL NOT change the RLV mode, the RLV persist setting, the placement mode or the held placement, SHALL NOT drop the RLV commands that are kept for later, and SHALL send nothing in-world: the objects are not told, and one that sets a restriction afterwards holds it. `rlv reset` with further arguments SHALL be answered with an error and change nothing.

#### Scenario: Everything cleared
- **WHEN** a collar holds `detach` and `sendim`, the operator has set `tploc`, and `rslbot ctl rlv reset` is run
- **THEN** it prints `rlv reset: 3 restrictions cleared`, exits with status 0, and `rlv status` prints `restrictions: none`

#### Scenario: While RLV is off
- **WHEN** a collar holds `unsit`, RLV is off, and `rslbot ctl rlv reset` and then `rslbot ctl rlv mode on` are run
- **THEN** RLV is on and the bot keeps no restriction

#### Scenario: Set again afterwards
- **WHEN** `rslbot ctl rlv reset` has been carried out and the collar then says `@detach=n` to its owner
- **THEN** the collar holds `detach`

#### Scenario: Bad arguments
- **WHEN** `rslbot ctl rlv reset all` is run
- **THEN** the command exits with status 1 and nothing is cleared

### Requirement: Avatars hidden from the scans
An avatar other than the bot's own SHALL be hidden while `shownames`, `shownames_sec` or `shownametags` is in force against it; the exceptions of `shownames` and of `shownametags` are avatars' UUIDs. In the listing of `scan avatars` (see `avatar-scan`) the UUID, the name and the display name of a hidden avatar SHALL be written as `?`, and its distance and position as they are without the restriction. The bot SHALL NOT ask the name service for a hidden avatar on account of a scan.

#### Scenario: Names hidden
- **WHEN** a collar holds `shownames`, Jane Doe stands 3.24 metres from the bot's avatar at 103.24, 100, 25, and `rslbot ctl scan avatars` is run
- **THEN** her line is `?`, `3.2`, `103,100,25`, `?` and `?`, separated by tabs, and the name service is not asked for her

#### Scenario: Name tags hidden
- **WHEN** a collar holds `shownametags` and `rslbot ctl scan avatars` is run in a region with two other avatars
- **THEN** it prints two lines, each with `?` as its first, fourth and fifth field

#### Scenario: Exception
- **WHEN** a collar holds `shownames` and `shownames:<jane>`, Jane Doe and John Roe are in the region, and `rslbot ctl scan avatars` is run
- **THEN** Jane Doe's line has her UUID, her name and her display name, and John Roe's has `?` in their place

#### Scenario: Exception of one restriction only
- **WHEN** a collar holds `shownames`, `shownametags` and `shownames:<jane>`
- **THEN** Jane Doe is hidden, by `shownametags`

#### Scenario: Secure restriction
- **WHEN** a collar holds `shownames_sec`, a relay holds `shownames:<jane>`, and `rslbot ctl scan avatars` is run
- **THEN** Jane Doe is hidden; once the collar itself holds `shownames:<jane>` she is shown

#### Scenario: Hidden avatars keep their order and their filter
- **WHEN** a collar holds `shownames`, avatars stand 8, 15 and 60 metres from the bot's avatar, and `rslbot ctl scan avatars chat` is run
- **THEN** it prints two lines with the distances `8.0` and `15.0`, in that order

#### Scenario: RLV off
- **WHEN** a collar holds `shownames`, `rslbot ctl rlv mode off` is run, and `rslbot ctl scan avatars` is run
- **THEN** every avatar is listed with its UUID and its names

### Requirement: Owners hidden from the object scan
In the listing of `scan objects` (see `area-scan`) the UUID and the name of an owner that is a hidden avatar SHALL be written as `?`; an object's own UUID, name and description, an owner that is a group, and the bot's own avatar as owner SHALL be written as they are without the restriction. While `shownames`, `shownames_sec` or `shownametags` is in force, a `scan objects` with `-o` SHALL be refused, whoever `-o` names. A `scan objects` with `--of` (see `area-scan`, "Prims of one object or avatar") SHALL be refused when `--of` names a hidden avatar, so that what an avatar wears does not tell where it is; with `--of` naming an object, the bot's own avatar or an avatar that is not hidden it SHALL be answered as without the restriction, apart from the owners.

#### Scenario: Owner hidden
- **WHEN** a collar holds `shownames`, Jane Doe's object `Bench` stands 3.24 metres from the avatar, and `rslbot ctl scan` is run
- **THEN** the bench's line is its UUID, `3.2`, its flags, `?`, `?`, `Bench` and its description

#### Scenario: Owner an exception names
- **WHEN** a collar holds `shownames` and `shownames:<jane>`, and `rslbot ctl scan` is run
- **THEN** Jane Doe's objects are listed with her UUID and her name, and John Roe's with `?` in their place

#### Scenario: The bot's own objects and a group's
- **WHEN** a collar holds `shownametags` and `rslbot ctl scan -a` is run near a sign deeded to a group
- **THEN** what the bot's avatar wears is listed with the avatar's own UUID and name as its owner, and the sign with the group's UUID and `(group)`

#### Scenario: Owner filter
- **WHEN** a collar holds `shownames` and `shownames:<jane>`, and `rslbot ctl scan -o "Jane Doe"` is run
- **THEN** the command exits with status 1 naming `shownames` and the collar, and the simulator is asked nothing

#### Scenario: What a hidden avatar wears
- **WHEN** a collar holds `shownames` and `shownames:<jane>`, and `rslbot ctl scan --of <uuid>` is run with John Roe's UUID while John Roe is in the region
- **THEN** the command exits with status 1 naming `shownames` and the collar, and lists nothing

#### Scenario: What an excepted avatar wears
- **WHEN** a collar holds `shownames` and `shownames:<jane>`, and `rslbot ctl scan --of <uuid>` is run with Jane Doe's UUID
- **THEN** what Jane Doe wears is listed, with her UUID and her name as its owner

#### Scenario: Parts of an object and of what the bot wears
- **WHEN** a collar holds `shownames`, and `rslbot ctl scan --of <uuid>` is run with the UUID of John Roe's vendor and then with the bot's own avatar's UUID
- **THEN** the vendor's child prims are listed with `?` as their owner and the owner's name, and what the bot's avatar wears with the avatar's own UUID and name

#### Scenario: Other filters
- **WHEN** a collar holds `shownames` and `rslbot ctl scan 20 -n bench -t` is run
- **THEN** it is answered as without the restriction, apart from the owners

### Requirement: The nearby list
While `shownearby` is in force, `scan avatars` SHALL be refused. `scan objects` SHALL NOT be refused or changed by `shownearby`.

#### Scenario: Scan avatars refused
- **WHEN** a collar holds `shownearby` and `rslbot ctl scan avatars chat` is run
- **THEN** the command exits with status 1 naming `shownearby`, the collar and `rlv mode override`, and lists nothing

#### Scenario: Objects still scanned
- **WHEN** a collar holds `shownearby` and `rslbot ctl scan` is run
- **THEN** the objects around the avatar are listed, with their owners

### Requirement: Positions under showminimap
While `showminimap` is in force, the position field of every line of `scan avatars` SHALL be written as `?`, for avatars that are hidden and for those that are not. The distances, the order of the lines and the distance filter SHALL be as without the restriction, and `scan objects` SHALL NOT be changed by it.

#### Scenario: No positions
- **WHEN** a collar holds `showminimap`, Jane Doe stands 3.24 metres from the bot's avatar, and `rslbot ctl scan avatars` is run
- **THEN** her line is her UUID, `3.2`, `?`, `Jane Doe` and her display name

#### Scenario: With hidden names
- **WHEN** a collar holds `showminimap` and `shownames` and `rslbot ctl scan avatars whisper` is run with one avatar 8 metres away
- **THEN** it prints one line: `?`, `8.0`, `?`, `?` and `?`

### Requirement: Vision limit
The vision limit SHALL be the smallest distance of the `camdrawmax` restrictions in force, in metres. There SHALL be no vision limit while no `camdrawmax` with a distance is in force, and none while a `camdrawalphamax` restriction is in force and the largest value so held is below 0.99, which leaves the avatar able to see through the fog. `camdrawmin` and the other camera restrictions SHALL NOT change it.

#### Scenario: Smallest of two
- **WHEN** a collar holds `camdrawmax:25` and a blindfold holds `camdrawmax:10`
- **THEN** the vision limit is 10 metres, and 25 metres once the blindfold has lifted its restriction

#### Scenario: Thin fog
- **WHEN** a blindfold holds `camdrawmax:10` and `camdrawalphamax:0.5`
- **THEN** there is no vision limit

#### Scenario: Thin and thick fog
- **WHEN** a blindfold holds `camdrawmax:10` and `camdrawalphamax:0.5`, and a hood holds `camdrawalphamax:1`
- **THEN** the vision limit is 10 metres

#### Scenario: No distance
- **WHEN** a collar holds `camdrawmax` without an option, or `camdrawmax:far`
- **THEN** the restriction is kept and there is no vision limit

### Requirement: Object scan within the vision limit
While there is a vision limit, a `scan objects` whose distance would be more than the limit SHALL be carried out as if its `<distance>` were the limit: it SHALL list nothing farther away and SHALL NOT raise the object scan's distance beyond the limit. The operator log's line for that scan SHALL give the limit and name `camdrawmax`. `scan avatars` SHALL NOT be changed by a vision limit.

#### Scenario: Scan in the fog
- **WHEN** a blindfold holds `camdrawmax:10`, objects stand 3 and 20 metres from the avatar, and `rslbot ctl scan` is run
- **THEN** the object at 3 metres is listed and the one at 20 metres is not, and the command exits with status 0

#### Scenario: Distance beyond the limit
- **WHEN** `scan_distance` is not configured, a blindfold holds `camdrawmax:10`, and `rslbot ctl scan 96` is run
- **THEN** nothing farther than 10 metres is listed, and the simulator is still asked to describe objects within 32 metres only

#### Scenario: Limit beyond the object scan
- **WHEN** `scan_distance` is not configured, a blindfold holds `camdrawmax:50`, and `rslbot ctl scan 96` is run
- **THEN** the bot asks the simulator to describe objects within 50 metres, and objects up to 50 metres away are listed

#### Scenario: Distance within the limit
- **WHEN** a blindfold holds `camdrawmax:10` and `rslbot ctl scan 5` is run
- **THEN** only objects within 5 metres are listed

#### Scenario: What the avatar wears
- **WHEN** a blindfold holds `camdrawmax:0.5` and `rslbot ctl scan -a` is run
- **THEN** the attachments of the bot's avatar are listed with the distance `0.0`

#### Scenario: Limit lifted
- **WHEN** the blindfold lifts `camdrawmax:10` and `rslbot ctl scan` is run again
- **THEN** objects up to 32 metres away are listed

#### Scenario: Avatars beyond the limit
- **WHEN** a blindfold holds `camdrawmax:10` and `rslbot ctl scan avatars shout` is run with an avatar 60 metres away
- **THEN** that avatar is listed

#### Scenario: In the log
- **WHEN** a blindfold holds `camdrawmax:10` and `rslbot ctl scan 96` has been answered
- **THEN** the log's line for the scan says the listing was cut to 10 metres by `camdrawmax`

### Requirement: Restrictions on scans change nothing else
The restrictions of the six requirements above SHALL change nothing but the two scans and the list `$nearby.avatars` (see "The avatars nearby as a list"): the message log, `status`, `friends`, `profile`, `im` and every other command SHALL do what they do without them, also for an avatar that is hidden. A `scan` that is the exempt command of an override (see "Override exempts one command") SHALL be answered as with no restriction kept.

#### Scenario: Message log
- **WHEN** a collar holds `shownames` and Jane Doe says something in local chat
- **THEN** the message is recorded with her name and her UUID as without the restriction

#### Scenario: Profile and friends
- **WHEN** a collar holds `shownames`, `shownearby` and `showminimap`, and `rslbot ctl profile Jane Doe` and `rslbot ctl friends` are run
- **THEN** both are answered as without the restrictions

#### Scenario: Override
- **WHEN** a collar holds `shownearby` and `shownames`, and `rslbot ctl rlv mode override` and then `rslbot ctl scan avatars` are run
- **THEN** the avatars are listed with their UUIDs and names, and `rlv status` then prints `rlv: on`

#### Scenario: Only one
- **WHEN** `rslbot ctl scan avatars` is then run once more
- **THEN** it is refused naming `shownearby`

#### Scenario: The list of a handler
- **WHEN** a collar holds `shownearby`, a handler for `im:avatar` has the tests `$ev.sender in $friends` and `$ev.sender not in $nearby.avatars.quick()`, and Jane Doe, a friend, sends the avatar a message
- **THEN** the first test holds as without the restriction, and the second does not hold

### Requirement: Group chat the avatar sends
The `group chat` command (see `group-chat`) SHALL be refused:

- while `sendim` is in force and none of its exceptions names the group or is `sendim:allgroups`;
- while a holder holds `sendimto` with an option that names the group, or `sendimto:allgroups`.

An option SHALL name a group when it is the group's name, with the commas and semicolons of the name left out and compared without regard to letter case, or the group's UUID. `startim` and `startimto` SHALL NOT be applied to group chat. Nothing SHALL be said in the group in place of a refused line, and the bot SHALL NOT enter the group's session for it.

#### Scenario: No instant messages
- **WHEN** a collar holds `sendim` and `rslbot ctl group chat Builders hello` is run
- **THEN** nothing is said in `Builders` and the command exits with status 1 naming `sendim`

#### Scenario: One group excepted
- **WHEN** a collar holds `sendim` and `sendim:Builders`, and `rslbot ctl group chat Builders hello` and `rslbot ctl group chat Dancers hello` are run
- **THEN** the first is said and the second is refused

#### Scenario: All groups excepted
- **WHEN** a collar holds `sendim` and `sendim:allgroups`, and `rslbot ctl group chat Dancers hello` and `rslbot ctl im "Jane Doe" hello` are run
- **THEN** the line is said in `Dancers` and the instant message is refused

#### Scenario: One group barred
- **WHEN** a collar holds `sendimto:Builders` and nothing else
- **THEN** `group chat Builders hello` is refused naming `sendimto:Builders`, and `group chat Dancers hello` is said

#### Scenario: Override
- **WHEN** a collar holds `sendim`, `rslbot ctl rlv mode override` has been carried out and `rslbot ctl group chat Builders hello` is run
- **THEN** the line is said, and RLV is on again

### Requirement: Group chat the avatar receives
A line of group chat (see `group-chat`, "Read group chat") SHALL be blocked when it arrives:

- while `recvim` is in force, none of its exceptions names the group or is `recvim:allgroups`, and either none of its exceptions names the speaker or a holder holds `recvimfrom:<uuid>` with the speaker's UUID;
- while a holder holds `recvimfrom` with an option that names the group, or `recvimfrom:allgroups`.

An option SHALL name a group as "Group chat the avatar sends" says. A blocked line SHALL be recorded with the group and the speaker's names as usual and with the text `(blocked by RLV: <restriction>)` in place of the text it had, where `<restriction>` is the text of the restriction that blocked it; the text that was said SHALL NOT appear in the record, on standard error, in a log file or on the event stream of the web interface. The bot SHALL send nothing to the speaker or to the group for a blocked line. Group notices, and the lines the bot itself says, SHALL NOT be blocked.

#### Scenario: Group chat blocked
- **WHEN** a collar holds `recvim` and Jane Doe says `are you there?` in `Builders`
- **THEN** a group message of kind `chat` from Jane Doe in `Builders` is recorded with the text `(blocked by RLV: recvim)`, and Jane Doe receives nothing from the avatar

#### Scenario: Group excepted
- **WHEN** a collar holds `recvim` and `recvim:allgroups`, and Jane Doe says `hi` in `Builders` and sends the avatar the instant message `hi`
- **THEN** the line in `Builders` is recorded with the text `hi`, and the instant message is blocked

#### Scenario: Speaker excepted
- **WHEN** a collar holds `recvim` and `recvim:<jane>`, and Jane Doe and John Roe each say `hi` in `Builders`
- **THEN** Jane Doe's line is recorded with the text `hi` and John Roe's is blocked

#### Scenario: One group barred
- **WHEN** a collar holds `recvimfrom:Builders` and nothing else, and Jane Doe says `hi` in `Builders` and in `Dancers`
- **THEN** her line in `Builders` is blocked and her line in `Dancers` is recorded as said

#### Scenario: Notice
- **WHEN** a collar holds `recvim` and Jane Doe sends `Builders` a notice
- **THEN** the notice is recorded with its subject and text

### Requirement: Active group under setgroup
While `setgroup` is in force, `group activate` (see `groups`), with a group or with `none`, SHALL be refused. The restriction SHALL change nothing else: the bot still reads the avatar's groups and their chat, invitations are still accepted, joins still made and groups still left, the active one included, as viewers allow, and an active group the grid changes by itself, as some grids do when the avatar joins a group, is not undone.

#### Scenario: Group tag locked
- **WHEN** a collar holds `setgroup` and `rslbot ctl group activate Dancers` is run while `Builders` is active
- **THEN** `Builders` stays active and the command exits with status 1 naming `setgroup`

#### Scenario: Listing is not refused
- **WHEN** a collar holds `setgroup` and `rslbot ctl group list` is run
- **THEN** the groups are listed

### Requirement: Dialog answers on channel 0
`dialog answer` (see `script-dialogs`, "Dialog answer command") for a dialog whose chat channel is 0 SHALL be refused, as "Operator commands under restrictions" says, while `sendchat` is in force or a holder holds a `redirchat:<channel>` restriction. The restrictions SHALL be looked at once the dialog and what is to be sent are found, so that a command that names no waiting dialog, or no button of it, is answered with that reason. A refused answer SHALL leave the dialog waiting. An answer on any other channel SHALL NOT be refused by any restriction: `sendchannel` and `sendchannel_except` SHALL NOT be applied to it, and what is sent SHALL NOT be changed, cut off or said on another channel. `dialog list` and `dialog ignore` SHALL NOT be refused by any restriction.

#### Scenario: Answer on channel 0 under sendchat
- **WHEN** a collar holds `sendchat`, dialog 6 waits on channel 0 and `rslbot ctl dialog answer 6 Yes` is run
- **THEN** nothing is sent, dialog 6 still waits, and the command exits with status 1 naming `sendchat`, the collar, and `rslbot ctl rlv mode override`

#### Scenario: Answer on channel 0 under redirchat
- **WHEN** a collar holds `redirchat:55` and the same command is run
- **THEN** nothing is sent on channel 0 or on channel 55, and the error names `redirchat:55`

#### Scenario: Another channel
- **WHEN** a collar holds `sendchat` and `sendchannel`, dialog 7 waits on channel -7700 and `rslbot ctl dialog answer 7 Yes` is run
- **THEN** the answer is sent on channel -7700 with the label `Yes`

#### Scenario: Override
- **WHEN** a collar holds `sendchat`, RLV is in override and `rslbot ctl dialog answer 6 Yes` is the next command
- **THEN** the answer is sent, and RLV is `on` again

#### Scenario: RLV off
- **WHEN** a collar holds `sendchat`, RLV is off and the same command is run
- **THEN** the answer is sent

#### Scenario: Ignoring is not held back
- **WHEN** a collar holds `sendchat` and `rslbot ctl dialog ignore 6` is run
- **THEN** dialog 6 is closed as ignored

### Requirement: Chat the avatar hears
A line of local chat of the kind `whisper`, `say`, `shout`, `region` or `debug` that another avatar or an object says SHALL be hidden from the avatar while `recvchat` is in force against the speaker, with `recvchat:<uuid>` as its exceptions, or while a holder holds `recvchatfrom:<uuid>` with the UUID of the speaker or of the owner the simulator gives for an object that speaks. A hidden line SHALL fire no `chat` event (see `bot-events`) and SHALL be recorded as it was said.

#### Scenario: Chat hidden
- **WHEN** a collar holds `recvchat` and Jane Doe says `hello`
- **THEN** no `chat` event fires, and the message log records a `say` of Jane Doe with the text `hello`

#### Scenario: Exception
- **WHEN** a collar holds `recvchat` and `recvchat:<jane>`, and Jane Doe and John Roe each say `hi`
- **THEN** one `chat:say` event fires, for Jane Doe's line

#### Scenario: Secure exception
- **WHEN** a collar holds `recvchat_sec`, a relay holds `recvchat:<jane>`, and Jane Doe says `hi`
- **THEN** no `chat` event fires; once the collar itself holds `recvchat:<jane>` her next line fires one

#### Scenario: One speaker hidden
- **WHEN** a collar holds `recvchatfrom:<jane>`, and Jane Doe, an object she owns and John Roe each say `hi`
- **THEN** one `chat:say` event fires, for John Roe's line

#### Scenario: An object
- **WHEN** a collar holds `recvchat` and an object says `tick` in local chat
- **THEN** no `chat` event fires

#### Scenario: To the owner and to the avatar alone
- **WHEN** a collar holds `recvchat`, the collar says `locked` to its owner with `llOwnerSay`, and an object says `psst` to the avatar alone with `llRegionSayTo`
- **THEN** a `chat:owner` event and a `chat:direct` event fire

### Requirement: Emotes the avatar hears
A line of chat that starts with `/me ` or `/me'` is an emote. `recvchat` and `recvchatfrom` SHALL NOT hide an emote. An emote SHALL be hidden, as "Chat the avatar hears" says of any other line, while `recvemote` is in force against the speaker, with `recvemote:<uuid>` as its exceptions, or while a holder holds `recvemotefrom:<uuid>` with the UUID of the speaker or of the owner of an object that speaks. These two SHALL hide no line that is not an emote.

#### Scenario: An emote under recvchat
- **WHEN** a collar holds `recvchat` and Jane Doe says `/me waves at everyone`
- **THEN** one `chat:say` event fires with the whole text

#### Scenario: Emote hidden
- **WHEN** a collar holds `recvemote`, and Jane Doe says `/me waves` and then `hello`
- **THEN** one `chat:say` event fires, for `hello`

#### Scenario: One avatar's emotes
- **WHEN** a collar holds `recvemotefrom:<jane>`, and Jane Doe and John Roe each say `/me nods`
- **THEN** one `chat:say` event fires, for John Roe's line

### Requirement: The avatars nearby as a list
`$nearby.avatars` of `value-lists` SHALL be unknown while `shownearby` is in force, and while any avatar it would hold is hidden as "Avatars hidden from the scans" says: the list SHALL NOT be given without the hidden ones. A handler's test SHALL be held to this as the bot's own doing is, and `rlv mode override` SHALL exempt nothing of it. While RLV is off nothing SHALL be hidden. `showminimap` SHALL NOT change the list.

#### Scenario: The nearby list held
- **WHEN** a collar holds `shownearby`, Jane Doe is in the region, and a handler for `im:avatar` has the test `$ev.sender in $nearby.avatars`
- **THEN** `$nearby.avatars.ready()` is `false`, and the test does not hold for her message

#### Scenario: One hidden avatar
- **WHEN** a collar holds `shownames` and `shownames:<jane>`, and Jane Doe and John Roe are in the region
- **THEN** the list is unknown, and neither `$ev.sender in $nearby.avatars` nor `$ev.sender not in $nearby.avatars` holds for a message of Jane Doe, whose name is not hidden

#### Scenario: Nobody hidden
- **WHEN** a collar holds `shownames` and `shownames:<jane>`, and Jane Doe is the only other avatar in the region
- **THEN** the list is ready, and `$ev.sender in $nearby.avatars` holds for her message

#### Scenario: Nobody there to hide
- **WHEN** a collar holds `shownametags` and the simulator's list names no avatar but the bot's own
- **THEN** the list is ready and holds nothing

#### Scenario: Hidden once someone arrives
- **WHEN** a collar holds `shownames`, the list is ready with nobody in it, and John Roe arrives in the region
- **THEN** the list is unknown from the simulator's next list on

#### Scenario: Override exempts nothing
- **WHEN** a collar holds `shownearby`, `rslbot ctl rlv mode override` has been carried out, and Jane Doe sends the avatar a message
- **THEN** the test `$ev.sender in $nearby.avatars` does not hold for it, and `rlv status` then still prints `rlv: override`

#### Scenario: RLV off
- **WHEN** a collar holds `shownearby` and `shownames`, `rslbot ctl rlv mode off` is run, and Jane Doe, who is in the region, sends the avatar a message
- **THEN** the test `$ev.sender in $nearby.avatars` holds for it

#### Scenario: The minimap
- **WHEN** a collar holds `showminimap` and nothing else
- **THEN** the list is ready as without the restriction

### Requirement: The objects nearby as a list
`$nearby.objects` of `value-lists`, with a `scan()` or without, and the lookups of an object of `bot-events`, by its UUID and among the objects nearby, SHALL be held to the vision limit as `scan objects` is (see "Object scan within the vision limit"): the list reaches no further than the avatar sees, and an object beyond that is neither described to a handler nor found for it. The `owner` of an object they give SHALL be absent where the listing of `scan objects` writes `?` for it (see "Owners hidden from the object scan").

#### Scenario: A list cut to what the avatar sees
- **WHEN** a collar holds `camdrawmax:10`, a bench stands 5 metres and a lamp 20 metres from the avatar, and a handler reads `${nearby.objects.scan(64).count()}`
- **THEN** the count has the bench and not the lamp, and the simulator is not asked to describe objects further away for it

#### Scenario: An object beyond the limit
- **WHEN** a collar holds `camdrawmax:10` and a handler for `im:object` reads `$ev.sender.distance` of a message from the lamp
- **THEN** the lookup has failed, as for an object the simulator has not described

#### Scenario: A hidden owner
- **WHEN** a collar holds `shownames`, and a handler reads `${nearby.objects.find(name, Bench).owner}` of John Roe's bench
- **THEN** the value is null, and the bench's `uuid`, `name`, `placement` and `distance` are read as without the restriction

#### Scenario: The bot's own and a group's
- **WHEN** a collar holds `shownames`
- **THEN** the `owner` of what the bot's avatar wears is the bot's own avatar, and that of a sign deeded to a group the group

#### Scenario: RLV off
- **WHEN** RLV is off and a collar's restrictions are kept
- **THEN** the list and the owners are read as without them

#### Scenario: An object looked up beyond the limit
- **WHEN** a collar holds `camdrawmax:10`, a lamp named `Lamp` stands 20 metres from the avatar, and a handler reads `${nearby.objects.scan(64).by_name(Lamp)}` or looks the lamp up by its UUID
- **THEN** the lookup has failed, as for an object that is not there, and the simulator is not asked to describe objects further away for it

#### Scenario: The hidden owner of an object looked up
- **WHEN** a collar holds `shownames`, and a handler reads `${nearby.objects.by_name(Bench).owner}` of John Roe's bench
- **THEN** the value is null, and the bench's `uuid`, `name`, `placement` and `distance` are read as without the restriction

### Requirement: Giving inventory
While `share` is in force against an avatar, with `share:<uuid>` as its exceptions, a `give` to that avatar (see `inventory-give`) SHALL be refused, and nothing SHALL be sent to the avatar in its place. `share` SHALL refuse nothing else: the bot SHALL accept and decline what others give its avatar as it does without it, and `attach`, `wear` and `detach` SHALL NOT be refused for it.

#### Scenario: No giving
- **WHEN** a collar holds `share` and `rslbot ctl give "Jane Doe" "Notecards/Rules"` is run
- **THEN** Jane Doe is offered nothing, and the command exits with status 1 naming `share` and the collar

#### Scenario: Exception
- **WHEN** a collar holds `share` and `share:<jane>`, and `rslbot ctl give "Jane Doe" "Notecards/Rules"` and `rslbot ctl give "John Roe" "Notecards/Rules"` are run
- **THEN** the first is carried out and the second is refused naming `share`

#### Scenario: Secure restriction
- **WHEN** a collar holds `share_sec`, a relay holds `share:<jane>`, and `rslbot ctl give "Jane Doe" "Notecards/Rules"` is run
- **THEN** the command is refused; once the collar itself holds `share:<jane>`, the same command is carried out

#### Scenario: Other reasons come first
- **WHEN** a collar holds `share` and `rslbot ctl give "Jane Doe" Notecards/Nowhere` names an item that does not exist
- **THEN** the command exits with status 1 saying that the item was not found

#### Scenario: Receiving is not giving
- **WHEN** a collar holds `share` and Jane Doe gives the avatar a notecard
- **THEN** the offer is decided and answered as it is without `share`

#### Scenario: Override
- **WHEN** a collar holds `share`, `rslbot ctl rlv mode override` is run, and `rslbot ctl give "Jane Doe" "Notecards/Rules"` is run
- **THEN** Jane Doe is offered `Rules`
