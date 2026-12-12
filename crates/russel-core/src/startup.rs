//! The startup script: commands from the config that the bot carries out by
//! itself when it starts. This module reads the script and keeps track of
//! how far it has got; the bot carries the commands out, the rest of the
//! script as a task of its own.

use crate::body::{self, Read, Reader};
use crate::control::{request_line, scan_line, split, Request, RlvRequest, SubRequest, MAX_COMMAND};
use std::collections::VecDeque;

/// One command of the script.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// The line the command starts on, counted from 1.
    pub number: usize,
    /// The command as it is written, without the blanks around it.
    pub text: String,
    pub request: Request,
}

/// Why a script cannot be used, or why one of its commands was refused.
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptError {
    /// The line the command starts on.
    pub line: usize,
    pub reason: String,
}

/// A line without its comment, and whether it ends inside double quotes,
/// when it started inside them or not as `quoted` says. Quotes and
/// comments are read as `control::split` reads them.
fn code_of(line: &str, quoted: bool) -> (&str, bool) {
    let (comment, quoted) = scan_line(line, quoted);
    (&line[..comment.unwrap_or(line.len())], quoted)
}

/// One command of a script as it is written: the line it starts on,
/// its text without the blanks around it, and its arguments.
pub type Written = (usize, String, Vec<String>);

/// A branch of an `if` block: the words of its condition, none for
/// `else`, and its commands.
pub type Branch = (Option<Vec<String>>, Vec<Written>);

/// The commands of a text as they are written, one per line, each with
/// the line it starts on. A line end inside double quotes belongs to the
/// argument, and the command goes on in the next line. A comment ends
/// the command of its line, and is left out of it. Lines that are blank
/// once their comment is left out are skipped, unless they are inside
/// double quotes.
fn commands_of(text: &str) -> Result<Vec<(usize, String)>, ScriptError> {
    Commands::new(text.split('\n').map(|line| Ok(line.to_string()))).collect()
}

/// The commands of lines that come one at a time, as from a pipe, read
/// as `commands_of` reads a text: each with the line it starts on, as
/// soon as it is complete. A line that cannot be read is an error of its
/// own, and so is an end of the lines inside double quotes; nothing comes
/// after an error.
pub struct Commands<I> {
    lines: I,
    /// The number of the last line read.
    index: usize,
    failed: bool,
}

impl<I: Iterator<Item = Result<String, String>>> Commands<I> {
    pub fn new(lines: I) -> Commands<I> {
        Commands {
            lines,
            index: 0,
            failed: false,
        }
    }

    /// The next line, without its line end.
    fn line(&mut self) -> Option<Result<String, ScriptError>> {
        let line = self.lines.next()?;
        self.index += 1;
        let line = line.map_err(|reason| ScriptError { line: self.index, reason });
        Some(line.map(|line| line.strip_suffix('\r').map(str::to_string).unwrap_or(line)))
    }

    fn command(&mut self) -> Option<Result<(usize, String), ScriptError>> {
        loop {
            let line = match self.line()? {
                Ok(line) => line,
                Err(error) => return Some(Err(error)),
            };
            let (code, mut quoted) = code_of(&line, false);
            if code.trim_matches([' ', '\t']).is_empty() {
                continue;
            }
            let number = self.index;
            let mut command = code.to_string();
            while quoted {
                let more = match self.line() {
                    None => {
                        return Some(Err(ScriptError {
                            line: number,
                            reason: "the command ends inside double quotes; close the quote with \"".to_string(),
                        }))
                    }
                    Some(Err(error)) => return Some(Err(error)),
                    Some(Ok(more)) => more,
                };
                let (more, still) = code_of(&more, true);
                command.push('\n');
                command.push_str(more);
                quoted = still;
            }
            return Some(Ok((number, command.trim_matches([' ', '\t']).to_string())));
        }
    }
}

impl<I: Iterator<Item = Result<String, String>>> Iterator for Commands<I> {
    type Item = Result<(usize, String), ScriptError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.failed {
            return None;
        }
        let command = self.command();
        self.failed = matches!(command, Some(Err(_)));
        command
    }
}

/// The body being read: the line it opens on, and the text of its lines.
struct Open {
    number: usize,
    text: Vec<String>,
}

/// Splits a script into its commands: one per line, as `commands_of`
/// reads them. A body block (see `body`) is one command, `handler NAME
/// action BODY`, with the lines of its body as BODY, and counts for the
/// line it opens on. A line in a `with` block that starts with dots is
/// the command the dots stand for, written out in full. Blocks still
/// open at the end of the text close there.
pub fn read(text: &str) -> Result<Vec<Written>, ScriptError> {
    read_as(text, Reader::script())
}

/// Splits the body of an action into its commands as `read` splits a
/// script; in a body, `try` may stand in front of a line that opens a
/// block, and is kept in front of the command the block is.
pub fn read_body(text: &str) -> Result<Vec<Written>, ScriptError> {
    read_as(text, Reader::in_body())
}

