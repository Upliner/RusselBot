## Context

`Handlers::read_tp` reads an action's `tp` when the action is set. It refuses a `$` value among the first two words, takes the leading written words as the place (`commands::parse_tp` checks them), and keeps the rest as the region: `Command::Tp { place: Vec<String>, region: Vec<Word> }`. `Handlers::check` asks at `enable` that every value of the region is a `string`. A firing joins the region's words, adds the avatar's height where no Z was written and a region is named, so that a region called `25` is not read as a height, and hands `Request::Tp(Vec<String>)` to the bot, which reads it with `parse_tp` as it reads the operator's.

The values that say where a place is:

- `Type::Location`, a record of `region`, `x`, `y` and `z`: `location` of a `placement` event and `to` of a `moved:tp`.
- `Type::Vector`, a record of `x`, `y` and `z`: `position` and `raw` of an `AvatarState`, which `$me.state` and, since `add-state-handlers`, `$ev.state` and `$ev.old` of a `state` event are.
- `float`: a field of either, or a parameter.

"What a state, a position and a float stand in" refuses all three as an argument of any command, and `docs/objects.md` records that as decided until a `tp` could take them.

The types of the values of an action are known when the handler is enabled, not when the action is set: `event`, `param add` and `action` are each refused for an enabled handler, and each may change what a word's type is while it is disabled.

## Goals / Non-Goals

**Goals:**

- `tp $ev.location`, `tp $ev.old.position $ev.old.region` and `tp $params.x $params.y 25 Home`.
- Every action that is accepted today is read as it was.
- No change to the `tp` command or to `Request::Tp`; in `russel-core` only `View::teleporting`, which says whether a teleport is under way (see "A `tp` waits for a teleport under way").

**Non-Goals:**

- A `Location` written out, as a parameter or in a list.
- An `AvatarState` as a place: a state is more than where the avatar is.
- An `int` as a coordinate. The language has no casts, and "A float in a test" refuses an `int` against a `float` for the same reason.
- A `Location`, a `Vector` or a `float` in any other argument, or as text.
- A place for the operator's `tp`, `persist` in an action, and a teleport to another avatar or an object.

## Decisions

### Three forms, picked by the first argument

| Form | First argument | Then |
|---|---|---|
| `tp LOCATION` | a `$` value of the type `Location` | nothing |
| `tp POSITION [REGION...]` | a `$` value of the type `Vector` | the region |
| `tp X Y [Z] [REGION...]` | written out, or a `$` value of the type `float` | Y, then Z or the region |

The user chose all three: the waiting list named the `Location` and the `float`, and the `Vector` is what a `state` event carries. Without it, going back to where the avatar was is four values in a row.

A `Location` takes no region after it: it has one, and a second would have to win or lose silently.

A `Vector` is all three coordinates. There is no form with a `Vector` and a height beside it.

### The third argument, by its type

In the third form the word after X and Y is the height or the start of the region. Today a number written out is the height and everything else the region, a value among it: `tp 128 128 $params.place` with `place` as `25` goes to the region named `25`. That stays, read by type instead of "a value is never a coordinate":

- a number written out: Z, as `parse_tp` reads it;
- a `$` value of the type `float`: Z;
- a `$` value of the type `string`, or a word that is no number: the region begins;
- a `$` value of any other type: refused by `enable`, naming `float` and `string`.

The value's content is never looked at: a `string` that holds `25` is a region, and a `float` is a height.

### When each check is made

`read_tp`, when the action is set, checks what it can know then:

- no argument at all is refused as today;
- with the first argument written out, the form is the third: X is checked as a coordinate, Y too where it is written out, and one written argument alone is refused as today (`tp 128`). `tp north 128` keeps its error and its moment.
- with a `$` value first, nothing more is checked.

`Handlers::check`, at `enable`, works out the form from the types and refuses what makes none:

```
`$ev.sender` is an `Avatar`, and a place is asked for there: a `tp` starts with a `Location`, a `Vector`, or X and Y as numbers or `float` values
a `Location` is the whole place of a `tp`: nothing follows `$ev.location`
`$params.x` is an `int`, and a `float` is asked for there
`$params.place` is an `int`, and a `float`, the height, or a `string`, the region, is asked for there
```

A written Y after a value for X (`tp $params.x north`), and a single `float` (`tp $params.x`), get the `tp` command's own errors, from `parse_tp` over the written words with a number in the place of each value. The region's values are asked to be `string`s with `Handlers::fits`, as today.

One function gives the form: `Handlers::tp_place(words, ty) -> Result<Place, String>`, with `Place` as `Location(Word)`, `Position { at, region }` or `Coordinates { x, y, z, region }`. `check` calls it for its errors, and a firing calls it again with the same event and parameters, which cannot have changed while the handler was enabled. Nothing is stored at `enable`.

