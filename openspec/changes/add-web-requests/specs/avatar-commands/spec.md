# Spec Delta

## MODIFIED Requirements

### Requirement: Accept a teleport offer on command
The bot SHALL remember, for each avatar, the latest teleport offer that avatar sent it during the current session and that it has neither accepted nor declined (see `permission-requests`, "Requests that wait"). `accept tp` SHALL accept the remembered offer that was received last and follow the teleport. `accept tp <avatar>` SHALL accept the remembered offer of that avatar; the avatar SHALL be given as one argument, a UUID or a name, and SHALL be compared with the avatars whose offers are remembered as an auto-accept entry is (see `permission-requests`, "Whom an entry stands for"), without a lookup on the grid. In place of the avatar, `#` and the number of a remembered offer SHALL name that offer (see `permission-requests`, "Numbers of waiting requests"). `accepttp` SHALL be a deprecated alias of `accept tp` that takes the same optional argument, is carried out and answered in the same way, and is named as deprecated in the usage text. The command SHALL be answered with success, naming the region arrived in, when the avatar has arrived, and with an error giving the reason when the bot remembers no offer, or none from that avatar, when the grid refuses the offer (for instance because it is too old), or when no outcome is known within 60 seconds. An offer SHALL be forgotten once it has been accepted: by this command, by itself under the auto-accept rules, or by itself after a `requesttp`; and once it has been declined with `decline tp` (see `permission-requests`, "Decline command").

#### Scenario: Accepting an unsolicited offer
- **WHEN** Jane Doe has offered the bot a teleport and `rslbot ctl accept tp "Jane Doe"` is run
- **THEN** the bot's avatar arrives at the place Jane Doe offered and the command exits with status 0

#### Scenario: No offer
- **WHEN** `rslbot ctl accept tp "Jane Doe"` is run and Jane Doe has sent no offer in this session
- **THEN** the command exits with status 1 saying there is no offer from Jane Doe, and nothing is sent

#### Scenario: Offer used once
- **WHEN** `accept tp "Jane Doe"` has been carried out and is run again without a new offer
- **THEN** the second command exits with status 1

#### Scenario: Someone asks to be brought to the bot
- **WHEN** an avatar sends the bot a request to be teleported to it
- **THEN** the operator log notes the request and who sent it, and the request waits (see `permission-requests`, "Accepting a request to be teleported"): the bot sends no offer unless `tprequest` is auto-accepted for that avatar or the operator runs `accept tprequest` or `sendtp`

#### Scenario: Latest offer without a name
- **WHEN** John Roe and then Jane Doe have offered the bot a teleport and `rslbot ctl accept tp` is run
- **THEN** the bot's avatar arrives at the place Jane Doe offered, and John Roe's offer is still remembered

#### Scenario: No offer at all
- **WHEN** `rslbot ctl accept tp` is run and no teleport offer is remembered
- **THEN** the command exits with status 1 saying no teleport offer waits, and nothing is sent

#### Scenario: Avatar by UUID
- **WHEN** Jane Doe has offered the bot a teleport and `rslbot ctl accept tp` is run with Jane Doe's UUID
- **THEN** the bot's avatar arrives at the place Jane Doe offered

#### Scenario: Name the grid does not know
- **WHEN** `rslbot ctl accept tp "Nobody Here"` is run while an offer from Jane Doe is remembered
- **THEN** the command exits with status 1 saying there is no offer from `Nobody Here`, without asking the grid about the name

#### Scenario: Deprecated alias
- **WHEN** Jane Doe has offered the bot a teleport and `rslbot ctl accepttp "Jane Doe"` or `rslbot ctl accepttp` is run
- **THEN** the command does what `accept tp` with the same argument does

#### Scenario: Offer by its number
- **WHEN** Jane Doe's offer waits as request 7, John Roe's as request 8, and `rslbot ctl accept tp '#7'` is run
- **THEN** the bot's avatar arrives at the place Jane Doe offered, and John Roe's offer is still remembered

#### Scenario: Declined offer
- **WHEN** Jane Doe has offered the bot a teleport, `rslbot ctl decline tp "Jane Doe"` has been carried out, and `rslbot ctl accept tp "Jane Doe"` is run
- **THEN** the command exits with status 1 saying there is no offer from Jane Doe, and the avatar stays where it is

### Requirement: Touch command
`touch <uuid> [--face <n>] [--at <u>,<v>]` SHALL make the avatar click the object with that UUID once, as a press followed at once by a release. A click SHALL say where it lands, as a viewer's does: the face of the prim, which is 0 unless `--face` gives another, a whole number from 0 to 8; the point on that face, which is its middle unless `--at` gives another, two numbers from 0 to 1 separated by a comma, across and up the face; and the place of the object in the region, as far as the bot knows it. The UUID of an inventory item that is attached to the bot's avatar (see `avatar-outfit`, "Knowing what is attached") SHALL stand for the root prim of that attachment when the bot has learned of no object with that UUID in the current region; the touch SHALL then be held to every rule that holds a touch of that attachment. It SHALL be answered with success once both have been handed to the simulator connection. It SHALL be answered with an error and send nothing when the argument is not a UUID, when `--face` or `--at` is given without what it takes, twice, or with a value outside its range, or when the bot has not learned of an object with that UUID in the current region and the UUID is not that of an item attached to the avatar. When the bot has not yet scanned the region (see "Object scan"), a `touch` with a UUID that is neither that of an object it knows nor that of such an item SHALL start the scan and wait up to 10 seconds for the object to be learned before answering.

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
- **WHEN** `rslbot ctl touch <uuid>` is run with the UUID of an inventory item that is not attached to the avatar
- **THEN** the command exits with status 1 saying the object is not known

#### Scenario: A script that asks which face was clicked
- **WHEN** `rslbot ctl touch <uuid>` names an object whose script acts only on a click that names a face
- **THEN** the script sees a click on face 0, at the middle of the face, and acts

#### Scenario: A row of a board
- **WHEN** `rslbot ctl touch <uuid> --face 2 --at 0.5,0.9` names a board whose script picks a row by where its face 2 was clicked
- **THEN** the script sees a click on face 2 at 0.5 across and 0.9 up

#### Scenario: Malformed place
- **WHEN** `rslbot ctl touch <uuid> --at 0.5` or `rslbot ctl touch <uuid> --face 12` is run
- **THEN** the command exits with status 1 naming the option and what it takes, and nothing is sent

