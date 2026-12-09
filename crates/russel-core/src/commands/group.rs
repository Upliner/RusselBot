//! The `group` commands, invitations into groups (requests of the kind
//! `group`), group chat and notices.
//!
//! A `group` command is a task of the runtime (`group`), and so is
//! `accept group` (`accept_group`). What they wait for the grid to say
//! waits in the tables of `GroupState`, each entry with the end of its
//! task's wait and what the grid's events change while it waits: the
//! list of the avatar's groups, which group is active, a group's
//! profile, the name of its founder, the confirmation of a join or a
//! leave, and entering a group's chat session. The entry points that
//! hear of these end the waits one at a time and drive the tasks after
//! each. An invitation waits in a table of its own for its group's name
//! and its inviter's UUID.

use super::pay::FeeFor;
use super::*;
use crate::control::GroupRequest;
use crate::grouplog::{self, GroupMessage};
use crate::groups::{self, Groups, Membership, Profile};
use crate::payments::Interface;
use russel_protocol::escape::escape;

/// How long a command waits for the grid to list the avatar's groups.
pub const GROUPS_LIMIT: Duration = Duration::from_secs(10);
/// How long `group activate` waits for the grid to say the group is active.
pub const ACTIVATE_LIMIT: Duration = Duration::from_secs(10);
/// How long the grid has to answer for a group's profile.
pub const PROFILE_LIMIT: Duration = Duration::from_secs(10);
/// How long an answer for a profile is used again.
pub const PROFILE_FRESH: Duration = Duration::from_secs(30);
/// How long the grid has to name a group's founder for `group info`.
pub const FOUNDER_LIMIT: Duration = Duration::from_secs(5);
/// How long a join or an acceptance waits for the grid to list the group.
pub const JOIN_LIMIT: Duration = Duration::from_secs(15);
/// How long `group leave` waits for the grid to say the avatar left.
pub const LEAVE_LIMIT: Duration = Duration::from_secs(15);
/// How long after a confirmed join or leave a list or a drop that says
/// otherwise is taken as one the grid made before it, and held back.
pub const SETTLE_TIME: Duration = Duration::from_secs(5);
/// How long `group chat` waits for the grid to let the avatar into the
/// group's session.
pub const SESSION_LIMIT: Duration = Duration::from_secs(10);
/// How old a notice delivered as stored has to be to count as one, in
/// seconds.
const STORED_AGE: u64 = 60;
/// How long an invitation waits for the group's profile and the inviter's
/// UUID before it is decided.
pub const INVITATION_LIMIT: Duration = Duration::from_secs(10);

// ------------------------------------------------------------ the waits

/// How the wait for the list of the avatar's groups ended.
enum Listed {
    There,
    Late,
    Lost,
}

/// A command waiting for the grid to list the avatar's groups.
struct Early {
    deadline: Instant,
    end: rt::Sender<Listed>,
}

/// How the wait of a `group activate` ended.
enum Activated {
    /// The grid named the group as the active one: the answer's text.
    Active(String),
    Late,
    Lost,
}

/// A `group activate` waiting for the grid to say which group is active.
struct Activating {
    /// The group, `None` for none.
    target: Option<Uuid>,
    words: String,
    /// Whose command it is: `active_group` writes its line.
    origin: Origin,
    deadline: Instant,
    end: rt::Sender<Activated>,
}

/// How the wait for a group's profile ended.
enum Profiled {
    Came(Profile),
    Late,
    Lost,
}

/// A command waiting for a group's profile.
struct ForGroup {
    group: Uuid,
    deadline: Instant,
    end: rt::Sender<Profiled>,
}

/// The profile of a group as a command finds it: the one the bot still
/// has, or the wait for the one the grid is asked for.
enum ProfileNow {
    Have(Profile),
    Wait(Uuid, rt::Receiver<Profiled>),
}

/// How the wait for a founder's name ended: the name is known, or its
/// time is up, either way the answer goes; or the session was lost.
enum Founder {
    Go,
    Lost,
}

/// A `group info` with its profile, waiting for the founder's name.
struct Naming {
    founder: Uuid,
    deadline: Instant,
    end: rt::Sender<Founder>,
}

/// What the grid reported of the fee a join was sent with.
#[derive(Debug, Clone, PartialEq)]
enum Report {
    /// Nothing yet.
    Pending,
    /// Made, leaving this balance.
    Paid(i64),
}

/// How the wait of a join or an acceptance ended.
enum JoinEnd {
    /// The grid lists the group: joined, or in it already where the grid
    /// refused the join.
    In {
        refused: bool,
        report: Report,
    },
    /// The grid refused the join, and the list it was asked for since
    /// bears that out.
    Refused,
    /// The grid refused the fee, for this reason.
    FeeFailed(String),
    Late {
        report: Report,
        granted: bool,
        refused: bool,
    },
    Lost,
}

/// A join or an acceptance waiting for the grid to list the group.
struct Joining {
    group: Uuid,
    /// Whether it was sent with a fee.
    fee: bool,
    report: Report,
    /// The grid answered the `JoinGroupRequest` with success; the join is
    /// confirmed by the list that follows.
    granted: bool,
    /// The grid refused the join; the list asked for since says whether
    /// the avatar is in the group all the same.
    refused: bool,
    deadline: Instant,
    end: rt::Sender<JoinEnd>,
}

/// What the end of a join or an acceptance is told with: its group, its
/// fee and how it came.
struct JoinWords {
    words: String,
    /// `group join` or `accept group`, for the log.
    command: &'static str,
    /// Who invited, for an acceptance.
    inviter: Option<String>,
    fee: Option<u32>,
    via: Interface,
}

/// A join or an acceptance that was sent, with its wait.
struct JoinSent {
    wait: rt::Receiver<JoinEnd>,
    words: JoinWords,
}

/// A join or a leave the grid confirmed a moment ago.
#[derive(Clone, Copy)]
struct Settled {
    group: Uuid,
    /// Whether the avatar is in the group since.
    member: bool,
    until: Instant,
}

/// How the wait of a `group leave` ended.
enum LeaveEnd {
    /// The avatar is no longer in the group; the grid had refused the
    /// leave or not.
    Gone {
        refused: bool,
    },
    /// The grid refused the leave, and the list it was asked for since
    /// still has the group.
    Still,
    Late {
        refused: bool,
    },
    Lost,
}

/// A `group leave` waiting for the grid to say the avatar left.
struct Leaving {
    group: Uuid,
    /// The grid refused the leave; the list asked for since says whether
    /// the avatar is still in the group.
    refused: bool,
    deadline: Instant,
    end: rt::Sender<LeaveEnd>,
}

/// How the wait of a line for its group's chat session ended.
enum Session {
    In,
    /// Not let in, or not in time: the refusal.
    Refused(String),
    Lost,
}

/// How far the avatar is in a group's chat session.
enum Chat {
    In,
    /// The lines that wait for it, in the order they were given.
    Entering {
        lines: Vec<rt::Sender<Session>>,
        deadline: Instant,
    },
}

/// A group message that is an event for the handlers.
#[derive(Debug, Clone, PartialEq)]
pub enum GroupFiring {
    /// What the avatar received and may read: a line of a group's chat
    /// that RLV did not block, or a notice.
    Heard(GroupMessage),
    /// A line a `group chat` command handed to the simulator connection,
    /// and whose command it was.
    Said(GroupMessage, Origin),
}

/// An invitation waiting for the group's profile and the inviter's UUID.
struct Inviting {
    request: perms::Request,
    /// The avatar search for the inviter's name, while it is under way.
    query: Option<Uuid>,
    deadline: Instant,
}

/// What groups need, for one session: the avatar's groups, and the waits
/// of the `group` and `accept group` tasks for what the grid says, each
/// table in the order its commands began to wait.
#[derive(Default)]
pub(super) struct GroupState {
    groups: Groups,
    early: Vec<Early>,
    activating: Vec<Activating>,
    /// Profiles the grid answered for, and when.
    profiles: HashMap<Uuid, (Profile, Instant)>,
    /// When a profile was last asked for and not answered.
    asked: HashMap<Uuid, Instant>,
    for_profile: Vec<ForGroup>,
    infos: Vec<Naming>,
    joining: Vec<Joining>,
    leaving: Vec<Leaving>,
    /// Joins and leaves confirmed within `SETTLE_TIME`.
    settled: Vec<Settled>,
    /// When to ask the grid for the list again, having held one back.
    ask_again: Option<Instant>,
    /// When to ask the grid for the list, as what the bot holds may be
    /// out of date: a grid that ejects the avatar may not say so.
    refresh: Option<Instant>,
    sessions: HashMap<Uuid, Chat>,
    inviting: Vec<Inviting>,
    /// Group messages for the message log to take.
    records: Vec<GroupMessage>,
    /// Those of them that are events for the handlers, as they were
    /// heard or said: not a line RLV blocked, whose record has another
    /// text.
    firing: Vec<GroupFiring>,
    /// The waiting invitations as the page was last told of them.
    invitations_seen: Vec<(Uuid, Uuid)>,
    /// The bot logged in or lost the session since the page was told.
    session_changed: bool,
}

