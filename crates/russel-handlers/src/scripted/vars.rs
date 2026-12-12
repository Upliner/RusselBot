//! The variables: a handler's parameters and the global variables, which
//! are one thing kept in two places. A variable has a name, a type and a
//! value; one of the type `list<T>` or `set<T>` holds values of T. The
//! forms of `handler NAME param PARAM` and of `global NAME` are carried
//! out here by one function, which is told how the place is said and who
//! reads a variable, and knows nothing else of where it is. A value is
//! read as the variable's type when it is set or added, as the right side
//! of `==` reads a word, and an avatar given by name is kept as that name.
//! Nothing is saved.

use super::counted;
use russel_core::control::VarForm;
use russel_core::events::{self, Type, Value};
use russel_core::payments::MAX_AMOUNT;

/// The longest name of a variable.
const MAX_NAME: usize = 32;

/// Where a variable is kept, as a handler reads it: `$params.NAME`,
/// `$globals.NAME` or `$parent.params.NAME`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Home {
    Params,
    Globals,
    /// The parameters of the handler a handler depends on.
    Parent,
    /// The locals of the body being carried out: `$locals.NAME`.
    Locals,
}

impl Home {
    /// The root a handler reads a variable of this place by.
    pub(super) fn root(self) -> &'static str {
        match self {
            Home::Params => "$params",
            Home::Globals => "$globals",
            Home::Parent => "$parent.params",
            Home::Locals => "$locals",
        }
    }
}

/// How the place of a variable is said in an answer and an error: the
/// globals, or the parameters of the handler of this name.
#[derive(Debug, Clone, Copy)]
pub(super) enum Place<'a> {
    Globals,
    Params(&'a str),
    /// The parameters of the sub of this name.
    Sub(&'a str),
    /// The locals in scope on a line of a body.
    Local,
}

impl Place<'_> {
    /// The command a variable's form follows: `global NAME` or `handler
    /// NAME param PARAM`, without the name.
    pub(super) fn prefix(self) -> String {
        match self {
            Place::Globals => "global".to_string(),
            Place::Params(handler) => format!("handler {handler} param"),
            Place::Sub(sub) => format!("sub {sub}"),
            Place::Local => "local".to_string(),
        }
    }

    /// The error for a name that names no variable here.
    pub(super) fn none(self, name: &str) -> String {
        let prefix = self.prefix();
        match self {
            Place::Globals => format!("there is no global `{name}`; `{prefix} {name} type TYPE` makes one"),
            Place::Params(handler) => format!("the handler `{handler}` has no parameter `{name}`; `{prefix} {name} type TYPE` makes one"),
            Place::Sub(sub) => format!(
                "the sub `{sub}` has no parameter `{name}`: its parameters are those of its opening line, `sub {sub} \
                 NAME:TYPE...`"
            ),
            Place::Local => {
                format!("no local `{name}` is in scope on this line; `local {name} type TYPE` declares one before it")
            }
        }
    }

    /// A variable of this place, as an error names it.
    pub(super) fn named(self, name: &str) -> String {
        match self {
            Place::Globals => format!("the global `{name}`"),
            Place::Params(handler) => format!("the parameter `{name}` of `{handler}`"),
            Place::Sub(sub) => format!("the parameter `{name}` of the sub `{sub}`"),
            Place::Local => format!("the local `{name}`"),
        }
    }
}

/// A variable.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Var {
    name: String,
    ty: Type,
    /// `None` while one that is neither a list nor a set was never set;
    /// a `Value::List` from the start for a list or a set.
    value: Option<Value>,
    /// How each avatar given by name was written, by the name as it is
    /// kept: what `show` and `perms status` print of it.
    written: Vec<(String, String)>,
}

impl Var {
    fn new(name: &str, ty: Type) -> Var {
        Var {
            name: name.to_string(),
            ty,
            value: ty.element().map(|_| Value::List(Vec::new())),
            written: Vec::new(),
        }
    }

    pub(super) fn name(&self) -> &str {
        &self.name
    }

    pub(super) fn ty(&self) -> Type {
        self.ty
    }

    /// Its value: a `Value::List` for a list or a set, `None` for any
    /// other variable that was never set.
    pub(super) fn value(&self) -> Option<&Value> {
        self.value.as_ref()
    }

    /// Whether it is a list or a set.
    pub(super) fn many(&self) -> bool {
        self.ty.element().is_some()
    }

    /// The elements of a list or a set; none for any other variable.
    pub(super) fn values(&self) -> &[Value] {
        match &self.value {
            Some(Value::List(values)) => values,
            _ => &[],
        }
    }

    fn values_mut(&mut self) -> &mut Vec<Value> {
        if !matches!(self.value, Some(Value::List(_))) {
            self.value = Some(Value::List(Vec::new()));
        }
        match &mut self.value {
            Some(Value::List(values)) => values,
            _ => unreachable!("made a list above"),
        }
    }

    /// How the avatar kept by the name `key` was written when it was
    /// given; the name as it is kept when that is not known.
    pub(super) fn written<'a>(&'a self, key: &'a str) -> &'a str {
        let found = self.written.iter().find(|(kept, _)| kept == key);
        found.map_or(key, |(_, written)| written.as_str())
    }

    /// Notes how a name was written, for a value that is one.
    fn note(&mut self, value: &Value, written: &str) {
        if let Value::Name(key) = value {
            self.written.retain(|(kept, _)| kept != key);
            let written = written.split_whitespace().collect::<Vec<_>>().join(" ");
            self.written.push((key.clone(), written));
        }
    }

    /// Forgets how the names were written that it no longer holds.
    fn forget_written(&mut self) {
        let kept: Vec<String> = self.held_names();
        self.written.retain(|(key, _)| kept.contains(key));
    }

    fn held_names(&self) -> Vec<String> {
        let names = |value: &Value| match value {
            Value::Name(key) => Some(key.clone()),
            _ => None,
        };
        match &self.value {
            Some(Value::List(values)) => values.iter().filter_map(names).collect(),
            Some(value) => names(value).into_iter().collect(),
            None => Vec::new(),
        }
    }

    /// Adds `value` to a list, or to a set that does not hold it; `written`
    /// is how a name was written. Whether it was added.
    fn push(&mut self, value: Value, written: &str) -> bool {
        let set = matches!(self.ty, Type::Set(_));
        if set && self.values().contains(&value) {
            return false;
        }
        self.note(&value, written);
        self.values_mut().push(value);
        true
    }

    /// Removes every element written as one of `values`; how many.
    fn take_out(&mut self, values: &[Value]) -> usize {
        let held = self.values_mut();
        let before = held.len();
        held.retain(|value| !values.contains(value));
        let removed = before - held.len();
        self.forget_written();
        removed
    }

