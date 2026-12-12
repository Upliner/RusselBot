//! The `group` commands, invitations, group chat and group fees against a
//! fake grid.

use super::*;
use crate::commands::testing::{Call, FakeGrid};
use crate::groups::testing::{builders, dancers, member, profile};
use crate::payments::{Ledger, PaymentsConfig};
use crate::perms::Entry;
use crate::rlv::Restrictions;
use crate::txlog::Kind as TxKind;
use russel_protocol::names::Names;
use russel_protocol::udp::messages::POWER_INVITE;
use std::sync::mpsc::{self, Receiver};

/// 2026-12-01T12:00:00Z.
const T0: u64 = 1_796_126_400;

fn jane() -> Uuid {
    Uuid::from_bytes([0x33; 16])
}

fn john() -> Uuid {
    Uuid::from_bytes([0x34; 16])
}

fn invitation(byte: u8) -> Uuid {
    Uuid::from_bytes([0x1D, byte, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
}

fn night_owls() -> Uuid {
    Uuid::from_bytes([0x0E; 16])
}

/// A group the avatar is not in.
fn fishers() -> Uuid {
    Uuid::from_bytes([0xAB; 16])
}

fn ok(answer: &Receiver<Response>) -> Option<String> {
    match answer.try_recv() {
        Ok(Response::Ok(text)) => text,
        other => panic!("expected success, got {other:?}"),
    }
}

fn error(answer: &Receiver<Response>) -> String {
    match answer.try_recv() {
        Ok(Response::Error(reason)) => reason,
        other => panic!("expected an error, got {other:?}"),
    }
}

fn waits(answer: &Receiver<Response>) {
    assert!(answer.try_recv().is_err(), "answered already");
}

fn config() -> PaymentsConfig {
    PaymentsConfig {
        limit: Some(1000),
        renew: None,
        perms: [true, true, true, true],
        whitelist: None,
        blacklist: Vec::new(),
        unlimited: Vec::new(),
    }
}

/// The groups the avatar is in on most of these tests: `Builders`,
/// active and with the right to invite, and `Dancers`.
fn usual() -> Vec<Membership> {
    vec![
        member(builders(), "Builders", POWER_INVITE, true),
        member(dancers(), "Dancers", 0, true),
        member(night_owls(), "Night Owls", POWER_INVITE, false),
    ]
}

struct Rig {
    commands: Commands,
    grid: FakeGrid,
    now: Instant,
}

impl Rig {
    /// Logged in; the grid has not listed the groups yet.
    fn new() -> Rig {
        let mut commands = Commands::default();
        commands.set_clock(|| T0);
        Rig {
            commands,
            grid: FakeGrid::default(),
            now: Instant::now(),
        }
    }

    /// Logged in, in the usual groups, `Builders` active.
    fn listed() -> Rig {
        let mut rig = Rig::new();
        rig.list(usual());
        rig.commands.active_group(builders(), "", "Builders");
        rig.commands.take_told();
        rig
    }

    fn paying(config: PaymentsConfig) -> Rig {
        let mut rig = Rig::listed();
        rig.commands.set_payments(Some(config.clone()), Ledger::from_config(&config));
        rig
    }

    fn list(&mut self, groups: Vec<Membership>) {
        self.commands.groups_listed(groups, Some(&mut self.grid), self.now);
    }

    fn run_via(&mut self, via: Interface, request: Request) -> Receiver<Response> {
        let (reply, answer) = mpsc::channel();
        self.commands
            .handle_through(Origin::Operator, via, request, reply, Some(&mut self.grid), self.now);
        answer
    }

    fn run(&mut self, request: Request) -> Receiver<Response> {
        self.run_via(Interface::Ctl, request)
    }

    fn group(&mut self, request: GroupRequest) -> Receiver<Response> {
        self.run(Request::Group(request))
    }

    fn line(&mut self, line: &str) -> Receiver<Response> {
        let request = Request::decode(line.replace(' ', "\t").as_bytes()).unwrap();
        self.run(request)
    }

    fn calls(&mut self) -> Vec<Call> {
        std::mem::take(&mut self.grid.calls)
    }

    /// The lines written to the operator log since the last call. No
    /// handler acts here: an invitation that began to wait stays, and
    /// its line is among them.
    fn told(&mut self) -> Vec<String> {
        for arrival in self.commands.take_arrivals() {
            self.commands.tell_arrival(&arrival);
        }
        self.commands.take_told()
    }

    fn advance(&mut self, seconds: u64) {
        self.now += Duration::from_secs(seconds);
        self.commands.tick(self.now);
        self.commands.requests_due(Some(&mut self.grid), self.now);
        self.commands.money_due(Some(&mut self.grid), self.now);
    }

    fn profile(&mut self, profile: Profile) {
        self.commands.group_profile(profile, Some(&mut self.grid), self.now);
    }

    fn named(&mut self, id: Uuid, legacy: &str) {
        let names = Names {
            legacy: legacy.to_string(),
            display: String::new(),
        };
        self.commands.names_resolved(&[(id, names)], &[], Some(&mut self.grid), self.now);
    }

    fn records(&mut self) -> Vec<GroupMessage> {
        self.commands.take_group_records()
    }

    fn invited(&mut self, group: Uuid, id: Uuid, inviter: &str, fee: i32) {
        self.commands
            .group_invitation(group, id, inviter, fee, Some(&mut self.grid), self.now);
    }

    /// The query of the one avatar search sent since the last call.
    fn lookup(&mut self, name: &str) -> Uuid {
        match &self.calls()[..] {
            [Call::Find(query, asked)] if *asked == name.to_lowercase() => *query,
            other => panic!("expected one lookup of {name}, got {other:?}"),
        }
    }

    /// `pay 10 avatar JANE`, as payments are carried out.
    fn pay_jane(&mut self) -> Receiver<Response> {
        let (reply, answer) = mpsc::channel();
        let request = Request::Pay {
            amount: 10,
            payee: crate::control::PayTo::Avatar(jane().to_string()),
            description: None,
        };
        self.commands
            .money_command(Origin::Operator, Interface::Ctl, request, reply, Some(&mut self.grid), self.now);
        answer
    }
}

// ---------------------------------------------------- needing a region

#[test]
fn group_commands_need_the_avatar_in_a_region() {
    let mut rig = Rig::listed();
    rig.grid.offline = true;
    for line in [
        "group list",
        "group activate Builders",
        "group info Builders",
        "group invitations",
        "group chat Builders hello",
        "group leave Builders",
    ] {
        assert_eq!(error(&rig.line(line)), NOT_CONNECTED, "{line}");
    }
    let (reply, answer) = mpsc::channel();
    rig.commands
        .handle(Request::Group(GroupRequest::List), reply, None::<&mut FakeGrid>, rig.now);
    assert_eq!(error(&answer), NOT_CONNECTED);
    assert_eq!(rig.calls(), []);
}

#[test]
fn a_command_right_after_login_waits_for_the_groups() {
    let mut rig = Rig::new();
    let answer = rig.group(GroupRequest::List);
    waits(&answer);
    rig.advance(1);
    waits(&answer);
    rig.list(usual());
    let listed = ok(&answer).unwrap();
    assert_eq!(listed.lines().count(), 3);
    // One whose groups never come is told so.
    let mut late = Rig::new();
    let answer = late.group(GroupRequest::Activate("Builders".into()));
    late.advance(10);
    assert!(error(&answer).contains("has not told the avatar's groups within 10 s"));
    assert_eq!(late.calls(), []);
}

// ---------------------------------------------------------------- list

#[test]
fn group_list_lists_the_groups_with_their_flags() {
    let mut rig = Rig::listed();
    let listed = ok(&rig.group(GroupRequest::List)).unwrap();
    let lines: Vec<&str> = listed.lines().collect();
    assert_eq!(
        lines,
        [
            format!("{}\tactive,invite,notices\tBuilders", builders()),
            format!("{}\tnotices\tDancers", dancers()),
            format!("{}\tinvite\tNight Owls", night_owls()),
        ]
    );
    rig.list(Vec::new());
    assert_eq!(ok(&rig.group(GroupRequest::List)), None);
    // Listing leaves no line in the log.
    rig.told();
    ok(&rig.group(GroupRequest::List));
    assert_eq!(rig.told(), Vec::<String>::new());
}

#[test]
fn the_login_and_the_changes_of_the_groups_are_logged() {
    let mut rig = Rig::new();
    rig.commands.active_group(dancers(), "", "Dancers");
    rig.list(usual());
    let told = rig.told();
    assert!(
        told.iter().any(|line| line.contains("3 groups") && line.contains("\"Dancers\"")),
        "{told:?}"
    );
    rig.commands.group_dropped(dancers(), rig.now);
    let told = rig.told();
    assert!(
        told.iter().any(|line| line.contains("Dancers") && line.contains("no longer in")),
        "{told:?}"
    );
    rig.list(usual());
    let told = rig.told();
    assert!(
        told.iter().any(|line| line.contains("Dancers") && line.contains("is in")),
        "{told:?}"
    );
}

// ------------------------------------------------------------ activate

#[test]
fn group_activate_waits_for_the_grid_to_say_so() {
    let mut rig = Rig::listed();
    let answer = rig.line("group activate dancers");
    assert_eq!(rig.calls(), [Call::Activate(dancers())]);
    waits(&answer);
    // Another group's word does not answer it.
    rig.commands.active_group(builders(), "", "Builders");
    waits(&answer);
    rig.commands.active_group(dancers(), "Member", "Dancers");
    let text = ok(&answer).unwrap();
    assert!(text.contains("\"Dancers\"") && text.contains("Member"), "{text}");
    let told = rig.told();
    assert!(
        told.iter()
            .any(|line| line.contains("Dancers") && line.contains(&dancers().to_string()) && line.contains("active group now")),
        "{told:?}"
    );
    let listed = ok(&rig.group(GroupRequest::List)).unwrap();
    assert!(listed.contains(&format!("{}\tactive,notices\tDancers", dancers())), "{listed}");
    assert!(listed.contains(&format!("{}\tinvite,notices\tBuilders", builders())), "{listed}");
}

#[test]
fn group_activate_none_and_a_name_of_two_words() {
    let mut rig = Rig::listed();
    let answer = rig.line("group activate none");
    assert_eq!(rig.calls(), [Call::Activate(Uuid::nil())]);
    rig.commands.active_group(Uuid::nil(), "", "");
    assert_eq!(ok(&answer).unwrap(), "no group is active now");
    assert!(!ok(&rig.group(GroupRequest::List)).unwrap().contains("active"));
    let answer = rig.line("group activate Night Owls");
    assert_eq!(rig.calls(), [Call::Activate(night_owls())]);
    rig.advance(10);
    assert!(error(&answer).contains("has not confirmed"));
    assert!(rig.told().iter().any(|line| line.contains("not confirmed")));
}

#[test]
fn naming_a_group_that_is_not_one() {
    let mut rig = Rig::listed();
    assert!(error(&rig.line("group activate Build")).contains("\"Build\""));
    let other = Uuid::from_bytes([7; 16]);
    let reason = error(&rig.line(&format!("group chat {other} hello")));
    assert!(
        reason.contains("not in the group") && reason.contains(&other.to_string()),
        "{reason}"
    );
    let (a, b) = (Uuid::from_bytes([1; 16]), Uuid::from_bytes([2; 16]));
    rig.list(vec![member(a, "Friends", 0, true), member(b, "Friends", 0, true)]);
    let reason = error(&rig.line("group chat Friends hello"));
    assert!(reason.contains(&a.to_string()) && reason.contains(&b.to_string()), "{reason}");
    assert_eq!(rig.calls(), []);
}

// -------------------------------------------------------------- invite

#[test]
fn group_invite_invites_an_avatar_by_name() {
    let mut rig = Rig::listed();
    let answer = rig.group(GroupRequest::Invite {
        group: "Builders".into(),
        avatar: "Jane Doe".into(),
    });
    let query = rig.lookup("Jane Doe");
    waits(&answer);
    rig.commands
        .avatars_found(query, &[(jane(), "Jane Doe".into())], Some(&mut rig.grid), rig.now);
    assert_eq!(rig.calls(), [Call::Invite(builders(), jane())]);
    let text = ok(&answer).unwrap();
    assert!(
        text.contains("Jane Doe") && text.contains("Builders") && text.contains("does not report"),
        "{text}"
    );
    assert!(rig
        .told()
        .iter()
        .any(|line| line.contains("group invite") && line.contains("Jane Doe")));
}

#[test]
fn group_invite_is_refused_without_the_right_or_for_the_bot_itself() {
    let mut rig = Rig::listed();
    let reason = error(&rig.group(GroupRequest::Invite {
        group: "Dancers".into(),
        avatar: "Jane Doe".into(),
    }));
    assert!(reason.contains("may not invite into") && reason.contains("Dancers"), "{reason}");
    let own = rig.grid.own;
    let reason = error(&rig.group(GroupRequest::Invite {
        group: "Builders".into(),
        avatar: own.to_string(),
    }));
    assert!(reason.contains("own avatar"), "{reason}");
    assert_eq!(rig.calls(), []);
    let answer = rig.group(GroupRequest::Invite {
        group: "Builders".into(),
        avatar: "Nobody Here".into(),
    });
    let query = rig.lookup("Nobody Here");
    rig.commands.avatars_found(query, &[], Some(&mut rig.grid), rig.now);
    assert!(error(&answer).contains("Nobody Here"));
    assert_eq!(rig.calls(), []);
}

#[test]
fn group_invite_by_a_name_nobody_has_is_refused_however_its_search_ends() {
    for end in ["nobody", "failed", "timed out", "lost"] {
        let mut rig = Rig::listed();
        crate::commands::take_refusals();
        let answer = rig.group(GroupRequest::Invite {
            group: "Builders".into(),
            avatar: "Nobody Here".into(),
        });
        let query = rig.lookup("Nobody Here");
        waits(&answer);
        let reason = match end {
            "nobody" => {
                let found = [(jane(), "Jane Doe".to_string())];
                rig.commands.avatars_found(query, &found, Some(&mut rig.grid), rig.now);
                "the grid knows no avatar named \"Nobody Here\"".to_string()
            }
            "failed" => {
                rig.commands.lookup_failed(query, "HTTP 500");
                "the lookup of \"Nobody Here\" failed: HTTP 500".to_string()
            }
            "timed out" => {
                rig.commands.tick(rig.now + LOOKUP_LIMIT);
                "the grid did not answer the lookup of \"Nobody Here\" within 10 s".to_string()
            }
            _ => {
                rig.commands.session_lost();
                NOT_CONNECTED.to_string()
            }
        };
        assert_eq!(error(&answer), reason, "{end}");
        assert_eq!(
            crate::commands::take_refusals(),
            [format!("control: group invite refused: {reason}")],
            "{end}"
        );
        assert_eq!(rig.calls(), [], "{end}");
        assert_eq!(rig.commands.next_deadline(), None, "{end}");
    }
}

#[test]
fn group_invite_given_before_the_groups_are_known_searches_once_they_are() {
    let mut rig = Rig::new();
    let answer = rig.group(GroupRequest::Invite {
        group: "Builders".into(),
        avatar: "Jane Doe".into(),
    });
    waits(&answer);
    assert_eq!(rig.calls(), [], "nothing is searched for before the list");
    rig.list(usual());
    let query = rig.lookup("Jane Doe");
    waits(&answer);
    rig.commands
        .avatars_found(query, &[(jane(), "Jane Doe".into())], Some(&mut rig.grid), rig.now);
    assert_eq!(rig.calls(), [Call::Invite(builders(), jane())]);
    let text = ok(&answer).unwrap();
    assert!(text.starts_with(&format!("invited Jane Doe <{}> into", jane())), "{text}");
}

// ---------------------------------------------------------------- info

#[test]
fn group_info_of_a_group_the_avatar_is_not_in() {
    let mut rig = Rig::listed();
    let other = Uuid::from_bytes([0xAB; 16]);
    let answer = rig.line(&format!("group info {other}"));
    assert_eq!(rig.calls(), [Call::GroupProfile(other)]);
    rig.profile(profile(other, "Builders", 250, true));
    // The founder is named first.
    assert!(rig.commands.take_name_lookups().contains(&jane()));
    waits(&answer);
    rig.named(jane(), "Jane Doe");
    let text = ok(&answer).unwrap();
    for wanted in [
        "name: Builders",
        "founder: Jane Doe",
        "fee: L$250",
        "enrollment: open",
        "member: no",
    ] {
        assert!(text.contains(wanted), "{wanted}: {text}");
    }
    assert!(!text.contains("title:"));
    assert!(text.ends_with("charter: We build."));
    assert_eq!(rig.told(), Vec::<String>::new());
}

#[test]
fn group_info_names_the_founder_by_uuid_when_the_grid_does_not() {
    let mut rig = Rig::listed();
    let answer = rig.line("group info Builders");
    rig.profile(Profile {
        charter: "One\nTwo\nThree".into(),
        title: "Officer".into(),
        ..profile(builders(), "Builders", 0, false)
    });
    rig.advance(5);
    let text = ok(&answer).unwrap();
    assert!(text.contains(&format!("founder: {}", jane())), "{text}");
    assert!(text.contains("fee: none") && text.contains("member: yes") && text.contains("title: Officer"));
    assert!(text.ends_with("charter: One\\nTwo\\nThree"), "{text}");
}

#[test]
fn a_profile_the_grid_does_not_answer_for_fails_after_ten_seconds() {
    let mut rig = Rig::listed();
    let other = Uuid::from_bytes([0xAB; 16]);
    let answer = rig.line(&format!("group info {other}"));
    rig.advance(9);
    waits(&answer);
    rig.advance(1);
    let reason = error(&answer);
    assert!(reason.contains("knows no group") && reason.contains(&other.to_string()), "{reason}");
}

#[test]
fn info_then_join_asks_for_the_profile_once() {
    let mut rig = Rig::listed();
    let other = Uuid::from_bytes([0xAB; 16]);
    let info = rig.line(&format!("group info {other}"));
    assert_eq!(rig.calls(), [Call::GroupProfile(other)]);
    rig.profile(profile(other, "Fishers", 0, true));
    rig.advance(5);
    ok(&info);
    let join = rig.line(&format!("group join {other}"));
    assert_eq!(rig.calls(), [Call::Join(other)]);
    waits(&join);
}

// ---------------------------------------------------------------- join

#[test]
fn group_join_of_a_free_open_group() {
    let mut rig = Rig::new();
    rig.list(vec![member(builders(), "Builders", 0, true)]);
    let answer = rig.line(&format!("group join {}", dancers()));
    assert_eq!(rig.calls(), [Call::GroupProfile(dancers())]);
    rig.profile(profile(dancers(), "Dancers", 0, true));
    assert_eq!(rig.calls(), [Call::Join(dancers())]);
    waits(&answer);
    // The grid's yes comes before the list with the group: the command
    // waits for the list, so that one naming the group right after the
    // answer finds it.
    rig.commands.joined(dancers(), true, rig.now);
    waits(&answer);
    rig.list(vec![member(builders(), "Builders", 0, true), member(dancers(), "Dancers", 0, true)]);
    assert!(ok(&answer).unwrap().contains("joined \"Dancers\""));
    let _ = rig.line("group activate Dancers");
    assert_eq!(rig.calls(), [Call::Activate(dancers())]);
    let told = rig.told();
    assert!(
        told.iter().any(|line| line.contains("group join") && line.contains("sent")),
        "{told:?}"
    );
    assert!(told.iter().any(|line| line.contains("confirmed")), "{told:?}");
}

#[test]
fn a_join_is_confirmed_by_the_list_too() {
    let mut rig = Rig::new();
    rig.list(vec![]);
    let answer = rig.line(&format!("group join {}", dancers()));
    rig.profile(profile(dancers(), "Dancers", 0, true));
    rig.list(vec![member(dancers(), "Dancers", 0, true)]);
    assert!(ok(&answer).unwrap().contains("Dancers"));
}

#[test]
fn a_join_refused_or_unconfirmed_is_an_error() {
    let mut rig = Rig::new();
    rig.list(vec![]);
    let answer = rig.line(&format!("group join {}", dancers()));
    rig.profile(profile(dancers(), "Dancers", 0, true));
    rig.commands.joined(dancers(), false, rig.now);
    // The list is asked for, and decides: the avatar is not in it.
    waits(&answer);
    rig.advance(0);
    assert_eq!(rig.calls(), [Call::GroupProfile(dancers()), Call::Join(dancers()), Call::AskGroups]);
    rig.list(vec![]);
    let reason = error(&answer);
    assert!(reason.contains("refused") && reason.contains("Dancers"), "{reason}");
    // Without the list, the refusal after 10 seconds.
    let answer = rig.line(&format!("group join {}", dancers()));
    rig.commands.joined(dancers(), false, rig.now);
    rig.advance(10);
    let reason = error(&answer);
    assert!(reason.contains("refused") && reason.contains("has not told"), "{reason}");
    let answer = rig.line(&format!("group join {}", dancers()));
    rig.advance(14);
    waits(&answer);
    rig.advance(1);
    let reason = error(&answer);
    assert!(reason.contains("has not confirmed") && !reason.contains("accepted"), "{reason}");
    // The grid said yes and never listed the group.
    let answer = rig.line(&format!("group join {}", dancers()));
    rig.commands.joined(dancers(), true, rig.now);
    rig.advance(15);
    let reason = error(&answer);
    assert!(
        reason.contains("has not confirmed") && reason.contains("accepted the join"),
        "{reason}"
    );
}

#[test]
fn group_join_is_refused_for_a_closed_group_or_a_member() {
    let mut rig = Rig::listed();
    let other = Uuid::from_bytes([0xAB; 16]);
    let answer = rig.line(&format!("group join {other}"));
    rig.profile(profile(other, "Club", 0, false));
    assert!(error(&answer).contains("takes an invitation"));
    // A member by what the bot holds: the grid is asked first.
    let answer = rig.line(&format!("group join {}", builders()));
    waits(&answer);
    rig.advance(0);
    assert_eq!(rig.calls(), [Call::GroupProfile(other), Call::AskGroups]);
    rig.list(usual());
    assert!(error(&answer).contains("already"));
    assert_eq!(rig.calls(), []);
}

// ------------------------------------------- groups the grid did not drop

/// What Second Life does: the avatar is ejected from `Dancers` and the bot
/// is told nothing but an IM.
fn ejected_unsaid() -> Vec<Membership> {
    usual().into_iter().filter(|group| group.id != dancers()).collect()
}

#[test]
fn a_leave_refused_for_a_group_the_avatar_was_ejected_from_succeeds() {
    let mut rig = Rig::listed();
    let answer = rig.line("group leave Dancers");
    rig.commands.left(dancers(), false, rig.now);
    waits(&answer);
    rig.advance(0);
    assert_eq!(rig.calls(), [Call::Leave(dancers()), Call::AskGroups]);
    rig.list(ejected_unsaid());
    let text = ok(&answer).unwrap();
    assert!(text.contains("not in \"Dancers\"") && text.contains("any more"), "{text}");
    assert!(!ok(&rig.group(GroupRequest::List)).unwrap().contains("Dancers"));
    let told = rig.told();
    assert!(
        told.iter().any(|line| line.contains("no longer in") && line.contains("Dancers")),
        "{told:?}"
    );
    assert!(
        told.iter().any(|line| line.contains("group leave") && line.contains("confirmed")),
        "{told:?}"
    );
}

#[test]
fn a_join_into_a_group_the_avatar_was_ejected_from_asks_first() {
    let mut rig = Rig::listed();
    let answer = rig.line(&format!("group join {}", dancers()));
    waits(&answer);
    rig.advance(0);
    assert_eq!(rig.calls(), [Call::AskGroups]);
    rig.list(ejected_unsaid());
    // Not a member: the join goes on, with the profile.
    assert_eq!(rig.calls(), [Call::GroupProfile(dancers())]);
    rig.profile(profile(dancers(), "Dancers", 0, true));
    assert_eq!(rig.calls(), [Call::Join(dancers())]);
    rig.list(usual());
    assert!(ok(&answer).unwrap().contains("joined \"Dancers\""));
    // No answer to the question: the command fails as an early one does.
    let answer = rig.line(&format!("group join {}", builders()));
    rig.advance(0);
    assert_eq!(rig.calls(), [Call::AskGroups]);
    rig.advance(10);
    assert!(error(&answer).contains("has not told"));
}

#[test]
fn a_join_refused_for_a_group_the_avatar_is_in_succeeds() {
    let mut rig = Rig::paying(config());
    rig.list(usual());
    // The bot holds the avatar out of Fishers; the grid knows better.
    let answer = join_with_fee(&mut rig, Interface::Ctl, "250");
    rig.commands.joined(fishers(), false, rig.now);
    rig.advance(0);
    assert_eq!(rig.calls(), [Call::GroupProfile(fishers()), Call::Join(fishers()), Call::AskGroups]);
    rig.list(with_fishers());
    let text = ok(&answer).unwrap();
    assert!(
        text.contains("already") && text.contains("Fishers") && text.contains("was not paid"),
        "{text}"
    );
    let records = rig.commands.take_records();
    assert_eq!((records[0].kind, records[0].counted), (TxKind::Failed, 0));
}

// --------------------------------------------------------------- leave

#[test]
fn group_leave_leaves_a_group_by_name() {
    let mut rig = Rig::listed();
    let answer = rig.line("group leave dancers");
    assert_eq!(rig.calls(), [Call::Leave(dancers())]);
    waits(&answer);
    let told = rig.told();
    assert!(
        told.iter()
            .any(|line| line.contains("group leave") && line.contains(&dancers().to_string()) && line.contains("sent")),
        "{told:?}"
    );
    // Another group's answer does not end it.
    rig.commands.left(builders(), true, rig.now);
    waits(&answer);
    rig.commands.left(dancers(), true, rig.now);
    assert_eq!(ok(&answer).unwrap(), format!("left \"Dancers\" <{}>", dancers()));
    let told = rig.told();
    assert!(
        told.iter().any(|line| line.contains("group leave") && line.contains("confirmed")),
        "{told:?}"
    );
    assert!(
        told.iter().any(|line| line.contains("no longer in") && line.contains("Dancers")),
        "{told:?}"
    );
    // The list right after the answer, before the grid's drop.
    assert!(!ok(&rig.group(GroupRequest::List)).unwrap().contains("Dancers"));
    // The drop that follows changes nothing and says nothing.
    rig.commands.group_dropped(dancers(), rig.now);
    assert_eq!(rig.told(), Vec::<String>::new());
}

#[test]
fn a_leave_is_confirmed_by_the_drop_or_the_list() {
    let mut rig = Rig::listed();
    let answer = rig.line("group leave Night Owls");
    assert_eq!(rig.calls(), [Call::Leave(night_owls())]);
    rig.commands.group_dropped(night_owls(), rig.now);
    assert!(ok(&answer).unwrap().contains("Night Owls"));
    let answer = rig.line("group leave Dancers");
    // A list that still has the group does not confirm it.
    rig.list(usual().into_iter().filter(|group| group.id != night_owls()).collect());
    waits(&answer);
    rig.list(vec![member(builders(), "Builders", POWER_INVITE, true)]);
    assert!(ok(&answer).unwrap().contains("Dancers"));
}

#[test]
fn group_leave_of_a_group_the_avatar_is_not_in() {
    let mut rig = Rig::listed();
    let other = Uuid::from_bytes([7; 16]);
    let reason = error(&rig.line(&format!("group leave {other}")));
    assert!(
        reason.contains("not in the group") && reason.contains(&other.to_string()),
        "{reason}"
    );
    assert!(error(&rig.line("group leave Build")).contains("\"Build\""));
    assert_eq!(rig.calls(), []);
}

#[test]
fn leaving_the_active_group_leaves_none_active() {
    let mut rig = Rig::listed();
    let answer = rig.line("group leave Builders");
    assert_eq!(rig.calls(), [Call::Leave(builders())]);
    rig.commands.left(builders(), true, rig.now);
    assert!(ok(&answer).unwrap().contains("Builders"));
    // At once, and after the drop and the update the grid then sends.
    let listed = ok(&rig.group(GroupRequest::List)).unwrap();
    assert!(!listed.contains("Builders") && !listed.contains("active"), "{listed}");
    rig.commands.group_dropped(builders(), rig.now);
    rig.commands.active_group(Uuid::nil(), "", "");
    let listed = ok(&rig.group(GroupRequest::List)).unwrap();
    assert!(!listed.contains("Builders") && !listed.contains("active"), "{listed}");
}

#[test]
fn a_leave_refused_or_unconfirmed_is_an_error() {
    let mut rig = Rig::listed();
    let answer = rig.line("group leave Builders");
    rig.commands.left(builders(), false, rig.now);
    // The list is asked for, and decides: the avatar is still in it.
    waits(&answer);
    rig.advance(0);
    assert_eq!(rig.calls(), [Call::Leave(builders()), Call::AskGroups]);
    rig.list(usual());
    let reason = error(&answer);
    assert!(reason.contains("refused") && reason.contains("Builders"), "{reason}");
    assert!(ok(&rig.group(GroupRequest::List)).unwrap().contains("Builders"));
    assert!(rig
        .told()
        .iter()
        .any(|line| line.contains("group leave") && line.contains("not confirmed")));
    let answer = rig.line("group leave Builders");
    rig.advance(14);
    waits(&answer);
    rig.advance(1);
    assert!(error(&answer).contains("has not confirmed"));
    // And with the session.
    let answer = rig.line("group leave Builders");
    rig.commands.groups_lost();
    assert!(error(&answer).contains("session was lost"));
}

#[test]
fn a_leave_forgets_the_chat_session() {
    let mut rig = Rig::listed();
    let answer = rig.line("group chat Dancers hello");
    assert_eq!(rig.calls(), [Call::StartSession(dancers())]);
    rig.commands.group_session(dancers(), true, "", Some(&mut rig.grid), rig.now);
    ok(&answer);
    rig.calls();
    rig.line("group leave Dancers");
    rig.commands.group_dropped(dancers(), rig.now);
    assert_eq!(rig.calls(), [Call::Leave(dancers())]);
    // In again, from a viewer a while later: the session is entered anew.
    rig.advance(10);
    rig.list(vec![member(dancers(), "Dancers", 0, true)]);
    rig.line("group chat Dancers hello again");
    assert_eq!(rig.calls(), [Call::StartSession(dancers())]);
}

// ------------------------------------------------- lists that come late

/// `Dancers` left and joined again, with the profile the join needs.
fn left_and_joined_again(rig: &mut Rig) {
    let answer = rig.line("group leave Dancers");
    rig.commands.left(dancers(), true, rig.now);
    ok(&answer);
    let answer = rig.line(&format!("group join {}", dancers()));
    rig.profile(profile(dancers(), "Dancers", 0, true));
    rig.commands.joined(dancers(), true, rig.now);
    rig.list(usual());
    ok(&answer);
    assert_eq!(
        rig.calls(),
        [Call::Leave(dancers()), Call::GroupProfile(dancers()), Call::Join(dancers())]
    );
    rig.told();
}

#[test]
fn a_list_or_a_drop_from_before_a_rejoin_is_held_back() {
    let mut rig = Rig::listed();
    left_and_joined_again(&mut rig);
    // What the grid made of the leave arrives after the join.
    let without: Vec<Membership> = usual().into_iter().filter(|group| group.id != dancers()).collect();
    rig.list(without.clone());
    rig.commands.group_dropped(dancers(), rig.now);
    assert!(ok(&rig.group(GroupRequest::List)).unwrap().contains("Dancers"));
    assert_eq!(rig.told(), Vec::<String>::new());
    let answer = rig.line("group activate Dancers");
    assert_eq!(rig.calls(), [Call::Activate(dancers())]);
    rig.commands.active_group(dancers(), "", "Dancers");
    ok(&answer);
    // The moment over, the list is asked for again, and its answer holds.
    rig.advance(4);
    assert_eq!(rig.calls(), []);
    rig.advance(1);
    assert_eq!(rig.calls(), [Call::AskGroups]);
    rig.list(usual());
    assert!(ok(&rig.group(GroupRequest::List)).unwrap().contains("Dancers"));
    rig.advance(10);
    assert_eq!(rig.calls(), []);
}

#[test]
fn a_list_from_before_a_leave_is_held_back() {
    let mut rig = Rig::listed();
    let answer = rig.line("group leave Dancers");
    rig.commands.left(dancers(), true, rig.now);
    ok(&answer);
    rig.told();
    rig.list(usual());
    assert!(!ok(&rig.group(GroupRequest::List)).unwrap().contains("Dancers"));
    assert_eq!(rig.told(), Vec::<String>::new());
    // Other changes in the same list are taken.
    let mut more = usual();
    more.push(member(fishers(), "Fishers", 0, true));
    rig.list(more);
    let listed = ok(&rig.group(GroupRequest::List)).unwrap();
    assert!(listed.contains("Fishers") && !listed.contains("Dancers"), "{listed}");
    rig.advance(5);
    assert_eq!(rig.calls(), [Call::Leave(dancers()), Call::AskGroups]);
}

#[test]
fn the_grid_is_believed_again_after_the_moment() {
    let mut rig = Rig::listed();
    left_and_joined_again(&mut rig);
    // An ejection a while after the join is taken at once.
    rig.advance(5);
    assert_eq!(rig.calls(), []);
    rig.commands.group_dropped(dancers(), rig.now);
    assert!(!ok(&rig.group(GroupRequest::List)).unwrap().contains("Dancers"));
    rig.advance(10);
    assert_eq!(rig.calls(), []);
}

#[test]
fn an_ejection_right_after_a_join_is_taken_once_asked_again() {
    let mut rig = Rig::listed();
    left_and_joined_again(&mut rig);
    rig.commands.group_dropped(dancers(), rig.now);
    assert!(ok(&rig.group(GroupRequest::List)).unwrap().contains("Dancers"));
    rig.advance(5);
    assert_eq!(rig.calls(), [Call::AskGroups]);
    rig.list(usual().into_iter().filter(|group| group.id != dancers()).collect());
    assert!(!ok(&rig.group(GroupRequest::List)).unwrap().contains("Dancers"));
    assert!(rig
        .told()
        .iter()
        .any(|line| line.contains("no longer in") && line.contains("Dancers")));
}

#[test]
fn a_new_join_or_leave_is_not_held_back() {
    let mut rig = Rig::listed();
    left_and_joined_again(&mut rig);
    // Leaving again at once: the drop is the answer, not a late word.
    let answer = rig.line("group leave Dancers");
    rig.commands.group_dropped(dancers(), rig.now);
    ok(&answer);
    assert!(!ok(&rig.group(GroupRequest::List)).unwrap().contains("Dancers"));
}

#[test]
fn a_sum_for_a_free_group_pays_nothing() {
    let mut rig = Rig::new();
    rig.list(vec![]);
    let answer = rig.line(&format!("group join {} --pay 100", dancers()));
    rig.profile(profile(dancers(), "Dancers", 0, true));
    assert_eq!(rig.calls(), [Call::GroupProfile(dancers()), Call::Join(dancers())]);
    rig.commands.joined(dancers(), true, rig.now);
    rig.list(vec![member(dancers(), "Dancers", 0, true)]);
    ok(&answer);
    assert!(rig.commands.take_records().is_empty());
}

// ------------------------------------------------------------ group fees

/// The usual groups and `Fishers`, as the grid lists them after the join.
fn with_fishers() -> Vec<Membership> {
    let mut list = usual();
    list.push(member(fishers(), "Fishers", 0, true));
    list
}

/// Starts a join of `Fishers` with its fee of L$250 and `--pay`, via `via`.
fn join_with_fee(rig: &mut Rig, via: Interface, pay: &str) -> Receiver<Response> {
    let request = Request::decode(format!("group\tjoin\t{}\t--pay\t{pay}", fishers()).as_bytes()).unwrap();
    let answer = rig.run_via(via, request);
    rig.profile(profile(fishers(), "Fishers", 250, true));
    answer
}

fn report(rig: &mut Rig, success: bool, amount: i32, balance: i32) {
    let info = russel_protocol::udp::messages::TransactionInfo {
        kind: 1004,
        source: rig.grid.own,
        source_group: false,
        dest: fishers(),
        dest_group: true,
        amount,
        item: String::new(),
    };
    let description = if success { "" } else { "Insufficient funds" };
    let own = rig.grid.own;
    rig.commands
        .money_report(Uuid::nil(), balance, success, description, Some(&info), own);
}

#[test]
fn a_fee_is_paid_by_joining_with_pay() {
    let mut rig = Rig::paying(config());
    let answer = join_with_fee(&mut rig, Interface::Ctl, "300");
    assert_eq!(rig.calls(), [Call::GroupProfile(fishers()), Call::Join(fishers())]);
    report(&mut rig, true, 250, 750);
    rig.commands.joined(fishers(), true, rig.now);
    waits(&answer);
    rig.list(with_fishers());
    let text = ok(&answer).unwrap();
    assert!(
        text.contains("Fishers") && text.contains("L$250") && text.contains("L$750"),
        "{text}"
    );
    let records = rig.commands.take_records();
    assert_eq!(records.len(), 1);
    assert_eq!(
        (
            records[0].kind,
            records[0].amount,
            records[0].code,
            records[0].party,
            records[0].party_group
        ),
        (TxKind::Paid, 250, 1004, Some(fishers()), true)
    );
    assert_eq!(records[0].text, "Fee to join Fishers");
    assert!(rig.commands.limit_text().contains("750"), "{}", rig.commands.limit_text());
}

#[test]
fn a_fee_reported_twice_is_recorded_once() {
    // Second Life sends the report of a fee twice, with one transaction id.
    let mut rig = Rig::paying(config());
    let answer = join_with_fee(&mut rig, Interface::Ctl, "250");
    rig.calls();
    let info = russel_protocol::udp::messages::TransactionInfo {
        kind: 1004,
        source: rig.grid.own,
        source_group: false,
        dest: fishers(),
        dest_group: true,
        amount: 250,
        item: String::new(),
    };
    let (own, id) = (rig.grid.own, Uuid::from_bytes([0x7A; 16]));
    let text = "You paid Fishers L$250.";
    rig.commands.money_report(id, 750, true, text, Some(&info), own);
    rig.commands.money_report(id, 750, true, text, Some(&info), own);
    rig.list(with_fishers());
    assert!(ok(&answer).unwrap().contains("L$750"));
    let records = rig.commands.take_records();
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!((records[0].kind, records[0].counted), (TxKind::Paid, 250));
    // Another transaction is recorded.
    rig.commands
        .money_report(Uuid::from_bytes([0x7B; 16]), 740, true, text, Some(&info), own);
    assert_eq!(rig.commands.take_records().len(), 1);
}

#[test]
fn a_fee_without_a_sum_or_with_too_little_sends_nothing() {
    let mut rig = Rig::paying(config());
    let answer = rig.line(&format!("group join {}", fishers()));
    rig.profile(profile(fishers(), "Fishers", 250, true));
    let reason = error(&answer);
    assert!(reason.contains("L$250") && reason.contains("--pay"), "{reason}");
    let answer = join_with_fee(&mut rig, Interface::Ctl, "100");
    assert!(error(&answer).contains("L$250"));
    assert_eq!(rig.calls(), [Call::GroupProfile(fishers())]);
}

#[test]
fn a_fee_is_paid_only_from_an_interface_that_may_pay() {
    let mut rig = Rig::paying(PaymentsConfig {
        perms: [true, false, false, false],
        ..config()
    });
    let answer = join_with_fee(&mut rig, Interface::Web, "250");
    assert!(error(&answer).contains("payments are not enabled for `web`"));
    let answer = join_with_fee(&mut rig, Interface::Xmpp, "250");
    assert!(error(&answer).contains("`xmpp`"));
    let mut none = Rig::listed();
    let answer = join_with_fee(&mut none, Interface::Ctl, "250");
    assert!(error(&answer).contains("no `[payments]` table"));
    assert!(!rig.calls().iter().chain(&none.calls()).any(|call| matches!(call, Call::Join(_))));
}

#[test]
fn a_fee_is_held_to_the_lists_the_limit_and_the_balance() {
    // Only the group's UUID matches it.
    let mut rig = Rig::paying(PaymentsConfig {
        whitelist: Some(vec![Entry::Id(builders())]),
        ..config()
    });
    let answer = join_with_fee(&mut rig, Interface::Ctl, "250");
    assert!(error(&answer).contains("whitelist"));
    let mut rig = Rig::paying(PaymentsConfig {
        blacklist: vec![Entry::Id(fishers())],
        ..config()
    });
    assert!(error(&join_with_fee(&mut rig, Interface::Ctl, "250")).contains("blacklist"));
    // Over the limit.
    let mut rig = Rig::paying(PaymentsConfig {
        limit: Some(100),
        ..config()
    });
    let reason = error(&join_with_fee(&mut rig, Interface::Ctl, "250"));
    assert!(reason.contains("L$100"), "{reason}");
    // Not enough money.
    let mut rig = Rig::paying(config());
    report_balance(&mut rig, 100);
    let reason = error(&join_with_fee(&mut rig, Interface::Ctl, "250"));
    assert!(reason.contains("has L$100"), "{reason}");
    assert!(!rig.calls().iter().any(|call| matches!(call, Call::Join(_))));
}

fn report_balance(rig: &mut Rig, balance: i32) {
    let own = rig.grid.own;
    rig.commands.money_report(Uuid::nil(), balance, true, "", None, own);
}

#[test]
fn one_payment_at_a_time_with_fees() {
    let mut rig = Rig::paying(config());
    let first = join_with_fee(&mut rig, Interface::Ctl, "250");
    waits(&first);
    let pay = rig.pay_jane();
    let reason = error(&pay);
    assert!(reason.contains("under way") && reason.contains("Fishers"), "{reason}");
    // Even once the join is confirmed, until the report comes.
    rig.commands.joined(fishers(), true, rig.now);
    rig.list(with_fishers());
    let text = ok(&first).unwrap();
    assert!(text.contains("counts as paid"), "{text}");
    let pay = rig.pay_jane();
    assert!(error(&pay).contains("under way"));
    // The 15 seconds over, the fee is unconfirmed and keeps counting.
    rig.advance(15);
    let records = rig.commands.take_records();
    assert_eq!(records.len(), 1);
    assert_eq!(
        (records[0].kind, records[0].counted, records[0].balance),
        (TxKind::Unconfirmed, 250, None)
    );
    assert_eq!(records[0].text, "Fee to join Fishers");
    assert!(rig.commands.limit_text().contains("750"));
}

#[test]
fn a_fee_reported_and_no_join_is_an_error_when_the_time_is_up() {
    let mut rig = Rig::paying(config());
    let answer = join_with_fee(&mut rig, Interface::Ctl, "250");
    report(&mut rig, true, 250, 750);
    waits(&answer);
    rig.advance(15);
    let reason = error(&answer);
    assert!(reason.contains("was paid") && reason.contains("has not confirmed"), "{reason}");
}

#[test]
fn a_refused_join_or_a_failed_fee_stops_counting() {
    let mut rig = Rig::paying(config());
    let answer = join_with_fee(&mut rig, Interface::Ctl, "250");
    rig.commands.joined(fishers(), false, rig.now);
    rig.list(usual());
    assert!(error(&answer).contains("refused"));
    let records = rig.commands.take_records();
    assert_eq!((records[0].kind, records[0].counted), (TxKind::Failed, 0));
    assert!(records[0].text.starts_with("Fee to join Fishers: "), "{}", records[0].text);
    assert!(rig.commands.limit_text().contains("1000"));
    let answer = join_with_fee(&mut rig, Interface::Ctl, "250");
    report(&mut rig, false, 250, 100);
    assert!(error(&answer).contains("Insufficient funds"));
    let records = rig.commands.take_records();
    assert_eq!((records[0].kind, records[0].counted), (TxKind::Failed, 0));
    assert!(rig.commands.limit_text().contains("1000"));
}

#[test]
fn nothing_heard_of_a_fee_leaves_it_counting() {
    let mut rig = Rig::paying(config());
    let answer = join_with_fee(&mut rig, Interface::Ctl, "250");
    rig.advance(15);
    let reason = error(&answer);
    assert!(reason.contains("was sent") && reason.contains("counts as paid"), "{reason}");
    assert_eq!(rig.commands.take_records()[0].kind, TxKind::Unconfirmed);
    // The session's loss and the bot's stop leave the same record.
    let answer = join_with_fee(&mut rig, Interface::Ctl, "250");
    rig.commands.session_lost();
    assert!(error(&answer).contains("counts as paid"));
    assert_eq!(rig.commands.take_records()[0].kind, TxKind::Unconfirmed);
    let mut rig = Rig::paying(config());
    let _answer = join_with_fee(&mut rig, Interface::Ctl, "250");
    rig.commands.money_stop();
    assert_eq!(rig.commands.take_records()[0].kind, TxKind::Unconfirmed);
}

// ---------------------------------------------------------- group chat

#[test]
fn the_first_line_enters_the_session_and_later_ones_go_at_once() {
    let mut rig = Rig::listed();
    let answer = rig.line("group chat Builders see you at eight");
    assert_eq!(rig.calls(), [Call::StartSession(builders())]);
    waits(&answer);
    let second = rig.line("group chat Builders and again");
    assert_eq!(rig.calls(), []);
    rig.commands.group_session(builders(), true, "", Some(&mut rig.grid), rig.now);
    assert_eq!(
        rig.calls(),
        [
            Call::GroupChat(builders(), "see you at eight".into()),
            Call::GroupChat(builders(), "and again".into())
        ]
    );
    assert!(ok(&answer).unwrap().contains("Builders"));
    ok(&second);
    let records = rig.records();
    assert_eq!(records.len(), 2);
    assert_eq!(
        (records[0].kind, records[0].group, records[0].group_name.as_str(), records[0].time),
        (grouplog::Kind::ChatOut, builders(), "Builders", T0)
    );
    assert_eq!(records[0].avatar, Some(rig.grid.own));
    let answer = rig.line("group chat Builders now");
    assert_eq!(rig.calls(), [Call::GroupChat(builders(), "now".into())]);
    ok(&answer);
    let told = rig.told();
    assert!(told.iter().any(|line| line.contains("entering the chat session")), "{told:?}");
    assert!(
        told.iter().any(|line| line.contains("group chat") && line.contains("sent")),
        "{told:?}"
    );
}

#[test]
fn a_session_refused_or_unanswered_says_nothing() {
    let mut rig = Rig::listed();
    let answer = rig.line("group chat Builders hello");
    rig.calls();
    rig.commands
        .group_session(builders(), false, "You are not a member", Some(&mut rig.grid), rig.now);
    assert!(error(&answer).contains("You are not a member"));
    assert_eq!(rig.calls(), []);
    assert!(rig.told().iter().any(|line| line.contains("You are not a member")));
    let answer = rig.line("group chat Builders hello");
    rig.advance(10);
    assert!(error(&answer).contains("within 10 s"));
    // A late answer sends nothing.
    rig.commands.group_session(builders(), true, "", Some(&mut rig.grid), rig.now);
    assert_eq!(rig.calls(), [Call::StartSession(builders())]);
    assert!(rig.records().is_empty());
}

#[test]
fn parked_lines_fail_with_the_session() {
    let mut rig = Rig::listed();
    let answer = rig.line("group chat Builders hello");
    rig.commands.session_lost();
    assert!(error(&answer).contains("session was lost"));
    assert!(rig.records().is_empty());
}

#[test]
fn group_chat_refuses_what_is_empty_or_too_long() {
    let mut rig = Rig::listed();
    let long = "x".repeat(2000);
    let reason = error(&rig.group(GroupRequest::Chat {
        group: "Builders".into(),
        text: long,
    }));
    assert!(reason.contains("1023") && reason.contains("Builders"), "{reason}");
    assert!(error(&rig.group(GroupRequest::Chat {
        group: "Builders".into(),
        text: " ".into(),
    }))
    .contains("no text"));
    assert_eq!(rig.calls(), []);
    assert!(rig.records().is_empty());
    let refusals = crate::commands::take_refusals();
    assert!(
        refusals.iter().any(|line| line.contains("Builders") && line.contains("1023")),
        "{refusals:?}"
    );
}

#[test]
fn lines_of_the_avatars_groups_are_recorded_and_others_dropped() {
    let mut rig = Rig::listed();
    rig.commands.session_offered(builders(), Some(&mut rig.grid));
    assert_eq!(rig.calls(), [Call::TakeUp(builders())]);
    rig.commands
        .group_line(builders(), jane(), "Jane Doe", "anyone around?", Some(&mut rig.grid));
    rig.commands
        .group_line(builders(), jane(), "Jane Doe", "say hello", Some(&mut rig.grid));
    // A conference's line.
    let conference = Uuid::from_bytes([0xCC; 16]);
    rig.commands.session_offered(conference, Some(&mut rig.grid));
    rig.commands
        .group_line(conference, jane(), "Jane Doe", "hi both", Some(&mut rig.grid));
    let records = rig.records();
    assert_eq!(records.len(), 2);
    assert_eq!(
        (
            records[0].kind,
            records[0].group_name.as_str(),
            records[0].avatar,
            records[0].avatar_name.as_str()
        ),
        (grouplog::Kind::Chat, "Builders", Some(jane()), "Jane Doe")
    );
    assert_eq!(records[0].text, "anyone around?");
    // Nothing is said, and the session counts as entered.
    assert_eq!(rig.calls(), []);
    let answer = rig.line("group chat Builders hi");
    assert_eq!(rig.calls(), [Call::GroupChat(builders(), "hi".into())]);
    ok(&answer);
    // Without the service nothing is taken up.
    rig.grid.no_chat_sessions = true;
    rig.commands.session_offered(dancers(), Some(&mut rig.grid));
    assert_eq!(rig.calls(), []);
}

#[test]
fn notices_are_recorded_with_their_parts() {
    let mut rig = Rig::listed();
    let bucket = crate::grouplog::testing::bucket(Some("Agenda"));
    rig.commands
        .group_notice(builders(), Some(jane()), "Jane Doe", "Meeting|Tonight at eight", &bucket, None);
    rig.commands.group_notice(
        builders(),
        None,
        "Jane Doe",
        "Tonight",
        &crate::grouplog::testing::bucket(None),
        Some(1_796_122_800),
    );
    let records = rig.records();
    assert_eq!(records[0].kind, grouplog::Kind::Notice);
    assert_eq!(
        (
            records[0].subject.as_str(),
            records[0].text.as_str(),
            records[0].attachment.as_str()
        ),
        ("Meeting", "Tonight at eight", "Agenda")
    );
    assert_eq!(
        (records[0].group_name.as_str(), records[0].time, records[0].offline),
        ("Builders", T0, false)
    );
    assert_eq!(
        (records[1].subject.as_str(), records[1].time, records[1].offline),
        ("", 1_796_122_800, true)
    );
    assert_eq!(records[1].avatar, None);
    // One marked as stored that was sent a moment ago is live, as OpenSim
    // sends every notice.
    rig.commands
        .group_notice(builders(), None, "Jane Doe", "Now", &[], Some((T0 - 2) as u32));
    let records = rig.records();
    assert_eq!((records[0].time, records[0].offline), (T0, false));
    // Nothing is answered or taken.
    assert_eq!(rig.calls(), []);
}

// ------------------------------------------------------------------ RLV

/// A collar holds these restrictions.
fn hold(rig: &mut Rig, commands: &str) {
    let mut kept = Restrictions::default();
    let collar = crate::rlv::Who::Object(Uuid::from_bytes([0xC0; 16]));
    for text in commands.split(',') {
        let (behaviour, option) = match text.split_once(':') {
            Some((behaviour, option)) => (behaviour, Some(option)),
            None => (text, None),
        };
        kept.set(collar, "Collar", behaviour, option);
    }
    rig.grid.kept = kept;
}

#[test]
fn setgroup_refuses_group_activate_and_nothing_else() {
    let mut rig = Rig::listed();
    hold(&mut rig, "setgroup");
    let reason = error(&rig.line("group activate Dancers"));
    assert!(reason.contains("setgroup"), "{reason}");
    assert!(error(&rig.line("group activate none")).contains("setgroup"));
    assert_eq!(rig.calls(), []);
    ok(&rig.group(GroupRequest::List));
    // Leaving, the active group too, is not refused, as viewers allow it.
    rig.line("group leave Builders");
    assert_eq!(rig.calls(), [Call::Leave(builders())]);
}

#[test]
fn sendim_holds_back_group_chat_before_the_session() {
    let mut rig = Rig::listed();
    hold(&mut rig, "sendim,sendim:Builders");
    let answer = rig.line("group chat Builders hello");
    assert_eq!(rig.calls(), [Call::StartSession(builders())]);
    waits(&answer);
    let reason = error(&rig.line("group chat Dancers hello"));
    assert!(reason.contains("sendim"), "{reason}");
    assert_eq!(rig.calls(), []);
}

#[test]
fn recvim_hides_a_line_and_not_a_notice() {
    let mut rig = Rig::listed();
    hold(&mut rig, "recvim");
    rig.commands
        .group_line(builders(), jane(), "Jane Doe", "are you there?", Some(&mut rig.grid));
    rig.commands
        .group_notice(builders(), None, "Jane Doe", "Meeting|Tonight", &[], None);
    let records = rig.records();
    assert_eq!(records[0].text, "(blocked by RLV: recvim)");
    assert_eq!(records[1].text, "Tonight");
    assert_eq!(rig.calls(), []);
}

// ------------------------------------------------------- what is to fire

/// A handler's command, held to the restrictions as the bot's own.
const HANDLER: Origin = Origin::Handler(crate::handler::Standing::Held);

impl Rig {
    /// What is to fire of the group messages since the last call.
    fn firing(&mut self) -> Vec<GroupFiring> {
        self.commands.take_group_firing()
    }

    /// `group chat` as a command of `origin`.
    fn chat_as(&mut self, origin: Origin, group: &str, text: &str) -> Receiver<Response> {
        let (reply, answer) = mpsc::channel();
        let request = Request::Group(GroupRequest::Chat {
            group: group.to_string(),
            text: text.to_string(),
        });
        self.commands
            .handle_through(origin, Interface::Ctl, request, reply, Some(&mut self.grid), self.now);
        answer
    }
}

#[test]
fn a_line_that_is_heard_is_to_fire_as_it_was_recorded() {
    let mut rig = Rig::listed();
    rig.commands
        .group_line(builders(), jane(), "Jane Doe", "anyone around?", Some(&mut rig.grid));
    rig.commands.group_line(builders(), Uuid::nil(), "", "hello", Some(&mut rig.grid));
    let records = rig.records();
    assert_eq!(records.len(), 2);
    assert_eq!(
        rig.firing(),
        [GroupFiring::Heard(records[0].clone()), GroupFiring::Heard(records[1].clone())]
    );
    // Taken once.
    assert_eq!(rig.firing(), []);
}

#[test]
fn a_blocked_line_leaves_a_record_and_nothing_to_fire() {
    let mut rig = Rig::listed();
    hold(&mut rig, "recvim");
    rig.commands
        .group_line(builders(), jane(), "Jane Doe", "are you there?", Some(&mut rig.grid));
    let records = rig.records();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].text, "(blocked by RLV: recvim)");
    assert_eq!(rig.firing(), []);
    // A line whose real text is the replacement is not taken for one.
    let mut rig = Rig::listed();
    rig.commands
        .group_line(builders(), jane(), "Jane Doe", "(blocked by RLV: recvim)", Some(&mut rig.grid));
    let records = rig.records();
    assert_eq!(rig.firing(), [GroupFiring::Heard(records[0].clone())]);
    // A group that is excepted is heard.
    let mut rig = Rig::listed();
    hold(&mut rig, "recvim,recvim:Builders");
    rig.commands
        .group_line(builders(), jane(), "Jane Doe", "hello", Some(&mut rig.grid));
    rig.commands.group_line(dancers(), jane(), "Jane Doe", "hello", Some(&mut rig.grid));
    let records = rig.records();
    assert_eq!(
        (records[0].text.as_str(), records[1].text.as_str()),
        ("hello", "(blocked by RLV: recvim)")
    );
    assert_eq!(rig.firing(), [GroupFiring::Heard(records[0].clone())]);
}

