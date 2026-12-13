use super::*;
use russel_core::control::{request_line, split};
use russel_core::events::testing::*;
use russel_core::events::SentBy;
use russel_core::handler::testing::Sight;
use uuid::Uuid;

/// The handlers with a stand-in for the bot: it carries out what they
/// ask for and answers each request.
struct Rig {
    handlers: Handlers,
    now: Instant,
    /// When the rig was made: `now` at first.
    began: Instant,
    /// The instant messages carried out: the handler, the recipient,
    /// the text and the type.
    done: Vec<(String, String, String, ImType)>,
    /// The lines of local chat carried out: the handler, the channel,
    /// the volume and the text.
    said: Vec<(String, i32, u8, String)>,
    /// The lines of group chat carried out: the handler, the group as
    /// the request names it, and the text.
    grouped: Vec<(String, String, String)>,
    /// The texts of the instant messages and of the lines of chat the
    /// stand-in refuses.
    refused: Vec<&'static str>,
    /// What the handlers are told when they ask the bot.
    sight: Sight,
    /// The `accept` and `decline` commands carried out: the handler and
    /// the command as a line.
    answers: Vec<(String, String)>,
    /// What the stand-in answers such a command with, when it refuses.
    refusal: Option<&'static str>,
    /// The requests that wait at the stand-in, which numbers them, and
    /// the number it gave last.
    requests: russel_core::perms::Waiting,
    numbered: u64,
    /// The payments carried out: the handler and the request.
    payments: Vec<(String, Request)>,
    /// What the stand-in answers a payment with, when it refuses.
    pay_refusal: Option<&'static str>,
    /// The `dialog` commands carried out: the handler and the request.
    dialog_requests: Vec<(String, DialogRequest)>,
    /// What the stand-in answers a `dialog` command with, when it refuses.
    dialog_refusal: Option<&'static str>,
    /// The commands that move the avatar, which the stand-in answers
    /// only when the test says: the handler, the request and its reply.
    moving: VecDeque<(String, Request, mpsc::Sender<Response>)>,
    /// The `accept` of a teleport offer waits among them too.
    hold_accepts: bool,
    /// The commands of `scripted/tests/commands.rs` that are answered
    /// when they are handed to the simulator, as they were asked for: the
    /// handler and the request. A `tplm`, an `attach`, a `wear` and a
    /// `detach` wait among the movements instead.
    given: Vec<(String, Request)>,
    /// What the stand-in answers such a command with, when it refuses.
    given_refusal: Option<&'static str>,
    /// The lookups the handlers asked for, in order; the test answers
    /// them in `sight.looked_up`.
    asked: Vec<events::Lookup>,
}

impl Rig {
    fn new() -> Rig {
        let now = Instant::now();
        Rig {
            handlers: Handlers::default(),
            now,
            began: now,
            done: Vec::new(),
            said: Vec::new(),
            grouped: Vec::new(),
            refused: Vec::new(),
            sight: Sight::default(),
            answers: Vec::new(),
            refusal: None,
            requests: russel_core::perms::Waiting::default(),
            numbered: 0,
            payments: Vec::new(),
            pay_refusal: None,
            dialog_requests: Vec::new(),
            dialog_refusal: None,
            moving: VecDeque::new(),
            hold_accepts: false,
            given: Vec::new(),
            given_refusal: None,
            asked: Vec::new(),
        }
    }

    /// A request begins to wait: its event, with the number the bot
    /// would give it. `granted` are the kinds RLV has the bot grant.
    fn waits(&mut self, request: russel_core::perms::Request, granted: &[russel_core::perms::Kind]) -> Event {
        self.requests.push(request);
        self.numbered += 1;
        let waiting = self.requests.get(self.numbered).expect("the request waits");
        self.sight.waiting.push(self.numbered);
        Event::Request(events::request(waiting, granted, &nobody))
    }

    /// Carries out `global LINE`, split as the startup script splits it.
    fn global(&mut self, line: &str) -> Result<String, String> {
        let args = split(&format!("global {line}")).unwrap();
        match Request::decode(request_line(&args).as_bytes())? {
            Request::Global(request) => self.handlers.global_command(request),
            other => panic!("{line}: not a global command: {other:?}"),
        }
    }

    fn global_ok(&mut self, line: &str) -> String {
        self.global(line).unwrap_or_else(|reason| panic!("global {line}: {reason}"))
    }

    fn global_err(&mut self, line: &str) -> String {
        match self.global(line) {
            Err(reason) => reason,
            Ok(answer) => panic!("global {line}: expected an error, got: {answer}"),
        }
    }

    /// Carries out `handler LINE`, split as the startup script splits it.
    fn run(&mut self, line: &str) -> Result<String, String> {
        let args = split(&format!("handler {line}")).unwrap();
        match Request::decode(request_line(&args).as_bytes())? {
            Request::Handler(request) => self.handlers.command(request, self.now),
            other => panic!("{line}: not a handler command: {other:?}"),
        }
    }

    fn ok(&mut self, line: &str) -> String {
        self.run(line).unwrap_or_else(|reason| panic!("{line}: {reason}"))
    }

    fn err(&mut self, line: &str) -> String {
        match self.run(line) {
            Err(reason) => reason,
            Ok(answer) => panic!("{line}: expected an error, got: {answer}"),
        }
    }

    fn set(&mut self, lines: &[&str]) {
        for line in lines {
            self.ok(line);
        }
    }

    /// Carries out what the handlers ask for until nothing more starts.
    fn carry_out(&mut self) {
        while let Some(act) = self.handlers.act(&self.sight, self.now) {
            let job = match act {
                Act::Command(job) => job,
                Act::Lookup(lookup) => {
                    self.asked.push(lookup);
                    continue;
                }
                _ => panic!("the handlers asked for what is neither a command nor a lookup"),
            };
            assert_eq!(job.standing, Standing::Held);
            let (to, text, kind) = match job.request {
                Request::Im { to, text, kind } => (to, text, kind),
                // A movement waits for the test to answer it.
                request @ (Request::Tp(_) | Request::Sit(_) | Request::Stand | Request::Home) => {
                    self.moving.push_back((job.handler, request, job.reply));
                    continue;
                }
                // A command that waits for what the avatar comes to
                // wear, or for its arrival.
                request @ (Request::Tplm(_) | Request::Attach { .. } | Request::Wear(_) | Request::Detach(_)) => {
                    self.moving.push_back((job.handler, request, job.reply));
                    continue;
                }
                // One that is answered when it is handed on.
                request @ (Request::AskTp { .. }
                | Request::SendTp { .. }
                | Request::AddFriend { .. }
                | Request::Touch(..)
                | Request::Group(GroupRequest::Invite { .. })
                | Request::Anim { .. }
                | Request::Sound(_)
                | Request::Ding { .. }) => {
                    let answer = match self.given_refusal {
                        Some(reason) => Response::Error(reason.to_string()),
                        None => Response::Ok(None),
                    };
                    self.given.push((job.handler, request));
                    let _ = job.reply.send(answer);
                    continue;
                }
                request @ Request::Accept { .. } if self.hold_accepts => {
                    self.moving.push_back((job.handler, request, job.reply));
                    continue;
                }
                // An answer to a request: it no longer waits when the
                // stand-in takes the answer.
                // The kinds to grant follow the request: `accept script #3
                // anim controls`.
                Request::Accept { kind, who, pay, only } => {
                    assert_eq!(pay, None, "an action pays nothing");
                    let who = who.map(|who| match &only {
                        Some(kinds) => {
                            let kinds: Vec<&str> = kinds.iter().map(|kind| kind.name()).collect();
                            format!("{who} {}", kinds.join(" "))
                        }
                        None => who,
                    });
                    self.answer(job.handler, "accept", &kind, who, &job.reply);
                    continue;
                }
                Request::Decline { kind, who } => {
                    self.answer(job.handler, "decline", &kind, who, &job.reply);
                    continue;
                }
                // A line of local chat, as the action names it.
                Request::Chat { channel, volume, text } => {
                    let answer = match self.refused.contains(&text.as_str()) {
                        true => Response::Error("the stand-in refuses it".to_string()),
                        false => Response::Ok(None),
                    };
                    self.said.push((job.handler, channel, volume, text));
                    let _ = job.reply.send(answer);
                    continue;
                }
                // A line in a group's chat: the group is a field of its
                // own, and the text another.
                Request::Group(GroupRequest::Chat { group, text }) => {
                    let answer = match self.refused.contains(&text.as_str()) {
                        true => Response::Error("the stand-in refuses it".to_string()),
                        false => Response::Ok(Some(format!("said in {group}"))),
                    };
                    self.grouped.push((job.handler, group, text));
                    let _ = job.reply.send(answer);
                    continue;
                }
                // A payment: kept as it was asked for, and answered.
                request @ Request::Pay { .. } => {
                    let answer = match self.pay_refusal {
                        Some(reason) => Response::Error(reason.to_string()),
                        None => Response::Ok(Some("paid".to_string())),
                    };
                    self.payments.push((job.handler, request));
                    let _ = job.reply.send(answer);
                    continue;
                }
                // An answer to a dialog, or its ignore: it no longer waits
                // when the stand-in takes it.
                Request::Dialog(request) => {
                    let answer = match self.dialog_refusal {
                        Some(reason) => Response::Error(reason.to_string()),
                        None => {
                            let which = match &request {
                                DialogRequest::Answer { which, .. } | DialogRequest::Ignore(which) => which.clone(),
                                other => panic!("an action asked for {other:?}"),
                            };
                            let number: u64 = which.parse().expect("an action names a dialog by its number");
                            self.sight.dialogs.retain(|waits| *waits != number);
                            Response::Ok(Some(format!("closed dialog {number}")))
                        }
                    };
                    self.dialog_requests.push((job.handler, request));
                    let _ = job.reply.send(answer);
                    continue;
                }
                other => panic!("an action asked for {other:?}"),
            };
            let answer = match self.refused.contains(&text.as_str()) {
                true => Response::Error("the stand-in refuses it".to_string()),
                false => Response::Ok(Some(format!("sent to {to}"))),
            };
            self.done.push((job.handler, to, text, kind));
            let _ = job.reply.send(answer);
        }
    }

