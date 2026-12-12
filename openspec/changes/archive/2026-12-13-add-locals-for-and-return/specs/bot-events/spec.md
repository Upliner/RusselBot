# Spec Delta

## MODIFIED Requirements

### Requirement: Lists of values
A field SHALL be able to hold a list of values of one type, in order: `kinds`, `permissions` and `granted` of a `request` event are lists of `RequestKind`, and `buttons` of a `dialog` event is a list of `string`. A list of values SHALL have no written form and no fields. A filter SHALL read it only on the left of `in` and `not in` (see `event-handlers`, "Membership of a list of values") and of `contains` and `not contains` (see `event-handlers`, "A value among a list's values"), A pause key SHALL take none, and a command of an action SHALL take one only as the value of a for block (see `for-blocks`), as the argument of a call for a parameter that is a list (see `subroutines`, "A list or a set as an argument"), and as a kind to grant after `accept` (see `event-handlers`, "Granting part of a request").

#### Scenario: Not compared as one value
- **WHEN** a handler for `request:script` gets the filter test `$ev.kinds == anim` and is enabled
- **THEN** `enable` is answered with an error naming `$ev.kinds` and `in`

#### Scenario: No pause key
- **WHEN** a handler for `request:script` gets the pause key `$ev.permissions` and is enabled
- **THEN** `enable` is answered with an error naming `$ev.permissions`

#### Scenario: No label
- **WHEN** a handler for `dialog:buttons` has the action `dialog answer $ev $ev.buttons` and is enabled
- **THEN** `enable` is answered with an error naming `$ev.buttons`

#### Scenario: Gone through by a for block
- **WHEN** a handler for `dialog:buttons` has the block `for label in $ev.buttons` with `say $locals.label`, and a menu with the buttons `Yes` and `No` arrives
- **THEN** the avatar says `Yes` and then `No`
