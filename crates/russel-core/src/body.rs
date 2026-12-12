//! Blocks: the body of a handler, which a line `handler NAME action`
//! opens; a `with` block, which a line `with WORDS...` opens and whose
//! words lines that start with dots repeat; an `if` block, which a line
//! `if CONDITION` opens and whose branches `elif CONDITION` and `else`
//! start; a `for` block, which a line `for NAME in VALUE` opens; and a
//! sub block, which a line `sub NAME PARAM...` opens outside
//! every block. `end` closes the innermost block, `end action` the
//! innermost body, `end with` the innermost `with` block, `end if` the
//! innermost `if` block, `end for` the innermost `for` block and `end
//! sub` the innermost sub block, each with
//! every block opened inside it, and the blocks still open at the end of
//! what is read close there. A body and a sub are scopes of their own: the
//! dots in one count only the `with` blocks opened in it; an `if` block is
//! no scope. This module reads where blocks open and close and what the
//! dots stand for; what a line of a body may be, the handlers say, through
//! a `StepCheck` the program hands to whoever checks lines as they come.

use crate::control::{quoted, split, MAX_COMMAND};
use std::sync::Arc;

/// Why `handler NAME action -` is refused where the body follows its
/// opening line.
pub const DASH_FORM: &str = "`handler NAME action -` takes the whole body at once, and only as a command of its own: \
     from standard input with `rslbot ctl`, from the field of the web console, or from the next message over XMPP; \
     in a script and inside a body, the body follows the line `handler NAME action` and ends with `end`";

/// Why `sub NAME PARAM... -` is refused where the body follows its
/// opening line.
pub const SUB_DASH_FORM: &str = "`sub NAME PARAM... -` takes the whole body at once, and only as a command of its own: \
     from standard input with `rslbot ctl`, from the field of the web console, or from the next message over XMPP; \
     in a script, the body follows the line `sub NAME PARAM...` and ends with `end sub`";

/// The words that close a block, as an error names them.
const END_FORMS: &str = "a block closes with `end`, `end action`, `end with`, `end if`, `end for` or `end sub`";

/// The form of a line that opens a `for` block.
pub const FOR_FORM: &str = "a `for` block opens with `for NAME in VALUE`: the loop variable's name, the word `in`, and \
     a list, a set, a list the bot keeps or a list of values of the event, as `for av in $nearby.avatars`";

/// Why `return` is refused outside every body and block.
pub const RETURN_OUTSIDE: &str =
    "`return` ends a body or a block: it stands in the action of a handler, in a sub, or in an `if` or `for` block";

/// Why `local` is refused outside every block but in the startup script.
pub const LOCAL_OUTSIDE: &str = "a local lives in a body or a block, and ends with it: write `local` in the action of a \
     handler, in a sub, or in an `if` or `for` block; at the top of the startup script a local lives until the script \
     ends";

/// The longest name of a variable.
const MAX_VAR_NAME: usize = 32;

/// Whether `name` is made as a variable's name is: 1 to 32 letters, digits
/// and `_`.
pub fn is_var_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= MAX_VAR_NAME && name.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// The lines that open a block, as an error names them.
const OPEN_FORMS: &str =
    "a block opens with `handler NAME action`, `with WORDS...`, `if CONDITION`, `for NAME in VALUE` or `sub NAME PARAM...`";

/// The word an action names the handler whose action it is by.
const THIS: &str = "this";
/// The word an action names the handler that one depends on by.
const PARENT: &str = "parent";

/// Checks the words of one line of a body: whether an action of the
/// handler named first may have it as a command, or, for the words
/// `handler OTHER action`, whether it may open a block for `OTHER`. The
/// words `if CONDITION...` and `elif CONDITION...` ask whether the
/// condition reads. The name is empty where the line stands in a sub or
/// in an `if` block outside every body, which have no handler.
pub type StepCheck = Arc<dyn Fn(&str, &[String]) -> Result<(), String> + Send + Sync>;

/// Which blocks a line that closes closes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Close {
    /// `end`: the innermost block, whatever it is.
    Any,
    /// `end action`: the innermost body.
    Action,
    /// `end with`: the innermost `with` block.
    With,
    /// `end if`: the innermost `if` block.
    If,
    /// `end sub`: the innermost sub block.
    Sub,
    /// `end for`: the innermost `for` block.
    For,
}

/// A line that starts a branch of an `if` block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Branch {
    Elif,
    Else,
}

/// What a line is, from its words, the dots expanded.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// A command.
    Command,
    /// `handler NAME action`, or `try` in front of it inside a body: it
    /// opens a body for NAME, as it is written.
    Opens(String),
    /// `if CONDITION...`: it opens an `if` block.
    OpensIf,
    /// `for NAME in VALUE`: it opens a `for` block.
    OpensFor,
    /// `sub NAME PARAM...`: it opens a sub block for NAME.
    OpensSub(String),
    /// `elif CONDITION...` or `else`.
    Branch(Branch),
    /// `end`, `end action`, `end with`, `end if`, `end for` or `end sub`.
    Closes(Close),
}

/// Whether a word reads as a parameter of a sub, `NAME:TYPE`: a word
/// with a `:` in it and no blank.
pub fn is_param(word: &str) -> bool {
    word.split_once(':').is_some_and(|(name, ty)| !name.is_empty() && !ty.is_empty()) && !word.contains([' ', '\t'])
}

/// What a line is, from its words. `in_body` says whether it stands
/// inside a body, where `try` may stand in front of an opening line, or
/// at the top of a script.
pub fn kind(words: &[String], in_body: bool) -> Result<Kind, String> {
    let texts: Vec<&str> = words.iter().map(String::as_str).collect();
    // `try` and `spawn` stand in front of a command, and no block.
    let first = texts
        .iter()
        .position(|word| *word != "try" && *word != "spawn")
        .unwrap_or(texts.len());
    if first > 0 && texts.get(first) == Some(&"return") {
        return Err("`return` is neither tried nor spawned: it ends the body or the block it stands in".to_string());
    }
    if first > 0 && matches!(texts.get(first), Some(&("if" | "elif" | "else" | "sub" | "for"))) {
        return Err(format!(
            "`{}` is a block, and a block is neither tried nor spawned: `try` and `spawn` stand in front of a command",
            texts[first]
        ));
    }
    let opened = match texts[..] {
        ["end"] => return Ok(Kind::Closes(Close::Any)),
        ["end", "action"] => return Ok(Kind::Closes(Close::Action)),
        ["end", "with"] => return Ok(Kind::Closes(Close::With)),
        ["end", "if"] => return Ok(Kind::Closes(Close::If)),
        ["end", "sub"] => return Ok(Kind::Closes(Close::Sub)),
        ["end", "for"] => return Ok(Kind::Closes(Close::For)),
        ["end", ..] => return Err(format!("`{}` closes no block: {END_FORMS}", texts.join(" "))),
        ["if"] => return Err("`if` takes a condition: `if CONDITION`, written as a filter expression".to_string()),
        ["if", ..] => return Ok(Kind::OpensIf),
        ["for", name, "in", _] if is_var_name(name) => return Ok(Kind::OpensFor),
        ["for", name, "in", _] => {
            return Err(format!(
                "`{name}` is no name for the loop variable: a name is 1 to {MAX_VAR_NAME} letters, digits and `_`"
            ))
        }
        ["for", ..] => return Err(FOR_FORM.to_string()),
        ["return"] => return Ok(Kind::Command),
        ["return", ..] => {
            return Err("`return` gives back no value: it ends the body or the block it stands in, and takes no word".to_string())
        }
        ["elif"] => return Err("`elif` takes a condition: `elif CONDITION`, written as a filter expression".to_string()),
        ["elif", ..] => return Ok(Kind::Branch(Branch::Elif)),
        ["else"] => return Ok(Kind::Branch(Branch::Else)),
        ["else", "if", ..] => return Err("`else if` is written `elif`: `elif CONDITION` starts a branch with a condition".to_string()),
        ["else", ..] => {
            return Err("`else` takes no words: it starts the last branch, and `elif CONDITION` one with a condition".to_string())
        }
        ["sub", name, ref rest @ ..] if name != "list" && rest.iter().all(|word| is_param(word)) => {
            // `sub NAME show` and `sub NAME delete` are commands, and so
            // is `sub NAME PARAM... BODY`.
            return Ok(Kind::OpensSub(name.to_string()));
        }
        ["sub", _, ref rest @ .., "-"] if rest.iter().all(|word| is_param(word)) => return Err(SUB_DASH_FORM.to_string()),
        ["try", ref rest @ ..] if in_body => rest,
        ref all => all,
    };
    match opened {
        ["handler", name, "action"] => Ok(Kind::Opens(name.to_string())),
        ["handler", _, "action", "-"] => Err(DASH_FORM.to_string()),
        ["spawn", "handler", _, "action"] | ["spawn", "handler", _, "action", "-"] => {
            Err("a block is not spawned: `spawn` stands in front of a command, and `handler NAME action` opens a body".to_string())
        }
        _ => Ok(Kind::Command),
    }
}

