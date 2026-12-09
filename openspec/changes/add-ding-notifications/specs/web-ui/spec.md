## ADDED Requirements

### Requirement: The page plays a ding
When the page gets a ding event (see `web-server`, "Dings on the event stream") and dings are on in that browser, it SHALL play the file the event names once, fetched from the bot, whichever tab is shown and while the browser tab is in the background, as far as the browser lets it. A ding that arrives while another plays SHALL play over it. The page SHALL show nothing else for a ding that plays.

#### Scenario: On another tab
- **WHEN** the page shows its Inventory tab and `rslbot ctl ding bell.ogg web` is run
- **THEN** the bell is heard from the browser, and the page stays on the Inventory tab

#### Scenario: A handler rings
- **WHEN** a handler for `im:avatar` has the action `ding message-new-instant.ogg web`, the page is open in a background tab, and Jane Doe sends the avatar a message
- **THEN** the browser plays the sound

### Requirement: A ding the browser blocks
When the browser refuses to play a ding, as browsers do on a page the operator has not yet clicked or typed in, the page SHALL show a note saying that dings are blocked until the operator clicks the page. The note SHALL go once the operator has clicked or typed in the page. A ding the browser refused SHALL NOT be played later.

#### Scenario: Freshly opened page
- **WHEN** the page was just opened and has not been clicked, and a ding event arrives that the browser does not let it play
- **THEN** the page shows the note, and after the operator clicks it the note is gone and the next ding is heard

#### Scenario: File that will not play
- **WHEN** the browser cannot play the format of the file a ding names
- **THEN** the page plays nothing and goes on working, and does not show the note about clicking

### Requirement: Dings switch on the Settings tab
The Settings tab SHALL have a switch that turns dings on or off for that browser; on SHALL be the choice until the operator makes another. While dings are off the page SHALL play no ding and SHALL show no note about blocked dings. The switch SHALL change nothing in the bot and nothing in other browsers.

#### Scenario: Muted on the phone
- **WHEN** the operator turns dings off on the phone's page and `rslbot ctl ding bell.ogg web` is run
- **THEN** the desktop's page plays the bell and the phone's does not

### Requirement: The dings switch is kept in the browser
The choice of the dings switch SHALL be kept in that browser, for that address, and SHALL be in force when the page is opened there again. The bot SHALL keep nothing of it.

#### Scenario: Still muted the next day
- **WHEN** the operator turns dings off and opens the page again the next day in the same browser
- **THEN** dings are still off