    fn answer(&mut self, handler: String, verb: &str, kind: &str, who: Option<String>, reply: &mpsc::Sender<Response>) {
        let who = who.expect("an action names the request");
        self.answers.push((handler, format!("{verb} {kind} {who}")));
        let answer = match self.refusal {
            Some(reason) => Response::Error(reason.to_string()),
            None => {
                let number = who.split(' ').next().and_then(|who| who.strip_prefix('#'));
                if let Some(number) = number.and_then(|number| number.parse::<u64>().ok()) {
                    self.sight.waiting.retain(|waits| *waits != number);
                }
                Response::Ok(None)
            }
        };
        let _ = reply.send(answer);
    }

    fn fire(&mut self, event: &Event) {
        self.handlers.fire(event, &self.sight, self.now);
        self.carry_out();
    }

    /// The `accept` and `decline` commands carried out since the last
    /// look, with the handlers that gave them.
    fn answered(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.answers)
    }

    /// The texts of the instant messages sent since the last look, with
    /// the handlers that sent them.
    fn sent(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.done)
            .into_iter()
            .map(|(handler, _, text, _)| (handler, text))
            .collect()
    }

    /// The lines of local chat said since the last look: the handler,
    /// the channel, the volume and the text.
    fn spoken(&mut self) -> Vec<(String, i32, u8, String)> {
        std::mem::take(&mut self.said)
    }

    /// The lines of group chat said since the last look: the handler,
    /// the group as the request names it, and the text.
    fn in_groups(&mut self) -> Vec<(String, String, String)> {
        std::mem::take(&mut self.grouped)
    }

    /// How many instant messages were sent since the last look.
    fn count(&mut self) -> usize {
        self.sent().len()
    }

    fn log(&mut self) -> Vec<String> {
        self.handlers.take_log()
    }

    fn later(&mut self, seconds: u64) {
        self.now += Duration::from_secs(seconds);
    }

    fn state(&mut self, name: &str) -> String {
        let listed = self.ok("list");
        let line = listed.lines().find(|line| line.starts_with(&format!("{name}\t")));
        line.unwrap_or_else(|| panic!("{name} is not listed"))
            .rsplit('\t')
            .next()
            .unwrap()
            .to_string()
    }
}

mod arrivals;
mod autoaccept;
mod blocks;
mod braces;
mod casts;
mod changed;
mod chat;
mod commands;
mod comparisons;
mod counts;
mod dialogs;
mod ding;
mod expressions;
mod family;
mod find;
mod grid;
mod group_chat;
mod ifs;
mod is;
mod lazy;
mod lazy_lists;
mod locals;
mod lower;
mod measure;
mod money;
mod moved;
mod movement;
mod nearby;
mod objects;
mod outcomes;
mod pace;
mod pay;
mod requests;
mod restored;
mod session;
mod state;
mod subs;
mod templates;
mod timer;
mod variables;
mod writes;
mod zones;

const MINUTE: u64 = 60;
const HOUR: u64 = 3600;

/// A rig with the enabled handler `greet` for `im:avatar` that answers
/// `hello`.
fn greeting() -> Rig {
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet action im $ev.sender hello", "greet enable"]);
    rig
}

/// The same handler, disabled, with what `lines` add, and then enabled.
fn greeting_with(lines: &[&str]) -> Rig {
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet action im $ev.sender hello"]);
    rig.set(lines);
    rig.ok("greet enable");
    rig
}

fn johns(text: &str) -> Event {
    im_of(john(), "John Roe", text)
}

fn pair(handler: &str, text: &str) -> (String, String) {
    (handler.to_string(), text.to_string())
}

// ------------------------------------------------- making and naming

#[test]
fn a_handler_is_made_by_its_event() {
    let mut rig = Rig::new();
    assert_eq!(rig.ok("list"), "there are no handlers");
    assert_eq!(rig.ok("greet event im:avatar"), "handler greet: made, disabled, for im:avatar");
    assert_eq!(rig.ok("list"), "greet\tim:avatar\tdisabled");
    // The event of a disabled handler can be changed.
    rig.ok("greet event im");
    assert_eq!(rig.ok("list"), "greet\tim\tdisabled");
    rig.ok("greet event im:avatar");
    assert_eq!(rig.ok("list"), "greet\tim:avatar\tdisabled");
}

#[test]
fn every_other_form_needs_a_handler_that_exists() {
    let mut rig = Rig::new();
    for form in [
        "enable",
        "disable",
        "delete",
        "show",
        "pause reset",
        "action im x y",
        "pause on sent:im",
    ] {
        let reason = rig.err(&format!("greet {form}"));
        assert!(
            reason.contains("`greet`") && reason.contains("handler greet event"),
            "{form}: {reason}"
        );
    }
    assert_eq!(rig.ok("list"), "there are no handlers");
}

#[test]
fn names_are_words_of_letters_digits_and_two_signs() {
    let mut rig = Rig::new();
    for name in ["greet", "a", "Greet_2-b", &"x".repeat(32)] {
        rig.ok(&format!("{name} event im"));
    }
    for name in [
        "\"my handler\"",
        "gr.eet",
        "gr$eet",
        "\"\"",
        &"x".repeat(33),
        "a:b:c",
        "greet:",
        ":b",
    ] {
        let reason = rig.err(&format!("{name} event im"));
        assert!(reason.contains("letters, digits"), "{name}: {reason}");
    }
    assert!(check_name("list").unwrap_err().contains("`list`"));
    // The word after `handler` is the form that lists them.
    assert!(rig.err("list event im").contains("`handler list` takes no arguments"));
}

#[test]
fn this_and_parent_name_no_handler_outside_an_action() {
    // Scenarios "A word of an action as a name" of "Making and naming a
    // handler" and "Outside an action" of "This and parent in an action".
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet action im $ev.sender hello"]);
    for word in ["this", "parent"] {
        for form in [
            "event im",
            "show",
            "enable",
            "disable",
            "delete",
            "param",
            "param seen type string",
            "filter add $ev.text == hi",
            "action im $ev.sender hello",
            "pause on sent:im $ev.to",
        ] {
            let reason = rig.err(&format!("{word} {form}"));
            assert_eq!(
                reason,
                format!(
                    "`{word}` names no handler here: `this` and `parent` name a handler inside an action only, \
                     `this` the handler whose action it is and `parent` the handler that one depends on, and no \
                     handler is named either"
                ),
                "{word} {form}"
            );
        }
        assert!(check_name(word).unwrap_err().contains("inside an action only"));
    }
    assert_eq!(rig.ok("list"), "greet\tim:avatar\tdisabled");
    // A dependent handler may have either word after its `:`.
    assert_eq!(rig.ok("greet:this event im"), "handler greet:this: made, disabled, for im");
    assert_eq!(rig.ok("greet:parent event im"), "handler greet:parent: made, disabled, for im");
    rig.ok("greet:this show");
}

#[test]
fn an_event_is_one_of_the_table() {
    let mut rig = Rig::new();
    // Scenario "Not an event yet" of "Event names".
    let reason = rig.err("x event session:logout");
    assert!(reason.contains("`session:logout`") && reason.contains("`im:avatar`"), "{reason}");
    assert!(reason.contains("`sent:im`") && reason.contains("`chat:say`"), "{reason}");
    assert!(reason.contains("`group:chat`") && reason.contains("`sent:group`"), "{reason}");
    assert_eq!(rig.ok("list"), "there are no handlers");
    rig.ok("x event sent:im");
    assert!(rig.err("x event group:conference").contains("`group:conference`"));
    assert_eq!(rig.ok("list"), "x\tsent:im\tdisabled");
}

