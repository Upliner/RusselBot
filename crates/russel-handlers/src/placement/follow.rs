//! Following forced RLV movements: what the placement does about what
//! it holds after a step of one, while forced movements are followed.

use russel_core::persist::SitState;

/// A forced movement the commands have begun.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Movement {
    Sit,
    Ground,
    Stand,
    Teleport,
}

/// What the bot does about its placement after a step of a forced movement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum After {
    Nothing,
    /// Carry out `persist cur <sit state>`.
    Persist(SitState),
    /// The movement came to nothing: back to the placement mode from
    /// before it.
    Restore {
        manual: bool,
    },
}

/// Follows forced movements that end later than they are accepted: a
/// teleport is persisted when the avatar has arrived. (A followed sit is a
/// persist from the start, and is the bot's own business.)
#[derive(Debug, Default)]
pub struct Follow {
    /// A followed teleport is under way; whether the bot was in manual
    /// mode before it.
    teleport: Option<bool>,
}

impl Follow {
    /// The commands accepted a forced movement while the bot was in the
    /// placement mode `was_manual`. An earlier teleport under way is given
    /// up; its mode is the one to go back to.
    pub fn moved(&mut self, movement: Movement, follow: bool, was_manual: bool) -> After {
        let before = self.teleport.take().unwrap_or(was_manual);
        match (follow, movement) {
            (false, _) | (true, Movement::Sit) => After::Nothing,
            (true, Movement::Stand) => After::Persist(SitState::Stand),
            (true, Movement::Ground) => After::Persist(SitState::Ground),
            (true, Movement::Teleport) => {
                self.teleport = Some(before);
                After::Nothing
            }
        }
    }

    /// The avatar has arrived somewhere.
    pub fn arrived(&mut self) -> After {
        match self.teleport.take() {
            Some(_) => After::Persist(SitState::Stand),
            None => After::Nothing,
        }
    }

    /// A teleport failed, or the session was lost.
    pub fn failed(&mut self) -> After {
        match self.teleport.take() {
            Some(manual) => After::Restore { manual },
            None => After::Nothing,
        }
    }

    /// The operator has taken over, or something else was persisted.
    pub fn give_up(&mut self) {
        self.teleport = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropped_movements_are_followed_by_nothing() {
        let mut follow = Follow::default();
        for movement in [Movement::Sit, Movement::Ground, Movement::Stand, Movement::Teleport] {
            assert_eq!(follow.moved(movement, false, false), After::Nothing);
        }
        assert_eq!(follow.arrived(), After::Nothing);
        assert_eq!(follow.failed(), After::Nothing);
    }

    #[test]
    fn a_followed_stand_and_ground_sit_are_persisted_at_once() {
        let mut follow = Follow::default();
        assert_eq!(follow.moved(Movement::Stand, true, false), After::Persist(SitState::Stand));
        assert_eq!(follow.moved(Movement::Ground, true, true), After::Persist(SitState::Ground));
        // Nothing is left under way.
        assert_eq!(follow.arrived(), After::Nothing);
        assert_eq!(follow.failed(), After::Nothing);
    }

    #[test]
    fn a_followed_teleport_is_persisted_on_arrival() {
        let mut follow = Follow::default();
        assert_eq!(follow.moved(Movement::Teleport, true, false), After::Nothing);
        assert_eq!(follow.arrived(), After::Persist(SitState::Stand));
        // Once: a later arrival is not this teleport's.
        assert_eq!(follow.arrived(), After::Nothing);
    }

    #[test]
    fn a_followed_teleport_that_fails_gives_the_earlier_mode_back() {
        for was_manual in [false, true] {
            let mut follow = Follow::default();
            follow.moved(Movement::Teleport, true, was_manual);
            assert_eq!(follow.failed(), After::Restore { manual: was_manual });
            assert_eq!(follow.failed(), After::Nothing);
        }
    }

    #[test]
    fn a_followed_teleport_is_given_up_for_what_comes_next() {
        // The operator steps in.
        let mut follow = Follow::default();
        follow.moved(Movement::Teleport, true, false);
        follow.give_up();
        assert_eq!(follow.arrived(), After::Nothing);
        // A forced stand during it is persisted by itself.
        follow.moved(Movement::Teleport, true, false);
        assert_eq!(follow.moved(Movement::Stand, true, true), After::Persist(SitState::Stand));
        assert_eq!(follow.arrived(), After::Nothing);
        // A second teleport keeps the mode from before the first: the bot
        // was holding then, and is in manual mode only because of the first.
        follow.moved(Movement::Teleport, true, false);
        follow.moved(Movement::Teleport, true, true);
        assert_eq!(follow.failed(), After::Restore { manual: false });
        // A movement that is dropped ends a teleport that was followed.
        follow.moved(Movement::Teleport, true, false);
        assert_eq!(follow.moved(Movement::Teleport, false, true), After::Nothing);
        assert_eq!(follow.arrived(), After::Nothing);
    }
}
