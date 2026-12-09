## ADDED Requirements

### Requirement: The lookup of a group
The bot SHALL look a group up by a name and by a UUID. By a name it SHALL first take the group of the avatar's that has the name, and one the grid named so in this session, and otherwise search the grid's directory (see `groups`, "Searching the grid for groups") for the group whose whole name it is, whatever the case of its letters and the blanks around it. By a UUID it SHALL take the group whose name it has, and otherwise ask for its profile. It SHALL find a `Group` with its UUID and its name.

#### Scenario: A name the grid finds
- **WHEN** the group named `builders` is looked up, the bot has never heard of it, and the grid's search answers with `Builders` and `Home Builders`
- **THEN** the lookup finds `Builders`, with its UUID and the name `Builders`

#### Scenario: A group of the avatar's
- **WHEN** the avatar is in `Dancers` and the group named `dancers` is looked up
- **THEN** the lookup finds it at once, and the grid is asked nothing

#### Scenario: A group named in a profile
- **WHEN** `group info <uuid>` printed `name: Builders` earlier in the session and the group named `Builders` is looked up
- **THEN** the lookup finds it at once, and the grid is asked nothing

#### Scenario: Found before
- **WHEN** the lookup of `builders` found the group for one event and the same name is looked up for an event a minute later
- **THEN** the lookup finds it at once, and the grid is asked nothing

#### Scenario: Found in the second message
- **WHEN** the grid answers the search for `builders` with two messages and the second lists `Builders`
- **THEN** the lookup finds `Builders` when the second has come

#### Scenario: A UUID the bot has the name of
- **WHEN** the group of the UUID of `Dancers`, which the avatar is in, is looked up
- **THEN** the lookup finds it at once, with its name

#### Scenario: A UUID the bot asks for
- **WHEN** the group of a UUID the bot has no name for is looked up, and the grid answers with the profile of `Builders`
- **THEN** the lookup finds `Builders`, with that UUID

#### Scenario: One search for two
- **WHEN** two handlers have the bot look up the group named `builders` for one event
- **THEN** the grid is asked once, and the answer serves both

### Requirement: A group lookup that fails
A lookup of a group SHALL have failed when the search found none; when its answers list no group of that name and none has come for one second; when more than one group has the name, among the avatar's or in the answers; when the grid gives no profile for the UUID, or no answer, within 5 seconds; and when there is no session. For a text that is empty or longer than 35 bytes it SHALL fail at once and ask nothing. A failure SHALL NOT be remembered.

#### Scenario: Nothing found
- **WHEN** the group named `no such club` is looked up and the grid's search finds none
- **THEN** the lookup has failed when the answer comes, with the reason that no group has that name

#### Scenario: Part of a name
- **WHEN** the group named `build` is looked up and the grid's search answers with `Builders` and `Home Builders`
- **THEN** the lookup has failed one second after the answer, with the reason that no group has that name

#### Scenario: Two of the avatar's groups with one name
- **WHEN** the avatar is in two groups named `Friends` and the group named `friends` is looked up
- **THEN** the lookup fails at once, saying that two groups have that name, and the grid is asked nothing

#### Scenario: Two of one name in the answer
- **WHEN** one message of the grid's search lists two groups named `Friends`
- **THEN** the lookup has failed, saying that two groups have that name

#### Scenario: A UUID that is no group's
- **WHEN** the group of an avatar's UUID is looked up and the grid gives no profile for it
- **THEN** the lookup has failed after 5 seconds

#### Scenario: No answer
- **WHEN** the grid does not answer the search within 5 seconds
- **THEN** the lookup has failed, with the time limit as the reason

#### Scenario: No session
- **WHEN** a group the bot does not have is looked up while there is no session
- **THEN** the lookup fails at once

#### Scenario: A text that is no name
- **WHEN** the group named with a text of 40 letters, or with an empty text, is looked up
- **THEN** the lookup fails at once, and the grid is asked nothing

#### Scenario: Asked again for a later event
- **WHEN** the lookup of `no such club` failed for one event and the same name is looked up for an event a minute later
- **THEN** the grid's search is asked again
