//! The scripted handlers: what the operator has the bot do by itself
//! when an event fires. A handler of the operator's names an event, a
//! filter, a pause, a rate limit and an action; this module keeps them,
//! checks them when they are enabled, reads the filters when an event
//! arrives, and says which command of an action is to be carried out
//! next. The `autoreply` command is a short form for one of them. To the
//! bot they are one handler (`russel_core::handler::Handler`). Nothing
//! here talks to the grid: the bot carries the commands out and answers
//! them.

use russel_core::autoreply::{self, format_duration, parse_duration};
use russel_core::commands::Origin;
use russel_core::config::Config;
use russel_core::control::{AutoreplyRequest, HandlerForm, HandlerRequest, ImType, Request, Response};
use russel_core::events::{self, Event, EventDef, Key, Record, Type, Value};
use russel_core::handler::{Act, Job, Standing, View};
use russel_core::startup;
use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

/// The rate limit of a new handler: so many firings within the period.
pub const DEFAULT_RATE_LIMIT: u64 = 50;
pub const DEFAULT_RATE_PERIOD: Duration = Duration::from_secs(60);

/// The handler the `autoreply` command sets up and steers.
const AUTOREPLY: &str = "autoreply";

/// The longest word of a handler's name.
const MAX_NAME: usize = 32;

/// The commands an action may use, as an error lists them.
const ACTION_COMMANDS: &str = "an action may use `im`, and `handler NAME pause start` and `handler NAME pause reset` on its own family";

/// An argument of a command as it is written: a word, or a value.
#[derive(Debug, Clone, PartialEq)]
enum Word {
    /// A word written out.
    Literal(String),
    /// `$ev` and the path of fields after it.
    Ev(Vec<String>),
    /// `$params.NAME`
    Param(String),
}

impl Word {
    /// Reads an argument. One that starts with `$` and a letter is a
    /// value, and has to be one of the forms.
    fn read(text: &str) -> Result<Word, String> {
        let no_value = || format!("`{text}` is no value: a value is `$ev`, `$ev.FIELD` or `$params.PARAM`");
        let named = |step: &str| !step.is_empty() && step.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if text == "$ev" {
            return Ok(Word::Ev(Vec::new()));
        }
        if let Some(path) = text.strip_prefix("$ev.") {
            let steps: Vec<&str> = path.split('.').collect();
            return match steps.iter().all(|step| named(step)) {
                true => Ok(Word::Ev(steps.into_iter().map(str::to_string).collect())),
                false => Err(no_value()),
            };
        }
        if let Some(name) = text.strip_prefix("$params.") {
            return match named(name) {
                true => Ok(Word::Param(name.to_string())),
                false => Err(no_value()),
            };
        }
        let mut chars = text.chars();
        match (chars.next(), chars.next()) {
            (Some('$'), Some(letter)) if letter.is_alphabetic() => Err(no_value()),
            _ => Ok(Word::Literal(text.to_string())),
        }
    }

    /// Reads an argument that has to be a value.
    fn value(text: &str, what: &str) -> Result<Word, String> {
        match Word::read(text)? {
            Word::Literal(_) => Err(format!("`{text}` is no value: {what} is `$ev.FIELD` or `$params.PARAM`")),
            word => Ok(word),
        }
    }

    /// The type of the value this stands for in a handler for `event`
    /// with these parameters.
    fn ty(&self, event: &EventDef, params: &[Param]) -> Result<Type, String> {
        match self {
            Word::Ev(path) => event.resolve(path).map_err(|reason| format!("`{self}`: {reason}")),
            Word::Param(name) => match params.iter().find(|param| param.name == *name) {
                Some(param) => Ok(param.ty),
                None => Err(format!("`{self}`: the handler has no parameter `{name}`")),
            },
            Word::Literal(_) => Err(format!("`{self}` is a word and has no type")),
        }
    }

    /// The value this stands for at a firing.
    fn get(&self, event: &Record, params: &[Param]) -> Value {
        match self {
            Word::Ev(path) => event.at(path),
            Word::Param(name) => {
                let param = params.iter().find(|param| param.name == *name);
                param.and_then(|param| param.value.clone()).unwrap_or(Value::Absent)
            }
            Word::Literal(text) => Value::Text(text.clone()),
        }
    }
}

