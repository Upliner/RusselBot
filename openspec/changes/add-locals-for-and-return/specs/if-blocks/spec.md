# Spec Delta

## MODIFIED Requirements

### Requirement: The commands of a branch
A branch SHALL hold the commands an action may use (see `event-handlers`, "Commands an action may use"), calls of subs (see `subroutines`), nested if blocks, for blocks (see `for-blocks`), `local` (see `local-variables`) and `return` (see `return-command`), wherever the if block stands. Each SHALL be carried out as a command at the place of the block: `try` and `spawn` count as they do there, and a refusal SHALL end what the block stands in.

#### Scenario: A refusal in a branch
- **WHEN** a branch holds `im $ev.sender hello`, which is refused, and the action has `say done` after the block
- **THEN** the avatar does not say `done`, and the action has failed

#### Scenario: Nested
- **WHEN** a branch holds the block `if $ev.text starts "!"`, `say command` and `end if`
- **THEN** the inner block is carried out when the outer branch is

#### Scenario: A command for no branch
- **WHEN** a branch holds the line `shutdown`
- **THEN** the line is refused with a text naming `shutdown` and the commands an action may use

#### Scenario: A loop in a branch
- **WHEN** a branch holds the block `for av in $friends`, `im $locals.av hi` and `end for`
- **THEN** the friends receive `hi` when the branch is carried out

### Requirement: What a top-level condition reads
A condition of an if block at top level SHALL read only values that need no event and no handler: `$globals`, `$me`, the lists the bot keeps, the avatars, groups and objects the bot looks up (see `event-handlers`, "Values in a command"), and the locals in scope at the condition (see `local-variables`). `$ev`, `$params` and `$parent.params` SHALL be refused when the block is sent, with a text saying that an if block outside a body has no event and no parameters.

#### Scenario: The bot's own avatar
- **WHEN** the operator sends the block `if $me.state.sitting != none`, `stand` and `end if`
- **THEN** the avatar stands up when it sat, and nothing happens while it stands

#### Scenario: An event at top level
- **WHEN** the operator sends the block `if $ev.text == hello`, `say hi` and `end if`
- **THEN** the command is refused with a text naming `$ev` and saying that an if block outside a body has no event

#### Scenario: A local of the block around it
- **WHEN** the operator sends `for av in $friends`, `if $locals.av in $nearby.avatars`, `im $locals.av hi`, `end if` and `end for`
- **THEN** each friend in the region receives `hi`
