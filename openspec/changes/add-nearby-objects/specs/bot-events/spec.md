## ADDED Requirements

### Requirement: Placement and distance of an object
An `Object` SHALL have the lazy fields `placement`, a `Placement`, and `distance`, a `float`. `placement` SHALL be `hud` for what is on the HUD of the bot's avatar, `worn` for what it wears elsewhere, `worn_by` for what another avatar wears and `in_world` for an object in the region. `distance` SHALL be the metres from the avatar (see `area-scan`, "Where an object is"). Both SHALL be ready on an element of `$nearby.objects`, and looked up on any other object (see "The lookup of an object").

#### Scenario: An object in the world
- **WHEN** a bench 3.24 metres from the avatar sends it a message and a handler for `im:object` reads `$ev.sender.placement` and `$ev.sender.distance`
- **THEN** the values are `in_world` and 3.24

#### Scenario: A HUD and something worn
- **WHEN** a HUD the bot's avatar wears and a radio on its hand each send the avatar a message
- **THEN** the placement is `hud` for the one and `worn` for the other, and the distance of both is 0

#### Scenario: Worn by another
- **WHEN** a collar Jane Doe wears, 4 metres from the avatar, sends it a message
- **THEN** the placement is `worn_by` and the distance 4, that of Jane Doe

#### Scenario: A child prim
- **WHEN** the cushion of a chair, a child prim, sends the avatar a message
- **THEN** the placement is `in_world`, and the distance is that of the chair's root prim

#### Scenario: Not ready as the event arrives
- **WHEN** a handler reads `$ev.sender.distance.quick()` of an object's message
- **THEN** the value is null, and nothing is asked of the simulator

#### Scenario: An object that does not say which it is
- **WHEN** an object gives the avatar a notecard, and a handler reads `$ev.sender.placement` of the offer, which carries no UUID
- **THEN** nothing is asked, and the value is absent

### Requirement: The lookup of an object
The bot SHALL look up what the simulator has described of an object, its placement and its distance, by the object's UUID. It SHALL be answered at once where the simulator has described the object. Otherwise the bot SHALL start the object scan of the region where none has started and answer when the object is described. The lookup SHALL have failed when the surroundings have settled without the object, after 5 seconds, without a session, and when the avatar is in no region or leaves it.

#### Scenario: Described already
- **WHEN** the object scan runs in the region and a bench 5 metres away, which the simulator has described, sends the avatar a message
- **THEN** a handler that reads `$ev.sender.distance` has the value at once, and nothing is asked of the simulator

#### Scenario: The first read in a region
- **WHEN** `scan_distance` is not configured, nothing has started the object scan, and a handler reads `$ev.sender.placement` of a message from a bench 5 metres away
- **THEN** the bot starts the scan, and the value is `in_world` once the simulator has described the bench

#### Scenario: An object that is not around
- **WHEN** an object in another region sends the avatar a message and a handler reads `$ev.sender.distance`
- **THEN** the lookup has failed once the simulator has described nothing new for 3 seconds, with the reason that the simulator has described no such object within the distance of the object scan

#### Scenario: A region that does not settle
- **WHEN** the simulator keeps describing new objects and has not described the object within 5 seconds
- **THEN** the lookup has failed, with the time limit as the reason

#### Scenario: No properties asked
- **WHEN** an object is looked up by its UUID
- **THEN** the bot asks the simulator for no properties for it

#### Scenario: Once for an event
- **WHEN** a handler reads `$ev.sender.placement` in its filter and `$ev.sender.distance` in its action
- **THEN** the object is looked up once, and both values are of that lookup

#### Scenario: Asked again for a later event
- **WHEN** the lookup failed for one message and the object has come within reach before its next
- **THEN** the second message's lookup is answered with the object as it is described then
