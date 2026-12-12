//! The events the bot hands to its handlers, and the values they carry.
//! A handler written in Rust gets an event as typed values (`Event`). For
//! the handlers the operator scripts there is, beside that, what a filter
//! reads: the types, the table of the events with their fields, how a
//! path such as `$ev.sender.person.uuid` is checked against the table and
//! walked over a value, the written forms of values, and equality.
//! Nothing here talks to the grid.

use crate::autoreply::{format_duration, parse_duration};
use crate::commands::{self, whom};
use crate::dialogs;
use crate::grouplog::{self, GroupMessage};
use crate::payments::MAX_AMOUNT;
use crate::perms;
use crate::persist::SitState;
use crate::rlv::Who;
use crate::txlog::{self, Transaction};
use crate::zones::{self, LocalTime, WEEKDAYS};
use russel_protocol::inventory;
use russel_protocol::names::{full_name, Names};
use russel_protocol::session::{Message, Source};
use russel_protocol::surroundings::{coordinate, Location, Sitting};
use russel_protocol::udp::messages::Vector3;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::fmt;
use std::sync::OnceLock;
use std::time::Duration;
use uuid::Uuid;

/// The rows of `ELEMENTS`: each type with the names of a list and of a
/// set of it.
macro_rules! elements {
    ($($ty:ident $name:literal),* $(,)?) => {
        [$((Type::$ty, concat!("list<", $name, ">"), concat!("set<", $name, ">"))),*]
    };
}

/// The type of a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    String,
    Int,
    /// A number of 32 bits that may have a fraction.
    Float,
    Bool,
    Uuid,
    Duration,
    /// A moment. It has no written form.
    Time,
    /// A value whose type is not given: it fits no argument.
    Any,
    /// `avatar`, `object`, `group` or `system`.
    EntityKind,
    /// `operator`, `handler`, `rlv` or `bot`.
    SentBy,
    Avatar,
    Object,
    Group,
    System,
    /// An `Avatar`, an `Object` or a `System`.
    Sender,
    /// An `Avatar` or a `Group`: who owns an object.
    Owner,
    /// An event as a whole, which `$ev` stands for.
    Event,
    /// A sum of L$, from 0 to `payments::MAX_AMOUNT`.
    Amount,
    /// A chat channel: a whole number of 32 bits with a sign.
    Channel,
    /// A kind of request as `perms` names it, or `multiple`.
    RequestKind,
    /// The type of an item or a folder, as `inventory` names it.
    ItemType,
    /// A kind of transaction, as `txlog` names it.
    TransactionKind,
    /// Something of the inventory, as far as an event tells of it.
    Item,
    Experience,
    /// A `request` event as a whole: the request `accept` and `decline`
    /// of an action take.
    Request,
    /// `buttons` or `text`: what a dialog asks for.
    DialogKind,
    /// A dialog: a `dialog` event as a whole, which `dialog answer` and
    /// `dialog ignore` of an action take, and the `dialog` of a
    /// `dialog_closed` event.
    Dialog,
    /// A position: metres east, north and up, each a `float`.
    Vector,
    /// `object`, `ground` or `none`: how the avatar sits.
    Sitting,
    /// `hud`, `worn`, `worn_by` or `in_world`: where an object is.
    Placement,
    /// Where the bot's avatar is and how it sits.
    AvatarState,
    /// A place in a region: the region's name, and metres east, north
    /// and up inside it.
    Location,
    /// `holding` or `manual`: whether the bot works towards the
    /// placement it holds.
    PlacementMode,
    /// `object`, `ground`, `stand` or `unchanged`: the held sit state.
    HeldSit,
    /// A moment as the calendar and the clock of one time zone show it,
    /// which `zone(ZONE)` after a `time` gives: read through its fields.
    LocalTime,
    /// `mon` to `sun`: a day of the week.
    Weekday,
    /// Values of one type, in order, a value as many times as it was
    /// added.
    List(&'static Type),
    /// Values of one type, each once, in the order they were first added.
    Set(&'static Type),
    /// A value the bot may have to look up first: one it has as the
    /// event fires, one it can ask the grid for, or none.
    Lazy(&'static Type),
}

/// One field of a record or of an event.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Field {
    pub name: &'static str,
    pub ty: Type,
    /// The union an event narrows this field from: its fields can still
    /// be read.
    pub of: Option<Type>,
    /// The field has no value at times.
    pub optional: bool,
}

const fn has(name: &'static str, ty: Type) -> Field {
    Field {
        name,
        ty,
        of: None,
        optional: false,
    }
}

const fn may(name: &'static str, ty: Type) -> Field {
    Field {
        name,
        ty,
        of: None,
        optional: true,
    }
}

const fn narrowed(name: &'static str, ty: Type, of: Type) -> Field {
    Field {
        name,
        ty,
        of: Some(of),
        optional: false,
    }
}

/// A narrowed field that has no value at times.
const fn narrowed_may(name: &'static str, ty: Type, of: Type) -> Field {
    Field {
        name,
        ty,
        of: Some(of),
        optional: true,
    }
}

const LAZY_STRING: Type = Type::Lazy(&Type::String);

const AVATAR: [Field; 3] = [has("uuid", Type::Uuid), may("name", LAZY_STRING), may("display_name", LAZY_STRING)];
const OBJECT: [Field; 6] = [
    may("uuid", Type::Uuid),
    has("name", Type::String),
    may("owner", Type::Lazy(&Type::Owner)),
    may("claimed_owner", Type::String),
    may("placement", Type::Lazy(&Type::Placement)),
    may("distance", Type::Lazy(&Type::Float)),
];
const GROUP: [Field; 2] = [has("uuid", Type::Uuid), may("name", LAZY_STRING)];
const SYSTEM: [Field; 1] = [has("name", Type::String)];
const ITEM: [Field; 3] = [may("uuid", Type::Uuid), has("name", Type::String), has("type", Type::ItemType)];
const EXPERIENCE: [Field; 2] = [has("uuid", Type::Uuid), may("name", LAZY_STRING)];
const VECTOR: [Field; 3] = [has("x", Type::Float), has("y", Type::Float), has("z", Type::Float)];
const AVATAR_STATE: [Field; 5] = [
    has("region", Type::String),
    may("position", Type::Vector),
    may("raw", Type::Vector),
    has("sitting", Type::Sitting),
    may("seat", Type::Object),
];
/// Flat, as `docs/objects.md` has it: no `Vector` under a field.
const LOCATION: [Field; 4] = [
    has("region", Type::String),
    has("x", Type::Float),
    has("y", Type::Float),
    has("z", Type::Float),
];
/// The parts of a moment in a time zone.
const LOCAL_TIME: [Field; 7] = [
    has("year", Type::Int),
    has("month", Type::Int),
    has("day", Type::Int),
    has("hour", Type::Int),
    has("minute", Type::Int),
    has("second", Type::Int),
    has("weekday", Type::Weekday),
];

/// The methods of a lazy value, as a path writes them.
pub const METHODS: [&str; 4] = ["quick()", "get()", "must()", "ready()"];

/// The method of a text: the text in lower case.
pub const LOWER: &str = "lower()";

/// The method of a list and a set: how many values it holds, an `int`.
pub const COUNT: &str = "count()";

/// A step of a path after its root: a field, or a method.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// A field, by its name.
    Field(String),
    /// `quick()`: a lazy value as it is ready, without a lookup.
    Quick,
    /// `get()`: a lazy value, looked up where it is not ready.
    Get,
    /// `must()`: as `get()`, and the event turned away where it does not
    /// come.
    Must,
    /// `ready()`: whether a lazy value is ready, a `bool`.
    Ready,
    /// `lower()`: a text in lower case.
    Lower,
    /// `count()`: how many values a list holds.
    Count,
    /// `zone(ZONE)`: a `time` in a time zone, with the zone as written.
    Zone(String),
    /// `into<T>()`: the value as one of the type T.
    Into(Type),
}

impl Step {
    /// A step of a field.
    pub fn field(name: &str) -> Step {
        Step::Field(name.to_string())
    }

    /// The method of this name, written without its brackets, that takes
    /// nothing between them.
    pub fn method(name: &str) -> Option<Step> {
        match name {
            "quick" => Some(Step::Quick),
            "get" => Some(Step::Get),
            "must" => Some(Step::Must),
            "ready" => Some(Step::Ready),
            "lower" => Some(Step::Lower),
            "count" => Some(Step::Count),
            _ => None,
        }
    }

    /// Whether this is a method of a lazy value.
    pub fn is_lazy_method(&self) -> bool {
        matches!(self, Step::Quick | Step::Get | Step::Must | Step::Ready)
    }

    /// Whether this is a method that has nothing between its brackets:
    /// one of a lazy value, `lower()` or `count()`. `zone(ZONE)` is
    /// none.
    pub fn is_method(&self) -> bool {
        self.is_lazy_method() || matches!(self, Step::Lower | Step::Count)
    }
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Step::Field(name) => f.write_str(name),
            Step::Quick => f.write_str("quick()"),
            Step::Get => f.write_str("get()"),
            Step::Must => f.write_str("must()"),
            Step::Ready => f.write_str("ready()"),
            Step::Lower => f.write_str(LOWER),
            Step::Count => f.write_str(COUNT),
            Step::Zone(zone) => write!(f, "zone({zone})"),
            Step::Into(ty) => write!(f, "into<{}>()", ty.name()),
        }
    }
}

/// What a path is given as: steps, or the names of fields.
pub trait AsStep {
    fn as_step(&self) -> Step;
}

impl AsStep for Step {
    fn as_step(&self) -> Step {
        self.clone()
    }
}

impl AsStep for String {
    fn as_step(&self) -> Step {
        Step::Field(self.clone())
    }
}

impl AsStep for &str {
    fn as_step(&self) -> Step {
        Step::field(self)
    }
}

/// A path as it is written, its steps joined by `.`.
pub fn show_path(path: &[Step]) -> String {
    path.iter().map(Step::to_string).collect::<Vec<_>>().join(".")
}

/// The methods in words, as an error lists them: those of a lazy value,
/// that of a text and that of a list.
pub const METHOD_NAMES: &str = "`quick()`, `get()`, `must()` and `ready()` of a lazy field, `lower()` of a text, `count()` of a \
     list or a set, `find()` and `find_quick()` of a list the bot keeps, `scan()` of `$nearby.objects`, `by_name()`, `by_uuid()` and `lookup()` of \
     `$grid.avatars`, `$grid.groups` and `$nearby.objects`, `zone(ZONE)` of a `time`, and `into<T>()` of a value";

/// The casts: a value of the first type as one of the second.
const CASTS: [(Type, Type); 18] = [
    (Type::Int, Type::Float),
    (Type::Int, Type::Amount),
    (Type::Int, Type::String),
    (Type::Float, Type::Int),
    (Type::Float, Type::String),
    (Type::Amount, Type::Int),
    (Type::Amount, Type::String),
    (Type::Uuid, Type::String),
    (Type::Duration, Type::String),
    (Type::String, Type::Int),
    (Type::String, Type::Float),
    (Type::String, Type::Uuid),
    // By a lookup, which the reader of a handler makes of the cast: the
    // step is never read here.
    (Type::String, Type::Avatar),
    (Type::Uuid, Type::Avatar),
    (Type::String, Type::Group),
    (Type::Uuid, Type::Group),
    (Type::String, Type::Object),
    (Type::Uuid, Type::Object),
];

/// The casts in words, as an error lists them.
pub const CAST_NAMES: &str = "`int` into `float`, `amount` and `string`; `float` into `int` and `string`; `amount` into \
     `int` and `string`; `uuid` into `string`, `Avatar`, `Group` and `Object`; `duration` into `string`; and `string` into \
     `int`, `float`, `uuid`, `Avatar`, `Group` and `Object`, the avatar, the group or the object nearby looked up by its \
     name or its UUID";

/// The types a cast goes to, as an error lists them.
pub const CAST_TYPES: &str = "`int`, `float`, `amount`, `string`, `uuid`, `Avatar`, `Group` or `Object`";

/// The type of `into<T>()` after a value of the type `from`: T, where
/// the table has the cast. A lazy value is cast as its `T`.
pub fn cast_of(from: Type, to: Type) -> Result<Type, String> {
    let from = from.read_as();
    if CASTS.contains(&(from, to)) {
        return Ok(to);
    }
    let same = match from == to {
        true => format!(": it is {} already", a_type(to)),
        false => String::new(),
    };
    Err(format!(
        "there is no cast of {} into {}{same}; the casts are {CAST_NAMES}",
        a_type(from),
        a_type(to)
    ))
}

/// The type `into<T>()` names, by its name as `Type::name` gives it. A
/// type no cast goes to is still one: `enable` says there is no cast to
/// it, naming both types.
pub fn cast_type(name: &str) -> Option<Type> {
    const MORE: [Type; 12] = [
        Type::Time,
        Type::Vector,
        Type::Location,
        Type::LocalTime,
        Type::Channel,
        Type::System,
        Type::Sender,
        Type::Item,
        Type::Request,
        Type::Dialog,
        Type::AvatarState,
        Type::Owner,
    ];
    let named = ELEMENTS.iter().map(|(ty, ..)| *ty).chain(MORE).find(|ty| ty.name() == name);
    named.or_else(|| Type::variable(name).ok().filter(|ty| ty.element().is_some()))
}

const ENTITY_KINDS: [&str; 4] = ["avatar", "object", "group", "system"];
const DIALOG_KINDS: [&str; 2] = ["buttons", "text"];
const SENT_BY: [&str; 4] = ["operator", "handler", "rlv", "bot"];
/// The names of `Sitting`, as `SitKind::name` gives them.
const SITTING: [&str; 3] = ["object", "ground", "none"];
/// The names of `Placement`, as `Placement::name` gives them.
const PLACEMENTS: [&str; 4] = ["hud", "worn", "worn_by", "in_world"];
/// The names of `PlacementMode`, as `PlacementMode::name` gives them.
const PLACEMENT_MODES: [&str; 2] = ["holding", "manual"];
/// The names of `HeldSit`, one for each kind of `persist::SitState`.
const HELD_SIT: [&str; 4] = ["object", "ground", "stand", "unchanged"];

/// The names of `RequestKind`: the kinds of `perms`, and `multiple`.
fn request_kinds() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let kinds = perms::Kind::ALL.into_iter().map(RequestKind::One);
        kinds.chain([RequestKind::Multiple]).map(RequestKind::name).collect()
    })
}

/// The names of `TransactionKind`: the kinds of `txlog`, in its order.
fn transaction_kinds() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    NAMES.get_or_init(|| txlog::Kind::ALL.into_iter().map(txlog::Kind::name).collect())
}

/// The names of `ItemType`: every name `inventory::type_name` gives, with
/// `other`, its name for a type it has none for, last.
fn item_types() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let other = inventory::type_name(-1);
        let mut names: Vec<&'static str> = Vec::new();
        // An asset type is one byte on the wire.
        for name in (0..=255).map(inventory::type_name) {
            if name != other && !names.contains(&name) {
                names.push(name);
            }
        }
        names.push(other);
        names
    })
}

impl Type {
    /// The type's name, as the operator writes and reads it.
    pub fn name(self) -> &'static str {
        match self {
            Type::String => "string",
            Type::Int => "int",
            Type::Float => "float",
            Type::Bool => "bool",
            Type::Uuid => "uuid",
            Type::Duration => "duration",
            Type::Time => "time",
            Type::Any => "any",
            Type::EntityKind => "EntityKind",
            Type::SentBy => "SentBy",
            Type::Avatar => "Avatar",
            Type::Object => "Object",
            Type::Group => "Group",
            Type::System => "System",
            Type::Sender => "Sender",
            Type::Owner => "Avatar | Group",
            Type::Event => "event",
            Type::Amount => "amount",
            Type::Channel => "channel",
            Type::RequestKind => "RequestKind",
            Type::ItemType => "ItemType",
            Type::TransactionKind => "TransactionKind",
            Type::Item => "Item",
            Type::Experience => "Experience",
            Type::Request => "Request",
            Type::DialogKind => "DialogKind",
            Type::Dialog => "Dialog",
            Type::Vector => "Vector",
            Type::Sitting => "Sitting",
            Type::Placement => "Placement",
            Type::AvatarState => "AvatarState",
            Type::Location => "Location",
            Type::PlacementMode => "PlacementMode",
            Type::HeldSit => "HeldSit",
            Type::LocalTime => "localtime",
            Type::Weekday => "Weekday",
            Type::List(of) => ELEMENTS.iter().find(|(ty, ..)| ty == of).map_or("list", |(_, list, _)| list),
            Type::Set(of) => ELEMENTS.iter().find(|(ty, ..)| ty == of).map_or("set", |(_, _, set)| set),
            // The only lazy values an event carries.
            Type::Lazy(Type::String) => "lazy<string>",
            Type::Lazy(Type::Avatar) => "lazy<Avatar?>",
            Type::Lazy(Type::Owner) => "lazy<Avatar | Group>",
            Type::Lazy(Type::Placement) => "lazy<Placement>",
            Type::Lazy(Type::Float) => "lazy<float>",
            Type::Lazy(_) => "lazy",
        }
    }

    /// The type of a variable this word names: a type of `ELEMENTS`, a
    /// `Vector`, or `list<T>` or `set<T>` of a type of `ELEMENTS`. The
    /// error lists them.
    pub fn variable(word: &str) -> Result<Type, String> {
        let refused = || format!("`{word}` is no type of a variable: {}", variable_types());
        if let Some((outer, inner)) = word.strip_suffix('>').and_then(|word| word.split_once('<')) {
            if inner == Type::Vector.name() && matches!(outer, "list" | "set") {
                return Err(format!(
                    "`{word}` is no type of a variable: a list and a set hold no `Vector`, and a position is kept in \
                     a variable of the type `Vector`"
                ));
            }
            let element = ELEMENTS.iter().find(|(ty, ..)| ty.name() == inner).map(|(ty, ..)| ty);
            return match (outer, element) {
                ("list", Some(ty)) => Ok(Type::List(ty)),
                ("set", Some(ty)) => Ok(Type::Set(ty)),
                _ => Err(refused()),
            };
        }
        let scalars = ELEMENTS.iter().map(|(ty, ..)| *ty).chain([Type::Vector]);
        scalars.into_iter().find(|ty| ty.name() == word).ok_or_else(refused)
    }

    /// The fields of a record; none for any other type.
    pub fn fields(self) -> &'static [Field] {
        match self {
            Type::Avatar => &AVATAR,
            Type::Object => &OBJECT,
            Type::Group => &GROUP,
            Type::System => &SYSTEM,
            Type::Item => &ITEM,
            Type::Experience => &EXPERIENCE,
            Type::Dialog => &DIALOG_VALUE,
            Type::Vector => &VECTOR,
            Type::AvatarState => &AVATAR_STATE,
            Type::Location => &LOCATION,
            Type::LocalTime => &LOCAL_TIME,
            _ => &[],
        }
    }

    /// The members of a union.
    pub fn members(self) -> &'static [Type] {
        match self {
            Type::Sender => &[Type::Avatar, Type::Object, Type::System],
            Type::Owner => &[Type::Avatar, Type::Group],
            _ => &[],
        }
    }

    /// The names of an enum.
    fn names(self) -> Option<&'static [&'static str]> {
        match self {
            Type::EntityKind => Some(&ENTITY_KINDS),
            Type::SentBy => Some(&SENT_BY),
            Type::RequestKind => Some(request_kinds()),
            Type::ItemType => Some(item_types()),
            Type::TransactionKind => Some(transaction_kinds()),
            Type::DialogKind => Some(&DIALOG_KINDS),
            Type::Sitting => Some(&SITTING),
            Type::Placement => Some(&PLACEMENTS),
            Type::PlacementMode => Some(&PLACEMENT_MODES),
            Type::HeldSit => Some(&HELD_SIT),
            Type::Weekday => Some(&WEEKDAYS),
            _ => None,
        }
    }

    /// What `kind` says of a member of a union.
    fn kind(self) -> Option<&'static str> {
        match self {
            Type::Avatar => Some("avatar"),
            Type::Object => Some("object"),
            Type::Group => Some("group"),
            Type::System => Some("system"),
            _ => None,
        }
    }

    /// Whether a value of this type can go where `wanted` is asked for:
    /// the type itself or a member of it. `any` fits nothing.
    pub fn fits(self, wanted: Type) -> bool {
        self != Type::Any && (self == wanted || wanted.members().contains(&self))
    }

    /// Whether `==` and `!=` take a value of this type on their left, and
    /// a pause key one as a value: a scalar other than `any`, an enum, an
    /// `Avatar`, an `Object`, a `Group` or an `Experience`. A `Vector`,
    /// an `AvatarState`, a `Location` and a `localtime` are read through
    /// their fields.
    pub fn comparable(self) -> bool {
        !matches!(
            self,
            Type::Any
                | Type::System
                | Type::Sender
                | Type::Owner
                | Type::Event
                | Type::Item
                | Type::Request
                | Type::Dialog
                | Type::Vector
                | Type::AvatarState
                | Type::Location
                | Type::LocalTime
                | Type::List(_)
                | Type::Set(_)
                | Type::Lazy(_)
        )
    }

    /// Whether the type is a union: a value of it is a value of one of
    /// its members.
    pub fn union(self) -> bool {
        !self.members().is_empty()
    }

    /// Whether the values of this type have an order, which `<`, `<=`,
    /// `>` and `>=` compare by: numbers, sums, channels, spans and moments.
    pub fn ordered(self) -> bool {
        matches!(
            self,
            Type::Int | Type::Float | Type::Amount | Type::Channel | Type::Duration | Type::Time
        )
    }

    /// Whether a variable of this type is counted on by `add` and
    /// `remove`: a number, an `int`, a `float` or an `amount`.
    pub fn counts(self) -> bool {
        matches!(self, Type::Int | Type::Float | Type::Amount)
    }

    /// The type of the values of a list or a set.
    pub fn element(self) -> Option<Type> {
        match self {
            Type::List(of) | Type::Set(of) => Some(*of),
            _ => None,
        }
    }

    /// The type a value of this type is read as: the `T` of a
    /// `lazy<T>`, which a lookup gives, and every other type itself.
    pub fn read_as(self) -> Type {
        match self {
            Type::Lazy(of) => *of,
            ty => ty,
        }
    }
}

/// The types an element of a list or a set may have, each with the
/// names of a list and of a set of it: the types with a written form of
/// one word. These and `Vector` are the types of a variable that is
/// neither a list nor a set.
pub static ELEMENTS: [(Type, &str, &str); 21] = elements![
    String "string",
    Int "int",
    Float "float",
    Bool "bool",
    Uuid "uuid",
    Duration "duration",
    Amount "amount",
    EntityKind "EntityKind",
    SentBy "SentBy",
    RequestKind "RequestKind",
    ItemType "ItemType",
    TransactionKind "TransactionKind",
    DialogKind "DialogKind",
    Sitting "Sitting",
    PlacementMode "PlacementMode",
    HeldSit "HeldSit",
    Weekday "Weekday",
    Avatar "Avatar",
    Object "Object",
    Group "Group",
    Experience "Experience",
];

/// The types of a variable, as an error lists them.
pub fn variable_types() -> String {
    let names: Vec<String> = ELEMENTS.iter().map(|(ty, ..)| format!("`{ty}`")).collect();
    format!(
        "the types are {}, `Vector`, and `list<T>` and `set<T>` with T any of these but `Vector`; \
         `rslbot ctl` needs one in quotes, as `'set<Avatar>'`",
        names.join(", ")
    )
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// An event of the table: its name, the type of the event as a whole,
/// and its fields.
#[derive(Debug, PartialEq)]
pub struct EventDef {
    pub name: &'static str,
    /// What `$ev` is in a handler for the event: a `Request` for a
    /// `request` event, a `Dialog` for a `dialog` event, an `event` for
    /// every other.
    pub ty: Type,
    fields: &'static [Field],
}

const fn plain(name: &'static str, fields: &'static [Field]) -> EventDef {
    EventDef {
        name,
        ty: Type::Event,
        fields,
    }
}

const fn asking(name: &'static str, fields: &'static [Field]) -> EventDef {
    EventDef {
        name,
        ty: Type::Request,
        fields,
    }
}

const fn showing(name: &'static str, fields: &'static [Field]) -> EventDef {
    EventDef {
        name,
        ty: Type::Dialog,
        fields,
    }
}

const fn im_fields(sender: Field) -> [Field; 6] {
    [
        has("type", Type::String),
        has("time", Type::Time),
        sender,
        has("text", Type::String),
        has("offline", Type::Bool),
        may("sent_at", Type::Time),
    ]
}

const IM: [Field; 6] = im_fields(has("sender", Type::Sender));
const IM_AVATAR: [Field; 6] = im_fields(narrowed("sender", Type::Avatar, Type::Sender));
const IM_OBJECT: [Field; 6] = im_fields(narrowed("sender", Type::Object, Type::Sender));
const IM_SYSTEM: [Field; 6] = im_fields(narrowed("sender", Type::System, Type::Sender));
/// Every `chat` event has the same fields: the kind is the simulator's
/// word, so `sender` is narrowed on none of them.
const CHAT: [Field; 4] = [
    has("type", Type::String),
    has("time", Type::Time),
    has("sender", Type::Sender),
    has("text", Type::String),
];
/// A line of a group's chat: who said it is absent where the line names
/// nobody.
const GROUP_CHAT: [Field; 5] = [
    has("type", Type::String),
    has("time", Type::Time),
    has("group", Type::Group),
    may("sender", Type::Avatar),
    has("text", Type::String),
];
/// A group notice: what a line has, and what only a notice has. The
/// sender is absent where the notice does not give their UUID.
const GROUP_NOTICE: [Field; 9] = [
    has("type", Type::String),
    has("time", Type::Time),
    has("group", Type::Group),
    may("sender", Type::Avatar),
    has("text", Type::String),
    may("subject", Type::String),
    may("attachment", Type::String),
    has("offline", Type::Bool),
    may("sent_at", Type::Time),
];
/// The family: what both have, and what a notice has as fields that only
/// some of them carry.
const GROUP_HEARD: [Field; 9] = [
    has("type", Type::String),
    has("time", Type::Time),
    has("group", Type::Group),
    may("sender", Type::Avatar),
    has("text", Type::String),
    may("subject", Type::String),
    may("attachment", Type::String),
    may("offline", Type::Bool),
    may("sent_at", Type::Time),
];
const SENT_IM: [Field; 6] = [
    has("type", Type::String),
    has("time", Type::Time),
    narrowed("to", Type::Avatar, Type::Owner),
    has("text", Type::String),
    has("auto", Type::Bool),
    has("by", Type::SentBy),
];
const SENT_CHAT: [Field; 6] = [
    has("type", Type::String),
    has("time", Type::Time),
    has("text", Type::String),
    has("channel", Type::Channel),
    has("auto", Type::Bool),
    has("by", Type::SentBy),
];
const SENT_GROUP: [Field; 6] = [
    has("type", Type::String),
    has("time", Type::Time),
    narrowed("to", Type::Group, Type::Owner),
    has("text", Type::String),
    has("auto", Type::Bool),
    has("by", Type::SentBy),
];
/// The family: what all three have, and what some of them have as a
/// field that only some of them carry. `to` is the avatar of a `sent:im`
/// or the group of a `sent:group`.
const SENT: [Field; 7] = [
    has("type", Type::String),
    has("time", Type::Time),
    may("to", Type::Owner),
    has("text", Type::String),
    may("channel", Type::Channel),
    has("auto", Type::Bool),
    has("by", Type::SentBy),
];

/// Every `money` event has the same fields: `object` is there on a
/// payment of the bot to an object only, `party` is absent where the
/// record names nobody, and `by` is there on a payment of the bot only.
const MONEY: [Field; 10] = [
    has("type", Type::String),
    has("time", Type::Time),
    has("kind", Type::TransactionKind),
    has("amount", Type::Amount),
    may("balance", Type::Int),
    may("party", Type::Owner),
    may("object", Type::Object),
    has("text", Type::String),
    has("code", Type::Int),
    may("by", Type::SentBy),
];

/// Whose a movement was, as every `moved` event has it: the handler's
/// name with `by` as `handler`, the sender of a forced command with `by`
/// as `rlv`.
const fn moved_fields<const N: usize, const M: usize>(adds: [Field; N]) -> [Field; M] {
    let common = [
        has("type", Type::String),
        has("time", Type::Time),
        has("by", Type::SentBy),
        may("handler", Type::String),
        may("sender", Type::Uuid),
    ];
    assert!(M == common.len() + N);
    let mut fields = [common[0]; M];
    let mut at = 0;
    while at < M {
        fields[at] = if at < common.len() { common[at] } else { adds[at - common.len()] };
        at += 1;
    }
    fields
}

/// Where a `tp` command goes, and what a sit is on: absent on the
/// movements that have none.
const MOVED_TP: [Field; 6] = moved_fields([may("to", Type::Location)]);
const MOVED_SIT: [Field; 6] = moved_fields([may("object", Type::Uuid)]);
const MOVED_STAND: [Field; 5] = moved_fields([]);
const MOVED: [Field; 7] = moved_fields([may("to", Type::Location), may("object", Type::Uuid)]);

/// The placement mode and the held placement, its parts as fields: the
/// held location, absent while none is held, and the held sit state as
/// an enum and the seat's UUID, which is there while `sit` is `object`.
const PLACEMENT: [Field; 6] = [
    has("type", Type::String),
    has("time", Type::Time),
    has("mode", Type::PlacementMode),
    may("location", Type::Location),
    has("sit", Type::HeldSit),
    may("seat", Type::Uuid),
];

/// `placed` carries nothing of its own.
const PLACED: [Field; 2] = [has("type", Type::String), has("time", Type::Time)];

const KINDS: Type = Type::List(&Type::RequestKind);

/// What every `request` event has, with its `sender`, and what the sort
/// adds.
const fn request_fields<const N: usize, const M: usize>(sender: Field, adds: [Field; N]) -> [Field; M] {
    let common = [
        has("type", Type::String),
        has("time", Type::Time),
        has("number", Type::Int),
        has("kind", Type::RequestKind),
        has("kinds", KINDS),
        sender,
        may("text", Type::String),
    ];
    assert!(M == common.len() + N);
    let mut fields = [common[0]; M];
    let mut at = 0;
    while at < M {
        fields[at] = if at < common.len() { common[at] } else { adds[at - common.len()] };
        at += 1;
    }
    fields
}

const FROM_AVATAR: Field = narrowed("sender", Type::Avatar, Type::Sender);
const FROM_OBJECT: Field = narrowed("sender", Type::Object, Type::Sender);

const REQUEST_AVATAR: [Field; 7] = request_fields(FROM_AVATAR, []);
const REQUEST_INVENTORY: [Field; 8] = request_fields(has("sender", Type::Sender), [has("item", Type::Item)]);
/// The inviter is absent when the grid did not find them.
const REQUEST_GROUP: [Field; 10] = request_fields(
    narrowed_may("sender", Type::Avatar, Type::Sender),
    [
        has("group", Type::Group),
        has("fee", Type::Amount),
        has("inviter_name", Type::String),
    ],
);
const REQUEST_SCRIPT: [Field; 9] = request_fields(FROM_OBJECT, [has("permissions", KINDS), has("granted", KINDS)]);
const REQUEST_EXPERIENCE: [Field; 8] = request_fields(FROM_OBJECT, [has("experience", Type::Experience)]);
/// The family: what every request has, and every field of a sort as one
/// that only some of them carry.
const REQUEST: [Field; 14] = request_fields(
    may("sender", Type::Sender),
    [
        may("item", Type::Item),
        may("group", Type::Group),
        may("fee", Type::Amount),
        may("inviter_name", Type::String),
        may("permissions", KINDS),
        may("granted", KINDS),
        may("experience", Type::Experience),
    ],
);

const BUTTONS: Type = Type::List(&Type::String);

/// What a dialog carries: the fields of a `Dialog`, which a `dialog`
/// event has after its type and time, and the `dialog` of a
/// `dialog_closed` event has as they are.
const DIALOG_VALUE: [Field; 6] = [
    has("number", Type::Int),
    has("object", Type::Object),
    has("text", Type::String),
    has("channel", Type::Channel),
    has("kind", Type::DialogKind),
    has("buttons", BUTTONS),
];
const DIALOG: [Field; 8] = [
    has("type", Type::String),
    has("time", Type::Time),
    DIALOG_VALUE[0],
    DIALOG_VALUE[1],
    DIALOG_VALUE[2],
    DIALOG_VALUE[3],
    DIALOG_VALUE[4],
    DIALOG_VALUE[5],
];
/// A dialog that was answered or ignored: what was sent is absent for
/// an ignored one.
const DIALOG_CLOSED: [Field; 5] = [
    has("type", Type::String),
    has("time", Type::Time),
    has("dialog", Type::Dialog),
    may("answer", Type::String),
    has("by", Type::SentBy),
];

/// `teleport:arrived` carries nothing of its own, `teleport:failed` the
/// grid's reason.
const TELEPORT_ARRIVED: [Field; 2] = [has("type", Type::String), has("time", Type::Time)];
const TELEPORT_FAILED: [Field; 3] = [has("type", Type::String), has("time", Type::Time), has("reason", Type::String)];
const TELEPORT: [Field; 3] = [has("type", Type::String), has("time", Type::Time), may("reason", Type::String)];

/// The region of a login, and why a session was lost.
const SESSION_LOGIN: [Field; 3] = [has("type", Type::String), has("time", Type::Time), has("region", Type::String)];
const SESSION_LOST: [Field; 3] = [has("type", Type::String), has("time", Type::Time), has("reason", Type::String)];
const SESSION: [Field; 4] = [
    has("type", Type::String),
    has("time", Type::Time),
    may("region", Type::String),
    may("reason", Type::String),
];

/// The region the avatar arrived in; leaving one carries nothing of its
/// own.
const REGION_ENTERED: [Field; 3] = [has("type", Type::String), has("time", Type::Time), has("region", Type::String)];
const REGION_LEFT: [Field; 2] = [has("type", Type::String), has("time", Type::Time)];
const REGION: [Field; 3] = [has("type", Type::String), has("time", Type::Time), may("region", Type::String)];

/// The prim the avatar sits on and the object the bot asked for, which
/// is absent for a sit that was not the bot's; why a sit failed.
const SIT_SEATED: [Field; 4] = [
    has("type", Type::String),
    has("time", Type::Time),
    has("object", Type::Uuid),
    may("requested", Type::Uuid),
];
const SIT_STOOD: [Field; 2] = [has("type", Type::String), has("time", Type::Time)];
const SIT_FAILED: [Field; 3] = [has("type", Type::String), has("time", Type::Time), has("reason", Type::String)];
const SIT: [Field; 5] = [
    has("type", Type::String),
    has("time", Type::Time),
    may("object", Type::Uuid),
    may("requested", Type::Uuid),
    may("reason", Type::String),
];

/// Every `attachment` event has the inventory item and the attachment
/// point's number.
const ATTACHMENT: [Field; 4] = [
    has("type", Type::String),
    has("time", Type::Time),
    has("item", Type::Uuid),
    has("point", Type::Int),
];

const ATTACHMENTS_RESTORED: [Field; 4] = [
    has("type", Type::String),
    has("time", Type::Time),
    has("missing", Type::List(&Type::Uuid)),
    has("compared", Type::Bool),
];

/// Every `friend` event has the friend.
const FRIEND: [Field; 3] = [has("type", Type::String), has("time", Type::Time), has("avatar", Type::Avatar)];

/// Every `avatar` event has the other avatar that came or went.
const NEARBY: [Field; 3] = [has("type", Type::String), has("time", Type::Time), has("avatar", Type::Avatar)];

/// The avatar's state as it is and as it was: either is absent where
/// the avatar has none, on a login and on a lost session.
const STATE: [Field; 4] = [
    has("type", Type::String),
    has("time", Type::Time),
    may("state", Type::AvatarState),
    may("old", Type::AvatarState),
];

/// The simulator's text.
const ALERT: [Field; 3] = [has("type", Type::String), has("time", Type::Time), has("text", Type::String)];

/// `timer` carries nothing but its time: a handler's pace has passed.
const TIMER: [Field; 2] = [has("type", Type::String), has("time", Type::Time)];

/// Every name a handler can be made for with the `handler` command: the
/// events, and the families that stand for the events below them.
static EVENTS: [EventDef; 73] = [
    plain("im", &IM),
    plain("im:avatar", &IM_AVATAR),
    plain("im:object", &IM_OBJECT),
    plain("im:system", &IM_SYSTEM),
    plain("chat", &CHAT),
    plain("chat:whisper", &CHAT),
    plain("chat:say", &CHAT),
    plain("chat:shout", &CHAT),
    plain("chat:debug", &CHAT),
    plain("chat:region", &CHAT),
    plain("chat:owner", &CHAT),
    plain("chat:direct", &CHAT),
    plain("group", &GROUP_HEARD),
    plain("group:chat", &GROUP_CHAT),
    plain("group:notice", &GROUP_NOTICE),
    plain("sent", &SENT),
    plain("sent:im", &SENT_IM),
    plain("sent:chat", &SENT_CHAT),
    plain("sent:group", &SENT_GROUP),
    plain("state", &STATE),
    plain("moved", &MOVED),
    plain("moved:tp", &MOVED_TP),
    plain("moved:sit", &MOVED_SIT),
    plain("moved:stand", &MOVED_STAND),
    plain("placement", &PLACEMENT),
    plain("placed", &PLACED),
    asking("request", &REQUEST),
    asking("request:tp", &REQUEST_AVATAR),
    asking("request:tprequest", &REQUEST_AVATAR),
    asking("request:friend", &REQUEST_AVATAR),
    asking("request:inventory", &REQUEST_INVENTORY),
    asking("request:group", &REQUEST_GROUP),
    asking("request:script", &REQUEST_SCRIPT),
    asking("request:experience", &REQUEST_EXPERIENCE),
    plain("money", &MONEY),
    plain("money:received", &MONEY),
    plain("money:spent", &MONEY),
    plain("money:paid", &MONEY),
    plain("money:failed", &MONEY),
    plain("money:unconfirmed", &MONEY),
    showing("dialog", &DIALOG),
    showing("dialog:buttons", &DIALOG),
    showing("dialog:text", &DIALOG),
    plain("dialog_closed", &DIALOG_CLOSED),
    plain("dialog_closed:answered", &DIALOG_CLOSED),
    plain("dialog_closed:ignored", &DIALOG_CLOSED),
    plain("teleport", &TELEPORT),
    plain("teleport:arrived", &TELEPORT_ARRIVED),
    plain("teleport:failed", &TELEPORT_FAILED),
    plain("session", &SESSION),
    plain("session:login", &SESSION_LOGIN),
    plain("session:lost", &SESSION_LOST),
    plain("region", &REGION),
    plain("region:entered", &REGION_ENTERED),
    plain("region:left", &REGION_LEFT),
    plain("sit", &SIT),
    plain("sit:seated", &SIT_SEATED),
    plain("sit:stood", &SIT_STOOD),
    plain("sit:failed", &SIT_FAILED),
    plain("attachment", &ATTACHMENT),
    plain("attachment:attached", &ATTACHMENT),
    plain("attachment:detached", &ATTACHMENT),
    plain("attachments_restored", &ATTACHMENTS_RESTORED),
    plain("friend", &FRIEND),
    plain("friend:begun", &FRIEND),
    plain("friend:ended", &FRIEND),
    plain("friend:online", &FRIEND),
    plain("friend:offline", &FRIEND),
    plain("avatar", &NEARBY),
    plain("avatar:arrived", &NEARBY),
    plain("avatar:left", &NEARBY),
    plain("alert", &ALERT),
    plain("timer", &TIMER),
];

/// The event or family of this name.
/// What a body that is no handler's is checked against: a sub's, or an
/// `if` block's outside a body. It has no field, and covers no event.
pub static NO_EVENT: EventDef = plain("", &[]);

pub fn event(name: &str) -> Option<&'static EventDef> {
    EVENTS.iter().find(|event| event.name == name)
}

/// The names a handler can be made for, as an error lists them.
pub fn event_names() -> String {
    let names: Vec<String> = EVENTS.iter().map(|event| format!("`{}`", event.name)).collect();
    names.join(", ")
}

/// Whether a handler made for `made_for` is handed the event `fired`: the
/// event itself, or one whose name starts with it and a `:`.
pub fn covers(made_for: &str, fired: &str) -> bool {
    fired
        .strip_prefix(made_for)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(':'))
}

/// A step of a path on a union: its `kind`, the `person` of a sender, a
/// member's name, or a field that one of its members has.
fn union_step(union: Type, step: &str) -> Option<Type> {
    match step {
        "kind" => return Some(Type::EntityKind),
        "person" if union == Type::Sender => return Some(Type::Lazy(&Type::Avatar)),
        _ => {}
    }
    let members = union.members();
    if let Some(member) = members.iter().find(|member| member.name() == step) {
        return Some(*member);
    }
    let mut fields = members.iter().flat_map(|member| member.fields());
    fields.find(|field| field.name == step).map(|field| field.ty)
}

impl EventDef {
    /// The type of the value at `path` in an event of this name; an empty
    /// path is the event itself. A lazy field is read as the `T` of its
    /// `lazy<T>`, with a method after it or without. The error names the
    /// step that no value there has.
    pub fn resolve(&self, path: &[Step]) -> Result<Type, String> {
        self.declared(path).map(Type::read_as)
    }

    /// The type of the value at `path` as the table declares it: a path
    /// that ends on a lazy field, with no method after it, gives
    /// `lazy<T>`.
    pub fn declared(&self, path: &[Step]) -> Result<Type, String> {
        let Some((first, rest)) = path.split_first() else {
            return Ok(self.ty);
        };
        if first.is_method() {
            return Err(no_lazy_field(None, first));
        }
        if let Step::Into(_) = first {
            return walk_to(self.ty, None, "ev", path).map(|(ty, _)| ty);
        }
        match self.field(first) {
            Some(field) => walk_to(field.ty, field.of, &first.to_string(), rest).map(|(ty, _)| ty),
            None => Err(format!("{} `{}` event has no field `{first}`", an(self.name), self.name)),
        }
    }

    /// The field of the event a path starts with.
    fn field(&self, first: &Step) -> Option<&Field> {
        let Step::Field(name) = first else {
            return None;
        };
        self.fields.iter().find(|field| field.name == name)
    }

    /// The union the event narrowed the value at `path` from, if it did:
    /// the `Sender` of `sender` in an `im:avatar` event. None too for a
    /// path that resolves to nothing.
    pub fn narrowed_from(&self, path: &[Step]) -> Option<Type> {
        let (first, rest) = path.split_first()?;
        let field = self.field(first)?;
        walk_to(field.ty, field.of, &first.to_string(), rest).ok()?.1
    }
}

/// The type of the value at `path` from a value of the type `from`; an
/// empty path is that value itself. A lazy field is read as its `T`. The
/// error names the step that no value there has.
pub fn resolve(from: Type, path: &[Step]) -> Result<Type, String> {
    let Some((first, rest)) = path.split_first() else {
        return Ok(from);
    };
    let at = match first {
        Step::Field(name) => step_type(from, None, name)?,
        method if method.is_method() => return Err(no_lazy_field(None, method)),
        Step::Into(_) => return walk_to(from, None, "", path).map(|(ty, _)| ty.read_as()),
        other => step_type(from, None, &other.to_string())?,
    };
    walk_to(at.0, at.1, &first.to_string(), rest).map(|(ty, _)| ty.read_as())
}

/// The type of the value at `path` after `field`, a value of the type
/// `ty`, as `$params.NAME` and the like are: the type itself for an
/// empty path.
pub fn resolve_after(field: &str, ty: Type, path: &[Step]) -> Result<Type, String> {
    match path {
        [] => Ok(ty),
        path => walk_to(ty, None, field, path).map(|(ty, _)| ty.read_as()),
    }
}

/// The type of the value at `path` from `$me`, the bot's own avatar:
/// `state` and `online` are read of it, and of no other avatar; any
/// other path is a path from an `Avatar`.
pub fn own(path: &[Step]) -> Result<Type, String> {
    let read = |ty: Type, first: &str, rest: &[Step]| walk_to(ty, None, first, rest).map(|(ty, _)| ty.read_as());
    match path.split_first() {
        Some((Step::Field(first), rest)) if first == "state" => read(Type::AvatarState, first, rest),
        Some((Step::Field(first), rest)) if first == "online" => read(Type::Bool, first, rest),
        _ => resolve(Type::Avatar, path),
    }
}

/// The error for a method after a field that is not lazy, or at the
/// start of a path.
fn no_lazy_field(field: Option<&str>, method: &Step) -> String {
    match (field, method) {
        (None, Step::Lower) => format!("`{LOWER}` follows no field: it is a method of a text, written after a `string`"),
        (None, Step::Count) => format!("`{COUNT}` follows no field: it is a method of a list and a set, written after one"),
        (Some(field), _) => format!("`{field}` is no lazy field, and `{method}` is a method of a lazy field only"),
        (None, _) => format!("`{method}` follows no field: it is a method of a lazy field only"),
    }
}

/// The type of `lower()` after `field`, a value of the type `ty`: a
/// `string`, where `ty` is one or a `lazy<string>`.
pub fn lower_of(field: &str, ty: Type) -> Result<Type, String> {
    match ty.read_as() {
        Type::String => Ok(Type::String),
        _ => Err(format!(
            "`{LOWER}` gives a text in lower case, and `{field}` is {}, not a `string`",
            a_type(ty.read_as())
        )),
    }
}

/// The type of `count()` after `field`, a value of the type `ty`: an
/// `int`, where `ty` is a list or a set of values, lazy or not.
pub fn count_of(field: &str, ty: Type) -> Result<Type, String> {
    match ty.read_as() {
        Type::List(_) | Type::Set(_) => Ok(Type::Int),
        _ => Err(format!(
            "`{COUNT}` gives how many values a list holds, and is for a list and a set: `{field}` is {}",
            a_type(ty.read_as())
        )),
    }
}

/// A type with its article, as an error names it: an `Avatar`.
fn a_type(ty: Type) -> String {
    format!("{} `{ty}`", article(ty))
}

/// The type one field further from a value of the type `ty`, which an
/// event may have narrowed from the union `of`, with the union the
/// field is narrowed from.
fn step_type(ty: Type, of: Option<Type>, step: &str) -> Result<(Type, Option<Type>), String> {
    // The zone is written where the clock is read.
    if ty == Type::Time {
        return Err(format!(
            "a `time` has no `{step}`: the parts of a moment are read in a time zone, with `zone()`, as in \
             `$ev.time.zone(UTC).hour`"
        ));
    }
    let fields = ty.fields();
    if let Some(field) = fields.iter().find(|field| field.name == step) {
        return Ok((field.ty, field.of));
    }
    let union = if ty.union() { Some(ty) } else { of };
    match union.and_then(|union| union_step(union, step)) {
        Some(found) => Ok((found, None)),
        // What `$me` has beside an avatar's fields.
        None if matches!(step, "state" | "online") && (ty == Type::Avatar || ty.members().contains(&Type::Avatar)) => Err(format!(
            "{} `{ty}` has no field `{step}`; of the avatars only `$me` has `state` and `online`",
            article(ty)
        )),
        None if fields.is_empty() && union.is_none() => Err(format!("{} `{ty}` has no fields, so no `{step}`", article(ty))),
        None => {
            let ty = union.unwrap_or(ty);
            Err(format!("{} `{ty}` has no field `{step}`", article(ty)))
        }
    }
}

/// Walks `path` on from the field `field`, of the type `from`, which an
/// event may have narrowed from the union `of`, and gives the type at
/// its end with the union an event narrowed it from. A lazy field is
/// read as its `T` where a method or a field follows it; at the end of
/// the path it stays `lazy<T>`. A method follows a lazy field only, and
/// nothing follows `ready()`; `lower()` follows a `string`, lazy or not,
/// and nothing follows it either, nor `count()`, which follows a list of
/// values, lazy or not, and gives an `int`. `zone(ZONE)` follows a `time` and
/// gives a `localtime`, whose fields follow it.
fn walk_to(from: Type, of: Option<Type>, field: &str, path: &[Step]) -> Result<(Type, Option<Type>), String> {
    let mut at = (from, of);
    let mut field = field.to_string();
    // Whether the value at hand is a part of a `localtime`.
    let mut part = false;
    let mut steps = path.iter();
    while let Some(step) = steps.next() {
        let (ty, of) = at;
        part = std::mem::take(&mut part) && matches!(step, Step::Field(_));
        match step {
            Step::Lower => {
                at = (lower_of(&field, ty)?, None);
                if let Some(next) = steps.clone().next().filter(|next| !matches!(next, Step::Into(_))) {
                    return Err(format!(
                        "`{LOWER}` gives a `string`, which has no `{next}`: nothing follows `{LOWER}` but `into<T>()`"
                    ));
                }
                field = step.to_string();
            }
            Step::Count => {
                at = (count_of(&field, ty)?, None);
                if let Some(next) = steps.clone().next().filter(|next| !matches!(next, Step::Into(_))) {
                    return Err(format!(
                        "`{COUNT}` gives an `int`, which has no `{next}`: nothing follows `{COUNT}` but `into<T>()`"
                    ));
                }
                field = step.to_string();
            }
            Step::Into(to) => {
                at = (cast_of(ty, *to)?, None);
                field = step.to_string();
            }
            Step::Zone(_) => {
                if ty.read_as() != Type::Time {
                    return Err(format!(
                        "`zone()` reads a `time` in a time zone, and `{field}` is {}, not a `time`",
                        a_type(ty.read_as())
                    ));
                }
                at = (Type::LocalTime, None);
                field = step.to_string();
            }
            method @ (Step::Quick | Step::Get | Step::Must | Step::Ready) => {
                let Type::Lazy(value) = ty else {
                    return Err(no_lazy_field(Some(&field), method));
                };
                if *method == Step::Ready {
                    if let Some(next) = steps.next() {
                        return Err(format!(
                            "`ready()` gives a `bool`, which has no `{next}`: nothing follows `ready()`"
                        ));
                    }
                    return Ok((Type::Bool, None));
                }
                at = (*value, None);
                field = format!("{field}.{method}");
            }
            Step::Field(name) => {
                // A part of a `localtime` is a number or a weekday.
                if part {
                    return Err(format!(
                        "`{field}` is a part of a `localtime`, {}, which has no `{name}`: nothing follows a part but \
                         `into<T>()`",
                        a_type(ty)
                    ));
                }
                part = ty == Type::LocalTime;
                at = step_type(ty.read_as(), of, name)?;
                field = name.clone();
                continue;
            }
        }
    }
    Ok(at)
}

/// `a` or `an` in front of an event's name.
fn an(name: &str) -> &'static str {
    match name.starts_with(['a', 'e', 'i', 'o', 'u']) {
        true => "an",
        false => "a",
    }
}

/// A record: an `Avatar`, an `Object`, a `Group`, a `System`, or an event.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub ty: Type,
    fields: Vec<(&'static str, Value)>,
}

impl Record {
    /// A record of no event: what a run of the operator's reads as `$ev`,
    /// which it never names.
    pub fn none() -> Record {
        Record {
            ty: Type::Event,
            fields: Vec::new(),
        }
    }

    /// The value at `path`; the record itself for an empty one.
    pub fn at<S: AsStep>(&self, path: &[S]) -> Value {
        Value::Record(self.clone()).at(path)
    }

    fn field(&self, name: &str) -> &Value {
        let found = self.fields.iter().find(|(field, _)| *field == name);
        found.map_or(&Value::Absent, |(_, value)| value)
    }

    /// What a field is ready with: the value of a field that is not
    /// lazy, and what a lazy one is ready with.
    fn ready(&self, name: &str) -> &Value {
        self.field(name).ready()
    }

    /// The value one step further: a field, or what a union says of its
    /// member. What this record does not have is absent.
    fn step(&self, name: &str) -> Value {
        if let Some((_, value)) = self.fields.iter().find(|(field, _)| *field == name) {
            return value.clone();
        }
        match name {
            "kind" => self.ty.kind().map_or(Value::Absent, |kind| Value::Enum(Type::EntityKind, kind)),
            // What `person` is ready with follows the object's owner, and
            // so does its lookup.
            "person" => match (self.ty, self.field("owner")) {
                (Type::Avatar, _) => Value::lazy(Value::Record(self.clone()), None, Pick::Person),
                // An owner that is ready leaves nothing to look up; where
                // it is a group, there is no person, and that is ready.
                // An owner not known leaves the person not ready, with
                // the owner's lookup or with none.
                (Type::Object, Value::Lazy(owner)) => match &owner.ready {
                    Value::Record(avatar) if avatar.ty == Type::Avatar => Value::lazy(Value::Record(avatar.clone()), None, Pick::Person),
                    Value::Absent => Value::lazy(Value::Absent, owner.lookup, Pick::Person),
                    _ => Value::lazy_null(Pick::Person),
                },
                (Type::System, _) => Value::lazy_null(Pick::Person),
                _ => Value::Absent,
            },
            member if self.ty.kind().is_some() && self.ty.name() == member => Value::Record(self.clone()),
            _ => Value::Absent,
        }
    }
}

/// A value: what a field of an event holds, a parameter's value, or a
/// word of a command read as a type.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Text(String),
    Int(i64),
    Float(f32),
    Bool(bool),
    Uuid(Uuid),
    Duration(Duration),
    /// A moment, in seconds since 1970.
    Time(u64),
    /// A sum of L$.
    Amount(u32),
    /// A chat channel.
    Channel(i32),
    /// A name of an enum, with the enum.
    Enum(Type, &'static str),
    Record(Record),
    /// Values of one type, in order.
    List(Vec<Value>),
    /// An avatar written by name: the full name in lower case, as
    /// `names::full_name` gives it.
    Name(String),
    /// A lazy field's value: what it is ready with, and what would be
    /// looked up.
    Lazy(Box<Lazy>),
    Absent,
}

/// What the bot looks up for a lazy value, each with the UUID it asks
/// about: the names of an avatar, which give its `name` and its
/// `display_name`; the name of a group, by its profile; the name of an
/// experience; and who owns an object. And, without a UUID, the lists
/// the bot keeps: the avatar's friends, the groups it is in and the
/// avatars in its region.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lookup {
    Names(Uuid),
    Group(Uuid),
    Experience(Uuid),
    Owner(Uuid),
    /// `$friends`: there is a session, so the bot has the list.
    Friends,
    /// `$groups`: the grid has listed the avatar's groups since the
    /// login. Nothing is asked of the grid for it.
    Groups,
    /// `$nearby.avatars`: the simulator has listed the avatars of the
    /// region the avatar is in since it entered it, and RLV hides none of
    /// them. Nothing is asked of the simulator for it.
    Nearby,
    /// The names of every element of `$friends`: the bot has each
    /// friend's names, or knows that the grid has none.
    FriendNames,
    /// The names of every element of `$nearby.avatars`, likewise.
    NearbyNames,
    /// The avatar of a name, by the grid's search for avatars: what it
    /// finds is an avatar (`Found::Avatar`). The name is no name of an
    /// avatar where it is empty, and the lookup fails at once then.
    Avatar(AvatarName),
    /// The group of a name, by the grid's search of its directory for
    /// groups: what it finds is a group (`Found::Group`). The name is no
    /// group's where it is empty, and the lookup fails at once then. By a
    /// UUID a group is looked up as `Group`, the lookup of its name.
    GroupNamed(GroupName),
    /// `$nearby.objects` within a reach: the bot has had the simulator
    /// describe the objects around the avatar, and name those of the
    /// list, since the avatar entered the region. What it finds is
    /// `Found::Listed`.
    Objects(Reach),
    /// What the simulator has described of an object, by its UUID: its
    /// placement and its distance (`Found::Described`).
    Object(Uuid),
    /// The nearest object of `$nearby.objects` within a reach whose whole
    /// name this is, whatever the case: the bot has it, described and
    /// named, when it is found (`Found::Here`). The name is no object's
    /// where it is empty, and the lookup fails at once then.
    ObjectNamed(ObjectName, Reach),
    /// The object of a UUID that the simulator has described within a
    /// reach, whatever it is: the bot has it with its properties when it
    /// is found (`Found::Here`).
    ObjectOf(Uuid, Reach),
}

impl Lookup {
    /// Whether it is the lookup of a list the bot keeps, or of the names
    /// of one.
    pub fn is_list(&self) -> bool {
        match self {
            Lookup::Friends | Lookup::Groups | Lookup::Nearby | Lookup::FriendNames | Lookup::NearbyNames => true,
            Lookup::Objects(_) => true,
            Lookup::Names(_) | Lookup::Group(_) | Lookup::Experience(_) | Lookup::Owner(_) => false,
            Lookup::Avatar(_) | Lookup::GroupNamed(_) | Lookup::Object(_) => false,
            Lookup::ObjectNamed(..) | Lookup::ObjectOf(..) => false,
        }
    }

    /// How long the bot has to answer it: `commands::SCAN_LIMIT` for the
    /// objects nearby and for an object looked up among them, which wait
    /// for the simulator to describe the region, and `msglog::NAME_WAIT`
    /// for every other.
    pub fn limit(&self) -> Duration {
        match self {
            Lookup::Objects(_) | Lookup::ObjectNamed(..) | Lookup::ObjectOf(..) => commands::SCAN_LIMIT,
            _ => crate::msglog::NAME_WAIT,
        }
    }

    /// Whether it is a lookup of what the simulator has described around
    /// the avatar, which holds for one stay in a region.
    pub fn is_of_objects(&self) -> bool {
        matches!(
            self,
            Lookup::Objects(_) | Lookup::Object(_) | Lookup::ObjectNamed(..) | Lookup::ObjectOf(..)
        )
    }
}

/// The furthest a list of the objects nearby reaches, in metres.
pub const MAX_REACH: u16 = 1024;

/// How far a lookup of the objects nearby reaches, held in two bytes so
/// that a `Lookup` stays `Copy`: `0` for the distance of the object scan
/// in the region, 1 to `MAX_REACH` for metres, and one value beyond for
/// a distance that is none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Reach(u16);

/// What a `Reach` reads as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Within {
    /// As far as the object scan in the region reaches.
    Region,
    /// So many metres, from 1 to `MAX_REACH`.
    Metres(u16),
    /// No distance: the lookup fails at once.
    Nowhere,
}

impl Reach {
    /// The distance of the object scan in the region.
    pub const REGION: Reach = Reach(0);

    /// A distance that is none.
    pub const NONE: Reach = Reach(MAX_REACH + 1);

    /// The reach these two bytes hold: past `MAX_REACH` none.
    pub fn of(raw: u16) -> Reach {
        Reach(raw.min(MAX_REACH + 1))
    }

    /// A distance in whole metres: none where it is not from 1 to
    /// `MAX_REACH`.
    pub fn metres(metres: i64) -> Reach {
        match u16::try_from(metres) {
            Ok(metres @ 1..=MAX_REACH) => Reach(metres),
            _ => Reach::NONE,
        }
    }

    pub fn within(self) -> Within {
        match self.0 {
            0 => Within::Region,
            metres @ 1..=MAX_REACH => Within::Metres(metres),
            _ => Within::Nowhere,
        }
    }
}

/// Why a lookup of the objects nearby with a distance that is none fails.
pub const NO_REACH: &str = "a distance is a whole number of metres from 1 to 1024";

/// The longest full name of an avatar, in bytes: a first and a last name
/// of 31 bytes each, with the blank between them.
pub const MAX_AVATAR_NAME: usize = 63;

/// A text held inside the value, so that a `Lookup` that holds one stays
/// `Copy`: at most `MAX_AVATAR_NAME` bytes, cut at a character.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Inline {
    len: u8,
    bytes: [u8; MAX_AVATAR_NAME],
}

impl Inline {
    const EMPTY: Inline = Inline {
        len: 0,
        bytes: [0; MAX_AVATAR_NAME],
    };

    /// `text` as it is: `None` where it is longer than the room there is.
    fn new(text: &str) -> Option<Inline> {
        let len = text.len();
        if len > MAX_AVATAR_NAME {
            return None;
        }
        let mut bytes = [0; MAX_AVATAR_NAME];
        bytes[..len].copy_from_slice(text.as_bytes());
        Some(Inline { len: len as u8, bytes })
    }

    fn as_str(&self) -> &str {
        // Made of a `&str` cut at its end, so whole characters.
        std::str::from_utf8(&self.bytes[..usize::from(self.len)]).unwrap_or_default()
    }
}

/// The full name of an avatar in lower case, as `names::full_name` gives
/// it, held inside the value so that a `Lookup` stays `Copy`: at most
/// `MAX_AVATAR_NAME` bytes. The empty one stands for a text that is no
/// avatar's name.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct AvatarName(Inline);

impl AvatarName {
    /// The name `name` is, as it is: `None` where it is longer than any
    /// avatar's.
    pub fn new(name: &str) -> Option<AvatarName> {
        Inline::new(name).map(AvatarName)
    }

    /// The name a text is, read as a command reads one (`First Last`,
    /// `first.last` or one word, whatever the case): the empty name, which
    /// no avatar has, where it is none of them or longer than any.
    pub fn of(text: &str) -> AvatarName {
        full_name(text).and_then(|name| AvatarName::new(&name)).unwrap_or(AvatarName::NONE)
    }

    /// The name of no avatar.
    pub const NONE: AvatarName = AvatarName(Inline::EMPTY);

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Whether it is the name of no avatar.
    pub fn is_none(&self) -> bool {
        self.0.len == 0
    }
}

impl fmt::Debug for AvatarName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.as_str())
    }
}

impl fmt::Display for AvatarName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The longest name of a group, in bytes, as Second Life has it and as
/// OpenSim cuts the names in its search.
pub const MAX_GROUP_NAME: usize = 35;

/// The name of a group without the blanks around it and in lower case,
/// held inside the value as `AvatarName` is. The empty one stands for a
/// text that is no group's name. The room is that of an avatar's name, so
/// that a name of `MAX_GROUP_NAME` bytes whose lower case is longer is
/// held.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct GroupName(Inline);

impl GroupName {
    /// The name a text is, without the blanks around it and whatever the
    /// case: the empty name, which no group has, where it is empty or,
    /// as it is written, longer than `MAX_GROUP_NAME` bytes.
    pub fn of(text: &str) -> GroupName {
        let text = text.trim();
        if text.is_empty() || text.len() > MAX_GROUP_NAME {
            return GroupName::NONE;
        }
        Inline::new(&text.to_lowercase()).map(GroupName).unwrap_or(GroupName::NONE)
    }

    /// The name of no group.
    pub const NONE: GroupName = GroupName(Inline::EMPTY);

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Whether it is the name of no group.
    pub fn is_none(&self) -> bool {
        self.0.len == 0
    }

    /// Whether `name`, a group's name as the grid gives it, is this name:
    /// the same without the blanks around it, whatever the case.
    pub fn is(&self, name: &str) -> bool {
        !self.is_none() && name.trim().to_lowercase() == self.as_str()
    }
}

impl fmt::Debug for GroupName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.as_str())
    }
}

impl fmt::Display for GroupName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The longest name of an object, in bytes, as the simulator gives it.
pub const MAX_OBJECT_NAME: usize = 63;

/// The name of an object without the blanks around it and in lower case,
/// held inside the value as `AvatarName` is. The empty one stands for a
/// text that is no object's name.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ObjectName(Inline);

impl ObjectName {
    /// The name a text is, without the blanks around it and whatever the
    /// case: the empty name, which no object has, where it is empty or
    /// longer than `MAX_OBJECT_NAME` bytes.
    pub fn of(text: &str) -> ObjectName {
        let text = text.trim();
        if text.is_empty() || text.len() > MAX_OBJECT_NAME {
            return ObjectName::NONE;
        }
        Inline::new(&text.to_lowercase()).map(ObjectName).unwrap_or(ObjectName::NONE)
    }

    /// The name of no object.
    pub const NONE: ObjectName = ObjectName(Inline::EMPTY);

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Whether it is the name of no object.
    pub fn is_none(&self) -> bool {
        self.0.len == 0
    }

    /// Whether `name`, an object's name as the simulator gives it, is this
    /// name: the same without the blanks around it, whatever the case.
    pub fn is(&self, name: &str) -> bool {
        !self.is_none() && name.trim().to_lowercase() == self.as_str()
    }
}

impl fmt::Debug for ObjectName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.as_str())
    }
}

impl fmt::Display for ObjectName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What a lookup found.
#[derive(Debug, Clone, PartialEq)]
pub enum Found {
    /// The names of an avatar.
    Names(Names),
    /// The name of a group or of an experience.
    Name(String),
    /// Who owns an object.
    Owner(Owner),
    /// The bot has the list a list lookup is for, or the names of its
    /// elements. It carries no elements: a test reads them from the
    /// `View` when it is read.
    Listed,
    /// The avatar a name is: its UUID, its name as the grid spells it,
    /// and its display name where the bot has it.
    Avatar(Avatar),
    /// The group a name is: its UUID and its name as the grid spells it.
    Group(Group),
    /// What the simulator has described of an object.
    Described(Described),
    /// The bot has the object a lookup of an object nearby is for,
    /// described and with its properties. It carries no object: the
    /// reader takes it from the `View` when it is read, as it is then.
    Here,
}

/// What a lookup came to: what it found, or why it failed.
pub type Outcome = Result<Found, String>;

/// Which part of what a lookup finds a lazy field is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    /// The legacy name of an avatar.
    Legacy,
    DisplayName,
    /// The name of a group or of an experience.
    Name,
    /// The owner of an object.
    Owner,
    /// The owner of an object where it is an avatar.
    Person,
    /// Where an object is.
    Placement,
    /// How far an object is from the avatar.
    Distance,
}

impl Pick {
    /// Whether the field is a `lazy<T?>`, whose value may be null: one
    /// that is ready with null or looked up as null has its value then.
    fn optional(self) -> bool {
        self == Pick::Person
    }
}

impl Found {
    /// The part of it a lazy field reads.
    fn pick(&self, pick: Pick) -> Value {
        match (self, pick) {
            (Found::Names(names), Pick::Legacy) => text_or_absent(&names.legacy),
            (Found::Names(names), Pick::DisplayName) => text_or_absent(&names.display),
            (Found::Name(name), Pick::Name) => text_or_absent(name),
            (Found::Owner(owner), Pick::Owner) => owner.value(),
            (Found::Owner(Owner::Avatar(avatar)), Pick::Person) => avatar.value(),
            (Found::Described(described), Pick::Placement) => described.placement.value(),
            (Found::Described(described), Pick::Distance) => Value::Float(described.distance),
            // A list is no field's value, nor an avatar or a group found
            // by name.
            (Found::Listed | Found::Avatar(_) | Found::Group(_) | Found::Here, _) => Value::Absent,
            _ => Value::Absent,
        }
    }
}

/// The value of a lazy field.
#[derive(Debug, Clone, PartialEq)]
pub struct Lazy {
    /// What the bot has without asking; absent where it has nothing, and
    /// where it knows there is nothing (`null`).
    pub ready: Value,
    /// Ready with null: the bot knows without asking that the field has
    /// no value. Only a `lazy<T?>` is, and it has no lookup then.
    pub null: bool,
    /// What would be looked up; none where no lookup can give the value.
    pub lookup: Option<Lookup>,
    pub pick: Pick,
}

/// What reading a value comes to.
#[derive(Debug, Clone, PartialEq)]
pub enum Read {
    Value(Value),
    /// This lookup has to be made first; `must` where `must()` asked for
    /// it.
    Needs {
        lookup: Lookup,
        must: bool,
    },
    /// `must()` cannot give its value.
    Must,
}

impl Lazy {
    /// Reads the value with `method`, or as `get()` reads it where no
    /// method is written, after the lookups `outcomes` tells of.
    fn read(&self, method: Option<&Step>, outcomes: &dyn Fn(&Lookup) -> Option<Outcome>) -> Read {
        let must = method == Some(&Step::Must);
        match method {
            Some(Step::Quick) => return Read::Value(self.ready.clone()),
            Some(Step::Ready) => return Read::Value(Value::Bool(self.is_ready())),
            _ => {}
        }
        if self.null {
            return Read::Value(Value::Absent);
        }
        // Whether the value, absent or not, is what the field holds: a
        // `lazy<T?>` looked up as null holds null, which `must()` gives.
        let (value, settled) = match (&self.ready, self.lookup) {
            (Value::Absent, Some(lookup)) => match outcomes(&lookup) {
                None => return Read::Needs { lookup, must },
                Some(Ok(found)) => (found.pick(self.pick), self.pick.optional()),
                Some(Err(_)) => (Value::Absent, false),
            },
            (ready, _) => (ready.clone(), false),
        };
        match must && value.is_absent() && !settled {
            true => Read::Must,
            false => Read::Value(value),
        }
    }

    /// Whether the bot has the value without asking: a value, or null
    /// that it knows of.
    pub fn is_ready(&self) -> bool {
        self.null || !self.ready.is_absent()
    }
}

fn text_or_absent(text: &str) -> Value {
    match text.is_empty() {
        true => Value::Absent,
        false => Value::Text(text.to_string()),
    }
}

impl Value {
    /// An avatar. `name` is the legacy name where the grid's message
    /// carries it; what it leaves out comes from `known`, when the bot
    /// has looked the avatar up before.
    pub fn avatar(uuid: Uuid, name: &str, known: Option<&Names>) -> Value {
        let name = match (name.is_empty(), known) {
            (true, Some(names)) => text_or_absent(&names.legacy),
            _ => text_or_absent(name),
        };
        let display = known.map_or(Value::Absent, |names| text_or_absent(&names.display));
        let names = Some(Lookup::Names(uuid));
        Value::Record(Record {
            ty: Type::Avatar,
            fields: vec![
                ("uuid", Value::Uuid(uuid)),
                ("name", Value::lazy(name, names, Pick::Legacy)),
                ("display_name", Value::lazy(display, names, Pick::DisplayName)),
            ],
        })
    }

    /// A group, with its name where the bot knows it.
    pub fn group(uuid: Uuid, name: &str) -> Value {
        let name = Value::lazy(text_or_absent(name), Some(Lookup::Group(uuid)), Pick::Name);
        Value::Record(Record {
            ty: Type::Group,
            fields: vec![("uuid", Value::Uuid(uuid)), ("name", name)],
        })
    }

    /// An object. `owner` is an avatar or a group, or absent while the
    /// grid has not said who owns the object; it is looked up by the
    /// object's UUID, and an object without one has no lookup. An object
    /// with a UUID has its `placement` and its `distance`, ready where
    /// `described` gives them and looked up by the UUID otherwise; one
    /// without has neither. An object that carries what is described is
    /// an element of the objects nearby: its owner is as the simulator
    /// gave it, and null where it gave none or the restrictions hide it.
    pub fn object(uuid: Option<Uuid>, name: &str, owner: Value, claimed_owner: &str, described: Option<Described>) -> Value {
        let owner = match (described, owner) {
            (Some(_), Value::Absent) => Value::lazy_null(Pick::Owner),
            (_, owner) => Value::lazy(owner, uuid.map(Lookup::Owner), Pick::Owner),
        };
        let mut fields = vec![
            ("uuid", uuid.map_or(Value::Absent, Value::Uuid)),
            ("name", Value::Text(name.to_string())),
            ("owner", owner),
            ("claimed_owner", text_or_absent(claimed_owner)),
        ];
        if let Some(uuid) = uuid {
            let lookup = Some(Lookup::Object(uuid));
            let (placement, distance) = match described {
                Some(described) => (described.placement.value(), Value::Float(described.distance)),
                None => (Value::Absent, Value::Absent),
            };
            fields.push(("placement", Value::lazy(placement, lookup, Pick::Placement)));
            fields.push(("distance", Value::lazy(distance, lookup, Pick::Distance)));
        }
        Value::Record(Record { ty: Type::Object, fields })
    }

    /// A lazy value, ready with `ready`, or with nothing where it is
    /// absent.
    pub fn lazy(ready: Value, lookup: Option<Lookup>, pick: Pick) -> Value {
        Value::Lazy(Box::new(Lazy {
            ready,
            null: false,
            lookup,
            pick,
        }))
    }

    /// A `lazy<T?>` ready with null: the bot knows it has no value.
    pub fn lazy_null(pick: Pick) -> Value {
        Value::Lazy(Box::new(Lazy {
            ready: Value::Absent,
            null: true,
            lookup: None,
            pick,
        }))
    }

    /// What the value is ready with: a lazy value's ready value, and
    /// every other value itself.
    pub fn ready(&self) -> &Value {
        match self {
            Value::Lazy(lazy) => &lazy.ready,
            value => value,
        }
    }

    pub fn system(name: &str) -> Value {
        Value::Record(Record {
            ty: Type::System,
            fields: vec![("name", Value::Text(name.to_string()))],
        })
    }

    pub fn experience(uuid: Uuid, name: &str) -> Value {
        let name = Value::lazy(text_or_absent(name), Some(Lookup::Experience(uuid)), Pick::Name);
        Value::Record(Record {
            ty: Type::Experience,
            fields: vec![("uuid", Value::Uuid(uuid)), ("name", name)],
        })
    }

    /// The names of an enum as a list of its values.
    fn kinds(kinds: &[perms::Kind]) -> Value {
        let named = |kind: &perms::Kind| Value::Enum(Type::RequestKind, kind.name());
        Value::List(kinds.iter().map(named).collect())
    }

    pub fn is_absent(&self) -> bool {
        matches!(self, Value::Absent)
    }

    /// The value of `lower()`: a text with every letter in lower case,
    /// and an absent value as it is.
    pub fn lower(&self) -> Value {
        match self {
            Value::Text(text) => Value::Text(text.to_lowercase()),
            value => value.clone(),
        }
    }

    /// The value of `count()`: how many values a list holds, as an
    /// `int`; absent for an absent list, and for any other value, which
    /// `count()` follows nowhere a type is checked.
    pub fn count(&self) -> Value {
        match self {
            Value::List(values) => Value::Int(i64::try_from(values.len()).unwrap_or(i64::MAX)),
            _ => Value::Absent,
        }
    }

    /// The value of `into<T>()`: this value as one of the type `to`, as
    /// the table of casts says; absent where it does not convert, and for
    /// an absent value. A `float` gives the whole number towards zero, an
    /// `int` the nearest `float`, a text what `read` reads of it, and a
    /// value as text what `show` writes.
    pub fn cast(&self, to: Type) -> Value {
        match (self, to) {
            (Value::Int(number), Type::Float) => Value::Float(*number as f32),
            (Value::Float(number), Type::Int) => {
                // `i64::MAX` as an `f32` is 2^63, one past it.
                let whole = number.trunc();
                match number.is_finite() && whole >= i64::MIN as f32 && whole < i64::MAX as f32 {
                    true => Value::Int(whole as i64),
                    false => Value::Absent,
                }
            }
            (Value::Amount(sum), Type::Int) => Value::Int(i64::from(*sum)),
            (Value::Int(number), Type::Amount) => match u32::try_from(*number) {
                Ok(sum) if sum <= MAX_AMOUNT => Value::Amount(sum),
                _ => Value::Absent,
            },
            (Value::Int(_) | Value::Float(_) | Value::Amount(_) | Value::Uuid(_) | Value::Duration(_), Type::String) => {
                Value::Text(self.show())
            }
            (Value::Text(text), Type::Int | Type::Float | Type::Uuid) => read(to, text).unwrap_or(Value::Absent),
            _ => Value::Absent,
        }
    }

    /// The value one step further along a path: a field, or a time in a
    /// zone. A field of an absent value is absent too.
    fn step(&self, step: &Step) -> Value {
        match (self, step) {
            (Value::Time(seconds), Step::Zone(zone)) => match zones::local_time(zone, *seconds) {
                Some(shown) => Value::local_time(shown),
                None => Value::Absent,
            },
            (Value::Record(record), Step::Field(name)) => record.step(name),
            _ => Value::Absent,
        }
    }

    /// A moment in a time zone: a `localtime` of its seven parts.
    pub fn local_time(shown: LocalTime) -> Value {
        let civil = shown.civil;
        let int = |part: u8| Value::Int(i64::from(part));
        Value::Record(Record {
            ty: Type::LocalTime,
            fields: vec![
                ("year", Value::Int(civil.year)),
                ("month", int(civil.month)),
                ("day", int(civil.day)),
                ("hour", int(civil.hour)),
                ("minute", int(civil.minute)),
                ("second", int(civil.second)),
                ("weekday", Value::Enum(Type::Weekday, shown.weekday)),
            ],
        })
    }

    /// The value at `path` from here, with a lazy field read as what it
    /// is ready with: as `quick()` reads it, and `ready()` as it reads.
    /// A handler written in Rust gives the names of the fields.
    pub fn at<S: AsStep>(&self, path: &[S]) -> Value {
        let path: Vec<Step> = path.iter().map(AsStep::as_step).collect();
        match self.read(&path, &|_| Some(Err(String::new()))) {
            Read::Value(value) => value,
            Read::Needs { .. } | Read::Must => Value::Absent,
        }
    }

    /// Reads the value at `path` from here. A lazy field is read with the
    /// method that follows it, or as `get()` reads it where none does:
    /// what it is ready with, or else what the lookup in `outcomes` gave,
    /// absent where it failed; where `outcomes` has no outcome for its
    /// lookup yet, that lookup is needed. A field of an absent value is
    /// absent.
    pub fn read(&self, path: &[Step], outcomes: &dyn Fn(&Lookup) -> Option<Outcome>) -> Read {
        let mut value = match self {
            Value::Lazy(lazy) => match lazy.read(None, outcomes) {
                Read::Value(value) => value,
                other => return other,
            },
            value => value.clone(),
        };
        let mut steps = path.iter().peekable();
        while let Some(step) = steps.next() {
            // `lower()` maps the value at hand: a lazy field before it
            // was read already, with its method or as `get()`.
            if *step == Step::Lower {
                value = value.lower();
                continue;
            }
            // So does `count()`.
            if *step == Step::Count {
                value = value.count();
                continue;
            }
            // And `into<T>()`.
            if let Step::Into(to) = step {
                value = value.cast(*to);
                continue;
            }
            value = value.step(step);
            if let Value::Lazy(lazy) = &value {
                let method = steps.next_if(|step| step.is_lazy_method());
                value = match lazy.read(method, outcomes) {
                    Read::Value(value) => value,
                    other => return other,
                };
            }
        }
        Read::Value(value)
    }

    /// The lookups of the lazy values in it that are not ready, through
    /// its records, its lists and what its lazy values are ready with.
    pub fn pending(&self) -> Vec<Lookup> {
        let mut pending = Vec::new();
        self.gather_pending(&mut pending);
        pending
    }

    fn gather_pending(&self, pending: &mut Vec<Lookup>) {
        match self {
            Value::Lazy(lazy) => match (&lazy.ready, lazy.lookup) {
                (Value::Absent, Some(lookup)) if !pending.contains(&lookup) => pending.push(lookup),
                (ready, _) => ready.gather_pending(pending),
            },
            Value::Record(record) => record.fields.iter().for_each(|(_, value)| value.gather_pending(pending)),
            Value::List(values) => values.iter().for_each(|value| value.gather_pending(pending)),
            _ => {}
        }
    }

    /// An avatar to be compared by its name: with its `name` read as
    /// `get()` reads it, after the lookups `outcomes` tells of, so that
    /// it is ready. Where `outcomes` has no outcome for the lookup of the
    /// names yet, that lookup is needed. Any other value as it is.
    pub fn named(&self, outcomes: &dyn Fn(&Lookup) -> Option<Outcome>) -> Read {
        let Value::Record(record) = self else {
            return Read::Value(self.clone());
        };
        let Value::Lazy(name) = record.field("name") else {
            return Read::Value(self.clone());
        };
        if record.ty != Type::Avatar || !name.ready.is_absent() {
            return Read::Value(self.clone());
        }
        let found = match name.read(None, outcomes) {
            Read::Value(found) => found,
            other => return other,
        };
        let mut record = record.clone();
        for (field, value) in &mut record.fields {
            if *field == "name" {
                *value = Value::lazy(found.clone(), name.lookup, name.pick);
            }
        }
        Read::Value(Value::Record(record))
    }

    /// The value as the operator log and `handler show` give it.
    pub fn show(&self) -> String {
        match self {
            Value::Text(text) => text.clone(),
            Value::Int(number) => number.to_string(),
            Value::Float(number) => number.to_string(),
            Value::Bool(truth) => truth.to_string(),
            Value::Uuid(uuid) => uuid.to_string(),
            Value::Duration(duration) => format_duration(*duration),
            Value::Time(seconds) => seconds.to_string(),
            Value::Amount(sum) => sum.to_string(),
            Value::Channel(channel) => channel.to_string(),
            Value::Enum(_, name) => name.to_string(),
            Value::Name(name) => name.clone(),
            Value::Lazy(lazy) => lazy.ready.show(),
            Value::Absent => "(absent)".to_string(),
            Value::List(values) => values.iter().map(Value::show).collect::<Vec<_>>().join(", "),
            // `X, Y, Z`.
            Value::Record(record) if record.ty == Type::Vector => {
                let axes = ["x", "y", "z"].map(|axis| record.field(axis).show());
                axes.join(", ")
            }
            // `Region/X/Y/Z`, as a `Location` prints.
            Value::Record(record) if record.ty == Type::Location => {
                let region = record.field("region").show();
                let axes = ["x", "y", "z"].map(|axis| match record.field(axis) {
                    Value::Float(number) => coordinate(*number),
                    other => other.show(),
                });
                format!("{region}/{}", axes.join("/"))
            }
            Value::Record(record) => {
                let name = match record.ready("name") {
                    Value::Text(name) => name.as_str(),
                    _ => "",
                };
                match record.field("uuid") {
                    Value::Uuid(uuid) => whom(*uuid, name),
                    _ => name.to_string(),
                }
            }
        }
    }
}

/// Whether two values are equal: of one type and the same. Texts letter
/// for letter; two `float`s exactly, as numbers, so that a number that is
/// no number equals nothing; an avatar, an object, a group and an experience by UUID,
/// an object without a UUID being equal to nothing; an avatar written by name by
/// its legacy name as `names::full_name` reads it. `None` when one of
/// them is absent, or when an avatar is to be compared by a name the bot
/// does not know: neither `==` nor `!=` holds then.
pub fn equal(left: &Value, right: &Value) -> Option<bool> {
    let same = match (left, right) {
        (Value::Absent, _) | (_, Value::Absent) => return None,
        (Value::Record(record), Value::Name(name)) | (Value::Name(name), Value::Record(record)) => {
            match (record.ty, record.ready("name")) {
                (Type::Avatar, Value::Text(legacy)) => full_name(legacy).as_deref() == Some(name.as_str()),
                (Type::Avatar, _) => return None,
                _ => false,
            }
        }
        (Value::Record(a), Value::Record(b)) => match (a.field("uuid"), b.field("uuid")) {
            (Value::Uuid(a_id), Value::Uuid(b_id)) => a.ty == b.ty && a_id == b_id,
            _ => false,
        },
        (a, b) => a == b,
    };
    Some(same)
}

/// Which of two values is the smaller: of two numbers, two sums and two
/// channels the lesser, of two spans the shorter, of two moments the earlier. `None`
/// when one of them is absent, when the two are of different types, for
/// a type that has no order, and for a `float` that is no number: no
/// comparison holds then.
pub fn order(left: &Value, right: &Value) -> Option<Ordering> {
    match (left, right) {
        (Value::Int(left), Value::Int(right)) => Some(left.cmp(right)),
        (Value::Float(left), Value::Float(right)) => left.partial_cmp(right),
        (Value::Amount(left), Value::Amount(right)) => Some(left.cmp(right)),
        (Value::Channel(left), Value::Channel(right)) => Some(left.cmp(right)),
        (Value::Duration(left), Value::Duration(right)) => Some(left.cmp(right)),
        (Value::Time(left), Value::Time(right)) => Some(left.cmp(right)),
        _ => None,
    }
}

/// Where in a text another is looked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Anywhere in it.
    Inside,
    Start,
    End,
}

/// Whether the text `part` is in `text` at `place`, compared letter for
/// letter. `None` when one of them is absent or no text, and when `part`
/// is the empty text, which every text contains: no test holds then,
/// with `not` or without.
pub fn within(text: &Value, part: &Value, place: Place) -> Option<bool> {
    match (text, part) {
        (Value::Text(text), Value::Text(part)) if !part.is_empty() => Some(match place {
            Place::Inside => text.contains(part.as_str()),
            Place::Start => text.starts_with(part.as_str()),
            Place::End => text.ends_with(part.as_str()),
        }),
        _ => None,
    }
}

/// A value in the form a pause key is kept in, which can be hashed.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Key {
    Text(String),
    Int(i64),
    /// The bits of a `float`, with `-0.0` kept as `0.0`.
    Float(u32),
    Bool(bool),
    Uuid(Uuid),
    Duration(Duration),
    Time(u64),
    Amount(u32),
    Channel(i32),
    Enum(&'static str),
}

impl Key {
    pub fn show(&self) -> String {
        match self {
            Key::Text(text) => text.clone(),
            Key::Int(number) => number.to_string(),
            Key::Float(bits) => f32::from_bits(*bits).to_string(),
            Key::Bool(truth) => truth.to_string(),
            Key::Uuid(uuid) => uuid.to_string(),
            Key::Duration(duration) => format_duration(*duration),
            Key::Time(seconds) => seconds.to_string(),
            Key::Amount(sum) => sum.to_string(),
            Key::Channel(channel) => channel.to_string(),
            Key::Enum(name) => name.to_string(),
        }
    }
}

/// The key form of a value: an avatar, an object and a group by their
/// UUID. `None` for a value that has none, an absent one among them.
pub fn key(value: &Value) -> Option<Key> {
    Some(match value {
        Value::Text(text) => Key::Text(text.clone()),
        Value::Int(number) => Key::Int(*number),
        // `0.0` and `-0.0` are equal, and so one key.
        Value::Float(number) if *number == 0.0 => Key::Float(0.0f32.to_bits()),
        Value::Float(number) => Key::Float(number.to_bits()),
        Value::Bool(truth) => Key::Bool(*truth),
        Value::Uuid(uuid) => Key::Uuid(*uuid),
        Value::Duration(duration) => Key::Duration(*duration),
        Value::Time(seconds) => Key::Time(*seconds),
        Value::Amount(sum) => Key::Amount(*sum),
        Value::Channel(channel) => Key::Channel(*channel),
        Value::Enum(_, name) => Key::Enum(name),
        Value::Record(record) => match record.field("uuid") {
            Value::Uuid(uuid) => Key::Uuid(*uuid),
            _ => return None,
        },
        Value::Lazy(lazy) => return key(&lazy.ready),
        Value::Name(_) | Value::List(_) | Value::Absent => return None,
    })
}

/// Reads a word of a command as a value of the type `ty`. An `Avatar` is
/// a UUID or a name, an `Object`, a `Group` and an `Experience` a UUID.
pub fn read(ty: Type, word: &str) -> Result<Value, String> {
    let not = |form: &str| format!("`{word}` is not {} `{ty}`: {form}", article(ty));
    match ty {
        Type::String | Type::Any => Ok(Value::Text(word.to_string())),
        Type::Int => word.parse().map(Value::Int).map_err(|_| not("a whole number")),
        Type::Float => {
            // Digits, with `-` in front of a negative one and a `.` and
            // digits after it for a fraction: no `+`, no exponent.
            let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
            let unsigned = word.strip_prefix('-').unwrap_or(word);
            let written = match unsigned.split_once('.') {
                Some((whole, fraction)) => digits(whole) && digits(fraction),
                None => digits(unsigned),
            };
            let number = word.parse::<f32>().ok().filter(|number| written && number.is_finite());
            number.map(Value::Float).ok_or_else(|| {
                not("a number in digits, with `-` in front of a negative one and a `.` before its fraction, as `-0.5` or `25`")
            })
        }
        Type::Bool => match word {
            "true" => Ok(Value::Bool(true)),
            "false" => Ok(Value::Bool(false)),
            _ => Err(not("`true` or `false`")),
        },
        Type::Uuid => Uuid::parse_str(word).map(Value::Uuid).map_err(|_| not("a UUID")),
        Type::Duration => parse_duration(word).map(Value::Duration),
        Type::Time => Err("a `time` has no written form; it is compared with another `$` value only".to_string()),
        Type::Amount => {
            let digits = !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_digit());
            let sum = word.parse::<u32>().ok().filter(|sum| digits && *sum <= MAX_AMOUNT);
            sum.map(Value::Amount)
                .ok_or_else(|| not(&format!("a sum of L$ in digits, from 0 to {MAX_AMOUNT}")))
        }
        Type::Channel => {
            // Digits, with `-` in front of a negative one: no `+`.
            let digits = word.strip_prefix('-').unwrap_or(word);
            let written = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
            let channel = word.parse::<i32>().ok().filter(|_| written);
            channel
                .map(Value::Channel)
                .ok_or_else(|| not(&format!("a channel in digits, from {} to {}", i32::MIN, i32::MAX)))
        }
        Type::EntityKind
        | Type::SentBy
        | Type::RequestKind
        | Type::ItemType
        | Type::TransactionKind
        | Type::DialogKind
        | Type::Sitting
        | Type::Placement
        | Type::PlacementMode
        | Type::HeldSit
        | Type::Weekday => {
            let names = ty.names().unwrap_or_default();
            match names.iter().find(|name| **name == word) {
                Some(name) => Ok(Value::Enum(ty, name)),
                None => {
                    let listed: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
                    Err(not(&format!("the names are {}", listed.join(", "))))
                }
            }
        }
        Type::Avatar => match Uuid::parse_str(word) {
            Ok(uuid) => Ok(Value::avatar(uuid, "", None)),
            Err(_) => full_name(word)
                .map(Value::Name)
                .ok_or_else(|| not("a UUID or a name (`First Last`, `first.last` or one word)")),
        },
        Type::Object => match Uuid::parse_str(word) {
            Ok(uuid) => Ok(Value::object(Some(uuid), "", Value::Absent, "", None)),
            Err(_) => Err(not("an object is written as its UUID")),
        },
        Type::Group => match Uuid::parse_str(word) {
            Ok(uuid) => Ok(Value::group(uuid, "")),
            Err(_) => Err(not("a group is written as its UUID")),
        },
        Type::Experience => match Uuid::parse_str(word) {
            Ok(uuid) => Ok(Value::experience(uuid, "")),
            Err(_) => Err(not("an experience is written as its UUID")),
        },
        Type::Vector => {
            // Three numbers with spaces between, each a `float`.
            let numbers: Vec<&str> = word.split_whitespace().collect();
            let axes = match numbers[..] {
                [x, y, z] => [x, y, z].map(|number| match read(Type::Float, number) {
                    Ok(Value::Float(number)) => Some(number),
                    _ => None,
                }),
                _ => [None; 3],
            };
            match axes {
                [Some(x), Some(y), Some(z)] => Ok(vector([x, y, z])),
                _ => Err(not(
                    "a position is three numbers, metres east, north and up, each written as a `float` is, as `128 128 25.5`",
                )),
            }
        }
        Type::System
        | Type::Sender
        | Type::Owner
        | Type::Event
        | Type::Item
        | Type::Request
        | Type::Dialog
        | Type::AvatarState
        | Type::Location
        | Type::LocalTime
        | Type::List(_)
        | Type::Set(_)
        | Type::Lazy(_) => Err(format!("{} `{ty}` has no written form", article(ty))),
    }
}

/// Reads a word as one value of a pause key of the type `ty`: as `read`
/// does, but an `Avatar` is a UUID.
pub fn read_key(ty: Type, word: &str) -> Result<Key, String> {
    if ty == Type::Avatar && Uuid::parse_str(word).is_err() {
        return Err(format!("`{word}` is not a UUID: written out, an `Avatar` of a pause key is a UUID"));
    }
    let value = read(ty, word)?;
    key(&value).ok_or_else(|| format!("`{word}` cannot be a value of a pause key"))
}

/// `a` or `an`, as the type's name asks for.
pub fn article(ty: Type) -> &'static str {
    match ty {
        Type::Int
        | Type::Avatar
        | Type::Object
        | Type::EntityKind
        | Type::Event
        | Type::Owner
        | Type::Amount
        | Type::ItemType
        | Type::Item
        | Type::Experience
        | Type::AvatarState
        | Type::Any => "an",
        _ => "a",
    }
}

/// Who gave the command that sent something: the `by` of a `sent` event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SentBy {
    Operator,
    Handler,
    Rlv,
    Bot,
}

impl SentBy {
    pub fn name(self) -> &'static str {
        match self {
            SentBy::Operator => "operator",
            SentBy::Handler => "handler",
            SentBy::Rlv => "rlv",
            SentBy::Bot => "bot",
        }
    }
}

/// An avatar: who sent something, who it went to, who owns an object.
#[derive(Debug, Clone, PartialEq)]
pub struct Avatar {
    pub uuid: Uuid,
    /// The legacy name, `First Last`, when the bot knows it.
    pub name: Option<String>,
    pub display_name: Option<String>,
}

fn known_text(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.to_string())
}

impl Avatar {
    /// An avatar. `name` is the legacy name where the grid's message
    /// carries it; what it leaves out comes from `known`, when the bot
    /// has looked the avatar up before.
    pub fn new(uuid: Uuid, name: &str, known: Option<&Names>) -> Avatar {
        let name = match (name.is_empty(), known) {
            (true, Some(names)) => known_text(&names.legacy),
            _ => known_text(name),
        };
        Avatar {
            uuid,
            name,
            display_name: known.and_then(|names| known_text(&names.display)),
        }
    }

    /// The avatar as the value a filter, a pause key and an action read.
    pub fn value(&self) -> Value {
        let name = self.name.as_deref().unwrap_or_default();
        let names = self.display_name.as_ref().map(|display| Names {
            legacy: name.to_string(),
            display: display.clone(),
        });
        Value::avatar(self.uuid, name, names.as_ref())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub uuid: Uuid,
    pub name: Option<String>,
}

impl Group {
    /// A group with the name the bot knows for it, if it knows one.
    pub fn new(uuid: Uuid, name: &str) -> Group {
        Group {
            uuid,
            name: known_text(name),
        }
    }

    /// The group as the value a filter, a pause key and an action read.
    pub fn value(&self) -> Value {
        Value::group(self.uuid, self.name.as_deref().unwrap_or_default())
    }
}

/// Who owns an object.
#[derive(Debug, Clone, PartialEq)]
pub enum Owner {
    Avatar(Avatar),
    Group(Group),
}

impl Owner {
    fn value(&self) -> Value {
        match self {
            Owner::Avatar(avatar) => avatar.value(),
            Owner::Group(group) => group.value(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Object {
    /// Absent for an object the grid has not named by its UUID.
    pub uuid: Option<Uuid>,
    pub name: String,
    /// Absent while the grid has not said who owns the object.
    pub owner: Option<Owner>,
    pub claimed_owner: Option<String>,
    /// Where the object is and how far, as the simulator has described
    /// it: only the `View` gives it, for an element of the objects
    /// nearby. Absent on the object of an event, whose `placement` and
    /// `distance` are looked up.
    pub described: Option<Described>,
}

impl Object {
    pub fn value(&self) -> Value {
        let owner = self.owner.as_ref().map_or(Value::Absent, Owner::value);
        let claimed = self.claimed_owner.as_deref().unwrap_or_default();
        Value::object(self.uuid, &self.name, owner, claimed, self.described)
    }
}

/// Where an object is: the enum `Placement` of a filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// On the HUD of the bot's avatar.
    Hud,
    /// Worn by the bot's avatar elsewhere.
    Worn,
    /// Worn by another avatar.
    WornBy,
    /// In the region.
    InWorld,
}

impl Placement {
    pub fn name(self) -> &'static str {
        match self {
            Placement::Hud => "hud",
            Placement::Worn => "worn",
            Placement::WornBy => "worn_by",
            Placement::InWorld => "in_world",
        }
    }

    /// The placement the session tells: none for an object it has not
    /// described.
    pub fn of(placement: &russel_protocol::session::Placement) -> Option<Placement> {
        use russel_protocol::session::Placement as Told;
        match placement {
            Told::Hud => Some(Placement::Hud),
            Told::Worn => Some(Placement::Worn),
            Told::WornBy(_) => Some(Placement::WornBy),
            Told::InWorld => Some(Placement::InWorld),
            Told::Unknown => None,
        }
    }

    fn value(self) -> Value {
        Value::Enum(Type::Placement, self.name())
    }
}

/// What the simulator has described of an object: where it is, and how
/// far from the avatar in metres, as `scan` measures it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Described {
    pub placement: Placement,
    pub distance: f32,
}

/// The grid itself, or a service of it.
#[derive(Debug, Clone, PartialEq)]
pub struct System {
    pub name: String,
}

/// Who or what sent an instant message or said a line of chat.
#[derive(Debug, Clone, PartialEq)]
pub enum Sender {
    Avatar(Avatar),
    Object(Object),
    System(System),
}

impl Sender {
    fn value(&self) -> Value {
        match self {
            Sender::Avatar(avatar) => avatar.value(),
            Sender::Object(object) => object.value(),
            Sender::System(system) => Value::system(&system.name),
        }
    }
}

/// An instant message the avatar received: `im:avatar`, `im:object` or
/// `im:system`, by its sender.
#[derive(Debug, Clone, PartialEq)]
pub struct Im {
    /// When the bot learned of the message, in seconds since 1970.
    pub time: u64,
    pub sender: Sender,
    pub text: String,
    /// The grid stored the message while the avatar was offline.
    pub offline: bool,
    /// When a stored message was sent, in seconds since 1970.
    pub sent_at: Option<u64>,
}

/// An instant message an `im` command sent: `sent:im`.
#[derive(Debug, Clone, PartialEq)]
pub struct SentIm {
    pub time: u64,
    pub to: Avatar,
    pub text: String,
    /// It went out as an automatic response.
    pub auto: bool,
    pub by: SentBy,
}

/// The kind a line of local chat is recorded under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatKind {
    Whisper,
    Say,
    Shout,
    /// A script's error, as the simulator tells it.
    Debug,
    /// What a script says to the whole region.
    Region,
    /// What a script says to its owner alone.
    Owner,
    /// What a script says to the avatar alone.
    Direct,
}

impl ChatKind {
    pub const ALL: [ChatKind; 7] = [
        ChatKind::Whisper,
        ChatKind::Say,
        ChatKind::Shout,
        ChatKind::Debug,
        ChatKind::Region,
        ChatKind::Owner,
        ChatKind::Direct,
    ];

    /// The kind as the message log names it.
    pub fn name(self) -> &'static str {
        match self {
            ChatKind::Whisper => "whisper",
            ChatKind::Say => "say",
            ChatKind::Shout => "shout",
            ChatKind::Debug => "debug",
            ChatKind::Region => "region",
            ChatKind::Owner => "owner",
            ChatKind::Direct => "direct",
        }
    }

    /// The kind of this name; none for a chat type the bot does not know.
    pub fn parse(name: &str) -> Option<ChatKind> {
        ChatKind::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

/// A line of local chat the avatar heard: `chat:whisper`, `chat:say`,
/// `chat:shout`, `chat:debug`, `chat:region`, `chat:owner` or
/// `chat:direct`, by its kind. Never a line the avatar said itself.
#[derive(Debug, Clone, PartialEq)]
pub struct Chat {
    /// When the bot learned of the line, in seconds since 1970.
    pub time: u64,
    pub kind: ChatKind,
    pub sender: Sender,
    /// The line as it was said.
    pub text: String,
}

/// A line of chat a `say`, `shout` or `whisper` command handed to the
/// simulator connection: `sent:chat`.
#[derive(Debug, Clone, PartialEq)]
pub struct SentChat {
    pub time: u64,
    /// The channel it was said on.
    pub channel: i32,
    /// The line as it went out.
    pub text: String,
    pub by: SentBy,
}

/// What a group message the avatar received is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupKind {
    /// A line of the group's chat.
    Chat,
    Notice,
}

/// A group message the avatar received: `group:chat` or `group:notice`,
/// by its kind. Never a line the avatar said itself, nor one RLV blocks.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupHeard {
    /// When the bot took the message, in seconds since 1970.
    pub time: u64,
    pub kind: GroupKind,
    /// The group whose chat or notice it is.
    pub group: Group,
    /// Who said or sent it; absent where the message does not give their
    /// UUID.
    pub sender: Option<Avatar>,
    pub text: String,
    /// A notice's subject, where it has one.
    pub subject: Option<String>,
    /// The name of the item attached to a notice, where it has one.
    pub attachment: Option<String>,
    /// A notice the grid stored while the avatar was offline.
    pub offline: bool,
    /// When a stored notice was sent, in seconds since 1970.
    pub sent_at: Option<u64>,
}

/// A line a `group chat` command handed to the simulator connection:
/// `sent:group`.
#[derive(Debug, Clone, PartialEq)]
pub struct SentGroup {
    pub time: u64,
    /// The group the line was said in.
    pub to: Group,
    pub text: String,
    pub by: SentBy,
}

/// How the avatar sits: the type `Sitting` of a filter. That name is
/// taken here by what the session tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SitKind {
    /// On an object.
    Object,
    /// On the ground, where the bot sat it.
    Ground,
    /// Not at all: it stands.
    None,
}

impl SitKind {
    pub fn name(self) -> &'static str {
        match self {
            SitKind::Object => "object",
            SitKind::Ground => "ground",
            SitKind::None => "none",
        }
    }
}

/// Where the bot's avatar is and how it sits.
#[derive(Debug, Clone, PartialEq)]
pub struct AvatarState {
    pub region: String,
    /// Where the avatar is in the region: metres east, north and up.
    /// Absent while it sits on an object the simulator has not placed.
    pub position: Option<Vector3>,
    /// The position as the simulator last reported it: in the region
    /// while the avatar stands, relative to its seat while it sits on an
    /// object. Absent after a teleport or on a new seat, until the next
    /// report.
    pub raw: Option<Vector3>,
    pub sitting: SitKind,
    /// What the avatar sits on, while `sitting` is `Object`: without a
    /// `uuid` for a seat the simulator has not named, and with an empty
    /// `name` until the simulator has told it.
    pub seat: Option<Object>,
}

impl AvatarState {
    /// The state as the value a filter, a pause key and an action read:
    /// a record with its positions as `Vector`s, and its seat an `Object`
    /// whose owner is looked up by the seat's UUID.
    pub fn value(&self) -> Value {
        let vector = |position: Option<Vector3>| position.map_or(Value::Absent, vector);
        Value::Record(Record {
            ty: Type::AvatarState,
            fields: vec![
                ("region", Value::Text(self.region.clone())),
                ("position", vector(self.position)),
                ("raw", vector(self.raw)),
                ("sitting", Value::Enum(Type::Sitting, self.sitting.name())),
                ("seat", self.seat.as_ref().map_or(Value::Absent, Object::value)),
            ],
        })
    }
}

/// A place as the `Location` a filter reads: the region's name, and
/// each coordinate a `float`.
pub fn location(location: &Location) -> Value {
    let [x, y, z] = location.position;
    Value::Record(Record {
        ty: Type::Location,
        fields: vec![
            ("region", Value::Text(location.region.clone())),
            ("x", Value::Float(x)),
            ("y", Value::Float(y)),
            ("z", Value::Float(z)),
        ],
    })
}

/// The name of the `HeldSit` a held sit state is: `object` for a seat,
/// whose UUID is the `seat` of a `placement` event.
fn held_sit(sit: &SitState) -> &'static str {
    match sit {
        SitState::Object(_) => "object",
        SitState::Ground => "ground",
        SitState::Stand => "stand",
        SitState::Unchanged => "unchanged",
    }
}

/// A position as a `Vector`.
fn vector([x, y, z]: Vector3) -> Value {
    Value::Record(Record {
        ty: Type::Vector,
        fields: vec![("x", Value::Float(x)), ("y", Value::Float(y)), ("z", Value::Float(z))],
    })
}

/// The avatar's state from what a session tells: the region, the position
/// and the position as the simulator reported it, whether the seat has
/// been placed (so that `position` is worked out from it), how the avatar
/// sits, and the seat's name as far as it is known.
pub fn avatar_state(
    region: &str,
    position: Option<Vector3>,
    raw: Option<Vector3>,
    seat_placed: bool,
    sitting: Sitting,
    seat_name: &str,
) -> AvatarState {
    let seat = |uuid: Option<Uuid>| Object {
        uuid,
        name: seat_name.to_string(),
        owner: None,
        claimed_owner: None,
        described: None,
    };
    let (sitting, seat) = match sitting {
        Sitting::Object(prim) => (SitKind::Object, Some(seat(Some(prim)))),
        Sitting::Unnamed => (SitKind::Object, Some(seat(None))),
        Sitting::Ground => (SitKind::Ground, None),
        Sitting::Standing => (SitKind::None, None),
    };
    // Until the seat is placed, the position a session holds is still
    // the one from before the sit.
    let position = position.filter(|_| sitting != SitKind::Object || seat_placed);
    AvatarState {
        region: region.to_string(),
        position,
        raw,
        sitting,
        seat,
    }
}

/// The avatar's state changed: `state`.
#[derive(Debug, Clone, PartialEq)]
pub struct StateChange {
    /// When the bot saw the change, in seconds since 1970.
    pub time: u64,
    /// The state as it is; absent where the avatar has none.
    pub state: Option<AvatarState>,
    /// The state as it was when the bot last looked.
    pub old: Option<AvatarState>,
}

/// Which way a command moved the avatar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveKind {
    /// A teleport: `tp`, to a landmark, to a place on the map, or by a
    /// teleport offer.
    Tp,
    /// A sit, on an object or on the ground.
    Sit,
    Stand,
}

/// A command that moves the avatar has been handed to the simulator
/// connection, whatever comes of it: `moved:tp`, `moved:sit` or
/// `moved:stand`.
#[derive(Debug, Clone, PartialEq)]
pub struct Moved {
    pub time: u64,
    pub kind: MoveKind,
    /// Whose command it was.
    pub by: SentBy,
    /// The handler that gave it, with `by` as `handler`.
    pub handler: Option<String>,
    /// Who sent the forced RLV command, with `by` as `rlv`.
    pub sender: Option<Who>,
    /// Where a `tp` command goes: the region and the position it
    /// resolved to. Absent on every other teleport.
    pub to: Option<Location>,
    /// What a sit is on. Absent for the ground.
    pub object: Option<Uuid>,
}

/// How a teleport ended: `teleport:arrived` for one inside the region
/// the avatar is in, `teleport:failed` with the grid's reason.
#[derive(Debug, Clone, PartialEq)]
pub struct TeleportEnded {
    pub time: u64,
    /// Why it failed, when it did.
    pub failed: Option<String>,
}

/// What a session tells of the avatar's login and of its end.
#[derive(Debug, Clone, PartialEq)]
pub enum SessionKind {
    /// The avatar is in a region for the first time after a login:
    /// `session:login`, with the region's name.
    Login { region: String },
    /// A session ended that the bot did not end itself: `session:lost`,
    /// with why.
    Lost { reason: String },
}

/// `session:login` or `session:lost`.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionChange {
    pub time: u64,
    pub kind: SessionKind,
}

/// The avatar arrived in a region or left one for another.
#[derive(Debug, Clone, PartialEq)]
pub enum RegionKind {
    /// `region:entered`, with the region's name.
    Entered { region: String },
    /// `region:left`.
    Left,
}

/// `region:entered` or `region:left`.
#[derive(Debug, Clone, PartialEq)]
pub struct RegionChange {
    pub time: u64,
    pub kind: RegionKind,
}

/// What became of a sit on an object.
#[derive(Debug, Clone, PartialEq)]
pub enum SitChangeKind {
    /// The simulator confirmed a sit: `sit:seated`, on the prim it named,
    /// with the object the bot asked for when the sit was the bot's.
    Seated { object: Uuid, requested: Option<Uuid> },
    /// The avatar, which was seated on an object, no longer is:
    /// `sit:stood`.
    Stood,
    /// A sit the bot asked for failed: `sit:failed`, with why.
    Failed { reason: String },
}

/// `sit:seated`, `sit:stood` or `sit:failed`.
#[derive(Debug, Clone, PartialEq)]
pub struct SitChange {
    pub time: u64,
    pub kind: SitChangeKind,
}

/// Whether an item came on the avatar or went from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentKind {
    Attached,
    Detached,
}

/// `attachment:attached` or `attachment:detached`.
#[derive(Debug, Clone, PartialEq)]
pub struct AttachmentChange {
    pub time: u64,
    pub kind: AttachmentKind,
    /// The inventory item.
    pub item: Uuid,
    /// The attachment point's number.
    pub point: u8,
}

/// The avatar wears what it is going to wear after a login:
/// `attachments_restored`. No member of the `attachment` family.
#[derive(Debug, Clone, PartialEq)]
pub struct AttachmentsRestored {
    pub time: u64,
    /// The items the Current Outfit folder lists that were not on the
    /// avatar when it fired, in the order of the folder.
    pub missing: Vec<Uuid>,
    /// Whether the folder was compared with the avatar at all.
    pub compared: bool,
}

/// What happened to a friendship, or to a friend's status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FriendKind {
    /// An avatar accepted the avatar's offer of friendship.
    Begun,
    /// A friend ended the friendship.
    Ended,
    /// A notice made the friend count as online.
    Online,
    /// A notice made the friend count as offline.
    Offline,
}

/// `friend:begun`, `friend:ended`, `friend:online` or `friend:offline`.
#[derive(Debug, Clone, PartialEq)]
pub struct FriendChange {
    pub time: u64,
    pub kind: FriendKind,
    pub avatar: Avatar,
}

/// Whether another avatar came into the region or went out of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NearbyKind {
    /// The list of the region's avatars came to hold it.
    Arrived,
    /// The list held it and holds it no longer.
    Left,
}

/// `avatar:arrived` or `avatar:left`: another avatar, read off
/// `$nearby.avatars`.
#[derive(Debug, Clone, PartialEq)]
pub struct NearbyChange {
    pub time: u64,
    pub kind: NearbyKind,
    pub avatar: Avatar,
}

/// Text the simulator sent for the avatar's user to read: `alert`.
#[derive(Debug, Clone, PartialEq)]
pub struct Alert {
    pub time: u64,
    pub text: String,
}

/// Whether the bot works towards the placement it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementMode {
    Holding,
    /// The avatar stays where commands put it.
    Manual,
}

impl PlacementMode {
    pub fn name(self) -> &'static str {
        match self {
            PlacementMode::Holding => "holding",
            PlacementMode::Manual => "manual",
        }
    }
}

/// The placement mode or the held placement changed: `placement`. The
/// handler that holds the placement raises it.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacementChange {
    pub time: u64,
    pub mode: PlacementMode,
    /// The held location; absent while none is held.
    pub location: Option<Location>,
    /// The held sit state.
    pub sit: SitState,
}

/// Something of the inventory, as far as an event tells of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// The item or folder as it lies in the inventory, where the offer
    /// says which: an avatar's does, an object's does not.
    pub uuid: Option<Uuid>,
    pub name: String,
    /// The asset type as `inventory` names it: `notecard`, `object`,
    /// `folder`. The documents call the field `type`.
    pub ty: &'static str,
}

impl Item {
    fn value(&self) -> Value {
        Value::Record(Record {
            ty: Type::Item,
            fields: vec![
                ("uuid", self.uuid.map_or(Value::Absent, Value::Uuid)),
                ("name", Value::Text(self.name.clone())),
                ("type", Value::Enum(Type::ItemType, self.ty)),
            ],
        })
    }
}

/// An experience a script asks the avatar to take part in.
#[derive(Debug, Clone, PartialEq)]
pub struct Experience {
    pub uuid: Uuid,
    /// Its name, once the grid has told it.
    pub name: Option<String>,
}

impl Experience {
    fn value(&self) -> Value {
        Value::experience(self.uuid, self.name.as_deref().unwrap_or_default())
    }
}

/// What a request asks for, as one value: its kind, or `multiple` for a
/// script that asks for several permissions at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestKind {
    One(perms::Kind),
    Multiple,
}

impl RequestKind {
    pub fn name(self) -> &'static str {
        match self {
            RequestKind::One(kind) => kind.name(),
            RequestKind::Multiple => "multiple",
        }
    }

    /// The value of this bare name; none for a name outside the set.
    pub fn parse(name: &str) -> Option<RequestKind> {
        match name {
            "multiple" => Some(RequestKind::Multiple),
            name => perms::Kind::parse(name).map(RequestKind::One),
        }
    }
}

/// What a request asks for, with what its sort adds.
#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    /// A teleport offer.
    Tp,
    /// An avatar asks to be teleported to the bot's avatar.
    TpRequest,
    /// A friendship offer.
    Friend,
    /// An inventory offer of this item.
    Inventory { item: Item },
    /// An invitation into `group`. `fee` is what joining costs, 0 for
    /// nothing; `inviter_name` the inviter as the invitation names it.
    Group { group: Group, fee: u32, inviter_name: String },
    /// A script asks for permissions. `granted` are those of them RLV
    /// has the bot grant whatever a handler decides.
    Script { granted: Vec<perms::Kind> },
    /// A script asks the avatar to take part in an experience.
    Experience { experience: Experience },
}

/// A request began to wait: `request:tp`, `request:tprequest`,
/// `request:friend`, `request:inventory`, `request:group`,
/// `request:script` or `request:experience`, by what it asks for.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    /// When it began to wait, in seconds since 1970.
    pub time: u64,
    /// The number it waits under, which `accept KIND #NUMBER` names.
    pub number: u64,
    /// Every kind of the request; one, but for a script that asks for
    /// several.
    pub kinds: Vec<perms::Kind>,
    /// Who sent it: an avatar or an object. Absent only for an
    /// invitation whose inviter the grid did not find.
    pub sender: Option<Sender>,
    /// What the offer or request says, where it says anything.
    pub text: Option<String>,
    pub asked: Asked,
}

impl Request {
    /// The one kind of the request, or `multiple` when it has several.
    pub fn kind(&self) -> RequestKind {
        match self.kinds[..] {
            [kind] => RequestKind::One(kind),
            _ => RequestKind::Multiple,
        }
    }

    /// The permissions a script asks for: the same as `kinds`.
    pub fn permissions(&self) -> &[perms::Kind] {
        &self.kinds
    }

    /// The kind and the `who` of the `accept` or `decline` command that
    /// names this request: its first kind and `#` with its number, or
    /// `group` and the group's UUID for an invitation, which those
    /// commands name by its group.
    pub fn command_words(&self) -> Option<(String, String)> {
        match &self.asked {
            Asked::Group { group, .. } => Some((perms::Kind::Group.name().to_string(), group.uuid.to_string())),
            _ => {
                let kind = self.kinds.first()?;
                Some((kind.name().to_string(), format!("#{}", self.number)))
            }
        }
    }

    /// What a filter reads of the request beside its type and time.
    fn fields(&self) -> Vec<(&'static str, Value)> {
        let sender = self.sender.as_ref().map_or(Value::Absent, Sender::value);
        let number = i64::try_from(self.number).unwrap_or(i64::MAX);
        let mut fields = vec![
            ("number", Value::Int(number)),
            ("kind", Value::Enum(Type::RequestKind, self.kind().name())),
            ("kinds", Value::kinds(&self.kinds)),
            ("sender", sender),
            ("text", self.text.as_deref().map_or(Value::Absent, text_or_absent)),
        ];
        match &self.asked {
            Asked::Tp | Asked::TpRequest | Asked::Friend => {}
            Asked::Inventory { item } => fields.push(("item", item.value())),
            Asked::Group { group, fee, inviter_name } => fields.extend([
                ("group", group.value()),
                ("fee", Value::Amount(*fee)),
                ("inviter_name", Value::Text(inviter_name.clone())),
            ]),
            Asked::Script { granted } => fields.extend([
                ("permissions", Value::kinds(self.permissions())),
                ("granted", Value::kinds(granted)),
            ]),
            Asked::Experience { experience } => fields.push(("experience", experience.value())),
        }
        fields
    }

    /// Who sent the request, as the operator log names them: an avatar
    /// with its name and UUID, an object with its name, its UUID where
    /// the request gives it, and its owner.
    fn sender_words(&self) -> String {
        let avatar = |avatar: &Avatar| whom(avatar.uuid, avatar.name.as_deref().unwrap_or_default());
        // An invitation names its inviter, whether the grid found one.
        if let Asked::Group { inviter_name, .. } = &self.asked {
            return match &self.sender {
                Some(Sender::Avatar(inviter)) => format!("{inviter_name} <{}>", inviter.uuid),
                _ => inviter_name.clone(),
            };
        }
        match &self.sender {
            Some(Sender::Avatar(sender)) => avatar(sender),
            Some(Sender::Object(object)) => {
                let named = match object.uuid {
                    Some(uuid) => format!("{} <{uuid}>", object.name),
                    None => format!("the object \"{}\"", object.name),
                };
                let owner = match (&object.owner, &object.claimed_owner) {
                    (Some(Owner::Avatar(owner)), _) if owner.name.is_some() => format!(" of {}", avatar(owner)),
                    (Some(Owner::Avatar(owner)), _) => format!(" of the avatar {}", owner.uuid),
                    (Some(Owner::Group(_)), _) => " of a group".to_string(),
                    (None, Some(claimed)) => format!(", said to be of {claimed} (not confirmed)"),
                    (None, None) => String::new(),
                };
                named + &owner
            }
            Some(Sender::System(system)) => system.name.clone(),
            None => String::new(),
        }
    }

    /// The request for the operator log: what it is, what it asks for
    /// and who sent it.
    pub fn describe(&self) -> String {
        let sender = self.sender_words();
        match &self.asked {
            Asked::Tp => format!("teleport offer from {sender}"),
            Asked::TpRequest => format!("request of {sender} to be teleported here"),
            Asked::Friend => format!("friendship offer from {sender}"),
            Asked::Inventory { item } => format!("inventory offer from {sender} ({} {})", item.ty, item.name),
            Asked::Experience { experience } => {
                let named = match &experience.name {
                    Some(name) => format!("the experience \"{name}\" <{}>", experience.uuid),
                    None => format!("the experience {}", experience.uuid),
                };
                format!("request from {sender} to take part in {named}")
            }
            Asked::Script { .. } => {
                let kinds: Vec<&str> = self.kinds.iter().map(|kind| kind.name()).collect();
                format!("permission request ({}) from {sender}", kinds.join(", "))
            }
            Asked::Group { group, fee, .. } => {
                let into = match &group.name {
                    Some(name) => format!("\"{name}\" <{}>", group.uuid),
                    None => format!("the group {}", group.uuid),
                };
                let fee = match fee {
                    0 => String::new(),
                    fee => format!(", which costs L${fee} to join"),
                };
                format!("invitation from {sender} into {into}{fee}")
            }
        }
    }
}

/// A transaction the bot recorded: `money:received`, `money:spent`,
/// `money:paid`, `money:failed` or `money:unconfirmed`, by its kind.
#[derive(Debug, Clone, PartialEq)]
pub struct Money {
    /// When the bot learned the outcome, in seconds since 1970: the
    /// record's time.
    pub time: u64,
    pub kind: txlog::Kind,
    /// The sum, up to `payments::MAX_AMOUNT`.
    pub amount: u32,
    /// The balance the grid reported with it.
    pub balance: Option<i64>,
    /// The avatar or group that paid or was paid: for a payment to an
    /// object, its owner. Absent where the record names nobody.
    pub party: Option<Owner>,
    /// The object of a payment of the bot to an object; its owner is the
    /// party.
    pub object: Option<Object>,
    /// The record's text.
    pub text: String,
    /// The grid's number for the kind of transaction.
    pub code: i32,
    /// Whose command the payment was, on the record of a payment or a fee
    /// of the bot's that settles it; absent on every other.
    pub by: Option<SentBy>,
}

/// What a dialog asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogKind {
    /// A menu of buttons.
    Buttons,
    /// A box for a text.
    Text,
}

impl DialogKind {
    pub fn name(self) -> &'static str {
        match self {
            DialogKind::Buttons => "buttons",
            DialogKind::Text => "text",
        }
    }
}

/// A dialog began to wait: `dialog:buttons` or `dialog:text`, by its
/// kind. It is the `dialog` of a `dialog_closed` event too.
#[derive(Debug, Clone, PartialEq)]
pub struct DialogShown {
    /// When it began to wait, in seconds since 1970.
    pub time: u64,
    /// The number it waits under, which `dialog answer` names.
    pub number: u64,
    /// The object that showed it: its owner where the dialog carries the
    /// owner's UUID, and the owner's name as the dialog gives it.
    pub object: Object,
    /// What the dialog says, with its line ends.
    pub text: String,
    pub channel: i32,
    pub kind: DialogKind,
    /// The labels in the dialog's order; none for a text box.
    pub buttons: Vec<String>,
}

impl DialogShown {
    /// What a filter reads of the dialog beside a type and a time.
    fn fields(&self) -> Vec<(&'static str, Value)> {
        let number = i64::try_from(self.number).unwrap_or(i64::MAX);
        let buttons = self.buttons.iter().map(|label| Value::Text(label.clone())).collect();
        vec![
            ("number", Value::Int(number)),
            ("object", self.object.value()),
            ("text", Value::Text(self.text.clone())),
            ("channel", Value::Channel(self.channel)),
            ("kind", Value::Enum(Type::DialogKind, self.kind.name())),
            ("buttons", Value::List(buttons)),
        ]
    }

    /// The dialog as a value, as the `dialog` of a `dialog_closed` event
    /// holds it.
    fn value(&self) -> Value {
        Value::Record(Record {
            ty: Type::Dialog,
            fields: self.fields(),
        })
    }
}

/// A dialog was answered or ignored: `dialog_closed:answered` or
/// `dialog_closed:ignored`.
#[derive(Debug, Clone, PartialEq)]
pub struct DialogClosed {
    /// When it was closed, in seconds since 1970.
    pub time: u64,
    /// The dialog as its `dialog` event told of it.
    pub dialog: DialogShown,
    /// What was sent; none for a dialog that was ignored. The empty text
    /// is an answer.
    pub answer: Option<String>,
    /// Whose command closed it: `handler` or `operator`.
    pub by: SentBy,
}

/// An event as it is handed to the handlers. One is made when it fires
/// and handed on by reference, so the variants are not boxed to one size.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Im(Im),
    Chat(Chat),
    Group(GroupHeard),
    SentIm(SentIm),
    SentChat(SentChat),
    SentGroup(SentGroup),
    State(StateChange),
    Moved(Moved),
    Teleport(TeleportEnded),
    Placement(PlacementChange),
    /// The bot, holding a placement, found the avatar where it holds
    /// it: `placed`.
    Placed {
        time: u64,
    },
    Request(Request),
    Money(Money),
    Dialog(DialogShown),
    DialogClosed(DialogClosed),
    Session(SessionChange),
    Region(RegionChange),
    Sit(SitChange),
    Attachment(AttachmentChange),
    AttachmentsRestored(AttachmentsRestored),
    Friend(FriendChange),
    Nearby(NearbyChange),
    Alert(Alert),
    /// A handler's pace has passed: `timer`. The bot fires none; the
    /// scripted handlers make one for the one handler whose pace it is.
    Timer {
        time: u64,
    },
}

impl Event {
    /// The full name, which is the event's `type` too.
    pub fn name(&self) -> &'static str {
        match self {
            Event::Im(im) => match im.sender {
                Sender::Avatar(_) => "im:avatar",
                Sender::Object(_) => "im:object",
                Sender::System(_) => "im:system",
            },
            Event::Chat(chat) => match chat.kind {
                ChatKind::Whisper => "chat:whisper",
                ChatKind::Say => "chat:say",
                ChatKind::Shout => "chat:shout",
                ChatKind::Debug => "chat:debug",
                ChatKind::Region => "chat:region",
                ChatKind::Owner => "chat:owner",
                ChatKind::Direct => "chat:direct",
            },
            Event::Group(heard) => match heard.kind {
                GroupKind::Chat => "group:chat",
                GroupKind::Notice => "group:notice",
            },
            Event::SentIm(_) => "sent:im",
            Event::SentChat(_) => "sent:chat",
            Event::SentGroup(_) => "sent:group",
            Event::State(_) => "state",
            Event::Moved(moved) => match moved.kind {
                MoveKind::Tp => "moved:tp",
                MoveKind::Sit => "moved:sit",
                MoveKind::Stand => "moved:stand",
            },
            Event::Teleport(ended) => match ended.failed {
                None => "teleport:arrived",
                Some(_) => "teleport:failed",
            },
            Event::Placement(_) => "placement",
            Event::Placed { .. } => "placed",
            Event::Request(request) => match request.asked {
                Asked::Tp => "request:tp",
                Asked::TpRequest => "request:tprequest",
                Asked::Friend => "request:friend",
                Asked::Inventory { .. } => "request:inventory",
                Asked::Group { .. } => "request:group",
                Asked::Script { .. } => "request:script",
                Asked::Experience { .. } => "request:experience",
            },
            Event::Money(money) => match money.kind {
                txlog::Kind::Received => "money:received",
                txlog::Kind::Spent => "money:spent",
                txlog::Kind::Paid => "money:paid",
                txlog::Kind::Failed => "money:failed",
                txlog::Kind::Unconfirmed => "money:unconfirmed",
            },
            Event::Dialog(shown) => match shown.kind {
                DialogKind::Buttons => "dialog:buttons",
                DialogKind::Text => "dialog:text",
            },
            Event::DialogClosed(closed) => match closed.answer {
                Some(_) => "dialog_closed:answered",
                None => "dialog_closed:ignored",
            },
            Event::Session(change) => match change.kind {
                SessionKind::Login { .. } => "session:login",
                SessionKind::Lost { .. } => "session:lost",
            },
            Event::Region(change) => match change.kind {
                RegionKind::Entered { .. } => "region:entered",
                RegionKind::Left => "region:left",
            },
            Event::Sit(change) => match change.kind {
                SitChangeKind::Seated { .. } => "sit:seated",
                SitChangeKind::Stood => "sit:stood",
                SitChangeKind::Failed { .. } => "sit:failed",
            },
            Event::Attachment(change) => match change.kind {
                AttachmentKind::Attached => "attachment:attached",
                AttachmentKind::Detached => "attachment:detached",
            },
            Event::AttachmentsRestored(_) => "attachments_restored",
            Event::Friend(change) => match change.kind {
                FriendKind::Begun => "friend:begun",
                FriendKind::Ended => "friend:ended",
                FriendKind::Online => "friend:online",
                FriendKind::Offline => "friend:offline",
            },
            Event::Nearby(change) => match change.kind {
                NearbyKind::Arrived => "avatar:arrived",
                NearbyKind::Left => "avatar:left",
            },
            Event::Alert(_) => "alert",
            Event::Timer { .. } => "timer",
        }
    }

    /// When the bot learned of the event, in seconds since 1970.
    pub fn time(&self) -> u64 {
        match self {
            Event::Im(im) => im.time,
            Event::Chat(chat) => chat.time,
            Event::Group(heard) => heard.time,
            Event::SentIm(sent) => sent.time,
            Event::SentChat(sent) => sent.time,
            Event::SentGroup(sent) => sent.time,
            Event::State(change) => change.time,
            Event::Moved(moved) => moved.time,
            Event::Teleport(ended) => ended.time,
            Event::Placement(change) => change.time,
            Event::Placed { time } => *time,
            Event::Request(request) => request.time,
            Event::Money(money) => money.time,
            Event::Dialog(shown) => shown.time,
            Event::DialogClosed(closed) => closed.time,
            Event::Session(change) => change.time,
            Event::Region(change) => change.time,
            Event::Sit(change) => change.time,
            Event::Attachment(change) => change.time,
            Event::AttachmentsRestored(restored) => restored.time,
            Event::Friend(change) => change.time,
            Event::Nearby(change) => change.time,
            Event::Alert(alert) => alert.time,
            Event::Timer { time } => *time,
        }
    }

    /// The event as a filter reads it. Every event has one: a handler
    /// can be made for each of them with the `handler` command.
    pub fn record(&self) -> Record {
        let fields = match self {
            Event::Im(im) => vec![
                ("sender", im.sender.value()),
                ("text", Value::Text(im.text.clone())),
                ("offline", Value::Bool(im.offline)),
                ("sent_at", im.sent_at.map_or(Value::Absent, Value::Time)),
            ],
            Event::Chat(chat) => vec![("sender", chat.sender.value()), ("text", Value::Text(chat.text.clone()))],
            Event::Group(heard) => {
                let text = |text: &Option<String>| text.clone().map_or(Value::Absent, Value::Text);
                let mut fields = vec![
                    ("group", heard.group.value()),
                    ("sender", heard.sender.as_ref().map_or(Value::Absent, Avatar::value)),
                    ("text", Value::Text(heard.text.clone())),
                ];
                // What only a notice has is absent on a line of chat.
                if heard.kind == GroupKind::Notice {
                    fields.extend([
                        ("subject", text(&heard.subject)),
                        ("attachment", text(&heard.attachment)),
                        ("offline", Value::Bool(heard.offline)),
                        ("sent_at", heard.sent_at.map_or(Value::Absent, Value::Time)),
                    ]);
                }
                fields
            }
            Event::SentIm(sent) => vec![
                ("to", sent.to.value()),
                ("text", Value::Text(sent.text.clone())),
                ("auto", Value::Bool(sent.auto)),
                ("by", Value::Enum(Type::SentBy, sent.by.name())),
            ],
            // What a command says is never an automatic response.
            Event::SentChat(sent) => vec![
                ("text", Value::Text(sent.text.clone())),
                ("channel", Value::Channel(sent.channel)),
                ("auto", Value::Bool(false)),
                ("by", Value::Enum(Type::SentBy, sent.by.name())),
            ],
            // Nor is what a `group chat` command says.
            Event::SentGroup(sent) => vec![
                ("to", sent.to.value()),
                ("text", Value::Text(sent.text.clone())),
                ("auto", Value::Bool(false)),
                ("by", Value::Enum(Type::SentBy, sent.by.name())),
            ],
            Event::Placed { .. } | Event::Timer { .. } => Vec::new(),
            Event::Request(request) => request.fields(),
            Event::Money(money) => vec![
                ("kind", Value::Enum(Type::TransactionKind, money.kind.name())),
                ("amount", Value::Amount(money.amount)),
                ("balance", money.balance.map_or(Value::Absent, Value::Int)),
                ("party", money.party.as_ref().map_or(Value::Absent, Owner::value)),
                ("object", money.object.as_ref().map_or(Value::Absent, Object::value)),
                ("text", Value::Text(money.text.clone())),
                ("code", Value::Int(i64::from(money.code))),
                ("by", money.by.map_or(Value::Absent, |by| Value::Enum(Type::SentBy, by.name()))),
            ],
            Event::Dialog(shown) => shown.fields(),
            Event::DialogClosed(closed) => vec![
                ("dialog", closed.dialog.value()),
                ("answer", closed.answer.clone().map_or(Value::Absent, Value::Text)),
                ("by", Value::Enum(Type::SentBy, closed.by.name())),
            ],
            Event::Teleport(ended) => match &ended.failed {
                Some(reason) => vec![("reason", Value::Text(reason.clone()))],
                None => Vec::new(),
            },
            Event::Session(change) => match &change.kind {
                SessionKind::Login { region } => vec![("region", Value::Text(region.clone()))],
                SessionKind::Lost { reason } => vec![("reason", Value::Text(reason.clone()))],
            },
            Event::Region(change) => match &change.kind {
                RegionKind::Entered { region } => vec![("region", Value::Text(region.clone()))],
                RegionKind::Left => Vec::new(),
            },
            Event::Sit(change) => match &change.kind {
                SitChangeKind::Seated { object, requested } => vec![
                    ("object", Value::Uuid(*object)),
                    ("requested", requested.map_or(Value::Absent, Value::Uuid)),
                ],
                SitChangeKind::Stood => Vec::new(),
                SitChangeKind::Failed { reason } => vec![("reason", Value::Text(reason.clone()))],
            },
            Event::Attachment(change) => vec![("item", Value::Uuid(change.item)), ("point", Value::Int(i64::from(change.point)))],
            Event::AttachmentsRestored(restored) => vec![
                ("missing", Value::List(restored.missing.iter().copied().map(Value::Uuid).collect())),
                ("compared", Value::Bool(restored.compared)),
            ],
            Event::Friend(change) => vec![("avatar", change.avatar.value())],
            Event::Nearby(change) => vec![("avatar", change.avatar.value())],
            Event::Alert(alert) => vec![("text", Value::Text(alert.text.clone()))],
            Event::Moved(moved) => {
                // The operator's own `rlv cmd` has no sender.
                let sender = match moved.sender {
                    Some(Who::Object(object)) => Value::Uuid(object),
                    Some(Who::Operator) | None => Value::Absent,
                };
                let mut fields = vec![
                    ("by", Value::Enum(Type::SentBy, moved.by.name())),
                    ("handler", moved.handler.clone().map_or(Value::Absent, Value::Text)),
                    ("sender", sender),
                ];
                match moved.kind {
                    MoveKind::Tp => fields.push(("to", moved.to.as_ref().map_or(Value::Absent, location))),
                    MoveKind::Sit => fields.push(("object", moved.object.map_or(Value::Absent, Value::Uuid))),
                    MoveKind::Stand => {}
                }
                fields
            }
            Event::Placement(change) => vec![
                ("mode", Value::Enum(Type::PlacementMode, change.mode.name())),
                ("location", change.location.as_ref().map_or(Value::Absent, location)),
                ("sit", Value::Enum(Type::HeldSit, held_sit(&change.sit))),
                (
                    "seat",
                    match change.sit {
                        SitState::Object(seat) => Value::Uuid(seat),
                        _ => Value::Absent,
                    },
                ),
            ],
            Event::State(change) => {
                let state = |state: &Option<AvatarState>| state.as_ref().map_or(Value::Absent, AvatarState::value);
                vec![("state", state(&change.state)), ("old", state(&change.old))]
            }
        };
        let mut all = vec![("type", Value::Text(self.name().to_string())), ("time", Value::Time(self.time()))];
        all.extend(fields);
        let ty = match self {
            Event::Request(_) => Type::Request,
            Event::Dialog(_) => Type::Dialog,
            _ => Type::Event,
        };
        Record { ty, fields: all }
    }
}

/// The `im` event of an instant message the avatar received. `known`
/// gives the names of an avatar the bot has looked up before; `time` is
/// when the bot learned of the message, in seconds since 1970.
pub fn im(message: &Message, known: &dyn Fn(Uuid) -> Option<Names>, time: u64) -> Event {
    Event::Im(Im {
        time,
        sender: sender(&message.source, known),
        text: message.text.clone(),
        offline: message.sent_at.is_some(),
        sent_at: message.sent_at.map(u64::from),
    })
}

/// Who or what a message of the session is from. The owner of an object
/// is an avatar unless the simulator said that a group owns it, which
/// chat never says: a group's UUID is read as an avatar's there.
fn sender(source: &Source, known: &dyn Fn(Uuid) -> Option<Names>) -> Sender {
    match source {
        Source::Avatar { id, name } => Sender::Avatar(Avatar::new(*id, name, known(*id).as_ref())),
        Source::Object {
            id,
            name,
            owner,
            group_owned,
        } => {
            let owner = match (owner.is_nil(), group_owned) {
                (true, _) => None,
                (false, true) => Some(Owner::Group(Group { uuid: *owner, name: None })),
                (false, false) => Some(Owner::Avatar(Avatar::new(*owner, "", known(*owner).as_ref()))),
            };
            Sender::Object(Object {
                uuid: *id,
                name: name.clone(),
                owner,
                claimed_owner: None,
                described: None,
            })
        }
        Source::System { name } => Sender::System(System { name: name.clone() }),
    }
}

/// The `chat` event of a line of local chat the session delivered, by
/// the kind it is recorded under; none for a kind that is none of the
/// seven. `known` and `time` are as for `im`. Whether the line fires an
/// event at all is the bot's to say.
pub fn chat(message: &Message, known: &dyn Fn(Uuid) -> Option<Names>, time: u64) -> Option<Event> {
    let kind = ChatKind::parse(&message.kind)?;
    Some(Event::Chat(Chat {
        time,
        kind,
        sender: sender(&message.source, known),
        text: message.text.clone(),
    }))
}

/// The `group` event of a group message the avatar received: a line of
/// a group's chat or a notice, with the names the message gives; none
/// for a line the bot said. `known` gives the display name of an avatar
/// the bot has looked up before; `time` is when the bot took the
/// message, and a stored notice says when it was sent. Whether the
/// message fires an event at all is the commands' to say.
pub fn group(message: &GroupMessage, known: &dyn Fn(Uuid) -> Option<Names>, time: u64) -> Option<Event> {
    let kind = match message.kind {
        grouplog::Kind::Chat => GroupKind::Chat,
        grouplog::Kind::Notice => GroupKind::Notice,
        grouplog::Kind::ChatOut => return None,
    };
    let sender = message
        .avatar
        .map(|uuid| Avatar::new(uuid, &message.avatar_name, known(uuid).as_ref()));
    Some(Event::Group(GroupHeard {
        time,
        kind,
        group: Group::new(message.group, &message.group_name),
        sender,
        text: message.text.clone(),
        subject: known_text(&message.subject),
        attachment: known_text(&message.attachment),
        offline: message.offline,
        sent_at: message.offline.then_some(message.time),
    }))
}

/// The `sent:group` event of a line a `group chat` command said, as it
/// was recorded, for a command of `origin`.
pub fn sent_group(said: &GroupMessage, origin: commands::Origin, time: u64) -> Event {
    Event::SentGroup(SentGroup {
        time,
        to: Group::new(said.group, &said.group_name),
        text: said.text.clone(),
        by: origin.sent_by(),
    })
}

/// The `sent:im` event of an instant message an `im` command sent.
pub fn sent_im(sent: &commands::SentIm, known: &dyn Fn(Uuid) -> Option<Names>, time: u64) -> Event {
    Event::SentIm(SentIm {
        time,
        to: Avatar::new(sent.to, &sent.name, known(sent.to).as_ref()),
        text: sent.text.clone(),
        auto: sent.auto,
        by: sent.by,
    })
}

/// The `sent:chat` event of a line of chat a command said.
pub fn sent_chat(said: &commands::Said, time: u64) -> Event {
    Event::SentChat(SentChat {
        time,
        channel: said.channel,
        text: said.text.clone(),
        by: said.origin.sent_by(),
    })
}

/// What a `request` event carries of a request: its number and the time
/// it began to wait, which are 0 until it does, and who sent it as far
/// as the grid has confirmed. An owner the request only names is the
/// object's `claimed_owner`, and an inviter the grid did not find leaves
/// `sender` absent. `granted` are the kinds RLV has the bot grant.
/// `known` gives the display name of an avatar the bot has looked up.
pub fn request(request: &perms::Request, granted: &[perms::Kind], known: &dyn Fn(Uuid) -> Option<Names>) -> Request {
    // The legacy name is the one the request or the grid gave for it.
    let avatar = |uuid: Uuid, name: &str| Avatar {
        uuid,
        name: known_text(name),
        display_name: known(uuid).and_then(|names| known_text(&names.display)),
    };
    let sender = match &request.sender {
        perms::Sender::Avatar { id, name } => Some(Sender::Avatar(avatar(*id, name))),
        perms::Sender::Inviter { name, id, .. } => id.map(|id| Sender::Avatar(avatar(id, name))),
        perms::Sender::Object { id, name, owner } => {
            let (owner, claimed_owner) = match owner {
                perms::Owner::Avatar { id: Some(id), name } => {
                    (Some(Owner::Avatar(avatar(*id, name.as_deref().unwrap_or_default()))), None)
                }
                // No avatar the grid has named by its UUID stands behind it.
                perms::Owner::Avatar { id: None, name } => (None, name.as_deref().and_then(known_text)),
                perms::Owner::Group(group) => (Some(Owner::Group(Group { uuid: *group, name: None })), None),
                perms::Owner::Unconfirmed(name) => (None, known_text(name)),
            };
            Some(Sender::Object(Object {
                uuid: *id,
                name: name.clone(),
                owner,
                claimed_owner,
                described: None,
            }))
        }
    };
    let (text, asked) = match &request.ask {
        perms::Ask::Tp { text, .. } => (known_text(text), Asked::Tp),
        perms::Ask::TpRequest { text } => (known_text(text), Asked::TpRequest),
        perms::Ask::Friend { text, .. } => (known_text(text), Asked::Friend),
        perms::Ask::Inventory {
            asset_type, text, item, ..
        } => {
            let item = Item {
                uuid: *item,
                name: text.clone(),
                ty: inventory::type_name(*asset_type),
            };
            (None, Asked::Inventory { item })
        }
        perms::Ask::Script {
            experience: Some(experience),
            ..
        } => {
            let experience = Experience {
                uuid: experience.id,
                name: experience.name.clone(),
            };
            (None, Asked::Experience { experience })
        }
        perms::Ask::Script { .. } => (None, Asked::Script { granted: granted.to_vec() }),
        perms::Ask::Group { group, fee, name, .. } => {
            let group = Group {
                uuid: *group,
                name: name.clone(),
            };
            let inviter_name = request.inviter().map(|(name, _)| name.to_string()).unwrap_or_default();
            let fee = u32::try_from(*fee).unwrap_or(0);
            (None, Asked::Group { group, fee, inviter_name })
        }
    };
    Request {
        time: request.since(),
        number: request.number(),
        kinds: request.kinds(),
        sender,
        text,
        asked,
    }
}

/// The `money` event of a transaction as the commands recorded it, before
/// its names are settled. `known` gives the names of an avatar the bot
/// knows: the record's own login name comes first. `groups` are the
/// avatar's groups with their names, which name a group that is the
/// other party. `by` is whose command the payment was, for a record that
/// settles a payment or a fee of the bot's.
pub fn money(transaction: &Transaction, by: Option<SentBy>, known: &dyn Fn(Uuid) -> Option<Names>, groups: &[(Uuid, String)]) -> Event {
    let party = transaction.party.map(|uuid| match transaction.party_group {
        true => {
            let name = groups.iter().find(|(group, _)| *group == uuid);
            Owner::Group(Group::new(uuid, name.map_or("", |(_, name)| name.as_str())))
        }
        false => {
            let mut avatar = Avatar::new(uuid, &transaction.avatar_name, known(uuid).as_ref());
            if avatar.display_name.is_none() {
                avatar.display_name = known_text(&transaction.display_name);
            }
            Owner::Avatar(avatar)
        }
    });
    let ours = matches!(transaction.kind, txlog::Kind::Paid | txlog::Kind::Failed | txlog::Kind::Unconfirmed);
    let named = transaction.object.is_some() || !transaction.object_name.is_empty();
    let object = (ours && named).then(|| Object {
        uuid: transaction.object,
        name: transaction.object_name.clone(),
        owner: party.clone(),
        claimed_owner: None,
        described: None,
    });
    let amount = u32::try_from(transaction.amount).unwrap_or(u32::MAX).min(MAX_AMOUNT);
    Event::Money(Money {
        time: transaction.time,
        kind: transaction.kind,
        amount,
        balance: transaction.balance,
        party,
        object,
        text: transaction.text.clone(),
        code: transaction.code,
        by,
    })
}

/// What a `dialog` event carries of a dialog that began to wait at
/// `time`. The object's owner is there only where the dialog gives the
/// owner's UUID: an avatar of that name when the dialog gives a first
/// name, a group otherwise. `known` gives the display name of an avatar
/// the bot has looked up.
pub fn dialog_shown(dialog: &dialogs::Dialog, known: &dyn Fn(Uuid) -> Option<Names>, time: u64) -> DialogShown {
    let named = match &dialog.owner {
        dialogs::Owner::Avatar(name) | dialogs::Owner::Group(name) => name.as_str(),
    };
    let owner = dialog.owner_id.map(|id| match &dialog.owner {
        dialogs::Owner::Avatar(name) => Owner::Avatar(Avatar::new(id, name, known(id).as_ref())),
        dialogs::Owner::Group(name) => Owner::Group(Group::new(id, name)),
    });
    let (kind, buttons) = match &dialog.kind {
        dialogs::Kind::Buttons(labels) => (DialogKind::Buttons, labels.clone()),
        dialogs::Kind::Text => (DialogKind::Text, Vec::new()),
    };
    DialogShown {
        time,
        number: dialog.number,
        object: Object {
            uuid: Some(dialog.object),
            name: dialog.object_name.clone(),
            owner,
            claimed_owner: known_text(named),
            described: None,
        },
        text: dialog.text.clone(),
        channel: dialog.channel,
        kind,
        buttons,
    }
}

/// The `dialog` event of a dialog that began to wait.
pub fn dialog(dialog: &dialogs::Dialog, known: &dyn Fn(Uuid) -> Option<Names>, time: u64) -> Event {
    Event::Dialog(dialog_shown(dialog, known, time))
}

/// The `dialog_closed` event of a dialog that was closed as `closing`
/// says, by a command of `by`.
pub fn dialog_closed(
    dialog: &dialogs::Dialog,
    closing: &dialogs::Closing,
    by: SentBy,
    known: &dyn Fn(Uuid) -> Option<Names>,
    time: u64,
) -> Event {
    let answer = match closing {
        dialogs::Closing::Answered(sent) => Some(sent.clone()),
        dialogs::Closing::Ignored => None,
    };
    Event::DialogClosed(DialogClosed {
        time,
        dialog: dialog_shown(dialog, known, time),
        answer,
        by,
    })
}

/// What the grid told the bot in this session of the values behind lazy
/// fields, beside the names of avatars, which the message log keeps: who
/// owns an object, and what a group and an experience are called. A
/// later event is ready with it.
#[derive(Debug, Clone, Default)]
pub struct Told {
    /// The owner of each object, by the object's UUID.
    pub owners: HashMap<Uuid, Owner>,
    pub groups: HashMap<Uuid, String>,
    pub experiences: HashMap<Uuid, String>,
}

impl Told {
    /// Puts into `event` what it leaves out and the bot was told: the
    /// owner of an object, and the name of a group, from what the grid
    /// said or from `own`, the avatar's groups with their names, and of
    /// an experience.
    pub fn fill(&self, event: &mut Event, own: &[(Uuid, String)]) {
        let group = |group: &mut Group| {
            if group.name.is_none() {
                let named = own.iter().find(|(uuid, _)| *uuid == group.uuid).map(|(_, name)| name);
                group.name = named.or_else(|| self.groups.get(&group.uuid)).and_then(|name| known_text(name));
            }
        };
        let owner = |owner: &mut Owner| {
            if let Owner::Group(owner) = owner {
                group(owner);
            }
        };
        let object = |object: &mut Object| {
            if let (None, Some(uuid)) = (&object.owner, object.uuid) {
                object.owner = self.owners.get(&uuid).cloned();
            }
            if let Some(found) = &mut object.owner {
                owner(found);
            }
        };
        let sender = |sender: &mut Sender| {
            if let Sender::Object(found) = sender {
                object(found);
            }
        };
        match event {
            Event::Im(im) => sender(&mut im.sender),
            Event::Chat(chat) => sender(&mut chat.sender),
            Event::Group(heard) => group(&mut heard.group),
            Event::SentGroup(said) => group(&mut said.to),
            Event::Request(request) => {
                if let Some(found) = &mut request.sender {
                    sender(found);
                }
                match &mut request.asked {
                    Asked::Group { group: invited, .. } => group(invited),
                    Asked::Experience { experience } if experience.name.is_none() => {
                        experience.name = self.experiences.get(&experience.uuid).cloned();
                    }
                    _ => {}
                }
            }
            Event::Money(money) => {
                if let Some(party) = &mut money.party {
                    owner(party);
                }
                if let Some(paid) = &mut money.object {
                    object(paid);
                }
            }
            Event::Dialog(shown) => object(&mut shown.object),
            Event::DialogClosed(closed) => object(&mut closed.dialog.object),
            _ => {}
        }
    }
}

/// What the tests of events, here and beside the handlers, make events
/// with.
#[cfg(any(test, feature = "testing"))]
pub mod testing {
    use super::*;

    pub fn jane() -> Uuid {
        Uuid::from_bytes([0x1a; 16])
    }

    pub fn john() -> Uuid {
        Uuid::from_bytes([0x2b; 16])
    }

    pub fn nobody(_: Uuid) -> Option<Names> {
        None
    }

    pub fn message(source: Source, text: &str) -> Message {
        let kind = match source {
            Source::Object { .. } => "object",
            _ => "im",
        };
        Message {
            kind: kind.to_string(),
            source,
            sent_at: None,
            text: text.to_string(),
        }
    }

    /// The `im:avatar` event of a message of this avatar.
    pub fn im_of(id: Uuid, name: &str, text: &str) -> Event {
        let source = Source::Avatar {
            id,
            name: name.to_string(),
        };
        im(&message(source, text), &nobody, 1_700_000_000)
    }

    pub fn janes(text: &str) -> Event {
        im_of(jane(), "Jane Doe", text)
    }

    /// The `im:object` event of a message of an object with this owner.
    pub fn objects(id: Option<Uuid>, owner: Uuid, group_owned: bool) -> Event {
        let source = Source::Object {
            id,
            name: "Collar".to_string(),
            owner,
            group_owned,
        };
        im(&message(source, "locked"), &nobody, 1_700_000_000)
    }

    /// The `im:object` event of the message `text` of an object named
    /// Tip Jar with this owner.
    pub fn objects_saying(id: Option<Uuid>, owner: Uuid, text: &str) -> Event {
        let source = Source::Object {
            id,
            name: "Tip Jar".to_string(),
            owner,
            group_owned: false,
        };
        im(&message(source, text), &nobody, 1_700_000_000)
    }

    /// The `sent:im` event of a message to Jane.
    pub fn sent_to_jane(text: &str, auto: bool, by: SentBy) -> Event {
        let sent = commands::SentIm {
            to: jane(),
            name: "Jane Doe".to_string(),
            text: text.to_string(),
            auto,
            by,
        };
        sent_im(&sent, &nobody, 1_700_000_000)
    }

    /// The `chat` event of a line of this kind, if the kind has one.
    pub fn chat_of(kind: &str, source: Source, text: &str) -> Option<Event> {
        let message = Message {
            kind: kind.to_string(),
            source,
            sent_at: None,
            text: text.to_string(),
        };
        chat(&message, &nobody, 1_700_000_000)
    }

    /// The `chat:say` event of a line Jane said.
    pub fn jane_says(text: &str) -> Event {
        let source = Source::Avatar {
            id: jane(),
            name: "Jane Doe".to_string(),
        };
        chat_of("say", source, text).expect("a kind with an event")
    }

    /// The `sent:chat` event of a line a command of `origin` said.
    pub fn said_on(channel: i32, text: &str, origin: commands::Origin) -> Event {
        let said = commands::Said {
            channel,
            text: text.to_string(),
            origin,
        };
        sent_chat(&said, 1_700_000_000)
    }

    /// A line Jane said in the chat of `Builders`, as the commands
    /// record it: without a display name.
    pub fn line_in_builders(text: &str) -> GroupMessage {
        GroupMessage {
            avatar: Some(jane()),
            display_name: String::new(),
            ..grouplog::testing::chat(text)
        }
    }

    /// A notice Jane sent `Builders`, with this subject and this text.
    pub fn notice_to_builders(subject: &str, text: &str) -> GroupMessage {
        GroupMessage {
            kind: grouplog::Kind::Notice,
            subject: subject.to_string(),
            ..line_in_builders(text)
        }
    }

    /// The `group` event of a group message the avatar received.
    pub fn group_of(message: &GroupMessage) -> Event {
        group(message, &nobody, 1_700_000_000).expect("a message the avatar received")
    }

    /// The `group:chat` event of a line Jane said in `Builders`.
    pub fn jane_in_builders(text: &str) -> Event {
        group_of(&line_in_builders(text))
    }

    /// The `sent:group` event of a line a command of `origin` said in
    /// `Builders`.
    pub fn said_in_builders(text: &str, origin: commands::Origin) -> Event {
        let said = GroupMessage {
            kind: grouplog::Kind::ChatOut,
            avatar_name: String::new(),
            ..line_in_builders(text)
        };
        sent_group(&said, origin, 1_700_000_000)
    }

    /// The vendor `Hat Vendor` of Jane Doe.
    pub fn vendor() -> Uuid {
        Uuid::from_bytes([0x5e; 16])
    }

    /// Jane Doe pays the avatar `amount`, leaving it L$1005: the record
    /// as the commands push it, before its names are looked up.
    pub fn paid_by_jane(amount: u64) -> Transaction {
        Transaction {
            time: 1_700_000_000,
            kind: txlog::Kind::Received,
            amount,
            balance: Some(1005),
            counted: 0,
            code: russel_protocol::udp::messages::TRANSACTION_GIFT,
            party: Some(jane()),
            party_group: false,
            avatar_name: String::new(),
            display_name: String::new(),
            object_name: String::new(),
            object: None,
            text: format!("Jane Doe paid you L${amount}"),
        }
    }

    /// The bot's payment of `amount` to Jane Doe, of this kind, as a
    /// `pay` command records it: with the login name it found.
    pub fn paid_to_jane(kind: txlog::Kind, amount: u64) -> Transaction {
        Transaction {
            kind,
            balance: (kind != txlog::Kind::Unconfirmed).then_some(975),
            counted: amount,
            avatar_name: "Jane Doe".to_string(),
            text: format!("You paid Jane Doe L${amount}."),
            ..paid_by_jane(amount)
        }
    }

    /// The bot's payment of `amount` to Jane's `Hat Vendor`.
    pub fn paid_to_vendor(amount: u64) -> Transaction {
        Transaction {
            code: russel_protocol::udp::messages::TRANSACTION_PAY_OBJECT,
            object_name: "Hat Vendor".to_string(),
            object: Some(vendor()),
            text: format!("You paid Hat Vendor L${amount}."),
            ..paid_to_jane(txlog::Kind::Paid, amount)
        }
    }

    /// The fee of L$250 to join `Builders`, of this kind.
    pub fn fee_to_builders(kind: txlog::Kind) -> Transaction {
        Transaction {
            code: commands::TRANSACTION_GROUP_JOIN,
            party: Some(grouplog::testing::builders()),
            party_group: true,
            avatar_name: String::new(),
            text: "Fee to join Builders".to_string(),
            ..paid_to_jane(kind, 250)
        }
    }

    /// The `money` event of a record, with no names known and no groups.
    pub fn money_of(transaction: &Transaction) -> Event {
        money(transaction, None, &nobody, &[])
    }

    /// The `money` event of a record of a payment of the bot's, given by
    /// `by`, with no names known and no groups.
    pub fn money_by(transaction: &Transaction, by: SentBy) -> Event {
        money(transaction, Some(by), &nobody, &[])
    }

    /// The steps of a path written as a handler writes it, without its
    /// root: `sender.name.lower()`, `time.zone(UTC).hour`.
    pub fn path(text: &str) -> Vec<Step> {
        text.split('.').filter(|step| !step.is_empty()).map(step).collect()
    }

    /// A step written as a handler writes it.
    pub fn step(text: &str) -> Step {
        if let Some(zone) = text.strip_prefix("zone(").and_then(|zone| zone.strip_suffix(')')) {
            return Step::Zone(zone.to_string());
        }
        if let Some(ty) = text.strip_prefix("into<").and_then(|ty| ty.strip_suffix(">()")) {
            return Step::Into(cast_type(ty).unwrap_or_else(|| panic!("{ty} is no type")));
        }
        match text.strip_suffix("()").and_then(Step::method) {
            Some(method) => method,
            None => Step::field(text),
        }
    }

    /// Dialog `number` of `Vendor`, owned by Jane Doe and carrying her
    /// UUID (`dialogs::testing::JANE`), on `channel`, with the text `Pick
    /// a colour`: a text box when `buttons` is the one button of a text
    /// box, a menu of `buttons` otherwise.
    pub fn vendors(number: u64, channel: i32, buttons: &[&str]) -> dialogs::Dialog {
        let kind = match buttons {
            [dialogs::TEXT_BOX] => dialogs::Kind::Text,
            buttons => dialogs::Kind::Buttons(buttons.iter().map(|label| label.to_string()).collect()),
        };
        dialogs::Dialog {
            number,
            object: dialogs::testing::VENDOR,
            object_name: "Vendor".to_string(),
            owner: dialogs::Owner::Avatar("Jane Doe".to_string()),
            owner_id: Some(dialogs::testing::JANE),
            text: "Pick a colour".to_string(),
            channel,
            kind,
        }
    }

    /// The `dialog` event of a dialog, with no names known.
    pub fn dialog_of(dialog: &dialogs::Dialog) -> Event {
        super::dialog(dialog, &nobody, 1_700_000_000)
    }

    /// The `dialog_closed` event of a dialog closed so, by `by`.
    pub fn closed(dialog: &dialogs::Dialog, closing: dialogs::Closing, by: SentBy) -> Event {
        dialog_closed(dialog, &closing, by, &nobody, 1_700_000_000)
    }

    /// `session:login` in `region`.
    pub fn login(region: &str) -> Event {
        Event::Session(SessionChange {
            time: 1_700_000_000,
            kind: SessionKind::Login {
                region: region.to_string(),
            },
        })
    }

    /// `session:lost` for `reason`.
    pub fn lost(reason: &str) -> Event {
        Event::Session(SessionChange {
            time: 1_700_000_000,
            kind: SessionKind::Lost {
                reason: reason.to_string(),
            },
        })
    }

    /// `region:entered` of `region`.
    pub fn entered(region: &str) -> Event {
        Event::Region(RegionChange {
            time: 1_700_000_000,
            kind: RegionKind::Entered {
                region: region.to_string(),
            },
        })
    }

    /// `region:left`.
    pub fn left() -> Event {
        Event::Region(RegionChange {
            time: 1_700_000_000,
            kind: RegionKind::Left,
        })
    }

    /// A `sit` event of this kind.
    pub fn sit(kind: SitChangeKind) -> Event {
        Event::Sit(SitChange { time: 1_700_000_000, kind })
    }

    /// `teleport:arrived`, or `teleport:failed` for a reason.
    pub fn teleport(failed: Option<&str>) -> Event {
        Event::Teleport(TeleportEnded {
            time: 1_700_000_000,
            failed: failed.map(str::to_string),
        })
    }

    /// An `attachment` event of this kind for `item` on `point`.
    pub fn attachment(kind: AttachmentKind, item: Uuid, point: u8) -> Event {
        Event::Attachment(AttachmentChange {
            time: 1_700_000_000,
            kind,
            item,
            point,
        })
    }

    /// A `friend` event of this kind for `avatar`, whose names the bot
    /// does not know.
    pub fn friend_event(kind: FriendKind, avatar: Uuid) -> Event {
        Event::Friend(FriendChange {
            time: 1_700_000_000,
            kind,
            avatar: Avatar::new(avatar, "", None),
        })
    }

    /// An `avatar` event of this kind for `avatar`, whose names the bot
    /// does not know.
    pub fn nearby_event(kind: NearbyKind, avatar: Uuid) -> Event {
        Event::Nearby(NearbyChange {
            time: 1_700_000_000,
            kind,
            avatar: Avatar::new(avatar, "", None),
        })
    }

    /// `alert` with `text`.
    pub fn alert(text: &str) -> Event {
        Event::Alert(Alert {
            time: 1_700_000_000,
            text: text.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    fn text(text: &str) -> Value {
        Value::Text(text.to_string())
    }

    /// The value at `at` of the event as a filter reads it.
    fn at(event: &Event, at: &str) -> Value {
        event.record().at(&path(at))
    }

    fn ty(event: &str, at: &str) -> Result<Type, String> {
        super::event(event).unwrap().resolve(&path(at))
    }

    fn object_id() -> Uuid {
        Uuid::from_bytes([7; 16])
    }

    // -------------------------------------------------- names and fields

    #[test]
    fn a_family_stands_for_the_events_below_it() {
        for fired in ["im:avatar", "im:object", "im:system"] {
            assert!(covers("im", fired), "{fired}");
        }
        assert!(covers("im:avatar", "im:avatar"));
        assert!(!covers("im:avatar", "im:object"));
        assert!(!covers("im", "sent:im") && !covers("im", "image:x"));
        assert!(covers("sent", "sent:im") && covers("sent:im", "sent:im"));
    }

    #[test]
    fn only_the_names_of_the_table_are_events() {
        for name in [
            "im",
            "im:avatar",
            "im:object",
            "im:system",
            "sent",
            "sent:im",
            "sent:chat",
            "sent:group",
            "chat",
            "group",
            "group:chat",
            "group:notice",
            "money",
            "money:received",
        ] {
            assert!(event(name).is_some(), "{name}");
        }
        for name in [
            "request:money",
            "request:",
            "requests",
            "money:refunded",
            "money:",
            "moneys",
            "group:conference",
            "groups",
            "chat:own",
            "im:",
            "",
            "IM",
        ] {
            assert!(event(name).is_none(), "{name}");
        }
        let listed = event_names();
        assert!(listed.contains("`im:avatar`") && listed.contains("`sent:im`"), "{listed}");
    }

    #[test]
    fn every_event_carries_its_type_and_time() {
        let event = janes("hi");
        assert_eq!(event.name(), "im:avatar");
        assert_eq!(at(&event, "type"), text("im:avatar"));
        assert_eq!(at(&event, "time"), Value::Time(1_700_000_000));
        for name in ["im", "im:avatar", "im:object", "im:system", "sent", "sent:im"] {
            assert_eq!(ty(name, "type"), Ok(Type::String), "{name}");
            assert_eq!(ty(name, "time"), Ok(Type::Time), "{name}");
        }
        assert_eq!(at(&sent_to_jane("x", false, SentBy::Operator), "type"), text("sent:im"));
    }

    #[test]
    fn an_instant_message_event_has_its_fields_with_their_types() {
        assert_eq!(ty("im", "sender"), Ok(Type::Sender));
        assert_eq!(ty("im:avatar", "sender"), Ok(Type::Avatar));
        assert_eq!(ty("im:object", "sender"), Ok(Type::Object));
        assert_eq!(ty("im:system", "sender"), Ok(Type::System));
        assert_eq!(ty("im", "text"), Ok(Type::String));
        assert_eq!(ty("im", "offline"), Ok(Type::Bool));
        assert_eq!(ty("im", "sent_at"), Ok(Type::Time));
        assert_eq!(ty("im", ""), Ok(Type::Event));
        let event = janes("hi");
        assert_eq!(at(&event, "text"), text("hi"));
        assert_eq!(at(&event, "offline"), Value::Bool(false));
        assert_eq!(at(&event, "sent_at"), Value::Absent);
        assert_eq!(at(&event, "sender.name"), text("Jane Doe"));
        // The display name is there only when the bot knows it already.
        assert_eq!(at(&event, "sender.display_name"), Value::Absent);
    }

    #[test]
    fn a_sent_event_has_its_fields_with_their_types() {
        // `to` of the family is an avatar or a group; see "the family
        // sent" below.
        assert_eq!(ty("sent:im", "to"), Ok(Type::Avatar));
        for name in ["sent", "sent:im"] {
            assert_eq!(ty(name, "to.uuid"), Ok(Type::Uuid));
            assert_eq!(ty(name, "text"), Ok(Type::String));
            assert_eq!(ty(name, "auto"), Ok(Type::Bool));
            assert_eq!(ty(name, "by"), Ok(Type::SentBy));
        }
        assert!(ty("sent:im", "sender").unwrap_err().contains("`sender`"));
    }

    // ------------------------------------------------------ who and what

    #[test]
    fn an_object_names_its_owner_when_the_grid_has() {
        let event = objects(Some(object_id()), jane(), false);
        assert_eq!(event.name(), "im:object");
        assert_eq!(at(&event, "sender.owner.uuid"), Value::Uuid(jane()));
        assert_eq!(at(&event, "sender.uuid"), Value::Uuid(object_id()));
        assert_eq!(at(&event, "sender.claimed_owner"), Value::Absent);
        // No owner is said.
        let event = objects(Some(object_id()), Uuid::nil(), false);
        assert_eq!(at(&event, "sender.owner"), Value::Absent);
        assert_eq!(at(&event, "sender.owner.uuid"), Value::Absent);
    }

    #[test]
    fn an_object_without_a_uuid_has_its_name() {
        let event = objects(None, jane(), false);
        assert_eq!(at(&event, "sender.uuid"), Value::Absent);
        assert_eq!(at(&event, "sender.name"), text("Collar"));
    }

    #[test]
    fn a_sender_has_a_kind_and_a_person() {
        let event = janes("hi");
        assert_eq!(at(&event, "sender.kind"), Value::Enum(Type::EntityKind, "avatar"));
        assert_eq!(at(&event, "sender.person.uuid"), Value::Uuid(jane()));
        // The person of an object is the avatar that owns it.
        let event = objects(Some(object_id()), jane(), false);
        assert_eq!(at(&event, "sender.kind"), Value::Enum(Type::EntityKind, "object"));
        assert_eq!(at(&event, "sender.person.uuid"), Value::Uuid(jane()));
        // A group's object has none, and neither has the grid.
        let event = objects(Some(object_id()), jane(), true);
        assert_eq!(at(&event, "sender.person"), Value::Absent);
        assert_eq!(at(&event, "sender.owner.kind"), Value::Enum(Type::EntityKind, "group"));
        assert_eq!(at(&event, "sender.owner.uuid"), Value::Uuid(jane()));
        let system = Source::System {
            name: "Second Life".to_string(),
        };
        let event = im(&message(system, "maintenance"), &nobody, 0);
        assert_eq!(event.name(), "im:system");
        assert_eq!(at(&event, "sender.kind"), Value::Enum(Type::EntityKind, "system"));
        assert_eq!(at(&event, "sender.name"), text("Second Life"));
        assert_eq!(at(&event, "sender.uuid"), Value::Absent);
        assert_eq!(at(&event, "sender.person"), Value::Absent);
        // The types of what a sender has.
        assert_eq!(ty("im", "sender.kind"), Ok(Type::EntityKind));
        assert_eq!(ty("im", "sender.name"), Ok(Type::String));
        assert_eq!(ty("im", "sender.uuid"), Ok(Type::Uuid));
        assert_eq!(ty("im", "sender.person"), Ok(Type::Avatar));
        assert_eq!(ty("im", "sender.person.uuid"), Ok(Type::Uuid));
        // A narrowed sender is a sender still.
        assert_eq!(ty("im:avatar", "sender.person"), Ok(Type::Avatar));
        assert_eq!(ty("im:object", "sender.kind"), Ok(Type::EntityKind));
    }

    // ------------------------------------------- paths and absent values

    #[test]
    fn a_field_of_some_members_is_absent_on_the_others() {
        assert_eq!(ty("im", "sender.owner"), Ok(Type::Owner));
        assert_eq!(ty("im", "sender.owner.uuid"), Ok(Type::Uuid));
        assert_eq!(ty("im", "sender.display_name"), Ok(Type::String));
        assert_eq!(ty("im:avatar", "sender.owner"), Ok(Type::Owner));
        assert_eq!(at(&janes("hi"), "sender.owner"), Value::Absent);
        // A field of an absent value is absent too.
        assert_eq!(at(&janes("hi"), "sender.owner.uuid"), Value::Absent);
    }

    #[test]
    fn a_members_name_narrows_the_value() {
        assert_eq!(ty("im", "sender.Avatar"), Ok(Type::Avatar));
        assert_eq!(ty("im", "sender.Avatar.uuid"), Ok(Type::Uuid));
        assert_eq!(ty("im", "sender.Object.owner.Group"), Ok(Type::Group));
        assert_eq!(ty("im:avatar", "sender.Avatar.uuid"), Ok(Type::Uuid));
        assert_eq!(at(&janes("hi"), "sender.Avatar.uuid"), Value::Uuid(jane()));
        let event = objects(Some(object_id()), jane(), false);
        assert_eq!(at(&event, "sender.Avatar.uuid"), Value::Absent);
        assert_eq!(at(&event, "sender.Avatar"), Value::Absent);
        assert_eq!(at(&event, "sender.Object.uuid"), Value::Uuid(object_id()));
        assert_eq!(at(&event, "sender.owner.Avatar.uuid"), Value::Uuid(jane()));
        assert_eq!(at(&event, "sender.owner.Group"), Value::Absent);
    }

    #[test]
    fn a_field_no_member_has_is_refused() {
        let error = ty("im", "sender.colour").unwrap_err();
        assert!(error.contains("`colour`") && error.contains("`Sender`"), "{error}");
        let error = ty("im:avatar", "sender.colour").unwrap_err();
        assert!(error.contains("`colour`"), "{error}");
        let error = ty("im", "colour").unwrap_err();
        assert!(error.contains("`colour`") && error.contains("`im`"), "{error}");
        let error = ty("im", "text.length").unwrap_err();
        assert!(error.contains("`length`") && error.contains("`string`"), "{error}");
        assert!(ty("im", "sender.Group").is_err());
        assert!(ty("sent:im", "to.person").is_err());
    }

    #[test]
    fn the_members_of_a_union_agree_on_the_fields_they_share() {
        // The type they are read as: an avatar's `name` is lazy and an
        // object's is not, and a sender's is lazy as an avatar's is.
        for union in [Type::Sender, Type::Owner] {
            for member in union.members() {
                for field in member.fields() {
                    let found = union_step(union, field.name).map(Type::read_as);
                    assert_eq!(found, Some(field.ty.read_as()), "{union}.{}", field.name);
                }
            }
        }
        assert_eq!(union_step(Type::Sender, "name"), Some(Type::Lazy(&Type::String)));
    }

    // ------------------------------------------------------ written forms

    #[test]
    fn scalars_are_read_from_their_written_forms() {
        assert_eq!(read(Type::Duration, "90s"), Ok(Value::Duration(Duration::from_secs(90))));
        assert_eq!(read(Type::Bool, "true"), Ok(Value::Bool(true)));
        assert_eq!(read(Type::Bool, "false"), Ok(Value::Bool(false)));
        assert_eq!(read(Type::Int, "-7"), Ok(Value::Int(-7)));
        assert_eq!(read(Type::String, "any text"), Ok(text("any text")));
        assert_eq!(read(Type::Any, "word"), Ok(text("word")));
        assert_eq!(read(Type::Uuid, &jane().to_string()), Ok(Value::Uuid(jane())));
        let error = read(Type::Int, "soon").unwrap_err();
        assert!(error.contains("`soon`") && error.contains("`int`"), "{error}");
        assert!(read(Type::Bool, "yes").unwrap_err().contains("`bool`"));
        assert!(read(Type::Uuid, "jane").unwrap_err().contains("`uuid`"));
        assert!(read(Type::Duration, "soon").unwrap_err().contains("duration"));
        assert!(read(Type::Time, "1700000000").unwrap_err().contains("no written form"));
        assert!(read(Type::Int, "99999999999999999999").is_err());
    }

    #[test]
    fn a_variable_has_the_types_of_the_table() {
        // Requirement "Types of a variable" of `variables`: every type is
        // read from its name, and is named as it was read.
        let scalars = [
            "string",
            "int",
            "float",
            "bool",
            "uuid",
            "duration",
            "amount",
            "EntityKind",
            "SentBy",
            "RequestKind",
            "ItemType",
            "TransactionKind",
            "DialogKind",
            "Sitting",
            "PlacementMode",
            "HeldSit",
            "Weekday",
            "Avatar",
            "Object",
            "Group",
            "Experience",
        ];
        assert_eq!(ELEMENTS.map(|(ty, ..)| ty.name()), scalars);
        for word in scalars.into_iter().chain(["Vector"]) {
            let ty = Type::variable(word).unwrap();
            assert_eq!(ty.name(), word);
            assert!(ty.element().is_none(), "{word}");
        }
        for element in scalars {
            for (outer, collection) in [("list", true), ("set", false)] {
                let word = format!("{outer}<{element}>");
                let ty = Type::variable(&word).unwrap();
                assert_eq!(ty.name(), word);
                assert_eq!(ty.to_string(), word);
                assert_eq!(ty.element().map(Type::name), Some(element), "{word}");
                assert_eq!(matches!(ty, Type::List(_)), collection, "{word}");
                assert!(!ty.comparable(), "{word}");
            }
        }
        assert_eq!(Type::variable("set<Avatar>"), Ok(Type::Set(&Type::Avatar)));
        assert_eq!(Type::variable("list<RequestKind>"), Ok(Type::List(&Type::RequestKind)));
        // The two lists an event carries are named as before.
        assert_eq!((KINDS.name(), BUTTONS.name()), ("list<RequestKind>", "list<string>"));
        for word in [
            "any",
            "time",
            "Location",
            "set<list<string>>",
            "list<>",
            "list<any>",
            "map<string>",
            "Float",
            "channel",
            "AvatarState",
            "localtime",
            "lazy<string>",
            "",
        ] {
            let error = Type::variable(word).unwrap_err();
            assert!(
                error.contains(&format!("`{word}` is no type of a variable"))
                    && error.contains("`string`, `int`, `float`")
                    && error.contains("`Experience`, `Vector`, and `list<T>` and `set<T>`"),
                "{word}: {error}"
            );
        }
        for word in ["list<Vector>", "set<Vector>"] {
            let error = Type::variable(word).unwrap_err();
            assert!(error.contains("a list and a set hold no `Vector`"), "{word}: {error}");
        }
    }

    #[test]
    fn a_position_is_written_as_three_numbers() {
        // Requirement "A position as a value" of `variables`.
        let spot = read(Type::Vector, "128 128 25.5").unwrap();
        assert_eq!(spot, vector([128.0, 128.0, 25.5]));
        assert_eq!(spot.show(), "128, 128, 25.5");
        assert_eq!(read(Type::Vector, "-1 0.5   3"), Ok(vector([-1.0, 0.5, 3.0])));
        for word in ["128 128", "128 128 25 1", "128 128 up", "", "128,128,25", "1e2 0 0"] {
            let error = read(Type::Vector, word).unwrap_err();
            assert!(
                error.contains("`Vector`") && error.contains("a position is three numbers"),
                "{word}: {error}"
            );
        }
    }

    #[test]
    fn an_enum_is_written_as_one_of_its_names() {
        assert_eq!(read(Type::SentBy, "operator"), Ok(Value::Enum(Type::SentBy, "operator")));
        assert_eq!(read(Type::EntityKind, "group"), Ok(Value::Enum(Type::EntityKind, "group")));
        let error = read(Type::SentBy, "owner").unwrap_err();
        assert!(error.contains("`owner`") && error.contains("`SentBy`"), "{error}");
        assert!(error.contains("`operator`") && error.contains("`bot`"), "{error}");
        assert!(read(Type::EntityKind, "operator").is_err());
        let by = at(&sent_to_jane("x", false, SentBy::Operator), "by");
        assert_eq!(equal(&by, &read(Type::SentBy, "operator").unwrap()), Some(true));
        assert_eq!(equal(&by, &read(Type::SentBy, "handler").unwrap()), Some(false));
    }

    #[test]
    fn who_and_what_are_written_as_uuids_and_an_avatar_as_a_name_too() {
        assert_eq!(read(Type::Avatar, "jane.doe"), Ok(Value::Name("jane doe".to_string())));
        assert_eq!(read(Type::Avatar, "Jane Doe"), Ok(Value::Name("jane doe".to_string())));
        assert_eq!(read(Type::Avatar, "sitbot"), Ok(Value::Name("sitbot resident".to_string())));
        assert!(matches!(read(Type::Avatar, &jane().to_string()), Ok(Value::Record(_))));
        assert!(read(Type::Avatar, "a b c").unwrap_err().contains("`Avatar`"));
        assert!(read(Type::Object, "Collar").unwrap_err().contains("UUID"));
        assert!(read(Type::Group, "Builders").unwrap_err().contains("UUID"));
        assert!(read(Type::Object, &object_id().to_string()).is_ok());
        assert!(read(Type::Sender, "Jane Doe").is_err());
        // In a pause key an avatar is a UUID.
        assert_eq!(read_key(Type::Avatar, &jane().to_string()), Ok(Key::Uuid(jane())));
        assert!(read_key(Type::Avatar, "jane.doe").unwrap_err().contains("UUID"));
        assert_eq!(read_key(Type::String, "hi"), Ok(Key::Text("hi".to_string())));
    }

    // ----------------------------------------------------------- equality

    #[test]
    fn an_avatar_equals_itself_by_uuid_or_by_name() {
        let sender = at(&janes("hi"), "sender");
        assert_eq!(equal(&sender, &read(Type::Avatar, "jane.doe").unwrap()), Some(true));
        assert_eq!(equal(&sender, &read(Type::Avatar, "JANE  DOE").unwrap()), Some(true));
        assert_eq!(equal(&sender, &read(Type::Avatar, "john.roe").unwrap()), Some(false));
        assert_eq!(equal(&sender, &read(Type::Avatar, &jane().to_string()).unwrap()), Some(true));
        assert_eq!(equal(&sender, &read(Type::Avatar, &john().to_string()).unwrap()), Some(false));
        // A single word stands for the last name `Resident`.
        let sitbot = at(&im_of(john(), "sitbot Resident", "hi"), "sender");
        assert_eq!(equal(&sitbot, &read(Type::Avatar, "sitbot").unwrap()), Some(true));
        // Without a name the bot cannot tell.
        let unnamed = Value::avatar(jane(), "", None);
        assert_eq!(equal(&unnamed, &read(Type::Avatar, "jane.doe").unwrap()), None);
    }

    #[test]
    fn an_object_is_not_its_owner() {
        let event = objects(Some(object_id()), jane(), false);
        let named = read(Type::Avatar, "Jane Doe").unwrap();
        let by_id = read(Type::Avatar, &jane().to_string()).unwrap();
        // The name of the owner is not known here; the UUID is.
        assert_eq!(equal(&at(&event, "sender.person"), &by_id), Some(true));
        assert_eq!(equal(&at(&event, "sender.Avatar"), &by_id), None);
        assert_eq!(equal(&at(&event, "sender"), &by_id), Some(false));
        // With the owner's name known, the person equals the name too.
        let known = |id: Uuid| {
            (id == jane()).then(|| Names {
                legacy: "Jane Doe".to_string(),
                display: "JD".to_string(),
            })
        };
        let source = Source::Object {
            id: Some(object_id()),
            name: "Jane Doe".to_string(),
            owner: jane(),
            group_owned: false,
        };
        let event = im(&message(source, "hi"), &known, 0);
        assert_eq!(equal(&at(&event, "sender.person"), &named), Some(true));
        assert_eq!(equal(&at(&event, "sender.Avatar"), &named), None);
        // An object named like an avatar equals no avatar.
        assert_eq!(equal(&at(&event, "sender"), &named), Some(false));
        assert_eq!(at(&event, "sender.person.display_name"), text("JD"));
    }

    #[test]
    fn objects_and_groups_are_equal_by_uuid() {
        let object = objects(Some(object_id()), jane(), true);
        let sender = at(&object, "sender");
        assert_eq!(equal(&sender, &read(Type::Object, &object_id().to_string()).unwrap()), Some(true));
        assert_eq!(equal(&sender, &read(Type::Object, &jane().to_string()).unwrap()), Some(false));
        // An object without a UUID equals nothing, itself included.
        let unnamed = at(&objects(None, jane(), false), "sender");
        assert_eq!(equal(&unnamed, &unnamed), Some(false));
        let owner = at(&object, "sender.owner");
        assert_eq!(equal(&owner, &read(Type::Group, &jane().to_string()).unwrap()), Some(true));
        // A group is no avatar, whatever its UUID.
        assert_eq!(equal(&owner, &read(Type::Avatar, &jane().to_string()).unwrap()), Some(false));
    }

    #[test]
    fn text_is_compared_letter_for_letter_and_absent_with_nothing() {
        assert_eq!(equal(&text("hello"), &text("Hello")), Some(false));
        assert_eq!(equal(&text("Hello"), &text("Hello")), Some(true));
        assert_eq!(equal(&Value::Int(1), &text("1")), Some(false));
        assert_eq!(equal(&Value::Absent, &text("x")), None);
        assert_eq!(equal(&text("x"), &Value::Absent), None);
        assert_eq!(equal(&Value::Absent, &Value::Absent), None);
    }

    // ------------------------------------------------------- types, keys

    #[test]
    fn a_type_fits_itself_and_the_union_it_is_a_member_of() {
        assert!(Type::Avatar.fits(Type::Avatar));
        assert!(Type::Avatar.fits(Type::Sender) && Type::Group.fits(Type::Owner));
        assert!(!Type::Sender.fits(Type::Avatar));
        assert!(!Type::Uuid.fits(Type::Avatar));
        assert!(!Type::Any.fits(Type::Any) && !Type::Any.fits(Type::String));
        for ty in [Type::String, Type::Time, Type::SentBy, Type::Avatar, Type::Object, Type::Group] {
            assert!(ty.comparable(), "{ty}");
        }
        for ty in [Type::Amount, Type::RequestKind, Type::ItemType, Type::Experience] {
            assert!(ty.comparable(), "{ty}");
        }
        for ty in [Type::Any, Type::Sender, Type::System, Type::Owner, Type::Event] {
            assert!(!ty.comparable(), "{ty}");
        }
        for ty in [Type::Item, Type::Request, KINDS] {
            assert!(!ty.comparable(), "{ty}");
        }
        // A list is no value of the type it holds, and the other way round.
        assert!(!KINDS.fits(Type::RequestKind) && !Type::RequestKind.fits(KINDS));
        assert_eq!((KINDS.element(), Type::RequestKind.element()), (Some(Type::RequestKind), None));
        assert!(Type::Experience.fits(Type::Experience) && !Type::Uuid.fits(Type::Experience));
        assert!(!Type::Amount.fits(Type::Int) && !Type::Int.fits(Type::Amount));
    }

    #[test]
    fn keys_are_values_that_can_be_hashed() {
        assert_eq!(key(&at(&janes("hi"), "sender")), Some(Key::Uuid(jane())));
        assert_eq!(key(&text("hi")), Some(Key::Text("hi".to_string())));
        assert_eq!(key(&Value::Absent), None);
        assert_eq!(key(&at(&objects(None, jane(), false), "sender")), None);
        assert_eq!(key(&Value::Name("jane doe".to_string())), None);
    }

    #[test]
    fn values_are_shown_for_the_log() {
        let sender = at(&janes("hi"), "sender");
        assert_eq!(sender.show(), format!("Jane Doe <{}>", jane()));
        assert_eq!(Value::avatar(jane(), "", None).show(), jane().to_string());
        assert_eq!(Value::Duration(Duration::from_secs(5400)).show(), "1h30m");
        assert_eq!(Value::system("Second Life").show(), "Second Life");
    }

    // ---------------------------------------------------- building events

    #[test]
    fn a_handler_reads_an_instant_message_as_typed_values() {
        let event = janes("hi");
        assert_eq!(event.name(), "im:avatar");
        assert_eq!(event.time(), 1_700_000_000);
        let Event::Im(im) = &event else { panic!("{event:?}") };
        let Sender::Avatar(sender) = &im.sender else {
            panic!("{:?}", im.sender)
        };
        assert_eq!(sender.uuid, jane());
        assert_eq!(sender.name.as_deref(), Some("Jane Doe"));
        assert_eq!(im.text, "hi");
        assert!(!im.offline);
        // A field without a value is told apart from one that has one.
        assert_eq!(sender.display_name, None);
        assert_eq!(im.sent_at, None);
        // An object says who owns it, and the grid is neither.
        let Event::Im(im) = objects(Some(object_id()), jane(), true) else {
            panic!("no instant message")
        };
        let Sender::Object(collar) = im.sender else {
            panic!("{:?}", im.sender)
        };
        assert_eq!((collar.uuid, collar.name.as_str()), (Some(object_id()), "Collar"));
        assert!(matches!(collar.owner, Some(Owner::Group(Group { uuid, name: None })) if uuid == jane()));
        let Event::SentIm(sent) = sent_to_jane("one moment", true, SentBy::Handler) else {
            panic!("no sent message")
        };
        assert_eq!(
            (sent.to.uuid, sent.text.as_str(), sent.auto, sent.by),
            (jane(), "one moment", true, SentBy::Handler)
        );
    }

    // ------------------------------------------------- the avatar's state

    fn prim() -> Uuid {
        Uuid::from_bytes([9; 16])
    }

    #[test]
    fn a_standing_avatar_has_its_region_and_its_position_twice() {
        let at = Some([128.0, 128.0, 25.0]);
        let state = avatar_state("Blue Lagoon", at, at, false, Sitting::Standing, "");
        assert_eq!(state.region, "Blue Lagoon");
        assert_eq!((state.position, state.raw), (at, at));
        assert_eq!(state.sitting, SitKind::None);
        assert_eq!(state.seat, None);
        // The simulator's report may be outdated, as after a teleport.
        let state = avatar_state("Blue Lagoon", at, None, false, Sitting::Standing, "");
        assert_eq!((state.position, state.raw), (at, None));
    }

    #[test]
    fn a_seated_avatar_has_its_seat_and_its_place_on_it() {
        let (place, on_seat) = (Some([131.0, 64.5, 23.0]), Some([0.0, 0.5, 0.6]));
        let state = avatar_state("Blue Lagoon", place, on_seat, true, Sitting::Object(prim()), "Bench");
        assert_eq!(state.sitting, SitKind::Object);
        assert_eq!((state.position, state.raw), (place, on_seat));
        let seat = state.seat.expect("a seat");
        assert_eq!((seat.uuid, seat.name.as_str()), (Some(prim()), "Bench"));
        assert_eq!((seat.owner, seat.claimed_owner), (None, None));
        // On the ground there is no seat, and the report is the place.
        let state = avatar_state("Blue Lagoon", place, place, false, Sitting::Ground, "");
        assert_eq!(state.sitting, SitKind::Ground);
        assert_eq!(state.seat, None);
        assert_eq!((state.position, state.raw), (place, place));
    }

    #[test]
    fn a_seat_that_is_not_placed_gives_no_position() {
        // What the session still holds is where the avatar stood.
        let (stood, on_seat) = (Some([100.0, 100.0, 25.0]), Some([0.0, 0.5, 0.6]));
        let state = avatar_state("Blue Lagoon", stood, on_seat, false, Sitting::Object(prim()), "");
        assert_eq!((state.position, state.raw), (None, on_seat));
        // The name is empty until the simulator has told it.
        assert_eq!(state.seat.map(|seat| seat.name), Some(String::new()));
    }

    #[test]
    fn a_seat_the_simulator_has_not_named_has_no_uuid() {
        let on_seat = Some([0.0, 0.5, 0.6]);
        let state = avatar_state("Blue Lagoon", None, on_seat, false, Sitting::Unnamed, "");
        assert_eq!(state.sitting, SitKind::Object);
        assert_eq!(state.seat.expect("a seat").uuid, None);
        assert_eq!(state.position, None);
    }

    #[test]
    fn a_state_is_read_through_its_fields() {
        let state = |at: &str| resolve(Type::AvatarState, &path(at));
        assert_eq!(state("region"), Ok(Type::String));
        assert_eq!(state("position"), Ok(Type::Vector));
        assert_eq!(state("position.x"), Ok(Type::Float));
        assert_eq!(state("raw.z"), Ok(Type::Float));
        assert_eq!(state("sitting"), Ok(Type::Sitting));
        assert_eq!(state("seat"), Ok(Type::Object));
        assert_eq!(state("seat.name"), Ok(Type::String));
        assert_eq!(state("seat.owner"), Ok(Type::Owner));
        let error = state("position.w").unwrap_err();
        assert!(error.contains("`w`") && error.contains("`Vector`"), "{error}");
        assert_eq!(state("seat.placement"), Ok(Type::Placement));
        assert_eq!(state("seat.distance"), Ok(Type::Float));
        let error = state("seat.description").unwrap_err();
        assert!(error.contains("`description`") && error.contains("`Object`"), "{error}");
        assert_eq!(read(Type::Sitting, "ground"), Ok(Value::Enum(Type::Sitting, "ground")));
        let error = read(Type::Sitting, "standing").unwrap_err();
        for name in ["`standing`", "`Sitting`", "`object`", "`ground`", "`none`"] {
            assert!(error.contains(name), "{name}: {error}");
        }
        // The names are those of `SitKind`.
        assert_eq!(
            Type::Sitting.names(),
            Some(&[SitKind::Object, SitKind::Ground, SitKind::None].map(SitKind::name)[..])
        );
        // Neither a state nor a position is compared as a whole or has a
        // written form; how the avatar sits is an enum, and is.
        for ty in [Type::Vector, Type::AvatarState] {
            assert!(!ty.comparable() && !ty.ordered(), "{ty}");
        }
        assert!(read(Type::AvatarState, "x").unwrap_err().contains("no written form"));
        assert!(read(Type::Vector, "x").unwrap_err().contains("three numbers"));
        assert!(Type::Sitting.comparable() && !Type::Sitting.ordered());
        assert_eq!(
            [Type::Vector, Type::Sitting, Type::AvatarState].map(|ty| (ty.name(), article(ty))),
            [("Vector", "a"), ("Sitting", "a"), ("AvatarState", "an")]
        );
    }

    fn lagoon() -> Location {
        Location {
            region: "Blue Lagoon".to_string(),
            position: [128.0, 64.0, 25.5],
        }
    }

    #[test]
    fn a_location_is_read_through_its_fields() {
        let place = |at: &str| resolve(Type::Location, &path(at));
        assert_eq!(place("region"), Ok(Type::String));
        for axis in ["x", "y", "z"] {
            assert_eq!(place(axis), Ok(Type::Float), "{axis}");
        }
        let error = place("position").unwrap_err();
        assert!(error.contains("`position`") && error.contains("`Location`"), "{error}");
        assert!(place("region.x").is_err());
        // Not compared as a whole, no order, no written form.
        assert!(!Type::Location.comparable() && !Type::Location.ordered());
        let error = read(Type::Location, "Home/128/128/25").unwrap_err();
        assert_eq!(error, "a `Location` has no written form");
        assert_eq!((Type::Location.name(), article(Type::Location)), ("Location", "a"));
        assert!(Type::variable("Location").is_err());
    }

    #[test]
    fn a_held_location_as_a_value() {
        // Scenario "A held location" of "Location", on the record.
        let held = location(&lagoon());
        assert_eq!(held.at(&path("region")), text("Blue Lagoon"));
        assert_eq!(held.at(&path("x")), Value::Float(128.0));
        assert_eq!(held.at(&path("y")), Value::Float(64.0));
        assert_eq!(held.at(&path("z")), Value::Float(25.5));
        assert_eq!(held.at(&path("position")), Value::Absent);
        // Shown as a `Location` prints, and no key.
        assert_eq!(held.show(), "Blue Lagoon/128/64/25.5");
        assert_eq!(held.show(), lagoon().to_string());
        assert_eq!(key(&held), None);
        assert_eq!(held.pending(), [] as [Lookup; 0]);
    }

    #[test]
    fn the_placement_mode_and_the_held_sit_are_enums() {
        assert_eq!(read(Type::PlacementMode, "manual"), Ok(Value::Enum(Type::PlacementMode, "manual")));
        assert_eq!(read(Type::HeldSit, "unchanged"), Ok(Value::Enum(Type::HeldSit, "unchanged")));
        // Scenario "What the bot holds" of "Enum types", on the word.
        let error = read(Type::HeldSit, "sitting").unwrap_err();
        for name in ["`sitting`", "`HeldSit`", "`object`", "`ground`", "`stand`", "`unchanged`"] {
            assert!(error.contains(name), "{name}: {error}");
        }
        let error = read(Type::PlacementMode, "held").unwrap_err();
        for name in ["`held`", "`PlacementMode`", "`holding`", "`manual`"] {
            assert!(error.contains(name), "{name}: {error}");
        }
        // The names are those of the code.
        assert_eq!(
            Type::PlacementMode.names(),
            Some(&[PlacementMode::Holding, PlacementMode::Manual].map(PlacementMode::name)[..])
        );
        assert_eq!(
            Type::HeldSit.names(),
            Some(
                &[
                    SitState::Object(Uuid::nil()),
                    SitState::Ground,
                    SitState::Stand,
                    SitState::Unchanged
                ]
                .map(|sit| held_sit(&sit))[..]
            )
        );
        for ty in [Type::PlacementMode, Type::HeldSit] {
            assert!(ty.comparable() && !ty.ordered(), "{ty}");
            assert_eq!(article(ty), "a");
            assert_eq!(Type::variable(ty.name()), Ok(ty));
        }
        assert_eq!(read_key(Type::HeldSit, "stand"), Ok(Key::Enum("stand")));
    }

    #[test]
    fn a_path_from_me_has_state_and_online() {
        assert_eq!(own(&[]), Ok(Type::Avatar));
        assert_eq!(own(&path("uuid")), Ok(Type::Uuid));
        assert_eq!(own(&path("display_name.must()")), Ok(Type::String));
        assert_eq!(own(&path("state")), Ok(Type::AvatarState));
        assert_eq!(own(&path("state.position.z")), Ok(Type::Float));
        assert_eq!(own(&path("online")), Ok(Type::Bool));
        assert!(own(&path("online.x")).unwrap_err().contains("`x`"));
        assert!(own(&path("state.region.x")).unwrap_err().contains("`x`"));
        let error = own(&path("state.quick()")).unwrap_err();
        assert!(error.contains("`state` is no lazy field"), "{error}");
        // Of another avatar neither is read, and the error says whose
        // they are.
        for at in ["state", "online", "state.region"] {
            let error = resolve(Type::Avatar, &path(at)).unwrap_err();
            let first = at.split('.').next().unwrap();
            assert_eq!(
                error,
                format!("an `Avatar` has no field `{first}`; of the avatars only `$me` has `state` and `online`")
            );
        }
        let error = resolve(Type::Sender, &path("state")).unwrap_err();
        assert!(error.contains("`state`") && error.contains("`$me`"), "{error}");
        let error = resolve(Type::Group, &path("state")).unwrap_err();
        assert!(!error.contains("`$me`"), "{error}");
    }

    /// Reads `at` from `value`, with every lookup still to be made.
    fn reading(value: &Value, at: &str) -> Read {
        value.read(&path(at), &|_| None)
    }

    #[test]
    fn a_state_as_a_value_standing() {
        // Scenarios "Standing" and "The numbers of a position" of "Avatar
        // state", read through the record.
        let at = Some([128.0, 64.0, 25.5]);
        let state = avatar_state("Blue Lagoon", at, at, false, Sitting::Standing, "").value();
        let value = |at: &str| state.at(&path(at));
        assert_eq!(value("region"), Value::Text("Blue Lagoon".to_string()));
        assert_eq!(value("position.x"), Value::Float(128.0));
        assert_eq!(value("position.y"), Value::Float(64.0));
        assert_eq!(value("position.z"), Value::Float(25.5));
        assert_eq!(value("raw.z"), Value::Float(25.5));
        assert_eq!(value("sitting"), Value::Enum(Type::Sitting, "none"));
        assert_eq!(value("seat"), Value::Absent);
        assert_eq!(value("seat.name"), Value::Absent);
        assert_eq!(value("position").show(), "128, 64, 25.5");
        assert_eq!(state.pending(), [] as [Lookup; 0]);
        // Neither is a key.
        assert_eq!(key(&state), None);
        assert_eq!(key(&value("position")), None);
    }

    #[test]
    fn a_state_as_a_value_seated() {
        // Scenario "Seated on an object" of "Avatar state".
        let (place, on_seat) = (Some([131.0, 64.5, 23.0]), Some([0.0, 0.5, 0.75]));
        let state = avatar_state("Blue Lagoon", place, on_seat, true, Sitting::Object(prim()), "Bench").value();
        let value = |at: &str| state.at(&path(at));
        assert_eq!(value("sitting"), Value::Enum(Type::Sitting, "object"));
        assert_eq!(value("seat.uuid"), Value::Uuid(prim()));
        assert_eq!(value("seat.name"), Value::Text("Bench".to_string()));
        assert_eq!(value("position.x"), Value::Float(131.0));
        assert_eq!(value("raw.z"), Value::Float(0.75));
        // The seat is an `Object` as any other: its owner is not ready,
        // and is looked up by the seat's UUID.
        assert_eq!(value("seat"), Value::object(Some(prim()), "Bench", Value::Absent, "", None));
        assert_eq!(
            reading(&state, "seat.owner"),
            Read::Needs {
                lookup: Lookup::Owner(prim()),
                must: false
            }
        );
        assert_eq!(reading(&state, "seat.owner.quick()"), Read::Value(Value::Absent));
        assert_eq!(state.pending(), [Lookup::Owner(prim()), Lookup::Object(prim())]);
        assert_eq!(key(&value("seat")), Some(Key::Uuid(prim())));
        // A seat the simulator has not placed gives no position, and no
        // height either.
        let state = avatar_state("Blue Lagoon", place, on_seat, false, Sitting::Object(prim()), "").value();
        assert_eq!(state.at(&path("position")), Value::Absent);
        assert_eq!(state.at(&path("position.z")), Value::Absent);
        // A seat without a UUID has no owner to look up.
        let state = avatar_state("Blue Lagoon", None, on_seat, false, Sitting::Unnamed, "").value();
        assert_eq!(state.at(&path("seat.uuid")), Value::Absent);
        assert_eq!(reading(&state, "seat.owner"), Read::Value(Value::Absent));
        assert_eq!(state.pending(), [] as [Lookup; 0]);
        // Scenario "Seated on the ground".
        let state = avatar_state("Blue Lagoon", place, place, false, Sitting::Ground, "").value();
        assert_eq!(state.at(&path("sitting")), Value::Enum(Type::Sitting, "ground"));
        assert_eq!(state.at(&path("seat")), Value::Absent);
    }

    #[test]
    fn the_state_event_is_in_the_table() {
        let def = super::event("state").expect("the state event");
        assert_eq!(def.ty, Type::Event);
        assert_eq!(EVENTS.len(), 73);
        assert!(event_names().contains("`state`"));
        // A name of its own and no family: `state:position` names nothing.
        for name in ["state:position", "state:", "states"] {
            assert!(super::event(name).is_none(), "{name}");
        }
        assert!(covers("state", "state"));
        for other in EVENTS.iter().map(|event| event.name).filter(|name| *name != "state") {
            assert!(!covers("state", other) && !covers(other, "state"), "{other}");
        }
        // Its two fields are read as `$me.state` is.
        let typed = |at: &str| def.resolve(&path(at));
        assert_eq!(typed("type"), Ok(Type::String));
        assert_eq!(typed("time"), Ok(Type::Time));
        assert_eq!(typed("state"), Ok(Type::AvatarState));
        assert_eq!(typed("old"), Ok(Type::AvatarState));
        assert_eq!(typed("state.region"), Ok(Type::String));
        assert_eq!(typed("old.region"), Ok(Type::String));
        assert_eq!(typed("state.position.z"), Ok(Type::Float));
        assert_eq!(typed("old.raw.x"), Ok(Type::Float));
        assert_eq!(typed("old.sitting"), Ok(Type::Sitting));
        assert_eq!(typed("state.seat"), Ok(Type::Object));
        assert_eq!(def.declared(&path("state.seat.owner")), Ok(Type::Lazy(&Type::Owner)));
        assert_eq!(typed("state.seat.owner"), Ok(Type::Owner));
        let error = typed("state.height").unwrap_err();
        assert!(error.contains("`height`") && error.contains("`AvatarState`"), "{error}");
        let error = typed("position").unwrap_err();
        assert!(error.contains("`state` event has no field `position`"), "{error}");
    }

    /// A `state` event at `time`, with the state as it is and as it was.
    fn state_event(state: Option<AvatarState>, old: Option<AvatarState>) -> Event {
        Event::State(StateChange {
            time: 1_700_000_000,
            state,
            old,
        })
    }

    #[test]
    fn the_state_event_as_a_filter_reads_it() {
        let here = Some([128.0, 128.0, 25.0]);
        let there = Some([130.0, 128.0, 24.5]);
        let standing = |at| avatar_state("Blue Lagoon", at, at, false, Sitting::Standing, "");
        // A login: no state before it.
        let login = state_event(Some(standing(here)), None);
        assert_eq!(login.name(), "state");
        assert_eq!(login.time(), 1_700_000_000);
        let record = login.record();
        assert_eq!(record.ty, Type::Event);
        assert_eq!(at(&login, "type"), text("state"));
        assert_eq!(at(&login, "time"), Value::Time(1_700_000_000));
        assert_eq!(at(&login, "state"), standing(here).value());
        assert_eq!(at(&login, "state.region"), text("Blue Lagoon"));
        assert_eq!(at(&login, "old"), Value::Absent);
        assert_eq!(at(&login, "old.region"), Value::Absent);
        // A lost session: no state after it.
        let lost = state_event(None, Some(standing(here)));
        assert_eq!(at(&lost, "state"), Value::Absent);
        assert_eq!(at(&lost, "old.region"), text("Blue Lagoon"));
        assert_eq!(at(&lost, "old.sitting"), Value::Enum(Type::Sitting, "none"));
        // A move: both, each position as the event has it.
        let moved = state_event(Some(standing(there)), Some(standing(here)));
        assert_eq!(at(&moved, "state.position.x"), Value::Float(130.0));
        assert_eq!(at(&moved, "state.position.z"), Value::Float(24.5));
        assert_eq!(at(&moved, "old.position.x"), Value::Float(128.0));
        assert_eq!(at(&moved, "old.raw.z"), Value::Float(25.0));
        // A sit on a prim: the seat is an `Object` with the prim's UUID.
        let seated = avatar_state("Blue Lagoon", here, Some([0.0, 0.0, 0.5]), true, Sitting::Object(prim()), "Chair");
        let sat = state_event(Some(seated), Some(standing(here)));
        assert_eq!(at(&sat, "state.sitting"), Value::Enum(Type::Sitting, "object"));
        assert_eq!(at(&sat, "state.seat.uuid"), Value::Uuid(prim()));
        assert_eq!(at(&sat, "state.seat.name"), text("Chair"));
        assert_eq!(at(&sat, "old.seat"), Value::Absent);
        // Every field the row of the table declares is in the record, and
        // nothing else.
        let def = super::event("state").unwrap();
        let names: Vec<&str> = sat.record().fields.iter().map(|(name, _)| *name).collect();
        let declared: Vec<&str> = def.fields.iter().map(|field| field.name).collect();
        assert_eq!(names, declared);
    }

    #[test]
    fn a_stored_message_is_offline_and_says_when_it_was_sent() {
        let source = Source::Avatar {
            id: jane(),
            name: "Jane Doe".to_string(),
        };
        let mut stored = message(source, "earlier");
        stored.sent_at = Some(1_600_000_000);
        let event = im(&stored, &nobody, 1_700_000_000);
        assert_eq!(event.name(), "im:avatar");
        assert_eq!(at(&event, "offline"), Value::Bool(true));
        assert_eq!(at(&event, "sent_at"), Value::Time(1_600_000_000));
        assert_eq!(at(&event, "time"), Value::Time(1_700_000_000));
    }

    #[test]
    fn a_display_name_is_there_when_the_bot_knows_it() {
        let known = |_: Uuid| {
            Some(Names {
                legacy: "Jane Doe".to_string(),
                display: "JD".to_string(),
            })
        };
        let source = Source::Avatar {
            id: jane(),
            name: "Jane Doe".to_string(),
        };
        let event = im(&message(source, "hi"), &known, 0);
        assert_eq!(at(&event, "sender.display_name"), text("JD"));
        assert_eq!(at(&event, "sender.name"), text("Jane Doe"));
    }

    #[test]
    fn a_sent_message_says_to_whom_how_and_by_whom() {
        let event = sent_to_jane("one moment", false, SentBy::Operator);
        assert_eq!(event.name(), "sent:im");
        assert_eq!(at(&event, "to.uuid"), Value::Uuid(jane()));
        assert_eq!(at(&event, "to.name"), text("Jane Doe"));
        assert_eq!(at(&event, "text"), text("one moment"));
        assert_eq!(at(&event, "auto"), Value::Bool(false));
        assert_eq!(at(&event, "by"), Value::Enum(Type::SentBy, "operator"));
        let event = sent_to_jane("Away", true, SentBy::Handler);
        assert_eq!(at(&event, "auto"), Value::Bool(true));
        assert_eq!(at(&event, "by"), Value::Enum(Type::SentBy, "handler"));
        // A recipient given by UUID has a name only when the bot knows it.
        let sent = commands::SentIm {
            to: jane(),
            name: String::new(),
            text: "hi".to_string(),
            auto: false,
            by: SentBy::Operator,
        };
        assert_eq!(at(&sent_im(&sent, &nobody, 0), "to.name"), Value::Absent);
    }

    fn moved(kind: MoveKind) -> Event {
        Event::Moved(Moved {
            time: 1_700_000_000,
            kind,
            by: SentBy::Operator,
            handler: None,
            sender: None,
            to: None,
            object: None,
        })
    }

    #[test]
    fn the_families_moved_and_teleport_stand_for_their_events() {
        let names = [MoveKind::Tp, MoveKind::Sit, MoveKind::Stand].map(|kind| moved(kind).name());
        assert_eq!(names, ["moved:tp", "moved:sit", "moved:stand"]);
        for name in names {
            assert!(covers("moved", name) && covers(name, name), "{name}");
            assert!(!covers("teleport", name) && !covers("moved:t", name), "{name}");
        }
        assert!(!covers("moved:tp", "moved:sit") && !covers("moved:tp", "moved"));
        let names = [teleport(None).name(), teleport(Some("no such region")).name()];
        assert_eq!(names, ["teleport:arrived", "teleport:failed"]);
        for name in names {
            assert!(covers("teleport", name) && !covers("moved", name), "{name}");
        }
        assert!(!covers("teleport:arrived", "teleport:failed"));
        // Neither family stands for the placement's own events.
        for name in ["placement", "placed"] {
            assert!(!covers("moved", name) && !covers("teleport", name) && covers(name, name));
        }
        assert!(!covers("placed", "placement") && !covers("place", "placed"));
    }

    /// A movement of `kind` by `by`, with nothing else told.
    fn movement(kind: MoveKind, by: SentBy) -> Moved {
        Moved {
            time: 1_700_000_000,
            kind,
            by,
            handler: None,
            sender: None,
            to: None,
            object: None,
        }
    }

    fn home_at(x: f32, y: f32, z: f32) -> Location {
        Location {
            region: "Home".to_string(),
            position: [x, y, z],
        }
    }

    fn held(mode: PlacementMode, location: Option<Location>, sit: SitState) -> Event {
        Event::Placement(PlacementChange {
            time: 1_700_000_000,
            mode,
            location,
            sit,
        })
    }

    #[test]
    fn the_movements_and_the_placement_are_in_the_table() {
        let listed = event_names();
        for name in ["moved", "moved:tp", "moved:sit", "moved:stand", "placement", "placed"] {
            assert_eq!(super::event(name).map(|event| event.ty), Some(Type::Event), "{name}");
            assert!(listed.contains(&format!("`{name}`")), "{name}: {listed}");
        }
        assert_eq!(EVENTS.len(), 73);
        // Scenarios "State is not for the handler command" and "Movements
        // are not for the handler command": neither names an event.
        for name in ["state:position", "moved:walk", "moved:", "move", "placements"] {
            assert!(super::event(name).is_none(), "{name}");
            assert!(!listed.contains(&format!("`{name}`")), "{name}: {listed}");
        }
        // The family stands for its three names, and for nothing else.
        for name in ["moved:tp", "moved:sit", "moved:stand"] {
            assert!(covers("moved", name), "{name}");
        }
        assert!(!covers("moved", "placement") && !covers("placement", "placed"));
    }

    #[test]
    fn every_field_of_a_movement_and_of_the_placement_has_its_type() {
        for name in ["moved", "moved:tp", "moved:sit", "moved:stand", "placement"] {
            assert_eq!(ty(name, "type"), Ok(Type::String), "{name}");
            assert_eq!(ty(name, "time"), Ok(Type::Time), "{name}");
            assert_eq!(ty(name, ""), Ok(Type::Event), "{name}");
        }
        for name in ["moved", "moved:tp", "moved:sit", "moved:stand"] {
            assert_eq!(ty(name, "by"), Ok(Type::SentBy), "{name}");
            assert_eq!(ty(name, "handler"), Ok(Type::String), "{name}");
            assert_eq!(ty(name, "sender"), Ok(Type::Uuid), "{name}");
            assert!(ty(name, "mode").is_err(), "{name}");
        }
        for name in ["moved", "moved:tp"] {
            assert_eq!(ty(name, "to"), Ok(Type::Location), "{name}");
            assert_eq!(ty(name, "to.region"), Ok(Type::String), "{name}");
            assert_eq!(ty(name, "to.z"), Ok(Type::Float), "{name}");
        }
        for name in ["moved", "moved:sit"] {
            assert_eq!(ty(name, "object"), Ok(Type::Uuid), "{name}");
        }
        for name in ["moved:sit", "moved:stand"] {
            assert_eq!(ty(name, "to"), Err(format!("a `{name}` event has no field `to`")));
        }
        assert_eq!(
            ty("moved:tp", "object"),
            Err("a `moved:tp` event has no field `object`".to_string())
        );
        assert_eq!(
            ty("moved:stand", "object"),
            Err("a `moved:stand` event has no field `object`".to_string())
        );
        assert_eq!(ty("placement", "mode"), Ok(Type::PlacementMode));
        assert_eq!(ty("placement", "location"), Ok(Type::Location));
        assert_eq!(ty("placement", "location.region"), Ok(Type::String));
        assert_eq!(ty("placement", "location.z"), Ok(Type::Float));
        assert_eq!(ty("placement", "sit"), Ok(Type::HeldSit));
        assert_eq!(ty("placement", "seat"), Ok(Type::Uuid));
        assert!(ty("placement", "by").is_err() && ty("placement", "seat.name").is_err());
        let error = ty("placement", "location.position").unwrap_err();
        assert!(error.contains("`position`") && error.contains("`Location`"), "{error}");
        // Which of them may be absent.
        for (name, wanted) in [("by", false), ("handler", true), ("sender", true), ("to", true), ("object", true)] {
            assert_eq!(field("moved", name).optional, wanted, "{name}");
        }
        for (name, wanted) in [("mode", false), ("location", true), ("sit", false), ("seat", true)] {
            assert_eq!(field("placement", name).optional, wanted, "{name}");
        }
    }

    #[test]
    fn whose_movement_it_was() {
        let names = [MoveKind::Tp, MoveKind::Sit, MoveKind::Stand].map(|kind| {
            let event = Event::Moved(movement(kind, SentBy::Operator));
            at(&event, "type")
        });
        assert_eq!(names, ["moved:tp", "moved:sit", "moved:stand"].map(text));
        // Scenario "Whose command": an object's forced stand.
        let stand = Event::Moved(Moved {
            sender: Some(Who::Object(object_id())),
            ..movement(MoveKind::Stand, SentBy::Rlv)
        });
        assert_eq!(at(&stand, "by"), Value::Enum(Type::SentBy, "rlv"));
        assert_eq!(at(&stand, "sender"), Value::Uuid(object_id()));
        assert_eq!(at(&stand, "handler"), Value::Absent);
        // Scenario "The operator's forced command": no sender.
        let own = Event::Moved(Moved {
            sender: Some(Who::Operator),
            ..movement(MoveKind::Stand, SentBy::Rlv)
        });
        assert_eq!(at(&own, "by"), Value::Enum(Type::SentBy, "rlv"));
        assert_eq!(at(&own, "sender"), Value::Absent);
        // Scenarios "A handler's own" and "The name of the handler that
        // holds the placement".
        let sit = Event::Moved(Moved {
            handler: Some("placement".to_string()),
            object: Some(object_id()),
            ..movement(MoveKind::Sit, SentBy::Handler)
        });
        assert_eq!(at(&sit, "by"), Value::Enum(Type::SentBy, "handler"));
        assert_eq!(at(&sit, "handler"), text("placement"));
        assert_eq!(at(&sit, "sender"), Value::Absent);
        // Scenario "An offer the rules accept".
        let accepted = Event::Moved(Moved {
            handler: Some("accept-tp".to_string()),
            ..movement(MoveKind::Tp, SentBy::Handler)
        });
        assert_eq!(at(&accepted, "handler"), text("accept-tp"));
        assert_eq!(at(&accepted, "to"), Value::Absent);
        // Scenario "An offer accepted for RLV".
        let rlv = Event::Moved(movement(MoveKind::Tp, SentBy::Bot));
        assert_eq!(at(&rlv, "by"), Value::Enum(Type::SentBy, "bot"));
        // Scenarios "The operator through a module" and "No handler and
        // no sender".
        let tp = Event::Moved(Moved {
            to: Some(home_at(128.0, 128.0, 25.0)),
            ..movement(MoveKind::Tp, SentBy::Operator)
        });
        assert_eq!(at(&tp, "by"), Value::Enum(Type::SentBy, "operator"));
        assert_eq!((at(&tp, "handler"), at(&tp, "sender")), (Value::Absent, Value::Absent));
        assert_eq!(at(&tp, "time"), Value::Time(1_700_000_000));
    }

    #[test]
    fn where_a_movement_goes() {
        // Scenario "Object of a sit".
        let sit = Event::Moved(Moved {
            object: Some(object_id()),
            ..movement(MoveKind::Sit, SentBy::Operator)
        });
        assert_eq!(at(&sit, "object"), Value::Uuid(object_id()));
        assert_eq!(at(&sit, "to"), Value::Absent);
        // Scenario "The ground".
        let ground = Event::Moved(movement(MoveKind::Sit, SentBy::Operator));
        assert_eq!(at(&ground, "object"), Value::Absent);
        // Scenarios "Destination of a teleport" and "The parts of a
        // destination".
        let tp = Event::Moved(Moved {
            to: Some(home_at(100.0, 120.0, 30.5)),
            ..movement(MoveKind::Tp, SentBy::Operator)
        });
        assert_eq!(at(&tp, "to.region"), text("Home"));
        assert_eq!(at(&tp, "to.x"), Value::Float(100.0));
        assert_eq!(at(&tp, "to.y"), Value::Float(120.0));
        assert_eq!(at(&tp, "to.z"), Value::Float(30.5));
        assert_eq!(at(&tp, "to").show(), "Home/100/120/30.5");
        assert_eq!(at(&tp, "object"), Value::Absent);
        // Scenarios "No destination" and "No destination for a request".
        let offer = Event::Moved(movement(MoveKind::Tp, SentBy::Handler));
        assert_eq!((at(&offer, "to"), at(&offer, "to.region")), (Value::Absent, Value::Absent));
        // A stand carries neither.
        let stand = Event::Moved(movement(MoveKind::Stand, SentBy::Operator));
        assert_eq!((at(&stand, "to"), at(&stand, "object")), (Value::Absent, Value::Absent));
    }

    #[test]
    fn what_a_placement_event_carries() {
        // Scenario "A held seat".
        let seat = held(PlacementMode::Holding, Some(lagoon()), SitState::Object(object_id()));
        assert_eq!(at(&seat, "type"), text("placement"));
        assert_eq!(at(&seat, "mode"), Value::Enum(Type::PlacementMode, "holding"));
        assert_eq!(at(&seat, "sit"), Value::Enum(Type::HeldSit, "object"));
        assert_eq!(at(&seat, "seat"), Value::Uuid(object_id()));
        // Scenario "A held location" of "Location".
        assert_eq!(at(&seat, "location.region"), text("Blue Lagoon"));
        assert_eq!(at(&seat, "location.x"), Value::Float(128.0));
        assert_eq!(at(&seat, "location.y"), Value::Float(64.0));
        assert_eq!(at(&seat, "location.z"), Value::Float(25.5));
        // Scenario "No seat held".
        let stand = held(PlacementMode::Manual, Some(lagoon()), SitState::Stand);
        assert_eq!(at(&stand, "mode"), Value::Enum(Type::PlacementMode, "manual"));
        assert_eq!(at(&stand, "sit"), Value::Enum(Type::HeldSit, "stand"));
        assert_eq!(at(&stand, "seat"), Value::Absent);
        for (sit, name) in [(SitState::Ground, "ground"), (SitState::Unchanged, "unchanged")] {
            let event = held(PlacementMode::Holding, None, sit);
            assert_eq!(at(&event, "sit"), Value::Enum(Type::HeldSit, name));
            assert_eq!(at(&event, "seat"), Value::Absent);
        }
        // Scenario "Nothing held" of "Location".
        let nothing = held(PlacementMode::Holding, None, SitState::Unchanged);
        assert_eq!(at(&nothing, "location"), Value::Absent);
        assert_eq!(at(&nothing, "location.region"), Value::Absent);
        assert_eq!(nothing.time(), 1_700_000_000);
    }

    #[test]
    fn of_the_placements_own_events_placed_carries_nothing() {
        let placed = Event::Placed { time: 1_700_000_000 };
        assert_eq!(placed.name(), "placed");
        let def = super::event("placed").expect("an event of the table");
        assert_eq!(def.resolve(&path("type")), Ok(Type::String));
        assert_eq!(def.resolve(&path("time")), Ok(Type::Time));
        assert!(def.resolve(&path("by")).is_err());
        assert_eq!(at(&placed, "type"), text("placed"));
        assert_eq!(at(&placed, "time"), Value::Time(1_700_000_000));
        assert_eq!(at(&placed, "sender"), Value::Absent);
    }

    #[test]
    fn attachments_restored_carries_what_is_missing_and_whether_it_was_compared() {
        // Requirement "Attachments restored event" of `bot-events`.
        let (hat, hud) = (Uuid::from_u128(0x4a7), Uuid::from_u128(0x40d));
        let restored = Event::AttachmentsRestored(AttachmentsRestored {
            time: 1_700_000_000,
            missing: vec![hat, hud],
            compared: true,
        });
        assert_eq!(restored.name(), "attachments_restored");
        assert_eq!(restored.time(), 1_700_000_000);
        let def = super::event("attachments_restored").expect("an event of the table");
        assert_eq!(def.resolve(&path("missing")), Ok(Type::List(&Type::Uuid)));
        assert_eq!(def.resolve(&path("compared")), Ok(Type::Bool));
        assert!(def.resolve(&path("by")).is_err());
        assert_eq!(at(&restored, "type"), text("attachments_restored"));
        assert_eq!(at(&restored, "missing"), Value::List(vec![Value::Uuid(hat), Value::Uuid(hud)]));
        assert_eq!(at(&restored, "compared"), Value::Bool(true));
        // A name of its own: no family covers it, and it covers nothing.
        assert!(covers("attachments_restored", "attachments_restored"));
        assert!(!covers("attachment", "attachments_restored"));
        assert!(!covers("attachments_restored", "attachment:attached"));
        assert!(super::event("attachments_restored:done").is_none());
    }

    // ------------------------------------------------------- requests

    fn ball() -> Uuid {
        Uuid::from_bytes([0xBA; 16])
    }

    fn builders() -> Uuid {
        Uuid::from_bytes([0xB1; 16])
    }

    fn realms() -> Uuid {
        Uuid::from_bytes([0xE1; 16])
    }

    fn janes_own() -> perms::Sender {
        perms::Sender::Avatar {
            id: jane(),
            name: "Jane Doe".to_string(),
        }
    }

    fn janes_owner() -> perms::Owner {
        perms::Owner::Avatar {
            id: Some(jane()),
            name: Some("Jane Doe".to_string()),
        }
    }

    fn ball_of(owner: perms::Owner) -> perms::Sender {
        perms::Sender::Object {
            id: Some(ball()),
            name: "Dance Ball".to_string(),
            owner,
        }
    }

    fn tp(text: &str) -> perms::Ask {
        perms::Ask::Tp {
            lure: Uuid::nil(),
            text: text.to_string(),
        }
    }

    fn friend(text: &str) -> perms::Ask {
        perms::Ask::Friend {
            transaction: Uuid::nil(),
            text: text.to_string(),
        }
    }

    fn script(mask: i32, experience: Option<&str>) -> perms::Ask {
        perms::Ask::Script {
            object: ball(),
            item: Uuid::nil(),
            mask,
            experience: experience.map(|name| perms::Experience {
                id: realms(),
                name: (!name.is_empty()).then(|| name.to_string()),
            }),
        }
    }

    fn notecard(item: Option<Uuid>, from_object: bool) -> perms::Ask {
        perms::Ask::Inventory {
            to: jane(),
            from_object,
            transaction: Uuid::nil(),
            asset_type: inventory::ASSET_NOTECARD,
            text: "Rules".to_string(),
            item,
        }
    }

    fn invitation(inviter: Option<Uuid>, group_name: Option<&str>, fee: i32) -> perms::Request {
        let sender = perms::Sender::Inviter {
            name: "Jane Doe".to_string(),
            id: inviter,
            group: builders(),
        };
        let ask = perms::Ask::Group {
            group: builders(),
            id: Uuid::nil(),
            fee,
            name: group_name.map(str::to_string),
        };
        perms::Request::new(sender, ask)
    }

    /// The request as its event carries it, RLV granting nothing.
    fn carried(sender: perms::Sender, ask: perms::Ask) -> Request {
        request(&perms::Request::new(sender, ask), &[], &nobody)
    }

    fn sent_by_object(carried: &Request) -> &Object {
        match &carried.sender {
            Some(Sender::Object(object)) => object,
            other => panic!("no object: {other:?}"),
        }
    }

    #[test]
    fn the_family_request_stands_for_the_seven_request_events() {
        let asks = [
            (tp(""), "request:tp"),
            (perms::Ask::TpRequest { text: String::new() }, "request:tprequest"),
            (friend(""), "request:friend"),
            (notecard(None, false), "request:inventory"),
            (script(0x10, None), "request:script"),
            (script(0x1034, Some("")), "request:experience"),
        ];
        let mut names: Vec<&str> = Vec::new();
        for (ask, name) in asks {
            let event = Event::Request(carried(janes_own(), ask));
            assert_eq!(event.name(), name);
            names.push(name);
        }
        let event = Event::Request(request(&invitation(None, None, 0), &[], &nobody));
        assert_eq!(event.name(), "request:group");
        names.push("request:group");
        for name in names {
            assert!(covers("request", name) && covers(name, name), "{name}");
            assert!(
                !covers("request:t", name) && !covers("im", name) && !covers("moved", name),
                "{name}"
            );
            // A handler can be made for it, and it is a request.
            assert_eq!(super::event(name).map(|def| def.ty), Some(Type::Request), "{name}");
        }
        assert!(!covers("request:tp", "request:tprequest") && !covers("request:tp", "request"));
        assert_eq!(super::event("request").map(|def| def.ty), Some(Type::Request));
        assert_eq!(event.record().ty, Type::Request);
    }

    #[test]
    fn a_request_event_carries_its_number_and_the_time_it_began_to_wait() {
        let mut waiting = perms::Waiting::default();
        for avatar in 1..=7 {
            let sender = perms::Sender::Avatar {
                id: Uuid::from_bytes([avatar; 16]),
                name: "Somebody".to_string(),
            };
            waiting.push(perms::Request::new(sender, tp("")));
        }
        let seventh = waiting.get(7).expect("request 7 waits");
        let event = Event::Request(request(seventh, &[], &nobody));
        let Event::Request(carried) = &event else { unreachable!() };
        assert_eq!(carried.number, 7);
        assert!(carried.time > 1_700_000_000 && event.time() == carried.time);
        // One that has not begun to wait has neither.
        let unnumbered = carried_tp("");
        assert_eq!((unnumbered.number, unnumbered.time), (0, 0));
    }

    fn carried_tp(text: &str) -> Request {
        carried(janes_own(), tp(text))
    }

    #[test]
    fn a_request_event_carries_one_kind_or_several() {
        // One kind.
        let anim = carried(ball_of(janes_owner()), script(0x10, None));
        assert_eq!(anim.kind(), RequestKind::One(perms::Kind::Anim));
        assert_eq!(anim.kinds, [perms::Kind::Anim]);
        assert_eq!(anim.permissions(), [perms::Kind::Anim]);
        // Several kinds: `multiple`, which `kinds` never holds.
        let both = carried(ball_of(janes_owner()), script(0x10 | 0x4, None));
        assert_eq!(both.kind(), RequestKind::Multiple);
        assert_eq!(both.kind().name(), "multiple");
        assert_eq!(both.kinds, [perms::Kind::Anim, perms::Kind::Controls]);
        assert_eq!(both.permissions(), both.kinds);
        // The other sorts have their one kind.
        assert_eq!(carried_tp("").kind(), RequestKind::One(perms::Kind::Tp));
        assert_eq!(carried(janes_own(), friend("")).kind().name(), "friend");
        let experience = carried(ball_of(janes_owner()), script(0x1034, Some("")));
        assert_eq!(experience.kinds, [perms::Kind::Experience]);
        assert_eq!(request(&invitation(None, None, 0), &[], &nobody).kinds, [perms::Kind::Group]);
    }

    #[test]
    fn a_request_kind_is_a_kind_of_request_or_multiple() {
        for kind in perms::Kind::ALL {
            assert_eq!(RequestKind::parse(kind.name()), Some(RequestKind::One(kind)));
            assert_eq!(RequestKind::One(kind).name(), kind.name());
        }
        assert_eq!(RequestKind::parse("multiple"), Some(RequestKind::Multiple));
        // A name outside the set is no value of the type.
        for name in ["money", "Tp", "script", ""] {
            assert_eq!(RequestKind::parse(name), None, "{name}");
        }
    }

    #[test]
    fn a_request_event_carries_what_the_request_says() {
        let offered = carried(janes_own(), friend("hello there"));
        assert_eq!(offered.text.as_deref(), Some("hello there"));
        assert_eq!(carried_tp("Join me in Ahern").text.as_deref(), Some("Join me in Ahern"));
        let asked = carried(
            janes_own(),
            perms::Ask::TpRequest {
                text: "may I come over?".to_string(),
            },
        );
        assert_eq!(asked.text.as_deref(), Some("may I come over?"));
        // One that says nothing has no text.
        assert_eq!(carried_tp("").text, None);
        assert_eq!(carried(ball_of(janes_owner()), script(0x10, None)).text, None);
    }

    #[test]
    fn an_inventory_offer_carries_its_item() {
        // A notecard of an avatar, which says which item it is.
        let item = Uuid::from_bytes([0x17; 16]);
        let offered = carried(janes_own(), notecard(Some(item), false));
        let Asked::Inventory { item: carried_item } = &offered.asked else {
            panic!("{:?}", offered.asked)
        };
        assert_eq!((carried_item.name.as_str(), carried_item.ty), ("Rules", "notecard"));
        assert_eq!(carried_item.uuid, Some(item));
        assert!(matches!(&offered.sender, Some(Sender::Avatar(avatar)) if avatar.uuid == jane()));
        // An object's offer does not say which, nor which object gives.
        let vendor = perms::Sender::Object {
            id: None,
            name: "Vendor".to_string(),
            owner: janes_owner(),
        };
        let offered = carried(vendor, notecard(None, true));
        assert!(matches!(&offered.asked, Asked::Inventory { item } if item.uuid.is_none()));
        let object = sent_by_object(&offered);
        assert_eq!((object.uuid, object.name.as_str()), (None, "Vendor"));
        assert!(matches!(&object.owner, Some(Owner::Avatar(owner)) if owner.uuid == jane()));
        assert_eq!(object.claimed_owner, None);
    }

    #[test]
    fn an_invitation_carries_its_group_its_fee_and_its_inviter() {
        // An invitation with a fee, whose inviter the grid found.
        let invited = request(&invitation(Some(jane()), Some("Builders"), 250), &[], &nobody);
        let Asked::Group { group, fee, inviter_name } = &invited.asked else {
            panic!("{:?}", invited.asked)
        };
        assert_eq!((group.uuid, group.name.as_deref()), (builders(), Some("Builders")));
        assert_eq!((*fee, inviter_name.as_str()), (250, "Jane Doe"));
        let Some(Sender::Avatar(inviter)) = &invited.sender else {
            panic!("{:?}", invited.sender)
        };
        assert_eq!((inviter.uuid, inviter.name.as_deref()), (jane(), Some("Jane Doe")));
        // The grid finds no avatar of that name: the name is all there is.
        let invited = request(&invitation(None, None, 0), &[], &nobody);
        assert_eq!(invited.sender, None);
        let Asked::Group { group, fee, inviter_name } = &invited.asked else {
            panic!("{:?}", invited.asked)
        };
        assert_eq!((group.name.as_deref(), *fee, inviter_name.as_str()), (None, 0, "Jane Doe"));
    }

    #[test]
    fn an_experience_request_carries_the_experience() {
        let named = carried(ball_of(janes_owner()), script(0x1034, Some("Linden Realms")));
        let Asked::Experience { experience } = &named.asked else {
            panic!("{:?}", named.asked)
        };
        assert_eq!((experience.uuid, experience.name.as_deref()), (realms(), Some("Linden Realms")));
        // Until the grid has told the name there is none.
        let unnamed = carried(ball_of(janes_owner()), script(0x1034, Some("")));
        assert!(matches!(&unnamed.asked, Asked::Experience { experience } if experience.name.is_none()));
    }

    #[test]
    fn an_objects_owner_is_there_only_when_the_grid_has_confirmed_it() {
        // Owner confirmed.
        let confirmed = carried(ball_of(janes_owner()), script(0x10, None));
        let object = sent_by_object(&confirmed);
        assert_eq!((object.uuid, object.name.as_str()), (Some(ball()), "Dance Ball"));
        let Some(Owner::Avatar(owner)) = &object.owner else {
            panic!("{:?}", object.owner)
        };
        assert_eq!((owner.uuid, owner.name.as_deref()), (jane(), Some("Jane Doe")));
        assert_eq!(object.claimed_owner, None);
        // Owner not confirmed: what the request names is claimed only.
        let claimed = carried(ball_of(perms::Owner::Unconfirmed("Jane Doe".to_string())), script(0x10, None));
        let object = sent_by_object(&claimed);
        assert_eq!((&object.owner, object.claimed_owner.as_deref()), (&None, Some("Jane Doe")));
        // A group that owns the object is its owner, and no avatar.
        let deeded = carried(ball_of(perms::Owner::Group(builders())), script(0x10, None));
        let object = sent_by_object(&deeded);
        assert!(matches!(&object.owner, Some(Owner::Group(group)) if group.uuid == builders()));
        assert_eq!(object.claimed_owner, None);
        // An avatar is the sender of what an avatar sends.
        for ask in [tp(""), friend(""), perms::Ask::TpRequest { text: String::new() }] {
            let sent = carried(janes_own(), ask);
            assert!(matches!(&sent.sender, Some(Sender::Avatar(avatar)) if avatar.uuid == jane()));
        }
    }

    #[test]
    fn a_requests_sender_has_a_display_name_when_the_bot_knows_it() {
        let known = |id: Uuid| {
            (id == jane()).then(|| Names {
                legacy: "Somebody Else".to_string(),
                display: "JD".to_string(),
            })
        };
        let sent = request(&perms::Request::new(janes_own(), tp("")), &[], &known);
        let Some(Sender::Avatar(avatar)) = &sent.sender else {
            panic!("{:?}", sent.sender)
        };
        // The name is the one the request gave.
        assert_eq!(
            (avatar.name.as_deref(), avatar.display_name.as_deref()),
            (Some("Jane Doe"), Some("JD"))
        );
    }

    #[test]
    fn a_script_request_says_which_permissions_rlv_grants() {
        let both = perms::Request::new(ball_of(janes_owner()), script(0x10 | 0x4, None));
        let carried = request(&both, &[perms::Kind::Controls], &nobody);
        assert_eq!(carried.permissions(), [perms::Kind::Anim, perms::Kind::Controls]);
        assert!(matches!(&carried.asked, Asked::Script { granted } if granted == &[perms::Kind::Controls]));
        // Without RLV none is.
        let carried = request(&both, &[], &nobody);
        assert!(matches!(&carried.asked, Asked::Script { granted } if granted.is_empty()));
    }

    #[test]
    fn a_request_reads_the_same_in_the_bots_lines_and_in_its_event() {
        let (jane_id, ball_id) = (jane(), ball());
        let vendor = |owner: perms::Owner| perms::Sender::Object {
            id: None,
            name: "Vendor".to_string(),
            owner,
        };
        let nameless = perms::Sender::Avatar {
            id: jane(),
            name: String::new(),
        };
        let unnamed_owner = perms::Owner::Avatar {
            id: Some(jane()),
            name: None,
        };
        let cases: Vec<(perms::Request, String)> = vec![
            // Every sort, of an avatar or of an object of an avatar.
            (
                perms::Request::new(janes_own(), tp("")),
                format!("teleport offer from Jane Doe <{jane_id}>"),
            ),
            (
                perms::Request::new(janes_own(), perms::Ask::TpRequest { text: String::new() }),
                format!("request of Jane Doe <{jane_id}> to be teleported here"),
            ),
            (
                perms::Request::new(janes_own(), friend("")),
                format!("friendship offer from Jane Doe <{jane_id}>"),
            ),
            (
                perms::Request::new(janes_own(), notecard(None, false)),
                format!("inventory offer from Jane Doe <{jane_id}> (notecard Rules)"),
            ),
            (
                perms::Request::new(ball_of(janes_owner()), script(0x10 | 0x4, None)),
                format!("permission request (anim, controls) from Dance Ball <{ball_id}> of Jane Doe <{jane_id}>"),
            ),
            (
                perms::Request::new(ball_of(janes_owner()), script(0x1034, Some("Linden Realms"))),
                format!(
                    "request from Dance Ball <{ball_id}> of Jane Doe <{jane_id}> to take part in the experience \"Linden Realms\" <{}>",
                    realms()
                ),
            ),
            (
                perms::Request::new(ball_of(janes_owner()), script(0x1034, Some(""))),
                format!(
                    "request from Dance Ball <{ball_id}> of Jane Doe <{jane_id}> to take part in the experience {}",
                    realms()
                ),
            ),
            (
                invitation(Some(jane()), Some("Builders"), 250),
                format!(
                    "invitation from Jane Doe <{jane_id}> into \"Builders\" <{}>, which costs L$250 to join",
                    builders()
                ),
            ),
            // Every form of sender.
            (
                invitation(None, None, 0),
                format!("invitation from Jane Doe into the group {}", builders()),
            ),
            (perms::Request::new(nameless, tp("")), format!("teleport offer from {jane_id}")),
            (
                perms::Request::new(ball_of(unnamed_owner.clone()), script(0x10, None)),
                format!("permission request (anim) from Dance Ball <{ball_id}> of the avatar {jane_id}"),
            ),
            (
                perms::Request::new(ball_of(perms::Owner::Group(builders())), script(0x10, None)),
                format!("permission request (anim) from Dance Ball <{ball_id}> of a group"),
            ),
            (
                perms::Request::new(ball_of(perms::Owner::Unconfirmed("Jane Doe".to_string())), script(0x10, None)),
                format!("permission request (anim) from Dance Ball <{ball_id}>, said to be of Jane Doe (not confirmed)"),
            ),
            (
                perms::Request::new(vendor(unnamed_owner), notecard(None, true)),
                format!("inventory offer from the object \"Vendor\" of the avatar {jane_id} (notecard Rules)"),
            ),
            (
                perms::Request::new(vendor(janes_owner()), notecard(None, true)),
                format!("inventory offer from the object \"Vendor\" of Jane Doe <{jane_id}> (notecard Rules)"),
            ),
            (
                perms::Request::new(vendor(perms::Owner::Group(builders())), notecard(None, true)),
                "inventory offer from the object \"Vendor\" of a group (notecard Rules)".to_string(),
            ),
        ];
        for (asked, text) in cases {
            assert_eq!(asked.describe(), text);
            assert_eq!(request(&asked, &[], &nobody).describe(), text);
            // The sender's own words are the ones the lists show.
            assert!(text.contains(&asked.sender.to_string()), "{text}: {}", asked.sender);
        }
    }

    // ------------------------------------- the types a request brings

    #[test]
    fn an_amount_is_written_in_digits() {
        // Scenario "An amount" of "Scalar types".
        assert_eq!(read(Type::Amount, "0"), Ok(Value::Amount(0)));
        assert_eq!(read(Type::Amount, "250"), Ok(Value::Amount(250)));
        assert_eq!(read(Type::Amount, "2147483647"), Ok(Value::Amount(2_147_483_647)));
        let error = read(Type::Amount, "free").unwrap_err();
        assert!(error.contains("`free`") && error.contains("`amount`"), "{error}");
        for word in ["2147483648", "-1", "+5", "2.5", "L$5", ""] {
            assert!(read(Type::Amount, word).is_err(), "{word}");
        }
        // Never with an `int`.
        assert_eq!(equal(&Value::Amount(5), &Value::Int(5)), Some(false));
        assert_eq!(equal(&Value::Amount(5), &Value::Amount(5)), Some(true));
        assert_eq!(key(&Value::Amount(5)), Some(Key::Amount(5)));
        assert_eq!(read_key(Type::Amount, "5"), Ok(Key::Amount(5)));
        assert_eq!(
            (Value::Amount(250).show(), Key::Amount(250).show()),
            ("250".to_string(), "250".to_string())
        );
        assert_eq!(Type::Amount.to_string(), "amount");
    }

    #[test]
    fn the_names_of_request_kind_and_item_type_come_from_the_code_that_has_them() {
        let kinds = Type::RequestKind.names().expect("an enum");
        let mut wanted: Vec<&str> = perms::Kind::ALL.iter().map(|kind| kind.name()).collect();
        wanted.push("multiple");
        assert_eq!(kinds, wanted);
        for name in kinds {
            assert_eq!(read(Type::RequestKind, name), Ok(Value::Enum(Type::RequestKind, name)));
            assert!(RequestKind::parse(name).is_some(), "{name}");
        }
        let types = Type::ItemType.names().expect("an enum");
        for asset_type in -300..=300 {
            let name = inventory::type_name(asset_type);
            assert!(types.contains(&name), "{asset_type}: {name}");
        }
        for name in ["notecard", "object", "folder", "landmark", "link", "other"] {
            assert_eq!(read(Type::ItemType, name), Ok(Value::Enum(Type::ItemType, name)));
        }
        assert_eq!(types.iter().filter(|name| **name == "other").count(), 1);
        assert_eq!(types.last(), Some(&"other"));
        // A name outside the set is no value of the type.
        let error = read(Type::RequestKind, "dance").unwrap_err();
        assert!(error.contains("`dance`") && error.contains("`RequestKind`"), "{error}");
        assert!(read(Type::RequestKind, "money").is_err() && read(Type::ItemType, "anim").is_err());
        assert!(read(Type::ItemType, "Notecard").unwrap_err().contains("`ItemType`"));
    }

    #[test]
    fn a_kind_of_request_is_one_kind_or_multiple() {
        // Scenario "A kind of request" of "Enum types".
        let anim = read(Type::RequestKind, "anim").unwrap();
        let one = Event::Request(carried(ball_of(janes_owner()), script(0x10, None)));
        assert_eq!(equal(&at(&one, "kind"), &anim), Some(true));
        let both = Event::Request(carried(ball_of(janes_owner()), script(0x10 | 0x4, None)));
        assert_eq!(at(&both, "kind"), Value::Enum(Type::RequestKind, "multiple"));
        assert_eq!(equal(&at(&both, "kind"), &anim), Some(false));
        assert_eq!(ty("request:script", "kind"), Ok(Type::RequestKind));
    }

    #[test]
    fn a_type_of_item_is_one_of_the_inventorys_names() {
        // Scenario "A type of item" of "Enum types".
        let offered = Event::Request(carried(janes_own(), notecard(None, false)));
        assert_eq!(ty("request:inventory", "item.type"), Ok(Type::ItemType));
        let notecard = read(Type::ItemType, "notecard").unwrap();
        assert_eq!(equal(&at(&offered, "item.type"), &notecard), Some(true));
        assert_eq!(
            equal(&at(&offered, "item.type"), &read(Type::ItemType, "object").unwrap()),
            Some(false)
        );
    }

    #[test]
    fn an_experience_is_written_and_compared_by_its_uuid() {
        // Scenario "Experience" of "Equality".
        let asked = Event::Request(carried(ball_of(janes_owner()), script(0x1034, Some("Linden Realms"))));
        assert_eq!(asked.name(), "request:experience");
        assert_eq!(ty("request:experience", "experience"), Ok(Type::Experience));
        let written = read(Type::Experience, &realms().to_string()).unwrap();
        assert_eq!(equal(&at(&asked, "experience"), &written), Some(true));
        let other = read(Type::Experience, &builders().to_string()).unwrap();
        assert_eq!(equal(&at(&asked, "experience"), &other), Some(false));
        // An experience is no group, whatever its UUID.
        let group = read(Type::Group, &realms().to_string()).unwrap();
        assert_eq!(equal(&at(&asked, "experience"), &group), Some(false));
        assert!(read(Type::Experience, "Linden Realms").unwrap_err().contains("UUID"));
        assert_eq!(key(&at(&asked, "experience")), Some(Key::Uuid(realms())));
        assert_eq!(at(&asked, "experience.name"), text("Linden Realms"));
        assert_eq!(at(&asked, "experience").show(), format!("Linden Realms <{}>", realms()));
        assert_eq!(read_key(Type::Experience, &realms().to_string()), Ok(Key::Uuid(realms())));
    }

    #[test]
    fn what_has_no_written_form_is_not_read() {
        for ty in [Type::Item, Type::Request, KINDS] {
            let error = read(ty, "x").unwrap_err();
            assert!(error.contains("no written form") && error.contains(&format!("`{ty}`")), "{error}");
        }
        assert_eq!(KINDS.to_string(), "list<RequestKind>");
        assert_eq!(Type::Request.to_string(), "Request");
        assert_eq!(key(&Value::List(vec![Value::Int(1)])), None);
        let kinds = Value::kinds(&[perms::Kind::Anim, perms::Kind::Controls]);
        assert_eq!(kinds.show(), "anim, controls");
    }

    // ------------------------------------------- the rows of the requests

    const REQUESTS: [&str; 7] = [
        "request:tp",
        "request:tprequest",
        "request:friend",
        "request:inventory",
        "request:group",
        "request:script",
        "request:experience",
    ];

    #[test]
    fn the_request_events_are_in_the_table() {
        let listed = event_names();
        for name in REQUESTS.into_iter().chain(["request"]) {
            let def = super::event(name).expect(name);
            assert!(listed.contains(&format!("`{name}`")), "{listed}");
            // `$ev` is the request itself.
            assert_eq!(def.resolve(&[]), Ok(Type::Request), "{name}");
            assert_eq!(def.ty, Type::Request);
        }
        // An event of any other name is no request.
        for name in ["im", "im:avatar", "sent", "sent:im", "placed"] {
            assert_eq!(ty(name, ""), Ok(Type::Event), "{name}");
        }
        assert!(super::event("request:money").is_none());
    }

    #[test]
    fn the_fields_of_a_request_have_their_types() {
        // "Types of a request's fields".
        for name in REQUESTS.into_iter().chain(["request"]) {
            assert_eq!(ty(name, "type"), Ok(Type::String), "{name}");
            assert_eq!(ty(name, "time"), Ok(Type::Time), "{name}");
            assert_eq!(ty(name, "number"), Ok(Type::Int), "{name}");
            assert_eq!(ty(name, "kind"), Ok(Type::RequestKind), "{name}");
            assert_eq!(ty(name, "kinds"), Ok(KINDS), "{name}");
            assert_eq!(ty(name, "text"), Ok(Type::String), "{name}");
        }
        assert_eq!(ty("request:inventory", "item"), Ok(Type::Item));
        assert_eq!(ty("request:inventory", "item.uuid"), Ok(Type::Uuid));
        assert_eq!(ty("request:inventory", "item.name"), Ok(Type::String));
        assert_eq!(ty("request:group", "group"), Ok(Type::Group));
        assert_eq!(ty("request:group", "group.uuid"), Ok(Type::Uuid));
        assert_eq!(ty("request:group", "fee"), Ok(Type::Amount));
        assert_eq!(ty("request:group", "inviter_name"), Ok(Type::String));
        assert_eq!(ty("request:script", "permissions"), Ok(KINDS));
        assert_eq!(ty("request:script", "granted"), Ok(KINDS));
        assert_eq!(ty("request:experience", "experience.uuid"), Ok(Type::Uuid));
        // What a sort does not carry, its event does not have.
        let error = ty("request:tp", "fee").unwrap_err();
        assert!(error.contains("`fee`") && error.contains("`request:tp`"), "{error}");
        assert!(ty("request:script", "item").is_err() && ty("request:experience", "permissions").is_err());
        // A list has no fields.
        let error = ty("request:script", "permissions.first").unwrap_err();
        assert!(error.contains("`first`") && error.contains("list<RequestKind>"), "{error}");
    }

    #[test]
    fn the_sender_of_a_request_has_the_type_its_event_gives() {
        // "Type of a request's sender".
        for name in ["request:tp", "request:tprequest", "request:friend", "request:group"] {
            assert_eq!(ty(name, "sender"), Ok(Type::Avatar), "{name}");
            // A narrowed sender is a sender still.
            assert_eq!(ty(name, "sender.person"), Ok(Type::Avatar), "{name}");
            assert_eq!(ty(name, "sender.kind"), Ok(Type::EntityKind), "{name}");
        }
        for name in ["request:script", "request:experience"] {
            assert_eq!(ty(name, "sender"), Ok(Type::Object), "{name}");
            assert_eq!(ty(name, "sender.owner"), Ok(Type::Owner), "{name}");
            assert_eq!(ty(name, "sender.person"), Ok(Type::Avatar), "{name}");
        }
        for name in ["request:inventory", "request"] {
            assert_eq!(ty(name, "sender"), Ok(Type::Sender), "{name}");
            assert_eq!(ty(name, "sender.Avatar"), Ok(Type::Avatar), "{name}");
            assert_eq!(ty(name, "sender.person.uuid"), Ok(Type::Uuid), "{name}");
        }
        // Optional where an invitation's inviter may be absent.
        let sender = |name: &str| {
            let def = super::event(name).unwrap();
            *def.fields.iter().find(|field| field.name == "sender").expect("a sender")
        };
        for name in ["request:group", "request"] {
            assert!(sender(name).optional, "{name}");
        }
        for name in [
            "request:tp",
            "request:tprequest",
            "request:friend",
            "request:inventory",
            "request:script",
        ] {
            assert!(!sender(name).optional, "{name}");
        }
        assert_eq!(sender("request:group").of, Some(Type::Sender));
        assert_eq!(sender("request:experience").of, Some(Type::Sender));
        // The inviter the grid did not find is absent.
        let invited = Event::Request(request(&invitation(None, None, 0), &[], &nobody));
        assert_eq!(at(&invited, "sender"), Value::Absent);
        assert_eq!(at(&invited, "sender.uuid"), Value::Absent);
    }

    #[test]
    fn the_family_request_has_every_field_of_its_events_as_an_optional_one() {
        // "Fields of some events of a family".
        let family = super::event("request").unwrap();
        for name in REQUESTS {
            let def = super::event(name).unwrap();
            for field in def.fields {
                let of_family = family.fields.iter().find(|known| known.name == field.name);
                let of_family = of_family.unwrap_or_else(|| panic!("the family has no `{}` of {name}", field.name));
                // What only some of them carry, or one of them at times
                // only, is optional on the family.
                let always = REQUESTS.iter().all(|other| {
                    let other = super::event(other).unwrap();
                    other.fields.iter().any(|known| known.name == field.name && !known.optional)
                });
                assert_eq!(of_family.optional, !always, "{name}: {}", field.name);
                if field.name != "sender" {
                    assert_eq!(of_family.ty, field.ty, "{name}: {}", field.name);
                }
            }
        }
        // And nothing that none of them carries.
        for field in family.fields {
            let carried = REQUESTS
                .iter()
                .any(|name| super::event(name).unwrap().fields.iter().any(|known| known.name == field.name));
            assert!(carried, "{}", field.name);
        }
        // Scenario "No such field".
        let error = ty("request", "price").unwrap_err();
        assert!(error.contains("`price`") && error.contains("`request`"), "{error}");
        assert_eq!(ty("request", "fee"), Ok(Type::Amount));
        assert_eq!(ty("request", "item.type"), Ok(Type::ItemType));
        assert_eq!(ty("request", "permissions"), Ok(KINDS));
    }

    // -------------------------------------------- the record of a request

    /// One request of every sort, as its event.
    fn one_of_every_sort() -> Vec<Event> {
        let of = |sender: perms::Sender, ask: perms::Ask| Event::Request(carried(sender, ask));
        vec![
            of(janes_own(), tp("Join me in Ahern")),
            of(janes_own(), perms::Ask::TpRequest { text: String::new() }),
            of(janes_own(), friend("hello there")),
            of(janes_own(), notecard(Some(Uuid::from_bytes([0x17; 16])), false)),
            Event::Request(request(&invitation(Some(jane()), Some("Builders"), 250), &[], &nobody)),
            Event::Request(request(
                &perms::Request::new(ball_of(janes_owner()), script(0x10 | 0x4, None)),
                &[perms::Kind::Controls],
                &nobody,
            )),
            of(ball_of(janes_owner()), script(0x1034, Some("Linden Realms"))),
        ]
    }

    #[test]
    fn a_request_is_read_by_the_paths_of_its_fields() {
        let events = one_of_every_sort();
        let names: Vec<&str> = events.iter().map(Event::name).collect();
        assert_eq!(names, REQUESTS);
        let kind = |name: &'static str| Value::Enum(Type::RequestKind, name);
        for (event, wanted) in events
            .iter()
            .zip(["tp", "tprequest", "friend", "inventory", "group", "multiple", "experience"])
        {
            let name = event.name();
            assert_eq!(at(event, "type"), text(name));
            assert_eq!(at(event, "time"), Value::Time(0), "{name}");
            assert_eq!(at(event, "number"), Value::Int(0), "{name}");
            assert_eq!(at(event, "kind"), kind(wanted), "{name}");
            assert_eq!(event.record().ty, Type::Request);
            // Every field of the event's row that is not optional is there.
            let def = super::event(name).unwrap();
            for field in def.fields {
                let value = at(event, field.name);
                assert!(field.optional || !value.is_absent(), "{name}: {}", field.name);
            }
        }
        let [tp, tprequest, friend, inventory, group, script, experience] = &events[..] else {
            panic!("seven sorts")
        };
        assert_eq!(at(tp, "kinds"), Value::List(vec![kind("tp")]));
        assert_eq!(at(tp, "text"), text("Join me in Ahern"));
        assert_eq!(at(tp, "sender.uuid"), Value::Uuid(jane()));
        assert_eq!(at(tp, "sender.name"), text("Jane Doe"));
        assert_eq!(at(tp, "sender.kind"), Value::Enum(Type::EntityKind, "avatar"));
        // One that says nothing has no text.
        assert_eq!(at(tprequest, "text"), Value::Absent);
        assert_eq!(at(friend, "text"), text("hello there"));
        assert_eq!(at(inventory, "item.name"), text("Rules"));
        assert_eq!(at(inventory, "item.type"), Value::Enum(Type::ItemType, "notecard"));
        assert_eq!(at(inventory, "item.uuid"), Value::Uuid(Uuid::from_bytes([0x17; 16])));
        assert_eq!(at(group, "group.uuid"), Value::Uuid(builders()));
        assert_eq!(at(group, "group.name"), text("Builders"));
        assert_eq!(at(group, "fee"), Value::Amount(250));
        assert_eq!(at(group, "sender.uuid"), Value::Uuid(jane()));
        assert_eq!(at(script, "kinds"), Value::List(vec![kind("anim"), kind("controls")]));
        assert_eq!(at(script, "permissions"), at(script, "kinds"));
        assert_eq!(at(script, "granted"), Value::List(vec![kind("controls")]));
        assert_eq!(at(script, "sender.uuid"), Value::Uuid(ball()));
        assert_eq!(at(script, "sender.person.uuid"), Value::Uuid(jane()));
        assert_eq!(at(script, "sender.owner.kind"), Value::Enum(Type::EntityKind, "avatar"));
        assert_eq!(at(experience, "experience.uuid"), Value::Uuid(realms()));
        assert_eq!(at(experience, "sender.name"), text("Dance Ball"));
    }

    #[test]
    fn an_objects_offer_does_not_say_which_item_it_is() {
        // Scenario "Item of an object's offer" of "Who and what".
        let vendor = perms::Sender::Object {
            id: None,
            name: "Vendor".to_string(),
            owner: janes_owner(),
        };
        let offered = Event::Request(carried(vendor, notecard(None, true)));
        assert_eq!(at(&offered, "item.name"), text("Rules"));
        assert_eq!(at(&offered, "item.uuid"), Value::Absent);
        assert_eq!(at(&offered, "sender.uuid"), Value::Absent);
        assert_eq!(at(&offered, "sender.Avatar"), Value::Absent);
        assert_eq!(at(&offered, "sender.person.uuid"), Value::Uuid(jane()));
    }

    #[test]
    fn an_invitation_says_what_it_costs_and_who_invites() {
        // Scenarios "A free invitation" and "The inviter's name" of "Types
        // of a request's fields".
        let free = Event::Request(request(&invitation(Some(jane()), Some("Builders"), 0), &[], &nobody));
        let costly = Event::Request(request(&invitation(Some(jane()), Some("Builders"), 250), &[], &nobody));
        let nothing = read(Type::Amount, "0").unwrap();
        assert_eq!(equal(&at(&free, "fee"), &nothing), Some(true));
        assert_eq!(equal(&at(&costly, "fee"), &nothing), Some(false));
        let named = read(Type::String, "Jane Doe").unwrap();
        assert_eq!(equal(&at(&free, "inviter_name"), &named), Some(true));
        // The name is there whether the grid found the inviter or not.
        let unfound = Event::Request(request(&invitation(None, None, 0), &[], &nobody));
        assert_eq!(equal(&at(&unfound, "inviter_name"), &named), Some(true));
        assert_eq!(at(&unfound, "group.name"), Value::Absent);
    }

    #[test]
    fn a_field_of_one_sort_is_absent_on_the_others() {
        // Scenario "A field of one sort" of "Fields of some events of a
        // family".
        let nothing = read(Type::Amount, "0").unwrap();
        let free = Event::Request(request(&invitation(Some(jane()), None, 0), &[], &nobody));
        assert_eq!(equal(&at(&free, "fee"), &nothing), Some(true));
        let offer = Event::Request(carried_tp(""));
        assert_eq!(at(&offer, "fee"), Value::Absent);
        assert_eq!(equal(&at(&offer, "fee"), &nothing), None);
        for field in ["item", "group", "inviter_name", "permissions", "granted", "experience", "item.type"] {
            assert_eq!(at(&offer, field), Value::Absent, "{field}");
        }
        // Each sort carries its own and none of another's.
        for event in one_of_every_sort() {
            let def = super::event(event.name()).unwrap();
            for field in super::event("request").unwrap().fields {
                let carried = def.fields.iter().any(|known| known.name == field.name);
                let absent = at(&event, field.name).is_absent();
                assert!(carried || absent, "{}: {}", event.name(), field.name);
            }
        }
    }

    #[test]
    fn a_request_is_named_in_a_command_by_its_number_or_its_group() {
        let mut waiting = perms::Waiting::default();
        let asks = [
            (janes_own(), tp(""), "tp"),
            (janes_own(), perms::Ask::TpRequest { text: String::new() }, "tprequest"),
            (janes_own(), friend(""), "friend"),
            (janes_own(), notecard(None, false), "inventory"),
            (ball_of(janes_owner()), script(0x10 | 0x4, None), "anim"),
            (ball_of(janes_owner()), script(0x1034, Some("")), "experience"),
        ];
        for (place, (sender, ask, kind)) in asks.into_iter().enumerate() {
            // Each from another avatar or object, so that all of them wait.
            let sender = match sender {
                perms::Sender::Avatar { name, .. } => perms::Sender::Avatar {
                    id: Uuid::from_bytes([place as u8 + 1; 16]),
                    name,
                },
                perms::Sender::Object { name, owner, .. } => perms::Sender::Object {
                    id: Some(Uuid::from_bytes([place as u8 + 1; 16])),
                    name,
                    owner,
                },
                other => other,
            };
            waiting.push(perms::Request::new(sender, ask));
            let number = place as u64 + 1;
            let carried = request(waiting.get(number).expect("it waits"), &[], &nobody);
            assert_eq!(carried.command_words(), Some((kind.to_string(), format!("#{number}"))));
        }
        // `accept group` names an invitation by its group.
        let invited = request(&invitation(Some(jane()), Some("Builders"), 0), &[], &nobody);
        assert_eq!(invited.command_words(), Some(("group".to_string(), builders().to_string())));
    }

    // ------------------------------------------------- order and text

    #[test]
    fn five_types_have_an_order() {
        for ty in [Type::Int, Type::Amount, Type::Channel, Type::Duration, Type::Time] {
            assert!(ty.ordered(), "{ty}");
        }
        // Scenario "A type without an order" of "Order of values", on
        // the types alone.
        for ty in [
            Type::String,
            Type::Bool,
            Type::Uuid,
            Type::Any,
            Type::EntityKind,
            Type::SentBy,
            Type::RequestKind,
            Type::ItemType,
            Type::TransactionKind,
            Type::Avatar,
            Type::Object,
            Type::Group,
            Type::Experience,
            Type::System,
            Type::Sender,
            Type::Owner,
            Type::Item,
            Type::Event,
            Type::Request,
            KINDS,
        ] {
            assert!(!ty.ordered(), "{ty}");
        }
    }

    #[test]
    fn of_two_values_of_a_type_with_an_order_one_is_the_smaller() {
        use Ordering::{Equal, Greater, Less};
        // Scenario "Amounts": L$250 is more than L$100, and L$100 is not.
        assert_eq!(order(&Value::Amount(250), &Value::Amount(100)), Some(Greater));
        assert_eq!(order(&Value::Amount(100), &Value::Amount(100)), Some(Equal));
        assert_eq!(order(&Value::Amount(0), &Value::Amount(100)), Some(Less));
        // Scenario "Spans": 90s is shorter than 2m, and 2m is not.
        let (short, long) = (read(Type::Duration, "90s").unwrap(), read(Type::Duration, "2m").unwrap());
        assert_eq!(order(&short, &long), Some(Less));
        assert_eq!(order(&long, &long), Some(Equal));
        assert_eq!(order(&long, &short), Some(Greater));
        // Scenario "Moments": a message stored an hour before it was
        // handed over was sent the earlier.
        let handed = 1_700_000_000;
        assert_eq!(order(&Value::Time(handed - 3600), &Value::Time(handed)), Some(Less));
        assert_eq!(order(&Value::Time(handed), &Value::Time(handed)), Some(Equal));
        // Numbers, below nought too.
        assert_eq!(order(&Value::Int(-3), &Value::Int(2)), Some(Less));
        assert_eq!(order(&Value::Int(7), &Value::Int(7)), Some(Equal));
    }

    #[test]
    fn what_cannot_be_put_in_order_is_not_decided() {
        let numbers = [
            Value::Int(1),
            Value::Amount(1),
            Value::Channel(1),
            Value::Duration(Duration::from_secs(1)),
            Value::Time(1),
        ];
        // An absent side, whichever it is.
        for value in &numbers {
            assert_eq!(order(value, &Value::Absent), None, "{value:?}");
            assert_eq!(order(&Value::Absent, value), None, "{value:?}");
        }
        assert_eq!(order(&Value::Absent, &Value::Absent), None);
        // Two values of different types: no number is cast to another.
        for (place, left) in numbers.iter().enumerate() {
            for (other, right) in numbers.iter().enumerate() {
                assert_eq!(order(left, right).is_some(), place == other, "{left:?} {right:?}");
            }
        }
        // And what has no order: texts, truths, UUIDs, names, records.
        let avatar = Value::avatar(jane(), "Jane Doe", None);
        for value in [
            text("a"),
            Value::Bool(true),
            Value::Uuid(jane()),
            Value::Enum(Type::EntityKind, "avatar"),
            Value::Name("jane doe".into()),
            Value::List(vec![Value::Int(1)]),
            avatar,
        ] {
            assert_eq!(order(&value, &value), None, "{value:?}");
        }
    }

    #[test]
    fn a_text_is_looked_for_in_another_letter_for_letter() {
        let found = |whole: &str, part: &str, place: Place| within(&text(whole), &text(part), place);
        assert_eq!(found("come home now", "home", Place::Inside), Some(true));
        assert_eq!(found("hello", "home", Place::Inside), Some(false));
        assert_eq!(found("!help me", "!help", Place::Start), Some(true));
        assert_eq!(found("please !help", "!help", Place::Start), Some(false));
        assert_eq!(found("where are you?", "?", Place::End), Some(true));
        assert_eq!(found("hello", "?", Place::End), Some(false));
        // The whole text is in itself, at its start and at its end.
        for place in [Place::Inside, Place::Start, Place::End] {
            assert_eq!(found("hello", "hello", place), Some(true), "{place:?}");
            // Letter for letter: no case is folded, no space is dropped.
            assert_eq!(found("help me", "Help", place), Some(false), "{place:?}");
            assert_eq!(found("HELP", "help", place), Some(false), "{place:?}");
            assert_eq!(found("help", " help", place), Some(false), "{place:?}");
            assert_eq!(found("stra\u{df}e", "strasse", place), Some(false), "{place:?}");
            // A part longer than the text is not in it.
            assert_eq!(found("hi", "high", place), Some(false), "{place:?}");
        }
    }

    #[test]
    fn a_text_test_is_not_decided_without_both_texts() {
        for place in [Place::Inside, Place::Start, Place::End] {
            // An absent side.
            assert_eq!(within(&Value::Absent, &text("a"), place), None, "{place:?}");
            assert_eq!(within(&text("a"), &Value::Absent, place), None, "{place:?}");
            assert_eq!(within(&Value::Absent, &Value::Absent, place), None, "{place:?}");
            // The empty text, which every text contains, on the right.
            assert_eq!(within(&text("hello"), &text(""), place), None, "{place:?}");
            assert_eq!(within(&text(""), &text(""), place), None, "{place:?}");
            // An empty text on the left is a text like any other.
            assert_eq!(within(&text(""), &text("a"), place), Some(false), "{place:?}");
            // What is no text is not read as one.
            assert_eq!(within(&Value::Int(12), &text("1"), place), None, "{place:?}");
            assert_eq!(within(&text("12"), &Value::Int(1), place), None, "{place:?}");
            assert_eq!(within(&Value::avatar(jane(), "Jane Doe", None), &text("Jane"), place), None);
        }
    }

    // ------------------------------------------------- an amount, a path

    #[test]
    fn a_parameter_can_be_an_amount() {
        // Scenario "An amount" of "Parameters", on the value alone.
        let ty = Type::variable("amount").expect("a type of a variable");
        let limit = read(ty, "100").unwrap();
        assert_eq!(limit, Value::Amount(100));
        assert_eq!(limit.show(), "100");
        let error = read(ty, "-5").unwrap_err();
        assert!(error.contains("`amount`") && error.contains("`-5`"), "{error}");
    }

    #[test]
    fn a_path_is_walked_over_a_type_as_over_an_event() {
        let on = |ty: Type, at: &str| resolve(ty, &path(at));
        assert_eq!(on(Type::Avatar, ""), Ok(Type::Avatar));
        assert_eq!(on(Type::Avatar, "uuid"), Ok(Type::Uuid));
        assert_eq!(on(Type::Avatar, "name"), Ok(Type::String));
        assert_eq!(on(Type::Avatar, "display_name"), Ok(Type::String));
        // What an avatar does not have, by its name.
        for field in ["online", "state", "person", "kind", "Avatar"] {
            let error = on(Type::Avatar, field).unwrap_err();
            assert!(error.contains(&format!("`{field}`")) && error.contains("`Avatar`"), "{error}");
        }
        let error = on(Type::Avatar, "name.length").unwrap_err();
        assert!(error.contains("`length`") && error.contains("`string`"), "{error}");
        // The same walk as from a field of an event.
        assert_eq!(on(Type::Sender, "person.uuid"), ty("im", "sender.person.uuid"));
        assert_eq!(on(Type::Object, "owner.kind"), ty("im:object", "sender.owner.kind"));
        assert_eq!(on(Type::Object, "owner.colour"), ty("im:object", "sender.owner.colour"));
        assert!(Type::Sender.union() && Type::Owner.union() && !Type::Avatar.union());
    }

    #[test]
    fn an_avatar_is_a_value_with_its_fields() {
        let me = Avatar {
            uuid: jane(),
            name: Some("Russel Bot".into()),
            display_name: None,
        };
        let value = me.value();
        assert_eq!(value.at(&path("uuid")), Value::Uuid(jane()));
        assert_eq!(value.at(&path("name")), text("Russel Bot"));
        assert_eq!(value.at(&path("display_name")), Value::Absent);
        assert_eq!(equal(&value, &Value::avatar(jane(), "", None)), Some(true));
        assert_eq!(key(&value), Some(Key::Uuid(jane())));
        let shown = Avatar {
            display_name: Some("Russ".into()),
            ..me
        };
        assert_eq!(shown.value().at(&path("display_name")), text("Russ"));
    }

    // ------------------------------------------------------------ channels

    #[test]
    fn a_channel_is_written_in_digits_with_a_sign() {
        // Scenario "A channel" of "Scalar types", on the word alone.
        assert_eq!(read(Type::Channel, "-5"), Ok(Value::Channel(-5)));
        assert_eq!(read(Type::Channel, "0"), Ok(Value::Channel(0)));
        assert_eq!(read(Type::Channel, "2147483647"), Ok(Value::Channel(i32::MAX)));
        assert_eq!(read(Type::Channel, "-2147483648"), Ok(Value::Channel(i32::MIN)));
        let error = read(Type::Channel, "public").unwrap_err();
        assert!(error.contains("`public`") && error.contains("`channel`"), "{error}");
        for word in ["2147483648", "-2147483649", "+5", "", "-", "5.0", " 5", "0x10", "--5"] {
            assert!(read(Type::Channel, word).is_err(), "{word}");
        }
        assert_eq!(
            (Value::Channel(-5).show(), Key::Channel(-5).show()),
            ("-5".to_string(), "-5".to_string())
        );
        assert_eq!(key(&Value::Channel(7)), Some(Key::Channel(7)));
        assert_eq!(read_key(Type::Channel, "7"), Ok(Key::Channel(7)));
        assert_eq!(Type::Channel.to_string(), "channel");
        assert_eq!(article(Type::Channel), "a");
        // It is compared and has an order, and is no type of a variable.
        assert!(Type::Channel.comparable() && Type::Channel.ordered());
        assert!(Type::variable("channel").is_err());
    }

    #[test]
    fn two_channels_are_compared_as_numbers_and_a_channel_with_nothing_else() {
        use Ordering::{Equal, Greater, Less};
        // Scenario "Channels" of "Order of values", on the values alone.
        assert_eq!(order(&Value::Channel(5), &Value::Channel(0)), Some(Greater));
        assert_eq!(order(&Value::Channel(0), &Value::Channel(0)), Some(Equal));
        assert_eq!(order(&Value::Channel(-5), &Value::Channel(0)), Some(Less));
        assert_eq!(equal(&Value::Channel(5), &Value::Channel(5)), Some(true));
        assert_eq!(equal(&Value::Channel(5), &Value::Channel(-5)), Some(false));
        // No number is cast to another: a channel is no `int`.
        assert_eq!(order(&Value::Channel(5), &Value::Int(0)), None);
        assert_eq!(order(&Value::Int(0), &Value::Channel(5)), None);
        assert_eq!(equal(&Value::Channel(5), &Value::Int(5)), Some(false));
        assert!(!Type::Channel.fits(Type::Int) && !Type::Int.fits(Type::Channel));
        assert_eq!(order(&Value::Channel(5), &Value::Absent), None);
        assert_eq!(equal(&Value::Channel(5), &Value::Absent), None);
    }

    // --------------------------------------------------------------- floats

    #[test]
    fn a_float_is_written_in_digits_with_a_sign_and_a_fraction() {
        // Scenario "A float" of "Scalar types", on the word alone.
        for (word, number) in [("25", 25.0), ("-0.5", -0.5), ("100.5", 100.5)] {
            assert_eq!(read(Type::Float, word), Ok(Value::Float(number)), "{word}");
            assert_eq!(Value::Float(number).show(), word);
        }
        let forty = "1".repeat(40);
        for word in [
            "1e3",
            ".5",
            "5.",
            "+1",
            "inf",
            "nan",
            "",
            forty.as_str(),
            "-",
            "-.5",
            "1.2.3",
            " 5",
            "0x10",
            "--5",
            "NaN",
        ] {
            let error = read(Type::Float, word).unwrap_err();
            assert!(error.contains(&format!("`{word}`")) && error.contains("`float`"), "{word}: {error}");
        }
        assert_eq!(Type::Float.to_string(), "float");
        assert_eq!(article(Type::Float), "a");
        assert_eq!(Type::variable("float"), Ok(Type::Float));
        assert_eq!(read_key(Type::Float, "25"), Ok(Key::Float(25.0f32.to_bits())));
        assert_eq!(Key::Float(100.5f32.to_bits()).show(), "100.5");
    }

    #[test]
    fn two_floats_are_compared_exactly_as_numbers() {
        use Ordering::{Equal, Greater, Less};
        // Scenario "Floats" of "Order of values", on the values alone.
        let (low, high) = (Value::Float(25.0), Value::Float(250.5));
        assert_eq!(equal(&low, &Value::Float(25.0)), Some(true));
        assert_eq!(equal(&low, &Value::Float(25.004)), Some(false));
        assert_eq!(order(&high, &low), Some(Greater));
        assert_eq!(order(&low, &high), Some(Less));
        assert_eq!(order(&low, &Value::Float(25.0)), Some(Equal));
        // Each of the four comparisons, as a test reads the order.
        let ordering = order(&high, &low);
        assert!(ordering.is_some_and(Ordering::is_gt) && ordering.is_some_and(Ordering::is_ge));
        assert!(!ordering.is_some_and(Ordering::is_lt) && !ordering.is_some_and(Ordering::is_le));
        // A number that is no number equals nothing and has no place in
        // the order: `!=` holds for it, and nothing else does.
        let nan = Value::Float(f32::NAN);
        assert_eq!(equal(&nan, &nan), Some(false));
        assert_eq!(equal(&nan, &low), Some(false));
        assert_eq!(order(&nan, &low), None);
        assert_eq!(order(&low, &nan), None);
        // No number is cast to another: a float is no `int`.
        assert_eq!(order(&low, &Value::Int(25)), None);
        assert_eq!(equal(&low, &Value::Int(25)), Some(false));
        assert!(!Type::Float.fits(Type::Int) && !Type::Int.fits(Type::Float));
        assert_eq!(equal(&low, &Value::Absent), None);
        assert!(Type::Float.comparable() && Type::Float.ordered());
    }

    #[test]
    fn zero_and_minus_zero_are_one_key() {
        assert_eq!(key(&Value::Float(0.0)), key(&Value::Float(-0.0)));
        assert_eq!(key(&Value::Float(0.0)).map(|key| key.show()), Some("0".to_string()));
        assert_eq!(key(&Value::Float(-0.5)), Some(Key::Float((-0.5f32).to_bits())));
        assert_ne!(key(&Value::Float(25.0)), key(&Value::Float(25.004)));
    }

    // ---------------------------------------------------------- local chat

    fn avatar(id: Uuid, name: &str) -> Source {
        Source::Avatar {
            id,
            name: name.to_string(),
        }
    }

    fn box_of(owner: Uuid) -> Source {
        Source::Object {
            id: Some(object_id()),
            name: "Ticker".to_string(),
            owner,
            // Chat never says that a group owns an object.
            group_owned: false,
        }
    }

    #[test]
    fn a_line_of_every_kind_has_its_event() {
        for kind in ChatKind::ALL {
            let event = chat_of(kind.name(), avatar(jane(), "Jane Doe"), "hello").expect("an event");
            let name = format!("chat:{}", kind.name());
            assert_eq!(event.name(), name);
            assert_eq!(event.time(), 1_700_000_000);
            assert_eq!(at(&event, "type"), text(&name));
            assert_eq!(at(&event, "time"), Value::Time(1_700_000_000));
            assert_eq!(at(&event, "text"), text("hello"));
            assert!(matches!(&event, Event::Chat(chat) if chat.kind == kind && chat.text == "hello"));
            // Each is in the table with the two fields, the sender not
            // narrowed, and under the family.
            assert!(super::event(&name).is_some(), "{name}");
            assert!(covers("chat", &name), "{name}");
            assert_eq!(ty(&name, "sender"), Ok(Type::Sender), "{name}");
            assert_eq!(ty(&name, "text"), Ok(Type::String), "{name}");
            assert_eq!(ty(&name, ""), Ok(Type::Event), "{name}");
            assert!(ty(&name, "own").unwrap_err().contains("`own`"), "{name}");
            assert!(ty(&name, "channel").is_err() && ty(&name, "offline").is_err(), "{name}");
        }
        assert_eq!(
            ChatKind::ALL.map(ChatKind::name),
            ["whisper", "say", "shout", "debug", "region", "owner", "direct"]
        );
        assert_eq!(ty("chat", "sender.person.uuid"), Ok(Type::Uuid));
        assert_eq!(ty("chat", "text"), Ok(Type::String));
        assert!(covers("chat", "chat:say") && covers("chat:say", "chat:say"));
        assert!(!covers("chat:say", "chat:shout") && !covers("chat", "sent:chat") && !covers("chat", "chatter:x"));
        let listed = event_names();
        assert!(listed.contains("`chat`") && listed.contains("`chat:direct`"), "{listed}");
    }

    #[test]
    fn a_line_of_a_kind_the_bot_does_not_know_has_no_event() {
        // Scenario "A chat type the bot does not know" of "Chat that
        // fires no event", as far as the event goes.
        for kind in ["type-42", "type-3", "im", "object", "im_out", "Say", ""] {
            assert_eq!(chat_of(kind, avatar(jane(), "Jane Doe"), "hello"), None, "{kind}");
        }
    }

    #[test]
    fn a_line_of_chat_says_who_said_it() {
        // An avatar, with the name the line gives.
        let event = jane_says("hello");
        assert_eq!(event.name(), "chat:say");
        assert_eq!(at(&event, "sender.kind"), Value::Enum(Type::EntityKind, "avatar"));
        assert_eq!(at(&event, "sender.name"), text("Jane Doe"));
        assert_eq!(at(&event, "sender.uuid"), Value::Uuid(jane()));
        assert_eq!(at(&event, "sender.person.uuid"), Value::Uuid(jane()));
        // Scenario "Display name not known yet" of "Who said a line of
        // chat": the event does not wait for it.
        assert_eq!(at(&event, "sender.display_name"), Value::Absent);
        let known = |id: Uuid| {
            (id == jane()).then(|| Names {
                legacy: "Jane Doe".to_string(),
                display: "Janey".to_string(),
            })
        };
        let message = message(avatar(jane(), "Jane Doe"), "hello");
        let message = Message {
            kind: "say".to_string(),
            ..message
        };
        let event = chat(&message, &known, 0).unwrap();
        assert_eq!(at(&event, "sender.display_name"), text("Janey"));
        // Scenario "An object of an avatar": the object's name, and the
        // avatar that owns it as its person.
        let event = chat_of("say", box_of(jane()), "tick").unwrap();
        assert_eq!(at(&event, "sender.kind"), Value::Enum(Type::EntityKind, "object"));
        assert_eq!(at(&event, "sender.name"), text("Ticker"));
        assert_eq!(at(&event, "sender.uuid"), Value::Uuid(object_id()));
        assert_eq!(at(&event, "sender.person.uuid"), Value::Uuid(jane()));
        assert_eq!(at(&event, "sender.owner.kind"), Value::Enum(Type::EntityKind, "avatar"));
        // No owner is said.
        let event = chat_of("say", box_of(Uuid::nil()), "tick").unwrap();
        assert_eq!(at(&event, "sender.owner"), Value::Absent);
        assert_eq!(at(&event, "sender.person"), Value::Absent);
        // Anything else is the grid's.
        let system = Source::System {
            name: "Second Life".to_string(),
        };
        let event = chat_of("say", system, "notice").unwrap();
        assert_eq!(at(&event, "sender.kind"), Value::Enum(Type::EntityKind, "system"));
        assert_eq!(at(&event, "sender.name"), text("Second Life"));
        assert_eq!(at(&event, "sender.person"), Value::Absent);
    }

    #[test]
    fn a_groups_object_is_read_as_an_avatars_in_chat() {
        // Scenario "An object of a group" of "Who said a line of chat":
        // the group's UUID stands where an avatar's would, and is none.
        let builders = Uuid::from_bytes([0xB1; 16]);
        let event = chat_of("say", box_of(builders), "tick").unwrap();
        assert_eq!(at(&event, "sender.owner.uuid"), Value::Uuid(builders));
        assert_eq!(at(&event, "sender.owner.kind"), Value::Enum(Type::EntityKind, "avatar"));
        let person = at(&event, "sender.person");
        assert_eq!(equal(&person, &Value::avatar(jane(), "Jane Doe", None)), Some(false));
        assert_eq!(equal(&person, &Value::group(builders, "Builders")), Some(false));
        // An instant message of the same object says that a group owns it.
        let event = objects(Some(object_id()), builders, true);
        assert_eq!(at(&event, "sender.owner.kind"), Value::Enum(Type::EntityKind, "group"));
    }

    #[test]
    fn a_script_that_speaks_to_its_owner_is_an_object() {
        // Scenario "A script speaks to its owner" of "Chat events", as
        // far as the event goes. The kind is the simulator's word: the
        // sender is not narrowed to an object.
        let event = chat_of("owner", box_of(jane()), "ready").unwrap();
        assert_eq!(event.name(), "chat:owner");
        assert_eq!(at(&event, "sender.kind"), Value::Enum(Type::EntityKind, "object"));
        assert_eq!(ty("chat:owner", "sender"), Ok(Type::Sender));
        let event = chat_of("owner", avatar(jane(), "Jane Doe"), "ready").unwrap();
        assert_eq!(at(&event, "sender.kind"), Value::Enum(Type::EntityKind, "avatar"));
    }

    // ----------------------------------------------------------- sent chat

    #[test]
    fn a_sent_line_says_where_it_went_and_by_whom() {
        let event = said_on(0, "hello there", commands::Origin::Operator);
        assert_eq!(event.name(), "sent:chat");
        assert_eq!(event.time(), 1_700_000_000);
        assert_eq!(at(&event, "type"), text("sent:chat"));
        assert_eq!(at(&event, "text"), text("hello there"));
        assert_eq!(at(&event, "channel"), Value::Channel(0));
        assert_eq!(at(&event, "auto"), Value::Bool(false));
        assert_eq!(at(&event, "by"), Value::Enum(Type::SentBy, "operator"));
        let event = said_on(5, "open", commands::Origin::Handler(crate::handler::Standing::Held));
        assert_eq!(at(&event, "channel"), Value::Channel(5));
        assert_eq!(at(&event, "by"), Value::Enum(Type::SentBy, "handler"));
        // The page's and the exempt command are the operator's.
        for origin in [commands::Origin::Page, commands::Origin::Exempt] {
            assert_eq!(at(&said_on(0, "x", origin), "by"), Value::Enum(Type::SentBy, "operator"));
        }
        // The row of the table.
        assert_eq!(ty("sent:chat", "text"), Ok(Type::String));
        assert_eq!(ty("sent:chat", "channel"), Ok(Type::Channel));
        assert_eq!(ty("sent:chat", "auto"), Ok(Type::Bool));
        assert_eq!(ty("sent:chat", "by"), Ok(Type::SentBy));
        assert_eq!(ty("sent:chat", "type"), Ok(Type::String));
        assert_eq!(ty("sent:chat", "time"), Ok(Type::Time));
        // It carries no `to`, and no volume.
        assert!(ty("sent:chat", "to").unwrap_err().contains("`to`"));
        assert!(ty("sent:chat", "volume").is_err());
        assert!(covers("sent", "sent:chat") && !covers("sent:im", "sent:chat"));
    }

    #[test]
    fn the_family_sent_has_the_fields_of_all_and_each_event_its_own() {
        // Scenario "A field of the other sent event" of "Sent chat
        // events", on the records: what one of them carries is absent
        // on the other.
        let said = said_on(0, "hello", commands::Origin::Operator);
        assert_eq!(at(&said, "to"), Value::Absent);
        assert_eq!(at(&said, "to.uuid"), Value::Absent);
        assert_eq!(at(&said, "channel"), Value::Channel(0));
        let sent = sent_to_jane("hello", false, SentBy::Operator);
        assert_eq!(at(&sent, "to.uuid"), Value::Uuid(jane()));
        assert_eq!(at(&sent, "to.name"), text("Jane Doe"));
        assert_eq!(at(&sent, "channel"), Value::Absent);
        // A handler for the family reads both, by their types: `to` is
        // an avatar or a group there.
        assert_eq!(ty("sent", "to"), Ok(Type::Owner));
        assert_eq!(ty("sent", "to.uuid"), Ok(Type::Uuid));
        assert_eq!(ty("sent", "channel"), Ok(Type::Channel));
        for field in ["type", "time", "text", "auto", "by"] {
            assert_eq!(ty("sent", field), ty("sent:im", field), "{field}");
            assert_eq!(ty("sent", field), ty("sent:chat", field), "{field}");
            assert_eq!(ty("sent", field), ty("sent:group", field), "{field}");
        }
        // One for `sent:im` reads `$ev.to` as it did, and no channel.
        assert_eq!(ty("sent:im", "to"), Ok(Type::Avatar));
        assert_eq!(ty("sent:im", "to.display_name"), Ok(Type::String));
        assert!(ty("sent:im", "channel").unwrap_err().contains("`channel`"));
    }

    // ---------------------------------------------------- group messages

    use crate::grouplog::{self, GroupMessage};

    /// 09:00 and 10:00 of one day, in seconds since 1970.
    const NINE: u64 = 1_796_115_600;
    const TEN: u64 = NINE + 3600;

    #[test]
    fn a_line_of_group_chat_names_its_group_and_who_said_it() {
        // Scenario "Someone speaks in a group" of "Group chat events",
        // as the record of the event reads.
        let event = jane_in_builders("anyone around?");
        assert_eq!(event.name(), "group:chat");
        assert_eq!(event.time(), 1_700_000_000);
        assert_eq!(at(&event, "type"), text("group:chat"));
        assert_eq!(at(&event, "group.name"), text("Builders"));
        assert_eq!(at(&event, "group.uuid"), Value::Uuid(grouplog::testing::builders()));
        assert_eq!(at(&event, "sender.name"), text("Jane Doe"));
        assert_eq!(at(&event, "sender.uuid"), Value::Uuid(jane()));
        assert_eq!(at(&event, "text"), text("anyone around?"));
        // What only a notice has is absent on a line.
        for field in ["subject", "attachment", "offline", "sent_at"] {
            assert_eq!(at(&event, field), Value::Absent, "{field}");
        }
        // A line that names nobody has no sender.
        let nameless = GroupMessage {
            avatar: None,
            avatar_name: String::new(),
            ..line_in_builders("hello")
        };
        let event = group_of(&nameless);
        assert_eq!(at(&event, "sender"), Value::Absent);
        assert_eq!(at(&event, "sender.name"), Value::Absent);
        assert_eq!(at(&event, "group.name"), text("Builders"));
    }

    #[test]
    fn a_speaker_the_bot_never_looked_up_has_no_display_name() {
        // Scenario "Display name not known yet" of "Group chat events".
        let event = jane_in_builders("hello");
        assert_eq!(at(&event, "sender.name"), text("Jane Doe"));
        assert_eq!(at(&event, "sender.display_name"), Value::Absent);
        // One the bot has looked up carries the name it knows.
        let known = |id: Uuid| {
            (id == jane()).then(|| Names {
                legacy: "Jane Doe".to_string(),
                display: "JD".to_string(),
            })
        };
        let event = group(&line_in_builders("hello"), &known, 1_700_000_000).unwrap();
        assert_eq!(at(&event, "sender.display_name"), text("JD"));
    }

    #[test]
    fn a_notice_has_its_subject_and_its_text() {
        // Scenario "Notice" of "Group notice events".
        let event = group_of(&notice_to_builders("Meeting", "Tonight at eight"));
        assert_eq!(event.name(), "group:notice");
        assert_eq!(at(&event, "type"), text("group:notice"));
        assert_eq!(at(&event, "subject"), text("Meeting"));
        assert_eq!(at(&event, "text"), text("Tonight at eight"));
        assert_eq!(at(&event, "offline"), Value::Bool(false));
        assert_eq!(at(&event, "attachment"), Value::Absent);
        assert_eq!(at(&event, "sent_at"), Value::Absent);
        assert_eq!(at(&event, "group.name"), text("Builders"));
        assert_eq!(at(&event, "sender.name"), text("Jane Doe"));
    }

    #[test]
    fn a_notice_names_what_is_attached_to_it() {
        // Scenario "Notice with an attachment".
        let notice = GroupMessage {
            attachment: "Agenda".to_string(),
            ..notice_to_builders("Meeting", "Tonight at eight")
        };
        assert_eq!(at(&group_of(&notice), "attachment"), text("Agenda"));
    }

    #[test]
    fn an_empty_subject_and_an_empty_attachment_are_absent() {
        // Scenario "Notice without a subject", as far as the event goes:
        // no test on an absent value holds.
        let event = group_of(&notice_to_builders("", "Tonight at eight"));
        assert_eq!(at(&event, "subject"), Value::Absent);
        assert_eq!(at(&event, "attachment"), Value::Absent);
        assert_eq!(within(&at(&event, "subject"), &text("meeting"), Place::Inside), None);
        let Event::Group(heard) = event else {
            panic!("a group event");
        };
        assert_eq!((heard.subject, heard.attachment), (None, None));
    }

    #[test]
    fn a_stored_notice_says_when_it_was_sent() {
        // Scenario "Stored notice": sent at 09:00, fetched at 10:00.
        let stored = GroupMessage {
            time: NINE,
            offline: true,
            ..notice_to_builders("Meeting", "Tonight at eight")
        };
        let event = group(&stored, &nobody, TEN).unwrap();
        assert_eq!(at(&event, "offline"), Value::Bool(true));
        assert_eq!(at(&event, "sent_at"), Value::Time(NINE));
        assert_eq!(at(&event, "time"), Value::Time(TEN));
        assert_eq!(event.time(), TEN);
    }

    #[test]
    fn a_notice_that_does_not_name_its_sender_has_none() {
        // Scenario "Sender not named".
        let notice = GroupMessage {
            avatar: None,
            ..notice_to_builders("Meeting", "Tonight at eight")
        };
        let event = group_of(&notice);
        assert_eq!(at(&event, "sender"), Value::Absent);
        assert_eq!(at(&event, "group.uuid"), Value::Uuid(grouplog::testing::builders()));
        // A group the bot does not list has no name, and still a UUID.
        let unlisted = GroupMessage {
            group_name: String::new(),
            ..notice
        };
        let event = group_of(&unlisted);
        assert_eq!(at(&event, "group.name"), Value::Absent);
        assert_eq!(at(&event, "group.uuid"), Value::Uuid(grouplog::testing::builders()));
    }

    #[test]
    fn a_line_the_bot_said_is_no_group_event() {
        let said = GroupMessage {
            kind: grouplog::Kind::ChatOut,
            ..line_in_builders("hi")
        };
        assert_eq!(group(&said, &nobody, 1_700_000_000), None);
    }

    #[test]
    fn the_group_events_have_their_fields_with_their_types() {
        assert!(covers("group", "group:notice") && covers("group", "group:chat"));
        assert!(!covers("group:chat", "group:notice") && !covers("group", "groups:x"));
        assert!(!covers("group", "sent:group") && !covers("group", "request:group"));
        for name in ["group", "group:chat", "group:notice"] {
            assert_eq!(ty(name, ""), Ok(Type::Event), "{name}");
            assert_eq!(ty(name, "type"), Ok(Type::String), "{name}");
            assert_eq!(ty(name, "time"), Ok(Type::Time), "{name}");
            assert_eq!(ty(name, "group"), Ok(Type::Group), "{name}");
            assert_eq!(ty(name, "group.name"), Ok(Type::String), "{name}");
            assert_eq!(ty(name, "sender"), Ok(Type::Avatar), "{name}");
            assert_eq!(ty(name, "sender.display_name"), Ok(Type::String), "{name}");
            assert_eq!(ty(name, "text"), Ok(Type::String), "{name}");
        }
        // What a notice has, the family has as well.
        for name in ["group", "group:notice"] {
            assert_eq!(ty(name, "subject"), Ok(Type::String), "{name}");
            assert_eq!(ty(name, "attachment"), Ok(Type::String), "{name}");
            assert_eq!(ty(name, "offline"), Ok(Type::Bool), "{name}");
            assert_eq!(ty(name, "sent_at"), Ok(Type::Time), "{name}");
        }
        // A line of chat has none of it.
        for field in ["subject", "attachment", "offline", "sent_at"] {
            let reason = ty("group:chat", field).unwrap_err();
            assert!(reason.contains(&format!("`{field}`")), "{reason}");
        }
        let listed = event_names();
        for name in ["`group`", "`group:chat`", "`group:notice`", "`sent:group`"] {
            assert!(listed.contains(name), "{listed}");
        }
    }

    // ------------------------------------------------- sent group chat

    #[test]
    fn a_line_said_in_a_group_says_where_it_went_and_by_whom() {
        let event = said_in_builders("see you at eight", commands::Origin::Operator);
        assert_eq!(event.name(), "sent:group");
        assert_eq!(event.time(), 1_700_000_000);
        assert_eq!(at(&event, "type"), text("sent:group"));
        assert_eq!(at(&event, "to.name"), text("Builders"));
        assert_eq!(at(&event, "to.uuid"), Value::Uuid(grouplog::testing::builders()));
        assert_eq!(at(&event, "text"), text("see you at eight"));
        assert_eq!(at(&event, "auto"), Value::Bool(false));
        assert_eq!(at(&event, "by"), Value::Enum(Type::SentBy, "operator"));
        assert_eq!(at(&event, "channel"), Value::Absent);
        let held = commands::Origin::Handler(crate::handler::Standing::Held);
        assert_eq!(at(&said_in_builders("hi", held), "by"), Value::Enum(Type::SentBy, "handler"));
        // The page's and the exempt command are the operator's.
        for origin in [commands::Origin::Page, commands::Origin::Exempt] {
            assert_eq!(at(&said_in_builders("x", origin), "by"), Value::Enum(Type::SentBy, "operator"));
        }
        // The row of the table.
        assert_eq!(ty("sent:group", "to"), Ok(Type::Group));
        assert_eq!(ty("sent:group", "to.name"), Ok(Type::String));
        assert_eq!(ty("sent:group", "text"), Ok(Type::String));
        assert_eq!(ty("sent:group", "auto"), Ok(Type::Bool));
        assert_eq!(ty("sent:group", "by"), Ok(Type::SentBy));
        assert!(ty("sent:group", "channel").unwrap_err().contains("`channel`"));
        // Narrowed from the union, as a sender is: its steps can be
        // taken, and what only an avatar has reads as absent.
        assert_eq!(ty("sent:group", "to.kind"), Ok(Type::EntityKind));
        assert_eq!(at(&event, "to.display_name"), Value::Absent);
        assert!(covers("sent", "sent:group") && !covers("sent:im", "sent:group"));
    }

    #[test]
    fn to_of_a_sent_event_says_which_of_the_two_it_is() {
        // Scenario "Which of the two" of "Whom a sent event went to", as
        // the records read.
        let group = Value::Enum(Type::EntityKind, "group");
        let in_group = said_in_builders("hi", commands::Origin::Operator);
        let to_jane = sent_to_jane("hi", false, SentBy::Operator);
        let said = said_on(0, "hi", commands::Origin::Operator);
        assert_eq!(ty("sent", "to.kind"), Ok(Type::EntityKind));
        assert_eq!(at(&in_group, "to.kind"), group);
        assert_eq!(equal(&at(&in_group, "to.kind"), &group), Some(true));
        assert_eq!(at(&to_jane, "to.kind"), Value::Enum(Type::EntityKind, "avatar"));
        assert_eq!(equal(&at(&to_jane, "to.kind"), &group), Some(false));
        // A line of local chat went to nobody: no test on it holds.
        assert_eq!(at(&said, "to.kind"), Value::Absent);
        assert_eq!(equal(&at(&said, "to.kind"), &group), None);
    }

    #[test]
    fn a_members_name_narrows_to_of_a_sent_event() {
        // Scenario "Narrowed to the avatar" of "Whom a sent event went
        // to".
        assert_eq!(ty("sent", "to.Avatar"), Ok(Type::Avatar));
        assert_eq!(ty("sent", "to.Avatar.uuid"), Ok(Type::Uuid));
        assert_eq!(ty("sent", "to.Group"), Ok(Type::Group));
        assert_eq!(ty("sent", "to.display_name"), Ok(Type::String));
        assert!(ty("sent", "to.Object").unwrap_err().contains("`Object`"));
        let in_group = said_in_builders("hi", commands::Origin::Operator);
        let to_jane = sent_to_jane("hi", false, SentBy::Operator);
        assert_eq!(at(&to_jane, "to.Avatar.uuid"), Value::Uuid(jane()));
        assert_eq!(at(&in_group, "to.Avatar.uuid"), Value::Absent);
        assert_eq!(at(&in_group, "to.Group.uuid"), Value::Uuid(grouplog::testing::builders()));
        assert_eq!(at(&to_jane, "to.Group.uuid"), Value::Absent);
        // A field only an avatar has is absent on a group.
        assert_eq!(at(&in_group, "to.display_name"), Value::Absent);
        // The union fits neither an avatar nor a group by itself.
        assert!(!Type::Owner.fits(Type::Avatar) && !Type::Owner.fits(Type::Group));
        assert!(Type::Avatar.fits(Type::Owner) && Type::Group.fits(Type::Owner));
    }

    // ---------------------------------------------------------- money

    const MONEY_EVENTS: [&str; 6] = [
        "money",
        "money:received",
        "money:spent",
        "money:paid",
        "money:failed",
        "money:unconfirmed",
    ];

    #[test]
    fn the_names_of_transaction_kind_are_the_kinds_of_the_log() {
        let names = Type::TransactionKind.names().expect("an enum");
        let kinds: Vec<&str> = txlog::Kind::ALL.iter().map(|kind| kind.name()).collect();
        assert_eq!(names, kinds);
        assert_eq!(names, ["paid", "unconfirmed", "failed", "received", "spent"]);
        for name in names {
            assert_eq!(read(Type::TransactionKind, name), Ok(Value::Enum(Type::TransactionKind, name)));
        }
        let error = read(Type::TransactionKind, "refunded").unwrap_err();
        assert!(error.contains("`refunded`") && error.contains("`TransactionKind`"), "{error}");
        assert!(read(Type::TransactionKind, "Paid").is_err());
        assert_eq!(Type::TransactionKind.name(), "TransactionKind");
        assert!(Type::TransactionKind.comparable() && !Type::TransactionKind.ordered());
        assert_eq!(Type::variable("TransactionKind"), Ok(Type::TransactionKind));
    }

    #[test]
    fn a_kind_of_transaction_is_compared_by_its_name() {
        // Scenario "A kind of transaction" of "Enum types", as the record
        // reads.
        let received = read(Type::TransactionKind, "received").unwrap();
        let paid = money_of(&paid_by_jane(50));
        assert_eq!(ty("money", "kind"), Ok(Type::TransactionKind));
        assert_eq!(equal(&at(&paid, "kind"), &received), Some(true));
        let failed = money_of(&paid_to_jane(txlog::Kind::Failed, 25));
        assert_eq!(equal(&at(&failed, "kind"), &received), Some(false));
        assert_eq!(order(&at(&paid, "kind"), &received), None);
    }

    #[test]
    fn the_money_events_are_in_the_table() {
        let listed = event_names();
        for name in MONEY_EVENTS {
            assert!(listed.contains(&format!("`{name}`")), "{name}: {listed}");
            assert_eq!(event(name).map(|event| event.ty), Some(Type::Event), "{name}");
        }
        for fired in &MONEY_EVENTS[1..] {
            assert!(covers("money", fired), "{fired}");
        }
        assert!(covers("money", "money:paid") && !covers("money:paid", "money:spent"));
        assert!(!covers("money", "request:money"));
    }

    #[test]
    fn every_money_event_has_the_same_fields_with_their_types() {
        for name in MONEY_EVENTS {
            for (at, wanted) in [
                ("type", Type::String),
                ("time", Type::Time),
                ("kind", Type::TransactionKind),
                ("amount", Type::Amount),
                ("balance", Type::Int),
                ("party", Type::Owner),
                ("party.kind", Type::EntityKind),
                ("party.Avatar", Type::Avatar),
                ("party.Avatar.uuid", Type::Uuid),
                ("party.Group.name", Type::String),
                ("party.display_name", Type::String),
                ("object", Type::Object),
                ("object.name", Type::String),
                ("object.owner", Type::Owner),
                ("text", Type::String),
                ("code", Type::Int),
                ("by", Type::SentBy),
            ] {
                assert_eq!(ty(name, at), Ok(wanted), "{name} {at}");
            }
            let error = ty(name, "counted").unwrap_err();
            assert!(error.contains("`counted`"), "{name}: {error}");
            assert!(ty(name, "party.Object").is_err(), "{name}");
        }
    }

    #[test]
    fn a_payment_of_the_bot_says_whose_it_was() {
        // "Whose payment a money event is": `by` on a payment of the bot,
        // absent on money that came in.
        let paid = money_by(&paid_to_jane(txlog::Kind::Paid, 25), SentBy::Handler);
        assert_eq!(at(&paid, "by"), Value::Enum(Type::SentBy, "handler"));
        let handler = read(Type::SentBy, "handler").unwrap();
        let operator = read(Type::SentBy, "operator").unwrap();
        assert_eq!(equal(&at(&paid, "by"), &handler), Some(true));
        assert_eq!(equal(&at(&paid, "by"), &operator), Some(false));
        let failed = money_by(&paid_to_jane(txlog::Kind::Failed, 25), SentBy::Operator);
        assert_eq!(at(&failed, "by"), Value::Enum(Type::SentBy, "operator"));
        let received = money_of(&paid_by_jane(50));
        assert_eq!(at(&received, "by"), Value::Absent);
        // An absent `by` is equal to no value.
        assert_ne!(equal(&at(&received, "by"), &handler), Some(true));
        let Event::Money(money) = &paid else {
            panic!("a money event: {paid:?}")
        };
        assert_eq!(money.by, Some(SentBy::Handler));
    }

    #[test]
    fn a_money_event_is_named_by_the_kind_of_its_record() {
        for kind in txlog::Kind::ALL {
            let event = money_of(&paid_to_jane(kind, 25));
            assert_eq!(event.name(), format!("money:{}", kind.name()));
            assert!(covers("money", event.name()));
            assert_eq!(at(&event, "type"), text(event.name()));
            assert_eq!(at(&event, "kind"), Value::Enum(Type::TransactionKind, kind.name()));
            // The kind is the last word of the name.
            assert!(event.name().ends_with(kind.name()));
        }
    }

    #[test]
    fn a_payment_carries_its_sum_its_balance_its_text_and_its_code() {
        // Scenario "Payment with a description" of "What a money event
        // carries".
        let record = Transaction {
            text: "Jane Doe paid you L$5: for the hat".to_string(),
            ..paid_by_jane(5)
        };
        let event = money_of(&record);
        assert_eq!(event.name(), "money:received");
        assert_eq!(event.time(), record.time);
        assert_eq!(at(&event, "time"), Value::Time(record.time));
        assert_eq!(at(&event, "kind"), Value::Enum(Type::TransactionKind, "received"));
        assert_eq!(at(&event, "amount"), Value::Amount(5));
        assert_eq!(at(&event, "balance"), Value::Int(1005));
        assert_eq!(at(&event, "text"), text("Jane Doe paid you L$5: for the hat"));
        assert_eq!(at(&event, "code"), Value::Int(5001));
        let Event::Money(money) = &event else {
            panic!("a money event: {event:?}")
        };
        assert_eq!(money.kind, txlog::Kind::Received);
        assert_eq!((money.amount, money.balance, money.code), (5, Some(1005), 5001));
    }

    #[test]
    fn an_unconfirmed_payment_has_no_balance_and_a_fee_its_number() {
        // The records of "No balance" and "A group's fee by its number".
        let unconfirmed = money_of(&paid_to_jane(txlog::Kind::Unconfirmed, 25));
        assert_eq!(at(&unconfirmed, "balance"), Value::Absent);
        assert_eq!(order(&at(&unconfirmed, "balance"), &Value::Int(100)), None);
        let fee = money_of(&fee_to_builders(txlog::Kind::Paid));
        assert_eq!(fee.name(), "money:paid");
        assert_eq!(at(&fee, "code"), Value::Int(1004));
        assert_eq!(at(&money_of(&paid_to_jane(txlog::Kind::Paid, 25)), "code"), Value::Int(5001));
    }

    #[test]
    fn the_party_of_a_payment_is_an_avatar_or_a_group() {
        // Scenario "An avatar that paid" of "The other party of a
        // transaction".
        let avatar = Value::Enum(Type::EntityKind, "avatar");
        let paid = money_of(&paid_by_jane(50));
        assert_eq!(at(&paid, "party.kind"), avatar);
        assert_eq!(at(&paid, "party.uuid"), Value::Uuid(jane()));
        assert_eq!(at(&paid, "party.Avatar.uuid"), Value::Uuid(jane()));
        assert_eq!(at(&paid, "party.Group"), Value::Absent);
        // Scenario "A group".
        let fee = money_of(&fee_to_builders(txlog::Kind::Paid));
        assert_eq!(at(&fee, "party.kind"), Value::Enum(Type::EntityKind, "group"));
        assert_eq!(at(&fee, "party.uuid"), Value::Uuid(grouplog::testing::builders()));
        assert_eq!(at(&fee, "party.Avatar"), Value::Absent);
        assert_eq!(at(&fee, "party.Avatar.uuid"), Value::Absent);
        let Event::Money(Money { party, .. }) = &fee else {
            panic!("a money event")
        };
        assert!(matches!(party, Some(Owner::Group(group)) if group.uuid == grouplog::testing::builders()));
    }

    #[test]
    fn a_payout_from_an_object_names_its_owner_and_no_object() {
        // Scenario "A payout from an object".
        let payout = Transaction {
            code: 5009,
            text: "Tip Jar paid you L$10".to_string(),
            ..paid_by_jane(10)
        };
        let event = money_of(&payout);
        assert_eq!(at(&event, "party.uuid"), Value::Uuid(jane()));
        assert_eq!(at(&event, "object"), Value::Absent);
        // Only a payment of the bot has an object, whatever the record
        // holds.
        let named = Transaction {
            object_name: "Tip Jar".to_string(),
            object: Some(vendor()),
            ..payout
        };
        assert_eq!(at(&money_of(&named), "object"), Value::Absent);
    }

    #[test]
    fn a_record_that_names_nobody_has_no_party() {
        let nobody = Transaction {
            party: None,
            text: "You paid L$10 for an upload".to_string(),
            kind: txlog::Kind::Spent,
            ..paid_by_jane(10)
        };
        let event = money_of(&nobody);
        assert_eq!(event.name(), "money:spent");
        assert_eq!(at(&event, "party"), Value::Absent);
        assert_eq!(at(&event, "party.kind"), Value::Absent);
        assert_eq!(at(&event, "object"), Value::Absent);
        assert_eq!(at(&event, "amount"), Value::Amount(10));
    }

    #[test]
    fn the_names_of_the_party_are_those_the_bot_knows_as_it_fires() {
        // Scenario "Name not known yet" of "Names of the other party".
        let paid = money_of(&paid_by_jane(50));
        assert_eq!(at(&paid, "party.name"), Value::Absent);
        assert_eq!(at(&paid, "party.display_name"), Value::Absent);
        // Scenario "Name known".
        let known = |id: Uuid| {
            (id == jane()).then(|| Names {
                legacy: "Jane Doe".to_string(),
                display: "Janie".to_string(),
            })
        };
        let paid = money(&paid_by_jane(50), None, &known, &[]);
        assert_eq!(at(&paid, "party.name"), text("Jane Doe"));
        assert_eq!(at(&paid, "party.display_name"), text("Janie"));
        // Scenario "The bot's payment": the login name the payment found.
        let ours = money_of(&paid_to_jane(txlog::Kind::Paid, 25));
        assert_eq!(at(&ours, "party.name"), text("Jane Doe"));
        assert_eq!(at(&ours, "party.display_name"), Value::Absent);
        let ours = money(&paid_to_jane(txlog::Kind::Paid, 25), None, &known, &[]);
        assert_eq!(at(&ours, "party.display_name"), text("Janie"));
    }

    #[test]
    fn a_group_is_named_when_it_is_one_of_the_avatars_groups() {
        // Scenario "One of the avatar's groups".
        let from_builders = Transaction {
            party: Some(grouplog::testing::builders()),
            party_group: true,
            text: "Builders paid you L$10".to_string(),
            ..paid_by_jane(10)
        };
        let groups = [(grouplog::testing::builders(), "Builders".to_string())];
        let event = money(&from_builders, None, &nobody, &groups);
        assert_eq!(at(&event, "party.name"), text("Builders"));
        assert_eq!(at(&event, "party.Group.name"), text("Builders"));
        assert_eq!(at(&money_of(&from_builders), "party.name"), Value::Absent);
        let others = [(Uuid::from_bytes([0xB2; 16]), "Realms".to_string())];
        assert_eq!(at(&money(&from_builders, None, &nobody, &others), "party.name"), Value::Absent);
    }

    #[test]
    fn a_payment_to_an_object_carries_the_object_whose_owner_is_the_party() {
        // Scenario "Payment to a vendor" of "The object of a payment".
        let event = money_of(&paid_to_vendor(100));
        assert_eq!(event.name(), "money:paid");
        assert_eq!(at(&event, "object.name"), text("Hat Vendor"));
        assert_eq!(at(&event, "object.uuid"), Value::Uuid(vendor()));
        assert_eq!(at(&event, "object.owner.uuid"), Value::Uuid(jane()));
        assert_eq!(equal(&at(&event, "object.owner"), &at(&event, "party")), Some(true));
        assert_eq!(at(&event, "party.name"), text("Jane Doe"));
        assert_eq!(at(&event, "code"), Value::Int(5008));
        // A payment that failed or was not confirmed has it too.
        for kind in [txlog::Kind::Failed, txlog::Kind::Unconfirmed] {
            let record = Transaction {
                kind,
                ..paid_to_vendor(100)
            };
            assert_eq!(at(&money_of(&record), "object.name"), text("Hat Vendor"), "{kind:?}");
        }
        // Scenario "Payment to an avatar".
        let to_jane = money_of(&paid_to_jane(txlog::Kind::Paid, 25));
        assert_eq!(at(&to_jane, "object"), Value::Absent);
        assert_eq!(at(&to_jane, "object.name"), Value::Absent);
    }

    #[test]
    fn a_sum_above_the_greatest_amount_reads_as_that_amount() {
        let record = paid_by_jane(u64::from(i32::MIN.unsigned_abs()));
        assert_eq!(at(&money_of(&record), "amount"), Value::Amount(MAX_AMOUNT));
        assert_eq!(
            at(&money_of(&paid_by_jane(u64::from(MAX_AMOUNT))), "amount"),
            Value::Amount(MAX_AMOUNT)
        );
        assert_eq!(at(&money_of(&paid_by_jane(u64::MAX)), "amount"), Value::Amount(MAX_AMOUNT));
    }

    // ----------------------------------------------------------- dialogs

    const DIALOG_EVENTS: [&str; 6] = [
        "dialog",
        "dialog:buttons",
        "dialog:text",
        "dialog_closed",
        "dialog_closed:answered",
        "dialog_closed:ignored",
    ];

    const COLOURS: [&str; 3] = ["Red", "Green", "Blue"];

    fn texts(labels: &[&str]) -> Value {
        Value::List(labels.iter().map(|label| text(label)).collect())
    }

    #[test]
    fn the_kinds_of_dialog_are_buttons_and_text() {
        // Scenario "A kind of dialog" of "Enum types", as the type reads.
        assert_eq!(Type::DialogKind.names(), Some(&["buttons", "text"][..]));
        assert_eq!(read(Type::DialogKind, "text"), Ok(Value::Enum(Type::DialogKind, "text")));
        assert_eq!(read(Type::DialogKind, "buttons"), Ok(Value::Enum(Type::DialogKind, "buttons")));
        let error = read(Type::DialogKind, "menu").unwrap_err();
        assert!(error.contains("`menu`") && error.contains("`DialogKind`"), "{error}");
        assert_eq!(Type::DialogKind.name(), "DialogKind");
        assert!(Type::DialogKind.comparable() && !Type::DialogKind.ordered());
        assert_eq!(Type::variable("DialogKind"), Ok(Type::DialogKind));
    }

    #[test]
    fn a_dialog_is_a_record_with_no_written_form() {
        assert_eq!(Type::Dialog.name(), "Dialog");
        assert!(Type::Dialog.fits(Type::Dialog));
        for other in [Type::Event, Type::Request, Type::Object, Type::Any, Type::String] {
            assert!(!Type::Dialog.fits(other), "{other}");
            assert!(!other.fits(Type::Dialog), "{other}");
        }
        assert!(!Type::Dialog.comparable() && !Type::Dialog.ordered() && !Type::Dialog.union());
        let error = read(Type::Dialog, "6").unwrap_err();
        assert!(error.contains("`Dialog`") && error.contains("no written form"), "{error}");
        // No variable has the type.
        assert!(Type::variable("Dialog").is_err());
        // Its fields are those of a `dialog` event but the type and time.
        for (at, wanted) in [
            ("number", Type::Int),
            ("object", Type::Object),
            ("object.owner.uuid", Type::Uuid),
            ("text", Type::String),
            ("channel", Type::Channel),
            ("kind", Type::DialogKind),
            ("buttons", Type::List(&Type::String)),
        ] {
            assert_eq!(resolve(Type::Dialog, &path(at)), Ok(wanted), "{at}");
        }
        for missing in ["type", "time", "answer"] {
            let error = resolve(Type::Dialog, &path(missing)).unwrap_err();
            assert!(error.contains(&format!("`{missing}`")), "{error}");
        }
        assert_eq!(ty("dialog_closed", "dialog.object.owner.uuid"), Ok(Type::Uuid));
    }

    #[test]
    fn a_list_of_strings_holds_strings() {
        let labels = Type::List(&Type::String);
        assert_eq!(labels.name(), "list<string>");
        assert_eq!(labels.element(), Some(Type::String));
        assert!(!labels.comparable() && !labels.ordered());
        assert!(!labels.fits(Type::String) && !Type::String.fits(labels));
        assert!(read(labels, "Yes").unwrap_err().contains("no written form"));
        assert_eq!(ty("dialog", "buttons"), Ok(labels));
    }

    #[test]
    fn the_dialog_events_are_in_the_table() {
        let listed = event_names();
        for name in DIALOG_EVENTS {
            assert!(listed.contains(&format!("`{name}`")), "{name}: {listed}");
        }
        for name in ["dialog", "dialog:buttons", "dialog:text"] {
            let def = super::event(name).unwrap();
            assert_eq!((def.ty, def.resolve(&[])), (Type::Dialog, Ok(Type::Dialog)), "{name}");
        }
        for name in ["dialog_closed", "dialog_closed:answered", "dialog_closed:ignored"] {
            assert_eq!(super::event(name).map(|def| def.ty), Some(Type::Event), "{name}");
        }
        assert!(covers("dialog", "dialog:buttons") && covers("dialog", "dialog:text"));
        assert!(covers("dialog_closed", "dialog_closed:answered") && covers("dialog_closed", "dialog_closed:ignored"));
        // A `dialog_closed` event is no `dialog` event.
        assert!(!covers("dialog", "dialog_closed:answered") && !covers("dialog", "dialog_closed"));
        assert!(!covers("dialog:text", "dialog:buttons"));
    }

    #[test]
    fn every_dialog_event_has_the_fields_with_their_types() {
        for name in ["dialog", "dialog:buttons", "dialog:text"] {
            for (at, wanted) in [
                ("type", Type::String),
                ("time", Type::Time),
                ("number", Type::Int),
                ("object", Type::Object),
                ("object.uuid", Type::Uuid),
                ("object.name", Type::String),
                ("object.owner", Type::Owner),
                ("object.owner.uuid", Type::Uuid),
                ("object.owner.Avatar", Type::Avatar),
                ("object.claimed_owner", Type::String),
                ("text", Type::String),
                ("channel", Type::Channel),
                ("kind", Type::DialogKind),
                ("buttons", Type::List(&Type::String)),
            ] {
                assert_eq!(ty(name, at), Ok(wanted), "{name} {at}");
            }
            assert!(ty(name, "answer").is_err() && ty(name, "dialog").is_err(), "{name}");
        }
        for name in ["dialog_closed", "dialog_closed:answered", "dialog_closed:ignored"] {
            for (at, wanted) in [
                ("type", Type::String),
                ("time", Type::Time),
                ("dialog", Type::Dialog),
                ("dialog.number", Type::Int),
                ("dialog.object.name", Type::String),
                ("dialog.buttons", Type::List(&Type::String)),
                ("answer", Type::String),
                ("by", Type::SentBy),
            ] {
                assert_eq!(ty(name, at), Ok(wanted), "{name} {at}");
            }
            assert!(ty(name, "number").is_err() && ty(name, "buttons").is_err(), "{name}");
        }
    }

    #[test]
    fn a_menu_carries_its_number_text_channel_kind_and_buttons() {
        // Scenario "A menu's fields" of "What a dialog event carries".
        let event = dialog_of(&vendors(6, -7700, &COLOURS));
        assert_eq!(event.name(), "dialog:buttons");
        assert_eq!(event.record().ty, Type::Dialog);
        assert_eq!(at(&event, "type"), text("dialog:buttons"));
        assert_eq!(at(&event, "time"), Value::Time(1_700_000_000));
        assert_eq!(at(&event, "number"), Value::Int(6));
        assert_eq!(at(&event, "text"), text("Pick a colour"));
        assert_eq!(at(&event, "channel"), Value::Channel(-7700));
        assert_eq!(at(&event, "kind"), Value::Enum(Type::DialogKind, "buttons"));
        assert_eq!(at(&event, "buttons"), texts(&COLOURS));
        let Event::Dialog(dialog) = &event else {
            panic!("a dialog event: {event:?}")
        };
        assert_eq!((dialog.number, dialog.channel, dialog.kind), (6, -7700, DialogKind::Buttons));
        assert_eq!(dialog.buttons, COLOURS);
        // The text keeps its line ends.
        let lines = dialogs::Dialog {
            text: "Pick\na colour".to_string(),
            ..vendors(7, -7700, &COLOURS)
        };
        assert_eq!(at(&dialog_of(&lines), "text"), text("Pick\na colour"));
    }

    #[test]
    fn a_text_box_has_no_buttons() {
        // Scenario "A text box has no buttons", as the record reads.
        let event = dialog_of(&vendors(1, -7700, &[dialogs::TEXT_BOX]));
        assert_eq!(event.name(), "dialog:text");
        assert_eq!(at(&event, "kind"), Value::Enum(Type::DialogKind, "text"));
        assert_eq!(at(&event, "buttons"), Value::List(Vec::new()));
        // Scenario "A kind of dialog", by the record.
        let wanted = read(Type::DialogKind, "text").unwrap();
        assert_eq!(equal(&at(&event, "kind"), &wanted), Some(true));
        let menu = dialog_of(&vendors(2, -7700, &COLOURS));
        assert_eq!(equal(&at(&menu, "kind"), &wanted), Some(false));
    }

    #[test]
    fn the_object_of_a_dialog_has_its_owner_where_the_dialog_gives_the_uuid() {
        // Scenario "An avatar's object" of "The object of a dialog".
        let event = dialog_of(&vendors(6, -7700, &COLOURS));
        assert_eq!(at(&event, "object.name"), text("Vendor"));
        assert_eq!(at(&event, "object.uuid"), Value::Uuid(dialogs::testing::VENDOR));
        assert_eq!(at(&event, "object.owner.kind"), Value::Enum(Type::EntityKind, "avatar"));
        assert_eq!(at(&event, "object.owner.uuid"), Value::Uuid(dialogs::testing::JANE));
        assert_eq!(at(&event, "object.owner.name"), text("Jane Doe"));
        assert_eq!(at(&event, "object.claimed_owner"), text("Jane Doe"));
        // A display name the bot knows comes with it.
        let known = |id: Uuid| {
            (id == dialogs::testing::JANE).then(|| Names {
                legacy: "Jane Doe".to_string(),
                display: "Janey".to_string(),
            })
        };
        let named = dialog(&vendors(6, -7700, &COLOURS), &known, 1_700_000_000);
        assert_eq!(at(&named, "object.owner.display_name"), text("Janey"));
        // Scenario "A group's object".
        let builders = Uuid::from_bytes([0xB1; 16]);
        let grouped = dialogs::Dialog {
            owner: dialogs::Owner::Group("Builders".to_string()),
            owner_id: Some(builders),
            ..vendors(7, -7700, &COLOURS)
        };
        let event = dialog_of(&grouped);
        assert_eq!(at(&event, "object.owner.kind"), Value::Enum(Type::EntityKind, "group"));
        assert_eq!(at(&event, "object.owner.uuid"), Value::Uuid(builders));
        assert_eq!(at(&event, "object.owner.Avatar"), Value::Absent);
        assert_eq!(at(&event, "object.owner.Group.name"), text("Builders"));
        // Scenario "No owner UUID": the name alone, as claimed.
        let unowned = dialogs::Dialog {
            owner_id: None,
            ..vendors(8, -7700, &COLOURS)
        };
        let event = dialog_of(&unowned);
        assert_eq!(at(&event, "object.owner"), Value::Absent);
        assert_eq!(at(&event, "object.claimed_owner"), text("Jane Doe"));
        assert_eq!(at(&event, "object.name"), text("Vendor"));
        // Scenario "The object itself", by the record: the object is
        // equal to its UUID written out, and to no other.
        let vendor = read(Type::Object, &dialogs::testing::VENDOR.to_string()).unwrap();
        assert_eq!(equal(&at(&event, "object"), &vendor), Some(true));
        let other = read(Type::Object, &object_id().to_string()).unwrap();
        assert_eq!(equal(&at(&event, "object"), &other), Some(false));
    }

    #[test]
    fn a_closed_dialog_carries_the_dialog_the_answer_and_whose_it_was() {
        use dialogs::Closing;
        // Scenario "Fields of a closed dialog" of "The dialog as a value",
        // and "Answered by the operator" of "Dialog closed events".
        let dialog = vendors(6, -7700, &COLOURS);
        let event = closed(&dialog, Closing::Answered("Green".to_string()), SentBy::Operator);
        assert_eq!(event.name(), "dialog_closed:answered");
        assert_eq!(event.record().ty, Type::Event);
        assert_eq!(at(&event, "dialog.number"), Value::Int(6));
        assert_eq!(at(&event, "dialog.object.name"), text("Vendor"));
        assert_eq!(at(&event, "dialog.buttons"), texts(&COLOURS));
        assert_eq!(at(&event, "dialog.type"), Value::Absent);
        assert!(matches!(at(&event, "dialog"), Value::Record(record) if record.ty == Type::Dialog));
        assert_eq!(at(&event, "answer"), text("Green"));
        assert_eq!(at(&event, "by"), Value::Enum(Type::SentBy, "operator"));
        let by_handler = closed(&dialog, Closing::Answered("Green".to_string()), SentBy::Handler);
        assert_eq!(at(&by_handler, "by"), Value::Enum(Type::SentBy, "handler"));
        // Scenario "Ignored".
        let ignored = closed(&dialog, Closing::Ignored, SentBy::Operator);
        assert_eq!(ignored.name(), "dialog_closed:ignored");
        assert_eq!(at(&ignored, "answer"), Value::Absent);
        assert_eq!(at(&ignored, "dialog.number"), Value::Int(6));
        // Scenario "An empty text": an answer all the same.
        let empty = closed(
            &vendors(7, -7700, &[dialogs::TEXT_BOX]),
            Closing::Answered(String::new()),
            SentBy::Operator,
        );
        assert_eq!(empty.name(), "dialog_closed:answered");
        assert_eq!(at(&empty, "answer"), text(""));
        assert_eq!(at(&empty, "dialog.kind"), Value::Enum(Type::DialogKind, "text"));
        let Event::DialogClosed(closed) = &empty else {
            panic!("a dialog_closed event: {empty:?}")
        };
        assert_eq!((closed.answer.as_deref(), closed.by), (Some(""), SentBy::Operator));
    }

    // ---------------------------------------- the avatar's own events

    /// The events of `add-session-events`, families first.
    const OWN_EVENTS: [&str; 23] = [
        "teleport",
        "teleport:arrived",
        "teleport:failed",
        "session",
        "session:login",
        "session:lost",
        "region",
        "region:entered",
        "region:left",
        "sit",
        "sit:seated",
        "sit:stood",
        "sit:failed",
        "attachment",
        "attachment:attached",
        "attachment:detached",
        "attachments_restored",
        "friend",
        "friend:begun",
        "friend:ended",
        "friend:online",
        "friend:offline",
        "alert",
    ];

    fn field(event: &str, name: &str) -> Field {
        let def = super::event(event).unwrap();
        *def.fields
            .iter()
            .find(|field| field.name == name)
            .unwrap_or_else(|| panic!("{event}: no `{name}`"))
    }

    #[test]
    fn the_avatars_own_events_are_in_the_table() {
        let listed = event_names();
        for name in OWN_EVENTS {
            assert!(listed.contains(&format!("`{name}`")), "{name}: {listed}");
            assert_eq!(super::event(name).map(|event| event.ty), Some(Type::Event), "{name}");
        }
        assert_eq!(EVENTS.len(), 73);
        // Scenarios "Not an event yet" and "State is not for the handler
        // command".
        for name in [
            "session:logout",
            "state:position",
            "session:",
            "sessions",
            "friend:request",
            "alerts",
        ] {
            assert!(super::event(name).is_none(), "{name}");
            assert!(!listed.contains(&format!("`{name}`")), "{name}: {listed}");
        }
        // Every family stands for its events, and no other.
        for name in OWN_EVENTS {
            if let Some((family, _)) = name.split_once(':') {
                assert!(covers(family, name), "{name}");
                for other in ["session", "region", "sit", "attachment", "friend", "teleport", "alert"] {
                    assert_eq!(covers(other, name), other == family, "{other} {name}");
                }
            }
        }
        assert!(covers("friend", "friend:online") && !covers("friend:online", "friend:offline"));
        assert!(covers("alert", "alert") && !covers("alert", "attachment:attached"));
        assert!(!covers("sit", "moved:sit") && !covers("request:friend", "friend:begun"));
    }

    #[test]
    fn every_field_of_the_avatars_own_events_has_its_type() {
        for name in OWN_EVENTS {
            assert_eq!(ty(name, "type"), Ok(Type::String), "{name}");
            assert_eq!(ty(name, "time"), Ok(Type::Time), "{name}");
            assert_eq!(ty(name, ""), Ok(Type::Event), "{name}");
        }
        for (name, at, wanted) in [
            ("session:login", "region", Type::String),
            ("session:lost", "reason", Type::String),
            ("session", "region", Type::String),
            ("session", "reason", Type::String),
            ("region:entered", "region", Type::String),
            ("region", "region", Type::String),
            ("teleport:failed", "reason", Type::String),
            ("teleport", "reason", Type::String),
            ("sit:seated", "object", Type::Uuid),
            ("sit:seated", "requested", Type::Uuid),
            ("sit:failed", "reason", Type::String),
            ("sit", "object", Type::Uuid),
            ("sit", "requested", Type::Uuid),
            ("sit", "reason", Type::String),
            ("attachment:attached", "item", Type::Uuid),
            ("attachment:attached", "point", Type::Int),
            ("attachment:detached", "item", Type::Uuid),
            ("attachment:detached", "point", Type::Int),
            ("attachment", "point", Type::Int),
            ("friend:begun", "avatar", Type::Avatar),
            ("friend:ended", "avatar.uuid", Type::Uuid),
            ("friend:online", "avatar.name", Type::String),
            ("friend:offline", "avatar.display_name", Type::String),
            ("friend", "avatar", Type::Avatar),
            ("alert", "text", Type::String),
        ] {
            assert_eq!(ty(name, at), Ok(wanted), "{name} {at}");
        }
        // What an event of the family does not carry it has no field for.
        for (name, at) in [
            ("session:login", "reason"),
            ("session:lost", "region"),
            ("region:left", "region"),
            ("teleport:arrived", "reason"),
            ("sit:stood", "object"),
            ("sit:failed", "object"),
            ("sit:seated", "reason"),
            ("friend:online", "text"),
            ("alert", "sender"),
        ] {
            let error = ty(name, at).unwrap_err();
            assert!(error.contains(&format!("`{at}`")), "{name}: {error}");
        }
        // Optional: `reason` on the families `teleport` and `sit`,
        // `requested` on `sit:seated`; what every event of a family has,
        // the family has as a field that is always there.
        for (name, at) in [
            ("teleport", "reason"),
            ("sit", "reason"),
            ("sit", "object"),
            ("sit", "requested"),
            ("sit:seated", "requested"),
            ("session", "region"),
            ("session", "reason"),
            ("region", "region"),
        ] {
            assert!(field(name, at).optional, "{name} {at}");
        }
        for (name, at) in [
            ("teleport:failed", "reason"),
            ("sit:failed", "reason"),
            ("sit:seated", "object"),
            ("session:login", "region"),
            ("region:entered", "region"),
            ("attachment", "item"),
            ("attachment", "point"),
            ("friend", "avatar"),
            ("alert", "text"),
        ] {
            assert!(!field(name, at).optional, "{name} {at}");
        }
    }

    #[test]
    fn none_of_the_avatars_own_events_carries_by() {
        // Scenario "No field for whose doing".
        for name in OWN_EVENTS {
            let error = ty(name, "by").unwrap_err();
            assert!(error.contains("`by`") && error.contains(&format!("`{name}`")), "{name}: {error}");
        }
    }

    #[test]
    fn the_avatars_own_events_are_named_and_read() {
        let bench = Uuid::from_bytes([0xbe; 16]);
        let root = Uuid::from_bytes([0x50; 16]);
        let collar = Uuid::from_bytes([0xc0; 16]);
        let events = [
            login("Target"),
            lost("kicked"),
            entered("Home"),
            left(),
            teleport(None),
            teleport(Some("no such region")),
            sit(SitChangeKind::Seated {
                object: bench,
                requested: Some(root),
            }),
            sit(SitChangeKind::Stood),
            sit(SitChangeKind::Failed {
                reason: "no room".to_string(),
            }),
            attachment(AttachmentKind::Attached, collar, 39),
            attachment(AttachmentKind::Detached, collar, 39),
            friend_event(FriendKind::Begun, jane()),
            friend_event(FriendKind::Ended, jane()),
            friend_event(FriendKind::Online, jane()),
            friend_event(FriendKind::Offline, jane()),
            alert("Region restarting in 5 minutes"),
        ];
        let names: Vec<&str> = events.iter().map(Event::name).collect();
        let wanted: Vec<&str> = OWN_EVENTS
            .iter()
            .copied()
            .filter(|name| name.contains(':') || *name == "alert")
            .collect();
        let mut sorted = names.clone();
        sorted.sort();
        let mut wanted_sorted = wanted.clone();
        wanted_sorted.sort();
        assert_eq!(sorted, wanted_sorted);
        for event in &events {
            let name = event.name();
            let record = event.record();
            assert_eq!(record.ty, Type::Event, "{name}");
            assert_eq!(at(event, "type"), text(name));
            assert_eq!(at(event, "time"), Value::Time(1_700_000_000), "{name}");
            assert_eq!(event.time(), 1_700_000_000);
            // Every field of the event's row that is not optional is
            // there, and the family reads it too.
            let def = super::event(name).unwrap();
            for field in def.fields {
                let value = at(event, field.name);
                assert!(field.optional || !value.is_absent(), "{name}: {}", field.name);
            }
            assert_eq!(at(event, "by"), Value::Absent, "{name}");
        }
        let [login, lost, entered, left, arrived, failed, seated, stood, sit_failed, attached, detached, begun, ..] = &events;
        assert_eq!(at(login, "region"), text("Target"));
        assert_eq!(at(login, "reason"), Value::Absent);
        assert_eq!(at(lost, "reason"), text("kicked"));
        assert_eq!(at(entered, "region"), text("Home"));
        assert_eq!(at(left, "region"), Value::Absent);
        // Scenario "Teleports are for the handler command": the reason is
        // absent on an arrival.
        assert_eq!(at(arrived, "reason"), Value::Absent);
        assert_eq!(at(failed, "reason"), text("no such region"));
        assert_eq!(at(seated, "object"), Value::Uuid(bench));
        assert_eq!(at(seated, "requested"), Value::Uuid(root));
        let by_script = sit(SitChangeKind::Seated {
            object: bench,
            requested: None,
        });
        assert_eq!(at(&by_script, "requested"), Value::Absent);
        assert_eq!(at(stood, "object"), Value::Absent);
        assert_eq!(at(sit_failed, "reason"), text("no room"));
        for event in [attached, detached] {
            assert_eq!(at(event, "item"), Value::Uuid(collar));
            assert_eq!(at(event, "point"), Value::Int(39));
        }
        assert_eq!(at(begun, "avatar.uuid"), Value::Uuid(jane()));
        assert_eq!(at(begun, "avatar.kind"), Value::Enum(Type::EntityKind, "avatar"));
        // The names are there only when the bot knows them.
        assert_eq!(at(begun, "avatar.name"), Value::Absent);
        let names = Names {
            legacy: "Jane Doe".to_string(),
            display: "JD".to_string(),
        };
        let known = Event::Friend(FriendChange {
            time: 0,
            kind: FriendKind::Online,
            avatar: Avatar::new(jane(), "", Some(&names)),
        });
        assert_eq!(at(&known, "avatar.name"), text("Jane Doe"));
        assert_eq!(at(&known, "avatar.display_name"), text("JD"));
        assert_eq!(at(events.last().unwrap(), "text"), text("Region restarting in 5 minutes"));
    }

    // ------------------------------------------ avatars that come and go

    /// The events of `add-avatar-arrival-events`, the family first.
    const NEARBY_EVENTS: [&str; 3] = ["avatar", "avatar:arrived", "avatar:left"];

    #[test]
    fn the_avatar_events_are_in_the_table() {
        let listed = event_names();
        for name in NEARBY_EVENTS {
            assert_eq!(super::event(name).map(|event| event.ty), Some(Type::Event), "{name}");
            assert!(listed.contains(&format!("`{name}`")), "{name}: {listed}");
        }
        assert_eq!(EVENTS.len(), 73);
        // Scenario "No other event of an avatar".
        for name in ["avatar:near", "avatar:", "avatars", "avatar:arrive", "nearby:arrived"] {
            assert!(super::event(name).is_none(), "{name}");
            assert!(!listed.contains(&format!("`{name}`")), "{name}: {listed}");
        }
        // Scenario "Avatars that come and go are for the handler command":
        // the family stands for both, and neither for the other.
        assert!(covers("avatar", "avatar:arrived") && covers("avatar", "avatar:left"));
        assert!(covers("avatar:arrived", "avatar:arrived") && covers("avatar:left", "avatar:left"));
        assert!(!covers("avatar:arrived", "avatar:left") && !covers("avatar:left", "avatar:arrived"));
        for other in EVENTS.iter().map(|event| event.name).filter(|name| !name.starts_with("avatar")) {
            for name in NEARBY_EVENTS {
                assert!(!covers(other, name) && !covers(name, other), "{other} {name}");
            }
        }
    }

    #[test]
    fn every_field_of_the_avatar_events_has_its_type() {
        let lazy_string = Type::Lazy(&Type::String);
        for name in NEARBY_EVENTS {
            assert_eq!(ty(name, ""), Ok(Type::Event), "{name}");
            assert_eq!(ty(name, "type"), Ok(Type::String), "{name}");
            assert_eq!(ty(name, "time"), Ok(Type::Time), "{name}");
            assert_eq!(ty(name, "avatar"), Ok(Type::Avatar), "{name}");
            assert_eq!(ty(name, "avatar.uuid"), Ok(Type::Uuid), "{name}");
            assert_eq!(declared(name, "avatar.name"), Ok(lazy_string), "{name}");
            assert_eq!(declared(name, "avatar.display_name"), Ok(lazy_string), "{name}");
            assert!(!field(name, "avatar").optional, "{name}");
            // Scenario "No state of another avatar".
            let error = ty(name, "avatar.state.sitting").unwrap_err();
            assert!(error.contains("`state`") && error.contains("`$me`"), "{name}: {error}");
            // Nothing says whose doing it was.
            let error = ty(name, "by").unwrap_err();
            assert!(error.contains("`by`") && error.contains(&format!("`{name}`")), "{name}: {error}");
            assert_eq!(super::event(name).unwrap().fields.len(), 3, "{name}");
        }
    }

    #[test]
    fn the_avatar_events_are_named_and_read() {
        let arrived = nearby_event(NearbyKind::Arrived, jane());
        let left = nearby_event(NearbyKind::Left, john());
        assert_eq!(arrived.name(), "avatar:arrived");
        assert_eq!(left.name(), "avatar:left");
        for (event, who) in [(&arrived, jane()), (&left, john())] {
            let name = event.name();
            assert_eq!(event.record().ty, Type::Event, "{name}");
            assert_eq!(at(event, "type"), text(name));
            assert_eq!(at(event, "time"), Value::Time(1_700_000_000));
            assert_eq!(event.time(), 1_700_000_000);
            assert_eq!(at(event, "avatar.uuid"), Value::Uuid(who));
            assert_eq!(at(event, "avatar.kind"), Value::Enum(Type::EntityKind, "avatar"));
            assert_eq!(at(event, "by"), Value::Absent);
            let fields: Vec<&str> = event.record().fields.iter().map(|(name, _)| *name).collect();
            assert_eq!(fields, ["type", "time", "avatar"], "{name}");
        }
        // Scenario "Names": ready where the bot knows them, not otherwise.
        let needs = Read::Needs {
            lookup: Lookup::Names(jane()),
            must: false,
        };
        assert_eq!(read_at(&arrived, "avatar.name", &[]), needs);
        assert_eq!(read_at(&arrived, "avatar.display_name", &[]), needs);
        let names = Names {
            legacy: "Jane Doe".to_string(),
            display: "JD".to_string(),
        };
        let known = Event::Nearby(NearbyChange {
            time: 0,
            kind: NearbyKind::Arrived,
            avatar: Avatar::new(jane(), "", Some(&names)),
        });
        assert_eq!(read_at(&known, "avatar.name", &[]), Read::Value(text("Jane Doe")));
        assert_eq!(read_at(&known, "avatar.display_name", &[]), Read::Value(text("JD")));
    }

    // ------------------------------------------------------------- timer

    #[test]
    fn the_timer_event_is_in_the_table() {
        let listed = event_names();
        assert_eq!(super::event("timer").map(|event| event.ty), Some(Type::Event));
        assert!(listed.contains("`timer`"), "{listed}");
        assert_eq!(EVENTS.len(), 73);
        assert_eq!(EVENTS.last().map(|event| event.name), Some("timer"));
        // Scenario "Nothing below a timer".
        for name in ["timer:hour", "timer:", "timers", "time"] {
            assert!(super::event(name).is_none(), "{name}");
            assert!(!listed.contains(&format!("`{name}`")), "{name}: {listed}");
        }
        // It covers itself and nothing else, and no family covers it.
        for event in &EVENTS {
            assert_eq!(covers("timer", event.name), event.name == "timer", "{}", event.name);
            assert_eq!(covers(event.name, "timer"), event.name == "timer", "{}", event.name);
        }
    }

    #[test]
    fn the_timer_event_carries_its_type_and_time_and_nothing_else() {
        assert_eq!(ty("timer", "type"), Ok(Type::String));
        assert_eq!(ty("timer", "time"), Ok(Type::Time));
        assert_eq!(ty("timer", ""), Ok(Type::Event));
        let def = super::event("timer").unwrap();
        let declared: Vec<&str> = def.fields.iter().map(|field| field.name).collect();
        assert_eq!(declared, ["type", "time"]);
        // Scenario "Nothing but the time".
        for at in ["sender", "text", "by"] {
            let error = ty("timer", at).unwrap_err();
            assert!(error.contains(&format!("`{at}`")), "{at}: {error}");
        }
        let timer = Event::Timer { time: 1_700_000_000 };
        assert_eq!(timer.name(), "timer");
        assert_eq!(timer.time(), 1_700_000_000);
        let record = timer.record();
        assert_eq!(record.ty, Type::Event);
        assert_eq!(at(&timer, "type"), text("timer"));
        assert_eq!(at(&timer, "time"), Value::Time(1_700_000_000));
        let names: Vec<&str> = record.fields.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, declared);
        assert_eq!(at(&timer, "sender"), Value::Absent);
    }

    // ------------------------------------------------------- lazy fields

    fn declared(event: &str, at: &str) -> Result<Type, String> {
        super::event(event).unwrap().declared(&path(at))
    }

    /// The value at `at` of the event, read after the lookups `outcomes`
    /// gives.
    fn read_at(event: &Event, at: &str, outcomes: &[(Lookup, Outcome)]) -> Read {
        let record = event.record();
        let found = |lookup: &Lookup| {
            outcomes
                .iter()
                .find(|(asked, _)| asked == lookup)
                .map(|(_, outcome)| outcome.clone())
        };
        Value::Record(record).read(&path(at), &found)
    }

    fn names(legacy: &str, display: &str) -> Found {
        Found::Names(Names {
            legacy: legacy.to_string(),
            display: display.to_string(),
        })
    }

    #[test]
    fn the_nine_lazy_fields_are_lazy_with_their_type() {
        let lazy_string = Type::Lazy(&Type::String);
        assert_eq!(declared("im:avatar", "sender.name"), Ok(lazy_string));
        assert_eq!(declared("im:avatar", "sender.display_name"), Ok(lazy_string));
        assert_eq!(declared("request:group", "group.name"), Ok(lazy_string));
        assert_eq!(declared("request:experience", "experience.name"), Ok(lazy_string));
        assert_eq!(declared("im:object", "sender.owner"), Ok(Type::Lazy(&Type::Owner)));
        assert_eq!(declared("im", "sender.name"), Ok(lazy_string));
        assert_eq!(declared("im", "sender.person"), Ok(Type::Lazy(&Type::Avatar)));
        assert_eq!(Type::Lazy(&Type::Owner).name(), "lazy<Avatar | Group>");
        assert_eq!(lazy_string.name(), "lazy<string>");
        assert_eq!(Type::Lazy(&Type::Avatar).name(), "lazy<Avatar?>");
        assert_eq!(declared("im:object", "sender.placement"), Ok(Type::Lazy(&Type::Placement)));
        assert_eq!(declared("im:object", "sender.distance"), Ok(Type::Lazy(&Type::Float)));
        assert_eq!(Type::Lazy(&Type::Placement).name(), "lazy<Placement>");
        assert_eq!(Type::Lazy(&Type::Float).name(), "lazy<float>");
    }

    #[test]
    fn no_other_field_is_lazy() {
        let mut lazy: Vec<String> = Vec::new();
        for record in [
            Type::Avatar,
            Type::Object,
            Type::Group,
            Type::System,
            Type::Item,
            Type::Experience,
            Type::Dialog,
        ] {
            for field in record.fields().iter().filter(|field| matches!(field.ty, Type::Lazy(_))) {
                lazy.push(format!("{record}.{}", field.name));
            }
        }
        assert_eq!(
            lazy,
            [
                "Avatar.name",
                "Avatar.display_name",
                "Object.owner",
                "Object.placement",
                "Object.distance",
                "Group.name",
                "Experience.name"
            ]
        );
        // The fields of the events themselves: none is lazy.
        for event in &EVENTS {
            for field in event.fields {
                assert!(!matches!(field.ty, Type::Lazy(_)), "{}.{}", event.name, field.name);
            }
        }
        // Of a sender, what the union says of it.
        assert_eq!(union_step(Type::Sender, "name"), Some(Type::Lazy(&Type::String)));
        assert_eq!(union_step(Type::Sender, "person"), Some(Type::Lazy(&Type::Avatar)));
        assert_eq!(union_step(Type::Sender, "uuid"), Some(Type::Uuid));
        assert_eq!(union_step(Type::Sender, "kind"), Some(Type::EntityKind));
    }

    #[test]
    fn a_lazy_type_is_no_type_of_a_variable() {
        assert!(!ELEMENTS.iter().any(|(ty, ..)| matches!(ty, Type::Lazy(_))));
        assert!(Type::variable("lazy<string>").is_err());
        assert!(Type::variable("lazy").is_err());
        assert!(read(Type::Lazy(&Type::String), "x").is_err());
    }

    #[test]
    fn a_lazy_field_is_read_as_its_value_with_a_method_or_without() {
        assert_eq!(ty("im:avatar", "sender.display_name"), Ok(Type::String));
        assert_eq!(ty("im:avatar", "sender.display_name.quick()"), Ok(Type::String));
        assert_eq!(ty("im:avatar", "sender.display_name.get()"), Ok(Type::String));
        assert_eq!(ty("im:avatar", "sender.display_name.must()"), Ok(Type::String));
        assert_eq!(ty("im:avatar", "sender.display_name.ready()"), Ok(Type::Bool));
        assert_eq!(ty("im:object", "sender.owner.must()"), Ok(Type::Owner));
        assert_eq!(ty("im:object", "sender.owner.name"), Ok(Type::String));
        assert_eq!(ty("im:object", "sender.owner.quick().name.get()"), Ok(Type::String));
        assert_eq!(ty("im", "sender.person.uuid"), Ok(Type::Uuid));
        assert_eq!(resolve(Type::Avatar, &path("display_name.must()")), Ok(Type::String));
    }

    #[test]
    fn a_method_stands_after_a_lazy_field_only() {
        let error = ty("im", "text.get()").unwrap_err();
        assert!(error.contains("`text` is no lazy field"), "{error}");
        let error = ty("im:object", "sender.owner.ready().name").unwrap_err();
        assert!(error.contains("`ready()` gives a `bool`"), "{error}");
        let error = ty("im", "get()").unwrap_err();
        assert!(error.contains("`get()`"), "{error}");
        let error = ty("im:avatar", "sender.display_name.quick().get()").unwrap_err();
        assert!(error.contains("no lazy field"), "{error}");
        let error = resolve(Type::Avatar, &path("uuid.quick()")).unwrap_err();
        assert!(error.contains("`uuid` is no lazy field"), "{error}");
    }

    // -------------------------------------------------- lower()

    #[test]
    fn lower_after_a_text_is_a_text() {
        assert_eq!(ty("im", "text.lower()"), Ok(Type::String));
        assert_eq!(ty("im:avatar", "sender.display_name.lower()"), Ok(Type::String));
        assert_eq!(ty("im:avatar", "sender.display_name.quick().lower()"), Ok(Type::String));
        assert_eq!(ty("im:avatar", "sender.display_name.get().lower()"), Ok(Type::String));
        assert_eq!(ty("im:avatar", "sender.display_name.must().lower()"), Ok(Type::String));
        assert_eq!(ty("moved:tp", "to.region.lower()"), Ok(Type::String));
        // Not lazy, though it follows a lazy field.
        assert_eq!(declared("im:avatar", "sender.display_name.lower()"), Ok(Type::String));
        assert_eq!(resolve(Type::Avatar, &path("name.lower()")), Ok(Type::String));
        assert_eq!(own(&path("state.region.lower()")), Ok(Type::String));
    }

    #[test]
    fn lower_after_anything_but_a_text_is_refused() {
        let refused = |event: &str, at: &str, error: &str| assert_eq!(ty(event, at), Err(error.to_string()), "{at}");
        refused(
            "im:avatar",
            "sender.lower()",
            "`lower()` gives a text in lower case, and `sender` is an `Avatar`, not a `string`",
        );
        refused(
            "request:group",
            "fee.lower()",
            "`lower()` gives a text in lower case, and `fee` is an `amount`, not a `string`",
        );
        refused(
            "dialog",
            "buttons.lower()",
            "`lower()` gives a text in lower case, and `buttons` is a `list<string>`, not a `string`",
        );
        refused(
            "im",
            "text.lower().lower()",
            "`lower()` gives a `string`, which has no `lower()`: nothing follows `lower()` but `into<T>()`",
        );
        refused(
            "im",
            "text.lower().get()",
            "`lower()` gives a `string`, which has no `get()`: nothing follows `lower()` but `into<T>()`",
        );
        refused(
            "im",
            "text.lower().length",
            "`lower()` gives a `string`, which has no `length`: nothing follows `lower()` but `into<T>()`",
        );
        refused(
            "im:avatar",
            "sender.display_name.ready().lower()",
            "`ready()` gives a `bool`, which has no `lower()`: nothing follows `ready()`",
        );
        refused(
            "im",
            "lower()",
            "`lower()` follows no field: it is a method of a text, written after a `string`",
        );
        assert_eq!(
            resolve(Type::Avatar, &path("lower()")),
            Err("`lower()` follows no field: it is a method of a text, written after a `string`".to_string())
        );
        assert!(METHOD_NAMES.contains("`lower()`") && METHODS.iter().all(|method| METHOD_NAMES.contains(method)));
    }

    #[test]
    fn lower_gives_a_text_in_lower_case() {
        let event = janes("Come HOME, Привіт ΣΟΦΊΑ");
        assert_eq!(read_at(&event, "text.lower()", &[]), Read::Value(text("come home, привіт σοφία")));
        assert_eq!(read_at(&event, "sender.name.lower()", &[]), Read::Value(text("jane doe")));
        assert_eq!(at(&event, "text.lower()"), text("come home, привіт σοφία"));
        // An absent value stays absent.
        assert_eq!(Value::Absent.lower(), Value::Absent);
        let failed = [(Lookup::Names(jane()), Err("no answer".to_string()))];
        assert_eq!(read_at(&event, "sender.display_name.lower()", &failed), Read::Value(Value::Absent));
    }

    // -------------------------------------------------- count()

    #[test]
    fn count_after_a_list_is_an_int() {
        assert_eq!(ty("request:script", "permissions.count()"), Ok(Type::Int));
        assert_eq!(ty("request:script", "granted.count()"), Ok(Type::Int));
        assert_eq!(ty("request", "permissions.count()"), Ok(Type::Int));
        assert_eq!(ty("request", "kinds.count()"), Ok(Type::Int));
        assert_eq!(ty("dialog", "buttons.count()"), Ok(Type::Int));
        assert_eq!(ty("dialog_closed", "dialog.buttons.count()"), Ok(Type::Int));
        assert_eq!(declared("dialog", "buttons.count()"), Ok(Type::Int));
        // `count()` is no method of a lazy value.
        assert!(!Step::Count.is_lazy_method() && !METHODS.contains(&COUNT));
        assert!(METHOD_NAMES.contains("`count()`"));
    }

    #[test]
    fn count_after_anything_but_a_list_is_refused() {
        let refused = |event: &str, at: &str, error: &str| assert_eq!(ty(event, at), Err(error.to_string()), "{at}");
        refused(
            "im",
            "text.count()",
            "`count()` gives how many values a list holds, and is for a list and a set: `text` is a `string`",
        );
        refused(
            "im:avatar",
            "sender.count()",
            "`count()` gives how many values a list holds, and is for a list and a set: `sender` is an `Avatar`",
        );
        refused(
            "request:group",
            "fee.count()",
            "`count()` gives how many values a list holds, and is for a list and a set: `fee` is an `amount`",
        );
        refused(
            "im",
            "text.lower().count()",
            "`lower()` gives a `string`, which has no `count()`: nothing follows `lower()` but `into<T>()`",
        );
        refused(
            "request:script",
            "permissions.count().lower()",
            "`count()` gives an `int`, which has no `lower()`: nothing follows `count()` but `into<T>()`",
        );
        refused(
            "dialog",
            "buttons.count().x",
            "`count()` gives an `int`, which has no `x`: nothing follows `count()` but `into<T>()`",
        );
        refused(
            "request:script",
            "count()",
            "`count()` follows no field: it is a method of a list and a set, written after one",
        );
        assert_eq!(
            resolve(Type::Avatar, &path("count()")),
            Err("`count()` follows no field: it is a method of a list and a set, written after one".to_string())
        );
        let error = own(&path("state.region.count()")).unwrap_err();
        assert!(error.contains("`region` is a `string`"), "{error}");
    }

    #[test]
    fn count_gives_how_many_values_a_list_holds() {
        let three = Value::List(vec![text("a"), text("b"), text("a")]);
        assert_eq!(three.at(&path("count()")), Value::Int(3));
        assert_eq!(Value::List(Vec::new()).at(&path("count()")), Value::Int(0));
        assert_eq!(Value::Absent.at(&path("count()")), Value::Absent);
        assert_eq!(three.count(), Value::Int(3));
        assert_eq!(Value::Absent.count(), Value::Absent);
        // Through an event: the buttons of a dialog, the permissions of a
        // request, and a request that has none.
        let dialog = dialog_of(&vendors(6, -7700, &COLOURS));
        assert_eq!(at(&dialog, "buttons.count()"), Value::Int(3));
        let events = one_of_every_sort();
        let [tp, .., script, _] = &events[..] else { panic!("seven sorts") };
        assert_eq!(at(script, "permissions.count()"), Value::Int(2));
        assert_eq!(at(script, "granted.count()"), Value::Int(1));
        assert_eq!(at(tp, "permissions.count()"), Value::Absent);
        assert_eq!(at(tp, "kinds.count()"), Value::Int(1));
    }

    #[test]
    fn lower_after_a_lazy_text_reads_it_as_its_method_does() {
        let event = janes("hi");
        let needs = |must| Read::Needs {
            lookup: Lookup::Names(jane()),
            must,
        };
        // Not ready: alone and after `get()`, the lookup is needed.
        assert_eq!(read_at(&event, "sender.display_name.lower()", &[]), needs(false));
        assert_eq!(read_at(&event, "sender.display_name.get().lower()", &[]), needs(false));
        assert_eq!(read_at(&event, "sender.display_name.must().lower()", &[]), needs(true));
        assert_eq!(
            read_at(&event, "sender.display_name.quick().lower()", &[]),
            Read::Value(Value::Absent)
        );
        // Where the lookup failed.
        let failed = [(Lookup::Names(jane()), Err("no answer".to_string()))];
        assert_eq!(
            read_at(&event, "sender.display_name.get().lower()", &failed),
            Read::Value(Value::Absent)
        );
        assert_eq!(read_at(&event, "sender.display_name.must().lower()", &failed), Read::Must);
        // Once the outcome is there.
        let answered = [(Lookup::Names(jane()), Ok(names("Jane Doe", "Jane DOE")))];
        for method in ["", ".get()", ".must()"] {
            assert_eq!(
                read_at(&event, &format!("sender.display_name{method}.lower()"), &answered),
                Read::Value(text("jane doe")),
                "{method}"
            );
        }
        assert_eq!(
            read_at(&event, "sender.display_name.quick().lower()", &answered),
            Read::Value(Value::Absent)
        );
    }

    #[test]
    fn a_name_the_message_carries_is_ready_and_a_display_name_is_not() {
        let event = janes("hi");
        assert_eq!(read_at(&event, "sender.name", &[]), Read::Value(text("Jane Doe")));
        assert_eq!(read_at(&event, "sender.name.ready()", &[]), Read::Value(Value::Bool(true)));
        assert_eq!(read_at(&event, "sender.display_name.ready()", &[]), Read::Value(Value::Bool(false)));
        assert_eq!(read_at(&event, "sender.display_name.quick()", &[]), Read::Value(Value::Absent));
        // Without a method, and with `get()` and `must()`, it is looked up.
        let needs = |must| Read::Needs {
            lookup: Lookup::Names(jane()),
            must,
        };
        assert_eq!(read_at(&event, "sender.display_name", &[]), needs(false));
        assert_eq!(read_at(&event, "sender.display_name.get()", &[]), needs(false));
        assert_eq!(read_at(&event, "sender.display_name.must()", &[]), needs(true));
        // As a filter reads it before: what it is ready with.
        assert_eq!(at(&event, "sender.display_name"), Value::Absent);
        assert_eq!(at(&event, "sender.name"), text("Jane Doe"));
    }

    #[test]
    fn a_lookup_gives_the_value_and_a_failed_one_none() {
        let event = janes("hi");
        let answered = [(Lookup::Names(jane()), Ok(names("Jane Doe", "JD")))];
        assert_eq!(read_at(&event, "sender.display_name", &answered), Read::Value(text("JD")));
        assert_eq!(read_at(&event, "sender.display_name.must()", &answered), Read::Value(text("JD")));
        // It was not ready as the event fired, and stays so.
        assert_eq!(
            read_at(&event, "sender.display_name.ready()", &answered),
            Read::Value(Value::Bool(false))
        );
        assert_eq!(
            read_at(&event, "sender.display_name.quick()", &answered),
            Read::Value(Value::Absent)
        );
        let failed = [(Lookup::Names(jane()), Err("no answer".to_string()))];
        assert_eq!(read_at(&event, "sender.display_name", &failed), Read::Value(Value::Absent));
        assert_eq!(read_at(&event, "sender.display_name.get()", &failed), Read::Value(Value::Absent));
        assert_eq!(read_at(&event, "sender.display_name.must()", &failed), Read::Must);
        assert_eq!(
            read_at(&event, "sender.display_name.ready()", &failed),
            Read::Value(Value::Bool(false))
        );
        // An empty display name is none.
        let empty = [(Lookup::Names(jane()), Ok(names("Jane Doe", "")))];
        assert_eq!(read_at(&event, "sender.display_name", &empty), Read::Value(Value::Absent));
        assert_eq!(read_at(&event, "sender.display_name.must()", &empty), Read::Must);
    }

    #[test]
    fn a_name_the_bot_knows_is_ready() {
        let known = |id: Uuid| {
            (id == jane()).then(|| Names {
                legacy: "Jane Doe".to_string(),
                display: "JD".to_string(),
            })
        };
        let source = Source::Avatar {
            id: jane(),
            name: "Jane Doe".to_string(),
        };
        let event = im(&message(source, "hi"), &known, 1);
        assert_eq!(read_at(&event, "sender.display_name.ready()", &[]), Read::Value(Value::Bool(true)));
        assert_eq!(read_at(&event, "sender.display_name", &[]), Read::Value(text("JD")));
        assert_eq!(read_at(&event, "sender.person.display_name.quick()", &[]), Read::Value(text("JD")));
    }

    #[test]
    fn an_owner_the_message_leaves_out_is_looked_up_by_the_object() {
        let event = objects(Some(object_id()), Uuid::nil(), false);
        let owner = Lookup::Owner(object_id());
        assert_eq!(read_at(&event, "sender.owner.ready()", &[]), Read::Value(Value::Bool(false)));
        assert_eq!(read_at(&event, "sender.person.ready()", &[]), Read::Value(Value::Bool(false)));
        assert_eq!(
            read_at(&event, "sender.owner", &[]),
            Read::Needs {
                lookup: owner,
                must: false
            }
        );
        assert_eq!(
            read_at(&event, "sender.person", &[]),
            Read::Needs {
                lookup: owner,
                must: false
            }
        );
        // Through the owner to its name: the owner first, then the name.
        let jane_owns = Found::Owner(Owner::Avatar(Avatar::new(jane(), "", None)));
        let owned = [(owner, Ok(jane_owns.clone()))];
        assert_eq!(
            read_at(&event, "sender.owner.name", &owned),
            Read::Needs {
                lookup: Lookup::Names(jane()),
                must: false
            }
        );
        let named = [(owner, Ok(jane_owns)), (Lookup::Names(jane()), Ok(names("Jane Doe", "JD")))];
        assert_eq!(read_at(&event, "sender.owner.name", &named), Read::Value(text("Jane Doe")));
        assert_eq!(read_at(&event, "sender.person.uuid", &named), Read::Value(Value::Uuid(jane())));
        assert_eq!(
            read_at(&event, "sender.owner.Avatar.uuid", &named),
            Read::Value(Value::Uuid(jane()))
        );
        // Read as it is, the owner is absent, and so is its name.
        assert_eq!(read_at(&event, "sender.owner.quick().name", &named), Read::Value(Value::Absent));
        // A group that owns it is no person.
        let group_owns = [(owner, Ok(Found::Owner(Owner::Group(Group::new(builders(), "")))))];
        assert_eq!(read_at(&event, "sender.person", &group_owns), Read::Value(Value::Absent));
        assert!(matches!(read_at(&event, "sender.owner", &group_owns), Read::Value(Value::Record(record)) if record.ty == Type::Group));
        assert_eq!(
            read_at(&event, "sender.owner.name", &group_owns),
            Read::Needs {
                lookup: Lookup::Group(builders()),
                must: false
            }
        );
    }

    #[test]
    fn an_object_without_a_uuid_has_no_lookup_for_its_owner() {
        let event = objects(None, Uuid::nil(), false);
        assert_eq!(read_at(&event, "sender.owner", &[]), Read::Value(Value::Absent));
        assert_eq!(read_at(&event, "sender.person", &[]), Read::Value(Value::Absent));
        assert_eq!(read_at(&event, "sender.owner.must()", &[]), Read::Must);
        assert_eq!(read_at(&event, "sender.owner.ready()", &[]), Read::Value(Value::Bool(false)));
    }

    #[test]
    fn an_owner_the_message_names_is_ready() {
        let event = objects(Some(object_id()), jane(), false);
        assert_eq!(read_at(&event, "sender.owner.ready()", &[]), Read::Value(Value::Bool(true)));
        assert_eq!(read_at(&event, "sender.person.uuid", &[]), Read::Value(Value::Uuid(jane())));
        assert_eq!(read_at(&event, "sender.person.ready()", &[]), Read::Value(Value::Bool(true)));
        // An avatar's person is the avatar, and the grid's is none.
        assert_eq!(read_at(&janes("hi"), "sender.person.ready()", &[]), Read::Value(Value::Bool(true)));
        let system = im_of_system("hello");
        assert_eq!(read_at(&system, "sender.person", &[]), Read::Value(Value::Absent));
    }

    #[test]
    fn a_person_that_is_none_is_ready_with_null() {
        // Scenario "Object of a group": null, and ready.
        let deeded = objects(Some(object_id()), builders(), true);
        let system = im_of_system("hello");
        let request = Event::Request(carried(ball_of(perms::Owner::Group(builders())), script(0x10, None)));
        for event in [&deeded, &system, &request] {
            assert_eq!(
                read_at(event, "sender.person.ready()", &[]),
                Read::Value(Value::Bool(true)),
                "{}",
                event.name()
            );
            assert_eq!(read_at(event, "sender.person.quick()", &[]), Read::Value(Value::Absent));
            assert_eq!(read_at(event, "sender.person", &[]), Read::Value(Value::Absent));
            // `must()` gives the null it is ready with.
            assert_eq!(read_at(event, "sender.person.must()", &[]), Read::Value(Value::Absent));
            let pending = Value::Record(event.record()).pending();
            assert!(!pending.iter().any(|lookup| matches!(lookup, Lookup::Owner(_))), "{pending:?}");
        }
    }

    #[test]
    fn a_person_not_known_is_not_ready() {
        // An object without a UUID: no lookup can give its person.
        let event = objects(None, Uuid::nil(), false);
        assert_eq!(read_at(&event, "sender.person.ready()", &[]), Read::Value(Value::Bool(false)));
        assert_eq!(read_at(&event, "sender.person.must()", &[]), Read::Must);
        // Scenario "A person the grid did not give": the owner's lookup
        // fails, and the person is null and not ready.
        let event = objects(Some(object_id()), Uuid::nil(), false);
        let owner = Lookup::Owner(object_id());
        let failed = [(owner, Err("the grid did not answer within 5s".to_string()))];
        assert_eq!(read_at(&event, "sender.person.get()", &failed), Read::Value(Value::Absent));
        assert_eq!(read_at(&event, "sender.person.must()", &failed), Read::Must);
        assert_eq!(read_at(&event, "sender.person.ready()", &failed), Read::Value(Value::Bool(false)));
        // Looked up as a group's: null, which `must()` gives; still not
        // ready, as nothing the event fired with says so.
        let group_owns = [(owner, Ok(Found::Owner(Owner::Group(Group::new(builders(), "")))))];
        assert_eq!(read_at(&event, "sender.person.must()", &group_owns), Read::Value(Value::Absent));
        assert_eq!(
            read_at(&event, "sender.person.ready()", &group_owns),
            Read::Value(Value::Bool(false))
        );
        // The owner itself is a `lazy<Avatar | Group>`: `must()` ends the
        // firing where its lookup failed, as before.
        assert_eq!(read_at(&event, "sender.owner.must()", &failed), Read::Must);
    }

    fn im_of_system(text: &str) -> Event {
        let source = Source::System {
            name: "Second Life".to_string(),
        };
        im(&message(source, text), &nobody, 1)
    }

    #[test]
    fn a_request_carries_the_owner_it_waited_for() {
        let carried = carried(ball_of(janes_owner()), script(0x10, None));
        let event = Event::Request(carried);
        assert_eq!(read_at(&event, "sender.owner.ready()", &[]), Read::Value(Value::Bool(true)));
        assert_eq!(read_at(&event, "sender.person.ready()", &[]), Read::Value(Value::Bool(true)));
        assert_eq!(read_at(&event, "sender.person.uuid", &[]), Read::Value(Value::Uuid(jane())));
    }

    #[test]
    fn a_payer_whose_names_are_not_known_has_a_lazy_name() {
        let mut paid = paid_by_jane(50);
        paid.avatar_name = String::new();
        paid.display_name = String::new();
        let event = money_of(&paid);
        assert_eq!(read_at(&event, "party.name.ready()", &[]), Read::Value(Value::Bool(false)));
        let answered = [(Lookup::Names(jane()), Ok(names("Jane Doe", "JD")))];
        assert_eq!(read_at(&event, "party.name.get()", &answered), Read::Value(text("Jane Doe")));
        assert_eq!(read_at(&event, "party.Avatar.display_name", &answered), Read::Value(text("JD")));
    }

    #[test]
    fn a_group_and_an_experience_name_are_looked_up_by_their_uuid() {
        let invited = Event::Request(request(&invitation(Some(jane()), None, 0), &[], &nobody));
        assert_eq!(
            read_at(&invited, "group.name", &[]),
            Read::Needs {
                lookup: Lookup::Group(builders()),
                must: false
            }
        );
        let named = [(Lookup::Group(builders()), Ok(Found::Name("Builders".to_string())))];
        assert_eq!(read_at(&invited, "group.name", &named), Read::Value(text("Builders")));
        let asked = Event::Request(carried(ball_of(janes_owner()), script(0x10, Some(""))));
        assert_eq!(
            read_at(&asked, "experience.name", &[]),
            Read::Needs {
                lookup: Lookup::Experience(realms()),
                must: false
            }
        );
        let asked = Event::Request(carried(ball_of(janes_owner()), script(0x10, Some("Realms"))));
        assert_eq!(read_at(&asked, "experience.name.ready()", &[]), Read::Value(Value::Bool(true)));
    }

    // -------------------------------------------------- the time of day

    /// 2026-12-08 23:30:00 UTC, a Tuesday.
    const TUESDAY_NIGHT: u64 = 1_796_772_600;

    #[test]
    fn a_local_time_and_a_weekday_are_named_as_written() {
        assert_eq!(Type::LocalTime.name(), "localtime");
        assert_eq!(Type::Weekday.name(), "Weekday");
        assert_eq!(Type::Weekday.names(), Some(&["mon", "tue", "wed", "thu", "fri", "sat", "sun"][..]));
        let fields: Vec<(&str, Type)> = Type::LocalTime.fields().iter().map(|field| (field.name, field.ty)).collect();
        assert_eq!(
            fields,
            [
                ("year", Type::Int),
                ("month", Type::Int),
                ("day", Type::Int),
                ("hour", Type::Int),
                ("minute", Type::Int),
                ("second", Type::Int),
                ("weekday", Type::Weekday),
            ]
        );
        for ty in [Type::LocalTime, Type::Weekday] {
            let variable = ty == Type::Weekday;
            assert_eq!(Type::variable(ty.name()).is_ok(), variable, "{ty}");
        }
        assert!(!Type::LocalTime.comparable());
        assert!(Type::Weekday.comparable());
        assert!(!Type::Weekday.ordered() && !Type::LocalTime.ordered());
    }

    #[test]
    fn a_weekday_is_read_by_its_name() {
        assert_eq!(read(Type::Weekday, "sat"), Ok(Value::Enum(Type::Weekday, "sat")));
        let error = read(Type::Weekday, "saturday").unwrap_err();
        assert!(error.contains("`saturday`") && error.contains("`Weekday`"), "{error}");
        assert!(read(Type::LocalTime, "2026-12-08").unwrap_err().contains("no written form"));
    }

    #[test]
    fn two_weekdays_are_equal_or_not_and_have_no_order() {
        let (sat, sun) = (Value::Enum(Type::Weekday, "sat"), Value::Enum(Type::Weekday, "sun"));
        assert_eq!(equal(&sat, &sat), Some(true));
        assert_eq!(equal(&sat, &sun), Some(false));
        assert_eq!(order(&sat, &sun), None);
    }

    #[test]
    fn a_weekday_has_a_key_and_a_local_time_none() {
        assert_eq!(key(&Value::Enum(Type::Weekday, "mon")), Some(Key::Enum("mon")));
        assert_eq!(read_key(Type::Weekday, "mon"), Ok(Key::Enum("mon")));
        let shown = zones::local_time("UTC", TUESDAY_NIGHT).unwrap();
        assert_eq!(key(&Value::local_time(shown)), None);
    }

    #[test]
    fn a_zone_after_a_time_gives_a_local_time() {
        assert_eq!(ty("timer", "time.zone(UTC)"), Ok(Type::LocalTime));
        assert_eq!(ty("timer", "time.zone(+01:00).hour"), Ok(Type::Int));
        assert_eq!(ty("timer", "time.zone(SLT).weekday"), Ok(Type::Weekday));
        assert_eq!(ty("im", "sent_at.zone(UTC).day"), Ok(Type::Int));
    }

    #[test]
    fn a_zone_after_anything_but_a_time_is_refused() {
        let error = ty("im", "text.zone(UTC).hour").unwrap_err();
        assert!(error.contains("`string`") && error.contains("`time`"), "{error}");
        let error = ty("timer", "time.zone(UTC).zone(SLT).hour").unwrap_err();
        assert!(error.contains("`localtime`") && error.contains("`time`"), "{error}");
    }

    #[test]
    fn a_time_has_no_parts_of_its_own() {
        let error = ty("timer", "time.hour").unwrap_err();
        assert!(error.contains("a `time` has no `hour`") && error.contains("`zone()`"), "{error}");
        assert!(error.contains("`$ev.time.zone(UTC).hour`"), "{error}");
    }

    #[test]
    fn after_a_part_nothing_follows() {
        let error = ty("timer", "time.zone(UTC).week").unwrap_err();
        assert!(error.contains("`week`") && error.contains("`localtime`"), "{error}");
        let error = ty("timer", "time.zone(UTC).hour.minute").unwrap_err();
        assert!(error.contains("`minute`"), "{error}");
        let error = ty("timer", "time.zone(UTC).quick()").unwrap_err();
        assert!(error.contains("`quick()`"), "{error}");
    }

    #[test]
    fn the_parts_are_read_off_the_moment() {
        let timer = Event::Timer { time: TUESDAY_NIGHT };
        assert_eq!(at(&timer, "time.zone(+01:00).hour"), Value::Int(0));
        assert_eq!(at(&timer, "time.zone(+01:00).day"), Value::Int(9));
        assert_eq!(at(&timer, "time.zone(+01:00).weekday"), Value::Enum(Type::Weekday, "wed"));
        assert_eq!(at(&timer, "time.zone(UTC).weekday"), Value::Enum(Type::Weekday, "tue"));
        let whole = at(&timer, "time.zone(UTC)");
        assert!(matches!(&whole, Value::Record(record) if record.ty == Type::LocalTime), "{whole:?}");
    }

    #[test]
    fn an_absent_moment_has_no_parts() {
        let source = Source::Avatar {
            id: jane(),
            name: "Jane Doe".to_string(),
        };
        let event = im(&message(source, "now"), &nobody, TUESDAY_NIGHT);
        assert_eq!(at(&event, "sent_at.zone(UTC)"), Value::Absent);
        assert_eq!(at(&event, "sent_at.zone(UTC).hour"), Value::Absent);
        // A zone off what is no `time` is absent too.
        assert_eq!(at(&event, "text.zone(UTC).hour"), Value::Absent);
    }

    #[test]
    fn a_zone_step_is_no_method() {
        assert!(!step("zone(UTC)").is_method());
        assert!(!step("zone(+01:00)").is_method());
        assert_eq!(step("zone(UTC)"), Step::Zone("UTC".to_string()));
        assert_eq!(step("zone(UTC)").to_string(), "zone(UTC)");
        assert_eq!(step("hour"), Step::field("hour"));
    }

    // -------------------------------------------------- into<T>()

    #[test]
    fn the_casts_are_typed_by_the_table() {
        let casts = [
            (Type::Int, Type::Float),
            (Type::Float, Type::Int),
            (Type::Amount, Type::Int),
            (Type::Int, Type::Amount),
            (Type::Int, Type::String),
            (Type::Float, Type::String),
            (Type::Amount, Type::String),
            (Type::Uuid, Type::String),
            (Type::Duration, Type::String),
            (Type::String, Type::Int),
            (Type::String, Type::Float),
            (Type::String, Type::Uuid),
        ];
        for (from, to) in casts {
            assert_eq!(cast_of(from, to), Ok(to), "{from} into {to}");
        }
        // A lazy value is cast as its `T`.
        assert_eq!(cast_of(LAZY_STRING, Type::Int), Ok(Type::Int));
        // The directions the table does not have.
        for (from, to) in [(Type::Float, Type::Amount), (Type::Uuid, Type::Int), (Type::Duration, Type::Int)] {
            assert!(cast_of(from, to).is_err(), "{from} into {to}");
        }
    }

    #[test]
    fn a_cast_the_table_does_not_have_is_refused() {
        // A type into itself.
        let error = cast_of(Type::Amount, Type::Amount).unwrap_err();
        assert!(error.starts_with("there is no cast of an `amount` into an `amount`"), "{error}");
        assert!(error.contains("it is an `amount` already") && error.contains(CAST_NAMES), "{error}");
        // A record.
        let error = cast_of(Type::Avatar, Type::String).unwrap_err();
        assert!(
            error.contains("an `Avatar` into a `string`") && error.contains(CAST_NAMES),
            "{error}"
        );
        // A list and a set.
        let error = cast_of(Type::List(&Type::String), Type::String).unwrap_err();
        assert!(error.contains("`list<string>`"), "{error}");
        let error = cast_of(Type::Set(&Type::Avatar), Type::String).unwrap_err();
        assert!(error.contains("`set<Avatar>`") && error.contains("`string`"), "{error}");
        // A cast that needs a lookup the bot does not make.
        let error = cast_of(Type::String, Type::Experience).unwrap_err();
        assert!(error.contains("a `string` into an `Experience`"), "{error}");
        // The object nearby is one it makes.
        assert_eq!(cast_of(Type::String, Type::Object), Ok(Type::Object));
        assert_eq!(cast_of(Type::Uuid, Type::Object), Ok(Type::Object));
        // From what is no value to cast.
        assert!(cast_of(Type::Bool, Type::String).is_err());
    }

    #[test]
    fn a_cast_type_is_named_as_a_type_is() {
        for name in [
            "int",
            "float",
            "amount",
            "string",
            "uuid",
            "duration",
            "Avatar",
            "bool",
            "localtime",
            "set<Avatar>",
        ] {
            assert_eq!(cast_type(name).map(Type::name), Some(name), "{name}");
        }
        for name in ["number", "integer", "", "list<Vector>"] {
            assert_eq!(cast_type(name), None, "{name}");
        }
    }

    #[test]
    fn numbers_cast_into_each_other() {
        assert_eq!(Value::Int(25).cast(Type::Float), Value::Float(25.0));
        assert_eq!(Value::Int(-3).cast(Type::Float), Value::Float(-3.0));
        // Past what an `f32` holds exactly, the nearest.
        assert_eq!(Value::Int(16_777_217).cast(Type::Float), Value::Float(16_777_216.0));
        // A `float` towards zero.
        assert_eq!(Value::Float(25.9).cast(Type::Int), Value::Int(25));
        assert_eq!(Value::Float(-0.5).cast(Type::Int), Value::Int(0));
        assert_eq!(Value::Float(-25.9).cast(Type::Int), Value::Int(-25));
        assert_eq!(Value::Float(100.0).cast(Type::Int), Value::Int(100));
        // No number, and one beyond an `i64`.
        for number in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e19, -1e19, 9.223_372e18] {
            assert_eq!(Value::Float(number).cast(Type::Int), Value::Absent, "{number}");
        }
        assert_eq!(Value::Float(-9.223_372e18).cast(Type::Int), Value::Int(i64::MIN));
        // A sum and an `int`.
        assert_eq!(Value::Amount(250).cast(Type::Int), Value::Int(250));
        assert_eq!(Value::Amount(MAX_AMOUNT).cast(Type::Int), Value::Int(2_147_483_647));
        assert_eq!(Value::Int(-1).cast(Type::Amount), Value::Absent);
        assert_eq!(Value::Int(0).cast(Type::Amount), Value::Amount(0));
        assert_eq!(Value::Int(2_147_483_647).cast(Type::Amount), Value::Amount(2_147_483_647));
        assert_eq!(Value::Int(2_147_483_648).cast(Type::Amount), Value::Absent);
    }

    #[test]
    fn a_value_as_text_is_what_show_writes() {
        let values = [
            Value::Int(-3),
            Value::Float(100.5),
            Value::Float(25.0),
            Value::Amount(250),
            Value::Uuid(jane()),
            Value::Duration(Duration::from_secs(90 * 60)),
        ];
        for value in values {
            assert_eq!(value.cast(Type::String), Value::Text(value.show()), "{value:?}");
        }
        assert_eq!(Value::Int(-3).cast(Type::String), text("-3"));
        assert_eq!(Value::Float(100.5).cast(Type::String), text("100.5"));
        assert_eq!(Value::Float(25.0).cast(Type::String), text("25"));
        assert_eq!(Value::Uuid(jane()).cast(Type::String), text(&jane().to_string()));
        assert_eq!(jane().to_string().len(), 36);
    }

    #[test]
    fn a_text_is_read_as_a_word_written_out() {
        assert_eq!(text("21").cast(Type::Int), Value::Int(21));
        assert_eq!(text("-7").cast(Type::Int), Value::Int(-7));
        assert_eq!(text("-0.5").cast(Type::Float), Value::Float(-0.5));
        assert_eq!(text(&jane().to_string()).cast(Type::Uuid), Value::Uuid(jane()));
        for word in ["hello", "1e3", " 5", "5 apples", "", "2.5"] {
            assert_eq!(text(word).cast(Type::Int), Value::Absent, "{word}");
        }
        for word in ["hello", "1e3", " 5", "5 apples", "NaN", "inf"] {
            assert_eq!(text(word).cast(Type::Float), Value::Absent, "{word}");
        }
        assert_eq!(text("hello").cast(Type::Uuid), Value::Absent);
        // As `read` reads it, and null where that refuses.
        for (ty, word) in [(Type::Int, "42"), (Type::Float, "25"), (Type::Int, "x")] {
            assert_eq!(text(word).cast(ty), read(ty, word).unwrap_or(Value::Absent), "{word}");
        }
    }

    #[test]
    fn the_cast_of_an_absent_value_is_absent() {
        for ty in [Type::Int, Type::Float, Type::Amount, Type::String, Type::Uuid] {
            assert_eq!(Value::Absent.cast(ty), Value::Absent, "{ty}");
        }
    }

    #[test]
    fn a_cast_follows_a_value_and_gives_its_type() {
        assert_eq!(ty("im", "text.into<int>()"), Ok(Type::Int));
        assert_eq!(ty("im", "text.lower().into<float>()"), Ok(Type::Float));
        assert_eq!(ty("im:avatar", "sender.uuid.into<string>().lower()"), Ok(Type::String));
        assert_eq!(ty("im:avatar", "sender.display_name.into<int>()"), Ok(Type::Int));
        assert_eq!(ty("im:avatar", "sender.display_name.get().into<int>()"), Ok(Type::Int));
        assert_eq!(ty("request:script", "permissions.count().into<string>()"), Ok(Type::String));
        assert_eq!(ty("timer", "time.zone(UTC).hour.into<float>()"), Ok(Type::Float));
        assert_eq!(
            ty("money:received", "amount.into<int>().into<float>().into<string>()"),
            Ok(Type::String)
        );
        assert_eq!(own(&path("state.position.z.into<int>()")), Ok(Type::Int));
        // What follows a cast is what follows its type.
        let error = ty("money", "amount.into<int>().x").unwrap_err();
        assert!(error.contains("an `int` has no fields"), "{error}");
        let error = ty("timer", "time.zone(UTC).hour.minute").unwrap_err();
        assert!(
            error.contains("`minute`") && error.contains("nothing follows a part but `into<T>()`"),
            "{error}"
        );
        let error = ty("money", "amount.into<amount>()").unwrap_err();
        assert!(error.contains("it is an `amount` already"), "{error}");
        let error = ty("im:avatar", "sender.into<string>()").unwrap_err();
        assert!(error.contains("an `Avatar` into a `string`"), "{error}");
        // Nothing follows `ready()`.
        let error = ty("im:avatar", "sender.display_name.ready().into<string>()").unwrap_err();
        assert!(error.contains("nothing follows `ready()`"), "{error}");
        // `into<T>()` is a step of its own, shown as written.
        assert_eq!(step("into<int>()"), Step::Into(Type::Int));
        assert_eq!(
            show_path(&path("amount.into<int>().into<string>()")),
            "amount.into<int>().into<string>()"
        );
        assert!(METHOD_NAMES.contains("`into<T>()`"));
    }

    #[test]
    fn a_cast_maps_the_value_at_hand() {
        let event = janes("21");
        assert_eq!(read_at(&event, "text.into<int>()", &[]), Read::Value(Value::Int(21)));
        assert_eq!(read_at(&janes("hello"), "text.into<int>()", &[]), Read::Value(Value::Absent));
        assert_eq!(read_at(&event, "text.into<int>().into<string>()", &[]), Read::Value(text("21")));
        // A lazy value is read first as `get()` reads it.
        assert_eq!(
            read_at(&event, "sender.display_name.into<int>()", &[]),
            Read::Needs {
                lookup: Lookup::Names(jane()),
                must: false
            }
        );
        let failed = [(Lookup::Names(jane()), Err("no answer".to_string()))];
        assert_eq!(
            read_at(&event, "sender.display_name.into<int>()", &failed),
            Read::Value(Value::Absent)
        );
        let timer = Event::Timer { time: TUESDAY_NIGHT };
        assert_eq!(at(&timer, "time.zone(UTC).hour.into<string>()"), text("23"));
    }

    // ------------------------------------------------ an avatar by name

    #[test]
    fn a_name_of_63_bytes_is_held_and_read_back() {
        let first = "a".repeat(31);
        let last = "b".repeat(31);
        let longest = format!("{first} {last}");
        assert_eq!(longest.len(), MAX_AVATAR_NAME);
        let held = AvatarName::new(&longest).expect("the longest name");
        assert_eq!(held.as_str(), longest);
        assert!(!held.is_none());
        // Read as a command reads it, whatever the case.
        assert_eq!(AvatarName::of(&format!("{} {}", first.to_uppercase(), last)).as_str(), longest);
        assert_eq!(AvatarName::of("Jane.Doe").as_str(), "jane doe");
        assert_eq!(AvatarName::of("SitBot").as_str(), "sitbot resident");
        // Whole characters, and shown as the text.
        let accented = AvatarName::of("Jöhn Röe");
        assert_eq!(accented.as_str(), "jöhn röe");
        assert_eq!(format!("{accented} {accented:?}"), "jöhn röe \"jöhn röe\"");
    }

    #[test]
    fn a_name_of_64_bytes_is_refused() {
        let longer = format!("{} {}", "a".repeat(31), "b".repeat(32));
        assert_eq!(longer.len(), MAX_AVATAR_NAME + 1);
        assert_eq!(AvatarName::new(&longer), None);
        // A text that is no name, or too long a one, is the name of no
        // avatar.
        for text in [longer.as_str(), "three words here", "", "   "] {
            assert!(AvatarName::of(text).is_none(), "{text:?}");
            assert_eq!(AvatarName::of(text), AvatarName::NONE);
        }
    }

    #[test]
    fn two_lookups_of_one_name_are_equal_and_hash_alike() {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let hash = |lookup: &Lookup| {
            let mut hasher = DefaultHasher::new();
            lookup.hash(&mut hasher);
            hasher.finish()
        };
        let one = Lookup::Avatar(AvatarName::of("Jane Doe"));
        let other = Lookup::Avatar(AvatarName::of("jane.doe"));
        assert_eq!(one, other);
        assert_eq!(hash(&one), hash(&other));
        // Another name is another lookup, and a copy is the same.
        let copied = one;
        assert_eq!(copied, one);
        assert_ne!(one, Lookup::Avatar(AvatarName::of("Jane Do")));
        assert!(!one.is_list());
        // The outcome of one is the outcome of the other.
        let mut outcomes: HashMap<Lookup, Outcome> = HashMap::new();
        outcomes.insert(one, Ok(Found::Avatar(Avatar::new(jane(), "Jane Doe", None))));
        assert!(outcomes.contains_key(&other));
        // What it finds is no field's value.
        let found = Found::Avatar(Avatar::new(jane(), "Jane Doe", None));
        assert_eq!(found.pick(Pick::Legacy), Value::Absent);
    }

    // ------------------------------------------------- a group by name

    #[test]
    fn a_group_name_of_35_bytes_is_held_in_lower_case() {
        let longest = format!("Builders {}", "X".repeat(MAX_GROUP_NAME - 9));
        assert_eq!(longest.len(), MAX_GROUP_NAME);
        let held = GroupName::of(&longest);
        assert!(!held.is_none());
        assert_eq!(held.as_str(), longest.to_lowercase());
        assert!(held.is(&longest) && held.is(&longest.to_uppercase()));
        assert!(!held.is("Builders"));
        // Shown as the text.
        let builders = GroupName::of("Builders");
        assert_eq!(format!("{builders} {builders:?}"), "builders \"builders\"");
    }

    #[test]
    fn a_group_name_of_36_bytes_or_none_is_the_empty_name() {
        let longer = "B".repeat(MAX_GROUP_NAME + 1);
        let forty = "a".repeat(40);
        for text in [longer.as_str(), forty.as_str(), "", "   "] {
            assert!(GroupName::of(text).is_none(), "{text:?}");
            assert_eq!(GroupName::of(text), GroupName::NONE);
        }
        // The empty name is no group's.
        assert!(!GroupName::NONE.is(""));
    }

    #[test]
    fn the_blanks_around_a_group_name_are_left_out() {
        assert_eq!(GroupName::of("  Night Owls \t").as_str(), "night owls");
        assert_eq!(GroupName::of("  Night Owls  "), GroupName::of("NIGHT OWLS"));
        // Blanks inside it are kept, and the blanks around it do not
        // count towards its length.
        assert_ne!(GroupName::of("Night  Owls"), GroupName::of("Night Owls"));
        let padded = format!("  {}  ", "b".repeat(MAX_GROUP_NAME));
        assert_eq!(GroupName::of(&padded).as_str(), "b".repeat(MAX_GROUP_NAME));
        assert!(GroupName::of("night owls").is(" Night Owls "));
    }

    #[test]
    fn a_group_name_whose_lower_case_is_longer_is_held() {
        // `İ` has two bytes, and three in lower case.
        let name = format!("{}X", "İ".repeat(17));
        assert_eq!(name.len(), MAX_GROUP_NAME);
        let lower = name.to_lowercase();
        assert!(lower.len() > MAX_GROUP_NAME, "{}", lower.len());
        let held = GroupName::of(&name);
        assert_eq!(held.as_str(), lower);
        assert!(held.is(&name));
    }

    #[test]
    fn two_lookups_of_one_group_name_are_equal_and_hash_alike() {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let hash = |lookup: &Lookup| {
            let mut hasher = DefaultHasher::new();
            lookup.hash(&mut hasher);
            hasher.finish()
        };
        let one = Lookup::GroupNamed(GroupName::of("Builders"));
        let other = Lookup::GroupNamed(GroupName::of(" BUILDERS "));
        assert_eq!(one, other);
        assert_eq!(hash(&one), hash(&other));
        let copied = one;
        assert_eq!(copied, one);
        assert_ne!(one, Lookup::GroupNamed(GroupName::of("Builder")));
        assert!(!one.is_list());
        // A group's name is not an avatar's.
        assert_ne!(one, Lookup::Avatar(AvatarName::of("builders")));
        let mut outcomes: HashMap<Lookup, Outcome> = HashMap::new();
        let builders = Group::new(Uuid::from_bytes([0xB1; 16]), "Builders");
        outcomes.insert(one, Ok(Found::Group(builders.clone())));
        assert!(outcomes.contains_key(&other));
        // What it finds is no field's value.
        assert_eq!(Found::Group(builders).pick(Pick::Name), Value::Absent);
    }

    // ------------------------------------------ placement and distance

    fn bench() -> Uuid {
        Uuid::from_bytes([0xbe; 16])
    }

    fn in_world(distance: f32) -> Described {
        Described {
            placement: Placement::InWorld,
            distance,
        }
    }

    #[test]
    fn placement_and_distance_of_an_object_of_an_event_are_looked_up() {
        // An object of an event carries nothing described: both fields are
        // not ready, and are looked up by its UUID.
        let event = objects(Some(bench()), jane(), false);
        assert_eq!(at(&event, "sender.placement.quick()"), Value::Absent);
        assert_eq!(at(&event, "sender.distance.quick()"), Value::Absent);
        assert_eq!(at(&event, "sender.distance.ready()"), Value::Bool(false));
        for field in ["sender.placement", "sender.distance", "sender.placement.get()"] {
            assert_eq!(
                read_at(&event, field, &[]),
                Read::Needs {
                    lookup: Lookup::Object(bench()),
                    must: false
                },
                "{field}"
            );
        }
        assert_eq!(
            read_at(&event, "sender.distance.must()", &[]),
            Read::Needs {
                lookup: Lookup::Object(bench()),
                must: true
            }
        );
        let pending = Value::Record(event.record()).pending();
        assert!(pending.contains(&Lookup::Object(bench())), "{pending:?}");
        // What the lookup found gives both.
        let found = [(Lookup::Object(bench()), Ok(Found::Described(in_world(3.25))))];
        assert_eq!(
            read_at(&event, "sender.placement", &found),
            Read::Value(Value::Enum(Type::Placement, "in_world"))
        );
        assert_eq!(read_at(&event, "sender.distance", &found), Read::Value(Value::Float(3.25)));
        // A failed one gives neither, and `must()` turns the event away.
        let failed = [(Lookup::Object(bench()), Err("not around".to_string()))];
        assert_eq!(read_at(&event, "sender.placement", &failed), Read::Value(Value::Absent));
        assert_eq!(read_at(&event, "sender.distance", &failed), Read::Value(Value::Absent));
        assert_eq!(read_at(&event, "sender.distance.must()", &failed), Read::Must);
    }

    #[test]
    fn an_object_that_carries_what_is_described_has_both_ready() {
        let hud = Described {
            placement: Placement::Hud,
            distance: 0.0,
        };
        let object = Value::object(Some(bench()), "Radio", Value::Absent, "", Some(hud));
        assert_eq!(reading(&object, "placement"), Read::Value(Value::Enum(Type::Placement, "hud")));
        assert_eq!(reading(&object, "distance"), Read::Value(Value::Float(0.0)));
        assert_eq!(reading(&object, "distance.ready()"), Read::Value(Value::Bool(true)));
        // Its owner is as the simulator gave it: none, and not looked up.
        assert_eq!(object.pending(), []);
        assert_eq!(reading(&object, "owner"), Read::Value(Value::Absent));
        assert_eq!(reading(&object, "owner.ready()"), Read::Value(Value::Bool(true)));
        let carried = Object {
            uuid: Some(bench()),
            name: "Bench".to_string(),
            owner: None,
            claimed_owner: None,
            described: Some(in_world(12.5)),
        };
        assert_eq!(carried.value().at(&path("distance")), Value::Float(12.5));
        assert_eq!(carried.value().at(&path("placement")), Value::Enum(Type::Placement, "in_world"));
        // Each placement of the session but the unknown one is a word.
        use russel_protocol::session::Placement as Told;
        let told = [Told::Hud, Told::Worn, Told::WornBy(jane()), Told::InWorld, Told::Unknown];
        let words: Vec<Option<&str>> = told.iter().map(|told| Placement::of(told).map(Placement::name)).collect();
        assert_eq!(words, [Some("hud"), Some("worn"), Some("worn_by"), Some("in_world"), None]);
    }

    #[test]
    fn an_object_without_a_uuid_has_neither_field() {
        // Scenario "An object that does not say which it is".
        let event = objects(None, jane(), false);
        assert_eq!(read_at(&event, "sender.placement", &[]), Read::Value(Value::Absent));
        assert_eq!(read_at(&event, "sender.distance", &[]), Read::Value(Value::Absent));
        let pending = Value::Record(event.record()).pending();
        assert!(!pending.iter().any(|lookup| matches!(lookup, Lookup::Object(_))), "{pending:?}");
        // The fields are still the type's: `enable` takes them.
        assert_eq!(ty("im:object", "sender.placement"), Ok(Type::Placement));
        assert_eq!(ty("im:object", "sender.distance"), Ok(Type::Float));
    }

    #[test]
    fn a_placement_is_one_of_four_words() {
        for word in ["hud", "worn", "worn_by", "in_world"] {
            assert_eq!(read(Type::Placement, word), Ok(Value::Enum(Type::Placement, word)));
        }
        let error = read(Type::Placement, "floating").unwrap_err();
        for name in ["`floating`", "`Placement`", "`hud`", "`worn`", "`worn_by`", "`in_world`"] {
            assert!(error.contains(name), "{name}: {error}");
        }
        assert!(Type::Placement.comparable() && !Type::Placement.ordered());
        let hud = Value::Enum(Type::Placement, "hud");
        assert_eq!(equal(&hud, &read(Type::Placement, "hud").unwrap()), Some(true));
        assert_eq!(equal(&hud, &read(Type::Placement, "worn").unwrap()), Some(false));
        assert_eq!(key(&hud), Some(Key::Enum("hud")));
    }

    #[test]
    fn a_reach_is_the_regions_a_distance_or_none() {
        assert_eq!(Reach::of(0).within(), Within::Region);
        assert_eq!(Reach::of(1).within(), Within::Metres(1));
        assert_eq!(Reach::of(1024).within(), Within::Metres(1024));
        assert_eq!(Reach::of(1025).within(), Within::Nowhere);
        assert_eq!(Reach::of(u16::MAX), Reach::NONE);
        assert_eq!(Reach::REGION, Reach::of(0));
        // Written out, a distance is from 1 to 1024 metres: 0 is none.
        assert_eq!(Reach::metres(64).within(), Within::Metres(64));
        for metres in [0, -5, 1025, 70_000] {
            assert_eq!(Reach::metres(metres), Reach::NONE, "{metres}");
        }
        assert!(Lookup::Objects(Reach::REGION).is_list() && Lookup::Objects(Reach::metres(10)).is_list());
        assert!(!Lookup::Object(bench()).is_list());
        assert!(Lookup::Object(bench()).is_of_objects() && Lookup::Objects(Reach::REGION).is_of_objects());
        assert!(!Lookup::Nearby.is_of_objects() && !Lookup::Owner(bench()).is_of_objects());
        let named = Lookup::ObjectNamed(ObjectName::of("Bench"), Reach::metres(10));
        let of = Lookup::ObjectOf(bench(), Reach::REGION);
        assert!(!named.is_list() && !of.is_list());
        assert!(named.is_of_objects() && of.is_of_objects());
        assert!(!Lookup::Avatar(AvatarName::of("bench")).is_of_objects());
    }

    #[test]
    fn two_lookups_of_one_reach_are_equal_and_hash_alike() {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let hash = |lookup: &Lookup| {
            let mut hasher = DefaultHasher::new();
            lookup.hash(&mut hasher);
            hasher.finish()
        };
        let one = Lookup::Objects(Reach::metres(96));
        let other = Lookup::Objects(Reach::of(96));
        assert_eq!(one, other);
        assert_eq!(hash(&one), hash(&other));
        assert_ne!(one, Lookup::Objects(Reach::metres(97)));
        assert_ne!(Lookup::Objects(Reach::REGION), Lookup::Objects(Reach::NONE));
        assert_eq!(Lookup::Object(bench()), Lookup::Object(bench()));
        assert_eq!(hash(&Lookup::Object(bench())), hash(&Lookup::Object(bench())));
    }

    #[test]
    fn the_objects_nearby_have_the_time_of_a_scan_and_every_other_lookup_five_seconds() {
        assert_eq!(Lookup::Objects(Reach::REGION).limit(), commands::SCAN_LIMIT);
        assert_eq!(Lookup::Objects(Reach::metres(10)).limit(), Duration::from_secs(30));
        let named = Lookup::ObjectNamed(ObjectName::of("Bench"), Reach::REGION);
        assert_eq!(named.limit(), Duration::from_secs(30));
        assert_eq!(Lookup::ObjectOf(bench(), Reach::metres(10)).limit(), Duration::from_secs(30));
        for lookup in [
            Lookup::Object(bench()),
            Lookup::Nearby,
            Lookup::Names(jane()),
            Lookup::Owner(bench()),
        ] {
            assert_eq!(lookup.limit(), Duration::from_secs(5), "{lookup:?}");
        }
    }

    // ------------------------------------------ an object nearby by a name

    #[test]
    fn an_object_name_is_compared_whatever_the_case_and_the_blanks() {
        // Scenario "Whatever the case" of "The lookup of an object nearby".
        assert_eq!(ObjectName::of(" Radio Box "), ObjectName::of("radio box"));
        assert_eq!(ObjectName::of(" Radio Box ").as_str(), "radio box");
        assert!(ObjectName::of("radio box").is(" RADIO BOX "));
        // The whole name: a part of it is another.
        assert!(!ObjectName::of("Radio").is("Radio box"));
        assert_ne!(ObjectName::of("Radio  box"), ObjectName::of("Radio box"));
    }

    #[test]
    fn an_empty_text_or_one_too_long_is_no_object_name() {
        // Scenario "A text that is no name".
        let longest = "r".repeat(MAX_OBJECT_NAME);
        assert_eq!(longest.len(), 63);
        assert_eq!(ObjectName::of(&longest).as_str(), longest);
        assert!(!ObjectName::of(&longest).is_none());
        let longer = "r".repeat(MAX_OBJECT_NAME + 1);
        let seventy = "r".repeat(70);
        for text in [longer.as_str(), seventy.as_str(), "", "  \t "] {
            assert!(ObjectName::of(text).is_none(), "{text:?}");
            assert_eq!(ObjectName::of(text), ObjectName::NONE);
        }
        // The blanks around a name do not count towards its length.
        assert!(!ObjectName::of(&format!("  {longest}  ")).is_none());
        assert!(!ObjectName::NONE.is(""));
    }

    #[test]
    fn two_lookups_of_one_object_and_one_reach_are_equal_and_hash_alike() {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let hash = |lookup: &Lookup| {
            let mut hasher = DefaultHasher::new();
            lookup.hash(&mut hasher);
            hasher.finish()
        };
        let one = Lookup::ObjectNamed(ObjectName::of("Radio box"), Reach::REGION);
        let other = Lookup::ObjectNamed(ObjectName::of(" RADIO BOX "), Reach::of(0));
        assert_eq!(one, other);
        assert_eq!(hash(&one), hash(&other));
        let copied = one;
        assert_eq!(copied, one);
        // The reach tells them apart.
        assert_ne!(one, Lookup::ObjectNamed(ObjectName::of("Radio box"), Reach::metres(64)));
        let by_uuid = Lookup::ObjectOf(bench(), Reach::metres(64));
        assert_eq!(by_uuid, Lookup::ObjectOf(bench(), Reach::of(64)));
        assert_eq!(hash(&by_uuid), hash(&Lookup::ObjectOf(bench(), Reach::of(64))));
        assert_ne!(by_uuid, Lookup::ObjectOf(bench(), Reach::REGION));
        // Nor is either the lookup of what is described of an object.
        assert_ne!(Lookup::ObjectOf(bench(), Reach::REGION), Lookup::Object(bench()));
        // Of objects, and no list; what they find is no field's value.
        for lookup in [one, by_uuid] {
            assert!(lookup.is_of_objects() && !lookup.is_list(), "{lookup:?}");
            assert_eq!(lookup.limit(), commands::SCAN_LIMIT, "{lookup:?}");
        }
        assert_eq!(Found::Here.pick(Pick::Distance), Value::Absent);
        assert_eq!(Found::Here.pick(Pick::Name), Value::Absent);
    }

    #[test]
    fn what_is_described_is_no_other_fields_value() {
        let described = Found::Described(in_world(4.0));
        assert_eq!(described.pick(Pick::Placement), Value::Enum(Type::Placement, "in_world"));
        assert_eq!(described.pick(Pick::Distance), Value::Float(4.0));
        assert_eq!(described.pick(Pick::Owner), Value::Absent);
        assert_eq!(Found::Listed.pick(Pick::Distance), Value::Absent);
    }
}
