//! What the bot offers a handler: a part of the program that is handed
//! the events it asks for and acts on them by giving the bot commands,
//! which the bot carries out as the handler's and answers. A handler may
//! answer control commands of its own too. The bot keeps its handlers in
//! a `Set`, in the order it was made with, and neither knows more of the
//! other than what is here.

use crate::commands::Origin;
use crate::control::{Request, Response};
use crate::events::Event;
use std::sync::mpsc::Sender;
use std::time::Instant;

/// A command the bot is to carry out as a handler's, and where its
/// answer goes.
pub struct Job {
    /// Whose command it is: for the scripted handlers, the handler whose
    /// action the command belongs to.
    pub handler: String,
    pub request: Request,
    pub reply: Sender<Response>,
}

/// A handler of the bot.
pub trait Handler {
    /// For the operator log and for errors.
    fn name(&self) -> &'static str;

    /// Whether the handler is handed the event of this full name. The
    /// answer may change while the bot runs.
    fn wants(&self, event: &str) -> bool;

    /// An event the handler wants fired. The handler only takes note:
    /// what it does about it, it gives out through `next`.
    fn fire(&mut self, event: &Event, now: Instant);

    /// The next command the bot is to carry out as this handler's. The
    /// answer comes over the channel of the `Job`; `None` when nothing
    /// more can start before an answer or an event comes.
    fn next(&mut self, now: Instant) -> Option<Job>;

    /// A control command of the handler's own: its answer, or `None` for
    /// any other command. `origin` is `Origin::Page` for a command a
    /// module sent by itself and `Origin::Operator` for the operator's.
    fn command(&mut self, request: &Request, origin: Origin, now: Instant) -> Option<Result<String, String>>;

    /// Lines for the operator log since this was last asked.
    fn take_log(&mut self) -> Vec<String>;
}

/// The handlers of a bot, in the order the bot was made with. None is
/// added or removed while the bot runs.
#[derive(Default)]
pub struct Set {
    handlers: Vec<Box<dyn Handler>>,
}

impl Set {
    pub fn new(handlers: Vec<Box<dyn Handler>>) -> Set {
        Set { handlers }
    }

    /// Hands the event to every handler that wants it, in their order.
    pub fn fire(&mut self, event: &Event, now: Instant) {
        let name = event.name();
        for handler in &mut self.handlers {
            if handler.wants(name) {
                handler.fire(event, now);
            }
        }
    }

    /// The next command to carry out: that of the first handler that has
    /// one.
    pub fn next(&mut self, now: Instant) -> Option<Job> {
        self.handlers.iter_mut().find_map(|handler| handler.next(now))
    }

    /// Offers a control command to the handlers in their order: the
    /// answer of the first that takes it, or `None` when none does.
    pub fn command(&mut self, request: &Request, origin: Origin, now: Instant) -> Option<Result<String, String>> {
        self.handlers.iter_mut().find_map(|handler| handler.command(request, origin, now))
    }

    /// The lines the handlers wrote for the operator log since this was
    /// last asked, in the handlers' order.
    pub fn take_log(&mut self) -> Vec<String> {
        self.handlers.iter_mut().flat_map(|handler| handler.take_log()).collect()
    }
}

/// A handler for tests, here and beside the handlers: it takes down what
/// the bot hands it and gives out what the test tells it to.
#[cfg(any(test, feature = "testing"))]
pub mod testing {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;
    use std::sync::mpsc::{self, Receiver};

    /// What several recording handlers were handed, in the order they
    /// were: each line is the handler's name, `: ` and the event's name.
    #[derive(Clone, Default)]
    pub struct Journal(Rc<RefCell<Vec<String>>>);

    impl Journal {
        /// The lines since this was last asked.
        pub fn take(&self) -> Vec<String> {
            std::mem::take(&mut self.0.borrow_mut())
        }

        /// A recording handler that writes into this journal, and the
        /// test's hold on it.
        pub fn handler(&self, name: &'static str, wants: &[&str]) -> (Box<dyn Handler>, Recording) {
            let tape = Tape {
                wants: wants.iter().map(|name| name.to_string()).collect(),
                ..Tape::default()
            };
            let recording = Recording(Rc::new(RefCell::new(tape)));
            let handler = Recorder {
                name,
                journal: self.clone(),
                recording: recording.clone(),
            };
            (Box::new(handler), recording)
        }
    }

