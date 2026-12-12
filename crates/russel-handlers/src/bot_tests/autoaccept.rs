//! The auto-accept rules driven through a bot: the requests the session
//! tells of, which the bot keeps and hands out as events, and what the
//! handlers and lists of the rules make of them. The bot has no session:
//! what the simulator would tell comes as session events, and what the
//! bot asks of it is written down by a stand-in. Most of these tests were
//! tests of the commands while the rules were asked there, and then of
//! the handler that held the rules in Rust; they have the names they had.

use crate::scripted::Handlers;
use russel_core::bot::testing::{
    bot_with, hear, hear_at, inventory_answered, names_failed, ok, pass, refused, requests_due, script_is_over, serve,
};
use russel_core::bot::Bot;
use russel_core::commands::testing::{Call, FakeGrid};
use russel_core::commands::{self, Commands, LOOKUP_LIMIT};
use russel_core::config::testing::{bare, full, rlv_on, rules, script};
use russel_core::config::Config;
use russel_core::config::{PersistOverride, RlvPersist};
use russel_core::control::{PermsRequest, Request, Response};
use russel_core::events::Event;
use russel_core::events::{Moved, SentBy};
use russel_core::groups::testing::{builders, dancers, member, profile};
use russel_core::handler::testing::{recording, Recording};
use russel_core::handler::Handler;
use russel_core::perms::Kind;
use russel_core::rlv::{Sitting, Who};
use russel_protocol::inventory::{self, Failed, Outcome, What};
use russel_protocol::names::Names;
use russel_protocol::session::{self, InventoryOffer, SessionEvent, NOT_CONNECTED};
use russel_protocol::udp::messages::{Membership, Profile, POWER_INVITE};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;
use std::time::Instant;
use uuid::Uuid;

pub(crate) const ANIM: i32 = 0x10;
pub(crate) const ATTACH: i32 = 0x20;
pub(crate) const CONTROLS: i32 = 0x4;
/// Controls, animations, attaching and the teleport: what an experience
/// asks for.
pub(crate) const EXPERIENCE: i32 = 0x1034;

pub(crate) fn jane() -> Uuid {
    Uuid::from_bytes([1; 16])
}

pub(crate) fn john() -> Uuid {
    Uuid::from_bytes([9; 16])
}

pub(crate) fn ann() -> Uuid {
    Uuid::from_bytes([0xA1; 16])
}

pub(crate) fn ball() -> Uuid {
    Uuid::from_bytes([0xBA; 16])
}

pub(crate) fn other_ball() -> Uuid {
    Uuid::from_bytes([0xBB; 16])
}

pub(crate) fn group() -> Uuid {
    Uuid::from_bytes([0x66; 16])
}

pub(crate) fn realms() -> Uuid {
    Uuid::from_bytes([0xE1; 16])
}

pub(crate) fn lure(byte: u8) -> Uuid {
    Uuid::from_bytes([byte; 16])
}

/// The script in an object: one per object here.
pub(crate) fn script_of(object: Uuid) -> Uuid {
    Uuid::from_u128(object.as_u128() ^ 0xFF)
}

pub(crate) fn transaction(byte: u8) -> Uuid {
    Uuid::from_bytes([byte; 16])
}

pub(crate) fn notecards() -> Uuid {
    Uuid::from_bytes([0x70; 16])
}

pub(crate) fn calling_cards() -> Uuid {
    Uuid::from_bytes([0x71; 16])
}

/// The attached collar that holds the restrictions here.
pub(crate) fn collar() -> Uuid {
    Uuid::from_bytes([0xC0; 16])
}

pub(crate) fn invitation(byte: u8) -> Uuid {
    Uuid::from_bytes([0x1D, byte, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
}

pub(crate) fn fishers() -> Uuid {
    Uuid::from_bytes([0xAB; 16])
}

/// The groups the avatar is in on the tests of invitations.
pub(crate) fn usual() -> Vec<Membership> {
    vec![
        member(builders(), "Builders", POWER_INVITE, true),
        member(dancers(), "Dancers", 0, true),
    ]
}

pub(crate) fn answered(answer: &Receiver<Response>) -> Option<String> {
    match answer.try_recv() {
        Ok(Response::Ok(text)) => text,
        other => panic!("expected an answer, got {other:?}"),
    }
}

pub(crate) fn error(answer: &Receiver<Response>) -> String {
    match answer.try_recv() {
        Ok(Response::Error(reason)) => reason,
        other => panic!("expected an error, got {other:?}"),
    }
}

/// A bot that has not logged in, with the handlers `rslbot` gives its
/// bot.
pub(crate) fn rslbot(config: Config) -> Bot {
    let handlers = crate::all(&config);
    bot_with(config, handlers)
}

/// A bot on a stand-in for the simulator, with what a test drives it by
/// and looks at.
pub(crate) struct Rig {
    pub(crate) bot: Bot,
    pub(crate) now: Instant,
    /// A handler after the others, which is handed the movements.
    pub(crate) watcher: Recording,
}

/// The events the watcher is handed: every movement and every request.
pub(crate) const WATCHED: [&str; 10] = [
    "moved:tp",
    "moved:sit",
    "moved:stand",
    "request:tp",
    "request:tprequest",
    "request:friend",
    "request:inventory",
    "request:group",
    "request:script",
    "request:experience",
];

impl Rig {
    /// A bot whose one handler is the scripted handlers, which hold the
    /// auto-accept rules, logged in.
    pub(crate) fn new() -> Rig {
        Rig::with(bare())
    }

    /// The same, with the rules of this config.
    pub(crate) fn with(config: Config) -> Rig {
        let handlers = Handlers::from_config(&config);
        Rig::of(config, vec![Box::new(handlers)])
    }

    /// A bot with the handlers `rslbot` gives its bot.
    pub(crate) fn rslbot(config: Config) -> Rig {
        let handlers = crate::all(&config);
        Rig::of(config, handlers)
    }

    /// A bot with no handler of the program's.
    pub(crate) fn bare_bot(config: Config) -> Rig {
        Rig::of(config, Vec::new())
    }

    pub(crate) fn of(config: Config, mut handlers: Vec<Box<dyn Handler>>) -> Rig {
        let (watcher, watched) = recording("watcher", &WATCHED);
        handlers.push(watcher);
        let mut bot = bot_with(config, handlers);
        bot.set_grid(FakeGrid::default());
        let now = Instant::now();
        serve(&mut bot, now);
        commands::take_log();
        watched.events();
        Rig {
            bot,
            now,
            watcher: watched,
        }
    }

    /// Logged in, in the usual groups.
    pub(crate) fn listed() -> Rig {
        let mut rig = Rig::new();
        rig.list(usual());
        rig.told();
        rig
    }

    pub(crate) fn grid(&mut self) -> &mut FakeGrid {
        self.bot.grid_mut()
    }

    pub(crate) fn commands(&mut self) -> &mut Commands {
        self.bot.commands_mut()
    }

    pub(crate) fn hear(&mut self, event: SessionEvent) {
        hear_at(&mut self.bot, event, self.now);
    }

    pub(crate) fn command(&mut self, request: Request) -> Receiver<Response> {
        let (reply, answer) = mpsc::channel();
        let _ = self.bot.control(request, reply, self.now);
        answer
    }

    pub(crate) fn accept(&mut self, kind: &str, who: Option<&str>) -> Receiver<Response> {
        self.command(Request::Accept {
            kind: kind.to_string(),
            who: who.map(str::to_string),
            pay: None,
            only: None,
        })
    }

    pub(crate) fn decline(&mut self, kind: &str, who: Option<&str>) -> Receiver<Response> {
        self.command(Request::Decline {
            kind: kind.to_string(),
            who: who.map(str::to_string),
        })
    }

    pub(crate) fn perms(&mut self, command: &str, kind: &str, who: &[&str]) -> Receiver<Response> {
        let (kind, who) = (kind.to_string(), who.iter().map(|who| who.to_string()).collect());
        let globals = russel_core::bot::testing::command(&mut self.bot, "global");
        let answer = self.command(Request::Perms(match command {
            "autoaccept" => PermsRequest::Autoaccept { kind, who },
            _ => PermsRequest::Revoke { kind, who },
        }));
        // No `perms` command makes or changes a global: where the test
        // made none, there are none.
        assert_eq!(russel_core::bot::testing::command(&mut self.bot, "global"), globals);
        answer
    }

    /// `perms autoaccept KIND WHO...`, carried out.
    pub(crate) fn allow(&mut self, kind: &str, who: &[&str]) {
        answered(&self.perms("autoaccept", kind, who));
        self.told();
    }

    pub(crate) fn perms_status(&mut self) -> Vec<String> {
        let status = answered(&self.command(Request::Perms(PermsRequest::Status))).unwrap();
        status.lines().map(str::to_string).collect()
    }

    /// The requests that wait, as `perms status` shows them.
    pub(crate) fn waiting(&mut self) -> Vec<String> {
        self.perms_status()
            .into_iter()
            .filter(|line| line.starts_with("waiting:"))
            .collect()
    }

    /// The fields of each line of `perms waiting`.
    pub(crate) fn waiting_lines(&mut self) -> Vec<Vec<String>> {
        let listing = answered(&self.command(Request::Perms(PermsRequest::Waiting))).unwrap_or_default();
        listing.lines().map(|line| line.split('\t').map(str::to_string).collect()).collect()
    }

    /// The numbers of the requests that wait.
    pub(crate) fn numbers(&mut self) -> Vec<String> {
        self.waiting_lines().into_iter().map(|fields| fields[0].clone()).collect()
    }

    /// What the simulator was asked for since the last call.
    pub(crate) fn calls(&mut self) -> Vec<Call> {
        std::mem::take(&mut self.grid().calls)
    }

    /// The lines written to the operator log since the last call, the
    /// bot's and the handlers' in the order they were written, after a
    /// pass of the main loop.
    pub(crate) fn told(&mut self) -> Vec<String> {
        pass(&mut self.bot, self.now);
        commands::take_log()
    }

    /// The movements that began since the last call.
    pub(crate) fn moves(&mut self) -> Vec<Moved> {
        let moved = |event| match event {
            Event::Moved(moved) => Some(moved),
            _ => None,
        };
        self.watcher.events().into_iter().filter_map(moved).collect()
    }

    /// Whether a movement began since the last call.
    pub(crate) fn moved(&mut self) -> bool {
        !self.moves().is_empty()
    }

    /// The `request` events that fired since the last call, by name and
    /// number.
    pub(crate) fn fired(&mut self) -> Vec<(&'static str, u64)> {
        let events = self.watcher.events();
        let request = |event: &Event| match event {
            Event::Request(request) => Some((event.name(), request.number)),
            _ => None,
        };
        events.iter().filter_map(request).collect()
    }

    pub(crate) fn offer(&mut self, from: Uuid, name: &str, lure: Uuid) {
        self.hear(SessionEvent::TeleportOffer {
            from,
            name: name.to_string(),
            lure,
            text: String::new(),
        });
    }

    /// A script in `object`, which says Jane Doe owns it, asks.
    pub(crate) fn asks(&mut self, object: Uuid, permissions: i32) {
        self.hear(SessionEvent::PermissionRequest {
            object,
            item: script_of(object),
            object_name: "Dance Ball".to_string(),
            owner_name: "Jane Doe".to_string(),
            permissions,
            experience: None,
        });
    }

    /// The simulator says who owns `object`.
    pub(crate) fn owned(&mut self, object: Uuid, owner: Uuid, group: Uuid) {
        self.hear(SessionEvent::ObjectOwner {
            object,
            owner,
            group,
            name: None,
        });
    }

    /// A script in an object of Jane Doe's asks, and the simulator
    /// confirms the owner.
    pub(crate) fn janes_asks(&mut self, object: Uuid, permissions: i32) {
        self.asks(object, permissions);
        self.owned(object, jane(), Uuid::nil());
        self.grid().calls.retain(|call| !matches!(call, Call::OwnerOf(_)));
    }

    /// An offer of a notecard. An avatar's offer says which item it is;
    /// an object's does not.
    pub(crate) fn gives(&mut self, from: Uuid, name: &str, from_object: bool, from_group: bool, byte: u8) {
        let offer = InventoryOffer {
            from,
            name: name.to_string(),
            from_group,
            from_object,
            transaction: transaction(byte),
            asset_type: inventory::ASSET_NOTECARD,
            text: "Rules".to_string(),
            item: (!from_object).then(|| Uuid::from_u128(transaction(byte).as_u128() ^ 0xF00D)),
        };
        self.hear(SessionEvent::InventoryOffer(offer));
    }

    /// The one inventory job handed over since the last call.
    pub(crate) fn job(&mut self) -> (u64, What) {
        match &std::mem::take(&mut self.grid().jobs)[..] {
            [(id, _, what)] => (*id, what.clone()),
            other => panic!("expected one inventory job, got {other:?}"),
        }
    }

    pub(crate) fn answer(&mut self, id: u64, result: Result<Outcome, Failed>) {
        inventory_answered(&mut self.bot, id, result);
    }

    /// The inventory worker says where notecards go.
    pub(crate) fn files(&mut self) {
        let (id, what) = self.job();
        assert_eq!(what, What::SystemFolder(inventory::ASSET_NOTECARD));
        self.answer(id, Ok(Outcome::Folder(notecards())));
    }

    /// The inventory worker says where the folder of this type is.
    pub(crate) fn finds(&mut self, folder_type: i32, folder: Uuid) {
        let (id, what) = self.job();
        assert_eq!(what, What::FolderOfType(folder_type));
        self.answer(id, Ok(Outcome::Folder(folder)));
    }

    pub(crate) fn janes_name(&mut self) {
        let names = Names {
            legacy: "Jane Doe".to_string(),
            display: "Jane".to_string(),
        };
        self.bot.names_resolved(vec![(jane(), names)], Vec::new(), self.now);
    }

    /// The requests the grid has not said in time who is behind begin to
    /// wait with what is known.
    pub(crate) fn decide_late(&mut self) {
        requests_due(&mut self.bot, self.now);
    }

    pub(crate) fn advance(&mut self, seconds: u64) {
        self.now += Duration::from_secs(seconds);
        self.decide_late();
    }

    pub(crate) fn befriends(&mut self, from: Uuid, name: &str, byte: u8) {
        self.hear(SessionEvent::FriendshipOffered {
            from,
            name: name.to_string(),
            transaction: transaction(byte),
            text: "Will you be my friend?".to_string(),
        });
    }

    pub(crate) fn asks_to_come(&mut self, from: Uuid, name: &str) {
        self.hear(SessionEvent::TeleportRequested {
            from,
            name: name.to_string(),
            text: "may I come over?".to_string(),
        });
    }

    /// A script in `object`, which says Jane Doe owns it, asks the
    /// avatar to take part in `experience`.
    pub(crate) fn invites_into(&mut self, object: Uuid, permissions: i32, experience: Uuid) {
        self.hear(SessionEvent::PermissionRequest {
            object,
            item: script_of(object),
            object_name: "Game Board".to_string(),
            owner_name: "Jane Doe".to_string(),
            permissions,
            experience: Some(experience),
        });
    }

    pub(crate) fn named(&mut self, experience: Uuid, name: Option<&str>) {
        russel_core::bot::testing::experience_named(&mut self.bot, experience, name);
    }

    /// The collar sets these restrictions.
    pub(crate) fn hold(&mut self, texts: &[&str]) {
        for text in texts {
            let (behaviour, option) = match text.split_once(':') {
                Some((behaviour, option)) => (behaviour, Some(option)),
                None => (*text, None),
            };
            self.grid().kept.set(Who::Object(collar()), "Collar", behaviour, option);
        }
    }

    pub(crate) fn lift_all(&mut self) {
        self.grid().kept.reset();
    }

    pub(crate) fn list(&mut self, groups: Vec<Membership>) {
        self.hear(SessionEvent::Groups(groups));
    }

    pub(crate) fn invited(&mut self, group: Uuid, id: Uuid, inviter: &str, fee: i32) {
        self.hear(SessionEvent::GroupInvitation {
            group,
            id,
            inviter: inviter.to_string(),
            fee,
            text: String::new(),
        });
    }

    pub(crate) fn profile(&mut self, profile: Profile) {
        self.hear(SessionEvent::GroupProfile(profile));
    }

    /// The grid finds no avatar for the search with this query but those
    /// given.
    pub(crate) fn found(&mut self, query: Uuid, avatars: &[(Uuid, String)]) {
        self.bot.avatars_found(query, avatars, self.now);
    }

    /// An invitation of Jane Doe into `Fishers`, whose group the grid
    /// has named and whose inviter it has found, or has not.
    pub(crate) fn invited_into_fishers(&mut self, byte: u8, fee: i32, inviter_found: bool) {
        self.invited(fishers(), invitation(byte), "Jane Doe", fee);
        let calls = self.calls();
        let query = calls.iter().find_map(|call| match call {
            Call::Find(query, _) => Some(*query),
            _ => None,
        });
        self.profile(profile(fishers(), "Fishers", fee, true));
        match (inviter_found, query) {
            (true, Some(query)) => self.found(query, &[(jane(), "Jane Doe".to_string())]),
            (true, None) => {}
            (false, _) => self.advance(10),
        }
    }
}

// ------------------------------------------------- deciding a request

#[test]
fn a_teleport_offer_from_a_listed_avatar_is_accepted_by_itself() {
    let mut rig = Rig::new();
    rig.allow("tp", &["Jane Doe"]);
    rig.offer(jane(), "Jane Doe", lure(1));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
    assert!(rig.moved(), "as a command that moves the avatar");
    // The handler says that it acts, and that the offer was accepted
    // when its `accept` is answered: when the teleport has ended.
    assert_eq!(rig.told(), ["handler accept-tp: acting on request:tp"]);
    rig.commands().arrived("Elsewhere");
    assert_eq!(
        rig.told(),
        [format!("handler accept-tp: teleport offer from Jane Doe <{}>: accepted", jane())]
    );
    assert_eq!(rig.waiting(), [] as [&str; 0]);

    // Anybody else's waits, and the bot stays as it is.
    rig.offer(john(), "John Roe", lure(5));
    assert_eq!(rig.calls(), []);
    assert!(!rig.moved());
    assert_eq!(
        rig.told(),
        [format!(
            "teleport offer from John Roe <{}>: waits; `rslbot ctl accept tp` accepts it",
            john()
        )]
    );
    assert_eq!(rig.waiting(), [format!("waiting: tp from John Roe <{}>", john())]);

    // A rule made later does not accept what waits already.
    rig.allow("tp", &["John Roe"]);
    assert_eq!(rig.calls(), []);
    assert!(!rig.moved());
    assert_eq!(rig.waiting().len(), 1);
    rig.accept("tp", None);
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(5))]);
}

