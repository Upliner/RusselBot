//! A template: a text with values put in, `$"TEXT"`, and one kept in a
//! variable, `$$params.NAME`. A written template is read in two layers:
//! first as a part between double quotes, with `\"` and `\\`, which
//! gives its TEXT; then TEXT is cut into pieces, where `${` starts a
//! value that goes to its `}` and `\$` is a `$` that starts none. The text
//! a variable holds is cut the same way, each time the value is read. A
//! value of a template is a `string` or a value `into<string>()` casts,
//! and holds no template, in the arguments of its methods either.

use super::{no_value, path_steps, unescape, vars, Home, Locals, Scope, Values, Word, VAR_HOMES};
use russel_core::control;
use russel_core::events::{self, EventDef, Read, Type, Value};
use russel_core::handler::View;
use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

/// A template, written or kept in a variable.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Template {
    /// `$"TEXT"`: the pieces of TEXT.
    Written(Vec<Piece>),
    /// `$$params.NAME`, `$$globals.NAME` or `$$parent.params.NAME`: the
    /// text the variable holds, read as TEXT each time the value is.
    Var { home: Home, name: String, cut: Cut },
}

/// A piece of the TEXT of a template: text as it is, or a value.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Piece {
    Text(String),
    Value(Word),
}

/// The pieces of the last text a kept template read, beside it: a firing
/// that is read again after a lookup does not cut the same text again.
/// The clones of a word share it. It is no part of what the word is, and
/// two are always equal.
#[derive(Debug, Clone, Default)]
pub(super) struct Cut(Rc<RefCell<Option<LastCut>>>);

/// A text, and the pieces it was cut into or why it was not.
type LastCut = (String, Result<Vec<Piece>, String>);

impl PartialEq for Cut {
    fn eq(&self, _: &Cut) -> bool {
        true
    }
}

impl Cut {
    /// The pieces of `text`, cut once for each text.
    fn pieces(&self, text: &str) -> Result<Vec<Piece>, String> {
        if let Some((last, pieces)) = self.0.borrow().as_ref() {
            if last == text {
                return pieces.clone();
            }
        }
        let pieces = cut(text);
        *self.0.borrow_mut() = Some((text.to_string(), pieces.clone()));
        pieces
    }
}

/// Blanks, which the braces of a value in a template may hold around it.
const BLANKS: [char; 4] = [' ', '\t', '\n', '\r'];

/// What a value of a template may be, as an error says it.
const TAKES_TEXT: &str = "a template takes text: a `string`, or a value `into<string>()` casts, an `int`, a `float`, an \
     `amount`, a `uuid` or a `duration`";

/// The forms of a kept template, as an error says them.
const KEPT_FORMS: &str = "a kept template is a parameter or a global, written `$$params.NAME`, `$$globals.NAME` or \
     `$$parent.params.NAME`: the text of an event is never read as a template";

/// That nothing follows a template, as an error says it.
const NOTHING_FOLLOWS: &str = "nothing follows a template, no method and no cast: a template is a `string` as it stands";

impl Template {
    /// Reads `text`, a value written without braces or one taken out of
    /// them, as `shown` is written, where it is a template: one that
    /// starts with `$"`, or with `$$` and a letter or a `{`. `None` for
    /// any other.
    pub(super) fn read(shown: &str, text: &str) -> Option<Result<Template, String>> {
        if let Some(quoted) = text.strip_prefix('$').filter(|rest| rest.starts_with('"')) {
            return Some(Template::read_written(shown, quoted));
        }
        let kept = text.strip_prefix("$$")?;
        if kept.starts_with('{') {
            let form = match control::braced_end(&text[1..]) {
                Some(close) => format!("`${{${}}}`", text[3..close + 1].trim_matches(BLANKS)),
                None => "`${$params.NAME}`".to_string(),
            };
            return Some(Err(format!(
                "`{shown}` is no value: a kept template in braces is written {form}, with the second `$` inside them"
            )));
        }
        match kept.chars().next() {
            Some(letter) if letter.is_alphabetic() => Some(Template::read_kept(shown, kept)),
            _ => None,
        }
    }

    /// Reads a written template from its opening double quote on.
    fn read_written(shown: &str, quoted: &str) -> Result<Template, String> {
        let Some(close) = control::quoted_end(quoted) else {
            return Err(format!(
                "`{shown}`: a template is closed with a double quote, as `$\"Hello, ${{ev.sender.name}}!\"`"
            ));
        };
        if close + 1 != quoted.len() {
            return Err(format!("`{shown}`: {NOTHING_FOLLOWS}"));
        }
        cut(&unescape(&quoted[1..close]))
            .map(Template::Written)
            .map_err(|reason| format!("`{shown}`: {reason}"))
    }

