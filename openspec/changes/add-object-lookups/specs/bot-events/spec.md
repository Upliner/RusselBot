## ADDED Requirements

### Requirement: The lookup of an object nearby
The bot SHALL look an object around the avatar up by a name and by a UUID, as far as the object scan of the region reaches or within a distance. By a name it SHALL find the nearest object of `$nearby.objects` whose whole name it is, whatever the case of its letters and the blanks around it. By a UUID it SHALL find the object of that UUID that the simulator has described, whatever it is. It SHALL find an `Object` with its `uuid`, `name`, `owner`, `placement` and `distance`.

#### Scenario: By its name
- **WHEN** an object named `Radio box` stands 4 metres from the avatar and the object named `Radio box` is looked up
- **THEN** the lookup finds it, with its UUID, the name `Radio box`, its owner, the placement `in_world` and the distance 4

#### Scenario: Whatever the case
- **WHEN** the object named `radio box`, or ` RADIO BOX ` with blanks around it, is looked up
- **THEN** the lookup finds `Radio box`

#### Scenario: The whole name
- **WHEN** the object named `Radio` is looked up and only `Radio box` stands near the avatar
- **THEN** the lookup has failed

#### Scenario: The nearest of two
- **WHEN** two objects named `Radio box` stand 4 and 12 metres from the avatar, and the bot has both with their names
- **THEN** the lookup finds the one 4 metres away

#### Scenario: Something the avatar wears
- **WHEN** the avatar wears a HUD named `Remote` and the object named `remote` is looked up
- **THEN** the lookup finds the HUD, with the placement `hud` and the distance 0

#### Scenario: What another avatar wears, by its name
- **WHEN** Jane Doe wears a collar named `Collar` and the object named `Collar` is looked up
- **THEN** the lookup has failed: the collar is no object of `$nearby.objects`

#### Scenario: A child prim, by its UUID
- **WHEN** the button of a door, a child prim named `Open`, is looked up by its UUID
- **THEN** the lookup finds it, with the name `Open`, the placement `in_world` and the distance of the door's root prim

#### Scenario: What another avatar wears, by its UUID
- **WHEN** the collar Jane Doe wears is looked up by its UUID
- **THEN** the lookup finds it, with the placement `worn_by`

#### Scenario: Within a distance
- **WHEN** `scan_distance` is not configured and the object named `Sign`, which stands 80 metres away, is looked up within 96 metres
- **THEN** the bot asks the simulator to describe objects within 96 metres, and the lookup finds the sign

#### Scenario: Beyond the distance
- **WHEN** a lamp stands 20 metres from the avatar and is looked up within 10 metres, by its name or by its UUID
- **THEN** the lookup has failed

### Requirement: How an object nearby is looked up
The lookup SHALL be answered at once where the bot has the object: described by the simulator, within the distance, and with its properties. Otherwise the bot SHALL start the object scan and raise its distance as a lookup of the list does, SHALL ask for the properties the list lacks where it looks up by a name and for those of the one object where by a UUID, and SHALL answer as soon as it has the object. It SHALL NOT wait for the name of the owner.

#### Scenario: Known already
- **WHEN** `$nearby.objects` was looked up a minute ago and the object named `Radio box` is looked up
- **THEN** the lookup is answered at once, and the simulator is asked nothing

#### Scenario: The first lookup in a region
- **WHEN** `scan_distance` is not configured, nothing has started the object scan in the region, and the object named `Radio box` is looked up
- **THEN** the bot starts the scan within 32 metres and asks for the properties of the objects described, and the lookup is answered when the simulator has named the box, though other objects are not named yet

#### Scenario: Before the list is complete
- **WHEN** two objects named `Radio box` stand 4 and 12 metres away, the bot has neither, and the simulator names the further one first
- **THEN** the lookup finds the further one, the nearest of those the bot has when it is answered

#### Scenario: A UUID the simulator has described
- **WHEN** `scan_distance = 64` is configured, the simulator has described a bench the bot has no properties of, and the bench is looked up by its UUID
- **THEN** the bot asks for the properties of the bench and of no other prim, and the lookup is answered when they come

#### Scenario: A UUID not described yet
- **WHEN** nothing has started the object scan in the region and an object 5 metres away is looked up by its UUID
- **THEN** the bot starts the scan, asks for the object's properties once the simulator has described it, and answers when they come

#### Scenario: One lookup for two
- **WHEN** two handlers have the bot look up the object named `Radio box` for one event
- **THEN** the properties are asked once, and both are told when the box is found

### Requirement: A lookup of an object nearby that fails
A lookup by a name SHALL have failed when the list within its distance is complete without an object of the name, and one by a UUID when the surroundings have settled without the object. Both SHALL have failed after 30 seconds, without a session, while the avatar is in no region, and when it leaves the region; and SHALL fail at once, asking nothing, for a name that is empty or longer than 63 bytes and for a distance out of 1 to 1024 metres. A failure SHALL NOT be remembered.

#### Scenario: No object of the name
- **WHEN** the object named `No such thing` is looked up in a region where nothing has started the object scan
- **THEN** the lookup has failed once the surroundings have settled and every object of the list is named, with the reason that no object within 32 metres has that name

#### Scenario: Nothing of the name, with the list known
- **WHEN** `$nearby.objects` was looked up a minute ago, nothing has changed, and the object named `No such thing` is looked up
- **THEN** the lookup has failed within a second, and the simulator is asked for no properties

#### Scenario: A UUID that is not around
- **WHEN** an object of another region is looked up by its UUID
- **THEN** the lookup has failed once the simulator has described nothing new for 3 seconds, with the reason that it has described no such object within the distance

#### Scenario: A simulator that does not finish
- **WHEN** the simulator has not named every object of the list within 30 seconds, and none it has named has the name
- **THEN** the lookup has failed, with the time limit as the reason

#### Scenario: A text that is no name
- **WHEN** the object named with a text of 70 letters, or with an empty text, is looked up
- **THEN** the lookup fails at once, and the simulator is asked nothing

#### Scenario: Teleported away while waiting
- **WHEN** an object is waited for and the avatar is teleported to another region
- **THEN** the lookup has failed, with the reason that the avatar left the region

#### Scenario: No session
- **WHEN** an object is looked up while there is no session
- **THEN** the lookup fails at once

#### Scenario: Asked again for a later event
- **WHEN** the lookup of `Radio box` failed for one event and a box of that name has been rezzed before the next
- **THEN** the second lookup asks the simulator again and finds the box

#### Scenario: The next region
- **WHEN** `Bell` was found in one region and the avatar has arrived in another that has a `Bell` of its own
- **THEN** a lookup there finds the bell of that region