#[test]
fn an_exception_does_not_stop_an_offer_the_bot_asked_for() {
    let mut rig = Rig::new();
    rig.allow("tp", &["all"]);
    answered(&rig.perms("revoke", "tp", &["Jane Doe"]));
    rig.command(Request::AskTp {
        to: jane().to_string(),
        message: String::new(),
    });
    rig.calls();
    rig.told();
    rig.fired();
    rig.now += Duration::from_secs(60);
    rig.offer(jane(), "Jane Doe", lure(1));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
    assert_eq!(
        rig.told(),
        [format!("teleport offer from Jane Doe <{}>: accepted, as requested", jane())]
    );
    // The handler was never asked about it.
    assert_eq!(rig.fired(), []);
    // Unasked, the exception holds, and everyone else is accepted.
    rig.offer(jane(), "Jane Doe", lure(2));
    assert_eq!(rig.calls(), []);
    rig.offer(john(), "John Roe", lure(5));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(5))]);
}

#[test]
fn an_offer_the_rules_accept_waits_when_it_cannot_be_accepted_now() {
    let mut rig = Rig::new();
    rig.allow("tp", &["all"]);
    rig.grid().offline = true;
    rig.offer(jane(), "Jane Doe", lure(1));
    assert!(!rig.moved());
    // The handler says why, and then the bot that the offer waits.
    assert_eq!(
        rig.told(),
        [
            "handler accept-tp: acting on request:tp".to_string(),
            format!("handler accept-tp: accept tp #1 refused: {NOT_CONNECTED}"),
            format!(
                "teleport offer from Jane Doe <{}>: waits; `rslbot ctl accept tp` accepts it",
                jane()
            )
        ]
    );
    rig.grid().offline = false;
    rig.accept("tp", None);
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
}

#[test]
fn a_permission_request_is_decided_once_the_owner_is_known() {
    let mut rig = Rig::new();
    rig.allow("anim", &["Jane Doe"]);
    rig.asks(ball(), ANIM);
    // First the simulator is asked who owns the object.
    assert_eq!(rig.calls(), [Call::OwnerOf(ball())]);
    let limit = rig.now + LOOKUP_LIMIT;
    assert_eq!(rig.commands().next_deadline(), Some(limit));
    assert_eq!(rig.told(), [] as [&str; 0]);
    assert_eq!(rig.fired(), []);
    rig.owned(ball(), jane(), Uuid::nil());
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM)]);
    assert_eq!(
        rig.told(),
        [
            "handler accept-script: acting on request:script".to_string(),
            format!(
                "handler accept-script: permission request (anim) from Dance Ball <{}> of Jane Doe <{}>: accepted",
                ball(),
                jane()
            )
        ]
    );
    assert!(!rig.moved(), "nothing moved the avatar");
    assert_eq!(rig.commands().next_deadline(), None);

    // The owner's UUID does as well as the name, for another kind.
    rig.allow("attach", &[&jane().to_string()]);
    rig.janes_asks(other_ball(), ATTACH);
    assert_eq!(rig.calls(), [Call::Grant(other_ball(), script_of(other_ball()), ATTACH)]);
    // And the object's own UUID, whoever owns it.
    rig.allow("controls", &[&ball().to_string()]);
    rig.asks(ball(), CONTROLS);
    rig.owned(ball(), john(), Uuid::nil());
    assert!(rig.calls().contains(&Call::Grant(ball(), script_of(ball()), CONTROLS)));
}

#[test]
fn a_group_with_an_avatars_name_is_not_the_avatar() {
    let mut rig = Rig::new();
    rig.allow("anim", &["Jane Doe", &jane().to_string()]);
    // Deeded: no owner, or the group as the owner.
    for owner in [Uuid::nil(), group()] {
        rig.asks(ball(), ANIM);
        rig.owned(ball(), owner, group());
        assert_eq!(rig.calls(), [Call::OwnerOf(ball())], "nothing is granted");
        let told = rig.told();
        let waits = format!("Dance Ball <{}> of a group: waits", ball());
        assert!(told.iter().any(|line| line.contains(&waits)), "{told:?}");
    }
    // Set to a group and owned by an avatar is the avatar's.
    rig.asks(other_ball(), ANIM);
    rig.owned(other_ball(), jane(), group());
    assert!(rig.calls().contains(&Call::Grant(other_ball(), script_of(other_ball()), ANIM)));
}

