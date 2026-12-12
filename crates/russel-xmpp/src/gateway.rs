//! What the main loop keeps of the gateway: the connection, the owners,
//! the channels that are on, the avatar's groups, the addresses used, the
//! presence sent and the messages that wait. It turns owners' stanzas into
//! control requests, what the bot records and what it learns of dialogs
//! into stanzas, and answers into messages or errors.

use super::address::{self, AddressBook, Contact, Recipient};
use super::answer;
use super::channels::{Channel, Channels, ObjectsMode};
use super::chat;
use super::conn::{self, Settings, Stop, Writer, XmppEvent};
use super::presence::{self, Presence, State};
use super::queue::{Outgoing, WaitQueue};
use super::stanza::{self, Condition, Shown, Stanza, NS_DISCO_INFO, NS_PING};
use super::stream::Element;
use super::XmppConfig;
use russel_core::body::{is_param, Read as Did, Reader, StepCheck};
use russel_core::config::Secret;
use russel_core::control::{request_line, GroupRequest, HandlerForm, HandlerRequest, ImType, Request, Response, XmppRequest};
use russel_core::dialogs::{Closing, Dialog};
use russel_core::grouplog::GroupMessage;
use russel_core::module::{Asked, Change, Module, Port, View};
use russel_core::msglog::{Channel as Log, Record};
use russel_core::payments::Interface;
use std::any::Any;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

/// How long an owner's request waits for the bot's answer, as a control
/// connection does.
const ANSWER_LIMIT: Duration = Duration::from_secs(75);
/// At most this many requests wait for their answers at once.
pub const MAX_WAITING: usize = 16;
/// How long the writer has to write the last stanzas when the bot stops.
const CLOSE_LIMIT: Duration = Duration::from_secs(2);

const FORBIDDEN: &str = "only the owners of this bot may use it";
const OBJECTS_CANNOT: &str = "objects cannot receive instant messages";
/// How long a body an owner writes waits for their next message.
const IDLE_LIMIT: Duration = Duration::from_secs(10 * 60);

fn epoch_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// How a contact answers what an owner sent it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Style {
    /// Everything with a message: the text or `ok`, and `error: ` with
    /// the reason. The control contact.
    Message,
    /// Only an error, with a message. The dialogs contact, whose
    /// successes the reports of the closings tell.
    ErrorMessage,
    /// Only an error, with an error stanza. Local chat, groups, avatars.
    ErrorStanza,
}

/// Where the answer to an owner's request goes.
#[derive(Debug, Clone, PartialEq)]
pub struct Pending {
    /// The owner's full address, as the request came from it.
    owner: String,
    /// The address of the component the request was sent to.
    contact: String,
    id: Option<String>,
    style: Style,
}

/// The bot's answer to an owner's request.
#[derive(Debug)]
pub struct Answer {
    pending: Pending,
    response: Response,
    after: After,
}

/// What an answer does besides going to the owner.
#[derive(Debug, Clone, PartialEq)]
enum After {
    Nothing,
    /// The `show` that tells whether the handler of `handler NAME action`
    /// exists: its success opens the body, its answer is not shown. For a
    /// body written a line at a time, `opened` holds the blocks with the
    /// body open, and `before` the prompt of the blocks open before, if
    /// any, which an error is followed by.
    Open {
        handler: String,
        whole: bool,
        opened: Option<Reader>,
        before: String,
    },
    /// A command carried out while blocks are open: its answer is
    /// followed by the prompt for the next line.
    Prompt(String),
}

/// The blocks an owner has open over XMPP.
enum Writing {
    /// `with` blocks, bodies, subs and `if` blocks, a line at a time, each
    /// checked as it comes.
    Lines(Reader),
    /// The body of a handler or of a sub, in the next message, whole: the
    /// words that open its block.
    Whole(Vec<String>),
}

/// An owner's body, with the number of the message that last came for it.
struct Body {
    writing: Writing,
    serial: u64,
    /// Where the word that it was given up goes.
    pending: Pending,
}

/// An owner's request for the bot, to be carried out as the control
/// socket's are, with `reply` for its answer; `waiting` then goes to
/// `Gateway::waited`.
pub struct Command {
    pub request: Request,
    pub reply: Sender<Response>,
    pub waiting: Waiting,
    /// The gateway's own: it is not logged.
    pub own: bool,
}

/// Where the answer to a request handed to the bot is awaited.
pub struct Waiting {
    answer: Receiver<Response>,
    pending: Pending,
    after: After,
    /// A call or an `if` block, answered when it has ended, however long
    /// that takes.
    later: bool,
}

/// The stanza error condition for the error text of `im`, `say` or
/// `group chat`.
pub fn condition(text: &str) -> Condition {
    let nobody = [
        "knows no avatar",
        "is not an avatar name",
        "is in no group named",
        "is not in the group",
    ];
    if nobody.iter().any(|words| text.contains(words)) {
        Condition::ItemNotFound
    } else if text.contains("there is no text") || text.contains("bytes long; the limit") {
        Condition::NotAcceptable
    } else {
        Condition::ServiceUnavailable
    }
}

/// What an `xmpp` command that switches something did.
#[derive(Debug, Default, PartialEq)]
pub struct Switched {
    /// The command's answer: the state of what it named.
    pub answer: String,
    /// A line for the operator log for each thing that changed.
    pub log: Vec<String>,
    /// The dialogs channel was switched on: the dialogs that wait are to
    /// be announced.
    pub dialogs_on: bool,
}

/// One of the avatar's groups, with the local part of its address.
struct Group {
    id: Uuid,
    name: String,
    local: String,
}

/// What it takes to connect the component.
struct Connect {
    server: String,
    secret: Secret,
}

pub struct Gateway {
    domain: String,
    owners: Vec<String>,
    events: Port,
    connect: Connect,
    /// The channels that are on, and the objects mode.
    channels: Channels,
    /// The avatar's groups, as far as the bot knows them, in the order of
    /// `group list`.
    groups: Vec<Group>,
    /// The connection the main loop uses, by its generation.
    connection: Option<(u64, Writer)>,
    queue: WaitQueue,
    book: AddressBook,
    /// The presence last sent to the owners on this connection.
    sent: Option<Presence>,
    /// Requests waiting for their answers.
    waiting: Arc<AtomicUsize>,
    /// Whether the bot is done with the gateway.
    stopped: bool,
    stop: Option<Stop>,
    /// The request the main loop was handed last, until it says that it
    /// has been carried out.
    handed: Option<Waiting>,
    /// The check of a line of a body.
    check: StepCheck,
    /// The bodies the owners write, by bare address.
    bodies: std::collections::HashMap<String, Body>,
    /// The number of the last message of a body.
    serial: u64,
    /// How long a body waits for its owner's next message.
    idle_limit: Duration,
}

impl Gateway {
    /// The gateway as the bot starts, not connected yet: `xmpp` commands
    /// of the startup script set its channels before `connect`.
    pub fn new(config: &XmppConfig, events: Port, check: StepCheck) -> Gateway {
        Gateway {
            domain: config.component.clone(),
            owners: config.owners.clone(),
            events,
            connect: Connect {
                server: config.server.clone(),
                secret: config.secret.clone(),
            },
            channels: Channels::default(),
            groups: Vec::new(),
            connection: None,
            queue: WaitQueue::default(),
            book: AddressBook::default(),
            sent: None,
            waiting: Arc::new(AtomicUsize::new(0)),
            stopped: false,
            stop: None,
            handed: None,
            check,
            bodies: std::collections::HashMap::new(),
            serial: 0,
            idle_limit: IDLE_LIMIT,
        }
    }

    /// Starts connecting the component.
    pub fn connect(&mut self) {
        self.connect_with(Settings::default());
    }

    pub fn connect_with(&mut self, settings: Settings) {
        if self.stopped || self.stop.is_some() {
            return;
        }
        self.stop = Some(conn::spawn(
            self.domain.clone(),
            self.connect.server.clone(),
            self.connect.secret.clone(),
            settings,
            self.events.clone(),
        ));
    }

    #[cfg(test)]
    pub fn start_with(config: &XmppConfig, events: Port, settings: Settings) -> Gateway {
        let mut gateway = Gateway::new(config, events, testing::checks());
        gateway.connect_with(settings);
        gateway
    }

    fn address(&self, local: Option<&str>) -> String {
        match local {
            Some(local) => format!("{local}@{}", self.domain),
            None => self.domain.clone(),
        }
    }

    #[cfg(test)]
    pub fn is_connected(&self) -> bool {
        self.connection.is_some()
    }

    // --------------------------------------------------------- channels

    #[cfg(test)]
    pub fn channels(&self) -> Channels {
        self.channels
    }

    /// `xmpp enable` and `xmpp disable`: switches the channels on or off.
    /// The owners see it with the next `update_presence`.
    pub fn switch(&mut self, on: bool, channels: &[Channel]) -> Switched {
        let mut switched = Switched::default();
        let mut states = Vec::new();
        for channel in channels {
            if self.channels.set(*channel, on) {
                let line = format!("xmpp: the channel `{}` is {}", channel.name(), self.channels.word(*channel));
                switched.log.push(line);
                switched.dialogs_on |= on && *channel == Channel::Dialogs;
            }
            let state = format!("{} is {}", channel.name(), self.channels.word(*channel));
            if !states.contains(&state) {
                states.push(state);
            }
        }
        switched.answer = states.join(", ");
        switched
    }

    /// `xmpp objects`: sets where the instant messages of objects go.
    pub fn set_mode(&mut self, mode: ObjectsMode) -> Switched {
        let mut switched = Switched {
            answer: format!("the objects mode is {}", mode.name()),
            ..Switched::default()
        };
        if self.channels.mode != mode {
            self.channels.mode = mode;
            switched.log.push(format!("xmpp: the objects mode is `{}`", mode.name()));
        }
        switched
    }

    /// The avatar's groups as the bot knows them now, in the order of
    /// `group list`; none when it does not know them. Each gets its
    /// address: by its name, or by its UUID when another has that name.
    pub fn set_groups(&mut self, groups: &[(Uuid, String)]) {
        let lower: Vec<String> = groups.iter().map(|(_, name)| name.to_lowercase()).collect();
        self.groups = groups
            .iter()
            .zip(&lower)
            .map(|((id, name), mine)| {
                let shared = lower.iter().filter(|other| *other == mine).count() > 1;
                Group {
                    id: *id,
                    name: name.clone(),
                    local: address::group_local(name, *id, shared),
                }
            })
            .collect();
    }

