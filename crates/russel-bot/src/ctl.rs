//! `rslbot ctl handler NAME action` and `rslbot ctl handler NAME action
//! -`: the body of an action written in the terminal one line at a time,
//! read line by line from a pipe, or read whole from standard input.

use russel_core::body::{LineChecker, StepCheck};
use russel_core::control::{request_line, Response, MAX_COMMAND};
use std::io::{BufRead, Read, Write};
use std::sync::Arc;

/// Asks the bot: the words of one command, and its answer.
pub type Ask<'a> = dyn FnMut(&[String]) -> Result<Response, String> + 'a;

/// Where the lines of a body come from in a terminal.
pub trait Source {
    /// The next line, with `prompt` in front of it and `initial` already
    /// written in it, the cursor at its end; `None` when it is given up
    /// (Ctrl-C or Ctrl-D).
    fn line(&mut self, prompt: &str, initial: &str) -> Option<String>;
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
                let Some(line) = source.line(&prompt, &initial) else {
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
            if !checker.done() {
                let _ = writeln!(
                    err,
                    "rslbot: the body has no `end`: it ends with the line `end` (or `end action`) after its last command"
                );
                return 1;
            }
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
    let length = request_line(&args).len();
    if length > MAX_COMMAND {
        let _ = writeln!(
            err,
            "rslbot: the command is {length} bytes long with its body; the limit of a command is {MAX_COMMAND}"
        );
        return 1;
    }
    russel_core::control::report(ask(&args), out, err)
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
    fn line(&mut self, prompt: &str, initial: &str) -> Option<String> {
        self.editor.readline_with_initial(prompt, (initial, "")).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// A terminal that types `lines`, a `None` among them for Ctrl-D, and
    /// keeps what it was shown.
    #[derive(Default)]
    struct Typed {
        lines: VecDeque<Option<String>>,
        shown: Vec<(String, String)>,
    }

    impl Typed {
        fn new(lines: &[Option<&str>]) -> Typed {
            Typed {
                lines: lines.iter().map(|line| line.map(str::to_string)).collect(),
                shown: Vec::new(),
            }
        }
    }

    impl Source for Typed {
        fn line(&mut self, prompt: &str, initial: &str) -> Option<String> {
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
            "quit" => Err("`quit` is no command for an action".to_string()),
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
        let run = piped(&mut bot, "test", "say hi\nquit\nend\n");
        assert_eq!(run.status, 1);
        assert_eq!(run.err, "rslbot: line 2: `quit` is no command for an action\n");
        assert_eq!(bot.bodies(), Vec::<&str>::new());
        // Scenario "No end".
        let run = piped(&mut bot, "test", "say hi\n");
        assert_eq!(run.status, 1);
        assert!(run.err.contains("the body has no `end`"), "{}", run.err);
        assert_eq!(bot.bodies(), Vec::<&str>::new());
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

    #[test]
    fn the_check_of_ctl_is_the_bots() {
        let check = step_check();
        assert_eq!(check("test", &words("say hi")), Ok(()));
        assert!(check("test", &words("quit"))
            .unwrap_err()
            .contains("`quit` is no command for an action"));
    }
}