#[test]
fn a_line_of_a_conference_leaves_neither() {
    let mut rig = Rig::listed();
    let conference = Uuid::from_bytes([0xCC; 16]);
    rig.commands
        .group_line(conference, jane(), "Jane Doe", "hi both", Some(&mut rig.grid));
    assert!(rig.records().is_empty());
    assert_eq!(rig.firing(), []);
}

#[test]
fn a_notice_under_recvim_leaves_both() {
    let mut rig = Rig::listed();
    hold(&mut rig, "recvim");
    let bucket = crate::grouplog::testing::bucket(Some("Agenda"));
    rig.commands
        .group_notice(builders(), Some(jane()), "Jane Doe", "Meeting|Tonight at eight", &bucket, None);
    // A stored one, of a group the bot does not list.
    rig.commands
        .group_notice(fishers(), None, "Jane Doe", "Tonight", &[], Some(1_796_122_800));
    let records = rig.records();
    assert_eq!(records.len(), 2);
    assert_eq!(
        (records[0].text.as_str(), records[0].subject.as_str()),
        ("Tonight at eight", "Meeting")
    );
    assert_eq!((records[1].offline, records[1].group_name.as_str()), (true, ""));
    assert_eq!(
        rig.firing(),
        [GroupFiring::Heard(records[0].clone()), GroupFiring::Heard(records[1].clone())]
    );
}

