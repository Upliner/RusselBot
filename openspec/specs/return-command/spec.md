# return-command Specification

## Purpose

Lets a body stop early with `return`: it ends the handler action, the sub or the top-level block it stands in, wherever in their blocks it is, and what it ends has succeeded.

## Requirements

### Requirement: The return command
`return` SHALL be a command of an action, of a sub's body and of a top-level if or for block, wherever in their blocks it stands. It SHALL take no argument: `return` with words after it SHALL be refused, with a text saying that `return` gives back no value. `try` and `spawn` in front of `return` SHALL be refused, with a text saying that `return` is neither tried nor spawned.

#### Scenario: A value
- **WHEN** an action is set with the line `return 1`
- **THEN** the action is refused with a text saying that `return` gives back no value

#### Scenario: Tried
- **WHEN** an action is set with the line `try return`
- **THEN** the action is refused with a text saying that `return` is neither tried nor spawned

### Requirement: Return from an action
`return` in the action of a handler, in the action itself or in a block inside it, SHALL end the firing there. No further command of the action SHALL be carried out, and the action SHALL have succeeded: the pause SHALL start as after the last command. A command spawned before it SHALL go on by itself.

#### Scenario: Early out
- **WHEN** `greet` for `im:avatar` has the lines `if $ev.sender in $params.ignored`, `return`, `end if` and `im $ev.sender hello`, and an ignored avatar sends a message
- **THEN** nothing is sent, the action has succeeded, and the pause of `greet` starts

#### Scenario: Out of a loop
- **WHEN** an action holds `for av in $nearby.avatars`, `if $locals.av.display_name == JD`, `im $locals.av found`, `return`, `end if`, `end for` and `say "not here"`, and the second of three avatars is JD
- **THEN** JD receives `found`, the third avatar's name is not read, and the avatar says nothing

### Requirement: Return from a sub
`return` in a sub's body, in the body itself or in a block inside it, SHALL end the call of the sub there, and the call SHALL have succeeded. What the call stands in SHALL go on after the call. `return` SHALL NOT end the action or the sub that made the call.

#### Scenario: The caller goes on
- **WHEN** the sub `check` has the lines `if $params.n > 3`, `return`, `end if` and `say small`, and an action has `call check 5` and `say done`
- **THEN** the avatar says `done` and not `small`

#### Scenario: A spawned call
- **WHEN** a spawned call of `check` reaches `return`
- **THEN** the sub ends there, and the operator log has no line of a refusal

### Requirement: Return from a top-level block
`return` in a top-level if or for block SHALL end the block there, and the block SHALL be answered with success and the texts of the answers of the commands carried out before it. `return` outside every body and block SHALL be refused, with a text saying that `return` ends a body or a block.

#### Scenario: Answered
- **WHEN** the operator sends `for av in $friends`, `im $locals.av hi`, `return` and `end for`, and the avatar has three friends
- **THEN** only the first friend receives `hi`, and the answer is a success with the answer of that `im`

#### Scenario: Alone at the prompt
- **WHEN** `return` is entered at the prompt `rslbot> ` of `rslbot ctl`
- **THEN** an error saying that `return` ends a body or a block is printed

### Requirement: Return shown
`handler NAME show` and `sub NAME show` SHALL give `return` as the line `return` at the depth of the block it stands in.

#### Scenario: Shown
- **WHEN** `greet` has the lines `if $ev.text == stop`, `return` and `end if`, and `handler greet show` is run
- **THEN** the action is shown as `if $ev.text == stop`, `  return` and `end if`
