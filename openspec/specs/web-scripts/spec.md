# web-scripts Specification

## Purpose

The Scripts tab of the page of the web interface: the bot's global variables, subs and handlers shown in three sections, and changed in place with the commands the operator would otherwise type on the Console tab.

## Requirements

### Requirement: Sections of the Scripts tab
The Scripts tab SHALL have three sections, in this order: Global variables, Subroutines and Event Handlers. Each SHALL have a list, a refresh button and a form that makes a new entry. A list with no entry SHALL say that there is none. Opening and closing rows, text typed and not sent, and what the lists hold SHALL be kept when another tab is shown, as "Tabs" of `web-ui` says.

#### Scenario: A bot with no scripts
- **WHEN** the bot has no global, no sub and no handler and the operator opens the Scripts tab
- **THEN** the tab shows the three sections in order, each saying that it has no entry

#### Scenario: Typed and kept
- **WHEN** the operator types a line into the action of an opened handler, looks at the World tab and comes back
- **THEN** the row is still open and the field holds the typed line

### Requirement: Reading what the tab shows
The page SHALL send `global`, `sub list` and `handler list`, marked as its own (see `web-server`, "Requests the page makes by itself"), when the Scripts tab is first shown, when it is shown after an event saying that the scripts changed came while it was not, whenever such an event comes while it is shown (see `web-server`, "Changes of the scripts on the event stream"), and when the page has found the bot again. An error SHALL be shown in place of the list it was for.

#### Scenario: Changed from rslbot ctl
- **WHEN** `rslbot ctl global mode type string` is run while the Scripts tab is shown
- **THEN** `mode` is in the list of globals within two seconds, without the operator doing anything

#### Scenario: Quiet log
- **WHEN** a page stays open on the Scripts tab for an hour during which nothing changes
- **THEN** the operator log has no line for the tab's reads

### Requirement: Reading an opened row
At the times "Reading what the tab shows" names, the page SHALL also read what each opened row shows, marked as its own: `global NAME show` for a global, `sub NAME show` for a sub, and for a handler `handler NAME show`, `handler NAME param` and `handler NAME param PARAM show` for each parameter that is a list or a set. An error SHALL be shown in the row.

#### Scenario: An opened handler changed elsewhere
- **WHEN** the row of `greet` is open and `rslbot ctl handler greet pause period 5m` is run
- **THEN** the row shows `5m` within two seconds

### Requirement: Refresh buttons of the Scripts tab
A section's refresh button SHALL read that section's list and its opened rows again, not marked as the page's own.

#### Scenario: Refresh button
- **WHEN** the operator presses the refresh button of the Event Handlers section
- **THEN** `handler list` and the reads of the opened rows are sent not marked as the page's own, as `rslbot ctl handler list` is

### Requirement: The list of globals
The Global variables section SHALL show a row for each global, in the order `global` gives: its name, its type, and its value, or for a list or a set how many elements it holds. A global with no value SHALL be shown as having none.

#### Scenario: Two globals
- **WHEN** the global `trusted`, a `set<Avatar>` holding two avatars, and `greeting`, a `string` with the value `Hello`, exist
- **THEN** the section shows `trusted` with `set<Avatar>` and 2, and then `greeting` with `string` and `Hello`

#### Scenario: Never set
- **WHEN** the global `greeting` was made and never set
- **THEN** its row says that it has no value

### Requirement: Making a variable
The form of the Global variables section SHALL have a box for a name, a box for a type that offers the types of a variable (see `variables`, "Types of a variable") and takes any typed one, and a button that sends `global NAME type TYPE`. A refused command SHALL show its error at the form, which SHALL keep its text; a made global SHALL appear in the list, and the form SHALL be emptied. The page SHALL send nothing while the name or the type box is empty.

#### Scenario: Made
- **WHEN** the operator enters `trusted` and `set<Avatar>` and presses the button
- **THEN** the bot is sent `global trusted type set<Avatar>`, and `trusted` is in the list with 0 elements