    /// A value as `show` gives it: a name as it is kept, as a list gave
    /// it; how it was written is for `perms status` and for a command.
    fn shown(&self, value: &Value) -> String {
        match value {
            Value::Name(key) => key.clone(),
            value => value.show(),
        }
    }

    /// What it holds as one line: the elements of a list or a set joined
    /// with commas, or its value; `None` for a variable without a value.
    pub(super) fn value_words(&self) -> Option<String> {
        match (&self.value, self.many()) {
            (Some(Value::List(values)), true) => {
                let shown: Vec<String> = values.iter().map(|value| self.shown(value)).collect();
                Some(shown.join(", "))
            }
            (Some(value), _) => Some(self.shown(value)),
            (None, _) => None,
        }
    }

    /// The line of a listing: the name, the type, and the value or, for
    /// a list or a set, how many elements it holds.
    fn line(&self) -> String {
        let value = match (&self.value, self.many()) {
            (_, true) => self.values().len().to_string(),
            (Some(value), false) => self.shown(value),
            (None, false) => "(no value)".to_string(),
        };
        format!("{}\t{}\t{value}", self.name, self.ty)
    }

    fn holds(&self) -> String {
        match self.values().len() {
            0 => "it holds nothing".to_string(),
            count => format!("it holds {}", counted(count, "value", "values")),
        }
    }
}

/// Whether `name` can be a variable's name: 1 to 32 letters, digits and
/// `_`.
pub(super) fn is_name(name: &str) -> bool {
    (1..=MAX_NAME).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub(super) fn check_name(name: &str) -> Result<(), String> {
    match is_name(name) {
        true => Ok(()),
        false => Err(format!(
            "`{name}` cannot be a variable's name: a name is 1 to {MAX_NAME} letters, digits and `_`"
        )),
    }
}

/// An enabled handler that holds a variable: it reads it, or its action
/// writes it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct User {
    pub(super) handler: String,
    pub(super) writes: bool,
}

impl User {
    pub(super) fn reads(handler: &str) -> User {
        User {
            handler: handler.to_string(),
            writes: false,
        }
    }
}

/// A value to be kept in a variable, with how it was written: an avatar
/// given by name is shown and sent as it was typed.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Kept {
    pub(super) value: Value,
    pub(super) written: String,
}

impl Kept {
    /// A value read from a word, written so.
    pub(super) fn read(ty: Type, word: &str) -> Result<Kept, String> {
        Ok(Kept {
            value: events::read(ty, word)?,
            written: word.to_string(),
        })
    }
}

/// What `set`, `add`, `remove` and `clear` do to a variable, with values
/// that are already read: the operator's forms and an action's are this.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Change {
    /// The elements of a list or a set, or the one value of any other
    /// variable.
    Set(Vec<Kept>),
    Add(Vec<Kept>),
    Remove(Vec<Kept>),
    Clear,
}

/// The error for `add`, `remove` or `clear` (`form`) on the variable
/// `name` of `place`, of the type `ty`, which does not take it: `add` and
/// `remove` are for a list, a set and a number, `clear` for a list and a
/// set.
pub(super) fn not_taken(place: Place, name: &str, ty: Type, form: &str) -> String {
    let at = format!("{} {name}", place.prefix());
    let also = match form {
        "add" => String::new(),
        _ => format!(", and `{at} delete` removes it"),
    };
    let what = match form {
        "clear" => "a list and a set",
        _ => "a list, a set and a number",
    };
    format!(
        "{} is {}, and `{form}` is for {what}: `{at} set VALUE...` gives it a value{also}",
        place.named(name),
        super::a_type(ty)
    )
}

/// The error for a count on the number `name` of `place`, of the type
/// `ty`, with `given` values where one is asked for.
pub(super) fn one_step(place: Place, name: &str, ty: Type, given: usize) -> String {
    format!(
        "{} is {}, which is counted on by one value, not {given}",
        place.named(name),
        super::a_type(ty)
    )
}

/// The error for a count on the number `name` of `place`, which has no
/// value to count on.
pub(super) fn nothing_to_count(place: Place, name: &str) -> String {
    format!(
        "{} has no value to count on: `{} {name} set VALUE` gives it one",
        place.named(name),
        place.prefix()
    )
}

/// `now` with `step` added, or taken away where `add` is false; `None`
/// where the result is one the type does not hold: an `int` past the
/// largest or the smallest whole number of 64 bits, an `amount` below
/// nothing or above the largest sum, a `float` that is no finite number.
fn count(now: &Value, step: &Value, add: bool) -> Option<Value> {
    match (now, step) {
        (Value::Int(now), Value::Int(step)) => match add {
            true => now.checked_add(*step),
            false => now.checked_sub(*step),
        }
        .map(Value::Int),
        (Value::Amount(now), Value::Amount(step)) => match add {
            true => now.checked_add(*step),
            false => now.checked_sub(*step),
        }
        .filter(|sum| *sum <= MAX_AMOUNT)
        .map(Value::Amount),
        (Value::Float(now), Value::Float(step)) => Some(if add { now + step } else { now - step })
            .filter(|number| number.is_finite())
            .map(Value::Float),
        _ => None,
    }
}

/// The variables of one place, in the order they were made.
#[derive(Debug, Default, Clone, PartialEq)]
pub(super) struct Vars {
    vars: Vec<Var>,
}

impl Vars {
    /// The parameters of a sub, in order, with no value: what its body is
    /// checked against, and what a call gives values.
    pub(super) fn typed(params: &[(String, Type)]) -> Vars {
        Vars {
            vars: params.iter().map(|(name, ty)| Var::new(name, *ty)).collect(),
        }
    }

    /// Gives the variable `name`, which exists, a value read as a command
    /// read it: an argument of a call.
    pub(super) fn put(&mut self, name: &str, value: Value) {
        if let Some(var) = self.get_mut(name) {
            var.written.clear();
            var.value = Some(value);
        }
    }

    /// Gives the list or the set `name` these elements, each with how an
    /// avatar given by name was written.
    pub(super) fn put_elements(&mut self, name: &str, elements: Vec<(Value, String)>) {
        if let Some(var) = self.get_mut(name) {
            var.written.clear();
            for (value, written) in &elements {
                var.note(value, written);
            }
            var.value = Some(Value::List(elements.into_iter().map(|(value, _)| value).collect()));
        }
    }

