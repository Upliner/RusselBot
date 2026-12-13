//! What the bot offers a handler: a part of the program that is handed
//! the events it asks for and acts on them by giving the bot commands,
//! which the bot carries out as the handler's and answers, and by
//! raising events of its own. A handler may answer control commands of
//! its own too, and may ask the bot about the avatar whenever the bot
//! calls it. The bot keeps its handlers in a `Set`, in the order it was
//! made with, and neither knows more of the other than what is here.

use crate::commands::Origin;
use crate::control::{Request, Response};
use crate::events::{Avatar, AvatarState, Event, Group, Lookup, Object, ObjectName, Outcome, Reach};
use crate::payments::Interface;
use crate::rlv::Who;
use russel_protocol::surroundings::Location;
use std::sync::mpsc::Sender;
use std::time::Instant;
use uuid::Uuid;

/// How a command of a handler stands to the RLV restrictions.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Standing {
    /// Held to every restriction, as what the bot does by itself.
    #[default]
    Held,
    /// No restriction holds it.
    Exempt,
    /// Held to every restriction but those of this sender.
    ExemptFrom(Who),
    /// A command of what the operator began through `via`, a call of a
    /// sub or an if block: carried out as the operator's command is, its
    /// line in the log and the placement mode included; `exempt` where
    /// what began it was the command `rlv mode override` exempts, `page`
    /// where the page of the web interface sent it by itself.
    Operator { exempt: bool, page: bool, via: Interface },
}

/// A command the bot is to carry out as a handler's, and where its
/// answer goes.
pub struct Job {
    /// Whose command it is: for the scripted handlers, the handler whose
    /// action the command belongs to.
    pub handler: String,
    pub request: Request,
    pub reply: Sender<Response>,
    /// Which restrictions hold the command. Whatever this says, the
    /// command is the handler's: it never uses up `rlv mode override`.
    pub standing: Standing,
}

/// What a handler has the bot do next.
// One is made, handed over and taken apart: nothing is gained by boxing
// the larger variants to one size.
#[allow(clippy::large_enum_variant)]
pub enum Act {
    /// Carry out this command as the handler's.
    Command(Job),
    /// Hand this event to every handler that wants it.
    Raise(Event),
    /// Look for an object the simulator has not described.
    Look(Uuid),
    /// Look a value up: what has come of it, the handler learns by
    /// asking `View::looked_up` when the bot asks it for its next step.
    Lookup(Lookup),
}

/// A step a handler means to give as a command, for the bot to say what
/// RLV makes of it.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// `tp` to this place.
    Teleport(Location),
    /// `sit` on this object.
    Sit(Uuid),
    /// `sit ground`.
    SitGround,
    Stand,
}

impl Step {
    /// The word of the persist override setting this step goes by.
    pub fn sort(&self) -> &'static str {
        match self {
            Step::Teleport(_) => "tp",
            _ => "sit",
        }
    }
}

/// What RLV says of a step. The texts are what the operator log names: a
/// restriction and who holds it.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    /// Nothing holds it.
    Go,
    /// This restriction would hold it, and the persist override setting
    /// lets it through.
    LetThrough(String),
    /// This restriction holds it back. `look` when that is only because
    /// the bot does not know how far the object is.
    HeldBack { why: String, look: bool },
}