#### Scenario: A bad name
- **WHEN** the operator enters `my-list` and `string` and presses the button
- **THEN** the error saying what a name is made of is shown at the form, and the boxes still hold `my-list` and `string`

### Requirement: The value of an opened variable
Each row of a variable SHALL have a control that opens and closes it. An opened variable that is no list and no set SHALL show a box holding its value, empty when it has none, and a Set button that sends the form `set` with the box's text as one argument. The answer or the error SHALL be shown in the row, and the box SHALL keep its text after an error.

#### Scenario: A text set
- **WHEN** the operator opens `greeting`, types `Back in an hour` and presses Set
- **THEN** the bot is sent `global greeting set` with `Back in an hour` as one argument, and the row shows `Back in an hour`

#### Scenario: A value the type cannot hold
- **WHEN** the operator opens the global `count` of the type `int`, types `many` and presses Set
- **THEN** the error is shown in the row, the box still holds `many`, and `count` is as it was

### Requirement: The elements of an opened list or set
An opened variable that is a list or a set SHALL show its elements one to a line, in the order `show` gives, each with a Remove button that sends the form `remove` with that element as `show` gives it, as one argument; and a box with an Add button that sends the form `add` with the box's text as one argument. A list with no element SHALL say that it is empty.

#### Scenario: Added to a set
- **WHEN** the operator opens `trusted`, types `Jane Doe` and presses Add
- **THEN** the bot is sent `global trusted add` with `Jane Doe` as one argument, and `jane doe` is shown among the elements

#### Scenario: Removed
- **WHEN** `trusted` holds `jane doe` and `john roe` and the operator presses the Remove button of `john roe`
- **THEN** the bot is sent `global trusted remove` with `john roe` as one argument, and only `jane doe` is shown

### Requirement: Clearing a list or a set
An opened list or set with elements SHALL have a Clear button that sends the form `clear` after a confirmation that names the variable and how many elements it holds. An empty one SHALL have no Clear button.

#### Scenario: Clear cancelled
- **WHEN** the operator presses Clear on `trusted` and cancels the confirmation
- **THEN** nothing is sent, and `trusted` holds what it held

### Requirement: Deleting a variable
An opened variable SHALL have a Delete button that sends the form `delete` after a confirmation naming the variable. Nothing SHALL be sent until the confirmation is given. A refused `delete`, as for a variable an enabled handler reads (see `variables`, "A variable an enabled handler reads"), SHALL show its error in the row and keep the row.

#### Scenario: A global in use
- **WHEN** the enabled handler `tp` reads `$globals.trusted` and the operator deletes `trusted` and confirms
- **THEN** the error naming `tp` and `handler tp disable` is shown in the row, and `trusted` is still in the list

#### Scenario: Deleted
- **WHEN** no handler reads `greeting` and the operator deletes it and confirms
- **THEN** `greeting` is no longer in the list

### Requirement: The list of subs
The Subroutines section SHALL show a row for each sub, in the order `sub list` gives, with its name and its parameters as they are written in its opening line.

#### Scenario: Two subs
- **WHEN** the bot has the subs `wave` with `who:Avatar` and then `twice`
- **THEN** the section shows `wave who:Avatar` and then `twice`

### Requirement: An opened sub
Each row of a sub SHALL have a control that opens and closes it. An opened sub SHALL show a box with its name and parameters, as its opening line writes them after `sub`, and a field of several lines holding its body: the lines `sub NAME show` gives between the opening line and `end sub`, with the two blanks in front of each taken away. In the field Enter SHALL start a new line.

#### Scenario: Opened
- **WHEN** the operator opens the row of `wave`, defined with `sub wave who:Avatar` and `im $params.who hello`
- **THEN** the box holds `wave who:Avatar` and the field `im $params.who hello`

### Requirement: Saving a sub
An opened sub SHALL have a Save button that sends `sub` with the words of the box, split at blanks, and the field's text as the last argument (see `subroutines`, "A sub defined in one command"). The answer or the error SHALL be shown in the row, and the box and the field SHALL keep their text after an error. The page SHALL send nothing while the box or the field is empty.

