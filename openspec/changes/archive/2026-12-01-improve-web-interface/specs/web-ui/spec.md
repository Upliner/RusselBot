# Spec Delta

## MODIFIED Requirements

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

### Requirement: IM tab
The IM tab SHALL show a list of conversations and the conversation chosen from it. There SHALL be one conversation for each avatar that an instant message the page has got was from or to, and one, named as the grid's, for the messages of the other kinds than `object` that carry no avatar's UUID. An instant message of an object SHALL have no conversation and SHALL NOT be shown on the IM tab, whether or not it carries the object's UUID: it is a line of the Local chat tab (see "Local chat tab"). The list SHALL be ordered by the time of each conversation's newest message, newest first.

#### Scenario: Message arrives
- **WHEN** Jane Doe sends the avatar `hello` while the IM tab shows another conversation
- **THEN** Jane Doe's conversation is first in the list and holds `hello`

#### Scenario: Message of an object
- **WHEN** an object named `Collar` sends the avatar an instant message while the IM tab is shown
- **THEN** the list of conversations is as it was, and the message is a line of the Local chat tab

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

Opening an attached object to its parts (see "Opening an attached object on the Inventory tab") is not one of these actions and is offered beside them.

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

### Requirement: Inventory listed again after an action
After an inventory action other than Teleport is answered with success, the page SHALL list the entry's folder, or the attached view, again, so that the entry shows what is attached now. A Teleport changes nothing of the inventory, and the page SHALL NOT list anything again for it.

#### Scenario: Attach
- **WHEN** the operator presses Attach on `Radio`, last worn on the left hand
- **THEN** the bot is sent `attach` with the radio's UUID, the answer naming the point is shown, and `Radio` then shows `Left Hand`, attached, with Detach and Touch

#### Scenario: After a teleport
- **WHEN** the Teleport of a landmark is answered with success
- **THEN** the page sends no `inventory` command on that account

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

## ADDED Requirements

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
