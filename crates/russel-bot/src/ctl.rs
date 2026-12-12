//! `rslbot ctl` with no command: commands typed at a prompt or read as a
//! script from standard input. And `rslbot ctl handler NAME action` and
//! `rslbot ctl handler NAME action -`: the body of an action written in
//! the terminal one line at a time, read line by line from a pipe, or
//! read whole from standard input.

use russel_core::body::{LineChecker, Read as Did, Reader, StepCheck};
use russel_core::control::{request_line, split, Request, Response, CTL_USAGE, MAX_COMMAND};
use russel_core::startup::Commands;
use std::io::{BufRead, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Asks the bot: the words of one command, and its answer.
pub type Ask<'a> = dyn FnMut(&[String]) -> Result<Response, String> + 'a;

/// What was entered at a prompt.
#[derive(Debug, Clone, PartialEq)]
pub enum Entered {
    /// A line.
    Line(String),
    /// Ctrl-C.
    Interrupted,
    /// Ctrl-D, or the end of the terminal.
    Ended,
}

/// Where the lines come from in a terminal.
pub trait Source {
    /// The next line, with `prompt` in front of it and `initial` already
    /// written in it, the cursor at its end.
    fn line(&mut self, prompt: &str, initial: &str) -> Entered;
}

/// Lets time pass for a `sleep`.
pub trait Sleep {
    fn sleep(&mut self, duration: Duration);
}

/// What standard input is.
pub enum Input<'a> {
    /// A terminal, which asks for each line.
    Terminal(&'a mut dyn Source),
    /// Anything else: a pipe or a file.
    Pipe(&'a mut dyn BufRead),
}

/// The forms of `handler` that take a body: the handler's name, and
/// whether it is the form with `-`.
pub fn body_form(args: &[String]) -> Option<(&str, bool)> {
    match args {
        [handler, name, action] if handler == "handler" && action == "action" => Some((name, false)),
        [handler, name, action, dash] if handler == "handler" && action == "action" && dash == "-" => Some((name, true)),
        _ => None,
    }
}

const GAVE_UP: &str = "rslbot: nothing was set";

/// `rslbot ctl handler NAME action`, with `input` as standard input.
/// Returns the exit status.
pub fn write_body(name: &str, input: Input, check: StepCheck, ask: &mut Ask, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    // Whether there is such a handler: asked before a line is written.
    let probe = ["handler", name, "show"].map(str::to_string);
    match ask(&probe) {
        Ok(Response::Ok(_)) => {}
        answer => return russel_core::control::report(answer, out, err),
    }
    let mut checker = LineChecker::new(name, check);
    match input {
        Input::Terminal(source) => {
            let _ = writeln!(err, "write the handler body");
            let mut initial = String::new();
            while !checker.done() {
                let prompt = format!("{} ", checker.prompt());
                let Entered::Line(line) = source.line(&prompt, &initial) else {
                    let _ = writeln!(err, "{GAVE_UP}");
                    return 1;
                };
                if line.trim() == "cancel" {
                    let _ = writeln!(err, "{GAVE_UP}");
                    return 1;
                }
                initial = match checker.feed(&line) {
                    Ok(_) => String::new(),
                    Err(reason) => {
                        let _ = writeln!(err, "rslbot: {reason}");
                        line
                    }
                };
            }
        }
        Input::Pipe(reader) => {
            for (index, line) in reader.lines().enumerate() {
                let line = match line {
                    Ok(line) => line,
                    Err(e) => {
                        let _ = writeln!(err, "rslbot: cannot read standard input: {e}");
                        return 1;
                    }
                };
                if let Err(reason) = checker.feed(&line) {
                    let _ = writeln!(err, "rslbot: line {}: {reason}", index + 1);
                    return 1;
                }
                if checker.done() {
                    break;
                }
            }
            // The blocks still open close at the end of the input.
            checker.finish();
        }
    }
    let command = ["handler", name, "action"].map(str::to_string);
    send(command, checker.body(), ask, out, err)
}

/// `rslbot ctl handler NAME action -`: standard input, to its end, as
/// the body. Returns the exit status.
pub fn read_body(name: &str, input: &mut dyn Read, ask: &mut Ask, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let mut body = String::new();
    if let Err(e) = input.read_to_string(&mut body) {
        let _ = writeln!(err, "rslbot: cannot read standard input: {e}");
        return 1;
    }
    let command = ["handler", name, "action"].map(str::to_string);
    send(command, body, ask, out, err)
}

/// Sends `handler NAME action BODY`, unless it is too long for a command.
fn send(command: [String; 3], body: String, ask: &mut Ask, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let mut args = command.to_vec();
    args.push(body);
    if let Err(reason) = fits(&args) {
        let _ = writeln!(err, "rslbot: {reason}");
        return 1;
    }
    russel_core::control::report(ask(&args), out, err)
}

/// Whether a command with a body is short enough to be sent.
fn fits(args: &[String]) -> Result<(), String> {
    let length = request_line(args).len();
    if length > MAX_COMMAND {
        return Err(format!(
            "the command is {length} bytes long with its body; the limit of a command is {MAX_COMMAND}"
        ));
    }
    Ok(())
}

/// The commands `help` lists at the prompt: those of `rslbot ctl
/// --help`, with no `rslbot ctl` in front of them.
pub fn commands_help() -> String {
    let usage = CTL_USAGE.lines().take_while(|line| !line.is_empty());
    let commands = usage.filter_map(|line| {
        let line = line.trim_start_matches("Usage:").trim_start();
        let command = line.strip_prefix("rslbot ctl")?.trim_start();
        command.starts_with(|first: char| first.is_ascii_lowercase()).then_some(command)
    });
    commands.collect::<Vec<_>>().join("\n")
}

/// What became of a line given to the shell.
#[derive(Debug, PartialEq)]
enum Step {
    /// It was taken: carried out, or kept in a block.
    Taken,
    /// It leaves the shell.
    Leave,
    /// It cannot be taken as it is: nothing was sent, and nothing changed.
    Wrong(String),
    /// The bot refused it, or could not be asked; for a body, with the
    /// line it opened on.
    Refused(String, Option<usize>),
}

/// The commands of one run of `rslbot ctl` with no command, and the
/// blocks open among them.
struct Shell<'a, 'b> {
    reader: Reader,
    /// The line the outer body opened on.
    opened: usize,
    check: StepCheck,
    ask: &'a mut Ask<'b>,
    sleep: &'a mut dyn Sleep,
    out: &'a mut dyn Write,
}

/// `rslbot ctl` with no command, with `input` as standard input: the
/// prompt in a terminal, a script from anything else. Returns the exit
/// status.
pub fn shell(
    input: Input,
    check: StepCheck,
    ask: &mut Ask,
    sleep: &mut dyn Sleep,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let mut shell = Shell {
        reader: Reader::new(),
        opened: 0,
        check,
        ask,
        sleep,
        out,
    };
    match input {
        Input::Terminal(source) => shell.prompt(source, err),
        Input::Pipe(lines) => shell.script(lines, err),
    }
}

impl Shell<'_, '_> {
    fn in_body(&self) -> bool {
        self.reader.inner_body().is_some()
    }

    /// The prompt: `rslbot> `, or one `>` for each open block.
    fn prompt_text(&self) -> String {
        match self.reader.depth() {
            0 => "rslbot> ".to_string(),
            depth => format!("{} ", ">".repeat(depth)),
        }
    }

    /// Closes every open block, giving up a body being written.
    fn give_up(&mut self, err: &mut dyn Write) {
        if self.in_body() {
            let _ = writeln!(err, "{GAVE_UP}");
        }
        self.reader = Reader::new();
    }

    fn prompt(&mut self, source: &mut dyn Source, err: &mut dyn Write) -> i32 {
        let mut initial = String::new();
        loop {
            let line = match source.line(&self.prompt_text(), &initial) {
                Entered::Line(line) => line,
                Entered::Ended if self.reader.depth() == 0 => return 0,
                Entered::Interrupted if !self.in_body() => {
                    initial.clear();
                    continue;
                }
                Entered::Ended | Entered::Interrupted => {
                    self.give_up(err);
                    initial.clear();
                    continue;
                }
            };
            initial.clear();
            if self.in_body() && split(&line).is_ok_and(|words| words == ["cancel"]) {
                self.give_up(err);
                continue;
            }
            match self.take(&line, 0, true) {
                Step::Taken => {}
                Step::Leave => return 0,
                Step::Wrong(reason) => {
                    let _ = writeln!(err, "rslbot: {reason}");
                    initial = line;
                }
                Step::Refused(reason, _) => {
                    let _ = writeln!(err, "rslbot: {reason}");
                }
            }
        }
    }

    fn script(&mut self, input: &mut dyn BufRead, err: &mut dyn Write) -> i32 {
        let lines = input.lines().map(|line| line.map_err(|e| format!("cannot read standard input: {e}")));
        for command in Commands::new(lines) {
            let (number, command) = match command {
                Ok(command) => command,
                Err(error) => {
                    let _ = writeln!(err, "rslbot: line {}: {}", error.line, error.reason);
                    return 1;
                }
            };
            match self.take(&command, number, false) {
                Step::Taken => {}
                Step::Leave => return 0,
                Step::Wrong(reason) | Step::Refused(reason, None) => {
                    let _ = writeln!(err, "rslbot: line {number}: {reason}");
                    return 1;
                }
                Step::Refused(reason, Some(line)) => {
                    let _ = writeln!(err, "rslbot: line {line}: {reason}");
                    return 1;
                }
            }
        }
        // The blocks still open close at the end of the input.
        if let Some(command) = self.reader.finish() {
            if let Step::Refused(reason, line) = self.send(&command, Some(self.opened)) {
                let _ = writeln!(err, "rslbot: line {}: {reason}", line.unwrap_or(self.opened));
                return 1;
            }
        }
        0
    }

    /// Takes one command as it is written, which starts on the line
    /// `number` of a script.
    fn take(&mut self, line: &str, number: usize, interactive: bool) -> Step {
        let words = match split(line) {
            Ok(words) => words,
            Err(reason) => return Step::Wrong(reason),
        };
        if !self.in_body() {
            let alone: Vec<&str> = words.iter().map(String::as_str).collect();
            match alone[..] {
                ["exit"] | ["quit"] => return Step::Leave,
                ["end"] if interactive && self.reader.depth() == 0 => return Step::Leave,
                ["help"] if interactive => {
                    let _ = writeln!(self.out, "{}", commands_help());
                    return Step::Taken;
                }
                _ => {}
            }
        }
        let mut next = self.reader.clone();
        let read = match next.feed(line) {
            Ok(read) => read,
            Err(reason) => return Step::Wrong(reason),
        };
        let checked = match &read {
            Did::Line { words, handler } => (self.check)(handler, words),
            Did::Opened { words, around: Some(around) } => (self.check)(around, words),
            _ => Ok(()),
        };
        if let Err(reason) = checked {
            return Step::Wrong(reason);
        }
        match read {
            Did::Command(words) => {
                let request = match Request::decode(request_line(&words).as_bytes()) {
                    Ok(request) => request,
                    Err(reason) => return Step::Wrong(reason),
                };
                self.reader = next;
                if let Request::Sleep(duration) = request {
                    self.sleep.sleep(duration);
                    return Step::Taken;
                }
                self.send(&words, None)
            }
            Did::Opened { words, around: None } => {
                // Whether there is such a handler: asked before a line of
                // its body is written.
                let probe = ["handler", words[1].as_str(), "show"].map(str::to_string);
                match (self.ask)(&probe) {
                    Ok(Response::Ok(_)) => {}
                    Ok(Response::Error(reason)) | Err(reason) => return Step::Wrong(reason),
                }
                self.reader = next;
                self.opened = number;
                Step::Taken
            }
            Did::Closed(Some(command)) => {
                self.reader = next;
                self.send(&command, Some(self.opened))
            }
            _ => {
                self.reader = next;
                Step::Taken
            }
        }
    }

    /// Sends a command and prints its answer; `opened` is the line a body
    /// opened on, when it is a body.
    fn send(&mut self, args: &[String], opened: Option<usize>) -> Step {
        if let Err(reason) = fits(args) {
            return Step::Refused(reason, opened);
        }
        match (self.ask)(args) {
            Ok(Response::Ok(text)) => {
                if let Some(text) = text {
                    let _ = writeln!(self.out, "{text}");
                }
                Step::Taken
            }
            Ok(Response::Error(reason)) | Err(reason) => Step::Refused(reason, opened),
        }
    }
}

/// Whether a `sleep` is going on, and whether Ctrl-C has ended it.
static SLEEPING: AtomicBool = AtomicBool::new(false);
static WOKEN: AtomicBool = AtomicBool::new(false);

/// The clock of the shell: a `sleep` waits on it. At the prompt, Ctrl-C
/// ends a sleep early; at any other time it ends `rslbot ctl`, as it
/// would without the shell.
pub struct Clock;

impl Clock {
    /// The clock for the prompt, when `terminal` says it is one.
    pub fn new(terminal: bool) -> Clock {
        if terminal {
            let _ = ctrlc::set_handler(|| {
                if SLEEPING.load(Ordering::SeqCst) {
                    WOKEN.store(true, Ordering::SeqCst);
                } else {
                    std::process::exit(130);
                }
            });
        }
        Clock
    }
}

impl Sleep for Clock {
    fn sleep(&mut self, duration: Duration) {
        WOKEN.store(false, Ordering::SeqCst);
        SLEEPING.store(true, Ordering::SeqCst);
        let end = Instant::now() + duration;
        while !WOKEN.load(Ordering::SeqCst) {
            let now = Instant::now();
            if now >= end {
                break;
            }
            std::thread::sleep((end - now).min(Duration::from_millis(50)));
        }
        SLEEPING.store(false, Ordering::SeqCst);
    }
}

/// The check of a line of a body that `rslbot ctl` makes: the one the
/// bot makes when the action is set.
pub fn step_check() -> StepCheck {
    Arc::new(russel_handlers::scripted::check_step)
}

/// The terminal, through `rustyline`: the prompt and the line on the
/// terminal itself, so that standard output holds the answer alone.
pub struct Terminal {
    editor: rustyline::DefaultEditor,
}

impl Terminal {
    pub fn new() -> Result<Terminal, String> {
        let config = rustyline::Config::builder()
            .behavior(rustyline::Behavior::PreferTerm)
            .auto_add_history(true)
            .build();
        let editor = rustyline::DefaultEditor::with_config(config).map_err(|e| format!("cannot use the terminal: {e}"))?;
        Ok(Terminal { editor })
    }
}

impl Source for Terminal {
    fn line(&mut self, prompt: &str, initial: &str) -> Entered {
        match self.editor.readline_with_initial(prompt, (initial, "")) {
            Ok(line) => Entered::Line(line),
            Err(rustyline::error::ReadlineError::Interrupted) => Entered::Interrupted,
            Err(_) => Entered::Ended,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use russel_core::body;
    use std::collections::VecDeque;

    /// A terminal that types `lines`, a `None` among them for Ctrl-D, and
    /// keeps what it was shown.
    #[derive(Default)]
    struct Typed {
        lines: VecDeque<Entered>,
        shown: Vec<(String, String)>,
    }

    impl Typed {
        fn new(lines: &[Option<&str>]) -> Typed {
            let entered = lines.iter().map(|line| match line {
                Some(line) => Entered::Line(line.to_string()),
                None => Entered::Ended,
            });
            Typed {
                lines: entered.collect(),
                shown: Vec::new(),
            }
        }

        /// The prompts shown.
        fn prompts(&self) -> Vec<&str> {
            self.shown.iter().map(|(prompt, _)| prompt.as_str()).collect()
        }
    }

    impl Source for Typed {
        fn line(&mut self, prompt: &str, initial: &str) -> Entered {
            self.shown.push((prompt.to_string(), initial.to_string()));
            self.lines.pop_front().expect("a line is asked for once the lines are typed")
        }
    }

    /// A bot with the handlers `names` that takes every body: what it
    /// was sent, and the answers it gives.
    struct Bot {
        names: Vec<&'static str>,
        sent: Vec<Vec<String>>,
        refuse_bodies: Option<&'static str>,
    }

    impl Bot {
        fn new(names: &[&'static str]) -> Bot {
            Bot {
                names: names.to_vec(),
                sent: Vec::new(),
                refuse_bodies: None,
            }
        }

        fn ask(&mut self, args: &[String]) -> Result<Response, String> {
            self.sent.push(args.to_vec());
            let name = &args[1];
            if !self.names.contains(&name.as_str()) {
                return Ok(Response::Error(format!("there is no handler `{name}`")));
            }
            match (args[2].as_str(), self.refuse_bodies) {
                ("show", _) => Ok(Response::Ok(Some(format!("handler {name}: disabled")))),
                ("action", Some(reason)) => Ok(Response::Error(reason.to_string())),
                ("action", None) => Ok(Response::Ok(Some(format!("handler {name}: action: ...")))),
                _ => panic!("not asked: {args:?}"),
            }
        }

        /// The bodies sent.
        fn bodies(&self) -> Vec<&str> {
            let bodies = self.sent.iter().filter(|args| args[2] == "action");
            bodies.map(|args| args[3].as_str()).collect()
        }
    }

    /// The check of a line: `quit` and `sya` are refused.
    fn check() -> StepCheck {
        Arc::new(|_: &str, words: &[String]| match words[0].as_str() {
            "shutdown" => Err("`shutdown` is no command for an action".to_string()),
            "sya" => Err("`sya` is no command".to_string()),
            _ => Ok(()),
        })
    }

    struct Run {
        status: i32,
        out: String,
        err: String,
    }

    fn typed(bot: &mut Bot, name: &str, terminal: &mut Typed) -> Run {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = write_body(
            name,
            Input::Terminal(terminal),
            check(),
            &mut |args| bot.ask(args),
            &mut out,
            &mut err,
        );
        Run {
            status,
            out: String::from_utf8(out).unwrap(),
            err: String::from_utf8(err).unwrap(),
        }
    }

    fn piped(bot: &mut Bot, name: &str, text: &str) -> Run {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut reader = text.as_bytes();
        let status = write_body(
            name,
            Input::Pipe(&mut reader),
            check(),
            &mut |args| bot.ask(args),
            &mut out,
            &mut err,
        );
        Run {
            status,
            out: String::from_utf8(out).unwrap(),
            err: String::from_utf8(err).unwrap(),
        }
    }

    fn whole(bot: &mut Bot, name: &str, text: &str) -> Run {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut reader = text.as_bytes();
        let status = read_body(name, &mut reader, &mut |args| bot.ask(args), &mut out, &mut err);
        Run {
            status,
            out: String::from_utf8(out).unwrap(),
            err: String::from_utf8(err).unwrap(),
        }
    }

    fn words(text: &str) -> Vec<String> {
        text.split(' ').map(str::to_string).collect()
    }

    #[test]
    fn the_forms_with_a_body() {
        assert_eq!(body_form(&words("handler test action")), Some(("test", false)));
        assert_eq!(body_form(&words("handler test action -")), Some(("test", true)));
        assert_eq!(body_form(&words("handler test action say hi")), None);
        assert_eq!(body_form(&words("handler test action - -")), None);
        assert_eq!(body_form(&words("say handler test action")), None);
    }

    #[test]
    fn the_first_prompt_and_a_nested_block() {
        // Scenarios "The first prompt", "Inside a nested block" and "The
        // body set".
        let mut bot = Bot::new(&["test"]);
        let mut terminal = Typed::new(&[
            Some("say hello"),
            Some("handler timer1 action"),
            Some("  say tick"),
            Some("end action"),
            Some("end"),
        ]);
        let run = typed(&mut bot, "test", &mut terminal);
        assert_eq!(run.status, 0, "{}", run.err);
        assert_eq!(run.err, "write the handler body\n");
        assert_eq!(run.out, "handler test: action: ...\n");
        let prompts: Vec<&str> = terminal.shown.iter().map(|(prompt, _)| prompt.as_str()).collect();
        assert_eq!(prompts, ["> ", "> ", ">> ", ">> ", "> "]);
        assert_eq!(bot.bodies(), ["say hello\nhandler timer1 action\nsay tick\nend action"]);
        assert_eq!(bot.sent[0], words("handler test show"));
    }

    #[test]
    fn no_such_handler() {
        // Scenario "No such handler".
        let mut bot = Bot::new(&[]);
        let mut terminal = Typed::new(&[]);
        let run = typed(&mut bot, "test", &mut terminal);
        assert_eq!(run.status, 1);
        assert_eq!(run.err, "rslbot: there is no handler `test`\n");
        assert!(terminal.shown.is_empty());
    }

    #[test]
    fn a_wrong_line_is_offered_again() {
        // Scenarios "An unknown command" and "A line that ends inside
        // quotes".
        let mut bot = Bot::new(&["test"]);
        let mut terminal = Typed::new(&[
            Some("sya hello"),
            Some("say hello"),
            Some("say \"hello"),
            Some("say \"hello\""),
            Some("end"),
        ]);
        let run = typed(&mut bot, "test", &mut terminal);
        assert_eq!(run.status, 0);
        let lines: Vec<&str> = run.err.lines().collect();
        assert_eq!(lines[0], "write the handler body");
        assert_eq!(lines[1], "rslbot: `sya` is no command");
        assert!(lines[2].starts_with("rslbot: ") && lines[2].contains("quote"), "{}", lines[2]);
        let initial: Vec<&str> = terminal.shown.iter().map(|(_, initial)| initial.as_str()).collect();
        assert_eq!(initial, ["", "sya hello", "", "say \"hello", ""]);
        assert_eq!(bot.bodies(), ["say hello\nsay \"hello\""]);
    }

    #[test]
    fn the_bot_refuses_the_body() {
        // Scenario "The bot refuses the body".
        let mut bot = Bot::new(&["test"]);
        bot.refuse_bodies = Some("the handler `test` is enabled; `handler test disable` disables it");
        let mut terminal = Typed::new(&[Some("say hello"), Some("end")]);
        let run = typed(&mut bot, "test", &mut terminal);
        assert_eq!(run.status, 1);
        assert!(run
            .err
            .ends_with("rslbot: the handler `test` is enabled; `handler test disable` disables it\n"));
        assert_eq!(run.out, "");
    }

    #[test]
    fn ctrl_d_and_cancel_give_up() {
        // Scenario "Ctrl-D", at the prompt `>> `.
        let mut bot = Bot::new(&["test"]);
        let mut terminal = Typed::new(&[Some("handler timer1 action"), None]);
        let run = typed(&mut bot, "test", &mut terminal);
        assert_eq!(run.status, 1);
        assert_eq!(terminal.shown.last().unwrap().0, ">> ");
        assert!(run.err.ends_with("rslbot: nothing was set\n"));
        assert_eq!(bot.bodies(), Vec::<&str>::new());
        let mut terminal = Typed::new(&[Some("say hi"), Some("cancel")]);
        let run = typed(&mut bot, "test", &mut terminal);
        assert_eq!(run.status, 1);
        assert!(run.err.ends_with("rslbot: nothing was set\n"));
        assert_eq!(bot.bodies(), Vec::<&str>::new());
    }

    #[test]
    fn a_pipe_is_read_with_no_prompt() {
        let mut bot = Bot::new(&["test"]);
        let run = piped(&mut bot, "test", "say hi\nhandler t1 action\nsay tick\nend\nend\n");
        assert_eq!((run.status, run.err.as_str()), (0, ""));
        assert_eq!(bot.bodies(), ["say hi\nhandler t1 action\nsay tick\nend"]);
        // Scenario "A wrong line from a pipe".
        let mut bot = Bot::new(&["test"]);
        let run = piped(&mut bot, "test", "say hi\nshutdown\nend\n");
        assert_eq!(run.status, 1);
        assert_eq!(run.err, "rslbot: line 2: `shutdown` is no command for an action\n");
        assert_eq!(bot.bodies(), Vec::<&str>::new());
        // Scenario "No end": the blocks still open close at the end.
        let run = piped(&mut bot, "test", "say hi\nwith say\n. there\n");
        assert_eq!((run.status, run.err.as_str()), (0, ""));
        assert_eq!(bot.bodies(), ["say hi\nwith say\n. there"]);
    }

    #[test]
    fn the_dash_form_sends_standard_input_as_it_is() {
        // Scenario "From a file": the bot reads and checks it.
        let mut bot = Bot::new(&["test"]);
        let text = "say hi\nhandler t1 action\n  say tick\nend action\n";
        let run = whole(&mut bot, "test", text);
        assert_eq!(run.status, 0);
        assert_eq!(bot.sent, [vec!["handler".into(), "test".into(), "action".into(), text.to_string()]]);
        // One too long for a command is not sent.
        let mut bot = Bot::new(&["test"]);
        let run = whole(&mut bot, "test", &"say hi\n".repeat(1200));
        assert_eq!(run.status, 1);
        assert!(run.err.contains("the limit of a command is 8192"), "{}", run.err);
        assert!(bot.sent.is_empty());
    }

    // ------------------------------------------------------- the shell

    /// What the shell did, in order: the commands it sent, and its
    /// sleeps.
    type Events = std::rc::Rc<std::cell::RefCell<Vec<String>>>;

    /// A clock that lets no time pass, and keeps the sleeps.
    struct Slept(Events);

    impl Sleep for Slept {
        fn sleep(&mut self, duration: Duration) {
            self.0.borrow_mut().push(format!("sleep {}s", duration.as_secs()));
        }
    }

    /// The answer of a bot with the handlers `test` and `greet`, in a
    /// region, standing: what `status` prints, a refusal of `sit`.
    fn answer(args: &[String]) -> Result<Response, String> {
        let texts: Vec<&str> = args.iter().map(String::as_str).collect();
        match texts[..] {
            ["status", ..] => Ok(Response::Ok(Some("in Target, standing".to_string()))),
            ["sit", ..] => Ok(Response::Error("there is nothing to sit on".to_string())),
            ["handler", name, "show"] if !["test", "greet"].contains(&name) => {
                Ok(Response::Error(format!("there is no handler `{name}`")))
            }
            _ => Ok(Response::Ok(None)),
        }
    }

    struct Session {
        run: Run,
        events: Vec<String>,
    }

    impl Session {
        /// The commands sent, written with blanks between their words.
        fn sent(&self) -> Vec<&str> {
            let sent = self.events.iter().filter(|event| !event.starts_with("sleep "));
            sent.map(String::as_str).collect()
        }
    }

    fn session(input: Input, answer: fn(&[String]) -> Result<Response, String>) -> Session {
        let events = Events::default();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let log = events.clone();
        let mut ask = |args: &[String]| {
            log.borrow_mut().push(args.join(" "));
            answer(args)
        };
        let mut clock = Slept(events.clone());
        let status = shell(input, step_check(), &mut ask, &mut clock, &mut out, &mut err);
        let events = events.borrow().clone();
        Session {
            run: Run {
                status,
                out: String::from_utf8(out).unwrap(),
                err: String::from_utf8(err).unwrap(),
            },
            events,
        }
    }

    fn at_prompt(terminal: &mut Typed) -> Session {
        session(Input::Terminal(terminal), answer)
    }

    fn script(text: &str) -> Session {
        session(Input::Pipe(&mut text.as_bytes()), answer)
    }

    #[test]
    fn the_prompt_and_a_command_and_its_answer() {
        // Scenarios "The first prompt", "A command and its answer",
        // "A comment" and "Blank line".
        let mut terminal = Typed::new(&[
            Some("status"),
            Some(""),
            Some("   "),
            Some("say hello # to everyone"),
            None,
        ]);
        let done = at_prompt(&mut terminal);
        assert_eq!((done.run.status, done.run.err.as_str()), (0, ""));
        assert_eq!(done.run.out, "in Target, standing\n");
        assert_eq!(terminal.prompts(), ["rslbot> "; 5]);
        assert_eq!(done.sent(), ["status", "say hello"]);
    }

    #[test]
    fn a_refusal_and_no_bot_bring_the_prompt_again() {
        // Scenarios "A command refused" and "No bot running".
        let mut terminal = Typed::new(&[Some("sit ground"), Some("say hi"), None]);
        let done = at_prompt(&mut terminal);
        assert_eq!(done.run.status, 0);
        assert_eq!(done.run.err, "rslbot: there is nothing to sit on\n");
        assert_eq!(done.sent(), ["sit ground", "say hi"]);
        let mut terminal = Typed::new(&[Some("status"), None]);
        let done = session(Input::Terminal(&mut terminal), |_| {
            Err("cannot connect to /run/rslbot.sock: No such file or directory".to_string())
        });
        assert_eq!(done.run.err, "rslbot: cannot connect to /run/rslbot.sock: No such file or directory\n");
        assert_eq!(terminal.prompts(), ["rslbot> ", "rslbot> "]);
    }

    #[test]
    fn a_wrong_line_at_the_prompt_is_offered_again() {
        // Scenarios "An unknown command", "An open quote" and "Not a
        // duration".
        let mut terminal = Typed::new(&[
            Some("sya hello"),
            Some("say \"hello"),
            Some("sleep soon"),
            Some("say hello"),
            None,
        ]);
        let done = at_prompt(&mut terminal);
        let errors: Vec<&str> = done.run.err.lines().collect();
        assert_eq!(errors.len(), 3, "{errors:?}");
        assert!(errors[0].contains("`sya`"), "{}", errors[0]);
        assert!(errors[1].contains("quote"), "{}", errors[1]);
        assert!(errors[2].contains("`soon`") && errors[2].contains("1h30m"), "{}", errors[2]);
        let initial: Vec<&str> = terminal.shown.iter().map(|(_, initial)| initial.as_str()).collect();
        assert_eq!(initial, ["", "sya hello", "say \"hello", "sleep soon", ""]);
        assert_eq!(done.sent(), ["say hello"]);
    }

    #[test]
    fn exit_quit_end_and_ctrl_d_leave_the_prompt() {
        // Scenarios "Quit leaves the prompt", "End leaves the prompt" and
        // "Ctrl-D".
        for line in [Some("exit"), Some("quit"), Some("end"), Some("quit # bye"), None] {
            let mut terminal = Typed::new(&[line]);
            let done = at_prompt(&mut terminal);
            assert_eq!((done.run.status, done.events.len()), (0, 0), "{line:?}");
        }
        // Scenario "End closes a block first".
        let mut terminal = Typed::new(&[Some("with handler greet"), Some("end"), Some("end")]);
        let done = at_prompt(&mut terminal);
        assert_eq!(done.run.status, 0);
        assert_eq!(terminal.prompts(), ["rslbot> ", "> ", "rslbot> "]);
        assert!(done.events.is_empty());
        // `quit` leaves from inside a with block too.
        let mut terminal = Typed::new(&[Some("with handler greet"), Some("quit")]);
        assert_eq!(at_prompt(&mut terminal).run.status, 0);
    }

    #[test]
    fn ctrl_c_empties_the_line() {
        // Scenario "Ctrl-C".
        let mut terminal = Typed::new(&[]);
        terminal.lines = [Entered::Interrupted, Entered::Ended].into();
        let done = at_prompt(&mut terminal);
        assert_eq!(done.run.status, 0);
        assert_eq!(terminal.shown, vec![("rslbot> ".to_string(), String::new()); 2]);
        assert!(done.events.is_empty());
    }

    #[test]
    fn a_body_at_the_prompt() {
        // Scenario "A body at the prompt".
        let mut terminal = Typed::new(&[Some("handler test action"), Some("say hello"), Some("end"), None]);
        let done = at_prompt(&mut terminal);
        assert_eq!((done.run.status, done.run.err.as_str()), (0, ""));
        assert_eq!(terminal.prompts(), ["rslbot> ", "> ", "> ", "rslbot> "]);
        assert_eq!(done.sent(), ["handler test show", "handler test action say hello"]);
        // No such handler: the line is offered again.
        let mut terminal = Typed::new(&[Some("handler nope action"), None]);
        let done = at_prompt(&mut terminal);
        assert_eq!(done.run.err, "rslbot: there is no handler `nope`\n");
        assert_eq!(terminal.shown[1], ("rslbot> ".to_string(), "handler nope action".to_string()));
    }

    #[test]
    fn a_body_given_up_at_the_prompt() {
        // Scenario "Given up", with Ctrl-D, Ctrl-C and `cancel`.
        for given in [Entered::Ended, Entered::Interrupted, Entered::Line("cancel".to_string())] {
            let mut terminal = Typed::new(&[Some("handler test action"), Some("say hello")]);
            terminal.lines.extend([given.clone(), Entered::Ended]);
            let done = at_prompt(&mut terminal);
            assert_eq!(done.run.status, 0, "{given:?}");
            assert_eq!(done.run.err, "rslbot: nothing was set\n", "{given:?}");
            assert_eq!(terminal.prompts(), ["rslbot> ", "> ", "> ", "rslbot> "], "{given:?}");
            assert_eq!(done.sent(), ["handler test show"], "{given:?}");
        }
    }

    #[test]
    fn the_dash_form_is_refused_at_the_prompt() {
        // Scenario "The dash form".
        let mut terminal = Typed::new(&[Some("handler test action -"), None]);
        let done = at_prompt(&mut terminal);
        assert_eq!(done.run.err, format!("rslbot: {}\n", body::DASH_FORM));
        assert_eq!(terminal.shown[1].1, "handler test action -");
        assert!(done.events.is_empty());
    }

    #[test]
    fn help_lists_the_commands() {
        // Scenario "Help".
        let mut terminal = Typed::new(&[Some("help"), None]);
        let done = at_prompt(&mut terminal);
        assert!(done.events.is_empty());
        let lines: Vec<&str> = done.run.out.lines().collect();
        assert!(lines.contains(&"say MESSAGE..."), "{lines:?}");
        assert!(lines.contains(&"shutdown"), "{lines:?}");
        assert!(lines.iter().all(|line| !line.contains("rslbot ctl") && !line.is_empty()), "{lines:?}");
        assert_eq!(lines.len(), CTL_USAGE.lines().take_while(|line| !line.is_empty()).count() - 2);
    }

    #[test]
    fn the_prompt_in_a_with_block() {
        // Scenario "The prompt in a with block" of `with-blocks`.
        // Ctrl-D in a with block closes it, and a second one leaves.
        let mut terminal = Typed::new(&[Some("with handler greet"), Some(". enable"), Some(".. x"), None, None]);
        let done = at_prompt(&mut terminal);
        assert_eq!(done.run.status, 0);
        assert_eq!(terminal.prompts(), ["rslbot> ", "> ", "> ", "> ", "rslbot> "]);
        assert_eq!(done.sent(), ["handler greet enable"]);
        assert!(done.run.err.contains("1 `with` block is open"), "{}", done.run.err);
    }

    #[test]
    fn sleep_is_carried_out_by_the_shell() {
        // Scenario "Sleep between commands", from a pipe and at the
        // prompt ("At the prompt of rslbot ctl" of `command-timing`).
        let done = script("say one\nsleep 5s\nsay two\n");
        assert_eq!(done.run.status, 0);
        assert_eq!(done.events, ["say one", "sleep 5s", "say two"]);
        let mut terminal = Typed::new(&[Some("sleep 5s"), Some("say hi"), None]);
        let done = at_prompt(&mut terminal);
        assert_eq!(done.events, ["sleep 5s", "say hi"]);
    }

    #[test]
    fn a_file_of_commands() {
        // Scenario "A file of commands".
        let done = script("with handler greet\n. event im:avatar\n. action im $ev.sender hello\n. enable\n");
        assert_eq!((done.run.status, done.run.err.as_str()), (0, ""));
        assert_eq!(
            done.sent(),
            [
                "handler greet event im:avatar",
                "handler greet action im $ev.sender hello",
                "handler greet enable"
            ]
        );
    }

    #[test]
    fn a_body_that_is_not_closed_is_sent_at_the_end() {
        // Scenario "A body that is not closed".
        let done = script("# set up\nhandler test action\n  say hi\n");
        assert_eq!((done.run.status, done.run.err.as_str()), (0, ""));
        assert_eq!(done.sent(), ["handler test show", "handler test action say hi"]);
        // A body the bot refuses names the line it opened on.
        let done = session(Input::Pipe(&mut "say one\nhandler test action\nsay hi\nend\n".as_bytes()), |args| {
            match args[0].as_str() {
                "handler" if args[2] == "action" => Ok(Response::Error("the handler `test` is enabled".to_string())),
                _ => Ok(Response::Ok(None)),
            }
        });
        assert_eq!((done.run.status, done.run.err.as_str()), (1, "rslbot: line 2: the handler `test` is enabled\n"));
    }

    #[test]
    fn the_first_wrong_or_refused_line_stops_a_script() {
        // Scenario "Refused by the bot".
        let done = script("say one\nsit ground\nsay two\n");
        assert_eq!(done.run.status, 1);
        assert_eq!(done.run.err, "rslbot: line 2: there is nothing to sit on\n");
        assert_eq!(done.sent(), ["say one", "sit ground"]);
        // Scenario "A line that does not read".
        let done = script("say one\nsay \"two\n");
        assert_eq!(done.run.status, 1);
        assert!(done.run.err.starts_with("rslbot: line 2: ") && done.run.err.contains("quote"), "{}", done.run.err);
        assert_eq!(done.sent(), ["say one"]);
        // An unknown command.
        let done = script("say one\n\nsya two\n");
        assert_eq!(done.run.status, 1);
        assert!(done.run.err.starts_with("rslbot: line 3: ") && done.run.err.contains("`sya`"), "{}", done.run.err);
        // Scenario "A stray end in a script".
        let done = script("say one\nend\nsay two\n");
        assert_eq!(done.run.status, 1);
        assert!(done.run.err.starts_with("rslbot: line 2: ") && done.run.err.contains("no block is open"), "{}", done.run.err);
        assert_eq!(done.sent(), ["say one"]);
    }

    #[test]
    fn quit_ends_a_script() {
        // Scenario "Quit in a script".
        let done = script("say one\nquit\nsay two\n");
        assert_eq!((done.run.status, done.sent()), (0, vec!["say one"]));
        let done = script("say one\nexit # done\nsay two\n");
        assert_eq!((done.run.status, done.sent()), (0, vec!["say one"]));
    }

    #[test]
    fn the_check_of_ctl_is_the_bots() {
        let check = step_check();
        assert_eq!(check("test", &words("say hi")), Ok(()));
        assert!(check("test", &words("shutdown"))
            .unwrap_err()
            .contains("`shutdown` is no command for an action"));
    }
}
