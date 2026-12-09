# Spec Delta

## MODIFIED Requirements

### Requirement: Touch in an action
`touch OBJECT [--prim NAME] [--face N] [--at U,V]` in an action SHALL click an object, or the prim of it that `--prim` names, as the `touch` command of `avatar-commands` does. OBJECT SHALL be a UUID written out or a value that is an `Object`. `--prim`, `--face` and `--at`, with what each takes, SHALL be written out: a `$` value SHALL NOT be read as an option or as what one takes. A value of another type SHALL be refused by `enable`, and an `Object` that has no UUID SHALL give the firing up as an absent value does.

#### Scenario: The object that spoke
- **WHEN** the handler `press` for `chat` has the tests `$ev.sender is Object` and `$ev.text == "touch me"` and the action `touch $ev.sender.Object`, and a box nearby says `touch me`
- **THEN** the box is clicked once

#### Scenario: A face written out
- **WHEN** a handler has the action `touch ` followed by a door's UUID and `--face 2`
- **THEN** a firing clicks face 2 of the door

#### Scenario: A sender is no object
- **WHEN** a handler for `chat` has the action `touch $ev.sender` and is enabled
- **THEN** `enable` is answered with an error naming `Sender` and `Object`

#### Scenario: A value for an option
- **WHEN** `handler press action touch $ev.sender.Object --face $params.face` is run
- **THEN** the command is answered with an error saying that what `--face` takes is written out

#### Scenario: An object the bot has not learned of
- **WHEN** `press` fires for an object outside the scan distance
- **THEN** the `touch` is refused as the operator's is, and the operator log names `press` and the reason

#### Scenario: A prim written out
- **WHEN** the handler `skip` for `im:avatar` has the action `touch ${nearby.objects.by_name(Player)} --prim Next --face 3`, the avatar wears the HUD `Player` with a child prim `Next`, and Jane Doe sends the avatar a message
- **THEN** a firing clicks face 3 of `Next`

#### Scenario: A value for the prim
- **WHEN** `handler skip action touch ${nearby.objects.by_name(Player)} --prim $ev.text` is run
- **THEN** the command is answered with an error saying that what `--prim` takes is written out

#### Scenario: A prim name that is refused when the action is set
- **WHEN** `handler skip action touch <uuid> --prim A --prim B` is run
- **THEN** the command is answered with the error the `touch` command gives for `--prim` given twice

#### Scenario: A prim name that matches two prims
- **WHEN** `skip` fires with the action `touch <item uuid> --prim Object` and the HUD has two child prims named `Object`
- **THEN** the `touch` is refused as the operator's is, nothing is sent, and the operator log names `skip` and the reason
