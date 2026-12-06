//! The handler that holds the avatar's placement: where it is to be and
//! how it is to sit. It answers `persist` and `home`, brings the avatar
//! back with `tp`, `sit` and `stand` commands it gives the bot, keeps the
//! delays between its attempts, applies the config's `persist` setting
//! once the avatar is in place, and follows forced RLV movements. What it
//! knows of the avatar it is handed as events or asks the bot for: it
//! never sees a session. Logging in is the bot's own business; the bot
//! learns what is held from the `placement` events raised here.

mod book;
mod decide;
mod due;
mod follow;

#[cfg(test)]
mod bot_tests;
#[cfg(test)]
mod tests;

use book::Book;
use decide::{Action, Decision, Goal, Reconciler, SeatGoal, SIT_FIRST};
use due::{startup_due, Arrival, Startup, SEAT_POSITION_WAIT};
use follow::{After, Follow, Movement};
use russel_core::bot::wall_clock;
use russel_core::commands::Origin;
use russel_core::config::{Config, Persist, Source};
use russel_core::control::{Request, Response};
use russel_core::events::{AvatarState, Event, MoveKind, Moved, PlacementChange, PlacementMode, SentBy, SitKind, StateChange};
use russel_core::handler::{Act, Job, Standing, Step, Verdict, View};
use russel_core::persist::{self, Location, LocationArg, Placement, SitArg, SitState, Sitting, World};
use russel_core::rlv::Who;
use russel_protocol::surroundings::same_region;
use russel_protocol::udp::messages::Vector3;
use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// The handler's name: what a `moved` event of its own commands names.
pub const NAME: &str = "placement";

fn seconds(delay: Duration) -> String {
    format!("{} s", delay.as_secs())
}

/// What the decisions need to know of the held placement.
fn goal(held: &Placement) -> Goal {
    let seat = match held.sit {
        SitState::Object(_) => Some(SeatGoal::Object),
        SitState::Ground => Some(SeatGoal::Ground),
        SitState::Stand | SitState::Unchanged => None,
    };
    Goal {
        region: held.location.as_ref().map(|location| location.region.clone()),
        seat,
    }
}

/// Whether a persist with this sit state has to stand the avatar up:
/// `stand` when it sits, on an object or on the ground by the bot's doing,
/// and `ground` when it is on an object, so that the ground sit can follow.
fn needs_stand(sit: SitState, state: &AvatarState) -> bool {
    let on_object = state.sitting == SitKind::Object;
    let on_ground = state.sitting == SitKind::Ground;
    match sit {
        SitState::Stand => on_object || on_ground,
        SitState::Ground => on_object,
        SitState::Object(_) | SitState::Unchanged => false,
    }
}

/// The prim the simulator has seated the avatar on, if it has named one.
fn seat_prim(state: &AvatarState) -> Option<Uuid> {
    state.seat.as_ref().and_then(|seat| seat.uuid)
}

/// Whether the avatar sits on an object, as far as the last `state`
/// event told: on this prim, or on one the simulator has not named.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Sits {
    No,
    On(Option<Uuid>),
}

fn sits(state: &AvatarState) -> Sits {
    match state.sitting {
        SitKind::Object => Sits::On(seat_prim(state)),
        SitKind::Ground | SitKind::None => Sits::No,
    }
}

/// The avatar's surroundings as a persist reads `cur` from them: its
/// state as the bot shows it, with the position from before the sit
/// while the simulator has not said where the seat is.
struct Around<'a> {
    state: &'a AvatarState,
    before: Option<Vector3>,
    view: &'a dyn View,
}

impl World for Around<'_> {
    fn here(&self) -> Location {
        Location {
            region: self.state.region.clone(),
            position: self.state.position.or(self.before).unwrap_or_default(),
        }
    }

    fn sitting(&self) -> Sitting {
        match (self.state.sitting, seat_prim(self.state)) {
            (SitKind::Object, Some(prim)) => Sitting::Object(prim),
            (SitKind::Object, None) => Sitting::Unnamed,
            (SitKind::Ground, _) => Sitting::Ground,
            (SitKind::None, _) => Sitting::Standing,
        }
    }

    fn region_of(&self, object: Uuid) -> Option<String> {
        self.view.region_of(object)
    }
}