#[test]
fn a_line_said_at_once_and_one_said_after_the_session_was_entered_each_leave_one_with_their_origin() {
    let mut rig = Rig::listed();
    // Nobody has spoken in `Builders`: the lines wait for the session.
    let first = rig.chat_as(Origin::Operator, "Builders", "see you at eight");
    let second = rig.chat_as(HANDLER, "Builders", "and again");
    waits(&first);
    waits(&second);
    assert!(rig.records().is_empty());
    assert_eq!(rig.firing(), []);
    rig.commands.group_session(builders(), true, "", Some(&mut rig.grid), rig.now);
    ok(&first);
    ok(&second);
    let records = rig.records();
    assert_eq!(records.len(), 2);
    assert_eq!(
        rig.firing(),
        [
            GroupFiring::Said(records[0].clone(), Origin::Operator),
            GroupFiring::Said(records[1].clone(), HANDLER)
        ]
    );
    // In the session a line goes out at once.
    ok(&rig.chat_as(Origin::Page, "Builders", "now"));
    let records = rig.records();
    assert_eq!(records[0].kind, grouplog::Kind::ChatOut);
    assert_eq!(rig.firing(), [GroupFiring::Said(records[0].clone(), Origin::Page)]);
}

#[test]
fn a_refused_group_chat_leaves_nothing_to_fire() {
    let mut rig = Rig::listed();
    // A group the avatar is not in.
    error(&rig.line("group chat Fishers hello"));
    // Held back by RLV.
    hold(&mut rig, "sendim");
    assert!(error(&rig.line("group chat Builders hello")).contains("sendim"));
    rig.grid.kept = Restrictions::default();
    // No text.
    error(&rig.chat_as(Origin::Operator, "Builders", " "));
    // A session the grid refuses, and one it does not answer for.
    let answer = rig.line("group chat Builders hello");
    rig.commands
        .group_session(builders(), false, "You are not a member", Some(&mut rig.grid), rig.now);
    error(&answer);
    let answer = rig.line("group chat Builders hello");
    rig.advance(10);
    error(&answer);
    // A line the grid does not take.
    rig.commands
        .group_line(builders(), jane(), "Jane Doe", "first", Some(&mut rig.grid));
    rig.records();
    rig.firing();
    rig.grid.offline = true;
    error(&rig.line("group chat Builders hello"));
    assert!(rig.records().is_empty());
    assert_eq!(rig.firing(), []);
}

