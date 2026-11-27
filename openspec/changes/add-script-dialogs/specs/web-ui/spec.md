# Spec Delta

## MODIFIED Requirements

### Requirement: Tabs
The page SHALL have eight tabs, in this order: World, Local chat, IM, Groups, Dialogs, Inventory, Console and Settings, and a ninth, Money, between Inventory and Console, while the web interface may pay (see "Money tab"). One tab SHALL be shown at a time, World when the page is opened without naming one. The tab shown SHALL be part of the page's address, so that loading the page again, a bookmark, and the browser's back and forward buttons lead to the same tab. Switching tabs SHALL NOT lose what the other tabs hold: text typed and not sent, the results of scans, the folders opened, the console's output, and whether the Dialogs tab shows its history.

#### Scenario: First visit
- **WHEN** the page is opened at `/`
- **THEN** the World tab is shown

#### Scenario: Reload
- **WHEN** the operator is on the IM tab and loads the page again
- **THEN** the IM tab is shown

#### Scenario: Order of the tabs
- **WHEN** the page is opened and the web interface may not pay
- **THEN** the tabs are World, Local chat, IM, Groups, Dialogs, Inventory, Console and Settings

#### Scenario: Half-typed message
- **WHEN** the operator types a message on the Local chat tab, looks at the World tab and comes back
- **THEN** the typed text is still in the box

#### Scenario: Half-typed text of a text box
- **WHEN** the operator types into the box of a waiting text box on the Dialogs tab, looks at the World tab and comes back
- **THEN** the typed text is still in the box

## ADDED Requirements

### Requirement: Dialogs tab
The Dialogs tab SHALL show the dialogs that wait (see `script-dialogs`, "Dialogs that wait"), a row for each line of the answer of `dialog list` whose state is `waiting`, the one with the highest number on top. Above them it SHALL have a checkbox that shows the history (see "History on the Dialogs tab") and a refresh button. While no dialog waits the tab SHALL say that none does. While the avatar is not connected the tab SHALL say so. The tab SHALL be there whatever the config says of payments.

#### Scenario: Two dialogs
- **WHEN** dialogs 6 and 7 wait and the operator opens the Dialogs tab
- **THEN** the tab shows two rows, that of 7 above that of 6

#### Scenario: Nothing waits
- **WHEN** no dialog waits and the history is not shown
- **THEN** the tab says that no dialog waits and shows no row

### Requirement: A dialog's row
The row of a dialog SHALL show the dialog's number, the object's name, the owner's name, marked as a group when the owner is one, the chat channel, and the text with its line ends as line ends. For a dialog with buttons it SHALL show a button for each of the dialog's buttons, with its label, three to a row and the rows from the bottom up, as a viewer lays them out: the first three in the bottom row from left to right, the next three in the row above. For a text box it SHALL show a box for the text and a Send button in their place. Every row of a waiting dialog SHALL have an Ignore button, set apart from the dialog's own. Labels and texts SHALL be shown as "Text from the grid is shown as text" says.

#### Scenario: Navigation in the bottom row
- **WHEN** a dialog has the buttons `<<`, `Back`, `>>`, `Sit`, `Stand`, in this order
- **THEN** its row shows `Sit` and `Stand` in the upper row and `<<`, `Back` and `>>` in the row below it

#### Scenario: Choices in the text
- **WHEN** a dialog's text is `1. Sit` and `2. Stand` on two lines and its buttons are `1` and `2`
- **THEN** the row shows the two lines one under the other, and the buttons `1` and `2`

#### Scenario: Text box
- **WHEN** a text box waits
- **THEN** its row has a box for the text, a Send button and an Ignore button, and no other button

#### Scenario: Hostile label
- **WHEN** a dialog has a button labelled `<b onclick=x>`
- **THEN** the button shows these characters and no markup is read

#### Scenario: Object of a group
- **WHEN** a dialog's owner is the group `Builders`
- **THEN** its row shows `Builders` marked as a group

### Requirement: Answering a dialog from the page
A button of a dialog SHALL send `dialog answer` with the dialog's number, an empty label and the button's place in the dialog, counted from 0. The Send button of a text box, and the Enter key in its box, SHALL send `dialog answer` with the dialog's number and the text of the box, the empty text included. The Ignore button SHALL send `dialog ignore` with the dialog's number. While a command of a row is under way no control of that row SHALL send another. The row SHALL show that the command is under way and then its error, when it has one, and the page SHALL then ask for the dialogs again. The page SHALL send none of these by itself.

