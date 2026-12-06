//! The placement driven through a bot that has the handlers `rslbot`
//! gives its bot: what `persist`, `home`, manual mode, the steps RLV
//! holds back, forced movements, the config's setting and the startup
//! script make of each other. The bot has no session: what the simulator
//! would tell comes as session events and as the avatar's surroundings,
//! and what the bot asks of it is written down by a stand-in.

use super::*;
use russel_core::bot::testing::{
    asked, bot_with, collar, command, hear, login_decision, looks, moved, ok, refused, run_script, says, script_is_over, script_waits,
    send, serve, Around,
};
use russel_core::bot::Bot;
use russel_core::commands::testing::{Call, FakeGrid};
use russel_core::config::testing::{bare, full, rlv_on, rules, script, OBJECT, PERSIST_CFG, PERSIST_CUR};
use russel_core::config::{RlvPersist, Sit};
use russel_core::handler::testing::{recording, Recording};
use russel_core::perms;
use russel_core::reconciler::Decision;
use russel_core::rlv::Issuer;
use russel_protocol::login::Start;
use russel_protocol::session::{self, SessionEvent, NOT_CONNECTED};

/// Where the avatar stands after it arrived somewhere.
const HERE: Vector3 = [128.0, 128.0, 25.0];
/// Where a seat puts it.
const SEATED: Vector3 = [129.33, 127.6, 26.45];

fn object() -> Uuid {
    Uuid::parse_str(OBJECT).unwrap()
}

fn bench() -> Uuid {
    Uuid::from_bytes([9; 16])
}

fn jane() -> Uuid {
    Uuid::from_bytes([2; 16])
}

/// Another object of the avatar's that sends RLV commands.
fn cage() -> Issuer {
    Issuer {
        id: Uuid::from_bytes([8; 16]),
        name: "Cage".to_string(),
        operator: false,
    }
}

fn at(region: &str, x: f32, y: f32, z: f32) -> Location {
    Location {
        region: region.to_string(),
        position: [x, y, z],
    }
}

fn later(seconds: u64) -> Instant {
    Instant::now() + Duration::from_secs(seconds)
}

/// A bot that has not logged in, with the handlers `rslbot` gives its
/// bot.
fn rslbot(config: Config) -> Bot {
    let handlers = crate::all(&config);
    bot_with(config, handlers)
}

/// The same with a recording handler after them, which is handed the
/// events of these names.
fn watched(config: Config, wants: &[&str]) -> (Bot, Recording) {
    let mut handlers = crate::all(&config);
    let (handler, got) = recording("watcher", wants);
    handlers.push(handler);
    (bot_with(config, handlers), got)
}

/// Puts the bot on a simulator that takes everything, carries out the
/// head of its startup script, and lets the handlers say what they have
/// to at the start.
fn start(bot: &mut Bot) {
    bot.set_grid(FakeGrid::default());
    bot.startup_head(Instant::now()).unwrap();
    serve(bot, Instant::now());
}

fn started(config: Config) -> Bot {
    let mut bot = rslbot(config);
    start(&mut bot);
    bot
}

/// The avatar arrives in `region`, after a login or a teleport from
/// another region, and stands at `position`.
fn arrive_at(bot: &mut Bot, region: &str, position: Vector3) {
    hear(bot, SessionEvent::RegionEntered(region.to_string()));
    looks(bot, Some(Around::standing(region, position)));
}

fn arrive(bot: &mut Bot, region: &str) {
    arrive_at(bot, region, HERE);
}

/// The simulator seats the avatar on `prim`, and says where the seat is.
fn seat(bot: &mut Bot, region: &str, prim: Uuid) {
    hear(bot, SessionEvent::Seated(session::Sat { prim, requested: None }));
    looks(bot, Some(Around::seated(region, prim, SEATED, true)));
}

/// The avatar is off its seat and stands at 128, 128, 25.
fn unseat(bot: &mut Bot, region: &str) {
    hear(bot, SessionEvent::Standing);
    looks(bot, Some(Around::standing(region, HERE)));
}

/// The session is lost.
fn lose(bot: &mut Bot) {
    hear(bot, SessionEvent::Lost("kicked".to_string()));
    looks(bot, None);
}

/// A bot whose avatar sits on the configured object in `Target`: the
/// config's setting has been applied.
fn in_place(config: Config) -> Bot {
    let mut bot = started(config);
    arrive(&mut bot, "Target");
    assert_eq!(asked(&mut bot), [Call::Sit(object())]);
    seat(&mut bot, "Target", object());
    bot.take_handler_lines();
    bot
}

/// A bot with RLV on, following or dropping forced movements, that holds
/// the config's chair and sits on it.
fn on_the_chair(follow: bool) -> Bot {
    in_place(Config {
        persist: PERSIST_CFG,
        rlv_persist: if follow { RlvPersist::Follow } else { RlvPersist::Drop },
        ..rlv_on()
    })
}

fn follower() -> Bot {
    on_the_chair(true)
}

fn held_chair() -> String {
    format!("Target/128/128/25 {OBJECT}")
}

fn sit_force(object: Uuid) -> String {
    format!("@sit:{object}=force")
}

// ------------------------------------------------- what the bot is told

#[test]
fn the_goal_follows_the_held_placement() {
    let held = |location: Option<Location>, sit| Placement { location, sit };
    let here = Some(at("Blue Lagoon", 1.0, 2.0, 3.0));
    let seats = [
        (SitState::Object(object()), Some(SeatGoal::Object)),
        (SitState::Ground, Some(SeatGoal::Ground)),
        (SitState::Stand, None),
        (SitState::Unchanged, None),
    ];
    for (sit, seat) in seats {
        // With a location: its region.
        let with = goal(&held(here.clone(), sit));
        assert_eq!((with.region.as_deref(), with.seat), (Some("Blue Lagoon"), seat));
        // Without one: no region, and every region will do.
        let without = goal(&held(None, sit));
        assert_eq!((without.region, without.seat), (None, seat));
    }
    // The login asks for the held location, whatever the config's start
    // says, and for that start while none is held.
    let config = Config {
        place: russel_core::config::Place::Home,
        ..bare()
    };
    let mut bot = started(config);
    assert_eq!(login_decision(&mut bot, Instant::now()), Decision::Login(Start::Home));
    ok(&mut bot, "persist\tBlue Lagoon/1/2/3\tstand");
    assert_eq!(login_decision(&mut bot, Instant::now()), Decision::Login(Start::Target));
}

#[test]
fn the_first_location_becomes_the_goal_of_a_config_without_one() {
    let bare = bare();
    let mut book = Book::new(Placement::of_config(&bare));
    assert_eq!(goal(book.held()).region, None);
    assert!(book.first_location(at("Home", 60.0, 70.0, 22.0)));
    assert_eq!(goal(book.held()).region.as_deref(), Some("Home"));
    // Through a bot: the first login tells where, and the bot is told
    // what is held from then on.
    let mut bot = started(Config {
        persist: PERSIST_CFG,
        ..bare
    });
    assert_eq!(bot.held().to_string(), "unknown stand");
    assert_eq!(login_decision(&mut bot, Instant::now()), Decision::Login(Start::Last));
    arrive_at(&mut bot, "Home", [60.0, 70.0, 22.0]);
    assert_eq!(bot.held().to_string(), "Home/60/70/22 stand");
    lose(&mut bot);
    assert_eq!(login_decision(&mut bot, later(11)), Decision::Login(Start::Target));
}