/// The bot as a handler sees it, whenever the bot calls the handler.
pub trait View {
    /// The avatar's state, while it is in a region and not on its way
    /// out of it: none without a session, before the avatar has entered
    /// a region, and during a teleport or a logout.
    fn state(&self) -> Option<&AvatarState>;
    /// What RLV says of a step of the handler's own, given as a command
    /// with this standing.
    fn step(&self, step: &Step, standing: Standing) -> Verdict;
    /// The current region's name, if `object` has been learned in it.
    fn region_of(&self, object: Uuid) -> Option<String>;
    /// Whether a forced RLV movement is to be followed.
    fn follows(&self) -> bool;
    /// Whether `avatar` is a friend of the bot's avatar. `None` while the
    /// bot does not know: there is no session.
    fn friend(&self, avatar: Uuid) -> Option<bool>;
    /// Whether `group` is one the bot's avatar is in. `None` while the
    /// bot does not know: there is no session, or the grid has not
    /// listed the groups since the login.
    fn member(&self, group: Uuid) -> Option<bool>;
    /// Whether `avatar` is in the region with the bot's avatar. `None`
    /// while the bot does not know: there is no session, the avatar is
    /// not in a region or on its way out of it, the simulator has not
    /// listed the region's avatars since the avatar entered it, or RLV
    /// hides the list.
    fn nearby(&self, avatar: Uuid) -> Option<bool>;
    /// How many friends the bot's avatar has. `None` exactly where
    /// `friend` is.
    fn friend_count(&self) -> Option<usize>;
    /// How many groups the bot's avatar is in. `None` exactly where
    /// `member` is.
    fn group_count(&self) -> Option<usize>;
    /// How many other avatars are in the region with the bot's avatar.
    /// `None` exactly where `nearby` is.
    fn nearby_count(&self) -> Option<usize>;
    /// The bot's avatar's friends, in the order of their UUIDs, each with
    /// the names the bot has for it. `None` exactly where `friend_count`
    /// is.
    fn friends(&self) -> Option<Vec<Avatar>>;
    /// The groups the bot's avatar is in, in the order of their UUIDs,
    /// each with its name. `None` exactly where `group_count` is.
    fn groups(&self) -> Option<Vec<Group>>;
    /// The other avatars in the region with the bot's avatar, in the
    /// order of their UUIDs, each with the names the bot has for it.
    /// `None` exactly where `nearby_count` is.
    fn nearby_avatars(&self) -> Option<Vec<Avatar>>;
    /// The objects around the bot's avatar within `reach`
    /// (`$nearby.objects`), nearest first and in the order of their UUIDs
    /// where two are equally far, each with its name, its owner and what
    /// the simulator has described of it. `None` while the bot does not
    /// know them: there is no session, the avatar is not in a region or
    /// on its way out of it, the list has not been looked up
    /// (`Lookup::Objects`) since the avatar entered the region, or the
    /// reach is no distance.
    fn nearby_objects(&self, reach: Reach) -> Option<Vec<Object>>;
    /// How many objects `nearby_objects` gives. `None` exactly where it
    /// gives none.
    fn nearby_object_count(&self, reach: Reach) -> Option<usize>;
    /// Whether the object of this UUID is among those `nearby_objects`
    /// gives. `None` exactly where it gives none.
    fn near_object(&self, object: Uuid, reach: Reach) -> Option<bool>;
    /// The object of `$nearby.objects` within `reach` whose whole name is
    /// `name`, whatever the case (`Lookup::ObjectNamed`), as far as the
    /// bot has it: described, within the reach and no further than the
    /// avatar sees, and with its name. Of several the nearest, then the
    /// one of the lowest UUID. It is given as an element of
    /// `nearby_objects` is, whether or not the list was looked up.
    fn object_named(&self, name: ObjectName, reach: Reach) -> Option<Object>;
    /// The object of `id` that the simulator has described within `reach`
    /// (`Lookup::ObjectOf`), whatever it is: a child prim and what another
    /// avatar wears too. As far as the bot has it, likewise: no further
    /// than the avatar sees, and with its properties.
    fn object_of(&self, id: Uuid, reach: Reach) -> Option<Object>;
    /// Whether the request of this number still waits.
    fn waits(&self, request: u64) -> bool;
    /// Whether the dialog of this number still waits.
    fn dialog_waits(&self, dialog: u64) -> bool;
    /// The bot's own avatar: its UUID as the login gave it, the name the
    /// bot logs in with, and its display name when the bot knows it.
    /// `None` until a login has succeeded; a session that ends leaves it
    /// known.
    fn me(&self) -> Option<Avatar>;
    /// What has come of a lookup the handler had the bot make
    /// (`Act::Lookup`): what it found, or why it failed. `None` while the
    /// bot is still asking.
    fn looked_up(&self, lookup: &Lookup) -> Option<Outcome>;
    /// The avatar whose full name is `name`, in lower case as
    /// `names::full_name` gives it, as far as the bot has it without
    /// asking the grid: one a command resolved the name to, or one whose
    /// names the grid gave lately.
    fn avatar_named(&self, name: &str) -> Option<Avatar>;
    /// The avatar of `id` with its names, as far as the bot has them
    /// without asking the grid.
    fn avatar_of(&self, id: Uuid) -> Option<Avatar>;
    /// The group whose name is `name`, without the blanks around it and
    /// in lower case as `events::GroupName` holds it, as far as the bot
    /// has it without asking the grid: one of the avatar's groups, or one
    /// the grid named so in this session. None where two have the name.
    fn group_named(&self, name: &str) -> Option<Group>;
    /// The group of `id` with its name, as far as the bot has it without
    /// asking the grid.
    fn group_of(&self, id: Uuid) -> Option<Group>;
    /// Whether a teleport is under way: one that a command, whoever gave
    /// it, an accepted offer or RLV began, until it has arrived or failed.
    /// The bot ends every one within 60 seconds, or with the session.
    fn teleporting(&self) -> bool;
    /// The `attachments_restored` event of this login, once it fired;
    /// none before, and none without a session.
    fn attachments_restored(&self) -> Option<&crate::events::AttachmentsRestored>;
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
    fn fire(&mut self, event: &Event, view: &dyn View, now: Instant);

    /// What the bot is to do next for this handler: carry out a command,
    /// whose answer comes over the channel of the `Job`, hand on an
    /// event, or look for an object. `None` when nothing more can start
    /// before an answer, an event or the handler's deadline comes: the
    /// bot asks again until it is told so.
    fn next(&mut self, view: &dyn View, now: Instant) -> Option<Act>;

    /// A control command of the handler's own: its answer, or `None` for
    /// any other command. `origin` is `Origin::Page` for a command a
    /// module sent by itself, `Origin::Exempt` for the one command of
    /// the operator's that `rlv mode override` exempts, and
    /// `Origin::Operator` for the operator's otherwise.
    fn command(&mut self, request: &Request, origin: Origin, view: &dyn View, now: Instant) -> Option<Result<String, String>>;

    /// A control command the handler carries out over time and answers on
    /// `reply` when it is done: the operator's call of a sub, or an if
    /// block. `standing` is what its commands are carried out as. The
    /// reply comes back where the handler does not take the command.
    fn command_later(
        &mut self,
        request: &Request,
        standing: Standing,
        reply: Sender<Response>,
        view: &dyn View,
        now: Instant,
    ) -> Option<Sender<Response>> {
        let _ = (request, standing, view, now);
        Some(reply)
    }

    /// The commands handed to the handler from now on, up to the next
    /// call, are those of the startup script (`true`) or not (`false`).
    fn in_script(&mut self, on: bool) {
        let _ = on;
    }

    /// The startup script has ended: what it kept for its later lines may
    /// go.
    fn script_ended(&mut self) {}

    /// When the handler is to be asked for its next step again although
    /// no event came.
    fn deadline(&self) -> Option<Instant> {
        None
    }

    /// Lines for the operator log since this was last asked.
    fn take_log(&mut self) -> Vec<String>;

    /// Whether what the handler keeps for the operator (variables, subs,
    /// handlers) changed since this was last asked.
    fn take_changed(&mut self) -> bool {
        false
    }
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
    pub fn fire(&mut self, event: &Event, view: &dyn View, now: Instant) {
        let name = event.name();
        for handler in &mut self.handlers {
            if handler.wants(name) {
                handler.fire(event, view, now);
            }
        }
    }

    /// What to do next: what the first handler that has something asks
    /// for. Every handler before it has been asked.
    pub fn next(&mut self, view: &dyn View, now: Instant) -> Option<Act> {
        self.handlers.iter_mut().find_map(|handler| handler.next(view, now))
    }

