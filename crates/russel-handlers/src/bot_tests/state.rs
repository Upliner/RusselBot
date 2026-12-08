//! `$me.state` and `$me.online` driven through a bot with the handlers of
//! `russel_handlers::all` on a stand-in for the simulator: a test on the
//! region acts where it names and not after a teleport, a lost session
//! is told from the login that follows, how the avatar sits follows a
//! sit and a stand, and the README's example does what it says.

use super::movement::{arrive, seat, teleported, HERE};
use super::requests::readme_block;
use super::{acted, answers, handling, jane_id, janes};
use russel_core::bot::testing::{asked, hear, looks, send, Around};
use russel_core::config::testing::full;
use russel_core::persist;
use russel_protocol::session::SessionEvent;
use uuid::Uuid;

fn bench() -> Uuid {
    Uuid::from_bytes([0xbe; 16])
}

/// The texts of the automatic messages sent to Jane since the last look.
fn to_jane(bot: &mut russel_core::bot::Bot) -> Vec<String> {
    let answers = answers(bot);
    assert!(answers.iter().all(|(to, _)| *to == jane_id()), "{answers:?}");
    answers.into_iter().map(|(_, text)| text).collect()
}

#[test]
fn a_test_on_the_region_acts_where_it_names() {
    let mut bot = handling(
        full(),
        "handler where event im:avatar\n\
         handler where filter add $me.state.region == Target\n\
         handler where action im $ev.sender $me.state.region\n\
         handler where enable",
    );
    arrive(&mut bot, "Target");
    asked(&mut bot);
    hear(&mut bot, janes("where are you?"));
    assert_eq!(to_jane(&mut bot), ["Target"]);
    assert_eq!(acted(&mut bot), ["where on im:avatar"]);
    // The stand-in moves the avatar to another region.
    teleported(&mut bot, "Home");
    asked(&mut bot);
    bot.take_handler_lines();
    hear(&mut bot, janes("where are you?"));
    assert_eq!(to_jane(&mut bot), [] as [String; 0]);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
}

#[test]
fn a_lost_session_is_told_from_the_login_that_follows() {
    let mut bot = handling(
        full(),
        "handler gone event session\n\
         handler gone filter add $me.online == false\n\
         handler gone filter add $me.state is null\n\
         handler gone action try say gone\n\
         handler gone enable",
    );
    arrive(&mut bot, "Target");
    asked(&mut bot);
    assert_eq!(acted(&mut bot), [] as [String; 0], "the login is no lost session");
    // The session is lost: there is none, and no state.
    bot.grid_mut().offline = true;
    looks(&mut bot, None);
    hear(&mut bot, SessionEvent::Lost("You have been logged off the grid: bye".to_string()));
    assert_eq!(acted(&mut bot), ["gone on session:lost"]);
    // The login that follows.
    bot.grid_mut().offline = false;
    arrive(&mut bot, "Target");
    assert_eq!(acted(&mut bot), [] as [String; 0]);
}

#[test]
fn how_the_avatar_sits_follows_a_sit_and_a_stand() {
    let script: Vec<String> = ["object", "ground", "none"]
        .iter()
        .flat_map(|how| {
            [
                format!("handler {how} event im:avatar"),
                format!("handler {how} filter add $me.state.sitting == {how}"),
                format!("handler {how} action im $ev.sender {how}"),
                format!("handler {how} enable"),
            ]
        })
        .collect();
    let mut bot = handling(full(), &script.join("\n"));
    arrive(&mut bot, "Target");
    asked(&mut bot);
    hear(&mut bot, janes("how do you sit?"));
    assert_eq!(to_jane(&mut bot), ["none"]);
    // A sit on a prim.
    send(&mut bot, &format!("sit\t{}", bench()));
    asked(&mut bot);
    seat(&mut bot, "Target", bench());
    hear(&mut bot, janes("how do you sit?"));
    assert_eq!(to_jane(&mut bot), ["object"]);
    // A stand.
    send(&mut bot, "stand");
    asked(&mut bot);
    hear(&mut bot, SessionEvent::Standing);
    looks(&mut bot, Some(Around::standing("Target", HERE)));
    hear(&mut bot, janes("how do you sit?"));
    assert_eq!(to_jane(&mut bot), ["none"]);
    // A sit on the ground.
    send(&mut bot, "sit\tground");
    asked(&mut bot);
    let ground = Around {
        sitting: persist::Sitting::Ground,
        ..Around::standing("Target", HERE)
    };
    looks(&mut bot, Some(ground));
    hear(&mut bot, janes("how do you sit?"));
    assert_eq!(to_jane(&mut bot), ["ground"]);
}

#[test]
fn the_readmes_handlers_on_the_state_do_what_the_readme_says() {
    let lines = readme_block("startup = '''\nhandler home event im:avatar\n");
    assert_eq!(lines.len(), 11, "{lines:?}");
    let mut bot = handling(full(), &lines.join("\n"));
    // `home` tells where the avatar stands in Blue Lagoon; `high` waits
    // for a height above 100 metres.
    arrive(&mut bot, "Blue Lagoon");
    asked(&mut bot);
    hear(&mut bot, janes("where are you?"));
    assert_eq!(to_jane(&mut bot), ["Blue Lagoon"]);
    looks(&mut bot, Some(Around::standing("Blue Lagoon", [128.0, 128.0, 250.5])));
    hear(&mut bot, janes("where are you?"));
    assert_eq!(to_jane(&mut bot), ["Blue Lagoon", "above the floor"]);
    // Seated, `home` does not answer; elsewhere, neither does.
    seat(&mut bot, "Blue Lagoon", bench());
    hear(&mut bot, janes("where are you?"));
    assert_eq!(to_jane(&mut bot), [] as [String; 0]);
    teleported(&mut bot, "Sandbox");
    asked(&mut bot);
    hear(&mut bot, janes("where are you?"));
    assert_eq!(to_jane(&mut bot), [] as [String; 0]);
}