#[test]
fn placed_the_movements_and_the_placement_are_events_of_the_table() {
    let mut rig = Rig::new();
    // Made for `placed`, as for any event of the table.
    rig.ok("back event placed");
    assert_eq!(rig.ok("list"), "back\tplaced\tdisabled");
    // And for the movements and the placement.
    for name in ["moved:tp", "moved", "placement"] {
        rig.ok(&format!("{} event {name}", name.replace(':', "-")));
    }
    assert_eq!(
        rig.ok("list"),
        "back\tplaced\tdisabled\nmoved-tp\tmoved:tp\tdisabled\nmoved\tmoved\tdisabled\nplacement\tplacement\tdisabled"
    );
    // `state:position` is none: refused with the list of the events,
    // which names `state`.
    let reason = rig.err("x event state:position");
    assert!(reason.contains("`state:position`") && reason.contains("`placed`"), "{reason}");
    let listed = reason.split_once("the events are").map_or(reason.as_str(), |(_, listed)| listed);
    assert!(listed.contains("`state`"), "{reason}");
    assert!(listed.contains("`moved`") && listed.contains("`placement`"), "{reason}");
}

#[test]
fn a_handler_is_handed_the_events_its_name_stands_for() {
    let mut rig = Rig::new();
    rig.set(&[
        "all event im",
        "all action im jane.doe seen",
        "all enable",
        "avatars event im:avatar",
        "avatars action im $ev.sender hello",
        "avatars enable",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), [pair("all", "seen"), pair("avatars", "hello")]);
    rig.fire(&objects(None, jane(), false));
    assert_eq!(rig.sent(), [pair("all", "seen")]);
    let grid = message(
        russel_protocol::session::Source::System {
            name: "Second Life".to_string(),
        },
        "maintenance",
    );
    rig.fire(&events::im(&grid, &nobody, 0));
    assert_eq!(rig.sent(), [pair("all", "seen")]);
    // A sent message is no `im` event.
    rig.fire(&sent_to_jane("x", false, SentBy::Operator));
    assert_eq!(rig.sent(), []);
}

// -------------------------------------------------------- parameters

#[test]
fn a_parameter_has_a_type_and_a_value() {
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet param message type string"]);
    assert_eq!(
        rig.ok("greet param message set back in  an hour"),
        "handler greet param message = back in an hour"
    );
    assert!(rig.ok("greet show").contains("\n  message (string) = back in an hour\n"));
    rig.set(&["greet param count type int", "greet param count set 3"]);
    let reason = rig.err("greet param count set many");
    assert!(reason.contains("`int`") && reason.contains("`many`"), "{reason}");
    assert!(rig.ok("greet show").contains("\n  count (int) = 3\n"));
    rig.set(&[
        "greet param wait type duration",
        "greet param wait set 90s",
        "greet param loud type bool",
        "greet param loud set true",
    ]);
    assert!(rig.ok("greet show").contains("\n  wait (duration) = 1m30s\n  loud (bool) = true\n"));
    assert!(rig.err("greet param loud set yes").contains("`bool`"));
}

#[test]
fn parameters_that_exist_and_that_do_not() {
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet param message type string"]);
    assert_eq!(
        rig.ok("greet param message type string"),
        "handler greet param message: type string already; nothing changed"
    );
    let reason = rig.err("greet param text set hi");
    assert!(
        reason.contains("`text`") && reason.contains("handler greet param text type"),
        "{reason}"
    );
    let reason = rig.err("greet param when type time");
    assert!(reason.contains("`time`") && reason.contains("`string`, `int`, `float`"), "{reason}");
    assert!(rig.err("greet param a.b type string").contains("letters, digits"));
    assert!(rig.ok("greet show").contains("\n  message (string): no value\n"));
}

// ------------------------------------------------- dependent handlers

#[test]
fn a_dependent_handler_needs_the_handler_it_depends_on() {
    let mut rig = Rig::new();
    let reason = rig.err("greet:seen event sent:im");
    assert!(reason.contains("`greet`") && reason.contains("handler greet event"), "{reason}");
    rig.ok("greet event im:avatar");
    rig.ok("greet:seen event sent:im");
    assert_eq!(rig.ok("list"), "greet\tim:avatar\tdisabled\ngreet:seen\tsent:im\tdisabled");
}

/// `greet` for `im:avatar` and `greet:seen` for `sent:im`, both enabled.
/// `greet:seen` starts the pause of `greet`, which has none by itself.
fn family() -> Rig {
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet action im $ev.sender hello",
        "greet pause key $ev.sender",
        "greet:seen event sent:im",
        "greet:seen action handler greet pause start $ev.to",
        "greet enable",
        "greet:seen enable",
    ]);
    rig
}

/// Whether `greet:seen` acts on an instant message to Jane.
fn seen_acts(rig: &mut Rig) -> bool {
    rig.log();
    rig.fire(&sent_to_jane("x", false, SentBy::Operator));
    rig.log()
        .iter()
        .any(|line| line.starts_with("handler greet:seen: acting on sent:im"))
}

#[test]
fn a_dependent_handler_acts_while_both_are_enabled() {
    let mut rig = family();
    assert!(seen_acts(&mut rig));
    // Disabled with its handler, and back with it.
    rig.ok("greet disable");
    assert!(!seen_acts(&mut rig));
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert!(rig.state("greet:seen").starts_with("enabled, and not acting"));
    rig.ok("greet enable");
    assert!(seen_acts(&mut rig));
    assert_eq!(rig.state("greet:seen"), "enabled");
    // Its own switch leaves the handler it depends on alone.
    rig.ok("greet:seen disable");
    assert!(!seen_acts(&mut rig));
    rig.fire(&johns("hi"));
    assert_eq!(rig.count(), 1);
}

#[test]
fn a_handler_is_deleted_with_those_that_depend_on_it() {
    let mut rig = family();
    rig.ok("other event im");
    assert_eq!(rig.ok("greet:seen delete"), "handler greet:seen: deleted");
    rig.ok("greet:seen event sent:im");
    assert_eq!(rig.ok("greet delete"), "handler greet: deleted, with greet:seen");
    assert_eq!(rig.ok("list"), "other\tim\tdisabled");
    let reason = rig.err("greet show");
    assert!(reason.contains("`greet`"), "{reason}");
    assert!(rig.err("greet:seen show").contains("`greet:seen`"));
}

// ------------------------------------------------ values in a command

#[test]
fn a_dollar_word_is_one_of_the_forms() {
    assert_eq!(Word::read("$me"), Ok(Word::Me(vec![])));
    assert_eq!(Word::read("$me.display_name"), Ok(Word::Me(path("display_name"))));
    assert_eq!(Word::read("$ev"), Ok(Word::Ev(vec![])));
    assert_eq!(Word::read("$ev.sender.person.uuid"), Ok(Word::Ev(path("sender.person.uuid"))));
    assert_eq!(
        Word::read("$params.message"),
        Ok(Word::Var {
            home: Home::Params,
            name: "message".to_string(),
            path: vec![]
        })
    );
    for word in ["hello", "$5", "$", "$$5", "$$", "ev.sender", "5$ev", "$ 1"] {
        assert_eq!(Word::read(word), Ok(Word::Literal(word.to_string())), "{word}");
    }
    for word in [
        "$event.sender",
        "$ev.",
        "$ev..x",
        "$params.",
        "$params.a.b-c",
        "$globals",
        "$globals.",
        "$globals.a-b",
        "$evil",
        "$mine",
        "$me.",
        "$me..name",
        "$meow.name",
        "$ev.a-b",
        "$$ev",
    ] {
        let reason = Word::read(word).unwrap_err();
        assert!(reason.contains(&format!("`{word}`")), "{word}: {reason}");
    }
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    assert!(rig.err("greet action im $event.sender hello").contains("`$event.sender`"));
    assert!(rig.err("greet filter add $event.text == hi").contains("`$event.text`"));
    assert!(rig.err("greet pause key $event.sender").contains("`$event.sender`"));
    assert!(rig.ok("greet show").ends_with("action: none"));
}

#[test]
fn a_value_is_one_argument_that_is_never_read_again() {
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param message type string",
        "greet action im $ev.sender $params.message",
    ]);
    for text in [
        "back in an hour",
        "--type regular hello",
        "a\tb  \"quoted\" \\ $ev.text $params.message",
        "/1 not a channel",
    ] {
        let args = ["handler", "greet", "param", "message", "set", text].map(str::to_string);
        let Ok(Request::Handler(request)) = Request::decode(request_line(&args).as_bytes()) else {
            panic!("{text}");
        };
        rig.handlers.command(request, rig.now).unwrap();
        rig.ok("greet enable");
        rig.fire(&janes("hi"));
        assert_eq!(
            rig.done,
            [("greet".to_string(), jane().to_string(), text.to_string(), ImType::Default)],
            "{text}"
        );
        rig.done.clear();
        rig.ok("greet disable");
    }
    // The text of the event goes the same way.
    rig.set(&["greet action im --type regular $ev.sender you said: $ev.text", "greet enable"]);
    rig.fire(&janes("--type autoresponse\tx"));
    assert_eq!(
        rig.done,
        [(
            "greet".to_string(),
            jane().to_string(),
            "you said: --type autoresponse\tx".to_string(),
            ImType::Regular
        )]
    );
}

