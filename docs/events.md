# Events of the event system

This is a design document for the event system sketched in
`event_system.md`. It lists the events a handler could be made for: their
names, what each carries, when it would fire, and what in today's code it
comes from. The value types are in `docs/objects.md`.

The change `add-event-handlers` has built the first part of it. What that
part does is specified in `openspec/specs/bot-events` and
`openspec/specs/event-handlers`, and the README says how it is used under
"Event handlers". The change `add-pluggable-handlers` has added handlers
written in Rust, specified in `openspec/specs/bot-handlers`, and the first
event that is for them only. The change `add-placement-handler` has made
the placement such a handler, and has added the events it needs and the
ones it raises. The change `add-autoaccept-handler` has made auto-accept
such a handler too, and has added the `request` events it is handed; the
change `add-autoaccept-short-form` has removed that handler again and made
`perms autoaccept` a short form over scripted handlers and lists. The
change `add-scripted-requests` has made those events ones a scripted
handler can be made for, and has built the lists, `in` and `not in`, and
`accept $ev` and `decline $ev`; `openspec/specs/value-lists` specifies
the lists. The change `add-filter-comparisons` has built the rest of the
operators of "Filters", the comparisons of numbers and the tests on
text, and `$me`. The change `add-scripted-chat` has built the `chat`
events and `sent:chat`, the type `channel`, and `say`, `shout` and
`whisper` in an action. The change `add-scripted-group-chat` has built
the `group` events and `sent:group`, `to` of the family `sent` as an
`Avatar` or a `Group`, and `group chat` in an action. The change
`add-scripted-money` has built the `money` events, with the enum
`TransactionKind` and `party` as an `Avatar` or a `Group`. The change
`add-scripted-pay` has built `pay` in an action, the interface `handler`
of `payments.perms`, and `by` of the `money` events. The change
`add-scripted-dialogs` has built the `dialog` and `dialog_closed` events,
the dialog as a value, `contains` with a list on its left, and `dialog
answer $ev` and `dialog ignore $ev` in an action. The change
`add-session-events` has built the events of the avatar and its session,
`session`, `region`, `sit`, `attachment`, `friend` and `alert`, and has
opened `teleport` to the `handler` command. The change
`add-scripted-movement` has built `tp`, `sit`, `stand` and `home` in an
action, with the events of an action's movement held back from the
scripted handlers, and a command a handler gives that another handler
answers. The change `add-filter-expressions` has built expressions in a
filter, tests joined with `and` and `or`, and rebuilt the short form of
`perms` on them with one handler for a kind. The change
`add-presence-test` has built `is null`, `is not null` and `is` with a
type. The change `add-scripted-commands` has built `tplm`, `requesttp`,
`sendtp`, `touch`, `addfriend`, `group invite`, `attach`, `wear`,
`detach`, `anim` and `sound` in an action, with the `attachment` events
of an action's outfit held back from the scripted handlers. The change
`add-async-runtime` has built `sleep` in an action, with a written
duration or a value of the type `duration`, and `spawn` in front of a
command of an action, whose events stay held back until it has ended.
The change `add-lazy-fields` has built `lazy<T>` and the fields
`docs/objects.md`, "Lazy fields", names, with `quick()`, `get()`,
`must()` and `ready()`, the lookups behind them, filters and firings that
wait for a lookup, and an avatar compared by name with its name looked
up. The change `add-lazy-kept-lists` has made the lists the bot keeps,
`$friends` and `$groups`, lazy values: a test on one waits for the list
where it is not ready, with `quick()`, `get()` and `must()` after the
list, and `$friends.ready()` and `$groups.ready()` as `bool` values.
The change `add-handler-body-blocks` has built blocks: the lines after
`handler NAME action` up to `end`, nested to any depth, in the startup
script and in a body, written a line at a time with `rslbot ctl`, the
web console and XMPP, or whole with `handler NAME action -`; and every
form of `handler` that changes a handler as a command of an action, on
any handler (`event`, `action` with a block among them, `filter`,
`rate`, `pause`, `param PARAM` with `type` and `delete` as well as the
four writes, `enable`, `disable` and `delete`), carried out as the
operator's command with its words as written. `handler list`, `show`,
`param` alone and `param PARAM show` only answer, and stay the
operator's.
The change `add-me-state` has built `$me.state` and `$me.online`, read
as the event arrived as `$me` is, with the types the `state` event needs
in the table of types: the scalar `float` with its order, `Vector`, the
enum `Sitting` and `AvatarState`, whose `seat` is an `Object` with a lazy
`owner`. The change `add-moved-placement-events` has opened the `moved`
events and `placement` to the `handler` command, with `Location`, the
enums `PlacementMode` and `HeldSit` in the table of types, and the
movement commands refused to a handler for `moved`. The change
`add-lower-method` has given a `string` the method `lower()`, so that a
test, a pause key and an action read a text without regard to its
capitals. The change `add-nearby-avatars` has built `$nearby.avatars`,
the other avatars in the avatar's region, as a third list the bot keeps,
with its lookup (`Lookup::Nearby`), `$nearby.avatars.ready()` and
`View::nearby` for a handler written in Rust; RLV that hides the list
or an avatar in it makes the list unknown. The change
`add-state-handlers` has opened `state` to the `handler` command: a
handler for it reads `state` and `old` through their fields, and is
handed the event at a pace of its own (`rate pace`), the changes in
between folded into one. The change `add-avatar-arrival-events` has built
`avatar:arrived` and `avatar:left`, read off `$nearby.avatars`. The
change `add-timer-handlers` has built `timer`, which the scripted
handlers make for a handler for it each time its pace has passed. The
change `add-not-and-empty-tests` has built `not` and `!` in an
expression over a test or a bracket, with the three outcomes of a test
under it, and `is empty` and `is not empty` for a text, a list of values
and a list the bot keeps, with `View::friend_count`, `group_count` and
`nearby_count` for a handler written in Rust. The change
`replace-lists-with-variables` has made the lists variables: a
handler's parameters and the globals, with one set of forms, the types
`list<T>` and `set<T>`, and `$globals.NAME` (see "Variables"). The
change `add-variable-writes-and-parent` has let an action write a
variable, with `this` and `parent` in place of a handler's name inside
an action and `$parent.params.NAME` in a dependent handler (see
"Variables" and "Dependent handlers"). The change `add-nearby-objects`
has built `$nearby.objects`, the objects around the avatar, as a fourth
list the bot keeps with its `scan()`, and `placement` and `distance` of
an `Object` as lazy fields (see "The objects nearby"); the change
`add-object-lookups` has built `by_name()`, `by_uuid()` and `lookup()`
after it, and `into<Object>()` (see "The objects nearby, looked up").
Everything else here is design, for later changes.

Built:

- The events `im:avatar`, `im:object`, `im:system` and `sent:im`, with the
  fields their tables give, the families `im` and `sent` that stand for
  them, and `type` and `time` on each. `by` of `sent:im` is `operator` or
  `handler`.