#[test]
fn a_config_without_a_position_holds_no_location_before_the_first_login() {
    let mut bot = started(bare());
    assert_eq!(
        ok(&mut bot, "status"),
        "connected: no\navatar: Sit Bot\npersist: unknown stand\nmode: holding"
    );
    assert_eq!(login_decision(&mut bot, Instant::now()), Decision::Login(Start::Last));
    // `cfg` is accepted all the same, and still waits for that login.
    assert_eq!(
        command(&mut bot, "persist\tcfg\tcfg"),
        Response::Ok(Some("unknown stand".to_string()))
    );
    assert_eq!(login_decision(&mut bot, Instant::now()), Decision::Login(Start::Last));
}

#[test]
fn the_placement_is_a_handler_and_the_bot_keeps_what_it_says() {
    let (mut bot, got) = watched(full(), &["placement", "placed", "moved:sit"]);
    // Before the first login the bot has been told what is held.
    start(&mut bot);
    let handed = got.events();
    assert!(
        matches!(&handed[..], [Event::Placement(change)] if change.mode == PlacementMode::Holding
            && change.location == Some(at("Target", 128.0, 128.0, 25.0))
            && change.sit == SitState::Object(object())),
        "{handed:?}"
    );
    assert_eq!(login_decision(&mut bot, Instant::now()), Decision::Login(Start::Target));
    // Its own sit is the handler's, and names it.
    arrive(&mut bot, "Target");
    assert_eq!(asked(&mut bot), [Call::Sit(object())]);
    let handed = got.events();
    assert!(
        matches!(&handed[..], [Event::Moved(moved)] if moved.by == SentBy::Handler
            && moved.handler.as_deref() == Some("placement")
            && moved.object == Some(object())),
        "{handed:?}"
    );
    // Seated: placed, and with no `persist` setting manual mode after it.
    seat(&mut bot, "Target", object());
    let handed = got.events();
    assert!(
        matches!(&handed[..], [Event::Placed { .. }, Event::Placement(change)] if change.mode == PlacementMode::Manual),
        "{handed:?}"
    );
    assert!(bot.is_manual());
    // `persist` is the handler's to answer, with the answer it always had.
    assert_eq!(ok(&mut bot, "persist\tcur\tstand"), "Target/129.33/127.6/26.45 stand");
    assert_eq!(asked(&mut bot), [Call::Stand]);
    assert_eq!(bot.held().to_string(), "Target/129.33/127.6/26.45 stand");
    assert!(!bot.is_manual());
    assert!(ok(&mut bot, "status").ends_with("persist: Target/129.33/127.6/26.45 stand\nmode: holding"));
}

// ------------------------------------------- persist without a session

#[test]
fn persist_while_disconnected_takes_values_that_need_no_simulator() {
    let mut bot = started(full());
    let answer = command(&mut bot, "persist\tBlue Lagoon/128/128/25\tground");
    assert_eq!(answer, Response::Ok(Some("Blue Lagoon/128/128/25 ground".to_string())));
    assert_eq!(bot.held().to_string(), "Blue Lagoon/128/128/25 ground");
    assert!(ok(&mut bot, "status").ends_with("persist: Blue Lagoon/128/128/25 ground\nmode: holding"));
    // Back to the config.
    let answer = command(&mut bot, "persist\tcfg\tcfg");
    assert_eq!(answer, Response::Ok(Some(format!("Target/128/128/25 {OBJECT}"))));
    assert_eq!(bot.held().location, Some(at("Target", 128.0, 128.0, 25.0)));
    assert_eq!(login_decision(&mut bot, Instant::now()), Decision::Login(Start::Target));
    // Nothing was asked of the simulator.
    assert_eq!(asked(&mut bot), []);
}

#[test]
fn persist_of_current_values_is_refused_while_disconnected() {
    let mut bot = started(full());
    command(&mut bot, "stand");
    asked(&mut bot);
    assert!(bot.is_manual());
    for line in ["persist", "persist\tcur", "persist\tcfg\tcur", "persist\tcur\tstand"] {
        assert_eq!(command(&mut bot, line), Response::Error(NOT_CONNECTED.to_string()), "{line}");
    }
    // Nothing changed: not the placement, not the mode.
    assert_eq!(bot.held(), &Placement::of_config(&full()));
    assert!(bot.is_manual());
    assert!(ok(&mut bot, "status").ends_with(&format!("persist: {}\nmode: manual", held_chair())));
}

#[test]
fn malformed_persist_arguments_change_nothing() {
    let mut bot = started(full());
    command(&mut bot, "stand");
    let Response::Error(reason) = command(&mut bot, "persist\tTarget/128/128\tstand") else {
        panic!("accepted")
    };
    assert!(
        reason.contains("Target/128/128") && reason.contains("<region>/<x>/<y>/<z>"),
        "{reason}"
    );
    let Response::Error(reason) = command(&mut bot, "persist\tcfg\tchair") else {
        panic!("accepted")
    };
    assert!(reason.contains("chair") && reason.contains("unchanged"), "{reason}");
    // Too many arguments do not get as far as the bot.
    assert!(Request::decode(b"persist\tTarget/128/128/25\tstand\tnow")
        .unwrap_err()
        .contains("`persist`"));
    assert_eq!(bot.held(), &Placement::of_config(&full()));
    assert!(bot.is_manual());
}

#[test]
fn home_returns_to_the_last_persist_or_else_to_the_config() {
    let mut bot = started(full());
    command(&mut bot, "stand");
    assert!(bot.is_manual());
    // No persist yet: the config placement.
    assert_eq!(command(&mut bot, "home"), Response::Ok(Some(format!("Target/128/128/25 {OBJECT}"))));
    assert!(!bot.is_manual());
    // After a persist: that one, also from manual mode.
    command(&mut bot, "persist\tBlue Lagoon/10/20/30\tunchanged");
    command(&mut bot, "stand");
    assert!(bot.is_manual());
    assert_eq!(
        command(&mut bot, "home"),
        Response::Ok(Some("Blue Lagoon/10/20/30 unchanged".to_string()))
    );
    assert!(!bot.is_manual());
    assert_eq!(bot.held().sit, SitState::Unchanged);
    assert_eq!(bot.held().location, Some(at("Blue Lagoon", 10.0, 20.0, 30.0)));
}

#[test]
fn a_persist_or_home_command_replaces_the_configs_persist() {
    for line in ["home", "persist\tcfg\tcfg"] {
        // No `persist` setting: without the command the bot would go to
        // manual mode once the avatar is in place.
        let mut bot = started(full());
        assert!(matches!(command(&mut bot, line), Response::Ok(_)));
        arrive(&mut bot, "Target");
        seat(&mut bot, "Target", object());
        assert!(!bot.is_manual(), "{line}");
        let lines = bot.take_handler_lines();
        assert!(!lines.iter().any(|line| line.contains("`persist` is off")), "{lines:?}");
    }
    // A refused one does not.
    let mut bot = started(Config {
        persist: PERSIST_CUR,
        ..full()
    });
    assert!(matches!(command(&mut bot, "persist"), Response::Error(_)));
    arrive(&mut bot, "Target");
    seat(&mut bot, "Target", object());
    assert!(bot.take_handler_lines().contains(&"config: persist cur cur".to_string()));
    assert_eq!(bot.held().to_string(), format!("Target/129.33/127.6/26.45 {OBJECT}"));
}