    /// Declares the variable `name` of the type `ty`, with no value or,
    /// as a list or a set, holding nothing: a local. One of that name
    /// already here is made anew.
    pub(super) fn declare(&mut self, name: &str, ty: Type) {
        match self.get_mut(name) {
            Some(var) => *var = Var::new(name, ty),
            None => self.vars.push(Var::new(name, ty)),
        }
    }

    /// Declares the variable `name` holding `value`, of the type `ty`: the
    /// variable of a loop, an element at a time.
    /// `written` is how an avatar given by name was written.
    pub(super) fn declare_as(&mut self, name: &str, ty: Type, value: Value, written: &str) {
        self.declare(name, ty);
        if let Some(var) = self.get_mut(name) {
            var.note(&value, written);
            var.value = Some(value);
        }
    }

    pub(super) fn get(&self, name: &str) -> Option<&Var> {
        self.vars.iter().find(|var| var.name == name)
    }

    fn get_mut(&mut self, name: &str) -> Option<&mut Var> {
        self.vars.iter_mut().find(|var| var.name == name)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.vars.is_empty()
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &Var> {
        self.vars.iter()
    }

    /// The set `name` of `set<ty>`, made when there is none; an error,
    /// naming `place`, for a variable of that name and another type, which
    /// is left as it is. Whether it was made.
    pub(super) fn ensure_set(&mut self, place: Place, name: &str, ty: Type) -> Result<bool, String> {
        let wanted = events::ELEMENTS
            .iter()
            .find(|(element, ..)| *element == ty)
            .map(|(element, ..)| Type::Set(element))
            .ok_or_else(|| format!("`{ty}` is no type of an element"))?;
        match self.get(name) {
            Some(var) if var.ty != wanted => Err(format!(
                "{} is {}, and the rule keeps values of the type `{wanted}` in it: `{prefix} {name} delete` lets the \
                 rule make it again",
                place.named(name),
                super::a_type(var.ty),
                prefix = place.prefix(),
            )),
            Some(_) => Ok(false),
            None => {
                self.vars.push(Var::new(name, wanted));
                Ok(true)
            }
        }
    }

    /// Takes the value of `name` away, as no command can: for a test of
    /// what a handler does when the value is gone by the time it is read.
    #[cfg(test)]
    pub(super) fn forget(&mut self, name: &str) {
        if let Some(var) = self.get_mut(name) {
            var.value = None;
        }
    }

    /// Adds a value to the list or set `name`, which exists; `written` is
    /// how a name was written.
    pub(super) fn insert(&mut self, name: &str, value: Value, written: &str) {
        if let Some(var) = self.get_mut(name) {
            var.push(value, written);
        }
    }

    /// Removes a value from the list or set `name`, if there is one.
    pub(super) fn remove_value(&mut self, name: &str, value: &Value) {
        if let Some(var) = self.get_mut(name) {
            var.take_out(std::slice::from_ref(value));
        }
    }

    /// Removes every element of the list or set `name`, if there is one.
    pub(super) fn empty(&mut self, name: &str) {
        if let Some(var) = self.get_mut(name) {
            var.values_mut().clear();
            var.written.clear();
        }
    }

    /// Carries out a form on the variable `name` of `place`; returns its
    /// answer. `user` names an enabled handler that reads or writes the
    /// variable of a name, if there is one: such a variable is neither
    /// deleted nor given another type.
    pub(super) fn command(
        &mut self,
        place: Place,
        name: &str,
        form: VarForm,
        user: &dyn Fn(&str) -> Option<User>,
    ) -> Result<String, String> {
        check_name(name)?;
        let prefix = place.prefix();
        let at = format!("{prefix} {name}");
        let in_use = |what: &str| match user(name) {
            Some(User { handler, writes }) => Err(format!(
                "the enabled handler `{handler}` {} {}, which {what} only while no enabled handler reads or writes it: \
                 `handler {handler} disable` first",
                if writes { "writes" } else { "reads" },
                place.named(name)
            )),
            None => Ok(()),
        };
        if let VarForm::Type(word) = &form {
            let ty = Type::variable(word)?;
            let Some(var) = self.get(name) else {
                self.vars.push(Var::new(name, ty));
                return Ok(format!("{at}: made, of the type {ty}"));
            };
            if var.ty == ty {
                return Ok(format!("{at}: type {ty} already; nothing changed"));
            }
            match (var.many(), &var.value) {
                (true, _) if !var.values().is_empty() => {
                    return Err(format!(
                        "{} holds {} of the type `{}`, and its type changes only while it holds nothing: `{at} clear` \
                         first",
                        place.named(name),
                        counted(var.values().len(), "value", "values"),
                        var.ty
                    ))
                }
                (false, Some(_)) => {
                    return Err(format!(
                        "{} has a value of the type `{}`, and its type changes only while it has none: `{at} delete` and \
                         `{at} type {ty}` make it anew",
                        place.named(name),
                        var.ty
                    ))
                }
                _ => {}
            }
            in_use("is given another type")?;
            if let Some(var) = self.get_mut(name) {
                *var = Var::new(name, ty);
            }
            return Ok(format!("{at}: type {ty}"));
        }
        let var = self.get(name).ok_or_else(|| place.none(name))?;
        let ty = var.ty;
        // Every value is read before any is kept: a list's values one by
        // one as its element, a number's step as its type, any other
        // variable's words joined.
        let each = |words: &[String], form: &str| match ty.element() {
            Some(element) => words.iter().map(|word| Kept::read(element, word)).collect(),
            None if ty.counts() => words.iter().map(|word| Kept::read(ty, word)).collect(),
            None => Err(not_taken(place, name, ty, form)),
        };
        match form {
            VarForm::Type(_) => unreachable!("carried out above"),
            VarForm::Set(words) => {
                let kept = match ty.element() {
                    Some(_) => each(&words, "set")?,
                    None => vec![Kept::read(ty, &words.join(" "))?],
                };
                self.write(place, name, Change::Set(kept))
            }
            VarForm::Add(words) => {
                let kept = each(&words, "add")?;
                self.write(place, name, Change::Add(kept))
            }
            VarForm::Remove(words) => {
                let kept = each(&words, "remove")?;
                self.write(place, name, Change::Remove(kept))
            }
            VarForm::Clear => self.write(place, name, Change::Clear),
            VarForm::Show => {
                let var = self.get(name).ok_or_else(|| place.none(name))?;
                let mut lines = vec![var.line()];
                if var.many() {
                    lines.extend(var.values().iter().map(|value| var.shown(value)));
                }
                Ok(lines.join("\n"))
            }
            VarForm::Delete => {
                in_use("is deleted")?;
                self.vars.retain(|var| var.name != name);
                Ok(format!("{at}: deleted"))
            }
        }
    }

    /// Changes the variable `name` of `place` with values that are
    /// already read; returns the answer of the operator's form. A list
    /// keeps a value as often as it is given, a set once; `remove` takes
    /// out every element equal to one of its values, so a name the element
    /// of that name and never the one of its UUID.
    pub(super) fn write(&mut self, place: Place, name: &str, change: Change) -> Result<String, String> {
        let at = format!("{} {name}", place.prefix());
        let var = self.get_mut(name).ok_or_else(|| place.none(name))?;
        let form = match &change {
            Change::Set(_) => "set",
            Change::Add(_) => "add",
            Change::Remove(_) => "remove",
            Change::Clear => "clear",
        };
        let counts = var.ty.counts() && matches!(form, "add" | "remove");
        if !var.many() && !counts && form != "set" {
            return Err(not_taken(place, name, var.ty, form));
        }
        match change {
            Change::Add(kept) | Change::Remove(kept) if counts => {
                let [Kept { value: step, .. }] = <[Kept; 1]>::try_from(kept).map_err(|kept| one_step(place, name, var.ty, kept.len()))?;
                let now = var.value.as_ref().ok_or_else(|| nothing_to_count(place, name))?;
                let sign = if form == "add" { "+" } else { "-" };
                let result = count(now, &step, form == "add").ok_or_else(|| {
                    format!(
                        "{} is {}, which cannot hold {} {sign} {}: it is still {}",
                        place.named(name),
                        super::a_type(var.ty),
                        now.show(),
                        step.show(),
                        now.show()
                    )
                })?;
                var.value = Some(result);
                let shown = var.value_words().unwrap_or_default();
                Ok(format!("{at} = {shown}"))
            }
            Change::Set(kept) if var.many() => {
                var.values_mut().clear();
                var.written.clear();
                for Kept { value, written } in kept {
                    var.push(value, &written);
                }
                Ok(format!("{at}: set; {}", var.holds()))
            }
            Change::Set(kept) => {
                let [Kept { value, written }] = <[Kept; 1]>::try_from(kept).map_err(|kept| {
                    format!(
                        "{} is {}, which takes one value, not {}",
                        place.named(name),
                        super::a_type(var.ty),
                        kept.len()
                    )
                })?;
                var.written.clear();
                var.note(&value, &written);
                var.value = Some(value);
                let shown = var.value_words().unwrap_or_default();
                Ok(format!("{at} = {shown}"))
            }
            Change::Add(kept) => {
                let mut added = 0;
                for Kept { value, written } in kept {
                    if var.push(value, &written) {
                        added += 1;
                    }
                }
                let added = match added {
                    0 => "nothing added".to_string(),
                    count => format!("added {}", counted(count, "value", "values")),
                };
                Ok(format!("{at}: {added}; {}", var.holds()))
            }
            Change::Remove(kept) => {
                let values: Vec<Value> = kept.into_iter().map(|kept| kept.value).collect();
                let removed = match var.take_out(&values) {
                    0 => "nothing removed".to_string(),
                    count => format!("removed {}", counted(count, "value", "values")),
                };
                Ok(format!("{at}: {removed}; {}", var.holds()))
            }
            Change::Clear => {
                let removed = std::mem::take(var.values_mut()).len();
                var.written.clear();
                Ok(format!(
                    "{at}: cleared of {}; its type is still {}",
                    counted(removed, "value", "values"),
                    var.ty
                ))
            }
        }
    }

    /// A line for each variable; `none` where there are none.
    pub(super) fn all(&self, none: &str) -> String {
        if self.vars.is_empty() {
            return none.to_string();
        }
        self.vars.iter().map(Var::line).collect::<Vec<_>>().join("\n")
    }
}

#[cfg(test)]
mod tests {
    //! Every form on a `Vars` said as a handler's parameters and on one
    //! said as the globals: the answers differ only in how the place is
    //! said.

