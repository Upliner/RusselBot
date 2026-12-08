//! `tp`, `sit`, `stand` and `home` in an action, driven through a bot with
//! the handlers of `russel_handlers::all` on a stand-in for the simulator:
//! the bot holds its seat in `Target`, as the handler that holds the
//! placement put it there, and a handler takes it elsewhere, seats it,
//! stands it up or sends it back. What the simulator tells comes as
//! session events and as the avatar's surroundings.

use super::{acted, handling, jane_id, janes};
use russel_core::bot::testing::{asked, collar, hear, looks, ok, pass, says, send, serve, Around};
use russel_core::bot::Bot;
use russel_core::commands::testing::{Call, FakeGrid};
use russel_core::config::testing::{full, rlv_on, script, OBJECT, PERSIST_CFG};
use russel_core::config::Config;
use russel_core::events::{Event, SitKind};
use russel_core::handler::testing::{recording, Recording};
use russel_core::handler::View;
use russel_protocol::session::{self, SessionEvent};
use russel_protocol::udp::messages::Vector3;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Where the avatar stands after it arrived somewhere.
pub(super) const HERE: Vector3 = [128.0, 128.0, 25.0];
/// Where a seat puts it.
const SEATED: Vector3 = [129.33, 127.6, 26.45];

/// The seat the config holds in `Target`.
pub(super) fn chair() -> Uuid {
    Uuid::parse_str(OBJECT).unwrap()
}

fn bench() -> Uuid {
    Uuid::from_bytes([0xbe; 16])
}

fn sofa() -> Uuid {
    Uuid::from_bytes([0x50; 16])
}

/// Jane Doe is trusted, and `club` takes the avatar to `Club` when she
/// asks and tells her once it is there.
const CLUB: [&str; 8] = [
    "global trusted type set<Avatar>",
    "global trusted add \"Jane Doe\"",
    "handler club event im:avatar",
    "handler club filter add $ev.sender in $globals.trusted",
    "handler club filter add $ev.text == \"go club\"",
    "handler club action \"\ntp 128 128 25 Club\nim $ev.sender I am there\n\"",
    "handler club enable",
    "",
];

/// `back` sends the avatar back to its place when she asks.
const BACK: [&str; 4] = [
    "handler back event im:avatar",
    "handler back filter add $ev.sender in $globals.trusted",
    "handler back filter add $ev.text == \"go home\"",
    "handler back action home",
];

/// The lines of a startup script and more after them.
pub(super) fn lines(first: &[&str], more: &[&str]) -> Vec<String> {
    first.iter().chain(more).map(|line| line.to_string()).collect()
}

/// A bot with these handlers whose avatar sits on the config's chair in
/// `Target`, held there; and a recording handler written in Rust after
/// the others, which is handed the avatar's own events.
pub(super) fn seated_with(config: Config, script_lines: &[String]) -> (Bot, Recording) {
    let config = Config {
        startup: script(&script_lines.join("\n")),
        persist: PERSIST_CFG,
        ..config
    };
    let mut handlers = crate::all(&config);
    let wants = [
        "region:left",
        "region:entered",
        "teleport:arrived",
        "teleport:failed",
        "sit:seated",
        "sit:stood",
    ];
    let (handler, got) = recording("rust", &wants);
    handlers.push(handler);
    let mut bot = russel_core::bot::testing::bot_with(config, handlers);
    bot.set_grid(FakeGrid::default());
    bot.startup_head(Instant::now()).unwrap();
    serve(&mut bot, Instant::now());
    arrive(&mut bot, "Target");
    let calls = asked(&mut bot);
    assert!(calls.contains(&Call::Sit(chair())), "{calls:?}");
    seat(&mut bot, "Target", chair());
    assert_eq!(mode(&mut bot), "holding");
    asked(&mut bot);
    bot.take_handler_lines();
    russel_core::commands::take_log();
    got.events();
    (bot, got)
}