    /// Reads a kept template from after its `$$` on: a variable, with
    /// nothing after its name.
    fn read_kept(shown: &str, kept: &str) -> Result<Template, String> {
        let var = format!("${kept}");
        let Some((home, rest)) = VAR_HOMES
            .into_iter()
            .find_map(|home| Some((home, var.strip_prefix(home.root())?.strip_prefix('.')?)))
        else {
            return Err(format!("`{shown}` is no value: {KEPT_FORMS}"));
        };
        let steps = path_steps(rest);
        let (name, after) = steps.split_first().expect("one step at least");
        if !vars::is_name(name) {
            return Err(format!("`{shown}` is no value: {KEPT_FORMS}"));
        }
        if !after.is_empty() {
            return Err(format!("`{shown}`: {NOTHING_FOLLOWS}"));
        }
        Ok(Template::Var {
            home,
            name: name.to_string(),
            cut: Cut::default(),
        })
    }

    /// The type of the template in a handler for `event`: a `string`,
    /// where every value of it is text or casts into it. A kept template
    /// has a variable that is a `string`, and the text it holds now reads
    /// so; one without a value passes.
    pub(super) fn ty(&self, event: &EventDef, scope: Scope) -> Result<Type, String> {
        match self {
            Template::Written(pieces) => check(pieces, event, scope).map(|()| Type::String),
            Template::Var { home, name, cut } => {
                let shown = self.to_string();
                let var = scope.var(*home, name).map_err(|reason| format!("`{shown}`: {reason}"))?;
                if var.ty() != Type::String {
                    return Err(format!(
                        "`{shown}`: `{}.{name}` is {}, and the variable of a kept template is a `string`",
                        home.root(),
                        super::a_type(var.ty())
                    ));
                }
                // The text it holds reads no local: it is read where no
                // block is around it.
                let held = Scope {
                    locals: Locals::Refused,
                    ..scope
                };
                if let Some(Value::Text(text)) = var.value() {
                    cut.pieces(text)
                        .and_then(|pieces| check(&pieces, event, held))
                        .map_err(|reason| format!("`{shown}` holds `{text}`, which does not read as a template: {reason}"))?;
                }
                Ok(Type::String)
            }
        }
    }

    /// Reads the template in an event: the text with each value put in,
    /// the first lookup a value needs, or null where a value is. A kept
    /// template whose text does not read is null, with a line in the
    /// operator log, once for the event.
    pub(super) fn value_in(&self, values: &Values, view: &dyn View, scope: Scope) -> Read {
        match self {
            Template::Written(pieces) => read(pieces, values, view, scope),
            Template::Var { home, name, cut } => {
                let Some(Value::Text(text)) = scope.var(*home, name).ok().and_then(|var| var.value()) else {
                    return Read::Value(Value::Absent);
                };
                let shown = self.to_string();
                let held = Scope {
                    locals: Locals::Refused,
                    ..scope
                };
                let read_as = cut.pieces(text).and_then(|pieces| {
                    check(&pieces, scope.event, held)?;
                    Ok(pieces)
                });
                match read_as {
                    Ok(pieces) => read(&pieces, values, view, held),
                    Err(reason) => {
                        let line = format!(
                            "handler {}: `{shown}` holds `{text}`, which does not read as a template: {reason}",
                            scope.handler
                        );
                        if values.faults.borrow_mut().insert(line.clone()) {
                            scope.log.borrow_mut().push(line);
                        }
                        Read::Value(Value::Absent)
                    }
                }
            }
        }
    }

    /// Whether it reads the variable `name` of `home`: as a value of it,
    /// or as the variable it is kept in.
    pub(super) fn reads(&self, home: Home, name: &str) -> bool {
        match self {
            Template::Written(pieces) => pieces
                .iter()
                .any(|piece| matches!(piece, Piece::Value(word) if word.reads(home, name))),
            Template::Var { home: at, name: named, .. } => *at == home && named == name,
        }
    }