    /// The answer to `xmpp status`.
    pub fn status(&self) -> String {
        let connected = if self.connection.is_some() { "yes" } else { "no" };
        let mut lines = vec![format!("connected: {connected}")];
        for (channel, local) in [
            (Channel::Control, address::CONTROL),
            (Channel::Local, address::LOCAL),
            (Channel::Dialogs, address::DIALOGS),
        ] {
            let state = self.channels.word(channel);
            lines.push(format!("{}: {state} {}", channel.name(), self.address(Some(local))));
        }
        lines.push(format!(
            "objects: {} {}",
            self.channels.word(Channel::Objects),
            self.channels.mode.name()
        ));
        lines.push(format!("groups: {}", self.channels.word(Channel::Groups)));
        lines.extend(
            self.groups
                .iter()
                .map(|group| format!("{}\t{}", self.address(Some(&group.local)), group.name)),
        );
        lines.join("\n")
    }

    // ------------------------------------------------------------ sending

    /// Writes a stanza now, or not at all.
    fn write(&mut self, stanza: String) -> bool {
        let Some((_, writer)) = &self.connection else {
            return false;
        };
        if writer.try_send(stanza).is_ok() {
            return true;
        }
        russel_core::info!("xmpp: the server does not take what the component writes; giving the connection up");
        if let Some((_, writer)) = self.connection.take() {
            writer.give_up();
        }
        self.sent = None;
        false
    }

    /// Sends a message for the owners now, or keeps it until the component
    /// is connected.
    fn send(&mut self, outgoing: Outgoing) {
        if self.connection.is_some() {
            let stanzas = outgoing.stanzas(&self.owners, false);
            if stanzas.into_iter().all(|stanza| self.write(stanza)) {
                return;
            }
        }
        self.queue.push(outgoing);
    }

    /// Sends what waited, oldest first, each with its time.
    fn drain(&mut self) {
        while let Some(outgoing) = self.queue.pop() {
            let stanzas = outgoing.stanzas(&self.owners, true);
            if !stanzas.into_iter().all(|stanza| self.write(stanza)) {
                self.queue.push_front(outgoing);
                return;
            }
        }
    }

    /// A message to every owner from the contact with this local part.
    fn tell(&mut self, local: &str, body: String, nick: Option<String>, time: u64, offline: bool) {
        let from = self.address(Some(local));
        self.send(Outgoing::Chat {
            from,
            to: None,
            body,
            nick,
            time,
            offline,
        });
    }

    /// The presence of the gateway's addresses for the bot's state.
    fn wanted(&self, state: &State) -> Presence {
        let groups: Vec<String> = self.groups.iter().map(|group| group.local.clone()).collect();
        presence::presence(state, &self.channels, &groups)
    }

    /// Sends the owners what changed of the presence of the gateway's
    /// addresses.
    pub fn update_presence(&mut self, state: &State) {
        if self.connection.is_none() {
            return;
        }
        let wanted = self.wanted(state);
        self.send_presence(wanted);
    }

    fn send_presence(&mut self, wanted: Presence) {
        for (local, shown) in presence::changes(self.sent.as_ref(), &wanted) {
            for owner in self.owners.clone() {
                let from = self.address(Some(&local));
                if !self.write(stanza::presence(&from, &owner, &shown)) {
                    return;
                }
            }
        }
        self.sent = Some(wanted);
    }

    /// Hands a message written to the logs to the owners, unless a
    /// channel it needs is off.
    pub fn record(&mut self, record: &Record, now: Instant) {
        if record.channel == Log::Im {
            if let Some(id) = record.avatar_uuid {
                self.book.learn(&address::avatar_local(&record.avatar_name, id), id, now);
            }
        }
        let Some(delivery) = chat::delivery(record, self.channels.mode) else {
            return;
        };
        if !delivery.needs.iter().all(|channel| self.channels.is_on(*channel)) {
            return;
        }
        let from = self.address(delivery.from.as_deref());
        self.send(Outgoing::Chat {
            from,
            to: None,
            body: delivery.body,
            nick: delivery.nick,
            time: record.time,
            offline: record.offline,
        });
    }

    /// A script dialog began to wait, or waits as the dialogs channel is
    /// switched on: the owners get it.
    pub fn dialog_began(&mut self, dialog: &Dialog) {
        if self.channels.is_on(Channel::Dialogs) {
            self.tell(address::DIALOGS, chat::dialog_body(dialog), None, epoch_now(), false);
        }
    }

    /// A dialog was answered or ignored, through whatever interface: the
    /// owners get one line saying so.
    pub fn dialog_closed(&mut self, dialog: &Dialog, closing: &Closing) {
        if self.channels.is_on(Channel::Dialogs) {
            self.tell(address::DIALOGS, chat::closed_body(dialog, closing), None, epoch_now(), false);
        }
    }

    /// Hands a recorded group message to the owners, from the group's
    /// address.
    pub fn group_message(&mut self, message: &GroupMessage) {
        if !self.channels.is_on(Channel::Groups) {
            return;
        }
        let local = match self.groups.iter().find(|group| group.id == message.group) {
            Some(group) => group.local.clone(),
            // A group the bot does not know as the avatar's: by its UUID.
            None => address::group_local("", message.group, true),
        };
        let nick = Some(message.group_name.trim().to_string()).filter(|name| !name.is_empty());
        self.tell(&local, chat::group_body(message), nick, message.time, message.offline);
    }

    // ---------------------------------------------------------- receiving

    /// Deals with what the connection reports. `state` is the bot's state
    /// now, for the presence. A request from an owner is returned, to be
    /// carried out and then passed to `waited`.
    pub fn handle(&mut self, event: XmppEvent, state: &State) -> Option<Command> {
        match event {
            XmppEvent::Connected { generation, writer } => {
                if self.stopped {
                    writer.close(CLOSE_LIMIT);
                    return None;
                }
                if let Some((_, old)) = self.connection.replace((generation, writer)) {
                    old.give_up();
                }
                self.sent = None;
                let dropped = self.queue.take_dropped();
                if dropped > 0 {
                    russel_core::info!("xmpp: {dropped} messages for the owners were dropped while the component was not connected");
                }
                self.update_presence(state);
                self.drain();
                None
            }
            XmppEvent::Disconnected { generation, reason } => {
                if self.connection.as_ref().is_some_and(|(current, _)| *current == generation) {
                    russel_core::debug!("xmpp: messages for the owners wait from now on ({reason})");
                    self.connection = None;
                    self.sent = None;
                }
                None
            }
            XmppEvent::Stanza { generation, element } => {
                if self.connection.as_ref().is_some_and(|(current, _)| *current == generation) {
                    self.stanza(&element, state)
                } else {
                    None
                }
            }
            XmppEvent::Answer(answer) => {
                let Answer { pending, response, after } = *answer;
                self.answer_after(&pending, response, after);
                None
            }
            XmppEvent::Idle { owner, serial } => {
                if self.bodies.get(&owner).is_some_and(|body| body.serial == serial) {
                    let body = self.bodies.remove(&owner).expect("the body is there");
                    // With blocks alone close with no word.
                    if let Some(what) = body.what() {
                        let minutes = self.idle_limit.as_secs() / 60;
                        let text = format!("{what} was given up after {minutes} minutes with no message; nothing was set");
                        self.answer(&body.pending, Response::Ok(Some(text)));
                    }
                }
                None
            }
        }
    }

    fn stanza(&mut self, element: &Element, state: &State) -> Option<Command> {
        match stanza::classify(element) {
            Stanza::Error | Stanza::Other(_) => None,
            Stanza::Iq {
                kind,
                id,
                from: Some(from),
                to,
                child,
            } if kind == "get" || kind == "set" => {
                let id = id.unwrap_or_default();
                let contact = address::contact(&to, &self.domain);
                let answer = match (child.as_ref().map(|(ns, name)| (ns.as_str(), name.as_str())), &contact) {
                    (Some((NS_DISCO_INFO, "query")), Some(Contact::Gateway)) if kind == "get" => stanza::disco_info_result(&to, &from, &id),
                    (Some((NS_PING, "ping")), Some(_)) if kind == "get" => stanza::iq_result(&to, &from, &id),
                    _ => stanza::error_reply("iq", &to, &from, Some(&id), Condition::ServiceUnavailable, ""),
                };
                self.write(answer);
                None
            }
            Stanza::Iq { .. } => None,
            Stanza::Presence { kind, from, to } => {
                self.presence_stanza(kind.as_deref(), from.as_deref(), &to, state);
                None
            }
            Stanza::Message { kind, from, to, id, body } => {
                if kind == "groupchat" || kind == "headline" {
                    return None;
                }
                let from = from?;
                if !address::is_owner(&self.owners, Some(&from)) {
                    russel_core::info!("xmpp: refused a message from {from} to {to}: not an owner");
                    self.write(stanza::error_reply(
                        "message",
                        &to,
                        &from,
                        id.as_deref(),
                        Condition::Forbidden,
                        FORBIDDEN,
                    ));
                    return None;
                }
                let contact = address::contact(&to, &self.domain)?;
                // Chat states and the like.
                let body = body?;
                let bare_to = to.split_once('/').map_or(to.as_str(), |(bare, _)| bare).to_lowercase();
                let style = match contact {
                    Contact::Control => Style::Message,
                    Contact::Dialogs => Style::ErrorMessage,
                    _ => Style::ErrorStanza,
                };
                let pending = Pending {
                    owner: from,
                    contact: bare_to,
                    id,
                    style,
                };
                self.message(contact, body, pending)
            }
        }
    }

    fn presence_stanza(&mut self, kind: Option<&str>, from: Option<&str>, to: &str, state: &State) {
        let Some(from) = from else {
            return;
        };
        let owner = address::is_owner(&self.owners, Some(from));
        if address::contact(to, &self.domain).is_none() {
            return;
        }
        let bare_to = to.split_once('/').map_or(to, |(bare, _)| bare).to_lowercase();
        // The bare domain, avatars, objects and what is nobody's have no
        // presence, and show as unavailable.
        let shown = match bare_to.split_once('@') {
            Some((local, _)) => self.wanted(state).shown(local),
            None => Shown::Unavailable,
        };
        match (kind, owner) {
            (Some("subscribe"), true) => {
                russel_core::info!("xmpp: {from} subscribed to {bare_to}");
                self.write(stanza::subscription(&bare_to, from, true));
                self.write(stanza::presence(&bare_to, from, &shown));
            }
            (Some("subscribe"), false) => {
                russel_core::info!("xmpp: refused a subscription of {from} to {bare_to}: not an owner");
                self.write(stanza::subscription(&bare_to, from, false));
            }
            (Some("unsubscribe"), true) => {
                self.write(stanza::subscription(&bare_to, from, false));
            }
            (Some("probe"), true) => {
                self.write(stanza::presence(&bare_to, from, &shown));
            }
            _ => {}
        }
    }

