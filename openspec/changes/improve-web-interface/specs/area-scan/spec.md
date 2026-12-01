# Spec Delta

## MODIFIED Requirements

### Requirement: Scan command
`scan [objects] [<distance>] [<filter>...]` SHALL be answered with success and a text of one line for each object within the distance of the avatar that the simulator has described to the bot, or with success and no text when there is none. Unless a switch says otherwise (see "Attachments and child prims" and "Prims of one object or avatar"), the objects listed SHALL be the root prims of objects in the world: no avatar, no tree or grass, nothing an avatar wears, and no child prim of a linkset.

The word `objects` as the first argument SHALL change nothing: `scan objects` followed by any arguments SHALL be the same command as `scan` followed by those arguments. A `scan` whose first argument is `avatars` is the command of `avatar-scan`; it is not a `scan` command where this capability or another speaks of one, and no requirement of this capability applies to it.

#### Scenario: Objects around the avatar
- **WHEN** a bench stands 3 metres and a lamp 10 metres from the avatar and `rslbot ctl scan` is run
- **THEN** the output has one line for the bench and one for the lamp, the bench first, and the command exits with status 0

#### Scenario: Nothing nearby
- **WHEN** `rslbot ctl scan 5` is run and no object is within 5 metres of the avatar
- **THEN** the command exits with status 0 and prints nothing

#### Scenario: A linkset is one object
- **WHEN** a chair made of four linked prims stands beside the avatar and `rslbot ctl scan` is run
- **THEN** the output has one line for the chair, with the UUID of its root prim

#### Scenario: Avatars, plants and what avatars wear
- **WHEN** another avatar wearing a hat stands beside a tree, both within the distance, and `rslbot ctl scan` is run
- **THEN** the output has no line for the avatar, the hat or the tree

#### Scenario: The word objects
- **WHEN** `rslbot ctl scan objects 20 -n bench` and `rslbot ctl scan 20 -n bench` are run one after the other while nothing around the avatar changes
- **THEN** both print the same lines

#### Scenario: Objects without anything else
- **WHEN** `rslbot ctl scan objects` is run
- **THEN** it lists what `rslbot ctl scan` lists

## ADDED Requirements

### Requirement: Prims of one object or avatar
`--of <uuid>` SHALL list only the prims directly under the thing with that UUID: the child prims of the linkset whose root prim it is, or, for an avatar, the root prims of what that avatar wears. The thing itself SHALL NOT be listed, and `-a` and `-c` SHALL change nothing of such a listing. It SHALL be a filter as the others are: the distance and every other filter given have to be met as well, and the bot SHALL ask the simulator for the properties only of the prims that pass it.

#### Scenario: Parts of a linkset
- **WHEN** a chair made of four linked prims stands 3 metres from the avatar and `rslbot ctl scan --of <uuid>` is run with the UUID of its root prim
- **THEN** the output has three lines, one for each child prim with its own UUID, name and description, the distance `3.0` and `child` in its flags, and no line for the root prim

#### Scenario: What one avatar wears
- **WHEN** Jane Doe wears a hat and a collar of three prims, John Roe beside her wears a watch, and `rslbot ctl scan --of <uuid>` is run with Jane Doe's UUID
- **THEN** the output has two lines, for the root prims of the hat and of the collar, each with `attachment` in its flags, and none for the collar's child prims or for the watch

#### Scenario: Parts of an attachment
- **WHEN** `rslbot ctl scan --of <uuid>` is run with the UUID of the root prim of that collar
- **THEN** the output has a line for each of the collar's two child prims, with `attachment,child` at the end of its flags

#### Scenario: The bot's own avatar
- **WHEN** the bot's avatar wears a radio and a HUD and `rslbot ctl scan --of <uuid>` is run with the avatar's own UUID
- **THEN** the root prims of the radio and of the HUD are listed with the distance `0.0`

#### Scenario: Object of one prim
- **WHEN** `rslbot ctl scan --of <uuid>` names an object that is a single prim, or a child prim
- **THEN** the command exits with status 0 and prints nothing

#### Scenario: UUID of nothing here
- **WHEN** `rslbot ctl scan --of <uuid>` is run with a UUID that no object and no avatar the simulator has described has
- **THEN** the command exits with status 0 and prints nothing

#### Scenario: With another filter
- **WHEN** a vendor's child prims are `Buy`, which handles touches, and `Frame`, which does not, and `rslbot ctl scan -t --of <uuid>` is run with the vendor's UUID
- **THEN** only the line of `Buy` is printed, and the bot has asked the simulator for the properties of `Buy` and not of `Frame`

#### Scenario: Beyond the distance
- **WHEN** a chair stands 50 metres from the avatar and `rslbot ctl scan 20 --of <uuid>` is run with its UUID
- **THEN** nothing is printed, and `rslbot ctl scan 60 --of <uuid>` lists its child prims

#### Scenario: With positions
- **WHEN** a chair's root prim is at 50, 60, 22 and `rslbot ctl scan --position --of <uuid>` is run with its UUID
- **THEN** every line has eight fields, with `50,60,22` as the third

### Requirement: An attached inventory item for --of
For `--of`, the UUID of an inventory item that is attached to the bot's avatar (see `avatar-outfit`, "Knowing what is attached") SHALL stand for the root prim of that attachment when the bot has learned of no object and no avatar with that UUID in the current region, as it does for `touch` (see `avatar-commands`, "Touch command").

#### Scenario: Parts of an attachment by its inventory item
- **WHEN** the avatar wears the object `Radio`, whose child prims are `Volume up` and `Case`, and `rslbot ctl scan --of <uuid>` is run with the UUID `rslbot ctl inventory -a` printed for `Radio`
- **THEN** the lines of `Volume up` and `Case` are printed, with the distance `0.0` and `attachment,child` at the end of their flags

#### Scenario: Inventory item that is not attached
- **WHEN** `rslbot ctl scan --of <uuid>` is run with the UUID of an inventory item that is not attached to the avatar
- **THEN** the command exits with status 0 and prints nothing

### Requirement: Arguments --of refuses
`scan` SHALL be answered with an error, and SHALL send and change nothing, when `--of` is the last argument, when what follows it is not a UUID, or when `--of` is given more than once. `scan avatars` SHALL refuse `--of` as it refuses every argument that starts with `-`.

#### Scenario: Not a UUID
- **WHEN** `rslbot ctl scan --of chair` is run
- **THEN** the command exits with status 1 saying that `--of` takes the UUID of an object or an avatar, and the simulator is asked nothing

#### Scenario: Without its UUID
- **WHEN** `rslbot ctl scan 20 --of` is run
- **THEN** the command exits with status 1 saying `--of` takes a UUID

#### Scenario: Twice
- **WHEN** `rslbot ctl scan --of <uuid> --of <uuid>` is run with two UUIDs
- **THEN** the command exits with status 1 and lists nothing

#### Scenario: Not for avatars
- **WHEN** `rslbot ctl scan avatars --of <uuid>` is run
- **THEN** the command exits with status 1 naming `--of`
