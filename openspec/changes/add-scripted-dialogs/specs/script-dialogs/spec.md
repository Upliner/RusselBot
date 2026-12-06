## MODIFIED Requirements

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
