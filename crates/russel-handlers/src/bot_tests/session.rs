//! The avatar's own events driven through a bot with the handlers of
//! `russel_handlers::all` on a stand-in for the simulator: a handler for a
//! lost session that cannot send, a word to a new friend, a welcome back
//! that pauses for an hour, a restart told to the operator, an arrival a
//! handler's acceptance caused, which they do not hear, and the many
//! friends of a login meeting a handler's rate limit. The README's
//! examples are among the scripts.

use super::requests::readme_block;
use super::{acted, answers, handling, jane_id, teleport_offer};
use russel_core::bot::testing::{asked, hear, hear_at, ok};
use russel_core::bot::Bot;
use russel_core::commands::{self, testing::Call};
use russel_core::config::testing::full;
use russel_protocol::friends::{Friends, SEE_ONLINE};
use russel_protocol::session::SessionEvent;
use std::time::{Duration, Instant};
use uuid::Uuid;

const RIG_OWNER: Uuid = Uuid::from_bytes([0x0E; 16]);

/// A bot on a simulator that takes everything, in `Target`, with the
/// lines of `script`; what they wrote is not what a test looks for.
fn bot(script: &[&str]) -> Bot {
    let mut bot = handling(full(), &script.join("\n"));
    hear(&mut bot, SessionEvent::RegionEntered("Target".to_string()));
    finds_rig_owner(&mut bot);
    bot.take_handler_lines();
    commands::take_log();
    asked(&mut bot);
    bot
}

/// The grid finds `Rig Owner`, whom an `im` of an action asked for.
fn finds_rig_owner(bot: &mut Bot) {
    let calls = std::mem::take(&mut bot.grid_mut().calls);
    let queries: Vec<Uuid> = calls
        .iter()
        .filter_map(|call| match call {
            Call::Find(query, name) if name == "rig owner" => Some(*query),
            _ => None,
        })
        .collect();
    bot.grid_mut().calls = calls.into_iter().filter(|call| !matches!(call, Call::Find(..))).collect();
    for query in queries {
        bot.avatars_found(query, &[(RIG_OWNER, "Rig Owner".into())], Instant::now());
    }
}

/// The instant messages sent to Rig Owner since the last look.
fn to_rig_owner(bot: &mut Bot) -> Vec<String> {
    let calls = std::mem::take(&mut bot.grid_mut().calls);
    calls
        .into_iter()
        .filter_map(|call| match call {
            Call::Im(to, text) | Call::AutoIm(to, text) if to == RIG_OWNER => Some(text),
            _ => None,
        })
        .collect()
}

fn ann() -> Uuid {
    Uuid::from_bytes([0xa1; 16])
}

/// The simulator's notice that these avatars came online, as the session
/// raises it.
fn online(bot: &mut Bot, ids: &[Uuid], now: Instant) {
    for event in bot.grid_mut().notice_online(ids) {
        hear_at(bot, event, now);
    }
}

fn offline(bot: &mut Bot, ids: &[Uuid], now: Instant) {
    for event in bot.grid_mut().notice_offline(ids) {
        hear_at(bot, event, now);
    }
}

// ---------------------------------------------------------------- session

#[test]
fn a_handler_for_a_lost_session_has_nothing_to_send_with() {
    // Scenario "Nothing to send with" of "Session events".
    let mut bot = bot(&[
        "handler lost event session:lost",
        "handler lost action im \"Rig Owner\" lost",
        "handler lost enable",
    ]);
    // Whatever the session sent with is gone.
    bot.grid_mut().offline = true;
    hear(&mut bot, SessionEvent::Lost("You have been logged off the grid: bye".to_string()));
    // The line the README quotes.
    assert_eq!(
        bot.take_handler_lines(),
        [
            "handler lost: acting on session:lost",
            "handler lost: im Rig Owner lost refused: the avatar is not connected to a region"
        ]
    );
    assert_eq!(to_rig_owner(&mut bot), [] as [String; 0]);
    // The handler stays enabled.
    assert_eq!(ok(&mut bot, "handler\tlist"), "lost\tsession:lost\tenabled");
}

#[test]
fn a_line_after_each_login() {
    // The README's example: a line of local chat after each login, and
    // none after another arrival.
    let lines = readme_block("startup = '''\nhandler hello event session:login\n");
    assert_eq!(lines.len(), 3, "{lines:?}");
    let mut bot = handling(full(), &lines.join("\n"));
    hear(&mut bot, SessionEvent::RegionEntered("Target".to_string()));
    assert_eq!(asked(&mut bot), [Call::Say(0, commands::SAY, "back in Target".to_string())]);
    hear(&mut bot, SessionEvent::RegionLeft { worn: Vec::new() });
    hear(&mut bot, SessionEvent::RegionEntered("Home".to_string()));
    assert_eq!(asked(&mut bot), []);
    hear(&mut bot, SessionEvent::Lost("kicked".to_string()));
    hear(&mut bot, SessionEvent::RegionEntered("Home".to_string()));
    assert_eq!(asked(&mut bot), [Call::Say(0, commands::SAY, "back in Home".to_string())]);
}

// ---------------------------------------------------------------- friends

