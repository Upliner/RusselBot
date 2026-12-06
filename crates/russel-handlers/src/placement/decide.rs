//! The decisions of the placement: which step, a teleport or a sit, puts
//! the avatar back where it is held. `decide` is a pure function of what
//! is observed and remembered; the event methods on `Reconciler` are the
//! only places that state changes. Logging in is the bot's own business
//! and is not decided here. No I/O happens here.

use russel_core::backoff::Backoff;
use russel_protocol::surroundings::same_region;
use std::time::{Duration, Instant};

const TELEPORT_FIRST: Duration = Duration::from_secs(10);
const TELEPORT_MAX: Duration = Duration::from_secs(5 * 60);
pub const SIT_FIRST: Duration = Duration::from_secs(5);
const SIT_MAX: Duration = Duration::from_secs(60);
/// How long a seat must last before its backoff starts over.
const STABLE_AFTER: Duration = Duration::from_secs(5 * 60);
/// Consecutive failed sits before the avatar is repositioned.
const SIT_FAILURES_BEFORE_REPOSITION: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seat {
    /// Not yet learned since entering the region.
    Unknown,
    NotSeated,
    SeatedOnTarget,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    Teleport,
    Sit,
    /// Unlike the others this one is over as soon as it is sent: the
    /// simulator does not answer a ground sit.
    SitGround,
}

/// What the bot seats the avatar on by itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SeatGoal {
    Object,
    Ground,
}

/// What the bot holds, as far as the decisions here need it: the held
/// placement without its coordinates and its object's id.
#[derive(Debug, Clone, PartialEq)]
pub struct Goal {
    /// The region to stay in. Missing only until the first login has said
    /// where the avatar is; every region will do until then.
    pub region: Option<String>,
    pub seat: Option<SeatGoal>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    /// Nothing to do until the given time, or until something changes.
    Wait(Option<Instant>),
    Start(Action),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Observed {
    /// The region the avatar is in; `None` while not connected.
    pub region: Option<String>,
    pub seat: Seat,
}

#[derive(Debug, Clone)]
pub struct Memory {
    in_flight: Option<Action>,
    teleport: Backoff,
    sit: Backoff,
    next_teleport: Option<Instant>,
    next_sit: Option<Instant>,
    seated_since: Option<Instant>,
    sit_failures: u32,
    reposition: bool,
    /// The ground sit the goal asks for has been sent since the avatar last
    /// arrived, stood up from an object, or a placement was persisted.
    ground_done: bool,
    /// The avatar is seated on an object, the target or another, as far as
    /// the simulator has said.
    on_object: bool,
    /// The operator placed the avatar by hand: stay connected, and leave
    /// region and seat alone.
    manual: bool,
}

fn gate(not_before: Option<Instant>, action: Action, now: Instant) -> Decision {
    match not_before {
        Some(at) if now < at => Decision::Wait(Some(at)),
        _ => Decision::Start(action),
    }
}

/// Chooses the next step from the current state, the placement mode and
/// the goal alone, by the first rule that applies: nothing (not in a
/// region, which is for the login to mend; or manual mode), teleport, sit
/// on the object, sit on the ground (once the avatar is off any object),
/// or nothing.
pub fn decide(observed: &Observed, memory: &Memory, goal: &Goal, now: Instant) -> Decision {
    if memory.in_flight.is_some() {
        return Decision::Wait(None);
    }
    let Some(region) = &observed.region else {
        return Decision::Wait(None);
    };
    if memory.manual {
        return Decision::Wait(None);
    }
    if goal.region.as_deref().is_some_and(|target| !same_region(region, target)) {
        return gate(memory.next_teleport, Action::Teleport, now);
    }
    match (goal.seat, observed.seat) {
        (Some(SeatGoal::Object), Seat::SeatedOnTarget) => Decision::Wait(None),
        // Without a region there is no position to go back to.
        (Some(SeatGoal::Object), _) if memory.reposition && goal.region.is_some() => gate(memory.next_teleport, Action::Teleport, now),
        (Some(SeatGoal::Object), _) => gate(memory.next_sit, Action::Sit, now),
        // A ground sit means nothing to an avatar on an object: it waits
        // for the avatar to be reported standing.
        (Some(SeatGoal::Ground), _) if !memory.ground_done && !memory.on_object => Decision::Start(Action::SitGround),
        _ => Decision::Wait(None),
    }
}

pub struct Reconciler {
    goal: Goal,
    observed: Observed,
    memory: Memory,
}

impl Reconciler {
    pub fn new(goal: Goal) -> Reconciler {
        Reconciler {
            goal,
            observed: Observed {
                region: None,
                seat: Seat::Unknown,
            },
            memory: Memory {
                in_flight: None,
                teleport: Backoff::new(TELEPORT_FIRST),
                sit: Backoff::new(SIT_FIRST),
                next_teleport: None,
                next_sit: None,
                seated_since: None,
                sit_failures: 0,
                reposition: false,
                ground_done: false,
                on_object: false,
                manual: false,
            },
        }
    }