/// The branches of an `if` block, from the text a command `if TEXT`
/// carries: its first line is the condition of the first branch, and the
/// lines after it the commands of the branches, which `elif CONDITION`
/// and `else` lines start. Each branch is its condition's words, none for
/// `else`, and its commands, read as `read_body` reads them; the numbers
/// are lines of the text, the condition's being 1.
pub fn read_branches(text: &str) -> Result<Vec<Branch>, ScriptError> {
    let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
    let condition = split(first).map_err(|reason| ScriptError { line: 1, reason })?;
    if condition.is_empty() {
        return Err(ScriptError {
            line: 1,
            reason: "`if` takes a condition: `if CONDITION`, written as a filter expression".to_string(),
        });
    }
    let mut branches = vec![(Some(condition), Vec::new())];
    for (number, text, words) in read_as(rest, Reader::in_branches())? {
        let number = number + 1;
        match words.first().map(String::as_str) {
            Some("elif") => branches.push((Some(words[1..].to_vec()), Vec::new())),
            Some("else") => branches.push((None, Vec::new())),
            _ => branches.last_mut().expect("a branch").1.push((number, text, words)),
        }
    }
    Ok(branches)
}

/// Reads the text of a `for` block: the words of its first line, `NAME
/// in VALUE`, and the commands of its body, numbered from the first line
/// as 1.
pub fn read_loop(text: &str) -> Result<(Vec<String>, Vec<Written>), ScriptError> {
    let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
    let head = split(first).map_err(|reason| ScriptError { line: 1, reason })?;
    match head.as_slice() {
        [name, word, _] if word == "in" && body::is_var_name(name) => {}
        _ => {
            return Err(ScriptError {
                line: 1,
                reason: body::FOR_FORM.to_string(),
            })
        }
    }
    let lines = read_as(rest, Reader::in_body())?
        .into_iter()
        .map(|(number, text, words)| (number + 1, text, words))
        .collect();
    Ok((head, lines))
}

/// The text of a command: as it is written, or written out in full when
/// it had dots in it.
fn text_of(command: &str, words: &[String]) -> String {
    match split(command) {
        Ok(written) if written == words => command.to_string(),
        _ => body::written(words),
    }
}

fn read_as(text: &str, mut reader: Reader) -> Result<Vec<Written>, ScriptError> {
    let mut script = Vec::new();
    let mut open: Option<Open> = None;
    let close = |open: Open, words: Vec<String>, script: &mut Vec<Written>| {
        let text = open.text.join("\n");
        if text.len() > MAX_COMMAND {
            return Err(ScriptError {
                line: open.number,
                reason: format!("the block is {} bytes long; the limit of a command is {MAX_COMMAND}", text.len()),
            });
        }
        script.push((open.number, text, words));
        Ok(())
    };
    for (number, command) in commands_of(text)? {
        let fail = |reason: String| ScriptError { line: number, reason };
        match reader.feed(&command).map_err(fail)? {
            Read::Nothing => {}
            Read::Command(words) => script.push((number, text_of(&command, &words), words)),
            Read::Opened { words, around: None } | Read::Block { words, around: None } => {
                open = Some(Open {
                    number,
                    text: vec![text_of(&command, &words)],
                })
            }
            // A branch of the `if` block whose lines are read.
            Read::Branch { words, around: None } => script.push((number, text_of(&command, &words), words)),
            Read::Closed(Some(words)) => {
                let mut block = open.take().expect("a body is open");
                block.text.push(command);
                close(block, words, &mut script)?;
            }
            Read::Line { .. } | Read::With | Read::Opened { .. } | Read::Block { .. } | Read::Branch { .. } | Read::Closed(None) => {
                if let Some(block) = open.as_mut() {
                    block.text.push(command);
                }
            }
        }
    }
    if let Some(words) = reader.finish() {
        close(open.take().expect("a body is open"), words, &mut script)?;
    }
    Ok(script)
}

/// Reads a script as `read` does. Every command must be one the control
/// socket takes, in its form.
pub fn parse(text: &str) -> Result<Vec<Line>, ScriptError> {
    let mut script = Vec::new();
    // The subs the lines so far define, which a line may call by name.
    let mut subs: Vec<String> = Vec::new();
    for (number, text, args) in read(text)? {
        let fail = |reason: String| ScriptError { line: number, reason };
        let request = Request::decode(request_line(&args).as_bytes()).map_err(fail)?;
        let request = settled(request, &subs).map_err(fail)?;
        if let Request::Sub(SubRequest::Define { name, .. }) = &request {
            if !subs.contains(name) {
                subs.push(name.clone());
            }
        }
        script.push(Line { number, text, request });
    }
    Ok(script)
}

/// A request with a call written without `call` settled against the subs
/// of `subs`: the call of one of them, and an unknown command otherwise.
pub fn settled(request: Request, subs: &[String]) -> Result<Request, String> {
    match request {
        Request::Spawn(inner) => settled(*inner, subs).map(|inner| Request::Spawn(Box::new(inner))),
        Request::Call {
            name,
            args,
            explicit: false,
        } => match subs.contains(&name) {
            true => Ok(Request::Call {
                name,
                args,
                explicit: true,
            }),
            false => Err(crate::control::unknown_command(&name)),
        },
        request => Ok(request),
    }
}

/// Whether a command is a setting command: one that works in every state
/// of the bot and moves nothing. Those at the head of the script are
/// carried out before the first login. A `sleep` is none, and `spawn`
/// leaves a command what it is.
pub fn is_setting(request: &Request) -> bool {
    match request {
        Request::Spawn(request) => is_setting(request),
        Request::Perms(_)
        | Request::Autoreply(_)
        | Request::Handler(_)
        | Request::Global(_)
        | Request::Sub(_)
        | Request::Local { .. }
        | Request::Xmpp(_) => true,
        Request::Rlv(rlv) => !matches!(rlv, RlvRequest::Cmd(_)),
        _ => false,
    }
}

