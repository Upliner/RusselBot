//! A placement: an auto-return location and a sit state, as the config
//! describes one, as `persist` takes one for its arguments and as
//! `status` shows what is held. What is held, and what the special words
//! of `persist` stand for, is the business of the handler that holds the
//! placement. No I/O happens here; the live session is seen through
//! `World`.

use crate::config::{Config, Place, Sit};
use russel_protocol::session::{Net, Session};
pub use russel_protocol::surroundings::{coordinate, Location, Sitting};
use russel_protocol::udp::messages::Vector3;
use std::fmt;
use uuid::Uuid;

/// What the bot does about sitting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SitState {
    /// Keep the avatar seated on this object.
    Object(Uuid),
    /// Sit it on the ground once it has arrived.
    Ground,
    /// Stand it up once, then leave it.
    Stand,
    /// Leave sitting and standing alone.
    Unchanged,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Placement {
    /// Missing only while the config names no position and no login has
    /// reported one.
    pub location: Option<Location>,
    pub sit: SitState,
}

/// The location argument of `persist`, still to be resolved.
#[derive(Debug, Clone, PartialEq)]
pub enum LocationArg {
    Cur,
    Cfg,
    Last,
    LastCmd,
    At(Location),
}

/// The sit state argument of `persist`, still to be resolved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SitArg {
    Cur,
    Cfg,
    Last,
    LastCmd,
    Is(SitState),
}

/// The avatar's surroundings while it is in a region and not on its way
/// out of it.
pub trait World {
    /// Where the avatar is.
    fn here(&self) -> Location;
    fn sitting(&self) -> Sitting;
    /// The current region's name, if `object` has been learned in it.
    fn region_of(&self, object: Uuid) -> Option<String>;
    /// The position the simulator last reported for the avatar: in the
    /// region while it stands, relative to its seat while it sits on an
    /// object. As told here, the avatar stands where it is.
    fn reported(&self) -> Option<Vector3> {
        Some(self.here().position)
    }
    /// Whether the simulator has said where the avatar's seat is, so that
    /// the position of a seated avatar is worked out from it.
    fn seat_placed(&self) -> bool {
        true
    }
    /// The name of the object the avatar sits on; empty until the
    /// simulator has told it.
    fn seat_name(&self) -> String {
        String::new()
    }
}

impl Placement {
    /// The placement the config describes: what the bot holds when it
    /// starts.
    pub fn of_config(config: &Config) -> Placement {
        let location = match &config.place {
            Place::Region { name, position } => Some(Location {
                region: name.clone(),
                position: *position,
            }),
            Place::Home | Place::Latest => None,
        };
        let sit = match config.sit {
            Some(Sit::Object(object)) => SitState::Object(object),
            Some(Sit::Ground) => SitState::Ground,
            None => SitState::Stand,
        };
        Placement { location, sit }
    }
}

impl fmt::Display for SitState {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            SitState::Object(object) => write!(f, "{object}"),
            SitState::Ground => f.write_str("ground"),
            SitState::Stand => f.write_str("stand"),
            SitState::Unchanged => f.write_str("unchanged"),
        }
    }
}

impl fmt::Display for Placement {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match &self.location {
            Some(location) => write!(f, "{location} {}", self.sit),
            None => write!(f, "unknown {}", self.sit),
        }
    }
}

/// Reads `<region>/<x>/<y>/<z>` or one of the special words.
pub fn parse_location(text: &str) -> Result<LocationArg, String> {
    let text = text.trim();
    match text.to_ascii_lowercase().as_str() {
        "cur" => return Ok(LocationArg::Cur),
        "cfg" => return Ok(LocationArg::Cfg),
        "last" => return Ok(LocationArg::Last),
        "last_cmd" => return Ok(LocationArg::LastCmd),
        _ => {}
    }
    let malformed = || format!("\"{text}\" is not a location: write <region>/<x>/<y>/<z>, or cur, cfg, last or last_cmd");
    let parts: Vec<&str> = text.split('/').collect();
    let [region, x, y, z] = parts[..] else {
        return Err(malformed());
    };
    let region = region.trim();
    let number = |part: &str| match part.trim().parse::<f32>() {
        Ok(value) if value.is_finite() && value >= 0.0 => Ok(value),
        _ => Err(malformed()),
    };
    if region.is_empty() {
        return Err(malformed());
    }
    Ok(LocationArg::At(Location {
        region: region.to_string(),
        position: [number(x)?, number(y)?, number(z)?],
    }))
}

/// Reads an object's UUID, `ground`, `stand`, `unchanged` or one of the
/// special words.
pub fn parse_sit_state(text: &str) -> Result<SitArg, String> {
    let text = text.trim();
    Ok(match text.to_ascii_lowercase().as_str() {
        "cur" => SitArg::Cur,
        "cfg" => SitArg::Cfg,
        "last" => SitArg::Last,
        "last_cmd" => SitArg::LastCmd,
        "ground" => SitArg::Is(SitState::Ground),
        "stand" => SitArg::Is(SitState::Stand),
        "unchanged" => SitArg::Is(SitState::Unchanged),
        _ => match Uuid::parse_str(text) {
            Ok(object) => SitArg::Is(SitState::Object(object)),
            Err(_) => {
                return Err(format!(
                    "\"{text}\" is not a sit state: write an object's UUID, ground, stand, unchanged, \
                     cur, cfg, last or last_cmd"
                ))
            }
        },
    })
}