pub(super) fn seated(script_lines: &[String]) -> Bot {
    seated_with(full(), script_lines).0
}

/// The avatar arrives in `region` from another one, and stands there.
pub(super) fn arrive(bot: &mut Bot, region: &str) {
    hear(bot, SessionEvent::RegionEntered(region.to_string()));
    looks(bot, Some(Around::standing(region, HERE)));
}

/// It leaves the region it is in and arrives in `region`, as a teleport
/// to another region ends; the new simulator reports it standing, which
/// is a stand-up when it sat before.
pub(super) fn teleported(bot: &mut Bot, region: &str) {
    hear(bot, SessionEvent::RegionLeft { worn: Vec::new() });
    looks(bot, None);
    arrive(bot, region);
    hear(bot, SessionEvent::Standing);
}

/// The simulator seats the avatar on `prim`, and says where the seat is.
pub(super) fn seat(bot: &mut Bot, region: &str, prim: Uuid) {
    hear(bot, SessionEvent::Seated(session::Sat { prim, requested: None }));
    looks(bot, Some(Around::seated(region, prim, SEATED, true)));
}

/// The placement mode `status` prints.
pub(super) fn mode(bot: &mut Bot) -> String {
    let status = ok(bot, "status");
    let line = status.lines().find_map(|line| line.strip_prefix("mode: "));
    line.unwrap_or_else(|| panic!("{status}")).to_string()
}

/// The texts of the automatic messages sent to Jane since the last look,
/// and what else the stand-in was asked.
pub(super) fn to_jane(calls: &[Call]) -> Vec<String> {
    let texts = calls.iter().filter_map(|call| match call {
        Call::AutoIm(to, text) if *to == jane_id() => Some(text.clone()),
        _ => None,
    });
    texts.collect()
}

pub(super) fn teleport(region: &str, position: Vector3) -> Call {
    Call::Teleport(region.to_string(), position)
}

/// The names of the events the recording handler was handed.
pub(super) fn handed(got: &Recording) -> Vec<&'static str> {
    got.events().iter().map(Event::name).collect()
}

/// The lines of the scripted handlers that say a command was refused.
pub(super) fn refusals(bot: &mut Bot) -> Vec<String> {
    let lines = bot.take_handler_lines();
    let refused = |line: &String| line.starts_with("handler ") && line.contains(" refused: ");
    lines.into_iter().filter(refused).collect()
}

/// The operator's `tp`, which is answered once the avatar has arrived.
fn operator_tp(bot: &mut Bot, region: &str) {
    send(bot, &format!("tp\t128\t128\t25\t{region}"));
}

// ------------------------------------------------- movement in an action

#[test]
fn come_when_called() {
    // Scenario "Come when called" of "Movement in an action".
    let mut bot = seated(&lines(&CLUB, &[]));
    hear(&mut bot, janes("go club"));
    assert_eq!(acted(&mut bot), ["club on im:avatar"]);
    // The message waits for the arrival.
    let calls = asked(&mut bot);
    assert_eq!(calls, [teleport("Club", HERE)]);
    teleported(&mut bot, "Club");
    assert_eq!(to_jane(&asked(&mut bot)), ["I am there"]);
    assert_eq!(refusals(&mut bot), [] as [String; 0]);
    // Anyone else, or another text, moves nothing.
    hear(&mut bot, super::johns("go club"));
    hear(&mut bot, janes("go clubbing"));
    assert_eq!(asked(&mut bot), []);
}

