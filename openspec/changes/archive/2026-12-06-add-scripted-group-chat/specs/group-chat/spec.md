# Spec Delta

## MODIFIED Requirements

### Requirement: Group messages never disturb the bot
Reading and recording group messages SHALL NOT change what the bot does to stay logged in, in its place and seated; a failure to look up a name or to write a row SHALL be reported on standard error and SHALL NOT end the session or the bot. The bot SHALL NOT answer a group message by itself, but for what a handler the operator made does with its event (see `event-handlers`): no autoreply (see `im-autoreply`) and no other message SHALL be sent for one. It SHALL speak in a group only on a command: an operator's, given through the control socket, from the page of the web interface or as an owner's message through the XMPP gateway, or one of a handler's action. Group messages SHALL be sent to the owners of the XMPP gateway only through its group channels and only while those are on (see `xmpp-gateway`, "Group messages are sent to the owners"). Group messages still waiting for names when the bot stops SHALL be recorded before it exits.

#### Scenario: Line that looks like a command
- **WHEN** someone says `say hello` in a group's chat
- **THEN** the line is recorded and the avatar says nothing

#### Scenario: Autoreply is on
- **WHEN** autoreply is on and Jane Doe speaks in `Builders`
- **THEN** no autoreply is sent to Jane Doe or to the group, and her pause is as it was

#### Scenario: XMPP gateway connected
- **WHEN** the XMPP gateway is connected, its `groups` channel is off as it is when the bot starts, and a line of group chat and a notice arrive
- **THEN** the owners receive neither

#### Scenario: Group channels on
- **WHEN** the XMPP gateway is connected, its `groups` channel is on, and a line of chat of `Builders` arrives
- **THEN** the owners receive the line from the address of `Builders` and from no other contact

#### Scenario: Line that looks like a command, with the group channels on
- **WHEN** the `groups` channel is on and someone says `quit` in a group's chat
- **THEN** the line is passed to the owners and the bot carries out nothing

#### Scenario: A handler answers
- **WHEN** the operator has made and enabled a handler for `group:chat` whose action says a line in the group, and Jane Doe speaks in `Builders`
- **THEN** the avatar says that line in `Builders`, and with the handler disabled it says nothing