// ---------------------------------------------------------- invitations

#[test]
fn an_invitation_is_an_arrival_once_its_group_and_its_inviter_are_looked_up() {
    let mut rig = Rig::listed();
    let other = Uuid::from_bytes([0xAB; 16]);
    rig.invited(other, invitation(1), "Jane Doe", 250);
    rig.calls();
    assert_eq!(rig.commands.take_arrivals(), []);
    rig.profile(profile(other, "Fishers", 250, true));
    // The grid finds no avatar of that name in time.
    rig.advance(10);
    let arrivals = rig.commands.take_arrivals();
    assert_eq!(arrivals.len(), 1);
    assert_eq!(arrivals[0].event.name(), "request:group");
    let crate::events::Event::Request(request) = &arrivals[0].event else {
        panic!("{:?}", arrivals[0].event)
    };
    assert_eq!((request.number, request.sender.as_ref()), (arrivals[0].number, None));
    let crate::events::Asked::Group { group, fee, inviter_name } = &request.asked else {
        panic!("{:?}", request.asked)
    };
    assert_eq!((group.uuid, group.name.as_deref()), (other, Some("Fishers")));
    assert_eq!((*fee, inviter_name.as_str()), (250, "Jane Doe"));
    // Its line is today's, written when the bot has it written.
    assert_eq!(rig.commands.take_told(), [] as [String; 0]);
    rig.commands.tell_arrival(&arrivals[0]);
    assert_eq!(
        rig.commands.take_told(),
        [format!(
            "invitation from Jane Doe into \"Fishers\" <{other}>, which costs L$250 to join: waits, as joining costs L$250; \
             `rslbot ctl accept group {other} --pay 250` accepts it"
        )]
    );
}

/// Three invitations wait: Jane Doe's into `Builders` with a fee of
/// L$250, John Roe's into the free `Dancers`, and Jane Doe's into the
/// free `Fishers`.
fn three_waiting() -> Rig {
    let mut rig = Rig::new();
    rig.list(vec![]);
    let fishers = Uuid::from_bytes([0xAB; 16]);
    for (group, name, byte, inviter, inviter_id, fee) in [
        (builders(), "Builders", 1, "Jane Doe", jane(), 250),
        (dancers(), "Dancers", 2, "John Roe", john(), 0),
        (fishers, "Fishers", 3, "Jane Doe", jane(), 0),
    ] {
        rig.invited(group, invitation(byte), inviter, fee);
        let calls = rig.calls();
        let query = calls
            .iter()
            .find_map(|call| match call {
                Call::Find(query, _) => Some(*query),
                _ => None,
            })
            .unwrap_or_default();
        rig.profile(profile(group, name, fee, false));
        rig.commands
            .avatars_found(query, &[(inviter_id, inviter.into())], Some(&mut rig.grid), rig.now);
    }
    rig.calls();
    rig.told();
    rig
}

#[test]
fn group_invitations_lists_what_waits() {
    let mut rig = three_waiting();
    let listed = ok(&rig.group(GroupRequest::Invitations)).unwrap();
    let lines: Vec<&str> = listed.lines().collect();
    assert_eq!(lines[0], format!("{}\t250\t{}\tJane Doe\tBuilders", builders(), jane()));
    assert_eq!(lines[1], format!("{}\t0\t{}\tJohn Roe\tDancers", dancers(), john()));
    assert_eq!(rig.told(), Vec::<String>::new());
    let mut rig = Rig::listed();
    assert_eq!(ok(&rig.group(GroupRequest::Invitations)), None);
    // One whose inviter and group are not known yet.
    rig.invited(Uuid::from_bytes([0xAB; 16]), invitation(9), "Jane Doe", 0);
    rig.advance(10);
    let listed = ok(&rig.group(GroupRequest::Invitations)).unwrap();
    assert!(listed.ends_with("\t0\t?\tJane Doe\t?"), "{listed}");
}

#[test]
fn accept_group_takes_the_one_invitation_named() {
    let mut rig = three_waiting();
    let answer = rig.line("accept group dancers");
    assert_eq!(rig.calls(), [Call::Answer(dancers(), invitation(2), true)]);
    waits(&answer);
    rig.list(vec![member(dancers(), "Dancers", 0, true)]);
    let text = ok(&answer).unwrap();
    assert!(text.contains("Dancers") && text.contains("John Roe"), "{text}");
    // By the inviter, who sent two: refused, listing both.
    let reason = error(&rig.line("accept group jane.doe"));
    assert!(
        reason.contains("2 invitations") && reason.contains(&builders().to_string()),
        "{reason}"
    );
    assert!(reason.contains("Fishers"), "{reason}");
    // Without WHO while two wait.
    assert!(error(&rig.line("accept group")).contains("2 invitations"));
    assert_eq!(rig.calls(), []);
    // Nobody named.
    let reason = error(&rig.run(Request::Accept {
        kind: "group".into(),
        who: Some("John Roe".into()),
        pay: None,
        only: None,
    }));
    assert!(reason.contains("`group`") && reason.contains("John Roe"), "{reason}");
    let told = rig.told();
    assert!(
        told.iter().any(|line| line.contains("accept group") && line.contains("Dancers")),
        "{told:?}"
    );
}

#[test]
fn accept_group_by_inviter_and_only_one_waiting() {
    let mut rig = Rig::new();
    rig.list(vec![]);
    rig.invited(dancers(), invitation(2), "John Roe", 0);
    rig.calls();
    rig.profile(profile(dancers(), "Dancers", 0, true));
    rig.advance(10);
    rig.calls();
    let answer = rig.line("accept group");
    assert_eq!(rig.calls(), [Call::Answer(dancers(), invitation(2), true)]);
    rig.advance(15);
    assert!(error(&answer).contains("has not confirmed"));
    // Forgotten once answered.
    assert!(error(&rig.line("accept group")).contains("no request of kind `group`"));
}

#[test]
fn two_groups_of_one_name_are_listed_with_their_uuids() {
    let mut rig = Rig::new();
    rig.list(vec![]);
    let (a, b) = (Uuid::from_bytes([1; 16]), Uuid::from_bytes([2; 16]));
    for (group, byte) in [(a, 1), (b, 2)] {
        rig.invited(group, invitation(byte), "Jane Doe", 0);
        rig.profile(profile(group, "Friends", 0, true));
    }
    rig.advance(10);
    rig.calls();
    let reason = error(&rig.line("accept group Friends"));
    assert!(reason.contains(&a.to_string()) && reason.contains(&b.to_string()), "{reason}");
}

#[test]
fn accept_group_pays_the_fee_of_an_invitation() {
    let mut rig = three_waiting();
    rig.commands.set_payments(Some(config()), Ledger::from_config(&config()));
    // Without a sum it keeps waiting.
    let reason = error(&rig.line("accept group Builders"));
    assert!(reason.contains("L$250") && reason.contains("--pay"), "{reason}");
    assert_eq!(rig.calls(), []);
    let answer = rig.line("accept group --pay 250 Builders");
    assert_eq!(rig.calls(), [Call::Answer(builders(), invitation(1), true)]);
    let info = russel_protocol::udp::messages::TransactionInfo {
        kind: 1004,
        source: rig.grid.own,
        source_group: false,
        dest: builders(),
        dest_group: true,
        amount: 250,
        item: String::new(),
    };
    let own = rig.grid.own;
    rig.commands
        .money_report(Uuid::nil(), 750, true, "You paid L$250 to join a group.", Some(&info), own);
    rig.list(vec![member(builders(), "Builders", 0, true)]);
    let text = ok(&answer).unwrap();
    assert!(text.contains("Builders") && text.contains("L$250"), "{text}");
    let records = rig.commands.take_records();
    assert_eq!(records[0].text, "You paid L$250 to join a group.");
}

#[test]
fn a_fee_of_an_invitation_refused_for_the_limit_keeps_it_waiting() {
    let mut rig = three_waiting();
    let limited = PaymentsConfig {
        limit: Some(100),
        ..config()
    };
    rig.commands.set_payments(Some(limited.clone()), Ledger::from_config(&limited));
    let reason = error(&rig.line("accept group Builders --pay 250"));
    assert!(reason.contains("L$100"), "{reason}");
    assert!(ok(&rig.group(GroupRequest::Invitations)).unwrap().contains("Builders"));
    let blocked = PaymentsConfig {
        blacklist: vec![Entry::Id(builders())],
        ..config()
    };
    rig.commands.set_payments(Some(blocked.clone()), Ledger::from_config(&blocked));
    assert!(error(&rig.line("accept group Builders --pay 250")).contains("blacklist"));
    // The inviter on the unlimited list does not make the fee unlimited.
    let unlimited = PaymentsConfig {
        unlimited: vec![Entry::parse("Jane Doe").unwrap()],
        limit: Some(100),
        ..config()
    };
    rig.commands.set_payments(Some(unlimited.clone()), Ledger::from_config(&unlimited));
    assert!(error(&rig.line("accept group Builders --pay 250")).contains("L$100"));
    assert_eq!(rig.calls(), []);
}

#[test]
fn decline_group_declines_and_forgets() {
    let mut rig = three_waiting();
    let text = ok(&rig.line("decline group Dancers")).unwrap();
    assert!(text.contains("John Roe") && text.contains("Dancers"), "{text}");
    assert_eq!(rig.calls(), [Call::Answer(dancers(), invitation(2), false)]);
    assert!(!ok(&rig.group(GroupRequest::Invitations)).unwrap().contains("Dancers"));
    assert!(rig.told().iter().any(|line| line.contains("decline group")));
}

#[test]
fn a_handlers_decline_of_an_invitation_writes_no_line_of_the_bots() {
    let mut rig = three_waiting();
    rig.told();
    let (reply, answer) = mpsc::channel();
    let request = Request::Decline {
        kind: "group".to_string(),
        who: Some(dancers().to_string()),
    };
    let origin = Origin::Handler(crate::handler::Standing::Held);
    rig.commands.handle_from(origin, request, reply, Some(&mut rig.grid), rig.now);
    assert!(ok(&answer).unwrap().contains("Dancers"));
    assert_eq!(rig.calls(), [Call::Answer(dancers(), invitation(2), false)]);
    assert_eq!(rig.told(), [] as [String; 0]);
    // The operator's has its line still.
    ok(&rig.line("decline group Builders"));
    let told = rig.told();
    assert!(told.len() == 1 && told[0].contains("decline group"), "{told:?}");
}

#[test]
fn invitations_that_wait_are_replaced_forgotten_and_bounded() {
    let mut rig = Rig::new();
    rig.list(vec![]);
    rig.invited(builders(), invitation(1), "Jane Doe", 0);
    rig.invited(builders(), invitation(2), "John Roe", 0);
    rig.advance(10);
    let listed = ok(&rig.group(GroupRequest::Invitations)).unwrap();
    assert_eq!(listed.lines().count(), 1);
    assert!(listed.contains("John Roe"));
    // Decided apart, the newer one still takes the place of the older.
    rig.invited(builders(), invitation(3), "Jane Doe", 0);
    rig.advance(10);
    let listed = ok(&rig.group(GroupRequest::Invitations)).unwrap();
    assert_eq!(listed.lines().count(), 1);
    assert!(listed.contains("Jane Doe"));
    // Joined another way.
    rig.list(vec![member(builders(), "Builders", 0, true)]);
    assert_eq!(ok(&rig.group(GroupRequest::Invitations)), None);
    // The bound of 100, the oldest going.
    for n in 0..101u8 {
        rig.invited(Uuid::from_bytes([n; 16]), invitation(n), "Jane Doe", 0);
    }
    rig.advance(10);
    let listed = ok(&rig.group(GroupRequest::Invitations)).unwrap();
    assert_eq!(listed.lines().count(), 100);
    assert!(!listed.contains(&Uuid::from_bytes([0; 16]).to_string()));
    // Lost with the session.
    rig.commands.session_lost();
    rig.list(vec![]);
    assert_eq!(ok(&rig.group(GroupRequest::Invitations)), None);
}