    /// An owner's message with a body, to `contact`.
    fn message(&mut self, contact: Contact, body: String, pending: Pending) -> Option<Command> {
        let busy = self.waiting.load(Ordering::SeqCst) >= MAX_WAITING;
        // What takes no message at all, whatever is on.
        match &contact {
            Contact::Gateway => {
                let reason = format!(
                    "the domain itself takes no messages; commands go to {}",
                    self.address(Some(address::CONTROL))
                );
                return self.refuse_with(&pending, Condition::ServiceUnavailable, &reason);
            }
            Contact::Nobody(Some(instead)) => {
                let reason = format!("this address is nobody's; write to {}", self.address(Some(instead)));
                return self.refuse_with(&pending, Condition::ItemNotFound, &reason);
            }
            Contact::Nobody(None) => {
                let reason = format!("{} is no address of this bot; `xmpp status` lists them", pending.contact);
                return self.refuse_with(&pending, Condition::ItemNotFound, &reason);
            }
            Contact::Objects | Contact::Object => {
                return self.refuse_with(&pending, Condition::FeatureNotImplemented, OBJECTS_CANNOT);
            }
            _ => {}
        }
        if let Some(channel) = contact.channel().filter(|channel| !self.channels.is_on(*channel)) {
            let name = channel.name();
            let reason = format!("the `{name}` channel is switched off; `xmpp enable {name}` switches it on");
            return self.refuse_with(&pending, Condition::ServiceUnavailable, &reason);
        }
        let mut after = After::Nothing;
        let mut own = false;
        let request = match contact {
            Contact::Control => {
                let (request, then, own_one) = self.control_message(&body, &pending)?;
                after = then;
                own = own_one;
                request
            }
            Contact::Local => Request::Say(body),
            Contact::Dialogs => match answer::dialog_request(&body) {
                Ok(request) => Request::Dialog(request),
                Err(reason) => {
                    russel_core::info!("xmpp: bad answer to a dialog from {}: {reason}", pending.owner);
                    return self.refuse(&pending, reason);
                }
            },
            Contact::Group(rest) => Request::Group(GroupRequest::Chat {
                group: address::group_named(&rest),
                text: body,
            }),
            Contact::Avatar(local) => {
                let to = match self.book.recipient(&local) {
                    Recipient::Id(id) => id.to_string(),
                    Recipient::Name(name) => name,
                };
                Request::Im {
                    to,
                    text: body,
                    kind: ImType::Default,
                }
            }
            Contact::Gateway | Contact::Nobody(_) | Contact::Objects | Contact::Object => return None,
        };
        if busy {
            let reason = format!("the bot is busy: {MAX_WAITING} commands wait for their answers; try again");
            return self.refuse(&pending, reason);
        }
        let (reply, answer) = mpsc::channel();
        let later = request.answered_later();
        Some(Command {
            request,
            reply,
            waiting: Waiting {
                answer,
                pending,
                after,
                later,
            },
            own,
        })
    }

    /// A message of an owner to the control contact: the request to hand
    /// to the bot, what to do with its answer and whether it is the
    /// gateway's own; or `None`, the message answered. With no block open
    /// the message is one command, whatever lines it has; with blocks
    /// open, each of its lines is a line of them.
    fn control_message(&mut self, text: &str, pending: &Pending) -> Option<(Request, After, bool)> {
        let owner = bare(&pending.owner);
        let writing = self.bodies.remove(&owner).map(|body| body.writing);
        let reader = match writing {
            Some(Writing::Whole(opening)) => {
                if text.trim() == "cancel" {
                    self.answer(pending, Response::Ok(Some(given_up(&whole_named(&opening)))));
                    return None;
                }
                let mut words = opening;
                words.push(text.to_string());
                return match Request::decode(request_line(&words).as_bytes()) {
                    Ok(request) => Some((request, After::Nothing, false)),
                    Err(reason) => self.refused(pending, reason),
                };
            }
            Some(Writing::Lines(reader)) => reader,
            None => return self.command_message(text, pending),
        };
        if text.trim() == "cancel" {
            let text = match lines_named(&reader) {
                Some(what) => given_up(&what),
                None => "the with blocks were closed".to_string(),
            };
            self.answer(pending, Response::Ok(Some(text)));
            return None;
        }
        let lines: Vec<&str> = text.split('\n').collect();
        let last = lines.iter().rposition(|line| !line.trim().is_empty()).unwrap_or(0);
        self.lines(reader, &lines[..=last.min(lines.len() - 1)], pending)
    }

    /// A message of an owner with no block open: one command.
    fn command_message(&mut self, text: &str, pending: &Pending) -> Option<(Request, After, bool)> {
        let args = match russel_core::control::split(text) {
            Ok(args) => args,
            Err(reason) => return self.refused(pending, reason),
        };
        match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
            [] if text.trim().is_empty() => {
                return self.refused(pending, "there is no command; send `help` for the list".to_string())
            }
            // A message that is only a comment.
            [] => {
                self.answer(pending, Response::Ok(None));
                return None;
            }
            ["help"] => {
                self.answer(pending, Response::Ok(Some(russel_core::control::help())));
                return None;
            }
            // The body is asked for once the bot has the handler.
            ["handler", name, "action", "-"] => {
                let after = After::Open {
                    handler: name.to_string(),
                    whole: true,
                    opened: None,
                    before: String::new(),
                };
                return Some((show(name), after, true));
            }
            // A sub's body is asked for at once.
            ["sub", name, ref params @ .., "-"] if name != "list" && params.iter().all(|param| is_param(param)) => {
                let opening = args[..args.len() - 1].to_vec();
                let text = format!("send {} as the next message; `cancel` gives it up", whole_named(&opening));
                self.keep_body(bare(&pending.owner), Writing::Whole(opening), pending.clone());
                self.answer(pending, Response::Ok(Some(text)));
                return None;
            }
            _ => {}
        }
        self.lines(Reader::new(), &[text], pending)
    }

    /// Lines for the blocks `reader` has open, one after another, up to
    /// the first that is refused, which is answered with its error; the
    /// lines after it are dropped. A line that carries out a command, or
    /// opens a body, which asks the bot for its handler first, has to be
    /// the last of its message.
    fn lines(&mut self, mut reader: Reader, lines: &[&str], pending: &Pending) -> Option<(Request, After, bool)> {
        let owner = bare(&pending.owner);
        let fresh = reader.depth() == 0;
        for (index, line) in lines.iter().enumerate() {
            let mut next = reader.clone();
            let read = next.feed(line).and_then(|read| {
                match &read {
                    Did::Line { words, handler } => (self.check)(handler, words)?,
                    Did::Opened {
                        words,
                        around: Some(around),
                    } => (self.check)(around, words)?,
                    // The line of a branch, or one that opens an `if`
                    // block: its condition.
                    Did::Branch { words, around } => (self.check)(around.as_deref().unwrap_or_default(), words)?,
                    Did::Block { words, around } if words[0] == "if" => {
                        (self.check)(around.as_deref().unwrap_or_default(), words)?
                    }
                    _ => {}
                }
                Ok(read)
            });
            let read = match read {
                Ok(read) => read,
                Err(reason) => {
                    if fresh {
                        russel_core::info!("xmpp: bad command from {}: {reason}", pending.owner);
                    }
                    let prompt = reader.prompt();
                    self.keep_blocks(owner, reader, pending.clone());
                    return self.refused(pending, after_prompt(reason, &prompt));
                }
            };
            let carries = matches!(read, Did::Command(_) | Did::Closed(Some(_)) | Did::Opened { around: None, .. });
            if carries && index + 1 < lines.len() {
                let prompt = reader.prompt();
                self.keep_blocks(owner, reader, pending.clone());
                let reason = format!(
                    "`{}` carries out a command, and is the last line of its message: send the lines after it in the next one",
                    line.trim()
                );
                return self.refused(pending, after_prompt(reason, &prompt));
            }
            match read {
                Did::Command(words) | Did::Closed(Some(words)) => {
                    let decoded = Request::decode(request_line(&words).as_bytes());
                    let request = match decoded {
                        Ok(request) => request,
                        Err(reason) => {
                            russel_core::info!("xmpp: bad command from {}: {reason}", pending.owner);
                            let prompt = reader.prompt();
                            self.keep_blocks(owner, reader, pending.clone());
                            return self.refused(pending, after_prompt(reason, &prompt));
                        }
                    };
                    let prompt = next.prompt();
                    self.keep_blocks(owner, next, pending.clone());
                    let after = match prompt.is_empty() {
                        true => After::Nothing,
                        false => After::Prompt(prompt),
                    };
                    return Some((request, after, false));
                }
                Did::Opened { words, around: None } => {
                    let before = reader.prompt();
                    self.keep_blocks(owner, reader, pending.clone());
                    let after = After::Open {
                        handler: words[1].clone(),
                        whole: false,
                        opened: Some(next),
                        before,
                    };
                    return Some((show(&words[1]), after, true));
                }
                _ => reader = next,
            }
        }
        let answer = match reader.depth() {
            0 => Response::Ok(None),
            _ => Response::Ok(Some(reader.prompt())),
        };
        self.keep_blocks(owner, reader, pending.clone());
        self.answer(pending, answer);
        None
    }

    /// Keeps the blocks an owner has open, if any, and arms the wait for
    /// their next message.
    fn keep_blocks(&mut self, owner: String, reader: Reader, pending: Pending) {
        if reader.depth() > 0 {
            self.keep_body(owner, Writing::Lines(reader), pending);
        }
    }

    /// Keeps an owner's body, and arms the wait for their next message.
    fn keep_body(&mut self, owner: String, writing: Writing, pending: Pending) {
        self.serial += 1;
        let serial = self.serial;
        let (events, limit, armed) = (self.events.clone(), self.idle_limit, owner.clone());
        thread::spawn(move || {
            thread::sleep(limit);
            events.send(XmppEvent::Idle { owner: armed, serial });
        });
        self.bodies.insert(owner, Body { writing, serial, pending });
    }

    /// The answer to a request, and what it does besides.
    fn answer_after(&mut self, pending: &Pending, response: Response, after: After) {
        match (after, response) {
            (
                After::Open {
                    handler,
                    whole,
                    opened,
                    ..
                },
                Response::Ok(_),
            ) => {
                let (writing, text) = match (whole, opened) {
                    (false, Some(opened)) => {
                        let text = format!("write the handler body\n{}", opened.prompt());
                        (Writing::Lines(opened), text)
                    }
                    _ => (
                        Writing::Whole(vec!["handler".to_string(), handler.clone(), "action".to_string()]),
                        format!("send the body of `{handler}` as the next message; `cancel` gives it up"),
                    ),
                };
                self.keep_body(bare(&pending.owner), writing, pending.clone());
                self.answer(pending, Response::Ok(Some(text)));
            }
            (After::Open { before, .. }, Response::Error(reason)) => {
                self.answer(pending, Response::Error(after_prompt(reason, &before)))
            }
            (After::Prompt(prompt), Response::Ok(text)) => {
                let text = format!("{}\n{prompt}", text.unwrap_or_else(|| "ok".to_string()));
                self.answer(pending, Response::Ok(Some(text)))
            }
            (After::Prompt(prompt), Response::Error(reason)) => {
                self.answer(pending, Response::Error(after_prompt(reason, &prompt)))
            }
            (_, response) => self.answer(pending, response),
        }
    }

    fn refuse(&mut self, pending: &Pending, reason: String) -> Option<Command> {
        self.refused(pending, reason)
    }

    /// Answers with an error, and gives nothing to carry out.
    fn refused<T>(&mut self, pending: &Pending, reason: String) -> Option<T> {
        self.answer(pending, Response::Error(reason));
        None
    }

    /// Refuses a message with an error stanza of this condition, whatever
    /// the contact's own way of answering.
    fn refuse_with(&mut self, pending: &Pending, condition: Condition, reason: &str) -> Option<Command> {
        let error = stanza::error_reply(
            "message",
            &pending.contact,
            &pending.owner,
            pending.id.as_deref(),
            condition,
            reason,
        );
        self.send(Outgoing::Raw(error));
        None
    }

    /// The request of `command` has been handed to the bot: its answer goes
    /// to the owner now if there is one, or else once it comes.
    pub fn waited(&mut self, waiting: Waiting) {
        let Waiting {
            answer,
            pending,
            after,
            later,
        } = waiting;
        match answer.try_recv() {
            Ok(response) => self.answer_after(&pending, response, after),
            Err(mpsc::TryRecvError::Disconnected) => self.answer(&pending, Response::Error("the bot did not answer".to_string())),
            Err(mpsc::TryRecvError::Empty) => {
                let (events, waiting) = (self.events.clone(), self.waiting.clone());
                waiting.fetch_add(1, Ordering::SeqCst);
                thread::spawn(move || {
                    let answered = match later {
                        true => answer.recv().ok(),
                        false => answer.recv_timeout(ANSWER_LIMIT).ok(),
                    };
                    let response = answered.unwrap_or_else(|| Response::Error("the bot did not answer".to_string()));
                    waiting.fetch_sub(1, Ordering::SeqCst);
                    events.send(XmppEvent::Answer(Box::new(Answer { pending, response, after })));
                });
            }
        }
    }

    /// The bot's answer goes to the owner, as the contact answers: also
    /// when its channel has been switched off since the request was taken.
    fn answer(&mut self, pending: &Pending, response: Response) {
        let body = match (pending.style, response) {
            (Style::Message, Response::Ok(None)) => "ok".to_string(),
            (Style::Message, Response::Ok(Some(text))) => text,
            (Style::Message | Style::ErrorMessage, Response::Error(text)) => format!("error: {text}"),
            (Style::ErrorMessage | Style::ErrorStanza, Response::Ok(_)) => return,
            (Style::ErrorStanza, Response::Error(text)) => {
                let error = stanza::error_reply(
                    "message",
                    &pending.contact,
                    &pending.owner,
                    pending.id.as_deref(),
                    condition(&text),
                    &text,
                );
                return self.send(Outgoing::Raw(error));
            }
        };
        self.send(Outgoing::Chat {
            from: pending.contact.clone(),
            to: Some(pending.owner.clone()),
            body,
            nick: None,
            time: epoch_now(),
            offline: false,
        });
    }

    /// The bot stops: the owners see its addresses go offline, and the
    /// stream is closed.
    pub fn stop(&mut self) {
        self.stopped = true;
        if let Some(stop) = self.stop.take() {
            stop.stop();
        }
        // Every address, unless all have gone offline already.
        let stopping = self.wanted(&presence::state(None, true));
        if self.sent.as_ref() != Some(&stopping) && self.connection.is_some() {
            self.sent = None;
            self.send_presence(stopping);
        }
        if let Some((_, writer)) = self.connection.take() {
            writer.close(CLOSE_LIMIT);
        }
    }

    /// How long a body waits for its owner's next message, shortened.
    #[cfg(test)]
    pub fn set_idle_limit(&mut self, limit: Duration) {
        self.idle_limit = limit;
    }

    #[cfg(test)]
    pub fn waiting(&self) -> usize {
        self.waiting.load(Ordering::SeqCst)
    }
}