    pub fn decide(&self, now: Instant) -> Decision {
        decide(&self.observed, &self.memory, &self.goal, now)
    }

    pub fn observed(&self) -> &Observed {
        &self.observed
    }

    pub fn is_manual(&self) -> bool {
        self.memory.manual
    }

    /// Switches between holding the placement (the default) and leaving
    /// the avatar where the operator put it. Going manual gives up a
    /// teleport or sit of the bot's own without counting it as failed;
    /// coming back starts the return at once.
    pub fn set_manual(&mut self, manual: bool) {
        self.memory.manual = manual;
        if manual {
            self.abandon();
        } else {
            self.rearm();
        }
    }

    /// Gives up a teleport or sit of the bot's own, without counting it as
    /// failed: what it was for no longer holds.
    fn abandon(&mut self) {
        if matches!(self.memory.in_flight, Some(Action::Teleport | Action::Sit)) {
            self.memory.in_flight = None;
        }
    }

    /// Lets the bot act on its goal at once: what happened to the avatar
    /// under the operator's hand, or for an earlier goal, says nothing
    /// about how well the next attempts go. A ground sit is due again.
    pub fn rearm(&mut self) {
        self.memory.teleport.reset();
        self.memory.sit.reset();
        self.memory.next_teleport = None;
        self.memory.next_sit = None;
        self.memory.sit_failures = 0;
        self.memory.reposition = false;
        self.memory.ground_done = false;
    }

    pub fn goal(&self) -> &Goal {
        &self.goal
    }

    /// Replaces what the bot holds. `seated_on_target` says whether the
    /// avatar sits on the new goal's object right now, so that a seat that
    /// has just become the target is not asked for again. An action of the
    /// bot's own that was for the old goal is given up.
    pub fn set_goal(&mut self, goal: Goal, seated_on_target: bool, now: Instant) {
        self.goal = goal;
        self.abandon();
        if self.observed.region.is_none() {
            return;
        }
        match (seated_on_target, self.observed.seat) {
            (true, Seat::SeatedOnTarget) => {}
            (true, _) => {
                self.observed.seat = Seat::SeatedOnTarget;
                self.memory.on_object = true;
                self.memory.seated_since = Some(now);
            }
            (false, Seat::SeatedOnTarget) => {
                // Still on that object, which is no longer the target.
                self.observed.seat = Seat::NotSeated;
                self.memory.seated_since = None;
            }
            (false, _) => {}
        }
    }

    /// The step of the bot's own that is under way, if one is.
    #[cfg(test)]
    pub fn in_flight(&self) -> Option<Action> {
        self.memory.in_flight
    }

    /// No sit of the bot's own before `at`: one that somebody else has
    /// just asked the simulator for is given the time to end.
    pub fn sit_not_before(&mut self, at: Instant) {
        self.memory.next_sit = Some(at);
    }

    /// Whether the avatar is seated on the goal's object.
    pub fn seated_on_target(&self) -> bool {
        self.observed.seat == Seat::SeatedOnTarget
    }

    /// Whether the ground sit the goal asks for has been sent since it
    /// last became due.
    pub fn ground_sat(&self) -> bool {
        self.memory.ground_done
    }

    /// Whether the avatar is in the region it is to stay in; without a
    /// configured region every region is.
    pub fn in_target_region(&self) -> bool {
        self.observed.region.as_deref().is_some_and(|r| match &self.goal.region {
            Some(target) => same_region(r, target),
            None => true,
        })
    }

    /// An action returned by `decide` is now in progress, or in the case of
    /// a ground sit already over.
    pub fn started(&mut self, action: Action) {
        match action {
            Action::SitGround => {
                self.memory.ground_done = true;
                self.memory.on_object = false;
            }
            Action::Teleport | Action::Sit => self.memory.in_flight = Some(action),
        }
    }