#### Scenario: A line changed
- **WHEN** the operator opens `wave`, changes its line to `im $params.who hello again` and presses Save
- **THEN** the bot is sent `sub wave who:Avatar` with `im $params.who hello again` as the body, and `sub wave show` gives the new line

#### Scenario: Refused for a caller
- **WHEN** the enabled handler `greet` calls `hello $ev.sender`, and the operator adds `text:string` to the box of `hello` and presses Save
- **THEN** the error naming `greet`, `text` and `handler greet disable` is shown, and the box and the field keep what the operator wrote

### Requirement: Defining a sub on the tab
The form of the Subroutines section SHALL have a box for the name and parameters, a field of several lines for the body and a button that sends them as Save of "Saving a sub" does. A defined sub SHALL appear in the list and the form SHALL be emptied; an error SHALL be shown at the form, which SHALL keep its text.

#### Scenario: Defined
- **WHEN** the operator enters `twice` and the body `say one` and `say two`, and presses the button
- **THEN** `twice` is in the list, and calling it makes the avatar say `one` and `two`

#### Scenario: A word of blocks as the name
- **WHEN** the operator enters `for` and the body `say one`
- **THEN** the bot's error saying that no sub is named as a command is shown at the form, and the form keeps its text

### Requirement: Deleting a sub
An opened sub SHALL have a Delete button that sends `sub NAME delete` after a confirmation naming the sub. A refused `delete` (see `subroutines`, "Deleting a sub") SHALL show its error in the row and keep the row.

#### Scenario: Called by an enabled handler
- **WHEN** the enabled `greet` calls `hello` and the operator deletes `hello` and confirms
- **THEN** the error naming `greet` and `handler greet disable` is shown, and `hello` is still in the list

### Requirement: The list of handlers
The Event Handlers section SHALL show a row for each handler, in the order `handler list` gives: its name, its event, and whether it is enabled, disabled, or disabled by its rate limit. The handlers that the `perms` short form makes and the dependent handlers SHALL be listed as any other.

#### Scenario: Handlers of the rules
- **WHEN** `perms autoaccept tp "Jane Doe"` was run and the handler `greet` for `im:avatar` is disabled
- **THEN** the section shows `accept-tp` with `request:tp` as enabled, and `greet` with `im:avatar` as disabled

#### Scenario: Off by the rate limit
- **WHEN** `greet` was disabled by its rate limit
- **THEN** its row says so, set apart from a handler the operator disabled

### Requirement: Making a handler on the tab
The form of the Event Handlers section SHALL have a box for a name, a box for an event that offers the events of `bot-events` and takes any typed one, and a button that sends `handler NAME event EVENT`. A made handler SHALL appear in the list, disabled, and the form SHALL be emptied; an error SHALL be shown at the form, which SHALL keep its text.

#### Scenario: Made
- **WHEN** the operator enters `greet` and `im:avatar` and presses the button
- **THEN** `greet` is in the list for `im:avatar`, disabled

#### Scenario: An unknown event
- **WHEN** the operator enters `greet` and `imm` and presses the button
- **THEN** the error of `handler greet event imm` is shown at the form, and no handler is made

### Requirement: An opened handler
Each row of a handler SHALL have a control that opens and closes it. An opened handler SHALL show, as `handler NAME show` gives them: its parameters, its filter, its pause period with its pause key and how many pauses are running, its rate limit, and its action; and Enable and Disable buttons, of which the one that changes nothing SHALL NOT be usable.

#### Scenario: Opened
- **WHEN** `greet` has the parameter `message` of the type `string` with the value `Away`, the test `$ev.offline == false`, the pause `10m` and the action `im $ev.sender $params.message`, and the operator opens its row
- **THEN** the row shows `message` with `string` and `Away`, the test as entry 1, `10m`, and the action's line

