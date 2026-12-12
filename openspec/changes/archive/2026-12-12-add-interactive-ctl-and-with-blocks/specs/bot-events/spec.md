# Spec Delta

## MODIFIED Requirements

### Requirement: Session events
The bot SHALL fire `session:login`, with `region`, a `string`: the region's name, when the avatar is in a region for the first time after a login. It SHALL fire `session:lost`, with `reason`, a `string`, when a session ends that the bot did not end itself. A session that ends while the bot logs out SHALL fire no `session:lost`, and a confirmed logout SHALL fire no event.

#### Scenario: Login
- **WHEN** the bot logs in and the avatar is in `Target`
- **THEN** one `session:login` event fires with `region` as `Target`

#### Scenario: Kicked
- **WHEN** the avatar is logged off the grid
- **THEN** one `session:lost` event fires whose `reason` says so, and a `session:login` event when the bot has logged in again

#### Scenario: Nothing to send with
- **WHEN** a handler for `session:lost` has the action `im "Rig Owner" lost` and the session is lost
- **THEN** the `im` is refused since the avatar is not connected, the action has failed, and the handler stays enabled

#### Scenario: Stopped
- **WHEN** `rslbot ctl shutdown` is run and the logout is confirmed
- **THEN** neither a `session:lost` nor any other `session` event fires

#### Scenario: A teleport is no login
- **WHEN** the avatar teleports from `Target` to `Home`
- **THEN** no `session:login` event fires

