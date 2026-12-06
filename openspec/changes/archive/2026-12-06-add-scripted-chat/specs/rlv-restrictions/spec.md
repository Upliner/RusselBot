# Spec Delta

## MODIFIED Requirements

### Requirement: Restrictions and their holders
A restriction is an RLV command with one of the params `n`, `add`, `y` and `rem` (see `rlv-commands`, "Command syntax"). Its text is its behaviour, in lower case, followed by `:` and its option, as it was written, when it has an option. Two restrictions SHALL be the same when their behaviours are the same and both have no option or options that are equal without regard to letter case. Restrictions with an option that the RLV API calls exceptions (such as `sendim:<uuid>`) are restrictions here and SHALL be kept in the same way.

Every restriction has a holder: the object that sent it, known by its UUID, or the operator for a restriction given with `rlv cmd`. For every holder the bot SHALL keep the restrictions that holder has set, in the order they were set. `n` and `add` SHALL set the restriction for the sender; `y` and `rem` SHALL lift it for the sender. Setting a restriction the sender holds already and lifting one it does not hold SHALL change nothing and SHALL count as carried out. A command of one holder SHALL NOT set, lift or clear anything of another holder: a restriction two holders have set stays kept until both have lifted it. The operator SHALL be a holder apart from every object, also from an object that sends the same commands.

The bot SHALL keep every restriction whose behaviour is in one of these two lists, whatever its option:

- With an effect, as the requirements below say: `sendchat`, `emote`, `chatshout`, `chatnormal`, `chatwhisper`, `redirchat`, `rediremote`, `sendchannel`, `sendchannel_sec`, `sendchannel_except`, `sendim`, `sendim_sec`, `sendimto`, `startim`, `startimto`, `recvim`, `recvim_sec`, `recvimfrom`, `recvchat`, `recvchat_sec`, `recvchatfrom`, `recvemote`, `recvemote_sec`, `recvemotefrom`, `setgroup`, `unsit`, `sit`, `sittp`, `interact`, `tploc`, `tplocal`, `tplm`, `tplure`, `tplure_sec`, `tprequest`, `tprequest_sec`, `accepttp`, `accepttprequest`, `touchall`, `touchworld`, `touchthis`, `touchme`, `touchattach`, `touchattachself`, `touchattachother`, `touchhud`, `fartouch`, `touchfar`, `detach`, `addattach`, `remattach`, `addoutfit`, `remoutfit`, `acceptpermission`, `denypermission`, `showinv`, `shownames`, `shownames_sec`, `shownametags`, `shownearby`, `showminimap`, `camdrawmax`, `camdrawalphamax`, `permissive`.
- Without an effect: `fly`, `temprun`, `alwaysrun`, `camzoommax`, `camzoommin`, `setcam_fovmin`, `setcam_fovmax`, `camdistmax`, `setcam_avdistmax`, `camdistmin`, `setcam_avdistmin`, `camdrawmin`, `camdrawalphamin`, `camdrawcolor`, `camunlock`, `setcam_unlock`, `camavdist`, `camtextures`, `setcam_textures`, `sendgesture`, `standtp`, `viewnote`, `viewscript`, `viewtexture`, `edit`, `editobj`, `editworld`, `editattach`, `rez`, `share`, `share_sec`, `defaultwear`, `unsharedwear`, `unsharedunwear`, `sharedwear`, `sharedunwear`, `detachthis`, `detachallthis`, `attachthis`, `attachallthis`, `detachthis_except`, `detachallthis_except`, `attachthis_except`, `attachallthis_except`, `showworldmap`, `showloc`, `showhovertextall`, `showhovertext`, `showhovertexthud`, `showhovertextworld`, `setdebug`, `setenv`, `allowidle`.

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

## ADDED Requirements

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
