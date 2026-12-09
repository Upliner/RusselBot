//! Money driven through a bot with the handlers of `russel_handlers::all`
//! on a stand-in for the simulator: handlers that thank a payer, that
//! give up a group's payment, that speak after the operator's `pay`,
//! that pause for an avatar and that reach their rate limit. The
//! README's examples are among the scripts.

use super::requests::readme_block;
use super::{acted, answers, handling, jane_id, john_id};
use russel_core::bot::testing::{asked, hear, ok, send};
use russel_core::bot::Bot;
use russel_core::commands::testing::Call;
use russel_core::commands::SAY;
use russel_core::config::testing::{full, unlimited};
use russel_core::config::Config;
use russel_core::control::Response;
use russel_core::payments::Interface;
use russel_protocol::names::Names;
use russel_protocol::session::SessionEvent;
use russel_protocol::udp::messages::{TransactionInfo, TRANSACTION_GIFT};
use std::time::Instant;
use uuid::Uuid;

/// A startup script of these `handler` lines, each with `handler ` in
/// front.
fn script(handlers: &[&str]) -> String {
    let lines: Vec<String> = handlers.iter().map(|line| format!("handler {line}")).collect();
    lines.join("\n")
}

/// A bot with this startup script, on a simulator that takes everything,
/// that `ctl` may pay from without a limit.
fn paying(script: &str) -> Bot {
    let config = Config {
        payments: Some(unlimited(&[Interface::Ctl])),
        ..full()
    };
    let mut bot = handling(config, script);
    bot.take_handler_lines();
    bot
}

/// The grid reports a transaction of `amount` from `source` to `dest`.
fn reported(bot: &mut Bot, source: Uuid, source_group: bool, dest: Uuid, amount: i32, description: &str) {
    let info = TransactionInfo {
        kind: TRANSACTION_GIFT,
        source,
        source_group,
        dest,
        dest_group: false,
        amount,
        item: String::new(),
    };
    let report = SessionEvent::Money {
        transaction: Uuid::nil(),
        balance: 1000,
        success: true,
        description: description.to_string(),
        info: Some(info),
    };
    hear(bot, report);
}

/// `from`, an avatar, pays the avatar `amount`.
pub(super) fn paid_by(bot: &mut Bot, from: Uuid, amount: i32) {
    let own = bot.agent();
    reported(bot, from, false, own, amount, "");
}

fn builders() -> Uuid {
    russel_core::groups::testing::builders()
}

fn thanks(to: Uuid, text: &str) -> (Uuid, String) {
    (to, text.to_string())
}

/// The handler `tips` of the scenarios of "The other party of a
/// transaction".
const TIPS: [&str; 3] = [
    "tips event money:received",
    "tips action im $ev.party.Avatar \"Thank you!\"",
    "tips enable",
];

#[test]
fn an_avatar_that_pays_is_thanked() {
    // Scenario "Thanks to an avatar" of "The other party of a
    // transaction".
    let mut bot = paying(&script(&TIPS));
    paid_by(&mut bot, jane_id(), 50);
    assert_eq!(answers(&mut bot), [thanks(jane_id(), "Thank you!")]);
    assert_eq!(acted(&mut bot), ["tips on money:received"]);
}

#[test]
fn a_groups_payment_gives_the_firing_up() {
    // Scenario "Paid by a group" of "The other party of a transaction".
    let mut bot = paying(&script(&TIPS));
    let own = bot.agent();
    reported(&mut bot, builders(), true, own, 10, "");
    assert_eq!(asked(&mut bot), []);
    assert_eq!(
        bot.take_handler_lines(),
        [
            "handler tips: acting on money:received",
            "handler tips: gave up on money:received: `$ev.party.Avatar` is absent"
        ]
    );
    // It goes on with the next payment of an avatar.
    paid_by(&mut bot, jane_id(), 10);
    assert_eq!(answers(&mut bot), [thanks(jane_id(), "Thank you!")]);
}

#[test]
fn a_handler_speaks_after_the_operators_payment() {
    // A handler for `money:paid` says a line in local chat once `pay` is
    // answered, and its `sent:chat` has `by` as `handler`.
    let lines = [
        "paid event money:paid",
        "paid action say paid: $ev.text",
        "paid enable",
        "mine event sent:chat",
        "mine filter add $ev.by == handler",
        "mine action handler mine pause reset",
        "mine enable",
    ];
    let mut bot = paying(&script(&lines));
    let answer = send(&mut bot, &format!("pay\t10\tavatar\t{}", jane_id()));
    let names = Names {
        legacy: "Jane Doe".into(),
        display: "JD".into(),
    };
    bot.names_resolved(vec![(jane_id(), names)], Vec::new(), Instant::now());
    assert_eq!(asked(&mut bot), [Call::Pay(jane_id(), 10, TRANSACTION_GIFT, String::new())]);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    let own = bot.agent();
    reported(&mut bot, own, false, jane_id(), 10, "You paid Jane Doe L$10.");
    assert!(matches!(answer.try_recv(), Ok(Response::Ok(Some(_)))));
    assert_eq!(asked(&mut bot), [Call::Say(0, SAY, "paid: You paid Jane Doe L$10.".to_string())]);
    assert_eq!(acted(&mut bot), ["paid on money:paid", "mine on sent:chat"]);
}