#[test]
fn without_the_simulators_word_only_the_object_itself_matches() {
    let mut rig = Rig::new();
    rig.allow("anim", &["Jane Doe"]);
    rig.asks(ball(), ANIM);
    rig.calls();
    rig.now += LOOKUP_LIMIT - Duration::from_millis(1);
    rig.decide_late();
    assert_eq!(rig.waiting(), [] as [&str; 0], "still undecided");
    rig.now += Duration::from_millis(1);
    rig.decide_late();
    assert_eq!(rig.calls(), []);
    let told = rig.told();
    assert!(
        told.iter()
            .any(|line| line.contains("said to be of Jane Doe (not confirmed): waits")),
        "{told:?}"
    );
    assert_eq!(rig.waiting().len(), 1);
    // An answer that comes after all changes nothing.
    rig.owned(ball(), jane(), Uuid::nil());
    assert_eq!(rig.calls(), []);

    // The object's UUID needs no owner.
    rig.allow("anim", &[&other_ball().to_string()]);
    rig.asks(other_ball(), ANIM);
    rig.calls();
    rig.now += LOOKUP_LIMIT;
    rig.decide_late();
    assert_eq!(rig.calls(), [Call::Grant(other_ball(), script_of(other_ball()), ANIM)]);

    // A simulator that cannot be asked: decided at once, the same way.
    rig.told();
    rig.grid().offline = true;
    rig.asks(other_ball(), ANIM);
    assert_eq!(rig.commands().next_deadline(), None);
    let told = rig.told();
    assert!(
        told.len() == 3
            && told[0] == "handler accept-script: acting on request:script"
            && told[1].starts_with("handler accept-script: accept anim #")
            && told[1].contains(" refused: "),
        "{told:?}"
    );
    assert!(told[2].ends_with(": waits; `rslbot ctl accept anim` accepts it"), "{told:?}");
}

#[test]
fn a_request_with_two_kinds_is_granted_what_its_rules_cover() {
    // Scenario "Two kinds, one auto-accepted" of "Deciding a request".
    let mut rig = Rig::new();
    rig.allow("anim", &["all"]);
    rig.janes_asks(ball(), ANIM | CONTROLS);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM)], "animations alone");
    let asked = format!(
        "permission request (anim, controls) from Dance Ball <{}> of Jane Doe <{}>",
        ball(),
        jane()
    );
    // The log names what was granted and what was not.
    let told = rig.told();
    let line = format!("handler accept-script: {asked}: accepted, granted trigger animations; not granted: take controls");
    assert!(told.contains(&line), "{told:?}");
    // The request no longer waits: the rest cannot be granted later.
    assert_eq!(rig.waiting(), [] as [&str; 0]);
    assert_eq!(error(&rig.accept("controls", None)), "no request of kind `controls` waits");
    assert!(!rig.moved());

    // With both kinds auto-accepted the request is granted whole.
    rig.allow("controls", &["all"]);
    rig.janes_asks(ball(), ANIM | CONTROLS);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM | CONTROLS)]);

    // Scenario "Nothing covered" of "Script requests for several
    // permissions": the request waits whole, and the operator's `accept`
    // grants all of it.
    let mut rig = Rig::new();
    rig.allow("anim", &["Jane Doe"]);
    rig.johns_asks(ball(), ANIM | CONTROLS);
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.waiting().len(), 1);
    let answer = rig.accept("anim", None);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM | CONTROLS)]);
    assert!(answered(&answer).is_some_and(|text| text.ends_with(": take controls, trigger animations")));
}

#[test]
fn an_exception_is_not_accepted_under_all_or_under_its_owner() {
    let mut rig = Rig::new();
    rig.allow("anim", &["all"]);
    answered(&rig.perms("revoke", "anim", &[&ball().to_string()]));
    rig.janes_asks(ball(), ANIM);
    assert_eq!(rig.calls(), []);
    rig.janes_asks(other_ball(), ANIM);
    assert_eq!(rig.calls(), [Call::Grant(other_ball(), script_of(other_ball()), ANIM)]);
    // Taken off the exceptions, it is accepted again.
    rig.allow("anim", &[&ball().to_string()]);
    rig.janes_asks(ball(), ANIM);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM)]);
    // One object of a listed owner.
    let mut rig = Rig::new();
    rig.allow("anim", &["Jane Doe"]);
    answered(&rig.perms("revoke", "anim", &["all"]));
    rig.allow("anim", &["Jane Doe"]);
    rig.janes_asks(ball(), ANIM);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM)]);
}

#[test]
fn a_request_for_money_is_never_accepted() {
    let mut rig = Rig::new();
    for kind in ["anim", "attach", "controls", "camera"] {
        rig.allow(kind, &["all"]);
    }
    rig.asks(ball(), 0x2 | ANIM);
    assert_eq!(rig.calls(), [], "not even the owner is asked for");
    let told = rig.told();
    assert!(
        told[0].contains("cannot be accepted: it asks for permission to take money from the avatar"),
        "{told:?}"
    );
    assert_eq!(rig.fired(), [], "it is no request: no event fires");
    assert_eq!(rig.waiting(), [] as [&str; 0]);
    assert_eq!(error(&rig.accept("anim", None)), "no request of kind `anim` waits");
    // Nor a request for nothing.
    rig.asks(ball(), 0);
    assert_eq!(rig.calls(), []);
}

#[test]
fn a_script_that_asks_again_has_one_request_waiting() {
    let mut rig = Rig::new();
    // Newer request of the same script: twice before the owner is
    // known, and once more after.
    rig.asks(ball(), ANIM);
    rig.asks(ball(), ANIM);
    rig.owned(ball(), jane(), Uuid::nil());
    assert_eq!(rig.waiting().len(), 1);
    rig.janes_asks(ball(), ANIM | CONTROLS);
    assert_eq!(
        rig.waiting(),
        [format!(
            "waiting: anim, controls from Dance Ball <{}> of Jane Doe <{}>",
            ball(),
            jane()
        )]
    );
    // Another object's is another request.
    rig.janes_asks(other_ball(), ANIM);
    assert_eq!(rig.waiting().len(), 2);
    // Newer request that is accepted: it closes the one that waited,
    // and so does one that can never be.
    rig.allow("attach", &["all"]);
    rig.janes_asks(ball(), ATTACH);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ATTACH)]);
    assert_eq!(rig.waiting().len(), 1);
    rig.asks(other_ball(), 0x2);
    assert_eq!(rig.waiting(), [] as [&str; 0]);
}

// ------------------------------------------------- inventory offers

#[test]
fn an_inventory_offer_is_accepted_into_the_folder_for_its_type() {
    let mut rig = Rig::new();
    rig.allow("inventory", &["all"]);
    rig.gives(jane(), "Jane Doe", false, false, 1);
    // Nothing is answered before the folder is known: the handler acts,
    // and its `accept` waits for the folder.
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.told(), ["handler accept-inventory: acting on request:inventory"]);
    rig.files();
    assert_eq!(rig.calls(), [Call::AcceptInventory(jane(), false, transaction(1), notecards())]);
    // Request accepted by rule: the handler's line, and none that says
    // the offer waits.
    assert_eq!(
        rig.told(),
        [format!(
            "handler accept-inventory: inventory offer from Jane Doe <{}> (notecard Rules): accepted",
            jane()
        )]
    );
    assert!(!rig.moved());
    assert_eq!(rig.waiting(), [] as [&str; 0]);
}

#[test]
fn an_offer_whose_folder_cannot_be_found_keeps_waiting() {
    let mut rig = Rig::new();
    rig.allow("inventory", &["all"]);
    let offer = |who: &str, id: Uuid| format!("inventory offer from {who} <{id}> (notecard Rules)");
    let waits = "waits; `rslbot ctl accept inventory` accepts it";
    // No inventory service: nothing is answered, and the log says why.
    rig.grid().no_inventory = true;
    rig.gives(jane(), "Jane Doe", false, false, 1);
    assert_eq!(rig.calls(), []);
    assert_eq!(
        rig.told(),
        [
            "handler accept-inventory: acting on request:inventory".to_string(),
            format!("handler accept-inventory: accept inventory #1 refused: {}", inventory::NO_SERVICE),
            format!("{}: {waits}", offer("Jane Doe", jane()))
        ]
    );
    assert_eq!(error(&rig.accept("inventory", None)), inventory::NO_SERVICE);
    assert_eq!(rig.waiting().len(), 1);

    // The grid does not answer the command's question.
    rig.grid().no_inventory = false;
    let answer = rig.accept("inventory", None);
    let (id, _) = rig.job();
    rig.answer(id, Err(Failed::TimedOut));
    assert!(error(&answer).contains("did not say within 50 s which folder"));
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.waiting().len(), 1);
    rig.told();

    // Nor the handler's, for an offer the rules accept: it waits again
    // under its number, and the log says so after the handler has said
    // why.
    rig.gives(john(), "John Roe", false, false, 2);
    assert_eq!(rig.waiting().len(), 1, "out of the waiting ones while its folder is looked for");
    let (id, _) = rig.job();
    rig.answer(id, Err(Failed::Reason("the inventory request failed".to_string())));
    assert_eq!(rig.calls(), []);
    assert_eq!(
        rig.told(),
        [
            "handler accept-inventory: acting on request:inventory".to_string(),
            "handler accept-inventory: accept inventory #2 refused: the inventory request failed".to_string(),
            format!("{}: {waits}", offer("John Roe", john()))
        ]
    );
    assert_eq!(rig.numbers(), ["1", "2"]);
    assert_eq!(
        rig.fired(),
        [("request:inventory", 1), ("request:inventory", 2)],
        "and fires no second event"
    );
    // A worker that never answers is given up on.
    let answer = rig.accept("inventory", None);
    rig.now += inventory::LIMIT + Duration::from_secs(4);
    let now = rig.now;
    rig.commands().tick(now);
    assert!(error(&answer).contains("which folder"));
    assert_eq!(rig.waiting().len(), 2);
    // A change of simulator while the folder is looked for.
    rig.gives(john(), "John Roe", false, false, 3);
    rig.commands().simulator_changed();
    rig.told();
    assert_eq!(rig.waiting().len(), 3);
    // And the end of the session, which also ends the waiting.
    let answer = rig.accept("inventory", None);
    rig.commands().session_lost();
    assert!(error(&answer).contains("session was lost"));
    assert_eq!(rig.waiting(), [] as [&str; 0]);
}

#[test]
fn an_objects_offer_is_matched_by_its_owner() {
    let mut rig = Rig::new();
    rig.allow("inventory", &["Jane Doe"]);
    // The offer names the owner by UUID: the name is looked up first.
    rig.gives(jane(), "Vendor", true, false, 1);
    assert_eq!(rig.commands().take_name_lookups(), [jane()]);
    assert_eq!(rig.commands().take_name_lookups(), Vec::<Uuid>::new(), "asked for once");
    assert!(rig.grid().jobs.is_empty());
    let limit = rig.now + LOOKUP_LIMIT;
    assert_eq!(rig.commands().next_deadline(), Some(limit));
    assert_eq!(rig.fired(), [], "no event before the lookup has answered");
    rig.janes_name();
    rig.files();
    assert_eq!(rig.calls(), [Call::AcceptInventory(jane(), true, transaction(1), notecards())]);
    assert_eq!(
        rig.told(),
        [
            "handler accept-inventory: acting on request:inventory".to_string(),
            format!(
                "handler accept-inventory: inventory offer from the object \"Vendor\" of Jane Doe <{}> (notecard Rules): accepted",
                jane()
            )
        ]
    );

    // A name the grid does not give in time: the offer waits.
    rig.gives(jane(), "Vendor", true, false, 2);
    rig.now += LOOKUP_LIMIT;
    rig.decide_late();
    assert!(rig.grid().jobs.is_empty());
    assert_eq!(
        rig.waiting(),
        [format!(
            "waiting: inventory from the object \"Vendor\" of the avatar {}: notecard Rules",
            jane()
        )]
    );
    // Nor one the grid says it does not know, or cannot look up.
    rig.gives(jane(), "Vendor", true, false, 3);
    let now = rig.now;
    rig.bot.names_resolved(Vec::new(), vec![jane()], now);
    rig.gives(jane(), "Vendor", true, false, 4);
    names_failed(&mut rig.bot, &[jane()], now);
    assert_eq!(rig.waiting().len(), 3);
    assert!(rig.grid().jobs.is_empty());
    // The operator can still name the owner by UUID.
    rig.accept("inventory", Some(&jane().to_string()));
    rig.files();
    assert_eq!(rig.calls(), [Call::AcceptInventory(jane(), true, transaction(4), notecards())]);
}

