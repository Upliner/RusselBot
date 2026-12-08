//! Money: the `money` events as the handlers read them, `TransactionKind`,
//! `party` and `object`, and that `prices` and `payees` are no commands
//! of an action.

use super::*;
use russel_core::txlog::{Kind, Transaction};

/// A rig with the enabled handler `name` for `event`, with the filter
/// tests `tests`, whose action sends Jane `$ev.type`.
fn telling(name: &str, event: &str, tests: &[&str]) -> Rig {
    let mut rig = Rig::new();
    rig.ok(&format!("{name} event {event}"));
    for test in tests {
        rig.ok(&format!("{name} filter add {test}"));
    }
    rig.ok(&format!("{name} action im jane.doe $ev.type"));
    rig.ok(&format!("{name} enable"));
    rig
}

/// What the handlers sent since the last look, as `(handler, text)`.
fn told(handler: &str, text: &str) -> (String, String) {
    pair(handler, text)
}

/// John Roe, who is no friend, pays the avatar `amount`.
fn paid_by_john(amount: u64) -> Transaction {
    Transaction {
        party: Some(john()),
        text: format!("John Roe paid you L${amount}"),
        ..paid_by_jane(amount)
    }
}

// -------------------------------------------------------------- the events

#[test]
fn money_is_for_the_handler_command() {
    // Scenario "Money is for the handler command" of "Event names".
    let mut rig = Rig::new();
    assert_eq!(rig.ok("x event money:received"), "handler x: made, disabled, for money:received");
    assert_eq!(rig.ok("y event money"), "handler y: made, disabled, for money");
    rig.set(&[
        "x action im jane.doe $ev.type",
        "x enable",
        "y action im jane.doe $ev.type",
        "y enable",
    ]);
    // `x` is handed what the avatar is paid only, and `y` every
    // transaction.
    rig.fire(&money_of(&paid_by_jane(50)));
    assert_eq!(rig.sent(), [told("x", "money:received"), told("y", "money:received")]);
    for kind in [Kind::Paid, Kind::Failed, Kind::Unconfirmed, Kind::Spent] {
        rig.fire(&money_of(&paid_to_jane(kind, 25)));
        assert_eq!(rig.sent(), [told("y", &format!("money:{}", kind.name()))]);
    }
    // Every name of the family is one.
    for (handler, name) in [
        ("s", "money:spent"),
        ("p", "money:paid"),
        ("f", "money:failed"),
        ("u", "money:unconfirmed"),
    ] {
        assert_eq!(
            rig.ok(&format!("{handler} event {name}")),
            format!("handler {handler}: made, disabled, for {name}")
        );
    }
    // A kind the log does not have is no event.
    assert!(rig.err("r event money:refunded").contains("`money:refunded` is no event"));
}

#[test]
fn a_name_that_is_no_event_lists_the_money_events_too() {
    // Scenario "Not an event yet" of "Event names", as it is now.
    let mut rig = Rig::new();
    let reason = rig.err("x event session:logout");
    assert!(reason.starts_with("`session:logout` is no event; the events are "), "{reason}");
    for name in [
        "`money`",
        "`money:received`",
        "`money:spent`",
        "`money:paid`",
        "`money:failed`",
        "`money:unconfirmed`",
    ] {
        assert!(reason.contains(name), "{name}: {reason}");
    }
}

// -------------------------------------------------- what an event carries

#[test]
fn a_kind_of_transaction_is_a_name_of_the_enum() {
    // Scenario "A kind of transaction" of "Enum types".
    let mut rig = telling("got", "money", &["$ev.kind == received"]);
    rig.fire(&money_of(&paid_by_jane(50)));
    assert_eq!(rig.sent(), [told("got", "money:received")]);
    rig.fire(&money_of(&paid_to_jane(Kind::Paid, 25)));
    assert_eq!(rig.sent(), []);
    rig.set(&[
        "back event money",
        "back filter add $ev.kind == refunded",
        "back action im jane.doe x",
    ]);
    let reason = rig.err("back enable");
    assert!(reason.contains("`refunded`") && reason.contains("`TransactionKind`"), "{reason}");
    // The kinds have no order.
    rig.set(&[
        "order event money",
        "order filter add $ev.kind > paid",
        "order action im jane.doe x",
    ]);
    assert!(rig.err("order enable").contains("`TransactionKind`"));
}

