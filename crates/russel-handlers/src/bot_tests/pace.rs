//! Handlers for `state` driven through a bot with the handlers of
//! `russel_handlers::all` on a stand-in for the simulator: the operator's
//! sit on the ground, a state a handler brought about, a handler written
//! in Rust beside a scripted one with a pace, which the bot's deadline
//! follows, and a lost session.

use super::movement::{arrive, HERE};
use super::{acted, answers, handling};
use russel_core::bot::testing::{
    asked, attachments_due, bot_with, hear, looks, next_deadline, pass, recorded, requests_due, send, serve, Around,
};
use russel_core::bot::Bot;
use russel_core::commands::testing::{Call, FakeGrid};
use russel_core::config::testing::{full, script};
use russel_core::config::{Config, Persist};
use russel_core::handler::testing::recording;
use russel_core::persist;
use russel_protocol::session::SessionEvent;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Rig Owner, to whom the handlers here send their messages.
const OWNER: &str = "1a1a1a1a-1a1a-1a1a-1a1a-1a1a1a1a1a1a";

fn owner() -> Uuid {
    Uuid::parse_str(OWNER).unwrap()
}

/// The avatar sitting on the ground where it stood in `region`.
fn on_the_ground(region: &str) -> Around {
    Around {
        sitting: persist::Sitting::Ground,
        ..Around::standing(region, HERE)
    }
}

/// A pass of the main loop `seconds` after `start`.
fn after(bot: &mut Bot, start: Instant, seconds: u64) {
    pass(bot, start + Duration::from_secs(seconds));
}

#[test]
fn the_operators_sit_on_the_ground_hands_one_state_event() {
    let mut bot = handling(
        full(),
        "handler ground event state\n\
         handler ground filter add $ev.state.sitting == ground\n\
         handler ground action try say ground\n\
         handler ground enable\n\
         handler all event state\n\
         handler all action try say moved\n\
         handler all enable",
    );
    arrive(&mut bot, "Target");
    let start = Instant::now();
    asked(&mut bot);
    // The login is the first event either is handed.
    assert_eq!(acted(&mut bot), ["all on state"]);
    send(&mut bot, "sit\tground");
    assert_eq!(asked(&mut bot), [Call::SitGround]);
    looks(&mut bot, Some(on_the_ground("Target")));
    // Within the pace of the login's event: handed when it has passed.
    after(&mut bot, start, 1);
    assert_eq!(acted(&mut bot), ["ground on state", "all on state"]);
    after(&mut bot, start, 5);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
}

#[test]
fn a_state_a_handler_brought_about() {
    // Scenario "A state a handler brought about" of "What an action
    // causes".
    let mut bot = handling(
        full(),
        &format!(
            "handler up event state\n\
             handler up filter add $ev.state.sitting == ground\n\
             handler up action stand\n\
             handler up enable\n\
             handler seen event state\n\
             handler seen filter add $ev.old.sitting == ground\n\
             handler seen action im {OWNER} up\n\
             handler seen enable"
        ),
    );
    arrive(&mut bot, "Target");
    let start = Instant::now();
    asked(&mut bot);
    send(&mut bot, "sit\tground");
    asked(&mut bot);
    looks(&mut bot, Some(on_the_ground("Target")));
    after(&mut bot, start, 1);
    // `up` stands the avatar up.
    assert_eq!(acted(&mut bot), ["up on state"]);
    assert_eq!(asked(&mut bot), [Call::Stand]);
    hear(&mut bot, SessionEvent::Standing);
    looks(&mut bot, Some(Around::standing("Target", HERE)));
    after(&mut bot, start, 2);
    // `seen` is handed the event of that stand and Rig Owner receives
    // `up`; `up` is handed it too, and does not act on it.
    assert_eq!(acted(&mut bot), ["seen on state"]);
    assert_eq!(answers(&mut bot), [(owner(), "up".to_string())]);
    after(&mut bot, start, 10);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
}

#[test]
fn a_handler_written_in_rust_is_handed_every_event_and_a_scripted_one_its_pace() {
    let config = Config {
        startup: script(
            "handler slow event state\n\
             handler slow rate pace 1m\n\
             handler slow action try say moved\n\
             handler slow enable",
        ),
        // No seat is held, which the bot would wait to be seated on.
        sit: None,
        persist: Persist::Off,
        ..full()
    };
    let mut handlers = crate::all(&config);
    let (handler, got) = recording("rust", &["state"]);
    handlers.push(handler);
    let mut bot = bot_with(config, handlers);
    bot.set_grid(FakeGrid::default());
    bot.startup_head(Instant::now()).unwrap();
    serve(&mut bot, Instant::now());
    let before = Instant::now();
    arrive(&mut bot, "Target");
    let handed = Instant::now();
    asked(&mut bot);
    assert_eq!(acted(&mut bot), ["slow on state"]);
    // Three more states, within a minute.
    for x in [129.0, 130.0, 131.0] {
        looks(&mut bot, Some(Around::standing("Target", [x, 128.0, 25.0])));
    }
    let states = got.events().iter().filter(|event| event.name() == "state").count();
    assert_eq!(states, 4);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    // The bot wakes when it is next to look at something, and its
    // commands and handlers go on, as in its main loop, until `slow`
    // acts: when its pace has passed.
    let minute = Duration::from_secs(60);
    let mut wakes = 0;
    let woke = loop {
        wakes += 1;
        assert!(wakes < 100, "the bot does not get on");
        let wake = next_deadline(&bot).expect("a deadline");
        assert!(wake <= handed + minute, "{:?}", wake - before);
        requests_due(&mut bot, wake);
        attachments_due(&mut bot, wake);
        recorded(&mut bot);
        pass(&mut bot, wake);
        if !acted(&mut bot).is_empty() {
            break wake;
        }
    };
    assert!(before + minute <= woke, "{:?}", woke - before);
    assert_eq!(got.events(), []);
}

#[test]
fn a_lost_session_hands_one_event_without_a_state() {
    let mut bot = handling(
        full(),
        "handler gone event state\n\
         handler gone filter add $ev.state is null\n\
         handler gone action try say gone\n\
         handler gone enable",
    );
    arrive(&mut bot, "Target");
    let start = Instant::now();
    asked(&mut bot);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    bot.grid_mut().offline = true;
    looks(&mut bot, None);
    hear(&mut bot, SessionEvent::Lost("You have been logged off the grid: bye".to_string()));
    after(&mut bot, start, 1);
    assert_eq!(acted(&mut bot), ["gone on state"]);
    after(&mut bot, start, 10);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
}