/// A teleport or a sit of the handler's own whose answer has not come.
struct Flight {
    action: Action,
    /// The object of a sit.
    object: Option<Uuid>,
    answer: Receiver<Response>,
}

/// The handler that holds the placement.
pub struct Keeper {
    /// The placement that is held, and what `persist` remembers.
    book: Book,
    /// What the avatar was seen to do and what was tried, for the next
    /// step to be chosen from.
    rec: Reconciler,
    /// The config's `persist`, until it has been applied or the operator
    /// has taken over.
    startup: Option<Persist>,
    /// Since when the avatar has been in place but for the position of
    /// its seat.
    waiting_since: Option<Instant>,
    /// The avatar has been found in place, and not out of it since.
    placed: bool,
    /// `placed` has been raised for the first time the avatar was in
    /// place, and what `startup` says is still to be done about it:
    /// whether the seat's position was known by then.
    reached: Option<bool>,
    /// A followed forced teleport that has not ended.
    follow: Follow,
    /// `startup` is armed for a followed forced sit, not by the config:
    /// the seat is held already, and its position is persisted once the
    /// avatar sits there.
    follow_seat: bool,
    /// Who sent the followed forced sit that made the held seat what it
    /// is: its own restrictions do not hold the steps towards it.
    seat_sender: Option<Who>,
    /// The held placement was set by a `persist` or `home` that override
    /// exempted and has not been reached yet: no restriction holds the
    /// steps towards it.
    exempt: bool,
    /// The held sit state asks for the avatar to be off its seat, and it
    /// has not been told to stand yet.
    stand_owed: bool,
    /// The step that a restriction holds back, and the stand likewise:
    /// what it is and why, as the log has it.
    held_step: Option<(String, String)>,
    held_stand: Option<String>,
    /// The seat the bot has been asked to look for.
    sought: Option<Uuid>,
    /// Where the operator's last `tp` command went, and what the last
    /// `sit` command named: what `last_cmd` stands for.
    last_tp: Option<Location>,
    last_sit: Option<SitState>,
    /// The teleport or the sit under way.
    flight: Option<Flight>,
    /// The stands and the ground sits whose answers have not come: what
    /// each was to do, for the log.
    quiet: Vec<(&'static str, Receiver<Response>)>,
    /// The object the handler's own sit was answered well for, while the
    /// avatar has not stood up since: the simulator may have named
    /// another prim of it.
    own_seat: Option<Uuid>,
    /// How the avatar sat when the last `state` event came; unknown since
    /// it entered its region.
    sat: Option<Sits>,
    /// Where the avatar last was in its region, as far as known.
    position: Option<Vector3>,
    /// What the last `placement` event said.
    told: Option<(PlacementMode, Placement)>,
    /// The events still to raise, in order.
    raising: VecDeque<Event>,
    log: Vec<String>,
    /// When to be asked again though no event came.
    wake: Option<Instant>,
}

impl Keeper {
    /// The handler as the bot starts: it holds the config placement.
    pub fn from_config(config: &Config) -> Keeper {
        let book = Book::new(Placement::of_config(config));
        Keeper {
            rec: Reconciler::new(goal(book.held())),
            book,
            startup: Some(config.persist),
            waiting_since: None,
            placed: false,
            reached: None,
            follow: Follow::default(),
            follow_seat: false,
            seat_sender: None,
            exempt: false,
            stand_owed: false,
            held_step: None,
            held_stand: None,
            sought: None,
            last_tp: None,
            last_sit: None,
            flight: None,
            quiet: Vec::new(),
            own_seat: None,
            sat: None,
            position: None,
            told: None,
            raising: VecDeque::new(),
            log: Vec::new(),
            wake: None,
        }
    }

    fn mode(&self) -> PlacementMode {
        match self.rec.is_manual() {
            true => PlacementMode::Manual,
            false => PlacementMode::Holding,
        }
    }

    fn say(&mut self, line: String) {
        self.log.push(line);
    }

