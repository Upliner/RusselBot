## MODIFIED Requirements

### Requirement: Acceptances that RLV switches on
While a holder holds `accepttp` without an option, the bot SHALL accept every teleport offer by itself, and while a holder holds `accepttp:<uuid>`, every offer of that avatar: as it accepts an offer under the auto-accept rules (see `permission-requests`, "Accepting a request"), whatever the rules and exceptions of `tp` are, and going to manual mode in the same way. `tplure` and a seated `unsit` come first, as "Teleports and teleport offers" says; an offer that a seated `unsit` keeps the bot from accepting SHALL wait for the operator.

While a holder holds `accepttprequest` without an option, the bot SHALL answer every request of an avatar to be teleported to the bot's avatar by sending that avatar a teleport offer, as `sendtp` does and without a message, and while a holder holds `accepttprequest:<uuid>`, every request of that avatar. `tprequest` comes first. The placement mode SHALL NOT change.

While `acceptpermission` is in force, the kinds `attach` and `controls` SHALL count as auto-accepted for every script permission request, whatever their rules and exceptions are: the bot SHALL accept by itself a request that asks for nothing but those two, and for a request that asks for another permission too the handler of the rules SHALL read them as granted (see `permission-requests`, "Script requests for several permissions"). While `denypermission` is in force, a script permission request that has the kind `attach` or `controls` SHALL NOT be accepted, by itself or with `accept`, and SHALL NOT be kept; `denypermission` comes before `acceptpermission`.

#### Scenario: Teleport offers accepted
- **WHEN** a collar holds `accepttp:<jane>`, the config has no `perms` table, and Jane Doe offers the bot a teleport
- **THEN** the bot's avatar arrives at the place Jane Doe offered, and the bot is in manual mode

#### Scenario: Accept from anyone
- **WHEN** a collar holds `accepttp` and John Roe offers the bot a teleport
- **THEN** the bot accepts it by itself

#### Scenario: Lure restriction comes first
- **WHEN** a collar holds `accepttp` and `tplure`, and John Roe offers the bot a teleport
- **THEN** the offer is dropped

#### Scenario: Teleport request answered
- **WHEN** a collar holds `accepttprequest` and Jane Doe asks to be teleported to the bot's avatar
- **THEN** Jane Doe receives a teleport offer from the bot's avatar, and the placement mode is what it was

#### Scenario: Teleport request dropped
- **WHEN** a collar holds `accepttprequest` and `tprequest`, and Jane Doe asks to be teleported to the bot's avatar
- **THEN** no offer is sent and the operator log says the request was dropped because of `tprequest`

#### Scenario: Permissions granted
- **WHEN** a collar holds `acceptpermission`, the config has no `perms` table, and a script asks for permission to attach its object and to take controls
- **THEN** the bot grants both

#### Scenario: Other kinds still follow the rules
- **WHEN** a collar holds `acceptpermission`, the rule for `anim` is an empty list, and a script asks for permission to take controls and to trigger animations
- **THEN** the request waits for the operator

#### Scenario: Other kinds from everyone
- **WHEN** a collar holds `acceptpermission`, the rule for `anim` is `all`, the rules for `attach` and `controls` are empty lists, and a script asks for permission to take controls and to trigger animations
- **THEN** the request is accepted, and with the rule for `anim` as an empty list it waits for the operator