#[test]
fn a_teleport_that_fails_fails_the_action() {
    // Scenario "A teleport that fails" of "Movement in an action", and of
    // "Events of an action's movement".
    let failed = [
        "handler failed event teleport:failed",
        "handler failed action im 1a1a1a1a-1a1a-1a1a-1a1a-1a1a1a1a1a1a $ev.reason",
        "handler failed enable",
    ];
    let (mut bot, got) = seated_with(full(), &lines(&CLUB, &failed));
    hear(&mut bot, janes("go club"));
    assert_eq!(asked(&mut bot), [teleport("Club", HERE)]);
    acted(&mut bot);
    let reason = "region \"Club\" not found";
    hear(&mut bot, SessionEvent::TeleportFailed(reason.to_string()));
    // No message, to Jane or from `failed`, and the reason in the log.
    assert_eq!(asked(&mut bot), []);
    assert_eq!(refusals(&mut bot), [format!("handler club: tp 128 128 25 Club refused: {reason}")]);
    // The handler written in Rust is handed it.
    assert_eq!(handed(&got), ["teleport:failed"]);
}

#[test]
fn back_to_its_place() {
    // Scenarios "Manual after a handler's teleport" and "Holding again"
    // of "Whose commands an action's are", "Back to its place" of
    // "Movement in an action", and "The handler that holds the
    // placement" and "After home" of "Events of an action's movement".
    let log = [
        "handler log event region:entered",
        "handler log action im 1a1a1a1a-1a1a-1a1a-1a1a-1a1a1a1a1a1a $ev.region",
        "handler log enable",
        "handler back enable",
    ];
    let (mut bot, got) = seated_with(full(), &lines(&CLUB, &[&BACK[..], &log[..]].concat()));
    hear(&mut bot, janes("go club"));
    assert_eq!(asked(&mut bot), [teleport("Club", HERE)]);
    // The handler that holds the placement was handed the `moved:tp`
    // event, and does not take the avatar back.
    assert_eq!(mode(&mut bot), "manual");
    teleported(&mut bot, "Club");
    assert_eq!(to_jane(&asked(&mut bot)), ["I am there"]);
    serve(&mut bot, Instant::now() + std::time::Duration::from_secs(600));
    assert_eq!(asked(&mut bot), []);
    assert_eq!(mode(&mut bot), "manual");
    // The scripted `log` was handed nothing of that arrival; the handler
    // written in Rust all of it.
    assert_eq!(handed(&got), ["region:left", "region:entered", "sit:stood"]);
    assert_eq!(acted(&mut bot), ["club on im:avatar"]);
    // `home`: holding again, back and seated.
    hear(&mut bot, janes("go home"));
    assert_eq!(acted(&mut bot), ["back on im:avatar"]);
    assert_eq!(mode(&mut bot), "holding");
    assert_eq!(asked(&mut bot), [teleport("Target", HERE)]);
    teleported(&mut bot, "Target");
    let calls = asked(&mut bot);
    assert_eq!(to_jane(&calls), ["Target"]);
    assert!(calls.contains(&Call::Sit(chair())), "{calls:?}");
    assert_eq!(acted(&mut bot), ["log on region:entered"]);
    seat(&mut bot, "Target", chair());
    assert_eq!(mode(&mut bot), "holding");
}

#[test]
fn stand_up() {
    // Scenario "Stand up" of "Movement in an action", and "A stand of an
    // action" of "Events of an action's movement" through a bot.
    let script = [
        "handler up event im:avatar",
        "handler up action stand",
        "handler up enable",
        "handler stood event sit:stood",
        &format!("handler stood action sit {}", chair()),
        "handler stood enable",
    ];
    let (mut bot, got) = seated_with(full(), &lines(&script, &[]));
    hear(&mut bot, janes("stand up"));
    assert_eq!(asked(&mut bot), [Call::Stand]);
    assert_eq!(acted(&mut bot), ["up on im:avatar"]);
    assert_eq!(mode(&mut bot), "manual");
    hear(&mut bot, SessionEvent::Standing);
    looks(&mut bot, Some(Around::standing("Target", HERE)));
    // `stood` was not handed the stand-up; the handler written in Rust
    // was.
    assert_eq!(asked(&mut bot), []);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    assert_eq!(handed(&got), ["sit:stood"]);
    // Scenario "The operator's stand afterwards".
    send(&mut bot, &format!("sit\t{}", bench()));
    asked(&mut bot);
    seat(&mut bot, "Target", bench());
    send(&mut bot, "stand");
    asked(&mut bot);
    hear(&mut bot, SessionEvent::Standing);
    looks(&mut bot, Some(Around::standing("Target", HERE)));
    assert_eq!(acted(&mut bot), ["stood on sit:stood"]);
    assert_eq!(asked(&mut bot), [Call::Sit(chair())]);
}