#[test]
fn status_persist_and_home_answer_as_they_did_before_the_placement_was_a_handler() {
    let mut bot = started(full());
    assert_eq!(
        ok(&mut bot, "status"),
        format!("connected: no\navatar: Sit Bot\npersist: Target/128/128/25 {OBJECT}\nmode: holding")
    );
    assert_eq!(ok(&mut bot, "persist\tTarget/128/128.5/25\tground"), "Target/128/128.5/25 ground");
    assert_eq!(ok(&mut bot, "persist\tcfg\tunchanged"), "Target/128/128/25 unchanged");
    assert_eq!(ok(&mut bot, "home"), "Target/128/128/25 unchanged");
    assert_eq!(refused(&mut bot, "persist"), NOT_CONNECTED);
    command(&mut bot, "stand");
    assert_eq!(
        ok(&mut bot, "status"),
        "connected: no\navatar: Sit Bot\npersist: Target/128/128/25 unchanged\nmode: manual"
    );
    // Through a module, the same handler answers.
    let (reply, answer) = std::sync::mpsc::channel();
    let event = russel_core::event::Event::Control {
        request: Request::Home,
        reply,
    };
    bot.handle(event);
    assert_eq!(answer.try_recv(), Ok(Response::Ok(Some("Target/128/128/25 unchanged".to_string()))));
}

// ----------------------------------------------- steps and restrictions

#[test]
fn an_exempt_persist_exempts_the_way_to_what_it_holds() {
    let mut bot = started(rlv_on());
    says(&mut bot, &collar(), "@tploc=n");
    arrive(&mut bot, "Home");
    // Held back, and said once.
    assert_eq!(asked(&mut bot), []);
    serve(&mut bot, later(60));
    let lines = bot.take_handler_lines();
    let held_back: Vec<&String> = lines.iter().filter(|line| line.contains("holding back")).collect();
    assert_eq!(held_back.len(), 1, "{lines:?}");
    assert!(
        held_back[0].starts_with("rlv: holding back the teleport to \"Target\": tploc, held by Collar"),
        "{lines:?}"
    );
    // An ordinary `home` changes nothing about that.
    ok(&mut bot, "home");
    assert_eq!(asked(&mut bot), []);
    // The one command an override exempts: the steps towards what it
    // holds are held to nothing.
    ok(&mut bot, "rlv\tmode\toverride");
    ok(&mut bot, "home");
    assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: on\n"));
    assert_eq!(asked(&mut bot), [Call::Teleport("Target".to_string(), HERE)]);
    assert!(bot
        .take_handler_lines()
        .contains(&"rlv: no longer holding back the teleport to \"Target\"".to_string()));
    // The persist override setting lets the handler's own steps through,
    // and says so.
    let mut bot = started(rlv_on());
    says(&mut bot, &collar(), "@tploc=n");
    ok(&mut bot, "rlv\tpersist\toverride\ttp");
    arrive(&mut bot, "Home");
    assert_eq!(asked(&mut bot), [Call::Teleport("Target".to_string(), HERE)]);
    let lines = bot.take_handler_lines();
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("rlv: the teleport to \"Target\" goes ahead although tploc")
                && line.ends_with("persist override tp")),
        "{lines:?}"
    );
    // The operator's own command is not covered by it.
    assert!(refused(&mut bot, "tp\t128\t128\t25\tElsewhere").contains("tploc"));
}

#[test]
fn a_seat_the_simulator_has_not_described_is_looked_for_and_sat_on_once_it_is() {
    let mut bot = started(Config {
        persist: PERSIST_CFG,
        ..rlv_on()
    });
    says(&mut bot, &collar(), "@sittp:20=n");
    arrive(&mut bot, "Target");
    // The scan is asked for, once.
    assert_eq!(asked(&mut bot), [Call::LookFor(object())]);
    serve(&mut bot, later(1));
    assert_eq!(asked(&mut bot), []);
    // Described 2 metres away: seated at once.
    let thing = session::Thing {
        placement: session::Placement::InWorld,
        prims: vec![object()],
        distance: Some(2.0),
    };
    bot.grid_mut().things.push((object(), thing));
    hear(&mut bot, SessionEvent::Described(object()));
    assert_eq!(asked(&mut bot), [Call::Sit(object())]);
    let lines = bot.take_handler_lines();
    assert!(lines
        .iter()
        .any(|line| line.starts_with(&format!("rlv: holding back the sit on {OBJECT}: sittp"))));
    assert!(
        lines.contains(&format!("rlv: no longer holding back the sit on {OBJECT}")),
        "{lines:?}"
    );
}

// --------------------------------------------------- forced movements

#[test]
fn a_followed_sit_that_cannot_be_persisted_changes_nothing() {
    // Between logins the `sit` it is carried out as cannot be sent.
    let mut bot = rslbot(Config {
        rlv_persist: RlvPersist::Follow,
        ..rlv_on()
    });
    serve(&mut bot, Instant::now());
    let held = bot.held().clone();
    let reason = refused(&mut bot, &format!("rlv\tcmd\t{}", sit_force(bench())));
    assert!(reason.contains("not connected"), "{reason}");
    assert_eq!(bot.held(), &held);
    assert!(!bot.is_manual());
    // The config's setting is still to be applied, and not for RLV.
    bot.set_grid(FakeGrid::default());
    arrive(&mut bot, "Target");
    seat(&mut bot, "Target", object());
    assert!(bot.is_manual());
    assert!(bot
        .take_handler_lines()
        .contains(&"the avatar is in place and `persist` is off".to_string()));
}

#[test]
fn a_followed_sit_holds_the_seat_at_once() {
    let mut bot = follower();
    let sit = format!("sit:{}=force", bench());
    assert_eq!(ok(&mut bot, &format!("rlv\tcmd\t@{sit}")), format!("{sit}: ok"));
    // The forced sit is handed to the simulator as the `sit` it is.
    assert_eq!(asked(&mut bot), [Call::Sit(bench())]);
    // The seat is held with the place the avatar is at, and the bot
    // holds: it was not sent off by hand.
    assert_eq!(bot.held().to_string(), format!("Target/129.33/127.6/26.45 {}", bench()));
    assert!(!bot.is_manual());
    assert_eq!(bot.take_handler_lines(), [format!("rlv: following: persist cur {}", bench())]);
    // The handler does not give the same sit: it waits one sit delay.
    serve(&mut bot, later(4));
    assert_eq!(asked(&mut bot), []);
    // The seated position is persisted when the avatar sits there.
    hear(
        &mut bot,
        SessionEvent::Seated(session::Sat {
            prim: bench(),
            requested: Some(bench()),
        }),
    );
    looks(&mut bot, Some(Around::seated("Target", bench(), [131.0, 64.5, 23.0], true)));
    assert_eq!(bot.held().to_string(), format!("Target/131/64.5/23 {}", bench()));
    assert!(bot.take_handler_lines().contains(&"rlv: following: persist cur cur".to_string()));
    // `home` returns to it: each was a persist.
    command(&mut bot, "stand");
    assert_eq!(ok(&mut bot, "home"), format!("Target/131/64.5/23 {}", bench()));
}

