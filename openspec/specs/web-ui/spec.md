# web-ui Specification

## Purpose

The page of the web interface: what the operator sees and can do in a browser. It has a tab each for the world around the avatar, local chat, instant messages, the inventory, the bot's scripts, a command console and the page's own settings, and does everything through the commands and the event stream of `web-server`.

## Requirements

### Requirement: Tabs
The page SHALL have nine tabs, in this order: World, Local chat, IM, Groups, Dialogs, Inventory, Scripts, Console and Settings, and a tenth, Money, between Inventory and Scripts, while the web interface may pay (see "Money tab"). The Scripts tab is that of `web-scripts`. One tab SHALL be shown at a time, World when the page is opened without naming one. The tab shown SHALL be part of the page's address, so that loading the page again, a bookmark, and the browser's back and forward buttons lead to the same tab. Switching tabs SHALL NOT lose what the other tabs hold: text typed and not sent, the results of scans, the folders opened, the console's output, and whether the Dialogs tab shows its history, and the rows opened on the Scripts tab.

#### Scenario: First visit
- **WHEN** the page is opened at `/`
- **THEN** the World tab is shown

#### Scenario: Reload
- **WHEN** the operator is on the IM tab and loads the page again
- **THEN** the IM tab is shown

#### Scenario: Order of the tabs
- **WHEN** the page is opened and the web interface may not pay
- **THEN** the tabs are World, Local chat, IM, Groups, Dialogs, Inventory, Scripts, Console and Settings

#### Scenario: Order with Money
- **WHEN** the page is opened and the web interface may pay
- **THEN** the tabs are World, Local chat, IM, Groups, Dialogs, Inventory, Money, Scripts, Console and Settings

#### Scenario: Half-typed message
- **WHEN** the operator types a message on the Local chat tab, looks at the World tab and comes back
- **THEN** the typed text is still in the box

#### Scenario: Half-typed text of a text box
- **WHEN** the operator types into the box of a waiting text box on the Dialogs tab, looks at the World tab and comes back
- **THEN** the typed text is still in the box

### Requirement: The page fits a phone
The page SHALL be usable on a screen 360 CSS pixels wide without scrolling sideways.

#### Scenario: Phone
- **WHEN** the page is opened on a phone held upright
- **THEN** every tab can be reached and used without scrolling sideways

### Requirement: Status panel
The World tab and the Local chat tab SHALL show the same status panel: the avatar's name, whether the avatar is connected, and while it is, the region, the position, what it sits on with the seat's name when the bot knows it, and whether the bot is holding a placement or in manual mode. The panel SHALL show what the `status` command answers (see `avatar-commands`, "Status command") and SHALL follow it by the event stream, without the operator doing anything. The balance and the limit SHALL NOT be on the panel: the Money tab shows them (see "Money header").

#### Scenario: Seated
- **WHEN** the avatar is seated on the held object `Park Bench` in `Target`
- **THEN** the panel shows the region `Target`, the position, the seat `Park Bench` and that the bot is holding

#### Scenario: Teleport from elsewhere
- **WHEN** `rslbot ctl tp 128 128 25 Home` is run while the page is open
- **THEN** the panel shows `Home` and the new position once the avatar has arrived, without the page being loaded again

#### Scenario: Between logins
- **WHEN** the bot is waiting to log in again
- **THEN** the panel shows the avatar's name, says that the avatar is not connected and shows no region, position or seat

### Requirement: Teleport form
The World tab SHALL have a teleport form with a text box each for X, Y, Z and the region name, and a button. The button SHALL send `tp` with X and Y, with Z when its box is filled, and with the region's name as one argument when its box is filled, so that an empty Z keeps the current height and an empty region stays in the current region as `tp` says (see `avatar-commands`, "Teleport command").

#### Scenario: Another region
- **WHEN** the operator fills in `128`, `128`, `25` and `Blue Lagoon` and presses the button
- **THEN** the bot is sent `tp 128 128 25` with `Blue Lagoon` as one argument, and the form shows the answer once the avatar has arrived

#### Scenario: Within the region, keeping the height
- **WHEN** the operator fills in `40` and `200` only
- **THEN** the bot is sent `tp 40 200`

### Requirement: Teleport form checks and answers
The page SHALL NOT send the teleport form's command, and SHALL mark the box, when X or Y is empty or a filled coordinate is not a number. While the teleport goes on the form SHALL show that it does, and SHALL then show the command's answer or its error.

#### Scenario: Not a number
- **WHEN** the operator fills in `12o` as X
- **THEN** nothing is sent and the X box is marked

#### Scenario: Teleport refused
- **WHEN** a collar holds `tploc` and the operator presses the button
- **THEN** the form shows the error naming `tploc`

### Requirement: Standing up
The World tab SHALL have a button that sends `stand`, and SHALL show the command's answer or its error.

#### Scenario: Stand
- **WHEN** the avatar is seated and the operator presses the button
- **THEN** the avatar stands up and the status panel shows no seat

### Requirement: Avatar scan
The World tab SHALL have a button that lists the avatars in the region with `scan avatars`, with a box for a distance that is passed on when filled. The list SHALL have a row for each line of the answer, in its order, with the avatar's name, its display name where it differs, its distance and its position, and SHALL write what the answer gives as `?` as unknown. The list SHALL stay as it is until the operator scans again, and SHALL say when it was made.

#### Scenario: Listing
- **WHEN** two avatars are in the region and the operator presses the button
- **THEN** the list has two rows, the nearer first

#### Scenario: Scan refused
- **WHEN** a collar holds `shownearby` and the operator presses the scan button
- **THEN** the tab shows the error naming `shownearby` and the list is not changed

### Requirement: Buttons of the avatar scan
Each row of the avatar scan SHALL have a button that teleports the avatar to that avatar: `tp` with the row's X and Y, and with its Z unless that is unknown, in the current region. A row whose avatar's UUID is known SHALL have a button that opens the conversation with that avatar on the IM tab.

#### Scenario: Teleport to an avatar
- **WHEN** the operator presses the teleport button of a row whose position is `103,100,25`
- **THEN** the bot is sent `tp 103 100 25`

#### Scenario: Unknown height
- **WHEN** the operator presses the teleport button of a row whose position is `128,64,?`
- **THEN** the bot is sent `tp 128 64`

#### Scenario: Open the conversation
- **WHEN** the operator presses the IM button of the row of Jane Doe
- **THEN** the IM tab is shown with the conversation with Jane Doe open

### Requirement: Object scan
The World tab SHALL have a button that lists the objects around the avatar with `scan --position`, with a box for a distance and a box for a part of the name, passed on as the distance and as `-n` when filled. The list SHALL have a row for each line of the answer, in its order, with the object's name, description, distance, owner's name and flags. The list SHALL stay as it is until the operator scans again, and SHALL say when it was made.

#### Scenario: Listing with a filter
- **WHEN** the operator fills in `20` and `bench` and presses the button
- **THEN** the bot is sent `scan --position 20 -n bench` and the list shows the objects of the answer, nearest first

#### Scenario: Nothing nearby
- **WHEN** the scan's answer has no lines
- **THEN** the tab says that nothing was found

### Requirement: Buttons of the object scan
Each row of the object scan SHALL have three buttons: one that teleports the avatar to the object, `tp` with the row's position in the current region; one that sends `sit` with the object's UUID; and one that sends `touch` with the object's UUID.

#### Scenario: Sit
- **WHEN** the operator presses the sit button of the row of `Park Bench`
- **THEN** the bot is sent `sit` with the bench's UUID, and the row shows the answer or the error

#### Scenario: Touch
- **WHEN** the operator presses the touch button of a row
- **THEN** the object is touched once

#### Scenario: Teleport to an object
- **WHEN** the operator presses the teleport button of a row whose position is `50,60,22`
- **THEN** the bot is sent `tp 50 60 22`

### Requirement: Results and errors are shown
Every command the operator sends from a control of the page SHALL be followed by its outcome where the operator looks: the control SHALL show that the command is under way until it is answered, and the page SHALL then show the answer's text or, set apart from it, the error's text, next to the control or in a place for messages that is visible on every tab. An error SHALL stay until the operator dismisses it or sends the same control's command again.

#### Scenario: Refused sit
- **WHEN** the operator presses a sit button and the bot answers with an error
- **THEN** the error's text is shown and stays when the operator switches tabs and comes back

### Requirement: A command under way is not sent twice
A control whose command is under way SHALL NOT send it a second time.

#### Scenario: Double click
- **WHEN** the operator presses the teleport button twice in a second
- **THEN** one `tp` is sent

### Requirement: Local chat tab
The Local chat tab SHALL show, beside the status panel, the local chat the message log records and, among it, the instant messages of objects (kind `object`), as the event stream gives them and with what the bot kept from before the page was opened: one line per message, in the order the bot recorded them, oldest first, each with its time. A line of local chat SHALL have the speaker and the text put together as the local chat contact of the XMPP gateway puts them (see `xmpp-gateway`, "Local chat contact"). An object's instant message SHALL be written as the gateway's objects mode `local` writes it (see `xmpp-gateway`, "Object instant messages in the mode local"): the object's name, ` [im]: ` and the text; one stored while the avatar was offline SHALL be marked so. Which of these lines are shown is for the filters to say (see "Chat filters").

#### Scenario: Chat heard
- **WHEN** Jane Doe, display name `Janey`, says `hi all` near the avatar
- **THEN** the tab shows `Janey (Jane Doe): hi all` with its time, within a second

#### Scenario: Whispers, shouts, kinds and /me
- **WHEN** Jane Doe, display name `Janey`, whispers `psst`, shouts `HEY` and says `/me waves`, and an object named `Collar` says `ready` to its owner
- **THEN** the tab shows `Janey (Jane Doe) whispers: psst`, `Janey (Jane Doe) shouts: HEY`, `Janey (Jane Doe) waves` and `Collar [owner]: ready`, as the local chat contact of the XMPP gateway shows them

#### Scenario: Instant message of an object
- **WHEN** an object named `Collar` says `ready` to its owner, then sends the avatar the instant message `locked`, and Jane Doe then says `hi` near the avatar
- **THEN** the tab shows `Collar [owner]: ready`, `Collar [im]: locked` and `Jane Doe: hi`, in this order, each with its time

#### Scenario: Object whose UUID the simulator did not give
- **WHEN** the simulator delivers an instant message of `Vendor` with the text `sold` and without the object's UUID
- **THEN** the Local chat tab shows `Vendor [im]: sold`, and the IM tab gets nothing

#### Scenario: Stored while offline
- **WHEN** `Collar` sent the avatar an instant message while it was offline, the bot fetched it after its login, and the page is opened
- **THEN** the line of `Collar` has the time the message was sent and is marked as stored while the avatar was offline

### Requirement: Local chat follows the newest line
A new line that the filters show (see "Chat filters"), of local chat or an object's instant message, SHALL appear without the operator doing anything. The view SHALL follow the newest line while it shows the end of the chat, and SHALL stay where it is, saying that there are new lines, while the operator has scrolled back. A line the filters hide SHALL do neither (see "Hidden lines are counted").

#### Scenario: Reading back
- **WHEN** the operator has scrolled back and three new lines arrive
- **THEN** the view does not move, and the tab says that there are new lines

### Requirement: Speaking in local chat
The Local chat tab SHALL have a box for a message: sending it, with a button or the Enter key, SHALL send `say` with the text as it was typed, so that the chat-bar forms of `message-send` apply. The box SHALL be emptied when the command is answered with success; on an error the text SHALL stay and the error be shown. The avatar's own lines SHALL appear when the simulator delivers them back as chat, as every other line does.

