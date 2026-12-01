# Spec Delta

## MODIFIED Requirements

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

## ADDED Requirements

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
