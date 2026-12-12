//! Blocks: the body of a handler, which a line `handler NAME action`
//! opens, and a `with` block, which a line `with WORDS...` opens and whose
//! words lines that start with dots repeat. `end` closes the innermost
//! block, `end action` the innermost body and `end with` the innermost
//! `with` block, each with every block opened inside it, and the blocks
//! still open at the end of what is read close there. A body is a scope
//! of its own: the dots in it count only the `with` blocks opened in it.
//! This module reads where blocks open and close and what the dots stand
//! for; what a line of a body may be, the handlers say, through a
//! `StepCheck` the program hands to whoever checks lines as they come.

use crate::control::{quoted, split, MAX_COMMAND};
use std::sync::Arc;

/// Why `handler NAME action -` is refused where the body follows its
/// opening line.
pub const DASH_FORM: &str = "`handler NAME action -` takes the whole body at once, and only as a command of its own: \
     from standard input with `rslbot ctl`, from the field of the web console, or from the next message over XMPP; \
     in a script and inside a body, the body follows the line `handler NAME action` and ends with `end`";

/// The words that close a block, as an error names them.
const END_FORMS: &str = "a block closes with `end`, `end action` or `end with`";

/// The word an action names the handler whose action it is by.
const THIS: &str = "this";
/// The word an action names the handler that one depends on by.
const PARENT: &str = "parent";

/// Checks the words of one line of a body: whether an action of the
/// handler named first may have it as a command, or, for the words
/// `handler OTHER action`, whether it may open a block for `OTHER`.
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
}

/// What a line is, from its words, the dots expanded.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// A command.
    Command,
    /// `handler NAME action`, or `try` in front of it inside a body: it
    /// opens a body for NAME, as it is written.
    Opens(String),
    /// `end`, `end action` or `end with`.
    Closes(Close),
}