    // ------------------------------------------------------- what is held

    /// Queues a `placement` event when the mode or the held placement is
    /// not what the last one said.
    fn announce(&mut self) {
        let now_is = (self.mode(), self.book.held().clone());
        if self.told.as_ref() == Some(&now_is) {
            return;
        }
        let (mode, held) = now_is.clone();
        self.told = Some(now_is);
        self.raising.push_back(Event::Placement(PlacementChange {
            time: wall_clock(),
            mode,
            location: held.location,
            sit: held.sit,
        }));
    }

    /// The next event to raise, if any.
    fn next_event(&mut self) -> Option<Event> {
        self.announce();
        self.raising.pop_front()
    }

    /// Whether a seat on `prim` is a seat on the object `sit` names: the
    /// simulator named that object, or answered the handler's own sit on
    /// it and the avatar has not stood up since.
    fn on_target(&self, sit: SitState, prim: Option<Uuid>) -> bool {
        let SitState::Object(target) = sit else {
            return false;
        };
        prim.is_some() && (prim == Some(target) || self.own_seat == Some(target))
    }

    /// Hands the held placement to the decisions as their goal. A step
    /// that was for the old one is given up.
    fn sync_goal(&mut self, view: &dyn View, now: Instant) {
        let held = self.book.held();
        let seated = self.on_target(held.sit, view.state().and_then(seat_prim));
        self.rec.set_goal(goal(held), seated, now);
        self.flight = None;
    }

    /// Switches between holding the placement and leaving the avatar where
    /// commands put it. Switching to holding always lets the handler act
    /// at once, also when it was holding already.
    fn set_manual(&mut self, manual: bool) {
        self.rec.set_manual(manual);
        if manual {
            // Nothing is the handler's to do any more, held back or exempt.
            self.exempt = false;
            self.stand_owed = false;
            self.flight = None;
            self.waiting_since = None;
        }
    }

    /// A command that is not the handler's has moved the avatar: its
    /// giver has taken over, and the config's `persist` no longer applies.
    fn go_manual(&mut self) {
        self.startup = None;
        self.reached = None;
        self.follow_seat = false;
        self.seat_sender = None;
        self.set_manual(true);
    }

    /// Carries out a persist: makes what the two arguments stand for the
    /// held placement and holds it. Returns the placement as text, or why
    /// nothing was changed.
    fn persist(&mut self, location: &LocationArg, sit: SitArg, exempt: bool, view: &dyn View, now: Instant) -> Result<String, String> {
        // `cur` needs the avatar in a region and not on its way out of it.
        let around = view.state().map(|state| Around {
            state,
            before: self.position,
            view,
        });
        let world = around.as_ref().map(|around| around as &dyn World);
        let placement = self.book.resolve(location, sit, world, self.last_tp.as_ref(), self.last_sit)?;
        if self.book.held() != &placement {
            // Where it is held now is not where it was found.
            self.placed = false;
        }
        self.book.commit(placement.clone());
        self.startup = None;
        self.reached = None;
        self.waiting_since = None;
        // What was to follow a forced movement is overtaken by this.
        self.follow_seat = false;
        self.seat_sender = None;
        self.follow.give_up();
        self.sync_goal(view, now);
        self.set_manual(false);
        // The steps towards it are held to the RLV restrictions, unless
        // the command that asked for it was exempt.
        self.exempt = exempt;
        // Owed only for a seat the avatar is on now: the handler does not
        // keep an avatar standing that sits down later.
        self.stand_owed = view.state().is_some_and(|state| needs_stand(placement.sit, state));
        Ok(placement.to_string())
    }

    /// A `persist` or `home` command: reads its arguments and carries it
    /// out.
    fn persist_command(&mut self, location: &str, sit: &str, exempt: bool, view: &dyn View, now: Instant) -> Result<String, String> {
        let location = persist::parse_location(location)?;
        let sit = persist::parse_sit_state(sit)?;
        self.persist(&location, sit, exempt, view, now)
    }

    // ------------------------------------------- what the handler is told

