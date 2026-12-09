# Spec Delta

## MODIFIED Requirements

### Requirement: Touch command
`touch <uuid> [--prim <name>] [--face <n>] [--at <u>,<v>]` SHALL make the avatar click the object with that UUID once, or the prim of it that `--prim` names (see "The prim a touch names"), as a press followed at once by a release. A click SHALL say where it lands, as a viewer's does: the face of the prim, which is 0 unless `--face` gives another, a whole number from 0 to 8; the point on that face, which is its middle unless `--at` gives another, two numbers from 0 to 1 separated by a comma, across and up the face; and the place of the object in the region, as far as the bot knows it. The UUID of an inventory item that is attached to the bot's avatar (see `avatar-outfit`, "Knowing what is attached") SHALL stand for the root prim of that attachment when the bot has learned of no object with that UUID in the current region; the touch SHALL then be held to every rule that holds a touch of that attachment. It SHALL be answered with success once both have been handed to the simulator connection. It SHALL be answered with an error and send nothing when the argument is not a UUID, when `--prim`, `--face` or `--at` is given without what it takes, twice, or with a value outside its range, or when the bot has not learned of an object with that UUID in the current region and the UUID is not that of an item attached to the avatar, nor one attached within the wait of "A touch waits for an attachment". When the bot has not yet scanned the region (see "Object scan"), a `touch` with a UUID that is neither that of an object it knows nor that of such an item SHALL start the scan and wait up to 10 seconds for the object to be learned before answering.

#### Scenario: Touching a scripted object
- **WHEN** `rslbot ctl touch <uuid>` names a nearby object whose script reacts to touches
- **THEN** the script's touch events fire once with the bot's avatar as the toucher

#### Scenario: First touch without a configured scan
- **WHEN** `scan_distance` is not configured and `rslbot ctl touch <uuid>` is run for the first time, naming an object 10 metres away
- **THEN** the bot scans, the object is touched, and the command exits with status 0 within 11 seconds

#### Scenario: Object out of range or unknown
- **WHEN** `rslbot ctl touch <uuid>` names an object outside the scan distance or one that does not exist
- **THEN** the command exits with status 1 saying the object is not known and naming the scan distance

#### Scenario: Touching does not move the avatar
- **WHEN** `rslbot ctl touch <uuid>` is run while the avatar is seated on the configured object
- **THEN** the avatar stays seated and the bot's placement mode does not change

#### Scenario: Touching an attachment by its inventory item
- **WHEN** the avatar wears the object `Radio`, whose script reacts to touches, and `rslbot ctl touch <uuid>` is run with the UUID `rslbot ctl inventory -a` printed for `Radio`
- **THEN** the radio's touch events fire once with the bot's avatar as the toucher, and the command exits with status 0 at once

#### Scenario: Inventory item that is not attached
- **WHEN** `rslbot ctl touch <uuid>` is run with the UUID of an object item of the avatar's inventory that is not attached to the avatar, and it is not attached within 10 seconds
- **THEN** the command exits with status 1, 10 seconds after it was run, saying that the item is not attached

#### Scenario: A script that asks which face was clicked
- **WHEN** `rslbot ctl touch <uuid>` names an object whose script acts only on a click that names a face
- **THEN** the script sees a click on face 0, at the middle of the face, and acts

#### Scenario: A row of a board
- **WHEN** `rslbot ctl touch <uuid> --face 2 --at 0.5,0.9` names a board whose script picks a row by where its face 2 was clicked
- **THEN** the script sees a click on face 2 at 0.5 across and 0.9 up

#### Scenario: Malformed place
- **WHEN** `rslbot ctl touch <uuid> --at 0.5` or `rslbot ctl touch <uuid> --face 12` is run
- **THEN** the command exits with status 1 naming the option and what it takes, and nothing is sent

#### Scenario: Malformed prim
- **WHEN** `rslbot ctl touch <uuid> --prim`, `rslbot ctl touch <uuid> --prim ""` or `rslbot ctl touch <uuid> --prim A --prim B` is run
- **THEN** the command exits with status 1 naming `--prim` and saying that it takes one name, and nothing is sent

### Requirement: Object scan
To touch an object the bot must have learned of it from the simulator. Until a scan has started in a region, the bot SHALL NOT send the simulator anything for the sake of learning objects, with one exception: the requests about the object the avatar has become seated on, which are the one `region-teleport` ("Know the current position") calls for and the one for its name (see "Status command"). Apart from those requests its traffic SHALL be what it is without the `touch` and `scan` commands and without RLV restrictions. A scan SHALL start when the avatar enters a region if `scan_distance` is configured, and otherwise at the first of these in that region: a `touch` command that names an object the bot does not know, a `touch` command with `--prim` that names an object of whose prims the bot lacks a name (see "Names of the prims of a touch"), a `scan` command (see `area-scan`), an RLV restriction that has to be applied to an object the bot does not know (see `rlv-restrictions`, "Objects the bot does not know"), or a lookup of objects a handler makes (see `value-lists`, "The lookup of the objects nearby", and `bot-events`, "The lookup of an object" and "The lookup of an object nearby"). A restriction that is kept and has nothing to be applied to SHALL NOT start a scan. From the start of a scan until the avatar leaves the region the bot SHALL ask the simulator to describe every object it mentions without describing, and SHALL remember the objects described. The distance within which the simulator is asked to mention objects SHALL be `scan_distance` when configured and 32 metres otherwise, or the largest distance a `scan` command has named in that region when that is more (see `area-scan`, "Scan distance"). What the bot has learned in a region, and a distance a `scan` command raised there, SHALL be forgotten when the avatar leaves it or the session is lost.

