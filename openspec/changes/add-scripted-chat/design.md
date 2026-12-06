# Design

## Context

See `proposal.md` for the motivation. What shapes the approach:

- Local chat reaches the bot as `SessionEvent::Chat` with a `session::Message` whose `kind` is the text `session::chat_kind` gives: one of seven names, or `type-N` for a chat type the session does not know. `Bot::service_session` records the message and, for an `owner` line that starts with `@` while RLV is on, hands it to `Bot::rlv_heard`. Nothing else looks at it.
- The simulator sends the avatar's own chat on channel 0 back to it, and the session does not filter it out: the message log shows what the bot said that way.
- `say` is `Request::Say(String)`, one message that `commands::parse_chat` reads as a chat bar does, with the channel `//` stands for kept in `Commands::last_channel`. `shout` and `whisper` say their message as it is. All three end in `Commands::speak`, which asks `rlv::Limits::chat` what RLV leaves of the line and hands each `Utterance` to the grid. RLV's answers to queries (`rlv.rs`) and a dialog's answer do not go through `speak`.
- An `im` command returns a `commands::SentIm`, which `Bot::record_sent` turns into the `sent:im` event. A movement is noted in `Commands::moves`, and `Bot::fire_moves` fires an event for each: the pattern this change follows for chat.
- `recvchat`, `recvchat_sec`, `recvchatfrom`, `recvemote`, `recvemote_sec` and `recvemotefrom` are in `rlv::KEPT`: kept, reported, and without an effect. `rlv::Limits::recvim` is how the like restrictions on instant messages are decided.
- An action's command is a `scripted::Command`, read by `Handlers::read_step`, checked by `Handlers::check` and carried out by `Handlers::step`, which builds a `control::Request` and hands it over as a `Job`. `events::EVENTS` has a row for every name the `handler` command accepts, the families among them; the family `sent` has the fields of `sent:im` today.

## Goals / Non-Goals

**Goals:**

- A handler, scripted or written in Rust, is handed what the avatar hears in local chat, as far as RLV lets the avatar hear it, and never what the bot itself said.
- An action can speak, and nothing an event carries can choose the channel it speaks on.
- What the bot says on command is an event, as an instant message it sends is.

**Non-Goals:**

- Changing what the message log, the XMPP gateway or the web page show of chat. A line RLV hides from the handlers is recorded as before.
- A viewer's finer points of `recvchat`: Kokua shortens an emote to 20 characters under `recvchat`, and Firestorm lets through the chat of the avatar's own attachments. See the decisions below for what is built in their place.
- Hiding a speaker's name from a handler while `shownames` is in force.

## Decisions

### The event

`events::Chat { time, kind, sender, text }` with an enum `ChatKind` of the seven kinds, as `Event::Chat`. Its name is `chat:` and the kind. `events::chat(message, known, time)` builds it from the `session::Message` and gives nothing for a `kind` that is none of the seven. The sender is built by the code that builds the sender of an `im` event, moved into a function both use.

`EVENTS` gains `chat` and its seven, all with the same two fields: `sender` as a `Sender` and `text`. `sender` is not narrowed on any of them. `chat:owner` comes from an object in practice, but the kind is the simulator's word, and a narrowed type would be a promise the bot cannot keep.

An object's `owner` is an `Avatar` of the UUID the simulator gives, as `events::im` makes it when the message does not say that a group owns the object. Chat never says so. The alternative, to leave `owner` absent because it might be a group, would take `$ev.sender.person` away from every object, which is the field a handler trusts an object by.

### When it fires, and when not

In `Bot::service_session`, for `SessionEvent::Chat`: the message is recorded, an RLV line is handed to `rlv_heard`, and then the event is built and fired, and the handlers go on, as in `Bot::im_received`. RLV goes first, as rule 1 of `docs/events.md` has it.

No event is built when:

- the source is an avatar with the bot's own UUID (the field `Bot::me`, which `handler::View::me` reads). Every such line is one the bot said on channel 0, and `sent:chat` has already fired for it;
- `rlv::Limits` says the line is hidden (below);
- the kind is none of the seven.

**Why the own line fires nothing**, and the field `own` of `docs/events.md` is not built: "Names" in that document says that what the bot sends is under `sent` so that a handler for `chat` is not handed what its own action said, and rule 5 says that what an action causes fires no event. With `own` as a field, `handler x event chat` with `action say hi` would answer itself until the rate limit disabled it, fifty lines into a public place. Telling a handler's echo from the operator's would mean matching what the simulator sends back against what was said, by text and time. Dropping every own line needs no matching, and loses nothing: `sent:chat` carries the same text with `by`.

### RLV on what the avatar hears

`rlv::Limits::hears(speaker, owner, emote)` beside `recvim`, answering with the restriction that hides the line. The six behaviours move from `KEPT` to `ENFORCED`.

- It is asked for every kind but `owner` and `direct`, as both viewers leave those alone.
- A line is an emote when it starts with `/me ` or `/me'`: the test `Limits::chat` already has for `rediremote`, moved into one function.
- An emote is judged by `recvemote` and `recvemotefrom` only, any other line by `recvchat` and `recvchatfrom` only. This is Firestorm's reading. Kokua shortens an emote under `recvchat`, which the bot does not do: a handler gets a whole line or none.
- `recvchat` and `recvemote` are in force against the speaker's UUID, an object's own UUID included, with exceptions and `_sec` as "Restrictions with exceptions" has them. `recvchatfrom` and `recvemotefrom` hide a speaker they name, and an object whose owner they name, as Kokua does.
- An object's chat is hidden like an avatar's. Firestorm lets through what the avatar's own attachments say; the bot cannot always tell an attachment of its own from another object, so it hides more. A handler then does less, which is the safe side.

Alternatives considered:

- *Leave the six without an effect and fire the event anyway.* A collar that keeps its wearer from hearing chat would not keep the bot's handlers from acting on it. Rule 1 was decided against that for instant messages.
- *Hide the line from the message log too, as `(blocked by RLV: recvchat)`.* That is what `recvim` does. It would change what an operator and the XMPP owners read whenever a collar holds `recvchat`, which nobody asked for, and the specs have said until now that these restrictions leave the log alone. It is left as an open question.

### The `sent:chat` event

`Commands` notes each line `speak` has handed to the grid, with its channel, its text as it went out and the origin of the command, in a list like `moves`. `Bot` takes the list wherever it takes the movements and fires an `events::SentChat { time, channel, text, by }` for each. A line RLV redirected to two channels is two events; one it refused is none.

`EVENTS`: the row `sent:chat` has `text`, `channel`, `auto` and `by`. The row `sent` gets the fields of both: `to` and `channel` as fields that may be absent, by the rule the family `request` follows. `sent:im` is unchanged.

The volume is not a field. A handler for `sent:chat` is there to notice that somebody spoke, as `autoreply:pause` notices an instant message; one that cares about shouting can be given the field later without changing anything built here.

### The type `channel`

`Type::Channel` and `Value::Channel(i32)`. A written word reads as an `i32`. It is comparable, has an order, and is shown as its number. It is not one of the types of a parameter: no command of an action takes a channel as a value, and a test against a channel can write the number out.

### Chat in an action

`Command::Say { volume, channel, text: Vec<Word> }` for all three commands.

Reading, in `read_step`: `shout` and `whisper` take their words as they are. For `say`, a first word that is written out is given to a function split off `commands::parse_chat`, which reads a prefix and returns the channel, the volume and what is left of the word: `/5` leaves nothing, `/5open` leaves `open`, `/shout` and `/whisper` leave nothing, and `//` is an error in an action. What is left, if anything, stays the first word of the text. An action whose text has no word at all is refused, since it could never say anything.