#### Scenario: Speaking
- **WHEN** the operator types `hello everyone` and presses Enter
- **THEN** the avatar says `hello everyone` on channel 0, the box is empty, and the avatar's line appears in the chat

#### Scenario: Chat bar forms
- **WHEN** the operator sends `/shout come here` and then `/7 open`
- **THEN** the avatar shouts `come here` on channel 0 and then says `open` on channel 7

#### Scenario: Too long
- **WHEN** the operator sends a message of 2000 bytes
- **THEN** the error is shown, nothing is said, and the text is still in the box

### Requirement: Avatars in chat range
The Local chat tab SHALL list the avatars within chat range, from `scan avatars chat`: each with its name, its display name where it differs, and its distance. While the avatar is not connected, or a refresh is refused, the list SHALL be empty and say why.

#### Scenario: Nearby list closed
- **WHEN** a collar holds `shownearby`
- **THEN** the list is empty and names `shownearby`, and chat is still shown and can still be sent

### Requirement: Refreshing the avatars in chat range
The page SHALL refresh the list of the avatars in chat range by itself when the Local chat tab is shown, when the status panel's region changes, every 15 seconds while the tab is shown and the browser's window is visible, and when it has found the bot again; and when the operator presses the list's refresh button. Every refresh but the button's SHALL be marked as the page's own (see `web-server`, "Requests the page makes by itself").

#### Scenario: Someone walks up
- **WHEN** an avatar comes within 20 metres while the tab is shown
- **THEN** it is in the list within 15 seconds

#### Scenario: Tab not shown
- **WHEN** the World tab is shown, or the browser's window is hidden
- **THEN** the page sends no `scan avatars chat`

### Requirement: IM tab
The IM tab SHALL show a list of conversations and the conversation chosen from it. There SHALL be one conversation for each avatar that an instant message the page has got was from or to, one for each avatar of whom a request waits that the tab shows (see "Requests in a conversation"), and one, named as the grid's, for the messages of the other kinds than `object` that carry no avatar's UUID. An instant message of an object SHALL have no conversation and SHALL NOT be shown on the IM tab, whether or not it carries the object's UUID: it is a line of the Local chat tab (see "Local chat tab"). The list SHALL have the conversations of which such a request waits first and the others after them, and SHALL be ordered within each of the two by the time of each conversation's newest message, or of its newest waiting request where that is later, newest first.

#### Scenario: Message arrives
- **WHEN** Jane Doe sends the avatar `hello` while the IM tab shows another conversation
- **THEN** Jane Doe's conversation is first in the list and holds `hello`

#### Scenario: Message of an object
- **WHEN** an object named `Collar` sends the avatar an instant message while the IM tab is shown
- **THEN** the list of conversations is as it was, and the message is a line of the Local chat tab

#### Scenario: Offer from a stranger
- **WHEN** John Roe, of whom the page has no message, offers the avatar a teleport, and the offer waits
- **THEN** the list has a conversation with John Roe

#### Scenario: Request before newer messages
- **WHEN** Jane Doe's teleport offer has waited for an hour and John Roe sends the avatar `hello` now
- **THEN** Jane Doe's conversation is first in the list and John Roe's second

### Requirement: Messages in a conversation
A conversation SHALL be named by the avatar's display name and legacy name, or as the grid's, and SHALL show its messages oldest first, each with its time; the ones the bot sent SHALL be set apart from the ones it received, those of kind `im_auto` marked as sent by the bot itself, and those stored while the avatar was offline marked so.

#### Scenario: Autoreply
- **WHEN** the bot answers John Roe's message with its autoreply
- **THEN** John Roe's conversation holds his message and then the autoreply, marked as sent by the bot itself

### Requirement: Answering in a conversation
A conversation with an avatar SHALL have a box for a message: sending it, with a button or the Enter key, SHALL send `im` with the avatar's UUID and the text. The box SHALL be emptied on success; on an error the text SHALL stay and the error be shown. The message SHALL appear in the conversation when its `im_out` record arrives, as one sent from anywhere else does. The grid's conversation SHALL have no box and SHALL say that it cannot be answered.

#### Scenario: Reply
- **WHEN** the operator opens Jane Doe's conversation, types `see you` and presses Enter
- **THEN** Jane Doe receives the IM `see you`, and it appears in the conversation as sent

#### Scenario: Sent from the control socket
- **WHEN** the operator runs `rslbot ctl im "Jane Doe" hi` while the page is open
- **THEN** `hi` appears in Jane Doe's conversation as sent

#### Scenario: Object
- **WHEN** an object named `Collar` sends the avatar an IM
- **THEN** there is no conversation named `Collar` and nowhere to answer it: the message is a line of the Local chat tab

#### Scenario: The grid's conversation
- **WHEN** the grid itself sends the avatar an instant message that carries no avatar's UUID
- **THEN** it is in the conversation named as the grid's, which has no box for a message

#### Scenario: Not connected
- **WHEN** the operator sends a message while the bot is between logins
- **THEN** the error is shown, the text stays in the box, and nothing is sent later

### Requirement: Opening a conversation
The IM tab SHALL have a box that takes an avatar as `im` takes one, a name or a UUID, and opens a conversation with it. A conversation opened by a UUID SHALL be that avatar's. A conversation opened by a name SHALL send its first message as `im` with that name; when the bot answers with success, the conversation SHALL become that of the avatar the message went to, together with the messages the page already has of that avatar, and later messages SHALL go to its UUID.

#### Scenario: By name
- **WHEN** the operator types `jane.doe`, then `hi` in the conversation that opens, and the grid knows Jane Doe
- **THEN** Jane Doe receives `hi`, and the conversation is named `Jane Doe` and holds `hi` as sent

#### Scenario: Already talking
- **WHEN** Jane Doe has sent the avatar messages before, and the operator opens a conversation by typing `Jane Doe` and sends `hi`
- **THEN** there is one conversation with Jane Doe, holding her messages and `hi`

### Requirement: Opening a conversation with an unknown name
When the bot answers the first message of a conversation opened by a name with an error saying that it knows no such avatar, the error SHALL be shown and the conversation SHALL stay open with the text, to be corrected or closed.

#### Scenario: Unknown name
- **WHEN** the operator opens a conversation with `Nobody Here` and sends `hi`
- **THEN** the error naming `Nobody Here` is shown, nothing is sent, and `hi` is still in the box

### Requirement: Empty conversations are not kept
A conversation the operator opened and has sent nothing in SHALL be gone when the page is loaded again.

#### Scenario: Opened and left
- **WHEN** the operator opens a conversation with John Roe, who has sent the avatar nothing, sends nothing, and loads the page again
- **THEN** there is no conversation with John Roe

### Requirement: Friend list
The IM tab SHALL list the avatar's friends, from `friends`: each with its name, its display name where it differs, and whether it is online, offline or does not show it, in the order of the answer, the friends that are online first. Choosing a friend SHALL open the conversation with it, by its UUID. While the avatar is not connected the list SHALL say so.

#### Scenario: Who is online
- **WHEN** John Roe is online and Ann Poe is offline
- **THEN** John Roe is listed before Ann Poe, each marked with its status

#### Scenario: Conversation with a friend
- **WHEN** the operator chooses John Roe and sends `hello`
- **THEN** `im` is sent with John Roe's UUID, without a name lookup

### Requirement: Refreshing the friend list
The page SHALL refresh the friend list by itself when the IM tab is shown, every 60 seconds while the tab is shown and the browser's window is visible, and when it has found the bot again; and when the operator presses the list's refresh button. Every refresh but the button's SHALL be marked as the page's own.

#### Scenario: Friend comes online
- **WHEN** Ann Poe logs in while the IM tab is shown
- **THEN** she is shown as online within a minute

### Requirement: New messages are marked
A conversation that has got a message the bot received while the operator was not looking at it SHALL show how many, and the IM tab's label SHALL show that there are some, until the operator opens that conversation. The Local chat tab's label SHALL show that there are new lines when a line that its filters show (see "Chat filters") arrives while another tab is shown, until the operator shows that tab. An object's instant message is a line of the Local chat tab: it SHALL mark that tab's label as its other lines do and SHALL NOT mark the IM tab's. A line the filters hide SHALL mark nothing. Messages the bot sent, and messages kept from before the page was opened, SHALL NOT be marked.

#### Scenario: IM while on another tab
- **WHEN** Jane Doe sends two messages while the World tab is shown
- **THEN** the IM tab's label is marked, and her conversation shows 2 until it is opened

#### Scenario: Object's message while on another tab
- **WHEN** `Collar` sends the avatar an instant message while the World tab is shown and the filter `obj-im` is on
- **THEN** the Local chat tab's label is marked and the IM tab's is not

#### Scenario: Hidden line
- **WHEN** the filter `obj-owner` is off and `Collar` says `ready` to its owner while the World tab is shown
- **THEN** no tab's label is marked

#### Scenario: History is not new
- **WHEN** the page is opened and gets twenty kept messages
- **THEN** no tab and no conversation is marked

### Requirement: Inventory tab
The Inventory tab SHALL show the avatar's inventory as a tree that starts with the entries of My Inventory. The page SHALL list a folder, with `inventory -n` and the folder's UUID, when the operator opens it, and My Inventory itself when the tab is first shown; it SHALL NOT ask for the whole inventory at once. Folders SHALL come before items, each kind in the order of the answer. A folder that was opened SHALL have a way to list it again.

#### Scenario: Opening a folder
- **WHEN** the operator opens the folder `Objects`, which holds `Radio` and the folder `Bot gear`
- **THEN** the bot is sent `inventory -n` with the folder's UUID, and the tree shows `Bot gear` and then `Radio` under `Objects`

#### Scenario: Large inventory
- **WHEN** the avatar's inventory holds 20,000 items in 800 folders and the tab is opened
- **THEN** the bot is asked for the entries of My Inventory only

#### Scenario: Inventory closed by RLV
- **WHEN** a collar holds `showinv` and the tab is opened
- **THEN** the tab shows the error naming `showinv` in place of the tree

### Requirement: Inventory entries
An entry of the Inventory tab SHALL show its name, its type, its attachment point or kind of clothing where the listing gives one, whether it is attached now, and what the avatar may not do with it where the listing gives `nocopy`, `nomod` or `notransfer`: `no copy`, `no modify` and `no transfer`.

#### Scenario: Attached object
- **WHEN** the folder shown holds the object `Radio`, attached to the left hand
- **THEN** its entry shows `Radio`, its type, `Left Hand` and that it is attached

#### Scenario: Object that cannot be copied
- **WHEN** the folder shown holds the object `Hat`, whose line has `nocopy` in its sixth field
- **THEN** its entry shows `no copy`

#### Scenario: Item the avatar may do everything with
- **WHEN** the folder shown holds the notecard `Rules`, whose line has `-` in its sixth field
- **THEN** its entry says nothing about permissions

### Requirement: Attached view
The Inventory tab SHALL have a switch that shows, in place of the tree, what is attached to the avatar now, from `inventory -a`, each entry with its path.

#### Scenario: What is worn
- **WHEN** the operator switches to the attached view while the avatar wears three objects
- **THEN** three entries are listed with their paths, each with Detach and Touch

### Requirement: Inventory actions
An entry of the Inventory tab SHALL offer these actions, each a command with the entry's UUID, and no others:

