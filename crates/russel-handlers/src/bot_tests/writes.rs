//! An action that writes a variable, and the handler depended on,
//! driven through a bot with the handlers of `russel_handlers::all` on
//! the stand-in grid: "Greeted once" with what the operator sees and
//! changes of it, a global every handler reads, a set filled by a
//! dependent handler, a parameter read by one, the pause helper's
//! action, a write under RLV, and the startup scripts that stop the bot.

use super::{acted, answers, handling, jane_id, janes, john_id, johns, plain, rslbot, teleport_offer};
use crate::bot_tests::requests::line;
use russel_core::bot::testing::{collar, hear, hear_at, ok, pass, says};
use russel_core::config::testing::{full, rlv_on, script};
use russel_core::config::Config;
use std::time::{Duration, Instant};

/// The handler `greet` of "Greeted once": for `im:avatar`, with the set
/// `seen` of the avatars it greeted, which it reads and fills.
const GREETED_ONCE: &str = "handler greet event im:avatar\n\
     handler greet param seen type set<Avatar>\n\
     handler greet filter add $ev.sender not in $params.seen\n\
     handler greet action \"\n  im $ev.sender hello\n  handler this param seen add $ev.sender\n\"\n\
     handler greet enable\n";

fn hello(to: uuid::Uuid) -> (uuid::Uuid, String) {
    (to, "hello".to_string())
}

#[test]
fn greeted_once_and_forgotten_by_the_operator() {
    let mut bot = handling(full(), GREETED_ONCE);
    let now = Instant::now();
    hear_at(&mut bot, janes("hi"), now);
    hear_at(&mut bot, janes("hi again"), now + Duration::from_secs(60));
    assert_eq!(answers(&mut bot), [hello(jane_id())]);
    // The set keeps her by her UUID, and `show` gives it.
    assert_eq!(
        ok(&mut bot, &line("handler greet param seen show")),
        format!("seen\tset<Avatar>\t1\n{}", jane_id())
    );
    // The operator empties it, and she is greeted anew.
    assert_eq!(
        ok(&mut bot, &line("handler greet param seen clear")),
        "handler greet param seen: cleared of 1 value; its type is still set<Avatar>"
    );
    hear(&mut bot, janes("and again"));
    assert_eq!(answers(&mut bot), [hello(jane_id())]);
}

#[test]
fn a_text_every_handler_reads() {
    let script = "global last type string\n\
                  handler note event im:avatar\nhandler note action global last set $ev.text\nhandler note enable\n\
                  handler tell event request:tp\n\
                  handler tell action \"\n  accept $ev\n  im $ev.sender $globals.last\n\"\n";
    let mut bot = handling(full(), script);
    hear(&mut bot, janes("see you at eight"));
    assert_eq!(acted(&mut bot), ["note on im:avatar"]);
    assert_eq!(ok(&mut bot, &line("global last show")), "last\tstring\tsee you at eight");
    // `tell` reads it: with a value there, it is enabled.
    ok(&mut bot, &line("handler tell enable"));
    hear(&mut bot, teleport_offer(john_id(), "John Roe", 1));
    // The message goes once the avatar has arrived.
    bot.commands_mut().arrived("Elsewhere");
    pass(&mut bot, Instant::now());
    assert_eq!(answers(&mut bot), [(john_id(), "see you at eight".to_string())]);
}

#[test]
fn a_set_of_the_handler_depended_on() {
    let script = format!(
        "{GREETED_ONCE}handler greet:seen event sent:im\n\
         handler greet:seen action handler parent param seen add $ev.to\nhandler greet:seen enable\n"
    );
    let mut bot = handling(full(), &script);
    ok(&mut bot, &format!("im\t{}\tone moment", jane_id()));
    assert_eq!(plain(&mut bot), [(jane_id(), "one moment".to_string())]);
    assert_eq!(acted(&mut bot), ["greet:seen on sent:im"]);
    assert_eq!(
        ok(&mut bot, &line("handler greet param seen show")),
        format!("seen\tset<Avatar>\t1\n{}", jane_id())
    );
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), []);
}

#[test]
fn a_parameter_of_the_handler_depended_on_changed_between_two_firings() {
    let script = "handler greet event im:avatar\nhandler greet param message type string\n\
                  handler greet param message set Away\n\
                  handler greet filter add $ev.text == \"hi\"\n\
                  handler greet action im $ev.sender $params.message\nhandler greet enable\n\
                  handler greet:again event im:avatar\nhandler greet:again filter add $ev.text == \"again\"\n\
                  handler greet:again action im $ev.sender $parent.params.message\nhandler greet:again enable\n";
    let mut bot = handling(full(), script);
    hear(&mut bot, janes("again"));
    assert_eq!(answers(&mut bot), [(jane_id(), "Away".to_string())]);
    ok(&mut bot, &line("handler greet param message set Back at eight"));
    hear(&mut bot, johns("again"));
    assert_eq!(answers(&mut bot), [(john_id(), "Back at eight".to_string())]);
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), [(jane_id(), "Back at eight".to_string())]);
}

#[test]
fn the_pause_helper_is_answered_with_parent() {
    let script = "handler greet event im:avatar\nhandler greet action im $ev.sender hello\n\
                  handler greet pause period 2h\nhandler greet pause key $ev.sender\n";
    let mut bot = handling(full(), script);
    let made = ok(&mut bot, &line("handler greet pause on sent:im $ev.to"));
    assert!(made.ends_with("handler parent pause start $ev.to"), "{made}");
    ok(&mut bot, &line("handler greet enable"));
    ok(&mut bot, &format!("im\t{}\tone moment", jane_id()));
    assert_eq!(acted(&mut bot), ["greet:pause on sent:im"]);
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), []);
}

#[test]
fn a_tried_command_held_back_by_rlv_and_the_write_after_it() {
    let script = "handler greet event im:avatar\nhandler greet param seen type set<Avatar>\n\
                  handler greet action \"\n  try im $ev.sender hello\n  handler this param seen add $ev.sender\n\"\n\
                  handler greet enable\n";
    let mut bot = handling(rlv_on(), script);
    says(&mut bot, &collar(), "@sendim=n");
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), []);
    assert_eq!(
        ok(&mut bot, &line("handler greet param seen show")),
        format!("seen\tset<Avatar>\t1\n{}", jane_id())
    );
}

#[test]
fn a_startup_script_with_a_word_of_an_action_outside_one_stops_the_bot() {
    let head = |text: &str| {
        let mut bot = rslbot(Config {
            startup: script(text),
            ..full()
        });
        bot.startup_head(Instant::now()).unwrap_err()
    };
    let error = head("handler greet event im:avatar\nhandler this event im\n");
    assert_eq!(error.line, 2);
    assert!(error.reason.starts_with("`this` names no handler here"), "{}", error.reason);
    let error = head("handler greet event im:avatar\nhandler greet action handler parent pause reset\n");
    assert_eq!(error.line, 2);
    assert!(
        error
            .reason
            .contains("`parent` is the handler that `greet` depends on, and `greet` depends on no handler"),
        "{}",
        error.reason
    );
    let error = head(
        "handler greet event im:avatar\nhandler greet param seen type set<Avatar>\n\
         handler greet action handler this param seen delete\n",
    );
    assert_eq!(error.line, 3);
    for word in ["`set VALUE...`", "`add VALUE...`", "`remove VALUE...`", "`clear`"] {
        assert!(error.reason.contains(word), "{word}: {}", error.reason);
    }
}
