## MODIFIED Requirements

### Requirement: Event names
An event's name SHALL be a path of words joined with `:`, from its family to its most specific type. The events of this capability are `im:avatar`, `im:object`, `im:system`, `chat:whisper`, `chat:say`, `chat:shout`, `chat:debug`, `chat:region`, `chat:owner`, `chat:direct`, `group:chat`, `group:notice`, `sent:im`, `sent:chat`, `sent:group`, `state`, `moved:tp`, `moved:sit`, `moved:stand`, `teleport:arrived`, `teleport:failed`, `placement`, `placed`, `request:tp`, `request:tprequest`, `request:friend`, `request:inventory`, `request:group`, `request:script`, `request:experience`, `money:received`, `money:spent`, `money:paid`, `money:failed`, `money:unconfirmed`, `dialog:buttons`, `dialog:text`, `dialog_closed:answered` and `dialog_closed:ignored`. A name that is the beginning of others, `im`, `chat`, `group`, `sent`, `moved`, `teleport`, `request`, `money`, `dialog` or `dialog_closed`, SHALL stand for every event whose name starts with it and a `:`. No other name SHALL be an event. The `handler` command (see `event-handlers`) SHALL accept `im`, `chat`, `group`, `sent`, `request`, `money`, `dialog`, `dialog_closed` and the names they stand for, and `placed`; the other names are for the handlers of `bot-handlers` only.

#### Scenario: A family
- **WHEN** a handler is made for the event `im`
- **THEN** it is handed `im:avatar`, `im:object` and `im:system` events

#### Scenario: A subtype
- **WHEN** a handler is made for the event `im:avatar` and a scripted object sends the avatar an instant message
- **THEN** the handler is not handed that event

#### Scenario: Not an event yet
- **WHEN** `rslbot ctl handler x event session:login` is run
- **THEN** the command exits with status 1 with a text that lists the events

#### Scenario: Requests are not for the handler command
- **WHEN** `rslbot ctl handler x event request:money` is run, which names no event
- **THEN** the command exits with status 1 with a text that lists the events, the seven `request` events among them

#### Scenario: Requests are for the handler command
- **WHEN** `rslbot ctl handler x event request:tp` and `rslbot ctl handler y event request` are run
- **THEN** each exits with status 0, `x` is handed teleport offers only, and `y` every request that begins to wait

#### Scenario: State is not for the handler command
- **WHEN** `rslbot ctl handler x event state` is run
- **THEN** the command exits with status 1 with a text that lists the events, and `state` is not among them

#### Scenario: Placed is for the handler command
- **WHEN** `rslbot ctl handler back event placed` is run
- **THEN** the command exits with status 0 and the handler `back` is made for `placed`

#### Scenario: Movements are not for the handler command
- **WHEN** `rslbot ctl handler x event moved:tp` and `rslbot ctl handler x event placement` are run
- **THEN** each exits with status 1 with a text that lists the events, `placed` among them and neither `moved` nor `placement`

#### Scenario: Chat is for the handler command
- **WHEN** `rslbot ctl handler x event chat:say` and `rslbot ctl handler y event chat` are run
- **THEN** each exits with status 0, `x` is handed what is said at normal volume only, and `y` every line of local chat that fires an event

#### Scenario: Group messages are for the handler command
- **WHEN** `rslbot ctl handler x event group:notice` and `rslbot ctl handler y event group` are run
- **THEN** each exits with status 0, `x` is handed group notices only, and `y` the lines of group chat as well

#### Scenario: Money is for the handler command
- **WHEN** `rslbot ctl handler x event money:received` and `rslbot ctl handler y event money` are run
- **THEN** each exits with status 0, `x` is handed what the avatar is paid only, and `y` every transaction that fires an event

#### Scenario: Dialogs are for the handler command
- **WHEN** `rslbot ctl handler x event dialog:text` and `rslbot ctl handler y event dialog` are run
- **THEN** each exits with status 0, `x` is handed text boxes only, and `y` menus as well and no `dialog_closed` event

### Requirement: Enum types
A closed set of names SHALL be a type with a name of its own, and its written form SHALL be the bare name. `EntityKind` SHALL hold `avatar`, `object`, `group` and `system`. `SentBy` SHALL hold `operator`, `handler`, `rlv` and `bot`; a `sent:im` event gives `operator` or `handler`, and a `moved` event any of the four. `RequestKind` SHALL hold the kinds of `permission-requests`, "Kinds of request", and `multiple`. `ItemType` SHALL hold the names `inventory-list` gives the types of items and folders, `other` among them. `TransactionKind` SHALL hold the kinds of `transaction-log`, "Kinds of transaction": `paid`, `unconfirmed`, `failed`, `received` and `spent`. `DialogKind` SHALL hold `buttons` and `text`. A name outside the set SHALL NOT read as a value of the type.

