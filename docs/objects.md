# Objects of the event system

This is a design document for the event system sketched in
`event_system.md`. It lists the value types a handler can meet in `$ev`,
`$params`, `$globals` and `$parent.params`: their fields, the type of each field, and where the value
comes from in today's code. `docs/events.md` lists the events that carry
them.

The change `add-event-handlers` has built the first part of it, specified
in `openspec/specs/bot-events` and `openspec/specs/event-handlers`. The
change `add-pluggable-handlers` has built what the `state` event carries,
for handlers written in Rust (`openspec/specs/bot-handlers`), which
`add-state-handlers` has opened to the `handler` command as `$ev.state`
and `$ev.old`, and the
change `add-placement-handler` what the `moved` and `placement` events
carry, for the same handlers. The change `add-scripted-requests` has made the
types of a request types a filter knows, and has built the lists. The
change `add-filter-comparisons` has built "Order and text" and `$me`. The
change `add-scripted-chat` has built the scalar `channel`. The change
`add-scripted-group-chat` has built the union of an `Avatar` and a
`Group` as the type of a field of an event, `to` of the family `sent`,
and a `Group` as a value a command of an action takes. The change
`add-scripted-money` has built `Transaction`, as the fields of a `money`
event, with the enum `TransactionKind`, and `Avatar | Group` as the type
of its `party`. The change `add-scripted-pay` has built `by` of a
`Transaction`, a `SentBy`, and an `amount`, an `Avatar` and an `Object`
as values `pay` in an action takes. The change `add-scripted-dialogs` has
built `Dialog`, as `$ev` in a handler for a `dialog` event and as
`dialog` of a `dialog_closed` event, the enum `DialogKind`, and
`list<string>`, which a filter reads with `contains`. The change
`add-session-events` has built no type: the events of the avatar and its
session carry a `string`, a `uuid`, an `int` or an `Avatar`. The change
`add-lazy-fields` has built `lazy<T>`, its four methods and the seven
lazy fields (see "Lazy fields"). The change `add-me-state` has built the
scalar `float`, `Vector`, `Sitting` and `AvatarState` as types a filter
knows, and `$me.state` and `$me.online`. The change
`add-moved-placement-events` has built `Location` and the enums
`PlacementMode` and `HeldSit` as types a filter knows, as the `moved` and
`placement` events carry them. The change `add-nearby-avatars` has
built `$nearby.avatars` as a third list the bot keeps (see "`$nearby`").
The change `add-nearby-objects` has built `$nearby.objects` as the
fourth, with its `scan()`, and `placement` and `distance` of an `Object`
as lazy fields, with the enum `Placement` (see "`$nearby`" and "Lazy
fields").
The change `replace-lists-with-variables` has made the lists variables,
kept as a handler's parameters or as globals, with `set<T>` beside
`list<T>`, `$globals` among the roots, and no `any` (see "Lists"). The
change `add-variable-writes-and-parent` has added `$parent.params` to the
roots, a parameter of the handler a dependent handler depends on, and
let an action write a variable, keeping an avatar, an object, a group
and an experience of an event by its UUID (see "Lists"). The change
`add-avatar-directory` has built `$grid.avatars`, the grid's directory of
avatars, with its three lookups, and `into<Avatar>()`, a cast that waits;
`add-group-directory` has built `$grid.groups`, the grid's directory of
groups, in the same form, and `into<Group>()`, the second cast that waits
(see "`$grid`"). The change `add-object-lookups` has built the same
three lookups after `$nearby.objects` and its `scan()`, and
`into<Object>()`, the third cast that waits (see "`$nearby`").
Everything else here is design, for later changes.

Built:

- The scalars `string`, `int`, `float`, `bool`, `uuid`, `duration`,
  `time`, `amount` and `channel`, with their written forms. An
  `amount` is compared with an `amount` only, never with an `int`, and so
  are a `channel`, which `sent:chat` carries, and a `float`, which
  `$me.state` carries. A `channel` is no type of a variable: no command
  of an action takes one as a value, and a test writes the number out.
  There is no `any`: a variable has its type from the start.
- The types of a variable, a handler's parameter or a global
  (`replace-lists-with-variables`): `string`, `int`, `float`, `bool`,
  `uuid`, `duration`, `amount`, the enums, `Avatar`, `Object`, `Group`,
  `Experience` and `Vector`, and `list<T>` and `set<T>` with `T` any of
  them but `Vector`: what stands on the right of `$ev.fee <=
  $params.limit`, of `$me.state.position.z > $params.floor` and of
  `$ev.sender in $globals.trusted`.
- The enums `EntityKind`, `SentBy`, `RequestKind`, `ItemType`,
  `TransactionKind`, `DialogKind`, `Sitting`, `PlacementMode` and
  `HeldSit`, each also a type of a list. The names of `RequestKind`,
  `ItemType` and `TransactionKind` are read off `perms::Kind`,
  `inventory::type_name` and `txlog::Kind`.
- `list<T>` as the type of a field: `kinds`, `permissions` and `granted`
  of a `request` event are lists of `RequestKind`, and `buttons` of a
  `Dialog` is a `list<string>`. A filter reads one on the left of `in`
  and `not in`, and of `contains` and `not contains`, which ask whether
  one of its values equals the right side, read as the type of the
  values. No pause key and no command of an action takes one.
- `set<T>` beside `list<T>`, as the type of a variable: it holds each
  value once, and a test reads it as it reads a `list<T>`. A variable of
  either type stands where a list of values of an event may, on the left
  of `in`, `contains` and `is empty`, and on the right of `in`.
- "Optional fields", "Unions and subtypes" and "Equality" as they stand,
  for the types below. `==` and `!=` take a union on their left when the
  right side is a `$` value of one of its members.
- `Avatar | Group` as the type of three fields: `owner` of an `Object`;
  `to` of the family `sent`, which is an `Avatar` on `sent:im` and a
  `Group` on `sent:group`; and `party` of a `money` event, which no
  subtype narrows (see "Unions and subtypes").
- "Order and text" as it stands, for the types that are built: the order
  of `int`, `float`, `amount`, `channel`, `duration` and `time`, and the
  three tests on a `string` with their `not` forms.
- Of "Literals and `$` values": `$ev`, `$params`, `$globals` and
  `$parent.params`, a value put in as
  one argument that is never read again as text, and its type checked
  against the argument's. `say` in an action reads its first written
  word for a channel and no `$` value, as that section asks. `group chat`
  in an action takes a `Group` in the group's place and `string` values
  after it, and reads none of them for a group.
- `$me`, the bot's own avatar, of the type `Avatar`, with `uuid`, `name`
  and `display_name`, and `$me.state` and `$me.online` beside them (see
  "`$me`").
- `Avatar`; `Object` with `uuid`, `name`, `owner` and `claimed_owner`;
  `Group`; `System`; and `Sender` with `kind`, `name`, `uuid` and
  `person`.
- `AvatarState`, with `Vector` and the enum `Sitting`: as typed values
  for a handler written in Rust, as the `state` event carries them
  (`events::AvatarState`), and as types a filter knows, which
  `$me.state` is, and `$ev.state` and `$ev.old` of a handler for `state`
  (`add-state-handlers`). Neither an `AvatarState` nor a `Vector` is compared as
  a whole or stands in a pause key: they are read through their fields,
  and `is null` tests them. A `Vector` is the position of a `tp` in an
  action and fits no other argument; an `AvatarState` fits none
  (`add-tp-to-values`). `$me.state.seat` is an
  `Object` as any other, whose `owner` is looked up by its UUID.
- `Location`, with `region` and `x`, `y` and `z`, as `to` of `moved:tp`
  and `location` of `placement` carry it: as typed values for a handler
  written in Rust (`surroundings::Location`), and as a type a filter
  knows, read through its fields as a `Vector` is. It is not compared as
  a whole and stands in no pause key, and `is null` tests it. It is the
  whole place of a `tp` in an action and fits no other argument
  (`add-tp-to-values`). It is shown as `Region/X/Y/Z`.
- The held placement as the `placement` event carries it (see "The held
  placement"): `mode`, a `PlacementMode`; `location`, a `Location`; and
  the held sit state as two fields, `sit`, a `HeldSit`, and `seat`, a
  `uuid` present while `sit` is `object`. The held placement as a whole
  is no type.
- `Request` with every field of its table, `granted` among them, the enum
  `RequestKind`, `Item` and `Experience`, as the `request` events carry
  them: as typed values for a handler written in Rust
  (`events::Request`, `events::Asked`, `events::RequestKind`,
  `events::Item`, `events::Experience`), and as types a filter knows.
  `Request` is what `$ev` is in a handler for a `request` event, and the
  value `accept` and `decline` of an action take; no test and no pause
  key takes one as a whole. An `Item` is not compared as a whole either:
  its fields are. An `Experience` is written and compared by its UUID.
- `Transaction` with every field of its table, as the fields of a
  `money` event: as typed values for a handler written in Rust
  (`events::Money`), and as fields a filter reads, `by` among them. It is
  no value of its own: `$ev` is an `event` in a handler for `money`.
- Of "Literals and `$` values", for `pay` in an action: an `amount` in
  the amount's place, an `Avatar` or an `Object` in the payee's, and
  `string` values in the description, none of them read again as text,
  and a written amount, avatar or object read as `pay` reads it.
- `Dialog` with every field of its table, as the `dialog` events carry
  it: as typed values for a handler written in Rust
  (`events::DialogShown`, `events::DialogKind`), and as a type a filter
  knows. `Dialog` is what `$ev` is in a handler for a `dialog` event,
  `dialog` of a `dialog_closed` event, and the value `dialog answer` and
  `dialog ignore` of an action take; it has no written form, and no
  test, pause key or list takes one as a whole. Of "Literals and `$`
  values", for `dialog answer` in an action: a `string` in the label's
  place and an `int` in the index's, and a written index read as digits.
- "Lists" and "Lists the bot keeps" as they stand, `$nearby.avatars`
  among the lists the bot keeps as "`$nearby`" says; `count()`, the
  method of a list of values and of a variable that is a list or a set,
  as "Order and text" says.
- `lazy<T>` as "Lazy fields" describes it: the seven fields marked
  `lazy<T>` in the tables below, the methods `quick()`, `get()`,
  `must()` and `ready()` at the end of a field or in the middle of a
  path, a lazy field read without a method as `get()` reads it, the
  lookups behind it, and a filter that waits for them. A handler written
  in Rust is handed what a lazy field is ready with as the event fires
  (`events::Avatar` with `name: Option<String>`), and has the bot look
  a value up with `Act::Lookup` and `View::looked_up`. `lazy<T>` is no
  type of a variable, and has no written form.
- `into<T>()` and the casts that need no lookup (`add-value-expressions`),
  as "Order and text" and "Literals and `$` values" say: `int` and
  `float` into each other, `amount` and `int` into each other, the five
  numbers, UUIDs and spans into `string`, and `string` into `int`,
  `float` and `uuid`; and a value in braces, `${ev.sender}`, in which a
  method may be given what it takes with blanks and quotes. A path is a
  list of typed steps (`events::Step`), read by one reader for every
  root.
- `$grid.avatars` and its lookups `by_name()`, `by_uuid()` and
  `lookup()`, each an `Avatar` read as a lazy field is, and
  `into<Avatar>()` of a `string` or a `uuid`, which is the lookup
  `lookup()` of the value before it (`add-avatar-directory`; see
  "`$grid`").
- `$grid.groups` and the same three lookups, each a `Group` read as a
  lazy field is, and `into<Group>()` of a `string` or a `uuid`, the
  lookup `lookup()` of the groups (`add-group-directory`; see "`$grid`").
- The same three lookups after `$nearby.objects` and its `scan()`, each
  an `Object` read as a lazy field is, and `into<Object>()` of a
  `string` or a `uuid`, the lookup `lookup()` of the objects nearby
  (`add-object-lookups`; see "`$nearby`").

Not built: `channel`, `time` and `Location` as the type of a variable;
a field after a variable; a `float` as an argument of a command (as text
it is `into<string>()`); a `list<T>` or a `set<T>` as an argument of a
command; the other enums; a cast into an `Experience`
(`into<Experience>()`), a `time` and a `Location` as
text, `into()` with its type left out, and a cast after a word written
out; `$nearby` as a root, `$nearby.objects` and `$nearby.avatars` as a
value; `state` and `online` of an
`Avatar` other than `$me`, an element of `$nearby.avatars` among them;
what other avatars wear as elements of `$nearby.objects`, and `placement` and `distance`
filled as an event is made (see "`$nearby`"); a `Location` as an
argument of a command but the place of a `tp`, and a `Location` written
out; the held placement as a type; a `Dialog` written
out, by its number or otherwise.

The types follow what the bot already keeps, not the handler examples of
the sketch. Where the bot's own types disagree with each other (three
different "owner of an object" types, for one), this document picks one
shape and says which code it stands for.

## Type rules

### Scalars

| Type | Values | Written as a literal | In the code |
|---|---|---|---|
| `string` | Any text | A word, or `"quoted text"` | `String` |
| `int` | A whole number of 64 bits | `7`, `-3` | the various integer types |
| `float` | A number of 32 bits that may have a fraction | `25`, `-0.5`, `100.5`: digits, `-` in front of a negative one, a `.` and digits for a fraction; not `1e3`, `.5`, `5.` or `+1` | `f32` |
| `bool` | `true`, `false` | `true`, `false` | `bool` |
| `uuid` | A UUID | `01234567-89ab-...` | `uuid::Uuid` |
| `duration` | A span of time of at most 365 days | `90s`, `1h30m`, `0` | `autoreply::parse_duration` |
| `time` | A moment, in seconds since 1970. It has no parts of its own: `zone(ZONE)` reads it in a time zone, as a `localtime` (see "Local time") | not written | `u64` in `Record`, `Transaction` |
| `amount` | A sum of L$, 0 to 2147483647 | `250` | `payments::MAX_AMOUNT` |
| `channel` | A chat channel, 32 bits with a sign | `0`, `-5` | `i32` in `events::SentChat`, in `Dialog` |
| an enum | One of a closed set of names; each set is a type with a name of its own (see "Enums") | `say` | the `name()` of a `Kind` enum |
| `list<T>` | Values of one type, in order, a value as often as it was added | not written; a variable of the type is made with `type` and given its elements with `set` or `add` (see "Lists") | `Vec<T>` |
| `set<T>` | The same, each value once, in the order it was first added | as `list<T>` | `Value::List` |
| `lazy<T>` | A `T` the bot may have to look up first (see "Lazy fields") | not written | |

### Enums

Decided: every closed set of names is a type with a name of its own. A
variable can be given that type, or a list or a set of it, as in
`global harmless type set<RequestKind>`. A literal is the bare name and is
read by the type, so a name outside the set is refused: by `set` and
`add` on a variable of that type, and in a filter when the handler is
checked.

| Enum | Names | Type of | In the code |
|---|---|---|---|
| `EntityKind` | `avatar`, `object`, `group`, `system` | The `kind` of a union such as `Sender` | `session::Source`, `perms::Owner` |
| `Placement` | `hud`, `worn`, `worn_by`, `in_world` | `Object.placement`, a lazy field | `session::Placement`, whose `Unknown` is no name: an object not described has no placement |
| `ItemType` | `notecard`, `object`, `folder`, ... | `Item.type` | `inventory::type_name` |
| `RequestKind` | `tp`, `tprequest`, `friend`, `inventory`, `group`, `anim`, `attach`, `controls`, `camera`, `experience`, `multiple` | `Request.kind`, and the elements of `kinds` and `permissions` | `perms::Kind`, which has no `multiple` |
| `DialogKind` | `buttons`, `text` | `Dialog.kind` | `dialogs::Kind` |
| `TransactionKind` | `paid`, `unconfirmed`, `failed`, `received`, `spent` | `Transaction.kind`, the `kind` of a `money` event | `txlog::Kind`, whose names it reads, in its order |
| `SentBy` | `operator`, `handler`, `rlv`, `bot` | `by` of the `sent`, the `moved` and the `money` events. A `sent:im` and a `money` event give `operator` or `handler`; a `moved` gives any of the four | `events::SentBy`, from `commands::Origin::sent_by` |
| `Sitting` | `object`, `ground`, `none` | `AvatarState.sitting` | `events::SitKind`; the name `Sitting` is taken in the code by what the session tells (`surroundings::Sitting`) |
| `PlacementMode` | `holding`, `manual` | `mode` of the `placement` event | `events::PlacementMode` |
| `HeldSit` | `object`, `ground`, `stand`, `unchanged` | `sit` of the `placement` event: the held sit state | `persist::SitState`, whose `Object` carries the seat's UUID, which the event gives as `seat` |
| `Weekday` | `mon`, `tue`, `wed`, `thu`, `fri`, `sat`, `sun` | `weekday` of a `localtime` | `zones::WEEKDAYS` |

The names of the types are decided as the table gives them.

### Optional fields

A field written `T?` may be absent, and then reads as null. Much of what
the grid tells is absent
some of the time: an inventory offer of an object does not say which object
gives, a display name is known only after a lookup, an owner is known only
once the simulator has confirmed it.

Decided: a filter test that reads an absent field does not hold, whatever
its operator, and nothing is written to the operator log (see
`docs/events.md`, "Filters"). The one exception is `is null`: a filter
asks whether a field reads as null with `$ev.sender.display_name is
null`, and whether it has a value with `is not null`. `null` is written
after `is` and nowhere else; a list that holds nothing and a text that is
empty are not null.

Built by `add-not-and-empty-tests`: an empty text and an empty list are
tested with `is empty`, and a text or a list that holds something with
`is not empty`, as `$ev.buttons is empty` for a text box and
`$ev.answer is empty` for a text box answered with nothing. `empty` is
written after `is` and `is not` only, as `null` is; after any other
operator it is the word `empty`. The left side is a `string` or a list
of values, which `enable` checks, or a list the bot keeps (see "Lists
the bot keeps"). An absent value is not empty: neither test holds for
it, as no test but `is null` holds for an absent value.

Decided: a firing whose action reads an absent field is given up, with
a line in the operator log that names the handler and the field. It does not
send an empty argument and does not stop the handler.

Some fields are absent only because nobody has asked the grid yet. Those
are lazy fields, which the next section describes.

### Lazy fields

Built by `add-lazy-fields`: a field whose value the bot may have to look up
has the type `lazy<T>`. The value is a `T` that the bot has already, or
can ask the grid for, or cannot get. A `lazy<T>` has four methods, called
with `()` at the end of a path, as in `$ev.sender.display_name.quick()`:

| Method | Gives | What it does |
|---|---|---|
| `quick()` | `T?` | The value when the bot has it already and no lookup is needed, and null otherwise. It never waits |
| `get()` | `T?` | Makes the lookup first where one is needed, and waits for its answer. Null when the lookup runs out of time or the grid answers with an error; the failed lookup is then written to the log |
| `must()` | `T` | As `get()`, but where it cannot give a `T` it terminates the handler's firing: the firing is given up, with a line in the operator log, and the handler stays enabled |
| `ready()` | `bool` | Whether the value is there without a lookup: true exactly where the field is ready, with a value or, for a `lazy<T?>`, with null |

A `lazy<T?>` may be ready with null: the bot knows without asking that
the field has no value. `Sender.person` is the one such field, ready
with null for `system` and for an object a group owns. `quick()`,
`get()` and `must()` give null then without a lookup, and `ready()` is
true. `must()` also gives null where the lookup gives null, and ends
the firing only where the field is not ready and its lookup fails or
there is none. A lookup that fails or runs out of time leaves `ready()`
false.

A `lazy<T>` is converted to a `T?` wherever one is asked for, by its
`get()`: `$ev.sender.display_name` in a test, a pause key or a command
is `$ev.sender.display_name.get()`. A filter waits for it as an action
does.

A lookup has 5 seconds, the time the message log gives a name
(`msglog::NAME_WAIT`); after that it has failed, as it has when the grid
answers with an error or with nothing, or there is no session. A failed
lookup behind `get()`, or behind a field read without a method, is a
line in the operator log that names the handler, the value and why it
failed. `quick()` and `ready()` never ask.

The lazy fields, each with the lookup that stands behind it:

| Field | Type | The lookup |
|---|---|---|
| `Avatar.name` | `lazy<string>` | The name lookup by UUID (`names::Names`, up to `msglog::NAME_WAIT`). Ready at once where the grid's message carries the name |
| `Avatar.display_name` | `lazy<string>` | The same lookup, which gives both names |
| `Group.name` | `lazy<string>` | The group's profile (`ask_group_profile`). Ready at once for the avatar's own groups and where the message names the group |
| `Experience.name` | `lazy<string>` | The service that names experiences. Ready on a `request:experience` event, which waits for it |
| `Object.owner` | `lazy<Avatar \| Group>` | The simulator's answer to who owns an object (`request_object_owner`). Ready where the message carries the owner and on a `request` event, which waits for it |
| `Object.placement` | `lazy<Placement>` | What the simulator has described of the object (`Lookup::Object`, `Session::thing`): the object scan of the region is started where none runs, and the lookup fails once the surroundings have settled without the object, or after 5 seconds. Ready on an element of `$nearby.objects`; an object without a UUID has neither field |
| `Object.distance` | `lazy<float>` | The same lookup, which gives both: the metres from the avatar, as `scan` gives them |
| `Sender.name` | `lazy<string>` | As the member's: an avatar's is lazy, an object's and the grid's are there |
| `Sender.person` | `lazy<Avatar?>` | Follows `Object.owner` for an object; ready at once for an avatar, and ready with null for `system` and for an object a group owns |

A field of a lazy field's value is reached through the conversion:
`$ev.sender.owner.name` asks for the owner and then for the owner's name.

Built by `add-lower-method`: `lower()`, the method of a `string` (see
"Order and text"), follows a `lazy<string>` and its methods. After the
field alone it reads it as `get()` does, so
`$ev.sender.display_name.lower()` waits for the name; after `quick()`,
`get()` or `must()` it takes what that method gives. It does not follow
`ready()`.

The lists the bot keeps, `$friends` and `$groups`, are lazy too, built by
`add-lazy-kept-lists`, and so are `$nearby.avatars`, built by
`add-nearby-avatars` as a lazy list from the start, and `$nearby.objects`,
built by `add-nearby-objects`: see "Lists the bot keeps" and
"`$nearby`". They are no fields, and take three of the
methods, on the right of `in` and `not in`.

A lookup of the grid's directory, `${grid.avatars.by_name($ev.text)}`,
and a cast into an avatar, `$ev.text.into<Avatar>()`, are no fields
either, and are read as a `lazy<Avatar>` is, with all four methods (built
by `add-avatar-directory`; see "`$grid`"). Their lookup is the grid's
search by name, or the names of an avatar by its UUID. So are
`${grid.groups.by_name($ev.text)}` and `$ev.text.into<Group>()`, read as
a `lazy<Group>` is (`add-group-directory`): their lookup is the search of
the directory for groups by name, or the name of a group by its UUID.

`placement` and `distance` of an `Object` are lazy (built by
`add-nearby-objects`), where they were to be plain fields "there once the
simulator has described the object": without a scan in the region the
simulator has described nothing, so a plain field would be absent on every
object of an event until the operator ran `scan` or configured
`scan_distance`. Lazy, a read starts the scan as a `touch` does, and
`quick()` reads what is there without starting it. Filling them as an
event is made, so that `quick()` is of use on the object of an event, is
left open.

Not lazy, and to be looked at when it is built: `state` of another
`Avatar`, which is there once the simulator has described the avatar. A
field that is absent
because the grid's message leaves it out, such as `uuid` of an `Object`
or of an `Item`, is no lazy field: no lookup gives it.

### Unions and subtypes

`A | B` is a value that is one of the two. A union has a `kind` field, an
`EntityKind`, that says which, and the fields its members share can be read
without knowing which.

Decided: a field that only some members have reads as null on the others.
`$ev.sender.owner` is the owner when the sender is an `Object` and null
otherwise, so `$ev.sender.owner is null` holds for an avatar's message. A
field that no member has is refused when the handler is checked.

Decided: a member's name in a path narrows the union to that member.
`$ev.sender.Object` is the sender when it is an `Object` and null
otherwise, and its type is `Object?`. So `$ev.sender.Object.uuid` is a UUID
only for an object.

Decided: a filter asks which member a value is with `is`: `$ev.sender is
Object` holds where `$ev.sender.Object is not null` does, and `$ev.sender
is not Avatar` where `$ev.sender.kind != avatar` does. The type is one of
`Avatar`, `Object`, `System` and `Group`, and a null value is none of
them.

An event type is a subtype of every prefix of its name: a `request:tp` is a
`request`. A member of a union is a subtype of the union: an `Avatar` is a
`Sender`. A value of a subtype can go wherever the supertype is asked for,
and not the other way round.

Decided: a subtype may give a field a narrower type than its supertype
does. `sender` is a `Sender` on `im` and an `Avatar` on `im:avatar`. A
handler is checked against the event it is made for, so
`im $ev.sender hello` is accepted in a handler for `im:avatar` and refused
at `enable` in one for `im`. `docs/events.md` gives the narrowed types with
each event.

`to` of the family `sent` is the same case, with the union `Avatar |
Group`: an `Avatar` on `sent:im`, a `Group` on `sent:group`, and no value
at all on `sent:chat`. `$ev.to.kind` is `avatar` or `group`,
`$ev.to.Avatar` and `$ev.to.Group` narrow it, and `$ev.to.name` and
`$ev.to.uuid` are read without knowing which; `$ev.to.display_name`, which
only an avatar has, is null on a group. The union itself goes nowhere an
`Avatar` or a `Group` is asked for, has no written form, and is no value
of a pause key: `handler greet pause start $ev.to` is accepted in a
handler for `sent:im` and refused at `enable` in one for `sent`, which
writes `$ev.to.Avatar`.

`party` of a `money` event is the same union on every one of the five
events: an `Avatar` or a `Group`, or null where the record names nobody.
No subtype narrows it, since a group can pay the avatar as an avatar
can. `$ev.party.kind` says which, `$ev.party.Avatar` and
`$ev.party.Group` narrow it, and `in $friends` and `in $groups` take it
as it is. `im $ev.party "Thank you!"` is refused at `enable`, which
writes `$ev.party.Avatar`; a firing for a group's payment gives that up
with a line in the operator log, and a test `$ev.party.kind == avatar`
keeps the handler quiet for it.

### Equality

Filters test for equality with `in`, `not in`, `==` and `!=` (see
`docs/events.md`, "Filters"). Two values are equal when they are of one type
and the same.

Decided: a value of a union equals a value of one of its members only when
it is that member, and equal to it. A `Sender` equals an `Avatar` only when
the sender is an avatar and the same one. An object never equals its owner,
and an object named like an avatar equals no avatar. Whoever answers for an
object is reached by a field, `$ev.sender.person`, not by the comparison.

Decided for the types that follow:

| Type | Equal when |
|---|---|
| `Avatar` | The UUIDs are the same. An avatar written by name (see "Lists") equals the avatar whose `name` is the same as `names::full_name` reads both |
| `Object` | The UUIDs are the same. An object with no `uuid` equals nothing |
| `Group`, `Experience` | The UUIDs are the same |
| `string` | The texts are the same, letter for letter |

### Order and text

Decided: a filter compares numbers with `<`, `<=`, `>` and `>=`, and tests
a `string` for what it contains, starts with and ends with (see
`docs/events.md`, "Filters").

Decided for the types that have an order:

| Type | The smaller one is |
|---|---|
| `int`, `float`, `amount`, `channel` | The lesser number |
| `duration` | The shorter span |
| `time` | The earlier moment. It has no literal, so it is compared with another `$` value only |

The two sides have one type. A literal reads as the left side's type, so
`$ev.sender.distance < 10` compares two `float`s. Two `$` values of
different types are refused when the handler is checked, an `int` against
a `float` included: a cast turns one of them into the other's type,
`$me.state.position.z > $params.floor.into<float>()` (see "Literals and
`$` values").

No other type has an order: not a `string`, a `uuid`, a `bool` or an
enum, nor a `Vector` or an `AvatarState`.

Decided for text: `contains`, `starts` and `ends` take a `string` on both
sides and compare letter for letter, as `==` does. An empty literal on
the right is refused, since every text contains it. They are for no other
type. A name is tested as text through its field,
`$ev.sender.name starts "Jane "`, not on the `Avatar`.

Built by `add-lower-method`: a `string` has the method `lower()`, which
gives the text with every letter in lower case (`str::to_lowercase`, the
lower case of Unicode without a locale), and null for null. It is a
`string`, and stands wherever a value may: after a field, after a method
of a lazy field and after `$params.NAME`, on either side of a test, in a
pause key and in an argument. So `$ev.text.lower() starts "!help"` and
`$ev.to.region.lower() == $me.state.region.lower()` compare without
regard to case with the operators as they are. After any other type, and
before any other step, it is refused when the handler is checked. A
literal with a letter `lower()` would change, against a side that ends
with `lower()`, is refused by `==`, `!=`, `contains`, `starts` and `ends`;
a `$` value and a list are read as they are.

Built by `add-counters-and-counts`: a list or a set of values has the
method `count()`, which gives how many values it holds as an `int`, a
value held twice by a list counted twice, and null for null. It follows
a list of values of an event, lazy or not, and a variable that is a list
or a set, and stands wherever an `int` may; nothing follows it but
`into<T>()` (`add-value-expressions`). Like
`lower()` it maps the value at hand and is no method of a lazy field.
After any other type, a text among them, and before any other step, it
is refused when the handler is checked. The lists the bot keeps take
`count()` too, as a value of their own (`add-list-values-and-find`; see
"Lists the bot keeps").

Built by `add-local-time`: a `time` has the step `zone(ZONE)`, which gives
the moment as a `localtime` in the zone ZONE (see "Local time"). Like
`lower()` it is no method of a lazy field: it is a step of its own,
`events::Step::Zone` with its zone, and it follows a `time` only. One
field of the `localtime` follows it, and nothing after that but
`into<T>()`. A `Weekday` has no order.

Built by `add-value-expressions`: a value has the step `into<T>()`, which
gives it as a value of the type T where the table of casts has the pair
(`events::cast_of`, `Value::cast`). Like `lower()` it maps the value at
hand, a lazy one read first as `get()` reads it, and null stays null; it
continues the path with a T, so what follows it is what follows a T. It
follows a field, a method of a lazy field, `lower()`, `count()` and a part
of a `localtime`; after `lower()` and `count()` it is the only step that
may. `ready()` gives a `bool`, which has no cast, so nothing follows it
still.

Built, in `events::order` and `events::within`, beside `events::equal`.
Each of the three says yes, no, or that it is not decided, and a test
holds only on a yes or a no that its operator asks for. Since
`add-not-and-empty-tests` a test keeps that third outcome up to the
entry of the filter, which holds only on a yes: `not` over a test that is
not decided is not decided either, so `not ( $ev.text contains
$params.word )` holds for no message while the parameter is empty, as
`$ev.text not contains $params.word` does not. Not decided is an
absent side, two values of different types, and for text an empty text on
the right, which a `$` value can still give when an event arrives: so
`not contains` on an absent text and on an empty parameter does not hold
either. `channel` has its order since `sent:chat` carries one, and
`float` since `$me.state` carries one. Two `float`s are compared exactly,
as numbers: a number that is no number equals nothing and has no place
in the order, so of the six comparisons only `!=` holds for it. A `float`
in a pause key is kept by its bits, with `-0.0` as `0.0`.

### Literals and `$` values

An argument written out in a command is an untyped word. The parameter reads
it in its own way, as today: an `AVATAR` parameter takes `First Last`,
`first.last`, a single word or a UUID, and looks the name up.

A `$` value has a type. It is put in after the command has been split into
arguments, always as one argument, and is never read again as text. Its type
must be the parameter's type or a subtype of it. So `im $ev.sender.uuid hi`
is refused when the handler is enabled: `uuid` is not `Avatar`.

This is a safety rule as much as a typing rule. `say` reads a literal the
way a viewer's chat bar does, so `/1 hello` goes to channel 1. If
`say $ev.text` read its argument that way, whoever sends the bot `/1 ...`
could make it speak on a channel that scripts listen to. A `string` value is
said as it is.

Built so: in an action, the first word of `say` is read as the chat bar
reads it only when it is written out, `//` is refused there, and no word
of `shout` and `whisper` is read at all.

Built by `add-value-expressions`: a value may be written in braces,
`${ev.sender}` for `$ev.sender`, wherever a `$` value and a list the bot
keeps may stand. The splitter of a command line (`control::split`) keeps
an argument that starts with `${` as it is written up to the first `}`
that is not between double quotes, so a value in braces may hold blanks,
quotes and commas; a `${` that is not closed is text there, and a
handler's command refuses it. A call with arguments is written in braces,
with its arguments separated by commas: one that starts with `$` is a
value, any other a word written out. `zone(ZONE)` is the one method with
an argument, and keeps its form without braces; a table of methods says
what each takes. `show` writes a value without braces.

Alternatives not taken: the brackets of any word that starts with `$`
followed with no braces, which sits too close to `say $ev.text (really)`
and would have left a value inside text no form, which a template now
has; a splitter of its own
for the commands of a handler, which would have to agree with the other
on everything but the braces; and nested braces, which no value needs.

Built by the same change: explicit casts, `into<T>()` after a `$` value,
with T a type by its name. The casts are those that need no lookup:

| From | Into | Gives |
|---|---|---|
| `int` | `float` | The nearest `f32` |
| `float` | `int` | The whole number towards zero; null for a number that is none and one beyond an `i64` |
| `amount` | `int` | Always |
| `int` | `amount` | Null below 0 and above `MAX_AMOUNT` |
| `int`, `float`, `amount`, `uuid`, `duration` | `string` | What `Value::show` writes |
| `string` | `int`, `float`, `uuid` | What `events::read` reads; null where it refuses |

A cast the table does not have, a type into itself among them, is refused
when the handler is checked, naming both types; a T that is no type is
refused when it is written. A cast after a word written out is part of
the word.

Built by `add-avatar-directory`: `string` and `uuid` into `Avatar`, a
cast that waits. It is no step that `Value::read` meets: the reader
makes the lookup `${grid.avatars.lookup(...)}` of it, whose argument is
the value before the cast, with the method and the steps after it (see
"`$grid`"). `show` writes it back as a cast. Built by
`add-group-directory`: `string` and `uuid` into `Group`, the second cast
that waits, read likewise as `${grid.groups.lookup(...)}`. Built by
`add-object-lookups`: `string` and `uuid` into `Object`, the third, read
as `${nearby.objects.lookup(...)}` with the object scan's own distance
(`Scan::Region`). What is still to come: a cast into an `Experience`
(`into<Experience>()`), a lookup of its own, a `time`, a `Location`
and a `Vector` as text, `string` into `bool`, `duration`, `amount` or an
enum, and `into()` with its type left out.

Built by `add-string-interpolation`: the template, a `string` with
values put in, the last form of a value. It has two sources:

- **Written**, `$"TEXT"`, or `${"TEXT"}` in braces: the splitter keeps
  an argument that starts with `$"` whole up to its closing quote, as it
  keeps one that starts with `${`; the reader takes the quotes off, with
  `\"` and `\\`, and cuts what is left into text and values, each value
  `${...}` read as a value in braces is and `\$` a `$` as text. Its
  pieces are kept in the `Word` (`Template::Written`).
- **Kept in a variable**, `$$params.NAME`, `$$globals.NAME` or
  `$$parent.params.NAME`: the `Word` holds the variable only
  (`Template::Var`), and the text the variable holds is cut and typed
  each time the value is read, so the operator changes it with `set`.
  Only a variable is one: the text of an event is somebody else's.

Either is a `string` wherever one stands, and is put in as one argument
that is never read again, as every `$` value is. Its values are a
`string` or a type `into<string>()` casts, and hold no template. A
written text between double quotes, without the `$`, is a literal as it
was. `docs/events.md`, "Templates", has the decisions.

### `$me`

Decided: beside `$ev`, `$params` and `$globals` there is `$me`, the bot's own avatar,
of the type `Avatar`. It serves tests such as `$ev.sender != $me` and
`$ev.sender.owner == $me`. It is known from the first login on.

Decided: `$me.state` is where the avatar is and how it sits (see
"AvatarState"): present whenever the avatar is in a region, and null
otherwise. `$me.online` is true while there is a session and false
otherwise, and never null.

Built: `$me`, `$me.uuid`, `$me.name` and `$me.display_name`, wherever a
value may stand: on either side of a test, in a pause key and in an
action. `uuid` is the one the login gave. `name` is the name the bot logs
in with, as the config writes it, so it is there before any lookup;
`$me` is compared by UUID, and only a test on the text of the name sees
a difference in letter case from the grid's, which `$me.name.lower()`
leaves out. `display_name` is present
when the bot has looked its own avatar up, and is lazy as every
avatar's is (see "Lazy fields"). `$me` is null until the first
login has succeeded and stays known when a session ends. The bot is
asked for it once for each event (`handler::View::me`), and the tests,
the pause key and the action of that event read that one value, as they
read the event.

Built: `$me.state` and `$me.online`, read once for an event as `$me` is:
`$me.state` from what a handler written in Rust is shown
(`handler::View::state`), absent while there is no session and while the
avatar is on its way out of a region, during a teleport and a logout;
`$me.online` from whether the bot has the friend list
(`handler::View::friend`), which it has exactly while there is a session,
and which `$friends.ready()` reads too. Both are kept beside `$me` and not
as its fields, since `$me` is null before the first login, where
`$me.online` is false. A path from `$me` is typed by `events::own`:
`state` and `online` are read of `$me` only, and of another avatar they
are refused by `enable` with an error that names `$me`.

## Lists

A list or a set the operator makes holds values for the filters to test
against: the avatars a handler trusts, the permissions it grants. It is a
variable (`replace-lists-with-variables`; `openspec/specs/variables`): a
parameter of a handler, which that handler reads as `$params.NAME` and a
handler that depends on it as `$parent.params.NAME`, or a global, which
every handler reads as `$globals.NAME`. An action may fill it with `add`,
`remove`, `set` and `clear` (`add-variable-writes-and-parent`): an
avatar, an object, a group or an experience it takes from an event is
kept by its UUID. `count()` after it gives how many values it holds
(`add-counters-and-counts`).

Decided:

- `handler NAME param PARAM type TYPE` and `global NAME type TYPE` make
  it, with `list<T>` or `set<T>` as TYPE.
- `add VALUE...` adds to it, `remove VALUE...` takes out, `set VALUE...`
  puts its elements in place of those it held, and `clear` empties it,
  after `handler NAME param PARAM` or `global NAME`; `show` prints it and
  `delete` removes it. `handler NAME param` and `global` alone list them.

```
global trusted type set<Avatar>
global trusted add "Jane Doe" 11111111-2222-3333-4444-555555555555
handler scripts param harmless type set<RequestKind>
handler scripts param harmless add anim controls
```

Also decided:

- **Types a list may have.** Those that can be written as a literal: the
  scalars of the table above that have one, the enums, and `Avatar`,
  `Object`, `Group` and `Experience`; not `Vector`, whose value is three
  words. An `Avatar` is written as a UUID or a name, the other three as
  a UUID. A list cannot hold a `Request`, a `Dialog` or a `Transaction`.
  A list of `string` holds labels a filter can test `$ev.buttons`
  against with `in`, which asks that every button is one of them.
- **A list and a set.** A `list<T>` keeps a value as often as it is
  added; a `set<T>` holds each once. A test reads the two alike.
- **A value is read when it is given.** A word that does not read as the
  type is refused by `set` and `add`, which then change nothing.
- **A name is not looked up.** `global` and `param` are setting commands
  of the startup script and run before the first login, when no name can
  be asked for. An avatar added by name is kept as that name and compared
  as `perms::Entry::Name` is.
- **A type from the start.** There is no `any`: `type` makes the
  variable, and its type changes only while it holds nothing.
- **Not saved.** The startup script sets them up, as it sets up the
  `perms` rules.
- **Open to change at any time.** Each command is one step, so a handler
  never sees a list half changed. `delete`, and a `type` that would change
  the type, are refused while an enabled handler reads it.
- **Two elements are the same when they were written the same.** An
  avatar by name and the same avatar by UUID are two elements, and
  `remove` takes out the one written the same.
- **A name** is 1 to 32 letters, digits and `_`.
- **The rules of `perms`** keep their entries in sets among the
  parameters of their handler, so a rule goes with its handler.

The lists were first built by `add-scripted-requests`, with a `list`
command and a bare name after `in`; `replace-lists-with-variables` made
them variables, in `scripted/vars.rs` of `russel-handlers`.

### Lists the bot keeps

Decided: beside the lists the operator makes, the bot keeps lists of its
own for the right side of `in` and `not in`, and since
`add-not-and-empty-tests` for the left side of `is empty` and `is not
empty`: its friends, the groups the avatar is in, and the other avatars
in its region.

| List | Type | Holds | In the code |
|---|---|---|---|
| `$friends` | `Avatar` | The avatar's friends: those the login named, as the grid's notices have changed them since | `friends::Friends` (`is_friend`) |
| `$groups` | `Group` | The groups the avatar is in, as the grid last listed them | `groups::Groups` (`get`, `known`) |
| `$nearby.avatars` | `Avatar` | The other avatars in the avatar's region, as the simulator last told (see "`$nearby`") | `Session::avatars`, `Session::avatars_known` |
| `$nearby.objects` | `Object` | The objects around the avatar, as the simulator has described them, once looked up in the region (see "`$nearby`") | `Session::sightings`, `Session::thing` |

```
handler friends_tp filter add $ev.sender in $friends
handler deeded filter add $ev.sender.owner in $groups   # an object of one of the avatar's groups
```

Also decided:

- **Written with `$`, as `$me` is.** `$friends`, `$groups` and
  `$nearby.avatars` are the bot's, and `$params.NAME`, `$globals.NAME`
  and `$parent.params.NAME` the operator's and the handlers'. The two cannot clash, now or when the bot gets more
  lists. `global` and `param` take a bare name, so they cannot change
  these.
- **Read when the test is read.** The test sees the list as the grid last
  told it. A `friend:begun` event already finds its avatar in `$friends`,
  and a `friend:ended` no longer does.
- **Lazy, as a lazy field is** (built by `add-lazy-kept-lists`). A list
  the bot keeps is one it has, can wait for, or cannot get. `$friends` is
  ready whenever there is a session: the login gives the friends.
  `$groups` is ready once the grid has listed the groups since the login
  (`Groups::known`). `$nearby.avatars` is ready as "`$nearby`" says.
  None is ready while there is no session.
- **Three methods, on the right of `in` and `not in`.** `quick()` reads
  the list as it is: where it is not ready the test does not hold, `not
  in` included, with no wait and no line. `get()` waits for it first, and
  a list written without a method is read with `get()`. `must()` waits,
  and turns the event away where the list does not come. A test whose
  left side is absent waits for nothing.
- **The left of `is empty`** (`add-not-and-empty-tests`). `$friends is
  empty`, `$groups is not empty` and `$nearby.avatars.quick() is empty`
  ask whether the list holds anything as the bot knows it when the test
  is read, with the methods as on the right of `in`. Where the bot does
  not know the list, neither `is empty` nor `is not empty` holds: the
  test is not decided. No other operator takes such a list on its left.
  A Rust handler asks the same of `View::friend_count`,
  `View::group_count` and `View::nearby_count`, each `None` where the
  list is not known.
- **`ready()` is a `bool` value** wherever a `bool` stands:
  `$groups.ready() == false` is a test. It never waits.
- **`count()` is an `int` value** (`add-list-values-and-find`):
  `$nearby.avatars.count() >= 10`, alone or after `quick()`, `get()` or
  `must()`. The list is read as on the right of `in`: waited for, not
  after `quick()`, and with `must()` the event is turned away where it
  does not come. The count is of the list as the bot knows it when the
  value is read, and null where the bot does not know the list then.
  Nothing follows it but `into<T>()`, and it is refused on the right of
  `in`.
- **The elements** (`add-list-values-and-find`). An element of `$friends`
  and of `$nearby.avatars` is an `Avatar` with its UUID and the names the
  bot has for it when the list is read, each lazy as in an event
  (`events::Avatar::new` with what `names_of` gives); one of `$groups` is
  a `Group` with its UUID and its name, which come with the list. A Rust
  handler reads them with `View::friends`, `View::groups` and
  `View::nearby_avatars`, each `None` where the bot does not know the
  list.
- **In the order of their UUIDs**, the lowest first, so that the first of
  several elements a search matches is the same for as long as the list
  holds them. The order the grid lists them in, or the order they came
  in, would change from one login or one region to the next.
- **`find(FIELD, VALUE)` and `find_quick(FIELD, VALUE)` give an element**
  (`add-list-values-and-find`), written in braces:
  `${nearby.avatars.find(name, $ev.text)}`. The first element whose
  field FIELD equals VALUE, as `==` compares the two, or null. FIELD is a
  field of the element's type written out; VALUE a word read as the
  field's type or a `$` value that fits it. The list is read as for
  `count()`, after any of the three methods. VALUE is read first, and a
  null VALUE gives null without waiting for the list. What follows is
  what follows a value of the element's type, `uuid`, `name` and
  `display_name.get()` among them; an element is no list, so a search is
  refused on the right of `in`.
- **The names of a kept list** (`Lookup::FriendNames`,
  `Lookup::NearbyNames`). `find()` by `name` or `display_name` of
  `$friends` or `$nearby.avatars` first has the bot look up the names it
  lacks of every element, as one lookup for the list, made once for an
  event and answered with `Found::Listed`. It is answered at once where
  the bot has every name or knows the grid has none, and otherwise asks
  the grid for those it lacks, as the message log asks for the names it
  wants; it fails where the bot does not know the list, when the session
  ends and after 5 seconds. Where it fails the search is made with the
  names the bot has, and the log has the line of the failed lookup.
  `find_quick()` makes no such lookup, and a search by `uuid` or of
  `$groups` needs none.
- **The lookup behind a list** (`Lookup::Friends`, `Lookup::Groups`,
  `Lookup::Nearby`) is one of the handlers' lookups, with their 5
  seconds and their lines: the lookup of `$groups` waits for the list the
  grid sends after a login, that of `$nearby.avatars` for the
  simulator's list of the region's avatars, and that of `$friends` has
  nothing to wait for and fails at once without a session. A list is
  looked up once for an event; its elements are read when the test is
  read. A Rust handler can have the bot look any of them up
  (`Act::Lookup`), and is told that the bot has the list
  (`Found::Listed`); `View::friend`, `View::member` and `View::nearby`
  still answer about one avatar or group.
- **A list is no value.** `is null` does not ask it, and `$friends is not
  null`, naming `is empty`, and `im $friends.get() hello` are refused.
  `ready()`, `count()`, `find()` and `find_quick()` give values of it.
- **Compared by UUID on the right of `in`.** The lists hold UUIDs, so
  `in` looks no name up and compares none; a search by a name compares
  names.
- **No list as an argument.** No command takes a kept list as an
  argument yet. What is read of one is a value, and stands in a test, a
  pause key and an action: `$friends.count()`, and
  `${friends.find(name, $ev.text)}`, an `Avatar` a command may take.

More such lists are to be expected, the friends that are online among
them, and are not designed here.

### `$nearby`

Decided: `$nearby` is what is around the avatar.

| Field | Type | Holds | In the code |
|---|---|---|---|
| `$nearby.avatars` | `list<Avatar>` | Every other avatar in the region, as the simulator last told: those its list of the region names and those it has described, however far away | `surroundings::Seen`, which `scan avatars` reads (`Session::avatars`) |
| `$nearby.objects` | `list<Object>` | The root prims in the world within the distance of the object scan, and the root prims of what the bot's own avatar wears, nearest first | `surroundings::Sighting`, which `scan` reads (`Session::sightings`) |

Built by `add-nearby-avatars`: `$nearby.avatars` is a list the bot keeps
(see "Lists the bot keeps"), of the type `Avatar`, and not yet a field of
a root. It stands on the right of `in` and `not in` and on the left of
`is empty` and `is not empty`, alone or with `quick()`, `get()` or
`must()`, and `$nearby.avatars.ready()` is a `bool`. Since
`add-list-values-and-find` `$nearby.avatars.count()` is an `int`, and
`${nearby.avatars.find(name, $ev.text)}` the first avatar in the region
of that name, in the order of their UUIDs (see "Lists the bot keeps"). `$nearby` alone, another field and a field after `avatars`
are refused when a test is added. The bot's own avatar is not in it. It
becomes a field of the type `list<Avatar>` once a list can be a value;
the spelling stays.

The list is unknown, its lookup fails, and a test on it does not hold, as
with a list the bot does not know:

- without a session, and while the avatar is not in a region or is on
  its way out of it (`Session::present` fails);
- after a login or an arrival in a region, until the simulator's first
  list of the avatars there has come (`Session::avatars_known`). The
  lookup waits for it, and asks the simulator nothing; what it found is
  of one region, and is waited for again after the next arrival;
- while RLV holds `shownearby`;
- while `shownames`, `shownames_sec` or `shownametags` hides any avatar
  the list would hold (`Limits::hides`, with the exceptions of each): the
  list is hidden whole, since one that left the hidden ones out would
  tell who they are not. With nobody hidden in the region it is known,
  restriction or not. The rule considered and not chosen was to hide it
  whenever one of the three is in force at all (`Limits::names_hidden`),
  which exceptions could never open.

The restrictions are every holder's, as for what the bot does by itself:
`rlv mode override` exempts nothing of the list. `showminimap` does not
change it. Its lookup fails at once under RLV, with the restriction in
the line.

Built by `add-nearby-objects`: `$nearby.objects` is the fourth list the
bot keeps, of the type `Object`, read as `$nearby.avatars` is, with
`count()`, `find()` and `find_quick()`. It holds the root prims in the
world within the distance of the object scan in the region, which `scan`
lists without a switch, and the root prims of what the bot's own avatar
wears; nothing another avatar wears (asking for the properties of
everything everyone wears is traffic no handler asked for) and no child
prim. An element carries its name and owner as the simulator gave them in
the stay, and its `placement` and `distance`, ready. The elements are
read nearest first, by UUID where two are equally far.

Its lookup (`Lookup::Objects`) starts the object scan of the region where
none runs and asks the simulator for the properties of the objects of the
list it lacks, as a `scan` without arguments does, and is answered once
the surroundings have settled and every object is named, or at its limit
of 30 seconds (`commands::SCAN_LIMIT`, where every other lookup has 5)
with what the bot has then and a line in the log. It is ready once a
lookup was answered in the stay, as far as that lookup listed, not when
the scan has settled: with `scan_distance` the scan settles by itself
with no object named, and a list ready then would give `find_quick(name,
...)` nothing to find. What it found is forgotten when the avatar leaves
the region or the session ends, and a lookup under way fails then. An
event keeps the outcome of its lookup; where the bot no longer gives the
list, as after a `tp` in the action, the kept outcome is dropped and the
list asked for once more.

`scan(DISTANCE)` after it is the list within DISTANCE metres
(`Lookup::Objects` with a `Reach` of 1 to 1024 metres; 0 is the region's
distance), a part of the root and not a step of a path, since a list is no
value and a step cannot ask the bot. A distance further than the scan
reaches raises it; a nearer one only shortens the list. A `$` value as the
distance is an `int`, read before the list; a null one gives a list the
bot does not know, and one out of range a lookup that fails at once. RLV's
`camdrawmax` cuts the list, and an owner that `shownames` hides is left
out of an element, the bot's own avatar and a group never.

Built by `add-object-lookups`: `$nearby.objects`, and its `scan()`, is
followed by the three lookups of `$grid`, each with one argument and
written in braces, and each an `Object` read as a lazy field is, with
`quick()`, `get()`, `must()` and `ready()`; `into<Object>()` of a
`string` or a `uuid` is `lookup()` of the value before it. `by_name()`
takes an object's name (`events::ObjectName`, a third inline name: the
text without the blanks around it and in lower case, none where it is
empty or longer than 63 bytes); `by_uuid()` a UUID; `lookup()` either.
A lookup after a method of the list, as `$nearby.objects.quick()`, and a
lookup of `$nearby.avatars` are refused.

- **By a name among the list, by a UUID among everything described.** A
  name is looked for among the elements of `$nearby.objects`, the
  nearest first, then the lowest UUID: the bot has names for those only,
  since it asks for the properties of the list and of nothing else. A
  UUID names one prim, whose properties the bot can ask for alone, so it
  finds whatever the simulator has described under that UUID: a child
  prim, with the distance of its root, and what another avatar wears,
  with the placement `worn_by`. That is what `touch` with the UUID
  written out reaches, and a button of a linkset is what a kept UUID
  most often is. The price: `${nearby.objects.by_uuid(X)}` may give an
  object that `in $nearby.objects` does not hold. Not taken: a UUID
  among the list only, the tidier rule, which would leave `touch
  $params.button.into<Object>()` failing for the commonest case.
- **A name is compared whole, whatever its case**, as a group's is, the
  rule a name typed into a message needs; `find(name, ...)` stays the
  comparison letter for letter. Of several objects of one name the
  nearest is taken: an object's name is often shared, and failing there,
  as a group's lookup does, would make it useless for a row of chairs.
- **Answered as soon as the bot has the object.** The lookups
  (`Lookup::ObjectNamed` and `Lookup::ObjectOf`, each with its `Reach`)
  are looked at where the lists are (`Bot::settle_objects`): at once,
  and then every `SCAN_POLL`. They start the scan and raise its distance
  as a lookup of the list does (`reach_for_list`), and ask for the
  properties the list within the reach lacks, by a name, or for those of
  the one prim, by a UUID. A lookup by a name fails once its list is
  complete without the name, and one by a UUID once the surroundings
  have settled without the prim; both have the list's 30 seconds, since
  both may wait for a scan just started, and fail with the stay. Not
  taken: waiting for the whole list, as `find()` does, which in a slow
  region answers after up to 30 seconds where the one object wanted is
  named within the first. The price is that of two objects of one name
  the lookup may give the further one where its properties came first;
  `find()` waits and gives the nearest. A lookup that runs to its end
  does not make the list ready.
- **Answered without a value.** Both are answered with `Found::Here`,
  which carries no object; the reader takes it from the `View`
  (`View::object_named` and `View::object_of`), as far as the bot has
  it: described, within the reach and RLV's vision limit, and with its
  properties. An answer the table kept would be given to the next event
  though the object had moved or gone; read from the `View`, the
  distance is that of the moment. Where the `View` gives none for an
  event that keeps the lookup as found, as after a `tp` in the action,
  the event drops it and asks once more. Not taken: `Lookup::Object(uuid)`
  for `by_uuid()`, which asks no properties, has no reach and fails
  after 5 seconds, as the object of an event needs it.

Open: what other avatars wear, as a list of its own or a switch of
`scan()`, and so by a name; `placement` and `distance` filled as an
event is made.

The events `avatar:arrived` and `avatar:left` (`add-avatar-arrival-events`)
are read off this list: an avatar has arrived when the list has come to
hold it, and left when it holds it no longer, compared with the list as
the bot last knew it since its avatar entered the region. While the list
is unknown or hidden, nothing fires and the list last known is kept; the
first list after an arrival in a region fires nothing. See
`docs/events.md`, "Other avatars".

Each element's `state` and `online` wait for a later change, as "Avatar"
says.

### `$grid`

Decided: `$grid` is what the grid knows beyond the avatar's region.

| Field | Type | Holds | In the code |
|---|---|---|---|
| `$grid.avatars` | | The grid's directory of avatars, looked up one at a time and never listed | `Commands::search`, `Session::find_avatar` |
| `$grid.groups` | | The grid's directory of groups, looked up one at a time and never listed | `Bot::look_up`, `Session::find_group` |

Built by `add-avatar-directory`: `$grid.avatars` is followed by one of
three lookups, each with one argument and written in braces, and each an
`Avatar` read as a lazy field is, with `quick()`, `get()`, `must()` and
`ready()`:

| Lookup | Its argument | Finds |
|---|---|---|
| `by_name()` | A `string` | The avatar whose name it is: `First Last`, `first.last` or one word with the last name `Resident`, in any case (`names::full_name`) |
| `by_uuid()` | A `uuid` | The avatar of that UUID, with its names (`Lookup::Names`) |
| `lookup()` | A `string` or a `uuid` | By UUID where the text reads as one, and by name otherwise |

The argument is a word written out, read by `events::read`, or a `$`
value, read first as `get()` reads it; a lazy argument waits for its
lookup, and an absent one gives an absent avatar without a search. A
text of three words or more, or of more than 63 bytes, is no avatar's
name, and its lookup fails at once with a line, asking nothing.

The bot answers a name from the names it resolved for a command
(`Commands::known`) and from the avatars whose names the message log
holds (`Recorder::named`), and otherwise starts the grid's search that
`im` makes for a name, or joins the one under way (`Commands::search_for`).
A name found is kept for the next command and lookup. A lookup of the
directory is one value of `events::Lookup`, `Lookup::Avatar` with the
name held in 63 bytes, so that `Lookup` stays `Copy`.

An avatar that is not found is a lookup that failed: nobody of that name,
a UUID that is no avatar's, a search the grid does not answer within the
5 seconds of every lookup, and no session. Nothing is remembered of a
failure.

Built by `add-group-directory`: `$grid.groups` is followed by the same
three lookups, each a `Group` read as a lazy field is, with the same four
methods. `by_name()` takes a group's name, matched as a whole, without
the blanks around it and whatever the case; `by_uuid()` asks for the
group's name (`Lookup::Group`); `lookup()` is either. A text that is
empty or longer than 35 bytes is no group's name, and its lookup fails
at once with a line, asking nothing. The name is held in
`Lookup::GroupNamed`, in the 63 bytes of an avatar's name, so that
`Lookup` stays `Copy`.

The bot answers a name from the avatar's own groups and from the names
the grid gave in the session (`Told::groups`), and otherwise sends the
directory's search for groups (`DirFindQuery`, answered by one or more
`DirGroupsReply`). The one group of the name in an answer is found, and
its name kept in `Told::groups`; two of the name fail the lookup; an
answer without a group, where none came before, fails it at once; and a
search whose answers list no group of the name fails a second after the
last of them, since the grid marks no last message. A group that is not
found is a lookup that failed, as for an avatar, and nothing is
remembered of a failure.

`$grid` alone, `$grid.avatars` or `$grid.groups` alone, another field, a
call that is no lookup, a lookup without braces and one with another
number of arguments are refused when they are written, and neither
collection stands where a list does. `show` writes a lookup in braces,
with a name written out in double quotes, and a cast into an avatar or a
group as a cast. Not built: `$grid.objects` and `$grid.experiences`.

## Who and what

### Avatar

An avatar other than the bot's own, or the bot's own where an event says so.

| Field | Type | Notes |
|---|---|---|
| `uuid` | `uuid` | |
| `name` | `lazy<string>` | The legacy name, `First Last`. Present at once where the grid's message carries it (instant messages, chat, offers), otherwise after a lookup |
| `display_name` | `lazy<string>` | Present only after a name lookup has answered |
| `state` | `AvatarState?` | Where the avatar is and how it sits. Read of `$me` only for now (see "`$me`"); of another avatar, an element of `$nearby.avatars` among them, for later changes |
| `online` | `bool?` | Whether the avatar is online, as far as the bot can tell. Read of `$me` only for now, where it is a `bool` and never null; of another avatar, an element of `$nearby.avatars` among them, for later changes |

In the code: `session::Source::Avatar`, `perms::Sender::Avatar`,
`names::Names` (`legacy`, `display`), the `avatar_name`, `display_name` and
`avatar_uuid` columns of `msglog::Record`.

A name is what the grid says, and two avatars never share a legacy name, but
a filter that compares names should compare them as `names::full_name` does:
lower case, `Resident` for a missing last name.

Decided: an event fires at once and does not wait for the name lookup,
which answers up to five seconds later (`msglog::NAME_WAIT`). So
`display_name` is not ready unless the bot knows the name already. The
field is a `lazy<string>` (see "Lazy fields"), which serves a handler
that waits for the name, with `get()` or `must()`, as well as one that
does not, with `quick()`.

Decided: the same holds for `name` where the grid's message does not carry
it, as with the `party` of a transaction. It is not ready unless the bot
knows it already, and is a `lazy<string>` too.

Decided for `state`:

- For the bot's own avatar, `$me`, it is present whenever the avatar is
  in a region, and null otherwise.
- For another avatar it is present once the simulator has described that
  avatar. It is null while only the simulator's list of the avatars in
  the region knows of it, which gives a rough place and no more
  (`surroundings::Seen`), and null for an avatar RLV hides.
- The `position` of another avatar that sits is where the root of its
  seat is: the bot does not work out the place of others on their seats.

Decided for `online`, for later changes:

- True for an avatar the simulator lists in the region, unless RLV hides
  who it is.
- For a friend who lets the avatar see it, what the friend list says
  (`friends::Friends`).
- Null otherwise: the bot does not know. A profile the grid marked as
  online is no evidence for it, since the mark is as old as the profile.
- `$me.online` is true while there is a session and false otherwise,
  never null.

### AvatarState

Where an avatar is and how it sits. Built for the bot's own avatar, as
the `state` event carries it (see `docs/events.md`, "`state`: where the
avatar is and how it sits"), and as a type a filter knows: `$me.state`,
and `$ev.state` and `$ev.old` in a handler for `state`. It is read through
its fields: not compared as a whole, in no pause key and no argument,
the place of a `tp` among them: `tp $ev.old` is refused naming
`AvatarState`, where `tp $ev.old.position $ev.old.region` is taken.

| Field | Type | Notes |
|---|---|---|
| `region` | `string` | The name of the region the avatar is in |
| `position` | `Vector?` | Where the avatar is in the region. While it sits on an object this is worked out from where the object is and how it is turned, and is absent until the simulator has told where the object is |
| `raw` | `Vector?` | The position as the simulator last reported it: in the region while the avatar stands or sits on the ground, relative to its seat while it sits on an object. Absent after a teleport and on a new seat, until the next report |
| `sitting` | `Sitting` | `object`, `ground` or `none` |
| `seat` | `Object?` | What the avatar sits on; present only while `sitting` is `object`. Its `uuid` is absent for a seat the simulator has not named, and its `name` is empty until the simulator has told it. Its `owner` is not known this way: it is lazy, and looked up by the seat's UUID as any object's |

In the code: `events::AvatarState`, made by `events::avatar_state` from
`Session::region`, `position`, `raw_position`, `seat_frame_known`,
`sitting` and `seat_name`; `AvatarState::value` gives the record a filter
reads.

The avatar has no state while there is no session, and from a login until
it has entered a region. `ground` is known only where the bot itself sat
the avatar on the ground, since the simulator does not say it.

### Vector

Three numbers: a position in a region, or a place relative to a seat.

| Field | Type | Notes |
|---|---|---|
| `x`, `y`, `z` | `float` | Metres east, north and up |

In the code: `messages::Vector3`. A `Location` is a `Vector` with the
region it is in. A type a filter knows, read through its fields: not
compared as a whole and in no pause key. It is the position of a `tp` in
an action, `tp $ev.old.position $ev.old.region`, and no other argument.
`position` of an `AvatarState` is a place in the region; `raw` on a seat
is not. It is shown as `X, Y, Z`.

### Local time

A moment as the calendar and the clock of one time zone show it: what
`zone(ZONE)` after a `time` gives, `$ev.time.zone(SLT)`.

| Field | Type | Notes |
|---|---|---|
| `year` | `int` | |
| `month` | `int` | 1 to 12 |
| `day` | `int` | 1 to 31 |
| `hour` | `int` | 0 to 23 |
| `minute`, `second` | `int` | 0 to 59 |
| `weekday` | `Weekday` | |

The type is named `localtime`, in lower case as `time` is. In the code:
`Type::LocalTime`, a `Record` made by `Value::local_time` from
`zones::LocalTime`. Read through its fields, as a `Vector` is: no
written form, no equality, no order and no key, and taken by `is null`
and `is not null` only. The calendar is the Gregorian one. ZONE is `UTC`,
`SLT` (`America/Los_Angeles`), `local`, an offset `+HH:MM` or `-HH:MM`,
or a name of the time zone database, written out (see `docs/events.md`,
"The time of day").

### Object

A scripted object: a prim or linkset in the region, or an attachment.

| Field | Type | Notes |
|---|---|---|
| `uuid` | `uuid?` | Absent where the grid does not say which object it was: an object's inventory offer, some instant messages of objects |
| `name` | `string` | |
| `owner` | `lazy<Avatar \| Group>` | Present only when the simulator has said who owns the object. Local chat does not say whether a group owns it: on a `chat` event the owner is an `Avatar` of the UUID the simulator gives, a group's among them |
| `claimed_owner` | `string?` | The owner's name as the request itself gives it, when the simulator has not confirmed it. For the log; it matches nothing |
| `placement` | `lazy<Placement>` | `hud`, `worn`, `worn_by`, `in_world`, as the simulator has described the object (see "Lazy fields"); ready on an element of `$nearby.objects`, and absent with an object without a `uuid` |
| `distance` | `lazy<float>` | Metres from the avatar, likewise |

In the code: `session::Source::Object` (`id`, `name`, `owner`),
`perms::Sender::Object` with `perms::Owner` (`Avatar`, `Group`,
`Unconfirmed`), `dialogs::Dialog` (`object`, `object_name`, `owner`,
`owner_id`), `session::Thing` (`placement`, `distance`),
`messages::Properties`.

`owner` and `claimed_owner` are apart on purpose. A script permission
request names its owner in text the sender controls; `perms` keeps that as
`Owner::Unconfirmed` and lets no rule match it. A handler must not be able
to trust it by mistake either.

### Group

| Field | Type | Notes |
|---|---|---|
| `uuid` | `uuid` | |
| `name` | `lazy<string>` | Present for the avatar's own groups, and for another once the grid has told it |

In the code: `messages::Membership`, `grouplog::GroupMessage` (`group`,
`group_name`), `perms::Ask::Group`.

### System

The grid itself: a message with no avatar and no object behind it.

| Field | Type | Notes |
|---|---|---|
| `name` | `string` | What the message gives as its sender |

In the code: `session::Source::System`.

### Sender

`Avatar | Object | System`: whoever an event comes from.

| Field | Type | Notes |
|---|---|---|
| `kind` | `EntityKind` | `avatar`, `object`, `system` |
| `name` | `lazy<string>` | The member's name |
| `uuid` | `uuid?` | The member's UUID; absent for `system` |
| `person` | `lazy<Avatar?>` | The avatar that answers for the sender: the avatar itself, or the confirmed avatar owner of an object. Null for a group's object and `system`, which are ready with it, and for an object with no confirmed owner, which is not ready |

`person` is what `perms` means by "an avatar stands for its objects too"
(`perms::Entry::matches`). A filter on `$ev.sender.person` covers a person
and everything that person owns, and covers nothing unconfirmed. A filter on
`$ev.sender` itself covers the person and no object (see "Equality").

Decided: the field is named `person` and not `avatar`, so that it cannot be
mistaken for the member `$ev.sender.Avatar`, which is the sender when it is
an avatar and never the owner of an object.

### Location

| Field | Type | Notes |
|---|---|---|
| `region` | `string` | Grids compare region names without regard to case; a filter does with `region.lower()` |
| `x`, `y`, `z` | `float` | Metres inside the region |

In the code: `surroundings::Location`. As text it is `Region/X/Y/Z`, the
form `persist` takes.

Built: `to` of a `moved:tp` event and `location` of a `placement` event
are such values, for handlers written in Rust and for a filter. Flat, as
the table has it: `$ev.to.z`, not a `Vector` under a field. A type a
filter knows, read through its fields: not compared as a whole and in no
pause key. It is the whole place of a `tp` in an action, `tp
$ev.location`, and no other argument. `region` is the name as the command or the
config wrote it, which can differ in letter case from the one the
simulator gives in `$me.state.region`: `$ev.to.region.lower() ==
$me.state.region.lower()` compares the two without regard to it.

### The held placement

What the bot holds the avatar to: where, and how it is to sit. The
`placement` event carries its two parts beside the mode.

| Field | Type | Notes |
|---|---|---|
| `location` | `Location?` | Absent while no location is held |
| `sit` | `HeldSit` | `object`, `ground`, `stand` or `unchanged` |
| `seat` | `uuid?` | The held seat, while `sit` is `object` |

In the code: `persist::Placement`, with `persist::SitState`. As text it
is `Region/X/Y/Z SIT`, as `persist` answers and `status` shows on its
`persist` line.

Decided (`add-moved-placement-events`): **the held placement is no
type.** The `placement` event carries its parts as fields beside the
mode, and nothing else hands the record to a handler. **`Placement`
stays the name of the enum of `Object.placement`** (`hud`, `worn`,
`worn_by`, `in_world`), which a later change builds; this document calls
the record of the code (`persist::Placement`) "the held placement". The
held sit state, a UUID or one of three words, is the enum `HeldSit` and
the `uuid` `seat`, as `AvatarState` has `sitting` and `seat`; the enum is
not named `SitState`, the name of the code, so that it is not mixed up
with `Sitting`.

### Item

Something of the inventory, as far as an event tells of it.

| Field | Type | Notes |
|---|---|---|
| `uuid` | `uuid?` | The item or folder as it lies in the inventory. An avatar's offer says it; an object's does not |
| `name` | `string` | |
| `type` | `ItemType` | The asset type as `inventory` lists it: `notecard`, `object`, `folder`, ... (`inventory::type_name`) |

In the code: `perms::Ask::Inventory` (`item`, `text`, `asset_type`),
`session::InventoryOffer`, `inventory::Item`. As a `request:inventory`
event carries it: `events::Item`, whose `type` is the field `ty`.

### Experience

| Field | Type | Notes |
|---|---|---|
| `uuid` | `uuid` | |
| `name` | `lazy<string>` | Present once the grid has told it |

In the code: `perms::Experience`, and `events::Experience` as a
`request:experience` event carries it.

## What waits for an answer

### Request

Something an avatar or an object asks of the avatar and a viewer answers
with a dialog. `request` events carry one, and it is the value `accept` and
`decline` take.

| Field | Type | Notes |
|---|---|---|
| `number` | `int` | The number `perms waiting` lists it by; `accept KIND #7` names it. Given when the request begins to wait, which every request does that RLV does not have the bot drop or accept: one the auto-accept rules accept has a number too |
| `kind` | `RequestKind` | The kind as `perms` names it: `tp`, `tprequest`, `friend`, `inventory`, `group`, `anim`, `attach`, `controls`, `camera`, `experience`. `multiple` for a script that asks for several permissions at once |
| `kinds` | `list<RequestKind>` | Every kind of the request: one, except for such a script. Never holds `multiple` |
| `sender` | `Sender` | |
| `text` | `string?` | What the offer or request says, where it says anything |
| `time` | `time` | When it began to wait |

Fields of the subtypes:

| Type | Field | Type | Notes |
|---|---|---|---|
| `request:tp` | | | A teleport offer. `sender` is an `Avatar` |
| `request:tprequest` | | | An avatar asks to be teleported to the bot. `sender` is an `Avatar` |
| `request:friend` | | | A friendship offer. `sender` is an `Avatar` |
| `request:inventory` | `item` | `Item` | `sender` is an `Avatar`, or an `Object` without a `uuid` |
| `request:group` | `group` | `Group` | An invitation |
| | `fee` | `amount` | What joining costs, as the invitation says; `0` for none |
| | `inviter_name` | `string` | The invitation names the inviter by name only |
| `request:script` | `permissions` | `list<RequestKind>` | `anim`, `attach`, `controls`, `camera`: the same as `kinds`. `sender` is an `Object` |
| | `granted` | `list<RequestKind>` | Those of `permissions` that RLV has the bot grant whatever a handler decides: `attach` and `controls` while `acceptpermission` is in force, and none otherwise |
| `request:experience` | `experience` | `Experience` | `sender` is an `Object` |

What the notes say of `sender` are narrowings in the sense of "Unions and
subtypes": on `request:tp` it has the type `Avatar`.

In the code: `perms::Request` (`sender`, `ask`, `seq`, `at`), `perms::Ask`,
`perms::Kind`. As an event carries it: `events::Request` (`time`,
`number`, `kinds`, `sender`, `text`, `asked`), where `kind` and
`permissions` are read off `kinds`, and `events::Asked` holds what a
subtype adds.

Three points of the code shape this type:

- A group invitation names its inviter by name, and the bot looks the UUID
  up (`perms::Sender::Inviter`). When that lookup finds nobody, `sender` is
  absent and only `inviter_name` is left. `Avatar.uuid` stays mandatory.
- A script permission request with several permissions is one request, and
  accepting it grants all of them (`perms::Request::kinds`). That is why
  there is one `request:script` with a list, not a subtype per permission.
  `kind` is there for the test of one value, `$ev.kind == anim` or
  `$ev.kind in LIST`. `multiple` names no kind: it says nothing of which
  permissions are asked for, so a list that holds it lets every combination
  through. A handler that means to answer such a request tests `kinds` or
  `permissions`.
- The lure of a teleport offer, the transaction of a friendship or inventory
  offer, and the invitation's id are what the answer has to name. They stay
  inside the request and are not fields: a handler answers a request by
  passing the request, not its parts.

### Dialog

A dialog a script has shown the avatar. `dialog` events carry one, and it
is the value `dialog answer` and `dialog ignore` of an action take.

| Field | Type | Notes |
|---|---|---|
| `number` | `int` | The number `dialog list` shows; `dialog answer 7 ...` names it, and so does an action's `dialog answer $ev`, which goes by it |
| `object` | `Object` | The object that sent it, with its `uuid` and `name`. `owner` is present only when the dialog gives the owner's UUID: an `Avatar` of that UUID and name when the dialog gives a first name, a `Group` otherwise. `claimed_owner` is the owner's name as the dialog gives it |
| `text` | `string` | What the dialog says, with its line ends |
| `channel` | `channel` | Where the answer is said |
| `kind` | `DialogKind` | `buttons`, `text` |
| `buttons` | `list<string>` | The labels, in the dialog's order; empty for a text box |

In a handler for a `dialog` event `$ev` is a `Dialog` with the fields
every event has beside these; `dialog` of a `dialog_closed` event is one
without them. A `Dialog` has no written form: a written number or `last`
could name another dialog than the event's, so an action names a dialog
by `$ev` only. No test and no pause key takes one as a whole; its fields
are tested, `$ev.object` as a pause key among them.

In the code: `dialogs::Dialog`, `dialogs::Kind`, `surroundings::Received`;
as an event carries it, `events::DialogShown` and `events::DialogKind`,
built by `events::dialog_shown`.

## What happened to the money

### Transaction

| Field | Type | Notes |
|---|---|---|
| `kind` | `TransactionKind` | `paid`, `unconfirmed`, `failed`, `received`, `spent`: the last word of the event's name |
| `amount` | `amount` | Up to `payments::MAX_AMOUNT`; the one larger sum the grid can report reads as that maximum |
| `balance` | `int?` | The balance the grid reported with it; null on `unconfirmed` |
| `party` | `Avatar \| Group ?` | Who paid or was paid: for a payment to an object, its owner. Null where the record names nobody. An avatar's `name` is null unless the bot knows it already (see "Avatar"); a group's unless it is one of the avatar's groups. Both names are lazy (see "Lazy fields"); `party` itself is not, since no lookup gives a party the record does not name |
| `object` | `Object?` | For a payment of the bot to an object only: `paid`, `failed` or `unconfirmed`. Its `owner` is the `party`, and its `claimed_owner` is null |
| `text` | `string` | The record's text: the grid's line, with the payer's description |
| `code` | `int` | The grid's number for the kind of transaction, the record's `type` |
| `by` | `SentBy?` | Whose command the payment was, on the record that settles a payment of the bot: `operator` or `handler`. Null on every other, money that came in and a late confirmation among them. The record in the transactions file has no such column |
| `time` | `time` | When the bot learned the outcome |

A `Transaction` is what a `money` event carries (see `docs/events.md`,
"`money`: a transaction of the avatar"), as fields of the event: `$ev`
is an `event`, not a value of its own type, and no test, pause key or
command of an action takes it as a whole.

In the code: `txlog::Transaction`, `txlog::Kind`, `events::Money`,
`messages::TransactionInfo`.

## Types the bot has and no event carries yet

These exist in the code and would become objects once an event or a command
result needs them. They are listed so that later additions use the same
names.

| Type | Code | What it is |
|---|---|---|
| `Profile` | `profile::Profile` | An avatar's profile: `online`, `born`, `partner`, `about` |
| `GroupProfile` | `messages::Profile` | A group's profile: `charter`, `fee`, `open`, `members`, `founder` |
| `Seen` | `surroundings::Seen` | Another avatar in the region: `position`, `height`, `hidden` |
| `Sighting` | `surroundings::Sighting` | A prim as `scan` lists it: `distance`, `flags`, `parent`, `properties` |
| `Seat` | `session::Sat`, `session::Seat` | What the avatar sits on, with what it was asked to sit on. The `state` event carries the seat itself as the `Object` of `AvatarState.seat` |
| `Restriction` | `rlv::Rule`, `rlv::Who` | An RLV restriction and its holder |

## Open questions

Not designed, and said so where it comes up: further lists of the bot's
own. An action that writes a variable, with `this`, `parent` and
`$parent.params.NAME`, is built (`add-variable-writes-and-parent`), and
a counter and `count()` of a variable and of a list of values
(`add-counters-and-counts`); a field after a variable, a `Location` and
a `time` as the type of a variable, a counter for each avatar, and
variables that are saved wait. The casts that need no lookup are built
(`add-value-expressions`), and so are `into<Avatar>()` and
`into<Group>()`, lookups of the grid's directory (`add-avatar-directory`,
`add-group-directory`), with `$grid.groups`, and `into<Object>()`, a
lookup of the objects nearby (`add-object-lookups`); `into<Experience>()`,
a `time` and a `Location` as text, and `into()`
with its type left out wait, and so do a search of the directory that
gives a list, whether Second Life answers the search for groups as
OpenSim does, and, for the lazy values, a configured time limit (the
list of the objects nearby and the lookups of one of them have 30
seconds, `add-nearby-objects` and `add-object-lookups`, and every other
lookup 5), a lazy parameter, a list
the bot keeps as a value of its own, the friends that are online as a
list, and asking the grid for the avatar's groups again where the list
did not come. The count of a list the bot keeps, its elements and the
searches `find()` and `find_quick()` are built
(`add-list-values-and-find`); the length of a text waits, and so do a
search of a list inside a record and of a variable, `filter()` that
gives every element that matches, an element by its place, a search
that turns the event away where it finds nothing, and a kept list as an
argument of a command. `$nearby.objects` is built (`add-nearby-objects`),
and so are `by_name()`, `by_uuid()` and `lookup()` after it
(`add-object-lookups`); what other avatars wear as a list of its own or
a switch of `scan()`, and `placement` and
`distance` filled as an event is made wait. `is empty` on
a variable is
built (`replace-lists-with-variables`). A template, a text with values
in it, is built (`add-string-interpolation`); a value without braces
inside one, a method or a cast after one, and formats for a number or a
time wait. A zone as a value, a `time` and a
`localtime` written out and a moment as text wait too (see
`docs/events.md`, "The time of day"). `docs/events.md` lists what is
still open there.

Decided for text in lower case (`add-lower-method`):

- **A method, not an operator.** `lower()` gives a text in lower case,
  and the operators stay letter for letter: one method serves `==`,
  `!=`, `contains`, `starts`, `ends`, `in` and `not in`, a pause key and
  an action, where operators that disregard case would add a second form
  of each and leave the key and the action without it.
- **A written capital is refused at `enable`.** A literal against a side
  that ends with `lower()` could never match with a capital in it, so
  the check names the literal in lower case. It is made where every other
  error of a test's two sides is.
- **A list and a parameter are read as they are.** A `$` value on the
  right changes with the event or with `set`, and a list or a set with
  `add` at any time, so neither is checked; a parameter takes `lower()`
  itself, and a list tested against a text in lower case is kept so by
  the operator. `lower()` of a list of values waits.

Decided for the `moved` and `placement` events
(`add-moved-placement-events`):

- **Their UUIDs stay `uuid` values.** `object` of a `moved:sit`, `seat`
  of a `placement` and `sender` of a forced movement are compared with a
  UUID written out or with `$me.state.seat.uuid`. An `Object` made from
  a UUID alone would have an empty `name`, which reads as a name the
  simulator gave.
- **A `Location` is the whole place of a `tp`, and fits no other
  argument** (`add-tp-to-values`): `tp $ev.location`, with nothing after
  it, since a second region would have to win or lose silently. It is no
  text in a message, and it is not written out.

Decided for `float` (`add-me-state`):

- **A `float` is compared exactly**, with no margin, as the `state` event
  compares positions. `==` on a position rarely holds; a handler
  compares one with `<` and `>`. A margin is for a later change.
- **A `float` is a coordinate of a `tp`, and fits no other argument of a
  command** (`add-tp-to-values`): X, Y and Z of `tp X Y [Z]
  [REGION...]`, where the third argument is Z when it is a `float` and
  starts the region when it is a `string`. It is text in a message as
  `into<string>()` gives it (`add-value-expressions`). An `int` is no
  coordinate, as it is not compared with a `float`; `into<float>()` makes
  it one.
- **A `float` may be the type of the elements of a list or a set**
  (`replace-lists-with-variables`), though `in` over numbers compared
  exactly is of little use.
- **An `int` is not compared with a `float`**, as an `amount` is not with
  an `int`; `into<T>()` turns one into the other (`add-value-expressions`). A `float` is an `f32`, as the numbers of the simulator are,
  so that a written `0.1` and the simulator's `0.1` are equal.

Decided for `lazy<T>` (see "Lazy fields"):

- **`must()` ends the firing**, not the handler: the firing for that
  event is given up with a line in the operator log, as one that reads an
  absent field is, and the handler stays enabled.
- **A lazy field waits in a filter as everywhere.** A bare lazy field is
  `get()` in a test too, and all four methods may be called there. A
  handler's events are filtered in the order they came, each waiting for
  its lookups.
- **`ready()` is true only where the field is ready**: where `quick()`
  gives a value, and for `Sender.person`, a `lazy<Avatar?>`, also where
  the bot knows without asking that there is none (a group's object,
  `system`). A lookup leaves it as it was: false after one that failed,
  ran out of time, or answered that there is no value.
- **A field read without a method waits from then on.** A handler that
  reads `$ev.sender.display_name` today finds null where the bot does
  not know the name; with the conversion it is `get()`, and to keep what
  it does today it writes `quick()`.

- **A lookup has 5 seconds**, the time the message log gives a name
  (`msglog::NAME_WAIT`); after that it has failed, as it has when the
  grid answers with an error or there is no session.
- **A value is looked up once for an event.** What a lookup gave, or
  that it failed, holds for every later reading of that event, by any
  handler. A later event may find the value ready.

Decided for the lists the bot keeps (`add-lazy-kept-lists`, see "Lists
the bot keeps"):

- **Nothing is asked of the grid** for either list. The grid sends the
  avatar's groups after every login by itself, and the `group` commands
  have relied on that; asking again needs the avatar in a region. A list
  that does not come within the 5 seconds fails the lookup, and the next
  event finds it.
- **`ready()` is what was so as the event arrived**, as `$me` is: a test
  `$groups.ready() == false` holds for an event that came before the
  list, also where the filter is read after the list has come.
- **A list is still no value**: not on the left of a test, not in `is
  null`, a pause key or a command. `$friends.get()` gives nothing that can
  stand there; `count()` and `find()` of it do (`add-list-values-and-find`).

Decided: `Object.owner` and `Sender.person` are among the lazy fields.
A test on `$ev.sender.person`, those of the `perms` short form among
them, asks the simulator where the owner is not known yet; on a
`request` event, which waits for the owner before it fires, it is ready.