#[test]
fn the_page_is_told_when_the_groups_or_invitations_change() {
    let mut rig = Rig::new();
    rig.commands.groups_session_began();
    assert!(rig.commands.take_groups_changed());
    assert!(!rig.commands.take_groups_changed());
    rig.list(usual());
    assert!(rig.commands.take_groups_changed());
    rig.list(usual());
    assert!(!rig.commands.take_groups_changed());
    rig.invited(dancers(), invitation(1), "Jane Doe", 0);
    assert!(!rig.commands.take_groups_changed(), "not before it waits");
    rig.advance(10);
    assert!(rig.commands.take_groups_changed());
    rig.commands.active_group(builders(), "", "");
    assert!(rig.commands.take_groups_changed());
    rig.commands.session_lost();
    assert!(rig.commands.take_groups_changed());
}

#[test]
fn group_commands_leave_the_placement_alone() {
    let mut rig = Rig::listed();
    for line in [
        "group activate Dancers",
        "group list",
        "group invitations",
        "group chat Builders hi",
    ] {
        rig.line(line);
    }
    rig.commands.active_group(dancers(), "", "");
    assert!(!rig.commands.take_manual());
}

// ------------------------------------------- fees and a handler's payment

/// `pay 10 avatar JANE` as a handler's command.
fn handler_pays_jane(rig: &mut Rig) -> Receiver<Response> {
    let (reply, answer) = mpsc::channel();
    let request = Request::Pay {
        amount: 10,
        payee: crate::control::PayTo::Avatar(jane().to_string()),
        description: None,
    };
    let origin = Origin::Handler(crate::handler::Standing::Held);
    rig.commands
        .money_command(origin, Interface::Handler, request, reply, Some(&mut rig.grid), rig.now);
    answer
}

#[test]
fn a_handlers_payment_waits_for_a_fee() {
    let mut rig = Rig::paying(config());
    let join = join_with_fee(&mut rig, Interface::Ctl, "250");
    waits(&join);
    rig.calls();
    let pay = handler_pays_jane(&mut rig);
    waits(&pay);
    rig.commands.take_name_lookups();
    report(&mut rig, true, 250, 750);
    // The fee was the operator's.
    let records = rig.commands.take_transactions();
    assert_eq!(records.len(), 1);
    assert_eq!(
        (records[0].0.kind, records[0].1),
        (TxKind::Paid, Some(crate::events::SentBy::Operator))
    );
    rig.advance(0);
    // Its turn: the name of the payee is asked for.
    assert_eq!(rig.commands.take_name_lookups(), [jane()]);
    waits(&pay);
}

#[test]
fn a_fee_while_a_handlers_payment_waits_is_refused() {
    let mut rig = Rig::paying(config());
    let first = rig.pay_jane();
    let held = handler_pays_jane(&mut rig);
    waits(&first);
    waits(&held);
    let join = join_with_fee(&mut rig, Interface::Ctl, "250");
    let reason = error(&join);
    assert!(reason.contains("under way"), "{reason}");
}

// ======================================================================
// The waits as they were found before the commands moved onto the
// runtime: each way each wait can end, with its answer, its lines, what
// the grid was asked and what `next_deadline` names.

/// A group as the operator log and the answers name it.
fn words(id: Uuid, name: &str) -> String {
    format!("\"{name}\" <{id}>")
}

/// The answer a command was given, as `Ok` of its text or `Err` of the
/// reason; a panic when there is none.
fn outcome(answer: &Receiver<Response>) -> Result<String, String> {
    match answer.try_recv() {
        Ok(Response::Ok(text)) => Ok(text.unwrap_or_default()),
        Ok(Response::Error(reason)) => Err(reason),
        other => panic!("expected an answer, got {other:?}"),
    }
}

/// A command dropped without an answer.
fn dropped(answer: &Receiver<Response>) {
    assert_eq!(answer.try_recv(), Err(mpsc::TryRecvError::Disconnected));
}

impl Rig {
    /// The refusals written to the operator log since the last call.
    fn refusals(&mut self) -> Vec<String> {
        crate::commands::take_refusals()
    }

    fn deadline(&self) -> Option<Instant> {
        self.commands.next_deadline()
    }

    /// When `next_deadline` names, in seconds from `from`.
    fn due_in(&self, from: Instant) -> Option<u64> {
        self.deadline().map(|at| at.duration_since(from).as_secs())
    }

    /// The grid lists the groups, and the bot is handed no grid.
    fn list_without_grid(&mut self, groups: Vec<Membership>) {
        self.commands.groups_listed(groups, None::<&mut FakeGrid>, self.now);
    }

    fn lose(&mut self) {
        self.commands.session_lost();
    }

    /// Nothing written or asked since the last look.
    fn quiet(&mut self) {
        assert_eq!(self.told(), Vec::<String>::new());
        assert_eq!(self.refusals(), Vec::<String>::new());
        assert_eq!(self.calls(), []);
    }
}

// --------------------------------------------------- the wait for the list

/// The command of an `Early`: a line, or `group invite` of Jane Doe,
/// whose name has a space.
fn early_request(line: &str) -> Request {
    match line {
        "group invite Builders Jane Doe" => Request::Group(GroupRequest::Invite {
            group: "Builders".into(),
            avatar: "Jane Doe".into(),
        }),
        line => Request::decode(line.replace(' ', "\t").as_bytes()).unwrap(),
    }
}

/// A command given before the list, and what it does once the list is
/// there: what the grid is asked, the lines, its answer (`None` while it
/// waits) and in how many seconds from the list `next_deadline` falls.
struct Early {
    line: String,
    name: &'static str,
    calls: Vec<Call>,
    told: Vec<String>,
    answer: Option<Result<String, String>>,
    due: Option<u64>,
}

fn early_ones() -> Vec<Early> {
    let listed = format!(
        "{}\tactive,invite,notices\tBuilders\n{}\tnotices\tDancers\n{}\tinvite\tNight Owls",
        builders(),
        dancers(),
        night_owls()
    );
    vec![
        Early {
            line: "group list".into(),
            name: "group list",
            calls: vec![],
            told: vec![],
            answer: Some(Ok(listed)),
            due: None,
        },
        Early {
            line: "group activate Dancers".into(),
            name: "group activate",
            calls: vec![Call::Activate(dancers())],
            told: vec![],
            answer: None,
            due: Some(10),
        },
        Early {
            line: "group invite Builders Jane Doe".into(),
            name: "group invite",
            calls: vec![Call::Find(Uuid::from_u128(1), "jane doe".into())],
            told: vec![],
            answer: None,
            due: Some(10),
        },
        Early {
            line: "group chat Builders hello".into(),
            name: "group chat",
            calls: vec![Call::StartSession(builders())],
            told: vec![format!("groups: entering the chat session of {}", words(builders(), "Builders"))],
            answer: None,
            due: Some(10),
        },
        Early {
            line: "group info Dancers".into(),
            name: "group info",
            calls: vec![Call::GroupProfile(dancers())],
            told: vec![],
            answer: None,
            due: Some(10),
        },
        Early {
            line: format!("group join {}", fishers()),
            name: "group join",
            calls: vec![Call::GroupProfile(fishers())],
            told: vec![],
            answer: None,
            due: Some(10),
        },
        Early {
            line: "group leave Dancers".into(),
            name: "group leave",
            calls: vec![Call::Leave(dancers())],
            told: vec![format!("control: group leave {}: sent", words(dancers(), "Dancers"))],
            answer: None,
            due: Some(15),
        },
    ]
}

/// The usual groups announced, as the first list writes them.
fn first_list_told() -> String {
    format!(
        "groups: the grid lists 3 groups of the avatar; the active group is {}",
        words(builders(), "Builders")
    )
}

#[test]
fn each_command_given_before_the_list_is_carried_out_or_refused_by_how_the_wait_ends() {
    for early in early_ones() {
        let line = early.line.as_str();
        let request = || early_request(line);
        // The list comes.
        let mut rig = Rig::new();
        rig.commands.active_group(builders(), "", "Builders");
        rig.refusals();
        let t0 = rig.now;
        let answer = rig.run(request());
        waits(&answer);
        rig.quiet();
        assert_eq!(rig.due_in(t0), Some(10), "{line}");
        rig.advance(1);
        waits(&answer);
        rig.quiet();
        let t1 = rig.now;
        rig.list(usual());
        assert_eq!(rig.calls(), early.calls, "{line}");
        let mut told = vec![first_list_told()];
        told.extend(early.told.clone());
        assert_eq!(rig.told(), told, "{line}");
        assert_eq!(rig.refusals(), Vec::<String>::new(), "{line}");
        match &early.answer {
            None => waits(&answer),
            Some(wanted) => assert_eq!(&outcome(&answer), wanted, "{line}"),
        }
        assert_eq!(rig.due_in(t1), early.due, "{line}");

        // The list comes, and the bot is handed no grid.
        let mut rig = Rig::new();
        rig.refusals();
        let answer = rig.run(request());
        rig.list_without_grid(usual());
        assert_eq!(outcome(&answer), Err(NOT_CONNECTED.to_string()), "{line}");
        assert_eq!(
            rig.refusals(),
            [format!("control: {} refused: {NOT_CONNECTED}", early.name)],
            "{line}"
        );
        assert_eq!(rig.calls(), [], "{line}");
        assert_eq!(rig.deadline(), None, "{line}");

        // The session is lost.
        let mut rig = Rig::new();
        rig.refusals();
        let answer = rig.run(request());
        rig.lose();
        assert_eq!(outcome(&answer), Err(NOT_CONNECTED.to_string()), "{line}");
        assert_eq!(
            rig.refusals(),
            [format!("control: {} refused: {NOT_CONNECTED}", early.name)],
            "{line}"
        );
        assert_eq!(rig.told(), Vec::<String>::new(), "{line}");
        assert_eq!(rig.deadline(), None, "{line}");

        // No list comes.
        let mut rig = Rig::new();
        rig.refusals();
        let answer = rig.run(request());
        rig.advance(9);
        waits(&answer);
        rig.advance(1);
        let reason = "the grid has not told the avatar's groups within 10 s".to_string();
        assert_eq!(outcome(&answer), Err(reason.clone()), "{line}");
        assert_eq!(rig.refusals(), [format!("control: {} refused: {reason}", early.name)], "{line}");
        assert_eq!(rig.told(), Vec::<String>::new(), "{line}");
        assert_eq!(rig.calls(), [], "{line}");
        assert_eq!(rig.deadline(), None, "{line}");
    }
    // `group invitations` waits for nothing.
    let mut rig = Rig::new();
    assert_eq!(outcome(&rig.line("group invitations")), Ok(String::new()));
    rig.quiet();
    assert_eq!(rig.deadline(), None);
}

// --------------------------------------------------------- the activation

#[test]
fn an_activation_ends_by_its_group_named_by_none_by_the_time_or_by_the_session() {
    let dancers_words = words(dancers(), "Dancers");
    // Confirmed by the grid naming its group, not by its naming another.
    let mut rig = Rig::listed();
    rig.refusals();
    let t0 = rig.now;
    let answer = rig.line("group activate Dancers");
    assert_eq!(rig.calls(), [Call::Activate(dancers())]);
    assert_eq!(rig.due_in(t0), Some(10));
    rig.quiet();
    rig.commands.active_group(night_owls(), "", "Night Owls");
    waits(&answer);
    assert_eq!(
        rig.told(),
        [format!("groups: the active group is {} now", words(night_owls(), "Night Owls"))]
    );
    rig.commands.active_group(dancers(), "", "Dancers");
    assert_eq!(
        outcome(&answer),
        Ok(format!("{dancers_words} is the active group now, without a title"))
    );
    assert_eq!(
        rig.told(),
        [format!("control: group activate {dancers_words}: the active group now")]
    );
    assert_eq!(rig.deadline(), None);
    rig.quiet();

    // `none`.
    let answer = rig.line("group activate none");
    assert_eq!(rig.calls(), [Call::Activate(Uuid::nil())]);
    rig.commands.active_group(Uuid::nil(), "", "");
    assert_eq!(outcome(&answer), Ok("no group is active now".to_string()));
    assert_eq!(rig.told(), ["control: group activate no group: the active group now"]);

    // Not confirmed in time.
    let t0 = rig.now;
    let answer = rig.line("group activate Dancers");
    rig.calls();
    rig.advance(9);
    waits(&answer);
    rig.advance(1);
    assert_eq!(
        outcome(&answer),
        Err(format!("the grid has not confirmed within 10 s that {dancers_words} is active"))
    );
    assert_eq!(rig.told(), [format!("control: group activate {dancers_words}: not confirmed")]);
    assert_eq!(rig.refusals(), Vec::<String>::new());
    assert_eq!(rig.deadline(), None);
    assert!(rig.now >= t0);

    // Under way when the session is lost.
    let answer = rig.line("group activate Dancers");
    rig.calls();
    rig.lose();
    assert_eq!(outcome(&answer), Err("the session was lost".to_string()));
    assert_eq!(rig.refusals(), ["control: group activate refused: the session was lost"]);
    assert_eq!(rig.told(), Vec::<String>::new());
    assert_eq!(rig.deadline(), None);

    // Two for one group, answered by one answer of the grid.
    let mut rig = Rig::listed();
    let first = rig.line("group activate Dancers");
    let second = rig.line("group activate dancers");
    assert_eq!(rig.calls(), [Call::Activate(dancers()), Call::Activate(dancers())]);
    rig.commands.active_group(dancers(), "Member", "Dancers");
    let text = format!("{dancers_words} is the active group now, with the title \"Member\"");
    assert_eq!(outcome(&first), Ok(text.clone()));
    assert_eq!(outcome(&second), Ok(text));
    let line = format!("control: group activate {dancers_words}: the active group now");
    assert_eq!(rig.told(), [line.clone(), line]);
    assert_eq!(rig.deadline(), None);
}

// ------------------------------------------------------------- the leave

#[test]
fn a_leave_ends_by_each_of_its_ways() {
    let dancers_words = words(dancers(), "Dancers");
    let gone = format!("groups: the avatar is no longer in {dancers_words}");
    let confirmed = format!("control: group leave {dancers_words}: confirmed");
    let without: Vec<Membership> = usual().into_iter().filter(|group| group.id != dancers()).collect();
    for end in [
        "answer",
        "drop",
        "list",
        "refused, list without",
        "refused, list with",
        "refused, no list",
        "late",
        "lost",
    ] {
        let mut rig = Rig::listed();
        rig.refusals();
        let t0 = rig.now;
        let answer = rig.line("group leave Dancers");
        assert_eq!(rig.calls(), [Call::Leave(dancers())], "{end}");
        assert_eq!(rig.told(), [format!("control: group leave {dancers_words}: sent")], "{end}");
        assert_eq!(rig.due_in(t0), Some(15), "{end}");
        let (result, told, calls) = match end {
            "answer" => {
                rig.commands.left(dancers(), true, rig.now);
                (Ok(format!("left {dancers_words}")), vec![gone.clone(), confirmed.clone()], vec![])
            }
            "drop" => {
                rig.commands.group_dropped(dancers(), rig.now);
                (Ok(format!("left {dancers_words}")), vec![gone.clone(), confirmed.clone()], vec![])
            }
            "list" => {
                rig.list(without.clone());
                (Ok(format!("left {dancers_words}")), vec![gone.clone(), confirmed.clone()], vec![])
            }
            "refused, list without" => {
                rig.commands.left(dancers(), false, rig.now);
                waits(&answer);
                assert_eq!(rig.due_in(t0), Some(0), "{end}");
                rig.advance(0);
                assert_eq!(rig.due_in(t0), Some(10), "{end}");
                rig.list(without.clone());
                let text =
                    format!("the avatar is not in {dancers_words} any more: the grid refused the leave, and no longer lists the group");
                (Ok(text), vec![gone.clone(), confirmed.clone()], vec![Call::AskGroups])
            }
            "refused, list with" => {
                rig.commands.left(dancers(), false, rig.now);
                rig.advance(0);
                rig.list(usual());
                let reason = format!("the grid refused to let the avatar leave {dancers_words}");
                let told = vec![format!("control: group leave {dancers_words}: not confirmed: {reason}")];
                (Err(reason), told, vec![Call::AskGroups])
            }
            "refused, no list" => {
                rig.commands.left(dancers(), false, rig.now);
                rig.advance(9);
                waits(&answer);
                rig.advance(1);
                let reason =
                    format!("the grid refused to let the avatar leave {dancers_words}, and has not told the avatar's groups since");
                let told = vec![format!("control: group leave {dancers_words}: not confirmed: {reason}")];
                (Err(reason), told, vec![Call::AskGroups])
            }
            "late" => {
                rig.advance(14);
                waits(&answer);
                rig.advance(1);
                let reason = format!("the grid has not confirmed within 15 s that the avatar left {dancers_words}");
                let told = vec![format!("control: group leave {dancers_words}: not confirmed: {reason}")];
                (Err(reason), told, vec![])
            }
            _ => {
                rig.lose();
                let reason = format!("the session was lost before the grid confirmed that the avatar left {dancers_words}");
                let told = vec![format!("control: group leave {dancers_words}: not confirmed: {reason}")];
                (Err(reason), told, vec![])
            }
        };
        assert_eq!(outcome(&answer), result, "{end}");
        assert_eq!(rig.told(), told, "{end}");
        assert_eq!(rig.calls(), calls, "{end}");
        assert_eq!(rig.refusals(), Vec::<String>::new(), "{end}");
        assert_eq!(rig.deadline(), None, "{end}");
    }
}

// ---------------------------------------------------- the profile and info

/// `Fishers`, which the avatar is not in, founded by Jane Doe.
fn fishers_profile(fee: i32, open: bool) -> Profile {
    profile(fishers(), "Fishers", fee, open)
}

