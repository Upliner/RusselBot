# Spec Delta

## MODIFIED Requirements

### Requirement: Requests the page makes by itself
The page SHALL mark as its own the commands it sends to keep a list up to date without the operator having asked for that list then: the `scan avatars` for the avatars in chat range and the `friends` for the friend list that it sends when their tab is shown, when it has found the bot again, and on a timer, the `payees` it sends for the Money tab, the `group list` and `group invitations` it sends for the Groups tab, the `dialog list` and `dialog list all` it sends for the Dialogs tab, and the `perms waiting` it sends for the requests it shows on the IM, Inventory and Dialogs tabs (see `web-ui`). Only `scan avatars`, `friends`, `payees`, `group list`, `group invitations`, `dialog list`, `dialog list all` and `perms waiting` SHALL be accepted as the page's own; any other command marked so, another `group`, `dialog` or `perms` command among them, SHALL be refused and not carried out.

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

## ADDED Requirements

### Requirement: Changes of the waiting requests on the event stream
On every open event stream the bot SHALL send an event that says that the waiting requests have changed, within one second, whenever a request of another kind than `group` begins to wait or stops waiting (see `permission-requests`, "Requests that wait"), and when the session ends or a login succeeds. The event SHALL carry no request: the page asks for what it shows. These events SHALL NOT be kept for pages that open later.

#### Scenario: Offer arrives
- **WHEN** Jane Doe offers the avatar a teleport while a page is open and the offer waits
- **THEN** the page gets the event within a second of the offer's waiting

#### Scenario: Accepted by rule
- **WHEN** the rule for `tp` is `all` and Jane Doe offers the avatar a teleport while a page is open
- **THEN** the page gets no such event for the offer

#### Scenario: Declined from elsewhere
- **WHEN** `rslbot ctl decline tp` is carried out while a page is open
- **THEN** the page gets the event

#### Scenario: Invitation
- **WHEN** an invitation to a group begins to wait while a page is open
- **THEN** the page gets the event of the groups and none of the waiting requests

#### Scenario: Page opened later
- **WHEN** a request began to wait a minute before a page is opened
- **THEN** the page gets no event for it when it takes up the stream
