//! The events the bot hands to its handlers, and the values they carry.
//! A handler written in Rust gets an event as typed values (`Event`). For
//! the handlers the operator scripts there is, beside that, what a filter
//! reads: the types, the table of the events with their fields, how a
//! path such as `$ev.sender.person.uuid` is checked against the table and
//! walked over a value, the written forms of values, and equality.
//! Nothing here talks to the grid.

use crate::autoreply::{format_duration, parse_duration};
use crate::commands::{self, whom};
use crate::persist::SitState;
use crate::rlv::Who;
use russel_protocol::names::{full_name, Names};
use russel_protocol::session::{Message, Source};
use russel_protocol::surroundings::{Location, Sitting};
use russel_protocol::udp::messages::Vector3;
use std::fmt;
use std::time::Duration;
use uuid::Uuid;

/// The type of a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    String,
    Int,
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

const AVATAR: [Field; 3] = [
    has("uuid", Type::Uuid),
    may("name", Type::String),
    may("display_name", Type::String),
];
const OBJECT: [Field; 4] = [
    may("uuid", Type::Uuid),
    has("name", Type::String),
    may("owner", Type::Owner),
    may("claimed_owner", Type::String),
];
const GROUP: [Field; 2] = [has("uuid", Type::Uuid), may("name", Type::String)];
const SYSTEM: [Field; 1] = [has("name", Type::String)];

const ENTITY_KINDS: [&str; 4] = ["avatar", "object", "group", "system"];
const SENT_BY: [&str; 4] = ["operator", "handler", "rlv", "bot"];

