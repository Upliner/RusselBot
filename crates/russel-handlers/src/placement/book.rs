//! What the placement handler holds and what it remembers about
//! placements: the held placement, what `last` and `cfg` stand for, and
//! what the two arguments of a persist stand for at the moment it is
//! carried out. Nothing here talks to the bot.

use russel_core::persist::{Location, LocationArg, Placement, SitArg, SitState, Sitting, World};
use russel_protocol::session::NOT_CONNECTED;
use russel_protocol::surroundings::same_region;
use std::collections::VecDeque;
use uuid::Uuid;

/// How many objects the avatar sat on are remembered with their region.
const MAX_SEATS: usize = 64;

/// What the bot holds and what it remembers about placements, for as long
/// as it runs.
#[derive(Debug, Clone)]
pub struct Book {
    /// The placement the config describes.
    config: Placement,
    /// Where the first login of this run put the avatar.
    first: Option<Location>,
    /// The last placement persisted, if any was.
    last: Option<Placement>,
    held: Placement,
    /// The objects the avatar was seated on, with the region it was in,
    /// newest first.
    seats: VecDeque<(Uuid, String)>,
}

impl Book {
    pub fn new(config: Placement) -> Book {
        Book {
            held: config.clone(),
            config,
            first: None,
            last: None,
            seats: VecDeque::new(),
        }
    }

    /// The placement the bot works towards in holding mode, and the one
    /// `home` returns to.
    pub fn held(&self) -> &Placement {
        &self.held
    }

    /// The placement the config describes; its location is the first
    /// location when the config names none.
    pub fn config(&self) -> Placement {
        Placement {
            location: self.config.location.clone().or_else(|| self.first.clone()),
            sit: self.config.sit,
        }
    }

    fn last(&self) -> Placement {
        self.last.clone().unwrap_or_else(|| self.config())
    }

    /// The simulator reported where the avatar is after a login: the first
    /// such report fills every location that waited for it. Returns whether
    /// the held placement changed.
    pub fn first_location(&mut self, location: Location) -> bool {
        if self.first.is_some() {
            return false;
        }
        if let Some(Placement { location: slot @ None, .. }) = &mut self.last {
            *slot = Some(location.clone());
        }
        let changed = self.held.location.is_none();
        if changed {
            self.held.location = Some(location.clone());
        }
        self.first = Some(location);
        changed
    }

    /// The simulator confirmed the avatar seated on `object` in `region`.
    pub fn seated(&mut self, object: Uuid, region: &str) {
        self.seats.retain(|(known, _)| *known != object);
        self.seats.push_front((object, region.to_string()));
        self.seats.truncate(MAX_SEATS);
    }

    /// The region `object` is known to be in: the current one when it has
    /// been learned there, else the one the avatar last sat on it in.
    fn region_of(&self, object: Uuid, world: Option<&dyn World>) -> Option<String> {
        world.and_then(|world| world.region_of(object)).or_else(|| {
            self.seats
                .iter()
                .find(|(known, _)| *known == object)
                .map(|(_, region)| region.clone())
        })
    }

    /// What the two arguments of a persist stand for right now. `world` is
    /// the avatar's surroundings while it is in a region; `last_tp` and
    /// `last_sit` are what the last `tp` and `sit` commands named. Changes
    /// nothing.
    pub fn resolve(
        &self,
        location: &LocationArg,
        sit: SitArg,
        world: Option<&dyn World>,
        last_tp: Option<&Location>,
        last_sit: Option<SitState>,
    ) -> Result<Placement, String> {
        let location = match location {
            LocationArg::At(location) => Some(location.clone()),
            LocationArg::Cur => Some(world.ok_or(NOT_CONNECTED)?.here()),
            LocationArg::Cfg => self.config().location,
            LocationArg::Last => self.last().location,
            LocationArg::LastCmd => last_tp.cloned().or_else(|| self.last().location),
        };
        let sit = match sit {
            SitArg::Is(sit) => sit,
            SitArg::Cur => match world.ok_or(NOT_CONNECTED)?.sitting() {
                Sitting::Object(object) => SitState::Object(object),
                Sitting::Ground => SitState::Ground,
                Sitting::Standing => SitState::Stand,
                Sitting::Unnamed => {
                    return Err("the simulator has not said what the avatar sits on; \
                                give the object's UUID instead of `cur`"
                        .to_string())
                }
            },
            SitArg::Cfg => self.config.sit,
            SitArg::Last => self.last().sit,
            SitArg::LastCmd => last_sit.unwrap_or_else(|| self.last().sit),
        };
        if let (Some(location), SitState::Object(object)) = (&location, sit) {
            if let Some(region) = self
                .region_of(object, world)
                .filter(|region| !same_region(region, &location.region))
            {
                return Err(format!(
                    "the object {object} is in region \"{region}\", but the location is in \"{}\"",
                    location.region
                ));
            }
        }
        Ok(Placement { location, sit })
    }