    /// The avatar is connected and in the named region, after a login or a
    /// teleport, whether the bot asked for it or not.
    pub fn region_entered(&mut self, name: &str) {
        if self.memory.in_flight.take() == Some(Action::Teleport) {
            self.memory.teleport.reset();
        }
        self.observed.region = Some(name.to_string());
        self.observed.seat = Seat::Unknown;
        self.memory.seated_since = None;
        self.memory.sit_failures = 0;
        self.memory.reposition = false;
        self.memory.ground_done = false;
        self.memory.on_object = false;
    }

    /// The session ended, whatever the cause: the avatar is in no region
    /// until the bot has logged in again.
    pub fn session_lost(&mut self) {
        self.observed = Observed {
            region: None,
            seat: Seat::Unknown,
        };
        self.memory.in_flight = None;
        self.memory.seated_since = None;
    }

    /// A teleport inside the current region finished.
    pub fn teleport_arrived(&mut self) {
        self.memory.in_flight = None;
        self.memory.teleport.reset();
        self.observed.seat = Seat::NotSeated;
        self.memory.seated_since = None;
        self.memory.sit_failures = 0;
        self.memory.reposition = false;
        self.memory.ground_done = false;
        self.memory.on_object = false;
    }

    /// Returns the delay before the next teleport attempt.
    pub fn teleport_failed(&mut self, now: Instant) -> Duration {
        self.memory.in_flight = None;
        let delay = self.memory.teleport.next_delay(TELEPORT_MAX);
        self.memory.next_teleport = Some(now + delay);
        delay
    }

    /// The avatar is seated on the target, by the bot's sit or otherwise.
    pub fn seated(&mut self, now: Instant) {
        if self.memory.in_flight == Some(Action::Sit) {
            self.memory.in_flight = None;
        }
        self.observed.seat = Seat::SeatedOnTarget;
        self.memory.on_object = true;
        self.memory.seated_since = Some(now);
        self.memory.sit_failures = 0;
        self.memory.reposition = false;
    }

    /// Returns the delay before the next sit attempt.
    pub fn sit_failed(&mut self, now: Instant) -> Duration {
        self.memory.in_flight = None;
        self.memory.sit_failures += 1;
        if self.memory.sit_failures >= SIT_FAILURES_BEFORE_REPOSITION {
            self.memory.reposition = true;
        }
        self.sit_delay(now)
    }

    /// The avatar is seated on an object that is not the target: as good
    /// as standing to the bot, except that getting up from it later undoes
    /// a ground sit.
    pub fn seated_elsewhere(&mut self, now: Instant) {
        self.standing(now);
        self.memory.on_object = true;
    }

    /// The simulator reports the avatar standing. Returns the delay before
    /// sitting again when this ended a seat on the target.
    pub fn standing(&mut self, now: Instant) -> Option<Duration> {
        // The first report after an arrival says "standing" too; only
        // getting up from an object calls for another ground sit.
        if std::mem::take(&mut self.memory.on_object) {
            self.memory.ground_done = false;
        }
        let was_seated = self.observed.seat == Seat::SeatedOnTarget;
        self.observed.seat = Seat::NotSeated;
        if !was_seated {
            return None;
        }
        let stable = self
            .memory
            .seated_since
            .take()
            .is_some_and(|since| now.duration_since(since) >= STABLE_AFTER);
        if stable {
            self.memory.sit.reset();
        }
        Some(self.sit_delay(now))
    }

