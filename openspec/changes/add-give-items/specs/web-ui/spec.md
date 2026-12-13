# Spec Delta

## MODIFIED Requirements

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

## ADDED Requirements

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