impl fmt::Display for Word {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Word::Literal(text) => f.write_str(&quote(text)),
            Word::Ev(path) if path.is_empty() => f.write_str("$ev"),
            Word::Ev(path) => write!(f, "$ev.{}", path.join(".")),
            Word::Param(name) => write!(f, "$params.{name}"),
        }
    }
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

#[derive(Debug, Clone, PartialEq)]
struct Param {
    name: String,
    ty: Type,
    value: Option<Value>,
}

/// A test of the filter as it was added.
#[derive(Debug, Clone, PartialEq)]
struct Test {
    left: Word,
    equal: bool,
    right: Word,
}

impl fmt::Display for Test {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let op = if self.equal { "==" } else { "!=" };
        write!(f, "{} {op} {}", self.left, self.right)
    }
}

/// A test as an enabled handler reads it: a written right side has been
/// read as the left side's type.
#[derive(Debug, Clone, PartialEq)]
struct Check {
    left: Word,
    equal: bool,
    right: Result<Value, Word>,
}

/// A command of an action.
#[derive(Debug, Clone, PartialEq)]
enum Command {
    /// `im [--type TYPE] AVATAR MESSAGE...`
    Im { kind: ImType, to: Word, text: Vec<Word> },
    /// `handler NAME pause start KEY...`
    PauseStart { handler: String, keys: Vec<Word> },
    /// `handler NAME pause reset`
    PauseReset { handler: String },
}

/// One command of an action, with whether its refusal ends the action.
#[derive(Debug, Clone, PartialEq)]
struct Step {
    /// Marked with `try`: a refusal does not end the action.
    attempt: bool,
    command: Command,
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.attempt {
            f.write_str("try ")?;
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
            Command::PauseStart { handler, keys } if keys.is_empty() => write!(f, "handler {handler} pause start"),
            Command::PauseStart { handler, keys } => write!(f, "handler {handler} pause start {}", words(keys)),
            Command::PauseReset { handler } => write!(f, "handler {handler} pause reset"),
        }
    }
}

/// The answer the bot is to give to a command it carried out.
struct Flight {
    answer: Receiver<Response>,
    /// The command with the values put into it, for the log.
    described: String,
    attempt: bool,
}

/// An event that fired, as the handlers keep it: its full name, and the
/// record their filters, pause keys and actions read.
struct Fired {
    name: &'static str,
    record: Record,
}

/// The firing a handler is carrying out.
struct Running {
    event: Fired,
    /// The values of the pause key for this event.
    keys: Vec<Key>,
    /// The command of the action that comes next.
    next: usize,
    /// The command that has been handed to the bot.
    flight: Option<Flight>,
}

struct Handler {
    name: String,
    event: &'static EventDef,
    enabled: bool,
    /// Its rate limit disabled it.
    limited: bool,
    params: Vec<Param>,
    tests: Vec<Test>,
    /// The tests as they are read, from when the handler was enabled.
    checks: Vec<Check>,
    pause: Duration,
    key: Vec<Word>,
    /// When the pause of each key started.
    pauses: HashMap<Vec<Key>, Instant>,
    rate_limit: u64,
    rate_period: Duration,
    /// When the current rate period started, and the firings counted
    /// in it.
    rate: Option<(Instant, u64)>,
    action: Vec<Step>,
    /// The events whose firings wait their turn.
    waiting: VecDeque<Fired>,
    running: Option<Running>,
}