    /// Offers a control command to the handlers in their order: the
    /// answer of the first that takes it, or `None` when none does.
    pub fn command(&mut self, request: &Request, origin: Origin, view: &dyn View, now: Instant) -> Option<Result<String, String>> {
        self.handlers
            .iter_mut()
            .find_map(|handler| handler.command(request, origin, view, now))
    }

    /// Tells every handler whether the commands handed to it from now on
    /// are the startup script's.
    pub fn in_script(&mut self, on: bool) {
        for handler in &mut self.handlers {
            handler.in_script(on);
        }
    }

    /// Tells every handler that the startup script has ended.
    pub fn script_ended(&mut self) {
        for handler in &mut self.handlers {
            handler.script_ended();
        }
    }

    /// Offers a command answered later to the handlers in their order;
    /// the reply comes back where none takes it.
    pub fn command_later(
        &mut self,
        request: &Request,
        standing: Standing,
        reply: Sender<Response>,
        view: &dyn View,
        now: Instant,
    ) -> Option<Sender<Response>> {
        let mut reply = reply;
        for handler in &mut self.handlers {
            reply = handler.command_later(request, standing, reply, view, now)?;
        }
        Some(reply)
    }

    /// The earliest moment a handler is to be asked again at, if any
    /// named one.
    pub fn deadline(&self) -> Option<Instant> {
        self.handlers.iter().filter_map(|handler| handler.deadline()).min()
    }

    /// Whether what any handler keeps for the operator changed since this
    /// was last asked; every handler is asked.
    pub fn take_changed(&mut self) -> bool {
        let mut changed = false;
        for handler in &mut self.handlers {
            changed |= handler.take_changed();
        }
        changed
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

    /// What the handler is still to give out.
    // A few of these are made in a test: nothing is gained by boxing the
    // event to the size of the others.
    #[allow(clippy::large_enum_variant)]
    enum Give {
        Command(Request, Standing),
        Raise(Event),
        Look(Uuid),
        Lookup(Lookup),
    }

    /// What the bot told the handler when it last called it.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct Seen {
        pub state: Option<AvatarState>,
        pub follows: bool,
        /// What the bot said of the steps the test has the handler ask
        /// about, in their order.
        pub verdicts: Vec<Verdict>,
        /// The region of each object the test has it ask about.
        pub regions: Vec<Option<String>>,
        /// Whether each avatar the test has it ask about is a friend,
        /// each group one of the avatar's, and each request waits.
        pub friends: Vec<Option<bool>>,
        pub members: Vec<Option<bool>>,
        /// Whether each avatar the test has it ask about is in the
        /// region.
        pub nearby: Vec<Option<bool>>,
        /// How many friends, groups and other avatars in the region the
        /// bot said there are.
        pub friend_count: Option<usize>,
        pub group_count: Option<usize>,
        pub nearby_count: Option<usize>,
        /// The friends, the groups and the other avatars in the region
        /// themselves, as the bot gave them.
        pub friend_list: Option<Vec<Avatar>>,
        pub group_list: Option<Vec<Group>>,
        pub nearby_list: Option<Vec<Avatar>>,
        pub waits: Vec<bool>,
        /// Whether each dialog the test has it ask about waits.
        pub dialogs: Vec<bool>,
        /// The bot's own avatar, as the bot gave it.
        pub me: Option<Avatar>,
        /// What has come of each lookup the test has it ask about.
        pub looked_up: Vec<Option<Outcome>>,
        /// The avatar of each name, and of each UUID, the test has it ask
        /// about, as far as the bot has it without asking.
        pub named: Vec<Option<Avatar>>,
        pub avatars_of: Vec<Option<Avatar>>,
        /// The group of each name, and of each UUID, the test has it ask
        /// about, as far as the bot has it without asking.
        pub groups_named: Vec<Option<Group>>,
        pub groups_of: Vec<Option<Group>>,
        /// The objects nearby within each reach the test has it ask
        /// about, and whether each object it asks about is among them
        /// within the first reach.
        pub objects: Vec<Option<Vec<Object>>>,
        pub near_objects: Vec<Option<bool>>,
        /// The object of each name and of each UUID the test has it ask
        /// about, each within its reach, as far as the bot has it.
        pub objects_named: Vec<Option<Object>>,
        pub objects_of: Vec<Option<Object>>,
    }

    #[derive(Default)]
    struct Tape {
        /// The full names of the events the handler wants.
        wants: Vec<String>,
        events: Vec<Event>,
        /// What it is still to give out, in order.
        giving: VecDeque<Give>,
        /// Where the answers of the commands given out come.
        flying: Vec<Receiver<Response>>,
        /// The commands the handler answers, by their names, with the
        /// answer each gets.
        owned: Vec<(String, Result<String, String>)>,
        /// The commands it answered, and the origin it was told.
        asked: Vec<(Request, Origin)>,
        log: Vec<String>,
        /// When it says it is to be asked again.
        deadline: Option<Instant>,
        /// The steps and the objects it asks the bot about whenever it is
        /// called.
        steps: Vec<(Step, Standing)>,
        objects: Vec<Uuid>,
        /// The avatars, the groups and the requests it asks about.
        avatars: Vec<Uuid>,
        groups: Vec<Uuid>,
        requests: Vec<u64>,
        /// The avatars it asks the bot whether they are in the region.
        nearby: Vec<Uuid>,
        /// The dialogs it asks about.
        dialogs: Vec<u64>,
        /// The lookups it asks about.
        lookups: Vec<Lookup>,
        /// The names and the UUIDs it asks the bot for the avatars of.
        names: Vec<String>,
        ids: Vec<Uuid>,
        /// The names and the UUIDs it asks the bot for the groups of.
        group_names: Vec<String>,
        group_ids: Vec<Uuid>,
        /// The reaches of the objects nearby it asks the bot for, and the
        /// objects it asks whether they are among the first.
        reaches: Vec<Reach>,
        near_objects: Vec<Uuid>,
        /// The objects it asks the bot for by a name and by a UUID.
        object_names: Vec<(ObjectName, Reach)>,
        object_ids: Vec<(Uuid, Reach)>,
        seen: Option<Seen>,
        /// How often it was asked for its next step.
        nexts: usize,
    }