#[test]
fn a_followed_sit_remembers_who_sent_it() {
    let mut bot = follower();
    says(&mut bot, &collar(), &sit_force(bench()));
    asked(&mut bot);
    // The collar's own restrictions do not hold the bot's steps towards
    // the seat it sent the avatar to; another object's do.
    says(&mut bot, &collar(), "@sit=n");
    seat(&mut bot, "Target", bench());
    unseat(&mut bot, "Target");
    serve(&mut bot, later(6));
    let lines = bot.take_handler_lines();
    assert_eq!(asked(&mut bot), [Call::Sit(bench())], "{lines:?}");
    // Another persist, and the operator taking over, end it.
    hear(&mut bot, SessionEvent::SitFailed("no room".to_string()));
    ok(&mut bot, "persist\tcur\tcur");
    bot.take_handler_lines();
    ok(&mut bot, &format!("persist\tcur\t{}", bench()));
    serve(&mut bot, later(6));
    assert_eq!(asked(&mut bot), []);
    let lines = bot.take_handler_lines();
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with(&format!("rlv: holding back the sit on {}: sit, held by Collar", bench()))),
        "{lines:?}"
    );
}

#[test]
fn a_followed_sit_that_waits_persists_nothing_until_its_seat_is_described() {
    let mut bot = follower();
    let held = bot.held().clone();
    // Another object's `sittp` holds the forced sit until the bench is
    // described: it is looked for, and nothing is persisted.
    says(&mut bot, &cage(), "@sittp:20=n");
    says(&mut bot, &collar(), &sit_force(bench()));
    assert_eq!(asked(&mut bot), [Call::LookFor(bench())]);
    assert_eq!(bot.held(), &held);
    // Another object described changes nothing.
    hear(&mut bot, SessionEvent::Described(Uuid::from_bytes([0x55; 16])));
    assert_eq!(bot.held(), &held);
    // The bench described: the sit is handed over, and held as a
    // followed sit from then on.
    let thing = session::Thing {
        placement: session::Placement::InWorld,
        prims: vec![bench()],
        distance: Some(3.0),
    };
    bot.grid_mut().things.push((bench(), thing));
    hear(&mut bot, SessionEvent::Described(bench()));
    assert_eq!(asked(&mut bot), [Call::Sit(bench())]);
    assert_eq!(bot.held().to_string(), format!("Target/129.33/127.6/26.45 {}", bench()));
    assert!(!bot.is_manual());
    // A session lost forgets what waited, and persists nothing.
    let mut bot = follower();
    says(&mut bot, &cage(), "@sittp:20=n");
    says(&mut bot, &collar(), &sit_force(bench()));
    lose(&mut bot);
    assert_eq!(bot.held(), &held);
}

#[test]
fn a_followed_sit_also_holds_for_a_bot_that_held_nothing() {
    let mut bot = follower();
    command(&mut bot, "stand");
    unseat(&mut bot, "Target");
    assert!(bot.is_manual());
    ok(&mut bot, &format!("rlv\tcmd\t{}", sit_force(bench())));
    assert!(!bot.is_manual());
    assert_eq!(bot.held().sit, SitState::Object(bench()));
    // The config has no `persist` setting, the setting was switched.
    let mut bot = in_place(rlv_on());
    assert!(bot.is_manual());
    ok(&mut bot, "rlv\tpersist\tfollow");
    says(&mut bot, &collar(), &sit_force(bench()));
    assert!(!bot.is_manual());
    assert_eq!(bot.held().sit, SitState::Object(bench()));
}

#[test]
fn the_second_persist_of_a_followed_sit_is_given_up_for_the_operator() {
    for line in ["persist\tcfg\tcfg", "home"] {
        let mut bot = follower();
        ok(&mut bot, &format!("rlv\tcmd\t{}", sit_force(bench())));
        ok(&mut bot, line);
        let held = bot.held().clone();
        // Seated on the bench later: no persist follows.
        seat(&mut bot, "Target", bench());
        assert_eq!(bot.held(), &held, "{line}");
        let lines = bot.take_handler_lines();
        assert!(!lines.iter().any(|line| line.contains("persist cur cur")), "{lines:?}");
    }
    // Switching the setting afterwards does not undo what was accepted.
    let mut bot = follower();
    ok(&mut bot, &format!("rlv\tcmd\t{}", sit_force(bench())));
    ok(&mut bot, "rlv\tpersist\tdrop");
    seat(&mut bot, "Target", bench());
    assert!(bot.take_handler_lines().contains(&"rlv: following: persist cur cur".to_string()));
    // A later forced sit takes its place.
    let other = Uuid::from_bytes([8; 16]);
    let mut bot = follower();
    ok(&mut bot, &format!("rlv\tcmd\t{}", sit_force(bench())));
    ok(&mut bot, &format!("rlv\tcmd\t{}", sit_force(other)));
    assert_eq!(bot.held().sit, SitState::Object(other));
    seat(&mut bot, "Target", other);
    assert!(bot.take_handler_lines().contains(&"rlv: following: persist cur cur".to_string()));
}

#[test]
fn a_followed_sit_on_an_object_elsewhere_is_refused() {
    // The avatar sat on the bench in `Target` earlier, and is in `Home`.
    let mut bot = follower();
    seat(&mut bot, "Target", bench());
    arrive(&mut bot, "Home");
    asked(&mut bot);
    bot.take_handler_lines();
    let held = bot.held().clone();
    // The forced sit is handed to the simulator, where it fails; nothing
    // is held for it, and the log says why.
    says(&mut bot, &collar(), &sit_force(bench()));
    assert_eq!(asked(&mut bot), [Call::Sit(bench())]);
    let lines = bot.take_handler_lines();
    assert!(
        lines
            .iter()
            .any(|line| line.contains("refused") && line.contains("\"Home\"") && line.contains("\"Target\"")),
        "{lines:?}"
    );
    assert_eq!(bot.held(), &held);
    assert!(!bot.is_manual());
}

#[test]
fn a_followed_sit_outlasts_a_lost_session() {
    let mut bot = follower();
    ok(&mut bot, &format!("rlv\tcmd\t{}", sit_force(bench())));
    asked(&mut bot);
    lose(&mut bot);
    // The seat is held, so the next login goes there and sits; the
    // seated position is still to be persisted then.
    assert_eq!(bot.held().sit, SitState::Object(bench()));
    assert!(!bot.is_manual());
    assert_eq!(login_decision(&mut bot, later(11)), Decision::Login(Start::Target));
    arrive(&mut bot, "Target");
    serve(&mut bot, later(6));
    assert_eq!(asked(&mut bot), [Call::Sit(bench())]);
    bot.take_handler_lines();
    seat(&mut bot, "Target", bench());
    assert!(bot.take_handler_lines().contains(&"rlv: following: persist cur cur".to_string()));
}