    /// Takes the answers that have come to the handler's own commands. A
    /// teleport or a sit that failed is tried again after its delay; one
    /// that was lost with the avatar's place in its region is not counted.
    fn take_answers(&mut self, view: &dyn View, now: Instant) {
        let mut failed = Vec::new();
        self.quiet.retain(|(what, answer)| match answer.try_recv() {
            Ok(Response::Error(reason)) => {
                failed.push(format!("cannot {what}: {reason}"));
                false
            }
            Ok(Response::Ok(_)) | Err(TryRecvError::Disconnected) => false,
            Err(TryRecvError::Empty) => true,
        });
        self.log.extend(failed);
        let Some(flight) = &self.flight else {
            return;
        };
        let response = match flight.answer.try_recv() {
            Ok(response) => response,
            Err(TryRecvError::Empty) => return,
            // Nobody will answer it any more.
            Err(TryRecvError::Disconnected) => {
                self.flight = None;
                return;
            }
        };
        let Some(Flight { action, object, .. }) = self.flight.take() else {
            return;
        };
        match (action, response) {
            (Action::Teleport, Response::Ok(_)) if self.rec.in_target_region() => self.rec.teleport_arrived(),
            // The bot answers a teleport to another region before the
            // avatar's state names that region. Ended here, the step
            // would leave the old region to decide from, and the same
            // teleport would be sent again: the `state` event that names
            // the new region ends it.
            (Action::Teleport, Response::Ok(_)) => {}
            (Action::Sit, Response::Ok(_)) => {
                self.own_seat = object;
                // The simulator may have shown the avatar seated before
                // it answered the sit.
                let held = self.book.held().sit;
                if let (Some(Sits::On(Some(prim))), Some(state)) = (self.sat, view.state()) {
                    if self.on_target(held, Some(prim)) && !self.rec.seated_on_target() {
                        if let Some(object) = object {
                            self.book.seated(object, &state.region);
                        }
                        self.rec.seated(now);
                        self.say(format!("seated on {prim}"));
                    }
                }
            }
            // The avatar is not in a region to try again in: what comes
            // of that is told by its state.
            (_, Response::Error(_)) if view.state().is_none() => {}
            (Action::Teleport, Response::Error(reason)) => {
                let delay = self.rec.teleport_failed(now);
                self.say(format!("teleport failed: {reason}; next attempt in {}", seconds(delay)));
            }
            (Action::Sit, Response::Error(reason)) => {
                let delay = self.rec.sit_failed(now);
                self.say(format!("sit failed: {reason}; next attempt in {}", seconds(delay)));
            }
            (Action::SitGround, _) => {}
        }
    }

    /// The avatar's state is not what it was.
    fn state_changed(&mut self, change: &StateChange, view: &dyn View, now: Instant) {
        let Some(state) = &change.state else {
            self.session_lost(view, now);
            return;
        };
        let was = self.rec.observed().region.as_deref();
        let entered = !was.is_some_and(|was| same_region(was, &state.region));
        if entered {
            self.rec.region_entered(&state.region);
            // What was under way was for the place the avatar has left.
            self.flight = None;
            self.own_seat = None;
            self.sought = None;
            self.sat = None;
            self.position = None;
            // Without a position in the config, where the first login
            // put the avatar is the location to hold.
            let position = state.position.unwrap_or_default();
            let here = Location {
                region: state.region.clone(),
                position,
            };
            if self.book.first_location(here) {
                self.sync_goal(view, now);
            }
            let after = self.follow.arrived();
            self.after_forced(after, "", view, now);
        }
        if let Some(position) = state.position {
            self.position = Some(position);
        }
        let now_sits = sits(state);
        if self.sat == Some(now_sits) {
            return;
        }
        self.sat = Some(now_sits);
        match now_sits {
            Sits::On(Some(prim)) => self.sat_down(prim, &state.region, now),
            // On something the simulator has not named: nothing is known
            // of it yet.
            Sits::On(None) => {}
            Sits::No => {
                self.own_seat = None;
                self.stood(now);
            }
        }
    }

