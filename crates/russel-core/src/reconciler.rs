//! The decision logic of the login: when the bot logs in, where it asks
//! to be placed, how long it waits between attempts and when it gives up.
//! `decide` is a pure function of what is observed and remembered; the
//! event methods on `Reconciler` are the only places that state changes.
//! Where the avatar is put once it is connected is the business of the
//! handler that holds the placement. No I/O happens here.

use crate::backoff::Backoff;
use russel_protocol::login::{Failure, Start};
pub use russel_protocol::surroundings::same_region;
use std::time::{Duration, Instant};

const LOGIN_FIRST: Duration = Duration::from_secs(10);
const LOGIN_MAX: Duration = Duration::from_secs(5 * 60);
const REFUSED_LOGIN_MAX: Duration = Duration::from_secs(30 * 60);
/// How long a session must last before its backoff starts over.
const STABLE_AFTER: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    /// Nothing to do until the given time, or until something changes.
    Wait(Option<Instant>),
    /// Log in, asking to be placed there.
    Login(Start),
    Exit {
        code: i32,
        message: String,
    },
}

/// Chooses between logging in and waiting. `start` is where a login asks
/// to be placed while the bot holds its placement: at the held location,
/// or where the config says while none is held. `manual` says that the
/// avatar stays where commands put it: a login then asks for the last
/// location.
pub fn decide(memory: &Reconciler, start: Start, manual: bool, now: Instant) -> Decision {
    if let Some(message) = &memory.fatal {
        return Decision::Exit {
            code: 1,
            message: message.clone(),
        };
    }
    if memory.logging_in || memory.connected {
        return Decision::Wait(None);
    }
    let start = if memory.last_login_refused || manual { Start::Last } else { start };
    match memory.next_login {
        Some(at) if now < at => Decision::Wait(Some(at)),
        _ => Decision::Login(start),
    }
}

#[derive(Debug, Clone)]
pub struct Reconciler {
    /// A login is under way: until the avatar has entered a region, or
    /// the attempt has failed.
    logging_in: bool,
    /// The avatar is in a region.
    connected: bool,
    login: Backoff,
    next_login: Option<Instant>,
    had_successful_login: bool,
    last_login_refused: bool,
    last_start: Start,
    connected_since: Option<Instant>,
    fatal: Option<String>,
}

impl Default for Reconciler {
    fn default() -> Reconciler {
        Reconciler::new()
    }
}

impl Reconciler {
    pub fn new() -> Reconciler {
        Reconciler {
            logging_in: false,
            connected: false,
            login: Backoff::new(LOGIN_FIRST),
            next_login: None,
            had_successful_login: false,
            last_login_refused: false,
            last_start: Start::Last,
            connected_since: None,
            fatal: None,
        }
    }

    pub fn decide(&self, start: Start, manual: bool, now: Instant) -> Decision {
        decide(self, start, manual, now)
    }

    /// A login returned by `decide` is now in progress.
    pub fn started(&mut self, start: Start) {
        self.logging_in = true;
        self.last_start = start;
    }

    fn login_delay(&mut self, now: Instant) -> Duration {
        let max = if self.last_login_refused && self.had_successful_login {
            REFUSED_LOGIN_MAX
        } else {
            LOGIN_MAX
        };
        let delay = self.login.next_delay(max);
        self.next_login = Some(now + delay);
        delay
    }

    /// The grid accepted the login; it stays in progress until the avatar
    /// has entered a region.
    pub fn login_accepted(&mut self) {
        self.last_login_refused = false;
    }

    /// The grid demands something the bot cannot supply. Never retried.
    pub fn login_needs_operator(&mut self, failure: &Failure) {
        self.logging_in = false;
        self.fatal = Some(if failure.reason == "mfa_challenge" {
            "the grid asks for multi-factor authentication, which is not supported".to_string()
        } else {
            format!("the grid demands operator action ({}): {}", failure.reason, failure.message)
        });
    }

    /// The grid rejected the attempt with its credential-or-location reason.
    /// Returns the delay before the next attempt, or `None` when giving up.
    pub fn login_refused(&mut self, failure: &Failure, now: Instant) -> Option<Duration> {
        self.logging_in = false;
        if !self.had_successful_login && self.last_start == Start::Last {
            self.fatal = Some(format!("credentials rejected by the grid: {}", failure.message));
            return None;
        }
        self.last_login_refused = true;
        Some(self.login_delay(now))
    }