#[test]
fn the_operator_ends_a_followed_sit_that_has_not_seated_the_avatar() {
    let mut bot = follower();
    ok(&mut bot, &format!("rlv\tcmd\t{}", sit_force(bench())));
    command(&mut bot, "stand");
    // Manual mode, by the operator's command; nothing more follows the
    // forced sit, and the bench stays what `home` returns to.
    assert!(bot.is_manual());
    let held = format!("Target/129.33/127.6/26.45 {}", bench());
    assert_eq!(bot.held().to_string(), held);
    seat(&mut bot, "Target", bench());
    assert_eq!(bot.held().to_string(), held);
    assert!(bot.is_manual());
    assert!(ok(&mut bot, "status").ends_with(&format!("persist: {held}\nmode: manual")));
}

#[test]
fn a_forced_stand_ends_a_followed_sit_that_has_not_seated_the_avatar() {
    let mut bot = follower();
    ok(&mut bot, &format!("rlv\tcmd\t{}", sit_force(bench())));
    asked(&mut bot);
    assert_eq!(ok(&mut bot, "rlv\tcmd\t@unsit=force"), "unsit=force: ok");
    // The forced stand, and the stand the persist that follows it calls
    // for while the simulator still shows the avatar seated.
    assert_eq!(asked(&mut bot), [Call::Stand, Call::Stand]);
    // Standing is what is held now, and no seat is waited for.
    assert_eq!(bot.held().to_string(), "Target/129.33/127.6/26.45 stand");
    assert!(!bot.is_manual());
    unseat(&mut bot, "Target");
    serve(&mut bot, later(60));
    assert_eq!(asked(&mut bot), []);
}

#[test]
fn a_dropped_movement_goes_manual_and_keeps_what_was_held() {
    let mut bot = on_the_chair(false);
    let held = bot.held().clone();
    says(&mut bot, &collar(), "@unsit=force");
    assert_eq!(asked(&mut bot), [Call::Stand]);
    assert!(bot.is_manual());
    assert_eq!(bot.held(), &held);
    assert!(ok(&mut bot, "status").ends_with(&format!("persist: {}\nmode: manual", held_chair())));
    // The bot does not sit the avatar down again.
    unseat(&mut bot, "Target");
    serve(&mut bot, later(60));
    assert_eq!(asked(&mut bot), []);
    // `home` returns to it.
    assert_eq!(ok(&mut bot, "home"), held.to_string());
    assert!(!bot.is_manual());
    assert_eq!(asked(&mut bot), [Call::Sit(object())]);
}

#[test]
fn a_dropped_sit_is_a_sit_command_and_holds_nothing() {
    let mut bot = on_the_chair(false);
    let held = bot.held().clone();
    says(&mut bot, &collar(), &sit_force(bench()));
    assert_eq!(asked(&mut bot), [Call::Sit(bench())]);
    assert_eq!(bot.held(), &held);
    assert!(bot.is_manual());
    // Between logins the `sit` it is carried out as cannot be sent.
    let mut bot = rslbot(rlv_on());
    serve(&mut bot, Instant::now());
    let reason = refused(&mut bot, &format!("rlv\tcmd\t{}", sit_force(bench())));
    assert!(reason.ends_with(NOT_CONNECTED), "{reason}");
    assert!(!bot.is_manual());
}

#[test]
fn a_followed_teleport_is_persisted_when_the_avatar_has_arrived() {
    let mut bot = follower();
    says(&mut bot, &collar(), "@tpto:Home/100/120/30=force");
    assert_eq!(asked(&mut bot), [Call::Teleport("Home".to_string(), [100.0, 120.0, 30.0])]);
    // Manual mode, so that the bot does not work against it.
    assert!(bot.is_manual());
    assert_eq!(bot.held().to_string(), held_chair());
    arrive_at(&mut bot, "Home", [100.0, 120.0, 30.0]);
    assert_eq!(bot.held().to_string(), "Home/100/120/30 stand");
    assert!(!bot.is_manual());
    // Once: the next arrival is not that teleport's, and the bot
    // teleports back to where it holds the avatar.
    arrive(&mut bot, "Target");
    assert_eq!(bot.held().to_string(), "Home/100/120/30 stand");
    assert_eq!(asked(&mut bot), [Call::Teleport("Home".to_string(), [100.0, 120.0, 30.0])]);
}

#[test]
fn a_followed_teleport_that_fails_leaves_everything_as_it_was() {
    for was_manual in [false, true] {
        for lost in [false, true] {
            let mut bot = follower();
            if was_manual {
                command(&mut bot, "stand");
            }
            let held = bot.held().clone();
            says(&mut bot, &collar(), "@tpto:Nowhere/128/128/25=force");
            assert!(bot.is_manual());
            match lost {
                true => lose(&mut bot),
                false => hear(&mut bot, SessionEvent::TeleportFailed("region \"Nowhere\" not found".to_string())),
            }
            assert_eq!(bot.is_manual(), was_manual, "{was_manual} {lost}");
            assert_eq!(bot.held(), &held);
            // And an arrival later on is not followed.
            arrive(&mut bot, "Home");
            assert_eq!(bot.held(), &held);
        }
    }
}

#[test]
fn a_followed_teleport_is_given_up_when_something_else_is_persisted() {
    let mut bot = follower();
    says(&mut bot, &collar(), "@tpto:Home/100/120/30=force");
    ok(&mut bot, "persist\tcfg\tcfg");
    let held = bot.held().clone();
    arrive(&mut bot, "Home");
    assert_eq!(bot.held(), &held);
    assert!(!bot.is_manual());
    // The operator's own teleport during it: manual mode after it, and
    // what was held before both.
    let mut bot = follower();
    says(&mut bot, &collar(), "@tpto:Home/100/120/30=force");
    let _answer = send(&mut bot, "tp\t128\t128\t25\tTarget");
    arrive(&mut bot, "Home");
    assert!(bot.is_manual());
    assert_eq!(bot.held().to_string(), held_chair());
}

#[test]
fn a_followed_stand_or_ground_sit_is_persisted_at_once() {
    let mut bot = follower();
    says(&mut bot, &collar(), "@unsit=force");
    assert_eq!(bot.held().to_string(), "Target/129.33/127.6/26.45 stand");
    assert!(!bot.is_manual());
    let mut bot = follower();
    unseat(&mut bot, "Target");
    says(&mut bot, &collar(), "@sitground=force");
    assert_eq!(bot.held().to_string(), "Target/128/128/25 ground");
    assert!(!bot.is_manual());
    // The other force commands change nothing.
    let mut bot = follower();
    says(&mut bot, &collar(), "@detach:left hand=force");
    assert_eq!(bot.held().to_string(), held_chair());
    assert!(!bot.is_manual());
    // Nor does a forced sit that is refused.
    says(&mut bot, &cage(), "@sit=n");
    says(&mut bot, &collar(), &sit_force(bench()));
    assert_eq!(bot.held().to_string(), held_chair());
    assert!(!bot.is_manual());
}