/// The handler a block opened with `word` is for, inside the block of
/// `inner`: `this` is `inner`, and `parent` the handler `inner` depends
/// on, where it depends on one.
pub fn resolve(word: &str, inner: &str) -> String {
    match word {
        THIS => inner.to_string(),
        PARENT => match inner.split_once(':') {
            Some((parent, _)) => parent.to_string(),
            None => word.to_string(),
        },
        named => named.to_string(),
    }
}

/// The words of a command written out, each in double quotes where it
/// has to be to be read again as one word.
pub fn written(words: &[String]) -> String {
    words.iter().map(|word| quoted(word)).collect::<Vec<_>>().join(" ")
}

/// A block that is open.
#[derive(Debug, Clone, PartialEq)]
enum Frame {
    /// A `with` block, with its own words.
    With(Vec<String>),
    /// A body, with the handler it is the body of.
    Body(String),
    /// An `if` block, and whether its `else` came.
    If { has_else: bool },
    /// A sub block, with the sub's name.
    Sub(String),
    /// A `for` block.
    For,
}

impl Frame {
    /// Whether the dots inside it count only the `with` blocks opened in
    /// it.
    fn is_scope(&self) -> bool {
        matches!(self, Frame::Body(_) | Frame::Sub(_))
    }
}

/// The outer block being read: the words that opened it, the condition of
/// an `if` block, its lines, the line that opened it as it was written,
/// and where its frame stands.
#[derive(Debug, Clone, PartialEq)]
struct Pending {
    head: Vec<String>,
    /// The condition of an `if` block, as it was written: the first line
    /// of the block's text.
    condition: Option<String>,
    lines: Vec<String>,
    text: String,
    at: usize,
}

impl Pending {
    /// The command of the block: its opening words and the text as their
    /// last.
    fn command(self) -> Vec<String> {
        let mut command = self.head;
        let lines: Vec<String> = self.condition.into_iter().chain(self.lines).collect();
        command.push(lines.join("\n"));
        command
    }
}

/// What a line did.
#[derive(Debug, Clone, PartialEq)]
pub enum Read {
    /// Nothing: a blank line or a comment.
    Nothing,
    /// A command outside every block but `with` blocks, its dots expanded.
    Command(Vec<String>),
    /// A command of a block, kept as a line of it: its words with the dots
    /// expanded, and the handler of the innermost body it is in, empty in
    /// a sub or in an `if` block outside every body.
    Line { words: Vec<String>, handler: String },
    /// A `with` line opened a block.
    With,
    /// A line opened a body: its words with the dots expanded, and the
    /// handler of the block it stands in, if it stands in one, empty in a
    /// sub or in an `if` block outside every body.
    Opened { words: Vec<String>, around: Option<String> },
    /// An `if` or a `sub` line opened a block: its words with the dots
    /// expanded, and as for `Opened` the handler of the block it stands in.
    Block { words: Vec<String>, around: Option<String> },
    /// An `elif` or an `else` line started a branch: its words, and as for
    /// `Line` the handler, none where the `if` block is the one the reader
    /// started in.
    Branch { words: Vec<String>, around: Option<String> },
    /// A line closed blocks; when the outer block was among them, the
    /// command it is: its opening words and the block's text as their
    /// last.
    Closed(Option<Vec<String>>),
}

/// The blocks that are open while lines are read, the outer one first.
#[derive(Debug, Clone, PartialEq)]
pub struct Reader {
    frames: Vec<Frame>,
    /// Lines are read inside a body that opened elsewhere: the reader of
    /// a body's text, or of the lines of one being written.
    in_body: bool,
    pending: Option<Pending>,
    /// The `with` lines open outside every block, as they were written.
    outer: Vec<String>,
    /// How many frames the lines cannot close: the `if` block whose
    /// branches `in_branches` reads.
    floor: usize,
    /// The lines are those of the startup script, whose top takes `local`.
    script: bool,
}

impl Default for Reader {
    fn default() -> Self {
        Reader::new()
    }
}

impl Reader {
    /// Lines at the top of a script, where no block is open.
    pub fn new() -> Reader {
        Reader {
            frames: Vec::new(),
            in_body: false,
            pending: None,
            outer: Vec::new(),
            floor: 0,
            script: false,
        }
    }

    /// Lines at the top of the startup script: as `new`, and `local`
    /// declares a local of the script there.
    pub fn script() -> Reader {
        Reader {
            script: true,
            ..Reader::new()
        }
    }

    /// The lines of a body's text: what dots count and what `try` may
    /// open is as inside a body.
    pub fn in_body() -> Reader {
        Reader {
            in_body: true,
            ..Reader::new()
        }
    }

    /// The lines of an `if` block's text after its condition: inside a
    /// body, with its `elif` and `else` lines given as `Read::Branch` with
    /// no handler.
    pub fn in_branches() -> Reader {
        Reader {
            frames: vec![Frame::If { has_else: false }],
            in_body: true,
            floor: 1,
            ..Reader::new()
        }
    }

    /// The lines of the block that `words`, a line `handler NAME action`
    /// or `sub NAME PARAM...`, opens, after that line: the line that
    /// closes the block gives its command.
    pub fn opened_by(words: &[String]) -> Result<Reader, String> {
        let mut reader = Reader::new();
        match reader.feed(&written(words))? {
            Read::Opened { .. } | Read::Block { .. } => Ok(reader),
            _ => Err(format!("`{}` opens no block", written(words))),
        }
    }

    /// The lines of the body of `handler`, after its opening line: the
    /// line that closes that body gives its command.
    pub fn body_of(handler: &str) -> Reader {
        let words = ["handler", handler, "action"].map(str::to_string);
        Reader::opened_by(&words).unwrap_or_else(|_| Reader {
            frames: vec![Frame::Body(handler.to_string())],
            in_body: false,
            pending: Some(Pending {
                head: words.to_vec(),
                condition: None,
                lines: Vec::new(),
                text: format!("handler {} action", quoted(handler)),
                at: 0,
            }),
            outer: Vec::new(),
            floor: 0,
            script: false,
        })
    }

    /// How many blocks are open.
    pub fn depth(&self) -> usize {
        self.frames.len()
    }

    /// The handler of the innermost open body, if one is open inside the
    /// innermost sub.
    pub fn inner_body(&self) -> Option<&str> {
        self.frames.iter().rev().find_map(|frame| match frame {
            Frame::Body(handler) => Some(Some(handler.as_str())),
            Frame::Sub(_) => Some(None),
            _ => None,
        })?
    }

    /// The handler of the outer open body, if one is open.
    pub fn outer_body(&self) -> Option<&str> {
        self.frames.iter().find_map(|frame| match frame {
            Frame::Body(handler) => Some(handler.as_str()),
            _ => None,
        })
    }

    /// The line that opened the outer block, as it was written, while one
    /// is open: `handler NAME action`, `sub NAME PARAM...` or `if ...`.
    pub fn outer_block(&self) -> Option<&str> {
        self.pending.as_ref().map(|pending| pending.text.as_str())
    }