#[test]
fn an_objects_offer_is_also_matched_by_its_owners_uuid() {
    let mut rig = Rig::new();
    rig.allow("inventory", &[&jane().to_string(), &ball().to_string()]);
    let now = rig.now;
    // The name is asked for all the same; the UUID does without it.
    rig.gives(jane(), "Vendor", true, false, 1);
    assert_eq!(rig.commands().take_name_lookups(), [jane()]);
    names_failed(&mut rig.bot, &[jane()], now);
    rig.files();
    assert_eq!(rig.calls(), [Call::AcceptInventory(jane(), true, transaction(1), notecards())]);
    // The UUID of an object stands for nobody who gives inventory.
    rig.gives(john(), "Dance Ball", true, false, 2);
    rig.commands().take_name_lookups();
    names_failed(&mut rig.bot, &[john()], now);
    assert!(rig.grid().jobs.is_empty());
    // A group's object has no avatar to look up, and is matched by
    // nothing but `all`.
    rig.gives(jane(), "Vendor", true, true, 3);
    assert_eq!(rig.commands().take_name_lookups(), Vec::<Uuid>::new());
    assert!(rig.grid().jobs.is_empty());
    assert_eq!(rig.waiting().len(), 2);
    rig.allow("inventory", &["all"]);
    rig.gives(group(), "Vendor", true, true, 4);
    rig.files();
    assert_eq!(rig.calls(), [Call::AcceptInventory(group(), true, transaction(4), notecards())]);
}

// ------------------------------------------------- the perms commands

#[test]
fn perms_commands_change_the_rules_and_warn_when_nothing_changes() {
    let mut rig = Rig::new();
    let object = "01234567-9abc-defe-dcba-987654321000";
    let added = rig.perms("autoaccept", "inventory", &[object, "Avatar1"]);
    assert_eq!(
        answered(&added),
        Some(format!("inventory: {object} is auto-accepted\ninventory: Avatar1 is auto-accepted"))
    );
    assert_eq!(
        rig.told(),
        [
            format!("control: perms: inventory: {object} is auto-accepted"),
            "control: perms: inventory: Avatar1 is auto-accepted".to_string()
        ]
    );
    assert_eq!(rig.perms_status()[1], format!("inventory: {object}, Avatar1"));
    // Already there: a warning, and still a success.
    assert_eq!(
        answered(&rig.perms("autoaccept", "inventory", &["Avatar1"])),
        Some("warning: Avatar1 was auto-accepted for inventory already".to_string())
    );
    assert_eq!(rig.perms_status()[1], format!("inventory: {object}, Avatar1"));

    // Revoking one, then one that is not there, then everything.
    assert_eq!(
        answered(&rig.perms("revoke", "inventory", &[object])),
        Some(format!("inventory: {object} is not auto-accepted any more"))
    );
    assert_eq!(
        answered(&rig.perms("revoke", "inventory", &[object])),
        Some(format!("warning: {object} was not auto-accepted for inventory already"))
    );
    assert_eq!(
        answered(&rig.perms("revoke", "inventory", &["all"])),
        Some("inventory: nothing is auto-accepted any more".to_string())
    );
    assert_eq!(rig.perms_status()[1], "inventory: none");
    rig.told();

    // Everyone, and then an exception to it.
    assert_eq!(
        answered(&rig.perms("autoaccept", "anim", &["all"])),
        Some("anim: everyone is auto-accepted".to_string())
    );
    answered(&rig.perms("revoke", "anim", &[object]));
    assert_eq!(rig.perms_status()[2], format!("anim: all except {object}"));
    answered(&rig.perms("autoaccept", "anim", &[object]));
    assert_eq!(rig.perms_status()[2], "anim: all");
    // Rule changed: the log says so.
    answered(&rig.perms("revoke", "anim", &["all"]));
    assert_eq!(
        rig.told().last().unwrap(),
        "control: perms: anim: nothing is auto-accepted any more"
    );
}

#[test]
fn malformed_perms_commands_change_nothing() {
    let mut rig = Rig::new();
    let unknown = error(&rig.perms("autoaccept", "money", &["all"]));
    assert!(
        unknown.contains("`money` is no kind of request") && unknown.contains("`tp`, `inventory`"),
        "{unknown}"
    );
    // A refusal is logged as the operator's commands' are.
    assert_eq!(commands::take_refusals(), [format!("control: perms refused: {unknown}")]);
    assert!(error(&rig.perms("autoaccept", "anim", &["all", "Avatar1"])).contains("`all` stands alone"));
    assert!(error(&rig.perms("revoke", "anim", &["Avatar1", "All"])).contains("`all` stands alone"));
    // One bad name: the good one before it is not added either.
    assert!(error(&rig.perms("autoaccept", "anim", &["Avatar1", "Jane van Doe"])).contains("neither a UUID nor"));
    assert!(error(&rig.perms("autoaccept", "anim", &[])).contains("say whom"));
    assert_eq!(
        rig.perms_status(),
        [
            "tp: none",
            "inventory: none",
            "anim: none",
            "attach: none",
            "controls: none",
            "camera: none",
            "group: none",
            "tprequest: none",
            "friend: none",
            "experience: none"
        ]
    );
    assert!(!rig.moved());
}

#[test]
fn perms_commands_need_no_session() {
    // Between logins: the bot has no session, and no stand-in for one.
    let mut bot = rslbot(full());
    assert_eq!(ok(&mut bot, "perms\tautoaccept\ttp\tJane Doe"), "tp: Jane Doe is auto-accepted");
    let status = ok(&mut bot, "perms\tstatus");
    assert!(status.starts_with("tp: Jane Doe\ninventory: none\n"), "{status}");
    assert_eq!(status.lines().count(), 10);
    // The rules outlive a session.
    bot.drop_session();
    assert!(ok(&mut bot, "perms\tstatus").starts_with("tp: Jane Doe\n"));
    // And the rule applies from the next login on.
    let mut rig = Rig::new();
    rig.allow("tp", &["Jane Doe"]);
    rig.commands().session_lost();
    rig.offer(jane(), "Jane Doe", lure(1));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
}

#[test]
fn the_configs_rules_are_what_the_bot_starts_with() {
    let mut rig = Rig::with(Config {
        perms: rules(
            &[(Kind::Tp, &["Jane Doe"])],
            &[Kind::Anim],
            &[(Kind::Anim, &["01234567-9abc-defe-dcba-987654321000"])],
        ),
        ..bare()
    });
    assert_eq!(
        rig.perms_status(),
        [
            "tp: Jane Doe",
            "inventory: none",
            "anim: all except 01234567-9abc-defe-dcba-987654321000",
            "attach: none",
            "controls: none",
            "camera: none",
            "group: none",
            "tprequest: none",
            "friend: none",
            "experience: none"
        ]
    );
    rig.offer(jane(), "Jane Doe", lure(1));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
}

#[test]
fn the_configs_perms_are_the_rules_the_bot_starts_with() {
    let mut bot = rslbot(Config {
        perms: rules(
            &[(Kind::Tp, &["Jane Doe"])],
            &[Kind::Anim],
            &[(Kind::Anim, &["01234567-9abc-defe-dcba-987654321000"])],
        ),
        ..full()
    });
    // Rules from the config.
    assert_eq!(
        ok(&mut bot, "perms\tstatus"),
        "tp: Jane Doe\ninventory: none\nanim: all except 01234567-9abc-defe-dcba-987654321000\n\
         attach: none\ncontrols: none\ncamera: none\ngroup: none\ntprequest: none\nfriend: none\nexperience: none"
    );
    // Without the table nothing is accepted by itself.
    let mut bot = rslbot(full());
    assert!(ok(&mut bot, "perms\tstatus").starts_with("tp: none\ninventory: none\n"));
}

pub(crate) const JANE_OBJECT: &str = "01234567-9abc-defe-dcba-987654321000";

#[test]
fn the_head_of_the_script_sets_what_the_deprecated_keys_set() {
    // The head of the startup script is carried out before the first
    // login: `perms autoaccept anim all` sets the rule then.
    let mut scripted = rslbot(Config {
        startup: script(&format!(
            "# as the tables below\nrlv mode on\nrlv persist follow\nrlv persist override sit tp\n\
             perms autoaccept tp \"Jane Doe\"\nperms autoaccept anim all\nperms revoke anim {JANE_OBJECT}\n"
        )),
        ..full()
    });
    scripted.startup_head(Instant::now()).unwrap();
    let mut keyed = rslbot(Config {
        rlv_persist: RlvPersist::Follow,
        persist_override: PersistOverride { sit: true, tp: true },
        perms: rules(&[(Kind::Tp, &["Jane Doe"])], &[Kind::Anim], &[(Kind::Anim, &[JANE_OBJECT])]),
        ..rlv_on()
    });
    for status in ["rlv\tstatus", "perms\tstatus"] {
        assert_eq!(ok(&mut scripted, status), ok(&mut keyed, status), "{status}");
    }
    assert!(ok(&mut scripted, "perms\tstatus").contains(&format!("anim: all except {JANE_OBJECT}")));
    assert!(ok(&mut scripted, "rlv\tstatus").starts_with("rlv: on\npersist: follow\npersist override: sit, tp"));
    // None of it touched the placement, and nothing is left to run.
    assert!(!scripted.is_manual());
    assert_eq!(scripted.held(), keyed.held());
    assert!(script_is_over(&scripted));
    // A `perms` command the handler refuses is reported with its line.
    let mut refusing = rslbot(Config {
        startup: script("rlv mode on\nperms autoaccept money all\nsay hello\n"),
        ..full()
    });
    let error = refusing.startup_head(Instant::now()).unwrap_err();
    assert_eq!(error.line, 2);
    assert!(
        error.reason.contains("`tp`") && error.reason.contains("`camera`"),
        "{}",
        error.reason
    );
}

#[test]
fn the_rules_are_a_handlers_and_the_waiting_requests_the_bots() {
    // The rules are a handler's.
    let mut rig = Rig::rslbot(full());
    assert_eq!(
        answered(&rig.perms("autoaccept", "tp", &["Jane Doe"])),
        Some("tp: Jane Doe is auto-accepted".to_string())
    );
    // Waiting request shown: after the ten rule lines.
    rig.janes_asks(ball(), ANIM | CONTROLS);
    let status = rig.perms_status();
    assert_eq!(status.len(), 11);
    assert_eq!(status[0], "tp: Jane Doe");
    assert_eq!(
        status[10],
        format!("waiting: anim, controls from Dance Ball <{}> of Jane Doe <{}>", ball(), jane())
    );
    // Waiting friendship offer shown.
    rig.befriends(ann(), "Ann Poe", 0x41);
    assert_eq!(rig.perms_status()[11], format!("waiting: friend from Ann Poe <{}>", ann()));
    // Waiting invitation shown.
    rig.list(usual());
    rig.invited_into_fishers(1, 250, true);
    assert_eq!(
        rig.perms_status()[12],
        format!("waiting: group from Jane Doe <{}>: \"Fishers\" <{}>, L$250", jane(), fishers())
    );
    // `perms waiting` is the bot's own, and lists every request but the
    // invitation.
    assert_eq!(rig.numbers(), ["1", "2"]);
    // Between logins: the ten rule lines.
    let mut bot = rslbot(full());
    assert_eq!(ok(&mut bot, "perms\tstatus").lines().count(), 10);
}