| Entry | Actions |
|---|---|
| object that is not attached | Attach (`attach`) |
| object that is attached | Detach (`detach`), Touch (`touch`) |
| clothing | Wear (`wear`), Take off (`detach`) |
| body part | Wear (`wear`) |
| landmark | Teleport (`tplm`) |
| link | Wear (`wear`), Take off (`detach`) |
| folder, and every other type | none |

Opening an attached object to its parts (see "Opening an attached object on the Inventory tab") and giving an item (see "Give button of an inventory entry") are not among these actions and are offered beside them.

#### Scenario: Teleport to a landmark
- **WHEN** the operator presses Teleport on the landmark `Club entrance`
- **THEN** the bot is sent `tplm` with the landmark's UUID, the entry shows that the teleport is under way, and the answer naming the region, or the error, is shown once the teleport has ended

#### Scenario: Landmark teleport refused
- **WHEN** a collar holds `tplm` and the operator presses Teleport on a landmark
- **THEN** the error naming `tplm` is shown and the avatar stays where it is

#### Scenario: Link to a landmark
- **WHEN** a folder holds a link to the landmark `Club entrance`
- **THEN** the link's entry has Wear and Take off, as every link has, and no Teleport

#### Scenario: Touch an attachment
- **WHEN** the operator presses Touch on the attached `Radio`
- **THEN** the bot is sent `touch` with the radio's inventory UUID, and the radio's script gets one touch

#### Scenario: Take off clothing
- **WHEN** the operator presses Take off on the shirt `Blue shirt`
- **THEN** the bot is sent `detach` with the shirt's UUID, and its answer or its error, as on a grid without an outfit service, is shown

#### Scenario: Notecard
- **WHEN** a folder holds the notecard `Rules`, which the avatar may transfer
- **THEN** its entry has none of the actions of the table, and a Give button

### Requirement: Inventory listed again after an action
After an inventory action other than Teleport is answered with success, the page SHALL list the entry's folder, or the attached view, again, so that the entry shows what is attached now. A Teleport changes nothing of the inventory, and the page SHALL NOT list anything again for it.

#### Scenario: Attach
- **WHEN** the operator presses Attach on `Radio`, last worn on the left hand
- **THEN** the bot is sent `attach` with the radio's UUID, the answer naming the point is shown, and `Radio` then shows `Left Hand`, attached, with Detach and Touch

#### Scenario: After a teleport
- **WHEN** the Teleport of a landmark is answered with success
- **THEN** the page sends no `inventory` command on that account

### Requirement: Console tab
The Console tab SHALL have a box for a command line and, above it, what was sent and answered since the page was loaded: each line the operator sent, followed by the answer's text, `ok` for an answer without a text, or `error: ` and the error's text, in a fixed-width font with line ends and tab characters kept. Sending, with a button or the Enter key, SHALL send the line as a console line (see `web-server`, "Console lines"), or, while a body is written, as a line of the body. In the field of several lines that `handler NAME action -` brings, only the button SHALL send, and Enter SHALL start a new line (see `handler-bodies`). The page SHALL send an empty line nowhere.

#### Scenario: Status
- **WHEN** the operator sends `status`
- **THEN** the tab shows `status` and under it the lines `rslbot ctl status` prints

#### Scenario: A listing
- **WHEN** the operator sends `scan 10`
- **THEN** the fields of each line stand in columns as their tab characters put them

#### Scenario: Command refused
- **WHEN** the operator sends `sit ground` while the bot is between logins
- **THEN** the tab shows `error: ` and the bot's reason

#### Scenario: Help
- **WHEN** the operator sends `help`
- **THEN** the tab shows the list of commands

#### Scenario: Empty line
- **WHEN** the operator presses Enter in a box holding three spaces
- **THEN** nothing is sent

#### Scenario: A body line
- **WHEN** the operator has sent `handler test action` and sends `say hello`
- **THEN** the tab shows `say hello` after its prompt under `handler test action`, and no answer of its own

#### Scenario: Enter in the field of a body
- **WHEN** the operator has sent `handler test action -` and presses Enter in the field
- **THEN** nothing is sent

### Requirement: Console answers in their places
Lines sent from the Console tab SHALL NOT wait for the answers of earlier ones, and an answer SHALL appear under the line it answers.

#### Scenario: Teleport and status
- **WHEN** the operator sends `tp 128 128 25 Home` and at once `status`
- **THEN** the answer of `status` appears under `status` before the teleport has ended, and the teleport's answer appears under its own line when it arrives

### Requirement: Console history
The up and down arrow keys in the Console tab's box SHALL bring back the lines sent before.

#### Scenario: Again
- **WHEN** the operator presses the up arrow in the empty box
- **THEN** the box holds the line sent last

### Requirement: Settings tab and theme
The Settings tab SHALL let the operator choose the page's theme: as the browser asks for, light, or dark. As the browser asks for SHALL be the choice until the operator makes another; with it the page SHALL be light or dark as the browser's preferred colour scheme says, and SHALL change with it while the page is open. Both themes SHALL be readable: text and controls SHALL stand out from their background in each.

#### Scenario: Default
- **WHEN** the page is opened for the first time in a browser set to prefer dark
- **THEN** the page is dark

#### Scenario: Browser changes its mind
- **WHEN** the theme is as the browser asks for and the operating system switches from light to dark in the evening
- **THEN** the open page turns dark

### Requirement: The theme is kept in the browser
The choice of theme SHALL be kept in that browser, for that address, and SHALL be in force when the page is opened there again, the login box included. The bot SHALL keep nothing of it: another browser has its own choice.

#### Scenario: Always light
- **WHEN** the operator chooses light in a browser set to prefer dark, and opens the page again the next day
- **THEN** the page is light

#### Scenario: Another browser
- **WHEN** the operator has chosen dark on the desktop and opens the page on a phone for the first time
- **THEN** the phone's page follows the phone's browser

### Requirement: Log out button
While a password is configured, the Settings tab SHALL have a button to log out.

#### Scenario: Logging out
- **WHEN** a password is configured and the operator presses the Settings tab's button to log out
- **THEN** the page shows the login box

### Requirement: Login box
While the bot asks for a password and the browser has no session, the page SHALL show a box for the password with a button and nothing of the bot: no tab, no status, no message. A wrong password SHALL be answered on the page, as SHALL too many attempts. After the right one the page SHALL show the tab its address names.

#### Scenario: Wrong password
- **WHEN** the operator types a wrong password
- **THEN** the page says that the password is wrong and shows the box again, empty

#### Scenario: Deep link
- **WHEN** the operator opens the address of the Inventory tab without a session and logs in
- **THEN** the Inventory tab is shown

### Requirement: A page whose session has ended
A page whose session has ended, by a logout in the same browser, by its age or by a restart of the bot, SHALL show the login box in place of its tabs as soon as it learns of it, and SHALL keep nothing of what it showed.

#### Scenario: Logged out in another window
- **WHEN** the operator has the page open in two windows of one browser and logs out in one
- **THEN** the other shows the login box, and no chat or message stays on screen

### Requirement: Losing and finding the bot
When the page cannot reach the bot, because the bot was stopped or the connection is gone, it SHALL say so in a place visible on every tab, SHALL keep showing what it has, and SHALL try again by itself, at first after a second and then at growing intervals of at most 30 seconds. A command sent meanwhile SHALL be answered on the page with an error saying that the bot cannot be reached, and SHALL NOT be sent later.

#### Scenario: Command while the bot is away
- **WHEN** the operator presses a sit button while the page cannot reach the bot
- **THEN** an error says so, and the avatar does not sit when the bot is found again

### Requirement: Taking up again after finding the bot
When the page has found the bot again it SHALL take up the event stream as `web-server` says ("A page that lost its stream catches up"), showing each message once, and SHALL refresh the status panel and the lists it refreshes by itself.

#### Scenario: Bot restarted
- **WHEN** the bot is stopped and started again a minute later while the page is open and no password is configured
- **THEN** the page says that it has lost the bot, and within 30 seconds of the bot's start it shows the new status and only the messages recorded since

#### Scenario: Train tunnel
- **WHEN** a phone loses its network for a minute during which Jane Doe sends two messages
- **THEN** both are in her conversation, once each, when the phone is back

### Requirement: Text from the grid is shown as text
Everything the page shows that comes from the grid or from the operator's typing, names, display names, chat, instant messages, object names and descriptions, inventory names, regions, answers and errors, SHALL be shown as the characters it consists of and SHALL NOT be read as markup, as script or as an address to load. The `\t`, `\n`, `\r`, `\\` and `\/` forms of the listings SHALL be shown as the characters they stand for.

#### Scenario: Object with a hostile name
- **WHEN** an object named `<img src=x onerror=alert(1)>` is in a scan, speaks in local chat and sends an IM
- **THEN** the name is shown letter by letter in all three places, no script runs, and nothing is loaded

#### Scenario: Escaped name
- **WHEN** an inventory item is named `Radio/TV` and the listing gives it as `Radio\/TV`
- **THEN** the tree shows `Radio/TV`

### Requirement: Money tab
The page SHALL show the Money tab and every Pay button while the status it got last has a `limit` line, which is while the web interface may pay (see `avatar-commands`, "Money lines of status"), and SHALL show none of them otherwise. Without the tab, the address of the Money tab SHALL show the World tab.

#### Scenario: Web may pay
- **WHEN** `payments.perms` has `web` and the page is opened
- **THEN** the tabs are World, Local chat, IM, Groups, Inventory, Money, Console and Settings

#### Scenario: Web may not pay
- **WHEN** the config has no `[payments]` table, or `payments.perms` has no `web`
- **THEN** the page has no Money tab and no Pay button anywhere, and opening it at the Money tab's address shows the World tab

### Requirement: Money header
The Money tab SHALL begin with a header that shows the avatar's name, its balance and what is left of the limit, and, when the status names a renewal, `(renews to <amount> on <date and time>)` with the time in the browser's time zone. The header SHALL follow the status of the event stream, without the operator doing anything.

#### Scenario: Limit partly used
- **WHEN** the status ends with `balance: L$1200` and `limit: L$750 (renews to L$1000 on 2026-12-08T12:00:00Z)`
- **THEN** the header shows the avatar's name, L$1200, L$750 and that the limit renews to L$1000 on 8 December 2026 at the browser's local time for 12:00 UTC

#### Scenario: Payment received
- **WHEN** Jane Doe pays the avatar L$50 while the Money tab is shown
- **THEN** the balance in the header goes up by L$50 without the page being loaded again

#### Scenario: Balance not known yet
- **WHEN** the bot has not logged in yet
- **THEN** the header says that the balance is unknown

### Requirement: Send money form
The Money tab SHALL have a form with a box for the payee, an avatar's name or UUID as `pay` takes one, a box for the amount, a box for an optional description, and a button. While the status the page got last has the line `pay description: blocked by RLV` (see `avatar-commands`, "Money lines of status"), the form SHALL show the text `Payment description is blocked by RLV` in place of the description box and SHALL send no description. After the confirmation (see "Confirmation before a payment") the button SHALL send `pay` with the amount, `avatar` and the payee as one argument, and, when the description box is not empty, `-d` and the description as one argument. The amount and description boxes SHALL be emptied on success; on an error all boxes SHALL keep their text and the error be shown.

#### Scenario: With a description
- **WHEN** the operator types `jane.doe`, `25` and `for the hat`, presses the button and confirms
- **THEN** the bot is sent `pay 25 avatar jane.doe -d "for the hat"`

#### Scenario: Description blocked
- **WHEN** the status has the line `pay description: blocked by RLV`
- **THEN** the form shows `Payment description is blocked by RLV` and no description box, and a payment sends no description

