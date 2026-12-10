//! The body of a handler written as a block: a line `handler NAME action`
//! opens it, the lines after it are its commands, and `end` or `end
//! action` closes it. Blocks nest: a line `handler OTHER action` inside a
//! body opens the body of `OTHER`. This module reads where blocks open and
//! close; what a line of a body may be, the handlers say, through a
//! `StepCheck` the program hands to whoever checks lines as they come.

use crate::control::split;
use std::sync::Arc;

/// Why `handler NAME action -` is refused where the body follows its
/// opening line.
pub const DASH_FORM: &str = "`handler NAME action -` takes the whole body at once, and only as a command of its own: \
     from standard input with `rslbot ctl`, from the field of the web console, or from the next message over XMPP; \
     in a script and inside a body, the body follows the line `handler NAME action` and ends with `end`";

/// The words that close a block, as an error names them.
const END_FORMS: &str = "a block closes with `end` or `end action`";

/// The word an action names the handler whose action it is by.
const THIS: &str = "this";
/// The word an action names the handler that one depends on by.
const PARENT: &str = "parent";

/// Checks the words of one line of a body: whether an action of the
/// handler named first may have it as a command, or, for the words
/// `handler OTHER action`, whether it may open a block for `OTHER`.
pub type StepCheck = Arc<dyn Fn(&str, &[String]) -> Result<(), String> + Send + Sync>;

/// What a line of a body is.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// A command of the body.
    Command,
    /// `handler NAME action`, or `try` in front of it inside a body: it
    /// opens a block for NAME, as it is written.
    Opens(String),
    /// `end` or `end action`.
    Closes,
}