// ---------------------------------------------- what the switch changes

#[test]
fn a_request_the_rules_accept_is_handed_to_the_handler_and_accepted_by_its_number() {
    let mut rig = Rig::rslbot(full());
    rig.allow("anim", &["all"]);
    // An unrelated offer takes the first number.
    rig.gives(john(), "John Roe", false, false, 1);
    rig.fired();
    rig.janes_asks(ball(), ANIM);
    // The handler was handed the `request:script` event of request 2...
    assert_eq!(rig.fired(), [("request:script", 2)]);
    // ...and gave the `accept` that names it: the bot granted it, and
    // the request that waited before it still waits.
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM)]);
    assert_eq!(rig.numbers(), ["1"]);
    assert_eq!(
        rig.told().last().map(String::as_str),
        Some(
            format!(
                "handler accept-script: permission request (anim) from Dance Ball <{}> of Jane Doe <{}>: accepted",
                ball(),
                jane()
            )
            .as_str()
        )
    );
}

#[test]
fn a_bot_without_the_rules_lets_every_request_wait() {
    // A bot without the rules: the config's table makes the rule for
    // `tp` `all`, and no handler holds it.
    let mut rig = Rig::bare_bot(Config {
        perms: rules(&[], &[Kind::Tp], &[]),
        ..full()
    });
    rig.offer(jane(), "Jane Doe", lure(1));
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.numbers(), ["1"]);
    let reason = error(&rig.perms("autoaccept", "tp", &["all"]));
    assert!(reason.contains("`perms`") && reason.contains("no handler"), "{reason}");
    let reason = error(&rig.command(Request::Perms(PermsRequest::Status)));
    assert!(reason.contains("`perms`"), "{reason}");
    rig.accept("tp", None);
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
    assert_eq!(rig.numbers(), [] as [&str; 0]);
}

#[test]
fn rlv_without_the_rules_still_drops_and_accepts() {
    // RLV without the rules: the bot grants what `acceptpermission`
    // grants.
    let mut rig = Rig::bare_bot(full());
    rig.hold(&["acceptpermission"]);
    rig.janes_asks(ball(), CONTROLS);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), CONTROLS)]);
    // Accepted for RLV: a line of the bot names the request and
    // `acceptpermission`, and none starts with `autoaccept:`.
    assert_eq!(
        rig.told(),
        [format!(
            "permission request (controls) from Dance Ball <{}> of Jane Doe <{}>: \
             accepted for RLV, which holds `acceptpermission`",
            ball(),
            jane()
        )]
    );
    assert_eq!(rig.fired(), []);
    // And drops what `tplure` forbids.
    rig.hold(&["tplure"]);
    rig.offer(jane(), "Jane Doe", lure(1));
    assert_eq!((rig.calls(), rig.numbers().len()), (vec![], 0));
    assert_eq!(rig.fired(), []);
}

#[test]
fn an_accepted_offer_says_whose_movement_it_was() {
    // An offer the rules accept: `handler`, naming the handler of the
    // rule.
    let mut rig = Rig::rslbot(full());
    rig.allow("tp", &["all"]);
    rig.offer(jane(), "Jane Doe", lure(1));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
    let moves = rig.moves();
    assert_eq!(moves.len(), 1, "{moves:?}");
    assert_eq!((moves[0].by, moves[0].handler.as_deref()), (SentBy::Handler, Some("accept-tp")));
    // An offer accepted for RLV: `bot`.
    let mut rig = Rig::rslbot(full());
    rig.hold(&["accepttp"]);
    rig.offer(jane(), "Jane Doe", lure(2));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(2))]);
    let moves = rig.moves();
    assert_eq!(moves.len(), 1, "{moves:?}");
    assert_eq!((moves[0].by, &moves[0].handler), (SentBy::Bot, &None));
}

#[test]
fn requests_wait_until_they_are_accepted_declined_or_forgotten() {
    let mut rig = Rig::new();
    // Rule added later: the offer still waits for `accept tp`.
    rig.offer(jane(), "Jane Doe", lure(1));
    rig.allow("tp", &["Jane Doe"]);
    assert_eq!((rig.calls(), rig.waiting().len()), (vec![], 1));
    assert!(!rig.moved());
    // Newer offer that the rules accept: the later offer is accepted by
    // itself, and no teleport offer of Jane Doe waits.
    rig.offer(jane(), "Jane Doe", lure(2));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(2))]);
    assert_eq!(rig.waiting(), [] as [&str; 0]);
    // Several offers of one avatar: three inventory offers wait.
    for byte in 1..=3 {
        rig.gives(john(), "John Roe", false, false, byte);
    }
    assert_eq!(rig.waiting().len(), 3);
    // Declined: no teleport offer waits.
    rig.offer(john(), "John Roe", lure(3));
    answered(&rig.decline("tp", None));
    assert_eq!(rig.waiting().len(), 3);
    // Friendship offered twice, and asked twice: the later one of each.
    rig.befriends(ann(), "Ann Poe", 0x41);
    rig.befriends(ann(), "Ann Poe", 0x42);
    rig.asks_to_come(ann(), "Ann Poe");
    rig.asks_to_come(ann(), "Ann Poe");
    assert_eq!(rig.waiting().len(), 5);
    // Experience after a permission request: one request of that script
    // waits, of the kind `experience`.
    rig.janes_asks(ball(), CONTROLS);
    assert!(rig.waiting().last().unwrap().starts_with("waiting: controls"));
    rig.grid().no_experiences = true;
    rig.invites_into(ball(), EXPERIENCE, realms());
    rig.owned(ball(), jane(), Uuid::nil());
    assert_eq!(rig.waiting().len(), 6);
    assert!(rig.waiting().last().unwrap().starts_with("waiting: experience"));
    // Session lost: after the next login no request waits.
    rig.bot.drop_session();
    assert_eq!(rig.waiting(), [] as [&str; 0]);
}

#[test]
fn a_request_the_rules_accept_is_never_seen_waiting() {
    // Not seen waiting: by the time anything outside the handlers can
    // look, the request is out of the waiting ones.
    let mut rig = Rig::new();
    rig.allow("anim", &["all"]);
    rig.janes_asks(ball(), ANIM);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM)]);
    assert_eq!(rig.numbers(), [] as [&str; 0]);
    let told = rig.told();
    assert!(told.iter().all(|line| !line.contains("waits")), "{told:?}");
}

#[test]
fn every_request_that_begins_to_wait_has_a_number() {
    let mut rig = Rig::new();
    // Counting up: a teleport offer and then an inventory offer.
    rig.offer(john(), "John Roe", lure(1));
    rig.gives(john(), "John Roe", false, false, 1);
    assert_eq!(rig.numbers(), ["1", "2"]);
    // Accepted by rule: the offer the rules accepted was request 3.
    rig.allow("tp", &["Jane Doe"]);
    rig.fired();
    rig.offer(jane(), "Jane Doe", lure(2));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(2))]);
    assert_eq!(rig.fired(), [("request:tp", 3)]);
    rig.gives(john(), "John Roe", false, false, 2);
    assert_eq!(rig.numbers(), ["1", "2", "4"]);
    // Accepted for RLV: such an offer never waits and has no number.
    rig.hold(&[&format!("accepttp:{}", ann())]);
    rig.offer(ann(), "Ann Poe", lure(3));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(3))]);
    rig.gives(john(), "John Roe", false, false, 3);
    assert_eq!(rig.numbers(), ["1", "2", "4", "5"]);
    // Number that does not wait.
    let reason = error(&rig.decline("inventory", Some("#12")));
    assert!(reason.contains("`inventory`") && reason.contains("#12"), "{reason}");
    assert_eq!(rig.calls(), []);
    // After a new login the numbers go on, and the old ones name
    // nothing.
    rig.commands().session_lost();
    assert_eq!(rig.numbers(), [] as [&str; 0]);
    rig.offer(john(), "John Roe", lure(4));
    assert_eq!(rig.numbers(), ["6"]);
    assert!(error(&rig.accept("tp", Some("#1"))).contains("no request #1 of kind `tp` waits"));
}

#[test]
fn a_request_that_waits_is_logged_with_the_command_that_accepts_it() {
    // Request that waits.
    let mut rig = Rig::new();
    rig.janes_asks(ball(), ANIM);
    assert_eq!(
        rig.told(),
        [format!(
            "permission request (anim) from Dance Ball <{}> of Jane Doe <{}>: waits; `rslbot ctl accept anim` accepts it",
            ball(),
            jane()
        )]
    );
    // An operator's `accept` is logged as the operator's.
    answered(&rig.accept("anim", None));
    let told = rig.told();
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(
        told[0].starts_with("control: accept anim: permission request (anim) from Dance Ball") && told[0].ends_with(": accepted"),
        "{told:?}"
    );
    // The handler's is not: its own lines say that it acts and what it
    // accepted.
    rig.allow("anim", &["all"]);
    rig.janes_asks(ball(), ANIM);
    let told = rig.told();
    assert_eq!(told.len(), 2, "{told:?}");
    assert_eq!(told[0], "handler accept-script: acting on request:script");
    assert!(told[1].starts_with("handler accept-script: permission request (anim)"), "{told:?}");
}

// ------------------------------------------------------ requests and RLV

#[test]
fn a_rule_does_not_take_a_seated_avatar_off_a_seat_unsit_holds() {
    let mut rig = Rig::new();
    rig.allow("tp", &["all"]);
    rig.hold(&["unsit"]);
    rig.grid().sitting = Sitting::Object;
    rig.offer(jane(), "Jane Doe", lure(0x71));
    assert_eq!(rig.calls(), []);
    assert!(!rig.moved());
    assert_eq!(rig.waiting().len(), 1);
    // Accept refused: the handler's line names its `accept` of the
    // offer and `unsit`, and after it the bot's says that the offer
    // waits.
    let told = rig.told();
    let offer = format!("teleport offer from Jane Doe <{}>", jane());
    assert_eq!(
        told,
        [
            "handler accept-tp: acting on request:tp".to_string(),
            format!("handler accept-tp: accept tp #1 refused: unsit, held by Collar <{}>", collar()),
            format!("{offer}: waits; `rslbot ctl accept tp` accepts it")
        ]
    );
    // And under `tplure` the rule accepts nothing: the offer is dropped.
    rig.hold(&["tplure"]);
    rig.offer(john(), "John Roe", lure(0x72));
    assert_eq!(rig.waiting().len(), 1);
}

#[test]
fn acceptpermission_grants_attach_and_controls_whatever_the_rules() {
    let mut rig = Rig::new();
    rig.hold(&["acceptpermission"]);
    rig.janes_asks(ball(), ATTACH | CONTROLS);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ATTACH | CONTROLS)]);
    assert_eq!(rig.fired(), [], "the handler is not asked");
    // The other kinds still follow their rules.
    rig.janes_asks(other_ball(), CONTROLS | ANIM);
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.waiting().len(), 1);
    // Other kinds from everyone: the handler of the rules reads the
    // controls as granted, and the animations decide.
    rig.allow("anim", &["all"]);
    rig.janes_asks(other_ball(), CONTROLS | ANIM);
    assert_eq!(rig.calls(), [Call::Grant(other_ball(), script_of(other_ball()), CONTROLS | ANIM)]);
    assert_eq!(
        rig.waiting(),
        [] as [&str; 0],
        "the script's earlier request went with the later one"
    );
    // The rules themselves are what they were.
    assert!(
        rig.perms_status().iter().any(|line| line.starts_with("controls: none")),
        "{:?}",
        rig.perms_status()
    );
    // With the rule for the animations an empty list it waits again.
    answered(&rig.perms("revoke", "anim", &["all"]));
    rig.janes_asks(ball(), CONTROLS | ANIM);
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.waiting().len(), 1);
}