- The seven `chat` events, with `sender` and `text`, and the family
  `chat` that stands for them. None fires for a line the avatar itself
  said, so the field `own` is not built, nor for a line RLV keeps from
  the avatar with `recvchat`, `recvemote` and their variants, nor for a
  chat type the bot does not know (see "`chat`: local chat the avatar
  heard").
- The `sent:chat` event, with `text`, `channel`, `auto` and `by`, for
  every line a `say`, `shout` or `whisper` command hands to the
  simulator. The family `sent` stands for it and for `sent:im`, and a
  handler made for it reads `to` and `channel` as fields that only one
  of the two carries.
- The `group:chat` and `group:notice` events, with `group`, `sender`
  and `text`, and on a notice `subject`, `attachment`, `offline` and
  `sent_at`, and the family `group` that stands for them. None fires for
  a line RLV blocks with `recvim`, nor for what the bot does not record
  as a group message: a line of a conference and the avatar's own line
  that the grid delivers back (see "`group`: group chat and notices").
- The `sent:group` event, with `to`, `text`, `auto` and `by`, for every
  line a `group chat` command hands to the simulator. The family `sent`
  stands for it too, and `to` of that family is an `Avatar` or a
  `Group`, narrowed by the subtype.
- The five `money` events, `money:received`, `money:spent`,
  `money:paid`, `money:failed` and `money:unconfirmed`, and the family
  `money` that stands for them, with `kind`, `amount`, `balance`,
  `party`, `object`, `text` and `code`: one for every transaction the bot
  records while it runs, when it learns the outcome, and none for what
  the transactions file does not get, for a row read back from it, nor
  on the way out (see "`money`: a transaction of the avatar"). `party` is
  an `Avatar` or a `Group` on all five. `by` is `operator` or `handler`
  on the record that settles a payment of the bot, and absent on every
  other.
- The `dialog:buttons` and `dialog:text` events, with `number`,
  `object`, `text`, `channel`, `kind` and `buttons`, and the family
  `dialog` that stands for them: one for every dialog the bot reads, when
  it begins to wait, whatever RLV holds. `$ev` is a `Dialog` in a
  handler for them (see "`dialog`: a script shows a dialog").
- The `dialog_closed:answered` and `dialog_closed:ignored` events, with
  `dialog`, `answer` and `by`, and the family `dialog_closed`: one for
  every dialog that is answered or ignored, whoever's command did it, and
  none for one that is replaced, dropped for the bound or lost with the
  session (see "`dialog_closed`: a dialog was answered or ignored").
- The `state` event, with `state` and `old`, each an `AvatarState` or
  absent, for every handler: a handler written in Rust is handed every
  one, a scripted handler at most one within its pace, `1s` unless
  `handler NAME rate pace DURATION` sets another, with the changes in
  between folded into one and `old` the state it was last handed (see
  "`state`: where the avatar is and how it sits"). A handler for it may
  move the avatar.
- The `timer` event, with `type` and `time` only, which the bot fires
  for no handler: the scripted handlers make one for a handler for it
  each time its pace has passed, `rate pace` as for `state`, and hand it
  to that handler alone (see "`timer`: a handler's pace has passed").
- The `moved:tp`, `moved:sit` and `moved:stand` events, with `by`,
  `handler`, `sender`, `to` and `object`, and the family `moved` that
  stands for them, for every handler: one for every movement command
  handed to the simulator, whoever gave it, an action's own among them
  (rule 5), handed over before the movement is done (see "`moved`: a
  command moved the avatar"). `to` is a `Location`; `sender` and
  `object` are `uuid` values. A handler for one of them is refused `tp`,
  `tplm`, `requesttp`, `sit`, `stand` and `home` by `enable`.
- The events of the avatar and its session, for every handler (see "The
  avatar and its session"): `session:login`, with `region`, and
  `session:lost`, with `reason`; `region:entered`, with `region`, and
  `region:left`; `teleport:arrived`, and `teleport:failed`, with
  `reason`; `sit:seated`, with `object` and `requested`, `sit:stood`, and
  `sit:failed`, with `reason`; `attachment:attached` and
  `attachment:detached`, with `item` and `point`; `attachments_restored`,
  with `missing` and `compared`; `friend:begun`, `friend:ended`,
  `friend:online` and `friend:offline`, with `avatar`; and `alert`, with
  `text`. The families `session`, `region`,
  `teleport`, `sit`, `attachment` and `friend` stand for them, and a
  handler made for one reads a field that only some of its events carry
  as an optional one. None carries `by`.
- The `placement` event, which the handler that holds the placement
  raises, with `mode`, a `PlacementMode`, `location`, a `Location`, and
  the held sit state as `sit`, a `HeldSit`, and `seat`, a `uuid`; and the
  `placed` event, which it raises too. The `handler` command accepts
  both, and a handler for `placement` may move the avatar. The first
  `placement` of a run comes before any handler of the startup script is
  enabled (see "`placement` and `placed`: what the bot holds").
- The seven `request` events, with what a `Request` of
  `docs/objects.md` carries: as typed values for a handler written in
  Rust, and with the fields of its table for a scripted handler (see
  "`request`: something asks the avatar for an answer"). The family
  `request` stands for them, and a handler made for it reads every field
  of the seven, one that only some of them carry as an optional one.
- Lazy fields: the names of an `Avatar`, a `Group` and an `Experience`,
  the `owner` of an `Object` and `name` and `person` of a `Sender`
  (`person` a `lazy<Avatar?>`, ready with null for the grid and a
  group's object), ready where the event carries the value or the bot has learned it, and
  otherwise looked up when a handler reads them, each lookup within 5
  seconds and once for an event. A scripted handler reads them with a
  method or as `get()`, its filter waiting in the order of its events; a
  handler written in Rust is handed what they are ready with and can
  have the bot look one up (`Act::Lookup`, `View::looked_up`).
- Of "What a handler sees": rules 1, 3, 4 and 5, for these events, and
  rule 2 for the `request` events. Of the
  exceptions to rule 5, `by` of `sent:im` and of `moved`, that `state`
  always fires, that an event a handler written in Rust raises goes
  to every handler that wants it, that the `money` event of a
  handler's payment fires, with `by` as `handler`, that the
  `dialog_closed` event of a handler's answer or ignore fires, with `by`
  as `handler`, and that the events of the avatar and its session fire
  whatever caused them, as `state` does, but for the `teleport`,
  `region` and `sit` events of an action's movement, which are held back
  from the scripted handlers (rule 5), and that a `timer` event is
  nobody's doing and is handed to its one handler.
- `tp LOCATION`, `tp POSITION [REGION...]`, `tp X Y [Z] [REGION...]`,
  `sit OBJECT`, `sit ground`, `stand` and `home` in an action: carried
  out and answered as the operator's commands of those names, `tp` when
  the avatar has arrived or the teleport has failed and `sit` on an
  object when the simulator has seated the avatar or refused; held to
  RLV as what the bot does by itself. The first argument of a `tp` picks
  its form by its type: a `Location` value is the whole place, with
  nothing after it; a `Vector` value is the position, then the region;
  otherwise X and Y are each written out or a `float` value, and the
  third argument is Z when it is a number written out or a `float`
  value. `enable` checks the types (`add-tp-to-values`). The region is
  words written out or `string` values; a region without Z goes at the
  avatar's height. A `tp` that a firing comes to while a teleport is
  under way waits until it has arrived or failed (`View::teleporting`). A seat is a UUID written out, `ground`, or an
  `Object` value. A `tp`, a `sit`, a `stand` and an `accept $ev` of a
  teleport offer of an action put the bot in manual mode; `home` puts it
  in holding mode, and is answered by the handler that holds the
  placement, which is told that the command is a handler's.
- `tplm ITEM`, `requesttp AVATAR [WORD...]`, `sendtp AVATAR [WORD...]`,
  `touch OBJECT [--prim NAME] [--face N] [--at U,V]`, `addfriend AVATAR [WORD...]`,
  `group invite GROUP AVATAR`, `attach ITEM [BODY PART...]`, `wear
  ITEM`, `detach WHAT...`, `anim play ITEM`, `anim stop ITEM` and `sound
  ITEM` in an action: carried out and answered as the operator's
  commands of those names, `tplm` on arrival, `attach` when the object
  shows and `detach` when it is gone; held to RLV as what the bot does by
  itself. An avatar is a word written out or an `Avatar` value, sent on
  by its UUID; a message is words written out and `string` values; a
  group is given as `group chat` takes it; an object is a UUID written
  out or an `Object` value; an item is a word written out, a path or a
  UUID, or a `uuid` or `Item` value, never a `string`. The options of
  `touch`, a body part, a `detach` by point or kind and `play` or `stop`
  are written out; `--prim NAME` among them is handed on in the request,
  and the `touch` command finds the prim, so that a firing waits for the
  prims' names and refuses a name no prim or several share as the
  operator's command does. An `Object` or an `Item` without a UUID gives the
  firing up. `tplm` and `requesttp` put the bot in manual mode. The
  flight of `tplm` holds back what that of `tp` does; those of `attach`,
  `wear` and `detach` hold back the `attachment` events (rule 5).
- `pay` in an action, for the interface `handler` of `payments.perms`,
  refused by `enable` in a handler for a `money` event other than
  `money:received`; a handler's `pay` waits its turn while a payment is
  under way.
- `dialog answer $ev LABEL [INDEX]` and `dialog ignore $ev` in an
  action, in a handler for a `dialog` event: carried out as the
  operator's `dialog answer` and `dialog ignore` for the dialog's number,
  held to RLV as what the bot does by itself; a firing dropped when its
  dialog no longer waits; refused by `enable` in a handler for a
  `dialog_closed` event.
- `ding FILE SINK [SINK...]` in an action: carried out and answered as
  the operator's `ding`, which plays a sound file of the config's
  `sounds_dir` once on each sink, `local` (the default audio device of
  the bot's machine) or `web` (the open pages of the web interface).
  FILE is written out or a `string` value, a template among them, and is
  checked against the directory when the ding is carried out: a name with
  no `/` or `\`, not starting with `.`, ending `.wav`, `.ogg` or `.oga`
  in any case, of a file of at most 8 MiB. The sinks are written out and
  read when the action is set; a sink that is a `$` value, an unknown
  one or none at all is refused there. It needs no grid and is not held
  to RLV. Unlike the other commands of an action, a ding that plays is
  written to the operator log, as `handler NAME: dinged FILE: SINKS`,
  so that a sound heard can be traced to the handler that made it.
- The `--type` option of `im`, with its three values.
- Of "Filters": every operator of the table of "Operators". Tests with
  `==` and `!=`, a union on the left among them when the right side is a
  `$` value of one of its members; `in` and `not in`, with a value
  or a list of values on the left and, on the right, a variable that is a
  list or a set or a list the bot keeps, `$friends` and `$groups`; `<`, `<=`, `>` and
  `>=` for the types that have an order and that an event or a parameter
  carries, `int`, `amount`, `channel`, `duration` and `time`; `contains`,
  `starts`
  and `ends`, each alone or after `not`, with an empty text on the right
  refused when it is written and holding under no operator when a `$`
  value gives it; `contains` and `not contains` with a list of values on
  the left, which ask whether one of its values equals the right side;
  `is empty` and `is not empty` with a text, a list of values or a list
  the bot keeps on the left, the one place such a list stands but the
  right of `in`; `filter add`, `filter expression` with `and`, `or`,
  `&&`, `||`, brackets, and `not` and `!` before a test or a bracket,
  `filter remove N` and `filter clear`; the three outcomes of a test, of
  which "not decided" stays so under `not`; a written right side read as the
  left side's type; a test on an absent field, or on a list the bot does
  not know, that never holds; the filter before the pause; the pause
  looked at when the firing's turn comes; the checks of `enable`, those
  of each variable a handler reads among them; a handler's structure
  changed only while it is disabled.
- `lower()`, the method of a `string`, on either side of a test, in a
  pause key and in an action, after a field, a method of a lazy field and
  `$params.NAME`; a written word with a capital against a side that ends
  with it refused by `enable` (`docs/objects.md`, "Order and text").
- Variables: a handler's parameters, `handler NAME param PARAM FORM`, and
  the globals, `global NAME FORM`, read as `$params.NAME` and
  `$globals.NAME`, of a type from the start, `list<T>` and `set<T>` among
  them (`docs/objects.md`, "Lists"; "Variables" below).
- `$me`, the bot's own avatar, with the fields of an `Avatar`
  (`docs/objects.md`, "`$me`"), and `amount` as a type of a parameter.
- `accept $ev` and `decline $ev` in an action, carried out as the
  `accept` and `decline` commands, which never pay; a firing dropped when
  its request no longer waits; the rules of `perms autoaccept` asked
  before the scripted handlers.
- `say`, `shout` and `whisper` in an action: their words, written out or
  `string` values, joined into one line. The first written word of `say`
  is read as the chat bar reads it, for a channel or a volume, and `//`
  is refused; no `$` value is read that way. A handler for a `sent` event
  uses none of them, nor `im`.
- `group chat` in an action: the group written out, as the operator
  writes it, or a `$` value of the type `Group`, and the words, written
  out or `string` values, joined into one line. No word of the text is
  read for a group, and no other form of `group` is for an action. A
  handler for a `sent` event does not use it.
- "Dependent handlers" and "Rate limit" as they stand.
- "The `autoreply` short form" as it stands, the `[autoreply]` table of
  the config with it.
- Of "The questions, as settled": pauses (2), an origin of its own for a
  handler's commands (3), the rate limit (4), typed arguments for `im`,
  `say`, `shout`, `whisper`, `accept`, `decline`, `handler NAME pause
  start` and `handler NAME pause reset` (5), answering a request (6), and
  actions of several commands with `try` (7). `group chat` in an action
  takes a `Group` and `string` values the same way.
- That an action pays nothing: `pay`, `prices` and `payees` are no
  commands of an action, and `accept $ev` pays no fee.

Not built: every other event of this document, a line of a conference
as a `group:chat` event and `session:logout` among them; a threshold or
a distance for `state`; a `Location` and a `Vector` as an argument of a
command but the place of a `tp`; a `float` as an argument of a command
but a coordinate of a `tp`, as text and as the type of a list; a
`Location` written out; an `AvatarState` as the place of a `tp`; an `int`
as a coordinate;
the volume of a `sent:chat`; a notice's attachment as an `Item`;
`state` and `online` of an avatar other than `$me`; any command but `im`, `say`, `shout`,
`whisper`, `group chat`, `group invite`, `accept`, `decline`, `pay`,
`dialog answer`, `dialog ignore`, `tp`, `tplm`, `sit`, `stand`, `home`,
`requesttp`, `sendtp`, `addfriend`, `touch`, `attach`, `wear`, `detach`,
`anim`, `sound` and the two `handler` forms in an action; a dialog
named in an action other than by `$ev`; and
what "The changes" lists as waiting.

One thing the built part settles that this document leaves open: an
avatar written by name is compared with the name the event carries, and
where the bot does not know that name (the owner of an object, the
recipient of an `im` to a UUID) the name is looked up when no element
was equal by UUID; where the lookup fails the test does not hold,
whatever its operator.

Each event is marked:

- **raised**: the bot already reads this from the grid and acts on it, so
  the event needs only a place to be handed to the handlers;
- **inside**: the session knows it and tells nobody, so it needs a new
  `SessionEvent` or a new line in the bot;
- **new**: nothing in the bot tracks it yet.

## Names

An event's name is a path of words joined with `:`, from the family to the
most specific type. A handler made for a name gets that event and every
event below it: `handler x event request` gets `request:tp`, and
`handler x event im` gets `im:avatar`, `im:object` and `im:system`.

```
im            avatar | object | system
chat          say | shout | whisper | owner | region | direct | debug
group         chat | notice
request       tp | tprequest | friend | inventory | group | script | experience
dialog        buttons | text
dialog_closed answered | ignored
money         received | spent | paid | failed | unconfirmed
sent          im | chat | group
moved         tp | sit | stand
placement
placed
session       login | lost | logout
region        entered | left
teleport      arrived | failed
sit           seated | stood | failed
attachment    attached | detached
friend        begun | ended | online | offline
avatar        arrived | left
state
alert
timer
```

What the bot itself sends is under `sent`, not under `im` and `chat`, and a
closed dialog is not under `dialog`. Otherwise a handler made for `im` would
be handed the instant messages its own action sends, and one made for
`dialog` would fire again when the dialog is answered.

## What every event has

| Field | Type | Notes |
|---|---|---|
| `type` | `string` | The full name, such as `request:tp` |
| `time` | `time` | When the bot learned of it |

## What a handler sees

These rules are decided. They say what an event stands for, and each
matches something the bot already does for the operator.

1. **What the avatar's user would see.** An event fires after RLV has had
   its say. An instant message that `recvim` blocks is recorded today as
   `(blocked by RLV: ...)` and answered with the RLV reply
   (`Bot::im_received`); it would fire no `im` event at all.
2. **What the simulator has confirmed.** A `request` fires once the bot
   knows who is behind it or has given up asking, as the auto-accept rules
   wait today (`commands::Undecided`). An owner the request only claims is
   never in `sender.person`. What it waited for and did not get, the
   owner, the owner's name or the experience's name, counts as a lookup
   that failed for the event: no handler asks for it again.
3. **At once, where nothing has to be confirmed.** `im` and `chat` fire when
   the message arrives, not when its names are settled up to five seconds
   later. `sender.name` is ready, since the message carries it;
   `sender.display_name` is ready only where the bot knows it already.
   Such a field is a `lazy<T>`, which a handler waits for, with `get()`,
   `must()` or no method, or reads as it is, with `quick()`:
   `docs/objects.md`, "Lazy fields", has the type and marks every lazy
   field as `lazy<T>`. The event fires at once all the same; what waits
   is the filter or the firing that reads the field.
4. **Live only, unless asked.** A message stored while the avatar was
   offline carries `offline = true`. Today's autoreply does not answer one.
5. **Not the handlers' own doing.** What a handler's action causes fires no
   event to any handler, with these exceptions:
   - The `sent` events fire, and say whose doing it was in `by`. So do
     the `moved` events, for a movement command that was handed to the
     simulator: a handler that holds the avatar somewhere has to tell
     its own teleport from the operator's. A `moved` event of an action's
     command names the handler in `handler` too. A handler for a `moved`
     event moves nothing: `enable` refuses it `tp`, `tplm`, `requesttp`,
     `sit`, `stand` and `home`, so that no movement fires a movement
     again.
   - `state` always fires. It says what is, not what was done, and a
     handler that holds the avatar somewhere has to see where its own
     command left it. So do the events of the avatar and its session
     (`session`, `region`, `teleport`, `sit`, `attachment`, `friend` and
     `alert`), which say what the simulator confirmed, with one
     exception: while a `tp`, a `tplm` or a `sit` on an object of an
     action, or its `accept $ev` of a teleport offer, waits for its
     answer, the `teleport`, `region` and `sit` events that fire are held
     back from the scripted handlers, the one of its outcome among them;
     and so is the next `sit:stood` after such a command, or a `stand` of
     an action, took the avatar off a seat. While an `attach`, a `wear`
     or a `detach` of an action waits for its answer, the `attachment`
     events that fire are held back in the same way. That keeps an
     action from firing itself, or another scripted handler, through the
     movement or the change of outfit it began. A handler written in Rust
     is handed them all: the one that holds the placement has to see
     every movement. What comes after a command was answered is handed
     on: the teleport that follows a `requesttp`, the dialog a touched
     object shows. No command of an action ends a friendship. The
     `avatar` events always fire too: another avatar comes and goes by
     its own doing, whatever a handler sent it before, a teleport offer
     among it.
   - The `money` event of a payment that a handler's `pay` made fires,
     with `by` as `handler`. A handler for a `money` event other than
     `money:received` may not pay, so that no payment fires a payment
     again.
   - The `dialog_closed` event of a dialog that a handler's `dialog
     answer` or `dialog ignore` closed fires, with `by` as `handler`. A
     handler for a `dialog_closed` event uses neither command, since the
     dialog it tells of is closed; what a script sends back after an
     answer is a new `dialog` event, which the rate limit bounds.
   - An event that a handler written in Rust raises goes to every handler
     that wants it. A scripted handler raises none.
   - A `timer` event is nobody's doing: no action causes one, and none
     is held back. The scripted handlers make it for the one handler
     whose pace has passed and hand it to that handler alone.

## Messages

### `im`: an instant message to the avatar

| Type | Fires for | Viewer | Status |
|---|---|---|---|
| `im:avatar` | A plain instant message of an avatar | `IM_NOTHING_SPECIAL` (0) | raised |
| `im:object` | An instant message of a script (`llInstantMessage`) | `IM_FROM_TASK` (19) | raised |
| `im:system` | A plain instant message with no sender | `IM_NOTHING_SPECIAL` (0), nil agent | raised |

| Field | Type | Notes |
|---|---|---|
| `sender` | `Sender` | Narrowed by the subtype: an `Avatar` on `im:avatar`, an `Object` on `im:object` (its `uuid` may be absent; its `owner` is lazy, ready with the owner the message names and otherwise asked of the simulator), a `System` on `im:system` |
| `text` | `string` | |
| `offline` | `bool` | Stored while the avatar was offline |
| `sent_at` | `time?` | When a stored message was sent |

In the code: `SessionEvent::InstantMessage` with `session::Message`
(`kind` is `im` or `object`), `Bot::im_received`.

No `im` event fires for the instant-message traffic the bot does not record:
typing notices (41, 42), another viewer's or bot's automatic response
(`IM_DO_NOT_DISTURB_AUTO_RESPONSE`, 20), and the offers and session lines
that are events of their own below. Leaving 20 out is what stops two bots
from answering each other forever.

### `chat`: local chat the avatar heard

| Type | Fires for | Viewer | Status |
|---|---|---|---|
| `chat:whisper` | | `CHAT_TYPE_WHISPER` (0) | built, for every handler |
| `chat:say` | | `CHAT_TYPE_NORMAL` (1) | built, likewise |
| `chat:shout` | | `CHAT_TYPE_SHOUT` (2) | built, likewise |
| `chat:debug` | A script's error or debug line | `CHAT_TYPE_DEBUG_MSG` (6) | built, likewise |
| `chat:region` | Region-wide chat of a script | `CHAT_TYPE_REGION` (7) | built, likewise |
| `chat:owner` | `llOwnerSay` of an object the avatar owns | `CHAT_TYPE_OWNER` (8) | built, likewise |
| `chat:direct` | `llRegionSayTo` the avatar | `CHAT_TYPE_DIRECT` (9) | built, likewise |

| Field | Type | Notes |
|---|---|---|
| `sender` | `Sender` | `CHAT_SOURCE_AGENT`, `CHAT_SOURCE_OBJECT` or anything else as `System`. An object's `owner` is the one the simulator gives, read as an `Avatar`: chat does not say whether a group owns the object. The sender is narrowed on none of the seven: the kind is the simulator's word |
| `text` | `string` | The line as it was said |

In the code: `SessionEvent::Chat`, `session::chat_kind`, `events::chat`,
`Bot::chat_heard`. Typing notices and chat marked not audible are dropped
in the session and fire nothing.

Decided, and built: no `chat` event fires for

- **what the avatar itself said.** The simulator sends the avatar's own
  chat back to it, and the message log records it. That line is no
  event: `sent:chat` stands for it. A field `own`, which this document
  gave the event once, would have a handler for `chat` with the action
  `say hi` answer itself until its rate limit disabled it, and telling a
  handler's echo from the operator's would mean matching what comes back
  against what was said, by text and time. Dropping every line of the
  bot's own avatar needs no matching and loses nothing;
- **a line RLV keeps from the avatar** (rule 1): `recvchat` and
  `recvchatfrom` hide what is no emote, `recvemote` and `recvemotefrom`
  an emote, by the speaker's UUID and, for the `from` forms, by the
  owner of an object that speaks (`rlv::Limits::hears`). `chat:owner`
  and `chat:direct` are never hidden. The message log records a hidden
  line as it was said;
- **a line of a chat type the bot does not know**, recorded as `type-N`.

`chat:owner` is also where RLV commands arrive. The bot hands a line that
starts with `@` to RLV as well as recording it (`Bot::rlv_heard`), and a
handler sees it as chat like any other, after RLV has had it.

### `group`: group chat and notices

| Type | Fires for | Viewer | Status |
|---|---|---|---|
| `group:chat` | A line of the chat session of a group the avatar is in | `IM_SESSION_SEND` (17) | built, for every handler |
| `group:chat` | A line of a conference | `IM_SESSION_SEND` (17) | not built: the bot drops it |
| `group:notice` | A group notice | `IM_GROUP_NOTICE` (32) | built, for every handler |

| Field | Type | Notes |
|---|---|---|
| `group` | `Group` | With the name the bot knows for it: lazy, and not ready for a notice of a group the bot does not list (`docs/objects.md`, "Lazy fields"). For a conference, were it built, the session's id with no name |
| `sender` | `Avatar?` | Absent where a notice does not give the sender's UUID, or a line names nobody |
| `text` | `string` | |
| `subject` | `string?` | On `group:notice`: the notice's subject, absent for a notice without one |
| `attachment` | `string?` | On `group:notice`: the name of the item attached to it, absent for a notice without one |
| `offline` | `bool` | On `group:notice`: stored while the avatar was offline |
| `sent_at` | `time?` | On `group:notice`: when a stored notice was sent, as an `im` event has it beside `offline`. Without it a handler could not tell a notice of an hour ago from one of last week |

The family `group` has the fields of both, those of a notice as fields
that are absent on a line of chat.

In the code: `SessionEvent::GroupChat`, `SessionEvent::GroupNotice`,
`grouplog::GroupMessage`, `commands::GroupFiring`, `events::group`,
`Bot::take_group_messages`. The event's `time` is when the bot took the
message; the record's time is `sent_at` for a stored notice.

Decided, and built: no `group` event fires for

- **a line RLV blocks** (rule 1): under `recvim` and `recvimfrom` a line
  of group chat is recorded as `(blocked by RLV: ...)`
  (`rlv::Limits::recv_group`), and no handler is handed it. The record
  does not say that it was blocked, so the commands keep what is to fire
  beside the records. A notice is never blocked;
- **what the avatar itself said.** A grid delivers the avatar's own line
  back, and the session drops it: the line is recorded once, as
  `chat_out`, and `sent:group` stands for it, as `sent:chat` stands for
  the avatar's own local chat;
- **what the bot does not record**: a line of a conference, typing
  notices, and the grid's messages about who is in a session. A
  conference is still in the table above: an event for a line the log
  does not have would be the first of its kind, so it waits for the
  conferences themselves.

### `sent`: what the bot sent

| Type | Fires for | Status |
|---|---|---|
| `sent:im` | An instant message the bot sent an avatar | built (`commands::SentIm`, the `im_out` and `im_auto` records) |
| `sent:chat` | A line of local chat a `say`, `shout` or `whisper` command handed to the simulator | built (`commands::Said`, noted by `Commands::speak`) |
| `sent:group` | A line a `group chat` command handed to the simulator, in a group's chat | built (`commands::GroupFiring::Said`, the `chat_out` records, `events::sent_group`) |

| Field | Type | Notes |
|---|---|---|
| `to` | `Avatar \| Group ?` | Narrowed by the subtype: an `Avatar` on `sent:im`, a `Group` on `sent:group`, absent on `sent:chat`. In a handler for the family it is the union, whose `kind` says which and which `to.Avatar` and `to.Group` narrow |
| `text` | `string` | On `sent:chat`, the line as it went out: after RLV has shortened it |
| `channel` | `channel?` | On `sent:chat`: the channel the line was said on. A line RLV redirects to two channels is two events |
| `auto` | `bool` | Sent as an automatic response (IM dialog 20); always `false` on `sent:chat` and `sent:group` |
| `by` | `SentBy` | `operator`, `handler`, `rlv`, `bot`. On `sent:chat` and `sent:group`, `operator` or `handler` |

Built: `sent:im`, `sent:chat` and `sent:group`. A refused line fires no
`sent:chat`, and neither does chat that no command said: the bot's
replies to RLV queries and its answers to dialogs. The volume is no field
yet. A `sent:group` fires when the line is handed to the simulator: for
one that waited while the bot entered the group's session, when the grid
has let the avatar in, and never for a refused one.

Decided, and built: `to` of the family `sent` is one field, the union,
and not two fields `to` and `group`. A handler for the family that used
`$ev.to` as an avatar, in a test, a pause key or a `pause start`, is
refused by `enable` since `sent:group` was built; `sent:im` in its place,
or `$ev.to.Avatar`, keeps it as it was.

`sent:im` is what lets a handler keep today's rule that the operator's own
`im` to an avatar starts that avatar's autoreply pause again (see "Dependent
handlers").

Decided: an `im` that a handler's action sends is automatic by default, so
its `auto` is true and it goes out with IM dialog 20. The `--type` option
of `im` overrides that, and lets the operator send an automatic message by
hand. Its values:

| `--type` | The message goes out as |
|---|---|
| `autoresponse` | An automatic response, IM dialog 20 (`IM_DO_NOT_DISTURB_AUTO_RESPONSE`) |
| `regular` | A plain instant message, IM dialog 0 (`IM_NOTHING_SPECIAL`) |
| `default` | `autoresponse` in a handler's action, `regular` anywhere else. An `im` with no `--type` is the same |

## Requests

### `request`: something asks the avatar for an answer

| Type | Fires for | Viewer | Status |
|---|---|---|---|
| `request:tp` | A teleport offer | `IM_LURE_USER` (22) | built, for every handler |
| `request:tprequest` | An avatar asks to be teleported to the bot | `IM_TELEPORT_REQUEST` (26) | built, likewise |
| `request:friend` | A friendship offer | `IM_FRIENDSHIP_OFFERED` (38) | built, likewise |
| `request:inventory` | An inventory offer of an avatar or an object | `IM_INVENTORY_OFFERED` (4), `IM_TASK_INVENTORY_OFFERED` (9) | built, likewise |
| `request:group` | An invitation into a group | `IM_GROUP_INVITATION` (3) | built, likewise |
| `request:script` | A script asks for permissions | `ScriptQuestion` | built, likewise |
| `request:experience` | A script asks the avatar into an experience | `ScriptQuestion` naming an experience | built, likewise |

The event is a `Request` (see `docs/objects.md`) with the fields every event
has. It can be passed to `accept` and `decline` as it is. Its `sender` is
narrowed on the subtypes as `docs/objects.md` says.

In the code: `SessionEvent::TeleportOffer`, `TeleportRequested`,
`FriendshipOffered`, `InventoryOffer`, `GroupInvitation`,
`PermissionRequest`; `perms::Request`; `perms::Waiting`. The event itself
is `events::Request`, built by `events::request` from the request that
waits, and handed out by `Bot::take_arrivals` for each
`commands::Arrival`.

A request gets its number only when it begins to wait, so the event fires
after the request has joined the waiting ones, and a handler's `accept`
takes it out again. A script that asks for a permission the bot never grants
(to take money, among others) is turned down before it becomes a request and
fires nothing.

Decided, and built:

- **One event for every request that begins to wait**, once the bot knows
  who is behind it or has given up asking (rule 2). The operator log says
  that the request waits only when the handlers have had the event and
  have acted on it, and only if it still waits then. A module hears of
  the waiting requests after that too.
- **None for a request that does not begin to wait.** That is one RLV has
  the bot drop (`tplure`, `tprequest`, `denypermission`), one RLV has the
  bot accept (`accepttp`, `accepttprequest`, a script that asks only for
  what `acceptpermission` grants), and a teleport offer that answers a
  `requesttp`. If such an acceptance cannot be carried out, the request
  begins to wait after all, and its event fires.
- **None a second time.** A request that waits again after an `accept`
  could not be carried out keeps its number and fires nothing.
- **None for a request that is gone when its turn comes**: a newer one of
  the same avatar or script took its place in the same pass, or the
  session ended.
- **`granted` on `request:script`**: the permissions RLV has the bot grant
  whatever a handler decides, which are `attach` and `controls` while
  `acceptpermission` is in force. A handler that decides by permissions
  leaves them out.
- **For the `handler` command too.** `handler x event request:tp` and
  `handler x event request` make a handler, whose filter reads the
  fields of the table in `docs/objects.md` and whose action answers the
  request with `accept $ev` or `decline $ev`. In the code: the eight
  rows of `events::EVENTS`, `Event::record` for an `Event::Request`, and
  `scripted::Answer`, which keeps beside the record what the `accept` or
  `decline` command names the request by (`events::Request::command_words`,
  which the handler that holds the rules uses too).
- **The rules are scripted handlers.** Since `add-autoaccept-short-form`
  the handlers of the `perms autoaccept` rules are scripted handlers and
  take their turn in the order the handlers were made; the rules of the
  config and the `perms` commands at the head of the startup script make
  theirs first. An `accept` takes the request out of the waiting ones. A firing whose request no
  longer waits when its turn comes is dropped before its pause is looked
  at, without a line and without counting towards the rate limit
  (`handler::View::waits`). So are the firings of a second scripted
  handler for a request the first one answered.
- **A scripted handler's answer is the handler's line.** `handler NAME:
  <request>: accepted` or `: declined`, written when the answer has come;
  the commands write no `control:` line for it, and the bot none that
  the request waits.

### `dialog`: a script shows a dialog

| Type | Fires for | Viewer | Status |
|---|---|---|---|
| `dialog:buttons` | `llDialog` | `ScriptDialog` | built, for every handler |
| `dialog:text` | `llTextBox` | `ScriptDialog` with the one button `!!llTextBox!!` | built, likewise |

The event is a `Dialog` (see `docs/objects.md`) with the fields every
event has: `number`, `object`, `text`, `channel`, `kind` and `buttons`.
It can be passed to `dialog answer` and `dialog ignore` as it is.

In the code: `SessionEvent::Dialog`, `dialogs::Event::Began`,
`module::Change::DialogBegan`. The event itself is `events::DialogShown`,
built by `events::dialog` from a `dialogs::Dialog`, and fired by
`Bot::fire_dialogs`.

Decided, and built:

- **One event for every dialog the bot reads**, when it begins to wait,
  whatever RLV holds (a viewer shows a dialog under `recvim` and
  `recvchat` too) and without asking the grid anything. A menu sent
  again on the same channel fires again, for its new number.
- **Before the modules are told.** The bot takes the dialogs' events
  where it has read a dialog and after every command it carried out, the
  operator's and a handler's, fires the handlers' event and lets them go
  on; `Bot::pass_changes` tells the modules from what it kept, in the
  order it happened, as before.
- **`object`** has the object's UUID and name, `claimed_owner` as the
  dialog names the owner, and `owner` only where the dialog carries the
  owner's UUID: an `Avatar` when the dialog gives a first name, a `Group`
  otherwise. A simulator that leaves the owner's UUID out leaves
  `$ev.object.owner` absent, so that a test on it does not hold and the
  dialog waits for the operator.
- **`buttons`** is a list of `string`: the labels in the dialog's order,
  none for a text box. `$ev.buttons contains Yes` asks whether one of
  them is `Yes`.
- **For the `handler` command.** `handler x event dialog:text` and
  `handler x event dialog` make a handler, whose action answers the
  dialog with `dialog answer $ev LABEL [INDEX]` or closes it with
  `dialog ignore $ev`. Those are carried out as the operator's commands
  for the dialog's number in digits, the one form of `<which>` that can
  name no other dialog, held to RLV as what the bot does by itself. The
  line the commands write starts with `handler`; a refused one is the
  handler's line, with its name.
- **A firing whose dialog no longer waits** when its turn comes is
  dropped before its pause is looked at, without a line and without
  counting (`handler::View::dialog_waits`): another handler or the
  operator answered it, or a newer dialog of the object and channel took
  its place.

### `dialog_closed`: a dialog was answered or ignored

| Type | Fires for | Status |
|---|---|---|
| `dialog_closed:answered` | `dialog answer`, the operator's, the dialogs contact's of the XMPP gateway, the page's or a handler's | built, for every handler |
| `dialog_closed:ignored` | `dialog ignore`, likewise | built, likewise |

| Field | Type | Notes |
|---|---|---|
| `dialog` | `Dialog` | The dialog as its `dialog` event told of it |
| `answer` | `string?` | What was sent; absent for an ignored dialog. The empty text a text box was answered with is an answer |
| `by` | `SentBy` | `handler` for a handler's command, `operator` for any other |

In the code: `dialogs::Event::Closed`, with whose command it was
(`commands::Origin::sent_by`), `dialogs::Closing`, `events::DialogClosed`.
A dialog that is replaced by a newer one, dropped for the bound or lost
with the session closes without an event, as it does for the modules,
and so does an answer that is refused. `$ev` is an `event` here, and the
dialog is `$ev.dialog`: a handler for `dialog_closed` answers no dialog.

## Money

### `money`: a transaction of the avatar

| Type | Fires for | Status |
|---|---|---|
| `money:received` | The avatar was paid | built, for every handler |
| `money:spent` | The avatar paid, and not by the bot's `pay` | built, for every handler |
| `money:paid` | The bot's payment, confirmed; a group's fee the grid reports as paid | built, for every handler |
| `money:failed` | A transaction the grid reports as failed | built, for every handler |
| `money:unconfirmed` | The bot's payment, neither confirmed nor refused in time | built, for every handler |

| Field | Type | Notes |
|---|---|---|
| `kind` | `TransactionKind` | The record's kind, which is the last word of the event's name. A handler for the family tests it more readily than `type`, a `string` |
| `amount` | `amount` | The sum. The grid sends 32 bits with a sign, of which the bot takes the absolute value: the one value above `payments::MAX_AMOUNT` reads as that maximum |
| `balance` | `int?` | The balance the grid reported with it; absent on `money:unconfirmed`, which no report answered |
| `party` | `Avatar \| Group ?` | Who paid or was paid: for a payment to an object, its owner. Absent where the record names nobody, such as a fee for an upload. `party.kind` says which of the two it is, and `party.Avatar` and `party.Group` narrow it, as with `to` of the family `sent` |
| `object` | `Object?` | On `money:paid`, `money:failed` and `money:unconfirmed` of a payment of the bot to an object only: its `uuid` and `name` as the record has them, and the `party` as its `owner`. Absent on every other `money` event, a payout from an object among them |
| `text` | `string` | The record's text: the grid's line, with the payer's description after a `:` (`Jane Doe paid you L$5: for the hat`) |
| `code` | `int` | The grid's number for the kind of transaction, the record's `type`: 5001 for a gift, 5008 for a payment to an object, 1004 for a group's fee |
| `by` | `SentBy?` | Whose command the payment was, on the record that settles a payment of the bot: `operator` for one given through `ctl`, `xmpp` or `web`, a group's fee among them, and `handler` for the `pay` of an action. Absent on every other `money` event, a `money:spent` that confirms a payment late among them. The transactions file has no column for it |

Every one of the five events has these fields and `type` and `time`, and
so does the family `money`. `time` is the record's: when the bot learned
the outcome.

Names: the `name` of an avatar in `party` is ready when the bot knows it
as the event fires: the login name a payment of the bot found for whom
it pays, or a name the bot has looked up before. Its `display_name` is
ready only when the bot has looked it up before. The `name` of a group
is ready only when the group is one of the avatar's groups. The record
that is written to the transactions file up to five seconds later has
the names the lookup found. These names are lazy (`docs/objects.md`
marks them `lazy<string>`): a handler that wants the payer's name waits
for it with `get()`, and `$ev.party in $params.trusted` looks the name
up where the set holds the payer by name.

In the code: `SessionEvent::Money`, `txlog::Transaction`, `txlog::Kind`,
`events::Money`, `events::money`, `Bot::take_transactions`,
`Module::transaction`.

Decided, and built: one `money` event fires for every transaction the bot
records (see `openspec/specs/transaction-log`), with or without a
`[payments]` table. It fires at once, as rule 3 of "What a handler sees"
has it, when `Bot::take_transactions` hands the record to the recorder,
and before the group messages of the same turn. This is unlike the
modules, which a transaction reaches only when its names are settled. A
payment that is not confirmed in time and confirmed late is two events,
`money:unconfirmed` and then `money:spent`, as it is two rows of the
file.

Decided, and built: no `money` event fires for

- **a report that carries a balance and no transaction**, such as the
  answer to the bot's request for the balance;
- **a report the grid sends a second time** with the same transaction
  id, which is recorded once;
- **a `pay` command that is refused before anything is sent**: for the
  limit, for the lists of `[payments]`, or without a `[payments]` table;
- **a row read back from the transactions file** at startup;
- **a payment recorded as `unconfirmed` because the bot stops.** Nothing
  is left on the way out to carry out what a handler does, so
  `Bot::flush_messages` records what is left and fires no event of any
  kind.

## The avatar and its session

The bot knows all of these from the session and acts on them; the
reconciler, the placement, RLV and the commands get what they got before
the events were built, in the same order. None is handed to a module.

| Type | Fires for | Fields | Status |
|---|---|---|---|
| `session:login` | The avatar is in a region for the first time after a login | `region: string` | built (`RegionEntered` after a login), for every handler |
| `session:lost` | A session ended that the bot did not end itself | `reason: string` | built (`Lost`), for every handler |
| `session:logout` | The logout was confirmed | | not built: the bot exits on it, and nothing would carry out what a handler does |
| `region:entered` | The avatar arrived in a region: after a login, a teleport to another region or a crossing | `region: string` | built (`RegionEntered`), for every handler |
| `region:left` | The avatar left a region for another | | built (`RegionLeft`), for every handler |
| `teleport:arrived` | A teleport inside the region finished | | built (`TeleportArrived`), for every handler |
| `teleport:failed` | The grid reported that a teleport failed | `reason: string` | built (`TeleportFailed`), for every handler |
| `sit:seated` | The simulator confirmed a sit on an object | `object: uuid`, `requested: uuid?` | built (`Seated`), for every handler |
| `sit:stood` | The avatar, which was seated on an object, no longer is | | built (`Standing`, after a `sit:seated`), for every handler |
| `sit:failed` | A sit the bot asked for failed | `reason: string` | built (`SitFailed`), for every handler |
| `attachment:attached` | An item of the inventory shows on the avatar that the bot did not know to be on it | `item: uuid`, `point: int` | built (`Attached`), for every handler |
| `attachment:detached` | An item the bot knew to be on the avatar is gone from it | `item: uuid`, `point: int` | built (`Detached`), for every handler |
| `attachments_restored` | The outfit is complete after a login: the simulator shows all the Current Outfit folder lists, or the restore has ended; without the folder, 20 s after the region entry | `missing: list<uuid>`, `compared: bool` | built (`Commands::outfit_check`), once per login, for every handler, and to a handler enabled after it at its enabling |
| `friend:begun` | An avatar accepted the avatar's offer of friendship | `avatar: Avatar` | built (`FriendshipBegun`), for every handler |
| `friend:ended` | A friend ended the friendship | `avatar: Avatar` | built (`FriendshipEnded`), for every handler |
| `friend:online` | A notice of the simulator made a friend count as online | `avatar: Avatar` | built (`FriendOnline`, from `Friends::online`), for every handler |
| `friend:offline` | A notice made a friend that counted as online count as offline | `avatar: Avatar` | built (`FriendOffline`, from `Friends::offline`), for every handler |
| `alert` | Text the simulator sent for the user to read, such as that the region restarts or why a sit was refused | `text: string` | built (`Alert`), for every handler |

Every one of them has `type` and `time`, and so does each family. A
handler made for a family reads what only some of its events carry as
an optional field: `region` and `reason` of `session`, `region` of
`region`, `reason` of `teleport`, and `object`, `requested` and `reason`
of `sit`. `requested` of `sit:seated` is absent for a sit that was not
the bot's own, such as one a script forced. `point` is the attachment
point's number, as `attach` takes it. A friend's `avatar` has the UUID,
and its names are lazy, ready only where the bot has looked the avatar
up before. None
of them carries `by`, and `enable` refuses a test on `$ev.by`.

In the code: `events::SessionChange`, `RegionChange`, `TeleportEnded`,
`SitChange`, `AttachmentChange`, `FriendChange` and `Alert`, fired at the
end of the arms of `Bot::apply`, after the bot has done what it does
about the session's event.

Decided, and built:

- **A login is the first arrival.** The session raises the same
  `RegionEntered` for a login and for any other arrival. The bot sets a
  flag when it makes a session and when it drops one, and the first
  `RegionEntered` after it fires `session:login` and then
  `region:entered`; every later one fires `region:entered` alone. A
  teleport inside the region fires `teleport:arrived` and neither.
- **Stood means seated before.** The session raises `Standing` once after
  the avatar is first described in a simulator, whether it was seated
  before or not. The bot remembers whether the last `sit` event it fired
  was `sit:seated`, and fires `sit:stood` only then. A sit on the ground
  fires no `sit` event, and `sit:seated` fires again for each
  confirmation of the simulator, a second sit on the same seat among
  them.
- **An attachment is new once.** A new simulator starts with nothing
  described, so the session reports every attachment again after each
  arrival in another region, and none as gone on leaving. The bot keeps
  the items it fired `attachment:attached` for: `Attached` fires for an
  item that is not among them, `Detached` for one that is. One that goes
  while the avatar changes region is never reported as gone, and counts
  as worn until the session ends; a viewer shows nothing of it either.
- **Friends count as online by the notices.** `Friends::online` and
  `Friends::offline` return the friends whose status a notice changed,
  and the session raises an event for each. A friend that hides its
  status stays `Unknown` and fires nothing, nor does a notice that
  repeats what is known. The notices after a login fire like any other,
  as a viewer shows a line for each (rule 1 of "What a handler sees"): a
  login can fire one `friend:online` for each friend online and one
  `attachment:attached` for each attachment worn, more than the rate
  limit of 50 in a minute lets a handler act on.
- **Everything is forgotten with the session, without an event.** A lost
  session fires `session:lost` and no `region:left`, `sit:stood`,
  `attachment:detached` or `friend:offline`. One lost while the bot logs
  out fires nothing, and a confirmed logout fires nothing: the bot exits
  then. A handler for `session:lost` can send nothing, since the avatar
  is not connected; its `im` is refused with a line in the operator log.
  Nor can one for `region:left`, which fires while the avatar is between
  two regions (seen on the rig: `say` refused as not connected).
- **The outfit is complete once per login.** The bot reads the Current
  Outfit folder at the first region entry after a login and checks after
  each attachment, each restore given up on and each loop pass whether
  every object it lists shows on the avatar; `attachments_restored` fires
  then, or once the restore 20 s after the entry has ended (each object
  asked for came, was given up on after 30 s, or was refused under RLV),
  with what is still not shown in `missing`. Without the folder it fires
  20 s after the entry with `compared: false`: a viewer's own guess is no
  better. It is no member of `attachment`, so a handler for that family
  written before it is not handed it, and an action's `attach` does not
  hold it back. A handler enabled after it fired in this login is handed
  the bot's copy at the handlers' next step, once per enabling, through
  its filter, pause and rate limit; the copy is forgotten with the
  session.
- **Whatever caused them.** The simulator, another avatar, the operator,
  a forced RLV command, a handler's command or a step the bot takes by
  itself: each of these events says what the simulator confirmed, and
  fires for all of them.
- **But not to the scripted handlers for an action's movement.** A
  scripted handler is not handed a `teleport`, `region` or `sit` event
  while a `tp` or a `sit` on an object of an action, or its `accept $ev`
  of a teleport offer, waits for its answer, nor the `sit:stood` owed to
  such a command or a `stand` of an action that took the avatar off a
  seat. The scripted handlers hold them back themselves, before any of
  their filters is read: what is held back is not counted, queued or
  logged. The `sit:stood` owed is forgotten when the command is refused
  or fails, when a `sit:seated` fires outside such a wait, and with the
  session. A handler written in Rust is handed every one of them.

Not built: an attachment as an `Item` with its name, the seat as an
`Object`, a `friend:begun` for an offer the bot accepts (that is a
`request:friend` event). The short form of `perms autoaccept` is built
(`add-autoaccept-short-form`).

### `state`: where the avatar is and how it sits

| Type | Fires for | Status |
|---|---|---|
| `state` | The avatar's state is not what it was when the bot last looked | raised (`Bot::service_session`); built for the `handler` command at its pace |

| Field | Type | Notes |
|---|---|---|
| `state` | `AvatarState?` | The state as it is. Null while there is no session, and from a login until the avatar has entered a region |
| `old` | `AvatarState?` | The state as it was at the last look; for a scripted handler, the state of the event it was last handed. Null in the event of a login |

In the code: `events::StateChange`, with `events::AvatarState` made from
`Session::region`, `position`, `raw_position`, `sitting` and `seat_name`.

Decided:

- **One look for each pass of the main loop.** The bot looks at the state
  each time it has taken in what the simulators sent, and fires when any
  field differs from the last look: the region, the position, the
  position the simulator reported, whether and how the avatar sits, the
  seat or its name. Several updates of the simulator before a look are
  one event. The comparison is exact; there is no threshold.
- **A state that comes to be or ceases to be is a change.** A login fires
  with `old` null, and a lost session with `state` null.
- **Whatever changed it.** The simulator, a command of the operator, a
  forced RLV command, a command of a handler, or a step the bot takes by
  itself (rule 5 of "What a handler sees" does not hold it back).
- **It fires on every change of position.** While the avatar moves, or
  its seat carries it, that is several events a second. A scripted
  handler handed every one would reach the rate limit of 50 in a minute
  at once, and its firings would wait behind a slow action without
  bound.
- **For the `handler` command at a pace** (`add-state-handlers`).
  `handler x event state` makes a handler for it, which reads `$ev.state`
  and `$ev.old` through their fields, as `$me.state` is read; neither is
  compared as a whole or stands in a pause key. Since the event says
  what is and not what happened, the changes can fold:
  - **The pace.** A scripted handler for `state` is handed at most one
    `state` event within its pace, `1s` when it is made.
    `handler NAME rate pace DURATION` sets it, `0` or whole seconds up to
    365 days, also while the handler is enabled; for a handler of an
    event other than `state` and `timer` it is refused (see "`timer`: a
    handler's pace has passed"). `show` gives it for a handler for `state`. The
    pace comes before the filter: what the filter turns away has been
    handed over.
  - **Folding.** A change within the pace is handed over when the pace
    has passed, as one event with the state as it then is, though no
    event fires then. Where the state is back to the one the handler was
    last handed, nothing is handed over: a change that did not last is
    not seen.
  - **`old`.** It is the state of the event the handler was last handed,
    so that a test of `$ev.old` against `$ev.state` sees every change
    that lasted; the first event after the handler began to act carries
    the bot's `old`. `time` is that of the last change folded in. A
    handler written in Rust and a scripted one see different `old`
    states for one change.
  - **One event at a time.** While an event a handler was handed waits
    for its filter, waits its turn or is carried out, it is handed no
    other, so firings never pile up behind a slow action. A spawned
    command that went on by itself does not count.
  - **Movement is allowed.** Unlike one for `moved`, a handler for
    `state` may `tp`, `tplm`, `requesttp`, `sit`, `stand` and `home`; it
    is handed the state its own command brought about, and ends by its
    filter. One that does not is stopped by its rate limit.
  - **A handler that does not act forgets** what it was handed and what
    it was owed: `disable`, its rate limit, `delete`, and a disabled
    handler it depends on.

  Three alternatives were not taken: a threshold in metres, which needs
  a distance the language cannot name and still floods on a fast seat;
  firing for a change of position only together with another change,
  which would leave `$ev.state.position` untested; and the event as it
  is, whose waiting firings have no bound.

`state` says the same as `session:login`, `session:lost`,
`region:entered`, `sit:seated` and `sit:stood` taken together, as what is
and not as what happened. Those stay in the table for a handler that
wants the one occurrence and not every change of position.

Built: `teleport:arrived` and `teleport:failed` fire whoever asked for
the teleport: the operator, a forced RLV command, a handler, or an offer
the bot accepted. An arrival in another region fires no
`teleport:arrived`: it shows as a `state` whose region is not the old
one, and as `region:left` and `region:entered`. In the code:
`events::TeleportEnded`.

### `moved`: a command moved the avatar

| Type | Fires for | Status |
|---|---|---|
| `moved:tp` | `tp`; a teleport to a landmark (`tplm`); a teleport to a place on the map (a forced `@tpto` by global coordinates); a teleport offer that was accepted, by `accept tp`, by the handler that holds the auto-accept rules, or by the bot itself for `accepttp`; a `requesttp` that was sent (the offer that answers it fires none) | built (`commands::Move`); the `handler` command accepts it |
| `moved:sit` | `sit`, on an object or on the ground | built, likewise |
| `moved:stand` | `stand` | built, likewise |

| Field | Type | Notes |
|---|---|---|
| `by` | `SentBy` | `operator` for a command of the operator or of a module, `rlv` for a forced RLV command, `handler` for a command of a handler, `bot` for what the bot does by itself |
| `handler` | `string?` | The handler that gave the command, with `by` as `handler` |
| `sender` | `uuid?` | Who sent the forced command, with `by` as `rlv`: the object, or nothing for the operator's own `rlv cmd`. In the code it is an `rlv::Who` |
| `to` | `Location?` | Where a `tp` command goes: the region and the position it resolved to. Absent on every other teleport |
| `object` | `uuid?` | What a sit is on. Absent for the ground |

In the code: `events::Moved`, fired by `Bot::fire_moves` for each
`commands::Move` the commands began.

Decided:

- **When the command has been handed to the simulator connection,
  whatever comes of it.** A teleport that then fails has fired its
  `moved:tp`, and a `teleport:failed` follows. A command that is refused
  fires none.
- **Whose an auto-accepted offer is.** A teleport offer the rules accept
  is accepted by the `accept $ev` of the scripted handler `accept-tp`,
  so its `moved:tp` has `by` as `handler` and names `accept-tp`. One
  accepted for `accepttp` is the bot's own doing and has `by` as `bot`.
  The placement handler goes to manual mode for either.
- **Where the bot went to manual mode.** The events take the place of
  the flag the commands kept for that. This is why a `requesttp` fires a
  `moved:tp` though nothing moves yet: the bot stops holding the avatar
  in its place for it. That event stands for the teleport that follows:
  the offer that answers the request, accepted for it, fires none.
- **For the `handler` command** since `add-moved-placement-events`,
  with `to` a `Location` and `sender` and `object` `uuid` values. A
  scripted handler is handed every `moved` event, whoever gave the
  command, an action's own among them with `by` as `handler` and the
  handler's name as `handler`; the steps of the handler that holds the
  placement name `placement`.
- **Handed over while the teleport is under way.** A `moved:tp` comes
  when the command has been handed to the simulator, so in a handler for
  it `$me.state` is absent and a command that needs the avatar in a
  region, an `im` or a `say`, is refused as not connected. An action
  that is to tell of the teleport sleeps first. Handing the event over
  once the teleport has ended would make it another event:
  `teleport:arrived`, `region:entered` and `teleport:failed` are there
  for that. A `requesttp`, a sit and a stand have no such gap.
- **A handler for `moved` moves nothing.** `enable` refuses `tp`,
  `tplm`, `requesttp`, `sit`, `stand` and `home` in its action, whatever
  its filter: the movement would fire it, or another handler for
  `moved`, again.

### `placement` and `placed`: what the bot holds

| Type | Fires for | Status |
|---|---|---|
| `placement` | The placement mode or the held placement is not what the last such event said | built, raised by the handler that holds the placement (`placement::Keeper`); the `handler` command accepts it |
| `placed` | The bot, holding a placement, found the avatar where it holds it | built, raised by the same handler; the `handler` command accepts it |

| Field | Type | On | Notes |
|---|---|---|---|
| `mode` | `PlacementMode` | `placement` | `holding` or `manual` |
| `location` | `Location?` | `placement` | The held location; absent while none is held, which is until the first login of a config without `region` |
| `sit` | `HeldSit` | `placement` | The held sit state: `object`, `ground`, `stand` or `unchanged`. In the code a `persist::SitState` |
| `seat` | `uuid?` | `placement` | The held seat's UUID, while `sit` is `object`; absent otherwise |

`placed` carries nothing beside `type` and `time`.

In the code: `events::PlacementChange` and `Event::Placed`.

Decided:

- **The bot learns what is held from `placement`.** The bot itself logs
  in, and asks for the held location when it does; `status` shows what is
  held. Both read what the last `placement` event said, and until the
  first one what the config describes. The first is raised before the
  first login.
- **`placed` is for each time the avatar comes to be in its place.** In
  the held region, and seated as the held sit state says: after a login,
  after the held placement changed, or after the bot had found the avatar
  out of place. Not while it stays there, and not in manual mode, where
  the bot looks for nothing.
- **It waits for the seated position.** Right after a sit on an object,
  until the simulator has said where the seat is or 10 seconds have
  passed, so that a handler that asks where the avatar is gets the seated
  position.
- **The first `placed` of a run starts the rest of the startup script**,
  and comes before the config's `persist` setting is applied, which
  raises a `placement` of its own.
- **`placement` is for the `handler` command** since
  `add-moved-placement-events`. A scripted handler is handed every one
  raised while it is enabled, whatever changed the mode or what is held,
  an action of a handler among it, and a handler for it may move the
  avatar: one with `home` ends by itself, since the next event says
  `holding`. The held placement is no type: the event carries its parts
  as fields, the held sit state as the enum `sit` and the UUID `seat`.
- **The first `placement` of a run reaches no handler of the startup
  script.** It is queued when the handlers are first asked for their
  next step, at the end of the first command of the script's head, and a
  scripted handler needs three commands to be enabled.

## Other avatars

### `avatar`: another avatar came or went

| Type | Fires for | Fields | Status |
|---|---|---|---|
| `avatar:arrived` | The list of the region's avatars, `$nearby.avatars`, holds another avatar it did not hold when the bot last knew it | `avatar: Avatar` | built (`Bot::look_at_nearby`), for every handler |
| `avatar:left` | That list held another avatar then and holds it no longer | `avatar: Avatar` | built (`Bot::look_at_nearby`), for every handler |

Both have `type` and `time`, and so does the family `avatar`, which has no
optional field. `avatar` has the UUID, and its names are lazy, ready only
where the bot knows them already, as a friend's are; `enable` refuses its
`state`, which only `$me` has, and `$ev.by`. Everywhere else in these
documents "the avatar" is the bot's own; the event is named for the other
one, and the README says "another avatar" in each row.

In the code: `events::NearbyChange` with `NearbyKind::Arrived` and
`Left`, `Event::Nearby`. `Bot::around` keeps the list as the bot last
knew it, and `Bot::look_at_nearby` runs in `Bot::service_session` after
`look_at_state`: it compares `Bot::nearby_avatars` with `around`, fires
the leavings and then the arrivals, each kind in the order of the UUIDs,
and lets the handlers go on once after the last. The names come from
`Bot::avatar_known`, which `Bot::fire_friend` uses too.

Decided, and built:

- **Read off the list.** An avatar counts as in the region exactly when
  `$nearby.avatars` holds it: anywhere in the region, however far from
  the bot's avatar, and never in a region next to it. The bot's own
  avatar fires neither event. The names `avatar:arrived` and
  `avatar:left` were reserved here among the candidates;
  `nearby:arrived`, to match `$nearby.avatars`, was considered, and
  would leave no room for `$nearby.objects` beside `object:gone`.
- **A stay is from `RegionEntered` to `RegionLeft` or the end of the
  session.** `around` is forgotten in the arms `RegionEntered` and
  `RegionLeft` of `Bot::apply` and in `Bot::drop_session`, each before
  the look of its pass, and is kept while the list is unknown. Forgetting
  it whenever the list is unknown was not taken: a teleport inside the
  region makes the list unknown for its few seconds, and the hand-over
  to a new simulator and its first list can come in one pass, so the
  look would never see the unknown list between two regions and would
  fire a `left` and an `arrived` for every avatar of both.
- **The first list of a stay fires nothing.** The avatars already in a
  region the bot's avatar arrives in, by a login, a teleport or a
  crossing, are taken in; those of a region it leaves, or of the one it
  was in when the session was lost, fire no `avatar:left`. An event for
  each avatar already there, with or without a field to tell it apart,
  was not taken: an arrival among 60 avatars would fire 60 events in one
  pass, and disable a greeter at the rate limit; and `avatar:arrived`
  would no longer say that the avatar came.
- **Under RLV the list is kept, not started anew.** While RLV hides the
  list nothing fires (rule 1). When it is known again the look compares
  it with `around`, the list from before it was hidden: an avatar that
  came or went meanwhile fires then, and one that came and went fires
  nothing. A new start after every hiding was not taken: `shownames`
  with exceptions hides the list only while one of the hidden is in the
  region, and a new start would drop the leaving of an avatar a handler
  was told had come. A list hidden from the moment the bot's avatar
  arrives leaves `around` at `None`, so the first known list is a first
  list. `rlv mode override` exempts nothing, as for the list.
- **Handed on whatever an action did** (rule 5): an avatar comes and
  goes by its own doing, an avatar a handler offered a teleport among
  them.
- **No guard against a border, nor against a list cut short.** An avatar
  that walks back and forth over the border, or whose viewer crashes and
  logs in again, fires each time; a pause keyed by `$ev.avatar` is the
  handler's answer, and the rate limit the breaker. A region with more
  avatars than one `CoarseLocationUpdate` carries (OpenSimulator appears
  to cap it at 60) may drop those at the cut from the list and bring
  them back; not handled, and the rig cannot make it.

The look costs one `Session::avatars` in each pass of the main loop. If a
region with many prims shows it in a profile, the session can count the
changes to its avatars and the look skip a pass in which the count and
the restrictions are as they were. Not built without that measurement.

Not built: an arrival within a distance of the bot's avatar, which needs
arithmetic or a threshold; where the avatar that arrived is, which waits
with the state of another avatar; an event for each avatar already in a
region; and a wait before an avatar counts as gone, or as come.

## Time

### `timer`: a handler's pace has passed

| Type | Fires for | Fields | Status |
|---|---|---|---|
| `timer` | The pace of the one scripted handler it is made for has passed | none of its own | built (`Handlers::hand_tick`), for that handler only |

It carries `type` and `time` and nothing else; `time` is the wall clock
when it is handed over. The name has no `:` and nothing below it, and no
family stands for it. The bot fires none: `Bot::fire` hands it nowhere,
`Handlers::fire` turns away one that comes from outside, and a handler
written in Rust that wants `timer` is handed nothing, since it keeps
time through its deadline. It is in the table of events all the same,
since that is where the names and the types of `$ev` live: `enable`
checks a handler's paths against it, and the record is `Event::record`.

In the code: `Event::Timer { time }`, made in `Handlers::hand_tick` for
one handler and handed to it with `Handlers::hand`. `Handler::handed` is
the moment its count runs from, kept by `Handlers::keep_count` at the
start of `Handlers::act` and at the end of `Handlers::command`, and
`Handlers::deadline` takes `Handler::tick_due` of each handler that acts
and is free.

Decided, and built:

- **The handler's pace is the period.** `handler NAME rate pace
  DURATION`, the form a handler for `state` has, sets it; a handler for
  `timer` is handed an event each time it has passed, where one for
  `state` is handed at most one within it. `rate pace` on a handler for
  any other event names both. A form of its own, `handler NAME timer
  DURATION`, was not taken: it would be a second way to say how often a
  handler is handed its event, and the `handler` command's grammar would
  change for it. Timers the bot keeps by name, which handlers then listen
  to, were not taken either: a name to make, to delete and to share, for
  what one handler wants in nearly every case.
- **No pace until one is set.** A new handler for `state` has `1s`, a
  limit that does no harm. For a timer any default is somebody's
  surprise: a second disables the handler within a minute, a minute sends
  sixty lines an hour for a handler whose pace was forgotten. So `enable`
  refuses a handler for `timer` without a pace, naming `rate pace`, and
  `show` gives `pace: none`. `0` is refused with words of its own, which
  makes `1s` the shortest pace. A handler whose event is changed to
  `timer`, or away from it, has the pace a new handler for its new event
  has.
- **The first event a pace after the handler began to act**, not at
  `enable`: a startup script enables its handlers before the login, and
  an operator who disables and enables a handler to change it would set
  it off each time. `session:login`, `region:entered` and `placed` are
  there for what is to be done at once. The count is forgotten whenever
  the handler stops acting, by `disable`, by its rate limit or by a
  disabled handler it depends on, and starts anew when it acts again;
  nothing of it is kept over a restart.
- **Time goes on without a session.** A timer counts before the first
  login, over a lost session and over a login, and is handed its event
  there, as a `sleep` of an action goes on. A handler that needs the
  avatar tests `$me.online` or `$me.state`; an action that needs the grid
  is refused as the control socket refuses it between logins, and the
  operator log has the line. No event without a session was not taken: a
  handler that only tells its owner over XMPP, or steers other handlers,
  would lose its timer for a reason not its own, and a teleport under
  way, with a session and no state, would need a rule of its own.
- **One event at a time.** A handler is handed no `timer` event while one
  it was handed waits for its filter, waits its turn or is carried out,
  a `sleep` among it (`Handler::free`, as for `state`); a spawned command
  that went on by itself does not count. Free again with its pace
  passed, it is handed one event, not one for each pace that passed.
- **The count goes on from an event a whole pace late.** An event handed
  over less than a pace after it was due leaves the count where it was
  due, so the events stay on the moments the first one set and the main
  loop's lateness does not add up over a day. One handed over a whole
  pace late or more, behind a slow action, a filter that waited or a
  machine that slept, moves the count to the moment it was handed over:
  no burst, and no event a moment after the one before it. Always
  counting from the moment of handing over was not taken: each event
  would be late by however long the main loop took to get there.
- An event of the bot each second, or each minute, which a handler's
  pause thins out, was not taken: every handler for it would be woken at
  the bot's rhythm, a pause starts when an action succeeds and so says
  nothing of a filter that turned the event away, and the rate limit
  would count against ticks nobody asked for.

Not built: a timer with a name, or one several handlers share; a timer
an action starts, stops or sets, and one that fires once; a timer that
fires at a time of day by itself; a first event at `enable`; and a pace
shorter than a second.

### The time of day

A `time` is a moment, and its hour depends on where the clock stands. A
handler reads it with `zone(ZONE)` after the `time`, which gives a
`localtime`: `$ev.time.zone(SLT).hour`, `$ev.sent_at.zone(UTC).weekday`.

In the code: `russel_core::zones` has `Zone`, read from the word, and
`Zone::local_time`; `UTC` and an offset by `russel_protocol::log::civil`,
the arithmetic `format_timestamp` is written on, and the rest through
`jiff` behind the feature `timezones`. The step is the text `zone(SLT)`
of a path (`events::zone_of`): `walk_to` gives `Type::LocalTime` for it
after a `time`, and `Value::step` the record of `Value::local_time`.

Decided, and built (`add-local-time`):

- **The zone is written where the clock is read.** A `time` has no parts
  of its own: `$ev.time.hour` is refused by `enable`, naming `zone()`.
  The parts in UTC on a `time` itself were not taken: every handler that
  thinks in another zone would get the wrong hour without a word, and
  the logs' UTC is no one's wall clock.
- **`localtime` is read through its fields**, as a `Vector` is: `year`,
  `month`, `day`, `hour`, `minute`, `second`, each an `int`, and
  `weekday`. It has no written form, no equality and no order; `is null`
  takes it, and every other test, a pause key and an argument refuse it.
  Its parts stand wherever a value of their type does.
- **The day of the week by its names**, the enum `Weekday` (`mon` to
  `sun`), so a list of the type `Weekday` holds working days. A number
  for it was not taken: Monday as 0 or as 1, and Sunday as 0 or as 7,
  are each somebody's surprise.
- **Five forms of a zone**: `UTC`; `SLT`, which is `America/Los_Angeles`;
  `local`, the host's zone; an offset `+HH:MM` or `-HH:MM`; and a name of
  the time zone database. Written out between the brackets, with double
  quotes or without, and never a `$` value. `SLT`, `local` and a name
  follow summer time; `UTC` and an offset do not.
- **The zone is checked where it is written**: the command that writes a
  zone that is none is refused, in a test, a pause key and an action,
  and changes nothing, as a method that is none is. What `zone()` follows
  and what follows it are checked by `enable`, with the rest of a path.
- **`local` is read off the host when the value is read**, through
  `jiff`, which follows `TZ` and `/etc/localtime`. The command that
  writes it is refused where the host names no zone the database has; a
  host that loses its zone later gives an absent value.
- **The time zone database is a Cargo feature**, `timezones` of
  `russel-bot`, on by default: `jiff` with the host's `zoneinfo`, and a
  bundled copy on Windows. A build without it has no trace of the crate,
  reads `UTC` and offsets by the bot's own arithmetic, and refuses `SLT`,
  `local` and a name where they are written, naming the feature. A host
  with no database refuses them too, saying so.

Not taken: a zone in the config that `local` or every path would mean,
which hides what a handler reads in a file it does not show; `SLT` by
the United States' rule written into the bot, which is wrong the day
the law changes; and `chrono` with `chrono-tz`, two crates and a third
for the host's zone, with the database compiled into every build.

## Candidates nothing raises yet

| Type | What it would be | Status |
|---|---|---|
| `object:gone` | An object the simulator had described is gone | inside (`ObjectGone`, used by RLV only) |
| `request_closed` | A waiting request was accepted, declined, replaced or dropped | inside (`module::Change::Requests` says only that the list changed) |
| `rlv:restricted`, `rlv:released` | A restriction was set or lifted | inside (`rlv::Restrictions`) |

## Filters

A filter says which events of its name a handler acts on. Without one,
`handler accept_tp event request:tp` accepts everyone's offers.

### Decided

- A filter is a set of entries, each a test or an expression of tests,
  and a handler fires only when every one of them holds. A handler with no
  entry fires for every event of its name.
- `handler NAME filter add TEST` adds a test,
  `handler NAME filter expression EXPRESSION...` an expression,
  `handler NAME filter remove N` the entry `show` numbers `N`, and
  `handler NAME filter clear` removes them all. These are the words `list`
  uses (see `docs/objects.md`, "Lists").
- A test is one comparison. An alternative is a list on the right of `in`,
  or an expression.
- `in` is plain membership: the value on the left equals one of the list's
  elements, by the equality of `docs/objects.md`. Nothing stands for
  anything else. With a list of avatars, `$ev.sender in LIST` holds only
  when the sender is one of those avatars. An object of theirs is tested
  with `$ev.sender.person in LIST`.
- A list or a set the operator makes is a variable, a parameter of the
  handler or a global, with its type from the start (see "Variables").
- The bot keeps lists of its own beside those the operator makes: its
  friends, `$friends`, the groups the avatar is in, `$groups`, and the
  other avatars in its region, `$nearby.avatars` (see
  `docs/objects.md`, "Lists the bot keeps" and "`$nearby`").
- Numbers can be compared, and text can be tested for what it contains.
- An expression is tests joined with `and` and `or`, with `(` and `)`
  around a part and `not` before a test or a bracket, each a word of its
  own; `&&` is read as `and`, `||` as `or` and `!` as `not`; `not` binds
  before `and`, and `and` before `or`. A test in it is written, checked
  at `enable` and read as one `filter add` takes, and the variables it
  names are read by the handler as its other tests' are. `show` gives it with the words `and` and `or` and
  the brackets as they were written. See "Expressions" below.

```
global trusted type set<Avatar>
global trusted add "Jane Doe" 11111111-2222-3333-4444-555555555555

handler tp event request:tp
handler tp filter add $ev.sender in $globals.trusted       # the avatar itself

handler scripts event request:script
handler scripts param harmless type set<RequestKind>
handler scripts param harmless add anim controls
handler scripts filter add $ev.permissions in $params.harmless
handler scripts filter add $ev.sender.person in $globals.trusted   # the owner of the object

handler friends_tp event request:tp
handler friends_tp filter add $ev.sender in $friends      # a list the bot keeps

handler thanks event money:received
handler thanks filter add $ev.amount >= 100
handler thanks filter add $ev.party in $friends

handler help event im:avatar
handler help filter add $ev.text starts "!help"
handler help filter add $ev.sender in $friends

handler seat event dialog:buttons
handler seat filter add $ev.object.owner in $globals.trusted   # the owner of the object
handler seat filter add $ev.buttons contains Yes          # one of the buttons

handler balls event request:script                        # this object or its owner
handler balls param harmless type set<RequestKind>
handler balls param harmless add anim
handler balls param balls type set<Object>
handler balls filter add $ev.permissions in $params.harmless
handler balls filter expression $ev.sender in $params.balls or $ev.sender.person in $globals.trusted
```

### Operators

| Operator | Left | Right | Holds when |
|---|---|---|---|
| `in` | a value of type `T` | a list of `T` | The value equals one of the elements |
| `not in` | a value of type `T` | a list of `T` | The value equals none of them |
| `in` | a `list<T>` | a list of `T` | Every one of the left is in the list |
| `not in` | a `list<T>` | a list of `T` | None of the left is in the list |
| `==`, `!=` | a value of type `T` | a literal, or a `$` value of type `T` | The two are equal, or are not |
| `<`, `<=`, `>`, `>=` | a number of type `T` | a literal, or a `$` value of type `T` | The left is smaller, not greater, greater, or not smaller |
| `contains`, `starts`, `ends` | a `string` | a literal, or a `$` value of type `string` | The text on the right is in the left one, at its start, or at its end |
| `not contains`, `not starts`, `not ends` | a `string` | the same | It is not |
| `contains` | a `list<T>` | a literal, or a `$` value of type `T` | One of the left equals the right |
| `not contains` | a `list<T>` | the same | None of the left equals the right |
| `is null`, `is not null` | a value of any type | `null`, written | The value is absent, or is there |
| `is TYPE`, `is not TYPE` | a value that can be `TYPE`: of that type, or of a union that has it, or narrowed from one | `Avatar`, `Object`, `System` or `Group`, written | The value is of that type, or of another; neither for an absent value |
| `is empty` | a `string`, a `list<T>`, or a list the bot keeps | `empty`, written | The text has no character, or the list holds nothing; neither for an absent value, nor for a list the bot does not know |
| `is not empty` | the same | the same | The text or the list holds something; the same exceptions |

A list on the right is a variable that is a list or a set,
`$params.NAME` or `$globals.NAME`, or one the bot keeps, written with
`$`; a bare word there is refused, naming both. A `list<T>` and a
`set<T>` are read alike.

Every operator compares text letter for letter. A side written with
`lower()`, the method of a `string` (`add-lower-method`, see
`docs/objects.md`, "Order and text"), is the text in lower case, so
`$ev.text.lower() starts "!help"` holds for `!HELP me`; a literal with a
capital against such a side is refused by `enable` for `==`, `!=` and the
three tests on text, and a `$` value or a list on the right is read as it
is.

With a list on the left, `not in` is not the opposite of `in`: it is the
reading under which `$ev.permissions not in $params.dangerous` is safe.

`contains` means "a part of" for a text and "one of" for a list:
`$ev.text contains Ye` holds for the text `Yes`, and `$ev.buttons
contains Ye` does not hold for the button `Yes`. A list on the right of
`in` is a list of names; one on the left of `contains` is a value of the
event, and `starts` and `ends` take none.

A number is an `int`, a `float`, an `amount`, a `duration`, a `channel` or
a `time` (see `docs/objects.md`, "Order and text"). The right side has the
left side's type, so `$ev.amount >= 100` reads an `amount` and
`$ev.sender.distance < 10` a `float`.

The first change needs `==` alone, for `$ev.offline == false`.

All of the table is built. Of the numbers, `int`, `amount`, `channel`,
`duration` and `time` are: `float` comes with the first event that
carries one (`state`). `$ev.fee` of `request:group`, whose use is
`decline $ev` and telling someone since `accept $ev` never pays, and
`$ev.amount` and `$ev.balance` of a `money` event are the numbers of
built events that a comparison has a use for; the rest of the
comparisons are there for `state` and `distance`.

`==` and `!=` take a union on the left when the right side is a `$`
value of one of its members: `$ev.sender != $me`, and
`$ev.sender.owner == $me` for the owner of an object. A union against a
literal stays refused, since a union has no literal, and so does the
reverse, a member on the left and a union on the right.

A test on text chooses among messages, not among senders.
`filter add $ev.text == "!home"` by itself lets everyone who can message
the avatar fire the handler, so a handler that acts on a text wants a test
on the sender beside it, as `help` has above. What the text can do is
bounded all the same. It decides only whether the action runs, and where
the action hands it on it stays a `string` that no command reads again
(see `docs/objects.md`, "Literals and `$` values").

### Also decided

- **The left side's type reads the right side.** A literal on the right is
  read as a parameter of the left side's type would read it, so
  `$ev.fee == 0` reads an `amount`. A `$` value on the right must have the
  left side's type.
- **Absent fails closed, but for `is null`.** A test that reads an absent
  field does not hold, whatever its operator, `not in`, `!=` and `is not
  TYPE` included. The handler does not fire and nothing is written to the
  operator log, since such events can be frequent. The one exception is
  `is null`, which holds for an absent value and for nothing else, and
  says so where it is written: no other operator changes its meaning.
  This was stricter than the rules in Rust were: under `perms autoaccept
  KIND all` with exceptions they accepted an object with no confirmed
  avatar owner, which `$ev.sender.person not in LIST` does not let
  through. Since `add-presence-test` the short form writes
  `$ev.sender.person is null or $ev.sender.person not in LIST`, which
  lets a group's object and one whose owner the grid has not confirmed
  through, as the rules did.
- **`null` and the types are written after `is` only.** `null` is how an
  absent value is written (`docs/objects.md` says such a field reads as
  null), and no other operator takes it: `$ev.x == null` is refused by
  `enable` with a pointer to `is null`, since a `null` that `==` and `in`
  took would be a second way to let an absent value through. `not` comes
  after `is`, as SQL has it, so a test with `is not` has four words as one
  with `not in` has; `not is` is refused naming `is not`. `empty` is
  written after `is` and `is not` the same way (`add-not-and-empty-tests`),
  as a third word beside `null` and the types; after any other operator
  it is the word it is, so `$ev.text == empty` compares with the text
  `empty`. `is not Avatar` and `is not empty` do not hold for an absent
  value, as `!=` does not.
- **Three outcomes.** A test holds, does not hold, or is not decided
  (`add-not-and-empty-tests`). It is not decided exactly where it does
  not hold whatever its operator: an absent value, a membership test
  that cannot be decided, an empty text on the right of a text test, a
  value `is empty` cannot read, and a list the bot keeps that it does not
  know. `is null` and `is not null` are always decided. An entry lets an
  event through only where it holds, so without `not` "not decided" is
  as "does not hold", as it was; under `not` it stays not decided (see
  "Expressions").
- **Checked as other tests are.** `enable` resolves the left side of `is
  null` and asks nothing of its type: a value that is never absent, such
  as `$ev.text`, is accepted and the test never holds, since a path
  through a union can be absent where no field on it is marked so. It
  refuses a type the value can never be: `$ev.sender is Group` in a
  handler for `im`, `$ev.text is Avatar`. A sender an event has narrowed
  keeps its union, so `$ev.sender is Object` in a handler for `im:avatar`
  is accepted and never holds, as the same test is right in one for `im`.
- **The filter comes before the pause.** An event the filter turns away
  neither uses a pause nor starts one, and does not count towards the
  rate limit (see "Rate limit").

  ```
  event --> name matches? --> every test holds? --> pause free? --> action --> pause starts
              no: skip          no or absent: skip    no: skip
  ```

- **The pause is looked at when the firing's turn comes.** One firing of
  a handler runs at a time, so a firing may wait. It looks at its pause
  when it is about to run, not when its event arrived. Of two instant
  messages of one avatar that arrive close together, the second finds the
  pause that the first answer started and is skipped. Today's autoreply
  answers once in the same way: it sends the answer and starts the pause
  in one step (`Bot::im_received`). The filter is still read when the
  event arrives.

- **Checked at `enable`.** Every field a test names exists on the handler's
  event type or a subtype of it, the two sides agree in type, the operator
  fits that type, and the list has a type.
- **A handler's structure changes only while it is disabled.** Its
  structure is `event`, `filter`, `action`, `param add` and `pause key`.
  Events arrive between commands, so an enabled handler would act on
  everyone between a `filter clear` and the `filter add` that follows it.
  Its values (`param set`, `pause period`, `rate`) and the lists stay open
  to change at any time, since each such command is one step.
- **`handler NAME filter remove N`**, with the tests and expressions
  numbered together where the handler is shown.
- **The words of the text tests** are `contains`, `starts` and `ends`.
- **Text is compared letter for letter**, as `==` compares it.
- **A `time` is compared with another `$` value only.** It has no literal.
- **An `int` and a `float` are not compared with each other.** A literal
  reads as the left side's type, so this bears on two `$` values only.
- **A list the bot keeps is waited for.** Before the grid has listed the
  groups, a test on `$groups` waits for the list, up to the 5 seconds of
  every lookup, and does not hold, `not in` included, where it does not
  come; read with `quick()` it does not hold at once (see
  `docs/objects.md`, "Lists the bot keeps").
- **An empty literal on the right of a text test is refused** when the
  test is added, since every text contains it. A `$` value on the right
  can still be the empty text when an event arrives, a parameter set to
  `""` or a field of the event: the test does not hold then, with `not`
  or without.
- **A `not` form fails closed too.** `not contains` on an absent text
  does not hold, as `!=` and `not in` do not.

### Expressions

Built with `add-filter-expressions`.

```
handler balls filter expression $ev.sender in balls or $ev.sender.person in trusted
handler club filter expression $ev.fee == 0 and ( $ev.sender in trusted || $ev.group in clubs )
```

- **The words.** `and` and `or` join tests, and `&&` and `||` are read as
  them; `and` binds before `or`. `(` and `)` put a part together. Each is
  a word of its own, so a word such as `($ev.sender` is refused rather
  than split: `(hi)` may be a text someone compares with, and that is
  done with `filter add`.
- **Read as words come.** A test is three words, or four when the second
  is `not`, so the reader knows where it ends: the word after an operator
  is the right side, `or` included. Two tests with nothing between are
  refused, naming the word where `and` or `or` was expected, as is a
  bracket that is not closed and an expression with no test.
- **Stored with one spelling.** `show` gives `and` and `or` and the
  brackets where they were written, and what it gives is read back to the
  same expression.
- **`not` before a test or a bracket** (`add-not-and-empty-tests`). `not`
  or `!`, a word of its own, takes the one test or bracket after it, and
  so binds before `and`; `show` gives `not` for either. Nothing but a test
  or a `(` may follow it, and a word that begins with `!` where a test
  begins is refused as a bracket inside a word is; on the right of an
  operator `!help` is a text and `!=` an operator. `filter add` takes no
  `not`: its one arm in `control.rs` names `filter expression`.
- **`not` keeps "not decided".** Over a part that holds it does not hold,
  over one that does not it holds, and over one that is not decided it is
  not decided. `and` does not hold when a part does not, is otherwise not
  decided when a part is not, and holds when all do; `or` the other way
  round. So `not ( $ev.sender.person in $params.banned )` keeps out a
  request with no avatar behind it, as `$ev.sender.person not in
  $params.banned` does, and
  over a test on one value `not` holds where the operator's own negative
  form holds. `$ev.sender.person is null or not ( $ev.sender.person in
  $params.banned )` lets such a request through where that is meant. Over a list
  of values it says what no operator says: `not ( $ev.permissions not in
  dangerous )` holds where one of them is listed.
- **Absent fails closed in an expression too.** A test that is not
  decided does not hold in the expression either, and neither does `not`
  over it; `is null` holds there as it does alone. Without `not`, `and`
  and `or` read and wait as they did before `not` was built.
- **Nothing read in vain.** A part is asked whether it holds or, under
  `not`, whether it does not, and `and` and `or` stop at the first part
  that settles that question. So no part is read whose outcome cannot
  change the entry: `not ( $ev.sender in boxes or $ev.sender.person in
  banned )` looks up no owner for an object in `boxes`, while under `not
  ( A and B )` with `A` not decided, `B` is still read, since a "no" from
  it makes the entry hold.
- **Not taken.** `not` as the plain opposite of a test, which would let
  through what an absent value keeps out; `not` before a bracket only,
  since `not $ev.kind == anim` is what one writes first; `not` in
  `filter add`, which reads one test by counting its words and would
  need a second reader of `not`; and, for the test for empty, a method
  `empty()` giving a `bool`, which would stand in a pause key and an
  action where nothing asks for it, and `count()`, a number out of a
  list the bot may have to wait for, which is a lazy `int`.
- **Checked as tests are.** `enable` checks every test of an expression as
  a test of the filter, and its error names the entry's number and the
  test; the lists an expression names are the handler's, which `list NAME
  delete` and `list NAME type` respect.
- **In a filter and in a condition.** A pause key and a command of an
  action take values, and an expression is none; the condition of an
  `if` block is one (`add-if-and-sub-blocks`, see [If blocks](#if-blocks)).

## Dependent handlers

A handler can depend on another. This is how an event other than a
handler's own starts its pause: the operator's `im` to an avatar, for
today's autoreply.

### Decided

- A handler whose name is `A:B` depends on the handler `A`, and is enabled
  and disabled with it.
- `handler A pause start KEY...` starts `A`'s pause for a key, and a
  dependent handler's action can run it.
- `handler A pause on EVENT KEY...` is a helper that sets such a handler up.
  It does what the three lines below it do.

```
handler autoreply pause on sent:im $ev.to

handler autoreply:pause event sent:im
handler autoreply:pause action "handler parent pause start $ev.to"
handler autoreply:pause enable
```

### Also decided

- **A dependent handler keeps an `enable` of its own.** It runs only while
  it and the handler it depends on are both enabled. Disabling `A` stops
  the family, and enabling `A` brings back those that were enabled.
- **`handler A delete` deletes every `A:B`**, and `A:B` cannot be made
  before `A` exists.
- **Enabling `A` checks the family.** A `pause start` is checked against
  `A`'s `pause key`, which can change while `A` is disabled.
- **State commands are apart from the rest.** `pause start` and
  `pause reset` change a handler's state and may be in an action, and so
  may `set`, `add`, `remove` and `clear` of a parameter
  (`add-variable-writes-and-parent`, see "Variables"). The commands that
  change its settings (`pause period`, `rate`), its parameters' types or
  its structure (see "Filters"), and `pause on`, may not.
- **An action runs `handler` commands on its own family only.** This takes
  the place of refusing `handler` in every action (question 3). Since
  `add-handler-body-blocks` an action runs every changing form of
  `handler` on any handler.
- **The helper expands once.** What it made is a handler like any other: it
  can be shown, filtered, disabled and deleted. The first is named
  `A:pause`, a second one for another event `A:pause2`, and the command's
  answer says the name.

- **`this` and `parent`, kept as written.** In the `handler` commands of
  an action, `this` names the handler whose action it is and `parent` the
  one it depends on; the action keeps the word, and `show` gives it, so
  the helper's handler reads the same in every family. `parent` in a
  handler that depends on none is refused when the action is set, and
  outside an action neither word names a handler, so no handler may have
  either name (`add-variable-writes-and-parent`).
- **`$parent.params.NAME`, and no `$this`.** A dependent handler reads a
  parameter of its parent wherever `$params.NAME` may stand, and `enable`
  checks it as the handler's own. `$this.params.NAME` would be
  `$params.NAME` again, so there is none. A parameter a dependent handler
  reads is in use, as one its own handler reads.

The handler's own answer is a `sent:im` too, with `by` as `handler`, so the
dependent handler starts the pause for it as well. That does no harm, and a
test such as `$ev.by == operator` narrows it.

## Rate limit

### Decided

- Every handler has a rate limit: so many firings within a period.
- `handler NAME rate period DURATION` and `handler NAME rate limit NUMBER`
  set the two.
- A handler for `state` has a pace beside it, `1s` unless
  `handler NAME rate pace DURATION` sets another: at most one `state`
  event is handed to it within it (see "`state`: where the avatar is and
  how it sits"). The rate limit still counts its firings and is the
  breaker of a handler that keeps moving the avatar.
- The defaults are `1m` and `50`. A handler where more events are expected
  is given its own.
- A handler that reaches its limit is disabled, and stays so until the
  operator enables it.

```
handler autoreply rate period 1m
handler autoreply rate limit 50
```

### Also decided

- **A firing counts when its action runs.** An event that the filter or a
  pause turns away does not count.
- **Both are values.** They can be changed while the handler is enabled,
  and not from an action (see "Dependent handlers").
- **A dependent handler has a limit of its own.** One that reaches it is
  disabled alone. The handler it depends on goes on, and takes its family
  with it when it is the one disabled.
- **The firing over the limit does not run.** With the default, the
  fifty-first firing within a minute disables the handler instead.
- **The operator is told.** A line in the operator log names the handler
  and the limit, and where the handler is shown it says why it is off.
  `autoreply status` says so too.
- **Enabling starts the count again.**

- **A period starts with a firing.** The first firing starts a period, and
  the firings are counted until it ends. The next firing after that starts
  a new period. The bot keeps one moment and one count for a handler, and
  no list of past firings. The price is that close to twice the limit can
  run in a short time, where the end of one period meets the start of the
  next.
- **The limit bounds how many firings run, not how many wait.** One firing
  of a handler runs at a time (question 7), so firings can wait, and those
  that wait have no bound of their own.

## The `autoreply` short form

### Decided

- The `autoreply` command stays. It is a short form that sets up a handler
  named `autoreply` and runs `handler` commands on it.
- It sets the handler up once, when there is none of that name. After that
  the handler is one like any other, and the operator may change it:
  `handler autoreply filter add $ev.sender not in $globals.quiet`. A form of
  `autoreply` that no longer fits the handler fails with the handler's own
  error.

### Also decided

What it sets up:

```
handler autoreply event im:avatar
handler autoreply param message type string
handler autoreply filter add $ev.offline == false
handler autoreply pause period 1h
handler autoreply pause key $ev.sender
handler autoreply pause on sent:im $ev.to
handler autoreply action im $ev.sender $params.message
```

| Form | Handler command |
|---|---|
| `autoreply message TEXT...` | Sets the handler up if there is none, then `param message set TEXT` and `enable` |
| `autoreply pause DURATION` | `pause period DURATION` |
| `autoreply refresh` | `pause reset` |
| `autoreply on`, `autoreply off` | `enable`, `disable` |
| `autoreply status` | Reads the handler's state |

The spec `im-autoreply` keeps its meaning this way, and asks the following
of the handler commands:

- `disable` forgets nothing: `autoreply off` keeps the text, the pause and
  every avatar's pause.
- `pause period` and `param PARAM set` work on an enabled handler:
  `autoreply pause 30m` works while autoreply is on.
- `enable` refuses a handler with a parameter it reads that has no value,
  as `autoreply on` is refused while there is no text.
- The short form keeps checks of its own (a text that is blank or longer
  than 1023 bytes) and its own answers.

The deprecated `[autoreply]` table of the config goes the same way as the
command.

## Variables

### Decided

Built (`replace-lists-with-variables`); `openspec/specs/variables`
specifies it.

- **One kind of variable, in two places.** A variable has a name, a type
  and a value. A handler's own are its parameters, `handler NAME param
  PARAM FORM`, which go with it when it is deleted; the globals, `global
  NAME FORM`, belong to no handler. Both take the same forms, carried out
  by one function, so the two cannot drift apart: `type`, `set`, `add`,
  `remove`, `clear`, `show` and `delete`. `handler NAME param` and
  `global` alone list them.
- **The name comes before the form**, for both: `handler greet param
  message set Away`, where `param` had the form first. The word of a form
  is no name, so the old order is answered with the new one.
- **A global is written out**: `$globals.NAME`, beside `$params.NAME`,
  wherever a value may stand and on the right of `in` and `not in`. A
  bare word there is refused, naming both.
- **`set<T>` beside `list<T>`.** A `list<T>` keeps every value it is
  given, as often as it is given, in that order; a `set<T>` holds each
  once. A test reads the two alike.
- **A type from the start, and no `any`.** `type` makes a variable, and
  nothing else does. Its type changes only while it holds nothing. A
  `Vector` is written as three numbers; a list or a set of positions is
  refused.
- **What `enable` asks.** Every variable a handler reads, in a test, a
  pause key or its action, exists, has a value where it is no list or
  set, and fits where it stands; one it does not read is asked nothing.
  Every form of `param` works on an enabled handler, but `delete` and a
  `type` that would change the type of a variable an enabled handler
  reads, which name the handler. A test reads a variable as it is when
  the test is read, an action when its command is carried out.
- **A field after an avatar, an object or a group kept in a variable**
  (`add-if-and-sub-blocks`). `$params.boss.name` reads the field off what
  `into<Avatar>()` gives for what `boss` holds, by name or by UUID, a
  lazy value with its methods; `into<Object>()` and `into<Group>()` for
  the other two. `uuid` of one kept by UUID needs no lookup. This was
  asked for by the parameters of a subroutine (`sub NAME av:Avatar`),
  and holds for parameters, globals and `$parent.params` alike. Any
  other type still takes no field: the error says what may follow, as
  the test is added where the variable is there, by `enable` otherwise.
- **A rule's sets are in its handler.** The rules of `perms` keep their
  entries and exceptions in sets among the parameters of `accept-KIND`
  (`avatars`, `except_objects`, and in `accept-script` with the kind in
  front, `anim_avatars`), so a rule goes with its handler.
- **An avatar in a variable** is a name or a UUID, as it was in a list:
  compared as a name written out is, handed to a command as that name,
  and no pause key.
- No variable is saved; the startup script makes them, before the first
  login.

### An action that writes

Built (`add-variable-writes-and-parent`); `openspec/specs/event-handlers`
and `openspec/specs/variables` specify it.

- **A write is the operator's command with `$` values.** An action may
  use `set`, `add`, `remove` and `clear` after `handler TARGET param
  PARAM`, on its own family, and after `global NAME`, and a firing
  carries them out by the function the operator's command goes through,
  handed values already read. `type`, `delete` and `show` stay the
  operator's. A value is a word written out or a `$` value; a `$` value
  that is a list adds, removes or sets every value it holds. `enable`
  checks that the variable exists and that every value fits.
- **An entity is kept by its UUID.** An avatar, an object, a group and an
  experience an action takes from an event are kept as if their UUID had
  been written, so `show` gives the UUID and the operator's `remove` and
  a test with `in` find it. One that has no UUID has the command refused.
  A value read from another variable is kept as that variable keeps it.
- **`this` and `parent` are kept as written** (see "Dependent
  handlers"), and `$parent.params.NAME` is the one way to read another
  handler's parameter.
- **A filter is read when the event arrives.** Two events that arrive
  before the first is acted on both pass a test against a set the first
  would fill; a pause key and a pause keep it to one, since a firing looks
  at its pause when its turn comes.
- **In order, and quiet.** A write is carried out when the firing comes
  to it: what follows reads it, a refused command before it without `try`
  leaves it undone, and no RLV restriction refuses it. It writes no line
  of its own to the log; the line of the action stands for it.
- **Written is in use.** A variable an enabled handler writes is held
  against `delete` and a change of type, as one it reads is, and a
  parameter by every handler of its family that reads or writes it.

Not taken:

- Reading the filter again when the firing's turn comes, so that a set
  filled by the first firing stops the second: a test would then be
  read twice, at arrival and at the turn, with two outcomes to explain;
  the pause already does this.
- Keeping an avatar by its name, as a name written out is: the name can
  change and has to be looked up, the UUID is in the event, and `remove`
  with it would not find it.
- Reading a sibling's parameters, or any handler's by name: a handler
  would then depend on one it is not named after, and deleting that one
  would leave it reading nothing.

### Counters and counts

Built (`add-counters-and-counts`); `openspec/specs/variables` and
`openspec/specs/event-handlers` specify it.

- **`add` and `remove` count on a number.** On a variable of the type
  `int`, `float` or `amount` they add one value to it and take one away,
  for the operator and in an action, and answer with the new value as
  `set` does: `global seen add 1` is answered `global seen = 5`. The two
  forms that fill and empty a set are the two that raise and lower a
  number, so no new form and no name a variable might have is taken.
  `Type::counts` names the three types, so that the operator's form,
  the write and `enable` ask one place.
- **The step has the variable's type.** An `int` is counted by an `int`,
  an `amount` by an `amount`, a `float` by a `float`, read as `set` reads
  it or, in an action, a `$` value that fits by `Type::fits`: `global paid
  add $ev.amount` on an `int` is refused by `enable`, and `global paid add
  $ev.amount.into<int>()` counts, with the cast `add-value-expressions`
  built.
  An `int` takes a minus; an `amount` has none, so only `remove` lowers
  it. One value and no more.
- **A result the type cannot hold is refused**, with the variable and its
  type named, and the value stays: an `amount` below nothing or above the
  largest sum, an `int` past the bounds of 64 bits, a `float` that is no
  finite number.
- **A number has to be set first.** `add` and `remove` on one that has no
  value are refused, naming `set`, and `enable` asks a number an action
  counts on for a value, as it asks one a handler reads. Only `delete`
  takes a value away, and it is refused for a variable an enabled
  handler writes, so what `enable` saw holds for every firing.
- **`count()` is a last step that gives an `int`**: how many values a
  list or a set holds, a value held twice by a list counted twice, after
  a variable (`$params.NAME.count()`, `$globals.NAME.count()`,
  `$parent.params.NAME.count()`) and after a list of values of an event
  (`$ev.permissions.count()`, `$ev.buttons.count()`). It stands wherever
  an `int` may, and nothing follows it but `into<T>()`
  (`add-value-expressions`). A list that holds nothing counts
  `0`; the count of an absent list is absent. After a text, a number or a
  record `enable` refuses it, saying it is for a list and a set. A
  counted variable is read by the handler, and held against `delete` and
  a change of type, as any variable it reads.
- **A filter is read when the event arrives**, for a counter as for a
  set an action fills: two events that arrive before the first is
  counted both pass `$params.n < 3`, and a pause keeps it exact.

Not taken:

- `sub`, and `incr` and `decr`: a new word each, where `remove` already
  is the form that takes away, and a word a variable might be named.
- Counting from nothing as from zero: it saves one line of a script, and
  a handler that reads the number needs the line anyway, since `enable`
  asks a variable that is read for a value. One rule for both is simpler.
- Clipping an `amount` at nothing: a budget that silently stops at zero
  hides that more was taken than there was; `try` goes on where an action
  wants to.
- `count()` of a text, as its length: a different question from how many
  values a list holds, and one the methods of a text can answer later.

### Values in braces and casts

Built (`add-value-expressions`); `openspec/specs/event-handlers` and
`openspec/specs/startup-script` specify it.

- **A value may be written in braces**, `${ev.sender.name}` for
  `$ev.sender.name`, wherever a `$` value and a list the bot keeps may
  stand. The braces hold the whole argument.
- **The braces are found by the splitter, at the start of an argument.**
  `control::split`, which a line of the startup script, of an action, of
  the XMPP control contact and of the web console goes through, keeps an
  argument that starts with `${` as it is written up to the first `}`
  that is not between double quotes. One that is not closed is text, so
  `say the price is ${5 or so` says what it said; a handler's command
  refuses it, as it refuses a `$name` that is none.
- **A call with arguments is written in braces**, its arguments separated
  by commas: one that starts with `$` is a value, any other a word written
  out. A table of methods says what each takes; `zone(ZONE)` takes one
  zone written out and may be written without braces, and every other
  method takes nothing.
- **`into<T>()` turns a value into one of the type T**, for the casts
  that need no lookup: `int` and `float` into each other, `amount` and
  `int` into each other, the numbers, a `uuid` and a `duration` into
  `string`, and `string` into `int`, `float` and `uuid`. It follows a `$`
  value only and needs no braces, and what follows it is what follows a
  T. A value that does not convert gives null, as an absent value is. A
  cast the table does not have is refused by `enable`, naming both types.
- **A `float` gives the whole number towards zero.** A height, a distance
  and a coordinate nearly always have a fraction, so the number is what a
  message and a counter want; LSL's cast to an `integer` does the same.
  An `int` gives the nearest `float`, exact up to 16777216.
- **As text, a value is what `show` writes**, and from text it is read as
  a word written out of that type is, by `events::read`.

Not taken:

- Null for a `float` with a fraction: the cast would be useless for the
  one thing it is for. A `floor()` or a `round()` can come as methods of
  a `float`.
- A looser reading of a text, with blanks around a number or an exponent:
  `$ev.text.into<int>()` and `global n set WORD` would then disagree.
- A cast of a type into itself: it costs nothing to let through, but it
  is always a mistake while the type cannot be left out.
- Following the brackets of any word that starts with `$`, with no
  braces: `say $ev.text (really)` sits too close to it, and it would have
  left a value inside text no form; a template now has one (see
  "Templates").
- A splitter of its own for the commands of a handler, which would have
  to agree with the other on everything but the braces; and nested
  braces, which no value needs.
- `into<T>()` as one more string step, as `zone(ZONE)` was: a path is a
  list of typed steps now, so that the methods that take values as
  arguments can come as rows of the table.

### Counting and searching the lists the bot keeps

Built (`add-list-values-and-find`); `openspec/specs/event-handlers`,
`openspec/specs/value-lists` and `openspec/specs/bot-handlers` specify
it, and `docs/objects.md`, "Lists the bot keeps", says what a list holds.

- **A kept list is a root of a value**, with the method it is read with
  and what is read of it: the list itself, which only `in` and `is
  empty` take; `ready()`; `count()` and the steps after it; or a search
  with its field, its value and the steps after it (`Word::Kept`). A
  search is no step of a path: its value is a value of the handler, with
  its root and its variables, which `russel-core` does not know, and it
  is read from the bot rather than from the event.
- **`find()` and `find_quick()` are two rows of the method table** that
  take a field written out and a value written out or a `$` value. A call
  with arguments is written in braces. `enable` checks that the field is
  one of the element's type, and that the value reads as, or fits, the
  type of the field's value.
- **A search reads its value first**, then the list as for a test on it,
  then, for `find()` on a lazy field, the names of the list, then the
  elements, compared by `events::equal`. A null value gives null and
  waits for nothing, as a test whose left side is absent does.
- **Where the names do not come, the search is made with what the bot
  has**, with the line of the failed lookup, so that one friend whose
  account is gone does not make every search by name fail.
- **One lookup for the names of a list** (`Lookup::FriendNames`,
  `Lookup::NearbyNames`), answered with `Found::Listed` once no element
  wants a name, through the names the message log asks for.
- **The `View` gives the elements in the order of their UUIDs** when the
  value is read, so an action after a `sleep` reads the list as it is
  then, and the first of several matches stays the same.
- **`show` writes a search in braces**, the field bare and a written
  value always in double quotes.

Not taken:

- Typing a kept list as a `lazy<list<T>>` and refusing it at `enable`
  where no list may stand: a dozen errors would move from the command
  that writes the value to `enable`, for no gain.
- A `Lookup::Names` for each element: a region of forty avatars would be
  forty rounds of lookups. A lookup that carries the UUIDs would not be
  `Copy`, and not one lookup for two handlers reading the list a moment
  apart.
- Null where the names do not come: one account that never answers
  would spoil every search of the list.
- The order the grid lists them in, or that of arrival: it would change
  from one list of the simulator to the next.
- Quoting a written value only where it needs it: a rule for when a word
  may go without quotes, for the cost of a pair of quotes on a UUID.
- Ending a search early where a name the bot has matches: it would give
  another element than the full search where two share a display name.
  Left until a handler shows the need.

### The avatars of the grid

Built (`add-avatar-directory`); `openspec/specs/event-handlers`,
`openspec/specs/bot-events` and `openspec/specs/bot-handlers` specify
it, and `docs/objects.md`, "`$grid`", says what each lookup finds.

- **A lookup of the directory is a root of a value** (`Word::Grid`):
  which of `by_name()`, `by_uuid()` and `lookup()`, its argument, the
  method it is read with, the steps after it, and whether it was written
  as a cast. It is read in order: the argument, which lookup, what the
  bot has, the event's outcome, then the steps after it. `ready()` is
  whether the bot has the avatar, and never asks.
- **`into<Avatar>()` is read as that root**: the value before the cast
  becomes the argument of `lookup()`. The table of casts has the two
  pairs, so that the error of every other source lists them.
- **One new lookup, by name, that stays `Copy`**: `Lookup::Avatar` holds
  the lower-case full name in 63 bytes, the longest a first and a last
  name of 31 bytes make with the blank; a longer text is no name. By UUID
  the lookup is `Lookup::Names`, which an event shares with
  `$ev.sender.display_name`.
- **The bot answers from what it knows and otherwise joins the
  command's search**: `Commands::known` and the names of the message
  log first, and then the search `im` makes for a name, started or
  joined, so that a command and a handler that want one name make one
  request. A name found is kept in `Commands::known`.
- **Not found is a lookup that failed**, with its line, once for an
  event; `must()` gives the firing up or turns the event away.
- **5 seconds, and nothing remembered of a failure**: the time limit of
  every handler's lookup, and the next event that reads the name asks
  again.
- **`show` writes the root in braces**, a written name in double quotes,
  and a cast as a cast, bare.

Not taken:

- Reading the cast in the core, as the others are, with `Read::Needs`
  for the search: it could not serve `quick()` and `ready()`, which ask
  what the bot has without asking, and the cast would live in two crates.
- `into<lazy<Avatar>>()`: `into<Avatar>()` already gives the lazy value.
- Giving up `Copy` and holding a `String` in the lookup: every match and
  every closure that moves one would change, in three crates, for one
  variant; and a number that stands for the name, with a table the
  handlers and the bot must agree on.
- A second search of its own beside the command's: two requests and two
  memories for one name.
- A `lazy<Avatar?>` for which nobody is an answer, null with no line: it
  would make `must()` useless for `im $ev.text.into<Avatar>().must()
  hello`, and give this lookup another rule than every lazy field.
- The command's 10 seconds, or a time limit of its own: a filter holds
  back the events behind it while it waits.
- Remembering that nobody has a name: it would need a lifetime and a way
  to forget it once the avatar is made.
- Looking among `$friends` and `$nearby.avatars` by display name where
  no legacy name matches: a display name is not unique, and `find()`
  over those lists says which list is meant.

### The groups of the grid

Built (`add-group-directory`); `openspec/specs/groups`,
`openspec/specs/event-handlers`, `openspec/specs/bot-events` and
`openspec/specs/bot-handlers` specify it, and `docs/objects.md`,
"`$grid`", says what each lookup finds.

- **The search in the protocol is one request and an event for each
  answer**: `messages::dir_find_query` builds `DirFindQuery` (Low 31),
  and `DirGroupsReply` (Low 38) is read into the groups of the message,
  an entry of a null UUID left out, `SearchOrder` read over.
  `Session::find_group` sends it with the flags of groups and of the
  three ratings and the start 0, and every answer is a
  `SessionEvent::GroupsFound`, an empty list for one that found none.
  The session keeps nothing of a search; whose query it is, is the
  bot's to know. All three ratings are asked for, since a handler names
  a group without knowing its rating; and the text goes as it is, not
  without its short words as a viewer sends it, since OpenSim matches it
  as a part of the name.
- **One new lookup, by name, that stays `Copy`; by UUID the one there
  is**: `Lookup::GroupNamed(GroupName)` holds the name without the
  blanks around it and in lower case, made as `AvatarName` is from one
  inline text of 63 bytes, which has room for a name of 35 bytes that
  grows in lower case; a text that is empty or longer than 35 bytes is
  the empty name and fails at once. By UUID the lookup is
  `Lookup::Group`, the lookup of a group's name, which was there.
- **The bot answers from what it knows, and otherwise searches**: the
  avatar's groups, then `Told::groups`, one of the name answering and two
  failing; otherwise the search, noted in `Bot::group_searches`.
  `Bot::groups_found` answers with the one group of the name and keeps
  its name in `Told::groups`, fails for two, fails at once for a first
  answer without a group, and otherwise notes the time; a search fails
  `GROUP_SEARCH_SETTLE`, one second, after its last answer, since the
  grid marks no last message and an answer of many groups comes as
  several, while the 5 seconds of every lookup would hold an event that
  names a part of some names for that long each time.
- **`$grid.groups` is the same root with a second collection**:
  `GridRoot` holds which collection it is of; the reading, the typing,
  the methods, the failure and `Display` are those of `$grid.avatars`
  but for the type and the lookup. `View` has two questions for it, the
  group of a name and of a UUID as far as the bot has them.
- **`into<Group>()` is read as that root**, as `into<Avatar>()` is, and
  the table of casts has `string` and `uuid` into `Group`.
- **Not found, two of a name, and no memory of a failure**: a lookup
  that failed, as for an avatar, and two groups of one name fail it too,
  as a `group` command refuses such a name.

Not taken:

- A general `DirFindQuery` with the answers for people, events and
  places: only groups have a use, and each answer is a message to read
  and test.
- `Lookup` holding a `String`: as for the avatars, it is copied and
  hashed all over three crates.
- Every group of an answer kept in `Told::groups`: up to a hundred names
  for a search of one, which nothing asks for.
- A second root, `Word::Groups`: everything but the type and the lookup
  would be written twice, and a third collection is planned.
- Failing on the first answer without the name: the group may be in the
  second message of the answer.

Open, about Second Life (tried on OpenSim only):

- Whether Second Life answers `DirFindQuery` for groups with the flags
  sent here, what it does with a rating the account may not see, and how
  it matches a text of several words or one with a word of two letters.
  To be tried with an account there; what is found goes into the README,
  and a change of the request into a change of its own.
- Whether `group info` and `group join` should take the name of any
  group through this search, and whether the operator wants a
  `group find`.

### The objects nearby

Built (`add-nearby-objects`); `openspec/specs/value-lists`,
`openspec/specs/event-handlers`, `openspec/specs/bot-events`,
`openspec/specs/bot-handlers`, `openspec/specs/avatar-commands`,
`openspec/specs/area-scan` and `openspec/specs/rlv-restrictions` specify
it, and `docs/objects.md`, "`$nearby`", says what the list holds.

- **`$nearby.objects` is the fourth `Listed`, and `scan()` a part of its
  root**: `Listed::Objects` holds the distance of a `scan()` (none, one
  written out, or a `$` value), read only directly after
  `$nearby.objects`; what follows is what follows the list. A distance
  written out is read by the rule of `scan`'s `<distance>`, kept to whole
  numbers, when the command is run; a `$` value is typed an `int` by
  `enable` and read before the list. A search of the objects takes
  `uuid`, `name` and `placement`.
- **Two lookups, both `Copy`**: `Lookup::Objects(Reach)`, the list within
  a reach (0 for the region's distance, 1 to 1024 metres, and one value
  for a distance that is none), answered with `Found::Listed`; and
  `Lookup::Object(Uuid)`, what the simulator has described of one object,
  answered with `Found::Described`. `Value::object` gives every object
  with a UUID `placement` and `distance` behind the second, as it gives
  `owner` behind `Lookup::Owner`.
- **A lookup has the time limit of its kind**: `Lookup::limit()` is 30
  seconds (`SCAN_LIMIT`) for the list and 5 for every other. At its limit
  the list is answered with what the bot has, not failed.
- **The bot answers a list as a scan is answered**: the part of
  `Commands::look_objects` that asks for the properties a list wants is a
  function of its own (`commands::reach_objects`), with a `scan::Query`
  that reaches the root prims in the world and those the bot's avatar
  wears. The lookup cuts its reach to RLV's vision limit, starts and
  raises the scan, and is looked at every 250 ms, where the commands'
  scans are; it is answered once the surroundings have settled and no
  object of the list wants properties. An object's lookup asks no
  properties, and fails once the surroundings have settled without it.
- **Known as far as a lookup listed, for one stay**: the bot notes how far
  the lookups answered in the stay listed, and `View` gives the list
  within that distance and not further, so that a further `scan()` is
  looked up and raises the scan. The note and what the lookups found are
  forgotten when the avatar leaves the region or the session ends, and a
  lookup under way fails then.
- **`find_quick()` starts no scan**: after `$nearby.objects` without a
  method it reads the list as `quick()` does, since the lookup of that
  list starts the object scan of the region; `get()` before it waits.
- **Once for an event**: the outcome is kept with the event. Where the
  `View` no longer gives the list and the event keeps its lookup as
  found, as after a `tp` in the action, the kept outcome is dropped and
  the list asked for once more, once until the bot gives it.

Not taken:

- `scan()` as a step of a path that gives a list value: a list is no
  value yet, and a step cannot ask the bot.
- The 5 seconds for the list too: a first scan is not settled before 3
  seconds without anything new, and a region with many objects takes
  longer, so the list would fail in exactly the regions it is wanted in.
- The list ready once the scan has settled: with `scan_distance` it
  settles with no object named, and `find_quick(name, ...)` would find
  nothing.
- `placement` and `distance` as plain fields, or filled as the event is
  made: plain, they would be absent on every object of an event without a
  scan in the region; filling them needs what the session knows wherever
  an `events::Object` is made, and is left open.
- What other avatars wear and child prims as elements: asking for the
  properties of everything everyone wears is traffic no handler asked
  for.

### The objects nearby, looked up

Built (`add-object-lookups`); `openspec/specs/event-handlers`,
`openspec/specs/bot-events`, `openspec/specs/bot-handlers` and the other
specs of `add-nearby-objects` specify it, and `docs/objects.md`,
"`$nearby`", says what a name and a UUID reach and why.

- **The three lookups of `$grid` after `$nearby.objects`**, and after its
  `scan()`: `by_name()`, `by_uuid()` and `lookup()`, each an `Object`
  read as a lazy field is; `into<Object>()` is `lookup()` of the value
  before it, with the scan's own distance. The reader's `Collection` has
  the objects nearby, and a `GridRoot` of them the `Scan` before the
  lookup; a lookup after anything else of the list is refused.
- **By a name among the list, by a UUID among everything described**: a
  name is compared whole, whatever its case (`events::ObjectName`, 63
  bytes at most), with the nearest of several taken; a UUID finds a
  child prim and what another avatar wears too, as `touch` with the UUID
  reaches them.
- **Two lookups, answered without a value**: `Lookup::ObjectNamed` and
  `Lookup::ObjectOf`, each with its `Reach`, both `Copy`, both of
  objects and neither a list, with the list's 30 seconds; both answered
  with `Found::Here`, the object then read from the `View`
  (`View::object_named`, `View::object_of`), so that the distance is that
  of the moment. An event that keeps the lookup as found, where the
  `View` no longer gives the object, asks once more.
- **Answered as soon as the bot has the object**: looked at where the
  lists are, they ask for the properties the list within the reach
  lacks, by a name, or for those of the one prim, by a UUID; one by a
  name fails once its list is complete, one by a UUID once the
  surroundings have settled. A name that is none and a reach that is
  none fail at once, asking nothing.

Not taken:

- A UUID among the list only: `touch $params.button.into<Object>()`
  would fail for a button of a linkset, the commonest case.
- Waiting for the whole list, as `find()` does: up to 30 seconds in a
  slow region where the one object wanted is named within the first. Of
  two objects of one name the lookup may give the further where it was
  named first; `find()` waits and gives the nearest, and the README puts
  the two side by side.
- The object in the answer: kept with the event, it would be read though
  it had moved or gone.
- `Lookup::Object(uuid)` for `by_uuid()`: it asks no properties, has no
  reach and fails after 5 seconds, as the object of an event needs it.
- `must()` writing the reason of the failed lookup: it gives the firing
  up, or turns the event away, with the line every lazy value has; the
  reason is written for `get()`.

### Templates

Built (`add-string-interpolation`); `openspec/specs/event-handlers`,
`openspec/specs/startup-script` and `openspec/specs/xmpp-gateway` specify
it, and `docs/objects.md`, "Literals and `$` values", says where it sits
among the forms of a value.

- **A text with values is marked with a `$` in front, `$"TEXT"`**, and
  `${"TEXT"}` is the same by the rule of braces: `unbraced` turns it into
  `$"TEXT"`. A text between double quotes without the `$` stays text, as
  it was, so no handler that is written reads otherwise. `show` gives
  `$"TEXT"`.
- **The splitter keeps it whole.** `control::split` keeps an argument
  that starts with `$"` outside double quotes as it is written, up to the
  quote that closes it (`control::quoted_end`), and goes on after it as
  any other; without that its quotes would be taken off. One that is not
  closed is a command that ends inside double quotes.
- **Two layers: the quotes, then the template.** A written template is
  read first as a part between double quotes, `\"` and `\\` included,
  which gives its TEXT; TEXT is then cut into pieces: `${` starts a value
  that goes to the `}` `braced_end` finds and is read by `Word::read` with
  its braces, `\$` is a `$` as text, and everything else is text. The text
  a variable holds is cut the same way, so a value's quoted argument is
  written `\"` in a written template and with plain quotes in a kept one.
  A `$` that no `{` follows is text, which is why `\$`, and not `$$`, is
  the way to write a `$` before a `{`: `L$${ev.amount}` reads as it looks.
- **One `Word`, two sources**: `Word::Template` with
  `Template::Written`, its pieces, and `Template::Var`, the variable of
  `$$params.NAME`, `$$globals.NAME` or `$$parent.params.NAME`
  (`${$params.NAME}` in braces). `$$` is followed by a variable only;
  `$${` and `$$` before another root are refused with the forms, and `$$`
  before anything else is a word as before.
- **A value of a template is a `string` or what `into<string>()` casts**,
  put in as that cast gives it; a lazy value is read as `get()` reads it,
  the first lookup a value needs is the template's, read again when it is
  answered, and a null value makes the template null, which gives the
  firing up as any absent value does. `enable` refuses any other type,
  naming it.
- **No template in a template**, in the arguments of a value's methods
  either (`Word::holds_template`); the reader of pieces checks it for a
  written template and a kept text alike, which also keeps a kept
  template from reading itself. What a value puts in is never cut again.
- **A kept template is typed twice.** `enable` asks its variable to be a
  `string` and reads the text it holds then as a written template, so
  that a slip is found there; a variable without a value passes. Each
  time the value is read the text is cut and typed again for the
  handler's event (`Scope::event`): one that does not read makes the
  template null, with a line in the log that names the handler, the
  variable and the reason, once for the event (`Values::faults`). The
  pieces of the last text cut are kept beside the word (`template::Cut`,
  shared by its clones), so a firing read again after a lookup does not
  cut it again.
- **Only a variable is a kept template.** A variable is set by the
  operator, or by an action the operator wrote; the text of an event is
  somebody else's, and `$$ev.text` would let whoever writes to the avatar
  read every variable the handler can read, start lookups of the grid and
  raise the object scan. An action can still copy `$ev.text` into a
  variable that is read as a template; the README says not to.

Not taken:

- The braced form only, `${"TEXT"}`: it would have left the splitter
  alone, and had every message carry two more characters for nothing.
- Quotes that nest inside the braces of a written template: the
  splitter would have to follow values inside text inside values to find
  where an argument ends.
- `$$` as the way to write a `$`: `L$${ev.amount}` would then be `L$`
  and `{ev.amount}`, against how it reads.
- `$$` before any `string` value: one character more for the operator who
  knows what they do, and an open door for the one who does not.

Still open: a value without braces inside a template
(`$"Hello $ev.sender.name"`), with a rule for where it ends; a method or
a cast after a template; formats for numbers and times; and whether
setting a `string` variable that an enabled handler reads as a template
should check the new text then.

### Not taken

- Keeping `list` as another name for `global`: two words for one thing,
  and a list one handler reads kept where all can.
- A bare name, or `$params.NAME`, falling back to a global of that name:
  a name would then mean one thing or another by what else exists.
- Globals for the rules (`accept_tp` and the like): they would outlive
  the handler, which is what a parameter of the handler avoids.

## If blocks

Built with `add-if-and-sub-blocks`.

```
handler greet action
  if $ev.text == one
    say 1
  elif $ev.text == two
    say 2
  else
    say many
  end if
end action
```

### Decided

- **Branches.** `if CONDITION` opens the block, `elif CONDITION` and
  `else` start the branches after it, `end if` closes it, and the end of
  the body closes it too. `elif` is one word: `else if` is refused,
  naming it, and so is `else` with words after it. `try` and `spawn` do
  not stand in front of `if`: the block is no command whose answer could
  be waited for or let go.
- **A condition is a filter expression.** It is read by the reader of
  `filter expression` and kept as `Expr`; `show` gives it back as an
  expression is shown, `not`, `and` and `or` in place of `!`, `&&` and
  `||`, and the branches two blanks further in than their line.
- **The first branch that holds.** Conditions are read in order, with the
  three outcomes of a test: one that does not hold or is not decided
  passes on, and `else` is taken where none holds. A condition is read
  when the block is reached, with the values a command at that place
  reads, so a write before it counts; a condition after the one that held
  is not read, and so asks for no lookup. One that needs a lookup has it
  made first, as a filter does; the branches whose conditions did not
  hold are not read again after it. A lookup that fails is read as
  absent and logged; where `must()` cannot give its value, the firing is
  given up there, as for a command.
- **One engine.** The firing's place in its action is a cursor of frames:
  the action, and a frame for each branch it went into. A branch is
  carried out as the commands around it are, `try`, `spawn` and `sleep`
  included, and a refusal ends the action. The block writes no line to
  the operator log.
- **Checked by `enable`.** Each condition is checked as a test of the
  filter, against the handler's event, and every branch as the other
  commands of the action, so the event's restrictions hold for a branch
  a firing may never take. A global that a condition names is read by
  the handler: `global NAME delete` and `type` are refused while it is
  enabled.
- **Not taken.** A `switch` over one value, which `elif` does as well;
  `if` as one line with its commands after a word such as `then`, which
  would need a second reader of the commands of an action; and reading
  every condition before the block, which would look up for branches that
  are not taken.

## Subs

Built with `add-if-and-sub-blocks`.

```
sub invite_if_name_matches av:Avatar name:string
    if $params.av.name == $params.name
        group invite MyGroup $params.av
end sub
handler greet action spawn call invite_if_name_matches $ev.sender "Jane Doe"
```

### Decided

- **Kept by the bot, as handlers are.** `sub list`, `sub NAME show` and
  `sub NAME delete`, and a block or `sub NAME PARAM... BODY` that defines
  or replaces one in its place. Nothing is saved: the startup script
  defines the subs a bot starts with. A sub block stands outside every
  other block; an action has no `sub`.
- **Typed parameters.** `NAME:TYPE`, a type a variable may have; the
  arguments are read into variables of those types, which the body reads
  as `$params`, fields after an avatar, an object or a group included.
  A list or a set came with `add-locals-for-and-return` (see "Locals, for
  blocks and return" below).
- **No event and no handler.** `$ev`, `$parent.params`, `this` and
  `parent` are refused in a sub's own commands as it is read, and a
  sub's commands on handlers name them. A body is checked against an
  event with no field (`events::NO_EVENT`), its parameters and the globals,
  by the checker `enable` uses.
- **`call`, or the sub's name.** A word that is no command and names a
  sub when the line is read is a call. `show` writes `call` always, so an
  action reads back the same after the sub is gone; `enable` looks for a
  sub that was not there when the action was set.
- **One engine.** A call pushes the sub's steps, taken as the call
  starts, onto the firing's cursor with its arguments; a refusal unwinds
  to the call, which `try` lets go. `spawn call` is a run of its own in
  `Handlers.runs`, driven by the same task code, whose commands are the
  handler's and hold back events as the firing's would.
- **Checked where it is used.** `enable` walks the calls an action
  reaches, so the event's restrictions hold for every command of every
  sub reached, and the globals those read count as the handler's.
  Replacing a sub checks its callers again, the enabled handlers among
  them, and deleting one is refused while it is called.
- **No cycle.** A definition that would let a sub call itself, directly
  or through others, is refused, naming the subs of the cycle: there is no
  depth limit to reason about.
- **Not taken.** Values a sub gives back, default arguments and a
  variable number of them (loops, `return`, locals and list parameters
  came later, see below); and inlining the sub's commands into the action at `enable`, which would
  hide which sub a line came from and keep a call from seeing the sub as
  it is.

## Locals, for blocks and return

Built with `add-locals-for-and-return`.

```
sub greet avis:set<Avatar>
  for av in $params.avis
    im $locals.av "Greetings to our faithful subscriber"
  end for
end sub
local subscribe_list type set<Avatar>
local subscribe_list add "Jane Doe" "John Roe"
call greet $locals.subscribe_list
```

### Decided

- **A local is a variable of its block.** `local NAME type TYPE` and
  `local NAME set|add|remove|clear`, read by the reader of `global`'s
  writes; no `show` and no `delete`, since the block's end deletes it.
  `$locals` is a fourth home beside `$params`, `$globals` and `$parent`,
  read wherever a variable may stand, templates included.
- **Scope is checked statically.** `check_steps` carries a `LocalScope`
  down the steps: a local is in scope from its line to the end of its
  block and in the blocks inside it, a name taken in scope is refused
  with the line that took it, and one whose block has ended is free
  again. A local is no variable of the bot, so `enable` asks for no value
  of it and no global count is kept of it.
- **Locals live in the cursor's frames.** Each frame of a firing's
  cursor has its own `Vars`, made when the frame is entered and dropped
  when it ends; `$locals.NAME` is searched from the innermost frame out
  to the frame of the innermost call, so a sub sees none of its caller's
  and two firings share nothing.
- **Not where no block is.** A filter, a pause key and a template kept
  in a variable are read outside every block, and `Locals::Refused`
  refuses `$locals` there, a filter and a pause key when they are set.
  A nested handler body is a handler of its own, and reads none either.
- **The startup script's locals.** The bot tells the handlers that a
  command comes from the script (`Handler::in_script`), and they keep
  the script's locals in `Handlers.script_locals` until the script ends
  (`Handler::script_ended`). A top-level block or call of the script
  reads them; a sub body and a handler body do not. An `Origin::Script`
  on every request was weighed and not taken: the requests have no
  origin today, and every interface would have had to carry one.
- **For blocks repeat a frame.** `for NAME in VALUE` reads the elements
  once (a kept list as the right of `in` reads it, waiting for it if it
  must), enters the body's frame with the first in the loop variable,
  and `Cursor::advance` enters it anew, locals made anew, for each next
  one. VALUE is `Over`: a kept list, or a `$` value whose type is a list.
  The loop variable's type is the element type, and an avatar a variable
  held by name keeps how it was written.
- **Return unwinds the cursor.** `return` truncates the frames to the
  innermost call, or clears them all, which ends the run as a success: a
  firing's pause starts, a call's caller goes on, a top-level block is
  answered with what it did.
- **Lists handed to a sub are copies.** A parameter of the type
  `list<T>` or `set<T>` takes a `$` value that is a list of T, a list
  the bot keeps among them; the call copies its elements, each once for a
  set, so neither side sees the other's later changes. A written argument
  is refused: there is no written form of a list on one line that would
  not be read as several arguments.
- **Not taken.** `break`, `continue` and `while`; values that a sub or
  `return` gives back; locals read as a bare `$NAME`; and `local` or
  `for` in a filter or a pause key, which are read before any block.

## What the features to be replaced do today

A handler that takes the place of a feature has to be able to say what the
feature does now. This is the list to check the design against.

### Autoreply (`im-autoreply`)

| Today | Needs from the event system |
|---|---|
| Answers `im` of avatars only | `im:avatar`, where `sender` is an `Avatar` and can be passed to `im` |
| Does not answer a stored message | `filter add $ev.offline == false` |
| Does not answer a message RLV blocks; the RLV reply goes out in its place | Rule 1 above |
| Sends with IM dialog 20 | `im` from a handler is automatic by default |
| One answer per avatar per pause, also when two messages arrive close together | `pause period`, `pause key $ev.sender`, with the pause looked at when the firing's turn comes |
| The pause starts only once the answer has gone out; an answer RLV holds back starts none | The pause starts when the action succeeded, not when the handler matched |
| The operator's `im` to an avatar, and an owner's message through XMPP, start that avatar's pause again | `handler NAME pause on sent:im $ev.to`, which sets up a dependent handler |
| `autoreply refresh` forgets every pause | `handler NAME pause reset` |
| `sendim` and `sendimto` hold the answer back; `startim` does not; `rlv mode override` exempts nothing | A handler's action is held to RLV as the bot's own doing |
| The setting commands run before the first login | `handler` commands are setting commands of the startup script |

### Auto-accept (`perms autoaccept`)

The first change left auto-accept as it was (question 8). The change
`add-autoaccept-handler` made it a handler written in Rust,
`autoaccept::Accepter`, and `add-autoaccept-short-form` has removed that
handler: `perms autoaccept` and `perms revoke` are a short form over
scripted handlers and the sets among their parameters now (README, "The
handlers and sets of the rules"). The first column is what the rules did in Rust, the second what
a scripted handler says in its place, which `add-scripted-requests` has
built, and the third what the short form makes; where a scripted handler
says something other than the rule did, the cell says so. `stands_for`
and `covers`, the rules as code, are kept in the tests of `scripted` as
the measure the short form's handlers are held to.

| The rules in Rust | Needs from the event system | In the short form |
|---|---|---|
| A rule per kind: nobody, a list, or everyone | No handler; a handler with `filter add $ev.sender.person in LIST`; a handler with no test. Built: a handler is made for an event, not for a kind, so `request:script` takes a test on `$ev.permissions` beside it | Built: no handler; `accept-KIND` with its entry on the kind's sets, parameters of `accept-KIND`; `accept-KIND` without it. The script permissions share `accept-script`, which has an entry for each permission whose rule is not `all` |
| Exceptions to "everyone" | `filter add $ev.sender.person not in LIST`, and for an object `filter expression $ev.sender.person is null or $ev.sender.person not in LIST`, which lets through a group's object and one whose owner the grid has not confirmed: no avatar is behind them, so no avatar on the list matches them. Built | Built: the sets `except_...` among the parameters of `accept-KIND` (`KIND_except_...` in `accept-script`) and an entry that the request is `not in` one, while it holds something, with `is null` in front for `inventory`, `experience` and the script permissions; in `accept-script` it begins with `$ev.permissions not contains KIND`, so it keeps its sender out of the requests for that permission only. `group` keeps the plain test, see the inviter's row |
| An avatar stands for its objects | `$ev.sender.person`. `$ev.sender in LIST` is the avatar itself and no object of it. Built | Built: the test on `accept-KIND` reads `$ev.sender.person` |
| A UUID stands for an object, an experience or the group of an invitation too | `$ev.sender in LIST`, `$ev.experience in LIST`, `$ev.group in LIST`, joined with `or` in one expression. Built: the lists have the types `Object`, `Experience` and `Group`, so one list cannot hold all three as a rule did | Built: one expression on `accept-KIND` that names every set of the kind, and a UUID in every set of the kind |
| An unconfirmed owner matches nothing | Rule 2 above; `claimed_owner` is a `string` apart from `owner`; an absent `sender.person` fails closed. Built | Built: no test reads `claimed_owner` |
| A script that asks for several kinds is accepted only when every kind is | For each permission, `$ev.permissions not contains KIND or ...` with the permission's own tests; `$ev.granted contains KIND` for what RLV grants. Built | Built, and since `add-locals-for-and-return` different on purpose: `accept-script` grants the permissions whose rules cover the request and what RLV grants with them, with an `if` block for each permission in its action and `accept $ev $locals.grant`; a request no rule covers waits whole. The table marks the cases that are granted part as `part` |
| An invitation with a fee is never accepted by itself and waits for `accept group --pay` | `fee`, and either the same rule for a handler's `accept` or a handler's own right to pay (see below). Built as the same rule: `accept $ev` never pays, and `filter add $ev.fee == 0` keeps a handler from trying | Built: `accept-group` has `$ev.fee == 0` |
| An invitation whose inviter's UUID was not found can still match a rule by the inviter's name | `inviter_name`; `docs/objects.md` leaves `sender` absent then. Built: `$ev.inviter_name` is a `string`, compared letter for letter with `==` or against a list of the type `string`, and not as an avatar's name is | Built, and stricter: the entry reads `$ev.sender.person`, which is absent then, so the invitation waits; and so it does once `group` has an exception that is an avatar, since the rules match an inviter by the name the invitation gives and `is null` would let through one they refuse. This is the gap that is left |
| What is not accepted waits for the operator | The event fires for a waiting request, and a handler that does not act leaves it waiting. Built | Built: `accept $ev`, and nothing else |

A test runs `stands_for` and the `accept KIND WHO` of the commands
(`perms::Request::matched_by`) over the same requests and entries, so
that the two cannot drift apart; another runs a table of requests and
rules through `covers` and through the handlers the short form makes, so
that the handlers accept nothing the rules refused, and leave waiting
only what a requirement names. That table is read permission by
permission now: a handler grants no permission for which `covers`
refuses the request.

A matrix of kinds is one handler with a condition for each kind:
"`anim` from everyone, `attach` from everyone but one avatar" is
`accept-script` with the `if` block `$ev.permissions contains anim` and
the block `$ev.permissions contains attach and ( $ev.sender.person is
null or $ev.sender.person not in $params.attach_except_avatars )`.
Without expressions it took a handler for every combination, and the
short form of `add-autoaccept-short-form` made one, so that an exception
of one script permission held for all of them; with
`add-locals-for-and-return` the blocks build the set of permissions to
grant.

The lists the bot keeps add what `perms` cannot say today: "accept
teleports from friends" is `filter add $ev.sender in $friends`.

## The questions, as settled

These were the open questions of this document. Each is decided now, and
none is left open. What waits for a later change is under "The changes".

1. **What filters can test.** The rules are under "Filters": comparisons
   of numbers, tests on text, and the lists the bot keeps itself,
   `$friends`, `$groups` and `$nearby.avatars`. A test on text makes an instant message a
   trigger for an action, and question 3 says what such an action may do.
   When several handlers answer one request, they run in the order they
   were made, and an answer to a request already answered is a quiet
   refusal.
2. **Pauses.** An event other than the handler's own starts its pause
   through a dependent handler, which `pause on` sets up (see "Dependent
   handlers"). A pause starts only when the action has succeeded. A
   firing that waited looks at its pause when its turn comes (see
   "Filters").
   `pause reset` forgets them all. The pauses are kept across lost
   sessions and across `disable`, and are not saved, as today.
3. **Who a handler acts as.** Anyone who can cause an event can trigger an
   action. A handler acts under an origin of its own beside `Operator`,
   `Rlv` and `Bot` (`commands::Origin`), held to RLV as `Bot` is and never
   the exempt command of `rlv mode override`. It has an interface of its
   own for payments, `handler` (`payments::Interface::Handler`), which
   may pay only when `payments.perms` names it. Built: `pay` in an
   action, carried out for that interface whichever interface set the
   handler up, under the same lists, limit and balance as every other
   payment; a handler's `pay` that arrives while a payment is under way
   waits its turn, where the operator's is refused. `shutdown`
   and `rlv cmd` are refused in an action, and `handler` commands in an
   action are held to the rule of "Dependent handlers".
4. **Loops and floods.** Rule 5 keeps handlers from triggering each other.
   Every handler has a rate limit, and one that reaches it is disabled
   (see "Rate limit"). The limit bounds the firings that run, and those
   that wait have no bound.
5. **Typed arguments.** `$` values are never read again as text (see
   `docs/objects.md`). Every command an action may use has a signature,
   and an action is checked against it at `enable`. The bot has no
   signatures today: `control::Request` carries its arguments as strings
   "still to be read".
6. **Answering a request.** `accept $ev` and `decline $ev` take no kind,
   since the request knows what it is. The generic handler of the sketch
   then needs no `try`. Built: they are carried out as `accept KIND
   #NUMBER` and `decline KIND #NUMBER`, or with the group's UUID for an
   invitation.
7. **Actions of several commands.** An action runs one command at a time
   and waits for each answer, as the startup script does
   (`startup::Script`). It stops at the first refused command, unless that
   command has `try` before it. One firing of a handler runs at a time.
   An action has succeeded, and its pause starts, when it ran to its end.
   A command with `try` that was refused does not count against it.
8. **The old commands.** Both stay, as short forms over scripted
   handlers: `autoreply` (see "The `autoreply` short form"), and `perms
   autoaccept` and `perms revoke`, which keep a kind's rule as handlers
   named `accept-...` with sets of entries and exceptions among their
   parameters (`replace-lists-with-variables`), and
   which `perms status` reads back (`add-autoaccept-short-form`). Where an
   ordinary test cannot say what a rule said, the request waits.
9. **How far the language goes.** Event, filter, pause and a list of
   commands, and nothing with control flow. Whatever needs more is better
   served by handing the events to a program outside the bot, in the
   names and fields of this document.

## The changes

Decided: the design is built in several changes, and the first builds
autoreply only. That one needs the `handler` commands, the `im` and
`sent` events, `==`, the `--type` option of `im`, dependent handlers, the
rate limit and the `autoreply` short form. It needs none of the lists the
bot keeps and no `request` event. What exactly it holds is for its
proposal to say.

Decided: after it, three changes make what the bot does by itself in
Rust into handlers.

1. `add-pluggable-handlers`, which is built: a handler written in Rust
   plugs into the bot as the scripted handlers do, which become the first
   such handler, in a crate of their own (`russel-handlers`); and the
   `state` event, which nothing subscribes to yet.
2. `add-placement-handler`, which is built: the placement as a handler,
   `persist`, `home` and the steps that put the avatar back, subscribed
   to `state`, `moved` and `teleport`. It added what a handler needs for
   that: a deadline the main loop wakes for, a way to ask the bot about
   the avatar and whether RLV would hold a step back, a command exempt
   from restrictions, the `moved` events for a movement command that was
   handed to the simulator, with `by` as `sent` has, and events a handler
   raises itself: `placement` and `placed`.
3. `add-autoaccept-handler`, which is built: auto-accept as a handler
   that holds the `perms` rules, answers `perms autoaccept`, `perms
   revoke` and the rule lines of `perms status`, and is subscribed to
   typed `request` events. One fires when a request has begun to wait,
   with its number, and the handler accepts with an `accept` command.
   The bot keeps the requests, `accept`, `decline`, `perms waiting` and
   what RLV says of a request.

Login, its backoff and the fatal exit stay in the bot itself.

After those three, `add-scripted-requests`, which is built: the `request`
events for the `handler` command, with the types a filter needs to read
them; the `list` command; `in` and `not in`, with `$friends` and
`$groups`; and `accept $ev` and `decline $ev` in an action. The handler
that holds the rules is unchanged and comes first.

After that, `add-filter-comparisons`, which is built: `<`, `<=`, `>` and
`>=`; `contains`, `starts` and `ends` with their `not` forms; `$me`; a
union on the left of `==` and `!=` against a `$` value of one of its
members; and `amount` as a type of a parameter. It finishes the filter
language as "Filters" has it, but for `float` and `channel`.

After that, `add-scripted-chat`, which is built: the `chat` events for
every handler, without the field `own` and without what RLV hides; the
`sent:chat` event, and the family `sent` with the fields of both its
events; the type `channel`; and `say`, `shout` and `whisper` in an
action, with a channel only where the action writes one out.

After that, `add-scripted-group-chat`, which is built: the `group:chat`
and `group:notice` events for every handler, without what RLV blocks and
without conferences; the `sent:group` event, and `to` of the family
`sent` as an `Avatar` or a `Group`; and `group chat` in an action, with
its group written out or handed over as a `Group`. With it "Messages" is
built, but for conferences.

After that, `add-scripted-money`, which is built: the `money` events for
every handler, fired when the bot learns the outcome of a transaction
and not when its names are settled, with the enum `TransactionKind` and
`party` as an `Avatar` or a `Group`; none on the way out and none for
the rows of the transactions file.

After that, `add-scripted-pay`, which is built: `pay` in an action, with
its amount, its payee and its description as written words or typed
values; the interface `handler` in `payments.perms`, which every payment
a handler gives is held to, with a warning at startup when it may pay
without a limit; a handler's `pay` that waits its turn while a payment
is under way; and `by` of the `money` events, so that a handler's own
payment fires its `money` event (rule 5 of "What a handler sees"), while
`enable` refuses `pay` to a handler for a `money` event other than
`money:received`.

After that, `add-scripted-dialogs`, which is built: the `dialog` and
`dialog_closed` events for every handler, the first fired when a dialog
begins to wait and the second when it is answered or ignored, with `by`;
the dialog as a value, `$ev` in a handler for a `dialog` event, with the
enum `DialogKind` and its `buttons` a `list<string>`; `contains` and
`not contains` with a list of values on the left; and `dialog answer $ev
LABEL [INDEX]` and `dialog ignore $ev` in an action, with a firing whose
dialog no longer waits dropped, while `enable` refuses both to a handler
for a `dialog_closed` event. With it "Requests" is built.

After that, `add-session-events`, which is built: the events of the
avatar and its session for every handler, `session:login` and
`session:lost`, `region:entered` and `region:left`, `sit:seated`,
`sit:stood` and `sit:failed`, `attachment:attached` and
`attachment:detached`, `friend:begun`, `friend:ended`, `friend:online`
and `friend:offline`, and `alert`, with their families; and
`teleport:arrived` and `teleport:failed` for the `handler` command. They
fire whatever caused them and carry no `by`. The session says which
friends a notice made online or offline; the bot keeps what tells a
login, a stood-up avatar and a new attachment from what the session
raises. With it the events of "The avatar and its session" are built,
but for `session:logout`, `state`, `moved` and `placement`; `moved` and
`placement` came with `add-moved-placement-events`, and `state` with
`add-state-handlers`.

After that, `add-scripted-movement`, which is built: `tp`, `sit`,
`stand` and `home` in an action, with the coordinates of `tp` written
out and its region as words or `string` values, and a seat as a UUID,
`ground` or an `Object`; an action that waits for where the avatar ends
up; manual mode after a handler's movement and holding mode after its
`home`, which the handler that holds the placement answers as a
handler's command; and the events of an action's movement held back
from the scripted handlers (rule 5 of "What a handler sees"). The
arrival of a teleport offer that `accept $ev` accepted is held back with
them.

After that, `add-autoaccept-short-form`, which is built: `perms
autoaccept` and `perms revoke` as a short form over scripted handlers and
lists, with the handlers `accept-KIND`, their dependent handlers and
`accept-script` for script permissions from everyone; `perms status` read
off them, with `(off: NAME)` for a handler that does not act; the rules of
the config set up after the `[autoreply]` table; and the handler written
in Rust that held the rules removed. With it no feature this document set
out to replace is left.

After that, `add-filter-expressions`, which is built: `handler NAME
filter expression`, with tests joined by `and` and `or`, `&&` and `||`
read as them, and brackets as words of their own; a filter of numbered
tests and expressions, checked at `enable` test by test; `show` giving
an expression back with `and`, `or` and its brackets; no `not`. The
short form of `perms` on them: one handler for a kind, `accept-group`
and `accept-experience` with one expression each, `accept-script` with
an entry for each script permission whose rule is not `all`, and
exceptions that let a group's object through; `accept-anim` and the
other per-permission handlers, the dependent handlers and the list
`accept-script-kinds` are no longer made. A script request for several
permissions, `attach` and `controls` under `acceptpermission` beside
another permission, an exception of a permission the request does not
ask for and a group's object beside an avatar exception are accepted
again as the rules say.

After that, `add-presence-test`, which is built: `is null` and `is not
null`, the one test that holds for an absent value, and `is` and `is
not` with `Avatar`, `Object`, `System` or `Group`; `null` written after
`is` only, and `== null` refused with a pointer to it; `not is` refused.
The short form's entry on an exception list of avatars for `inventory`,
`experience` and the script permissions is `$ev.sender.person is null or
$ev.sender.person not in except-KIND`, so a request from an object whose
owner the grid has not confirmed is accepted beside an avatar exception
again. What is left of the gap is an invitation whose inviter the bot
has not learned, once `group` has an exception that is an avatar.

After that, `add-scripted-commands`, which is built: `tplm`, `requesttp`,
`sendtp`, `touch`, `addfriend`, `group invite`, `attach`, `wear`,
`detach`, `anim play`, `anim stop` and `sound` in an action, each
carried out and answered as the operator's command of that name, with
every argument typed: an avatar as a written word or an `Avatar`, a
message as words and `string` values, an object as a written UUID or an
`Object`, an item as a written word or a `uuid` or `Item` value, and the
options of `touch`, a body part and `play` or `stop` written out.
`tplm` and `requesttp` put the bot in manual mode; `tplm` holds back the
events of its movement as `tp` does, and `attach`, `wear` and `detach`
hold back the `attachment` events while they wait for their answer
(rule 5 of "What a handler sees"). `group chat` and `group invite` are
the forms of `group` an action uses.

After that, `add-me-state`, which is built: `$me.state`, the state of the
bot's own avatar, absent during a teleport and a logout, and
`$me.online`, a `bool` that is never absent, both read as the event
arrived; `float` as a scalar with its order, compared exactly, and as the
type of a parameter; `Vector`, `Sitting` and `AvatarState` as types a
filter knows, read through their fields; and `state` and `online` of
another avatar refused by `enable`.

After that, `add-moved-placement-events`, which is built: `moved:tp`,
`moved:sit`, `moved:stand`, the family `moved` and `placement` for the
`handler` command, with every field typed; `Location`, a record of a
`string` region and three `float` coordinates, read through its fields;
the enums `PlacementMode` and `HeldSit`, both types of a list; the held
sit state as the two fields `sit` and `seat`; a `moved` event of an
action's command handed on with `by` as `handler`; a `moved` event
handed over while the teleport is under way; and `tp`, `tplm`,
`requesttp`, `sit`, `stand` and `home` refused by `enable` to a handler
for `moved`. Nothing changed in when the two events fire.

After that, `add-lower-method`, which is built: `lower()`, the method of
a `string`, which gives it in lower case, wherever a value may stand,
after a field, a method of a lazy field and `$params.NAME`; after a lazy
field alone it reads it as `get()` does. `enable` refuses it after any
other type and any step after it, and a written word with a capital
against a side that ends with it. The operators, equality and the lists
are unchanged.

After that, `add-state-handlers`, which is built: `state` for the
`handler` command, with `state` and `old` read through their fields; the
pace of a handler for `state`, `1s` unless `rate pace` sets another,
under which the changes fold into one event whose `old` is the state the
handler was last handed; one `state` event at a time for each handler;
movement allowed in its action; and what a handler forgets when it stops
acting. Nothing changed in when the bot fires the event, nor for a
handler written in Rust.

After that, `add-tp-to-values`, which is built: the place of an
action's `tp` from values, in three forms picked by the type of the
first argument: `tp LOCATION`, a `Location` value with nothing after
it; `tp POSITION [REGION...]`, a `Vector` value and the region; and `tp
X Y [Z] [REGION...]` with each coordinate written out or a `float`
value, the third argument read as Z or as the start of the region by
its type. What is written out is checked when the action is set, the
types by `enable`; a firing hands the `tp` command the numbers as the
values have them, and the command answers for them. A `tp` waits for a
teleport under way, the operator's among them, to arrive or fail before
it is handed over: the handlers read it with `View::teleporting`, the
one addition to `russel-core`. Nothing changed in the `tp` command.

Decided to wait for later changes:

- an expression in a pause key or an action, and arithmetic in a test or
  an argument (`$params.n + 1`); `not` in `filter add`;
  `null` on the right of any operator but `is`; `is` with a scalar type,
  an enum or an event's name; and the length of a text. `not` over an
  expression and the test for empty are built (`add-not-and-empty-tests`),
  `is empty` on a variable (`replace-lists-with-variables`), `count()` of
  a variable and of a list of values (`add-counters-and-counts`), and
  `count()`, `find()` and `find_quick()` of the lists the bot keeps
  (`add-list-values-and-find`);
- a threshold in metres for `state`, and a distance between two
  positions, which need arithmetic. `state` is built for the `handler`
  command (`add-state-handlers`), and `moved` and `placement` with their
  types (`add-moved-placement-events`);
- a zone as a `$` value or a parameter's value, and a zone in the config;
  a `time` and a `localtime` written out, and so "before 08:30" as one
  comparison; a moment as text, which waits for a written form of a
  moment (the hour of a moment as text is built, `into<string>()` of a
  part, `add-value-expressions`); a week of the
  year and a day of the year; arithmetic on a moment; a timer that fires
  at a time of day by itself; a timer with a name, or one handlers share;
  a timer an action starts or stops, and one that fires once; a first
  `timer` event at `enable`; and a pace shorter than a second. `timer` is
  built, with the handler's pace as its period (`add-timer-handlers`), and
  the parts of a moment in a zone (`add-local-time`);
- `session:logout`, which nothing could act on since the bot exits on
  it;
- `removefriend`, which the bot does not have, in an action;
- variables that are saved over a restart; a counter for each avatar,
  which needs a map; `add` and `remove` on a `duration`; an event that fires
  when a variable changes; and `type` and `delete` in an action. An
  action that writes a variable is built
  (`add-variable-writes-and-parent`), a counter and a count of a list
  (`add-counters-and-counts`), and a number in the text of a message,
  `into<string>()` (`add-value-expressions`);
- a field after a variable (`$params.spot.x`, `$params.boss.name`),
  which would have to say what the fields of an avatar kept by name are;
  and a `Location` and a `time` as the type of a variable;
- other commands of an action that change what the bot is set to do:
  `persist`; `perms` and `rlv`; and the forms of `group` that join, leave
  or activate. Each is a decision about what a handler may reconfigure;
- the commands that only answer with text, such as `inventory`, `scan`
  and `status`, in an action, which cannot read an answer;
- a path or a body part as a value: a `string` is never read as one;
- a `Location` written out, as a parameter's value or the type of a
  list; an `AvatarState` as the place of a `tp`, since a state is more
  than where the avatar is; and a teleport to where an avatar or an object is, which
  needs the state of others. A coordinate of `tp` as a value and a
  `Location` or a `Vector` as its place are built (`add-tp-to-values`),
  and an `int` as a coordinate is `into<float>()` (`add-value-expressions`);
  `persist` in an action; the object of a sit, the held seat and
  the sender of a forced command as an `Object`; and an event for the
  bot finding the avatar out of its place;
- an attachment as an `Item` with its name. The seat is an `Object`, as
  `$me.state.seat` (`add-me-state`);
- a share of an amount, or a sum worked out from one, in an action,
  which needs arithmetic the language does not have (question 9); a
  limit, a whitelist or a period for the handlers' payments alone; a fee
  paid by `accept $ev`; and how much of a payment counts against the
  limit, as a field of a `money` event;
- conferences: the bot drops their lines, so neither the message log nor
  a `group:chat` event has them;
- a notice's attachment as an `Item`, and taking it; sending a notice;
  and a `Group` written by its name in a filter test;
- the volume of a `sent:chat`, as an enum of its own;
- whether a line of chat that RLV hides from the handlers is to be
  hidden in the message log too, as a blocked instant message is. It is
  recorded as it was said today, and the XMPP owners read it;
- the name of a speaker that `shownames` hides, which a `chat` event
  carries as an `im` event does;
- further commands for an action; a dialog named in an action by a
  written number, by `last` or by its object, each of which can name
  another dialog than the event's; the label of a button by its place as
  a value, such as `$ev.buttons.0`; and an event for a dialog that was
  replaced or dropped;
- `state` and `online` of an avatar other than `$me`, an element of
  `$nearby.avatars` among them, and `$nearby.objects`
  (`docs/objects.md`); a margin for comparing two `float`s, and
  arithmetic, with it a distance between two positions and the avatars
  within some distance, and an arrival within a distance of the bot's
  avatar;
- an `avatar:arrived` for each avatar already in a region the bot's
  avatar arrives in, and a wait before an avatar counts as gone, or as
  come (see "Other avatars");
- patterns; `upper()` and other methods of a text; `lower()` of a list
  of values; and text compared without regard to accents or width;
- a cast into an `Experience` (`into<Experience>()`), a lookup of its
  own, a `time`, a `Location`
  and a `Vector` as text, `string` into `bool`, `duration`, `amount` or an
  enum, `into()` with its type left out, and arithmetic between two
  values. The casts that need none, and a value in braces, are built
  (`add-value-expressions`), and so is a text with values in it, the
  template `$"..."` (`add-string-interpolation`, see "Templates"), and `into<Avatar>()` and `into<Group>()`,
  lookups of the grid's directory (`add-avatar-directory`,
  `add-group-directory`), and `into<Object>()`, a lookup of the objects
  nearby (`add-object-lookups`);
- lazy fields of later events, such as `state` of another avatar, and
  `placement` and `distance` of an object filled as an event is made, so
  that `quick()` is of use on the object of an event; both are lazy
  fields since `add-nearby-objects`. `lazy<T>` is built
  (`add-lazy-fields`), and so are the lists the bot keeps as lazy values
  (`add-lazy-kept-lists`, `add-nearby-avatars`, `add-nearby-objects`),
  with their counts and searches (`add-list-values-and-find`);
  and so are `by_name()`, `by_uuid()` and `lookup()` after
  `$nearby.objects` (`add-object-lookups`); `docs/objects.md`, "Open
  questions", lists what is still open, a cast into an `Experience`,
  what other avatars wear as a list of its own or a switch of `scan()`,
  and a configured time limit among it,
  a search of a list inside a record and of a variable, `filter()`, an
  element by its place, a search that turns the event away, a kept list
  as an argument, the friends that are online as a list and asking the
  grid for the groups again.

After that, `add-avatar-arrival-events`, which is built: `avatar:arrived`
and `avatar:left`, with the family `avatar`, for every handler, each
carrying the other avatar as an `Avatar` whose names are ready where the
bot knows them. They are read off `$nearby.avatars` between two looks:
the list as last known in a stay, from `RegionEntered` to `RegionLeft` or
the end of the session; the first list of a stay fires nothing; the list
is kept while it is unknown or hidden by RLV, and compared when it is
known again. They are handed on whatever an action did (rule 5 of "What
a handler sees"). Nothing changed in the scripted handlers, in
`russel-protocol` or in `View`.

After that, `add-timer-handlers`, which is built: `timer`, with `type`
and `time` only, for the `handler` command, and no family. A handler for
it is handed a `timer` event each time its pace has passed, `rate pace`
setting it as for `state`: it has none until one is set, which `enable`
asks for, and `0` is refused. The count starts when the handler begins
to act and is forgotten when it stops; it goes on without a session; one
event at a time; and the count goes on from an event that came a whole
pace late. The bot fires none, and a handler written in Rust is handed
none. `rate pace` for a handler of any other event names `state` and
`timer`; nothing else changed for a handler that exists.

After that, `add-not-and-empty-tests`, which is built: `not` and `!` in
an expression, before a test or a bracket and binding before `and`, with
`show` giving `not`; three outcomes of a test, "not decided" folded into
"does not hold" only at the entry, so that `not` lets nothing through
that its test keeps out and an expression without `not` reads and waits
as before; `is empty` and `is not empty`, for a `string`, a list of
values and a list the bot keeps, with its methods as on the right of
`in`; and `View::friend_count`, `group_count` and `nearby_count`. A
`not` before the test of `filter add` is refused, naming `filter
expression`. Nothing changed in `FilterOp`, the short forms, a pause key
or an action.

After that, `add-local-time`, which is built: `zone(ZONE)` after a
`time`, giving a `localtime` of seven parts, `year` to `second` as `int`s
and `weekday`; the enum `Weekday`; the zones `UTC`, `SLT`, `local`, an
offset and a name of the time zone database, checked where they are
written; and the Cargo feature `timezones` of `russel-bot`, on by
default, which brings in `jiff` for all but `UTC` and an offset. A step
with something between its brackets is read in `Word::read` and in the
expression reader; nothing else changed in a path, a test, a pause key
or an action.

After that, `replace-lists-with-variables`, which is built: a variable,
with a name, a type and a value, kept as a parameter of a handler or as a
global, made and changed with one set of forms, the name before the form,
`handler NAME param PARAM FORM` and `global NAME FORM`; the `list`
command gone, and answered with an error that names both; `set<T>` beside
`list<T>`, `float` as the type of an element, a `Vector` written as three
numbers, and no `any`; `$globals.NAME` wherever `$params.NAME` may stand,
and on the right of `in` and `not in` one of the two in place of a bare
name; `enable` asking only what a handler reads, and every form of
`param` working on an enabled handler but `delete` and a changing `type`
of a variable an enabled handler reads; an `Avatar` variable compared and
handed on by name or by UUID, and a `Vector` one as the place of `tp`;
and the sets of the rules of `perms` among the parameters of their
handlers, so that a rule goes with its handler.

After that, `add-variable-writes-and-parent`, which is built: `set`,
`add`, `remove` and `clear` of `handler TARGET param PARAM` and of
`global NAME` as commands of an action, on the action's own family,
carried out as the operator's command is with values already read, and
checked by `enable`; an avatar, an object, a group and an experience of
an event kept by its UUID; `this` and `parent` in place of a handler's
name inside an action, kept as written, and no handler of either name;
`$parent.params.NAME` in a dependent handler wherever `$params.NAME` may
stand; a variable an enabled handler writes, and a parameter a dependent
handler reads, in use; and the pause helper's action written with
`parent`.

After that, `add-counters-and-counts`, which is built: `add` and
`remove` on a variable of the type `int`, `float` or `amount`, by one
value of its type, for the operator and in an action, answered with the
new value; a result the type cannot hold refused with the value kept; a
number that has no value refused, and asked for by `enable` where an
action counts on it; the error for a form a variable does not take
saying what the form is for; and `count()`, an `int`, after a variable
that is a list or a set and after a list of values of an event, with
`Word::Var` keeping `lower()` or `count()` as a `VarMethod`. Nothing
changed in the control protocol's forms.

After that, `add-avatar-directory`, which is built: `$grid.avatars` and
its lookups `by_name()`, `by_uuid()` and `lookup()`, each with one
argument and in braces, an `Avatar` read as a lazy field is; and
`into<Avatar>()` of a `string` or a `uuid`, a cast that waits, read
as `lookup()` of the value before it. The bot answers a name from
`Commands::known` and the message log, and otherwise starts or joins the
search `im` makes; one that is not found is a lookup that failed. The
`View` gives the avatar of a name and of a UUID as far as the bot has it.

After that, `add-group-directory`, which is built: the protocol's search
of the directory for groups (`DirFindQuery`, `DirGroupsReply`);
`$grid.groups` with the same three lookups, each a `Group` read as a lazy
field is, and `into<Group>()`, the second cast that waits. The bot
answers a name from the avatar's groups and `Told::groups`, and otherwise
searches, failing a search a second after its last answer where none
names the group; two groups of one name fail the lookup. The `View`
gives the group of a name and of a UUID as far as the bot has it.

After that, `add-nearby-objects` and `add-object-lookups`, which are
built: `$nearby.objects` with `scan()`, `placement` and `distance`, and
the three lookups after it with `into<Object>()` (see "The objects
nearby" and "The objects nearby, looked up"). This was the last change of
the sequence that began with `add-value-expressions`. Still open:
`placement` and `distance` filled as an event is made, what other
avatars wear as a list, `into<Experience>()`, and a type inferred for
`into()`. See "The groups of the grid" for the questions
about Second Life.

After that, `add-string-interpolation`, which is built: the template
`$"TEXT"`, a `string` with the values written in it put in, wherever a
`string` stands, and `$$params.NAME`, the template a `string` variable
holds, read each time the value is (see "Templates"). `control::split`
keeps an argument that starts with `$"` whole, as it keeps one that
starts with `${`. An argument written `$"..."` was the text with a `$`
before it, and is a template now; `"..."` without the `$` reads as
before.

After that, `add-ding-notifications`, which is built: `ding FILE SINK
[SINK...]`, a command of the control socket, the web console, the
startup script and an action (see the list of what an action may use).
The decisions: `ding` lives in `russel-core` (`ding.rs`), with the player
behind the trait `ding::Player` that `rslbot` fills when built with the
feature `local-sound` (on by default, `rodio` with WAV and Vorbis only);
the player answers through `Event::Ding` on the main loop, within a
deadline of 5 seconds, so a local ding is a command the bot waits on
without blocking. A ding is carried out by the bot itself, not through
the grid, RLV or the placement, so it works between logins. The web sink
is an SSE event `ding` that is never kept, so a page opened later or one
that reconnects does not play it, and the page fetches the file from
`GET /sounds/NAME` behind the session check. In an action, a sink is
written out because which device makes a noise is the action's to say,
while the file may come from a parameter or a template. Not taken: the
player as a `Module` (it takes no requests and gives no events), a
crate of its own for the player (one small file with one user), `cpal`
with decoders of our own (rodio mixes overlapping sounds for free), and
a sink as a value in an action.
