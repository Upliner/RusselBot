//! Counters and counts driven through a bot with the handlers of
//! `russel_handlers::all` on the stand-in grid: "The first three" with
//! what the operator sees and changes of it, "What was paid" and more
//! taken than there is, "Until twenty have written" with a limit of
//! two, and the startup scripts that count on a number never set.

use super::{answers, handling, im_from, jane_id, janes, rslbot};
use crate::bot_tests::requests::line;
use russel_core::bot::testing::{hear, hear_at, ok, refused};
use russel_core::bot::Bot;
use russel_core::config::testing::{full, script};
use russel_core::config::Config;
use russel_protocol::session::SessionEvent;
use russel_protocol::udp::messages::{TransactionInfo, TRANSACTION_GIFT};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// The handler `greet` of "The first three", as a startup script makes
/// it.
const THE_FIRST_THREE: &str = "handler greet event im:avatar\n\
     handler greet param n type int\n\
     handler greet param n set 0\n\
     handler greet filter add $params.n < 3\n\
     handler greet action \"\n  im $ev.sender hello\n  handler this param n add 1\n\"\n\
     handler greet enable\n";

fn hello(to: Uuid) -> (Uuid, String) {
    (to, "hello".to_string())
}

/// `from`, an avatar, pays the avatar `amount`.
fn paid_by(bot: &mut Bot, from: Uuid, amount: i32) {
    let info = TransactionInfo {
        kind: TRANSACTION_GIFT,
        source: from,
        source_group: false,
        dest: bot.agent(),
        dest_group: false,
        amount,
        item: String::new(),
    };
    hear(
        bot,
        SessionEvent::Money {
            transaction: Uuid::nil(),
            balance: 1000,
            success: true,
            description: String::new(),
            info: Some(info),
        },
    );
}

#[test]
fn the_first_three_and_the_counter_set_again() {
    let mut bot = handling(full(), THE_FIRST_THREE);
    let now = Instant::now();
    for minute in 0..4 {
        hear_at(&mut bot, janes("hi"), now + Duration::from_secs(60 * minute));
    }
    assert_eq!(answers(&mut bot), [hello(jane_id()), hello(jane_id()), hello(jane_id())]);
    assert_eq!(ok(&mut bot, &line("handler greet param n show")), "n\tint\t3");
    // The operator sets it again, and the next message is answered.
    assert_eq!(ok(&mut bot, &line("handler greet param n set 0")), "handler greet param n = 0");
    hear_at(&mut bot, janes("hi"), now + Duration::from_secs(300));
    assert_eq!(answers(&mut bot), [hello(jane_id())]);
    assert_eq!(ok(&mut bot, &line("handler greet param n show")), "n\tint\t1");
    // And counts on it as an action does.
    assert_eq!(ok(&mut bot, &line("handler greet param n add 1")), "handler greet param n = 2");
}

#[test]
fn what_was_paid_and_more_taken_than_there_is() {
    let script = "global tips type amount\nglobal tips set 0\n\
                  handler tips event money:received\nhandler tips action global tips add $ev.amount\n\
                  handler tips enable\n";
    let mut bot = handling(full(), script);
    paid_by(&mut bot, jane_id(), 100);
    paid_by(&mut bot, jane_id(), 250);
    assert_eq!(ok(&mut bot, &line("global tips show")), "tips\tamount\t350");
    // More taken than there is: refused, and the value is kept.
    let reason = refused(&mut bot, &line("global tips remove 400"));
    assert!(reason.contains("`tips`") && reason.contains("`amount`"), "{reason}");
    assert_eq!(ok(&mut bot, &line("global tips show")), "tips\tamount\t350");
    assert_eq!(ok(&mut bot, &line("global tips remove 350")), "global tips = 0");
}

#[test]
fn until_two_have_written() {
    let script = "handler greet event im:avatar\n\
                  handler greet param seen type set<Avatar>\n\
                  handler greet filter add $ev.sender not in $params.seen\n\
                  handler greet filter add $params.seen.count() < 2\n\
                  handler greet action \"\n  im $ev.sender hello\n  handler this param seen add $ev.sender\n\"\n\
                  handler greet enable\n";
    let mut bot = handling(full(), script);
    let writers: Vec<(Uuid, String)> = (1..=3u8)
        .map(|n| (Uuid::from_bytes([0x40 + n; 16]), format!("Writer{n} Resident")))
        .collect();
    let now = Instant::now();
    for (minute, (id, name)) in writers.iter().enumerate() {
        hear_at(&mut bot, im_from(*id, name, "hi"), now + Duration::from_secs(60 * minute as u64));
    }
    assert_eq!(answers(&mut bot), [hello(writers[0].0), hello(writers[1].0)]);
    let shown = ok(&mut bot, &line("handler greet param seen show"));
    assert!(shown.starts_with("seen\tset<Avatar>\t2\n"), "{shown}");
}

#[test]
fn a_startup_script_that_counts_on_a_number_never_set_stops_the_bot() {
    let head = |text: &str| {
        let mut bot = rslbot(Config {
            startup: script(text),
            ..full()
        });
        bot.startup_head(Instant::now()).unwrap_err()
    };
    // The operator's form.
    let error = head("handler greet event im:avatar\nhandler greet param n type int\nhandler greet param n add 1\n");
    assert_eq!(error.line, 3);
    assert!(
        error.reason.contains("`n`") && error.reason.contains("`handler greet param n set VALUE`"),
        "{}",
        error.reason
    );
    // A handler enabled on such a counter.
    let error = head(
        "handler greet event im:avatar\nhandler greet param n type int\n\
         handler greet action handler this param n add 1\nhandler greet enable\n",
    );
    assert_eq!(error.line, 4);
    assert!(
        error.reason.contains("`handler this param n add 1`") && error.reason.contains("`handler greet param n set VALUE`"),
        "{}",
        error.reason
    );
}
