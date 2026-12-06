//! `pay` in an action, driven through a bot with the handlers of
//! `russel_handlers::all` on a stand-in for the simulator: the interface
//! `handler`, a payment that waits its turn, what an action waits for,
//! and the `money` events of a handler's payment.

use super::{acted, answers, handling, jane_id, john_id};
use russel_core::bot::testing::{asked, hear, hear_at, ok, pass, pay_due, refused, send, transactions};
use russel_core::bot::Bot;
use russel_core::commands::testing::Call;
use russel_core::config::testing::{full, rlv_on, unlimited};
use russel_core::config::Config;
use russel_core::control::Response;
use russel_core::payments::{Interface, PaymentsConfig};
use russel_core::perms::Entry;
use russel_core::txlog::Kind;
use russel_protocol::names::Names;
use russel_protocol::session::SessionEvent;
use russel_protocol::udp::messages::{TransactionInfo, TRANSACTION_GIFT};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// A startup script of these `handler` lines, each with `handler ` in
/// front.
fn script(handlers: &[&str]) -> String {
    let lines: Vec<String> = handlers.iter().map(|line| format!("handler {line}")).collect();
    lines.join("\n")
}

/// The `[payments]` table without a limit, for these interfaces.
fn perms(may: &[Interface]) -> PaymentsConfig {
    unlimited(may)
}

/// A bot with this `[payments]` table and these handler lines.
fn bot(payments: PaymentsConfig, handlers: &[&str]) -> Bot {
    bot_on(full(), payments, handlers)
}

fn bot_on(config: Config, payments: PaymentsConfig, handlers: &[&str]) -> Bot {
    let config = Config {
        payments: Some(payments),
        ..config
    };
    let mut bot = handling(config, &script(handlers));
    bot.take_handler_lines();
    bot
}

fn names(legacy: &str) -> Names {
    Names {
        legacy: legacy.into(),
        display: String::new(),
    }
}

/// The grid names the avatars the bot asked about, and the handlers go
/// on with what came of it.
fn named(bot: &mut Bot) {
    let known = vec![(jane_id(), names("Jane Doe")), (john_id(), names("John Roe"))];
    bot.names_resolved(known, Vec::new(), Instant::now());
    pass(bot, Instant::now());
}

/// The grid reports a gift of `amount` from `source` to `dest`.
fn reported(bot: &mut Bot, source: Uuid, dest: Uuid, amount: i32, success: bool, now: Instant) {
    let info = TransactionInfo {
        kind: TRANSACTION_GIFT,
        source,
        source_group: false,
        dest,
        dest_group: false,
        amount,
        item: String::new(),
    };
    let report = SessionEvent::Money {
        transaction: Uuid::nil(),
        balance: 1000,
        success,
        description: if success { String::new() } else { "Insufficient funds".to_string() },
        info: Some(info),
    };
    hear_at(bot, report, now);
}

/// Jane pays the avatar `amount`.
fn jane_pays(bot: &mut Bot, amount: i32) {
    let own = bot.agent();
    reported(bot, jane_id(), own, amount, true, Instant::now());
}

/// The grid reports the avatar's payment of `amount` to `to`.
fn confirmed(bot: &mut Bot, to: Uuid, amount: i32, success: bool) {
    let own = bot.agent();
    reported(bot, own, to, amount, success, Instant::now());
}

/// The payments the simulator was asked for since the last look.
fn payments(bot: &mut Bot) -> Vec<(Uuid, i32, String)> {
    asked(bot)
        .into_iter()
        .filter_map(|call| match call {
            Call::Pay(to, amount, _, description) => Some((to, amount, description)),
            _ => None,
        })
        .collect()
}

fn gift(to: Uuid, amount: i32) -> (Uuid, i32, String) {
    (to, amount, String::new())
}

/// `refund` of the scenarios: it gives the payer's money back.
const REFUND: [&str; 3] = [
    "refund event money:received",
    "refund action pay $ev.amount avatar $ev.party.Avatar",
    "refund enable",
];

/// The lines a handler wrote that name a refusal.
fn refusals(bot: &mut Bot) -> Vec<String> {
    let lines = bot.take_handler_lines();
    lines.into_iter().filter(|line| line.contains("refused")).collect()
}

// ------------------------------------------------------ pay in an action