impl Body {
    /// What is being written that is sent when it closes, as the words
    /// that it was given up name it: none for `with` blocks alone.
    fn what(&self) -> Option<String> {
        match &self.writing {
            Writing::Lines(reader) => lines_named(reader),
            Writing::Whole(opening) => Some(whole_named(opening)),
        }
    }
}

/// The block open in `reader` that is sent when it closes, named: the
/// body of a handler, or the line that opened a sub or an `if` block.
fn lines_named(reader: &Reader) -> Option<String> {
    match reader.outer_body() {
        Some(handler) => Some(format!("the body of `{handler}`")),
        None => reader.outer_block().map(|opening| format!("`{opening}`")),
    }
}

/// The body asked for whole after the words `opening`, named.
fn whole_named(opening: &[String]) -> String {
    match opening[0].as_str() {
        "handler" => format!("the body of `{}`", opening[1]),
        _ => format!("the body of the sub `{}`", opening[1]),
    }
}

/// The words that a body was given up.
fn given_up(what: &str) -> String {
    format!("{what} was given up; nothing was set")
}

/// An error followed by the prompt for the next line, when blocks are
/// open.
fn after_prompt(reason: String, prompt: &str) -> String {
    match prompt.is_empty() {
        true => reason,
        false => format!("{reason}\n{prompt}"),
    }
}

/// The gateway's own `handler NAME show`.
fn show(name: &str) -> Request {
    Request::Handler(HandlerRequest::On {
        name: name.to_string(),
        form: HandlerForm::Show,
    })
}



/// The bare address of a full one, in lower case.
fn bare(address: &str) -> String {
    address.split_once('/').map_or(address, |(bare, _)| bare).to_lowercase()
}

#[cfg(test)]
pub(crate) mod testing {
    use russel_core::body::StepCheck;
    use std::sync::Arc;

    /// The check of a line of a body that the bot makes.
    pub fn checks() -> StepCheck {
        Arc::new(russel_handlers::scripted::check_step)
    }
}

/// The gateway as the bot sees it.
impl Module for Gateway {
    fn interface(&self) -> Interface {
        Interface::Xmpp
    }

    /// Connects the component: before the first login, which may take a
    /// while, and after the head of the startup script.
    fn start(&mut self) {
        self.connect();
    }

    fn stop(&mut self) {
        Gateway::stop(self);
    }

    fn message(&mut self, record: &Record, now: Instant) {
        self.record(record, now);
    }

    fn group_message(&mut self, message: &GroupMessage) {
        Gateway::group_message(self, message);
    }

    fn changed(&mut self, change: &Change) {
        match change {
            Change::DialogBegan(dialog) => self.dialog_began(dialog),
            Change::DialogClosed(dialog, closing) => self.dialog_closed(dialog, closing),
            Change::Groups(groups) => self.set_groups(groups),
            Change::Dialogs | Change::Requests => {}
        }
    }

    /// Sends the owners what changed of the gateway's presence.
    fn turn(&mut self, view: &dyn View) {
        self.update_presence(&presence::state(view.region(), view.stopping()));
    }

    /// Something from the component connection; an owner's request is
    /// carried out as the control socket's are.
    fn event(&mut self, event: Box<dyn Any + Send>, view: &dyn View) -> Option<Asked> {
        let Ok(event) = event.downcast::<XmppEvent>() else {
            russel_core::info!("xmpp: an event that is not the gateway's was dropped");
            return None;
        };
        let state = presence::state(view.region(), view.stopping());
        let Command {
            request,
            reply,
            waiting,
            own,
        } = self.handle(*event, &state)?;
        self.handed = Some(waiting);
        Some(Asked {
            request,
            reply,
            own,
            // What the request did to a dialog is reported at once.
            at_once: true,
        })
    }

    fn answered(&mut self) {
        if let Some(waiting) = self.handed.take() {
            self.waited(waiting);
        }
    }

    /// An `xmpp` command: the channels of the gateway and the objects
    /// mode. It needs the gateway and nothing else, neither a grid nor a
    /// connected component.
    fn xmpp(&mut self, request: &XmppRequest, view: &dyn View) -> Option<Result<String, String>> {
        let switched = match request {
            XmppRequest::Status => return Some(Ok(self.status())),
            XmppRequest::Switch { on, channels } => self.switch(*on, channels),
            XmppRequest::Objects(mode) => self.set_mode(*mode),
        };
        for line in &switched.log {
            russel_core::info!("control: {line}");
        }
        if switched.dialogs_on {
            for dialog in view.dialogs_waiting() {
                self.dialog_began(&dialog);
            }
        }
        self.turn(view);
        Some(Ok(switched.answer))
    }

    fn as_any(&mut self) -> &mut dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conn::tests::{Fake, SECRET};
    use russel_core::config::Secret;
    use russel_core::control::DialogRequest;
    use russel_core::dialogs::{Kind as DialogKind, Owner, Reply};
    use russel_core::event::Event;
    use russel_core::grouplog::Kind as GroupKind;

    const OWNER: &str = "owner@rig.test";
    const QUIET: Duration = Duration::from_millis(150);

    fn home() -> State {
        presence::state(Some("Home"), false)
    }

    fn id(byte: u8) -> Uuid {
        Uuid::from_bytes([byte; 16])
    }

    /// A gateway whose component is connected while the avatar is in
    /// `Home`, after `set` had its way with it, and with the presence it
    /// sends on connecting read away.
    fn connected_after(set: impl FnOnce(&mut Gateway)) -> (Gateway, Receiver<Event>, Fake) {
        let mut fake = Fake::new();
        let config = XmppConfig {
            component: "bot.rig.test".into(),
            server: fake.address(),
            secret: Secret::new(SECRET),
            owners: vec![OWNER.into()],
        };
        let (events, incoming) = mpsc::channel();
        let settings = Settings {
            first_delay: Duration::from_millis(50),
            ..Settings::default()
        };
        let mut gateway = Gateway::new(&config, Port::new(events, Interface::Xmpp), testing::checks());
        set(&mut gateway);
        gateway.connect_with(settings);
        fake.accept();
        next(&mut gateway, &incoming, &home());
        assert!(gateway.is_connected());
        // The last of what is sent on connecting: the four named
        // addresses, and each group's after them.
        let last = gateway.wanted(&home());
        let last = presence::changes(None, &last).pop().unwrap().0;
        fake.expect(&format!("from='{last}@bot.rig.test' to='owner@rig.test'/>"));
        (gateway, incoming, fake)
    }

