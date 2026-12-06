//! The lists the operator makes for the filters to test against with
//! `in` and `not in`: named, with a type, in the order they were made.
//! The `list` command is carried out here. A value is read as the list's
//! type when it is added, as the right side of `==` reads a word, and an
//! avatar added by name is kept as that name. Nothing is saved.

use super::counted;
use russel_core::control::{ListForm, ListRequest};
use russel_core::events::{self, Type, Value};

/// The longest name of a list.
const MAX_NAME: usize = 32;

/// The types a list may have: those with a written form.
const TYPES: [Type; 16] = [
    Type::String,
    Type::Int,
    Type::Bool,
    Type::Uuid,
    Type::Duration,
    Type::Amount,
    Type::EntityKind,
    Type::SentBy,
    Type::RequestKind,
    Type::ItemType,
    Type::TransactionKind,
    Type::Avatar,
    Type::Object,
    Type::Group,
    Type::Experience,
    Type::Any,
];

/// A list of the operator's.
pub(super) struct List {
    name: String,
    /// `any` until `list NAME type` sets one.
    ty: Type,
    /// The values, in the order they were added, none twice.
    values: Vec<Value>,
}

impl List {
    pub(super) fn ty(&self) -> Type {
        self.ty
    }

    pub(super) fn values(&self) -> &[Value] {
        &self.values
    }

    /// The line of `list`: the name, the type and how many values.
    fn line(&self) -> String {
        format!("{}\t{}\t{}", self.name, self.ty, self.values.len())
    }

    fn holds(&self) -> String {
        match self.values.len() {
            0 => "it holds nothing".to_string(),
            count => format!("it holds {}", counted(count, "value", "values")),
        }
    }

    /// Reads the words of `add` and `remove` as the list's type: all of
    /// them, or the error of the first that does not read.
    fn read(&self, words: &[String]) -> Result<Vec<Value>, String> {
        words.iter().map(|word| events::read(self.ty, word)).collect()
    }
}

