//! The handler that holds the auto-accept rules: which requests the bot
//! accepts without the operator. It answers `perms autoaccept`, `perms
//! revoke` and the rule lines of `perms status`, is handed every
//! `request` event, and accepts a request the rules cover with an
//! `accept` command it gives the bot. What it knows of a request are the
//! fields of the event: it never sees the request the bot keeps, and it
//! answers one in no other way than the operator can.

#[cfg(test)]
mod bot_tests;
#[cfg(test)]
mod tests;

use russel_core::commands::Origin;
use russel_core::config::Config;
use russel_core::control::{PermsRequest, Request, Response};
use russel_core::events::{self, Asked, Event, Owner, Sender};
use russel_core::handler::{Act, Handler, Job, Standing, View};
use russel_core::perms::{self, Entry, Kind, Rule, Rules};
use russel_protocol::names::full_name;
use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Instant;

/// The handler's name: what the operator log and a `moved` event of its
/// own commands name.
pub const NAME: &str = "autoaccept";

/// An `accept` command the handler has made up its mind to give, or has
/// given and not been answered: the command, and the request it accepts
/// as the operator log names it.
struct Accept<T> {
    described: String,
    command: T,
}

/// The handler that holds the auto-accept rules.
pub struct Accepter {
    rules: Rules,
    /// The commands to give the bot, in the order of their requests.
    queue: VecDeque<Accept<Request>>,
    /// The commands given, each with where its answer comes.
    given: Vec<Accept<Receiver<Response>>>,
    /// Lines for the operator log.
    log: Vec<String>,
}

/// Whether `entry` stands for the request of this event: a UUID for the
/// avatar that sent it, for the object that sent it and the avatar that
/// owns that object, for the group of an invitation and for the
/// experience of an experience request; a name for the avatar that sent
/// it, for the avatar that owns the object that sent it, and for the
/// inviter as an invitation names them. A group that owns an object, a
/// group's name, an experience's name and an owner the request only
/// claims stand for nothing.
pub fn stands_for(entry: &Entry, request: &events::Request) -> bool {
    match entry {
        Entry::Id(wanted) => {
            let sender = match &request.sender {
                Some(Sender::Avatar(avatar)) => avatar.uuid == *wanted,
                Some(Sender::Object(object)) => {
                    object.uuid == Some(*wanted) || matches!(&object.owner, Some(Owner::Avatar(owner)) if owner.uuid == *wanted)
                }
                Some(Sender::System(_)) | None => false,
            };
            let asked = match &request.asked {
                Asked::Group { group, .. } => group.uuid == *wanted,
                Asked::Experience { experience } => experience.uuid == *wanted,
                _ => false,
            };
            sender || asked
        }
        Entry::Name { key, .. } => {
            let name = match (&request.asked, &request.sender) {
                (Asked::Group { inviter_name, .. }, _) => Some(inviter_name.as_str()),
                (_, Some(Sender::Avatar(avatar))) => avatar.name.as_deref(),
                (_, Some(Sender::Object(object))) => match &object.owner {
                    Some(Owner::Avatar(owner)) => owner.name.as_deref(),
                    _ => None,
                },
                (_, Some(Sender::System(_)) | None) => None,
            };
            name.and_then(full_name).is_some_and(|name| name == *key)
        }
    }
}

/// Whether the rules auto-accept `kind` for the request of this event:
/// the kind's rule is `all` or one of its entries stands for the
/// request, and none of the kind's exceptions does.
pub fn covers(rules: &Rules, kind: Kind, request: &events::Request) -> bool {
    let wanted = match rules.rule(kind) {
        Rule::All => true,
        Rule::List(entries) => entries.iter().any(|entry| stands_for(entry, request)),
    };
    wanted && !rules.exceptions(kind).iter().any(|entry| stands_for(entry, request))
}

impl Accepter {
    /// The handler as the bot starts: with the rules of the config's
    /// `perms` table.
    pub fn from_config(config: &Config) -> Accepter {
        Accepter::new(config.perms.clone())
    }

    pub fn new(rules: Rules) -> Accepter {
        Accepter {
            rules,
            queue: VecDeque::new(),
            given: Vec::new(),
            log: Vec::new(),
        }
    }

