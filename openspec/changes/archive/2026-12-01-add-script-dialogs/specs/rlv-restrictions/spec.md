# Spec Delta

## ADDED Requirements

### Requirement: Dialog answers on channel 0
`dialog answer` (see `script-dialogs`, "Dialog answer command") for a dialog whose chat channel is 0 SHALL be refused, as "Operator commands under restrictions" says, while `sendchat` is in force or a holder holds a `redirchat:<channel>` restriction. The restrictions SHALL be looked at once the dialog and what is to be sent are found, so that a command that names no waiting dialog, or no button of it, is answered with that reason. A refused answer SHALL leave the dialog waiting. An answer on any other channel SHALL NOT be refused by any restriction: `sendchannel` and `sendchannel_except` SHALL NOT be applied to it, and what is sent SHALL NOT be changed, cut off or said on another channel. `dialog list` and `dialog ignore` SHALL NOT be refused by any restriction.

#### Scenario: Answer on channel 0 under sendchat
- **WHEN** a collar holds `sendchat`, dialog 6 waits on channel 0 and `rslbot ctl dialog answer 6 Yes` is run
- **THEN** nothing is sent, dialog 6 still waits, and the command exits with status 1 naming `sendchat`, the collar, and `rslbot ctl rlv mode override`

#### Scenario: Answer on channel 0 under redirchat
- **WHEN** a collar holds `redirchat:55` and the same command is run
- **THEN** nothing is sent on channel 0 or on channel 55, and the error names `redirchat:55`

#### Scenario: Another channel
- **WHEN** a collar holds `sendchat` and `sendchannel`, dialog 7 waits on channel -7700 and `rslbot ctl dialog answer 7 Yes` is run
- **THEN** the answer is sent on channel -7700 with the label `Yes`

#### Scenario: Override
- **WHEN** a collar holds `sendchat`, RLV is in override and `rslbot ctl dialog answer 6 Yes` is the next command
- **THEN** the answer is sent, and RLV is `on` again

#### Scenario: RLV off
- **WHEN** a collar holds `sendchat`, RLV is off and the same command is run
- **THEN** the answer is sent

#### Scenario: Ignoring is not held back
- **WHEN** a collar holds `sendchat` and `rslbot ctl dialog ignore 6` is run
- **THEN** dialog 6 is closed as ignored