/// Whether `name` can be a list's name: 1 to 32 letters, digits, `_` and
/// `-`. A name with `$` is the bot's.
pub(super) fn is_name(name: &str) -> bool {
    (1..=MAX_NAME).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn check_name(name: &str) -> Result<(), String> {
    match is_name(name) {
        true => Ok(()),
        false => Err(format!(
            "`{name}` cannot be a list's name: a name is 1 to {MAX_NAME} letters, digits, `_` and `-`"
        )),
    }
}

/// The type of this name, if a list may have it.
fn type_named(word: &str) -> Result<Type, String> {
    TYPES.into_iter().find(|ty| ty.name() == word).ok_or_else(|| {
        let names: Vec<String> = TYPES.iter().map(|ty| format!("`{ty}`")).collect();
        format!("`{word}` is no type of a list; the types are {}", names.join(", "))
    })
}

/// The lists, in the order they were made.
#[derive(Default)]
pub(super) struct Lists {
    lists: Vec<List>,
}

impl Lists {
    pub(super) fn get(&self, name: &str) -> Option<&List> {
        self.lists.iter().find(|list| list.name == name)
    }

    /// The error for a name that names no list.
    pub(super) fn none(name: &str) -> String {
        format!("there is no list `{name}`; `list {name} type TYPE` makes one")
    }

    fn find(&self, name: &str) -> Result<usize, String> {
        let found = self.lists.iter().position(|list| list.name == name);
        found.ok_or_else(|| Lists::none(name))
    }

    /// The list `name`, made when there is none; whether it was made.
    fn find_or_make(&mut self, name: &str) -> (usize, bool) {
        if let Some(index) = self.lists.iter().position(|list| list.name == name) {
            return (index, false);
        }
        self.lists.push(List {
            name: name.to_string(),
            ty: Type::Any,
            values: Vec::new(),
        });
        (self.lists.len() - 1, true)
    }

    /// Carries out a `list` command; returns its answer. `user` names an
    /// enabled handler that has a test on the list of a name, if there
    /// is one: its list is neither deleted nor given another type.
    pub(super) fn command(&mut self, request: ListRequest, user: &dyn Fn(&str) -> Option<String>) -> Result<String, String> {
        let (name, form) = match request {
            ListRequest::All => return Ok(self.all()),
            ListRequest::On { name, form } => (name, form),
        };
        check_name(&name)?;
        let in_use = |what: &str| match user(&name) {
            Some(handler) => Err(format!(
                "the enabled handler `{handler}` has a test on the list `{name}`, and {what} only while no enabled handler has: \
                 `handler {handler} disable` first"
            )),
            None => Ok(()),
        };
        match form {
            ListForm::Type(word) => {
                let ty = type_named(&word)?;
                let known = self.get(&name).map(|list| (list.ty, list.values.len()));
                match known {
                    Some((had, _)) if had == ty => return Ok(format!("list {name}: type {ty} already; nothing changed")),
                    Some((had, count)) if count > 0 => {
                        return Err(format!(
                            "the list `{name}` holds {} of the type `{had}`, and its type changes only while it is empty: \
                             `list {name} clear` first",
                            counted(count, "value", "values")
                        ))
                    }
                    Some(_) => in_use("its type changes")?,
                    None => {}
                }
                let (index, made) = self.find_or_make(&name);
                self.lists[index].ty = ty;
                Ok(match made {
                    true => format!("list {name}: made, of the type {ty}"),
                    false => format!("list {name}: type {ty}"),
                })
            }
            ListForm::Add(words) => {
                // Every value is read before any is added, and before the
                // list is made.
                let ty = self.get(&name).map_or(Type::Any, List::ty);
                let values = words
                    .iter()
                    .map(|word| events::read(ty, word))
                    .collect::<Result<Vec<Value>, String>>()?;
                let (index, made) = self.find_or_make(&name);
                let list = &mut self.lists[index];
                let mut added = 0;
                for value in values {
                    if !list.values.contains(&value) {
                        list.values.push(value);
                        added += 1;
                    }
                }
                let added = match added {
                    0 => "nothing added".to_string(),
                    count => format!("added {}", counted(count, "value", "values")),
                };
                let made = if made { "made, " } else { "" };
                Ok(format!("list {name}: {made}{added}; {}", list.holds()))
            }
            ListForm::Remove(words) => {
                let index = self.find(&name)?;
                let list = &mut self.lists[index];
                let values = list.read(&words)?;
                let before = list.values.len();
                // The elements written the same: a name removes the
                // element of that name, never the one of its UUID.
                list.values.retain(|held| !values.contains(held));
                let removed = match before - list.values.len() {
                    0 => "nothing removed".to_string(),
                    count => format!("removed {}", counted(count, "value", "values")),
                };
                Ok(format!("list {name}: {removed}; {}", list.holds()))
            }
            ListForm::Clear => {
                let index = self.find(&name)?;
                let list = &mut self.lists[index];
                let removed = std::mem::take(&mut list.values).len();
                Ok(format!(
                    "list {name}: cleared of {}; its type is still {}",
                    counted(removed, "value", "values"),
                    list.ty
                ))
            }
            ListForm::Show => {
                let list = &self.lists[self.find(&name)?];
                let mut lines = vec![list.line()];
                lines.extend(list.values.iter().map(Value::show));
                Ok(lines.join("\n"))
            }
            ListForm::Delete => {
                let index = self.find(&name)?;
                in_use("it is deleted")?;
                self.lists.remove(index);
                Ok(format!("list {name}: deleted"))
            }
        }
    }

    /// `list`: a line for each list.
    fn all(&self) -> String {
        if self.lists.is_empty() {
            return "there are no lists".to_string();
        }
        self.lists.iter().map(List::line).collect::<Vec<_>>().join("\n")
    }
}