    impl Tape {
        fn look(&mut self, view: &dyn View) {
            let friends: Vec<_> = self.avatars.iter().map(|avatar| view.friend(*avatar)).collect();
            let members: Vec<_> = self.groups.iter().map(|group| view.member(*group)).collect();
            let nearby: Vec<_> = self.nearby.iter().map(|avatar| view.nearby(*avatar)).collect();
            let (friend_count, group_count, nearby_count) = (view.friend_count(), view.group_count(), view.nearby_count());
            // A count is not known exactly where a question about one
            // avatar or group of its list is not, whatever the state.
            for (count, answers, what) in [
                (friend_count, &friends, "friends"),
                (group_count, &members, "groups"),
                (nearby_count, &nearby, "avatars nearby"),
            ] {
                assert!(
                    answers.iter().all(|answer| answer.is_none() == count.is_none()),
                    "the count of the {what} is {count:?} and the answers {answers:?}"
                );
            }
            let (friend_list, group_list, nearby_list) = (view.friends(), view.groups(), view.nearby_avatars());
            // So is a list itself, and it holds as many as its count.
            assert_eq!(friend_list.as_ref().map(Vec::len), friend_count, "the friends");
            assert_eq!(group_list.as_ref().map(Vec::len), group_count, "the groups");
            assert_eq!(nearby_list.as_ref().map(Vec::len), nearby_count, "the avatars nearby");
            // The objects nearby likewise, within each reach.
            let objects: Vec<Option<Vec<Object>>> = self.reaches.iter().map(|reach| view.nearby_objects(*reach)).collect();
            for (reach, listed) in self.reaches.iter().zip(&objects) {
                let count = view.nearby_object_count(*reach);
                assert_eq!(listed.as_ref().map(Vec::len), count, "the objects nearby within {reach:?}");
            }
            let first = self.reaches.first().copied().unwrap_or(Reach::REGION);
            let near_objects: Vec<Option<bool>> = self.near_objects.iter().map(|object| view.near_object(*object, first)).collect();
            let known = view.nearby_object_count(first).is_some();
            assert!(near_objects.iter().all(|near| near.is_some() == known), "{near_objects:?}");
            self.seen = Some(Seen {
                state: view.state().cloned(),
                follows: view.follows(),
                verdicts: self.steps.iter().map(|(step, standing)| view.step(step, *standing)).collect(),
                regions: self.objects.iter().map(|object| view.region_of(*object)).collect(),
                friends,
                members,
                nearby,
                friend_count,
                group_count,
                nearby_count,
                friend_list,
                group_list,
                nearby_list,
                waits: self.requests.iter().map(|request| view.waits(*request)).collect(),
                dialogs: self.dialogs.iter().map(|dialog| view.dialog_waits(*dialog)).collect(),
                me: view.me(),
                looked_up: self.lookups.iter().map(|lookup| view.looked_up(lookup)).collect(),
                named: self.names.iter().map(|name| view.avatar_named(name)).collect(),
                avatars_of: self.ids.iter().map(|id| view.avatar_of(*id)).collect(),
                groups_named: self.group_names.iter().map(|name| view.group_named(name)).collect(),
                groups_of: self.group_ids.iter().map(|id| view.group_of(*id)).collect(),
                objects,
                near_objects,
                objects_named: self
                    .object_names
                    .iter()
                    .map(|(name, reach)| view.object_named(*name, *reach))
                    .collect(),
                objects_of: self.object_ids.iter().map(|(id, reach)| view.object_of(*id, *reach)).collect(),
            });
        }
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
            self.give_as(line, Standing::Held);
        }

        /// The same, as a command with this standing.
        pub fn give_as(&self, line: &str, standing: Standing) {
            let request = Request::decode(line.as_bytes()).unwrap_or_else(|reason| panic!("{line}: {reason}"));
            self.0.borrow_mut().giving.push_back(Give::Command(request, standing));
        }

        /// The handler raises this event when the bot asks it, after what
        /// it was told to give before.
        pub fn raise(&self, event: Event) {
            self.0.borrow_mut().giving.push_back(Give::Raise(event));
        }

        /// The handler has the bot look for this object, likewise.
        pub fn look_for(&self, object: Uuid) {
            self.0.borrow_mut().giving.push_back(Give::Look(object));
        }

        /// The handler has the bot look this value up, likewise.
        pub fn look_up(&self, lookup: Lookup) {
            self.0.borrow_mut().giving.push_back(Give::Lookup(lookup));
        }

        /// Whenever the bot calls the handler from now on, it asks what
        /// has come of these lookups.
        pub fn ask_lookups(&self, lookups: &[Lookup]) {
            self.0.borrow_mut().lookups = lookups.to_vec();
        }

        /// Whenever the bot calls the handler from now on, it asks for
        /// the avatars of these names, full names in lower case, and of
        /// these UUIDs, as far as the bot has them without asking.
        pub fn ask_avatars(&self, names: &[&str], ids: &[Uuid]) {
            let mut tape = self.0.borrow_mut();
            tape.names = names.iter().map(|name| name.to_string()).collect();
            tape.ids = ids.to_vec();
        }

        /// Whenever the bot calls the handler from now on, it asks for
        /// the groups of these names, in lower case, and of these UUIDs,
        /// as far as the bot has them without asking.
        pub fn ask_groups(&self, names: &[&str], ids: &[Uuid]) {
            let mut tape = self.0.borrow_mut();
            tape.group_names = names.iter().map(|name| name.to_string()).collect();
            tape.group_ids = ids.to_vec();
        }

        /// The handler says it is to be asked again at this moment.
        pub fn ask_again(&self, at: Option<Instant>) {
            self.0.borrow_mut().deadline = at;
        }

