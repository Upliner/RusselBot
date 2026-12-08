//! `pay` in an action: how it is read, what `enable` checks, and the
//! payment the handlers ask the bot for.

use super::*;
use russel_core::txlog::Transaction;

const RIG_OWNER: &str = "Rig Owner";

impl Rig {
    /// The payments asked for since the last look: the handler, the
    /// amount, the payee and the description.
    fn paid(&mut self) -> Vec<(String, u32, PayTo, Option<String>)> {
        std::mem::take(&mut self.payments)
            .into_iter()
            .map(|(handler, request)| match request {
                Request::Pay {
                    amount,
                    payee,
                    description,
                } => (handler, amount, payee, description),
                other => panic!("{other:?}"),
            })
            .collect()
    }
}

fn to_avatar(handler: &str, amount: u32, who: &str, description: Option<&str>) -> (String, u32, PayTo, Option<String>) {
    (
        handler.to_string(),
        amount,
        PayTo::Avatar(who.to_string()),
        description.map(str::to_string),
    )
}

/// A rig with the handler `name` for `event` and this action, enabled.
fn paying(name: &str, event: &str, action: &str) -> Rig {
    let mut rig = Rig::new();
    rig.set(&[&format!("{name} event {event}"), &format!("{name} action {action}")]);
    rig.ok(&format!("{name} enable"));
    rig
}

fn paid_with_text(amount: u64, text: &str) -> Transaction {
    Transaction {
        text: text.to_string(),
        ..paid_by_jane(amount)
    }
}

// ------------------------------------------------------------ the forms

#[test]
fn a_name_in_two_words() {
    // Scenario "A name in two words" of "Pay in an action".
    let mut rig = Rig::new();
    rig.ok("forward event money:received");
    let reason = rig.err("forward action pay 10 avatar Rig Owner");
    assert!(
        reason.contains("`pay AMOUNT avatar AVATAR") && reason.contains("`pay AMOUNT object OBJECT`"),
        "{reason}"
    );
    // In quotes it is one word.
    rig.ok("forward action pay 10 avatar \"Rig Owner\"");
    for wrong in ["pay", "pay 10", "pay 10 avatar", "pay 10 group x", "pay avatar x"] {
        let reason = rig.err(&format!("forward action {wrong}"));
        assert!(reason.contains("`pay AMOUNT object OBJECT`"), "{wrong}: {reason}");
    }
}

#[test]
fn an_amount_written_in_words() {
    // Scenario "Written in words".
    let mut rig = Rig::new();
    rig.ok("tip event im:avatar");
    for wrong in ["ten", "0", "-5", "10.5", "2147483648"] {
        let reason = rig.err(&format!("tip action pay {wrong} avatar \"Rig Owner\""));
        assert!(reason.contains(&format!("\"{wrong}\"")), "{wrong}: {reason}");
    }
    rig.ok("tip action pay 2147483647 avatar \"Rig Owner\"");
}

#[test]
fn an_object_by_name() {
    // Scenario "An object by name".
    let mut rig = Rig::new();
    rig.ok("jar event im:object");
    let reason = rig.err("jar action pay 10 object \"Tip Jar\"");
    assert!(reason.contains("by its UUID"), "{reason}");
    rig.ok(&format!("jar action pay 10 object {}", vendor()));
    rig.ok("jar action pay 10 object $ev.sender");
}

#[test]
fn a_value_in_the_options_place() {
    // Scenario "A value in the option's place" of "The description of
    // an action's payment", and the other words that are no description.
    let mut rig = Rig::new();
    rig.ok("forward event money:received");
    for wrong in [
        "pay 5 avatar \"Rig Owner\" $params.note",
        "pay 5 avatar \"Rig Owner\" for the hat",
        "pay 5 avatar \"Rig Owner\" -x hat",
    ] {
        let reason = rig.err(&format!("forward action {wrong}"));
        assert!(
            reason.contains("`pay AMOUNT avatar AVATAR [-d DESCRIPTION...]`"),
            "{wrong}: {reason}"
        );
    }
    // `-d` after an object, and `-d` with no word after it.
    let reason = rig.err(&format!("forward action pay 5 object {} -d thanks", vendor()));
    assert!(reason.contains("object takes no description"), "{reason}");
    for option in ["-d", "--desc"] {
        let reason = rig.err(&format!("forward action pay 5 avatar \"Rig Owner\" {option}"));
        assert!(reason.contains(&format!("`{option}` takes the words of a description")), "{reason}");
    }
    rig.ok("forward action pay 5 avatar \"Rig Owner\" --desc thanks");
}