/// How far the script has got.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Stage {
    /// The setting commands at its head are still to be carried out.
    Head,
    /// The rest waits for the config placement to be reached.
    Waiting,
    /// The rest is being carried out.
    Running,
    /// Nothing is left of it, or what was left has been given up.
    Done,
}

/// The script of one run of the bot.
pub struct Script {
    /// The commands not handed out yet.
    lines: VecDeque<Line>,
    stage: Stage,
}

impl Script {
    pub fn new(lines: Vec<Line>) -> Script {
        let stage = if lines.is_empty() { Stage::Done } else { Stage::Head };
        Script {
            lines: lines.into(),
            stage,
        }
    }

    /// The next setting command of the head. With the last of them handed
    /// out, the rest waits for the placement.
    pub fn next_head(&mut self) -> Option<Line> {
        if self.stage != Stage::Head {
            return None;
        }
        if self.lines.front().is_some_and(|line| is_setting(&line.request)) {
            return self.lines.pop_front();
        }
        self.stage = if self.lines.is_empty() { Stage::Done } else { Stage::Waiting };
        None
    }

    /// Whether a rest waits for the config placement to be reached.
    pub fn waiting(&self) -> bool {
        self.stage == Stage::Waiting
    }

    /// The config placement is reached: the rest may run. Returns whether
    /// there is one that waited for this.
    pub fn release(&mut self) -> bool {
        let waited = self.waiting();
        if waited {
            self.stage = Stage::Running;
        }
        waited
    }

    /// Whether the rest is being carried out.
    pub fn running(&self) -> bool {
        self.stage == Stage::Running
    }

    /// Gives up a rest that still waits for the placement. Returns the
    /// line of its first command and how many commands it had.
    pub fn give_up(&mut self) -> Option<(usize, usize)> {
        if !self.waiting() {
            return None;
        }
        self.stage = Stage::Done;
        let first = self.lines.front().map(|line| line.number)?;
        let left = self.lines.len();
        self.lines.clear();
        Some((first, left))
    }

    /// The next command of the running rest. After the last one the
    /// script is done.
    pub fn next_rest(&mut self) -> Option<Line> {
        if self.stage != Stage::Running {
            return None;
        }
        let line = self.lines.pop_front();
        if line.is_none() {
            self.stage = Stage::Done;
        }
        line
    }

    /// Stops the script where it is. Returns how many commands are left
    /// out.
    pub fn stop(&mut self) -> usize {
        self.stage = Stage::Done;
        let left = self.lines.len();
        self.lines.clear();
        left
    }
}

