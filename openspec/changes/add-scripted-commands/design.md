## Context

See `proposal.md` for the motivation. What shapes the approach:

- Every command of this change exists for the operator, with a request that carries its arguments as words still to be read: `Request::Tplm(String)`, `AskTp { to, message }`, `SendTp { to, message }`, `Touch(String, Click)`, `AddFriend { to, message }`, `Request::Group` with the invitation, `Attach { item, part }`, `Wear(String)`, `Detach(String)`, `Anim { stop, item }` and `Sound(String)`. The specs of `avatar-commands`, `avatar-outfit`, `animation-sound`, `friend-list` and `groups` say when each is answered: `tplm` on arrival or failure within 60 seconds, `attach` when the object shows within 30, `detach` when it is gone within 15, the others once they are handed to the simulator connection.
- The scripted handlers read a command of an action in `read_step`, check its values in `check` at `enable`, and build the request in `step`, where an absent value gives the firing up. An avatar is a written word or an `Avatar`, sent on as its UUID; a group is given as `group chat` takes it; an object is a written UUID or an `Object`.
- An inventory item is named by one argument, a UUID or a path. Events carry an item as a `uuid` (`attachment:attached`, `attachment:detached`) or as an `Item`, whose `uuid` an offer does not always give.
- Since `add-scripted-movement` the scripted handlers hold back the `teleport`, `region` and `sit` events that fire while a flight of `tp`, of `sit` on an object or of an `accept` of a teleport offer waits for its answer, and the next `sit:stood` of an avatar such a command took off its seat.
- The placement mode follows `moved` events, which `fire_moves` fires for `tplm` and `requesttp` as for `tp`, with the handler's name. Nothing in the bot treats a handler's `tplm` differently from its `tp`.
- The `attachment` events are fired by the bot from what the session reports, with a memory of what the avatar wears; they carry no `by`.

## Goals / Non-Goals

**Goals:**

- The commands an operator reaches for after an event can stand in the action, each with its arguments typed as the others are.
- No action can fire itself or another scripted handler through what its own command brings about, where that can be told from the command still running.

**Non-Goals:**

- Commands that change what the bot is set to do: `persist`, `list`, `perms`, `rlv`, and the forms of `group` that join, leave or activate. Each is a decision about what a handler may reconfigure.
- Commands whose answer is their point. An action cannot read an answer.
- Holding back what happens after a command was answered: the teleport that follows a `requesttp`, the dialog a touched object shows, the friendship an `addfriend` leads to.

## Decisions

### The commands of an action

One variant of `Command` for each command, with its arguments as `Word`s where a value may stand and as written text where it may not. `read_step` reads each by position; what is written and can be checked without the grid is checked when the action is set: the options of `touch` with the command's own reader, `anim` with `play` or `stop`, the number of words. `check` asks for an `Avatar`, an `Object`, a `string` for each value of a message, and a `uuid` or an `Item` for an item. `step` builds the operator's request, with a value put in as its UUID.

### An item as a value

`uuid` and `Item` both stand for an item. An `Item` is the record an inventory offer carries; the `attachment` events carry the item as a bare `uuid`, as `docs/events.md` has it, and "put back what came off" is the first use of these commands. This is wider than for an object, where a `uuid` is refused: an object's UUID in an event always comes inside an `Object`, an item's does not. A `string` is refused, since reading it as a path would be reading a value again as text.

A body part of `attach`, and a `detach` by attachment point or kind of clothing, are words the commands read by name. They are written out.

### What a flight holds back

The flight of a command that waits for its answer gets the families of events it holds back: `teleport`, `region` and `sit` for `tp`, `tplm`, `sit` on an object and an `accept` of a teleport offer, as today; `attachment` for `attach`, `wear` and `detach`. The check where the handlers are handed an event reads those families off the flights in the air. `tplm` also notes the `sit:stood` that is owed, as `tp` does.

`requesttp` is answered when it is sent, so it holds nothing: the teleport comes when the other avatar offers it, up to ten minutes later, and is the bot's own acceptance. Its arrival is handed on. That cannot loop by itself, since each round needs the other avatar to offer again.

`wear` of clothing changes no attachment and is answered by the outfit service; holding `attachment` events back for it costs nothing and keeps the rule one sentence.

Alternative considered: give the `attachment` events a `by`. The session reports what shows on the avatar, not why, and the window of a running command is the same answer the movement events got.

### The placement mode

Nothing is added: `tplm` and `requesttp` of a scripted handler fire `moved:tp` with the handler's name, and the handler that holds the placement goes to manual mode for it. The delta only makes "Whose commands an action's are" list them.

## Risks / Trade-offs

- [Anyone who can cause a handler's event can make the avatar touch, invite, offer teleports and friendship, and change what it wears] → The README's examples test who asks against a list of avatars, and name the commands that reach other people (`sendtp`, `requesttp`, `addfriend`, `group invite`) as the ones a stranger must not be able to fire. The rate limit bounds a flood at 50 in a minute for each handler.
- [`wear $ev.item` after `accept $ev` puts on what a stranger gave] → The example has the test on the sender, and the README says that an object worn can hold RLV restrictions over the avatar.
- [A touch starts whatever the object's script does: a dialog, a teleport, a payment request] → Those arrive as events of their own, to handlers with filters of their own; nothing is held back for a touch.
- [An unrelated attachment that shows while an action's `attach` runs is held back with it] → The window is at most 30 seconds, and the handler that holds nothing is written in Rust. The README says it.
- [An attachment that RLV locks cannot be taken off by a handler, and one that is locked off cannot be put on] → As for the operator without an override; the refusal is the handler's line in the operator log.
- [`tplm` keeps its handler busy for up to 60 seconds and `attach` for 30] → As for any command that takes time; further firings wait their turn.

## Migration Plan

Nothing to migrate: each command was refused in an action before, and no command of the operator's changes.