#[test]
fn money_back_to_the_payer() {
    // Scenario "Money back to the payer" of "Pay in an action", and
    // "Handlers listed" of "Interfaces that may pay".
    let mut bot = bot(perms(&[Interface::Handler]), &REFUND);
    jane_pays(&mut bot, 50);
    named(&mut bot);
    assert_eq!(payments(&mut bot), [gift(jane_id(), 50)]);
    confirmed(&mut bot, jane_id(), 50, true);
    assert_eq!(transactions(&mut bot), [Kind::Received, Kind::Paid]);
    assert_eq!(acted(&mut bot), ["refund on money:received"]);
    // The operator may not pay through `ctl` meanwhile.
    let reason = refused(&mut bot, &format!("pay\t10\tavatar\t{}", jane_id()));
    assert!(reason.contains("`ctl`"), "{reason}");
}

#[test]
fn passed_on() {
    let mut bot = bot(
        perms(&[Interface::Handler]),
        &[
            "forward event money:received",
            "forward action pay $ev.amount avatar \"Rig Owner\"",
            "forward enable",
        ],
    );
    jane_pays(&mut bot, 50);
    let query = match &asked(&mut bot)[..] {
        [Call::Find(query, name)] if name == "rig owner" => *query,
        other => panic!("{other:?}"),
    };
    let owner = Uuid::from_bytes([0x0E; 16]);
    bot.avatars_found(query, &[(owner, "Rig Owner".into())], Instant::now());
    assert_eq!(payments(&mut bot), [gift(owner, 50)]);
}

#[test]
fn handlers_may_not_pay() {
    // Scenario "Handlers may not pay", and "Handlers not listed".
    let mut bot = bot(perms(&[Interface::Ctl]), &REFUND);
    jane_pays(&mut bot, 50);
    assert_eq!(payments(&mut bot), []);
    let lines = bot.take_handler_lines();
    let refusal = lines.iter().find(|line| line.contains("refused")).expect("a refusal");
    assert!(
        *refusal
            == format!(
                "handler refund: pay 50 avatar {} refused: payments are not enabled for `handler`: `perms` in the \
                 config's `[payments]` table does not list it",
                jane_id()
            ),
        "{lines:?}"
    );
    // The log of the commands has no line of its own for it.
    let told = bot.commands_mut().take_told();
    assert!(told.iter().all(|line| !line.contains("refused")), "{told:?}");
}

#[test]
fn not_on_the_whitelist() {
    let mut bot = bot(
        PaymentsConfig {
            whitelist: Some(vec![Entry::parse("Rig Owner").unwrap()]),
            ..perms(&[Interface::Handler])
        },
        &REFUND,
    );
    jane_pays(&mut bot, 50);
    named(&mut bot);
    assert_eq!(payments(&mut bot), []);
    let refused = refusals(&mut bot);
    assert!(
        refused.len() == 1 && refused[0].starts_with("handler refund: ") && refused[0].contains("whitelist"),
        "{refused:?}"
    );
}

// --------------------------------------------------- its description

/// `forward`, which passes the sum on to John with a description.
const FORWARD: [&str; 3] = [
    "forward event money:received",
    "forward action pay $ev.amount avatar $ev.party.Avatar -d passed on: $ev.text",
    "forward enable",
];

#[test]
fn a_description_too_long() {
    let mut bot = bot(perms(&[Interface::Handler]), &FORWARD);
    let own = bot.agent();
    let info = TransactionInfo {
        kind: TRANSACTION_GIFT,
        source: jane_id(),
        source_group: false,
        dest: own,
        dest_group: false,
        amount: 5,
        item: String::new(),
    };
    // "passed on: " and the text come to 128 bytes.
    let description = "x".repeat(128 - "passed on: ".len());
    let report = SessionEvent::Money {
        transaction: Uuid::nil(),
        balance: 1005,
        success: true,
        description: description.clone(),
        info: Some(info),
    };
    hear(&mut bot, report);
    named(&mut bot);
    assert_eq!(payments(&mut bot), []);
    let refused = refusals(&mut bot);
    assert!(refused.len() == 1 && refused[0].contains("127"), "{refused:?}");
}

#[test]
fn a_description_blocked_by_rlv() {
    let mut bot = bot_on(
        rlv_on(),
        perms(&[Interface::Handler]),
        &[
            "forward event money:received",
            "forward action \"\npay $ev.amount avatar $ev.party.Avatar -d thanks\nsay paid\n\"",
            "forward enable",
        ],
    );
    ok(&mut bot, "rlv\tcmd\t@sendim=n");
    asked(&mut bot);
    jane_pays(&mut bot, 5);
    named(&mut bot);
    assert_eq!(payments(&mut bot), [gift(jane_id(), 5)]);
    let told = bot.commands_mut().take_told();
    let sent = told.iter().find(|line| line.contains(": sent")).expect("a line for the payment");
    assert!(
        sent.starts_with("handler: pay L$5 to ") && sent.contains("RLV holds back"),
        "{told:?}"
    );
    // The payment is made, and the action goes on.
    confirmed(&mut bot, jane_id(), 5, true);
    assert_eq!(refusals(&mut bot), [] as [String; 0]);
    assert_eq!(asked(&mut bot), [Call::Say(0, russel_core::commands::SAY, "paid".to_string())]);
}