    fn connected() -> (Gateway, Receiver<Event>, Fake) {
        connected_after(|_| {})
    }

    fn next(gateway: &mut Gateway, incoming: &Receiver<Event>, state: &State) -> Option<Command> {
        match incoming.recv_timeout(Duration::from_secs(5)).expect("an event") {
            Event::Module { event, .. } => gateway.handle(*event.downcast::<XmppEvent>().expect("an XMPP event"), state),
            _ => panic!("not from the gateway"),
        }
    }

    /// The owner sends `body` to the address with this local part; what
    /// the gateway makes of it.
    fn owner_sends(gateway: &mut Gateway, incoming: &Receiver<Event>, fake: &mut Fake, to: &str, body: &str) -> Option<Command> {
        fake.send(&format!(
            "<message type='chat' id='m1' from='owner@rig.test/phone' to='{to}'><body>{}</body></message>",
            stanza::escape_text(body)
        ));
        next(gateway, incoming, &home())
    }

    fn chat(text: &str) -> Record {
        Record {
            channel: Log::Chat,
            time: 1_795_021_463,
            kind: "say".into(),
            avatar_name: "Jane Doe".into(),
            display_name: String::new(),
            object_name: String::new(),
            object_uuid: None,
            text: text.into(),
            avatar_uuid: Some(id(1)),
            offline: false,
        }
    }

    fn im(text: &str, time: u64) -> Record {
        Record {
            channel: Log::Im,
            kind: "im".into(),
            time,
            ..chat(text)
        }
    }

    fn collar(text: &str) -> Record {
        Record {
            channel: Log::Im,
            kind: "object".into(),
            avatar_name: String::new(),
            avatar_uuid: None,
            object_name: "Collar".into(),
            object_uuid: Some(id(0xC0)),
            ..chat(text)
        }
    }

    fn menu(number: u64) -> Dialog {
        Dialog {
            number,
            object: id(0x51),
            object_name: "Vendor".into(),
            owner: Owner::Avatar("Jane Doe".into()),
            owner_id: Some(id(1)),
            text: "Pick a colour".into(),
            channel: -7700,
            kind: DialogKind::Buttons(vec!["Red".into(), "Green".into(), "Blue".into()]),
        }
    }

    fn said(group: Uuid, name: &str, text: &str) -> GroupMessage {
        GroupMessage {
            time: 1_795_021_463,
            kind: GroupKind::Chat,
            group,
            group_name: name.into(),
            avatar: Some(id(1)),
            avatar_name: "Jane Doe".into(),
            display_name: "Janey".into(),
            subject: String::new(),
            attachment: String::new(),
            text: text.into(),
            offline: false,
        }
    }

    #[test]
    fn what_is_sent_on_connecting() {
        let mut fake = Fake::new();
        let config = XmppConfig {
            component: "bot.rig.test".into(),
            server: fake.address(),
            secret: Secret::new(SECRET),
            owners: vec![OWNER.into()],
        };
        let (events, incoming) = mpsc::channel();
        let mut gateway = Gateway::start_with(&config, Port::new(events, Interface::Xmpp), Settings::default());
        fake.accept();
        next(&mut gateway, &incoming, &home());
        assert_eq!(
            fake.rest(QUIET),
            "<presence from='$control@bot.rig.test' to='owner@rig.test'><status>Home</status></presence>\
             <presence from='$local@bot.rig.test' to='owner@rig.test'/>\
             <presence from='$dialogs@bot.rig.test' to='owner@rig.test'/>\
             <presence type='unavailable' from='$objects@bot.rig.test' to='owner@rig.test'/>"
        );
    }

    #[test]
    fn adding_the_bot() {
        let (mut gateway, incoming, mut fake) = connected();
        let home = home();
        fake.send("<presence type='subscribe' from='owner@rig.test' to='$control@bot.rig.test'/>");
        assert!(next(&mut gateway, &incoming, &home).is_none());
        assert_eq!(
            fake.expect("/>"),
            "<presence type='subscribed' from='$control@bot.rig.test' to='owner@rig.test'/>"
        );
        assert_eq!(
            fake.expect("</presence>"),
            "<presence from='$control@bot.rig.test' to='owner@rig.test'><status>Home</status></presence>"
        );
        fake.send("<presence type='subscribe' from='owner@rig.test' to='$Local@bot.rig.test'/>");
        next(&mut gateway, &incoming, &home);
        fake.expect("type='subscribed'");
        assert_eq!(fake.expect("/>"), "from='$local@bot.rig.test' to='owner@rig.test'/>");
        assert_eq!(fake.expect("/>"), "<presence from='$local@bot.rig.test' to='owner@rig.test'/>");
        // Probes are answered from the same state.
        fake.send("<presence type='probe' from='owner@rig.test' to='$control@bot.rig.test'/>");
        next(&mut gateway, &incoming, &home);
        assert!(fake.expect("</presence>").contains("<status>Home</status>"));
        fake.send("<presence type='probe' from='owner@rig.test' to='$dialogs@bot.rig.test'/>");
        next(&mut gateway, &incoming, &home);
        assert_eq!(fake.expect("/>"), "<presence from='$dialogs@bot.rig.test' to='owner@rig.test'/>");
        // The bare domain, avatars, objects, a channel that is off and
        // what is nobody's are offline; any of them can be subscribed to.
        gateway.switch(false, &[Channel::Dialogs]);
        for local in [
            "",
            "jane.doe@",
            "obj$c0c0c0c0-c0c0-c0c0-c0c0-c0c0c0c0c0c0@",
            "$dialogs@",
            "$objects@",
            "$friends@",
            "local@",
        ] {
            fake.send(&format!("<presence type='probe' from='owner@rig.test' to='{local}bot.rig.test'/>"));
            next(&mut gateway, &incoming, &home);
            assert_eq!(
                fake.expect("/>"),
                format!("<presence type='unavailable' from='{local}bot.rig.test' to='owner@rig.test'/>")
            );
        }
        fake.send("<presence type='subscribe' from='owner@rig.test' to='bot.rig.test'/>");
        next(&mut gateway, &incoming, &home);
        assert_eq!(
            fake.rest(QUIET),
            "<presence type='subscribed' from='bot.rig.test' to='owner@rig.test'/>\
             <presence type='unavailable' from='bot.rig.test' to='owner@rig.test'/>"
        );
        fake.send("<presence type='unsubscribe' from='owner@rig.test' to='$control@bot.rig.test'/>");
        next(&mut gateway, &incoming, &home);
        assert_eq!(
            fake.expect("/>"),
            "<presence type='unsubscribed' from='$control@bot.rig.test' to='owner@rig.test'/>"
        );
        // Strangers' probes are not answered.
        fake.send("<presence type='probe' from='x@elsewhere.org' to='$control@bot.rig.test'/>");
        next(&mut gateway, &incoming, &home);
        assert_eq!(fake.rest(QUIET), "");
    }

    #[test]
    fn teleport_and_grid_lost() {
        let (mut gateway, _incoming, mut fake) = connected();
        gateway.update_presence(&home());
        assert_eq!(fake.rest(Duration::from_millis(100)), "", "nothing changed");
        gateway.update_presence(&presence::state(Some("Away"), false));
        assert_eq!(
            fake.rest(QUIET),
            "<presence from='$control@bot.rig.test' to='owner@rig.test'><status>Away</status></presence>"
        );
        gateway.update_presence(&presence::state(None, false));
        assert_eq!(
            fake.rest(QUIET),
            "<presence from='$control@bot.rig.test' to='owner@rig.test'><show>away</show><status>not in a region</status></presence>\
             <presence type='unavailable' from='$local@bot.rig.test' to='owner@rig.test'/>"
        );
    }

    #[test]
    fn stopping_sends_every_address_offline_once() {
        let (mut gateway, _incoming, mut fake) = connected_after(|gateway| {
            gateway.switch(true, &[Channel::Groups]);
            gateway.set_groups(&[(id(0x61), "Builders".into())]);
        });
        gateway.stop();
        let written = fake.rest(QUIET);
        for local in ["$control", "$local", "$dialogs", "$objects", "group$builders"] {
            let gone = format!("<presence type='unavailable' from='{local}@bot.rig.test' to='owner@rig.test'/>");
            assert_eq!(written.matches(&gone).count(), 1, "{local}: {written}");
        }
    }

    #[test]
    fn messages_wait_while_disconnected_and_go_out_with_their_time() {
        let (mut gateway, incoming, mut fake) = connected();
        let home = home();
        // The server goes away.
        fake.send("</stream:stream>");
        next(&mut gateway, &incoming, &home);
        assert!(!gateway.is_connected());
        gateway.record(&im("one", 1_795_021_463), Instant::now());
        gateway.record(&im("two", 1_795_021_493), Instant::now());
        // And comes back.
        fake.accept();
        next(&mut gateway, &incoming, &home);
        let written = fake.expect("<body>two</body>");
        let presence = written.find("<status>Home</status>").unwrap();
        let one = written.find("<body>one</body><nick xmlns='http://jabber.org/protocol/nick'>Jane Doe</nick><delay xmlns='urn:xmpp:delay' from='bot.rig.test' stamp='2026-11-18T17:04:23Z'/>").unwrap();
        assert!(presence < one, "{written}");
        assert!(fake.expect("</message>").contains("stamp='2026-11-18T17:04:53Z'"));
    }

    #[test]
    fn a_dialog_during_an_outage_waits_with_its_time() {
        let (mut gateway, incoming, mut fake) = connected_after(|gateway| {
            gateway.switch(true, &[Channel::Dialogs]);
        });
        fake.send("</stream:stream>");
        next(&mut gateway, &incoming, &home());
        let before = epoch_now();
        gateway.dialog_began(&menu(6));
        fake.accept();
        next(&mut gateway, &incoming, &home());
        let written = fake.expect("</message>");
        assert!(
            written.contains("from='$dialogs@bot.rig.test' to='owner@rig.test'><body>#6 Vendor, owned by Jane Doe\nPick a colour\n1. Red\n2. Green\n3. Blue</body><delay xmlns='urn:xmpp:delay'"),
            "{written}"
        );
        let stamp = russel_protocol::log::format_timestamp(before);
        assert!(written.contains(&stamp[..16]), "{written}");
    }

