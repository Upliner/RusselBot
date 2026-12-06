# script-dialogs Specification

## Purpose

The dialogs scripted objects send the bot's avatar, a menu of buttons or a box for a text: reading them, numbering them, keeping those that wait for the operator and a history of those that were closed, how a command names a dialog, and the commands by which an operator lists, answers and ignores them. A dialog is answered or ignored on the operator's command or on that of a handler the operator made (`event-handlers`, "Answering a dialog"), and by nothing else. The tab of the page is in `web-ui`, and what RLV does to an answer is in `rlv-restrictions`.

## Requirements

### Requirement: Read script dialogs
While connected, the bot SHALL read every dialog a script sends its avatar, each with:

- the object's UUID and its name;
- the object's owner: an avatar with the name the dialog gives when it gives a first name, and otherwise a group with the name it gives; and the owner's UUID when the dialog carries one, which is unknown when it does not;
- the text, with its line ends;
- the chat channel;
- its kind: a text box when its one button is `!!llTextBox!!`, and otherwise buttons, with their labels in the order the dialog gives them. Of a dialog with more than 12 buttons the first 12 SHALL be kept.

The bot SHALL NOT ask the simulator or the grid anything on account of a dialog, and SHALL send nothing when it reads one.

#### Scenario: Menu from an avatar's object
- **WHEN** the object `Vendor`, owned by Jane Doe, sends the avatar a dialog with the text `Pick a colour`, the channel -7700 and the buttons `Red`, `Green` and `Blue`
- **THEN** the bot has a dialog of the kind buttons from `Vendor`, owned by the avatar `Jane Doe`, on channel -7700, with the three labels in that order

#### Scenario: Text box
- **WHEN** an object sends the avatar a text box asking for a door code
- **THEN** the bot has a dialog of the kind text box, with no buttons

#### Scenario: Object owned by a group
- **WHEN** a dialog arrives with an empty first name and the last name `Builders`
- **THEN** its owner is the group `Builders`

#### Scenario: No owner UUID
- **WHEN** a simulator sends a dialog without the block that carries the owner's UUID
- **THEN** the dialog is read, and its owner's UUID is unknown

### Requirement: Dialog numbers
The bot SHALL give every dialog it reads a number: 1 for the first after the bot starts, and one more for each that follows. A number SHALL NOT be given a second time while the bot process lives, also not after a session was lost and the avatar has logged in again, and also not when the dialog that had it is forgotten.

#### Scenario: Counting up
- **WHEN** the bot has just started and three dialogs arrive
- **THEN** they have the numbers 1, 2 and 3

#### Scenario: After a new login
- **WHEN** dialog 3 was the last before the session was lost, and a dialog arrives after the next login
- **THEN** it has the number 4

### Requirement: Dialogs that wait
A dialog SHALL wait from when it is read until it is answered with `dialog answer`, ignored with `dialog ignore`, or forgotten. The bot SHALL keep the latest dialog of each object and chat channel: when a dialog arrives from an object and on a channel of which one waits already, the older SHALL be forgotten. It SHALL keep at least the 100 it read last, and when it forgets one to keep to such a bound it SHALL forget the oldest. All waiting dialogs SHALL be forgotten when the session ends. A dialog SHALL keep waiting when the avatar leaves the region it was sent in. The bot SHALL answer or ignore a dialog only on a command: the operator's, or one of an action of a handler the operator made (see `event-handlers`, "Answering a dialog").

#### Scenario: Menu sent again
- **WHEN** dialog 5 of `Vendor` on channel -7700 waits and `Vendor` sends another dialog on channel -7700
- **THEN** the new dialog waits as 6, and 5 does not wait and is not in the history

#### Scenario: Two channels of one object
- **WHEN** `Vendor` sends a dialog on channel -7700 and then one on channel -7701
- **THEN** both wait

#### Scenario: Session lost
- **WHEN** two dialogs wait and the session ends
- **THEN** `dialog list` is answered with no text

#### Scenario: Teleport
- **WHEN** a dialog of an attachment waits and the avatar teleports to another region
- **THEN** the dialog still waits and can be answered

#### Scenario: A handler answers
- **WHEN** the operator has made and enabled a handler for `dialog:buttons` with the action `dialog answer $ev Yes`, and a menu with `Yes` and `No` arrives
- **THEN** the menu is answered with `Yes` and no longer waits