#[test]
fn group_info_ends_by_its_profile_and_by_its_founders_name() {
    let fishers_words = words(fishers(), "Fishers");
    // The profile answered, the founder known from an earlier one.
    let mut rig = Rig::listed();
    let answer = rig.line(&format!("group info {}", fishers()));
    rig.profile(fishers_profile(250, true));
    rig.named(jane(), "Jane Doe");
    assert!(outcome(&answer).is_ok());
    rig.advance(30);
    rig.refusals();
    rig.calls();
    let t0 = rig.now;
    let answer = rig.line(&format!("group info {}", fishers()));
    assert_eq!(rig.calls(), [Call::GroupProfile(fishers())]);
    assert_eq!(rig.due_in(t0), Some(10));
    rig.profile(fishers_profile(250, true));
    let text = outcome(&answer).unwrap();
    assert!(text.contains("founder: Jane Doe") && text.contains("member: no"), "{text}");
    rig.quiet();
    assert_eq!(rig.deadline(), None);

    // Not answered in time.
    let answer = rig.line(&format!("group info {}", fishers()));
    // The profile of a moment ago is used.
    assert!(outcome(&answer).is_ok());
    rig.advance(30);
    rig.calls();
    let answer = rig.line(&format!("group info {}", fishers()));
    assert_eq!(rig.calls(), [Call::GroupProfile(fishers())]);
    rig.advance(9);
    waits(&answer);
    rig.advance(1);
    let reason = format!("the grid knows no group {} or has not answered for it within 10 s", fishers());
    assert_eq!(outcome(&answer), Err(reason.clone()));
    assert_eq!(rig.refusals(), [format!("control: group info refused: {reason}")]);
    assert_eq!(rig.told(), Vec::<String>::new());
    assert_eq!(rig.deadline(), None);

    // Answered when the bot is handed no grid.
    let mut rig = Rig::listed();
    rig.refusals();
    let answer = rig.line(&format!("group info {}", fishers()));
    rig.calls();
    rig.commands.group_profile(fishers_profile(0, true), None::<&mut FakeGrid>, rig.now);
    assert_eq!(outcome(&answer), Err(NOT_CONNECTED.to_string()));
    assert_eq!(rig.refusals(), [format!("control: group info refused: {NOT_CONNECTED}")]);
    rig.quiet();
    assert_eq!(rig.deadline(), None);

    // The session lost while it waits for the profile.
    let mut rig = Rig::listed();
    rig.refusals();
    let answer = rig.line(&format!("group info {}", fishers()));
    rig.lose();
    assert_eq!(outcome(&answer), Err("the session was lost".to_string()));
    assert_eq!(rig.refusals(), ["control: group info refused: the session was lost"]);
    assert_eq!(rig.deadline(), None);

    // The founder's name: given, failed, not given in time, the session
    // lost.
    for end in ["given", "failed", "late", "lost"] {
        let mut rig = Rig::listed();
        rig.refusals();
        let answer = rig.line(&format!("group info {}", fishers()));
        rig.profile(fishers_profile(0, true));
        assert_eq!(rig.commands.take_name_lookups(), [jane()], "{end}");
        waits(&answer);
        assert_eq!(rig.due_in(rig.now), Some(5), "{end}");
        let founder = match end {
            "given" => {
                rig.named(jane(), "Jane Doe");
                Some("Jane Doe".to_string())
            }
            "failed" => {
                rig.commands.names_failed(&[jane()], Some(&mut rig.grid), rig.now);
                Some(jane().to_string())
            }
            "late" => {
                rig.advance(4);
                waits(&answer);
                rig.advance(1);
                Some(jane().to_string())
            }
            _ => {
                rig.lose();
                None
            }
        };
        match founder {
            Some(founder) => {
                let text = outcome(&answer).unwrap();
                assert!(text.contains(&format!("founder: {founder}\n")), "{end}: {text}");
                assert!(text.starts_with(&format!("name: Fishers\ngroup: {}\n", fishers())), "{end}: {text}");
                assert_eq!(rig.refusals(), Vec::<String>::new(), "{end}");
            }
            None => {
                assert_eq!(outcome(&answer), Err("the session was lost".to_string()));
                assert_eq!(rig.refusals(), ["control: group info refused: the session was lost"]);
            }
        }
        assert_eq!(rig.calls(), [Call::GroupProfile(fishers())], "{end}");
        assert_eq!(rig.told(), Vec::<String>::new(), "{end}");
        assert_eq!(rig.deadline(), None, "{end}");
    }
    let _ = fishers_words;
}

// ------------------------------------------------------ a join for nothing

#[test]
fn a_join_that_pays_nothing_ends_by_each_of_its_ways() {
    let fishers_words = words(fishers(), "Fishers");
    let sent = format!("control: group join {fishers_words}: sent");
    let is_in = format!("groups: the avatar is in {fishers_words} now");
    let confirmed = format!("control: group join {fishers_words}: confirmed");
    let not_confirmed = |reason: &str| format!("control: group join {fishers_words}: not confirmed: {reason}");
    for end in [
        "list",
        "granted, not listed",
        "refused, listed",
        "refused, not listed",
        "refused, no list",
        "late",
        "lost",
    ] {
        let mut rig = Rig::listed();
        rig.refusals();
        let answer = rig.line(&format!("group join {}", fishers()));
        rig.profile(fishers_profile(0, true));
        assert_eq!(rig.calls(), [Call::GroupProfile(fishers()), Call::Join(fishers())], "{end}");
        assert_eq!(rig.told(), std::slice::from_ref(&sent), "{end}");
        assert_eq!(rig.due_in(rig.now), Some(15), "{end}");
        let (result, told, calls) = match end {
            "list" => {
                rig.list(with_fishers());
                (
                    Ok(format!("joined {fishers_words}")),
                    vec![is_in.clone(), confirmed.clone()],
                    vec![],
                )
            }
            "granted, not listed" => {
                rig.commands.joined(fishers(), true, rig.now);
                rig.list(usual());
                waits(&answer);
                rig.advance(14);
                waits(&answer);
                rig.advance(1);
                let reason = format!(
                    "the grid has not confirmed within 15 s that the avatar is in {fishers_words}; \
                     it accepted the join, and has not listed the group since"
                );
                (Err(reason.clone()), vec![not_confirmed(&reason)], vec![])
            }
            "refused, listed" => {
                rig.commands.joined(fishers(), false, rig.now);
                rig.advance(0);
                rig.list(with_fishers());
                let text = format!("the avatar is in {fishers_words} already: the grid refused the join, and lists the group");
                (Ok(text), vec![is_in.clone(), confirmed.clone()], vec![Call::AskGroups])
            }
            "refused, not listed" => {
                rig.commands.joined(fishers(), false, rig.now);
                rig.advance(0);
                rig.list(usual());
                let reason = format!("the grid refused to let the avatar join {fishers_words}");
                (Err(reason.clone()), vec![not_confirmed(&reason)], vec![Call::AskGroups])
            }
            "refused, no list" => {
                rig.commands.joined(fishers(), false, rig.now);
                rig.advance(9);
                waits(&answer);
                rig.advance(1);
                let reason = format!("the grid refused to let the avatar join {fishers_words}, and has not told the avatar's groups since");
                (Err(reason.clone()), vec![not_confirmed(&reason)], vec![Call::AskGroups])
            }
            "late" => {
                rig.advance(14);
                waits(&answer);
                rig.advance(1);
                let reason = format!("the grid has not confirmed within 15 s that the avatar is in {fishers_words}");
                (Err(reason.clone()), vec![not_confirmed(&reason)], vec![])
            }
            _ => {
                rig.lose();
                let reason = format!("the session was lost before the grid confirmed that the avatar is in {fishers_words}");
                (Err(reason.clone()), vec![not_confirmed(&reason)], vec![])
            }
        };
        assert_eq!(outcome(&answer), result, "{end}");
        assert_eq!(rig.told(), told, "{end}");
        assert_eq!(rig.calls(), calls, "{end}");
        assert_eq!(rig.refusals(), Vec::<String>::new(), "{end}");
        assert_eq!(rig.deadline(), None, "{end}");
    }
}

#[test]
fn a_join_and_a_leave_of_one_group_under_way_at_once() {
    let dancers_words = words(dancers(), "Dancers");
    // The leave is sent; the join finds the avatar in the group still,
    // and asks the grid.
    let mut rig = Rig::listed();
    rig.refusals();
    let leave = rig.line("group leave Dancers");
    let join = rig.line(&format!("group join {}", dancers()));
    assert_eq!(rig.calls(), [Call::Leave(dancers())]);
    rig.advance(0);
    assert_eq!(rig.calls(), [Call::AskGroups]);
    // The list without it ends the leave, and the join goes on.
    rig.list(usual().into_iter().filter(|group| group.id != dancers()).collect());
    assert_eq!(outcome(&leave), Ok(format!("left {dancers_words}")));
    waits(&join);
    assert_eq!(rig.calls(), [Call::GroupProfile(dancers())]);
    rig.profile(profile(dancers(), "Dancers", 0, true));
    assert_eq!(rig.calls(), [Call::Join(dancers())]);
    rig.list(usual());
    assert_eq!(outcome(&join), Ok(format!("joined {dancers_words}")));
    assert_eq!(
        rig.told(),
        [
            format!("control: group leave {dancers_words}: sent"),
            format!("groups: the avatar is no longer in {dancers_words}"),
            format!("control: group leave {dancers_words}: confirmed"),
            format!("control: group join {dancers_words}: sent"),
            format!("groups: the avatar is in {dancers_words} now"),
            format!("control: group join {dancers_words}: confirmed"),
        ]
    );
    assert_eq!(rig.refusals(), Vec::<String>::new());

    // The leave refused; the list that ends it with the group refuses the
    // join too, which it waited for.
    let mut rig = Rig::listed();
    rig.refusals();
    let leave = rig.line("group leave Dancers");
    rig.commands.left(dancers(), false, rig.now);
    let join = rig.line(&format!("group join {}", dancers()));
    rig.advance(0);
    assert_eq!(rig.calls(), [Call::Leave(dancers()), Call::AskGroups]);
    rig.list(usual());
    let refused = format!("the grid refused to let the avatar leave {dancers_words}");
    assert_eq!(outcome(&leave), Err(refused.clone()));
    let already = format!("the avatar is in {dancers_words} already");
    assert_eq!(outcome(&join), Err(already.clone()));
    assert_eq!(
        rig.told(),
        [
            format!("control: group leave {dancers_words}: sent"),
            format!("control: group leave {dancers_words}: not confirmed: {refused}"),
        ]
    );
    assert_eq!(rig.refusals(), [format!("control: group join refused: {already}")]);
    assert_eq!(rig.calls(), []);
}

// ---------------------------------------------- a join with a fee, accept

/// The grid reports the fee of L$250 to `group` as made or as failed.
fn fee_report(rig: &mut Rig, group: Uuid, success: bool, balance: i32) {
    let info = russel_protocol::udp::messages::TransactionInfo {
        kind: 1004,
        source: rig.grid.own,
        source_group: false,
        dest: group,
        dest_group: true,
        amount: 250,
        item: String::new(),
    };
    let description = if success { "" } else { "Insufficient funds" };
    let own = rig.grid.own;
    rig.commands
        .money_report(Uuid::nil(), balance, success, description, Some(&info), own);
}

/// A join or an acceptance under way, and what names it.
struct Joining {
    rig: Rig,
    answer: Receiver<Response>,
    group: Uuid,
    /// The group in the operator log and the answers.
    words: String,
    /// What the line of its end says it was.
    what: String,
    /// Whose its line at the end is.
    tag: &'static str,
    /// What the answer of a join says after "joined" and the group.
    joined: String,
    /// The list with the group, and without it.
    with: Vec<Membership>,
    without: Vec<Membership>,
}

/// A `group join` of `Fishers` with its fee of L$250, the profile
/// answered, or an `accept group` of Jane Doe's invitation into
/// `Builders` with the same fee; or, `fee` false, of John Roe's free one
/// into `Dancers`. The lines that it was sent are taken and checked.
fn joining(accept: bool, fee: bool) -> Joining {
    if !accept {
        let mut rig = Rig::paying(config());
        rig.refusals();
        let answer = join_with_fee(&mut rig, Interface::Ctl, "250");
        let words = words(fishers(), "Fishers");
        assert_eq!(rig.calls(), [Call::GroupProfile(fishers()), Call::Join(fishers())]);
        assert_eq!(
            rig.told(),
            [format!(
                "ctl: join, paying L$250 to the group {words}: sent, counted against the limit (left: L$750)"
            )]
        );
        return Joining {
            rig,
            answer,
            group: fishers(),
            what: format!("group join {words}"),
            tag: "ctl",
            joined: String::new(),
            words,
            with: with_fishers(),
            without: usual(),
        };
    }
    let mut rig = three_waiting();
    rig.commands.set_payments(Some(config()), Ledger::from_config(&config()));
    rig.refusals();
    let (group, name, line) = match fee {
        true => (builders(), "Builders", "accept group --pay 250 Builders"),
        false => (dancers(), "Dancers", "accept group Dancers"),
    };
    let request = rig
        .commands
        .requests
        .all_invitations()
        .into_iter()
        .find(|request| matches!(request.ask, Ask::Group { group: g, .. } if g == group))
        .cloned()
        .unwrap();
    let (inviter, described) = (request.sender.to_string(), request.describe());
    let answer = rig.line(line);
    let id = match fee {
        true => invitation(1),
        false => invitation(2),
    };
    assert_eq!(rig.calls(), [Call::Answer(group, id, true)]);
    let words = words(group, name);
    let mut sent = Vec::new();
    if fee {
        sent.push(format!(
            "ctl: accept the invitation, paying L$250 to the group {words}: sent, counted against the limit (left: L$750)"
        ));
    }
    sent.push(format!("control: accept group: {described}: sent"));
    assert_eq!(rig.told(), sent);
    Joining {
        rig,
        answer,
        group,
        what: format!("accept group: invitation from {inviter} into {words}"),
        tag: if fee { "ctl" } else { "control" },
        joined: format!(", invited by {inviter}"),
        words,
        with: vec![member(group, name, 0, true)],
        without: vec![],
    }
}

#[test]
fn a_join_or_an_acceptance_with_a_fee_ends_by_each_of_its_ways() {
    for accept in [false, true] {
        for end in [
            "reported, listed",
            "listed, reported",
            "fee failed",
            "refused",
            "late, reported",
            "late",
            "lost",
        ] {
            let case = format!("{} {end}", if accept { "accept" } else { "join" });
            let Joining {
                mut rig,
                answer,
                group,
                words,
                what,
                tag,
                joined,
                with,
                without,
            } = joining(accept, true);
            let shown = format!("the group {words}");
            let made = format!("ctl: fee of L$250 to {shown}: made, balance L$750");
            let is_in = format!("groups: the avatar is in {words} now");
            let confirmed = format!("{tag}: {what}: confirmed");
            let not_confirmed = |reason: &str| format!("{tag}: {what}: not confirmed: {reason}");
            let (result, told, calls, kind, left) = match end {
                "reported, listed" => {
                    fee_report(&mut rig, group, true, 750);
                    waits(&answer);
                    rig.list(with.clone());
                    let text = format!("joined {words}{joined}; paid L$250, the balance is L$750");
                    (
                        Ok(text),
                        vec![made.clone(), is_in.clone(), confirmed.clone()],
                        vec![],
                        TxKind::Paid,
                        750,
                    )
                }
                "listed, reported" => {
                    rig.list(with.clone());
                    let text = format!("joined {words}{joined}; the fee of L$250 counts as paid, as the grid has not reported it yet");
                    assert_eq!(outcome(&answer), Ok(text), "{case}");
                    fee_report(&mut rig, group, true, 750);
                    let told = vec![is_in.clone(), confirmed.clone(), made.clone()];
                    (Err(String::new()), told, vec![], TxKind::Paid, 750)
                }
                "fee failed" => {
                    fee_report(&mut rig, group, false, 1000);
                    let reason = format!("the grid refused the fee of L$250 to join {words}: Insufficient funds");
                    let told = vec![
                        format!("ctl: fee of L$250 to {shown}: failed: Insufficient funds"),
                        not_confirmed(&reason),
                    ];
                    (Err(reason), told, vec![], TxKind::Failed, 1000)
                }
                "refused" => {
                    rig.commands.joined(group, false, rig.now);
                    assert_eq!(
                        rig.told(),
                        [format!("ctl: fee of L$250 to {shown}: failed: the grid refused the join")],
                        "{case}"
                    );
                    rig.advance(0);
                    rig.list(without.clone());
                    let reason = format!("the grid refused to let the avatar join {words}");
                    (
                        Err(reason.clone()),
                        vec![not_confirmed(&reason)],
                        vec![Call::AskGroups],
                        TxKind::Failed,
                        1000,
                    )
                }
                "late, reported" => {
                    fee_report(&mut rig, group, true, 750);
                    rig.advance(14);
                    waits(&answer);
                    rig.advance(1);
                    let reason =
                        format!("the fee of L$250 was paid, and the grid has not confirmed within 15 s that the avatar is in {words}");
                    (
                        Err(reason.clone()),
                        vec![made.clone(), not_confirmed(&reason)],
                        vec![],
                        TxKind::Paid,
                        750,
                    )
                }
                "late" => {
                    rig.advance(14);
                    waits(&answer);
                    rig.advance(1);
                    let reason = format!(
                        "the join was sent, and the grid has not confirmed within 15 s that the avatar is in {words}; \
                         the fee of L$250 counts as paid"
                    );
                    let told = vec![
                        not_confirmed(&reason),
                        format!("ctl: fee of L$250 to {shown}: not reported: the grid has not reported it within 15 s; it counts as paid"),
                    ];
                    (Err(reason), told, vec![], TxKind::Unconfirmed, 750)
                }
                _ => {
                    rig.lose();
                    let reason = format!(
                        "the join was sent, and the session was lost before the grid confirmed that the avatar is in {words}; \
                         the fee of L$250 counts as paid"
                    );
                    let told = vec![
                        format!(
                            "ctl: fee of L$250 to {shown}: not reported: the session was lost before the grid confirmed it; it counts as paid"
                        ),
                        not_confirmed(&reason),
                    ];
                    (Err(reason), told, vec![], TxKind::Unconfirmed, 750)
                }
            };
            if end != "listed, reported" {
                assert_eq!(outcome(&answer), result, "{case}");
            }
            assert_eq!(rig.told(), told, "{case}");
            assert_eq!(rig.calls(), calls, "{case}");
            assert_eq!(rig.refusals(), Vec::<String>::new(), "{case}");
            let records = rig.commands.take_transactions();
            assert_eq!(records.len(), 1, "{case}");
            assert_eq!(
                (records[0].0.kind, records[0].0.party, records[0].1),
                (kind, Some(group), Some(crate::events::SentBy::Operator)),
                "{case}"
            );
            assert_eq!(rig.commands.limit_text(), format!("L${left}"), "{case}");
            assert_eq!(rig.deadline(), None, "{case}");
        }
    }
}

