//! `find()`, `find_quick()` and `count()` of `$nearby.avatars` driven
//! through a bot with the handlers of `russel_handlers::all` on a
//! stand-in for the simulator: the names of the region asked for once,
//! a search that finds nobody, the names that do not come, the search
//! that asks for nothing, and the count as a text.

use super::{handling, jane_id, john_id, johns};
use russel_core::avatars::Seen;
use russel_core::bot::testing::{asked, hear_at, name_lookups, pass};
use russel_core::bot::Bot;
use russel_core::commands::testing::Call;
use russel_core::config::testing::full;
use russel_core::msglog::NAME_WAIT;
use russel_protocol::names::Names;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// The startup script of `fetch`, which sends the avatar a message names
/// `you are wanted`, where it is in the region.
const FETCH: &str = "handler fetch event im:avatar\n\
     handler fetch filter add ${nearby.avatars.find(name, $ev.text)} is not null\n\
     handler fetch action im ${nearby.avatars.find(name, $ev.text)} \"you are wanted\"\n\
     handler fetch enable\n";

fn janes_names() -> Names {
    Names {
        legacy: "Jane Doe".to_string(),
        display: "JD".to_string(),
    }
}

/// A bot on a stand-in whose simulator has listed Jane Doe in the
/// region, with the handlers `script` makes.
fn with_jane_nearby(script: &str) -> Bot {
    let mut bot = handling(full(), script);
    let grid = bot.grid_mut();
    grid.avatars = vec![Seen {
        id: jane_id(),
        position: [60.0, 20.0],
        height: None,
        hidden: false,
    }];
    grid.avatars_known = true;
    bot.take_handler_lines();
    bot
}

/// The messages sent since the last look: to whom, and the text.
fn sent(bot: &mut Bot) -> Vec<(Uuid, String)> {
    let calls = asked(bot);
    let sent = calls.into_iter().filter_map(|call| match call {
        Call::Im(to, text) | Call::AutoIm(to, text) => Some((to, text)),
        _ => None,
    });
    sent.collect()
}

/// The avatars whose names the bot asked the grid for since the last
/// look, but the sender, whose names the message log asks for with every
/// message.
fn names_asked(bot: &mut Bot) -> Vec<Uuid> {
    name_lookups(bot).into_iter().filter(|id| *id != john_id()).collect()
}

/// The lines of the operator log since the last look that tell of a
/// lookup that failed.
fn failures(bot: &mut Bot) -> Vec<String> {
    bot.take_handler_lines()
        .into_iter()
        .filter(|line| line.contains(": lookup of "))
        .collect()
}

#[test]
fn the_names_of_the_region_are_asked_for_once() {
    let mut bot = with_jane_nearby(FETCH);
    let now = Instant::now();
    hear_at(&mut bot, johns("Jane Doe"), now);
    assert_eq!(names_asked(&mut bot), [jane_id()], "her names are asked for");
    assert_eq!(sent(&mut bot), []);
    bot.names_resolved(vec![(jane_id(), janes_names())], vec![], now + Duration::from_secs(1));
    assert_eq!(sent(&mut bot), [(jane_id(), "you are wanted".to_string())]);
    assert_eq!(names_asked(&mut bot), [] as [Uuid; 0], "asked once");
    assert_eq!(failures(&mut bot), [] as [String; 0]);
    // The next message finds her names, and asks for nothing.
    hear_at(&mut bot, johns("Jane Doe"), now + Duration::from_secs(60));
    assert_eq!(sent(&mut bot), [(jane_id(), "you are wanted".to_string())]);
    assert_eq!(names_asked(&mut bot), [] as [Uuid; 0]);
}

#[test]
fn nobody_here_sends_nothing() {
    let mut bot = with_jane_nearby(FETCH);
    let now = Instant::now();
    hear_at(&mut bot, johns("Nobody Here"), now);
    bot.names_resolved(vec![(jane_id(), janes_names())], vec![], now + Duration::from_secs(1));
    assert_eq!(sent(&mut bot), []);
    assert_eq!(failures(&mut bot), [] as [String; 0]);
}

#[test]
fn names_that_do_not_come_write_the_line_of_the_failed_lookup() {
    let mut bot = with_jane_nearby(FETCH);
    let now = Instant::now();
    hear_at(&mut bot, johns("Jane Doe"), now);
    assert_eq!(names_asked(&mut bot), [jane_id()]);
    pass(&mut bot, now + NAME_WAIT - Duration::from_millis(1));
    assert_eq!(failures(&mut bot), [] as [String; 0]);
    pass(&mut bot, now + NAME_WAIT);
    assert_eq!(sent(&mut bot), [], "the search is made without her names");
    let failed = failures(&mut bot);
    assert_eq!(failed.len(), 1, "{failed:?}");
    assert!(
        failed[0].starts_with("handler fetch: lookup of `${nearby.avatars.find(name, $ev.text)}` failed"),
        "{failed:?}"
    );
    assert!(failed[0].contains("within 5s"), "{failed:?}");
}

#[test]
fn find_quick_asks_for_nothing() {
    let script = FETCH.replace("find(", "find_quick(");
    let mut bot = with_jane_nearby(&script);
    let now = Instant::now();
    hear_at(&mut bot, johns("Jane Doe"), now);
    assert_eq!(names_asked(&mut bot), [] as [Uuid; 0]);
    assert_eq!(sent(&mut bot), [], "the bot does not have her names");
    // Once it has them, the search finds her as the event arrives.
    bot.names_resolved(vec![(jane_id(), janes_names())], vec![], now + Duration::from_secs(1));
    hear_at(&mut bot, johns("Jane Doe"), now + Duration::from_secs(2));
    assert_eq!(sent(&mut bot), [(jane_id(), "you are wanted".to_string())]);
    assert_eq!(failures(&mut bot), [] as [String; 0]);
}

#[test]
fn a_count_of_the_avatars_nearby_as_a_text() {
    let script = "handler here event im:avatar\n\
                  handler here action im $ev.sender $nearby.avatars.count().into<string>() here\n\
                  handler here enable\n";
    let mut bot = with_jane_nearby(script);
    hear_at(&mut bot, johns("how many?"), Instant::now());
    assert_eq!(sent(&mut bot), [(john_id(), "1 here".to_string())]);
}