impl Type {
    /// The type's name, as the operator writes and reads it.
    pub fn name(self) -> &'static str {
        match self {
            Type::String => "string",
            Type::Int => "int",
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
        }
    }

    /// The type a handler parameter can be given by this word.
    pub fn parameter(word: &str) -> Option<Type> {
        [Type::String, Type::Int, Type::Bool, Type::Duration, Type::Uuid, Type::Any]
            .into_iter()
            .find(|ty| ty.name() == word)
    }

    /// The fields of a record.
    fn fields(self) -> &'static [Field] {
        match self {
            Type::Avatar => &AVATAR,
            Type::Object => &OBJECT,
            Type::Group => &GROUP,
            Type::System => &SYSTEM,
            _ => &[],
        }
    }

    /// The members of a union.
    fn members(self) -> &'static [Type] {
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

    /// Whether a filter test takes a value of this type on its left, and
    /// a pause key one as a value: a scalar other than `any`, an enum, an
    /// `Avatar`, an `Object` or a `Group`.
    pub fn comparable(self) -> bool {
        !matches!(self, Type::Any | Type::System | Type::Sender | Type::Owner | Type::Event)
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// An event of the table: its name and its fields.
#[derive(Debug, PartialEq)]
pub struct EventDef {
    pub name: &'static str,
    fields: &'static [Field],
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
const SENT_IM: [Field; 6] = [
    has("type", Type::String),
    has("time", Type::Time),
    has("to", Type::Avatar),
    has("text", Type::String),
    has("auto", Type::Bool),
    has("by", Type::SentBy),
];

/// `placed` carries nothing of its own.
const PLACED: [Field; 2] = [has("type", Type::String), has("time", Type::Time)];

/// Every name a handler can be made for with the `handler` command: the
/// events, and the families that stand for the events below them. The
/// `state`, `moved`, `teleport` and `placement` events are not among
/// them: they are for handlers written in Rust.
static EVENTS: [EventDef; 7] = [
    EventDef { name: "im", fields: &IM },
    EventDef {
        name: "im:avatar",
        fields: &IM_AVATAR,
    },
    EventDef {
        name: "im:object",
        fields: &IM_OBJECT,
    },
    EventDef {
        name: "im:system",
        fields: &IM_SYSTEM,
    },
    EventDef {
        name: "sent",
        fields: &SENT_IM,
    },
    EventDef {
        name: "sent:im",
        fields: &SENT_IM,
    },
    EventDef {
        name: "placed",
        fields: &PLACED,
    },
];

/// The event or family of this name.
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
        "person" if union == Type::Sender => return Some(Type::Avatar),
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
    /// path is the event itself. The error names the step that no value
    /// there has.
    pub fn resolve(&self, path: &[String]) -> Result<Type, String> {
        let mut at = (Type::Event, None);
        for step in path {
            let (ty, of) = at;
            let fields = match ty {
                Type::Event => self.fields,
                ty => ty.fields(),
            };
            let field = fields.iter().find(|field| field.name == step);
            at = match field {
                Some(field) => (field.ty, field.of),
                None => {
                    let union = if ty.members().is_empty() { of } else { Some(ty) };
                    match union.and_then(|union| union_step(union, step)) {
                        Some(found) => (found, None),
                        None if ty == Type::Event => return Err(format!("an `{}` event has no field `{step}`", self.name)),
                        None if fields.is_empty() && union.is_none() => {
                            return Err(format!("{} `{ty}` has no fields, so no `{step}`", article(ty)))
                        }
                        None => {
                            let ty = union.unwrap_or(ty);
                            return Err(format!("{} `{ty}` has no field `{step}`", article(ty)));
                        }
                    }
                }
            };
        }
        Ok(at.0)
    }
}

/// A record: an `Avatar`, an `Object`, a `Group`, a `System`, or an event.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub ty: Type,
    fields: Vec<(&'static str, Value)>,
}

impl Record {
    /// The value at `path`; the record itself for an empty one.
    pub fn at(&self, path: &[String]) -> Value {
        Value::Record(self.clone()).at(path)
    }

    fn field(&self, name: &str) -> &Value {
        let found = self.fields.iter().find(|(field, _)| *field == name);
        found.map_or(&Value::Absent, |(_, value)| value)
    }

    /// The value one step further: a field, or what a union says of its
    /// member. What this record does not have is absent.
    fn step(&self, name: &str) -> Value {
        if let Some((_, value)) = self.fields.iter().find(|(field, _)| *field == name) {
            return value.clone();
        }
        match name {
            "kind" => self.ty.kind().map_or(Value::Absent, |kind| Value::Enum(Type::EntityKind, kind)),
            "person" => match (self.ty, self.field("owner")) {
                (Type::Avatar, _) => Value::Record(self.clone()),
                (Type::Object, Value::Record(owner)) if owner.ty == Type::Avatar => Value::Record(owner.clone()),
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
    Bool(bool),
    Uuid(Uuid),
    Duration(Duration),
    /// A moment, in seconds since 1970.
    Time(u64),
    /// A name of an enum, with the enum.
    Enum(Type, &'static str),
    Record(Record),
    /// An avatar written by name: the full name in lower case, as
    /// `names::full_name` gives it.
    Name(String),
    Absent,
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
        Value::Record(Record {
            ty: Type::Avatar,
            fields: vec![("uuid", Value::Uuid(uuid)), ("name", name), ("display_name", display)],
        })
    }

    pub fn group(uuid: Uuid, name: &str) -> Value {
        Value::Record(Record {
            ty: Type::Group,
            fields: vec![("uuid", Value::Uuid(uuid)), ("name", text_or_absent(name))],
        })
    }

    /// An object. `owner` is an avatar or a group, or absent while the
    /// grid has not said who owns the object.
    pub fn object(uuid: Option<Uuid>, name: &str, owner: Value, claimed_owner: &str) -> Value {
        Value::Record(Record {
            ty: Type::Object,
            fields: vec![
                ("uuid", uuid.map_or(Value::Absent, Value::Uuid)),
                ("name", Value::Text(name.to_string())),
                ("owner", owner),
                ("claimed_owner", text_or_absent(claimed_owner)),
            ],
        })
    }

    pub fn system(name: &str) -> Value {
        Value::Record(Record {
            ty: Type::System,
            fields: vec![("name", Value::Text(name.to_string()))],
        })
    }

    pub fn is_absent(&self) -> bool {
        matches!(self, Value::Absent)
    }

    /// The value one step further along a path. A field of an absent
    /// value is absent too.
    fn step(&self, name: &str) -> Value {
        match self {
            Value::Record(record) => record.step(name),
            _ => Value::Absent,
        }
    }

    /// The value at `path` from here.
    pub fn at(&self, path: &[String]) -> Value {
        path.iter().fold(self.clone(), |value, step| value.step(step))
    }

    /// The value as the operator log and `handler show` give it.
    pub fn show(&self) -> String {
        match self {
            Value::Text(text) => text.clone(),
            Value::Int(number) => number.to_string(),
            Value::Bool(truth) => truth.to_string(),
            Value::Uuid(uuid) => uuid.to_string(),
            Value::Duration(duration) => format_duration(*duration),
            Value::Time(seconds) => seconds.to_string(),
            Value::Enum(_, name) => name.to_string(),
            Value::Name(name) => name.clone(),
            Value::Absent => "(absent)".to_string(),
            Value::Record(record) => {
                let name = match record.field("name") {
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
/// for letter; an avatar, an object and a group by UUID, an object
/// without a UUID being equal to nothing; an avatar written by name by
/// its legacy name as `names::full_name` reads it. `None` when one of
/// them is absent, or when an avatar is to be compared by a name the bot
/// does not know: neither `==` nor `!=` holds then.
pub fn equal(left: &Value, right: &Value) -> Option<bool> {
    let same = match (left, right) {
        (Value::Absent, _) | (_, Value::Absent) => return None,
        (Value::Record(record), Value::Name(name)) | (Value::Name(name), Value::Record(record)) => {
            match (record.ty, record.field("name")) {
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

/// A value in the form a pause key is kept in, which can be hashed.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Key {
    Text(String),
    Int(i64),
    Bool(bool),
    Uuid(Uuid),
    Duration(Duration),
    Time(u64),
    Enum(&'static str),
}

impl Key {
    pub fn show(&self) -> String {
        match self {
            Key::Text(text) => text.clone(),
            Key::Int(number) => number.to_string(),
            Key::Bool(truth) => truth.to_string(),
            Key::Uuid(uuid) => uuid.to_string(),
            Key::Duration(duration) => format_duration(*duration),
            Key::Time(seconds) => seconds.to_string(),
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
        Value::Bool(truth) => Key::Bool(*truth),
        Value::Uuid(uuid) => Key::Uuid(*uuid),
        Value::Duration(duration) => Key::Duration(*duration),
        Value::Time(seconds) => Key::Time(*seconds),
        Value::Enum(_, name) => Key::Enum(name),
        Value::Record(record) => match record.field("uuid") {
            Value::Uuid(uuid) => Key::Uuid(*uuid),
            _ => return None,
        },
        Value::Name(_) | Value::Absent => return None,
    })
}

/// Reads a word of a command as a value of the type `ty`. An `Avatar` is
/// a UUID or a name, an `Object` and a `Group` a UUID.
pub fn read(ty: Type, word: &str) -> Result<Value, String> {
    let not = |form: &str| format!("`{word}` is not {} `{ty}`: {form}", article(ty));
    match ty {
        Type::String | Type::Any => Ok(Value::Text(word.to_string())),
        Type::Int => word.parse().map(Value::Int).map_err(|_| not("a whole number")),
        Type::Bool => match word {
            "true" => Ok(Value::Bool(true)),
            "false" => Ok(Value::Bool(false)),
            _ => Err(not("`true` or `false`")),
        },
        Type::Uuid => Uuid::parse_str(word).map(Value::Uuid).map_err(|_| not("a UUID")),
        Type::Duration => parse_duration(word).map(Value::Duration),
        Type::Time => Err("a `time` has no written form; it is compared with another `$` value only".to_string()),
        Type::EntityKind | Type::SentBy => {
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
            Ok(uuid) => Ok(Value::object(Some(uuid), "", Value::Absent, "")),
            Err(_) => Err(not("an object is written as its UUID")),
        },
        Type::Group => match Uuid::parse_str(word) {
            Ok(uuid) => Ok(Value::group(uuid, "")),
            Err(_) => Err(not("a group is written as its UUID")),
        },
        Type::System | Type::Sender | Type::Owner | Type::Event => Err(format!("{} `{ty}` has no written form", article(ty))),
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

fn article(ty: Type) -> &'static str {
    match ty {
        Type::Int | Type::Avatar | Type::Object | Type::EntityKind | Type::Event | Type::Owner => "an",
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

    fn value(&self) -> Value {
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
    fn value(&self) -> Value {
        Value::group(self.uuid, self.name.as_deref().unwrap_or_default())
    }
}

/// Who owns an object.
#[derive(Debug, Clone, PartialEq)]
pub enum Owner {
    Avatar(Avatar),
    Group(Group),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Object {
    /// Absent for an object the grid has not named by its UUID.
    pub uuid: Option<Uuid>,
    pub name: String,
    /// Absent while the grid has not said who owns the object.
    pub owner: Option<Owner>,
    pub claimed_owner: Option<String>,
}

impl Object {
    fn value(&self) -> Value {
        let owner = match &self.owner {
            Some(Owner::Avatar(avatar)) => avatar.value(),
            Some(Owner::Group(group)) => group.value(),
            None => Value::Absent,
        };
        let claimed = self.claimed_owner.as_deref().unwrap_or_default();
        Value::object(self.uuid, &self.name, owner, claimed)
    }
}

/// The grid itself, or a service of it.
#[derive(Debug, Clone, PartialEq)]
pub struct System {
    pub name: String,
}

/// Who or what sent an instant message.
#[derive(Debug, Clone, PartialEq)]
pub enum Sender {
    Avatar(Avatar),
    Object(Object),
    System(System),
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

/// How the avatar sits. The documents call the type `Sitting`; that name
/// is taken here by what the session tells.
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

/// An event as it is handed to the handlers. One is made when it fires
/// and handed on by reference, so the variants are not boxed to one size.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Im(Im),
    SentIm(SentIm),
    State(StateChange),
    Moved(Moved),
    Teleport(TeleportEnded),
    Placement(PlacementChange),
    /// The bot, holding a placement, found the avatar where it holds
    /// it: `placed`.
    Placed {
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
            Event::SentIm(_) => "sent:im",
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
        }
    }

    /// When the bot learned of the event, in seconds since 1970.
    pub fn time(&self) -> u64 {
        match self {
            Event::Im(im) => im.time,
            Event::SentIm(sent) => sent.time,
            Event::State(change) => change.time,
            Event::Moved(moved) => moved.time,
            Event::Teleport(ended) => ended.time,
            Event::Placement(change) => change.time,
            Event::Placed { time } => *time,
        }
    }

    /// The event as a filter reads it: `None` for an event the `handler`
    /// command does not accept.
    pub fn record(&self) -> Option<Record> {
        let fields = match self {
            Event::Im(im) => {
                let sender = match &im.sender {
                    Sender::Avatar(avatar) => avatar.value(),
                    Sender::Object(object) => object.value(),
                    Sender::System(system) => Value::system(&system.name),
                };
                vec![
                    ("sender", sender),
                    ("text", Value::Text(im.text.clone())),
                    ("offline", Value::Bool(im.offline)),
                    ("sent_at", im.sent_at.map_or(Value::Absent, Value::Time)),
                ]
            }
            Event::SentIm(sent) => vec![
                ("to", sent.to.value()),
                ("text", Value::Text(sent.text.clone())),
                ("auto", Value::Bool(sent.auto)),
                ("by", Value::Enum(Type::SentBy, sent.by.name())),
            ],
            Event::Placed { .. } => Vec::new(),
            // The table of the events has no types for what they carry.
            Event::State(_) | Event::Moved(_) | Event::Teleport(_) | Event::Placement(_) => return None,
        };
        let mut all = vec![("type", Value::Text(self.name().to_string())), ("time", Value::Time(self.time()))];
        all.extend(fields);
        Some(Record {
            ty: Type::Event,
            fields: all,
        })
    }
}

/// The `im` event of an instant message the avatar received. `known`
/// gives the names of an avatar the bot has looked up before; `time` is
/// when the bot learned of the message, in seconds since 1970.
pub fn im(message: &Message, known: &dyn Fn(Uuid) -> Option<Names>, time: u64) -> Event {
    let sender = match &message.source {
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
            })
        }
        Source::System { name } => Sender::System(System { name: name.clone() }),
    };
    Event::Im(Im {
        time,
        sender,
        text: message.text.clone(),
        offline: message.sent_at.is_some(),
        sent_at: message.sent_at.map(u64::from),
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

    pub fn path(text: &str) -> Vec<String> {
        text.split('.').filter(|step| !step.is_empty()).map(str::to_string).collect()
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
        event.record().expect("an event with a record").at(&path(at))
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
        for name in ["im", "im:avatar", "im:object", "im:system", "sent", "sent:im"] {
            assert!(event(name).is_some(), "{name}");
        }
        for name in ["request:tp", "sent:chat", "chat", "im:", "", "IM"] {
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
        for name in ["sent", "sent:im"] {
            assert_eq!(ty(name, "to"), Ok(Type::Avatar));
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
        for union in [Type::Sender, Type::Owner] {
            for member in union.members() {
                for field in member.fields() {
                    assert_eq!(union_step(union, field.name), Some(field.ty), "{union}.{}", field.name);
                }
            }
        }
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
    fn parameters_have_the_six_types() {
        for (word, ty) in [
            ("string", Type::String),
            ("int", Type::Int),
            ("bool", Type::Bool),
            ("duration", Type::Duration),
            ("uuid", Type::Uuid),
            ("any", Type::Any),
        ] {
            assert_eq!(Type::parameter(word), Some(ty));
        }
        for word in ["time", "Avatar", "float", "String", ""] {
            assert_eq!(Type::parameter(word), None, "{word}");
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
        for ty in [Type::Any, Type::Sender, Type::System, Type::Owner, Type::Event] {
            assert!(!ty.comparable(), "{ty}");
        }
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
    fn the_state_event_is_for_handlers_written_in_rust_only() {
        let at = Some([128.0, 128.0, 25.0]);
        let event = Event::State(StateChange {
            time: 1_700_000_000,
            state: Some(avatar_state("Blue Lagoon", at, at, false, Sitting::Standing, "")),
            old: None,
        });
        assert_eq!(event.name(), "state");
        assert_eq!(event.time(), 1_700_000_000);
        // No filter can read it, and no handler can be made for it.
        assert_eq!(event.record(), None);
        assert!(super::event("state").is_none());
        assert!(!event_names().contains("state"));
        assert!(!covers("im", "state") && !covers("sent", "state"));
        assert_eq!(
            [SitKind::Object, SitKind::Ground, SitKind::None].map(SitKind::name),
            ["object", "ground", "none"]
        );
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

    fn teleport(failed: Option<&str>) -> Event {
        Event::Teleport(TeleportEnded {
            time: 1_700_000_000,
            failed: failed.map(str::to_string),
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

    #[test]
    fn of_the_placements_events_only_placed_is_for_the_handler_command() {
        let placement = Event::Placement(PlacementChange {
            time: 1_700_000_000,
            mode: PlacementMode::Manual,
            location: None,
            sit: SitState::Stand,
        });
        assert_eq!((placement.name(), placement.time()), ("placement", 1_700_000_000));
        assert_eq!(
            [PlacementMode::Holding, PlacementMode::Manual].map(PlacementMode::name),
            ["holding", "manual"]
        );
        // No filter can read these, and no handler can be made for them.
        for event in [placement, moved(MoveKind::Tp), teleport(None), teleport(Some("no"))] {
            assert_eq!(event.record(), None, "{}", event.name());
            assert_eq!(event.time(), 1_700_000_000);
        }
        let listed = event_names();
        for name in [
            "moved",
            "moved:tp",
            "moved:sit",
            "moved:stand",
            "teleport",
            "teleport:arrived",
            "placement",
        ] {
            assert!(super::event(name).is_none(), "{name}");
            assert!(!listed.contains(&format!("`{name}`")), "{listed}");
        }
        // `placed` is: it carries its type and its time, and nothing else.
        let placed = Event::Placed { time: 1_700_000_000 };
        assert_eq!(placed.name(), "placed");
        assert!(listed.contains("`placed`"), "{listed}");
        let def = super::event("placed").expect("an event of the table");
        assert_eq!(def.resolve(&path("type")), Ok(Type::String));
        assert_eq!(def.resolve(&path("time")), Ok(Type::Time));
        assert!(def.resolve(&path("by")).is_err());
        assert_eq!(at(&placed, "type"), text("placed"));
        assert_eq!(at(&placed, "time"), Value::Time(1_700_000_000));
        assert_eq!(at(&placed, "sender"), Value::Absent);
    }
}