    /// The session is gone: the avatar is in no region until the bot has
    /// logged in again, and sits on nothing then.
    fn session_lost(&mut self, view: &dyn View, now: Instant) {
        self.rec.session_lost();
        self.flight = None;
        self.quiet.clear();
        self.own_seat = None;
        self.sat = None;
        self.position = None;
        self.sought = None;
        self.stand_owed = false;
        self.held_stand = None;
        self.held_step = None;
        self.placed = false;
        self.waiting_since = None;
        let after = self.follow.failed();
        self.after_forced(after, "the session was lost", view, now);
    }

    /// The simulator has seated the avatar on `prim`.
    fn sat_down(&mut self, prim: Uuid, region: &str, now: Instant) {
        // For `persist`: this object is in this region.
        self.book.seated(prim, region);
        if let Some(own) = self.own_seat {
            self.book.seated(own, region);
        }
        let held = self.book.held().sit;
        if self.on_target(held, Some(prim)) {
            self.rec.seated(now);
            self.say(format!("seated on {prim}"));
        } else {
            // Not the seat that is held: as good as standing.
            self.rec.seated_elsewhere(now);
            match held {
                SitState::Object(_) => self.say(format!("seated on {prim}, which is not the target")),
                _ => self.say(format!("seated on {prim}")),
            }
        }
    }

    /// The avatar sits on no object.
    fn stood(&mut self, now: Instant) {
        let manual = self.rec.is_manual();
        let line = match self.rec.standing(now) {
            Some(_) if manual => "unseated".to_string(),
            Some(delay) => format!("unseated; sitting again in {}", seconds(delay)),
            None if matches!(self.book.held().sit, SitState::Object(_)) => "not seated on the target".to_string(),
            None => "not seated on an object".to_string(),
        };
        self.say(line);
    }

    /// A command that moves the avatar has been handed to the simulator.
    fn moved(&mut self, moved: &Moved, view: &dyn View, now: Instant) {
        match moved.by {
            // A step of the handler's own.
            SentBy::Handler if moved.handler.as_deref() == Some(NAME) => return,
            SentBy::Rlv => return self.forced(moved, view, now),
            SentBy::Operator => match (moved.kind, &moved.to) {
                (MoveKind::Tp, Some(to)) => self.last_tp = Some(to.clone()),
                (MoveKind::Sit, _) => self.last_sit = Some(moved.object.map_or(SitState::Ground, SitState::Object)),
                _ => {}
            },
            SentBy::Handler | SentBy::Bot => {}
        }
        self.go_manual();
        // And a forced movement that was to be followed is not.
        self.follow.give_up();
    }

    /// A forced RLV movement has begun: dropped, it puts the handler in
    /// manual mode; followed, its result becomes what is held.
    fn forced(&mut self, moved: &Moved, view: &dyn View, now: Instant) {
        let follows = view.follows();
        let was_manual = self.rec.is_manual();
        let movement = match (moved.kind, moved.object) {
            (MoveKind::Tp, _) => Movement::Teleport,
            (MoveKind::Sit, Some(_)) => Movement::Sit,
            (MoveKind::Sit, None) => Movement::Ground,
            (MoveKind::Stand, _) => Movement::Stand,
        };
        let after = self.follow.moved(movement, follows, was_manual);
        if let (true, Movement::Sit, Some(object)) = (follows, movement, moved.object) {
            return self.hold_seat(object, moved.sender, view, now);
        }
        self.go_manual();
        self.after_forced(after, "", view, now);
    }

    /// A forced sit that is followed: the object becomes the held seat
    /// with the place the avatar is at, and the handler seats the avatar
    /// as on any held seat, once the forced sit has had its time. When
    /// the avatar sits there, its seated position is persisted the way
    /// the config's setting is applied.
    fn hold_seat(&mut self, object: Uuid, sender: Option<Who>, view: &dyn View, now: Instant) {
        let what = format!("rlv: following: persist cur {object}");
        self.say(what.clone());
        match self.persist(&LocationArg::Cur, SitArg::Is(SitState::Object(object)), false, view, now) {
            Ok(_) => {
                self.startup = Some(Persist::On {
                    position: Source::Cur,
                    sit: Source::Cur,
                });
                self.follow_seat = true;
                self.seat_sender = sender;
                // The forced sit is under way: not the same sit twice.
                self.rec.sit_not_before(now + SIT_FIRST);
            }
            Err(reason) => self.say(format!("{what} refused: {reason}; the placement stays as it was")),
        }
    }