/// `count` commands, in words for the log.
pub fn commands(count: usize) -> String {
    match count {
        1 => "1 command".to_string(),
        count => format!("{count} commands"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::{AutoreplyRequest, HandlerForm, HandlerRequest, PermsRequest, RlvMode};

    fn requests(text: &str) -> Vec<Request> {
        parse(text).unwrap().into_iter().map(|line| line.request).collect()
    }

    fn refused(text: &str) -> ScriptError {
        parse(text).unwrap_err()
    }

    #[test]
    fn comments_and_blank_lines_are_skipped() {
        let script = parse("# settings\nrlv mode on\n\n  \t\n  # more\npersist\n").unwrap();
        assert_eq!(
            script,
            [
                Line {
                    number: 2,
                    text: "rlv mode on".into(),
                    request: Request::Rlv(RlvRequest::Mode(RlvMode::On)),
                },
                Line {
                    number: 6,
                    text: "persist".into(),
                    request: Request::Persist { location: None, sit: None },
                },
            ]
        );
    }

    #[test]
    fn a_comment_after_a_command_is_left_out() {
        // Scenario "A comment after a command".
        let script = parse("  say hello # to everyone\n").unwrap();
        assert_eq!(script[0].request, Request::Say("hello".into()));
        assert_eq!(script[0].text, "say hello");
        // Scenarios "Number sign inside a word" and "Number sign in quotes".
        assert_eq!(requests("say issue#1 is here"), [Request::Say("issue#1 is here".into())]);
        assert_eq!(requests("say \"#1 is here\""), [Request::Say("#1 is here".into())]);
        assert_eq!(requests("say ${a # b} c # d"), [Request::Say("${a # b} c".into())]);
    }

    #[test]
    fn a_number_sign_that_touches_a_word_is_text() {
        // Scenario "Number sign inside a command".
        assert_eq!(requests("say #1 is here"), [Request::Say("#1 is here".into())]);
        assert_eq!(requests("say #note: not a comment"), [Request::Say("#note: not a comment".into())]);
    }

    #[test]
    fn a_request_by_its_number_is_no_comment() {
        // Scenario "A request by its number".
        let script = parse("accept tp #7 # the second offer").unwrap();
        assert_eq!(
            script[0].request,
            Request::Accept {
                kind: "tp".into(),
                who: Some("#7".into()),
                pay: None,
                only: None,
            }
        );
    }

    #[test]
    fn a_comment_after_a_quote_of_two_lines_ends_the_command() {
        // Scenario "A comment after a quoted part of two lines".
        let script = parse("say \"one\ntwo\" # three \"\nsay four").unwrap();
        assert_eq!(script.len(), 2);
        assert_eq!(script[0].request, Request::Say("one\ntwo".into()));
        assert_eq!(script[1].number, 3);
        // A quote in a comment opens nothing.
        assert_eq!(requests("say hi # it's \"odd\nsay there").len(), 2);
    }

    #[test]
    fn a_line_end_inside_quotes_belongs_to_the_argument() {
        let script = parse("autoreply message \"I am a bot.\n# not a comment\n\nNobody reads this.\"\nsay hi\n").unwrap();
        assert_eq!(script.len(), 2);
        assert_eq!(
            script[0].request,
            Request::Autoreply(AutoreplyRequest::Message(
                "I am a bot.\n# not a comment\n\nNobody reads this.".into()
            ))
        );
        assert_eq!((script[0].number, script[1].number), (1, 5));
        // An escaped quote does not end the argument.
        assert_eq!(requests("say \"a \\\"b\nc\\\" d\""), [Request::Say("a \"b\nc\" d".into())]);
    }

    #[test]
    fn a_script_is_read_into_its_commands_as_they_are_written() {
        let script = read("# first\n  handler greet action \"\n  try im $ev.sender hello\n\"\n\nsay  hi there\n").unwrap();
        assert_eq!(script.len(), 2);
        let (number, text, args) = &script[0];
        assert_eq!(
            (*number, text.as_str()),
            (2, "handler greet action \"\n  try im $ev.sender hello\n\"")
        );
        assert_eq!(args[..], ["handler", "greet", "action", "\n  try im $ev.sender hello\n"]);
        assert_eq!(
            script[1],
            (6, "say  hi there".to_string(), vec!["say".into(), "hi".into(), "there".into()])
        );
        // What is no command of the control socket is still read here.
        assert_eq!(read("try im x y").unwrap()[0].2, ["try", "im", "x", "y"]);
        assert_eq!(read("say \"open").unwrap_err().line, 1);
    }

    fn action(name: &str, body: &str) -> Request {
        Request::Handler(HandlerRequest::On {
            name: name.into(),
            form: HandlerForm::Action(vec![body.into()]),
        })
    }

    #[test]
    fn a_block_is_one_command_that_counts_for_the_line_it_opens_on() {
        // Scenarios "A block in the script" and "A comment inside a block"
        // of `startup-script`, and "A block in the startup script" of
        // `handler-bodies`.
        let script =
            parse("handler test event im\nhandler test action\n  # tell them\n  say hi # now\nend\nhandler test enable\n").unwrap();
        assert_eq!(script.len(), 3);
        assert_eq!((script[1].number, &script[1].request), (2, &action("test", "say hi")));
        assert_eq!(script[1].text, "handler test action\nsay hi\nend");
        assert_eq!(script[2].number, 6);
        // The body is the lines between, which the quoted form has with
        // the line ends around them.
        let block = parse("handler greet action\ntry im $ev.sender hello\nim $ev.sender $params.message\nend").unwrap();
        assert_eq!(
            block[0].request,
            action("greet", "try im $ev.sender hello\nim $ev.sender $params.message")
        );
    }

    #[test]
    fn a_nested_block_stays_in_the_body_of_its_outer_block() {
        let script = parse(
            "handler test action\n    say \"starting timer\"\n    handler timer1 action\n       say \"tick tock\"\n       \
             sleep 1s\n    end action\n    handler timer1 enable\nend action\nhandler test enable",
        )
        .unwrap();
        assert_eq!(script.len(), 2);
        assert_eq!(
            script[0].request,
            action(
                "test",
                "say \"starting timer\"\nhandler timer1 action\nsay \"tick tock\"\nsleep 1s\nend action\nhandler timer1 enable"
            )
        );
        assert_eq!(script[1].number, 9);
    }

    #[test]
    fn quotes_inside_a_block_are_kept_as_written() {
        let script = parse("handler test action\nsay \"she said \\\"hi\\\"\"\nsay \"two\nlines\"\nend").unwrap();
        assert_eq!(script[0].request, action("test", "say \"she said \\\"hi\\\"\"\nsay \"two\nlines\""));
    }

    #[test]
    fn a_block_that_does_not_close_closes_at_the_end() {
        // Scenarios "A block that does not close" of `handler-bodies` and
        // "A block left open" of `startup-script`.
        let script = parse("say hi\n\n\nhandler test action\nsay hi\n").unwrap();
        assert_eq!((script[1].number, &script[1].request), (4, &action("test", "say hi")));
        let nested = parse("handler test action\nhandler t1 action\nsay hi\nend\n").unwrap();
        assert_eq!(nested[0].request, action("test", "handler t1 action\nsay hi\nend"));
    }

    #[test]
    fn a_with_block_gives_the_commands_its_dots_stand_for() {
        // Scenario "A with block in the script".
        let script = parse("with handler test\n. event im\n. action say hi # greet\n. enable\n").unwrap();
        let numbered: Vec<(usize, &str)> = script.iter().map(|line| (line.number, line.text.as_str())).collect();
        assert_eq!(
            numbered,
            [
                (2, "handler test event im"),
                (3, "handler test action say hi"),
                (4, "handler test enable")
            ]
        );
        assert!(script.iter().all(|line| is_setting(&line.request)));
        // Scenarios "A wrong command" and "Too many dots" of `with-blocks`.
        let wrong = refused("with sya\n. hello");
        assert_eq!(wrong.line, 2);
        assert!(wrong.reason.contains("`sya`"), "{}", wrong.reason);
        let dots = refused("with handler\n\n.. enable");
        assert_eq!(dots.line, 3);
        assert!(dots.reason.contains("1 `with` block is open"), "{}", dots.reason);
        // Scenario "Left open at the end".
        assert_eq!(parse("with handler greet\n. event im").unwrap().len(), 1);
    }

    #[test]
    fn the_example_of_the_proposal_reads() {
        let script = parse(
            "with handler
    with imding
    .. event im
    .. action ding bell.ogg local web
    .. enable
    end with
    with sttc
    .. event attachments_restored
    .. action
        sleep 3s
        with touch 1b85a31d-7074-3b45-93c4-791145313286 --prim
        with \"Eyes buttons\" --face
        .. 7          # touch 1b85... --prim \"Eyes buttons\" --face 7
        sleep 1s
        . staticposeF --face 4
        sleep 1s
        . BTN_Free
      end action      # closes the two `with` blocks of the body too
    .. enable
    end with
end with
",
        )
        .unwrap();
        let texts: Vec<&str> = script.iter().map(|line| line.text.lines().next().unwrap()).collect();
        assert_eq!(
            texts,
            [
                "handler imding event im",
                "handler imding action ding bell.ogg local web",
                "handler imding enable",
                "handler sttc event attachments_restored",
                "handler sttc action",
                "handler sttc enable"
            ]
        );
        assert_eq!(script[4].number, 9);
        let Request::Handler(HandlerRequest::On {
            form: HandlerForm::Action(body),
            ..
        }) = &script[4].request
        else {
            panic!("{:?}", script[4].request);
        };
        assert_eq!(body.len(), 1);
        let steps: Vec<String> = read_body(&body[0]).unwrap().into_iter().map(|(_, text, _)| text).collect();
        assert_eq!(
            steps,
            [
                "sleep 3s",
                "touch 1b85a31d-7074-3b45-93c4-791145313286 --prim \"Eyes buttons\" --face 7",
                "sleep 1s",
                "touch 1b85a31d-7074-3b45-93c4-791145313286 --prim staticposeF --face 4",
                "sleep 1s",
                "touch 1b85a31d-7074-3b45-93c4-791145313286 --prim BTN_Free"
            ]
        );
    }

    #[test]
    fn quit_is_refused_in_a_script_naming_shutdown() {
        for text in ["quit", "say done\nquit"] {
            let refused = parse(text).unwrap_err();
            assert_eq!(refused.line, text.lines().count());
            assert!(refused.reason.contains("`shutdown`"), "{}", refused.reason);
        }
    }

    #[test]
    fn end_with_nothing_open_is_refused() {
        let refused = refused("say hi\nend");
        assert_eq!(refused.line, 2);
        assert!(refused.reason.contains("no block is open"), "{}", refused.reason);
        assert!(self::refused("handler test action\nsay hi\nend\nend")
            .reason
            .contains("no block is open"));
    }

    #[test]
    fn the_dash_form_is_refused_in_a_script_and_inside_a_block() {
        let refused = refused("say hi\nhandler test action -");
        assert_eq!((refused.line, refused.reason.as_str()), (2, crate::body::DASH_FORM));
        let inside = self::refused("handler test action\nhandler t1 action -\nend");
        assert_eq!((inside.line, inside.reason.as_str()), (2, crate::body::DASH_FORM));
    }

    #[test]
    fn a_body_takes_try_in_front_of_a_block() {
        let body = read_body("say one\ntry handler t1 action\nsay two\nend\n").unwrap();
        assert_eq!(body.len(), 2);
        assert_eq!(body[1].2, ["try", "handler", "t1", "action", "say two"]);
        assert!(read_body("end").unwrap_err().reason.contains("no block is open"));
    }

    #[test]
    fn a_block_too_long_for_a_command_is_refused() {
        let lines = vec!["say ".to_string() + &"x".repeat(100); 90];
        let refused = refused(&format!("handler test action\n{}\nend", lines.join("\n")));
        assert_eq!(refused.line, 1);
        assert!(refused.reason.contains("8192"), "{}", refused.reason);
    }

    #[test]
    fn a_value_in_braces_is_one_argument_of_one_command() {
        // Scenario "A value in braces" of "Arguments of a command".
        let script = read("handler morning filter add ${ev.time.zone( \"UTC\" ).hour} == 8\nsay hi\n").unwrap();
        assert_eq!(script.len(), 2);
        assert_eq!(
            script[0].2[..],
            ["handler", "morning", "filter", "add", "${ev.time.zone( \"UTC\" ).hour}", "==", "8"]
        );
        let parsed = parse("handler morning filter add ${ev.time.zone( \"UTC\" ).hour} == 8").unwrap();
        assert!(
            matches!(
                parsed[..],
                [Line {
                    request: Request::Handler(_),
                    ..
                }]
            ),
            "{parsed:?}"
        );
    }

    #[test]
    fn a_line_end_between_quotes_inside_braces_joins_the_next_line() {
        let script = read("say ${a \"b\nc\"} d\nsay e\n").unwrap();
        assert_eq!(script.len(), 2);
        assert_eq!(script[0].2[..], ["say", "${a \"b\nc\"}", "d"]);
        assert_eq!(script[1].0, 3);
        // As one outside braces does.
        assert_eq!(read("say a \"b\nc\" d\nsay e\n").unwrap()[0].2[..], ["say", "a", "b\nc", "d"]);
    }

    #[test]
    fn a_line_that_ends_inside_braces_is_one_command() {
        // `code_of` and `split` agree: the braces are not closed, so
        // `${` is text and the line is a command of its own.
        let script = read("say ${a b\nsay c}\n").unwrap();
        assert_eq!(script.len(), 2);
        assert_eq!(script[0].2[..], ["say", "${a", "b"]);
        assert_eq!(script[1].2[..], ["say", "c}"]);
        assert_eq!(code_of("say ${a b", false), ("say ${a b", false));
    }

    #[test]
    fn a_script_without_commands_is_valid() {
        assert_eq!(parse("").unwrap(), []);
        assert_eq!(parse("\n\n").unwrap(), []);
        assert_eq!(parse("# one\n  # two\n").unwrap(), []);
    }

    #[test]
    fn carriage_returns_before_line_feeds_are_dropped() {
        assert_eq!(
            requests("rlv mode on\r\nsay \"a\r\nb\"\r\n"),
            [Request::Rlv(RlvRequest::Mode(RlvMode::On)), Request::Say("a\nb".into())]
        );
    }

    #[test]
    fn arguments_are_split_as_the_control_contact_splits_them() {
        assert_eq!(
            requests("perms autoaccept tp \"Jane Doe\""),
            [Request::Perms(PermsRequest::Autoaccept {
                kind: "tp".into(),
                who: vec!["Jane Doe".into()],
            })]
        );
        assert_eq!(
            requests("autoreply message back in  an hour"),
            [Request::Autoreply(AutoreplyRequest::Message("back in an hour".into()))]
        );
        assert_eq!(
            requests("say \"she said \\\"hi\\\" and left\""),
            [Request::Say("she said \"hi\" and left".into())]
        );
        assert_eq!(requests("\tsay a\tb"), [Request::Say("a b".into())]);
    }

    #[test]
    fn every_command_of_the_control_socket_is_taken() {
        assert_eq!(
            requests("anim play \"Animations/Wave\"\nscan 20 -s\nshutdown"),
            [
                Request::Anim {
                    stop: false,
                    item: "Animations/Wave".into(),
                },
                Request::Scan(vec!["20".into(), "-s".into()]),
                Request::Shutdown,
            ]
        );
    }

    #[test]
    fn what_the_control_socket_does_not_take_is_refused_with_its_line() {
        let error = refused("rlv mode on\n\nhelp\n");
        assert_eq!(error.line, 3);
        assert!(error.reason.contains("unknown command `help`"), "{}", error.reason);
        let error = refused("rslbot ctl rlv mode on");
        assert!(error.reason.contains("unknown command `rslbot`"), "{}", error.reason);
        let error = refused("say hi\nsit\n");
        assert_eq!(error.line, 2);
        assert!(error.reason.contains("`sit` takes 1 argument"), "{}", error.reason);
        let error = refused("rlv mode loud");
        assert!(error.reason.contains("`rlv mode` takes"), "{}", error.reason);
        // A prim of a touch: named, or the script is not in its form.
        let error = refused("touch 6f1d2c4e-0000-4000-8000-000000000001 --prim");
        assert!(error.reason.contains("`--prim` takes one name"), "{}", error.reason);
        let item = "6f1d2c4e-0000-4000-8000-000000000001";
        let aim = crate::control::Aim {
            prim: Some("Play".into()),
            click: russel_protocol::udp::messages::Click {
                face: 3,
                ..Default::default()
            },
        };
        assert_eq!(
            requests(&format!("touch {item} --prim Play --face 3")),
            [Request::Touch(item.into(), aim)]
        );
    }

    #[test]
    fn an_unclosed_quote_is_refused_with_the_line_it_starts_on() {
        let error = refused("say one\nim \"Jane Doe hi\nsay two\n");
        assert_eq!(error.line, 2);
        assert!(error.reason.contains("quote"), "{}", error.reason);
    }

    #[test]
    fn a_command_that_is_too_long_is_refused() {
        let error = refused(&format!("say hi\nsay {}\n", "x".repeat(8192)));
        assert_eq!(error.line, 2);
        assert!(error.reason.contains("8192"), "{}", error.reason);
    }

    #[test]
    fn setting_commands_are_perms_autoreply_handler_xmpp_and_rlv_but_rlv_cmd() {
        for line in [
            "perms autoaccept anim all",
            "perms revoke anim all",
            "perms status",
            "autoreply message Away",
            "autoreply pause 2h",
            "autoreply off",
            "handler list",
            "handler greet event im:avatar",
            "handler greet action im $ev.sender hello",
            "handler greet pause start",
            "handler greet enable",
            "handler greet show",
            "rlv mode on",
            "rlv persist follow",
            "rlv persist override sit tp",
            "rlv status",
            "rlv reset",
            "xmpp enable dialogs groups",
            "xmpp disable local",
            "xmpp objects channel",
            "xmpp status",
            "global",
            "global trusted type set<Avatar>",
            "global trusted add \"Jane Doe\"",
            "global trusted remove jane.doe",
            "global trusted set jane.doe",
            "global trusted clear",
            "global trusted show",
            "global trusted delete",
            "handler tp param trusted type set<Avatar>",
            "handler tp param",
        ] {
            assert!(is_setting(&requests(line)[0]), "{line}");
        }
        for line in ["rlv cmd @versionnum=5", "persist cfg cfg", "home", "say hi", "status", "shutdown"] {
            assert!(!is_setting(&requests(line)[0]), "{line}");
        }
    }

    #[test]
    fn a_sleep_is_read_and_a_wrong_one_refused_with_its_line() {
        assert_eq!(requests("sleep 5s"), [Request::Sleep(std::time::Duration::from_secs(5))]);
        // Scenario "Not a duration" of "Sleep command".
        let error = refused("say one\nsleep soon\nsay two\n");
        assert_eq!(error.line, 2);
        assert!(error.reason.contains("`soon` is not a duration"), "{}", error.reason);
        // Scenario "A sleep" of "What spawn does not take".
        let error = refused("rlv mode on\nspawn sleep 5s\n");
        assert_eq!(error.line, 2);
        assert!(error.reason.contains("a `sleep` is not spawned"), "{}", error.reason);
    }

    #[test]
    fn a_sleep_is_no_setting_command_and_spawn_leaves_a_command_what_it_is() {
        assert!(!is_setting(&requests("sleep 5s")[0]));
        assert!(is_setting(&requests("spawn rlv mode on")[0]));
        assert!(!is_setting(&requests("spawn say hi")[0]));
        // Scenario "A sleep at the head" of "Sleep is no setting command".
        let mut script = script("rlv mode on\nsleep 5s\nperms autoaccept tp \"Jane Doe\"\n");
        assert_eq!(head(&mut script), ["rlv mode on"]);
        assert!(script.release());
        assert_eq!(script.next_rest().map(|line| line.text).as_deref(), Some("sleep 5s"));
    }

    fn script(text: &str) -> Script {
        Script::new(parse(text).unwrap())
    }

    fn head(script: &mut Script) -> Vec<String> {
        std::iter::from_fn(|| script.next_head()).map(|line| line.text).collect()
    }

    #[test]
    fn a_script_of_settings_only_has_no_rest() {
        let mut script = script("rlv mode on\nperms autoaccept anim all\n");
        assert_eq!(head(&mut script), ["rlv mode on", "perms autoaccept anim all"]);
        assert!(!script.waiting() && !script.running());
        assert!(!script.release());
        assert_eq!(script.next_rest(), None);
        assert_eq!(script.give_up(), None);
    }

    #[test]
    fn the_head_ends_at_the_first_other_command() {
        let mut late = script("say hello\nrlv mode on\n");
        assert_eq!(head(&mut late), Vec::<String>::new());
        assert!(late.waiting());
        let mut cmd = script("rlv mode on\nrlv cmd @versionnum=5\nrlv persist follow\n");
        assert_eq!(head(&mut cmd), ["rlv mode on"]);
        assert!(cmd.waiting());
        // The rest keeps its order, setting commands included.
        assert!(cmd.release());
        assert_eq!(cmd.next_rest().map(|line| line.text).as_deref(), Some("rlv cmd @versionnum=5"));
        assert_eq!(cmd.next_rest().map(|line| line.text).as_deref(), Some("rlv persist follow"));
        assert_eq!(cmd.next_rest(), None);
        assert!(!cmd.running());
    }

    #[test]
    fn an_empty_script_is_done_from_the_start() {
        let mut script = script("# nothing\n");
        assert!(!script.waiting());
        assert_eq!(script.next_head(), None);
        assert!(!script.release());
    }

    #[test]
    fn the_rest_is_handed_out_in_order_once_it_may_run() {
        let mut script = script("say one\nsay two\n");
        // Nothing waits for the placement before the head has been dealt with.
        assert!(!script.waiting() && !script.release());
        assert_eq!(script.next_head(), None);
        // Nothing is handed out before the placement is reached.
        assert_eq!(script.next_rest(), None);
        assert!(script.release());
        assert!(script.running());
        assert_eq!(script.next_rest().map(|line| line.number), Some(1));
        assert_eq!(script.next_rest().map(|line| line.number), Some(2));
        assert!(script.running());
        assert_eq!(script.next_rest(), None);
        assert!(!script.running());
    }

    #[test]
    fn a_stopped_script_says_how_much_it_left_out() {
        let mut script = script("say one\nsay two\nsay three\n");
        script.next_head();
        script.release();
        assert_eq!(script.next_rest().map(|line| line.number), Some(1));
        assert_eq!(script.stop(), 2);
        assert_eq!(script.next_rest(), None);
        assert!(!script.running());
    }

    #[test]
    fn a_waiting_rest_can_be_given_up_and_a_running_one_cannot() {
        let mut waiting = script("rlv mode on\n\nsay one\nsay two\n");
        head(&mut waiting);
        assert_eq!(waiting.give_up(), Some((3, 2)));
        assert_eq!(waiting.give_up(), None);
        assert!(!waiting.release());
        let mut running = script("say one\nsay two\n");
        running.next_head();
        running.release();
        assert_eq!(running.give_up(), None);
        assert_eq!(running.next_rest().map(|line| line.number), Some(1));
    }

    #[test]
    fn counts_are_said_in_words() {
        assert_eq!(commands(1), "1 command");
        assert_eq!(commands(3), "3 commands");
    }

    // ------------------------------------------------------- subs and ifs

    #[test]
    fn a_sub_and_its_call() {
        // Scenario "A sub and its call".
        let script = parse("sub wave who:Avatar\nim $params.who hello\nend sub\nwave \"Jane Doe\"\n").unwrap();
        let lines: Vec<(usize, &Request)> = script.iter().map(|line| (line.number, &line.request)).collect();
        assert_eq!(
            lines,
            [
                (
                    1,
                    &Request::Sub(SubRequest::Define {
                        name: "wave".to_string(),
                        params: vec!["who:Avatar".to_string()],
                        body: "im $params.who hello".to_string()
                    })
                ),
                (
                    4,
                    &Request::Call {
                        name: "wave".to_string(),
                        args: vec!["Jane Doe".to_string()],
                        explicit: true
                    }
                )
            ]
        );
        // `call` in front, and `spawn` in front of the name.
        assert_eq!(requests("call wave x").len(), 1);
        assert!(matches!(
            &requests("sub wave who:Avatar\nend\nspawn wave x\n")[1],
            Request::Spawn(call) if matches!(**call, Request::Call { explicit: true, .. })
        ));
    }

    #[test]
    fn a_call_before_the_sub() {
        // Scenario "A call before the sub".
        let error = refused("wave \"Jane Doe\"\nsub wave who:Avatar\nim $params.who hello\nend sub\n");
        assert_eq!(error.line, 1);
        assert!(
            error.reason.contains("unknown command `wave`") && error.reason.contains("`call"),
            "{}",
            error.reason
        );
    }

    #[test]
    fn an_if_block_in_the_script() {
        // Scenario "An if block in the script".
        let text = "say one\nsay two\nsay three\nsay four\nif $globals.mode == quiet\nsay ready\nelse\nshout ready\nend if\n";
        let script = parse(text).unwrap();
        assert_eq!(script.len(), 5);
        assert_eq!(script[4].number, 5);
        assert_eq!(
            script[4].request,
            Request::If("$globals.mode == quiet\nsay ready\nelse\nshout ready".to_string())
        );
        assert_eq!(script[4].text, "if $globals.mode == quiet\nsay ready\nelse\nshout ready\nend if");
    }

    #[test]
    fn a_local_of_the_script_is_a_setting_command() {
        // Scenario "A local of the script before the first login".
        let text = "local vips type set<Avatar>\nlocal vips add \"Jane Doe\"\nhandler greet param vips type set<Avatar>\n";
        let script = parse(text).unwrap();
        assert_eq!(script.len(), 3);
        assert!(script.iter().all(|line| is_setting(&line.request)));
        // A top-level `for` block is one command and no setting one.
        let script = parse("for av in $friends\nim $locals.av hi\nend for\n").unwrap();
        assert_eq!(script.len(), 1);
        assert_eq!(script[0].request, Request::For("av in $friends\nim $locals.av hi".to_string()));
        assert!(!is_setting(&script[0].request));
        // `return` outside a block stops the script there.
        let error = refused("say hi\nreturn\n");
        assert_eq!((error.line, error.reason.as_str()), (2, crate::body::RETURN_OUTSIDE));
    }

    #[test]
    fn the_dash_form_of_a_sub_is_refused() {
        let error = refused("sub wave who:Avatar -\n");
        assert_eq!((error.line, error.reason.as_str()), (1, crate::body::SUB_DASH_FORM));
    }

    #[test]
    fn subs_from_the_start() {
        // Scenario "Subs from the start".
        let mut script = script(
            "sub hello who:Avatar\nim $params.who hello\nend sub\nhandler greet event im:avatar\n\
             handler greet action call hello $ev.sender\nhandler greet enable\n",
        );
        assert_eq!(head(&mut script).len(), 4);
        assert!(!script.waiting());
    }

    #[test]
    fn an_if_block_ends_the_head() {
        // Scenario "An if block ends the head", and a call.
        let mut script = script("rlv mode on\nif $globals.mode == quiet\nsay ready\nend if\nperms autoaccept tp \"Jane Doe\"\n");
        assert_eq!(head(&mut script), ["rlv mode on"]);
        assert!(script.waiting());
        let mut called = script_of_call();
        assert_eq!(head(&mut called).len(), 1, "the sub, and not its call");
    }

    fn script_of_call() -> Script {
        script("sub twice\nsay one\nend sub\ncall twice\nrlv mode on\n")
    }

    #[test]
    fn the_branches_of_an_if_text() {
        let branches =
            read_branches("$ev.text == one\nsay 1\nelif $ev.text == two\nsay 2\nelse\nif $ev.text == x\nsay x\nend if\nsay many").unwrap();
        type Shape = (Option<Vec<String>>, Vec<(usize, Vec<String>)>);
        let shape: Vec<Shape> = branches
            .into_iter()
            .map(|(condition, lines)| (condition, lines.into_iter().map(|(number, _, words)| (number, words)).collect()))
            .collect();
        let words = |text: &str| split(text).unwrap();
        assert_eq!(
            shape,
            [
                (Some(words("$ev.text == one")), vec![(2, words("say 1"))]),
                (Some(words("$ev.text == two")), vec![(4, words("say 2"))]),
                (
                    None,
                    vec![
                        (6, vec!["if".to_string(), "$ev.text == x\nsay x".to_string()]),
                        (9, words("say many"))
                    ]
                ),
            ]
        );
        assert!(read_branches("").is_err());
        assert!(read_branches("$ev.text == one\nelse\nelse").is_err());
    }
}