    #[test]
    fn error_conditions_follow_the_commands_answers() {
        assert_eq!(condition("the grid knows no avatar named \"no.body\""), Condition::ItemNotFound);
        assert_eq!(
            condition("\"x y z\" is not an avatar name (`First Last`, ...) or a UUID"),
            Condition::ItemNotFound
        );
        assert_eq!(condition("there is no text to send"), Condition::NotAcceptable);
        assert_eq!(
            condition("the text is 2000 bytes long; the limit is 1023"),
            Condition::NotAcceptable
        );
        assert_eq!(condition("not connected to a region"), Condition::ServiceUnavailable);
        // A group's address that names no group of the avatar's.
        for naming in [
            russel_core::groups::Naming::NoName("dancers".into()),
            russel_core::groups::Naming::NotIn(id(0x62)),
        ] {
            assert_eq!(condition(&naming.to_string()), Condition::ItemNotFound, "{naming}");
        }
    }

    #[test]
    fn switching_answers_with_the_states_and_logs_what_changed() {
        let (events, _incoming) = mpsc::channel();
        let config = XmppConfig {
            component: "bot.rig.test".into(),
            server: "127.0.0.1:1".into(),
            secret: Secret::new(SECRET),
            owners: vec![OWNER.into()],
        };
        let mut gateway = Gateway::new(&config, Port::new(events, Interface::Xmpp), testing::checks());
        gateway.switch(false, &[Channel::Dialogs]);
        // Group channels switched on.
        let switched = gateway.switch(true, &[Channel::Groups]);
        assert_eq!(switched.answer, "groups is on");
        assert_eq!(switched.log, ["xmpp: the channel `groups` is on"]);
        assert!(!switched.dialogs_on);
        // Already on: the state, and no line.
        let again = gateway.switch(true, &[Channel::Control]);
        assert_eq!(again.answer, "control is on");
        assert_eq!(again.log, [] as [&str; 0]);
        // Several channels, one of them the dialogs.
        let several = gateway.switch(true, &[Channel::Dialogs, Channel::Groups, Channel::Dialogs]);
        assert_eq!(several.answer, "dialogs is on, groups is on");
        assert_eq!(several.log, ["xmpp: the channel `dialogs` is on"]);
        assert!(several.dialogs_on);
        let off = gateway.switch(false, &[Channel::Local, Channel::Dialogs]);
        assert_eq!(off.answer, "local is off, dialogs is off");
        assert_eq!(off.log.len(), 2);
        assert!(!off.dialogs_on);
        // The objects mode: set, and set again; the channel is as it was.
        gateway.switch(false, &[Channel::Objects]);
        let mode = gateway.set_mode(ObjectsMode::Separate);
        assert_eq!(mode.answer, "the objects mode is separate");
        assert_eq!(mode.log, ["xmpp: the objects mode is `separate`"]);
        let same = gateway.set_mode(ObjectsMode::Separate);
        assert_eq!(same.answer, "the objects mode is separate");
        assert_eq!(same.log, [] as [&str; 0]);
        assert!(!gateway.channels().is_on(Channel::Objects));
        assert_eq!(gateway.channels().mode, ObjectsMode::Separate);
    }

    #[test]
    fn status_lists_the_channels_and_the_groups() {
        let (mut gateway, _incoming, _fake) = connected();
        // Fresh start, groups not known.
        assert_eq!(
            gateway.status(),
            "connected: yes\n\
             control: on $control@bot.rig.test\n\
             local: on $local@bot.rig.test\n\
             dialogs: on $dialogs@bot.rig.test\n\
             objects: on local\n\
             groups: off"
        );
        // The groups are listed whether their channel is on or off.
        gateway.set_groups(&[(id(0x61), "Builders".into()), (id(0x62), "Night Owls".into())]);
        let groups = "group$builders@bot.rig.test\tBuilders\ngroup$night\\20owls@bot.rig.test\tNight Owls";
        assert!(
            gateway.status().ends_with(&format!("groups: off\n{groups}")),
            "{}",
            gateway.status()
        );
        gateway.switch(true, &[Channel::Groups]);
        gateway.set_mode(ObjectsMode::Channel);
        let status = gateway.status();
        assert!(status.ends_with(&format!("objects: on channel\ngroups: on\n{groups}")), "{status}");
        gateway.stop();
        assert!(gateway.status().starts_with("connected: no\n"));
    }

    #[test]
    fn a_channel_that_is_off() {
        let (mut gateway, incoming, mut fake) = connected();
        // Switched off: offline.
        gateway.switch(false, &[Channel::Local]);
        gateway.update_presence(&home());
        assert_eq!(
            fake.rest(QUIET),
            "<presence type='unavailable' from='$local@bot.rig.test' to='owner@rig.test'/>"
        );
        // What is heard meanwhile is not sent.
        gateway.record(&chat("hi all"), Instant::now());
        assert_eq!(fake.rest(QUIET), "");
        // A message to it is refused, with how to switch it on.
        assert!(owner_sends(&mut gateway, &incoming, &mut fake, "$local@bot.rig.test", "hello").is_none());
        let error = fake.expect("</message>");
        assert!(
            error.starts_with("<message type='error' from='$local@bot.rig.test' to='owner@rig.test/phone' id='m1'>")
                && error.contains("<service-unavailable")
                && error.contains("`local`")
                && error.contains("`xmpp enable local`"),
            "{error}"
        );
        // Switched on again: online, and what was heard is not made up for.
        gateway.switch(true, &[Channel::Local]);
        gateway.update_presence(&home());
        assert_eq!(fake.rest(QUIET), "<presence from='$local@bot.rig.test' to='owner@rig.test'/>");
        gateway.record(&chat("still there?"), Instant::now());
        assert!(fake.expect("</message>").contains("<body>Jane Doe: still there?</body>"));
        // Control switched off: no command is taken.
        gateway.switch(false, &[Channel::Control]);
        assert!(owner_sends(&mut gateway, &incoming, &mut fake, "$control@bot.rig.test", "status").is_none());
        let error = fake.expect("</message>");
        assert!(error.contains("type='error'") && error.contains("`xmpp enable control`"), "{error}");
    }

    #[test]
    fn a_line_heard_during_an_outage_while_local_was_on_is_delivered() {
        let (mut gateway, incoming, mut fake) = connected();
        fake.send("</stream:stream>");
        next(&mut gateway, &incoming, &home());
        gateway.record(&chat("kept"), Instant::now());
        // Off: not kept.
        gateway.switch(false, &[Channel::Local]);
        gateway.record(&chat("dropped"), Instant::now());
        gateway.switch(true, &[Channel::Local]);
        fake.accept();
        next(&mut gateway, &incoming, &home());
        let written = fake.rest(QUIET);
        assert!(written.contains("<body>Jane Doe: kept</body>"), "{written}");
        assert!(!written.contains("dropped"), "{written}");
    }

    #[test]
    fn instant_messages_with_every_channel_off() {
        let (mut gateway, incoming, mut fake) = connected();
        gateway.switch(false, &Channel::ALL);
        gateway.update_presence(&home());
        fake.rest(QUIET);
        gateway.record(&im("hello", 1_795_021_463), Instant::now());
        assert!(fake
            .expect("</message>")
            .starts_with("<message type='chat' from='jane.doe@bot.rig.test'"));
        // The grid's own, from the bare domain.
        let grid = Record {
            avatar_name: "Second Life".into(),
            avatar_uuid: None,
            ..im("Your object has been returned", 1_795_021_463)
        };
        gateway.record(&grid, Instant::now());
        assert_eq!(
            fake.expect("</message>"),
            "<message type='chat' from='bot.rig.test' to='owner@rig.test'><body>Second Life: Your object has been returned</body></message>"
        );
        // And an owner's reply is a request.
        let command = owner_sends(&mut gateway, &incoming, &mut fake, "jane.doe@bot.rig.test", "see you").unwrap();
        assert_eq!(
            command.request,
            Request::Im {
                to: id(1).to_string(),
                text: "see you".into(),
                kind: ImType::Default,
            }
        );
    }

    #[test]
    fn addresses_that_take_no_message() {
        let (mut gateway, incoming, mut fake) = connected();
        let mut refused = |to: &str, body: &str| {
            assert!(owner_sends(&mut gateway, &incoming, &mut fake, to, body).is_none(), "{to}");
            fake.expect("</message>")
        };
        // Command sent to the bare domain.
        let error = refused("bot.rig.test", "status");
        assert!(
            error.starts_with("<message type='error' from='bot.rig.test' to='owner@rig.test/phone' id='m1'>")
                && error.contains("$control@bot.rig.test"),
            "{error}"
        );
        // Message to the old local chat address.
        let error = refused("local@bot.rig.test", "hello");
        assert!(
            error.contains("<item-not-found") && error.contains("$local@bot.rig.test"),
            "{error}"
        );
        // No such channel.
        for to in ["$friends@bot.rig.test", "x$y@bot.rig.test", "group$@bot.rig.test"] {
            let error = refused(to, "hello");
            assert!(error.contains("<item-not-found") && error.contains(to), "{error}");
        }
    }

    #[test]
    fn objects_take_no_message_whatever_is_on() {
        let (mut gateway, incoming, mut fake) = connected();
        let object = format!("obj${}@bot.rig.test", id(0xC0));
        for mode in ObjectsMode::ALL {
            for on in [true, false] {
                gateway.set_mode(mode);
                gateway.switch(on, &[Channel::Objects]);
                for to in [object.as_str(), "$objects@bot.rig.test"] {
                    assert!(owner_sends(&mut gateway, &incoming, &mut fake, to, "hi").is_none());
                    let error = fake.expect("</message>");
                    assert!(
                        error.contains("<feature-not-implemented") && error.contains("objects cannot receive instant messages"),
                        "{to}: {error}"
                    );
                }
            }
        }
    }