#[test]
fn the_readmes_tips_thank_an_avatar_once_within_the_pause() {
    let lines = readme_block("startup = '''\nhandler tips event money:received\n");
    assert_eq!(lines.len(), 7, "{lines:?}");
    let mut bot = paying(&lines.join("\n"));
    // Below the sum: no thanks.
    paid_by(&mut bot, jane_id(), 5);
    assert_eq!(answers(&mut bot), []);
    // Two payments of one avatar within the pause: thanked once.
    paid_by(&mut bot, jane_id(), 50);
    paid_by(&mut bot, jane_id(), 100);
    assert_eq!(answers(&mut bot), [thanks(jane_id(), "Thank you for the tip!")]);
    // Another avatar has a pause of its own.
    paid_by(&mut bot, john_id(), 20);
    assert_eq!(answers(&mut bot), [thanks(john_id(), "Thank you for the tip!")]);
    assert_eq!(acted(&mut bot), ["tips on money:received", "tips on money:received"]);
    // A group's payment keeps it quiet, with no line in the log.
    let own = bot.agent();
    reported(&mut bot, builders(), true, own, 50, "");
    assert_eq!(asked(&mut bot), []);
    assert_eq!(bot.take_handler_lines(), [] as [String; 0]);
}

#[test]
fn the_readmes_ledger_tells_jane_of_every_transaction() {
    let lines = readme_block("startup = '''\nhandler ledger event money\n");
    assert_eq!(lines.len(), 3, "{lines:?}");
    let mut bot = paying(&lines.join("\n"));
    let gift = TransactionInfo {
        kind: TRANSACTION_GIFT,
        source: john_id(),
        source_group: false,
        dest: bot.agent(),
        dest_group: false,
        amount: 5,
        item: "for the hat".to_string(),
    };
    let report = SessionEvent::Money {
        transaction: Uuid::nil(),
        balance: 1005,
        success: true,
        description: "John Roe paid you L$5.".to_string(),
        info: Some(gift),
    };
    hear(&mut bot, report);
    let query = match &asked(&mut bot)[..] {
        [Call::Find(query, name)] if name == "jane doe" => *query,
        other => panic!("{other:?}"),
    };
    bot.avatars_found(query, &[(jane_id(), "Jane Doe".into())], Instant::now());
    assert_eq!(answers(&mut bot), [thanks(jane_id(), "John Roe paid you L$5: for the hat")]);
    assert_eq!(acted(&mut bot), ["ledger on money:received"]);
}

#[test]
fn payments_of_one_l_dollar_reach_the_rate_limit() {
    // Anyone can fire a handler for `money:received` by paying L$1: the
    // rate limit disables it at 50 firings in a minute.
    let lines = [
        "count event money:received",
        "count action handler count pause reset",
        "count enable",
    ];
    let mut bot = paying(&script(&lines));
    for _ in 0..50 {
        paid_by(&mut bot, jane_id(), 1);
    }
    assert_eq!(acted(&mut bot).len(), 50);
    paid_by(&mut bot, jane_id(), 1);
    let lines = bot.take_handler_lines();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("handler count: disabled by its rate limit of 50 in 1m"),
        "{lines:?}"
    );
    assert_eq!(
        ok(&mut bot, "handler\tlist"),
        "count\tmoney:received\tdisabled by its rate limit of 50 in 1m"
    );
    paid_by(&mut bot, jane_id(), 1);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
}

#[test]
fn money_is_for_the_handler_command_and_prices_are_no_action() {
    // Scenario "Money is for the handler command" of "Event names", and
    // "Money back" and "Prices are not for an action", through the bot.
    let mut bot = paying("");
    assert_eq!(
        ok(&mut bot, "handler\tx\tevent\tmoney:received"),
        "handler x: made, disabled, for money:received"
    );
    assert_eq!(ok(&mut bot, "handler\ty\tevent\tmoney"), "handler y: made, disabled, for money");
    ok(&mut bot, "handler\trefund\tevent\tmoney:received");
    ok(&mut bot, "handler\trefund\taction\tpay\t$ev.amount\tavatar\t$ev.party.Avatar");
    for action in ["prices\tx", "payees"] {
        let reason = russel_core::bot::testing::refused(&mut bot, &format!("handler\trefund\taction\t{action}"));
        let command = action.split('\t').next().unwrap();
        assert!(reason.contains(&format!("`{command}` is no command for an action")), "{reason}");
    }
}