### Requirement: Enabling and disabling on the tab
Enable SHALL send `handler NAME enable` and Disable `handler NAME disable`. A refused `enable` SHALL show its error in the row, the handler staying disabled.

#### Scenario: Refused
- **WHEN** `greet` has the action `im $ev.sender $params.nosuch` and the operator presses Enable
- **THEN** the error naming `nosuch` is shown in the row, and `greet` is listed as disabled

#### Scenario: Enabled
- **WHEN** the operator presses Enable on `greet`, whose checks pass
- **THEN** `greet` is listed as enabled, and Enable is not usable in its row

### Requirement: Parameters on the tab
An opened handler SHALL show its parameters as the Global variables section shows the globals, each opening to its value or its elements with the same controls (see "The value of an opened variable", "The elements of an opened list or set", "Clearing a list or a set" and "Deleting a variable"), the forms sent after `handler NAME param PARAM`. They SHALL be usable while the handler is enabled; the bot refuses what it refuses then.

#### Scenario: A set of an enabled handler
- **WHEN** `tp` is enabled with the test `$ev.sender in $params.trusted` and the operator adds `John Roe` to its parameter `trusted`
- **THEN** the bot is sent `handler tp param trusted add` with `John Roe` as one argument, `tp` stays enabled, and its test holds for John Roe's offers

### Requirement: Making a parameter on the tab
An opened handler SHALL have a form under its parameters that makes a parameter as "Making a variable" makes a global, sending `handler NAME param PARAM type TYPE`, usable while the handler is enabled.

#### Scenario: A parameter made
- **WHEN** the operator makes the parameter `note` of the type `string` for the enabled `greet`
- **THEN** `note` is among the parameters of `greet` with no value, and `greet` stays enabled

### Requirement: The filter on the tab
An opened handler SHALL show its filter entries numbered as `handler NAME show` numbers them, each with a Remove button that sends `handler NAME filter remove N`; a Clear button that sends `handler NAME filter clear` after a confirmation naming the handler; and a box with an Add button that sends `handler NAME filter expression` with the box's text split as a console line splits it (see `web-server`, "Console lines"). An error SHALL be shown in the row, the box keeping its text.

#### Scenario: A test added
- **WHEN** `greet` is disabled and the operator types `$ev.offline == false` and presses Add
- **THEN** the bot is sent `handler greet filter expression $ev.offline == false`, and `greet` has that test as its last entry

#### Scenario: An entry removed
- **WHEN** the disabled `greet` has two entries and the operator presses Remove on entry 1
- **THEN** the bot is sent `handler greet filter remove 1`, and the entry that was second is shown as entry 1

### Requirement: The filter of an enabled handler
While the handler is enabled, Remove, Clear and Add of its filter SHALL NOT be usable, and the row SHALL say that the handler is to be disabled first.

#### Scenario: Enabled
- **WHEN** `greet` is enabled and its row is opened
- **THEN** Remove, Clear and Add are not usable, and the row says to disable `greet` first

### Requirement: The pause period on the tab
An opened handler SHALL show a box holding its pause period and a Set button that sends `handler NAME pause period` with the box's text. It SHALL be usable while the handler is enabled, and the period SHALL apply at once as `event-handlers`, "When a pause runs", says. An error SHALL be shown in the row, the box keeping its text.

#### Scenario: Set on an enabled handler
- **WHEN** `greet` is enabled with the pause `0`, and the operator types `10m` and presses Set
- **THEN** the bot is sent `handler greet pause period 10m`, `greet` stays enabled, and its row shows `10m`

#### Scenario: Not a duration
- **WHEN** the operator types `soon` and presses Set
- **THEN** the error naming `soon` is shown, and the pause period is as it was

### Requirement: The action on the tab
An opened handler SHALL show its action in a field of several lines: the lines `handler NAME show` gives under `action:`, with the two blanks in front of each taken away, empty for a handler with no action. In the field Enter SHALL start a new line.