    use super::*;

    const SOMEBODY: &str = "11111111-2222-3333-4444-555555555555";

    /// The two places, with the words that say each.
    fn places() -> [(Place<'static>, &'static str); 2] {
        [(Place::Params("greet"), "handler greet param"), (Place::Globals, "global")]
    }

    fn words(text: &str) -> Vec<String> {
        russel_core::control::split(text).unwrap()
    }

    /// The form a line after the name reads as.
    fn form(line: &str) -> VarForm {
        let words = words(line);
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        russel_core::control::var_form("x", "v", &words, false).unwrap()
    }

    /// Runs `line`, a name and a form, on `vars` said as `place`, with no
    /// handler reading anything.
    fn run(vars: &mut Vars, place: Place, line: &str) -> Result<String, String> {
        let (name, rest) = line.split_once(' ').unwrap_or((line, ""));
        vars.command(place, name, form(rest), &|_| None)
    }

    /// Runs every line on both places, and checks that each answer of
    /// the one is that of the other with the place said otherwise. The
    /// answers, as the globals give them.
    fn both(lines: &[&str]) -> Vec<Result<String, String>> {
        let mut answers: Vec<Vec<Result<String, String>>> = Vec::new();
        for (place, _) in places() {
            let mut vars = Vars::default();
            answers.push(lines.iter().map(|line| run(&mut vars, place, line)).collect());
        }
        let said = |answer: &Result<String, String>| {
            let text = match answer {
                Ok(text) | Err(text) => text,
            };
            let text = text.replace("handler greet param", "global");
            let text = text.replace("the handler `greet` has no parameter", "there is no global");
            let text = regex_lite_replace(&text);
            match answer {
                Ok(_) => Ok(text),
                Err(_) => Err(text),
            }
        };
        let globals = answers.pop().unwrap();
        let params = answers.pop().unwrap();
        for ((line, param), global) in lines.iter().zip(&params).zip(&globals) {
            assert_eq!(said(param), *global, "{line}");
        }
        globals
    }

    /// `the parameter `X` of `greet`` said as `the global `X``.
    fn regex_lite_replace(text: &str) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some(at) = rest.find("the parameter `") {
            out.push_str(&rest[..at]);
            let after = &rest[at + "the parameter `".len()..];
            let end = after.find('`').unwrap();
            let name = &after[..end];
            let tail = &after[end + 1..];
            match tail.strip_prefix(" of `greet`") {
                Some(tail) => {
                    out.push_str(&format!("the global `{name}`"));
                    rest = tail;
                }
                None => {
                    out.push_str(&format!("the parameter `{name}`"));
                    rest = tail;
                }
            }
        }
        out.push_str(rest);
        out
    }

    fn ok(lines: &[&str]) -> Vec<String> {
        both(lines).into_iter().map(|answer| answer.unwrap()).collect()
    }

