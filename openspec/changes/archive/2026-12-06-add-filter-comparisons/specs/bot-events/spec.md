# Spec Delta

## ADDED Requirements

### Requirement: Order of values
A value of the type `int`, `amount`, `duration` or `time` SHALL have an order: of two numbers the lesser is the smaller, of two spans the shorter, and of two moments the earlier. Two values SHALL be put in order only when they have one type. No other type SHALL have an order: not a `string`, a `bool`, a `uuid` or an enum, nor an `Avatar`, an `Object`, a `Group` or an `Experience`.

#### Scenario: Amounts
- **WHEN** a handler for `request:group` has the filter test `$ev.fee > 100` and Jane Doe invites the avatar into a group that costs L$250 to join
- **THEN** the test holds, and it does not hold for an invitation into a group that costs L$100

#### Scenario: Spans
- **WHEN** a handler has the parameter `wait` of the type `duration` with the value `90s` and the filter test `$params.wait < 2m`
- **THEN** the test holds, and with the value `2m` it does not

#### Scenario: Moments
- **WHEN** a handler for `im` has the filter test `$ev.sent_at < $ev.time` and the grid hands the avatar a message that was stored an hour before
- **THEN** the test holds

#### Scenario: A type without an order
- **WHEN** a handler for `im` has the filter test `$ev.text < b` and is enabled
- **THEN** `enable` is answered with an error naming `string`