#[test]
fn the_type_of_a_value_is_the_one_the_argument_asks_for() {
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet action im $ev.sender.uuid hello"]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`uuid`") && reason.contains("`Avatar`"), "{reason}");
    assert_eq!(rig.state("greet"), "disabled");
    // The sender of the family is not known to be an avatar.
    rig.set(&["greet event im", "greet action im $ev.sender hello"]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`Sender`") && reason.contains("`Avatar`"), "{reason}");
    // The event narrows it, and so does a member's name.
    rig.ok("greet event im:avatar");
    assert_eq!(rig.ok("greet enable"), "handler greet: enabled");
    rig.set(&[
        "greet disable",
        "greet event im",
        "greet action im $ev.sender.Avatar hello",
        "greet enable",
    ]);
    rig.set(&["greet disable", "greet action im $ev.sender.person hello", "greet enable"]);
    // A text is asked for after the avatar.
    rig.set(&["greet disable", "greet action im $ev.sender.person $ev.offline"]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`bool`") && reason.contains("`string`"), "{reason}");
    rig.ok("greet action im $ev.sender.person $ev");
    assert!(rig.err("greet enable").contains("`event`"));
}

#[test]
fn a_parameter_there_is_none_of_fits_no_argument() {
    // Scenario "Parameter without a type" of "Types of values in a
    // command".
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet action im $ev.sender $params.message"]);
    let reason = rig.err("greet enable");
    assert!(
        reason.contains("`message`") && reason.contains("handler greet param message type"),
        "{reason}"
    );
    // And a parameter that does not exist is named.
    rig.ok("greet action im $ev.sender $params.text");
    assert!(rig.err("greet enable").contains("no parameter `text`"));
}

// ------------------------------------------------------------ filter

#[test]
fn a_handler_acts_when_every_test_holds() {
    let mut rig = greeting_with(&["greet filter add $ev.offline == false", "greet filter add $ev.sender != jane.doe"]);
    rig.fire(&janes("hi"));
    rig.fire(&johns("hi"));
    assert_eq!(rig.done.len(), 1);
    assert_eq!(rig.done[0].1, john().to_string());
    // Without a test it acts on every event it is handed.
    rig.ok("greet disable");
    assert_eq!(rig.ok("greet filter clear"), "handler greet: removed 2 tests");
    rig.ok("greet enable");
    rig.done.clear();
    rig.fire(&janes("hi"));
    rig.fire(&johns("hi"));
    assert_eq!(rig.count(), 2);
}

#[test]
fn tests_are_numbered_in_the_order_they_were_added() {
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    assert_eq!(
        rig.ok("greet filter add $ev.offline == false"),
        "handler greet: test 1: $ev.offline == false"
    );
    assert_eq!(
        rig.ok("greet filter add $ev.sender != \"Jane Doe\""),
        "handler greet: test 2: $ev.sender != \"Jane Doe\""
    );
    assert!(rig
        .ok("greet show")
        .contains("filter:\n  1. $ev.offline == false\n  2. $ev.sender != \"Jane Doe\"\n"));
    for number in ["0", "3", "x", "-1"] {
        assert!(rig.err(&format!("greet filter remove {number}")).contains("2 tests"), "{number}");
    }
    assert_eq!(
        rig.ok("greet filter remove 1"),
        "handler greet: removed test 1: $ev.offline == false"
    );
    assert!(rig.ok("greet show").contains("filter:\n  1. $ev.sender != \"Jane Doe\"\npause"));
    rig.ok("greet filter remove 1");
    assert!(rig.ok("greet show").contains("\nfilter: none\n"));
}

#[test]
fn a_written_right_side_is_read_as_the_left_sides_type() {
    let mut rig = greeting_with(&[
        "greet event im",
        "greet action im jane.doe seen",
        "greet filter add $ev.offline == false",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    let mut stored = message(
        russel_protocol::session::Source::Avatar {
            id: jane(),
            name: "Jane Doe".to_string(),
        },
        "earlier",
    );
    stored.sent_at = Some(1_600_000_000);
    rig.fire(&events::im(&stored, &nobody, 0));
    assert_eq!(rig.count(), 0);
    // What does not read as the type is refused by `enable`.
    rig.set(&["greet disable", "greet filter add $ev.offline == no"]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("test 2") && reason.contains("`bool`"), "{reason}");
    rig.set(&["greet filter remove 2", "greet filter add $ev.time == 1700000000"]);
    assert!(rig.err("greet enable").contains("no written form"));
}

#[test]
fn a_value_on_the_right_has_the_left_sides_type() {
    let mut rig = greeting_with(&[
        "greet param word type string",
        "greet param word set !help",
        "greet filter add $ev.text == $params.word",
    ]);
    rig.fire(&janes("hello"));
    rig.fire(&janes("!help"));
    assert_eq!(rig.count(), 1);
    // Text is compared letter for letter.
    rig.fire(&janes("!Help"));
    assert_eq!(rig.count(), 0);
    // A new value applies at once.
    rig.ok("greet param word set hello");
    rig.fire(&janes("hello"));
    assert_eq!(rig.count(), 1);
    rig.set(&["greet disable", "greet filter add $ev.offline == $params.word"]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`bool`") && reason.contains("`string`"), "{reason}");
    rig.set(&["greet filter remove 2", "greet filter add $ev.text == $params.other"]);
    assert!(rig.err("greet enable").contains("handler greet param other type"));
    // A parameter can be on the left as well.
    rig.set(&["greet filter remove 2", "greet filter add $params.word == hello", "greet enable"]);
    rig.fire(&janes("hello"));
    assert_eq!(rig.count(), 1);
}

#[test]
fn what_a_test_cannot_compare_is_refused() {
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im",
        "greet action im jane.doe seen",
        "greet filter add $ev.sender == \"Jane Doe\"",
    ]);
    let reason = rig.err("greet enable");
    assert!(
        reason.contains("`Sender`") && reason.contains("`$ev.sender.Avatar`") && reason.contains("`$ev.sender.person`"),
        "{reason}"
    );
    rig.set(&["greet filter clear", "greet filter add $ev.sender.colour == red"]);
    assert!(rig.err("greet enable").contains("`colour`"));
    rig.set(&["greet filter clear", "greet filter add $ev == x"]);
    assert!(rig.err("greet enable").contains("`event`"));
    // The operators of a later change, and a left side that is a word.
    let reason = rig.err("greet filter add $ev.text matches \"h.*\"");
    assert!(reason.contains("==") && reason.contains("!="), "{reason}");
    assert!(rig.err("greet filter add $ev.text ==").contains("=="));
    assert!(rig.err("greet filter add hello == $ev.text").contains("left side"));
    assert!(rig.ok("greet show").contains("filter:\n  1. $ev == x\n"));
}

#[test]
fn enums_and_avatars_are_compared_by_their_names() {
    let mut rig = Rig::new();
    rig.set(&[
        "seen event sent:im",
        "seen action handler seen pause reset",
        "seen filter add $ev.by == operator",
        "seen enable",
    ]);
    rig.fire(&sent_to_jane("x", false, SentBy::Operator));
    rig.fire(&sent_to_jane("x", true, SentBy::Handler));
    assert_eq!(rig.log(), ["handler seen: acting on sent:im"]);
    rig.set(&["seen disable", "seen filter clear", "seen filter add $ev.by == owner"]);
    let reason = rig.err("seen enable");
    assert!(reason.contains("`owner`") && reason.contains("`SentBy`"), "{reason}");
    // An avatar by name, however the name is written, or by UUID.
    for test in [
        "$ev.sender == jane.doe",
        "$ev.sender == \"JANE doe\"",
        &format!("$ev.sender == {}", jane()),
    ] {
        let mut rig = greeting_with(&[&format!("greet filter add {test}")]);
        rig.fire(&janes("hi"));
        rig.fire(&johns("hi"));
        assert_eq!(rig.done.len(), 1, "{test}");
        assert_eq!(rig.done[0].1, jane().to_string(), "{test}");
    }
}

#[test]
fn an_object_is_reached_through_its_person() {
    let known = |id: Uuid| {
        (id == jane()).then(|| russel_protocol::names::Names {
            legacy: "Jane Doe".to_string(),
            display: "JD".to_string(),
        })
    };
    let source = russel_protocol::session::Source::Object {
        id: Some(Uuid::from_bytes([7; 16])),
        name: "Collar".to_string(),
        owner: jane(),
        group_owned: false,
    };
    let of_jane = events::im(&message(source, "locked"), &known, 0);
    let mut rig = greeting_with(&[
        "greet event im",
        "greet action im jane.doe seen",
        "greet filter add $ev.sender.person == \"Jane Doe\"",
    ]);
    rig.fire(&of_jane);
    assert_eq!(rig.count(), 1);
    // The object itself is no avatar.
    rig.set(&[
        "greet disable",
        "greet filter clear",
        "greet filter add $ev.sender.Avatar == \"Jane Doe\"",
        "greet enable",
    ]);
    rig.fire(&of_jane);
    assert_eq!(rig.count(), 0);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
}

#[test]
fn a_test_on_an_absent_value_never_holds() {
    let mut rig = greeting_with(&[
        "greet event im",
        "greet action im jane.doe seen",
        "greet filter add $ev.sender.person != jane.doe",
    ]);
    // No owner is known: the person is absent.
    rig.fire(&objects(None, Uuid::nil(), false));
    // A group's object has no person either.
    rig.fire(&objects(None, jane(), true));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.log(), [] as [String; 0]);
    rig.fire(&johns("hi"));
    assert_eq!(rig.count(), 1);
    rig.set(&[
        "greet disable",
        "greet filter clear",
        "greet filter add $ev.sent_at != $ev.time",
        "greet enable",
    ]);
    rig.fire(&johns("hi"));
    assert_eq!(rig.count(), 0);
}

// ------------------------------------------------------------- pauses

#[test]
fn without_a_key_a_handler_has_one_pause() {
    let mut rig = greeting_with(&["greet pause period 10m"]);
    rig.fire(&janes("hi"));
    rig.later(MINUTE);
    rig.fire(&johns("hi"));
    assert_eq!(rig.sent(), [pair("greet", "hello")]);
    rig.later(10 * MINUTE);
    rig.fire(&johns("hi"));
    assert_eq!(rig.count(), 1);
}

#[test]
fn with_a_key_it_has_a_pause_for_each() {
    let mut rig = greeting_with(&["greet pause period 10m", "greet pause key $ev.sender"]);
    rig.fire(&janes("hi"));
    rig.later(MINUTE);
    rig.fire(&johns("hi"));
    rig.fire(&janes("again"));
    assert_eq!(rig.done.len(), 2);
    assert_eq!(rig.done[1].1, john().to_string());
    assert!(rig.ok("greet show").contains("pause: 10m, key: $ev.sender, running: 2\n"));
    // Two keys are the same when their values are equal one by one.
    let mut rig = greeting_with(&["greet pause period 10m", "greet pause key $ev.sender $ev.text"]);
    for text in ["hi", "hi", "hello", "hi"] {
        rig.fire(&janes(text));
    }
    assert_eq!(rig.count(), 2);
}

#[test]
fn a_pause_of_zero_is_none() {
    let mut rig = greeting_with(&["greet pause key $ev.sender"]);
    for _ in 0..3 {
        rig.fire(&janes("hi"));
    }
    assert_eq!(rig.count(), 3);
    assert!(rig.ok("greet show").contains("pause: 0, key: $ev.sender, running: 0\n"));
}

#[test]
fn a_pause_starts_when_the_action_has_succeeded() {
    let mut rig = greeting_with(&["greet pause period 10m", "greet pause key $ev.sender"]);
    rig.refused = vec!["hello"];
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    rig.refused.clear();
    rig.later(MINUTE);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
}

#[test]
fn a_pause_runs_by_the_current_period() {
    let mut rig = greeting_with(&["greet pause period 2h", "greet pause key $ev.sender"]);
    rig.fire(&janes("hi"));
    rig.later(40 * MINUTE);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    // A shorter period applies at once, on the enabled handler.
    assert_eq!(rig.ok("greet pause period 30m"), "handler greet: pause 30m");
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    assert!(rig.err("greet pause period soon").contains("not a duration"));
    assert!(rig.err("greet pause period 400d").contains("365 days"));
}

#[test]
fn messages_within_the_pause_do_not_extend_it() {
    let mut rig = greeting_with(&["greet pause period 2h", "greet pause key $ev.sender"]);
    let mut acted = Vec::new();
    for half_hour in 0..=6 {
        rig.fire(&janes("hi"));
        if rig.count() == 1 {
            acted.push(half_hour);
        }
        rig.later(30 * MINUTE);
    }
    assert_eq!(acted, [0, 4]);
}

#[test]
fn a_pause_is_started_and_forgotten_by_command() {
    let mut rig = greeting_with(&["greet pause period 2h", "greet pause key $ev.sender"]);
    rig.ok(&format!("greet pause start {}", jane()));
    rig.later(10 * MINUTE);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    // As many values as the key has, and an avatar as a UUID.
    let reason = rig.err("greet pause start");
    assert!(
        reason.contains("1 value, an `Avatar`") && reason.contains("`$ev.sender`"),
        "{reason}"
    );
    assert!(rig.err(&format!("greet pause start {} more", jane())).contains("1 value"));
    assert!(rig.err("greet pause start jane.doe").contains("UUID"));
    assert!(rig.err("greet pause start $ev.sender").contains("written out"));
    rig.fire(&johns("hi"));
    assert_eq!(rig.count(), 1);
    assert_eq!(rig.ok("greet pause reset"), "handler greet: forgot 2 pauses");
    rig.fire(&janes("hi"));
    rig.fire(&johns("hi"));
    assert_eq!(rig.count(), 2);
    assert_eq!(rig.ok("greet pause reset"), "handler greet: forgot 2 pauses");
    assert_eq!(rig.ok("greet pause reset"), "handler greet: forgot 0 pauses");
    // A handler without a key takes no value.
    let mut rig = greeting_with(&["greet pause period 10m"]);
    assert!(rig.err(&format!("greet pause start {}", jane())).contains("has no values"));
    rig.ok("greet pause start");
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.ok("greet pause reset"), "handler greet: forgot 1 pause");
}

