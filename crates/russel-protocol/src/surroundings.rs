//! Plain values a session hands out about where the avatar is and what
//! is around it: a place in a region, the avatars and objects the
//! simulator has told of, and a dialog a script sent. Nothing here talks
//! to the grid.

use crate::udp::messages::{Properties, Vector3};
use std::fmt;
use uuid::Uuid;

/// A region and coordinates inside it.
#[derive(Debug, Clone, PartialEq)]
pub struct Location {
    pub region: String,
    pub position: Vector3,
}

/// A coordinate to the centimetre, without trailing zeros.
pub fn coordinate(value: f32) -> String {
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [x, y, z] = self.position.map(coordinate);
        write!(f, "{}/{x}/{y}/{z}", self.region)
    }
}

/// How the avatar sits right now, as far as the bot can tell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sitting {
    /// On the prim the simulator named.
    Object(Uuid),
    /// Attached to something the simulator did not name.
    Unnamed,
    /// Not on an object, and the bot last sat it on the ground.
    Ground,
    Standing,
}

/// Whether two region names mean the same region: grids compare them
/// without regard to case.
pub fn same_region(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// An avatar in the region other than the bot's own, as the simulator has
/// told the bot of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub id: Uuid,
    /// East and north in the region, in metres.
    pub position: [f32; 2],
    /// Height in the region, in metres; `None` when the simulator does not
    /// tell it.
    pub height: Option<f32>,
    /// An RLV restriction hides who it is.
    pub hidden: bool,
}

impl Seen {
    /// How far it is from `from`, in metres; `None` without its height.
    pub fn distance(&self, from: Vector3) -> Option<f32> {
        let [x, y] = self.position;
        let z = self.height?;
        Some([x - from[0], y - from[1], z - from[2]].iter().map(|d| d * d).sum::<f32>().sqrt())
    }

    /// Whether it is known to be no more than `distance` metres from `from`.
    pub fn within(&self, from: Vector3, distance: f32) -> bool {
        self.distance(from).is_some_and(|d| d <= distance)
    }
}

/// A prim the simulator has described, as a `scan` sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct Sighting {
    pub object: Uuid,
    /// Region-local id, which is what the simulator is asked about it by.
    pub local_id: u32,
    /// How far it is from the avatar, in metres: its linkset's root for a
    /// child prim, the wearer for what an avatar wears.
    pub distance: f32,
    /// Where the distance is measured to, in the region.
    pub position: [f32; 3],
    /// Its `UpdateFlags`.
    pub flags: u32,
    /// An avatar wears it.
    pub attachment: bool,
    /// It is not the root of its linkset.
    pub child: bool,
    /// What it is directly a part of: its linkset's root for a child prim,
    /// the wearer for the root of what an avatar wears; nothing for a root
    /// prim in the world.
    pub parent: Option<Uuid>,
    /// What it is called and whose it is, once the simulator has said.
    pub properties: Option<Properties>,
}

/// A dialog as a simulator sent it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Received {
    pub object: Uuid,
    pub object_name: String,
    /// Empty for an object a group owns.
    pub first_name: String,
    /// The group's name for an object a group owns.
    pub last_name: String,
    pub owner_id: Option<Uuid>,
    pub text: String,
    pub channel: i32,
    pub buttons: Vec<String>,
}
