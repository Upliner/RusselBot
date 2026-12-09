# Spec Delta

## MODIFIED Requirements

### Requirement: Console lines
A console line the page sends SHALL be read as one command line and carried out as the control contact of the XMPP gateway carries out the same line (see `xmpp-gateway`, "Control contact"): split into the command name and its arguments at spaces, tabs and line feeds, with a part between double quotes as one argument and `\"` and `\\` inside it, and an argument that starts with `${` read up to its closing `}` and kept as it is written; and `help` answered with the list of commands. The answer SHALL be the command's answer as "Commands from the page" gives it.

#### Scenario: Name with a space
- **WHEN** the console line is `im "Jane Doe" see you later`
- **THEN** Jane Doe receives the IM `see you later` and the answer names Jane Doe

#### Scenario: A value in braces
- **WHEN** the console line is `handler morning filter add ${ev.time.zone( "UTC" ).hour} == 8`
- **THEN** `morning` has the test `$ev.time.zone(UTC).hour == 8`, and the answer is the one `rslbot ctl` prints for the same command