#[test]
fn pauses_are_kept_while_disabled_and_forgotten_with_the_key() {
    let mut rig = greeting_with(&["greet pause period 2h", "greet pause key $ev.sender"]);
    rig.fire(&janes("hi"));
    rig.set(&["greet disable", "greet enable"]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    assert!(rig.ok("greet show").contains("running: 1\n"));
    // A key set anew forgets them.
    rig.set(&["greet disable", "greet pause key $ev.sender", "greet enable"]);
    assert!(rig.ok("greet show").contains("running: 0\n"));
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    // And so does deleting the handler.
    rig.set(&["greet delete", "greet event im:avatar", "greet action im $ev.sender hello"]);
    rig.set(&["greet pause period 2h", "greet pause key $ev.sender", "greet enable"]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
}

#[test]
fn a_pause_key_is_made_of_values_a_test_could_compare() {
    let mut rig = Rig::new();
    rig.set(&["greet event im", "greet action im jane.doe seen"]);
    assert!(rig.err("greet pause key").contains("one value or more"));
    assert!(rig.err("greet pause key jane.doe").contains("`jane.doe`"));
    rig.ok("greet pause key $ev.sender");
    let reason = rig.err("greet enable");
    assert!(reason.contains("pause key") && reason.contains("`Sender`"), "{reason}");
    rig.ok("greet pause key $ev.sender.colour");
    assert!(rig.err("greet enable").contains("`colour`"));
    rig.set(&["greet pause key $ev.sender.kind $ev.text $ev.offline", "greet enable"]);
    assert!(rig.err("greet pause start avatar hi").contains("3 values"));
    assert!(rig.err("greet pause start avatar hi maybe").contains("`bool`"));
    assert!(rig.err("greet pause start person hi true").contains("`EntityKind`"));
    rig.ok("greet pause start avatar hi false");
}

// --------------------------------------------------------- rate limit

#[test]
fn a_new_handler_may_act_fifty_times_a_minute() {
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    assert!(rig.ok("greet show").contains("\nrate limit: 50 in 1m\n"));
    assert_eq!(rig.ok("greet rate limit 10"), "handler greet: rate limit 10 in 1m");
    assert_eq!(rig.ok("greet rate period 1h"), "handler greet: rate limit 10 in 1h");
    for limit in ["0", "-1", "many", "1.5"] {
        assert!(rig.err(&format!("greet rate limit {limit}")).contains("1 or more"), "{limit}");
    }
    assert!(rig.err("greet rate period 0").contains("longer than `0`"));
    assert!(rig.err("greet rate period soon").contains("not a duration"));
    assert!(rig.ok("greet show").contains("\nrate limit: 10 in 1h\n"));
}

fn avatar(number: u128) -> Event {
    im_of(Uuid::from_u128(number), &format!("Avatar {number}"), "hi")
}

#[test]
fn one_firing_too_many_disables_the_handler() {
    let mut rig = greeting();
    for number in 1..=51 {
        rig.fire(&avatar(number));
    }
    assert_eq!(rig.count(), 50);
    assert_eq!(rig.state("greet"), "disabled by its rate limit of 50 in 1m");
    let log = rig.log();
    let last = log.last().unwrap();
    assert!(last.starts_with("handler greet: disabled by its rate limit of 50 in 1m"), "{last}");
    assert!(rig
        .ok("greet show")
        .starts_with("handler greet: disabled by its rate limit of 50 in 1m\n"));
    // It stays so until `enable`, which starts the count again.
    rig.later(HOUR);
    rig.fire(&avatar(52));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.ok("greet enable"), "handler greet: enabled");
    for number in 1..=50 {
        rig.fire(&avatar(number));
    }
    assert_eq!(rig.count(), 50);
    assert_eq!(rig.state("greet"), "enabled");
}

#[test]
fn a_new_period_starts_with_the_first_firing_after_the_last() {
    let mut rig = greeting();
    for number in 1..=50 {
        rig.fire(&avatar(number));
    }
    rig.later(2 * MINUTE);
    for number in 1..=50 {
        rig.fire(&avatar(number));
    }
    assert_eq!(rig.count(), 100);
    assert_eq!(rig.state("greet"), "enabled");
    // The values apply at once to an enabled handler.
    rig.later(2 * MINUTE);
    rig.ok("greet rate limit 2");
    for number in 1..=3 {
        rig.fire(&avatar(number));
    }
    assert_eq!(rig.count(), 2);
    assert_eq!(rig.state("greet"), "disabled by its rate limit of 2 in 1m");
}

#[test]
fn what_the_filter_or_a_pause_turns_away_is_not_counted() {
    let mut rig = greeting_with(&["greet rate limit 2", "greet filter add $ev.text == hi"]);
    rig.fire(&janes("one"));
    rig.fire(&janes("two"));
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    assert_eq!(rig.state("greet"), "enabled");
    let mut rig = greeting_with(&["greet rate limit 2", "greet pause period 10m"]);
    for _ in 0..5 {
        rig.fire(&janes("hi"));
    }
    assert_eq!(rig.count(), 1);
    assert_eq!(rig.state("greet"), "enabled");
}

#[test]
fn the_firings_that_wait_are_dropped_with_the_limit() {
    let mut rig = greeting_with(&["greet rate limit 1"]);
    for number in 1..=4 {
        rig.handlers.fire(&avatar(number), &rig.sight, rig.now);
    }
    rig.carry_out();
    assert_eq!(rig.count(), 1);
    assert_eq!(rig.state("greet"), "disabled by its rate limit of 1 in 1m");
    // None of those that waited runs once the handler is enabled again.
    rig.later(HOUR);
    rig.ok("greet enable");
    rig.carry_out();
    assert_eq!(rig.count(), 0);
}

#[test]
fn a_dependent_handler_has_a_limit_of_its_own() {
    let mut rig = family();
    rig.ok("greet:seen rate limit 1");
    rig.fire(&sent_to_jane("one", false, SentBy::Operator));
    rig.fire(&sent_to_jane("two", false, SentBy::Operator));
    assert_eq!(rig.state("greet:seen"), "disabled by its rate limit of 1 in 1m");
    assert_eq!(rig.state("greet"), "enabled");
    rig.fire(&johns("hi"));
    assert_eq!(rig.count(), 1);
}

// ------------------------------------------------------------ actions

#[test]
fn an_action_is_one_command_or_one_on_each_line() {
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet param message type string"]);
    assert_eq!(
        rig.ok("greet action im $ev.sender $params.message"),
        "handler greet: action: im $ev.sender $params.message"
    );
    assert!(rig.ok("greet show").ends_with("action:\n  im $ev.sender $params.message"));
    // One argument is read as the startup script is.
    let script = "greet action \"\n  try im $ev.sender hello\n\n  # the text\n  im $ev.sender $params.message\n\"";
    assert_eq!(
        rig.ok(script),
        "handler greet: action: try im $ev.sender hello; im $ev.sender $params.message"
    );
    assert!(rig
        .ok("greet show")
        .ends_with("action:\n  try im $ev.sender hello\n  im $ev.sender $params.message"));
    // A word with spaces stays one word.
    rig.ok("greet action \"im \\\"Jane Doe\\\" two  words\"");
    assert!(rig.ok("greet show").ends_with("action:\n  im \"Jane Doe\" two words"));
    rig.ok("greet action im --type regular $ev.sender hello");
    assert!(rig.ok("greet show").ends_with("action:\n  im --type regular $ev.sender hello"));
}

#[test]
fn an_action_uses_im_and_two_forms_of_handler() {
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet:seen event sent:im", "other event im"]);
    // Scenario "Not for an action" of "Commands an action may use".
    let reason = rig.err("greet action shutdown");
    assert!(reason.contains("`shutdown`") && reason.contains("`im`"), "{reason}");
    assert!(reason.contains("`say`, `shout` and `whisper`"), "{reason}");
    assert!(reason.contains("every form of `handler NAME` that changes a handler"), "{reason}");
    for command in ["shutdown", "rlv cmd @clear", "autoreply off", "dance"] {
        assert!(rig.err(&format!("greet action {command}")).contains("is no command for an action"));
    }
    // Scenario "Another family": any handler, as its own family is.
    rig.ok("greet action handler other pause reset");
    rig.ok("greet:seen action handler other pause reset");
    rig.ok("greet:seen action handler greet pause start $ev.to");
    rig.ok("greet action handler greet:seen pause reset");
    rig.ok("greet action handler greet pause reset");
    // Every form that changes a handler, its words as written.
    for form in [
        "enable",
        "disable",
        "delete",
        "pause period 1h",
        "pause on sent:im",
        "rate pace 1m",
        "param n type int",
    ] {
        let answer = rig.ok(&format!("greet action handler other {form}"));
        assert_eq!(answer, format!("handler greet: action: handler other {form}"));
    }
    // Scenario "A form that only answers".
    for form in ["handler other show", "handler list", "handler other param"] {
        let reason = rig.err(&format!("greet action {form}"));
        assert!(reason.contains(&format!("`{form}` only answers")), "{form}: {reason}");
        assert!(reason.contains("does not show them"), "{form}: {reason}");
    }
    let reason = rig.err("greet action handler greet pause");
    assert!(reason.contains("`handler NAME pause` takes"), "{reason}");
    rig.ok("greet action im $ev.sender hello");
    // An `im` has an avatar and a message, and a type that is one.
    for command in ["im", "im $ev.sender", "im --type regular $ev.sender", "try"] {
        assert!(rig.run(&format!("greet action {command}")).is_err(), "{command}");
    }
    assert!(rig.err("greet action im hello").contains("single quotes"));
    assert!(rig
        .err("greet action im --type urgent $ev.sender hi")
        .contains("`regular`, `autoresponse` and `default`"));
    assert!(rig.err("greet action \"\n# nothing\n\"").contains("no command"));
    assert!(rig.err("greet action \"im \\\"Jane hi\"").contains("quote"));
}

#[test]
fn a_handler_for_sent_sends_no_instant_message() {
    let mut rig = Rig::new();
    rig.set(&["echo event sent:im", "echo action im $ev.to again"]);
    let reason = rig.err("echo enable");
    assert!(reason.contains("a handler for `sent` sends no instant message"), "{reason}");
    rig.ok("echo event sent");
    assert!(rig.err("echo enable").contains("a handler for `sent`"));
    assert_eq!(rig.state("echo"), "disabled");
}

// ------------------------------------------- enabling and changing

#[test]
fn enable_checks_the_handler() {
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    let reason = rig.err("greet enable");
    assert!(reason.contains("no action") && reason.contains("handler greet action"), "{reason}");
    rig.set(&["greet param message type string", "greet action im $ev.sender $params.message"]);
    let reason = rig.err("greet enable");
    assert!(
        reason.contains("`message`") && reason.contains("handler greet param message set"),
        "{reason}"
    );
    assert_eq!(rig.state("greet"), "disabled");
    rig.ok("greet param message set Away");
    assert_eq!(rig.ok("greet enable"), "handler greet: enabled");
    assert_eq!(rig.ok("greet enable"), "handler greet: already enabled; nothing changed");
    assert!(rig.ok("greet show").starts_with("handler greet: enabled\n"));
}

#[test]
fn enable_checks_the_family_against_the_pause_key() {
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet action im $ev.sender hello",
        "greet pause key $ev.sender",
        "greet pause on sent:im $ev.to",
        "greet pause key $ev.sender $ev.text",
    ]);
    let reason = rig.err("greet enable");
    assert!(
        reason.contains("`greet:pause`") && reason.contains("2 values") && reason.contains("`$ev.sender` and `$ev.text`"),
        "{reason}"
    );
    assert_eq!(rig.state("greet"), "disabled");
    // A dependent handler that is disabled is not looked at.
    rig.set(&["greet:pause disable", "greet enable"]);
    // Enabling it checks it against the key as it is now.
    assert!(rig.err("greet:pause enable").contains("2 values"));
    rig.set(&["greet disable", "greet pause key $ev.text"]);
    let reason = rig.err("greet:pause enable");
    assert!(reason.contains("`Avatar`") && reason.contains("`string`"), "{reason}");
    rig.set(&["greet pause key $ev.sender", "greet:pause enable", "greet enable"]);
    // A written value is read as the key's type.
    rig.set(&["greet:pause disable", "greet:pause action handler greet pause start jane.doe"]);
    assert!(rig.err("greet:pause enable").contains("UUID"));
    rig.ok(&format!("greet:pause action handler greet pause start {}", jane()));
    rig.ok("greet:pause enable");
    // A handler that is gone cannot be named.
    rig.set(&["greet:other event sent:im", "greet:other action handler greet:gone pause reset"]);
    assert!(rig.err("greet:other enable").contains("`greet:gone`"));
}

