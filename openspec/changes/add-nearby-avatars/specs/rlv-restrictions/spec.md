## MODIFIED Requirements

### Requirement: Restrictions on scans change nothing else
The restrictions of the six requirements above SHALL change nothing but the two scans and the list `$nearby.avatars` (see "The avatars nearby as a list"): the message log, `status`, `friends`, `profile`, `im` and every other command SHALL do what they do without them, also for an avatar that is hidden. A `scan` that is the exempt command of an override (see "Override exempts one command") SHALL be answered as with no restriction kept.

#### Scenario: Message log
- **WHEN** a collar holds `shownames` and Jane Doe says something in local chat
- **THEN** the message is recorded with her name and her UUID as without the restriction

#### Scenario: Profile and friends
- **WHEN** a collar holds `shownames`, `shownearby` and `showminimap`, and `rslbot ctl profile Jane Doe` and `rslbot ctl friends` are run
- **THEN** both are answered as without the restrictions

#### Scenario: Override
- **WHEN** a collar holds `shownearby` and `shownames`, and `rslbot ctl rlv mode override` and then `rslbot ctl scan avatars` are run
- **THEN** the avatars are listed with their UUIDs and names, and `rlv status` then prints `rlv: on`

#### Scenario: Only one
- **WHEN** `rslbot ctl scan avatars` is then run once more
- **THEN** it is refused naming `shownearby`

#### Scenario: The list of a handler
- **WHEN** a collar holds `shownearby`, a handler for `im:avatar` has the tests `$ev.sender in $friends` and `$ev.sender not in $nearby.avatars.quick()`, and Jane Doe, a friend, sends the avatar a message
- **THEN** the first test holds as without the restriction, and the second does not hold

## ADDED Requirements

### Requirement: The avatars nearby as a list
`$nearby.avatars` of `value-lists` SHALL be unknown while `shownearby` is in force, and while any avatar it would hold is hidden as "Avatars hidden from the scans" says: the list SHALL NOT be given without the hidden ones. A handler's test SHALL be held to this as the bot's own doing is, and `rlv mode override` SHALL exempt nothing of it. While RLV is off nothing SHALL be hidden. `showminimap` SHALL NOT change the list.

#### Scenario: The nearby list held
- **WHEN** a collar holds `shownearby`, Jane Doe is in the region, and a handler for `im:avatar` has the test `$ev.sender in $nearby.avatars`
- **THEN** `$nearby.avatars.ready()` is `false`, and the test does not hold for her message

#### Scenario: One hidden avatar
- **WHEN** a collar holds `shownames` and `shownames:<jane>`, and Jane Doe and John Roe are in the region
- **THEN** the list is unknown, and neither `$ev.sender in $nearby.avatars` nor `$ev.sender not in $nearby.avatars` holds for a message of Jane Doe, whose name is not hidden

#### Scenario: Nobody hidden
- **WHEN** a collar holds `shownames` and `shownames:<jane>`, and Jane Doe is the only other avatar in the region
- **THEN** the list is ready, and `$ev.sender in $nearby.avatars` holds for her message

#### Scenario: Nobody there to hide
- **WHEN** a collar holds `shownametags` and the simulator's list names no avatar but the bot's own
- **THEN** the list is ready and holds nothing

#### Scenario: Hidden once someone arrives
- **WHEN** a collar holds `shownames`, the list is ready with nobody in it, and John Roe arrives in the region
- **THEN** the list is unknown from the simulator's next list on

#### Scenario: Override exempts nothing
- **WHEN** a collar holds `shownearby`, `rslbot ctl rlv mode override` has been carried out, and Jane Doe sends the avatar a message
- **THEN** the test `$ev.sender in $nearby.avatars` does not hold for it, and `rlv status` then still prints `rlv: override`

#### Scenario: RLV off
- **WHEN** a collar holds `shownearby` and `shownames`, `rslbot ctl rlv mode off` is run, and Jane Doe, who is in the region, sends the avatar a message
- **THEN** the test `$ev.sender in $nearby.avatars` holds for it

#### Scenario: The minimap
- **WHEN** a collar holds `showminimap` and nothing else
- **THEN** the list is ready as without the restriction