#### Scenario: Typed name
- **WHEN** the operator types `jane.doe` and `25`, presses the button and confirms
- **THEN** the bot is sent `pay 25 avatar jane.doe`, and the form shows the answer once the grid has confirmed the payment

#### Scenario: Refused for the limit
- **WHEN** the bot answers the form's payment with an error saying that L$10 are left
- **THEN** the error is shown, and the payee and the amount are still in their boxes

### Requirement: Send money form checks
The page SHALL NOT open the confirmation, and SHALL mark the box, when the payee is empty, the amount is not a whole number greater than zero written in digits, or the description is longer than 127 bytes. While the payment is under way the form SHALL show that it is and SHALL NOT send another.

#### Scenario: Not an amount
- **WHEN** the operator types `10.5` or nothing as the amount and presses the button
- **THEN** the amount box is marked, no dialog opens, and nothing is sent

### Requirement: Choosing a payee
The Money tab SHALL offer, for the payee, the friends as the IM tab lists them and the avatars the answer of `payees` names, each list under its own heading. Choosing one SHALL make it the payee: the form SHALL show its name and pay by its UUID, or by its name for a line of `payees` without a UUID. Typing in the box SHALL make what is typed the payee again.

#### Scenario: Friend
- **WHEN** the operator chooses the friend Jane Doe, types `25`, presses the button and confirms
- **THEN** the bot is sent `pay 25 avatar` with Jane Doe's UUID

#### Scenario: Whitelist
- **WHEN** `whitelist` has `John Roe` and the UUID of Jane Doe
- **THEN** the tab offers John Roe and Jane Doe under the heading of the whitelist, and choosing John Roe pays by the name `John Roe`

#### Scenario: No lists
- **WHEN** the answer of `payees` has no lines
- **THEN** the tab shows no heading for the whitelist

### Requirement: Lists of the Money tab are asked for by the page
The page SHALL send `payees`, marked as its own (see `web-server`, "Requests the page makes by itself"), when the Money tab is first shown and when it has found the bot again, and SHALL refresh the friends there as the IM tab does. An error of either SHALL be shown in place of the list and SHALL NOT keep the form from being used.

#### Scenario: Not connected
- **WHEN** the Money tab is shown while the bot is between logins
- **THEN** the lists say that they could not be read, and the form can still be filled in

### Requirement: Transaction list
The Money tab SHALL list the transactions the page has got from the event stream, newest first, each with its time, its kind in words, the amount, the other party by display name and login name or else by UUID, the object's name when it has one, the grid's text, and the balance after it when the record has one. A new one SHALL appear without the operator doing anything.

#### Scenario: Paid and received
- **WHEN** the bot paid Jane Doe L$25 and John Roe then paid the avatar L$50
- **THEN** the list shows John Roe's L$50 as received above Jane Doe's L$25 as paid, each with the balance after it

#### Scenario: After a restart
- **WHEN** the bot was restarted with a transactions file of 40 rows and the page is opened
- **THEN** the list shows those 40 transactions

#### Scenario: Nothing yet
- **WHEN** the page has got no transaction
- **THEN** the tab says that there are none

### Requirement: Transactions that did not go through are set apart
In the transaction list, a transaction of kind `failed` and one of kind `unconfirmed` SHALL be set apart from the others and say in words that the payment failed, or that the grid did not confirm it.

#### Scenario: Unconfirmed payment
- **WHEN** the page gets an `unconfirmed` record of L$25 to Jane Doe
- **THEN** its row says that the payment was sent and not confirmed, and looks different from a `paid` row

### Requirement: Pay button of a conversation
A conversation with an avatar on the IM tab SHALL have a Pay button that shows the Money tab with that avatar as the payee, by its UUID, with the amount box empty and nothing sent. The grid's conversation SHALL have none.

#### Scenario: From a conversation
- **WHEN** the operator presses Pay in Jane Doe's conversation
- **THEN** the Money tab is shown with Jane Doe as the payee and the cursor in the amount box, and nothing is paid

#### Scenario: Object
- **WHEN** the object `Collar` has sent the avatar instant messages
- **THEN** no conversation is with `Collar`, and its lines on the Local chat tab have no Pay button

#### Scenario: The grid's conversation
- **WHEN** the conversation is the grid's
- **THEN** it has no Pay button

### Requirement: Pay button of the object scan
A row of the object scan whose flags have `pay` SHALL have a Pay button. Pressing it SHALL send `prices` with the object's UUID and show the answer in the row: a drop-down list with the amounts the object offers and, when it takes other amounts, an entry for another amount with a box that holds the suggested amount, if any; and a button that pays what is chosen. An error of `prices` SHALL be shown in the row.

#### Scenario: Vendor
- **WHEN** the operator presses Pay in the row of a vendor that offers 100 and 250 only
- **THEN** the row shows a list with L$100 and L$250, and no box for another amount

#### Scenario: Tip jar
- **WHEN** the operator presses Pay in the row of a tip jar that offers 1, 5, 10, 20 and other amounts
- **THEN** the list has the four amounts and an entry for another amount, which shows a box when it is chosen

#### Scenario: Object that takes no money
- **WHEN** a row's flags have no `pay`
- **THEN** the row has no Pay button

### Requirement: Paying from the object scan
The button that pays what is chosen in a row SHALL, after the confirmation (see "Confirmation before a payment"), send `pay` with the amount, `object` and the object's UUID, and the row SHALL show the answer or the error. Another amount SHALL be checked as the amount of the Send money form is.

#### Scenario: Buying from a vendor
- **WHEN** the operator chooses L$250 in the vendor's row, presses the button and confirms
- **THEN** the bot is sent `pay 250 object` with the vendor's UUID, and the row shows the answer

### Requirement: Confirmation before a payment
Before the page sends a `pay` from the Send money form or from the object scan, it SHALL show a dialog that names the amount and the payee and has a button that pays and one that cancels. Nothing SHALL be sent until the paying button is pressed; cancelling, the Escape key and a click outside the dialog SHALL send nothing. While the dialog is open nothing else on the page SHALL be usable.

#### Scenario: Cancel
- **WHEN** the operator presses the form's button, and then the dialog's cancel button
- **THEN** nothing is sent, and the form is as it was

#### Scenario: Enter in the form
- **WHEN** the operator presses the Enter key in the amount box
- **THEN** the dialog opens with the cancelling button focused, so that a second Enter pays nothing

### Requirement: What the confirmation names
For a payment to an avatar the dialog SHALL name the amount and the payee: a chosen avatar by its name and UUID, a typed one as typed; and the description, when there is one. For a payment to an object it SHALL name the amount, the object's name and the owner's name, as the answer of `prices` gave them.

#### Scenario: Object
- **WHEN** the operator pays L$250 from the row of `Hat Vendor`, owned by Jane Doe
- **THEN** the dialog names L$250, `Hat Vendor` and Jane Doe as the owner

#### Scenario: Group's object
- **WHEN** the answer of `prices` gave `owner: group` and a UUID
- **THEN** the dialog says that a group owns the object and shows that UUID

#### Scenario: Typed payee
- **WHEN** the operator typed `jane.doe` as the payee and `25` as the amount
- **THEN** the dialog names L$25 and `jane.doe`

### Requirement: Typed payments are not confirmed
A `pay` line the operator types into the Console tab SHALL be sent as it is, without the dialog.

#### Scenario: Console
- **WHEN** the operator types `pay 25 avatar "Jane Doe"` into the Console tab and presses Enter
- **THEN** the line is sent at once, and the console prints the answer

### Requirement: Groups tab
The Groups tab SHALL show, from top to bottom or side by side as the width allows: the invitations that wait (see "Invitations on the Groups tab"), the list of the avatar's groups, and the group chosen from that list with its chat and notices. While no invitation waits the tab SHALL show nothing in their place. The tab SHALL be there whatever the config says of payments.

#### Scenario: Opening the tab
- **WHEN** the avatar is in `Builders` and `Dancers`, no invitation waits, and the operator opens the Groups tab
- **THEN** the tab lists both groups and nothing about invitations

### Requirement: List of groups
The Groups tab SHALL list the avatar's groups, from `group list`: each with its name, in the order of the answer, the active group marked as such. Choosing a group SHALL show its chat and notices. A group the page has got a group message of and that the answer does not list SHALL stay in the list, set apart as one the avatar is not in, and SHALL be shown without the box for a message and without the Activate, Invite and Leave buttons. While the avatar is not connected the list SHALL say so and SHALL keep the groups the page has messages of.

#### Scenario: Active group
- **WHEN** `Builders` is the active group
- **THEN** its entry in the list is marked as active and the entry of `Dancers` is not

#### Scenario: Between logins
- **WHEN** the bot is waiting to log in again and the page has lines of `Builders`
- **THEN** the list says that the avatar is not connected, and the lines of `Builders` can still be read

### Requirement: Refreshing the groups and the invitations
The page SHALL send `group list` and `group invitations`, marked as its own (see `web-server`, "Requests the page makes by itself"), when the Groups tab is first shown, whenever the event stream says that the groups have changed (see `web-server`, "Changes of the groups on the event stream"), whether or not the tab is shown then, and when it has found the bot again; and, not marked so, when the operator presses the tab's refresh button. An error of either SHALL be shown in place of its list.

#### Scenario: Joined from elsewhere
- **WHEN** `rslbot ctl group join <uuid>` makes the avatar a member of `Dancers` while the Groups tab is shown
- **THEN** `Dancers` is in the list within two seconds, without the operator doing anything

#### Scenario: Quiet log
- **WHEN** a page stays open for an hour during which the groups do not change
- **THEN** the operator log has no line for requests of the Groups tab

### Requirement: Messages of a group
A group's view SHALL be headed by the group's name and SHALL show the group messages the page has got for it, chat and notices in one list, oldest first, each with its time and, for a line of chat, the speaker by display name and legacy name as the Local chat tab names a speaker, and the text. The lines the bot said (`chat_out`) SHALL be set apart from the ones it received. A new message SHALL appear without the operator doing anything, and the view SHALL follow the newest message as "Local chat follows the newest line" says.

#### Scenario: Chat
- **WHEN** Jane Doe, display name `Janey`, says `hello` in `Builders` and the bot then says `hi` there
- **THEN** the view of `Builders` shows `Janey (Jane Doe): hello` and then `hi`, set apart as the avatar's own, each with its time

#### Scenario: Blocked line
- **WHEN** RLV blocked a line of Jane Doe
- **THEN** the view shows `(blocked by RLV: recvim)` as her line

### Requirement: Notices are set apart
In a group's view a notice SHALL stand out from chat at a glance: in a bold face, on a tinted background or with a coloured border, in both themes, with the word `Notice`, the sender's name, and the subject as its heading above the text. A notice with an attachment SHALL name the attached item and say that the page cannot take it. A notice the grid had stored while the avatar was offline SHALL be marked so. Line breaks of a notice's text SHALL be kept.

#### Scenario: Notice among chat
- **WHEN** `Builders` gets two lines of chat, then a notice from Jane Doe with the subject `Meeting` and the text `Tonight at eight`, then another line of chat
- **THEN** the four are shown in that order, and the notice is bold on its own background with `Notice`, `Jane Doe`, `Meeting` and the text

#### Scenario: Attachment
- **WHEN** a notice carries the notecard `Agenda`
- **THEN** the notice names `Agenda` and says that it cannot be taken from the page