#[test]
fn denypermission_drops_requests_for_attach_and_controls() {
    let mut rig = Rig::new();
    rig.allow("attach", &["all"]);
    rig.hold(&["denypermission", "acceptpermission"]);
    rig.janes_asks(ball(), ATTACH);
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.waiting().len(), 0);
    assert_eq!(rig.fired(), []);
    assert!(error(&rig.accept("attach", None)).contains("no request"));
    // Animations are not its business.
    rig.janes_asks(ball(), ANIM);
    assert_eq!(rig.waiting().len(), 1);
}

#[test]
fn rlv_comes_before_the_rules_of_requests_to_be_teleported() {
    let mut rig = Rig::new();
    // Dropped under the restriction `tprequest`, whatever the rule.
    rig.allow("tprequest", &["all"]);
    rig.hold(&["tprequest"]);
    rig.told();
    rig.asks_to_come(jane(), "Jane Doe");
    assert_eq!(rig.calls(), []);
    let told = rig.told();
    assert!(told.len() == 1 && told[0].contains("dropped: tprequest"), "{told:?}");
    assert_eq!(rig.waiting(), [] as [&str; 0]);
    // Answered for `accepttprequest`, whatever the rule.
    rig.lift_all();
    answered(&rig.perms("revoke", "tprequest", &["all"]));
    rig.hold(&["accepttprequest"]);
    rig.asks_to_come(jane(), "Jane Doe");
    assert_eq!(rig.calls(), [Call::OfferTp(jane(), "Join me in Home".into())]);
    assert_eq!(rig.waiting(), [] as [&str; 0]);
    assert!(rig.perms_status().contains(&"tprequest: none".to_string()));
    assert_eq!(rig.fired(), [], "neither was the handler's to decide");
}

#[test]
fn inventory_offers_are_untouched_by_rlv() {
    // Inventory offers are untouched: under `tplure` and
    // `denypermission` the rule for `inventory` accepts as without RLV.
    let mut rig = Rig::new();
    rig.hold(&["tplure", "denypermission"]);
    rig.allow("inventory", &["all"]);
    rig.gives(jane(), "Jane Doe", false, false, 1);
    rig.files();
    assert_eq!(rig.calls(), [Call::AcceptInventory(jane(), false, transaction(1), notecards())]);
    // Auto-accepted avatar under tplure: the offer is dropped, and the
    // log says why.
    rig.allow("tp", &["all"]);
    rig.told();
    rig.offer(jane(), "Jane Doe", lure(1));
    assert_eq!((rig.calls(), rig.waiting().len()), (vec![], 0));
    let told = rig.told();
    assert!(told.len() == 1 && told[0].contains("dropped: tplure"), "{told:?}");
}

// ------------------------------------------------- the newer kinds

#[test]
fn a_friendship_offer_is_accepted_by_rule_and_the_latest_of_an_avatar_is_kept() {
    let mut rig = Rig::new();
    // Nothing is accepted by itself before a `perms` command says so.
    assert!(rig.perms_status().contains(&"friend: none".to_string()));
    rig.allow("friend", &["Ann Poe"]);
    rig.befriends(ann(), "Ann Poe", 0x41);
    rig.finds(inventory::ASSET_CALLING_CARD, calling_cards());
    assert_eq!(
        rig.calls(),
        [Call::AnswerFriendship(ann(), transaction(0x41), calling_cards(), true)]
    );
    assert_eq!(
        rig.told(),
        [
            "handler accept-friend: acting on request:friend".to_string(),
            format!("handler accept-friend: friendship offer from Ann Poe <{}>: accepted", ann())
        ]
    );
    assert!(rig.grid().friends.is_friend(ann()));
    assert!(!rig.moved());
    // Whoever is not listed waits, with the later of two offers.
    rig.befriends(john(), "John Roe", 0x42);
    rig.befriends(john(), "John Roe", 0x43);
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.waiting().len(), 1);
    rig.accept("friend", None);
    rig.finds(inventory::ASSET_CALLING_CARD, calling_cards());
    assert_eq!(
        rig.calls(),
        [Call::AnswerFriendship(john(), transaction(0x43), calling_cards(), true)]
    );
}

#[test]
fn a_friendship_offer_is_not_accepted_without_the_calling_cards_folder() {
    let mut rig = Rig::new();
    rig.allow("friend", &["all"]);
    // No inventory service: the offer the rule accepts waits.
    rig.grid().no_inventory = true;
    rig.befriends(ann(), "Ann Poe", 0x41);
    assert_eq!(rig.calls(), []);
    let told = rig.told();
    assert!(
        told.len() == 3
            && told[1].starts_with("handler accept-friend: accept friend #1 refused: ")
            && told[1].contains(inventory::NO_SERVICE),
        "{told:?}"
    );
    assert!(told[2].ends_with(": waits; `rslbot ctl accept friend` accepts it"), "{told:?}");
    assert_eq!(rig.waiting().len(), 1);
    // And the command is refused, and leaves it waiting.
    assert!(error(&rig.accept("friend", None)).contains(inventory::NO_SERVICE));
    assert_eq!((rig.calls(), rig.waiting().len()), (vec![], 1));
    // A grid that has no such folder, or does not say in time.
    rig.grid().no_inventory = false;
    let answer = rig.accept("friend", None);
    let (id, _) = rig.job();
    rig.answer(id, Err(Failed::Reason("the inventory has no Calling Cards folder".into())));
    assert!(error(&answer).contains("no Calling Cards folder"));
    assert_eq!((rig.calls(), rig.waiting().len()), (vec![], 1));
    let answer = rig.accept("friend", None);
    rig.now += inventory::LIMIT + Duration::from_secs(4);
    let now = rig.now;
    rig.commands().tick(now);
    assert!(error(&answer).contains("did not say within"));
    assert_eq!(rig.waiting().len(), 1);
    assert!(!rig.grid().friends.is_friend(ann()));
}

#[test]
fn a_request_to_be_teleported_is_answered_by_rule_for_those_it_lists() {
    let mut rig = Rig::new();
    rig.allow("tprequest", &["Jane Doe"]);
    rig.asks_to_come(jane(), "Jane Doe");
    assert_eq!(rig.calls(), [Call::OfferTp(jane(), "Join me in Home".into())]);
    assert_eq!(
        rig.told(),
        [
            "handler accept-tprequest: acting on request:tprequest".to_string(),
            format!(
                "handler accept-tprequest: request of Jane Doe <{}> to be teleported here: accepted",
                jane()
            )
        ]
    );
    assert!(!rig.moved(), "the bot's avatar goes nowhere");
    rig.asks_to_come(john(), "John Roe");
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.waiting().len(), 1);
}

#[test]
fn an_experience_request_is_decided_by_the_experience_and_without_its_name() {
    let mut rig = Rig::new();
    rig.allow("experience", &[&realms().to_string()]);
    rig.invites_into(ball(), EXPERIENCE, realms());
    rig.calls();
    // Neither the owner nor the name comes within the limit.
    rig.now += LOOKUP_LIMIT;
    rig.decide_late();
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), EXPERIENCE)]);
    let told = rig.told();
    assert!(
        told.len() == 2
            && told[0] == "handler accept-experience: acting on request:experience"
            && told[1].starts_with("handler accept-experience: ")
            && told[1].contains(&format!("the experience {}", realms()))
            && told[1].ends_with(": accepted"),
        "{told:?}"
    );
    // The name takes no part: an experience named as a listed avatar is not that avatar.
    answered(&rig.perms("revoke", "experience", &["all"]));
    rig.allow("experience", &["Linden Realms"]);
    rig.invites_into(other_ball(), EXPERIENCE, realms());
    rig.owned(other_ball(), jane(), Uuid::nil());
    rig.named(realms(), Some("Linden Realms"));
    assert!(!rig.calls().iter().any(|call| matches!(call, Call::Grant(..))));
    assert_eq!(rig.waiting().len(), 1);
    // The object's owner does, as for any script.
    rig.allow("experience", &["Jane Doe"]);
    rig.invites_into(other_ball(), EXPERIENCE, realms());
    rig.owned(other_ball(), jane(), Uuid::nil());
    rig.named(realms(), Some("Linden Realms"));
    assert!(rig
        .calls()
        .contains(&Call::Grant(other_ball(), script_of(other_ball()), EXPERIENCE)));
    assert_eq!(rig.waiting(), [] as [&str; 0]);
}

// ------------------------------------------------------ invitations

#[test]
fn an_invitation_waits_for_the_group_and_the_inviter() {
    let mut rig = Rig::listed();
    rig.allow("group", &[&jane().to_string()]);
    let other = fishers();
    rig.invited(other, invitation(1), "Jane Doe", 0);
    let calls = rig.calls();
    let query = match &calls[..] {
        [Call::Find(query, name), Call::GroupProfile(group)] if name == "jane doe" && *group == other => *query,
        other => panic!("{other:?}"),
    };
    rig.profile(profile(other, "Fishers", 0, true));
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.fired(), [], "no event before the group and the inviter are looked up");
    rig.found(query, &[(jane(), "Jane Doe".to_string())]);
    assert_eq!(rig.calls(), [Call::Answer(other, invitation(1), true)]);
    assert_eq!(rig.fired().len(), 1);
    // The list confirms it, and the handler's `accept group` is answered.
    assert_eq!(rig.told(), ["handler accept-group: acting on request:group"]);
    let mut groups = usual();
    groups.push(member(other, "Fishers", 0, true));
    rig.list(groups);
    let told = rig.told();
    assert_eq!(
        told.last().map(String::as_str),
        Some(
            format!(
                "handler accept-group: invitation from Jane Doe <{}> into \"Fishers\" <{other}>: accepted",
                jane()
            )
            .as_str()
        ),
        "{told:?}"
    );
    assert_eq!(rig.waiting(), [] as [&str; 0]);
}

#[test]
fn an_inviter_the_grid_does_not_find_is_matched_by_nothing() {
    let mut rig = Rig::listed();
    rig.allow("group", &[&jane().to_string()]);
    rig.invited_into_fishers(1, 0, false);
    assert_eq!(rig.calls(), []);
    let told = rig.told();
    assert!(
        told.iter()
            .any(|line| line.contains("Fishers") && line.contains("Jane Doe") && line.contains("waits")),
        "{told:?}"
    );
    // Nor by name: `$ev.sender.person` is absent while the grid has not
    // found the inviter, and the invitation waits.
    let mut rig = Rig::listed();
    rig.allow("group", &["Jane Doe"]);
    rig.invited_into_fishers(2, 0, false);
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.waiting().len(), 1);
    // Found, the inviter is matched by name.
    rig.invited_into_fishers(3, 0, true);
    assert_eq!(rig.calls(), [Call::Answer(fishers(), invitation(3), true)]);
}

