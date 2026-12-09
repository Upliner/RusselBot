//! Values in braces and casts driven through a bot with the handlers of
//! `russel_handlers::all` on the stand-in grid: a handler that answers a
//! number of 18 or more and says it back, a sum paid added to an `int`
//! global, and `show` through the control socket giving a braced test
//! without its braces.

use super::money::paid_by;
use super::requests::line;
use super::{acted, answers, handling, jane_id, janes};
use russel_core::bot::testing::{hear, ok};
use russel_core::config::testing::full;

/// The handler `age`: for `im:avatar`, it answers a number of 18 or
/// more with the number.
const AGE: &str = "handler age event im:avatar\n\
     handler age filter add ${ev.text.into<int>()} >= 18\n\
     handler age action im $ev.sender You said $ev.text.into<int>().into<string>()\n\
     handler age enable\n";

#[test]
fn a_number_of_18_or_more_is_said_back() {
    let mut bot = handling(full(), AGE);
    bot.take_handler_lines();
    hear(&mut bot, janes("21"));
    assert_eq!(answers(&mut bot), [(jane_id(), "You said 21".to_string())]);
    assert_eq!(acted(&mut bot), ["age on im:avatar"]);
    // `7` does not hold the test, and `hello` is no number: neither is
    // answered, and neither leaves a line in the log.
    for text in ["7", "hello"] {
        hear(&mut bot, janes(text));
        assert_eq!(answers(&mut bot), [], "{text}");
        assert_eq!(bot.take_handler_lines(), [] as [String; 0], "{text}");
    }
}

#[test]
fn show_gives_the_braced_test_without_braces() {
    let mut bot = handling(full(), AGE);
    let shown = ok(&mut bot, &line("handler age show"));
    assert!(shown.contains("filter:\n  1. $ev.text.into<int>() >= 18\n"), "{shown}");
    assert!(
        shown.contains("action:\n  im $ev.sender You said $ev.text.into<int>().into<string>()"),
        "{shown}"
    );
}

#[test]
fn a_sum_paid_is_counted_as_a_number() {
    let script = "global total type int\n\
                  global total set 100\n\
                  handler tally event money:received\n\
                  handler tally action global total add $ev.amount.into<int>()\n\
                  handler tally enable\n";
    let mut bot = handling(full(), script);
    paid_by(&mut bot, jane_id(), 250);
    assert_eq!(acted(&mut bot), ["tally on money:received"]);
    assert_eq!(ok(&mut bot, &line("global total show")), "total\tint\t350");
}
