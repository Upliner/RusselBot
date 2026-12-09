## MODIFIED Requirements

### Requirement: Object scan
To touch an object the bot must have learned of it from the simulator. Until a scan has started in a region, the bot SHALL NOT send the simulator anything for the sake of learning objects, with one exception: the requests about the object the avatar has become seated on, which are the one `region-teleport` ("Know the current position") calls for and the one for its name (see "Status command"). Apart from those requests its traffic SHALL be what it is without the `touch` and `scan` commands and without RLV restrictions. A scan SHALL start when the avatar enters a region if `scan_distance` is configured, and otherwise at the first of these in that region: a `touch` command that names an object the bot does not know, a `scan` command (see `area-scan`), an RLV restriction that has to be applied to an object the bot does not know (see `rlv-restrictions`, "Objects the bot does not know"), or a lookup of objects a handler makes (see `value-lists`, "The lookup of the objects nearby", and `bot-events`, "The lookup of an object" and "The lookup of an object nearby"). A restriction that is kept and has nothing to be applied to SHALL NOT start a scan. From the start of a scan until the avatar leaves the region the bot SHALL ask the simulator to describe every object it mentions without describing, and SHALL remember the objects described. The distance within which the simulator is asked to mention objects SHALL be `scan_distance` when configured and 32 metres otherwise, or the largest distance a `scan` command has named in that region when that is more (see `area-scan`, "Scan distance"). What the bot has learned in a region, and a distance a `scan` command raised there, SHALL be forgotten when the avatar leaves it or the session is lost.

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
