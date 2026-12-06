## Why

A handler can be made for an instant message and for a request, and its action can answer with an instant message only. Local chat, which is where most of what happens around the avatar is said, reaches no handler, and no action can say anything. The filters can test text since `add-filter-comparisons`, so a handler for chat is now of use: one that answers `!help` said nearby, or greets whoever says the avatar's name.

## What Changes

- **The `chat` events**: `chat:whisper`, `chat:say`, `chat:shout`, `chat:debug`, `chat:region`, `chat:owner` and `chat:direct`, one for every line of local chat the bot records under that kind, with the family `chat`. Each carries `sender`, a `Sender`, and `text`. It fires when the line arrives, as an `im` event does. They are for every handler, the `handler` command among them.
- **No `chat` event for what the avatar itself said.** The simulator sends the avatar's own chat back to it, and the bot records it. That line fires no `chat` event: `sent:chat` stands for it. So the field `own`, which `docs/events.md` gave a `chat` event, is not built, and a handler for `chat` is never handed what its own action said.
- **No `chat` event for chat RLV keeps from the avatar.** `recvchat`, `recvchat_sec`, `recvchatfrom`, `recvemote`, `recvemote_sec` and `recvemotefrom` have had no effect, since the bot shows chat to nobody. They now decide which chat a handler hears: a line they hide from the avatar's user fires no event. The message log records the line as before.
- **The `sent:chat` event**, for every line of chat a `say`, `shout` or `whisper` command hands to the simulator, whoever gave the command. It carries `text`, as it went out; `channel`, the channel it was said on; `auto`, which is `false`; and `by`, `operator` or `handler`. What RLV says in answer to a query and what answers a dialog fire none.
- **The type `channel`**: a chat channel, a whole number of 32 bits with a sign, with an order as `int` has.
- **`say`, `shout` and `whisper` in an action.** Their words are joined into one message as those of `im` are. The first word of `say`, when it is written out, is read as the chat bar reads it, so `say /5 open` speaks on channel 5; `//` is refused in an action. A `$` value is said as it is and is never read for a channel. The command is held to RLV as an `im` of an action is.
- **A handler for a `sent` event sends nothing**: neither an instant message, which is the rule today, nor chat. Two handlers for `sent:im` and `sent:chat` could otherwise set each other off.
- **A handler made for the family `sent`** is handed `sent:chat` events too from now on, and reads `to` as a field that may be absent. One that means instant messages only is made for `sent:im`, as the `autoreply` short form is.

Not in this change: the `group` events and `sent:group`; the volume of a `sent:chat`; `channel` as the type of a parameter; the name of a speaker that `shownames` hides; chat blocked by RLV shown as blocked in the message log; `float`; any other command for an action.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `bot-events`: the `chat` events and `sent:chat` join the event names, with when each fires, when none does, and what each carries; `channel` joins the scalar types and the types that have an order.
- `event-handlers`: `say`, `shout` and `whisper` join the commands an action may use, with how their words are read; a handler for a `sent` event sends neither an instant message nor chat.
- `rlv-restrictions`: `recvchat`, `recvemote` and their variants move to the restrictions with an effect, and a new requirement says which chat they keep from the handlers.

## Impact

- `crates/russel-core/src/events.rs`: `Event::Chat` and `Event::SentChat` with their names, rows of `EVENTS` and records; `Type::Channel` and `Value::Channel`, with their order and their written form.
- `crates/russel-core/src/rlv.rs`: the six restrictions move from `KEPT` to `ENFORCED`, and `Limits` says whether a line of chat is hidden.
- `crates/russel-core/src/commands.rs`: what a `say`, `shout` or `whisper` command handed to the simulator is noted for the bot, as a movement is; a request that names channel, volume and text, which an action gives; the log line of a handler's chat.
- `crates/russel-core/src/control.rs`: that request, which no interface can send.
- `crates/russel-core/src/bot.rs`: fires `chat` for a recorded line that is not the avatar's own and that RLV does not hide, and `sent:chat` for what the commands noted.
- `crates/russel-handlers/src/scripted.rs`: the three commands of an action, their check at `enable`, and the rule for a handler for `sent`.
- `README.md`, `docs/events.md`, `docs/objects.md`, `docs/test-rig.md`, and a script of the test rig that says a line in local chat.
- A startup script that makes a handler for the family `sent` and reads `$ev.to` gets a firing given up, with a line in the operator log, for every line of chat the bot says; `sent:im` in its place keeps it as it was.