// ------------------------------------------- an action waits for its payment

/// `refund` with an instant message after its payment; `attempt` marks
/// the payment with `try`.
fn thanking(attempt: bool) -> Bot {
    let pay = if attempt { "try pay" } else { "pay" };
    let action = format!("refund action \"\n{pay} $ev.amount avatar $ev.party.Avatar\nim $ev.party.Avatar back\n\"");
    bot(
        perms(&[Interface::Handler]),
        &[
            "refund event money:received",
            &action,
            "refund pause period 1h",
            "refund enable",
            "ledger event money:unconfirmed",
            "ledger action say $ev.type",
            "ledger enable",
        ],
    )
}

#[test]
fn thanks_after_the_payment() {
    let mut bot = thanking(false);
    jane_pays(&mut bot, 50);
    named(&mut bot);
    assert_eq!(asked(&mut bot), [Call::Pay(jane_id(), 50, TRANSACTION_GIFT, String::new())]);
    confirmed(&mut bot, jane_id(), 50, true);
    assert_eq!(answers(&mut bot), [(jane_id(), "back".to_string())]);
}

#[test]
fn refused_by_the_grid() {
    let mut bot = thanking(false);
    jane_pays(&mut bot, 50);
    named(&mut bot);
    asked(&mut bot);
    bot.take_handler_lines();
    confirmed(&mut bot, jane_id(), 50, false);
    assert_eq!(answers(&mut bot), []);
    let refused = refusals(&mut bot);
    assert!(
        refused.len() == 1 && refused[0].starts_with("handler refund: ") && refused[0].contains("Insufficient funds"),
        "{refused:?}"
    );
}

#[test]
fn not_confirmed() {
    let mut bot = thanking(false);
    let start = Instant::now();
    jane_pays(&mut bot, 50);
    named(&mut bot);
    asked(&mut bot);
    bot.take_handler_lines();
    pay_due(&mut bot, start + Duration::from_secs(14));
    assert_eq!(refusals(&mut bot), [] as [String; 0]);
    pay_due(&mut bot, start + Duration::from_secs(16));
    let lines = bot.take_handler_lines();
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("handler refund: ") && line.contains("not confirmed"))
            || lines
                .iter()
                .any(|line| line.starts_with("handler refund: ") && line.contains("was sent")),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|line| line == "handler ledger: acting on money:unconfirmed"),
        "{lines:?}"
    );
    assert_eq!(answers(&mut bot), []);
    // No pause started: the next payment is given back too.
    jane_pays(&mut bot, 10);
    assert_eq!(payments(&mut bot), [gift(jane_id(), 10)]);
}

#[test]
fn under_try() {
    let mut bot = thanking(true);
    jane_pays(&mut bot, 50);
    named(&mut bot);
    asked(&mut bot);
    confirmed(&mut bot, jane_id(), 50, false);
    assert_eq!(answers(&mut bot), [(jane_id(), "back".to_string())]);
    // It has succeeded: its pause holds the next one back.
    jane_pays(&mut bot, 10);
    assert_eq!(payments(&mut bot), []);
}

#[test]
fn two_payments_in_one_action() {
    let action = format!("split action \"\npay 30 avatar {}\npay 20 avatar {}\n\"", jane_id(), john_id());
    let mut bot = bot(perms(&[Interface::Handler]), &["split event im:avatar", &action, "split enable"]);
    hear(&mut bot, super::johns("split"));
    named(&mut bot);
    assert_eq!(payments(&mut bot), [gift(jane_id(), 30)]);
    confirmed(&mut bot, jane_id(), 30, true);
    // The second is sent once the first is answered, with no turn to
    // wait for.
    named(&mut bot);
    assert_eq!(payments(&mut bot), [gift(john_id(), 20)]);
}

// ------------------------------------------------- what an action causes