#[test]
fn a_followed_sit_is_left_to_the_bot() {
    // What is left to the handler is holding the seat: the sit itself
    // is the forced command's, as with forced movements dropped.
    let mut bot = follower();
    says(&mut bot, &collar(), &sit_force(bench()));
    assert_eq!(asked(&mut bot), [Call::Sit(bench())]);
    assert!(!bot.is_manual());
    // An option that is no UUID is refused, and persists nothing.
    let held = bot.held().clone();
    let reason = refused(&mut bot, "rlv\tcmd\t@sit:chair=force");
    assert!(reason.contains("\"chair\" is not an object's UUID"), "{reason}");
    assert_eq!(bot.held(), &held);
    // The others are carried out all the same.
    says(&mut bot, &collar(), "@unsit=force");
    assert_eq!(asked(&mut bot)[0], Call::Stand);
}

#[test]
fn a_followed_sit_is_held_to_the_restrictions_before_the_seat_is_held() {
    let mut bot = follower();
    let far = session::Thing {
        placement: session::Placement::InWorld,
        prims: vec![bench()],
        distance: Some(10.0),
    };
    bot.grid_mut().things.push((bench(), far));
    let held = bot.held().clone();
    // Another object's `sittp` holds the cage's forced sit: refused, and
    // nothing is held for it.
    says(&mut bot, &collar(), "@sittp=n");
    says(&mut bot, &cage(), &sit_force(bench()));
    assert_eq!(asked(&mut bot), []);
    assert_eq!(bot.held(), &held);
    assert!(!bot.is_manual());
    // The collar's own does not keep the collar from seating the avatar.
    says(&mut bot, &collar(), &sit_force(bench()));
    assert_eq!(asked(&mut bot), [Call::Sit(bench())]);
    assert_eq!(bot.held().sit, SitState::Object(bench()));
}

#[test]
fn a_followed_sit_waits_for_its_seat_to_be_described() {
    let mut bot = follower();
    let held = bot.held().clone();
    says(&mut bot, &cage(), "@sittp:20=n");
    // The operator's own forced sit waits as an object's does.
    assert_eq!(
        ok(&mut bot, &format!("rlv\tcmd\t{}", sit_force(bench()))),
        format!("sit:{}=force: ok", bench())
    );
    assert_eq!(asked(&mut bot), [Call::LookFor(bench())]);
    assert_eq!(bot.held(), &held);
    // The sender's own `sittp` would not have held it: nothing to look
    // for, and the seat is held at once.
    let mut bot = follower();
    says(&mut bot, &collar(), "@sittp=n");
    says(&mut bot, &collar(), &sit_force(bench()));
    assert_eq!(asked(&mut bot), [Call::Sit(bench())]);
    assert_eq!(bot.held().sit, SitState::Object(bench()));
}

#[test]
fn a_followed_sit_is_refused_after_the_wait() {
    let mut bot = follower();
    let held = bot.held().clone();
    says(&mut bot, &cage(), "@sittp=n");
    says(&mut bot, &collar(), &sit_force(bench()));
    assert_eq!(asked(&mut bot), [Call::LookFor(bench())]);
    // Described 10 m away: refused, and nothing is persisted.
    let far = session::Thing {
        placement: session::Placement::InWorld,
        prims: vec![bench()],
        distance: Some(10.0),
    };
    bot.grid_mut().things.push((bench(), far));
    hear(&mut bot, SessionEvent::Described(bench()));
    assert_eq!(asked(&mut bot), []);
    assert_eq!(bot.held(), &held);
    assert!(!bot.is_manual());
    // Never described: likewise once the scan has had its time.
    let mut bot = follower();
    says(&mut bot, &cage(), "@sittp=n");
    says(&mut bot, &collar(), &sit_force(bench()));
    asked(&mut bot);
    bot.grid_mut().look = Ok(session::Look::GaveUp);
    hear(&mut bot, SessionEvent::NotDescribed(bench()));
    assert!(!asked(&mut bot).contains(&Call::Sit(bench())));
    assert_eq!(bot.held(), &held);
}

// ------------------------------------------------------------ last_cmd

#[test]
fn the_last_tp_and_sit_are_remembered_for_persist() {
    let mut bot = started(Config {
        persist: PERSIST_CFG,
        ..rlv_on()
    });
    // None yet: as `last`, which is the config.
    assert_eq!(ok(&mut bot, "persist\tlast_cmd\tlast_cmd"), held_chair());
    // The region and the height are the ones the command resolved to;
    // the outcome does not matter.
    let _answer = send(&mut bot, "tp\t100\t120");
    hear(&mut bot, SessionEvent::TeleportFailed("timed out".to_string()));
    let _answer = send(&mut bot, &format!("sit\t{}", bench()));
    hear(&mut bot, SessionEvent::SitFailed("no room to sit here".to_string()));
    assert_eq!(ok(&mut bot, "persist\tlast_cmd\tlast_cmd"), format!("Home/100/120/30 {}", bench()));
    command(&mut bot, "sit\tground");
    assert_eq!(ok(&mut bot, "persist\tcfg\tlast_cmd"), "Target/128/128/25 ground");
    // Neither is a `tp` or a `sit`.
    command(&mut bot, "stand");
    hear(&mut bot, janes_offer(1));
    let _answer = send(&mut bot, "accept\ttp");
    ok(&mut bot, &format!("requesttp\t{}", jane()));
    assert_eq!(ok(&mut bot, "persist\tlast_cmd\tlast_cmd"), "Home/100/120/30 ground");
    // Nor is what was carried out for RLV, or the handler's own steps.
    says(&mut bot, &collar(), "@tpto:Elsewhere/1/2/3=force");
    says(&mut bot, &collar(), &sit_force(object()));
    assert_eq!(ok(&mut bot, "persist\tlast_cmd\tlast_cmd"), "Home/100/120/30 ground");
    arrive(&mut bot, "Elsewhere");
    assert_eq!(
        asked(&mut bot).last(),
        Some(&Call::Teleport("Home".to_string(), [100.0, 120.0, 30.0]))
    );
    assert_eq!(ok(&mut bot, "persist\tlast_cmd\tlast_cmd"), "Home/100/120/30 ground");
    // They outlive the session.
    lose(&mut bot);
    assert_eq!(ok(&mut bot, "persist\tlast_cmd\tlast_cmd"), "Home/100/120/30 ground");
}

#[test]
fn refused_tp_and_sit_commands_are_not_remembered() {
    let mut bot = started(Config {
        persist: PERSIST_CFG,
        ..full()
    });
    refused(&mut bot, "sit\tchair");
    refused(&mut bot, "tp\tnorth\t1");
    bot.grid_mut().offline = true;
    refused(&mut bot, &format!("sit\t{}", bench()));
    refused(&mut bot, "sit\tground");
    refused(&mut bot, "tp\t1\t2\t3");
    assert_eq!(ok(&mut bot, "persist\tlast_cmd\tlast_cmd"), held_chair());
    // And none of them took the avatar out of the bot's hands.
    assert!(!bot.is_manual());
}

// -------------------------------------------------- the startup script

/// A bot with `text` as its startup script, whose avatar sits on the
/// configured object.
fn scripted_in_place(config: Config, text: &str) -> Bot {
    in_place(Config {
        startup: script(text),
        ..config
    })
}

fn said(text: &str) -> Call {
    Call::Say(0, 1, text.to_string())
}

