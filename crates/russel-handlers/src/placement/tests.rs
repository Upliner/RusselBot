//! The placement handler driven with typed events and a stand-in for the
//! bot's view: what it gives the bot to do, what it raises and what it
//! writes, without a bot. `bot_tests.rs` drives it through one.

use super::*;
use russel_core::config::testing::{bare, full, OBJECT, PERSIST_CFG, PERSIST_CUR};
use russel_core::config::Sit;
use russel_core::events;
use russel_core::events::TeleportEnded;
use russel_core::handler::testing::Sight;
use russel_core::handler::Handler as _;
use std::sync::mpsc::Sender;

const TP_FAILED: &str = "region \"Target\" not found";

fn object() -> Uuid {
    Uuid::parse_str(OBJECT).unwrap()
}

fn bench() -> Uuid {
    Uuid::from_bytes([9; 16])
}

fn collar() -> Who {
    Who::Object(Uuid::from_bytes([7; 16]))
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn at(region: &str, x: f32, y: f32, z: f32) -> Location {
    Location {
        region: region.to_string(),
        position: [x, y, z],
    }
}

/// Standing at this place.
fn standing(region: &str, position: Vector3) -> AvatarState {
    events::avatar_state(region, Some(position), Some(position), false, Sitting::Standing, "")
}

/// Standing at 128, 128, 25.
fn standing_in(region: &str) -> AvatarState {
    standing(region, [128.0, 128.0, 25.0])
}

/// Seated on `prim`, at `position` once the simulator has said where the
/// seat is.
fn seated(region: &str, prim: Uuid, position: Option<Vector3>) -> AvatarState {
    let on_seat = Some([0.0, 0.5, 0.6]);
    events::avatar_state(region, position, on_seat, position.is_some(), Sitting::Object(prim), "")
}

/// Seated on `prim` where the seat puts the avatar: at 129.33, 127.6,
/// 26.45.
fn seated_on(region: &str, prim: Uuid) -> AvatarState {
    seated(region, prim, Some([129.33, 127.6, 26.45]))
}

fn on_ground(region: &str) -> AvatarState {
    let here = Some([128.0, 128.0, 25.0]);
    events::avatar_state(region, here, here, false, Sitting::Ground, "")
}

/// A command as a line: its words, and how it stands to the restrictions
/// when it is not held to them.
fn shown(request: &Request, standing: Standing) -> String {
    let command = match request {
        Request::Tp(args) => format!("tp {}", args.join(" ")),
        Request::Sit(target) => format!("sit {target}"),
        Request::Stand => "stand".to_string(),
        other => panic!("{other:?}"),
    };
    match standing {
        Standing::Held => command,
        Standing::Exempt => format!("{command} (exempt)"),
        Standing::ExemptFrom(Who::Object(holder)) => format!("{command} (but for {holder})"),
        Standing::ExemptFrom(Who::Operator) => format!("{command} (but for the operator)"),
        Standing::Operator { .. } => format!("{command} (the operator's)"),
    }
}

/// A raised event as a line.
fn raised(event: &Event) -> String {
    match event {
        Event::Placement(change) => {
            let held = Placement {
                location: change.location.clone(),
                sit: change.sit,
            };
            format!("placement: {} {held}", change.mode.name())
        }
        Event::Placed { .. } => "placed".to_string(),
        other => panic!("{other:?}"),
    }
}

fn held_back(why: &str) -> Option<Verdict> {
    Some(Verdict::HeldBack {
        why: why.to_string(),
        look: false,
    })
}

fn let_through(why: &str) -> Option<Verdict> {
    Some(Verdict::LetThrough(why.to_string()))
}

/// The handler, what it is shown of the bot, and the answers its commands
/// wait for.
struct Rig {
    keeper: Keeper,
    sight: Sight,
    now: Instant,
    /// Where the commands given out are answered, oldest first.
    replies: VecDeque<Sender<Response>>,
}

impl Rig {
    fn new(config: Config) -> Rig {
        Rig {
            keeper: Keeper::from_config(&config),
            sight: Sight::default(),
            now: Instant::now(),
            replies: VecDeque::new(),
        }
    }

    /// A handler whose avatar has logged in and stands in `region`, what
    /// it said at the start taken.
    fn logged_in(config: Config, region: &str) -> Rig {
        let mut rig = Rig::new(config);
        rig.acts();
        rig.see(Some(standing_in(region)));
        rig.lines();
        rig
    }

    /// A handler with the config of `full` and this `persist` setting,
    /// whose avatar sits on the configured object: the setting applied,
    /// and what was said about it taken.
    fn in_place(setting: Persist) -> Rig {
        let mut rig = Rig::logged_in(
            Config {
                persist: setting,
                ..full()
            },
            "Target",
        );
        assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
        rig.answer(Ok("seated"));
        rig.see(Some(seated_on("Target", object())));
        rig.acts();
        rig.lines();
        rig
    }

    /// What the handler has the bot do, until it has no more to ask for.
    /// A command is taken as handed to the simulator: its `moved` event
    /// fires, as the handler's own.
    fn acts(&mut self) -> Vec<String> {
        let mut did = Vec::new();
        for _ in 0..20 {
            let Some(act) = self.keeper.next(&self.sight, self.now) else {
                return did;
            };
            match act {
                Act::Command(job) => {
                    assert_eq!(job.handler, NAME);
                    did.push(shown(&job.request, job.standing));
                    self.replies.push_back(job.reply);
                    let (kind, object) = match &job.request {
                        Request::Tp(_) => (MoveKind::Tp, None),
                        Request::Sit(target) => (MoveKind::Sit, Uuid::parse_str(target).ok()),
                        _ => (MoveKind::Stand, None),
                    };
                    let mut moved = movement(SentBy::Handler, kind, object);
                    moved.handler = Some(NAME.to_string());
                    self.fire(Event::Moved(moved));
                }
                Act::Raise(event) => did.push(raised(&event)),
                Act::Look(object) => did.push(format!("look {object}")),
                Act::Lookup(lookup) => panic!("the placement handler looks nothing up: {lookup:?}"),
            }
        }
        panic!("the handler is never done: {did:?}");
    }

    fn fire(&mut self, event: Event) {
        self.keeper.fire(&event, &self.sight, self.now);
    }

    /// The avatar's state is this from now on, and the handler is told.
    fn see(&mut self, state: Option<AvatarState>) {
        let old = std::mem::replace(&mut self.sight.state, state.clone());
        self.fire(Event::State(StateChange { time: 0, state, old }));
    }

    /// Answers the oldest command that waits.
    fn answer(&mut self, outcome: Result<&str, &str>) {
        let reply = self.replies.pop_front().expect("a command that waits");
        let response = match outcome {
            Ok(text) => Response::Ok(Some(text.to_string())),
            Err(reason) => Response::Error(reason.to_string()),
        };
        // The handler may have given the command up.
        let _ = reply.send(response);
    }

    fn lines(&mut self) -> Vec<String> {
        self.keeper.take_log()
    }

    fn command_as(&mut self, line: &str, origin: Origin) -> Result<String, String> {
        let request = Request::decode(line.as_bytes()).unwrap();
        let answer = self.keeper.command(&request, origin, &self.sight, self.now);
        answer.expect("a command of the placement")
    }

    fn command(&mut self, line: &str) -> Result<String, String> {
        self.command_as(line, Origin::Operator)
    }

    fn later(&mut self, seconds: u64) {
        self.now += secs(seconds);
    }

    /// A movement command of the operator's was handed to the simulator.
    fn operator(&mut self, kind: MoveKind, to: Option<Location>, object: Option<Uuid>) {
        let mut moved = movement(SentBy::Operator, kind, object);
        moved.to = to;
        self.fire(Event::Moved(moved));
    }

    /// A forced movement of the collar's was.
    fn forced(&mut self, kind: MoveKind, object: Option<Uuid>) {
        let mut moved = movement(SentBy::Rlv, kind, object);
        moved.sender = Some(collar());
        self.fire(Event::Moved(moved));
    }

    fn teleport_ended(&mut self, failed: Option<&str>) {
        let failed = failed.map(str::to_string);
        self.fire(Event::Teleport(TeleportEnded { time: 0, failed }));
    }

    fn held(&self) -> String {
        self.keeper.book.held().to_string()
    }

    fn is_manual(&self) -> bool {
        self.keeper.rec.is_manual()
    }

    /// When the handler is to be asked again, in seconds from now.
    fn wake_in(&self) -> Option<u64> {
        self.keeper.deadline().map(|at| at.duration_since(self.now).as_secs())
    }
}

fn movement(by: SentBy, kind: MoveKind, object: Option<Uuid>) -> Moved {
    Moved {
        time: 0,
        kind,
        by,
        handler: None,
        sender: None,
        to: None,
        object,
    }
}

fn config_holding() -> String {
    format!("placement: holding Target/128/128/25 {OBJECT}")
}

// ------------------------------------------- converge on what is held

#[test]
fn the_handler_wants_the_avatars_state_and_what_moved_it() {
    let rig = Rig::new(full());
    for name in [
        "state",
        "moved:tp",
        "moved:sit",
        "moved:stand",
        "teleport:arrived",
        "teleport:failed",
    ] {
        assert!(rig.keeper.wants(name), "{name}");
    }
    for name in ["im:avatar", "sent:im", "placement", "placed", "moved", "teleport"] {
        assert!(!rig.keeper.wants(name), "{name}");
    }
    assert_eq!(rig.keeper.name(), "placement");
}

#[test]
fn a_login_in_the_target_region_sits_without_teleporting() {
    let mut rig = Rig::new(full());
    // Before the first login: what is held is told, and nothing is done.
    assert_eq!(rig.acts(), [config_holding()]);
    assert_eq!(rig.acts(), [] as [String; 0]);
    rig.see(Some(standing_in("Target")));
    assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
    // One step at a time.
    assert_eq!(rig.acts(), [] as [String; 0]);
    assert_eq!(rig.lines(), ["not seated on the target"]);
    rig.answer(Ok("seated"));
    rig.see(Some(seated_on("Target", object())));
    assert_eq!(rig.lines()[0], format!("seated on {OBJECT}"));
    rig.later(3600);
    assert!(!rig.acts().iter().any(|act| act.starts_with("sit") || act.starts_with("tp")));
}

#[test]
fn a_start_in_another_region_teleports_then_sits() {
    let mut rig = Rig::logged_in(full(), "Home");
    assert_eq!(rig.acts(), ["tp 128 128 25 Target"]);
    assert_eq!(rig.acts(), [] as [String; 0]);
    rig.answer(Ok("arrived in Target"));
    rig.see(Some(standing_in("Target")));
    assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
}

#[test]
fn a_teleport_to_another_region_answered_before_the_state_is_not_sent_again() {
    // The bot answers the teleport when the avatar enters the region,
    // and asks the handlers before the `state` event names that region.
    // What the handler is shown then is the new region with no position
    // yet, or, with a stand-in for the simulator, still the old one.
    for shown in [None, Some(standing_in("Home"))] {
        let mut rig = Rig::logged_in(full(), "Home");
        assert_eq!(rig.acts(), ["tp 128 128 25 Target"]);
        rig.sight.state = shown.or_else(|| Some(events::avatar_state("Target", None, None, false, Sitting::Standing, "")));
        rig.answer(Ok("arrived in Target"));
        assert_eq!(rig.acts(), [] as [String; 0]);
        rig.see(Some(standing_in("Target")));
        assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
        assert!(!rig.lines().iter().any(|line| line.contains("teleport")));
    }
}

#[test]
fn kicked_while_seated_it_sits_again_after_the_login() {
    let mut rig = Rig::in_place(PERSIST_CFG);
    rig.see(None);
    // Not in a region: that is for the bot's login to mend.
    rig.later(60);
    assert_eq!(rig.acts(), [] as [String; 0]);
    assert_eq!(rig.wake_in(), None);
    rig.see(Some(standing_in("Target")));
    assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
}

#[test]
fn a_region_restart_keeps_teleporting_until_the_region_is_back() {
    let mut rig = Rig::in_place(PERSIST_CFG);
    rig.see(None);
    rig.see(Some(standing_in("Hub")));
    for expected in [10, 20, 40] {
        assert_eq!(rig.acts(), ["tp 128 128 25 Target"]);
        rig.answer(Err(TP_FAILED));
        assert_eq!(rig.acts(), [] as [String; 0]);
        let lines = rig.lines();
        let line = format!("teleport failed: {TP_FAILED}; next attempt in {expected} s");
        assert!(lines.contains(&line), "{lines:?}");
        assert_eq!(rig.wake_in(), Some(expected));
        rig.later(expected);
    }
    assert_eq!(rig.acts(), ["tp 128 128 25 Target"]);
    rig.answer(Ok("arrived in Target"));
    rig.see(Some(standing_in("Target")));
    assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
}

#[test]
fn moved_to_another_region_it_teleports_back() {
    let mut rig = Rig::in_place(PERSIST_CFG);
    rig.see(Some(standing_in("Elsewhere")));
    assert_eq!(rig.acts(), ["tp 128 128 25 Target"]);
}

#[test]
fn moved_inside_the_target_region_it_is_left_alone() {
    // Standing: nothing at all.
    let config = Config { sit: None, ..full() };
    let mut rig = Rig::logged_in(config.clone(), "Target");
    rig.acts();
    rig.teleport_ended(None);
    rig.see(Some(standing("Target", [10.0, 10.0, 25.0])));
    assert_eq!(rig.acts(), [] as [String; 0]);
    // On the ground: it is sat down again where it now is, not moved.
    let config = Config {
        sit: Some(Sit::Ground),
        persist: PERSIST_CFG,
        ..config
    };
    let mut rig = Rig::logged_in(config, "Target");
    assert_eq!(rig.acts()[0], "sit ground");
    rig.teleport_ended(None);
    assert_eq!(rig.acts(), ["sit ground"]);
    assert_eq!(rig.acts(), [] as [String; 0]);
}

#[test]
fn nothing_configured_but_the_account_holds_where_it_arrived() {
    let config = Config {
        persist: PERSIST_CUR,
        ..bare()
    };
    let mut rig = Rig::new(config);
    assert_eq!(rig.acts(), ["placement: holding unknown stand"]);
    // The first location is the one to hold; the setting is applied
    // there at once, the avatar being where it is to be.
    rig.see(Some(standing("Anywhere", [60.0, 70.0, 22.0])));
    assert_eq!(rig.acts(), ["placement: holding Anywhere/60/70/22 stand", "placed"]);
    assert_eq!(rig.lines(), ["not seated on an object", "config: persist cur cur"]);
    // It never sits by itself, and it teleports back when it is moved.
    rig.later(4000);
    assert_eq!(rig.acts(), [] as [String; 0]);
    rig.see(Some(standing_in("Elsewhere")));
    assert_eq!(rig.acts(), ["tp 60 70 22 Anywhere"]);
    rig.answer(Ok("arrived in Anywhere"));
    rig.see(Some(standing("Anywhere", [60.0, 70.0, 22.0])));
    assert_eq!(rig.acts(), ["placed"]);
}

#[test]
fn a_seat_without_a_region_sits_where_the_login_put_it() {
    let config = Config {
        sit: Some(Sit::Object(object())),
        persist: PERSIST_CFG,
        ..bare()
    };
    let mut rig = Rig::logged_in(config, "Anywhere");
    // No teleport: the avatar is where it is to be.
    assert_eq!(
        rig.acts(),
        [format!("placement: holding Anywhere/128/128/25 {OBJECT}"), format!("sit {OBJECT}")]
    );
    // The object is not in reach: after three failed sits the location
    // the login reported is gone back to like a configured one.
    for expected in [5, 10] {
        rig.answer(Err("no such object"));
        assert_eq!(rig.acts(), [] as [String; 0]);
        assert_eq!(rig.wake_in(), Some(expected));
        rig.later(expected);
        assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
    }
    rig.answer(Err("no such object"));
    assert_eq!(rig.acts(), ["tp 128 128 25 Anywhere"]);
    rig.answer(Ok("arrived in Anywhere"));
    rig.teleport_ended(None);
    // The sit goes on when its own delay is over.
    assert_eq!(rig.acts(), [] as [String; 0]);
    assert_eq!(rig.wake_in(), Some(20));
    rig.later(20);
    assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
}

#[test]
fn a_region_without_a_seat_teleports_and_then_rests() {
    let config = Config {
        sit: None,
        persist: PERSIST_CFG,
        ..full()
    };
    let mut rig = Rig::logged_in(config, "Home");
    assert_eq!(rig.acts(), ["tp 128 128 25 Target"]);
    rig.answer(Ok("arrived in Target"));
    rig.see(Some(standing_in("Target")));
    assert_eq!(rig.acts(), ["placed"]);
    rig.later(4000);
    assert_eq!(rig.acts(), [] as [String; 0]);
}

#[test]
fn a_configured_ground_sit_is_sent_once_for_each_arrival() {
    let config = Config {
        sit: Some(Sit::Ground),
        persist: PERSIST_CFG,
        ..full()
    };
    let mut rig = Rig::logged_in(config, "Home");
    // Not before the avatar is in the held region.
    assert_eq!(rig.acts(), ["tp 128 128 25 Target"]);
    rig.answer(Ok("arrived in Target"));
    rig.see(Some(standing_in("Target")));
    // The config's setting is a persist, after which a ground sit is due
    // again.
    assert_eq!(rig.acts(), ["sit ground", "placed", "sit ground"]);
    rig.see(Some(on_ground("Target")));
    assert_eq!(rig.acts(), [] as [String; 0]);
    // Seated on an object by somebody and up again: sat down again.
    rig.see(Some(seated_on("Target", bench())));
    assert_eq!(rig.acts(), [] as [String; 0]);
    rig.see(Some(standing_in("Target")));
    assert_eq!(rig.acts()[0], "sit ground");
    // The simulator does not answer a ground sit; a refusal is logged.
    rig.replies.clear();
    rig.see(Some(seated_on("Target", bench())));
    rig.see(Some(standing_in("Target")));
    assert_eq!(rig.acts()[0], "sit ground");
    rig.lines();
    rig.answer(Err("refused"));
    rig.acts();
    assert_eq!(rig.lines(), ["cannot sit on the ground: refused"]);
}

#[test]
fn stand_and_unchanged_ask_for_no_sit() {
    let mut rig = Rig::in_place(PERSIST_CFG);
    for sit in ["stand", "unchanged"] {
        rig.see(Some(seated_on("Target", bench())));
        rig.command(&format!("persist\tcfg\t{sit}")).unwrap();
        rig.acts();
        rig.see(Some(standing_in("Target")));
        rig.later(4000);
        assert_eq!(rig.acts(), [] as [String; 0], "{sit}");
    }
}

#[test]
fn in_manual_mode_the_avatar_is_left_alone() {
    let mut rig = Rig::in_place(Persist::Off);
    assert!(rig.is_manual());
    // Unseated, moved, kicked: nothing is done about any of it.
    rig.see(Some(standing_in("Target")));
    assert_eq!(rig.lines(), ["unseated"]);
    rig.see(Some(standing_in("Elsewhere")));
    rig.see(None);
    rig.see(Some(standing_in("Elsewhere")));
    rig.later(4000);
    assert_eq!(rig.acts(), [] as [String; 0]);
    assert_eq!(rig.wake_in(), None);
    // Back to holding mode: the return starts at once.
    assert_eq!(rig.command("home"), Ok(format!("Target/128/128/25 {OBJECT}")));
    assert_eq!(rig.acts(), [config_holding(), "tp 128 128 25 Target".to_string()]);
}

#[test]
fn going_manual_gives_up_the_step_under_way_without_counting_it() {
    let mut rig = Rig::logged_in(full(), "Home");
    assert_eq!(rig.acts(), ["tp 128 128 25 Target"]);
    rig.operator(MoveKind::Stand, None, None);
    assert_eq!(rig.acts(), [format!("placement: manual Target/128/128/25 {OBJECT}")]);
    // Its late failure is nobody's any more.
    rig.answer(Err("superseded by a newer teleport"));
    assert_eq!(rig.acts(), [] as [String; 0]);
    rig.command("home").unwrap();
    assert_eq!(rig.acts(), [config_holding(), "tp 128 128 25 Target".to_string()]);
    assert_eq!(rig.lines(), [] as [String; 0]);
}

#[test]
fn a_held_placement_changed_while_holding_is_acted_on_at_once() {
    let mut rig = Rig::logged_in(full(), "Home");
    assert_eq!(rig.acts(), ["tp 128 128 25 Target"]);
    rig.answer(Err(TP_FAILED));
    assert_eq!(rig.acts(), [] as [String; 0]);
    assert_eq!(rig.wake_in(), Some(10));
    // A persist names a place in another region: the delays start over.
    rig.later(1);
    rig.command("persist\tBlue Lagoon/10/20/30\tground").unwrap();
    assert_eq!(
        rig.acts(),
        ["placement: holding Blue Lagoon/10/20/30 ground", "tp 10 20 30 Blue Lagoon"]
    );
    rig.answer(Err(TP_FAILED));
    rig.acts();
    assert_eq!(rig.wake_in(), Some(10));
}

// ---------------------------------------------- backoff and reposition

#[test]
fn repeatedly_ejected_from_the_seat_it_slows_down_to_one_sit_a_minute() {
    let mut rig = Rig::in_place(PERSIST_CFG);
    let mut delays = Vec::new();
    for _ in 0..7 {
        rig.later(1);
        rig.see(Some(standing_in("Target")));
        assert_eq!(rig.acts(), [] as [String; 0]);
        let delay = rig.wake_in().expect("a delay before the next sit");
        assert_eq!(rig.lines(), [format!("unseated; sitting again in {delay} s")]);
        delays.push(delay);
        rig.later(delay);
        assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
        rig.answer(Ok("seated"));
        rig.see(Some(seated_on("Target", object())));
        rig.acts();
        rig.lines();
    }
    assert_eq!(delays, [5, 10, 20, 40, 60, 60, 60]);
    // Five minutes on the seat, and the delay starts over.
    rig.later(300);
    rig.see(Some(standing_in("Target")));
    rig.acts();
    assert_eq!(rig.wake_in(), Some(5));
}

#[test]
fn three_failed_sits_reposition_before_the_next_sit() {
    let mut rig = Rig::logged_in(
        Config {
            persist: PERSIST_CFG,
            ..full()
        },
        "Target",
    );
    for expected in [5, 10] {
        assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
        rig.answer(Err("too far away"));
        assert_eq!(rig.acts(), [] as [String; 0]);
        let lines = rig.lines();
        assert_eq!(lines, [format!("sit failed: too far away; next attempt in {expected} s")]);
        rig.later(expected);
    }
    assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
    rig.answer(Err("too far away"));
    // Still in the target region, but the next step is a teleport to
    // the held position, which does not wait for the sit's delay.
    assert_eq!(rig.acts(), ["tp 128 128 25 Target"]);
    assert_eq!(rig.lines(), ["sit failed: too far away; next attempt in 20 s"]);
    // A failed one is tried again with the teleport delay.
    rig.answer(Err(TP_FAILED));
    assert_eq!(rig.acts(), [] as [String; 0]);
    assert_eq!(rig.wake_in(), Some(10));
    rig.later(10);
    assert_eq!(rig.acts(), ["tp 128 128 25 Target"]);
    rig.answer(Ok("arrived in Target"));
    rig.teleport_ended(None);
    // The sit goes on when its own delay is over, and the count starts
    // again.
    rig.later(10);
    assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
    rig.answer(Err("too far away"));
    rig.acts();
    assert_eq!(rig.wake_in(), Some(40));
    rig.later(40);
    assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
}

#[test]
fn a_step_lost_with_the_session_is_not_a_failed_attempt() {
    let mut rig = Rig::logged_in(full(), "Home");
    assert_eq!(rig.acts(), ["tp 128 128 25 Target"]);
    // The session is lost, and the commands answer what waited.
    rig.sight.state = None;
    rig.answer(Err("the session was lost"));
    assert_eq!(rig.acts(), [] as [String; 0]);
    rig.see(None);
    assert_eq!(rig.lines(), [] as [String; 0]);
    rig.see(Some(standing_in("Home")));
    assert_eq!(rig.acts(), ["tp 128 128 25 Target"]);
}

// ------------------------------- the seat the simulator names, or not

#[test]
fn a_sit_answered_well_counts_whatever_prim_the_simulator_names() {
    // The config names a child prim; the simulator seats the avatar on
    // the root.
    let root = Uuid::from_u128(2);
    let mut rig = Rig::logged_in(
        Config {
            persist: PERSIST_CFG,
            ..full()
        },
        "Target",
    );
    assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
    rig.answer(Ok("seated"));
    rig.see(Some(seated_on("Target", root)));
    assert_eq!(rig.lines(), [format!("seated on {root}")]);
    assert_eq!(rig.acts(), ["placed"]);
    rig.lines();
    // Until the avatar stands up: a sit nobody asked for counts only by
    // the prim named.
    rig.see(Some(standing_in("Target")));
    rig.see(Some(seated_on("Target", root)));
    let lines = rig.lines();
    assert_eq!(lines[1], format!("seated on {root}, which is not the target"));
    rig.later(5);
    assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
    // The simulator shows the avatar where it is already, and answers.
    rig.answer(Ok("seated"));
    assert_eq!(rig.acts(), ["placed"]);
    assert_eq!(rig.lines(), [format!("seated on {root}")]);
}

#[test]
fn a_seat_the_simulator_has_not_named_tells_nothing() {
    let mut rig = Rig::logged_in(full(), "Target");
    assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
    let here = Some([128.0, 128.0, 25.0]);
    let unnamed = events::avatar_state("Target", here, here, false, Sitting::Unnamed, "");
    rig.see(Some(unnamed));
    assert_eq!(rig.lines(), [] as [String; 0]);
    assert_eq!(rig.acts(), [] as [String; 0]);
    // Its sit is confirmed later.
    rig.answer(Ok("seated"));
    rig.see(Some(seated("Target", object(), None)));
    assert_eq!(rig.lines(), [format!("seated on {OBJECT}")]);
}

// ----------------------------------------- steps RLV restrictions hold

const CAGED: &str = "tploc, held by Cage <08080808-0808-0808-0808-080808080808>";

#[test]
fn a_step_a_restriction_forbids_is_held_back_and_said_once() {
    // Caged: moved to another region, where a cage holds `tploc`.
    let mut rig = Rig::in_place(PERSIST_CFG);
    rig.sight.teleport = held_back(CAGED);
    rig.see(Some(standing_in("Elsewhere")));
    rig.lines();
    assert_eq!(rig.acts(), [] as [String; 0]);
    assert_eq!(rig.lines(), [format!("rlv: holding back the teleport to \"Target\": {CAGED}")]);
    assert!(!rig.is_manual());
    // Asked about again whenever the handler is, and not said again.
    rig.sight.asked.borrow_mut().clear();
    rig.later(3600);
    assert_eq!(rig.acts(), [] as [String; 0]);
    assert_eq!(rig.lines(), [] as [String; 0]);
    let asked = rig.sight.asked.borrow().clone();
    assert_eq!(asked, [(Step::Teleport(at("Target", 128.0, 128.0, 25.0)), Standing::Held)]);
    // No backoff from waiting, and nothing to wake for.
    assert_eq!(rig.wake_in(), None);
    // Another reason is another line.
    rig.sight.teleport = held_back("tploc, held by operator");
    rig.acts();
    assert_eq!(
        rig.lines(),
        [
            "rlv: no longer holding back the teleport to \"Target\"",
            "rlv: holding back the teleport to \"Target\": tploc, held by operator"
        ]
    );
    // Released: the teleport starts at once, with the delay it would
    // have had before.
    rig.sight.teleport = None;
    assert_eq!(rig.acts(), ["tp 128 128 25 Target"]);
    assert_eq!(rig.lines(), ["rlv: no longer holding back the teleport to \"Target\""]);
    rig.answer(Err(TP_FAILED));
    rig.acts();
    assert_eq!(rig.wake_in(), Some(10));
}

#[test]
fn the_persist_override_setting_lets_a_step_through_and_says_so() {
    // Teleports only: the teleport goes ahead as one no restriction
    // holds, and the sit is held back.
    let mut rig = Rig::in_place(PERSIST_CFG);
    rig.sight.teleport = let_through(CAGED);
    rig.sight.sit = held_back("sit, held by Collar");
    rig.see(Some(standing_in("Elsewhere")));
    rig.lines();
    assert_eq!(rig.acts(), ["tp 128 128 25 Target (exempt)"]);
    assert_eq!(
        rig.lines(),
        [format!(
            "rlv: the teleport to \"Target\" goes ahead although {CAGED}: persist override tp"
        )]
    );
    rig.answer(Ok("arrived in Target"));
    rig.see(Some(standing_in("Target")));
    rig.lines();
    assert_eq!(rig.acts(), [] as [String; 0]);
    assert_eq!(rig.lines(), [format!("rlv: holding back the sit on {OBJECT}: sit, held by Collar")]);
    // Switched while a step waits.
    rig.sight.sit = let_through("sit, held by Collar");
    assert_eq!(rig.acts(), [format!("sit {OBJECT} (exempt)")]);
    assert_eq!(
        rig.lines(),
        [
            format!("rlv: no longer holding back the sit on {OBJECT}"),
            format!("rlv: the sit on {OBJECT} goes ahead although sit, held by Collar: persist override sit")
        ]
    );
}

#[test]
fn a_persist_is_accepted_and_its_stand_held_back() {
    // A chair holds `unsit` and the avatar sits on it.
    let mut rig = Rig::in_place(PERSIST_CFG);
    rig.sight.stand = held_back("unsit, held by Chair");
    assert_eq!(
        rig.command("persist\tcur\tstand"),
        Ok("Target/129.33/127.6/26.45 stand".to_string())
    );
    assert_eq!(rig.acts(), ["placement: holding Target/129.33/127.6/26.45 stand"]);
    assert_eq!(rig.lines(), ["rlv: holding back the stand: unsit, held by Chair"]);
    assert_eq!(rig.acts(), [] as [String; 0]);
    assert_eq!(rig.lines(), [] as [String; 0]);
    // Stand under the setting: it goes ahead as one nothing holds.
    rig.sight.stand = let_through("unsit, held by Chair");
    assert_eq!(rig.acts(), ["stand (exempt)", "placed"]);
    assert_eq!(
        rig.lines(),
        [
            "rlv: standing up although unsit, held by Chair: persist override sit",
            "rlv: no longer holding back the stand"
        ]
    );
    // Once: the avatar is not kept standing when it sits down later.
    rig.see(Some(standing_in("Target")));
    rig.see(Some(seated_on("Target", object())));
    assert_eq!(rig.acts(), [] as [String; 0]);
    // A stand that is lifted before it could be given is not owed.
    let mut rig = Rig::in_place(PERSIST_CFG);
    rig.sight.stand = held_back("unsit, held by Chair");
    rig.command("persist\tcur\tstand").unwrap();
    rig.acts();
    rig.lines();
    rig.see(Some(standing_in("Target")));
    rig.sight.stand = None;
    assert_eq!(rig.acts(), ["placed"]);
    assert_eq!(rig.lines(), ["not seated on an object", "rlv: no longer holding back the stand"]);
    // A stand the simulator connection does not take is said.
    let mut rig = Rig::in_place(PERSIST_CFG);
    rig.command("persist\tcur\tground").unwrap();
    assert_eq!(rig.acts()[1], "stand");
    rig.answer(Err("not connected"));
    rig.acts();
    assert_eq!(rig.lines(), ["cannot stand up: not connected"]);
}

#[test]
fn a_seat_held_back_for_want_of_its_distance_is_looked_for() {
    let mut rig = Rig::logged_in(
        Config {
            persist: PERSIST_CFG,
            ..full()
        },
        "Target",
    );
    let why = "sittp:20, held by Collar (the object's distance is not known)";
    rig.sight.sit = Some(Verdict::HeldBack {
        why: why.to_string(),
        look: true,
    });
    // The scan is asked for once.
    assert_eq!(rig.acts(), [format!("look {OBJECT}")]);
    assert_eq!(rig.lines(), [format!("rlv: holding back the sit on {OBJECT}: {why}")]);
    assert_eq!(rig.acts(), [] as [String; 0]);
    // Described and within reach: seated at once.
    rig.sight.sit = None;
    assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
    assert_eq!(rig.lines(), [format!("rlv: no longer holding back the sit on {OBJECT}")]);
    // Out of reach once described: it stays held back, and no scan is
    // asked for.
    let mut rig = Rig::logged_in(full(), "Target");
    rig.sight.sit = held_back("sittp, held by Collar (the object is 30 m away)");
    assert_eq!(rig.acts(), [] as [String; 0]);
    assert_eq!(
        rig.lines(),
        [format!(
            "rlv: holding back the sit on {OBJECT}: sittp, held by Collar (the object is 30 m away)"
        )]
    );
}

#[test]
fn an_exempt_persist_exempts_the_way_to_what_it_holds() {
    let mut rig = Rig::logged_in(full(), "Home");
    rig.sight.teleport = held_back(CAGED);
    rig.sight.sit = held_back("sit, held by Collar");
    assert_eq!(rig.acts(), [] as [String; 0]);
    // The one command an override exempts: its steps are given as ones
    // no restriction holds, until the placement is reached.
    rig.command_as("home", Origin::Exempt).unwrap();
    assert_eq!(rig.acts(), ["tp 128 128 25 Target (exempt)"]);
    let asked = rig.sight.asked.borrow().last().cloned();
    assert_eq!(asked, Some((Step::Teleport(at("Target", 128.0, 128.0, 25.0)), Standing::Exempt)));
    rig.answer(Ok("arrived in Target"));
    rig.see(Some(standing_in("Target")));
    assert_eq!(rig.acts(), [format!("sit {OBJECT} (exempt)")]);
    rig.answer(Ok("seated"));
    rig.see(Some(seated_on("Target", object())));
    rig.acts();
    // Reached: from here on the restrictions hold again.
    rig.later(1);
    rig.see(Some(standing_in("Target")));
    rig.later(5);
    rig.acts();
    assert_eq!(rig.sight.asked.borrow().last().map(|(_, standing)| *standing), Some(Standing::Held));
    // The next persist is an ordinary one, and manual mode ends it too.
    rig.command_as("home", Origin::Exempt).unwrap();
    assert!(rig.keeper.exempt);
    rig.command("home").unwrap();
    assert!(!rig.keeper.exempt);
    rig.command_as("persist\tcfg\tcfg", Origin::Exempt).unwrap();
    rig.operator(MoveKind::Stand, None, None);
    assert!(!rig.keeper.exempt);
}

// ----------------------------------------------- persist and home

#[test]
fn persist_takes_the_current_values_from_the_bot() {
    let mut rig = Rig::in_place(Persist::Off);
    // Seated: the seated position and the prim the simulator named.
    assert_eq!(rig.command("persist"), Ok(format!("Target/129.33/127.6/26.45 {OBJECT}")));
    assert!(!rig.is_manual());
    // The avatar stays seated without a new sit request.
    assert_eq!(
        rig.acts(),
        [
            format!("placement: holding Target/129.33/127.6/26.45 {OBJECT}"),
            "placed".to_string()
        ]
    );
    // On the ground and standing.
    rig.see(Some(on_ground("Target")));
    assert_eq!(rig.command("persist\tcur"), Ok("Target/128/128/25 ground".to_string()));
    rig.see(Some(standing_in("Target")));
    assert_eq!(rig.command("persist\tcur\tcur"), Ok("Target/128/128/25 stand".to_string()));
    // A seat the simulator has not named cannot be `cur`.
    let here = Some([128.0, 128.0, 25.0]);
    rig.see(Some(events::avatar_state("Target", here, here, false, Sitting::Unnamed, "")));
    let reason = rig.command("persist").unwrap_err();
    assert!(reason.contains("has not said what the avatar sits on"), "{reason}");
    assert_eq!(rig.held(), "Target/128/128/25 stand");
    // Until the simulator has said where the seat is, the position is
    // the one from before the sit.
    rig.see(Some(standing("Target", [100.0, 100.0, 25.0])));
    rig.see(Some(seated("Target", bench(), None)));
    assert_eq!(rig.command("persist"), Ok(format!("Target/100/100/25 {}", bench())));
}

#[test]
fn persist_of_current_values_is_refused_while_the_avatar_is_in_no_region() {
    let mut rig = Rig::new(full());
    rig.acts();
    rig.operator(MoveKind::Stand, None, None);
    rig.acts();
    for line in ["persist", "persist\tcur", "persist\tcfg\tcur", "persist\tcur\tstand"] {
        assert_eq!(
            rig.command(line),
            Err(russel_protocol::session::NOT_CONNECTED.to_string()),
            "{line}"
        );
    }
    // Nothing changed: not the placement, not the mode.
    assert_eq!(rig.held(), format!("Target/128/128/25 {OBJECT}"));
    assert!(rig.is_manual());
    assert_eq!(rig.acts(), [] as [String; 0]);
    // Malformed arguments change nothing either.
    let reason = rig.command("persist\tTarget/128/128\tstand").unwrap_err();
    assert!(
        reason.contains("Target/128/128") && reason.contains("<region>/<x>/<y>/<z>"),
        "{reason}"
    );
    let reason = rig.command("persist\tcfg\tchair").unwrap_err();
    assert!(reason.contains("chair") && reason.contains("unchanged"), "{reason}");
    assert!(rig.is_manual());
    // What needs no simulator is taken: the next login goes there.
    assert_eq!(
        rig.command("persist\tBlue Lagoon/128/128/25\tground"),
        Ok("Blue Lagoon/128/128/25 ground".to_string())
    );
    assert_eq!(rig.acts(), ["placement: holding Blue Lagoon/128/128/25 ground"]);
    assert_eq!(rig.command("persist\tcfg\tcfg"), Ok(format!("Target/128/128/25 {OBJECT}")));
    // Another command is none of the placement's.
    let status = Request::decode(b"status").unwrap();
    assert_eq!(rig.keeper.command(&status, Origin::Operator, &rig.sight, rig.now), None);
}

#[test]
fn home_returns_to_the_last_persist_or_else_to_the_config() {
    let mut rig = Rig::new(full());
    rig.operator(MoveKind::Stand, None, None);
    // No persist yet: the config placement.
    assert_eq!(rig.command("home"), Ok(format!("Target/128/128/25 {OBJECT}")));
    assert!(!rig.is_manual());
    // After a persist: that one, also from manual mode.
    rig.command("persist\tBlue Lagoon/10/20/30\tunchanged").unwrap();
    rig.operator(MoveKind::Stand, None, None);
    assert!(rig.is_manual());
    assert_eq!(rig.command("home"), Ok("Blue Lagoon/10/20/30 unchanged".to_string()));
    assert!(!rig.is_manual());
}

#[test]
fn a_handlers_home_holds_the_last_placement_and_is_never_exempt() {
    let handler = Origin::Handler(Standing::Held);
    let mut rig = Rig::new(full());
    rig.command("persist\tBlue Lagoon/10/20/30\tunchanged").unwrap();
    rig.operator(MoveKind::Stand, None, None);
    assert!(rig.is_manual());
    // From manual mode: holding again, with the answer `persist last
    // last` gives.
    let persisted = rig.command("persist\tlast\tlast");
    rig.operator(MoveKind::Stand, None, None);
    assert!(rig.is_manual());
    assert_eq!(rig.command_as("home", handler), persisted);
    assert!(!rig.is_manual());
    assert!(!rig.keeper.exempt);
    // Its steps are held back naming the restriction where the
    // operator's are, and a handler's exempt standing does not make it
    // the exempt command.
    let held = format!("rlv: holding back the teleport to \"Target\": {CAGED}");
    for origin in [handler, Origin::Handler(Standing::Exempt), Origin::Operator] {
        let mut rig = Rig::logged_in(full(), "Home");
        rig.sight.teleport = held_back(CAGED);
        rig.command_as("home", origin).unwrap();
        assert!(!rig.keeper.exempt, "{origin:?}");
        assert_eq!(rig.acts(), [] as [String; 0], "{origin:?}");
        assert_eq!(rig.lines(), std::slice::from_ref(&held), "{origin:?}");
        let asked = rig.sight.asked.borrow().last().cloned();
        assert_eq!(asked, Some((Step::Teleport(at("Target", 128.0, 128.0, 25.0)), Standing::Held)));
    }
    // The operator's exempt command goes where none of these did.
    let mut rig = Rig::logged_in(full(), "Home");
    rig.sight.teleport = held_back(CAGED);
    rig.command_as("home", Origin::Exempt).unwrap();
    assert_eq!(rig.acts(), ["tp 128 128 25 Target (exempt)"]);
}

#[test]
fn last_cmd_is_what_the_operators_last_tp_and_sit_named() {
    let mut rig = Rig::logged_in(
        Config {
            persist: PERSIST_CFG,
            ..full()
        },
        "Target",
    );
    // None yet: as `last`, which is the config.
    assert_eq!(
        rig.command("persist\tlast_cmd\tlast_cmd"),
        Ok(format!("Target/128/128/25 {OBJECT}"))
    );
    // A `tp` with where it went, and a `sit`, once they were handed to
    // the simulator.
    rig.operator(MoveKind::Tp, Some(at("Home", 100.0, 120.0, 30.0)), None);
    rig.operator(MoveKind::Sit, None, Some(bench()));
    assert_eq!(
        rig.command("persist\tlast_cmd\tlast_cmd"),
        Ok(format!("Home/100/120/30 {}", bench()))
    );
    rig.operator(MoveKind::Sit, None, None);
    assert_eq!(rig.command("persist\tcfg\tlast_cmd"), Ok("Target/128/128/25 ground".to_string()));
    // An accepted offer, a `requesttp` and a `stand` do not count.
    rig.operator(MoveKind::Tp, None, None);
    rig.operator(MoveKind::Stand, None, None);
    assert_eq!(rig.command("persist\tlast_cmd\tlast_cmd"), Ok("Home/100/120/30 ground".to_string()));
    // Nor do a forced RLV command, a handler's or the bot's own.
    for by in [SentBy::Rlv, SentBy::Handler, SentBy::Bot] {
        let mut tp = movement(by, MoveKind::Tp, None);
        tp.to = Some(at("Elsewhere", 1.0, 2.0, 3.0));
        rig.fire(Event::Moved(tp));
        rig.fire(Event::Moved(movement(by, MoveKind::Sit, Some(object()))));
    }
    assert_eq!(rig.command("persist\tlast_cmd\tlast_cmd"), Ok("Home/100/120/30 ground".to_string()));
}

#[test]
fn a_location_and_a_seat_must_agree_on_the_region() {
    let mut rig = Rig::in_place(PERSIST_CFG);
    // The avatar sat on the configured object in `Target`.
    let reason = rig.command(&format!("persist\tHome/1/2/3\t{OBJECT}")).unwrap_err();
    assert!(reason.contains("\"Target\"") && reason.contains("\"Home\""), "{reason}");
    // An object the bot has learned in the region the avatar is in.
    rig.see(Some(standing_in("Home")));
    rig.sight.learned = vec![bench()];
    let reason = rig.command(&format!("persist\tTarget/1/2/3\t{}", bench())).unwrap_err();
    assert!(reason.contains("\"Home\"") && reason.contains("\"Target\""), "{reason}");
    assert_eq!(rig.held(), format!("Target/128/128/25 {OBJECT}"));
    // One it has not met passes.
    assert!(rig.command(&format!("persist\tHome/1/2/3\t{}", Uuid::from_u128(77))).is_ok());
}

#[test]
fn a_persist_stands_the_avatar_up_only_when_its_sit_state_needs_it() {
    // `stand`: from an object, and from the ground.
    let mut rig = Rig::in_place(PERSIST_CFG);
    rig.command("persist\tcur\tstand").unwrap();
    assert_eq!(
        rig.acts(),
        ["placement: holding Target/129.33/127.6/26.45 stand", "stand", "placed"]
    );
    rig.see(Some(on_ground("Target")));
    rig.command("persist\tcfg\tstand").unwrap();
    assert_eq!(rig.acts(), ["placement: holding Target/128/128/25 stand", "stand", "placed"]);
    // Standing already: nothing is sent.
    rig.see(Some(standing_in("Target")));
    rig.command("persist\tcfg\tstand").unwrap();
    assert_eq!(rig.acts(), [] as [String; 0]);
    // `ground`: off an object, so that the ground sit can follow.
    rig.see(Some(seated_on("Target", bench())));
    rig.command("persist\tcfg\tground").unwrap();
    assert_eq!(rig.acts(), ["placement: holding Target/128/128/25 ground", "stand"]);
    rig.see(Some(standing_in("Target")));
    assert_eq!(rig.acts(), ["sit ground", "placed"]);
    // An object and `unchanged`: never.
    rig.see(Some(seated_on("Target", bench())));
    rig.command("persist\tcfg\tunchanged").unwrap();
    assert_eq!(rig.acts(), ["placement: holding Target/128/128/25 unchanged", "placed"]);
}

// ------------------------------------------------- placement and placed

#[test]
fn a_placement_event_is_raised_when_what_is_held_or_the_mode_changes() {
    // At the start, before the first login: what the config describes.
    let mut rig = Rig::new(full());
    assert_eq!(rig.acts(), [config_holding()]);
    rig.see(Some(standing_in("Target")));
    assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
    rig.answer(Ok("seated"));
    rig.see(Some(seated_on("Target", object())));
    rig.acts();
    assert!(rig.is_manual());
    // Persist: where the avatar is, and the sit state.
    rig.command("persist\tcur\tunchanged").unwrap();
    assert_eq!(rig.acts(), ["placement: holding Target/129.33/127.6/26.45 unchanged", "placed"]);
    // Manual: the mode, and the held placement as it was.
    rig.operator(MoveKind::Stand, None, None);
    assert_eq!(rig.acts(), ["placement: manual Target/129.33/127.6/26.45 unchanged"]);
    // Back to holding: the mode. The avatar was found there before, and
    // is not found again.
    rig.command("home").unwrap();
    assert_eq!(rig.acts(), ["placement: holding Target/129.33/127.6/26.45 unchanged"]);
    // Nothing changed: `home` while holding and in place.
    rig.command("home").unwrap();
    assert_eq!(rig.acts(), [] as [String; 0]);
}

#[test]
fn placed_is_raised_each_time_the_avatar_comes_to_be_in_place() {
    // After the start, and before the config's setting is applied.
    let mut rig = Rig::logged_in(
        Config {
            persist: PERSIST_CUR,
            ..full()
        },
        "Target",
    );
    assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
    rig.answer(Ok("seated"));
    // Seated, and the simulator has not said where the seat is: it
    // waits, for at most ten seconds.
    rig.see(Some(seated("Target", object(), None)));
    assert_eq!(rig.acts(), [] as [String; 0]);
    assert_eq!(rig.wake_in(), Some(10));
    rig.later(4);
    assert_eq!(rig.acts(), [] as [String; 0]);
    assert_eq!(rig.wake_in(), Some(6));
    rig.see(Some(seated_on("Target", object())));
    assert_eq!(
        rig.acts(),
        [
            "placed".to_string(),
            format!("placement: holding Target/129.33/127.6/26.45 {OBJECT}")
        ]
    );
    assert_eq!(rig.lines().last().map(String::as_str), Some("config: persist cur cur"));
    // Staying in place: no further one.
    rig.later(3600);
    rig.see(Some(seated("Target", object(), Some([129.4, 127.6, 26.45]))));
    assert_eq!(rig.acts(), [] as [String; 0]);
    // Back in place: unseated, and seated again.
    rig.see(Some(standing_in("Target")));
    assert_eq!(rig.acts(), [] as [String; 0]);
    rig.later(5);
    assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
    rig.answer(Ok("seated"));
    rig.see(Some(seated_on("Target", object())));
    assert_eq!(rig.acts(), ["placed"]);
    // After a login.
    rig.see(None);
    rig.see(Some(standing_in("Target")));
    assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
    rig.answer(Ok("seated"));
    rig.see(Some(seated_on("Target", object())));
    assert_eq!(rig.acts(), ["placed"]);
    // In manual mode the bot finds nothing: the operator's own way to
    // the held seat raises none.
    rig.operator(MoveKind::Stand, None, None);
    rig.see(Some(standing_in("Target")));
    rig.operator(MoveKind::Sit, None, Some(object()));
    rig.see(Some(seated_on("Target", object())));
    assert_eq!(rig.acts(), [format!("placement: manual Target/129.33/127.6/26.45 {OBJECT}")]);
    // Nor does `home` then: nothing is held that was not, and the avatar
    // was not found out of its place.
    rig.command("home").unwrap();
    assert_eq!(rig.acts(), [format!("placement: holding Target/129.33/127.6/26.45 {OBJECT}")]);
    // Off the seat in manual mode, and back to holding: found out of
    // place, seated again, and placed.
    rig.operator(MoveKind::Stand, None, None);
    rig.see(Some(standing_in("Target")));
    rig.command("home").unwrap();
    let acts = rig.acts();
    assert_eq!(acts.last(), Some(&format!("sit {OBJECT}")), "{acts:?}");
    rig.answer(Ok("seated"));
    rig.see(Some(seated_on("Target", object())));
    assert_eq!(rig.acts(), ["placed"]);
}

#[test]
fn the_seated_position_is_waited_for_ten_seconds_and_no_longer() {
    let mut rig = Rig::logged_in(
        Config {
            persist: PERSIST_CUR,
            ..full()
        },
        "Target",
    );
    rig.see(Some(standing("Target", [100.0, 100.0, 25.0])));
    assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
    rig.answer(Ok("seated"));
    rig.see(Some(seated("Target", object(), None)));
    rig.acts();
    rig.lines();
    rig.later(10);
    assert_eq!(
        rig.acts(),
        ["placed".to_string(), format!("placement: holding Target/100/100/25 {OBJECT}")]
    );
    assert_eq!(
        rig.lines(),
        [
            "the simulator has not said where the seat is within 10 s; persisting the position from before the sit",
            "config: persist cur cur"
        ]
    );
}

#[test]
fn the_configs_setting_is_applied_once_the_avatar_is_in_place() {
    // Off, which no setting is too: placed, and then manual mode.
    let mut rig = Rig::logged_in(full(), "Target");
    assert_eq!(rig.acts(), [format!("sit {OBJECT}")]);
    rig.answer(Ok("seated"));
    rig.see(Some(seated_on("Target", object())));
    assert_eq!(
        rig.acts(),
        ["placed".to_string(), format!("placement: manual Target/128/128/25 {OBJECT}")]
    );
    assert_eq!(
        rig.lines().last().map(String::as_str),
        Some("the avatar is in place and `persist` is off")
    );
    // Unseated, it does not sit again.
    rig.see(Some(standing_in("Target")));
    rig.later(60);
    assert_eq!(rig.acts(), [] as [String; 0]);
    // `cfg`: the configured position and seat, before and after.
    let rig = Rig::in_place(PERSIST_CFG);
    assert_eq!(rig.held(), format!("Target/128/128/25 {OBJECT}"));
    assert!(!rig.is_manual());
    // Different values for the location and the sit state.
    let root = Uuid::from_u128(2);
    let mixed = Persist::On {
        position: Source::Cfg,
        sit: Source::Cur,
    };
    let mut rig = Rig::logged_in(Config { persist: mixed, ..full() }, "Target");
    rig.acts();
    rig.answer(Ok("seated"));
    rig.see(Some(seated_on("Target", root)));
    rig.acts();
    assert_eq!(rig.held(), format!("Target/128/128/25 {root}"));
    assert_eq!(rig.lines().last().map(String::as_str), Some("config: persist cfg cur"));
    // Nothing but the account, and no setting: manual mode as soon as
    // the avatar is connected.
    let mut rig = Rig::new(bare());
    rig.acts();
    rig.see(Some(standing_in("Home")));
    assert_eq!(
        rig.acts(),
        [
            "placement: holding Home/128/128/25 stand",
            "placed",
            "placement: manual Home/128/128/25 stand"
        ]
    );
    rig.see(Some(standing_in("Elsewhere")));
    assert_eq!(rig.acts(), [] as [String; 0]);
}

#[test]
fn the_configs_setting_is_applied_at_most_once_and_not_after_the_operator() {
    // The operator acts first.
    let config = Config {
        persist: PERSIST_CUR,
        ..full()
    };
    let mut rig = Rig::logged_in(config.clone(), "Target");
    rig.operator(MoveKind::Tp, Some(at("Home", 128.0, 128.0, 25.0)), None);
    assert!(rig.is_manual());
    assert_eq!(rig.keeper.startup, None);
    // A persist or a home replaces it; a refused one does not.
    for line in ["home", "persist\tcfg\tcfg"] {
        let mut rig = Rig::new(config.clone());
        rig.command(line).unwrap();
        assert_eq!(rig.keeper.startup, None, "{line}");
    }
    let mut rig = Rig::new(config.clone());
    assert!(rig.command("persist").is_err());
    assert_eq!(rig.keeper.startup, Some(PERSIST_CUR));
    // A session lost before the placement is reached does not cancel it.
    let mut rig = Rig::logged_in(config.clone(), "Target");
    rig.acts();
    rig.see(None);
    assert_eq!(rig.keeper.startup, Some(PERSIST_CUR));
    // A seat that is never reached: the sits go on, and it is not applied.
    let mut rig = Rig::logged_in(config, "Target");
    for _ in 0..2 {
        rig.acts();
        rig.answer(Err("no such object"));
        rig.acts();
        rig.later(60);
    }
    assert_eq!(rig.keeper.startup, Some(PERSIST_CUR));
    assert_eq!(rig.held(), format!("Target/128/128/25 {OBJECT}"));
    // Applied once: after it, a login does not apply it again.
    let mut rig = Rig::in_place(PERSIST_CFG);
    assert_eq!(rig.keeper.startup, None);
    rig.see(None);
    rig.see(Some(standing_in("Target")));
    rig.acts();
    assert_eq!(rig.lines(), ["not seated on the target"]);
}

// --------------------------------- forced movements and what is held

/// A handler that holds the config's chair and sits on it, with forced
/// movements followed or dropped.
fn on_the_chair(follows: bool) -> Rig {
    let mut rig = Rig::in_place(PERSIST_CFG);
    rig.sight.follows = follows;
    rig
}

fn held_chair() -> String {
    format!("Target/128/128/25 {OBJECT}")
}

#[test]
fn a_movement_of_the_operator_the_bot_or_another_handler_goes_manual() {
    for by in [SentBy::Operator, SentBy::Bot, SentBy::Handler] {
        let mut rig = on_the_chair(true);
        let mut moved = movement(by, MoveKind::Tp, None);
        moved.handler = (by == SentBy::Handler).then(|| "scripted".to_string());
        rig.fire(Event::Moved(moved));
        assert!(rig.is_manual(), "{by:?}");
        assert_eq!(rig.acts(), [format!("placement: manual {}", held_chair())]);
    }
    // Its own commands do not.
    let mut rig = on_the_chair(true);
    let mut own = movement(SentBy::Handler, MoveKind::Stand, None);
    own.handler = Some(NAME.to_string());
    rig.fire(Event::Moved(own));
    assert!(!rig.is_manual());
}

#[test]
fn a_dropped_forced_movement_goes_manual_and_keeps_what_was_held() {
    for (kind, object) in [
        (MoveKind::Stand, None),
        (MoveKind::Sit, Some(bench())),
        (MoveKind::Sit, None),
        (MoveKind::Tp, None),
    ] {
        let mut rig = on_the_chair(false);
        rig.forced(kind, object);
        assert!(rig.is_manual(), "{kind:?}");
        assert_eq!(rig.acts(), [format!("placement: manual {}", held_chair())]);
        assert_eq!(rig.lines(), [] as [String; 0]);
        // Nothing more happens, whatever comes of it.
        rig.see(Some(standing_in("Target")));
        rig.teleport_ended(None);
        rig.later(60);
        assert_eq!(rig.acts(), [] as [String; 0]);
        // `home` returns to the chair.
        assert_eq!(rig.command("home"), Ok(held_chair()));
        assert_eq!(
            rig.acts(),
            [format!("placement: holding {}", held_chair()), format!("sit {OBJECT}")]
        );
    }
}

#[test]
fn a_followed_forced_sit_holds_the_seat_from_the_sit_on() {
    let mut rig = on_the_chair(true);
    let bench = bench();
    rig.forced(MoveKind::Sit, Some(bench));
    // No manual mode: the place the avatar is at and the bench are held
    // at once.
    assert!(!rig.is_manual());
    assert_eq!(rig.lines(), [format!("rlv: following: persist cur {bench}")]);
    assert_eq!(rig.acts(), [format!("placement: holding Target/129.33/127.6/26.45 {bench}")]);
    // The forced sit is under way: the handler waits one sit delay
    // before a sit of its own.
    assert_eq!(rig.wake_in(), Some(5));
    // The simulator seats the avatar on the bench.
    rig.see(Some(seated("Target", bench, None)));
    assert_eq!(rig.lines(), [format!("seated on {bench}")]);
    assert_eq!(rig.acts(), [] as [String; 0]);
    assert_eq!(rig.wake_in(), Some(10));
    // Once the seated position is known: that position and the prim the
    // simulator named.
    rig.see(Some(seated("Target", bench, Some([131.0, 64.5, 23.0]))));
    assert_eq!(
        rig.acts(),
        ["placed".to_string(), format!("placement: holding Target/131/64.5/23 {bench}")]
    );
    assert_eq!(rig.lines(), ["rlv: following: persist cur cur"]);
    // Unseated, it sits on the bench again: held to all restrictions
    // but those of the sender of the forced sit.
    rig.see(Some(standing_in("Target")));
    rig.later(5);
    assert_eq!(rig.acts(), [format!("sit {bench} (but for {})", Uuid::from_bytes([7; 16]))]);
    // `home` returns to it: each was a persist.
    rig.operator(MoveKind::Tp, Some(at("Home", 128.0, 128.0, 25.0)), None);
    assert_eq!(rig.command("home"), Ok(format!("Target/131/64.5/23 {bench}")));
}

#[test]
fn a_followed_forced_sit_that_fails_is_tried_again_by_the_handler() {
    let mut rig = on_the_chair(true);
    let nothing = Uuid::from_u128(404);
    rig.forced(MoveKind::Sit, Some(nothing));
    // The chair is no longer held.
    assert_eq!(rig.held(), format!("Target/129.33/127.6/26.45 {nothing}"));
    // The avatar is still on the chair, which is not the target.
    assert_eq!(rig.acts().len(), 1);
    rig.later(4);
    assert_eq!(rig.acts(), [] as [String; 0]);
    rig.later(1);
    let sit = format!("sit {nothing} (but for {})", Uuid::from_bytes([7; 16]));
    assert_eq!(rig.acts(), std::slice::from_ref(&sit));
    rig.answer(Err("no such object"));
    assert_eq!(rig.acts(), [] as [String; 0]);
    assert_eq!(rig.wake_in(), Some(5));
    rig.later(5);
    assert_eq!(rig.acts(), [sit]);
}

#[test]
fn the_seated_position_of_a_followed_sit_is_not_waited_for_longer_than_ten_seconds() {
    let mut rig = on_the_chair(true);
    rig.see(Some(standing("Target", [40.0, 50.0, 22.0])));
    rig.acts();
    rig.forced(MoveKind::Sit, Some(bench()));
    rig.acts();
    rig.see(Some(seated("Target", bench(), None)));
    rig.acts();
    rig.lines();
    rig.later(10);
    assert_eq!(rig.acts()[0], "placed");
    assert_eq!(
        rig.lines(),
        [
            "the simulator has not said where the seat is within 10 s; persisting the position from before the sit",
            "rlv: following: persist cur cur"
        ]
    );
    assert_eq!(rig.held(), format!("Target/40/50/22 {}", bench()));
}

#[test]
fn a_followed_forced_stand_or_ground_sit_is_persisted_at_once() {
    let mut rig = on_the_chair(true);
    rig.forced(MoveKind::Stand, None);
    assert_eq!(rig.lines(), ["rlv: following: persist cur stand"]);
    assert_eq!(rig.held(), "Target/129.33/127.6/26.45 stand");
    assert!(!rig.is_manual());
    // The stand has been handed over already, and the avatar is not sat
    // down again.
    rig.see(Some(standing_in("Target")));
    rig.later(60);
    let acts = rig.acts();
    assert!(!acts.iter().any(|act| act.starts_with("sit")), "{acts:?}");
    // The ground.
    let mut rig = on_the_chair(true);
    rig.see(Some(standing_in("Target")));
    rig.forced(MoveKind::Sit, None);
    assert_eq!(rig.lines().last().map(String::as_str), Some("rlv: following: persist cur ground"));
    assert_eq!(rig.held(), "Target/128/128/25 ground");
    // A persist that cannot be carried out leaves the bot in manual mode.
    let mut rig = on_the_chair(true);
    rig.sight.state = None;
    rig.forced(MoveKind::Stand, None);
    assert!(rig.is_manual());
    assert_eq!(rig.held(), held_chair());
    let lines = rig.lines();
    assert!(lines[1].starts_with("rlv: following: persist cur stand refused: "), "{lines:?}");
}

#[test]
fn a_followed_forced_teleport_is_persisted_when_the_avatar_has_arrived() {
    // In another region: the new region is the arrival.
    let mut rig = on_the_chair(true);
    rig.forced(MoveKind::Tp, None);
    assert!(rig.is_manual());
    assert_eq!(rig.acts(), [format!("placement: manual {}", held_chair())]);
    rig.see(Some(standing("Home", [100.0, 120.0, 30.0])));
    assert_eq!(rig.held(), "Home/100/120/30 stand");
    assert!(!rig.is_manual());
    assert_eq!(rig.acts(), ["placement: holding Home/100/120/30 stand", "placed"]);
    // Once: the next arrival is not that teleport's, and the bot
    // teleports back.
    rig.see(Some(standing_in("Target")));
    assert_eq!(rig.acts(), ["tp 100 120 30 Home"]);
    // Inside the region: the teleport's own arrival.
    let mut rig = on_the_chair(true);
    rig.forced(MoveKind::Tp, None);
    rig.sight.state = Some(standing("Target", [10.0, 10.0, 25.0]));
    rig.teleport_ended(None);
    assert_eq!(rig.held(), "Target/10/10/25 stand");
    assert!(!rig.is_manual());
}

#[test]
fn a_followed_forced_teleport_that_does_not_end_well_changes_nothing() {
    for was_manual in [false, true] {
        for lost in [false, true] {
            let mut rig = on_the_chair(true);
            if was_manual {
                rig.operator(MoveKind::Stand, None, None);
            }
            rig.forced(MoveKind::Tp, None);
            assert!(rig.is_manual());
            rig.lines();
            match lost {
                true => rig.see(None),
                false => rig.teleport_ended(Some("region \"Nowhere\" not found")),
            }
            assert_eq!(rig.is_manual(), was_manual, "{was_manual} {lost}");
            assert_eq!(rig.held(), held_chair());
            let why = if lost { "the session was lost" } else { "the teleport failed" };
            let mode = if was_manual { "manual mode" } else { "holding" };
            let lines = rig.lines();
            let line = format!("rlv: not following: {why}; back to {mode} as before");
            assert!(lines.contains(&line), "{lines:?}");
            // And an arrival later on is not followed.
            rig.see(Some(standing_in("Home")));
            assert_eq!(rig.held(), held_chair());
        }
    }
}

#[test]
fn the_operator_stepping_in_ends_what_was_to_follow_a_forced_movement() {
    // Before the avatar is seated: the bench stays what `home` returns
    // to, and no persist follows when the avatar sits somewhere later.
    let mut rig = on_the_chair(true);
    rig.forced(MoveKind::Sit, Some(bench()));
    rig.operator(MoveKind::Stand, None, None);
    assert!(rig.is_manual());
    let held = format!("Target/129.33/127.6/26.45 {}", bench());
    assert_eq!(rig.held(), held);
    rig.see(Some(seated_on("Target", bench())));
    rig.acts();
    assert_eq!(rig.held(), held);
    assert!(rig.is_manual());
    // A persist or a home likewise.
    for line in ["persist\tcfg\tcfg", "home"] {
        let mut rig = on_the_chair(true);
        rig.forced(MoveKind::Sit, Some(bench()));
        rig.command(line).unwrap();
        assert_eq!(
            (rig.keeper.startup, rig.keeper.follow_seat, rig.keeper.seat_sender),
            (None, false, None),
            "{line}"
        );
    }
    // During a teleport: manual mode after the operator's, and what was
    // held before both.
    let mut rig = on_the_chair(true);
    rig.forced(MoveKind::Tp, None);
    rig.operator(MoveKind::Tp, Some(at("Target", 128.0, 128.0, 25.0)), None);
    rig.see(Some(standing_in("Home")));
    rig.teleport_ended(None);
    assert!(rig.is_manual());
    assert_eq!(rig.held(), held_chair());
    // A forced stand ends a followed sit that has not seated the avatar.
    let mut rig = on_the_chair(true);
    rig.forced(MoveKind::Sit, Some(bench()));
    rig.forced(MoveKind::Stand, None);
    assert_eq!(rig.held(), "Target/129.33/127.6/26.45 stand");
    assert!(!rig.is_manual());
    assert_eq!((rig.keeper.startup, rig.keeper.follow_seat), (None, false));
    // Switching the setting afterwards does not undo what was accepted,
    // and a later forced sit takes its place.
    let mut rig = on_the_chair(true);
    rig.forced(MoveKind::Sit, Some(bench()));
    rig.sight.follows = false;
    rig.acts();
    assert!(rig.keeper.startup.is_some() && rig.keeper.follow_seat);
    rig.sight.follows = true;
    let other = Uuid::from_bytes([8; 16]);
    rig.forced(MoveKind::Sit, Some(other));
    assert_eq!(rig.keeper.book.held().sit, SitState::Object(other));
    assert!(rig.keeper.startup.is_some() && rig.keeper.follow_seat);
}

#[test]
fn a_followed_forced_sit_from_manual_mode_holds_at_once() {
    let mut rig = Rig::in_place(Persist::Off);
    rig.sight.follows = true;
    assert!(rig.is_manual());
    rig.forced(MoveKind::Sit, Some(bench()));
    assert!(!rig.is_manual());
    assert_eq!(rig.keeper.book.held().sit, SitState::Object(bench()));
    // The operator's forced sit through `rlv cmd` is remembered as its.
    let mut moved = movement(SentBy::Rlv, MoveKind::Sit, Some(bench()));
    moved.sender = Some(Who::Operator);
    rig.fire(Event::Moved(moved));
    assert_eq!(rig.keeper.seat_sender, Some(Who::Operator));
}

#[test]
fn a_followed_forced_sit_on_an_object_elsewhere_holds_nothing() {
    // The avatar sat on the bench in `Target` earlier in this run.
    let mut rig = on_the_chair(true);
    rig.see(Some(seated_on("Target", bench())));
    rig.see(Some(standing_in("Home")));
    rig.acts();
    rig.lines();
    let was_manual = rig.is_manual();
    rig.forced(MoveKind::Sit, Some(bench()));
    let lines = rig.lines();
    assert!(
        lines[1].contains("refused") && lines[1].contains("\"Home\"") && lines[1].contains("\"Target\""),
        "{lines:?}"
    );
    assert_eq!(rig.held(), held_chair());
    assert_eq!(rig.is_manual(), was_manual);
    assert_eq!((rig.keeper.startup, rig.keeper.follow_seat), (None, false));
}

#[test]
fn a_followed_forced_sit_outlasts_a_lost_session() {
    let mut rig = on_the_chair(true);
    rig.forced(MoveKind::Sit, Some(bench()));
    rig.acts();
    rig.see(None);
    assert_eq!(rig.keeper.book.held().sit, SitState::Object(bench()));
    assert!(!rig.is_manual());
    // After the next login the handler sits on the held object, and
    // carries out the second persist once the seated position is known.
    rig.see(Some(standing_in("Target")));
    rig.later(5);
    assert_eq!(rig.acts(), [format!("sit {} (but for {})", bench(), Uuid::from_bytes([7; 16]))]);
    rig.answer(Ok("seated"));
    rig.see(Some(seated("Target", bench(), Some([131.0, 64.5, 23.0]))));
    assert_eq!(rig.acts()[0], "placed");
    assert_eq!(rig.held(), format!("Target/131/64.5/23 {}", bench()));
}
