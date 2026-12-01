# Spec Delta

## ADDED Requirements

### Requirement: Teleport to a landmark
`tplm <landmark>` SHALL teleport the avatar to the place a landmark of its inventory points to. The landmark SHALL be given as one argument and found as `inventory-list` says ("Naming an inventory item or folder"). The command SHALL be answered with success, naming the region arrived in, when the avatar has arrived, and with an error giving the reason when the teleport fails or no outcome is known within 60 seconds of the request.

#### Scenario: By path
- **WHEN** `rslbot ctl tplm "Landmarks/Club entrance"` is run while the avatar is in `Target` and the landmark points into `Blue Lagoon`
- **THEN** the avatar is in `Blue Lagoon` at the landmark's place without a new login, and the command prints that it arrived in `Blue Lagoon`

#### Scenario: By UUID
- **WHEN** `rslbot ctl tplm <uuid>` is run with the UUID `rslbot ctl inventory` printed for the landmark `Club entrance`
- **THEN** the avatar is teleported to where `Club entrance` points

#### Scenario: Through a link
- **WHEN** `rslbot ctl tplm "Favorites/Club entrance"` names a link to the landmark `Landmarks/Club entrance`
- **THEN** the avatar is teleported to where `Landmarks/Club entrance` points

#### Scenario: Landmark in the region the avatar is in
- **WHEN** `rslbot ctl tplm` names a landmark that points to another place in the avatar's region
- **THEN** the avatar is at the landmark's place, still on the same simulator, and the command exits with status 0

#### Scenario: Place that is gone
- **WHEN** the grid reports that the teleport to the landmark failed, for instance because its region is no longer there
- **THEN** the command exits with status 1 with the grid's reason, and the avatar stays connected where it was

#### Scenario: No answer
- **WHEN** neither arrival nor failure is reported within 60 seconds of the request
- **THEN** the command exits with status 1 with a timeout reason

### Requirement: What tplm refuses
`tplm` SHALL be answered with an error, and SHALL send the simulator no teleport request, when it has no argument or more than one, when the landmark is not found, and when the item found is not a landmark; that error SHALL name the item and its type.

#### Scenario: Not a landmark
- **WHEN** `rslbot ctl tplm Objects/Radio` names an object
- **THEN** the command exits with status 1 saying that `Objects/Radio` is an object and not a landmark, and the avatar stays where it is

#### Scenario: Path not found
- **WHEN** `rslbot ctl tplm Landmarks/Nowhere` is run and the folder `Landmarks` has no item `Nowhere`
- **THEN** the command exits with status 1 saying which part of the path was not found

#### Scenario: No argument
- **WHEN** `rslbot ctl tplm` or `rslbot ctl tplm Landmarks Club` is run
- **THEN** the command exits with status 1, and the grid is asked nothing

### Requirement: tplm is a command that moves the avatar
`tplm` SHALL be held to every rule that this or another capability gives for `accept tp` as a command that moves the avatar: it needs the avatar in a region, it puts the bot in manual mode when it is carried out and leaves the mode alone when it is refused, and it does not count for `last_cmd` (see `placement-persist`). The rules about the offer that `accept tp` accepts do not apply to it.

#### Scenario: Between logins
- **WHEN** `rslbot ctl tplm Landmarks/Club` is run while the bot is waiting to log in again
- **THEN** it prints that the avatar is not connected to a region, exits with status 1, and the bot's placement mode does not change

#### Scenario: Staying where the landmark led
- **WHEN** the bot holds a place and sits there, `rslbot ctl tplm Landmarks/Club` is carried out, and an hour passes
- **THEN** the bot is in manual mode, the avatar is still where the landmark points, and the bot has not teleported or sat since

#### Scenario: Refused command
- **WHEN** `rslbot ctl tplm Objects/Radio` is refused while the bot is in holding mode
- **THEN** the bot stays in holding mode

#### Scenario: Home afterwards
- **WHEN** `rslbot ctl home` is run after a `tplm` put the bot in manual mode
- **THEN** the bot is in holding mode and returns the avatar to the held placement

### Requirement: Landmark teleports appear in the operator log
The bot SHALL write a line to its operator log for every `tplm` it carries out, naming the landmark by its name and UUID, for the outcome of that teleport, as for a `tp`, and for every `tplm` it refuses, with the reason.

#### Scenario: Reading the log after a landmark teleport
- **WHEN** the operator has run `tplm "Landmarks/Club entrance"` while the bot was holding a place
- **THEN** the log shows, in order, the teleport to the landmark `Club entrance` with its UUID, the switch to manual mode, and the outcome