/// The avatar's surroundings as `persist` sees them. Only to be asked
/// while the avatar is present.
impl<N: Net> World for Session<N> {
    fn here(&self) -> Location {
        Session::here(self)
    }

    fn sitting(&self) -> Sitting {
        Session::sitting(self)
    }

    fn region_of(&self, object: Uuid) -> Option<String> {
        Session::region_of(self, object)
    }

    fn reported(&self) -> Option<Vector3> {
        self.raw_position()
    }

    fn seat_placed(&self) -> bool {
        self.seat_frame_known()
    }

    fn seat_name(&self) -> String {
        Session::seat_name(self).unwrap_or_default().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(region: &str, x: f32, y: f32, z: f32) -> Location {
        Location {
            region: region.to_string(),
            position: [x, y, z],
        }
    }

    fn object(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    // ------------------------------------------------------------ parsing

    #[test]
    fn a_location_is_a_region_and_three_numbers() {
        let parsed = parse_location("Blue Lagoon/128/128.5/25").unwrap();
        assert_eq!(parsed, LocationArg::At(at("Blue Lagoon", 128.0, 128.5, 25.0)));
        let LocationArg::At(location) = parsed else { unreachable!() };
        assert_eq!(location.to_string(), "Blue Lagoon/128/128.5/25");
        assert_eq!(
            parse_location(" Target / 1 / 2 / 3 ").unwrap(),
            LocationArg::At(at("Target", 1.0, 2.0, 3.0))
        );
    }

    #[test]
    fn coordinates_are_printed_to_the_centimetre() {
        assert_eq!(at("Target", 128.499, 0.0, 25.126).to_string(), "Target/128.5/0/25.13");
        assert_eq!(at("Target", 100.0, 10.5, 0.004).to_string(), "Target/100/10.5/0");
    }

    #[test]
    fn malformed_locations_are_refused_with_the_form() {
        for bad in [
            "Target/128/128",
            "Target/north/128/25",
            "Target/128/128/-1",
            "Target/128/inf/25",
            "Target/128/nan/25",
            "/128/128/25",
            "  /128/128/25",
            "A/B/128/128/25",
            "Target",
            "",
        ] {
            let reason = parse_location(bad).unwrap_err();
            assert!(reason.contains("<region>/<x>/<y>/<z>"), "{bad}: {reason}");
            assert!(reason.contains(&format!("\"{bad}\"")) || bad.trim() != bad, "{bad}: {reason}");
        }
    }

    #[test]
    fn special_words_are_read_in_any_case() {
        assert_eq!(parse_location("CUR").unwrap(), LocationArg::Cur);
        assert_eq!(parse_location("cfg").unwrap(), LocationArg::Cfg);
        assert_eq!(parse_location("Last").unwrap(), LocationArg::Last);
        assert_eq!(parse_location("Last_Cmd").unwrap(), LocationArg::LastCmd);
        assert_eq!(parse_sit_state("cur").unwrap(), SitArg::Cur);
        assert_eq!(parse_sit_state("CFG").unwrap(), SitArg::Cfg);
        assert_eq!(parse_sit_state("last").unwrap(), SitArg::Last);
        assert_eq!(parse_sit_state("LAST_CMD").unwrap(), SitArg::LastCmd);
        assert_eq!(parse_sit_state("GROUND").unwrap(), SitArg::Is(SitState::Ground));
        assert_eq!(parse_sit_state("Stand").unwrap(), SitArg::Is(SitState::Stand));
        assert_eq!(parse_sit_state("unchanged").unwrap(), SitArg::Is(SitState::Unchanged));
    }

    #[test]
    fn a_sit_state_is_a_uuid_or_a_word() {
        let id = "11111111-2222-3333-4444-555555555555";
        assert_eq!(
            parse_sit_state(id).unwrap(),
            SitArg::Is(SitState::Object(Uuid::parse_str(id).unwrap()))
        );
        let reason = parse_sit_state("chair").unwrap_err();
        for word in ["\"chair\"", "UUID", "ground", "stand", "unchanged", "last_cmd"] {
            assert!(reason.contains(word), "{reason}");
        }
    }

    #[test]
    fn placements_print_as_the_command_takes_them() {
        let placement = Placement {
            location: Some(at("Target", 128.0, 128.0, 25.0)),
            sit: SitState::Object(object(1)),
        };
        assert_eq!(placement.to_string(), format!("Target/128/128/25 {}", object(1)));
        for (sit, word) in [
            (SitState::Ground, "ground"),
            (SitState::Stand, "stand"),
            (SitState::Unchanged, "unchanged"),
        ] {
            assert_eq!(Placement { location: None, sit }.to_string(), format!("unknown {word}"));
            assert_eq!(parse_sit_state(word).unwrap(), SitArg::Is(sit));
        }
    }
}