#### Scenario: No handler
- **WHEN** no handler is made for a `dialog` event and a menu arrives
- **THEN** the menu waits until the operator answers or ignores it

### Requirement: History of closed dialogs
A dialog that was answered or ignored SHALL be closed: it SHALL be kept with its state, `answered` or `ignored`, and, when answered, with the label or the text that was sent. The bot SHALL keep the 100 dialogs closed last and SHALL forget an older one. A dialog that was forgotten while it waited SHALL NOT be kept. Closed dialogs SHALL be kept until the bot process ends, across session losses and logins. A closed dialog SHALL NOT be answered or ignored again.

#### Scenario: Answered
- **WHEN** dialog 6 is answered with `Green`
- **THEN** `dialog list` does not list it, and `dialog list all` lists it as `answered` with `Green`

#### Scenario: The hundred and first
- **WHEN** 101 dialogs have been answered one after another
- **THEN** `dialog list all` lists the last 100 of them and not the first

#### Scenario: Kept across a login
- **WHEN** dialog 6 was answered, the session is lost and the avatar logs in again
- **THEN** `dialog list all` still lists dialog 6

### Requirement: Naming a dialog
`<which>` SHALL be one argument and SHALL be read as the first of these forms that fits:

| Form | The dialog it names |
|---|---|
| Decimal digits only | the dialog with that number |
| `last` | the waiting dialog read last |
| A UUID, a colon and a chat channel as a decimal number, which may be negative | the waiting dialog of that object on that channel |
| A UUID | the waiting dialog read last among those whose object's UUID or owner's UUID it is |
| A name, in the forms an entry has (see `permission-requests`, "Auto-accept rules") | the waiting dialog read last among those whose owner is an avatar of that name |

Names SHALL be compared as entries are, so that `Jane Resident`, `jane.resident` and `jane` are one name; a group's name SHALL NOT name a dialog. The bot SHALL NOT look `<which>` up on the grid. A command SHALL be answered with an error and SHALL do nothing when `<which>` fits none of the forms; when it names no waiting dialog, the error naming `<which>`; and when it is the number of a closed dialog, the error saying that this dialog was answered or was ignored.

#### Scenario: By number
- **WHEN** dialogs 5 and 6 wait and `rslbot ctl dialog ignore 5` is run
- **THEN** dialog 5 is ignored and 6 still waits

#### Scenario: Object and channel
- **WHEN** `Vendor` has one dialog waiting on channel -7700 and one on -7701, and `<which>` is the UUID of `Vendor`, a colon and `-7700`
- **THEN** it names the dialog on channel -7700

#### Scenario: Bare UUID of the object
- **WHEN** `<which>` is the UUID of `Vendor` in the same state, and the dialog on -7701 was read last
- **THEN** it names the dialog on channel -7701

#### Scenario: Owner by name
- **WHEN** a dialog of an object owned by Jane Doe waits and `<which>` is `jane.doe`
- **THEN** it names that dialog

#### Scenario: Number of a closed dialog
- **WHEN** dialog 6 was answered and `rslbot ctl dialog answer 6 Red` is run
- **THEN** nothing is sent and the command exits with status 1 saying that dialog 6 was answered

#### Scenario: Stale number after a new menu
- **WHEN** dialog 5 was replaced by dialog 7 of the same object and channel, and `rslbot ctl dialog answer 5 Red` is run
- **THEN** nothing is sent, dialog 7 still waits, and the error says that no dialog 5 waits

#### Scenario: Nothing waits
- **WHEN** no dialog waits and `rslbot ctl dialog answer last Yes` is run
- **THEN** the command exits with status 1 saying that no dialog waits

### Requirement: Dialog list command
`dialog list` SHALL list the dialogs that wait, and `dialog list all` those and the closed ones. Both SHALL be carried out whether or not the avatar is connected, SHALL only read, and SHALL be answered with success and one line for each dialog, in the order of their numbers. A line SHALL have these fields, separated by tabs:

1. the number;
2. the state: `waiting`, `answered` or `ignored`;
3. the kind: `buttons` or `text`;
4. the object's UUID;
5. the chat channel;
6. the owner's UUID, or `?` when it is unknown;
7. `avatar` or `group`, as the owner is;
8. the owner's name;
9. the object's name;
10. the text;
11. what was sent, for an answered dialog, and nothing otherwise;
12. and after it one field for each button, in the dialog's order.