#### Scenario: Pressing a button
- **WHEN** dialog 6 waits with the buttons `Red`, `Green` and `Blue` and the operator presses `Blue`
- **THEN** the bot is sent `dialog answer` with `6`, an empty label and `2`, and once it is answered the row is gone from the waiting dialogs

#### Scenario: Sending a text
- **WHEN** the operator types `open sesame` into the box of dialog 8 and presses Send
- **THEN** the bot is sent `dialog answer` with `8` and `open sesame`

#### Scenario: Ignoring
- **WHEN** the operator presses Ignore in the row of dialog 6
- **THEN** the bot is sent `dialog ignore` with `6`, and the row is gone from the waiting dialogs

#### Scenario: Row that is no longer current
- **WHEN** the object sends its menu again as dialog 9 just before the operator's press of a button of dialog 6 reaches the bot
- **THEN** the bot's error is shown, nothing was answered, and the tab then shows the row of dialog 9

#### Scenario: Refused by RLV
- **WHEN** a collar holds `sendchat`, dialog 6 waits on channel 0 and the operator presses one of its buttons
- **THEN** the row shows the error naming `sendchat`, and the dialog still waits

#### Scenario: Two presses
- **WHEN** the operator presses `Blue` and at once `Red` in the same row
- **THEN** one `dialog answer` is sent

### Requirement: History on the Dialogs tab
The checkbox of the Dialogs tab SHALL be unticked when the page is opened, and the page SHALL NOT keep its state in the browser. While it is ticked the tab SHALL show, below the dialogs that wait, a row for each closed dialog of the answer of `dialog list all` (see `script-dialogs`, "History of closed dialogs"), the one with the highest number on top, set apart from the waiting ones. Such a row SHALL show what a waiting dialog's row shows and whether the dialog was answered or ignored; for an answered dialog with buttons the button whose label was sent SHALL be marked, and for an answered text box the text that was sent SHALL be shown. A row of a closed dialog SHALL have no control that sends anything.

#### Scenario: Unticked
- **WHEN** dialog 4 was answered with `Blue`, dialog 6 waits, and the operator opens the Dialogs tab
- **THEN** the tab shows the row of 6 only

#### Scenario: Ticked
- **WHEN** the operator ticks the checkbox in that state
- **THEN** the tab shows the row of 6 and, below it and set apart, the row of 4 as answered, with `Blue` marked among its buttons and nothing to press

#### Scenario: Ignored
- **WHEN** dialog 5 was ignored and the checkbox is ticked
- **THEN** its row says that it was ignored and marks no button

#### Scenario: Page loaded again
- **WHEN** the operator ticks the checkbox and loads the page again
- **THEN** the checkbox is unticked

### Requirement: Refreshing the dialogs
The page SHALL send `dialog list`, or `dialog list all` while the checkbox of the Dialogs tab is ticked, marked as its own (see `web-server`, "Requests the page makes by itself"), when the page is opened, whenever the event stream says that the dialogs have changed (see `web-server`, "Changes of the dialogs on the event stream"), whether or not the tab is shown then, when the checkbox is ticked or unticked, and when it has found the bot again; and, not marked so, when the operator presses the tab's refresh button. An error SHALL be shown in place of the rows. Text typed into the box of a text box that still waits SHALL be kept across a refresh.

#### Scenario: Dialog arrives
- **WHEN** an object sends the avatar a dialog while the Dialogs tab is shown
- **THEN** its row is on the tab within two seconds, without the operator doing anything

#### Scenario: Answered from elsewhere
- **WHEN** `rslbot ctl dialog answer 6 Red` is carried out while the tab shows the row of dialog 6
- **THEN** the row is gone within two seconds

#### Scenario: Typing while another dialog arrives
- **WHEN** the operator has typed `open` into the box of dialog 8 and dialog 9 arrives
- **THEN** the row of 9 appears and the box of 8 still holds `open`

#### Scenario: Quiet log
- **WHEN** a page stays open for an hour during which no dialog arrives
- **THEN** the operator log has no line for requests of the Dialogs tab

### Requirement: Waiting dialogs are marked
The Dialogs tab's label SHALL show that a dialog waits, on every tab, for as long as one does, a dialog that waited before the page was opened included.

#### Scenario: Dialog arrives while on another tab
- **WHEN** a dialog begins to wait while the World tab is shown
- **THEN** the Dialogs tab's label is marked within two seconds

#### Scenario: Last dialog answered
- **WHEN** the only waiting dialog is answered
- **THEN** the mark is gone within two seconds

#### Scenario: Page opened later
- **WHEN** a dialog began to wait a minute before the page is opened on the World tab
- **THEN** the Dialogs tab's label is marked