#### Scenario: An action with a block
- **WHEN** the disabled `hello` has the action `for av in $nearby.avatars`, `  say hi`, `end for`, and the operator opens its row
- **THEN** the field holds the three lines, the second still two blanks in

### Requirement: Saving an action
An opened handler SHALL have a Save button that sends `handler NAME action` with the field's text as the body (see `handler-bodies`, "The forms of a body on the control socket"), and the page SHALL send nothing while the field is empty. The answer or the error SHALL be shown in the row, the field keeping its text after an error.

#### Scenario: Saved
- **WHEN** the disabled `greet` is opened, the operator writes `im $ev.sender hello` and `im $ev.sender again` and presses Save
- **THEN** the action of `greet` has those two commands

#### Scenario: A wrong line
- **WHEN** the field holds `sya hello` and the operator presses Save
- **THEN** the error naming `sya` is shown, the field still holds `sya hello`, and the action is as it was

### Requirement: The action of an enabled handler
While the handler is enabled the field of its action SHALL NOT be editable, Save SHALL NOT be usable, and the row SHALL say that the handler is to be disabled first.

#### Scenario: Enabled
- **WHEN** `greet` is enabled and its row is opened
- **THEN** the field shows its action and cannot be changed, Save is not usable, and the row says to disable `greet` first

### Requirement: Deleting a handler
An opened handler SHALL have a Delete button that sends `handler NAME delete` after a confirmation that names the handler and, where it has dependent handlers, says that they are deleted with it and names them.

#### Scenario: With a dependent handler
- **WHEN** `greet` and `greet:pause` exist and the operator presses Delete on `greet`
- **THEN** the confirmation names `greet` and `greet:pause`, and after it neither is in the list

#### Scenario: Cancelled
- **WHEN** the operator presses Delete on `greet` and cancels
- **THEN** nothing is sent, and `greet` is still in the list

### Requirement: Confirmations of the Scripts tab
A confirmation of the Scripts tab SHALL be a dialog with a button that goes on and one that cancels, focused on the cancelling one. Nothing SHALL be sent until the button that goes on is pressed; cancelling, the Escape key and a click outside the dialog SHALL send nothing.

#### Scenario: Escape
- **WHEN** the confirmation of deleting `greeting` is open and the operator presses Escape
- **THEN** nothing is sent, and `greeting` is still in the list

### Requirement: The tab's changes are the operator's commands
Every command the Scripts tab sends because the operator pressed a button SHALL NOT be marked as the page's own: it SHALL be logged and SHALL be the exempt command of an RLV override as any command of the operator (see `web-server`, "Commands from the page"). After its answer the page SHALL read again the list and the row the command changed, marked as its own.

#### Scenario: Logged
- **WHEN** the operator adds `Jane Doe` to `trusted` on the tab
- **THEN** the operator log has the line for `global trusted add` as for the same command from `rslbot ctl`

### Requirement: Edits are not overwritten
When the page reads a row again while the operator has changed one of its boxes or fields and not sent it, the box or field SHALL keep the operator's text, and the row SHALL say that the value has changed elsewhere, with a control that replaces the text by what the bot now holds. A row whose entry no longer exists SHALL say so and keep the operator's text until the row is closed.

#### Scenario: Changed from elsewhere while edited
- **WHEN** the operator has typed a new line into the action of the disabled `greet`, and `rslbot ctl handler greet action say hi` is run
- **THEN** the field still holds the operator's text, the row says that the action changed elsewhere, and the control puts `say hi` into the field

#### Scenario: Deleted from elsewhere
- **WHEN** the row of `greeting` is open with typed text and `rslbot ctl global greeting delete` is run
- **THEN** the row says that `greeting` no longer exists and keeps the typed text

### Requirement: Script text is shown as text
Names, values, elements, filter entries and the lines of bodies SHALL be shown on the Scripts tab as text, never read as markup, whatever they hold.

#### Scenario: Markup in a value
- **WHEN** the global `greeting` holds `<b>hi</b>`
- **THEN** the tab shows the text `<b>hi</b>` as it is, and nothing in bold
