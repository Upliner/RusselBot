# Spec Delta

## MODIFIED Requirements

### Requirement: Forced movement and the held placement
A forced movement is one of `@sit`, `@sitground`, `@unsit` and `@tpto` with the param `force` that the bot has accepted and begun to carry out. A command that is refused SHALL change neither the placement mode nor the held placement.

While the RLV persist setting is `drop`, every forced movement SHALL put the bot in manual mode before it acts, as the control-socket command it is carried out as does, and nothing more happens: the bot stays in manual mode, and the held placement stays what it was, for `home` to return to.

While the setting is `follow`, the result of a forced movement SHALL become the held placement, through persists carried out exactly as the `persist` command with these arguments would be (see `placement-persist`):

| Forced movement | Persist | When |
|---|---|---|
| `@sit:<uuid>=force` | `persist cur <uuid>` | when the sit has been handed to the simulator connection |
| | `persist cur cur` | when the simulator has confirmed the avatar seated on the held object and its seated position is known |
| `@sitground=force` | `persist cur ground` | when the ground sit has been handed to the simulator connection |
| `@unsit=force` | `persist cur stand` | when the stand has been handed to the simulator connection |
| `@tpto:...=force` | `persist cur stand` | when the avatar has arrived |

A followed `@sit` SHALL be carried out as the `sit` command it is and SHALL NOT put the bot in manual mode. Its first persist makes the place the avatar is at and the named object the held placement and puts the bot in holding mode, and from then on the bot seats the avatar as it does on any held seat (see `presence-reconciler`): when the forced sit fails it tries again with growing delays, and nothing of the earlier held placement is kept. A followed `@sit` that is refused, as the `sit` command would be or for an option that is not a UUID, SHALL persist nothing. When its first persist is refused, because the object is known to be in another region, the bot SHALL keep the placement mode and the held placement it had and note the reason in the operator log. Its second persist replaces the location with where the avatar sits and the sit state with the prim the simulator named. The bot SHALL wait for the seated position for at most 10 seconds after the sit was confirmed and then carry the second persist out with the position it has, saying so in the log, as it does for the config's setting. A session loss before the avatar is seated SHALL NOT cancel the second persist.

A followed `@sitground`, `@unsit` or `@tpto` SHALL put the bot in manual mode before it acts, so that the bot does not work against it, and its persist puts the bot in holding mode again. When that persist cannot be carried out, the bot SHALL stay in manual mode and note the reason in the operator log. When a followed `@tpto` does not end well, because the teleport fails or the session is lost before the avatar has arrived, the bot SHALL NOT persist anything and SHALL return to the placement mode it was in before the forced movement, with the held placement unchanged.

Every persist of a followed forced movement SHALL be carried out whichever placement mode the bot was in before: a bot that held nothing holds the result from then on. Each counts as a persist for `last`, as one carried out for the config's setting does.

When a `stand`, `unsit`, `sit`, `tp`, `requesttp`, `accepttp`, `persist` or `home` command of the operator is carried out before a followed forced movement has had its last persist, that command's own rules SHALL apply and nothing more SHALL be persisted for the forced movement; what a first persist has made the held placement stays so. The same holds when another forced movement is accepted before then; when the earlier one was a `@tpto`, the mode to return to after a failure SHALL be the one from before that `@tpto`.

The other force commands (`@detach`, `@remattach`, `@remoutfit`, `@detachme`) and the queries SHALL NOT change the placement mode or the held placement under either value.

#### Scenario: Dropped
- **WHEN** the bot holds a chair in `Target` and sits on it, the setting is `drop`, and an object the avatar owns says `@unsit=force` to its owner
- **THEN** the avatar stands, `status` shows `mode: manual` and the chair still on its `persist` line, and `rslbot ctl home` seats the avatar on the chair again

#### Scenario: Following a forced sit
- **WHEN** the bot holds a chair and sits on it, the setting is `follow`, and an object the avatar owns says `@sit:<bench>=force` to its owner
- **THEN** the forced sit is handed to the simulator, `status` then shows `mode: holding` with the place the avatar is at and the bench's UUID on its `persist` line, and the avatar is seated on the bench; once the seated position is known the `persist` line shows that position and the prim the simulator named; and the bot sits on the bench again when the avatar is unseated

