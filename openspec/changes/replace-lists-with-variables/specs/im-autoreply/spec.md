## MODIFIED Requirements

### Requirement: Autoreply command
The control socket SHALL accept the command `autoreply` with these forms, each a short form for `handler` commands on the handler `autoreply`:

| Form | Effect | As `handler autoreply` |
|---|---|---|
| `autoreply message TEXT...` | Sets the autoreply text to the remaining arguments joined with single spaces, and switches autoreply on | `param message set TEXT...`, then `enable` |
| `autoreply pause DURATION` | Sets the pause; DURATION is one argument in the duration form `bot-config` gives | `pause period DURATION` |
| `autoreply refresh` | Forgets the pause of every avatar, so that the next message from any avatar is answered | `pause reset` |
| `autoreply on` | Switches autoreply on with the text it has | `enable` |
| `autoreply off` | Switches autoreply off; the text, the pause and the avatars' pauses are kept | `disable` |
| `autoreply status` | Changes nothing | |

Every form SHALL answer with success and a text that gives what it changed; `status` SHALL answer with whether autoreply is on, the text (or that there is none), the pause, and how many avatars are in their pause. `refresh` SHALL say how many avatars' pauses it forgot. `on` while autoreply is on and `off` while it is off SHALL succeed and say that nothing changed. The command SHALL be answered with an error and change nothing for: no form or an unknown one; `message` with a text that is blank or longer than 1023 bytes; `pause` without exactly one argument or with one that is not a duration of at most 365 days; `refresh`, `on`, `off` or `status` with arguments; and `on` while there is no autoreply text, the error saying that `autoreply message` sets one. A form that the handler `autoreply` no longer takes, because the operator has changed that handler, SHALL be answered with the error of the `handler` command it stands for. The command SHALL be carried out whether or not the bot is in a region, SHALL NOT be refused by any RLV restriction, and SHALL be accepted through the XMPP control contact as through the control socket. Every change SHALL be written to the operator log. `rslbot ctl` with no arguments SHALL list the `autoreply` forms in its usage.

#### Scenario: New text
- **WHEN** autoreply is off and `rslbot ctl autoreply message "New autoreply from the bot"` is run
- **THEN** the command exits with status 0, autoreply is on, and the next message from an avatar not in its pause is answered with `New autoreply from the bot`

#### Scenario: Text of several arguments
- **WHEN** `rslbot ctl autoreply message back in an hour` is run
- **THEN** the autoreply text is `back in an hour`

#### Scenario: New pause
- **WHEN** `rslbot ctl autoreply pause 30m` is run
- **THEN** the command exits with status 0 and the pause is 30 minutes

#### Scenario: Malformed pause
- **WHEN** `rslbot ctl autoreply pause soon` is run
- **THEN** the command exits with status 1 with a text that gives the duration form, and the pause is unchanged

#### Scenario: Refresh
- **WHEN** autoreply is on with the pause `2h`, Jane Doe and John Roe were answered ten minutes ago, `rslbot ctl autoreply refresh` is run, and Jane Doe sends the avatar `hi`
- **THEN** the command answers that it forgot 2 pauses, and Jane Doe is answered

#### Scenario: Off and on
- **WHEN** `rslbot ctl autoreply off` is run, Jane Doe sends the avatar `hi`, then `rslbot ctl autoreply on` is run and John Roe sends `hi`
- **THEN** Jane Doe gets no autoreply and John Roe gets the text that was set before `off`

#### Scenario: On without a text
- **WHEN** the config has no `[autoreply]` table and `rslbot ctl autoreply on` is run
- **THEN** the command exits with status 1 naming `autoreply message`, and autoreply stays off

#### Scenario: Between logins
- **WHEN** the bot is between logins and `rslbot ctl autoreply pause 10m` is run
- **THEN** the command exits with status 0

#### Scenario: Through XMPP
- **WHEN** an owner sends `autoreply off` to the control contact
- **THEN** autoreply is switched off and the owner receives the command's answer

#### Scenario: The same as the handler command
- **WHEN** autoreply is on and `rslbot ctl handler autoreply pause period 30m` is run
- **THEN** `rslbot ctl autoreply status` gives the pause as `30m`

#### Scenario: A handler that no longer fits
- **WHEN** the operator has made a handler `autoreply` that has no parameter `message`, and `rslbot ctl autoreply message Away` is run
- **THEN** the command exits with status 1 with the error `handler autoreply param message set Away` gives

### Requirement: The autoreply handler
When a form of `autoreply` other than `status` is run and no handler named `autoreply` exists, the bot SHALL first make one, disabled, as these forms of `handler autoreply` would: `event im:avatar`, `param message type string`, `filter add $ev.offline == false`, `pause period 1h`, `pause key $ev.sender`, `pause on sent:im $ev.to` and `action im $ev.sender $params.message`. It SHALL NOT change a handler `autoreply` that exists.

#### Scenario: Set up by the first command
- **WHEN** the bot has no handler `autoreply` and `rslbot ctl autoreply message Away` is run
- **THEN** `handler list` names `autoreply` and `autoreply:pause`, both enabled, and `handler autoreply show` gives the event `im:avatar`, the parameter `message` with the value `Away`, the test `$ev.offline == false`, the pause `1h` with the key `$ev.sender`, and the action `im $ev.sender $params.message`

#### Scenario: Pause before the text
- **WHEN** the bot has no handler `autoreply` and `rslbot ctl autoreply pause 30m` is run
- **THEN** the command exits with status 0, the handler `autoreply` exists and is disabled, and its pause is `30m`

#### Scenario: Status makes nothing
- **WHEN** the bot has no handler `autoreply` and `rslbot ctl autoreply status` is run
- **THEN** the answer says autoreply is off, with no text and the pause `1h`, and there is still no handler `autoreply`

#### Scenario: A handler that exists is kept
- **WHEN** the operator has added the test `$ev.sender != jane.doe` to the handler `autoreply` and `rslbot ctl autoreply message Back soon` is run
- **THEN** the handler still has that test, and its text is `Back soon`