#### Scenario: No touch, no extra traffic
- **WHEN** `scan_distance` is not configured, no `touch` or `scan` command is given, and the avatar sits on one object
- **THEN** the only things the bot sends the simulator for the sake of learning objects are the two requests about that object

#### Scenario: Scan from the start
- **WHEN** `scan_distance = 64` is configured and the avatar has been in the region for a minute
- **THEN** `rslbot ctl touch <uuid>` on an object 50 metres away is answered without a scan wait

#### Scenario: New region
- **WHEN** the avatar teleports to another region after a scan
- **THEN** the objects of the old region are forgotten, and without `scan_distance` nothing is asked of the new simulator until the next `touch`, `scan` or sit

#### Scenario: Restriction that needs a distance
- **WHEN** `scan_distance` is not configured, RLV is on, an object the avatar owns holds `sittp`, and `rslbot ctl sit <uuid>` names an object the bot does not know
- **THEN** the bot scans, as it does for a `touch` of such an object

#### Scenario: Restrictions without a use for a scan
- **WHEN** `scan_distance` is not configured, an object the avatar owns holds `sittp` and `fartouch`, and no command or step of the bot's names an object
- **THEN** the bot sends the simulator nothing for the sake of learning objects

#### Scenario: Scan command starts the scan
- **WHEN** `scan_distance` is not configured and `rslbot ctl scan` is the first command in the region to need objects
- **THEN** the bot scans within 32 metres, and a later `rslbot ctl touch <uuid>` on an object 10 metres away is answered without a scan wait

#### Scenario: Scan command raises the distance
- **WHEN** `scan_distance = 64` is configured and `rslbot ctl scan 128` is run
- **THEN** the simulator is asked to mention objects within 128 metres until the avatar leaves the region, and within 64 metres again in the next region

#### Scenario: A handler's lookup starts the scan
- **WHEN** `scan_distance` is not configured and a handler's filter is the first in the region to read `$nearby.objects`
- **THEN** the bot scans within 32 metres, and a later `rslbot ctl touch <uuid>` on an object 10 metres away is answered without a scan wait

#### Scenario: A handler that reads nothing of objects
- **WHEN** `scan_distance` is not configured and the handlers enabled read neither `$nearby.objects` nor the `placement` or the `distance` of an object, or read them with `quick()` only
- **THEN** the bot sends the simulator nothing for the sake of learning objects

#### Scenario: A lookup of one object starts the scan
- **WHEN** `scan_distance` is not configured and a handler's action `touch ${nearby.objects.by_name("Radio box")}` is the first in the region to read anything of objects
- **THEN** the bot scans within 32 metres, and touches the box once the simulator has named it

#### Scenario: A lookup read as it is
- **WHEN** `scan_distance` is not configured and the handlers enabled read lookups of `$nearby.objects` with `quick()` only
- **THEN** the bot sends the simulator nothing for the sake of learning objects

#### Scenario: A touch of a prim starts the scan
- **WHEN** `scan_distance` is not configured, nothing has started the scan in the region, the avatar wears a HUD of five prims, and `rslbot ctl touch <item uuid> --prim Play` is the first command in the region to need objects
- **THEN** the bot scans within 32 metres and asks the simulator for the names of the HUD's prims

#### Scenario: A touch of a prim whose names the bot has
- **WHEN** `scan_distance` is not configured, nothing has started the scan in the region, and the bot has the names of every prim of the object a `touch --prim` names
- **THEN** the touch is answered at once, and no scan is started

## ADDED Requirements

### Requirement: The prim a touch names
`touch` with `--prim NAME` SHALL click the prim whose name is NAME among the prims of the linkset the given object is part of, the root prim among them, and SHALL NOT click the object given unless it is that prim. NAME SHALL match a prim's whole name, whatever the case of its letters and the blanks around either. The face and the point of the click SHALL be those of that prim, and the touch SHALL be held to every rule that holds a touch of the object given.

#### Scenario: A button of a HUD
- **WHEN** the avatar wears the HUD `Player`, whose child prims are `Play`, `Stop` and `Frame`, and `rslbot ctl touch <uuid> --prim Play --face 3` is run with the UUID `rslbot ctl inventory -a` printed for `Player`
- **THEN** the script of `Play` sees one click on face 3 with the bot's avatar as the toucher, no other prim is clicked, and the command exits with status 0