    /// What follows a step of a forced movement: a persist of its result,
    /// or the placement mode from before it. `why` says what went wrong.
    fn after_forced(&mut self, after: After, why: &str, view: &dyn View, now: Instant) {
        match after {
            After::Nothing => {}
            After::Persist(sit) => {
                let what = format!("rlv: following: persist cur {sit}");
                self.say(what.clone());
                if let Err(reason) = self.persist(&LocationArg::Cur, SitArg::Is(sit), false, view, now) {
                    self.say(format!("{what} refused: {reason}"));
                }
            }
            After::Restore { manual } => {
                let mode = if manual { "manual mode" } else { "holding" };
                self.say(format!("rlv: not following: {why}; back to {mode} as before"));
                self.set_manual(manual);
            }
        }
    }

    // ---------------------------------------------------- what it does

    /// How the handler's own commands stand to the RLV restrictions: none
    /// holds the steps towards a placement an exempt command set, and
    /// those of the sender of a followed forced sit do not hold the steps
    /// towards its seat.
    fn standing(&self) -> Standing {
        match (self.exempt, self.seat_sender) {
            (true, _) => Standing::Exempt,
            (false, Some(sender)) => Standing::ExemptFrom(sender),
            (false, None) => Standing::Held,
        }
    }

    /// A command of the handler's own, and where its answer comes.
    fn give(&self, request: Request, standing: Standing) -> (Act, Receiver<Response>) {
        let (reply, answer) = mpsc::channel();
        let job = Job {
            handler: NAME.to_string(),
            request,
            reply,
            standing,
        };
        (Act::Command(job), answer)
    }

    /// No step is held back any more.
    fn not_held_back(&mut self) {
        self.sought = None;
        if let Some((what, _)) = self.held_step.take() {
            self.say(format!("rlv: no longer holding back {what}"));
        }
    }

    /// The stand the held sit state calls for, when no restriction holds
    /// it back. One that is held back stays owed, and is looked at again
    /// whenever the handler is asked.
    fn owed_stand(&mut self, state: &AvatarState, view: &dyn View) -> Option<Act> {
        if !self.stand_owed {
            return None;
        }
        let released = |keeper: &mut Keeper| {
            if keeper.held_stand.take().is_some() {
                keeper.say("rlv: no longer holding back the stand".to_string());
            }
        };
        if !needs_stand(self.book.held().sit, state) {
            self.stand_owed = false;
            released(self);
            return None;
        }
        let mut standing = self.standing();
        match view.step(&Step::Stand, standing) {
            Verdict::HeldBack { why, .. } => {
                if self.held_stand.as_ref() != Some(&why) {
                    self.say(format!("rlv: holding back the stand: {why}"));
                    self.held_stand = Some(why);
                }
                return None;
            }
            Verdict::LetThrough(why) => {
                self.say(format!("rlv: standing up although {why}: persist override sit"));
                standing = Standing::Exempt;
            }
            Verdict::Go => {}
        }
        released(self);
        self.stand_owed = false;
        let (act, answer) = self.give(Request::Stand, standing);
        self.quiet.push(("stand up", answer));
        Some(act)
    }

    /// Whether the avatar is where it is held, as far as the handler's
    /// own steps go.
    fn in_place(&self) -> bool {
        let seated = match self.rec.goal().seat {
            Some(SeatGoal::Object) => self.rec.seated_on_target(),
            Some(SeatGoal::Ground) => self.rec.ground_sat(),
            None => true,
        };
        self.rec.in_target_region() && seated
    }

