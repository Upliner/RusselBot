## MODIFIED Requirements

### Requirement: Deciding a request
A kind SHALL be auto-accepted for a request when the kind's rule is `all` or one of the rule's entries matches the request, and none of the kind's exceptions matches it. The rules SHALL be asked once, when the request has begun to wait (see "Requests that wait"), by the handler of `bot-handlers` that holds them. A request SHALL be accepted by the rules when every kind the request has is auto-accepted for it, and it SHALL then be accepted whole, with an `accept` command of that handler, which RLV restrictions hold as they hold what the bot does by itself. The rules SHALL NOT accept part of a request: a script permission request of which one kind is not auto-accepted is not accepted by them at all. A request that the rules do not accept SHALL go on waiting for the operator. The bot SHALL NOT send a refusal for a request by itself. A teleport offer from an avatar the bot asked with `requesttp` SHALL be accepted as `avatar-commands` says, whatever the rules and exceptions of `tp` are.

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

### Requirement: Requests that wait
Every request the bot reads SHALL begin to wait, but one that RLV has the bot drop or accept (see "RLV restrictions come before the rules") and a teleport offer that answers a `requesttp`. It SHALL wait until it is accepted, by the rules or with `accept`, declined with `decline`, or forgotten. The bot SHALL keep the latest teleport offer of each avatar, the latest request of each avatar to be teleported to the bot's avatar, the latest friendship offer of each avatar, the latest permission request of each script, an experience request among them, and every inventory offer, and for each of these five sorts at least the 100 it received last; when it forgets a request to keep to such a bound it SHALL forget the oldest. A request SHALL be forgotten once it has been accepted or declined, a waiting request to be teleported also when the bot sends that avatar a teleport offer for another reason, `sendtp` among them, and a waiting script permission request also when the same script asks again, whatever becomes of its newer request. All waiting requests SHALL be forgotten when the session ends, and a waiting script permission request also when the avatar leaves the region it was made in. A change of the rules SHALL NOT accept a request that is already waiting.

#### Scenario: Newer request of the same script
- **WHEN** a script whose permission request waits asks again
- **THEN** one request of that script waits, the later one

#### Scenario: Newer request that is accepted
- **WHEN** a script's request for permission to take controls waits, the script then asks for permission to trigger animations, and that request is accepted by itself
- **THEN** no request of that script waits

#### Scenario: Newer offer that the rules accept
- **WHEN** Jane Doe's teleport offer waits, `rslbot ctl perms autoaccept tp "Jane Doe"` is carried out, and she sends another offer
- **THEN** the later offer is accepted by itself, and no teleport offer of Jane Doe waits

#### Scenario: Several offers of one avatar
- **WHEN** an avatar that is not auto-accepted gives the bot's avatar three items
- **THEN** three inventory offers wait

#### Scenario: Session lost
- **WHEN** requests wait and the session is lost
- **THEN** after the next login no request waits

#### Scenario: Rule added later
- **WHEN** a teleport offer from Jane Doe waits and `rslbot ctl perms autoaccept tp "Jane Doe"` is carried out
- **THEN** the avatar stays where it is, and the offer still waits for `accept tp`

#### Scenario: Declined
- **WHEN** Jane Doe's teleport offer waits and `rslbot ctl decline tp` is carried out
- **THEN** no teleport offer waits

#### Scenario: Friendship offered twice
- **WHEN** Ann Poe offers the avatar friendship twice and neither offer is accepted by itself
- **THEN** one friendship offer of Ann Poe waits, the later one

#### Scenario: Experience after a permission request
- **WHEN** a script's request for permission to take controls waits and the same script then asks the avatar to take part in an experience
- **THEN** one request of that script waits, of the kind `experience`

#### Scenario: Asked twice
- **WHEN** Jane Doe asks twice to be teleported to the bot's avatar and neither request is accepted by itself
- **THEN** one such request of Jane Doe waits, the later one

#### Scenario: Not seen waiting
- **WHEN** the rule for `anim` is `all`, a page of the web interface shows the waiting requests, and a dance ball's script asks for permission to trigger animations
- **THEN** the page never lists that request

