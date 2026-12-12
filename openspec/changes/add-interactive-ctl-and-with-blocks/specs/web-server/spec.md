# Spec Delta

## MODIFIED Requirements

### Requirement: Commands from the page
A command the page sends, as a command name and its arguments, SHALL be carried out as the control socket carries out the same command (see `control-socket` and the capabilities its commands belong to), with the same answers and the same effects, but as a command of the interface `web` (see `payments`, "Interfaces that may pay"): `payments.perms` says for `web` on its own whether `pay`, `prices` and `payees` are carried out and whether `status` has its money lines. This holds for a console line as well. The command SHALL be answered to the page with the command's answer: success with its text, if it has one, or an error with its text.

#### Scenario: Status
- **WHEN** the page sends `status`
- **THEN** it gets the text `rslbot ctl status` prints, with the `balance` and `limit` lines when `payments.perms` has `web` and without them when it does not

#### Scenario: Command refused
- **WHEN** the page sends `sit ground` while the bot is between logins
- **THEN** it gets the error the control socket would give

#### Scenario: Argument with spaces and quotes
- **WHEN** the page sends `tp` with the arguments `128`, `128`, `25` and `Joe's "Blue" Lagoon`
- **THEN** the bot teleports the avatar to the region of exactly that name

#### Scenario: Quit
- **WHEN** the page sends `quit`
- **THEN** it gets an error that names `shutdown`, and the bot keeps running

#### Scenario: Shutdown
- **WHEN** the page sends `shutdown`
- **THEN** it gets the success answer, and the bot logs out and exits

#### Scenario: Paying from the console
- **WHEN** `payments.perms` is `["ctl"]` and the console line is `pay 10 avatar "Jane Doe"`
- **THEN** the answer is an error saying that payments are not enabled for `web`, and nothing is paid

### Requirement: Console lines
A console line the page sends SHALL be read as one command line and carried out as the control contact of the XMPP gateway carries out the same line (see `xmpp-gateway`, "Control contact"): split into the command name and its arguments at spaces, tabs and line feeds, with a part between double quotes as one argument and `\"` and `\\` inside it, and an argument that starts with `${` read up to its closing `}` and kept as it is written; with a comment ended as a startup script ends it (see `startup-script`, "Arguments of a command"); with the dots of a with block expanded (see `with-blocks`); and `help` answered with the list of commands. A console line that holds nothing but a comment SHALL be carried out as nothing and answered with nothing. The answer SHALL be the command's answer as "Commands from the page" gives it.

#### Scenario: Name with a space
- **WHEN** the console line is `im "Jane Doe" see you later`
- **THEN** Jane Doe receives the IM `see you later` and the answer names Jane Doe

#### Scenario: A comment
- **WHEN** the console line is `say hello # to everyone`
- **THEN** the avatar says `hello`

#### Scenario: A value in braces
- **WHEN** the console line is `handler morning filter add ${ev.time.zone( "UTC" ).hour} == 8`
- **THEN** `morning` has the test `$ev.time.zone(UTC).hour == 8`, and the answer is the one `rslbot ctl` prints for the same command