#[test]
fn held_back_by_rlv() {
    // Scenarios "Held back by RLV" of "Movement in an action" and "A
    // refused teleport" of "Whose commands an action's are".
    let mut bot = seated_with(rlv_on(), &lines(&CLUB, &[])).0;
    says(&mut bot, &collar(), "@tploc=n");
    hear(&mut bot, janes("go club"));
    assert_eq!(asked(&mut bot), []);
    let lines = refusals(&mut bot);
    let [line] = &lines[..] else { panic!("{lines:?}") };
    assert!(
        line.starts_with("handler club: tp 128 128 25 Club refused: ") && line.contains("tploc") && line.contains("Collar"),
        "{line}"
    );
    assert_eq!(mode(&mut bot), "holding");
    // An override of the operator's is no exemption for the handler's.
    ok(&mut bot, "rlv\tmode\toverride");
    hear(&mut bot, janes("go club"));
    assert_eq!(asked(&mut bot), []);
    assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override"));
}

#[test]
fn a_message_changes_nothing() {
    // Scenario "A message changes nothing" of "Whose commands an
    // action's are".
    let script = [
        "handler greet event im:avatar",
        "handler greet action im $ev.sender hello",
        "handler greet enable",
    ];
    let mut bot = seated(&lines(&script, &[]));
    hear(&mut bot, janes("hi"));
    assert_eq!(to_jane(&asked(&mut bot)), ["hello"]);
    assert_eq!(mode(&mut bot), "holding");
}

// ------------------------------------------------------------ seats

#[test]
fn a_seat_written_out_on_arrival() {
    // Scenario "A seat written out" of "The seat of an action's sit", and
    // "On arrival, sit" of "Events of an action's movement".
    let script = [
        "handler home event region:entered",
        "handler home filter add $ev.region == Home",
        &format!("handler home action sit {}", sofa()),
        "handler home enable",
        "handler seated event sit:seated",
        "handler seated action im 1a1a1a1a-1a1a-1a1a-1a1a-1a1a1a1a1a1a seated",
        "handler seated enable",
    ];
    let (mut bot, got) = seated_with(full(), &lines(&script, &[]));
    operator_tp(&mut bot, "Home");
    assert_eq!(asked(&mut bot), [teleport("Home", HERE)]);
    teleported(&mut bot, "Home");
    assert_eq!(asked(&mut bot), [Call::Sit(sofa())]);
    seat(&mut bot, "Home", sofa());
    // The sit was the handler's: `seated` was not handed it, the handler
    // written in Rust was.
    assert_eq!(asked(&mut bot), []);
    assert_eq!(acted(&mut bot), ["home on region:entered"]);
    assert_eq!(handed(&got), ["region:left", "region:entered", "sit:stood", "sit:seated"]);
    let state = View::state(&bot).cloned().expect("a state");
    assert_eq!(
        (state.sitting, state.seat.and_then(|seat| seat.uuid)),
        (SitKind::Object, Some(sofa()))
    );
}

#[test]
fn a_sit_the_simulator_refuses() {
    // Scenario "A sit the simulator refuses".
    let script = [
        "handler seat event im:avatar",
        &format!("handler seat action \"\nsit {}\nim $ev.sender seated\n\"", bench()),
        "handler seat enable",
    ];
    let mut bot = seated(&lines(&script, &[]));
    hear(&mut bot, janes("sit"));
    assert_eq!(asked(&mut bot), [Call::Sit(bench())]);
    hear(&mut bot, SessionEvent::SitFailed("no room".to_string()));
    assert_eq!(asked(&mut bot), []);
    assert_eq!(refusals(&mut bot), [format!("handler seat: sit {} refused: no room", bench())]);
}

