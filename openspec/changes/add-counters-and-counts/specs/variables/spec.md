## ADDED Requirements

### Requirement: Counting on a number
On a variable of the type `int`, `float` or `amount` that has a value, `add VALUE` SHALL add VALUE, read as the variable's type, to that value, and `remove VALUE` SHALL take it away. The answer SHALL give the new value, as the answer of `set` does. One VALUE SHALL be given: several, and one that does not read as the type, SHALL be an error that changes nothing. On such a variable that has no value both forms SHALL be an error naming `set`.

#### Scenario: Counted up
- **WHEN** the global `seen` of the type `int` has the value `4` and `rslbot ctl global seen add 1` is run
- **THEN** the value is `5`, and the answer is `global seen = 5`

#### Scenario: Counted down
- **WHEN** the parameter `left` of `greet`, an `int`, has the value `3` and `rslbot ctl handler greet param left remove 2` is run
- **THEN** the value is `1`, and the answer is `handler greet param left = 1`

#### Scenario: Below nothing
- **WHEN** the global `seen` has the value `3` and `rslbot ctl global seen remove 10` is run
- **THEN** the value is `-7`, which an `int` holds

#### Scenario: A step written with a minus
- **WHEN** the global `seen` has the value `3` and `rslbot ctl global seen add -1` is run
- **THEN** the value is `2`

#### Scenario: A sum of money
- **WHEN** the global `tips` of the type `amount` has the value L$100 and `rslbot ctl global tips add 250` is run
- **THEN** the value is L$350

#### Scenario: A number with a fraction
- **WHEN** the global `level` of the type `float` has the value `1.5` and `rslbot ctl global level add 0.25` is run
- **THEN** the value is `1.75`

#### Scenario: Never set
- **WHEN** `global seen type int` was run and nothing else, and `rslbot ctl global seen add 1` is run
- **THEN** the command exits with status 1 with a text that names `global seen set`, and the variable still has no value

#### Scenario: Two steps at once
- **WHEN** `rslbot ctl global seen add 1 2` is run
- **THEN** the command exits with status 1 with a text saying that an `int` is counted on by one value, and the value is unchanged

#### Scenario: A step that is no number
- **WHEN** `rslbot ctl global seen add one` is run
- **THEN** the command exits with status 1 with a text that names `one` and `int`

#### Scenario: A step of another type
- **WHEN** `rslbot ctl global seen add 0.5` is run on the global `seen` of the type `int`
- **THEN** the command exits with status 1 with a text that names `0.5` and `int`

### Requirement: A result the type cannot hold
`add` and `remove` on a number SHALL be answered with an error naming the variable and its type, and SHALL leave the value as it was, where the result is one the type does not hold: an `amount` below nothing or above the largest amount, an `int` beyond the largest or the smallest whole number an `int` holds, and a `float` that is no finite number.

#### Scenario: More than there is
- **WHEN** the global `tips` of the type `amount` has the value L$100 and `rslbot ctl global tips remove 250` is run
- **THEN** the command exits with status 1 with a text that names `tips` and `amount`, and the value is still L$100

#### Scenario: Down to nothing
- **WHEN** the global `tips` has the value L$100 and `rslbot ctl global tips remove 100` is run
- **THEN** the value is L$0

#### Scenario: Past the largest whole number
- **WHEN** the global `seen` of the type `int` has the value `9223372036854775807` and `rslbot ctl global seen add 1` is run
- **THEN** the command exits with status 1 with a text that names `seen` and `int`, and the value is unchanged

#### Scenario: A negative amount as a step
- **WHEN** `rslbot ctl global tips add -5` is run
- **THEN** the command exits with status 1 with a text that names `-5` and `amount`, as `set -5` does

## MODIFIED Requirements