#[test]
fn a_new_friend_is_thanked() {
    // Scenario "A word to a new friend" of "Friendship events".
    let mut bot = bot(&[
        "handler thanks event friend:begun",
        "handler thanks action im $ev.avatar \"Thank you\"",
        "handler thanks enable",
    ]);
    hear(&mut bot, SessionEvent::FriendshipBegun(ann()));
    assert_eq!(answers(&mut bot), [(ann(), "Thank you".to_string())]);
    assert_eq!(acted(&mut bot), ["thanks on friend:begun"]);
}

#[test]
fn a_friend_is_welcomed_back_once_an_hour() {
    // Scenario "Welcome back" of "Friend status events", as the README
    // writes it.
    let lines = readme_block("startup = '''\nhandler welcome event friend:online\n");
    assert_eq!(lines.len(), 5, "{lines:?}");
    let mut bot = bot(&lines);
    bot.grid_mut().friends = Friends::new(&[(jane_id(), SEE_ONLINE), (ann(), SEE_ONLINE)]);
    let start = Instant::now();
    online(&mut bot, &[jane_id()], start);
    assert_eq!(answers(&mut bot), [(jane_id(), "Welcome back".to_string())]);
    // Jane logs out and in again within the hour; Ann has her own pause.
    let later = start + Duration::from_secs(20 * 60);
    offline(&mut bot, &[jane_id()], later);
    online(&mut bot, &[jane_id(), ann()], later);
    assert_eq!(answers(&mut bot), [(ann(), "Welcome back".to_string())]);
    // After the hour, again.
    let hour = start + Duration::from_secs(61 * 60);
    offline(&mut bot, &[jane_id()], hour);
    online(&mut bot, &[jane_id()], hour);
    assert_eq!(answers(&mut bot), [(jane_id(), "Welcome back".to_string())]);
}

#[test]
fn the_friends_online_at_a_login_meet_a_handlers_rate_limit() {
    // 51 friends online at a login fire 51 `friend:online` events: a
    // handler that acts on each is disabled by its rate limit.
    let mut bot = bot(&[
        "handler count event friend:online",
        "handler count action handler count pause reset",
        "handler count enable",
    ]);
    let friends: Vec<Uuid> = (1..=51u8).map(|n| Uuid::from_bytes([n; 16])).collect();
    let rights: Vec<(Uuid, i32)> = friends.iter().map(|id| (*id, SEE_ONLINE)).collect();
    bot.grid_mut().friends = Friends::new(&rights);
    online(&mut bot, &friends, Instant::now());
    let lines = bot.take_handler_lines();
    let acting = lines.iter().filter(|line| line.contains(": acting on friend:online")).count();
    assert_eq!(acting, 50, "{lines:?}");
    assert!(
        lines
            .last()
            .unwrap()
            .starts_with("handler count: disabled by its rate limit of 50 in 1m"),
        "{lines:?}"
    );
    assert_eq!(
        ok(&mut bot, "handler\tlist"),
        "count\tfriend:online\tdisabled by its rate limit of 50 in 1m"
    );
}

// ------------------------------------------------------------------ alert

#[test]
fn a_restart_is_told_to_the_operators_account() {
    // Scenario "A restart is announced" of "Alert events", as the README
    // writes it.
    let lines = readme_block("startup = '''\nhandler restart event alert\n");
    assert_eq!(lines.len(), 4, "{lines:?}");
    let mut bot = bot(&lines);
    hear(&mut bot, SessionEvent::Alert("There is no suitable surface to sit on".to_string()));
    let text = "The region you are in now is about to restart. If you stay in this region you will be logged out.";
    hear(&mut bot, SessionEvent::Alert(text.to_string()));
    finds_rig_owner(&mut bot);
    assert_eq!(to_rig_owner(&mut bot), [text]);
    assert_eq!(acted(&mut bot), ["restart on alert"]);
}

// ------------------------------------------------- what an action causes

#[test]
fn an_arrival_a_handler_caused_is_held_back_from_the_scripted_handlers() {
    // Scenario "An arrival a handler caused" of `event-handlers`, "What
    // an action causes": the arrival of a teleport offer a handler
    // accepted is no scripted handler's; the operator's is.
    let mut bot = bot(&[
        "handler tp event request:tp",
        "handler tp action accept $ev",
        "handler tp enable",
        "handler gone event region:left",
        "handler gone action handler gone pause reset",
        "handler gone enable",
        "handler arrived event region:entered",
        "handler arrived action im \"Rig Owner\" $ev.region",
        "handler arrived enable",
    ]);
    hear(&mut bot, teleport_offer(jane_id(), "Jane Doe", 1));
    assert_eq!(asked(&mut bot), [Call::AcceptTp(Uuid::from_bytes([1; 16]))]);
    assert_eq!(acted(&mut bot), ["tp on request:tp"]);
    hear(&mut bot, SessionEvent::RegionLeft { worn: Vec::new() });
    hear(&mut bot, SessionEvent::RegionEntered("Home".to_string()));
    finds_rig_owner(&mut bot);
    assert_eq!(to_rig_owner(&mut bot), [] as [String; 0]);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    // The operator's teleport is heard.
    let _ = russel_core::bot::testing::send(&mut bot, "tp\t128\t128\t25\tTarget");
    hear(&mut bot, SessionEvent::RegionLeft { worn: Vec::new() });
    hear(&mut bot, SessionEvent::RegionEntered("Target".to_string()));
    finds_rig_owner(&mut bot);
    assert_eq!(to_rig_owner(&mut bot), ["Target"]);
    assert_eq!(acted(&mut bot), ["gone on region:left", "arrived on region:entered"]);
}