// ------------------------------------------------- what an action causes

#[test]
fn its_own_arrival_fires_nothing_but_once() {
    // Scenario "Its own arrival" of "Events of an action's movement".
    let script = [
        "handler hop event region:entered",
        "handler hop filter add $ev.region == Home",
        "handler hop action tp 128 128 25 Club",
        "handler hop enable",
        "handler log event region",
        "handler log action im 1a1a1a1a-1a1a-1a1a-1a1a-1a1a1a1a1a1a $ev.type",
        "handler log enable",
    ];
    let mut bot = seated(&lines(&script, &[]));
    operator_tp(&mut bot, "Home");
    asked(&mut bot);
    teleported(&mut bot, "Home");
    let calls = asked(&mut bot);
    assert_eq!(to_jane(&calls), ["region:left", "region:entered"]);
    assert!(calls.contains(&teleport("Club", HERE)), "{calls:?}");
    teleported(&mut bot, "Club");
    assert_eq!(asked(&mut bot), []);
    assert_eq!(
        acted(&mut bot),
        ["log on region:left", "hop on region:entered", "log on region:entered"]
    );
}

#[test]
fn an_arrival_a_handler_caused_is_heard_by_handlers_written_in_rust() {
    // Scenario "An arrival a handler caused" of "What an action causes",
    // with "A handler's command" of `bot-events`, "The avatar's own
    // events fire whatever caused them".
    let script = [
        "handler tp event request:tp",
        "handler tp action accept $ev",
        "handler tp enable",
        "handler arrived event region:entered",
        "handler arrived action im 1a1a1a1a-1a1a-1a1a-1a1a-1a1a1a1a1a1a $ev.region",
        "handler arrived enable",
    ];
    let (mut bot, got) = seated_with(full(), &lines(&script, &[]));
    hear(&mut bot, super::teleport_offer(jane_id(), "Jane Doe", 1));
    assert_eq!(asked(&mut bot), [Call::AcceptTp(Uuid::from_bytes([1; 16]))]);
    assert_eq!(acted(&mut bot), ["tp on request:tp"]);
    teleported(&mut bot, "Home");
    assert_eq!(asked(&mut bot), []);
    assert_eq!(handed(&got), ["region:left", "region:entered", "sit:stood"]);
    // The operator's teleport is heard.
    operator_tp(&mut bot, "Target");
    asked(&mut bot);
    teleported(&mut bot, "Target");
    assert_eq!(to_jane(&asked(&mut bot)), ["Target"]);
    assert_eq!(handed(&got), ["region:left", "region:entered"]);
}

#[test]
fn a_handlers_movement_puts_the_placement_in_manual_mode_only_when_carried_out() {
    // The handler that holds the placement sees the handler's `moved`
    // events as the operator's: the recording handler written in Rust is
    // handed them with the handler's name.
    let config = Config {
        startup: script(&lines(&CLUB, &[]).join("\n")),
        persist: PERSIST_CFG,
        ..full()
    };
    let mut handlers = crate::all(&config);
    let (handler, got) = recording("rust", &["moved:tp"]);
    handlers.push(handler);
    let mut bot = russel_core::bot::testing::bot_with(config, handlers);
    bot.set_grid(FakeGrid::default());
    bot.startup_head(Instant::now()).unwrap();
    arrive(&mut bot, "Target");
    seat(&mut bot, "Target", chair());
    asked(&mut bot);
    hear(&mut bot, janes("go club"));
    let events = got.events();
    let [Event::Moved(moved)] = &events[..] else { panic!("{events:?}") };
    assert_eq!(moved.handler.as_deref(), Some("club"));
    assert_eq!(mode(&mut bot), "manual");
}