#[test]
fn what_makes_up_an_enabled_handler_cannot_be_changed() {
    let mut rig = greeting_with(&[
        "greet param message type string",
        "greet param message set Hi",
        "greet action im $ev.sender $params.message",
        "greet filter add $ev.offline == false",
    ]);
    for form in [
        "event im",
        "action im $ev.sender hello",
        "filter add $ev.text == hi",
        "filter remove 1",
        "filter clear",
        "pause key $ev.sender",
        "pause on sent:im",
    ] {
        let reason = rig.err(&format!("greet {form}"));
        assert!(reason.contains("`handler greet disable`"), "{form}: {reason}");
    }
    let shown = rig.ok("greet show");
    assert!(shown.contains("filter:\n  1. $ev.offline == false\n") && shown.contains("event: im:avatar\n"));
    assert_eq!(rig.ok("list"), "greet\tim:avatar\tenabled");
    // Its values can, and apply at once; and a parameter it does not
    // read can be made.
    rig.ok("greet param other type string");
    rig.ok("greet param message set Away");
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), [pair("greet", "Away")]);
    rig.set(&["greet pause period 1h", "greet rate period 2m", "greet rate limit 5"]);
}

#[test]
fn disable_keeps_everything_and_delete_nothing() {
    let mut rig = greeting_with(&[
        "greet param message type string",
        "greet param message set Hi",
        "greet filter add $ev.offline == false",
        "greet pause period 2h",
        "greet rate limit 7",
    ]);
    let before = rig.ok("greet show");
    assert_eq!(rig.ok("greet disable"), "handler greet: disabled");
    assert_eq!(rig.ok("greet disable"), "handler greet: already disabled; nothing changed");
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    rig.ok("greet enable");
    assert_eq!(rig.ok("greet show"), before);
    assert_eq!(rig.ok("greet delete"), "handler greet: deleted");
    assert!(rig.err("greet show").contains("`greet`"));
    assert_eq!(rig.ok("list"), "there are no handlers");
}

