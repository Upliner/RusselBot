## MODIFIED Requirements

### Requirement: Arguments of a command
Each command SHALL be split into its name and arguments at spaces and tabs. A part between double quotes SHALL be one argument and keep its spaces and line ends; inside it `\"` SHALL stand for a double quote and `\\` for a backslash. An argument that starts with `${` SHALL go on to the first `}` after it that is not between double quotes, and to the next space or tab after that, and SHALL be kept as it is written: with its spaces and tabs, its double quotes and its backslashes. An argument that starts with `$"` SHALL go on to the double quote that closes it, with `\"` and `\\` inside as in any part between double quotes, and to the next space or tab after that, and SHALL be kept as it is written likewise. A `${` with no such `}` after it in the command, one between double quotes and one that does not start an argument SHALL be text as any other. The arguments SHALL then be passed on as `rslbot ctl` passes on its own, so that the words of a message are joined with single spaces.

#### Scenario: Name of two words
- **WHEN** the script has the line `perms autoaccept tp "Jane Doe"`
- **THEN** the rule for `tp` holds the one entry `Jane Doe`

#### Scenario: Words of a message
- **WHEN** the script has the line `autoreply message back in  an hour`
- **THEN** the autoreply text is `back in an hour`

#### Scenario: Quote inside an argument
- **WHEN** the script has the line `say "she said \"hi\" and left"`
- **THEN** the avatar says `she said "hi" and left` in local chat

#### Scenario: A value in braces
- **WHEN** the script has the line `handler morning filter add ${ev.time.zone( "UTC" ).hour} == 8`
- **THEN** the command has the five arguments `morning`, `filter`, `add`, `${ev.time.zone( "UTC" ).hour}` and `==` before the `8`, and the test is added

#### Scenario: A brace between quotes in braces
- **WHEN** the script has the line `say ${a "}" b} c`
- **THEN** the command has the two arguments `${a "}" b}` and `c`

#### Scenario: Braces that are not closed
- **WHEN** the script has the line `say the price is ${5 or so`
- **THEN** the avatar says `the price is ${5 or so` in local chat, as before

#### Scenario: Braces in the middle of a word and between quotes
- **WHEN** the script has the lines `say a${b  c}` and `say "${b  c}"`
- **THEN** the first says `a${b c}` and the second `${b  c}`, as before

#### Scenario: Braces in the action of a handler
- **WHEN** the action of `thanks` is set to a script of the one line `say Received ${ev.amount.into<string>()}`
- **THEN** the action has the one command `say` with the words `Received` and `$ev.amount.into<string>()`

#### Scenario: A template
- **WHEN** the script has the line `handler greet action im $ev.sender $"Hello,  ${ev.sender.name}!" now`
- **THEN** the command has the arguments `$"Hello,  ${ev.sender.name}!"`, with its quotes and its two blanks, and `now` after `$ev.sender`

#### Scenario: A quote in a template
- **WHEN** the script has the line `say $"she said \"hi\" and left" twice`
- **THEN** the command has the two arguments `$"she said \"hi\" and left"`, with its backslashes, and `twice`

#### Scenario: A dollar and a quote in the middle of a word
- **WHEN** the script has the line `say a$"b  c"`
- **THEN** the avatar says `a$b  c`, as before

#### Scenario: A template that is not closed
- **WHEN** the script has the line `say $"Hello` and no double quote after it
- **THEN** the script is refused as one that ends inside double quotes is
