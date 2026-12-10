## ADDED Requirements

### Requirement: Handlers for attachments restored
A handler for `attachments_restored` that is enabled after the event fired in the current login SHALL be handed that event once, when it is enabled: the same event, with the `time`, `missing` and `compared` it fired with, to that handler alone, through its filter, pause and rate limit as any event. Each such enabling SHALL hand it once more. Enabling before the event fired in the current login, or while there is no session, SHALL hand nothing; the handler is handed the event when it fires.

#### Scenario: Enabled before the login
- **WHEN** the head of the startup script makes and enables `hud` for `attachments_restored` with the action `touch <item uuid> --prim Play`
- **THEN** `hud` acts once, when the event fires after the login, and the prim `Play` of the HUD is touched

#### Scenario: Enabled after it fired
- **WHEN** `attachments_restored` fired 5 minutes ago in this login, and `rslbot ctl handler late enable` is run for `late`, a handler for `attachments_restored` with the action `say outfit complete`
- **THEN** the avatar says `outfit complete` right after the handler is enabled, and no other handler for `attachments_restored` acts again

#### Scenario: Enabled again
- **WHEN** `late` acted on the event at its enabling, is disabled, and is enabled again in the same login
- **THEN** `late` is handed the event once more

#### Scenario: Enabled before it fired
- **WHEN** `early` for `attachments_restored` is enabled 2 seconds after the login, and the event fires 8 seconds later
- **THEN** `early` is handed the event once, when it fires, and nothing at its enabling

#### Scenario: A filter on what is missing
- **WHEN** `hud` for `attachments_restored` has the test `$ev.missing not contains <item uuid>`, and the event fires with the HUD's item in `missing`
- **THEN** `hud` does not act, at the firing or at a later enabling in the same login

#### Scenario: A new login
- **WHEN** the session is lost after `attachments_restored` fired, and `late` is enabled before the new login's event has fired
- **THEN** `late` is handed nothing at its enabling, and is handed the new login's event when it fires
