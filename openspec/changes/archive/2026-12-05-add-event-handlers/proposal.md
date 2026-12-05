# Proposal

## Why

What the bot does by itself when something happens is written into the bot feature by feature: autoreply answers instant messages, `perms autoaccept` answers requests, and each has its own setting, its own command and its own code. An operator who wants "answer only strangers", "answer objects too" or "do something else when a message arrives" has no way to say so. This change adds event handlers: the operator names an event, a filter, a pause and an action in the startup script, and the bot does the rest. Autoreply is the first feature rebuilt on them, so the design is proven on behaviour that is already specified.

`docs/events.md` and `docs/objects.md` hold the design of the whole system. This change builds the part autoreply needs. The rest follows in later changes.

## What Changes

- **Events.** The bot hands two families of events to handlers: `im` (`im:avatar`, `im:object`, `im:system`), an instant message to the avatar, and `sent:im`, an instant message the bot sent. A handler made for `im` gets all three subtypes.
- **Typed values.** An event's fields have types (`string`, `bool`, `time`, `uuid`, enums, `Avatar`, `Object`, `System`, `Group`). `$ev.FIELD` and `$params.NAME` put a value into a command as one argument that is never read again as text, and its type must be the type the command asks for.
- **The `handler` command**, taken by every interface and by the startup script:
  - `handler NAME event EVENT`, `handler NAME action COMMAND...`
  - `handler NAME param add PARAM [TYPE]`, `handler NAME param set PARAM VALUE...`
  - `handler NAME filter add LEFT ==|!= RIGHT`, `filter clear`, `filter remove N`
  - `handler NAME pause period DURATION`, `pause key VALUE...`, `pause start KEY...`, `pause reset`, `pause on EVENT KEY...`
  - `handler NAME rate period DURATION`, `handler NAME rate limit NUMBER`
  - `handler NAME enable`, `disable`, `delete`, `show`, and `handler list`
- **Dependent handlers.** A handler named `A:B` depends on `A` and runs only while both are enabled. `pause on` is a helper that makes one, so that an event other than the handler's own starts its pause.
- **Rate limit.** Every handler has one, 50 firings a minute unless set. A handler that reaches it is disabled until the operator enables it.
- **Actions.** An action is one command or several, carried out one at a time under an origin of its own: held to RLV as the bot's own doing, never the exempt command of `rlv mode override`. In this change an action may use `im` and the `pause start` and `pause reset` forms of `handler` on its own family. A handler for a `sent` event may not use `im`, since each message it sent would fire it again.
- **`im --type`.** `im` takes `--type autoresponse|regular|default` in front of the avatar. An `im` from a handler's action is an automatic response by default, any other `im` a plain one.
- **Autoreply is a handler.** The `autoreply` command stays as a short form: it sets up a handler named `autoreply` once and runs `handler` commands on it. After that the handler is one like any other and the operator may change it. The `[autoreply]` config table goes the same way.
- **BREAKING** (small): an `im` the operator sends while autoreply is off no longer starts the recipient's pause, since the dependent handler that starts it is off with autoreply.
- **BREAKING** (small): autoreply is switched off by its rate limit when it would answer more than 50 avatars within a minute, and stays off until `autoreply on`.

Not in this change, and left to later ones as `docs/events.md` lists them: the `request`, `chat`, `group`, `money` and other events; `sent:chat` and `sent:group`; lists and the `in` operator, `$friends`, `$groups` and `$me`; number comparisons and text tests; `accept $ev`; any command but `im` in an action; replacing `perms autoaccept`; casts and `lazy<string>`. Nothing of a handler is saved: the startup script sets handlers up at every start.

## Capabilities

### New Capabilities

- `bot-events`: the events the bot hands to handlers, their names and hierarchy, when each fires and what it carries, and the types of the values.
- `event-handlers`: the `handler` command, parameters, filters, pauses, dependent handlers, the rate limit, actions and the origin they run under, when a handler fires, and what the operator log says.

### Modified Capabilities

- `im-autoreply`: the setting becomes the handler `autoreply` and the `autoreply` command a short form over it; the pause no longer starts on an `im` sent while autoreply is off; the rate limit can switch autoreply off, and `autoreply status` says so.
- `message-send`: the IM command takes `--type`, and an automatic response goes out with IM dialog 20.
- `message-log`: an instant message sent as an automatic response is recorded as `im_auto`, whoever sent it; one sent as a plain message is `im_out`.
- `startup-script`: every `handler` command is a setting command.

## Impact

- `crates/russel-core/src/`: a new module for the events and their typed values and one for the handlers (registry, filter, pause, rate limit, compiled actions), both without I/O.
- `crates/russel-core/src/control.rs`: the `handler` command, `--type` on `im`, the usage text.
- `crates/russel-core/src/commands.rs`: `Origin::Handler`, the automatic-response form of `im` (`Grid`, `After::Im`, `SentIm`).
- `crates/russel-core/src/bot.rs`: raising `im` and `sent:im`, carrying out firings beside the startup script, the `autoreply` short form in place of `autoreply::Autoreply`, the `[autoreply]` table through the short form.
- `crates/russel-core/src/autoreply.rs`: the `Autoreply` struct goes; the duration form and the text check stay.
- `crates/russel-core/src/startup.rs`: `handler` among the setting commands.
- `crates/russel-xmpp`, `crates/russel-web`: no change of their own; they take the new command as they take any other. Their tests that name autoreply keep passing.
- `README.md`, `russelbot.example.toml`, `docs/events.md`, `docs/objects.md`, `docs/test-rig.md`.
- No new dependency and no new config key.