    /// The answer of the last line, which is an error, after the others.
    fn last_err(lines: &[&str]) -> String {
        let mut answers = both(lines);
        answers.pop().unwrap().unwrap_err()
    }

    fn last(lines: &[&str]) -> String {
        let mut answers = both(lines);
        answers.pop().unwrap().unwrap()
    }

    // ------------------------------------------------------- variables

    #[test]
    fn a_name_is_letters_digits_and_underscores() {
        // Scenario "Bad name".
        for name in ["my-list", "a.b", "$x", "a:b", &"x".repeat(33)] {
            for rest in ["type string", "show", "delete", "add x"] {
                let error = last_err(&[&format!("{name} {rest}")]);
                assert!(error.contains("1 to 32 letters, digits and `_`"), "{name} {rest}: {error}");
            }
        }
        for name in ["a", "Trusted_2", &"x".repeat(32)] {
            ok(&[&format!("{name} type string")]);
        }
    }

    #[test]
    fn one_name_in_two_places_is_two_variables() {
        // Scenarios "The same forms" and "One name in two handlers".
        let mut tp = Vars::default();
        let mut friend = Vars::default();
        let mut globals = Vars::default();
        for (vars, place) in [
            (&mut tp, Place::Params("tp")),
            (&mut friend, Place::Params("friend")),
            (&mut globals, Place::Globals),
        ] {
            run(vars, place, "trusted type set<Avatar>").unwrap();
        }
        run(&mut tp, Place::Params("tp"), "trusted add \"Jane Doe\"").unwrap();
        run(&mut globals, Place::Globals, "trusted add \"John Roe\"").unwrap();
        let held = |vars: &Vars| vars.get("trusted").unwrap().values().to_vec();
        assert_eq!(held(&tp), [Value::Name("jane doe".into())]);
        assert_eq!(held(&globals), [Value::Name("john roe".into())]);
        assert!(held(&friend).is_empty());
    }

    // ------------------------------------------------------------ forms

    #[test]
    fn every_form_but_type_needs_the_variable() {
        // Scenarios "No such global" and "No such parameter".
        for rest in ["show", "set Away", "add x", "remove x", "clear", "delete"] {
            let error = last_err(&[&format!("message {rest}")]);
            assert_eq!(
                error, "there is no global `message`; `global message type TYPE` makes one",
                "{rest}"
            );
        }
        let mut vars = Vars::default();
        let error = run(&mut vars, Place::Params("greet"), "message set Away").unwrap_err();
        assert!(
            error.contains("`message`") && error.contains("`handler greet param message type"),
            "{error}"
        );
        assert!(vars.is_empty());
    }

    // ------------------------------------------------- types of a variable

    #[test]
    fn a_variable_is_made_by_its_type() {
        // Scenarios "Made by its type", "A set of avatars" and "An enum".
        assert_eq!(
            ok(&["greeting type string", "greeting show"]),
            ["global greeting: made, of the type string", "greeting\tstring\t(no value)"]
        );
        assert_eq!(
            ok(&["trusted type set<Avatar>", "trusted show"]),
            ["global trusted: made, of the type set<Avatar>", "trusted\tset<Avatar>\t0"]
        );
        assert_eq!(
            ok(&["wanted type RequestKind", "wanted set anim", "wanted show"])[1..],
            ["global wanted = anim", "wanted\tRequestKind\tanim"]
        );
    }

    #[test]
    fn the_type_changes_only_while_the_variable_holds_nothing() {
        // Scenarios "Fixed while it has elements", "Fixed once it has a
        // value" and "The type it has".
        let error = last_err(&["trusted type set<Avatar>", "trusted add jane.doe", "trusted type set<Group>"]);
        assert!(error.contains("`global trusted clear`"), "{error}");
        let error = last_err(&["count type int", "count set 3", "count type string"]);
        assert!(error.contains("`global count delete`"), "{error}");
        assert_eq!(
            last(&["trusted type set<Avatar>", "trusted add jane.doe", "trusted type set<Avatar>"]),
            "global trusted: type set<Avatar> already; nothing changed"
        );
        // Empty, it changes: a set to a text, a text without a value to a
        // list, a list to a set.
        assert_eq!(
            ok(&[
                "x type set<Avatar>",
                "x type string",
                "x type list<int>",
                "x add 1 1",
                "x clear",
                "x type set<int>",
                "x show"
            ])[1..],
            [
                "global x: type string",
                "global x: type list<int>",
                "global x: added 2 values; it holds 2 values",
                "global x: cleared of 2 values; its type is still list<int>",
                "global x: type set<int>",
                "x\tset<int>\t0"
            ]
        );
    }

    #[test]
    fn a_type_that_is_none_makes_nothing() {
        // Scenarios "No such type" and "A list of positions".
        for ty in ["time", "any", "Location", "list<>", "set<list<string>>"] {
            let error = last_err(&[&format!("trusted type {ty}")]);
            assert!(
                error.contains("no type of a variable") && error.contains("`set<T>`"),
                "{ty}: {error}"
            );
        }
        let error = last_err(&["spots type list<Vector>"]);
        assert!(error.contains("a list and a set hold no `Vector`"), "{error}");
        assert!(last_err(&["trusted show"]).contains("there is no global"));
    }

    // ---------------------------------------------------- lists and sets

    #[test]
    fn a_list_keeps_a_value_twice_and_a_set_once() {
        // Scenarios "Twice in a list", "Once in a set", "Held by a set
        // already" and "Held by a list already".
        assert_eq!(
            ok(&["words type list<string>", "words add yes no yes", "words show", "words add yes"])[1..],
            [
                "global words: added 3 values; it holds 3 values",
                "words\tlist<string>\t3\nyes\nno\nyes",
                "global words: added 1 value; it holds 4 values"
            ]
        );
        assert_eq!(
            ok(&["words type set<string>", "words add yes no yes", "words show", "words add yes"])[1..],
            [
                "global words: added 2 values; it holds 2 values",
                "words\tset<string>\t2\nyes\nno",
                "global words: nothing added; it holds 2 values"
            ]
        );
    }

    // ---------------------------------------------------- setting a value

