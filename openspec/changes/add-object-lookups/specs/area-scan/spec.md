## MODIFIED Requirements

### Requirement: What a scan asks for
For the sake of a `scan` the bot SHALL ask the simulator for the properties only of prims that are within the distance and meet the flag filters and switches of that command, and only of those whose properties it does not have. Without a `scan` command and without a lookup of the objects nearby a handler makes, which asks for those of its own list only (see `value-lists`, "The lookup of the objects nearby"), and without a lookup of an object nearby, which by a name asks as that of the list does and by a UUID for those of the one object (see `bot-events`, "How an object nearby is looked up"), the bot SHALL NOT ask for the properties of objects, the seat excepted (see `avatar-commands`, "Status command"). It SHALL ask for owners' names through the name service the message log uses.

#### Scenario: Only what the command reaches
- **WHEN** `scan_distance = 256` is configured and `rslbot ctl scan 10` is run
- **THEN** the bot asks for the properties of the objects within 10 metres and of no other

#### Scenario: No scan command
- **WHEN** `scan_distance = 64` is configured and no `scan` command is given
- **THEN** the bot asks the simulator for the properties of no object but the one the avatar is seated on

#### Scenario: Owners' names
- **WHEN** the objects listed belong to two avatars
- **THEN** the name service is asked for those two avatars and for no other

#### Scenario: A handler's list
- **WHEN** `scan_distance = 256` is configured and a handler reads `${nearby.objects.scan(10).count()}`
- **THEN** the bot asks for the properties of the root prims within 10 metres and of what its own avatar wears, and of no other prim

#### Scenario: One object by its UUID
- **WHEN** `scan_distance = 256` is configured, the simulator has described 200 prims, and a handler reads `${nearby.objects.by_uuid($params.box).name}`
- **THEN** the bot asks for the properties of the prim of that UUID and of no other

#### Scenario: One object by its name
- **WHEN** `scan_distance = 256` is configured and a handler reads `${nearby.objects.scan(10).by_name("Radio box")}`
- **THEN** the bot asks for the properties of the root prims within 10 metres and of what its own avatar wears, as far as it lacks them, and of no other prim