#[test]
fn a_test_on_an_absent_balance_does_not_hold() {
    // Scenario "No balance" of "What a money event carries".
    let mut rig = telling("low", "money", &["$ev.balance < 100"]);
    rig.fire(&money_of(&paid_to_jane(Kind::Unconfirmed, 25)));
    assert_eq!(rig.sent(), []);
    let low = Transaction {
        balance: Some(50),
        ..paid_to_jane(Kind::Paid, 25)
    };
    rig.fire(&money_of(&low));
    assert_eq!(rig.sent(), [told("low", "money:paid")]);
}

#[test]
fn an_amount_is_compared_with_an_amount() {
    // Scenario "A sum to compare" of "What a money event carries".
    let mut rig = telling("big", "money:received", &["$ev.amount >= 100"]);
    rig.fire(&money_of(&paid_by_jane(50)));
    rig.fire(&money_of(&paid_by_jane(100)));
    assert_eq!(rig.sent(), [told("big", "money:received")]);
    // And with a parameter of the type `amount`.
    rig.set(&[
        "param event money:received",
        "param param least type amount",
        "param param least set 75",
        "param filter add $ev.amount > $params.least",
        "param action im jane.doe $ev.type",
        "param enable",
        "big disable",
    ]);
    rig.fire(&money_of(&paid_by_jane(50)));
    rig.fire(&money_of(&paid_by_jane(80)));
    assert_eq!(rig.sent(), [told("param", "money:received")]);
    // An amount is no text for a message.
    rig.set(&["sum event money:received", "sum action im jane.doe $ev.amount"]);
    let reason = rig.err("sum enable");
    assert!(reason.contains("`$ev.amount` is an `amount`"), "{reason}");
}

#[test]
fn the_kind_tells_the_events_of_the_family_apart() {
    // Scenario "The kind in a family" of "What a money event carries".
    let mut rig = telling("ok", "money", &["$ev.kind != failed"]);
    rig.fire(&money_of(&paid_by_jane(50)));
    rig.fire(&money_of(&paid_to_jane(Kind::Failed, 25)));
    assert_eq!(rig.sent(), [told("ok", "money:received")]);
}

#[test]
fn a_groups_fee_is_told_by_its_number() {
    // Scenario "A group's fee by its number" of "What a money event
    // carries".
    let mut rig = telling("fees", "money:paid", &["$ev.code == 1004"]);
    rig.fire(&money_of(&fee_to_builders(Kind::Paid)));
    rig.fire(&money_of(&paid_to_jane(Kind::Paid, 25)));
    assert_eq!(rig.sent(), [told("fees", "money:paid")]);
}

#[test]
fn the_text_of_the_record_goes_into_an_action() {
    // What the README's handler that tells the operator's account of
    // every payment does.
    let mut rig = Rig::new();
    rig.set(&["log event money", "log action im jane.doe $ev.text", "log enable"]);
    let described = Transaction {
        text: "Jane Doe paid you L$5: for the hat".to_string(),
        ..paid_by_jane(5)
    };
    rig.fire(&money_of(&described));
    rig.fire(&money_of(&paid_to_jane(Kind::Unconfirmed, 25)));
    assert_eq!(
        rig.sent(),
        [
            told("log", "Jane Doe paid you L$5: for the hat"),
            told("log", "You paid Jane Doe L$25.")
        ]
    );
}

// ----------------------------------------------------- the other party