    /// A request began to wait: when the rules accept it, the `accept`
    /// command that names it is queued; otherwise it is left to wait.
    fn handed(&mut self, request: &events::Request) {
        // An invitation that costs L$ is never accepted by the rules.
        // The bot's own line names the fee.
        if matches!(request.asked, Asked::Group { fee, .. } if fee != 0) {
            return;
        }
        // What RLV has the bot grant anyway, the rules are not asked
        // about.
        let granted: &[Kind] = match &request.asked {
            Asked::Script { granted } => granted,
            _ => &[],
        };
        let asked: Vec<Kind> = request.kinds.iter().copied().filter(|kind| !granted.contains(kind)).collect();
        // Every kind, or the request waits whole.
        if let Some(kind) = asked.iter().find(|kind| !covers(&self.rules, **kind, request)) {
            if asked.len() > 1 {
                let described = request.describe();
                self.log.push(format!("{NAME}: {described}: {kind} is not auto-accepted for it"));
            }
            return;
        }
        let (kind, who) = match &request.asked {
            // `accept group` names an invitation by its group.
            Asked::Group { group, .. } => ("group".to_string(), group.uuid.to_string()),
            _ => {
                let Some(kind) = request.kinds.first() else {
                    return;
                };
                (kind.name().to_string(), format!("#{}", request.number))
            }
        };
        self.queue.push_back(Accept {
            described: request.describe(),
            command: Request::Accept {
                kind,
                who: Some(who),
                pay: None,
            },
        });
    }

    /// Reads the answers that have come to the commands given, and says
    /// in the operator log what became of each request.
    fn take_answers(&mut self) {
        let mut waiting = Vec::new();
        for accept in std::mem::take(&mut self.given) {
            let described = &accept.described;
            match accept.command.try_recv() {
                Ok(Response::Ok(_)) => self.log.push(format!("{NAME}: {described}: accepted")),
                Ok(Response::Error(reason)) => self.log.push(format!("{NAME}: {described}: cannot be accepted now: {reason}")),
                Err(TryRecvError::Empty) => waiting.push(accept),
                Err(TryRecvError::Disconnected) => self.log.push(format!(
                    "{NAME}: {described}: cannot be accepted now: its `accept` was not answered"
                )),
            }
        }
        self.given = waiting;
    }

    /// `perms autoaccept` and `perms revoke`: one line for each `who`,
    /// saying what changed.
    fn change(&mut self, kind: &str, who: &[String], add: bool) -> Result<String, String> {
        let kind = Kind::parse(kind).ok_or_else(|| format!("`{kind}` is no kind of request; the kinds are {}", perms::KINDS))?;
        let is_all = |who: &String| who.trim().eq_ignore_ascii_case("all");
        let changes = match who {
            [] => return Err("say whom: `all`, or avatars' names and UUIDs".to_string()),
            [all] if is_all(all) => vec![match add {
                true => self.rules.autoaccept_all(kind),
                false => self.rules.revoke_all(kind),
            }],
            who if who.iter().any(is_all) => {
                return Err("`all` stands alone: it cannot be given together with a name or a UUID".to_string())
            }
            who => {
                // All of them are read before any of them changes a rule.
                let entries = who.iter().map(|who| Entry::parse(who)).collect::<Result<Vec<_>, _>>()?;
                let change = |entry| match add {
                    true => self.rules.autoaccept(kind, entry),
                    false => self.rules.revoke(kind, entry),
                };
                entries.into_iter().map(change).collect()
            }
        };
        let lines: Vec<String> = changes.into_iter().map(|change| change.line).collect();
        Ok(lines.join("\n"))
    }
}

impl Handler for Accepter {
    fn name(&self) -> &'static str {
        NAME
    }

    fn wants(&self, event: &str) -> bool {
        event.starts_with("request:")
    }

    fn fire(&mut self, event: &Event, _view: &dyn View, _now: Instant) {
        if let Event::Request(request) = event {
            self.handed(request);
        }
    }

    fn next(&mut self, _view: &dyn View, _now: Instant) -> Option<Act> {
        self.take_answers();
        let Accept { described, command } = self.queue.pop_front()?;
        let (reply, answer) = mpsc::channel();
        self.given.push(Accept {
            described,
            command: answer,
        });
        // Held to every restriction, as what the bot does by itself.
        Some(Act::Command(Job {
            handler: NAME.to_string(),
            request: command,
            reply,
            standing: Standing::Held,
        }))
    }

    fn command(&mut self, request: &Request, _origin: Origin, _view: &dyn View, _now: Instant) -> Option<Result<String, String>> {
        let Request::Perms(request) = request else {
            return None;
        };
        match request {
            PermsRequest::Autoaccept { kind, who } => Some(self.change(kind, who, true)),
            PermsRequest::Revoke { kind, who } => Some(self.change(kind, who, false)),
            PermsRequest::Status => Some(Ok(self.rules.status())),
            // The requests that wait are the bot's to list.
            PermsRequest::Waiting => None,
        }
    }

    fn take_log(&mut self) -> Vec<String> {
        std::mem::take(&mut self.log)
    }
}
