## ADDED Requirements

### Requirement: Dings on the event stream
When a `ding` with the sink `web` is carried out (see `sound-notifications`), the bot SHALL send every open event stream, within one second, an event that names the file to play. Ding events SHALL NOT be kept for pages that open later, and SHALL NOT be sent again to a page that catches up after it lost its stream.

#### Scenario: Two pages
- **WHEN** two browsers have the page open and `rslbot ctl ding bell.ogg web` is run
- **THEN** both get a ding event naming `bell.ogg` within a second

#### Scenario: Page opened later
- **WHEN** `ding bell.ogg web` was carried out a minute before a page is opened
- **THEN** the page gets no ding event for it

#### Scenario: Short loss of the connection
- **WHEN** a page loses its connection, `ding bell.ogg web` is carried out meanwhile, and the page finds the bot again
- **THEN** the page gets the chat it missed and no ding event

### Requirement: Sound files of the web interface
While the config has `sounds_dir`, the bot SHALL serve each file of that directory that `ding` would accept, by the rules of `sound-notifications`, "The file of a ding", at the path `/sounds/` followed by its name, with the content type `audio/wav` for `.wav` and `audio/ogg` for `.ogg` and `.oga`. It SHALL serve them to a browser with a session only, or to every browser when no password is configured, and only by `GET`.

#### Scenario: Fetching the bell
- **WHEN** a logged-in browser asks for `/sounds/bell.ogg`
- **THEN** it gets the file with the content type `audio/ogg`

#### Scenario: No session
- **WHEN** a password is configured and a browser without a session asks for `/sounds/bell.ogg`
- **THEN** it is refused as a command without a session is, and gets nothing of the file

#### Scenario: No sounds directory
- **WHEN** the config has no `sounds_dir` and a browser asks for `/sounds/bell.ogg`
- **THEN** it is answered as not found

### Requirement: Nothing else is served as a sound
A path under `/sounds/` whose name `ding` would refuse SHALL be answered as not found, and SHALL make the bot read nothing outside the sounds directory. The bot SHALL NOT list the files of the directory to any browser. A sound file that a page of another web site asks a browser for SHALL NOT be served.

#### Scenario: Climbing out
- **WHEN** a browser asks for `/sounds/../russelbot.toml`, `/sounds/%2e%2e%2frusselbot.toml` or `/sounds/.hidden.ogg`
- **THEN** it is answered as not found, and no file outside the sounds directory is read

#### Scenario: Another format
- **WHEN** the sounds directory has `notes.txt` and a browser asks for `/sounds/notes.txt`
- **THEN** it is answered as not found

#### Scenario: Listing
- **WHEN** a logged-in browser asks for `/sounds/`
- **THEN** it is answered as not found

#### Scenario: Another site
- **WHEN** a page elsewhere has an audio element whose source is the bot's `/sounds/bell.ogg`
- **THEN** the bot refuses the request, and the page plays nothing
