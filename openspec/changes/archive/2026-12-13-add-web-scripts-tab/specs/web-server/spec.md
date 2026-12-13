# Spec Delta

## MODIFIED Requirements

### Requirement: Requests the page makes by itself
The page SHALL mark as its own the commands it sends to keep a list up to date without the operator having asked for that list then: the `scan avatars` for the avatars in chat range and the `friends` for the friend list that it sends when their tab is shown, when it has found the bot again, and on a timer, the `payees` it sends for the Money tab, the `group list` and `group invitations` it sends for the Groups tab, the `dialog list` and `dialog list all` it sends for the Dialogs tab, the `perms waiting` it sends for the requests it shows on the IM, Inventory and Dialogs tabs (see `web-ui`), and the reads of the Scripts tab (see `web-scripts`, "Reading what the tab shows"). Only `scan avatars`, `friends`, `payees`, `group list`, `group invitations`, `dialog list`, `dialog list all`, `perms waiting`, `global` with no argument, `global NAME show`, `sub list`, `sub NAME show`, `handler list`, `handler NAME show`, `handler NAME param` with nothing after it and `handler NAME param PARAM show` SHALL be accepted as the page's own; any other command marked so, another `group`, `dialog`, `perms`, `global`, `sub` or `handler` command among them, SHALL be refused and not carried out.

#### Scenario: Something else marked as the page's own
- **WHEN** a client sends `say hello` marked as the page's own
- **THEN** it is refused and nothing is said

#### Scenario: Another group command marked as the page's own
- **WHEN** a client sends `group chat Builders hello` marked as the page's own
- **THEN** it is refused and nothing is said

#### Scenario: Another dialog command marked as the page's own
- **WHEN** a dialog waits and a client sends `dialog answer last Yes` marked as the page's own
- **THEN** it is refused, nothing is sent to the grid, and the dialog still waits

#### Scenario: Another perms command marked as the page's own
- **WHEN** a client sends `perms autoaccept tp all` marked as the page's own
- **THEN** it is refused and the rule for `tp` is as it was

#### Scenario: An answer marked as the page's own
- **WHEN** a teleport offer waits and a client sends `accept tp` marked as the page's own
- **THEN** it is refused, the avatar stays where it is, and the offer still waits

#### Scenario: A read of the Scripts tab
- **WHEN** a client sends `handler greet show` marked as the page's own
- **THEN** it gets the answer `rslbot ctl handler greet show` prints, and the operator log has no line for it

#### Scenario: A change of a script marked as the page's own
- **WHEN** a client sends `global trusted add "Jane Doe"` marked as the page's own
- **THEN** it is refused, and `trusted` holds what it held

## ADDED Requirements

### Requirement: Changes of the scripts on the event stream
On every open event stream the bot SHALL send an event that says that the scripts have changed whenever a global variable, a sub or a handler, with anything `handler NAME show` gives but its running pauses, was made, changed or deleted, by whatever did it: a command, the `perms` short form, an action that writes a variable, or the rate limit. The event SHALL carry no list: the page asks for what it shows.

#### Scenario: Changed from elsewhere
- **WHEN** `rslbot ctl sub twice say one` is run while a page is open
- **THEN** the page gets the event within a second

#### Scenario: Written by an action
- **WHEN** the enabled handler `note` has the action `global last set $ev.text` and fires while a page is open
- **THEN** the page gets the event

### Requirement: When the event of the scripts comes
The event of "Changes of the scripts on the event stream" SHALL come within one second of the change, and no more than one SHALL be sent in a second: changes within one second SHALL give one event. Pauses that start or end, and firings that begin or end, SHALL send none. These events SHALL NOT be kept for pages that open later.

#### Scenario: Many changes at once
- **WHEN** an action adds an element to a global ten times within half a second while a page is open
- **THEN** the page gets one event for them

#### Scenario: A pause
- **WHEN** `greet` acts and its pause of `10m` starts while a page is open, and its action writes nothing
- **THEN** the page gets no event of the scripts

#### Scenario: Page opened later
- **WHEN** a global was changed a minute before a page is opened
- **THEN** the page gets no event for it when it takes up the stream