// ------------------------------------------------- the README's examples

/// The sofa of the README's example.
fn readme_sofa() -> Uuid {
    Uuid::parse_str("0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0").unwrap()
}

fn readme(first: &str) -> Vec<String> {
    let lines = super::requests::readme_block(first);
    lines.into_iter().map(str::to_string).collect()
}

#[test]
fn the_readmes_club_goes_and_comes_back() {
    let lines = readme("startup = '''\n# Those who may move the avatar.\n");
    assert_eq!(lines.len(), 15, "{lines:?}");
    let mut bot = seated(&lines);
    hear(&mut bot, janes("go club"));
    assert_eq!(asked(&mut bot), [teleport("Club", HERE)]);
    assert_eq!(mode(&mut bot), "manual");
    teleported(&mut bot, "Club");
    assert_eq!(to_jane(&asked(&mut bot)), ["I am there"]);
    hear(&mut bot, janes("go home"));
    assert_eq!(mode(&mut bot), "holding");
    assert_eq!(asked(&mut bot), [teleport("Target", HERE)]);
    teleported(&mut bot, "Target");
    assert!(asked(&mut bot).contains(&Call::Sit(chair())));
    assert_eq!(acted(&mut bot), ["club on im:avatar", "homeward on im:avatar"]);
    // Another avatar moves nothing.
    hear(&mut bot, super::johns("go club"));
    assert_eq!(asked(&mut bot), []);
}

#[test]
fn the_readmes_restart_leaves_the_region() {
    let lines = readme("startup = '''\nhandler leave event alert\n");
    assert_eq!(lines.len(), 4, "{lines:?}");
    let mut bot = seated(&lines);
    hear(&mut bot, SessionEvent::Alert("There is no suitable surface to sit on".to_string()));
    assert_eq!(asked(&mut bot), []);
    let text = "The region you are in now is about to restart. If you stay in this region you will be logged out.";
    hear(&mut bot, SessionEvent::Alert(text.to_string()));
    assert_eq!(asked(&mut bot), [teleport("Home", HERE)]);
    assert_eq!(acted(&mut bot), ["leave on alert"]);
    teleported(&mut bot, "Home");
    // `home` brings it back once the region is up.
    ok(&mut bot, "home");
    assert_eq!(asked(&mut bot), [teleport("Target", HERE)]);
}

#[test]
fn the_readmes_sofa_seats_the_avatar_on_arrival() {
    let lines = readme("startup = '''\nhandler sofa event region:entered\n");
    assert_eq!(lines.len(), 4, "{lines:?}");
    let mut bot = seated(&lines);
    operator_tp(&mut bot, "Home");
    asked(&mut bot);
    teleported(&mut bot, "Home");
    assert_eq!(asked(&mut bot), [Call::Sit(readme_sofa())]);
    seat(&mut bot, "Home", readme_sofa());
    assert_eq!(acted(&mut bot), ["sofa on region:entered"]);
    // Elsewhere it stays standing.
    operator_tp(&mut bot, "Club");
    asked(&mut bot);
    teleported(&mut bot, "Club");
    assert_eq!(asked(&mut bot), []);
}

// ---------------------------------------------------- a teleport to a value

/// The avatar stands at `position` in `region`, where it already was.
fn stands_at(bot: &mut Bot, region: &str, position: Vector3) {
    looks(bot, Some(Around::standing(region, position)));
}

/// A pass of the main loop `seconds` after `start`, past the pace of a
/// handler for `state`.
fn after(bot: &mut Bot, start: Instant, seconds: u64) {
    pass(bot, start + Duration::from_secs(seconds));
}