    /// A recording handler with a journal of its own.
    pub fn recording(name: &'static str, wants: &[&str]) -> (Box<dyn Handler>, Recording) {
        Journal::default().handler(name, wants)
    }

    #[derive(Default)]
    struct Tape {
        /// The full names of the events the handler wants.
        wants: Vec<String>,
        events: Vec<Event>,
        /// The commands still to give out.
        giving: VecDeque<Request>,
        /// Where the answers of the commands given out come.
        flying: Vec<Receiver<Response>>,
        /// The commands the handler answers, by their names, with the
        /// answer each gets.
        owned: Vec<(String, Result<String, String>)>,
        /// The commands it answered, and the origin it was told.
        asked: Vec<(Request, Origin)>,
        log: Vec<String>,
    }

    /// The test's hold on a recording handler that the bot has.
    #[derive(Clone)]
    pub struct Recording(Rc<RefCell<Tape>>);

    impl Recording {
        /// The events the handler was handed since this was last asked.
        pub fn events(&self) -> Vec<Event> {
            std::mem::take(&mut self.0.borrow_mut().events)
        }

        /// From now on the handler wants the events of these full names.
        pub fn want(&self, wants: &[&str]) {
            self.0.borrow_mut().wants = wants.iter().map(|name| name.to_string()).collect();
        }

        /// The handler gives this command, written as a line of the
        /// control socket, the next time the bot asks it.
        pub fn give(&self, line: &str) {
            let request = Request::decode(line.as_bytes()).unwrap_or_else(|reason| panic!("{line}: {reason}"));
            self.0.borrow_mut().giving.push_back(request);
        }

        /// The answers that have come to the commands given out, in the
        /// order the commands were given.
        pub fn answers(&self) -> Vec<Response> {
            let mut tape = self.0.borrow_mut();
            let mut answers = Vec::new();
            while let Some(answer) = tape.flying.first().and_then(|flight| flight.try_recv().ok()) {
                answers.push(answer);
                tape.flying.remove(0);
            }
            answers
        }

        /// The handler answers the command of this name (`Request::name`)
        /// with `answer` from now on.
        pub fn own(&self, command: &str, answer: Result<&str, &str>) {
            let answer = answer.map(str::to_string).map_err(str::to_string);
            self.0.borrow_mut().owned.push((command.to_string(), answer));
        }

        /// The commands the handler answered since this was last asked,
        /// each with the origin it was told.
        pub fn asked(&self) -> Vec<(Request, Origin)> {
            std::mem::take(&mut self.0.borrow_mut().asked)
        }

        /// The handler gives the bot this line for the operator log.
        pub fn write(&self, line: &str) {
            self.0.borrow_mut().log.push(line.to_string());
        }
    }

    struct Recorder {
        name: &'static str,
        journal: Journal,
        recording: Recording,
    }

    impl Handler for Recorder {
        fn name(&self) -> &'static str {
            self.name
        }

        fn wants(&self, event: &str) -> bool {
            self.recording.0.borrow().wants.iter().any(|wanted| wanted == event)
        }

        fn fire(&mut self, event: &Event, _now: Instant) {
            self.journal.0.borrow_mut().push(format!("{}: {}", self.name, event.name()));
            self.recording.0.borrow_mut().events.push(event.clone());
        }

        fn next(&mut self, _now: Instant) -> Option<Job> {
            let mut tape = self.recording.0.borrow_mut();
            let request = tape.giving.pop_front()?;
            let (reply, answer) = mpsc::channel();
            tape.flying.push(answer);
            Some(Job {
                handler: self.name.to_string(),
                request,
                reply,
            })
        }

        fn command(&mut self, request: &Request, origin: Origin, _now: Instant) -> Option<Result<String, String>> {
            let mut tape = self.recording.0.borrow_mut();
            let answer = tape.owned.iter().find(|(command, _)| command == request.name())?.1.clone();
            tape.asked.push((request.clone(), origin));
            Some(answer)
        }