        /// Whenever the bot calls the handler from now on, it asks the
        /// bot about these steps and these objects.
        pub fn watch(&self, steps: &[(Step, Standing)], objects: &[Uuid]) {
            let mut tape = self.0.borrow_mut();
            tape.steps = steps.to_vec();
            tape.objects = objects.to_vec();
        }

        /// Whenever the bot calls the handler from now on, it asks
        /// whether these avatars are friends, whether these groups are
        /// the avatar's, and whether these requests wait.
        pub fn ask(&self, avatars: &[Uuid], groups: &[Uuid], requests: &[u64]) {
            let mut tape = self.0.borrow_mut();
            tape.avatars = avatars.to_vec();
            tape.groups = groups.to_vec();
            tape.requests = requests.to_vec();
        }

        /// Whenever the bot calls the handler from now on, it asks
        /// whether these avatars are in the region.
        pub fn ask_nearby(&self, avatars: &[Uuid]) {
            self.0.borrow_mut().nearby = avatars.to_vec();
        }

        /// Whenever the bot calls the handler from now on, it asks for
        /// the objects nearby within these reaches, and whether these
        /// objects are among them within the first.
        pub fn ask_objects(&self, reaches: &[Reach], objects: &[Uuid]) {
            let mut tape = self.0.borrow_mut();
            tape.reaches = reaches.to_vec();
            tape.near_objects = objects.to_vec();
        }

        /// Whenever the bot calls the handler from now on, it asks for
        /// the objects of these names and of these UUIDs, each within its
        /// reach, as far as the bot has them.
        pub fn ask_objects_found(&self, names: &[(&str, Reach)], ids: &[(Uuid, Reach)]) {
            let mut tape = self.0.borrow_mut();
            tape.object_names = names.iter().map(|(name, reach)| (ObjectName::of(name), *reach)).collect();
            tape.object_ids = ids.to_vec();
        }

        /// Whenever the bot calls the handler from now on, it asks
        /// whether these dialogs wait.
        pub fn ask_dialogs(&self, dialogs: &[u64]) {
            self.0.borrow_mut().dialogs = dialogs.to_vec();
        }

        /// What the bot told the handler the last time it called it.
        pub fn seen(&self) -> Seen {
            self.0.borrow().seen.clone().expect("the bot has called the handler")
        }

        /// How often the bot asked the handler for its next step since
        /// this was last asked.
        pub fn nexts(&self) -> usize {
            std::mem::take(&mut self.0.borrow_mut().nexts)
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

        fn fire(&mut self, event: &Event, view: &dyn View, _now: Instant) {
            self.journal.0.borrow_mut().push(format!("{}: {}", self.name, event.name()));
            let mut tape = self.recording.0.borrow_mut();
            tape.look(view);
            tape.events.push(event.clone());
        }

        fn next(&mut self, view: &dyn View, _now: Instant) -> Option<Act> {
            let mut tape = self.recording.0.borrow_mut();
            tape.look(view);
            tape.nexts += 1;
            Some(match tape.giving.pop_front()? {
                Give::Command(request, standing) => {
                    let (reply, answer) = mpsc::channel();
                    tape.flying.push(answer);
                    Act::Command(Job {
                        handler: self.name.to_string(),
                        request,
                        reply,
                        standing,
                    })
                }
                Give::Raise(event) => Act::Raise(event),
                Give::Look(object) => Act::Look(object),
                Give::Lookup(lookup) => Act::Lookup(lookup),
            })
        }

        fn command(&mut self, request: &Request, origin: Origin, view: &dyn View, _now: Instant) -> Option<Result<String, String>> {
            let mut tape = self.recording.0.borrow_mut();
            let answer = tape.owned.iter().find(|(command, _)| command == request.name())?.1.clone();
            tape.look(view);
            tape.asked.push((request.clone(), origin));
            Some(answer)
        }

        fn deadline(&self) -> Option<Instant> {
            self.recording.0.borrow().deadline
        }

        fn take_log(&mut self) -> Vec<String> {
            std::mem::take(&mut self.recording.0.borrow_mut().log)
        }
    }

    /// A view for tests of a handler without a bot: it says what the
    /// test set it to.
    #[derive(Debug, Clone, Default)]
    pub struct Sight {
        pub state: Option<AvatarState>,
        pub follows: bool,
        /// What is said of a teleport, of a sit on an object, of a sit on
        /// the ground and of a stand; `Go` where nothing is set.
        pub teleport: Option<Verdict>,
        pub sit: Option<Verdict>,
        pub sit_ground: Option<Verdict>,
        pub stand: Option<Verdict>,
        /// The objects learned in the current region.
        pub learned: Vec<Uuid>,
        /// The avatar's friends and its groups; `None` for a list the
        /// bot does not know.
        pub friends: Option<Vec<Uuid>>,
        pub groups: Option<Vec<Uuid>>,
        /// The avatars in the region; `None` where the bot does not know
        /// them.
        pub nearby: Option<Vec<Uuid>>,
        /// The objects nearby, each with what is described of it; `None`
        /// where the bot does not know them. Without a distance the list
        /// is as far as `objects_reach`, 32 metres where it is 0.
        pub objects: Option<Vec<Object>>,
        pub objects_reach: f32,
        /// What else the simulator has described with its properties, as
        /// a lookup by a UUID finds it: child prims and what other avatars
        /// wear.
        pub prims: Vec<Object>,
        /// The names the bot has for avatars, which the friends and the
        /// avatars nearby are given with; one that is not here has none.
        pub names: Vec<(Uuid, russel_protocol::names::Names)>,
        /// The names of the groups; one that is not here has none.
        pub group_names: Vec<(Uuid, String)>,
        /// The numbers of the requests that wait.
        pub waiting: Vec<u64>,
        /// The numbers of the dialogs that wait.
        pub dialogs: Vec<u64>,
        /// The bot's own avatar; `None` before the first login.
        pub me: Option<Avatar>,
        /// The steps the handler asked about, with their standing.
        pub asked: RefCell<Vec<(Step, Standing)>>,
        /// What has come of the lookups the test answered; one it has not
        /// answered is still being asked.
        pub looked_up: Vec<(Lookup, Outcome)>,
        /// The avatars whose names a command resolved, which the bot has
        /// by name beside those of `names`.
        pub resolved: Vec<Avatar>,
        /// A teleport is under way.
        pub teleporting: bool,
        /// The `attachments_restored` event of this login.
        pub restored: Option<crate::events::AttachmentsRestored>,
    }