impl Handler {
    fn new(name: &str, event: &'static EventDef) -> Handler {
        Handler {
            name: name.to_string(),
            event,
            enabled: false,
            limited: false,
            params: Vec::new(),
            tests: Vec::new(),
            checks: Vec::new(),
            pause: Duration::ZERO,
            key: Vec::new(),
            pauses: HashMap::new(),
            rate_limit: DEFAULT_RATE_LIMIT,
            rate_period: DEFAULT_RATE_PERIOD,
            rate: None,
            action: Vec::new(),
            waiting: VecDeque::new(),
            running: None,
        }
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

    /// The types of the values of the pause key.
    fn key_types(&self) -> Result<Vec<Type>, String> {
        let mut types = Vec::new();
        for word in &self.key {
            let ty = word.ty(self.event, &self.params)?;
            if !ty.comparable() {
                return Err(format!("`{word}` is {}, which cannot be a value of a pause key", a_type(ty)));
            }
            types.push(ty);
        }
        Ok(types)
    }

    /// The pause key as it was written.
    fn key_words(&self) -> String {
        let words: Vec<String> = self.key.iter().map(|word| format!("`{word}`")).collect();
        words.join(" and ")
    }

    fn rate_words(&self) -> String {
        format!("{} in {}", self.rate_limit, format_duration(self.rate_period))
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

/// `a string`, `an Avatar`: a type with its article and in backticks.
fn a_type(ty: Type) -> String {
    let article = match ty {
        Type::Int | Type::Avatar | Type::Object | Type::EntityKind | Type::Event | Type::Owner => "an",
        _ => "a",
    };
    format!("{article} `{ty}`")
}

/// The handler a name's family is named after: the one it depends on, or
/// itself.
fn base(name: &str) -> &str {
    name.split(':').next().unwrap_or(name)
}

/// Checks a handler's name: 1 to 32 letters, digits, `_` and `-`, or two
/// such words joined by one `:`, and not `list`.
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
    Ok(())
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

/// The handlers, in the order they were made.
#[derive(Default)]
pub struct Handlers {
    list: Vec<Handler>,
    /// Lines for the operator log, until the bot takes them.
    log: Vec<String>,
}

impl Handlers {
    /// The handlers of a bot with this config: none, but for what the
    /// deprecated `[autoreply]` table makes, which is the `autoreply`
    /// command run twice, in front of the head of the startup script.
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
        handlers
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
        std::mem::take(&mut self.log)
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
        let param = handler.params.iter().find(|known| known.name == param)?;
        Some(param.value.as_ref())
    }

    // ---------------------------------------------------------- commands

    /// Carries out a `handler` command; returns its answer.
    pub fn command(&mut self, request: HandlerRequest, now: Instant) -> Result<String, String> {
        let (name, form) = match request {
            HandlerRequest::List => return Ok(self.list_text()),
            HandlerRequest::On { name, form } => (name, form),
        };
        match form {
            HandlerForm::Event(event) => self.set_event(&name, &event),
            HandlerForm::PauseOn { event, keys } => self.pause_on(&name, &event, &keys),
            form => {
                let index = self.find(&name)?;
                match form {
                    HandlerForm::Action(words) => self.set_action(index, &words),
                    HandlerForm::ParamAdd { param, ty } => self.param_add(index, &param, ty.as_deref()),
                    HandlerForm::ParamSet { param, value } => self.param_set(index, &param, &value),
                    HandlerForm::FilterAdd { left, equal, right } => self.filter_add(index, &left, equal, &right),
                    HandlerForm::FilterRemove(number) => self.filter_remove(index, &number),
                    HandlerForm::FilterClear => self.filter_clear(index),
                    HandlerForm::PausePeriod(period) => self.pause_period(index, &period),
                    HandlerForm::PauseKey(values) => self.pause_key(index, &values),
                    HandlerForm::PauseStart(keys) => self.pause_start(index, &keys, now),
                    HandlerForm::PauseReset => Ok(self.pause_reset(index, now)),
                    HandlerForm::RatePeriod(period) => self.rate_period(index, &period),
                    HandlerForm::RateLimit(limit) => self.rate_limit(index, &limit),
                    HandlerForm::Enable => self.enable(index),
                    HandlerForm::Disable => Ok(self.disable(index)),
                    HandlerForm::Delete => Ok(self.delete(index)),
                    HandlerForm::Show => Ok(self.show(index, now)),
                    HandlerForm::Event(_) | HandlerForm::PauseOn { .. } => unreachable!("dealt with above"),
                }
            }
        }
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
        handler.event = Handlers::event_named(event)?;
        Ok(format!("handler {name}: event {}", handler.event.name))
    }

    /// Reads the words of an action for the handler `name`: one command,
    /// or with one argument the lines of a script.
    fn read_action(name: &str, words: &[String]) -> Result<Vec<Step>, String> {
        let commands: Vec<Vec<String>> = match words {
            [script] => {
                let lines = startup::read(script).map_err(|e| format!("line {} of the action: {}", e.line, e.reason))?;
                lines.into_iter().map(|(_, _, args)| args).collect()
            }
            words => vec![words.to_vec()],
        };
        if commands.is_empty() {
            return Err("the action has no command".to_string());
        }
        commands.iter().map(|words| Handlers::read_step(name, words)).collect()
    }

    fn read_step(name: &str, words: &[String]) -> Result<Step, String> {
        let (attempt, words) = match words.split_first() {
            Some((first, rest)) if first == "try" => (true, rest),
            _ => (false, words),
        };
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
            ["handler", target, ref form @ ..] => {
                if base(target) != base(name) {
                    return Err(format!(
                        "an action reaches its own family only: `{}` and the handlers that depend on it, not `{target}`",
                        base(name)
                    ));
                }
                match form {
                    ["pause", "start", keys @ ..] => Command::PauseStart {
                        handler: target.to_string(),
                        keys: values(keys)?,
                    },
                    ["pause", "reset"] => Command::PauseReset {
                        handler: target.to_string(),
                    },
                    _ => {
                        return Err(format!(
                            "an action may use the forms `pause start KEY...` and `pause reset` of `handler` only; {ACTION_COMMANDS}"
                        ))
                    }
                }
            }
            [other, ..] => return Err(format!("`{other}` is no command for an action; {ACTION_COMMANDS}")),
        };
        Ok(Step { attempt, command })
    }

    fn im_form() -> String {
        "`im` takes an avatar and a message: `im [--type TYPE] AVATAR MESSAGE...`; \
         a shell needs `$ev.sender` in single quotes"
            .to_string()
    }

    /// `handler NAME action COMMAND...`
    fn set_action(&mut self, index: usize, words: &[String]) -> Result<String, String> {
        let handler = &mut self.list[index];
        handler.open("its action")?;
        handler.action = Handlers::read_action(&handler.name, words)?;
        let steps: Vec<String> = handler.action.iter().map(Step::to_string).collect();
        Ok(format!("handler {}: action: {}", handler.name, steps.join("; ")))
    }

    /// `handler NAME param add PARAM [TYPE]`
    fn param_add(&mut self, index: usize, param: &str, ty: Option<&str>) -> Result<String, String> {
        let handler = &mut self.list[index];
        handler.open("its parameters")?;
        if param.is_empty() || !param.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(format!("`{param}` cannot be a parameter's name: a name is letters, digits and `_`"));
        }
        let ty = match ty {
            None => Type::Any,
            Some(word) => Type::parameter(word).ok_or_else(|| {
                format!("`{word}` is no type of a parameter; the types are `string`, `int`, `bool`, `duration`, `uuid` and `any`")
            })?,
        };
        if handler.params.iter().any(|known| known.name == param) {
            return Err(format!("the handler `{}` has a parameter `{param}` already", handler.name));
        }
        handler.params.push(Param {
            name: param.to_string(),
            ty,
            value: None,
        });
        Ok(format!("handler {}: parameter {param}, {}", handler.name, a_type(ty)))
    }

