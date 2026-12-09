//! Templates driven through a bot with the handlers of
//! `russel_handlers::all` on the stand-in grid: a greeting written in the
//! startup script, one that waits for a display name, one kept in a
//! parameter and changed through the control socket, a kept text that
//! does not read, the text of a message that is never read as a
//! template, and `show` through the control socket.

use super::requests::line;
use super::{answers, handling, jane_id, janes};
use russel_core::bot::testing::{hear, hear_at, name_lookups, ok};
use russel_core::bot::Bot;
use russel_core::config::testing::full;
use russel_protocol::names::Names;
use std::time::{Duration, Instant};

/// `greet`, which answers an instant message with a template.
const GREET: &str = "handler greet event im:avatar\n\
     handler greet action im $ev.sender $\"Hello, ${ev.sender.name}!  You wrote \\\"${ev.text}\\\".\"\n\
     handler greet enable\n";

/// `kept`, which answers with the template its parameter holds.
const KEPT: &str = "handler kept event im:avatar\n\
     handler kept param message_template type string\n\
     handler kept param message_template set \"Hi, ${ev.sender.name}.\"\n\
     handler kept action im $ev.sender $$params.message_template\n\
     handler kept enable\n";

fn started(script: &str) -> Bot {
    let mut bot = handling(full(), script);
    bot.take_handler_lines();
    bot
}

/// The texts sent since the last look, to Jane Doe.
fn to_jane(bot: &mut Bot) -> Vec<String> {
    let sent = answers(bot);
    assert!(sent.iter().all(|(to, _)| *to == jane_id()), "{sent:?}");
    sent.into_iter().map(|(_, text)| text).collect()
}

#[test]
fn a_template_of_the_startup_script_answers_with_its_blanks_and_quotes() {
    let mut bot = started(GREET);
    hear(&mut bot, janes("hi there"));
    assert_eq!(to_jane(&mut bot), ["Hello, Jane Doe!  You wrote \"hi there\"."]);
}

#[test]
fn a_template_waits_for_the_display_name() {
    let mut bot = started(
        "handler greet event im:avatar\n\
         handler greet action im $ev.sender $\"Hello, ${ev.sender.display_name}!\"\n\
         handler greet enable\n",
    );
    let now = Instant::now();
    hear_at(&mut bot, janes("hi"), now);
    assert_eq!(name_lookups(&mut bot), [jane_id()]);
    assert_eq!(to_jane(&mut bot), [] as [String; 0]);
    let names = Names {
        legacy: "Jane Doe".to_string(),
        display: "JD".to_string(),
    };
    bot.names_resolved(vec![(jane_id(), names)], vec![], now + Duration::from_secs(1));
    assert_eq!(to_jane(&mut bot), ["Hello, JD!"]);
}

#[test]
fn a_kept_template_is_read_as_it_is_set_now() {
    let mut bot = started(KEPT);
    hear(&mut bot, janes("hi"));
    assert_eq!(to_jane(&mut bot), ["Hi, Jane Doe."]);
    // `rslbot ctl handler kept param message_template set 'Bye, ${ev.sender.name}!'`
    ok(
        &mut bot,
        &line("handler kept param message_template set \"Bye, ${ev.sender.name}!\""),
    );
    hear(&mut bot, janes("hi"));
    assert_eq!(to_jane(&mut bot), ["Bye, Jane Doe!"]);
}

#[test]
fn a_kept_text_that_does_not_read_sends_nothing_and_says_why() {
    let mut bot = started(KEPT);
    ok(&mut bot, &line("handler kept param message_template set \"Now: ${ev.sendr.name}\""));
    bot.take_handler_lines();
    hear(&mut bot, janes("hi"));
    assert_eq!(to_jane(&mut bot), [] as [String; 0]);
    assert_eq!(
        bot.take_handler_lines(),
        [
            "handler kept: acting on im:avatar",
            "handler kept: `$$params.message_template` holds `Now: ${ev.sendr.name}`, which does not read as a template: \
             `$ev.sendr.name`: an `im:avatar` event has no field `sendr`",
            "handler kept: gave up on im:avatar: `$$params.message_template` is absent",
        ]
    );
    // The handler is still enabled, and a text that reads is used.
    ok(&mut bot, &line("handler kept param message_template set \"Now: ${ev.text}\""));
    hear(&mut bot, janes("hi"));
    assert_eq!(to_jane(&mut bot), ["Now: hi"]);
}

#[test]
fn the_text_of_a_message_is_not_read_as_a_template() {
    let mut bot = started(
        "handler kept event im:avatar\n\
         handler kept param secret type string\n\
         handler kept param secret set hidden\n\
         handler kept param message_template type string\n\
         handler kept param message_template set \"You wrote: ${ev.text}\"\n\
         handler kept action im $ev.sender $$params.message_template\n\
         handler kept enable\n",
    );
    hear(&mut bot, janes("${params.secret}"));
    assert_eq!(to_jane(&mut bot), ["You wrote: ${params.secret}"]);
}

#[test]
fn show_through_the_control_socket_gives_both_forms() {
    // `rslbot ctl handler greet show`.
    let mut bot = started(GREET);
    let shown = ok(&mut bot, &line("handler greet show"));
    assert!(
        shown.ends_with("action:\n  im $ev.sender $\"Hello, ${ev.sender.name}!  You wrote \\\"${ev.text}\\\".\""),
        "{shown}"
    );
    let mut bot = started(KEPT);
    let shown = ok(&mut bot, &line("handler kept show"));
    assert!(shown.ends_with("action:\n  im $ev.sender $$params.message_template"), "{shown}");
    // The socket takes the line that sets the action, as `rslbot ctl`
    // passes it on: `rslbot ctl handler kept action im '$ev.sender'
    // '$"Hi, ${ev.sender.name}."'`.
    ok(&mut bot, &line("handler kept disable"));
    let answer = ok(
        &mut bot,
        &russel_core::control::request_line(&[
            "handler".to_string(),
            "kept".to_string(),
            "action".to_string(),
            "im".to_string(),
            "$ev.sender".to_string(),
            "$\"Hi, ${ev.sender.name}.\"".to_string(),
        ]),
    );
    assert_eq!(answer, "handler kept: action: im $ev.sender $\"Hi, ${ev.sender.name}.\"");
}