/// What a line is, from its words. `in_body` says whether it stands
/// inside a body, where `try` may stand in front of an opening line, or
/// at the top of a script.
pub fn kind(words: &[String], in_body: bool) -> Result<Kind, String> {
    let texts: Vec<&str> = words.iter().map(String::as_str).collect();
    let opened = match texts[..] {
        ["end"] => return Ok(Kind::Closes(Close::Any)),
        ["end", "action"] => return Ok(Kind::Closes(Close::Action)),
        ["end", "with"] => return Ok(Kind::Closes(Close::With)),
        ["end", ..] => return Err(format!("`{}` closes no block: {END_FORMS}", texts.join(" "))),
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
}

/// The outer body being read: the words that opened it, its lines, and
/// the line that opened it as it was written.
#[derive(Debug, Clone, PartialEq)]
struct Pending {
    head: Vec<String>,
    lines: Vec<String>,
    text: String,
}

/// What a line did.
#[derive(Debug, Clone, PartialEq)]
pub enum Read {
    /// Nothing: a blank line or a comment.
    Nothing,
    /// A command outside every body, its dots expanded.
    Command(Vec<String>),
    /// A command of a body, kept as a line of it: its words with the dots
    /// expanded, and the handler of the innermost body it is in.
    Line { words: Vec<String>, handler: String },
    /// A `with` line opened a block.
    With,
    /// A line opened a body: its words with the dots expanded, and the
    /// handler of the body it stands in, if it stands in one.
    Opened { words: Vec<String>, around: Option<String> },
    /// A line closed blocks; when the outer body was among them, the
    /// command it is: its opening words and the body as their last.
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
    /// The `with` lines open outside every body, as they were written.
    outer: Vec<String>,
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

    /// The lines of the body of `handler`, after its opening line: the
    /// line that closes that body gives its command.
    pub fn body_of(handler: &str) -> Reader {
        Reader {
            frames: vec![Frame::Body(handler.to_string())],
            in_body: false,
            pending: Some(Pending {
                head: ["handler", handler, "action"].map(str::to_string).to_vec(),
                lines: Vec::new(),
                text: format!("handler {} action", quoted(handler)),
            }),
            outer: Vec::new(),
        }
    }

    /// How many blocks are open.
    pub fn depth(&self) -> usize {
        self.frames.len()
    }

    /// The handler of the innermost open body, if one is open.
    pub fn inner_body(&self) -> Option<&str> {
        self.frames.iter().rev().find_map(|frame| match frame {
            Frame::Body(handler) => Some(handler.as_str()),
            Frame::With(_) => None,
        })
    }

    /// The handler of the outer open body, if one is open.
    pub fn outer_body(&self) -> Option<&str> {
        self.frames.iter().find_map(|frame| match frame {
            Frame::Body(handler) => Some(handler.as_str()),
            Frame::With(_) => None,
        })
    }

    /// The prompt for the next line: a `>` for each open block, or
    /// nothing while none is open.
    pub fn prompt(&self) -> String {
        ">".repeat(self.depth())
    }

    /// The lines of the outer body read so far, as they were written.
    pub fn body(&self) -> String {
        self.pending.as_ref().map(|pending| pending.lines.join("\n")).unwrap_or_default()
    }

    /// The lines that, read again by a new reader, open the blocks that
    /// are open: the `with` lines open outside every body, and the line
    /// that opened the outer body with the lines of it read so far.
    pub fn open_lines(&self) -> Vec<String> {
        let mut lines = self.outer.clone();
        if let Some(pending) = &self.pending {
            lines.push(pending.text.clone());
            lines.extend(pending.lines.iter().cloned());
        }
        lines
    }

    /// How many of `open_lines` open a block outside every body: the
    /// outer `with` lines and the line that opened the outer body.
    pub fn heads(&self) -> usize {
        self.outer.len() + usize::from(self.pending.is_some())
    }

    /// Whether a body is being read.
    pub fn in_a_body(&self) -> bool {
        self.in_body || self.inner_body().is_some()
    }

    /// The `with` blocks the dots of the next line count: those opened
    /// since the innermost body.
    fn scope(&self) -> Vec<&[String]> {
        let start = self.frames.iter().rposition(|frame| matches!(frame, Frame::Body(_))).map_or(0, |at| at + 1);
        self.frames[start..]
            .iter()
            .filter_map(|frame| match frame {
                Frame::With(words) => Some(words.as_slice()),
                Frame::Body(_) => None,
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
            return Err(format!("`{}` stands for the words of {count} `with` blocks, and {open}{hint}", words[at]));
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

    fn take(&mut self, text: &str, words: Vec<String>) -> Result<Read, String> {
        // Whether the line stands in a body that is being read, and so is
        // one of its lines.
        let inside = self.inner_body().is_some();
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
                match kind(&words, self.in_a_body())? {
                    Kind::Command => match self.inner_body() {
                        Some(handler) => Read::Line {
                            handler: handler.to_string(),
                            words,
                        },
                        None => Read::Command(words),
                    },
                    Kind::Opens(word) => {
                        let around = self.inner_body().map(str::to_string);
                        let handler = match around.as_deref() {
                            Some(inner) => resolve(&word, inner),
                            None => word,
                        };
                        if !inside {
                            self.pending = Some(Pending {
                                head: words.clone(),
                                lines: Vec::new(),
                                text: text.to_string(),
                            });
                        }
                        self.frames.push(Frame::Body(handler));
                        Read::Opened { words, around }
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

    /// Closes the blocks `close` says, and gives the command of the outer
    /// body when that is among them.
    fn close(&mut self, close: Close) -> Result<Option<Vec<String>>, String> {
        let at = match close {
            Close::Any => self.frames.len().checked_sub(1),
            Close::Action => self.frames.iter().rposition(|frame| matches!(frame, Frame::Body(_))),
            Close::With => self.frames.iter().rposition(|frame| matches!(frame, Frame::With(_))),
        };
        let Some(at) = at else {
            return Err(match close {
                Close::Any => {
                    "`end` closes a block, and no block is open: a block opens with `handler NAME action` or `with WORDS...`"
                }
                Close::Action => "`end action` closes a body, and no body block is open",
                Close::With => "`end with` closes a `with` block, and no `with` block is open",
            }
            .to_string());
        };
        self.frames.truncate(at);
        self.outer.truncate(at.min(self.outer.len()));
        Ok(self.settle())
    }

    /// The command of the outer body, once no body is open any longer.
    fn settle(&mut self) -> Option<Vec<String>> {
        if self.inner_body().is_some() {
            return None;
        }
        self.pending.take().map(|pending| {
            let mut command = pending.head;
            command.push(pending.lines.join("\n"));
            command
        })
    }

    /// Closes every block still open, at the end of what is read: gives
    /// the command of the outer body when one was open.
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

/// What a line did to the body being written.
#[derive(Debug, Clone, PartialEq)]
pub enum Fed {
    /// A command of the innermost body, or nothing.
    Line,
    /// It opened a nested block; the depth is now this.
    Opened(usize),
    /// It closed a nested block; the depth is now this.
    Closed(usize),
    /// It closed the outer body.
    Done,
}

/// Checks the lines of a body one by one, as they are entered, and keeps
/// those it took.
pub struct LineChecker {
    handler: String,
    reader: Reader,
    check: StepCheck,
    body: Option<String>,
}

impl LineChecker {
    /// The body of the handler `handler` is to be written.
    pub fn new(handler: &str, check: StepCheck) -> LineChecker {
        LineChecker {
            handler: handler.to_string(),
            reader: Reader::body_of(handler),
            check,
            body: None,
        }
    }

    /// The handler whose body it is.
    pub fn handler(&self) -> &str {
        &self.handler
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

    /// Whether the outer body is closed.
    pub fn done(&self) -> bool {
        self.body.is_some()
    }

    /// The lines taken, as they were written, without the line that
    /// closed the outer body.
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
            // The words that open it are checked in the body around it.
            Read::Opened { words, around } => {
                (self.check)(around.as_deref().unwrap_or(&self.handler), &words)?;
                Fed::Opened(reader.depth())
            }
            Read::With => Fed::Opened(reader.depth()),
            Read::Closed(Some(mut command)) => {
                self.body = command.pop();
                Fed::Done
            }
            Read::Closed(None) => Fed::Closed(reader.depth()),
            Read::Command(_) => unreachable!("a body is open"),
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
            refused.contains("`end handler`") && refused.contains("`end`, `end action` or `end with`"),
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
            commands(&[&format!("with {touch}"), "with \"Eyes buttons\" --face", ". staticposeF --face 4", ".. 7"]),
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
        assert!(too_many.contains("`..`") && too_many.contains("1 `with` block is open"), "{too_many}");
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
        for line in ["handler test action", "with touch <uuid> --prim", "with \"Eyes buttons\" --face", ".. 7"] {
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
        assert!(refused(&["with handler sttc", ". action", "say hi", "end with", ". enable"])
            .contains("no `with` block is open"));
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
        assert_eq!(
            reader.open_lines(),
            ["with handler", "with sttc", ".. action", "with say", ". hi"]
        );
        assert_eq!(reader.heads(), 3);
        let mut again = Reader::new();
        for line in reader.open_lines() {
            again.feed(&line).unwrap();
        }
        assert_eq!(again, reader);
        reader.feed("end action").unwrap();
        assert_eq!((reader.open_lines(), reader.heads()), (vec!["with handler".to_string(), "with sttc".to_string()], 2));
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
            [
                words("say hi"),
                words("handler test action \"say hi\nhandler t1 action\nsay one\"")
            ]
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
        assert_eq!(written(&words("touch u --prim \"Eyes buttons\" --face 7")), "touch u --prim \"Eyes buttons\" --face 7");
        assert_eq!(written(&words("say \"#\" hi")), "say \"#\" hi");
    }
}