### Requirement: Requests appear in the operator log
The bot SHALL write a line to its operator log for every request it reads, saying who sent it (an avatar with its name and UUID; an object with its name, its UUID where the request gives it, and its owner) and what it asks for (for an inventory offer what is offered, for a script permission request the kinds), and what became of it: that it waits, with the `rslbot ctl accept` command that accepts it, that RLV had the bot drop or accept it, or that it cannot be accepted, with the permission that stands in the way. The line of a request that waits SHALL be written when the handlers have been handed the request's event and have acted on it, and only if the request still waits then. For a request the rules accept, the handler that holds them SHALL write the line in place of the bot: it SHALL start with `autoaccept:`, say who sent the request and what it asks for as the bot's lines do, and say that it was accepted, or, when the `accept` was refused, why. The bot SHALL write a line for every `perms autoaccept`, `perms revoke` and `accept` command of the operator it carries out, saying what changed or what was accepted, and for every such command it refuses, with the reason.

#### Scenario: Request that waits
- **WHEN** a dance ball owned by Jane Doe asks for permission to trigger animations and `anim` is not auto-accepted for it
- **THEN** the log has a line naming the dance ball, its UUID, Jane Doe and `anim`, and saying that `rslbot ctl accept anim` accepts it

#### Scenario: Request accepted by rule
- **WHEN** the rule for `inventory` is `all` and an avatar gives the bot's avatar a notecard
- **THEN** the log has a line that starts with `autoaccept:`, names the avatar and the notecard and says the offer was accepted, and no line saying that the offer waits

#### Scenario: Rule changed
- **WHEN** `rslbot ctl perms revoke anim all` is carried out
- **THEN** the log has a line saying that nothing is auto-accepted for `anim` any more

#### Scenario: Accept refused
- **WHEN** the rule for `tp` is `all`, a chair holds `unsit` while the avatar sits on it, and Jane Doe offers the bot a teleport
- **THEN** the log has a line that starts with `autoaccept:`, names Jane Doe's offer and `unsit`, and after it the line saying that the offer waits and `rslbot ctl accept tp` accepts it

#### Scenario: One kind of several
- **WHEN** the rule for `anim` is `all`, the rule for `controls` is an empty list, and a script asks for both in one request
- **THEN** the log has a line that starts with `autoaccept:` and says `controls` is not auto-accepted for the request, and the line saying that it waits

#### Scenario: Accepted for RLV
- **WHEN** a collar holds `acceptpermission` and its script asks for permission to take controls
- **THEN** the log has a line of the bot naming the request and `acceptpermission`, and none that starts with `autoaccept:`

### Requirement: Numbers of waiting requests
The bot SHALL give every request a number when it begins to wait: 1 for the first after the bot starts, and one more for each that follows. A request the rules accept has begun to wait and has a number as any other. A number SHALL NOT be given a second time while the bot process lives, also not after a session was lost. As the `<who>` of `accept` and `decline` of every kind but `group`, `#` followed by a number in digits SHALL name the waiting request with that number when it has the command's kind, and no other request.

#### Scenario: Counting up
- **WHEN** the bot has just started, and a teleport offer and then an inventory offer begin to wait
- **THEN** they have the numbers 1 and 2

#### Scenario: Accepted by rule
- **WHEN** request 2 was the last to wait, an offer is then accepted by the rules, and another then begins to wait
- **THEN** that one has the number 4: the offer the rules accepted was request 3

#### Scenario: Accepted for RLV
- **WHEN** request 2 was the last to wait, a teleport offer is then accepted because a collar holds `accepttp`, and another request then begins to wait
- **THEN** that one has the number 3

#### Scenario: After a new login
- **WHEN** request 3 was the last before the session was lost, and a request begins to wait after the next login
- **THEN** it has the number 4, and `rslbot ctl accept tp '#3'` is answered with an error

#### Scenario: Number that does not wait
- **WHEN** `rslbot ctl decline inventory '#12'` is run and no request 12 waits
- **THEN** the command exits with status 1 naming `inventory` and `#12`, and nothing is sent