### Requirement: Speaking in a group
The view of a group the avatar is in SHALL have a box for a message: sending it, with a button or the Enter key, SHALL send `group chat` with the group's UUID and the text. The box SHALL be emptied on success; on an error the text SHALL stay and the error be shown. The line SHALL appear in the view when its `chat_out` record arrives, as one said from anywhere else does. Text typed for one group and not sent SHALL still be in that group's box after the operator has looked at another group.

#### Scenario: Saying a line
- **WHEN** the operator chooses `Builders`, types `see you` and presses Enter
- **THEN** the bot is sent `group chat` with the UUID of `Builders` and `see you`, the box is empty, and `see you` appears in the view as the avatar's own line

#### Scenario: Refused by RLV
- **WHEN** a collar holds `sendim` and the operator sends a line
- **THEN** the error naming `sendim` is shown and the text is still in the box

### Requirement: Activate button
The view of a group the avatar is in SHALL have a button that sends `group activate` with the group's UUID and shows the answer or the error; for the active group it SHALL say instead that the group is active. The list SHALL show the new active group when the bot says that the groups have changed.

#### Scenario: Activating
- **WHEN** the operator presses the button in the view of `Dancers` while `Builders` is active
- **THEN** the bot is sent `group activate` with the UUID of `Dancers`, and the list then marks `Dancers` and not `Builders` as active

### Requirement: Invite button
The view of a group whose line in `group list` has the flag `invite` SHALL have a button that opens a form with a box for an avatar, a name or a UUID as `group invite` takes one, and the friends as the IM tab lists them to choose from; choosing a friend SHALL invite by its UUID. Sending the form SHALL send `group invite` with the group's UUID and the avatar as one argument, and SHALL show the answer or the error; the page SHALL NOT send it, and SHALL mark the box, while the box is empty. A group without the flag SHALL have no such button.

#### Scenario: Inviting a friend
- **WHEN** the operator presses Invite in the view of `Builders`, chooses the friend Jane Doe and sends
- **THEN** the bot is sent `group invite` with the UUID of `Builders` and Jane Doe's UUID, and the form shows the answer

#### Scenario: No right to invite
- **WHEN** the line of `Dancers` has no `invite` flag
- **THEN** the view of `Dancers` has no Invite button

### Requirement: Info button
A group's view SHALL have a button that sends `group info` with the group's UUID and shows the answer in the view: each line as a name and its value, the charter with its line breaks, and the fee as the answer gives it. An error SHALL be shown in its place. The info SHALL stay until the operator closes it or asks again.

#### Scenario: Info
- **WHEN** the operator presses Info in the view of `Builders`
- **THEN** the view shows the group's name, founder, fee, enrollment, numbers of members and roles, the avatar's title and the charter, the charter on as many lines as it has

### Requirement: Leave button
The view of a group the avatar is in SHALL have a button that leaves the group. Pressing it SHALL first show a dialog that asks whether to leave the group, names it by name and UUID, and says that joining it again may take an invitation or a fee, with a button that leaves and one that cancels, the cancelling button focused. Cancelling, the Escape key and closing the dialog SHALL send nothing. Only the leaving button SHALL send `group leave` with the group's UUID; the view SHALL show that the command is under way and then its answer or its error, and the list SHALL show the group as one the avatar is not in, or not at all, when the bot says that the groups have changed.

#### Scenario: Leaving
- **WHEN** the operator presses Leave in the view of `Dancers` and then the dialog's leaving button
- **THEN** the bot is sent `group leave` with the UUID of `Dancers`, the view shows the answer, and the list no longer has `Dancers` as a group the avatar is in

#### Scenario: Cancel
- **WHEN** the operator presses Leave in the view of `Dancers` and then the dialog's cancel button, or the Escape key
- **THEN** nothing is sent and the avatar is still in `Dancers`

#### Scenario: Group the avatar is no longer in
- **WHEN** the list keeps `Builders` as a group the avatar is not in
- **THEN** the view of `Builders` has no Leave button

### Requirement: Invitations on the Groups tab
While invitations wait, the top of the Groups tab SHALL show a row for each line of the answer of `group invitations`, in its order: the group's name, or its UUID where the answer gives `?`, the inviter's name, the fee as `L$` and the amount when it is greater than zero, a button that accepts and a button that rejects. The Groups tab's label SHALL show that an invitation waits, on every tab, for as long as one does.

#### Scenario: Free and paid
- **WHEN** Jane Doe's invitation into `Builders`, with a fee of L$250, and John Roe's into the free group `Dancers` wait
- **THEN** the tab shows two rows on top, the first with `Builders`, `Jane Doe` and `L$250`, the second with `Dancers`, `John Roe` and no fee, each with its two buttons, and the tab's label is marked

#### Scenario: Invitation arrives while on another tab
- **WHEN** an invitation begins to wait while the World tab is shown
- **THEN** the Groups tab's label is marked within two seconds

### Requirement: Accepting and rejecting an invitation
The accepting button of an invitation without a fee SHALL send `accept group` with the group's UUID, and the rejecting button of any invitation SHALL send `decline group` with the group's UUID. The row SHALL show that the command is under way and then its answer or its error, and the page SHALL then ask for the invitations and the groups again.

#### Scenario: Accept
- **WHEN** the operator presses Accept in the row of `Dancers`, which has no fee
- **THEN** the bot is sent `accept group` with the UUID of `Dancers`, and once it is answered the row is gone and `Dancers` is in the list of groups

#### Scenario: Reject
- **WHEN** the operator presses Reject in the row of `Builders`
- **THEN** the bot is sent `decline group` with the UUID of `Builders`, nothing is paid, and the row is gone

### Requirement: Confirmation before a fee
Before the page accepts an invitation with a fee it SHALL show the dialog of "Confirmation before a payment", naming the fee, the group by name and UUID, and the inviter, with a button that pays and one that cancels and with the cancelling button focused. Only the paying button SHALL send anything: `accept group` with the group's UUID, `--pay` and the fee of the row. While the web interface may not pay (see "Money tab"), the row of an invitation with a fee SHALL have no accepting button and SHALL say that payments are not enabled for the web interface; its rejecting button SHALL stay.

#### Scenario: Paying the fee
- **WHEN** the web interface may pay, the operator presses Accept in the row of `Builders` with `L$250`, and then the dialog's paying button
- **THEN** the bot is sent `accept group` with the UUID of `Builders`, `--pay` and `250`, and the row shows the answer

#### Scenario: Cancel
- **WHEN** the operator presses Accept in that row and then the dialog's cancel button, or the Escape key
- **THEN** nothing is sent and the invitation still waits

#### Scenario: Web may not pay
- **WHEN** `payments.perms` has no `web` and an invitation with a fee of L$250 waits
- **THEN** its row shows `L$250`, says that payments are not enabled for the web interface, and has a Reject button and no Accept button

#### Scenario: Fee raised meanwhile
- **WHEN** the bot answers the acceptance with an error naming a fee higher than the sum
- **THEN** the error is shown in the row, nothing was paid, and the invitation still waits

### Requirement: New group messages are marked
A group that has got a line of chat or a notice the bot received while the operator was not looking at that group SHALL show how many, and the Groups tab's label SHALL show that there are some, until the operator opens that group. Lines the bot said, and messages kept from before the page was opened, SHALL NOT be marked.

#### Scenario: Notice while on another tab
- **WHEN** `Builders` gets a notice and a line of chat while the World tab is shown
- **THEN** the Groups tab's label is marked, and `Builders` shows 2 until it is opened

#### Scenario: History is not new
- **WHEN** the page is opened and gets fifty kept group messages
- **THEN** no group is marked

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

### Requirement: Opening a row of the object scan
Each row of the object scan SHALL have a control that opens and closes it. Opening it SHALL send `scan --of` with the object's UUID (see `area-scan`, "Prims of one object or avatar") and SHALL show, under the object's row and in the answer's order, a row for each line of the answer: the object's child prims, its parts. Until the answer is there the row SHALL say that it is being read. An answer without lines SHALL be shown as no parts, and an error in the row.

#### Scenario: Vendor with buttons
- **WHEN** the operator opens the row of `Vendor`, a linkset whose child prims are `Buy` and `Next`
- **THEN** the bot is sent `scan --of` with the vendor's UUID, and the rows of `Buy` and `Next` are shown under the vendor's row

#### Scenario: Object of one prim
- **WHEN** the operator opens the row of a lamp that is a single prim
- **THEN** the row says that the lamp has no parts

#### Scenario: Closing
- **WHEN** the operator presses the control of an opened row again
- **THEN** the parts are no longer shown, and nothing is sent

#### Scenario: Region left meanwhile
- **WHEN** the avatar is teleported to another region while the parts of a row are being read
- **THEN** the row shows the error saying that the avatar left the region, and no parts

### Requirement: Opening a row of the avatar scan
A row of the avatar scan whose avatar's UUID is known SHALL have a control that opens and closes it. Opening it SHALL send `scan --of` with the avatar's UUID and SHALL show under the row, as "Opening a row of the object scan" says, a row for each line of the answer: what that avatar wears, as far as the simulator has described it. A row whose avatar's UUID is unknown SHALL have no such control.

#### Scenario: What an avatar wears
- **WHEN** Jane Doe stands 4 metres from the avatar wearing `Collar` and `Hat`, and the operator opens her row
- **THEN** the bot is sent `scan --of` with Jane Doe's UUID, and the rows of `Collar` and `Hat` are shown under hers

#### Scenario: Avatar the object scan does not reach
- **WHEN** the object scan reaches 32 metres and the operator opens the row of an avatar 180 metres away
- **THEN** the row says that nothing that avatar wears is known

#### Scenario: Hidden avatar
- **WHEN** a collar holds `shownames` and the row of an avatar has `?` as its UUID
- **THEN** that row has no control that opens it

#### Scenario: Avatar an exception names
- **WHEN** a collar holds `shownames` and `shownames:<jane>`, and the operator opens the row of Jane Doe
- **THEN** the row shows what Jane Doe wears

#### Scenario: Hidden since the scan
- **WHEN** the list was made before a collar set `shownames`, and the operator then opens the row of John Roe
- **THEN** the row shows the error naming `shownames`, and no parts

### Requirement: Parts of an opened row
The row of a part SHALL show the part's name, its description and its flags, and SHALL write what the answer gives as `?` as unknown. A part whose flags have `touch` SHALL have a Touch button, which sends `touch` with the part's UUID and shows the answer or the error; a part without that flag SHALL have none. A part SHALL have no button that teleports, sits or pays.

#### Scenario: Part that handles touches
- **WHEN** the vendor's child prim `Buy` has the flags `scripted,touch,child` and the operator presses its Touch button
- **THEN** the bot is sent `touch` with the UUID of `Buy`, and the script of `Buy` gets one touch

#### Scenario: Part that handles none
- **WHEN** the vendor's child prim `Frame` has the flags `child`
- **THEN** its row shows `Frame` and has no button

#### Scenario: Touch refused
- **WHEN** a collar holds `touchworld` and the operator presses the Touch button of `Buy`
- **THEN** the error naming `touchworld` is shown, and the part is not touched

#### Scenario: Part the simulator has not named
- **WHEN** the answer gives `?` as a part's name and description
- **THEN** its row says that the name is unknown and shows its flags

### Requirement: Attachments open to their parts
A part that is an attachment, shown under the row of an avatar, SHALL itself have the control that opens and closes it. Opening it SHALL send `scan --of` with the attachment's UUID and SHALL show its child prims under it as parts (see "Parts of an opened row"). A child prim SHALL have no such control.

