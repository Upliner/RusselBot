//! The scripted handlers: what the operator has the bot do by itself
//! when an event fires. A handler of the operator's names an event, a
//! filter, a pause, a rate limit and an action; this module keeps them,
//! checks them when they are enabled, reads the filters when an event
//! arrives, and says which command of an action is to be carried out
//! next. The `autoreply` command is a short form for one of them. They
//! keep the global variables too, and answer the `global` command. To the
//! bot they are one handler
//! (`russel_core::handler::Handler`). Nothing here talks to the grid: the
//! bot carries the commands out and answers them.

mod rules;
mod template;
mod vars;

use russel_core::autoreply::{self, format_duration, parse_duration};
use russel_core::body;
use russel_core::bot::wall_clock;
use russel_core::commands::{self, Origin, Prefix};
use russel_core::config::Config;
use russel_core::control::{
    self, AutoreplyRequest, DialogRequest, FilterOp, GlobalRequest, GroupRequest, HandlerForm, HandlerRequest, ImType, OpKind, PayTo,
    Request, Response, SubRequest, VarForm,
};
use russel_core::ding;
use russel_core::events::{
    self, AvatarState, Event, EventDef, Key, Lookup, Outcome, Place, Reach, Read, Record, StateChange, Step as PathStep, Type, Value,
};
use russel_core::handler::{Act, Job, Standing, View};
use russel_core::perms;
use russel_core::rt::{self, Task};
use russel_core::startup;
use russel_core::zones::{self, Zone};
use std::borrow::Cow;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};
use template::Template;
use vars::{Change, Home, Kept, Place as VarPlace, User, Var, Vars};

/// The rate limit of a new handler: so many firings within the period.
pub const DEFAULT_RATE_LIMIT: u64 = 50;
pub const DEFAULT_RATE_PERIOD: Duration = Duration::from_secs(60);

/// The pace of a new handler for `state`: at most one `state` event is
/// handed to it within it.
pub const DEFAULT_PACE: Duration = Duration::from_secs(1);

/// The one event a handler is handed at its pace.
const PACED: &str = "state";

/// The event a handler is handed by its pace alone: one each time its
/// pace has passed. Such a handler has no pace until one is set.
const TIMED: &str = "timer";
/// The event a handler enabled after it fired is handed at its enabling.
const RESTORED: &str = "attachments_restored";

/// The handler the `autoreply` command sets up and steers.
const AUTOREPLY: &str = "autoreply";

/// The longest word of a handler's name.
const MAX_NAME: usize = 32;

/// The commands an action may use, as an error lists them.
const ACTION_COMMANDS: &str = "an action may use `im`, `say`, `shout` and `whisper`, `group chat` and `group invite`, \
     `pay`, `tp`, `tplm`, `sit`, `stand` and `home`, `requesttp`, `sendtp` and `addfriend`, `touch`, `attach`, `wear`, \
     `detach`, `anim play`, `anim stop` and `sound`, `ding`, `sleep`, `accept $ev` and `decline $ev` in a handler for a request, \
     `dialog answer $ev LABEL [INDEX]` and `dialog ignore $ev` in a handler for a dialog, every form of `handler NAME` \
     that changes a handler, on any handler, NAME a handler's name, `this` or `parent`, a block that opens with \
     `handler NAME action` and closes with `end` among them, `global NAME` with `set`, `add`, `remove` or `clear`, \
     `if` blocks, and calls of subs, `call NAME ARG...`, where `call` may be left out for a sub the bot has";

/// The forms of a variable an action may use, as an error lists them.
const WRITE_FORMS: &str = "an action may use the forms `set VALUE...`, `add VALUE...`, `remove VALUE...` and `clear` of \
     `handler NAME param PARAM` and of `global NAME`, and `type` and `delete` of `handler NAME param PARAM`; `show`, and \
     `type` and `delete` of `global NAME`, are the operator's";

/// The form of `touch` in an action, as an error shows it.
const TOUCH_FORM: &str = "`touch` in an action is `touch OBJECT [--prim NAME] [--face N] [--at U,V]`, with OBJECT a UUID or a value \
     that is an `Object`, and the options and what they take written out";

/// What names an inventory item in an action, as an error says it.
const ITEM_FORM: &str = "an item is one word written out, a path or a UUID, or a value that is a `uuid` or an `Item`";

/// The families of events a command of an action holds back while it
/// waits for its answer: those of its movement, and those of what the
/// avatar wears.
const MOVEMENT: &[&str] = &["teleport", "region", "sit"];
const ATTACHMENTS: &[&str] = &["attachment"];

/// The forms of `dialog` in an action, as an error shows them.
const DIALOG_FORMS: &str = "`dialog answer $ev LABEL [INDEX]` or `dialog ignore $ev`, with LABEL one word and INDEX a \
     button's place in digits";

/// The forms of `pay` in an action, as an error shows them.
const PAY_FORMS: &str = "`pay` in an action is `pay AMOUNT avatar AVATAR [-d DESCRIPTION...]` or `pay AMOUNT object OBJECT`, \
     each of AMOUNT, AVATAR and OBJECT one word";

/// What stands on the right of `in` and `not in`, as an error says it.
fn list_side() -> String {
    format!(
        "the right of `in` and `not in` is a parameter or a global that is a list or a set, `$params.NAME`, \
         `$parent.params.NAME` or `$globals.NAME`, {}",
        Listed::names("or")
    )
}

/// What `$nearby` is followed by where it is neither `.avatars` nor
/// `.objects`, as an error says it.
const NEARBY_FIELDS: &str = "`$nearby` has the fields `avatars` and `objects` and no other: `$nearby.avatars` is the list of \
     the avatars in the region, and `$nearby.objects` that of the objects around the avatar";

/// What the distance of a `scan()` is, as an error says it.
const SCAN_DISTANCES: &str = "a distance is a whole number from 1 to 1024, `shout`, `chat` or `whisper`, or a `$` value that is \
     an `int`, as `${nearby.objects.scan(64).count()}`";

/// Where `scan()` stands, as an error says it.
const SCAN_PLACE: &str = "`scan()` follows `$nearby.objects`, once, and comes before what is read of the list";

/// The fields a search of `$nearby.objects` takes.
const OBJECT_SEARCHES: [&str; 3] = ["uuid", "name", "placement"];

/// An argument of a command as it is written: a word, or a value.
#[derive(Debug, Clone, PartialEq)]
enum Word {
    /// A word written out.
    Literal(String),
    /// `$ev` and the path after it.
    Ev(Vec<PathStep>),
    /// `$params.NAME`, `$globals.NAME` or `$parent.params.NAME`, and the
    /// path after it.
    Var { home: Home, name: String, path: Vec<PathStep> },
    /// `$me`, the bot's own avatar, and the path after it.
    Me(Vec<PathStep>),
    /// `$friends`, `$groups`, `$nearby.avatars` or `$nearby.objects`,
    /// with the method it is read with and what is read of it. `Word::read` gives none that is
    /// the list itself: a list is no value.
    Kept(ListRoot),
    /// A search after a value that is no list the bot keeps: written,
    /// and refused by `enable`, which names the value's type. No list of
    /// records is carried by an event yet, and a variable's elements are
    /// no records.
    Find { base: Box<Word>, search: Box<Search> },
    /// A lookup of `$grid.avatars`, `$grid.groups` or `$nearby.objects`,
    /// or `into<Avatar>()`, `into<Group>()` or `into<Object>()` after a
    /// value.
    Grid(Box<GridRoot>),
    /// `$"TEXT"`, a text with values put in, or `$$params.NAME`, the
    /// template a variable holds: a `string`.
    Template(Box<Template>),
    /// A field, or a method of a lazy value, after a variable that is an
    /// `Avatar`, an `Object` or a `Group`: what the variable holds, looked
    /// up as the cast into its type looks it up.
    Held(Box<Held>),
}

/// A variable of an `Avatar`, an `Object` or a `Group` read through its
/// lookup: the variable, the method the lookup is read with, and the
/// steps after it. Which collection it is looked up in, its type says.
#[derive(Debug, Clone, PartialEq)]
struct Held {
    home: Home,
    name: String,
    method: Option<PathStep>,
    path: Vec<PathStep>,
}

impl Held {
    /// The collection a variable of the type `ty` is looked up in.
    fn collection(ty: Type) -> Option<Collection> {
        match ty {
            Type::Avatar => Some(Collection::Avatars),
            Type::Group => Some(Collection::Groups),
            Type::Object => Some(Collection::Objects),
            _ => None,
        }
    }

    /// What may follow a variable of `home` of the type `ty`, as an error
    /// says it.
    fn follows(home: Home, ty: Type) -> String {
        let what = match home {
            Home::Globals => "global",
            Home::Params | Home::Parent => "parameter",
            Home::Locals => "local",
        };
        match ty {
            Type::String => format!("nothing follows a `string` {what} but `{}` and `into<T>()`", events::LOWER),
            ty => format!(
                "nothing follows a parameter or a global but `{}`, `{}`, `into<T>()`, and a field after an `Avatar`, an \
                 `Object` or a `Group`, and this {what} is {}",
                events::LOWER,
                events::COUNT,
                a_type(ty)
            ),
        }
    }

    /// Its steps, the method first.
    fn steps(&self) -> Vec<PathStep> {
        self.method.iter().chain(&self.path).cloned().collect()
    }

    fn ty(&self, shown: &Word, scope: Scope) -> Result<Type, String> {
        let var = scope.var(self.home, &self.name).map_err(|reason| format!("`{shown}`: {reason}"))?;
        let ty = var.ty();
        let Some(of) = Held::collection(ty) else {
            return Err(format!("`{shown}`: {}", Held::follows(self.home, ty)));
        };
        events::resolve_after(&self.name, of.lazy(), &self.steps())
            .map(Type::read_as)
            .map_err(|reason| format!("`{shown}`: {reason}"))
    }

    /// Reads what the variable holds through its lookup: by its UUID, or
    /// by the name an avatar was written with. The `uuid` of one kept by
    /// UUID is read off it, with no lookup.
    fn value_in(&self, values: &Values, view: &dyn View, scope: Scope) -> Read {
        let outcome = |lookup: &Lookup| values.outcome(lookup);
        let Ok(var) = scope.var(self.home, &self.name) else {
            return Read::Value(Value::Absent);
        };
        let Some(of) = Held::collection(var.ty()) else {
            return Read::Value(Value::Absent);
        };
        let held = var.value().cloned().unwrap_or(Value::Absent);
        let key = match &held {
            Value::Name(name) => name.clone(),
            Value::Absent => return Read::Value(Value::Absent),
            record => match record.read(&[PathStep::field("uuid")], &outcome) {
                Read::Value(Value::Uuid(id)) => {
                    let ready = matches!(self.method, None | Some(PathStep::Get | PathStep::Quick | PathStep::Must));
                    if ready && self.path.first() == Some(&PathStep::field("uuid")) {
                        return Value::Uuid(id).read(&self.path[1..], &outcome);
                    }
                    id.to_string()
                }
                _ => return Read::Value(Value::Absent),
            },
        };
        let root = GridRoot {
            of,
            scan: Scan::Region,
            lookup: GridLookup::Either,
            arg: Arg::Written(key),
            method: self.method.clone(),
            path: self.path.clone(),
            cast: false,
        };
        root.value_in(values, view, scope)
    }
}

/// What is read of a list the bot keeps.
#[derive(Debug, Clone, PartialEq)]
enum Of {
    /// The list itself, which the right of `in` and `not in` and the left
    /// of `is empty` take: no value.
    List,
    /// `ready()`: whether the list was ready as the event arrived.
    Ready,
    /// `count()`: how many elements the list holds as the bot knows it
    /// when the value is read, an `int`; and the steps after it.
    Count(Vec<PathStep>),
    /// `find()` or `find_quick()`: the first element whose field is the
    /// value, and the steps after it.
    Find(Box<Search>),
}

/// A list the bot keeps at the root of a value: the list, the method it
/// is read with, and what is read of it.
#[derive(Debug, Clone, PartialEq)]
struct ListRoot {
    list: Listed,
    method: Option<ListMethod>,
    of: Of,
}

impl ListRoot {
    /// Reads a value that starts with a list the bot keeps, written
    /// without braces or taken out of them as `shown` is written: `None`
    /// where `text` starts with none. With `side` it is read as the right
    /// of `in` and the left of `is empty` read it, which take the list
    /// itself, and its errors are theirs; otherwise as a value. `$nearby`
    /// with no field or another than `avatars` is refused either way.
    fn read(shown: &str, text: &str, braced: bool, side: bool) -> Option<Result<ListRoot, String>> {
        let (list, rest) = match Listed::split(text)? {
            Ok(split) => split,
            Err(reason) => return Some(Err(reason)),
        };
        Some(ListRoot::read_rest(shown, text, list, rest, braced, side))
    }

    fn read_rest(shown: &str, text: &str, list: Listed, rest: Option<&str>, braced: bool, side: bool) -> Result<ListRoot, String> {
        let Some(rest) = rest else {
            return Ok(ListRoot {
                list,
                method: None,
                of: Of::List,
            });
        };
        let mut steps = path_steps(rest);
        // `scan()` directly after `$nearby.objects`, and nowhere else.
        let mut list = list;
        if list == Listed::Objects(Scan::Region) && is_scan(steps[0]) {
            match read_call(shown, steps[0], braced)? {
                Call::Scan(scan) => list = Listed::Objects(scan),
                _ => return Err(format!("`{shown}`: {SCAN_PLACE}")),
            }
            steps.remove(0);
        }
        if steps.iter().any(|step| is_scan(step)) {
            return Err(format!("`{shown}`: {SCAN_PLACE}"));
        }
        // A lookup straight after `$nearby.objects` or its `scan()` is
        // `GridRoot::read_nearby`'s; anywhere else after a list it is
        // refused.
        if let Some(step) = steps.iter().find(|step| is_lookup(step)) {
            return Err(match list {
                Listed::Objects(_) => format!("`{shown}`: {LOOKUP_PLACE}"),
                _ => {
                    let name = step.split('(').next().unwrap_or(step);
                    format!("`{shown}`: `{name}()` follows {LOOKUP_ROOTS} and no other value")
                }
            });
        }
        let kept = |method: Option<ListMethod>, of: Of| ListRoot {
            list: list.clone(),
            method,
            of,
        };
        if steps.is_empty() {
            return Ok(kept(None, Of::List));
        }
        let (method, steps) = match ListMethod::read(steps[0]) {
            Some(method) => (Some(method), &steps[1..]),
            None => (None, &steps[..]),
        };
        let Some((first, after)) = steps.split_first() else {
            return Ok(kept(method, Of::List));
        };
        // What follows `count()` is read as any step is, and its type is
        // `enable`'s to check.
        let path = || -> Result<Vec<PathStep>, String> { after.iter().map(|step| read_step(shown, step, braced)).collect() };
        if !side {
            return match (*first, method, after) {
                ("ready()", None, []) => Ok(kept(None, Of::Ready)),
                (events::COUNT, method, _) => Ok(kept(method, Of::Count(path()?))),
                (step, method, _) if is_search(step) => match read_path(shown, steps, braced)? {
                    (_, Some(search)) => Ok(kept(method, Of::Find(search))),
                    (_, None) => Err(ListRoot::no_value(&list)),
                },
                (step, _, _) if named(step) => Err(format!(
                    "`{text}`: a list the bot keeps has no fields; it takes {LIST_METHODS}, `ready()`, `count()`, \
                     `find()` and `find_quick()`"
                )),
                _ => Err(ListRoot::no_value(&list)),
            };
        }
        // On the right of `in` and the left of `is empty`, in the words
        // they have.
        Err(match (*first, method, after) {
            (step, _, _) if is_search(step) => format!(
                "`{text}`: `{}()` gives an element, and the right of `in` and `not in` is a list: `{list}` alone, or \
                 with {LIST_METHODS}",
                step.split('(').next().unwrap_or(step)
            ),
            (events::COUNT, _, _) => format!(
                "`{text}`: `count()` gives an `int`, and the right of `in` and `not in` is a list: `{list}` alone, or \
                 with {LIST_METHODS}"
            ),
            ("ready()", None, []) => format!(
                "`{text}`: `ready()` gives a `bool`, and the right of `in` and `not in` is a list: `{list}` alone, \
                 or with {LIST_METHODS}"
            ),
            (_, Some(_), _) | ("ready()", _, _) => format!("`{text}`: nothing follows the method of a list"),
            (step, _, _) if step.ends_with("()") => format!(
                "`{text}`: `{}` is no method of a list; the methods of a list the bot keeps are {LIST_METHODS}",
                step.trim_end_matches("()")
            ),
            _ => format!("`{text}`: a list the bot keeps has no fields; it takes {LIST_METHODS}"),
        })
    }

    /// The error for a list the bot keeps where a value stands.
    fn no_value(list: &Listed) -> String {
        format!(
            "`{list}` is a list the bot keeps and no value: it stands on the right of `in` and `not in` and on the left \
             of `is empty` and `is not empty` only, and `{list}.ready()` is a `bool`"
        )
    }

    /// Reads what is read of the list in an event, from the bot as it is
    /// now: a value, the lookup it needs first, or a `must()` that cannot
    /// give its value. The list itself is no value, and reads as absent.
    fn value_in(&self, values: &Values, view: &dyn View, scope: Scope) -> Read {
        let outcome = |lookup: &Lookup| values.outcome(lookup);
        let read = match &self.of {
            Of::Ready => return Read::Value(Value::Bool(values.ready(&self.list))),
            Of::List => return Read::Value(Value::Absent),
            Of::Count(path) => path,
            Of::Find(search) => return self.search(search, values, view, scope),
        };
        let must = self.method == Some(ListMethod::Must);
        let list = match self.list.reached(must, values, view, scope) {
            Ok(list) => list,
            Err(read) => return read,
        };
        match list.state(self.method, values, view) {
            ListState::Read => {}
            ListState::GivenUp if must => return Read::Must,
            ListState::GivenUp | ListState::NotWaited => return Read::Value(Value::Absent),
            ListState::Needs(lookup) => return Read::Needs { lookup, must },
        }
        match list.count(view) {
            Some(count) => Value::Int(count as i64).read(read, &outcome),
            None => Read::Value(Value::Absent),
        }
    }

    /// A search of the list, read in this order, each step stopping at
    /// the first thing it needs: VALUE, a lazy one as `get()` reads it,
    /// and null where it is null; the distance of a `scan()`, as for a
    /// count; the list, as for a count; for `find()`
    /// on a lazy field of an avatar, the names of the list, once for the
    /// event, the search being made with what the bot has where they did
    /// not come; and the elements as the bot gives them now, the first
    /// whose field equals VALUE as `==` compares the two. The steps after
    /// it are read off the element found.
    fn search(&self, search: &Search, values: &Values, view: &dyn View, scope: Scope) -> Read {
        let outcome = |lookup: &Lookup| values.outcome(lookup);
        let element = self.list.element().unwrap_or(Type::Any);
        let field = element.fields().iter().find(|field| field.name == search.field);
        let Some(field) = field else {
            return Read::Value(Value::Absent);
        };
        let wanted = match &search.value {
            Arg::Written(word) => events::read(field.ty.read_as(), word).unwrap_or(Value::Absent),
            Arg::Value(word) => match word.value_in(values, view, scope) {
                Read::Value(value) => value,
                other => return other,
            },
        };
        if wanted.is_absent() {
            return Read::Value(Value::Absent);
        }
        let must = self.method == Some(ListMethod::Must);
        let list = match self.list.reached(must, values, view, scope) {
            Ok(list) => list,
            Err(read) => return read,
        };
        // `find_quick()` starts no object scan: without a method it reads
        // the objects nearby as `quick()` does.
        let method = match (list.as_ref(), search.quick, self.method) {
            (Listed::Objects(_), true, None) => Some(ListMethod::Quick),
            (_, _, method) => method,
        };
        match list.state(method, values, view) {
            ListState::Read => {}
            ListState::GivenUp if must => return Read::Must,
            ListState::GivenUp | ListState::NotWaited => return Read::Value(Value::Absent),
            ListState::Needs(lookup) => return Read::Needs { lookup, must },
        }
        let lazy = matches!(field.ty, Type::Lazy(_));
        if let Some(lookup) = list.names_lookup().filter(|_| lazy && !search.quick) {
            if values.outcome(&lookup).is_none() {
                return Read::Needs { lookup, must: false };
            }
        }
        let Some(elements) = list.elements(view) else {
            return Read::Value(Value::Absent);
        };
        let matches = |element: &Value| match element {
            Value::Record(record) => events::equal(record.at(&[search.field.as_str()]).ready(), &wanted) == Some(true),
            _ => false,
        };
        match elements.into_iter().find(matches) {
            Some(found) => found.read(&search.path, &outcome),
            None => Read::Value(Value::Absent),
        }
    }

    /// The type of the value this stands for in a handler for `event`
    /// with these variables.
    fn ty(&self, event: &EventDef, scope: Scope) -> Result<Type, String> {
        self.list.check_scan(event, scope)?;
        let element = self.list.element().unwrap_or(Type::Any);
        match &self.of {
            Of::Ready => Ok(Type::Bool),
            Of::List => Err(ListRoot::no_value(&self.list)),
            Of::Count(path) => {
                let path: Vec<PathStep> = std::iter::once(PathStep::Count).chain(path.iter().cloned()).collect();
                events::resolve_after(&self.side().to_string(), element_list(element), &path)
            }
            Of::Find(search) => {
                let fields = element.fields();
                if matches!(self.list, Listed::Objects(_)) && !OBJECT_SEARCHES.contains(&search.field.as_str()) {
                    return Err(format!(
                        "a search of `$nearby.objects` takes the field `uuid`, `name` or `placement`, and not `{}`",
                        search.field
                    ));
                }
                let Some(field) = fields.iter().find(|field| field.name == search.field) else {
                    let mut names: Vec<String> = fields.iter().map(|field| format!("`{}`", field.name)).collect();
                    let last = names.pop().unwrap_or_default();
                    let names = if names.is_empty() {
                        last
                    } else {
                        format!("{} and {last}", names.join(", "))
                    };
                    return Err(format!("{} has no field `{}`, only {names}", a_type(element), search.field,));
                };
                let of = field.ty.read_as();
                match &search.value {
                    Arg::Written(word) => {
                        events::read(of, word)
                            .map_err(|reason| format!("`{word}` is no value of the field `{}`, {}: {reason}", field.name, a_type(of)))?;
                    }
                    Arg::Value(word) => {
                        let ty = word.ty(event, scope)?;
                        if !ty.fits(of) {
                            return Err(format!(
                                "`{word}` is {}, and the field `{}` of {} is {}",
                                a_type(ty),
                                field.name,
                                a_type(element),
                                a_type(of)
                            ));
                        }
                    }
                }
                events::resolve(element, &search.path)
            }
        }
    }

    /// The right of `in` or the left of `is empty` this is: the list and
    /// its method.
    fn side(&self) -> ListSide {
        ListSide {
            list: self.list.clone(),
            method: self.method,
        }
    }
}

impl fmt::Display for ListRoot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.side().write_bare(f)?;
        match &self.of {
            Of::List => Ok(()),
            Of::Ready => f.write_str(".ready()"),
            Of::Count(path) => {
                f.write_str(".count()")?;
                path.iter().try_for_each(|step| write!(f, ".{step}"))
            }
            Of::Find(search) => search.write(f),
        }
    }
}

/// The error for an argument that starts with `$` and is no value.
fn no_value(text: &str) -> String {
    format!(
        "`{text}` is no value: a value is `$ev`, `$ev.FIELD`, `$params.PARAM`, `$globals.NAME`, `$parent.params.PARAM`, \
         `$me`, `$me.FIELD` or a lookup of `$grid.avatars`, `$grid.groups` or `$nearby.objects`, as \
         `${{grid.avatars.by_name(\"Jane Doe\")}}`"
    )
}

/// What follows `$grid.avatars` and `$grid.groups`, as an error says it
/// where neither was written.
const GRID_LOOKUPS: &str = "`$grid.avatars` and `$grid.groups` are each followed by one of their lookups, `by_name()`, \
     `by_uuid()` or `lookup()`, with one argument and in braces, as `${grid.avatars.by_name(\"Jane Doe\")}` or \
     `${grid.groups.by_name(\"Builders\")}`";

/// Where a lookup may stand, as an error says it.
const LOOKUP_ROOTS: &str = "`$grid.avatars`, `$grid.groups` and `$nearby.objects`";

/// Where a lookup of the objects nearby stands, as an error says it.
const LOOKUP_PLACE: &str = "a lookup follows `$nearby.objects` or its `scan()`, once, as \
     `${nearby.objects.by_name(\"Radio box\")}` or `${nearby.objects.scan(64).by_name(\"Radio box\")}`";

/// A collection a value is looked up in: a field of `$grid`, or the
/// objects nearby.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Collection {
    Avatars,
    Groups,
    /// `$nearby.objects`, looked up within the distance of its `scan()`.
    Objects,
}

impl Collection {
    /// The collections, as a cast names them.
    const ALL: [Collection; 3] = [Collection::Avatars, Collection::Groups, Collection::Objects];

    /// The fields of `$grid`.
    const GRID: [Collection; 2] = [Collection::Avatars, Collection::Groups];

    /// Its name as a field of `$grid` or of `$nearby`.
    fn field(self) -> &'static str {
        match self {
            Collection::Avatars => "avatars",
            Collection::Groups => "groups",
            Collection::Objects => "objects",
        }
    }

    /// The value its lookups follow.
    fn root(self) -> &'static str {
        match self {
            Collection::Avatars => "$grid.avatars",
            Collection::Groups => "$grid.groups",
            Collection::Objects => "$nearby.objects",
        }
    }

    /// The type of what it holds.
    fn ty(self) -> Type {
        match self {
            Collection::Avatars => Type::Avatar,
            Collection::Groups => Type::Group,
            Collection::Objects => Type::Object,
        }
    }

    /// The lazy value of that type its lookups give.
    fn lazy(self) -> Type {
        match self {
            Collection::Avatars => LAZY_AVATAR,
            Collection::Groups => LAZY_GROUP,
            Collection::Objects => LAZY_OBJECT,
        }
    }

    /// A name to look up, for an example.
    fn example(self) -> &'static str {
        match self {
            Collection::Avatars => "Jane Doe",
            Collection::Groups => "Builders",
            Collection::Objects => "Radio box",
        }
    }

    /// What follows it, as an error says it.
    fn lookups(self) -> String {
        let root = self.root();
        let bare = root.strip_prefix('$').unwrap_or(root);
        format!(
            "`{root}` is followed by one of its lookups, `by_name()`, `by_uuid()` or `lookup()`, with one argument \
             and in braces, as `${{{bare}.by_name(\"{}\")}}`",
            self.example()
        )
    }

    /// Why a lookup by a text that is no name fails.
    fn no_name(self) -> &'static str {
        match self {
            Collection::Avatars => "the text is no avatar's name: a name is `First Last`, `first.last` or one word",
            Collection::Groups => "the text is no group's name: a name has 1 to 35 bytes",
            Collection::Objects => "the text is no object's name: a name has 1 to 63 bytes",
        }
    }
}

/// A lookup of a collection of the grid: `by_name()`, `by_uuid()` or
/// `lookup()`.
#[derive(Debug, Clone, Copy, PartialEq)]
enum GridLookup {
    ByName,
    ByUuid,
    /// By UUID where the text reads as one, and by name otherwise.
    Either,
}

impl GridLookup {
    const ALL: [GridLookup; 3] = [GridLookup::ByName, GridLookup::ByUuid, GridLookup::Either];

    /// The name of its method, before the brackets.
    fn name(self) -> &'static str {
        match self {
            GridLookup::ByName => "by_name",
            GridLookup::ByUuid => "by_uuid",
            GridLookup::Either => "lookup",
        }
    }

    /// What it takes, in words: `a name`.
    fn what(self) -> &'static str {
        match self {
            GridLookup::ByName => "name",
            GridLookup::ByUuid => "UUID",
            GridLookup::Either => "name or UUID",
        }
    }

    /// The types of a `$` value it takes, in words.
    fn takes(self) -> &'static str {
        match self {
            GridLookup::ByName => "a `string`",
            GridLookup::ByUuid => "a `uuid`",
            GridLookup::Either => "a `string` or a `uuid`",
        }
    }

    /// Whether a `$` value of the type `ty` is its argument.
    fn fits(self, ty: Type) -> bool {
        match self {
            GridLookup::ByName => ty.fits(Type::String),
            GridLookup::ByUuid => ty.fits(Type::Uuid),
            GridLookup::Either => ty.fits(Type::String) || ty.fits(Type::Uuid),
        }
    }
}

/// What a lookup of the grid looks an avatar or a group up by.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Whom {
    /// A full name in lower case; the empty one for a text that is no
    /// name.
    Name(events::AvatarName),
    /// A group's name in lower case; the empty one for a text that is no
    /// group's name.
    GroupName(events::GroupName),
    /// An object's name in lower case; the empty one for a text that is
    /// no object's name.
    ObjectName(events::ObjectName),
    Uuid(uuid::Uuid),
}

impl Whom {
    /// Whether it is a name that no avatar or group has.
    fn is_none(&self) -> bool {
        match self {
            Whom::Name(name) => name.is_none(),
            Whom::GroupName(name) => name.is_none(),
            Whom::ObjectName(name) => name.is_none(),
            Whom::Uuid(_) => false,
        }
    }
}

/// The avatar a lazy `Avatar` is.
const LAZY_AVATAR: Type = Type::Lazy(&Type::Avatar);

/// The group a lazy `Group` is.
const LAZY_GROUP: Type = Type::Lazy(&Type::Group);

/// The object a lazy `Object` is.
const LAZY_OBJECT: Type = Type::Lazy(&Type::Object);

/// A lookup of a collection at the root of a value: which collection,
/// which lookup, its argument, the method it is read with and the steps
/// after it. `into<Avatar>()`, `into<Group>()` and `into<Object>()` after
/// a value are one too, `lookup()` of that value, written as a cast.
#[derive(Debug, Clone, PartialEq)]
struct GridRoot {
    of: Collection,
    /// The distance of the `scan()` before a lookup of the objects
    /// nearby; `Scan::Region` for every other.
    scan: Scan,
    lookup: GridLookup,
    arg: Arg,
    /// `quick()`, `get()`, `must()` or `ready()`; none reads as `get()`.
    method: Option<PathStep>,
    path: Vec<PathStep>,
    /// Written as `into<Avatar>()`, `into<Group>()` or `into<Object>()`
    /// after the value of `arg`.
    cast: bool,
}

impl GridRoot {
    /// Reads a value that starts with `$grid`, written without braces or
    /// taken out of them as `shown` is written: `None` where `text` does
    /// not start with it. Anything but one of the three lookups after
    /// `$grid.avatars` or `$grid.groups`, in braces with one argument, is
    /// refused.
    fn read(shown: &str, text: &str, braced: bool) -> Option<Result<Word, String>> {
        let rest = text.strip_prefix("$grid")?;
        let rest = match rest {
            "" => return Some(Err(GridRoot::alone(shown, None))),
            rest => rest.strip_prefix('.')?,
        };
        Some(GridRoot::read_rest(shown, rest, braced))
    }

    /// Reads a value that starts with a lookup of `$nearby.objects`, with
    /// a `scan()` before it or without, as `read` does: `None` where `text`
    /// starts with no such lookup.
    fn read_nearby(shown: &str, text: &str, braced: bool) -> Option<Result<Word, String>> {
        let rest = text.strip_prefix("$nearby.objects.")?;
        let steps = path_steps(rest);
        let (scan, at) = match is_scan(steps[0]) {
            true => (Some(steps[0]), 1),
            false => (None, 0),
        };
        steps.get(at).filter(|step| is_lookup(step))?;
        let scan = match scan {
            None => Scan::Region,
            Some(step) => match read_call(shown, step, braced) {
                Ok(Call::Scan(scan)) => scan,
                Ok(_) => return Some(Err(format!("`{shown}`: {SCAN_PLACE}"))),
                Err(reason) => return Some(Err(reason)),
            },
        };
        Some(GridRoot::read_lookup(shown, Collection::Objects, scan, &steps[at..], braced))
    }

    /// The error for `$grid`, `$grid.avatars` or `$grid.groups` where a
    /// value stands.
    fn alone(shown: &str, of: Option<Collection>) -> String {
        match of {
            Some(of) => format!(
                "`{shown}` is no value: the {} of the grid are looked up and not listed; {}",
                of.field(),
                of.lookups()
            ),
            None => format!(
                "`{shown}` is no value: the avatars and the groups of the grid are looked up and not listed; \
                 {GRID_LOOKUPS}"
            ),
        }
    }

    fn read_rest(shown: &str, rest: &str, braced: bool) -> Result<Word, String> {
        let steps = path_steps(rest);
        let Some(of) = Collection::GRID.into_iter().find(|of| of.field() == steps[0]) else {
            return Err(format!(
                "`{shown}`: `$grid` has the fields `avatars` and `groups` and no other; {GRID_LOOKUPS}"
            ));
        };
        if steps.len() < 2 {
            return Err(GridRoot::alone(shown, Some(of)));
        }
        GridRoot::read_lookup(shown, of, Scan::Region, &steps[1..], braced)
    }

    /// Reads the lookup of `of` that `steps` start with, after `scan`, and
    /// what follows it.
    fn read_lookup(shown: &str, of: Collection, scan: Scan, steps: &[&str], braced: bool) -> Result<Word, String> {
        let field = of.field();
        let call = steps[0];
        let open = call.find('(');
        let name = &call[..open.unwrap_or(call.len())];
        let lookup = GridLookup::ALL.into_iter().find(|lookup| lookup.name() == name);
        let (Some(lookup), Some(open)) = (lookup, open) else {
            return Err(format!(
                "`{shown}`: the {field} of the grid are looked up and not listed, so `{call}` does not follow \
                 `$grid.{field}`; {}",
                of.lookups()
            ));
        };
        let what = lookup.what();
        let root = of.root();
        let before = match &scan {
            Scan::Written(word, _) => format!(".scan({word})"),
            _ => String::new(),
        };
        let example = format!(
            "${{{}{before}.{name}(\"{}\")}}",
            root.strip_prefix('$').unwrap_or(root),
            of.example()
        );
        if !braced {
            return Err(format!(
                "`{shown}`: a call with arguments is written in braces, as `{example}`: `{name}()` takes one {what}"
            ));
        }
        let Some(inner) = call[open + 1..].strip_suffix(')') else {
            return Err(format!("`{shown}`: the bracket after `{name}` is not closed"));
        };
        let mut args = read_args(shown, inner, braced)?;
        if args.len() != 1 {
            return Err(format!(
                "`{shown}`: `{name}()` takes one {what} between its brackets, written out or a `$` value, as \
                 `{example}`, and is given {}",
                args.len()
            ));
        }
        let arg = args.pop().expect("one argument");
        let rest = &steps[1..];
        // One lookup of the objects nearby, straight after the list.
        if of == Collection::Objects && rest.iter().any(|step| is_lookup(step)) {
            return Err(format!("`{shown}`: {LOOKUP_PLACE}"));
        }
        let (method, rest) = match rest.first().and_then(|first| lazy_method(first)) {
            Some(method) => (Some(method), &rest[1..]),
            None => (None, rest),
        };
        let (path, search) = read_path(shown, rest, braced)?;
        let root = Word::Grid(Box::new(GridRoot {
            of,
            scan,
            lookup,
            arg,
            method,
            path,
            cast: false,
        }));
        Ok(match search {
            Some(search) => Word::Find {
                base: Box::new(root),
                search,
            },
            None => root,
        })
    }

    /// The type of the value this stands for in a handler for `event`
    /// with these variables: an `Avatar`, a `Group` or an `Object` read
    /// through a lazy value, and what the steps after it give. The
    /// distance of a `scan()` before it, an `int`, is typed first, then the
    /// argument.
    fn ty(&self, event: &EventDef, scope: Scope) -> Result<Type, String> {
        let name = self.lookup.name();
        Listed::Objects(self.scan.clone()).check_scan(event, scope)?;
        match &self.arg {
            Arg::Written(word) => {
                if self.lookup == GridLookup::ByUuid {
                    events::read(Type::Uuid, word).map_err(|reason| format!("`{name}()` takes a UUID: {reason}"))?;
                }
            }
            Arg::Value(word) => {
                let ty = word.ty(event, scope)?;
                if self.cast {
                    events::cast_of(ty, self.of.ty()).map_err(|reason| format!("`{word}`: {reason}"))?;
                } else if !self.lookup.fits(ty) {
                    return Err(format!("`{word}` is {}, and `{name}()` takes {}", a_type(ty), self.lookup.takes()));
                }
            }
        }
        let path: Vec<PathStep> = self.method.iter().chain(&self.path).cloned().collect();
        let field = match self.cast {
            true => format!("into<{}>()", self.of.ty().name()),
            false => format!("{name}()"),
        };
        events::resolve_after(&field, self.of.lazy(), &path).map(Type::read_as)
    }

    /// Reads the avatar or the group in an event, in this order, stopping
    /// at the first thing it needs: the argument, a lazy one as `get()`
    /// reads it, and null where it is null; which one it names, a text
    /// that is no name being a lookup that fails at once; the one the bot
    /// has without asking, whatever the method; after `quick()` null, and
    /// otherwise what the lookup kept with the event came to, the lookup
    /// being needed where none is kept. The steps after it are read off
    /// what was found.
    fn value_in(&self, values: &Values, view: &dyn View, scope: Scope) -> Read {
        let outcome = |lookup: &Lookup| values.outcome(lookup);
        let method = self.method.as_ref();
        let must = method == Some(&PathStep::Must);
        // The distance first, as the list reads it.
        let reach = match Listed::Objects(self.scan.clone()).reached(must, values, view, scope) {
            Ok(list) => match list.as_ref() {
                Listed::Objects(scan) => scan.reach(),
                _ => Reach::REGION,
            },
            Err(read) => return read,
        };
        let arg = match &self.arg {
            Arg::Written(word) => Value::Text(word.clone()),
            Arg::Value(word) => match word.value_in(values, view, scope) {
                Read::Value(value) => value,
                other => return other,
            },
        };
        let named = |text: &str| match self.of {
            Collection::Avatars => Whom::Name(events::AvatarName::of(text)),
            Collection::Groups => Whom::GroupName(events::GroupName::of(text)),
            Collection::Objects => Whom::ObjectName(events::ObjectName::of(text)),
        };
        let whom = match (self.lookup, &arg) {
            (GridLookup::ByUuid | GridLookup::Either, Value::Uuid(id)) => Whom::Uuid(*id),
            (GridLookup::ByUuid, Value::Text(text)) => match uuid::Uuid::parse_str(text) {
                Ok(id) => Whom::Uuid(id),
                Err(_) => return Read::Value(Value::Absent),
            },
            (GridLookup::Either, Value::Text(text)) => match uuid::Uuid::parse_str(text) {
                Ok(id) => Whom::Uuid(id),
                Err(_) => named(text),
            },
            (GridLookup::ByName, Value::Text(text)) => named(text),
            // Null, or what `enable` keeps out.
            _ => return Read::Value(Value::Absent),
        };
        let had = match (whom, self.of) {
            (whom, _) if whom.is_none() => None,
            (Whom::Name(name), _) => view.avatar_named(name.as_str()).map(|avatar| avatar.value()),
            (Whom::GroupName(name), _) => view.group_named(name.as_str()).map(|group| group.value()),
            (Whom::ObjectName(name), _) => view.object_named(name, reach).map(|object| object.value()),
            (Whom::Uuid(id), Collection::Avatars) => view.avatar_of(id).map(|avatar| avatar.value()),
            (Whom::Uuid(id), Collection::Groups) => view.group_of(id).map(|group| group.value()),
            (Whom::Uuid(id), Collection::Objects) => view.object_of(id, reach).map(|object| object.value()),
        };
        if method == Some(&PathStep::Ready) {
            return Read::Value(Value::Bool(had.is_some()));
        }
        let lookup = match (whom, self.of) {
            (Whom::Name(name), _) => Lookup::Avatar(name),
            (Whom::GroupName(name), _) => Lookup::GroupNamed(name),
            (Whom::ObjectName(name), _) => Lookup::ObjectNamed(name, reach),
            (Whom::Uuid(id), Collection::Avatars) => Lookup::Names(id),
            (Whom::Uuid(id), Collection::Groups) => Lookup::Group(id),
            (Whom::Uuid(id), Collection::Objects) => Lookup::ObjectOf(id, reach),
        };
        let found = match (had, method) {
            (Some(found), _) => {
                // An object is had as it is now: the lookup may be asked
                // again for the event, as after a teleport.
                values.given(lookup);
                found
            }
            (None, Some(PathStep::Quick)) => return Read::Value(Value::Absent),
            (None, _) => {
                // A text that is no name fails here, once for the event,
                // with its line; nothing is asked.
                if whom.is_none() && values.outcome(&lookup).is_none() {
                    let reason = self.of.no_name();
                    let _ = values.keep(lookup, Err(reason.to_string()));
                    if !must {
                        let word = Word::Grid(Box::new(self.clone()));
                        let line = format!("{}: lookup of `{word}` failed: {reason}", whose(scope.handler));
                        scope.log.borrow_mut().push(line);
                    }
                }
                match (values.outcome(&lookup), whom) {
                    (None, _) => return Read::Needs { lookup, must },
                    // The bot had the object as it answered, and has it no
                    // more, as after a teleport: it is looked up once more.
                    (Some(Ok(events::Found::Here)), _) if values.ask_again(lookup) => return Read::Needs { lookup, must },
                    (Some(Ok(events::Found::Avatar(avatar))), _) => avatar.value(),
                    (Some(Ok(events::Found::Group(group))), _) => group.value(),
                    (Some(Ok(events::Found::Names(names))), Whom::Uuid(id)) => Value::avatar(id, "", Some(&names)),
                    (Some(Ok(events::Found::Name(name))), Whom::Uuid(id)) if self.of == Collection::Groups => Value::group(id, &name),
                    (Some(_), _) if must => return Read::Must,
                    (Some(_), _) => Value::Absent,
                }
            }
        };
        found.read(&self.path, &outcome)
    }

    /// The lookup written without braces: as a cast, the argument bare
    /// with `.into<Avatar>()`, `.into<Group>()` or `.into<Object>()` after
    /// it; otherwise `$grid.avatars`, `$grid.groups` or `$nearby.objects`
    /// with its `scan()`, and the lookup and its argument, a word written
    /// out between double quotes and a `$` value bare. The method and the
    /// steps after it follow.
    fn write(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.arg, self.cast) {
            (Arg::Value(word), true) => {
                word.write_bare(f)?;
                write!(f, ".into<{}>()", self.of.ty().name())?;
            }
            (arg, _) => {
                f.write_str(self.of.root())?;
                self.scan.write(f)?;
                write!(f, ".{}(", self.lookup.name())?;
                match arg {
                    Arg::Written(word) => write!(f, "\"{}\"", word.replace('\\', "\\\\").replace('"', "\\\""))?,
                    Arg::Value(word) => word.write_bare(f)?,
                }
                f.write_str(")")?;
            }
        }
        self.method.iter().chain(&self.path).try_for_each(|step| write!(f, ".{step}"))
    }

    /// Whether it is written in braces: a lookup is, and a cast where its
    /// argument is.
    fn braced(&self) -> bool {
        match (&self.arg, self.cast) {
            (Arg::Value(word), true) => word.searches(),
            _ => true,
        }
    }
}

/// The method of a lazy value a step as it is written is: `quick()`,
/// `get()`, `must()` or `ready()`.
fn lazy_method(step: &str) -> Option<PathStep> {
    let method = PathStep::method(step.strip_suffix("()")?)?;
    method.is_lazy_method().then_some(method)
}

/// Whether a step is a name: a field's, or a method's before its
/// brackets.
fn named(step: &str) -> bool {
    !step.is_empty() && step.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A word a method takes between its brackets, written out: what it is
/// called, an example of the call, what such words are, and how the step
/// is made of one.
struct Written {
    what: &'static str,
    example: &'static str,
    forms: &'static str,
    make: fn(&str) -> Result<PathStep, String>,
}

/// What a method takes as one argument between its brackets.
enum Kind {
    /// A word written out, of the sort `Written` says.
    Written(Written),
    /// The name of a field of the elements of a list, written out.
    Field,
    /// A word written out, or a `$` value.
    Value,
    /// A word written out, or a `$` value, that an avatar or a group of
    /// the grid is looked up by: the argument of a lookup of
    /// `$grid.avatars` or `$grid.groups`, which follows nothing else.
    Lookup,
    /// A distance, written out or a `$` value: the argument of a `scan()`
    /// of `$nearby.objects`, which may be left out.
    Distance,
}

/// A row of the table of methods: a method's name, as written before its
/// brackets, and what it takes between them, one kind for each argument.
/// A method that takes one word or none may be written without braces,
/// though a call with blanks between its brackets needs them; a call with
/// more than one argument is written in braces.
struct Method {
    name: &'static str,
    takes: &'static [Kind],
}

/// The methods a value's path may name.
const METHOD_TABLE: [Method; 13] = [
    Method { name: "quick", takes: &[] },
    Method { name: "get", takes: &[] },
    Method { name: "must", takes: &[] },
    Method { name: "ready", takes: &[] },
    Method { name: "lower", takes: &[] },
    Method { name: "count", takes: &[] },
    Method {
        name: "zone",
        takes: &[Kind::Written(Written {
            what: "zone",
            example: "zone(UTC)",
            forms: zones::ZONE_FORMS,
            make: |zone| Zone::read(zone).map(|_| PathStep::Zone(zone.to_string())),
        })],
    },
    Method {
        name: "find",
        takes: &[Kind::Field, Kind::Value],
    },
    Method {
        name: "find_quick",
        takes: &[Kind::Field, Kind::Value],
    },
    Method {
        name: "by_name",
        takes: &[Kind::Lookup],
    },
    Method {
        name: "by_uuid",
        takes: &[Kind::Lookup],
    },
    Method {
        name: "lookup",
        takes: &[Kind::Lookup],
    },
    Method {
        name: "scan",
        takes: &[Kind::Distance],
    },
];

/// Whether a step as it is written is a search: `find(...)` or
/// `find_quick(...)`.
fn is_search(step: &str) -> bool {
    step.starts_with("find(") || step.starts_with("find_quick(")
}

/// Whether a step as it is written is a `scan(...)`.
fn is_scan(step: &str) -> bool {
    step.starts_with("scan(")
}

/// Whether a step as it is written is a lookup: `by_name(...)`,
/// `by_uuid(...)` or `lookup(...)`.
fn is_lookup(step: &str) -> bool {
    GridLookup::ALL
        .iter()
        .any(|lookup| step.strip_prefix(lookup.name()).is_some_and(|rest| rest.starts_with('(')))
}

/// What a call of a method of the table comes to: a step of a path, a
/// search with its field and its value, or a `scan()` with its distance.
enum Call {
    Step(PathStep),
    Search { quick: bool, field: String, value: Arg },
    Scan(Scan),
}

/// The distance of `$nearby.objects`: none written, as far as the object
/// scan in the region reaches, or that of a `scan()` after it.
#[derive(Debug, Clone, PartialEq)]
enum Scan {
    /// No `scan()`.
    Region,
    /// `scan()` without a distance, which is the list without one.
    Bare,
    /// A distance written out, without its quotes, and the reach it is.
    Written(String, Reach),
    /// A `$` value, an `int`, read when the list is read.
    Value(Box<Word>),
    /// The reach a `$` value came to for an event.
    Reached(Reach),
}

impl Scan {
    /// Reads a distance written out, by the rule of `scan`'s `<distance>`
    /// kept to whole numbers.
    fn written(word: &str) -> Option<Scan> {
        let metres = russel_core::scan::distance(word).ok()?;
        (metres.fract() == 0.0).then(|| Scan::Written(word.to_string(), Reach::metres(metres as i64)))
    }

    /// The reach of the lookup of the list: that of the region where no
    /// distance is given. A `$` value not yet read reaches nowhere.
    fn reach(&self) -> Reach {
        match self {
            Scan::Region | Scan::Bare => Reach::REGION,
            Scan::Written(_, reach) | Scan::Reached(reach) => *reach,
            Scan::Value(_) => Reach::NONE,
        }
    }

    /// Whether it has a distance, which is written in braces.
    fn braced(&self) -> bool {
        matches!(self, Scan::Written(..) | Scan::Value(_) | Scan::Reached(_))
    }

    /// Writes it from its `.` on, as it reads again.
    fn write(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Scan::Region => Ok(()),
            Scan::Bare => f.write_str(".scan()"),
            Scan::Written(word, _) => write!(f, ".scan({word})"),
            Scan::Value(word) => {
                f.write_str(".scan(")?;
                word.write_bare(f)?;
                f.write_str(")")
            }
            Scan::Reached(reach) => match reach.within() {
                events::Within::Metres(metres) => write!(f, ".scan({metres})"),
                _ => f.write_str(".scan()"),
            },
        }
    }
}

/// A search of a list: `find(FIELD, VALUE)`, or with `quick`
/// `find_quick(FIELD, VALUE)`, and the steps after it, read off the
/// element found.
#[derive(Debug, Clone, PartialEq)]
struct Search {
    quick: bool,
    field: String,
    value: Arg,
    path: Vec<PathStep>,
}

impl Search {
    /// `find` or `find_quick`.
    fn name(&self) -> &'static str {
        match self.quick {
            true => "find_quick",
            false => "find",
        }
    }

    /// The search written without braces, from its `.` on: the field
    /// bare, a value written out between double quotes, a `$` value as it
    /// is written bare, and the steps after it.
    fn write(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, ".{}({}, ", self.name(), self.field)?;
        match &self.value {
            Arg::Written(word) => write!(f, "\"{}\")", word.replace('\\', "\\\\").replace('"', "\\\""))?,
            Arg::Value(word) => {
                word.write_bare(f)?;
                f.write_str(")")?;
            }
        }
        self.path.iter().try_for_each(|step| write!(f, ".{step}"))
    }

    /// Whether its value reads the variable `name` of `home`.
    fn reads(&self, home: Home, name: &str) -> bool {
        matches!(&self.value, Arg::Value(word) if word.reads(home, name))
    }
}

/// The steps of a path as they are written, read: those before the first
/// search, and the search with the steps after it. Another search after
/// an element is refused.
fn read_path(shown: &str, steps: &[&str], braced: bool) -> Result<(Vec<PathStep>, Option<Box<Search>>), String> {
    let mut path = Vec::new();
    for (at, step) in steps.iter().enumerate() {
        match read_call(shown, step, braced)? {
            Call::Step(step) => path.push(step),
            Call::Scan(_) => return Err(format!("`{shown}`: {SCAN_PLACE}")),
            Call::Search { quick, field, value } => {
                let after: Result<Vec<PathStep>, String> = steps[at + 1..].iter().map(|step| read_step(shown, step, braced)).collect();
                let search = Search {
                    quick,
                    field,
                    value,
                    path: after?,
                };
                return Ok((path, Some(Box::new(search))));
            }
        }
    }
    Ok((path, None))
}

/// An argument between the brackets of a method, as it is written.
#[derive(Debug, Clone, PartialEq)]
enum Arg {
    /// A value: it starts with `$`.
    Value(Word),
    /// A word written out, without the double quotes around it.
    Written(String),
}

impl Method {
    /// What a call of this method with `args` comes to, in the value
    /// `shown`; the error where the method takes other arguments.
    fn call(&self, shown: &str, mut args: Vec<Arg>) -> Result<Call, String> {
        let name = self.name;
        let written = match self.takes {
            [] => {
                return match args.is_empty() {
                    true => Ok(Call::Step(PathStep::method(name).expect("a method of the table"))),
                    false => Err(format!("`{shown}`: `{name}()` takes no argument")),
                }
            }
            [Kind::Written(written)] => written,
            [Kind::Distance] => {
                return match args.as_slice() {
                    [] => Ok(Call::Scan(Scan::Bare)),
                    [Arg::Written(word)] => Scan::written(word)
                        .map(Call::Scan)
                        .ok_or_else(|| format!("`{shown}`: `{word}` is no distance: {SCAN_DISTANCES}")),
                    [Arg::Value(word)] => Ok(Call::Scan(Scan::Value(Box::new(word.clone())))),
                    _ => Err(format!(
                        "`{shown}`: `scan()` takes one distance or none, and is given {}: {SCAN_DISTANCES}",
                        args.len()
                    )),
                };
            }
            // Read where `$grid` and `$nearby.objects` are (`GridRoot::read`,
            // `GridRoot::read_nearby`).
            [Kind::Lookup] => {
                return Err(format!(
                    "`{shown}`: `{name}()` follows {LOOKUP_ROOTS} and no other value, as \
                     `${{grid.avatars.{name}(\"Jane Doe\")}}` or `${{nearby.objects.{name}(\"Radio box\")}}`"
                ))
            }
            _ => {
                let example = "find(name, \"Jane Doe\")";
                if args.len() != 2 {
                    return Err(format!(
                        "`{shown}`: `{name}()` takes a field and a value between its brackets, as `{example}`, and is \
                         given {}",
                        args.len()
                    ));
                }
                let value = args.pop().expect("two arguments");
                return match args.pop().expect("two arguments") {
                    Arg::Written(field) => Ok(Call::Search {
                        quick: name == "find_quick",
                        field,
                        value,
                    }),
                    Arg::Value(word) => Err(format!(
                        "`{shown}`: the field of `{name}()` is written out, the name of a field of the elements, as \
                         `{example}`, and `{word}` is a value"
                    )),
                };
            }
        };
        let Written { what, example, forms, .. } = written;
        match args.as_slice() {
            [] => Err(format!(
                "`{shown}`: `{name}()` takes a {what} between its brackets, as `{example}`; {forms}"
            )),
            [Arg::Written(word)] => (written.make)(word)
                .map(Call::Step)
                .map_err(|reason| format!("`{shown}`: {reason}")),
            [Arg::Value(value)] => Err(format!(
                "`{shown}`: a {what} is written out between the brackets of `{name}()`, and `{value}` is a value; {forms}"
            )),
            _ => Err(format!(
                "`{shown}`: `{name}()` takes one {what} between its brackets, as `{example}`, and is given {}",
                args.len()
            )),
        }
    }
}

/// The arguments between the brackets of a method in the value `shown`:
/// split at the commas that are not between double quotes, with the
/// blanks around each left out. One that starts with `$` is a value; any
/// other is a word written out, without the double quotes around it.
/// Blanks there need braces.
fn read_args(shown: &str, inner: &str, braced: bool) -> Result<Vec<Arg>, String> {
    const BLANKS: [char; 4] = [' ', '\t', '\n', '\r'];
    if !braced && inner.contains(BLANKS) {
        return Err(format!(
            "`{shown}`: blanks between the brackets of a method are written in braces, as `${{...}}`"
        ));
    }
    if inner.trim_matches(BLANKS).is_empty() {
        return Ok(Vec::new());
    }
    let mut parts = Vec::new();
    let (mut start, mut quoted, mut escaped) = (0, false, false);
    for (at, c) in inner.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            ',' if !quoted => {
                parts.push(&inner[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(&inner[start..]);
    parts
        .into_iter()
        .map(|part| {
            let part = part.trim_matches(BLANKS);
            if part.starts_with('$') {
                return match Word::read(part)? {
                    Word::Literal(_) => Err(no_value(part)),
                    word => Ok(Arg::Value(word)),
                };
            }
            match part.strip_prefix('"').and_then(|part| part.strip_suffix('"')) {
                Some(quoted) if part.len() >= 2 => Ok(Arg::Written(unescape(quoted))),
                _ => Ok(Arg::Written(part.to_string())),
            }
        })
        .collect()
}

/// A word between double quotes without them: `\"` is a double quote
/// and `\\` a backslash, and every other backslash stays as it is.
fn unescape(quoted: &str) -> String {
    let mut word = String::new();
    let mut chars = quoted.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if matches!(chars.peek(), Some('"' | '\\')) => word.push(chars.next().expect("peeked")),
            c => word.push(c),
        }
    }
    word
}

/// The form of a cast, as an error gives it.
const CAST_FORM: &str = "a cast is written `into<T>()`, with the type T between `<` and `>` and nothing between the brackets, \
     as `into<int>()`";

/// Reads `into<T>()`, a step of the value `shown` that starts with
/// `into<` or `into(`.
fn read_cast(shown: &str, step: &str) -> Result<PathStep, String> {
    let Some(name) = step.strip_prefix("into<").and_then(|rest| rest.strip_suffix(">()")) else {
        return Err(format!("`{shown}`: `{step}`: {CAST_FORM}"));
    };
    match events::cast_type(name) {
        Some(ty) => Ok(PathStep::Into(ty)),
        None => Err(format!(
            "`{shown}`: `{name}` is no type: a cast goes to {}; {CAST_FORM}",
            events::CAST_TYPES
        )),
    }
}

/// Whether a step as it is written is a cast, `into<T>()` or a call of
/// `into` written another way.
fn is_cast(step: &str) -> bool {
    step.starts_with("into<") || step.starts_with("into(")
}

/// Reads a step of the value `shown`: a field, a method of the table
/// with what it takes between its brackets, or `into<T>()`. A search is
/// no step: it is read where a list may be searched (`read_path`), and
/// an element found is no list.
fn read_step(shown: &str, step: &str, braced: bool) -> Result<PathStep, String> {
    match read_call(shown, step, braced)? {
        Call::Step(step) => Ok(step),
        Call::Search { quick, .. } => Err(format!(
            "`{shown}`: `{}()` gives an element, which is no list, and a list is searched once",
            if quick { "find_quick" } else { "find" }
        )),
        Call::Scan(_) => Err(format!("`{shown}`: {SCAN_PLACE}")),
    }
}

/// Reads a step of the value `shown`, or a search.
fn read_call(shown: &str, step: &str, braced: bool) -> Result<Call, String> {
    if is_cast(step) {
        return read_cast(shown, step).map(Call::Step);
    }
    let Some(open) = step.find('(') else {
        return match named(step) {
            true => Ok(Call::Step(PathStep::field(step))),
            false => Err(no_value(shown)),
        };
    };
    let name = &step[..open];
    if !named(name) {
        return Err(no_value(shown));
    }
    let Some(inner) = step[open + 1..].strip_suffix(')') else {
        return match step[open..].contains(')') {
            true => Err(no_value(shown)),
            false => Err(format!("`{shown}`: the bracket after `{name}` is not closed")),
        };
    };
    let Some(method) = METHOD_TABLE.iter().find(|method| method.name == name) else {
        return Err(format!(
            "`{shown}`: `{name}()` is no method; the methods are {}",
            events::METHOD_NAMES
        ));
    };
    if matches!(method.takes, [Kind::Distance]) && !braced && !inner.trim().is_empty() {
        return Err(format!(
            "`{shown}`: a call with arguments is written in braces, as `${{nearby.objects.scan(64).count()}}`"
        ));
    }
    if method.takes.len() > 1 && !braced {
        return Err(format!(
            "`{shown}`: a call with arguments is written in braces, as `${{groups.find(name, \"Builders\")}}`: \
             `{name}()` takes {}",
            method.takes.len()
        ));
    }
    method.call(shown, read_args(shown, inner, braced)?)
}

/// The value in braces an argument is, as it would be written without
/// them: `None` for one that does not start with `${`. The braces have
/// to hold the whole argument.
fn unbraced(text: &str) -> Option<Result<String, String>> {
    if !text.starts_with("${") {
        return None;
    }
    let Some(close) = control::braced_end(text) else {
        return Some(Err(format!(
            "`{text}` is no value: the braces of a value are closed with `}}`, as `${{ev.sender}}`"
        )));
    };
    if close + 1 != text.len() {
        return Some(Err(format!(
            "`{text}`: the braces hold the whole value, and nothing follows the `}}`: write `${{ev.text.lower()}}`, not \
             `${{ev.text}}.lower()`"
        )));
    }
    Some(Ok(format!("${}", &text[2..close])))
}

/// What the log adds to the line of an `accept` that granted part of a
/// script's request, from the bot's answer: `, granted trigger
/// animations; not granted: take controls`. Nothing for any other answer.
fn granted_in_part(answer: Option<&str>) -> String {
    let Some(text) = answer else {
        return String::new();
    };
    let Some(cut) = text.find("; not granted: ") else {
        return String::new();
    };
    let granted = text[..cut].rfind(": ").map_or(0, |at| at + 2);
    format!(", granted {}", &text[granted..])
}

/// The roots of a variable.
const VAR_HOMES: [Home; 4] = [Home::Params, Home::Globals, Home::Parent, Home::Locals];

impl Word {
    /// Reads an argument. One that starts with `$` and a letter is a
    /// value, and has to be one of the forms; so does one in braces, which
    /// reads as it would without them, one that starts with `$"`, a
    /// template, and one that starts with `$$` and a letter or a `{`, a
    /// kept template.
    fn read(text: &str) -> Result<Word, String> {
        match unbraced(text) {
            None => Word::read_as(text, text, false),
            Some(Ok(bare)) => match Word::read_as(text, &bare, true)? {
                Word::Literal(_) => Err(no_value(text)),
                word => Ok(word),
            },
            Some(Err(reason)) => Err(reason),
        }
    }

    /// Reads `text`, a value written without braces or one taken out of
    /// them, as `shown` is written.
    fn read_as(shown: &str, text: &str, braced: bool) -> Result<Word, String> {
        Word::read_root(shown, text, braced).map(Word::cast_lookups)
    }

    /// `read_as`, with `into<Avatar>()` still a step of a path.
    fn read_root(shown: &str, text: &str, braced: bool) -> Result<Word, String> {
        // A template, written or kept in a variable.
        if let Some(read) = Template::read(shown, text) {
            return read.map(|template| Word::Template(Box::new(template)));
        }
        // A lookup of the avatars of the grid.
        if let Some(read) = GridRoot::read(shown, text, braced) {
            return read;
        }
        // A lookup of the objects nearby.
        if let Some(read) = GridRoot::read_nearby(shown, text, braced) {
            return read;
        }
        // A list the bot keeps, with what is read of it: the list itself
        // is no value, and no command takes one.
        match ListRoot::read(shown, text, braced, false) {
            Some(Ok(ListRoot { list, of: Of::List, .. })) => return Err(ListRoot::no_value(&list)),
            Some(Ok(kept)) => return Ok(Word::Kept(kept)),
            Some(Err(reason)) => return Err(reason),
            None => {}
        }
        if let Some(read) = Word::rooted(shown, text, braced) {
            return read;
        }
        let mut chars = text.chars();
        match (chars.next(), chars.next()) {
            (Some('$'), Some(letter)) if letter.is_alphabetic() => Err(no_value(shown)),
            _ => Ok(Word::Literal(text.to_string())),
        }
    }

    /// Reads a value of one of the roots, `$ev`, `$me` and those of a
    /// variable, and the path after it: `None` for a text that starts
    /// with none of them.
    fn rooted(shown: &str, text: &str, braced: bool) -> Option<Result<Word, String>> {
        // A search after the root's path is written, and `enable`
        // refuses it with the type of what it follows.
        let found = |word: Word, search: Option<Box<Search>>| match search {
            Some(search) => Word::Find {
                base: Box::new(word),
                search,
            },
            None => word,
        };
        let path = |rest: &str, make: fn(Vec<PathStep>) -> Word| -> Option<Result<Word, String>> {
            let steps = match rest {
                "" => Vec::new(),
                rest => path_steps(rest.strip_prefix('.')?),
            };
            Some(read_path(shown, &steps, braced).map(|(path, search)| found(make(path), search)))
        };
        if let Some(rest) = text.strip_prefix("$ev") {
            return path(rest, Word::Ev);
        }
        if let Some(rest) = text.strip_prefix("$me") {
            return path(rest, Word::Me);
        }
        let (home, rest) = VAR_HOMES
            .into_iter()
            .find_map(|home| Some((home, text.strip_prefix(home.root())?.strip_prefix('.')?)))?;
        let steps = path_steps(rest);
        let (name, after) = steps.split_first().expect("one step at least");
        if !vars::is_name(name) {
            return Some(Err(no_value(shown)));
        }
        // Nothing but `lower()`, `count()` and `into<T>()` follows the
        // name, and nothing follows the first two but `into<T>()`; what
        // follows a cast is said by its type. A search is written, and
        // `enable` refuses it. A field, or a method of a lazy value, reads
        // a variable that is an `Avatar`, an `Object` or a `Group` through
        // its lookup, and the variable's type says whether it is one.
        let method = |step: &str| step == events::LOWER || step == events::COUNT || is_cast(step) || is_search(step);
        if let Some(first) = after.first().filter(|first| !method(first)) {
            let lazy = lazy_method(first);
            if lazy.is_none() && !named(first) {
                return Some(Err(format!(
                    "`{shown}`: nothing follows a parameter or a global but `{}`, `{}`, `into<T>()`, and a field \
                     after an `Avatar`, an `Object` or a `Group`",
                    events::LOWER,
                    events::COUNT
                )));
            }
            let rest = match lazy {
                Some(_) => &after[1..],
                None => after,
            };
            let read = read_path(shown, rest, braced);
            return Some(read.map(|(path, search)| {
                let held = Word::Held(Box::new(Held {
                    home,
                    name: name.to_string(),
                    method: lazy,
                    path,
                }));
                found(held, search)
            }));
        }
        for pair in after.windows(2) {
            let gives = match pair[0] {
                events::LOWER => "a `string`",
                events::COUNT => "an `int`",
                _ => break,
            };
            if !is_cast(pair[1]) {
                return Some(Err(format!(
                    "`{shown}`: `{}` gives {gives}, which has no `{}`: nothing follows `{}` but `into<T>()`",
                    pair[0], pair[1], pair[0]
                )));
            }
        }
        let read = read_path(shown, after, braced);
        Some(read.map(|(path, search)| {
            let var = Word::Var {
                home,
                name: name.to_string(),
                path,
            };
            found(var, search)
        }))
    }

    /// The value with each `into<Avatar>()`, `into<Group>()` and
    /// `into<Object>()` in its path made the lookup it stands for: the
    /// value before the cast becomes the argument of `lookup()` of
    /// `$grid.avatars`, `$grid.groups` or `$nearby.objects`, written as a
    /// cast, and the method and the steps after the cast follow that
    /// lookup.
    fn cast_lookups(self) -> Word {
        let mut word = match self {
            Word::Find { base, search } => Word::Find {
                base: Box::new(base.cast_lookups()),
                search,
            },
            word => word,
        };
        loop {
            let Some(path) = word.tail_mut() else {
                return word;
            };
            let cast = |step: &PathStep| {
                let into = |of: Collection| *step == PathStep::Into(of.ty());
                Collection::ALL.into_iter().find(|of| into(*of))
            };
            let Some((at, of)) = path.iter().enumerate().find_map(|(at, step)| Some((at, cast(step)?))) else {
                return word;
            };
            let mut after = path.split_off(at);
            after.remove(0);
            let method = match after.first() {
                Some(step) if step.is_lazy_method() => Some(after.remove(0)),
                _ => None,
            };
            word = Word::Grid(Box::new(GridRoot {
                of,
                scan: Scan::Region,
                lookup: GridLookup::Either,
                arg: Arg::Value(word),
                method,
                path: after,
                cast: true,
            }));
        }
    }

    /// The steps at the end of the value, which nothing follows.
    fn tail_mut(&mut self) -> Option<&mut Vec<PathStep>> {
        match self {
            Word::Ev(path) | Word::Me(path) | Word::Var { path, .. } => Some(path),
            Word::Kept(ListRoot { of: Of::Count(path), .. }) => Some(path),
            Word::Kept(ListRoot { of: Of::Find(search), .. }) | Word::Find { search, .. } => Some(&mut search.path),
            Word::Grid(root) => Some(&mut root.path),
            Word::Held(held) => Some(&mut held.path),
            Word::Literal(_) | Word::Kept(_) | Word::Template(_) => None,
        }
    }

    /// Whether this value ends with `lower()`, so that it is a text in
    /// lower case.
    fn lowered(&self) -> bool {
        match self {
            Word::Ev(path) | Word::Me(path) | Word::Var { path, .. } => path.last() == Some(&PathStep::Lower),
            Word::Kept(ListRoot { of: Of::Count(path), .. }) => path.last() == Some(&PathStep::Lower),
            Word::Kept(ListRoot { of: Of::Find(search), .. }) | Word::Find { search, .. } => search.path.last() == Some(&PathStep::Lower),
            Word::Grid(root) => root.path.last() == Some(&PathStep::Lower),
            Word::Held(held) => held.path.last() == Some(&PathStep::Lower),
            Word::Literal(_) | Word::Kept(_) | Word::Template(_) => false,
        }
    }

    /// Reads an argument that has to be a value.
    fn value(text: &str, what: &str) -> Result<Word, String> {
        match Word::read(text)? {
            Word::Literal(_) => Err(format!(
                "`{text}` is no value: {what} is `$ev.FIELD`, `$params.PARAM`, `$globals.NAME`, `$parent.params.PARAM` or `$me`"
            )),
            word => Ok(word),
        }
    }

    /// The type of the value this stands for in a handler for `event`
    /// with these parameters, beside these globals.
    fn ty(&self, event: &EventDef, scope: Scope) -> Result<Type, String> {
        match self {
            Word::Ev(path) => event.resolve(path).map_err(|reason| format!("`{self}`: {reason}")),
            Word::Var { home, name, path } => scope
                .var(*home, name)
                .and_then(|var| events::resolve_after(name, var.ty(), path))
                .map_err(|reason| format!("`{self}`: {reason}")),
            Word::Me(path) => events::own(path).map_err(|reason| format!("`{self}`: {reason}")),
            Word::Kept(kept) => kept.ty(event, scope).map_err(|reason| format!("`{self}`: {reason}")),
            Word::Grid(root) => root.ty(event, scope).map_err(|reason| format!("`{self}`: {reason}")),
            Word::Template(template) => template.ty(event, scope),
            Word::Held(held) => held.ty(self, scope),
            Word::Find { base, search } => {
                let ty = base.ty(event, scope)?;
                let name = search.name();
                Err(match **base {
                    Word::Var { .. } => format!(
                        "`{self}`: `{base}` is {}: `{name}()` is for a list the bot keeps, and `in` for a variable",
                        a_type(ty)
                    ),
                    _ => format!(
                        "`{self}`: `{base}` is {}, and `{name}()` is for a list of records, as the lists the bot keeps \
                         are",
                        a_type(ty)
                    ),
                })
            }
            Word::Literal(_) => Err(format!("`{self}` is a word and has no type")),
        }
    }

    /// The union an event narrowed this value from, if it did: the
    /// `Sender` of `$ev.sender` in a handler for `im:avatar`.
    fn narrowed_from(&self, event: &EventDef) -> Option<Type> {
        match self {
            Word::Ev(path) => event.narrowed_from(path),
            _ => None,
        }
    }

    /// Reads the value this stands for in an event: a value, a lookup
    /// that has to be made first, or a `must()` that cannot give its
    /// value.
    fn value_in(&self, values: &Values, view: &dyn View, scope: Scope) -> Read {
        let outcome = |lookup: &Lookup| values.outcome(lookup);
        match self {
            Word::Ev(path) => Value::Record(values.record.clone()).read(path, &outcome),
            // `state` and `online` are kept beside the avatar, which is
            // absent before the first login.
            Word::Me(path) => match path.split_first() {
                Some((PathStep::Field(first), rest)) if first == "state" => values.state.read(rest, &outcome),
                Some((PathStep::Field(first), rest)) if first == "online" => Value::Bool(values.online).read(rest, &outcome),
                _ => values.me.read(path, &outcome),
            },
            Word::Var { home, name, path } => {
                let var = scope.var(*home, name).ok();
                let value = var.and_then(|var| var.value().cloned()).unwrap_or(Value::Absent);
                value.read(path, &outcome)
            }
            Word::Literal(text) => Read::Value(Value::Text(text.clone())),
            Word::Kept(kept) => kept.value_in(values, view, scope),
            Word::Grid(root) => root.value_in(values, view, scope),
            Word::Template(template) => template.value_in(values, view, scope),
            Word::Held(held) => held.value_in(values, view, scope),
            // `enable` refuses it.
            Word::Find { .. } => Read::Value(Value::Absent),
        }
    }

    /// The value this stands for at a firing, once the lookups it needs
    /// have been made: where `must()` cannot give its value it is absent,
    /// and the firing is given up as for any absent value.
    fn get(&self, values: &Values, view: &dyn View, scope: Scope) -> Value {
        match self.value_in(values, view, scope) {
            Read::Value(value) => value,
            Read::Needs { .. } | Read::Must => Value::Absent,
        }
    }

    /// Whether this is the variable `name` of `home`.
    fn reads(&self, home: Home, name: &str) -> bool {
        match self {
            Word::Var { home: at, name: named, .. } => *at == home && named == name,
            Word::Held(held) => held.home == home && held.name == name,
            Word::Kept(ListRoot { list, of, .. }) => list.reads(home, name) || matches!(of, Of::Find(search) if search.reads(home, name)),
            Word::Find { base, search } => base.reads(home, name) || search.reads(home, name),
            Word::Grid(root) => {
                matches!(&root.arg, Arg::Value(word) if word.reads(home, name))
                    || matches!(&root.scan, Scan::Value(word) if word.reads(home, name))
            }
            Word::Template(template) => template.reads(home, name),
            _ => false,
        }
    }

    /// The values written in it: the argument of a method, a value to
    /// search for, the distance of a `scan()` and a template's values.
    fn inner(&self) -> Vec<&Word> {
        fn arg(arg: &Arg) -> Option<&Word> {
            match arg {
                Arg::Value(word) => Some(word),
                _ => None,
            }
        }
        let mut inner: Vec<&Word> = Vec::new();
        match self {
            Word::Kept(ListRoot { list, of, .. }) => {
                inner.extend(list.word());
                if let Of::Find(search) = of {
                    inner.extend(arg(&search.value));
                }
            }
            Word::Find { base, search } => {
                inner.push(base);
                inner.extend(arg(&search.value));
            }
            Word::Grid(root) => {
                inner.extend(arg(&root.arg));
                if let Scan::Value(word) = &root.scan {
                    inner.push(word);
                }
            }
            Word::Template(template) => inner.extend(template.words()),
            Word::Literal(_) | Word::Ev(_) | Word::Var { .. } | Word::Me(_) | Word::Held(_) => {}
        }
        inner
    }

    /// `$ev` or `$parent.params` where it or a value written in it reads
    /// one: what a body that is no handler's has none of.
    fn outside(&self) -> Option<&'static str> {
        self.outside_of(&[Home::Parent])
    }

    /// `$ev`, or the root of one of `homes`, where it or a value written
    /// in it reads one.
    fn outside_of(&self, homes: &[Home]) -> Option<&'static str> {
        let home = |home: Home| homes.contains(&home).then(|| home.root());
        let own = match self {
            Word::Ev(_) => Some("$ev"),
            Word::Var { home: at, .. } => home(*at),
            Word::Held(held) => home(held.home),
            Word::Kept(ListRoot { list, .. }) => list.outside_of(homes),
            Word::Template(template) => match &**template {
                Template::Var { home: at, .. } => home(*at),
                Template::Written(_) => None,
            },
            _ => None,
        };
        own.or_else(|| self.inner().into_iter().find_map(|word| word.outside_of(homes)))
    }

    /// Reads the arguments of a call: values, and a list the bot keeps
    /// itself, which a parameter that is a list or a set takes.
    fn call_args(args: &[&str]) -> Result<Vec<Word>, String> {
        let arg = |text: &&str| -> Result<Word, String> {
            let bare = match unbraced(text) {
                None => text.to_string(),
                Some(bare) => bare?,
            };
            match ListRoot::read(&bare, &bare, false, false) {
                Some(Ok(kept)) if kept.of == Of::List => Ok(Word::Kept(kept)),
                _ => Word::read(text),
            }
        };
        args.iter().map(arg).collect()
    }

    /// The list the bot keeps it is, itself: an argument of a call.
    fn kept_itself(&self) -> Option<ListSide> {
        match self {
            Word::Kept(kept) if kept.of == Of::List => Some(kept.side()),
            _ => None,
        }
    }

    /// Whether it reads a local, itself or in a value written in it.
    fn reads_locals(&self) -> bool {
        let own = match self {
            Word::Var { home, .. } => *home == Home::Locals,
            Word::Held(held) => held.home == Home::Locals,
            Word::Template(template) => matches!(&**template, Template::Var { home: Home::Locals, .. }),
            Word::Kept(ListRoot { list, .. }) => list.word().is_some_and(Word::reads_locals),
            _ => false,
        };
        own || self.inner().into_iter().any(Word::reads_locals)
    }

    /// Whether it is a template or holds one: as the argument of a
    /// method, a value to search for or the distance of a `scan()`.
    fn holds_template(&self) -> bool {
        let arg = |arg: &Arg| matches!(arg, Arg::Value(word) if word.holds_template());
        let scan = |scan: &Scan| matches!(scan, Scan::Value(word) if word.holds_template());
        match self {
            Word::Template(_) => true,
            Word::Kept(ListRoot { list, of, .. }) => {
                matches!(list, Listed::Objects(at) if scan(at)) || matches!(of, Of::Find(search) if arg(&search.value))
            }
            Word::Find { base, search } => base.holds_template() || arg(&search.value),
            Word::Grid(root) => arg(&root.arg) || scan(&root.scan),
            Word::Literal(_) | Word::Ev(_) | Word::Var { .. } | Word::Me(_) | Word::Held(_) => false,
        }
    }

    /// Whether it has a search, a lookup of the grid or a `scan()` with a
    /// distance, which `show` writes in braces.
    fn searches(&self) -> bool {
        match self {
            Word::Kept(ListRoot { of: Of::Find(_), .. }) | Word::Find { .. } => true,
            Word::Kept(ListRoot { list, .. }) => list.braced(),
            Word::Grid(root) => root.braced(),
            _ => false,
        }
    }

    /// The value as it is written without braces.
    fn write_bare(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rooted = |f: &mut fmt::Formatter<'_>, root: &str, path: &[PathStep]| {
            f.write_str(root)?;
            path.iter().try_for_each(|step| write!(f, ".{step}"))
        };
        match self {
            Word::Literal(text) => f.write_str(&quote(text)),
            Word::Ev(path) => rooted(f, "$ev", path),
            Word::Var { home, name, path } => rooted(f, &format!("{}.{name}", home.root()), path),
            Word::Me(path) => rooted(f, "$me", path),
            Word::Held(held) => rooted(f, &format!("{}.{}", held.home.root(), held.name), &held.steps()),
            Word::Kept(kept) => write!(f, "{kept}"),
            Word::Grid(root) => root.write(f),
            Word::Template(template) => write!(f, "{template}"),
            Word::Find { base, search } => {
                base.write_bare(f)?;
                search.write(f)
            }
        }
    }
}

/// What the lookups of an event came to, shared by every handler the
/// event was handed to.
type Outcomes = Rc<RefCell<HashMap<Lookup, Outcome>>>;

/// What a filter, a pause key and an action read the values of an event
/// from: its record, the bot's own avatar, its state, whether there was a
/// session and whether the lists the bot keeps were ready, as it was
/// when the event arrived, and what the lookups of the event came to.
#[derive(Clone)]
struct Values {
    record: Record,
    /// Absent before the first login.
    me: Value,
    /// `$me.state`: absent where the avatar has no state.
    state: Value,
    /// `$me.online`, and `$friends.ready()`: the bot has the friends
    /// exactly while there is a session.
    online: bool,
    /// `$groups.ready()`.
    groups_ready: bool,
    /// `$nearby.avatars.ready()`.
    nearby_ready: bool,
    /// `$nearby.objects.ready()`.
    objects_ready: bool,
    outcomes: Outcomes,
    /// The lookups of a list whose kept outcome was dropped to ask again,
    /// for a list the bot no longer gave: asked so once until the bot
    /// gives the list.
    again: Rc<RefCell<HashSet<Lookup>>>,
    /// The lines a kept template that does not read wrote to the operator
    /// log for the event: each is written once.
    faults: Rc<RefCell<HashSet<String>>>,
}

impl Values {
    /// Whether a list the bot keeps was ready as the event arrived.
    fn ready(&self, list: &Listed) -> bool {
        match list {
            Listed::Friends => self.online,
            Listed::Groups => self.groups_ready,
            Listed::Nearby => self.nearby_ready,
            Listed::Objects(_) => self.objects_ready,
            Listed::Var { .. } => true,
        }
    }

    fn outcome(&self, lookup: &Lookup) -> Option<Outcome> {
        self.outcomes.borrow().get(lookup).cloned()
    }

    /// Drops the kept outcome of the lookup of a list the bot gives no
    /// more, so that it is asked again: once, until the bot gives the list.
    /// Says whether it was dropped.
    fn ask_again(&self, lookup: Lookup) -> bool {
        if !self.again.borrow_mut().insert(lookup) {
            return false;
        }
        self.outcomes.borrow_mut().remove(&lookup);
        true
    }

    /// The bot gives the list of `lookup`: it may be asked again later.
    fn given(&self, lookup: Lookup) {
        if !self.again.borrow().is_empty() {
            self.again.borrow_mut().remove(&lookup);
        }
    }

    /// Keeps what a lookup came to, for every later reading of the
    /// event, and gives what is kept: what came of it first.
    fn keep(&self, lookup: Lookup, outcome: Outcome) -> Outcome {
        self.outcomes.borrow_mut().entry(lookup).or_insert(outcome).clone()
    }
}

/// A lookup that a value needs before it can be read: the value as it is
/// written, for the log, and whether `must()` asked for it.
#[derive(Debug, Clone, PartialEq)]
struct Need {
    lookup: Lookup,
    word: String,
    must: bool,
}

/// What reading a filter comes to: whether it holds, a lookup it needs
/// first, or a `must()`, written so, that cannot give its value.
#[derive(Debug, Clone, PartialEq)]
enum Got<T> {
    Is(T),
    Needs(Need),
    Must(String),
}

impl<T> Got<T> {
    /// What it needs, with another value where it is decided.
    fn map<U>(self, change: impl FnOnce(T) -> U) -> Got<U> {
        match self {
            Got::Is(value) => Got::Is(change(value)),
            Got::Needs(need) => Got::Needs(need),
            Got::Must(word) => Got::Must(word),
        }
    }
}

/// A word as it writes itself bare.
struct Bare<'a>(&'a Word);

impl fmt::Display for Bare<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.write_bare(f)
    }
}

/// A value is written as it reads again: bare, and in braces where it has
/// a call that needs them.
impl fmt::Display for Word {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.searches() {
            return self.write_bare(f);
        }
        let bare = Bare(self).to_string();
        write!(f, "${{{}}}", bare.strip_prefix('$').unwrap_or(&bare))
    }
}

/// The steps of a path, split at each `.` that is not between brackets
/// or double quotes: `time.zone(UTC).hour` is three.
fn path_steps(path: &str) -> Vec<&str> {
    let mut steps = Vec::new();
    let (mut depth, mut start) = (0usize, 0);
    let (mut quoted, mut escaped) = (false, false);
    for (at, c) in path.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            _ if quoted => {}
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            '.' if depth == 0 => {
                steps.push(&path[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    steps.push(&path[start..]);
    steps
}

/// A word as it has to be written to be one argument again.
fn quote(word: &str) -> String {
    let plain = !word.is_empty() && !word.contains([' ', '\t', '\n', '\r', '"']);
    match plain {
        true => word.to_string(),
        false => format!("\"{}\"", word.replace('\\', "\\\\").replace('"', "\\\"")),
    }
}

/// `count` things, in words.
fn counted(count: usize, one: &str, many: &str) -> String {
    match count {
        1 => format!("1 {one}"),
        count => format!("{count} {many}"),
    }
}

/// The variables a handler reads: its parameters, those of the handler
/// it depends on, and the globals. `Handlers::scope` makes one.
#[derive(Clone, Copy)]
struct Scope<'a> {
    /// The handler's name, for an error.
    handler: &'a str,
    /// The event it is for, which the text of a kept template is typed
    /// for as the value is read.
    event: &'a EventDef,
    params: &'a Vars,
    /// The name and the parameters of the handler it depends on; none
    /// where it depends on none.
    parent: Option<(&'a str, &'a Vars)>,
    globals: &'a Vars,
    /// The handlers' lines for the operator log, which a lookup that fails
    /// at once as the value is read writes its line to.
    log: &'a RefCell<Vec<String>>,
    /// The sub whose parameters `params` are, where it is a sub's body
    /// that is read.
    sub: Option<&'a str>,
    /// The locals in scope.
    locals: Locals<'a>,
}

/// The locals a value may read where it stands.
#[derive(Clone, Copy)]
enum Locals<'a> {
    /// None: a filter, a pause key and a kept template read no local.
    Refused,
    /// Those in scope on a line of a body being checked.
    Checked(&'a LocalScope),
    /// Those of the run being carried out: its frames from the innermost
    /// one a call pushed, and the startup script's under them where the
    /// run is the script's.
    Running { frames: &'a [Frame], script: Option<&'a Vars> },
}

/// Why no local is read where none stands.
const NO_LOCAL_HERE: &str = "a filter, a pause key and a kept template read no local: a local is read as `$locals.NAME` \
     in the body that declares it, from the line after its `local NAME type TYPE`";

impl<'a> Locals<'a> {
    /// The local `name` in scope, or why there is none.
    fn get(self, name: &str) -> Result<&'a Var, String> {
        let found = match self {
            Locals::Refused => return Err(NO_LOCAL_HERE.to_string()),
            Locals::Checked(scope) => scope.vars.get(name),
            Locals::Running { frames, script } => {
                let mut found = frames.iter().rev().find_map(|frame| frame.locals.get(name));
                if found.is_none() {
                    found = script.and_then(|vars| vars.get(name));
                }
                found
            }
        };
        found.ok_or_else(|| VarPlace::Local.none(name))
    }
}

/// The locals in scope on a line of a body being checked: their types,
/// and the line each was declared on, 0 for one of the startup script.
#[derive(Debug, Clone, Default)]
struct LocalScope {
    vars: Vars,
    lines: Vec<(String, u32)>,
}

impl LocalScope {
    /// The locals of the startup script, which its top-level blocks read.
    fn of_script(vars: &Vars) -> LocalScope {
        let mut scope = LocalScope::default();
        for var in vars.iter() {
            scope.declare(var.name(), var.ty(), 0);
        }
        scope
    }

    /// Declares the local `name` on `line`.
    fn declare(&mut self, name: &str, ty: Type, line: u32) {
        self.vars.declare(name, ty);
        self.lines.push((name.to_string(), line));
    }

    /// The error for a local `name` declared where one is in scope; none
    /// where none is.
    fn taken(&self, name: &str) -> Option<String> {
        let (_, line) = self.lines.iter().find(|(named, _)| named == name)?;
        let at = match line {
            0 => "by the startup script, outside every block".to_string(),
            line => format!("on line {line}"),
        };
        Some(format!(
            "a local `{name}` is in scope here already, declared {at}: one name is declared once in a block and the \
             blocks inside it"
        ))
    }
}

impl<'a> Scope<'a> {
    /// A scope with no variables, for a test that reads none.
    #[cfg(test)]
    fn bare() -> Scope<'static> {
        static NONE: std::sync::OnceLock<Vars> = std::sync::OnceLock::new();
        let none = NONE.get_or_init(Vars::default);
        Scope {
            handler: "test",
            event: events::event("im:avatar").expect("an event"),
            params: none,
            parent: None,
            globals: none,
            log: Box::leak(Box::default()),
            sub: None,
            locals: Locals::Refused,
        }
    }

    /// How the place of a variable of `home` is said.
    fn place(&self, home: Home) -> VarPlace<'a> {
        if home == Home::Locals {
            return VarPlace::Local;
        }
        if let (Home::Params, Some(sub)) = (home, self.sub) {
            return VarPlace::Sub(sub);
        }
        match (home, self.parent) {
            (Home::Params, _) | (Home::Parent, None) => VarPlace::Params(self.handler),
            (Home::Parent, Some((parent, _))) => VarPlace::Params(parent),
            (Home::Globals, _) => VarPlace::Globals,
            (Home::Locals, _) => VarPlace::Local,
        }
    }

    /// The variable `name` of `home`, or the error that there is none:
    /// for a parameter of the handler depended on, also that the handler
    /// depends on none.
    fn var(&self, home: Home, name: &str) -> Result<&'a Var, String> {
        let vars = match (home, self.parent) {
            (Home::Locals, _) => return self.locals.get(name),
            (Home::Params, _) => self.params,
            (Home::Globals, _) => self.globals,
            (Home::Parent, Some((_, params))) => params,
            (Home::Parent, None) => {
                return Err(format!(
                    "`{}` depends on no handler, and `{}.{name}` is a parameter of the handler a handler named `A:B` \
                     depends on",
                    self.handler,
                    Home::Parent.root()
                ))
            }
        };
        vars.get(name).ok_or_else(|| self.place(home).none(name))
    }

    /// How the avatar a variable keeps by the name `key` was written.
    fn written(&self, word: &Word, key: &str) -> String {
        match word {
            Word::Var { home, name, .. } => match self.var(*home, name) {
                Ok(var) => var.written(key).to_string(),
                Err(_) => key.to_string(),
            },
            _ => key.to_string(),
        }
    }
}

/// The list a membership test names.
#[derive(Debug, Clone, PartialEq)]
enum Listed {
    /// A parameter or a global that is a list or a set.
    Var { home: Home, name: String },
    /// `$friends`: the avatar's friends.
    Friends,
    /// `$groups`: the groups the avatar is in.
    Groups,
    /// `$nearby.avatars`: the other avatars in the avatar's region.
    Nearby,
    /// `$nearby.objects`: the objects around the avatar, within the
    /// distance of a `scan()` after it.
    Objects(Scan),
}

/// The methods of a list the bot keeps on the right of `in` and `not
/// in`, as an error lists them.
const LIST_METHODS: &str = "`quick()`, `get()` and `must()`";

/// A method after a list the bot keeps: `quick()` reads it as it is,
/// `get()` waits for it where it is not ready, and `must()` does too and
/// turns the event away where it does not come.
#[derive(Debug, Clone, Copy, PartialEq)]
enum ListMethod {
    Quick,
    Get,
    Must,
}

impl ListMethod {
    fn read(method: &str) -> Option<ListMethod> {
        match method {
            "quick()" => Some(ListMethod::Quick),
            "get()" => Some(ListMethod::Get),
            "must()" => Some(ListMethod::Must),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            ListMethod::Quick => "quick()",
            ListMethod::Get => "get()",
            ListMethod::Must => "must()",
        }
    }
}

/// Where a list stands for an event before it is read (`Listed::state`).
#[derive(Debug, Clone, Copy, PartialEq)]
enum ListState {
    /// It is to be read.
    Read,
    /// It is not to be had for the event: what reads it is not decided,
    /// and `must()` turns the event away.
    GivenUp,
    /// `quick()` reads it as it is, and the bot does not know it.
    NotWaited,
    /// It is to be looked up first.
    Needs(Lookup),
}

/// A list of values of the type `element`.
fn element_list(element: Type) -> Type {
    match element {
        Type::Avatar => Type::List(&Type::Avatar),
        Type::Group => Type::List(&Type::Group),
        Type::Object => Type::List(&Type::Object),
        _ => Type::List(&Type::Any),
    }
}

/// The right side of a membership test as it was written: the list, and
/// the method after a list the bot keeps.
#[derive(Debug, Clone, PartialEq)]
struct ListSide {
    list: Listed,
    method: Option<ListMethod>,
}

impl ListSide {
    /// The side as it is written without braces.
    fn write_bare(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.method {
            Some(method) => write!(f, "{}.{}", self.list, method.name()),
            None => write!(f, "{}", self.list),
        }
    }
}

/// A side is written as it reads again: in braces where the list has a
/// `scan()` with a distance.
impl fmt::Display for ListSide {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.list.braced() {
            return self.write_bare(f);
        }
        let bare = match self.method {
            Some(method) => format!("{}.{}", self.list, method.name()),
            None => self.list.to_string(),
        };
        write!(f, "${{{}}}", bare.strip_prefix('$').unwrap_or(&bare))
    }
}

impl Listed {
    /// The lists the bot keeps, in the order errors name them.
    const KEPT: [Listed; 4] = [Listed::Friends, Listed::Groups, Listed::Nearby, Listed::Objects(Scan::Region)];

    /// The lists the bot keeps as an error names them, the last joined
    /// by `last`: "`$friends`, `$groups`, `$nearby.avatars` and
    /// `$nearby.objects`".
    fn names(last: &str) -> String {
        let names: Vec<String> = Listed::KEPT.iter().map(|list| format!("`{list}`")).collect();
        match names.split_last() {
            Some((final_name, [])) => final_name.clone(),
            Some((final_name, rest)) => format!("{} {last} {final_name}", rest.join(", ")),
            None => String::new(),
        }
    }

    /// Splits an argument into the list the bot keeps that it starts
    /// with and what follows that list's name after a `.`: `None` where
    /// it starts with none, and an error for `$nearby` with no field or
    /// another one than `avatars` and `objects`.
    fn split(text: &str) -> Option<Result<(Listed, Option<&str>), String>> {
        for list in Listed::KEPT {
            let name = list.to_string();
            let Some(rest) = text.strip_prefix(name.as_str()) else {
                continue;
            };
            match rest {
                "" => return Some(Ok((list, None))),
                _ => {
                    if let Some(after) = rest.strip_prefix('.') {
                        return Some(Ok((list, Some(after))));
                    }
                }
            }
        }
        let nearby = text == "$nearby" || text.starts_with("$nearby.");
        nearby.then(|| Err(format!("`{text}`: {NEARBY_FIELDS}")))
    }

    /// The type of the elements of a list the bot keeps.
    fn element(&self) -> Option<Type> {
        match self {
            Listed::Friends | Listed::Nearby => Some(Type::Avatar),
            Listed::Groups => Some(Type::Group),
            Listed::Objects(_) => Some(Type::Object),
            Listed::Var { .. } => None,
        }
    }

    /// Whether it is written in braces: with a `scan()` that has a
    /// distance.
    fn braced(&self) -> bool {
        matches!(self, Listed::Objects(scan) if scan.braced())
    }

    /// Whether it is the variable `name` of `home`, or reads it for the
    /// distance of a `scan()`.
    fn reads(&self, home: Home, name: &str) -> bool {
        match self {
            Listed::Var { home: at, name: named } => *at == home && named == name,
            Listed::Objects(Scan::Value(word)) => word.reads(home, name),
            _ => false,
        }
    }

    /// The distance of a `scan()` that is a `$` value.
    fn word(&self) -> Option<&Word> {
        match self {
            Listed::Objects(Scan::Value(word)) => Some(word),
            _ => None,
        }
    }

    /// `$parent.params`, or another root of `homes`, where it is a list of
    /// such a variable, or what `Word::outside_of` finds in the distance
    /// of its `scan()`.
    fn outside_of(&self, homes: &[Home]) -> Option<&'static str> {
        match self {
            Listed::Var { home, .. } if homes.contains(home) => Some(home.root()),
            _ => self.word().and_then(|word| word.outside_of(homes)),
        }
    }

    /// Checks the distance of a `scan()` that is a `$` value: an `int`.
    fn check_scan(&self, event: &EventDef, scope: Scope) -> Result<(), String> {
        let Listed::Objects(Scan::Value(word)) = self else {
            return Ok(());
        };
        let ty = word.ty(event, scope)?;
        match ty.fits(Type::Int) {
            true => Ok(()),
            false => Err(format!("`{word}` is {}, and the distance of `scan()` is an `int`", a_type(ty))),
        }
    }

    /// The list as it is read for an event: with the distance of a
    /// `scan()` that is a `$` value read first, a lazy one as `get()`
    /// reads it. Where it is null the bot does not know the list: it is
    /// absent, and `must()` cannot give it; where it is no distance the
    /// lookup of the list fails.
    fn reached(&self, must: bool, values: &Values, view: &dyn View, scope: Scope) -> Result<Cow<'_, Listed>, Read> {
        let Listed::Objects(Scan::Value(word)) = self else {
            return Ok(Cow::Borrowed(self));
        };
        let reach = match word.value_in(values, view, scope) {
            Read::Value(value) if value.is_absent() => {
                return Err(match must {
                    true => Read::Must,
                    false => Read::Value(Value::Absent),
                })
            }
            Read::Value(Value::Int(metres)) => Reach::metres(metres),
            Read::Value(_) => Reach::NONE,
            other => return Err(other),
        };
        Ok(Cow::Owned(Listed::Objects(Scan::Reached(reach))))
    }

    /// The lookup of the names of every element of a list the bot keeps,
    /// for a list of avatars.
    fn names_lookup(&self) -> Option<Lookup> {
        match self {
            Listed::Friends => Some(Lookup::FriendNames),
            Listed::Nearby => Some(Lookup::NearbyNames),
            Listed::Groups | Listed::Objects(_) | Listed::Var { .. } => None,
        }
    }

    /// The elements of a list the bot keeps as values, in the order the
    /// bot gives them, with what it knows of each now; `None` where it
    /// does not know the list.
    fn elements(&self, view: &dyn View) -> Option<Vec<Value>> {
        match self {
            Listed::Friends => view.friends().map(|avatars| avatars.iter().map(events::Avatar::value).collect()),
            Listed::Groups => view.groups().map(|groups| groups.iter().map(events::Group::value).collect()),
            Listed::Nearby => view
                .nearby_avatars()
                .map(|avatars| avatars.iter().map(events::Avatar::value).collect()),
            Listed::Objects(scan) => view
                .nearby_objects(scan.reach())
                .map(|objects| objects.iter().map(events::Object::value).collect()),
            Listed::Var { .. } => None,
        }
    }

    /// How many elements a list the bot keeps holds, as the bot knows it
    /// now; `None` where it does not know the list.
    fn count(&self, view: &dyn View) -> Option<usize> {
        match self {
            Listed::Friends => view.friend_count(),
            Listed::Groups => view.group_count(),
            Listed::Nearby => view.nearby_count(),
            Listed::Objects(scan) => view.nearby_object_count(scan.reach()),
            Listed::Var { .. } => None,
        }
    }

    /// Where a list the bot keeps stands for an event before it is read,
    /// with `method` after it. In this order: a lookup of the list that
    /// failed for the event is not made again; a list the bot knows is
    /// read, whatever the method; `quick()` does not wait; and otherwise
    /// the list is looked up, unless it was for this event and the bot no
    /// longer knows it since, as when the session ended. The objects
    /// nearby are looked up once more there, as after a teleport in the
    /// action: their lookup found what holds for one stay. A variable is
    /// read.
    fn state(&self, method: Option<ListMethod>, values: &Values, view: &dyn View) -> ListState {
        let Some(lookup) = self.lookup() else {
            return ListState::Read;
        };
        let outcome = values.outcome(&lookup);
        if let Some(Err(_)) = outcome {
            return ListState::GivenUp;
        }
        if Handlers::kept_known(self, view) {
            values.given(lookup);
            return ListState::Read;
        }
        if method == Some(ListMethod::Quick) {
            return ListState::NotWaited;
        }
        match outcome {
            None => ListState::Needs(lookup),
            Some(_) if matches!(self, Listed::Objects(_)) && values.ask_again(lookup) => ListState::Needs(lookup),
            Some(_) => ListState::GivenUp,
        }
    }

    /// The lookup behind a list the bot keeps.
    fn lookup(&self) -> Option<Lookup> {
        match self {
            Listed::Friends => Some(Lookup::Friends),
            Listed::Groups => Some(Lookup::Groups),
            Listed::Nearby => Some(Lookup::Nearby),
            Listed::Objects(scan) => Some(Lookup::Objects(scan.reach())),
            Listed::Var { .. } => None,
        }
    }

    /// Reads the right side of a membership test: a list, and after one
    /// the bot keeps, `quick()`, `get()` or `must()`. In braces it reads
    /// as it would without them.
    fn read(text: &str) -> Result<ListSide, String> {
        match unbraced(text) {
            None => Listed::read_bare(text, text, false),
            Some(bare) => Listed::read_bare(text, &bare?, true),
        }
    }

    fn read_bare(shown: &str, text: &str, braced: bool) -> Result<ListSide, String> {
        match ListRoot::read(shown, text, braced, true) {
            Some(kept) => Ok(kept?.side()),
            None => {
                if VAR_HOMES
                    .iter()
                    .any(|home| text.strip_prefix(home.root()).is_some_and(|rest| rest.starts_with('.')))
                {
                    return match Word::read(text) {
                        Ok(Word::Var { home, name, path }) if path.is_empty() => Ok(ListSide {
                            list: Listed::Var { home, name },
                            method: None,
                        }),
                        // `lower()`, or another method or a field.
                        _ => Err(format!(
                            "`{text}`: only {} take a method; a parameter and a global are read as they are, and \
                             nothing follows them on the right of `in`",
                            Listed::names("and")
                        )),
                    };
                }
                if text == "$grid" || text.starts_with("$grid.") {
                    let field = text.strip_prefix("$grid.").map(|rest| rest.split('.').next().unwrap_or(rest));
                    let which = match field.and_then(|field| Collection::GRID.into_iter().find(|of| of.field() == field)) {
                        Some(of) => format!("the {} of the grid are", of.field()),
                        None => "the avatars and the groups of the grid are".to_string(),
                    };
                    return Err(format!(
                        "`{text}` is no list: {which} looked up one at a time and not listed; {}",
                        list_side()
                    ));
                }
                // A list once was a bare word.
                let base = text.split('.').next().unwrap_or(text);
                if vars::is_name(base) {
                    return Err(format!(
                        "`{text}` is no list: a parameter or a global is written out, `$params.{base}` or \
                         `$globals.{base}`; {}",
                        list_side()
                    ));
                }
                Err(format!("`{text}` is no list: {}", list_side()))
            }
        }
    }
}

impl fmt::Display for Listed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Listed::Var { home, name } => write!(f, "{}.{name}", home.root()),
            Listed::Friends => f.write_str("$friends"),
            Listed::Groups => f.write_str("$groups"),
            Listed::Nearby => f.write_str("$nearby.avatars"),
            Listed::Objects(scan) => {
                f.write_str("$nearby.objects")?;
                scan.write(f)
            }
        }
    }
}

/// What the right side of `is` and `is not` takes, as an error says it.
const IS_SIDE: &str = "`is` takes `null`, `empty` or a type written out, one of `Avatar`, `Object`, `System` and `Group`";

/// The types `is` and `is not` ask about: the members of a union.
const IS_TYPES: [Type; 4] = [Type::Avatar, Type::Object, Type::System, Type::Group];

/// The right side of `is` and `is not`: whether a value is absent,
/// whether it holds anything, or of which sort it is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Is {
    /// `null`: the value is absent.
    Null,
    /// `empty`: a text of no characters, or a list that holds nothing.
    Empty,
    /// `Avatar`, `Object`, `System` or `Group`.
    Type(Type),
}

impl Is {
    /// Reads the word after `is` or `is not`.
    fn read(text: &str) -> Result<Is, String> {
        match text {
            "null" => return Ok(Is::Null),
            "empty" => return Ok(Is::Empty),
            _ => {}
        }
        if let Some(ty) = IS_TYPES.into_iter().find(|ty| ty.name() == text) {
            return Ok(Is::Type(ty));
        }
        match Word::read(text) {
            Ok(Word::Literal(_)) => Err(format!("`{text}`: {IS_SIDE}")),
            _ => Err(format!("`{text}` is a value, and {IS_SIDE}: it compares nothing")),
        }
    }

    /// Whether `is` holds for `value`, or with `affirm` false `is not`:
    /// yes, no, or not decided. `is null` and `is not null` are always
    /// decided; a type is not decided for an absent value, nor for any
    /// other that is no record, and `empty` for any that is neither a
    /// text nor a list, which `enable` keeps out but for the absent one.
    fn holds(self, affirm: bool, value: &Value) -> Option<bool> {
        match self {
            Is::Null => Some(value.is_absent() == affirm),
            Is::Empty => match value {
                Value::Text(text) => Some(text.is_empty() == affirm),
                Value::List(values) => Some(values.is_empty() == affirm),
                _ => None,
            },
            Is::Type(ty) => match value {
                Value::Record(record) => Some((record.ty == ty) == affirm),
                _ => None,
            },
        }
    }
}

impl fmt::Display for Is {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Is::Null => f.write_str("null"),
            Is::Empty => f.write_str("empty"),
            Is::Type(ty) => write!(f, "{ty}"),
        }
    }
}

/// The right side of a test as it was added.
#[derive(Debug, Clone, PartialEq)]
enum Right {
    /// Of every other operator: a word or a value.
    Word(Word),
    /// Of `in` and `not in`.
    List(ListSide),
    /// Of `is` and `is not`.
    Is(Is),
}

/// The left side of a test: a value, or before `is empty` and `is not
/// empty` a list the bot keeps, with its method.
#[derive(Debug, Clone, PartialEq)]
enum Left {
    Value(Word),
    Kept(ListSide),
}

impl fmt::Display for Left {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Left::Value(word) => write!(f, "{word}"),
            Left::Kept(side) => write!(f, "{side}"),
        }
    }
}

/// A test of the filter as it was added.
#[derive(Debug, Clone, PartialEq)]
struct Test {
    left: Left,
    op: FilterOp,
    right: Right,
}

impl Test {
    /// Reads a test as `filter add` and an expression take it: a value on
    /// the left, a list on the right of `in` and `not in`, `null` or a
    /// type on the right of `is` and `is not`, a word or a value on the
    /// right of every other operator.
    fn read(left: &str, op: FilterOp, right: &str) -> Result<Test, String> {
        // Every text contains the empty one: such a test would say
        // nothing, and its `not` form would never hold.
        if op.kind() == OpKind::Text && right.is_empty() {
            return Err(format!(
                "the right side of `{}` is empty, and every text contains the empty text: the test would say nothing",
                op.name()
            ));
        }
        // A list the bot keeps on the left of `is empty` and `is not
        // empty`, read as on the right of `in`; with `ready()` it is the
        // `bool` it is, a value. On the left of any other test it is no
        // value, and `Word::value` says where it stands.
        let bare = match unbraced(left) {
            Some(Ok(bare)) => bare,
            _ => left.to_string(),
        };
        let kept = match ListRoot::read(&bare, &bare, true, false) {
            Some(Ok(kept)) => kept.of == Of::List,
            Some(Err(_)) => Listed::split(&bare).is_some_and(|split| split.is_ok()),
            None => false,
        };
        let left = match op.kind() == OpKind::Is && right == "empty" && kept {
            true => Left::Kept(Listed::read(left)?),
            false => Left::Value(Word::value(left, "the left side of a test")?),
        };
        Ok(Test {
            left,
            op,
            right: match op.kind() {
                OpKind::Membership => Right::List(Listed::read(right)?),
                OpKind::Is => Right::Is(Is::read(right)?),
                _ => Right::Word(Word::read(right)?),
            },
        })
    }

    /// Whether the test reads the variable `name` of `home`, on either
    /// side.
    /// What `Word::outside` finds in either side.
    fn outside(&self) -> Option<&'static str> {
        self.outside_of(&[Home::Parent])
    }

    /// What `Word::outside_of` finds in either side.
    fn outside_of(&self, homes: &[Home]) -> Option<&'static str> {
        let left = match &self.left {
            Left::Value(word) => word.outside_of(homes),
            Left::Kept(side) => side.list.outside_of(homes),
        };
        let right = match &self.right {
            Right::Word(word) => word.outside_of(homes),
            Right::List(side) => side.list.outside_of(homes),
            Right::Is(_) => None,
        };
        left.or(right)
    }

    fn reads(&self, home: Home, name: &str) -> bool {
        let left = match &self.left {
            Left::Value(word) => word.reads(home, name),
            Left::Kept(side) => side.list.reads(home, name),
        };
        let right = match &self.right {
            Right::Word(word) => word.reads(home, name),
            Right::List(side) => side.list.reads(home, name),
            Right::Is(_) => false,
        };
        left || right
    }
}

impl fmt::Display for Test {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} ", self.left, self.op.name())?;
        match &self.right {
            Right::Word(word) => write!(f, "{word}"),
            Right::List(list) => write!(f, "{list}"),
            Right::Is(is) => write!(f, "{is}"),
        }
    }
}

/// An expression of tests as it was added: tests joined with `and` and
/// `or`, and the brackets where they were written.
#[derive(Debug, Clone, PartialEq)]
enum Expr {
    Test(Test),
    /// Two parts or more, each of which has to hold.
    And(Vec<Expr>),
    /// Two parts or more, one of which has to hold.
    Or(Vec<Expr>),
    /// `( ... )`
    Bracket(Box<Expr>),
    /// `not` and the factor after it: a test, a bracket or another `not`.
    Not(Box<Expr>),
}

impl Expr {
    /// The tests of the expression, in the order they were written.
    fn tests(&self) -> Vec<&Test> {
        match self {
            Expr::Test(test) => vec![test],
            Expr::And(parts) | Expr::Or(parts) => parts.iter().flat_map(Expr::tests).collect(),
            Expr::Bracket(inner) | Expr::Not(inner) => inner.tests(),
        }
    }
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let joined = |parts: &[Expr], word: &str| parts.iter().map(Expr::to_string).collect::<Vec<_>>().join(word);
        match self {
            Expr::Test(test) => write!(f, "{test}"),
            Expr::And(parts) => f.write_str(&joined(parts, " and ")),
            Expr::Or(parts) => f.write_str(&joined(parts, " or ")),
            Expr::Bracket(inner) => write!(f, "( {inner} )"),
            Expr::Not(inner) => write!(f, "not {inner}"),
        }
    }
}

/// Reads the words of `filter expression`: an expression is terms joined
/// by `or` or `||`, a term factors joined by `and` or `&&`, and a factor
/// `( EXPRESSION )`, a test, three words or four with `not`, or `not` or
/// `!` and a factor.
struct Reader<'a> {
    words: &'a [String],
    at: usize,
}

impl Reader<'_> {
    fn read(words: &[String]) -> Result<Expr, String> {
        let mut reader = Reader { words, at: 0 };
        let expr = reader.any()?;
        match reader.peek() {
            None => Ok(expr),
            Some(")") => Err("`)` closes no `(`: a bracket stands in pairs".to_string()),
            Some(word) => Err(format!("`{word}`: `and` or `or` is expected between two tests")),
        }
    }

    fn peek(&self) -> Option<&str> {
        self.words.get(self.at).map(String::as_str)
    }

    fn joins(word: Option<&str>, words: [&str; 2]) -> bool {
        word.is_some_and(|word| words.contains(&word))
    }

    /// Terms joined by `or`.
    fn any(&mut self) -> Result<Expr, String> {
        let mut parts = vec![self.all()?];
        while Reader::joins(self.peek(), ["or", "||"]) {
            self.at += 1;
            parts.push(self.all()?);
        }
        Ok(match parts.len() {
            1 => parts.remove(0),
            _ => Expr::Or(parts),
        })
    }

    /// Factors joined by `and`.
    fn all(&mut self) -> Result<Expr, String> {
        let mut parts = vec![self.factor()?];
        while Reader::joins(self.peek(), ["and", "&&"]) {
            self.at += 1;
            parts.push(self.factor()?);
        }
        Ok(match parts.len() {
            1 => parts.remove(0),
            _ => Expr::And(parts),
        })
    }

    fn factor(&mut self) -> Result<Expr, String> {
        match self.peek() {
            None if self.words.is_empty() => {
                Err("a test is expected: `handler NAME filter expression LEFT OP RIGHT [and|or ...]`".to_string())
            }
            None => Err("a test is expected at the end of the expression".to_string()),
            Some("(") => {
                self.at += 1;
                let inner = self.any()?;
                match self.peek() {
                    Some(")") => {
                        self.at += 1;
                        Ok(Expr::Bracket(Box::new(inner)))
                    }
                    None => Err("a `)` is missing: a `(` is not closed".to_string()),
                    Some(word) => Err(format!("`{word}`: `and`, `or` or `)` is expected after a test")),
                }
            }
            Some(")") => Err("a test is expected where `)` stands".to_string()),
            // `not` takes the one factor after it, and so binds before
            // `and`.
            Some(word @ ("not" | "!")) => {
                let word = word.to_string();
                self.at += 1;
                match self.peek() {
                    None | Some(")" | "and" | "&&" | "or" | "||") => Err(format!("a test or a `(` is expected after `{word}`")),
                    Some(_) => Ok(Expr::Not(Box::new(self.factor()?))),
                }
            }
            // `!` before a test or a bracket, with no space: where a test
            // starts, `!=` is no operator but a word.
            Some(word) if word.len() > 1 && word.starts_with('!') && word != "!=" => Err(format!(
                "`{word}`: `!` is a word of its own, with a space after it, as in `! ( ... )`; a text that starts \
                 with `!` stands on the right of an operator"
            )),
            Some(word @ ("and" | "&&" | "or" | "||")) => Err(format!("a test is expected where `{word}` stands")),
            Some(_) => self.test().map(Expr::Test),
        }
    }

    /// A word of a test: a bracket at its edge is refused, since a
    /// bracket is a word of its own.
    fn word(&mut self, test: &[&str]) -> Result<String, String> {
        let Some(word) = self.words.get(self.at) else {
            return Err(format!("the test `{}` ends too soon: a test is `LEFT OP RIGHT`", test.join(" ")));
        };
        // A method at the end of a path, `$groups.quick()`, is no
        // bracket, and nor is `zone(UTC)`: `name(...)` is a step.
        let method = |word: &str| {
            let steps = path_steps(word);
            steps.len() > 1
                && steps.last().is_some_and(|last| {
                    last.strip_suffix(')')
                        .and_then(|last| last.split_once('('))
                        .is_some_and(|(name, _)| !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
                })
        };
        let edged = word.len() > 1 && (word.starts_with(['(', ')']) || (word.ends_with(['(', ')']) && !method(word)));
        if edged {
            return Err(format!(
                "`{word}`: a bracket is a word of its own, with a space on each side; a text with a bracket at its \
                 edge is compared with `filter add`"
            ));
        }
        self.at += 1;
        Ok(word.clone())
    }

    fn test(&mut self) -> Result<Test, String> {
        let left = self.word(&[])?;
        let first = self.word(&[&left])?;
        let op = match first.as_str() {
            "not" => {
                let second = self.word(&[&left, &first])?;
                if second == "is" {
                    return Err(FilterOp::not_is(&left, self.peek().unwrap_or("null")));
                }
                FilterOp::written(&["not", &second])
                    .ok_or_else(|| format!("`not {second}` is no operator; the operators are {}", FilterOp::NAMES))?
            }
            // `is not` has its `not` after `is`.
            "is" if self.peek() == Some("not") => {
                self.at += 1;
                FilterOp::IsNot
            }
            word => FilterOp::written(&[word]).ok_or_else(|| format!("`{word}` is no operator; the operators are {}", FilterOp::NAMES))?,
        };
        let right = self.word(&[&left, op.name()])?;
        Test::read(&left, op, &right)
    }
}

/// An entry of a filter: a test, or an expression of tests.
#[derive(Debug, Clone, PartialEq)]
enum Entry {
    Test(Test),
    Expression(Expr),
}

impl Entry {
    /// Its tests, in the order they were written.
    fn tests(&self) -> Vec<&Test> {
        match self {
            Entry::Test(test) => vec![test],
            Entry::Expression(expr) => expr.tests(),
        }
    }

    /// `test` or `expression`, as an answer names it.
    fn what(&self) -> &'static str {
        match self {
            Entry::Test(_) => "test",
            Entry::Expression(_) => "expression",
        }
    }
}

impl fmt::Display for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Entry::Test(test) => write!(f, "{test}"),
            Entry::Expression(expr) => write!(f, "{expr}"),
        }
    }
}

/// The entries of a filter, counted in words: `2 tests`, `1 test and 1
/// expression`.
fn entries_words(filter: &[Entry]) -> String {
    let expressions = filter.iter().filter(|entry| matches!(entry, Entry::Expression(_))).count();
    let tests = counted(filter.len() - expressions, "test", "tests");
    match (filter.len() - expressions, expressions) {
        (_, 0) => tests,
        (0, _) => counted(expressions, "expression", "expressions"),
        _ => format!("{tests} and {}", counted(expressions, "expression", "expressions")),
    }
}

/// What an enabled handler compares the left side of a test with.
#[derive(Debug, Clone, PartialEq)]
enum Against {
    /// A written right side, read as the left side's type.
    Written(Value),
    /// A value of the event, a parameter or the bot's own avatar.
    Value(Word),
    /// A list, read when the event arrives, as it was written.
    List(ListSide),
    /// `null`, `empty` or a type, after `is` and `is not`.
    Is(Is),
}

/// A test as an enabled handler reads it.
#[derive(Debug, Clone, PartialEq)]
struct Check {
    left: Left,
    op: FilterOp,
    right: Against,
}

/// An entry of the filter as an enabled handler reads it: a test, or
/// parts of which every one or one has to hold.
#[derive(Debug, Clone, PartialEq)]
enum Reading {
    Test(Check),
    /// `not` over a part.
    Not(Box<Reading>),
    All(Vec<Reading>),
    Any(Vec<Reading>),
}

/// A command of an action.
#[derive(Debug, Clone, PartialEq)]
enum Command {
    /// `im [--type TYPE] AVATAR MESSAGE...`
    Im { kind: ImType, to: Word, text: Vec<Word> },
    /// `say [/CHANNEL] WORD...`, `shout WORD...` or `whisper WORD...`:
    /// one line of local chat.
    Say {
        /// The command as it was written: `say`, `shout` or `whisper`.
        name: &'static str,
        /// What the first word of `say` named, as it was written: `/5`,
        /// `/shout`. None where it named nothing.
        prefix: Option<String>,
        channel: i32,
        /// 0 whisper, 1 say, 2 shout.
        volume: u8,
        text: Vec<Word>,
    },
    /// `group chat GROUP WORD...`: one line in a group's chat. The group
    /// is written out, a name or a UUID, or a value that is a `Group`.
    GroupChat { group: Word, text: Vec<Word> },
    /// `handler TARGET pause start KEY...`
    PauseStart { handler: Target, keys: Vec<Word> },
    /// `handler TARGET pause reset`
    PauseReset { handler: Target },
    /// `handler TARGET param PARAM FORM` or `global NAME FORM`, with FORM
    /// one of `set`, `add`, `remove` and `clear`: the words as they were
    /// written.
    Write { place: WritePlace, name: String, form: WriteForm },
    /// `accept REQUEST [KIND...]`: with kinds, those of a script's
    /// request to grant, and no other.
    Accept { request: Word, kinds: Vec<Word> },
    /// `decline REQUEST`
    Decline(Word),
    /// `pay AMOUNT avatar AVATAR [-d WORD...]` or `pay AMOUNT object
    /// OBJECT`: a written amount, a written avatar and a written object's
    /// UUID were read when the action was set.
    Pay {
        amount: Word,
        to: PayWord,
        /// The option as it was written, `-d` or `--desc`, and the words
        /// of the description.
        description: Option<(&'static str, Vec<Word>)>,
    },
    /// `dialog answer DIALOG LABEL [INDEX]`: the dialog is a value, and a
    /// written index is digits.
    DialogAnswer { dialog: Word, label: Word, index: Option<Word> },
    /// `dialog ignore DIALOG`
    DialogIgnore(Word),
    /// `tp LOCATION`, `tp POSITION [REGION...]` or `tp X Y [Z]
    /// [REGION...]`: the words as they were written. Which form they make
    /// depends on the types of their values, which `Handlers::tp_place`
    /// reads.
    Tp(Vec<Word>),
    /// `sit OBJECT` or `sit ground`.
    Sit(Seat),
    /// `stand`
    Stand,
    /// `home`
    Home,
    /// `tplm ITEM`: a landmark of the inventory.
    Tplm(Word),
    /// `requesttp AVATAR [WORD...]`, `sendtp AVATAR [WORD...]` or
    /// `addfriend AVATAR [WORD...]`: the avatar written out or a value
    /// that is an `Avatar`, and the words of the message, each written
    /// out or a value that is a `string`.
    ToAvatar {
        /// The command as it was written.
        name: &'static str,
        to: Word,
        text: Vec<Word>,
    },
    /// `touch OBJECT [--prim NAME] [--face N] [--at U,V]`: a UUID written
    /// out or a value that is an `Object`, and the options as they were written,
    /// which the `touch` command read when the action was set.
    Touch { object: Word, options: Vec<String> },
    /// `group invite GROUP AVATAR`: each written out or a value.
    GroupInvite { group: Word, avatar: Word },
    /// `attach ITEM [BODY PART...]`: the words of the body part written
    /// out.
    Attach { item: Word, part: Vec<String> },
    /// `wear ITEM`
    Wear(Word),
    /// `detach WHAT...`: one item, or the written words of a body part or
    /// a kind of clothing.
    Detach(Vec<Word>),
    /// `anim play ITEM` or `anim stop ITEM`.
    Anim { stop: bool, item: Word },
    /// `sound ITEM`
    Sound(Word),
    /// `ding FILE SINK [SINK...]`: the file written out or a value that is
    /// a `string`, and the sinks written out, read when the action was
    /// set.
    Ding { file: Word, sinks: Vec<ding::Sink> },
    /// `sleep DURATION`: a duration written out, read when the action was
    /// set, or a value that is a `duration`.
    Sleep(Word),
    /// A form of `handler` that changes a handler, other than those that
    /// read values of the firing and the action: carried out as the
    /// operator's, with its words taken as they were written.
    Handler {
        handler: Target,
        form: HandlerForm,
        /// The words after the handler, as they were written.
        words: Vec<String>,
    },
    /// `handler TARGET action BODY`, a block among them, or `handler
    /// TARGET action COMMAND...`: the words after `action` as they were
    /// written, and the action they make, read when this action was set.
    Block {
        handler: Target,
        words: Vec<String>,
        steps: Vec<Step>,
    },
    /// An `if` block: the branches with their conditions, in order, and
    /// the steps of `else`.
    If {
        branches: Vec<(Expr, Arc<[Step]>)>,
        otherwise: Option<Arc<[Step]>>,
    },
    /// `call NAME ARG...`, written with `call` or without: the sub and the
    /// words of its arguments.
    Call { sub: String, args: Vec<Word> },
    /// `local NAME type TYPE`: a local of the block it stands in. Its
    /// other forms are writes (`WritePlace::Local`).
    Local { name: String, ty: Type },
    /// `return`: out of the action, the sub or the top-level block.
    Return,
    /// A `for` block: the loop variable, what it goes through, and the
    /// steps of its body.
    For { var: String, over: Over, body: Arc<[Step]> },
}

/// What a `for` block goes through: a list the bot keeps, with its
/// method, or a value that is a list, a variable or a list of values of
/// the event.
#[derive(Debug, Clone, PartialEq)]
enum Over {
    Kept(ListSide),
    Value(Word),
}

impl Over {
    /// Reads the value after `in`.
    fn read(text: &str) -> Result<Over, String> {
        let bare = match unbraced(text) {
            None => text.to_string(),
            Some(bare) => bare?,
        };
        if let Some(split) = Listed::split(&bare) {
            split?;
            return Listed::read(text).map(Over::Kept);
        }
        match Word::read(text)? {
            word @ (Word::Var { .. } | Word::Ev(_)) => Ok(Over::Value(word)),
            Word::Literal(_) => Err(format!("`{text}` is a word written out, and {FOR_VALUES}")),
            word => Err(format!("`{word}` is no list: {FOR_VALUES}")),
        }
    }

    /// The words it reads: the value, or the distance of a `scan()`.
    fn words(&self) -> Vec<&Word> {
        match self {
            Over::Value(word) => vec![word],
            Over::Kept(side) => side.list.word().into_iter().collect(),
        }
    }
}

impl fmt::Display for Over {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Over::Kept(side) => write!(f, "{side}"),
            Over::Value(word) => write!(f, "{word}"),
        }
    }
}

/// What a `for` block goes through, as an error says it.
const FOR_VALUES: &str = "a for block goes through a list or a set (`$params.NAME`, `$globals.NAME`, \
     `$parent.params.NAME` or `$locals.NAME`), a list the bot keeps (`$friends`, `$groups`, `$nearby.avatars` and \
     `$nearby.objects`, with a method or without) or a list of values of the event, as `$ev.permissions`";

impl Command {
    /// Whether it moves the avatar, or has the bot move it: `tp`, `tplm`,
    /// `requesttp`, `sit`, `stand` and `home`, each of which fires a
    /// `moved` event.
    fn moves(&self) -> bool {
        match self {
            Command::Tp(_) | Command::Tplm(_) | Command::Sit(_) | Command::Stand | Command::Home => true,
            Command::ToAvatar { name, .. } => *name == "requesttp",
            _ => false,
        }
    }

    /// The words it reads, in the order they are written.
    fn words(&self) -> Vec<&Word> {
        let mut words: Vec<&Word> = Vec::new();
        match self {
            Command::Im { to, text, .. } | Command::ToAvatar { to, text, .. } => {
                words.push(to);
                words.extend(text);
            }
            Command::Say { text, .. } | Command::Tp(text) | Command::Detach(text) => words.extend(text),
            Command::GroupChat { group, text } => {
                words.push(group);
                words.extend(text);
            }
            Command::PauseStart { keys, .. } => words.extend(keys),
            Command::Write { form, .. } => words.extend(form.words()),
            Command::For { over, .. } => words.extend(over.words()),
            Command::Local { .. } | Command::Return => {}
            Command::PauseReset { .. }
            | Command::Stand
            | Command::Home
            | Command::Sit(Seat::Ground(_))
            | Command::Handler { .. }
            | Command::Block { .. }
            | Command::If { .. } => {}
            Command::Call { args, .. } => words.extend(args),
            Command::Accept { request, kinds } => {
                words.push(request);
                words.extend(kinds);
            }
            Command::Decline(word)
            | Command::DialogIgnore(word)
            | Command::Tplm(word)
            | Command::Wear(word)
            | Command::Sound(word)
            | Command::Ding { file: word, .. }
            | Command::Sleep(word)
            | Command::Sit(Seat::Object(word))
            | Command::Touch { object: word, .. }
            | Command::Attach { item: word, .. }
            | Command::Anim { item: word, .. } => words.push(word),
            Command::Pay { amount, to, description } => {
                words.push(amount);
                words.push(match to {
                    PayWord::Avatar(word) | PayWord::Object(word) => word,
                });
                if let Some((_, text)) = description {
                    words.extend(text);
                }
            }
            Command::DialogAnswer { dialog, label, index } => {
                words.push(dialog);
                words.push(label);
                words.extend(index);
            }
            Command::GroupInvite { group, avatar } => {
                words.push(group);
                words.push(avatar);
            }
        }
        words
    }
}

/// The place of a `tp` of an action, in the form its words make with the
/// types of their values.
#[derive(Debug, Clone, Copy, PartialEq)]
enum TpPlace<'a> {
    /// `tp LOCATION`: a value that is a `Location`.
    Location(&'a Word),
    /// `tp POSITION [REGION...]`: a value that is a `Vector`, and the
    /// words of the region.
    Position { at: &'a Word, region: &'a [Word] },
    /// `tp X Y [Z] [REGION...]`: each coordinate written out or a value
    /// that is a `float`, and the words of the region.
    Coordinates {
        x: &'a Word,
        y: &'a Word,
        z: Option<&'a Word>,
        region: &'a [Word],
    },
}

/// What a `sit` of an action sits on.
#[derive(Debug, Clone, PartialEq)]
enum Seat {
    /// A UUID written out, or a value that is an `Object`.
    Object(Word),
    /// `ground`, as it was written.
    Ground(String),
}

/// The handler a `handler` command of an action names, as it was
/// written: the handler whose action it is, the one that handler depends
/// on, or a handler of the family by its name. It is kept so, and `show`
/// gives it back so; `Target::of` says which handler it is.
#[derive(Debug, Clone, PartialEq)]
enum Target {
    This,
    Parent,
    Named(String),
}

impl Target {
    /// Reads the word after `handler` in the action of the handler
    /// `own`: any handler, by name, as `this`, or, where it depends on
    /// one, as `parent`.
    fn read(word: &str, own: &str) -> Result<Target, String> {
        match word {
            THIS | PARENT if own.is_empty() => Err(format!(
                "`{word}` names no handler here: a sub has no event and no handler, and nor has an `if` block outside \
                 every body; a handler is named by its name"
            )),
            THIS => Ok(Target::This),
            PARENT if base(own) == own => Err(format!(
                "`{PARENT}` is the handler that `{own}` depends on, and `{own}` depends on no handler: `{PARENT}` \
                 stands in the action of a handler named `A:B`, for `A`"
            )),
            PARENT => Ok(Target::Parent),
            named => {
                check_name(named)?;
                Ok(Target::Named(named.to_string()))
            }
        }
    }

    /// Whether the handler it is in the action of `own` is of the family
    /// of `own`.
    fn in_family(&self, own: &str) -> bool {
        base(self.of(own)) == base(own)
    }

    /// The name of the handler it is in the action of the handler `own`.
    fn of<'a>(&'a self, own: &'a str) -> &'a str {
        match self {
            Target::This => own,
            Target::Parent => base(own),
            Target::Named(name) => name,
        }
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Target::This => f.write_str(THIS),
            Target::Parent => f.write_str(PARENT),
            Target::Named(name) => f.write_str(name),
        }
    }
}

/// The variable a write of an action changes: a parameter of a handler of
/// its family, or a global.
#[derive(Debug, Clone, PartialEq)]
enum WritePlace {
    Param(Target),
    Global,
    /// A local in scope.
    Local,
}

/// What a write of an action does, with the words of its values as they
/// were written.
#[derive(Debug, Clone, PartialEq)]
enum WriteForm {
    Set(Vec<Word>),
    Add(Vec<Word>),
    Remove(Vec<Word>),
    Clear,
}

impl WriteForm {
    /// Reads the words after the variable's name: `at` is the command up
    /// to the name, for an error.
    fn read(at: &str, words: &[&str]) -> Result<WriteForm, String> {
        let values = |words: &[&str]| words.iter().map(|word| Word::read(word)).collect::<Result<Vec<Word>, String>>();
        Ok(match words {
            ["set", rest @ ..] if !rest.is_empty() => WriteForm::Set(values(rest)?),
            ["add", rest @ ..] if !rest.is_empty() => WriteForm::Add(values(rest)?),
            ["remove", rest @ ..] if !rest.is_empty() => WriteForm::Remove(values(rest)?),
            [form @ ("set" | "add" | "remove")] => return Err(format!("`{at} {form}` takes one value or more; {WRITE_FORMS}")),
            ["clear"] => WriteForm::Clear,
            ["clear", ..] => return Err(format!("`{at} clear` takes no arguments")),
            [] => return Err(format!("`{at}` is followed by no form; {WRITE_FORMS}")),
            [form @ ("type" | "delete" | "show"), ..] => return Err(format!("`{form}` is no form for an action: {WRITE_FORMS}")),
            [form, ..] => return Err(format!("`{form}` is no form of a variable; {WRITE_FORMS}")),
        })
    }

    /// The word of the form.
    fn verb(&self) -> &'static str {
        match self {
            WriteForm::Set(_) => "set",
            WriteForm::Add(_) => "add",
            WriteForm::Remove(_) => "remove",
            WriteForm::Clear => "clear",
        }
    }

    /// The words of its values.
    fn words(&self) -> &[Word] {
        match self {
            WriteForm::Set(words) | WriteForm::Add(words) | WriteForm::Remove(words) => words,
            WriteForm::Clear => &[],
        }
    }
}

/// A value of a write of an action as the firing read it: a word written
/// out, or what a `$` value stood for, as it was written, with each of
/// its values (several for a list) and how a name among them was written.
enum Given {
    Written(String),
    Values(String, Vec<(String, Value)>),
}

/// Whom a `pay` of an action pays.
#[derive(Debug, Clone, PartialEq)]
enum PayWord {
    Avatar(Word),
    Object(Word),
}

/// A word of a command as it was written, put back in double quotes
/// where it has to be to be read again as one word.
fn written(word: &str) -> String {
    russel_core::control::quoted(word)
}

/// One command of an action, with whether its refusal ends the action
/// and whether its answer is waited for.
#[derive(Debug, Clone)]
struct Step {
    /// Marked with `try`: a refusal does not end the action.
    attempt: bool,
    /// Marked with `spawn`: an answer that does not come at once is not
    /// waited for.
    spawned: bool,
    command: Command,
    /// Its line in the body it was written in, from 1; 0 for an action
    /// written as one command.
    line: u32,
}

/// Two steps are the same command where they are written alike, on
/// whichever line.
impl PartialEq for Step {
    fn eq(&self, other: &Step) -> bool {
        (self.attempt, self.spawned, &self.command) == (other.attempt, other.spawned, &other.command)
    }
}

impl Step {
    /// Its first line, as `lines` gives it: the step itself, or the
    /// opening line of a block.
    fn head(&self) -> String {
        self.lines().into_iter().next().unwrap_or_default()
    }

    /// It and the steps of its `if` blocks, at any depth, in the order
    /// they are written; not the steps of a block for another action.
    fn deep(&self) -> Vec<&Step> {
        let mut steps = vec![self];
        match &self.command {
            Command::If { branches, otherwise } => {
                for inner in branches.iter().map(|(_, steps)| steps).chain(otherwise) {
                    steps.extend(inner.iter().flat_map(Step::deep));
                }
            }
            Command::For { body, .. } => steps.extend(body.iter().flat_map(Step::deep)),
            _ => {}
        }
        steps
    }

    /// The tests of the conditions of its `if` block, none for another
    /// step.
    fn tests(&self) -> Vec<&Test> {
        match &self.command {
            Command::If { branches, .. } => branches.iter().flat_map(|(expr, _)| expr.tests()).collect(),
            _ => Vec::new(),
        }
    }

    /// The lines it is shown in: one, or for a block its opening line,
    /// its commands two blanks further in, and `end action`; for an `if`
    /// block each branch's line, its commands two blanks further in, and
    /// `end if`.
    fn lines(&self) -> Vec<String> {
        let indented = |steps: &[Step]| {
            steps
                .iter()
                .flat_map(Step::lines)
                .map(|line| format!("  {line}"))
                .collect::<Vec<_>>()
        };
        if let Command::If { branches, otherwise } = &self.command {
            let mut lines = Vec::new();
            for (number, (expr, steps)) in branches.iter().enumerate() {
                let word = if number == 0 { "if" } else { "elif" };
                lines.push(format!("{word} {expr}"));
                lines.extend(indented(steps));
            }
            if let Some(steps) = otherwise {
                lines.push("else".to_string());
                lines.extend(indented(steps));
            }
            lines.push("end if".to_string());
            return lines;
        }
        if let Command::For { var, over, body } = &self.command {
            let mut lines = vec![format!("for {var} in {over}")];
            lines.extend(indented(body));
            lines.push("end for".to_string());
            return lines;
        }
        let Command::Block { handler, words, steps } = &self.command else {
            return vec![self.to_string()];
        };
        let mark = match (self.attempt, self.spawned) {
            (true, _) => "try ",
            _ => "",
        };
        if words.len() != 1 {
            let words: Vec<String> = words.iter().map(|word| written(word)).collect();
            return vec![format!("{mark}handler {handler} action {}", words.join(" "))];
        }
        let mut lines = vec![format!("{mark}handler {handler} action")];
        lines.extend(steps.iter().flat_map(Step::lines).map(|line| format!("  {line}")));
        lines.push("end action".to_string());
        lines
    }

    /// It on one line, for the operator log and the answer of `action`:
    /// its lines without their indentation, joined with `; `.
    fn one_line(&self) -> String {
        let lines = self.lines();
        lines.iter().map(|line| line.trim_start()).collect::<Vec<_>>().join("; ")
    }
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Command::Block { .. } | Command::If { .. } | Command::For { .. } = &self.command {
            return f.write_str(&self.lines().join("\n"));
        }
        if self.attempt {
            f.write_str("try ")?;
        }
        if self.spawned {
            f.write_str("spawn ")?;
        }
        let words = |words: &[Word]| words.iter().map(Word::to_string).collect::<Vec<_>>().join(" ");
        match &self.command {
            Command::Im { kind, to, text } => {
                f.write_str("im ")?;
                if *kind != ImType::Default {
                    write!(f, "--type {} ", kind.name())?;
                }
                write!(f, "{to} {}", words(text))
            }
            Command::Say { name, prefix, text, .. } => {
                f.write_str(name)?;
                if let Some(prefix) = prefix {
                    write!(f, " {prefix}")?;
                }
                write!(f, " {}", words(text))
            }
            Command::GroupChat { group, text } => write!(f, "group chat {group} {}", words(text)),
            Command::PauseStart { handler, keys } if keys.is_empty() => write!(f, "handler {handler} pause start"),
            Command::PauseStart { handler, keys } => write!(f, "handler {handler} pause start {}", words(keys)),
            Command::PauseReset { handler } => write!(f, "handler {handler} pause reset"),
            Command::Write { place, name, form } => {
                match place {
                    WritePlace::Param(handler) => write!(f, "handler {handler} param {name} {}", form.verb())?,
                    WritePlace::Global => write!(f, "global {name} {}", form.verb())?,
                    WritePlace::Local => write!(f, "local {name} {}", form.verb())?,
                }
                match form.words() {
                    [] => Ok(()),
                    values => write!(f, " {}", words(values)),
                }
            }
            Command::Accept { request, kinds } => {
                write!(f, "accept {request}")?;
                kinds.iter().try_for_each(|kind| write!(f, " {kind}"))
            }
            Command::Decline(request) => write!(f, "decline {request}"),
            Command::Pay { amount, to, description } => {
                match to {
                    PayWord::Avatar(avatar) => write!(f, "pay {amount} avatar {avatar}")?,
                    PayWord::Object(object) => write!(f, "pay {amount} object {object}")?,
                }
                match description {
                    Some((option, text)) => write!(f, " {option} {}", words(text)),
                    None => Ok(()),
                }
            }
            Command::DialogAnswer { dialog, label, index } => {
                write!(f, "dialog answer {dialog} {label}")?;
                match index {
                    Some(index) => write!(f, " {index}"),
                    None => Ok(()),
                }
            }
            Command::DialogIgnore(dialog) => write!(f, "dialog ignore {dialog}"),
            Command::Tp(place) => write!(f, "tp {}", words(place)),
            Command::Sit(Seat::Object(object)) => write!(f, "sit {object}"),
            Command::Sit(Seat::Ground(ground)) => write!(f, "sit {ground}"),
            Command::Stand => f.write_str("stand"),
            Command::Home => f.write_str("home"),
            Command::Tplm(item) => write!(f, "tplm {item}"),
            Command::ToAvatar { name, to, text } if text.is_empty() => write!(f, "{name} {to}"),
            Command::ToAvatar { name, to, text } => write!(f, "{name} {to} {}", words(text)),
            Command::Touch { object, options } => {
                write!(f, "touch {object}")?;
                options.iter().try_for_each(|option| write!(f, " {}", quote(option)))
            }
            Command::GroupInvite { group, avatar } => write!(f, "group invite {group} {avatar}"),
            Command::Attach { item, part } => {
                write!(f, "attach {item}")?;
                part.iter().try_for_each(|word| write!(f, " {}", quote(word)))
            }
            Command::Wear(item) => write!(f, "wear {item}"),
            Command::Detach(what) => write!(f, "detach {}", words(what)),
            Command::Anim { stop: false, item } => write!(f, "anim play {item}"),
            Command::Anim { stop: true, item } => write!(f, "anim stop {item}"),
            Command::Sound(item) => write!(f, "sound {item}"),
            Command::Ding { file, sinks } => {
                write!(f, "ding {file}")?;
                sinks.iter().try_for_each(|sink| write!(f, " {}", sink.name()))
            }
            Command::Sleep(length) => write!(f, "sleep {length}"),
            Command::Handler { handler, words, .. } => {
                let words: Vec<String> = words.iter().map(|word| written(word)).collect();
                write!(f, "handler {handler} {}", words.join(" "))
            }
            Command::Call { sub, args } => match args.is_empty() {
                true => write!(f, "call {sub}"),
                false => write!(f, "call {sub} {}", words(args)),
            },
            Command::Local { name, ty } => write!(f, "local {name} type {ty}"),
            Command::Return => f.write_str("return"),
            Command::Block { .. } | Command::If { .. } | Command::For { .. } => unreachable!("written above"),
        }
    }
}

/// The answer the bot is to give to a command it carried out.
struct Flight {
    answer: Receiver<Response>,
    /// The command with the values put into it, for the log.
    described: String,
    attempt: bool,
    /// What the log says when the command has succeeded: the request an
    /// `accept` or a `decline` answered, and which of the two it was.
    answered: Option<String>,
    /// The families of events it holds back until it is answered: those
    /// of the movement of a `tp`, a `tplm`, a `sit` on an object or the
    /// `accept` of a teleport offer, which are answered when the avatar
    /// has arrived or sits, and the `attachment` events of an `attach`, a
    /// `wear` or a `detach`.
    holds: &'static [&'static str],
    /// It may take the avatar off its seat: the `sit:stood` that follows
    /// is owed to it while it is in flight.
    unseats: bool,
}

/// What answers the request of a `request` event: its number, the words
/// that name it in an `accept` or a `decline` command, and the request
/// as the operator log names it.
struct Answer {
    number: u64,
    kind: String,
    who: String,
    described: String,
}

/// An event that fired, as the handlers keep it: its full name, the
/// record their filters, pause keys and actions read, the bot's own
/// avatar as it was when the event arrived, which they read as `$me`,
/// for a `request` event what answers the request, and for a `dialog`
/// event the number of the dialog.
struct Fired {
    name: &'static str,
    values: Values,
    request: Option<Answer>,
    dialog: Option<u64>,
}

/// The firing a handler is carrying out: its event, its pause key, and
/// the task that goes through its action.
struct Firing {
    event: Fired,
    /// The values of the pause key for this event.
    keys: Vec<Key>,
    /// The task; out of here while it is driven.
    task: Option<Task>,
    /// While a command handed to the bot waits for its answer: the
    /// families of events it holds back.
    flight: Option<&'static [&'static str]>,
    /// It is in a `sleep`, or waits for a lookup, which `disable` ends.
    sleeping: bool,
    /// Where it is in its action.
    cursor: Cursor,
}

/// Which run a step is carried out for: the firing of the handler at
/// this index, or the run of `Handlers.runs` with this number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum At {
    Firing(usize),
    Run(u64),
}

/// A run of steps that is no firing: a spawned call, which goes on by
/// itself as the handler's, or the operator's call or if block.
struct Run {
    id: u64,
    owner: Owner,
    firing: Firing,
}

/// Whose a run is.
enum Owner {
    /// The handler of this name spawned the call.
    Spawned(String),
    /// The operator: what its commands are carried out as, where its
    /// answer goes when it ends, the texts of the answers of its commands
    /// so far, how many of them were carried out, and whether it is an if
    /// block, which says so where it carried out none.
    Operator {
        standing: Standing,
        reply: mpsc::Sender<Response>,
        answers: Vec<String>,
        carried: usize,
        block: Option<Block>,
        /// A command of the startup script: its locals are read and
        /// written.
        script: bool,
    },
}

/// The top-level block a run of the operator's is, which says so where
/// it carried out nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Block {
    If,
    /// A `for` block, and whether it went through an element.
    For {
        went: bool,
    },
}

/// A list of commands being carried out: the steps, the one it is at,
/// the arguments its `$params` read where it is a sub's, and the sub's
/// name.
#[derive(Debug, Clone)]
struct Frame {
    steps: Arc<[Step]>,
    at: usize,
    args: Option<Arc<Vars>>,
    sub: Option<String>,
    /// A call pushed it, and not a branch: a refusal in it ends the call.
    called: bool,
    /// The locals declared in it so far.
    locals: Vars,
    /// It is the body of a `for` block: the elements it goes through.
    each: Option<Each>,
}

/// The elements the body of a `for` block goes through: the loop
/// variable, its type, the elements as they were read when the block was
/// reached, each with how an avatar given by name was written, and the
/// number of the next one.
#[derive(Debug, Clone)]
struct Each {
    var: String,
    ty: Type,
    elements: Vec<(Value, String)>,
    next: usize,
}

impl Each {
    /// Where it is, for an error: the element it is at.
    fn at(&self) -> String {
        let shown = self
            .elements
            .get(self.next.saturating_sub(1))
            .map(|(value, _)| value.show())
            .unwrap_or_default();
        format!("`{}` at element {} of {}, {shown}", self.var, self.next, self.elements.len())
    }
}

/// Where a run is in what it carries out: the frames, the outer one
/// first. A frame pushed for a step stands on that step of the frame
/// under it, and once it ends that frame goes on after the step.
#[derive(Debug, Clone)]
struct Cursor {
    frames: Vec<Frame>,
    /// How many branches of the `if` block it is at did not hold; their
    /// conditions are not read again.
    tried: usize,
}

impl Cursor {
    /// At the first of `steps`.
    fn new(steps: Arc<[Step]>) -> Cursor {
        Cursor {
            frames: vec![Frame {
                steps,
                at: 0,
                args: None,
                sub: None,
                called: false,
                locals: Vars::default(),
                each: None,
            }],
            tried: 0,
        }
    }

    /// Goes into the sub `sub`, which the step it is at calls: its steps,
    /// with `args` as its `$params`.
    fn call(&mut self, sub: &Sub, args: Vars) {
        self.tried = 0;
        self.frames.push(Frame {
            steps: sub.steps.clone(),
            at: 0,
            args: Some(Arc::new(args)),
            sub: Some(sub.name.clone()),
            called: true,
            locals: Vars::default(),
            each: None,
        });
    }

    /// A step of the sub it is in was refused: out of the sub's frames.
    /// The sub's name, and whether its call is tried, which lets the
    /// refusal go; none where it is in no sub.
    fn unwind(&mut self) -> Option<(String, bool)> {
        let at = self.frames.iter().rposition(|frame| frame.called)?;
        let sub = self.frames[at].sub.clone().unwrap_or_default();
        self.frames.truncate(at);
        self.tried = 0;
        let tried = self.step().is_some_and(|step| step.attempt);
        Some((sub, tried))
    }

    /// The sub it is in, with the line of the step it is at; none in no
    /// sub.
    fn in_sub(&self) -> Option<(&str, u32)> {
        let frame = self.frames.last()?;
        let sub = frame.sub.as_deref()?;
        Some((sub, self.step().map_or(0, |step| step.line)))
    }

    /// Goes into `steps`, a branch of the step it is at, with the
    /// arguments of the frame it is in.
    fn enter(&mut self, steps: Arc<[Step]>) {
        self.tried = 0;
        let (args, sub) = match self.frames.last() {
            Some(frame) => (frame.args.clone(), frame.sub.clone()),
            None => (None, None),
        };
        self.frames.push(Frame {
            steps,
            at: 0,
            args,
            sub,
            called: false,
            locals: Vars::default(),
            each: None,
        });
    }

    /// Goes into `steps`, the body of the `for` block it is at, once for
    /// each of `elements`, the first now, with `var` of the type `ty`
    /// holding the element. None to go through goes into nothing.
    fn enter_each(&mut self, steps: Arc<[Step]>, var: &str, ty: Type, elements: Vec<(Value, String)>) -> bool {
        let Some((first, written)) = elements.first().cloned() else {
            return false;
        };
        self.enter(steps);
        if let Some(frame) = self.frames.last_mut() {
            frame.locals.declare_as(var, ty, first, &written);
            frame.each = Some(Each {
                var: var.to_string(),
                ty,
                elements,
                next: 1,
            });
        }
        true
    }

    /// `return`: out of the sub it is in to the step that called it, or
    /// where it is in no sub out of every frame, which ends the run with
    /// success.
    fn ret(&mut self) {
        match self.frames.iter().rposition(|frame| frame.called) {
            Some(at) => self.frames.truncate(at),
            None => self.frames.clear(),
        }
        self.tried = 0;
    }

    /// Declares a local in the frame it is in.
    fn declare(&mut self, name: &str, ty: Type) {
        if let Some(frame) = self.frames.last_mut() {
            frame.locals.declare(name, ty);
        }
    }

    /// The locals that hold `name` where it is: those of a frame down to
    /// the innermost one a call pushed.
    fn locals_with(&mut self, name: &str) -> Option<&mut Vars> {
        let from = self.frames.iter().rposition(|frame| frame.called).unwrap_or(0);
        self.frames[from..]
            .iter_mut()
            .rev()
            .map(|frame| &mut frame.locals)
            .find(|locals| locals.get(name).is_some())
    }

    /// The elements of the `for` blocks it is in, for an error; none in
    /// none.
    fn rounds(&self) -> Option<String> {
        let rounds: Vec<String> = self.frames.iter().filter_map(|frame| frame.each.as_ref()).map(Each::at).collect();
        (!rounds.is_empty()).then(|| rounds.join(", "))
    }

    /// The step it is at; none once the run is over.
    fn step(&self) -> Option<&Step> {
        let frame = self.frames.last()?;
        frame.steps.get(frame.at)
    }

    /// Goes on to the next step, out of every frame that ends.
    fn advance(&mut self) {
        let Some(frame) = self.frames.last_mut() else {
            return;
        };
        frame.at += 1;
        self.tried = 0;
        while let Some(frame) = self.frames.last_mut() {
            if frame.at < frame.steps.len() {
                return;
            }
            // The body of a `for` block goes round again, its locals anew,
            // while an element is left.
            if let Some(each) = frame.each.as_mut() {
                if let Some((element, written)) = each.elements.get(each.next).cloned() {
                    each.next += 1;
                    frame.at = 0;
                    frame.locals = Vars::default();
                    frame.locals.declare_as(&each.var, each.ty, element, &written);
                    return;
                }
            }
            if self.frames.len() == 1 {
                return;
            }
            self.frames.pop();
            if let Some(frame) = self.frames.last_mut() {
                frame.at += 1;
            }
        }
    }

    /// Whether a step follows the one it is at.
    fn more(&self) -> bool {
        self.frames
            .iter()
            .any(|frame| frame.at + 1 < frame.steps.len() || frame.each.as_ref().is_some_and(|each| each.next < each.elements.len()))
    }

    /// The number of the step it is at in its frame, from 1.
    fn number(&self) -> usize {
        self.frames.last().map_or(0, |frame| frame.at + 1)
    }
}

struct Handler {
    name: String,
    event: &'static EventDef,
    enabled: bool,
    /// Its rate limit disabled it.
    limited: bool,
    /// Its parameters: its own variables.
    params: Vars,
    /// The tests and expressions, each of which has to hold.
    filter: Vec<Entry>,
    /// The filter as it is read, from when the handler was enabled.
    checks: Vec<Reading>,
    pause: Duration,
    key: Vec<Word>,
    /// When the pause of each key started.
    pauses: HashMap<Vec<Key>, Instant>,
    rate_limit: u64,
    rate_period: Duration,
    /// When the current rate period started, and the firings counted
    /// in it.
    rate: Option<(Instant, u64)>,
    action: Arc<[Step]>,
    /// The events whose firings wait their turn.
    waiting: VecDeque<Fired>,
    /// The events whose filter waits for a lookup, and those that came
    /// after them, in the order they came.
    filtering: VecDeque<Fired>,
    /// The task that reads the filter for them; out of here while it is
    /// driven.
    sifter: Option<Task>,
    firing: Option<Firing>,
    /// Spawned commands of its actions that went on by themselves, until
    /// they are answered. They outlive a `disable`.
    detached: Vec<Flight>,
    /// For a handler for `state`: at most one `state` event is handed to
    /// it within this. For one for `timer`: it is handed a `timer` event
    /// each time this has passed; `Duration::ZERO` while it has none.
    pace: Duration,
    /// The `state` of the `state` event it was last handed; the outer
    /// `None` until it is handed one after it began to act.
    seen: Option<Option<AvatarState>>,
    /// For a handler for `state`: when it was handed that event. For one
    /// for `timer`: the moment its count runs from, when it began to act
    /// and then the moment of its last event; `None` while it does not
    /// act.
    handed: Option<Instant>,
    /// The state as the bot last told it, with the time of that event,
    /// where it differs from `seen` and was not handed over yet.
    owed: Option<(Option<AvatarState>, u64)>,
    /// For a handler for `attachments_restored`: it was enabled, and is
    /// owed the event of this login if that fired before. Cleared when
    /// it is handed that event, by its enabling or by its firing.
    restored_owed: bool,
}

impl Handler {
    fn new(name: &str, event: &'static EventDef) -> Handler {
        Handler {
            name: name.to_string(),
            event,
            enabled: false,
            limited: false,
            params: Vars::default(),
            filter: Vec::new(),
            checks: Vec::new(),
            pause: Duration::ZERO,
            key: Vec::new(),
            pauses: HashMap::new(),
            rate_limit: DEFAULT_RATE_LIMIT,
            rate_period: DEFAULT_RATE_PERIOD,
            rate: None,
            action: Arc::from(Vec::new()),
            waiting: VecDeque::new(),
            filtering: VecDeque::new(),
            sifter: None,
            firing: None,
            detached: Vec::new(),
            pace: Handler::first_pace(event),
            seen: None,
            handed: None,
            owed: None,
            restored_owed: false,
        }
    }

    /// The pace of a new handler for `event`: none for `timer`, whose
    /// pace is somebody's choice, and `1s` for any other.
    fn first_pace(event: &EventDef) -> Duration {
        match event.name == TIMED {
            true => Duration::ZERO,
            false => DEFAULT_PACE,
        }
    }

    /// Whether it is for the event a handler is handed at its pace.
    fn paced(&self) -> bool {
        self.event.name == PACED
    }

    /// Whether it is for `timer`, handed an event each time its pace has
    /// passed.
    fn ticks(&self) -> bool {
        self.event.name == TIMED
    }

    /// When its next `timer` event is due: a pace after the moment its
    /// count runs from. None while it does not count or has no pace.
    fn tick_due(&self) -> Option<Instant> {
        match self.ticks() && !self.pace.is_zero() {
            true => self.handed.map(|from| from + self.pace),
            false => None,
        }
    }

    /// Free to be handed a `state` event: no event it was handed waits
    /// for its filter or its turn, and no firing is under way. A spawned
    /// command that went on by itself does not count.
    fn free(&self) -> bool {
        self.filtering.is_empty() && self.waiting.is_empty() && self.firing.is_none()
    }

    /// Whether it is to be handed the `state` event it is owed now: it is
    /// free, and was handed none within its pace.
    fn due(&self, now: Instant) -> bool {
        self.owed.is_some() && self.free() && self.handed.is_none_or(|handed| now >= handed + self.pace)
    }

    /// When its pace ends, where it is owed a `state` event and free.
    /// One that is busy needs no time: what frees it has the handlers go
    /// on.
    fn pace_ends(&self) -> Option<Instant> {
        match self.owed.is_some() && self.free() {
            true => self.handed.map(|handed| handed + self.pace),
            false => None,
        }
    }

    /// Forgets the state it was last handed and the event it is owed: it
    /// no longer acts, and starts from nothing when it acts again.
    fn forget_state(&mut self) {
        self.seen = None;
        self.handed = None;
        self.owed = None;
    }

    fn in_pause(&self, start: Instant, now: Instant) -> bool {
        now.saturating_duration_since(start) < self.pause
    }

    /// How many pauses are running.
    fn paused(&self, now: Instant) -> usize {
        self.pauses.values().filter(|start| self.in_pause(**start, now)).count()
    }

    /// Starts, or starts again, the pause of `keys`. Pauses that have run
    /// out are forgotten on the way.
    fn start_pause(&mut self, keys: Vec<Key>, now: Instant) {
        let pause = self.pause;
        self.pauses.retain(|_, start| now.saturating_duration_since(*start) < pause);
        self.pauses.insert(keys, now);
    }

    /// The types of the values of the pause key, read against the
    /// handler's scope.
    fn key_types(&self, scope: Scope) -> Result<Vec<Type>, String> {
        let mut types = Vec::new();
        for word in &self.key {
            let ty = word.ty(self.event, scope)?;
            Handler::keyed(word, ty)?;
            types.push(ty);
        }
        Ok(types)
    }

    /// Whether the value `word`, of the type `ty`, can tell pauses apart:
    /// a type a test compares, and no avatar kept in a variable, which
    /// may be kept by name and so have no UUID.
    fn keyed(word: &Word, ty: Type) -> Result<(), String> {
        if !ty.comparable() {
            return Err(format!("`{word}` is {}, which cannot be a value of a pause key", a_type(ty)));
        }
        Handler::no_kept_avatar(word, ty)
    }

    /// That `word`, of the type `ty`, is no avatar kept in a variable: a
    /// value of a pause key or of `pause start` cannot be one.
    fn no_kept_avatar(word: &Word, ty: Type) -> Result<(), String> {
        if matches!(word, Word::Var { .. }) && ty == Type::Avatar {
            return Err(format!(
                "`{word}` is an avatar kept in a variable, which is no pause key: one kept by name has no UUID to \
                 tell pauses by"
            ));
        }
        Ok(())
    }

    /// Every word of the handler: both sides of every test, the pause
    /// key and the action.
    fn words(&self) -> Vec<&Word> {
        let mut words = Vec::new();
        for test in self.all_tests() {
            {
                if let Left::Value(word) = &test.left {
                    words.push(word);
                }
                if let Right::Word(word) = &test.right {
                    words.push(word);
                }
            }
        }
        words.extend(&self.key);
        for step in self.action.iter().flat_map(Step::deep) {
            words.extend(step.command.words());
        }
        words
    }

    /// The tests of its filter, and those of the conditions of its
    /// action's `if` blocks.
    fn all_tests(&self) -> Vec<&Test> {
        let filter = self.filter.iter().flat_map(Entry::tests);
        filter
            .chain(self.action.iter().flat_map(Step::deep).flat_map(Step::tests))
            .collect()
    }

    /// The variables the handler reads, each once, in the order it names
    /// them: as a value, and on the right of `in` and `not in`.
    fn variables(&self) -> Vec<(Home, String)> {
        // A variable as a value, or as a value of a template written out.
        fn named(word: &Word) -> Vec<(Home, &String)> {
            let words: Vec<&Word> = match word {
                Word::Template(template) => template.words().collect(),
                word => vec![word],
            };
            let mut vars = Vec::new();
            for word in words {
                match word {
                    Word::Var { home, name, .. } => vars.push((*home, name)),
                    Word::Held(held) => vars.push((held.home, &held.name)),
                    _ => {}
                }
            }
            vars
        }
        let mut named_in_order: Vec<(Home, &String)> = Vec::new();
        for test in self.all_tests() {
            {
                if let Left::Value(word) = &test.left {
                    named_in_order.extend(named(word));
                }
                match &test.right {
                    Right::Word(word) => named_in_order.extend(named(word)),
                    Right::List(ListSide {
                        list: Listed::Var { home, name },
                        ..
                    }) => named_in_order.push((*home, name)),
                    _ => {}
                }
            }
        }
        for word in self
            .key
            .iter()
            .chain(self.action.iter().flat_map(Step::deep).flat_map(|step| step.command.words()))
        {
            named_in_order.extend(named(word));
        }
        let mut read: Vec<(Home, String)> = Vec::new();
        // A local is no variable of the bot.
        for (home, name) in named_in_order.into_iter().filter(|(home, _)| *home != Home::Locals) {
            if !read.iter().any(|(at, named)| *at == home && named == name) {
                read.push((home, name.clone()));
            }
        }
        read
    }

    /// Whether the action writes the variable `name` of `place`: a
    /// global, or a parameter of the handler `place` names, by its name,
    /// as `this` or as `parent`.
    fn writes(&self, place: VarPlace, name: &str) -> bool {
        self.action.iter().flat_map(Step::deep).any(|step| match (&step.command, place) {
            (
                Command::Write {
                    place: WritePlace::Global,
                    name: written,
                    ..
                },
                VarPlace::Globals,
            ) => written == name,
            (
                Command::Write {
                    place: WritePlace::Param(target),
                    name: written,
                    ..
                },
                VarPlace::Params(handler),
            ) => written == name && target.of(&self.name) == handler,
            _ => false,
        })
    }

    /// Whether the handler reads the variable `name` of `home`, in a
    /// test, its pause key or its action.
    fn reads(&self, home: Home, name: &str) -> bool {
        self.all_tests().into_iter().any(|test| test.reads(home, name)) || self.words().iter().any(|word| word.reads(home, name))
    }

    /// The pause key as it was written.
    fn key_words(&self) -> String {
        let words: Vec<String> = self.key.iter().map(|word| format!("`{word}`")).collect();
        words.join(" and ")
    }

    fn rate_words(&self) -> String {
        format!("{} in {}", self.rate_limit, format_duration(self.rate_period))
    }

    /// Deletes it where it stands: it has no name, acts on nothing and
    /// carries out nothing more, until `Handlers::bury` removes it.
    fn doom(&mut self) {
        self.name.clear();
        self.enabled = false;
        self.limited = false;
        self.waiting.clear();
        self.filtering.clear();
        self.sifter = None;
        self.firing = None;
        self.detached.clear();
        self.forget_state();
    }

    /// Refuses a change of what makes up the handler while it is enabled.
    fn open(&self, what: &str) -> Result<(), String> {
        match self.enabled {
            true => Err(format!(
                "the handler `{0}` is enabled, and {what} can be changed only while it is disabled: `handler {0} disable` first",
                self.name
            )),
            false => Ok(()),
        }
    }
}

/// Whether a test of an operator that compares two values holds: yes,
/// no, or not decided. It asks the operator's positive question and turns
/// the answer for its negative form, so that `==` and `!=`, `contains` and
/// `not contains` cannot drift apart. It is not decided where `equal`,
/// `order` or `within` cannot decide it: an absent side, a `float` that is
/// no number in an order, an empty text on the right. A membership test is
/// read against its list, and a test with `is` against `null` or a type,
/// not here. With a list of values on the left, `contains` asks that one
/// of them equals the right side and `not contains` that none does.
fn decided(op: FilterOp, left: &Value, right: &Value) -> Option<bool> {
    let turned = |answer: Option<bool>| answer.map(|answer| !answer);
    if let Value::List(values) = left {
        return match op {
            FilterOp::Contains => among(values, right),
            FilterOp::NotContains => turned(among(values, right)),
            // `enable` keeps out every other operator.
            _ => None,
        };
    }
    let equal = || events::equal(left, right);
    let order = |wanted: &[Ordering]| events::order(left, right).map(|order| wanted.contains(&order));
    let within = |place: Place| events::within(left, right, place);
    match op {
        FilterOp::Eq => equal(),
        // A `float` that is no number equals nothing: `!=` holds for it.
        FilterOp::Ne => turned(equal()),
        FilterOp::Lt => order(&[Ordering::Less]),
        FilterOp::Le => order(&[Ordering::Less, Ordering::Equal]),
        FilterOp::Gt => order(&[Ordering::Greater]),
        FilterOp::Ge => order(&[Ordering::Greater, Ordering::Equal]),
        FilterOp::Contains => within(Place::Inside),
        FilterOp::Starts => within(Place::Start),
        FilterOp::Ends => within(Place::End),
        FilterOp::NotContains => turned(within(Place::Inside)),
        FilterOp::NotStarts => turned(within(Place::Start)),
        FilterOp::NotEnds => turned(within(Place::End)),
        // Read against a list, or against `null` or a type.
        FilterOp::In | FilterOp::NotIn | FilterOp::Is | FilterOp::IsNot => None,
    }
}

/// Whether one of `values` equals `value`: yes, no, or not decided, for
/// an absent `value` and when it equals none while one comparison could
/// not be made.
fn among(values: &[Value], value: &Value) -> Option<bool> {
    if value.is_absent() {
        return None;
    }
    let mut decided = true;
    for element in values {
        match events::equal(element, value) {
            Some(true) => return Some(true),
            Some(false) => {}
            None => decided = false,
        }
    }
    decided.then_some(false)
}

/// `a`, `a or b`, `a, b or c`.
fn or_list(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
}

/// `a string`, `an Avatar`: a type with its article and in backticks.
fn a_type(ty: Type) -> String {
    format!("{} `{ty}`", events::article(ty))
}

/// The handler a name's family is named after: the one it depends on, or
/// itself.
fn base(name: &str) -> &str {
    name.split(':').next().unwrap_or(name)
}

/// What the commands of a body are read for: the handler whose action
/// it is, none in a sub or in an `if` block outside every body, and the
/// subs a call may name without `call`.
#[derive(Debug, Clone, Copy)]
struct Body<'a> {
    own: &'a str,
    subs: &'a [String],
}

/// The words that stand for a handler in an action's `handler` command.
const THIS: &str = "this";
const PARENT: &str = "parent";

/// Refuses `this` and `parent` where a handler is named outside an
/// action: they name none there, and no handler is named so.
fn no_action_word(name: &str) -> Result<(), String> {
    match name {
        THIS | PARENT => Err(format!(
            "`{name}` names no handler here: `{THIS}` and `{PARENT}` name a handler inside an action only, `{THIS}` \
             the handler whose action it is and `{PARENT}` the handler that one depends on, and no handler is named \
             either"
        )),
        _ => Ok(()),
    }
}

/// Checks the words of one line of the body of the handler `name`, as it
/// is entered: whether an action of `name` may have it as a command, as
/// `handler NAME action` would read it, or, for `handler OTHER action`
/// with `try` in front or not, whether it may open a block for `OTHER`.
pub fn check_step(name: &str, words: &[String]) -> Result<(), String> {
    let texts: Vec<&str> = words.iter().map(String::as_str).collect();
    // The line of a branch: its condition reads as a filter expression.
    match texts[..] {
        ["if" | "elif", ..] => return Reader::read(&words[1..]).map(|_| ()),
        ["else"] => return Ok(()),
        _ => {}
    }
    let opener = match texts[..] {
        ["try", "handler", target, "action"] | ["handler", target, "action"] => Some(target),
        _ => None,
    };
    match opener {
        Some("list") => Err(Handlers::only_answers("handler list")),
        Some(target) => Target::read(target, name).map(|_| ()),
        None => Handlers::read_step(name, words).map(|_| ()),
    }
}

/// Checks a handler's name: 1 to 32 letters, digits, `_` and `-`, or two
/// such words joined by one `:`, and not `list`, `this` or `parent`.
fn check_name(name: &str) -> Result<(), String> {
    let word = |word: &str| (1..=MAX_NAME).contains(&word.len()) && word.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    let words: Vec<&str> = name.split(':').collect();
    if words.len() > 2 || !words.iter().all(|part| word(part)) {
        return Err(format!(
            "`{name}` cannot be a handler's name: a name is 1 to {MAX_NAME} letters, digits, `_` and `-`, \
             or two such words joined by one `:` for a handler that depends on another"
        ));
    }
    if name == "list" {
        return Err("a handler cannot be named `list`, which is the form that lists the handlers".to_string());
    }
    no_action_word(name)
}

/// What `autoreply status` reads of a handler.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub enabled: bool,
    /// Its rate limit disabled it: the limit as `show` gives it.
    pub limited: Option<String>,
    pub pause: Duration,
    /// How many pauses are running.
    pub paused: usize,
}

/// A sub the bot keeps: its name, its parameters in order, and the
/// commands of its body.
#[derive(Debug, Clone)]
struct Sub {
    name: String,
    params: Vec<(String, Type)>,
    /// The parameters with no value: what its body is checked against,
    /// and what a call gives values.
    vars: Vars,
    steps: Arc<[Step]>,
}

impl Sub {
    /// Its opening line without `sub`: its name and its parameters.
    fn opening(&self) -> String {
        let mut words = vec![self.name.clone()];
        words.extend(self.params.iter().map(|(name, ty)| format!("{name}:{ty}")));
        words.join(" ")
    }

    /// The subs that `steps` call, those of their `if` blocks included, in
    /// the order they are written: not those of a block for a handler.
    fn calls_in(steps: &[Step]) -> Vec<&str> {
        let calls = steps.iter().flat_map(Step::deep).filter_map(|step| match &step.command {
            Command::Call { sub, .. } => Some(sub.as_str()),
            _ => None,
        });
        calls.collect()
    }

    /// Whether its body reads the variable `name` of `home`.
    fn reads(&self, home: Home, name: &str) -> bool {
        self.steps.iter().flat_map(Step::deep).any(|step| {
            step.tests().iter().any(|test| test.reads(home, name)) || step.command.words().iter().any(|word| word.reads(home, name))
        })
    }

    /// Whether its body writes the global `name`.
    fn writes_global(&self, name: &str) -> bool {
        self.steps
            .iter()
            .flat_map(Step::deep)
            .any(|step| matches!(&step.command, Command::Write { place: WritePlace::Global, name: written, .. } if written == name))
    }
}

/// The handlers, in the order they were made, and the global variables
/// they read.
#[derive(Default)]
pub struct Handlers {
    list: Vec<Handler>,
    /// The subs, in the order they were made.
    subs: Vec<Sub>,
    /// The spawned calls under way, and the number the last one was given.
    runs: Vec<Run>,
    ran: u64,
    /// The text of the answer of the command `settle` settles next, for a
    /// run of the operator's.
    answered: Option<String>,
    /// No variables: the parameters of a run that has no handler.
    no_params: Vars,
    /// The locals of the startup script, declared outside every block,
    /// until the script ends.
    script_locals: Vars,
    /// The commands handed over now are the startup script's.
    in_script: bool,
    /// A global, a sub or a handler was made, changed or deleted since the
    /// bot last asked: by a command, an action's write or the rate limit.
    changed: bool,
    /// The global variables.
    globals: Vars,
    /// Lines for the operator log, until the bot takes them. A value read
    /// through a `Scope` writes to it too: a lookup that fails at once.
    log: RefCell<Vec<String>>,
    /// A command of an action took, or may take, the avatar off its seat:
    /// the next `sit:stood` is its own and is handed to no handler.
    stood_owed: bool,
    /// What the tasks of the firings reach the handlers through.
    mailbox: rt::Mailbox<ForHandlers>,
    /// The command a firing handed over while it was driven, for `next`
    /// to give to the bot.
    handed: Option<Job>,
    /// The lookups the filters and the firings wait for, for `next` to
    /// give to the bot.
    asked: VecDeque<Lookup>,
    /// The lookups given to the bot since the handlers last had nothing
    /// more to do: one that another firing or filter waits for as well
    /// is given once.
    given: Vec<Lookup>,
    /// The moment a test has the `timer` events carry, in place of the
    /// wall clock.
    #[cfg(test)]
    wall: Option<u64>,
}

/// What the task of a firing is lent: the handlers, what the bot shows
/// them, the time, and which handler the firing is of.
struct ForHandlers;

impl rt::Family for ForHandlers {
    type Lent<'a> = Lent<'a>;
}

struct Lent<'a> {
    handlers: &'a mut Handlers,
    view: &'a dyn View,
    now: Instant,
    index: usize,
    /// The run a firing's task is of; for a filter's, the handler's firing.
    at: At,
}

/// How far a command of an action got where it is read.
// One is made and taken apart at once: nothing is gained by boxing the
// job to the size of the others.
#[allow(clippy::large_enum_variant)]
enum Stepped {
    /// The firing is over: its action was carried out to its end, a
    /// command was refused, or it was given up.
    Over,
    /// Carried out here; the next command follows.
    Next,
    /// To be carried out by the bot, which answers on the flight.
    Job(Job, Flight),
    /// A `sleep` of this length.
    Sleep(Duration),
    /// It went into the steps of a branch, whose first is next.
    Entered,
    /// A condition needs this lookup before the step is read again.
    Needs(Need),
}

/// What a firing's task does after a command of its action was read.
enum Turn {
    Over,
    Next,
    /// The next step is the first of a branch it went into.
    Entered,
    /// Make this lookup, and read the step again.
    Needs(Need),
    /// Wait for the answer of the command that was handed over; only for
    /// one that comes at once where it was spawned.
    Answer(Flight, bool),
    /// Let this much time pass.
    Sleep(Duration),
}

/// The answer that has come on `answer`, as a command of an action reads
/// it; none while it may still come.
fn answer_of(answer: &Receiver<Response>) -> Option<Result<Option<String>, String>> {
    match answer.try_recv() {
        Ok(Response::Ok(text)) => Some(Ok(text)),
        Ok(Response::Error(reason)) => Some(Err(reason)),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err("the command got no answer".to_string())),
    }
}

/// A firing: each command of the action in turn, read with the values of
/// its event, carried out here or handed to the bot and its answer
/// awaited, and settled.
async fn firing(cx: rt::Cx<ForHandlers>) {
    resolve(&cx, false).await;
    if !cx.with(|lent| lent.handlers.start(lent.at, lent.view, lent.now)).await {
        return;
    }
    loop {
        resolve(&cx, true).await;
        // A `tp` waits for a teleport under way to end, whoever began it:
        // handed over meanwhile, it would be refused while the avatar is
        // between regions, or take the place of that teleport.
        while cx.with(move |lent| lent.handlers.waits_for_teleport(lent.at, lent.view)).await {
            cx.later().await;
        }
        let turn = cx.with(move |lent| lent.handlers.turn(lent.at, lent.view, lent.now)).await;
        let go_on = match turn {
            Turn::Over => return,
            Turn::Next => true,
            Turn::Entered => continue,
            Turn::Needs(need) => {
                cx.with(|lent| lent.handlers.firing_waits(lent.at, true)).await;
                let outcome = looked_up(&cx, need.lookup).await;
                cx.with(move |lent| {
                    lent.handlers.firing_waits(lent.at, false);
                    lent.handlers.firing_looked(lent.at, need, outcome)
                })
                .await;
                continue;
            }
            Turn::Answer(flight, false) => {
                let outcome = rt::ready(|| answer_of(&flight.answer)).await;
                cx.with(move |lent| lent.handlers.landed(lent.at, flight, outcome)).await
            }
            // Looked at when the handlers are next asked, which is right
            // after the bot carried the command out.
            Turn::Answer(flight, true) => {
                cx.later().await;
                match answer_of(&flight.answer) {
                    Some(outcome) => cx.with(move |lent| lent.handlers.landed(lent.at, flight, outcome)).await,
                    None => cx.with(move |lent| lent.handlers.detach(lent.at, flight)).await,
                }
            }
            Turn::Sleep(length) => {
                cx.sleep(length).await;
                cx.with(move |lent| lent.handlers.slept(lent.at)).await
            }
        };
        if !go_on {
            return;
        }
        cx.with(|lent| lent.handlers.next_step(lent.at)).await;
    }
}

/// Has the bot look `lookup` up and waits for what came of it.
async fn looked_up(cx: &rt::Cx<ForHandlers>, lookup: Lookup) -> Outcome {
    cx.with(move |lent| {
        let handlers = &mut lent.handlers;
        if !handlers.given.contains(&lookup) {
            handlers.given.push(lookup);
            handlers.asked.push_back(lookup);
        }
    })
    .await;
    loop {
        // The bot takes the lookup between this call and the next.
        cx.later().await;
        if let Some(outcome) = cx.with(move |lent| lent.view.looked_up(&lookup)).await {
            return outcome;
        }
    }
}

/// Makes the lookups that the pause key of a firing needs, or with
/// `step` the words of the command it is at, one after the other, until
/// each can be read.
async fn resolve(cx: &rt::Cx<ForHandlers>, step: bool) {
    loop {
        let Some(need) = cx.with(move |lent| lent.handlers.firing_needs(lent.at, lent.view, step)).await else {
            return;
        };
        cx.with(|lent| lent.handlers.firing_waits(lent.at, true)).await;
        let outcome = looked_up(cx, need.lookup).await;
        cx.with(move |lent| {
            lent.handlers.firing_waits(lent.at, false);
            lent.handlers.firing_looked(lent.at, need, outcome)
        })
        .await;
    }
}

/// The filter of a handler for the events that wait to be filtered, in
/// the order they came: each is read, with the lookups it needs made one
/// after the other, and handed to the firings or turned away.
async fn sifting(cx: rt::Cx<ForHandlers>) {
    loop {
        match cx.with(|lent| lent.handlers.sift(lent.index, lent.view)).await {
            Sifted::Empty => return,
            Sifted::Decided => {}
            Sifted::Needs(need) => {
                let outcome = looked_up(&cx, need.lookup).await;
                cx.with(move |lent| lent.handlers.sift_looked(lent.index, need, outcome)).await;
            }
        }
    }
}

/// What the filter task came to with the first event that waits to be
/// filtered.
enum Sifted {
    /// No event waits.
    Empty,
    /// It was handed to the firings or turned away.
    Decided,
    /// It needs this lookup first.
    Needs(Need),
}

/// Whether the avatar sits on an object, as the bot shows it.
fn seated(view: &dyn View) -> bool {
    view.state().is_some_and(|state| state.sitting == events::SitKind::Object)
}

impl Handlers {
    /// The handlers of a bot with this config: none, but for what the
    /// deprecated `[autoreply]` table makes, which is the `autoreply`
    /// command run twice, and after it the handlers and lists of the
    /// auto-accept rules of the `perms` table, in front of the head of the
    /// startup script.
    pub fn from_config(config: &Config) -> Handlers {
        let mut handlers = Handlers::default();
        if let Some(auto) = &config.autoreply {
            let pause = AutoreplyRequest::Pause(format_duration(auto.pause));
            for request in [pause, AutoreplyRequest::Message(auto.message.clone())] {
                if let Err(reason) = handlers.autoreply(request, Instant::now()) {
                    russel_core::info!("the config's `[autoreply]` table was not carried out: {reason}");
                }
            }
        }
        handlers.set_up_rules(&config.perms);
        handlers
    }

    /// What the handler at `index` reads its variables from.
    fn scope(&self, index: usize) -> Scope<'_> {
        self.scope_of(&self.list[index])
    }

    /// The same, for a handler of the list.
    fn scope_of<'a>(&'a self, handler: &'a Handler) -> Scope<'a> {
        let depends_on = base(&handler.name);
        let parent = match depends_on == handler.name {
            true => None,
            false => self.list.iter().find(|other| other.name == depends_on),
        };
        Scope {
            handler: &handler.name,
            event: handler.event,
            params: &handler.params,
            parent: parent.map(|parent| (parent.name.as_str(), &parent.params)),
            globals: &self.globals,
            log: &self.log,
            sub: None,
            locals: Locals::Refused,
        }
    }

    /// The firing or the run at `at`.
    fn firing_at(&self, at: At) -> Option<&Firing> {
        match at {
            At::Firing(index) => self.list.get(index)?.firing.as_ref(),
            At::Run(id) => self.runs.iter().find(|run| run.id == id).map(|run| &run.firing),
        }
    }

    fn firing_at_mut(&mut self, at: At) -> Option<&mut Firing> {
        match at {
            At::Firing(index) => self.list.get_mut(index)?.firing.as_mut(),
            At::Run(id) => self.runs.iter_mut().find(|run| run.id == id).map(|run| &mut run.firing),
        }
    }

    /// Ends the firing or the run at `at`, as `outcome` says it went: a
    /// run of the operator's is answered so.
    fn end_at(&mut self, at: At, outcome: Result<(), String>) {
        let id = match at {
            At::Firing(index) => {
                self.list[index].firing = None;
                return;
            }
            At::Run(id) => id,
        };
        let Some(place) = self.runs.iter().position(|run| run.id == id) else {
            return;
        };
        let run = self.runs.remove(place);
        if let Owner::Operator {
            reply,
            answers,
            carried,
            block,
            ..
        } = run.owner
        {
            let answer = match outcome {
                Err(reason) => Response::Error(reason),
                Ok(()) if block == Some(Block::If) && carried == 0 => Response::Ok(Some("no branch was taken".to_string())),
                Ok(()) if block == Some(Block::For { went: false }) => {
                    Response::Ok(Some("the for block went through no element".to_string()))
                }
                Ok(()) if answers.is_empty() => Response::Ok(None),
                Ok(()) => Response::Ok(Some(answers.join("\n"))),
            };
            let _ = reply.send(answer);
        }
    }

    /// The handler whose commands those of `at` are.
    fn owner_name(&self, at: At) -> String {
        match at {
            At::Firing(index) => self.list[index].name.clone(),
            At::Run(id) => match self.runs.iter().find(|run| run.id == id).map(|run| &run.owner) {
                Some(Owner::Spawned(handler)) => handler.clone(),
                _ => String::new(),
            },
        }
    }

    /// Whether `at` is a run of the operator's, which writes no handler's
    /// lines: its answer says how it went.
    fn operators(&self, at: At) -> bool {
        matches!(at, At::Run(id) if self.runs.iter().any(|run| run.id == id && matches!(run.owner, Owner::Operator { .. })))
    }

    /// What the commands of `at` are carried out as.
    fn standing_at(&self, at: At) -> Standing {
        match at {
            At::Run(id) => match self.runs.iter().find(|run| run.id == id).map(|run| &run.owner) {
                Some(Owner::Operator { standing, .. }) => *standing,
                _ => Standing::Held,
            },
            At::Firing(_) => Standing::Held,
        }
    }

    /// The operator's run at `at` carried out a command, which answered
    /// with `text` where it is the bot's: counted, and its text kept.
    fn carried(&mut self, at: At, text: Option<String>) {
        if let At::Run(id) = at {
            if let Some(Run {
                owner: Owner::Operator { answers, carried, .. },
                ..
            }) = self.runs.iter_mut().find(|run| run.id == id)
            {
                *carried += 1;
                answers.extend(text);
            }
        }
    }

    /// Whether what `at` carries out goes on after a command: a firing
    /// while its handler is active, a spawned call to its end.
    fn active_at(&self, at: At) -> bool {
        match at {
            At::Firing(index) => self.active(index),
            At::Run(_) => true,
        }
    }

    /// The scope `at` reads values in where it is: its handler's, and in
    /// a sub the sub's arguments as `$params`.
    fn scope_in(&self, at: At) -> Scope<'_> {
        let (base, firing) = match at {
            At::Firing(index) => (self.scope_of(&self.list[index]), self.list[index].firing.as_ref()),
            At::Run(id) => {
                let run = self.runs.iter().find(|run| run.id == id);
                let handler = match run.map(|run| &run.owner) {
                    Some(Owner::Spawned(name)) => self.list.iter().find(|handler| &handler.name == name),
                    _ => None,
                };
                let base = match handler {
                    Some(handler) => self.scope_of(handler),
                    None => Scope {
                        handler: "",
                        event: &events::NO_EVENT,
                        params: &self.no_params,
                        parent: None,
                        globals: &self.globals,
                        log: &self.log,
                        sub: None,
                        locals: Locals::Refused,
                    },
                };
                (base, run.map(|run| &run.firing))
            }
        };
        // The locals of the frames down to the innermost one a call
        // pushed: a sub sees none of the body that called it.
        let frames = firing.map_or(&[][..], |firing| &firing.cursor.frames[..]);
        let from = frames.iter().rposition(|frame| frame.called).unwrap_or(0);
        let script = self.reads_script(at).then_some(&self.script_locals);
        let base = Scope {
            locals: Locals::Running {
                frames: &frames[from..],
                script,
            },
            ..base
        };
        let frame = frames.last();
        match frame.and_then(|frame| Some((frame.args.as_deref()?, frame.sub.as_deref()?))) {
            Some((args, sub)) => Scope {
                params: args,
                parent: None,
                sub: Some(sub),
                ..base
            },
            None => base,
        }
    }

    /// Whether what `at` carries out now reads the locals of the startup
    /// script: a command of the script, outside every sub it calls.
    fn reads_script(&self, at: At) -> bool {
        let At::Run(id) = at else {
            return false;
        };
        let Some(run) = self.runs.iter().find(|run| run.id == id) else {
            return false;
        };
        matches!(run.owner, Owner::Operator { script: true, .. }) && !run.firing.cursor.frames.iter().any(|frame| frame.called)
    }

    /// The scope the body of `sub` is checked in: no event, no handler, and
    /// its parameters as `$params`.
    fn scope_of_sub<'a>(&'a self, sub: &'a Sub) -> Scope<'a> {
        Scope {
            handler: &sub.name,
            event: &events::NO_EVENT,
            params: &sub.vars,
            parent: None,
            globals: &self.globals,
            log: &self.log,
            sub: Some(&sub.name),
            locals: Locals::Refused,
        }
    }

    /// The sub `name`, or the error that there is none.
    fn sub(&self, name: &str) -> Result<&Sub, String> {
        let found = self.subs.iter().find(|sub| sub.name == name);
        found.ok_or_else(|| format!("there is no sub `{name}`; `sub list` lists the subs"))
    }

    /// The subs `steps` call, and those they call in turn.
    fn reached(&self, steps: &[Step]) -> Vec<&Sub> {
        Handlers::reached_in(&self.subs, steps)
    }

    /// `reached` among `subs`.
    fn reached_in<'a>(subs: &'a [Sub], steps: &[Step]) -> Vec<&'a Sub> {
        let mut reached: Vec<&Sub> = Vec::new();
        let mut next: Vec<&str> = Sub::calls_in(steps);
        while let Some(name) = next.pop() {
            if reached.iter().any(|sub| sub.name == name) {
                continue;
            }
            if let Some(sub) = subs.iter().find(|sub| sub.name == name) {
                next.extend(Sub::calls_in(&sub.steps));
                reached.push(sub);
            }
        }
        reached
    }

    /// The enabled handler that calls the sub `name`, directly or through
    /// other subs, if there is one.
    fn enabled_caller(&self, name: &str) -> Option<usize> {
        (0..self.list.len()).find(|&index| {
            let handler = &self.list[index];
            handler.enabled && self.reached(&handler.action).iter().any(|sub| sub.name == name)
        })
    }

    fn find(&self, name: &str) -> Result<usize, String> {
        let found = self.list.iter().position(|handler| handler.name == name);
        found.ok_or_else(|| format!("there is no handler `{name}`; `handler {name} event EVENT` makes one"))
    }

    pub fn exists(&self, name: &str) -> bool {
        self.list.iter().any(|handler| handler.name == name)
    }

    /// Whether the handler acts: it is enabled, and so is the one it
    /// depends on.
    fn active(&self, index: usize) -> bool {
        let handler = &self.list[index];
        let depends_on = base(&handler.name);
        handler.enabled && (depends_on == handler.name || self.list.iter().any(|other| other.name == depends_on && other.enabled))
    }

    /// The handler's family: the one it depends on, or itself, and every
    /// handler that depends on that one.
    fn family(&self, index: usize) -> Vec<usize> {
        let family = base(&self.list[index].name);
        let of_it = |handler: &Handler| base(&handler.name) == family;
        (0..self.list.len()).filter(|other| of_it(&self.list[*other])).collect()
    }

    /// The lines written for the operator log since this was last asked.
    pub fn take_log(&mut self) -> Vec<String> {
        std::mem::take(self.log.get_mut())
    }

    /// What `autoreply status` reads of the handler `name`.
    pub fn state(&self, name: &str, now: Instant) -> Option<State> {
        let handler = self.list.iter().find(|handler| handler.name == name)?;
        Some(State {
            enabled: handler.enabled,
            limited: handler.limited.then(|| handler.rate_words()),
            pause: handler.pause,
            paused: handler.paused(now),
        })
    }

    /// The value of a parameter of a handler: `None` when there is no
    /// such handler or parameter, `Some(None)` while it has no value.
    pub fn param(&self, name: &str, param: &str) -> Option<Option<&Value>> {
        let handler = self.list.iter().find(|handler| handler.name == name)?;
        Some(handler.params.get(param)?.value())
    }

    // ---------------------------------------------------------- commands

    /// Carries out a `handler` command; returns its answer. A timer that
    /// began or stopped acting through it starts or forgets its count
    /// here, in the same moment.
    pub fn command(&mut self, request: HandlerRequest, now: Instant) -> Result<String, String> {
        self.bury();
        let answer = self.carry_out(request, now);
        self.keep_count(now);
        self.bury();
        answer
    }

    /// Removes the handlers that were deleted. Until then a deleted
    /// handler keeps its place, with no name and nothing to do, so that
    /// the place of every other stays where a firing under way has it.
    fn bury(&mut self) {
        self.list.retain(|handler| !handler.name.is_empty());
    }

    fn carry_out(&mut self, request: HandlerRequest, now: Instant) -> Result<String, String> {
        let (name, form) = match request {
            HandlerRequest::List => return Ok(self.list_text()),
            HandlerRequest::On { name, form } => (name, form),
        };
        // Before the form: the words of an action name no handler here.
        no_action_word(&name)?;
        match form {
            HandlerForm::Event(event) => self.set_event(&name, &event),
            HandlerForm::PauseOn { event, keys } => self.pause_on(&name, &event, &keys),
            form => {
                let index = self.find(&name)?;
                match form {
                    HandlerForm::Action(words) => self.set_action(index, &words),
                    HandlerForm::Param { param, form } => self.param_form(index, &param, form),
                    HandlerForm::Params => Ok(self.params(index)),
                    HandlerForm::FilterAdd { left, op, right } => self.filter_add(index, &left, op, &right),
                    HandlerForm::FilterExpression(words) => self.filter_expression(index, &words),
                    HandlerForm::FilterRemove(number) => self.filter_remove(index, &number),
                    HandlerForm::FilterClear => self.filter_clear(index),
                    HandlerForm::PausePeriod(period) => self.pause_period(index, &period),
                    HandlerForm::PauseKey(values) => self.pause_key(index, &values),
                    HandlerForm::PauseStart(keys) => self.pause_start(index, &keys, now),
                    HandlerForm::PauseReset => Ok(self.pause_reset(index, now)),
                    HandlerForm::RatePeriod(period) => self.rate_period(index, &period),
                    HandlerForm::RateLimit(limit) => self.rate_limit(index, &limit),
                    HandlerForm::RatePace(pace) => self.rate_pace(index, &pace),
                    HandlerForm::Enable => self.enable(index),
                    HandlerForm::Disable => Ok(self.disable(index)),
                    HandlerForm::Delete => Ok(self.delete(index)),
                    HandlerForm::Show => Ok(self.show(index, now)),
                    HandlerForm::Event(_) | HandlerForm::PauseOn { .. } => unreachable!("dealt with above"),
                }
            }
        }
    }

    /// Carries out a `global` command; returns its answer. A global an
    /// enabled handler reads is neither deleted nor given another type.
    pub fn global_command(&mut self, request: GlobalRequest) -> Result<String, String> {
        let (name, form) = match request {
            GlobalRequest::All => return Ok(self.globals.all("there are no globals")),
            GlobalRequest::On { name, form } => (name, form),
        };
        let (handlers, subs) = (&self.list, &self.subs);
        let user = |name: &str| {
            handlers.iter().filter(|handler| handler.enabled).find_map(|handler| {
                // What the subs it calls read and write is its own.
                let subs = Handlers::reached_in(subs, &handler.action);
                let writes = handler.writes(VarPlace::Globals, name) || subs.iter().any(|sub| sub.writes_global(name));
                let reads = handler.reads(Home::Globals, name) || subs.iter().any(|sub| sub.reads(Home::Globals, name));
                (writes || reads).then(|| User {
                    handler: handler.name.clone(),
                    writes,
                })
            })
        };
        self.globals.command(VarPlace::Globals, &name, form, &user)
    }

    /// Carries out a `sub` command: lists, shows, deletes or defines a
    /// sub. Nothing changes where it is refused.
    pub fn sub_command(&mut self, request: SubRequest) -> Result<String, String> {
        match request {
            SubRequest::List => Ok(match self.subs.is_empty() {
                true => "there are no subs; `sub NAME PARAM... BODY` defines one".to_string(),
                false => self.subs.iter().map(Sub::opening).collect::<Vec<_>>().join("\n"),
            }),
            SubRequest::Show(name) => {
                let sub = self.sub(&name)?;
                let mut lines = vec![format!("sub {}", sub.opening())];
                lines.extend(sub.steps.iter().flat_map(Step::lines).map(|line| format!("  {line}")));
                lines.push("end sub".to_string());
                Ok(lines.join("\n"))
            }
            SubRequest::Delete(name) => {
                self.sub(&name)?;
                if let Some(caller) = self
                    .subs
                    .iter()
                    .find(|sub| sub.name != name && Sub::calls_in(&sub.steps).contains(&name.as_str()))
                {
                    return Err(format!(
                        "the sub `{}` calls `{name}`, which is deleted only while no sub calls it: `sub {} delete` or \
                         a definition of `{}` without the call first",
                        caller.name, caller.name, caller.name
                    ));
                }
                if let Some(index) = self.enabled_caller(&name) {
                    let caller = &self.list[index].name;
                    return Err(format!(
                        "the enabled handler `{caller}` calls `{name}`, which is deleted only while no enabled handler \
                         calls it: `handler {caller} disable` first"
                    ));
                }
                self.subs.retain(|sub| sub.name != name);
                Ok(format!("sub {name}: deleted"))
            }
            SubRequest::Define { name, params, body } => self.define(name, &params, &body),
        }
    }

    /// Defines the sub `name`, or replaces the one of that name in its
    /// place: its parameters as they are written, `NAME:TYPE`, and its
    /// body. The sub is checked, and so are the subs and the enabled
    /// handlers that call it, against the subs as they would be.
    fn define(&mut self, name: String, params: &[String], body: &str) -> Result<String, String> {
        let mut typed: Vec<(String, Type)> = Vec::new();
        for param in params {
            let Some((param_name, written)) = param.split_once(':') else {
                return Err(format!("`{param}` is no parameter of a sub: a parameter is written `NAME:TYPE`"));
            };
            vars::check_name(param_name).map_err(|reason| format!("`{param}`: {reason}"))?;
            let ty = Type::variable(written).map_err(|reason| format!("`{param}`: {reason}"))?;
            if typed.iter().any(|(other, _)| other == param_name) {
                return Err(format!(
                    "`{param_name}` names two parameters of `{name}`: each has a name of its own"
                ));
            }
            typed.push((param_name.to_string(), ty));
        }
        // A bare call of a sub reads as one where the sub is there when
        // the line is read; this one counts, so that calling itself is
        // refused as a cycle.
        let mut known: Vec<String> = self.subs.iter().map(|sub| sub.name.clone()).collect();
        if !known.contains(&name) {
            known.push(name.clone());
        }
        let own = format!(" of the sub `{name}`: ");
        let steps = Handlers::read_action_in(Body { own: "", subs: &known }, &[body.to_string()]).map_err(|reason| {
            match reason == "the action has no command" {
                true => format!("the sub `{name}` has no command: a sub holds one command or more"),
                false => reason.replacen(" of the action: ", &own, 1),
            }
        })?;
        let sub = Sub {
            name: name.clone(),
            vars: Vars::typed(&typed),
            params: typed,
            steps: steps.into(),
        };
        let count = sub.steps.len();
        let mut tentative = self.subs.clone();
        let replaced = match tentative.iter().position(|other| other.name == name) {
            Some(at) => {
                tentative[at] = sub;
                true
            }
            None => {
                tentative.push(sub);
                false
            }
        };
        let kept = std::mem::replace(&mut self.subs, tentative);
        if let Err(reason) = self.check_definition(&name) {
            self.subs = kept;
            return Err(reason);
        }
        let commands = counted(count, "command", "commands");
        Ok(match replaced {
            true => format!("sub {name}: replaced, {commands}"),
            false => format!("sub {name}: defined, {commands}"),
        })
    }

    /// Checks the sub `name` as it is now among the subs: no cycle of
    /// calls, its body against its parameters and the globals, and every
    /// sub and enabled handler that calls it.
    fn check_definition(&self, name: &str) -> Result<(), String> {
        if let Some(cycle) = self.cycle(name) {
            let mut text = format!("`{}` calls `{}`", cycle[0], cycle[1]);
            for next in &cycle[2..] {
                text.push_str(&format!(", which calls `{next}`"));
            }
            return Err(format!("{text}: no sub calls itself, directly or through the subs it calls"));
        }
        let sub = self.sub(name)?;
        self.check_sub(sub).map_err(|reason| format!("the sub `{name}`: {reason}"))?;
        for caller in self
            .subs
            .iter()
            .filter(|other| other.name != name && Sub::calls_in(&other.steps).contains(&name))
        {
            self.check_sub(caller)
                .map_err(|reason| format!("the sub `{}`, which calls `{name}`: {reason}", caller.name))?;
        }
        for index in (0..self.list.len()).filter(|&index| self.list[index].enabled) {
            let handler = &self.list[index];
            if !self.reached(&handler.action).iter().any(|reached| reached.name == name) {
                continue;
            }
            self.check(index).map_err(|reason| {
                format!(
                    "the enabled handler `{}` calls `{name}`: {reason}; `handler {} disable` lets `{name}` change",
                    handler.name, handler.name
                )
            })?;
        }
        Ok(())
    }

    /// Checks the body of a sub against its parameters and the globals as
    /// they are: the commands on handlers are looked at when they are
    /// carried out.
    fn check_sub(&self, sub: &Sub) -> Result<(), String> {
        let fail = |step: &Step, reason: String| format!("line {}: `{}`: {reason}", step.line, step.head());
        self.check_steps(&sub.steps, self.scope_of_sub(sub), &fail)
    }

    /// The calls from the sub `name` back to itself, as the names along
    /// them, `name` first and last; none where there is no such cycle.
    fn cycle(&self, name: &str) -> Option<Vec<String>> {
        let mut paths: Vec<Vec<String>> = vec![vec![name.to_string()]];
        let mut seen: HashSet<String> = HashSet::new();
        while let Some(path) = paths.pop() {
            let last = path.last().expect("a path has a name");
            let Some(sub) = self.subs.iter().find(|sub| &sub.name == last) else {
                continue;
            };
            for called in Sub::calls_in(&sub.steps) {
                let mut longer = path.clone();
                longer.push(called.to_string());
                if called == name {
                    return Some(longer);
                }
                if seen.insert(called.to_string()) {
                    paths.push(longer);
                }
            }
        }
        None
    }

    fn event_named(event: &str) -> Result<&'static EventDef, String> {
        events::event(event).ok_or_else(|| format!("`{event}` is no event; the events are {}", events::event_names()))
    }

    /// Checks that a handler of this name can be made: the name is one,
    /// and the handler it depends on exists.
    fn can_make(&self, name: &str) -> Result<(), String> {
        check_name(name)?;
        let depends_on = base(name);
        if depends_on != name && !self.exists(depends_on) {
            return Err(format!(
                "`{name}` depends on the handler `{depends_on}`, and there is none; `handler {depends_on} event EVENT` makes it"
            ));
        }
        Ok(())
    }

    /// `handler NAME event EVENT`: makes the handler when there is none,
    /// and sets the event it is for.
    fn set_event(&mut self, name: &str, event: &str) -> Result<String, String> {
        let Some(index) = self.list.iter().position(|handler| handler.name == name) else {
            self.can_make(name)?;
            let event = Handlers::event_named(event)?;
            self.list.push(Handler::new(name, event));
            return Ok(format!("handler {name}: made, disabled, for {}", event.name));
        };
        let handler = &mut self.list[index];
        handler.open("its event")?;
        let event = Handlers::event_named(event)?;
        // To `timer` or away from it, the handler has the pace a new one
        // for the event has: neither a pace of `state` becomes a timer's,
        // nor a timer's that of a handler for `state`.
        if (handler.event.name == TIMED) != (event.name == TIMED) {
            handler.pace = Handler::first_pace(event);
        }
        handler.event = event;
        Ok(format!("handler {name}: event {}", handler.event.name))
    }

    /// Reads the words of an action for the handler `name`: one command,
    /// or with one argument the lines of a script.
    fn read_action(name: &str, words: &[String]) -> Result<Vec<Step>, String> {
        Handlers::read_action_in(Body { own: name, subs: &[] }, words)
    }

    /// Reads an action as `read_action` does, for `body`.
    fn read_action_in(body: Body, words: &[String]) -> Result<Vec<Step>, String> {
        let commands: Vec<(usize, Vec<String>)> = match words {
            [script] => {
                let lines = startup::read_body(script).map_err(|e| {
                    let reason = match e.reason.contains("a sub is defined outside every block") {
                        true => format!("{}; {ACTION_COMMANDS}", e.reason),
                        false => e.reason,
                    };
                    format!("line {} of the action: {reason}", e.line)
                })?;
                lines.into_iter().map(|(number, _, args)| (number, args)).collect()
            }
            words => vec![(0, words.to_vec())],
        };
        if commands.is_empty() {
            return Err("the action has no command".to_string());
        }
        let lined = matches!(words, [script] if script.contains('\n'));
        commands
            .iter()
            .map(|(number, words)| {
                Handlers::read_step_at(body, words, *number as u32).map_err(|reason| match lined {
                    true => format!("line {number} of the action: {reason}"),
                    false => reason,
                })
            })
            .collect()
    }

    fn read_step(name: &str, words: &[String]) -> Result<Step, String> {
        Handlers::read_step_at(Body { own: name, subs: &[] }, words, 0)
    }

    /// Reads one command of `body` written on the line `line`.
    fn read_step_at(body: Body, words: &[String], line: u32) -> Result<Step, String> {
        let name = body.own;
        let (attempt, words) = match words.split_first() {
            Some((first, rest)) if first == "try" => (true, rest),
            _ => (false, words),
        };
        let (spawned, words) = match words.split_first() {
            Some((first, rest)) if first == "spawn" => (true, rest),
            _ => (false, words),
        };
        if spawned {
            match words.first().map(String::as_str) {
                None => return Err("`spawn` is followed by no command".to_string()),
                Some("try") => return Err("`try` comes first: `try spawn COMMAND...`".to_string()),
                Some("spawn") => return Err("`spawn` stands in front of a command, and that is not `spawn` again".to_string()),
                Some("sleep") => return Err("a `sleep` is not spawned: it is a wait of the action it is in".to_string()),
                Some(_) => {}
            }
        }
        let texts: Vec<&str> = words.iter().map(String::as_str).collect();
        let values = |words: &[&str]| words.iter().map(|word| Word::read(word)).collect::<Result<Vec<Word>, String>>();
        let command = match texts[..] {
            [] => return Err("`try` is followed by no command".to_string()),
            ["im", ref rest @ ..] => {
                let (kind, rest) = match rest {
                    ["--type", kind, rest @ ..] => (ImType::named(kind)?, rest),
                    ["--type"] => return Err(format!("`im --type` takes a type: {}", ImType::NAMES)),
                    rest => (ImType::Default, rest),
                };
                let [to, text @ ..] = rest else {
                    return Err(Handlers::im_form());
                };
                if text.is_empty() {
                    return Err(Handlers::im_form());
                }
                Command::Im {
                    kind,
                    to: Word::read(to)?,
                    text: values(text)?,
                }
            }
            [said @ ("say" | "shout" | "whisper"), ref rest @ ..] => Handlers::read_say(said, values(rest)?)?,
            // The group is one word, and the text every word after it:
            // no word of the text is read for a group.
            ["group", "chat", ref rest @ ..] => match rest {
                [group, text @ ..] if !text.is_empty() => Command::GroupChat {
                    group: Word::read(group)?,
                    text: values(text)?,
                },
                _ => return Err("`group chat` takes a group and a message: `group chat GROUP MESSAGE...`".to_string()),
            },
            ["group", "invite", ref rest @ ..] => match rest {
                [group, avatar] => Command::GroupInvite {
                    group: Word::read(group)?,
                    avatar: Word::read(avatar)?,
                },
                _ => {
                    return Err(
                        "`group invite` takes a group and an avatar: `group invite GROUP AVATAR`; a name with \
                         spaces has to be quoted"
                            .to_string(),
                    )
                }
            },
            ["group", form, ..] => return Err(format!("`group {form}` is no command for an action; {ACTION_COMMANDS}")),
            ["handler", "list", ..] => return Err(Handlers::only_answers("handler list")),
            ["handler", target, ref form @ ..] => {
                let target = Target::read(target, name)?;
                match form {
                    ["pause", "start", keys @ ..] => Command::PauseStart {
                        handler: target,
                        keys: values(keys)?,
                    },
                    ["pause", "reset"] => Command::PauseReset { handler: target },
                    ["param", _, "show", ..] => return Err(format!("`show` is no form for an action: {WRITE_FORMS}")),
                    ["param", param, verb, ..] if !matches!(*verb, "type" | "delete") => {
                        vars::check_name(param)?;
                        Command::Write {
                            form: WriteForm::read(&format!("handler {target} param {param}"), &form[2..])?,
                            place: WritePlace::Param(target),
                            name: param.to_string(),
                        }
                    }
                    ["param", param] => {
                        vars::check_name(param)?;
                        return Err(format!("`handler {target} param {param}` is followed by no form; {WRITE_FORMS}"));
                    }
                    ["action", "-"] => return Err(body::DASH_FORM.to_string()),
                    ["action", ref rest @ ..] if !rest.is_empty() => {
                        if spawned {
                            return Err(
                                "a block is not spawned: `spawn` stands in front of a command, and `handler NAME action` \
                                 sets an action"
                                    .to_string(),
                            );
                        }
                        let words: Vec<String> = rest.iter().map(|word| word.to_string()).collect();
                        let of = target.of(name).to_string();
                        let inner = Body { own: &of, subs: body.subs };
                        let steps = Handlers::read_action_in(inner, &words).map_err(|reason| {
                            let lined = reason.strip_prefix("line ").and_then(|rest| rest.split_once(" of the action: "));
                            match lined {
                                Some((number, reason)) => {
                                    format!("the block `handler {target} action`, its line {number}: {reason}")
                                }
                                None => format!("the block `handler {target} action`: {reason}"),
                            }
                        })?;
                        Command::Block {
                            handler: target,
                            words,
                            steps,
                        }
                    }
                    form => {
                        let words: Vec<String> = form.iter().map(|word| word.to_string()).collect();
                        let mut fields = vec![target.of(name).to_string()];
                        fields.extend(words.iter().cloned());
                        let read = control::handler_request(fields)?;
                        let HandlerRequest::On { form, .. } = read else {
                            return Err(Handlers::only_answers("handler list"));
                        };
                        match form {
                            HandlerForm::Show => return Err(Handlers::only_answers(&format!("handler {target} show"))),
                            HandlerForm::Params => return Err(Handlers::only_answers(&format!("handler {target} param"))),
                            form => Command::Handler {
                                handler: target,
                                form,
                                words,
                            },
                        }
                    }
                }
            }
            ["global", ref rest @ ..] => match rest {
                [] => {
                    return Err(format!(
                        "`global` alone lists the globals, which is no command for an action; {WRITE_FORMS}"
                    ))
                }
                [global, form @ ..] => {
                    vars::check_name(global)?;
                    Command::Write {
                        form: WriteForm::read(&format!("global {global}"), form)?,
                        place: WritePlace::Global,
                        name: global.to_string(),
                    }
                }
            },
            [answer @ ("accept" | "decline"), ref rest @ ..] => {
                // The request itself, no kind, no written word and no
                // `--pay`; after it, for `accept`, the kinds to grant.
                let (request, kinds) = match (answer, rest) {
                    ("accept", [request, kinds @ ..]) => (Word::read(request).ok(), kinds),
                    (_, [request]) => (Word::read(request).ok(), &[][..]),
                    _ => (None, &[][..]),
                };
                let Some(request) = request.filter(|word| !matches!(word, Word::Literal(_))) else {
                    return Err(format!(
                        "`{answer}` in an action takes the request, `$ev`, and {}: `{answer} $ev`",
                        match answer {
                            "accept" => "after it the kinds of a script's request to grant",
                            _ => "nothing else",
                        }
                    ));
                };
                match answer {
                    "accept" => Command::Accept {
                        request,
                        kinds: Handlers::read_grant_kinds(kinds)?,
                    },
                    _ => Command::Decline(request),
                }
            }
            ["pay", ref rest @ ..] => Handlers::read_pay(rest)?,
            ["dialog", "answer", ref rest @ ..] => Handlers::read_dialog_answer(rest)?,
            ["dialog", "ignore", ref rest @ ..] => match rest {
                [dialog] => Command::DialogIgnore(Handlers::read_dialog(dialog, "ignore")?),
                _ => {
                    return Err(format!(
                        "`dialog ignore` in an action takes the dialog, `$ev`, and nothing else; {DIALOG_FORMS}"
                    ))
                }
            },
            ["dialog", form, ..] => return Err(format!("`dialog {form}` is no command for an action; {ACTION_COMMANDS}")),
            ["tp", ref rest @ ..] => Handlers::read_tp(rest)?,
            ["sit", ref rest @ ..] => Handlers::read_sit(rest)?,
            [moving @ ("stand" | "home"), ref rest @ ..] => {
                if !rest.is_empty() {
                    return Err(format!("`{moving}` takes no argument: `{moving}`"));
                }
                match moving {
                    "stand" => Command::Stand,
                    _ => Command::Home,
                }
            }
            ["tplm", ref rest @ ..] => match rest {
                [item] => Command::Tplm(Word::read(item)?),
                _ => return Err(format!("`tplm` takes one landmark: `tplm ITEM`; {ITEM_FORM}")),
            },
            [name @ ("requesttp" | "sendtp" | "addfriend"), ref rest @ ..] => {
                let [to, text @ ..] = rest else {
                    return Err(format!(
                        "`{name}` takes an avatar and, if wanted, a message: `{name} AVATAR [WORD...]`; a name of two \
                         words has to be quoted"
                    ));
                };
                let name = match name {
                    "requesttp" => "requesttp",
                    "sendtp" => "sendtp",
                    _ => "addfriend",
                };
                Command::ToAvatar {
                    name,
                    to: Word::read(to)?,
                    text: values(text)?,
                }
            }
            ["touch", ref rest @ ..] => Handlers::read_touch(rest)?,
            ["attach", ref rest @ ..] => {
                let [item, part @ ..] = rest else {
                    return Err(format!(
                        "`attach` takes an item and, if wanted, a body part: `attach ITEM [BODY PART...]`; {ITEM_FORM}"
                    ));
                };
                Command::Attach {
                    item: Word::read(item)?,
                    part: Handlers::written(part, "a body part")?,
                }
            }
            ["wear", ref rest @ ..] => match rest {
                [item] => Command::Wear(Word::read(item)?),
                _ => return Err(format!("`wear` takes one item: `wear ITEM`; {ITEM_FORM}")),
            },
            ["detach", ref rest @ ..] => match rest {
                [] => {
                    return Err(format!(
                        "`detach` takes an item, an attachment point or a kind of clothing: `detach WHAT...`; {ITEM_FORM}"
                    ))
                }
                [what] => Command::Detach(vec![Word::read(what)?]),
                what => {
                    let what = Handlers::written(what, "an attachment point or a kind of clothing")?;
                    Command::Detach(what.into_iter().map(Word::Literal).collect())
                }
            },
            ["anim", ref rest @ ..] => match rest {
                ["play", item] => Command::Anim {
                    stop: false,
                    item: Word::read(item)?,
                },
                ["stop", item] => Command::Anim {
                    stop: true,
                    item: Word::read(item)?,
                },
                _ => {
                    return Err(format!(
                        "`anim` in an action is `anim play ITEM` or `anim stop ITEM`, with `play` or `stop` written \
                         out; {ITEM_FORM}"
                    ))
                }
            },
            ["sound", ref rest @ ..] => match rest {
                [item] => Command::Sound(Word::read(item)?),
                _ => return Err(format!("`sound` takes one item: `sound ITEM`; {ITEM_FORM}")),
            },
            ["ding", ref rest @ ..] => match rest {
                [file, sinks @ ..] if !sinks.is_empty() => {
                    // A sink is the action's to say: never a value.
                    if let Some(value) = sinks.iter().find(|sink| sink.starts_with('$')) {
                        return Err(format!("`{value}`: a sink of `ding` is written out in an action, `local` or `web`"));
                    }
                    Command::Ding {
                        file: Word::read(file)?,
                        sinks: ding::sinks(sinks)?,
                    }
                }
                _ => return Err(format!("{}; FILE is written out or a value that is a `string`", ding::FORM)),
            },
            ["sleep", ref rest @ ..] => match rest {
                [length] => {
                    let length = Word::read(length)?;
                    if let Word::Literal(text) = &length {
                        parse_duration(text)?;
                    }
                    Command::Sleep(length)
                }
                _ => {
                    return Err(format!(
                        "`sleep` takes one duration: `sleep DURATION`, with DURATION {}, or a value that is a \
                         `duration`",
                        autoreply::DURATION_FORM
                    ))
                }
            },
            ["local", ref rest @ ..] => Handlers::read_local(rest)?,
            ["return"] if attempt || spawned => {
                return Err("`return` is neither tried nor spawned: it ends the body or the block it stands in".to_string())
            }
            ["return"] => Command::Return,
            ["return", ..] => {
                return Err("`return` gives back no value: it ends the body or the block it stands in, and takes no word".to_string())
            }
            ["for", text] if !spawned && !attempt => Handlers::read_for(body, text, line)?,
            ["for", ..] if spawned || attempt => {
                return Err("a `for` block is neither tried nor spawned: `try` and `spawn` stand in front of a command".to_string())
            }
            ["for", ..] => {
                return Err("a `for` block is written on lines of its own: `for NAME in VALUE`, its commands, and `end for`".to_string())
            }
            ["if", text] if !spawned => Handlers::read_if(body, text, line)?,
            ["if", ..] if spawned => {
                return Err("an `if` block is neither tried nor spawned: `spawn` stands in front of a command".to_string())
            }
            ["if", ..] => {
                return Err("an `if` block is written on lines of its own: `if CONDITION`, its commands, and `end if`".to_string())
            }
            ["sub", ..] => {
                return Err("`sub` is no command for an action: a sub is defined outside every block, with `sub NAME PARAM...`".to_string())
            }
            ["call", ref rest @ ..] => match rest {
                [] => return Err("`call` takes the name of a sub and its arguments: `call NAME ARG...`".to_string()),
                [sub, args @ ..] => {
                    control::check_sub_name(sub)?;
                    Command::Call {
                        sub: sub.to_string(),
                        args: Word::call_args(args)?,
                    }
                }
            },
            [sub, ref args @ ..] if body.subs.iter().any(|known| known == sub) => Command::Call {
                sub: sub.to_string(),
                args: Word::call_args(args)?,
            },
            [other, ..] => return Err(format!("`{other}` is no command for an action; {ACTION_COMMANDS}")),
        };
        let step = Step {
            attempt,
            spawned,
            command,
            line,
        };
        // A sub, or an `if` block outside a body, has no event and no
        // parent; the steps of its branches were looked at as they were
        // read.
        if name.is_empty() {
            let words = step.command.words().into_iter().find_map(Word::outside);
            if let Some(read) = words.or_else(|| step.tests().into_iter().find_map(Test::outside)) {
                return Err(format!(
                    "`{read}` stands outside every handler here: a sub, an `if` block outside a body and a `for` \
                     block outside a body have no event and no parent; a sub is handed what it needs as its parameters"
                ));
            }
        }
        Ok(step)
    }

    /// Reads the text of an `if` block, its condition first: the
    /// conditions as filter expressions, and the commands of each branch
    /// as those of `body`, numbered from `line`, the line of `if`.
    fn read_if(body: Body, text: &str, line: u32) -> Result<Command, String> {
        let branches = startup::read_branches(text).map_err(|e| format!("line {} of the `if` block: {}", e.line, e.reason))?;
        let mut read = Vec::new();
        let mut otherwise = None;
        for (condition, lines) in branches {
            let mut steps = Vec::new();
            for (number, _, words) in lines {
                let at = line + number as u32 - 1;
                let step =
                    Handlers::read_step_at(body, &words, at).map_err(|reason| format!("line {number} of the `if` block: {reason}"))?;
                steps.push(step);
            }
            match condition {
                Some(words) => {
                    let expr = Reader::read(&words).map_err(|reason| format!("the condition `{}`: {reason}", words.join(" ")))?;
                    read.push((expr, steps.into()));
                }
                None => otherwise = Some(steps.into()),
            }
        }
        Ok(Command::If { branches: read, otherwise })
    }

    /// Reads the words after `local`: `NAME type TYPE`, or a write of the
    /// local NAME, `set`, `add`, `remove` or `clear`.
    fn read_local(rest: &[&str]) -> Result<Command, String> {
        let Some((name, form)) = rest.split_first() else {
            return Err(format!(
                "`local` takes a name and a form: `local NAME type TYPE`; {}",
                control::LOCAL_FORMS
            ));
        };
        vars::check_name(name)?;
        match form {
            ["type", ty] => Ok(Command::Local {
                name: name.to_string(),
                ty: Type::variable(ty)?,
            }),
            ["type", ..] => Err(format!("`local {name} type` takes one type, such as `string` or `set<Avatar>`")),
            [shown @ ("show" | "delete"), ..] => Err(format!("{}; {}", control::local_no_form(shown), control::LOCAL_FORMS)),
            [] => Err(format!("`local {name}` is followed by no form; {}", control::LOCAL_FORMS)),
            [verb, ..] if !matches!(*verb, "set" | "add" | "remove" | "clear") => {
                Err(format!("`{verb}` is no form of a local; {}", control::LOCAL_FORMS))
            }
            form => Ok(Command::Write {
                form: WriteForm::read(&format!("local {name}"), form)?,
                place: WritePlace::Local,
                name: name.to_string(),
            }),
        }
    }

    /// Reads the text of a `for` block, `NAME in VALUE` first: the value
    /// read as `Over::read` reads it, and the commands of its body as
    /// those of `body`, numbered from `line`, the line of `for`.
    fn read_for(body: Body, text: &str, line: u32) -> Result<Command, String> {
        let (head, lines) = startup::read_loop(text).map_err(|e| format!("line {} of the `for` block: {}", e.line, e.reason))?;
        let [var, _, over] = <[String; 3]>::try_from(head).map_err(|_| body::FOR_FORM.to_string())?;
        let over = Over::read(&over)?;
        let mut steps = Vec::new();
        for (number, _, words) in lines {
            let at = line + number as u32 - 1;
            let step = Handlers::read_step_at(body, &words, at).map_err(|reason| format!("line {number} of the `for` block: {reason}"))?;
            steps.push(step);
        }
        Ok(Command::For {
            var,
            over,
            body: steps.into(),
        })
    }

    /// Reads words that are written out, the words of `what`: a value is
    /// never read as one.
    fn written(words: &[&str], what: &str) -> Result<Vec<String>, String> {
        let mut written = Vec::new();
        for word in words {
            match Word::read(word)? {
                Word::Literal(text) => written.push(text),
                value => {
                    return Err(format!(
                        "`{value}` cannot be {what}: {what} is written out, and a value is never read as one"
                    ))
                }
            }
        }
        Ok(written)
    }

    /// Reads `touch OBJECT [--prim NAME] [--face N] [--at U,V]` of an action: the
    /// object a UUID written out or a value, and the options written out
    /// and read as the `touch` command reads them, so that a mistake
    /// shows when the action is set.
    fn read_touch(rest: &[&str]) -> Result<Command, String> {
        let (mut object, mut options) = (None, Vec::new());
        let mut words = rest.iter();
        while let Some(word) = words.next() {
            if let option @ ("--prim" | "--face" | "--at") = *word {
                options.push(option.to_string());
                if let Some(taken) = words.next() {
                    match Word::read(taken)? {
                        Word::Literal(text) => options.push(text),
                        value => {
                            return Err(format!(
                                "what `{option}` takes is written out, not `{value}`: a value is never read as an \
                                 option or as what one takes; {TOUCH_FORM}"
                            ))
                        }
                    }
                }
                continue;
            }
            let read = match Word::read(word)? {
                Word::Literal(text) if uuid::Uuid::parse_str(&text).is_err() => {
                    return Err(format!(
                        "an object is given by its UUID or by a value that is an `Object`, not \"{text}\"; {TOUCH_FORM}"
                    ))
                }
                read => read,
            };
            match object {
                None => object = Some(read),
                Some(_) => return Err(format!("`touch` takes one object, not also `{read}`; {TOUCH_FORM}")),
            }
        }
        let Some(object) = object else {
            return Err(format!("`touch` takes an object; {TOUCH_FORM}"));
        };
        Handlers::aim(&options)?;
        Ok(Command::Touch { object, options })
    }

    /// Which prim and where the options of a `touch` have the click land,
    /// as the `touch` command reads them.
    fn aim(options: &[String]) -> Result<control::Aim, String> {
        let mut args = vec!["touch".to_string(), uuid::Uuid::nil().to_string()];
        args.extend(options.iter().cloned());
        match Request::decode(control::request_line(&args).as_bytes())? {
            Request::Touch(_, aim) => Ok(aim),
            other => unreachable!("`touch` read as {other:?}"),
        }
    }

    /// Reads the dialog of `dialog answer` or `dialog ignore` of an
    /// action: a value, never a written word, which could name another
    /// dialog than the event's.
    fn read_dialog(word: &str, verb: &str) -> Result<Word, String> {
        match Word::read(word)? {
            Word::Literal(_) => Err(format!(
                "`dialog {verb}` in an action takes the dialog, `$ev`, not \"{word}\": a number, `last` or an object \
                 can name another dialog than the one the event tells of; {DIALOG_FORMS}"
            )),
            dialog => Ok(dialog),
        }
    }

    /// Reads `dialog answer DIALOG LABEL [INDEX]` of an action. A written
    /// index is digits, and read when the action is set.
    fn read_dialog_answer(rest: &[&str]) -> Result<Command, String> {
        let (dialog, label, index) = match rest {
            [dialog, label] => (dialog, label, None),
            [dialog, label, index] => (dialog, label, Some(index)),
            _ => {
                return Err(format!(
                    "`dialog answer` in an action takes a dialog, a label and an index at most; {DIALOG_FORMS}"
                ))
            }
        };
        let dialog = Handlers::read_dialog(dialog, "answer")?;
        let label = Word::read(label)?;
        let index = match index.map(|index| Word::read(index)).transpose()? {
            Some(Word::Literal(text)) if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) => {
                return Err(format!(
                    "`{}` is no index: an index is a button's place in digits, counted from 0, or a value that is an \
                     `int`; a label of two words is quoted; {DIALOG_FORMS}",
                    quote(&text)
                ))
            }
            index => index,
        };
        Ok(Command::DialogAnswer { dialog, label, index })
    }

    /// Reads `pay` of an action by position: the amount, `avatar` or
    /// `object`, one word for the payee, and after an avatar a written
    /// `-d` or `--desc` with the words of the description. A written
    /// amount and a written object are read now, so that a mistake shows
    /// when the action is set.
    fn read_pay(rest: &[&str]) -> Result<Command, String> {
        let (amount, to, more) = match rest {
            [amount, "avatar", to, more @ ..] => (amount, PayWord::Avatar(Word::read(to)?), more),
            [amount, "object", object, more @ ..] => {
                let object = match Word::read(object)? {
                    Word::Literal(text) => match uuid::Uuid::parse_str(&text) {
                        Ok(_) => Word::Literal(text),
                        Err(_) => {
                            return Err(format!(
                                "an object is given by its UUID or by a value that is an `Object`, not \"{text}\"; \
                                 `scan --pay` lists what takes money"
                            ))
                        }
                    },
                    value => value,
                };
                if !more.is_empty() {
                    return Err(format!(
                        "a payment to an object takes no description and no other word after the object; {PAY_FORMS}"
                    ));
                }
                (amount, PayWord::Object(object), more)
            }
            _ => return Err(PAY_FORMS.to_string()),
        };
        let amount = match Word::read(amount)? {
            Word::Literal(text) => {
                control::parse_amount(&text).map_err(|e| format!("`pay`: {e}"))?;
                Word::Literal(text)
            }
            value => value,
        };
        // Only a written option starts a description: a value in its place
        // is no option, whatever it holds.
        let description = match more {
            [] => None,
            [option @ ("-d" | "--desc")] => return Err(format!("`{option}` takes the words of a description; {PAY_FORMS}")),
            [option @ ("-d" | "--desc"), text @ ..] => {
                let option = if *option == "-d" { "-d" } else { "--desc" };
                let text = text.iter().map(|word| Word::read(word)).collect::<Result<Vec<Word>, String>>()?;
                Some((option, text))
            }
            _ => return Err(PAY_FORMS.to_string()),
        };
        Ok(Command::Pay { amount, to, description })
    }

    /// Reads `tp` of an action, and checks what can be known before the
    /// types of its values are: that it has an argument, and, where the
    /// first one is written out, that it is X and that what is written of
    /// the coordinates is read as the `tp` command reads it. With a value
    /// first, `enable` judges the rest (`Handlers::tp_place`).
    fn read_tp(rest: &[&str]) -> Result<Command, String> {
        let words = rest.iter().map(|word| Word::read(word)).collect::<Result<Vec<Word>, String>>()?;
        match words.as_slice() {
            [] => {
                commands::parse_tp(&[])?;
            }
            [Word::Literal(_), Word::Literal(_), ..] | [Word::Literal(_)] => {
                // The coordinates written out from the start, as the
                // command reads them: the first value ends them.
                let written: Vec<String> = rest
                    .iter()
                    .zip(&words)
                    .take_while(|(_, word)| matches!(word, Word::Literal(_)))
                    .map(|(text, _)| text.to_string())
                    .collect();
                commands::parse_tp(&written)?;
            }
            [Word::Literal(x), ..] => {
                // Y is a value: X alone is checked, beside a number.
                commands::parse_tp(&[x.clone(), "0".to_string()])?;
            }
            _ => {}
        }
        Ok(Command::Tp(words))
    }

    /// The form the words of a `tp` make, read by the types of their
    /// values: `ty` gives the type of a value in the handler. Refuses
    /// words that make none, naming the value, its type and what is asked
    /// for there.
    fn tp_place<'a>(words: &'a [Word], ty: impl Fn(&Word) -> Result<Type, String>) -> Result<TpPlace<'a>, String> {
        let Some((first, rest)) = words.split_first() else {
            return Err(commands::parse_tp(&[]).err().unwrap_or_default());
        };
        let first_ty = match first {
            Word::Literal(_) => None,
            value => Some(ty(value)?),
        };
        match first_ty {
            Some(Type::Location) => {
                if !rest.is_empty() {
                    return Err(format!("a `Location` is the whole place of a `tp`: nothing follows `{first}`"));
                }
                return Ok(TpPlace::Location(first));
            }
            Some(Type::Vector) => {
                Handlers::tp_region(rest, &ty)?;
                return Ok(TpPlace::Position { at: first, region: rest });
            }
            Some(Type::Float) | None => {}
            // An `int` stands where a coordinate would: what it needs is
            // the type `float`.
            Some(found @ Type::Int) => Handlers::fits(first, found, Type::Float)?,
            Some(found) => {
                return Err(format!(
                    "`{first}` is {}, and a place is asked for there: a `tp` starts with a `Location`, a `Vector`, or X \
                     and Y as numbers or `float` values",
                    a_type(found)
                ))
            }
        }
        // X and Y, written out or `float` values, then Z or the region.
        let coordinate = |word: &Word| -> Result<String, String> {
            match word {
                Word::Literal(text) => Ok(text.clone()),
                value => {
                    Handlers::fits(value, ty(value)?, Type::Float)?;
                    Ok("0".to_string())
                }
            }
        };
        let x = first;
        let mut read = vec![coordinate(x)?];
        let Some((y, rest)) = rest.split_first() else {
            return Err(commands::parse_tp(&read).err().unwrap_or_default());
        };
        read.push(coordinate(y)?);
        let z = match rest.first() {
            Some(word @ Word::Literal(text)) if text.parse::<f32>().is_ok_and(f32::is_finite) => {
                read.push(text.clone());
                Some(word)
            }
            Some(Word::Literal(_)) | None => None,
            Some(value) => match ty(value)? {
                Type::Float => {
                    read.push("0".to_string());
                    Some(value)
                }
                Type::String => None,
                found => {
                    return Err(format!(
                        "`{value}` is {}, and a `float`, the height, or a `string`, the region, is asked for there",
                        a_type(found)
                    ))
                }
            },
        };
        // What is written of the coordinates, as the command reads it,
        // with a number in the place of each value.
        commands::parse_tp(&read)?;
        let region = &rest[usize::from(z.is_some())..];
        Handlers::tp_region(region, &ty)?;
        Ok(TpPlace::Coordinates { x, y, z, region })
    }

    /// Checks the words of a `tp`'s region: each value is a `string`.
    fn tp_region(region: &[Word], ty: impl Fn(&Word) -> Result<Type, String>) -> Result<(), String> {
        for word in region.iter().filter(|word| !matches!(word, Word::Literal(_))) {
            Handlers::fits(word, ty(word)?, Type::String)?;
        }
        Ok(())
    }

    /// Reads `sit OBJECT` or `sit ground` of an action: a UUID or
    /// `ground` written out, or a value.
    fn read_sit(rest: &[&str]) -> Result<Command, String> {
        let [seat] = rest else {
            return Err("`sit` takes one seat: `sit OBJECT` or `sit ground`".to_string());
        };
        let seat = match Word::read(seat)? {
            Word::Literal(text) => match commands::parse_sit(&text) {
                Ok(commands::SitTarget::Ground) => Seat::Ground(text),
                Ok(commands::SitTarget::Object(_)) => Seat::Object(Word::Literal(text)),
                Err(_) => {
                    return Err(format!(
                        "a seat is a UUID or `ground`, or a value that is an `Object`, not \"{text}\"; `scan` lists the \
                         objects around the avatar"
                    ))
                }
            },
            value => Seat::Object(value),
        };
        Ok(Command::Sit(seat))
    }

    /// Reads `say`, `shout` or `whisper` of an action with these words.
    /// The first word of `say`, when it is written out, is read as the
    /// chat bar reads the start of a message: for a channel, `/shout` or
    /// `/whisper`. Nothing else is read that way: no value, and no word
    /// of `shout` or `whisper`.
    fn read_say(said: &str, mut text: Vec<Word>) -> Result<Command, String> {
        let (name, mut volume) = match said {
            "shout" => ("shout", commands::SHOUT),
            "whisper" => ("whisper", commands::WHISPER),
            _ => ("say", commands::SAY),
        };
        let (mut channel, mut prefix) = (0, None);
        let first = match text.first() {
            Some(Word::Literal(first)) if name == "say" => Some(first.clone()),
            _ => None,
        };
        if let Some(first) = first {
            match commands::chat_prefix(&first)? {
                Prefix::Last(_) => {
                    return Err(
                        "`//` stands for the channel the operator's `say` used last, which an action neither uses nor \
                         changes: write the channel out, as in `say /5 ...`"
                            .to_string(),
                    )
                }
                // The word named a channel or a volume: what is left of
                // it, if anything, stays the first word of the text.
                Prefix::On {
                    channel: named,
                    volume: loud,
                    rest,
                } if rest.len() < first.len() => {
                    prefix = Some(first[..first.len() - rest.len()].trim_end().to_string());
                    (channel, volume) = (named, loud);
                    match rest.is_empty() {
                        true => {
                            text.remove(0);
                        }
                        false => text[0] = Word::Literal(rest.to_string()),
                    }
                }
                Prefix::On { .. } => {}
            }
        }
        if text.is_empty() {
            return Err(match prefix {
                Some(prefix) => format!("there is no text to say after `{prefix}`: `say {prefix} WORD...`"),
                None => format!("`{name}` takes a message: `{name} WORD...`"),
            });
        }
        Ok(Command::Say {
            name,
            prefix,
            channel,
            volume,
            text,
        })
    }

    /// Why a form of `handler` that only answers is no command for an
    /// action.
    fn only_answers(form: &str) -> String {
        format!("`{form}` only answers, and an action changes handlers and does not show them; {ACTION_COMMANDS}")
    }

    fn im_form() -> String {
        "`im` takes an avatar and a message: `im [--type TYPE] AVATAR MESSAGE...`; \
         a shell needs `$ev.sender` in single quotes"
            .to_string()
    }

    /// `handler NAME action COMMAND...`
    fn set_action(&mut self, index: usize, words: &[String]) -> Result<String, String> {
        // A word that is no command is a call where there is a sub of
        // that name as the action is read.
        let subs: Vec<String> = self.subs.iter().map(|sub| sub.name.clone()).collect();
        let handler = &mut self.list[index];
        handler.open("its action")?;
        handler.action = Handlers::read_action_in(
            Body {
                own: &handler.name,
                subs: &subs,
            },
            words,
        )?
        .into();
        let steps: Vec<String> = handler.action.iter().map(Step::one_line).collect();
        Ok(format!("handler {}: action: {}", handler.name, steps.join("; ")))
    }

    /// `handler NAME param PARAM FORM`: every form works on an enabled
    /// handler, but `delete` and a `type` that changes the type of a
    /// parameter that an enabled handler of its family reads or writes:
    /// the handler itself, one that depends on it and reads it as
    /// `$parent.params.PARAM`, or one whose action writes it.
    fn param_form(&mut self, index: usize, param: &str, form: VarForm) -> Result<String, String> {
        let owner = &self.list[index];
        let family = self.family(index);
        let user = |param: &str| {
            if owner.enabled && owner.reads(Home::Params, param) {
                return Some(User::reads(&owner.name));
            }
            let mut enabled = family.iter().map(|member| &self.list[*member]).filter(|member| member.enabled);
            enabled.find_map(|member| {
                let writes = member.writes(VarPlace::Params(&owner.name), param);
                let reads = base(&member.name) == owner.name && member.name != owner.name && member.reads(Home::Parent, param);
                (writes || reads).then(|| User {
                    handler: member.name.clone(),
                    writes,
                })
            })
        };
        let mut params = owner.params.clone();
        let answer = params.command(VarPlace::Params(&owner.name), param, form, &user)?;
        self.list[index].params = params;
        Ok(answer)
    }

    /// `handler NAME param`: a line for each parameter.
    fn params(&self, index: usize) -> String {
        let handler = &self.list[index];
        handler.params.all(&format!("the handler `{}` has no parameters", handler.name))
    }

    /// `handler NAME filter add LEFT OP RIGHT`: a list on the right of
    /// `in` and `not in`, a word or a value on the right of every other
    /// operator.
    fn filter_add(&mut self, index: usize, left: &str, op: FilterOp, right: &str) -> Result<String, String> {
        self.list[index].open("its filter")?;
        let test = Test::read(left, op, right)?;
        Handlers::no_locals(&[&test])?;
        self.held_fit(index, &[&test])?;
        Handlers::add_entry(&mut self.list[index], Entry::Test(test))
    }

    /// `handler NAME filter expression EXPRESSION...`
    fn filter_expression(&mut self, index: usize, words: &[String]) -> Result<String, String> {
        self.list[index].open("its filter")?;
        let expr = Reader::read(words)?;
        Handlers::no_locals(&expr.tests())?;
        self.held_fit(index, &expr.tests())?;
        Handlers::add_entry(&mut self.list[index], Entry::Expression(expr))
    }

    /// Reads the kinds to grant after `accept $ev`: a kind of a script's
    /// request written out, or a value that `enable` checks.
    fn read_grant_kinds(words: &[&str]) -> Result<Vec<Word>, String> {
        let read = |text: &&str| -> Result<Word, String> {
            match Word::read(text)? {
                Word::Literal(name) if !perms::Kind::SCRIPT.iter().any(|kind| kind.name() == name) => Err(format!(
                    "`accept` in an action takes the request, `$ev`, and after it the kinds of a script's request \
                     to grant: `{name}` is none of `anim`, `attach`, `controls` and `camera`, and a kind is one of \
                     them, a `RequestKind` value or a list of them"
                )),
                word => Ok(word),
            }
        };
        words.iter().map(read).collect()
    }

    /// That no value of `tests` reads a local: a filter reads none.
    fn no_locals(tests: &[&Test]) -> Result<(), String> {
        for test in tests {
            let left = match &test.left {
                Left::Value(word) => word.reads_locals().then(|| word.to_string()),
                Left::Kept(_) => None,
            };
            let right = match &test.right {
                Right::Word(word) => word.reads_locals().then(|| word.to_string()),
                Right::List(side) => {
                    let local = matches!(side.list, Listed::Var { home: Home::Locals, .. });
                    (local || side.list.word().is_some_and(Word::reads_locals)).then(|| side.to_string())
                }
                _ => None,
            };
            if let Some(word) = left.or(right) {
                return Err(format!("`{word}`: {NO_LOCAL_HERE}"));
            }
        }
        Ok(())
    }

    /// That a field after a variable in `tests` follows one that is an
    /// `Avatar`, an `Object` or a `Group`, where the variable is there to
    /// say; `enable` checks those that are not there yet.
    fn held_fit(&self, index: usize, tests: &[&Test]) -> Result<(), String> {
        let scope = self.scope(index);
        for test in tests {
            let words = [
                match &test.left {
                    Left::Value(word) => Some(word),
                    Left::Kept(_) => None,
                },
                match &test.right {
                    Right::Word(word) => Some(word),
                    _ => None,
                },
            ];
            for word in words.into_iter().flatten() {
                if let Word::Held(held) = word {
                    if let Ok(var) = scope.var(held.home, &held.name) {
                        if Held::collection(var.ty()).is_none() {
                            return Err(format!("`{word}`: {}", Held::follows(held.home, var.ty())));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn add_entry(handler: &mut Handler, entry: Entry) -> Result<String, String> {
        handler.filter.push(entry);
        let number = handler.filter.len();
        let entry = &handler.filter[number - 1];
        Ok(format!("handler {}: {} {number}: {entry}", handler.name, entry.what()))
    }

    /// `handler NAME filter remove N`
    fn filter_remove(&mut self, index: usize, number: &str) -> Result<String, String> {
        let handler = &mut self.list[index];
        handler.open("its filter")?;
        let entries = handler.filter.len();
        let place = number.parse::<usize>().ok().filter(|place| (1..=entries).contains(place));
        let Some(place) = place else {
            return Err(format!(
                "`{number}` is not the number of a test or an expression: the handler `{}` has {}, numbered from 1",
                handler.name,
                entries_words(&handler.filter)
            ));
        };
        let removed = handler.filter.remove(place - 1);
        Ok(format!("handler {}: removed {} {place}: {removed}", handler.name, removed.what()))
    }

    /// `handler NAME filter clear`
    fn filter_clear(&mut self, index: usize) -> Result<String, String> {
        let handler = &mut self.list[index];
        handler.open("its filter")?;
        let removed = std::mem::take(&mut handler.filter);
        Ok(format!("handler {}: removed {}", handler.name, entries_words(&removed)))
    }

    /// `handler NAME pause period DURATION`
    fn pause_period(&mut self, index: usize, period: &str) -> Result<String, String> {
        let handler = &mut self.list[index];
        handler.pause = parse_duration(period)?;
        Ok(format!("handler {}: pause {}", handler.name, format_duration(handler.pause)))
    }

    /// `handler NAME pause key VALUE...`: the pauses of the key before
    /// it are forgotten.
    fn pause_key(&mut self, index: usize, values: &[String]) -> Result<String, String> {
        let handler = &mut self.list[index];
        handler.open("its pause key")?;
        let read = |value: &String| Word::value(value, "a value of the pause key");
        let key = values.iter().map(read).collect::<Result<Vec<Word>, String>>()?;
        if let Some(word) = key.iter().find(|word| word.reads_locals()) {
            return Err(format!("`{word}`: {NO_LOCAL_HERE}"));
        }
        handler.key = key;
        handler.pauses.clear();
        Ok(format!("handler {}: pause key {}", handler.name, handler.key_words()))
    }

    /// Reads the written values of a `pause start` for the handler at
    /// `index`: as many as its pause key has, of its types.
    fn read_keys(&self, index: usize, keys: &[String]) -> Result<Vec<Key>, String> {
        let handler = &self.list[index];
        let types = handler.key_types(self.scope(index))?;
        if keys.len() != types.len() {
            return Err(self.key_count(index, &types, keys.len()));
        }
        let read = |(ty, word): (&Type, &String)| match Word::read(word)? {
            Word::Literal(word) => events::read_key(*ty, &word),
            _ => Err(format!(
                "`{word}` stands for a value of an event; written out, a key is the value itself"
            )),
        };
        types.iter().zip(keys).map(read).collect()
    }

    /// The error for a `pause start` with the wrong number of values.
    fn key_count(&self, index: usize, types: &[Type], given: usize) -> String {
        let handler = &self.list[index];
        let listed: Vec<String> = types.iter().map(|ty| a_type(*ty)).collect();
        let has = match types.len() {
            0 => "has no values".to_string(),
            count => format!(
                "has {}, {} ({})",
                counted(count, "value", "values"),
                listed.join(" and "),
                handler.key_words()
            ),
        };
        format!(
            "the pause key of `{0}` {has}, and `handler {0} pause start` was given {given}",
            handler.name
        )
    }

    /// `handler NAME pause start KEY...`
    fn pause_start(&mut self, index: usize, keys: &[String], now: Instant) -> Result<String, String> {
        let read = self.read_keys(index, keys)?;
        let handler = &mut self.list[index];
        handler.start_pause(read, now);
        let of = match keys.is_empty() {
            true => String::new(),
            false => format!(" of {}", keys.join(" ")),
        };
        Ok(format!(
            "handler {}: the pause{of} starts now, for {}",
            handler.name,
            format_duration(handler.pause)
        ))
    }

    /// `handler NAME pause reset`: forgets every pause, and says how many
    /// were running.
    fn pause_reset(&mut self, index: usize, now: Instant) -> String {
        let handler = &mut self.list[index];
        let running = handler.paused(now);
        handler.pauses.clear();
        format!("handler {}: forgot {}", handler.name, counted(running, "pause", "pauses"))
    }

    /// `handler A pause on EVENT KEY...`: makes a dependent handler,
    /// enabled, whose action starts `A`'s pause: `handler parent pause
    /// start KEY...`.
    fn pause_on(&mut self, name: &str, event: &str, keys: &[String]) -> Result<String, String> {
        let index = self.find(name)?;
        if base(name) != name {
            return Err(format!(
                "`{name}` depends on `{0}`, and nothing can depend on it: `handler {0} pause on` makes a handler for `{0}`",
                base(name)
            ));
        }
        self.list[index].open("the handlers that start its pause")?;
        let made = (1..)
            .map(|number| match number {
                1 => format!("{name}:pause"),
                number => format!("{name}:pause{number}"),
            })
            .find(|made| !self.exists(made))
            .expect("a name that is not taken");
        check_name(&made).map_err(|_| format!("`{name}` is too long a name for `{made}` to be one"))?;
        let event = Handlers::event_named(event)?;
        let mut words: Vec<String> = ["handler", PARENT, "pause", "start"].map(str::to_string).to_vec();
        words.extend(keys.iter().cloned());
        let mut handler = Handler::new(&made, event);
        handler.action = vec![Handlers::read_step(&made, &words)?].into();
        let action = handler.action[0].to_string();
        self.list.push(handler);
        let last = self.list.len() - 1;
        if let Err(reason) = self.enable(last) {
            self.list.pop();
            return Err(reason);
        }
        Ok(format!("handler {made}: made, enabled, for {}: {action}", event.name))
    }

    /// `handler NAME rate period DURATION`
    fn rate_period(&mut self, index: usize, period: &str) -> Result<String, String> {
        let handler = &mut self.list[index];
        let period = parse_duration(period)?;
        if period.is_zero() {
            return Err("the period of a rate limit has to be longer than `0`".to_string());
        }
        handler.rate_period = period;
        Ok(format!("handler {}: rate limit {}", handler.name, handler.rate_words()))
    }

    /// `handler NAME rate limit NUMBER`
    fn rate_limit(&mut self, index: usize, limit: &str) -> Result<String, String> {
        let handler = &mut self.list[index];
        let read = limit.parse::<u64>().ok().filter(|limit| *limit >= 1);
        handler.rate_limit = read.ok_or_else(|| format!("`{limit}` is not a rate limit: a whole number, 1 or more"))?;
        Ok(format!("handler {}: rate limit {}", handler.name, handler.rate_words()))
    }

    /// `handler NAME rate pace DURATION`: for a handler for `state` or
    /// `timer` only. It applies at once: to the event a handler for
    /// `state` is owed, and to when the next event of a timer comes,
    /// counted from the moment its count runs from.
    fn rate_pace(&mut self, index: usize, pace: &str) -> Result<String, String> {
        let handler = &mut self.list[index];
        if !handler.paced() && !handler.ticks() {
            return Err(format!(
                "the handler `{}` is for `{}`: only a handler for `{PACED}` or `{TIMED}` has a pace",
                handler.name, handler.event.name
            ));
        }
        let read = parse_duration(pace)?;
        if handler.ticks() && read.is_zero() {
            return Err(format!(
                "`{pace}` is no pace for `{}`: the pace of a handler for `{TIMED}` is longer than `0`, `1s` or more",
                handler.name
            ));
        }
        handler.pace = read;
        Ok(format!("handler {}: pace {}", handler.name, format_duration(handler.pace)))
    }

    /// Checks everything of a handler that `enable` asks for but its
    /// family: an action, values, fields that exist, types that fit.
    /// Returns its filter as it is read from now on.
    fn check(&self, index: usize) -> Result<Vec<Reading>, String> {
        let handler = &self.list[index];
        let name = &handler.name;
        if handler.action.is_empty() {
            return Err(format!(
                "the handler `{name}` has no action; `handler {name} action COMMAND...` sets one"
            ));
        }
        // Every variable it reads exists and, where it is neither a list
        // nor a set, has a value. One it does not read is asked nothing.
        let scope = self.scope_of(handler);
        for (home, var) in handler.variables() {
            let place = scope.place(home);
            let var = scope.var(home, &var)?;
            if var.value().is_none() {
                return Err(format!(
                    "{} has no value; `{} {} set VALUE` gives it one",
                    place.named(var.name()),
                    place.prefix(),
                    var.name()
                ));
            }
        }
        if handler.ticks() && handler.pace.is_zero() {
            return Err(format!(
                "the handler `{name}` is for `{TIMED}` and has no pace; `handler {name} rate pace DURATION` gives it one"
            ));
        }
        let mut checks = Vec::new();
        for (place, entry) in handler.filter.iter().enumerate() {
            let checked = match entry {
                Entry::Test(test) => {
                    let fail = |reason: String| format!("test {} of `{name}`: {reason}", place + 1);
                    Reading::Test(self.check_test(self.scope_of(handler), test).map_err(fail)?)
                }
                Entry::Expression(expr) => {
                    let fail = |reason: String| format!("expression {} of `{name}`: {reason}", place + 1);
                    self.check_expr(self.scope_of(handler), expr).map_err(fail)?
                }
            };
            checks.push(checked);
        }
        handler
            .key_types(self.scope(index))
            .map_err(|reason| format!("the pause key of `{name}`: {reason}"))?;
        let fail = |step: &Step, reason: String| format!("the action of `{name}`: `{}`: {reason}", step.head());
        self.check_steps(&handler.action, self.scope_of(handler), &fail)?;
        Ok(checks)
    }

    /// Checks the steps of an action, or of a branch, against the event
    /// and the variables of `scope`, as `enable` does: values that fit,
    /// and the commands the event allows. `fail` says which step failed.
    fn check_steps(&self, steps: &[Step], outer: Scope, fail: &dyn Fn(&Step, String) -> String) -> Result<(), String> {
        let name = outer.handler;
        let event = outer.event;
        // The locals of the blocks around these steps, and from line to
        // line those these steps declare; a body starts with none.
        let mut locals = match outer.locals {
            Locals::Checked(known) => known.clone(),
            _ => LocalScope::default(),
        };
        for step in steps {
            let scope = Scope {
                locals: Locals::Checked(&locals),
                ..outer
            };
            let ty = |word: &Word| word.ty(event, scope);
            let fail = |reason: String| fail(step, reason);
            if step.command.moves() && events::covers("moved", event.name) {
                return Err(fail(
                    "a handler for `moved` does not move the avatar: its movement would fire it, or another handler \
                     for `moved`, again"
                        .to_string(),
                ));
            }
            match &step.command {
                Command::Im { to, text, .. } => {
                    if events::covers("sent", event.name) {
                        return Err(fail(
                            "a handler for `sent` sends no instant message: what it sent would fire it, or another \
                             handler for `sent`, again"
                                .to_string(),
                        ));
                    }
                    if !matches!(to, Word::Literal(_)) {
                        Handlers::fits(to, ty(to).map_err(fail)?, Type::Avatar).map_err(fail)?;
                    }
                    for word in text.iter().filter(|word| !matches!(word, Word::Literal(_))) {
                        Handlers::fits(word, ty(word).map_err(fail)?, Type::String).map_err(fail)?;
                    }
                }
                Command::Say { text, .. } => {
                    if events::covers("sent", event.name) {
                        return Err(fail(
                            "a handler for `sent` says nothing: what it said would fire it, or another handler for \
                             `sent`, again"
                                .to_string(),
                        ));
                    }
                    for word in text.iter().filter(|word| !matches!(word, Word::Literal(_))) {
                        Handlers::fits(word, ty(word).map_err(fail)?, Type::String).map_err(fail)?;
                    }
                }
                Command::GroupChat { group, text } => {
                    if events::covers("sent", event.name) {
                        return Err(fail(
                            "a handler for `sent` says nothing: what it said would fire it, or another handler for \
                             `sent`, again"
                                .to_string(),
                        ));
                    }
                    // A written group is read when the action is
                    // carried out: the avatar's groups change.
                    if !matches!(group, Word::Literal(_)) {
                        Handlers::fits(group, ty(group).map_err(fail)?, Type::Group).map_err(fail)?;
                    }
                    for word in text.iter().filter(|word| !matches!(word, Word::Literal(_))) {
                        Handlers::fits(word, ty(word).map_err(fail)?, Type::String).map_err(fail)?;
                    }
                }
                // A handler outside the family is looked at when the
                // command is carried out: an action may make it first.
                Command::PauseStart { handler: target, .. } | Command::PauseReset { handler: target } => {
                    if scope.sub.is_none() && target.in_family(name) {
                        self.find(target.of(name)).map_err(fail)?;
                    }
                }
                Command::Write {
                    place: WritePlace::Param(target),
                    ..
                } if scope.sub.is_some() || !target.in_family(name) => {}
                // A block's lines are checked against their event when
                // their handler is enabled.
                Command::Handler { .. } | Command::Block { .. } => {}
                // Each condition as a filter expression, and each branch
                // as the steps around it.
                Command::If { branches, otherwise } => {
                    for (expr, _) in branches {
                        self.check_expr(scope, expr)
                            .map_err(|reason| fail(format!("the condition `{expr}`: {reason}")))?;
                    }
                    for steps in branches.iter().map(|(_, steps)| steps).chain(otherwise) {
                        self.check_steps(steps, scope, &|inner: &Step, reason: String| {
                            format!("line {}: `{}`: {reason}", inner.line, inner.head())
                        })
                        .map_err(fail)?;
                    }
                }
                // The sub is there and its arguments fit; for a handler the
                // commands it reaches are checked against the event too.
                Command::Call { sub, args } => {
                    let called = self.sub(sub).map_err(fail)?;
                    Handlers::check_args(called, args, &ty).map_err(fail)?;
                    // A sub's own definition has no event: what it calls was
                    // checked as that was defined.
                    if !scope.event.name.is_empty() {
                        let inner = Scope {
                            params: &called.vars,
                            parent: None,
                            sub: Some(&called.name),
                            locals: Locals::Refused,
                            ..scope
                        };
                        let named = |inner: &Step, reason: String| {
                            format!("the sub `{}`: line {}: `{}`: {reason}", called.name, inner.line, inner.head())
                        };
                        self.check_steps(&called.steps, inner, &named).map_err(fail)?;
                    }
                }
                Command::Write {
                    place,
                    name: written,
                    form,
                } => {
                    let (vars, at) = match place {
                        WritePlace::Param(target) => {
                            let target = &self.list[self.find(target.of(name)).map_err(fail)?];
                            (&target.params, VarPlace::Params(&target.name))
                        }
                        WritePlace::Global => (&self.globals, VarPlace::Globals),
                        WritePlace::Local => (&locals.vars, VarPlace::Local),
                    };
                    let var = vars.get(written).ok_or_else(|| at.none(written)).map_err(fail)?;
                    Handlers::check_write(var, at, form, ty).map_err(fail)?;
                }
                Command::Accept { request, kinds } => {
                    Handlers::fits(request, ty(request).map_err(fail)?, Type::Request).map_err(fail)?;
                    // A sub has no event: the kinds are checked against the
                    // event of a handler that calls it.
                    if !kinds.is_empty() && !event.name.is_empty() && !matches!(event.name, "request" | "request:script") {
                        return Err(fail(format!(
                            "kinds to grant are for a script's request, and a handler for `{}` has none: a handler \
                             for `request:script` or `request` grants them",
                            event.name
                        )));
                    }
                    for kind in kinds.iter().filter(|kind| !matches!(kind, Word::Literal(_))) {
                        let got = ty(kind).map_err(fail)?;
                        if !(got.fits(Type::RequestKind) || got.element().is_some_and(|element| element.fits(Type::RequestKind))) {
                            return Err(fail(format!(
                                "`{kind}` is {}, and a kind to grant is a `RequestKind` or a list or a set of them",
                                a_type(got)
                            )));
                        }
                    }
                }
                Command::Decline(request) => {
                    Handlers::fits(request, ty(request).map_err(fail)?, Type::Request).map_err(fail)?;
                }
                Command::Pay { amount, to, description } => {
                    if events::covers("money", event.name) && event.name != "money:received" {
                        return Err(fail(
                            "only a handler for `money:received` pays among the handlers for `money`: a payment of \
                             the bot fires the others, which would fire it, or another such handler, again"
                                .to_string(),
                        ));
                    }
                    if !matches!(amount, Word::Literal(_)) {
                        Handlers::fits(amount, ty(amount).map_err(fail)?, Type::Amount).map_err(fail)?;
                    }
                    let (payee, wanted) = match to {
                        PayWord::Avatar(avatar) => (avatar, Type::Avatar),
                        PayWord::Object(object) => (object, Type::Object),
                    };
                    if !matches!(payee, Word::Literal(_)) {
                        Handlers::fits(payee, ty(payee).map_err(fail)?, wanted).map_err(fail)?;
                    }
                    let text = description.iter().flat_map(|(_, text)| text);
                    for word in text.filter(|word| !matches!(word, Word::Literal(_))) {
                        Handlers::fits(word, ty(word).map_err(fail)?, Type::String).map_err(fail)?;
                    }
                }
                Command::DialogAnswer { dialog, .. } | Command::DialogIgnore(dialog) => {
                    if events::covers("dialog_closed", event.name) {
                        return Err(fail(
                            "a handler for `dialog_closed` answers no dialog: the dialog it tells of is closed".to_string(),
                        ));
                    }
                    Handlers::fits(dialog, ty(dialog).map_err(fail)?, Type::Dialog).map_err(fail)?;
                    if let Command::DialogAnswer { label, index, .. } = &step.command {
                        if !matches!(label, Word::Literal(_)) {
                            Handlers::fits(label, ty(label).map_err(fail)?, Type::String).map_err(fail)?;
                        }
                        if let Some(index) = index.as_ref().filter(|index| !matches!(index, Word::Literal(_))) {
                            Handlers::fits(index, ty(index).map_err(fail)?, Type::Int).map_err(fail)?;
                        }
                    }
                }
                Command::Tp(words) => {
                    Handlers::tp_place(words, ty).map_err(fail)?;
                }
                Command::Sit(Seat::Object(object)) if !matches!(object, Word::Literal(_)) => {
                    Handlers::fits(object, ty(object).map_err(fail)?, Type::Object).map_err(fail)?;
                }
                Command::Sit(_) | Command::Stand | Command::Home => {}
                Command::ToAvatar { to, text, .. } => {
                    if !matches!(to, Word::Literal(_)) {
                        Handlers::fits(to, ty(to).map_err(fail)?, Type::Avatar).map_err(fail)?;
                    }
                    for word in text.iter().filter(|word| !matches!(word, Word::Literal(_))) {
                        Handlers::fits(word, ty(word).map_err(fail)?, Type::String).map_err(fail)?;
                    }
                }
                Command::Touch { object, .. } => {
                    if !matches!(object, Word::Literal(_)) {
                        Handlers::fits(object, ty(object).map_err(fail)?, Type::Object).map_err(fail)?;
                    }
                }
                Command::GroupInvite { group, avatar } => {
                    // A written group is read when the action is carried
                    // out, as that of `group chat`.
                    if !matches!(group, Word::Literal(_)) {
                        Handlers::fits(group, ty(group).map_err(fail)?, Type::Group).map_err(fail)?;
                    }
                    if !matches!(avatar, Word::Literal(_)) {
                        Handlers::fits(avatar, ty(avatar).map_err(fail)?, Type::Avatar).map_err(fail)?;
                    }
                }
                Command::Tplm(item)
                | Command::Attach { item, .. }
                | Command::Wear(item)
                | Command::Anim { item, .. }
                | Command::Sound(item) => {
                    if !matches!(item, Word::Literal(_)) {
                        Handlers::fits_item(item, ty(item).map_err(fail)?).map_err(fail)?;
                    }
                }
                Command::Ding { file, .. } => {
                    if !matches!(file, Word::Literal(_)) {
                        Handlers::fits(file, ty(file).map_err(fail)?, Type::String).map_err(fail)?;
                    }
                }
                Command::Detach(what) => {
                    for word in what.iter().filter(|word| !matches!(word, Word::Literal(_))) {
                        Handlers::fits_item(word, ty(word).map_err(fail)?).map_err(fail)?;
                    }
                }
                Command::Sleep(length) => {
                    if !matches!(length, Word::Literal(_)) {
                        Handlers::fits(length, ty(length).map_err(fail)?, Type::Duration).map_err(fail)?;
                    }
                }
                Command::Local { name: declared, .. } => {
                    if let Some(reason) = locals.taken(declared) {
                        return Err(fail(reason));
                    }
                }
                Command::Return => {}
                // The value, and the body with the loop variable as a
                // local of the element's type.
                Command::For { var, over, body } => {
                    if let Some(reason) = locals.taken(var) {
                        return Err(fail(reason));
                    }
                    let element = Handlers::check_over(over, scope).map_err(fail)?;
                    let mut inner = locals.clone();
                    inner.declare(var, element, step.line);
                    let scope = Scope {
                        locals: Locals::Checked(&inner),
                        ..scope
                    };
                    self.check_steps(body, scope, &|inner: &Step, reason: String| {
                        format!("line {}: `{}`: {reason}", inner.line, inner.head())
                    })
                    .map_err(fail)?;
                }
            }
            if let Command::Local { name: declared, ty } = &step.command {
                locals.declare(declared, *ty, step.line);
            }
        }
        Ok(())
    }

    /// The type of the elements a `for` block goes through: those of a
    /// list the bot keeps, or of a value that is a list or a set.
    fn check_over(over: &Over, scope: Scope) -> Result<Type, String> {
        match over {
            Over::Kept(side) => {
                side.list.check_scan(scope.event, scope)?;
                Ok(side.list.element().unwrap_or(Type::Any))
            }
            Over::Value(word) => {
                let ty = word.ty(scope.event, scope)?;
                ty.element().ok_or_else(|| format!("`{word}` is {}, and {FOR_VALUES}", a_type(ty)))
            }
        }
    }

    /// Checks the arguments of a call of `sub`: one for each parameter, in
    /// their order, each a written value of its type or a `$` value that
    /// fits it.
    fn check_args(sub: &Sub, args: &[Word], ty: &dyn Fn(&Word) -> Result<Type, String>) -> Result<(), String> {
        if args.len() != sub.params.len() {
            let given = match sub.params.get(args.len()) {
                Some((missing, _)) => format!("`{missing}` is not given"),
                None => format!("{} more are given", args.len() - sub.params.len()),
            };
            let takes = match sub.params.len() {
                0 => "no argument".to_string(),
                count => format!("{}, `{}`", counted(count, "argument", "arguments"), sub.opening()),
            };
            return Err(format!("`{}` takes {takes}: {given}", sub.name));
        }
        for ((param, wanted), arg) in sub.params.iter().zip(args) {
            let fits = match (wanted.element(), arg) {
                (Some(_), Word::Literal(text)) => Err(format!(
                    "`{text}` is written out, and a list or a set takes a `$` value that is a list: a variable, a \
                     local, a list the bot keeps or a list of the event, as `$globals.NAME`"
                )),
                (Some(element), word) => {
                    let got = match word.kept_itself() {
                        Some(side) => Ok(side.list.element()),
                        None => ty(word).map(Type::element),
                    };
                    got.and_then(|got| match got {
                        Some(got) if got.fits(element) => Ok(()),
                        Some(got) => Err(format!(
                            "`{word}` is a list of `{got}`, and a list of `{element}` is asked for there"
                        )),
                        None => Err(format!("`{word}` is no list, and a list of `{element}` is asked for there")),
                    })
                }
                (None, Word::Literal(text)) => events::read(*wanted, text).map(|_| ()),
                (None, word) => ty(word).and_then(|got| Handlers::fits(word, got, *wanted)),
            };
            fits.map_err(|reason| format!("the parameter `{param}` of `{}` is a `{wanted}`: {reason}", sub.name))?;
        }
        Ok(())
    }

    /// Checks a write of an action against the variable it writes, which
    /// `at` says the place of: `add`, `remove` and `clear` are for a list
    /// or a set, `add` and `remove` for a number too, and the values fit
    /// its type. A number is counted on by one value, and has a value. A list or a set takes
    /// values of its element and lists of them; a `string` written words
    /// and texts, joined; any other variable written words, read joined
    /// as the operator's `set` reads them, or one value of its type.
    fn check_write(var: &Var, at: VarPlace, form: &WriteForm, ty: impl Fn(&Word) -> Result<Type, String>) -> Result<(), String> {
        let wanted = var.ty();
        let words = form.words();
        let Some(element) = wanted.element() else {
            if wanted.counts() && matches!(form, WriteForm::Add(_) | WriteForm::Remove(_)) {
                // A number is counted on by one value of its type, and
                // has to have a value to be counted on.
                let [step] = words else {
                    return Err(vars::one_step(at, var.name(), wanted, words.len()));
                };
                match step {
                    Word::Literal(text) => {
                        events::read(wanted, text)?;
                    }
                    value => Handlers::fits(value, ty(value)?, wanted)?,
                }
                // A local gets its value as the body is carried out.
                if var.value().is_none() && !matches!(at, VarPlace::Local) {
                    return Err(vars::nothing_to_count(at, var.name()));
                }
                return Ok(());
            }
            if !matches!(form, WriteForm::Set(_)) {
                return Err(vars::not_taken(at, var.name(), wanted, form.verb()));
            }
            let values: Vec<&Word> = words.iter().filter(|word| !matches!(word, Word::Literal(_))).collect();
            if wanted == Type::String {
                for word in values {
                    Handlers::fits(word, ty(word)?, Type::String)?;
                }
                return Ok(());
            }
            return match values[..] {
                [] => {
                    let written: Vec<&str> = words
                        .iter()
                        .map(|word| match word {
                            Word::Literal(text) => text.as_str(),
                            _ => unreachable!("written words only"),
                        })
                        .collect();
                    events::read(wanted, &written.join(" ")).map(|_| ())
                }
                [value] if words.len() == 1 => Handlers::fits(value, ty(value)?, wanted),
                _ => Err(format!(
                    "{} is {}, which takes one value: words written out, read together as the operator's `set` reads \
                     them, or one `$` value and nothing beside it",
                    at.named(var.name()),
                    a_type(wanted)
                )),
            };
        };
        for word in words {
            match word {
                Word::Literal(text) => {
                    events::read(element, text)?;
                }
                value => {
                    let given = ty(value)?;
                    if !given.fits(element) && !given.element().is_some_and(|of| of.fits(element)) {
                        return Err(format!(
                            "`{value}` is {}, and {} holds values of the type `{element}`: a value of that type or a \
                             list of them is asked for there",
                            a_type(given),
                            at.named(var.name())
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    /// Whether the value `word`, of the type `ty`, can name an inventory
    /// item: a `uuid` or an `Item`. A `string` is no path: a value is
    /// never read again as text.
    fn fits_item(word: &Word, ty: Type) -> Result<(), String> {
        if ty.fits(Type::Uuid) || ty.fits(Type::Item) {
            return Ok(());
        }
        Err(format!(
            "`{word}` is {}, and a `uuid` or an `Item` is asked for there: a path is written out, and a value is \
             never read as one",
            a_type(ty)
        ))
    }

    /// Checks a test of the handler's filter; returns it as it is read.
    fn check_test(&self, scope: Scope, test: &Test) -> Result<Check, String> {
        let word = match &test.left {
            // Every list the bot keeps holds something or nothing: there
            // is nothing to check. `Test::read` reads one only before
            // `is empty` and `is not empty`.
            Left::Kept(side) => {
                side.list.check_scan(scope.event, scope)?;
                return Ok(Check {
                    left: Left::Kept(side.clone()),
                    op: test.op,
                    right: Against::Is(Is::Empty),
                });
            }
            Left::Value(word) => word,
        };
        let ty = |word: &Word| word.ty(scope.event, scope);
        let left = ty(word)?;
        let right = match &test.right {
            Right::List(side) => {
                self.check_member(scope, word, left, &side.list)?;
                Against::List(side.clone())
            }
            // Any value may be absent, or not: nothing is asked of its
            // type. A type has to be one the value can be.
            Right::Is(Is::Null) => Against::Is(Is::Null),
            Right::Is(Is::Type(ty)) => {
                let of = word.narrowed_from(scope.event);
                Handlers::check_is(word, left, of, *ty)?;
                Against::Is(Is::Type(*ty))
            }
            // A text, which a parameter without a type is not, or a list.
            Right::Is(Is::Empty) => {
                if left.element().is_none() {
                    Handlers::fits(word, left, Type::String)
                        .map_err(|reason| format!("{reason}: `is empty` asks about a text or a list"))?;
                }
                Against::Is(Is::Empty)
            }
            Right::Word(right) => {
                let right_ty = match right {
                    Word::Literal(_) => None,
                    value => Some(ty(value)?),
                };
                Handlers::check_sides(test, word, left, right_ty)?
            }
        };
        Ok(Check {
            left: Left::Value(word.clone()),
            op: test.op,
            right,
        })
    }

    /// Checks every test of an expression, as a test of the filter is
    /// checked; the error names the test.
    fn check_expr(&self, scope: Scope, expr: &Expr) -> Result<Reading, String> {
        let parts = |parts: &[Expr]| parts.iter().map(|part| self.check_expr(scope, part)).collect::<Result<Vec<_>, _>>();
        match expr {
            Expr::Test(test) => self
                .check_test(scope, test)
                .map(Reading::Test)
                .map_err(|reason| format!("`{test}`: {reason}")),
            Expr::And(all) => parts(all).map(Reading::All),
            Expr::Or(any) => parts(any).map(Reading::Any),
            Expr::Bracket(inner) => self.check_expr(scope, inner),
            Expr::Not(inner) => self.check_expr(scope, inner).map(|part| Reading::Not(Box::new(part))),
        }
    }

    /// Checks a test of an operator other than `in` and `not in`, whose
    /// left side is `value` of the type `left`, and whose right side is a value of
    /// the type `right` or, with `None`, a written word. Returns what the
    /// left side is compared with from now on.
    fn check_sides(test: &Test, value: &Word, left: Type, right: Option<Type>) -> Result<Against, String> {
        let Right::Word(word) = &test.right else {
            unreachable!("a list stands on the right of `in` and `not in` only, and `null` or a type on that of `is`");
        };
        if *word == Word::Literal("null".to_string()) {
            return Err(format!(
                "an absent value is tested with `is null` and `is not null`, as in `{} is null`: `null` stands after \
                 `is` and `is not` only",
                value
            ));
        }
        // A written word against a text in lower case: with a capital it
        // could never be equal, nor be in it.
        if let (Word::Literal(text), true) = (word, value.lowered()) {
            let lowered = text.to_lowercase();
            if matches!(test.op.kind(), OpKind::Equality | OpKind::Text) && lowered != *text {
                return Err(format!(
                    "`{}` is in lower case, so it never has `{}`: write `{}`",
                    value,
                    quote(text),
                    quote(&lowered)
                ));
            }
        }
        let op = test.op.name();
        // A value on the right goes in as it is; a word is read as a type.
        let against = || Against::Value(word.clone());
        let written = |ty: Type| match word {
            Word::Literal(text) => events::read(ty, text).map(Against::Written),
            _ => unreachable!("a value has a type"),
        };
        let two_types = |right: Type| {
            format!(
                "`{}` is {} and `{word}` {}; the two sides of a test have one type",
                value,
                a_type(left),
                a_type(right)
            )
        };
        let listed = || {
            format!(
                "`{0}` is a list of values, which only `in`, `not in`, `contains`, `not contains`, `is empty` and `is not \
                 empty` test: `{0} in LIST`",
                value
            )
        };
        match test.op.kind() {
            OpKind::Membership => unreachable!("a membership test has a list on its right"),
            OpKind::Is => unreachable!("a test with `is` has `null` or a type on its right"),
            OpKind::Equality => {
                // A union against a value of one of its members: a
                // `Sender` equals an `Avatar` when it is that avatar. A
                // union has no written form, so a word keeps the errors
                // below.
                if let Some(right) = right.filter(|_| left.union()) {
                    return match right != left && right.fits(left) {
                        true => Ok(against()),
                        false => Err(format!(
                            "`{}` is {} and `{word}` {}; {} is compared with a value that is one of its members, such as `$me`",
                            value,
                            a_type(left),
                            a_type(right),
                            a_type(left)
                        )),
                    };
                }
                if left == Type::Sender {
                    return Err(format!(
                        "`{0}` is a `Sender`, which is compared through `{0}.Avatar` or `{0}.person`",
                        value
                    ));
                }
                if left.element().is_some() {
                    return Err(listed());
                }
                if !left.comparable() {
                    return Err(format!("`{}` is {}, which no test compares", value, a_type(left)));
                }
                match right {
                    None => written(left),
                    Some(right) if right != left => Err(two_types(right)),
                    Some(_) => Ok(against()),
                }
            }
            OpKind::Order => {
                if left.element().is_some() {
                    return Err(listed());
                }
                if !left.ordered() {
                    return Err(format!(
                        "`{}` is {}, which has no order: `{op}` compares an `int`, a `float`, an `amount`, a `channel`, a `duration` \
                         or a `time`",
                        value,
                        a_type(left)
                    ));
                }
                match right {
                    // A `time` has no written form, and `read` says so.
                    None => written(left),
                    Some(right) if right != left => Err(two_types(right)),
                    Some(_) => Ok(against()),
                }
            }
            OpKind::Text => {
                // A list of values on the left of `contains`: the right is
                // one of its values, written out or a value of that type.
                let among = matches!(test.op, FilterOp::Contains | FilterOp::NotContains);
                if let Some(element) = left.element().filter(|_| among) {
                    return match right {
                        None => written(element),
                        Some(right) => {
                            Handlers::fits(word, right, element)
                                .map_err(|reason| format!("{reason}: `{}` holds values of the type `{element}`", value))?;
                            Ok(against())
                        }
                    };
                }
                // Both sides are a `string`; `any` is none.
                Handlers::fits(value, left, Type::String).map_err(|reason| format!("{reason}: `{op}` tests a text"))?;
                match right {
                    None => written(Type::String),
                    Some(right) => {
                        Handlers::fits(word, right, Type::String).map_err(|reason| format!("{reason}: `{op}` tests a text"))?;
                        Ok(against())
                    }
                }
            }
        }
    }

    /// Checks the type of `is TYPE` against the left side, `word` of the
    /// type `left`, which an event may have narrowed from the union `of`:
    /// TYPE is that type, or a member of the union it is or was narrowed
    /// from.
    fn check_is(word: &Word, left: Type, of: Option<Type>, ty: Type) -> Result<(), String> {
        if ty.fits(left) || of.is_some_and(|of| ty.fits(of)) {
            return Ok(());
        }
        let mut can_be: Vec<Type> = Vec::new();
        for union in [Some(left), of].into_iter().flatten() {
            let members = match union.union() {
                true => union.members().to_vec(),
                false => vec![union],
            };
            for member in members {
                if IS_TYPES.contains(&member) && !can_be.contains(&member) {
                    can_be.push(member);
                }
            }
        }
        let names: Vec<String> = can_be.iter().map(|member| a_type(*member)).collect();
        Err(match names.len() {
            0 => format!(
                "`{word}` is {}, which is never {}: `is` asks that of a value that can be an `Avatar`, an `Object`, \
                 a `System` or a `Group`",
                a_type(left),
                a_type(ty)
            ),
            _ => format!(
                "`{word}` is {}, which can be {} and is never {}",
                a_type(left),
                or_list(&names),
                a_type(ty)
            ),
        })
    }

    /// Checks a membership test: a variable on the right exists and is a
    /// list or a set, and the left side is a value of the type of its
    /// elements, of a union that has it as a member, or a list of such
    /// values.
    fn check_member(&self, scope: Scope, word: &Word, left: Type, list: &Listed) -> Result<(), String> {
        list.check_scan(scope.event, scope)?;
        let holds = match list {
            Listed::Friends | Listed::Nearby => Type::Avatar,
            Listed::Groups => Type::Group,
            Listed::Objects(_) => Type::Object,
            Listed::Var { home, name } => {
                let var = scope.var(*home, name)?;
                match var.ty().element() {
                    Some(element) => element,
                    None => {
                        return Err(format!(
                            "`{list}` is {}, and the right of `in` and `not in` is a list or a set",
                            a_type(var.ty())
                        ))
                    }
                }
            }
        };
        match holds.fits(left) || left.element() == Some(holds) {
            true => Ok(()),
            false => Err(format!(
                "`{word}` is {}, and the list `{list}` holds values of the type `{holds}`",
                a_type(left)
            )),
        }
    }

    /// Whether the value `word`, of the type `ty`, can go where a
    /// command asks for `wanted`.
    fn fits(word: &Word, ty: Type, wanted: Type) -> Result<(), String> {
        match (ty.fits(wanted), word) {
            (true, _) => Ok(()),
            (false, _) => Err(format!("`{word}` is {}, and {} is asked for there", a_type(ty), a_type(wanted))),
        }
    }

    /// Checks the `pause start` commands of the handler at `index`
    /// against the pause keys of the handlers they name.
    fn check_pause_starts(&self, index: usize) -> Result<(), String> {
        let handler = &self.list[index];
        for step in handler.action.iter() {
            let Command::PauseStart { handler: target, keys } = &step.command else {
                continue;
            };
            if !target.in_family(&handler.name) {
                continue;
            }
            let fail = |reason: String| format!("the action of `{}`: `{step}`: {reason}", handler.name);
            let target = self.find(target.of(&handler.name)).map_err(fail)?;
            let types = self.list[target].key_types(self.scope(target)).map_err(fail)?;
            if keys.len() != types.len() {
                return Err(fail(self.key_count(target, &types, keys.len())));
            }
            for (word, wanted) in keys.iter().zip(&types) {
                match word {
                    Word::Literal(text) => {
                        events::read_key(*wanted, text).map_err(fail)?;
                    }
                    value => {
                        let ty = value.ty(handler.event, self.scope_of(handler)).map_err(fail)?;
                        Handler::no_kept_avatar(value, ty).map_err(fail)?;
                        if ty != *wanted {
                            return Err(fail(format!(
                                "`{value}` is {}, and the pause key of `{}` has {} there",
                                a_type(ty),
                                self.list[target].name,
                                a_type(*wanted)
                            )));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// `handler NAME enable`
    fn enable(&mut self, index: usize) -> Result<String, String> {
        if self.list[index].enabled {
            return Ok(format!("handler {}: already enabled; nothing changed", self.list[index].name));
        }
        let checks = self.check(index)?;
        // The family: what starts a pause has to fit the key it names.
        for member in self.family(index) {
            if member == index || self.list[member].enabled {
                self.check_pause_starts(member)?;
            }
        }
        let handler = &mut self.list[index];
        handler.checks = checks;
        handler.enabled = true;
        handler.limited = false;
        handler.rate = None;
        handler.forget_state();
        // The event of this login, if it fired before, is handed to it
        // when the handlers are next asked for a step, with the bot to
        // look at.
        handler.restored_owed = events::covers(handler.event.name, RESTORED);
        Ok(format!("handler {}: enabled", handler.name))
    }

    /// `handler NAME disable`: the handler stops acting and the firings
    /// that wait are dropped, its own and those of the handlers that
    /// depend on it. Everything else is kept.
    fn disable(&mut self, index: usize) -> String {
        let name = self.list[index].name.clone();
        if !self.list[index].enabled {
            return format!("handler {name}: already disabled; nothing changed");
        }
        self.list[index].enabled = false;
        for handler in &mut self.list {
            if handler.name == name || base(&handler.name) == name {
                handler.waiting.clear();
                handler.filtering.clear();
                handler.sifter = None;
                handler.forget_state();
                // A firing in its sleep, or waiting for a lookup, ends at
                // once; one that waits for an answer ends after it.
                if handler.firing.as_ref().is_some_and(|firing| firing.sleeping) {
                    handler.firing = None;
                }
            }
        }
        format!("handler {name}: disabled")
    }

    /// `handler NAME delete`: removes the handler and those that depend
    /// on it.
    fn delete(&mut self, index: usize) -> String {
        let name = self.list[index].name.clone();
        let goes = |handler: &Handler| handler.name == name || (base(&name) == name && base(&handler.name) == name);
        let with: Vec<String> = self
            .list
            .iter()
            .filter(|handler| goes(handler) && handler.name != name)
            .map(|handler| handler.name.clone())
            .collect();
        for handler in self.list.iter_mut().filter(|handler| goes(handler)) {
            handler.doom();
        }
        match with.is_empty() {
            true => format!("handler {name}: deleted"),
            false => format!("handler {name}: deleted, with {}", with.join(" and ")),
        }
    }

    /// Whether the handler is enabled, disabled, or disabled by its rate
    /// limit.
    fn state_words(&self, index: usize) -> String {
        let handler = &self.list[index];
        match (handler.enabled, handler.limited) {
            (true, _) if !self.active(index) => format!("enabled, and not acting while `{}` is disabled", base(&handler.name)),
            (true, _) => "enabled".to_string(),
            (false, true) => format!("disabled by its rate limit of {}", handler.rate_words()),
            (false, false) => "disabled".to_string(),
        }
    }

    /// `handler list`
    fn list_text(&self) -> String {
        if self.list.is_empty() {
            return "there are no handlers".to_string();
        }
        let line = |index: usize| {
            let handler = &self.list[index];
            format!("{}\t{}\t{}", handler.name, handler.event.name, self.state_words(index))
        };
        (0..self.list.len()).map(line).collect::<Vec<_>>().join("\n")
    }

    /// `handler NAME show`
    fn show(&self, index: usize, now: Instant) -> String {
        let handler = &self.list[index];
        let mut lines = vec![
            format!("handler {}: {}", handler.name, self.state_words(index)),
            format!("event: {}", handler.event.name),
        ];
        match handler.params.is_empty() {
            true => lines.push("parameters: none".to_string()),
            false => lines.push("parameters:".to_string()),
        }
        for param in handler.params.iter() {
            lines.push(match param.value_words() {
                Some(_) if param.many() && param.values().is_empty() => format!("  {} ({}): empty", param.name(), param.ty()),
                Some(words) => format!("  {} ({}) = {words}", param.name(), param.ty()),
                None => format!("  {} ({}): no value", param.name(), param.ty()),
            });
        }
        match handler.filter.is_empty() {
            true => lines.push("filter: none".to_string()),
            false => lines.push("filter:".to_string()),
        }
        for (place, entry) in handler.filter.iter().enumerate() {
            lines.push(format!("  {}. {entry}", place + 1));
        }
        let key = match handler.key.is_empty() {
            true => "none".to_string(),
            false => handler.key.iter().map(Word::to_string).collect::<Vec<_>>().join(" "),
        };
        lines.push(format!(
            "pause: {}, key: {key}, running: {}",
            format_duration(handler.pause),
            handler.paused(now)
        ));
        lines.push(format!("rate limit: {}", handler.rate_words()));
        if handler.paced() || handler.ticks() {
            let pace = match handler.pace.is_zero() && handler.ticks() {
                true => "none".to_string(),
                false => format_duration(handler.pace),
            };
            lines.push(format!("pace: {pace}"));
        }
        match handler.action.is_empty() {
            true => lines.push("action: none".to_string()),
            false => lines.push("action:".to_string()),
        }
        lines.extend(handler.action.iter().flat_map(Step::lines).map(|line| format!("  {line}")));
        lines.join("\n")
    }

    // ----------------------------------------------------------- firings

    /// An event fired: the handlers it is for read their filters, in the
    /// order they were made, and a firing waits for each one it passed.
    /// A list is read as it is now, and one the bot keeps is asked of
    /// `view`. A `state` event goes to each handler for it at its pace
    /// instead (`fire_state`).
    pub fn fire(&mut self, event: &Event, view: &dyn View, now: Instant) {
        let name = event.name();
        if self.holds_back(name) {
            return;
        }
        if let Event::State(change) = event {
            self.fire_state(change, view, now);
            return;
        }
        // Nothing raises one: a handler for `timer` is handed its events
        // by its pace alone (`hand_tick`).
        if let Event::Timer { .. } = event {
            return;
        }
        // A handler enabled before it fired gets it here, and is owed it
        // no more.
        if let Event::AttachmentsRestored(_) = event {
            for handler in &mut self.list {
                handler.restored_owed = false;
            }
        }
        let record = event.record();
        let outcomes = Outcomes::default();
        // A request waited for the names and the owner it carries, and
        // for the name of its experience, before it fired: what did not
        // come is a lookup that failed for the event, and is not made
        // again.
        if let Event::Request(_) = event {
            for lookup in Value::Record(record.clone()).pending() {
                // A field is never a kept list: `pending` gives no list
                // lookup.
                let waited = match lookup {
                    Lookup::Names(_) | Lookup::Experience(_) | Lookup::Owner(_) => true,
                    Lookup::Group(_) | Lookup::Friends | Lookup::Groups | Lookup::Nearby => false,
                    Lookup::FriendNames | Lookup::NearbyNames | Lookup::Avatar(_) | Lookup::GroupNamed(_) => false,
                    // Where the object is was never asked before it fired,
                    // nor is an object nearby a field.
                    Lookup::Objects(_) | Lookup::Object(_) | Lookup::ObjectNamed(..) | Lookup::ObjectOf(..) => false,
                };
                if waited {
                    let why = "the request waited for it and it did not come".to_string();
                    outcomes.borrow_mut().insert(lookup, Err(why));
                }
            }
        }
        let values = Handlers::values(record, outcomes, view);
        for index in 0..self.list.len() {
            if !self.active(index) || !events::covers(self.list[index].event.name, name) {
                continue;
            }
            let request = match event {
                Event::Request(request) => request.command_words().map(|(kind, who)| Answer {
                    number: request.number,
                    kind,
                    who,
                    described: request.describe(),
                }),
                _ => None,
            };
            let dialog = match event {
                Event::Dialog(shown) => Some(shown.number),
                _ => None,
            };
            let fired = Fired {
                name,
                values: values.clone(),
                request,
                dialog,
            };
            self.hand(index, fired, view);
        }
    }

    /// What the tests, pause keys and actions of an event read: its
    /// record, and the bot's own avatar and the ready flags of the lists
    /// it keeps as they are now, with what its lookups come to, for every
    /// handler it is handed to.
    fn values(record: Record, outcomes: Outcomes, view: &dyn View) -> Values {
        Values {
            record,
            me: view.me().map_or(Value::Absent, |me| me.value()),
            state: view.state().map_or(Value::Absent, |state| state.value()),
            online: view.friend(uuid::Uuid::nil()).is_some(),
            groups_ready: view.member(uuid::Uuid::nil()).is_some(),
            nearby_ready: view.nearby(uuid::Uuid::nil()).is_some(),
            objects_ready: view.near_object(uuid::Uuid::nil(), Reach::REGION).is_some(),
            outcomes,
            again: Rc::default(),
            faults: Rc::default(),
        }
    }

    /// Hands an event to the handler at `index`: its filter is read at
    /// once, unless an earlier event waits to be filtered or this one
    /// needs a lookup first, and a firing waits if it passed.
    fn hand(&mut self, index: usize, fired: Fired, view: &dyn View) {
        if self.list[index].filtering.is_empty() {
            match self.filter_holds(index, &fired.values, view) {
                Got::Is(true) => {
                    self.list[index].waiting.push_back(fired);
                    return;
                }
                Got::Is(false) => return,
                Got::Must(word) => {
                    self.turned_away(index, &fired, &word);
                    return;
                }
                Got::Needs(_) => {}
            }
        }
        let handler = &mut self.list[index];
        handler.filtering.push_back(fired);
        if handler.sifter.is_none() {
            handler.sifter = Some(Task::new(sifting(self.mailbox.cx())));
        }
    }

    /// The avatar's state changed: each handler for `state` that acts is
    /// owed the state as it is now, unless it is the one it was last
    /// handed, and is handed it if its pace has passed and it is free.
    /// One that does not act forgets what it was handed.
    fn fire_state(&mut self, change: &StateChange, view: &dyn View, now: Instant) {
        for index in 0..self.list.len() {
            if !self.list[index].paced() {
                continue;
            }
            if !self.active(index) {
                self.list[index].forget_state();
                continue;
            }
            let handler = &mut self.list[index];
            // The first event it is handed carries the bot's `old`.
            let seen = handler.seen.get_or_insert_with(|| change.old.clone());
            handler.owed = (change.state != *seen).then(|| (change.state.clone(), change.time));
            self.hand_due(index, view, now);
        }
    }

    /// Hands the handler at `index` the `state` event it is owed, if it
    /// is due: with the state as it is owed and, as `old`, the state it
    /// was last handed. Whether it handed one over.
    fn hand_due(&mut self, index: usize, view: &dyn View, now: Instant) -> bool {
        if !self.list[index].due(now) || !self.active(index) {
            return false;
        }
        let handler = &mut self.list[index];
        let Some((state, time)) = handler.owed.take() else {
            return false;
        };
        let old = handler.seen.replace(state.clone()).flatten();
        handler.handed = Some(now);
        let event = Event::State(StateChange { time, state, old });
        let fired = Fired {
            name: PACED,
            values: Handlers::values(event.record(), Outcomes::default(), view),
            request: None,
            dialog: None,
        };
        self.hand(index, fired, view);
        true
    }

    /// Keeps the count of every handler for `timer`: one that does not act
    /// forgets it, and one that acts and has none starts it now.
    fn keep_count(&mut self, now: Instant) {
        for index in 0..self.list.len() {
            if !self.list[index].ticks() {
                continue;
            }
            let active = self.active(index);
            let handler = &mut self.list[index];
            match active {
                false => handler.handed = None,
                true => {
                    handler.handed.get_or_insert(now);
                }
            }
        }
    }

    /// Hands the handler at `index` a `timer` event, if it is for `timer`,
    /// acts, is free and its pace has passed since the moment its count
    /// runs from. The count goes on from when the event was due where it
    /// came less than a pace late, and from now where it came later.
    /// Whether it handed one over.
    fn hand_tick(&mut self, index: usize, view: &dyn View, now: Instant) -> bool {
        if !self.active(index) || !self.list[index].free() {
            return false;
        }
        let handler = &mut self.list[index];
        let Some(due) = handler.tick_due().filter(|due| now >= *due) else {
            return false;
        };
        handler.handed = Some(match now - due < handler.pace {
            true => due,
            false => now,
        });
        let event = Event::Timer { time: self.tick_time() };
        let fired = Fired {
            name: TIMED,
            values: Handlers::values(event.record(), Outcomes::default(), view),
            request: None,
            dialog: None,
        };
        self.hand(index, fired, view);
        true
    }

    /// Hands the handler at `index` the `attachments_restored` event of
    /// this login, if it is owed it since it was enabled, acts, and the
    /// event fired before. Owed once: nothing is handed where it has not
    /// fired yet, and the firing hands it then.
    fn hand_restored(&mut self, index: usize, view: &dyn View) {
        if !std::mem::take(&mut self.list[index].restored_owed) || !self.active(index) {
            return;
        }
        let Some(restored) = view.attachments_restored() else {
            return;
        };
        let event = Event::AttachmentsRestored(restored.clone());
        let fired = Fired {
            name: RESTORED,
            values: Handlers::values(event.record(), Outcomes::default(), view),
            request: None,
            dialog: None,
        };
        self.hand(index, fired, view);
    }

    /// The moment a `timer` event carries: the wall clock's, or in a test
    /// the one the test gives.
    fn tick_time(&self) -> u64 {
        #[cfg(test)]
        if let Some(time) = self.wall {
            return time;
        }
        wall_clock()
    }

    /// Whether the filter of the handler at `index` holds for an event:
    /// its entries read in their order, each until its outcome is known.
    fn filter_holds(&self, index: usize, values: &Values, view: &dyn View) -> Got<bool> {
        let handler = &self.list[index];
        for reading in &handler.checks {
            // An entry holds only where it comes out as holding: one that
            // is not decided turns the event away as one that does not
            // hold.
            match self.entry_holds(self.scope_of(handler), reading, true, values, view) {
                Got::Is(Some(true)) => {}
                Got::Is(_) => return Got::Is(false),
                Got::Needs(need) => return Got::Needs(need),
                Got::Must(word) => return Got::Must(word),
            }
        }
        Got::Is(true)
    }

    /// The line for an event the filter turned away because `must()`
    /// could not give its value.
    fn turned_away(&mut self, index: usize, fired: &Fired, word: &str) {
        let line = format!("handler {}: turned away {}: `{word}` is absent", self.list[index].name, fired.name);
        self.log.get_mut().push(line);
    }

    /// Reads the filter for the first event that waits to be filtered,
    /// for the filter task.
    fn sift(&mut self, index: usize, view: &dyn View) -> Sifted {
        let Some(fired) = self.list[index].filtering.front() else {
            return Sifted::Empty;
        };
        let got = self.filter_holds(index, &fired.values, view);
        if let Got::Needs(need) = got {
            return Sifted::Needs(need);
        }
        let Some(fired) = self.list[index].filtering.pop_front() else {
            return Sifted::Empty;
        };
        match got {
            Got::Is(true) => self.list[index].waiting.push_back(fired),
            Got::Must(word) => self.turned_away(index, &fired, &word),
            _ => {}
        }
        Sifted::Decided
    }

    /// What a lookup the filter waited for came to: kept with the event,
    /// and a line where it failed for `get()`.
    fn sift_looked(&mut self, index: usize, need: Need, outcome: Outcome) {
        let Some(fired) = self.list[index].filtering.front() else {
            return;
        };
        let kept = fired.values.keep(need.lookup, outcome);
        let name = self.list[index].name.clone();
        self.lookup_line(&name, &need, &kept);
    }

    /// The line for a lookup that failed, where it was made for `get()`
    /// or for a lazy field read without a method.
    fn lookup_line(&mut self, name: &str, need: &Need, outcome: &Outcome) {
        if let (Err(reason), false) = (outcome, need.must) {
            let line = format!("{}: lookup of `{}` failed: {reason}", whose(name), need.word);
            self.log.get_mut().push(line);
        }
    }

    /// Reads a word for a test: its value, or what it needs first.
    fn test_word(word: &Word, values: &Values, view: &dyn View, scope: Scope) -> Got<Value> {
        match word.value_in(values, view, scope) {
            Read::Value(value) => Got::Is(value),
            Read::Needs { lookup, must } => Got::Needs(Need {
                lookup,
                word: word.to_string(),
                must,
            }),
            Read::Must => Got::Must(word.to_string()),
        }
    }

    /// An avatar compared by its name, with its name looked up where it
    /// is not ready: the avatar with its name, or the lookup it needs.
    fn named(value: &Value, word: &str, values: &Values) -> Got<Value> {
        match value.named(&|lookup| values.outcome(lookup)) {
            Read::Value(value) => Got::Is(value),
            Read::Needs { lookup, .. } => Got::Needs(Need {
                lookup,
                word: format!("{word}.name"),
                must: false,
            }),
            Read::Must => Got::Is(value.clone()),
        }
    }

    /// Whether an entry of the handler's filter, or a part of one, holds
    /// for this event: yes, no, or not decided; or the lookup it needs
    /// first. `holds` is what is asked of the part: whether it holds, or
    /// with `false` whether it does not; `not` asks its part the other
    /// question. The parts are read from left to right, and no further
    /// than the answer to what is asked is known, so that nothing is read
    /// or looked up that cannot change it. Asked whether it holds, a part
    /// that is not decided answers as one that does not hold, so an entry
    /// without `not` reads what it read with two outcomes.
    fn entry_holds(&self, scope: Scope, reading: &Reading, holds: bool, values: &Values, view: &dyn View) -> Got<Option<bool>> {
        match reading {
            Reading::Test(check) => self.test_holds(scope, check, holds, values, view),
            // "Not decided" stays as it is.
            Reading::Not(part) => self
                .entry_holds(scope, part, !holds, values, view)
                .map(|outcome| outcome.map(|outcome| !outcome)),
            Reading::All(parts) => self.parts_hold(scope, parts, false, holds, values, view),
            Reading::Any(parts) => self.parts_hold(scope, parts, true, holds, values, view),
        }
    }

    /// `and` over `parts`, or with `any` `or`, asked whether it holds or,
    /// with `holds` false, whether it does not. `and` does not hold where
    /// a part does not hold, `or` holds where a part holds; otherwise each
    /// is not decided where a part is not, and else gives what all parts
    /// give. It stops at the part that settles it, and also, asked whether
    /// `and` holds or whether `or` does not, at a part that is not decided:
    /// what is asked can then no longer be so.
    fn parts_hold(&self, scope: Scope, parts: &[Reading], any: bool, holds: bool, values: &Values, view: &dyn View) -> Got<Option<bool>> {
        // `or` is settled by a part that holds, `and` by one that does not.
        let settles = any;
        let mut undecided = false;
        for part in parts {
            match self.entry_holds(scope, part, holds, values, view) {
                Got::Is(Some(outcome)) if outcome == settles => return Got::Is(Some(outcome)),
                Got::Is(Some(_)) => {}
                Got::Is(None) if holds != any => return Got::Is(None),
                Got::Is(None) => undecided = true,
                other => return other,
            }
        }
        Got::Is(match undecided {
            true => None,
            false => Some(!settles),
        })
    }

    /// Whether a test holds for this event: yes, no, or not decided; or
    /// the lookup it needs first. `holds` is what is asked of it, as for
    /// a part of an expression: a membership test of a list of values
    /// reads its elements no further than the answer to that is known.
    fn test_holds(&self, scope: Scope, check: &Check, holds: bool, values: &Values, view: &dyn View) -> Got<Option<bool>> {
        let word = match &check.left {
            Left::Kept(side) => return Handlers::kept_empty(side, check.op == FilterOp::Is, values, view, scope),
            Left::Value(word) => word,
        };
        let left = match Handlers::test_word(word, values, view, scope) {
            Got::Is(value) => value,
            Got::Needs(need) => return Got::Needs(need),
            Got::Must(word) => return Got::Must(word),
        };
        let right = match &check.right {
            Against::Written(value) => value.clone(),
            Against::Value(word) => match Handlers::test_word(word, values, view, scope) {
                Got::Is(value) => value,
                Got::Needs(need) => return Got::Needs(need),
                Got::Must(word) => return Got::Must(word),
            },
            Against::List(side) => {
                // An absent value is in no list, nor outside one, and
                // nothing is looked up for it.
                if left.is_absent() {
                    return Got::Is(None);
                }
                let list = match Handlers::kept_list(side, values, view, scope) {
                    Ok(list) => list,
                    Err(got) => return got,
                };
                let within = check.op == FilterOp::In;
                return Handlers::is_member(&left, &word.to_string(), &list, scope, within, holds, values, view);
            }
            // The one test an absent value can pass, `is null`.
            Against::Is(is) => return Got::Is(is.holds(check.op == FilterOp::Is, &left)),
        };
        // An avatar compared with one written by name, where its name is
        // not ready: its name is looked up.
        if matches!(check.op, FilterOp::Eq | FilterOp::Ne) && events::equal(&left, &right).is_none() {
            let (left, right) = match (&left, &right, &check.right) {
                (Value::Record(_), Value::Name(_), _) => match Handlers::named(&left, &word.to_string(), values) {
                    Got::Is(left) => (left, right),
                    other => return other.map(|_| None),
                },
                (Value::Name(_), Value::Record(_), Against::Value(word)) => match Handlers::named(&right, &word.to_string(), values) {
                    Got::Is(right) => (left, right),
                    other => return other.map(|_| None),
                },
                _ => (left, right),
            };
            return Got::Is(decided(check.op, &left, &right));
        }
        Got::Is(decided(check.op, &left, &right))
    }

    /// Whether an event of this full name is one an action brings about,
    /// which no handler is handed, counted for or logged: while a command
    /// that moves the avatar waits for its answer, or has not ended where
    /// it was spawned, every `teleport`, `region` and `sit` event; while
    /// one that changes what the avatar wears does, every `attachment`
    /// event; and the `sit:stood` owed to
    /// a command that took the avatar off its seat. What the avatar does
    /// otherwise forgets that a `sit:stood` is owed.
    fn holds_back(&mut self, name: &str) -> bool {
        let family = name.split(':').next().unwrap_or(name);
        let holding = |handler: &Handler| {
            let flight = handler.firing.as_ref().and_then(|firing| firing.flight);
            let detached = handler.detached.iter().map(|flight| flight.holds);
            flight.into_iter().chain(detached).any(|holds| holds.contains(&family))
        };
        let runs = self.runs.iter().filter_map(|run| run.firing.flight);
        if self.list.iter().any(holding) || runs.into_iter().any(|holds| holds.contains(&family)) {
            // A stand-up within the movement is the one that was owed.
            if name == "sit:stood" {
                self.stood_owed = false;
            }
            return true;
        }
        match name {
            "sit:stood" if self.stood_owed => {
                self.stood_owed = false;
                true
            }
            "sit:seated" | "session:lost" => {
                self.stood_owed = false;
                false
            }
            _ => false,
        }
    }

    /// Whether the bot knows a list it keeps now.
    fn kept_known(list: &Listed, view: &dyn View) -> bool {
        match list {
            Listed::Friends => view.friend(uuid::Uuid::nil()).is_some(),
            Listed::Groups => view.member(uuid::Uuid::nil()).is_some(),
            Listed::Nearby => view.nearby(uuid::Uuid::nil()).is_some(),
            Listed::Objects(scan) => view.near_object(uuid::Uuid::nil(), scan.reach()).is_some(),
            Listed::Var { .. } => true,
        }
    }

    /// What a test on a list the bot keeps comes to before the list is
    /// read: `None` where it is to be read, which is where the bot knows
    /// the list. In this order: a lookup of the list that failed for the
    /// event is not made again; a list the bot knows is read, whatever
    /// the method; `quick()` does not wait; and otherwise the list is
    /// looked up, unless it was for this event and the bot no longer knows
    /// it since, as when the session ended. Where the test is not decided,
    /// `must()` turns the event away. A membership test and an empty test
    /// share it. The distance of a `scan()` is read first; the list to
    /// read is given with it.
    fn kept_list<'a>(side: &'a ListSide, values: &Values, view: &dyn View, scope: Scope) -> Result<Cow<'a, Listed>, Got<Option<bool>>> {
        let must = side.method == Some(ListMethod::Must);
        let need = |lookup: Lookup, must: bool| {
            Got::Needs(Need {
                lookup,
                word: side.to_string(),
                must,
            })
        };
        let list = match side.list.reached(must, values, view, scope) {
            Ok(list) => list,
            Err(Read::Needs { lookup, must }) => return Err(need(lookup, must)),
            Err(Read::Must) => return Err(Got::Must(side.to_string())),
            Err(Read::Value(_)) => return Err(Got::Is(None)),
        };
        match list.state(side.method, values, view) {
            ListState::Read => Ok(list),
            ListState::GivenUp if must => Err(Got::Must(side.to_string())),
            ListState::GivenUp | ListState::NotWaited => Err(Got::Is(None)),
            ListState::Needs(lookup) => Err(need(lookup, must)),
        }
    }

    /// Whether a list the bot keeps holds nothing, or with `affirm` false
    /// whether it holds something: as `kept_list` says before the list is
    /// read, and where the bot knows the list, by how many it holds.
    fn kept_empty(side: &ListSide, affirm: bool, values: &Values, view: &dyn View, scope: Scope) -> Got<Option<bool>> {
        let list = match Handlers::kept_list(side, values, view, scope) {
            Ok(list) => list,
            Err(got) => return got,
        };
        // `Test::read` reads no variable as a list kept on the left.
        let count = list.count(view);
        Got::Is(count.map(|count| (count == 0) == affirm))
    }

    /// Whether `value` is in `list`: yes, no, or not decided. It is not
    /// decided for an absent value, for a list the bot does not know, and
    /// when the value equals no element while one comparison could not
    /// be made: an avatar by name against one whose name the bot does
    /// not know.
    fn member(value: &Value, list: &Listed, scope: Scope, view: &dyn View) -> Option<bool> {
        // The UUID of a record of this type; of another, none.
        let uuid_of = |ty: Type| match value {
            Value::Record(record) if record.ty == ty => match events::key(value) {
                Some(Key::Uuid(uuid)) => Some(uuid),
                _ => None,
            },
            _ => None,
        };
        if value.is_absent() {
            return None;
        }
        match list {
            // What is no avatar is no friend, if the bot knows its friends.
            Listed::Friends => match uuid_of(Type::Avatar) {
                Some(avatar) => view.friend(avatar),
                None => view.friend(uuid::Uuid::nil()).map(|_| false),
            },
            Listed::Groups => match uuid_of(Type::Group) {
                Some(group) => view.member(group),
                None => view.member(uuid::Uuid::nil()).map(|_| false),
            },
            // What is no avatar is no avatar nearby, likewise.
            Listed::Nearby => match uuid_of(Type::Avatar) {
                Some(avatar) => view.nearby(avatar),
                None => view.nearby(uuid::Uuid::nil()).map(|_| false),
            },
            // What is no object is no object nearby, likewise.
            Listed::Objects(scan) => match uuid_of(Type::Object) {
                Some(object) => view.near_object(object, scan.reach()),
                None => view.near_object(uuid::Uuid::nil(), scan.reach()).map(|_| false),
            },
            Listed::Var { home, name } => {
                let var = scope.var(*home, name).ok()?;
                let mut decided = true;
                for element in var.values() {
                    match events::equal(value, element) {
                        Some(true) => return Some(true),
                        Some(false) => {}
                        None => decided = false,
                    }
                }
                decided.then_some(false)
            }
        }
    }

    /// Whether `value` is in `list`, with the name of an avatar looked
    /// up where it is compared by name with the avatars the list holds
    /// and no element was equal by UUID.
    fn member_named(value: &Value, word: &str, list: &Listed, scope: Scope, values: &Values, view: &dyn View) -> Got<Option<bool>> {
        let member = Handlers::member(value, list, scope, view);
        if member.is_some() || !matches!(list, Listed::Var { .. }) {
            return Got::Is(member);
        }
        match Handlers::named(value, word, values) {
            Got::Is(named) if named != *value => Got::Is(Handlers::member(&named, list, scope, view)),
            Got::Is(_) => Got::Is(member),
            other => other.map(|_| None),
        }
    }

    /// Whether a membership test holds: yes, no, or not decided. `in`
    /// holds where the left side is in the list, `not in` where it is not,
    /// and neither is decided where that is not. Of a list of values on
    /// the left, `in` asks that every one is in the list and does not
    /// hold where one is outside it, and `not in` asks that none is and
    /// does not hold where one is inside it; where no element settles it
    /// so and one is not decided, the test is not decided. The elements
    /// are read no further than the answer to what is asked, `holds`, is
    /// known: asked whether the test holds, up to the first that leaves
    /// it short of holding.
    #[allow(clippy::too_many_arguments)]
    fn is_member(
        left: &Value,
        word: &str,
        list: &Listed,
        scope: Scope,
        within: bool,
        holds: bool,
        values: &Values,
        view: &dyn View,
    ) -> Got<Option<bool>> {
        let one = |value: &Value| Handlers::member_named(value, word, list, scope, values, view);
        let Value::List(elements) = left else {
            return one(left).map(|member| member.map(|member| member == within));
        };
        let mut undecided = false;
        for value in elements {
            match one(value) {
                Got::Is(Some(member)) if member == within => {}
                Got::Is(Some(_)) => return Got::Is(Some(false)),
                Got::Is(None) if holds => return Got::Is(None),
                Got::Is(None) => undecided = true,
                other => return other,
            }
        }
        Got::Is((!undecided).then_some(true))
    }

    /// Goes on with the firings: takes the answers that have come, lets
    /// the firings whose turn it is look at their pause and their rate
    /// limit, and carries out what needs no grid. Returns the next
    /// command the bot is to carry out and answer; `None` when nothing
    /// more can start before an answer or an event comes.
    pub fn act(&mut self, view: &dyn View, now: Instant) -> Option<Act> {
        self.bury();
        self.sweep();
        self.mailbox.set_clock(now);
        self.keep_count(now);
        if let Some(lookup) = self.asked.pop_front() {
            return Some(Act::Lookup(lookup));
        }
        for index in 0..self.list.len() {
            // A handler for `attachments_restored` enabled after it fired
            // is handed the event of this login once.
            self.hand_restored(index, view);
            // A handler for `state` that was owed an event is handed it
            // before it goes on, and again when its firing ended here; so
            // is one for `timer` whose pace has passed.
            self.hand_due(index, view, now);
            self.hand_tick(index, view, now);
            loop {
                self.sift_on(index, view, now);
                if let Some(lookup) = self.asked.pop_front() {
                    return Some(Act::Lookup(lookup));
                }
                if let Some(job) = self.advance(index, view, now) {
                    return Some(Act::Command(job));
                }
                if let Some(lookup) = self.asked.pop_front() {
                    return Some(Act::Lookup(lookup));
                }
                if !self.hand_due(index, view, now) && !self.hand_tick(index, view, now) {
                    break;
                }
            }
        }
        // The spawned calls, each as far as it gets.
        let ids: Vec<u64> = self.runs.iter().map(|run| run.id).collect();
        for id in ids {
            if let Some(job) = self.advance_run(id, view, now) {
                return Some(Act::Command(job));
            }
            if let Some(lookup) = self.asked.pop_front() {
                return Some(Act::Lookup(lookup));
            }
        }
        self.given.clear();
        None
    }

    /// Drives the task of the run `id` until it hands the bot a command or
    /// waits; a run whose task has ended is over.
    fn advance_run(&mut self, id: u64, view: &dyn View, now: Instant) -> Option<Job> {
        let run = self.runs.iter_mut().find(|run| run.id == id)?;
        let mut task = run.firing.task.take();
        let mailbox = self.mailbox.clone();
        let mut lent = Lent {
            handlers: self,
            view,
            now,
            index: usize::MAX,
            at: At::Run(id),
        };
        mailbox.drive_one(&mut task, &mut lent);
        let handed = self.handed.take();
        match (self.runs.iter_mut().find(|run| run.id == id), task) {
            (Some(run), Some(task)) => run.firing.task = Some(task),
            (Some(_), None) => self.runs.retain(|run| run.id != id),
            (None, _) => {}
        }
        handed
    }

    /// When the handlers are to go on by themselves: the end of the
    /// earliest sleep of a firing, of the earliest pace of a handler for
    /// `state` that is owed an event and free, or of a handler for
    /// `timer` that is free. A busy one needs no time: what frees it has
    /// the handlers go on.
    pub fn deadline(&self) -> Option<Instant> {
        let paces = (0..self.list.len())
            .filter(|index| self.active(*index))
            .filter_map(|index| self.list[index].pace_ends());
        let ticks = (0..self.list.len())
            .filter(|index| self.active(*index) && self.list[*index].free())
            .filter_map(|index| self.list[index].tick_due());
        self.mailbox.earliest().into_iter().chain(paces).chain(ticks).min()
    }

    /// `act` for a test that looks for the commands only, where no
    /// lookup is made.
    #[cfg(test)]
    pub(crate) fn next(&mut self, view: &dyn View, now: Instant) -> Option<Job> {
        match self.act(view, now)? {
            Act::Command(job) => Some(job),
            Act::Lookup(lookup) => panic!("the handlers asked for {lookup:?} where a command was looked for"),
            _ => panic!("the handlers asked for what is no command"),
        }
    }

    /// Drives the filter task of the handler at `index`, if it has one.
    fn sift_on(&mut self, index: usize, view: &dyn View, now: Instant) {
        let Some(task) = self.list[index].sifter.take() else {
            return;
        };
        let mut task = Some(task);
        let mailbox = self.mailbox.clone();
        let mut lent = Lent {
            handlers: self,
            view,
            now,
            index,
            at: At::Firing(index),
        };
        mailbox.drive_one(&mut task, &mut lent);
        let handler = &mut self.list[index];
        if handler.sifter.is_none() && !handler.filtering.is_empty() {
            handler.sifter = task;
        }
    }

    /// Whether a command of an action waits for its answer.
    pub fn in_flight(&self) -> bool {
        let flying = |handler: &Handler| handler.firing.as_ref().is_some_and(|firing| firing.flight.is_some());
        self.list.iter().any(flying) || self.runs.iter().any(|run| run.firing.flight.is_some())
    }

    /// Goes on with the handler at `index` as far as it gets without the
    /// bot: begins the firings whose turn it is, and drives the task of
    /// the one under way until it hands the bot a command or waits.
    fn advance(&mut self, index: usize, view: &dyn View, now: Instant) -> Option<Job> {
        loop {
            let handler = &mut self.list[index];
            let Some(firing) = handler.firing.as_mut() else {
                let event = handler.waiting.pop_front()?;
                self.begin(index, event, view);
                continue;
            };
            let mut task = firing.task.take();
            let mailbox = self.mailbox.clone();
            let mut lent = Lent {
                handlers: self,
                view,
                now,
                index,
                at: At::Firing(index),
            };
            mailbox.drive_one(&mut task, &mut lent);
            let handed = self.handed.take();
            match (self.list[index].firing.as_mut(), task) {
                (Some(firing), Some(task)) => firing.task = Some(task),
                // Its task has ended: so has the firing.
                (Some(_), None) => self.list[index].firing = None,
                (None, _) => {}
            }
            if handed.is_some() {
                return handed;
            }
            // It waits for an answer.
            if self.list[index].firing.is_some() {
                return None;
            }
        }
    }

    /// The turn of a firing has come: its task makes the lookups its
    /// pause key needs, and starts it. A firing whose request or dialog
    /// no longer waits is dropped before any of that, and without a line:
    /// another handler, the rules or the operator answered it first, or a
    /// newer dialog took the dialog's place.
    fn begin(&mut self, index: usize, event: Fired, view: &dyn View) {
        if !self.active(index) {
            return;
        }
        if event.request.as_ref().is_some_and(|request| !view.waits(request.number)) {
            return;
        }
        if event.dialog.is_some_and(|dialog| !view.dialog_waits(dialog)) {
            return;
        }
        let task = Task::new(firing(self.mailbox.cx()));
        self.list[index].firing = Some(Firing {
            event,
            keys: Vec::new(),
            task: Some(task),
            flight: None,
            sleeping: false,
            cursor: Cursor::new(self.list[index].action.clone()),
        });
    }

    /// The pause key of the firing at `index` can be read: the pause,
    /// then the rate limit, and then the action starts. Whether it does.
    fn start(&mut self, at: At, view: &dyn View, now: Instant) -> bool {
        // A run has no pause key, no pause and no rate limit.
        let At::Firing(index) = at else {
            return true;
        };
        let handler = &self.list[index];
        let Some(firing) = handler.firing.as_ref() else {
            return false;
        };
        let scope = self.scope_of(handler);
        let mut keys = Vec::new();
        for word in &handler.key {
            match events::key(&word.get(&firing.event.values, view, scope)) {
                Some(key) => keys.push(key),
                None => {
                    let line = format!("handler {}: gave up on {}: `{word}` is absent", handler.name, firing.event.name);
                    self.log.get_mut().push(line);
                    return false;
                }
            }
        }
        let handler = &mut self.list[index];
        let Some(firing) = handler.firing.as_ref() else {
            return false;
        };
        if handler.pauses.get(&keys).is_some_and(|start| handler.in_pause(*start, now)) {
            return false;
        }
        let counted = match handler.rate {
            Some((start, counted)) if now.saturating_duration_since(start) < handler.rate_period => counted,
            _ => {
                handler.rate = Some((now, 0));
                0
            }
        };
        if counted >= handler.rate_limit {
            handler.enabled = false;
            handler.limited = true;
            self.changed = true;
            handler.waiting.clear();
            handler.filtering.clear();
            handler.sifter = None;
            handler.forget_state();
            self.log.get_mut().push(format!(
                "handler {0}: disabled by its rate limit of {1}; `handler {0} enable` switches it on again",
                handler.name,
                handler.rate_words()
            ));
            return false;
        }
        handler.rate = handler.rate.map(|(start, counted)| (start, counted + 1));
        let line = format!("handler {}: acting on {}", handler.name, firing.event.name);
        if let Some(firing) = handler.firing.as_mut() {
            firing.keys = keys;
        }
        self.log.get_mut().push(line);
        true
    }

    /// The first lookup that the pause key of the firing at `index`
    /// needs, or the words of its `at`-th command; none where every one
    /// can be read, or where a `must()` cannot give its value, which
    /// gives the firing up.
    fn firing_needs(&self, index: At, view: &dyn View, step: bool) -> Option<Need> {
        let firing = self.firing_at(index)?;
        let words: Vec<&Word> = match (step, index) {
            (false, At::Firing(at)) => self.list[at].key.iter().collect(),
            (false, At::Run(_)) => Vec::new(),
            (true, _) => firing.cursor.step()?.command.words(),
        };
        for word in words {
            match word.value_in(&firing.event.values, view, self.scope_in(index)) {
                Read::Needs { lookup, must } => {
                    return Some(Need {
                        lookup,
                        word: word.to_string(),
                        must,
                    })
                }
                Read::Must => return None,
                Read::Value(_) => {}
            }
        }
        None
    }

    /// The firing at `index` waits for a lookup, or no longer does.
    fn firing_waits(&mut self, index: At, waits: bool) {
        if let Some(firing) = self.firing_at_mut(index) {
            firing.sleeping = waits;
        }
    }

    /// What a lookup the firing at `index` waited for came to: kept with
    /// the event, and a line where it failed for `get()`.
    fn firing_looked(&mut self, index: At, need: Need, outcome: Outcome) {
        let Some(firing) = self.firing_at(index) else {
            return;
        };
        let kept = firing.event.values.keep(need.lookup, outcome);
        let name = self.owner_name(index);
        self.lookup_line(&name, &need, &kept);
    }

    /// Whether the `at`-th command of the firing at `index` is a `tp`
    /// that waits for a teleport under way to end. While it waits, the
    /// firing is one that `disable` ends at once, as in a `sleep`.
    fn waits_for_teleport(&mut self, index: At, view: &dyn View) -> bool {
        let Some(firing) = self.firing_at_mut(index) else {
            return false;
        };
        let is_tp = matches!(
            firing.cursor.step(),
            Some(Step {
                command: Command::Tp(_),
                ..
            })
        );
        let waits = is_tp && view.teleporting();
        firing.sleeping = waits;
        waits
    }

    /// The `at`-th command of the action of the firing at `index`, as
    /// far as it gets here: one for the bot is put where `next` takes it,
    /// and the firing waits for its answer.
    fn turn(&mut self, index: At, view: &dyn View, now: Instant) -> Turn {
        let spawned = self
            .firing_at(index)
            .and_then(|firing| firing.cursor.step())
            .is_some_and(|step| step.spawned);
        match self.step(index, view, now) {
            Stepped::Over => Turn::Over,
            Stepped::Next => Turn::Next,
            Stepped::Entered => Turn::Entered,
            Stepped::Needs(need) => Turn::Needs(need),
            Stepped::Job(job, flight) => {
                if let Some(firing) = self.firing_at_mut(index) {
                    firing.flight = Some(flight.holds);
                }
                self.handed = Some(job);
                Turn::Answer(flight, spawned)
            }
            Stepped::Sleep(length) => {
                if let Some(firing) = self.firing_at_mut(index) {
                    firing.sleeping = true;
                }
                Turn::Sleep(length)
            }
        }
    }

    /// The spawned `at`-th command of the firing at `index` was not
    /// answered at once: it goes on by itself, and the firing with its
    /// next command. Whether the firing goes on.
    fn detach(&mut self, index: At, flight: Flight) -> bool {
        let Some(firing) = self.firing_at_mut(index) else {
            return false;
        };
        firing.flight = None;
        let described = flight.described.clone();
        // A spawned call's goes on as its handler's; it is let go where
        // the handler is gone.
        let owner = self.owner_name(index);
        if let Some(handler) = self.list.iter_mut().find(|handler| handler.name == owner) {
            handler.detached.push(flight);
        }
        self.settle(index, &described, true, Ok(()))
    }

    /// Looks at the spawned commands that went on by themselves: one that
    /// has been answered is let go, with the handler's line for it.
    fn sweep(&mut self) {
        for index in 0..self.list.len() {
            let name = self.list[index].name.clone();
            for flight in std::mem::take(&mut self.list[index].detached) {
                match answer_of(&flight.answer) {
                    None => self.list[index].detached.push(flight),
                    Some(Ok(text)) => {
                        if let Some(answered) = &flight.answered {
                            let line = format!("handler {name}: {answered}{}", granted_in_part(text.as_deref()));
                            self.log.get_mut().push(line);
                        }
                    }
                    Some(Err(reason)) => {
                        // It took the avatar off no seat.
                        if flight.unseats {
                            self.stood_owed = false;
                        }
                        self.log
                            .get_mut()
                            .push(format!("handler {name}: {} refused: {reason}", flight.described));
                    }
                }
            }
        }
    }

    /// The `sleep` that is the `at`-th command of the firing at `index`
    /// is over; whether the firing goes on. It writes no line.
    fn slept(&mut self, index: At) -> bool {
        let Some(firing) = self.firing_at_mut(index) else {
            return false;
        };
        firing.sleeping = false;
        let described = format!("sleep (command {})", firing.cursor.number());
        self.settle(index, &described, true, Ok(()))
    }

    /// The command handed to the bot for the `at`-th command of the
    /// firing at `index` was answered; whether the firing goes on.
    fn landed(&mut self, index: At, flight: Flight, outcome: Result<Option<String>, String>) -> bool {
        let (outcome, text) = match outcome {
            Ok(text) => (Ok(()), text),
            Err(reason) => (Err(reason), None),
        };
        self.answered = text;
        if let Some(firing) = self.firing_at_mut(index) {
            firing.flight = None;
        }
        // A command that was refused or failed took the avatar off no
        // seat.
        if outcome.is_err() && flight.unseats {
            self.stood_owed = false;
        }
        if let (Ok(()), Some(answered)) = (&outcome, &flight.answered) {
            let line = format!(
                "handler {}: {answered}{}",
                self.owner_name(index),
                granted_in_part(self.answered.as_deref())
            );
            self.log.get_mut().push(line);
        }
        self.settle(index, &flight.described, flight.attempt, outcome)
    }

    /// The firing at `index` goes on to its next command.
    fn next_step(&mut self, index: At) {
        if let Some(firing) = self.firing_at_mut(index) {
            firing.cursor.advance();
        }
    }

    /// The `at`-th command of the firing the handler at `index` is
    /// carrying out: handed to the bot, or carried out here. With no command left
    /// the action has succeeded and the pause starts.
    fn step(&mut self, index: At, view: &dyn View, now: Instant) -> Stepped {
        let Some(firing) = self.firing_at_mut(index) else {
            return Stepped::Over;
        };
        let Some(step) = firing.cursor.step().cloned() else {
            let keys = std::mem::take(&mut firing.keys);
            self.end_at(index, Ok(()));
            if let At::Firing(at) = index {
                self.list[at].start_pause(keys, now);
            }
            return Stepped::Over;
        };
        let values = firing.event.values.clone();
        if let Command::If { branches, otherwise } = &step.command {
            return self.step_if(index, branches, otherwise.as_ref(), &values, view);
        }
        if let Command::Call { sub, args } = &step.command {
            return self.step_call(index, &step, sub, args, &values, view);
        }
        if let Command::For { var, over, body } = &step.command {
            return self.step_for(index, var, over, body, &values, view);
        }
        match &step.command {
            // A local of the frame it stands in, which ends with it.
            Command::Local { name, ty } => {
                firing.cursor.declare(name, *ty);
                return Stepped::Next;
            }
            Command::Return => {
                firing.cursor.ret();
                return Stepped::Next;
            }
            _ => {}
        }
        // Nothing of the handler is changed from here on but by the
        // methods that end a command.
        let own = self.owner_name(index);
        let Some(firing) = self.firing_at(index) else {
            return Stepped::Over;
        };
        let absent = |word: &Word| format!("`{word}` is absent");
        match &step.command {
            Command::Im { kind, to, text } => {
                let scope = self.scope_in(index);
                let (to, shown) = match to {
                    Word::Literal(word) => (word.clone(), word.clone()),
                    // An avatar a variable keeps by name goes as the name
                    // was written, as one written out does.
                    word => match word.get(&values, view, scope) {
                        Value::Name(key) => {
                            let written = scope.written(word, &key);
                            (written.clone(), written)
                        }
                        value @ Value::Record(_) => match events::key(&value) {
                            Some(Key::Uuid(uuid)) => (uuid.to_string(), value.show()),
                            _ => return self.give_up(index, &absent(word)),
                        },
                        _ => return self.give_up(index, &absent(word)),
                    },
                };
                let mut parts = Vec::new();
                for word in text {
                    match word.get(&values, view, self.scope_in(index)) {
                        Value::Text(part) => parts.push(part),
                        _ => return self.give_up(index, &absent(word)),
                    }
                }
                let text = parts.join(" ");
                let option = match kind {
                    ImType::Default => String::new(),
                    kind => format!("--type {} ", kind.name()),
                };
                let (reply, answer) = mpsc::channel();
                let flight = Flight {
                    answer,
                    described: format!("im {option}{shown} {text}"),
                    attempt: step.attempt,
                    answered: None,
                    holds: &[],
                    unseats: false,
                };
                Stepped::Job(
                    Job {
                        handler: own.clone(),
                        request: Request::Im { to, text, kind: *kind },
                        reply,
                        standing: self.standing_at(index),
                    },
                    flight,
                )
            }
            Command::Say {
                name,
                prefix,
                channel,
                volume,
                text,
            } => {
                // The words joined into one line. A value is said as it
                // is: nothing of it is read for a channel.
                let mut parts = Vec::new();
                for word in text {
                    match word.get(&values, view, self.scope_in(index)) {
                        Value::Text(part) => parts.push(part),
                        _ => return self.give_up(index, &absent(word)),
                    }
                }
                let text = parts.join(" ");
                let written = match prefix {
                    Some(prefix) => format!("{name} {prefix}"),
                    None => name.to_string(),
                };
                let (reply, answer) = mpsc::channel();
                let flight = Flight {
                    answer,
                    described: format!("{written} {text}"),
                    attempt: step.attempt,
                    answered: None,
                    holds: &[],
                    unseats: false,
                };
                Stepped::Job(
                    Job {
                        handler: own.clone(),
                        request: Request::Chat {
                            channel: *channel,
                            volume: *volume,
                            text,
                        },
                        reply,
                        standing: self.standing_at(index),
                    },
                    flight,
                )
            }
            Command::GroupChat { group, text } => {
                // A written group goes as it is, a name or a UUID, and
                // is read when the command is carried out; a value
                // names its group by the UUID.
                let (group, shown) = match group {
                    Word::Literal(word) => (word.clone(), quote(word)),
                    word => match word.get(&values, view, self.scope_in(index)) {
                        value @ Value::Record(_) => match events::key(&value) {
                            Some(Key::Uuid(uuid)) => (uuid.to_string(), value.show()),
                            _ => return self.give_up(index, &absent(word)),
                        },
                        _ => return self.give_up(index, &absent(word)),
                    },
                };
                // The words joined into one line, which is the text and
                // nothing else: none of it is read for a group.
                let mut parts = Vec::new();
                for word in text {
                    match word.get(&values, view, self.scope_in(index)) {
                        Value::Text(part) => parts.push(part),
                        _ => return self.give_up(index, &absent(word)),
                    }
                }
                let text = parts.join(" ");
                let (reply, answer) = mpsc::channel();
                let flight = Flight {
                    answer,
                    described: format!("group chat {shown} {text}"),
                    attempt: step.attempt,
                    answered: None,
                    holds: &[],
                    unseats: false,
                };
                Stepped::Job(
                    Job {
                        handler: own.clone(),
                        request: Request::Group(GroupRequest::Chat { group, text }),
                        reply,
                        standing: self.standing_at(index),
                    },
                    flight,
                )
            }
            Command::PauseStart { handler: target, keys } => {
                let values: Vec<Value> = keys.iter().map(|word| word.get(&values, view, self.scope_in(index))).collect();
                if let Some(place) = values.iter().position(Value::is_absent) {
                    return self.give_up(index, &absent(&keys[place]));
                }
                let target = target.of(&own).to_string();
                let outcome = self.start_from_action(&target, keys, &values, now);
                self.next_or_over(index, &step.to_string(), step.attempt, outcome)
            }
            Command::PauseReset { handler: target } => {
                let outcome = self.find(target.of(&own)).map(|target| {
                    self.pause_reset(target, now);
                });
                self.next_or_over(index, &step.to_string(), step.attempt, outcome)
            }
            Command::Write { place, name, form } => {
                // The values are read before any variable is changed: the
                // handler written may be the one whose step it is.
                let scope = self.scope_in(index);
                let mut given = Vec::new();
                for word in form.words() {
                    let value = match word {
                        Word::Literal(text) => Given::Written(text.clone()),
                        word => {
                            let value = word.get(&values, view, scope);
                            if value.is_absent() {
                                return self.give_up(index, &absent(word));
                            }
                            // A name as the variable read keeps it written.
                            let written = |value: &Value| match value {
                                Value::Name(key) => scope.written(word, key),
                                _ => String::new(),
                            };
                            let values = match value {
                                Value::List(values) => values.into_iter().map(|value| (written(&value), value)).collect(),
                                value => vec![(written(&value), value)],
                            };
                            Given::Values(word.to_string(), values)
                        }
                    };
                    given.push(value);
                }
                let outcome = match place {
                    WritePlace::Local => self.write_local(index, name, form, given),
                    WritePlace::Param(target) => {
                        let target = target.of(&own).to_string();
                        self.write_from_action(Some(&target), name, form, given)
                    }
                    WritePlace::Global => self.write_from_action(None, name, form, given),
                };
                self.next_or_over(index, &step.to_string(), step.attempt, outcome)
            }
            Command::Accept { request: word, .. } | Command::Decline(word) => {
                // The request is the event itself: what answers it was
                // kept beside the record when the event fired.
                let accept = matches!(step.command, Command::Accept { .. });
                // The kinds to grant, read now: written, values and the
                // elements of lists.
                let only = match &step.command {
                    Command::Accept { kinds, .. } if !kinds.is_empty() => {
                        let scope = self.scope_in(index);
                        let mut only: Vec<perms::Kind> = Vec::new();
                        for kind in kinds {
                            let values = match kind {
                                Word::Literal(text) => vec![Value::Enum(
                                    Type::RequestKind,
                                    perms::Kind::parse(text).map_or("", perms::Kind::name),
                                )],
                                word => match word.get(&values, view, scope) {
                                    Value::List(elements) => elements,
                                    Value::Absent => return self.give_up(index, &absent(word)),
                                    value => vec![value],
                                },
                            };
                            let named = values.iter().filter_map(|value| match value {
                                Value::Enum(_, name) => perms::Kind::parse(name),
                                _ => None,
                            });
                            for named in named {
                                if !only.contains(&named) {
                                    only.push(named);
                                }
                            }
                        }
                        Some(only)
                    }
                    _ => None,
                };
                let named = match (word, &firing.event.request) {
                    (Word::Ev(path), Some(request)) if path.is_empty() => {
                        Some((request.kind.clone(), request.who.clone(), request.described.clone()))
                    }
                    _ => None,
                };
                let Some((kind, who, described)) = named else {
                    return self.give_up(index, &absent(word));
                };
                let (verb, done) = match accept {
                    true => ("accept", "accepted"),
                    false => ("decline", "declined"),
                };
                // An accepted teleport offer moves the avatar as a `tp`
                // does.
                let teleports = accept && kind == perms::Kind::Tp.name();
                let shown = format!("{verb} {kind} {who}");
                // As the operator's command of that name, never paying:
                // an action has no `--pay`.
                let request = match accept {
                    true => Request::Accept {
                        kind,
                        who: Some(who),
                        pay: None,
                        only,
                    },
                    false => Request::Decline { kind, who: Some(who) },
                };
                self.fly(index, request, view, |answer| Flight {
                    answer,
                    described: shown,
                    attempt: step.attempt,
                    answered: Some(format!("{described}: {done}")),
                    holds: if teleports { MOVEMENT } else { &[] },
                    unseats: teleports,
                })
            }
            Command::Pay { amount, to, description } => {
                // A written amount was read when the action was set; a
                // value of 0 goes on, and the command refuses it.
                let amount = match amount {
                    Word::Literal(text) => match control::parse_amount(text) {
                        Ok(amount) => amount,
                        Err(_) => return self.give_up(index, &absent(amount)),
                    },
                    word => match word.get(&values, view, self.scope_in(index)) {
                        Value::Amount(amount) => amount,
                        _ => return self.give_up(index, &absent(word)),
                    },
                };
                // An avatar written out goes as it is, a name or a UUID,
                // and a value as its UUID; an object by its UUID always.
                let scope = self.scope_in(index);
                let uuid_of = |word: &Word| match word.get(&values, view, scope) {
                    value @ Value::Record(_) => match value.at(&["uuid".to_string()]) {
                        Value::Uuid(uuid) => Some((uuid, value.show())),
                        _ => None,
                    },
                    _ => None,
                };
                let (payee, shown) = match to {
                    PayWord::Avatar(Word::Literal(avatar)) => (PayTo::Avatar(avatar.clone()), format!("avatar {}", quote(avatar))),
                    // An avatar a variable keeps by name, as one written out.
                    PayWord::Avatar(word) if matches!(word.get(&values, view, scope), Value::Name(_)) => {
                        let Value::Name(key) = word.get(&values, view, scope) else {
                            unreachable!("matched above")
                        };
                        let written = scope.written(word, &key);
                        (PayTo::Avatar(written.clone()), format!("avatar {}", quote(&written)))
                    }
                    PayWord::Object(Word::Literal(object)) => match uuid::Uuid::parse_str(object) {
                        Ok(uuid) => (PayTo::Object(uuid), format!("object {uuid}")),
                        Err(_) => return self.give_up(index, &absent(&Word::Literal(object.clone()))),
                    },
                    PayWord::Avatar(word) => match uuid_of(word) {
                        Some((uuid, shown)) => (PayTo::Avatar(uuid.to_string()), format!("avatar {shown}")),
                        None => return self.give_up(index, &absent(word)),
                    },
                    PayWord::Object(word) => match uuid_of(word) {
                        Some((uuid, shown)) => (PayTo::Object(uuid), format!("object {shown}")),
                        None if word.get(&values, view, self.scope_in(index)).is_absent() => return self.give_up(index, &absent(word)),
                        None => return self.give_up(index, &format!("`{word}` does not say which object it is: it has no UUID")),
                    },
                };
                // The words joined into one line, as `pay -d` joins them.
                let mut parts = Vec::new();
                for word in description.iter().flat_map(|(_, text)| text) {
                    match word.get(&values, view, self.scope_in(index)) {
                        Value::Text(part) => parts.push(part),
                        _ => return self.give_up(index, &absent(word)),
                    }
                }
                let described = match description {
                    Some((option, _)) => format!("pay {amount} {shown} {option} {}", parts.join(" ")),
                    None => format!("pay {amount} {shown}"),
                };
                let description = description.as_ref().map(|_| parts.join(" "));
                let (reply, answer) = mpsc::channel();
                let flight = Flight {
                    answer,
                    described,
                    attempt: step.attempt,
                    answered: None,
                    holds: &[],
                    unseats: false,
                };
                Stepped::Job(
                    Job {
                        handler: own.clone(),
                        request: Request::Pay {
                            amount,
                            payee,
                            description,
                        },
                        reply,
                        standing: self.standing_at(index),
                    },
                    flight,
                )
            }
            Command::DialogAnswer { dialog, .. } | Command::DialogIgnore(dialog) => {
                // The dialog by its number in digits, which names no other.
                let number = match dialog.get(&values, view, self.scope_in(index)) {
                    Value::Record(record) if record.ty == Type::Dialog => match record.at(&["number".to_string()]) {
                        Value::Int(number) => number,
                        _ => return self.give_up(index, &absent(dialog)),
                    },
                    _ => return self.give_up(index, &absent(dialog)),
                };
                let which = number.to_string();
                let (request, described) = match &step.command {
                    Command::DialogAnswer { label, index: place, .. } => {
                        let label = match label {
                            Word::Literal(text) => text.clone(),
                            word => match word.get(&values, view, self.scope_in(index)) {
                                Value::Text(text) => text,
                                _ => return self.give_up(index, &absent(word)),
                            },
                        };
                        let place = match place {
                            None => None,
                            Some(Word::Literal(digits)) => Some(digits.clone()),
                            Some(word) => match word.get(&values, view, self.scope_in(index)) {
                                Value::Int(place) => Some(place.to_string()),
                                _ => return self.give_up(index, &absent(word)),
                            },
                        };
                        let described = match &place {
                            Some(place) => format!("dialog answer {which} {} {place}", quote(&label)),
                            None => format!("dialog answer {which} {}", quote(&label)),
                        };
                        let request = DialogRequest::Answer {
                            which: which.clone(),
                            label,
                            index: place,
                        };
                        (request, described)
                    }
                    _ => (DialogRequest::Ignore(which.clone()), format!("dialog ignore {which}")),
                };
                let (reply, answer) = mpsc::channel();
                let flight = Flight {
                    answer,
                    described,
                    attempt: step.attempt,
                    answered: None,
                    holds: &[],
                    unseats: false,
                };
                Stepped::Job(
                    Job {
                        handler: own.clone(),
                        request: Request::Dialog(request),
                        reply,
                        standing: self.standing_at(index),
                    },
                    flight,
                )
            }
            Command::Tp(words) => {
                // The form, as `enable` read it: the event and the
                // parameters have not changed since.
                let place = match Handlers::tp_place(words, |word| word.ty(self.scope_in(index).event, self.scope_in(index))) {
                    Ok(place) => place,
                    Err(reason) => return self.give_up(index, &reason),
                };
                // A number as the text that reads back as it, and a
                // field of a record by its name.
                let number = |value: Value| match value {
                    Value::Float(number) => Some(number.to_string()),
                    _ => None,
                };
                let field = |value: &Value, name: &str| value.at(&[name.to_string()]);
                let xyz =
                    |value: &Value| -> Option<Vec<String>> { ["x", "y", "z"].iter().map(|name| number(field(value, name))).collect() };
                // The words of a region joined into one name, as the `tp`
                // command joins them; the first absent value, if any.
                let joined = |region: &[Word]| -> Result<String, String> {
                    let mut parts = Vec::new();
                    for word in region {
                        match word.get(&values, view, self.scope_in(index)) {
                            Value::Text(part) => parts.push(part),
                            _ => return Err(absent(word)),
                        }
                    }
                    Ok(parts.join(" "))
                };
                let args = match place {
                    TpPlace::Location(word) => {
                        let value = word.get(&values, view, self.scope_in(index));
                        match (xyz(&value), field(&value, "region")) {
                            (Some(mut args), Value::Text(region)) => {
                                args.push(region);
                                args
                            }
                            _ => return self.give_up(index, &absent(word)),
                        }
                    }
                    TpPlace::Position { at, region } => {
                        let Some(mut args) = xyz(&at.get(&values, view, self.scope_in(index))) else {
                            return self.give_up(index, &absent(at));
                        };
                        let region = match joined(region) {
                            Ok(region) => region,
                            Err(why) => return self.give_up(index, &why),
                        };
                        if !region.trim().is_empty() {
                            args.push(region);
                        }
                        args
                    }
                    TpPlace::Coordinates { x, y, z, region } => {
                        let mut args = Vec::new();
                        for word in [Some(x), Some(y), z].into_iter().flatten() {
                            match word {
                                Word::Literal(text) => args.push(text.clone()),
                                value => match number(value.get(&values, view, self.scope_in(index))) {
                                    Some(text) => args.push(text),
                                    None => return self.give_up(index, &absent(value)),
                                },
                            }
                        }
                        let region = match joined(region) {
                            Ok(region) => region,
                            Err(why) => return self.give_up(index, &why),
                        };
                        if !region.trim().is_empty() {
                            // Without a height, the one the avatar has, as
                            // the command itself would take: a region whose
                            // name reads like a number is never read as the
                            // height. Without a state the command answers
                            // that the avatar is not in a region.
                            let height = view.state().and_then(|state| state.position).map(|position| position[2]);
                            if let (None, Some(height)) = (z, height) {
                                args.push(height.to_string());
                            }
                            args.push(region);
                        }
                        args
                    }
                };
                let described = format!("tp {}", args.join(" "));
                self.fly(index, Request::Tp(args), view, |answer| Flight {
                    answer,
                    described,
                    attempt: step.attempt,
                    answered: None,
                    holds: MOVEMENT,
                    unseats: true,
                })
            }
            Command::Sit(Seat::Ground(_)) => self.fly(index, Request::Sit("ground".to_string()), view, |answer| Flight {
                answer,
                described: "sit ground".to_string(),
                attempt: step.attempt,
                answered: None,
                holds: &[],
                unseats: false,
            }),
            Command::Sit(Seat::Object(object)) => {
                // A UUID written out goes as it is, and a value as its
                // object's UUID.
                let (uuid, shown) = match object {
                    Word::Literal(text) => (text.clone(), text.clone()),
                    word => match word.get(&values, view, self.scope_in(index)) {
                        value @ Value::Record(_) => match value.at(&["uuid".to_string()]) {
                            Value::Uuid(uuid) => (uuid.to_string(), value.show()),
                            _ => {
                                let why = format!("`{word}` does not say which object it is: it has no UUID");
                                return self.give_up(index, &why);
                            }
                        },
                        _ => return self.give_up(index, &absent(word)),
                    },
                };
                self.fly(index, Request::Sit(uuid), view, |answer| Flight {
                    answer,
                    described: format!("sit {shown}"),
                    attempt: step.attempt,
                    answered: None,
                    holds: MOVEMENT,
                    unseats: true,
                })
            }
            Command::Stand => self.fly(index, Request::Stand, view, |answer| Flight {
                answer,
                described: "stand".to_string(),
                attempt: step.attempt,
                answered: None,
                holds: &[],
                unseats: true,
            }),
            Command::Home => self.fly(index, Request::Home, view, |answer| Flight {
                answer,
                described: "home".to_string(),
                attempt: step.attempt,
                answered: None,
                holds: &[],
                unseats: false,
            }),
            // A change of a handler, carried out here as the operator's.
            Command::Handler { handler: target, form, .. } => {
                let request = HandlerRequest::On {
                    name: target.of(&own).to_string(),
                    form: form.clone(),
                };
                let own = own.clone();
                let outcome = self.change_from_action(&own, request, now);
                self.next_or_over(index, &step.one_line(), step.attempt, outcome)
            }
            Command::Block {
                handler: target, words, ..
            } => {
                let request = HandlerRequest::On {
                    name: target.of(&own).to_string(),
                    form: HandlerForm::Action(words.clone()),
                };
                let own = own.clone();
                let outcome = self.change_from_action(&own, request, now);
                self.next_or_over(index, &step.one_line(), step.attempt, outcome)
            }
            // Carried out by the firing itself: no grid, no restriction.
            Command::Sleep(length) => match length {
                Word::Literal(text) => match parse_duration(text) {
                    Ok(length) => Stepped::Sleep(length),
                    Err(_) => self.give_up(index, &absent(length)),
                },
                word => match word.get(&values, view, self.scope_in(index)) {
                    Value::Duration(length) => Stepped::Sleep(length),
                    _ => self.give_up(index, &absent(word)),
                },
            },
            command => {
                let scope = self.scope_in(index);
                let (request, described, holds, unseats) = match Handlers::request(command, &values, view, scope) {
                    Ok(request) => request,
                    Err(why) => return self.give_up(index, &why),
                };
                self.fly(index, request, view, |answer| Flight {
                    answer,
                    described,
                    attempt: step.attempt,
                    answered: None,
                    holds,
                    unseats,
                })
            }
        }
    }

    /// The request of a command of an action that names an avatar, an
    /// object, a group or an inventory item, with the values of a firing
    /// put into it: the command as the log describes it, the families of
    /// events it holds back while it waits for its answer, and whether it
    /// may take the avatar off its seat. Err says why the firing is given
    /// up: a value it needs is absent, or does not say which it is.
    fn request(
        command: &Command,
        values: &Values,
        view: &dyn View,
        scope: Scope,
    ) -> Result<(Request, String, &'static [&'static str], bool), String> {
        // A word written out goes as it is, a value by its UUID, and an
        // avatar a variable keeps by name as its name was written.
        let named = |word: &Word, what: &str| -> Result<(String, String), String> {
            match word {
                Word::Literal(text) => Ok((text.clone(), quote(text))),
                word => match word.get(values, view, scope) {
                    Value::Name(key) => {
                        let written = scope.written(word, &key);
                        let shown = quote(&written);
                        Ok((written, shown))
                    }
                    Value::Uuid(uuid) => Ok((uuid.to_string(), uuid.to_string())),
                    value @ Value::Record(_) => match value.at(&["uuid".to_string()]) {
                        Value::Uuid(uuid) => Ok((uuid.to_string(), value.show())),
                        _ => Err(format!("`{word}` does not say which {what} it is: it has no UUID")),
                    },
                    _ => Err(format!("`{word}` is absent")),
                },
            }
        };
        // The words of a message joined with single spaces.
        let joined = |words: &[Word]| -> Result<String, String> {
            let mut parts = Vec::new();
            for word in words {
                match word.get(values, view, scope) {
                    Value::Text(part) => parts.push(part),
                    _ => return Err(format!("`{word}` is absent")),
                }
            }
            Ok(parts.join(" "))
        };
        let with = |shown: String, text: &str| match text.is_empty() {
            true => shown,
            false => format!("{shown} {text}"),
        };
        Ok(match command {
            Command::Tplm(item) => {
                let (item, shown) = named(item, "item")?;
                (Request::Tplm(item), format!("tplm {shown}"), MOVEMENT, true)
            }
            Command::ToAvatar { name, to, text } => {
                let (to, shown) = named(to, "avatar")?;
                let message = joined(text)?;
                let described = with(format!("{name} {shown}"), &message);
                let request = match *name {
                    "requesttp" => Request::AskTp { to, message },
                    "sendtp" => Request::SendTp { to, message },
                    _ => Request::AddFriend { to, message },
                };
                (request, described, &[], false)
            }
            Command::Touch { object, options } => {
                let (object, shown) = named(object, "object")?;
                // Read when the action was set.
                let aim = Handlers::aim(options)?;
                let options: Vec<String> = options.iter().map(|option| quote(option)).collect();
                let described = with(format!("touch {shown}"), &options.join(" "));
                (Request::Touch(object, aim), described, &[], false)
            }
            Command::GroupInvite { group, avatar } => {
                let (group, group_shown) = named(group, "group")?;
                let (avatar, avatar_shown) = named(avatar, "avatar")?;
                let described = format!("group invite {group_shown} {avatar_shown}");
                (Request::Group(GroupRequest::Invite { group, avatar }), described, &[], false)
            }
            Command::Attach { item, part } => {
                let (item, shown) = named(item, "item")?;
                let words: Vec<String> = part.iter().map(|word| quote(word)).collect();
                let described = with(format!("attach {shown}"), &words.join(" "));
                let part = (!part.is_empty()).then(|| part.join(" "));
                (Request::Attach { item, part }, described, ATTACHMENTS, false)
            }
            Command::Wear(item) => {
                let (item, shown) = named(item, "item")?;
                (Request::Wear(item), format!("wear {shown}"), ATTACHMENTS, false)
            }
            Command::Detach(what) => {
                // One item, or the written words of a body part or a kind
                // of clothing, joined as the `detach` command joins them.
                let (what, shown) = match &what[..] {
                    [item] => named(item, "item")?,
                    words => {
                        let written = words.iter().map(|word| match word {
                            Word::Literal(text) => text.clone(),
                            value => value.to_string(),
                        });
                        let shown: Vec<String> = words.iter().map(Word::to_string).collect();
                        (written.collect::<Vec<_>>().join(" "), shown.join(" "))
                    }
                };
                (Request::Detach(what), format!("detach {shown}"), ATTACHMENTS, false)
            }
            Command::Anim { stop, item } => {
                let (item, shown) = named(item, "item")?;
                let verb = if *stop { "stop" } else { "play" };
                (Request::Anim { stop: *stop, item }, format!("anim {verb} {shown}"), &[], false)
            }
            Command::Sound(item) => {
                let (item, shown) = named(item, "item")?;
                (Request::Sound(item), format!("sound {shown}"), &[], false)
            }
            Command::Ding { file, sinks } => {
                // The file is checked when the ding is carried out.
                let file = joined(std::slice::from_ref(file))?;
                let described = format!("ding {} {}", quote(&file), ding::listed(sinks).replace(", ", " "));
                let request = Request::Ding {
                    file,
                    sinks: sinks.clone(),
                };
                (request, described, &[], false)
            }
            other => unreachable!(
                "`{}` is carried out by itself",
                Step {
                    attempt: false,
                    spawned: false,
                    command: other.clone(),
                    line: 0,
                }
            ),
        })
    }

    /// Hands a command of the firing the handler at `index` is carrying
    /// out to the bot, as the handler's: the firing waits for its answer.
    /// One that may take the avatar off the seat it sits on now is owed
    /// the `sit:stood` that follows.
    fn fly(&mut self, index: At, request: Request, view: &dyn View, flight: impl FnOnce(Receiver<Response>) -> Flight) -> Stepped {
        let (reply, answer) = mpsc::channel();
        let flight = flight(answer);
        if flight.unseats && seated(view) {
            self.stood_owed = true;
        }
        let job = Job {
            handler: self.owner_name(index),
            request,
            reply,
            standing: self.standing_at(index),
        };
        Stepped::Job(job, flight)
    }

    /// `handler NAME pause start` of an action: the values of an event
    /// go in as they are, and a written one is read as the key's type.
    /// A `handler` command of the action of `own`, carried out as the
    /// operator's: what it changed is written to the operator log under
    /// `own`. A handler it deletes is buried when no firing is under way.
    fn change_from_action(&mut self, own: &str, request: HandlerRequest, now: Instant) -> Result<(), String> {
        let answer = self.carry_out(request, now);
        self.keep_count(now);
        let answer = answer?;
        self.log.get_mut().push(format!("handler {own}: {}", answer.replace('\n', "; ")));
        Ok(())
    }

    fn start_from_action(&mut self, target: &str, words: &[Word], values: &[Value], now: Instant) -> Result<(), String> {
        let target = self.find(target)?;
        let types = self.list[target].key_types(self.scope(target))?;
        if types.len() != values.len() {
            return Err(self.key_count(target, &types, values.len()));
        }
        let mut keys = Vec::new();
        for ((word, value), ty) in words.iter().zip(values).zip(&types) {
            let key = match (word, value) {
                (Word::Literal(text), _) => events::read_key(*ty, text)?,
                (_, value) => events::key(value).ok_or_else(|| format!("`{word}` has no value a pause key can hold"))?,
            };
            keys.push(key);
        }
        self.list[target].start_pause(keys, now);
        Ok(())
    }

    /// A write of an action, with the values of its words read: the
    /// parameter `name` of the handler `target`, or the global `name`
    /// where there is none, changed as the operator's form changes it.
    fn write_from_action(&mut self, target: Option<&str>, name: &str, form: &WriteForm, given: Vec<Given>) -> Result<(), String> {
        let (vars, at) = match target {
            Some(target) => {
                let index = self.find(target)?;
                let handler = &mut self.list[index];
                (&mut handler.params, VarPlace::Params(&handler.name))
            }
            None => (&mut self.globals, VarPlace::Globals),
        };
        let ty = vars.get(name).ok_or_else(|| at.none(name))?.ty();
        let change = match form {
            WriteForm::Clear => Change::Clear,
            WriteForm::Set(_) => Change::Set(Handlers::kept(ty, given)?),
            WriteForm::Add(_) => Change::Add(Handlers::kept(ty, given)?),
            WriteForm::Remove(_) => Change::Remove(Handlers::kept(ty, given)?),
        };
        vars.write(at, name, change)?;
        self.changed = true;
        Ok(())
    }

    /// A write of a local in scope where the firing or the run at `index`
    /// is: one of its frames, or the startup script's.
    fn write_local(&mut self, index: At, name: &str, form: &WriteForm, given: Vec<Given>) -> Result<(), String> {
        let in_frames = self
            .firing_at_mut(index)
            .is_some_and(|firing| firing.cursor.locals_with(name).is_some());
        let script = self.reads_script(index);
        let vars = match (in_frames, script) {
            (true, _) => match self.firing_at_mut(index).and_then(|firing| firing.cursor.locals_with(name)) {
                Some(vars) => vars,
                None => return Err(VarPlace::Local.none(name)),
            },
            (false, true) => &mut self.script_locals,
            (false, false) => return Err(VarPlace::Local.none(name)),
        };
        let ty = vars.get(name).ok_or_else(|| VarPlace::Local.none(name))?.ty();
        let change = match form {
            WriteForm::Clear => Change::Clear,
            WriteForm::Set(_) => Change::Set(Handlers::kept(ty, given)?),
            WriteForm::Add(_) => Change::Add(Handlers::kept(ty, given)?),
            WriteForm::Remove(_) => Change::Remove(Handlers::kept(ty, given)?),
        };
        vars.write(VarPlace::Local, name, change).map(|_| ())
    }

    /// What a write keeps in a variable of the type `ty`: for a list or a
    /// set each value, those of a list among them; for a `string` the
    /// words and texts joined with single spaces; for any other variable
    /// the written words read together, or the one value.
    fn kept(ty: Type, given: Vec<Given>) -> Result<Vec<Kept>, String> {
        if let Some(element) = ty.element() {
            let mut kept = Vec::new();
            for given in given {
                match given {
                    Given::Written(text) => kept.push(Kept::read(element, &text)?),
                    Given::Values(word, values) => {
                        for (written, value) in values {
                            kept.push(Handlers::keep(&word, value, written)?);
                        }
                    }
                }
            }
            return Ok(kept);
        }
        if ty == Type::String {
            let mut parts = Vec::new();
            for given in given {
                match given {
                    Given::Written(text) => parts.push(text),
                    Given::Values(word, values) => match <[(String, Value); 1]>::try_from(values) {
                        Ok([(_, Value::Text(text))]) => parts.push(text),
                        _ => return Err(format!("`{word}` is no text")),
                    },
                }
            }
            return Ok(vec![Kept::read(ty, &parts.join(" "))?]);
        }
        let written: Option<Vec<String>> = given
            .iter()
            .map(|given| match given {
                Given::Written(text) => Some(text.clone()),
                Given::Values(..) => None,
            })
            .collect();
        if let Some(words) = written {
            return Ok(vec![Kept::read(ty, &words.join(" "))?]);
        }
        match <[Given; 1]>::try_from(given) {
            Ok([Given::Values(word, values)]) => match <[(String, Value); 1]>::try_from(values) {
                Ok([(written, value)]) => Ok(vec![Handlers::keep(&word, value, written)?]),
                Err(_) => Err(format!("`{word}` is a list, and {} takes one value", a_type(ty))),
            },
            _ => Err(format!("{} takes one value", a_type(ty))),
        }
    }

    /// One value a write keeps, `word` as it was written: an avatar, an
    /// object, a group and an experience by its UUID, as one written as
    /// that UUID is; any other value as it is, a name with how it was
    /// written.
    fn keep(word: &str, value: Value, written: String) -> Result<Kept, String> {
        match &value {
            Value::Record(record) if matches!(record.ty, Type::Avatar | Type::Object | Type::Group | Type::Experience) => {
                match events::key(&value) {
                    Some(Key::Uuid(uuid)) => Kept::read(record.ty, &uuid.to_string()),
                    _ => Err(format!(
                        "`{word}` does not say which {} it is: it has no UUID, and a variable keeps one by its UUID",
                        record.ty
                    )),
                }
            }
            _ => Ok(Kept { value, written }),
        }
    }

    /// The `at`-th command of the firing was answered. A refusal ends the
    /// action unless the command is marked with `try`; a handler that was
    /// disabled meanwhile ends its firing after this command. Whether the
    /// firing goes on.
    fn settle(&mut self, index: At, described: &str, attempt: bool, outcome: Result<(), String>) -> bool {
        let active = self.active_at(index);
        let name = self.owner_name(index);
        let operators = self.operators(index);
        let text = self.answered.take();
        self.carried(index, text);
        let Some(firing) = self.firing_at_mut(index) else {
            return false;
        };
        // What ends the operator's run is its answer: the error names the
        // sub and the line, or the line of the block.
        let mut error = None;
        if let Err(reason) = &outcome {
            let line = match firing.cursor.in_sub() {
                Some((sub, line)) => format!("{sub}: line {line}: {described} refused: {reason}"),
                None if operators => {
                    let line = firing.cursor.step().map_or(0, |step| step.line);
                    let rounds = firing.cursor.rounds().map(|rounds| format!(" ({rounds})")).unwrap_or_default();
                    format!("line {line} of the block{rounds}: {described} refused: {reason}")
                }
                None => format!("{described} refused: {reason}"),
            };
            match operators {
                true => error = Some(line),
                false => self.log.get_mut().push(format!("handler {name}: {line}")),
            }
        }
        // A refusal ends the sub it is in and refuses its call, which may
        // be tried; out of every call that is not, it ends the firing.
        if outcome.is_err() && !attempt {
            loop {
                match self.firing_at_mut(index).and_then(|firing| firing.cursor.unwind()) {
                    Some((_, true)) => break,
                    Some((_, false)) => continue,
                    None => {
                        let reason = error.unwrap_or_else(|| format!("{described} refused"));
                        self.end_at(index, Err(reason));
                        return false;
                    }
                }
            }
        }
        if !active && self.firing_at(index).is_some_and(|firing| firing.cursor.more()) {
            self.end_at(index, Ok(()));
            return false;
        }
        true
    }

    /// The `if` block the firing at `index` is at: the conditions not yet
    /// read, in order, until one holds, whose branch it goes into; `else`
    /// where none holds. A condition that does not hold or is not decided
    /// passes on; one that needs a lookup has it made first, and one whose
    /// `must()` cannot give its value gives the firing up.
    fn step_if(
        &mut self,
        index: At,
        branches: &[(Expr, Arc<[Step]>)],
        otherwise: Option<&Arc<[Step]>>,
        values: &Values,
        view: &dyn View,
    ) -> Stepped {
        let Some(firing) = self.firing_at(index) else {
            return Stepped::Over;
        };
        let scope = self.scope_in(index);
        let mut tried = firing.cursor.tried;
        let mut chosen = otherwise;
        let mut stopped = None;
        for (expr, steps) in branches.iter().skip(tried) {
            let reading = match self.check_expr(scope, expr) {
                Ok(reading) => reading,
                Err(reason) => {
                    stopped = Some(Err(format!("the condition `{expr}`: {reason}")));
                    break;
                }
            };
            match self.entry_holds(scope, &reading, true, values, view) {
                Got::Is(Some(true)) => {
                    chosen = Some(steps);
                    break;
                }
                Got::Is(_) => tried += 1,
                Got::Needs(need) => {
                    stopped = Some(Ok(need));
                    break;
                }
                Got::Must(word) => {
                    stopped = Some(Err(format!("`{word}` is absent")));
                    break;
                }
            }
        }
        let chosen = chosen.cloned();
        let Some(firing) = self.firing_at_mut(index) else {
            return Stepped::Over;
        };
        firing.cursor.tried = tried;
        match (stopped, chosen) {
            (Some(Ok(need)), _) => Stepped::Needs(need),
            (Some(Err(why)), _) => self.give_up(index, &why),
            (None, Some(steps)) if !steps.is_empty() => {
                firing.cursor.enter(steps);
                Stepped::Entered
            }
            (None, _) => Stepped::Next,
        }
    }

    /// A call the firing or the run at `index` is at: the sub as it is
    /// now, its arguments read as the command's values are, and its first
    /// step next; spawned, a run of its own, which goes on by itself while
    /// the firing goes on with its next step. A sub that is gone, or an
    /// argument its type does not read, refuses the call.
    fn step_call(&mut self, index: At, step: &Step, name: &str, args: &[Word], values: &Values, view: &dyn View) -> Stepped {
        let described = step.one_line();
        let sub = match self.sub(name) {
            Ok(sub) => sub.clone(),
            Err(reason) => return self.next_or_over(index, &described, step.attempt, Err(reason)),
        };
        if sub.params.len() != args.len() {
            let reason = format!("`{name}` takes {}", counted(sub.params.len(), "argument", "arguments"));
            return self.next_or_over(index, &described, step.attempt, Err(reason));
        }
        let scope = self.scope_in(index);
        let mut vars = sub.vars.clone();
        for ((param, ty), arg) in sub.params.iter().zip(args) {
            let read = match arg {
                Word::Literal(text) => {
                    Kept::read(*ty, text).and_then(|kept| vars.write(VarPlace::Sub(&sub.name), param, Change::Set(vec![kept])).map(|_| ()))
                }
                // A list or a set is handed a copy of the elements, each
                // once for a set; a list the bot keeps is read as a `for`
                // block reads it.
                word if ty.element().is_some() => {
                    let elements = match word.kept_itself() {
                        Some(side) => match Handlers::kept_list(&side, values, view, scope) {
                            Ok(list) => list.elements(view).unwrap_or_default(),
                            Err(Got::Needs(need)) => return Stepped::Needs(need),
                            Err(Got::Must(word)) => return self.give_up(index, &format!("`{word}` is absent")),
                            Err(Got::Is(_)) => Vec::new(),
                        },
                        None => match word.get(values, view, scope) {
                            Value::List(elements) => elements,
                            Value::Absent => return self.give_up(index, &format!("`{word}` is absent")),
                            value => vec![value],
                        },
                    };
                    let mut kept: Vec<(Value, String)> = Vec::new();
                    for element in elements {
                        if matches!(ty, Type::Set(_)) && kept.iter().any(|(held, _)| *held == element) {
                            continue;
                        }
                        let written = match &element {
                            Value::Name(key) => scope.written(word, key),
                            _ => String::new(),
                        };
                        kept.push((element, written));
                    }
                    vars.put_elements(param, kept);
                    Ok(())
                }
                word => match word.get(values, view, scope) {
                    Value::Absent => return self.give_up(index, &format!("`{word}` is absent")),
                    value => {
                        vars.put(param, value);
                        Ok(())
                    }
                },
            };
            if let Err(reason) = read {
                let reason = format!("the parameter `{param}` of `{name}`: {reason}");
                return self.next_or_over(index, &described, step.attempt, Err(reason));
            }
        }
        if step.spawned {
            let Some(current) = self.firing_at(index) else {
                return Stepped::Over;
            };
            let mut cursor = Cursor::new(Arc::from(Vec::new()));
            cursor.frames.clear();
            cursor.call(&sub, vars);
            // What the sub reads it was handed as its arguments; the event
            // names it in the log.
            let event = Fired {
                name: current.event.name,
                values: current.event.values.clone(),
                request: None,
                dialog: None,
            };
            self.ran += 1;
            let run = Run {
                id: self.ran,
                owner: Owner::Spawned(self.owner_name(index)),
                firing: Firing {
                    event,
                    keys: Vec::new(),
                    task: Some(Task::new(firing(self.mailbox.cx()))),
                    flight: None,
                    sleeping: false,
                    cursor,
                },
            };
            self.runs.push(run);
            return Stepped::Next;
        }
        match self.firing_at_mut(index) {
            Some(firing) => {
                firing.cursor.call(&sub, vars);
                Stepped::Entered
            }
            None => Stepped::Over,
        }
    }

    /// The `for` block the firing or the run at `index` is at: the elements
    /// read once, the body gone into with the first, or for none the next
    /// command. A list the bot keeps is read as on the right of `in`: one
    /// not ready is waited for, as it is, or with `must()` the end of the
    /// firing where it does not come.
    fn step_for(&mut self, index: At, var: &str, over: &Over, body: &Arc<[Step]>, values: &Values, view: &dyn View) -> Stepped {
        let scope = self.scope_in(index);
        let (ty, elements) = match over {
            Over::Kept(side) => {
                let ty = side.list.element().unwrap_or(Type::Any);
                match Handlers::kept_list(side, values, view, scope) {
                    Ok(list) => (ty, list.elements(view).unwrap_or_default()),
                    Err(Got::Needs(need)) => return Stepped::Needs(need),
                    Err(Got::Must(word)) => return self.give_up(index, &format!("`{word}` is absent")),
                    Err(Got::Is(_)) => (ty, Vec::new()),
                }
            }
            Over::Value(word) => {
                let ty = match Handlers::check_over(over, scope) {
                    Ok(ty) => ty,
                    Err(reason) => return self.give_up(index, &reason),
                };
                match word.get(values, view, scope) {
                    Value::List(elements) => (ty, elements),
                    Value::Absent => return self.give_up(index, &format!("`{word}` is absent")),
                    value => (ty, vec![value]),
                }
            }
        };
        // An avatar a variable keeps by name keeps how it was written.
        let elements: Vec<(Value, String)> = elements
            .into_iter()
            .map(|element| {
                let written = match (&element, over) {
                    (Value::Name(key), Over::Value(word)) => scope.written(word, key),
                    _ => String::new(),
                };
                (element, written)
            })
            .collect();
        if !elements.is_empty() {
            self.went(index);
        }
        let Some(firing) = self.firing_at_mut(index) else {
            return Stepped::Over;
        };
        match !body.is_empty() && firing.cursor.enter_each(body.clone(), var, ty, elements) {
            true => Stepped::Entered,
            false => Stepped::Next,
        }
    }

    /// The operator's `for` block at `at` went through an element.
    fn went(&mut self, at: At) {
        if let At::Run(id) = at {
            if let Some(Run {
                owner: Owner::Operator {
                    block: Some(Block::For { went }),
                    ..
                },
                ..
            }) = self.runs.iter_mut().find(|run| run.id == id)
            {
                *went = true;
            }
        }
    }

    /// `settle` for a command carried out here.
    fn next_or_over(&mut self, index: At, described: &str, attempt: bool, outcome: Result<(), String>) -> Stepped {
        match self.settle(index, described, attempt, outcome) {
            true => Stepped::Next,
            false => Stepped::Over,
        }
    }

    /// Gives up the firing the handler at `index` is carrying out: a
    /// value it needs is absent.
    fn give_up(&mut self, index: At, why: &str) -> Stepped {
        let name = self.owner_name(index);
        if let Some(firing) = self.firing_at(index) {
            if !self.operators(index) {
                let line = format!("handler {name}: gave up on {}: {why}", firing.event.name);
                self.log.get_mut().push(line);
            }
            self.end_at(index, Err(why.to_string()));
        }
        Stepped::Over
    }
}

/// The `autoreply` command: a short form for `handler` commands on the
/// handler `autoreply`, with its own checks and answers.
impl Handlers {
    /// A `handler` command on the handler `autoreply`.
    fn autoreply_handler(&mut self, form: HandlerForm, now: Instant) -> Result<String, String> {
        let name = AUTOREPLY.to_string();
        self.command(HandlerRequest::On { name, form }, now)
    }

    /// Makes the handler `autoreply` as the `autoreply` command means it,
    /// disabled, when there is none. One that exists stays as it is.
    fn autoreply_set_up(&mut self, now: Instant) -> Result<(), String> {
        if self.exists(AUTOREPLY) {
            return Ok(());
        }
        let words = |words: &[&str]| words.iter().map(|word| word.to_string()).collect::<Vec<String>>();
        let forms = [
            HandlerForm::Event("im:avatar".to_string()),
            HandlerForm::Param {
                param: "message".to_string(),
                form: VarForm::Type("string".to_string()),
            },
            HandlerForm::FilterAdd {
                left: "$ev.offline".to_string(),
                op: FilterOp::Eq,
                right: "false".to_string(),
            },
            HandlerForm::PausePeriod(format_duration(autoreply::DEFAULT_PAUSE)),
            HandlerForm::PauseKey(words(&["$ev.sender"])),
            HandlerForm::PauseOn {
                event: "sent:im".to_string(),
                keys: words(&["$ev.to"]),
            },
            HandlerForm::Action(words(&["im", "$ev.sender", "$params.message"])),
        ];
        for form in forms {
            self.autoreply_handler(form, now)?;
        }
        Ok(())
    }

    /// Carries out an `autoreply` command; returns its answer.
    pub fn autoreply(&mut self, request: AutoreplyRequest, now: Instant) -> Result<String, String> {
        // A form that is refused for what it says changes nothing.
        match &request {
            AutoreplyRequest::Status => return Ok(self.autoreply_status(now)),
            AutoreplyRequest::Message(text) => autoreply::check_message(text)?,
            AutoreplyRequest::Pause(text) => {
                parse_duration(text)?;
            }
            _ => {}
        }
        self.autoreply_set_up(now)?;
        let was_on = self.state(AUTOREPLY, now).is_some_and(|state| state.enabled);
        match request {
            AutoreplyRequest::Status => Ok(self.autoreply_status(now)),
            AutoreplyRequest::Message(text) => {
                let (param, form) = ("message".to_string(), VarForm::Set(vec![text.clone()]));
                self.autoreply_handler(HandlerForm::Param { param, form }, now)?;
                self.autoreply_handler(HandlerForm::Enable, now)?;
                Ok(format!("autoreply: on, message: {text}"))
            }
            AutoreplyRequest::Pause(text) => {
                let pause = parse_duration(&text)?;
                self.autoreply_handler(HandlerForm::PausePeriod(text), now)?;
                Ok(format!("autoreply pause: {}", format_duration(pause)))
            }
            AutoreplyRequest::Refresh => {
                let paused = self.state(AUTOREPLY, now).map_or(0, |state| state.paused);
                self.autoreply_handler(HandlerForm::PauseReset, now)?;
                Ok(match paused {
                    1 => "autoreply: forgot the pause of 1 avatar".to_string(),
                    count => format!("autoreply: forgot the pauses of {count} avatars"),
                })
            }
            AutoreplyRequest::On => {
                if self.param(AUTOREPLY, "message") == Some(None) {
                    return Err("there is no autoreply text; `autoreply message TEXT` sets one and switches autoreply on".to_string());
                }
                self.autoreply_handler(HandlerForm::Enable, now)?;
                Ok(match was_on {
                    true => "autoreply: already on; nothing changed".to_string(),
                    false => "autoreply: on".to_string(),
                })
            }
            AutoreplyRequest::Off => {
                self.autoreply_handler(HandlerForm::Disable, now)?;
                Ok(match was_on {
                    true => "autoreply: off".to_string(),
                    false => "autoreply: already off; nothing changed".to_string(),
                })
            }
        }
    }

    /// What `autoreply status` answers: the handler `autoreply` as the
    /// autoreply setting. Without the handler autoreply is off, with no
    /// text and a pause of one hour.
    fn autoreply_status(&self, now: Instant) -> String {
        let Some(state) = self.state(AUTOREPLY, now) else {
            let pause = format_duration(autoreply::DEFAULT_PAUSE);
            return format!("autoreply: off\nmessage: (none)\npause: {pause}\navatars in their pause: 0");
        };
        let on = match (state.enabled, &state.limited) {
            (true, _) => "on".to_string(),
            (false, Some(limit)) => {
                format!("off, switched off by its rate limit of {limit}; `autoreply on` switches it on again")
            }
            (false, None) => "off".to_string(),
        };
        let text = match self.param(AUTOREPLY, "message") {
            Some(Some(value)) => value.show(),
            _ => "(none)".to_string(),
        };
        format!(
            "autoreply: {on}\nmessage: {text}\npause: {}\navatars in their pause: {}",
            format_duration(state.pause),
            state.paused
        )
    }
}

/// The scripted handlers as the bot has them: one handler, which wants
/// what any of the operator's handlers that act is made for, and answers
/// the `handler`, `autoreply`, `global` and `perms` commands but `perms
/// waiting`.
impl russel_core::handler::Handler for Handlers {
    fn name(&self) -> &'static str {
        "scripted"
    }

    fn wants(&self, event: &str) -> bool {
        (0..self.list.len()).any(|index| self.active(index) && events::covers(self.list[index].event.name, event))
    }

    fn fire(&mut self, event: &Event, view: &dyn View, now: Instant) {
        Handlers::fire(self, event, view, now);
    }

    fn next(&mut self, view: &dyn View, now: Instant) -> Option<Act> {
        Handlers::act(self, view, now)
    }

    fn deadline(&self) -> Option<Instant> {
        Handlers::deadline(self)
    }

    fn command(&mut self, request: &Request, _origin: Origin, _view: &dyn View, now: Instant) -> Option<Result<String, String>> {
        let answer = match request {
            Request::Handler(request) => Some(Handlers::command(self, request.clone(), now)),
            Request::Autoreply(request) => Some(self.autoreply(request.clone(), now)),
            Request::Global(request) => Some(self.global_command(request.clone())),
            Request::Sub(request) => Some(self.sub_command(request.clone())),
            Request::Perms(request) => self.perms(request),
            Request::Local { name, form } => Some(self.script_local(name, form.clone())),
            _ => None,
        };
        if answer.as_ref().is_some_and(Result::is_ok) && changes_scripts(request) {
            self.changed = true;
        }
        answer
    }

    fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    fn in_script(&mut self, on: bool) {
        self.in_script = on;
    }

    fn script_ended(&mut self) {
        self.script_locals = Vars::default();
    }

    fn command_later(
        &mut self,
        request: &Request,
        standing: Standing,
        reply: mpsc::Sender<Response>,
        view: &dyn View,
        _now: Instant,
    ) -> Option<mpsc::Sender<Response>> {
        let block = match request {
            Request::If(_) => Some(Block::If),
            Request::For(_) => Some(Block::For { went: false }),
            _ => None,
        };
        let step = match request {
            // A word that is no command and no sub's name is the bot's to
            // answer, as an unknown command.
            Request::Call { name, explicit: false, .. } if self.sub(name).is_err() => return Some(reply),
            Request::Call { .. } | Request::If(_) | Request::For(_) => self.operator_step(request),
            _ => return Some(reply),
        };
        match step {
            Ok(step) => self.start_run(step, standing, reply, block, view),
            Err(reason) => {
                let _ = reply.send(Response::Error(reason));
            }
        }
        None
    }

    fn take_log(&mut self) -> Vec<String> {
        Handlers::take_log(self)
    }
}

/// Whether a command the handlers take changes what `global`, `sub` and
/// `handler NAME show` give, running pauses aside.
fn changes_scripts(request: &Request) -> bool {
    match request {
        Request::Handler(HandlerRequest::On {
            form: HandlerForm::PauseStart(_) | HandlerForm::PauseReset,
            ..
        }) => false,
        Request::Handler(request) => request.changes(),
        Request::Autoreply(request) => !matches!(request, AutoreplyRequest::Status | AutoreplyRequest::Refresh),
        Request::Global(request) => request.changes(),
        Request::Sub(request) => request.changes(),
        Request::Perms(request) => matches!(
            request,
            russel_core::control::PermsRequest::Autoaccept { .. } | russel_core::control::PermsRequest::Revoke { .. }
        ),
        _ => false,
    }
}

/// Who a line of the operator log is written for: the handler `name`, or
/// the operator where no handler carries it out.
fn whose(name: &str) -> String {
    match name {
        "" => "control".to_string(),
        name => format!("handler {name}"),
    }
}

/// The operator's calls of subs and if blocks, carried out as runs of
/// their own.
impl Handlers {
    /// The one step the operator's `call` or if block is, read and
    /// checked: it reads no event and no parameters, and its commands and
    /// conditions fit their types as they would in a sub.
    fn operator_step(&self, request: &Request) -> Result<Step, String> {
        let known: Vec<String> = self.subs.iter().map(|sub| sub.name.clone()).collect();
        let body = Body { own: "", subs: &known };
        let step = match request {
            Request::Call { name, args, .. } => {
                let mut words = vec!["call".to_string(), name.clone()];
                words.extend(args.iter().cloned());
                Handlers::read_step_at(body, &words, 1)?
            }
            Request::If(text) => {
                let lines = Handlers::read_action_in(body, &[format!("if {text}\nend if")])
                    .map_err(|reason| reason.replacen(" of the action: ", " of the block: ", 1))?;
                let [step] = <[Step; 1]>::try_from(lines).map_err(|_| "an if block is one command".to_string())?;
                step
            }
            Request::For(text) => {
                let lines = Handlers::read_action_in(body, &[format!("for {text}\nend for")])
                    .map_err(|reason| reason.replacen(" of the action: ", " of the block: ", 1))?;
                let [step] = <[Step; 1]>::try_from(lines).map_err(|_| "a for block is one command".to_string())?;
                step
            }
            _ => unreachable!("only a call, an if block and a for block are carried out later"),
        };
        let homes = [Home::Params, Home::Parent];
        for inner in step.deep() {
            let words = inner.command.words().into_iter().find_map(|word| word.outside_of(&homes));
            if let Some(read) = words.or_else(|| inner.tests().into_iter().find_map(|test| test.outside_of(&homes))) {
                let what = match request {
                    Request::If(_) => "an if block outside a body",
                    Request::For(_) => "a for block outside a body",
                    _ => "a call outside a body",
                };
                return Err(format!(
                    "`{read}` stands outside every handler here: {what} has no event and no parameters; `$globals`, \
                     `$me`, the lists the bot keeps and lookups of the grid may stand there"
                ));
            }
        }
        let scope = Scope {
            handler: "",
            event: &events::NO_EVENT,
            params: &self.no_params,
            parent: None,
            globals: &self.globals,
            log: &self.log,
            sub: None,
            locals: Locals::Refused,
        };
        // A command of the startup script reads its locals.
        let script = LocalScope::of_script(&self.script_locals);
        let scope = match self.in_script {
            true => Scope {
                locals: Locals::Checked(&script),
                ..scope
            },
            false => scope,
        };
        let fail = |step: &Step, reason: String| match step.line {
            0 | 1 => format!("`{}`: {reason}", step.head()),
            line => format!("line {line} of the block: `{}`: {reason}", step.head()),
        };
        self.check_steps(std::slice::from_ref(&step), scope, &fail)?;
        Ok(step)
    }

    /// `local NAME FORM` of the startup script, outside every block: a
    /// local of the script, which its later lines read until it ends.
    /// From anywhere else it is refused.
    fn script_local(&mut self, name: &str, form: VarForm) -> Result<String, String> {
        if !self.in_script {
            return Err(body::LOCAL_OUTSIDE.to_string());
        }
        if let VarForm::Type(_) = form {
            if self.script_locals.get(name).is_some() {
                return Err(format!(
                    "a local `{name}` of the startup script is declared already: one name is declared once"
                ));
            }
        }
        self.script_locals.command(VarPlace::Local, name, form, &|_| None)
    }

    /// Starts the operator's run of `step`, which answers on `reply` when
    /// it ends; `block` for an if block.
    fn start_run(&mut self, step: Step, standing: Standing, reply: mpsc::Sender<Response>, block: Option<Block>, view: &dyn View) {
        self.ran += 1;
        let run = Run {
            id: self.ran,
            owner: Owner::Operator {
                standing,
                reply,
                answers: Vec::new(),
                carried: 0,
                block,
                script: self.in_script,
            },
            firing: Firing {
                event: Fired {
                    name: "control",
                    values: Handlers::values(Record::none(), Outcomes::default(), view),
                    request: None,
                    dialog: None,
                },
                keys: Vec::new(),
                task: Some(Task::new(firing(self.mailbox.cx()))),
                flight: None,
                sleeping: false,
                cursor: Cursor::new(vec![step].into()),
            },
        };
        self.runs.push(run);
    }
}

#[cfg(test)]
mod tests;