    /// The handler the lines of the innermost scope are checked for:
    /// that of the innermost body, or none in a sub or in an `if` block
    /// outside every body.
    fn handler(&self) -> String {
        self.inner_body().unwrap_or_default().to_string()
    }

    /// The prompt for the next line: a `>` for each open block, or
    /// nothing while none is open.
    pub fn prompt(&self) -> String {
        ">".repeat(self.depth())
    }

    /// The lines of the outer block read so far, as they were written.
    pub fn body(&self) -> String {
        self.pending.as_ref().map(|pending| pending.lines.join("\n")).unwrap_or_default()
    }

    /// The lines that, read again by a new reader, open the blocks that
    /// are open: the `with` lines open outside every block, and the line
    /// that opened the outer block with the lines of it read so far.
    pub fn open_lines(&self) -> Vec<String> {
        let mut lines = self.outer.clone();
        if let Some(pending) = &self.pending {
            lines.push(pending.text.clone());
            lines.extend(pending.lines.iter().cloned());
        }
        lines
    }

    /// How many of `open_lines` open a block outside every block: the
    /// outer `with` lines and the line that opened the outer block.
    pub fn heads(&self) -> usize {
        self.outer.len() + usize::from(self.pending.is_some())
    }

    /// Whether a body or a sub is being read.
    pub fn in_a_body(&self) -> bool {
        self.in_body || self.frames.iter().any(Frame::is_scope)
    }

    /// The `with` blocks the dots of the next line count: those opened
    /// since the innermost body or sub.
    fn scope(&self) -> Vec<&[String]> {
        let start = self.frames.iter().rposition(Frame::is_scope).map_or(0, |at| at + 1);
        self.frames[start..]
            .iter()
            .filter_map(|frame| match frame {
                Frame::With(words) => Some(words.as_slice()),
                _ => None,
            })
            .collect()
    }

    /// The words of a line with its dots expanded: `try` or `spawn` may
    /// stand in front of them.
    fn expand(&self, words: Vec<String>) -> Result<Vec<String>, String> {
        let at = words.iter().position(|word| word != "try" && word != "spawn").filter(|at| *at <= 2);
        let Some(at) = at.filter(|at| is_dots(&words[*at])) else {
            return Ok(words);
        };
        let count = words[at].len();
        let scope = self.scope();
        if count > scope.len() {
            let place = if self.in_a_body() { " in the body" } else { "" };
            let open = match scope.len() {
                0 => format!("no `with` block is open{place}"),
                1 => format!("1 `with` block is open{place}"),
                n => format!("{n} `with` blocks are open{place}"),
            };
            let hint = if self.in_a_body() && scope.is_empty() {
                ": a body counts only the `with` blocks opened in it"
            } else {
                ""
            };
            return Err(format!(
                "`{}` stands for the words of {count} `with` blocks, and {open}{hint}",
                words[at]
            ));
        }
        let mut expanded = words[..at].to_vec();
        for level in &scope[..count] {
            expanded.extend(level.iter().cloned());
        }
        expanded.extend(words[at + 1..].iter().cloned());
        if request_length(&expanded) > MAX_COMMAND {
            return Err(format!("the command the dots stand for is longer than {MAX_COMMAND} bytes"));
        }
        Ok(expanded)
    }

    /// Takes one command as it is written. A command that is refused
    /// changes nothing.
    pub fn feed(&mut self, text: &str) -> Result<Read, String> {
        let words = split(text)?;
        if words.is_empty() {
            return Ok(Read::Nothing);
        }
        let mut next = self.clone();
        let read = next.take(text.trim_matches([' ', '\t', '\r', '\n']), words)?;
        *self = next;
        Ok(read)
    }

    /// Opens a block whose frame is `frame`: the outer one, when no block
    /// is open, waits for its command.
    fn open(&mut self, frame: Frame, head: Vec<String>, condition: Option<String>, text: &str) {
        if self.pending.is_none() {
            self.pending = Some(Pending {
                head,
                condition,
                lines: Vec::new(),
                text: text.to_string(),
                at: self.frames.len(),
            });
        }
        self.frames.push(frame);
    }

    fn take(&mut self, text: &str, words: Vec<String>) -> Result<Read, String> {
        // Whether the line stands in a block that is being read, and so is
        // one of its lines.
        let inside = self.pending.is_some();
        // The handler of the block a line opened stands in.
        let around = |reader: &Reader| inside.then(|| reader.handler());
        let read = match words.iter().position(|word| word != "try" && word != "spawn") {
            Some(at) if words[at] == "with" => {
                if at > 0 {
                    return Err(format!(
                        "`{}` stands in front of no `with`: `with` opens a block and carries out nothing",
                        words[0]
                    ));
                }
                if words.len() == 1 {
                    return Err("`with` takes the words the lines after it repeat: `with WORDS...`".to_string());
                }
                self.frames.push(Frame::With(words[1..].to_vec()));
                if !inside {
                    self.outer.push(text.to_string());
                }
                Read::With
            }
            _ => {
                let words = self.expand(words)?;
                let in_body = self.in_body || inside;
                match kind(&words, in_body)? {
                    Kind::Command => match inside {
                        true => Read::Line {
                            handler: self.handler(),
                            words,
                        },
                        false => {
                            let at = words.iter().position(|word| word != "try" && word != "spawn");
                            match at.map(|at| words[at].as_str()) {
                                Some("return") if !in_body => return Err(RETURN_OUTSIDE.to_string()),
                                Some("local") if !in_body && !self.script => return Err(LOCAL_OUTSIDE.to_string()),
                                _ => {}
                            }
                            Read::Command(words)
                        }
                    },
                    Kind::Opens(word) => {
                        let around = around(self);
                        let handler = match self.inner_body() {
                            Some(inner) => resolve(&word, inner),
                            None => word,
                        };
                        self.open(Frame::Body(handler), words.clone(), None, text);
                        Read::Opened { words, around }
                    }
                    Kind::OpensIf => {
                        let around = around(self);
                        let condition = text.trim_start().strip_prefix("if").unwrap_or(text).trim().to_string();
                        self.open(Frame::If { has_else: false }, vec!["if".to_string()], Some(condition), text);
                        Read::Block { words, around }
                    }
                    Kind::OpensFor => {
                        let around = around(self);
                        let head = text.trim_start().strip_prefix("for").unwrap_or(text).trim().to_string();
                        self.open(Frame::For, vec!["for".to_string()], Some(head), text);
                        Read::Block { words, around }
                    }
                    Kind::OpensSub(name) => {
                        if self.in_a_body() || self.frames.iter().any(|frame| !matches!(frame, Frame::With(_))) {
                            return Err(format!(
                                "`sub {name}`: `sub` stands in a block here, and a sub is defined outside every \
                                 block: `sub NAME PARAM...` stands at the top of a script or at the prompt"
                            ));
                        }
                        self.open(Frame::Sub(name), words.clone(), None, text);
                        Read::Block { words, around: None }
                    }
                    Kind::Branch(branch) => {
                        self.branch(branch)?;
                        Read::Branch {
                            around: self.pending.is_some().then(|| self.handler()),
                            words,
                        }
                    }
                    Kind::Closes(close) => match self.close(close)? {
                        Some(command) => return Ok(Read::Closed(Some(command))),
                        None => Read::Closed(None),
                    },
                }
            }
        };
        if inside {
            if let Some(pending) = self.pending.as_mut() {
                pending.lines.push(text.to_string());
            }
        }
        Ok(read)
    }