#[test]
fn an_invitation_with_a_fee_is_never_accepted_by_itself() {
    // Paid group under all.
    let mut rig = Rig::listed();
    rig.allow("group", &["all"]);
    rig.invited_into_fishers(1, 250, false);
    assert_eq!(rig.calls(), [], "nothing is sent, and nothing is paid");
    let other = fishers();
    let told = rig.told();
    let line = told.iter().find(|line| line.contains("waits")).expect("a line");
    assert!(
        line.contains("L$250") && line.contains("Fishers") && line.contains(&other.to_string()),
        "{line}"
    );
    assert!(line.contains(&format!("rslbot ctl accept group {other} --pay 250")), "{line}");
    assert!(told.iter().all(|line| !line.starts_with("handler accept-")), "{told:?}");
    let waiting = rig.waiting();
    assert!(
        waiting.len() == 1 && waiting[0].contains("group") && waiting[0].contains("Fishers") && waiting[0].contains("L$250"),
        "{waiting:?}"
    );
    // `accept group` without `--pay` refuses it for every handler as it
    // does for the operator.
    let reason = error(&rig.accept("group", Some(&other.to_string())));
    assert!(reason.contains("--pay 250"), "{reason}");
    assert_eq!(rig.waiting().len(), 1);
    // Free group of a listed inviter.
    rig.invited(dancers(), invitation(2), "Jane Doe", 0);
    rig.advance(10);
    assert!(rig.calls().contains(&Call::Answer(dancers(), invitation(2), true)));
}

#[test]
fn rlv_does_not_apply_to_invitations() {
    let mut rig = Rig::listed();
    rig.hold(&["recvim", "sendim", "setgroup"]);
    rig.grid().sitting = Sitting::Object;
    rig.allow("group", &["all"]);
    rig.invited_into_fishers(3, 0, false);
    assert_eq!(rig.calls(), [Call::Answer(fishers(), invitation(3), true)]);
    assert!(!rig.moved());
}

// --------------------------------------- the placement and the rules

#[test]
fn a_teleport_offer_accepted_by_rule_puts_a_holding_bot_in_manual_mode() {
    use russel_core::bot::testing::{looks, Around};
    use russel_core::config::testing::{OBJECT, PERSIST_CFG};
    // Teleport offer accepted by rule: all three handlers, holding the
    // config's place, and the rule for `tp` lists Jane Doe.
    let mut rig = Rig::rslbot(Config {
        persist: PERSIST_CFG,
        perms: rules(&[(Kind::Tp, &["Jane Doe"])], &[], &[]),
        ..full()
    });
    let seat = Uuid::parse_str(OBJECT).unwrap();
    // The avatar is where it is held: in `Target`, on its seat.
    hear(&mut rig.bot, SessionEvent::RegionEntered("Target".to_string()));
    looks(&mut rig.bot, Some(Around::standing("Target", [128.0, 128.0, 25.0])));
    assert_eq!(rig.calls(), [Call::Sit(seat)]);
    hear(
        &mut rig.bot,
        SessionEvent::Seated(session::Sat {
            prim: seat,
            requested: None,
        }),
    );
    looks(&mut rig.bot, Some(Around::seated("Target", seat, [129.33, 127.6, 26.45], true)));
    assert!(!rig.bot.is_manual());
    let held = rig.bot.held().clone();
    rig.calls();
    rig.moves();
    // She offers a teleport, and the avatar arrives where she is.
    rig.offer(jane(), "Jane Doe", lure(1));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
    let moves = rig.moves();
    assert_eq!((moves.len(), moves[0].by), (1, SentBy::Handler));
    assert!(rig.bot.is_manual(), "the placement handler stopped holding the avatar");
    hear(&mut rig.bot, SessionEvent::RegionEntered("Elsewhere".to_string()));
    looks(&mut rig.bot, Some(Around::standing("Elsewhere", [10.0, 10.0, 20.0])));
    // It is not teleported back, however long the bot waits.
    for seconds in [1, 30, 600] {
        serve(&mut rig.bot, Instant::now() + Duration::from_secs(seconds));
    }
    assert_eq!(rig.calls(), []);
    assert!(rig.bot.is_manual());
    // What was held is what `home` returns to.
    assert_eq!(rig.bot.held(), &held);
    assert_eq!(ok(&mut rig.bot, "home"), held.to_string());
    assert!(!rig.bot.is_manual());

    // An avatar that is not listed changes nothing.
    let mut rig = Rig::rslbot(Config {
        persist: PERSIST_CFG,
        perms: rules(&[(Kind::Tp, &["Jane Doe"])], &[], &[]),
        ..full()
    });
    rig.offer(john(), "John Roe", lure(2));
    assert_eq!(rig.calls(), []);
    assert!(!rig.bot.is_manual());
}

#[test]
fn a_rule_of_the_startup_script_is_there_at_the_first_login() {
    use russel_core::bot::testing::{looks, script_waits, Around};
    use russel_core::config::testing::{OBJECT, PERSIST_CFG};
    // Rules there at the first login: the script starts with the rule,
    // and the config has `sit` with an object that does not exist.
    let mut rig = Rig::rslbot(Config {
        persist: PERSIST_CFG,
        startup: script("perms autoaccept tp \"Jane Doe\"\nsay hello\n"),
        ..full()
    });
    rig.bot.startup_head(Instant::now()).unwrap();
    hear(&mut rig.bot, SessionEvent::RegionEntered("Target".to_string()));
    looks(&mut rig.bot, Some(Around::standing("Target", [128.0, 128.0, 25.0])));
    assert_eq!(rig.calls(), [Call::Sit(Uuid::parse_str(OBJECT).unwrap())]);
    hear(&mut rig.bot, SessionEvent::SitFailed("no such object".to_string()));
    assert!(script_waits(&rig.bot), "the config placement was never reached");
    // Jane Doe offers a teleport after the login: the bot accepts the
    // offer by itself all the same.
    rig.offer(jane(), "Jane Doe", lure(1));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
    assert!(rig.bot.is_manual());
}

#[test]
fn granting_a_script_or_accepting_inventory_leaves_the_bot_holding() {
    use russel_core::config::testing::PERSIST_CFG;
    let mut rig = Rig::rslbot(Config {
        persist: PERSIST_CFG,
        perms: rules(&[], &[Kind::Anim, Kind::Inventory], &[]),
        ..full()
    });
    rig.janes_asks(ball(), ANIM);
    rig.gives(jane(), "Jane Doe", false, false, 9);
    assert!(rig.calls().contains(&Call::Grant(ball(), script_of(ball()), ANIM)));
    assert_eq!(rig.grid().jobs.len(), 1, "the folder for the notecard is being looked for");
    assert!(!rig.moved());
    assert!(!rig.bot.is_manual());
}

#[test]
fn a_bot_without_handlers_refuses_the_perms_commands_of_the_rules() {
    let mut bot = bot_with(full(), Vec::new());
    for line in ["perms\tautoaccept\ttp\tall", "perms\trevoke\ttp\tall", "perms\tstatus"] {
        let reason = refused(&mut bot, line);
        assert!(reason.contains("`perms`") && reason.contains("no handler"), "{line}: {reason}");
    }
}

// ------------------------------------------ the rules as handlers and lists

impl Rig {
    /// Carries out a command written as the startup script has it; it is
    /// not refused.
    fn ctl(&mut self, text: &str) -> String {
        ok(&mut self.bot, &super::requests::line(text))
    }

    /// A script in an object of John Roe's asks, and the simulator
    /// confirms the owner.
    fn johns_asks(&mut self, object: Uuid, permissions: i32) {
        self.hear(SessionEvent::PermissionRequest {
            object,
            item: script_of(object),
            object_name: "Dance Ball".to_string(),
            owner_name: "John Roe".to_string(),
            permissions,
            experience: None,
        });
        self.owned(object, john(), Uuid::nil());
        self.grid().calls.retain(|call| !matches!(call, Call::OwnerOf(_)));
    }
}

#[test]
fn script_requests_for_several_permissions() {
    // One of them from a list: the request for both is accepted by
    // `accept-script`, and the same request of John Roe's object is
    // granted animations alone.
    let mut rig = Rig::new();
    rig.allow("anim", &["all"]);
    rig.allow("controls", &["Jane Doe"]);
    rig.janes_asks(ball(), ANIM | CONTROLS);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM | CONTROLS)]);
    assert_eq!(rig.told()[0], "handler accept-script: acting on request:script");
    rig.johns_asks(other_ball(), ANIM | CONTROLS);
    assert_eq!(rig.calls(), [Call::Grant(other_ball(), script_of(other_ball()), ANIM)]);
    assert_eq!(rig.waiting(), [] as [&str; 0]);
    // One permission from everyone.
    rig.janes_asks(ball(), ANIM);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM)]);
    // Back to a list.
    answered(&rig.perms("revoke", "anim", &["all"]));
    let entry = "\n  if $ev.permissions contains anim and ( $ev.sender.person in $params.anim_avatars or $ev.sender in \
                 $params.anim_objects )\n";
    assert!(rig.ctl("handler accept-script show").contains(entry));
    assert!(rig.perms_status().contains(&"anim: none".to_string()));
    // Both from lists.
    let mut rig = Rig::new();
    rig.allow("anim", &["Jane Doe"]);
    rig.allow("controls", &["Jane Doe"]);
    rig.janes_asks(ball(), ANIM | CONTROLS);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM | CONTROLS)]);
    // On one list and not on the other: animations alone.
    answered(&rig.perms("revoke", "controls", &["Jane Doe"]));
    rig.allow("controls", &["John Roe"]);
    rig.janes_asks(other_ball(), ANIM | CONTROLS);
    assert_eq!(rig.calls(), [Call::Grant(other_ball(), script_of(other_ball()), ANIM)]);
    assert_eq!(rig.waiting(), [] as [&str; 0]);
    rig.janes_asks(ball(), ANIM);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM)]);
    // Both from everyone.
    let mut rig = Rig::new();
    rig.allow("anim", &["all"]);
    rig.allow("controls", &["all"]);
    let shown = rig.ctl("handler accept-script show");
    assert!(
        shown.contains("\n  if $ev.permissions contains attach and ( ") && shown.contains("\n  if $ev.permissions contains camera and ( "),
        "{shown}"
    );
    assert!(
        shown.contains("\n  if $ev.permissions contains anim\n") && shown.contains("\n  if $ev.permissions contains controls\n"),
        "{shown}"
    );
    rig.janes_asks(other_ball(), ANIM | CONTROLS);
    assert_eq!(rig.calls(), [Call::Grant(other_ball(), script_of(other_ball()), ANIM | CONTROLS)]);
    assert_eq!(rig.ctl("global"), "there are no globals");
}

#[test]
fn a_request_two_handlers_accept_is_accepted_once() {
    // "Upgrading": a handler written for what waited before may stay.
    let mut rig = Rig::new();
    rig.allow("anim", &["all"]);
    rig.allow("controls", &["Jane Doe"]);
    rig.ctl("global dancers type set<Avatar>");
    rig.ctl("global dancers add \"Jane Doe\"");
    rig.ctl("handler janes-dances event request:script");
    rig.ctl("handler janes-dances filter add $ev.sender.person in $globals.dancers");
    rig.ctl("handler janes-dances action accept $ev");
    rig.ctl("handler janes-dances enable");
    rig.janes_asks(ball(), ANIM | CONTROLS);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM | CONTROLS)]);
    assert_eq!(rig.waiting(), [] as [&str; 0]);
    let told = rig.told();
    assert!(
        told.iter()
            .any(|line| line.starts_with("handler accept-script: permission request")),
        "{told:?}"
    );
}