#[test]
fn the_rest_starts_when_the_config_placement_is_reached() {
    let mut bot = started(Config {
        startup: script("rlv mode on\nsay hello\n"),
        ..full()
    });
    // Not before: the avatar is not in place.
    assert!(!run_script(&mut bot));
    arrive(&mut bot, "Target");
    assert_eq!(asked(&mut bot), [Call::Sit(object())]);
    assert!(script_waits(&bot) && !run_script(&mut bot));
    seat(&mut bot, "Target", object());
    // Without `persist` the bot goes to manual mode, and the rest runs.
    assert!(bot.is_manual());
    assert!(run_script(&mut bot));
    assert_eq!(asked(&mut bot), [said("hello")]);
    assert!(script_is_over(&bot));
    assert!(!run_script(&mut bot));
}

#[test]
fn persist_in_the_script_holds_what_the_deprecated_setting_held() {
    // `persist`: where the avatar is and what it sits on.
    let mut scripted = scripted_in_place(full(), "persist\n");
    assert!(scripted.is_manual());
    assert!(run_script(&mut scripted));
    let mut keyed = in_place(Config {
        persist: PERSIST_CUR,
        ..full()
    });
    assert_eq!(scripted.held(), keyed.held());
    assert_eq!(scripted.held().location, Some(at("Target", 129.33, 127.6, 26.45)));
    assert!(!scripted.is_manual() && !keyed.is_manual());
    assert_eq!(ok(&mut scripted, "status"), ok(&mut keyed, "status"));
    // `persist cfg cfg`: the config placement.
    let mut scripted = scripted_in_place(full(), "persist cfg cfg\n");
    assert!(run_script(&mut scripted));
    let mut keyed = in_place(Config {
        persist: PERSIST_CFG,
        ..full()
    });
    assert_eq!(scripted.held(), keyed.held());
    assert_eq!(scripted.held().location, Some(at("Target", 128.0, 128.0, 25.0)));
    assert_eq!(ok(&mut scripted, "status"), ok(&mut keyed, "status"));
    // Neither asked the simulator for anything.
    assert!(asked(&mut scripted).is_empty());
}

#[test]
fn the_deprecated_persist_is_applied_before_the_rest_runs() {
    let config = Config {
        persist: PERSIST_CFG,
        ..full()
    };
    let mut bot = scripted_in_place(config, "say hello\n");
    assert!(!bot.is_manual());
    assert_eq!(bot.held().location, Some(at("Target", 128.0, 128.0, 25.0)));
    // Applying it did not give the script up.
    assert!(!script_waits(&bot) && !script_is_over(&bot));
    assert!(run_script(&mut bot));
    assert_eq!(asked(&mut bot), [said("hello")]);
}

#[test]
fn the_operator_acting_first_gives_the_rest_up_and_the_configs_setting_with_it() {
    for line in ["tp\t128\t128\t25\tHome", "persist\tcfg\tcfg", "home"] {
        let mut bot = started(Config {
            persist: PERSIST_CUR,
            startup: script("rlv mode on\nsay hello\npersist\n"),
            ..full()
        });
        assert!(script_waits(&bot), "{line}");
        let _answer = send(&mut bot, line);
        asked(&mut bot);
        assert!(script_is_over(&bot), "{line}");
        // In place later: neither the script nor the setting comes back.
        arrive(&mut bot, "Target");
        seat(&mut bot, "Target", object());
        assert!(!run_script(&mut bot), "{line}");
        let lines = bot.take_handler_lines();
        assert!(!lines.iter().any(|line| line.starts_with("config: persist")), "{lines:?}");
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: on"), "{line}");
    }
}

#[test]
fn a_followed_forced_sit_neither_starts_nor_stops_the_script() {
    let config = Config {
        persist: PERSIST_CFG,
        rlv_persist: RlvPersist::Follow,
        ..rlv_on()
    };
    // While the script runs.
    let mut bot = scripted_in_place(config.clone(), "tp 128 128 25 Home\nsay hello\n");
    assert!(run_script(&mut bot));
    asked(&mut bot);
    says(&mut bot, &collar(), &sit_force(bench()));
    seat(&mut bot, "Target", bench());
    assert!(!script_waits(&bot) && !script_is_over(&bot));
    asked(&mut bot);
    bot.commands_mut().arrived("Home");
    assert!(run_script(&mut bot));
    assert_eq!(asked(&mut bot), [said("hello")]);
    // And when it is done.
    assert!(script_is_over(&bot));
    says(&mut bot, &collar(), &sit_force(object()));
    seat(&mut bot, "Target", object());
    assert!(script_is_over(&bot));
    asked(&mut bot);
    assert!(!run_script(&mut bot));
    assert!(asked(&mut bot).is_empty());
    // One that comes while the script still waits moves the avatar
    // before it was in place: the rest is given up.
    let mut bot = started(Config {
        startup: script("say hello\n"),
        ..config
    });
    arrive(&mut bot, "Target");
    assert!(script_waits(&bot));
    says(&mut bot, &collar(), &sit_force(bench()));
    assert!(script_is_over(&bot));
    seat(&mut bot, "Target", bench());
    assert!(!run_script(&mut bot));
}

// ------------------------------------------- what leaves the mode alone

fn janes_offer(byte: u8) -> SessionEvent {
    SessionEvent::TeleportOffer {
        from: jane(),
        name: "Jane Doe".to_string(),
        lure: Uuid::from_bytes([byte; 16]),
        text: String::new(),
    }
}

/// A bot that holds the config placement from the start to the end.
fn holder(config: Config) -> Bot {
    let mut bot = rslbot(Config {
        persist: PERSIST_CFG,
        ..config
    });
    serve(&mut bot, Instant::now());
    bot
}

#[test]
fn perms_commands_work_between_logins_and_leave_the_placement_mode() {
    let mut bot = holder(full());
    assert_eq!(ok(&mut bot, "perms\tautoaccept\ttp\tJane Doe"), "tp: Jane Doe is auto-accepted");
    assert_eq!(
        ok(&mut bot, "perms\tautoaccept\ttp\tjane.doe"),
        "warning: jane.doe was auto-accepted for tp already"
    );
    assert_eq!(ok(&mut bot, "perms\trevoke\ttp\tall"), "tp: nothing is auto-accepted any more");
    assert!(refused(&mut bot, "perms\tautoaccept\tmoney\tall").contains("no kind of request"));
    assert!(!bot.is_manual());
    // `accept` needs the avatar in a region, under either name.
    for line in ["accept\ttp", "accepttp", "accept\tanim", "accepttp\tJane Doe"] {
        assert_eq!(refused(&mut bot, line), NOT_CONNECTED, "{line}");
    }
    assert!(!bot.is_manual());
    // Nor do the commands that move nothing.
    bot.set_grid(FakeGrid::default());
    for line in [
        "say\thello",
        "status",
        "rlv\tstatus",
        "sendtp\t02020202-0202-0202-0202-020202020202",
    ] {
        let _answer = send(&mut bot, line);
        assert!(!bot.is_manual(), "{line}");
    }
}

