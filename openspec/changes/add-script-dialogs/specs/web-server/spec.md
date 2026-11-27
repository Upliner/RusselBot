# Spec Delta

## MODIFIED Requirements

### Requirement: Requests the page makes by itself
The page SHALL mark as its own the commands it sends to keep a list up to date without the operator having asked for that list then: the `scan avatars` for the avatars in chat range and the `friends` for the friend list that it sends when their tab is shown, when it has found the bot again, and on a timer, the `payees` it sends for the Money tab, the `group list` and `group invitations` it sends for the Groups tab, and the `dialog list` and `dialog list all` it sends for the Dialogs tab (see `web-ui`). Only `scan avatars`, `friends`, `payees`, `group list`, `group invitations`, `dialog list` and `dialog list all` SHALL be accepted as the page's own; any other command marked so, another `group` or `dialog` command among them, SHALL be refused and not carried out.

#### Scenario: Something else marked as the page's own
- **WHEN** a client sends `say hello` marked as the page's own
- **THEN** it is refused and nothing is said

#### Scenario: Another group command marked as the page's own
- **WHEN** a client sends `group chat Builders hello` marked as the page's own
- **THEN** it is refused and nothing is said

#### Scenario: Another dialog command marked as the page's own
- **WHEN** a dialog waits and a client sends `dialog answer last Yes` marked as the page's own
- **THEN** it is refused, nothing is sent to the grid, and the dialog still waits

## ADDED Requirements

### Requirement: Changes of the dialogs on the event stream
On every open event stream the bot SHALL send an event that says that the dialogs have changed, within one second, whenever a dialog begins to wait, whenever one stops waiting, because it was answered, ignored or forgotten, and when the session ends or a login succeeds. The event SHALL carry no dialog: the page asks for what it shows (see "Requests the page makes by itself"). These events SHALL NOT be kept for pages that open later.

#### Scenario: Dialog arrives
- **WHEN** an object sends the avatar a dialog while a page is open
- **THEN** the page gets the event within a second of the dialog's waiting

#### Scenario: Answered from elsewhere
- **WHEN** `rslbot ctl dialog answer last Yes` is carried out while a page is open
- **THEN** the page gets the event

#### Scenario: Page opened later
- **WHEN** a dialog began to wait a minute before a page is opened
- **THEN** the page gets no event for it when it takes up the stream
