# Spec Delta

## ADDED Requirements

### Requirement: The lookup of an avatar
The bot SHALL look an avatar up by a name and by a UUID. By a name it SHALL first take the avatar it resolved that name to for a command and one whose names it has, and otherwise ask the grid's search for avatars and take the avatar whose full name is the name, whatever the case of its letters. By a UUID it SHALL take the avatar whose names it has, and otherwise ask the grid for them. What it finds SHALL be an `Avatar` with its UUID and its name, and with its display name where the bot has it.

#### Scenario: A name the grid finds
- **WHEN** the avatar named `jane doe` is looked up, the bot has never heard of her, and the grid's search answers with Jane Doe and Jane Doering
- **THEN** the lookup finds Jane Doe, with her UUID and the name `Jane Doe`

#### Scenario: A name resolved for a command
- **WHEN** the operator gave `im "Jane Doe" hello` earlier in the session and the avatar named `jane doe` is looked up
- **THEN** the lookup finds her at once, and the grid is asked nothing

#### Scenario: A name the bot has seen
- **WHEN** Jane Doe wrote to the avatar ten minutes ago and the avatar named `jane doe` is looked up
- **THEN** the lookup finds her at once, with her display name, and the grid is asked nothing

#### Scenario: One word
- **WHEN** the avatar named `sitbot` is looked up
- **THEN** the lookup is for `sitbot resident`, and finds the avatar the grid lists as `SitBot Resident`

#### Scenario: A UUID the bot has the names of
- **WHEN** the avatar of Jane Doe's UUID is looked up and the bot has her names
- **THEN** the lookup finds her at once, with both names

#### Scenario: A UUID the bot asks for
- **WHEN** the avatar of a UUID the bot has no names for is looked up, and the grid answers with `Sam Poe` and the display name `Sammy`
- **THEN** the lookup finds Sam Poe, with both names

#### Scenario: One search for two
- **WHEN** a handler has the bot look up the avatar named `sam poe` while a command `im "Sam Poe" hello` waits for the grid's search for that name
- **THEN** the grid is asked once, and the answer serves both

### Requirement: An avatar lookup that fails
A lookup of an avatar SHALL have failed when the grid's search finds no avatar of that full name, when the grid knows no avatar of the UUID, when the grid does not answer within 5 seconds, and when there is no session. For a text that is no name, none of `First Last`, `first.last` and one word, it SHALL fail at once and ask nothing. A name SHALL be read as a command reads one.

#### Scenario: Nobody of that name
- **WHEN** the avatar named `jane do` is looked up and the grid's search answers with Jane Doe and Jane Doering
- **THEN** the lookup has failed, with the reason that nobody has that name

#### Scenario: A UUID that is no avatar's
- **WHEN** the avatar of a group's UUID is looked up and the grid answers that it knows no such avatar
- **THEN** the lookup has failed

#### Scenario: No answer
- **WHEN** the grid does not answer the search within 5 seconds
- **THEN** the lookup has failed, with the time limit as the reason

#### Scenario: No session
- **WHEN** an avatar the bot does not have is looked up while there is no session
- **THEN** the lookup fails at once

#### Scenario: A text that is no name
- **WHEN** the avatar named `three words here` is looked up
- **THEN** the lookup fails at once, and the grid is asked nothing

#### Scenario: Asked again for a later event
- **WHEN** the lookup of `nobody here` failed for one event and the same name is looked up for an event a minute later
- **THEN** the grid's search is asked again