A tab, line feed, carriage return or backslash in a field SHALL be written as `\t`, `\n`, `\r` and `\\`. The answer SHALL have no text when there is nothing to list. Any other argument, and more than one, SHALL be answered with an error. No RLV restriction SHALL be applied to these commands, and neither SHALL be the exempt command of an RLV override (see `rlv-restrictions`, "Override exempts one command").

#### Scenario: One waiting menu
- **WHEN** dialog 6 of `Vendor`, owned by Jane Doe, waits on channel -7700 with the text `Pick a colour` and the buttons `Red`, `Green` and `Blue`
- **THEN** `dialog list` prints one line with `6`, `waiting`, `buttons`, the UUID of `Vendor`, `-7700`, Jane Doe's UUID, `avatar`, `Jane Doe`, `Vendor`, `Pick a colour`, an empty field, `Red`, `Green` and `Blue`

#### Scenario: Text of several lines
- **WHEN** a dialog's text is `1. Sit` and `2. Stand` on two lines
- **THEN** its line has the text as `1. Sit\n2. Stand` and stays one line

#### Scenario: Text box
- **WHEN** a text box waits
- **THEN** its line has `text` as the kind and no field after the eleventh

#### Scenario: History
- **WHEN** dialog 4 was answered with `Blue`, dialog 5 was ignored and dialog 6 waits
- **THEN** `dialog list` prints the line of 6, and `dialog list all` the lines of 4 as `answered` with `Blue` in the eleventh field, of 5 as `ignored`, and of 6

#### Scenario: None
- **WHEN** no dialog waits
- **THEN** `dialog list` is answered with success and no text

#### Scenario: Not connected
- **WHEN** the bot is waiting to log in again and dialog 4 was answered before
- **THEN** `dialog list all` is answered with success and the line of 4

### Requirement: Dialog answer command
`dialog answer <which> <label> [<index>]` SHALL answer one waiting dialog as a viewer does when its user presses a button or sends a text. `<index>` SHALL be a whole number written in digits only, counting the dialog's buttons from 0. What is sent SHALL be:

| Dialog | `<label>` | `<index>` | Sent |
|---|---|---|---|
| Buttons | a button's label | none | that label, with the place of the first button that has it |
| Buttons | empty | a button's place | that button's label, with that place |
| Buttons | a label | a place | that label with that place, when the button at that place has that label |
| Text box | any text, the empty text included | none | the text |

Labels SHALL be compared byte for byte. The command SHALL be answered with an error, SHALL send nothing and SHALL leave the dialog waiting:

- when the avatar is not connected to a region;
- when `<which>` names no waiting dialog (see "Naming a dialog");
- when, for a dialog with buttons, `<label>` is no button's label, the error naming the label; when `<label>` is empty and no `<index>` is given; when `<index>` is not such a number or is not the place of a button, the error naming the number of buttons; and when `<label>` and `<index>` are both given and the button at that place has another label, the error naming both labels;
- when, for a text box, an `<index>` is given, or the text is longer than 254 bytes in UTF-8;
- when an RLV restriction forbids the answer (see `rlv-restrictions`, "Dialog answers on channel 0").

Otherwise the bot SHALL send the simulator the avatar is in one answer naming the dialog's object and chat channel, and the command SHALL be answered with success once the answer has been handed to the simulator connection, naming the dialog's number, the object and what was sent. The dialog SHALL then be closed as answered. The command SHALL NOT move the avatar or change the bot's placement mode or the held placement.

#### Scenario: By label
- **WHEN** dialog 6 waits with the buttons `Red`, `Green` and `Blue` and `rslbot ctl dialog answer 6 Green` is run
- **THEN** the simulator is sent an answer with the object and the channel of dialog 6, the place 1 and the label `Green`, the command names dialog 6, `Vendor` and `Green`, and dialog 6 no longer waits

#### Scenario: By index
- **WHEN** `rslbot ctl dialog answer 6 "" 2` is run in the same state
- **THEN** the answer sent has the place 2 and the label `Blue`