fn yes_answer(text: String) -> Result<Done, String> {
    Ok(Done::Answer(Some(text)))
}

/// What a step of a `group` or `accept group` task comes to.
enum Next<T> {
    /// The command is answered with this text.
    Answer(Option<String>),
    /// It goes on with this.
    Go(T),
}

/// Runs a step of a command of `origin`, `command`, with the commands,
/// the grid and the time; without a grid it is refused as not connected.
/// The command is answered or refused here when the step says so, and
/// `None` given then.
fn step<T>(
    lent: &mut Lent<'_>,
    origin: Origin,
    command: &str,
    reply: &Sender<Response>,
    then: impl FnOnce(&mut Commands, &mut dyn Grid, Instant) -> Result<Next<T>, String>,
) -> Option<T> {
    let now = lent.now;
    let done = match lent.grid.as_deref_mut() {
        None => Err(NOT_CONNECTED.to_string()),
        Some(grid) => then(lent.commands, grid, now),
    };
    match done {
        Ok(Next::Go(then)) => Some(then),
        Ok(Next::Answer(text)) => {
            finish(origin, command, Ok(Done::Answer(text)), reply);
            None
        }
        Err(reason) => {
            refuse_from(origin, command, reply, reason);
            None
        }
    }
}

/// The grid an entry point was handed, lent again for one drive.
fn again<'a>(grid: &'a mut Option<&mut dyn Grid>) -> Option<&'a mut dyn Grid> {
    grid.as_deref_mut().map(|grid| grid as &mut dyn Grid)
}

/// Answers `reply` with `result`, as an error without a line.
fn answer(reply: &Sender<Response>, result: Result<String, String>) {
    let _ = reply.send(match result {
        Ok(text) => Response::Ok(Some(text)),
        Err(reason) => Response::Error(reason),
    });
}

impl Commands {
    // ------------------------------------------------------------ commands

    /// The first step of a `group` command: the grid and the region, then
    /// the answer to `group invitations`, or the wait for the list where
    /// the bot has none yet.
    fn group_begun(&mut self, grid: &mut dyn Grid, invitations: bool, now: Instant) -> Result<Next<Option<rt::Receiver<Listed>>>, String> {
        grid.present()?;
        if invitations {
            return Ok(Next::Answer(self.invitations_text()));
        }
        if self.group.groups.known() {
            return Ok(Next::Go(None));
        }
        Ok(Next::Go(Some(self.wait_for_list(now))))
    }

    /// A wait for the list, from `now` on.
    fn wait_for_list(&mut self, now: Instant) -> rt::Receiver<Listed> {
        let (end, wait) = rt::oneshot();
        self.group.early.push(Early {
            deadline: now + GROUPS_LIMIT,
            end,
        });
        wait
    }

    /// `group activate` of `origin`: asks for the group, or none, to be
    /// active. Gives the wait for the grid to say so, and the words for
    /// the group.
    fn activate(
        &mut self,
        origin: Origin,
        given: &str,
        grid: &mut dyn Grid,
        now: Instant,
    ) -> Result<(rt::Receiver<Activated>, String), String> {
        origin
            .limits(grid.restrictions())
            .set_group()
            .map_err(|refusal| origin.refused(refusal))?;
        let (target, words) = match given.trim() {
            none if none.eq_ignore_ascii_case("none") => (None, "no group".to_string()),
            given => {
                let group = self.group.groups.named(given).map_err(|e| e.to_string())?;
                (Some(group.id), group.words())
            }
        };
        grid.activate_group(target.unwrap_or_default(), now)?;
        let (end, wait) = rt::oneshot();
        self.group.activating.push(Activating {
            target,
            words: words.clone(),
            origin,
            deadline: now + ACTIVATE_LIMIT,
            end,
        });
        Ok((wait, words))
    }