#### Scenario: The root prim by its name
- **WHEN** a vendor's root prim is named `Vendor`, its child prim `Buy`, and `rslbot ctl touch <uuid> --prim vendor` is run with the UUID of `Buy`
- **THEN** the root prim `Vendor` is clicked

#### Scenario: Whatever the case
- **WHEN** a HUD's child prim is named `Next Page` and `touch <item uuid> --prim " next page "` is run
- **THEN** that prim is clicked

#### Scenario: The whole name
- **WHEN** a HUD's child prims are `Play` and `Play all`, and `touch <item uuid> --prim Play` is run
- **THEN** `Play` is clicked, and `Play all` is not

#### Scenario: Options in any order
- **WHEN** `rslbot ctl touch --face 3 --prim Play <item uuid>` is run
- **THEN** it is carried out as `touch <item uuid> --prim Play --face 3`

#### Scenario: A prim under a restriction
- **WHEN** RLV is on, an attachment holds `touchhud`, and `rslbot ctl touch <item uuid> --prim Play` names a prim of a HUD
- **THEN** the command is refused as a touch of that HUD is, and nothing is sent

### Requirement: A prim name that matches no prim or several
A `touch` with `--prim NAME` SHALL be answered with an error and send nothing when no prim of the linkset has that name, naming NAME and the object, and when two or more have it, naming NAME, the object and how many prims have it. It SHALL NOT pick one of several.

#### Scenario: No such prim
- **WHEN** `rslbot ctl touch <item uuid> --prim Pause` names a HUD with no prim named `Pause`
- **THEN** the command exits with status 1 saying that no prim of the HUD is named `Pause`, and nothing is sent

#### Scenario: Two prims of one name
- **WHEN** a HUD has three child prims named `Object` and `rslbot ctl touch <item uuid> --prim Object` is run
- **THEN** the command exits with status 1 saying that 3 prims of the HUD are named `Object`, and nothing is sent

#### Scenario: In the startup script
- **WHEN** the rest of the startup script is `touch <item uuid> --prim Pause` followed by `say ready`, and the HUD has no prim named `Pause`
- **THEN** the touch is refused, and the avatar does not say `ready`

### Requirement: Names of the prims of a touch
A `touch` with `--prim` SHALL be decided once the bot has the name of every prim of the linkset. Where it lacks some, it SHALL ask the simulator for them and wait for them up to 10 seconds from the command. When they have not all come by then, the touch SHALL be answered with an error saying how many prims the simulator did not name, and send nothing.

#### Scenario: Names the bot has
- **WHEN** `rslbot ctl scan --of <item uuid>` listed the HUD's prims a minute ago and `rslbot ctl touch <item uuid> --prim Play` is run
- **THEN** the HUD's `Play` is clicked at once, and the simulator is asked nothing for the names

#### Scenario: Names asked for
- **WHEN** the bot has no name of the HUD's prims and `rslbot ctl touch <item uuid> --prim Play` is run
- **THEN** the bot asks the simulator for the names of the HUD's prims, and clicks `Play` once they have come

#### Scenario: Names that do not come
- **WHEN** the simulator names two of the HUD's five prims within 10 seconds of the command, one of them `Play`
- **THEN** the command exits with status 1 saying that the simulator did not name 3 prims, and nothing is sent

### Requirement: A touch waits for an attachment
When the UUID of a `touch` is neither that of an object the bot knows in the region nor that of an item attached to the avatar, the bot SHALL ask the grid's inventory service for the item of that UUID. Where it is an object item of the avatar's inventory, the touch SHALL wait for it to be attached, up to 10 seconds from the command, and then be carried out as for an attached item. Otherwise the touch SHALL be answered as before this wait.

#### Scenario: A HUD shown after the script started
- **WHEN** the config has no `sit`, the rest of the startup script is `touch <item uuid> --prim Play --face 3`, and the simulator shows the HUD on the avatar 3 seconds after the script started
- **THEN** the HUD's `Play` is clicked once the HUD is shown and its prims are named, and the script goes on

#### Scenario: An item that is not attached in time
- **WHEN** `rslbot ctl touch <uuid>` is run with the UUID of an object item that is not attached, and nothing attaches it within 10 seconds
- **THEN** the command exits with status 1, 10 seconds after it was run, saying that the item is not attached

#### Scenario: A UUID that is no object item
- **WHEN** the region has been scanned for more than 10 seconds and `rslbot ctl touch <uuid>` is run with the UUID of a notecard of the inventory, or with a UUID that is neither an item nor an object
- **THEN** the command exits with status 1 as soon as the inventory service has answered, as a touch of an object the bot does not know does, and does not wait 10 seconds

#### Scenario: Without the inventory service
- **WHEN** the grid offers no inventory service, or it does not answer within the 10 seconds, and `rslbot ctl touch <uuid>` is run with a UUID the bot knows neither as an object nor as an attached item
- **THEN** the touch is answered as a touch of an object the bot does not know is

#### Scenario: Session lost while waiting
- **WHEN** `touch` waits for an item to be attached and the session is lost
- **THEN** the command exits with status 1 saying that the session was lost, and nothing is sent after the next login