#[test]
fn the_handler_as_it_is_shown() {
    // Scenario "The handler as it is shown" of "Script requests for
    // several permissions".
    let mut rig = Rig::new();
    rig.allow("anim", &["Jane Doe"]);
    assert_eq!(rig.ctl("handler list"), "accept-script\trequest:script\tenabled");
    let shown = rig.ctl("handler accept-script show");
    assert!(shown.contains("\nfilter: none\n"), "{shown}");
    let blocks: Vec<&str> = shown
        .lines()
        .filter(|line| line.starts_with("  if $ev.permissions contains "))
        .collect();
    assert_eq!(blocks.len(), 4, "{shown}");
    for (block, kind) in blocks.iter().zip(["anim", "attach", "controls", "camera"]) {
        assert!(
            block.starts_with(&format!("  if $ev.permissions contains {kind} and ( ")),
            "{block}"
        );
    }
    assert!(shown.ends_with("\n  accept $ev $locals.grant"), "{shown}");
    assert_eq!(
        rig.ctl("handler accept-script param anim_avatars show"),
        "anim_avatars\tset<Avatar>\t1\njane doe"
    );
}

#[test]
fn where_a_rules_handlers_accept_less() {
    // A group's object and no exception.
    let mut rig = Rig::new();
    rig.allow("anim", &["all"]);
    rig.asks(ball(), ANIM);
    rig.owned(ball(), Uuid::nil(), group());
    assert!(rig.calls().contains(&Call::Grant(ball(), script_of(ball()), ANIM)));
    // A group's object once an avatar is excepted: no avatar's.
    answered(&rig.perms("revoke", "anim", &["John Roe"]));
    rig.asks(other_ball(), ANIM);
    rig.owned(other_ball(), Uuid::nil(), group());
    assert!(rig.calls().contains(&Call::Grant(other_ball(), script_of(other_ball()), ANIM)));
    // An object of the excepted avatar waits.
    let (johns_ball, unconfirmed, unconfirmed_later) = (
        Uuid::from_bytes([0xBC; 16]),
        Uuid::from_bytes([0xBD; 16]),
        Uuid::from_bytes([0xBE; 16]),
    );
    rig.johns_asks(johns_ball, ANIM);
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.waiting().len(), 1);
    // An owner that is not confirmed is accepted beside the exception,
    // which matches no request with no avatar behind it: the entry has
    // `is null`.
    let shown = rig.ctl("handler accept-script show");
    assert!(
        shown.contains(
            "if $ev.permissions contains anim and ( $ev.sender.person is null or $ev.sender.person not in \
             $params.anim_except_avatars )\n"
        ),
        "{shown}"
    );
    rig.asks(unconfirmed, ANIM);
    rig.calls();
    rig.now += LOOKUP_LIMIT;
    rig.decide_late();
    assert_eq!(rig.calls(), [Call::Grant(unconfirmed, script_of(unconfirmed), ANIM)]);
    // And without the exception, as before.
    answered(&rig.perms("autoaccept", "anim", &["John Roe"]));
    rig.asks(unconfirmed_later, ANIM);
    rig.calls();
    rig.now += LOOKUP_LIMIT;
    rig.decide_late();
    assert_eq!(rig.calls(), [Call::Grant(unconfirmed_later, script_of(unconfirmed_later), ANIM)]);
    // An inviter the bot has not learned waits once `group` has an
    // avatar as an exception: the rules match the inviter by name.
    let mut rig = Rig::listed();
    rig.allow("group", &["all"]);
    answered(&rig.perms("revoke", "group", &["John Roe"]));
    rig.invited_into_fishers(1, 0, false);
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.waiting().len(), 1);
    // Found, and no exception, the inviter's invitation is accepted.
    rig.invited_into_fishers(2, 0, true);
    assert_eq!(rig.calls(), [Call::Answer(fishers(), invitation(2), true)]);
    // Excepted for another permission: the animations are accepted, the
    // controls wait.
    let mut rig = Rig::new();
    rig.allow("anim", &["all"]);
    rig.allow("controls", &["all"]);
    answered(&rig.perms("revoke", "controls", &["John Roe"]));
    rig.johns_asks(ball(), ANIM);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM)]);
    rig.johns_asks(other_ball(), CONTROLS);
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.waiting().len(), 1);
    // Anybody else's is accepted.
    rig.janes_asks(other_ball(), CONTROLS);
    assert_eq!(rig.calls(), [Call::Grant(other_ball(), script_of(other_ball()), CONTROLS)]);
}

#[test]
fn exceptions_of_a_script_rule() {
    // Scenario "One object of a listed owner" of "Exceptions of a rule".
    let mut rig = Rig::new();
    rig.allow("anim", &["Jane Doe"]);
    answered(&rig.perms("autoaccept", "anim", &["all"]));
    answered(&rig.perms("revoke", "anim", &[&ball().to_string()]));
    answered(&rig.perms("revoke", "anim", &["all"]));
    answered(&rig.perms("autoaccept", "anim", &["Jane Doe"]));
    let shown = rig.ctl("handler accept-script show");
    assert!(shown.contains(" and $ev.sender not in $params.anim_except_objects\n"), "{shown}");
    rig.janes_asks(ball(), ANIM);
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.waiting().len(), 1);
    rig.janes_asks(other_ball(), ANIM);
    assert_eq!(rig.calls(), [Call::Grant(other_ball(), script_of(other_ball()), ANIM)]);
    // Scenario "An exception RLV overrides": the controls of an excepted
    // avatar's object, with the animations, whose rule is `all`.
    let mut rig = Rig::new();
    rig.allow("anim", &["all"]);
    rig.allow("controls", &["all"]);
    answered(&rig.perms("revoke", "controls", &["John Roe"]));
    rig.johns_asks(ball(), CONTROLS);
    assert_eq!(rig.calls(), [], "the exception holds without RLV");
    rig.hold(&["acceptpermission"]);
    rig.johns_asks(other_ball(), ANIM | CONTROLS);
    assert_eq!(rig.calls(), [Call::Grant(other_ball(), script_of(other_ball()), ANIM | CONTROLS)]);
}

#[test]
fn a_flood_of_requests_switches_the_handler_off_until_the_command_enables_it() {
    let mut rig = Rig::new();
    rig.allow("anim", &["all"]);
    let objects: Vec<Uuid> = (0..51u8)
        .map(|byte| Uuid::from_bytes([0x50, byte, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]))
        .collect();
    for object in &objects {
        rig.janes_asks(*object, ANIM);
    }
    let granted = rig.calls().into_iter().filter(|call| matches!(call, Call::Grant(..))).count();
    assert_eq!(granted, 50);
    assert_eq!(rig.waiting().len(), 1);
    let told = rig.told();
    assert!(
        told.iter()
            .any(|line| line.starts_with("handler accept-script: disabled by its rate limit of 50 in 1m")),
        "{told:?}"
    );
    assert!(rig.perms_status().contains(&"anim: all (off: accept-script)".to_string()));
    // Enabled again by the command.
    assert_eq!(
        answered(&rig.perms("autoaccept", "anim", &["all"])),
        Some("warning: everyone was auto-accepted for anim already".to_string())
    );
    assert!(rig.ctl("handler list").contains("accept-script\trequest:script\tenabled"));
    assert!(rig.perms_status().contains(&"anim: all".to_string()));
}

#[test]
fn whom_an_entry_stands_for_decides_what_waits() {
    // Single-word name.
    let mut rig = Rig::new();
    rig.allow("tp", &["sitbot"]);
    rig.offer(john(), "sitbot Resident", lure(1));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
    // Object UUID and an inventory offer: an object's offer does not
    // say which object it is.
    let mut rig = Rig::new();
    rig.allow("inventory", &[&ball().to_string()]);
    rig.gives(jane(), "Vendor", true, false, 1);
    rig.janes_name();
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.waiting().len(), 1);
    // Group by UUID, whoever invites; inviter by name, whichever group.
    let mut rig = Rig::listed();
    rig.allow("group", &[&fishers().to_string()]);
    rig.invited(fishers(), invitation(1), "John Roe", 0);
    rig.profile(profile(fishers(), "Fishers", 0, true));
    rig.advance(10);
    assert!(rig.calls().contains(&Call::Answer(fishers(), invitation(1), true)));
    let mut rig = Rig::listed();
    rig.allow("group", &["Jane Doe"]);
    rig.invited_into_fishers(2, 0, true);
    assert_eq!(rig.calls(), [Call::Answer(fishers(), invitation(2), true)]);
    // A group with an avatar's name is no avatar.
    let mut rig = Rig::listed();
    rig.allow("group", &["Jane Doe"]);
    rig.invited(fishers(), invitation(3), "John Roe", 0);
    rig.profile(profile(fishers(), "Jane Doe", 0, true));
    rig.advance(10);
    assert!(!rig.calls().iter().any(|call| matches!(call, Call::Answer(..))));
    assert_eq!(rig.waiting().len(), 1);
}

#[test]
fn a_further_command_of_the_operators() {
    let mut rig = Rig::rslbot(full());
    rig.allow("tp", &["Jane Doe"]);
    rig.ctl("handler accept-tp disable");
    rig.ctl("handler accept-tp action \"\naccept $ev\nim $ev.sender \\\"I am here\\\"\n\"");
    rig.ctl("handler accept-tp enable");
    rig.offer(jane(), "Jane Doe", lure(1));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
    // The message goes once the avatar has arrived.
    rig.commands().arrived("Elsewhere");
    pass(&mut rig.bot, rig.now);
    assert!(rig.calls().contains(&Call::AutoIm(jane(), "I am here".to_string())));
    // `perms status` reads the rule, not the action.
    assert_eq!(rig.perms_status()[0], "tp: Jane Doe");
}

#[test]
fn the_rules_of_the_config_are_there_for_the_head_of_the_script() {
    let mut bot = rslbot(Config {
        perms: rules(&[(Kind::Tp, &["Jane Doe"])], &[], &[]),
        startup: script("handler list\n"),
        ..full()
    });
    assert_eq!(ok(&mut bot, "handler\tlist"), "accept-tp\trequest:tp\tenabled");
    bot.startup_head(Instant::now()).unwrap();
    let mut bot = rslbot(full());
    assert_eq!(ok(&mut bot, "handler\tlist"), "there are no handlers");
    assert_eq!(ok(&mut bot, "global"), "there are no globals");
}

#[test]
fn another_permission_beside_those_rlv_grants() {
    // Scenario "Another permission beside those RLV grants" of "RLV
    // restrictions come before the rules": `attach` an empty list, and
    // the request accepted while `acceptpermission` is in force.
    let mut rig = Rig::new();
    rig.allow("anim", &["all"]);
    rig.janes_asks(ball(), ANIM | ATTACH);
    assert_eq!(
        rig.calls(),
        [Call::Grant(ball(), script_of(ball()), ANIM)],
        "without acceptpermission animations alone"
    );
    assert_eq!(rig.waiting(), [] as [&str; 0]);
    rig.hold(&["acceptpermission"]);
    rig.janes_asks(other_ball(), ANIM | ATTACH);
    assert_eq!(rig.calls(), [Call::Grant(other_ball(), script_of(other_ball()), ANIM | ATTACH)]);
    // The rule for `attach` is what it was set to, RLV or not.
    assert!(rig.perms_status().contains(&"attach: none".to_string()));
    // Scenario "Nothing but what RLV grants" of "Script requests for
    // several permissions": no rule covers the request, which waits whole.
    let mut rig = Rig::new();
    rig.allow("camera", &["all"]);
    rig.hold(&["acceptpermission"]);
    rig.janes_asks(ball(), ANIM | ATTACH);
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.waiting().len(), 1);
    // Scenario "Part of a request granted" of "Accepting a request".
    let mut rig = Rig::new();
    rig.allow("anim", &["all"]);
    rig.janes_asks(ball(), ANIM | 0x400);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM)]);
    assert_eq!(rig.waiting(), [] as [&str; 0]);
}
