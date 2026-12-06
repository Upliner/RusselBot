//! When the avatar counts as being where the placement holds it, for
//! the config's `persist` setting, which is applied then, and for the
//! `placed` event: in the region and seated as held, and with the seated
//! position known or waited for long enough.

use russel_core::config::{Persist, Source};
use russel_core::persist::SitState;
use std::time::{Duration, Instant};

/// How long the simulator is waited for to say where the seat is, so
/// that the position taken is the seated one.
pub const SEAT_POSITION_WAIT: Duration = Duration::from_secs(10);

/// What the handler sees of the avatar when it asks whether the config
/// placement is reached.
#[derive(Debug, Clone, Copy)]
pub struct Arrival {
    /// In a region and not on the way out of it.
    pub present: bool,
    pub in_target_region: bool,
    pub seated_on_target: bool,
    /// The ground sit has been handed to the simulator.
    pub ground_sat: bool,
    /// The seated avatar's position has been worked out from its seat.
    pub seat_frame_known: bool,
}

#[derive(Debug, PartialEq)]
pub enum Startup {
    /// The config placement is not reached.
    NotYet,
    /// It is, but for the seat's position; look again then.
    Wait(Instant),
    /// Apply the setting now. `settled` is false when the seat's position
    /// was waited for in vain.
    Now { settled: bool },
}