#[test]
fn a_handlers_own_payment() {
    // Scenario "A handler's own payment" of "What an action causes".
    let mut lines = REFUND.to_vec();
    let ledger = format!("ledger action im {} paid: $ev.type", john_id());
    lines.extend([
        "ledger event money:paid",
        &ledger,
        "ledger filter add $ev.by == handler",
        "ledger enable",
    ]);
    let mut bot = bot(perms(&[Interface::Handler, Interface::Ctl]), &lines);
    jane_pays(&mut bot, 50);
    named(&mut bot);
    asked(&mut bot);
    assert_eq!(acted(&mut bot), ["refund on money:received"]);
    confirmed(&mut bot, jane_id(), 50, true);
    assert_eq!(acted(&mut bot), ["ledger on money:paid"]);
    named(&mut bot);
    let told: Vec<Uuid> = asked(&mut bot)
        .into_iter()
        .filter_map(|call| match call {
            Call::AutoIm(to, _) => Some(to),
            _ => None,
        })
        .collect();
    assert_eq!(told, [john_id()]);
    // The operator's payment is no handler's.
    let answer = send(&mut bot, &format!("pay\t10\tavatar\t{}", jane_id()));
    named(&mut bot);
    confirmed(&mut bot, jane_id(), 10, true);
    assert!(matches!(answer.try_recv(), Ok(Response::Ok(_))));
    assert_eq!(acted(&mut bot), [] as [String; 0]);
}

// ------------------------------------------------------------ the log

#[test]
fn a_handlers_payment_refused_for_the_limit() {
    // Scenario "A handler's payment refused" of "Payments appear in the
    // operator log".
    let mut bot = bot(
        PaymentsConfig {
            limit: Some(20),
            ..perms(&[Interface::Handler])
        },
        &REFUND,
    );
    jane_pays(&mut bot, 50);
    named(&mut bot);
    assert_eq!(payments(&mut bot), []);
    let refused = refusals(&mut bot);
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(
        refused[0]
            == format!(
                "handler refund: pay 50 avatar {} refused: L$50 is more than what is left of the limit: L$20",
                jane_id()
            ),
        "{refused:?}"
    );
    let told = bot.commands_mut().take_told();
    assert!(told.iter().all(|line| !line.contains("refused")), "{told:?}");
}

#[test]
fn a_handlers_payment_in_the_log() {
    let mut bot = bot(perms(&[Interface::Handler]), &REFUND);
    jane_pays(&mut bot, 50);
    named(&mut bot);
    confirmed(&mut bot, jane_id(), 50, true);
    let told = bot.commands_mut().take_told();
    let who = format!("Jane Doe <{}>", jane_id());
    let sent = format!("handler: pay L$50 to {who}: sent, counted against the limit (left: unlimited)");
    assert!(told.contains(&sent), "{told:?}");
    assert!(
        told.contains(&format!("handler: pay L$50 to {who}: made, balance L$1000")),
        "{told:?}"
    );
}

// ------------------------------------------ two handlers for one payment

#[test]
fn two_handlers_pay_one_after_the_other() {
    let mut bot = bot(
        perms(&[Interface::Handler]),
        &[
            "first event money:received",
            "first action pay 5 avatar $ev.party.Avatar",
            "first enable",
            "second event money:received",
            &format!("second action pay 6 avatar {}", john_id()),
            "second enable",
        ],
    );
    jane_pays(&mut bot, 50);
    named(&mut bot);
    assert_eq!(payments(&mut bot), [gift(jane_id(), 5)]);
    // The second waits, and starts in the pass after the report.
    confirmed(&mut bot, jane_id(), 5, true);
    assert_eq!(payments(&mut bot), []);
    pay_due(&mut bot, Instant::now());
    named(&mut bot);
    assert_eq!(payments(&mut bot), [gift(john_id(), 6)]);
    confirmed(&mut bot, john_id(), 6, true);
    assert_eq!(transactions(&mut bot), [Kind::Received, Kind::Paid, Kind::Paid]);
    assert_eq!(refusals(&mut bot), [] as [String; 0]);
}

#[test]
fn a_handlers_payment_waits_through_one_that_is_not_confirmed() {
    let mut bot = bot(
        perms(&[Interface::Handler]),
        &[
            "first event money:received",
            "first action pay 5 avatar $ev.party.Avatar",
            "first enable",
            "second event money:received",
            &format!("second action pay 6 avatar {}", john_id()),
            "second enable",
        ],
    );
    let start = Instant::now();
    jane_pays(&mut bot, 50);
    named(&mut bot);
    assert_eq!(payments(&mut bot), [gift(jane_id(), 5)]);
    pay_due(&mut bot, start + Duration::from_secs(10));
    assert_eq!(payments(&mut bot), []);
    pay_due(&mut bot, start + Duration::from_secs(16));
    named(&mut bot);
    assert_eq!(payments(&mut bot), [gift(john_id(), 6)]);
}