#[test]
fn the_held_location_after_the_operators_teleport() {
    // Scenario "The held location" of "The place of an action's
    // teleport".
    let script = [
        "handler keep event placement",
        "handler keep filter add $ev.mode == manual",
        "handler keep action tp $ev.location",
        "handler keep enable",
    ];
    let mut bot = seated(&lines(&script, &[]));
    operator_tp(&mut bot, "Home");
    assert_eq!(mode(&mut bot), "manual");
    assert_eq!(acted(&mut bot), ["keep on placement"]);
    // The `placement` event comes as the operator's teleport begins:
    // `keep` waits for it to end.
    assert_eq!(asked(&mut bot), [teleport("Home", HERE)]);
    teleported(&mut bot, "Home");
    assert_eq!(asked(&mut bot), [teleport("Target", HERE)]);
    teleported(&mut bot, "Target");
    assert_eq!(refusals(&mut bot), [] as [String; 0]);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
}

/// `go` takes the avatar to 100, 120, 25 in `Target` when Jane asks.
const GO: [&str; 3] = [
    "handler go event im:avatar",
    "handler go action tp 100 120 25 Target",
    "handler go enable",
];

#[test]
fn a_teleport_under_way_is_waited_for_until_it_arrives() {
    // Scenario "A teleport under way", the arrival.
    let mut bot = seated(&lines(&GO, &[]));
    operator_tp(&mut bot, "Home");
    assert_eq!(asked(&mut bot), [teleport("Home", HERE)]);
    hear(&mut bot, janes("go"));
    assert_eq!(asked(&mut bot), []);
    teleported(&mut bot, "Home");
    assert_eq!(asked(&mut bot), [teleport("Target", [100.0, 120.0, 25.0])]);
    // No line of `go` but the one of the firing while it waited.
    let lines = bot.take_handler_lines();
    let own: Vec<&String> = lines.iter().filter(|line| line.starts_with("handler go:")).collect();
    assert_eq!(own, ["handler go: acting on im:avatar"]);
}

#[test]
fn a_teleport_under_way_is_waited_for_until_it_fails() {
    // Scenario "A teleport under way", the failure.
    let mut bot = seated(&lines(&GO, &[]));
    operator_tp(&mut bot, "Club");
    assert_eq!(asked(&mut bot), [teleport("Club", HERE)]);
    hear(&mut bot, janes("go"));
    assert_eq!(asked(&mut bot), []);
    hear(&mut bot, SessionEvent::TeleportFailed("region \"Club\" not found".to_string()));
    assert_eq!(asked(&mut bot), [teleport("Target", [100.0, 120.0, 25.0])]);
    assert_eq!(acted(&mut bot), ["go on im:avatar"]);
}

#[test]
fn back_where_it_was_and_not_after_its_own_teleport() {
    // Scenario "Back where it was".
    let mut bot = handling(
        full(),
        "handler back event state\n\
         handler back filter add $ev.old.region == Target\n\
         handler back filter add $ev.state.region != Target\n\
         handler back action tp $ev.old.position $ev.old.region\n\
         handler back enable",
    );
    let start = Instant::now();
    arrive(&mut bot, "Target");
    stands_at(&mut bot, "Target", [100.0, 120.0, 25.0]);
    asked(&mut bot);
    after(&mut bot, start, 2);
    acted(&mut bot);
    operator_tp(&mut bot, "Home");
    assert_eq!(asked(&mut bot), [teleport("Home", HERE)]);
    teleported(&mut bot, "Home");
    asked(&mut bot);
    after(&mut bot, start, 4);
    assert_eq!(acted(&mut bot), ["back on state"]);
    assert_eq!(asked(&mut bot), [teleport("Target", [100.0, 120.0, 25.0])]);
    // Its own arrival: `state.region` is `Target`.
    hear(&mut bot, SessionEvent::RegionLeft { worn: Vec::new() });
    looks(&mut bot, None);
    hear(&mut bot, SessionEvent::RegionEntered("Target".to_string()));
    stands_at(&mut bot, "Target", [100.0, 120.0, 25.0]);
    after(&mut bot, start, 6);
    after(&mut bot, start, 10);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    assert_eq!(asked(&mut bot), []);
    assert_eq!(refusals(&mut bot), [] as [String; 0]);
}