    impl Sight {
        /// Those of `objects` within `reach`, nearest first and in the
        /// order of their UUIDs where two are equally far: without a
        /// distance as far as `objects_reach`, 32 metres where it is 0.
        fn within(&self, objects: &[Object], reach: Reach) -> Option<Vec<Object>> {
            let metres = match reach.within() {
                crate::events::Within::Region if self.objects_reach > 0.0 => self.objects_reach,
                crate::events::Within::Region => 32.0,
                crate::events::Within::Metres(metres) => f32::from(metres),
                crate::events::Within::Nowhere => return None,
            };
            let within = |object: &&Object| object.described.is_some_and(|described| described.distance <= metres);
            let mut objects: Vec<Object> = objects.iter().filter(within).cloned().collect();
            let distance = |object: &Object| object.described.map_or(f32::MAX, |described| described.distance);
            objects.sort_by(|a, b| distance(a).total_cmp(&distance(b)).then(a.uuid.cmp(&b.uuid)));
            Some(objects)
        }

        /// These avatars with the names the test gave, in the order of
        /// their UUIDs.
        fn avatars(&self, ids: &[Uuid]) -> Vec<Avatar> {
            let mut avatars: Vec<Avatar> = ids
                .iter()
                .map(|id| {
                    let names = self.names.iter().find(|(named, _)| named == id).map(|(_, names)| names);
                    Avatar::new(*id, "", names)
                })
                .collect();
            avatars.sort_by_key(|avatar| avatar.uuid);
            avatars
        }
    }

    impl View for Sight {
        fn state(&self) -> Option<&AvatarState> {
            self.state.as_ref()
        }

        fn step(&self, step: &Step, standing: Standing) -> Verdict {
            self.asked.borrow_mut().push((step.clone(), standing));
            // No restriction holds a step that is given as exempt.
            if standing == Standing::Exempt {
                return Verdict::Go;
            }
            let said = match step {
                Step::Teleport(_) => &self.teleport,
                Step::Sit(_) => &self.sit,
                Step::SitGround => &self.sit_ground,
                Step::Stand => &self.stand,
            };
            said.clone().unwrap_or(Verdict::Go)
        }

        fn region_of(&self, object: Uuid) -> Option<String> {
            let state = self.state.as_ref()?;
            self.learned.contains(&object).then(|| state.region.clone())
        }

        fn follows(&self) -> bool {
            self.follows
        }

        fn friend(&self, avatar: Uuid) -> Option<bool> {
            self.friends.as_ref().map(|friends| friends.contains(&avatar))
        }

        fn member(&self, group: Uuid) -> Option<bool> {
            self.groups.as_ref().map(|groups| groups.contains(&group))
        }

        fn nearby(&self, avatar: Uuid) -> Option<bool> {
            self.nearby.as_ref().map(|nearby| nearby.contains(&avatar))
        }

        fn friend_count(&self) -> Option<usize> {
            self.friends.as_ref().map(Vec::len)
        }

        fn group_count(&self) -> Option<usize> {
            self.groups.as_ref().map(Vec::len)
        }

        fn nearby_count(&self) -> Option<usize> {
            self.nearby.as_ref().map(Vec::len)
        }

        fn friends(&self) -> Option<Vec<Avatar>> {
            self.friends.as_ref().map(|friends| self.avatars(friends))
        }

        fn groups(&self) -> Option<Vec<Group>> {
            let groups = self.groups.as_ref()?;
            let named = |group: &Uuid| {
                let name = self.group_names.iter().find(|(id, _)| id == group);
                Group::new(*group, name.map_or("", |(_, name)| name.as_str()))
            };
            let mut groups: Vec<Group> = groups.iter().map(named).collect();
            groups.sort_by_key(|group| group.uuid);
            Some(groups)
        }

        fn nearby_avatars(&self) -> Option<Vec<Avatar>> {
            self.nearby.as_ref().map(|nearby| self.avatars(nearby))
        }

        fn nearby_objects(&self, reach: Reach) -> Option<Vec<Object>> {
            self.within(self.objects.as_ref()?, reach)
        }

        fn object_named(&self, name: ObjectName, reach: Reach) -> Option<Object> {
            let objects = self.within(self.objects.as_deref().unwrap_or_default(), reach)?;
            objects.into_iter().find(|object| name.is(&object.name))
        }

        fn object_of(&self, id: Uuid, reach: Reach) -> Option<Object> {
            let mut described = self.objects.clone().unwrap_or_default();
            described.extend(self.prims.iter().cloned());
            let objects = self.within(&described, reach)?;
            objects
                .into_iter()
                .find(|object| object.uuid == Some(id) && !object.name.is_empty())
        }

        fn nearby_object_count(&self, reach: Reach) -> Option<usize> {
            self.nearby_objects(reach).map(|objects| objects.len())
        }

        fn near_object(&self, object: Uuid, reach: Reach) -> Option<bool> {
            self.nearby_objects(reach)
                .map(|objects| objects.iter().any(|near| near.uuid == Some(object)))
        }

        fn waits(&self, request: u64) -> bool {
            self.waiting.contains(&request)
        }

        fn dialog_waits(&self, dialog: u64) -> bool {
            self.dialogs.contains(&dialog)
        }

        fn me(&self) -> Option<Avatar> {
            self.me.clone()
        }

        fn looked_up(&self, lookup: &Lookup) -> Option<Outcome> {
            let found = self.looked_up.iter().find(|(asked, _)| asked == lookup);
            found.map(|(_, outcome)| outcome.clone())
        }