    /// The values written in it.
    pub(super) fn words(&self) -> impl Iterator<Item = &Word> {
        let pieces = match self {
            Template::Written(pieces) => pieces.as_slice(),
            Template::Var { .. } => &[],
        };
        pieces.iter().filter_map(|piece| match piece {
            Piece::Value(word) => Some(word),
            Piece::Text(_) => None,
        })
    }
}

/// Cuts TEXT into pieces: `${` starts a value that goes to the `}` that
/// ends it, `\$` is a `$` as text, and anything else is text as it is.
/// The error does not name the template, which its reader does.
fn cut(text: &str) -> Result<Vec<Piece>, String> {
    let mut pieces = Vec::new();
    let mut plain = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("\\$") {
            plain.push('$');
            rest = after;
            continue;
        }
        if !rest.starts_with("${") {
            plain.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        }
        let Some(close) = control::braced_end(rest) else {
            return Err(
                "the braces of a value are closed with `}`, as `${ev.sender.name}`, and `\\$` writes a `$` as text, as \
                 `\\${5}`"
                    .to_string(),
            );
        };
        let value = format!("${{{}}}", rest[2..close].trim_matches(BLANKS));
        let word = Word::read(&value)?;
        if matches!(word, Word::Literal(_)) {
            return Err(no_value(&value));
        }
        if word.holds_template() {
            return Err(format!("`{value}`: a value of a template holds no template"));
        }
        if !plain.is_empty() {
            pieces.push(Piece::Text(std::mem::take(&mut plain)));
        }
        pieces.push(Piece::Value(word));
        rest = &rest[close + 1..];
    }
    if !plain.is_empty() {
        pieces.push(Piece::Text(plain));
    }
    Ok(pieces)
}

/// Checks the values of a template for a handler for `event`: each is of
/// a type the handler's event and variables give it, and that type is a
/// `string` or casts into one.
fn check(pieces: &[Piece], event: &EventDef, scope: Scope) -> Result<(), String> {
    for piece in pieces {
        let Piece::Value(word) = piece else {
            continue;
        };
        let ty = word.ty(event, scope)?;
        let read_as = ty.read_as();
        if !read_as.fits(Type::String) && events::cast_of(read_as, Type::String).is_err() {
            return Err(format!(
                "`{}` is {}, and {TAKES_TEXT}, as `${{ev.sender.name}}`",
                Braced(word),
                super::a_type(ty)
            ));
        }
    }
    Ok(())
}

/// Reads the pieces left to right: a value as `into<string>()` gives it.
/// The first lookup a value needs is the template's, and a value that is
/// null makes it null.
fn read(pieces: &[Piece], values: &Values, view: &dyn View, scope: Scope) -> Read {
    let mut text = String::new();
    for piece in pieces {
        let word = match piece {
            Piece::Text(plain) => {
                text.push_str(plain);
                continue;
            }
            Piece::Value(word) => word,
        };
        match word.value_in(values, view, scope) {
            Read::Value(Value::Text(part)) => text.push_str(&part),
            Read::Value(value) => match value.cast(Type::String) {
                Value::Text(part) => text.push_str(&part),
                _ => return Read::Value(Value::Absent),
            },
            other => return other,
        }
    }
    Read::Value(Value::Text(text))
}

/// A value of a template as it is written in it: in braces, without its
/// `$`, with `\"` and `\\` for the double quotes and backslashes of its
/// arguments.
struct Braced<'a>(&'a Word);

impl fmt::Display for Braced<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let bare = super::Bare(self.0).to_string();
        let bare = bare.strip_prefix('$').unwrap_or(&bare);
        write!(f, "${{{}}}", bare.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

/// A template as it reads again: `$"TEXT"` with `\\`, `\"` and, before a
/// `{`, `\$` in its text and each value in braces; a kept one as `$$` and
/// its variable.
impl fmt::Display for Template {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let pieces = match self {
            Template::Var { home, name, .. } => return write!(f, "${}.{name}", home.root()),
            Template::Written(pieces) => pieces,
        };
        f.write_str("$\"")?;
        for piece in pieces {
            match piece {
                Piece::Value(word) => write!(f, "{}", Braced(word))?,
                Piece::Text(text) => {
                    let mut chars = text.chars().peekable();
                    while let Some(c) = chars.next() {
                        match c {
                            '\\' => f.write_str("\\\\")?,
                            '"' => f.write_str("\\\"")?,
                            '$' if chars.peek() == Some(&'{') => f.write_str("\\$")?,
                            c => write!(f, "{c}")?,
                        }
                    }
                }
            }
        }
        f.write_str("\"")
    }
}
