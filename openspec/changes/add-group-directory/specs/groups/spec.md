## ADDED Requirements

### Requirement: Searching the grid for groups
The bot SHALL be able to search the grid's directory for groups by a text, as a viewer's search for groups does, asking for groups of every rating and for the first page of what is found. It SHALL take the groups of every message that answers the search, each with its UUID, its name and its number of members. An answer with no group, or with one entry whose UUID is null, SHALL say that the search found none. An answer to a search the bot did not make in this session SHALL be dropped.

#### Scenario: A text that groups are named with
- **WHEN** the bot searches for `build` and the grid answers with `Builders`, of 12 members, and `Home Builders`, of 3
- **THEN** the bot has both groups of that search, each with its UUID, its name and its number of members

#### Scenario: An answer in two messages
- **WHEN** the grid answers one search with two messages, the first listing `Builders` and the second `Home Builders`
- **THEN** the bot takes both groups for that search, each as its message comes

#### Scenario: Nothing found
- **WHEN** the bot searches for `no such club` and the grid answers with a message that lists no group
- **THEN** the search has found none

#### Scenario: Nothing found, as Second Life says it
- **WHEN** the grid answers a search with one entry whose UUID is null
- **THEN** the search has found none, and the entry is no group

#### Scenario: An answer nobody asked for
- **WHEN** a message arrives that answers a search the bot did not make
- **THEN** it is dropped, and no search of the bot's is answered by it

#### Scenario: Not connected
- **WHEN** a search is to be made while the avatar is not connected to a region
- **THEN** nothing is sent, and the search has failed at once