    #[test]
    fn set_gives_a_value() {
        // Scenarios "A text of several words", "A value of another type",
        // "A list set anew", "A set set anew".
        assert_eq!(
            last(&["greeting type string", "greeting set back in  an hour"]),
            "global greeting = back in an hour"
        );
        let mut answers = both(&["floor type amount", "floor set 100", "floor set -5", "floor show"]);
        assert_eq!(answers.pop().unwrap().unwrap(), "floor\tamount\t100");
        let error = answers.pop().unwrap().unwrap_err();
        assert!(error.contains("`-5`") && error.contains("`amount`"), "{error}");
        assert_eq!(
            ok(&["words type list<string>", "words add yes", "words set no maybe no", "words show"])[2..],
            ["global words: set; it holds 3 values", "words\tlist<string>\t3\nno\nmaybe\nno"]
        );
        assert_eq!(
            ok(&["words type set<string>", "words add yes", "words set no maybe no", "words show"])[2..],
            ["global words: set; it holds 2 values", "words\tset<string>\t2\nno\nmaybe"]
        );
        // A list set with a value that does not read keeps what it held.
        let mut answers = both(&["kinds type set<RequestKind>", "kinds add anim", "kinds set tp dance", "kinds show"]);
        assert_eq!(answers.pop().unwrap().unwrap(), "kinds\tset<RequestKind>\t1\nanim");
        assert!(answers.pop().unwrap().unwrap_err().contains("`dance`"));
    }

    #[test]
    fn a_position_is_set_with_three_numbers() {
        // Scenarios "Three numbers" and "Two numbers".
        assert_eq!(
            ok(&["spot type Vector", "spot set 128 128 25.5", "spot show"])[1..],
            ["global spot = 128, 128, 25.5", "spot\tVector\t128, 128, 25.5"]
        );
        let mut answers = both(&["spot type Vector", "spot set 128 128", "spot show"]);
        assert_eq!(answers.pop().unwrap().unwrap(), "spot\tVector\t(no value)");
        let error = answers.pop().unwrap().unwrap_err();
        assert!(
            error.contains("`Vector`") && error.contains("a position is three numbers"),
            "{error}"
        );
    }

    // ---------------------------------------------------- adding values

    #[test]
    fn add_reads_every_value_first() {
        // Scenarios "Two avatars", "A value that does not read" and "Added
        // to a text".
        let added = last(&["trusted type set<Avatar>", &format!("trusted add \"Jane Doe\" {SOMEBODY}")]);
        assert_eq!(added, "global trusted: added 2 values; it holds 2 values");
        let mut answers = both(&["harmless type set<RequestKind>", "harmless add anim dance", "harmless show"]);
        assert_eq!(answers.pop().unwrap().unwrap(), "harmless\tset<RequestKind>\t0");
        let error = answers.pop().unwrap().unwrap_err();
        assert!(error.contains("`dance`") && error.contains("`RequestKind`"), "{error}");
        let error = last_err(&["greeting type string", "greeting add Hello"]);
        assert!(error.contains("`global greeting set"), "{error}");
    }

    // ------------------------------------------------------ written forms

    #[test]
    fn values_are_written_as_on_the_right_of_equals() {
        // Scenarios "A group by name" and "By name and by UUID".
        let error = last_err(&["clubs type set<Group>", "clubs add Builders"]);
        assert!(error.contains("a group is written as its UUID"), "{error}");
        let jane = "01234567-89ab-cdef-0123-456789abcdef";
        assert_eq!(
            ok(&[
                "trusted type set<Avatar>",
                "trusted add \"Jane Doe\"",
                &format!("trusted add {jane}"),
                "trusted remove jane.doe",
                "trusted show"
            ])[1..],
            [
                "global trusted: added 1 value; it holds 1 value",
                "global trusted: added 1 value; it holds 2 values",
                "global trusted: removed 1 value; it holds 1 value",
                &format!("trusted\tset<Avatar>\t1\n{jane}")
            ]
        );
        // An enum by one of its names, an object and an experience by UUID.
        let error = last_err(&["kinds type set<RequestKind>", "kinds add Anim"]);
        assert!(error.contains("`Anim`"), "{error}");
        let error = last_err(&["balls type set<Object>", "balls add ball"]);
        assert!(error.contains("an object is written as its UUID"), "{error}");
    }

    // ------------------------------------------- removing values, clearing

    #[test]
    fn remove_takes_out_every_element_written_the_same() {
        // Scenarios "Removed by name", "Not held", "Every time a list
        // holds it", "Cleared" and "A text cleared".
        assert_eq!(
            ok(&["trusted type set<Avatar>", "trusted add \"Jane Doe\"", "trusted remove jane.doe"])[2],
            "global trusted: removed 1 value; it holds nothing"
        );
        assert_eq!(
            ok(&["trusted type set<Avatar>", "trusted remove \"John Roe\""])[1],
            "global trusted: nothing removed; it holds nothing"
        );
        assert_eq!(
            ok(&["words type list<string>", "words add yes no yes", "words remove yes", "words show"])[2..],
            ["global words: removed 2 values; it holds 1 value", "words\tlist<string>\t1\nno"]
        );
        assert_eq!(
            ok(&[
                "trusted type set<Avatar>",
                &format!("trusted add jane.doe {SOMEBODY}"),
                "trusted clear",
                "trusted show"
            ])[2..],
            [
                "global trusted: cleared of 2 values; its type is still set<Avatar>",
                "trusted\tset<Avatar>\t0"
            ]
        );
        for form in ["clear", "remove x"] {
            let mut answers = both(&[
                "greeting type string",
                "greeting set Hello",
                &format!("greeting {form}"),
                "greeting show",
            ]);
            assert_eq!(answers.pop().unwrap().unwrap(), "greeting\tstring\tHello");
            let error = answers.pop().unwrap().unwrap_err();
            assert!(
                error.contains("`global greeting set") && error.contains("`global greeting delete`"),
                "{form}: {error}"
            );
        }
    }

    // ------------------------------------------------ counting a number

    /// The answers of `lines` on both places, after which the variable
    /// `v` is shown: the answer of the last line but one, which is an
    /// error, and what `show` gives.
    fn refused_and_shown(lines: &[&str]) -> (String, String) {
        let mut lines = lines.to_vec();
        lines.push("v show");
        let mut answers = both(&lines);
        let shown = answers.pop().unwrap().unwrap();
        (answers.pop().unwrap().unwrap_err(), shown)
    }