        fn avatar_named(&self, name: &str) -> Option<Avatar> {
            let is = |legacy: &str| russel_protocol::names::full_name(legacy).as_deref() == Some(name);
            if let Some(avatar) = self.resolved.iter().find(|avatar| avatar.name.as_deref().is_some_and(is)) {
                return Some(avatar.clone());
            }
            let (id, names) = self.names.iter().find(|(_, names)| is(&names.legacy))?;
            Some(Avatar::new(*id, "", Some(names)))
        }

        fn avatar_of(&self, id: Uuid) -> Option<Avatar> {
            let named = self.names.iter().find(|(named, names)| *named == id && !names.legacy.is_empty());
            match named {
                Some((_, names)) => Some(Avatar::new(id, "", Some(names))),
                None => self.resolved.iter().find(|avatar| avatar.uuid == id).cloned(),
            }
        }

        fn group_named(&self, name: &str) -> Option<Group> {
            let name = crate::events::GroupName::of(name);
            let named: Vec<&(Uuid, String)> = self.group_names.iter().filter(|(_, named)| name.is(named)).collect();
            match named[..] {
                [(id, named)] => Some(Group::new(*id, named)),
                _ => None,
            }
        }

        fn group_of(&self, id: Uuid) -> Option<Group> {
            let (_, name) = self.group_names.iter().find(|(named, _)| *named == id)?;
            Some(Group::new(id, name))
        }

        fn teleporting(&self) -> bool {
            self.teleporting
        }