    /// `group invite` of `origin`, once the avatar is known: never the
    /// bot's own.
    fn invite(
        &mut self,
        origin: Origin,
        grid: Option<&mut (dyn Grid + '_)>,
        group: Uuid,
        words: &str,
        id: Uuid,
        name: &str,
    ) -> Result<Done, String> {
        let grid = grid.ok_or(NOT_CONNECTED)?;
        let who = whom(id, name);
        if id == grid.own_id() {
            return Err("the bot's own avatar cannot be invited into a group".to_string());
        }
        grid.invite_to_group(group, id, Instant::now())?;
        if !origin.quiet() {
            self.tell(format!("{}: group invite {who} into {words}: sent", origin.tag()));
        }
        yes_answer(format!(
            "invited {who} into {words}; the grid does not report whether the invitation arrived"
        ))
    }

    /// `group chat` of `origin`: says the line now, or gives the wait for
    /// the session it enters or is entering, with the group and the text.
    fn group_chat(
        &mut self,
        origin: Origin,
        given: &str,
        text: String,
        grid: &mut dyn Grid,
        now: Instant,
    ) -> Result<Next<(rt::Receiver<Session>, Uuid, String)>, String> {
        let group = self.group.groups.named(given).map_err(|e| e.to_string())?.clone();
        let words = group.words();
        let checked = check_text(&text).and_then(|()| {
            origin
                .limits(grid.restrictions())
                .group_chat(group.id, &group.name)
                .map_err(|refusal| origin.refused(refusal))
        });
        if let Err(reason) = checked {
            return Err(format!("nothing said in {words}: {reason}"));
        }
        let (end, wait) = rt::oneshot();
        match self.group.sessions.get_mut(&group.id) {
            Some(Chat::In) => {
                let said = self.say_in_group(group.id, &text, origin, grid, now)?;
                return Ok(Next::Answer(Some(said)));
            }
            Some(Chat::Entering { lines, .. }) => lines.push(end),
            None => {
                grid.start_group_session(group.id, now)?;
                self.tell(format!("groups: entering the chat session of {words}"));
                let entering = Chat::Entering {
                    lines: vec![end],
                    deadline: now + SESSION_LIMIT,
                };
                self.group.sessions.insert(group.id, entering);
            }
        }
        Ok(Next::Go((wait, group.id, text)))
    }

    /// Says a line in a group the avatar is in the session of, and records
    /// it. The answer's text.
    fn say_in_group(&mut self, group: Uuid, text: &str, origin: Origin, grid: &mut dyn Grid, now: Instant) -> Result<String, String> {
        let (name, words) = match self.group.groups.get(group) {
            Some(member) => (member.name.clone(), member.words()),
            None => (String::new(), format!("the group {group}")),
        };
        grid.group_chat(group, text, now)?;
        let time = self.wall();
        let said = GroupMessage {
            time,
            kind: grouplog::Kind::ChatOut,
            group,
            group_name: name,
            avatar: Some(grid.own_id()),
            avatar_name: String::new(),
            display_name: String::new(),
            subject: String::new(),
            attachment: String::new(),
            text: text.to_string(),
            offline: false,
        };
        self.group.firing.push(GroupFiring::Said(said.clone(), origin));
        self.group.records.push(said);
        if !origin.quiet() {
            self.tell(format!("{}: group chat in {words}: sent", origin.tag()));
        }
        Ok(format!("said in {words}"))
    }

    /// `group leave` of `origin`: asks for it, and gives the wait for the
    /// grid to say the avatar left, with the words for the group.
    fn leave(
        &mut self,
        origin: Origin,
        given: &str,
        grid: &mut dyn Grid,
        now: Instant,
    ) -> Result<(rt::Receiver<LeaveEnd>, String), String> {
        let group = self.group.groups.named(given).map_err(|e| e.to_string())?;
        let (id, words) = (group.id, group.words());
        grid.leave_group(id, now)?;
        if !origin.quiet() {
            self.tell(format!("{}: group leave {words}: sent", origin.tag()));
        }
        let (end, wait) = rt::oneshot();
        self.group.leaving.push(Leaving {
            group: id,
            refused: false,
            deadline: now + LEAVE_LIMIT,
            end,
        });
        Ok((wait, words))
    }

    // ------------------------------------------------------------ profiles

    /// `group`'s profile: one the grid answered for less than 30 seconds
    /// ago, or the wait for the one it is asked for now.
    fn profile_now(&mut self, group: Uuid, grid: &mut dyn Grid, now: Instant) -> Result<ProfileNow, String> {
        if let Some((profile, _)) = self.fresh_profile(group, now) {
            return Ok(ProfileNow::Have(profile));
        }
        self.ask_profile(group, grid, now)?;
        let (end, wait) = rt::oneshot();
        self.group.for_profile.push(ForGroup {
            group,
            deadline: now + PROFILE_LIMIT,
            end,
        });
        Ok(ProfileNow::Wait(group, wait))
    }

    fn fresh_profile(&self, group: Uuid, now: Instant) -> Option<(Profile, Instant)> {
        self.group
            .profiles
            .get(&group)
            .filter(|(_, at)| now.duration_since(*at) < PROFILE_FRESH)
            .cloned()
    }

    /// Asks the grid for `group`'s profile unless it was asked a moment
    /// ago and has not answered: a simulator drops a repeated question.
    fn ask_profile<G: Grid + ?Sized>(&mut self, group: Uuid, grid: &mut G, now: Instant) -> Result<(), String> {
        let waiting = self
            .group
            .asked
            .get(&group)
            .is_some_and(|at| now.duration_since(*at) < PROFILE_LIMIT);
        if !waiting {
            grid.ask_group_profile(group, now)?;
            self.group.asked.insert(group, now);
        }
        Ok(())
    }

    /// `group info` with the profile: the answer, or the wait for the
    /// founder's name, with the profile.
    fn info(&mut self, profile: Profile, now: Instant) -> Next<(rt::Receiver<Founder>, Profile)> {
        if self.named(profile.founder) || profile.founder.is_nil() {
            return Next::Answer(Some(self.info_text(&profile)));
        }
        let (end, wait) = rt::oneshot();
        self.group.infos.push(Naming {
            founder: profile.founder,
            deadline: now + FOUNDER_LIMIT,
            end,
        });
        Next::Go((wait, profile))
    }

    /// The text of `group info`, with the founder's name as far as known.
    fn info_text(&self, profile: &Profile) -> String {
        let founder = match self.owners.get(&profile.founder) {
            Some(Some(names)) => names.legacy.clone(),
            _ => profile.founder.to_string(),
        };
        let member = self.group.groups.get(profile.id).is_some();
        groups::info_text(profile, &founder, member)
    }

    /// The grid answered for a group's profile: the commands that waited
    /// for it go on, one at a time, then the invitations into the group
    /// are decided where they can be.
    pub fn group_profile<G: Grid>(&mut self, profile: Profile, mut grid: Option<&mut G>, now: Instant) {
        let id = profile.id;
        self.group.asked.remove(&id);
        self.group.profiles.insert(id, (profile.clone(), now));
        // The invitations into it know the group's name now.
        for inviting in &mut self.group.inviting {
            if let Ask::Group { group, name, .. } = &mut inviting.request.ask {
                if *group == id {
                    *name = Some(profile.name.clone());
                }
            }
        }
        let (ready, waiting) = std::mem::take(&mut self.group.for_profile)
            .into_iter()
            .partition(|wait| wait.group == id);
        self.group.for_profile = waiting;
        for wait in ready {
            let _ = wait.end.send(Profiled::Came(profile.clone()));
            self.run(grid.as_deref_mut(), now);
        }
        self.invitations_due(grid, now);
    }

    // --------------------------------------------------------------- joins

    /// The step of a `group join` before the profile: the list asked for
    /// again where the avatar is in the group by a list the command did
    /// not wait for, as the grid may have ejected the avatar without
    /// saying so; refused where it is in it by one it waited for;
    /// otherwise the profile.
    fn join_begun(
        &mut self,
        group: Uuid,
        waited: bool,
        grid: &mut dyn Grid,
        now: Instant,
    ) -> Result<Next<Result<ProfileNow, rt::Receiver<Listed>>>, String> {
        if let Some(member) = self.group.groups.get(group) {
            if waited {
                return Err(format!("the avatar is in {} already", member.words()));
            }
            crate::debug!("asking the grid whether the avatar is still in {}", member.words());
            self.group.refresh = Some(now);
            return Ok(Next::Go(Err(self.wait_for_list(now))));
        }
        Ok(Next::Go(Ok(self.profile_now(group, grid, now)?)))
    }

    /// `group join` of `origin` through `via` with the group's profile:
    /// refused, sent, or paid for.
    #[allow(clippy::too_many_arguments)]
    fn join(
        &mut self,
        profile: &Profile,
        origin: Origin,
        via: Interface,
        pay: Option<u32>,
        grid: &mut dyn Grid,
        now: Instant,
    ) -> Result<JoinSent, String> {
        let words = format!("\"{}\" <{}>", profile.name, profile.id);
        if self.group.groups.get(profile.id).is_some() {
            return Err(format!("the avatar is in {words} already"));
        }
        if !profile.open {
            return Err(format!("joining {words} takes an invitation: its enrollment is closed"));
        }
        let fee = u32::try_from(profile.fee).unwrap_or(0);
        if fee > 0 {
            match pay {
                None => return Err(format!("joining {words} costs L${fee}; give `--pay {fee}` to pay it")),
                Some(sum) if sum < fee => {
                    return Err(format!(
                        "joining {words} costs L${fee}, more than the L${sum} of `--pay`; give `--pay {fee}` to pay it"
                    ))
                }
                Some(_) => {}
            }
            self.pay_fee(fee, profile.id, &profile.name, FeeFor::Join, origin, via, grid, now)?;
        } else {
            grid.join_group(profile.id, now)?;
            if !origin.quiet() {
                self.tell(format!("{}: group join {words}: sent", origin.tag()));
            }
        }
        let words = JoinWords {
            words,
            command: "group join",
            inviter: None,
            fee: (fee > 0).then_some(fee),
            via,
        };
        Ok(self.joining(profile.id, words, now))
    }

    /// The entry of a join or an acceptance that was sent, and its wait.
    fn joining(&mut self, group: Uuid, words: JoinWords, now: Instant) -> JoinSent {
        let (end, wait) = rt::oneshot();
        self.group.joining.push(Joining {
            group,
            fee: words.fee.is_some(),
            report: Report::Pending,
            granted: false,
            refused: false,
            deadline: now + JOIN_LIMIT,
            end,
        });
        JoinSent { wait, words }
    }

    /// The grid answered a `JoinGroupRequest`. Success does not answer the
    /// command: the grid sends it before the list with the group, and a
    /// command naming the group right after the answer would not find it.
    /// The list that follows, which the session asks for, confirms it.
    ///
    /// A refusal is not the answer either: a grid refuses a join into a
    /// group the avatar is in, which the bot may not know, so the list is
    /// asked for and decides.
    pub fn joined(&mut self, group: Uuid, success: bool, now: Instant) {
        match success {
            true => {
                for join in self.group.joining.iter_mut().filter(|join| join.group == group) {
                    join.granted = true;
                }
            }
            false => {
                self.fee_refused(group, "the grid refused the join");
                let mut any = false;
                for join in self.group.joining.iter_mut().filter(|join| join.group == group) {
                    join.refused = true;
                    join.deadline = now + GROUPS_LIMIT;
                    any = true;
                }
                if any {
                    self.group.refresh = Some(now);
                }
            }
        }
    }

    /// The avatar is in these groups: the joins and acceptances into them
    /// are confirmed, one at a time.
    fn confirm_joins(&mut self, groups: &[Uuid], mut grid: Option<&mut dyn Grid>, now: Instant) {
        let (done, waiting) = std::mem::take(&mut self.group.joining)
            .into_iter()
            .partition(|join| groups.contains(&join.group));
        self.group.joining = waiting;
        for join in done {
            self.settle_group(join.group, true, now);
            let _ = join.end.send(JoinEnd::In {
                refused: join.refused,
                report: join.report,
            });
            self.drive(again(&mut grid), Some(now));
        }
    }

    /// A join or an acceptance of `origin` came to an end: logged and
    /// answered.
    fn join_ended(&mut self, origin: Origin, join: &JoinWords, end: JoinEnd, reply: &Sender<Response>) {
        let words = &join.words;
        let result = match end {
            JoinEnd::In { refused: true, .. } => {
                let mut answer = format!("the avatar is in {words} already: the grid refused the join, and lists the group");
                if let Some(fee) = join.fee {
                    answer.push_str(&format!("; the fee of L${fee} was not paid"));
                }
                Ok(answer)
            }
            JoinEnd::In { report, .. } => {
                let mut answer = format!("joined {words}");
                if let Some(inviter) = &join.inviter {
                    answer.push_str(&format!(", invited by {inviter}"));
                }
                if let Some(fee) = join.fee {
                    match report {
                        Report::Paid(balance) => answer.push_str(&format!("; paid L${fee}, the balance is L${balance}")),
                        Report::Pending => {
                            answer.push_str(&format!("; the fee of L${fee} counts as paid, as the grid has not reported it yet"))
                        }
                    }
                }
                Ok(answer)
            }
            JoinEnd::Refused => Err(format!("the grid refused to let the avatar join {words}")),
            JoinEnd::FeeFailed(reason) => {
                let fee = join.fee.unwrap_or(0);
                Err(format!("the grid refused the fee of L${fee} to join {words}: {reason}"))
            }
            JoinEnd::Late { report, granted, refused } => {
                let limit = JOIN_LIMIT.as_secs();
                let error = match (join.fee, &report) {
                    (Some(fee), Report::Paid(_)) => format!(
                        "the fee of L${fee} was paid, and the grid has not confirmed within {limit} s that the avatar is in {words}"
                    ),
                    (Some(fee), Report::Pending) => format!(
                        "the join was sent, and the grid has not confirmed within {limit} s that the avatar is in {words}; \
                         the fee of L${fee} counts as paid"
                    ),
                    (None, _) => format!("the grid has not confirmed within {limit} s that the avatar is in {words}"),
                };
                Err(match (refused, granted) {
                    (true, _) => format!("the grid refused to let the avatar join {words}, and has not told the avatar's groups since"),
                    (false, true) => format!("{error}; it accepted the join, and has not listed the group since"),
                    (false, false) => error,
                })
            }
            JoinEnd::Lost => Err(match join.fee {
                Some(fee) => format!(
                    "the join was sent, and the session was lost before the grid confirmed that the avatar is in {words}; \
                     the fee of L${fee} counts as paid"
                ),
                None => format!("the session was lost before the grid confirmed that the avatar is in {words}"),
            }),
        };
        let what = match &join.inviter {
            Some(inviter) => format!("{}: invitation from {inviter} into {words}", join.command),
            None => format!("{} {words}", join.command),
        };
        if !origin.quiet() {
            let tag = match join.fee {
                Some(_) => join.via.to_string(),
                None => origin.tag().to_string(),
            };
            match &result {
                Ok(_) => self.tell(format!("{tag}: {what}: confirmed")),
                Err(reason) => self.tell(format!("{tag}: {what}: not confirmed: {reason}")),
            }
        }
        answer(reply, result);
    }

    /// The grid reported a join's fee as made.
    pub(super) fn fee_paid(&mut self, group: Uuid, balance: i64) {
        for join in self.group.joining.iter_mut().filter(|join| join.group == group && join.fee) {
            join.report = Report::Paid(balance);
        }
    }

    /// The grid reported a join's fee as failed: the joins that paid it
    /// are answered with its reason, one at a time.
    pub(super) fn fee_failed(&mut self, group: Uuid, reason: &str) {
        let (failed, waiting) = std::mem::take(&mut self.group.joining)
            .into_iter()
            .partition(|join| join.group == group && join.fee);
        self.group.joining = waiting;
        for join in failed {
            let _ = join.end.send(JoinEnd::FeeFailed(reason.to_string()));
            self.drive(None, None);
        }
    }

    // -------------------------------------------------------------- leaves

    /// The grid answered a `LeaveGroupRequest`. Success is taken as the
    /// drop it is, as a viewer takes it: the grid may answer before it
    /// sends the drop, and a `group list` right after the answer would
    /// still list the group.
    ///
    /// A refusal is not the answer: a grid refuses to let the avatar leave
    /// a group it was ejected from without saying so, so the list is asked
    /// for and decides.
    pub fn left(&mut self, group: Uuid, success: bool, now: Instant) {
        match success {
            true => self.group_dropped(group, now),
            false => {
                let mut any = false;
                for leave in self.group.leaving.iter_mut().filter(|leave| leave.group == group) {
                    leave.refused = true;
                    leave.deadline = now + GROUPS_LIMIT;
                    any = true;
                }
                if any {
                    self.group.refresh = Some(now);
                }
            }
        }
    }

    /// The avatar is no longer in the groups `gone` picks: the leaves from
    /// them are confirmed, one at a time.
    fn confirm_leaves(&mut self, gone: impl Fn(Uuid) -> bool, mut grid: Option<&mut dyn Grid>, now: Instant) {
        let (done, waiting) = std::mem::take(&mut self.group.leaving)
            .into_iter()
            .partition(|leave| gone(leave.group));
        self.group.leaving = waiting;
        for leave in done {
            self.settle_group(leave.group, false, now);
            let _ = leave.end.send(LeaveEnd::Gone { refused: leave.refused });
            self.drive(again(&mut grid), Some(now));
        }
    }

    /// A `group leave` of `origin` came to an end: logged and answered.
    fn leave_ended(&mut self, origin: Origin, words: &str, end: LeaveEnd, reply: &Sender<Response>) {
        let result = match end {
            LeaveEnd::Gone { refused: true } => Ok(format!(
                "the avatar is not in {words} any more: the grid refused the leave, and no longer lists the group"
            )),
            LeaveEnd::Gone { refused: false } => Ok(format!("left {words}")),
            LeaveEnd::Still => Err(format!("the grid refused to let the avatar leave {words}")),
            LeaveEnd::Late { refused: true } => Err(format!(
                "the grid refused to let the avatar leave {words}, and has not told the avatar's groups since"
            )),
            LeaveEnd::Late { refused: false } => Err(format!(
                "the grid has not confirmed within {} s that the avatar left {words}",
                LEAVE_LIMIT.as_secs()
            )),
            LeaveEnd::Lost => Err(format!(
                "the session was lost before the grid confirmed that the avatar left {words}"
            )),
        };
        if !origin.quiet() {
            let tag = origin.tag();
            match &result {
                Ok(_) => self.tell(format!("{tag}: group leave {words}: confirmed")),
                Err(reason) => self.tell(format!("{tag}: group leave {words}: not confirmed: {reason}")),
            }
        }
        answer(reply, result);
    }

    // ------------------------------------------ lists that come too late

    /// The grid confirmed that the avatar is in `group`, or is not.
    fn settle_group(&mut self, group: Uuid, member: bool, now: Instant) {
        self.group.settled.retain(|settled| settled.group != group);
        self.group.settled.push(Settled {
            group,
            member,
            until: now + SETTLE_TIME,
        });
    }

    /// What the bot confirmed of `group` a moment ago, when the grid now
    /// says otherwise: `in_group` is what it says. A group the bot is
    /// joining or leaving again is never held back, as what the grid says
    /// of it may be the answer.
    fn contradicted(&self, group: Uuid, in_group: bool, now: Instant) -> Option<Settled> {
        let busy = self.group.joining.iter().any(|join| join.group == group) || self.group.leaving.iter().any(|leave| leave.group == group);
        if busy {
            return None;
        }
        self.group
            .settled
            .iter()
            .find(|settled| settled.group == group && settled.until > now && settled.member != in_group)
            .copied()
    }

    /// The grid said of `settled`'s group what it said before it confirmed
    /// the join or the leave: a grid may send its lists and drops out of
    /// order when a leave and a join follow each other closely. That is
    /// held back, and the list asked for again when the moment is over.
    fn hold_back(&mut self, settled: Settled, what: &str) {
        let words = self
            .group
            .groups
            .get(settled.group)
            .map_or_else(|| format!("the group {}", settled.group), Membership::words);
        crate::debug!(
            "{what} from the grid has the avatar {} {words}, which the grid confirmed otherwise a moment ago; \
             asking for the list again",
            if settled.member { "not in" } else { "in" }
        );
        self.group.ask_again = Some(self.group.ask_again.map_or(settled.until, |at| at.max(settled.until)));
    }

    // --------------------------------------------- what the grid reports

    /// The grid listed the avatar's groups. The waits it ends are ended one
    /// at a time, the tasks driven with `grid` after each: the joins it
    /// confirms, the leaves it confirms, the refused joins and the refused
    /// leaves it bears out, and the commands that waited for it.
    pub fn groups_listed<G: Grid>(&mut self, mut list: Vec<Membership>, grid: Option<&mut G>, now: Instant) {
        let mut grid = grid.map(|grid| grid as &mut dyn Grid);
        self.group.settled.retain(|settled| settled.until > now);
        for settled in self.group.settled.clone() {
            let at = list.iter().position(|group| group.id == settled.group);
            let Some(settled) = self.contradicted(settled.group, at.is_some(), now) else {
                continue;
            };
            match at {
                Some(at) => {
                    list.remove(at);
                }
                None => match self.group.groups.get(settled.group) {
                    Some(member) => list.push(member.clone()),
                    None => continue,
                },
            }
            self.hold_back(settled, "a list");
        }
        let ids: Vec<Uuid> = list.iter().map(|group| group.id).collect();
        let changes = self.group.groups.replace(list);
        if changes.first {
            let count = self.group.groups.count();
            let active = match self.group.groups.active().and_then(|id| self.group.groups.get(id)) {
                Some(group) => format!("the active group is {}", group.words()),
                None => "no group is active".to_string(),
            };
            self.tell(format!(
                "groups: the grid lists {count} group{} of the avatar; {active}",
                if count == 1 { "" } else { "s" }
            ));
        }
        for group in &changes.joined {
            self.tell(format!("groups: the avatar is in {} now", group.words()));
        }
        for group in &changes.left {
            self.tell(format!("groups: the avatar is no longer in {}", group.words()));
            // The lines that wait for its session go without an answer.
            self.group.sessions.remove(&group.id);
        }
        self.drive(again(&mut grid), Some(now));
        // An invitation into a group the avatar is in is of no use.
        for gone in self.requests.forget_invitations(&ids) {
            self.tell(format!("{}: forgotten, the avatar is in the group", gone.describe()));
        }
        self.group.inviting.retain(|inviting| match inviting.request.ask {
            Ask::Group { group, .. } => !ids.contains(&group),
            _ => true,
        });
        self.confirm_joins(&ids, again(&mut grid), now);
        self.confirm_leaves(|group| !ids.contains(&group), again(&mut grid), now);
        // What the grid refused and the list bears out.
        let (refused, joining) = std::mem::take(&mut self.group.joining)
            .into_iter()
            .partition(|join| join.refused && !ids.contains(&join.group));
        self.group.joining = joining;
        for join in refused {
            let _ = join.end.send(JoinEnd::Refused);
            self.drive(again(&mut grid), Some(now));
        }
        let (refused, leaving) = std::mem::take(&mut self.group.leaving)
            .into_iter()
            .partition(|leave| leave.refused && ids.contains(&leave.group));
        self.group.leaving = leaving;
        for leave in refused {
            let _ = leave.end.send(LeaveEnd::Still);
            self.drive(again(&mut grid), Some(now));
        }
        // The commands that came too early, or waited for the list: each
        // goes as far as it can, a `group invite` asks for its avatar, a
        // `group join` for its profile or its join, before the next.
        for early in std::mem::take(&mut self.group.early) {
            let _ = early.end.send(Listed::There);
            self.drive(again(&mut grid), Some(now));
        }
    }

    /// The grid says the avatar is no longer in `group`.
    pub fn group_dropped(&mut self, group: Uuid, now: Instant) {
        if let Some(settled) = self.contradicted(group, false, now) {
            self.hold_back(settled, "a drop");
            return;
        }
        match self.group.groups.dropped(group) {
            Some(member) => self.tell(format!("groups: the avatar is no longer in {}", member.words())),
            None => crate::debug!("the grid dropped the avatar from the group {group}, which it did not list"),
        }
        // The lines that wait for its session go without an answer.
        if self.group.sessions.remove(&group).is_some() {
            self.drive(None, Some(now));
        }
        self.confirm_leaves(|left| left == group, None, now);
    }

    /// The grid says which group is active, nil for none. The activations
    /// it confirms are answered one at a time, each with its line.
    pub fn active_group(&mut self, group: Uuid, title: &str, name: &str) {
        let before = self.group.groups.active();
        self.group.groups.set_active(group, title);
        let active = self.group.groups.active();
        let words = match active {
            Some(id) => match self.group.groups.get(id) {
                Some(member) => member.words(),
                None if !name.is_empty() => format!("\"{name}\" <{id}>"),
                None => format!("the group {id}"),
            },
            None => "no group".to_string(),
        };
        let (done, waiting) = std::mem::take(&mut self.group.activating)
            .into_iter()
            .partition(|wait| wait.target == active);
        self.group.activating = waiting;
        let mut told = false;
        for wait in done {
            if !wait.origin.quiet() {
                self.tell(format!(
                    "{}: group activate {}: the active group now",
                    wait.origin.tag(),
                    wait.words
                ));
                told = true;
            }
            let answer = match (active, title.is_empty()) {
                (None, _) => "no group is active now".to_string(),
                (Some(_), true) => format!("{words} is the active group now, without a title"),
                (Some(_), false) => format!("{words} is the active group now, with the title \"{}\"", escape(title)),
            };
            let _ = wait.end.send(Activated::Active(answer));
            self.drive(None, None);
        }
        if before != active && !told && self.group.groups.known() {
            self.tell(format!("groups: the active group is {words} now"));
        }
    }

    /// The grid's answer to entering a group's chat session: the lines that
    /// waited for it are said one at a time, the tasks driven with `grid`
    /// after each, or refused so.
    pub fn group_session<G: Grid>(&mut self, group: Uuid, ok: bool, error: &str, mut grid: Option<&mut G>, now: Instant) {
        let words = self
            .group
            .groups
            .get(group)
            .map_or_else(|| format!("the group {group}"), Membership::words);
        let entering = self.group.sessions.remove(&group);
        if ok {
            self.group.sessions.insert(group, Chat::In);
        }
        let Some(Chat::Entering { lines, .. }) = entering else {
            return;
        };
        let end = match ok {
            true => {
                self.tell(format!("groups: in the chat session of {words}"));
                None
            }
            false => {
                let reason = match error.trim() {
                    "" => "the grid gave no reason".to_string(),
                    reason => reason.to_string(),
                };
                self.tell(format!(
                    "groups: the grid did not let the avatar into the chat session of {words}: {reason}"
                ));
                Some(format!(
                    "nothing said in {words}: the grid did not let the avatar into its chat session: {reason}"
                ))
            }
        };
        for line in lines {
            let _ = line.send(match &end {
                None => Session::In,
                Some(reason) => Session::Refused(reason.clone()),
            });
            self.run(grid.as_deref_mut(), now);
        }
    }

    /// The grid offered the avatar a group's chat session with its first
    /// line: it is taken up, as a viewer does that shows the line, where
    /// the grid has a service for that.
    pub fn session_offered<G: Grid>(&mut self, session: Uuid, grid: Option<&mut G>) {
        let (Some(member), Some(grid)) = (self.group.groups.get(session), grid) else {
            return;
        };
        if grid.take_up_session(session) {
            crate::debug!("taking up the chat session of {}", member.words());
        }
    }

    /// A line of a chat session. One of a group the avatar is in is
    /// recorded, with its text hidden where RLV says so; any other is a
    /// conference's and is dropped.
    pub fn group_line<G: Grid>(&mut self, session: Uuid, from: Uuid, name: &str, text: &str, grid: Option<&mut G>) {
        let Some(member) = self.group.groups.get(session).cloned() else {
            return crate::debug!("dropping a line of the chat session {session}, which is none of the avatar's groups");
        };
        let Some(grid) = grid else {
            return;
        };
        // A line of the session means the avatar is in it; lines that
        // wait for the grid's answer to entering it go out with that.
        if !matches!(self.group.sessions.get(&session), Some(Chat::Entering { .. })) {
            self.group.sessions.insert(session, Chat::In);
        }
        let blocked = Origin::Bot.limits(grid.restrictions()).recv_group(from, session, &member.name);
        let heard = GroupMessage {
            time: self.wall(),
            kind: grouplog::Kind::Chat,
            group: session,
            group_name: member.name.clone(),
            avatar: (!from.is_nil()).then_some(from),
            avatar_name: name.trim().to_string(),
            display_name: String::new(),
            subject: String::new(),
            attachment: String::new(),
            text: text.to_string(),
            offline: false,
        };
        // A line RLV blocks is recorded without its text, and is no event.
        match blocked {
            Ok(()) => {
                self.group.firing.push(GroupFiring::Heard(heard.clone()));
                self.group.records.push(heard);
            }
            Err(refusal) => self.group.records.push(GroupMessage {
                text: format!("(blocked by RLV: {})", refusal.rule),
                ..heard
            }),
        }
    }

    /// A group notice: recorded, and an event for the handlers. RLV
    /// blocks none.
    pub fn group_notice(&mut self, group: Uuid, sender: Option<Uuid>, name: &str, text: &str, bucket: &[u8], sent_at: Option<u32>) {
        let notice = grouplog::notice(text, bucket);
        let group_name = self.group.groups.get(group).map(|member| member.name.clone()).unwrap_or_default();
        // OpenSim marks every notice as stored, with the time it was sent:
        // one sent a moment ago is a live one.
        let wall = self.wall();
        let sent_at = sent_at.filter(|at| wall.saturating_sub(u64::from(*at)) > STORED_AGE);
        let heard = GroupMessage {
            time: sent_at.map_or(wall, u64::from),
            kind: grouplog::Kind::Notice,
            group,
            group_name,
            avatar: sender,
            avatar_name: name.trim().to_string(),
            display_name: String::new(),
            subject: notice.subject,
            attachment: notice.attachment,
            text: notice.text,
            offline: sent_at.is_some(),
        };
        self.group.firing.push(GroupFiring::Heard(heard.clone()));
        self.group.records.push(heard);
    }

    /// The group messages recorded since this was last asked.
    pub fn take_group_records(&mut self) -> Vec<GroupMessage> {
        std::mem::take(&mut self.group.records)
    }

    /// Those of the group messages recorded since this was last asked
    /// that are events for the handlers, in the order they came: each
    /// is a `group` or a `sent:group` event.
    pub fn take_group_firing(&mut self) -> Vec<GroupFiring> {
        std::mem::take(&mut self.group.firing)
    }

    /// The avatar's groups as the bot knows them, UUID and name, in the
    /// order of `group list`: for the addresses of the XMPP gateway.
    pub fn group_names(&self) -> Vec<(Uuid, String)> {
        self.group.groups.names()
    }

    /// Whether the avatar's groups or the waiting invitations changed
    /// since this was last asked, or the session began or ended.
    pub fn take_groups_changed(&mut self) -> bool {
        let groups = self.group.groups.take_changed();
        let seen: Vec<(Uuid, Uuid)> = self
            .requests
            .all_invitations()
            .iter()
            .filter_map(|request| match request.ask {
                Ask::Group { group, id, .. } => Some((group, id)),
                _ => None,
            })
            .collect();
        let invitations = seen != self.group.invitations_seen;
        self.group.invitations_seen = seen;
        let session = std::mem::take(&mut self.group.session_changed);
        groups || invitations || session
    }

    /// A login succeeded: the page asks for the groups again.
    /// Whether the avatar is in `group`, as the grid last listed its
    /// groups. `None` until the grid has listed them since the login.
    pub fn member(&self, group: Uuid) -> Option<bool> {
        let groups = &self.group.groups;
        groups.known().then(|| groups.get(group).is_some())
    }

    /// How many groups the avatar is in, as the grid last listed them.
    /// `None` exactly where `member` is.
    pub fn group_count(&self) -> Option<usize> {
        let groups = &self.group.groups;
        groups.known().then(|| groups.count())
    }

    /// The avatar's groups, UUID and name, as the grid last listed them.
    /// `None` exactly where `member` is.
    pub fn group_list(&self) -> Option<Vec<(Uuid, String)>> {
        let groups = &self.group.groups;
        groups.known().then(|| groups.names())
    }

    /// Whether the grid has listed the avatar's groups since the login.
    pub fn groups_known(&self) -> bool {
        self.group.groups.known()
    }

    pub fn groups_session_began(&mut self) {
        self.group.session_changed = true;
    }

    // --------------------------------------------------------- invitations

    /// An invitation into `group` arrived. Before the rules decide, the
    /// group's name and the inviter's UUID are asked for.
    pub fn group_invitation<G: Grid>(&mut self, group: Uuid, id: Uuid, inviter: &str, fee: i32, grid: Option<&mut G>, now: Instant) {
        let name = self.group.groups.get(group).map(|member| member.name.clone());
        let inviter = inviter.split_whitespace().collect::<Vec<_>>().join(" ");
        let known = russel_protocol::names::full_name(&inviter).and_then(|key| self.known.get(&key).map(|(id, _)| *id));
        let sender = perms::Sender::Inviter {
            name: inviter.clone(),
            id: known,
            group,
        };
        let request = perms::Request::new(sender, Ask::Group { group, id, fee, name });
        // An invitation into the same group that waits to be decided is
        // replaced by this one.
        self.group
            .inviting
            .retain(|inviting| !matches!(inviting.request.ask, Ask::Group { group: g, .. } if g == group));
        let Some(grid) = grid else {
            return self.decide(request, None::<&mut G>, now);
        };
        if let Some((profile, _)) = self.fresh_profile(group, now) {
            self.group_profile_known(&profile);
        }
        let mut query = None;
        if known.is_none() {
            if let Some(full) = russel_protocol::names::full_name(&inviter) {
                self.queries += 1;
                let asked = Uuid::from_u128(self.queries);
                if grid.find_avatar(asked, search_text(&full), now).is_ok() {
                    query = Some(asked);
                }
            }
        }
        let mut request = request;
        if let (Ask::Group { name: slot @ None, .. }, Some((profile, _))) = (&mut request.ask, self.fresh_profile(group, now)) {
            *slot = Some(profile.name);
        }
        if !matches!(request.ask, Ask::Group { name: Some(_), .. }) {
            let _ = self.ask_profile(group, grid, now);
        }
        self.group.inviting.push(Inviting {
            request,
            query,
            deadline: now + INVITATION_LIMIT,
        });
        self.invitations_due(Some(grid), now);
    }

    /// A profile that is known already names the group of the invitations
    /// into it.
    fn group_profile_known(&mut self, profile: &Profile) {
        for inviting in &mut self.group.inviting {
            if let Ask::Group { group, name, .. } = &mut inviting.request.ask {
                if *group == profile.id {
                    *name = Some(profile.name.clone());
                }
            }
        }
    }

    /// The avatar search for an inviter's name answered.
    pub(super) fn inviter_found<G: Grid>(&mut self, query: Uuid, avatars: &[(Uuid, String)], grid: Option<&mut G>, now: Instant) {
        let mut found_any = false;
        for inviting in self.group.inviting.iter_mut().filter(|inviting| inviting.query == Some(query)) {
            inviting.query = None;
            found_any = true;
            if let perms::Sender::Inviter { name, id, .. } = &mut inviting.request.sender {
                let full = russel_protocol::names::full_name(name).unwrap_or_default();
                if let Some((found, proper)) = exact_match(&full, avatars) {
                    *id = Some(*found);
                    self.known.insert(full, (*found, proper.clone()));
                }
            }
        }
        if found_any {
            self.invitations_due(grid, now);
        }
    }

    /// The avatar search for an inviter's name came to nothing: the
    /// invitation is decided without the UUID when it is next looked at.
    pub(super) fn inviter_lookup_failed(&mut self, query: Uuid) {
        for inviting in self.group.inviting.iter_mut().filter(|inviting| inviting.query == Some(query)) {
            inviting.query = None;
        }
    }

    /// Decides the invitations that know what they waited for, and those
    /// whose time is up with what is known.
    fn invitations_due<G: Grid>(&mut self, mut grid: Option<&mut G>, now: Instant) {
        let (ready, waiting) = std::mem::take(&mut self.group.inviting).into_iter().partition(|inviting| {
            let named = matches!(inviting.request.ask, Ask::Group { name: Some(_), .. });
            (named && inviting.query.is_none()) || now >= inviting.deadline
        });
        self.group.inviting = waiting;
        for inviting in ready {
            self.decide(inviting.request, grid.as_deref_mut(), now);
        }
    }

    /// The one waiting invitation `who` names, taken out.
    fn named_invitation(&mut self, who: Option<&str>) -> Result<perms::Request, String> {
        let named = self.requests.invitations(who);
        let group = match named[..] {
            [] => {
                return Err(match who {
                    None => "no request of kind `group` waits: no invitation to a group".to_string(),
                    Some(who) => format!("no request of kind `group` from {who} waits"),
                })
            }
            [one] => match one.ask {
                Ask::Group { group, .. } => group,
                _ => unreachable!("an invitation"),
            },
            ref several => {
                let listed: Vec<String> = several
                    .iter()
                    .map(|request| {
                        let Ask::Group { group, ref name, .. } = request.ask else {
                            unreachable!()
                        };
                        let name = name.as_deref().map_or("?".to_string(), escape);
                        format!("{group} \"{name}\" from {}", request.sender)
                    })
                    .collect();
                return Err(format!(
                    "{} invitations are named; give the UUID of one's group: {}",
                    several.len(),
                    listed.join("; ")
                ));
            }
        };
        Ok(self.requests.take_invitation(group).expect("named"))
    }

    /// The step of `accept group [WHO] [--pay SUM]` of `origin` through
    /// `via`: the invitation taken out, the acceptance or the fee sent,
    /// the invitation put back where that is refused, and the wait for the
    /// grid to list the group.
    fn accept_invitation(
        &mut self,
        origin: Origin,
        via: Interface,
        who: Option<&str>,
        pay: Option<u32>,
        grid: &mut dyn Grid,
        now: Instant,
    ) -> Result<JoinSent, String> {
        grid.present()?;
        let request = self.named_invitation(who)?;
        let Ask::Group { group, id, ref name, .. } = request.ask else {
            unreachable!("an invitation")
        };
        let words = request.group_words().unwrap_or_default();
        let sent = match request.fee() {
            Some(fee) => match pay {
                None => Err(format!("joining {words} costs L${fee}; give `--pay {fee}` to pay it")),
                Some(sum) if sum < fee => Err(format!(
                    "joining {words} costs L${fee}, more than the L${sum} of `--pay`; give `--pay {fee}` to pay it"
                )),
                Some(_) => {
                    let name = name.clone().unwrap_or_else(|| group.to_string());
                    self.pay_fee(fee, group, &name, FeeFor::Accept { id }, origin, via, grid, now)
                }
            },
            None => grid.answer_invitation(group, id, true, now),
        };
        if let Err(reason) = sent {
            // It keeps its place among the waiting ones.
            self.requests.push(request);
            return Err(reason);
        }
        if !origin.quiet() {
            self.tell(format!("{}: accept group: {}: sent", origin.tag(), request.describe()));
        }
        let words = JoinWords {
            words,
            command: "accept group",
            inviter: Some(request.sender.to_string()),
            fee: request.fee(),
            via,
        };
        Ok(self.joining(group, words, now))
    }

    /// `decline group [WHO]`.
    pub(super) fn decline_group<G: Grid>(&mut self, who: Option<&str>, grid: Option<&mut G>, now: Instant) -> Result<Done, String> {
        let grid = grid.ok_or(NOT_CONNECTED)?;
        grid.present()?;
        let request = self.named_invitation(who)?;
        let Ask::Group { group, id, .. } = request.ask else {
            unreachable!("an invitation")
        };
        if let Err(reason) = grid.answer_invitation(group, id, false, now) {
            self.requests.push(request);
            return Err(reason);
        }
        if !self.origin.quiet() {
            self.tell(format!("{}: decline group: {}: declined", self.origin.tag(), request.describe()));
        }
        yes_answer(format!(
            "declined the invitation of {} into {}",
            request.sender,
            request.group_words().unwrap_or_default()
        ))
    }

    /// The answer to `group invitations`.
    fn invitations_text(&self) -> Option<String> {
        let lines: Vec<String> = self
            .requests
            .all_invitations()
            .iter()
            .filter_map(|request| {
                let Ask::Group { group, fee, ref name, .. } = request.ask else {
                    return None;
                };
                let (inviter, id) = request.inviter()?;
                let id = id.map_or("?".to_string(), |id| id.to_string());
                let name = name.as_deref().map_or("?".to_string(), escape);
                Some(format!("{group}\t{}\t{id}\t{}\t{name}", fee.max(0), escape(inviter)))
            })
            .collect();
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    // ----------------------------------------------------------- deadlines

    /// Ends what waited for the grid too long, one wait at a time, the
    /// tasks driven with `grid` after each: the commands that waited for
    /// the list, the activations, the profiles, the founders' names, the
    /// joins, the leaves and the sessions; then the invitations.
    pub fn groups_due<G: Grid>(&mut self, mut grid: Option<&mut G>, now: Instant) {
        let again = self.group.ask_again.is_some_and(|at| now >= at);
        let refresh = self.group.refresh.is_some_and(|at| now >= at);
        if again || refresh {
            if again {
                self.group.ask_again = None;
            }
            self.group.refresh = None;
            if let Some(grid) = grid.as_deref_mut() {
                if let Err(reason) = grid.ask_groups(now) {
                    crate::debug!("could not ask for the avatar's groups again: {reason}");
                }
            }
        }
        let (late, waiting) = std::mem::take(&mut self.group.early)
            .into_iter()
            .partition(|early| now >= early.deadline);
        self.group.early = waiting;
        for early in late {
            let _ = early.end.send(Listed::Late);
            self.run(grid.as_deref_mut(), now);
        }
        let (late, waiting) = std::mem::take(&mut self.group.activating)
            .into_iter()
            .partition(|wait| now >= wait.deadline);
        self.group.activating = waiting;
        for wait in late {
            let _ = wait.end.send(Activated::Late);
            self.run(grid.as_deref_mut(), now);
        }
        let (late, waiting) = std::mem::take(&mut self.group.for_profile)
            .into_iter()
            .partition(|wait| now >= wait.deadline);
        self.group.for_profile = waiting;
        for wait in late {
            let _ = wait.end.send(Profiled::Late);
            self.run(grid.as_deref_mut(), now);
        }
        let (named, waiting) = std::mem::take(&mut self.group.infos)
            .into_iter()
            .partition(|wait| self.owners.contains_key(&wait.founder) || now >= wait.deadline);
        self.group.infos = waiting;
        for wait in named {
            let _ = wait.end.send(Founder::Go);
            self.run(grid.as_deref_mut(), now);
        }
        let (late, waiting) = std::mem::take(&mut self.group.joining)
            .into_iter()
            .partition(|join| now >= join.deadline);
        self.group.joining = waiting;
        for join in late {
            let _ = join.end.send(JoinEnd::Late {
                report: join.report,
                granted: join.granted,
                refused: join.refused,
            });
            self.run(grid.as_deref_mut(), now);
        }
        let (late, waiting) = std::mem::take(&mut self.group.leaving)
            .into_iter()
            .partition(|leave| now >= leave.deadline);
        self.group.leaving = waiting;
        for leave in late {
            let _ = leave.end.send(LeaveEnd::Late { refused: leave.refused });
            self.run(grid.as_deref_mut(), now);
        }
        let mut late = Vec::new();
        for (group, chat) in &self.group.sessions {
            if let Chat::Entering { deadline, .. } = chat {
                if now >= *deadline {
                    late.push(*group);
                }
            }
        }
        for group in late {
            if let Some(Chat::Entering { lines, .. }) = self.group.sessions.remove(&group) {
                let words = self
                    .group
                    .groups
                    .get(group)
                    .map_or_else(|| format!("the group {group}"), Membership::words);
                let limit = SESSION_LIMIT.as_secs();
                self.tell(format!(
                    "groups: the grid has not let the avatar into the chat session of {words} within {limit} s"
                ));
                let reason = format!("nothing said in {words}: the grid has not let the avatar into its chat session within {limit} s");
                for line in lines {
                    let _ = line.send(Session::Refused(reason.clone()));
                    self.run(grid.as_deref_mut(), now);
                }
            }
        }
        self.invitations_due(grid, now);
    }

    /// When `groups_due` next has something to do.
    pub(super) fn groups_deadline(&self) -> Option<Instant> {
        let group = &self.group;
        let early = group.early.iter().map(|early| early.deadline);
        let activating = group.activating.iter().map(|wait| wait.deadline);
        let profiles = group.for_profile.iter().map(|wait| wait.deadline);
        let infos = group.infos.iter().map(|wait| wait.deadline);
        let joining = group.joining.iter().map(|join| join.deadline);
        let leaving = group.leaving.iter().map(|leave| leave.deadline);
        let inviting = group.inviting.iter().map(|inviting| inviting.deadline);
        let sessions = group.sessions.values().filter_map(|chat| match chat {
            Chat::Entering { deadline, .. } => Some(*deadline),
            Chat::In => None,
        });
        early
            .chain(group.ask_again)
            .chain(group.refresh)
            .chain(activating)
            .chain(profiles)
            .chain(infos)
            .chain(joining)
            .chain(leaving)
            .chain(inviting)
            .chain(sessions)
            .min()
    }

    /// The session is over: whatever waited for the grid fails, one wait
    /// at a time with the tasks driven after each, and the groups are
    /// forgotten.
    pub(super) fn groups_lost(&mut self) {
        for early in std::mem::take(&mut self.group.early) {
            let _ = early.end.send(Listed::Lost);
            self.drive(None, None);
        }
        for wait in std::mem::take(&mut self.group.activating) {
            let _ = wait.end.send(Activated::Lost);
            self.drive(None, None);
        }
        for wait in std::mem::take(&mut self.group.for_profile) {
            let _ = wait.end.send(Profiled::Lost);
            self.drive(None, None);
        }
        for wait in std::mem::take(&mut self.group.infos) {
            let _ = wait.end.send(Founder::Lost);
            self.drive(None, None);
        }
        for join in std::mem::take(&mut self.group.joining) {
            let _ = join.end.send(JoinEnd::Lost);
            self.drive(None, None);
        }
        for leave in std::mem::take(&mut self.group.leaving) {
            let _ = leave.end.send(LeaveEnd::Lost);
            self.drive(None, None);
        }
        for (_, chat) in std::mem::take(&mut self.group.sessions) {
            if let Chat::Entering { lines, .. } = chat {
                for line in lines {
                    let _ = line.send(Session::Lost);
                    self.drive(None, None);
                }
            }
        }
        self.group.inviting.clear();
        self.group.settled.clear();
        self.group.ask_again = None;
        self.group.refresh = None;
        self.group.profiles.clear();
        self.group.asked.clear();
        self.group.groups.clear();
        self.group.session_changed = true;
    }
}

#[cfg(test)]
mod tests;

// ------------------------------------------------------------- the tasks

/// A `group` command of `origin` that came through `via`: the grid, the
/// region and `group invitations`; the list where the bot has none yet;
/// then the command.
pub(super) async fn group(cx: rt::Cx<ForCommands>, origin: Origin, via: Interface, request: GroupRequest, reply: Sender<Response>) {
    let command = request.name();
    let invitations = request == GroupRequest::Invitations;
    let refused = reply.clone();
    let begun = cx
        .with(move |lent| {
            step(lent, origin, command, &refused, |commands, grid, now| {
                commands.group_begun(grid, invitations, now)
            })
        })
        .await;
    let Some(list) = begun else { return };
    let waited = match list {
        None => false,
        Some(wait) => {
            if !list_came(wait, origin, command, &reply).await {
                return;
            }
            true
        }
    };
    match request {
        GroupRequest::List | GroupRequest::Invitations => {
            cx.with(move |lent| {
                step(lent, origin, command, &reply, |commands, _, _| {
                    let text = match invitations {
                        true => commands.invitations_text(),
                        false => Some(commands.group.groups.list_text()).filter(|text| !text.is_empty()),
                    };
                    Ok(Next::<()>::Answer(text))
                })
            })
            .await;
        }
        GroupRequest::Invite { group, avatar } => {
            let refused = reply.clone();
            let found = cx
                .with(move |lent| {
                    step(lent, origin, command, &refused, |commands, _, _| {
                        let group = commands.group.groups.named(&group).map_err(|e| e.to_string())?;
                        if !group.may_invite() {
                            return Err(format!("the avatar may not invite into {}", group.words()));
                        }
                        Ok(Next::Go((group.id, group.words())))
                    })
                })
                .await;
            if let Some((id, words)) = found {
                group_invite(cx, origin, id, words, avatar, reply).await;
            }
        }
        GroupRequest::Activate(given) => activate(&cx, origin, given, reply).await,
        GroupRequest::Chat { group, text } => chat(&cx, origin, group, text, reply).await,
        GroupRequest::Info(given) => info(&cx, origin, given, reply).await,
        GroupRequest::Join { group, pay } => join(&cx, origin, via, group, pay, waited, reply).await,
        GroupRequest::Leave(given) => leave(&cx, origin, given, reply).await,
    }
}

/// Whether the list came for a command of `origin` that waited for it;
/// one it did not come for is refused, as not connected when the session
/// was lost.
async fn list_came(wait: rt::Receiver<Listed>, origin: Origin, command: &str, reply: &Sender<Response>) -> bool {
    let reason = match wait.await {
        Some(Listed::There) => return true,
        Some(Listed::Late) => format!("the grid has not told the avatar's groups within {} s", GROUPS_LIMIT.as_secs()),
        Some(Listed::Lost) => NOT_CONNECTED.to_string(),
        None => return false,
    };
    refuse_from(origin, command, reply, reason);
    false
}

/// `group invite`: the avatar, then the invitation into `group`, named
/// `words`, whose right to invite into has been checked.
async fn group_invite(cx: rt::Cx<ForCommands>, origin: Origin, group: Uuid, words: String, to: String, reply: Sender<Response>) {
    let then: WithAvatar = Box::new(move |lent, id, name| lent.commands.invite(origin, lent.grid.as_deref_mut(), group, &words, id, &name));
    named(cx, origin, "group invite", to, reply, then).await;
}

/// `group activate`: the restriction, the group, the question to the
/// grid; the wait for the grid to name the active group; the answer.
async fn activate(cx: &rt::Cx<ForCommands>, origin: Origin, given: String, reply: Sender<Response>) {
    let command = "group activate";
    let refused = reply.clone();
    let asked = cx
        .with(move |lent| {
            step(lent, origin, command, &refused, |commands, grid, now| {
                commands.activate(origin, &given, grid, now).map(Next::Go)
            })
        })
        .await;
    let Some((wait, words)) = asked else { return };
    match wait.await {
        // `active_group` wrote the line.
        Some(Activated::Active(text)) => answer(&reply, Ok(text)),
        Some(Activated::Late) => {
            cx.with(move |lent| {
                if !origin.quiet() {
                    lent.commands
                        .tell(format!("{}: group activate {words}: not confirmed", origin.tag()));
                }
                let reason = format!(
                    "the grid has not confirmed within {} s that {words} is active",
                    ACTIVATE_LIMIT.as_secs()
                );
                answer(&reply, Err(reason));
            })
            .await;
        }
        Some(Activated::Lost) => refuse_from(origin, command, &reply, "the session was lost".to_string()),
        None => {}
    }
}

/// `group leave`: the group, the question, the line; the wait for the
/// grid to say the avatar left; the line and the answer.
async fn leave(cx: &rt::Cx<ForCommands>, origin: Origin, given: String, reply: Sender<Response>) {
    let refused = reply.clone();
    let asked = cx
        .with(move |lent| {
            step(lent, origin, "group leave", &refused, |commands, grid, now| {
                commands.leave(origin, &given, grid, now).map(Next::Go)
            })
        })
        .await;
    let Some((wait, words)) = asked else { return };
    let Some(end) = wait.await else { return };
    cx.with(move |lent| lent.commands.leave_ended(origin, &words, end, &reply)).await;
}

/// `group chat`: the text and the restriction, then the line said; or the
/// wait for the session and the line said after it. A line whose group
/// the avatar left meanwhile goes without an answer.
async fn chat(cx: &rt::Cx<ForCommands>, origin: Origin, group: String, text: String, reply: Sender<Response>) {
    let command = "group chat";
    let refused = reply.clone();
    let parked = cx
        .with(move |lent| {
            step(lent, origin, command, &refused, |commands, grid, now| {
                commands.group_chat(origin, &group, text, grid, now)
            })
        })
        .await;
    let Some((wait, group, text)) = parked else { return };
    match wait.await {
        Some(Session::In) => {
            cx.with(move |lent| {
                let said = match lent.grid.as_deref_mut() {
                    Some(grid) => lent.commands.say_in_group(group, &text, origin, grid, lent.now),
                    None => Err(NOT_CONNECTED.to_string()),
                };
                match said {
                    Ok(text) => answer(&reply, Ok(text)),
                    Err(reason) => refuse_from(origin, command, &reply, reason),
                }
            })
            .await;
        }
        Some(Session::Refused(reason)) => refuse_from(origin, command, &reply, reason),
        Some(Session::Lost) => refuse_from(origin, command, &reply, "the session was lost".to_string()),
        None => {}
    }
}

/// The profile a command of `origin` finds or waits for; one that does
/// not come is refused.
async fn profile_came(now: ProfileNow, origin: Origin, command: &str, reply: &Sender<Response>) -> Option<Profile> {
    let (group, wait) = match now {
        ProfileNow::Have(profile) => return Some(profile),
        ProfileNow::Wait(group, wait) => (group, wait),
    };
    let reason = match wait.await? {
        Profiled::Came(profile) => return Some(profile),
        Profiled::Late => format!(
            "the grid knows no group {group} or has not answered for it within {} s",
            PROFILE_LIMIT.as_secs()
        ),
        Profiled::Lost => "the session was lost".to_string(),
    };
    refuse_from(origin, command, reply, reason);
    None
}

/// `group info`: the group, its profile, the founder's name where the bot
/// has to ask for it, the answer.
async fn info(cx: &rt::Cx<ForCommands>, origin: Origin, given: String, reply: Sender<Response>) {
    let command = "group info";
    let refused = reply.clone();
    let asked = cx
        .with(move |lent| {
            step(lent, origin, command, &refused, |commands, grid, now| {
                let id = commands.group.groups.any(&given).map_err(|e| e.to_string())?;
                commands.profile_now(id, grid, now).map(Next::Go)
            })
        })
        .await;
    let Some(asked) = asked else { return };
    let Some(profile) = profile_came(asked, origin, command, &reply).await else {
        return;
    };
    let refused = reply.clone();
    let naming = cx
        .with(move |lent| step(lent, origin, command, &refused, |commands, _, now| Ok(commands.info(profile, now))))
        .await;
    let Some((wait, profile)) = naming else { return };
    match wait.await {
        Some(Founder::Go) => {
            cx.with(move |lent| answer(&reply, Ok(lent.commands.info_text(&profile)))).await;
        }
        Some(Founder::Lost) => refuse_from(origin, command, &reply, "the session was lost".to_string()),
        None => {}
    }
}

/// `group join`: the list once more where the avatar is in the group by
/// a list the command did not wait for; the profile; the join or the fee;
/// the wait for the grid to list the group; the line and the answer.
async fn join(
    cx: &rt::Cx<ForCommands>,
    origin: Origin,
    via: Interface,
    group: Uuid,
    pay: Option<u32>,
    waited: bool,
    reply: Sender<Response>,
) {
    let command = "group join";
    let mut waited = waited;
    let asked = loop {
        let refused = reply.clone();
        let begun = cx
            .with(move |lent| {
                step(lent, origin, command, &refused, |commands, grid, now| {
                    commands.join_begun(group, waited, grid, now)
                })
            })
            .await;
        match begun {
            None => return,
            Some(Ok(asked)) => break asked,
            Some(Err(list)) => {
                if !list_came(list, origin, command, &reply).await {
                    return;
                }
                waited = true;
            }
        }
    };
    let Some(profile) = profile_came(asked, origin, command, &reply).await else {
        return;
    };
    let refused = reply.clone();
    let sent = cx
        .with(move |lent| {
            step(lent, origin, command, &refused, |commands, grid, now| {
                commands.join(&profile, origin, via, pay, grid, now).map(Next::Go)
            })
        })
        .await;
    if let Some(sent) = sent {
        join_waits(cx, origin, sent, reply).await;
    }
}

/// The end of a join or an acceptance of `origin` that was sent: the wait
/// for the grid to list the group, then the line and the answer.
async fn join_waits(cx: &rt::Cx<ForCommands>, origin: Origin, sent: JoinSent, reply: Sender<Response>) {
    let JoinSent { wait, words } = sent;
    let Some(end) = wait.await else { return };
    cx.with(move |lent| lent.commands.join_ended(origin, &words, end, &reply)).await;
}

/// `accept group [WHO] [--pay SUM]` of `origin` that came through `via`,
/// named `command`: the invitation, the acceptance or the fee, then the
/// end of a join.
pub(super) async fn accept_group(
    cx: rt::Cx<ForCommands>,
    origin: Origin,
    via: Interface,
    command: &'static str,
    who: Option<String>,
    pay: Option<u32>,
    reply: Sender<Response>,
) {
    let refused = reply.clone();
    let sent = cx
        .with(move |lent| {
            step(lent, origin, command, &refused, |commands, grid, now| {
                commands
                    .accept_invitation(origin, via, who.as_deref(), pay, grid, now)
                    .map(Next::Go)
            })
        })
        .await;
    if let Some(sent) = sent {
        join_waits(&cx, origin, sent, reply).await;
    }
}