#### Scenario: A name of the set
- **WHEN** a handler for `sent:im` gets the filter test `$ev.by == operator`
- **THEN** the test is accepted

#### Scenario: A name outside the set
- **WHEN** a handler for `sent:im` gets the filter test `$ev.by == owner` and is enabled
- **THEN** `enable` is answered with an error naming `owner` and `SentBy`

#### Scenario: A kind of request
- **WHEN** a handler for `request:script` gets the filter test `$ev.kind == anim` and a script asks for permission to trigger animations
- **THEN** the test holds, and it does not hold for a script that asks for that and for the controls in one request, whose `kind` is `multiple`

#### Scenario: A type of item
- **WHEN** a handler for `request:inventory` gets the filter test `$ev.item.type == notecard` and Jane Doe gives the avatar a notecard
- **THEN** the test holds

#### Scenario: A kind of transaction
- **WHEN** a handler for `money` gets the filter test `$ev.kind == received` and Jane Doe pays the avatar L$50
- **THEN** the test holds, and with `$ev.kind == refunded` the handler's `enable` is answered with an error naming `refunded` and `TransactionKind`

#### Scenario: A kind of dialog
- **WHEN** a handler for `dialog` gets the filter test `$ev.kind == text`
- **THEN** the test holds for a text box and does not hold for a menu

### Requirement: Lists of values
A field SHALL be able to hold a list of values of one type, in order: `kinds`, `permissions` and `granted` of a `request` event are lists of `RequestKind`, and `buttons` of a `dialog` event is a list of `string`. A list of values SHALL have no written form and no fields. A filter SHALL read it only on the left of `in` and `not in` (see `event-handlers`, "Membership of a list of values") and of `contains` and `not contains` (see `event-handlers`, "A value among a list's values"), and neither a pause key nor a command of an action SHALL take one.

#### Scenario: Not compared as one value
- **WHEN** a handler for `request:script` gets the filter test `$ev.kinds == anim` and is enabled
- **THEN** `enable` is answered with an error naming `$ev.kinds` and `in`

#### Scenario: No pause key
- **WHEN** a handler for `request:script` gets the pause key `$ev.permissions` and is enabled
- **THEN** `enable` is answered with an error naming `$ev.permissions`

#### Scenario: No label
- **WHEN** a handler for `dialog:buttons` has the action `dialog answer $ev $ev.buttons` and is enabled
- **THEN** `enable` is answered with an error naming `$ev.buttons`

## ADDED Requirements

### Requirement: Dialog events
The bot SHALL fire one `dialog` event for every dialog it reads (see `script-dialogs`, "Read script dialogs"), when the dialog begins to wait: `dialog:buttons` for a menu and `dialog:text` for a text box. It SHALL fire whatever RLV restrictions are in force, and SHALL ask the grid nothing before it fires.

#### Scenario: Menu
- **WHEN** the object `Vendor` sends the avatar a dialog with the buttons `Red`, `Green` and `Blue`
- **THEN** one `dialog:buttons` event fires

#### Scenario: Text box
- **WHEN** an object sends the avatar a text box asking for a door code
- **THEN** one `dialog:text` event fires

#### Scenario: Menu sent again
- **WHEN** dialog 5 of `Vendor` on channel -7700 waits and `Vendor` sends another dialog on that channel
- **THEN** a second `dialog:buttons` event fires, for dialog 6

#### Scenario: Under restrictions
- **WHEN** a collar holds `recvim` and `recvchat` and `Vendor` sends the avatar a dialog
- **THEN** one `dialog:buttons` event fires

### Requirement: What a dialog event carries
A `dialog` event SHALL carry `number`, an `int`: the dialog's number; `text`, a `string`, with its line ends; `channel`, a `channel`; `kind`, a `DialogKind`; and `buttons`, a list of `string`: the labels in the dialog's order, which holds nothing for a text box.

#### Scenario: A menu's fields
- **WHEN** `Vendor` sends a dialog that becomes dialog 6, with the text `Pick a colour`, the channel -7700 and the buttons `Red`, `Green` and `Blue`
- **THEN** the event's `number` is 6, its `text` is `Pick a colour`, its `channel` is -7700, its `kind` is `buttons`, and its `buttons` holds `Red`, `Green` and `Blue` in that order

#### Scenario: A text box has no buttons
- **WHEN** a text box arrives and a handler for `dialog` has the filter test `$ev.buttons contains Yes`
- **THEN** the event's `kind` is `text`, its `buttons` holds nothing, and the test does not hold

#### Scenario: The channel
- **WHEN** a handler for `dialog` has the filter test `$ev.channel == -7700`
- **THEN** the test holds for the menu of `Vendor` on channel -7700 and not for its menu on -7701

#### Scenario: The text
- **WHEN** a handler for `dialog:buttons` has the filter test `$ev.text starts "Pick a"`
- **THEN** the test holds for the dialog with the text `Pick a colour`