#[test]
fn an_acceptance_without_a_fee_ends_by_each_of_its_ways() {
    for end in ["listed", "refused, not listed", "late", "lost"] {
        let Joining {
            mut rig,
            answer,
            group,
            words,
            what,
            tag,
            joined,
            with,
            without,
        } = joining(true, false);
        assert_eq!(rig.due_in(rig.now), Some(15), "{end}");
        let not_confirmed = |reason: &str| format!("{tag}: {what}: not confirmed: {reason}");
        let (result, told, calls) = match end {
            "listed" => {
                rig.list(with.clone());
                let told = vec![format!("groups: the avatar is in {words} now"), format!("{tag}: {what}: confirmed")];
                (Ok(format!("joined {words}{joined}")), told, vec![])
            }
            "refused, not listed" => {
                rig.commands.joined(group, false, rig.now);
                rig.advance(0);
                rig.list(without.clone());
                let reason = format!("the grid refused to let the avatar join {words}");
                (Err(reason.clone()), vec![not_confirmed(&reason)], vec![Call::AskGroups])
            }
            "late" => {
                rig.advance(15);
                let reason = format!("the grid has not confirmed within 15 s that the avatar is in {words}");
                (Err(reason.clone()), vec![not_confirmed(&reason)], vec![])
            }
            _ => {
                rig.lose();
                let reason = format!("the session was lost before the grid confirmed that the avatar is in {words}");
                (Err(reason.clone()), vec![not_confirmed(&reason)], vec![])
            }
        };
        assert_eq!(outcome(&answer), result, "{end}");
        assert_eq!(rig.told(), told, "{end}");
        assert_eq!(rig.calls(), calls, "{end}");
        assert_eq!(rig.refusals(), Vec::<String>::new(), "{end}");
        assert!(rig.commands.take_transactions().is_empty(), "{end}");
        assert_eq!(rig.deadline(), None, "{end}");
    }
}

#[test]
fn an_acceptance_refused_before_it_is_sent_puts_the_invitation_back() {
    let mut rig = three_waiting();
    let before = ok(&rig.group(GroupRequest::Invitations)).unwrap();
    // Payments are not enabled: the fee is refused, nothing is sent.
    rig.refusals();
    let answer = rig.line("accept group --pay 250 Builders");
    let reason = "payments are not enabled: the config has no `[payments]` table".to_string();
    assert_eq!(outcome(&answer), Err(reason.clone()));
    assert_eq!(rig.refusals(), [format!("control: accept refused: {reason}")]);
    rig.quiet();
    assert_eq!(ok(&rig.group(GroupRequest::Invitations)).unwrap(), before);
    assert_eq!(rig.deadline(), None);
}

// ------------------------------------------------------ the chat session

/// Three origins whose lines in the operator log tell them apart.
fn three_origins() -> [Origin; 3] {
    [
        Origin::Operator,
        Origin::Rlv(crate::rlv::Who::Object(Uuid::from_bytes([0xC0; 16]))),
        Origin::Bot,
    ]
}

/// Three lines in `Builders`, of the three origins, given while the
/// session is entered.
fn three_lines(rig: &mut Rig) -> Vec<Receiver<Response>> {
    let answers: Vec<Receiver<Response>> = three_origins()
        .into_iter()
        .zip(["one", "two", "three"])
        .map(|(origin, text)| rig.chat_as(origin, "Builders", text))
        .collect();
    assert_eq!(rig.calls(), [Call::StartSession(builders())]);
    assert_eq!(
        rig.told(),
        [format!("groups: entering the chat session of {}", words(builders(), "Builders"))]
    );
    for answer in &answers {
        waits(answer);
    }
    answers
}

#[test]
fn the_lines_that_wait_for_a_session_are_said_in_the_order_they_were_given() {
    let builders_words = words(builders(), "Builders");
    let mut rig = Rig::listed();
    rig.refusals();
    let t0 = rig.now;
    let answers = three_lines(&mut rig);
    assert_eq!(rig.due_in(t0), Some(10));
    // A line of the group heard meanwhile lets none of them out.
    rig.commands
        .group_line(builders(), jane(), "Jane Doe", "anyone?", Some(&mut rig.grid));
    rig.records();
    rig.firing();
    for answer in &answers {
        waits(answer);
    }
    rig.quiet();
    rig.commands.group_session(builders(), true, "", Some(&mut rig.grid), rig.now);
    assert_eq!(
        rig.calls(),
        [
            Call::GroupChat(builders(), "one".into()),
            Call::GroupChat(builders(), "two".into()),
            Call::GroupChat(builders(), "three".into()),
        ]
    );
    for answer in &answers {
        assert_eq!(outcome(answer), Ok(format!("said in {builders_words}")));
    }
    let records = rig.records();
    let texts: Vec<&str> = records.iter().map(|record| record.text.as_str()).collect();
    assert_eq!(texts, ["one", "two", "three"]);
    let origins: Vec<Origin> = rig
        .firing()
        .into_iter()
        .map(|firing| match firing {
            GroupFiring::Said(_, origin) => origin,
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(origins, three_origins());
    assert_eq!(
        rig.told(),
        [
            format!("groups: in the chat session of {builders_words}"),
            format!("control: group chat in {builders_words}: sent"),
            format!("rlv: group chat in {builders_words}: sent"),
            format!("bot: group chat in {builders_words}: sent"),
        ]
    );
    assert_eq!(rig.refusals(), Vec::<String>::new());
    assert_eq!(rig.deadline(), None);
}

#[test]
fn the_lines_that_wait_for_a_session_are_refused_in_the_order_they_were_given() {
    let builders_words = words(builders(), "Builders");
    for end in ["reason", "no reason", "late", "lost"] {
        let mut rig = Rig::listed();
        rig.refusals();
        let answers = three_lines(&mut rig);
        let (told, reason) = match end {
            "reason" => {
                rig.commands
                    .group_session(builders(), false, "You are not a member", Some(&mut rig.grid), rig.now);
                (
                    vec![format!(
                        "groups: the grid did not let the avatar into the chat session of {builders_words}: You are not a member"
                    )],
                    format!(
                        "nothing said in {builders_words}: the grid did not let the avatar into its chat session: You are not a member"
                    ),
                )
            }
            "no reason" => {
                rig.commands.group_session(builders(), false, " ", Some(&mut rig.grid), rig.now);
                (
                    vec![format!(
                        "groups: the grid did not let the avatar into the chat session of {builders_words}: the grid gave no reason"
                    )],
                    format!(
                        "nothing said in {builders_words}: the grid did not let the avatar into its chat session: the grid gave no reason"
                    ),
                )
            }
            "late" => {
                rig.advance(9);
                for answer in &answers {
                    waits(answer);
                }
                rig.advance(1);
                (
                    vec![format!(
                        "groups: the grid has not let the avatar into the chat session of {builders_words} within 10 s"
                    )],
                    format!("nothing said in {builders_words}: the grid has not let the avatar into its chat session within 10 s"),
                )
            }
            _ => {
                rig.lose();
                (vec![], "the session was lost".to_string())
            }
        };
        for answer in &answers {
            assert_eq!(outcome(answer), Err(reason.clone()), "{end}");
        }
        assert_eq!(rig.told(), told, "{end}");
        assert_eq!(
            rig.refusals(),
            ["control", "rlv", "bot"].map(|tag| format!("{tag}: group chat refused: {reason}")),
            "{end}"
        );
        assert_eq!(rig.calls(), [], "{end}");
        assert!(rig.records().is_empty(), "{end}");
        assert_eq!(rig.firing(), [], "{end}");
        assert_eq!(rig.deadline(), None, "{end}");
    }
}

#[test]
fn lines_for_two_groups_wait_for_their_own_session() {
    let mut rig = Rig::listed();
    let builders_line = rig.line("group chat Builders hello");
    let dancers_line = rig.line("group chat Dancers hello");
    assert_eq!(rig.calls(), [Call::StartSession(builders()), Call::StartSession(dancers())]);
    rig.commands.group_session(dancers(), true, "", Some(&mut rig.grid), rig.now);
    assert_eq!(rig.calls(), [Call::GroupChat(dancers(), "hello".into())]);
    assert_eq!(outcome(&dancers_line), Ok(format!("said in {}", words(dancers(), "Dancers"))));
    waits(&builders_line);
    rig.commands.group_session(builders(), true, "", Some(&mut rig.grid), rig.now);
    assert_eq!(rig.calls(), [Call::GroupChat(builders(), "hello".into())]);
    assert_eq!(outcome(&builders_line), Ok(format!("said in {}", words(builders(), "Builders"))));
}

// -------------------------------------------------------------- the order

/// A group the avatar is not in and whose join the grid refuses.
fn club() -> Uuid {
    Uuid::from_bytes([0xC1; 16])
}

/// A group an invitation comes from.
fn knitters() -> Uuid {
    Uuid::from_bytes([0xAC; 16])
}

#[test]
fn one_list_ends_the_joins_the_leaves_and_the_early_commands_in_their_order() {
    let w = |id, name| words(id, name);
    let mut rig = Rig::listed();
    rig.refusals();
    // A join, confirmed by the list.
    let join = rig.line(&format!("group join {}", fishers()));
    rig.profile(fishers_profile(0, true));
    // A leave, confirmed by the list.
    let leave = rig.line("group leave Dancers");
    // A join the grid refused, which the list bears out.
    let refused_join = rig.line(&format!("group join {}", club()));
    rig.profile(profile(club(), "Club", 0, true));
    rig.commands.joined(club(), false, rig.now);
    // A leave the grid refused, which the list bears out.
    let refused_leave = rig.line("group leave Night Owls");
    rig.commands.left(night_owls(), false, rig.now);
    // A join of a group the avatar is in, which waits for the list.
    let early = rig.line(&format!("group join {}", builders()));
    rig.advance(0);
    assert_eq!(
        rig.calls(),
        [
            Call::GroupProfile(fishers()),
            Call::Join(fishers()),
            Call::Leave(dancers()),
            Call::GroupProfile(club()),
            Call::Join(club()),
            Call::Leave(night_owls()),
            Call::AskGroups,
        ]
    );
    rig.told();
    let list = vec![
        member(builders(), "Builders", POWER_INVITE, true),
        member(night_owls(), "Night Owls", POWER_INVITE, false),
        member(fishers(), "Fishers", 0, true),
    ];
    rig.list(list);
    assert_eq!(outcome(&join), Ok(format!("joined {}", w(fishers(), "Fishers"))));
    assert_eq!(outcome(&leave), Ok(format!("left {}", w(dancers(), "Dancers"))));
    let club_refused = format!("the grid refused to let the avatar join {}", w(club(), "Club"));
    assert_eq!(outcome(&refused_join), Err(club_refused.clone()));
    let owls_refused = format!("the grid refused to let the avatar leave {}", w(night_owls(), "Night Owls"));
    assert_eq!(outcome(&refused_leave), Err(owls_refused.clone()));
    let already = format!("the avatar is in {} already", w(builders(), "Builders"));
    assert_eq!(outcome(&early), Err(already.clone()));
    assert_eq!(
        rig.told(),
        [
            format!("groups: the avatar is in {} now", w(fishers(), "Fishers")),
            format!("groups: the avatar is no longer in {}", w(dancers(), "Dancers")),
            format!("control: group join {}: confirmed", w(fishers(), "Fishers")),
            format!("control: group leave {}: confirmed", w(dancers(), "Dancers")),
            format!("control: group join {}: not confirmed: {club_refused}", w(club(), "Club")),
            format!(
                "control: group leave {}: not confirmed: {owls_refused}",
                w(night_owls(), "Night Owls")
            ),
        ]
    );
    assert_eq!(rig.refusals(), [format!("control: group join refused: {already}")]);
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.deadline(), None);

    // The first list lets the commands given before it through in their
    // order, each as far as it goes before the next.
    let mut rig = Rig::new();
    rig.commands.active_group(builders(), "", "Builders");
    rig.refusals();
    let list = rig.group(GroupRequest::List);
    let invite = rig.group(GroupRequest::Invite {
        group: "Builders".into(),
        avatar: "Jane Doe".into(),
    });
    let leave = rig.line("group leave Dancers");
    rig.quiet();
    rig.list(usual());
    assert_eq!(outcome(&list).unwrap().lines().count(), 3);
    waits(&invite);
    waits(&leave);
    assert_eq!(
        rig.calls(),
        [Call::Find(Uuid::from_u128(1), "jane doe".into()), Call::Leave(dancers())]
    );
    assert_eq!(
        rig.told(),
        [first_list_told(), format!("control: group leave {}: sent", w(dancers(), "Dancers"))]
    );
}

/// One command at each of the seven waits and an invitation that waits,
/// on the usual groups: a `group join` of `Builders` that waits for the
/// list, a `group activate`, a `group info` of `Fishers` that waits for
/// the profile, one of `Night Owls` that waits for its founder's name, a
/// `group join` of `Club`, a `group leave` of `Dancers`, a `group chat`
/// in `Builders`, and an invitation into `Knitters`. Their answers in
/// that order.
fn at_each_wait(rig: &mut Rig) -> Vec<Receiver<Response>> {
    let early = rig.line(&format!("group join {}", builders()));
    let activate = rig.line("group activate Dancers");
    let info = rig.line(&format!("group info {}", fishers()));
    let founder = rig.line("group info Night Owls");
    rig.profile(profile(night_owls(), "Night Owls", 0, false));
    assert_eq!(rig.commands.take_name_lookups(), [jane()]);
    let join = rig.line(&format!("group join {}", club()));
    rig.profile(profile(club(), "Club", 0, true));
    let leave = rig.line("group leave Dancers");
    let chat = rig.line("group chat Builders hello");
    rig.invited(knitters(), invitation(7), "Jane Doe", 0);
    assert_eq!(
        rig.calls(),
        [
            Call::Activate(dancers()),
            Call::GroupProfile(fishers()),
            Call::GroupProfile(night_owls()),
            Call::GroupProfile(club()),
            Call::Join(club()),
            Call::Leave(dancers()),
            Call::StartSession(builders()),
            Call::Find(Uuid::from_u128(1), "jane doe".into()),
            Call::GroupProfile(knitters()),
        ]
    );
    let answers = vec![early, activate, info, founder, join, leave, chat];
    for answer in &answers {
        waits(answer);
    }
    answers
}

#[test]
fn one_pass_of_groups_due_ends_every_wait_whose_time_is_up_in_its_order() {
    let w = |id, name| words(id, name);
    let mut rig = Rig::listed();
    rig.refusals();
    let answers = at_each_wait(&mut rig);
    rig.told();
    rig.advance(15);
    let early = "the grid has not told the avatar's groups within 10 s".to_string();
    let activate = format!("the grid has not confirmed within 10 s that {} is active", w(dancers(), "Dancers"));
    let info = format!("the grid knows no group {} or has not answered for it within 10 s", fishers());
    let join = format!("the grid has not confirmed within 15 s that the avatar is in {}", w(club(), "Club"));
    let leave = format!(
        "the grid has not confirmed within 15 s that the avatar left {}",
        w(dancers(), "Dancers")
    );
    let chat = format!(
        "nothing said in {}: the grid has not let the avatar into its chat session within 10 s",
        w(builders(), "Builders")
    );
    assert_eq!(outcome(&answers[0]), Err(early.clone()));
    assert_eq!(outcome(&answers[1]), Err(activate));
    assert_eq!(outcome(&answers[2]), Err(info.clone()));
    let text = outcome(&answers[3]).unwrap();
    assert!(text.contains(&format!("founder: {}\n", jane())), "{text}");
    assert_eq!(outcome(&answers[4]), Err(join.clone()));
    assert_eq!(outcome(&answers[5]), Err(leave.clone()));
    assert_eq!(outcome(&answers[6]), Err(chat.clone()));
    assert_eq!(rig.calls(), [Call::AskGroups]);
    assert_eq!(
        rig.refusals(),
        [
            format!("control: group join refused: {early}"),
            format!("control: group info refused: {info}"),
            format!("control: group chat refused: {chat}"),
        ]
    );
    let told = rig.told();
    assert_eq!(
        told[..4],
        [
            format!("control: group activate {}: not confirmed", w(dancers(), "Dancers")),
            format!("control: group join {}: not confirmed: {join}", w(club(), "Club")),
            format!("control: group leave {}: not confirmed: {leave}", w(dancers(), "Dancers")),
            format!(
                "groups: the grid has not let the avatar into the chat session of {} within 10 s",
                w(builders(), "Builders")
            ),
        ]
    );
    // The invitation is decided last.
    assert_eq!(told.len(), 5, "{told:?}");
    assert!(told[4].starts_with("invitation from Jane Doe into the group "), "{told:?}");
    assert_eq!(rig.deadline(), None);
}

#[test]
fn a_lost_session_ends_every_wait_in_its_order() {
    let w = |id, name| words(id, name);
    let mut rig = Rig::listed();
    rig.refusals();
    let answers = at_each_wait(&mut rig);
    rig.told();
    rig.lose();
    let lost = "the session was lost".to_string();
    let join = format!(
        "the session was lost before the grid confirmed that the avatar is in {}",
        w(club(), "Club")
    );
    let leave = format!(
        "the session was lost before the grid confirmed that the avatar left {}",
        w(dancers(), "Dancers")
    );
    assert_eq!(outcome(&answers[0]), Err(NOT_CONNECTED.to_string()));
    assert_eq!(outcome(&answers[1]), Err(lost.clone()));
    assert_eq!(outcome(&answers[2]), Err(lost.clone()));
    assert_eq!(outcome(&answers[3]), Err(lost.clone()));
    assert_eq!(outcome(&answers[4]), Err(join.clone()));
    assert_eq!(outcome(&answers[5]), Err(leave.clone()));
    assert_eq!(outcome(&answers[6]), Err(lost.clone()));
    assert_eq!(
        rig.refusals(),
        [
            format!("control: group join refused: {NOT_CONNECTED}"),
            format!("control: group activate refused: {lost}"),
            format!("control: group info refused: {lost}"),
            format!("control: group info refused: {lost}"),
            format!("control: group chat refused: {lost}"),
        ]
    );
    assert_eq!(
        rig.told(),
        [
            format!("control: group join {}: not confirmed: {join}", w(club(), "Club")),
            format!("control: group leave {}: not confirmed: {leave}", w(dancers(), "Dancers")),
        ]
    );
    assert_eq!(rig.commands.take_arrivals(), []);
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.deadline(), None);
}