// ----------------------------------------------------------- firings

#[test]
fn a_refused_command_ends_the_action_unless_it_is_tried() {
    let mut rig = greeting_with(&[
        "greet action \"im $ev.sender hello\nim $ev.sender again\"",
        "greet pause period 10m",
    ]);
    rig.refused = vec!["hello"];
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), [pair("greet", "hello")]);
    let log = rig.log();
    assert_eq!(log[0], "handler greet: acting on im:avatar");
    assert_eq!(
        log[1],
        format!("handler greet: im Jane Doe <{}> hello refused: the stand-in refuses it", jane())
    );
    assert_eq!(log.len(), 2);
    // The action failed: no pause started.
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    // Under `try` the action goes on, and has succeeded at its end.
    rig.set(&[
        "greet disable",
        "greet action \"try im $ev.sender hello\nim $ev.sender again\"",
        "greet enable",
    ]);
    rig.log();
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), [pair("greet", "hello"), pair("greet", "again")]);
    assert_eq!(rig.log().len(), 2);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
}

#[test]
fn the_commands_of_an_action_run_one_at_a_time() {
    let mut rig = greeting_with(&["greet action \"im $ev.sender one\nim $ev.sender two\""]);
    rig.handlers.fire(&janes("hi"), &rig.sight, rig.now);
    let first = rig.handlers.next(&rig.sight, rig.now).unwrap();
    assert!(matches!(&first.request, Request::Im { text, .. } if text == "one"));
    // The second waits for the answer to the first.
    assert!(rig.handlers.next(&rig.sight, rig.now).is_none());
    assert!(rig.handlers.in_flight());
    first.reply.send(Response::Ok(None)).unwrap();
    let second = rig.handlers.next(&rig.sight, rig.now).unwrap();
    assert!(matches!(&second.request, Request::Im { text, .. } if text == "two"));
    // A command nobody answers counts as refused.
    drop(second.reply);
    assert!(rig.handlers.next(&rig.sight, rig.now).is_none());
    assert!(!rig.handlers.in_flight());
    assert!(rig.log().last().unwrap().ends_with("two refused: the command got no answer"));
}

#[test]
fn a_firing_looks_at_its_pause_when_its_turn_comes() {
    let mut rig = greeting_with(&["greet pause period 2h", "greet pause key $ev.sender"]);
    // Two messages before the action for the first has been answered.
    rig.handlers.fire(&janes("hi"), &rig.sight, rig.now);
    rig.handlers.fire(&janes("hello?"), &rig.sight, rig.now);
    rig.handlers.fire(&johns("hi"), &rig.sight, rig.now);
    let first = rig.handlers.next(&rig.sight, rig.now).unwrap();
    assert!(rig.handlers.next(&rig.sight, rig.now).is_none());
    first.reply.send(Response::Ok(None)).unwrap();
    // Jane's second firing finds the pause; John's turn comes after it.
    let third = rig.handlers.next(&rig.sight, rig.now).unwrap();
    assert!(matches!(&third.request, Request::Im { to, .. } if *to == john().to_string()));
    third.reply.send(Response::Ok(None)).unwrap();
    assert!(rig.handlers.next(&rig.sight, rig.now).is_none());
    assert_eq!(rig.log().len(), 2);
}

#[test]
fn handlers_act_in_the_order_they_were_made() {
    let mut rig = Rig::new();
    for name in ["second", "first", "third"] {
        rig.set(&[
            &format!("{name} event im:avatar"),
            &format!("{name} action im $ev.sender {name}"),
            &format!("{name} enable"),
        ]);
    }
    rig.fire(&janes("hi"));
    assert_eq!(
        rig.sent(),
        [pair("second", "second"), pair("first", "first"), pair("third", "third")]
    );
}

#[test]
fn an_absent_value_gives_the_firing_up() {
    let mut rig = greeting_with(&[
        "greet action im $ev.sender $ev.sender.display_name.quick()",
        "greet pause period 1h",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(
        rig.log(),
        [
            "handler greet: acting on im:avatar",
            "handler greet: gave up on im:avatar: `$ev.sender.display_name.quick()` is absent"
        ]
    );
    assert_eq!(rig.state("greet"), "enabled");
    // It counts as failed: no pause started.
    assert!(rig.ok("greet show").contains("running: 0\n"));
    // An absent avatar and an absent key do the same.
    let mut rig = greeting_with(&["greet event im", "greet action im $ev.sender.person hello"]);
    rig.fire(&objects(None, Uuid::nil(), false));
    assert_eq!(rig.count(), 0);
    assert!(rig.log()[1].contains("`$ev.sender.person` is absent"));
    let mut rig = greeting_with(&["greet event im", "greet action im jane.doe seen", "greet pause key $ev.sender.uuid"]);
    rig.fire(&objects(None, jane(), false));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.log(), ["handler greet: gave up on im:object: `$ev.sender.uuid` is absent"]);
    // The command goes on to the next event.
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
}

#[test]
fn the_log_has_a_line_for_an_action_and_none_for_what_is_turned_away() {
    let mut rig = greeting_with(&["greet filter add $ev.text == hi", "greet pause period 1h"]);
    rig.fire(&janes("hello"));
    assert_eq!(rig.log(), [] as [String; 0]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.log(), ["handler greet: acting on im:avatar"]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.log(), [] as [String; 0]);
}

#[test]
fn a_disabled_handler_ends_its_firing_after_the_command_in_flight() {
    let mut rig = greeting_with(&["greet action \"im $ev.sender one\nim $ev.sender two\""]);
    rig.handlers.fire(&janes("hi"), &rig.sight, rig.now);
    rig.handlers.fire(&johns("hi"), &rig.sight, rig.now);
    let first = rig.handlers.next(&rig.sight, rig.now).unwrap();
    rig.ok("greet disable");
    first.reply.send(Response::Ok(None)).unwrap();
    assert!(rig.handlers.next(&rig.sight, rig.now).is_none());
    assert!(!rig.handlers.in_flight());
    // Nothing of it is left when the handler is enabled again.
    rig.ok("greet enable");
    assert!(rig.handlers.next(&rig.sight, rig.now).is_none());
}

// ------------------------------------------------------- pause helper

#[test]
fn pause_on_makes_a_dependent_handler_that_starts_the_pause() {
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet action im $ev.sender hello",
        "greet pause period 2h",
        "greet pause key $ev.sender",
    ]);
    assert_eq!(
        rig.ok("greet pause on sent:im $ev.to"),
        "handler greet:pause: made, enabled, for sent:im: handler parent pause start $ev.to"
    );
    let shown = rig.ok("greet:pause show");
    assert!(shown.starts_with("handler greet:pause: enabled, and not acting while `greet` is disabled\nevent: sent:im\n"));
    assert!(shown.ends_with("action:\n  handler parent pause start $ev.to"), "{shown}");
    rig.ok("greet enable");
    assert_eq!(rig.ok("list"), "greet\tim:avatar\tenabled\ngreet:pause\tsent:im\tenabled");
    // The operator writes to Jane: her pause starts.
    rig.fire(&sent_to_jane("one moment", false, SentBy::Operator));
    rig.later(10 * MINUTE);
    rig.fire(&janes("ok"));
    assert_eq!(rig.count(), 0);
    rig.fire(&johns("hi"));
    assert_eq!(rig.count(), 1);
    // What it made is a handler like any other.
    rig.set(&[
        "greet:pause disable",
        "greet:pause filter add $ev.by == operator",
        "greet:pause enable",
    ]);
    rig.ok("greet pause reset");
    rig.fire(&sent_to_jane("Away", true, SentBy::Handler));
    rig.fire(&janes("ok"));
    assert_eq!(rig.count(), 1);
}