#### Scenario: Collar of another avatar
- **WHEN** the operator has opened the row of Jane Doe and opens the row of her `Collar`, whose child prims are `Ring` and `Lock`, `Lock` handling touches
- **THEN** the bot is sent `scan --of` with the collar's UUID, and `Ring` and `Lock` are shown under `Collar`, `Lock` with a Touch button

#### Scenario: Child prim
- **WHEN** the row of `Lock` is shown
- **THEN** it has no control that opens it

### Requirement: Opened rows last as long as their list
An opened row SHALL stay open, with the parts it shows, until the operator closes it or another scan makes its list anew; looking at another tab SHALL change nothing of it. Opening a row that was closed SHALL ask the bot again. The page SHALL send a `scan --of` only when the operator opens a row, and SHALL NOT mark it as the page's own (see `web-server`, "Requests the page makes by itself").

#### Scenario: Another tab and back
- **WHEN** the operator opens the row of `Vendor`, looks at the Inventory tab and comes back
- **THEN** the row is still open and shows the same parts, and nothing was sent meanwhile

#### Scenario: Scanning again
- **WHEN** the operator presses the button that scans the objects while the row of `Vendor` is open
- **THEN** the new list has every row closed

#### Scenario: Opened again
- **WHEN** the operator closes the row of `Vendor` and opens it again after a child prim was renamed
- **THEN** the bot is sent `scan --of` again, and the row shows what the new answer gives

#### Scenario: Page left open
- **WHEN** the page stays open for an hour with a row opened
- **THEN** it has sent one `scan --of`, which the operator log shows as a `scan`

### Requirement: Opening an attached object on the Inventory tab
An entry of the Inventory tab that is an object attached now SHALL have a control that opens and closes it, in the tree and in the attached view. Opening it SHALL send `scan --of` with the entry's UUID and SHALL show the answer's lines under the entry as parts (see "Parts of an opened row"): the child prims of the attachment. An answer without lines and an error SHALL be shown as on the World tab. Every other entry SHALL have no such control.

#### Scenario: HUD with buttons
- **WHEN** the operator opens the attached `Radio`, whose child prims are `Volume up`, which handles touches, and `Case`
- **THEN** the bot is sent `scan --of` with the radio's inventory UUID, and `Volume up` and `Case` are shown under `Radio`, `Volume up` with a Touch button

#### Scenario: Touching a part of an attachment
- **WHEN** the operator presses the Touch button of `Volume up`
- **THEN** the bot is sent `touch` with the UUID of that prim, the script of `Volume up` gets one touch, and the folder is not listed again

#### Scenario: Object that is not attached
- **WHEN** the folder shown holds the object `Hat`, which is not attached
- **THEN** its entry has Attach and no control that opens it

#### Scenario: Attachment of one prim
- **WHEN** the operator opens an attached object that is a single prim
- **THEN** the entry says that it has no parts

### Requirement: Opened inventory entries after a listing
When the folder of an opened entry, or the attached view, is listed again, the entry SHALL stay open, with the parts it showed, while the new listing gives it as attached, and SHALL be closed otherwise. The page SHALL NOT ask for the parts again on account of the listing.

#### Scenario: Touch of the attachment itself
- **WHEN** the operator has opened the attached `Radio` and presses the Touch button of its own entry
- **THEN** the folder is listed again, and `Radio` is still open with its parts

#### Scenario: Detached
- **WHEN** the operator has opened the attached `Radio` and presses Detach
- **THEN** once the folder is listed again `Radio` is not attached, shows no parts, and has no control that opens it

### Requirement: Kinds of lines on the Local chat tab
Every line of the Local chat tab SHALL be of exactly one of four kinds: `obj-im`, an object's instant message; `obj-owner`, a line of local chat of kind `owner`; `obj-nearby`, any other line of local chat that carries an object's name or UUID; and `avatar`, every other line, the avatar's own among them.

#### Scenario: One of each
- **WHEN** Jane Doe says `hi`, an object named `Clock` says `tick`, `Collar` says `ready` to its owner, and `Collar` sends the avatar the instant message `locked`
- **THEN** the four lines are of the kinds `avatar`, `obj-nearby`, `obj-owner` and `obj-im`, in this order

#### Scenario: Other ways an object speaks
- **WHEN** an object shouts, speaks to the whole region, and speaks to the avatar alone (kinds `shout`, `region` and `direct`)
- **THEN** the three lines are of the kind `obj-nearby`

#### Scenario: The avatar's own line
- **WHEN** the operator says `hello` from the tab's box and the simulator delivers the line back
- **THEN** the line is of the kind `avatar`

### Requirement: Chat filters
The Local chat tab SHALL have a switch for each of the four kinds of lines, named by its kind, all four on in a browser that has not been used before. While a kind's switch is off the lines of that kind SHALL NOT be shown; the page SHALL keep them and SHALL show them again, in their places among the others, when the switch is turned on. A switch SHALL send the bot nothing and SHALL change nothing of what another page shows.

#### Scenario: Owner chatter switched off
- **WHEN** the operator turns `obj-owner` off while the tab shows lines of all four kinds
- **THEN** the lines objects said to their owner are gone from the view, and every other line stays where it was

#### Scenario: Switched on again
- **WHEN** `Collar` says `ready` to its owner while `obj-owner` is off, Jane Doe then says `hi`, and the operator turns `obj-owner` on
- **THEN** the tab shows `Collar [owner]: ready` above `Jane Doe: hi`

#### Scenario: Speaking with avatars switched off
- **WHEN** `avatar` is off and the operator sends `hello` from the tab's box
- **THEN** the avatar says `hello`, the box is emptied, and the line is not shown until `avatar` is turned on

#### Scenario: Nothing is sent
- **WHEN** the operator turns the four switches off and on
- **THEN** the page has sent the bot nothing on that account, and a second page open elsewhere shows what it showed

### Requirement: One speaker of a kind
Each kind SHALL have a drop-down list with an entry for everyone, chosen at first, and, in the order of their names, an entry for each speaker that has a line of that kind among the lines the page holds: an avatar by its name as the tab names a speaker, an object by its name and, where a line gives it, its owner's name. While a speaker is chosen, only that speaker's lines of that kind SHALL be shown; lines of the other kinds SHALL be shown as their own switches and lists say.

#### Scenario: One avatar
- **WHEN** Jane Doe, John Roe and the object `Clock` have spoken, and the operator chooses Jane Doe in the list of `avatar`
- **THEN** the tab shows the lines of Jane Doe and of `Clock`, and not those of John Roe

#### Scenario: One object's instant messages
- **WHEN** `Collar` and `Vendor` have sent instant messages and both have spoken nearby, and the operator chooses `Vendor` in the list of `obj-im`
- **THEN** of the instant messages only those of `Vendor` are shown, and what `Collar` and `Vendor` said nearby is shown as before

#### Scenario: Lists hold who has spoken
- **WHEN** `Collar` has sent instant messages and has never spoken for all to hear
- **THEN** the list of `obj-im` has an entry for `Collar` and the list of `obj-nearby` has none

#### Scenario: Kind switched off
- **WHEN** the operator has chosen `Vendor` in the list of `obj-im` and turns `obj-im` off
- **THEN** no instant message of an object is shown, that of `Vendor` neither

### Requirement: Speakers are told apart by UUID
Lines SHALL belong to one entry of a list when they carry the same UUID, an avatar's for the kind `avatar` and an object's for the others, whatever names they carry, and, for lines without that UUID, when their names are the same. An entry SHALL show the names of its newest line. A speaker that is chosen SHALL stay in its list, chosen, when the page no longer holds a line of it.

#### Scenario: Two collars of one name
- **WHEN** Jane Doe's `Collar` and John Roe's `Collar` have both said something to their owners
- **THEN** the list of `obj-owner` has two entries, one naming Jane Doe and one naming John Roe, and choosing one shows the lines of that collar only

#### Scenario: Object renamed
- **WHEN** an object spoke as `Door (closed)` and then, with the same UUID, as `Door (open)`
- **THEN** the list of `obj-nearby` has one entry for it, `Door (open)`, and choosing it shows both lines

#### Scenario: Chosen speaker's lines are gone
- **WHEN** the operator has chosen `Vendor` and so many lines arrive that the page drops the last line of `Vendor`
- **THEN** `Vendor` is still chosen and still in the list

### Requirement: Hidden lines are counted
While the switches and the lists hide lines the page holds, the Local chat tab SHALL say how many lines are hidden, and SHALL say nothing of the kind while none is. A line that arrives and is hidden SHALL be counted, SHALL NOT move the view and SHALL NOT raise the notice of new lines (see "Local chat follows the newest line").

#### Scenario: Count
- **WHEN** `obj-owner` is off and the page holds twelve lines objects said to their owner
- **THEN** the tab says that 12 lines are hidden

#### Scenario: Hidden line while reading back
- **WHEN** the operator has scrolled back, `obj-owner` is off, and `Collar` says `ready` to its owner
- **THEN** the view does not move, the tab does not say that there are new lines, and the count of hidden lines goes up by one

#### Scenario: Nothing hidden
- **WHEN** all four switches are on and every list is at its entry for everyone
- **THEN** the tab says nothing about hidden lines

### Requirement: Chat filters are kept in the browser
Which switches are off SHALL be kept in that browser, for that address, as the theme is (see "The theme is kept in the browser"), and SHALL be in force when the page is opened there again. The speakers chosen SHALL NOT be kept: every list SHALL be at its entry for everyone when the page is loaded and after a login. The bot SHALL keep nothing of either.

#### Scenario: Page loaded again
- **WHEN** the operator turns `obj-owner` off, chooses Jane Doe in the list of `avatar`, and loads the page again
- **THEN** `obj-owner` is off, and the list of `avatar` is at its entry for everyone

#### Scenario: Another browser
- **WHEN** the operator has turned `obj-im` off on the desktop and opens the page on a phone for the first time
- **THEN** the phone's page has all four switches on

#### Scenario: Session ended
- **WHEN** the operator has chosen `Vendor` in a list and the page's session ends
- **THEN** the login box is shown, and after the next login no list has an entry until lines arrive that give it one

### Requirement: Requests in a conversation
The conversation with an avatar SHALL show a row for each waiting request of that avatar that `perms waiting` lists with the kind `tp`, `tprequest` or `friend`, or with the kind `inventory` and an avatar as its sender. Teleport offers and requests to be teleported SHALL stand among the messages (see "Teleport offers and requests among the messages"), the others above the messages, oldest first. A row SHALL show the time the request arrived, an Accept button and a Decline button.

#### Scenario: Teleport offer
- **WHEN** Jane Doe's teleport offer with the message `Join me in Ahern` waits and the operator opens her conversation
- **THEN** a line after her last message says that she offers a teleport, shows `Join me in Ahern` and the time, and has Accept and Decline

#### Scenario: Three items
- **WHEN** John Roe has given the avatar a notecard, a landmark and an object, and none was accepted by itself
- **THEN** his conversation shows three rows above its messages, the notecard's first, each with the type and the name of its item

#### Scenario: Friendship offer
- **WHEN** Ann Poe's friendship offer with the message `Will you be my friend?` waits
- **THEN** her conversation shows a row above its messages that says she offers friendship, with that message

#### Scenario: Object's offer
- **WHEN** an object owned by Jane Doe gives the avatar a notecard and the offer waits
- **THEN** Jane Doe's conversation shows no row for it

#### Scenario: Hostile message
- **WHEN** a teleport offer's message is `<img src=x onerror=alert(1)>`
- **THEN** the row shows these characters and no markup is read