        fn take_log(&mut self) -> Vec<String> {
            std::mem::take(&mut self.recording.0.borrow_mut().log)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;
    use crate::events::testing::{janes, sent_to_jane};
    use crate::events::SentBy;

    fn list() -> Request {
        Request::decode(b"handler\tlist").unwrap()
    }

    #[test]
    fn an_event_goes_to_every_handler_that_wants_it_in_their_order() {
        let journal = Journal::default();
        let (first, first_got) = journal.handler("first", &["im:avatar"]);
        let (second, second_got) = journal.handler("second", &["im:avatar", "sent:im"]);
        let mut set = Set::new(vec![first, second]);
        set.fire(&janes("hi"), Instant::now());
        assert_eq!(journal.take(), ["first: im:avatar", "second: im:avatar"]);
        assert_eq!(first_got.events(), [janes("hi")]);
        assert_eq!(second_got.events(), [janes("hi")]);
    }

    #[test]
    fn an_event_a_handler_does_not_want_is_not_handed_to_it() {
        let journal = Journal::default();
        let (first, first_got) = journal.handler("first", &["im:avatar"]);
        let (second, _) = journal.handler("second", &["sent:im"]);
        let mut set = Set::new(vec![first, second]);
        set.fire(&sent_to_jane("one moment", false, SentBy::Operator), Instant::now());
        assert_eq!(journal.take(), ["second: sent:im"]);
        assert_eq!(first_got.events(), []);
        // What a handler wants may change while the bot runs.
        first_got.want(&["sent:im"]);
        set.fire(&sent_to_jane("again", false, SentBy::Operator), Instant::now());
        assert_eq!(journal.take(), ["first: sent:im", "second: sent:im"]);
        // A name is the full one: a family is not asked for.
        first_got.want(&["im"]);
        set.fire(&janes("hi"), Instant::now());
        assert_eq!(journal.take(), [] as [String; 0]);
    }

    #[test]
    fn the_next_command_is_that_of_the_first_handler_that_has_one() {
        let (first, first_got) = recording("first", &[]);
        let (second, second_got) = recording("second", &[]);
        let mut set = Set::new(vec![first, second]);
        let now = Instant::now();
        assert!(set.next(now).is_none());
        second_got.give("say\tfrom the second");
        let job = set.next(now).unwrap();
        assert_eq!(job.handler, "second");
        first_got.give("say\tfrom the first");
        second_got.give("say\tone more");
        let said = |job: Job| match job.request {
            Request::Say(text) => (job.handler, text),
            other => panic!("{other:?}"),
        };
        assert_eq!(said(set.next(now).unwrap()), ("first".to_string(), "from the first".to_string()));
        assert_eq!(said(set.next(now).unwrap()), ("second".to_string(), "one more".to_string()));
        assert!(set.next(now).is_none());
        // The answer goes to the handler that gave the command.
        job.reply.send(Response::Ok(None)).unwrap();
        assert_eq!(second_got.answers(), [Response::Ok(None)]);
        assert_eq!(first_got.answers(), []);
    }

    #[test]
    fn a_command_is_answered_by_the_first_handler_that_takes_it() {
        let (first, first_got) = recording("first", &[]);
        let (second, second_got) = recording("second", &[]);
        let (third, third_got) = recording("third", &[]);
        let mut set = Set::new(vec![first, second, third]);
        let now = Instant::now();
        // No handler answers it.
        assert_eq!(set.command(&list(), Origin::Operator, now), None);
        second_got.own("handler", Ok("from the second"));
        third_got.own("handler", Err("from the third"));
        assert_eq!(set.command(&list(), Origin::Page, now), Some(Ok("from the second".to_string())));
        assert_eq!(second_got.asked(), [(list(), Origin::Page)]);
        assert_eq!(first_got.asked(), []);
        assert_eq!(third_got.asked(), []);
        // A refusal is an answer too.
        first_got.own("handler", Err("from the first"));
        assert_eq!(set.command(&list(), Origin::Operator, now), Some(Err("from the first".to_string())));
        assert_eq!(second_got.asked(), []);
        // Another command is none of theirs.
        let status = Request::decode(b"autoreply\tstatus").unwrap();
        assert_eq!(set.command(&status, Origin::Operator, now), None);
    }

    #[test]
    fn the_lines_for_the_log_come_in_the_handlers_order() {
        let (first, first_got) = recording("first", &[]);
        let (second, second_got) = recording("second", &[]);
        let mut set = Set::new(vec![first, second]);
        second_got.write("second: one");
        first_got.write("first: one");
        first_got.write("first: two");
        assert_eq!(set.take_log(), ["first: one", "first: two", "second: one"]);
        assert_eq!(set.take_log(), [] as [String; 0]);
    }
}