    fn sit_delay(&mut self, now: Instant) -> Duration {
        let delay = self.memory.sit.next_delay(SIT_MAX);
        self.memory.next_sit = Some(now + delay);
        delay
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TARGET: &str = "Target";

    /// The goal of a full config: a region and an object to sit on.
    fn holding() -> Goal {
        Goal {
            region: Some(TARGET.to_string()),
            seat: Some(SeatGoal::Object),
        }
    }

    /// A reconciler whose avatar has logged in to `region`.
    fn logged_in(region: &str, _now: Instant) -> Reconciler {
        let mut rec = Reconciler::new(holding());
        rec.region_entered(region);
        rec
    }

    fn goal(region: Option<&str>, seat: Option<SeatGoal>) -> Goal {
        Goal {
            region: region.map(str::to_string),
            seat,
        }
    }

    /// A reconciler with `goal` whose avatar has logged in to `region`.
    fn arrived(goal: Goal, region: &str, _now: Instant) -> Reconciler {
        let mut rec = Reconciler::new(goal);
        rec.region_entered(region);
        rec
    }

    /// What the handler does when the first login reports a location and
    /// none is held: the region arrived in becomes the one to hold.
    fn hold_arrival(rec: &mut Reconciler, region: &str, now: Instant) {
        let seat = rec.goal().seat;
        rec.set_goal(goal(Some(region), seat), false, now);
    }

    fn ground(region: Option<&str>) -> Goal {
        goal(region, Some(SeatGoal::Ground))
    }

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    /// Starts whatever `decide` returns and reports it.
    fn step(rec: &mut Reconciler, now: Instant) -> Decision {
        let decision = rec.decide(now);
        if let Decision::Start(action) = decision {
            rec.started(action);
        }
        decision
    }

    fn start(action: Action) -> Decision {
        Decision::Start(action)
    }

    fn seated(now: Instant) -> Reconciler {
        let mut rec = logged_in(TARGET, now);
        assert_eq!(step(&mut rec, now), start(Action::Sit));
        rec.seated(now);
        rec
    }

    #[test]
    fn start_in_another_region_teleports_then_sits() {
        let now = Instant::now();
        let mut rec = logged_in("Home", now);
        assert_eq!(step(&mut rec, now), start(Action::Teleport));
        rec.region_entered(TARGET);
        assert_eq!(step(&mut rec, now), start(Action::Sit));
    }

    #[test]
    fn moved_to_another_region_teleports_back() {
        let now = Instant::now();
        let mut rec = seated(now);
        rec.region_entered("Elsewhere");
        assert_eq!(rec.observed().seat, Seat::Unknown);
        assert_eq!(step(&mut rec, now + secs(5)), start(Action::Teleport));
    }

    // ------------------------------------------------------- manual mode

    #[test]
    fn manual_mode_leaves_region_and_seat_alone() {
        let now = Instant::now();
        let mut rec = seated(now);
        rec.set_manual(true);
        assert!(rec.is_manual());
        assert_eq!(rec.standing(now + secs(1)), Some(secs(5)));
        assert_eq!(rec.decide(now + secs(100)), Decision::Wait(None));
        rec.region_entered("Elsewhere");
        assert_eq!(rec.decide(now + secs(200)), Decision::Wait(None));
        assert_eq!(rec.decide(now + secs(4000)), Decision::Wait(None));
    }

    #[test]
    fn going_manual_gives_up_the_bots_own_sit_or_teleport() {
        let now = Instant::now();
        let mut rec = logged_in(TARGET, now);
        assert_eq!(step(&mut rec, now), start(Action::Sit));
        rec.set_manual(true);
        // Not stuck waiting for the sit to end, and no failure counted.
        rec.set_manual(false);
        assert_eq!(step(&mut rec, now), start(Action::Sit));

        let mut rec = logged_in("Elsewhere", now);
        assert_eq!(step(&mut rec, now), start(Action::Teleport));
        rec.set_manual(true);
        rec.set_manual(false);
        assert_eq!(step(&mut rec, now), start(Action::Teleport));
    }

    #[test]
    fn leaving_manual_mode_returns_at_once() {
        let now = Instant::now();
        let mut rec = seated(now);
        // Backoff left over from being unseated and from failed sits.
        assert_eq!(rec.standing(now + secs(1)), Some(secs(5)));
        assert_eq!(step(&mut rec, now + secs(6)), start(Action::Sit));
        assert_eq!(rec.sit_failed(now + secs(21)), secs(10));
        rec.set_manual(true);
        rec.region_entered("Elsewhere");
        rec.set_manual(false);
        assert!(!rec.is_manual());
        assert_eq!(step(&mut rec, now + secs(30)), start(Action::Teleport));
        rec.region_entered(TARGET);
        assert_eq!(step(&mut rec, now + secs(35)), start(Action::Sit));

        // The delays start over as well: being unseated now waits 5 s again.
        rec.seated(now + secs(36));
        assert_eq!(rec.standing(now + secs(40)), Some(secs(5)));

        // In the target region already: the sit does not wait either.
        let mut rec = seated(now);
        rec.set_manual(true);
        assert_eq!(rec.standing(now + secs(1)), Some(secs(5)));
        rec.set_manual(false);
        assert_eq!(step(&mut rec, now + secs(1)), start(Action::Sit));
    }

    #[test]
    fn repeatedly_ejected_from_the_seat_slows_down_to_one_sit_a_minute() {
        let mut at = Instant::now();
        let mut rec = logged_in(TARGET, at);
        let mut delays = Vec::new();
        for _ in 0..7 {
            assert_eq!(step(&mut rec, at), start(Action::Sit));
            rec.seated(at);
            at += secs(1);
            let delay = rec.standing(at).unwrap();
            assert_eq!(rec.decide(at), Decision::Wait(Some(at + delay)));
            delays.push(delay.as_secs());
            at += delay;
        }
        assert_eq!(delays, [5, 10, 20, 40, 60, 60, 60]);
    }

    #[test]
    fn sit_delay_starts_over_after_five_minutes_seated() {
        let mut at = Instant::now();
        let mut rec = seated(at);
        at += secs(1);
        assert_eq!(rec.standing(at), Some(secs(5)));
        at += secs(5);
        step(&mut rec, at);
        rec.seated(at);
        at += secs(300);
        assert_eq!(rec.standing(at), Some(secs(5)));
    }

    #[test]
    fn learning_the_avatar_stands_causes_no_delay() {
        let now = Instant::now();
        let mut rec = logged_in(TARGET, now);
        assert_eq!(rec.standing(now), None);
        assert_eq!(rec.observed().seat, Seat::NotSeated);
        assert_eq!(step(&mut rec, now), start(Action::Sit));
    }

    #[test]
    fn three_failed_sits_reposition_before_the_next_sit() {
        let mut at = Instant::now();
        let mut rec = logged_in(TARGET, at);
        for expected in [5, 10, 20] {
            assert_eq!(step(&mut rec, at), start(Action::Sit));
            assert_eq!(rec.sit_failed(at), secs(expected));
            at += secs(expected);
        }
        // Still in the target region, but the next action is a teleport.
        assert_eq!(step(&mut rec, at), start(Action::Teleport));
        rec.teleport_arrived();
        assert_eq!(rec.observed().seat, Seat::NotSeated);
        assert_eq!(step(&mut rec, at), start(Action::Sit));
        // The count starts again after repositioning.
        rec.sit_failed(at);
        at += secs(60);
        assert_eq!(step(&mut rec, at), start(Action::Sit));
    }

    #[test]
    fn failed_reposition_is_retried_with_the_teleport_delay() {
        let mut at = Instant::now();
        let mut rec = logged_in(TARGET, at);
        for _ in 0..3 {
            step(&mut rec, at);
            at += rec.sit_failed(at);
        }
        assert_eq!(step(&mut rec, at), start(Action::Teleport));
        assert_eq!(rec.teleport_failed(at), secs(10));
        assert_eq!(rec.decide(at), Decision::Wait(Some(at + secs(10))));
        assert_eq!(step(&mut rec, at + secs(10)), start(Action::Teleport));
    }

    // ------------------------------------------------- partial goals

    #[test]
    fn moved_while_no_region_is_configured_teleports_back() {
        let now = Instant::now();
        let mut rec = arrived(goal(None, None), "Anywhere", now);
        hold_arrival(&mut rec, "Anywhere", now);
        rec.region_entered("Elsewhere");
        assert!(!rec.in_target_region());
        assert_eq!(step(&mut rec, now + secs(5)), start(Action::Teleport));
        rec.region_entered("Anywhere");
        assert_eq!(rec.decide(now + secs(8)), Decision::Wait(None));
    }

    #[test]
    fn moved_inside_the_target_region_is_left_alone() {
        let now = Instant::now();
        // Standing: nothing at all.
        let mut rec = arrived(goal(Some(TARGET), None), TARGET, now);
        rec.teleport_arrived();
        assert_eq!(rec.standing(now + secs(1)), None);
        assert_eq!(rec.decide(now + secs(1)), Decision::Wait(None));
        // On the ground: it is sat down again where it now is, not moved.
        let mut rec = arrived(ground(Some(TARGET)), TARGET, now);
        assert_eq!(step(&mut rec, now), start(Action::SitGround));
        rec.teleport_arrived();
        assert_eq!(step(&mut rec, now + secs(1)), start(Action::SitGround));
        assert_eq!(rec.decide(now + secs(1)), Decision::Wait(None));
    }

    #[test]
    fn stand_and_unchanged_ask_for_no_sit() {
        // Both sit states reach the reconciler as "no seat".
        let now = Instant::now();
        let mut rec = arrived(goal(Some(TARGET), None), TARGET, now);
        assert_eq!(rec.decide(now), Decision::Wait(None));
        rec.seated_elsewhere(now + secs(1));
        assert_eq!(rec.decide(now + secs(1)), Decision::Wait(None));
        assert_eq!(rec.standing(now + secs(2)), None);
        assert_eq!(rec.decide(now + secs(4000)), Decision::Wait(None));
    }

    // ------------------------------------------------ a goal that changes

    #[test]
    fn held_placement_changed_while_holding_acts_at_once() {
        let now = Instant::now();
        let mut rec = logged_in("Home", now);
        assert_eq!(step(&mut rec, now), start(Action::Teleport));
        assert_eq!(rec.teleport_failed(now), secs(10));
        assert_eq!(rec.decide(now + secs(1)), Decision::Wait(Some(now + secs(10))));
        // A persist names a place in another region.
        rec.set_goal(goal(Some("Blue Lagoon"), Some(SeatGoal::Object)), false, now + secs(1));
        rec.rearm();
        assert_eq!(step(&mut rec, now + secs(1)), start(Action::Teleport));
        // And the delays start over.
        assert_eq!(rec.teleport_failed(now + secs(2)), secs(10));
    }

    #[test]
    fn the_current_seat_becoming_the_target_is_not_asked_for_again() {
        let now = Instant::now();
        let mut rec = logged_in(TARGET, now);
        rec.set_manual(true);
        // Seated by a command on an object that is not the target.
        rec.seated_elsewhere(now + secs(1));
        assert!(!rec.seated_on_target());
        // A persist makes that object the target.
        rec.set_goal(holding(), true, now + secs(2));
        rec.rearm();
        rec.set_manual(false);
        assert!(rec.seated_on_target());
        assert_eq!(rec.decide(now + secs(2)), Decision::Wait(None));
        // Being unseated from it is answered like any other unseating.
        assert_eq!(rec.standing(now + secs(3)), Some(secs(5)));
        assert_eq!(step(&mut rec, now + secs(8)), start(Action::Sit));
    }

    #[test]
    fn a_seat_that_is_no_longer_the_target_is_left() {
        let now = Instant::now();
        let mut rec = seated(now);
        // A persist with `stand` or `unchanged`: no seat is held any more.
        rec.set_goal(goal(Some(TARGET), None), false, now + secs(1));
        rec.rearm();
        assert!(!rec.seated_on_target());
        assert_eq!(rec.decide(now + secs(1)), Decision::Wait(None));
        // Standing up later calls for nothing, and for no delay.
        assert_eq!(rec.standing(now + secs(2)), None);
        assert_eq!(rec.decide(now + secs(4000)), Decision::Wait(None));
    }

    #[test]
    fn region_without_a_seat_teleports_and_then_rests() {
        let now = Instant::now();
        let mut rec = arrived(goal(Some(TARGET), None), "Home", now);
        assert_eq!(step(&mut rec, now), start(Action::Teleport));
        rec.region_entered(TARGET);
        assert_eq!(rec.decide(now + secs(3)), Decision::Wait(None));
        assert_eq!(rec.standing(now + secs(4)), None);
        assert_eq!(rec.decide(now + secs(4000)), Decision::Wait(None));
    }

    #[test]
    fn seat_without_a_region_sits_where_the_login_put_it() {
        let now = Instant::now();
        let mut rec = arrived(goal(None, Some(SeatGoal::Object)), "Anywhere", now);
        hold_arrival(&mut rec, "Anywhere", now);
        // No teleport: the avatar is where it is to be.
        assert_eq!(step(&mut rec, now), start(Action::Sit));
        rec.seated(now + secs(1));
        assert_eq!(rec.decide(now + secs(4000)), Decision::Wait(None));
    }

    #[test]
    fn object_not_in_reach_and_no_region_configured_repositions_to_the_arrival_spot() {
        let now = Instant::now();
        let mut rec = arrived(goal(None, Some(SeatGoal::Object)), "Anywhere", now);
        hold_arrival(&mut rec, "Anywhere", now);
        let mut at = now;
        for _ in 0..3 {
            assert_eq!(step(&mut rec, at), start(Action::Sit));
            at += rec.sit_failed(at);
        }
        // The location the login reported is held like a configured one.
        assert_eq!(step(&mut rec, at), start(Action::Teleport));
        rec.teleport_arrived();
        // And the sit goes on, slowing down to once a minute.
        let mut delays = Vec::new();
        for _ in 0..3 {
            assert_eq!(step(&mut rec, at), start(Action::Sit));
            let delay = rec.sit_failed(at);
            delays.push(delay.as_secs());
            at += delay;
        }
        assert_eq!(delays, [40, 60, 60]);
    }

    // ----------------------------------------------------- ground sit

    #[test]
    fn ground_sit_is_sent_once_per_arrival() {
        let now = Instant::now();
        let mut rec = arrived(ground(None), "Anywhere", now);
        assert_eq!(step(&mut rec, now), start(Action::SitGround));
        // Over at once: nothing in flight, nothing more to do.
        assert_eq!(rec.decide(now), Decision::Wait(None));
        // The first report of the avatar after arriving says "standing".
        assert_eq!(rec.standing(now + secs(1)), None);
        assert_eq!(rec.decide(now + secs(4000)), Decision::Wait(None));

        rec.teleport_arrived();
        assert_eq!(step(&mut rec, now + secs(4001)), start(Action::SitGround));
        rec.region_entered("Elsewhere");
        assert_eq!(step(&mut rec, now + secs(4002)), start(Action::SitGround));
        assert_eq!(rec.decide(now + secs(4003)), Decision::Wait(None));
    }

    #[test]
    fn ground_sit_is_repeated_after_getting_up_from_an_object() {
        let now = Instant::now();
        let mut rec = arrived(ground(None), "Anywhere", now);
        assert_eq!(step(&mut rec, now), start(Action::SitGround));
        rec.seated_elsewhere(now + secs(10));
        assert_eq!(rec.decide(now + secs(10)), Decision::Wait(None));
        rec.standing(now + secs(20));
        assert_eq!(step(&mut rec, now + secs(20)), start(Action::SitGround));
        rec.standing(now + secs(21));
        assert_eq!(rec.decide(now + secs(21)), Decision::Wait(None));
    }

    #[test]
    fn ground_sit_waits_for_holding_mode_and_the_target_region() {
        let now = Instant::now();
        let mut rec = arrived(ground(Some(TARGET)), "Home", now);
        assert_eq!(step(&mut rec, now), start(Action::Teleport));
        rec.region_entered(TARGET);
        assert_eq!(step(&mut rec, now + secs(3)), start(Action::SitGround));
        assert_eq!(rec.decide(now + secs(3)), Decision::Wait(None));

        rec.set_manual(true);
        rec.teleport_arrived();
        assert_eq!(rec.decide(now + secs(10)), Decision::Wait(None));
        rec.set_manual(false);
        assert_eq!(step(&mut rec, now + secs(20)), start(Action::SitGround));
        // Back in holding mode without having moved: sat down again once.
        rec.set_manual(true);
        rec.set_manual(false);
        assert_eq!(step(&mut rec, now + secs(30)), start(Action::SitGround));
        assert_eq!(rec.decide(now + secs(30)), Decision::Wait(None));
        assert!(rec.ground_sat());
    }

    #[test]
    fn ground_sit_waits_for_the_avatar_to_leave_its_object() {
        let now = Instant::now();
        // Seated on the target, then a persist asks for the ground.
        let mut rec = seated(now);
        rec.set_goal(ground(Some(TARGET)), false, now + secs(1));
        rec.rearm();
        assert!(!rec.ground_sat());
        assert_eq!(rec.decide(now + secs(1)), Decision::Wait(None));
        // The stand request of the persist takes effect.
        assert_eq!(rec.standing(now + secs(2)), None);
        assert_eq!(step(&mut rec, now + secs(2)), start(Action::SitGround));
        assert_eq!(rec.decide(now + secs(2)), Decision::Wait(None));

        // The same for an object that never was the target.
        let mut rec = arrived(goal(Some(TARGET), None), TARGET, now);
        rec.seated_elsewhere(now + secs(1));
        rec.set_goal(ground(Some(TARGET)), false, now + secs(2));
        rec.rearm();
        assert_eq!(rec.decide(now + secs(2)), Decision::Wait(None));
        rec.standing(now + secs(3));
        assert_eq!(step(&mut rec, now + secs(3)), start(Action::SitGround));
    }

    // ------------------------- what the login leaves to the placement

    #[test]
    fn login_landing_in_target_region_sits_without_teleporting() {
        let now = Instant::now();
        let mut rec = Reconciler::new(holding());
        // Not in a region: that is for the login to mend.
        assert_eq!(rec.decide(now), Decision::Wait(None));
        rec.region_entered("target ");
        assert_eq!(step(&mut rec, now), start(Action::Sit));
        // One action at a time.
        assert_eq!(rec.decide(now), Decision::Wait(None));
        rec.seated(now);
        assert_eq!(rec.decide(now + secs(3600)), Decision::Wait(None));
    }

    #[test]
    fn kicked_while_seated_logs_in_again_after_the_login_delay() {
        let now = Instant::now();
        let mut rec = seated(now);
        let lost = now + secs(60);
        rec.session_lost();
        assert_eq!(rec.observed().region, None);
        assert_eq!(rec.decide(lost + secs(3600)), Decision::Wait(None));
        rec.region_entered(TARGET);
        assert_eq!(step(&mut rec, lost + secs(11)), start(Action::Sit));
    }

    #[test]
    fn kicked_in_manual_mode_logs_in_at_the_last_location_and_stays() {
        let now = Instant::now();
        let mut rec = seated(now);
        rec.set_manual(true);
        rec.region_entered("Elsewhere");
        let lost = now + secs(60);
        rec.session_lost();
        assert_eq!(rec.decide(lost + secs(10)), Decision::Wait(None));
        rec.region_entered("Elsewhere");
        assert_eq!(rec.decide(lost + secs(11)), Decision::Wait(None));
    }

    #[test]
    fn region_restart_keeps_teleporting_until_the_region_is_back() {
        let now = Instant::now();
        let mut rec = seated(now);
        let mut at = now + secs(600);
        rec.session_lost();
        at += secs(10);
        rec.region_entered("Home");
        for expected in [10, 20, 40] {
            assert_eq!(step(&mut rec, at), start(Action::Teleport));
            assert_eq!(rec.teleport_failed(at), secs(expected));
            assert_eq!(rec.decide(at), Decision::Wait(Some(at + secs(expected))));
            at += secs(expected);
        }
        assert_eq!(step(&mut rec, at), start(Action::Teleport));
        rec.region_entered(TARGET);
        assert_eq!(step(&mut rec, at), start(Action::Sit));
    }

    #[test]
    fn a_session_lost_gives_up_the_step_under_way() {
        let now = Instant::now();
        let mut rec = logged_in("Home", now);
        assert_eq!(step(&mut rec, now), start(Action::Teleport));
        assert_eq!(rec.in_flight(), Some(Action::Teleport));
        rec.session_lost();
        assert_eq!(rec.in_flight(), None);
        rec.region_entered("Home");
        assert_eq!(step(&mut rec, now + secs(30)), start(Action::Teleport));
    }

    #[test]
    fn a_sit_somebody_else_asked_for_is_given_its_time() {
        let now = Instant::now();
        let mut rec = logged_in(TARGET, now);
        rec.sit_not_before(now + SIT_FIRST);
        assert_eq!(rec.decide(now), Decision::Wait(Some(now + SIT_FIRST)));
        assert_eq!(step(&mut rec, now + SIT_FIRST), start(Action::Sit));
        // Seated meanwhile: nothing is left to do.
        let mut rec = logged_in(TARGET, now);
        rec.sit_not_before(now + SIT_FIRST);
        rec.seated(now + secs(1));
        assert_eq!(rec.decide(now + SIT_FIRST), Decision::Wait(None));
    }

    #[test]
    fn nothing_configured_but_the_account_holds_where_it_arrived() {
        let now = Instant::now();
        let mut rec = arrived(goal(None, None), "Anywhere", now);
        // Until the handler has taken the arrival region as its goal,
        // every region will do.
        assert!(rec.in_target_region());
        assert_eq!(rec.decide(now), Decision::Wait(None));
        hold_arrival(&mut rec, "Anywhere", now);
        assert!(rec.in_target_region());
        assert_eq!(rec.decide(now), Decision::Wait(None));
        // It never sits by itself.
        assert_eq!(rec.standing(now + secs(1)), None);
        assert_eq!(rec.decide(now + secs(4000)), Decision::Wait(None));
    }

    #[test]
    fn a_new_goal_gives_up_the_action_for_the_old_one() {
        let now = Instant::now();
        let mut rec = logged_in(TARGET, now);
        assert_eq!(step(&mut rec, now), start(Action::Sit));
        // The sit for the old object is still under way.
        rec.set_goal(goal(Some(TARGET), None), false, now);
        rec.rearm();
        assert_eq!(rec.decide(now), Decision::Wait(None));
        // Its late outcome is as good as standing, and nothing waits on it.
        rec.seated_elsewhere(now + secs(1));
        assert_eq!(rec.decide(now + secs(1)), Decision::Wait(None));
    }

    #[test]
    fn a_goal_set_while_disconnected_waits_for_the_login() {
        let now = Instant::now();
        let mut rec = seated(now);
        let lost = now + secs(60);
        rec.session_lost();
        rec.set_goal(goal(Some("Blue Lagoon"), Some(SeatGoal::Ground)), false, lost);
        rec.rearm();
        assert_eq!(rec.decide(lost + secs(10)), Decision::Wait(None));
        rec.region_entered(TARGET);
        assert_eq!(step(&mut rec, lost + secs(11)), start(Action::Teleport));
        rec.region_entered("blue lagoon");
        assert_eq!(step(&mut rec, lost + secs(14)), start(Action::SitGround));
    }
}