#[test]
fn one_profile_answers_an_info_then_a_join_then_an_invitation() {
    let mut rig = Rig::listed();
    rig.refusals();
    let info = rig.line(&format!("group info {}", fishers()));
    let join = rig.line(&format!("group join {}", fishers()));
    rig.invited(fishers(), invitation(5), "Jane Doe", 0);
    let query = Uuid::from_u128(1);
    assert_eq!(rig.calls(), [Call::GroupProfile(fishers()), Call::Find(query, "jane doe".into())]);
    rig.commands
        .avatars_found(query, &[(jane(), "Jane Doe".into())], Some(&mut rig.grid), rig.now);
    assert_eq!(rig.commands.take_arrivals(), []);
    rig.profile(Profile {
        founder: Uuid::nil(),
        ..fishers_profile(0, true)
    });
    let text = outcome(&info).unwrap();
    assert!(text.contains("name: Fishers"), "{text}");
    waits(&join);
    assert_eq!(rig.calls(), [Call::Join(fishers())]);
    let told = rig.told();
    assert_eq!(told.len(), 2, "{told:?}");
    assert_eq!(told[0], format!("control: group join {}: sent", words(fishers(), "Fishers")));
    assert!(
        told[1].starts_with(&format!(
            "invitation from Jane Doe <{}> into {}",
            jane(),
            words(fishers(), "Fishers")
        )),
        "{told:?}"
    );
    assert_eq!(rig.refusals(), Vec::<String>::new());
}

// ------------------------------------------- whether a join waited for it

#[test]
fn a_join_of_a_group_the_avatar_is_in_decides_by_the_list_it_waited_for() {
    let builders_words = words(builders(), "Builders");
    let already = format!("the avatar is in {builders_words} already");
    // Given before the list: that list decides, and no other is asked.
    let mut rig = Rig::new();
    rig.refusals();
    let answer = rig.line(&format!("group join {}", builders()));
    rig.list(usual());
    assert_eq!(outcome(&answer), Err(already.clone()));
    assert_eq!(rig.refusals(), [format!("control: group join refused: {already}")]);
    rig.advance(0);
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.deadline(), None);

    // Given after it: the next pass asks, and the list decides.
    for end in ["in", "out", "none"] {
        let mut rig = Rig::listed();
        rig.refusals();
        let t0 = rig.now;
        let answer = rig.line(&format!("group join {}", builders()));
        rig.quiet();
        assert_eq!(rig.due_in(t0), Some(0), "{end}");
        rig.advance(0);
        assert_eq!(rig.calls(), [Call::AskGroups], "{end}");
        assert_eq!(rig.due_in(t0), Some(10), "{end}");
        waits(&answer);
        match end {
            "in" => {
                rig.list(usual());
                assert_eq!(outcome(&answer), Err(already.clone()));
                assert_eq!(rig.refusals(), [format!("control: group join refused: {already}")]);
                assert_eq!(rig.calls(), []);
            }
            "out" => {
                rig.list(usual().into_iter().filter(|group| group.id != builders()).collect());
                waits(&answer);
                assert_eq!(rig.calls(), [Call::GroupProfile(builders())]);
                assert_eq!(rig.due_in(t0), Some(10), "{end}");
                rig.profile(profile(builders(), "Builders", 0, true));
                assert_eq!(rig.calls(), [Call::Join(builders())]);
            }
            _ => {
                rig.advance(9);
                waits(&answer);
                rig.advance(1);
                let reason = "the grid has not told the avatar's groups within 10 s".to_string();
                assert_eq!(outcome(&answer), Err(reason.clone()));
                assert_eq!(rig.refusals(), [format!("control: group join refused: {reason}")]);
                assert_eq!(rig.calls(), []);
                assert_eq!(rig.deadline(), None);
            }
        }
    }
}

// ------------------------------------------------- what is kept as found

#[test]
fn the_lines_of_a_join_and_of_an_acceptance_are_written_by_whose_or_through_which() {
    let fishers_words = words(fishers(), "Fishers");
    // A join that pays nothing: whose command it is, from the line it
    // was sent to the line of its end.
    let mut rig = Rig::paying(config());
    let answer = rig.run_via(
        Interface::Xmpp,
        Request::decode(format!("group\tjoin\t{}", fishers()).as_bytes()).unwrap(),
    );
    rig.profile(fishers_profile(0, true));
    rig.list(with_fishers());
    ok(&answer);
    assert_eq!(
        rig.told(),
        [
            format!("control: group join {fishers_words}: sent"),
            format!("groups: the avatar is in {fishers_words} now"),
            format!("control: group join {fishers_words}: confirmed"),
        ]
    );
    // One that pays: no line of its own that it was sent, and its end
    // written by the interface it came through.
    let mut rig = Rig::paying(config());
    let answer = join_with_fee(&mut rig, Interface::Xmpp, "250");
    rig.list(with_fishers());
    ok(&answer);
    assert_eq!(
        rig.told(),
        [
            format!("xmpp: join, paying L$250 to the group {fishers_words}: sent, counted against the limit (left: L$750)"),
            format!("groups: the avatar is in {fishers_words} now"),
            format!("xmpp: group join {fishers_words}: confirmed"),
        ]
    );
}

#[test]
fn a_line_that_waits_for_a_session_is_dropped_when_the_avatar_leaves_the_group() {
    for how in ["list", "drop"] {
        let mut rig = Rig::listed();
        rig.refusals();
        let answer = rig.line("group chat Dancers hello");
        rig.calls();
        rig.told();
        match how {
            "list" => rig.list(usual().into_iter().filter(|group| group.id != dancers()).collect()),
            _ => rig.commands.group_dropped(dancers(), rig.now),
        }
        dropped(&answer);
        assert_eq!(
            rig.told(),
            [format!("groups: the avatar is no longer in {}", words(dancers(), "Dancers"))],
            "{how}"
        );
        assert_eq!(rig.refusals(), Vec::<String>::new(), "{how}");
        // A late answer of the grid says nothing.
        rig.commands.group_session(dancers(), true, "", Some(&mut rig.grid), rig.now);
        assert_eq!(rig.calls(), [], "{how}");
        assert_eq!(rig.deadline(), None, "{how}");
    }
}

#[test]
fn the_lines_of_entering_a_session_are_written_for_a_handlers_line_too() {
    let builders_words = words(builders(), "Builders");
    let mut rig = Rig::listed();
    let answer = rig.chat_as(HANDLER, "Builders", "hello");
    rig.commands.group_session(builders(), true, "", Some(&mut rig.grid), rig.now);
    ok(&answer);
    assert_eq!(
        rig.told(),
        [
            format!("groups: entering the chat session of {builders_words}"),
            format!("groups: in the chat session of {builders_words}"),
        ]
    );
    // Refused: the line of the grid's refusal, and none of the handler's.
    let mut rig = Rig::listed();
    rig.refusals();
    let answer = rig.chat_as(HANDLER, "Builders", "hello");
    rig.advance(10);
    error(&answer);
    assert_eq!(
        rig.told(),
        [
            format!("groups: entering the chat session of {builders_words}"),
            format!("groups: the grid has not let the avatar into the chat session of {builders_words} within 10 s"),
        ]
    );
    assert_eq!(rig.refusals(), Vec::<String>::new());
}

// ------------------------------------------- whose command, across waits

#[test]
fn lines_that_wait_for_a_session_stay_whose_they_are() {
    let builders_words = words(builders(), "Builders");
    let mut rig = Rig::listed();
    let handler = rig.chat_as(HANDLER, "Builders", "from a handler");
    let (reply, xmpp) = mpsc::channel();
    let request = Request::Group(GroupRequest::Chat {
        group: "Builders".into(),
        text: "from xmpp".into(),
    });
    rig.commands
        .handle_through(Origin::Operator, Interface::Xmpp, request, reply, Some(&mut rig.grid), rig.now);
    // The operator's command meanwhile.
    ok(&rig.group(GroupRequest::List));
    rig.commands.group_session(builders(), true, "", Some(&mut rig.grid), rig.now);
    ok(&handler);
    ok(&xmpp);
    let records = rig.records();
    assert_eq!(
        rig.firing(),
        [
            GroupFiring::Said(records[0].clone(), HANDLER),
            GroupFiring::Said(records[1].clone(), Origin::Operator)
        ]
    );
    assert_eq!(
        rig.told(),
        [
            format!("groups: entering the chat session of {builders_words}"),
            format!("groups: in the chat session of {builders_words}"),
            format!("control: group chat in {builders_words}: sent"),
        ]
    );
}

#[test]
fn a_join_with_a_fee_given_through_the_page_before_the_list_pays_through_the_page() {
    let fishers_words = words(fishers(), "Fishers");
    let line = format!("group\tjoin\t{}\t--pay\t250", fishers());
    // Paid through `web`, recorded as the operator's.
    let mut rig = Rig::new();
    rig.commands.set_payments(Some(config()), Ledger::from_config(&config()));
    rig.refusals();
    let answer = rig.run_via(Interface::Web, Request::decode(line.as_bytes()).unwrap());
    rig.list(usual());
    assert_eq!(rig.calls(), [Call::GroupProfile(fishers())]);
    rig.profile(fishers_profile(250, true));
    assert_eq!(rig.calls(), [Call::Join(fishers())]);
    fee_report(&mut rig, fishers(), true, 750);
    rig.list(with_fishers());
    ok(&answer);
    let told = rig.told();
    assert_eq!(
        told[1..],
        [
            format!("web: join, paying L$250 to the group {fishers_words}: sent, counted against the limit (left: L$750)"),
            format!("web: fee of L$250 to the group {fishers_words}: made, balance L$750"),
            format!("groups: the avatar is in {fishers_words} now"),
            format!("web: group join {fishers_words}: confirmed"),
        ]
    );
    let records = rig.commands.take_transactions();
    assert_eq!(
        (records[0].0.kind, records[0].1),
        (TxKind::Paid, Some(crate::events::SentBy::Operator))
    );
    // Refused where `web` may not pay.
    let mut rig = Rig::new();
    let config = PaymentsConfig {
        perms: [true, true, false, true],
        ..config()
    };
    rig.commands.set_payments(Some(config.clone()), Ledger::from_config(&config));
    rig.refusals();
    let answer = rig.run_via(Interface::Web, Request::decode(line.as_bytes()).unwrap());
    rig.list(usual());
    rig.profile(fishers_profile(250, true));
    let reason = "payments are not enabled for `web`: `perms` in the config's `[payments]` table does not list it".to_string();
    assert_eq!(outcome(&answer), Err(reason.clone()));
    assert_eq!(rig.refusals(), [format!("control: group join refused: {reason}")]);
    assert_eq!(rig.calls(), [Call::GroupProfile(fishers())]);
    assert!(rig.commands.take_transactions().is_empty());
}

#[test]
fn a_handlers_acceptance_writes_no_line_of_its_own() {
    let dancers_words = words(dancers(), "Dancers");
    let mut rig = three_waiting();
    rig.refusals();
    let accept = |rig: &mut Rig, who: &str| {
        let (reply, answer) = mpsc::channel();
        let request = Request::Accept {
            kind: "group".into(),
            who: Some(who.into()),
            pay: None,
            only: None,
        };
        rig.commands
            .handle_through(HANDLER, Interface::Handler, request, reply, Some(&mut rig.grid), rig.now);
        answer
    };
    // Sent and confirmed.
    let answer = accept(&mut rig, "Dancers");
    assert_eq!(rig.calls(), [Call::Answer(dancers(), invitation(2), true)]);
    assert_eq!(rig.told(), Vec::<String>::new());
    rig.list(vec![member(dancers(), "Dancers", 0, true)]);
    ok(&answer);
    assert_eq!(rig.told(), [format!("groups: the avatar is in {dancers_words} now")]);
    // Sent and not confirmed.
    let answer = accept(&mut rig, "Fishers");
    assert_eq!(rig.calls(), [Call::Answer(fishers(), invitation(3), true)]);
    rig.advance(15);
    error(&answer);
    assert_eq!(rig.told(), Vec::<String>::new());
    assert_eq!(rig.refusals(), Vec::<String>::new());
}

// ----------------------------------------------------- the tasks, at last

/// Each `group` command and `accept group` at each of its waits, given
/// on a bot that has or has not the list as the wait needs: what it is,
/// and the bot with its answer.
fn at_each_of_its_waits() -> Vec<(&'static str, Rig, Receiver<Response>)> {
    let mut all = Vec::new();
    for line in [
        "group list",
        "group activate Dancers",
        "group chat Builders hello",
        "group info Dancers",
        "group leave Dancers",
    ] {
        let mut rig = Rig::new();
        let answer = rig.line(line);
        all.push((line, rig, answer));
    }
    let mut rig = Rig::new();
    let answer = rig.group(GroupRequest::Invite {
        group: "Builders".into(),
        avatar: "Jane Doe".into(),
    });
    all.push(("group invite, the list", rig, answer));
    let mut rig = Rig::listed();
    let answer = rig.group(GroupRequest::Invite {
        group: "Builders".into(),
        avatar: "Jane Doe".into(),
    });
    all.push(("group invite, the avatar", rig, answer));
    let mut rig = Rig::new();
    let answer = rig.line(&format!("group join {}", fishers()));
    all.push(("group join, the list", rig, answer));
    let mut rig = Rig::listed();
    let answer = rig.line(&format!("group join {}", builders()));
    all.push(("group join, the list again", rig, answer));
    for (what, rig_of) in [
        ("group activate", "group activate Dancers"),
        ("group chat, the session", "group chat Builders hello"),
        ("group leave", "group leave Dancers"),
    ] {
        let mut rig = Rig::listed();
        let answer = rig.line(rig_of);
        all.push((what, rig, answer));
    }
    let mut rig = Rig::listed();
    let answer = rig.line(&format!("group info {}", fishers()));
    all.push(("group info, the profile", rig, answer));
    let mut rig = Rig::listed();
    let answer = rig.line(&format!("group info {}", fishers()));
    rig.profile(fishers_profile(0, true));
    all.push(("group info, the founder", rig, answer));
    let mut rig = Rig::listed();
    let answer = rig.line(&format!("group join {}", fishers()));
    all.push(("group join, the profile", rig, answer));
    let mut rig = Rig::listed();
    let answer = rig.line(&format!("group join {}", fishers()));
    rig.profile(fishers_profile(0, true));
    all.push(("group join, the join", rig, answer));
    let mut rig = Rig::paying(config());
    let answer = join_with_fee(&mut rig, Interface::Ctl, "250");
    all.push(("group join, the join with a fee", rig, answer));
    for fee in [false, true] {
        let Joining { rig, answer, .. } = joining(true, fee);
        all.push((if fee { "accept group with a fee" } else { "accept group" }, rig, answer));
    }
    all
}

#[test]
fn a_lost_session_answers_each_command_at_each_of_its_waits_once_and_leaves_no_task() {
    for (what, mut rig, answer) in at_each_of_its_waits() {
        waits(&answer);
        assert_eq!(rig.commands.tasks.len(), 1, "{what}");
        rig.lose();
        assert!(outcome(&answer).is_err(), "{what}");
        // Answered once: the task is gone, and its reply with it.
        dropped(&answer);
        assert!(rig.commands.tasks.is_empty(), "{what}");
        assert_eq!(rig.deadline(), None, "{what}");
    }
}

#[test]
fn five_commands_answered_last_first_each_get_their_own_answer() {
    let mut rig = Rig::listed();
    let activate = rig.line("group activate Dancers");
    let info = rig.line(&format!("group info {}", fishers()));
    let join = rig.line(&format!("group join {}", club()));
    let leave = rig.line("group leave Night Owls");
    let chat = rig.line("group chat Builders hello");
    assert_eq!(
        rig.calls(),
        [
            Call::Activate(dancers()),
            Call::GroupProfile(fishers()),
            Call::GroupProfile(club()),
            Call::Leave(night_owls()),
            Call::StartSession(builders()),
        ]
    );
    assert_eq!(rig.commands.tasks.len(), 5);
    rig.commands.group_session(builders(), true, "", Some(&mut rig.grid), rig.now);
    assert_eq!(outcome(&chat), Ok(format!("said in {}", words(builders(), "Builders"))));
    rig.commands.left(night_owls(), true, rig.now);
    assert_eq!(outcome(&leave), Ok(format!("left {}", words(night_owls(), "Night Owls"))));
    rig.profile(profile(club(), "Club", 0, true));
    assert_eq!(rig.calls(), [Call::GroupChat(builders(), "hello".into()), Call::Join(club())]);
    let mut list = usual().into_iter().filter(|group| group.id != night_owls()).collect::<Vec<_>>();
    list.push(member(club(), "Club", 0, true));
    rig.list(list);
    assert_eq!(outcome(&join), Ok(format!("joined {}", words(club(), "Club"))));
    rig.profile(Profile {
        founder: Uuid::nil(),
        ..fishers_profile(0, true)
    });
    assert!(outcome(&info).unwrap().starts_with("name: Fishers\n"));
    waits(&activate);
    rig.commands.active_group(dancers(), "", "Dancers");
    assert_eq!(
        outcome(&activate),
        Ok(format!("{} is the active group now, without a title", words(dancers(), "Dancers")))
    );
    assert!(rig.commands.tasks.is_empty());
    assert_eq!(rig.deadline(), None);
}
