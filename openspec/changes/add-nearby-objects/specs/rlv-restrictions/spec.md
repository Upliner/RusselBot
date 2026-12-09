## ADDED Requirements

### Requirement: The objects nearby as a list
`$nearby.objects` of `value-lists`, with a `scan()` or without, and the lookup of an object of `bot-events` SHALL be held to the vision limit as `scan objects` is (see "Object scan within the vision limit"): the list reaches no further than the avatar sees, and an object beyond that is not described to a handler. The `owner` of an object they give SHALL be absent where the listing of `scan objects` writes `?` for it (see "Owners hidden from the object scan").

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