    #[test]
    fn object_instant_messages_go_where_the_mode_says() {
        let (mut gateway, _incoming, mut fake) = connected();
        let now = Instant::now();
        // The mode the bot starts in: merged into local chat.
        gateway.record(&collar("locked"), now);
        assert_eq!(
            fake.expect("</message>"),
            "<message type='chat' from='$local@bot.rig.test' to='owner@rig.test'><body>Collar [im]: locked</body></message>"
        );
        // ... and only while local chat is on.
        gateway.switch(false, &[Channel::Local]);
        gateway.update_presence(&home());
        gateway.record(&collar("unseen"), now);
        assert_eq!(
            fake.rest(QUIET),
            "<presence type='unavailable' from='$local@bot.rig.test' to='owner@rig.test'/>"
        );
        // One channel for all objects, whether or not local chat is on;
        // it shows as online in this mode only.
        gateway.set_mode(ObjectsMode::Channel);
        gateway.update_presence(&home());
        assert_eq!(fake.rest(QUIET), "<presence from='$objects@bot.rig.test' to='owner@rig.test'/>");
        gateway.record(&collar("locked"), now);
        let vendor = Record {
            object_name: "Vendor".into(),
            object_uuid: Some(id(0x51)),
            ..collar("sold")
        };
        gateway.record(&vendor, now);
        assert_eq!(
            fake.rest(QUIET),
            "<message type='chat' from='$objects@bot.rig.test' to='owner@rig.test'><body>Collar: locked</body></message>\
             <message type='chat' from='$objects@bot.rig.test' to='owner@rig.test'><body>Vendor: sold</body></message>"
        );
        // An address for each object.
        gateway.set_mode(ObjectsMode::Separate);
        gateway.update_presence(&home());
        assert_eq!(
            fake.rest(QUIET),
            "<presence type='unavailable' from='$objects@bot.rig.test' to='owner@rig.test'/>"
        );
        gateway.record(&collar("unlocked"), now);
        assert_eq!(
            fake.expect("</message>"),
            format!(
                "<message type='chat' from='obj${}@bot.rig.test' to='owner@rig.test'><body>unlocked</body>\
                 <nick xmlns='http://jabber.org/protocol/nick'>Collar</nick></message>",
                id(0xC0)
            )
        );
        // Without a UUID: as the mode `channel` sends it.
        let unnamed = Record {
            object_uuid: None,
            ..collar("locked")
        };
        gateway.record(&unnamed, now);
        assert!(fake
            .expect("</message>")
            .starts_with("<message type='chat' from='$objects@bot.rig.test' to='owner@rig.test'><body>Collar: locked</body>"));
        // A stored one carries its time.
        let stored = Record {
            offline: true,
            ..collar("while you were away")
        };
        gateway.record(&stored, now);
        assert!(fake.expect("</message>").contains("stamp='2026-11-18T17:04:23Z'"));
        // Object messages switched off: nothing, in any mode; what objects
        // say in local chat is another matter.
        gateway.switch(false, &[Channel::Objects]);
        gateway.switch(true, &[Channel::Local]);
        gateway.update_presence(&home());
        fake.rest(QUIET);
        for mode in ObjectsMode::ALL {
            gateway.set_mode(mode);
            gateway.record(&collar("locked"), now);
        }
        let ready = Record {
            channel: Log::Chat,
            kind: "owner".into(),
            ..collar("ready")
        };
        gateway.record(&ready, now);
        let written = fake.rest(QUIET);
        assert!(written.ends_with("<body>Collar [owner]: ready</body></message>"), "{written}");
        assert!(!written.contains("locked"), "{written}");
    }

    #[test]
    fn dialogs_are_sent_and_their_closings_reported() {
        let (mut gateway, _incoming, mut fake) = connected_after(|gateway| {
            gateway.switch(false, &[Channel::Dialogs]);
        });
        // Channel off: nothing.
        gateway.dialog_began(&menu(4));
        gateway.dialog_closed(&menu(4), &Closing::Ignored);
        assert_eq!(fake.rest(QUIET), "");
        gateway.switch(true, &[Channel::Dialogs]);
        gateway.update_presence(&home());
        assert_eq!(fake.rest(QUIET), "<presence from='$dialogs@bot.rig.test' to='owner@rig.test'/>");
        gateway.dialog_began(&menu(6));
        assert_eq!(
            fake.expect("</message>"),
            "<message type='chat' from='$dialogs@bot.rig.test' to='owner@rig.test'>\
             <body>#6 Vendor, owned by Jane Doe\nPick a colour\n1. Red\n2. Green\n3. Blue</body></message>"
        );
        gateway.dialog_closed(&menu(6), &Closing::Answered("Green".into()));
        assert_eq!(
            fake.expect("</message>"),
            "<message type='chat' from='$dialogs@bot.rig.test' to='owner@rig.test'><body>#6 Vendor: answered with \"Green\"</body></message>"
        );
        gateway.dialog_closed(&menu(7), &Closing::Ignored);
        assert!(fake.expect("</message>").contains("<body>#7 Vendor: ignored</body>"));
    }

    #[test]
    fn answers_on_the_dialogs_channel() {
        let (mut gateway, incoming, mut fake) = connected_after(|gateway| {
            gateway.switch(true, &[Channel::Dialogs]);
        });
        let to = "$dialogs@bot.rig.test";
        // A button's number, for the dialog read last.
        let command = owner_sends(&mut gateway, &incoming, &mut fake, to, "2").unwrap();
        assert_eq!(
            command.request,
            Request::Dialog(DialogRequest::Reply {
                which: "last".into(),
                reply: Reply::Button(2)
            })
        );
        // Carried out: no answer of its own.
        command.reply.send(Response::Ok(Some("answered dialog 6".into()))).unwrap();
        gateway.waited(command.waiting);
        assert_eq!(fake.rest(QUIET), "");
        // Refused by the command: a message with the reason, to the
        // sender.
        let command = owner_sends(&mut gateway, &incoming, &mut fake, to, "6:.Red").unwrap();
        assert_eq!(
            command.request,
            Request::Dialog(DialogRequest::Reply {
                which: "6".into(),
                reply: Reply::Text("Red".into())
            })
        );
        command.reply.send(Response::Error("dialog 6 was answered".into())).unwrap();
        gateway.waited(command.waiting);
        assert_eq!(
            fake.expect("</message>"),
            "<message type='chat' from='$dialogs@bot.rig.test' to='owner@rig.test/phone'><body>error: dialog 6 was answered</body></message>"
        );
        let command = owner_sends(&mut gateway, &incoming, &mut fake, to, "0").unwrap();
        assert_eq!(command.request, Request::Dialog(DialogRequest::Ignore("last".into())));
        // Not an answer: refused with the forms, and nothing for the bot.
        assert!(owner_sends(&mut gateway, &incoming, &mut fake, to, "Green").is_none());
        let refusal = fake.expect("</message>");
        assert!(
            refusal.starts_with("<message type='chat' from='$dialogs@bot.rig.test' to='owner@rig.test/phone'><body>error: ")
                && refusal.contains("a dot and a button's label"),
            "{refusal}"
        );
        // A stranger answers nothing.
        fake.send("<message type='chat' id='s1' from='someone@elsewhere.org/x' to='$dialogs@bot.rig.test'><body>1</body></message>");
        assert!(next(&mut gateway, &incoming, &home()).is_none());
        assert!(fake.expect("</message>").contains("<forbidden"));
    }

    #[test]
    fn group_addresses_come_and_go_with_the_groups() {
        let (mut gateway, _incoming, mut fake) = connected_after(|gateway| {
            gateway.switch(true, &[Channel::Groups]);
        });
        let online = |local: &str| format!("<presence from='{local}@bot.rig.test' to='owner@rig.test'/>");
        let offline = |local: &str| format!("<presence type='unavailable' from='{local}@bot.rig.test' to='owner@rig.test'/>");
        // The grid tells the groups; then the avatar joins one.
        gateway.set_groups(&[(id(0x61), "Builders".into())]);
        gateway.update_presence(&home());
        assert_eq!(fake.rest(QUIET), online("group$builders"));
        gateway.set_groups(&[(id(0x61), "Builders".into()), (id(0x62), "Dancers".into())]);
        gateway.update_presence(&home());
        assert_eq!(fake.rest(QUIET), online("group$dancers"));
        // Group left.
        gateway.set_groups(&[(id(0x61), "Builders".into())]);
        gateway.update_presence(&home());
        assert_eq!(fake.rest(QUIET), offline("group$dancers"));
        // A second group of the name: both by their UUIDs, and the name's
        // address is nobody's.
        gateway.set_groups(&[(id(0x61), "Builders".into()), (id(0x63), "builders".into())]);
        gateway.update_presence(&home());
        let written = fake.rest(QUIET);
        for sent in [
            online(&format!("group${}", id(0x61))),
            online(&format!("group${}", id(0x63))),
            offline("group$builders"),
        ] {
            assert!(written.contains(&sent), "{sent}: {written}");
        }
        // One of the two is left: the name again.
        gateway.set_groups(&[(id(0x63), "builders".into())]);
        gateway.update_presence(&home());
        let written = fake.rest(QUIET);
        for sent in [
            online("group$builders"),
            offline(&format!("group${}", id(0x61))),
            offline(&format!("group${}", id(0x63))),
        ] {
            assert!(written.contains(&sent), "{sent}: {written}");
        }
        // The avatar between two regions: local chat goes offline, and a
        // group the avatar is still in stays online.
        gateway.update_presence(&presence::state(None, false));
        let written = fake.rest(QUIET);
        assert!(written.contains(&offline("$local")) && !written.contains("group$"), "{written}");
        // Grid lost: the groups are forgotten, and their addresses go
        // offline.
        gateway.set_groups(&[]);
        gateway.update_presence(&presence::state(None, false));
        assert_eq!(fake.rest(QUIET), offline("group$builders"));
        gateway.set_groups(&[(id(0x63), "builders".into())]);
        // The group channels switched off and on.
        gateway.update_presence(&home());
        fake.rest(QUIET);
        gateway.switch(false, &[Channel::Groups]);
        gateway.update_presence(&home());
        assert_eq!(fake.rest(QUIET), offline("group$builders"));
        gateway.switch(true, &[Channel::Groups]);
        gateway.update_presence(&home());
        assert_eq!(fake.rest(QUIET), online("group$builders"));
    }

    #[test]
    fn group_messages_come_from_the_groups_address() {
        let (mut gateway, _incoming, mut fake) = connected();
        gateway.set_groups(&[(id(0x61), "Builders".into())]);
        // Channel off: nothing.
        gateway.group_message(&said(id(0x61), "Builders", "unseen"));
        assert_eq!(fake.rest(QUIET), "");
        gateway.switch(true, &[Channel::Groups]);
        gateway.update_presence(&home());
        fake.rest(QUIET);
        gateway.group_message(&said(id(0x61), "Builders", "anyone around?"));
        assert_eq!(
            fake.expect("</message>"),
            "<message type='chat' from='group$builders@bot.rig.test' to='owner@rig.test'><body>Janey (Jane Doe): anyone around?</body>\
             <nick xmlns='http://jabber.org/protocol/nick'>Builders</nick></message>"
        );
        // A line the bot said.
        let own = GroupMessage {
            kind: GroupKind::ChatOut,
            avatar_name: "Russel Bot".into(),
            display_name: String::new(),
            ..said(id(0x61), "Builders", "see you at eight")
        };
        gateway.group_message(&own);
        assert!(fake.expect("</message>").contains("<body>Russel Bot: see you at eight</body>"));
        // A stored notice carries the time it was sent.
        let notice = GroupMessage {
            kind: GroupKind::Notice,
            subject: "Meeting".into(),
            offline: true,
            ..said(id(0x61), "Builders", "Tonight at eight")
        };
        gateway.group_message(&notice);
        let written = fake.expect("</message>");
        assert!(
            written.contains("<body>[notice] Janey (Jane Doe): Meeting\nTonight at eight</body>")
                && written.contains("stamp='2026-11-18T17:04:23Z'"),
            "{written}"
        );
        // A group the bot does not know as the avatar's: by its UUID, with
        // the name the message was recorded with.
        gateway.group_message(&said(id(0x77), "Dancers", "hello"));
        let written = fake.expect("</message>");
        assert!(
            written.starts_with(&format!("<message type='chat' from='group${}@bot.rig.test'", id(0x77)))
                && written.contains("<nick xmlns='http://jabber.org/protocol/nick'>Dancers</nick>"),
            "{written}"
        );
    }