#### Scenario: Request to be teleported
- **WHEN** Jane Doe's request to be teleported, with the message `may I come over?`, waits as request 11 and the operator presses Accept in its row
- **THEN** the row said that she asks to be teleported to the avatar, the bot is sent `accept tprequest #11`, Jane Doe gets a teleport offer, and the line then says that the request was accepted and has no button

### Requirement: What a request's row in a conversation says
A request's row in a conversation SHALL say what the request is: a teleport offer, a request to be teleported to the avatar, a friendship offer, or an inventory offer, with the type and the name of what is offered. It SHALL show the request's message where it has one, as "Text from the grid is shown as text" says.

#### Scenario: Message of an offer
- **WHEN** Jane Doe's teleport offer has the message `Join me in Ahern`
- **THEN** its row says that she offers a teleport and shows `Join me in Ahern`

#### Scenario: No message
- **WHEN** John Roe asks to be teleported to the avatar without a message
- **THEN** his row says that he asks to be teleported to the avatar, and shows no message

#### Scenario: Offered item
- **WHEN** John Roe has given the avatar the notecard `Rules`
- **THEN** the row says that he offers the notecard `Rules`

### Requirement: Teleport offers and requests among the messages
The row of a waiting teleport offer, and that of a waiting request to be teleported, SHALL be a line of its conversation, at the place among the messages that the time it arrived gives it and set apart from them, as a viewer shows it in the conversation. A conversation that follows its newest line SHALL follow such a line as it follows a message.

#### Scenario: Between two messages
- **WHEN** Jane Doe wrote `are you there?`, then offered a teleport, then wrote `hello?`, and the offer waits
- **THEN** her conversation shows `are you there?`, the offer's line with its buttons, and `hello?`, in this order

#### Scenario: Arrives while the conversation is shown
- **WHEN** the operator reads the end of Jane Doe's conversation and she asks to be teleported to the avatar
- **THEN** the request's line is at the end of the conversation within two seconds, in view

#### Scenario: Page opened later
- **WHEN** Jane Doe's offer began to wait ten minutes ago, she wrote `hello?` five minutes ago, and the page is opened now
- **THEN** the offer's line stands before `hello?`

### Requirement: Answered teleport offers and requests stay in the conversation
When a teleport offer or a request to be teleported that a conversation shows stops waiting, its line SHALL stay where it is for as long as the page is open, without a button. It SHALL say that it was accepted or declined when a button of this page answered it, and otherwise that it no longer waits. The page SHALL NOT keep such lines in the browser: they SHALL be gone when the page is loaded again.

#### Scenario: Answered from elsewhere
- **WHEN** the conversation shows the line of Jane Doe's offer and `rslbot ctl accept tp` is carried out
- **THEN** the line says within two seconds that the offer no longer waits, and has no button

#### Scenario: Offered again
- **WHEN** Jane Doe's offer waits as request 7 and she offers again, as request 8
- **THEN** the line of request 7 says that it no longer waits, and the line of request 8, with its buttons, is at the end of the conversation

#### Scenario: Page loaded again
- **WHEN** the operator declined Jane Doe's offer and loads the page again
- **THEN** her conversation shows no line for the offer

#### Scenario: Other kinds
- **WHEN** the operator declines John Roe's inventory offer
- **THEN** its row above the messages is gone

### Requirement: A conversation that has only a request
An avatar of whom a request waits that the IM tab shows, and of whom the page has no message, SHALL have a conversation named by the name `perms waiting` gives, with the box and the buttons a conversation with an avatar has. It SHALL stay in the list while the page is open. When the page is loaded again it SHALL be there only if a request of the avatar still waits or the page then has a message of it.

#### Scenario: Declined
- **WHEN** John Roe, of whom the page has no message, offers a teleport, and the operator declines it
- **THEN** the conversation with John Roe stays, showing the declined offer's line, and is gone when the page is loaded again

#### Scenario: Answered with a message
- **WHEN** the operator sends John Roe `not now` in that conversation, declines the offer and loads the page again
- **THEN** the conversation with John Roe is there, holding `not now`

### Requirement: Answering a request from the page
The Accept button of a request's row, on whichever tab the row is, SHALL send `accept` with the first of the request's kinds and `#` followed by the request's number, and the Decline button `decline` with the same two. While one of them is under way no button of that row SHALL send another. The row SHALL show that the command is under way and then its error, when it has one, and the page SHALL then ask for the waiting requests again. The page SHALL send neither by itself.

#### Scenario: Accepting a teleport offer
- **WHEN** Jane Doe's teleport offer waits as request 7 and the operator presses Accept in its row
- **THEN** the bot is sent `accept tp #7`, the line shows that the teleport is under way, and once the avatar has arrived it says that the offer was accepted, has no button, and the status panel shows the new region

#### Scenario: Declining
- **WHEN** the operator presses Decline in the row of request 7
- **THEN** the bot is sent `decline tp #7`, the avatar stays where it is, and the line then says that the offer was declined and has no button

#### Scenario: Request with two kinds
- **WHEN** request 9 of a dance ball has the kinds `anim` and `controls` and the operator presses Accept in its row on the Dialogs tab
- **THEN** the bot is sent `accept anim #9`, and both permissions are granted

#### Scenario: Row that is no longer current
- **WHEN** Jane Doe offers again, as request 8, just before the operator's press of Accept in the row of request 7 reaches the bot
- **THEN** the bot's error is shown, the avatar stays where it is, the line of request 7 says that it no longer waits, and the conversation shows the line of request 8 after it

#### Scenario: Refused by RLV
- **WHEN** Jane Doe's offer waits, a collar then holds `tplure`, and the operator presses Accept in its row
- **THEN** the row shows the error naming `tplure`, and the offer still waits

#### Scenario: Two presses
- **WHEN** the operator presses Accept and at once Decline in the same row
- **THEN** one command is sent

### Requirement: Friend list after a friendship offer is accepted
When `accept` of a friendship offer's row is answered with success, the page SHALL ask for the friend list again, marked as its own.

#### Scenario: New friend
- **WHEN** the operator presses Accept in the row of Ann Poe's friendship offer and the bot answers with success
- **THEN** Ann Poe is in the friend list of the IM tab without the operator pressing its refresh button

### Requirement: Buttons of a conversation
The conversation with an avatar whose UUID the page knows SHALL have a button that sends `requesttp` with that UUID and a button that sends `addfriend` with that UUID, each without a message. The friendship button SHALL be absent while the friend list the page has lists that avatar. Each SHALL show that its command is under way and then its answer or its error. The grid's conversation, and one opened by a name that is not yet an avatar's, SHALL have neither.

#### Scenario: Asking for a teleport
- **WHEN** the operator presses the teleport button in Jane Doe's conversation
- **THEN** the bot is sent `requesttp` with Jane Doe's UUID, the answer naming her is shown, and when she accepts in her viewer the avatar goes to her without another press

#### Scenario: Offering friendship
- **WHEN** the operator presses the friendship button in John Roe's conversation, and John Roe is not a friend
- **THEN** the bot is sent `addfriend` with John Roe's UUID, and the answer naming him is shown

#### Scenario: Already a friend
- **WHEN** the operator opens the conversation with Ann Poe, whom the friend list lists
- **THEN** the conversation has the teleport button and no friendship button

#### Scenario: Not connected
- **WHEN** the operator presses the teleport button while the bot is between logins
- **THEN** the error is shown and nothing is sent later

### Requirement: Offers on the Inventory tab
The Inventory tab SHALL show, above the tree and above the attached view alike, a row for each waiting request that `perms waiting` lists with the kind `inventory` and an object as its sender, oldest first: the object's name, its owner, the type and the name of what is offered, the time it arrived, an Accept button and a Decline button. The owner SHALL be shown by name, by UUID where the name is unknown, or as a group. While none waits the tab SHALL show nothing in their place.

#### Scenario: Vendor's notecard
- **WHEN** the object `Vendor`, owned by Jane Doe, gives the avatar the notecard `Rules` and the offer waits
- **THEN** the Inventory tab shows a row above the tree with `Vendor`, `Jane Doe`, `notecard` and `Rules`, with Accept and Decline

#### Scenario: Accepted
- **WHEN** the operator presses Accept in that row
- **THEN** the bot is sent `accept inventory` with `#` and the request's number, and once it is answered the row is gone

#### Scenario: Avatar's offer
- **WHEN** John Roe gives the avatar a notecard and the offer waits
- **THEN** the Inventory tab shows no row for it

#### Scenario: Object of a group
- **WHEN** an object owned by a group gives the avatar a landmark and the offer waits
- **THEN** its row shows the owner as a group

#### Scenario: Inventory closed by RLV
- **WHEN** a collar holds `showinv` and an object's offer waits
- **THEN** the tab shows the offer's row above the error that stands in place of the tree

### Requirement: Permission requests on the Dialogs tab
The Dialogs tab SHALL show, above the dialogs that wait, a row for each waiting request that `perms waiting` lists with one of the kinds `anim`, `attach`, `controls`, `camera` and `experience`, the one with the highest number on top. A row SHALL show the request's number, the object's name, its owner (see "Owner in a permission request's row"), what is asked for, an Accept button and a Decline button. These rows SHALL NOT be part of the tab's history.

#### Scenario: Dance ball
- **WHEN** request 9 of `Dance Ball`, owned by Jane Doe, with the kinds `anim` and `controls` waits, and dialog 6 waits
- **THEN** the Dialogs tab shows the row of request 9, with `Dance Ball`, `Jane Doe`, Accept and Decline, above the row of dialog 6

#### Scenario: Only a request waits
- **WHEN** request 9 waits and no dialog does
- **THEN** the tab shows the row of request 9 and says that no dialog waits

#### Scenario: History
- **WHEN** request 9 was accepted and the operator ticks the history checkbox
- **THEN** the history shows no row for request 9

### Requirement: Owner in a permission request's row
The row of a request on the Dialogs tab SHALL show the owner's name, marked as a group when the list says the owner is one, and marked as not confirmed when the list gives `?` as what the owner is. Where the list gives no name it SHALL show the owner's UUID, and where it gives neither, that the owner is unknown.

#### Scenario: Owner not confirmed
- **WHEN** the simulator did not say who owns the object of request 9, which names `Jane Doe` as its owner
- **THEN** the row shows `Jane Doe` marked as not confirmed

#### Scenario: Object of a group
- **WHEN** the object of request 9 is owned by a group
- **THEN** the row says that a group owns it

### Requirement: What a permission request's row says is asked
The row of a request on the Dialogs tab SHALL say what is asked for in words, one phrase for each of its kinds: for `anim` that the script wants to animate the avatar, for `attach` to attach its object to the avatar, for `controls` to take the avatar's controls, for `camera` to track or control the camera. For `experience` it SHALL say that the avatar is asked to take part in an experience and SHALL show the experience's name, or its UUID where the list gives no name.

#### Scenario: Two kinds
- **WHEN** a request has the kinds `anim` and `controls`
- **THEN** its row says that the script wants to animate the avatar and to take its controls

#### Scenario: Experience
- **WHEN** a request of the kind `experience` waits and the list names the experience `Linden Realms`
- **THEN** its row says that the avatar is asked to take part in the experience `Linden Realms`

#### Scenario: Experience without a name
- **WHEN** the list gives `?` as the name of a request's experience
- **THEN** its row shows the experience's UUID

#### Scenario: Hostile name
- **WHEN** an object is named `<b onclick=x>`
- **THEN** the row shows these characters and no markup is read