    #[test]
    fn add_and_remove_count_on_a_number() {
        // Scenarios "Counted up", "Below nothing", "A step written with a
        // minus", "A sum of money" and "A number with a fraction".
        assert_eq!(
            ok(&["seen type int", "seen set 4", "seen add 1", "seen show"])[2..],
            ["global seen = 5", "seen\tint\t5"]
        );
        assert_eq!(last(&["seen type int", "seen set 3", "seen remove 10"]), "global seen = -7");
        assert_eq!(last(&["seen type int", "seen set 3", "seen add -1"]), "global seen = 2");
        assert_eq!(last(&["seen type int", "seen set 3", "seen remove -2"]), "global seen = 5");
        assert_eq!(last(&["tips type amount", "tips set 100", "tips add 250"]), "global tips = 350");
        assert_eq!(
            last(&["level type float", "level set 1.5", "level add 0.25"]),
            "global level = 1.75"
        );
        assert_eq!(
            last(&["level type float", "level set 1.5", "level remove 2"]),
            "global level = -0.5"
        );
        // Scenario "Counted down", said as the parameters of `greet`.
        let mut vars = Vars::default();
        for line in ["left type int", "left set 3"] {
            run(&mut vars, Place::Params("greet"), line).unwrap();
        }
        assert_eq!(
            run(&mut vars, Place::Params("greet"), "left remove 2").unwrap(),
            "handler greet param left = 1"
        );
    }

    #[test]
    fn a_number_is_counted_by_one_value_of_its_type() {
        // Scenario "Never set".
        let (error, shown) = refused_and_shown(&["v type int", "v add 1"]);
        assert!(error.contains("`global v set"), "{error}");
        assert_eq!(shown, "v\tint\t(no value)");
        let (error, _) = refused_and_shown(&["v type amount", "v remove 1"]);
        assert!(error.contains("`global v set"), "{error}");
        // Scenario "Two steps at once".
        let (error, shown) = refused_and_shown(&["v type int", "v set 4", "v add 1 2"]);
        assert!(error.contains("is an `int`, which is counted on by one value"), "{error}");
        assert_eq!(shown, "v\tint\t4");
        // Scenarios "A step that is no number" and "A step of another
        // type".
        for step in ["one", "0.5"] {
            let (error, shown) = refused_and_shown(&["v type int", "v set 4", &format!("v add {step}")]);
            assert!(error.contains(&format!("`{step}`")) && error.contains("`int`"), "{error}");
            assert_eq!(shown, "v\tint\t4");
        }
        let (error, _) = refused_and_shown(&["v type float", "v set 4", "v remove 1e3"]);
        assert!(error.contains("`1e3`") && error.contains("`float`"), "{error}");
    }

    #[test]
    fn a_result_the_type_cannot_hold_is_refused() {
        // Scenarios "More than there is" and "Down to nothing".
        let (error, shown) = refused_and_shown(&["v type amount", "v set 100", "v remove 250"]);
        assert!(error.contains("`v`") && error.contains("`amount`"), "{error}");
        assert_eq!(shown, "v\tamount\t100");
        assert_eq!(last(&["tips type amount", "tips set 100", "tips remove 100"]), "global tips = 0");
        // Scenario "Past the largest whole number", and the smallest.
        let (error, shown) = refused_and_shown(&["v type int", &format!("v set {}", i64::MAX), "v add 1"]);
        assert!(error.contains("`v`") && error.contains("`int`"), "{error}");
        assert_eq!(shown, format!("v\tint\t{}", i64::MAX));
        let (error, shown) = refused_and_shown(&["v type int", &format!("v set {}", i64::MIN), "v remove 1"]);
        assert!(error.contains("`v`") && error.contains("`int`"), "{error}");
        assert_eq!(shown, format!("v\tint\t{}", i64::MIN));
        // The largest amount, and a float whose sum is no finite number.
        let (error, shown) = refused_and_shown(&["v type amount", &format!("v set {MAX_AMOUNT}"), "v add 1"]);
        assert!(error.contains("`v`") && error.contains("`amount`"), "{error}");
        assert_eq!(shown, format!("v\tamount\t{MAX_AMOUNT}"));
        let largest = "340282350000000000000000000000000000000";
        let (error, shown) = refused_and_shown(&["v type float", &format!("v set {largest}"), &format!("v add {largest}")]);
        assert!(error.contains("`v`") && error.contains("`float`"), "{error}");
        assert_eq!(shown, format!("v\tfloat\t{}", f32::MAX));
        // Scenario "A negative amount as a step", refused as `set -5` is.
        let (error, shown) = refused_and_shown(&["v type amount", "v set 100", "v add -5"]);
        assert!(error.contains("`-5`") && error.contains("`amount`"), "{error}");
        assert_eq!(shown, "v\tamount\t100");
        let set = last_err(&["v type amount", "v set -5"]);
        assert_eq!(error, set);
    }

    #[test]
    fn a_form_a_variable_does_not_take_says_what_it_is_for() {
        // Scenario "Added to a truth value" of "Adding values".
        let (error, shown) = refused_and_shown(&["v type bool", "v set true", "v add true"]);
        assert!(error.contains("`global v set"), "{error}");
        assert!(error.contains("`add` is for a list, a set and a number"), "{error}");
        assert_eq!(shown, "v\tbool\ttrue");
        // Scenario "A number cleared" of "Removing values and clearing".
        let (error, shown) = refused_and_shown(&["v type int", "v set 5", "v clear"]);
        assert!(error.contains("`global v set") && error.contains("`global v delete`"), "{error}");
        assert!(error.contains("`clear` is for a list and a set"), "{error}");
        assert_eq!(shown, "v\tint\t5");
        // Scenario "Taken out of a text".
        let (error, shown) = refused_and_shown(&["v type string", "v set Hello", "v remove Hello"]);
        assert!(error.contains("`global v set"), "{error}");
        assert!(error.contains("`remove` is for a list, a set and a number"), "{error}");
        assert_eq!(shown, "v\tstring\tHello");
        // Neither counts on an `Avatar`, a `duration` or a `Vector`.
        for (ty, value) in [("Avatar", "jane.doe"), ("duration", "1h"), ("Vector", "1 2 3")] {
            for form in ["add", "remove"] {
                let (error, _) = refused_and_shown(&[&format!("v type {ty}"), &format!("v set {value}"), &format!("v {form} {value}")]);
                assert!(
                    error.contains(&format!("`{form}` is for a list, a set and a number")),
                    "{ty} {form}: {error}"
                );
            }
        }
    }

    #[test]
    fn values_already_read_count_as_the_words_do() {
        let cases: [(&str, &[&str]); 3] = [
            ("int", &["add 1", "set 4", "add 1", "remove 10", "add -1", "clear", "add 1 2"]),
            ("amount", &["set 100", "add 250", "remove 400", "remove 350"]),
            ("float", &["set 1.5", "add 0.25", "remove 2"]),
        ];
        for (ty, lines) in cases {
            for (place, _) in places() {
                let (mut by_words, mut by_values) = (Vars::default(), Vars::default());
                run(&mut by_words, place, &format!("v type {ty}")).unwrap();
                run(&mut by_values, place, &format!("v type {ty}")).unwrap();
                let ty = by_words.get("v").unwrap().ty();
                for line in lines {
                    let said = run(&mut by_words, place, &format!("v {line}"));
                    let words = words(line);
                    let (form, values) = words.split_first().unwrap();
                    let kept = || values.iter().map(|word| Kept::read(ty, word).unwrap()).collect();
                    let change = match form.as_str() {
                        "set" => Change::Set(kept()),
                        "add" => Change::Add(kept()),
                        "remove" => Change::Remove(kept()),
                        _ => Change::Clear,
                    };
                    let written = by_values.write(place, "v", change);
                    assert_eq!(written, said, "{ty}: {line}");
                    assert_eq!(by_values, by_words, "{ty}: {line}");
                }
            }
        }
    }