The cost is that `handler club action tp $params.x 128`, refused today when the action is set, is accepted there and judged by `enable`. That is where every other type error of an action is judged.

### `Command::Tp` keeps the words

`Command::Tp(Vec<Word>)`: the words as written, shown back by `handler NAME show` as they were. `Command::words` gives all of them, so that a lazy value among them is looked up before the command, as for any command. No value of the three types is lazy today.

### What a firing hands the bot

A firing reads the words and makes the `Vec<String>` of `Request::Tp`:

- `Location`: `x`, `y`, `z`, then `region`.
- `Position`: `x`, `y`, `z`, then the region's words joined, where there are any.
- `Coordinates`: as today, each value in its place; without Z and with a region, the avatar's height is put in, as today.

A number is written with `f32::to_string`, which `parse_tp` reads back as the same `f32`; the height of the avatar is written that way already. With Z always present in the first two forms, a region whose name reads like a number is never taken for a height.

An absent value gives the firing up through `give_up` with the line every absent value has: `$ev.location` while nothing is held, `$ev.old.position` in the event of a login or on a seat the simulator has not placed.

The command answers for the numbers. `parse_tp` refuses a negative coordinate and one that is no finite number, so a position below the ground fails the action with the command's error and the usual line. The handlers do not check the numbers themselves: there would then be two places that say what a coordinate may be.

The line of a refused or failed command names the place as it was handed over, `tp 100 120 25 Target`, as it does today for a region from a value.

### A `tp` waits for a teleport under way

The rig (task 3.2) showed `keep` refused: `handler keep: tp 128 128 25 Target refused: the avatar is not connected to a region`. The `placement` event of the operator's `tp` fires as that teleport begins, and a `tp` handed to the bot while the avatar is between regions is refused. On a session that is still in a region it would instead supersede the teleport under way, as the stand-in for the grid showed. With `sleep 12s` before the `tp` the same handler brought the avatar back, so the timing is the whole cause.

A firing that comes to a `tp` while a teleport is under way waits until that teleport has ended, arrived or failed, and then hands its `tp` to the bot. A teleport is under way while the bot's slot for one is taken: by the operator's `tp`, a `tplm`, an accepted offer, RLV, or a handler's own spawned `tp`. The bot ends it on the arrival, on a failure, after 60 seconds without an answer, and with the session, so the wait has an end. The handlers read it through a new method of the view, `View::teleporting`; `Request::Tp`, `parse_tp` and the `tp` command are not changed.

The place is read once the wait is over, so a `tp` without Z and with a region takes the height the avatar has in the region it arrived in. The wait writes no line and holds back no event: the events of the teleport it waits for are the operator's, or another handler's, and are handed on as they would be.

Only `tp` waits. `tplm`, `sit`, `stand`, `home` and `requesttp` are handed over as before; the same wait for them is a later change.

### Everything else about the three types stays

`AvatarState` stays refused as an argument everywhere, `tp $ev.old` among it, with the error that names the type. A `Location` and a `Vector` are refused in every argument but the first of a `tp`, a `float` in every argument but a coordinate of one: the checks of the other commands are not touched, and `fits` goes on refusing them there. None of them is text: `im "Rig Owner" $ev.location` stays refused.

A handler for `moved` is refused `tp` whatever its place, by the check that is there.

## Risks / Trade-offs

- **`raw` is a `Vector` too.** `tp $me.state.raw` on a seat goes to the place relative to the seat, read as a place in the region. → The README says that `position` is the place in the region and `raw` is not.
- **A `Location`'s region is the name as the command or the config wrote it.** The grid finds a region without regard to case, so the teleport goes where it should.
- **A handler that goes back to the old state can chase itself.** `tp $ev.old.position $ev.old.region` with the test `$ev.state.region != $ev.old.region` acts on its own teleport, since that changes the region again. → The spec's example tests the state against a written region, and the README says so; the pace and the rate limit of a handler for `state` bound the rest.
- **An error moves from `action` to `enable`.** → Said in the proposal; a startup script that enables its handlers still stops at the same handler.
- **The position of a `state` event can be one the simulator would not take.** Below the ground, or outside the region while the avatar crosses. → The command refuses what it refuses for the operator, and the action fails with a line.

## Migration Plan

None. No action that is accepted today is read differently.

## Open Questions

- Whether `tplm`, `sit`, `stand`, `home` and `requesttp` of an action should wait for a teleport under way too.

- Whether an `int` should fit a coordinate after all. It is refused here, as an `int` against a `float` is in a test.