#[test]
fn pause_on_names_what_it_makes_and_checks_it() {
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet action im $ev.sender hello",
        "greet pause key $ev.sender",
    ]);
    assert!(rig.ok("greet pause on sent:im $ev.to").starts_with("handler greet:pause: made"));
    // `to` of the family `sent` is an avatar or a group: it is narrowed.
    let reason = rig.err("greet pause on sent $ev.to");
    assert!(reason.contains("`Avatar | Group`") && reason.contains("an `Avatar`"), "{reason}");
    assert!(rig
        .ok("greet pause on sent $ev.to.Avatar")
        .starts_with("handler greet:pause2: made"));
    assert!(rig.ok("greet pause on sent:im $ev.to").starts_with("handler greet:pause3: made"));
    // What does not fit the key makes nothing.
    assert!(rig.err("greet pause on sent:im").contains("1 value"));
    assert!(rig.err("greet pause on sent:im $ev.text").contains("`string`"));
    assert!(rig.err("greet pause on sent:chat $ev.to").contains("`sent:chat`"));
    assert!(rig.err("greet pause on sent:im $ev.sender").contains("`sender`"));
    assert!(rig.err("greet:pause pause on sent:im $ev.to").contains("depends on `greet`"));
    assert_eq!(rig.ok("list").lines().count(), 4);
    rig.ok("greet enable");
    assert!(rig.err("greet pause on sent:im $ev.to").contains("`handler greet disable`"));
    // A handler without a key takes none.
    rig.set(&["plain event im:avatar", "plain action im $ev.sender hello", "plain pause period 1h"]);
    rig.set(&["plain pause on sent:im", "plain enable"]);
    rig.fire(&sent_to_jane("x", false, SentBy::Operator));
    rig.fire(&johns("hi"));
    assert_eq!(rig.sent(), [pair("greet", "hello")]);
}

// ------------------------------------------------------------ showing

#[test]
fn show_gives_all_of_a_handler() {
    let mut rig = greeting_with(&[
        "greet param message type string",
        "greet param message set back in an hour",
        "greet action im $ev.sender $params.message",
        "greet filter add $ev.offline == false",
        "greet pause period 1h",
        "greet pause key $ev.sender",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(
        rig.ok("greet show"),
        "handler greet: enabled\n\
         event: im:avatar\n\
         parameters:\n  message (string) = back in an hour\n\
         filter:\n  1. $ev.offline == false\n\
         pause: 1h, key: $ev.sender, running: 1\n\
         rate limit: 50 in 1m\n\
         action:\n  im $ev.sender $params.message"
    );
    let mut rig = Rig::new();
    rig.ok("bare event sent");
    assert_eq!(
        rig.ok("bare show"),
        "handler bare: disabled\n\
         event: sent\n\
         parameters: none\n\
         filter: none\n\
         pause: 0, key: none, running: 0\n\
         rate limit: 50 in 1m\n\
         action: none"
    );
}

#[test]
fn list_and_show_change_nothing() {
    let mut rig = family();
    assert_eq!(rig.ok("list"), "greet\tim:avatar\tenabled\ngreet:seen\tsent:im\tenabled");
    let shown = rig.ok("greet show");
    assert_eq!(rig.ok("greet show"), shown);
    for request in [
        HandlerRequest::List,
        HandlerRequest::On {
            name: "greet".to_string(),
            form: HandlerForm::Show,
        },
    ] {
        assert!(!request.changes());
    }
    let disable = HandlerRequest::On {
        name: "greet".to_string(),
        form: HandlerForm::Disable,
    };
    assert!(disable.changes());
}

#[test]
fn the_state_of_a_handler_is_read_for_the_short_form() {
    let mut rig = greeting_with(&[
        "greet param message type string",
        "greet param message set Away",
        "greet pause period 2h",
        "greet pause key $ev.sender",
        "greet rate limit 1",
    ]);
    assert_eq!(rig.handlers.state("nobody", rig.now), None);
    assert_eq!(rig.handlers.param("greet", "text"), None);
    assert_eq!(rig.handlers.param("greet", "message").unwrap().unwrap().show(), "Away");
    rig.fire(&janes("hi"));
    rig.fire(&johns("hi"));
    let state = rig.handlers.state("greet", rig.now).unwrap();
    assert_eq!(
        state,
        State {
            enabled: false,
            limited: Some("1 in 1m".to_string()),
            pause: Duration::from_secs(2 * HOUR),
            paused: 1,
        }
    );
}

// ------------------------------------------------ as a handler of the bot

#[test]
fn the_handlers_want_what_one_that_acts_is_made_for() {
    use russel_core::handler::Handler as _;
    let mut rig = Rig::new();
    let wanted = |rig: &Rig| {
        let names = ["im:avatar", "im:object", "im:system", "sent:im", "state"];
        names.into_iter().filter(|name| rig.handlers.wants(name)).collect::<Vec<_>>()
    };
    assert_eq!(wanted(&rig), [] as [&str; 0]);
    // A handler that is disabled wants nothing.
    rig.set(&["greet event im:avatar", "greet action im $ev.sender hello"]);
    assert_eq!(wanted(&rig), [] as [&str; 0]);
    rig.ok("greet enable");
    assert_eq!(wanted(&rig), ["im:avatar"]);
    // A family stands for the events below it.
    rig.set(&["heard event im", "heard action handler heard pause reset", "heard enable"]);
    assert_eq!(wanted(&rig), ["im:avatar", "im:object", "im:system"]);
    // One that depends on a disabled handler does not act.
    rig.set(&[
        "greet disable",
        "greet pause key $ev.sender",
        "greet pause on sent:im $ev.to",
        "heard disable",
    ]);
    assert_eq!(wanted(&rig), [] as [&str; 0]);
    rig.ok("greet enable");
    assert_eq!(wanted(&rig), ["im:avatar", "sent:im"]);
    assert_eq!(rig.handlers.name(), "scripted");
}

#[test]
fn the_handlers_answer_the_handler_and_autoreply_commands_and_no_other() {
    use russel_core::commands::Origin;
    use russel_core::handler::Handler;
    let mut handlers = Handlers::default();
    let now = Instant::now();
    // The command as the bot offers it, not the `handler` command alone.
    let mut asked = |line: &str| {
        let request = Request::decode(line.as_bytes()).unwrap();
        let view = russel_core::handler::testing::Sight::default();
        Handler::command(&mut handlers, &request, Origin::Operator, &view, now)
    };
    assert_eq!(asked("handler\tlist"), Some(Ok("there are no handlers".to_string())));
    assert_eq!(
        asked("autoreply\tmessage\tAway"),
        Some(Ok("autoreply: on, message: Away".to_string()))
    );
    assert!(matches!(asked("handler\tother\tenable"), Some(Err(reason)) if reason.contains("`other`")));
    assert_eq!(asked("status"), None);
    assert_eq!(asked("im\tJane Doe\thello"), None);
}