    /// Starts a branch of the innermost `if` block: the `with` blocks of
    /// the branch before it close.
    fn branch(&mut self, branch: Branch) -> Result<(), String> {
        let word = match branch {
            Branch::Elif => "elif",
            Branch::Else => "else",
        };
        let at = self.frames.iter().rposition(|frame| !matches!(frame, Frame::With(_)));
        let Some(at) = at.filter(|at| matches!(self.frames[*at], Frame::If { .. })) else {
            return Err(format!(
                "`{word}` stands in an `if` block, and no `if` block is open{}",
                if self.frames.iter().any(|frame| matches!(frame, Frame::If { .. })) {
                    " in the block it stands in"
                } else {
                    ""
                }
            ));
        };
        if let Frame::If { has_else: true } = self.frames[at] {
            return Err(format!(
                "`{word}` comes after `else`, and `else` is the last branch of an `if` block"
            ));
        }
        self.truncate(at + 1);
        self.frames[at] = Frame::If {
            has_else: branch == Branch::Else,
        };
        Ok(())
    }

    /// Closes the frames from `at` on, and the outer `with` lines among
    /// them.
    fn truncate(&mut self, at: usize) {
        let below = self.pending.as_ref().map_or(at, |pending| pending.at.min(at));
        let outer = self.frames[..below].iter().filter(|frame| matches!(frame, Frame::With(_))).count();
        self.frames.truncate(at);
        self.outer.truncate(outer);
    }

    /// Closes the blocks `close` says, and gives the command of the outer
    /// block when that is among them.
    fn close(&mut self, close: Close) -> Result<Option<Vec<String>>, String> {
        let at = match close {
            Close::Any => self.frames.len().checked_sub(1),
            Close::Action => self.frames.iter().rposition(|frame| matches!(frame, Frame::Body(_))),
            Close::With => self.frames.iter().rposition(|frame| matches!(frame, Frame::With(_))),
            Close::If => self.frames.iter().rposition(|frame| matches!(frame, Frame::If { .. })),
            Close::Sub => self.frames.iter().rposition(|frame| matches!(frame, Frame::Sub(_))),
            Close::For => self.frames.iter().rposition(|frame| matches!(frame, Frame::For)),
        };
        let Some(at) = at.filter(|at| *at >= self.floor) else {
            return Err(match close {
                Close::Any if self.floor > 0 => {
                    "`end` closes a block, and no block is open in the `if` block: its text ends where it closes".to_string()
                }
                Close::Any => format!("`end` closes a block, and no block is open: {OPEN_FORMS}"),
                Close::Action => "`end action` closes a body, and no body block is open".to_string(),
                Close::With => "`end with` closes a `with` block, and no `with` block is open".to_string(),
                Close::If => "`end if` closes an `if` block, and no `if` block is open".to_string(),
                Close::Sub => "`end sub` closes a sub block, and no sub block is open".to_string(),
                Close::For => "`end for` closes a `for` block, and no `for` block is open".to_string(),
            });
        };
        self.truncate(at);
        Ok(self.settle())
    }

    /// The command of the outer block, once it is closed.
    fn settle(&mut self) -> Option<Vec<String>> {
        match &self.pending {
            Some(pending) if self.frames.len() <= pending.at => self.pending.take().map(Pending::command),
            _ => None,
        }
    }

    /// Closes every block still open, at the end of what is read: gives
    /// the command of the outer block when one was open.
    pub fn finish(&mut self) -> Option<Vec<String>> {
        self.frames.clear();
        self.outer.clear();
        self.settle()
    }
}

/// Whether a word is dots and nothing else.
fn is_dots(word: &str) -> bool {
    !word.is_empty() && word.chars().all(|ch| ch == '.')
}

/// How long a command is as a line of the control socket.
fn request_length(words: &[String]) -> usize {
    crate::control::request_line(words).len()
}

/// What a line did to the block being written.
#[derive(Debug, Clone, PartialEq)]
pub enum Fed {
    /// A command of the innermost block, a branch line, or nothing.
    Line,
    /// It opened a nested block; the depth is now this.
    Opened(usize),
    /// It closed a nested block; the depth is now this.
    Closed(usize),
    /// It closed the outer block.
    Done,
}

/// Checks the lines of a block one by one, as they are entered, and keeps
/// those it took.
pub struct LineChecker {
    handler: String,
    opening: String,
    reader: Reader,
    check: StepCheck,
    body: Option<String>,
}

impl LineChecker {
    /// The body of the handler `handler` is to be written.
    pub fn new(handler: &str, check: StepCheck) -> LineChecker {
        LineChecker {
            handler: handler.to_string(),
            opening: format!("handler {} action", quoted(handler)),
            reader: Reader::body_of(handler),
            check,
            body: None,
        }
    }

    /// The block `words` open is to be written: `handler NAME action` or
    /// `sub NAME PARAM...`.
    pub fn for_block(words: &[String], check: StepCheck) -> Result<LineChecker, String> {
        let reader = Reader::opened_by(words)?;
        Ok(LineChecker {
            handler: reader.handler(),
            opening: written(words),
            reader,
            check,
            body: None,
        })
    }

    /// The handler whose body it is; empty for a sub.
    pub fn handler(&self) -> &str {
        &self.handler
    }

    /// The line that opened the block, written out.
    pub fn opening(&self) -> &str {
        &self.opening
    }

    /// How many blocks are open: 1 in the outer one, and one more for
    /// each block open inside it, a `with` block among them.
    pub fn depth(&self) -> usize {
        self.reader.depth()
    }

    /// The prompt for the next line: a `>` for each open block.
    pub fn prompt(&self) -> String {
        ">".repeat(self.depth().max(1))
    }

    /// Whether the outer block is closed.
    pub fn done(&self) -> bool {
        self.body.is_some()
    }

    /// The lines taken, as they were written, without the line that
    /// closed the outer block.
    pub fn body(&self) -> String {
        self.body.clone().unwrap_or_else(|| self.reader.body())
    }

    /// Closes every block still open, as the end of the input does, and
    /// gives the body.
    pub fn finish(&mut self) -> String {
        if self.body.is_none() {
            let body = self.reader.finish().and_then(|mut command| command.pop()).unwrap_or_default();
            self.body = Some(body);
        }
        self.body()
    }

    /// Takes one line. A line that is refused changes nothing, and is to
    /// be entered again; a line that is blank or a comment is taken and
    /// kept out of the body. A line ends where it is: one that ends inside
    /// double quotes is refused.
    pub fn feed(&mut self, line: &str) -> Result<Fed, String> {
        if self.done() {
            return Err("the body is complete".to_string());
        }
        let mut reader = self.reader.clone();
        let read = reader.feed(line)?;
        let fed = match read {
            Read::Nothing => Fed::Line,
            Read::Line { words, handler } => {
                (self.check)(&handler, &words)?;
                Fed::Line
            }
            // The words that open it are checked in the block around it.
            Read::Opened { words, around } | Read::Block { words, around } => {
                (self.check)(around.as_deref().unwrap_or(&self.handler), &words)?;
                Fed::Opened(reader.depth())
            }
            Read::Branch { words, around } => {
                (self.check)(around.as_deref().unwrap_or(&self.handler), &words)?;
                Fed::Line
            }
            Read::With => Fed::Opened(reader.depth()),
            Read::Closed(Some(mut command)) => {
                self.body = command.pop();
                Fed::Done
            }
            Read::Closed(None) => Fed::Closed(reader.depth()),
            Read::Command(_) => unreachable!("a block is open"),
        };
        self.reader = reader;
        Ok(fed)
    }