### Requirement: The object of a dialog
A `dialog` event SHALL carry `object`, an `Object`: its `uuid` and `name` the object's, and its `claimed_owner` the owner's name as the dialog gives it. Its `owner` SHALL be present only when the dialog carries the owner's UUID: an `Avatar` of that UUID and that name when the dialog gives a first name, and a `Group` otherwise.

#### Scenario: An avatar's object
- **WHEN** `Vendor`, owned by Jane Doe, sends a dialog that carries her UUID
- **THEN** the event's `object.name` is `Vendor`, its `object.owner.kind` is `avatar`, its `object.owner.uuid` is Jane Doe's and its `object.claimed_owner` is `Jane Doe`

#### Scenario: A friend's object
- **WHEN** a handler for `dialog` has the filter test `$ev.object.owner in $friends` and Jane Doe is a friend
- **THEN** the test holds for the dialog of `Vendor`, and not for one of an object John Roe owns

#### Scenario: A group's object
- **WHEN** a dialog arrives with an empty first name, the last name `Builders` and the group's UUID
- **THEN** the event's `object.owner.kind` is `group` and its `object.owner.Avatar` is absent

#### Scenario: No owner UUID
- **WHEN** a simulator sends a dialog of an object of Jane Doe without the block that carries the owner's UUID, and a handler has the filter test `$ev.object.owner in $friends`
- **THEN** the event's `object.owner` is absent, its `object.claimed_owner` is `Jane Doe`, and the test does not hold

#### Scenario: The object itself
- **WHEN** a handler for `dialog` has the filter test `$ev.object == ` followed by the UUID of `Vendor`
- **THEN** the test holds for every dialog of `Vendor` and for no other object's

### Requirement: The dialog as a value
In a handler for `dialog` or one of its events, `$ev` SHALL be a value of the type `Dialog`: the dialog the event tells of, which `dialog answer` and `dialog ignore` in an action take. `dialog` of a `dialog_closed` event SHALL be a `Dialog` too, with the fields of a `dialog` event. A `Dialog` SHALL have no written form, and no filter test and no pause key SHALL take one as a whole.

#### Scenario: A dialog
- **WHEN** a handler for `dialog:buttons` has the action `dialog ignore $ev` and is enabled
- **THEN** `enable` succeeds

#### Scenario: Not a dialog
- **WHEN** a handler for `im:object` has the action `dialog ignore $ev` and is enabled
- **THEN** `enable` is answered with an error naming `$ev` and `Dialog`

#### Scenario: Fields of a closed dialog
- **WHEN** dialog 6 of `Vendor` is answered and a handler for `dialog_closed` reads `$ev.dialog.number` and `$ev.dialog.object.name`
- **THEN** the values are 6 and `Vendor`

#### Scenario: No pause key
- **WHEN** a handler for `dialog` gets the pause key `$ev` and is enabled
- **THEN** `enable` is answered with an error naming `$ev`, and with the pause key `$ev.object` it succeeds

### Requirement: Dialog closed events
The bot SHALL fire one `dialog_closed` event for every dialog that is closed (see `script-dialogs`, "History of closed dialogs"): `dialog_closed:answered` or `dialog_closed:ignored`. It SHALL carry `dialog`; `answer`, a `string`: what was sent, absent for an ignored dialog; and `by`, a `SentBy`: `handler` for a command of a handler and `operator` for any other. A dialog forgotten while it waited SHALL fire none.

#### Scenario: Answered by the operator
- **WHEN** `rslbot ctl dialog answer 6 Green` is carried out
- **THEN** one `dialog_closed:answered` event fires with `dialog.number` as 6, `answer` as `Green` and `by` as `operator`

#### Scenario: Ignored
- **WHEN** `rslbot ctl dialog ignore 6` is run
- **THEN** one `dialog_closed:ignored` event fires, and its `answer` is absent

#### Scenario: Answered by a handler
- **WHEN** a handler of `event-handlers` answers dialog 6 with `dialog answer $ev Green`
- **THEN** one `dialog_closed:answered` event fires with `by` as `handler`

#### Scenario: Answered through XMPP
- **WHEN** an owner answers dialog 6 on the dialogs contact of the XMPP gateway
- **THEN** one `dialog_closed:answered` event fires with `by` as `operator`

#### Scenario: An empty text
- **WHEN** a text box is answered with the empty text
- **THEN** the event's `answer` is present and is the empty text

#### Scenario: Replaced
- **WHEN** dialog 5 of `Vendor` waits and `Vendor` sends another dialog on the same channel
- **THEN** no `dialog_closed` event fires for dialog 5

#### Scenario: Session lost
- **WHEN** two dialogs wait and the session ends
- **THEN** no `dialog_closed` event fires

#### Scenario: A refused answer
- **WHEN** `rslbot ctl dialog answer 6 green` is refused since no button has that label
- **THEN** no `dialog_closed` event fires and dialog 6 still waits