#[test]
fn three_floats_move_it_inside_the_region() {
    let script = [
        "handler floor event im:avatar",
        "handler floor param x type float",
        "handler floor param y type float",
        "handler floor param floor type float",
        "handler floor param x set 100",
        "handler floor param y set 120",
        "handler floor param floor set 30",
        "handler floor action tp $params.x $params.y $params.floor",
        "handler floor enable",
    ];
    let mut bot = seated(&lines(&script, &[]));
    hear(&mut bot, janes("up"));
    assert_eq!(acted(&mut bot), ["floor on im:avatar"]);
    // Without a region the command fills in the one the avatar is in,
    // which the stand-in for the grid calls `Home`.
    assert_eq!(asked(&mut bot), [teleport("Home", [100.0, 120.0, 30.0])]);
    assert_eq!(mode(&mut bot), "manual");
}

#[test]
fn a_position_below_the_ground_is_refused_by_the_command() {
    // Scenario "A coordinate the command refuses".
    let mut bot = handling(
        full(),
        "handler step event state\n\
         handler step filter add $ev.old.position.z < 0\n\
         handler step action tp $ev.old.position\n\
         handler step enable",
    );
    let start = Instant::now();
    arrive(&mut bot, "Target");
    asked(&mut bot);
    after(&mut bot, start, 2);
    acted(&mut bot);
    stands_at(&mut bot, "Target", [128.0, 128.0, -3.0]);
    after(&mut bot, start, 4);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    stands_at(&mut bot, "Target", [128.0, 128.0, 25.0]);
    after(&mut bot, start, 6);
    assert_eq!(asked(&mut bot), []);
    // The handler's line, and the `tp` command's error in the line of
    // the refusal.
    let refusal = russel_core::commands::parse_tp(&["128".into(), "128".into(), "-3".into()]).unwrap_err();
    assert_eq!(
        bot.take_handler_lines(),
        [
            "handler step: acting on state".to_string(),
            format!("handler step: tp 128 128 -3 refused: {refusal}")
        ]
    );
}

#[test]
fn the_readmes_keep_takes_the_avatar_to_the_held_place() {
    let lines = readme("startup = '''\nhandler keep event placement\n");
    assert_eq!(lines.len(), 4, "{lines:?}");
    let mut bot = seated(&lines);
    operator_tp(&mut bot, "Home");
    assert_eq!(acted(&mut bot), ["keep on placement"]);
    assert_eq!(asked(&mut bot), [teleport("Home", HERE)]);
    teleported(&mut bot, "Home");
    assert_eq!(asked(&mut bot), [teleport("Target", HERE)]);
}

#[test]
fn the_readmes_back_takes_the_avatar_back_once() {
    let lines = readme("startup = '''\nhandler back event state\nhandler back filter add $ev.old.region == Target\n");
    assert_eq!(lines.len(), 5, "{lines:?}");
    let mut bot = handling(full(), &lines.join("\n"));
    let start = Instant::now();
    arrive(&mut bot, "Target");
    stands_at(&mut bot, "Target", [100.0, 120.0, 25.0]);
    asked(&mut bot);
    after(&mut bot, start, 2);
    acted(&mut bot);
    operator_tp(&mut bot, "Home");
    asked(&mut bot);
    teleported(&mut bot, "Home");
    asked(&mut bot);
    after(&mut bot, start, 4);
    assert_eq!(acted(&mut bot), ["back on state"]);
    assert_eq!(asked(&mut bot), [teleport("Target", [100.0, 120.0, 25.0])]);
    teleported(&mut bot, "Target");
    stands_at(&mut bot, "Target", [100.0, 120.0, 25.0]);
    after(&mut bot, start, 10);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    let calls = asked(&mut bot);
    assert!(!calls.iter().any(|call| matches!(call, Call::Teleport(..))), "{calls:?}");
}