Carrying out, in `step`: the words are joined with single spaces, a `$` value that is not a text gives the firing up as for `im`, and the job is a new `control::Request::Chat { channel, volume, text }`. `Commands` checks the text as `say` does and calls `speak`; it neither reads nor sets `last_channel`. No interface can send this request: `Request::decode` does not produce it, and its `name()` is `say`, `shout` or `whisper` by its volume.

Alternatives considered:

- *Join everything into one message and send `Request::Say`.* Then `say $ev.text` would be read by the chat bar, and whoever says `/1 unlock` near the bot would make it speak on channel 1. `docs/objects.md` gives exactly this as the reason why a value is never read again as text.
- *An option, `say --channel 5 ...`, as `im` has `--type`.* `docs/objects.md` decided that a written word of `say` is read as the chat bar reads it, operators know `/5`, and an option would change what `rslbot ctl say --channel 5 x` says today.
- *Read the prefix off every written word that comes first after a value.* Only the very first word of the command is where a chat bar would look.

### What `enable` refuses

The check for `Command::Im` in a handler for a `sent` event is widened to `Command::Say`, with a text of its own. It refuses every sending command in every handler for a `sent` event, not only the pair that would fire itself: a handler for `sent:im` that says something and one for `sent:chat` that sends a message would otherwise set each other off, with nothing but the rate limit to end it. What is lost is a handler that repeats in chat what the operator sent by instant message, or the other way round.

### The operator log

`speak` writes its line with `self.origin.tag()` in place of the fixed `control`, as `stand` and `sit` do. The operator's lines are letter for letter what they were.

## Risks / Trade-offs

- [Anyone in chat range can fire a handler for `chat`, and with `say $ev.text` make the avatar repeat words on channel 0, where scripts listen too] → It is what question 3 of `docs/events.md` accepted for instant messages. The README says it beside the commands, with the advice to test `$ev.sender` or `$ev.sender.person`.
- [Two bots, or the bot and a script, that answer each other in chat. Chat has no mark of an automatic response, which is what ends such a loop between instant messages] → The rate limit disables the handler at 50 firings in a minute. The README advises a pause keyed on the sender and a lower limit for a handler that speaks in public.
- [A group's UUID read as an avatar's in `sender.owner` of an object's chat] → It equals no avatar and is in no list of avatars, so no test holds by mistake. An `im $ev.sender.person` to it goes nowhere and is refused or lost as any message to an unknown UUID.
- [`recvchat` and `recvemote` get an effect, and `rlv status` lists them with the restrictions that have one] → The effect is on handlers only. The README's list of what the bot enforces and the "Upgrading" section say so.
- [The bot hides more than a viewer: the chat of the avatar's own attachments] → Such a handler is quiet under `recvchat` where a viewer's user would still read the line. `llOwnerSay`, which is how an attachment usually talks to its wearer, is never hidden.
- [A line RLV hides is in the message log and at the XMPP owners, while a hidden instant message is not] → Unchanged behaviour, named as an open question.
- [A handler for the family `sent` with `$ev.to` in its pause key or action] → It gives up a firing, with a line in the operator log, for every line of chat the bot says. `sent:im` in its place is the fix, and the README's "Upgrading" says so. The `autoreply` short form is made for `sent:im` and is untouched.
- [A `chat:owner` event carries RLV command lines] → `docs/events.md` decided that a handler sees them as chat. A handler that repeats them says them in chat, where they are no RLV commands.
- [A speaker's name under `shownames`] → A viewer hides it; a `chat` event carries it, as an `im` event does. Not in this change.

## Migration Plan

Nothing is saved, so there is nothing to convert. A startup script that makes a handler for `sent` and means instant messages is changed to `sent:im`. Rolling back is running the previous build with the previous script.

## Open Questions

- Whether a line RLV hides from the handlers should be hidden in the message log too, as a blocked instant message is. It changes neither the events nor the commands of this change.
- Whether `sent:chat` should carry the volume, as an enum of its own.