### Requirement: Adding values
On a list or a set, `add VALUE...` SHALL read every VALUE as one value of T. A list SHALL take every one of them at its end, in the order given, and a set those it does not hold yet. When one VALUE does not read as T, the command SHALL be answered with an error naming it and the type, and SHALL add nothing. The answer SHALL say how many values were added and how many the variable holds. On a variable of the type `int`, `float` or `amount`, `add` SHALL count (see "Counting on a number"). On any other variable `add` SHALL be an error that names `set` and says that `add` is for a list, a set and a number.

#### Scenario: Two avatars
- **WHEN** `rslbot ctl global trusted add "Jane Doe" 11111111-2222-3333-4444-555555555555` is run on the empty global `trusted` of the type `set<Avatar>`
- **THEN** the set holds the avatar named Jane Doe and the avatar of that UUID, and the answer says that 2 were added

#### Scenario: A value that does not read
- **WHEN** `rslbot ctl global harmless add anim dance` is run on the global `harmless` of the type `set<RequestKind>`
- **THEN** the command exits with status 1 with a text that names `dance` and `RequestKind`, and `anim` is not added either

#### Scenario: Held by a set already
- **WHEN** `rslbot ctl global harmless add anim` is run and the set holds `anim` already
- **THEN** the set holds `anim` once, and the answer says that nothing was added

#### Scenario: Held by a list already
- **WHEN** `rslbot ctl global words add yes` is run and the global `words` of the type `list<string>` holds `yes` already
- **THEN** the list holds `yes` twice, and the answer says that 1 was added

#### Scenario: Added to a text
- **WHEN** `rslbot ctl global greeting add Hello` is run on the global `greeting` of the type `string`
- **THEN** the command exits with status 1 with a text that names `global greeting set`

#### Scenario: Added to a truth value
- **WHEN** `rslbot ctl global open add true` is run on the global `open` of the type `bool`
- **THEN** the command exits with status 1 with a text that names `global open set` and says that `add` is for a list, a set and a number

### Requirement: Removing values and clearing
On a list or a set, `remove VALUE...` SHALL read every VALUE as `add` does and take out every element written the same, from a list each time it holds it. It SHALL answer with how many it took out, and a VALUE that is not held SHALL NOT be an error. `clear` SHALL take out every element and keep the variable and its type. On a variable of the type `int`, `float` or `amount`, `remove` SHALL count (see "Counting on a number"). `clear` on such a variable, and both forms on any other variable that is neither a list nor a set, SHALL be an error naming `set` and `delete`.

#### Scenario: Removed by name
- **WHEN** the global `trusted` holds the avatar named Jane Doe and `rslbot ctl global trusted remove jane.doe` is run
- **THEN** the set is empty and the answer says that 1 was removed

#### Scenario: Not held
- **WHEN** `rslbot ctl global trusted remove "John Roe"` is run and the set does not hold him
- **THEN** the command exits with status 0 and says that nothing was removed

#### Scenario: Every time a list holds it
- **WHEN** the global `words` of the type `list<string>` holds `yes`, `no` and `yes`, and `rslbot ctl global words remove yes` is run
- **THEN** the list holds `no`, and the answer says that 2 were removed

#### Scenario: Cleared
- **WHEN** `rslbot ctl global trusted clear` is run on the global of the type `set<Avatar>` with two elements
- **THEN** the set is empty and its type is still `set<Avatar>`

#### Scenario: A text cleared
- **WHEN** `rslbot ctl global greeting clear` is run on the global `greeting` of the type `string`
- **THEN** the command exits with status 1 with a text that names `global greeting set` and `global greeting delete`, and the value is unchanged

#### Scenario: A number cleared
- **WHEN** `rslbot ctl global seen clear` is run on the global `seen` of the type `int` with the value `5`
- **THEN** the command exits with status 1 with a text that names `global seen set` and `global seen delete`, and the value is still `5`

#### Scenario: Taken out of a text
- **WHEN** `rslbot ctl global greeting remove Hello` is run on the global `greeting` of the type `string`
- **THEN** the command exits with status 1 with a text that names `global greeting set`, and says that `remove` is for a list, a set and a number