#[test]
fn a_teleport_offer_that_waits_leaves_the_bot_holding() {
    let mut bot = holder(full());
    hear(&mut bot, janes_offer(1));
    assert!(!bot.is_manual());
    assert_eq!(
        ok(&mut bot, "perms\tstatus").lines().last(),
        Some("waiting: tp from Jane Doe <02020202-0202-0202-0202-020202020202>")
    );
    // The session's end takes the offer with it.
    bot.drop_session();
    assert_eq!(ok(&mut bot, "perms\tstatus").lines().count(), 10);
    // Accepted on command, it moves the avatar as a command does.
    let mut bot = holder(full());
    bot.set_grid(FakeGrid::default());
    hear(&mut bot, janes_offer(1));
    let _answer = send(&mut bot, "accept\ttp");
    assert!(bot.is_manual());
    // And so does asking for one.
    let mut bot = holder(full());
    bot.set_grid(FakeGrid::default());
    ok(&mut bot, &format!("requesttp\t{}", jane()));
    assert!(bot.is_manual());
}

#[test]
fn a_teleport_offer_accepted_by_rule_puts_a_holding_bot_in_manual_mode() {
    let mut bot = holder(Config {
        perms: rules(&[(perms::Kind::Tp, &["Jane Doe"])], &[], &[]),
        ..full()
    });
    let held = bot.held().clone();
    assert!(!bot.is_manual());
    // On a simulator that takes everything, as when a session tells it.
    let mut grid = FakeGrid::default();
    let lure = Uuid::from_bytes([1; 16]);
    bot.commands_mut()
        .teleport_offer(jane(), "Jane Doe", lure, "", Some(&mut grid), Instant::now());
    moved(&mut bot);
    assert_eq!(grid.calls, [Call::AcceptTp(lure)]);
    assert!(bot.is_manual());
    // What was held is what `home` returns to.
    assert_eq!(bot.held(), &held);
    assert_eq!(ok(&mut bot, "home"), held.to_string());
    assert!(!bot.is_manual());

    // An avatar that is not listed changes nothing.
    let mut grid = FakeGrid::default();
    bot.commands_mut()
        .teleport_offer(Uuid::from_bytes([3; 16]), "John Roe", lure, "", Some(&mut grid), Instant::now());
    moved(&mut bot);
    assert!(grid.calls.is_empty());
    assert!(!bot.is_manual());
}

#[test]
fn granting_a_script_or_accepting_inventory_leaves_the_bot_holding() {
    let mut bot = holder(Config {
        perms: rules(&[], &[perms::Kind::Anim, perms::Kind::Inventory], &[]),
        ..full()
    });
    let mut grid = FakeGrid::default();
    let (ball, script) = (Uuid::from_bytes([7; 16]), Uuid::from_bytes([8; 16]));
    let now = Instant::now();
    bot.commands_mut()
        .permission_request(ball, script, "Dance Ball", "Jane Doe", 0x10, None, Some(&mut grid), now);
    bot.commands_mut().object_owner(ball, jane(), Uuid::nil(), Some(&mut grid), now);
    let offer = session::InventoryOffer {
        from: jane(),
        name: "Jane Doe".to_string(),
        from_group: false,
        from_object: false,
        transaction: Uuid::from_bytes([9; 16]),
        asset_type: russel_protocol::inventory::ASSET_NOTECARD,
        text: "Rules".to_string(),
        item: None,
    };
    bot.commands_mut().inventory_offer(offer, Some(&mut grid), now);
    moved(&mut bot);
    assert!(grid.calls.contains(&Call::Grant(ball, script, 0x10)));
    assert_eq!(grid.jobs.len(), 1, "the folder for the notecard is being looked for");
    assert!(!bot.is_manual());
}

// ------------------------------------------------------- placed

#[test]
fn a_scripted_handler_made_for_placed_acts_when_the_avatar_is_back_in_place() {
    let back = format!(
        "handler back event placed\nhandler back action im {} back\nhandler back enable\n",
        jane()
    );
    let mut bot = started(Config {
        persist: PERSIST_CFG,
        startup: script(&back),
        ..full()
    });
    assert_eq!(ok(&mut bot, "handler\tlist"), "back\tplaced\tenabled");
    arrive(&mut bot, "Target");
    assert_eq!(asked(&mut bot), [Call::Sit(object())]);
    // Seated: placed, and the handler sends its message.
    seat(&mut bot, "Target", object());
    assert_eq!(asked(&mut bot), [Call::AutoIm(jane(), "back".to_string())]);
    // Staying in place raises no further one.
    looks(&mut bot, Some(Around::seated("Target", object(), [129.4, 127.6, 26.45], true)));
    serve(&mut bot, later(60));
    assert_eq!(asked(&mut bot), []);
    // Unseated, and seated again by the bot: one more.
    unseat(&mut bot, "Target");
    assert_eq!(asked(&mut bot), []);
    serve(&mut bot, later(6));
    assert_eq!(asked(&mut bot), [Call::Sit(object())]);
    seat(&mut bot, "Target", object());
    assert_eq!(asked(&mut bot), [Call::AutoIm(jane(), "back".to_string())]);
    // In manual mode the operator's own way back raises none.
    command(&mut bot, "stand");
    unseat(&mut bot, "Target");
    let _answer = send(&mut bot, &format!("sit\t{OBJECT}"));
    seat(&mut bot, "Target", object());
    assert_eq!(asked(&mut bot), [Call::Stand, Call::Sit(object())]);
}

#[test]
fn the_readmes_handler_for_placed_sends_its_message() {
    // The three lines of the README's example, as a startup script.
    let readme = include_str!("../../../../README.md");
    let lines: Vec<&str> = readme.lines().filter(|line| line.starts_with("handler back ")).collect();
    assert_eq!(lines.len(), 3, "{lines:?}");
    let mut bot = started(Config {
        persist: PERSIST_CFG,
        startup: script(&format!("{}\n", lines.join("\n"))),
        ..full()
    });
    arrive(&mut bot, "Target");
    seat(&mut bot, "Target", object());
    // The name is looked up on the grid, and the message goes out.
    let calls = asked(&mut bot);
    let Some(Call::Find(query, name)) = calls.last() else {
        panic!("{calls:?}")
    };
    assert_eq!(name, "jane doe");
    bot.avatars_found(*query, &[(jane(), "Jane Doe".to_string())], Instant::now());
    assert_eq!(
        asked(&mut bot),
        [Call::AutoIm(jane(), "The avatar is back in its place.".to_string())]
    );
}

#[test]
fn a_ground_sit_is_given_as_a_command_of_the_handler() {
    let mut bot = started(Config {
        sit: Some(Sit::Ground),
        persist: PERSIST_CFG,
        ..full()
    });
    arrive(&mut bot, "Home");
    assert_eq!(asked(&mut bot), [Call::Teleport("Target".to_string(), HERE)]);
    // The teleport fails: tried again with the delay, which the log says.
    hear(&mut bot, SessionEvent::TeleportFailed("region \"Target\" not found".to_string()));
    assert_eq!(
        bot.take_handler_lines().last().map(String::as_str),
        Some("teleport failed: region \"Target\" not found; next attempt in 10 s")
    );
    serve(&mut bot, later(9));
    assert_eq!(asked(&mut bot), []);
    serve(&mut bot, later(11));
    assert_eq!(asked(&mut bot), [Call::Teleport("Target".to_string(), HERE)]);
    arrive(&mut bot, "Target");
    assert_eq!(asked(&mut bot), [Call::SitGround, Call::SitGround]);
    assert!(!bot.is_manual());
}
