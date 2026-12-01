# Spec Delta

## MODIFIED Requirements

### Requirement: Restrictions and their holders
A restriction is an RLV command with one of the params `n`, `add`, `y` and `rem` (see `rlv-commands`, "Command syntax"). Its text is its behaviour, in lower case, followed by `:` and its option, as it was written, when it has an option. Two restrictions SHALL be the same when their behaviours are the same and both have no option or options that are equal without regard to letter case. Restrictions with an option that the RLV API calls exceptions (such as `sendim:<uuid>`) are restrictions here and SHALL be kept in the same way.

Every restriction has a holder: the object that sent it, known by its UUID, or the operator for a restriction given with `rlv cmd`. For every holder the bot SHALL keep the restrictions that holder has set, in the order they were set. `n` and `add` SHALL set the restriction for the sender; `y` and `rem` SHALL lift it for the sender. Setting a restriction the sender holds already and lifting one it does not hold SHALL change nothing and SHALL count as carried out. A command of one holder SHALL NOT set, lift or clear anything of another holder: a restriction two holders have set stays kept until both have lifted it. The operator SHALL be a holder apart from every object, also from an object that sends the same commands.

The bot SHALL keep every restriction whose behaviour is in one of these two lists, whatever its option:

- With an effect, as the requirements below say: `sendchat`, `emote`, `chatshout`, `chatnormal`, `chatwhisper`, `redirchat`, `rediremote`, `sendchannel`, `sendchannel_sec`, `sendchannel_except`, `sendim`, `sendim_sec`, `sendimto`, `startim`, `startimto`, `recvim`, `recvim_sec`, `recvimfrom`, `setgroup`, `unsit`, `sit`, `sittp`, `interact`, `tploc`, `tplocal`, `tplm`, `tplure`, `tplure_sec`, `tprequest`, `tprequest_sec`, `accepttp`, `accepttprequest`, `touchall`, `touchworld`, `touchthis`, `touchme`, `touchattach`, `touchattachself`, `touchattachother`, `touchhud`, `fartouch`, `touchfar`, `detach`, `addattach`, `remattach`, `addoutfit`, `remoutfit`, `acceptpermission`, `denypermission`, `showinv`, `shownames`, `shownames_sec`, `shownametags`, `shownearby`, `showminimap`, `camdrawmax`, `camdrawalphamax`, `permissive`.
- Without an effect: `fly`, `temprun`, `alwaysrun`, `camzoommax`, `camzoommin`, `setcam_fovmin`, `setcam_fovmax`, `camdistmax`, `setcam_avdistmax`, `camdistmin`, `setcam_avdistmin`, `camdrawmin`, `camdrawalphamin`, `camdrawcolor`, `camunlock`, `setcam_unlock`, `camavdist`, `camtextures`, `setcam_textures`, `recvchat`, `recvchat_sec`, `recvchatfrom`, `recvemote`, `recvemote_sec`, `recvemotefrom`, `sendgesture`, `standtp`, `viewnote`, `viewscript`, `viewtexture`, `edit`, `editobj`, `editworld`, `editattach`, `rez`, `share`, `share_sec`, `defaultwear`, `unsharedwear`, `unsharedunwear`, `sharedwear`, `sharedunwear`, `detachthis`, `detachallthis`, `attachthis`, `attachallthis`, `detachthis_except`, `detachallthis_except`, `attachthis_except`, `attachallthis_except`, `showworldmap`, `showloc`, `showhovertextall`, `showhovertext`, `showhovertexthud`, `showhovertextworld`, `setdebug`, `setenv`, `allowidle`.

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
- **WHEN** an attachment says `@showloc=n,recvchat=n` to its owner
- **THEN** both are kept and listed by `rlv status` as having no effect, `status` still prints the region, local chat is still recorded, and the operator log does not call either command unsupported

#### Scenario: Unknown behaviour
- **WHEN** an attachment says `@frobnicate=n` to its owner
- **THEN** nothing is kept and the operator log notes `frobnicate=n` as not supported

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