        fn attachments_restored(&self) -> Option<&crate::events::AttachmentsRestored> {
            self.restored.as_ref()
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

    /// A view that says nothing: these tests are about the set.
    fn blind() -> Sight {
        Sight::default()
    }

    fn job(act: Option<Act>) -> Job {
        match act {
            Some(Act::Command(job)) => job,
            Some(Act::Raise(event)) => panic!("raised {event:?}"),
            Some(Act::Look(object)) => panic!("a look for {object}"),
            Some(Act::Lookup(lookup)) => panic!("a lookup of {lookup:?}"),
            None => panic!("nothing to do"),
        }
    }

    #[test]
    fn an_event_goes_to_every_handler_that_wants_it_in_their_order() {
        let journal = Journal::default();
        let (first, first_got) = journal.handler("first", &["im:avatar"]);
        let (second, second_got) = journal.handler("second", &["im:avatar", "sent:im"]);
        let mut set = Set::new(vec![first, second]);
        set.fire(&janes("hi"), &blind(), Instant::now());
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
        set.fire(&sent_to_jane("one moment", false, SentBy::Operator), &blind(), Instant::now());
        assert_eq!(journal.take(), ["second: sent:im"]);
        assert_eq!(first_got.events(), []);
        // What a handler wants may change while the bot runs.
        first_got.want(&["sent:im"]);
        set.fire(&sent_to_jane("again", false, SentBy::Operator), &blind(), Instant::now());
        assert_eq!(journal.take(), ["first: sent:im", "second: sent:im"]);
        // A name is the full one: a family is not asked for.
        first_got.want(&["im"]);
        set.fire(&janes("hi"), &blind(), Instant::now());
        assert_eq!(journal.take(), [] as [String; 0]);
    }

    #[test]
    fn the_next_command_is_that_of_the_first_handler_that_has_one() {
        let (first, first_got) = recording("first", &[]);
        let (second, second_got) = recording("second", &[]);
        let mut set = Set::new(vec![first, second]);
        let now = Instant::now();
        assert!(set.next(&blind(), now).is_none());
        second_got.give("say\tfrom the second");
        let job = job(set.next(&blind(), now));
        assert_eq!(job.handler, "second");
        first_got.give("say\tfrom the first");
        second_got.give("say\tone more");
        let said = |act: Option<Act>| {
            let job = super::tests::job(act);
            match job.request {
                Request::Say(text) => (job.handler, text),
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(said(set.next(&blind(), now)), ("first".to_string(), "from the first".to_string()));
        assert_eq!(said(set.next(&blind(), now)), ("second".to_string(), "one more".to_string()));
        assert!(set.next(&blind(), now).is_none());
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
        assert_eq!(set.command(&list(), Origin::Operator, &blind(), now), None);
        second_got.own("handler", Ok("from the second"));
        third_got.own("handler", Err("from the third"));
        assert_eq!(
            set.command(&list(), Origin::Page, &blind(), now),
            Some(Ok("from the second".to_string()))
        );
        assert_eq!(second_got.asked(), [(list(), Origin::Page)]);
        assert_eq!(first_got.asked(), []);
        assert_eq!(third_got.asked(), []);
        // A refusal is an answer too.
        first_got.own("handler", Err("from the first"));
        assert_eq!(
            set.command(&list(), Origin::Operator, &blind(), now),
            Some(Err("from the first".to_string()))
        );
        assert_eq!(second_got.asked(), []);
        // Another command is none of theirs.
        let status = Request::decode(b"autoreply\tstatus").unwrap();
        assert_eq!(set.command(&status, Origin::Operator, &blind(), now), None);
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

    #[test]
    fn a_handler_raises_events_and_asks_for_looks_in_the_order_given() {
        let (first, first_got) = recording("first", &[]);
        let (second, second_got) = recording("second", &[]);
        let mut set = Set::new(vec![first, second]);
        let now = Instant::now();
        let bench = Uuid::from_bytes([9; 16]);
        second_got.raise(janes("one"));
        second_got.look_for(bench);
        second_got.give_as("stand", Standing::Exempt);
        assert!(matches!(set.next(&blind(), now), Some(Act::Raise(event)) if event == janes("one")));
        assert!(matches!(set.next(&blind(), now), Some(Act::Look(object)) if object == bench));
        let job = job(set.next(&blind(), now));
        assert_eq!((job.request, job.standing), (Request::Stand, Standing::Exempt));
        assert!(set.next(&blind(), now).is_none());
        // Every handler was asked each time: the first had nothing.
        assert_eq!((first_got.nexts(), second_got.nexts()), (4, 4));
        // A command is held to the restrictions unless it says otherwise.
        first_got.give("stand");
        assert_eq!(super::tests::job(set.next(&blind(), now)).standing, Standing::Held);
    }

    #[test]
    fn the_deadline_of_the_set_is_the_earliest_of_its_handlers() {
        let (first, first_got) = recording("first", &[]);
        let (second, second_got) = recording("second", &[]);
        let set = Set::new(vec![first, second]);
        let now = Instant::now();
        assert_eq!(set.deadline(), None);
        second_got.ask_again(Some(now + std::time::Duration::from_secs(10)));
        assert_eq!(set.deadline(), Some(now + std::time::Duration::from_secs(10)));
        first_got.ask_again(Some(now + std::time::Duration::from_secs(30)));
        assert_eq!(set.deadline(), Some(now + std::time::Duration::from_secs(10)));
        second_got.ask_again(None);
        assert_eq!(set.deadline(), Some(now + std::time::Duration::from_secs(30)));
    }

    #[test]
    fn a_handler_sees_what_the_view_says_whenever_it_is_called() {
        let (handler, got) = recording("only", &["im:avatar"]);
        let mut set = Set::new(vec![handler]);
        let now = Instant::now();
        let bench = Uuid::from_bytes([9; 16]);
        got.watch(&[(Step::Sit(bench), Standing::Held), (Step::Stand, Standing::Exempt)], &[bench]);
        let sight = Sight {
            follows: true,
            sit: Some(Verdict::HeldBack {
                why: "sittp (Collar)".to_string(),
                look: true,
            }),
            ..Sight::default()
        };
        set.fire(&janes("hi"), &sight, now);
        let seen = got.seen();
        assert_eq!((seen.state, seen.follows), (None, true));
        assert_eq!(
            seen.verdicts,
            [
                Verdict::HeldBack {
                    why: "sittp (Collar)".to_string(),
                    look: true
                },
                Verdict::Go
            ]
        );
        assert_eq!(seen.regions, [None]);
        // And when it is asked for its next step or given a command.
        set.next(&blind(), now);
        assert!(!got.seen().follows);
        got.own("handler", Ok("mine"));
        set.command(&list(), Origin::Operator, &sight, now);
        assert!(got.seen().follows);
    }

    #[test]
    fn a_handler_asks_about_friends_groups_and_requests_whenever_it_is_called() {
        let (handler, got) = recording("only", &["im:avatar"]);
        let mut set = Set::new(vec![handler]);
        let now = Instant::now();
        let (jane, john) = (Uuid::from_bytes([0x1a; 16]), Uuid::from_bytes([0x2b; 16]));
        let (builders, dancers) = (Uuid::from_bytes([0xB1; 16]), Uuid::from_bytes([0xD1; 16]));
        got.ask(&[jane, john], &[builders, dancers], &[7, 8]);
        let sight = Sight {
            friends: Some(vec![jane]),
            groups: Some(vec![dancers]),
            waiting: vec![8],
            ..Sight::default()
        };
        set.fire(&janes("hi"), &sight, now);
        let seen = got.seen();
        assert_eq!(seen.friends, [Some(true), Some(false)]);
        assert_eq!(seen.members, [Some(false), Some(true)]);
        assert_eq!(seen.waits, [false, true]);
        // A list the bot does not know says neither yes nor no, when the
        // handler is asked for its next step as when it is handed an event.
        set.next(&blind(), now);
        let seen = got.seen();
        assert_eq!(seen.friends, [None, None]);
        assert_eq!(seen.members, [None, None]);
        assert_eq!(seen.waits, [false, false]);
        // And when it is given a command.
        got.own("handler", Ok("mine"));
        let known = Sight {
            friends: Some(Vec::new()),
            groups: None,
            waiting: vec![7],
            ..Sight::default()
        };
        set.command(&list(), Origin::Operator, &known, now);
        let seen = got.seen();
        assert_eq!(
            (seen.friends, seen.members, seen.waits),
            (vec![Some(false); 2], vec![None; 2], vec![true, false])
        );
    }

    #[test]
    fn a_handler_is_told_how_many_friends_groups_and_avatars_nearby_there_are() {
        let (handler, got) = recording("only", &["im:avatar"]);
        let mut set = Set::new(vec![handler]);
        let now = Instant::now();
        let (jane, john) = (Uuid::from_bytes([0x1a; 16]), Uuid::from_bytes([0x2b; 16]));
        let builders = Uuid::from_bytes([0xB1; 16]);
        let sight = Sight {
            friends: Some(vec![jane, john]),
            groups: Some(vec![builders]),
            nearby: Some(Vec::new()),
            ..Sight::default()
        };
        set.fire(&janes("hi"), &sight, now);
        let seen = got.seen();
        assert_eq!(
            (seen.friend_count, seen.group_count, seen.nearby_count),
            (Some(2), Some(1), Some(0))
        );
        // A list the bot does not know has no count.
        set.next(&blind(), now);
        let seen = got.seen();
        assert_eq!((seen.friend_count, seen.group_count, seen.nearby_count), (None, None, None));
        // Nor when the handler is given a command.
        got.own("handler", Ok("mine"));
        let some = Sight {
            friends: Some(Vec::new()),
            nearby: Some(vec![jane]),
            ..Sight::default()
        };
        set.command(&list(), Origin::Operator, &some, now);
        let seen = got.seen();
        assert_eq!((seen.friend_count, seen.group_count, seen.nearby_count), (Some(0), None, Some(1)));
    }

    #[test]
    fn a_handler_asks_whether_dialogs_wait_whenever_it_is_called() {
        let (handler, got) = recording("only", &["im:avatar"]);
        let mut set = Set::new(vec![handler]);
        let now = Instant::now();
        got.ask_dialogs(&[6, 7]);
        let sight = Sight {
            dialogs: vec![7],
            ..Sight::default()
        };
        set.fire(&janes("hi"), &sight, now);
        assert_eq!(got.seen().dialogs, [false, true]);
        set.next(&blind(), now);
        assert_eq!(got.seen().dialogs, [false, false]);
    }
}