    /// Takes the lines of `text`, one after another, up to the first that
    /// is refused, which is given back with its error; the lines after it
    /// are dropped.
    pub fn feed_all(&mut self, text: &str) -> Result<Option<Fed>, (String, String)> {
        let mut last = None;
        for line in text.split('\n') {
            if self.done() {
                break;
            }
            match self.feed(line) {
                Ok(fed) => last = Some(fed),
                Err(reason) => return Err((line.trim_end_matches('\r').to_string(), reason)),
            }
        }
        Ok(last)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<String> {
        split(text).unwrap()
    }

    fn any() -> StepCheck {
        Arc::new(|_, _| Ok(()))
    }

    /// The commands a script's lines give, with the blocks left open
    /// closed at the end.
    fn commands(lines: &[&str]) -> Vec<Vec<String>> {
        let mut reader = Reader::new();
        let mut commands = Vec::new();
        for line in lines {
            match reader.feed(line).unwrap() {
                Read::Command(words) | Read::Closed(Some(words)) => commands.push(words),
                _ => {}
            }
        }
        commands.extend(reader.finish());
        commands
    }

    fn refused(lines: &[&str]) -> String {
        let mut reader = Reader::new();
        let (last, before) = lines.split_last().unwrap();
        for line in before {
            reader.feed(line).unwrap();
        }
        let depth = reader.depth();
        let reason = reader.feed(last).unwrap_err();
        assert_eq!(reader.depth(), depth, "a refused line changes nothing");
        reason
    }

    #[test]
    fn a_block_opens_with_its_handler_and_closes_with_end() {
        assert_eq!(kind(&words("handler greet action"), false), Ok(Kind::Opens("greet".into())));
        assert_eq!(kind(&words("handler greet action im $ev.sender hi"), false), Ok(Kind::Command));
        assert_eq!(kind(&words("end"), false), Ok(Kind::Closes(Close::Any)));
        assert_eq!(kind(&words("end action"), true), Ok(Kind::Closes(Close::Action)));
        assert_eq!(kind(&words("end with"), true), Ok(Kind::Closes(Close::With)));
        assert_eq!(kind(&words("say end"), true), Ok(Kind::Command));
    }

    #[test]
    fn try_opens_a_block_inside_a_body_only() {
        assert_eq!(kind(&words("try handler t1 action"), true), Ok(Kind::Opens("t1".into())));
        assert_eq!(kind(&words("try handler t1 action"), false), Ok(Kind::Command));
    }

    #[test]
    fn something_else_after_end_is_refused() {
        // Scenario "Something else after end".
        let refused = kind(&words("end handler"), true).unwrap_err();
        assert!(
            refused.contains("`end handler`") && refused.contains("`end`, `end action`, `end with`, `end if`, `end for` or `end sub`"),
            "{refused}"
        );
        // Scenario "A comment after end".
        assert_eq!(kind(&words("end action # done"), true), Ok(Kind::Closes(Close::Action)));
    }

    #[test]
    fn the_dash_form_and_a_spawned_block_are_refused() {
        for (line, in_body) in [
            ("handler greet action -", false),
            ("handler t1 action -", true),
            ("try handler t1 action -", true),
        ] {
            assert_eq!(kind(&words(line), in_body), Err(DASH_FORM.to_string()), "{line}");
        }
        let spawned = kind(&words("spawn handler t1 action"), true).unwrap_err();
        assert!(spawned.contains("not spawned"), "{spawned}");
        assert!(kind(&words("try spawn handler t1 action"), true)
            .unwrap_err()
            .contains("not spawned"));
    }

    #[test]
    fn this_and_parent_in_a_nested_block_name_their_handlers() {
        let mut reader = Reader::body_of("greet:seen");
        reader.feed("handler parent action").unwrap();
        assert_eq!(reader.inner_body(), Some("greet"));
        reader.feed("handler this action").unwrap();
        assert_eq!(reader.inner_body(), Some("greet"));
        assert_eq!(resolve("parent", "greet"), "parent");
    }

    #[test]
    fn a_with_line_opens_a_block_and_carries_out_nothing() {
        // Scenarios "Nothing carried out", "Words in quotes" and "With
        // alone" of "Opening a with block".
        let mut reader = Reader::new();
        assert_eq!(reader.feed("with handler greet"), Ok(Read::With));
        assert_eq!(reader.depth(), 1);
        let mut reader = Reader::new();
        reader
            .feed("with touch 1b85a31d-7074-3b45-93c4-791145313286 --prim \"Eyes buttons\" --face")
            .unwrap();
        assert_eq!(
            reader.feed(". 7"),
            Ok(Read::Command(words(
                "touch 1b85a31d-7074-3b45-93c4-791145313286 --prim \"Eyes buttons\" --face 7"
            )))
        );
        assert!(refused(&["with"]).contains("`with WORDS...`"));
        assert!(refused(&["try with handler"]).contains("no `with`"));
        assert!(refused(&["spawn with handler"]).contains("no `with`"));
    }

    #[test]
    fn dots_stand_for_the_words_of_the_outer_with_blocks() {
        // Scenarios of "Dots stand for the words of with blocks" and
        // "Nested with blocks".
        let touch = "touch 1b85a31d-7074-3b45-93c4-791145313286 --prim";
        assert_eq!(
            commands(&["with handler", "with imding", ".. event im"]),
            [words("handler imding event im")]
        );
        assert_eq!(
            commands(&[
                &format!("with {touch}"),
                "with \"Eyes buttons\" --face",
                ". staticposeF --face 4",
                ".. 7"
            ]),
            [
                words(&format!("{touch} staticposeF --face 4")),
                words(&format!("{touch} \"Eyes buttons\" --face 7"))
            ]
        );
        assert_eq!(commands(&["with handler greet enable", "."]), [words("handler greet enable")]);
        assert_eq!(
            commands(&["with handler", "with sttc", "with param", "... count type int"]),
            [words("handler sttc param count type int")]
        );
        let too_many = refused(&["with handler", ".. enable"]);
        assert!(
            too_many.contains("`..`") && too_many.contains("1 `with` block is open"),
            "{too_many}"
        );
        assert!(refused(&[". enable"]).contains("no `with` block is open"));
        // A word with other characters is no dots.
        assert_eq!(commands(&["with handler", "..7"]), [words("..7")]);
        // Other lines are what they are.
        assert_eq!(commands(&["with handler", "sleep 1s"]), [words("sleep 1s")]);
    }

    #[test]
    fn try_and_spawn_stand_in_front_of_the_dots() {
        // Scenario "Try in front".
        let mut reader = Reader::body_of("sttc");
        reader.feed("with touch u --prim").unwrap();
        assert_eq!(
            reader.feed("try . BTN_Free"),
            Ok(Read::Line {
                words: words("try touch u --prim BTN_Free"),
                handler: "sttc".into()
            })
        );
        assert_eq!(commands(&["with say", "spawn . hi"]), [words("spawn say hi")]);
    }

    #[test]
    fn a_dotted_line_may_open_a_body() {
        // Scenarios "A body opened with dots" and "An action on one line".
        assert_eq!(
            commands(&["with handler", "with sttc", ".. action", "say hi", "end action"]),
            [words("handler sttc action \"say hi\"")]
        );
        assert_eq!(
            commands(&["with handler", "with imding", ".. action ding bell.ogg local web"]),
            [words("handler imding action ding bell.ogg local web")]
        );
    }

    #[test]
    fn a_body_is_a_scope_of_its_own() {
        // Scenarios of "A handler body is a scope of its own".
        let lines = [
            "with handler",
            "with sttc",
            ".. action",
            "  with touch <uuid> --prim",
            "  . BTN_Free",
            "end action",
            ".. enable",
        ];
        let mut reader = Reader::new();
        let mut read = Vec::new();
        for line in lines {
            read.push(reader.feed(line).unwrap());
        }
        assert_eq!(
            read[4],
            Read::Line {
                words: words("touch <uuid> --prim BTN_Free"),
                handler: "sttc".into()
            }
        );
        assert_eq!(
            read[5],
            Read::Closed(Some(words("handler sttc action \"with touch <uuid> --prim\n. BTN_Free\"")))
        );
        assert_eq!(read[6], Read::Command(words("handler sttc enable")));
        let outer = refused(&["with handler greet", "handler greet action", ". enable"]);
        assert!(outer.contains("no `with` block is open in the body"), "{outer}");
    }

    #[test]
    fn end_closes_by_kind_with_the_blocks_inside() {
        // Scenarios "End action closes the with blocks inside", "End with
        // closes a body inside it", "End with" and "End action with no
        // body open".
        let mut reader = Reader::new();
        for line in [
            "handler test action",
            "with touch <uuid> --prim",
            "with \"Eyes buttons\" --face",
            ".. 7",
        ] {
            reader.feed(line).unwrap();
        }
        assert_eq!(reader.depth(), 3);
        assert_eq!(
            reader.feed("end action"),
            Ok(Read::Closed(Some(words(
                "handler test action \"with touch <uuid> --prim\nwith \\\"Eyes buttons\\\" --face\n.. 7\""
            ))))
        );
        assert_eq!(reader.depth(), 0);
        assert_eq!(
            commands(&["with handler sttc", ". action", "say hi", "end with"]),
            [words("handler sttc action \"say hi\"")]
        );
        assert!(refused(&["with handler sttc", ". action", "say hi", "end with", ". enable"]).contains("no `with` block is open"));
        assert_eq!(
            commands(&["with handler", "with imding", "end with", ". list"]),
            [words("handler list")]
        );
        assert!(refused(&["with handler", "end action"]).contains("no body block is open"));
        assert!(refused(&["end with"]).contains("no `with` block is open"));
        assert!(refused(&["end"]).contains("no block is open"));
        // `end` closes the innermost block, whatever it is.
        let mut reader = Reader::new();
        for line in ["with handler", "with x", "end"] {
            reader.feed(line).unwrap();
        }
        assert_eq!(reader.depth(), 1);
    }

    #[test]
    fn the_open_lines_read_again_open_the_same_blocks() {
        let mut reader = Reader::new();
        let lines = [
            "with handler",
            "with sttc",
            "end with",
            "with sttc",
            ".. event im",
            ".. action",
            "  with say",
            "  . hi",
        ];
        for line in lines {
            reader.feed(line).unwrap();
        }
        assert_eq!(reader.open_lines(), ["with handler", "with sttc", ".. action", "with say", ". hi"]);
        assert_eq!(reader.heads(), 3);
        let mut again = Reader::new();
        for line in reader.open_lines() {
            again.feed(&line).unwrap();
        }
        assert_eq!(again, reader);
        reader.feed("end action").unwrap();
        assert_eq!(
            (reader.open_lines(), reader.heads()),
            (vec!["with handler".to_string(), "with sttc".to_string()], 2)
        );
        reader.feed("end with").unwrap();
        reader.feed("end").unwrap();
        assert_eq!((reader.open_lines(), reader.depth()), (Vec::<String>::new(), 0));
    }

    #[test]
    fn blocks_left_open_close_at_the_end() {
        // Scenarios "Left open at the end" and "A block that does not
        // close".
        assert_eq!(commands(&["with handler greet", ". event im"]), [words("handler greet event im")]);
        assert_eq!(
            commands(&["say hi", "handler test action", "say hi", "handler t1 action", "say one"]),
            [words("say hi"), words("handler test action \"say hi\nhandler t1 action\nsay one\"")]
        );
    }

    #[test]
    fn the_checker_keeps_the_lines_it_took_and_gives_the_prompt() {
        let mut body = LineChecker::new("test", any());
        assert_eq!(body.prompt(), ">");
        assert_eq!(body.feed("    say \"starting timer\""), Ok(Fed::Line));
        assert_eq!(body.feed("handler timer1 action"), Ok(Fed::Opened(2)));
        assert_eq!(body.prompt(), ">>");
        assert_eq!(body.feed("\tsay \"tick tock\""), Ok(Fed::Line));
        assert_eq!(body.feed("end action"), Ok(Fed::Closed(1)));
        assert_eq!(body.feed(""), Ok(Fed::Line));
        assert_eq!(body.feed("# a comment"), Ok(Fed::Line));
        assert!(!body.done());
        assert_eq!(body.feed("end"), Ok(Fed::Done));
        assert!(body.done());
        assert_eq!(
            body.body(),
            "say \"starting timer\"\nhandler timer1 action\nsay \"tick tock\"\nend action"
        );
    }

    #[test]
    fn a_with_block_in_the_checker_adds_to_the_prompt() {
        // Scenarios "Inside a with block" and "Too many dots" of
        // `handler-bodies`.
        let mut body = LineChecker::new("test", any());
        assert_eq!(body.feed("with touch <uuid> --prim"), Ok(Fed::Opened(2)));
        assert_eq!(body.prompt(), ">>");
        let too_many = body.feed(".. 7").unwrap_err();
        assert!(too_many.contains("1 `with` block is open"), "{too_many}");
        assert_eq!(body.feed("end with"), Ok(Fed::Closed(1)));
        assert_eq!(body.prompt(), ">");
        assert!(body.feed("end with").unwrap_err().contains("no `with` block is open"));
    }

    #[test]
    fn the_checker_asks_for_each_line_with_the_handler_of_its_block() {
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let kept = asked.clone();
        let check: StepCheck = Arc::new(move |name: &str, words: &[String]| {
            kept.lock().unwrap().push(format!("{name}: {}", words.join(" ")));
            match words.first().map(String::as_str) {
                Some("sya") => Err("`sya` is no command for an action".to_string()),
                _ => Ok(()),
            }
        });
        let mut body = LineChecker::new("test", check);
        body.feed("say one").unwrap();
        body.feed("handler t1 action").unwrap();
        assert_eq!(body.feed("sya hello"), Err("`sya` is no command for an action".to_string()));
        assert_eq!(body.depth(), 2);
        body.feed("say two").unwrap();
        body.feed("with say").unwrap();
        body.feed(". three").unwrap();
        assert_eq!(
            *asked.lock().unwrap(),
            [
                "test: say one",
                "test: handler t1 action",
                "t1: sya hello",
                "t1: say two",
                "t1: say three"
            ]
        );
        assert_eq!(body.body(), "say one\nhandler t1 action\nsay two\nwith say\n. three");
    }

    #[test]
    fn the_checker_closes_its_blocks_when_finished() {
        let mut body = LineChecker::new("test", any());
        body.feed("say hi").unwrap();
        body.feed("with say").unwrap();
        assert_eq!(body.finish(), "say hi\nwith say");
        assert!(body.done());
    }

    #[test]
    fn a_line_that_ends_inside_quotes_is_refused() {
        let mut body = LineChecker::new("test", any());
        assert!(body.feed("say \"hello").unwrap_err().contains("double quotes"));
        assert_eq!(body.body(), "");
    }

    #[test]
    fn several_lines_are_taken_up_to_the_first_refused() {
        let check: StepCheck = Arc::new(|_, words: &[String]| match words.first().map(String::as_str) {
            Some("shutdown") => Err("`shutdown` is no command for an action".to_string()),
            _ => Ok(()),
        });
        let mut body = LineChecker::new("test", check.clone());
        assert_eq!(body.feed_all("say one\r\nsay two\nend\nsay after"), Ok(Some(Fed::Done)));
        assert_eq!(body.body(), "say one\nsay two");
        let mut body = LineChecker::new("test", check);
        assert_eq!(
            body.feed_all("say one\nshutdown\nsay two"),
            Err(("shutdown".to_string(), "`shutdown` is no command for an action".to_string()))
        );
        assert_eq!(body.body(), "say one");
    }

    #[test]
    fn written_quotes_the_words_that_need_it() {
        assert_eq!(
            written(&words("touch u --prim \"Eyes buttons\" --face 7")),
            "touch u --prim \"Eyes buttons\" --face 7"
        );
        assert_eq!(written(&words("say \"#\" hi")), "say \"#\" hi");
    }

    // ------------------------------------------------------- if blocks

    /// The lines of a body, read as its text is: the commands and what
    /// stays in blocks.
    fn body_commands(lines: &[&str]) -> Vec<Vec<String>> {
        let mut reader = Reader::in_body();
        let mut commands = Vec::new();
        for line in lines {
            match reader.feed(line).unwrap() {
                Read::Command(words) | Read::Closed(Some(words)) => commands.push(words),
                _ => {}
            }
        }
        commands.extend(reader.finish());
        commands
    }

    fn body_refused(lines: &[&str]) -> String {
        let mut reader = Reader::body_of("greet");
        let (last, before) = lines.split_last().unwrap();
        for line in before {
            reader.feed(line).unwrap();
        }
        let depth = reader.depth();
        let reason = reader.feed(last).unwrap_err();
        assert_eq!(reader.depth(), depth, "a refused line changes nothing");
        reason
    }

    fn texts(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    #[test]
    fn an_if_block_in_a_body_is_one_command() {
        // Scenario "An if block in a body".
        assert_eq!(
            body_commands(&["if $ev.text == hello", "say hi", "end if"]),
            [texts(&["if", "$ev.text == hello\nsay hi"])]
        );
        // Scenario "Three branches", and "An empty branch".
        assert_eq!(
            body_commands(&[
                "if $ev.text == one",
                "say 1",
                "elif $ev.text == two",
                "say 2",
                "else",
                "say many",
                "end if"
            ]),
            [texts(&[
                "if",
                "$ev.text == one\nsay 1\nelif $ev.text == two\nsay 2\nelse\nsay many"
            ])]
        );
        assert_eq!(
            body_commands(&["if $ev.text == quiet", "else", "say hello", "end"]),
            [texts(&["if", "$ev.text == quiet\nelse\nsay hello"])]
        );
        // Scenario "Closed by the end of the body".
        assert_eq!(
            body_commands(&["if $ev.text == one", "say 1"]),
            [texts(&["if", "$ev.text == one\nsay 1"])]
        );
    }

    #[test]
    fn if_and_its_branches_alone_or_in_the_wrong_place_are_refused() {
        // Scenarios "If alone" and "Try in front".
        assert!(body_refused(&["if"]).contains("`if` takes a condition"));
        assert!(body_refused(&["try if $ev.text == hello"]).contains("neither tried nor spawned"));
        assert!(body_refused(&["spawn if $ev.text == hello"]).contains("neither tried nor spawned"));
        // Scenarios "Else outside an if block", "Elif after else" and
        // "Else if".
        assert!(body_refused(&["else"]).contains("`else` stands in an `if` block"));
        assert!(body_refused(&["if $ev.text == one", "else", "elif $ev.text == two"]).contains("`else` is the last branch"));
        assert!(body_refused(&["if $ev.text == one", "else", "else"]).contains("`else` is the last branch"));
        assert!(body_refused(&["if $ev.text == one", "else if $ev.text == two"]).contains("`elif`"));
        assert!(body_refused(&["if $ev.text == one", "elif"]).contains("`elif` takes a condition"));
        assert!(body_refused(&["if $ev.text == one", "else say"]).contains("`else` takes no words"));
        // An `else` in a body inside an `if` block is no branch of it.
        assert!(body_refused(&["if $ev.text == one", "handler t1 action", "else"]).contains("no `if` block is open"));
        // Scenario "A comment after else".
        let mut reader = Reader::body_of("greet");
        reader.feed("if $ev.text == one").unwrap();
        assert_eq!(
            reader.feed("else # anything else"),
            Ok(Read::Branch {
                words: texts(&["else"]),
                around: Some("greet".to_string())
            })
        );
    }

    #[test]
    fn end_if_closes_the_blocks_opened_in_it() {
        // Scenario "End if".
        assert_eq!(
            body_commands(&["if $ev.text == one", "with say", ". 1", "end if", "say done"]),
            [texts(&["if", "$ev.text == one\nwith say\n. 1"]), texts(&["say", "done"])]
        );
        // Scenario "End action closes an if block inside it".
        let mut reader = Reader::body_of("greet");
        reader.feed("if $ev.text == one").unwrap();
        reader.feed("say 1").unwrap();
        assert_eq!(
            reader.feed("end action"),
            Ok(Read::Closed(Some(texts(&[
                "handler",
                "greet",
                "action",
                "if $ev.text == one\nsay 1"
            ]))))
        );
        // Scenario "End if with no if block open".
        assert!(body_refused(&["end if"]).contains("no `if` block is open"));
        assert!(body_refused(&["end sub"]).contains("no sub block is open"));
    }

    #[test]
    fn a_branch_closes_the_with_blocks_of_the_branch_before() {
        // Scenario "Else closes the with block of its branch".
        let reason = body_refused(&["if $ev.text == one", "with say", ". 1", "else", ". many"]);
        assert!(reason.contains("no `with` block is open in the body"), "{reason}");
        // Scenario "Dots in a branch count the blocks around the if block".
        let mut reader = Reader::body_of("greet");
        reader.feed("with say").unwrap();
        reader.feed("if $ev.text == one").unwrap();
        assert_eq!(
            reader.feed(". 1"),
            Ok(Read::Line {
                words: texts(&["say", "1"]),
                handler: "greet".to_string()
            })
        );
    }

    #[test]
    fn the_branches_of_an_if_text_are_read_as_branches() {
        let mut reader = Reader::in_branches();
        assert_eq!(reader.feed("say 1"), Ok(Read::Command(texts(&["say", "1"]))));
        assert_eq!(
            reader.feed("elif $ev.text == two"),
            Ok(Read::Branch {
                words: texts(&["elif", "$ev.text", "==", "two"]),
                around: None
            })
        );
        reader.feed("if $ev.text starts !").unwrap();
        reader.feed("say command").unwrap();
        assert_eq!(
            reader.feed("end if"),
            Ok(Read::Closed(Some(texts(&["if", "$ev.text starts !\nsay command"]))))
        );
        assert!(reader.feed("end if").unwrap_err().contains("no `if` block is open"));
    }

    // ------------------------------------------------------- sub blocks

    #[test]
    fn a_sub_block_is_one_command() {
        // Scenario "A sub block".
        assert_eq!(
            commands(&[
                "sub wave who:Avatar",
                "anim play \"Animations/Wave\"",
                "im $params.who hello",
                "end sub"
            ]),
            [texts(&[
                "sub",
                "wave",
                "who:Avatar",
                "anim play \"Animations/Wave\"\nim $params.who hello"
            ])]
        );
        // A sub with no parameters, and the forms that are commands.
        assert_eq!(commands(&["sub twice", "say one", "end"]), [texts(&["sub", "twice", "say one"])]);
        for line in [
            "sub list",
            "sub wave show",
            "sub wave delete",
            "sub hello who:Avatar \"im $params.who hello\"",
        ] {
            assert_eq!(commands(&[line]), [words(line)], "{line}");
        }
        assert_eq!(refused(&["sub wave who:Avatar -"]), SUB_DASH_FORM);
        assert_eq!(refused(&["sub twice -"]), SUB_DASH_FORM);
        // Scenario "End sub closes the if block in it".
        assert_eq!(
            commands(&["sub count n:int", "if $params.n > 1", "say many", "end sub", "say after"]),
            [
                texts(&["sub", "count", "n:int", "if $params.n > 1\nsay many"]),
                texts(&["say", "after"])
            ]
        );
    }

    #[test]
    fn a_sub_stands_outside_every_block() {
        // Scenario "A sub inside a body".
        assert!(body_refused(&["sub inner"]).contains("a sub is defined outside every block"));
        assert!(refused(&["if $globals.mode == quiet", "sub inner"]).contains("outside every block"));
        assert!(refused(&["sub outer", "sub inner"]).contains("outside every block"));
        // Scenario "Dots inside a sub".
        let reason = refused(&["with handler", "sub wave", ". list"]);
        assert!(reason.contains("no `with` block is open in the body"), "{reason}");
        // Scenario "This in a block inside a sub": the reader takes it.
        let mut reader = Reader::new();
        reader.feed("sub tick_off").unwrap();
        assert_eq!(
            reader.feed("handler this disable"),
            Ok(Read::Line {
                words: texts(&["handler", "this", "disable"]),
                handler: String::new()
            })
        );
        reader.feed("handler tick action").unwrap();
        assert_eq!(
            reader.feed("handler this disable"),
            Ok(Read::Line {
                words: texts(&["handler", "this", "disable"]),
                handler: "tick".to_string()
            })
        );
    }

    #[test]
    fn a_top_level_if_block_is_one_command() {
        // Scenario "In the startup script", and "The prompts".
        let mut reader = Reader::new();
        assert_eq!(
            reader.feed("if $globals.mode == quiet"),
            Ok(Read::Block {
                words: texts(&["if", "$globals.mode", "==", "quiet"]),
                around: None
            })
        );
        assert_eq!(reader.prompt(), ">");
        assert_eq!(reader.outer_block(), Some("if $globals.mode == quiet"));
        reader.feed("say ready").unwrap();
        assert_eq!(reader.prompt(), ">");
        reader.feed("else").unwrap();
        reader.feed("shout ready").unwrap();
        assert_eq!(
            reader.open_lines(),
            ["if $globals.mode == quiet", "say ready", "else", "shout ready"]
        );
        assert_eq!(reader.heads(), 1);
        assert_eq!(
            reader.feed("end if"),
            Ok(Read::Closed(Some(texts(&[
                "if",
                "$globals.mode == quiet\nsay ready\nelse\nshout ready"
            ]))))
        );
        assert_eq!(reader.prompt(), "");
        // The request's example.
        assert_eq!(
            commands(&[
                "sub invite_if_name_matches av:Avatar name:string",
                "    if $params.av.name == $params.name",
                "        group invite MyGroup $params.av",
                "end sub",
                "spawn call invite_if_name_matches \"RigOwner\" \"RigOwner\"",
            ]),
            [
                texts(&[
                    "sub",
                    "invite_if_name_matches",
                    "av:Avatar",
                    "name:string",
                    "if $params.av.name == $params.name\ngroup invite MyGroup $params.av"
                ]),
                texts(&["spawn", "call", "invite_if_name_matches", "RigOwner", "RigOwner"])
            ]
        );
    }

    #[test]
    fn the_checker_writes_a_sub() {
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let kept = asked.clone();
        let check: StepCheck = Arc::new(move |name: &str, words: &[String]| {
            kept.lock().unwrap().push(format!("{name}: {}", words.join(" ")));
            Ok(())
        });
        let mut sub = LineChecker::for_block(&words("sub wave who:Avatar"), check).unwrap();
        assert_eq!(sub.opening(), "sub wave who:Avatar");
        assert_eq!(sub.prompt(), ">");
        sub.feed("if $params.who in $friends").unwrap();
        assert_eq!(sub.prompt(), ">>");
        sub.feed("im $params.who hi").unwrap();
        sub.feed("else").unwrap();
        assert_eq!(sub.feed("end if"), Ok(Fed::Closed(1)));
        assert_eq!(sub.feed("end sub"), Ok(Fed::Done));
        assert_eq!(sub.body(), "if $params.who in $friends\nim $params.who hi\nelse\nend if");
        assert_eq!(
            *asked.lock().unwrap(),
            [": if $params.who in $friends", ": im $params.who hi", ": else"]
        );
        assert!(LineChecker::for_block(&words("say hi"), any()).is_err());
    }

    // ------------------------------------------------------ for blocks

    #[test]
    fn a_for_block_in_a_body_is_one_command() {
        // Scenario "A for block in a body".
        assert_eq!(
            body_commands(&["for av in $nearby.avatars", "say $\"Hello, ${locals.av.display_name}!\"", "end for"]),
            [texts(&["for", "av in $nearby.avatars\nsay $\"Hello, ${locals.av.display_name}!\""])]
        );
        assert_eq!(kind(&words("for av in $friends"), true), Ok(Kind::OpensFor));
        assert_eq!(kind(&words("end for"), true), Ok(Kind::Closes(Close::For)));
        // A block closed by the end of the body.
        assert_eq!(
            body_commands(&["for av in $friends", "im $locals.av hi"]),
            [texts(&["for", "av in $friends\nim $locals.av hi"])]
        );
    }

    #[test]
    fn a_for_line_of_another_form_is_refused() {
        // Scenario "No in".
        assert_eq!(body_refused(&["for av $nearby.avatars"]), FOR_FORM);
        assert_eq!(body_refused(&["for"]), FOR_FORM);
        assert_eq!(body_refused(&["for av in $friends $groups"]), FOR_FORM);
        assert!(body_refused(&["for my-av in $friends"]).contains("`my-av` is no name"));
        // Scenario "Spawned".
        for line in ["spawn for av in $nearby.avatars", "try for av in $friends"] {
            assert!(body_refused(&[line]).contains("neither tried nor spawned"), "{line}");
        }
    }

    #[test]
    fn end_for_closes_the_blocks_inside_it() {
        // Scenario "End for closes an if block inside it".
        assert_eq!(
            body_commands(&[
                "for av in $friends",
                "if $locals.av in $nearby.avatars",
                "say friend",
                "end for",
                "say after"
            ]),
            [
                texts(&["for", "av in $friends\nif $locals.av in $nearby.avatars\nsay friend"]),
                texts(&["say", "after"])
            ]
        );
        // Scenario "End action closes a for block inside it".
        let mut reader = Reader::new();
        reader.feed("handler greet action").unwrap();
        reader.feed("for av in $friends").unwrap();
        reader.feed("im $locals.av hi").unwrap();
        assert_eq!(
            reader.feed("end action").unwrap(),
            Read::Closed(Some(texts(&["handler", "greet", "action", "for av in $friends\nim $locals.av hi"])))
        );
        // Scenario "End for with no for block open".
        assert_eq!(
            body_refused(&["end for"]),
            "`end for` closes a `for` block, and no `for` block is open"
        );
        // Scenario "Something else after end" names `end for`.
        assert!(body_refused(&["end loop"]).contains("`end for`"));
    }

    #[test]
    fn a_top_level_for_block_is_a_command_and_counts_in_the_prompt() {
        // Scenario "The prompts".
        let mut reader = Reader::new();
        let mut prompts = Vec::new();
        for line in [
            "for av in $friends",
            "if $locals.av in $nearby.avatars",
            "im $locals.av hi",
            "end if",
        ] {
            reader.feed(line).unwrap();
            prompts.push(reader.prompt());
        }
        assert_eq!(prompts, [">", ">>", ">>", ">"]);
        assert_eq!(
            reader.feed("end for").unwrap(),
            Read::Closed(Some(texts(&[
                "for",
                "av in $friends\nif $locals.av in $nearby.avatars\nim $locals.av hi\nend if"
            ])))
        );
        assert_eq!(reader.prompt(), "");
        // A `for` block in a sub, and `end sub` closing it.
        assert_eq!(
            commands(&[
                "sub greet avis:set<Avatar>",
                "for av in $params.avis",
                "im $locals.av hi",
                "end sub"
            ]),
            [texts(&[
                "sub",
                "greet",
                "avis:set<Avatar>",
                "for av in $params.avis\nim $locals.av hi"
            ])]
        );
    }

    #[test]
    fn return_and_local_outside_every_block() {
        // Scenarios "Alone at the prompt" and "At the prompt".
        assert_eq!(refused(&["return"]), RETURN_OUTSIDE);
        assert_eq!(refused(&["local n type int"]), LOCAL_OUTSIDE);
        // The startup script takes `local` at its top, and no `return`.
        let mut script = Reader::script();
        assert_eq!(
            script.feed("local n type int").unwrap(),
            Read::Command(texts(&["local", "n", "type", "int"]))
        );
        assert_eq!(script.feed("return").unwrap_err(), RETURN_OUTSIDE);
        // In a block both are lines of it.
        assert_eq!(
            commands(&["if $globals.n == 1", "local m type int", "return", "end if"]),
            [texts(&["if", "$globals.n == 1\nlocal m type int\nreturn"])]
        );
        assert_eq!(body_commands(&["return"]), [texts(&["return"])]);
    }

    #[test]
    fn return_takes_no_value_and_is_neither_tried_nor_spawned() {
        // Scenarios "A value" and "Tried".
        assert!(body_refused(&["return 1"]).contains("gives back no value"));
        for line in ["try return", "spawn return"] {
            assert!(body_refused(&[line]).contains("`return` is neither tried nor spawned"), "{line}");
        }
    }
}