#[test]
fn a_friends_payment_is_told_from_another() {
    // Scenario "A friend's payment" of "The other party of a transaction".
    let mut rig = telling("friends", "money:received", &["$ev.party in $friends"]);
    rig.sight.friends = Some(vec![jane()]);
    rig.fire(&money_of(&paid_by_jane(10)));
    rig.fire(&money_of(&paid_by_john(10)));
    assert_eq!(rig.sent(), [told("friends", "money:received")]);
    // A group is none of the friends, and a record that names nobody
    // is in no list.
    rig.fire(&money_of(&fee_to_builders(Kind::Paid)));
    let nobody = Transaction {
        party: None,
        ..paid_by_jane(10)
    };
    rig.fire(&money_of(&nobody));
    assert_eq!(rig.sent(), []);
}

#[test]
fn the_party_is_narrowed_by_a_members_name() {
    let mut rig = Rig::new();
    rig.set(&[
        "avatars event money",
        "avatars filter add $ev.party.kind == avatar",
        "avatars action im $ev.party.Avatar thanks",
        "avatars enable",
    ]);
    rig.fire(&money_of(&paid_by_jane(10)));
    rig.fire(&money_of(&fee_to_builders(Kind::Paid)));
    assert_eq!(rig.sent(), [told("avatars", "thanks")]);
    assert_eq!(rig.log(), ["handler avatars: acting on money:received"]);
    // A group is a member too, and a pause key can be one.
    rig.set(&[
        "groups event money:paid",
        "groups pause key $ev.party.Group",
        "groups pause period 1h",
        "groups action im jane.doe $ev.type",
        "groups enable",
        "avatars disable",
    ]);
    rig.fire(&money_of(&fee_to_builders(Kind::Paid)));
    rig.fire(&money_of(&fee_to_builders(Kind::Paid)));
    assert_eq!(rig.sent(), [told("groups", "money:paid")]);
    // A payment to an avatar has no group to key by.
    rig.fire(&money_of(&paid_to_jane(Kind::Paid, 25)));
    assert_eq!(rig.sent(), []);
}

#[test]
fn the_party_is_no_avatar_by_itself() {
    // Scenario "No avatar by itself" of "The other party of a transaction".
    let mut rig = Rig::new();
    rig.set(&["tips event money:received", "tips action im $ev.party \"Thank you!\""]);
    let reason = rig.err("tips enable");
    assert!(reason.contains("`Avatar | Group`") && reason.contains("`Avatar`"), "{reason}");
    // Nor a pause key by itself.
    rig.set(&["tips action im $ev.party.Avatar \"Thank you!\"", "tips pause key $ev.party"]);
    assert!(rig.err("tips enable").contains("`Avatar | Group`"));
}

#[test]
fn a_groups_payment_gives_up_a_firing_that_wants_an_avatar() {
    // The firing of "Paid by a group", as the handlers give it up.
    let mut rig = Rig::new();
    rig.set(&[
        "tips event money:received",
        "tips action im $ev.party.Avatar \"Thank you!\"",
        "tips enable",
    ]);
    let from_builders = Transaction {
        party: Some(russel_core::grouplog::testing::builders()),
        party_group: true,
        ..paid_by_jane(10)
    };
    rig.fire(&money_of(&from_builders));
    assert_eq!(rig.sent(), []);
    assert_eq!(
        rig.log(),
        [
            "handler tips: acting on money:received",
            "handler tips: gave up on money:received: `$ev.party.Avatar` is absent"
        ]
    );
    rig.fire(&money_of(&paid_by_jane(10)));
    assert_eq!(rig.sent(), [told("tips", "Thank you!")]);
}

// ---------------------------------------------------- the object paid

#[test]
fn only_payments_to_objects_have_one() {
    // Scenario "Only payments to objects" of "The object of a payment".
    let mut rig = telling("hats", "money", &["$ev.object.name starts Hat"]);
    rig.fire(&money_of(&paid_to_vendor(100)));
    rig.fire(&money_of(&paid_to_jane(Kind::Paid, 25)));
    rig.fire(&money_of(&paid_by_jane(10)));
    assert_eq!(rig.sent(), [told("hats", "money:paid")]);
    // Its owner is the party.
    rig.set(&[
        "owner event money:paid",
        "owner filter add $ev.object.owner.Avatar == jane.doe",
        "owner action im jane.doe $ev.object.name",
        "owner enable",
        "hats disable",
    ]);
    rig.fire(&money_of(&paid_to_vendor(100)));
    assert_eq!(rig.sent(), [told("owner", "Hat Vendor")]);
}