    /// Chooses the next step and gives it as a command, unless RLV holds
    /// it back; with nothing to do, looks whether the avatar is in place.
    fn step(&mut self, view: &dyn View, now: Instant) -> Option<Act> {
        self.wake = None;
        // `placed` has been raised: now what the config, or a followed
        // forced sit, wants done once the avatar is in place.
        if let Some(settled) = self.reached.take() {
            if let Some(setting) = self.startup.take() {
                self.startup_reached(setting, settled, view, now);
            }
        }
        // Not in a region, or on the way out of one: nothing is to be
        // done until the avatar's state says where it is.
        let state = view.state()?;
        if let Some(stand) = self.owed_stand(state, view) {
            return Some(stand);
        }
        let action = match self.rec.decide(now) {
            Decision::Wait(until) => {
                self.not_held_back();
                if self.exempt && !self.stand_owed && self.in_place() {
                    // Reached: from here on the restrictions hold again.
                    self.exempt = false;
                }
                let settled = self.settle(state, now);
                self.wake = [until, settled].into_iter().flatten().min();
                return None;
            }
            Decision::Start(action) => action,
        };
        if matches!(action, Action::Teleport | Action::Sit) {
            // Found out of place: `placed` is due again once it is back.
            self.placed = false;
        }
        let held = self.book.held().clone();
        let (what, step) = match (action, held.location, held.sit) {
            (Action::Teleport, Some(location), _) => (format!("the teleport to \"{}\"", location.region), Step::Teleport(location)),
            (Action::Sit, _, SitState::Object(object)) => (format!("the sit on {object}"), Step::Sit(object)),
            (Action::SitGround, _, _) => ("the sit on the ground".to_string(), Step::SitGround),
            // Asked for only while a location or an object is held.
            _ => return None,
        };
        let mut standing = self.standing();
        match view.step(&step, standing) {
            Verdict::Go => self.not_held_back(),
            Verdict::LetThrough(why) => {
                self.not_held_back();
                self.say(format!("rlv: {what} goes ahead although {why}: persist override {}", step.sort()));
                standing = Standing::Exempt;
            }
            // Not started, so not a failed attempt: the next time the
            // handler is asked, it looks again.
            Verdict::HeldBack { why, look } => {
                if self.held_step.as_ref() != Some(&(what.clone(), why.clone())) {
                    self.not_held_back();
                    self.say(format!("rlv: holding back {what}: {why}"));
                    self.held_step = Some((what, why));
                }
                // A seat the simulator has not described may be near
                // enough once it is: the scan is to find it.
                return match step {
                    Step::Sit(object) if look && self.sought != Some(object) => {
                        self.sought = Some(object);
                        Some(Act::Look(object))
                    }
                    _ => None,
                };
            }
        }
        self.rec.started(action);
        let (request, object) = match step {
            Step::Teleport(Location { region, position }) => {
                let mut args: Vec<String> = position.iter().map(f32::to_string).collect();
                args.push(region);
                (Request::Tp(args), None)
            }
            Step::Sit(object) => (Request::Sit(object.to_string()), Some(object)),
            Step::SitGround => (Request::Sit("ground".to_string()), None),
            Step::Stand => (Request::Stand, None),
        };
        let (act, answer) = self.give(request, standing);
        match action {
            // The simulator does not answer a ground sit; sent is done.
            Action::SitGround => self.quiet.push(("sit on the ground", answer)),
            Action::Teleport | Action::Sit => self.flight = Some(Flight { action, object, answer }),
        }
        Some(act)
    }

    /// Looks whether the avatar has come to be where it is held: raises
    /// `placed` then, after which the config's `persist`, or the second
    /// persist of a followed forced sit, is applied the first time.
    /// Returns when to look again while the seat's position is waited
    /// for.
    fn settle(&mut self, state: &AvatarState, now: Instant) -> Option<Instant> {
        if self.rec.is_manual() {
            return None;
        }
        let arrival = Arrival {
            present: true,
            in_target_region: self.rec.in_target_region(),
            seated_on_target: self.rec.seated_on_target(),
            ground_sat: self.rec.ground_sat(),
            seat_frame_known: state.sitting == SitKind::Object && state.position.is_some(),
        };
        // The handler does not know whether anything waits for the
        // seat's position, so it always waits for it.
        let setting = self.startup.unwrap_or(Persist::Off);
        match startup_due(self.book.held().sit, setting, true, arrival, self.waiting_since, now) {
            Startup::NotYet => {
                self.waiting_since = None;
                self.placed = false;
                None
            }
            _ if self.placed || self.stand_owed => None,
            Startup::Wait(until) => {
                self.waiting_since.get_or_insert(now);
                Some(until)
            }
            Startup::Now { settled } => {
                self.waiting_since = None;
                self.placed = true;
                self.announce();
                self.raising.push_back(Event::Placed { time: wall_clock() });
                // The setting is applied when the event has been raised.
                self.reached = self.startup.map(|_| settled);
                None
            }
        }
    }