### Requirement: Refreshing the waiting requests
The page SHALL send `perms waiting`, marked as its own (see `web-server`, "Requests the page makes by itself"), when the page is opened, whenever the event stream says that the waiting requests have changed (see `web-server`, "Changes of the waiting requests on the event stream"), whichever tab is shown then, and when it has found the bot again. An error SHALL be shown in place of the rows on each of the three tabs.

#### Scenario: Offer arrives
- **WHEN** Jane Doe offers the avatar a teleport while her conversation is shown, and the offer waits
- **THEN** its row is in the conversation within two seconds, without the operator doing anything

#### Scenario: Accepted from elsewhere
- **WHEN** `rslbot ctl accept inventory` is carried out while the Inventory tab shows the row of that offer
- **THEN** the row is gone within two seconds

#### Scenario: Session lost
- **WHEN** three requests wait and the session is lost
- **THEN** the three tabs show no row of a request within two seconds

#### Scenario: Quiet log
- **WHEN** a page stays open for an hour during which no request arrives
- **THEN** the operator log has no line for the `perms waiting` the page sent

### Requirement: Waiting requests are marked
The IM tab's label SHALL show that a request waits, on every tab, for as long as one that the IM tab shows does, and the conversation it belongs to SHALL be marked in the list. The Inventory tab's label SHALL show so for as long as an object's inventory offer waits, and the Dialogs tab's label for as long as a request that the Dialogs tab shows does. A request that waited before the page was opened SHALL be marked as one that arrived later is.

#### Scenario: Offer arrives while on another tab
- **WHEN** a teleport offer begins to wait while the World tab is shown
- **THEN** the IM tab's label is marked within two seconds, and so is the offering avatar's conversation

#### Scenario: Last request answered
- **WHEN** the only waiting permission request is declined and no dialog waits
- **THEN** the mark of the Dialogs tab's label is gone within two seconds

#### Scenario: Object's offer
- **WHEN** an object's inventory offer begins to wait while the World tab is shown
- **THEN** the Inventory tab's label is marked, and the IM tab's is not

#### Scenario: Page opened later
- **WHEN** a friendship offer began to wait a minute before the page is opened on the World tab
- **THEN** the IM tab's label is marked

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

### Requirement: Give button of a conversation
The conversation with an avatar whose UUID the page knows SHALL have a Give button. Pressing it SHALL show the Inventory tab in its giving mode (see "Giving mode of the Inventory tab") with that avatar as the recipient, and SHALL send nothing. The grid's conversation, and one opened by a name that is not yet an avatar's, SHALL have none. The button SHALL be there whatever the config says of payments.

#### Scenario: From a conversation
- **WHEN** the operator presses Give in Jane Doe's conversation
- **THEN** the Inventory tab is shown with the bar `You are giving an item to Jane Doe`, and nothing is given

#### Scenario: The grid's conversation
- **WHEN** the conversation is the grid's
- **THEN** it has no Give button

#### Scenario: Web may not pay
- **WHEN** `payments.perms` has no `web` and the operator opens Jane Doe's conversation
- **THEN** the conversation has a Give button and no Pay button

### Requirement: Giving mode of the Inventory tab
While the Inventory tab is in its giving mode it SHALL show, above everything else of the tab, a bar with the text `You are giving an item to ` and the recipient's name, as its conversation is named, and a button marked with a cross. The mode SHALL begin only with the Give button of a conversation, and SHALL then show the tree and not the attached view. Pressing Give in another conversation SHALL make that avatar the recipient.

#### Scenario: The bar
- **WHEN** the operator has pressed Give in the conversation of Jane Doe, display name `Janey`
- **THEN** the Inventory tab shows, above the offers that wait and the tree, a bar that says `You are giving an item to Janey (Jane Doe)` and has a cross

#### Scenario: Attached view was on
- **WHEN** the Inventory tab was left in its attached view and the operator presses Give in a conversation
- **THEN** the Inventory tab shows the tree, and the switch of the attached view is off

#### Scenario: Another recipient
- **WHEN** the bar names Jane Doe and the operator presses Give in John Roe's conversation
- **THEN** the bar names John Roe, and the next give of the mode goes to him

#### Scenario: Tab opened by itself
- **WHEN** the operator opens the Inventory tab by its link, without having pressed Give in a conversation
- **THEN** the tab shows no bar

### Requirement: Ending the giving mode
The giving mode SHALL end when the operator presses the bar's cross, and when a give of the mode is answered with success. Ending it SHALL send nothing and SHALL leave the Inventory tab shown, without the bar. Until then the mode SHALL last while the page is open, whichever tab is shown. The page SHALL NOT keep it in the browser: it SHALL be gone when the page is loaded again and when the page's session ends.

#### Scenario: Cancel
- **WHEN** the operator presses the cross of the bar
- **THEN** the bar is gone, the Inventory tab is still shown, and nothing was sent

#### Scenario: Another tab and back
- **WHEN** the bar names Jane Doe, the operator looks at the World tab and comes back
- **THEN** the bar still names Jane Doe

#### Scenario: Page loaded again
- **WHEN** the bar names Jane Doe and the operator loads the page again
- **THEN** the Inventory tab shows no bar

#### Scenario: After a give
- **WHEN** a give of the mode is answered with success
- **THEN** the bar is gone, and the Give button of an entry asks for the recipient again

#### Scenario: Give refused
- **WHEN** a give of the mode is answered with an error
- **THEN** the error is shown, and the bar still names the recipient

### Requirement: Give button of an inventory entry
An entry of the Inventory tab SHALL have a Give button when it is an item and neither a folder nor a link, is not attached now, and the listing does not give it as `notransfer`. In the giving mode the button SHALL send `give` with the recipient's UUID and the entry's UUID. Outside it the button SHALL first ask for the recipient (see "Asking for the recipient of a give"). The entry SHALL show that the give is under way, and then its answer or its error.

#### Scenario: Giving in the giving mode
- **WHEN** the bar names Jane Doe and the operator presses Give on the notecard `Rules`, which the avatar may copy
- **THEN** the bot is sent `give` with Jane Doe's UUID and the UUID of `Rules`, without a dialog, and the entry shows the answer

#### Scenario: No transfer
- **WHEN** the line of the object `Collar` has `notransfer` in its sixth field
- **THEN** its entry shows `no transfer` and has no Give button, in the giving mode and outside it

#### Scenario: Attached
- **WHEN** the object `Radio` is attached now
- **THEN** its entry has no Give button, in the tree and in the attached view

#### Scenario: Folder and link
- **WHEN** the folder shown holds the folder `Bot gear` and a link to `Radio`
- **THEN** neither entry has a Give button

#### Scenario: Refused by RLV
- **WHEN** a collar holds `share`, the bar names Jane Doe, and the operator presses Give on `Rules`
- **THEN** the entry shows the error naming `share`, and nothing is given

#### Scenario: Two presses
- **WHEN** the operator presses Give on `Rules` twice in a second in the giving mode
- **THEN** one `give` is sent

### Requirement: Inventory listed again after a give
After a `give` of an entry's Give button is answered with success, the page SHALL list the entry's folder again, so that an item that has left the inventory is no longer shown. After an error it SHALL list nothing again on that account.

#### Scenario: Item that left the inventory
- **WHEN** the give of the no-copy object `Hat` is answered with success
- **THEN** the bot is sent `inventory -n` with the UUID of the folder of `Hat`, and the tree no longer shows `Hat`

#### Scenario: After an error
- **WHEN** a give is answered with an error
- **THEN** the page sends no `inventory` command on that account

### Requirement: Asking for the recipient of a give
Outside the giving mode, the Give button of an entry SHALL open a dialog that names the item and has a box for an avatar, a name or a UUID as `give` takes one, the friends as the IM tab lists them to choose from, a button that gives and one that cancels. Choosing a friend SHALL give by its UUID; typing in the box SHALL make what is typed the recipient again. The giving button SHALL send `give` with the avatar as one argument and the entry's UUID.

#### Scenario: Typed name
- **WHEN** the operator presses Give on `Rules` outside the giving mode, types `jane.doe` and presses the dialog's giving button
- **THEN** the bot is sent `give` with `jane.doe` and the UUID of `Rules`, and the entry shows the answer

#### Scenario: Friend
- **WHEN** the operator presses Give on `Rules`, chooses the friend John Roe in the dialog and presses the giving button
- **THEN** the bot is sent `give` with John Roe's UUID and the UUID of `Rules`

#### Scenario: Unknown name
- **WHEN** the operator types `Nobody Here` and presses the giving button
- **THEN** the entry shows the error naming `Nobody Here`, and nothing is given

### Requirement: The recipient dialog sends nothing by itself
The dialog that asks for the recipient SHALL NOT send anything, and SHALL mark its box, while the box is empty. Its cancelling button, the Escape key and a click outside it SHALL close it and send nothing. While it is open nothing else on the page SHALL be usable. It SHALL NOT begin the giving mode.

#### Scenario: Empty box
- **WHEN** the operator presses the dialog's giving button while the box is empty
- **THEN** the box is marked, the dialog stays open, and nothing is sent

#### Scenario: Cancel
- **WHEN** the operator presses the dialog's cancelling button, or the Escape key
- **THEN** the dialog closes, nothing is sent, and the Inventory tab shows no bar

### Requirement: Confirmation before giving an item that cannot be copied
Before the page sends a `give`, from either mode, for an entry whose line has `nocopy` or `?` as its permissions, it SHALL show a dialog that names the item and the recipient and says that the avatar keeps no copy and the item leaves its inventory. The dialog SHALL have a button that gives and one that cancels, the cancelling one focused. Nothing SHALL be sent until the giving button is pressed. For any other entry the page SHALL show no such dialog.

#### Scenario: No copy in the giving mode
- **WHEN** the bar names Jane Doe and the operator presses Give on the no-copy object `Hat`
- **THEN** a dialog names `Hat` and Jane Doe and says that `Hat` will leave the inventory, and nothing is sent until the operator presses its giving button

#### Scenario: Confirmed
- **WHEN** the operator presses the giving button of that dialog
- **THEN** the bot is sent `give` with Jane Doe's UUID and the UUID of `Hat`

#### Scenario: Outside the giving mode
- **WHEN** the operator presses Give on `Hat` outside the giving mode, types `jane.doe` and presses the giving button of the recipient dialog
- **THEN** the confirmation is shown next, naming `Hat` and `jane.doe`, and nothing is sent until it is confirmed

#### Scenario: Enter
- **WHEN** the confirmation opens and the operator presses the Enter key
- **THEN** the dialog closes and nothing is given, as the cancelling button has the focus

#### Scenario: Permissions not known
- **WHEN** the line of `Odd` has `?` in its sixth field and the operator presses Give on it
- **THEN** the confirmation is shown, saying that the avatar may keep no copy

### Requirement: Cancelling the confirmation of a give
Cancelling the confirmation of a give, with its button, the Escape key or a click outside it, SHALL send nothing and SHALL leave the giving mode as it was. While the confirmation is open nothing else on the page SHALL be usable.

#### Scenario: Cancel in the giving mode
- **WHEN** the bar names Jane Doe, the operator presses Give on the no-copy object `Hat` and then the dialog's cancelling button
- **THEN** nothing is sent, `Hat` is still in the tree, and the bar still names Jane Doe

### Requirement: Typed gives are not confirmed
A `give` line the operator types into the Console tab SHALL be sent as it is, without a dialog, whatever the item's permissions.

#### Scenario: Console
- **WHEN** the operator types `give "Jane Doe" Objects/Hat` into the Console tab and presses Enter, and `Hat` cannot be copied
- **THEN** the line is sent at once, and the console prints the answer saying that `Hat` has left the inventory