/// Whether the config's `persist` is due. `sit` is the config's sit state;
/// `rest` says that the rest of the startup script waits for this too;
/// `since` is when the wait for the seat's position began, if it has.
pub fn startup_due(sit: SitState, setting: Persist, rest: bool, arrival: Arrival, since: Option<Instant>, now: Instant) -> Startup {
    if !arrival.present || !arrival.in_target_region {
        return Startup::NotYet;
    }
    let reached = match sit {
        SitState::Object(_) => arrival.seated_on_target,
        SitState::Ground => arrival.ground_sat,
        SitState::Stand | SitState::Unchanged => true,
    };
    if !reached {
        return Startup::NotYet;
    }
    // Only a `cur` location is about where the avatar sits, and a script
    // may ask for one.
    let wants_position = rest || matches!(setting, Persist::On { position: Source::Cur, .. });
    if wants_position && matches!(sit, SitState::Object(_)) && !arrival.seat_frame_known {
        let deadline = since.unwrap_or(now) + SEAT_POSITION_WAIT;
        if now < deadline {
            return Startup::Wait(deadline);
        }
        return Startup::Now { settled: false };
    }
    Startup::Now { settled: true }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    const CUR: Persist = Persist::On {
        position: Source::Cur,
        sit: Source::Cur,
    };
    const CFG: Persist = Persist::On {
        position: Source::Cfg,
        sit: Source::Cfg,
    };

    fn object() -> Uuid {
        Uuid::from_u128(1)
    }

    fn bench() -> Uuid {
        Uuid::from_bytes([9; 16])
    }

    /// In the target region, nothing more.
    fn arrived() -> Arrival {
        Arrival {
            present: true,
            in_target_region: true,
            seated_on_target: false,
            ground_sat: false,
            seat_frame_known: false,
        }
    }

    #[test]
    fn the_config_placement_is_reached_according_to_its_sit() {
        let now = Instant::now();
        let due = |sit, arrival| startup_due(sit, CFG, false, arrival, None, now);
        // No seat: being there is enough.
        assert_eq!(due(SitState::Stand, arrived()), Startup::Now { settled: true });
        // An object: seated on it.
        assert_eq!(due(SitState::Object(object()), arrived()), Startup::NotYet);
        let seated = Arrival {
            seated_on_target: true,
            ..arrived()
        };
        assert_eq!(due(SitState::Object(object()), seated), Startup::Now { settled: true });
        // The ground: the ground sit sent.
        assert_eq!(due(SitState::Ground, arrived()), Startup::NotYet);
        assert_eq!(
            due(
                SitState::Ground,
                Arrival {
                    ground_sat: true,
                    ..arrived()
                }
            ),
            Startup::Now { settled: true }
        );
        // Never before the avatar is in the target region and staying.
        for sit in [SitState::Stand, SitState::Ground, SitState::Object(object())] {
            let reached = Arrival {
                seated_on_target: true,
                ground_sat: true,
                seat_frame_known: true,
                ..arrived()
            };
            assert_eq!(
                due(
                    sit,
                    Arrival {
                        in_target_region: false,
                        ..reached
                    }
                ),
                Startup::NotYet
            );
            assert_eq!(due(sit, Arrival { present: false, ..reached }), Startup::NotYet);
        }
    }

    #[test]
    fn a_current_location_waits_ten_seconds_for_the_seat() {
        let now = Instant::now();
        let seated = Arrival {
            seated_on_target: true,
            ..arrived()
        };
        let sit = SitState::Object(object());
        // The seat's position is known: at once.
        let known = Arrival {
            seat_frame_known: true,
            ..seated
        };
        assert_eq!(startup_due(sit, CUR, false, known, None, now), Startup::Now { settled: true });
        // Not known: wait, from when the wait began.
        assert_eq!(
            startup_due(sit, CUR, false, seated, None, now),
            Startup::Wait(now + SEAT_POSITION_WAIT)
        );
        let later = now + Duration::from_secs(4);
        assert_eq!(
            startup_due(sit, CUR, false, seated, Some(now), later),
            Startup::Wait(now + SEAT_POSITION_WAIT)
        );
        assert_eq!(
            startup_due(sit, CUR, false, known, Some(now), later),
            Startup::Now { settled: true }
        );
        // After ten seconds it goes ahead with what it has.
        let late = now + SEAT_POSITION_WAIT;
        assert_eq!(
            startup_due(sit, CUR, false, seated, Some(now), late),
            Startup::Now { settled: false }
        );
        // Only a current location is about the seat's position.
        let seat_only = Persist::On {
            position: Source::Cfg,
            sit: Source::Cur,
        };
        for setting in [CFG, seat_only, Persist::Off] {
            assert_eq!(startup_due(sit, setting, false, seated, None, now), Startup::Now { settled: true });
        }
        // And only a seat on an object has one.
        let on_ground = Arrival {
            ground_sat: true,
            ..arrived()
        };
        assert_eq!(
            startup_due(SitState::Ground, CUR, false, on_ground, None, now),
            Startup::Now { settled: true }
        );
        assert_eq!(
            startup_due(SitState::Stand, CUR, false, arrived(), None, now),
            Startup::Now { settled: true }
        );
    }

    #[test]
    fn a_waiting_script_waits_for_the_seats_position() {
        let now = Instant::now();
        let seated = Arrival {
            seated_on_target: true,
            ..arrived()
        };
        let known = Arrival {
            seat_frame_known: true,
            ..seated
        };
        let sit = SitState::Object(object());
        for setting in [CFG, Persist::Off] {
            // With a rest of the script: as a current location waits.
            assert_eq!(
                startup_due(sit, setting, true, seated, None, now),
                Startup::Wait(now + SEAT_POSITION_WAIT),
                "{setting:?}"
            );
            assert_eq!(
                startup_due(sit, setting, true, seated, Some(now), now + SEAT_POSITION_WAIT),
                Startup::Now { settled: false }
            );
            assert_eq!(startup_due(sit, setting, true, known, None, now), Startup::Now { settled: true });
            // Without one: as before.
            assert_eq!(startup_due(sit, setting, false, seated, None, now), Startup::Now { settled: true });
        }
        // Nothing is waited for when the avatar is not to sit on an object,
        // and nothing is due before the placement is reached.
        assert_eq!(
            startup_due(SitState::Stand, Persist::Off, true, arrived(), None, now),
            Startup::Now { settled: true }
        );
        assert_eq!(startup_due(sit, Persist::Off, true, arrived(), None, now), Startup::NotYet);
    }

    #[test]
    fn the_seated_position_of_a_followed_sit_is_waited_for() {
        // What `apply_startup` asks once the followed seat is held.
        let cur = Persist::On {
            position: Source::Cur,
            sit: Source::Cur,
        };
        let held = SitState::Object(bench());
        let now = Instant::now();
        assert_eq!(startup_due(held, cur, false, arrived(), None, now), Startup::NotYet);
        let seated = Arrival {
            seated_on_target: true,
            ..arrived()
        };
        assert_eq!(
            startup_due(held, cur, false, seated, None, now),
            Startup::Wait(now + SEAT_POSITION_WAIT)
        );
        let later = now + SEAT_POSITION_WAIT;
        assert_eq!(
            startup_due(held, cur, false, seated, Some(now), later),
            Startup::Now { settled: false }
        );
        let described = Arrival {
            seat_frame_known: true,
            ..seated
        };
        assert_eq!(
            startup_due(held, cur, false, described, Some(now), now),
            Startup::Now { settled: true }
        );
    }
}
