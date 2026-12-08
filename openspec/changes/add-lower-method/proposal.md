## Why

Every test on text compares letter for letter. A handler for `$ev.text starts "!help"` does not act on `!Help`, and a test of one region's name against another fails where the two differ in capitals only: the name a command or the config wrote and the name the simulator gives, which `add-me-state` and `add-moved-placement-events` both had to warn about. `docs/events.md` lists text compared without regard to case as waiting, and says nothing of how it is written.

## What Changes

- **`lower()` is a method of a text**: written after a value of the type `string`, it gives that text with every letter in lower case. `$ev.text.lower() starts "!help"` holds for `!HELP me`.
- **It stands wherever a value may**: on either side of a test, in a pause key and in a command of an action. So one method serves `==`, `!=`, `contains`, `starts`, `ends`, `in` and `not in`, and two values are compared as `$ev.to.region.lower() == $me.state.region.lower()`.
- **It follows a field, a method of a lazy field, or a parameter**: `$ev.text.lower()`, `$ev.sender.display_name.quick().lower()`, `$params.word.lower()`. After a lazy field with no method it reads the field as `get()` does. Nothing follows `lower()`.
- **A word written out against a text in lower case has to be in lower case**: `$ev.text.lower() contains Help` could never hold, so `enable` refuses it and names `help`.
- **A value and a list are read as they are**: `$ev.text.lower() == $params.word` and `$ev.text.lower() in words` compare with what the parameter and the list hold. A parameter takes `lower()` itself; a list that is read this way is kept in lower case by the operator.
- **`lower()` after anything but a `string` is refused by `enable`**: an `Avatar`, a number, a list of values, a parameter of the type `any`.

Nothing a handler does today changes: a name before `()` other than the four methods of a lazy field was refused before.

Not in this change: patterns; `upper()` or any other method of a text; `lower()` of a list of values, such as `$ev.buttons.lower()`; a check of what a list or a parameter holds against a text in lower case; text compared without regard to accents or width; the lists `$friends` and `$groups`, and an avatar written by name, which are compared as before.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `event-handlers`: the method `lower()` of a text, where it may stand, how it reads a lazy field, and a written word against a text in lower case.

## Impact

- `crates/russel-core/src/events.rs`: `lower()` beside the methods of a lazy value in the typing of a path (`walk_to`) and in its reading (`Value::read`), and the list of methods an error names.
- `crates/russel-handlers/src/scripted.rs`: `lower()` as a step of a path in `Word::read`, `$params.NAME.lower()`, and the check of a written right side in `check_sides`.
- `README.md` ("Event handlers": "Values", "Lazy fields", "Tests on text", "Membership tests", "Pauses"), `docs/events.md`, `docs/objects.md`, `docs/test-rig.md`.
- `bot-events` is untouched: equality stays letter for letter, and `lower()` is a way to write a value, not a type or an operator.
- The short forms are untouched: neither `autoreply` nor the handlers of `perms autoaccept` test a text.