#### Scenario: Label that is no button
- **WHEN** `rslbot ctl dialog answer 6 green` is run in the same state
- **THEN** nothing is sent, dialog 6 still waits, and the command exits with status 1 naming `green`

#### Scenario: Label and index that disagree
- **WHEN** `rslbot ctl dialog answer 6 Red 2` is run in the same state
- **THEN** nothing is sent and the error names `Red` and `Blue`

#### Scenario: Index past the buttons
- **WHEN** `rslbot ctl dialog answer 6 "" 3` is run in the same state
- **THEN** nothing is sent and the error says that the dialog has 3 buttons

#### Scenario: Two buttons with one label
- **WHEN** a dialog has the buttons `-`, `Up`, `-` and `rslbot ctl dialog answer last -` is run
- **THEN** the answer sent has the place 0 and the label `-`

#### Scenario: Text box
- **WHEN** a text box waits as dialog 8 and `rslbot ctl dialog answer 8 "open sesame"` is run
- **THEN** the answer sent has the label `open sesame`, and dialog 8 is closed as answered with `open sesame`

#### Scenario: Empty text
- **WHEN** `rslbot ctl dialog answer 8 ""` is run for that text box
- **THEN** an answer with an empty label is sent

#### Scenario: Index for a text box
- **WHEN** `rslbot ctl dialog answer 8 "" 0` is run for that text box
- **THEN** nothing is sent and the error says that a text box has no buttons

#### Scenario: Between logins
- **WHEN** the bot is waiting to log in again and `rslbot ctl dialog answer last Yes` is run
- **THEN** the command exits with status 1 saying that the avatar is not connected

### Requirement: Dialog ignore command
`dialog ignore <which>` SHALL close one waiting dialog as ignored (see "Naming a dialog" for `<which>` and its errors). It SHALL send nothing to the grid, and SHALL be answered with success naming the dialog's number and the object. No RLV restriction SHALL be applied to it.

#### Scenario: Ignore
- **WHEN** dialog 6 waits and `rslbot ctl dialog ignore 6` is run
- **THEN** nothing is sent, dialog 6 no longer waits, and `dialog list all` lists it as `ignored`

### Requirement: Malformed dialog commands
`dialog` without a further word, with a word other than `list`, `answer` and `ignore`, or with a number of arguments none of the forms above has, SHALL be answered with an error that names the forms, and nothing SHALL be done.

#### Scenario: No label
- **WHEN** `rslbot ctl dialog answer 6` is run
- **THEN** the command exits with status 1 and its error gives the forms of `dialog answer`

### Requirement: Dialogs appear in the operator log
The bot SHALL write a line to its operator log for every dialog it reads, naming its number, the object with its name and UUID, the owner, and the chat channel, and saying that `rslbot ctl dialog list` shows it and that `rslbot ctl dialog answer` with that number answers it. It SHALL write a line for every `dialog answer` and `dialog ignore` command it carries out, naming the dialog and what was sent, and for every such command it refuses, with the reason. It SHALL write no line for `dialog list`. The line of a `dialog answer` or a `dialog ignore` that a handler gave and that was carried out SHALL say `handler` where the operator's says how the command came, and one that is refused SHALL be written once, by the line `event-handlers`, "Handlers appear in the operator log", asks for, which names the handler.

#### Scenario: Dialog arrives
- **WHEN** `Vendor`, owned by Jane Doe, sends a dialog that becomes dialog 6
- **THEN** the log has a line naming `6`, `Vendor` with its UUID, `Jane Doe` and the channel, and `rslbot ctl dialog answer 6`

#### Scenario: Answer
- **WHEN** `rslbot ctl dialog answer 6 Green` is carried out
- **THEN** the log has a line saying that dialog 6 of `Vendor` was answered with `Green`

#### Scenario: Refused answer
- **WHEN** `rslbot ctl dialog answer 6 green` is refused
- **THEN** the log has a line with the reason

#### Scenario: A handler's answer
- **WHEN** the handler `seat` answers dialog 6 of `Vendor` with `Green`
- **THEN** the log has the line of `seat` starting its action and a line with `handler` saying that dialog 6 of `Vendor` was answered with `Green`

#### Scenario: A handler's answer refused
- **WHEN** the `dialog answer` of `seat` is refused since no button has its label
- **THEN** the log has one line for the refusal, which names `seat`, the command and the reason
