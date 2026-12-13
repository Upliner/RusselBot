//! What the bot does with a command from the control socket: the chat-bar
//! parsing of `say`, the avatars commands name and their lookup on the
//! grid, the commands that move the avatar, the ones that use its
//! inventory, and the ones waiting for a lookup, for the inventory or for
//! the simulator to say how they ended.

use crate::avatars::{self, Seen};
use crate::config::DEFAULT_REQUESTTP_TIMEOUT;
use crate::control::{Aim, ImType, PermsRequest, Request, Response};
use crate::events::{self, MoveKind, SentBy};
use crate::friends::Friends;
use crate::handler::Standing;
use crate::perms::{self, Ask, Kind, Owner};
use crate::persist::Location;
use crate::profile::Profile;
use crate::reconciler::same_region;
use crate::rlv::{Check, Limits, Refusal, Restrictions, Sitting, Who};
use crate::rt::{self, Task};
use crate::scan::{self, Query, Sighting};
use russel_protocol::inventory::{self, Clothes, Entry, Failed, Item, ListArgs, Outcome, Ref, Removal, What};
use russel_protocol::names::Names;
use russel_protocol::session::{InventoryOffer, Look, Placement, Thing, Touch, ATTACH_LIMIT, DETACH_LIMIT, NOT_CONNECTED, TOUCH_WAIT};
use russel_protocol::udp::messages::Click;
use russel_protocol::udp::messages::{Vector3, MAX_TEXT};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use uuid::Uuid;

mod dialog;
mod group;
pub use group::GroupFiring;
mod pay;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use pay::{descriptions_blocked, TRANSACTION_GROUP_JOIN};

/// The answer to a `sleep` sent as a command.
pub const SLEEP_WHERE: &str = "`sleep` is a command of the startup script and of the action of a handler only; \
     sent as a command, it lets no time pass";

/// How long the grid has to answer a name lookup.
pub const LOOKUP_LIMIT: Duration = Duration::from_secs(10);

/// How long after its deadline an inventory job is given up on without an
/// answer from the worker, which keeps the deadline itself.
const JOB_GRACE: Duration = Duration::from_secs(3);

/// A teleport offer's message travels in a one-byte-length field.
const MAX_OFFER_TEXT: usize = 254;

/// The volumes of local chat, as the simulator numbers them.
pub const WHISPER: u8 = 0;
pub const SAY: u8 = 1;
pub const SHOUT: u8 = 2;

/// A `say` message after chat-bar parsing.
#[derive(Debug, PartialEq)]
pub struct Chat {
    pub channel: i32,
    /// 0 whisper, 1 say, 2 shout.
    pub chat_type: u8,
    pub text: String,
}

fn check_text(text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("there is no text to send".to_string());
    }
    if text.len() > MAX_TEXT {
        return Err(format!("the text is {} bytes long; the limit is {MAX_TEXT}", text.len()));
    }
    Ok(())
}

/// What the start of a `say` message names, read off one word.
#[derive(Debug, PartialEq)]
pub enum Prefix<'w> {
    /// `//`: the channel used last, with what follows the two slashes.
    Last(&'w str),
    /// A channel and a volume, with what is left of the word: all of it
    /// for a word that names neither, `/me` among them.
    On { channel: i32, volume: u8, rest: &'w str },
}

/// Reads the prefix off `word` the way a viewer's chat bar reads the
/// start of a message: `/N` names a channel, with what follows the
/// number left over; `//` the channel used last; `/shout` and `/whisper`,
/// alone or with a space after them, the volume.
pub fn chat_prefix(word: &str) -> Result<Prefix<'_>, String> {
    let on = |channel, volume, rest| Ok(Prefix::On { channel, volume, rest });
    // The volume word by itself, or with a space and more after it.
    let loud = |name: &str| match word.strip_prefix(name)? {
        "" => Some(""),
        rest => rest.strip_prefix(' '),
    };
    let digits = word
        .strip_prefix('/')
        .map_or(0, |rest| rest.bytes().take_while(u8::is_ascii_digit).count());
    if let Some(rest) = word.strip_prefix("//") {
        Ok(Prefix::Last(rest))
    } else if digits > 0 {
        let (number, rest) = word[1..].split_at(digits);
        let channel = number.parse().map_err(|_| format!("channel {number} is out of range"))?;
        on(channel, SAY, rest.trim_start())
    } else if let Some(rest) = loud("/shout") {
        on(0, SHOUT, rest)
    } else if let Some(rest) = loud("/whisper") {
        on(0, WHISPER, rest)
    } else {
        on(0, SAY, word)
    }
}

/// Reads the start of `message` the way a viewer's chat bar does: `/N` names
/// a channel, `//` the channel used last, `/shout ` and `/whisper ` the
/// volume. Everything else, `/me` included, is the text itself.
pub fn parse_chat(message: &str, last_channel: i32) -> Result<Chat, String> {
    let chat = |channel, chat_type, text: &str| Chat {
        channel,
        chat_type,
        text: text.to_string(),
    };
    let parsed = match chat_prefix(message)? {
        // A message that is a volume word and nothing else is the text
        // itself: the chat bar reads the word only with a space after it.
        Prefix::On { volume, .. } if volume != SAY && !message.contains(' ') => chat(0, SAY, message),
        Prefix::Last(rest) => chat(last_channel, SAY, rest),
        Prefix::On { channel, volume, rest } => chat(channel, volume, rest),
    };
    check_text(&parsed.text)?;
    Ok(parsed)
}

/// What a `sit` command names.
#[derive(Debug, PartialEq)]
pub enum SitTarget {
    Ground,
    Object(Uuid),
}

pub fn parse_sit(target: &str) -> Result<SitTarget, String> {
    let target = target.trim();
    if target.eq_ignore_ascii_case("ground") {
        return Ok(SitTarget::Ground);
    }
    match Uuid::parse_str(target) {
        Ok(object) => Ok(SitTarget::Object(object)),
        Err(_) => Err(format!("\"{target}\" is neither an object's UUID nor `ground`")),
    }
}

/// Where a `tp` command goes; what is `None` stays as it is.
#[derive(Debug, PartialEq)]
pub struct Destination {
    pub x: f32,
    pub y: f32,
    pub z: Option<f32>,
    pub region: Option<String>,
}

fn coordinate(text: &str, name: &str) -> Result<f32, String> {
    match text.parse::<f32>() {
        Ok(value) if value.is_finite() && value >= 0.0 => Ok(value),
        _ => Err(format!("`{name}` must be a number that is not negative, not \"{text}\"")),
    }
}

/// Reads `x y [z] [region words]`. A third argument that is a number is
/// the height; anything else starts the region's name.
pub fn parse_tp(args: &[String]) -> Result<Destination, String> {
    let [x, y, rest @ ..] = args else {
        return Err("`tp` needs at least x and y".to_string());
    };
    let (x, y) = (coordinate(x, "x")?, coordinate(y, "y")?);
    let is_number = |text: &String| text.parse::<f32>().is_ok_and(f32::is_finite);
    let (z, region) = match rest.split_first() {
        Some((first, words)) if is_number(first) => (Some(coordinate(first, "z")?), words),
        _ => (None, rest),
    };
    let region = region.join(" ").trim().to_string();
    Ok(Destination {
        x,
        y,
        z,
        region: (!region.is_empty()).then_some(region),
    })
}

/// Who an `im` command is for.
#[derive(Debug, PartialEq)]
pub enum Recipient {
    Id(Uuid),
    /// A full name in lower case, `first last`.
    Name(String),
}

/// Reads a recipient: a UUID, `First Last`, `first.last`, or a single word,
/// which stands for the last name `Resident`.
pub fn parse_recipient(given: &str) -> Result<Recipient, String> {
    let given = given.trim();
    if let Ok(id) = Uuid::parse_str(given) {
        return Ok(Recipient::Id(id));
    }
    russel_protocol::names::full_name(given)
        .map(Recipient::Name)
        .ok_or_else(|| format!("\"{given}\" is not an avatar name (`First Last`, `first.last` or one word) or a UUID"))
}

/// What to ask the grid's avatar search for. The search matches the start
/// of a name, and an avatar without a last name of its own is found by its
/// first name.
fn search_text(name: &str) -> &str {
    name.strip_suffix(" resident").unwrap_or(name)
}

/// The avatar among `avatars` whose full name is exactly `name` (lower
/// case), whatever the case of its letters.
pub fn exact_match<'a>(name: &str, avatars: &'a [(Uuid, String)]) -> Option<&'a (Uuid, String)> {
    avatars.iter().find(|(_, full)| full.to_lowercase() == name)
}

/// Who asks for something: the operator through the control socket, a
/// sender of RLV commands, or the bot itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Origin {
    Operator,
    /// The operator's one command that `rlv mode override` exempts from
    /// the restrictions.
    Exempt,
    /// A force command of this sender: an object the avatar owns, or the
    /// operator through `rlv cmd`.
    Rlv(Who),
    /// What the bot does by itself: accepting offers and requests,
    /// restoring attachments.
    Bot,
    /// A command the page of the web interface sent by itself, to keep a
    /// list up to date: the operator's, but never the exempt one, and
    /// with no line in the operator log.
    Page,
    /// A command of a handler: held to the restrictions as its standing
    /// says, as what the bot does by itself unless the handler said
    /// otherwise, and never the exempt one of an override. The handlers
    /// write its line in the operator log, with the handler's name.
    Handler(Standing),
}

/// A movement of the avatar that a command began: it has been handed to
/// the simulator connection, whatever comes of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Move {
    pub kind: MoveKind,
    /// Whose command it was.
    pub origin: Origin,
    /// Where a `tp` command goes, with the region and the height it
    /// resolved to.
    pub to: Option<Location>,
    /// What a `sit` command names; none for the ground.
    pub object: Option<Uuid>,
}

/// A line of chat that a `say`, `shout` or `whisper` command handed to
/// the simulator connection, as it went out.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub channel: i32,
    pub text: String,
    /// Whose command it was.
    pub origin: Origin,
}

/// A request that began to wait: the bot hands its event to the
/// handlers, and the operator log says that it waits once they have
/// acted, if it still does.
#[derive(Debug, Clone, PartialEq)]
pub struct Arrival {
    /// The number the request waits under.
    pub number: u64,
    /// The `request` event of it.
    pub event: events::Event,
    /// What the operator log says became of it, if it stays: that it
    /// waits, and why where there is a reason.
    words: String,
}

/// How the operator log marks the operator's commands.
const CONTROL: &str = "control";

impl Origin {
    /// How the operator log marks a command of this origin.
    fn tag(self) -> &'static str {
        match self {
            Origin::Operator | Origin::Exempt | Origin::Page => CONTROL,
            Origin::Rlv(_) => "rlv",
            Origin::Bot => "bot",
            Origin::Handler(_) => "handler",
        }
    }

    /// Who the `by` of a `sent` or a `moved` event says this is.
    pub fn sent_by(self) -> SentBy {
        match self {
            Origin::Operator | Origin::Exempt | Origin::Page => SentBy::Operator,
            Origin::Rlv(_) => SentBy::Rlv,
            Origin::Bot => SentBy::Bot,
            Origin::Handler(_) => SentBy::Handler,
        }
    }

    /// Whether this is a command of the operator's own.
    fn is_operator(self) -> bool {
        matches!(self, Origin::Operator | Origin::Exempt | Origin::Page)
    }

    /// Whether what this origin asks for stays out of the operator log.
    pub fn quiet(self) -> bool {
        matches!(self, Origin::Page | Origin::Handler(_))
    }

    /// The restrictions that are in force for what this origin does: none
    /// for the exempt command, for a sender of RLV commands all but its
    /// own, and for a handler what the standing of its command says.
    pub fn limits(self, kept: Option<&Restrictions>) -> Limits<'_> {
        match self {
            // The bot carries a command of the operator's run out as the
            // operator's, and these are those it would be held to.
            Origin::Exempt | Origin::Handler(Standing::Exempt | Standing::Operator { exempt: true, .. }) => Limits::none(),
            Origin::Handler(Standing::Operator { exempt: false, .. }) => Limits::new(kept, None),
            Origin::Rlv(who) | Origin::Handler(Standing::ExemptFrom(who)) => Limits::new(kept, Some(who)),
            Origin::Operator | Origin::Bot | Origin::Page | Origin::Handler(Standing::Held) => Limits::new(kept, None),
        }
    }

    /// A refusal as this origin is told it: the operator with the way
    /// past it.
    fn refused(self, refusal: Refusal) -> String {
        match self.is_operator() {
            true => refusal.answer(),
            false => refusal.short(),
        }
    }
}

/// How far it is from one place in a region to another, in metres.
fn distance(from: Vector3, to: Vector3) -> f32 {
    [0, 1, 2].map(|i| (to[i] - from[i]).powi(2)).iter().sum::<f32>().sqrt()
}

/// The part of a session the commands use. Everything that sends refuses
/// while the avatar is not in a region.
pub trait Grid {
    fn say(&mut self, channel: i32, chat_type: u8, text: &str, now: Instant) -> Result<(), String>;
    fn instant_message(&mut self, to: Uuid, text: &str, now: Instant) -> Result<(), String>;
    /// Sends an instant message as an automatic response, as a viewer in
    /// Do Not Disturb mode does.
    fn autoresponse(&mut self, to: Uuid, text: &str, now: Instant) -> Result<(), String>;
    fn find_avatar(&mut self, query: Uuid, name: &str, now: Instant) -> Result<(), String>;
    fn stand(&mut self, now: Instant) -> Result<(), String>;
    fn sit_ground(&mut self, now: Instant) -> Result<(), String>;
    /// Ends in the session's `Seated` or `SitFailed`.
    fn sit(&mut self, object: Uuid, now: Instant) -> Result<(), String>;
    /// Ends in `RegionEntered`, `TeleportArrived` or `TeleportFailed`.
    fn teleport(&mut self, region: &str, position: Vector3, now: Instant) -> Result<(), String>;
    /// Teleports to `position` in the region with this handle, without
    /// looking anything up. Ends as `teleport` does.
    fn teleport_to(&mut self, handle: u64, position: Vector3, now: Instant) -> Result<(), String>;
    /// The region the avatar is in.
    fn region(&self) -> Option<String>;
    /// Where the simulator last said the avatar is.
    fn position(&self) -> Option<Vector3>;
    fn request_teleport(&mut self, to: Uuid, message: &str, now: Instant) -> Result<(), String>;
    fn offer_teleport(&mut self, to: Uuid, message: &str, now: Instant) -> Result<(), String>;
    /// Ends like `teleport`.
    fn accept_teleport(&mut self, lure: Uuid, now: Instant) -> Result<(), String>;
    /// Asks for a teleport to where the landmark with this asset points.
    /// Ends like `teleport`.
    fn teleport_landmark(&mut self, asset: Uuid, now: Instant) -> Result<(), String>;
    /// Clicks `object` where `click` says.
    fn touch(&mut self, object: Uuid, click: Click, now: Instant) -> Result<Touch, String>;
    /// Hands the inventory worker a job, to be answered through
    /// `Commands::inventory_answer` with the same `id`. Refuses where the
    /// simulator has no inventory service.
    fn inventory(&mut self, id: u64, deadline: Instant, what: What) -> Result<(), String>;
    /// Whether the grid makes the avatar's appearance from its Current
    /// Outfit folder, which is what clothing needs.
    fn outfit_service(&self) -> bool;
    /// Whether the avatar is in a region whose simulator has said which
    /// services it offers.
    fn ready(&self) -> bool;
    /// The inventory items attached to the avatar now, and their points.
    fn attached(&self) -> Vec<(Uuid, u8)>;
    /// The inventory item of the attachment on the avatar whose root prim
    /// is `object`.
    fn attached_item(&self, object: Uuid) -> Option<Uuid>;
    /// Ends in the session's `Attached` or `AttachFailed`. `point` 0
    /// leaves the choice to the simulator.
    fn attach(&mut self, item: &Item, point: u8, now: Instant) -> Result<(), String>;
    /// Ends in the session's `Detached` or `DetachFailed`.
    fn detach(&mut self, item: Uuid, now: Instant) -> Result<(), String>;
    fn animate(&mut self, animation: Uuid, start: bool, now: Instant) -> Result<(), String>;
    fn play_sound(&mut self, sound: Uuid, now: Instant) -> Result<(), String>;
    /// Asks the simulator who owns `object`, to be answered through
    /// `Commands::object_owner`.
    fn object_owner(&mut self, object: Uuid, now: Instant) -> Result<(), String>;
    /// Grants the script `item` in `object` the permissions it asked for.
    fn grant_permissions(&mut self, object: Uuid, item: Uuid, permissions: i32, now: Instant) -> Result<(), String>;
    /// Answers the dialog `object` showed on `channel` with the button at
    /// `index` and its `label`, or with `label` as a text box's text.
    fn answer_dialog(&mut self, object: Uuid, channel: i32, index: i32, label: &str, now: Instant) -> Result<(), String>;
    /// Accepts the inventory offer `transaction` of `to`, an avatar or the
    /// owner of the giving object, and has the item filed in `folder`.
    fn accept_inventory(&mut self, to: Uuid, from_object: bool, transaction: Uuid, folder: Uuid, now: Instant) -> Result<(), String>;
    /// Turns the inventory offer `transaction` of `to` down, with `trash`,
    /// the Trash folder, as the place for what was offered.
    fn decline_inventory(&mut self, to: Uuid, from_object: bool, transaction: Uuid, trash: Uuid, now: Instant) -> Result<(), String>;
    /// Moves the inventory item `id`, or the folder `id`, to `trash`, the
    /// Trash folder, as a viewer does with what its user declined. The
    /// simulator does not answer.
    fn trash(&mut self, id: Uuid, is_folder: bool, trash: Uuid, now: Instant) -> Result<(), String>;
    /// Tells the avatar `to` that its teleport offer `lure` is declined.
    fn decline_teleport(&mut self, to: Uuid, lure: Uuid, now: Instant) -> Result<(), String>;
    /// Accepts or declines the friendship offer `transaction` of the
    /// avatar `from`; accepting names `folder`, the folder for calling
    /// cards, and makes `from` a friend.
    fn answer_friendship(&mut self, from: Uuid, transaction: Uuid, folder: Uuid, accept: bool, now: Instant) -> Result<(), String>;
    /// Offers the avatar `to` friendship, naming `folder`, the folder for
    /// calling cards.
    fn offer_friendship(&mut self, to: Uuid, folder: Uuid, text: &str, now: Instant) -> Result<(), String>;
    /// Offers the avatar `to` the inventory item `item`, as a viewer does
    /// when an item is dropped on an avatar. The simulator answers
    /// nothing; the recipient's answer comes much later, if at all.
    fn give_item(&mut self, to: Uuid, item: &Item, now: Instant) -> Result<(), String>;
    /// Asks the grid for the name of `experience`, to be answered through
    /// `Commands::experience_named`. Refuses where the simulator has no
    /// service for that.
    fn ask_experience(&mut self, experience: Uuid) -> Result<(), String>;
    /// The RLV restrictions that are in force: none while RLV is off.
    fn restrictions(&self) -> Option<&Restrictions>;
    /// Whether, and on what, the avatar sits, as far as is known.
    fn sitting(&self) -> Sitting;
    /// What `object` is, which prims belong to it and how far it is, as
    /// far as the simulator has described it.
    fn thing(&self, object: Uuid) -> Thing;
    /// The prims of the attachment on the avatar made from `item`.
    fn attachment_prims(&self, item: Uuid) -> Vec<Uuid>;
    /// Each of these prims with its region-local id and its name, as far
    /// as the simulator has described it and said its name.
    fn prim_names(&self, prims: &[Uuid]) -> Vec<(Uuid, Option<u32>, Option<String>)>;
    /// Looks for an object the simulator has not described, with the
    /// object scan. A wait ends in the session's `Described` or
    /// `NotDescribed`.
    fn look_for(&mut self, object: Uuid, now: Instant) -> Result<Look, String>;
    /// Why `object` cannot be touched when the scan did not turn it up.
    fn unknown_object(&self, object: Uuid) -> String;
    /// Makes ready for a `scan` command that reaches `distance` metres,
    /// or as far as the object scan does: starts that scan, and widens it
    /// when the distance is more. Returns how far the command reaches.
    fn reach(&mut self, distance: Option<f32>, now: Instant) -> Result<f32, String>;
    /// The prims the simulator has described, with their distance.
    fn sightings(&self) -> Vec<Sighting>;
    /// Asks the simulator what the objects with these region-local ids
    /// are called and whose they are, as far as it has not said and was
    /// not asked a moment ago.
    fn ask_properties(&mut self, local_ids: &[u32], now: Instant);
    /// When the objects around the avatar count as all described.
    fn settled_at(&self) -> Instant;
    /// Whether the avatar is in a region and not on its way out of it.
    fn present(&self) -> Result<(), String>;
    /// The bot's own avatar.
    fn own_id(&self) -> Uuid;
    /// The other avatars in the region, as far as the simulator has told.
    fn avatars(&self) -> Vec<Seen>;
    /// Whether the simulator has said who is in the region since the
    /// avatar entered it.
    fn avatars_known(&self) -> bool;
    /// The avatar's friends and who of them is online.
    fn friends(&self) -> &Friends;
    /// Asks the grid for the profile of `avatar`; the answer comes as
    /// `Commands::profile_received` or `profile_failed`.
    fn ask_profile(&mut self, avatar: Uuid, now: Instant) -> Result<(), String>;
    /// Pays `dest`, an avatar or an object, with the transaction type
    /// `kind`; the grid's answer comes as `Commands::money_report`.
    fn pay(&mut self, dest: Uuid, amount: i32, kind: i32, description: &str, now: Instant) -> Result<(), String>;
    /// Asks what `object` offers to be paid; the answer comes as
    /// `Commands::pay_price`.
    fn request_pay_price(&mut self, object: Uuid, now: Instant) -> Result<(), String>;
    /// The root prim of `object`'s linkset, and whether the object or its
    /// root takes money; `None` for an object the simulator has not
    /// described.
    fn money_target(&self, object: Uuid) -> Option<(Uuid, bool)>;
    /// Makes `group` the active group, nil for none; the grid's answer
    /// comes as `Commands::active_group`.
    fn activate_group(&mut self, group: Uuid, now: Instant) -> Result<(), String>;
    /// Invites `avatar` into `group`, into its role Everyone.
    fn invite_to_group(&mut self, group: Uuid, avatar: Uuid, now: Instant) -> Result<(), String>;
    /// Asks for `group`'s profile; the answer comes as
    /// `Commands::group_profile`.
    fn ask_group_profile(&mut self, group: Uuid, now: Instant) -> Result<(), String>;
    /// Searches the grid's directory for the groups whose name holds
    /// `text`; each message of the answer comes as `Bot::groups_found`
    /// with the same `query`.
    fn find_group(&mut self, query: Uuid, text: &str, now: Instant) -> Result<(), String>;
    /// Asks to join `group`; the answer comes as `Commands::joined`.
    fn join_group(&mut self, group: Uuid, now: Instant) -> Result<(), String>;
    /// Asks to leave `group`; the answer comes as `Commands::left`.
    fn leave_group(&mut self, group: Uuid, now: Instant) -> Result<(), String>;
    /// Asks for the avatar's groups; the list comes as
    /// `Commands::groups_listed`.
    fn ask_groups(&mut self, now: Instant) -> Result<(), String>;
    /// Accepts or declines the invitation `id` into `group`.
    fn answer_invitation(&mut self, group: Uuid, id: Uuid, accept: bool, now: Instant) -> Result<(), String>;
    /// Asks to enter `group`'s chat session; the answer comes as
    /// `Commands::group_session`.
    fn start_group_session(&mut self, group: Uuid, now: Instant) -> Result<(), String>;
    /// Says `text` in `group`'s chat session.
    fn group_chat(&mut self, group: Uuid, text: &str, now: Instant) -> Result<(), String>;
    /// Takes up `group`'s chat session, where the grid has a service for
    /// that; whether it has.
    fn take_up_session(&mut self, group: Uuid) -> bool;
}

/// The prims `query` reaches within `distance` metres, as the simulator
/// has described them, with the properties of those it has not named
/// asked for: what a `scan` lists, and what a lookup of the objects
/// nearby a handler makes holds. Gives them, and how many are without
/// properties.
pub fn reach_objects<G: Grid + ?Sized>(grid: &mut G, query: &Query, distance: f32, now: Instant) -> (Vec<Sighting>, usize) {
    let reachable: Vec<Sighting> = grid.sightings().into_iter().filter(|s| query.reachable(s, distance)).collect();
    let unnamed: Vec<u32> = reachable.iter().filter(|s| s.properties.is_none()).map(|s| s.local_id).collect();
    grid.ask_properties(&unnamed, now);
    (reachable, unnamed.len())
}

/// What an object scan asked for, which its task and its looks share.
struct ObjectScan {
    query: Query,
    /// How far it lists, in metres.
    distance: f32,
    /// The vision limit it was cut to, when it was.
    cut: Option<f32>,
    /// Its arguments, for the operator log.
    args: String,
    /// When it is answered with what is known.
    deadline: Instant,
}

/// How the wait of a command that looks at what the bot is told bit by
/// bit (`scan`, `scan avatars`, `friends`, `profile`) ended.
enum Turn<T = ()> {
    /// It is the command's turn to look, with what its entry held.
    Look(T),
    /// The command is over, for this reason: the avatar left the region,
    /// the session was lost, the grid has no profile.
    Ended(String),
}

/// Puts a wait for the next turn into `table`, and gives it.
fn next_turn<T>(table: &mut Vec<rt::Sender<Turn<T>>>) -> rt::Receiver<Turn<T>> {
    let (end, wait) = rt::oneshot();
    table.push(end);
    wait
}

/// A `profile` that waits as a task for its next turn to look: its
/// avatar, the profile the grid sent for it meanwhile, and the sender of
/// its wait.
struct ProfileWait {
    id: Uuid,
    profile: Option<Profile>,
    end: rt::Sender<Turn<Option<Profile>>>,
}

/// How long a `scan` waits for the simulator before it lists what it knows.
pub const SCAN_LIMIT: Duration = Duration::from_secs(30);
/// How often the waiting scans are looked at.
pub const SCAN_POLL: Duration = Duration::from_millis(250);
/// The most owners' names kept from one scan to the next.
const MAX_OWNER_NAMES: usize = 10_000;

/// An `addfriend` whose avatar is known, while the grid is being asked
/// for the Calling Cards folder its offer names.
struct FriendOffer {
    to: Uuid,
    /// The avatar's name, as far as known.
    name: String,
    text: String,
    folder: rt::Receiver<JobAnswer>,
}

/// What a friendship offer says when the command gives no message.
const FRIEND_TEXT: &str = "Will you be my friend?";

/// What a request still needs to be known before it begins to wait.
#[derive(Debug, PartialEq)]
enum Needs {
    /// Who owns this object.
    Owner(Uuid),
    /// The name of this avatar.
    Name(Uuid),
    /// The name of this experience.
    Experience(Uuid),
}

/// A request that waits for the grid to say who or what is behind it.
struct Undecided {
    request: perms::Request,
    /// What is still asked; decided when nothing is.
    needs: Vec<Needs>,
    /// When it is decided with what is known.
    deadline: Instant,
}

fn parse_kind(kind: &str) -> Result<Kind, String> {
    Kind::parse(kind).ok_or_else(|| format!("`{kind}` is no kind of request; the kinds are {}", perms::KINDS))
}

/// What a command asked the inventory, for the words of its refusal
/// when the job came to nothing.
#[derive(Debug, Clone, PartialEq)]
enum Asked {
    Listing,
    /// The names of what is on this attachment point.
    Point(u8),
    /// A change of the outfit.
    Outfit,
    /// The lookup of an item, as the command named it.
    Item(String),
}

impl Asked {
    /// What to tell whoever gave the command when the job came to nothing.
    fn failure(&self, failed: Failed) -> String {
        let limit = inventory::LIMIT.as_secs();
        match (failed, self) {
            (Failed::Reason(reason), _) => reason,
            (Failed::TimedOut, Asked::Listing) => {
                format!("the listing took longer than {limit} s; name a folder to list less of the inventory")
            }
            (Failed::TimedOut, Asked::Point(point)) => format!(
                "the grid did not say within {limit} s what is attached to {}",
                inventory::point_name(*point)
            ),
            (Failed::TimedOut, Asked::Outfit) => {
                format!("the grid did not answer within {limit} s; the avatar's outfit may or may not have changed")
            }
            (Failed::TimedOut, Asked::Item(given)) => {
                format!("the grid did not answer the lookup of \"{given}\" within {limit} s")
            }
        }
    }
}

/// How the wait of a command for an inventory job ended.
enum JobAnswer {
    /// The worker's answer.
    Answered(Result<Outcome, Failed>),
    /// The worker did not answer by the deadline, and `JOB_GRACE` after.
    GivenUp,
    /// The job was dropped, for this reason: the avatar changed
    /// simulator, or the session was lost.
    Dropped(String),
}

/// Whose wait for an inventory job it is. Where several end in one call,
/// those of one kind end before those of the next, in this order.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Whose {
    /// A command that asks the inventory: `inventory`, `attach`, `wear`,
    /// `detach`, `anim`, `sound` and `tplm`.
    Command,
    /// An `accept` or a `decline` of a request whose answer names a
    /// folder: an inventory offer that is being accepted (the folder for
    /// what is offered) or declined (the Trash), a friendship offer that
    /// is being accepted (Calling Cards).
    Request,
    /// `addfriend`, for the Calling Cards folder its offer names.
    Friendship,
}

/// A task waiting for an inventory job, by the job's id: a command that
/// asks the inventory, an `accept` or a `decline` for the folder its
/// answer names, or an `addfriend` for its Calling Cards folder.
struct InventoryWait {
    /// When the worker, which keeps this deadline itself, is given up on:
    /// the command's own, `LIMIT` after it was given, whatever jobs it
    /// takes.
    deadline: Instant,
    whose: Whose,
    end: rt::Sender<JobAnswer>,
}

/// An `attach` or `wear` waiting as a task to see its object on the
/// avatar.
struct AttachWait {
    item: Item,
    /// What the simulator said meanwhile, which may be why not.
    alert: Option<String>,
    end: rt::Sender<Shown>,
}

/// How the wait of an `attach` or a `wear` for its object ended.
enum Shown {
    /// The simulator shows it, on this point.
    On(u8),
    /// The simulator did not within `ATTACH_LIMIT`; what it said
    /// meanwhile.
    NotInTime(Option<String>),
    /// A newer attach of the same item was sent.
    Superseded,
    /// The session is gone.
    Lost,
}

/// How far `wear` got with the item it found.
enum Wearing {
    /// An object, being attached.
    Object(rt::Receiver<Shown>),
    /// Clothing or a body part, put on by the worker.
    Outfit(rt::Receiver<JobAnswer>),
}

/// A `detach` waiting as a task to see its objects gone from the avatar.
struct Detaching {
    /// Whose command it is, for the line of each object that goes.
    origin: Origin,
    waiting: Vec<Item>,
    gone: Vec<Item>,
    /// Those the simulator did not take off in time.
    stuck: Vec<Item>,
    end: rt::Sender<Gone>,
}

/// How the wait of a `detach` for its objects ended.
enum Gone {
    /// Nothing is left to wait for: what went, and what the simulator did
    /// not take off in time, each in the order it happened.
    Settled { gone: Vec<Item>, stuck: Vec<Item> },
    /// The session is gone.
    Lost,
}

/// How far `detach` of an item got with the item it found.
enum Removing {
    /// An object, being detached.
    Object(rt::Receiver<Gone>),
    /// Clothing, taken off by the worker.
    Outfit(rt::Receiver<JobAnswer>),
}

/// An instant message that went out, for the message log.
#[derive(Debug, Clone, PartialEq)]
pub struct SentIm {
    pub to: Uuid,
    /// `First Last`; empty when the recipient was given by UUID.
    pub name: String,
    pub text: String,
    /// It went out as an automatic response.
    pub auto: bool,
    /// Whose command sent it.
    pub by: SentBy,
}

/// A command that waits as a task for the search for its avatar's name.
struct NameWait {
    query: Uuid,
    /// The full name in lower case.
    name: String,
    /// When the command gives up on the search.
    deadline: Instant,
    end: rt::Sender<NameEnd>,
}

/// How far a command got.
enum Done {
    /// Carried out; this is the answer's text.
    Answer(Option<String>),
    /// The answer comes later: the reply has been put aside.
    Parked,
}

/// How long the simulator of a region the avatar has entered is given to
/// show what is attached before the Current Outfit folder is compared with
/// it. Second Life has shown everything within four seconds.
pub const RESTORE_DELAY: Duration = Duration::from_secs(20);
/// How soon to look again when the avatar is between regions at that time.
const RESTORE_RETRY: Duration = Duration::from_secs(1);
/// The most attaches remembered as given up on.
const MAX_GAVE_UP: usize = 64;

/// How far the reading of the Current Outfit folder has got since the
/// login.
#[derive(Debug, Clone, PartialEq)]
enum OutfitRead {
    /// No region has been entered yet.
    Idle,
    /// Read the folder at this time, once the simulator is ready.
    Due(Instant),
    /// The folder is being read, by the job with this id.
    Reading(u64),
    /// The objects the folder lists, in its order.
    Listed(Vec<Item>),
    /// The folder says nothing in this login: switched off, not kept on
    /// this grid, or not read.
    Unlisted,
}

/// How far the comparison of the folder with the avatar has got since
/// the login.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Compare {
    /// No region has been entered yet.
    Idle,
    /// Compare at this time, once the folder is known.
    Due(Instant),
    /// Compared; nothing more until the next login.
    Compared,
}

/// The avatar wears what it is going to wear after the login: what
/// `attachments_restored` tells.
#[derive(Debug, Clone, PartialEq)]
pub struct OutfitComplete {
    /// The items the folder lists that are not on the avatar, in its order.
    pub missing: Vec<Uuid>,
    /// Whether the folder was compared with the avatar at all.
    pub compared: bool,
}

/// Carries out commands. Lives as long as the bot, across sessions.
///
/// A command that waits is a task of the runtime (`tasks`); no command
/// waits by hand. What waits and is no command keeps a row in a table of
/// its own until what it waits for comes: the requests that wait to know
/// who is behind them (`undecided`), the invitations among them, and the
/// fee of a group, which outlives the command that paid it. A request
/// that is not decided yet stays a row by design: nobody waits for an
/// answer, and it waits for several things at once, which a task cannot.
/// The entry points that end a wait drive the tasks.
pub struct Commands {
    /// The channel `//` stands for.
    last_channel: i32,
    /// Resolved names: lower-case full name to id and the name as the grid
    /// spells it.
    known: HashMap<String, (Uuid, String)>,
    /// The commands waiting as tasks for the search for a name, in the
    /// order they were given.
    lookups: Vec<NameWait>,
    /// The searches for a name started for the handlers' lookups (`find`):
    /// the query, the full name in lower case and when it was started. A
    /// command for the same name joins one while it may still be answered.
    searching: Vec<(Uuid, String, Instant)>,
    queries: u128,
    /// The instant messages the tasks sent, for `handle_through` and
    /// `avatars_found` to hand on.
    sent: Vec<SentIm>,
    /// How long an asked avatar's teleport offer is accepted unprompted.
    offer_timeout: Duration,
    /// The avatars asked for a teleport, when, and whether the command
    /// that asked was exempt from the RLV restrictions.
    asked: HashMap<Uuid, (Instant, bool)>,
    /// The avatars the bot has exchanged instant messages with in this
    /// session: a message to one of them starts no conversation.
    talking: HashSet<Uuid>,
    /// The requests that wait, and can be accepted on command.
    requests: perms::Waiting,
    /// The requests that began to wait since `take_arrivals` was last
    /// asked, in their order.
    arrivals: Vec<Arrival>,
    /// The numbers of the requests that wait again since `take_put_back`
    /// was last asked, as the `accept` of a handler could not be carried
    /// out after all.
    put_back: Vec<u64>,
    /// Requests that do not begin to wait before the grid has said who
    /// is behind them: rows, as they are no commands.
    undecided: Vec<Undecided>,
    /// Avatars whose names `undecided` requests wait for, not asked yet.
    wanted_names: Vec<Uuid>,
    /// The `sit` command waiting for the simulator's verdict, and whose
    /// it is.
    sit_slot: rt::Slot<SitEnd, Origin>,
    /// The `tp`, `tplm` or `accept tp` command, or the teleport of RLV,
    /// waiting for the teleport to end, and whose it is.
    teleport: rt::Slot<TeleportEnd, Origin>,
    /// `sit` commands waiting for their object to be looked for.
    sit_looks: Vec<(Uuid, rt::Sender<Looked>)>,
    /// The commands that wait as tasks of the runtime: `tp` and `sit`,
    /// and what waits for the end of a teleport; the commands that name
    /// an avatar, `im`, `requesttp`, `sendtp`, `addfriend`, `profile` and
    /// `group invite`, which wait for it in `lookups`, and `addfriend` for
    /// its folder in `jobs` too; the commands that ask the inventory,
    /// `inventory`, `attach`, `wear`, `detach`, `anim`, `sound` and
    /// `tplm`, which wait for their jobs in `jobs`, `attach` and `wear` of
    /// an object for it to show in `attaching`, `detach` for its objects
    /// to go in `detaching`, and `tplm` for its teleport in `teleport`;
    /// the commands that look at what the bot is told bit by bit,
    /// `scan`, `scan avatars`, `friends` and `profile`, which wait for
    /// their turns in `scanning`, `avatar_scans`, `friend_lists` and
    /// `profiles`; `touch`, which waits for its object to be described in
    /// `looking` and for the touch the simulator connection holds in
    /// `touches`; `pay`, `prices` and `payees`, which wait in the
    /// places of `money`; the `group` commands and `accept group`,
    /// which wait in the tables of `group` for the grid to list the
    /// avatar's groups, to name the active group, to answer for a
    /// profile, to name a founder, to bear out a join or a leave and to
    /// let the avatar into a chat session; and `accept` and `decline` of
    /// the other kinds, which wait for the folder their answer names in
    /// `jobs`, and `accept tp` for its teleport in `teleport`.
    tasks: Vec<Task>,
    mailbox: rt::Mailbox<ForCommands>,
    /// The tasks are being driven: a call that would drive them in the
    /// middle of that leaves them to the drive under way.
    driving: bool,
    /// The `touch` commands that wait as tasks for the touch the
    /// simulator connection holds until it knows their object, in the
    /// order they began to wait.
    touches: Vec<(Uuid, rt::Sender<TouchEnd>)>,
    /// The `touch` commands that wait as tasks for their object to be
    /// described before the restrictions decide them, likewise.
    looking: Vec<(Uuid, rt::Sender<Looked>)>,
    /// The `touch` commands that wait as tasks for an object item of the
    /// inventory to be attached, each until its deadline, likewise.
    attach_waits: Vec<TouchItemWait>,
    /// The object scans, the `scan avatars` and the `friends` that wait
    /// as tasks for their next turn to look, each table in the order its
    /// commands began to wait.
    scanning: Vec<rt::Sender<Turn>>,
    avatar_scans: Vec<rt::Sender<Turn>>,
    friend_lists: Vec<rt::Sender<Turn>>,
    /// The `profile` commands that wait so, with their avatars and the
    /// profiles that have come for them.
    profiles: Vec<ProfileWait>,
    /// When the commands that wait for a turn next look.
    scan_poll: Option<Instant>,
    /// The names of the avatars the listings name: owners of scanned
    /// objects, avatars in the region, friends, profiles. `None` for one
    /// the name service did not name. Kept from listing to listing when
    /// known.
    owners: HashMap<Uuid, Option<Names>>,
    /// The avatars whose names the name service has been or will be asked.
    owner_lookups: HashSet<Uuid>,
    /// Whose command is being carried out.
    origin: Origin,
    /// The movements the commands began since `take_moves` was last
    /// asked, in their order.
    moves: Vec<Move>,
    /// The lines of chat `say`, `shout` and `whisper` commands handed to
    /// the simulator since `take_said` was last asked, in their order.
    said: Vec<Said>,
    /// The tasks waiting for an inventory job, whoever they are (see
    /// `Whose`), by the job's id, which is also the order they asked in.
    jobs: BTreeMap<u64, InventoryWait>,
    job_ids: u64,
    /// Changes to the Current Outfit folder that follow an attach or a
    /// detach and that nobody waits for: what each is, by job id.
    notes: HashMap<u64, String>,
    /// The `attach` and `wear` commands waiting for their object to show.
    attaching: Vec<AttachWait>,
    detaching: Vec<Detaching>,
    /// The config option `restore_attachments`.
    restore_on: bool,
    outfit: OutfitRead,
    compare: Compare,
    /// The outfit was found complete in this login, and is not again.
    outfit_told: bool,
    /// That, for the bot to fire, until it takes it.
    outfit_complete: Option<OutfitComplete>,
    /// Objects the simulator was asked to attach because the Current
    /// Outfit folder lists them, and has not shown yet. Nobody waits.
    restoring: Vec<Item>,
    /// Items whose `attach` was answered as not carried out in this
    /// session: one that arrives after all still gets its link.
    gave_up: Vec<Item>,
    /// Payments: the settings, the limit, the balance, and the places
    /// where the `pay`, `prices` and `payees` commands wait.
    money: pay::Money,
    /// The avatar's groups and what waits for the grid about them.
    group: group::GroupState,
    /// The dialogs scripts have shown the avatar.
    dialogs: crate::dialogs::Dialogs,
    /// The lines `tell` wrote.
    #[cfg(any(test, feature = "testing"))]
    told: Vec<String>,
}

impl Default for Commands {
    fn default() -> Commands {
        Commands::new(DEFAULT_REQUESTTP_TIMEOUT)
    }
}

#[cfg(any(test, feature = "testing"))]
thread_local! {
    /// The refusals written to the operator log by this thread's tests.
    static REFUSALS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The refusals logged since this was last asked, on this thread.
#[cfg(any(test, feature = "testing"))]
pub fn take_refusals() -> Vec<String> {
    REFUSALS.with(|lines| std::mem::take(&mut *lines.borrow_mut()))
}

#[cfg(any(test, feature = "testing"))]
thread_local! {
    /// The lines written to the operator log by this thread's tests: the
    /// bot's own doing and what its handlers wrote, in the order they
    /// were written.
    static LOG: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The lines of the bot's own doing and of its handlers that were
/// written to the operator log since this was last asked, on this
/// thread, in the order they were written.
#[cfg(any(test, feature = "testing"))]
pub fn take_log() -> Vec<String> {
    LOG.with(|lines| std::mem::take(&mut *lines.borrow_mut()))
}

/// Takes down a line that went to the operator log, for `take_log`.
#[cfg(any(test, feature = "testing"))]
pub(crate) fn logged(line: &str) {
    LOG.with(|lines| lines.borrow_mut().push(line.to_string()));
}

/// Writes to the operator log that a command was refused, and why.
pub(crate) fn log_refusal(tag: &str, what: &str, reason: &str) {
    crate::info!("{tag}: {what} refused: {reason}");
    #[cfg(any(test, feature = "testing"))]
    REFUSALS.with(|lines| lines.borrow_mut().push(format!("{tag}: {what} refused: {reason}")));
}

fn refuse(tag: &str, what: &str, reply: &Sender<Response>, reason: String) {
    log_refusal(tag, what, &reason);
    // The client may have gone away; the command is settled either way.
    let _ = reply.send(Response::Error(reason));
}

/// `refuse` for a command of `origin`: one that is quiet is answered and
/// not logged.
pub(crate) fn refuse_from(origin: Origin, what: &str, reply: &Sender<Response>, reason: String) {
    match origin.quiet() {
        true => {
            let _ = reply.send(Response::Error(reason));
        }
        false => refuse(origin.tag(), what, reply, reason),
    }
}

pub(crate) fn whom(id: Uuid, name: &str) -> String {
    if name.is_empty() {
        id.to_string()
    } else {
        format!("{name} <{id}>")
    }
}

impl Commands {
    pub fn new(offer_timeout: Duration) -> Commands {
        Commands {
            last_channel: 0,
            known: HashMap::new(),
            lookups: Vec::new(),
            searching: Vec::new(),
            queries: 0,
            sent: Vec::new(),
            offer_timeout,
            asked: HashMap::new(),
            talking: HashSet::new(),
            requests: perms::Waiting::default(),
            arrivals: Vec::new(),
            put_back: Vec::new(),
            undecided: Vec::new(),
            wanted_names: Vec::new(),
            sit_slot: rt::Slot::default(),
            teleport: rt::Slot::default(),
            sit_looks: Vec::new(),
            tasks: Vec::new(),
            mailbox: rt::Mailbox::new(),
            driving: false,
            touches: Vec::new(),
            looking: Vec::new(),
            scanning: Vec::new(),
            attach_waits: Vec::new(),
            scan_poll: None,
            avatar_scans: Vec::new(),
            friend_lists: Vec::new(),
            profiles: Vec::new(),
            owners: HashMap::new(),
            owner_lookups: HashSet::new(),
            origin: Origin::Operator,
            moves: Vec::new(),
            said: Vec::new(),
            jobs: BTreeMap::new(),
            job_ids: 0,
            notes: HashMap::new(),
            attaching: Vec::new(),
            detaching: Vec::new(),
            restore_on: true,
            outfit: OutfitRead::Idle,
            compare: Compare::Idle,
            outfit_told: false,
            outfit_complete: None,
            restoring: Vec::new(),
            gave_up: Vec::new(),
            money: pay::Money::default(),
            group: group::GroupState::default(),
            dialogs: crate::dialogs::Dialogs::default(),
            #[cfg(any(test, feature = "testing"))]
            told: Vec::new(),
        }
    }

    /// Whether attachments are restored after a login: the config option
    /// `restore_attachments`.
    pub fn set_restore(&mut self, on: bool) {
        self.restore_on = on;
    }

    /// Writes a line of the bot's own doing to the operator log.
    pub(crate) fn tell(&mut self, line: String) {
        crate::info!("{line}");
        #[cfg(any(test, feature = "testing"))]
        {
            logged(&line);
            self.told.push(line);
        }
    }

    /// The lines written to the operator log since this was last asked.
    #[cfg(any(test, feature = "testing"))]
    pub fn take_told(&mut self) -> Vec<String> {
        std::mem::take(&mut self.told)
    }

    /// The restrictions in force for the command that is being carried out.
    fn limits<'a, G: Grid>(&self, grid: &'a G) -> Limits<'a> {
        self.origin.limits(grid.restrictions())
    }

    /// A refusal as whoever gave that command is told it.
    fn refused(&self, refusal: Refusal) -> String {
        self.origin.refused(refusal)
    }

    /// The names of an avatar as far as a command has learnt them: from
    /// a listing, or from the lookup of a name a command gave.
    pub fn names_of(&self, id: Uuid) -> Option<Names> {
        if let Some(Some(names)) = self.owners.get(&id) {
            return Some(names.clone());
        }
        let resolved = self.known.values().find(|(known, _)| *known == id);
        resolved.map(|(_, legacy)| Names {
            legacy: legacy.clone(),
            display: String::new(),
        })
    }

    /// An avatar sent the bot an instant message: the two are talking.
    pub fn im_received(&mut self, from: Uuid) {
        self.talking.insert(from);
    }

    /// Carries out `request` on `grid` and answers on `reply`: now, or once
    /// the grid has resolved a name or the simulator has said how it ended.
    /// Returns the instant message sent. `persist`, `home`, `status` and
    /// `quit` are the bot's own business and never get here.
    #[cfg(any(test, feature = "testing"))]
    pub fn handle<G: Grid>(&mut self, request: Request, reply: Sender<Response>, grid: Option<&mut G>, now: Instant) -> Option<SentIm> {
        self.handle_from(Origin::Operator, request, reply, grid, now)
    }

    /// `handle` for a command of `origin`. One carried out for RLV is
    /// marked so in the log.
    pub fn handle_from<G: Grid>(
        &mut self,
        origin: Origin,
        request: Request,
        reply: Sender<Response>,
        grid: Option<&mut G>,
        now: Instant,
    ) -> Option<SentIm> {
        self.handle_through(origin, crate::payments::Interface::Ctl, request, reply, grid, now)
    }

    /// `handle_from` for a command that came through `via`, which decides
    /// whether the fee of a group may be paid.
    pub fn handle_through<G: Grid>(
        &mut self,
        origin: Origin,
        via: crate::payments::Interface,
        request: Request,
        reply: Sender<Response>,
        mut grid: Option<&mut G>,
        now: Instant,
    ) -> Option<SentIm> {
        self.origin = origin;
        let command = request.name();
        let done =
            match request {
                Request::Say(message) => self.say(&message, grid.as_deref_mut(), now),
                Request::Shout(message) => self.say_plainly(0, SHOUT, &message, grid.as_deref_mut(), now),
                Request::Whisper(message) => self.say_plainly(0, WHISPER, &message, grid.as_deref_mut(), now),
                // An action's chat: it neither uses nor changes the channel
                // that `//` stands for.
                Request::Chat { channel, volume, text } => self.say_plainly(channel, volume, &text, grid.as_deref_mut(), now),
                Request::Im { to, text, kind } => {
                    // What `default` stands for is the origin's to say.
                    let auto = match kind {
                        ImType::Default => matches!(origin, Origin::Handler(_)),
                        ImType::Regular => false,
                        ImType::Autoresponse => true,
                    };
                    // The text is checked before the task is begun, so that
                    // its refusal comes before anything another command does.
                    check_text(&text).map(|()| self.begin_task(im(self.mailbox.cx(), origin, to, text, auto, reply.clone())))
                }
                Request::Stand => self.stand(grid.as_deref_mut(), now),
                // A command that has moved onto the runtime is a task, which
                // the drive below starts.
                Request::Sit(target) => Ok(self.begin_task(sit(self.mailbox.cx(), origin, target, reply.clone()))),
                Request::Tp(args) => Ok(self.begin_task(tp(self.mailbox.cx(), origin, args, reply.clone()))),
                Request::AskTp { to, message } => check_length(&message, MAX_TEXT)
                    .map(|()| self.begin_task(requesttp(self.mailbox.cx(), origin, to, message, reply.clone()))),
                Request::Accept { kind, who, pay, .. } if kind == "group" => Ok(self.begin_task(group::accept_group(
                    self.mailbox.cx(),
                    origin,
                    via,
                    command,
                    who,
                    pay,
                    reply.clone(),
                ))),
                Request::Accept { kind, who, only, .. } => {
                    Ok(self.begin_task(accept(self.mailbox.cx(), origin, kind, who, only, reply.clone())))
                }
                Request::Decline { kind, who } if kind == "group" => self.decline_group(who.as_deref(), grid.as_deref_mut(), now),
                Request::Decline { kind, who } => Ok(self.begin_task(decline(self.mailbox.cx(), origin, kind, who, reply.clone()))),
                Request::AddFriend { to, message } => check_length(&message, MAX_TEXT)
                    .map(|()| self.begin_task(addfriend(self.mailbox.cx(), origin, to, message, reply.clone()))),
                Request::Group(request) => Ok(self.begin_task(group::group(self.mailbox.cx(), origin, via, request, reply.clone()))),
                Request::Dialog(request) => self.dialog_command(request, grid.as_deref_mut(), now),
                Request::Perms(request) => self.perms(request),
                Request::SendTp { to, message } => check_length(&message, MAX_OFFER_TEXT)
                    .map(|()| self.begin_task(sendtp(self.mailbox.cx(), origin, to, message, reply.clone()))),
                Request::Tplm(landmark) => Ok(self.begin_task(tplm(self.mailbox.cx(), origin, landmark, reply.clone()))),
                Request::Touch(object, aim) => Ok(self.begin_task(touch(self.mailbox.cx(), origin, object, aim, reply.clone()))),
                Request::Scan(args) => Ok(self.begin_task(scan(self.mailbox.cx(), origin, args, reply.clone()))),
                Request::Friends => Ok(self.begin_task(friends(self.mailbox.cx(), origin, reply.clone()))),
                Request::Profile(avatar) => Ok(self.begin_task(profile(self.mailbox.cx(), origin, avatar, reply.clone()))),
                Request::Persist { .. }
                | Request::Home
                | Request::Status
                | Request::Rlv(_)
                | Request::Autoreply(_)
                | Request::Handler(_)
                | Request::Global(_)
                | Request::Xmpp(_)
                | Request::Shutdown
                | Request::Pay { .. }
                | Request::Prices(_)
                | Request::Payees
                | Request::Ding { .. }
                | Request::Sub(_)
                | Request::Call { .. }
                | Request::If(_)
                | Request::For(_)
                | Request::Local { .. } => Err("not a command for the grid".to_string()),
                Request::Sleep(_) => Err(SLEEP_WHERE.to_string()),
                Request::Spawn(_) => Err("a spawned command is carried out as the command itself".to_string()),
                Request::Inventory(args) => Ok(self.begin_task(inventory(self.mailbox.cx(), origin, args, reply.clone()))),
                Request::Attach { item, part } => Ok(self.begin_task(attach(self.mailbox.cx(), origin, item, part, reply.clone()))),
                Request::Wear(item) => Ok(self.begin_task(wear(self.mailbox.cx(), origin, item, reply.clone()))),
                Request::Give { to, item } => Ok(self.begin_task(give(self.mailbox.cx(), origin, to, item, reply.clone()))),
                Request::Detach(what) => Ok(self.begin_task(detach(self.mailbox.cx(), origin, what, reply.clone()))),
                Request::Anim { stop, item } => Ok(self.begin_task(anim(self.mailbox.cx(), origin, item, !stop, reply.clone()))),
                Request::Sound(item) => Ok(self.begin_task(sound(self.mailbox.cx(), origin, item, reply.clone()))),
            };
        finish(origin, command, done, &reply);
        self.origin = Origin::Operator;
        self.run(grid, now);
        // Only the `im` begun here can have gone out in this call: a wait
        // for a name ends as found in `avatars_found` alone.
        debug_assert!(self.sent.len() <= 1);
        self.sent.pop()
    }

    /// Begins a command that waits as a task; the drive at the end of the
    /// entry point starts it.
    fn begin_task(&mut self, task: impl std::future::Future<Output = ()> + 'static) -> Done {
        self.tasks.push(Task::new(task));
        Done::Parked
    }

    /// The operator sent the bot home: an answer to an earlier `requesttp`
    /// must not take it away again.
    pub fn forget_requests(&mut self) {
        self.asked.clear();
    }

    /// The movements the commands began since this was last asked: each
    /// is an event for the handlers, and all but a handler's own put the
    /// bot in manual mode.
    pub fn take_moves(&mut self) -> Vec<Move> {
        std::mem::take(&mut self.moves)
    }

    /// Whether a command has moved the avatar since the movements were
    /// last taken.
    #[cfg(test)]
    pub fn take_manual(&mut self) -> bool {
        !self.take_moves().is_empty()
    }

    /// The lines of chat the commands handed to the simulator since this
    /// was last asked: each is a `sent:chat` event for the handlers.
    pub fn take_said(&mut self) -> Vec<Said> {
        std::mem::take(&mut self.said)
    }

    /// The command that is being carried out began a movement.
    fn moved(&mut self, kind: MoveKind, to: Option<Location>, object: Option<Uuid>) {
        self.moved_by(self.origin, kind, to, object);
    }

    /// A command of `origin` began a movement.
    fn moved_by(&mut self, origin: Origin, kind: MoveKind, to: Option<Location>, object: Option<Uuid>) {
        self.moves.push(Move { kind, origin, to, object });
    }

    fn say<G: Grid>(&mut self, message: &str, grid: Option<&mut G>, now: Instant) -> Result<Done, String> {
        let chat = parse_chat(message, self.last_channel)?;
        let done = self.speak(&chat, grid.ok_or(NOT_CONNECTED)?, now)?;
        self.last_channel = chat.channel;
        Ok(done)
    }

    /// Says what the RLV restrictions leave of `chat`: on other channels,
    /// at another volume or shortened, which the answer then says.
    fn speak<G: Grid>(&mut self, chat: &Chat, grid: &mut G, now: Instant) -> Result<Done, String> {
        let spoken = self.limits(&*grid).chat(chat.channel, chat.chat_type, &chat.text);
        let spoken = spoken.map_err(|refusal| self.refused(refusal))?;
        for said in &spoken.utterances {
            grid.say(said.channel, said.volume, &said.text, now)?;
            // What went out is noted for the bot, which fires its event.
            self.said.push(Said {
                channel: said.channel,
                text: said.text.clone(),
                origin: self.origin,
            });
            let how = match said.volume {
                WHISPER => "whispered",
                SHOUT => "shouted",
                _ => "said",
            };
            self.tell(format!("{}: {how} on channel {}: {}", self.origin.tag(), said.channel, said.text));
        }
        for change in &spoken.changes {
            crate::info!("rlv: say: {change}");
        }
        Ok(Done::Answer((!spoken.changes.is_empty()).then(|| spoken.changes.join("; "))))
    }

    /// `shout` and `whisper`, and the chat of an action: the message as
    /// it is, on this channel and at this volume.
    fn say_plainly<G: Grid>(
        &mut self,
        channel: i32,
        chat_type: u8,
        message: &str,
        grid: Option<&mut G>,
        now: Instant,
    ) -> Result<Done, String> {
        check_text(message)?;
        let chat = Chat {
            channel,
            chat_type,
            text: message.to_string(),
        };
        self.speak(&chat, grid.ok_or(NOT_CONNECTED)?, now)
    }

    fn stand<G: Grid>(&mut self, grid: Option<&mut G>, now: Instant) -> Result<Done, String> {
        let grid = grid.ok_or(NOT_CONNECTED)?;
        let allowed = self.limits(&*grid).stand(grid.sitting());
        allowed.map_err(|refusal| self.refused(refusal))?;
        grid.stand(now)?;
        self.moved(MoveKind::Stand, None, None);
        crate::info!("{}: standing up", self.origin.tag());
        self.stood_up();
        Ok(Done::Answer(None))
    }

    /// The avatar was told to stand up, by a command here or by the bot: a
    /// `sit` command still waiting for its seat will not get it.
    pub fn stood_up(&mut self) {
        self.sit_slot.send(SitEnd::Stood);
        self.drive(None, None);
    }

    /// The part of `sit` up to its wait: the checks, and the request to
    /// the simulator. A sit on the ground is answered at once; one on an
    /// object waits for the simulator's verdict, or first for the object
    /// to be looked for.
    fn start_sit(&mut self, origin: Origin, target: &str, grid: Option<&mut (dyn Grid + '_)>, now: Instant) -> Result<SitStart, String> {
        let target = parse_sit(target)?;
        let grid = grid.ok_or(NOT_CONNECTED)?;
        let sitting = grid.sitting();
        let object = match target {
            SitTarget::Ground => {
                // A forced ground sit is held by `unsit` on an object only.
                let leaving = match (origin, sitting) {
                    (Origin::Rlv(_), Sitting::Ground) => Sitting::No,
                    _ => sitting,
                };
                let allowed = origin.limits(grid.restrictions()).sit_ground(leaving);
                allowed.map_err(|refusal| origin.refused(refusal))?;
                grid.sit_ground(now)?;
                self.moved_by(origin, MoveKind::Sit, None, None);
                crate::info!("{}: sitting on the ground", origin.tag());
                return Ok(SitStart::Ground);
            }
            SitTarget::Object(object) => object,
        };
        let check = origin.limits(grid.restrictions()).sit_on(sitting, &grid.thing(object));
        match check {
            Check::Allowed => {}
            Check::Refused(refusal) => return Err(origin.refused(refusal)),
            Check::LookFirst(why) => match grid.look_for(object, now)? {
                Look::Waiting => {
                    let why = why.map(|refusal| format!(": {}", refusal.short())).unwrap_or_default();
                    crate::info!("{}: sit: looking for {object} first{why}", origin.tag());
                    let (looked, wait) = rt::oneshot();
                    self.sit_looks.push((object, looked));
                    return Ok(SitStart::Look(object, wait));
                }
                // Decided by what is known now: too far when it was not found.
                Look::Known | Look::GaveUp => {
                    let allowed = origin.limits(grid.restrictions()).sit(sitting, grid.thing(object).distance);
                    allowed.map_err(|refusal| origin.refused(refusal))?;
                }
            },
        }
        grid.sit(object, now)?;
        self.moved_by(origin, MoveKind::Sit, None, Some(object));
        crate::info!("{}: sitting on {object}", origin.tag());
        Ok(SitStart::Sent(self.sit_slot.take(origin, SitEnd::Superseded)))
    }

    /// Whether the restrictions let a command of `origin` teleport the
    /// avatar to `position` in `region`. A forced teleport is not held by
    /// `tplocal`.
    fn may_teleport<G: Grid + ?Sized>(origin: Origin, grid: &G, region: &str, position: Vector3) -> Result<(), String> {
        let limits = origin.limits(grid.restrictions());
        let sitting = grid.sitting();
        let allowed = match origin {
            Origin::Rlv(_) => limits.forced_teleport(sitting),
            _ => {
                let here = grid.region().is_some_and(|here| same_region(&here, region));
                // From a place that is not known, any place is far.
                let local = here.then(|| grid.position().map_or(f32::INFINITY, |from| distance(from, position)));
                limits.teleport(sitting, local)
            }
        };
        allowed.map_err(|refusal| origin.refused(refusal))
    }

    /// The part of `tp` up to its wait: the checks, and the request to
    /// the simulator. Takes the teleport's slot.
    fn start_tp(
        &mut self,
        origin: Origin,
        args: &[String],
        grid: Option<&mut (dyn Grid + '_)>,
        now: Instant,
    ) -> Result<rt::Receiver<TeleportEnd>, String> {
        let to = parse_tp(args)?;
        let grid = grid.ok_or(NOT_CONNECTED)?;
        let region = match to.region {
            Some(region) => region,
            None => grid.region().ok_or(NOT_CONNECTED)?,
        };
        let z = match to.z.or(grid.position().map(|position| position[2])) {
            Some(z) => z,
            None => return Err("the avatar's height is not known; give z".to_string()),
        };
        Commands::may_teleport(origin, &*grid, &region, [to.x, to.y, z])?;
        grid.teleport(&region, [to.x, to.y, z], now)?;
        // To the centimetre, as a placement is printed.
        let [x, y, height] = [to.x, to.y, z].map(crate::persist::coordinate);
        crate::info!("{}: teleporting to \"{region}\" at {x}, {y}, {height}", origin.tag());
        let to = Location {
            region,
            position: [to.x, to.y, z],
        };
        self.moved_by(origin, MoveKind::Tp, Some(to), None);
        Ok(self.teleport.take(origin, TeleportEnd::Superseded))
    }

    /// A command of `origin` began a teleport: it is answered on `reply`
    /// when the teleport ends, by a task that waits on the slot.
    fn wait_teleport(&mut self, origin: Origin, reply: Sender<Response>) {
        let end = self.teleport.take(origin, TeleportEnd::Superseded);
        self.tasks.push(Task::new(teleport_ended(end, origin, reply)));
    }

    /// A teleport for RLV to a point given in the grid's own coordinates:
    /// `position` in the region with this handle. `ctl tp` has no such
    /// form; it ends as a `tp` does, with nobody waiting for the answer.
    pub fn tp_global<G: Grid>(
        &mut self,
        handle: u64,
        position: Vector3,
        who: Who,
        mut grid: Option<&mut G>,
        now: Instant,
    ) -> Result<(), String> {
        let started = self.start_tp_global(handle, position, who, grid.as_deref_mut(), now);
        self.run(grid, now);
        started
    }

    fn start_tp_global<G: Grid>(
        &mut self,
        handle: u64,
        position: Vector3,
        who: Who,
        grid: Option<&mut G>,
        now: Instant,
    ) -> Result<(), String> {
        let grid = grid.ok_or(NOT_CONNECTED)?;
        let origin = Origin::Rlv(who);
        let allowed = origin.limits(grid.restrictions()).forced_teleport(grid.sitting());
        allowed.map_err(|refusal| refusal.short())?;
        grid.teleport_to(handle, position, now)?;
        self.moved_by(origin, MoveKind::Tp, None, None);
        let [x, y, z] = position;
        let (east, north) = (handle >> 32, handle & 0xffff_ffff);
        crate::info!("rlv: teleporting to {x}, {y}, {z} in the region at {east}, {north}");
        // Nobody reads the answer; the slot says whose teleport is under way.
        let (reply, _) = std::sync::mpsc::channel();
        self.wait_teleport(origin, reply);
        Ok(())
    }

    /// The first round trip of `touch` of `object`: where the bot knows it
    /// neither as an object nor as an attached item, the question to the
    /// inventory whether it is an object item, answered by `deadline`.
    /// Nothing to ask where it is either, where it is no UUID, which the
    /// next round trip refuses, and where the grid has no inventory
    /// service.
    fn ask_touched_item(
        &mut self,
        object: &str,
        grid: Option<&mut (dyn Grid + '_)>,
        deadline: Instant,
    ) -> Option<(Uuid, rt::Receiver<JobAnswer>)> {
        let given = Uuid::parse_str(object.trim()).ok()?;
        let grid = grid?;
        if grid.thing(given).placement != Placement::Unknown || !grid.attachment_prims(given).is_empty() {
            return None;
        }
        match self.ask_inventory(Whose::Command, grid, What::Items(vec![given]), deadline) {
            Ok(wait) => Some((given, wait)),
            Err(reason) => {
                crate::debug!("touch: the inventory is not asked about {given}: {reason}");
                None
            }
        }
    }

    /// Waits for the object item `item` to be attached, until `deadline`:
    /// `None` where it is already.
    fn wait_attached(&mut self, item: Uuid, grid: Option<&mut (dyn Grid + '_)>, deadline: Instant) -> Option<rt::Receiver<AttachEnd>> {
        if grid.is_some_and(|grid| !grid.attachment_prims(item).is_empty()) {
            return None;
        }
        let (end, wait) = rt::oneshot();
        self.attach_waits.push(TouchItemWait { item, deadline, end });
        Some(wait)
    }

    /// A round trip of `touch` of `origin`: the object, the restriction,
    /// and the look where the restriction needs one; with `--prim`, the
    /// look for the object and the names of its prims, until `deadline`;
    /// then the touch, or the wait for it where the simulator connection
    /// holds it.
    fn start_touch(
        &mut self,
        origin: Origin,
        object: &str,
        aim: &Aim,
        grid: Option<&mut (dyn Grid + '_)>,
        now: Instant,
        deadline: Instant,
    ) -> Result<TouchStart, String> {
        let given = Uuid::parse_str(object.trim()).map_err(|_| format!("\"{}\" is not an object's UUID", object.trim()))?;
        let grid = grid.ok_or(NOT_CONNECTED)?;
        // Where no object has this UUID, an inventory item that is attached
        // to the avatar stands for the root prim of its attachment.
        let object = match grid.thing(given).placement {
            Placement::Unknown => grid.attachment_prims(given).first().copied().unwrap_or(given),
            _ => given,
        };
        // A prim is found among what the simulator described of the
        // object, which is waited for first; the simulator connection
        // would touch the object itself once it is described.
        if aim.prim.is_some() && grid.thing(object).placement == Placement::Unknown {
            match grid.look_for(object, now)? {
                Look::Waiting => {
                    crate::info!("{}: touch: looking for {object} first, for its prims", origin.tag());
                    let (looked, wait) = rt::oneshot();
                    self.looking.push((object, looked));
                    return Ok(TouchStart::Look(wait));
                }
                Look::GaveUp => return Err(grid.unknown_object(object)),
                Look::Known => {}
            }
        }
        let check = origin.limits(grid.restrictions()).touch_on(&grid.thing(object));
        match check {
            Check::Allowed => {}
            Check::Refused(refusal) => return Err(origin.refused(refusal)),
            // Not the session's own wait, which would touch the object as
            // soon as it is described, whatever it turns out to be.
            Check::LookFirst(why) => match grid.look_for(object, now)? {
                Look::Waiting => {
                    let why = why.map(|refusal| format!(": {}", refusal.short())).unwrap_or_default();
                    crate::info!("{}: touch: looking for {object} first{why}", origin.tag());
                    let (looked, wait) = rt::oneshot();
                    self.looking.push((object, looked));
                    return Ok(TouchStart::Look(wait));
                }
                Look::GaveUp => return Err(grid.unknown_object(object)),
                Look::Known => {
                    let allowed = origin.limits(grid.restrictions()).touch(&grid.thing(object));
                    allowed.map_err(|refusal| origin.refused(refusal))?;
                }
            },
        }
        let target = match &aim.prim {
            None => object,
            Some(name) => match find_prim(grid, object, given, name, now, deadline)? {
                Some(prim) => prim,
                None => {
                    self.scan_poll = Some(now);
                    return Ok(TouchStart::Names(next_turn(&mut self.scanning)));
                }
            },
        };
        match grid.touch(target, aim.click, now)? {
            Touch::Sent => {
                crate::info!("control: touched {target}");
                Ok(TouchStart::Sent)
            }
            Touch::Waiting => {
                crate::info!("control: looking for {target} to touch it");
                let (end, wait) = rt::oneshot();
                self.touches.push((target, end));
                Ok(TouchStart::Held(wait))
            }
        }
    }

    /// The first round trip of an object scan of `origin` for `query`,
    /// given as `args`: the grid, the owner filter under hidden names, the
    /// `--of` of a hidden avatar and of an attached item, the limit of
    /// what the avatar sees and the distance the simulator is asked to
    /// describe; then the wait for its first turn, with what it asked for.
    fn start_object_scan(
        &mut self,
        origin: Origin,
        (mut query, args): (Query, String),
        grid: Option<&mut (dyn Grid + '_)>,
        now: Instant,
    ) -> Result<(ObjectScan, rt::Receiver<Turn>), String> {
        let grid = grid.ok_or(NOT_CONNECTED)?;
        let limits = origin.limits(grid.restrictions());
        if let (Some(_), Some(refusal)) = (&query.owner, limits.names_hidden()) {
            return Err(origin.refused(refusal));
        }
        if let Some(of) = query.of {
            let own = grid.own_id();
            if of == own {
                // What the bot's own avatar wears is never hidden.
            } else if grid.avatars().iter().any(|seen| seen.id == of) {
                // What a hidden avatar wears would tell where it is.
                if let Some(refusal) = limits.hidden_by(of) {
                    return Err(origin.refused(refusal));
                }
            } else if grid.thing(of).placement == Placement::Unknown {
                // Where no object has this UUID, an inventory item that is
                // attached to the avatar stands for the root prim of its
                // attachment, as it does for `touch`.
                if let Some(root) = grid.attachment_prims(of).first() {
                    query.of = Some(*root);
                }
            }
        }
        // The object scan reaches no further than the avatar sees.
        let vision = limits.vision();
        let asked = match (query.distance, vision) {
            (Some(distance), Some(vision)) => Some(distance.min(vision)),
            (distance, _) => distance,
        };
        let reach = grid.reach(asked, now)?;
        let cut = vision.filter(|vision| query.distance.unwrap_or(reach) > *vision);
        let scan = ObjectScan {
            query,
            distance: cut.map_or(reach, |vision| reach.min(vision)),
            cut,
            args,
            deadline: now + SCAN_LIMIT,
        };
        self.scan_poll = Some(now);
        Ok((scan, next_turn(&mut self.scanning)))
    }

    /// A look of an object scan of `origin`: asks the simulator for the
    /// properties its listing lacks and the name service for the owners,
    /// and answers it once the surroundings have settled and all is named,
    /// or once its time is up, with what is known, by the restrictions in
    /// force now; or gives the wait for its next turn.
    fn look_objects(
        &mut self,
        origin: Origin,
        scan: &ObjectScan,
        grid: Option<&mut (dyn Grid + '_)>,
        reply: &Sender<Response>,
        now: Instant,
    ) -> Option<rt::Receiver<Turn>> {
        let Some(grid) = grid else {
            refuse(origin.tag(), "scan", reply, NOT_CONNECTED.to_string());
            return None;
        };
        let settled = now >= grid.settled_at();
        let own = grid.own_id();
        let (reachable, unnamed) = reach_objects(grid, &scan.query, scan.distance, now);
        let limits = origin.limits(grid.restrictions());
        let hides = |owner: &Uuid| *owner != own && limits.hides(*owner);
        let mut nameless = 0;
        let mut hidden = HashSet::new();
        for owner in reachable.iter().filter_map(|s| scan.query.owner_wanted(s)) {
            if hides(&owner) {
                hidden.insert(owner);
            } else if !self.named(owner) {
                nameless += 1;
            }
        }
        let complete = settled && unnamed == 0 && nameless == 0;
        if !complete && now < scan.deadline {
            return Some(next_turn(&mut self.scanning));
        }
        // Owners the name filter left out may be hidden too.
        let owned = reachable.iter().filter_map(|s| s.properties.as_ref()).map(scan::owner);
        hidden.extend(owned.filter(|(owner, group)| !group && hides(owner)).map(|(owner, _)| owner));
        let legacy = self.legacy_names();
        let listed: Vec<Sighting> = reachable.into_iter().filter(|s| scan.query.matches(s, &legacy)).collect();
        let count = listed.len();
        let short = match complete {
            true => String::new(),
            false => format!(
                "; the simulator did not finish in {} s: {} without properties, {nameless} without an owner's name",
                SCAN_LIMIT.as_secs(),
                unnamed
            ),
        };
        let given = if scan.args.is_empty() {
            String::new()
        } else {
            format!(" {}", scan.args)
        };
        let cut = match scan.cut {
            Some(vision) => format!(", cut to {vision} m by camdrawmax"),
            None => String::new(),
        };
        self.tell(format!(
            "{}: scan{given}: {count} listed within {} m{cut}{short}",
            origin.tag(),
            scan.distance
        ));
        // The client may have gone away; the scan is done either way.
        let text = scan::listing_with(listed, &legacy, &hidden, scan.query.position);
        let _ = reply.send(Response::Ok(text));
        None
    }

    /// The first round trip of a `scan avatars` of `origin`: the grid and
    /// the restriction on who is near; then the wait for its first turn,
    /// with its deadline.
    fn start_avatar_scan(
        &mut self,
        origin: Origin,
        grid: Option<&mut (dyn Grid + '_)>,
        now: Instant,
    ) -> Result<(Instant, rt::Receiver<Turn>), String> {
        let grid = grid.ok_or(NOT_CONNECTED)?;
        grid.present()?;
        let nearby = origin.limits(grid.restrictions()).nearby();
        nearby.map_err(|refusal| origin.refused(refusal))?;
        self.scan_poll = Some(now);
        Ok((now + LOOKUP_LIMIT, next_turn(&mut self.avatar_scans)))
    }

    /// A look of a `scan avatars` of `origin` that lists as far as
    /// `distance`, given as `args`: answers it once the simulator has said
    /// who is in the region and they are named, or once it is `deadline`,
    /// by the restrictions in force now; or gives the wait for its next
    /// turn. It is refused as not connected when the avatar has no place.
    fn look_avatars(
        &mut self,
        origin: Origin,
        grid: Option<&mut (dyn Grid + '_)>,
        (distance, args): (Option<f32>, &str),
        deadline: Instant,
        reply: &Sender<Response>,
        now: Instant,
    ) -> Option<rt::Receiver<Turn>> {
        let Some((grid, from)) = grid.and_then(|grid| grid.position().map(|from| (grid, from))) else {
            refuse_from(origin, "scan", reply, NOT_CONNECTED.to_string());
            return None;
        };
        let known = grid.avatars_known();
        let limits = origin.limits(grid.restrictions());
        let mut listed: Vec<Seen> = grid
            .avatars()
            .into_iter()
            .filter(|seen| distance.is_none_or(|distance| seen.within(from, distance)))
            .collect();
        let mut nameless = 0;
        for seen in &mut listed {
            seen.hidden = limits.hides(seen.id);
            if !seen.hidden && !self.named(seen.id) {
                nameless += 1;
            }
        }
        let complete = known && nameless == 0;
        if !complete && now < deadline {
            return Some(next_turn(&mut self.avatar_scans));
        }
        let given = match args.is_empty() {
            true => String::new(),
            false => format!(" {args}"),
        };
        let short = match complete {
            true => String::new(),
            false if !known => format!("; the simulator did not list the region's avatars in {} s", LOOKUP_LIMIT.as_secs()),
            false => format!("; {nameless} without a name after {} s", LOOKUP_LIMIT.as_secs()),
        };
        if !origin.quiet() {
            self.tell(format!("{}: scan{given}: {} listed{short}", origin.tag(), listed.len()));
        }
        let text = avatars::listing(&listed, from, &self.owners, limits.minimap());
        // The client may have gone away; the scan is done either way.
        let _ = reply.send(Response::Ok(text));
        None
    }

    /// The first round trip of `friends`: the grid; then the wait for its
    /// first turn, with its deadline.
    fn start_friends(&mut self, grid: Option<&mut (dyn Grid + '_)>, now: Instant) -> Result<(Instant, rt::Receiver<Turn>), String> {
        grid.ok_or(NOT_CONNECTED)?.present()?;
        self.scan_poll = Some(now);
        Ok((now + LOOKUP_LIMIT, next_turn(&mut self.friend_lists)))
    }

    /// A look of a `friends` of `origin`: answers it once its friends are
    /// all named, or once it is `deadline`; or gives the wait for its next
    /// turn.
    fn look_friends(
        &mut self,
        origin: Origin,
        grid: Option<&mut (dyn Grid + '_)>,
        deadline: Instant,
        reply: &Sender<Response>,
        now: Instant,
    ) -> Option<rt::Receiver<Turn>> {
        let Some(grid) = grid else {
            refuse_from(origin, "friends", reply, NOT_CONNECTED.to_string());
            return None;
        };
        let friends = grid.friends().clone();
        let mut nameless = 0;
        for id in friends.ids() {
            if !self.named(id) {
                nameless += 1;
            }
        }
        if nameless > 0 && now < deadline {
            return Some(next_turn(&mut self.friend_lists));
        }
        let short = match nameless {
            0 => String::new(),
            _ => format!("; {nameless} without a name after {} s", LOOKUP_LIMIT.as_secs()),
        };
        if !origin.quiet() {
            self.tell(format!(
                "{CONTROL}: friends: {} listed, {} online{short}",
                friends.len(),
                friends.online_count()
            ));
        }
        let _ = reply.send(Response::Ok(crate::friends::listing(&friends, &self.owners)));
        None
    }

    /// Whether the name of `id` is known, or known to be unknown; if not,
    /// it is asked for, once.
    fn named(&mut self, id: Uuid) -> bool {
        if self.owners.contains_key(&id) {
            return true;
        }
        if self.owner_lookups.insert(id) {
            self.wanted_names.push(id);
        }
        false
    }

    /// The owners' legacy names, as the object scan takes them.
    fn legacy_names(&self) -> HashMap<Uuid, Option<String>> {
        let legacy = |names: &Option<Names>| names.as_ref().map(|names| names.legacy.clone());
        self.owners.iter().map(|(id, names)| (*id, legacy(names))).collect()
    }

    /// The poll of the commands that look at what the bot is told bit by
    /// bit: when a look is due, gives every `scan`, `scan avatars`,
    /// `friends` and `profile` that waits its turn, in that order, one at
    /// a time, and drives the tasks with `grid` after each. A command that
    /// looks asks for what it lacks, and is answered once it is complete
    /// or its time is up, or waits for its next turn, a quarter of a
    /// second later.
    pub fn scans_due<G: Grid>(&mut self, grid: Option<&mut G>, now: Instant) {
        // Without a session `session_lost` has answered them.
        let (Some(grid), Some(at)) = (grid, self.scan_poll) else {
            return;
        };
        if now < at {
            return;
        }
        // The waits for a turn, one at a time: what each command does with
        // it comes before the next command's.
        for end in std::mem::take(&mut self.scanning) {
            self.give_turn(end, (), &mut *grid, now);
        }
        for end in std::mem::take(&mut self.avatar_scans) {
            self.give_turn(end, (), &mut *grid, now);
        }
        for end in std::mem::take(&mut self.friend_lists) {
            self.give_turn(end, (), &mut *grid, now);
        }
        for wait in std::mem::take(&mut self.profiles) {
            self.give_turn(wait.end, wait.profile, &mut *grid, now);
        }
        let waiting =
            !self.scanning.is_empty() || !self.avatar_scans.is_empty() || !self.friend_lists.is_empty() || !self.profiles.is_empty();
        self.scan_poll = waiting.then(|| now + SCAN_POLL);
        if !waiting {
            // An avatar the name service did not name is asked for again
            // by the next listing.
            self.owners.retain(|_, name| name.is_some());
            if self.owners.len() > MAX_OWNER_NAMES {
                self.owners.clear();
            }
        }
    }

    /// The grid answered for a profile.
    pub fn profile_received(&mut self, profile: Profile) {
        for wait in self
            .profiles
            .iter_mut()
            .filter(|wait| wait.id == profile.id && wait.profile.is_none())
        {
            wait.profile = Some(profile.clone());
        }
    }

    /// The grid's profile service could not answer for `id`.
    pub fn profile_failed(&mut self, id: Uuid, reason: &str) {
        let (failed, waiting) = std::mem::take(&mut self.profiles)
            .into_iter()
            .partition(|wait| wait.id == id && wait.profile.is_none());
        self.profiles = waiting;
        for wait in failed {
            self.end_turn(wait.end, reason);
        }
    }

    /// Gives a command that waits for its turn the turn, with what its
    /// entry held, and lets it look.
    fn give_turn<T, G: Grid>(&mut self, end: rt::Sender<Turn<T>>, held: T, grid: &mut G, now: Instant) {
        let _ = end.send(Turn::Look(held));
        self.run(Some(grid), now);
    }

    /// Ends the wait of a command that waits for its turn, for `reason`.
    fn end_turn<T>(&mut self, end: rt::Sender<Turn<T>>, reason: &str) {
        let _ = end.send(Turn::Ended(reason.to_string()));
        self.drive(None, None);
    }

    /// Ends the `scan`, `scan avatars` and `profile` commands that wait,
    /// with an error, in that order and one at a time.
    fn fail_scans(&mut self, reason: &str) {
        for end in std::mem::take(&mut self.scanning) {
            self.end_turn(end, reason);
        }
        for end in std::mem::take(&mut self.avatar_scans) {
            self.end_turn(end, reason);
        }
        for wait in std::mem::take(&mut self.profiles) {
            self.end_turn(wait.end, reason);
        }
        if self.friend_lists.is_empty() {
            self.scan_poll = None;
        }
    }

    /// The name service answered for an avatar a listing named, with
    /// names or without.
    fn owner_named(&mut self, id: Uuid, names: Option<&Names>) {
        if self.owner_lookups.remove(&id) {
            self.owners.insert(id, names.cloned());
        }
    }

    /// The simulator has described `object`: the commands that waited for
    /// it go on, decided by the restrictions in force now.
    pub fn described<G: Grid>(&mut self, object: Uuid, mut grid: Option<&mut G>, now: Instant) {
        self.look_again(object, grid.as_deref_mut(), now);
        self.money_looked(object, grid.as_deref_mut(), now);
        self.looked(object, Looked::Again);
        self.run(grid, now);
    }

    /// The time to look for `object` has passed, or the region or the
    /// session is gone: the commands that waited for it are carried out
    /// again, and refused as for an object that is not known.
    pub fn not_described<G: Grid>(&mut self, object: Uuid, mut grid: Option<&mut G>, now: Instant) {
        self.look_again(object, grid.as_deref_mut(), now);
        self.money_looked(object, grid.as_deref_mut(), now);
        self.looked(object, Looked::Again);
        self.run(grid, now);
    }

    /// Ends the waits of the `sit` commands that look for `object`.
    fn looked(&mut self, object: Uuid, how: Looked) {
        let (found, looking) = std::mem::take(&mut self.sit_looks)
            .into_iter()
            .partition(|(wanted, _)| *wanted == object);
        self.sit_looks = looking;
        for (_, looked) in found {
            let _ = looked.send(how);
        }
    }

    // ------------------------------------------------------- the tasks

    /// Drives the tasks, lending them `grid`: what a wait that ended let
    /// go on happens now.
    fn run<G: Grid>(&mut self, grid: Option<&mut G>, now: Instant) {
        self.drive(grid.map(|grid| grid as &mut dyn Grid), Some(now));
    }

    /// `run` with the grid as the tasks are lent it, and with the clock as
    /// it is when no time is given.
    fn drive(&mut self, mut grid: Option<&mut dyn Grid>, now: Option<Instant>) {
        if self.driving {
            return;
        }
        if let Some(now) = now {
            self.mailbox.set_clock(now);
        }
        let mailbox = self.mailbox.clone();
        self.driving = true;
        while !self.tasks.is_empty() {
            let mut tasks = std::mem::take(&mut self.tasks);
            let mut lent = Lent {
                commands: self,
                grid: grid.as_deref_mut().map(|grid| grid as &mut dyn Grid),
                now: mailbox.now(),
            };
            mailbox.drive(&mut tasks, &mut lent);
            // What was begun meanwhile is driven too.
            let begun = std::mem::take(&mut self.tasks);
            let again = !begun.is_empty();
            tasks.extend(begun);
            self.tasks = tasks;
            if !again {
                break;
            }
        }
        self.driving = false;
    }

    /// Ends the waits of the `touch` commands that look for `object`, one
    /// at a time and in the order they began to wait, each driven with
    /// `grid` before the next.
    fn look_again<G: Grid>(&mut self, object: Uuid, mut grid: Option<&mut G>, now: Instant) {
        let (found, looking) = std::mem::take(&mut self.looking)
            .into_iter()
            .partition(|(wanted, _)| *wanted == object);
        self.looking = looking;
        for (_, looked) in found {
            let _ = looked.send(Looked::Again);
            self.run(grid.as_deref_mut(), now);
        }
    }

    // ----------------------------------------------------- the inventory

    /// Hands the worker a job for a task of `whose` that waits for it,
    /// with the task's deadline, and gives the wait for its end.
    fn ask_inventory(
        &mut self,
        whose: Whose,
        grid: &mut (dyn Grid + '_),
        what: What,
        deadline: Instant,
    ) -> Result<rt::Receiver<JobAnswer>, String> {
        self.job_ids += 1;
        grid.inventory(self.job_ids, deadline, what)?;
        let (end, wait) = rt::oneshot();
        self.jobs.insert(self.job_ids, InventoryWait { deadline, whose, end });
        Ok(wait)
    }

    /// Ends the waits of `whose` for a job that `ends` gives an end for,
    /// each with what it gives for it, in the order they asked.
    fn end_jobs(&mut self, whose: Whose, mut ends: impl FnMut(&InventoryWait) -> Option<JobAnswer>) {
        for (id, wait) in std::mem::take(&mut self.jobs) {
            match Some(&wait).filter(|wait| wait.whose == whose).and_then(&mut ends) {
                Some(end) => {
                    let _ = wait.end.send(end);
                }
                None => {
                    self.jobs.insert(id, wait);
                }
            }
        }
    }

    /// The first round trip of `inventory [-a] [-n] [<folder>]`: the
    /// arguments, the restriction, and the job.
    fn ask_listing(
        &mut self,
        origin: Origin,
        args: &[String],
        grid: Option<&mut (dyn Grid + '_)>,
        now: Instant,
    ) -> Result<(ListArgs, rt::Receiver<JobAnswer>), String> {
        let args = inventory::parse_list_args(args)?;
        let what = What::List {
            folder: args.folder.clone(),
            recursive: args.recursive,
        };
        let grid = grid.ok_or(NOT_CONNECTED)?;
        let allowed = origin.limits(grid.restrictions()).inventory();
        allowed.map_err(|refusal| origin.refused(refusal))?;
        let wait = self.ask_inventory(Whose::Command, grid, what, now + inventory::LIMIT)?;
        Ok((args, wait))
    }

    /// Asks the inventory for the item `lookup` names, for a command whose
    /// deadline this is.
    fn ask_item(&mut self, lookup: Ref, grid: Option<&mut (dyn Grid + '_)>, deadline: Instant) -> Result<rt::Receiver<JobAnswer>, String> {
        let grid = grid.ok_or(NOT_CONNECTED)?;
        self.ask_inventory(Whose::Command, grid, What::Find(lookup), deadline)
    }

    /// `tplm` once its landmark is found: the asset, the restrictions,
    /// the teleport, and its slot.
    fn start_landmark(
        &mut self,
        origin: Origin,
        item: &Item,
        grid: Option<&mut (dyn Grid + '_)>,
        now: Instant,
    ) -> Result<rt::Receiver<TeleportEnd>, String> {
        let grid = grid.ok_or(NOT_CONNECTED)?;
        // A nil asset would ask the simulator to take the avatar home:
        // `asset_of` gives none.
        let landmark = asset_of(item, inventory::ASSET_LANDMARK, "a landmark")?;
        let allowed = origin.limits(grid.restrictions()).landmark(grid.sitting());
        allowed.map_err(|refusal| origin.refused(refusal))?;
        grid.teleport_landmark(landmark, now)?;
        self.moved_by(origin, MoveKind::Tp, None, None);
        crate::info!("{}: teleporting to the landmark {}", origin.tag(), item.show());
        Ok(self.teleport.take(origin, TeleportEnd::Superseded))
    }

    /// `detach` once the item it names is found: an object is detached,
    /// and waited for to go; clothing is taken off by a second job, with
    /// the command's deadline.
    fn take_off(
        &mut self,
        origin: Origin,
        item: Item,
        deadline: Instant,
        grid: Option<&mut (dyn Grid + '_)>,
        now: Instant,
    ) -> Result<Removing, String> {
        let grid = grid.ok_or(NOT_CONNECTED)?;
        match item.asset_type {
            inventory::ASSET_OBJECT => {
                let Some((_, point)) = grid.attached().into_iter().find(|(attached, _)| *attached == item.id) else {
                    return Err(format!("{} is not attached", item.show()));
                };
                let allowed = origin.limits(grid.restrictions()).detach(point, &grid.attachment_prims(item.id));
                allowed.map_err(|refusal| origin.refused(refusal))?;
                grid.detach(item.id, now)?;
                crate::info!("{}: detaching {}", origin.tag(), item.show());
                Ok(Removing::Object(self.wait_detach(origin, vec![item])))
            }
            inventory::ASSET_BODY_PART => Err(format!("{} is a body part: {}", item.show(), keeps_body_part(item.subtype()))),
            inventory::ASSET_CLOTHING => {
                if !grid.outfit_service() {
                    return Err(inventory::NO_OUTFIT_SERVICE.to_string());
                }
                let allowed = origin.limits(grid.restrictions()).unwear(item.subtype());
                allowed.map_err(|refusal| origin.refused(refusal))?;
                crate::info!("{}: taking off {}", origin.tag(), item.show());
                let what = What::TakeOff(Clothes::Item(item));
                self.ask_inventory(Whose::Command, grid, what, deadline).map(Removing::Outfit)
            }
            other => Err(format!(
                "{} is {}, which is neither attached nor worn",
                item.show(),
                inventory::type_phrase(other)
            )),
        }
    }

    /// The first round trip of `detach` of an attachment point: what is
    /// on it, and the job for their names, for the answer and the log.
    fn ask_point(
        &mut self,
        point: u8,
        grid: Option<&mut (dyn Grid + '_)>,
        deadline: Instant,
    ) -> Result<(Vec<Uuid>, rt::Receiver<JobAnswer>), String> {
        let grid = grid.ok_or(NOT_CONNECTED)?;
        let items: Vec<Uuid> = grid
            .attached()
            .iter()
            .filter(|(_, on)| *on == point)
            .map(|(item, _)| *item)
            .collect();
        if items.is_empty() {
            return Err(format!("nothing is attached to {}", inventory::point_name(point)));
        }
        let wait = self.ask_inventory(Whose::Command, grid, What::Items(items.clone()), deadline)?;
        Ok((items, wait))
    }

    /// `detach` of a point once the names of `items` are known, as the
    /// inventory `found` them: detaches what no restriction holds. Gives
    /// the wait for those to go, and what a restriction kept on.
    fn detach_point(
        &mut self,
        origin: Origin,
        point: u8,
        items: Vec<Uuid>,
        found: &[Item],
        grid: &mut (dyn Grid + '_),
        now: Instant,
    ) -> Result<(rt::Receiver<Gone>, Option<String>), String> {
        // What is on the point may have changed while the grid was asked.
        let attached = grid.attached();
        let still: Vec<Uuid> = items.into_iter().filter(|item| attached.contains(&(*item, point))).collect();
        if still.is_empty() {
            return Err(format!("nothing is attached to {}", inventory::point_name(point)));
        }
        // An item the inventory did not describe goes by its id.
        let described = |id: Uuid| {
            let described = found.iter().find(|item| item.id == id).cloned();
            described.unwrap_or(Item { id, ..Item::default() })
        };
        // What a restriction holds on the point stays there.
        let (mut free, mut held) = (Vec::new(), Vec::new());
        for id in still {
            match origin.limits(grid.restrictions()).detach(point, &grid.attachment_prims(id)) {
                Ok(()) => free.push(id),
                Err(refusal) => held.push((described(id), refusal)),
            }
        }
        let kept = held.first().map(|(_, refusal)| {
            let stayed: Vec<Item> = held.iter().map(|(item, _)| item.clone()).collect();
            format!("{} stayed on: {}", names(&stayed), origin.refused(refusal.clone()))
        });
        if free.is_empty() {
            return Err(kept.unwrap_or_default());
        }
        let mut waiting = Vec::new();
        for id in free {
            grid.detach(id, now)?;
            waiting.push(described(id));
        }
        crate::info!(
            "{}: detaching {} from {}",
            origin.tag(),
            names(&waiting),
            inventory::point_name(point)
        );
        Ok((self.wait_detach(origin, waiting), kept))
    }

    /// The first round trip of `detach` of a kind of clothing: the checks,
    /// and the job that takes off every piece of it.
    fn ask_take_off(
        &mut self,
        origin: Origin,
        kind: u8,
        grid: Option<&mut (dyn Grid + '_)>,
        deadline: Instant,
    ) -> Result<rt::Receiver<JobAnswer>, String> {
        if inventory::is_body_part(kind) {
            return Err(keeps_body_part(kind));
        }
        let grid = grid.ok_or(NOT_CONNECTED)?;
        if !grid.outfit_service() {
            return Err(inventory::NO_OUTFIT_SERVICE.to_string());
        }
        let allowed = origin.limits(grid.restrictions()).unwear(kind);
        allowed.map_err(|refusal| origin.refused(refusal))?;
        crate::info!("{}: taking off every {} the avatar wears", origin.tag(), inventory::kind_name(kind));
        self.ask_inventory(Whose::Command, grid, What::TakeOff(Clothes::Kind(kind)), deadline)
    }

    /// A `detach` of `origin` waits for `waiting` to go from the avatar.
    fn wait_detach(&mut self, origin: Origin, waiting: Vec<Item>) -> rt::Receiver<Gone> {
        let (end, wait) = rt::oneshot();
        self.detaching.push(Detaching {
            origin,
            waiting,
            gone: Vec::new(),
            stuck: Vec::new(),
            end,
        });
        wait
    }

    /// The inventory worker answered job `id`: the command that waited for
    /// it goes on. An answer nobody waits for any more is ignored.
    pub fn inventory_answer<G: Grid>(&mut self, id: u64, result: Result<Outcome, Failed>, mut grid: Option<&mut G>, now: Instant) {
        self.inventory_answered(id, result, grid.as_deref_mut(), now);
        // The task that waited for it goes on, with the grid.
        self.run(grid, now);
    }

    fn inventory_answered<G: Grid>(&mut self, id: u64, result: Result<Outcome, Failed>, grid: Option<&mut G>, now: Instant) {
        if self.outfit == OutfitRead::Reading(id) {
            self.outfit_listed(result, grid, now);
            return;
        }
        if let Some(what) = self.notes.remove(&id) {
            match result {
                Ok(_) => crate::debug!("Current Outfit folder: {what}"),
                Err(Failed::Reason(reason)) => crate::info!("Current Outfit folder not updated ({what}): {reason}"),
                Err(Failed::TimedOut) => crate::info!("Current Outfit folder not updated ({what}): the grid did not answer in time"),
            }
            return;
        }
        if let Some(wait) = self.jobs.remove(&id) {
            // The command goes on in the drive that follows.
            let _ = wait.end.send(JobAnswer::Answered(result));
        }
    }

    /// Attaches an item the inventory has described, for a command of
    /// `origin`: to `point`, or where the simulator puts it, which is
    /// where it was last. Gives the wait for the object to show.
    fn attach(
        &mut self,
        origin: Origin,
        item: Item,
        point: Option<u8>,
        grid: &mut (dyn Grid + '_),
        now: Instant,
    ) -> Result<rt::Receiver<Shown>, String> {
        if item.asset_type != inventory::ASSET_OBJECT {
            return Err(format!(
                "{} is {}, not an object",
                item.show(),
                inventory::type_phrase(item.asset_type)
            ));
        }
        if let Some((_, on)) = grid.attached().iter().find(|(attached, _)| *attached == item.id) {
            return Err(format!("{} is attached to {} already", item.show(), inventory::point_name(*on)));
        }
        // Without a point named, the object goes where it was last.
        let goes_to = point.or(Some(item.subtype()).filter(|last| *last != 0));
        let allowed = origin.limits(grid.restrictions()).attach(goes_to);
        allowed.map_err(|refusal| origin.refused(refusal))?;
        grid.attach(&item, point.unwrap_or(0), now)?;
        let place = point.map_or("the point it was last on".to_string(), inventory::point_name);
        crate::info!("control: attaching {} to {place}", item.show());
        // The command's answer is now what this item's arrival is for.
        self.restoring.retain(|restoring| restoring.id != item.id);
        self.gave_up.retain(|gave_up| gave_up.id != item.id);
        let (same, others) = std::mem::take(&mut self.attaching)
            .into_iter()
            .partition(|earlier| earlier.item.id == item.id);
        self.attaching = others;
        for earlier in same {
            let _ = earlier.end.send(Shown::Superseded);
        }
        let (end, wait) = rt::oneshot();
        self.attaching.push(AttachWait { item, alert: None, end });
        Ok(wait)
    }

    /// `wear` once its item is found: an object is attached as `attach`
    /// attaches one without a body part; clothing and body parts are put
    /// on by a second job, with the command's deadline.
    fn put_on(
        &mut self,
        origin: Origin,
        item: Item,
        deadline: Instant,
        grid: Option<&mut (dyn Grid + '_)>,
        now: Instant,
    ) -> Result<Wearing, String> {
        let grid = grid.ok_or(NOT_CONNECTED)?;
        match item.asset_type {
            inventory::ASSET_OBJECT => self.attach(origin, item, None, grid, now).map(Wearing::Object),
            inventory::ASSET_CLOTHING | inventory::ASSET_BODY_PART => {
                if !grid.outfit_service() {
                    return Err(inventory::NO_OUTFIT_SERVICE.to_string());
                }
                let replaces = item.asset_type == inventory::ASSET_BODY_PART;
                let allowed = origin.limits(grid.restrictions()).wear(item.subtype(), replaces);
                allowed.map_err(|refusal| origin.refused(refusal))?;
                crate::info!("control: wearing {}", item.show());
                self.ask_inventory(Whose::Command, grid, What::Wear(item), deadline)
                    .map(Wearing::Outfit)
            }
            other => Err(format!(
                "{} is {}, which cannot be worn",
                item.show(),
                inventory::type_phrase(other)
            )),
        }
    }

    /// Asks for a change to the Current Outfit folder that nobody waits
    /// for: where the grid keeps that folder, viewers expect it to say
    /// what is attached.
    fn note<G: Grid>(&mut self, grid: Option<&mut G>, what: What, text: String, now: Instant) {
        let Some(grid) = grid.filter(|grid| grid.outfit_service()) else {
            return;
        };
        self.job_ids += 1;
        match grid.inventory(self.job_ids, now + inventory::LIMIT, what) {
            Ok(()) => {
                self.notes.insert(self.job_ids, text);
            }
            Err(reason) => crate::info!("Current Outfit folder not updated ({text}): {reason}"),
        }
    }

    /// The simulator shows the object of `item` on the avatar. Returns
    /// whether the bot asked for it, by a command or to restore it; the
    /// log then has its line already.
    pub fn attached<G: Grid>(&mut self, item: Uuid, point: u8, mut grid: Option<&mut G>, now: Instant) -> bool {
        // The touches that waited for it go on first, with the grid.
        let (shown, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.attach_waits)
            .into_iter()
            .partition(|wait| wait.item == item);
        self.attach_waits = waiting;
        if !shown.is_empty() {
            for wait in shown {
                let _ = wait.end.send(AttachEnd::On);
            }
            self.run(grid.as_deref_mut(), now);
        }
        let (done, attaching): (Vec<_>, Vec<_>) = std::mem::take(&mut self.attaching).into_iter().partition(|a| a.item.id == item);
        self.attaching = attaching;
        let Some(attach) = done.into_iter().next() else {
            let on = inventory::point_name(point);
            if let Some(index) = self.restoring.iter().position(|restoring| restoring.id == item) {
                // The link is what asked for it: nothing to add.
                let restored = self.restoring.remove(index);
                self.tell(format!("attachment: restored {} to {on}", restored.show()));
                return true;
            }
            if let Some(index) = self.gave_up.iter().position(|gave_up| gave_up.id == item) {
                let late = self.gave_up.remove(index);
                self.tell(format!("attachment: {} arrived late, on {on}", late.show()));
                let what = format!("adding {}", late.show());
                self.note(grid, What::Link(late), what, now);
                return true;
            }
            return false;
        };
        let _ = attach.end.send(Shown::On(point));
        // The command is answered before the folder is brought up to date.
        self.run(grid.as_deref_mut(), now);
        let what = format!("adding {}", attach.item.show());
        self.note(grid, What::Link(attach.item), what, now);
        true
    }

    /// The simulator did not show the object in time.
    pub fn attach_failed(&mut self, item: Uuid) {
        let (failed, attaching): (Vec<_>, Vec<_>) = std::mem::take(&mut self.attaching).into_iter().partition(|a| a.item.id == item);
        self.attaching = attaching;
        if let Some(index) = self.restoring.iter().position(|restoring| restoring.id == item) {
            let lost = self.restoring.remove(index);
            let limit = ATTACH_LIMIT.as_secs();
            self.tell(format!(
                "attachment: the simulator did not restore {} within {limit} s",
                lost.show()
            ));
        }
        if let Some(attach) = failed.first() {
            // It may still come: its link is owed then.
            self.gave_up.retain(|gave_up| gave_up.id != item);
            if self.gave_up.len() == MAX_GAVE_UP {
                self.gave_up.remove(0);
            }
            self.gave_up.push(attach.item.clone());
        }
        for attach in failed {
            let _ = attach.end.send(Shown::NotInTime(attach.alert));
        }
        self.drive(None, None);
    }

    /// The simulator sent text for the user to read: it may be why an
    /// attach that is waiting will not happen.
    pub fn alert(&mut self, message: &str) {
        for attach in &mut self.attaching {
            attach.alert = Some(message.to_string());
        }
    }

    /// The object of `item` is gone from the avatar. Returns whether a
    /// command of the bot's took it off.
    pub fn detached<G: Grid>(&mut self, item: Uuid, mut grid: Option<&mut G>, now: Instant) -> bool {
        let mut ours = None;
        for detach in &mut self.detaching {
            if let Some(index) = detach.waiting.iter().position(|waiting| waiting.id == item) {
                let gone = detach.waiting.remove(index);
                crate::info!("{}: {} is detached", detach.origin.tag(), gone.show());
                ours = Some(gone.show());
                detach.gone.push(gone);
            }
        }
        self.settle_detaches();
        // The commands are answered before the folder is brought up to date.
        self.run(grid.as_deref_mut(), now);
        match ours {
            Some(shown) => {
                self.note(grid, What::Unlink(item), format!("removing {shown}"), now);
                true
            }
            None => false,
        }
    }

    /// The simulator did not take the object off in time.
    pub fn detach_failed(&mut self, item: Uuid) {
        for detach in &mut self.detaching {
            if let Some(index) = detach.waiting.iter().position(|waiting| waiting.id == item) {
                detach.stuck.push(detach.waiting.remove(index));
            }
        }
        self.settle_detaches();
        self.drive(None, None);
    }

    /// Ends the waits of the `detach` commands that have nothing left to
    /// wait for.
    fn settle_detaches(&mut self) {
        let (settled, detaching): (Vec<_>, Vec<_>) = std::mem::take(&mut self.detaching).into_iter().partition(|d| d.waiting.is_empty());
        self.detaching = detaching;
        for detach in settled {
            let gone = Gone::Settled {
                gone: detach.gone,
                stuck: detach.stuck,
            };
            let _ = detach.end.send(gone);
        }
    }

    // ------------------------------------- restoring attachments after login

    /// The avatar has entered a region. Until the Current Outfit folder
    /// has been compared with the avatar once since the login, that is
    /// due `RESTORE_DELAY` from now: the new simulator has yet to show
    /// what is attached. The folder itself is read at the first entry
    /// after the login, so that the bot can tell when the simulator has
    /// shown all it lists.
    pub fn entered_region(&mut self, now: Instant) {
        if self.compare != Compare::Compared {
            self.compare = Compare::Due(now + RESTORE_DELAY);
        }
        if self.outfit == OutfitRead::Idle {
            self.outfit = match self.restore_on {
                true => OutfitRead::Due(now),
                false => OutfitRead::Unlisted,
            };
        }
    }

    /// Reads the Current Outfit folder, and compares it with the avatar,
    /// when the time has come for each. For the main loop, beside `tick`.
    pub fn restore_due<G: Grid>(&mut self, mut grid: Option<&mut G>, now: Instant) {
        if let OutfitRead::Due(at) = self.outfit {
            if now >= at {
                self.read_outfit(grid.as_deref_mut(), now);
            }
        }
        if let Compare::Due(at) = self.compare {
            if now >= at {
                self.compare_outfit(grid.as_deref_mut(), now);
            }
        }
        self.outfit_check(grid, now);
    }

    /// Asks for the Current Outfit folder's objects.
    fn read_outfit<G: Grid>(&mut self, grid: Option<&mut G>, now: Instant) {
        let Some(grid) = grid.filter(|grid| grid.ready()) else {
            // Between regions, or the simulator has not said yet what it
            // offers.
            self.outfit = OutfitRead::Due(now + RESTORE_RETRY);
            return;
        };
        if !grid.outfit_service() {
            // The folder is not kept here, so it says nothing.
            self.outfit = OutfitRead::Unlisted;
            return;
        }
        self.job_ids += 1;
        match grid.inventory(self.job_ids, now + inventory::LIMIT, What::OutfitObjects) {
            Ok(()) => self.outfit = OutfitRead::Reading(self.job_ids),
            Err(reason) => {
                self.outfit = OutfitRead::Unlisted;
                self.tell(format!("attachments not restored: {reason}"));
            }
        }
    }

    /// The Current Outfit folder's objects are known, or the folder
    /// could not be read. The comparison is made now where it is due.
    fn outfit_listed<G: Grid>(&mut self, result: Result<Outcome, Failed>, mut grid: Option<&mut G>, now: Instant) {
        self.outfit = match result {
            Ok(Outcome::Items(listed)) => OutfitRead::Listed(listed),
            Ok(_) => OutfitRead::Unlisted,
            Err(Failed::Reason(reason)) => {
                self.tell(format!("attachments not restored: {reason}"));
                OutfitRead::Unlisted
            }
            Err(Failed::TimedOut) => {
                self.tell("attachments not restored: the grid did not answer in time".to_string());
                OutfitRead::Unlisted
            }
        };
        if let Compare::Due(at) = self.compare {
            if now >= at {
                self.compare_outfit(grid.as_deref_mut(), now);
            }
        }
        self.outfit_check(grid, now);
    }

    /// Compares the folder with the avatar, once it is known: asks the
    /// simulator for the objects it lists that are not on the avatar.
    fn compare_outfit<G: Grid>(&mut self, grid: Option<&mut G>, now: Instant) {
        let listed = match &self.outfit {
            OutfitRead::Listed(listed) => listed.clone(),
            OutfitRead::Unlisted => {
                self.compare = Compare::Compared;
                return;
            }
            // Compared when the folder's answer comes.
            OutfitRead::Idle | OutfitRead::Due(_) | OutfitRead::Reading(_) => return,
        };
        let Some(grid) = grid.filter(|grid| grid.ready()) else {
            // Between regions: what is attached is not known.
            self.compare = Compare::Due(now + RESTORE_RETRY);
            return;
        };
        self.compare = Compare::Compared;
        let attached = grid.attached();
        let missing: Vec<Item> = listed
            .iter()
            .filter(|item| !attached.iter().any(|(on, _)| *on == item.id))
            .filter(|item| !self.attaching.iter().any(|attach| attach.item.id == item.id))
            .cloned()
            .collect();
        if missing.is_empty() {
            crate::debug!(
                "attachments: all {} objects of the Current Outfit folder are on the avatar",
                listed.len()
            );
            return;
        }
        for item in missing {
            // What an `attach` would be refused for is left off.
            let goes_to = Some(item.subtype()).filter(|last| *last != 0);
            if let Err(refusal) = Origin::Bot.limits(grid.restrictions()).attach(goes_to) {
                self.tell(format!("attachment: {} not restored: {}", item.show(), refusal.short()));
                continue;
            }
            match grid.attach(&item, 0, now) {
                Ok(()) => {
                    self.tell(format!(
                        "attachment: restoring {}, listed in the Current Outfit folder and not on the avatar",
                        item.show()
                    ));
                    self.gave_up.retain(|gave_up| gave_up.id != item.id);
                    self.restoring.push(item);
                }
                Err(reason) => self.tell(format!("attachment: {} not restored: {reason}", item.show())),
            }
        }
    }

    /// Whether the avatar now wears what it is going to wear after the
    /// login: every object the folder lists is shown, or the restore of
    /// the missing ones has ended, or, without the folder, the time to
    /// compare has come. Once per login; the bot takes it with
    /// `take_outfit_complete`.
    pub fn outfit_check<G: Grid>(&mut self, grid: Option<&mut G>, _now: Instant) {
        if self.outfit_told {
            return;
        }
        let complete = match &self.outfit {
            OutfitRead::Listed(listed) => {
                let Some(grid) = grid.filter(|grid| grid.ready()) else {
                    return;
                };
                let attached = grid.attached();
                // An object a command attaches is not shown until it is.
                let shown = |item: &Item| {
                    attached.iter().any(|(on, _)| *on == item.id) && !self.attaching.iter().any(|attach| attach.item.id == item.id)
                };
                let missing: Vec<Uuid> = listed.iter().filter(|item| !shown(item)).map(|item| item.id).collect();
                let waited = |item: &Item| {
                    self.restoring.iter().any(|restoring| restoring.id == item.id)
                        || self.attaching.iter().any(|attach| attach.item.id == item.id)
                };
                let ended = self.compare == Compare::Compared && !listed.iter().any(waited);
                match missing.is_empty() || ended {
                    true => OutfitComplete { missing, compared: true },
                    false => return,
                }
            }
            OutfitRead::Unlisted if self.compare == Compare::Compared => OutfitComplete {
                missing: Vec::new(),
                compared: false,
            },
            _ => return,
        };
        match (complete.compared, complete.missing.len()) {
            (false, _) => crate::debug!("attachments: the time to compare has come, without the Current Outfit folder"),
            (true, 0) => crate::info!("attachments: everything the Current Outfit folder lists is on the avatar"),
            (true, count) => crate::info!("attachments: {count} objects the Current Outfit folder lists are not on the avatar"),
        }
        self.outfit_told = true;
        self.outfit_complete = Some(complete);
    }

    /// The outfit found complete since the last call, for the bot to fire
    /// `attachments_restored`.
    pub fn take_outfit_complete(&mut self) -> Option<OutfitComplete> {
        self.outfit_complete.take()
    }

    /// The avatar is on another simulator: what was asked of the old
    /// one's inventory service will not be used.
    pub fn simulator_changed(&mut self) {
        self.fail_jobs("the avatar changed simulator while the inventory was being read");
        // The answer of the old one is dropped: the folder is read again
        // at the next region entry.
        if let OutfitRead::Reading(_) = self.outfit {
            self.outfit = OutfitRead::Idle;
        }
        // The objects a scan waited for stayed behind too.
        self.fail_scans("the avatar left the region");
        // The scripts that asked for permissions stayed behind.
        self.requests.clear_scripts();
        self.undecided.retain(|waiting| !matches!(waiting.request.ask, Ask::Script { .. }));
    }

    fn fail_jobs(&mut self, reason: &str) {
        // Refused here kind by kind, as ever: the commands, the requests
        // being answered, which wait again, and the offers of friendship;
        // then what comes after the inventory.
        self.end_jobs(Whose::Command, |_| Some(JobAnswer::Dropped(reason.to_string())));
        self.drive(None, None);
        self.notes.clear();
        for whose in [Whose::Request, Whose::Friendship] {
            self.end_jobs(whose, |_| Some(JobAnswer::Dropped(reason.to_string())));
            self.drive(None, None);
        }
    }

    /// The first round trip of `avatar`: reads `to`, and settles it when
    /// it is a UUID or a name the bot has resolved before; otherwise
    /// starts the search for the name, or joins the one under way, and
    /// gives the wait for its end.
    fn look_up(&mut self, to: &str, grid: Option<&mut (dyn Grid + '_)>, now: Instant) -> Result<Lookup, String> {
        let recipient = parse_recipient(to)?;
        let grid = grid.ok_or(NOT_CONNECTED)?;
        let name = match recipient {
            Recipient::Id(id) => return Ok(Lookup::Known(id, String::new())),
            Recipient::Name(name) => name,
        };
        if let Some((id, proper)) = self.known.get(&name).cloned() {
            return Ok(Lookup::Known(id, proper));
        }
        let query = self.search(&name, grid, now)?;
        let (end, wait) = rt::oneshot();
        self.lookups.push(NameWait {
            query,
            name,
            deadline: now + LOOKUP_LIMIT,
            end,
        });
        Ok(Lookup::Searching(wait))
    }

    /// The search for `name` (lower case): the one under way for another
    /// command or for a handler, or one started now.
    fn search<G: Grid + ?Sized>(&mut self, name: &str, grid: &mut G, now: Instant) -> Result<Uuid, String> {
        if let Some(same) = self.lookups.iter().find(|wait| wait.name == name) {
            return Ok(same.query);
        }
        // A handler's search that may still be answered.
        self.searching.retain(|(_, _, started)| now < *started + LOOKUP_LIMIT);
        if let Some((query, ..)) = self.searching.iter().find(|(_, searched, _)| searched == name) {
            return Ok(*query);
        }
        self.queries += 1;
        let query = Uuid::from_u128(self.queries);
        grid.find_avatar(query, search_text(name), now)?;
        Ok(query)
    }

    /// The search for `name` (lower case) a handler's lookup of an avatar
    /// waits for: the one under way for a command or another lookup, or
    /// one started now, which a command for the same name joins. The
    /// answer comes to `avatars_found`, as for a command.
    pub fn search_for<G: Grid + ?Sized>(&mut self, name: &str, grid: &mut G, now: Instant) -> Result<Uuid, String> {
        let query = self.search(name, grid, now)?;
        let known = self.searching.iter().any(|(searching, ..)| *searching == query);
        if !known && !self.lookups.iter().any(|wait| wait.query == query) {
            self.searching.push((query, name.to_string(), now));
        }
        Ok(query)
    }

    /// The avatar a command resolved `name` (lower case) to: its UUID and
    /// its name as the grid spells it.
    pub fn resolved(&self, name: &str) -> Option<(Uuid, String)> {
        self.known.get(name).cloned()
    }

    /// Remembers what `name` (lower case) resolved to for a handler, so
    /// that a command for it asks nothing.
    pub fn remember(&mut self, name: &str, id: Uuid, proper: &str) {
        self.known.insert(name.to_string(), (id, proper.to_string()));
    }

    /// Ends the waits for a name that `ends` picks, each with what it
    /// gives for it.
    fn end_lookups(&mut self, ends: impl FnMut(&NameWait) -> Option<NameEnd>) {
        end_waits(&mut self.lookups, ends);
    }

    /// `im` once its avatar is known: the restrictions, the message, and
    /// the message kept for whoever hands it on.
    fn im_to(
        &mut self,
        origin: Origin,
        grid: Option<&mut (dyn Grid + '_)>,
        (id, name): (Uuid, String),
        text: String,
        auto: bool,
        now: Instant,
    ) -> Result<Done, String> {
        let grid = grid.ok_or(NOT_CONNECTED)?;
        let allowed = origin.limits(grid.restrictions()).im(id, self.talking.contains(&id));
        allowed.map_err(|refusal| origin.refused(refusal))?;
        match auto {
            true => grid.autoresponse(id, &text, now)?,
            false => grid.instant_message(id, &text, now)?,
        }
        self.talking.insert(id);
        let who = whom(id, &name);
        self.sent.push(SentIm {
            to: id,
            name,
            text,
            auto,
            by: origin.sent_by(),
        });
        Ok(Done::Answer(Some(format!("sent to {who}"))))
    }

    /// `requesttp` once its avatar is known.
    fn request_tp(
        &mut self,
        origin: Origin,
        grid: Option<&mut (dyn Grid + '_)>,
        id: Uuid,
        name: &str,
        message: &str,
        now: Instant,
    ) -> Result<Done, String> {
        let grid = grid.ok_or(NOT_CONNECTED)?;
        let who = whom(id, name);
        grid.request_teleport(id, message, now)?;
        self.asked.insert(id, (now, origin == Origin::Exempt));
        // No teleport yet, but the avatar is on its way: the bot stops
        // holding its place as for one.
        self.moved_by(origin, MoveKind::Tp, None, None);
        crate::info!("control: asked {who} for a teleport");
        Ok(Done::Answer(Some(format!("asked {who} for a teleport"))))
    }

    /// `sendtp` once its avatar is known.
    fn send_tp(&mut self, grid: Option<&mut (dyn Grid + '_)>, id: Uuid, name: &str, message: String, now: Instant) -> Result<Done, String> {
        let grid = grid.ok_or(NOT_CONNECTED)?;
        let who = whom(id, name);
        let message = match message.is_empty() {
            true => format!("Join me in {}", grid.region().ok_or(NOT_CONNECTED)?),
            false => message,
        };
        grid.offer_teleport(id, &message, now)?;
        crate::info!("control: offered {who} a teleport");
        // What that avatar asked for is answered with it.
        if let Some(asked) = self.requests.forget_tp_request(id) {
            self.tell(format!("{}: answered with the offer", asked.describe()));
        }
        Ok(Done::Answer(Some(format!("offered {who} a teleport"))))
    }

    /// `profile` once its avatar is known: asks the grid for the profile
    /// and the name service for the names, and gives the wait for its
    /// first turn.
    fn ask_for_profile(
        &mut self,
        grid: Option<&mut (dyn Grid + '_)>,
        id: Uuid,
        now: Instant,
    ) -> Result<rt::Receiver<Turn<Option<Profile>>>, String> {
        grid.ok_or(NOT_CONNECTED)?.ask_profile(id, now)?;
        self.named(id);
        let (end, wait) = rt::oneshot();
        self.profiles.push(ProfileWait { id, profile: None, end });
        self.scan_poll = Some(now);
        Ok(wait)
    }

    /// A look of a `profile` of the avatar `id`, resolved by `name`, with
    /// the profile that has come: answers it once the names are known or
    /// its time is up, refuses it when its time is up without a profile;
    /// or gives the wait for its next turn, with the profile kept.
    fn look_profile(
        &mut self,
        (id, name): (Uuid, &str),
        profile: Option<Profile>,
        grid: Option<&mut (dyn Grid + '_)>,
        deadline: Instant,
        reply: &Sender<Response>,
        now: Instant,
    ) -> Option<rt::Receiver<Turn<Option<Profile>>>> {
        let Some(grid) = grid else {
            refuse(CONTROL, "profile", reply, NOT_CONNECTED.to_string());
            return None;
        };
        let named = self.owners.contains_key(&id);
        let late = now >= deadline;
        let who = match self.owners.get(&id) {
            Some(Some(names)) => whom(id, &names.legacy),
            _ => whom(id, name),
        };
        match profile {
            Some(profile) if named || late => {
                let names = self.owners.get(&id).and_then(Option::as_ref);
                let friends = grid.friends();
                let text = crate::profile::text(&profile, names, friends.is_friend(id), friends.sees_online(id));
                self.tell(format!("{CONTROL}: profile of {who}"));
                let _ = reply.send(Response::Ok(Some(text)));
                None
            }
            None if late => {
                let reason = format!(
                    "the grid did not answer for the profile of {who} within {} s",
                    LOOKUP_LIMIT.as_secs()
                );
                refuse(CONTROL, "profile", reply, reason);
                None
            }
            profile => {
                let (end, wait) = rt::oneshot();
                self.profiles.push(ProfileWait { id, profile, end });
                Some(wait)
            }
        }
    }

    /// `addfriend` once its avatar is known: the checks, and the question
    /// for the Calling Cards folder its offer names, as a viewer's does.
    fn befriend(
        &mut self,
        grid: Option<&mut (dyn Grid + '_)>,
        id: Uuid,
        name: String,
        text: String,
        now: Instant,
    ) -> Result<FriendOffer, String> {
        let grid = grid.ok_or(NOT_CONNECTED)?;
        if id == grid.own_id() {
            return Err("the avatar cannot be its own friend".to_string());
        }
        if grid.friends().is_friend(id) {
            return Err(format!("{} is a friend already", whom(id, &name)));
        }
        let text = match text.is_empty() {
            true => FRIEND_TEXT.to_string(),
            false => text,
        };
        let what = What::FolderOfType(inventory::ASSET_CALLING_CARD);
        let folder = self.ask_inventory(Whose::Friendship, grid, what, now + inventory::LIMIT)?;
        Ok(FriendOffer {
            to: id,
            name,
            text,
            folder,
        })
    }

    /// The grid answered a lookup: the commands that waited for it go on.
    /// Returns the instant messages sent.
    pub fn avatars_found<G: Grid>(
        &mut self,
        query: Uuid,
        avatars: &[(Uuid, String)],
        mut grid: Option<&mut G>,
        now: Instant,
    ) -> Vec<SentIm> {
        self.money_found(query, avatars, grid.as_deref_mut(), now);
        self.inviter_found(query, avatars, grid.as_deref_mut(), now);
        self.searching.retain(|(searched, ..)| *searched != query);
        // The tasks that waited for it, in the order they were given. A
        // name is remembered only with a grid to use it on.
        let connected = grid.is_some();
        let known = &mut self.known;
        let ends = |wait: &NameWait| {
            if wait.query != query {
                return None;
            }
            Some(match exact_match(&wait.name, avatars) {
                Some((id, proper)) => {
                    if connected {
                        known.insert(wait.name.clone(), (*id, proper.clone()));
                    }
                    NameEnd::Found(*id, proper.clone())
                }
                None => NameEnd::Nobody,
            })
        };
        end_waits(&mut self.lookups, ends);
        self.run(grid, now);
        std::mem::take(&mut self.sent)
    }

    /// A lookup came to nothing: fails the commands that waited for it.
    pub fn lookup_failed(&mut self, query: Uuid, reason: &str) {
        self.money_lookup_failed(query, reason);
        self.inviter_lookup_failed(query);
        self.searching.retain(|(searched, ..)| *searched != query);
        self.end_lookups(|wait| (wait.query == query).then(|| NameEnd::Failed(reason.to_string())));
        self.drive(None, None);
    }

    /// Fails the commands whose lookup has gone unanswered for too long.
    pub fn tick(&mut self, now: Instant) {
        // Refused here, before what the inventory did not answer, as ever.
        self.end_lookups(|wait| (now >= wait.deadline).then_some(NameEnd::TimedOut));
        self.drive(None, Some(now));
        let (late, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.attach_waits)
            .into_iter()
            .partition(|wait| now >= wait.deadline);
        self.attach_waits = waiting;
        for wait in late {
            let _ = wait.end.send(AttachEnd::NotAttached);
            self.drive(None, Some(now));
        }
        // The worker answers by the deadline; this is for one that does not.
        let given_up = |wait: &InventoryWait| (now >= wait.deadline + JOB_GRACE).then_some(JobAnswer::GivenUp);
        // Refused kind by kind, as ever: the commands, the requests being
        // answered, the offers of friendship.
        for whose in [Whose::Command, Whose::Request, Whose::Friendship] {
            self.end_jobs(whose, given_up);
            self.drive(None, Some(now));
        }
    }

    /// The session is gone, and with it any answer the commands waited for
    /// and every teleport offer made to it.
    pub fn session_lost(&mut self) {
        self.money_lost();
        self.groups_lost();
        self.dialogs.session_ended();
        // Refused here, before the sits and the teleports, as ever.
        self.end_lookups(|_| Some(NameEnd::Lost));
        self.searching.clear();
        self.drive(None, None);
        self.sit_slot.send(SitEnd::Lost);
        self.teleport.send(TeleportEnd::Lost);
        self.drive(None, None);
        // Refused here, one at a time, the touches the simulator
        // connection held before those that looked, as ever.
        for (_, end) in std::mem::take(&mut self.touches) {
            let _ = end.send(TouchEnd::Lost);
            self.drive(None, None);
        }
        for (_, looked) in std::mem::take(&mut self.looking) {
            let _ = looked.send(Looked::Lost);
            self.drive(None, None);
        }
        for wait in std::mem::take(&mut self.attach_waits) {
            let _ = wait.end.send(AttachEnd::Lost);
            self.drive(None, None);
        }
        for (_, looked) in std::mem::take(&mut self.sit_looks) {
            let _ = looked.send(Looked::Lost);
        }
        self.drive(None, None);
        self.fail_jobs("the session was lost");
        self.fail_scans("the session was lost");
        for end in std::mem::take(&mut self.friend_lists) {
            self.end_turn(end, "the session was lost");
        }
        self.scan_poll = None;
        self.owner_lookups.clear();
        for attach in std::mem::take(&mut self.attaching) {
            let _ = attach.end.send(Shown::Lost);
        }
        // Refused here, before the detaches, as ever.
        self.drive(None, None);
        for detach in std::mem::take(&mut self.detaching) {
            let _ = detach.end.send(Gone::Lost);
        }
        self.drive(None, None);
        // The next login reads and compares anew, owes this one's attaches
        // nothing, and finds its own outfit complete.
        self.outfit = OutfitRead::Idle;
        self.compare = Compare::Idle;
        self.outfit_told = false;
        self.outfit_complete = None;
        self.restoring.clear();
        self.gave_up.clear();
        // Nothing that waited can be answered through another session.
        self.requests.clear();
        self.undecided.clear();
        self.wanted_names.clear();
        // The conversations were this session's.
        self.talking.clear();
    }

    /// When `tick` next has something to do.
    pub fn next_deadline(&self) -> Option<Instant> {
        let lookups = self.lookups.iter().map(|wait| wait.deadline);
        let jobs = self.jobs.values().map(|wait| wait.deadline + JOB_GRACE);
        let undecided = self.undecided.iter().map(|waiting| waiting.deadline);
        let attaches = self.attach_waits.iter().map(|wait| wait.deadline);
        let read = match self.outfit {
            OutfitRead::Due(at) => Some(at),
            _ => None,
        };
        let compare = match self.compare {
            // A folder that is not known yet is compared when it is.
            Compare::Due(at) if matches!(self.outfit, OutfitRead::Listed(_) | OutfitRead::Unlisted) => Some(at),
            _ => None,
        };
        let restore = read.into_iter().chain(compare).min();
        let scans = self.scan_poll;
        let money = self.money_deadline();
        let groups = self.groups_deadline();
        let tasks = self.mailbox.earliest();
        lookups
            .chain(tasks)
            .chain(groups)
            .chain(jobs)
            .chain(undecided)
            .chain(attaches)
            .chain(restore)
            .chain(scans)
            .chain(money)
            .min()
    }

    // ------------------------------------------- what the session reports

    /// The avatar is seated on `object`.
    pub fn seated(&mut self, object: Uuid) {
        self.sit_slot.send(SitEnd::Seated(object));
        self.drive(None, None);
    }

    /// A sit came to nothing. Returns whose command was waiting for it,
    /// if one was. A handler's is answered and not logged: the handler
    /// says what it makes of it.
    pub fn sit_failed(&mut self, reason: &str) -> Option<Origin> {
        let origin = self.sit_slot.send(SitEnd::Failed(reason.to_string()));
        self.drive(None, None);
        origin
    }

    /// Whether a teleport is under way: one that a command, an accepted
    /// offer or RLV began has not arrived, failed, run out of time or
    /// ended with the session.
    pub fn teleporting(&self) -> bool {
        self.teleport.mark().is_some()
    }

    /// A teleport ended with the avatar in `region`.
    pub fn arrived(&mut self, region: &str) {
        self.teleport.send(TeleportEnd::Arrived(region.to_string()));
        self.drive(None, None);
    }

    /// A teleport came to nothing. Returns whose command was waiting for
    /// it, if one was; a handler's is answered and not logged.
    pub fn teleport_failed(&mut self, reason: &str) -> Option<Origin> {
        let origin = self.teleport.send(TeleportEnd::Failed(reason.to_string()));
        self.drive(None, None);
        origin
    }

    /// A touch that waited for its object went out.
    pub fn touched(&mut self, object: Uuid) {
        self.end_touches(object, || TouchEnd::Touched(object));
    }

    /// A touch gave up waiting for its object.
    pub fn touch_failed(&mut self, object: Uuid, reason: &str) {
        self.end_touches(object, || TouchEnd::Failed(reason.to_string()));
    }

    /// Ends the waits of the touches of `object` the simulator connection
    /// held, one at a time and in the order they began to wait.
    fn end_touches(&mut self, object: Uuid, end: impl Fn() -> TouchEnd) {
        let (ended, touches) = std::mem::take(&mut self.touches)
            .into_iter()
            .partition(|(wanted, _)| *wanted == object);
        self.touches = touches;
        for (_, sender) in ended {
            let _ = sender.send(end());
            self.drive(None, None);
        }
    }

    // --------------------------------------------- requests that wait

    /// A login succeeded: the page asks for the waiting requests again.
    pub fn requests_session_began(&mut self) {
        self.requests.session_began();
    }

    /// Whether the waiting requests the web interface shows have changed
    /// since this was last asked.
    pub fn take_requests_changed(&mut self) -> bool {
        self.requests.take_changed()
    }

    /// One line for every request that waits, oldest first, as `perms
    /// status` prints them after the rules.
    pub fn requests_status(&self) -> Vec<String> {
        self.requests.status()
    }

    /// `perms waiting`, which needs no grid. The rules are a handler's:
    /// `perms autoaccept`, `perms revoke` and `perms status` are answered
    /// there, and never get here from the control socket.
    fn perms(&mut self, request: PermsRequest) -> Result<Done, String> {
        match request {
            PermsRequest::Waiting => {
                let listing = self.requests.listing();
                Ok(Done::Answer((!listing.is_empty()).then_some(listing)))
            }
            PermsRequest::Autoaccept { .. } | PermsRequest::Revoke { .. } | PermsRequest::Status => {
                Err("not a command for the grid".to_string())
            }
        }
    }

    /// The part of `accept KIND [WHO]` up to its wait, for a command of
    /// `origin`: takes the request of that kind that came last, among
    /// those of `who` when one is named, and does what a viewer does when
    /// its user accepts the dialog, as far as it can before a teleport
    /// ends or a folder is known. Refused anywhere, the request is put
    /// back where it was. What is accepted here is written here.
    fn start_accept(
        &mut self,
        origin: Origin,
        kind: &str,
        who: Option<&str>,
        only: Option<&[perms::Kind]>,
        grid: Option<&mut (dyn Grid + '_)>,
        now: Instant,
    ) -> Result<(Answering, perms::Request), String> {
        let kind = parse_kind(kind)?;
        let who = who.map(perms::Who::parse).transpose()?;
        let grid = grid.ok_or(NOT_CONNECTED)?;
        let Some(request) = self.requests.take(kind, who.as_ref()) else {
            return Err(none_waits(kind, who.as_ref()));
        };
        // A restriction leaves the request waiting, as any other reason does.
        let barred = Commands::barred(&request, origin.limits(grid.restrictions()), grid.sitting());
        let answering = match barred {
            Some(refusal) => Err(origin.refused(refusal)),
            None => self.accepting(origin, &request, only, grid, now),
        };
        match answering {
            // It keeps its place among the waiting ones.
            Err(reason) => {
                self.requests.push(request);
                Err(reason)
            }
            // Said when the answer has gone out.
            Ok(folder @ Answering::Folder(_)) => Ok((folder, request)),
            Ok(answering) => {
                // A handler says in its own words what it accepted.
                if !origin.quiet() {
                    self.tell(format!("control: accept {kind}: {}: accepted", request.describe()));
                }
                Ok((answering, request))
            }
        }
    }

    /// Does what a viewer does when its user accepts the dialog of
    /// `request`, for a command of `origin`, as far as it can now.
    fn accepting(
        &mut self,
        origin: Origin,
        request: &perms::Request,
        only: Option<&[perms::Kind]>,
        grid: &mut (dyn Grid + '_),
        now: Instant,
    ) -> Result<Answering, String> {
        match &request.ask {
            Ask::Tp { lure, .. } => {
                grid.accept_teleport(*lure, now)?;
                self.moved_by(origin, MoveKind::Tp, None, None);
                Ok(Answering::Teleport(self.teleport.take(origin, TeleportEnd::Superseded)))
            }
            Ask::Script { .. } => Commands::grant(request, only, grid, now).map(Answering::Answered),
            // An invitation has its own command, which may pay its fee.
            Ask::Group { .. } => Err("an invitation is accepted with `accept group`".to_string()),
            // An offer, as `sendtp` without a message makes it.
            Ask::TpRequest { .. } => {
                let perms::Sender::Avatar { id, .. } = &request.sender else {
                    return Err("not an avatar's request".to_string());
                };
                let message = format!("Join me in {}", grid.region().ok_or(NOT_CONNECTED)?);
                grid.offer_teleport(*id, &message, now)?;
                Ok(Answering::Answered(format!("offered {} a teleport", request.sender)))
            }
            Ask::Inventory { asset_type, .. } => {
                let what = What::SystemFolder(*asset_type);
                self.ask_inventory(Whose::Request, grid, what, now + inventory::LIMIT)
                    .map(Answering::Folder)
            }
            // The answer names the folder for calling cards.
            Ask::Friend { .. } => {
                let what = What::FolderOfType(inventory::ASSET_CALLING_CARD);
                self.ask_inventory(Whose::Request, grid, what, now + inventory::LIMIT)
                    .map(Answering::Folder)
            }
        }
    }

    /// Grants a script's request what it asked for, or with `only` those
    /// of its permissions whose kinds are named; the answer's text, which
    /// names what was not granted too.
    fn grant<G: Grid + ?Sized>(
        request: &perms::Request,
        only: Option<&[perms::Kind]>,
        grid: &mut G,
        now: Instant,
    ) -> Result<String, String> {
        let Ask::Script {
            object,
            item,
            mask,
            experience,
        } = &request.ask
        else {
            return Err("not a script's request".to_string());
        };
        let granted = match (only, experience) {
            (None, _) => *mask,
            (Some(_), Some(_)) => {
                return Err("an experience is allowed whole: `accept` names no kinds for it".to_string());
            }
            (Some(kinds), None) => {
                let granted = *mask & perms::kind_bits(kinds);
                if granted == 0 {
                    return Err(format!(
                        "it grants nothing of the request, which asks for {}",
                        perms::script_kinds(*mask)
                            .map(|kinds| perms::kind_names(&kinds))
                            .unwrap_or_default()
                    ));
                }
                granted
            }
        };
        grid.grant_permissions(*object, *item, granted, now)?;
        Ok(match experience {
            // An experience is allowed whole: the script gets what it
            // asked for, as the mask came, and the grid remembers.
            Some(experience) => format!("allowed {experience} for {}", request.sender),
            None if granted == *mask => format!("granted {}: {}", request.sender, perms::permission_names(granted)),
            None => format!(
                "granted {}: {}; not granted: {}",
                request.sender,
                perms::permission_names(granted),
                perms::permission_names(*mask & !granted)
            ),
        })
    }

    /// The part of `decline KIND [WHO]` up to its wait: turns the request
    /// down that `accept` with the same words would accept, as a viewer
    /// does when its user declines, and forgets it. No restriction keeps
    /// a request from being declined. An inventory offer's answer names
    /// the Trash, which is asked for first. Refused anywhere, the request
    /// is put back where it was.
    fn start_decline(
        &mut self,
        origin: Origin,
        kind: &str,
        who: Option<&str>,
        grid: Option<&mut (dyn Grid + '_)>,
        now: Instant,
    ) -> Result<(Answering, perms::Request), String> {
        let kind = parse_kind(kind)?;
        let who = who.map(perms::Who::parse).transpose()?;
        let grid = grid.ok_or(NOT_CONNECTED)?;
        let Some(request) = self.requests.take(kind, who.as_ref()) else {
            return Err(none_waits(kind, who.as_ref()));
        };
        let sent = match (&request.ask, &request.sender) {
            (Ask::Tp { lure, .. }, perms::Sender::Avatar { id, .. }) => grid.decline_teleport(*id, *lure, now).map(|()| None),
            // A viewer sends nothing either.
            (Ask::TpRequest { .. }, _) => Ok(None),
            (Ask::Friend { transaction, .. }, perms::Sender::Avatar { id, .. }) => {
                grid.answer_friendship(*id, *transaction, Uuid::nil(), false, now).map(|()| None)
            }
            (Ask::Script { object, item, .. }, _) => grid.grant_permissions(*object, *item, 0, now).map(|()| None),
            (Ask::Inventory { .. }, _) => {
                let what = What::FolderOfType(inventory::FOLDER_TRASH);
                self.ask_inventory(Whose::Request, grid, what, now + inventory::LIMIT).map(Some)
            }
            _ => Err(format!("a request of kind `{kind}` cannot be declined this way")),
        };
        match sent {
            // It keeps its place among the waiting ones.
            Err(reason) => {
                self.requests.push(request);
                Err(reason)
            }
            Ok(Some(wait)) => Ok((Answering::Folder(wait), request)),
            Ok(None) => {
                // A handler says in its own words what it declined.
                if !origin.quiet() {
                    self.tell(format!("control: decline {kind}: {}: declined", request.describe()));
                }
                let answer = format!("declined the {}", request.describe());
                Ok((Answering::Answered(answer), request))
            }
        }
    }

    /// The restriction that keeps `request` from being accepted, if one
    /// does: `tplure` and a seated `unsit` for a teleport offer,
    /// `denypermission` for a script that asks to attach or to take
    /// controls.
    fn barred(request: &perms::Request, limits: Limits, sitting: Sitting) -> Option<Refusal> {
        match (&request.ask, &request.sender) {
            (Ask::Tp { .. }, perms::Sender::Avatar { id, .. }) => limits.lure(*id).err().or(limits.stand(sitting).err()),
            (Ask::Tp { .. }, _) => limits.stand(sitting).err(),
            (Ask::Script { .. }, _) if request.kinds().iter().any(|kind| matches!(kind, Kind::Attach | Kind::Controls)) => {
                limits.denies_permissions()
            }
            _ => None,
        }
    }

    /// The answer of an `accept` or a `decline` of `request` that names a
    /// folder went out, or could not: the command of `origin` is
    /// answered, and a request that could not be answered waits again.
    fn filed(&mut self, request: perms::Request, reply: &Sender<Response>, origin: Origin, decline: bool, sent: Result<(), String>) {
        let command = if decline { "decline" } else { "accept" };
        let what = request.describe();
        let kind = request.kinds().first().map_or("", |kind| kind.name());
        match sent {
            Ok(()) => {
                let moved = matches!(request.ask, Ask::Inventory { item: Some(_), .. });
                let done = match (decline, moved) {
                    (true, true) => "declined, and moved to the Trash",
                    (true, false) => "declined",
                    (false, _) => "accepted",
                };
                // A handler says in its own words what it accepted.
                if !origin.quiet() {
                    self.tell(format!("control: {command} {kind}: {what}: {done}"));
                }
                let answer = match (request.offered(), decline, moved) {
                    (Some(offered), false, _) => format!("accepted {offered} from {}", request.sender),
                    (Some(offered), true, true) => format!("declined {offered} from {}, and moved it to the Trash", request.sender),
                    (Some(offered), true, false) => format!("declined {offered} from {}", request.sender),
                    (None, _, _) => format!("{done} the {what}"),
                };
                let _ = reply.send(Response::Ok(Some(answer)));
            }
            Err(reason) => {
                // What a handler's `accept` left waiting, the log says
                // once the handler has said why.
                if matches!(origin, Origin::Handler(_)) && !decline {
                    self.put_back.push(request.number());
                }
                self.requests.push(request);
                refuse_from(origin, command, reply, reason);
            }
        }
    }

    /// A request has been read, and who is behind it is known as far as
    /// it will be. RLV has its say first: a script's request it bars is
    /// dropped, and one that asks only for what `acceptpermission` grants
    /// is accepted here. Every other request begins to wait: for the
    /// handlers, which are handed its event, and for the operator.
    fn decide<G: Grid>(&mut self, request: perms::Request, grid: Option<&mut G>, now: Instant) {
        let (barred, grants) = match grid.as_deref() {
            Some(grid) => {
                let limits = Origin::Bot.limits(grid.restrictions());
                (Commands::barred(&request, limits, grid.sitting()), limits.grants_permissions())
            }
            None => (None, false),
        };
        let script = matches!(request.ask, Ask::Script { .. });
        if let Some(refusal) = barred.as_ref().filter(|_| script) {
            return self.tell(format!("{}: dropped: {}", request.describe(), refusal.short()));
        }
        // What RLV has the bot grant, nobody is asked about.
        let kinds = request.kinds();
        let mut granted = Vec::new();
        if grants && script {
            granted = kinds.clone();
            granted.retain(|kind| matches!(kind, Kind::Attach | Kind::Controls));
        }
        if !granted.is_empty() && granted.len() == kinds.len() {
            let done = match grid {
                Some(grid) => Commands::grant(&request, None, grid, now),
                None => Err(NOT_CONNECTED.to_string()),
            };
            return match done {
                Ok(_) => self.tell(format!("{}: accepted for RLV, which holds `acceptpermission`", request.describe())),
                Err(reason) => self.wait(request, &format!("cannot be accepted now: {reason}"), &granted),
            };
        }
        // An invitation that costs L$ waits for `accept group --pay`.
        let why = match request.fee() {
            Some(fee) => format!("waits, as joining costs L${fee}"),
            None => "waits".to_string(),
        };
        self.wait(request, &why, &granted);
    }

    /// Keeps a request for `accept`. One that begins to wait with it is
    /// an arrival: the bot hands its event to the handlers, and the line
    /// that says it waits is written after them (see `tell_arrival`).
    /// `granted` are the kinds of it that RLV has the bot grant.
    fn wait(&mut self, request: perms::Request, why: &str, granted: &[Kind]) {
        // One that waited before keeps its number, and is no arrival.
        let again = request.number() != 0;
        if again {
            self.tell(format!("{}: {why}; `{}` accepts it", request.describe(), request.accept_command()));
        }
        let forgotten = self.requests.push(request);
        let number = self.requests.last_number();
        if let Some(stored) = self.requests.get(number).filter(|_| !again) {
            let request = events::request(stored, granted, &|id| self.names_of(id));
            self.arrivals.push(Arrival {
                number,
                event: events::Event::Request(request),
                words: why.to_string(),
            });
        }
        if let Some(oldest) = forgotten {
            self.tell(format!("{}: forgotten, too many requests wait", oldest.describe()));
        }
    }

    /// The requests that began to wait since this was last asked, in
    /// their order: each is an event for the handlers.
    pub fn take_arrivals(&mut self) -> Vec<Arrival> {
        std::mem::take(&mut self.arrivals)
    }

    /// The numbers of the requests that wait again since this was last
    /// asked, as a handler's `accept` could not be carried out after
    /// all: the handler says why, and then the log says that they wait.
    pub fn take_put_back(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.put_back)
    }

    /// Writes to the operator log that the request with this number
    /// waits, and the command that accepts it, if it does.
    pub fn tell_waits(&mut self, number: u64) {
        let Some(request) = self.requests.get(number) else {
            return;
        };
        let line = format!("{}: waits; `{}` accepts it", request.describe(), request.accept_command());
        self.tell(line);
    }

    /// Whether the request with this number waits.
    pub fn request_waits(&self, number: u64) -> bool {
        self.requests.get(number).is_some()
    }

    /// Writes the line of an arrival to the operator log, if its request
    /// still waits: what it is, what became of it, and the command that
    /// accepts it.
    pub fn tell_arrival(&mut self, arrival: &Arrival) {
        let Some(request) = self.requests.get(arrival.number) else {
            return;
        };
        let line = format!(
            "{}: {}; `{}` accepts it",
            request.describe(),
            arrival.words,
            request.accept_command()
        );
        self.tell(line);
    }

    /// An avatar offers the bot a teleport. One the bot asked for recently
    /// is accepted, and so is one RLV has the bot accept; any other waits.
    pub fn teleport_offer<G: Grid>(&mut self, from: Uuid, name: &str, lure: Uuid, text: &str, grid: Option<&mut G>, now: Instant) {
        let full_name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if !full_name.is_empty() {
            // The offer says who it is from: no lookup needed to answer it.
            self.known.insert(full_name.to_lowercase(), (from, full_name.clone()));
        }
        let sender = perms::Sender::Avatar { id: from, name: full_name };
        let ask = Ask::Tp {
            lure,
            text: text.trim().to_string(),
        };
        let request = perms::Request::new(sender, ask);
        let asked = self
            .asked
            .remove(&from)
            .filter(|(at, _)| now.duration_since(*at) <= self.offer_timeout);
        // The offer that answers an exempt `requesttp` is exempt with it.
        let origin = match asked {
            Some((_, true)) => Origin::Exempt,
            _ => Origin::Bot,
        };
        let (dropped, seated, wanted) = match grid.as_deref() {
            Some(grid) => {
                let limits = origin.limits(grid.restrictions());
                (limits.lure(from).err(), limits.stand(grid.sitting()).err(), limits.accepts_tp(from))
            }
            None => (None, None, false),
        };
        if let Some(refusal) = dropped {
            return self.tell(format!("{}: dropped: {}", request.describe(), refusal.short()));
        }
        if asked.is_none() && !wanted {
            return self.decide(request, grid, now);
        }
        let accepted = match (seated, grid) {
            (Some(refusal), _) => Err(refusal.short()),
            (None, None) => Err(NOT_CONNECTED.to_string()),
            (None, Some(grid)) => grid.accept_teleport(lure, now),
        };
        match (accepted, asked) {
            (Ok(()), Some(_)) => self.tell(format!("{}: accepted, as requested", request.describe())),
            (Ok(()), None) => {
                // Nobody asked for this one: the bot stops holding its place.
                self.moves.push(Move {
                    kind: MoveKind::Tp,
                    origin: Origin::Bot,
                    to: None,
                    object: None,
                });
                self.tell(format!("{}: accepted for RLV, which holds `accepttp`", request.describe()));
            }
            (Err(reason), _) => self.wait(request, &format!("cannot be accepted now: {reason}"), &[]),
        }
    }

    /// An avatar asks to be teleported to the bot's avatar. RLV may drop
    /// the request, or have the bot answer it with an offer; otherwise it
    /// waits.
    pub fn teleport_requested<G: Grid>(&mut self, from: Uuid, name: &str, text: &str, grid: Option<&mut G>, now: Instant) {
        let who = whom(from, name.trim());
        let full_name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        let sender = perms::Sender::Avatar { id: from, name: full_name };
        let ask = Ask::TpRequest {
            text: text.trim().to_string(),
        };
        let request = perms::Request::new(sender, ask);
        let Some(grid) = grid else {
            return self.decide(request, None::<&mut G>, now);
        };
        let limits = Origin::Bot.limits(grid.restrictions());
        let (dropped, answers) = (limits.tp_request(from).err(), limits.answers_tp_request(from));
        if let Some(refusal) = dropped {
            return self.tell(format!("request of {who} to be teleported here: dropped: {}", refusal.short()));
        }
        if !answers {
            return self.decide(request, Some(grid), now);
        }
        let offered = grid.region().ok_or(NOT_CONNECTED.to_string()).and_then(|region| {
            let message = format!("Join me in {region}");
            grid.offer_teleport(from, &message, now)
        });
        match offered {
            Ok(()) => {
                // What the avatar asked before is answered with it too.
                self.requests.forget_tp_request(from);
                self.tell(format!(
                    "offered {who} a teleport, as asked, for RLV, which holds `accepttprequest`"
                ))
            }
            Err(reason) => self.tell(format!("{who} asks to be teleported here; no offer could be sent: {reason}")),
        }
    }

    /// An avatar offers the bot's avatar friendship, which waits.
    /// `transaction` is what the answer names.
    pub fn friendship_offered<G: Grid>(
        &mut self,
        from: Uuid,
        name: &str,
        transaction: Uuid,
        text: &str,
        grid: Option<&mut G>,
        now: Instant,
    ) {
        let full_name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if !full_name.is_empty() {
            self.known.insert(full_name.to_lowercase(), (from, full_name.clone()));
        }
        let sender = perms::Sender::Avatar { id: from, name: full_name };
        let ask = Ask::Friend {
            transaction,
            text: text.trim().to_string(),
        };
        self.decide(perms::Request::new(sender, ask), grid, now);
    }

    /// An avatar or an object offers the avatar an inventory item.
    pub fn inventory_offer<G: Grid>(&mut self, offer: InventoryOffer, grid: Option<&mut G>, now: Instant) {
        let name = offer.name.trim().to_string();
        let sender = match (offer.from_object, offer.from_group) {
            (false, _) => perms::Sender::Avatar { id: offer.from, name },
            (true, true) => perms::Sender::Object {
                id: None,
                name,
                owner: Owner::Group(offer.from),
            },
            (true, false) => perms::Sender::Object {
                id: None,
                name,
                owner: Owner::Avatar {
                    id: Some(offer.from),
                    name: None,
                },
            },
        };
        let ask = Ask::Inventory {
            to: offer.from,
            from_object: offer.from_object,
            transaction: offer.transaction,
            asset_type: offer.asset_type,
            text: offer.text.trim().to_string(),
            item: offer.item,
        };
        let request = perms::Request::new(sender, ask);
        // An object's offer names its owner by UUID only. The name is
        // looked up first: a rule may go by it, and so may the operator
        // who accepts an offer that waits.
        if offer.from_object && !offer.from_group {
            self.wanted_names.push(offer.from);
            self.undecided.push(Undecided {
                request,
                needs: vec![Needs::Name(offer.from)],
                deadline: now + LOOKUP_LIMIT,
            });
        } else {
            self.decide(request, grid, now);
        }
    }

    /// A script asks the avatar for permissions. The request names its
    /// owner as text only, which may as well be a group's name: before
    /// it begins to wait, the simulator is asked who owns the object, and,
    /// for a request made for an experience, the grid what that is called.
    #[allow(clippy::too_many_arguments)]
    pub fn permission_request<G: Grid>(
        &mut self,
        object: Uuid,
        item: Uuid,
        object_name: &str,
        owner_name: &str,
        permissions: i32,
        experience: Option<Uuid>,
        grid: Option<&mut G>,
        now: Instant,
    ) {
        let sender = perms::Sender::Object {
            id: Some(object),
            name: object_name.trim().to_string(),
            owner: Owner::Unconfirmed(owner_name.trim().to_string()),
        };
        // What the script asked before is closed by its asking again.
        self.requests.forget_script(object, item);
        self.undecided
            .retain(|waiting| !matches!(waiting.request.ask, Ask::Script { object: o, item: i, .. } if o == object && i == item));
        if permissions == 0 {
            return crate::debug!("permission request from {sender} asks for nothing");
        }
        // An experience brings its permissions as one; a request that
        // asks for what a viewer warns of is read as one without.
        let experience = experience.filter(|_| perms::asks_for_experience(permissions, experience));
        if experience.is_none() {
            if let Err(what) = perms::script_kinds(permissions) {
                return self.tell(format!(
                    "permission request from {sender} cannot be accepted: it asks for {what}, which the bot never grants"
                ));
            }
        }
        let ask = Ask::Script {
            object,
            item,
            mask: permissions,
            experience: experience.map(|id| perms::Experience { id, name: None }),
        };
        let request = perms::Request::new(sender, ask);
        let Some(grid) = grid else {
            return self.decide(request, None::<&mut G>, now);
        };
        let mut needs = Vec::new();
        if grid.object_owner(object, now).is_ok() {
            needs.push(Needs::Owner(object));
        }
        if let Some(experience) = experience {
            match grid.ask_experience(experience) {
                Ok(()) => needs.push(Needs::Experience(experience)),
                Err(reason) => crate::debug!("the experience {experience} is not named: {reason}"),
            }
        }
        if needs.is_empty() {
            return self.decide(request, Some(grid), now);
        }
        self.undecided.push(Undecided {
            request,
            needs,
            deadline: now + LOOKUP_LIMIT,
        });
    }

    /// The grid said what `experience` is called, or that it cannot say.
    pub fn experience_named<G: Grid>(&mut self, experience: Uuid, name: Option<&str>, grid: Option<&mut G>, now: Instant) {
        let learn = |request: &mut perms::Request| {
            if let Ask::Script {
                experience: Some(asked), ..
            } = &mut request.ask
            {
                asked.name = name.map(str::to_string);
            }
        };
        self.settle(&Needs::Experience(experience), learn, grid, now);
    }

    /// Decides the requests that waited for `needs`, after `learn` has
    /// put into each what the grid said.
    fn settle<G: Grid>(&mut self, needs: &Needs, learn: impl Fn(&mut perms::Request), mut grid: Option<&mut G>, now: Instant) {
        let mut ready = Vec::new();
        for mut waiting in std::mem::take(&mut self.undecided) {
            if waiting.needs.contains(needs) {
                learn(&mut waiting.request);
                waiting.needs.retain(|other| other != needs);
            }
            match waiting.needs.is_empty() {
                true => ready.push(waiting.request),
                // It still waits for something else.
                false => self.undecided.push(waiting),
            }
        }
        for request in ready {
            self.decide(request, grid.as_deref_mut(), now);
        }
    }

    /// The simulator said who owns `object`: an avatar, or (no owner, or
    /// the group itself as the owner) a group.
    pub fn object_owner<G: Grid>(&mut self, object: Uuid, owner: Uuid, group: Uuid, grid: Option<&mut G>, now: Instant) {
        let learn = |request: &mut perms::Request| {
            let perms::Sender::Object { owner: slot, .. } = &mut request.sender else {
                return;
            };
            let claimed = match slot {
                Owner::Unconfirmed(name) if !name.is_empty() => Some(name.clone()),
                _ => None,
            };
            *slot = match owner.is_nil() || owner == group {
                true => Owner::Group(group),
                false => Owner::Avatar {
                    id: Some(owner),
                    name: claimed,
                },
            };
        };
        self.settle(&Needs::Owner(object), learn, grid, now);
    }

    /// The avatars whose names requests wait for, to be looked up; each is
    /// handed out once.
    pub fn take_name_lookups(&mut self) -> Vec<Uuid> {
        std::mem::take(&mut self.wanted_names)
    }

    /// The grid answered a name lookup: the requests that waited for one
    /// of these names are decided, those of avatars it does not know
    /// without a name.
    pub fn names_resolved<G: Grid>(&mut self, found: &[(Uuid, Names)], missing: &[Uuid], mut grid: Option<&mut G>, now: Instant) {
        self.not_avatars(missing);
        for (id, names) in found {
            self.owner_named(*id, Some(names));
            let learn = |request: &mut perms::Request| {
                if let perms::Sender::Object {
                    owner: Owner::Avatar { name, .. },
                    ..
                } = &mut request.sender
                {
                    *name = Some(names.legacy.clone());
                }
            };
            self.settle(&Needs::Name(*id), learn, grid.as_deref_mut(), now);
        }
        self.names_failed(missing, grid, now);
    }

    /// A name lookup came to nothing: the requests that waited for it are
    /// decided without the name.
    pub fn names_failed<G: Grid>(&mut self, ids: &[Uuid], mut grid: Option<&mut G>, now: Instant) {
        for id in ids {
            self.owner_named(*id, None);
            self.settle(&Needs::Name(*id), |_| {}, grid.as_deref_mut(), now);
        }
        self.money_again(grid.as_deref_mut(), now);
        self.groups_due(grid, now);
    }

    /// Decides the requests the grid has not said in time who is behind,
    /// with what is known.
    pub fn requests_due<G: Grid>(&mut self, mut grid: Option<&mut G>, now: Instant) {
        let (late, undecided) = std::mem::take(&mut self.undecided)
            .into_iter()
            .partition(|waiting| now >= waiting.deadline);
        self.undecided = undecided;
        for waiting in late {
            self.decide(waiting.request, grid.as_deref_mut(), now);
        }
        self.groups_due(grid, now);
    }
}

/// The error of an `accept` or a `decline` that finds no request.
fn none_waits(kind: Kind, who: Option<&perms::Who>) -> String {
    match (kind, who) {
        (Kind::Tp, None) => "no teleport offer waits".to_string(),
        (Kind::Tp, Some(perms::Who::Entry(who))) => format!("there is no teleport offer from {who}"),
        (_, None) => format!("no request of kind `{kind}` waits"),
        (_, Some(perms::Who::Entry(who))) => format!("no request of kind `{kind}` from {who} waits"),
        (_, Some(who @ perms::Who::Number(_))) => format!("no request {who} of kind `{kind}` waits"),
    }
}

/// Why an inventory offer's folder was not found.
fn no_folder(failed: Failed) -> String {
    match failed {
        Failed::Reason(reason) => reason,
        Failed::TimedOut => format!(
            "the grid did not say within {} s which folder the offer goes into",
            inventory::LIMIT.as_secs()
        ),
    }
}

/// The folder the wait for a job that finds one ended with, or why there
/// is none.
fn folder_of(answer: Option<JobAnswer>) -> Result<Uuid, String> {
    match answer {
        Some(JobAnswer::Answered(Ok(Outcome::Folder(folder)))) => Ok(folder),
        Some(JobAnswer::Answered(Ok(_))) => Err("the inventory answered something else than a folder".to_string()),
        Some(JobAnswer::Answered(Err(failed))) => Err(no_folder(failed)),
        Some(JobAnswer::GivenUp) => Err(no_folder(Failed::TimedOut)),
        Some(JobAnswer::Dropped(reason)) => Err(reason),
        None => Err("the session was lost".to_string()),
    }
}

/// The answer to `inventory`: the listing, or nothing when it is empty.
fn list<G: Grid + ?Sized>(args: &ListArgs, entries: &[Entry], grid: &G) -> Option<String> {
    let attached: HashMap<Uuid, u8> = grid.attached().into_iter().collect();
    let (text, count) = inventory::listing(entries, &attached, args.attached);
    let mut filters = String::new();
    if args.attached {
        filters.push_str(", attached only");
    }
    if !args.recursive {
        filters.push_str(", direct children only");
    }
    let entries = if count == 1 { "entry" } else { "entries" };
    crate::info!("control: inventory: listed {count} {entries} under {}{filters}", args.folder.show());
    (count > 0).then_some(text)
}

/// The asset an `anim` or `sound` command plays: the item has to be of
/// the right type, and the inventory has to give the asset's id.
fn asset_of(item: &Item, asset_type: i32, wanted: &str) -> Result<Uuid, String> {
    if item.asset_type != asset_type {
        return Err(format!(
            "{} is {}, not {wanted}",
            item.show(),
            inventory::type_phrase(item.asset_type)
        ));
    }
    if item.asset_id.is_nil() {
        let what = wanted.rsplit(' ').next().unwrap_or(wanted);
        return Err(format!("the inventory does not give the bot the {what} itself for {}", item.show()));
    }
    Ok(item.asset_id)
}

/// Why a body part is not taken off.
fn keeps_body_part(kind: u8) -> String {
    let kind = inventory::kind_name(kind);
    format!("the avatar cannot be without {kind}; {kind} can only be replaced, with `wear`")
}

/// Items for an answer or the log: each by name and id; one the inventory
/// did not describe by its id alone.
fn names(items: &[Item]) -> String {
    let shown: Vec<String> = items
        .iter()
        .map(|item| if item.name.is_empty() { item.id.to_string() } else { item.show() })
        .collect();
    shown.join(", ")
}

fn check_length(text: &str, limit: usize) -> Result<(), String> {
    if text.len() > limit {
        return Err(format!("the text is {} bytes long; the limit is {limit}", text.len()));
    }
    Ok(())
}

/// What the tasks of `Commands` are lent: the commands, the grid the
/// entry point that drives them was given, and the time.
struct ForCommands;

impl rt::Family for ForCommands {
    type Lent<'a> = Lent<'a>;
}

struct Lent<'a> {
    commands: &'a mut Commands,
    grid: Option<&'a mut dyn Grid>,
    now: Instant,
}

/// How a teleport that a command waits for ended.
enum TeleportEnd {
    /// The avatar is in this region.
    Arrived(String),
    /// The simulator said why not.
    Failed(String),
    /// A newer teleport took the slot.
    Superseded,
    /// The session is gone.
    Lost,
}

/// How a `sit` on an object that waits for the simulator ended.
enum SitEnd {
    Seated(Uuid),
    Failed(String),
    /// A newer sit took the slot.
    Superseded,
    /// The avatar was told to stand up.
    Stood,
    Lost,
}

/// How the look for the object of a `sit` ended.
#[derive(Clone, Copy)]
enum Looked {
    /// Described, or given up on: the sit is decided again.
    Again,
    /// The session is gone.
    Lost,
}

/// How far `start_sit` got.
enum SitStart {
    /// Sat on the ground: answered.
    Ground,
    /// The object is looked for first.
    Look(Uuid, rt::Receiver<Looked>),
    /// The simulator was asked: the end of that comes here.
    Sent(rt::Receiver<SitEnd>),
}

/// `tp`: the checks and the request, then the wait for the teleport's
/// end, then the answer.
async fn tp(cx: rt::Cx<ForCommands>, origin: Origin, args: Vec<String>, reply: Sender<Response>) {
    let started = cx
        .with(move |lent| lent.commands.start_tp(origin, &args, lent.grid.as_deref_mut(), lent.now))
        .await;
    match started {
        Ok(end) => teleport_ended(end, origin, reply).await,
        Err(reason) => refuse_from(origin, "tp", &reply, reason),
    }
}

/// Answers a command that began a teleport once it has ended. A wait
/// that ends unanswered drops the reply.
async fn teleport_ended(end: rt::Receiver<TeleportEnd>, origin: Origin, reply: Sender<Response>) {
    let reason = match end.await {
        Some(TeleportEnd::Arrived(region)) => {
            let _ = reply.send(Response::Ok(Some(format!("arrived in {region}"))));
            return;
        }
        Some(TeleportEnd::Failed(reason)) => reason,
        Some(TeleportEnd::Superseded) => "superseded by a newer teleport".to_string(),
        Some(TeleportEnd::Lost) => "the session was lost".to_string(),
        None => return,
    };
    refuse_from(origin, "tp", &reply, reason);
}

/// How far the first part of an `accept` or a `decline` got.
enum Answering {
    /// Answered, with this text.
    Answered(String),
    /// A teleport offer was accepted: the command waits for the teleport.
    Teleport(rt::Receiver<TeleportEnd>),
    /// The answer names a folder, which the inventory is asked for.
    Folder(rt::Receiver<JobAnswer>),
}

/// `accept KIND [WHO]`: the request taken out, the restriction and what
/// can be done at once; then the wait for the teleport, or for the folder
/// and the answer that names it.
async fn accept(
    cx: rt::Cx<ForCommands>,
    origin: Origin,
    kind: String,
    who: Option<String>,
    only: Option<Vec<perms::Kind>>,
    reply: Sender<Response>,
) {
    let refused = reply.clone();
    let started = cx
        .with(move |lent| {
            let started = lent
                .commands
                .start_accept(origin, &kind, who.as_deref(), only.as_deref(), lent.grid.as_deref_mut(), lent.now);
            started.map_err(|reason| refuse_from(origin, "accept", &refused, reason)).ok()
        })
        .await;
    match started {
        None => {}
        Some((Answering::Answered(text), _)) => {
            let _ = reply.send(Response::Ok(Some(text)));
        }
        Some((Answering::Teleport(end), _)) => teleport_ended(end, origin, reply).await,
        Some((Answering::Folder(wait), request)) => name_folder(cx, wait, request, origin, false, reply).await,
    }
}

/// `decline KIND [WHO]`: the request taken out and declined at once, or
/// the Trash asked for; then the wait for it and the answer that names it.
async fn decline(cx: rt::Cx<ForCommands>, origin: Origin, kind: String, who: Option<String>, reply: Sender<Response>) {
    let refused = reply.clone();
    let started = cx
        .with(move |lent| {
            let started = lent
                .commands
                .start_decline(origin, &kind, who.as_deref(), lent.grid.as_deref_mut(), lent.now);
            started.map_err(|reason| refuse_from(origin, "decline", &refused, reason)).ok()
        })
        .await;
    match started {
        None => {}
        Some((Answering::Answered(text), _)) => {
            let _ = reply.send(Response::Ok(Some(text)));
        }
        // Nothing declined waits for a teleport.
        Some((Answering::Teleport(_), _)) => {}
        Some((Answering::Folder(wait), request)) => name_folder(cx, wait, request, origin, true, reply).await,
    }
}

/// The end of an `accept` or a `decline` of `request` whose answer names
/// a folder: the wait for the folder, the answer to the grid, and the
/// command's.
async fn name_folder(
    cx: rt::Cx<ForCommands>,
    wait: rt::Receiver<JobAnswer>,
    request: perms::Request,
    origin: Origin,
    decline: bool,
    reply: Sender<Response>,
) {
    let answer = wait.await;
    cx.with(move |lent| {
        let sent = folder_of(answer).and_then(|folder| {
            let grid = lent.grid.as_deref_mut().ok_or(NOT_CONNECTED)?;
            answer_naming(grid, &request, decline, folder, lent.now)
        });
        lent.commands.filed(request, &reply, origin, decline, sent);
    })
    .await;
}

/// Sends the answer to `request` that names `folder`: what accepts or
/// declines an inventory offer, and for what an avatar gave and is
/// declined the move into the Trash; what accepts a friendship offer.
fn answer_naming(grid: &mut (dyn Grid + '_), request: &perms::Request, decline: bool, folder: Uuid, now: Instant) -> Result<(), String> {
    match (&request.ask, &request.sender, decline) {
        (
            Ask::Inventory {
                to,
                from_object,
                transaction,
                ..
            },
            _,
            false,
        ) => grid.accept_inventory(*to, *from_object, *transaction, folder, now),
        (
            Ask::Inventory {
                to,
                from_object,
                transaction,
                asset_type,
                item,
                ..
            },
            _,
            true,
        ) => {
            let declined = grid.decline_inventory(*to, *from_object, *transaction, folder, now);
            // The grid put what an avatar offers into the inventory
            // before it asked, and may leave it there: it is moved as a
            // viewer moves it.
            match (declined.is_ok(), item) {
                (true, Some(item)) => {
                    let is_folder = *asset_type == inventory::ASSET_FOLDER;
                    declined.and_then(|()| grid.trash(*item, is_folder, folder, now))
                }
                _ => declined,
            }
        }
        (Ask::Friend { transaction, .. }, perms::Sender::Avatar { id, .. }, false) => {
            grid.answer_friendship(*id, *transaction, folder, true, now)
        }
        _ => Err("not a request whose answer names a folder".to_string()),
    }
}

/// `sit`: the checks, a look for the object where the restrictions want
/// one and the checks again after it, by the restrictions in force then;
/// then the request and the wait for the simulator's verdict.
async fn sit(cx: rt::Cx<ForCommands>, origin: Origin, target: String, reply: Sender<Response>) {
    let mut target = target;
    loop {
        let given = target.clone();
        let started = cx
            .with(move |lent| lent.commands.start_sit(origin, &given, lent.grid.as_deref_mut(), lent.now))
            .await;
        let end = match started {
            Err(reason) => return refuse_from(origin, "sit", &reply, reason),
            Ok(SitStart::Ground) => {
                let _ = reply.send(Response::Ok(None));
                return;
            }
            Ok(SitStart::Look(object, looked)) => match looked.await {
                Some(Looked::Again) => {
                    target = object.to_string();
                    continue;
                }
                Some(Looked::Lost) => return refuse(origin.tag(), "sit", &reply, "the session was lost".to_string()),
                None => return,
            },
            Ok(SitStart::Sent(end)) => end.await,
        };
        let reason = match end {
            Some(SitEnd::Seated(object)) => {
                let _ = reply.send(Response::Ok(Some(format!("seated on {object}"))));
                return;
            }
            Some(SitEnd::Failed(reason)) => reason,
            Some(SitEnd::Superseded) => "superseded by a newer sit command".to_string(),
            Some(SitEnd::Stood) => "the avatar was told to stand up".to_string(),
            Some(SitEnd::Lost) => "the session was lost".to_string(),
            None => return,
        };
        return refuse_from(origin, "sit", &reply, reason);
    }
}

/// How far a round trip of `touch` got.
/// A `touch` that waits for an object item to be attached.
struct TouchItemWait {
    item: Uuid,
    /// When it is given up.
    deadline: Instant,
    end: rt::Sender<AttachEnd>,
}

/// How the wait for an object item to be attached ended.
enum AttachEnd {
    /// The simulator shows it on the avatar.
    On,
    /// It was not attached by the deadline.
    NotAttached,
    Lost,
}

enum TouchStart {
    /// Touched: answered.
    Sent,
    /// The object is looked for first.
    Look(rt::Receiver<Looked>),
    /// The names of the object's prims are waited for: the next turn
    /// looks again.
    Names(rt::Receiver<Turn>),
    /// The simulator connection holds the touch until it knows the
    /// object: the end of that comes here.
    Held(rt::Receiver<TouchEnd>),
}

/// How a touch the simulator connection held ended.
enum TouchEnd {
    Touched(Uuid),
    /// It gave up on the object, for this reason.
    Failed(String),
    /// The session is gone.
    Lost,
}

/// `touch`: the object, the restriction, and the look where the
/// restriction needs one; after the look the same again, by the
/// restrictions in force then; then the touch, and the wait for it where
/// the simulator connection holds it.
/// The prim of the linkset of `object` that is named `name`, whatever the
/// case of its letters and the blanks around either: `None` where the
/// simulator has yet to name a prim, which it is asked for, with the
/// object scan started, until `deadline`. No prim of that name, and more
/// than one, are errors: one is never picked out of several.
/// `given` is the UUID the command named the object by, which its refusals
/// say: an attachment's inventory item or a child prim, where it is one.
fn find_prim(
    grid: &mut (dyn Grid + '_),
    object: Uuid,
    given: Uuid,
    name: &str,
    now: Instant,
    deadline: Instant,
) -> Result<Option<Uuid>, String> {
    let prims = grid.thing(object).prims;
    let named = grid.prim_names(&prims);
    let unnamed: Vec<Option<u32>> = named.iter().filter(|(_, _, name)| name.is_none()).map(|(_, id, _)| *id).collect();
    if !unnamed.is_empty() {
        if now >= deadline {
            return Err(format!(
                "the simulator did not name {} of the {} prims of {given} within {} s, so the prim named \"{name}\" cannot be told apart",
                unnamed.len(),
                prims.len(),
                TOUCH_WAIT.as_secs()
            ));
        }
        grid.reach(None, now)?;
        grid.ask_properties(&unnamed.into_iter().flatten().collect::<Vec<u32>>(), now);
        return Ok(None);
    }
    let wanted = name.trim().to_lowercase();
    let matching: Vec<Uuid> = named
        .into_iter()
        .filter(|(_, _, named)| named.as_deref().is_some_and(|named| named.trim().to_lowercase() == wanted))
        .map(|(prim, _, _)| prim)
        .collect();
    match matching[..] {
        [prim] => Ok(Some(prim)),
        [] => Err(format!("no prim of {given} is named \"{name}\"")),
        _ => Err(format!(
            "{} prims of {given} are named \"{name}\": `--prim` names a prim that no other prim of the object shares a name with",
            matching.len()
        )),
    }
}

async fn touch(cx: rt::Cx<ForCommands>, origin: Origin, object: String, aim: Aim, reply: Sender<Response>) {
    // What a touch waits for itself, it waits for no longer than this.
    let deadline = cx.now() + TOUCH_WAIT;
    // An object item of the inventory is waited for until it is attached.
    let asked = object.clone();
    let item = cx
        .with(move |lent| lent.commands.ask_touched_item(&asked, lent.grid.as_deref_mut(), deadline))
        .await;
    if let Some((item, answer)) = item {
        let object_item = match answer.await {
            Some(JobAnswer::Answered(Ok(Outcome::Items(items)))) => items
                .iter()
                .any(|found| found.id == item && found.asset_type == inventory::ASSET_OBJECT),
            Some(JobAnswer::Dropped(reason)) => return refuse(origin.tag(), "touch", &reply, reason),
            Some(_) => false,
            None => return,
        };
        if object_item {
            let waited = cx
                .with(move |lent| lent.commands.wait_attached(item, lent.grid.as_deref_mut(), deadline))
                .await;
            if let Some(shown) = waited {
                crate::info!("{}: touch: waiting for {item} to be attached", origin.tag());
                match shown.await {
                    Some(AttachEnd::On) => {}
                    Some(AttachEnd::NotAttached) => {
                        let reason = format!(
                            "item {item} is not attached to the avatar, and was not within {} s",
                            TOUCH_WAIT.as_secs()
                        );
                        return refuse(origin.tag(), "touch", &reply, reason);
                    }
                    Some(AttachEnd::Lost) => return refuse(origin.tag(), "touch", &reply, "the session was lost".to_string()),
                    None => return,
                }
            }
        }
    }
    // Each start is from the object as the command gave it, which the
    // refusals name: an attachment's item stands for its root prim anew.
    loop {
        let object = object.clone();
        let aimed = aim.clone();
        let started = cx
            .with(move |lent| {
                let grid = lent.grid.as_deref_mut();
                lent.commands.start_touch(origin, &object, &aimed, grid, lent.now, deadline)
            })
            .await;
        let end = match started {
            Err(reason) => return refuse_from(origin, "touch", &reply, reason),
            Ok(TouchStart::Sent) => {
                let _ = reply.send(Response::Ok(None));
                return;
            }
            Ok(TouchStart::Look(looked)) => match looked.await {
                Some(Looked::Again) => continue,
                Some(Looked::Lost) => return refuse(origin.tag(), "touch", &reply, "the session was lost".to_string()),
                None => return,
            },
            Ok(TouchStart::Names(turn)) => match turn.await {
                Some(Turn::Look(())) => continue,
                Some(Turn::Ended(reason)) => return refuse(origin.tag(), "touch", &reply, reason),
                None => return,
            },
            Ok(TouchStart::Held(end)) => end.await,
        };
        // Once the simulator connection holds it, a touch is `control`'s.
        match end {
            Some(TouchEnd::Touched(object)) => {
                crate::info!("control: touched {object}");
                let _ = reply.send(Response::Ok(None));
            }
            Some(TouchEnd::Failed(reason)) => refuse(CONTROL, "touch", &reply, reason),
            Some(TouchEnd::Lost) => refuse(CONTROL, "touch", &reply, "the session was lost".to_string()),
            None => {}
        }
        return;
    }
}

/// How the wait of a command for its avatar's name ended.
enum NameEnd {
    /// The avatar, with its name as the grid spells it.
    Found(Uuid, String),
    /// The grid knows nobody of that name.
    Nobody,
    /// The search failed, for this reason.
    Failed(String),
    /// The grid did not answer within `LOOKUP_LIMIT`.
    TimedOut,
    /// The session is gone.
    Lost,
}

/// How far the first round trip of `avatar` got.
enum Lookup {
    /// Given by UUID, with no name, or by a name resolved before.
    Known(Uuid, String),
    /// A search was started or joined; its end comes here.
    Searching(rt::Receiver<NameEnd>),
}

/// Ends the waits among `waits` that `ends` gives an end for.
fn end_waits(waits: &mut Vec<NameWait>, mut ends: impl FnMut(&NameWait) -> Option<NameEnd>) {
    for wait in std::mem::take(waits) {
        match ends(&wait) {
            Some(end) => {
                let _ = wait.end.send(end);
            }
            None => waits.push(wait),
        }
    }
}

/// The avatar `to` names, for a command: its UUID and its name as the
/// grid spells it, empty for one given by UUID; or what the command is
/// refused with when there is none to be had.
async fn avatar(cx: &rt::Cx<ForCommands>, to: String) -> Result<(Uuid, String), String> {
    let given = to.trim().to_string();
    let lookup = cx
        .with(move |lent| lent.commands.look_up(&to, lent.grid.as_deref_mut(), lent.now))
        .await;
    let end = match lookup? {
        Lookup::Known(id, name) => return Ok((id, name)),
        Lookup::Searching(end) => end.await,
    };
    match end {
        Some(NameEnd::Found(id, name)) => Ok((id, name)),
        Some(NameEnd::Nobody) => Err(format!("the grid knows no avatar named \"{given}\"")),
        Some(NameEnd::Failed(reason)) => Err(format!("the lookup of \"{given}\" failed: {reason}")),
        Some(NameEnd::TimedOut) => Err(format!(
            "the grid did not answer the lookup of \"{given}\" within {} s",
            LOOKUP_LIMIT.as_secs()
        )),
        Some(NameEnd::Lost) | None => Err(NOT_CONNECTED.to_string()),
    }
}

/// What a command that names an avatar does once it has it: given the
/// avatar's UUID and name.
type WithAvatar = Box<dyn for<'a, 'b> FnOnce(&'b mut Lent<'a>, Uuid, String) -> Result<Done, String>>;

/// A command of `origin` that names an avatar: waits for the avatar, then
/// does what `then` does with it and answers, in one closure, so that two
/// commands behind one search are each carried out and answered before
/// the next.
async fn named(cx: rt::Cx<ForCommands>, origin: Origin, command: &'static str, to: String, reply: Sender<Response>, then: WithAvatar) {
    let found = avatar(&cx, to).await;
    cx.with(move |lent| {
        let done = found.and_then(|(id, name)| then(lent, id, name));
        finish(origin, command, done, &reply);
    })
    .await;
}

/// `im`: the avatar, then the restrictions and the message.
async fn im(cx: rt::Cx<ForCommands>, origin: Origin, to: String, text: String, auto: bool, reply: Sender<Response>) {
    let then: WithAvatar = Box::new(move |lent, id, name| {
        lent.commands
            .im_to(origin, lent.grid.as_deref_mut(), (id, name), text, auto, lent.now)
    });
    named(cx, origin, "im", to, reply, then).await;
}

/// `requesttp`: the avatar, then the request.
async fn requesttp(cx: rt::Cx<ForCommands>, origin: Origin, to: String, message: String, reply: Sender<Response>) {
    let then: WithAvatar = Box::new(move |lent, id, name| {
        lent.commands
            .request_tp(origin, lent.grid.as_deref_mut(), id, &name, &message, lent.now)
    });
    named(cx, origin, "requesttp", to, reply, then).await;
}

/// `sendtp`: the avatar, then the offer.
async fn sendtp(cx: rt::Cx<ForCommands>, origin: Origin, to: String, message: String, reply: Sender<Response>) {
    let then: WithAvatar = Box::new(move |lent, id, name| lent.commands.send_tp(lent.grid.as_deref_mut(), id, &name, message, lent.now));
    named(cx, origin, "sendtp", to, reply, then).await;
}

/// `profile`: the avatar; then, in one closure, the question to the grid
/// and for the names, the deadline counted from that moment, and the
/// wait; then its turns, each with the profile that has come, until it
/// has its profile and the names, or its time is up.
async fn profile(cx: rt::Cx<ForCommands>, origin: Origin, to: String, reply: Sender<Response>) {
    let found = avatar(&cx, to).await;
    let refused = reply.clone();
    let asked = cx
        .with(move |lent| {
            let now = lent.now;
            let asked = found.and_then(|(id, name)| {
                let wait = lent.commands.ask_for_profile(lent.grid.as_deref_mut(), id, now)?;
                Ok((id, name, now + LOOKUP_LIMIT, wait))
            });
            // Refused as the commands that name an avatar are.
            asked.map_err(|reason| finish(origin, "profile", Err(reason), &refused)).ok()
        })
        .await;
    let Some((id, name, deadline, wait)) = asked else {
        return;
    };
    let look: LookAt<Option<Profile>> = Box::new(move |lent, profile, reply| {
        lent.commands
            .look_profile((id, &name), profile, lent.grid.as_deref_mut(), deadline, reply, lent.now)
    });
    // Once its avatar is known, refused as the operator's whoever gave it.
    let refused = |reply: &Sender<Response>, reason| refuse(CONTROL, "profile", reply, reason);
    turns(&cx, wait, look, refused, reply).await;
}

/// What a command that looks does at its turn, with what its entry held:
/// answers it, or refuses it, or gives the wait for its next turn.
type LookAt<T> = Box<dyn for<'a, 'b> Fn(&'b mut Lent<'a>, T, &Sender<Response>) -> Option<rt::Receiver<Turn<T>>>>;

/// The turns of a command that looks at what the bot is told bit by bit:
/// at each, `look` in one closure, so that the line and the answer of a
/// command come before anything of the next; until a look has answered
/// it, or its wait is ended otherwise and `refused` refuses it.
async fn turns<T: 'static>(
    cx: &rt::Cx<ForCommands>,
    mut wait: rt::Receiver<Turn<T>>,
    look: LookAt<T>,
    refused: impl FnOnce(&Sender<Response>, String),
    reply: Sender<Response>,
) {
    let look = Rc::new(look);
    loop {
        match wait.await {
            Some(Turn::Look(held)) => {
                let (look, answers) = (look.clone(), reply.clone());
                match cx.with(move |lent| look(lent, held, &answers)).await {
                    Some(next) => wait = next,
                    None => return,
                }
            }
            Some(Turn::Ended(reason)) => return refused(&reply, reason),
            None => return,
        }
    }
}

/// `friends`: the grid and the deadline; then its turns, until its
/// friends are all named or its time is up.
async fn friends(cx: rt::Cx<ForCommands>, origin: Origin, reply: Sender<Response>) {
    let refused = reply.clone();
    let started = cx
        .with(move |lent| {
            let started = lent.commands.start_friends(lent.grid.as_deref_mut(), lent.now);
            started.map_err(|reason| refuse_from(origin, "friends", &refused, reason)).ok()
        })
        .await;
    let Some((deadline, wait)) = started else {
        return;
    };
    let look: LookAt<()> = Box::new(move |lent, (), reply| {
        lent.commands
            .look_friends(origin, lent.grid.as_deref_mut(), deadline, reply, lent.now)
    });
    let refused = move |reply: &Sender<Response>, reason| refuse_from(origin, "friends", reply, reason);
    turns(&cx, wait, look, refused, reply).await;
}

/// `scan`: the arguments, read where the task is first polled, since
/// reading them needs nothing of the bot; then `scan avatars` or the
/// object scan.
async fn scan(cx: rt::Cx<ForCommands>, origin: Origin, args: Vec<String>, reply: Sender<Response>) {
    let given = args.join(" ");
    match scan::Command::parse(&args) {
        Ok(scan::Command::Objects(query)) => scan_objects(cx, origin, query, given, reply).await,
        Ok(scan::Command::Avatars(distance)) => scan_avatars(cx, origin, distance, given, reply).await,
        Err(reason) => refuse_from(origin, "scan", &reply, reason),
    }
}

/// The object scan: what `scan` does before it waits, by whose command it
/// is, and the deadline; then its turns, until the surroundings have
/// settled and what it lists is described and named, or its time is up.
async fn scan_objects(cx: rt::Cx<ForCommands>, origin: Origin, query: Query, args: String, reply: Sender<Response>) {
    let refused = reply.clone();
    let started = cx
        .with(move |lent| {
            let started = lent
                .commands
                .start_object_scan(origin, (query, args), lent.grid.as_deref_mut(), lent.now);
            started.map_err(|reason| refuse_from(origin, "scan", &refused, reason)).ok()
        })
        .await;
    let Some((asked, wait)) = started else {
        return;
    };
    let look: LookAt<()> = Box::new(move |lent, (), reply| {
        lent.commands
            .look_objects(origin, &asked, lent.grid.as_deref_mut(), reply, lent.now)
    });
    let refused = move |reply: &Sender<Response>, reason| refuse(origin.tag(), "scan", reply, reason);
    turns(&cx, wait, look, refused, reply).await;
}

/// `scan avatars`: the grid, the restriction on who is near and the
/// deadline; then its turns, until the simulator has said who is in the
/// region and they are named, or its time is up. It asks the simulator
/// nothing.
async fn scan_avatars(cx: rt::Cx<ForCommands>, origin: Origin, distance: Option<f32>, args: String, reply: Sender<Response>) {
    let refused = reply.clone();
    let started = cx
        .with(move |lent| {
            let started = lent.commands.start_avatar_scan(origin, lent.grid.as_deref_mut(), lent.now);
            started.map_err(|reason| refuse_from(origin, "scan", &refused, reason)).ok()
        })
        .await;
    let Some((deadline, wait)) = started else {
        return;
    };
    let look: LookAt<()> = Box::new(move |lent, (), reply| {
        let given = (distance, args.as_str());
        lent.commands
            .look_avatars(origin, lent.grid.as_deref_mut(), given, deadline, reply, lent.now)
    });
    let refused = move |reply: &Sender<Response>, reason| refuse_from(origin, "scan", reply, reason);
    turns(&cx, wait, look, refused, reply).await;
}

/// `addfriend`: the avatar; the checks and the question for the Calling
/// Cards folder; the wait for the folder; then the offer.
async fn addfriend(cx: rt::Cx<ForCommands>, origin: Origin, to: String, text: String, reply: Sender<Response>) {
    let found = avatar(&cx, to).await;
    let refused = reply.clone();
    let asked = cx
        .with(move |lent| {
            let asked = found.and_then(|(id, name)| lent.commands.befriend(lent.grid.as_deref_mut(), id, name, text, lent.now));
            asked.map_err(|reason| refuse_from(origin, "addfriend", &refused, reason)).ok()
        })
        .await;
    let Some(offer) = asked else {
        return;
    };
    let folder = offer.folder.await;
    cx.with(move |lent| {
        let who = whom(offer.to, &offer.name);
        let sent = folder_of(folder).and_then(|folder| {
            let grid = lent.grid.as_deref_mut().ok_or(NOT_CONNECTED)?;
            grid.offer_friendship(offer.to, folder, &offer.text, lent.now)
        });
        match sent {
            Ok(()) => {
                crate::info!("{}: addfriend: offered {who} friendship", origin.tag());
                let _ = reply.send(Response::Ok(Some(format!("offered {who} friendship"))));
            }
            // Unlike the refusals before it, written for a handler too.
            Err(reason) => refuse(origin.tag(), "addfriend", &reply, reason),
        }
    })
    .await;
}

/// The worker's answer to the job a command of `origin` waits for on
/// `wait`, which `asked` says what about. A wait that ends without one
/// refuses the command and gives `None`: the worker's own failure as a
/// refusal of `origin` is written, the others with the line of whose
/// command it is.
async fn answer_of(
    wait: rt::Receiver<JobAnswer>,
    asked: Asked,
    origin: Origin,
    command: &'static str,
    reply: &Sender<Response>,
) -> Option<Outcome> {
    let reason = match wait.await? {
        JobAnswer::Answered(Ok(outcome)) => return Some(outcome),
        JobAnswer::Answered(Err(failed)) => {
            refuse_from(origin, command, reply, asked.failure(failed));
            return None;
        }
        JobAnswer::GivenUp => asked.failure(Failed::TimedOut),
        JobAnswer::Dropped(reason) => reason,
    };
    refuse(origin.tag(), command, reply, reason);
    None
}

/// Why a command is refused whose job the worker answered with something
/// else than `expected`.
fn unexpected(outcome: &Outcome, expected: &str) -> String {
    format!("the inventory answered {outcome:?} where {expected} was expected")
}

/// The item a command of `origin` names as `given`, looked up as
/// `lookup` with the command's `deadline`; `None` once the command has
/// been refused on the way.
async fn item(
    cx: &rt::Cx<ForCommands>,
    (origin, command): (Origin, &'static str),
    given: String,
    lookup: Ref,
    deadline: Instant,
    reply: &Sender<Response>,
) -> Option<Item> {
    let refused = reply.clone();
    let wait = cx
        .with(move |lent| {
            let asked = lent.commands.ask_item(lookup, lent.grid.as_deref_mut(), deadline);
            asked.map_err(|reason| refuse_from(origin, command, &refused, reason)).ok()
        })
        .await?;
    match answer_of(wait, Asked::Item(given), origin, command, reply).await? {
        Outcome::Found(item) => Some(item),
        outcome => {
            refuse_from(origin, command, reply, unexpected(&outcome, "an item"));
            None
        }
    }
}

/// `item` for an item as the command names it, read first.
async fn named_item(
    cx: &rt::Cx<ForCommands>,
    (origin, command): (Origin, &'static str),
    given: String,
    deadline: Instant,
    reply: &Sender<Response>,
) -> Option<Item> {
    match inventory::parse_ref(&given) {
        Ok(lookup) => item(cx, (origin, command), given, lookup, deadline, reply).await,
        Err(reason) => {
            refuse_from(origin, command, reply, reason);
            None
        }
    }
}

/// `inventory [-a] [-n] [<folder>]`: the arguments, the restriction and
/// the job; then the listing.
async fn inventory(cx: rt::Cx<ForCommands>, origin: Origin, args: Vec<String>, reply: Sender<Response>) {
    let refused = reply.clone();
    let asked = cx
        .with(move |lent| {
            let asked = lent.commands.ask_listing(origin, &args, lent.grid.as_deref_mut(), lent.now);
            asked.map_err(|reason| refuse_from(origin, "inventory", &refused, reason)).ok()
        })
        .await;
    let Some((args, wait)) = asked else {
        return;
    };
    let Some(outcome) = answer_of(wait, Asked::Listing, origin, "inventory", &reply).await else {
        return;
    };
    cx.with(move |lent| {
        let done = match (lent.grid.as_deref(), outcome) {
            (None, _) => Err(NOT_CONNECTED.to_string()),
            (Some(grid), Outcome::Listed(entries)) => Ok(Done::Answer(list(&args, &entries, grid))),
            (Some(_), outcome) => Err(unexpected(&outcome, "a listing")),
        };
        finish(origin, "inventory", done, &reply);
    })
    .await;
}

/// `anim play` or `anim stop`: the item; then the animation's asset, the
/// call to the simulator and the answer.
async fn anim(cx: rt::Cx<ForCommands>, origin: Origin, given: String, start: bool, reply: Sender<Response>) {
    let command = match start {
        true => "anim play",
        false => "anim stop",
    };
    let deadline = cx.now() + inventory::LIMIT;
    let Some(item) = named_item(&cx, (origin, command), given, deadline, &reply).await else {
        return;
    };
    cx.with(move |lent| {
        let done = animate(lent.grid.as_deref_mut(), &item, start, lent.now);
        finish(origin, command, done, &reply);
    })
    .await;
}

/// `anim` once its item is found.
fn animate(grid: Option<&mut (dyn Grid + '_)>, item: &Item, start: bool, now: Instant) -> Result<Done, String> {
    let grid = grid.ok_or(NOT_CONNECTED)?;
    let animation = asset_of(item, inventory::ASSET_ANIMATION, "an animation")?;
    grid.animate(animation, start, now)?;
    let text = match start {
        true => format!("playing {}", item.show()),
        false => format!("stopped {}", item.show()),
    };
    crate::info!("control: {text}");
    Ok(Done::Answer(Some(text)))
}

/// `sound`: the item; then the sound's asset, the call to the simulator
/// and the answer.
async fn sound(cx: rt::Cx<ForCommands>, origin: Origin, given: String, reply: Sender<Response>) {
    let deadline = cx.now() + inventory::LIMIT;
    let Some(item) = named_item(&cx, (origin, "sound"), given, deadline, &reply).await else {
        return;
    };
    cx.with(move |lent| {
        let done = play(lent.grid.as_deref_mut(), &item, lent.now);
        finish(origin, "sound", done, &reply);
    })
    .await;
}

/// `sound` once its item is found.
fn play(grid: Option<&mut (dyn Grid + '_)>, item: &Item, now: Instant) -> Result<Done, String> {
    let grid = grid.ok_or(NOT_CONNECTED)?;
    let sound = asset_of(item, inventory::ASSET_SOUND, "a sound")?;
    grid.play_sound(sound, now)?;
    let text = format!("played {}", item.show());
    crate::info!("control: {text}");
    Ok(Done::Answer(Some(text)))
}

/// `tplm`: the landmark; then the teleport and its slot; then the end of
/// the teleport, as `tp` ends.
async fn tplm(cx: rt::Cx<ForCommands>, origin: Origin, given: String, reply: Sender<Response>) {
    let deadline = cx.now() + inventory::LIMIT;
    let Some(item) = named_item(&cx, (origin, "tplm"), given, deadline, &reply).await else {
        return;
    };
    let refused = reply.clone();
    let started = cx
        .with(move |lent| {
            let started = lent.commands.start_landmark(origin, &item, lent.grid.as_deref_mut(), lent.now);
            started.map_err(|reason| refuse_from(origin, "tplm", &refused, reason)).ok()
        })
        .await;
    if let Some(end) = started {
        teleport_ended(end, origin, reply).await;
    }
}

/// `attach <item> [<body part>]`: the body part, read first, and the
/// item; then the attach; then the wait for the object to show.
async fn attach(cx: rt::Cx<ForCommands>, origin: Origin, given: String, part: Option<String>, reply: Sender<Response>) {
    let point = part.map(|part| {
        inventory::parse_point(&part).ok_or_else(|| {
            format!("\"{part}\" is not an attachment point; give a name such as `Left Hand` or `HUD Center`, or a number from 1 to 127")
        })
    });
    let point = match point.transpose() {
        Ok(point) => point,
        Err(reason) => return refuse_from(origin, "attach", &reply, reason),
    };
    let deadline = cx.now() + inventory::LIMIT;
    let Some(item) = named_item(&cx, (origin, "attach"), given, deadline, &reply).await else {
        return;
    };
    let shown = item.clone();
    let refused = reply.clone();
    let wait = cx
        .with(move |lent| {
            let grid = lent.grid.as_deref_mut().ok_or(NOT_CONNECTED.to_string());
            let started = grid.and_then(|grid| lent.commands.attach(origin, item, point, grid, lent.now));
            started.map_err(|reason| refuse_from(origin, "attach", &refused, reason)).ok()
        })
        .await;
    if let Some(wait) = wait {
        attach_ended(wait, &shown, "attach", reply).await;
    }
}

/// `give <avatar> <item>`: the avatar first, so that a name the grid does
/// not know asks the inventory nothing; then the item; then every check
/// and the offer in one closure, so that the restrictions are those in
/// force as the command acts and two gives do not interleave.
async fn give(cx: rt::Cx<ForCommands>, origin: Origin, to: String, given: String, reply: Sender<Response>) {
    let (id, name) = match avatar(&cx, to).await {
        Ok(found) => found,
        Err(reason) => return refuse_from(origin, "give", &reply, reason),
    };
    let deadline = cx.now() + inventory::LIMIT;
    let Some(item) = named_item(&cx, (origin, "give"), given, deadline, &reply).await else {
        return;
    };
    cx.with(move |lent| {
        let done = give_to(origin, lent.grid.as_deref_mut(), (id, &name), &item, lent.now);
        finish(origin, "give", done, &reply);
    })
    .await;
}

/// `give` once its avatar and its item are known.
fn give_to(
    origin: Origin,
    grid: Option<&mut (dyn Grid + '_)>,
    (id, name): (Uuid, &str),
    item: &Item,
    now: Instant,
) -> Result<Done, String> {
    let grid = grid.ok_or(NOT_CONNECTED)?;
    if id == grid.own_id() {
        return Err("the avatar cannot give to itself".to_string());
    }
    // Where the grid gave no mask, the grid decides.
    if item.transferable() == Some(false) {
        return Err(format!("{} cannot be transferred: the avatar may not give it away", item.show()));
    }
    if let Some((_, on)) = grid.attached().iter().find(|(attached, _)| *attached == item.id) {
        return Err(format!(
            "{} is attached to {}; detach it before giving it",
            item.show(),
            inventory::point_name(*on)
        ));
    }
    origin
        .limits(grid.restrictions())
        .give(id)
        .map_err(|refusal| origin.refused(refusal))?;
    grid.give_item(id, item, now)?;
    let mut text = format!("gave {} to {}", item.show(), whom(id, name));
    if item.copyable() == Some(false) {
        text.push_str(&format!("; \"{}\" cannot be copied and has left the avatar's inventory", item.name));
    }
    let line = format!("control: {text}");
    crate::info!("{line}");
    #[cfg(any(test, feature = "testing"))]
    logged(&line);
    Ok(Done::Answer(Some(text)))
}

/// `wear <item>`: the item; then, for an object, what `attach` does
/// without a body part, and for clothing or a body part the checks and a
/// second job with the command's deadline.
async fn wear(cx: rt::Cx<ForCommands>, origin: Origin, given: String, reply: Sender<Response>) {
    let deadline = cx.now() + inventory::LIMIT;
    let Some(item) = named_item(&cx, (origin, "wear"), given, deadline, &reply).await else {
        return;
    };
    let shown = item.clone();
    let refused = reply.clone();
    let wearing = cx
        .with(move |lent| {
            let wearing = lent.commands.put_on(origin, item, deadline, lent.grid.as_deref_mut(), lent.now);
            wearing.map_err(|reason| refuse_from(origin, "wear", &refused, reason)).ok()
        })
        .await;
    match wearing {
        Some(Wearing::Object(wait)) => attach_ended(wait, &shown, "wear", reply).await,
        Some(Wearing::Outfit(wait)) => outfit_changed(&cx, wait, (origin, "wear"), true, reply).await,
        None => {}
    }
}

/// Answers an `attach` or a `wear` of `item` once its object shows, or
/// refuses it, as the operator's whoever gave it.
async fn attach_ended(wait: rt::Receiver<Shown>, item: &Item, command: &'static str, reply: Sender<Response>) {
    let reason = match wait.await {
        Some(Shown::On(point)) => {
            let text = format!("{} is attached to {}", item.show(), inventory::point_name(point));
            crate::info!("control: {text}");
            let _ = reply.send(Response::Ok(Some(text)));
            return;
        }
        Some(Shown::NotInTime(alert)) => {
            let mut reason = format!("the simulator did not attach {} within {} s", item.show(), ATTACH_LIMIT.as_secs());
            if let Some(alert) = alert {
                reason.push_str(&format!("; it said: {alert}"));
            }
            reason
        }
        Some(Shown::Superseded) => "superseded by a newer attach of the same item".to_string(),
        Some(Shown::Lost) => "the session was lost".to_string(),
        None => return,
    };
    refuse(CONTROL, command, &reply, reason);
}

/// Answers a command that changes the outfit once the worker has: with
/// what it put on, or took off.
async fn outfit_changed(
    cx: &rt::Cx<ForCommands>,
    wait: rt::Receiver<JobAnswer>,
    (origin, command): (Origin, &'static str),
    put_on: bool,
    reply: Sender<Response>,
) {
    let Some(outcome) = answer_of(wait, Asked::Outfit, origin, command, &reply).await else {
        return;
    };
    cx.with(move |lent| {
        let done = match (lent.grid.is_some(), outcome) {
            (false, _) => Err(NOT_CONNECTED.to_string()),
            (true, Outcome::Outfit(items)) => {
                let text = match put_on {
                    true => {
                        let kinds: Vec<String> = items.iter().map(|item| inventory::kind_name(item.subtype())).collect();
                        format!("wearing {} ({})", names(&items), kinds.join(", "))
                    }
                    false => format!("took off {}", names(&items)),
                };
                crate::info!("{}: {text}", origin.tag());
                Ok(Done::Answer(Some(text)))
            }
            (true, outcome) => Err(unexpected(&outcome, "an outfit")),
        };
        finish(origin, command, done, &reply);
    })
    .await;
}

/// `detach <what>`, or `unwear`: by what it names. An item: the job,
/// then the detach of an object and the wait for it to go, or the second
/// job for a piece of clothing. A point: what is on it and the job for
/// their names, then the detach of what no restriction holds and the wait
/// for those to go. A kind of clothing: the checks and the job.
async fn detach(cx: rt::Cx<ForCommands>, origin: Origin, what: String, reply: Sender<Response>) {
    let deadline = cx.now() + inventory::LIMIT;
    let removal = match inventory::parse_removal(&what) {
        Ok(removal) => removal,
        Err(reason) => return refuse_from(origin, "detach", &reply, reason),
    };
    let refused = reply.clone();
    let refuses = move |reason| refuse_from(origin, "detach", &refused, reason);
    match removal {
        Removal::Item(lookup) => {
            let Some(item) = item(&cx, (origin, "detach"), what, lookup, deadline, &reply).await else {
                return;
            };
            let removing = cx
                .with(move |lent| {
                    let removing = lent.commands.take_off(origin, item, deadline, lent.grid.as_deref_mut(), lent.now);
                    removing.map_err(refuses).ok()
                })
                .await;
            match removing {
                Some(Removing::Object(wait)) => detach_ended(wait, origin, None, reply).await,
                Some(Removing::Outfit(wait)) => outfit_changed(&cx, wait, (origin, "detach"), false, reply).await,
                None => {}
            }
        }
        Removal::Point(point) => {
            let refuses_too = refuses.clone();
            let asked = cx
                .with(move |lent| {
                    let asked = lent.commands.ask_point(point, lent.grid.as_deref_mut(), deadline);
                    asked.map_err(refuses_too).ok()
                })
                .await;
            let Some((items, wait)) = asked else {
                return;
            };
            let Some(outcome) = answer_of(wait, Asked::Point(point), origin, "detach", &reply).await else {
                return;
            };
            let going = cx
                .with(move |lent| {
                    let going = match (lent.grid.as_deref_mut(), outcome) {
                        (None, _) => Err(NOT_CONNECTED.to_string()),
                        (Some(grid), Outcome::Items(found)) => lent.commands.detach_point(origin, point, items, &found, grid, lent.now),
                        (Some(_), outcome) => Err(unexpected(&outcome, "the items on a point")),
                    };
                    going.map_err(refuses).ok()
                })
                .await;
            if let Some((wait, kept)) = going {
                detach_ended(wait, origin, kept, reply).await;
            }
        }
        Removal::Kind(kind) => {
            let asked = cx
                .with(move |lent| {
                    let asked = lent.commands.ask_take_off(origin, kind, lent.grid.as_deref_mut(), deadline);
                    asked.map_err(refuses).ok()
                })
                .await;
            if let Some(wait) = asked {
                outfit_changed(&cx, wait, (origin, "detach"), false, reply).await;
            }
        }
    }
}

/// Answers a `detach` of `origin` once nothing is left to wait for,
/// naming the objects in the order they went; `kept` is what a
/// restriction kept on the point.
async fn detach_ended(wait: rt::Receiver<Gone>, origin: Origin, kept: Option<String>, reply: Sender<Response>) {
    let (gone, stuck) = match wait.await {
        Some(Gone::Settled { gone, stuck }) => (gone, stuck),
        Some(Gone::Lost) => return refuse(origin.tag(), "detach", &reply, "the session was lost".to_string()),
        None => return,
    };
    // What a restriction kept on is the operator's to know; a force
    // command has done what it could.
    let kept = kept.filter(|_| origin.is_operator());
    if stuck.is_empty() {
        match kept {
            Some(kept) => {
                let reason = format!("detached {}; {kept}", names(&gone));
                refuse(origin.tag(), "detach", &reply, reason);
            }
            None => {
                let _ = reply.send(Response::Ok(Some(format!("detached {}", names(&gone)))));
            }
        }
        return;
    }
    let mut reason = format!("the simulator did not detach {} within {} s", names(&stuck), DETACH_LIMIT.as_secs());
    if !gone.is_empty() {
        reason.push_str(&format!("; detached {}", names(&gone)));
    }
    if let Some(kept) = kept {
        reason.push_str(&format!("; {kept}"));
    }
    refuse(origin.tag(), "detach", &reply, reason);
}

/// Answers a command that has come to an end.
fn finish(origin: Origin, command: &str, done: Result<Done, String>, reply: &Sender<Response>) {
    match done {
        Ok(Done::Answer(text)) => {
            let _ = reply.send(Response::Ok(text));
        }
        Ok(Done::Parked) => {}
        Err(reason) => refuse_from(origin, command, reply, reason),
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{Call, FakeGrid};
    use super::*;
    use std::sync::mpsc::{self, Receiver};

    mod give;
    mod requests;

    fn chat(channel: i32, chat_type: u8, text: &str) -> Result<Chat, String> {
        Ok(Chat {
            channel,
            chat_type,
            text: text.to_string(),
        })
    }

    #[test]
    fn plain_text_is_said_on_channel_zero() {
        assert_eq!(parse_chat("hello there", 7), chat(0, SAY, "hello there"));
        assert_eq!(parse_chat("/me waves", 7), chat(0, SAY, "/me waves"));
        assert_eq!(parse_chat("/dance now", 0), chat(0, SAY, "/dance now"));
        assert_eq!(parse_chat("/-5 negative", 0), chat(0, SAY, "/-5 negative"));
        assert_eq!(parse_chat("/", 0), chat(0, SAY, "/"));
    }

    #[test]
    fn a_number_after_the_slash_is_the_channel() {
        assert_eq!(parse_chat("/1 test message", 0), chat(1, SAY, "test message"));
        assert_eq!(parse_chat("/42open", 0), chat(42, SAY, "open"));
        assert_eq!(parse_chat("/0   spaced", 9), chat(0, SAY, "spaced"));
        assert_eq!(parse_chat("/2147483647 top", 0), chat(i32::MAX, SAY, "top"));
        assert!(parse_chat("/2147483648 over", 0).unwrap_err().contains("2147483648"));
        assert!(parse_chat("/99999999999999999999 x", 0).is_err());
    }

    #[test]
    fn two_slashes_repeat_the_last_channel() {
        assert_eq!(parse_chat("//second", 7), chat(7, SAY, "second"));
        assert_eq!(parse_chat("//second", 0), chat(0, SAY, "second"));
    }

    #[test]
    fn shout_and_whisper_change_the_volume() {
        assert_eq!(parse_chat("/shout over here", 5), chat(0, SHOUT, "over here"));
        assert_eq!(parse_chat("/whisper psst", 5), chat(0, WHISPER, "psst"));
        // Without the space they are ordinary words.
        assert_eq!(parse_chat("/shouting", 5), chat(0, SAY, "/shouting"));
        assert_eq!(parse_chat("/shout", 5), chat(0, SAY, "/shout"));
    }

    #[test]
    fn empty_and_over_long_text_is_refused() {
        for empty in ["", "   ", "/5", "/5  ", "//", "/shout  "] {
            assert!(parse_chat(empty, 0).unwrap_err().contains("no text"), "{empty:?}");
        }
        assert!(parse_chat(&"x".repeat(1023), 0).is_ok());
        assert!(parse_chat(&format!("/1 {}", "x".repeat(1023)), 0).is_ok());
        assert!(parse_chat(&"x".repeat(1024), 0).unwrap_err().contains("1023"));
        // The limit is in bytes.
        assert!(parse_chat(&"é".repeat(512), 0).is_err());
    }

    #[test]
    fn recipients_are_names_or_uuids() {
        let name = |text: &str| Ok(Recipient::Name(text.to_string()));
        assert_eq!(parse_recipient("Jane Doe"), name("jane doe"));
        assert_eq!(parse_recipient("jane.doe"), name("jane doe"));
        assert_eq!(parse_recipient("  JANE   DOE "), name("jane doe"));
        assert_eq!(parse_recipient("sitbot"), name("sitbot resident"));
        assert_eq!(parse_recipient("SitBot Resident"), name("sitbot resident"));
        let id = "11111111-2222-3333-4444-555555555555";
        assert_eq!(parse_recipient(id), Ok(Recipient::Id(Uuid::parse_str(id).unwrap())));
        for bad in ["", "  ", "a b c", "a.b.c"] {
            assert!(parse_recipient(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn only_the_exact_name_matches() {
        let (jane, other) = (Uuid::from_bytes([1; 16]), Uuid::from_bytes([2; 16]));
        let found = vec![(other, "Jane Doester".to_string()), (jane, "JANE Doe".to_string())];
        assert_eq!(exact_match("jane doe", &found), Some(&found[1]));
        assert_eq!(exact_match("jane", &found), None);
        assert_eq!(exact_match("jane doe", &found[..1]), None);
        assert_eq!(search_text("sitbot resident"), "sitbot");
        assert_eq!(search_text("jane doe"), "jane doe");
    }

    // ------------------------------------------------------------ commands

    struct Rig {
        commands: Commands,
        grid: FakeGrid,
        now: Instant,
    }

    fn jane() -> Uuid {
        Uuid::from_bytes([1; 16])
    }

    fn jane_found() -> Vec<(Uuid, String)> {
        vec![
            (Uuid::from_bytes([2; 16]), "Jane Doester".to_string()),
            (jane(), "Jane Doe".to_string()),
        ]
    }

    fn sent_to_jane(text: &str) -> SentIm {
        SentIm {
            to: jane(),
            name: "Jane Doe".to_string(),
            text: text.to_string(),
            auto: false,
            by: SentBy::Operator,
        }
    }

    fn error(answer: &Receiver<Response>) -> String {
        match answer.try_recv() {
            Ok(Response::Error(reason)) => reason,
            other => panic!("expected an error, got {other:?}"),
        }
    }

    impl Rig {
        fn new() -> Rig {
            Rig {
                commands: Commands::default(),
                grid: FakeGrid::default(),
                now: Instant::now(),
            }
        }

        fn run(&mut self, request: Request) -> (Receiver<Response>, Option<SentIm>) {
            let (reply, answer) = mpsc::channel();
            let sent = self.commands.handle(request, reply, Some(&mut self.grid), self.now);
            (answer, sent)
        }

        fn say(&mut self, message: &str) -> Receiver<Response> {
            self.run(Request::Say(message.to_string())).0
        }

        fn im(&mut self, to: &str, text: &str) -> (Receiver<Response>, Option<SentIm>) {
            self.run(Request::Im {
                to: to.to_string(),
                text: text.to_string(),
                kind: ImType::Default,
            })
        }

        fn found(&mut self, query: Uuid, avatars: &[(Uuid, String)]) -> Vec<SentIm> {
            self.commands.avatars_found(query, avatars, Some(&mut self.grid), self.now)
        }

        fn calls(&mut self) -> Vec<Call> {
            std::mem::take(&mut self.grid.calls)
        }

        /// The query id of the one lookup sent since the last call.
        fn lookup(&mut self, name: &str) -> Uuid {
            match &self.calls()[..] {
                [Call::Find(query, asked)] if asked == name => *query,
                other => panic!("expected one lookup of {name}, got {other:?}"),
            }
        }
    }

    #[test]
    fn say_sends_chat_and_remembers_the_channel() {
        let mut rig = Rig::new();
        assert_eq!(rig.say("hello").try_recv(), Ok(Response::Ok(None)));
        assert_eq!(rig.say("//still zero").try_recv(), Ok(Response::Ok(None)));
        assert_eq!(rig.say("/7 first").try_recv(), Ok(Response::Ok(None)));
        assert_eq!(rig.say("//second").try_recv(), Ok(Response::Ok(None)));
        assert_eq!(rig.say("/shout loud").try_recv(), Ok(Response::Ok(None)));
        assert_eq!(
            rig.calls(),
            [
                Call::Say(0, SAY, "hello".into()),
                Call::Say(0, SAY, "still zero".into()),
                Call::Say(7, SAY, "first".into()),
                Call::Say(7, SAY, "second".into()),
                Call::Say(0, SHOUT, "loud".into()),
            ]
        );
    }

    #[test]
    fn say_is_refused_when_it_cannot_be_sent() {
        let mut rig = Rig::new();
        assert!(error(&rig.say("/5")).contains("no text"));
        assert!(error(&rig.say(&"x".repeat(2000))).contains("1023"));
        rig.grid.offline = true;
        assert_eq!(error(&rig.say("/3 hello")), NOT_CONNECTED);
        // No session at all.
        let (reply, answer) = mpsc::channel();
        let sent = rig
            .commands
            .handle(Request::Say("hello".into()), reply, None::<&mut FakeGrid>, rig.now);
        assert_eq!((error(&answer).as_str(), sent), (NOT_CONNECTED, None));
        assert_eq!(rig.calls(), []);
        // A refused message does not change what `//` means.
        rig.grid.offline = false;
        rig.say("//after");
        assert_eq!(rig.calls(), [Call::Say(0, SAY, "after".into())]);
    }

    #[test]
    fn the_prefix_of_a_word_is_read_as_the_chat_bar_reads_it() {
        let on = |channel, volume, rest| Ok(Prefix::On { channel, volume, rest });
        // A channel, with what follows the number left over.
        assert_eq!(chat_prefix("/5"), on(5, SAY, ""));
        assert_eq!(chat_prefix("/5open"), on(5, SAY, "open"));
        assert_eq!(chat_prefix("/5 open the door"), on(5, SAY, "open the door"));
        assert_eq!(chat_prefix("/0"), on(0, SAY, ""));
        assert_eq!(chat_prefix("/2147483647"), on(i32::MAX, SAY, ""));
        // The volume, by the word alone or with a space after it.
        assert_eq!(chat_prefix("/shout"), on(0, SHOUT, ""));
        assert_eq!(chat_prefix("/whisper"), on(0, WHISPER, ""));
        assert_eq!(chat_prefix("/shout over here"), on(0, SHOUT, "over here"));
        assert_eq!(chat_prefix("/whisper psst"), on(0, WHISPER, "psst"));
        // The channel used last is a case of its own.
        assert_eq!(chat_prefix("//x"), Ok(Prefix::Last("x")));
        assert_eq!(chat_prefix("//"), Ok(Prefix::Last("")));
        assert_eq!(chat_prefix("//5"), Ok(Prefix::Last("5")));
        // Everything else is the word itself, an emote too.
        for word in ["/me", "/me waves", "hello", "/shouting", "/whispers", "/-5", "/", "", "5", "/dance"] {
            assert_eq!(chat_prefix(word), on(0, SAY, word), "{word:?}");
        }
        // A channel out of range is an error.
        assert!(chat_prefix("/2147483648").unwrap_err().contains("2147483648"));
        assert!(chat_prefix("/99999999999999999999x").unwrap_err().contains("out of range"));
    }

    // ------------------------------------------------- the chat of an action

    const HELD: Origin = Origin::Handler(Standing::Held);

    impl Rig {
        /// A line an action says, as a command of a handler.
        fn act(&mut self, channel: i32, volume: u8, text: &str) -> Receiver<Response> {
            let (reply, answer) = mpsc::channel();
            let request = Request::Chat {
                channel,
                volume,
                text: text.to_string(),
            };
            self.commands.handle_from(HELD, request, reply, Some(&mut self.grid), self.now);
            answer
        }

        /// The collar holds this restriction on the stand-in.
        fn collar_holds(&mut self, text: &str) {
            let (behaviour, option) = match text.split_once(':') {
                Some((behaviour, option)) => (behaviour, Some(option)),
                None => (text, None),
            };
            let collar = Who::Object(Uuid::from_bytes([0xC0; 16]));
            self.grid.kept.set(collar, "Collar", behaviour, option);
        }

        /// The lines of chat noted since the last look: channel and text.
        fn noted(&mut self) -> Vec<(i32, String, Origin)> {
            let said = self.commands.take_said();
            said.into_iter().map(|said| (said.channel, said.text, said.origin)).collect()
        }
    }

    #[test]
    fn an_actions_chat_leaves_the_operators_channel_alone() {
        // Scenario "The operator's channel is left alone" of "The channel
        // of an action's chat".
        let mut rig = Rig::new();
        assert_eq!(rig.say("/7 first").try_recv(), Ok(Response::Ok(None)));
        assert_eq!(rig.act(5, SAY, "open").try_recv(), Ok(Response::Ok(None)));
        assert_eq!(rig.say("//second").try_recv(), Ok(Response::Ok(None)));
        assert_eq!(
            rig.calls(),
            [
                Call::Say(7, SAY, "first".into()),
                Call::Say(5, SAY, "open".into()),
                Call::Say(7, SAY, "second".into()),
            ]
        );
        // And it does not use it: the text is said as it is, a `//` and a
        // channel in it too.
        rig.act(0, SAY, "//x");
        rig.act(0, SHOUT, "/3 loud");
        rig.act(0, WHISPER, "/shout psst");
        assert_eq!(
            rig.calls(),
            [
                Call::Say(0, SAY, "//x".into()),
                Call::Say(0, SHOUT, "/3 loud".into()),
                Call::Say(0, WHISPER, "/shout psst".into()),
            ]
        );
        rig.say("//third");
        assert_eq!(rig.calls(), [Call::Say(7, SAY, "third".into())]);
    }

    #[test]
    fn an_actions_chat_is_checked_as_say_checks_its_text() {
        let mut rig = Rig::new();
        let long = "x".repeat(1024);
        // The texts `say` gives.
        let (too_long, empty) = (error(&rig.say(&long)), error(&rig.say("/5")));
        assert_eq!(too_long, "the text is 1024 bytes long; the limit is 1023");
        assert_eq!(empty, "there is no text to send");
        assert_eq!(error(&rig.act(0, SAY, &long)), too_long);
        assert_eq!(error(&rig.act(5, SAY, "")), empty);
        assert_eq!(error(&rig.act(0, SHOUT, "   ")), empty);
        assert_eq!(rig.act(0, SAY, &"x".repeat(1023)).try_recv(), Ok(Response::Ok(None)));
        assert_eq!((rig.calls().len(), rig.noted().len()), (1, 1));
        // Refused while it cannot be sent, as `say` is.
        rig.grid.offline = true;
        assert_eq!(error(&rig.act(0, SAY, "hello")), NOT_CONNECTED);
        let (reply, answer) = mpsc::channel();
        let request = Request::Chat {
            channel: 0,
            volume: SAY,
            text: "hello".into(),
        };
        rig.commands.handle_from(HELD, request, reply, None::<&mut FakeGrid>, rig.now);
        assert_eq!(error(&answer), NOT_CONNECTED);
        assert_eq!((rig.calls(), rig.noted()), (vec![], vec![]));
        // It is named as the command that says the same.
        let named = |volume| {
            let text = String::new();
            Request::Chat { channel: 0, volume, text }.name()
        };
        assert_eq!([named(WHISPER), named(SAY), named(SHOUT)], ["whisper", "say", "shout"]);
    }

    #[test]
    fn every_line_handed_to_the_grid_is_noted_with_its_channel_and_whose_it_was() {
        let mut rig = Rig::new();
        rig.say("hello there");
        rig.say("/5 open");
        rig.run(Request::Shout("over here".into()));
        rig.run(Request::Whisper("psst".into()));
        rig.act(0, SAY, "hi");
        assert_eq!(
            rig.noted(),
            [
                (0, "hello there".to_string(), Origin::Operator),
                (5, "open".to_string(), Origin::Operator),
                (0, "over here".to_string(), Origin::Operator),
                (0, "psst".to_string(), Origin::Operator),
                (0, "hi".to_string(), HELD),
            ]
        );
        // They are taken once.
        assert_eq!(rig.noted(), []);
        // A refused line leaves none: no text, no simulator, and RLV.
        rig.say("/5");
        rig.grid.offline = true;
        rig.say("hello");
        rig.grid.offline = false;
        rig.collar_holds("sendchat");
        assert!(error(&rig.say("hello")).contains("sendchat"));
        assert!(error(&rig.act(0, SAY, "hello")).contains("sendchat"));
        assert_eq!(rig.noted(), []);
        rig.calls();
        // A line RLV redirects to two channels is two, as it went out,
        // and none on channel 0.
        let mut rig = Rig::new();
        rig.collar_holds("redirchat:8");
        rig.collar_holds("redirchat:9");
        rig.say("hello");
        assert_eq!(rig.calls(), [Call::Say(8, SAY, "hello".into()), Call::Say(9, SAY, "hello".into())]);
        assert_eq!(
            rig.noted(),
            [
                (8, "hello".to_string(), Origin::Operator),
                (9, "hello".to_string(), Origin::Operator)
            ]
        );
        // What RLV shortens is noted as it went out.
        let mut rig = Rig::new();
        rig.collar_holds("sendchat");
        rig.say("/me walks all the way across the room and sits down");
        assert_eq!(rig.noted(), [(0, "/me walks all the way across t".to_string(), Origin::Operator)]);
    }

    #[test]
    fn what_the_bot_says_without_a_command_is_not_noted() {
        // An answer to an RLV query goes out on its channel...
        let mut rig = Rig::new();
        let issuer = crate::rlv::Issuer {
            id: Uuid::from_bytes([7; 16]),
            name: "Collar".to_string(),
            operator: false,
        };
        let [Ok(query)] = &crate::rlv::parse("@versionnum=2222")[..] else {
            panic!("one command");
        };
        let step = crate::rlv::deal(query, &issuer, &mut rig.commands, Some(&mut rig.grid), rig.now);
        assert!(matches!(step, crate::rlv::Step::Said(_)), "{step:?}");
        assert!(matches!(&rig.calls()[..], [Call::Say(2222, SAY, _)]));
        assert_eq!(rig.noted(), []);
        // ...and so does the answer to a dialog, on channel 0 too.
        rig.commands.dialog_received(crate::dialogs::testing::menu(0, &["Red", "Green"]));
        let answer = Request::Dialog(crate::control::DialogRequest::Answer {
            which: "1".into(),
            label: "Green".into(),
            index: None,
        });
        let (answer, _) = rig.run(answer);
        assert!(matches!(answer.try_recv(), Ok(Response::Ok(Some(_)))));
        assert!(matches!(&rig.calls()[..], [Call::AnswerDialog(_, 0, 1, label)] if label == "Green"));
        assert_eq!(rig.noted(), []);
    }

    #[test]
    fn a_line_of_chat_is_logged_with_the_tag_of_whose_command_it_was() {
        let mut rig = Rig::new();
        rig.commands.take_told();
        // The operator's lines are what they always were.
        rig.say("hello there");
        rig.say("/5 open");
        rig.run(Request::Shout("over here".into()));
        rig.run(Request::Whisper("psst".into()));
        assert_eq!(
            rig.commands.take_told(),
            [
                "control: said on channel 0: hello there",
                "control: said on channel 5: open",
                "control: shouted on channel 0: over here",
                "control: whispered on channel 0: psst",
            ]
        );
        // The exempt command and the page's are the operator's too.
        for origin in [Origin::Exempt, Origin::Page] {
            let (reply, _answer) = mpsc::channel();
            rig.commands
                .handle_from(origin, Request::Say("hi".into()), reply, Some(&mut rig.grid), rig.now);
            assert_eq!(rig.commands.take_told(), ["control: said on channel 0: hi"]);
        }
        // Scenario "A handler's line" of "An action's chat in the
        // operator log": `handler` in place of `control`.
        rig.act(0, SAY, "hello");
        rig.act(5, SHOUT, "open");
        assert_eq!(
            rig.commands.take_told(),
            ["handler: said on channel 0: hello", "handler: shouted on channel 5: open"]
        );
        // A refused line is no line of this kind.
        rig.act(0, SAY, "");
        assert_eq!(rig.commands.take_told(), [] as [&str; 0]);
    }

    #[test]
    fn im_to_a_uuid_goes_out_at_once() {
        let mut rig = Rig::new();
        let (answer, sent) = rig.im(&jane().to_string(), "hello");
        assert_eq!(
            sent,
            Some(SentIm {
                name: String::new(),
                ..sent_to_jane("hello")
            })
        );
        assert_eq!(answer.try_recv(), Ok(Response::Ok(Some(format!("sent to {}", jane())))));
        assert_eq!(rig.calls(), [Call::Im(jane(), "hello".into())]);
    }

    #[test]
    fn im_to_a_name_waits_for_the_lookup() {
        let mut rig = Rig::new();
        let (answer, sent) = rig.im("jane.doe", "are you there?");
        assert_eq!(sent, None);
        assert!(answer.try_recv().is_err());
        let query = rig.lookup("jane doe");
        assert_eq!(rig.commands.next_deadline(), Some(rig.now + LOOKUP_LIMIT));

        // An answer to some other query changes nothing.
        assert_eq!(rig.found(Uuid::from_bytes([9; 16]), &jane_found()), []);
        assert_eq!(rig.found(query, &jane_found()), [sent_to_jane("are you there?")]);
        assert_eq!(answer.try_recv(), Ok(Response::Ok(Some(format!("sent to Jane Doe <{}>", jane())))));
        assert_eq!(rig.calls(), [Call::Im(jane(), "are you there?".into())]);
        assert_eq!(rig.commands.next_deadline(), None);

        // The name is known from now on, however it is written.
        let (answer, sent) = rig.im("JANE DOE", "again");
        assert_eq!(sent, Some(sent_to_jane("again")));
        assert!(matches!(answer.try_recv(), Ok(Response::Ok(Some(_)))));
        assert_eq!(rig.calls(), [Call::Im(jane(), "again".into())]);
    }

    #[test]
    fn two_commands_for_one_name_share_a_lookup() {
        let mut rig = Rig::new();
        let (first, _) = rig.im("Jane Doe", "one");
        let (second, _) = rig.im("jane.doe", "two");
        let query = rig.lookup("jane doe");
        assert_eq!(rig.found(query, &jane_found()), [sent_to_jane("one"), sent_to_jane("two")]);
        assert!(matches!(first.try_recv(), Ok(Response::Ok(Some(_)))));
        assert!(matches!(second.try_recv(), Ok(Response::Ok(Some(_)))));
    }

    #[test]
    fn single_word_names_are_searched_by_the_word() {
        let mut rig = Rig::new();
        let (answer, _) = rig.im("sitbot", "hi");
        let query = rig.lookup("sitbot");
        let id = Uuid::from_bytes([5; 16]);
        let found = [(id, "sitbot Resident".to_string())];
        assert_eq!(
            rig.found(query, &found),
            [SentIm {
                to: id,
                name: "sitbot Resident".into(),
                ..sent_to_jane("hi")
            }]
        );
        assert!(matches!(answer.try_recv(), Ok(Response::Ok(Some(_)))));
    }

    #[test]
    fn unknown_names_are_refused() {
        let mut rig = Rig::new();
        let (answer, _) = rig.im("Nobody Here", "hello");
        let query = rig.lookup("nobody here");
        assert_eq!(rig.found(query, &jane_found()), []);
        assert!(error(&answer).contains("\"Nobody Here\""));
        let (answer, _) = rig.im("Jane", "hello");
        let query = rig.lookup("jane");
        assert_eq!(rig.found(query, &[]), []);
        assert!(error(&answer).contains("\"Jane\""));
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn an_unanswered_lookup_times_out() {
        let mut rig = Rig::new();
        let (answer, _) = rig.im("Jane Doe", "hello");
        let query = rig.lookup("jane doe");
        rig.commands.tick(rig.now + LOOKUP_LIMIT - Duration::from_millis(1));
        assert!(answer.try_recv().is_err());
        rig.commands.tick(rig.now + LOOKUP_LIMIT);
        assert!(error(&answer).contains("10 s"));
        assert_eq!(rig.commands.next_deadline(), None);
        // A late answer sends nothing.
        assert_eq!(rig.found(query, &jane_found()), []);
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn a_failed_lookup_fails_its_commands_only() {
        let mut rig = Rig::new();
        let (jane, _) = rig.im("Jane Doe", "hello");
        let failed = rig.lookup("jane doe");
        let (john, _) = rig.im("John Roe", "hello");
        rig.calls();
        rig.commands.lookup_failed(failed, "HTTP 500");
        let reason = error(&jane);
        assert!(reason.contains("\"Jane Doe\"") && reason.contains("HTTP 500"), "{reason}");
        assert!(john.try_recv().is_err());
        assert!(rig.commands.next_deadline().is_some());
    }

    #[test]
    fn waiting_commands_fail_with_the_session() {
        let mut rig = Rig::new();
        let (lost, _) = rig.im("Jane Doe", "hello");
        rig.commands.session_lost();
        assert_eq!(error(&lost), NOT_CONNECTED);
        assert_eq!(rig.commands.next_deadline(), None);

        // The name resolves after the avatar has left the region.
        let (gone, _) = rig.im("Jane Doe", "hello");
        rig.calls();
        let query = Uuid::from_u128(2);
        rig.grid.offline = true;
        assert_eq!(rig.found(query, &jane_found()), []);
        assert_eq!(error(&gone), NOT_CONNECTED);
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn im_is_refused_before_anything_is_sent() {
        let mut rig = Rig::new();
        // A refused command leaves nothing for the message log either.
        assert_eq!(rig.im("Jane Doe", "").1, None);
        assert_eq!(rig.im("a b c", "hello").1, None);
        assert!(error(&rig.im("Jane Doe", "").0).contains("no text"));
        assert!(error(&rig.im("Jane Doe", &"x".repeat(1024)).0).contains("1023"));
        assert!(error(&rig.im("a b c", "hello").0).contains("a b c"));
        rig.grid.offline = true;
        assert_eq!(error(&rig.im("Jane Doe", "hello").0), NOT_CONNECTED);
        assert_eq!(error(&rig.im(&jane().to_string(), "hello").0), NOT_CONNECTED);
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn a_client_that_went_away_does_not_stop_the_message() {
        let mut rig = Rig::new();
        let (answer, _) = rig.im("Jane Doe", "hello");
        drop(answer);
        let query = rig.lookup("jane doe");
        assert_eq!(rig.found(query, &jane_found()), [sent_to_jane("hello")]);
    }

    // ------------------------------------------- commands behind one search

    #[test]
    fn commands_behind_one_search_each_time_out_at_their_own_ten_seconds() {
        let mut rig = Rig::new();
        let start = rig.now;
        let (first, _) = rig.im("Jane Doe", "one");
        let query = rig.lookup("jane doe");
        rig.now += Duration::from_secs(4);
        let (second, _) = rig.im("jane.doe", "two");
        assert_eq!(rig.calls(), [], "the second joins the search of the first");
        assert_eq!(rig.commands.next_deadline(), Some(start + LOOKUP_LIMIT));
        rig.commands.tick(start + LOOKUP_LIMIT - Duration::from_millis(1));
        assert!(first.try_recv().is_err() && second.try_recv().is_err());
        rig.commands.tick(start + LOOKUP_LIMIT);
        assert!(error(&first).contains("\"Jane Doe\" within 10 s"));
        assert!(second.try_recv().is_err(), "it has four seconds left");
        assert_eq!(rig.commands.next_deadline(), Some(rig.now + LOOKUP_LIMIT));
        rig.commands.tick(rig.now + LOOKUP_LIMIT);
        assert!(error(&second).contains("\"jane.doe\" within 10 s"));
        assert_eq!(rig.commands.next_deadline(), None);
        assert_eq!(rig.found(query, &jane_found()), []);
        assert_eq!(rig.calls(), []);
    }

    /// `sendtp`, `requesttp` and `im`, in that order, for Jane written
    /// three ways.
    fn three_for_jane(rig: &mut Rig) -> [Receiver<Response>; 3] {
        let sendtp = rig.command(Request::SendTp {
            to: "Jane Doe".into(),
            message: "come over".into(),
        });
        let requesttp = rig.command(Request::AskTp {
            to: "jane.doe".into(),
            message: "may I?".into(),
        });
        let (im, sent) = rig.im("JANE DOE", "hello");
        assert_eq!(sent, None);
        [sendtp, requesttp, im]
    }

    #[test]
    fn commands_behind_one_search_go_on_in_the_order_they_were_given() {
        let mut rig = Rig::new();
        let [sendtp, requesttp, im] = three_for_jane(&mut rig);
        let query = rig.lookup("jane doe");
        assert_eq!(rig.found(query, &jane_found()), [sent_to_jane("hello")]);
        assert_eq!(
            rig.calls(),
            [
                Call::OfferTp(jane(), "come over".into()),
                Call::RequestTp(jane(), "may I?".into()),
                Call::Im(jane(), "hello".into()),
            ]
        );
        assert_eq!(ok(&sendtp), Some(format!("offered Jane Doe <{}> a teleport", jane())));
        assert_eq!(ok(&requesttp), Some(format!("asked Jane Doe <{}> for a teleport", jane())));
        assert_eq!(ok(&im), Some(format!("sent to Jane Doe <{}>", jane())));

        // With `sendim` in force, the `im` alone is refused.
        let mut rig = Rig::new();
        rig.hold(&["sendim"]);
        take_refusals();
        let [sendtp, requesttp, im] = three_for_jane(&mut rig);
        let query = rig.lookup("jane doe");
        assert_eq!(rig.found(query, &jane_found()), []);
        assert_eq!(
            rig.calls(),
            [Call::OfferTp(jane(), "come over".into()), Call::RequestTp(jane(), "may I?".into())]
        );
        assert!(ok(&sendtp).is_some() && ok(&requesttp).is_some());
        let reason = held_back(&im, "sendim");
        assert_eq!(take_refusals(), [format!("control: im refused: {reason}")]);
    }

    #[test]
    fn an_operators_im_and_a_handlers_behind_one_search_go_out_each_as_its_own() {
        let mut rig = Rig::new();
        let (operators, _) = rig.im("Jane Doe", "from the operator");
        let (reply, handlers) = mpsc::channel();
        let request = Request::Im {
            to: "jane.doe".into(),
            text: "from a handler".into(),
            kind: ImType::Default,
        };
        let sent = rig
            .commands
            .handle_from(Origin::Handler(Standing::Held), request, reply, Some(&mut rig.grid), rig.now);
        assert_eq!(sent, None);
        let query = rig.lookup("jane doe");
        assert_eq!(
            rig.found(query, &jane_found()),
            [
                sent_to_jane("from the operator"),
                SentIm {
                    auto: true,
                    by: SentBy::Handler,
                    ..sent_to_jane("from a handler")
                }
            ]
        );
        assert_eq!(
            rig.calls(),
            [
                Call::Im(jane(), "from the operator".into()),
                Call::AutoIm(jane(), "from a handler".into())
            ]
        );
        assert!(ok(&operators).is_some() && ok(&handlers).is_some());
    }

    /// How a search for a name ends without the avatar.
    #[derive(Debug, Clone, Copy)]
    enum SearchEnd {
        Nobody,
        Failed,
        TimedOut,
        Lost,
    }

    const SEARCH_ENDS: [SearchEnd; 4] = [SearchEnd::Nobody, SearchEnd::Failed, SearchEnd::TimedOut, SearchEnd::Lost];

    /// Gives the command `request` makes, for "Nobody Here", and ends its
    /// search each way it can end: the command is refused with the text
    /// for that, and nothing more is asked of the grid or waits.
    fn refused_by_the_search(request: impl Fn() -> Request, command: &str) {
        for end in SEARCH_ENDS {
            let mut rig = Rig::new();
            take_refusals();
            let answer = rig.command(request());
            let query = rig.lookup("nobody here");
            assert!(answer.try_recv().is_err(), "{end:?}");
            let reason = match end {
                SearchEnd::Nobody => {
                    rig.found(query, &jane_found());
                    "the grid knows no avatar named \"Nobody Here\"".to_string()
                }
                SearchEnd::Failed => {
                    rig.commands.lookup_failed(query, "HTTP 500");
                    "the lookup of \"Nobody Here\" failed: HTTP 500".to_string()
                }
                SearchEnd::TimedOut => {
                    rig.commands.tick(rig.now + LOOKUP_LIMIT);
                    "the grid did not answer the lookup of \"Nobody Here\" within 10 s".to_string()
                }
                SearchEnd::Lost => {
                    rig.commands.session_lost();
                    NOT_CONNECTED.to_string()
                }
            };
            assert_eq!(error(&answer), reason, "{end:?}");
            assert_eq!(take_refusals(), [format!("control: {command} refused: {reason}")], "{end:?}");
            assert_eq!(rig.calls(), [], "{end:?}");
            assert!(rig.grid.jobs.is_empty(), "{end:?}");
            assert!(!rig.commands.take_manual(), "{end:?}");
            rig.look();
            assert_eq!(rig.commands.next_deadline(), None, "{end:?}");
        }
    }

    #[test]
    fn requesttp_by_a_name_nobody_has_is_refused_however_its_search_ends() {
        let request = || Request::AskTp {
            to: "Nobody Here".into(),
            message: String::new(),
        };
        refused_by_the_search(request, "requesttp");
    }

    #[test]
    fn sendtp_by_a_name_nobody_has_is_refused_however_its_search_ends() {
        let request = || Request::SendTp {
            to: "Nobody Here".into(),
            message: String::new(),
        };
        refused_by_the_search(request, "sendtp");
    }

    #[test]
    fn addfriend_by_a_name_nobody_has_is_refused_however_its_search_ends() {
        let request = || Request::AddFriend {
            to: "Nobody Here".into(),
            message: String::new(),
        };
        refused_by_the_search(request, "addfriend");
    }

    #[test]
    fn profile_by_a_name_nobody_has_is_refused_however_its_search_ends() {
        refused_by_the_search(|| Request::Profile("Nobody Here".into()), "profile");
    }

    // ------------------------------------------------------------ parsing

    #[test]
    fn sit_takes_a_uuid_or_the_ground() {
        assert_eq!(parse_sit("ground"), Ok(SitTarget::Ground));
        assert_eq!(parse_sit(" Ground "), Ok(SitTarget::Ground));
        assert_eq!(parse_sit(&jane().to_string()), Ok(SitTarget::Object(jane())));
        assert!(parse_sit("chair").unwrap_err().contains("\"chair\""));
        assert!(parse_sit("").is_err());
    }

    fn destination(args: &[&str]) -> Result<Destination, String> {
        parse_tp(&args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>())
    }

    fn to(x: f32, y: f32, z: Option<f32>, region: Option<&str>) -> Result<Destination, String> {
        Ok(Destination {
            x,
            y,
            z,
            region: region.map(str::to_string),
        })
    }

    #[test]
    fn tp_reads_coordinates_then_an_optional_height_and_region() {
        assert_eq!(destination(&["100", "120"]), to(100.0, 120.0, None, None));
        assert_eq!(destination(&["100.5", "120", "40"]), to(100.5, 120.0, Some(40.0), None));
        assert_eq!(
            destination(&["128", "128", "25", "Home"]),
            to(128.0, 128.0, Some(25.0), Some("Home"))
        );
        assert_eq!(
            destination(&["128", "128", "Blue", "Lagoon"]),
            to(128.0, 128.0, None, Some("Blue Lagoon"))
        );
        assert_eq!(
            destination(&["128", "128", "25", "Blue", "Lagoon"]),
            to(128.0, 128.0, Some(25.0), Some("Blue Lagoon"))
        );
        // A region whose name starts with a number needs the height given.
        assert_eq!(destination(&["1", "2", "3", "7", "Seas"]), to(1.0, 2.0, Some(3.0), Some("7 Seas")));
        // Words that only look like numbers to a parser are names.
        assert_eq!(destination(&["1", "2", "Infinity"]), to(1.0, 2.0, None, Some("Infinity")));
        assert_eq!(destination(&["0", "0", "0"]), to(0.0, 0.0, Some(0.0), None));
    }

    #[test]
    fn tp_refuses_bad_coordinates() {
        assert!(destination(&["north", "128"]).unwrap_err().contains("`x`"));
        assert!(destination(&["128", "south"]).unwrap_err().contains("`y`"));
        assert!(destination(&["128"]).is_err());
        assert!(destination(&[]).is_err());
        assert!(destination(&["-1", "128"]).unwrap_err().contains("`x`"));
        assert!(destination(&["128", "128", "-5"]).unwrap_err().contains("`z`"));
        assert!(destination(&["inf", "128"]).is_err());
        assert!(destination(&["nan", "128"]).is_err());
    }

    // --------------------------------------------------- moving the avatar

    fn ok(answer: &Receiver<Response>) -> Option<String> {
        match answer.try_recv() {
            Ok(Response::Ok(text)) => text,
            other => panic!("expected success, got {other:?}"),
        }
    }

    fn other_object() -> Uuid {
        Uuid::from_bytes([0x0C; 16])
    }

    impl Rig {
        fn command(&mut self, request: Request) -> Receiver<Response> {
            self.run(request).0
        }

        fn words(words: &[&str]) -> Vec<String> {
            words.iter().map(|word| word.to_string()).collect()
        }

        fn offer(&mut self, from: Uuid, name: &str, lure: Uuid) {
            self.commands.teleport_offer(from, name, lure, "", Some(&mut self.grid), self.now);
        }

        fn accept(&mut self, kind: &str, who: Option<&str>) -> Receiver<Response> {
            self.command(Request::Accept {
                kind: kind.to_string(),
                who: who.map(str::to_string),
                pay: None,
                only: None,
            })
        }
    }

    #[test]
    fn stand_and_ground_sit_answer_at_once_and_go_manual() {
        let mut rig = Rig::new();
        assert!(!rig.commands.take_manual());
        assert_eq!(ok(&rig.command(Request::Stand)), None);
        assert!(rig.commands.take_manual());
        assert!(!rig.commands.take_manual(), "asked once, told once");
        assert_eq!(ok(&rig.command(Request::Sit("ground".into()))), None);
        assert!(rig.commands.take_manual());
        assert_eq!(rig.calls(), [Call::Stand, Call::SitGround]);
    }

    #[test]
    fn refused_commands_do_not_go_manual() {
        let mut rig = Rig::new();
        assert!(error(&rig.command(Request::Sit("chair".into()))).contains("chair"));
        assert!(error(&rig.command(Request::Tp(Rig::words(&["north", "1"])))).contains("`x`"));
        assert!(error(&rig.command(Request::Touch("thing".into(), Aim::default()))).contains("thing"));
        rig.grid.offline = true;
        let requests = [
            Request::Stand,
            Request::Sit("ground".into()),
            Request::Sit(other_object().to_string()),
            Request::Tp(Rig::words(&["1", "2", "3"])),
            Request::AskTp {
                to: jane().to_string(),
                message: String::new(),
            },
            Request::SendTp {
                to: jane().to_string(),
                message: String::new(),
            },
            Request::Touch(other_object().to_string(), Aim::default()),
            Request::Shout("hello".into()),
        ];
        for request in requests {
            assert_eq!(error(&rig.command(request.clone())), NOT_CONNECTED, "{request:?}");
        }
        // And with no session at all.
        let (reply, answer) = mpsc::channel();
        rig.commands.handle(Request::Stand, reply, None::<&mut FakeGrid>, rig.now);
        assert_eq!(error(&answer), NOT_CONNECTED);
        assert_eq!(rig.calls(), []);
        assert!(!rig.commands.take_manual());
    }

    #[test]
    fn sit_on_an_object_answers_with_the_simulators_verdict() {
        let mut rig = Rig::new();
        let answer = rig.command(Request::Sit(other_object().to_string()));
        assert_eq!(rig.calls(), [Call::Sit(other_object())]);
        assert!(rig.commands.take_manual());
        assert!(answer.try_recv().is_err(), "no answer before the simulator's");
        rig.commands.seated(other_object());
        assert_eq!(ok(&answer), Some(format!("seated on {}", other_object())));

        let answer = rig.command(Request::Sit(other_object().to_string()));
        assert!(rig.commands.sit_failed("no room to sit here").is_some());
        assert_eq!(error(&answer), "no room to sit here");
        // Nobody waiting: the failure was the bot's own.
        assert!(rig.commands.sit_failed("the simulator did not confirm").is_none());
    }

    #[test]
    fn a_newer_sit_or_a_stand_ends_the_wait_of_an_older_sit() {
        let mut rig = Rig::new();
        let first = rig.command(Request::Sit(other_object().to_string()));
        let second = rig.command(Request::Sit(jane().to_string()));
        assert!(error(&first).contains("superseded"));
        assert_eq!(ok(&rig.command(Request::Stand)), None);
        assert!(error(&second).contains("stand"));
        rig.commands.seated(jane());
    }

    #[test]
    fn a_teleport_is_under_way_until_it_arrives_fails_or_the_session_ends() {
        let mut rig = Rig::new();
        take_refusals();
        assert!(!rig.commands.teleporting());
        let tp = |rig: &mut Rig| rig.command(Request::Tp(Rig::words(&["128", "128", "25", "Elsewhere"])));
        let answer = tp(&mut rig);
        assert!(rig.commands.teleporting());
        rig.commands.arrived("Elsewhere");
        assert!(!rig.commands.teleporting());
        assert_eq!(ok(&answer), Some("arrived in Elsewhere".to_string()));
        let answer = tp(&mut rig);
        assert!(rig.commands.teleporting());
        rig.commands.teleport_failed("no answer within 60 s");
        assert!(!rig.commands.teleporting());
        assert_eq!(error(&answer), "no answer within 60 s");
        let answer = tp(&mut rig);
        rig.commands.session_lost();
        assert!(!rig.commands.teleporting());
        assert_eq!(error(&answer), "the session was lost");
        // A refused one is never under way.
        assert!(error(&rig.command(Request::Tp(Rig::words(&["north", "1"])))).contains("`x`"));
        assert!(!rig.commands.teleporting());
        take_refusals();
    }

    #[test]
    fn tp_fills_in_the_region_and_height_and_waits_for_the_arrival() {
        let mut rig = Rig::new();
        let answer = rig.command(Request::Tp(Rig::words(&["100", "120"])));
        assert_eq!(rig.calls(), [Call::Teleport("Home".into(), [100.0, 120.0, 30.0])]);
        assert!(rig.commands.take_manual());
        assert!(answer.try_recv().is_err());
        rig.commands.arrived("Home");
        assert_eq!(ok(&answer), Some("arrived in Home".to_string()));

        let answer = rig.command(Request::Tp(Rig::words(&["128", "128", "25", "Blue", "Lagoon"])));
        assert_eq!(rig.calls(), [Call::Teleport("Blue Lagoon".into(), [128.0, 128.0, 25.0])]);
        assert!(rig.commands.teleport_failed("region \"Blue Lagoon\" not found").is_some());
        assert!(error(&answer).contains("not found"));
        assert!(rig.commands.teleport_failed("no answer within 60 s").is_none());
    }

    #[test]
    fn a_newer_teleport_supersedes_an_older_one_and_a_lost_session_ends_it() {
        let mut rig = Rig::new();
        take_refusals();
        let first = rig.command(Request::Tp(Rig::words(&["100", "120"])));
        not_answered(&first);
        let second = rig.command(Request::Tp(Rig::words(&["128", "128", "25", "Elsewhere"])));
        assert_eq!(error(&first), "superseded by a newer teleport");
        assert_eq!(take_refusals(), ["control: tp refused: superseded by a newer teleport"]);
        not_answered(&second);
        // A `tplm` takes the place of a `tp` once its landmark is found.
        let third = rig.command(Request::Tplm("Landmarks/Club entrance".into()));
        let (id, _) = rig.job();
        not_answered(&second);
        rig.answer(id, Ok(Outcome::Found(club())));
        assert_eq!(error(&second), "superseded by a newer teleport");
        assert_eq!(take_refusals(), ["control: tp refused: superseded by a newer teleport"]);
        // The teleport under way is answered when the session is lost.
        not_answered(&third);
        rig.commands.session_lost();
        assert_eq!(error(&third), "the session was lost");
        assert_eq!(take_refusals(), ["control: tp refused: the session was lost"]);
        assert!(rig.commands.teleport_failed("no answer within 60 s").is_none());
    }

    #[test]
    fn an_operators_tp_and_a_handlers_sit_under_way_at_once_are_each_their_own() {
        let mut rig = Rig::new();
        take_refusals();
        let tp = rig.command(Request::Tp(Rig::words(&["128", "128", "25", "Elsewhere"])));
        let (reply, sit) = mpsc::channel();
        let seat = Request::Sit(other_object().to_string());
        rig.commands.handle_from(HELD, seat, reply, Some(&mut rig.grid), rig.now);
        let origins: Vec<Origin> = rig.commands.take_moves().iter().map(|began| began.origin).collect();
        assert_eq!(origins, [Origin::Operator, HELD]);
        not_answered(&tp);
        not_answered(&sit);
        // RLV forcing a teleport meanwhile takes the place of the `tp`, not
        // that of the sit.
        let collar = Who::Object(collar());
        let forced = rig
            .commands
            .tp_global(1 << 40, [10.0, 20.0, 30.0], collar, Some(&mut rig.grid), rig.now);
        assert_eq!(forced, Ok(()));
        assert_eq!(error(&tp), "superseded by a newer teleport");
        assert_eq!(take_refusals(), ["control: tp refused: superseded by a newer teleport"]);
        not_answered(&sit);
        // The handler's sit is answered and not logged: the handler says
        // what it makes of it.
        assert_eq!(rig.commands.sit_failed("no room to sit here"), Some(HELD));
        assert_eq!(error(&sit), "no room to sit here");
        assert_eq!(take_refusals(), Vec::<String>::new());
        // The teleport under way is RLV's.
        assert_eq!(rig.commands.teleport_failed("no such region"), Some(Origin::Rlv(collar)));
        assert_eq!(take_refusals(), ["rlv: tp refused: no such region"]);
    }

    #[test]
    fn tp_without_a_height_needs_one_to_be_known() {
        let mut rig = Rig::new();
        rig.grid.position = None;
        assert!(error(&rig.command(Request::Tp(Rig::words(&["100", "120"])))).contains("give z"));
        assert!(!rig.commands.take_manual());
        rig.command(Request::Tp(Rig::words(&["100", "120", "40"])));
        assert_eq!(rig.calls(), [Call::Teleport("Home".into(), [100.0, 120.0, 40.0])]);
    }

    /// The movements the commands began since the last look: which way,
    /// where a `tp` goes and what a `sit` names.
    fn began(rig: &mut Rig) -> Vec<(MoveKind, Option<Location>, Option<Uuid>)> {
        let moves = rig.commands.take_moves();
        assert!(moves.iter().all(|began| began.origin == Origin::Operator), "{moves:?}");
        moves.into_iter().map(|began| (began.kind, began.to, began.object)).collect()
    }

    #[test]
    fn a_movement_names_where_a_tp_goes_and_what_a_sit_is_on() {
        let mut rig = Rig::new();
        assert_eq!(began(&mut rig), []);

        // The region and the height are the ones the command resolved to.
        rig.command(Request::Tp(Rig::words(&["100", "120"])));
        let here = Location {
            region: "Home".to_string(),
            position: [100.0, 120.0, 30.0],
        };
        assert_eq!(began(&mut rig), [(MoveKind::Tp, Some(here), None)]);
        // The outcome does not matter.
        rig.command(Request::Tp(Rig::words(&["128", "128", "25", "Blue", "Lagoon"])));
        assert!(rig.commands.teleport_failed("region \"Blue Lagoon\" not found").is_some());
        let lagoon = Location {
            region: "Blue Lagoon".to_string(),
            position: [128.0, 128.0, 25.0],
        };
        assert_eq!(began(&mut rig), [(MoveKind::Tp, Some(lagoon), None)]);

        rig.command(Request::Sit(other_object().to_string()));
        assert!(rig.commands.sit_failed("no room to sit here").is_some());
        assert_eq!(began(&mut rig), [(MoveKind::Sit, None, Some(other_object()))]);
        rig.command(Request::Sit("ground".into()));
        assert_eq!(began(&mut rig), [(MoveKind::Sit, None, None)]);

        // Neither is a `tp` or a `sit`: a stand, and teleports that name
        // no place, which `last_cmd` cannot stand for.
        rig.command(Request::Stand);
        rig.offer(jane(), "Jane Doe", Uuid::from_bytes([0x44; 16]));
        rig.accept("tp", Some(&jane().to_string()));
        rig.command(Request::AskTp {
            to: jane().to_string(),
            message: String::new(),
        });
        assert_eq!(
            began(&mut rig),
            [
                (MoveKind::Stand, None, None),
                (MoveKind::Tp, None, None),
                (MoveKind::Tp, None, None)
            ]
        );
    }

    #[test]
    fn refused_tp_and_sit_commands_begin_no_movement() {
        let mut rig = Rig::new();
        rig.command(Request::Sit("chair".into()));
        rig.command(Request::Tp(Rig::words(&["north", "1"])));
        rig.grid.offline = true;
        rig.command(Request::Sit(other_object().to_string()));
        rig.command(Request::Sit("ground".into()));
        rig.command(Request::Tp(Rig::words(&["1", "2", "3"])));
        assert_eq!(began(&mut rig), []);
    }

    #[test]
    fn persist_is_not_a_command_for_the_grid() {
        let mut rig = Rig::new();
        let answer = rig.command(Request::Persist { location: None, sit: None });
        assert!(error(&answer).contains("not a command for the grid"));
        assert_eq!(rig.calls(), []);
        assert!(!rig.commands.take_manual());
    }

    #[test]
    fn shout_and_whisper_send_the_message_as_it_is() {
        let mut rig = Rig::new();
        rig.say("/7 on seven");
        assert_eq!(ok(&rig.command(Request::Shout("/1 hello".into()))), None);
        assert_eq!(ok(&rig.command(Request::Whisper("psst".into()))), None);
        // The channel `//` stands for is still the one `say` used.
        rig.say("//again");
        assert_eq!(
            rig.calls(),
            [
                Call::Say(7, SAY, "on seven".into()),
                Call::Say(0, SHOUT, "/1 hello".into()),
                Call::Say(0, WHISPER, "psst".into()),
                Call::Say(7, SAY, "again".into()),
            ]
        );
        assert!(error(&rig.command(Request::Shout("  ".into()))).contains("no text"));
        assert!(error(&rig.command(Request::Whisper("x".repeat(1024)))).contains("1023"));
        assert!(!rig.commands.take_manual());
    }

    #[test]
    fn sendtp_offers_a_teleport_and_leaves_the_bot_where_it_is() {
        let mut rig = Rig::new();
        let answer = rig.command(Request::SendTp {
            to: "Jane Doe".into(),
            message: "come and see".into(),
        });
        let query = rig.lookup("jane doe");
        assert_eq!(rig.found(query, &jane_found()), []);
        assert_eq!(ok(&answer), Some(format!("offered Jane Doe <{}> a teleport", jane())));
        // Without a message, the one viewers send.
        rig.command(Request::SendTp {
            to: "jane.doe".into(),
            message: String::new(),
        });
        assert_eq!(
            rig.calls(),
            [
                Call::OfferTp(jane(), "come and see".into()),
                Call::OfferTp(jane(), "Join me in Home".into())
            ]
        );
        assert!(!rig.commands.take_manual());
        let long = Request::SendTp {
            to: "jane.doe".into(),
            message: "x".repeat(255),
        };
        assert!(error(&rig.command(long)).contains("254"));
    }

    // ---------------------------------------------------- teleport offers

    fn lure(byte: u8) -> Uuid {
        Uuid::from_bytes([byte; 16])
    }

    #[test]
    fn requested_teleport_offer_is_accepted_once() {
        let mut rig = Rig::new();
        let answer = rig.command(Request::AskTp {
            to: jane().to_string(),
            message: "may I?".into(),
        });
        assert_eq!(ok(&answer), Some(format!("asked {} for a teleport", jane())));
        assert!(rig.commands.take_manual());
        assert_eq!(rig.calls(), [Call::RequestTp(jane(), "may I?".into())]);

        rig.now += Duration::from_secs(9 * 60);
        rig.offer(jane(), "Jane Doe", lure(1));
        assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
        // One request, one acceptance: the next offer waits for the operator.
        rig.offer(jane(), "Jane Doe", lure(2));
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn requesttp_by_name_waits_for_the_lookup() {
        let mut rig = Rig::new();
        let answer = rig.command(Request::AskTp {
            to: "Jane Doe".into(),
            message: String::new(),
        });
        let query = rig.lookup("jane doe");
        assert!(!rig.commands.take_manual(), "nothing has been asked yet");
        rig.found(query, &jane_found());
        assert_eq!(ok(&answer), Some(format!("asked Jane Doe <{}> for a teleport", jane())));
        assert!(rig.commands.take_manual());
        assert_eq!(rig.calls(), [Call::RequestTp(jane(), String::new())]);

        let answer = rig.command(Request::AskTp {
            to: "Nobody Here".into(),
            message: String::new(),
        });
        let query = rig.lookup("nobody here");
        rig.found(query, &jane_found());
        assert!(error(&answer).contains("\"Nobody Here\""));
        assert_eq!(rig.calls(), []);
        assert!(!rig.commands.take_manual());
    }

    #[test]
    fn late_and_unsolicited_offers_wait_for_accepttp() {
        let mut rig = Rig::new();
        rig.command(Request::AskTp {
            to: jane().to_string(),
            message: String::new(),
        });
        rig.calls();
        rig.commands.take_manual();
        rig.now += Duration::from_secs(15 * 60);
        rig.offer(jane(), "Jane Doe", lure(1));
        let stranger = Uuid::from_bytes([9; 16]);
        rig.offer(stranger, "John Roe", lure(5));
        assert_eq!(rig.calls(), [], "neither is accepted by itself");

        // The operator accepts by name; the offer said who it was from.
        let answer = rig.accept("tp", Some("john.roe"));
        assert_eq!(rig.calls(), [Call::AcceptTp(lure(5))]);
        assert!(rig.commands.take_manual());
        assert!(answer.try_recv().is_err());
        rig.commands.arrived("Elsewhere");
        assert_eq!(ok(&answer), Some("arrived in Elsewhere".to_string()));

        // Used once.
        let again = rig.accept("tp", Some("John Roe"));
        assert_eq!(error(&again), "there is no teleport offer from John Roe");
        assert_eq!(rig.calls(), []);
        assert!(!rig.commands.take_manual());
    }

    #[test]
    fn a_longer_timeout_accepts_a_later_offer() {
        let mut rig = Rig::new();
        rig.commands = Commands::new(Duration::from_secs(30 * 60));
        rig.command(Request::AskTp {
            to: jane().to_string(),
            message: String::new(),
        });
        rig.calls();
        rig.now += Duration::from_secs(15 * 60);
        rig.offer(jane(), "Jane Doe", lure(1));
        assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
    }

    #[test]
    fn accepttp_takes_the_latest_offer_and_reports_a_refusal() {
        let mut rig = Rig::new();
        assert!(error(&rig.accept("tp", Some(&jane().to_string()))).contains("no teleport offer"));
        rig.offer(jane(), "Jane Doe", lure(1));
        rig.offer(jane(), "Jane Doe", lure(2));
        let answer = rig.accept("tp", Some("Jane Doe"));
        assert_eq!(rig.calls(), [Call::AcceptTp(lure(2))]);
        assert!(rig.commands.teleport_failed("the offer has expired").is_some());
        assert_eq!(error(&answer), "the offer has expired");
    }

    #[test]
    fn offers_are_forgotten_with_the_session_and_requests_with_home() {
        let mut rig = Rig::new();
        rig.offer(jane(), "Jane Doe", lure(1));
        let waiting = rig.command(Request::Tp(Rig::words(&["1", "2", "3"])));
        let sitting = rig.command(Request::Sit(other_object().to_string()));
        rig.calls();
        rig.commands.session_lost();
        assert!(error(&waiting).contains("session was lost"));
        assert!(error(&sitting).contains("session was lost"));
        assert!(error(&rig.accept("tp", Some("Jane Doe"))).contains("no teleport offer"));

        // Sent home after asking: the answer must not take the bot away.
        rig.command(Request::AskTp {
            to: jane().to_string(),
            message: String::new(),
        });
        rig.calls();
        rig.commands.forget_requests();
        rig.offer(jane(), "Jane Doe", lure(3));
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn an_offer_that_cannot_be_accepted_now_is_kept() {
        let mut rig = Rig::new();
        rig.command(Request::AskTp {
            to: jane().to_string(),
            message: String::new(),
        });
        rig.calls();
        rig.grid.offline = true;
        rig.offer(jane(), "Jane Doe", lure(1));
        rig.grid.offline = false;
        rig.accept("tp", Some("Jane Doe"));
        assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
    }

    // ------------------------------------------- requests and their rules

    const ANIM: i32 = 0x10;
    const ATTACH: i32 = 0x20;
    const CONTROLS: i32 = 0x4;

    fn ball() -> Uuid {
        Uuid::from_bytes([0xBA; 16])
    }

    fn other_ball() -> Uuid {
        Uuid::from_bytes([0xBB; 16])
    }

    fn john() -> Uuid {
        Uuid::from_bytes([9; 16])
    }

    /// The script in an object: one per object here.
    fn script_of(object: Uuid) -> Uuid {
        Uuid::from_u128(object.as_u128() ^ 0xFF)
    }

    fn transaction(byte: u8) -> Uuid {
        Uuid::from_bytes([byte; 16])
    }

    fn notecards() -> Uuid {
        Uuid::from_bytes([0x70; 16])
    }

    /// What the offer with this transaction offers, as it lies in the
    /// avatar's inventory.
    fn offered_item(byte: u8) -> Uuid {
        Uuid::from_u128(transaction(byte).as_u128() ^ 0xF00D)
    }

    impl Rig {
        /// The requests that wait, as `perms status` shows them after
        /// the rules.
        fn waiting(&mut self) -> Vec<String> {
            self.commands.requests_status()
        }

        /// A script in `object`, which says Jane Doe owns it, asks.
        fn asks(&mut self, object: Uuid, permissions: i32) {
            let item = script_of(object);
            self.commands.permission_request(
                object,
                item,
                "Dance Ball",
                "Jane Doe",
                permissions,
                None,
                Some(&mut self.grid),
                self.now,
            );
        }

        /// The simulator says who owns `object`.
        fn owned(&mut self, object: Uuid, owner: Uuid, group: Uuid) {
            self.commands.object_owner(object, owner, group, Some(&mut self.grid), self.now);
        }

        /// A script in an object of Jane Doe's asks, and the simulator
        /// confirms the owner.
        fn janes_asks(&mut self, object: Uuid, permissions: i32) {
            self.asks(object, permissions);
            self.owned(object, jane(), Uuid::nil());
            self.grid.calls.retain(|call| !matches!(call, Call::OwnerOf(_)));
        }

        fn gives(&mut self, from: Uuid, name: &str, from_object: bool, from_group: bool, byte: u8) {
            self.gives_a(inventory::ASSET_NOTECARD, from, name, from_object, from_group, byte);
        }

        /// An offer of something of this asset type. An avatar's offer
        /// says which item it is; an object's does not.
        fn gives_a(&mut self, asset_type: i32, from: Uuid, name: &str, from_object: bool, from_group: bool, byte: u8) {
            let offer = InventoryOffer {
                from,
                name: name.to_string(),
                from_group,
                from_object,
                transaction: transaction(byte),
                asset_type,
                text: "Rules".to_string(),
                item: (!from_object).then(|| offered_item(byte)),
            };
            self.commands.inventory_offer(offer, Some(&mut self.grid), self.now);
        }

        /// The inventory worker says where notecards go.
        fn files(&mut self) {
            let (id, what) = self.job();
            assert_eq!(what, What::SystemFolder(inventory::ASSET_NOTECARD));
            self.answer(id, Ok(Outcome::Folder(notecards())));
        }

        fn janes_name(&mut self) {
            let names = Names {
                legacy: "Jane Doe".to_string(),
                display: "Jane".to_string(),
            };
            self.commands
                .names_resolved(&[(jane(), names)], &[], Some(&mut self.grid), self.now);
        }

        fn decide_late(&mut self) {
            self.commands.requests_due(Some(&mut self.grid), self.now);
        }
    }

    #[test]
    fn accept_tp_takes_the_latest_offer_or_the_named_avatars() {
        let mut rig = Rig::new();
        assert_eq!(error(&rig.accept("tp", None)), "no teleport offer waits");
        rig.offer(john(), "John Roe", lure(5));
        rig.offer(jane(), "Jane Doe", lure(1));
        rig.told();

        // A name the grid may not know is compared, not looked up.
        assert_eq!(
            error(&rig.accept("tp", Some("Nobody Here"))),
            "there is no teleport offer from Nobody Here"
        );
        assert_eq!(rig.calls(), []);
        assert!(!rig.commands.take_manual());

        // Without a name: the one that came last. The other still waits.
        let answer = rig.accept("tp", None);
        assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
        assert!(rig.commands.take_manual());
        assert_eq!(
            rig.told(),
            [format!("control: accept tp: teleport offer from Jane Doe <{}>: accepted", jane())]
        );
        rig.commands.arrived("Elsewhere");
        assert_eq!(ok(&answer), Some("arrived in Elsewhere".to_string()));
        assert_eq!(rig.waiting(), [format!("waiting: tp from John Roe <{}>", john())]);

        // By UUID.
        rig.accept("tp", Some(&john().to_string()));
        assert_eq!(rig.calls(), [Call::AcceptTp(lure(5))]);
        assert_eq!(error(&rig.accept("tp", None)), "no teleport offer waits");
    }

    #[test]
    fn a_request_for_money_is_never_accepted() {
        let mut rig = Rig::new();
        rig.asks(ball(), 0x2 | ANIM);
        assert_eq!(rig.calls(), [], "not even the owner is asked for");
        let told = rig.told();
        assert!(
            told[0].contains("cannot be accepted: it asks for permission to take money from the avatar"),
            "{told:?}"
        );
        assert_eq!(rig.waiting(), [] as [&str; 0]);
        assert_eq!(error(&rig.accept("anim", None)), "no request of kind `anim` waits");
        // Nor a request for nothing.
        rig.asks(ball(), 0);
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn a_script_that_asks_again_has_one_request_waiting() {
        let mut rig = Rig::new();
        // Twice before the owner is known, and once more after.
        rig.asks(ball(), ANIM);
        rig.asks(ball(), ANIM);
        rig.owned(ball(), jane(), Uuid::nil());
        assert_eq!(rig.waiting().len(), 1);
        rig.janes_asks(ball(), ANIM | CONTROLS);
        assert_eq!(
            rig.waiting(),
            [format!(
                "waiting: anim, controls from Dance Ball <{}> of Jane Doe <{}>",
                ball(),
                jane()
            )]
        );
        // Another object's is another request.
        rig.janes_asks(other_ball(), ANIM);
        assert_eq!(rig.waiting().len(), 2);
        // A newer request that RLV has the bot accept closes the one that
        // waited, and so does one that can never be.
        rig.hold(&["acceptpermission"]);
        rig.janes_asks(ball(), ATTACH);
        assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ATTACH)]);
        assert_eq!(rig.waiting().len(), 1);
        rig.asks(other_ball(), 0x2);
        assert_eq!(rig.waiting(), [] as [&str; 0]);
    }

    #[test]
    fn accept_finds_a_request_by_its_object_or_its_owner() {
        let mut rig = Rig::new();
        rig.janes_asks(ball(), ANIM);
        rig.janes_asks(other_ball(), ANIM);
        // And an object of John Roe's.
        let johns = Uuid::from_bytes([0xBC; 16]);
        rig.commands.permission_request(
            johns,
            script_of(johns),
            "Lamp",
            "John Roe",
            ATTACH,
            None,
            Some(&mut rig.grid),
            rig.now,
        );
        rig.owned(johns, john(), Uuid::nil());
        rig.calls();
        rig.told();

        // The object that asked first, though another asked later.
        ok(&rig.accept("anim", Some(&ball().to_string())));
        assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM)]);
        assert_eq!(rig.waiting().len(), 2);
        // An owner by name; not one who owns nothing that asked for it.
        assert_eq!(
            error(&rig.accept("attach", Some("Jane Doe"))),
            "no request of kind `attach` from Jane Doe waits"
        );
        ok(&rig.accept("anim", Some("jane.doe")));
        assert_eq!(rig.calls(), [Call::Grant(other_ball(), script_of(other_ball()), ANIM)]);
        // Used once.
        assert_eq!(error(&rig.accept("anim", None)), "no request of kind `anim` waits");
        let told = rig.told();
        assert!(
            told[0].starts_with("control: accept anim: permission request (anim) from Dance Ball"),
            "{told:?}"
        );
    }

    #[test]
    fn accept_is_refused_before_anything_is_looked_for() {
        let mut rig = Rig::new();
        rig.janes_asks(ball(), ANIM);
        let unknown = error(&rig.accept("money", None));
        assert!(
            unknown.contains("`money` is no kind of request") && unknown.contains("`camera`"),
            "{unknown}"
        );
        assert!(error(&rig.accept("anim", Some("Jane van Doe"))).contains("neither a UUID nor"));
        // Not connected: the request still waits afterwards.
        let (reply, answer) = mpsc::channel();
        let request = Request::Accept {
            kind: "anim".to_string(),
            who: None,
            pay: None,
            only: None,
        };
        rig.commands.handle(request, reply, None::<&mut FakeGrid>, rig.now);
        assert_eq!(error(&answer), NOT_CONNECTED);
        rig.grid.offline = true;
        assert_eq!(error(&rig.accept("anim", None)), NOT_CONNECTED);
        rig.grid.offline = false;
        assert_eq!(rig.waiting().len(), 1);
        ok(&rig.accept("anim", None));
    }

    #[test]
    fn an_inventory_offer_that_waits_asks_the_grid_nothing_until_it_is_accepted() {
        let mut rig = Rig::new();
        for byte in 1..=3 {
            rig.gives(jane(), "Jane Doe", false, false, byte);
        }
        rig.gives(john(), "John Roe", false, false, 9);
        assert!(rig.grid.jobs.is_empty(), "the inventory is not read for an offer that waits");
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.waiting().len(), 4, "every offer waits");
        assert_eq!(
            rig.told()[0],
            format!(
                "inventory offer from Jane Doe <{}> (notecard Rules): waits; `rslbot ctl accept inventory` accepts it",
                jane()
            )
        );

        // The latest of the named avatar.
        let answer = rig.accept("inventory", Some("Jane Doe"));
        assert!(answer.try_recv().is_err(), "not answered before the answer has gone out");
        rig.files();
        assert_eq!(rig.calls(), [Call::AcceptInventory(jane(), false, transaction(3), notecards())]);
        assert_eq!(ok(&answer), Some(format!("accepted notecard Rules from Jane Doe <{}>", jane())));
        assert_eq!(rig.waiting().len(), 3);
        assert!(rig.told()[0].starts_with("control: accept inventory: inventory offer from Jane Doe"));
        // The latest of all.
        rig.accept("inventory", None);
        rig.files();
        assert_eq!(rig.calls(), [Call::AcceptInventory(john(), false, transaction(9), notecards())]);
        assert_eq!(
            error(&rig.accept("inventory", Some("John Roe"))),
            "no request of kind `inventory` from John Roe waits"
        );
    }

    #[test]
    fn an_offer_whose_folder_cannot_be_found_keeps_waiting() {
        let mut rig = Rig::new();
        // No inventory service: the command is refused, and the offer
        // waits on.
        rig.grid.no_inventory = true;
        rig.gives(jane(), "Jane Doe", false, false, 1);
        assert_eq!(error(&rig.accept("inventory", None)), inventory::NO_SERVICE);
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.waiting().len(), 1);

        // The grid does not answer the command's question.
        rig.grid.no_inventory = false;
        let answer = rig.accept("inventory", None);
        let (id, _) = rig.job();
        rig.answer(id, Err(Failed::TimedOut));
        assert!(error(&answer).contains("did not say within 50 s which folder"));
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.waiting().len(), 1);
        // Or says that it cannot.
        rig.gives(john(), "John Roe", false, false, 2);
        let answer = rig.accept("inventory", None);
        let (id, _) = rig.job();
        rig.answer(id, Err(Failed::Reason("the inventory request failed".to_string())));
        assert_eq!(error(&answer), "the inventory request failed");
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.waiting().len(), 2);
        // A worker that never answers is given up on.
        let answer = rig.accept("inventory", None);
        assert_eq!(rig.commands.next_deadline(), Some(rig.now + inventory::LIMIT + JOB_GRACE));
        rig.commands.tick(rig.now + inventory::LIMIT + JOB_GRACE);
        assert!(error(&answer).contains("which folder"));
        assert_eq!(rig.waiting().len(), 2);
        // A change of simulator while the folder is looked for.
        rig.gives(john(), "John Roe", false, false, 3);
        let answer = rig.accept("inventory", None);
        rig.commands.simulator_changed();
        assert!(matches!(answer.try_recv(), Ok(Response::Error(_))));
        assert_eq!(rig.waiting().len(), 3);
        // And the end of the session, which also ends the waiting.
        let answer = rig.accept("inventory", None);
        rig.commands.session_lost();
        assert!(error(&answer).contains("session was lost"));
        assert_eq!(rig.waiting(), [] as [&str; 0]);
    }

    #[test]
    fn an_objects_offer_that_waits_can_be_accepted_by_its_owners_name() {
        let mut rig = Rig::new();
        rig.gives(jane(), "Vendor", true, false, 1);
        assert_eq!(rig.commands.take_name_lookups(), [jane()]);
        rig.janes_name();
        assert_eq!(
            rig.waiting(),
            [format!(
                "waiting: inventory from the object \"Vendor\" of Jane Doe <{}>: notecard Rules",
                jane()
            )]
        );
        assert_eq!(
            error(&rig.accept("inventory", Some("John Roe"))),
            "no request of kind `inventory` from John Roe waits"
        );
        rig.accept("inventory", Some("Jane Doe"));
        rig.files();
        assert_eq!(rig.calls(), [Call::AcceptInventory(jane(), true, transaction(1), notecards())]);
    }

    #[test]
    fn waiting_requests_end_with_the_session_and_scripts_with_the_region() {
        let mut rig = Rig::new();
        rig.offer(jane(), "Jane Doe", lure(1));
        rig.gives(jane(), "Jane Doe", false, false, 1);
        rig.janes_asks(ball(), ANIM);
        rig.asks(other_ball(), ANIM);
        assert_eq!(rig.waiting().len(), 3);
        // Another simulator: the scripts stayed behind, decided or not.
        rig.commands.simulator_changed();
        assert_eq!(rig.waiting().len(), 2);
        rig.owned(other_ball(), jane(), Uuid::nil());
        assert_eq!(rig.waiting().len(), 2);
        assert_eq!(rig.commands.next_deadline(), None);
        rig.commands.session_lost();
        assert_eq!(rig.waiting(), [] as [&str; 0]);
    }

    // --------------------------------------------------------------- touch

    #[test]
    fn touch_answers_at_once_for_a_known_object() {
        let mut rig = Rig::new();
        rig.described(other_object(), Placement::InWorld, 2.0);
        assert_eq!(ok(&rig.command(Request::Touch(other_object().to_string(), Aim::default()))), None);
        assert_eq!(rig.calls(), [Call::Touch(other_object())]);
        assert!(!rig.commands.take_manual());
        // Where the click lands goes with it: the middle of face 0, or
        // where the command aimed it.
        let aimed = Click { face: 2, at: [0.5, 0.9] };
        assert_eq!(ok(&rig.command(Request::Touch(other_object().to_string(), aimed.into()))), None);
        assert_eq!(rig.grid.clicks, [Click::default(), aimed]);
    }

    #[test]
    fn touch_takes_the_inventory_item_of_an_attachment() {
        let (radio, item, loose) = (
            Uuid::from_bytes([0x63; 16]),
            Uuid::from_bytes([0x64; 16]),
            Uuid::from_bytes([0x65; 16]),
        );
        let mut rig = Rig::new();
        rig.grid.worn = vec![(radio, item)];
        // Answered at once, with the attachment's root prim touched and
        // no scan started for the item's UUID.
        assert_eq!(ok(&rig.command(Request::Touch(item.to_string(), Aim::default()))), None);
        assert_eq!(rig.calls(), [Call::Touch(radio)]);
        // An object item that is not attached is waited for: scenarios
        // "Inventory item that is not attached" and "An item that is not
        // attached in time".
        let start = rig.now;
        let answer = rig.command(Request::Touch(loose.to_string(), Aim::default()));
        rig.items_are(loose, vec![object_item(loose)]);
        assert_eq!(rig.commands.next_deadline(), Some(start + TOUCH_WAIT));
        rig.commands.tick(start + TOUCH_WAIT - Duration::from_millis(1));
        not_answered(&answer);
        rig.commands.tick(start + TOUCH_WAIT);
        assert_eq!(
            error(&answer),
            format!("item {loose} is not attached to the avatar, and was not within 10 s")
        );
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.commands.next_deadline(), None);
    }

    /// An object item of the inventory with this id.
    fn object_item(id: Uuid) -> Item {
        Item {
            id,
            ..item("Player", ASSET_OBJECT, 0)
        }
    }

    #[test]
    fn a_touch_waits_for_its_item_to_be_attached() {
        // Scenario "A HUD shown after the script started", with `--prim`.
        let mut rig = wearing_player(true);
        rig.grid.worn.clear();
        let answer = rig.command(touch_prim(hud_item(), "Play", 3));
        rig.items_are(hud_item(), vec![object_item(hud_item())]);
        rig.now += Duration::from_secs(3);
        // Another attachment does not end the wait.
        rig.commands
            .attached(Uuid::from_bytes([0x66; 16]), 31, Some(&mut rig.grid), rig.now);
        not_answered(&answer);
        rig.grid.worn = vec![(object_id(40), hud_item())];
        assert!(
            !rig.commands.attached(hud_item(), 31, Some(&mut rig.grid), rig.now),
            "no attach asked for it"
        );
        assert_eq!(ok(&answer), None);
        assert_eq!(rig.calls(), [Call::Touch(object_id(41))]);
        assert_eq!(
            rig.grid.clicks,
            [Click {
                face: 3,
                ..Click::default()
            }]
        );
        assert_eq!(rig.commands.next_deadline(), None);
        // Attached while the inventory was asked: not waited for.
        rig.grid.worn.clear();
        let answer = rig.command(touch_prim(hud_item(), "Play", 0));
        rig.grid.worn = vec![(object_id(40), hud_item())];
        rig.items_are(hud_item(), vec![object_item(hud_item())]);
        assert_eq!(ok(&answer), None);
        assert_eq!(rig.calls(), [Call::Touch(object_id(41))]);
    }

    #[test]
    fn a_touch_that_waits_for_its_item_ends_with_the_session() {
        // Scenario "Session lost while waiting".
        let mut rig = wearing_player(true);
        rig.grid.worn.clear();
        let answer = rig.command(touch_prim(hud_item(), "Play", 0));
        rig.items_are(hud_item(), vec![object_item(hud_item())]);
        rig.commands.session_lost();
        assert_eq!(error(&answer), "the session was lost");
        assert_eq!(rig.commands.next_deadline(), None);
        // The inventory question dropped with the simulator: refused for
        // that reason.
        let answer = rig.command(touch_prim(hud_item(), "Play", 0));
        rig.grid.jobs.clear();
        rig.commands.simulator_changed();
        assert!(error(&answer).contains("changed simulator"));
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn touch_waits_for_a_scan_and_reports_how_it_ended() {
        let mut rig = Rig::new();
        // No inventory service: an unknown UUID is no item the touch waits for.
        rig.grid.no_inventory = true;
        rig.grid.touch = Ok(Touch::Waiting);
        let found = rig.command(Request::Touch(other_object().to_string(), Aim::default()));
        let missing = rig.command(Request::Touch(jane().to_string(), Aim::default()));
        assert!(found.try_recv().is_err() && missing.try_recv().is_err());
        rig.commands.touched(other_object());
        assert_eq!(ok(&found), None);
        assert!(missing.try_recv().is_err());
        rig.commands.touch_failed(jane(), "object is not known to the bot");
        assert!(error(&missing).contains("not known"));

        let lost = rig.command(Request::Touch(jane().to_string(), Aim::default()));
        rig.commands.session_lost();
        assert!(error(&lost).contains("session was lost"));
    }

    #[test]
    fn touch_is_refused_when_the_object_is_unknown() {
        // Scenario "A UUID that is no object item": the inventory is asked,
        // and the touch is then refused as it was before.
        let mut rig = Rig::new();
        rig.grid.touch = Err("object is not known to the bot".to_string());
        let answer = rig.command(Request::Touch(other_object().to_string(), Aim::default()));
        assert!(answer.try_recv().is_err());
        assert_eq!(rig.calls(), []);
        rig.items_are(other_object(), vec![]);
        assert!(error(&answer).contains("not known"));
        assert_eq!(rig.calls(), [Call::Touch(other_object())]);
        // A notecard is no object item either.
        let answer = rig.command(Request::Touch(other_object().to_string(), Aim::default()));
        let mut notecard = item("Rules", ASSET_NOTECARD, 0);
        notecard.id = other_object();
        rig.items_are(other_object(), vec![notecard]);
        assert!(error(&answer).contains("not known"));
        // Without an inventory service, nothing is asked.
        rig.grid.no_inventory = true;
        assert!(error(&rig.command(Request::Touch(other_object().to_string(), Aim::default()))).contains("not known"));
        assert!(rig.grid.jobs.is_empty());
        assert_eq!(rig.commands.next_deadline(), None);
    }

    /// The HUD `Player` the avatar wears, made from the item `hud_item()`:
    /// its root prim 40 and the child prims `Play`, `Play all`, `Next
    /// Page` and two named `Object`, each named where `named` says so.
    fn wearing_player(named: bool) -> Rig {
        let mut rig = Rig::new();
        let own = rig.grid.own;
        let prims = [
            (40, "Player"),
            (41, "Play"),
            (42, "Play all"),
            (43, "Next Page"),
            (44, "Object"),
            (45, "Object"),
        ];
        rig.grid.sightings = prims
            .iter()
            .map(|(n, name)| Sighting {
                attachment: true,
                child: *n != 40,
                ..seen(*n, 0.0, named.then_some((*name, own)))
            })
            .collect();
        let ids: Vec<Uuid> = prims.iter().map(|(n, _)| object_id(*n)).collect();
        for prim in &ids {
            let mut linkset = vec![*prim];
            linkset.extend(ids.iter().filter(|other| *other != prim));
            let thing = Thing {
                placement: Placement::Hud,
                prims: linkset,
                distance: Some(0.0),
            };
            rig.grid.things.push((*prim, thing));
        }
        rig.grid.worn = vec![(object_id(40), hud_item())];
        rig
    }

    fn hud_item() -> Uuid {
        Uuid::from_bytes([0x64; 16])
    }

    /// `touch` of `object` with `--prim` and `--face`.
    fn touch_prim(object: Uuid, prim: &str, face: i32) -> Request {
        let click = Click { face, ..Click::default() };
        let aim = Aim {
            prim: Some(prim.to_string()),
            click,
        };
        Request::Touch(object.to_string(), aim)
    }

    #[test]
    fn a_touch_clicks_the_prim_it_names() {
        // Scenarios "A button of a HUD", "The root prim by its name",
        // "Whatever the case" and "The whole name" of "The prim a touch
        // names", and "A touch of a prim whose names the bot has" of
        // "Object scan".
        let mut rig = wearing_player(true);
        assert_eq!(ok(&rig.command(touch_prim(hud_item(), "Play", 3))), None);
        assert_eq!(rig.calls(), [Call::Touch(object_id(41))], "no scan, no properties");
        assert_eq!(
            rig.grid.clicks,
            [Click {
                face: 3,
                ..Click::default()
            }]
        );
        for (name, prim) in [(" next page ", 43), ("PLAY", 41), ("play all", 42), ("player", 40)] {
            assert_eq!(ok(&rig.command(touch_prim(hud_item(), name, 0))), None);
            assert_eq!(rig.calls(), [Call::Touch(object_id(prim))], "{name}");
        }
        // Given by a child prim: the whole linkset is looked at.
        assert_eq!(ok(&rig.command(touch_prim(object_id(43), "Player", 0))), None);
        assert_eq!(rig.calls(), [Call::Touch(object_id(40))]);
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn a_prim_name_that_matches_no_prim_or_several_is_refused() {
        // Scenarios "No such prim" and "Two prims of one name".
        let mut rig = wearing_player(true);
        take_refusals();
        let reason = error(&rig.command(touch_prim(hud_item(), "Pause", 0)));
        assert_eq!(reason, format!("no prim of {} is named \"Pause\"", hud_item()));
        // The operator log names the prim's name and the object.
        assert_eq!(take_refusals(), [format!("control: touch refused: {reason}")]);
        let reason = error(&rig.command(touch_prim(hud_item(), "object", 0)));
        assert!(
            reason.starts_with(&format!("2 prims of {} are named \"object\"", hud_item())),
            "{reason}"
        );
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn a_touch_asks_for_the_names_of_the_prims_and_waits_for_them() {
        // Scenario "Names asked for", and "A touch of a prim starts the
        // scan" of "Object scan".
        let mut rig = wearing_player(false);
        let answer = rig.command(touch_prim(hud_item(), "Play", 0));
        assert!(answer.try_recv().is_err());
        assert_eq!(rig.calls(), [Call::Reach(None), Call::Properties(vec![40, 41, 42, 43, 44, 45])]);
        // A look before the names have come asks again, as the session
        // allows.
        rig.now += Duration::from_millis(250);
        rig.look();
        assert!(answer.try_recv().is_err());
        rig.calls();
        let own = rig.grid.own;
        for (n, name) in [
            (40, "Player"),
            (41, "Play"),
            (42, "Play all"),
            (43, "Next Page"),
            (44, "Object"),
            (45, "Object"),
        ] {
            rig.name_object(n, name, own);
        }
        rig.now += Duration::from_millis(250);
        rig.look();
        assert_eq!(ok(&answer), None);
        assert_eq!(rig.calls(), [Call::Touch(object_id(41))]);
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn a_touch_is_refused_when_the_names_do_not_come() {
        // Scenario "Names that do not come": a name that came does not
        // decide it while others are lacking.
        let mut rig = wearing_player(false);
        let own = rig.grid.own;
        rig.name_object(40, "Player", own);
        rig.name_object(41, "Play", own);
        let answer = rig.command(touch_prim(hud_item(), "Play", 0));
        rig.now += Duration::from_millis(9_750);
        rig.look();
        assert!(answer.try_recv().is_err());
        rig.now += Duration::from_millis(250);
        rig.look();
        let reason = error(&answer);
        assert!(
            reason.starts_with(&format!("the simulator did not name 4 of the 6 prims of {}", hud_item())),
            "{reason}"
        );
        assert!(!rig.calls().contains(&Call::Touch(object_id(41))));
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn a_touch_of_a_prim_that_waits_ends_with_the_session_or_the_region() {
        let mut rig = wearing_player(false);
        let answer = rig.command(touch_prim(hud_item(), "Play", 0));
        rig.commands.session_lost();
        assert_eq!(error(&answer), "the session was lost");
        let answer = rig.command(touch_prim(hud_item(), "Play", 0));
        rig.commands.fail_scans("the avatar left the region");
        assert_eq!(error(&answer), "the avatar left the region");
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn a_touch_of_a_prim_is_held_to_the_rules_of_its_object() {
        // Scenario "A prim under a restriction".
        let mut rig = wearing_player(true);
        rig.hold(&["touchhud"]);
        held_back(&rig.command(touch_prim(hud_item(), "Play", 0)), "touchhud");
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn a_touch_of_a_prim_waits_for_its_object_to_be_described() {
        // The session would touch an object it describes later itself:
        // the prim is found once it is described.
        let door = object_id(0x61);
        let mut rig = Rig::new();
        let answer = rig.command(touch_prim(door, "door", 0));
        rig.items_are(door, vec![]);
        assert_eq!(rig.calls(), [Call::LookFor(door)]);
        assert!(answer.try_recv().is_err());
        rig.grid.sightings = vec![seen(0x61, 3.0, Some(("Door", john())))];
        rig.now_described(door, Placement::InWorld, 3.0);
        assert_eq!(ok(&answer), None);
        assert_eq!(rig.calls(), [Call::Touch(door)]);
        // One the look does not turn up: not known.
        let ghost = object_id(0x63);
        let answer = rig.command(touch_prim(ghost, "Door", 0));
        rig.items_are(ghost, vec![]);
        rig.never_described(ghost);
        not_known(&answer, ghost);
    }

    impl Rig {
        /// `touch` as a command of a handler held to every restriction.
        fn handler_touch(&mut self, object: Uuid) -> Receiver<Response> {
            let (reply, answer) = mpsc::channel();
            let request = Request::Touch(object.to_string(), Aim::default());
            let origin = Origin::Handler(crate::handler::Standing::Held);
            self.commands.handle_from(origin, request, reply, Some(&mut self.grid), self.now);
            answer
        }
    }

    #[test]
    fn a_touch_is_written_three_ways() {
        let (door, hat, ghost) = (
            Uuid::from_bytes([0x61; 16]),
            Uuid::from_bytes([0x62; 16]),
            Uuid::from_bytes([0x63; 16]),
        );
        let mut rig = Rig::new();
        // No inventory service: an unknown UUID is no item the touch waits for.
        rig.grid.no_inventory = true;
        take_refusals();
        // A handler's, refused in the call that gave it: no line.
        rig.described(door, Placement::InWorld, 1.0);
        rig.hold(&["touchworld"]);
        assert!(error(&rig.handler_touch(door)).starts_with("touchworld, held by "));
        assert_eq!(take_refusals(), [] as [String; 0]);
        // Refused after its look: no line either.
        rig.lift_all();
        rig.hold(&["touchattach"]);
        let answer = rig.handler_touch(hat);
        assert_eq!(rig.calls(), [Call::LookFor(hat)]);
        rig.now_described(hat, Placement::WornBy(jane()), 2.0);
        assert!(error(&answer).starts_with("touchattach, held by "));
        assert_eq!(take_refusals(), [] as [String; 0]);
        // The session lost while it looks: its giver's line.
        let answer = rig.handler_touch(ghost);
        rig.commands.session_lost();
        assert_eq!(error(&answer), "the session was lost");
        assert_eq!(take_refusals(), ["handler: touch refused: the session was lost"]);
        // Held by the simulator connection: written as `control`.
        rig.lift_all();
        rig.grid.touch = Ok(Touch::Waiting);
        let answer = rig.handler_touch(door);
        rig.commands.touched(door);
        assert_eq!(answer.try_recv(), Ok(Response::Ok(None)));
        assert_eq!(take_refusals(), [] as [String; 0]);
        let answer = rig.handler_touch(door);
        rig.commands.touch_failed(door, "object is not known to the bot");
        error(&answer);
        assert_eq!(take_refusals(), ["control: touch refused: object is not known to the bot"]);
        let answer = rig.handler_touch(door);
        rig.commands.session_lost();
        error(&answer);
        assert_eq!(take_refusals(), ["control: touch refused: the session was lost"]);
        // The operator's refusals are its own lines.
        let answer = rig.command(Request::Touch("nothing".into(), Aim::default()));
        error(&answer);
        assert_eq!(take_refusals(), ["control: touch refused: \"nothing\" is not an object's UUID"]);
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn a_touch_that_looks_is_decided_by_the_restrictions_in_force_when_it_is_described() {
        let (door, gate) = (Uuid::from_bytes([0x61; 16]), Uuid::from_bytes([0x62; 16]));
        let aimed = Click { face: 3, at: [0.1, 0.2] };
        let mut rig = Rig::new();
        // No inventory service: an unknown UUID is no item the touch waits for.
        rig.grid.no_inventory = true;
        rig.hold(&["touchattach"]);
        let answer = rig.command(Request::Touch(door.to_string(), aimed.into()));
        assert_eq!(rig.calls(), [Call::LookFor(door)]);
        // A restriction that holds what is in the world comes into force.
        rig.lift_all();
        rig.hold(&["touchworld"]);
        rig.now_described(door, Placement::InWorld, 3.0);
        held_back(&answer, "touchworld");
        assert_eq!(rig.calls(), []);
        // One lifted meanwhile: touched, where it was aimed.
        rig.lift_all();
        rig.hold(&["touchattach"]);
        let answer = rig.command(Request::Touch(gate.to_string(), aimed.into()));
        rig.lift_all();
        rig.calls();
        rig.now_described(gate, Placement::InWorld, 3.0);
        assert_eq!(answer.try_recv(), Ok(Response::Ok(None)));
        assert_eq!(rig.calls(), [Call::Touch(gate)]);
        assert_eq!(rig.grid.clicks, [aimed]);
        // A look that ends without a description: refused as an unknown
        // object is.
        let ghost = Uuid::from_bytes([0x63; 16]);
        rig.hold(&["touchattach"]);
        let answer = rig.command(Request::Touch(ghost.to_string(), aimed.into()));
        rig.never_described(ghost);
        not_known(&answer, ghost);
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn two_touches_that_look_for_one_object_go_in_the_order_they_were_given() {
        let door = Uuid::from_bytes([0x61; 16]);
        let (first, second) = (Click { face: 1, at: [0.1, 0.1] }, Click { face: 2, at: [0.2, 0.2] });
        let mut rig = Rig::new();
        // No inventory service: an unknown UUID is no item the touch waits for.
        rig.grid.no_inventory = true;
        rig.hold(&["touchattach"]);
        let (reply, answers) = mpsc::channel();
        for click in [first, second] {
            let request = Request::Touch(door.to_string(), click.into());
            rig.commands.handle(request, reply.clone(), Some(&mut rig.grid), rig.now);
        }
        assert_eq!(rig.calls(), [Call::LookFor(door), Call::LookFor(door)]);
        rig.now_described(door, Placement::InWorld, 3.0);
        assert_eq!(rig.calls(), [Call::Touch(door), Call::Touch(door)]);
        assert_eq!(rig.grid.clicks, [first, second]);
        assert_eq!(answers.try_iter().count(), 2);
    }

    #[test]
    fn a_touch_a_payment_a_prices_and_a_sit_that_look_for_one_object_go_on_in_that_order() {
        use crate::payments::{Interface, Ledger, PaymentsConfig};
        let thing = Uuid::from_bytes([0x61; 16]);
        let mut rig = Rig::new();
        // No inventory service: an unknown UUID is no item the touch waits for.
        rig.grid.no_inventory = true;
        let config = PaymentsConfig {
            limit: None,
            renew: None,
            perms: [true; 4],
            whitelist: None,
            blacklist: Vec::new(),
            unlimited: Vec::new(),
        };
        rig.commands.set_payments(Some(config.clone()), Ledger::from_config(&config));
        rig.hold(&["touchattach", "sittp:20"]);
        // Given last first.
        let sit = rig.command(Request::Sit(thing.to_string()));
        let (reply, prices) = mpsc::channel();
        let request = Request::Prices(thing.to_string());
        rig.commands
            .money_command(Origin::Operator, Interface::Ctl, request, reply, Some(&mut rig.grid), rig.now);
        let (reply, pay) = mpsc::channel();
        let request = Request::Pay {
            amount: 10,
            payee: crate::control::PayTo::Object(thing),
            description: None,
        };
        rig.commands
            .money_command(Origin::Operator, Interface::Ctl, request, reply, Some(&mut rig.grid), rig.now);
        let touch = rig.command(Request::Touch(thing.to_string(), Aim::default()));
        assert_eq!(rig.calls(), [(); 4].map(|()| Call::LookFor(thing)));
        rig.grid.money.push((thing, thing, true));
        rig.now_described(thing, Placement::InWorld, 3.0);
        assert_eq!(
            rig.calls(),
            [
                Call::Touch(thing),
                Call::PayPrice(thing),
                Call::OwnerOf(thing),
                Call::PayPrice(thing),
                Call::OwnerOf(thing),
                Call::Sit(thing),
            ]
        );
        assert_eq!(touch.try_recv(), Ok(Response::Ok(None)));
        not_answered(&pay);
        not_answered(&prices);
        not_answered(&sit);
    }

    #[test]
    fn touches_the_simulator_connection_holds_end_each_for_its_own_object() {
        let (door, gate) = (Uuid::from_bytes([0x61; 16]), Uuid::from_bytes([0x62; 16]));
        let mut rig = Rig::new();
        // No inventory service: an unknown UUID is no item the touch waits for.
        rig.grid.no_inventory = true;
        rig.grid.touch = Ok(Touch::Waiting);
        let touch = |rig: &mut Rig, object: Uuid| rig.command(Request::Touch(object.to_string(), Aim::default()));
        let (one, two, three) = (touch(&mut rig, door), touch(&mut rig, gate), touch(&mut rig, door));
        rig.commands.touched(door);
        assert_eq!(one.try_recv(), Ok(Response::Ok(None)));
        assert_eq!(three.try_recv(), Ok(Response::Ok(None)));
        not_answered(&two);
        rig.commands.touched(door);
        not_answered(&two);
        rig.commands.touch_failed(gate, "object is not known to the bot");
        assert_eq!(error(&two), "object is not known to the bot");
        let (four, five) = (touch(&mut rig, door), touch(&mut rig, gate));
        rig.commands.touch_failed(door, "gone");
        assert_eq!(error(&four), "gone");
        not_answered(&five);
        rig.commands.session_lost();
        assert_eq!(error(&five), "the session was lost");
        assert_eq!(rig.commands.next_deadline(), None);
    }

    // ------------------------------------------------------- the inventory

    use russel_protocol::inventory::{
        Ref, ASSET_ANIMATION, ASSET_BODY_PART, ASSET_CLOTHING, ASSET_LANDMARK, ASSET_NOTECARD, ASSET_OBJECT, ASSET_SOUND,
    };

    /// An inventory item of the tests: its id and its asset's follow from
    /// its name.
    fn item(name: &str, asset_type: i32, flags: u32) -> Item {
        let seed = name.bytes().fold(7u128, |sum, byte| sum * 131 + u128::from(byte));
        Item {
            id: Uuid::from_u128(seed),
            parent: Uuid::from_u128(1),
            name: name.to_string(),
            description: format!("{name}, described"),
            asset_type,
            inv_type: asset_type,
            flags,
            asset_id: Uuid::from_u128(seed + 1),
            owner: Uuid::from_u128(0xA1),
            owner_mask: Some(0x7FFF_FFFF),
            group_mask: 0,
            everyone_mask: 0x8000,
            next_owner_mask: 0x0008_2000,
        }
    }

    fn radio() -> Item {
        item("Radio", ASSET_OBJECT, 5)
    }

    fn hat() -> Item {
        item("Hat", ASSET_OBJECT, 2)
    }

    fn watch() -> Item {
        item("Watch", ASSET_OBJECT, 5)
    }

    fn dance() -> Item {
        item("Dance", ASSET_ANIMATION, 0)
    }

    fn bell() -> Item {
        item("Bell", ASSET_SOUND, 0)
    }

    fn club() -> Item {
        item("Club entrance", ASSET_LANDMARK, 0)
    }

    fn shirt() -> Item {
        item("Blue shirt", ASSET_CLOTHING, 4)
    }

    fn path(names: &[&str]) -> Ref {
        Ref::Path(names.iter().map(|name| name.to_string()).collect())
    }

    fn entry(item: &Item, path: &str) -> Entry {
        Entry {
            id: item.id,
            asset_type: item.asset_type,
            flags: item.flags,
            path: path.to_string(),
            owner_mask: item.owner_mask,
        }
    }

    impl Rig {
        /// The one inventory job handed over since the last call.
        fn job(&mut self) -> (u64, What) {
            match &std::mem::take(&mut self.grid.jobs)[..] {
                [(id, _, what)] => (*id, what.clone()),
                other => panic!("expected one inventory job, got {other:?}"),
            }
        }

        fn answer(&mut self, id: u64, result: Result<Outcome, Failed>) {
            self.commands.inventory_answer(id, result, Some(&mut self.grid), self.now);
        }

        /// Answers a touch's question whether `asked` is an item with
        /// `found`.
        fn items_are(&mut self, asked: Uuid, found: Vec<Item>) {
            let (id, what) = self.job();
            assert_eq!(what, What::Items(vec![asked]));
            self.answer(id, Ok(Outcome::Items(found)));
        }

        /// Runs a command that names an item and answers its lookup with
        /// `found`.
        fn with_item(&mut self, request: Request, found: &Item) -> Receiver<Response> {
            let answer = self.command(request);
            let (id, what) = self.job();
            assert!(matches!(what, What::Find(_)), "{what:?}");
            self.answer(id, Ok(Outcome::Found(found.clone())));
            answer
        }

        fn attach(&mut self, item: &str, part: Option<&str>) -> Request {
            let _ = self;
            Request::Attach {
                item: item.to_string(),
                part: part.map(str::to_string),
            }
        }

        fn sim_attached(&mut self, item: &Item, point: u8) -> bool {
            self.grid.attached.push((item.id, point));
            self.commands.attached(item.id, point, Some(&mut self.grid), self.now)
        }

        fn sim_detached(&mut self, item: &Item) -> bool {
            self.grid.attached.retain(|(id, _)| *id != item.id);
            self.commands.detached(item.id, Some(&mut self.grid), self.now)
        }

        fn inventory(&mut self, args: &[&str]) -> Receiver<Response> {
            self.command(Request::Inventory(Rig::words(args)))
        }
    }

    fn not_answered(answer: &Receiver<Response>) {
        assert!(answer.try_recv().is_err(), "answered too early");
    }

    #[test]
    fn inventory_is_listed_when_the_worker_has_answered() {
        let mut rig = Rig::new();
        let answer = rig.inventory(&[]);
        not_answered(&answer);
        // The whole of My Inventory, with 50 s for the grid.
        assert_eq!(rig.grid.jobs[0].1, rig.now + inventory::LIMIT);
        let (id, what) = rig.job();
        assert_eq!(
            what,
            What::List {
                folder: path(&[]),
                recursive: true
            }
        );
        rig.grid.attached = vec![(radio().id, 6)];
        let entries = vec![entry(&radio(), "Objects/Radio"), entry(&hat(), "Objects/Hat")];
        rig.answer(id, Ok(Outcome::Listed(entries)));
        let text = ok(&answer).unwrap();
        // In the order of the paths; the attached one where it is now.
        assert_eq!(
            text,
            format!(
                "{}\tobject\tSkull\t-\tObjects/Hat\t-\n{}\tobject\tRight Hand\tattached\tObjects/Radio\t-",
                hat().id,
                radio().id
            )
        );
        assert_eq!(rig.calls(), []);
        assert!(!rig.commands.take_manual());
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn inventory_passes_its_folder_and_filters_on() {
        let mut rig = Rig::new();
        let answer = rig.inventory(&["-n", "Objects/Bot gear", "-a"]);
        let (id, what) = rig.job();
        assert_eq!(
            what,
            What::List {
                folder: path(&["Objects", "Bot gear"]),
                recursive: false
            }
        );
        rig.grid.attached = vec![(radio().id, 5)];
        let entries = vec![entry(&radio(), "Objects/Bot gear/Radio"), entry(&hat(), "Objects/Bot gear/Hat")];
        rig.answer(id, Ok(Outcome::Listed(entries.clone())));
        // Only what is attached now.
        let text = ok(&answer).unwrap();
        assert_eq!(text.lines().count(), 1);
        assert!(text.ends_with("\tattached\tObjects/Bot gear/Radio\t-"), "{text}");
        // Nothing to list is success without text.
        let answer = rig.inventory(&["-a", "Clothing"]);
        let (id, _) = rig.job();
        rig.answer(id, Ok(Outcome::Listed(vec![entry(&shirt(), "Clothing/Blue shirt")])));
        assert_eq!(ok(&answer), None);
        let answer = rig.inventory(&["Empty"]);
        let (id, _) = rig.job();
        rig.answer(id, Ok(Outcome::Listed(vec![])));
        assert_eq!(ok(&answer), None);
        // A folder by its id.
        rig.inventory(&[&hat().id.to_string()]);
        assert!(matches!(rig.job().1, What::List { folder: Ref::Id(id), recursive: true } if id == hat().id));
    }

    #[test]
    fn inventory_is_refused_before_the_grid_is_asked() {
        let mut rig = Rig::new();
        assert!(error(&rig.inventory(&["-x"])).contains("`-x`"));
        assert!(error(&rig.inventory(&["Objects", "Clothing"])).contains("one folder"));
        assert_eq!(rig.grid.jobs.len(), 0);
        // A simulator without the service.
        rig.grid.no_inventory = true;
        assert_eq!(error(&rig.inventory(&[])), inventory::NO_SERVICE);
        assert_eq!(error(&rig.command(Request::Sound("Sounds/Bell".into()))), inventory::NO_SERVICE);
        rig.grid.no_inventory = false;
        // Not in a region: teleporting, logging out, or between logins.
        rig.grid.offline = true;
        assert_eq!(error(&rig.inventory(&[])), NOT_CONNECTED);
        let (reply, answer) = mpsc::channel();
        let request = Request::Inventory(vec![]);
        rig.commands.handle(request, reply, None::<&mut FakeGrid>, rig.now);
        assert_eq!(error(&answer), NOT_CONNECTED);
        assert_eq!(rig.grid.jobs.len(), 0);
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn inventory_reports_what_the_worker_could_not_do() {
        let mut rig = Rig::new();
        let answer = rig.inventory(&["Nowhere"]);
        let (id, _) = rig.job();
        let reason = "no folder named \"Nowhere\" was found in My Inventory";
        rig.answer(id, Err(Failed::Reason(reason.to_string())));
        assert_eq!(error(&answer), reason);
        // Too much to list in time: the error says what to do about it.
        let answer = rig.inventory(&[]);
        let (id, _) = rig.job();
        rig.answer(id, Err(Failed::TimedOut));
        let reason = error(&answer);
        assert!(reason.contains("longer than 50 s") && reason.contains("name a folder"), "{reason}");
        // A lookup that took too long names what was looked up.
        let answer = rig.command(Request::Sound("Sounds/Bell".into()));
        let (id, _) = rig.job();
        rig.answer(id, Err(Failed::TimedOut));
        let reason = error(&answer);
        assert!(reason.contains("\"Sounds/Bell\"") && reason.contains("50 s"), "{reason}");
    }

    #[test]
    fn a_listing_under_way_fails_with_the_session_or_the_simulator() {
        let mut rig = Rig::new();
        let lost = rig.inventory(&[]);
        let (lost_id, _) = rig.job();
        assert_eq!(rig.commands.next_deadline(), Some(rig.now + inventory::LIMIT + JOB_GRACE));
        rig.commands.session_lost();
        assert!(error(&lost).contains("session was lost"));
        let moved = rig.inventory(&[]);
        let (moved_id, _) = rig.job();
        rig.commands.simulator_changed();
        assert!(error(&moved).contains("changed simulator"));
        assert_eq!(rig.commands.next_deadline(), None);
        // The worker's answers for the dropped jobs come to nothing.
        rig.answer(lost_id, Ok(Outcome::Listed(vec![])));
        rig.answer(moved_id, Ok(Outcome::Found(radio())));
        rig.answer(999, Err(Failed::TimedOut));
        assert!(lost.try_recv().is_err() && moved.try_recv().is_err());
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn a_worker_that_never_answers_is_given_up_on() {
        let mut rig = Rig::new();
        let answer = rig.inventory(&[]);
        let (id, _) = rig.job();
        rig.commands.tick(rig.now + inventory::LIMIT);
        not_answered(&answer);
        rig.commands.tick(rig.now + inventory::LIMIT + JOB_GRACE);
        assert!(error(&answer).contains("name a folder"));
        rig.answer(id, Ok(Outcome::Listed(vec![])));
        assert!(answer.try_recv().is_err());
    }

    // -------------------------------------------------------- attachments

    #[test]
    fn attach_puts_an_object_on_the_named_point() {
        let mut rig = Rig::new();
        let request = rig.attach("Objects/Radio", Some("Left Hand"));
        let answer = rig.command(request);
        let (id, what) = rig.job();
        assert_eq!(what, What::Find(path(&["Objects", "Radio"])));
        assert_eq!(rig.calls(), []);
        rig.answer(id, Ok(Outcome::Found(radio())));
        // The item as the inventory described it, for the simulator.
        assert_eq!(rig.calls(), [Call::Attach(radio(), 5)]);
        not_answered(&answer);
        // Something else turning up is not the answer.
        assert!(!rig.sim_attached(&hat(), 2));
        not_answered(&answer);
        assert!(rig.sim_attached(&radio(), 5));
        let text = ok(&answer).unwrap();
        assert!(
            text.contains("\"Radio\"") && text.contains(&radio().id.to_string()) && text.ends_with("Left Hand"),
            "{text}"
        );
        // Neither the command nor its outcome is a movement.
        assert!(!rig.commands.take_manual());
    }

    #[test]
    fn body_parts_are_read_by_name_and_number() {
        let mut rig = Rig::new();
        for (part, point) in [("left hand", 5), ("5", 5), ("HUD Center", 35), ("r upper arm", 18), ("127", 127)] {
            let request = rig.attach("Objects/Radio", Some(part));
            rig.with_item(request, &radio());
            assert_eq!(rig.calls(), [Call::Attach(radio(), point)], "{part}");
        }
        // What is no attachment point is refused before the grid is asked.
        for part in ["elbow", "Center", "0", "128"] {
            let request = rig.attach("Objects/Radio", Some(part));
            let reason = error(&rig.command(request));
            assert!(
                reason.contains(&format!("\"{part}\"")) && reason.contains("not an attachment point"),
                "{reason}"
            );
        }
        assert_eq!(rig.grid.jobs.len(), 0);
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn attach_without_a_body_part_leaves_the_point_to_the_simulator() {
        let mut rig = Rig::new();
        let request = rig.attach("Objects/Hat", None);
        let answer = rig.with_item(request, &hat());
        assert_eq!(rig.calls(), [Call::Attach(hat(), 0)]);
        // The answer names the point the simulator shows it on.
        assert!(rig.sim_attached(&hat(), 2));
        assert!(ok(&answer).unwrap().ends_with("is attached to Skull"));
        // By UUID.
        let request = rig.attach(&radio().id.to_string(), None);
        rig.command(request);
        assert_eq!(rig.job().1, What::Find(Ref::Id(radio().id)));
    }

    #[test]
    fn attach_adds_to_what_is_on_the_point() {
        let mut rig = Rig::new();
        rig.grid.attached = vec![(watch().id, 5)];
        let request = rig.attach("Objects/Radio", Some("Left Hand"));
        let answer = rig.with_item(request, &radio());
        // The watch is not taken off to make room.
        assert_eq!(rig.calls(), [Call::Attach(radio(), 5)]);
        assert!(rig.sim_attached(&radio(), 5));
        ok(&answer);
        assert_eq!(rig.grid.attached, [(watch().id, 5), (radio().id, 5)]);
    }

    #[test]
    fn attach_refuses_what_is_no_object_or_attached_already() {
        let mut rig = Rig::new();
        let request = rig.attach("Animations/Dance", None);
        let reason = error(&rig.with_item(request, &dance()));
        assert!(
            reason.contains("\"Dance\"") && reason.contains("is an animation, not an object"),
            "{reason}"
        );
        rig.grid.attached = vec![(radio().id, 5)];
        let request = rig.attach("Objects/Radio", Some("Chest"));
        let reason = error(&rig.with_item(request, &radio()));
        assert!(
            reason.contains("\"Radio\"") && reason.contains("attached to Left Hand already"),
            "{reason}"
        );
        // An item that cannot be found.
        let request = rig.attach("Objects/Dish", None);
        let answer = rig.command(request);
        let (id, _) = rig.job();
        rig.answer(id, Err(Failed::Reason("no item named \"Dish\" was found in \"Objects\"".into())));
        assert!(error(&answer).contains("\"Dish\""));
        // Nothing went to the simulator for any of them.
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.grid.attached, [(radio().id, 5)]);
    }

    #[test]
    fn an_attach_the_simulator_does_not_carry_out_fails() {
        let mut rig = Rig::new();
        let request = rig.attach("Objects/Radio", None);
        let answer = rig.with_item(request, &radio());
        rig.commands.attach_failed(hat().id);
        not_answered(&answer);
        rig.commands.attach_failed(radio().id);
        let reason = error(&answer);
        assert!(reason.contains("did not attach \"Radio\"") && reason.contains("30 s"), "{reason}");
        assert!(!reason.contains("it said"), "{reason}");
        // What the simulator said meanwhile is likely the reason.
        let request = rig.attach("Objects/Radio", None);
        let answer = rig.with_item(request, &radio());
        rig.commands.alert("Too many attachments");
        rig.commands.attach_failed(radio().id);
        assert!(error(&answer).ends_with("; it said: Too many attachments"));
        // An alert while nothing is awaited is nobody's.
        rig.commands.alert("Region restarting");
        let request = rig.attach("Objects/Radio", None);
        let answer = rig.with_item(request, &radio());
        rig.commands.attach_failed(radio().id);
        assert!(!error(&answer).contains("Region restarting"));
        // The avatar left the region while the inventory was asked.
        let request = rig.attach("Objects/Radio", None);
        let answer = rig.command(request);
        let (id, _) = rig.job();
        rig.grid.offline = true;
        rig.answer(id, Ok(Outcome::Found(radio())));
        assert_eq!(error(&answer), NOT_CONNECTED);
        // And with the session gone, the one waiting for the simulator.
        rig.grid.offline = false;
        let request = rig.attach("Objects/Radio", None);
        let answer = rig.with_item(request, &radio());
        rig.commands.session_lost();
        assert!(error(&answer).contains("session was lost"));
        assert!(!rig.commands.take_manual());
    }

    #[test]
    fn wear_attaches_an_object_like_attach_without_a_body_part() {
        let mut rig = Rig::new();
        let answer = rig.with_item(Request::Wear("Objects/Hat".into()), &hat());
        assert_eq!(rig.calls(), [Call::Attach(hat(), 0)]);
        assert!(rig.sim_attached(&hat(), 2));
        assert!(ok(&answer).unwrap().ends_with("is attached to Skull"));
        // Also where the grid has no outfit service.
        assert!(!rig.grid.outfit);
        let reason = error(&rig.with_item(Request::Wear("Notecards/Readme".into()), &item("Readme", ASSET_NOTECARD, 0)));
        assert!(reason.contains("\"Readme\"") && reason.contains("is a notecard"), "{reason}");
        rig.grid.attached = vec![(hat().id, 2)];
        assert!(error(&rig.with_item(Request::Wear("Objects/Hat".into()), &hat())).contains("attached to Skull already"));
    }

    #[test]
    fn detach_takes_an_attached_item_off() {
        let mut rig = Rig::new();
        rig.grid.attached = vec![(radio().id, 5), (hat().id, 2)];
        let answer = rig.with_item(Request::Detach("Objects/Radio".into()), &radio());
        assert_eq!(rig.calls(), [Call::Detach(radio().id)]);
        not_answered(&answer);
        assert!(rig.sim_detached(&radio()));
        let text = ok(&answer).unwrap();
        assert!(
            text.starts_with("detached \"Radio\"") && text.contains(&radio().id.to_string()),
            "{text}"
        );
        // Something going by itself is nobody's command.
        assert!(!rig.sim_detached(&hat()));
        // An object that is not attached.
        let reason = error(&rig.with_item(Request::Detach("Objects/Hat".into()), &hat()));
        assert!(reason.contains("\"Hat\"") && reason.contains("is not attached"), "{reason}");
        assert_eq!(rig.calls(), []);
        assert!(!rig.commands.take_manual());
    }

    #[test]
    fn detach_reads_a_uuid_then_a_point_then_a_path() {
        let mut rig = Rig::new();
        rig.grid.attached = vec![(radio().id, 1)];
        rig.command(Request::Detach(radio().id.to_string()));
        assert_eq!(rig.job().1, What::Find(Ref::Id(radio().id)));
        // `Chest` is the point; `/Chest` an item of that name.
        rig.command(Request::Detach("Chest".into()));
        assert_eq!(rig.job().1, What::Items(vec![radio().id]));
        rig.command(Request::Detach("/Chest".into()));
        assert_eq!(rig.job().1, What::Find(path(&["Chest"])));
        rig.command(Request::Detach("Objects/Radio".into()));
        assert_eq!(rig.job().1, What::Find(path(&["Objects", "Radio"])));
    }

    #[test]
    fn detach_takes_everything_off_a_point_and_answers_once() {
        let mut rig = Rig::new();
        rig.grid.attached = vec![(watch().id, 5), (hat().id, 2), (radio().id, 5)];
        let answer = rig.command(Request::Detach("left hand".into()));
        let (id, what) = rig.job();
        assert_eq!(what, What::Items(vec![watch().id, radio().id]));
        assert_eq!(rig.calls(), []);
        rig.answer(id, Ok(Outcome::Items(vec![radio(), watch()])));
        assert_eq!(rig.calls(), [Call::Detach(watch().id), Call::Detach(radio().id)]);
        assert!(rig.sim_detached(&watch()));
        not_answered(&answer);
        assert!(rig.sim_detached(&radio()));
        let text = ok(&answer).unwrap();
        assert!(
            text.contains("\"Watch\"") && text.contains("\"Radio\"") && !text.contains("Hat"),
            "{text}"
        );
        assert_eq!(rig.grid.attached, [(hat().id, 2)]);

        // Nothing on the point: refused, and nothing is asked or sent.
        let reason = error(&rig.command(Request::Detach("Chest".into())));
        assert_eq!(reason, "nothing is attached to Chest");
        assert_eq!((rig.grid.jobs.len(), rig.calls().len()), (0, 0));

        // One of two stays on: an error that says which went.
        rig.grid.attached = vec![(watch().id, 5), (radio().id, 5)];
        let answer = rig.command(Request::Detach("5".into()));
        let (id, _) = rig.job();
        // An item the inventory did not describe goes by its id.
        rig.answer(id, Ok(Outcome::Items(vec![watch()])));
        assert!(rig.sim_detached(&watch()));
        rig.commands.detach_failed(radio().id);
        let reason = error(&answer);
        assert!(
            reason.contains(&format!("did not detach {}", radio().id)) && reason.contains("; detached \"Watch\""),
            "{reason}"
        );

        // It went by itself while the grid was asked for its name.
        rig.grid.attached = vec![(hat().id, 2)];
        let answer = rig.command(Request::Detach("Skull".into()));
        let (id, _) = rig.job();
        rig.grid.attached.clear();
        rig.answer(id, Ok(Outcome::Items(vec![hat()])));
        assert_eq!(error(&answer), "nothing is attached to Skull");
        rig.calls();
        // The names could not be had in time.
        rig.grid.attached = vec![(hat().id, 2)];
        let answer = rig.command(Request::Detach("Skull".into()));
        let (id, _) = rig.job();
        rig.answer(id, Err(Failed::TimedOut));
        assert!(error(&answer).contains("what is attached to Skull"));
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn a_detach_the_simulator_does_not_carry_out_fails() {
        let mut rig = Rig::new();
        rig.grid.attached = vec![(radio().id, 5)];
        let answer = rig.with_item(Request::Detach("Objects/Radio".into()), &radio());
        rig.commands.detach_failed(radio().id);
        let reason = error(&answer);
        assert!(reason.contains("did not detach \"Radio\"") && reason.contains("15 s"), "{reason}");
        let answer = rig.with_item(Request::Detach("Objects/Radio".into()), &radio());
        rig.commands.session_lost();
        assert!(error(&answer).contains("session was lost"));
    }

    #[test]
    fn outfit_commands_need_the_avatar_in_a_region() {
        let mut rig = Rig::new();
        rig.grid.offline = true;
        rig.grid.outfit = true;
        rig.grid.attached = vec![(radio().id, 5)];
        let attach = rig.attach("Objects/Radio", None);
        let requests = [
            attach,
            Request::Wear("Objects/Radio".into()),
            Request::Detach("Objects/Radio".into()),
            Request::Detach("Left Hand".into()),
            Request::Detach("shirt".into()),
            Request::Anim {
                stop: false,
                item: "Animations/Dance".into(),
            },
            Request::Sound("Sounds/Bell".into()),
        ];
        for request in requests {
            // With a session that is on its way out, and with none.
            assert_eq!(error(&rig.command(request.clone())), NOT_CONNECTED, "{request:?}");
            let (reply, answer) = mpsc::channel();
            rig.commands.handle(request, reply, None::<&mut FakeGrid>, rig.now);
            assert_eq!(error(&answer), NOT_CONNECTED);
        }
        assert_eq!((rig.grid.jobs.len(), rig.calls().len()), (0, 0));
        assert!(!rig.commands.take_manual());
    }

    // ------------------------------------------------ animations and sounds

    fn anim(stop: bool, item: &str) -> Request {
        Request::Anim {
            stop,
            item: item.to_string(),
        }
    }

    #[test]
    fn anim_starts_and_stops_an_animation_by_its_asset() {
        let mut rig = Rig::new();
        let answer = rig.command(anim(false, "Animations/Dance"));
        let (id, what) = rig.job();
        assert_eq!(what, What::Find(path(&["Animations", "Dance"])));
        rig.answer(id, Ok(Outcome::Found(dance())));
        // The asset, not the inventory item; answered on hand-over.
        assert_eq!(rig.calls(), [Call::Animate(dance().asset_id, true)]);
        let text = ok(&answer).unwrap();
        assert!(
            text.starts_with("playing \"Dance\"") && text.contains(&dance().id.to_string()),
            "{text}"
        );
        // Stopping answers the same whether or not it was playing.
        let answer = rig.with_item(anim(true, &dance().id.to_string()), &dance());
        assert_eq!(rig.calls(), [Call::Animate(dance().asset_id, false)]);
        assert!(ok(&answer).unwrap().starts_with("stopped \"Dance\""));
        assert!(!rig.commands.take_manual());
    }

    #[test]
    fn anim_refuses_what_is_no_animation() {
        let mut rig = Rig::new();
        for stop in [false, true] {
            let reason = error(&rig.with_item(anim(stop, "Objects/Radio"), &radio()));
            assert!(
                reason.contains("\"Radio\"") && reason.contains("is an object, not an animation"),
                "{reason}"
            );
            // An item whose animation the inventory does not give.
            let hidden = Item {
                asset_id: Uuid::nil(),
                ..dance()
            };
            let reason = error(&rig.with_item(anim(stop, "Animations/Dance"), &hidden));
            assert!(reason.contains("does not give the bot the animation itself"), "{reason}");
        }
        let answer = rig.command(anim(false, "Animations/Jig"));
        let (id, _) = rig.job();
        rig.answer(id, Err(Failed::Reason("no item named \"Jig\" was found in \"Animations\"".into())));
        assert!(error(&answer).contains("\"Jig\""));
        assert_eq!(rig.calls(), []);
        // The avatar left the region while the inventory was asked.
        let answer = rig.command(anim(false, "Animations/Dance"));
        let (id, _) = rig.job();
        rig.grid.offline = true;
        rig.answer(id, Ok(Outcome::Found(dance())));
        assert_eq!(error(&answer), NOT_CONNECTED);
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn sound_plays_a_sound_by_its_asset() {
        let mut rig = Rig::new();
        let answer = rig.with_item(Request::Sound("Sounds/Bell".into()), &bell());
        assert_eq!(rig.calls(), [Call::Sound(bell().asset_id)]);
        assert!(ok(&answer).unwrap().starts_with("played \"Bell\""));
        let reason = error(&rig.with_item(Request::Sound("Animations/Dance".into()), &dance()));
        assert!(
            reason.contains("\"Dance\"") && reason.contains("is an animation, not a sound"),
            "{reason}"
        );
        let hidden = Item {
            asset_id: Uuid::nil(),
            ..bell()
        };
        let reason = error(&rig.with_item(Request::Sound("Sounds/Bell".into()), &hidden));
        assert!(reason.contains("does not give the bot the sound itself"), "{reason}");
        assert_eq!(rig.calls(), []);
        assert!(!rig.commands.take_manual());
    }

    // ----------------------------------------------------------- clothing

    #[test]
    fn wear_puts_clothing_on_through_the_outfit_service() {
        let mut rig = Rig::new();
        rig.grid.outfit = true;
        let answer = rig.with_item(Request::Wear("Clothing/Blue shirt".into()), &shirt());
        // A second job for the same command, with the same deadline.
        assert_eq!(rig.grid.jobs[0].1, rig.now + inventory::LIMIT);
        let (id, what) = rig.job();
        assert_eq!(what, What::Wear(shirt()));
        not_answered(&answer);
        rig.answer(id, Ok(Outcome::Outfit(vec![shirt()])));
        let text = ok(&answer).unwrap();
        assert!(text.starts_with("wearing \"Blue shirt\"") && text.ends_with("(shirt)"), "{text}");
        // A body part goes the same way; the worker replaces the old one.
        let skin = item("Tanned skin", ASSET_BODY_PART, 1);
        let answer = rig.with_item(Request::Wear("Body Parts/Tanned skin".into()), &skin);
        let (id, what) = rig.job();
        assert_eq!(what, What::Wear(skin.clone()));
        rig.answer(id, Ok(Outcome::Outfit(vec![skin])));
        assert!(ok(&answer).unwrap().ends_with("(skin)"));
        // The grid's refusal is the answer.
        let answer = rig.with_item(Request::Wear("Clothing/Blue shirt".into()), &shirt());
        let (id, _) = rig.job();
        rig.answer(id, Err(Failed::Reason("\"Blue shirt\" is worn already".into())));
        assert!(error(&answer).contains("worn already"));
        let answer = rig.with_item(Request::Wear("Clothing/Blue shirt".into()), &shirt());
        let (id, _) = rig.job();
        rig.answer(id, Err(Failed::TimedOut));
        assert!(error(&answer).contains("may or may not have changed"));
        // Nothing of this goes to the simulator.
        assert_eq!(rig.calls(), []);
        assert!(!rig.commands.take_manual());
    }

    #[test]
    fn clothing_is_refused_where_the_grid_leaves_the_appearance_to_the_viewer() {
        let mut rig = Rig::new();
        assert!(!rig.grid.outfit);
        let skin = item("Tanned skin", ASSET_BODY_PART, 1);
        for (request, found) in [
            (Request::Wear("Clothing/Blue shirt".into()), shirt()),
            (Request::Wear("Body Parts/Tanned skin".into()), skin),
            (Request::Detach("Clothing/Blue shirt".into()), shirt()),
        ] {
            let reason = error(&rig.with_item(request, &found));
            assert_eq!(reason, inventory::NO_OUTFIT_SERVICE);
            // No job follows the lookup: nothing in the inventory changes.
            assert_eq!(rig.grid.jobs.len(), 0);
        }
        assert_eq!(error(&rig.command(Request::Detach("shirt".into()))), inventory::NO_OUTFIT_SERVICE);
        assert_eq!((rig.grid.jobs.len(), rig.calls().len()), (0, 0));
    }

    #[test]
    fn unwear_takes_clothing_off_by_item_and_by_kind() {
        let mut rig = Rig::new();
        rig.grid.outfit = true;
        let answer = rig.with_item(Request::Detach("Clothing/Blue shirt".into()), &shirt());
        let (id, what) = rig.job();
        assert_eq!(what, What::TakeOff(Clothes::Item(shirt())));
        rig.answer(id, Ok(Outcome::Outfit(vec![shirt()])));
        assert!(ok(&answer).unwrap().starts_with("took off \"Blue shirt\""));
        // A kind of clothing: no lookup, the worker picks the pieces.
        let answer = rig.command(Request::Detach("Shirt".into()));
        let (id, what) = rig.job();
        assert_eq!(what, What::TakeOff(Clothes::Kind(4)));
        let white = item("White shirt", ASSET_CLOTHING, 4);
        rig.answer(id, Ok(Outcome::Outfit(vec![shirt(), white])));
        let text = ok(&answer).unwrap();
        assert!(text.contains("\"Blue shirt\"") && text.contains("\"White shirt\""), "{text}");
        // Nothing of the kind is worn.
        let answer = rig.command(Request::Detach("pants".into()));
        let (id, _) = rig.job();
        rig.answer(id, Err(Failed::Reason("the avatar wears no pants".into())));
        assert_eq!(error(&answer), "the avatar wears no pants");
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn body_parts_are_not_taken_off() {
        // On any grid, and without asking it.
        for outfit in [true, false] {
            let mut rig = Rig::new();
            rig.grid.outfit = outfit;
            for kind in ["skin", "shape", "Hair", "eyes"] {
                let reason = error(&rig.command(Request::Detach(kind.into())));
                let kind = kind.to_lowercase();
                assert!(reason.contains(&format!("{kind} can only be replaced, with `wear`")), "{reason}");
            }
            assert_eq!(rig.grid.jobs.len(), 0);
            // A body part named as an item.
            let skin = item("Tanned skin", ASSET_BODY_PART, 1);
            let reason = error(&rig.with_item(Request::Detach("Body Parts/Tanned skin".into()), &skin));
            assert!(
                reason.contains("\"Tanned skin\"") && reason.contains("skin can only be replaced"),
                "{reason}"
            );
            // Something that is neither attached nor worn.
            let reason = error(&rig.with_item(Request::Detach("Animations/Dance".into()), &dance()));
            assert!(reason.contains("is an animation, which is neither attached nor worn"), "{reason}");
            assert_eq!((rig.grid.jobs.len(), rig.calls().len()), (0, 0));
        }
    }

    #[test]
    fn the_outfit_folder_follows_the_bots_own_attachments() {
        let mut rig = Rig::new();
        rig.grid.outfit = true;
        let request = rig.attach("Objects/Radio", None);
        let answer = rig.with_item(request, &radio());
        assert!(rig.sim_attached(&radio(), 5));
        // Answered at once; the folder is brought up to date afterwards.
        ok(&answer);
        let (link, what) = rig.job();
        assert_eq!(what, What::Link(radio()));
        // The grid refuses the change: logged, and the answer stands.
        rig.answer(link, Err(Failed::Reason("the grid refused to add \"Radio\"".into())));
        assert!(answer.try_recv().is_err());
        // The same after a detach.
        let answer = rig.with_item(Request::Detach("Objects/Radio".into()), &radio());
        assert!(rig.sim_detached(&radio()));
        ok(&answer);
        let (unlink, what) = rig.job();
        assert_eq!(what, What::Unlink(radio().id));
        rig.answer(unlink, Ok(Outcome::Outfit(vec![])));
        // What comes and goes without a command leaves the folder alone.
        assert!(!rig.sim_attached(&hat(), 2));
        assert!(!rig.sim_detached(&hat()));
        assert_eq!(rig.grid.jobs.len(), 0);
        // Nobody waits for the bookkeeping.
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn the_outfit_folder_is_left_alone_without_the_outfit_service() {
        let mut rig = Rig::new();
        assert!(!rig.grid.outfit);
        let request = rig.attach("Objects/Radio", None);
        let answer = rig.with_item(request, &radio());
        assert!(rig.sim_attached(&radio(), 5));
        ok(&answer);
        let answer = rig.with_item(Request::Detach("Objects/Radio".into()), &radio());
        assert!(rig.sim_detached(&radio()));
        ok(&answer);
        assert_eq!(rig.grid.jobs.len(), 0);
    }
    // ---------------------------------------------- attaches that come late

    impl Rig {
        /// The lines written to the operator log since the last call.
        /// No handler acts here: a request that began to wait stays,
        /// and its line is among them.
        fn told(&mut self) -> Vec<String> {
            for arrival in self.commands.take_arrivals() {
                self.commands.tell_arrival(&arrival);
            }
            std::mem::take(&mut self.commands.told)
        }

        /// An `attach` of the radio that the simulator did not carry out
        /// in time.
        fn give_up_on_radio(&mut self) {
            let request = self.attach("Objects/Radio", None);
            let answer = self.with_item(request, &radio());
            self.commands.attach_failed(radio().id);
            assert!(error(&answer).contains("did not attach"));
            self.calls();
        }
    }

    #[test]
    fn an_attach_that_arrives_after_the_answer_still_gets_its_link() {
        let mut rig = Rig::new();
        rig.grid.outfit = true;
        rig.give_up_on_radio();
        assert_eq!(rig.grid.jobs.len(), 0);
        // Six seconds later, as on Second Life.
        assert!(rig.sim_attached(&radio(), 5));
        assert_eq!(
            rig.told(),
            ["attachment: \"Radio\" <".to_string() + &radio().id.to_string() + "> arrived late, on Left Hand"]
        );
        assert_eq!(rig.job().1, What::Link(radio()));
        // Once: the same object shown again is nobody's.
        rig.grid.attached.clear();
        assert!(!rig.sim_attached(&radio(), 5));
        assert_eq!(rig.grid.jobs.len(), 0);
    }

    #[test]
    fn a_late_attach_is_only_noted_where_the_folder_is_not_kept() {
        let mut rig = Rig::new();
        rig.give_up_on_radio();
        assert!(rig.sim_attached(&radio(), 5));
        assert_eq!(rig.told().len(), 1);
        assert_eq!(rig.grid.jobs.len(), 0);
    }

    #[test]
    fn a_second_attach_answers_for_an_object_that_was_given_up_on() {
        let mut rig = Rig::new();
        rig.grid.outfit = true;
        rig.give_up_on_radio();
        let request = rig.attach("Objects/Radio", None);
        let answer = rig.with_item(request, &radio());
        assert!(rig.sim_attached(&radio(), 5));
        assert!(ok(&answer).unwrap().contains("attached to Left Hand"));
        // One link, and it did not come late for the command that waited.
        assert_eq!(rig.job().1, What::Link(radio()));
        assert_eq!(rig.told(), [] as [String; 0]);
    }

    #[test]
    fn what_was_given_up_on_is_forgotten_with_the_session() {
        let mut rig = Rig::new();
        rig.grid.outfit = true;
        rig.give_up_on_radio();
        rig.commands.session_lost();
        assert!(!rig.sim_attached(&radio(), 5));
        assert_eq!(rig.grid.jobs.len(), 0);
        // Only so many are remembered.
        for n in 0..(MAX_GAVE_UP as u128 + 1) {
            let item = Item {
                id: Uuid::from_u128(0xF00 + n),
                ..radio()
            };
            let request = rig.attach(&item.id.to_string(), None);
            let _ = rig.with_item(request, &item);
            rig.commands.attach_failed(item.id);
        }
        assert_eq!(rig.commands.gave_up.len(), MAX_GAVE_UP);
        assert_eq!(rig.commands.gave_up[0].id, Uuid::from_u128(0xF01));
    }

    // ------------------------------------- restoring attachments after login

    impl Rig {
        /// A login on a grid that keeps the Current Outfit folder: the
        /// region is entered, which has the folder read, and the time to
        /// compare has come while the folder is read. Returns the id of
        /// the job that reads it: its answer is compared at once.
        fn compare(&mut self) -> u64 {
            let id = self.read();
            self.now += RESTORE_DELAY;
            self.due();
            assert_eq!(self.calls(), [], "compared before the folder came");
            assert_eq!(self.commands.next_deadline(), None);
            id
        }

        /// A login on a grid that keeps the Current Outfit folder: the
        /// region is entered and the folder is asked for at once. Returns
        /// the id of the job that reads it.
        fn read(&mut self) -> u64 {
            self.grid.outfit = true;
            self.commands.entered_region(self.now);
            self.due();
            let (id, what) = self.job();
            assert_eq!(what, What::OutfitObjects);
            id
        }

        fn due(&mut self) {
            self.commands.restore_due(Some(&mut self.grid), self.now);
        }

        fn listed(&mut self, id: u64, items: &[Item]) {
            self.answer(id, Ok(Outcome::Items(items.to_vec())));
        }
    }

    #[test]
    fn an_object_the_outfit_folder_lists_and_the_simulator_did_not_bring_is_attached_again() {
        let mut rig = Rig::new();
        rig.grid.attached = vec![(hat().id, 2)];
        let id = rig.compare();
        rig.listed(id, &[radio(), hat()]);
        // To the point it was last on, and nothing is taken off.
        assert_eq!(rig.calls(), [Call::Attach(radio(), 0)]);
        let told = rig.told();
        assert_eq!(told.len(), 1);
        assert!(
            told[0].starts_with("attachment: restoring \"Radio\" <") && told[0].contains("Current Outfit folder"),
            "{told:?}"
        );
        // The simulator shows it: said so, and no link is added.
        assert!(rig.sim_attached(&radio(), 5));
        let told = rig.told();
        assert!(
            told.len() == 1 && told[0].starts_with("attachment: restored \"Radio\" <") && told[0].ends_with("to Left Hand"),
            "{told:?}"
        );
        assert_eq!(rig.grid.jobs.len(), 0);
        // It is attached like any other.
        let request = rig.attach("Objects/Radio", None);
        assert!(error(&rig.with_item(request, &radio())).contains("attached to Left Hand already"));
        // Not again in this login, whatever happens.
        rig.grid.attached.clear();
        assert_eq!(rig.commands.next_deadline(), None);
        rig.commands.entered_region(rig.now);
        rig.now += RESTORE_DELAY * 3;
        rig.due();
        assert_eq!(rig.grid.jobs.len(), 0);
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn nothing_is_asked_of_the_simulator_when_nothing_is_missing() {
        let mut rig = Rig::new();
        rig.grid.attached = vec![(hat().id, 2), (radio().id, 5), (watch().id, 5)];
        let id = rig.compare();
        // The watch is worn and not listed: it stays, and so does the folder.
        rig.listed(id, &[radio(), hat()]);
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.grid.jobs.len(), 0);
        assert_eq!(rig.told(), [] as [String; 0]);
        // An empty folder takes nothing off either.
        let mut rig = Rig::new();
        rig.grid.attached = vec![(watch().id, 5)];
        let id = rig.compare();
        rig.listed(id, &[]);
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.grid.attached, [(watch().id, 5)]);
    }

    #[test]
    fn nothing_is_restored_when_switched_off_or_without_the_outfit_service() {
        // Switched off: the folder is not asked about.
        let mut rig = Rig::new();
        rig.grid.outfit = true;
        rig.commands.set_restore(false);
        rig.commands.entered_region(rig.now);
        rig.due();
        assert_eq!(rig.grid.jobs.len(), 0);
        // The time to compare is still waited for: it tells that the
        // outfit is complete.
        assert_eq!(rig.commands.next_deadline(), Some(rig.now + RESTORE_DELAY));
        rig.now += RESTORE_DELAY;
        rig.due();
        assert_eq!(rig.grid.jobs.len(), 0);
        assert_eq!(rig.commands.next_deadline(), None);
        // A grid that does not keep the folder, as OpenSimulator.
        let mut rig = Rig::new();
        rig.commands.entered_region(rig.now);
        rig.due();
        rig.now += RESTORE_DELAY;
        rig.due();
        assert_eq!(rig.grid.jobs.len(), 0);
        assert_eq!(rig.commands.next_deadline(), None);
        // And not later in that login either.
        rig.grid.outfit = true;
        rig.now += RESTORE_DELAY;
        rig.due();
        assert_eq!(rig.grid.jobs.len(), 0);
        assert_eq!(rig.told(), [] as [String; 0]);
    }

    #[test]
    fn the_folder_is_compared_once_per_login() {
        let mut rig = Rig::new();
        let id = rig.compare();
        rig.listed(id, &[]);
        // A teleport to another region afterwards.
        rig.commands.simulator_changed();
        rig.commands.entered_region(rig.now);
        rig.now += RESTORE_DELAY;
        rig.due();
        assert_eq!(rig.grid.jobs.len(), 0);
        // The session is lost and the bot logs in again.
        rig.commands.session_lost();
        rig.due();
        assert_eq!(rig.commands.next_deadline(), None);
        let id = rig.compare();
        rig.listed(id, &[radio()]);
        assert_eq!(rig.calls(), [Call::Attach(radio(), 0)]);
    }

    #[test]
    fn a_command_given_meanwhile_is_not_doubled_by_the_restore() {
        // The object is on its way for a command when the folder is read.
        let mut rig = Rig::new();
        rig.grid.outfit = true;
        rig.commands.entered_region(rig.now);
        let request = rig.attach("Objects/Radio", None);
        let answer = rig.with_item(request, &radio());
        assert_eq!(rig.calls(), [Call::Attach(radio(), 0)]);
        rig.now += RESTORE_DELAY;
        rig.due();
        let (id, _) = rig.job();
        rig.listed(id, &[radio()]);
        assert_eq!(rig.calls(), []);
        assert!(rig.sim_attached(&radio(), 5));
        assert!(ok(&answer).unwrap().contains("attached to Left Hand"));
        assert_eq!(rig.told(), [] as [String; 0]);
        // A command for an object that is being restored takes it over.
        let mut rig = Rig::new();
        let id = rig.compare();
        rig.listed(id, &[radio()]);
        rig.told();
        let request = rig.attach("Objects/Radio", Some("Chest"));
        let answer = rig.with_item(request, &radio());
        assert_eq!(rig.calls(), [Call::Attach(radio(), 0), Call::Attach(radio(), 1)]);
        assert!(rig.sim_attached(&radio(), 1));
        assert!(ok(&answer).unwrap().contains("attached to Chest"));
        assert_eq!(rig.told(), [] as [String; 0]);
        // The command's attach is noted in the folder as always.
        assert_eq!(rig.job().1, What::Link(radio()));
    }

    #[test]
    fn the_comparison_waits_for_a_region_that_has_shown_its_attachments() {
        // Between regions when the folder is to be read: read once the
        // avatar is in the next one.
        let mut rig = Rig::new();
        rig.grid.outfit = true;
        rig.grid.offline = true;
        rig.commands.entered_region(rig.now);
        rig.due();
        assert_eq!(rig.grid.jobs.len(), 0);
        assert_eq!(rig.commands.next_deadline(), Some(rig.now + RESTORE_RETRY));
        rig.grid.offline = false;
        rig.commands.entered_region(rig.now);
        let entered = rig.now;
        rig.now += RESTORE_RETRY;
        rig.due();
        let (id, _) = rig.job();
        rig.listed(id, &[radio()]);
        // The new region gets its twenty seconds: its simulator has not
        // shown anything yet.
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.commands.next_deadline(), Some(entered + RESTORE_DELAY));
        rig.now = entered + RESTORE_DELAY;
        rig.due();
        assert_eq!(rig.calls(), [Call::Attach(radio(), 0)]);

        // Teleported before the comparison: the folder read at the login
        // is not read again, and is compared twenty seconds after the
        // new region was entered.
        let mut rig = Rig::new();
        let id = rig.read();
        rig.listed(id, &[radio()]);
        rig.now += Duration::from_secs(10);
        rig.commands.simulator_changed();
        rig.commands.entered_region(rig.now);
        let entered = rig.now;
        rig.now += Duration::from_secs(10);
        rig.due();
        assert_eq!(rig.calls(), []);
        rig.now = entered + RESTORE_DELAY;
        rig.due();
        assert_eq!(rig.grid.jobs.len(), 0);
        assert_eq!(rig.calls(), [Call::Attach(radio(), 0)]);

        // The region changes while the folder is read: the old
        // simulator's answer is dropped, and it is read again in the new.
        let mut rig = Rig::new();
        rig.read();
        rig.commands.simulator_changed();
        assert_eq!(rig.commands.next_deadline(), None);
        rig.commands.entered_region(rig.now);
        rig.due();
        let (id, what) = rig.job();
        assert_eq!(what, What::OutfitObjects);
        // And when the avatar leaves just as the time to compare comes.
        rig.listed(id, &[radio()]);
        rig.now += RESTORE_DELAY;
        rig.grid.offline = true;
        rig.due();
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.commands.next_deadline(), Some(rig.now + RESTORE_RETRY));
        rig.grid.offline = false;
        rig.commands.entered_region(rig.now);
        rig.now += RESTORE_DELAY;
        rig.due();
        assert_eq!(rig.calls(), [Call::Attach(radio(), 0)]);

        // A simulator that has not said yet what it offers is waited for.
        let mut rig = Rig::new();
        rig.grid.outfit = true;
        rig.grid.settling = true;
        rig.commands.entered_region(rig.now);
        rig.due();
        assert_eq!(rig.grid.jobs.len(), 0);
        rig.grid.settling = false;
        rig.now += RESTORE_RETRY;
        rig.due();
        assert_eq!(rig.job().1, What::OutfitObjects);
    }

    #[test]
    fn a_restore_that_comes_to_nothing_is_said_once_and_not_tried_again() {
        // The simulator does not bring the object.
        let mut rig = Rig::new();
        let id = rig.compare();
        rig.listed(id, &[radio(), hat()]);
        rig.told();
        rig.commands.attach_failed(radio().id);
        let told = rig.told();
        assert!(
            told.len() == 1 && told[0].contains("did not restore \"Radio\"") && told[0].ends_with("within 30 s"),
            "{told:?}"
        );
        // The other one still counts when it comes.
        assert!(rig.sim_attached(&hat(), 2));
        assert_eq!(rig.told().len(), 1);
        // One that comes after that is an attachment like any other.
        assert!(!rig.sim_attached(&radio(), 5));
        rig.now += RESTORE_DELAY * 3;
        rig.due();
        assert_eq!(rig.grid.jobs.len(), 0);
        assert_eq!(rig.calls().len(), 2);

        // The folder cannot be read.
        for (failure, reason) in [
            (
                Failed::Reason("the inventory has no Current Outfit folder".into()),
                "no Current Outfit folder",
            ),
            (Failed::TimedOut, "did not answer in time"),
        ] {
            let mut rig = Rig::new();
            let id = rig.compare();
            rig.answer(id, Err(failure));
            let told = rig.told();
            assert!(
                told.len() == 1 && told[0].starts_with("attachments not restored: ") && told[0].contains(reason),
                "{told:?}"
            );
            rig.now += RESTORE_DELAY * 3;
            rig.due();
            assert_eq!(rig.grid.jobs.len(), 0);
            assert_eq!(rig.calls(), []);
        }
        // Or not even asked for.
        let mut rig = Rig::new();
        rig.grid.outfit = true;
        rig.grid.no_inventory = true;
        rig.commands.entered_region(rig.now);
        rig.now += RESTORE_DELAY;
        rig.due();
        let told = rig.told();
        assert!(told.len() == 1 && told[0].starts_with("attachments not restored: "), "{told:?}");
        assert_eq!(rig.commands.next_deadline(), None);
    }

    impl Rig {
        /// What `attachments_restored` is to tell, since the last look,
        /// after the main loop's turn of the restore.
        fn outfit(&mut self) -> Option<OutfitComplete> {
            self.due();
            self.commands.take_outfit_complete()
        }
    }

    fn complete(missing: &[&Item], compared: bool) -> Option<OutfitComplete> {
        let missing = missing.iter().map(|item| item.id).collect();
        Some(OutfitComplete { missing, compared })
    }

    #[test]
    fn the_outfit_is_complete_as_soon_as_the_simulator_shows_what_the_folder_lists() {
        // Scenarios "The folder is read at the login" of `avatar-outfit`,
        // and "The simulator brings everything" and "Nothing listed" of
        // `bot-events`.
        let mut rig = Rig::new();
        let id = rig.read();
        rig.listed(id, &[radio(), hat()]);
        assert_eq!(rig.outfit(), None);
        rig.now += Duration::from_secs(2);
        assert!(!rig.sim_attached(&hat(), 2));
        assert_eq!(rig.outfit(), None);
        rig.now += Duration::from_secs(2);
        assert!(!rig.sim_attached(&radio(), 5));
        assert_eq!(rig.outfit(), complete(&[], true));
        // Once: not again at the comparison, which asks for nothing.
        rig.now += RESTORE_DELAY;
        assert_eq!(rig.outfit(), None);
        assert_eq!(rig.calls(), []);
        // Shown before the folder came: complete with its answer.
        let mut rig = Rig::new();
        rig.grid.attached = vec![(hat().id, 2)];
        let id = rig.read();
        rig.listed(id, &[hat()]);
        assert_eq!(rig.commands.take_outfit_complete(), complete(&[], true));
        // A folder that lists no object.
        let mut rig = Rig::new();
        let id = rig.read();
        rig.listed(id, &[]);
        assert_eq!(rig.commands.take_outfit_complete(), complete(&[], true));
        // An object a command attaches counts once it is shown.
        let mut rig = Rig::new();
        let id = rig.read();
        let request = rig.attach("Objects/Radio", None);
        let _answer = rig.with_item(request, &radio());
        rig.grid.attached.push((radio().id, 5));
        rig.listed(id, &[radio()]);
        assert_eq!(rig.outfit(), None);
        rig.grid.attached.clear();
        assert!(rig.sim_attached(&radio(), 5));
        assert_eq!(rig.outfit(), complete(&[], true));
    }

    #[test]
    fn the_outfit_is_complete_when_the_restore_has_ended() {
        // Scenario "A dropped object is restored".
        let mut rig = Rig::new();
        rig.grid.attached = vec![(hat().id, 2)];
        let id = rig.compare();
        rig.listed(id, &[radio(), hat()]);
        assert_eq!(rig.calls(), [Call::Attach(radio(), 0)]);
        assert_eq!(rig.outfit(), None);
        assert!(rig.sim_attached(&radio(), 5));
        assert_eq!(rig.outfit(), complete(&[], true));
        // Scenario "A restore that does not come": named, in the order
        // of the folder.
        let mut rig = Rig::new();
        let id = rig.compare();
        rig.listed(id, &[watch(), radio(), hat()]);
        assert_eq!(rig.calls().len(), 3);
        assert!(rig.sim_attached(&radio(), 5));
        rig.commands.attach_failed(hat().id);
        assert_eq!(rig.outfit(), None);
        rig.commands.attach_failed(watch().id);
        assert_eq!(rig.outfit(), complete(&[&watch(), &hat()], true));
        // Scenario "A late arrival": an attachment like any other.
        rig.sim_attached(&hat(), 2);
        assert_eq!(rig.outfit(), None);
    }

    #[test]
    fn without_the_folder_the_outfit_is_complete_when_the_time_to_compare_comes() {
        // Scenarios "Without the outfit service" and "Switched off".
        for (outfit, on) in [(false, true), (true, false)] {
            let mut rig = Rig::new();
            rig.grid.outfit = outfit;
            rig.commands.set_restore(on);
            rig.commands.entered_region(rig.now);
            assert_eq!(rig.outfit(), None);
            rig.now += RESTORE_DELAY - Duration::from_millis(1);
            assert_eq!(rig.outfit(), None);
            rig.now += Duration::from_millis(1);
            assert_eq!(rig.outfit(), complete(&[], false));
            assert_eq!(rig.grid.jobs.len(), 0);
        }
        // A change of region starts the twenty seconds anew.
        let mut rig = Rig::new();
        rig.commands.entered_region(rig.now);
        rig.now += Duration::from_secs(10);
        rig.commands.entered_region(rig.now);
        rig.now += Duration::from_secs(10);
        assert_eq!(rig.outfit(), None);
        rig.now += Duration::from_secs(10);
        assert_eq!(rig.outfit(), complete(&[], false));
        // A folder that cannot be read says nothing either.
        let mut rig = Rig::new();
        let id = rig.read();
        rig.answer(id, Err(Failed::TimedOut));
        rig.told();
        assert_eq!(rig.outfit(), None);
        rig.now += RESTORE_DELAY;
        assert_eq!(rig.outfit(), complete(&[], false));
    }

    #[test]
    fn the_outfit_is_told_once_per_login() {
        // Scenarios "A teleport after it fired" and "Each login has its
        // own".
        let mut rig = Rig::new();
        let id = rig.read();
        rig.listed(id, &[]);
        assert_eq!(rig.commands.take_outfit_complete(), complete(&[], true));
        rig.commands.simulator_changed();
        rig.commands.entered_region(rig.now);
        rig.now += RESTORE_DELAY;
        assert_eq!(rig.outfit(), None);
        rig.commands.session_lost();
        let id = rig.read();
        rig.listed(id, &[]);
        assert_eq!(rig.commands.take_outfit_complete(), complete(&[], true));
        // A session lost before the outfit was complete tells nothing of
        // that login.
        rig.commands.session_lost();
        let id = rig.read();
        rig.listed(id, &[radio()]);
        rig.commands.session_lost();
        assert_eq!(rig.outfit(), None);
        assert_eq!(rig.commands.next_deadline(), None);
    }

    // ------------------------------------------------- RLV restrictions

    use russel_protocol::session::Placement;

    /// The attached collar that holds most of the restrictions here.
    fn collar() -> Uuid {
        Uuid::from_bytes([0xC0; 16])
    }

    impl Rig {
        fn hold_as(&mut self, who: Who, name: &str, text: &str) {
            let (behaviour, option) = match text.split_once(':') {
                Some((behaviour, option)) => (behaviour, Some(option)),
                None => (text, None),
            };
            self.grid.kept.set(who, name, behaviour, option);
        }

        /// The collar sets these restrictions.
        fn hold(&mut self, texts: &[&str]) {
            for text in texts {
                self.hold_as(Who::Object(collar()), "Collar", text);
            }
        }

        fn lift_all(&mut self) {
            self.grid.kept.reset();
        }

        /// The simulator has described `object` as this.
        fn described(&mut self, object: Uuid, placement: Placement, distance: f32) {
            let thing = Thing {
                placement,
                prims: vec![object],
                distance: Some(distance),
            };
            self.grid.things.push((object, thing));
        }

        fn exempt(&mut self, request: Request) -> Receiver<Response> {
            let (reply, answer) = mpsc::channel();
            self.commands
                .handle_from(Origin::Exempt, request, reply, Some(&mut self.grid), self.now);
            answer
        }

        fn tp(&mut self, words: &[&str]) -> Receiver<Response> {
            self.command(Request::Tp(Rig::words(words)))
        }
    }

    /// The error of a command a restriction refused: it names the
    /// restriction and the way past it.
    fn held_back(answer: &Receiver<Response>, rule: &str) -> String {
        let reason = error(answer);
        assert!(
            reason.starts_with(&format!("refused by RLV: {rule}, held by ")) && reason.contains("`rslbot ctl rlv mode override`"),
            "{reason}"
        );
        reason
    }

    #[test]
    fn a_refused_command_names_the_restriction_its_holder_and_override() {
        let mut rig = Rig::new();
        rig.hold(&["unsit"]);
        rig.grid.sitting = Sitting::Object;
        let reason = held_back(&rig.command(Request::Stand), "unsit");
        assert!(reason.contains(&format!("Collar <{}>", collar())), "{reason}");
        assert_eq!(rig.calls(), []);
        assert!(!rig.commands.take_manual());
        // The operator's own restriction, set with `rlv cmd`.
        rig.lift_all();
        rig.hold_as(Who::Operator, "", "tploc");
        let reason = held_back(&rig.tp(&["128", "128", "25", "Elsewhere"]), "tploc");
        assert!(reason.contains("held by the operator"), "{reason}");
        assert_eq!(rig.calls(), []);
        assert!(!rig.commands.take_manual());
    }

    #[test]
    fn no_restriction_is_in_force_while_rlv_is_off_or_for_the_exempt_command() {
        let mut rig = Rig::new();
        rig.hold(&["unsit", "sendchat", "tploc"]);
        rig.grid.sitting = Sitting::Object;
        held_back(&rig.command(Request::Stand), "unsit");
        // The command override exempts is carried out as if nothing were kept.
        assert_eq!(rig.exempt(Request::Stand).try_recv(), Ok(Response::Ok(None)));
        assert_eq!(rig.exempt(Request::Say("hello".into())).try_recv(), Ok(Response::Ok(None)));
        assert_eq!(rig.calls(), [Call::Stand, Call::Say(0, SAY, "hello".into())]);
        // It counts as the operator's command where that matters.
        let answer = rig.exempt(Request::Tp(Rig::words(&["128", "128", "25", "Elsewhere"])));
        not_answered(&answer);
        let moves = rig.commands.take_moves();
        assert!(
            matches!(moves.last(), Some(began) if began.to.is_some() && began.origin.sent_by() == SentBy::Operator),
            "{moves:?}"
        );
        rig.calls();
        // And the next one is held to them again.
        held_back(&rig.command(Request::Stand), "unsit");
        // With RLV off everything is as it is without restrictions.
        rig.grid.rlv_off = true;
        assert_eq!(rig.command(Request::Stand).try_recv(), Ok(Response::Ok(None)));
        assert_eq!(rig.say("hello").try_recv(), Ok(Response::Ok(None)));
        assert_eq!(rig.calls(), [Call::Stand, Call::Say(0, SAY, "hello".into())]);
    }

    #[test]
    fn chat_is_refused_changed_or_redirected_as_the_restrictions_say() {
        let mut rig = Rig::new();
        rig.hold(&["sendchat"]);
        held_back(&rig.say("hello there"), "sendchat");
        assert_eq!(rig.calls(), []);
        // An emote goes through shortened, and the answer says so.
        let text = ok(&rig.say("/me nods slowly. Then she speaks at length")).unwrap();
        assert!(text.contains("shortened") && text.contains("sendchat"), "{text}");
        assert_eq!(rig.calls(), [Call::Say(0, SAY, "/me nods slowly".into())]);
        held_back(&rig.say("/me says \"hello\""), "sendchat");
        // A shout becomes normal chat, by the command and by the chat bar.
        rig.lift_all();
        rig.hold(&["chatshout"]);
        let text = ok(&rig.command(Request::Shout("over here".into()))).unwrap();
        assert!(text.contains("chatshout"), "{text}");
        assert!(ok(&rig.say("/shout over here")).is_some());
        assert_eq!(
            rig.calls(),
            [Call::Say(0, SAY, "over here".into()), Call::Say(0, SAY, "over here".into())]
        );
        // Everything is whispered.
        rig.lift_all();
        rig.hold(&["chatnormal"]);
        rig.say("hello");
        rig.command(Request::Whisper("psst".into()));
        assert_eq!(
            rig.calls(),
            [Call::Say(0, WHISPER, "hello".into()), Call::Say(0, WHISPER, "psst".into())]
        );
        // Redirected chat leaves channel 0, and `sendchat` has nothing to discard.
        rig.lift_all();
        rig.hold(&["redirchat:5", "sendchat"]);
        let text = ok(&rig.say("hello")).unwrap();
        assert!(text.contains("channel 5") && text.contains("redirchat:5"), "{text}");
        assert_eq!(rig.calls(), [Call::Say(5, SAY, "hello".into())]);
        // Private channels, but for the excepted one; `//` still means the
        // channel that was named last.
        rig.lift_all();
        rig.hold(&["sendchannel", "sendchannel:7"]);
        held_back(&rig.say("/8 open"), "sendchannel");
        assert_eq!(rig.say("/7 open").try_recv(), Ok(Response::Ok(None)));
        assert_eq!(rig.say("//again").try_recv(), Ok(Response::Ok(None)));
        assert_eq!(rig.calls(), [Call::Say(7, SAY, "open".into()), Call::Say(7, SAY, "again".into())]);
    }

    #[test]
    fn instant_messages_are_held_by_sendim_and_startim() {
        let mut rig = Rig::new();
        rig.hold(&["sendim"]);
        let (answer, sent) = rig.im(&jane().to_string(), "hello");
        held_back(&answer, "sendim");
        assert_eq!((sent, rig.calls()), (None, vec![]));
        // Another reason comes first: nobody by that name.
        let (answer, _) = rig.im("Nobody Here", "hello");
        let query = rig.lookup("nobody here");
        rig.found(query, &[]);
        assert!(error(&answer).contains("knows no avatar"));
        // The restriction is looked at once the avatar is known.
        let (answer, _) = rig.im("Jane Doe", "hello");
        let query = rig.lookup("jane doe");
        assert_eq!(rig.found(query, &jane_found()), []);
        held_back(&answer, "sendim");
        // One avatar barred, the others not.
        rig.lift_all();
        rig.hold(&[&format!("sendimto:{}", jane())]);
        held_back(&rig.im(&jane().to_string(), "hello").0, &format!("sendimto:{}", jane()));
        assert!(rig.im(&john().to_string(), "hello").1.is_some());
        rig.calls();
        // No new conversations: Jane has written since the login, John has not.
        let mut rig = Rig::new();
        rig.hold(&["startim"]);
        rig.commands.im_received(jane());
        assert!(rig.im(&jane().to_string(), "hi").1.is_some());
        held_back(&rig.im(&john().to_string(), "hi").0, "startim");
        assert_eq!(rig.calls(), [Call::Im(jane(), "hi".into())]);
        // One the bot wrote to before the restriction is a conversation too.
        rig.lift_all();
        assert!(rig.im(&john().to_string(), "hi").1.is_some());
        rig.hold(&["startim"]);
        assert!(rig.im(&john().to_string(), "again").1.is_some());
        // They end with the session.
        rig.commands.session_lost();
        held_back(&rig.im(&john().to_string(), "hi").0, "startim");
    }

    /// Carries out an `im` to Jane of this type as `origin`'s.
    fn im_as(rig: &mut Rig, origin: Origin, kind: ImType, text: &str) -> (Receiver<Response>, Option<SentIm>) {
        let (reply, answer) = mpsc::channel();
        let request = Request::Im {
            to: jane().to_string(),
            text: text.to_string(),
            kind,
        };
        let sent = rig.commands.handle_from(origin, request, reply, Some(&mut rig.grid), rig.now);
        (answer, sent)
    }

    #[test]
    fn the_type_of_an_im_says_how_it_goes_out() {
        let sent = |text: &str, auto: bool, by: SentBy| {
            Some(SentIm {
                name: String::new(),
                auto,
                by,
                ..sent_to_jane(text)
            })
        };
        let mut rig = Rig::new();
        // An automatic response by hand.
        let (answer, went) = im_as(&mut rig, Origin::Operator, ImType::Autoresponse, "back in an hour");
        assert_eq!(went, sent("back in an hour", true, SentBy::Operator));
        assert_eq!(answer.try_recv(), Ok(Response::Ok(Some(format!("sent to {}", jane())))));
        assert_eq!(rig.calls(), [Call::AutoIm(jane(), "back in an hour".into())]);
        // A plain message from a handler.
        let (_, went) = im_as(&mut rig, Origin::Handler(Standing::Held), ImType::Regular, "hello");
        assert_eq!(went, sent("hello", false, SentBy::Handler));
        assert_eq!(rig.calls(), [Call::Im(jane(), "hello".into())]);
        // What `default` stands for is the origin's to say.
        let (_, went) = im_as(&mut rig, Origin::Handler(Standing::Held), ImType::Default, "hello");
        assert_eq!(went, sent("hello", true, SentBy::Handler));
        assert_eq!(rig.calls(), [Call::AutoIm(jane(), "hello".into())]);
        for origin in [Origin::Operator, Origin::Exempt, Origin::Page, Origin::Bot] {
            let (_, went) = im_as(&mut rig, origin, ImType::Default, "hello");
            assert!(went.is_some_and(|sent| !sent.auto), "{origin:?}");
            assert_eq!(rig.calls(), [Call::Im(jane(), "hello".into())], "{origin:?}");
        }
        let (_, went) = im_as(&mut rig, Origin::Operator, ImType::Regular, "hello");
        assert_eq!(went, sent("hello", false, SentBy::Operator));
        // An automatic response that cannot be sent is refused like any.
        rig.grid.offline = true;
        let (answer, went) = im_as(&mut rig, Origin::Handler(Standing::Held), ImType::Default, "hello");
        assert_eq!((error(&answer).as_str(), went), (NOT_CONNECTED, None));
    }

    #[test]
    fn a_handlers_im_is_held_to_the_restrictions_as_the_bots_own() {
        let mut rig = Rig::new();
        take_refusals();
        rig.hold(&["sendim"]);
        rig.commands.im_received(jane());
        let (answer, sent) = im_as(&mut rig, Origin::Handler(Standing::Held), ImType::Default, "Away");
        // It is told without the way past it, which is the operator's.
        let reason = error(&answer);
        assert!(reason.starts_with("sendim, held by "), "{reason}");
        assert!(!reason.contains("override"), "{reason}");
        assert_eq!((sent, rig.calls()), (None, vec![]));
        // The handlers write its line in the log, with the handler's name.
        assert_eq!(take_refusals(), [] as [String; 0]);
        // `startim` does not hold back an answer to one who wrote first.
        rig.lift_all();
        rig.hold(&["startim"]);
        let (_, sent) = im_as(&mut rig, Origin::Handler(Standing::Held), ImType::Default, "Away");
        assert!(sent.is_some());
        assert_eq!(rig.calls(), [Call::AutoIm(jane(), "Away".into())]);
        // To one who has not, it does.
        rig.commands.session_lost();
        let (answer, sent) = im_as(&mut rig, Origin::Handler(Standing::Held), ImType::Default, "Away");
        assert!(error(&answer).starts_with("startim, held by "));
        assert_eq!(sent, None);
        // A lookup that fails is the handlers' to write down as well.
        rig.lift_all();
        let (reply, answer) = mpsc::channel();
        let request = Request::Im {
            to: "Nobody Here".to_string(),
            text: "hello".to_string(),
            kind: ImType::Default,
        };
        let sent = rig
            .commands
            .handle_from(Origin::Handler(Standing::Held), request, reply, Some(&mut rig.grid), rig.now);
        assert_eq!(sent, None);
        let query = rig.lookup("nobody here");
        rig.found(query, &[]);
        assert!(error(&answer).contains("knows no avatar"));
        assert_eq!(take_refusals(), [] as [String; 0]);
    }

    #[test]
    fn sitting_and_standing_are_held_by_unsit_sit_and_sittp() {
        let (chair, bench, stool) = (other_object(), Uuid::from_bytes([0x61; 16]), Uuid::from_bytes([0x62; 16]));
        let sit = |object: Uuid| Request::Sit(object.to_string());
        let mut rig = Rig::new();
        rig.hold(&["unsit"]);
        // Standing: sitting down is no standing up.
        not_answered(&rig.command(sit(chair)));
        assert_eq!(rig.calls(), [Call::Sit(chair)]);
        // Seated: no standing up, and no changing seats.
        rig.grid.sitting = Sitting::Object;
        held_back(&rig.command(Request::Stand), "unsit");
        held_back(&rig.command(sit(bench)), "unsit");
        held_back(&rig.command(Request::Sit("ground".into())), "unsit");
        rig.grid.sitting = Sitting::Ground;
        held_back(&rig.command(Request::Stand), "unsit");
        assert_eq!(rig.calls(), []);
        assert!(rig.commands.take_manual(), "the first sit went manual");
        assert!(!rig.commands.take_manual(), "a refused command does not");
        // No sitting at all.
        let mut rig = Rig::new();
        rig.hold(&["sit"]);
        held_back(&rig.command(sit(chair)), "sit");
        held_back(&rig.command(Request::Sit("ground".into())), "sit");
        rig.lift_all();
        rig.hold(&["interact"]);
        held_back(&rig.command(sit(chair)), "interact");
        // From afar: 10 m is too far, 1 m is not, and an object of unknown
        // place counts as too far once the scan has had its time.
        rig.lift_all();
        rig.hold(&["sittp"]);
        rig.described(chair, Placement::InWorld, 10.0);
        rig.described(stool, Placement::InWorld, 1.0);
        held_back(&rig.command(sit(chair)), "sittp");
        not_answered(&rig.command(sit(stool)));
        rig.grid.look = Ok(Look::GaveUp);
        let reason = held_back(&rig.command(sit(bench)), "sittp");
        assert!(reason.contains("does not know how far"), "{reason}");
        assert_eq!(rig.calls(), [Call::Sit(stool), Call::LookFor(bench)]);
        assert_eq!(rig.commands.take_moves().last().and_then(|began| began.object), Some(stool));
    }

    #[test]
    fn teleports_are_held_by_tploc_tplocal_and_a_seated_unsit() {
        let mut rig = Rig::new();
        rig.hold(&["tploc"]);
        held_back(&rig.tp(&["128", "128", "25", "Elsewhere"]), "tploc");
        held_back(&rig.tp(&["12", "20", "30"]), "tploc");
        // Inside the region only; the avatar is in `Home` at 10, 20, 30.
        rig.lift_all();
        rig.hold(&["tplocal"]);
        held_back(&rig.tp(&["200", "200", "25"]), "tplocal");
        held_back(&rig.tp(&["200", "200", "25", "home"]), "tplocal");
        not_answered(&rig.tp(&["128", "128", "25", "Elsewhere"]));
        assert_eq!(rig.calls(), [Call::Teleport("Elsewhere".into(), [128.0, 128.0, 25.0])]);
        // Within the distance the holder gives.
        rig.lift_all();
        rig.hold(&["tplocal:10"]);
        not_answered(&rig.tp(&["14", "23", "30"]));
        held_back(&rig.tp(&["30", "20", "30"]), "tplocal:10");
        assert_eq!(rig.calls(), [Call::Teleport("Home".into(), [14.0, 23.0, 30.0])]);
        // Seated and held.
        rig.lift_all();
        rig.hold(&["unsit"]);
        rig.grid.sitting = Sitting::Object;
        held_back(&rig.tp(&["128", "128", "25", "Elsewhere"]), "unsit");
        rig.offer(jane(), "Jane Doe", Uuid::from_bytes([0x71; 16]));
        held_back(&rig.accept("tp", None), "unsit");
        assert_eq!(rig.calls(), []);
        // The offer still waits, and is accepted once the avatar stands.
        rig.grid.sitting = Sitting::No;
        not_answered(&rig.accept("tp", None));
        assert_eq!(rig.calls(), [Call::AcceptTp(Uuid::from_bytes([0x71; 16]))]);
    }

    // ---------------------------------------------------------- landmarks

    impl Rig {
        fn tplm(&mut self, landmark: &str) -> Request {
            let _ = self;
            Request::Tplm(landmark.to_string())
        }
    }

    #[test]
    fn tplm_teleports_by_the_landmarks_asset_and_waits_for_the_arrival() {
        let mut rig = Rig::new();
        // By its path: looked up as every item is, with 50 s for the grid.
        let answer = rig.command(Request::Tplm("Landmarks/Club entrance".into()));
        not_answered(&answer);
        assert_eq!(rig.grid.jobs[0].1, rig.now + inventory::LIMIT);
        let (id, what) = rig.job();
        assert_eq!(what, What::Find(path(&["Landmarks", "Club entrance"])));
        assert_eq!(rig.calls(), [], "nothing is asked of the simulator before the landmark is found");
        assert!(!rig.commands.take_manual());
        rig.answer(id, Ok(Outcome::Found(club())));
        assert_eq!(rig.calls(), [Call::Landmark(club().asset_id)]);
        // It is no place for `last_cmd`: the bot does not know where it led.
        let moves = rig.commands.take_moves();
        assert!(!moves.is_empty() && moves.iter().all(|began| began.to.is_none()), "{moves:?}");
        not_answered(&answer);
        rig.commands.arrived("Blue Lagoon");
        assert_eq!(ok(&answer), Some("arrived in Blue Lagoon".to_string()));

        // By its UUID.
        let request = rig.tplm(&club().id.to_string());
        let answer = rig.command(request);
        let (id, what) = rig.job();
        assert_eq!(what, What::Find(Ref::Id(club().id)));
        // A link was followed by the lookup: what comes back is the landmark.
        rig.answer(id, Ok(Outcome::Found(club())));
        assert_eq!(rig.calls(), [Call::Landmark(club().asset_id)]);
        // The grid's failure is the command's error; later ones are nobody's.
        assert!(rig.commands.teleport_failed("Could not find the landmark asset data").is_some());
        assert_eq!(error(&answer), "Could not find the landmark asset data");
        assert!(rig.commands.teleport_failed("no answer within 60 s").is_none());
    }

    #[test]
    fn tplm_refuses_what_is_no_landmark_and_what_is_not_found() {
        let mut rig = Rig::new();
        // Not a landmark: named with its type, and nothing is sent.
        let request = rig.tplm("Objects/Radio");
        let reason = error(&rig.with_item(request, &radio()));
        assert!(
            reason.contains("\"Radio\"") && reason.contains("is an object, not a landmark"),
            "{reason}"
        );
        // A landmark without its asset would send the avatar home.
        let hollow = Item {
            asset_id: Uuid::nil(),
            ..club()
        };
        let request = rig.tplm("Landmarks/Club entrance");
        let reason = error(&rig.with_item(request, &hollow));
        assert!(reason.contains("does not give the bot the landmark itself"), "{reason}");
        // Not found: the lookup's own reason.
        let answer = rig.command(Request::Tplm("Landmarks/Nowhere".into()));
        let (id, _) = rig.job();
        rig.answer(id, Err(Failed::Reason("\"Nowhere\" was not found in \"Landmarks\"".into())));
        assert!(error(&answer).contains("\"Nowhere\" was not found"));
        // The grid's silence.
        let answer = rig.command(Request::Tplm("Landmarks/Club entrance".into()));
        let (id, _) = rig.job();
        rig.answer(id, Err(Failed::TimedOut));
        assert!(error(&answer).contains("did not answer the lookup of \"Landmarks/Club entrance\" within 50 s"));
        // None of them moved the avatar or changed the mode.
        assert_eq!(rig.calls(), []);
        assert!(!rig.commands.take_manual());
        // Between logins nothing is looked up.
        rig.grid.offline = true;
        let reason = error(&rig.command(Request::Tplm("Landmarks/Club entrance".into())));
        assert_eq!(reason, NOT_CONNECTED);
        assert!(rig.grid.jobs.is_empty());
        assert!(!rig.commands.take_manual());
    }

    #[test]
    fn landmark_teleports_are_held_by_tplm_and_a_seated_unsit() {
        let mut rig = Rig::new();
        rig.hold(&["tplm"]);
        let request = rig.tplm("Landmarks/Club entrance");
        let reason = held_back(&rig.with_item(request, &club()), "tplm");
        assert!(reason.contains("Collar"), "{reason}");
        assert_eq!(rig.calls(), []);
        assert!(!rig.commands.take_manual());
        // It does not hold a teleport by coordinates.
        not_answered(&rig.tp(&["128", "128", "25", "Elsewhere"]));
        assert_eq!(rig.calls(), [Call::Teleport("Elsewhere".into(), [128.0, 128.0, 25.0])]);
        // What is not found is answered with that, restriction or not.
        let answer = rig.command(Request::Tplm("Landmarks/Nowhere".into()));
        let (id, _) = rig.job();
        rig.answer(id, Err(Failed::Reason("\"Nowhere\" was not found in \"Landmarks\"".into())));
        assert!(error(&answer).contains("was not found"));
        // An override lets one through.
        let answer = rig.exempt(Request::Tplm("Landmarks/Club entrance".into()));
        let (id, _) = rig.job();
        rig.answer(id, Ok(Outcome::Found(club())));
        not_answered(&answer);
        assert_eq!(rig.calls(), [Call::Landmark(club().asset_id)]);
        // What holds coordinates does not hold a landmark.
        rig.lift_all();
        rig.hold(&["tploc", "tplocal"]);
        let request = rig.tplm("Landmarks/Club entrance");
        not_answered(&rig.with_item(request, &club()));
        assert_eq!(rig.calls(), [Call::Landmark(club().asset_id)]);
        // Seated and held.
        rig.lift_all();
        rig.hold(&["unsit"]);
        rig.grid.sitting = Sitting::Object;
        let request = rig.tplm("Landmarks/Club entrance");
        held_back(&rig.with_item(request, &club()), "unsit");
        assert_eq!(rig.calls(), []);
        rig.grid.sitting = Sitting::No;
        let request = rig.tplm("Landmarks/Club entrance");
        not_answered(&rig.with_item(request, &club()));
        assert_eq!(rig.calls(), [Call::Landmark(club().asset_id)]);
    }

    #[test]
    fn touching_is_held_by_what_the_object_is() {
        let (door, lever, button) = (other_object(), Uuid::from_bytes([0x61; 16]), Uuid::from_bytes([0x62; 16]));
        let touch = |object: Uuid| Request::Touch(object.to_string(), Aim::default());
        let mut rig = Rig::new();
        // No inventory service: an unknown UUID is no item the touch waits for.
        rig.grid.no_inventory = true;
        rig.described(door, Placement::InWorld, 1.0);
        rig.described(lever, Placement::InWorld, 1.0);
        rig.described(button, Placement::InWorld, 6.0);
        rig.described(collar(), Placement::Worn, 0.0);
        rig.hold(&["touchworld", &format!("touchworld:{lever}")]);
        held_back(&rig.command(touch(door)), "touchworld");
        assert_eq!(rig.command(touch(lever)).try_recv(), Ok(Response::Ok(None)));
        assert_eq!(rig.command(touch(collar())).try_recv(), Ok(Response::Ok(None)));
        assert_eq!(rig.calls(), [Call::Touch(lever), Call::Touch(collar())]);
        rig.lift_all();
        rig.hold(&["touchattachself", "fartouch"]);
        held_back(&rig.command(touch(collar())), "touchattachself");
        // By its inventory item the collar is the same attachment.
        let collar_item = Uuid::from_bytes([0xC1; 16]);
        rig.grid.worn = vec![(collar(), collar_item)];
        held_back(&rig.command(touch(collar_item)), "touchattachself");
        rig.grid.worn.clear();
        held_back(&rig.command(touch(button)), "fartouch");
        assert_eq!(rig.command(touch(door)).try_recv(), Ok(Response::Ok(None)));
        // An object that holds `touchme` can be touched, but not under `interact`.
        rig.lift_all();
        rig.hold(&["touchall"]);
        rig.hold_as(Who::Object(lever), "Lever", "touchme");
        held_back(&rig.command(touch(door)), "touchall");
        assert_eq!(rig.command(touch(lever)).try_recv(), Ok(Response::Ok(None)));
        rig.hold(&["interact"]);
        held_back(&rig.command(touch(lever)), "interact");
        rig.calls();
        // An object the simulator has not described is touched as before,
        // with the session's own wait, when no row of the table is held.
        rig.lift_all();
        rig.hold(&["sittp", "touchme"]);
        rig.grid.touch = Ok(Touch::Waiting);
        let unknown = Uuid::from_bytes([0x63; 16]);
        let answer = rig.command(touch(unknown));
        not_answered(&answer);
        assert_eq!(rig.calls(), [Call::Touch(unknown)]);
        rig.commands.touched(unknown);
        assert_eq!(answer.try_recv(), Ok(Response::Ok(None)));
        // Under `interact` nothing it may turn out to be is touched: refused
        // at once, without looking.
        rig.hold(&["interact"]);
        held_back(&rig.command(touch(unknown)), "interact");
        assert_eq!(rig.calls(), []);
    }

    // --------------------------------------- objects the bot does not know

    /// The answer when the bot has not described an object to the fake grid.
    fn not_known(answer: &Receiver<Response>, object: Uuid) {
        assert_eq!(error(answer), format!("object {object} is not known to the bot"));
    }

    impl Rig {
        /// The simulator has described `object` now, as the session reports.
        fn now_described(&mut self, object: Uuid, placement: Placement, distance: f32) {
            self.described(object, placement, distance);
            self.commands.described(object, Some(&mut self.grid), self.now);
        }

        /// The time to look for `object` has passed.
        fn never_described(&mut self, object: Uuid) {
            self.grid.look = Ok(Look::GaveUp);
            self.commands.not_described(object, Some(&mut self.grid), self.now);
        }
    }

    #[test]
    fn a_sit_waits_for_its_seat_under_sittp() {
        let chair = Uuid::from_bytes([0x61; 16]);
        let sit = Request::Sit(chair.to_string());
        let mut rig = Rig::new();
        rig.hold(&["sittp:20"]);
        // Sit that waits for its seat: looked for, nothing sent, not manual.
        let answer = rig.command(sit.clone());
        not_answered(&answer);
        assert_eq!(rig.calls(), [Call::LookFor(chair)]);
        assert!(!rig.commands.take_manual());
        // Described 3 m away: the sit goes out, and is answered as without the wait.
        rig.now_described(chair, Placement::InWorld, 3.0);
        assert_eq!(rig.calls(), [Call::Sit(chair)]);
        assert_eq!(rig.commands.take_moves().last().and_then(|began| began.object), Some(chair));
        not_answered(&answer);
        rig.commands.seated(chair);
        assert!(matches!(answer.try_recv(), Ok(Response::Ok(_))));
        // Something else described is nobody's business.
        rig.commands.described(Uuid::from_bytes([0x69; 16]), Some(&mut rig.grid), rig.now);
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn a_seat_that_turns_out_too_far_is_refused_with_its_distance() {
        let chair = Uuid::from_bytes([0x61; 16]);
        let mut rig = Rig::new();
        rig.hold(&["sittp"]);
        let answer = rig.command(Request::Sit(chair.to_string()));
        not_answered(&answer);
        rig.calls();
        rig.now_described(chair, Placement::InWorld, 10.0);
        let reason = held_back(&answer, "sittp");
        assert!(reason.contains("10.0 m away"), "{reason}");
        assert_eq!(rig.calls(), []);
        assert!(!rig.commands.take_manual(), "a refused command does not go manual");
    }

    #[test]
    fn a_seat_never_described_is_refused_and_later_ones_at_once() {
        let ghost = Uuid::from_bytes([0x61; 16]);
        let sit = Request::Sit(ghost.to_string());
        let mut rig = Rig::new();
        rig.hold(&["sittp"]);
        let answer = rig.command(sit.clone());
        not_answered(&answer);
        rig.calls();
        rig.never_described(ghost);
        let reason = held_back(&answer, "sittp");
        assert!(reason.contains("does not know how far"), "{reason}");
        // After the scan has had its time: refused at once.
        let reason = held_back(&rig.command(sit), "sittp");
        assert!(reason.contains("does not know how far"), "{reason}");
        // Asked again at the deadline, which is how the bot learns that the
        // scan gave up, and once more for the second command.
        assert_eq!(rig.calls(), [Call::LookFor(ghost), Call::LookFor(ghost)]);
        assert!(!rig.commands.take_manual());
    }

    #[test]
    fn without_a_restriction_that_needs_it_nothing_is_looked_for() {
        let chair = Uuid::from_bytes([0x61; 16]);
        let mut rig = Rig::new();
        // No restriction, no wait.
        not_answered(&rig.command(Request::Sit(chair.to_string())));
        assert_eq!(rig.calls(), [Call::Sit(chair)]);
        rig.commands.seated(chair);
        // A restriction that refuses whatever the distance: refused at once.
        rig.hold(&["sit", "sittp"]);
        held_back(&rig.command(Request::Sit(chair.to_string())), "sit");
        assert_eq!(rig.calls(), []);
        // The exempt command never waits for a restriction's sake.
        not_answered(&rig.exempt(Request::Sit(chair.to_string())));
        assert_eq!(rig.calls(), [Call::Sit(chair)]);
    }

    #[test]
    fn a_wait_ends_with_the_region_or_the_session() {
        let (chair, door) = (Uuid::from_bytes([0x61; 16]), Uuid::from_bytes([0x62; 16]));
        let mut rig = Rig::new();
        rig.hold(&["sittp", "touchworld"]);
        // Region left while waiting: looked at again, and not in a region.
        let answer = rig.command(Request::Sit(chair.to_string()));
        rig.grid.offline = true;
        rig.commands.not_described(chair, Some(&mut rig.grid), rig.now);
        assert_eq!(error(&answer), NOT_CONNECTED);
        // The session lost: every wait is answered.
        rig.grid.offline = false;
        let sit = rig.command(Request::Sit(chair.to_string()));
        let touch = rig.command(Request::Touch(door.to_string(), Aim::default()));
        rig.commands.session_lost();
        assert_eq!(error(&sit), "the session was lost");
        assert_eq!(error(&touch), "the session was lost");
        rig.commands.described(chair, Some(&mut rig.grid), rig.now);
        rig.calls();
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn a_sit_is_decided_by_the_restrictions_in_force_when_its_object_is_described() {
        let chair = Uuid::from_bytes([0x61; 16]);
        let mut rig = Rig::new();
        rig.hold(&["sittp:20"]);
        let answer = rig.command(Request::Sit(chair.to_string()));
        not_answered(&answer);
        assert_eq!(rig.calls(), [Call::LookFor(chair)]);
        // A restriction that refuses any sit comes into force meanwhile.
        rig.hold(&["sit"]);
        rig.now_described(chair, Placement::InWorld, 3.0);
        held_back(&answer, "sit");
        assert_eq!(rig.calls(), []);
        assert!(!rig.commands.take_manual());
    }

    #[test]
    fn a_touch_under_a_restriction_looks_first_and_touches_what_it_finds() {
        let (door, hat, ghost) = (
            Uuid::from_bytes([0x61; 16]),
            Uuid::from_bytes([0x62; 16]),
            Uuid::from_bytes([0x63; 16]),
        );
        let touch = |object: Uuid| Request::Touch(object.to_string(), Aim::default());
        let mut rig = Rig::new();
        // No inventory service: an unknown UUID is no item the touch waits for.
        rig.grid.no_inventory = true;
        rig.hold(&["touchattach"]);
        // Touch under a restriction: looked for, not touched with the
        // session's own wait.
        let aimed = Click { face: 3, at: [0.1, 0.2] };
        let answer = rig.command(Request::Touch(door.to_string(), aimed.into()));
        not_answered(&answer);
        assert_eq!(rig.calls(), [Call::LookFor(door)]);
        // A door rezzed in the region: touched once it is described,
        // where the command aimed.
        rig.now_described(door, Placement::InWorld, 3.0);
        assert_eq!(answer.try_recv(), Ok(Response::Ok(None)));
        assert_eq!(rig.calls(), [Call::Touch(door)]);
        assert_eq!(rig.grid.clicks, [aimed]);
        // Another's attachment: refused once described.
        let answer = rig.command(touch(hat));
        rig.calls();
        rig.now_described(hat, Placement::WornBy(jane()), 2.0);
        held_back(&answer, "touchattach");
        assert_eq!(rig.calls(), []);
        // Never described: refused as an unknown object is.
        let answer = rig.command(touch(ghost));
        rig.never_described(ghost);
        not_known(&answer, ghost);
        // And at once after the scan has had its time.
        not_known(&rig.command(touch(ghost)), ghost);
        assert_eq!(rig.calls(), [Call::LookFor(ghost), Call::LookFor(ghost), Call::LookFor(ghost)]);
        // `fartouch` wants a distance, which only a description gives.
        rig.lift_all();
        rig.hold(&["fartouch"]);
        rig.grid.look = Ok(Look::Waiting);
        let far = Uuid::from_bytes([0x64; 16]);
        let answer = rig.command(touch(far));
        rig.now_described(far, Placement::InWorld, 6.0);
        held_back(&answer, "fartouch");
    }

    fn cuff() -> Item {
        item("Cuff", ASSET_OBJECT, 5)
    }

    fn badge() -> Item {
        item("Badge", ASSET_OBJECT, 0)
    }

    #[test]
    fn a_locked_attachment_stays_on() {
        let mut rig = Rig::new();
        // The collar is the object of `Cuff`, and a child prim of it holds the lock.
        let child = Uuid::from_bytes([0xC1; 16]);
        rig.grid.attached = vec![(cuff().id, 5), (watch().id, 5)];
        rig.grid.worn = vec![(collar(), cuff().id), (child, cuff().id)];
        rig.hold_as(Who::Object(child), "Cuff", "detach");
        let answer = rig.with_item(Request::Detach("Objects/Cuff".into()), &cuff());
        let reason = held_back(&answer, "detach");
        assert!(reason.contains(&format!("Cuff <{child}>")), "{reason}");
        assert_eq!(rig.calls(), []);
        // What is not locked comes off.
        let answer = rig.with_item(Request::Detach("Objects/Watch".into()), &watch());
        not_answered(&answer);
        assert_eq!(rig.calls(), [Call::Detach(watch().id)]);
        rig.sim_detached(&watch());
        // The whole point: the watch goes, the cuff stays, and the answer says so.
        rig.grid.attached = vec![(cuff().id, 5), (watch().id, 5)];
        let answer = rig.command(Request::Detach("left hand".into()));
        let (id, _) = rig.job();
        rig.answer(id, Ok(Outcome::Items(vec![cuff(), watch()])));
        assert_eq!(rig.calls(), [Call::Detach(watch().id)]);
        assert!(rig.sim_detached(&watch()));
        let reason = error(&answer);
        assert!(
            reason.starts_with("detached \"Watch\"")
                && reason.contains("\"Cuff\"")
                && reason.contains("stayed on: refused by RLV: detach, held by Cuff"),
            "{reason}"
        );
        // Nothing on the point can go: nothing is sent.
        let answer = rig.command(Request::Detach("left hand".into()));
        let (id, _) = rig.job();
        rig.answer(id, Ok(Outcome::Items(vec![cuff()])));
        let reason = error(&answer);
        assert!(reason.contains("\"Cuff\"") && reason.contains("stayed on"), "{reason}");
        assert_eq!(rig.calls(), []);
        // Unlocked, it comes off.
        rig.lift_all();
        not_answered(&rig.with_item(Request::Detach("Objects/Cuff".into()), &cuff()));
        assert_eq!(rig.calls(), [Call::Detach(cuff().id)]);
    }

    #[test]
    fn attachment_points_are_locked_full_or_empty() {
        let mut rig = Rig::new();
        rig.grid.attached = vec![(watch().id, 5)];
        rig.hold(&["detach:left hand"]);
        held_back(
            &rig.with_item(Request::Detach("Objects/Watch".into()), &watch()),
            "detach:left hand",
        );
        let attach = rig.attach("Objects/Radio", Some("left hand"));
        held_back(&rig.with_item(attach, &radio()), "detach:left hand");
        // The radio was last on the left hand: without a point it would go there.
        let attach = rig.attach("Objects/Radio", None);
        held_back(&rig.with_item(attach, &radio()), "detach:left hand");
        // Elsewhere it may go.
        let attach = rig.attach("Objects/Radio", Some("chest"));
        not_answered(&rig.with_item(attach, &radio()));
        assert_eq!(rig.calls(), [Call::Attach(radio(), 1)]);
        // Nothing may be attached anywhere.
        let mut rig = Rig::new();
        rig.hold(&["addattach"]);
        let attach = rig.attach("Objects/Radio", None);
        held_back(&rig.with_item(attach, &radio()), "addattach");
        // `wear` of an object is an attach.
        held_back(&rig.with_item(Request::Wear("Objects/Radio".into()), &radio()), "addattach");
        // A point that is not known beforehand may be the closed one.
        rig.lift_all();
        rig.hold(&["addattach:chest"]);
        let attach = rig.attach("Objects/Badge", None);
        let reason = held_back(&rig.with_item(attach, &badge()), "addattach:chest");
        assert!(reason.contains("not known"), "{reason}");
        let attach = rig.attach("Objects/Badge", Some("right hand"));
        not_answered(&rig.with_item(attach, &badge()));
        // One whose last point is known and open goes there.
        let attach = rig.attach("Objects/Radio", None);
        not_answered(&rig.with_item(attach, &radio()));
        assert_eq!(rig.calls(), [Call::Attach(badge(), 6), Call::Attach(radio(), 0)]);
        // Nothing may be detached.
        rig.lift_all();
        rig.hold(&["remattach"]);
        rig.grid.attached = vec![(watch().id, 5)];
        held_back(&rig.with_item(Request::Detach("Objects/Watch".into()), &watch()), "remattach");
    }

    #[test]
    fn clothing_is_held_by_addoutfit_and_remoutfit() {
        let mut rig = Rig::new();
        rig.grid.outfit = true;
        rig.hold(&["remoutfit:shirt"]);
        held_back(&rig.command(Request::Detach("shirt".into())), "remoutfit:shirt");
        held_back(
            &rig.with_item(Request::Detach("Clothing/Blue shirt".into()), &shirt()),
            "remoutfit:shirt",
        );
        assert_eq!(rig.grid.jobs.len(), 0);
        not_answered(&rig.command(Request::Detach("pants".into())));
        assert!(matches!(rig.job().1, What::TakeOff(_)));
        // Putting it on is another matter.
        not_answered(&rig.with_item(Request::Wear("Clothing/Blue shirt".into()), &shirt()));
        assert!(matches!(rig.job().1, What::Wear(_)));
        rig.lift_all();
        rig.hold(&["addoutfit"]);
        held_back(&rig.with_item(Request::Wear("Clothing/Blue shirt".into()), &shirt()), "addoutfit");
        assert_eq!(rig.grid.jobs.len(), 0);
    }

    #[test]
    fn the_inventory_is_closed_by_showinv_but_items_can_still_be_named() {
        let mut rig = Rig::new();
        rig.hold(&["showinv"]);
        held_back(&rig.inventory(&["Objects"]), "showinv");
        assert_eq!(rig.grid.jobs.len(), 0);
        let attach = rig.attach("Objects/Radio", None);
        not_answered(&rig.with_item(attach, &radio()));
        assert_eq!(rig.calls(), [Call::Attach(radio(), 0)]);
    }

    #[test]
    fn restoring_leaves_out_what_an_attach_would_be_refused_for() {
        let mut rig = Rig::new();
        rig.hold_as(Who::Operator, "", "addattach:chest");
        let chest_badge = item("Badge", ASSET_OBJECT, 1);
        let id = rig.compare();
        rig.listed(id, &[chest_badge.clone(), watch()]);
        assert_eq!(rig.calls(), [Call::Attach(watch(), 0)]);
        let told = rig.told();
        let left_out: Vec<&String> = told.iter().filter(|line| line.contains("not restored")).collect();
        assert_eq!(left_out.len(), 1, "{told:?}");
        assert!(
            left_out[0].contains("\"Badge\"") && left_out[0].contains("addattach:chest, held by the operator"),
            "{told:?}"
        ); // Scenario "A restore that is refused": missing once the other
           // one has come.
        assert_eq!(rig.outfit(), None);
        assert!(rig.sim_attached(&watch(), 5));
        assert_eq!(rig.outfit(), complete(&[&chest_badge], true));
        // And at the comparison where nothing else was asked for.
        let mut rig = Rig::new();
        rig.hold_as(Who::Operator, "", "addattach:chest");
        let id = rig.compare();
        rig.listed(id, std::slice::from_ref(&chest_badge));
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.commands.take_outfit_complete(), complete(&[&chest_badge], true));
    }

    // ------------------------------------- offers and requests under RLV

    #[test]
    fn tplure_drops_the_offers_it_forbids() {
        let mut rig = Rig::new();
        rig.hold(&["tplure"]);
        rig.offer(jane(), "Jane Doe", lure(0x71));
        assert_eq!(rig.calls(), []);
        assert!(error(&rig.accept("tp", None)).contains("no teleport offer waits"));
        let told = rig.told();
        assert!(
            told.iter()
                .any(|line| line.contains("Jane Doe") && line.contains("dropped: tplure, held by Collar")),
            "{told:?}"
        );
        // Also one the bot asked for.
        ok(&rig.command(Request::AskTp {
            to: jane().to_string(),
            message: String::new(),
        }));
        rig.calls();
        rig.offer(jane(), "Jane Doe", lure(0x72));
        assert_eq!(rig.calls(), []);
        assert!(error(&rig.accept("tp", None)).contains("no teleport offer waits"));
        // An excepted avatar's offer is decided as without `tplure`: it waits.
        rig.hold(&[&format!("tplure:{}", jane())]);
        rig.offer(jane(), "Jane Doe", lure(0x73));
        not_answered(&rig.accept("tp", None));
        assert_eq!(rig.calls(), [Call::AcceptTp(lure(0x73))]);
    }

    #[test]
    fn an_offer_that_waits_is_not_accepted_while_tplure_forbids_it() {
        let mut rig = Rig::new();
        rig.offer(jane(), "Jane Doe", lure(0x71));
        rig.hold(&["tplure"]);
        held_back(&rig.accept("tp", Some("Jane Doe")), "tplure");
        assert_eq!(rig.calls(), []);
        // It still waits.
        rig.lift_all();
        not_answered(&rig.accept("tp", Some("Jane Doe")));
        assert_eq!(rig.calls(), [Call::AcceptTp(lure(0x71))]);
    }

    #[test]
    fn the_offer_that_answers_an_exempt_requesttp_is_exempt_too() {
        let mut rig = Rig::new();
        rig.hold(&["tplure"]);
        rig.grid.sitting = Sitting::Object;
        rig.hold(&["unsit"]);
        ok(&rig.exempt(Request::AskTp {
            to: jane().to_string(),
            message: String::new(),
        }));
        rig.calls();
        rig.offer(jane(), "Jane Doe", lure(0x71));
        assert_eq!(rig.calls(), [Call::AcceptTp(lure(0x71))]);
        // One offer per request: the next is dropped.
        rig.offer(jane(), "Jane Doe", lure(0x72));
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn accepttp_has_the_bot_accept_offers_by_itself() {
        let mut rig = Rig::new();
        rig.hold(&[&format!("accepttp:{}", jane())]);
        rig.offer(jane(), "Jane Doe", lure(0x71));
        assert_eq!(rig.calls(), [Call::AcceptTp(lure(0x71))]);
        assert!(rig.commands.take_manual(), "accepting moves the avatar");
        // Not from anyone else.
        rig.offer(john(), "John Roe", lure(0x72));
        assert_eq!(rig.calls(), []);
        assert!(!rig.commands.take_manual());
        // Without an option, from anyone.
        rig.hold(&["accepttp"]);
        rig.offer(john(), "John Roe", lure(0x73));
        assert_eq!(rig.calls(), [Call::AcceptTp(lure(0x73))]);
        rig.commands.take_manual();
        // `tplure` comes first.
        rig.hold(&["tplure"]);
        rig.offer(john(), "John Roe", lure(0x74));
        assert_eq!(rig.calls(), []);
        // A seated `unsit` makes the offer wait for the operator.
        rig.lift_all();
        rig.hold(&["accepttp", "unsit"]);
        rig.grid.sitting = Sitting::Object;
        rig.offer(john(), "John Roe", lure(0x75));
        assert_eq!(rig.calls(), []);
        assert!(!rig.commands.take_manual());
        rig.grid.sitting = Sitting::No;
        not_answered(&rig.accept("tp", None));
        assert_eq!(rig.calls(), [Call::AcceptTp(lure(0x75))]);
    }

    #[test]
    fn requests_to_be_teleported_here_are_answered_or_dropped_for_rlv() {
        let mut rig = Rig::new();
        // Without RLV's say they are for the rules, and wait when those
        // leave them to the operator.
        rig.commands
            .teleport_requested(jane(), "Jane Doe", "please", Some(&mut rig.grid), rig.now);
        assert_eq!(rig.calls(), []);
        let told = rig.told();
        assert!(
            told.len() == 1 && told[0].contains("to be teleported here: waits") && told[0].contains("accept tprequest"),
            "{told:?}"
        );
        assert_eq!(rig.waiting(), [format!("waiting: tprequest from Jane Doe <{}>", jane())]);
        rig.hold(&["accepttprequest"]);
        rig.commands
            .teleport_requested(jane(), "Jane Doe", "please", Some(&mut rig.grid), rig.now);
        assert_eq!(rig.calls(), [Call::OfferTp(jane(), "Join me in Home".into())]);
        assert!(!rig.commands.take_manual());
        // The offer answers what she asked before as well.
        assert_eq!(rig.waiting(), [] as [&str; 0]);
        // `tprequest` comes first.
        rig.hold(&["tprequest"]);
        rig.told();
        rig.commands
            .teleport_requested(jane(), "Jane Doe", "please", Some(&mut rig.grid), rig.now);
        assert_eq!(rig.calls(), []);
        let told = rig.told();
        assert!(told.len() == 1 && told[0].contains("dropped: tprequest"), "{told:?}");
        // Only the avatar that is named.
        rig.lift_all();
        rig.hold(&[&format!("accepttprequest:{}", jane())]);
        rig.commands
            .teleport_requested(john(), "John Roe", "", Some(&mut rig.grid), rig.now);
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn acceptpermission_grants_attach_and_controls_whatever_the_rules() {
        let mut rig = Rig::new();
        rig.hold(&["acceptpermission"]);
        rig.janes_asks(ball(), ATTACH | CONTROLS);
        assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ATTACH | CONTROLS)]);
        assert_eq!(
            rig.told(),
            [format!(
                "permission request (attach, controls) from Dance Ball <{}> of Jane Doe <{}>: \
                 accepted for RLV, which holds `acceptpermission`",
                ball(),
                jane()
            )]
        );
        // The other kinds are not RLV's to grant: such a request waits
        // whole.
        rig.janes_asks(other_ball(), CONTROLS | ANIM);
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.waiting().len(), 1);
        // One that cannot be granted now waits after all.
        rig.grid.offline = true;
        rig.asks(ball(), CONTROLS);
        let told = rig.told();
        assert!(
            told.last()
                .is_some_and(|line| line.contains("cannot be accepted now") && line.contains("`rslbot ctl accept controls`")),
            "{told:?}"
        );
        assert_eq!(rig.waiting().len(), 2);
    }

    #[test]
    fn denypermission_drops_requests_for_attach_and_controls() {
        let mut rig = Rig::new();
        rig.hold(&["denypermission", "acceptpermission"]);
        rig.janes_asks(ball(), ATTACH);
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.waiting().len(), 0);
        assert!(error(&rig.accept("attach", None)).contains("no request"));
        // Animations are not its business.
        rig.janes_asks(ball(), ANIM);
        assert_eq!(rig.waiting().len(), 1);
    }

    #[test]
    fn a_request_that_waits_is_not_decided_again_when_a_restriction_is_set() {
        let mut rig = Rig::new();
        rig.janes_asks(ball(), CONTROLS);
        assert_eq!(rig.waiting().len(), 1);
        rig.hold(&["acceptpermission"]);
        assert_eq!((rig.calls(), rig.waiting().len()), (vec![], 1));
        // The same script's next request is granted.
        rig.janes_asks(ball(), CONTROLS);
        assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), CONTROLS)]);
        // Under `denypermission` one that waits cannot be accepted, and waits on.
        rig.janes_asks(other_ball(), ANIM | CONTROLS);
        rig.lift_all();
        rig.hold(&["denypermission"]);
        held_back(&rig.accept("controls", None), "denypermission");
        assert_eq!(rig.waiting().len(), 1);
    }

    // ------------------------------------------------------------- scan

    use russel_protocol::udp::messages::{Properties, FLAG_SCRIPTED, FLAG_TOUCH};

    /// A prim at this distance; with a name it is named, as its owner's.
    fn seen(n: u8, distance: f32, named: Option<(&str, Uuid)>) -> Sighting {
        let object = Uuid::from_bytes([n; 16]);
        Sighting {
            object,
            local_id: u32::from(n),
            distance,
            position: [0.0; 3],
            flags: 0,
            attachment: false,
            child: false,
            parent: None,
            properties: named.map(|(name, owner)| Properties {
                object,
                owner,
                group: Uuid::nil(),
                name: name.to_string(),
                description: String::new(),
            }),
        }
    }

    fn names_of(id: Uuid, legacy: &str) -> (Uuid, Names) {
        let names = Names {
            legacy: legacy.to_string(),
            display: legacy.to_string(),
        };
        (id, names)
    }

    /// The names in the listing's sixth field, in order.
    fn listed(answer: &Receiver<Response>) -> Vec<String> {
        match answer.try_recv() {
            Ok(Response::Ok(Some(text))) => text.lines().map(|line| line.split('\t').nth(5).unwrap().to_string()).collect(),
            Ok(Response::Ok(None)) => Vec::new(),
            other => panic!("expected a listing, got {other:?}"),
        }
    }

    impl Rig {
        fn scan_for(&mut self, args: &[&str]) -> Receiver<Response> {
            let args = args.iter().map(|arg| arg.to_string()).collect();
            self.run(Request::Scan(args)).0
        }

        /// The waiting scans are looked at.
        fn look(&mut self) {
            self.commands.scans_due(Some(&mut self.grid), self.now);
        }

        /// The simulator names the object with this local id.
        fn name_object(&mut self, local_id: u32, name: &str, owner: Uuid) {
            let sighting = self.grid.sightings.iter_mut().find(|s| s.local_id == local_id).unwrap();
            sighting.properties = seen(0, 0.0, Some((name, owner))).properties;
        }

        fn named_by_the_grid(&mut self, found: &[(Uuid, Names)], missing: &[Uuid]) {
            self.commands.names_resolved(found, missing, Some(&mut self.grid), self.now);
        }

        /// A bench of Jane's 3 metres away and a lamp of John's 10 metres
        /// away, both named, and both owners known to the name service.
        fn among_objects() -> Rig {
            let mut rig = Rig::new();
            rig.grid.sightings = vec![seen(2, 10.0, Some(("Lamp", john()))), seen(1, 3.0, Some(("Bench", jane())))];
            let answer = rig.scan_for(&[]);
            rig.look();
            assert_eq!(rig.commands.take_name_lookups().len(), 2);
            rig.named_by_the_grid(&[names_of(jane(), "Jane Doe"), names_of(john(), "John Roe")], &[]);
            rig.now += Duration::from_millis(250);
            rig.look();
            assert_eq!(listed(&answer), ["Bench", "Lamp"]);
            rig.calls();
            rig
        }
    }

    #[test]
    fn scan_lists_what_is_around_once_it_is_named() {
        let mut rig = Rig::new();
        rig.grid.sightings = vec![seen(2, 10.0, None), seen(1, 3.0, Some(("Bench", jane())))];
        let answer = rig.scan_for(&[]);
        assert_eq!(rig.calls(), [Call::Reach(None)]);
        assert!(answer.try_recv().is_err(), "it waits for the simulator");

        // The lamp has no name yet, and nobody has named Jane.
        rig.look();
        assert_eq!(rig.calls(), [Call::Properties(vec![2])]);
        assert_eq!(rig.commands.take_name_lookups(), [jane()]);
        assert!(answer.try_recv().is_err());
        assert_eq!(rig.commands.next_deadline(), Some(rig.now + SCAN_POLL));

        // Looked at four times a second, and not in between.
        rig.name_object(2, "Lamp", jane());
        rig.named_by_the_grid(&[names_of(jane(), "Jane Doe")], &[]);
        rig.now += Duration::from_millis(100);
        rig.look();
        assert!(answer.try_recv().is_err());
        rig.now += Duration::from_millis(150);
        rig.look();
        let Ok(Response::Ok(Some(text))) = answer.try_recv() else {
            panic!("no listing");
        };
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        let bench = format!("{}\t3.0\t-\t{}\tJane Doe\tBench\t", Uuid::from_bytes([1; 16]), jane());
        assert_eq!(lines[0], bench);
        assert!(lines[1].ends_with("\tJane Doe\tLamp\t") && lines[1].contains("\t10.0\t"));
        // Nothing waits any more.
        assert_eq!((rig.calls(), rig.commands.next_deadline()), (vec![], None));
        assert_eq!(rig.commands.take_name_lookups(), Vec::<Uuid>::new());
    }

    #[test]
    fn scan_with_nothing_within_the_distance_prints_nothing() {
        let mut rig = Rig::new();
        rig.grid.sightings = vec![seen(1, 10.0, Some(("Bench", jane())))];
        let answer = rig.scan_for(&["5"]);
        assert_eq!(rig.calls(), [Call::Reach(Some(5.0))]);
        rig.look();
        assert_eq!(answer.try_recv(), Ok(Response::Ok(None)));
        // Nothing was asked for the sake of what is out of reach.
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.commands.take_name_lookups(), Vec::<Uuid>::new());
    }

    #[test]
    fn scan_needs_the_avatar_in_a_region() {
        let mut rig = Rig::new();
        let (reply, answer) = mpsc::channel();
        rig.commands.handle(Request::Scan(vec![]), reply, None::<&mut FakeGrid>, rig.now);
        assert_eq!(error(&answer), NOT_CONNECTED);
        rig.grid.offline = true;
        assert_eq!(error(&rig.scan_for(&["96"])), NOT_CONNECTED);
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn scan_with_wrong_arguments_asks_the_simulator_nothing() {
        let mut rig = Rig::new();
        assert!(error(&rig.scan_for(&["-x"])).contains("`-x`"));
        assert!(error(&rig.scan_for(&["-n"])).contains("`-n` takes a text"));
        assert!(error(&rig.scan_for(&["2000"])).contains("from 1 to 1024"));
        assert!(error(&rig.scan_for(&["10", "20"])).contains("one distance"));
        assert!(error(&rig.scan_for(&["-o", "a b c"])).contains("\"a b c\""));
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.grid.reach, 32.0);
    }

    #[test]
    fn scan_waits_for_the_surroundings_to_settle() {
        let mut rig = Rig::among_objects();
        // The object scan has only just started.
        rig.grid.settled_at = Some(rig.now + Duration::from_secs(3));
        let answer = rig.scan_for(&[]);
        for _ in 0..11 {
            rig.look();
            assert!(answer.try_recv().is_err());
            rig.now += SCAN_POLL;
        }
        rig.now += SCAN_POLL;
        rig.look();
        assert_eq!(listed(&answer), ["Bench", "Lamp"]);
    }

    #[test]
    fn scan_gives_up_on_the_simulator_after_thirty_seconds() {
        let mut rig = Rig::among_objects();
        rig.grid.sightings.push(seen(3, 5.0, None));
        let plain = rig.scan_for(&[]);
        let by_name = rig.scan_for(&["-n", "e"]);
        let by_owner = rig.scan_for(&["-o", &jane().to_string()]);
        rig.look();
        rig.now += SCAN_LIMIT - SCAN_POLL;
        rig.look();
        assert!(plain.try_recv().is_err() && by_name.try_recv().is_err() && by_owner.try_recv().is_err());
        rig.now += SCAN_POLL;
        rig.look();
        // What the simulator did not name is listed as unknown, and meets
        // no filter on what it is called or whose it is.
        let Ok(Response::Ok(Some(text))) = plain.try_recv() else {
            panic!("no listing");
        };
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[1], format!("{}\t5.0\t-\t?\t?\t?\t?", Uuid::from_bytes([3; 16])));
        assert_eq!(listed(&by_name), ["Bench"]);
        assert_eq!(listed(&by_owner), ["Bench"]);
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn scan_asks_only_for_what_it_reaches() {
        let mut rig = Rig::new();
        let scripted = Sighting {
            flags: FLAG_SCRIPTED,
            ..seen(3, 4.0, None)
        };
        let hat = Sighting {
            attachment: true,
            ..seen(4, 2.0, None)
        };
        let cushion = Sighting {
            child: true,
            ..seen(5, 3.0, None)
        };
        rig.grid.sightings = vec![seen(1, 3.0, None), seen(2, 50.0, None), scripted, hat, cushion];
        let asked = |rig: &mut Rig, args: &[&str]| -> Vec<u32> {
            let _answer = rig.scan_for(args);
            rig.look();
            rig.commands.fail_scans("done");
            match &rig.calls()[..] {
                [Call::Reach(_), Call::Properties(ids)] => ids.clone(),
                [Call::Reach(_)] => Vec::new(),
                other => panic!("unexpected calls: {other:?}"),
            }
        };
        assert_eq!(asked(&mut rig, &["10"]), [1, 3]);
        assert_eq!(asked(&mut rig, &["100"]), [1, 2, 3]);
        assert_eq!(asked(&mut rig, &["10", "-s"]), [3]);
        assert_eq!(asked(&mut rig, &["10", "-a"]), [1, 3, 4]);
        assert_eq!(asked(&mut rig, &["10", "-c", "-n", "cushion"]), [1, 3, 5]);
        assert_eq!(asked(&mut rig, &["1"]), Vec::<u32>::new());
    }

    /// Around the avatar: a vendor of John's with the child prims `Buy`,
    /// which handles touches, and `Frame`; Jane, 4 metres away, wearing a
    /// hat and a collar that has a ring; John beside her with a watch; and
    /// the bot's own radio with its two parts.
    fn parts(own: Uuid) -> Vec<Sighting> {
        let part = |n: u8, distance: f32, name: &str, owner: Uuid, parent: Uuid, attachment: bool, child: bool| Sighting {
            parent: Some(parent),
            attachment,
            child,
            ..seen(n, distance, Some((name, owner)))
        };
        vec![
            seen(10, 3.0, Some(("Vendor", john()))),
            Sighting {
                flags: FLAG_SCRIPTED | FLAG_TOUCH,
                ..part(11, 3.0, "Buy", john(), object_id(10), false, true)
            },
            part(12, 3.0, "Frame", john(), object_id(10), false, true),
            part(20, 4.0, "Hat", jane(), jane(), true, false),
            part(21, 4.0, "Collar", jane(), jane(), true, false),
            part(22, 4.0, "Ring", jane(), object_id(21), true, true),
            part(30, 4.5, "Watch", john(), john(), true, false),
            part(40, 0.0, "Radio", own, own, true, false),
            part(41, 0.0, "Volume up", own, object_id(40), true, true),
            part(42, 0.0, "Case", own, object_id(40), true, true),
            seen(50, 5.0, Some(("Lamp", jane()))),
        ]
    }

    impl Rig {
        /// Among `parts()`, with Jane and John in the region and every
        /// owner named.
        fn among_parts() -> Rig {
            let mut rig = Rig::new();
            rig.grid.sightings = parts(rig.grid.own);
            let here = |id: Uuid, east: f32| Seen {
                id,
                position: [100.0 + east, 100.0],
                height: Some(25.0),
                hidden: false,
            };
            rig.grid.avatars = vec![here(jane(), 4.0), here(john(), 4.5)];
            rig.grid.things = vec![(object_id(10), Thing::unknown(object_id(10)))];
            rig.grid.things[0].1.placement = Placement::InWorld;
            let own = rig.grid.own;
            let answer = rig.scan_for(&["-a", "-c"]);
            rig.look();
            rig.commands.take_name_lookups();
            rig.named_by_the_grid(
                &[names_of(jane(), "Jane Doe"), names_of(john(), "John Roe"), names_of(own, "Sit Bot")],
                &[],
            );
            rig.now += Duration::from_millis(250);
            rig.look();
            assert_eq!(listed(&answer).len(), 11);
            rig.calls();
            rig
        }

        /// The names `scan` lists for these arguments.
        fn listing_of(&mut self, args: &[&str]) -> Vec<String> {
            let answer = self.scan_for(args);
            self.look();
            listed(&answer)
        }
    }

    #[test]
    fn scan_of_lists_what_is_directly_under_one_thing() {
        let mut rig = Rig::among_parts();
        let (vendor, collar, own) = (object_id(10).to_string(), object_id(21).to_string(), rig.grid.own.to_string());
        // The child prims of a linkset, and not its root.
        assert_eq!(rig.listing_of(&["--of", &vendor]), ["Buy", "Frame"]);
        // What one avatar wears: the roots, not their parts, and nothing
        // of the avatar beside her.
        assert_eq!(rig.listing_of(&["--of", &jane().to_string()]), ["Hat", "Collar"]);
        // The parts of an attachment.
        assert_eq!(rig.listing_of(&["--of", &collar]), ["Ring"]);
        // The bot's own avatar.
        assert_eq!(rig.listing_of(&["--of", &own]), ["Radio"]);
        // A single prim, a child prim, and a UUID of nothing here.
        for nothing in [object_id(50), object_id(11), object_id(0x99)] {
            assert_eq!(rig.listing_of(&["--of", &nothing.to_string()]), Vec::<String>::new());
        }
        // With another filter, and with `-a` and `-c`, which change nothing.
        assert_eq!(rig.listing_of(&["-t", "--of", &vendor]), ["Buy"]);
        assert_eq!(rig.listing_of(&["-a", "-c", "--of", &vendor]), ["Buy", "Frame"]);
        // Beyond the distance nothing; within it, the parts.
        assert_eq!(rig.listing_of(&["2", "--of", &vendor]), Vec::<String>::new());
        assert_eq!(rig.listing_of(&["5", "--of", &vendor]), ["Buy", "Frame"]);
        // The flags say what each is.
        let answer = rig.scan_for(&["--of", &collar]);
        rig.look();
        assert_eq!(lines(&answer)[0][2], "attachment,child");
        let answer = rig.scan_for(&["--position", "--of", &vendor]);
        rig.look();
        let fields = lines(&answer);
        assert_eq!((fields[0].len(), fields[0][3].as_str()), (8, "scripted,touch,child"));
    }

    #[test]
    fn scan_of_asks_for_the_properties_of_what_it_lists_only() {
        let mut rig = Rig::new();
        rig.grid.sightings = parts(rig.grid.own)
            .into_iter()
            .map(|s| Sighting { properties: None, ..s })
            .collect();
        let vendor = object_id(10).to_string();
        let asked = |rig: &mut Rig, args: &[&str]| -> Vec<u32> {
            let _answer = rig.scan_for(args);
            rig.look();
            rig.commands.fail_scans("done");
            match &rig.calls()[..] {
                [Call::Reach(_), Call::Properties(ids)] => ids.clone(),
                [Call::Reach(_)] => Vec::new(),
                other => panic!("unexpected calls: {other:?}"),
            }
        };
        assert_eq!(asked(&mut rig, &["--of", &vendor]), [11, 12]);
        assert_eq!(asked(&mut rig, &["-t", "--of", &vendor]), [11]);
        assert_eq!(asked(&mut rig, &["--of", &object_id(0x99).to_string()]), Vec::<u32>::new());
    }

    #[test]
    fn scan_of_takes_the_inventory_item_of_an_attachment() {
        let mut rig = Rig::among_parts();
        let (item, loose) = (Uuid::from_bytes([0x64; 16]), Uuid::from_bytes([0x65; 16]));
        rig.grid.worn = vec![(object_id(40), item), (object_id(41), item), (object_id(42), item)];
        let answer = rig.scan_for(&["--of", &item.to_string()]);
        rig.look();
        let fields = lines(&answer);
        let named: Vec<&str> = fields.iter().map(|line| line[5].as_str()).collect();
        assert_eq!(named, ["Volume up", "Case"]);
        assert!(
            fields.iter().all(|line| line[1] == "0.0" && line[2].ends_with("attachment,child")),
            "{fields:?}"
        );
        // An item that is not attached is a UUID of nothing here.
        assert_eq!(rig.listing_of(&["--of", &loose.to_string()]), Vec::<String>::new());
        // An object of that UUID is the object, whatever is attached.
        rig.grid.worn.push((object_id(40), object_id(10)));
        assert_eq!(rig.listing_of(&["--of", &object_id(10).to_string()]), ["Buy", "Frame"]);
    }

    #[test]
    fn scan_of_a_hidden_avatar_is_refused() {
        let mut rig = Rig::among_parts();
        rig.hold(&["shownames", &format!("shownames:{}", jane())]);
        // John is hidden: what he wears would tell where he is.
        let reason = held_back(&rig.scan_for(&["--of", &john().to_string()]), "shownames");
        assert!(reason.contains("Collar"), "{reason}");
        assert_eq!(rig.calls(), [], "the simulator is asked nothing");
        // Jane is an exception: hers are listed, as hers.
        let answer = rig.scan_for(&["--of", &jane().to_string()]);
        rig.look();
        let fields = lines(&answer);
        assert_eq!(fields.len(), 2);
        assert_eq!(fields[0][3..6], [jane().to_string(), "Jane Doe".into(), "Hat".into()]);
        // An object's parts are listed, apart from the owner; and what
        // the bot's own avatar wears as its own.
        let answer = rig.scan_for(&["--of", &object_id(10).to_string()]);
        rig.look();
        assert_eq!(lines(&answer)[0][3..6], ["?".to_string(), "?".into(), "Buy".into()]);
        let own = rig.grid.own;
        let answer = rig.scan_for(&["--of", &own.to_string()]);
        rig.look();
        assert_eq!(lines(&answer)[0][3..6], [own.to_string(), "Sit Bot".into(), "Radio".into()]);
        // Name tags hide as names do.
        let mut rig = Rig::among_parts();
        rig.hold(&["shownametags"]);
        held_back(&rig.scan_for(&["--of", &jane().to_string()]), "shownametags");
        // Without RLV everyone's are listed.
        rig.grid.rlv_off = true;
        assert_eq!(rig.listing_of(&["--of", &jane().to_string()]), ["Hat", "Collar"]);
    }

    #[test]
    fn a_second_scan_of_the_same_objects_asks_nothing() {
        let mut rig = Rig::among_objects();
        let answer = rig.scan_for(&["20"]);
        rig.look();
        assert_eq!(listed(&answer), ["Bench", "Lamp"]);
        assert_eq!(rig.calls(), [Call::Reach(Some(20.0))]);
        assert_eq!(rig.commands.take_name_lookups(), Vec::<Uuid>::new());
    }

    #[test]
    fn scan_asks_for_the_names_of_the_owners_it_lists() {
        let mut rig = Rig::new();
        rig.grid.sightings = vec![
            seen(1, 3.0, Some(("Bench", jane()))),
            seen(2, 4.0, Some(("Table", jane()))),
            seen(3, 10.0, Some(("Lamp", john()))),
        ];
        // Only the lamp is listed: Jane's name is not needed.
        let answer = rig.scan_for(&["-n", "lamp"]);
        rig.look();
        assert_eq!(rig.commands.take_name_lookups(), [john()]);
        // The name service does not know John.
        rig.named_by_the_grid(&[], &[john()]);
        rig.now += SCAN_POLL;
        rig.look();
        let Ok(Response::Ok(Some(text))) = answer.try_recv() else {
            panic!("no listing");
        };
        assert!(text.ends_with(&format!("\t{}\t?\tLamp\t", john())), "{text}");

        // Each owner once, and John again: he may have a name by now.
        let answer = rig.scan_for(&[]);
        rig.look();
        let mut wanted = rig.commands.take_name_lookups();
        wanted.sort();
        assert_eq!(wanted, [jane(), john()]);
        rig.named_by_the_grid(&[names_of(jane(), "Jane Doe"), names_of(john(), "John Roe")], &[]);
        rig.now += SCAN_POLL;
        rig.look();
        assert_eq!(listed(&answer), ["Bench", "Table", "Lamp"]);
    }

    #[test]
    fn scan_by_an_owners_name_waits_for_the_names() {
        let mut rig = Rig::new();
        rig.grid.sightings = vec![seen(1, 3.0, Some(("Bench", jane()))), seen(2, 10.0, Some(("Lamp", john())))];
        let janes = rig.scan_for(&["-o", "jane doe"]);
        let nobodys = rig.scan_for(&["-o", "Nobody Here"]);
        rig.look();
        // Two scans, one lookup of each owner.
        let mut wanted = rig.commands.take_name_lookups();
        wanted.sort();
        assert_eq!(wanted, [jane(), john()]);
        assert!(janes.try_recv().is_err() && nobodys.try_recv().is_err());
        rig.named_by_the_grid(&[names_of(jane(), "Jane Doe"), names_of(john(), "John Roe")], &[]);
        rig.now += SCAN_POLL;
        rig.look();
        assert_eq!(listed(&janes), ["Bench"]);
        assert_eq!(nobodys.try_recv(), Ok(Response::Ok(None)));
    }

    #[test]
    fn a_waiting_scan_fails_when_the_avatar_leaves() {
        let mut rig = Rig::new();
        rig.grid.sightings = vec![seen(1, 3.0, None)];
        let answer = rig.scan_for(&["96"]);
        rig.look();
        rig.commands.simulator_changed();
        assert_eq!(error(&answer), "the avatar left the region");
        assert_eq!(rig.commands.next_deadline(), None);

        let answer = rig.scan_for(&[]);
        rig.commands.session_lost();
        assert_eq!(error(&answer), "the session was lost");
        // Nothing is left to look at, with or without a session.
        rig.look();
        rig.commands.scans_due(None::<&mut FakeGrid>, rig.now);
        assert!(answer.try_recv().is_err());
    }

    #[test]
    fn scan_leaves_the_avatar_and_the_placement_alone() {
        let mut rig = Rig::among_objects();
        let answer = rig.scan_for(&["96", "-a", "-c"]);
        rig.look();
        assert_eq!(listed(&answer), ["Bench", "Lamp"]);
        assert_eq!(rig.calls(), [Call::Reach(Some(96.0))]);
        assert!(!rig.commands.take_manual());
    }

    // ----------------------------------------------------- scan avatars

    fn ann() -> Uuid {
        Uuid::from_bytes([0x3C; 16])
    }

    /// An avatar at this place in the region; `None` for an unknown height.
    fn avatar(id: Uuid, x: f32, y: f32, z: Option<f32>) -> Seen {
        Seen {
            id,
            position: [x, y],
            height: z,
            hidden: false,
        }
    }

    /// The fields of every line of a listing.
    fn lines(answer: &Receiver<Response>) -> Vec<Vec<String>> {
        match answer.try_recv() {
            Ok(Response::Ok(Some(text))) => text.lines().map(|line| line.split('\t').map(str::to_string).collect()).collect(),
            Ok(Response::Ok(None)) => Vec::new(),
            other => panic!("expected a listing, got {other:?}"),
        }
    }

    impl Rig {
        /// Standing at 100, 100, 25 with Jane 5 metres east, John 15
        /// metres north and Ann 180 metres away, known by the list only.
        fn among_avatars() -> Rig {
            let mut rig = Rig::new();
            rig.grid.position = Some([100.0, 100.0, 25.0]);
            rig.grid.avatars = vec![
                avatar(ann(), 280.0, 100.0, Some(24.0)),
                avatar(jane(), 105.0, 100.0, Some(25.0)),
                avatar(john(), 100.0, 115.0, Some(25.0)),
            ];
            rig
        }

        /// The name service names Jane, John and Ann: as asked, or as
        /// known from an earlier listing.
        fn name_all(&mut self) {
            let named = [
                names_of(jane(), "Jane Doe"),
                names_of(john(), "John Roe"),
                names_of(ann(), "Ann Poe"),
            ];
            self.named_by_the_grid(&named, &[]);
            for (id, names) in named {
                self.commands.owners.insert(id, Some(names));
            }
        }

        fn lookups(&mut self) -> Vec<Uuid> {
            let mut wanted = self.commands.take_name_lookups();
            wanted.sort();
            wanted
        }
    }

    #[test]
    fn scan_avatars_lists_everyone_in_the_region_once_named() {
        let mut rig = Rig::among_avatars();
        let answer = rig.scan_for(&["avatars"]);
        assert!(answer.try_recv().is_err());
        rig.look();
        assert_eq!(rig.lookups(), [jane(), john(), ann()]);
        assert!(answer.try_recv().is_err(), "it waits for the names");
        rig.name_all();
        rig.now += SCAN_POLL;
        rig.look();
        let listed = lines(&answer);
        assert_eq!(
            listed[0],
            [
                jane().to_string(),
                "5.0".into(),
                "105,100,25".into(),
                "Jane Doe".into(),
                "Jane Doe".into()
            ]
        );
        assert_eq!(listed[1][..3], [john().to_string(), "15.0".into(), "100,115,25".into()]);
        assert_eq!(listed[2][..3], [ann().to_string(), "180.0".into(), "280,100,24".into()]);
        assert_eq!(rig.told(), ["control: scan avatars: 3 listed"]);
        // Nothing asked of the simulator, no object scan.
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.grid.reach, 32.0);
        assert_eq!(rig.commands.next_deadline(), None);

        // The second is answered at once and asks nobody.
        let again = rig.scan_for(&["avatars", "shout"]);
        rig.look();
        assert_eq!(lines(&again).len(), 2);
        assert_eq!(rig.lookups(), Vec::<Uuid>::new());
        assert_eq!(rig.told(), ["control: scan avatars shout: 2 listed"]);
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn scan_avatars_names_only_who_it_lists() {
        let mut rig = Rig::among_avatars();
        let answer = rig.scan_for(&["avatars", "chat"]);
        rig.look();
        assert_eq!(rig.lookups(), [jane(), john()]);
        rig.named_by_the_grid(&[names_of(jane(), "Jane Doe"), names_of(john(), "John Roe")], &[]);
        rig.now += SCAN_POLL;
        rig.look();
        let ids: Vec<String> = lines(&answer).into_iter().map(|line| line[0].clone()).collect();
        assert_eq!(ids, [jane().to_string(), john().to_string()]);
        assert_eq!(rig.told(), ["control: scan avatars chat: 2 listed"]);
        // Alone, or nobody within the distance: nothing.
        let nobody = rig.scan_for(&["avatars", "1"]);
        rig.look();
        assert_eq!(nobody.try_recv(), Ok(Response::Ok(None)));
        // No command, no lookups.
        rig.look();
        assert_eq!(rig.lookups(), Vec::<Uuid>::new());
    }

    #[test]
    fn scan_avatars_leaves_out_unknown_distances_when_given_one() {
        let mut rig = Rig::among_avatars();
        rig.grid.avatars.push(avatar(object_id(7), 128.0, 64.0, None));
        rig.name_all();
        let everyone = rig.scan_for(&["avatars"]);
        let within = rig.scan_for(&["avatars", "1024"]);
        rig.look();
        rig.named_by_the_grid(&[], &[object_id(7)]);
        rig.now += SCAN_POLL;
        rig.look();
        let listed = lines(&everyone);
        assert_eq!(listed.len(), 4);
        assert_eq!(
            listed[3],
            [object_id(7).to_string(), "?".into(), "128,64,?".into(), "?".into(), "?".into()]
        );
        assert_eq!(lines(&within).len(), 3);
    }

    fn object_id(n: u8) -> Uuid {
        Uuid::from_bytes([n; 16])
    }

    #[test]
    fn scan_avatars_waits_for_the_simulators_list() {
        let mut rig = Rig::among_avatars();
        rig.name_all();
        rig.grid.avatars_known = false;
        let answer = rig.scan_for(&["avatars"]);
        rig.look();
        assert!(answer.try_recv().is_err());
        rig.grid.avatars_known = true;
        rig.now += SCAN_POLL;
        rig.look();
        assert_eq!(lines(&answer).len(), 3);

        // A list that does not come: what was described, at the deadline.
        rig.grid.avatars_known = false;
        rig.grid.avatars.truncate(2);
        let answer = rig.scan_for(&["avatars"]);
        rig.told();
        rig.now += LOOKUP_LIMIT - SCAN_POLL;
        rig.look();
        assert!(answer.try_recv().is_err());
        rig.now += SCAN_POLL;
        rig.look();
        assert_eq!(lines(&answer).len(), 2);
        assert_eq!(
            rig.told(),
            ["control: scan avatars: 2 listed; the simulator did not list the region's avatars in 10 s"]
        );
    }

    #[test]
    fn scan_avatars_lists_without_names_the_service_does_not_give() {
        let mut rig = Rig::among_avatars();
        rig.grid.avatars.truncate(2);
        let answer = rig.scan_for(&["avatars"]);
        rig.look();
        assert_eq!(rig.lookups().len(), 2);
        rig.now += LOOKUP_LIMIT;
        rig.look();
        let listed = lines(&answer);
        assert_eq!(listed.len(), 2);
        assert!(listed.iter().all(|line| line[3] == "?" && line[4] == "?"));
        assert_eq!(rig.told(), ["control: scan avatars: 2 listed; 2 without a name after 10 s"]);
    }

    #[test]
    fn scan_avatars_needs_the_avatar_in_a_region() {
        let mut rig = Rig::among_avatars();
        let (reply, answer) = mpsc::channel();
        rig.commands
            .handle(Request::Scan(vec!["avatars".into()]), reply, None::<&mut FakeGrid>, rig.now);
        assert_eq!(error(&answer), NOT_CONNECTED);
        rig.grid.offline = true;
        assert_eq!(error(&rig.scan_for(&["avatars"])), NOT_CONNECTED);
        rig.grid.offline = false;

        let answer = rig.scan_for(&["avatars"]);
        rig.look();
        rig.commands.simulator_changed();
        assert_eq!(error(&answer), "the avatar left the region");
        let answer = rig.scan_for(&["avatars"]);
        rig.commands.session_lost();
        assert_eq!(error(&answer), "the session was lost");
        assert_eq!(rig.commands.next_deadline(), None);
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn scan_avatars_refuses_what_is_no_distance() {
        let mut rig = Rig::among_avatars();
        assert!(error(&rig.scan_for(&["avatars", "-n", "jane"])).contains("`-n`"));
        for given in ["0", "2000", "near"] {
            let reason = error(&rig.scan_for(&["avatars", given]));
            assert!(reason.contains("from 1 to 1024 or `shout`, `chat` or `whisper`"), "{reason}");
        }
        assert!(rig.scan_for(&["avatars", "chat", "30"]).try_recv().is_ok());
        assert_eq!(rig.commands.next_deadline(), None);
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn the_word_objects_scans_objects() {
        let mut rig = Rig::among_objects();
        let plain = rig.scan_for(&["20"]);
        let worded = rig.scan_for(&["objects", "20"]);
        let chat = rig.scan_for(&["objects", "chat"]);
        rig.look();
        assert_eq!(listed(&plain), ["Bench", "Lamp"]);
        assert_eq!(listed(&worded), ["Bench", "Lamp"]);
        assert_eq!(listed(&chat), ["Bench", "Lamp"]);
        assert_eq!(
            rig.calls(),
            [Call::Reach(Some(20.0)), Call::Reach(Some(20.0)), Call::Reach(Some(20.0))]
        );
        assert!(error(&rig.scan_for(&["20", "objects"])).contains("one distance"));
        let whisper = rig.scan_for(&["whisper"]);
        let five = rig.scan_for(&["5"]);
        rig.look();
        // The lamp is 10 m away: within a whisper.
        assert_eq!(listed(&whisper), ["Bench", "Lamp"]);
        assert_eq!(listed(&five), ["Bench"]);
    }

    // --------------------------------------- scan avatars under restrictions

    #[test]
    fn scan_avatars_hides_who_restrictions_hide() {
        let mut rig = Rig::among_avatars();
        rig.hold(&["shownames"]);
        let answer = rig.scan_for(&["avatars", "chat"]);
        rig.look();
        // Nobody is asked about, and the lines keep their place.
        assert_eq!(rig.lookups(), Vec::<Uuid>::new());
        assert_eq!(
            lines(&answer),
            [vec!["?", "5.0", "105,100,25", "?", "?"], vec!["?", "15.0", "100,115,25", "?", "?"]]
        );
        // An exception shows Jane.
        rig.hold(&[&format!("shownames:{}", jane())]);
        rig.name_all();
        let answer = rig.scan_for(&["avatars", "chat"]);
        rig.look();
        let listed = lines(&answer);
        assert_eq!(
            listed[0][..4],
            [jane().to_string(), "5.0".into(), "105,100,25".into(), "Jane Doe".into()]
        );
        assert_eq!(listed[1][0], "?");
        // The name tags restriction has its own exceptions.
        rig.hold(&["shownametags"]);
        let answer = rig.scan_for(&["avatars", "chat"]);
        rig.look();
        assert!(lines(&answer).iter().all(|line| line[0] == "?"));
        // RLV off: all of them.
        rig.grid.rlv_off = true;
        let answer = rig.scan_for(&["avatars"]);
        rig.look();
        assert!(lines(&answer).iter().all(|line| line[0] != "?" && line[3] != "?"));
    }

    #[test]
    fn scan_avatars_under_the_minimap_restriction() {
        let mut rig = Rig::among_avatars();
        rig.name_all();
        rig.hold(&["showminimap"]);
        let answer = rig.scan_for(&["avatars", "chat"]);
        rig.look();
        let listed = lines(&answer);
        assert_eq!(
            listed[0],
            [jane().to_string(), "5.0".into(), "?".into(), "Jane Doe".into(), "Jane Doe".into()]
        );
        assert_eq!(listed.len(), 2);
        rig.hold(&["shownames"]);
        let answer = rig.scan_for(&["avatars", "whisper"]);
        rig.look();
        assert_eq!(lines(&answer), [vec!["?", "5.0", "?", "?", "?"]]);
    }

    #[test]
    fn scan_avatars_is_refused_under_the_nearby_restriction() {
        let mut rig = Rig::among_avatars();
        rig.hold(&["shownearby"]);
        let reason = held_back(&rig.scan_for(&["avatars", "chat"]), "shownearby");
        assert!(reason.contains("Collar"), "{reason}");
        assert_eq!(rig.commands.next_deadline(), None);
        // Objects are still scanned, with their owners.
        let mut rig = Rig::among_objects();
        rig.hold(&["shownearby"]);
        let answer = rig.scan_for(&[]);
        rig.look();
        assert_eq!(listed(&answer), ["Bench", "Lamp"]);
    }

    #[test]
    fn scan_avatars_ignores_restrictions_that_are_not_about_avatars() {
        let mut rig = Rig::among_avatars();
        rig.name_all();
        rig.hold(&["camdrawmax:10", "showloc", "sendim"]);
        let answer = rig.scan_for(&["avatars", "shout"]);
        rig.look();
        let listed = lines(&answer);
        assert_eq!(listed.len(), 2);
        assert!(listed.iter().all(|line| line[0] != "?" && line[2] != "?"));
    }

    #[test]
    fn an_exempt_scan_avatars_is_held_to_nothing_while_it_waits() {
        let mut rig = Rig::among_avatars();
        rig.hold(&["shownearby", "shownames", "showminimap"]);
        let (reply, answer) = mpsc::channel();
        let request = Request::Scan(vec!["avatars".into(), "chat".into()]);
        rig.commands
            .handle_from(Origin::Exempt, request, reply, Some(&mut rig.grid), rig.now);
        rig.look();
        assert_eq!(rig.lookups(), [jane(), john()]);
        rig.name_all();
        rig.now += SCAN_POLL;
        rig.look();
        let listed = lines(&answer);
        assert_eq!(
            listed[0],
            [
                jane().to_string(),
                "5.0".into(),
                "105,100,25".into(),
                "Jane Doe".into(),
                "Jane Doe".into()
            ]
        );
    }

    // --------------------------------------- scan objects under restrictions

    #[test]
    fn scan_hides_owners_restrictions_hide() {
        let mut rig = Rig::among_objects();
        rig.hold(&["shownames"]);
        let answer = rig.scan_for(&[]);
        rig.look();
        let fields = lines(&answer);
        assert_eq!(
            fields[0],
            [
                object_id(1).to_string(),
                "3.0".into(),
                "-".into(),
                "?".into(),
                "?".into(),
                "Bench".into(),
                String::new()
            ]
        );
        assert_eq!(fields[1][3..6], ["?".to_string(), "?".into(), "Lamp".into()]);
        // An exception shows Jane's.
        rig.hold(&[&format!("shownames:{}", jane())]);
        let answer = rig.scan_for(&[]);
        rig.look();
        let fields = lines(&answer);
        assert_eq!(fields[0][3..5], [jane().to_string(), "Jane Doe".into()]);
        assert_eq!(fields[1][3..5], ["?".to_string(), "?".into()]);
        // Other filters work as without the restriction.
        let answer = rig.scan_for(&["20", "-n", "bench"]);
        rig.look();
        assert_eq!(listed(&answer), ["Bench"]);
    }

    #[test]
    fn scan_names_no_hidden_owner() {
        let mut rig = Rig::new();
        rig.grid.sightings = vec![seen(1, 3.0, Some(("Bench", jane()))), seen(2, 4.0, Some(("Radio", rig.grid.own)))];
        let sign = Sighting {
            properties: Some(Properties {
                object: object_id(3),
                owner: Uuid::nil(),
                group: object_id(0x6C),
                name: "Sign".to_string(),
                description: String::new(),
            }),
            ..seen(3, 5.0, None)
        };
        rig.grid.sightings.push(sign);
        rig.hold(&["shownametags"]);
        let answer = rig.scan_for(&[]);
        rig.look();
        // Only the bot's own avatar is asked about.
        assert_eq!(rig.lookups(), [rig.grid.own]);
        rig.named_by_the_grid(&[names_of(rig.grid.own, "Sit Bot")], &[]);
        rig.now += SCAN_POLL;
        rig.look();
        let listed = lines(&answer);
        assert_eq!(listed[0][3..6], ["?".to_string(), "?".into(), "Bench".into()]);
        assert_eq!(listed[1][3..6], [rig.grid.own.to_string(), "Sit Bot".into(), "Radio".into()]);
        assert_eq!(listed[2][3..6], [object_id(0x6C).to_string(), "(group)".into(), "Sign".into()]);
    }

    #[test]
    fn scan_by_owner_is_refused_while_names_are_hidden() {
        let mut rig = Rig::among_objects();
        rig.hold(&["shownames", &format!("shownames:{}", jane())]);
        let reason = held_back(&rig.scan_for(&["-o", "Jane Doe"]), "shownames");
        assert!(reason.contains("Collar"), "{reason}");
        held_back(&rig.scan_for(&["-o", &jane().to_string()]), "shownames");
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn scan_reaches_no_further_than_the_avatar_sees() {
        let mut rig = Rig::new();
        rig.grid.sightings = vec![
            seen(1, 3.0, Some(("Bench", jane()))),
            seen(2, 20.0, Some(("Lamp", jane()))),
            seen(3, 45.0, Some(("Tower", jane()))),
        ];
        rig.named_by_the_grid(&[], &[]);
        rig.commands.owners.insert(jane(), Some(names_of(jane(), "Jane Doe").1));
        rig.hold(&["camdrawmax:10"]);
        let answer = rig.scan_for(&[]);
        rig.look();
        assert_eq!(listed(&answer), ["Bench"]);
        assert_eq!(rig.calls(), [Call::Reach(None)]);
        assert_eq!(rig.told(), ["control: scan: 1 listed within 10 m, cut to 10 m by camdrawmax"]);
        // Further than the limit: no wider than it.
        let answer = rig.scan_for(&["96"]);
        rig.look();
        assert_eq!(listed(&answer), ["Bench"]);
        assert_eq!(rig.calls(), [Call::Reach(Some(10.0))]);
        assert_eq!(rig.grid.reach, 32.0);
        assert_eq!(rig.told(), ["control: scan 96: 1 listed within 10 m, cut to 10 m by camdrawmax"]);
        // Within the limit: as asked.
        let answer = rig.scan_for(&["5"]);
        rig.look();
        assert_eq!(listed(&answer), ["Bench"]);
        assert_eq!(rig.told(), ["control: scan 5: 1 listed within 5 m"]);
        rig.calls();
        // A limit beyond the object scan widens it as far.
        rig.lift_all();
        rig.hold(&["camdrawmax:50"]);
        let answer = rig.scan_for(&["96"]);
        rig.look();
        assert_eq!(listed(&answer), ["Bench", "Lamp", "Tower"]);
        assert_eq!(rig.calls(), [Call::Reach(Some(50.0))]);
        assert_eq!(rig.grid.reach, 50.0);
        // Thin fog: no limit.
        rig.hold(&["camdrawalphamax:0.5"]);
        let answer = rig.scan_for(&["20"]);
        rig.look();
        assert_eq!(listed(&answer), ["Bench", "Lamp"]);
        rig.told();
        // Avatars are not cut.
        let mut rig = Rig::among_avatars();
        rig.name_all();
        rig.hold(&["camdrawmax:10"]);
        let answer = rig.scan_for(&["avatars", "shout"]);
        rig.look();
        assert_eq!(lines(&answer).len(), 2);
    }

    #[test]
    fn scan_under_a_tiny_vision_limit_lists_what_the_avatar_wears() {
        let mut rig = Rig::new();
        let radio = Sighting {
            attachment: true,
            ..seen(4, 0.0, Some(("Radio", rig.grid.own)))
        };
        rig.grid.sightings = vec![radio, seen(1, 3.0, Some(("Bench", jane())))];
        rig.commands.owners.insert(rig.grid.own, Some(names_of(rig.grid.own, "Sit Bot").1));
        rig.hold(&["camdrawmax:0.5"]);
        let answer = rig.scan_for(&["-a"]);
        rig.look();
        let listed = lines(&answer);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0][1..3], ["0.0".to_string(), "attachment".into()]);
    }

    // ------------------------------------------------------------ friends

    use crate::friends::SEE_ONLINE;

    impl Rig {
        fn friends_of(list: &[(Uuid, i32)], online: &[Uuid]) -> Rig {
            let mut rig = Rig::new();
            rig.grid.friends = Friends::new(list);
            rig.grid.friends.online(online);
            rig
        }

        fn friends(&mut self) -> Receiver<Response> {
            self.run(Request::Friends).0
        }
    }

    #[test]
    fn friends_lists_the_friends_once_named() {
        let mut rig = Rig::friends_of(&[(jane(), SEE_ONLINE), (john(), SEE_ONLINE), (ann(), 0)], &[john()]);
        let answer = rig.friends();
        assert!(answer.try_recv().is_err());
        rig.look();
        assert_eq!(rig.lookups(), [jane(), john(), ann()]);
        rig.name_all();
        rig.now += SCAN_POLL;
        rig.look();
        let listed = lines(&answer);
        let statuses: Vec<(&str, &str)> = listed.iter().map(|line| (line[1].as_str(), line[2].as_str())).collect();
        assert_eq!(statuses, [("online", "John Roe"), ("offline", "Jane Doe"), ("?", "Ann Poe")]);
        assert_eq!(rig.told(), ["control: friends: 3 listed, 1 online"]);
        assert_eq!(rig.calls(), []);
        // The second asks nobody and is answered at once.
        let again = rig.friends();
        rig.look();
        assert_eq!(lines(&again).len(), 3);
        assert_eq!(rig.lookups(), Vec::<Uuid>::new());
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn friends_without_friends_prints_nothing() {
        let mut rig = Rig::new();
        let answer = rig.friends();
        rig.look();
        assert_eq!(answer.try_recv(), Ok(Response::Ok(None)));
        assert_eq!(rig.told(), ["control: friends: 0 listed, 0 online"]);
    }

    #[test]
    fn friends_lists_many_and_waits_ten_seconds_at_most() {
        let ids: Vec<(Uuid, i32)> = (0..120u128).map(|n| (Uuid::from_u128(n + 1000), SEE_ONLINE)).collect();
        let mut rig = Rig::friends_of(&ids, &[]);
        let answer = rig.friends();
        rig.look();
        assert_eq!(rig.lookups().len(), 120);
        rig.now += LOOKUP_LIMIT - SCAN_POLL;
        rig.look();
        assert!(answer.try_recv().is_err());
        rig.now += SCAN_POLL;
        rig.look();
        let listed = lines(&answer);
        assert_eq!(listed.len(), 120);
        assert!(listed.iter().all(|line| line[2] == "?" && line[3] == "?"));
        assert_eq!(
            rig.told(),
            ["control: friends: 120 listed, 0 online; 120 without a name after 10 s"]
        );
    }

    #[test]
    fn friends_needs_the_avatar_in_a_region() {
        let mut rig = Rig::friends_of(&[(jane(), SEE_ONLINE)], &[]);
        let (reply, answer) = mpsc::channel();
        rig.commands.handle(Request::Friends, reply, None::<&mut FakeGrid>, rig.now);
        assert_eq!(error(&answer), NOT_CONNECTED);
        rig.grid.offline = true;
        assert_eq!(error(&rig.friends()), NOT_CONNECTED);
        assert_eq!(rig.commands.next_deadline(), None);
        assert_eq!(rig.commands.take_name_lookups(), Vec::<Uuid>::new());
        // One that waits fails with the session, not with a teleport.
        rig.grid.offline = false;
        let answer = rig.friends();
        rig.look();
        rig.commands.simulator_changed();
        assert!(answer.try_recv().is_err());
        rig.commands.session_lost();
        assert_eq!(error(&answer), "the session was lost");
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn friends_and_profile_are_held_to_no_restriction() {
        let mut rig = Rig::friends_of(&[(jane(), SEE_ONLINE)], &[jane()]);
        rig.hold(&["shownames", "shownearby", "showminimap", "shownametags"]);
        rig.name_all();
        let answer = rig.friends();
        rig.look();
        assert_eq!(
            lines(&answer)[0],
            [jane().to_string(), "online".into(), "Jane Doe".into(), "Jane Doe".into()]
        );
        let answer = rig.profile(&jane().to_string());
        rig.commands.profile_received(janes_profile(true));
        rig.look();
        assert!(text(&answer).contains("\nname: Jane Doe\n"));
    }

    // ------------------------------------------------------------ profile

    fn janes_profile(online: bool) -> Profile {
        with_id(
            Profile {
                online,
                ..crate::profile::testing::full()
            },
            jane(),
        )
    }

    fn with_id(profile: Profile, id: Uuid) -> Profile {
        Profile { id, ..profile }
    }

    fn text(answer: &Receiver<Response>) -> String {
        match answer.try_recv() {
            Ok(Response::Ok(Some(text))) => text,
            other => panic!("expected a text, got {other:?}"),
        }
    }

    impl Rig {
        fn profile(&mut self, avatar: &str) -> Receiver<Response> {
            self.run(Request::Profile(avatar.to_string())).0
        }
    }

    #[test]
    fn profile_by_name_resolves_the_name_first() {
        let mut rig = Rig::friends_of(&[(jane(), SEE_ONLINE)], &[jane()]);
        let answer = rig.profile("Jane Doe");
        let query = rig.lookup("jane doe");
        rig.found(query, &jane_found());
        assert_eq!(rig.calls(), [Call::Profile(jane())]);
        rig.look();
        assert_eq!(rig.lookups(), [jane()]);
        rig.commands.profile_received(janes_profile(true));
        rig.look();
        assert!(answer.try_recv().is_err(), "it waits for the names");
        rig.named_by_the_grid(
            &[(
                jane(),
                Names {
                    legacy: "Jane Doe".into(),
                    display: "JD".into(),
                },
            )],
            &[],
        );
        rig.now += SCAN_POLL;
        rig.look();
        let answered = text(&answer);
        assert_eq!(
            answered.lines().collect::<Vec<_>>()[..5],
            [
                format!("id: {}", jane()).as_str(),
                "name: Jane Doe",
                "display name: JD",
                "online: yes",
                "friend: yes"
            ]
        );
        assert!(answered.contains("\nborn: 2010-03-14\n"));
        assert_eq!(rig.told(), [format!("control: profile of Jane Doe <{}>", jane())]);
        assert_eq!(rig.commands.next_deadline(), None);
        // Asked again every time; the resolved name is kept.
        let again = rig.profile("jane.doe");
        assert_eq!(rig.calls(), [Call::Profile(jane())]);
        rig.commands.profile_received(janes_profile(false));
        rig.look();
        assert!(text(&again).contains("\nonline: no\n"));
    }

    #[test]
    fn profile_by_uuid_searches_for_no_name() {
        let mut rig = Rig::new();
        let answer = rig.profile(&jane().to_string());
        assert_eq!(rig.calls(), [Call::Profile(jane())]);
        rig.commands.profile_received(janes_profile(false));
        rig.name_all();
        rig.look();
        let text = text(&answer);
        assert!(text.contains("\nonline: unknown\nfriend: no\n"), "{text}");
        assert_eq!(rig.told(), [format!("control: profile of Jane Doe <{}>", jane())]);
    }

    #[test]
    fn profile_of_nobody_is_refused() {
        let mut rig = Rig::new();
        let answer = rig.profile("Nobody Here");
        let query = rig.lookup("nobody here");
        rig.found(query, &[]);
        assert!(error(&answer).contains("\"Nobody Here\""));
        assert_eq!(rig.calls(), []);
        // The grid does not know the UUID.
        let answer = rig.profile(&jane().to_string());
        rig.calls();
        rig.commands.profile_failed(jane(), &format!("the grid knows no avatar {}", jane()));
        assert!(error(&answer).contains(&jane().to_string()));
        rig.look();
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn profile_waits_ten_seconds_for_the_grid() {
        let mut rig = Rig::new();
        let answer = rig.profile(&jane().to_string());
        rig.now += LOOKUP_LIMIT - SCAN_POLL;
        rig.look();
        assert!(answer.try_recv().is_err());
        rig.now += SCAN_POLL;
        rig.look();
        let reason = error(&answer);
        assert!(
            reason.contains(&jane().to_string()) && reason.contains("did not answer"),
            "{reason}"
        );

        // The profile without the names the service never gives.
        let answer = rig.profile(&jane().to_string());
        rig.commands.profile_received(janes_profile(true));
        rig.look();
        assert!(answer.try_recv().is_err());
        rig.now += LOOKUP_LIMIT;
        rig.look();
        let text = text(&answer);
        assert!(!text.contains("name:"), "{text}");
        assert!(text.starts_with(&format!("id: {}\nonline: yes\nfriend: no\n", jane())), "{text}");
    }

    #[test]
    fn profile_needs_the_avatar_in_a_region() {
        let mut rig = Rig::new();
        let (reply, answer) = mpsc::channel();
        rig.commands
            .handle(Request::Profile("Jane Doe".into()), reply, None::<&mut FakeGrid>, rig.now);
        assert_eq!(error(&answer), NOT_CONNECTED);
        rig.grid.offline = true;
        assert_eq!(error(&rig.profile("Jane Doe")), NOT_CONNECTED);
        assert_eq!(error(&rig.profile(&jane().to_string())), NOT_CONNECTED);
        assert_eq!(rig.calls(), []);
        rig.grid.offline = false;
        let answer = rig.profile(&jane().to_string());
        rig.commands.simulator_changed();
        assert_eq!(error(&answer), "the avatar left the region");
        let answer = rig.profile(&jane().to_string());
        rig.commands.session_lost();
        assert_eq!(error(&answer), "the session was lost");
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn profile_online_status_comes_from_the_grid_and_the_friends() {
        let mut rig = Rig::friends_of(&[(jane(), SEE_ONLINE)], &[]);
        rig.name_all();
        let status = |rig: &mut Rig, id: Uuid, online: bool| -> String {
            let answer = rig.profile(&id.to_string());
            rig.commands.profile_received(with_id(janes_profile(online), id));
            rig.look();
            let text = text(&answer);
            text.lines().find(|line| line.starts_with("online: ")).unwrap().to_string()
        };
        assert_eq!(status(&mut rig, jane(), true), "online: yes");
        assert_eq!(status(&mut rig, jane(), false), "online: no");
        assert_eq!(status(&mut rig, john(), true), "online: yes");
        assert_eq!(status(&mut rig, john(), false), "online: unknown");
        rig.grid.friends.rights_changed(jane(), 0);
        assert_eq!(status(&mut rig, jane(), false), "online: unknown");
    }

    // ------------------------------------- requests of the newer kinds

    fn calling_cards() -> Uuid {
        Uuid::from_bytes([0x71; 16])
    }

    fn trash() -> Uuid {
        Uuid::from_bytes([0x72; 16])
    }

    fn realms() -> Uuid {
        Uuid::from_bytes([0xE1; 16])
    }

    /// Controls, animations, attaching and the teleport: what an
    /// experience asks for.
    const EXPERIENCE: i32 = 0x1034;

    impl Rig {
        fn befriends(&mut self, from: Uuid, name: &str, byte: u8) {
            self.commands.friendship_offered(
                from,
                name,
                transaction(byte),
                "Will you be my friend?",
                Some(&mut self.grid),
                self.now,
            );
        }

        fn asks_to_come(&mut self, from: Uuid, name: &str) {
            self.commands
                .teleport_requested(from, name, "may I come over?", Some(&mut self.grid), self.now);
        }

        /// A script in `object`, which says Jane Doe owns it, asks the
        /// avatar to take part in `experience`.
        fn invites_into(&mut self, object: Uuid, permissions: i32, experience: Uuid) {
            let item = script_of(object);
            let grid = Some(&mut self.grid);
            self.commands.permission_request(
                object,
                item,
                "Game Board",
                "Jane Doe",
                permissions,
                Some(experience),
                grid,
                self.now,
            );
        }

        fn named(&mut self, experience: Uuid, name: Option<&str>) {
            self.commands.experience_named(experience, name, Some(&mut self.grid), self.now);
        }

        fn decline(&mut self, kind: &str, who: Option<&str>) -> Receiver<Response> {
            self.command(Request::Decline {
                kind: kind.to_string(),
                who: who.map(str::to_string),
            })
        }

        fn addfriend(&mut self, to: &str, message: &str) -> Receiver<Response> {
            self.command(Request::AddFriend {
                to: to.to_string(),
                message: message.to_string(),
            })
        }

        /// The inventory worker says where the folder of this type is.
        fn finds(&mut self, folder_type: i32, folder: Uuid) {
            let (id, what) = self.job();
            assert_eq!(what, What::FolderOfType(folder_type));
            self.answer(id, Ok(Outcome::Folder(folder)));
        }

        /// The lines of `perms waiting`, field by field.
        fn waiting_lines(&mut self) -> Vec<Vec<String>> {
            let listing = ok(&self.command(Request::Perms(PermsRequest::Waiting))).unwrap_or_default();
            listing
                .lines()
                .map(|line| line.split('\t').map(russel_protocol::escape::unescape).collect())
                .collect()
        }
    }

    #[test]
    fn a_friendship_offer_waits_and_is_accepted_on_command() {
        let mut rig = Rig::new();
        rig.befriends(ann(), "Ann Poe", 0x41);
        assert_eq!(rig.calls(), []);
        assert!(rig.grid.jobs.is_empty(), "nothing is asked for an offer that waits");
        assert_eq!(
            rig.told(),
            [format!(
                "friendship offer from Ann Poe <{}>: waits; `rslbot ctl accept friend` accepts it",
                ann()
            )]
        );
        assert_eq!(rig.waiting(), [format!("waiting: friend from Ann Poe <{}>", ann())]);
        assert!(!rig.grid.friends.is_friend(ann()));

        // The answer names the folder for calling cards, which is asked for first.
        let answer = rig.accept("friend", Some("Ann Poe"));
        assert!(answer.try_recv().is_err(), "answered when the answer has gone out");
        rig.finds(inventory::ASSET_CALLING_CARD, calling_cards());
        assert_eq!(
            rig.calls(),
            [Call::AnswerFriendship(ann(), transaction(0x41), calling_cards(), true)]
        );
        assert_eq!(ok(&answer), Some(format!("accepted the friendship offer from Ann Poe <{}>", ann())));
        assert!(rig.grid.friends.is_friend(ann()));
        assert_eq!(rig.waiting(), [] as [&str; 0]);
        assert!(!rig.commands.take_manual(), "nothing moved the avatar");
        let told = rig.told();
        assert!(
            told.iter()
                .any(|line| line.contains("control: accept friend:") && line.ends_with("accepted")),
            "{told:?}"
        );
        // Used once.
        assert!(error(&rig.accept("friend", None)).contains("no request of kind `friend` waits"));
    }

    #[test]
    fn a_request_to_be_teleported_waits_and_accepting_it_offers_the_teleport() {
        let mut rig = Rig::new();
        rig.asks_to_come(jane(), "Jane Doe");
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.waiting(), [format!("waiting: tprequest from Jane Doe <{}>", jane())]);
        // Asked twice: the later one waits.
        rig.asks_to_come(jane(), "Jane Doe");
        assert_eq!(rig.waiting().len(), 1);
        let answer = rig.accept("tprequest", Some("Jane Doe"));
        assert_eq!(rig.calls(), [Call::OfferTp(jane(), "Join me in Home".into())]);
        assert_eq!(ok(&answer), Some(format!("offered Jane Doe <{}> a teleport", jane())));
        assert_eq!(rig.waiting(), [] as [&str; 0]);
        assert!(!rig.commands.take_manual(), "the bot's avatar goes nowhere");

        // Another avatar's waits as well.
        rig.asks_to_come(john(), "John Roe");
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.waiting().len(), 1);

        // `sendtp` to who asked answers the request, with its own message.
        let answer = rig.command(Request::SendTp {
            to: john().to_string(),
            message: "come along".into(),
        });
        assert_eq!(rig.calls(), [Call::OfferTp(john(), "come along".into())]);
        assert!(ok(&answer).unwrap().starts_with("offered"));
        assert_eq!(rig.waiting(), [] as [&str; 0]);

        // Declining sends nothing, as a viewer sends nothing.
        rig.asks_to_come(john(), "John Roe");
        let answer = rig.decline("tprequest", None);
        assert_eq!(rig.calls(), []);
        assert_eq!(
            ok(&answer),
            Some(format!("declined the request of John Roe <{}> to be teleported here", john()))
        );
        assert_eq!(rig.waiting(), [] as [&str; 0]);
        assert!(!rig.commands.take_manual());
    }

    #[test]
    fn rlv_comes_before_the_rules_of_requests_to_be_teleported() {
        let mut rig = Rig::new();
        // Dropped under the restriction `tprequest`.
        rig.hold(&["tprequest"]);
        rig.told();
        rig.asks_to_come(jane(), "Jane Doe");
        assert_eq!(rig.calls(), []);
        let told = rig.told();
        assert!(told.len() == 1 && told[0].contains("dropped: tprequest"), "{told:?}");
        assert_eq!(rig.waiting(), [] as [&str; 0]);
        // Answered for `accepttprequest`.
        rig.lift_all();
        rig.hold(&["accepttprequest"]);
        rig.asks_to_come(jane(), "Jane Doe");
        assert_eq!(rig.calls(), [Call::OfferTp(jane(), "Join me in Home".into())]);
        assert_eq!(rig.waiting(), [] as [&str; 0]);
        // A restriction set while a request waits neither drops it nor
        // keeps it from being accepted or declined.
        rig.lift_all();
        rig.asks_to_come(jane(), "Jane Doe");
        rig.asks_to_come(john(), "John Roe");
        rig.hold(&["tprequest"]);
        assert_eq!(rig.waiting().len(), 2);
        ok(&rig.accept("tprequest", Some("Jane Doe")));
        assert_eq!(rig.calls(), [Call::OfferTp(jane(), "Join me in Home".into())]);
        ok(&rig.decline("tprequest", None));
        assert_eq!(rig.waiting(), [] as [&str; 0]);
    }

    #[test]
    fn an_experience_request_is_named_and_waits_with_its_one_kind() {
        let mut rig = Rig::new();
        rig.invites_into(ball(), EXPERIENCE, realms());
        // The simulator is asked who owns the object, the grid what the
        // experience is called; nothing is decided before both are in.
        assert_eq!(rig.calls(), [Call::OwnerOf(ball()), Call::Experience(realms())]);
        assert_eq!(rig.commands.next_deadline(), Some(rig.now + LOOKUP_LIMIT));
        rig.owned(ball(), jane(), Uuid::nil());
        assert_eq!((rig.told().len(), rig.waiting().len()), (0, 0));
        rig.named(realms(), Some("Linden Realms"));
        let told = rig.told();
        assert!(
            told.len() == 1
                && told[0].contains(&format!("to take part in the experience \"Linden Realms\" <{}>", realms()))
                && told[0].contains("waits; `rslbot ctl accept experience` accepts it"),
            "{told:?}"
        );
        assert_eq!(rig.commands.next_deadline(), None);
        // One kind, whatever permissions it brings.
        let listed = rig.waiting_lines();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0][2], "experience");
        assert_eq!(
            (listed[0][9].as_str(), listed[0][10].as_str()),
            (realms().to_string().as_str(), "Linden Realms")
        );
        assert!(error(&rig.accept("anim", None)).contains("no request of kind `anim` waits"));
        assert_eq!(rig.calls(), []);

        // Accepting grants what was asked, as it was asked, and nothing else.
        let answer = rig.accept("experience", None);
        assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), EXPERIENCE)]);
        let said = ok(&answer).unwrap();
        assert!(
            said.contains("allowed the experience \"Linden Realms\"") && said.contains("Game Board") && said.contains("Jane Doe"),
            "{said}"
        );
        assert_eq!(rig.waiting(), [] as [&str; 0]);
        assert!(!rig.commands.take_manual());
    }

    #[test]
    fn an_experience_request_is_decided_by_the_experience_and_without_its_name() {
        let mut rig = Rig::new();
        rig.invites_into(ball(), EXPERIENCE, realms());
        rig.calls();
        // Neither the owner nor the name comes within the limit: it
        // begins to wait with what is known.
        rig.now += LOOKUP_LIMIT;
        rig.decide_late();
        assert_eq!(rig.calls(), []);
        let told = rig.told();
        assert!(
            told.len() == 1 && told[0].contains(&format!("the experience {}", realms())) && told[0].contains(": waits; "),
            "{told:?}"
        );

        // A simulator without the service: it waits once the owner is known,
        // and shown by the experience's UUID.
        let mut rig = Rig::new();
        rig.grid.no_experiences = true;
        rig.invites_into(ball(), EXPERIENCE, realms());
        assert_eq!(rig.calls(), [Call::OwnerOf(ball())]);
        rig.owned(ball(), jane(), Uuid::nil());
        let listed = rig.waiting_lines();
        assert_eq!(
            (listed[0][9].as_str(), listed[0][10].as_str()),
            (realms().to_string().as_str(), "?")
        );
        // The same script asking anew takes its place.
        rig.asks(ball(), CONTROLS);
        rig.owned(ball(), jane(), Uuid::nil());
        assert_eq!(rig.waiting().len(), 1);
        assert!(rig.waiting()[0].starts_with("waiting: controls"));
        rig.invites_into(ball(), EXPERIENCE, realms());
        rig.owned(ball(), jane(), Uuid::nil());
        assert_eq!(rig.waiting().len(), 1);
        assert!(rig.waiting()[0].starts_with("waiting: experience"));
    }

    #[test]
    fn an_experience_that_asks_for_what_a_viewer_warns_of_is_no_experience_request() {
        let mut rig = Rig::new();
        // To take money: refused as the request without an experience is.
        rig.invites_into(ball(), EXPERIENCE | 0x2, realms());
        assert_eq!(rig.calls(), []);
        let told = rig.told();
        assert!(told.len() == 1 && told[0].contains("take money from the avatar"), "{told:?}");
        assert_eq!(rig.waiting(), [] as [&str; 0]);
        assert!(error(&rig.accept("experience", None)).contains("no request"));
        // A grid without experiences names none: the kinds of the permissions, as before.
        rig.janes_asks(ball(), ANIM | CONTROLS);
        assert!(rig.waiting()[0].starts_with("waiting: anim, controls"));
        // And the teleport without an experience is still never granted.
        rig.asks(other_ball(), EXPERIENCE);
        assert!(rig.told().iter().any(|line| line.contains("teleport the avatar")));
        assert_eq!(rig.waiting().len(), 1);
    }

    #[test]
    fn no_restriction_touches_friendship_offers_and_experience_requests() {
        let mut rig = Rig::new();
        // `denypermission` drops a script's request to attach; an
        // experience that may attach is none of its business.
        rig.hold(&["denypermission"]);
        rig.invites_into(ball(), EXPERIENCE, realms());
        rig.owned(ball(), jane(), Uuid::nil());
        rig.named(realms(), None);
        assert_eq!(rig.waiting().len(), 1);
        rig.calls();
        ok(&rig.accept("experience", None));
        assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), EXPERIENCE)]);
        // `acceptpermission` grants attach and controls, and no experience.
        rig.lift_all();
        rig.hold(&["acceptpermission"]);
        rig.invites_into(ball(), EXPERIENCE, realms());
        rig.owned(ball(), jane(), Uuid::nil());
        rig.named(realms(), None);
        assert!(!rig.calls().iter().any(|call| matches!(call, Call::Grant(..))));
        assert_eq!(rig.waiting().len(), 1);
        ok(&rig.decline("experience", None));
        // `recvim` and the like do not keep a friendship offer from being
        // read, decided and answered.
        rig.hold(&["recvim", "sendim", "tplure"]);
        rig.befriends(ann(), "Ann Poe", 0x41);
        assert_eq!(rig.waiting(), [format!("waiting: friend from Ann Poe <{}>", ann())]);
        let answer = rig.accept("friend", None);
        rig.finds(inventory::ASSET_CALLING_CARD, calling_cards());
        assert!(ok(&answer).unwrap().starts_with("accepted"));
    }

    #[test]
    fn decline_tells_the_sender_what_a_viewer_does_and_forgets_the_request() {
        let mut rig = Rig::new();
        // A teleport offer: the offering avatar is told.
        rig.offer(jane(), "Jane Doe", lure(1));
        rig.told();
        let answer = rig.decline("tp", Some("Jane Doe"));
        assert_eq!(rig.calls(), [Call::DeclineTp(jane(), lure(1))]);
        assert_eq!(ok(&answer), Some(format!("declined the teleport offer from Jane Doe <{}>", jane())));
        assert_eq!(rig.waiting(), [] as [&str; 0]);
        assert!(!rig.commands.take_manual(), "the avatar stays where it is");
        let told = rig.told();
        assert!(
            told.len() == 1 && told[0].starts_with("control: decline tp:") && told[0].ends_with("declined"),
            "{told:?}"
        );
        assert!(error(&rig.accept("tp", Some("Jane Doe"))).contains("no teleport offer from Jane Doe"));

        // The latest of a kind, and the other still waits.
        rig.janes_asks(ball(), ANIM);
        rig.janes_asks(other_ball(), ANIM);
        let answer = rig.decline("anim", None);
        assert_eq!(rig.calls(), [Call::Grant(other_ball(), script_of(other_ball()), 0)]);
        assert!(ok(&answer).unwrap().starts_with("declined the permission request (anim)"));
        assert_eq!(rig.waiting().len(), 1);
        ok(&rig.decline("anim", Some(&ball().to_string())));
        rig.calls();
        // A request with two kinds is declined whole under either.
        rig.janes_asks(ball(), ANIM | CONTROLS);
        ok(&rig.decline("controls", None));
        assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), 0)]);
        assert!(error(&rig.decline("anim", None)).contains("no request of kind `anim` waits"));

        // A friendship offer: the grid is told, and nobody is a friend.
        rig.befriends(ann(), "Ann Poe", 0x41);
        let answer = rig.decline("friend", None);
        assert_eq!(rig.calls(), [Call::AnswerFriendship(ann(), transaction(0x41), Uuid::nil(), false)]);
        assert_eq!(ok(&answer), Some(format!("declined the friendship offer from Ann Poe <{}>", ann())));
        assert!(rig.grid.jobs.is_empty(), "a decline names no folder");
        assert!(!rig.grid.friends.is_friend(ann()));
        assert_eq!(rig.waiting(), [] as [&str; 0]);
    }

    #[test]
    fn a_handlers_decline_writes_no_line_of_the_bots() {
        let mut rig = Rig::new();
        let decline = |rig: &mut Rig, origin: Origin, kind: &str, who: Option<&str>| {
            let (reply, answer) = mpsc::channel();
            let request = Request::Decline {
                kind: kind.to_string(),
                who: who.map(str::to_string),
            };
            rig.commands.handle_from(origin, request, reply, Some(&mut rig.grid), rig.now);
            answer
        };
        let handler = Origin::Handler(Standing::Held);
        // A request of every sort that `decline` answers at once begins
        // to wait, twice: one for the handler and one for the operator.
        type Arrives = Box<dyn Fn(&mut Rig)>;
        let mut arrive: Vec<(&str, Arrives)> = vec![
            ("tp", Box::new(|rig| rig.offer(jane(), "Jane Doe", lure(1)))),
            ("tprequest", Box::new(|rig| rig.asks_to_come(ann(), "Ann Poe"))),
            ("friend", Box::new(|rig| rig.befriends(ann(), "Ann Poe", 0x41))),
            ("anim", Box::new(|rig| rig.janes_asks(ball(), ANIM))),
            (
                "experience",
                Box::new(|rig| {
                    rig.invites_into(ball(), 0x1034, realms());
                    rig.owned(ball(), jane(), Uuid::nil());
                    rig.named(realms(), Some("Linden Realms"));
                }),
            ),
        ];
        for (kind, arrives) in arrive.drain(..) {
            arrives(&mut rig);
            rig.told();
            let answer = decline(&mut rig, handler, kind, None);
            assert!(ok(&answer).unwrap().starts_with("declined the "), "{kind}");
            assert_eq!(rig.told(), [] as [String; 0], "{kind}");
            assert_eq!(rig.waiting(), [] as [&str; 0], "{kind}");
            // The operator's has its line still.
            arrives(&mut rig);
            rig.told();
            ok(&decline(&mut rig, Origin::Operator, kind, None));
            let told = rig.told();
            assert!(
                told.len() == 1 && told[0].starts_with(&format!("control: decline {kind}: ")) && told[0].ends_with(": declined"),
                "{kind}: {told:?}"
            );
        }
        // An inventory offer is answered once the Trash is found: no
        // line then either.
        rig.gives(john(), "John Roe", false, false, 1);
        rig.told();
        let answer = decline(&mut rig, handler, "inventory", None);
        rig.finds(inventory::FOLDER_TRASH, trash());
        assert!(ok(&answer).unwrap().starts_with("declined notecard Rules"));
        assert_eq!(rig.told(), [] as [String; 0]);
        rig.gives(john(), "John Roe", false, false, 2);
        rig.told();
        let answer = decline(&mut rig, Origin::Operator, "inventory", None);
        rig.finds(inventory::FOLDER_TRASH, trash());
        ok(&answer);
        let told = rig.told();
        assert!(told.iter().any(|line| line.starts_with("control: decline inventory:")), "{told:?}");
        // Nothing of it was refused.
        assert_eq!(take_refusals(), [] as [String; 0]);
    }

    #[test]
    fn a_declined_inventory_offer_names_the_trash() {
        let mut rig = Rig::new();
        // An avatar's offer.
        rig.gives(john(), "John Roe", false, false, 1);
        let answer = rig.decline("inventory", None);
        assert!(answer.try_recv().is_err(), "answered when the answer has gone out");
        rig.finds(inventory::FOLDER_TRASH, trash());
        // The giver is told, and the item, which the grid may leave where
        // it delivered it, is moved to the Trash as a viewer moves it.
        assert_eq!(
            rig.calls(),
            [
                Call::DeclineInventory(john(), false, transaction(1), trash()),
                Call::Trash(offered_item(1), false, trash())
            ]
        );
        assert_eq!(
            ok(&answer),
            Some(format!(
                "declined notecard Rules from John Roe <{}>, and moved it to the Trash",
                john()
            ))
        );
        assert_eq!(rig.waiting(), [] as [&str; 0]);
        let told = rig.told();
        assert!(
            told.iter()
                .any(|line| line.starts_with("control: decline inventory:") && line.ends_with("declined, and moved to the Trash")),
            "{told:?}"
        );
        // A folder is moved as a folder.
        rig.gives_a(inventory::ASSET_FOLDER, john(), "John Roe", false, false, 7);
        ok(&{
            let answer = rig.decline("inventory", None);
            rig.finds(inventory::FOLDER_TRASH, trash());
            answer
        });
        assert_eq!(
            rig.calls(),
            [
                Call::DeclineInventory(john(), false, transaction(7), trash()),
                Call::Trash(offered_item(7), true, trash())
            ]
        );
        // An object's offer names no item: it goes to the Trash by the
        // answer for objects, and nothing is moved.
        rig.gives(jane(), "Vendor", true, false, 2);
        rig.janes_name();
        let answer = rig.decline("inventory", Some("Jane Doe"));
        rig.finds(inventory::FOLDER_TRASH, trash());
        assert!(!ok(&answer).unwrap().contains("moved"));
        assert_eq!(rig.calls(), [Call::DeclineInventory(jane(), true, transaction(2), trash())]);
        // And an accepted offer stays where it is filed.
        rig.gives(john(), "John Roe", false, false, 8);
        let answer = rig.accept("inventory", None);
        rig.files();
        ok(&answer);
        assert_eq!(rig.calls(), [Call::AcceptInventory(john(), false, transaction(8), notecards())]);

        // By number, one of three of one giver.
        for byte in [3, 4, 5] {
            rig.gives(john(), "John Roe", false, false, byte);
        }
        let second = rig.waiting_lines()[1][0].clone();
        let answer = rig.decline("inventory", Some(&format!("#{second}")));
        rig.finds(inventory::FOLDER_TRASH, trash());
        ok(&answer);
        assert_eq!(
            rig.calls(),
            [
                Call::DeclineInventory(john(), false, transaction(4), trash()),
                Call::Trash(offered_item(4), false, trash())
            ]
        );
        assert_eq!(rig.waiting().len(), 2);

        // Without the Trash the offer is not answered and keeps waiting.
        let answer = rig.decline("inventory", None);
        let (id, _) = rig.job();
        rig.answer(id, Err(Failed::Reason("the inventory has no Trash folder".into())));
        assert!(error(&answer).contains("no Trash folder"));
        rig.grid.no_inventory = true;
        assert!(error(&rig.decline("inventory", None)).contains(inventory::NO_SERVICE));
        assert_eq!((rig.calls(), rig.waiting().len()), (vec![], 2));
        // And it keeps its number.
        assert_eq!(rig.waiting_lines()[1][0], (second.parse::<u64>().unwrap() + 1).to_string());
    }

    #[test]
    fn decline_finds_a_request_as_accept_does_and_is_held_to_no_restriction() {
        let mut rig = Rig::new();
        assert!(error(&rig.decline("tp", None)).contains("no teleport offer waits"));
        assert!(error(&rig.decline("inventory", Some("#12"))).contains("no request #12 of kind `inventory` waits"));
        assert!(error(&rig.decline("money", None)).contains("is no kind of request"));
        assert!(error(&rig.decline("tp", Some("Jane van Doe"))).contains("neither a UUID nor"));
        assert!(error(&rig.decline("tp", Some("#x"))).contains("is no request's number"));
        assert_eq!(rig.calls(), []);
        // The number of a request of another kind names nothing.
        rig.offer(jane(), "Jane Doe", lure(1));
        let number = rig.waiting_lines()[0][0].clone();
        assert!(error(&rig.accept("anim", Some(&format!("#{number}")))).contains(&format!("no request #{number} of kind `anim` waits")));
        assert!(error(&rig.decline("anim", Some(&format!("#{number}")))).contains("of kind `anim`"));
        assert_eq!(rig.waiting().len(), 1);
        // `tplure` set while the offer waits keeps it from being accepted, not declined.
        rig.hold(&["tplure"]);
        rig.grid.sitting = Sitting::Object;
        assert!(error(&rig.accept("tp", Some(&format!("#{number}")))).contains("tplure"));
        ok(&rig.decline("tp", Some(&format!("#{number}"))));
        assert_eq!(rig.calls(), [Call::DeclineTp(jane(), lure(1))]);
        assert!(!rig.commands.take_manual());
        // `denypermission` set while a request to attach waits does not hold a decline back.
        rig.lift_all();
        rig.janes_asks(ball(), ATTACH);
        rig.hold(&["denypermission"]);
        ok(&rig.decline("attach", None));
        assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), 0)]);
        // Not connected: nothing is sent and the request waits on.
        rig.lift_all();
        rig.offer(jane(), "Jane Doe", lure(2));
        rig.grid.offline = true;
        assert_eq!(error(&rig.decline("tp", None)), NOT_CONNECTED);
        rig.grid.offline = false;
        assert_eq!(rig.waiting().len(), 1);
    }

    #[test]
    fn a_request_is_accepted_by_its_number() {
        let mut rig = Rig::new();
        for byte in [4, 5, 6] {
            rig.gives(john(), "John Roe", false, false, byte);
        }
        let numbers: Vec<String> = rig.waiting_lines().iter().map(|fields| fields[0].clone()).collect();
        assert_eq!(numbers, ["1", "2", "3"]);
        let answer = rig.accept("inventory", Some("#2"));
        rig.files();
        ok(&answer);
        assert_eq!(rig.calls(), [Call::AcceptInventory(john(), false, transaction(5), notecards())]);
        let left: Vec<String> = rig.waiting_lines().iter().map(|fields| fields[0].clone()).collect();
        assert_eq!(left, ["1", "3"]);
        // One RLV has the bot accept never waits and has no number: the next to wait has the next.
        rig.hold(&[&format!("accepttp:{}", jane())]);
        rig.offer(jane(), "Jane Doe", lure(1));
        rig.offer(john(), "John Roe", lure(2));
        assert_eq!(rig.waiting_lines().last().unwrap()[0], "4");
        rig.lift_all();
        // After the session's end the numbers go on, and the old ones name nothing.
        rig.commands.session_lost();
        assert_eq!(rig.waiting_lines(), [] as [Vec<String>; 0]);
        rig.offer(john(), "John Roe", lure(3));
        assert_eq!(rig.waiting_lines()[0][0], "5");
        assert!(error(&rig.accept("tp", Some("#4"))).contains("no request #4 of kind `tp` waits"));
    }

    // ----------------------------------------------- requests that arrive

    impl Rig {
        /// The requests that began to wait since the last call, as their
        /// events carry them.
        fn arrived(&mut self) -> Vec<events::Request> {
            let arrivals = self.commands.take_arrivals();
            arrivals
                .into_iter()
                .map(|arrival| match arrival.event {
                    events::Event::Request(request) => {
                        assert_eq!(request.number, arrival.number);
                        request
                    }
                    other => panic!("{other:?}"),
                })
                .collect()
        }
    }

    #[test]
    fn every_reader_of_a_request_leaves_one_arrival() {
        let mut rig = Rig::new();
        // A teleport offer.
        rig.offer(jane(), "Jane Doe", lure(1));
        let arrived = rig.arrived();
        assert_eq!(arrived.len(), 1);
        assert_eq!(events::Event::Request(arrived[0].clone()).name(), "request:tp");
        assert_eq!((arrived[0].number, arrived[0].kinds.as_slice()), (1, [Kind::Tp].as_slice()));
        assert!(rig.commands.request_waits(1));
        // A request to be teleported here, and a friendship offer.
        rig.asks_to_come(jane(), "Jane Doe");
        rig.befriends(jane(), "Jane Doe", 1);
        let arrived = rig.arrived();
        let names: Vec<&str> = arrived
            .iter()
            .map(|request| events::Event::Request(request.clone()).name())
            .collect();
        assert_eq!(names, ["request:tprequest", "request:friend"]);
        assert_eq!(arrived[0].text.as_deref(), Some("may I come over?"));
        // An avatar's inventory offer at once; an object's when its
        // owner's name has been looked up.
        rig.gives(john(), "John Roe", false, false, 4);
        assert_eq!(rig.arrived().len(), 1);
        rig.gives(jane(), "Vendor", true, false, 5);
        assert_eq!(rig.arrived(), []);
        rig.janes_name();
        let arrived = rig.arrived();
        assert_eq!(arrived.len(), 1);
        let Some(events::Sender::Object(vendor)) = &arrived[0].sender else {
            panic!("{:?}", arrived[0].sender)
        };
        assert!(matches!(&vendor.owner, Some(events::Owner::Avatar(owner)) if owner.name.as_deref() == Some("Jane Doe")));
        // A script's request when the simulator has said who owns the
        // object, or has not in time.
        rig.asks(ball(), ANIM);
        assert_eq!(rig.arrived(), []);
        rig.owned(ball(), jane(), Uuid::nil());
        let arrived = rig.arrived();
        assert_eq!(arrived.len(), 1);
        assert_eq!(events::Event::Request(arrived[0].clone()).name(), "request:script");
        rig.asks(other_ball(), ANIM);
        rig.now += LOOKUP_LIMIT;
        rig.decide_late();
        let arrived = rig.arrived();
        assert_eq!(arrived.len(), 1);
        let Some(events::Sender::Object(claimed)) = &arrived[0].sender else {
            panic!("{:?}", arrived[0].sender)
        };
        assert_eq!((&claimed.owner, claimed.claimed_owner.as_deref()), (&None, Some("Jane Doe")));
        // An experience request, once the grid has named the experience.
        rig.invites_into(ball(), EXPERIENCE, realms());
        rig.owned(ball(), jane(), Uuid::nil());
        assert_eq!(rig.arrived(), []);
        rig.named(realms(), Some("Linden Realms"));
        let arrived = rig.arrived();
        assert_eq!(arrived.len(), 1);
        assert_eq!(events::Event::Request(arrived[0].clone()).name(), "request:experience");
        // Each has the number it waits under, in the order they began to.
        assert_eq!(arrived[0].number, 8);
        // What the bot never grants, and what asks for nothing, is none.
        rig.asks(ball(), 0x2 | ANIM);
        rig.asks(ball(), 0);
        assert_eq!(rig.arrived(), []);
    }

    #[test]
    fn the_line_of_an_arrival_is_written_afterwards_and_only_while_it_waits() {
        let mut rig = Rig::new();
        rig.offer(john(), "John Roe", lure(5));
        rig.janes_asks(ball(), ANIM | CONTROLS);
        // Nothing is said before the handlers have had the events.
        assert_eq!(std::mem::take(&mut rig.commands.told), [] as [String; 0]);
        let arrivals = rig.commands.take_arrivals();
        assert_eq!(arrivals.len(), 2);
        // The second is accepted meanwhile: only the first has its line.
        ok(&rig.accept("anim", Some("#2")));
        rig.commands.take_told();
        for arrival in &arrivals {
            rig.commands.tell_arrival(arrival);
        }
        assert!(!rig.commands.request_waits(2));
        assert_eq!(
            rig.commands.take_told(),
            [format!(
                "teleport offer from John Roe <{}>: waits; `rslbot ctl accept tp` accepts it",
                john()
            )]
        );
        // Told twice, it is written twice: the bot tells each once.
        assert_eq!(rig.commands.take_arrivals(), []);
    }

    #[test]
    fn a_request_put_back_by_a_failed_accept_is_no_arrival() {
        let mut rig = Rig::new();
        rig.offer(jane(), "Jane Doe", lure(1));
        rig.gives(john(), "John Roe", false, false, 4);
        assert_eq!(rig.arrived().len(), 2);
        // The simulator cannot be reached: the offer waits on.
        rig.grid.offline = true;
        assert_eq!(error(&rig.accept("tp", None)), NOT_CONNECTED);
        rig.grid.offline = false;
        assert!(rig.commands.request_waits(1));
        assert_eq!(rig.arrived(), []);
        // The folder for the notecard cannot be found: so does this one,
        // under the number it had.
        let answer = rig.accept("inventory", None);
        assert!(
            !rig.commands.request_waits(2),
            "out of the waiting ones while its folder is looked for"
        );
        let (id, _) = rig.job();
        rig.answer(id, Err(Failed::Reason("no such folder".to_string())));
        assert_eq!(error(&answer), "no such folder");
        assert!(rig.commands.request_waits(2));
        assert_eq!(rig.arrived(), []);
        assert_eq!(
            rig.waiting_lines().iter().map(|fields| fields[0].clone()).collect::<Vec<_>>(),
            ["1", "2"]
        );
    }

    #[test]
    fn a_script_request_arrives_with_the_kinds_rlv_grants() {
        let mut rig = Rig::new();
        // Without RLV none is granted.
        rig.janes_asks(ball(), ANIM | CONTROLS);
        let arrived = rig.arrived();
        assert!(matches!(&arrived[0].asked, events::Asked::Script { granted } if granted.is_empty()));
        // Under `acceptpermission` the controls are, and the rules are
        // asked about the animations alone.
        rig.hold(&["acceptpermission"]);
        rig.janes_asks(ball(), ANIM | CONTROLS);
        let arrived = rig.arrived();
        assert_eq!(arrived[0].kinds, [Kind::Anim, Kind::Controls]);
        assert!(matches!(&arrived[0].asked, events::Asked::Script { granted } if granted == &[Kind::Controls]));
        assert_eq!(rig.told(), [] as [String; 0], "the arrivals were taken, and nobody has told them");
    }

    #[test]
    fn perms_waiting_lists_what_waits_and_needs_no_session() {
        let mut rig = Rig::new();
        assert_eq!(ok(&rig.command(Request::Perms(PermsRequest::Waiting))), None);
        rig.commands
            .teleport_offer(jane(), "Jane Doe", lure(1), "Join me in Ahern", Some(&mut rig.grid), rig.now);
        rig.janes_asks(ball(), ANIM | CONTROLS);
        let listed = rig.waiting_lines();
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0][2..6], ["tp", "avatar", jane().to_string().as_str(), "Jane Doe"]);
        assert_eq!(listed[0][10], "Join me in Ahern");
        assert_eq!(
            listed[1][2..6],
            ["anim,controls", "object", ball().to_string().as_str(), "Dance Ball"]
        );
        assert_eq!(listed[1][6..9], ["avatar", jane().to_string().as_str(), "Jane Doe"]);
        // Between logins it is answered all the same.
        let (reply, answer) = mpsc::channel();
        rig.commands
            .handle(Request::Perms(PermsRequest::Waiting), reply, None::<&mut FakeGrid>, rig.now);
        assert_eq!(ok(&answer).unwrap().lines().count(), 2);
        rig.commands.session_lost();
        let (reply, answer) = mpsc::channel();
        rig.commands
            .handle(Request::Perms(PermsRequest::Waiting), reply, None::<&mut FakeGrid>, rig.now);
        assert_eq!(ok(&answer), None);
    }

    #[test]
    fn the_web_interface_is_told_when_what_waits_changes() {
        let mut rig = Rig::new();
        assert!(!rig.commands.take_requests_changed());
        rig.offer(jane(), "Jane Doe", lure(1));
        assert!(rig.commands.take_requests_changed());
        assert!(!rig.commands.take_requests_changed());
        // One RLV has the bot accept never waited.
        rig.hold(&[&format!("accepttp:{}", john())]);
        rig.offer(john(), "John Roe", lure(2));
        assert!(!rig.commands.take_requests_changed());
        ok(&rig.decline("tp", None));
        assert!(rig.commands.take_requests_changed());
        rig.commands.session_lost();
        assert!(rig.commands.take_requests_changed());
    }

    #[test]
    fn addfriend_offers_friendship_with_the_calling_cards_folder() {
        let mut rig = Rig::new();
        let answer = rig.addfriend(&ann().to_string(), "");
        assert!(answer.try_recv().is_err(), "the folder is asked for first");
        assert_eq!(rig.calls(), []);
        rig.finds(inventory::ASSET_CALLING_CARD, calling_cards());
        assert_eq!(
            rig.calls(),
            [Call::OfferFriendship(ann(), calling_cards(), "Will you be my friend?".into())]
        );
        assert_eq!(ok(&answer), Some(format!("offered {} friendship", ann())));
        // Success does not mean the avatar agreed.
        assert!(!rig.grid.friends.is_friend(ann()));
        assert!(!rig.commands.take_manual());

        // By name, with a message.
        let answer = rig.addfriend("Jane Doe", "we met at the club");
        let query = rig.lookup("jane doe");
        rig.found(query, &jane_found());
        rig.finds(inventory::ASSET_CALLING_CARD, calling_cards());
        assert_eq!(
            rig.calls(),
            [Call::OfferFriendship(jane(), calling_cards(), "we met at the club".into())]
        );
        assert_eq!(ok(&answer), Some(format!("offered Jane Doe <{}> friendship", jane())));
        // No restriction is applied to it.
        rig.hold(&["sendim", "startim"]);
        let answer = rig.addfriend(&john().to_string(), "");
        rig.finds(inventory::ASSET_CALLING_CARD, calling_cards());
        assert!(ok(&answer).unwrap().starts_with("offered"));
    }

    #[test]
    fn addfriend_refuses_what_it_cannot_offer() {
        let mut rig = Rig::new();
        // A friend already, and the bot's own avatar.
        rig.grid.friends.accepted(jane());
        assert!(error(&rig.addfriend(&jane().to_string(), "")).contains("is a friend already"));
        let own = rig.grid.own;
        assert!(error(&rig.addfriend(&own.to_string(), "")).contains("its own friend"));
        // An avatar the grid does not know.
        let answer = rig.addfriend("Nobody Here", "");
        let query = rig.lookup("nobody here");
        rig.found(query, &[]);
        assert!(error(&answer).contains("Nobody Here"));
        // Without the Calling Cards folder nothing is sent.
        let answer = rig.addfriend(&ann().to_string(), "");
        let (id, _) = rig.job();
        rig.answer(id, Err(Failed::Reason("the inventory has no Calling Cards folder".into())));
        assert!(error(&answer).contains("no Calling Cards folder"));
        rig.grid.no_inventory = true;
        assert!(error(&rig.addfriend(&ann().to_string(), "")).contains(inventory::NO_SERVICE));
        // Not connected.
        rig.grid.no_inventory = false;
        rig.grid.offline = true;
        assert_eq!(error(&rig.addfriend(&ann().to_string(), "")), NOT_CONNECTED);
        assert_eq!(rig.calls(), []);
        assert!(!rig.commands.take_manual());
        // The session's end answers one that waits for its folder.
        rig.grid.offline = false;
        let answer = rig.addfriend(&ann().to_string(), "");
        rig.commands.session_lost();
        assert!(error(&answer).contains("the session was lost"));
    }

    impl Rig {
        /// An `addfriend` to Ann, as `origin`'s, up to its wait for the
        /// Calling Cards folder: the answer, the job's id and its deadline.
        fn asking_friendship_as(&mut self, origin: Origin) -> (Receiver<Response>, u64, Instant) {
            let (reply, answer) = mpsc::channel();
            let request = Request::AddFriend {
                to: ann().to_string(),
                message: String::new(),
            };
            self.commands.handle_from(origin, request, reply, Some(&mut self.grid), self.now);
            match &std::mem::take(&mut self.grid.jobs)[..] {
                [(id, deadline, What::FolderOfType(inventory::ASSET_CALLING_CARD))] => (answer, *id, *deadline),
                other => panic!("expected the look for the Calling Cards folder, got {other:?}"),
            }
        }
    }

    #[test]
    fn addfriend_is_refused_when_its_folder_does_not_come_in_time() {
        let mut rig = Rig::new();
        take_refusals();
        let (answer, id, deadline) = rig.asking_friendship_as(Origin::Operator);
        assert_eq!(deadline, rig.now + inventory::LIMIT);
        assert_eq!(rig.commands.next_deadline(), Some(deadline + JOB_GRACE));
        rig.commands.tick(deadline + JOB_GRACE - Duration::from_millis(1));
        not_answered(&answer);
        rig.commands.tick(deadline + JOB_GRACE);
        let reason = format!(
            "the grid did not say within {} s which folder the offer goes into",
            inventory::LIMIT.as_secs()
        );
        assert_eq!(error(&answer), reason);
        assert_eq!(take_refusals(), [format!("control: addfriend refused: {reason}")]);
        assert_eq!(rig.commands.next_deadline(), None);
        // A folder that comes after all offers nothing.
        rig.answer(id, Ok(Outcome::Folder(calling_cards())));
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn addfriend_is_refused_when_the_simulator_changes_or_no_folder_comes() {
        let mut rig = Rig::new();
        take_refusals();
        let (answer, _, _) = rig.asking_friendship_as(Origin::Operator);
        rig.commands.simulator_changed();
        let reason = "the avatar changed simulator while the inventory was being read";
        assert_eq!(error(&answer), reason);
        assert_eq!(take_refusals(), [format!("control: addfriend refused: {reason}")]);
        assert_eq!(rig.commands.next_deadline(), None);
        // The inventory answers with something that is no folder.
        let (answer, id, _) = rig.asking_friendship_as(Origin::Operator);
        rig.answer(id, Ok(Outcome::Items(Vec::new())));
        let reason = "the inventory answered something else than a folder";
        assert_eq!(error(&answer), reason);
        assert_eq!(take_refusals(), [format!("control: addfriend refused: {reason}")]);
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn addfriend_whose_folder_comes_too_late_for_the_session_offers_nothing() {
        let mut rig = Rig::new();
        take_refusals();
        let (answer, id, _) = rig.asking_friendship_as(Origin::Operator);
        rig.commands
            .inventory_answer(id, Ok(Outcome::Folder(calling_cards())), None::<&mut FakeGrid>, rig.now);
        assert_eq!(error(&answer), NOT_CONNECTED);
        assert_eq!(take_refusals(), [format!("control: addfriend refused: {NOT_CONNECTED}")]);
        // Out of the region, likewise.
        let (answer, id, _) = rig.asking_friendship_as(Origin::Operator);
        rig.grid.offline = true;
        rig.answer(id, Ok(Outcome::Folder(calling_cards())));
        assert_eq!(error(&answer), NOT_CONNECTED);
        assert_eq!(take_refusals(), [format!("control: addfriend refused: {NOT_CONNECTED}")]);
        assert_eq!(rig.calls(), []);
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn a_handlers_addfriend_that_gets_no_folder_is_refused_in_the_log_as_today() {
        let mut rig = Rig::new();
        take_refusals();
        let (answer, _, deadline) = rig.asking_friendship_as(Origin::Handler(Standing::Held));
        rig.commands.tick(deadline + JOB_GRACE);
        let reason = error(&answer);
        assert!(reason.contains("which folder the offer goes into"), "{reason}");
        // Unlike its search, the wait for its folder writes the refusal.
        assert_eq!(take_refusals(), [format!("handler: addfriend refused: {reason}")]);
    }

    // ------------------------------------- the six commands that name one

    /// The commands that name an avatar, each naming `to`, in this order.
    fn the_six(to: &str) -> Vec<Request> {
        vec![
            Request::Im {
                to: to.into(),
                text: "hello".into(),
                kind: ImType::Default,
            },
            Request::AskTp {
                to: to.into(),
                message: "may I?".into(),
            },
            Request::SendTp {
                to: to.into(),
                message: "come over".into(),
            },
            Request::AddFriend {
                to: to.into(),
                message: String::new(),
            },
            Request::Profile(to.into()),
            Request::Group(crate::control::GroupRequest::Invite {
                group: "Builders".into(),
                avatar: to.into(),
            }),
        ]
    }

    impl Rig {
        /// In `Builders`, with the right to invite into it.
        fn in_builders() -> Rig {
            use crate::groups::testing::{builders, member};
            let mut rig = Rig::new();
            let groups = vec![member(builders(), "Builders", russel_protocol::udp::messages::POWER_INVITE, true)];
            rig.commands.groups_listed(groups, Some(&mut rig.grid), rig.now);
            rig.commands.take_told();
            rig
        }

        /// Nothing waits as a task, or for a name or a folder.
        fn nothing_waits(&self) -> bool {
            self.commands.tasks.is_empty() && self.commands.lookups.is_empty() && !self.befriending()
        }
    }

    /// The one answer `answer` gets: its sender is gone with it.
    fn answered_once(answer: &Receiver<Response>) -> Response {
        let response = answer.try_recv().expect("an answer");
        assert_eq!(answer.try_recv(), Err(mpsc::TryRecvError::Disconnected), "answered once");
        response
    }

    #[test]
    fn the_six_commands_end_with_the_session_at_each_of_their_waits() {
        // At the search, all six.
        let mut rig = Rig::in_builders();
        let answers: Vec<_> = the_six("Jane Doe").into_iter().map(|request| rig.command(request)).collect();
        rig.lookup("jane doe");
        assert_eq!(rig.commands.tasks.len(), 6);
        rig.commands.session_lost();
        for answer in &answers {
            assert_eq!(answered_once(answer), Response::Error(NOT_CONNECTED.into()));
        }
        assert!(rig.nothing_waits());
        assert_eq!((rig.calls(), rig.grid.jobs.len()), (vec![], 0));
        assert_eq!(rig.commands.next_deadline(), None);
        // `addfriend` at its folder, `profile` at the grid's answer.
        let mut rig = Rig::new();
        let addfriend = rig.addfriend(&ann().to_string(), "");
        let profile = rig.profile(&jane().to_string());
        assert_eq!(rig.calls(), [Call::Profile(jane())]);
        let (folder, _) = rig.job();
        assert_eq!(rig.commands.tasks.len(), 2, "the profile waits as a task too");
        rig.commands.session_lost();
        assert_eq!(answered_once(&addfriend), Response::Error("the session was lost".into()));
        assert_eq!(answered_once(&profile), Response::Error("the session was lost".into()));
        assert!(rig.nothing_waits());
        assert_eq!(rig.commands.next_deadline(), None);
        rig.answer(folder, Ok(Outcome::Folder(calling_cards())));
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn the_six_commands_behind_one_search_go_on_in_the_order_they_were_given() {
        let mut rig = Rig::in_builders();
        let answers: Vec<_> = the_six("Jane Doe").into_iter().map(|request| rig.command(request)).collect();
        let query = rig.lookup("jane doe");
        assert_eq!(rig.found(query, &jane_found()), [sent_to_jane("hello")]);
        let builders = crate::groups::testing::builders();
        assert_eq!(
            rig.calls(),
            [
                Call::Im(jane(), "hello".into()),
                Call::RequestTp(jane(), "may I?".into()),
                Call::OfferTp(jane(), "come over".into()),
                Call::Profile(jane()),
                Call::Invite(builders, jane()),
            ]
        );
        rig.finds(inventory::ASSET_CALLING_CARD, calling_cards());
        assert_eq!(rig.calls(), [Call::OfferFriendship(jane(), calling_cards(), FRIEND_TEXT.into())]);
        rig.commands.profile_received(janes_profile(true));
        rig.name_all();
        rig.look();
        let who = format!("Jane Doe <{}>", jane());
        let [im, requesttp, sendtp, addfriend, profile, invite] = &answers[..] else {
            panic!("six answers");
        };
        assert_eq!(answered_once(im), Response::Ok(Some(format!("sent to {who}"))));
        assert_eq!(answered_once(requesttp), Response::Ok(Some(format!("asked {who} for a teleport"))));
        assert_eq!(answered_once(sendtp), Response::Ok(Some(format!("offered {who} a teleport"))));
        assert_eq!(answered_once(addfriend), Response::Ok(Some(format!("offered {who} friendship"))));
        assert!(matches!(answered_once(profile), Response::Ok(Some(text)) if text.contains("\nname: Jane Doe\n")));
        assert!(matches!(answered_once(invite), Response::Ok(Some(text)) if text.starts_with(&format!("invited {who} into"))));
        assert!(rig.nothing_waits());
        assert_eq!(rig.commands.next_deadline(), None);
    }

    // ------------------------------------- the commands that ask the inventory

    impl Rig {
        /// Gives `request` as a command of `origin`.
        fn command_of(&mut self, origin: Origin, request: Request) -> Receiver<Response> {
            let (reply, answer) = mpsc::channel();
            self.commands.handle_from(origin, request, reply, Some(&mut self.grid), self.now);
            answer
        }
    }

    /// A wait of a command for an inventory job: how the command is given
    /// and brought to it, and what the worker would answer.
    struct JobWait {
        /// The command its refusal line names.
        command: &'static str,
        /// Gives the command and brings it to its wait: one job is then
        /// handed to the grid, and nothing else is.
        begin: fn(&mut Rig) -> Receiver<Response>,
        /// An answer of the worker that the command would go on with.
        answer: Outcome,
        /// The answer when the worker, or the bot, gives up on the job.
        timed_out: String,
    }

    fn lookup_timed_out(given: &str) -> String {
        format!("the grid did not answer the lookup of \"{given}\" within 50 s")
    }

    const OUTFIT_TIMED_OUT: &str = "the grid did not answer within 50 s; the avatar's outfit may or may not have changed";

    /// How a wait for an inventory job ends without the command going on.
    #[derive(Debug, Clone, Copy)]
    enum JobEnd {
        /// The worker gives a reason.
        Reason,
        /// The worker says the time ran out.
        TimedOut,
        /// The worker does not answer, and is given up on.
        GivenUp,
        SimulatorChanged,
        Lost,
        /// The answer comes while the avatar is in no region.
        NoRegion,
    }

    const JOB_ENDS: [JobEnd; 6] = [
        JobEnd::Reason,
        JobEnd::TimedOut,
        JobEnd::GivenUp,
        JobEnd::SimulatorChanged,
        JobEnd::Lost,
        JobEnd::NoRegion,
    ];

    impl Rig {
        /// Ends the wait for job `id` as `end` says, whose answer would be
        /// `answer`; gives the reason the command is refused for. Checks
        /// that `tick` gives up on the worker `JOB_GRACE` after
        /// `deadline` and not before.
        fn end_job(&mut self, id: u64, end: JobEnd, answer: &Outcome, deadline: Instant, refused: &Receiver<Response>) -> Option<String> {
            match end {
                JobEnd::Reason => {
                    self.answer(id, Err(Failed::Reason("the grid said no".into())));
                    Some("the grid said no".to_string())
                }
                JobEnd::TimedOut => {
                    self.answer(id, Err(Failed::TimedOut));
                    None
                }
                JobEnd::GivenUp => {
                    self.commands.tick(deadline + JOB_GRACE - Duration::from_millis(1));
                    not_answered(refused);
                    self.commands.tick(deadline + JOB_GRACE);
                    None
                }
                JobEnd::SimulatorChanged => {
                    self.commands.simulator_changed();
                    Some("the avatar changed simulator while the inventory was being read".to_string())
                }
                JobEnd::Lost => {
                    self.commands.session_lost();
                    Some("the session was lost".to_string())
                }
                JobEnd::NoRegion => {
                    self.commands
                        .inventory_answer(id, Ok(answer.clone()), None::<&mut FakeGrid>, self.now);
                    Some(NOT_CONNECTED.to_string())
                }
            }
        }
    }

    /// Brings the command of `wait` to its job and ends the wait each way
    /// it can end: the command is refused with the text for that, the
    /// log has its line, nothing is asked of the simulator, nothing waits,
    /// and an answer of the worker that comes later is nobody's.
    fn refused_at_its_job(wait: JobWait) {
        for end in JOB_ENDS {
            let mut rig = Rig::new();
            let answer = (wait.begin)(&mut rig);
            assert_eq!(rig.calls(), [], "{} {end:?}", wait.command);
            take_refusals();
            let (id, _) = rig.job();
            not_answered(&answer);
            let deadline = rig.now + inventory::LIMIT;
            assert_eq!(rig.commands.next_deadline(), Some(deadline + JOB_GRACE), "{} {end:?}", wait.command);
            let reason = rig.end_job(id, end, &wait.answer, deadline, &answer);
            let reason = reason.unwrap_or_else(|| wait.timed_out.clone());
            assert_eq!(error(&answer), reason, "{} {end:?}", wait.command);
            let line = format!("control: {} refused: {reason}", wait.command);
            assert_eq!(take_refusals(), [line], "{end:?}");
            assert_eq!(rig.calls(), [], "{} {end:?}", wait.command);
            assert_eq!(rig.commands.next_deadline(), None, "{} {end:?}", wait.command);
            rig.answer(id, Ok(wait.answer.clone()));
            assert!(answer.try_recv().is_err(), "{} {end:?}", wait.command);
            assert_eq!((rig.calls(), rig.grid.jobs.len()), (vec![], 0), "{} {end:?}", wait.command);
            assert_eq!(take_refusals(), [] as [String; 0], "{} {end:?}", wait.command);
            assert!(!rig.commands.take_manual(), "{} {end:?}", wait.command);
        }
    }

    #[test]
    fn inventory_is_refused_however_its_job_ends() {
        refused_at_its_job(JobWait {
            command: "inventory",
            begin: |rig| rig.inventory(&[]),
            answer: Outcome::Listed(vec![entry(&radio(), "Objects/Radio")]),
            timed_out: "the listing took longer than 50 s; name a folder to list less of the inventory".to_string(),
        });
    }

    #[test]
    fn attach_is_refused_however_its_job_ends() {
        refused_at_its_job(JobWait {
            command: "attach",
            begin: |rig| {
                let request = rig.attach("Objects/Radio", Some("Left Hand"));
                rig.command(request)
            },
            answer: Outcome::Found(radio()),
            timed_out: lookup_timed_out("Objects/Radio"),
        });
    }

    #[test]
    fn wear_is_refused_however_its_job_ends() {
        refused_at_its_job(JobWait {
            command: "wear",
            begin: |rig| rig.command(Request::Wear("Objects/Hat".into())),
            answer: Outcome::Found(hat()),
            timed_out: lookup_timed_out("Objects/Hat"),
        });
    }

    #[test]
    fn detach_of_an_item_is_refused_however_its_job_ends() {
        refused_at_its_job(JobWait {
            command: "detach",
            begin: |rig| {
                rig.grid.attached = vec![(radio().id, 5)];
                rig.command(Request::Detach("Objects/Radio".into()))
            },
            answer: Outcome::Found(radio()),
            timed_out: lookup_timed_out("Objects/Radio"),
        });
    }

    #[test]
    fn detach_of_a_point_is_refused_however_its_job_ends() {
        refused_at_its_job(JobWait {
            command: "detach",
            begin: |rig| {
                rig.grid.attached = vec![(radio().id, 5)];
                rig.command(Request::Detach("Left Hand".into()))
            },
            answer: Outcome::Items(vec![radio()]),
            timed_out: "the grid did not say within 50 s what is attached to Left Hand".to_string(),
        });
    }

    #[test]
    fn detach_of_a_kind_of_clothing_is_refused_however_its_job_ends() {
        refused_at_its_job(JobWait {
            command: "detach",
            begin: |rig| {
                rig.grid.outfit = true;
                rig.command(Request::Detach("shirt".into()))
            },
            answer: Outcome::Outfit(vec![shirt()]),
            timed_out: OUTFIT_TIMED_OUT.to_string(),
        });
    }

    #[test]
    fn anim_play_is_refused_however_its_job_ends() {
        refused_at_its_job(JobWait {
            command: "anim play",
            begin: |rig| rig.command(anim(false, "Animations/Dance")),
            answer: Outcome::Found(dance()),
            timed_out: lookup_timed_out("Animations/Dance"),
        });
    }

    #[test]
    fn sound_is_refused_however_its_job_ends() {
        refused_at_its_job(JobWait {
            command: "sound",
            begin: |rig| rig.command(Request::Sound("Sounds/Bell".into())),
            answer: Outcome::Found(bell()),
            timed_out: lookup_timed_out("Sounds/Bell"),
        });
    }

    #[test]
    fn tplm_is_refused_however_its_job_ends() {
        refused_at_its_job(JobWait {
            command: "tplm",
            begin: |rig| rig.command(Request::Tplm("Landmarks/Club entrance".into())),
            answer: Outcome::Found(club()),
            timed_out: lookup_timed_out("Landmarks/Club entrance"),
        });
    }

    #[test]
    fn the_second_job_of_wear_is_refused_however_it_ends() {
        refused_at_its_job(JobWait {
            command: "wear",
            begin: |rig| {
                rig.grid.outfit = true;
                rig.with_item(Request::Wear("Clothing/Blue shirt".into()), &shirt())
            },
            answer: Outcome::Outfit(vec![shirt()]),
            timed_out: OUTFIT_TIMED_OUT.to_string(),
        });
    }

    #[test]
    fn the_second_job_of_detach_is_refused_however_it_ends() {
        refused_at_its_job(JobWait {
            command: "detach",
            begin: |rig| {
                rig.grid.outfit = true;
                rig.with_item(Request::Detach("Clothing/Blue shirt".into()), &shirt())
            },
            answer: Outcome::Outfit(vec![shirt()]),
            timed_out: OUTFIT_TIMED_OUT.to_string(),
        });
    }

    #[test]
    fn the_second_job_has_the_deadline_of_the_command() {
        for request in [
            Request::Wear("Clothing/Blue shirt".into()),
            Request::Detach("Clothing/Blue shirt".into()),
        ] {
            let mut rig = Rig::new();
            rig.grid.outfit = true;
            take_refusals();
            let start = rig.now;
            let answer = rig.command(request.clone());
            let (id, _) = rig.job();
            // The first job is answered twenty seconds after the command.
            rig.now += Duration::from_secs(20);
            rig.answer(id, Ok(Outcome::Found(shirt())));
            assert_eq!(rig.grid.jobs.len(), 1);
            assert_eq!(rig.grid.jobs[0].1, start + inventory::LIMIT, "{request:?}");
            rig.job();
            let given_up = start + inventory::LIMIT + JOB_GRACE;
            assert_eq!(rig.commands.next_deadline(), Some(given_up), "{request:?}");
            rig.commands.tick(given_up - Duration::from_millis(1));
            not_answered(&answer);
            rig.commands.tick(given_up);
            assert_eq!(error(&answer), OUTFIT_TIMED_OUT, "{request:?}");
            let line = format!("control: {} refused: {OUTFIT_TIMED_OUT}", request.name());
            assert_eq!(take_refusals(), [line]);
            assert_eq!(rig.commands.next_deadline(), None);
        }
    }

    // ---------------------------------- what is kept as found in the log

    #[test]
    fn a_quiet_command_the_worker_refuses_writes_no_line_and_one_given_up_on_does() {
        let attach = Request::Attach {
            item: "Objects/Radio".into(),
            part: None,
        };
        let quiet = [
            (HELD, attach, "handler: attach", Outcome::Found(radio())),
            (
                Origin::Page,
                Request::Inventory(vec![]),
                "control: inventory",
                Outcome::Listed(vec![]),
            ),
        ];
        for (origin, request, written, outcome) in quiet {
            for end in JOB_ENDS {
                let mut rig = Rig::new();
                take_refusals();
                let answer = rig.command_of(origin, request.clone());
                let (id, _) = rig.job();
                rig.end_job(id, end, &outcome, rig.now + inventory::LIMIT, &answer);
                let reason = error(&answer);
                let lines = match end {
                    // The worker's own answer, or the step after it: answered only.
                    JobEnd::Reason | JobEnd::TimedOut | JobEnd::NoRegion => vec![],
                    JobEnd::GivenUp | JobEnd::SimulatorChanged | JobEnd::Lost => vec![format!("{written} refused: {reason}")],
                };
                assert_eq!(take_refusals(), lines, "{written} {end:?}");
            }
        }
    }

    #[test]
    fn a_handlers_attach_that_the_simulator_does_not_carry_out_is_written_as_controls() {
        for request in [
            Request::Attach {
                item: "Objects/Radio".into(),
                part: None,
            },
            Request::Wear("Objects/Radio".into()),
        ] {
            let command = request.name();
            // Not carried out in time.
            let mut rig = Rig::new();
            take_refusals();
            let answer = rig.command_of(HELD, request.clone());
            let (id, _) = rig.job();
            rig.answer(id, Ok(Outcome::Found(radio())));
            assert_eq!(rig.calls(), [Call::Attach(radio(), 0)]);
            rig.commands.attach_failed(radio().id);
            let reason = error(&answer);
            assert!(reason.contains("did not attach"), "{reason}");
            assert_eq!(take_refusals(), [format!("control: {command} refused: {reason}")]);
            // Superseded by the operator's.
            let answer = rig.command_of(HELD, request.clone());
            let (id, _) = rig.job();
            rig.answer(id, Ok(Outcome::Found(radio())));
            let newer = rig.attach("Objects/Radio", None);
            let newer = rig.with_item(newer, &radio());
            let reason = "superseded by a newer attach of the same item";
            assert_eq!(error(&answer), reason);
            assert_eq!(take_refusals(), [format!("control: {command} refused: {reason}")]);
            // The session ends.
            rig.commands.session_lost();
            assert_eq!(error(&newer), "the session was lost");
            take_refusals();
            let answer = rig.command_of(HELD, request);
            let (id, _) = rig.job();
            rig.answer(id, Ok(Outcome::Found(radio())));
            rig.commands.session_lost();
            assert_eq!(error(&answer), "the session was lost");
            assert_eq!(take_refusals(), [format!("control: {command} refused: the session was lost")]);
        }
    }

    #[test]
    fn a_handlers_detach_whose_object_stays_on_is_written_as_the_handlers() {
        let mut rig = Rig::new();
        rig.grid.attached = vec![(radio().id, 5)];
        take_refusals();
        let answer = rig.command_of(HELD, Request::Detach("Objects/Radio".into()));
        let (id, _) = rig.job();
        rig.answer(id, Ok(Outcome::Found(radio())));
        assert_eq!(rig.calls(), [Call::Detach(radio().id)]);
        rig.commands.detach_failed(radio().id);
        let reason = error(&answer);
        assert!(reason.contains("did not detach"), "{reason}");
        assert_eq!(take_refusals(), [format!("handler: detach refused: {reason}")]);
        let answer = rig.command_of(HELD, Request::Detach("Objects/Radio".into()));
        let (id, _) = rig.job();
        rig.answer(id, Ok(Outcome::Found(radio())));
        rig.commands.session_lost();
        assert_eq!(error(&answer), "the session was lost");
        assert_eq!(take_refusals(), ["handler: detach refused: the session was lost"]);
    }

    #[test]
    fn a_tplm_whose_teleport_fails_is_refused_as_tp() {
        let mut rig = Rig::new();
        take_refusals();
        let request = rig.tplm("Landmarks/Club entrance");
        let answer = rig.with_item(request, &club());
        assert!(rig.commands.teleport_failed("the landmark is gone").is_some());
        assert_eq!(error(&answer), "the landmark is gone");
        assert_eq!(take_refusals(), ["control: tp refused: the landmark is gone"]);
    }

    // ------------------------------------ whose command it is, across a wait

    #[test]
    fn a_detach_and_a_tplm_stay_whose_they_are_across_their_wait() {
        // The operator's detach of the locked cuff, and an exempt one.
        let mut rig = Rig::new();
        let child = Uuid::from_bytes([0xC1; 16]);
        rig.grid.attached = vec![(cuff().id, 5)];
        rig.grid.worn = vec![(collar(), cuff().id), (child, cuff().id)];
        rig.hold_as(Who::Object(child), "Cuff", "detach");
        let held = rig.command(Request::Detach("Objects/Cuff".into()));
        let (held_job, _) = rig.job();
        let exempt = rig.exempt(Request::Detach("Objects/Cuff".into()));
        let (exempt_job, _) = rig.job();
        // The worker answers the later one first.
        rig.answer(exempt_job, Ok(Outcome::Found(cuff())));
        assert_eq!(rig.calls(), [Call::Detach(cuff().id)]);
        rig.answer(held_job, Ok(Outcome::Found(cuff())));
        held_back(&held, "detach");
        assert_eq!(rig.calls(), []);
        not_answered(&exempt);
        assert!(rig.sim_detached(&cuff()));
        assert_eq!(ok(&exempt), Some(format!("detached {}", cuff().show())));

        // A handler's tplm under `@tplm=n`, with a command of the operator's
        // that stands otherwise given while its landmark is looked up.
        for (standing, meanwhile) in [(Standing::Held, Origin::Exempt), (Standing::Exempt, Origin::Operator)] {
            let mut rig = Rig::new();
            rig.hold(&["tplm"]);
            let answer = rig.command_of(Origin::Handler(standing), Request::Tplm("Landmarks/Club entrance".into()));
            let (id, _) = rig.job();
            assert_eq!(ok(&rig.command_of(meanwhile, Request::Say("hello".into()))), None);
            assert_eq!(rig.calls(), [Call::Say(0, SAY, "hello".into())]);
            rig.answer(id, Ok(Outcome::Found(club())));
            match standing {
                Standing::Held => {
                    let reason = error(&answer);
                    assert!(reason.starts_with("tplm, held by ") && !reason.contains("override"), "{reason}");
                    assert_eq!(rig.calls(), []);
                }
                _ => {
                    assert_eq!(rig.calls(), [Call::Landmark(club().asset_id)]);
                    not_answered(&answer);
                    rig.commands.arrived("Blue Lagoon");
                    assert_eq!(ok(&answer), Some("arrived in Blue Lagoon".to_string()));
                }
            }
        }
    }

    // --------------------------------------------- the wait for an object

    #[test]
    fn a_newer_attach_of_the_same_item_supersedes_the_older_once_it_is_sent() {
        let mut rig = Rig::new();
        take_refusals();
        let request = rig.attach("Objects/Radio", Some("Left Hand"));
        let older = rig.with_item(request, &radio());
        assert_eq!(rig.calls(), [Call::Attach(radio(), 5)]);
        // A newer one that the simulator cannot be asked for leaves it waiting.
        let request = rig.attach("Objects/Radio", Some("Chest"));
        let newer = rig.command(request);
        let (id, _) = rig.job();
        rig.grid.offline = true;
        rig.answer(id, Ok(Outcome::Found(radio())));
        assert_eq!(error(&newer), NOT_CONNECTED);
        not_answered(&older);
        assert_eq!(take_refusals(), [format!("control: attach refused: {NOT_CONNECTED}")]);
        // One that is sent supersedes it.
        rig.grid.offline = false;
        let request = rig.attach("Objects/Radio", Some("Chest"));
        let newer = rig.with_item(request, &radio());
        assert_eq!(rig.calls(), [Call::Attach(radio(), 1)]);
        let reason = "superseded by a newer attach of the same item";
        assert_eq!(error(&older), reason);
        assert_eq!(take_refusals(), [format!("control: attach refused: {reason}")]);
        not_answered(&newer);
        assert!(rig.sim_attached(&radio(), 1));
        assert!(ok(&newer).unwrap().ends_with("is attached to Chest"));
        assert_eq!(take_refusals(), [] as [String; 0]);
    }

    #[test]
    fn attaches_of_different_items_are_each_answered_by_their_own_object() {
        for radio_first in [true, false] {
            let mut rig = Rig::new();
            let request = rig.attach("Objects/Radio", None);
            let for_radio = rig.with_item(request, &radio());
            let request = rig.attach("Objects/Hat", None);
            let for_hat = rig.with_item(request, &hat());
            let shown = match radio_first {
                true => [(radio(), 5, &for_radio, "Left Hand"), (hat(), 2, &for_hat, "Skull")],
                false => [(hat(), 2, &for_hat, "Skull"), (radio(), 5, &for_radio, "Left Hand")],
            };
            not_answered(shown[1].2);
            for (item, point, answer, on) in shown {
                assert!(rig.sim_attached(&item, point));
                assert_eq!(ok(answer), Some(format!("{} is attached to {on}", item.show())));
            }
        }
    }

    #[test]
    fn what_the_simulator_says_reaches_every_attach_that_waits_and_no_later_one() {
        let mut rig = Rig::new();
        let request = rig.attach("Objects/Radio", None);
        let for_radio = rig.with_item(request, &radio());
        let request = rig.attach("Objects/Hat", None);
        let for_hat = rig.with_item(request, &hat());
        rig.commands.alert("Too many attachments");
        let request = rig.attach("Objects/Watch", None);
        let for_watch = rig.with_item(request, &watch());
        for item in [radio(), hat(), watch()] {
            rig.commands.attach_failed(item.id);
        }
        assert!(error(&for_radio).ends_with("; it said: Too many attachments"));
        assert!(error(&for_hat).ends_with("; it said: Too many attachments"));
        let reason = error(&for_watch);
        assert!(
            reason.contains("did not attach \"Watch\"") && !reason.contains("it said"),
            "{reason}"
        );
    }

    // ------------------------------------------- the wait for objects to go

    #[test]
    fn a_detach_of_a_point_names_its_objects_in_the_order_they_went() {
        for watch_first in [true, false] {
            let mut rig = Rig::new();
            rig.grid.attached = vec![(watch().id, 5), (radio().id, 5)];
            let answer = rig.command(Request::Detach("Left Hand".into()));
            let (id, _) = rig.job();
            rig.answer(id, Ok(Outcome::Items(vec![watch(), radio()])));
            assert_eq!(rig.calls(), [Call::Detach(watch().id), Call::Detach(radio().id)]);
            let went = match watch_first {
                true => [watch(), radio()],
                false => [radio(), watch()],
            };
            assert!(rig.sim_detached(&went[0]));
            not_answered(&answer);
            assert!(rig.sim_detached(&went[1]));
            assert_eq!(ok(&answer), Some(format!("detached {}", names(&went))));
        }
    }

    #[test]
    fn two_detaches_of_one_object_are_both_answered_when_it_goes() {
        let mut rig = Rig::new();
        rig.grid.outfit = true;
        rig.grid.attached = vec![(radio().id, 5)];
        let first = rig.with_item(Request::Detach("Objects/Radio".into()), &radio());
        let second = rig.with_item(Request::Detach(radio().id.to_string()), &radio());
        assert_eq!(rig.calls(), [Call::Detach(radio().id), Call::Detach(radio().id)]);
        not_answered(&first);
        assert!(rig.sim_detached(&radio()));
        for answer in [&first, &second] {
            assert_eq!(ok(answer), Some(format!("detached {}", radio().show())));
        }
        // Its link is taken out of the Current Outfit folder once.
        assert_eq!(rig.job().1, What::Unlink(radio().id));
    }

    #[test]
    fn what_stays_on_a_point_is_told_the_operator_and_not_a_sender_of_rlv_commands() {
        let child = Uuid::from_bytes([0xC1; 16]);
        for origin in [Origin::Operator, Origin::Rlv(Who::Object(other_object()))] {
            let mut rig = Rig::new();
            rig.grid.attached = vec![(cuff().id, 5), (watch().id, 5)];
            rig.grid.worn = vec![(collar(), cuff().id), (child, cuff().id)];
            rig.hold_as(Who::Object(child), "Cuff", "detach");
            let answer = rig.command_of(origin, Request::Detach("left hand".into()));
            let (id, _) = rig.job();
            rig.answer(id, Ok(Outcome::Items(vec![cuff(), watch()])));
            assert_eq!(rig.calls(), [Call::Detach(watch().id)]);
            assert!(rig.sim_detached(&watch()));
            match origin {
                Origin::Operator => {
                    let reason = error(&answer);
                    assert!(
                        reason.starts_with(&format!("detached {}; ", watch().show()))
                            && reason.contains("\"Cuff\"")
                            && reason.contains("stayed on: refused by RLV: detach"),
                        "{reason}"
                    );
                }
                _ => assert_eq!(ok(&answer), Some(format!("detached {}", watch().show()))),
            }
        }
    }

    // ------------------------------------------- the teleport of a landmark

    #[test]
    fn a_tplm_takes_the_teleport_once_its_landmark_is_found() {
        let mut rig = Rig::new();
        take_refusals();
        let tplm = rig.command(Request::Tplm("Landmarks/Club entrance".into()));
        let (id, _) = rig.job();
        let tp = rig.tp(&["128", "128", "25", "Elsewhere"]);
        assert_eq!(rig.calls(), [Call::Teleport("Elsewhere".into(), [128.0, 128.0, 25.0])]);
        not_answered(&tp);
        rig.answer(id, Ok(Outcome::Found(club())));
        assert_eq!(rig.calls(), [Call::Landmark(club().asset_id)]);
        let reason = "superseded by a newer teleport";
        assert_eq!(error(&tp), reason);
        assert_eq!(take_refusals(), [format!("control: tp refused: {reason}")]);
        not_answered(&tplm);
        rig.commands.arrived("Blue Lagoon");
        assert_eq!(ok(&tplm), Some("arrived in Blue Lagoon".to_string()));
    }

    // ------------------------------------- the seven commands that ask it

    /// The commands that ask the inventory, in this order: `inventory`,
    /// `attach`, `wear`, `detach`, `anim`, `sound` and `tplm`.
    fn the_seven() -> Vec<Request> {
        vec![
            Request::Inventory(vec![]),
            Request::Attach {
                item: "Objects/Radio".into(),
                part: Some("Left Hand".into()),
            },
            Request::Wear("Objects/Hat".into()),
            Request::Detach("Objects/Watch".into()),
            anim(false, "Animations/Dance"),
            Request::Sound("Sounds/Bell".into()),
            Request::Tplm("Landmarks/Club entrance".into()),
        ]
    }

    #[test]
    fn the_seven_commands_end_with_the_session_at_each_of_their_waits() {
        // At the job, all seven.
        let mut rig = Rig::new();
        rig.grid.attached = vec![(watch().id, 5)];
        let answers: Vec<_> = the_seven().into_iter().map(|request| rig.command(request)).collect();
        assert_eq!(rig.grid.jobs.len(), 7);
        assert_eq!(rig.commands.tasks.len(), 7);
        rig.commands.session_lost();
        for answer in &answers {
            assert_eq!(answered_once(answer), Response::Error("the session was lost".into()));
        }
        assert!(rig.nothing_waits());
        assert_eq!(rig.commands.next_deadline(), None);
        assert_eq!(rig.calls(), []);

        // At each later wait: the second job of `wear` and of `detach`,
        // the object of `attach` and `wear`, the objects of `detach` of
        // an item and of a point, and the teleport of `tplm`.
        let mut rig = Rig::new();
        rig.grid.outfit = true;
        rig.grid.attached = vec![(watch().id, 5), (badge().id, 1)];
        let mut answers = Vec::new();
        for (request, found) in [
            (Request::Wear("Clothing/Blue shirt".into()), Outcome::Found(shirt())),
            (Request::Detach("Clothing/Blue shirt".into()), Outcome::Found(shirt())),
            (rig.attach("Objects/Radio", None), Outcome::Found(radio())),
            (Request::Wear("Objects/Hat".into()), Outcome::Found(hat())),
            (Request::Detach("Objects/Watch".into()), Outcome::Found(watch())),
            (Request::Detach("Chest".into()), Outcome::Items(vec![badge()])),
            (Request::Tplm("Landmarks/Club entrance".into()), Outcome::Found(club())),
        ] {
            answers.push(rig.command(request));
            let (id, _) = rig.job();
            rig.answer(id, Ok(found));
            rig.grid.jobs.clear();
        }
        assert_eq!(rig.calls().len(), 5);
        assert_eq!(rig.commands.tasks.len(), 7);
        rig.commands.session_lost();
        for answer in &answers {
            assert_eq!(answered_once(answer), Response::Error("the session was lost".into()));
        }
        assert!(rig.nothing_waits());
        assert_eq!(rig.commands.next_deadline(), None);
        assert_eq!(rig.calls(), []);
    }

    #[test]
    fn the_seven_commands_answered_last_first_get_each_its_own_answer() {
        let mut rig = Rig::new();
        rig.grid.attached = vec![(watch().id, 5)];
        let answers: Vec<_> = the_seven().into_iter().map(|request| rig.command(request)).collect();
        let jobs = std::mem::take(&mut rig.grid.jobs);
        assert_eq!(jobs.len(), 7);
        let found = [
            Outcome::Listed(vec![entry(&radio(), "Objects/Radio")]),
            Outcome::Found(radio()),
            Outcome::Found(hat()),
            Outcome::Found(watch()),
            Outcome::Found(dance()),
            Outcome::Found(bell()),
            Outcome::Found(club()),
        ];
        for ((id, _, _), found) in jobs.into_iter().zip(found).rev() {
            rig.answer(id, Ok(found));
        }
        assert_eq!(
            rig.calls(),
            [
                Call::Landmark(club().asset_id),
                Call::Sound(bell().asset_id),
                Call::Animate(dance().asset_id, true),
                Call::Detach(watch().id),
                Call::Attach(hat(), 0),
                Call::Attach(radio(), 5),
            ]
        );
        assert!(rig.sim_attached(&radio(), 5));
        assert!(rig.sim_attached(&hat(), 2));
        assert!(rig.sim_detached(&watch()));
        rig.commands.arrived("Blue Lagoon");
        let [inventory, attach, wear, detach, anim, sound, tplm] = &answers[..] else {
            panic!("seven answers");
        };
        let listed = format!("{}\tobject\tLeft Hand\t-\tObjects/Radio\t-", radio().id);
        assert_eq!(answered_once(inventory), Response::Ok(Some(listed)));
        let on = |item: Item, point: &str| Response::Ok(Some(format!("{} is attached to {point}", item.show())));
        assert_eq!(answered_once(attach), on(radio(), "Left Hand"));
        assert_eq!(answered_once(wear), on(hat(), "Skull"));
        assert_eq!(answered_once(detach), Response::Ok(Some(format!("detached {}", watch().show()))));
        assert_eq!(answered_once(anim), Response::Ok(Some(format!("playing {}", dance().show()))));
        assert_eq!(answered_once(sound), Response::Ok(Some(format!("played {}", bell().show()))));
        assert_eq!(answered_once(tplm), Response::Ok(Some("arrived in Blue Lagoon".into())));
        assert!(rig.nothing_waits());
        assert_eq!(rig.commands.next_deadline(), None);
    }

    // ------------------------------------- the four commands that look

    impl Rig {
        /// Among `among_avatars()`, with a bench of Jane's 3 metres away
        /// and a lamp of John's 10 metres away, and Jane and John for
        /// friends; nobody named.
        fn among_everyone() -> Rig {
            let mut rig = Rig::among_avatars();
            rig.grid.sightings = vec![seen(2, 10.0, Some(("Lamp", john()))), seen(1, 3.0, Some(("Bench", jane())))];
            rig.grid.friends = Friends::new(&[(jane(), SEE_ONLINE), (john(), SEE_ONLINE)]);
            rig
        }

        /// The same with everyone named.
        fn among_everyone_named() -> Rig {
            let mut rig = Rig::among_everyone();
            rig.name_all();
            rig.told();
            rig
        }
    }

    /// The answers of the eight commands of `the_eight`, by kind.
    struct Eight {
        near: Receiver<Response>,
        far: Receiver<Response>,
        avatars: Receiver<Response>,
        chat: Receiver<Response>,
        friends: [Receiver<Response>; 2],
        janes: Receiver<Response>,
        johns: Receiver<Response>,
    }

    /// Two object scans, two `scan avatars`, two `friends` and two
    /// `profile`, given in a mixed order: Jane's profile by her name,
    /// `scan 5`, `scan avatars` of a sender of RLV commands (so that its
    /// lines tell from the object scans'), `friends`, John's profile by
    /// his UUID, `scan 20`, that sender's `scan avatars chat`, `friends`.
    /// Jane's name is found after all eight were given, and both profiles
    /// have come.
    fn the_eight(rig: &mut Rig) -> Eight {
        let rlv = Origin::Rlv(Who::Object(collar()));
        let janes = rig.profile("Jane Doe");
        let query = rig.lookup("jane doe");
        let near = rig.scan_for(&["5"]);
        let avatars = rig.command_of(rlv, Request::Scan(vec!["avatars".into()]));
        let first = rig.friends();
        let johns = rig.profile(&john().to_string());
        let far = rig.scan_for(&["20"]);
        let chat = rig.command_of(rlv, Request::Scan(vec!["avatars".into(), "chat".into()]));
        let second = rig.friends();
        rig.found(query, &jane_found());
        assert_eq!(
            rig.calls(),
            [
                Call::Reach(Some(5.0)),
                Call::Profile(john()),
                Call::Reach(Some(20.0)),
                Call::Profile(jane()),
            ]
        );
        rig.commands.profile_received(janes_profile(true));
        rig.commands.profile_received(with_id(janes_profile(false), john()));
        rig.told();
        take_refusals();
        Eight {
            near,
            far,
            avatars,
            chat,
            friends: [first, second],
            janes,
            johns,
        }
    }

    #[test]
    fn one_look_answers_the_four_kinds_in_the_order_of_their_tables() {
        let mut rig = Rig::among_everyone_named();
        let eight = the_eight(&mut rig);
        rig.look();
        let (jane, john) = (jane(), john());
        assert_eq!(
            rig.told(),
            [
                "control: scan 5: 1 listed within 5 m".to_string(),
                "control: scan 20: 2 listed within 20 m".into(),
                "rlv: scan avatars: 3 listed".into(),
                "rlv: scan avatars chat: 2 listed".into(),
                "control: friends: 2 listed, 0 online".into(),
                "control: friends: 2 listed, 0 online".into(),
                // John's entered its wait first: Jane's waited for her name.
                format!("control: profile of John Roe <{john}>"),
                format!("control: profile of Jane Doe <{jane}>"),
            ]
        );
        assert_eq!(listed(&eight.near), ["Bench"]);
        assert_eq!(listed(&eight.far), ["Bench", "Lamp"]);
        assert_eq!(lines(&eight.avatars).len(), 3);
        assert_eq!(lines(&eight.chat).len(), 2);
        for friends in &eight.friends {
            assert_eq!(lines(friends).len(), 2);
        }
        assert!(text(&eight.janes).contains("\nname: Jane Doe\n"));
        assert!(text(&eight.johns).contains("\nname: John Roe\n"));
        assert_eq!(take_refusals(), [] as [String; 0]);
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn a_change_of_simulator_and_a_lost_session_refuse_the_four_kinds_in_that_order() {
        // A change of simulator: the scans and the profiles.
        let mut rig = Rig::among_everyone_named();
        let eight = the_eight(&mut rig);
        rig.commands.simulator_changed();
        let left = "the avatar left the region";
        assert_eq!(
            take_refusals(),
            [
                format!("control: scan refused: {left}"),
                format!("control: scan refused: {left}"),
                format!("rlv: scan refused: {left}"),
                format!("rlv: scan refused: {left}"),
                format!("control: profile refused: {left}"),
                format!("control: profile refused: {left}"),
            ]
        );
        for answer in [&eight.near, &eight.far, &eight.avatars, &eight.chat, &eight.janes, &eight.johns] {
            assert_eq!(answered_once(answer), Response::Error(left.into()));
        }
        for friends in &eight.friends {
            assert!(friends.try_recv().is_err(), "a friends outlasts a change of simulator");
        }
        assert_eq!(rig.told(), [] as [String; 0]);

        // A lost session: all of them, `friends` last.
        let mut rig = Rig::among_everyone_named();
        let eight = the_eight(&mut rig);
        rig.commands.session_lost();
        let lost = "the session was lost";
        assert_eq!(
            take_refusals(),
            [
                format!("control: scan refused: {lost}"),
                format!("control: scan refused: {lost}"),
                format!("rlv: scan refused: {lost}"),
                format!("rlv: scan refused: {lost}"),
                format!("control: profile refused: {lost}"),
                format!("control: profile refused: {lost}"),
                format!("control: friends refused: {lost}"),
                format!("control: friends refused: {lost}"),
            ]
        );
        let [first, second] = &eight.friends;
        for answer in [
            &eight.near,
            &eight.far,
            &eight.avatars,
            &eight.chat,
            &eight.janes,
            &eight.johns,
            first,
            second,
        ] {
            assert_eq!(answered_once(answer), Response::Error(lost.into()));
        }
        assert_eq!(rig.told(), [] as [String; 0]);
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn a_look_is_taken_at_the_poll_with_a_grid_and_by_nothing_else() {
        let mut rig = Rig::among_everyone_named();
        let scan = rig.scan_for(&["5"]);
        let avatars = rig.scan_for(&["avatars"]);
        let friends = rig.friends();
        let profile = rig.profile(&jane().to_string());
        rig.commands.profile_received(janes_profile(true));
        rig.calls();
        let due = rig.now;
        assert_eq!(rig.commands.next_deadline(), Some(due));
        // Everything is known, and nothing is answered.
        rig.commands.tick(due);
        rig.commands.scans_due(None::<&mut FakeGrid>, due);
        for answer in [&scan, &avatars, &friends, &profile] {
            assert!(answer.try_recv().is_err());
        }
        assert_eq!(rig.told(), [] as [String; 0]);
        assert_eq!(rig.commands.next_deadline(), Some(due));
        rig.look();
        assert_eq!(listed(&scan), ["Bench"]);
        assert_eq!(lines(&avatars).len(), 3);
        assert_eq!(lines(&friends).len(), 2);
        assert!(text(&profile).contains("\nname: Jane Doe\n"));
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn a_command_given_while_another_waits_has_both_looked_at_at_once() {
        let mut rig = Rig::among_everyone();
        let scan = rig.scan_for(&["20"]);
        rig.look();
        assert_eq!(rig.lookups(), [jane(), john()]);
        assert_eq!(rig.commands.next_deadline(), Some(rig.now + SCAN_POLL));
        rig.named_by_the_grid(&[names_of(jane(), "Jane Doe"), names_of(john(), "John Roe")], &[]);
        // Less than a quarter of a second after the last look.
        rig.now += Duration::from_millis(100);
        let friends = rig.friends();
        assert_eq!(rig.commands.next_deadline(), Some(rig.now));
        rig.look();
        assert_eq!(listed(&scan), ["Bench", "Lamp"]);
        assert_eq!(lines(&friends).len(), 2);
        assert_eq!(
            rig.told(),
            ["control: scan 20: 2 listed within 20 m", "control: friends: 2 listed, 0 online"]
        );
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn the_next_look_is_named_while_a_command_waits_and_none_after() {
        type Begin = fn(&mut Rig) -> Receiver<Response>;
        type Complete = fn(&mut Rig);
        let kinds: [(Begin, Complete); 4] = [
            (
                |rig| rig.scan_for(&["5"]),
                |rig| rig.named_by_the_grid(&[names_of(jane(), "Jane Doe")], &[]),
            ),
            (|rig| rig.scan_for(&["avatars", "chat"]), |rig| rig.name_all()),
            (|rig| rig.friends(), |rig| rig.name_all()),
            (
                |rig| rig.profile(&jane().to_string()),
                |rig| {
                    rig.name_all();
                    rig.commands.profile_received(janes_profile(true));
                },
            ),
        ];
        for (begin, complete) in kinds {
            let mut rig = Rig::among_everyone();
            let answer = begin(&mut rig);
            rig.look();
            assert!(answer.try_recv().is_err());
            assert_eq!(rig.commands.next_deadline(), Some(rig.now + SCAN_POLL));
            rig.now += SCAN_POLL;
            rig.look();
            assert_eq!(rig.commands.next_deadline(), Some(rig.now + SCAN_POLL));
            complete(&mut rig);
            rig.now += SCAN_POLL;
            rig.look();
            assert!(matches!(answer.try_recv(), Ok(Response::Ok(_))));
            assert_eq!(rig.commands.next_deadline(), None);
        }
    }

    #[test]
    fn a_name_the_service_did_not_give_is_asked_again_once_nothing_waits() {
        let mut rig = Rig::among_everyone();
        rig.grid.avatars = vec![avatar(jane(), 105.0, 100.0, Some(25.0))];
        rig.grid.avatars_known = false;
        let friends = rig.friends();
        let avatars = rig.scan_for(&["avatars"]);
        rig.look();
        assert_eq!(rig.lookups(), [jane(), john()]);
        // The service does not know John.
        rig.named_by_the_grid(&[names_of(jane(), "Jane Doe")], &[john()]);
        rig.now += SCAN_POLL;
        rig.look();
        let johns = |answer: &Receiver<Response>| lines(answer).into_iter().find(|line| line[0] == john().to_string()).unwrap();
        assert_eq!(johns(&friends)[2], "?");
        assert!(avatars.try_recv().is_err(), "it waits for the simulator's list");
        // Not asked again while a command waits.
        let again = rig.friends();
        rig.look();
        assert_eq!(johns(&again)[2], "?");
        assert_eq!(rig.lookups(), Vec::<Uuid>::new());
        // Nothing waits after this look.
        rig.grid.avatars_known = true;
        rig.now += SCAN_POLL;
        rig.look();
        assert_eq!(lines(&avatars).len(), 1);
        assert_eq!(rig.commands.next_deadline(), None);
        // The next listing asks for him again.
        let last = rig.friends();
        rig.look();
        assert_eq!(rig.lookups(), [john()]);
        assert!(last.try_recv().is_err());
    }

    #[test]
    fn a_scan_avatars_looked_at_without_a_position_is_refused_and_no_other_command() {
        let mut rig = Rig::among_everyone_named();
        let profile = rig.profile(&jane().to_string());
        rig.commands.profile_received(janes_profile(true));
        let friends = rig.friends();
        let avatars = rig.scan_for(&["avatars"]);
        take_refusals();
        rig.grid.position = None;
        rig.look();
        assert_eq!(answered_once(&avatars), Response::Error(NOT_CONNECTED.into()));
        assert_eq!(take_refusals(), [format!("control: scan refused: {NOT_CONNECTED}")]);
        assert_eq!(lines(&friends).len(), 2);
        assert!(text(&profile).contains("\nname: Jane Doe\n"));
        assert_eq!(
            rig.told(),
            [
                "control: friends: 2 listed, 0 online".to_string(),
                format!("control: profile of Jane Doe <{}>", jane())
            ]
        );
        assert_eq!(rig.commands.next_deadline(), None);
    }

    #[test]
    fn a_profile_the_grid_has_none_of_is_refused_at_once_unless_it_has_come() {
        let mut rig = Rig::among_everyone_named();
        let first = rig.profile(&jane().to_string());
        rig.commands.profile_received(janes_profile(true));
        let second = rig.profile(&jane().to_string());
        let johns = rig.profile(&john().to_string());
        take_refusals();
        let reason = format!("the grid knows no avatar {}", jane());
        rig.commands.profile_failed(jane(), &reason);
        // In the call that says so, without a look.
        assert_eq!(answered_once(&second), Response::Error(reason.clone()));
        assert_eq!(take_refusals(), [format!("control: profile refused: {reason}")]);
        assert!(first.try_recv().is_err() && johns.try_recv().is_err());
        rig.look();
        assert!(text(&first).contains("\nname: Jane Doe\n"));
        assert!(johns.try_recv().is_err());
        assert_eq!(rig.told(), [format!("control: profile of Jane Doe <{}>", jane())]);
    }

    #[test]
    fn each_of_the_four_ends_with_the_session_before_its_first_look_and_after_one() {
        type Begin = fn(&mut Rig) -> Receiver<Response>;
        let lost = "the session was lost";
        let kinds: [(Begin, &str); 4] = [
            (|rig| rig.scan_for(&["5"]), "control: scan refused"),
            (|rig| rig.scan_for(&["avatars"]), "control: scan refused"),
            (|rig| rig.friends(), "control: friends refused"),
            (|rig| rig.profile(&jane().to_string()), "control: profile refused"),
        ];
        for (begin, line) in kinds {
            for looked in [false, true] {
                let mut rig = Rig::among_everyone();
                let answer = begin(&mut rig);
                if looked {
                    rig.look();
                    assert!(answer.try_recv().is_err());
                }
                rig.told();
                take_refusals();
                rig.commands.session_lost();
                assert_eq!(answered_once(&answer), Response::Error(lost.into()));
                assert_eq!(take_refusals(), [format!("{line}: {lost}")]);
                assert_eq!(rig.commands.next_deadline(), None);
                // A name, a profile or a look that comes later is nobody's.
                rig.name_all();
                rig.commands.profile_received(janes_profile(true));
                rig.now += SCAN_POLL;
                rig.look();
                assert_eq!((rig.told(), take_refusals()), (vec![], vec![]));
                assert_eq!(rig.commands.next_deadline(), None);
            }
        }
    }

    #[test]
    fn a_handlers_scans_friends_and_profiles_are_written_as_found() {
        let handler = Origin::Handler(Standing::Held);
        // An object scan: written as the handler's, answered or refused.
        let mut rig = Rig::among_everyone_named();
        let answer = rig.command_of(handler, Request::Scan(vec!["5".into()]));
        rig.look();
        assert_eq!(listed(&answer), ["Bench"]);
        assert_eq!(rig.told(), ["handler: scan 5: 1 listed within 5 m"]);
        take_refusals();
        let answer = rig.command_of(handler, Request::Scan(vec![]));
        rig.commands.simulator_changed();
        assert_eq!(error(&answer), "the avatar left the region");
        assert_eq!(take_refusals(), ["handler: scan refused: the avatar left the region"]);
        let answer = rig.command_of(handler, Request::Scan(vec![]));
        rig.commands.session_lost();
        assert_eq!(error(&answer), "the session was lost");
        assert_eq!(take_refusals(), ["handler: scan refused: the session was lost"]);
        assert_eq!(rig.told(), [] as [String; 0]);

        // A `scan avatars` and a `friends`, of a handler and of the page:
        // nothing, however they end.
        let avatars = || Request::Scan(vec!["avatars".into()]);
        for origin in [handler, Origin::Page] {
            let mut rig = Rig::among_everyone_named();
            let listing = rig.command_of(origin, avatars());
            let friends = rig.command_of(origin, Request::Friends);
            rig.look();
            assert_eq!((lines(&listing).len(), lines(&friends).len()), (3, 2));
            let leaving = rig.command_of(origin, avatars());
            let staying = rig.command_of(origin, Request::Friends);
            rig.commands.simulator_changed();
            assert_eq!(error(&leaving), "the avatar left the region");
            let losing = rig.command_of(origin, avatars());
            rig.commands.session_lost();
            assert_eq!(error(&staying), "the session was lost");
            assert_eq!(error(&losing), "the session was lost");
            rig.grid.offline = true;
            assert_eq!(error(&rig.command_of(origin, avatars())), NOT_CONNECTED);
            assert_eq!(error(&rig.command_of(origin, Request::Friends)), NOT_CONNECTED);
            assert_eq!((rig.told(), take_refusals()), (vec![], vec![]), "{origin:?}");
        }

        // A `profile`: nothing for a name nobody has, and the operator's
        // lines once its avatar is known.
        let mut rig = Rig::among_everyone_named();
        let who = format!("Jane Doe <{}>", jane());
        let answer = rig.command_of(handler, Request::Profile("Nobody Here".into()));
        let query = rig.lookup("nobody here");
        rig.found(query, &[]);
        assert!(error(&answer).contains("\"Nobody Here\""));
        assert_eq!(take_refusals(), [] as [String; 0]);
        let profile = || Request::Profile(jane().to_string());
        let answer = rig.command_of(handler, profile());
        rig.commands.profile_received(janes_profile(true));
        rig.look();
        assert!(text(&answer).contains("\nname: Jane Doe\n"));
        assert_eq!(rig.told(), [format!("control: profile of {who}")]);
        let answer = rig.command_of(handler, profile());
        let reason = format!("the grid knows no avatar {}", jane());
        rig.commands.profile_failed(jane(), &reason);
        assert_eq!(error(&answer), reason);
        let answer = rig.command_of(handler, profile());
        rig.now += LOOKUP_LIMIT;
        rig.look();
        let late = format!("the grid did not answer for the profile of {who} within 10 s");
        assert_eq!(error(&answer), late);
        let answer = rig.command_of(handler, profile());
        rig.commands.simulator_changed();
        assert_eq!(error(&answer), "the avatar left the region");
        let answer = rig.command_of(handler, profile());
        rig.commands.session_lost();
        assert_eq!(error(&answer), "the session was lost");
        assert_eq!(
            take_refusals(),
            [
                format!("control: profile refused: {reason}"),
                format!("control: profile refused: {late}"),
                "control: profile refused: the avatar left the region".to_string(),
                "control: profile refused: the session was lost".to_string(),
            ]
        );
        assert_eq!(rig.told(), [] as [String; 0]);
    }

    #[test]
    fn a_command_stays_whose_it_is_across_its_wait() {
        let mut rig = Rig::new();
        rig.grid.sightings = vec![seen(2, 10.0, None), seen(1, 3.0, Some(("Bench", jane())))];
        rig.hold(&["shownames"]);
        let operators = rig.scan_for(&["20"]);
        let exempt = rig.exempt(Request::Scan(vec!["20".into()]));
        rig.look();
        // Only the exempt one asks for a name.
        assert_eq!(rig.lookups(), [jane()]);
        assert!(operators.try_recv().is_err() && exempt.try_recv().is_err());
        // An operator's command between two looks.
        assert_eq!(rig.say("hello").try_recv(), Ok(Response::Ok(None)));
        rig.name_object(2, "Lamp", jane());
        rig.named_by_the_grid(&[names_of(jane(), "Jane Doe")], &[]);
        rig.now += SCAN_POLL;
        rig.look();
        let owners =
            |answer: &Receiver<Response>| -> Vec<Vec<String>> { lines(answer).into_iter().map(|line| line[3..5].to_vec()).collect() };
        assert_eq!(owners(&operators), [["?", "?"], ["?", "?"]]);
        let janes = [jane().to_string(), "Jane Doe".to_string()];
        assert_eq!(owners(&exempt), [janes.clone(), janes]);

        // A restriction that comes while a `scan avatars` waits.
        let mut rig = Rig::among_avatars();
        let answer = rig.scan_for(&["avatars", "chat"]);
        rig.look();
        assert_eq!(rig.lookups(), [jane(), john()]);
        rig.hold(&["shownames"]);
        rig.name_all();
        rig.now += SCAN_POLL;
        rig.look();
        assert_eq!(
            lines(&answer),
            [vec!["?", "5.0", "105,100,25", "?", "?"], vec!["?", "15.0", "100,115,25", "?", "?"]]
        );
    }

    #[test]
    fn a_profile_by_a_name_found_late_is_given_up_on_ten_seconds_after_it() {
        let mut rig = Rig::among_everyone_named();
        let start = rig.now;
        let answer = rig.profile("Jane Doe");
        let query = rig.lookup("jane doe");
        rig.now = start + Duration::from_secs(4);
        rig.found(query, &jane_found());
        assert_eq!(rig.calls(), [Call::Profile(jane())]);
        rig.now = start + Duration::from_secs(14) - SCAN_POLL;
        rig.look();
        assert!(answer.try_recv().is_err());
        rig.now = start + Duration::from_secs(14);
        rig.look();
        assert_eq!(
            error(&answer),
            format!("the grid did not answer for the profile of Jane Doe <{}> within 10 s", jane())
        );
    }

    #[test]
    fn a_profile_that_arrives_answers_at_the_next_look_every_command_of_its_avatar() {
        let mut rig = Rig::among_everyone_named();
        let first = rig.profile(&jane().to_string());
        let johns = rig.profile(&john().to_string());
        let second = rig.profile(&jane().to_string());
        rig.commands.profile_received(janes_profile(true));
        assert!(first.try_recv().is_err() && second.try_recv().is_err());
        assert_eq!(rig.told(), [] as [String; 0]);
        rig.look();
        assert!(text(&first).contains("\nname: Jane Doe\n"));
        assert!(text(&second).contains("\nname: Jane Doe\n"));
        assert!(johns.try_recv().is_err());
        let line = format!("control: profile of Jane Doe <{}>", jane());
        assert_eq!(rig.told(), [line.clone(), line]);
        assert_eq!(rig.commands.next_deadline(), Some(rig.now + SCAN_POLL));
    }

    #[test]
    fn a_profile_that_has_come_is_answered_with_the_names_or_at_its_deadline() {
        let mut rig = Rig::new();
        let answer = rig.profile(&jane().to_string());
        rig.commands.profile_received(janes_profile(true));
        rig.look();
        assert!(answer.try_recv().is_err());
        assert_eq!(rig.lookups(), [jane()]);
        rig.named_by_the_grid(&[names_of(jane(), "Jane Doe")], &[]);
        rig.now += SCAN_POLL;
        rig.look();
        assert!(text(&answer).contains("\nname: Jane Doe\n"));

        // Without them.
        let start = rig.now;
        let answer = rig.profile(&john().to_string());
        rig.commands.profile_received(with_id(janes_profile(true), john()));
        rig.look();
        assert_eq!(rig.lookups(), [john()]);
        rig.now = start + LOOKUP_LIMIT - SCAN_POLL;
        rig.look();
        assert!(answer.try_recv().is_err());
        rig.now = start + LOOKUP_LIMIT;
        rig.look();
        let text = text(&answer);
        assert!(
            text.starts_with(&format!("id: {}\nonline: yes\n", john())) && !text.contains("name:"),
            "{text}"
        );
    }

    #[test]
    fn one_look_asks_for_what_each_command_lacks_and_for_each_name_once() {
        let mut rig = Rig::new();
        rig.grid.sightings = vec![
            seen(1, 3.0, None),
            seen(2, 10.0, None),
            seen(3, 4.0, Some(("Table", jane()))),
            seen(4, 15.0, Some(("Lamp", john()))),
        ];
        let near = rig.scan_for(&["5"]);
        let far = rig.scan_for(&["20"]);
        assert_eq!(rig.calls(), [Call::Reach(Some(5.0)), Call::Reach(Some(20.0))]);
        rig.look();
        assert_eq!(rig.calls(), [Call::Properties(vec![1]), Call::Properties(vec![1, 2])]);
        assert_eq!(rig.commands.take_name_lookups(), [jane(), john()]);
        assert!(near.try_recv().is_err() && far.try_recv().is_err());

        let mut rig = Rig::friends_of(&[(jane(), SEE_ONLINE), (john(), SEE_ONLINE)], &[]);
        let first = rig.friends();
        let second = rig.friends();
        rig.look();
        assert_eq!(rig.lookups(), [jane(), john()]);
        rig.name_all();
        rig.now += SCAN_POLL;
        rig.look();
        assert_eq!((lines(&first).len(), lines(&second).len()), (2, 2));
        assert_eq!(rig.lookups(), Vec::<Uuid>::new());
    }

    impl Rig {
        /// No command waits as a task, for a name, or for a turn.
        fn nothing_looks(&self) -> bool {
            let commands = &self.commands;
            self.nothing_waits()
                && commands.scanning.is_empty()
                && commands.avatar_scans.is_empty()
                && commands.friend_lists.is_empty()
                && commands.profiles.is_empty()
        }

        /// `scan 5`, `scan avatars`, `friends` and Jane's `profile` by
        /// `jane`, as given.
        fn the_four(&mut self, jane: &str) -> [Receiver<Response>; 4] {
            [
                self.scan_for(&["5"]),
                self.scan_for(&["avatars"]),
                self.friends(),
                self.profile(jane),
            ]
        }
    }

    #[test]
    fn the_four_commands_end_with_the_session_at_each_of_their_waits() {
        let lost = Response::Error("the session was lost".into());
        // `profile` at the search for its name, the others before their
        // first look.
        let mut rig = Rig::among_everyone();
        let answers = rig.the_four("Jane Doe");
        assert!(matches!(&rig.calls()[..], [Call::Reach(Some(5.0)), Call::Find(_, name)] if name == "jane doe"));
        assert_eq!(rig.commands.tasks.len(), 4);
        rig.commands.session_lost();
        let [scan, avatars, friends, profile] = &answers;
        for answer in [scan, avatars, friends] {
            assert_eq!(answered_once(answer), lost);
        }
        assert_eq!(answered_once(profile), Response::Error(NOT_CONNECTED.into()));
        assert!(rig.nothing_looks());
        assert_eq!(rig.commands.next_deadline(), None);
        // Each before its first look, and after one.
        for looked in [false, true] {
            let mut rig = Rig::among_everyone();
            let answers = rig.the_four(&jane().to_string());
            if looked {
                rig.look();
            }
            assert_eq!(rig.commands.tasks.len(), 4);
            rig.commands.session_lost();
            for answer in &answers {
                assert_eq!(answered_once(answer), lost);
            }
            assert!(rig.nothing_looks());
            assert_eq!(rig.commands.next_deadline(), None);
        }
    }

    #[test]
    fn the_four_commands_wait_through_three_looks_and_one_answers_them() {
        let mut rig = Rig::among_everyone();
        let answers = rig.the_four(&jane().to_string());
        for _ in 0..3 {
            rig.look();
            assert!(answers.iter().all(|answer| answer.try_recv().is_err()));
            assert_eq!(rig.commands.tasks.len(), 4);
            rig.now += SCAN_POLL;
        }
        rig.commands.profile_received(janes_profile(true));
        rig.name_all();
        rig.look();
        let [scan, avatars, friends, profile] = &answers;
        assert!(matches!(answered_once(scan), Response::Ok(Some(text)) if text.ends_with("\tJane Doe\tBench\t")));
        assert!(matches!(answered_once(avatars), Response::Ok(Some(text)) if text.lines().count() == 3));
        assert!(matches!(answered_once(friends), Response::Ok(Some(text)) if text.lines().count() == 2));
        assert!(matches!(answered_once(profile), Response::Ok(Some(text)) if text.contains("\nname: Jane Doe\n")));
        assert!(rig.nothing_looks());
        assert_eq!(rig.commands.next_deadline(), None);
    }
}