    #[test]
    fn speaking_in_a_group() {
        let (mut gateway, incoming, mut fake) = connected_after(|gateway| {
            gateway.switch(true, &[Channel::Groups]);
            gateway.set_groups(&[(id(0x61), "Builders".into()), (id(0x62), "Night Owls".into())]);
        });
        let spoken = |group: &str, text: &str| {
            Request::Group(GroupRequest::Chat {
                group: group.into(),
                text: text.into(),
            })
        };
        let command = owner_sends(
            &mut gateway,
            &incoming,
            &mut fake,
            "group$builders@bot.rig.test",
            "see you at eight",
        )
        .unwrap();
        assert_eq!(command.request, spoken("builders", "see you at eight"));
        // Said: nothing is answered.
        command.reply.send(Response::Ok(Some("said in Builders".into()))).unwrap();
        gateway.waited(command.waiting);
        assert_eq!(fake.rest(QUIET), "");
        // Name with a space, in any letter case; by UUID.
        let command = owner_sends(&mut gateway, &incoming, &mut fake, "Group$Night\\20Owls@bot.rig.test", "hello").unwrap();
        assert_eq!(command.request, spoken("night owls", "hello"));
        let by_id = format!("group${}@bot.rig.test", id(0x62));
        let command = owner_sends(&mut gateway, &incoming, &mut fake, &by_id, "hi").unwrap();
        assert_eq!(command.request, spoken(&id(0x62).to_string(), "hi"));
        // A group the avatar is not in: the command's error comes back as
        // an error stanza.
        let command = owner_sends(&mut gateway, &incoming, &mut fake, "group$dancers@bot.rig.test", "hi").unwrap();
        assert_eq!(command.request, spoken("dancers", "hi"));
        command
            .reply
            .send(Response::Error("the avatar is in no group named \"dancers\"".into()))
            .unwrap();
        gateway.waited(command.waiting);
        let error = fake.expect("</message>");
        assert!(
            error.starts_with("<message type='error' from='group$dancers@bot.rig.test' to='owner@rig.test/phone' id='m1'>")
                && error.contains("\"dancers\""),
            "{error}"
        );
        // A chat state without a body: nothing.
        fake.send("<message type='chat' from='owner@rig.test/phone' to='group$builders@bot.rig.test'><composing xmlns='http://jabber.org/protocol/chatstates'/></message>");
        assert!(next(&mut gateway, &incoming, &home()).is_none());
        assert_eq!(fake.rest(QUIET), "");
        // The group channels off: refused before anything is asked of the
        // bot.
        gateway.switch(false, &[Channel::Groups]);
        assert!(owner_sends(&mut gateway, &incoming, &mut fake, "group$builders@bot.rig.test", "hi").is_none());
        let error = fake.rest(QUIET);
        assert!(error.contains("`xmpp enable groups`"), "{error}");
    }

    #[test]
    fn a_command_is_answered_after_control_was_switched_off() {
        let (mut gateway, incoming, mut fake) = connected();
        let command = owner_sends(&mut gateway, &incoming, &mut fake, "$control@bot.rig.test", "tp 128 128 25 Home").unwrap();
        gateway.waited(command.waiting);
        assert_eq!(gateway.waiting(), 1);
        gateway.switch(false, &[Channel::Control]);
        gateway.update_presence(&home());
        assert_eq!(
            fake.rest(QUIET),
            "<presence type='unavailable' from='$control@bot.rig.test' to='owner@rig.test'/>"
        );
        command.reply.send(Response::Ok(Some("arrived in Home".into()))).unwrap();
        next(&mut gateway, &incoming, &home());
        assert_eq!(
            fake.expect("</message>"),
            "<message type='chat' from='$control@bot.rig.test' to='owner@rig.test/phone'><body>arrived in Home</body></message>"
        );
    }

    // ------------------------------------------------------ as a module

    /// What the bot shows a module.
    struct Shown {
        region: Option<&'static str>,
        dialogs: Vec<Dialog>,
    }

    impl View for Shown {
        fn region(&self) -> Option<&str> {
            self.region
        }

        fn stopping(&self) -> bool {
            false
        }

        fn status(&self, _via: Interface) -> String {
            String::new()
        }

        fn dialogs_waiting(&self) -> Vec<Dialog> {
            self.dialogs.clone()
        }
    }

    const AT_HOME: Shown = Shown {
        region: Some("Home"),
        dialogs: Vec::new(),
    };

    /// Hands the gateway its next event as the main loop does: through
    /// the module's interface.
    fn next_as_module(gateway: &mut Gateway, incoming: &Receiver<Event>, view: &dyn View) -> Option<Asked> {
        match incoming.recv_timeout(Duration::from_secs(5)).expect("an event") {
            Event::Module { from, event } => {
                assert_eq!(from, Interface::Xmpp);
                Module::event(gateway, event, view)
            }
            _ => panic!("not from the gateway"),
        }
    }

    #[test]
    fn a_module_hands_an_owners_command_to_the_bot_and_sends_its_answer() {
        let (mut gateway, incoming, mut fake) = connected();
        fake.send("<message type='chat' id='m1' from='owner@rig.test/phone' to='$control@bot.rig.test'><body>status</body></message>");
        let asked = next_as_module(&mut gateway, &incoming, &AT_HOME).expect("a request");
        assert_eq!(asked.request, Request::Status);
        // The owner's own, and what it does to a dialog is told at once.
        assert!(!asked.own && asked.at_once);
        // Answered before the bot says that it has dealt with it.
        asked.reply.send(Response::Ok(Some("all is well".into()))).unwrap();
        gateway.answered();
        let answer = fake.expect("</message>");
        assert!(
            answer.contains("from='$control@bot.rig.test'") && answer.contains("all is well"),
            "{answer}"
        );
        // Told twice, it has nothing more to send.
        gateway.answered();
        assert_eq!(fake.rest(QUIET), "");
    }

    #[test]
    fn a_module_drops_an_event_that_is_not_its_own() {
        let (mut gateway, _incoming, _fake) = connected();
        assert!(Module::event(&mut gateway, Box::new("not a stanza"), &AT_HOME).is_none());
    }

    #[test]
    fn a_module_answers_xmpp_commands_and_announces_the_dialogs_that_wait() {
        let (mut gateway, _incoming, mut fake) = connected_after(|gateway| {
            gateway.switch(false, &[Channel::Dialogs]);
        });
        let view = Shown {
            region: Some("Home"),
            dialogs: vec![menu(6)],
        };
        let status = gateway.xmpp(&XmppRequest::Status, &view).unwrap().unwrap();
        assert!(
            status.starts_with("connected: yes\n") && status.contains("\ndialogs: off "),
            "{status}"
        );
        // Switched on: the answer, the dialog that waited, and the
        // channel's presence, without a turn of the main loop.
        let on = XmppRequest::Switch {
            on: true,
            channels: vec![Channel::Dialogs],
        };
        assert_eq!(gateway.xmpp(&on, &view), Some(Ok("dialogs is on".to_string())));
        let sent = fake.expect("to='owner@rig.test'/>");
        assert!(sent.contains("<body>#6 Vendor, owned by Jane Doe\n"), "{sent}");
        assert!(sent.contains("<presence from='$dialogs@bot.rig.test'"), "{sent}");
        // The objects mode.
        let mode = XmppRequest::Objects(ObjectsMode::Separate);
        assert_eq!(gateway.xmpp(&mode, &view), Some(Ok("the objects mode is separate".to_string())));
    }

    #[test]
    fn a_module_is_told_of_dialogs_groups_and_records() {
        let (mut gateway, _incoming, mut fake) = connected_after(|gateway| {
            gateway.switch(true, &[Channel::Groups]);
        });
        gateway.changed(&Change::DialogBegan(&menu(4)));
        assert!(fake.expect("</message>").contains("<body>#4 Vendor, "));
        gateway.changed(&Change::DialogClosed(&menu(4), &Closing::Ignored));
        assert!(fake.expect("</message>").contains("from='$dialogs@bot.rig.test'"));
        // The groups: an address for each, seen with the next turn.
        gateway.changed(&Change::Groups(&[(id(0x61), "Builders".to_string())]));
        gateway.turn(&AT_HOME);
        assert!(fake
            .expect("to='owner@rig.test'/>")
            .contains("<presence from='group$builders@bot.rig.test'"));
        Module::group_message(&mut gateway, &said(id(0x61), "Builders", "hello all"));
        assert!(fake.expect("</message>").contains("hello all"));
        // What does not concern it is nothing to it.
        gateway.changed(&Change::Dialogs);
        gateway.changed(&Change::Requests);
        assert_eq!(fake.rest(QUIET), "");
        assert_eq!(gateway.interface(), Interface::Xmpp);
    }

    #[test]
    fn a_module_starts_and_stops_the_component() {
        let fake = Fake::new();
        let config = XmppConfig {
            component: "bot.rig.test".into(),
            server: fake.address(),
            secret: Secret::new(SECRET),
            owners: vec![OWNER.into()],
        };
        let (events, incoming) = mpsc::channel();
        let mut gateway = Gateway::new(&config, Port::new(events, Interface::Xmpp), testing::checks());
        let mut fake = fake;
        // Not connected before it is started.
        assert!(gateway.stop.is_none());
        Module::start(&mut gateway);
        fake.accept();
        assert!(next_as_module(&mut gateway, &incoming, &AT_HOME).is_none());
        assert!(gateway.is_connected());
        fake.expect("from='$objects@bot.rig.test' to='owner@rig.test'/>");
        // Stopped: every address goes offline.
        Module::stop(&mut gateway);
        let leaving = fake.expect("</stream:stream>");
        assert!(leaving.contains("type='unavailable'"), "{leaving}");
        assert!(!gateway.is_connected());
    }
}