    /// The avatar is where the config, or a followed forced sit, puts it:
    /// applies `setting`. `settled` is false when the seat's position was
    /// waited for in vain.
    fn startup_reached(&mut self, setting: Persist, settled: bool, view: &dyn View, now: Instant) {
        let for_rlv = std::mem::take(&mut self.follow_seat);
        let Persist::On { position, sit } = setting else {
            self.say("the avatar is in place and `persist` is off".to_string());
            self.set_manual(true);
            return;
        };
        if !settled {
            self.say(format!(
                "the simulator has not said where the seat is within {} s; \
                 persisting the position from before the sit",
                SEAT_POSITION_WAIT.as_secs()
            ));
        }
        let word = |source| if source == Source::Cur { "cur" } else { "cfg" };
        let whose = if for_rlv { "rlv: following" } else { "config" };
        let what = format!("{whose}: persist {} {}", word(position), word(sit));
        self.say(what.clone());
        let location = if position == Source::Cur {
            LocationArg::Cur
        } else {
            LocationArg::Cfg
        };
        let sit = if sit == Source::Cur { SitArg::Cur } else { SitArg::Cfg };
        // The seat is still the one the forced sit made the held one.
        let seat_sender = self.seat_sender.filter(|_| for_rlv);
        if let Err(reason) = self.persist(&location, sit, false, view, now) {
            self.say(format!("{what} refused: {reason}"));
        }
        self.seat_sender = seat_sender;
        // It is where this persist holds it: that is how it was found.
        self.placed = true;
    }
}

impl russel_core::handler::Handler for Keeper {
    fn name(&self) -> &'static str {
        NAME
    }

    fn wants(&self, event: &str) -> bool {
        event == "state" || event.starts_with("moved:") || event.starts_with("teleport:")
    }

    fn fire(&mut self, event: &Event, view: &dyn View, now: Instant) {
        self.take_answers(view, now);
        match event {
            Event::State(change) => self.state_changed(change, view, now),
            Event::Moved(moved) => self.moved(moved, view, now),
            Event::Teleport(ended) => match ended.failed {
                None => {
                    self.rec.teleport_arrived();
                    let after = self.follow.arrived();
                    self.after_forced(after, "", view, now);
                }
                Some(_) => {
                    let after = self.follow.failed();
                    self.after_forced(after, "the teleport failed", view, now);
                }
            },
            _ => {}
        }
    }

    fn next(&mut self, view: &dyn View, now: Instant) -> Option<Act> {
        self.take_answers(view, now);
        if let Some(event) = self.next_event() {
            return Some(Act::Raise(event));
        }
        let act = self.step(view, now);
        // What the look at the avatar's place has to tell.
        act.or_else(|| self.next_event().map(Act::Raise))
    }

    fn command(&mut self, request: &Request, origin: Origin, view: &dyn View, now: Instant) -> Option<Result<String, String>> {
        let exempt = origin == Origin::Exempt;
        match request {
            Request::Persist { location, sit } => {
                let (location, sit) = (location.as_deref().unwrap_or("cur"), sit.as_deref().unwrap_or("cur"));
                Some(self.persist_command(location, sit, exempt, view, now))
            }
            Request::Home => Some(self.persist_command("last", "last", exempt, view, now)),
            _ => None,
        }
    }

    fn deadline(&self) -> Option<Instant> {
        self.wake
    }

    fn take_log(&mut self) -> Vec<String> {
        std::mem::take(&mut self.log)
    }
}
