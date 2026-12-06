# Spec Delta

## MODIFIED Requirements

### Requirement: Deciding a request
A kind SHALL be auto-accepted for a request when the kind's rule is `all` or one of the rule's entries matches the request, and none of the kind's exceptions matches it. The rules SHALL be asked once, when the request has begun to wait (see "Requests that wait"), by the handler of `bot-handlers` that holds them. A request SHALL be accepted by the rules when every kind the request has is auto-accepted for it, and it SHALL then be accepted whole, with an `accept` command of that handler, which RLV restrictions hold as they hold what the bot does by itself. The rules SHALL NOT accept part of a request: a script permission request of which one kind is not auto-accepted is not accepted by them at all. A request that the rules do not accept SHALL go on waiting: for the handlers of `event-handlers`, whose turn comes after the rules, and for the operator. The bot SHALL NOT send a refusal for a request unless a `decline` command says so: the operator's, or one of a handler's action (see `event-handlers`, "Answering a request"). A teleport offer from an avatar the bot asked with `requesttp` SHALL be accepted as `avatar-commands` says, whatever the rules and exceptions of `tp` are.

#### Scenario: Listed avatar
- **WHEN** the rule for `tp` is the list `Jane Doe` and Jane Doe offers the bot a teleport
- **THEN** the bot accepts the offer by itself

#### Scenario: Unlisted avatar
- **WHEN** the rule for `tp` is the list `Jane Doe` and John Roe offers the bot a teleport
- **THEN** the avatar stays where it is and the offer waits

#### Scenario: All with an exception
- **WHEN** the rule for `anim` is `all`, its exceptions list the UUID of one dance ball, and a script in that dance ball asks for permission to trigger animations
- **THEN** the request is not accepted by itself and waits

#### Scenario: Exception for one object of a listed owner
- **WHEN** the rule for `anim` is the list `Jane Doe`, its exceptions list the UUID of one of her objects, and a script in that object asks for permission to trigger animations
- **THEN** the request is not accepted by itself, while a request from another of her objects is

#### Scenario: Two kinds, both auto-accepted
- **WHEN** the rules for `anim` and `controls` are `all` and a script asks for permission to trigger animations and to take controls in one request
- **THEN** the bot grants both permissions

#### Scenario: Two kinds, one auto-accepted
- **WHEN** the rule for `anim` is `all`, the rule for `controls` is an empty list, and a script asks for permission to trigger animations and to take controls in one request
- **THEN** the bot grants neither permission by itself, and the request waits as one request with the kinds `anim` and `controls`

#### Scenario: Exception and requesttp
- **WHEN** the exceptions of `tp` list `Jane Doe`, `rslbot ctl requesttp "Jane Doe"` has been carried out and Jane Doe sends her offer a minute later
- **THEN** the bot accepts the offer

#### Scenario: Asked once
- **WHEN** John Roe's teleport offer waits, `rslbot ctl perms autoaccept tp all` is carried out, and the avatar then enters another region
- **THEN** the offer still waits: the rules are not asked about it again

#### Scenario: Left to a scripted handler
- **WHEN** the rule for `tp` is an empty list, the handler `tp` of `event-handlers` is for `request:tp` with the test `$ev.sender in $friends` and the action `accept $ev`, and Jane Doe, a friend, offers the bot a teleport
- **THEN** the rules leave the offer waiting, and the handler `tp` accepts it

#### Scenario: Declined by a scripted handler
- **WHEN** the rule for `friend` is an empty list, the handler `nofriends` of `event-handlers` is for `request:friend` with the action `decline $ev`, and John Roe offers the bot friendship
- **THEN** the bot declines the offer as `rslbot ctl decline friend` would

#### Scenario: No refusal without a decline
- **WHEN** no handler has `decline` in its action and John Roe offers the bot friendship
- **THEN** the offer waits and John Roe's viewer is told nothing