    /// Makes `placement` the held one and what `last` stands for.
    pub fn commit(&mut self, placement: Placement) {
        self.held = placement.clone();
        self.last = Some(placement);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use russel_core::persist::{parse_location, parse_sit_state};

    fn at(region: &str, x: f32, y: f32, z: f32) -> Location {
        Location {
            region: region.to_string(),
            position: [x, y, z],
        }
    }

    fn object(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    struct Fake {
        here: Location,
        sitting: Sitting,
        known: Vec<Uuid>,
    }

    impl World for Fake {
        fn here(&self) -> Location {
            self.here.clone()
        }
        fn sitting(&self) -> Sitting {
            self.sitting
        }
        fn region_of(&self, object: Uuid) -> Option<String> {
            self.known.contains(&object).then(|| self.here.region.clone())
        }
    }

    fn standing_in(region: &str) -> Fake {
        Fake {
            here: at(region, 60.0, 70.0, 22.0),
            sitting: Sitting::Standing,
            known: Vec::new(),
        }
    }

    /// A book for a config with `region`, `position` and an object as `sit`.
    fn full() -> Book {
        Book::new(Placement {
            location: Some(at("Target", 128.0, 128.0, 25.0)),
            sit: SitState::Object(object(1)),
        })
    }

    /// A book for a config with only the account.
    fn bare() -> Book {
        Book::new(Placement {
            location: None,
            sit: SitState::Stand,
        })
    }

    fn resolve(book: &Book, location: &str, sit: &str, world: Option<&dyn World>) -> Result<Placement, String> {
        book.resolve(&parse_location(location)?, parse_sit_state(sit)?, world, None, None)
    }

    // ------------------------------------------------------ special words

    #[test]
    fn cur_while_seated_is_the_position_and_the_prim() {
        let world = Fake {
            here: at("Target", 131.0, 64.0, 23.0),
            sitting: Sitting::Object(object(9)),
            known: vec![],
        };
        let placement = resolve(&full(), "cur", "cur", Some(&world)).unwrap();
        assert_eq!(
            placement,
            Placement {
                location: Some(world.here.clone()),
                sit: SitState::Object(object(9))
            }
        );
    }

    #[test]
    fn cur_on_the_ground_and_standing() {
        let mut world = standing_in("Target");
        assert_eq!(resolve(&full(), "cur", "cur", Some(&world)).unwrap().sit, SitState::Stand);
        world.sitting = Sitting::Ground;
        assert_eq!(resolve(&full(), "cur", "cur", Some(&world)).unwrap().sit, SitState::Ground);
    }

    #[test]
    fn cur_needs_the_avatar_in_a_region() {
        let book = full();
        assert_eq!(resolve(&book, "cur", "stand", None).unwrap_err(), NOT_CONNECTED);
        assert_eq!(resolve(&book, "cfg", "cur", None).unwrap_err(), NOT_CONNECTED);
        // The other words and full values do not.
        assert!(resolve(&book, "cfg", "cfg", None).is_ok());
        assert!(resolve(&book, "last", "last_cmd", None).is_ok());
        assert!(resolve(&book, "Home/1/2/3", "ground", None).is_ok());
    }

    #[test]
    fn cur_refuses_a_seat_the_simulator_did_not_name() {
        let mut world = standing_in("Target");
        world.sitting = Sitting::Unnamed;
        let reason = resolve(&full(), "cur", "cur", Some(&world)).unwrap_err();
        assert!(reason.contains("UUID"), "{reason}");
        // Only the sit state needs the name.
        assert!(resolve(&full(), "cur", "unchanged", Some(&world)).is_ok());
    }

    #[test]
    fn cfg_is_the_config_placement() {
        let placement = resolve(&full(), "cfg", "cfg", None).unwrap();
        assert_eq!(
            placement,
            Placement {
                location: Some(at("Target", 128.0, 128.0, 25.0)),
                sit: SitState::Object(object(1))
            }
        );
    }

    #[test]
    fn cfg_without_a_position_is_the_first_location() {
        let mut book = bare();
        // Not known yet: accepted, and no location is held.
        assert_eq!(
            resolve(&book, "cfg", "cfg", None).unwrap(),
            Placement {
                location: None,
                sit: SitState::Stand
            }
        );
        assert!(book.first_location(at("Home", 60.0, 70.0, 22.0)));
        let placement = resolve(&book, "cfg", "cfg", None).unwrap();
        assert_eq!(
            placement,
            Placement {
                location: Some(at("Home", 60.0, 70.0, 22.0)),
                sit: SitState::Stand
            }
        );
        // Only the first report counts.
        assert!(!book.first_location(at("Target", 1.0, 2.0, 3.0)));
        assert_eq!(
            resolve(&book, "cfg", "cfg", None).unwrap().location,
            Some(at("Home", 60.0, 70.0, 22.0))
        );
    }

    #[test]
    fn a_configured_position_is_not_replaced_by_the_first_location() {
        let mut book = full();
        assert!(!book.first_location(at("Home", 60.0, 70.0, 22.0)));
        assert_eq!(book.held().location, Some(at("Target", 128.0, 128.0, 25.0)));
        assert_eq!(
            resolve(&book, "cfg", "cfg", None).unwrap().location,
            Some(at("Target", 128.0, 128.0, 25.0))
        );
    }

    #[test]
    fn last_is_the_last_persist_or_else_the_config() {
        let mut book = full();
        assert_eq!(
            resolve(&book, "last", "last", None).unwrap(),
            resolve(&book, "cfg", "cfg", None).unwrap()
        );
        let persisted = Placement {
            location: Some(at("Blue Lagoon", 10.0, 20.0, 30.0)),
            sit: SitState::Ground,
        };
        book.commit(persisted.clone());
        assert_eq!(book.held(), &persisted);
        assert_eq!(resolve(&book, "last", "last", None).unwrap(), persisted);
        // The config values are still there to go back to.
        assert_eq!(resolve(&book, "cfg", "cfg", None).unwrap().sit, SitState::Object(object(1)));
        // Each argument is taken by itself.
        let mixed = resolve(&book, "cfg", "last", None).unwrap();
        assert_eq!(
            mixed,
            Placement {
                location: Some(at("Target", 128.0, 128.0, 25.0)),
                sit: SitState::Ground
            }
        );
    }

    #[test]
    fn last_cmd_is_the_last_tp_and_sit_or_else_last() {
        let mut book = full();
        book.commit(Placement {
            location: Some(at("Blue Lagoon", 10.0, 20.0, 30.0)),
            sit: SitState::Unchanged,
        });
        let (location, sit) = (LocationArg::LastCmd, SitArg::LastCmd);
        // No tp and no sit command yet: as `last`.
        let placement = book.resolve(&location, sit, None, None, None).unwrap();
        assert_eq!(placement, resolve(&book, "last", "last", None).unwrap());
        let tp = at("Home", 100.0, 120.0, 30.0);
        let placement = book.resolve(&location, sit, None, Some(&tp), None).unwrap();
        assert_eq!(
            placement,
            Placement {
                location: Some(tp.clone()),
                sit: SitState::Unchanged
            }
        );
        let placement = book.resolve(&location, sit, None, None, Some(SitState::Object(object(7)))).unwrap();
        assert_eq!(placement.location, Some(at("Blue Lagoon", 10.0, 20.0, 30.0)));
        assert_eq!(placement.sit, SitState::Object(object(7)));
        let placement = book.resolve(&location, sit, None, Some(&tp), Some(SitState::Ground)).unwrap();
        assert_eq!(
            placement,
            Placement {
                location: Some(tp),
                sit: SitState::Ground
            }
        );
    }

    #[test]
    fn a_failed_resolve_changes_nothing() {
        let mut book = full();
        book.commit(Placement {
            location: Some(at("Home", 1.0, 2.0, 3.0)),
            sit: SitState::Ground,
        });
        let before = format!("{book:?}");
        assert!(resolve(&book, "cur", "cur", None).is_err());
        assert!(resolve(&book, "Target/1/2", "cur", None).is_err());
        assert!(resolve(&book, "cfg", "chair", None).is_err());
        assert_eq!(format!("{book:?}"), before);
    }

    #[test]
    fn a_location_that_waited_takes_the_first_location() {
        let mut book = bare();
        let placement = resolve(&book, "cfg", "cfg", None).unwrap();
        book.commit(placement);
        assert_eq!(book.held().location, None);
        assert!(book.first_location(at("Home", 60.0, 70.0, 22.0)));
        assert_eq!(book.held().location, Some(at("Home", 60.0, 70.0, 22.0)));
        assert_eq!(
            resolve(&book, "last", "last", None).unwrap().location,
            Some(at("Home", 60.0, 70.0, 22.0))
        );
    }

    #[test]
    fn a_persisted_location_does_not_wait_for_the_first() {
        let mut book = bare();
        book.commit(Placement {
            location: Some(at("Target", 1.0, 2.0, 3.0)),
            sit: SitState::Stand,
        });
        assert!(!book.first_location(at("Home", 60.0, 70.0, 22.0)));
        assert_eq!(book.held().location, Some(at("Target", 1.0, 2.0, 3.0)));
        assert_eq!(
            resolve(&book, "last", "last", None).unwrap().location,
            Some(at("Target", 1.0, 2.0, 3.0))
        );
    }

    // --------------------------------------------------- the region check

    #[test]
    fn seat_here_and_location_elsewhere_is_refused() {
        let mut book = full();
        book.seated(object(9), "Target");
        let world = Fake {
            here: at("Target", 131.0, 64.0, 23.0),
            sitting: Sitting::Object(object(9)),
            known: vec![],
        };
        let reason = resolve(&book, "Home/128/128/25", "cur", Some(&world)).unwrap_err();
        assert!(reason.contains("\"Home\"") && reason.contains("\"Target\""), "{reason}");
        assert_eq!(book.held(), full().held());
    }

    #[test]
    fn location_here_and_seat_elsewhere_is_refused() {
        let mut book = full();
        book.seated(object(9), "Target");
        let world = standing_in("Home");
        let reason = resolve(&book, "cur", &object(9).to_string(), Some(&world)).unwrap_err();
        assert!(reason.contains("\"Home\"") && reason.contains("\"Target\""), "{reason}");
        // Also without a session, and through the special words.
        book.commit(Placement {
            location: Some(at("Target", 1.0, 2.0, 3.0)),
            sit: SitState::Object(object(9)),
        });
        assert!(resolve(&book, "Home/1/2/3", "last", None).is_err());
        assert!(resolve(&book, "last", "last", None).is_ok());
    }

    #[test]
    fn an_object_the_bot_has_not_met_passes() {
        let book = full();
        let world = standing_in("Target");
        assert!(resolve(&book, "Home/128/128/25", &object(5).to_string(), Some(&world)).is_ok());
        assert!(resolve(&book, "Home/128/128/25", &object(5).to_string(), None).is_ok());
    }

    #[test]
    fn an_object_learned_in_the_current_region_is_known_to_be_there() {
        let book = full();
        let mut world = standing_in("Target");
        world.known.push(object(5));
        assert!(resolve(&book, "Home/128/128/25", &object(5).to_string(), Some(&world)).is_err());
        assert!(resolve(&book, "cur", &object(5).to_string(), Some(&world)).is_ok());
    }

    #[test]
    fn regions_are_compared_without_case_or_padding() {
        let mut book = full();
        book.seated(object(9), "Target");
        assert!(resolve(&book, "target/1/2/3", &object(9).to_string(), None).is_ok());
        assert!(resolve(&book, " TARGET /1/2/3", &object(9).to_string(), None).is_ok());
    }

    #[test]
    fn the_newest_region_of_an_object_counts() {
        let mut book = full();
        book.seated(object(9), "Target");
        book.seated(object(9), "Home");
        assert!(resolve(&book, "Home/1/2/3", &object(9).to_string(), None).is_ok());
        assert!(resolve(&book, "Target/1/2/3", &object(9).to_string(), None).is_err());
    }

    #[test]
    fn sixty_four_seats_are_remembered() {
        let mut book = full();
        for n in 100..=164 {
            book.seated(object(n), "Target");
        }
        // The oldest of the 65 is forgotten, the next one is not.
        assert!(resolve(&book, "Home/1/2/3", &object(100).to_string(), None).is_ok());
        assert!(resolve(&book, "Home/1/2/3", &object(101).to_string(), None).is_err());
        assert!(resolve(&book, "Home/1/2/3", &object(164).to_string(), None).is_err());
    }
}