    /// `handler NAME param set PARAM VALUE...`
    fn param_set(&mut self, index: usize, param: &str, value: &str) -> Result<String, String> {
        let handler = &mut self.list[index];
        let name = handler.name.clone();
        let Some(known) = handler.params.iter_mut().find(|known| known.name == param) else {
            return Err(format!(
                "the handler `{name}` has no parameter `{param}`; `handler {name} param add {param} TYPE` makes one"
            ));
        };
        known.value = Some(events::read(known.ty, value)?);
        Ok(format!("handler {name}: {param} = {value}"))
    }

    /// `handler NAME filter add LEFT ==|!= RIGHT`
    fn filter_add(&mut self, index: usize, left: &str, equal: bool, right: &str) -> Result<String, String> {
        let handler = &mut self.list[index];
        handler.open("its filter")?;
        let test = Test {
            left: Word::value(left, "the left side of a test")?,
            equal,
            right: Word::read(right)?,
        };
        handler.tests.push(test);
        let number = handler.tests.len();
        Ok(format!("handler {}: test {number}: {}", handler.name, handler.tests[number - 1]))
    }

    /// `handler NAME filter remove N`
    fn filter_remove(&mut self, index: usize, number: &str) -> Result<String, String> {
        let handler = &mut self.list[index];
        handler.open("its filter")?;
        let tests = handler.tests.len();
        let place = number.parse::<usize>().ok().filter(|place| (1..=tests).contains(place));
        let Some(place) = place else {
            return Err(format!(
                "`{number}` is not the number of a test: the handler `{}` has {}, numbered from 1",
                handler.name,
                counted(tests, "test", "tests")
            ));
        };
        let removed = handler.tests.remove(place - 1);
        Ok(format!("handler {}: removed test {place}: {removed}", handler.name))
    }