#### Scenario: Seated position not known in time
- **WHEN** a followed `@sit` has seated the avatar and the simulator does not describe the seat within 10 seconds
- **THEN** the second persist is carried out with the position the bot has, and the log says so

#### Scenario: Following a forced stand
- **WHEN** the bot holds a chair and sits on it, the setting is `follow`, and an object the avatar owns says `@unsit=force` to its owner
- **THEN** the avatar stands, the held sit state is `stand`, the bot is in holding mode, and it does not sit the avatar down again

#### Scenario: Following a ground sit
- **WHEN** the setting is `follow` and an object the avatar owns says `@sitground=force` to its owner
- **THEN** the held sit state is `ground`

#### Scenario: Following a forced teleport
- **WHEN** the bot holds a place in `Target`, the setting is `follow`, and an object the avatar owns says `@tpto:Home/100/120/30=force` to its owner
- **THEN** once the avatar has arrived the bot holds where it arrived in `Home` with sit state `stand`, and teleports back there when the avatar is later moved to another region

#### Scenario: Following from manual mode
- **WHEN** the config has no `persist` setting, the bot is in manual mode, the setting has been switched to `follow`, and an object the avatar owns says `@sit:<bench>=force` to its owner
- **THEN** the bot is in holding mode at once, holds the bench, and seats the avatar on it

#### Scenario: Forced sit that fails while following
- **WHEN** the bot holds a chair and sits on it, the setting is `follow`, and an object the avatar owns says `@sit:<uuid>=force` to its owner, naming no object in the region
- **THEN** the bot holds that UUID with the place the avatar was at, no longer holds the chair, and keeps attempting the sit as the backoff allows

#### Scenario: Forced sit on an object elsewhere
- **WHEN** the avatar sat on a bench in `Target` earlier in this run and is now in `Home`, the setting is `follow`, and an object the avatar owns says `@sit:<bench>=force` to its owner
- **THEN** the forced sit is handed to the simulator and fails there, the operator log names `Home` and `Target` as the reason nothing is held, and the placement mode and the held placement are what they were

#### Scenario: Operator steps in before the avatar is seated
- **WHEN** the setting is `follow`, an object the avatar owns says `@sit:<bench>=force` to its owner, and `rslbot ctl stand` is carried out before the avatar is seated
- **THEN** the bot is in manual mode, its `persist` line still shows the bench with the place the avatar was at, and no persist follows when the avatar sits somewhere later

#### Scenario: Session lost before the avatar is seated
- **WHEN** a followed `@sit` has been accepted and the session is lost before the simulator has confirmed the sit
- **THEN** after the next login the bot sits on the held object, and carries out the second persist once the seated position is known

#### Scenario: Forced teleport that fails while following
- **WHEN** the bot is in manual mode, the setting is `follow`, and an object the avatar owns says `@tpto:Nowhere/128/128/25=force` to its owner, the grid having no such region
- **THEN** the bot is in manual mode and its held placement is unchanged

#### Scenario: Operator steps in during a teleport
- **WHEN** the setting is `follow`, an object the avatar owns says `@tpto:Home/100/120/30=force` to its owner, and `rslbot ctl tp 128 128 25 Target` is carried out before the avatar has arrived
- **THEN** the bot is in manual mode after the operator's teleport and the held placement is what it was before both

#### Scenario: Home after following
- **WHEN** a forced sit on a bench has been followed, the operator then ran `rslbot ctl tp 128 128 25 Home`, and runs `rslbot ctl home`
- **THEN** the bot returns to the bench and sits on it

#### Scenario: Detaching changes nothing
- **WHEN** the bot holds a place, the setting is `follow`, and an object the avatar owns says `@detach:left hand=force` to its owner
- **THEN** the placement mode and the held placement are what they were

#### Scenario: Forced sit that is refused while following
- **WHEN** the setting is `follow`, a collar holds `sit`, and another object the avatar owns says `@sit:<bench>=force` to its owner
- **THEN** the sit is refused naming `sit` and the collar, and the placement mode and the held placement are what they were
