## MODIFIED Requirements

### Requirement: Commands a handler answers
A handler SHALL be able to answer control commands of its own. The bot SHALL offer such a command to the handlers in their order, SHALL take the first answer one of them gives as the command's answer, and SHALL tell the handler whose command it is: the operator's, the one command `rlv mode override` exempts, one a module gave by itself, or one a handler gave. A command that a handler gives SHALL be offered to the handlers in the same way before the bot carries it out itself, and one that a handler answers SHALL be answered to the handler that gave it; it SHALL NOT be the exempt command and SHALL NOT use the override up. A command no handler answers SHALL be answered with an error naming the command.

#### Scenario: A command of the scripted handlers
- **WHEN** `rslbot ctl autoreply message "back soon"` is run
- **THEN** the handlers of `event-handlers` answer it, and the answer is the one `im-autoreply` gives

#### Scenario: Through a module
- **WHEN** an owner sends `handler list` to the XMPP gateway's control address
- **THEN** the same handlers answer it as answer `rslbot ctl handler list`

#### Scenario: The exempt command
- **WHEN** `rlv mode override` is in force and `rslbot ctl home` is run
- **THEN** the handler that answers `home` is told that this is the exempt command, and the override is used up

#### Scenario: A handler's home
- **WHEN** a handler gives the command `home` while the bot is in manual mode
- **THEN** the handler that holds the placement answers it, is told that the command is a handler's, and the handler that gave it gets the answer `placement-persist` gives

#### Scenario: A handler's command during an override
- **WHEN** `rlv mode override` is in force and a handler gives the command `home`
- **THEN** the command is carried out as one that restrictions hold, and the override is still in force for the operator's next command

#### Scenario: A handler's command nobody answers
- **WHEN** a bot is made with one handler that answers no commands, and that handler gives the command `home`
- **THEN** the handler gets an error naming `home`