    // ------------------------------------------------- showing a variable

    #[test]
    fn show_gives_the_type_and_the_value() {
        // Scenarios "A set", "A text" and "No value yet".
        assert_eq!(
            last(&[
                "trusted type set<Avatar>",
                &format!("trusted add \"Jane Doe\" {SOMEBODY}"),
                "trusted show"
            ]),
            format!("trusted\tset<Avatar>\t2\njane doe\n{SOMEBODY}")
        );
        assert_eq!(
            last(&["message type string", "message set back in an hour", "message show"]),
            "message\tstring\tback in an hour"
        );
        assert_eq!(last(&["greeting type string", "greeting show"]), "greeting\tstring\t(no value)");
        // An avatar given by name is shown by its name, as it is kept.
        assert_eq!(
            last(&["boss type Avatar", "boss set \"jane.doe\"", "boss show"]),
            "boss\tAvatar\tjane doe"
        );
    }

    #[test]
    fn delete_removes_the_variable() {
        // Scenario "Deleted".
        let mut answers = both(&["trusted type set<Avatar>", "trusted delete", "trusted show"]);
        assert!(answers.pop().unwrap().is_err());
        assert_eq!(answers.pop().unwrap().unwrap(), "global trusted: deleted");
    }

    #[test]
    fn a_variable_a_handler_reads_keeps_its_type_and_is_not_deleted() {
        // Requirement "A variable an enabled handler reads", on a `Vars`.
        for (place, prefix) in places() {
            let mut vars = Vars::default();
            run(&mut vars, place, "trusted type set<Avatar>").unwrap();
            run(&mut vars, place, "spare type string").unwrap();
            let reads = |name: &str| (name == "trusted").then(|| User::reads("tp"));
            let form_of = |line: &str| form(line);
            for line in ["delete", "type set<Group>"] {
                let error = vars.command(place, "trusted", form_of(line), &reads).unwrap_err();
                assert!(
                    error.contains("`tp`") && error.contains("`handler tp disable`"),
                    "{prefix} {line}: {error}"
                );
            }
            for line in [
                "add jane.doe",
                "remove jane.doe",
                "set jane.doe",
                "clear",
                "show",
                "type set<Avatar>",
            ] {
                vars.command(place, "trusted", form_of(line), &reads).unwrap();
            }
            vars.command(place, "spare", form_of("delete"), &reads).unwrap();
            assert!(vars.get("trusted").is_some() && vars.get("spare").is_none());
        }
    }

    // ------------------------------------------- values already read

    /// The change a line of a form makes, with its words read as `ty`
    /// reads them: what an action hands `Vars::write`.
    fn change(ty: Type, line: &str) -> Change {
        let words = words(line);
        let (form, values) = words.split_first().unwrap();
        let read = |values: &[String]| match ty.element() {
            Some(element) => values.iter().map(|word| Kept::read(element, word).unwrap()).collect(),
            None => vec![Kept::read(ty, &values.join(" ")).unwrap()],
        };
        match form.as_str() {
            "set" => Change::Set(read(values)),
            "add" => Change::Add(read(values)),
            "remove" => Change::Remove(read(values)),
            "clear" => Change::Clear,
            other => panic!("no change: {other}"),
        }
    }

    #[test]
    fn values_already_read_change_a_variable_as_the_words_do() {
        let cases: [(&str, &[&str]); 3] = [
            (
                "list<string>",
                &[
                    "add yes no yes",
                    "remove no",
                    "add maybe",
                    "set a b a",
                    "add a",
                    "remove a",
                    "clear",
                    "add x",
                ],
            ),
            (
                "set<Avatar>",
                &[
                    "add \"Jane Doe\" 01234567-89ab-cdef-0123-456789abcdef",
                    "add jane.doe",
                    &format!("add {SOMEBODY}"),
                    "remove jane.doe",
                    "set \"John Roe\" john.roe",
                    "clear",
                    "add Jane",
                ],
            ),
            ("string", &["set back in  an hour", "set later"]),
        ];
        for (ty, lines) in cases {
            for (place, _) in places() {
                let (mut by_words, mut by_values) = (Vars::default(), Vars::default());
                run(&mut by_words, place, &format!("v type {ty}")).unwrap();
                run(&mut by_values, place, &format!("v type {ty}")).unwrap();
                let ty = by_words.get("v").unwrap().ty();
                for line in lines {
                    let said = run(&mut by_words, place, &format!("v {line}"));
                    let written = by_values.write(place, "v", change(ty, line));
                    assert_eq!(written, said, "{ty}: {line}");
                    assert_eq!(by_values, by_words, "{ty}: {line}");
                }
            }
        }
        // `add`, `remove` and `clear` on what is neither a list nor a set
        // say what the operator's forms say.
        let mut vars = Vars::default();
        run(&mut vars, Place::Globals, "v type string").unwrap();
        for (line, change) in [
            ("add x", Change::Add(Vec::new())),
            ("remove x", Change::Remove(Vec::new())),
            ("clear", Change::Clear),
        ] {
            let said = run(&mut vars, Place::Globals, &format!("v {line}")).unwrap_err();
            assert_eq!(vars.write(Place::Globals, "v", change).unwrap_err(), said, "{line}");
        }
    }

    #[test]
    fn the_listing_has_a_line_for_each() {
        // Scenarios "The globals" and "No globals" of "Global command",
        // and "The parameters of a handler" of "Parameters".
        let mut vars = Vars::default();
        assert_eq!(vars.all("there are no globals"), "there are no globals");
        for line in [
            "trusted type set<Avatar>",
            &format!("trusted add jane.doe {SOMEBODY}"),
            "greeting type string",
            "greeting set Hello",
            "spare type int",
        ] {
            run(&mut vars, Place::Globals, line).unwrap();
        }
        assert_eq!(
            vars.all("there are no globals"),
            "trusted\tset<Avatar>\t2\ngreeting\tstring\tHello\nspare\tint\t(no value)"
        );
    }
}