// ------------------------------------------------------- an action pays

#[test]
fn an_action_may_pay_but_not_ask_for_prices() {
    // Scenario "Money back" of "An accepted invitation pays no fee" in
    // `event-handlers`, and "Prices are not for an action" with `payees`.
    let mut rig = Rig::new();
    rig.ok("refund event money:received");
    for action in ["pay $ev.amount avatar $ev.party.Avatar", "try pay 10 avatar jane.doe"] {
        assert!(rig.ok(&format!("refund action {action}")).ends_with(action), "{action}");
    }
    rig.ok("tips event money:received");
    for action in [&format!("prices {}", vendor()), "payees", "prices $ev.object"] {
        let reason = rig.err(&format!("tips action {action}"));
        let command = action.split(' ').next().unwrap();
        assert!(
            reason.contains(&format!("`{command}` is no command for an action")),
            "{action}: {reason}"
        );
        assert!(reason.contains("`im`, `say`, `shout` and `whisper`"), "{action}: {reason}");
        assert!(reason.contains("`pay`"), "{action}: {reason}");
    }
    // Nothing was set.
    assert!(rig.err("tips enable").contains("has no action"));
}

#[test]
fn show_gives_a_money_handler_back_as_written() {
    let mut rig = Rig::new();
    rig.set(&[
        "tips event money:received",
        "tips filter add $ev.amount >= 10",
        "tips filter add $ev.party.kind == avatar",
        "tips pause period 1h",
        "tips pause key $ev.party.Avatar",
        "tips action im $ev.party.Avatar \"Thank you!\"",
        "tips enable",
    ]);
    assert_eq!(
        rig.ok("tips show"),
        "handler tips: enabled\n\
         event: money:received\n\
         parameters: none\n\
         filter:\n  1. $ev.amount >= 10\n  2. $ev.party.kind == avatar\n\
         pause: 1h, key: $ev.party.Avatar, running: 0\n\
         rate limit: 50 in 1m\n\
         action:\n  im $ev.party.Avatar \"Thank you!\""
    );
    // It acts once for two payments of one avatar within its pause, and
    // not for a payment below the sum.
    rig.fire(&money_of(&paid_by_jane(5)));
    rig.fire(&money_of(&paid_by_jane(50)));
    rig.fire(&money_of(&paid_by_jane(50)));
    rig.fire(&money_of(&paid_by_john(50)));
    assert_eq!(rig.sent(), [told("tips", "Thank you!"), told("tips", "Thank you!")]);
}

#[test]
fn a_groups_payment_is_in_the_groups() {
    let mut rig = telling("ours", "money", &["$ev.party in $groups"]);
    rig.sight.groups = Some(vec![russel_core::grouplog::testing::builders()]);
    rig.fire(&money_of(&fee_to_builders(Kind::Paid)));
    rig.fire(&money_of(&paid_by_jane(10)));
    assert_eq!(rig.sent(), [told("ours", "money:paid")]);
}

#[test]
fn a_list_can_hold_kinds_of_transaction() {
    // `TransactionKind` is an enum of `bot-events`, so a set may hold it
    // (`variables`, "Types of a variable").
    let mut rig = Rig::new();
    rig.set(&[
        "spending event money",
        "spending param out type set<TransactionKind>",
        "spending param out add paid spent",
    ]);
    assert!(rig.err("spending param out add refunded").contains("`TransactionKind`"));
    rig.set(&[
        "spending filter add $ev.kind in $params.out",
        "spending action im jane.doe $ev.type",
        "spending enable",
    ]);
    rig.fire(&money_of(&paid_to_jane(Kind::Paid, 25)));
    rig.fire(&money_of(&paid_by_jane(10)));
    assert_eq!(rig.sent(), [told("spending", "money:paid")]);
}