#[test]
fn show_gives_a_payment_back_as_written() {
    let mut rig = Rig::new();
    rig.set(&[
        "forward event money:received",
        "forward action pay $ev.amount avatar \"Rig Owner\" -d passed on: $ev.text",
    ]);
    let shown = rig.ok("forward show");
    assert!(
        shown.ends_with("action:\n  pay $ev.amount avatar \"Rig Owner\" -d passed on: $ev.text"),
        "{shown}"
    );
    rig.set(&[
        "jar event im:object",
        &format!("jar action \"\ntry pay 10 object {}\npay 1 object $ev.sender\n\"", vendor()),
    ]);
    let shown = rig.ok("jar show");
    let wanted = format!("action:\n  try pay 10 object {}\n  pay 1 object $ev.sender", vendor());
    assert!(shown.ends_with(&wanted), "{shown}");
}

// ------------------------------------------------------------ the checks

#[test]
fn an_amount_of_a_parameter() {
    // Scenario "A parameter" of "The amount of an action's payment".
    let mut rig = Rig::new();
    rig.set(&[
        "tip event im:avatar",
        "tip param sum type amount",
        "tip param sum set 25",
        "tip action pay $params.sum avatar \"Rig Owner\"",
        "tip enable",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.paid(), [to_avatar("tip", 25, RIG_OWNER, None)]);
}

#[test]
fn a_number_is_no_amount() {
    let mut rig = Rig::new();
    rig.set(&[
        "tip event im:avatar",
        "tip param sum type int",
        "tip param sum set 25",
        "tip action pay $params.sum avatar \"Rig Owner\"",
    ]);
    let reason = rig.err("tip enable");
    assert!(reason.contains("`int`") && reason.contains("`amount`"), "{reason}");
    // A text is no amount either.
    rig.set(&["tip action pay $ev.text avatar \"Rig Owner\""]);
    let reason = rig.err("tip enable");
    assert!(reason.contains("`string`") && reason.contains("`amount`"), "{reason}");
}

#[test]
fn an_avatar_or_a_group_is_no_avatar() {
    let mut rig = Rig::new();
    rig.set(&["refund event money:received", "refund action pay $ev.amount avatar $ev.party"]);
    let reason = rig.err("refund enable");
    assert!(reason.contains("`Avatar | Group`") && reason.contains("`Avatar`"), "{reason}");
    // Scenario "A UUID is no avatar".
    rig.set(&["refund action pay $ev.amount avatar $ev.party.uuid"]);
    let reason = rig.err("refund enable");
    assert!(reason.contains("`uuid`") && reason.contains("`Avatar`"), "{reason}");
    rig.set(&["refund action pay $ev.amount avatar $ev.party.Avatar"]);
    rig.ok("refund enable");
}

#[test]
fn an_object_is_an_object() {
    let mut rig = Rig::new();
    rig.set(&["jar event im", "jar action pay 10 object $ev.sender"]);
    let reason = rig.err("jar enable");
    assert!(reason.contains("`Sender`") && reason.contains("`Object`"), "{reason}");
    rig.set(&["jar event im:object"]);
    rig.ok("jar enable");
}

#[test]
fn a_description_of_values_is_text() {
    let mut rig = Rig::new();
    rig.set(&[
        "forward event money:received",
        "forward action pay $ev.amount avatar \"Rig Owner\" -d $ev.amount",
    ]);
    let reason = rig.err("forward enable");
    assert!(reason.contains("`amount`") && reason.contains("`string`"), "{reason}");
}

#[test]
fn a_payment_for_every_payment() {
    // Scenario "A payment for every payment" of "Commands an action may
    // use".
    for event in ["money:paid", "money:spent", "money:failed", "money:unconfirmed"] {
        let mut rig = Rig::new();
        rig.set(&[&format!("echo event {event}"), "echo action pay 1 avatar $ev.party.Avatar"]);
        let reason = rig.err("echo enable");
        assert!(
            reason.contains("only a handler for `money:received` pays among the handlers for `money`"),
            "{event}: {reason}"
        );
    }
}

#[test]
fn the_family_of_money() {
    let mut rig = Rig::new();
    rig.set(&[
        "all event money",
        "all filter add $ev.kind == received",
        "all action pay $ev.amount avatar $ev.party.Avatar",
    ]);
    let reason = rig.err("all enable");
    assert!(reason.contains("only a handler for `money:received` pays"), "{reason}");
    rig.set(&["all event money:received"]);
    rig.ok("all enable");
}

#[test]
fn a_handler_for_messages_may_pay() {
    for event in ["sent:im", "im"] {
        let mut rig = Rig::new();
        rig.set(&[&format!("x event {event}"), "x action pay 1 avatar \"Rig Owner\""]);
        rig.ok("x enable");
    }
}

// --------------------------------------------------------- the payment asked

#[test]
fn the_sum_received() {
    // Scenarios "The sum received" and "Money back to the payer".
    let mut rig = paying("refund", "money:received", "pay $ev.amount avatar $ev.party.Avatar");
    rig.fire(&money_of(&paid_by_jane(7)));
    assert_eq!(rig.paid(), [to_avatar("refund", 7, &jane().to_string(), None)]);
}

#[test]
fn an_avatar_by_name() {
    let mut rig = paying("forward", "money:received", "pay $ev.amount avatar rig.owner");
    rig.fire(&money_of(&paid_by_jane(50)));
    assert_eq!(rig.paid(), [to_avatar("forward", 50, "rig.owner", None)]);
}

#[test]
fn the_object_that_asked() {
    let mut rig = Rig::new();
    rig.set(&[
        "jar event im:object",
        "jar filter add $ev.text == \"tip me\"",
        "jar action pay 10 object $ev.sender",
        "jar enable",
    ]);
    let jar = vendor();
    rig.fire(&objects_saying(Some(jar), jane(), "hello"));
    rig.fire(&objects_saying(Some(jar), jane(), "tip me"));
    assert_eq!(rig.paid(), [("jar".to_string(), 10, PayTo::Object(jar), None)]);
    // Scenario "An object that does not say which it is".
    rig.log();
    rig.fire(&objects_saying(None, jane(), "tip me"));
    assert_eq!(rig.paid(), []);
    let log = rig.log();
    assert!(
        log.iter()
            .any(|line| line.starts_with("handler jar: gave up") && line.contains("`$ev.sender`")),
        "{log:?}"
    );
}

#[test]
fn with_a_description() {
    let mut rig = paying(
        "forward",
        "money:received",
        "pay $ev.amount avatar \"Rig Owner\" -d passed on: $ev.text",
    );
    rig.fire(&money_of(&paid_with_text(5, "Jane Doe paid you L$5: for the hat")));
    let description = "passed on: Jane Doe paid you L$5: for the hat";
    assert_eq!(rig.paid(), [to_avatar("forward", 5, RIG_OWNER, Some(description))]);
}

#[test]
fn a_value_that_reads_like_the_option() {
    let mut rig = Rig::new();
    rig.set(&[
        "forward event money:received",
        "forward param note type string",
        "forward param note set -d",
        "forward action pay 5 avatar \"Rig Owner\" -d $params.note $ev.text",
        "forward enable",
    ]);
    rig.fire(&money_of(&paid_with_text(5, "for the hat")));
    assert_eq!(rig.paid(), [to_avatar("forward", 5, RIG_OWNER, Some("-d for the hat"))]);
}

#[test]
fn nothing_to_pay_is_handed_on() {
    // Scenario "Nothing to pay": the handlers hand the 0 on, and the
    // command refuses it (see the payment commands).
    let mut rig = paying("fees", "request:group", "pay $ev.fee avatar $ev.sender");
    rig.pay_refusal = Some("the amount \"0\" is not a whole number of L$ from 1 to 2147483647");
    rig.invited(russel_core::grouplog::testing::builders(), true, 0);
    assert_eq!(rig.paid(), [to_avatar("fees", 0, &jane().to_string(), None)]);
    let log = rig.log();
    assert!(
        log.iter()
            .any(|line| line.starts_with("handler fees: pay 0 avatar") && line.contains("refused") && line.contains("\"0\"")),
        "{log:?}"
    );
}

#[test]
fn a_refused_payment_ends_the_action_and_try_goes_on() {
    let mut rig = paying(
        "refund",
        "money:received",
        "\"\npay $ev.amount avatar $ev.party.Avatar\nim $ev.party.Avatar back\n\"",
    );
    rig.pay_refusal = Some("the grid refused the payment");
    rig.fire(&money_of(&paid_by_jane(50)));
    assert_eq!(rig.paid().len(), 1);
    assert_eq!(rig.count(), 0);
    let mut rig = paying(
        "refund",
        "money:received",
        "\"\ntry pay $ev.amount avatar $ev.party.Avatar\nim $ev.party.Avatar back\n\"",
    );
    rig.pay_refusal = Some("the grid refused the payment");
    rig.fire(&money_of(&paid_by_jane(50)));
    assert_eq!(rig.sent(), [pair("refund", "back")]);
}