    /// `handler NAME filter clear`
    fn filter_clear(&mut self, index: usize) -> Result<String, String> {
        let handler = &mut self.list[index];
        handler.open("its filter")?;
        let removed = std::mem::take(&mut handler.tests).len();
        Ok(format!("handler {}: removed {}", handler.name, counted(removed, "test", "tests")))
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
        handler.key = values.iter().map(read).collect::<Result<Vec<Word>, String>>()?;
        handler.pauses.clear();
        Ok(format!("handler {}: pause key {}", handler.name, handler.key_words()))
    }

    /// Reads the written values of a `pause start` for the handler at
    /// `index`: as many as its pause key has, of its types.
    fn read_keys(&self, index: usize, keys: &[String]) -> Result<Vec<Key>, String> {
        let handler = &self.list[index];
        let types = handler.key_types()?;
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
    /// enabled, whose action starts `A`'s pause.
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
        let mut words: Vec<String> = ["handler", name, "pause", "start"].map(str::to_string).to_vec();
        words.extend(keys.iter().cloned());
        let mut handler = Handler::new(&made, event);
        handler.action = vec![Handlers::read_step(&made, &words)?];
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

    /// Checks everything of a handler that `enable` asks for but its
    /// family: an action, values, fields that exist, types that fit.
    /// Returns its tests as they are read from now on.
    fn check(&self, index: usize) -> Result<Vec<Check>, String> {
        let handler = &self.list[index];
        let name = &handler.name;
        if handler.action.is_empty() {
            return Err(format!(
                "the handler `{name}` has no action; `handler {name} action COMMAND...` sets one"
            ));
        }
        if let Some(param) = handler.params.iter().find(|param| param.value.is_none()) {
            return Err(format!(
                "the parameter `{0}` of `{name}` has no value; `handler {name} param set {0} VALUE` gives it one",
                param.name
            ));
        }
        let ty = |word: &Word| word.ty(handler.event, &handler.params);
        let mut checks = Vec::new();
        for (place, test) in handler.tests.iter().enumerate() {
            let fail = |reason: String| format!("test {} of `{name}`: {reason}", place + 1);
            let left = ty(&test.left).map_err(fail)?;
            if left == Type::Sender {
                return Err(fail(format!(
                    "`{0}` is a `Sender`, which is compared through `{0}.Avatar` or `{0}.person`",
                    test.left
                )));
            }
            if !left.comparable() {
                return Err(fail(format!("`{}` is {}, which no test compares", test.left, a_type(left))));
            }
            let right = match &test.right {
                Word::Literal(word) => Ok(events::read(left, word).map_err(fail)?),
                value => {
                    let right = ty(value).map_err(fail)?;
                    if right != left {
                        return Err(fail(format!(
                            "`{}` is {} and `{value}` {}; the two sides of a test have one type",
                            test.left,
                            a_type(left),
                            a_type(right)
                        )));
                    }
                    Err(value.clone())
                }
            };
            checks.push(Check {
                left: test.left.clone(),
                equal: test.equal,
                right,
            });
        }
        handler
            .key_types()
            .map_err(|reason| format!("the pause key of `{name}`: {reason}"))?;
        for step in &handler.action {
            let fail = |reason: String| format!("the action of `{name}`: `{step}`: {reason}");
            match &step.command {
                Command::Im { to, text, .. } => {
                    if events::covers("sent", handler.event.name) {
                        return Err(fail(
                            "a handler for `sent` sends no instant message: each one it sent would fire it again".to_string(),
                        ));
                    }
                    if !matches!(to, Word::Literal(_)) {
                        Handlers::fits(to, ty(to).map_err(fail)?, Type::Avatar).map_err(fail)?;
                    }
                    for word in text.iter().filter(|word| !matches!(word, Word::Literal(_))) {
                        Handlers::fits(word, ty(word).map_err(fail)?, Type::String).map_err(fail)?;
                    }
                }
                Command::PauseStart { handler: target, .. } | Command::PauseReset { handler: target } => {
                    self.find(target).map_err(fail)?;
                }
            }
        }
        Ok(checks)
    }

    /// Whether the value `word`, of the type `ty`, can go where a
    /// command asks for `wanted`.
    fn fits(word: &Word, ty: Type, wanted: Type) -> Result<(), String> {
        match (ty.fits(wanted), word) {
            (true, _) => Ok(()),
            (false, Word::Param(name)) if ty == Type::Any => Err(format!(
                "the parameter `{name}` has no type, and {} is asked for there: `{name}` needs the type `{wanted}`",
                a_type(wanted)
            )),
            (false, _) => Err(format!("`{word}` is {}, and {} is asked for there", a_type(ty), a_type(wanted))),
        }
    }

    /// Checks the `pause start` commands of the handler at `index`
    /// against the pause keys of the handlers they name.
    fn check_pause_starts(&self, index: usize) -> Result<(), String> {
        let handler = &self.list[index];
        for step in &handler.action {
            let Command::PauseStart { handler: target, keys } = &step.command else {
                continue;
            };
            let fail = |reason: String| format!("the action of `{}`: `{step}`: {reason}", handler.name);
            let target = self.find(target).map_err(fail)?;
            let types = self.list[target].key_types().map_err(fail)?;
            if keys.len() != types.len() {
                return Err(fail(self.key_count(target, &types, keys.len())));
            }
            for (word, wanted) in keys.iter().zip(&types) {
                match word {
                    Word::Literal(text) => {
                        events::read_key(*wanted, text).map_err(fail)?;
                    }
                    value => {
                        let ty = value.ty(handler.event, &handler.params).map_err(fail)?;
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
        self.list.retain(|handler| !goes(handler));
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
        for param in &handler.params {
            lines.push(match &param.value {
                Some(value) => format!("  {} ({}) = {}", param.name, param.ty, value.show()),
                None => format!("  {} ({}): no value", param.name, param.ty),
            });
        }
        match handler.tests.is_empty() {
            true => lines.push("filter: none".to_string()),
            false => lines.push("filter:".to_string()),
        }
        for (place, test) in handler.tests.iter().enumerate() {
            lines.push(format!("  {}. {test}", place + 1));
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
        match handler.action.is_empty() {
            true => lines.push("action: none".to_string()),
            false => lines.push("action:".to_string()),
        }
        lines.extend(handler.action.iter().map(|step| format!("  {step}")));
        lines.join("\n")
    }

    // ----------------------------------------------------------- firings

    /// An event fired: the handlers it is for read their filters, in the
    /// order they were made, and a firing waits for each one it passed.
    pub fn fire(&mut self, event: &Event) {
        // An event without a record is none a handler can be made for.
        let Some(record) = event.record() else {
            return;
        };
        let name = event.name();
        for index in 0..self.list.len() {
            if !self.active(index) {
                continue;
            }
            let handler = &mut self.list[index];
            if !events::covers(handler.event.name, name) {
                continue;
            }
            let holds = |check: &Check| {
                let left = check.left.get(&record, &handler.params);
                let right = match &check.right {
                    Ok(value) => value.clone(),
                    Err(word) => word.get(&record, &handler.params),
                };
                // An absent value holds under no operator.
                events::equal(&left, &right) == Some(check.equal)
            };
            if handler.checks.iter().all(holds) {
                let record = record.clone();
                handler.waiting.push_back(Fired { name, record });
            }
        }
    }

    /// Goes on with the firings: takes the answers that have come, lets
    /// the firings whose turn it is look at their pause and their rate
    /// limit, and carries out what needs no grid. Returns the next
    /// command the bot is to carry out and answer; `None` when nothing
    /// more can start before an answer or an event comes.
    pub fn next(&mut self, now: Instant) -> Option<Job> {
        (0..self.list.len()).find_map(|index| self.advance(index, now))
    }

    /// Whether a command of an action waits for its answer.
    pub fn in_flight(&self) -> bool {
        let flying = |handler: &Handler| handler.running.as_ref().is_some_and(|running| running.flight.is_some());
        self.list.iter().any(flying)
    }

    /// Goes on with the handler at `index` as far as it gets without the
    /// bot.
    fn advance(&mut self, index: usize, now: Instant) -> Option<Job> {
        loop {
            let handler = &mut self.list[index];
            let Some(running) = handler.running.as_mut() else {
                let event = handler.waiting.pop_front()?;
                self.begin(index, event, now);
                continue;
            };
            let Some(flight) = running.flight.as_ref() else {
                if let Some(job) = self.step(index, now) {
                    return Some(job);
                }
                continue;
            };
            let outcome = match flight.answer.try_recv() {
                Ok(Response::Ok(_)) => Ok(()),
                Ok(Response::Error(reason)) => Err(reason),
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => Err("the command got no answer".to_string()),
            };
            let flight = running.flight.take().expect("the command in flight");
            self.settle(index, &flight.described, flight.attempt, outcome);
        }
    }

    /// The turn of a firing has come: the pause, then the rate limit,
    /// and then the action starts.
    fn begin(&mut self, index: usize, event: Fired, now: Instant) {
        if !self.active(index) {
            return;
        }
        let handler = &mut self.list[index];
        let mut keys = Vec::new();
        for word in &handler.key {
            match events::key(&word.get(&event.record, &handler.params)) {
                Some(key) => keys.push(key),
                None => {
                    let line = format!("handler {}: gave up on {}: `{word}` is absent", handler.name, event.name);
                    self.log.push(line);
                    return;
                }
            }
        }
        if handler.pauses.get(&keys).is_some_and(|start| handler.in_pause(*start, now)) {
            return;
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
            handler.waiting.clear();
            self.log.push(format!(
                "handler {0}: disabled by its rate limit of {1}; `handler {0} enable` switches it on again",
                handler.name,
                handler.rate_words()
            ));
            return;
        }
        handler.rate = handler.rate.map(|(start, counted)| (start, counted + 1));
        self.log.push(format!("handler {}: acting on {}", handler.name, event.name));
        handler.running = Some(Running {
            event,
            keys,
            next: 0,
            flight: None,
        });
    }

    /// The next command of the firing the handler at `index` is carrying
    /// out: handed to the bot, or carried out here. With no command left
    /// the action has succeeded and the pause starts.
    fn step(&mut self, index: usize, now: Instant) -> Option<Job> {
        let handler = &mut self.list[index];
        let running = handler.running.as_mut()?;
        let Some(step) = handler.action.get(running.next).cloned() else {
            let keys = std::mem::take(&mut running.keys);
            handler.running = None;
            handler.start_pause(keys, now);
            return None;
        };
        let event = running.event.record.clone();
        let absent = |word: &Word| format!("`{word}` is absent");
        match &step.command {
            Command::Im { kind, to, text } => {
                let (to, shown) = match to {
                    Word::Literal(word) => (word.clone(), word.clone()),
                    word => match word.get(&event, &handler.params) {
                        value @ Value::Record(_) => match events::key(&value) {
                            Some(Key::Uuid(uuid)) => (uuid.to_string(), value.show()),
                            _ => return self.give_up(index, &absent(word)),
                        },
                        _ => return self.give_up(index, &absent(word)),
                    },
                };
                let mut parts = Vec::new();
                for word in text {
                    match word.get(&event, &handler.params) {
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
                let running = handler.running.as_mut()?;
                running.flight = Some(Flight {
                    answer,
                    described: format!("im {option}{shown} {text}"),
                    attempt: step.attempt,
                });
                Some(Job {
                    handler: handler.name.clone(),
                    request: Request::Im { to, text, kind: *kind },
                    reply,
                    standing: Standing::Held,
                })
            }
            Command::PauseStart { handler: target, keys } => {
                let values: Vec<Value> = keys.iter().map(|word| word.get(&event, &handler.params)).collect();
                if let Some(place) = values.iter().position(Value::is_absent) {
                    return self.give_up(index, &absent(&keys[place]));
                }
                let outcome = self.start_from_action(target, keys, &values, now);
                self.settle(index, &step.to_string(), step.attempt, outcome);
                None
            }
            Command::PauseReset { handler: target } => {
                let outcome = self.find(target).map(|target| {
                    self.pause_reset(target, now);
                });
                self.settle(index, &step.to_string(), step.attempt, outcome);
                None
            }
        }
    }

    /// `handler NAME pause start` of an action: the values of an event
    /// go in as they are, and a written one is read as the key's type.
    fn start_from_action(&mut self, target: &str, words: &[Word], values: &[Value], now: Instant) -> Result<(), String> {
        let target = self.find(target)?;
        let types = self.list[target].key_types()?;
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

    /// A command of the firing was answered. A refusal ends the action
    /// unless the command is marked with `try`; a handler that was
    /// disabled meanwhile ends its firing after this command.
    fn settle(&mut self, index: usize, described: &str, attempt: bool, outcome: Result<(), String>) {
        let active = self.active(index);
        let handler = &mut self.list[index];
        let Some(running) = handler.running.as_mut() else {
            return;
        };
        if let Err(reason) = &outcome {
            self.log.push(format!("handler {}: {described} refused: {reason}", handler.name));
        }
        if outcome.is_err() && !attempt {
            handler.running = None;
            return;
        }
        running.next += 1;
        if !active && running.next < handler.action.len() {
            handler.running = None;
        }
    }

    /// Gives up the firing the handler at `index` is carrying out: a
    /// value it needs is absent.
    fn give_up(&mut self, index: usize, why: &str) -> Option<Job> {
        let handler = &mut self.list[index];
        if let Some(running) = handler.running.take() {
            self.log
                .push(format!("handler {}: gave up on {}: {why}", handler.name, running.event.name));
        }
        None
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
            HandlerForm::ParamAdd {
                param: "message".to_string(),
                ty: Some("string".to_string()),
            },
            HandlerForm::FilterAdd {
                left: "$ev.offline".to_string(),
                equal: true,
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
                let (param, value) = ("message".to_string(), text.clone());
                self.autoreply_handler(HandlerForm::ParamSet { param, value }, now)?;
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
/// the `handler` and `autoreply` commands.
impl russel_core::handler::Handler for Handlers {
    fn name(&self) -> &'static str {
        "scripted"
    }

    fn wants(&self, event: &str) -> bool {
        (0..self.list.len()).any(|index| self.active(index) && events::covers(self.list[index].event.name, event))
    }

    fn fire(&mut self, event: &Event, _view: &dyn View, _now: Instant) {
        Handlers::fire(self, event);
    }

    fn next(&mut self, _view: &dyn View, now: Instant) -> Option<Act> {
        Handlers::next(self, now).map(Act::Command)
    }

    fn command(&mut self, request: &Request, _origin: Origin, _view: &dyn View, now: Instant) -> Option<Result<String, String>> {
        match request {
            Request::Handler(request) => Some(Handlers::command(self, request.clone(), now)),
            Request::Autoreply(request) => Some(self.autoreply(request.clone(), now)),
            _ => None,
        }
    }

    fn take_log(&mut self) -> Vec<String> {
        Handlers::take_log(self)
    }
}

#[cfg(test)]
mod tests;