    /// Any other login failure. Returns the delay before the next attempt.
    pub fn login_failed(&mut self, now: Instant) -> Duration {
        self.logging_in = false;
        self.last_login_refused = false;
        self.login_delay(now)
    }

    /// The avatar is connected and in a region, after a login or a
    /// teleport.
    pub fn region_entered(&mut self, now: Instant) {
        if std::mem::take(&mut self.logging_in) {
            self.had_successful_login = true;
            self.connected_since = Some(now);
        }
        self.connected = true;
    }

    /// The session ended, whatever the cause. Returns the delay before the
    /// next login.
    pub fn session_lost(&mut self, now: Instant) -> Duration {
        let stable = self.connected_since.is_some_and(|since| now.duration_since(since) >= STABLE_AFTER);
        if stable {
            self.login.reset();
        }
        self.connected = false;
        self.logging_in = false;
        self.connected_since = None;
        self.login_delay(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn failure(reason: &str) -> Failure {
        Failure {
            reason: reason.to_string(),
            message: format!("{reason} message"),
        }
    }

    /// Starts the login `decide` returns for a bot that holds a location,
    /// and reports the decision.
    fn step(rec: &mut Reconciler, now: Instant) -> Decision {
        step_as(rec, Start::Target, false, now)
    }

    fn step_as(rec: &mut Reconciler, start: Start, manual: bool, now: Instant) -> Decision {
        let decision = rec.decide(start, manual, now);
        if let Decision::Login(start) = decision {
            rec.started(start);
        }
        decision
    }

    /// A reconciler whose avatar has logged in.
    fn logged_in(now: Instant) -> Reconciler {
        let mut rec = Reconciler::new();
        assert_eq!(step(&mut rec, now), Decision::Login(Start::Target));
        rec.login_accepted();
        rec.region_entered(now);
        rec
    }

    #[test]
    fn login_landing_in_target_region_sits_without_teleporting() {
        let now = Instant::now();
        let mut rec = Reconciler::new();
        assert_eq!(step(&mut rec, now), Decision::Login(Start::Target));
        // One login at a time.
        assert_eq!(rec.decide(Start::Target, false, now), Decision::Wait(None));
        rec.login_accepted();
        assert_eq!(rec.decide(Start::Target, false, now), Decision::Wait(None));
        rec.region_entered(now);
        // Connected: the rest is the placement's.
        assert_eq!(rec.decide(Start::Target, false, now + secs(3600)), Decision::Wait(None));
    }

    #[test]
    fn kicked_while_seated_logs_in_again_after_the_login_delay() {
        let now = Instant::now();
        let mut rec = logged_in(now);
        let lost = now + secs(60);
        assert_eq!(rec.session_lost(lost), secs(10));
        assert_eq!(
            rec.decide(Start::Target, false, lost + secs(9)),
            Decision::Wait(Some(lost + secs(10)))
        );
        assert_eq!(step(&mut rec, lost + secs(10)), Decision::Login(Start::Target));
    }

    #[test]
    fn kicked_in_manual_mode_logs_in_at_the_last_location_and_stays() {
        let now = Instant::now();
        let mut rec = logged_in(now);
        // Moved to another region: nothing for the login to do.
        rec.region_entered(now + secs(5));
        let lost = now + secs(60);
        assert_eq!(rec.session_lost(lost), secs(10));
        assert_eq!(
            rec.decide(Start::Target, true, lost + secs(9)),
            Decision::Wait(Some(lost + secs(10)))
        );
        assert_eq!(
            step_as(&mut rec, Start::Target, true, lost + secs(10)),
            Decision::Login(Start::Last)
        );
        rec.login_accepted();
        rec.region_entered(lost + secs(11));
        assert_eq!(rec.decide(Start::Target, true, lost + secs(11)), Decision::Wait(None));
    }

    #[test]
    fn going_manual_does_not_interrupt_a_login() {
        let now = Instant::now();
        let mut rec = Reconciler::new();
        assert_eq!(step(&mut rec, now), Decision::Login(Start::Target));
        assert_eq!(rec.decide(Start::Target, true, now), Decision::Wait(None));
        rec.login_accepted();
        rec.region_entered(now);
        assert_eq!(rec.decide(Start::Target, true, now), Decision::Wait(None));
    }

    #[test]
    fn login_delay_doubles_up_to_five_minutes_while_the_grid_is_down() {
        let mut at = Instant::now();
        let mut rec = Reconciler::new();
        let mut delays = Vec::new();
        for _ in 0..8 {
            assert_eq!(step(&mut rec, at), Decision::Login(Start::Target));
            let delay = rec.login_failed(at);
            delays.push(delay.as_secs());
            at += delay;
        }
        assert_eq!(delays, [10, 20, 40, 80, 160, 300, 300, 300]);
        // The server is back: the next attempt works.
        assert_eq!(step(&mut rec, at), Decision::Login(Start::Target));
        rec.login_accepted();
        rec.region_entered(at);
        assert_eq!(rec.decide(Start::Target, false, at), Decision::Wait(None));
    }

    #[test]
    fn sessions_that_keep_dropping_slow_the_logins_down() {
        let mut at = Instant::now();
        let mut rec = Reconciler::new();
        let mut delays = Vec::new();
        for _ in 0..7 {
            assert_eq!(step(&mut rec, at), Decision::Login(Start::Target));
            rec.login_accepted();
            rec.region_entered(at);
            at += secs(30);
            let delay = rec.session_lost(at);
            delays.push(delay.as_secs());
            at += delay;
        }
        assert_eq!(delays, [10, 20, 40, 80, 160, 300, 300]);
    }

    #[test]
    fn login_delay_starts_over_only_after_five_minutes_connected() {
        let mut at = Instant::now();
        let mut rec = logged_in(at);
        at += secs(299);
        assert_eq!(rec.session_lost(at), secs(10));
        at += secs(10);
        step(&mut rec, at);
        rec.login_accepted();
        rec.region_entered(at);
        at += secs(299);
        assert_eq!(rec.session_lost(at), secs(20), "short session keeps the backoff growing");
        at += secs(20);
        step(&mut rec, at);
        rec.login_accepted();
        rec.region_entered(at);
        at += secs(300);
        assert_eq!(rec.session_lost(at), secs(10), "stable session resets it");
    }

    #[test]
    fn a_teleport_to_another_region_is_not_a_new_session() {
        let mut at = Instant::now();
        let mut rec = logged_in(at);
        // The avatar arrives in other regions for five minutes.
        for _ in 0..3 {
            at += secs(100);
            rec.region_entered(at);
        }
        assert_eq!(rec.session_lost(at), secs(10));
        at += secs(10);
        step(&mut rec, at);
        rec.login_accepted();
        rec.region_entered(at);
        assert_eq!(rec.session_lost(at + secs(300)), secs(10), "counted from the login");
    }

    #[test]
    fn loss_during_login_handshake_counts_as_a_failed_login() {
        let now = Instant::now();
        let mut rec = Reconciler::new();
        step(&mut rec, now);
        rec.login_accepted();
        assert_eq!(rec.session_lost(now + secs(30)), secs(10));
        assert_eq!(step(&mut rec, now + secs(40)), Decision::Login(Start::Target));
    }

    #[test]
    fn wrong_password_at_startup_exits_after_two_attempts() {
        let now = Instant::now();
        let mut rec = Reconciler::new();
        assert_eq!(step(&mut rec, now), Decision::Login(Start::Target));
        assert_eq!(rec.login_refused(&failure("key"), now), Some(secs(10)));
        // The second attempt asks for the last location.
        assert_eq!(step(&mut rec, now + secs(10)), Decision::Login(Start::Last));
        assert_eq!(rec.login_refused(&failure("key"), now + secs(10)), None);
        match rec.decide(Start::Target, false, now + secs(10)) {
            Decision::Exit { code: 1, message } => assert!(message.contains("credentials rejected")),
            other => panic!("expected exit, got {other:?}"),
        }
    }

    #[test]
    fn target_region_down_at_startup_logs_in_at_last_location() {
        let now = Instant::now();
        let mut rec = Reconciler::new();
        step(&mut rec, now);
        rec.login_refused(&failure("key"), now);
        assert_eq!(step(&mut rec, now + secs(10)), Decision::Login(Start::Last));
        rec.login_accepted();
        rec.region_entered(now + secs(11));
        assert_eq!(rec.decide(Start::Target, false, now + secs(11)), Decision::Wait(None));
        // Later logins ask for the target region again.
        rec.session_lost(now + secs(400));
        assert_eq!(step(&mut rec, now + secs(1000)), Decision::Login(Start::Target));
    }

    #[test]
    fn refusals_after_a_successful_login_are_retried_up_to_thirty_minutes_apart() {
        let mut at = Instant::now();
        let mut rec = logged_in(at);
        at += secs(600);
        at += rec.session_lost(at);
        assert_eq!(step(&mut rec, at), Decision::Login(Start::Target));
        let mut delays = Vec::new();
        for _ in 0..10 {
            let delay = rec.login_refused(&failure("key"), at).expect("must not give up");
            delays.push(delay.as_secs());
            at += delay;
            assert_eq!(step(&mut rec, at), Decision::Login(Start::Last));
        }
        assert_eq!(delays, [20, 40, 80, 160, 320, 640, 1280, 1800, 1800, 1800]);
    }

    #[test]
    fn multi_factor_challenge_exits_without_retrying() {
        let now = Instant::now();
        let mut rec = Reconciler::new();
        step(&mut rec, now);
        rec.login_needs_operator(&failure("mfa_challenge"));
        match rec.decide(Start::Target, false, now + secs(3600)) {
            Decision::Exit { code: 1, message } => {
                assert!(message.contains("multi-factor authentication"), "{message}")
            }
            other => panic!("expected exit, got {other:?}"),
        }
    }

    #[test]
    fn region_names_compare_without_case_or_padding() {
        assert!(same_region("Target", " target "));
        assert!(!same_region("Target", "Target 2"));
    }

    #[test]
    fn nothing_configured_but_the_account_holds_where_it_arrived() {
        let now = Instant::now();
        let mut rec = Reconciler::new();
        // No location is held yet: where the config's `start` says.
        assert_eq!(step_as(&mut rec, Start::Last, false, now), Decision::Login(Start::Last));
        rec.login_accepted();
        rec.region_entered(now);
        // It logs in where it arrived whenever the session is lost: the
        // first location is held by then.
        let lost = now + secs(5000);
        assert_eq!(rec.session_lost(lost), secs(10));
        assert_eq!(step(&mut rec, lost + secs(10)), Decision::Login(Start::Target));
    }

    #[test]
    fn a_goal_set_while_disconnected_waits_for_the_login() {
        let now = Instant::now();
        let mut rec = logged_in(now);
        let lost = now + secs(60);
        rec.session_lost(lost);
        // Whatever is persisted meanwhile, the login keeps its delay.
        assert_eq!(
            rec.decide(Start::Target, false, lost + secs(1)),
            Decision::Wait(Some(lost + secs(10)))
        );
        assert_eq!(step(&mut rec, lost + secs(10)), Decision::Login(Start::Target));
    }

    #[test]
    fn start_at_home_falls_back_to_the_last_location_when_refused() {
        let now = Instant::now();
        let mut rec = Reconciler::new();
        assert_eq!(step_as(&mut rec, Start::Home, false, now), Decision::Login(Start::Home));
        assert_eq!(rec.login_refused(&failure("key"), now), Some(secs(10)));
        assert_eq!(step_as(&mut rec, Start::Home, false, now + secs(10)), Decision::Login(Start::Last));
        rec.login_accepted();
        rec.region_entered(now + secs(11));
        assert_eq!(rec.decide(Start::Home, false, now + secs(11)), Decision::Wait(None));
        // The next login asks for home again.
        let lost = now + secs(1000);
        let delay = rec.session_lost(lost);
        assert_eq!(step_as(&mut rec, Start::Home, false, lost + delay), Decision::Login(Start::Home));
    }

    #[test]
    fn first_refusal_at_the_last_location_is_fatal() {
        let now = Instant::now();
        let mut rec = Reconciler::new();
        assert_eq!(step_as(&mut rec, Start::Last, false, now), Decision::Login(Start::Last));
        assert_eq!(rec.login_refused(&failure("key"), now), None);
        assert!(matches!(rec.decide(Start::Last, false, now), Decision::Exit { code: 1, .. }));
    }
}