/// What a line of a body is, from its words. `in_body` says whether it
/// stands inside a body, where `try` may stand in front of an opening
/// line, or at the top of a script.
pub fn kind(words: &[String], in_body: bool) -> Result<Kind, String> {
    let texts: Vec<&str> = words.iter().map(String::as_str).collect();
    let opened = match texts[..] {
        ["end"] | ["end", "action"] => return Ok(Kind::Closes),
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

/// What a line did to the blocks that are open.
#[derive(Debug, Clone, PartialEq)]
pub enum Fed {
    /// A command of the innermost block.
    Line,
    /// It opened a nested block; the depth is now this.
    Opened(usize),
    /// It closed a nested block; the depth is now this.
    Closed(usize),
    /// It closed the outer block.
    Done,
}

/// The blocks that are open, the outer one first, each with the handler
/// it is the body of.
#[derive(Debug, Clone, PartialEq)]
pub struct Blocks {
    open: Vec<String>,
}

impl Blocks {
    /// The outer block of the handler `name` is open.
    pub fn new(name: &str) -> Blocks {
        Blocks {
            open: vec![name.to_string()],
        }
    }

    /// How many blocks are open.
    pub fn depth(&self) -> usize {
        self.open.len()
    }

    /// The handler of the innermost open block.
    pub fn inner(&self) -> &str {
        self.open.last().map(String::as_str).unwrap_or_default()
    }

    /// Takes the words of a line. A line that is refused changes nothing.
    pub fn feed(&mut self, words: &[String]) -> Result<Fed, String> {
        match kind(words, true)? {
            Kind::Command => Ok(Fed::Line),
            Kind::Opens(word) => {
                let name = resolve(&word, self.inner());
                self.open.push(name);
                Ok(Fed::Opened(self.open.len()))
            }
            Kind::Closes => {
                self.open.pop();
                match self.open.len() {
                    0 => Ok(Fed::Done),
                    depth => Ok(Fed::Closed(depth)),
                }
            }
        }
    }
}

/// Checks the lines of a body one by one, as they are entered, and keeps
/// those it took.
pub struct LineChecker {
    handler: String,
    blocks: Blocks,
    lines: Vec<String>,
    check: StepCheck,
    done: bool,
}

impl LineChecker {
    /// The body of the handler `handler` is to be written.
    pub fn new(handler: &str, check: StepCheck) -> LineChecker {
        LineChecker {
            handler: handler.to_string(),
            blocks: Blocks::new(handler),
            lines: Vec::new(),
            check,
            done: false,
        }
    }

    /// The handler whose body it is.
    pub fn handler(&self) -> &str {
        &self.handler
    }

    /// How many blocks are open: 1 in the outer one.
    pub fn depth(&self) -> usize {
        self.blocks.depth()
    }

    /// The prompt for the next line: a `>` for each open block.
    pub fn prompt(&self) -> String {
        ">".repeat(self.depth().max(1))
    }

    /// Whether the outer block is closed.
    pub fn done(&self) -> bool {
        self.done
    }

    /// The lines taken, as they were written, without the `end` of the
    /// outer block.
    pub fn body(&self) -> String {
        self.lines.join("\n")
    }

    /// Takes one line. A line that is refused changes nothing, and is to
    /// be entered again; a line that is blank or a comment is taken and
    /// kept out of the body. A line ends where it is: one that ends inside
    /// double quotes is refused.
    pub fn feed(&mut self, line: &str) -> Result<Fed, String> {
        if self.done {
            return Err("the body is complete".to_string());
        }
        let text = line.trim_matches([' ', '\t', '\r', '\n']);
        if text.is_empty() || text.starts_with('#') {
            return Ok(Fed::Line);
        }
        let words = split(text)?;
        let mut blocks = self.blocks.clone();
        let fed = blocks.feed(&words)?;
        match &fed {
            Fed::Line => (self.check)(blocks.inner(), &words)?,
            // The words that open it are checked in the block around it.
            Fed::Opened(_) => (self.check)(self.blocks.inner(), &words)?,
            Fed::Closed(_) | Fed::Done => {}
        }
        self.blocks = blocks;
        match fed {
            Fed::Done => self.done = true,
            _ => self.lines.push(text.to_string()),
        }
        Ok(fed)
    }

    /// Takes the lines of `text`, one after another, up to the first that
    /// is refused, which is given back with its error; the lines after it
    /// are dropped.
    pub fn feed_all(&mut self, text: &str) -> Result<Option<Fed>, (String, String)> {
        let mut last = None;
        for line in text.split('\n') {
            if self.done {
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

    #[test]
    fn a_block_opens_with_its_handler_and_closes_with_end() {
        assert_eq!(kind(&words("handler greet action"), false), Ok(Kind::Opens("greet".into())));
        assert_eq!(kind(&words("handler greet action im $ev.sender hi"), false), Ok(Kind::Command));
        assert_eq!(kind(&words("end"), false), Ok(Kind::Closes));
        assert_eq!(kind(&words("end action"), true), Ok(Kind::Closes));
        assert_eq!(kind(&words("say end"), true), Ok(Kind::Command));
    }

    #[test]
    fn try_opens_a_block_inside_a_body_only() {
        assert_eq!(kind(&words("try handler t1 action"), true), Ok(Kind::Opens("t1".into())));
        assert_eq!(kind(&words("try handler t1 action"), false), Ok(Kind::Command));
    }

    #[test]
    fn something_else_after_end_is_refused() {
        let refused = kind(&words("end handler"), true).unwrap_err();
        assert!(
            refused.contains("`end handler`") && refused.contains("`end` or `end action`"),
            "{refused}"
        );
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
    fn blocks_nest_and_say_their_depth() {
        let mut blocks = Blocks::new("test");
        assert_eq!(blocks.feed(&words("say \"starting timer\"")), Ok(Fed::Line));
        assert_eq!(blocks.feed(&words("handler timer1 action")), Ok(Fed::Opened(2)));
        assert_eq!(blocks.inner(), "timer1");
        assert_eq!(blocks.feed(&words("say tick")), Ok(Fed::Line));
        assert_eq!(blocks.feed(&words("end action")), Ok(Fed::Closed(1)));
        assert_eq!(blocks.inner(), "test");
        assert_eq!(blocks.feed(&words("end")), Ok(Fed::Done));
    }

    #[test]
    fn this_and_parent_in_a_nested_block_name_their_handlers() {
        let mut blocks = Blocks::new("greet:seen");
        blocks.feed(&words("handler parent action")).unwrap();
        assert_eq!(blocks.inner(), "greet");
        blocks.feed(&words("handler this action")).unwrap();
        assert_eq!(blocks.inner(), "greet");
        assert_eq!(resolve("parent", "greet"), "parent");
    }

    #[test]
    fn a_refused_line_leaves_the_blocks_as_they_were() {
        let mut blocks = Blocks::new("test");
        blocks.feed(&words("handler t1 action")).unwrap();
        assert!(blocks.feed(&words("end now")).is_err());
        assert_eq!(blocks.depth(), 2);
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
        assert_eq!(
            *asked.lock().unwrap(),
            ["test: say one", "test: handler t1 action", "t1: sya hello", "t1: say two"]
        );
        assert_eq!(body.body(), "say one\nhandler t1 action\nsay two");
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
            Some("quit") => Err("`quit` is no command for an action".to_string()),
            _ => Ok(()),
        });
        let mut body = LineChecker::new("test", check.clone());
        assert_eq!(body.feed_all("say one\r\nsay two\nend\nsay after"), Ok(Some(Fed::Done)));
        assert_eq!(body.body(), "say one\nsay two");
        let mut body = LineChecker::new("test", check);
        assert_eq!(
            body.feed_all("say one\nquit\nsay two"),
            Err(("quit".to_string(), "`quit` is no command for an action".to_string()))
        );
        assert_eq!(body.body(), "say one");
    }
}
