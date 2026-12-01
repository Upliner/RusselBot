# Spec Delta

## MODIFIED Requirements

### Requirement: Accept a teleport offer on command
The bot SHALL remember, for each avatar, the latest teleport offer that avatar sent it during the current session and that it has neither accepted nor declined (see `permission-requests`, "Requests that wait"). `accept tp` SHALL accept the remembered offer that was received last and follow the teleport. `accept tp <avatar>` SHALL accept the remembered offer of that avatar; the avatar SHALL be given as one argument, a UUID or a name, and SHALL be compared with the avatars whose offers are remembered as an auto-accept entry is (see `permission-requests`, "Whom an entry stands for"), without a lookup on the grid. In place of the avatar, `#` and the number of a remembered offer SHALL name that offer (see `permission-requests`, "Numbers of waiting requests"). `accepttp` SHALL be a deprecated alias of `accept tp` that takes the same optional argument, is carried out and answered in the same way, and is named as deprecated in the usage text. The command SHALL be answered with success, naming the region arrived in, when the avatar has arrived, and with an error giving the reason when the bot remembers no offer, or none from that avatar, when the grid refuses the offer (for instance because it is too old), or when no outcome is known within 60 seconds. An offer SHALL be forgotten once it has been accepted: by this command, by itself under the auto-accept rules, or by itself after a `requesttp`; and once it has been declined with `decline tp` (see `permission-requests`, "Decline command").

#### Scenario: Accepting an unsolicited offer
- **WHEN** Jane Doe has offered the bot a teleport and `rslbot ctl accept tp "Jane Doe"` is run
- **THEN** the bot's avatar arrives at the place Jane Doe offered and the command exits with status 0

#### Scenario: No offer
- **WHEN** `rslbot ctl accept tp "Jane Doe"` is run and Jane Doe has sent no offer in this session
- **THEN** the command exits with status 1 saying there is no offer from Jane Doe, and nothing is sent

#### Scenario: Offer used once
- **WHEN** `accept tp "Jane Doe"` has been carried out and is run again without a new offer
- **THEN** the second command exits with status 1

#### Scenario: Someone asks to be brought to the bot
- **WHEN** an avatar sends the bot a request to be teleported to it
- **THEN** the operator log notes the request and who sent it, and the request waits (see `permission-requests`, "Accepting a request to be teleported"): the bot sends no offer unless `tprequest` is auto-accepted for that avatar or the operator runs `accept tprequest` or `sendtp`

#### Scenario: Latest offer without a name
- **WHEN** John Roe and then Jane Doe have offered the bot a teleport and `rslbot ctl accept tp` is run
- **THEN** the bot's avatar arrives at the place Jane Doe offered, and John Roe's offer is still remembered

#### Scenario: No offer at all
- **WHEN** `rslbot ctl accept tp` is run and no teleport offer is remembered
- **THEN** the command exits with status 1 saying no teleport offer waits, and nothing is sent

#### Scenario: Avatar by UUID
- **WHEN** Jane Doe has offered the bot a teleport and `rslbot ctl accept tp` is run with Jane Doe's UUID
- **THEN** the bot's avatar arrives at the place Jane Doe offered

#### Scenario: Name the grid does not know
- **WHEN** `rslbot ctl accept tp "Nobody Here"` is run while an offer from Jane Doe is remembered
- **THEN** the command exits with status 1 saying there is no offer from `Nobody Here`, without asking the grid about the name

#### Scenario: Deprecated alias
- **WHEN** Jane Doe has offered the bot a teleport and `rslbot ctl accepttp "Jane Doe"` or `rslbot ctl accepttp` is run
- **THEN** the command does what `accept tp` with the same argument does

#### Scenario: Offer by its number
- **WHEN** Jane Doe's offer waits as request 7, John Roe's as request 8, and `rslbot ctl accept tp '#7'` is run
- **THEN** the bot's avatar arrives at the place Jane Doe offered, and John Roe's offer is still remembered

#### Scenario: Declined offer
- **WHEN** Jane Doe has offered the bot a teleport, `rslbot ctl decline tp "Jane Doe"` has been carried out, and `rslbot ctl accept tp "Jane Doe"` is run
- **THEN** the command exits with status 1 saying there is no offer from Jane Doe, and the avatar stays where it is
