//! The auto-accept handler driven with typed events: whom an entry
//! stands for, which requests the rules accept, the `accept` commands
//! the handler gives for them and what it writes to the operator log,
//! and the `perms` commands it answers. No bot is here: the handler is
//! handed events as the bot would hand them, and what it gives out is
//! looked at.

use super::*;
use russel_core::config::testing::rules;
use russel_core::events::testing::nobody;
use russel_core::handler::testing::Sight;
use russel_core::perms::Ask;
use russel_protocol::inventory;
use std::sync::mpsc::Sender as Reply;
use uuid::Uuid;

fn jane() -> Uuid {
    Uuid::from_bytes([0x33; 16])
}

fn john() -> Uuid {
    Uuid::from_bytes([0x34; 16])
}

fn ann() -> Uuid {
    Uuid::from_bytes([7; 16])
}

fn ball() -> Uuid {
    Uuid::from_bytes([0xBA; 16])
}

fn other_ball() -> Uuid {
    Uuid::from_bytes([0xBB; 16])
}

fn builders() -> Uuid {
    Uuid::from_bytes([0xB1; 16])
}

fn realms() -> Uuid {
    Uuid::from_bytes([0xE1; 16])
}

fn entry(text: &str) -> Entry {
    Entry::parse(text).unwrap()
}

fn id(id: Uuid) -> Entry {
    Entry::Id(id)
}

fn avatar(id: Uuid, name: &str) -> perms::Sender {
    perms::Sender::Avatar {
        id,
        name: name.to_string(),
    }
}

/// An avatar that owns an object, with its name where it is known.
fn owner(id: Uuid, name: Option<&str>) -> perms::Owner {
    perms::Owner::Avatar {
        id: Some(id),
        name: name.map(str::to_string),
    }
}

fn janes() -> perms::Owner {
    owner(jane(), Some("Jane Doe"))
}

fn object(id: Uuid, owner: perms::Owner) -> perms::Sender {
    perms::Sender::Object {
        id: Some(id),
        name: "Dance Ball".to_string(),
        owner,
    }
}

/// An object that gives inventory: the offer does not say which.
fn vendor(owner: perms::Owner) -> perms::Sender {
    perms::Sender::Object {
        id: None,
        name: "Vendor".to_string(),
        owner,
    }
}

fn tp() -> Ask {
    Ask::Tp {
        lure: Uuid::nil(),
        text: String::new(),
    }
}

fn tp_request() -> Ask {
    Ask::TpRequest { text: String::new() }
}

fn friend() -> Ask {
    Ask::Friend {
        transaction: Uuid::nil(),
        text: String::new(),
    }
}

fn notecard() -> Ask {
    Ask::Inventory {
        to: jane(),
        from_object: false,
        transaction: Uuid::nil(),
        asset_type: inventory::ASSET_NOTECARD,
        text: "Rules".to_string(),
        item: None,
    }
}

const ANIM: i32 = 0x10;
const ATTACH: i32 = 0x20;
const CONTROLS: i32 = 0x4;

fn script(object: Uuid, mask: i32) -> Ask {
    Ask::Script {
        object,
        item: Uuid::nil(),
        mask,
        experience: None,
    }
}

/// A request to take part in the experience, named so if at all.
fn experience(object: Uuid, name: Option<&str>) -> Ask {
    Ask::Script {
        object,
        item: Uuid::nil(),
        mask: 0x1034,
        experience: Some(perms::Experience {
            id: realms(),
            name: name.map(str::to_string),
        }),
    }
}

/// An invitation into `Builders`, named so if at all.
fn invitation(inviter: &str, inviter_id: Option<Uuid>, group_name: Option<&str>, fee: i32) -> perms::Request {
    let sender = perms::Sender::Inviter {
        name: inviter.to_string(),
        id: inviter_id,
        group: builders(),
    };
    let ask = Ask::Group {
        group: builders(),
        id: Uuid::nil(),
        fee,
        name: group_name.map(str::to_string),
    };
    perms::Request::new(sender, ask)
}

fn asked(sender: perms::Sender, ask: Ask) -> perms::Request {
    perms::Request::new(sender, ask)
}

/// The request as its event carries it once it waits under `number`,
/// RLV granting `granted` of it.
fn carried(number: u64, request: &perms::Request, granted: &[Kind]) -> events::Request {
    let mut carried = events::request(request, granted, &nobody);
    carried.number = number;
    carried
}

fn event_of(request: &perms::Request) -> events::Request {
    carried(1, request, &[])
}

fn hand(handler: &mut Accepter, request: &events::Request) {
    let event = Event::Request(request.clone());
    assert!(handler.wants(event.name()), "{}", event.name());
    handler.fire(&event, &Sight::default(), Instant::now());
}

/// What the handler has the bot do next, until it has nothing more: the
/// commands, with where each is answered.
fn given(handler: &mut Accepter) -> Vec<(Request, Reply<Response>)> {
    let mut jobs = Vec::new();
    while let Some(act) = handler.next(&Sight::default(), Instant::now()) {
        let Act::Command(job) = act else {
            panic!("the handler gives commands only")
        };
        assert_eq!((job.handler.as_str(), job.standing), (NAME, Standing::Held));
        jobs.push((job.request, job.reply));
    }
    jobs
}

/// The `accept` commands the handler gives, as `(kind, who)`.
fn accepts(handler: &mut Accepter) -> Vec<(String, String)> {
    let named = |(request, _)| match request {
        Request::Accept { kind, who, pay: None } => (kind, who.unwrap_or_default()),
        other => panic!("{other:?}"),
    };
    given(handler).into_iter().map(named).collect()
}

/// Whether a handler with these rules accepts the request.
fn accepted(rules: &Rules, request: &perms::Request) -> bool {
    let mut handler = Accepter::new(rules.clone());
    hand(&mut handler, &event_of(request));
    !accepts(&mut handler).is_empty()
}

fn perms(handler: &mut Accepter, command: &str, kind: &str, who: &[&str]) -> Result<String, String> {
    let (kind, who) = (kind.to_string(), who.iter().map(|who| who.to_string()).collect());
    let request = Request::Perms(match command {
        "autoaccept" => PermsRequest::Autoaccept { kind, who },
        _ => PermsRequest::Revoke { kind, who },
    });
    let answer = handler.command(&request, Origin::Operator, &Sight::default(), Instant::now());
    answer.expect("the handler answers `perms autoaccept` and `perms revoke`")
}

fn status(handler: &mut Accepter) -> Vec<String> {
    let request = Request::Perms(PermsRequest::Status);
    let answer = handler.command(&request, Origin::Operator, &Sight::default(), Instant::now());
    let answer = answer.expect("the handler answers `perms status`").unwrap();
    answer.lines().map(str::to_string).collect()
}

// ------------------------------------------- whom an entry stands for

/// Which of the entries stand for the request, by the event's fields.
fn standing_for<'a>(request: &perms::Request, entries: &'a [(&'a str, Entry)]) -> Vec<&'a str> {
    let event = event_of(request);
    entries
        .iter()
        .filter(|(_, entry)| stands_for(entry, &event))
        .map(|(name, _)| *name)
        .collect()
}

/// The entries the rows of the table are tried with, by a name each.
fn entries() -> Vec<(&'static str, Entry)> {
    vec![
        ("jane's uuid", id(jane())),
        ("john's uuid", id(john())),
        ("ann's uuid", id(ann())),
        ("the object's uuid", id(ball())),
        ("the group's uuid", id(builders())),
        ("the experience's uuid", id(realms())),
        ("Jane Doe", entry("Jane Doe")),
        ("jane.doe", entry("jane.doe")),
        ("John Roe", entry("John Roe")),
        ("Ann Poe", entry("Ann Poe")),
        ("Builders", entry("Builders")),
        ("Linden Realms", entry("Linden Realms")),
    ]
}

#[test]
fn an_entry_stands_for_a_request_as_the_table_says() {
    let entries = entries();
    let group = || perms::Owner::Group(builders());
    let rows: Vec<(&str, perms::Request, Vec<&str>)> = vec![
        (
            "teleport offer",
            asked(avatar(jane(), "Jane Doe"), tp()),
            vec!["jane's uuid", "Jane Doe", "jane.doe"],
        ),
        (
            "inventory offer from an avatar",
            asked(avatar(jane(), "Jane Doe"), notecard()),
            vec!["jane's uuid", "Jane Doe", "jane.doe"],
        ),
        (
            "inventory offer from an object owned by an avatar",
            asked(vendor(janes()), notecard()),
            vec!["jane's uuid", "Jane Doe", "jane.doe"],
        ),
        (
            "inventory offer from an object whose owner's name is not known",
            asked(vendor(owner(jane(), None)), notecard()),
            vec!["jane's uuid"],
        ),
        (
            "inventory offer from an object owned by a group",
            asked(vendor(group()), notecard()),
            vec![],
        ),
        (
            "script permission request from an object owned by an avatar",
            asked(object(ball(), janes()), script(ball(), ANIM)),
            vec!["jane's uuid", "the object's uuid", "Jane Doe", "jane.doe"],
        ),
        (
            "script permission request from an object owned by a group",
            asked(object(ball(), group()), script(ball(), ANIM)),
            vec!["the object's uuid"],
        ),
        (
            "script permission request whose owner is not confirmed",
            asked(
                object(ball(), perms::Owner::Unconfirmed("Jane Doe".to_string())),
                script(ball(), ANIM),
            ),
            vec!["the object's uuid"],
        ),
        (
            "invitation to a group",
            invitation("Jane Doe", Some(jane()), Some("Builders"), 0),
            vec!["jane's uuid", "the group's uuid", "Jane Doe", "jane.doe"],
        ),
        (
            "invitation whose inviter the grid did not find",
            invitation("Jane Doe", None, None, 0),
            vec!["the group's uuid", "Jane Doe", "jane.doe"],
        ),
        (
            "request to be teleported to the bot's avatar",
            asked(avatar(ann(), "Ann Poe"), tp_request()),
            vec!["ann's uuid", "Ann Poe"],
        ),
        (
            "friendship offer",
            asked(avatar(ann(), "Ann Poe"), friend()),
            vec!["ann's uuid", "Ann Poe"],
        ),
        (
            "experience request from an object owned by an avatar",
            asked(object(ball(), janes()), experience(ball(), Some("Linden Realms"))),
            vec!["jane's uuid", "the object's uuid", "the experience's uuid", "Jane Doe", "jane.doe"],
        ),
        (
            "experience request from an object owned by a group",
            asked(object(ball(), group()), experience(ball(), None)),
            vec!["the object's uuid", "the experience's uuid"],
        ),
    ];
    for (row, request, expected) in rows {
        assert_eq!(standing_for(&request, &entries), expected, "{row}");
    }
}

#[test]
fn a_name_is_compared_as_entries_are_and_names_no_group_or_experience() {
    let stands = |entry: Entry, request: &perms::Request| stands_for(&entry, &event_of(request));
    // Owner by name, object by UUID whoever owns it, owner by UUID.
    let janes_ball = asked(object(ball(), janes()), script(ball(), ANIM));
    assert!(stands(entry("Jane Doe"), &janes_ball));
    let johns_ball = asked(object(ball(), owner(john(), Some("John Roe"))), script(ball(), ANIM));
    assert!(stands(id(ball()), &johns_ball) && !stands(entry("Jane Doe"), &johns_ball));
    assert!(stands(id(jane()), &asked(object(ball(), janes()), script(ball(), ATTACH))));
    // Single-word name.
    let sitbot = asked(avatar(john(), "sitbot Resident"), tp());
    assert!(stands(entry("sitbot"), &sitbot) && stands(entry("sitbot.resident"), &sitbot));
    assert!(stands(entry("Sitbot Resident"), &asked(avatar(john(), "Sitbot"), tp())));
    // Group with an avatar's name: the request names `Jane Doe` as the
    // owner, and the simulator says a group owns the object.
    let deeded = asked(object(ball(), perms::Owner::Group(builders())), script(ball(), ANIM));
    assert!(!stands(entry("Jane Doe"), &deeded) && !stands(id(builders()), &deeded));
    // Object UUID and an inventory offer; the object's owner and one.
    let vendors = asked(vendor(janes()), notecard());
    assert!(!stands(id(ball()), &vendors));
    assert!(stands(entry("Jane Doe"), &vendors));
    // Group by UUID whoever invites; inviter by name whichever group; a
    // group with an avatar's name is no avatar.
    let johns = invitation("John Roe", Some(john()), Some("Builders"), 0);
    assert!(stands(id(builders()), &johns));
    assert!(stands(entry("Jane Doe"), &invitation("Jane Doe", None, Some("Fishers"), 0)));
    let named_jane = invitation("John Roe", Some(john()), Some("Jane Doe"), 0);
    assert!(!stands(entry("Jane Doe"), &named_jane));
    // Friend by name.
    assert!(stands(entry("Ann Poe"), &asked(avatar(ann(), "Ann Poe"), friend())));
    // Experience by UUID whoever owns the object; an experience with an
    // avatar's name is no avatar.
    let johns_board = asked(
        object(ball(), owner(john(), Some("John Roe"))),
        experience(ball(), Some("Jane Doe")),
    );
    assert!(stands(id(realms()), &johns_board));
    assert!(!stands(entry("Jane Doe"), &johns_board));
    // The experience's UUID stands for no other request.
    assert!(!stands(id(realms()), &janes_ball));
    // An avatar the request does not name matches by its UUID only.
    let nameless = asked(avatar(jane(), ""), tp());
    assert!(stands(id(jane()), &nameless) && !stands(entry("Jane Doe"), &nameless));
}

#[test]
fn the_handler_and_the_accept_command_agree_on_whom_an_entry_stands_for() {
    let group = || perms::Owner::Group(builders());
    let unconfirmed = || perms::Owner::Unconfirmed("Jane Doe".to_string());
    let requests = vec![
        // An avatar, and its object.
        asked(avatar(jane(), "Jane Doe"), tp()),
        asked(avatar(jane(), "Jane Doe"), notecard()),
        asked(avatar(jane(), ""), friend()),
        asked(avatar(john(), "sitbot Resident"), tp_request()),
        asked(object(ball(), janes()), script(ball(), ANIM | CONTROLS)),
        asked(object(ball(), owner(jane(), None)), script(ball(), ANIM)),
        asked(vendor(janes()), notecard()),
        asked(vendor(owner(jane(), None)), notecard()),
        // A group's object, and an unconfirmed owner.
        asked(object(ball(), group()), script(ball(), ANIM)),
        asked(vendor(group()), notecard()),
        asked(object(ball(), unconfirmed()), script(ball(), ANIM)),
        asked(object(ball(), perms::Owner::Unconfirmed(String::new())), script(ball(), ANIM)),
        // An inviter with and without a UUID.
        invitation("Jane Doe", Some(jane()), Some("Builders"), 0),
        invitation("Jane Doe", None, None, 250),
        invitation("John Roe", Some(john()), Some("Jane Doe"), 0),
        // An experience.
        asked(object(ball(), janes()), experience(ball(), Some("Linden Realms"))),
        asked(object(ball(), group()), experience(ball(), None)),
        asked(object(ball(), unconfirmed()), experience(ball(), Some("Jane Doe"))),
    ];
    let mut entries = entries();
    entries.push(("sitbot", entry("sitbot")));
    entries.push(("another object's uuid", id(other_ball())));
    for request in &requests {
        let event = event_of(request);
        for (name, entry) in &entries {
            assert_eq!(
                stands_for(entry, &event),
                request.matched_by(entry),
                "the handler and `accept` differ on the {} and the entry {name} ({entry})",
                request.describe()
            );
        }
    }
}

// ------------------------------------------------- deciding a request

#[test]
fn a_request_is_accepted_when_every_kind_is() {
    let owned = asked(object(ball(), janes()), script(ball(), ANIM | CONTROLS));
    let offer = |from: Uuid, name: &str| asked(avatar(from, name), tp());
    // Nothing by default.
    assert!(!accepted(&Rules::default(), &offer(jane(), "Jane Doe")));
    assert!(!accepted(&Rules::default(), &asked(avatar(ann(), "Ann Poe"), friend())));
    // Listed avatar, and unlisted avatar.
    let listed = rules(&[(Kind::Tp, &["Jane Doe"])], &[], &[]);
    assert!(accepted(&listed, &offer(jane(), "Jane Doe")));
    assert!(!accepted(&listed, &offer(john(), "John Roe")));
    // The rule of one kind says nothing of another.
    assert!(!accepted(&listed, &asked(avatar(jane(), "Jane Doe"), notecard())));
    // Two kinds, one auto-accepted: neither is granted.
    let anim = rules(&[], &[Kind::Anim], &[]);
    assert!(!accepted(&anim, &owned));
    // Two kinds, both auto-accepted.
    let both = rules(&[], &[Kind::Anim, Kind::Controls], &[]);
    assert!(accepted(&both, &owned));
}

#[test]
fn exceptions_win_over_the_rule() {
    let ball_text = ball().to_string();
    let owned = asked(object(ball(), janes()), script(ball(), ANIM));
    let other = asked(object(other_ball(), janes()), script(other_ball(), ANIM));
    // All with an exception: everyone but one object.
    let all = rules(&[], &[Kind::Anim], &[(Kind::Anim, &[&ball_text])]);
    assert!(!accepted(&all, &owned));
    assert!(accepted(&all, &other));
    // Exception for one object of a listed owner.
    let listed = rules(&[(Kind::Anim, &["Jane Doe"])], &[], &[(Kind::Anim, &[&ball_text])]);
    assert!(!accepted(&listed, &owned));
    assert!(accepted(&listed, &other));
    // An avatar excepted from everyone.
    let all = rules(&[], &[Kind::Tp], &[(Kind::Tp, &["Jane Doe"])]);
    assert!(!accepted(&all, &asked(avatar(jane(), "Jane Doe"), tp())));
    assert!(accepted(&all, &asked(avatar(john(), "John Roe"), tp())));
}

#[test]
fn the_rules_of_the_newer_kinds_decide_as_those_of_every_kind() {
    let realms_text = realms().to_string();
    let owned = asked(object(ball(), janes()), experience(ball(), Some("Linden Realms")));
    let groups = asked(object(ball(), perms::Owner::Group(builders())), experience(ball(), None));
    let listed = rules(&[(Kind::Experience, &[&realms_text])], &[], &[]);
    assert!(accepted(&listed, &owned) && accepted(&listed, &groups));
    let excepted = rules(&[], &[Kind::Experience], &[(Kind::Experience, &[&realms_text])]);
    assert!(!accepted(&excepted, &owned));
    // A friendship offer by a rule a `perms` command made.
    let mut handler = Accepter::new(Rules::default());
    assert_eq!(
        perms(&mut handler, "autoaccept", "friend", &["Ann Poe"]),
        Ok("friend: Ann Poe is auto-accepted".to_string())
    );
    hand(&mut handler, &carried(4, &asked(avatar(ann(), "Ann Poe"), friend()), &[]));
    hand(&mut handler, &carried(5, &asked(avatar(john(), "John Roe"), friend()), &[]));
    assert_eq!(accepts(&mut handler), [("friend".to_string(), "#4".to_string())]);
    // A request to be teleported here.
    let asking = rules(&[(Kind::TpRequest, &["Ann Poe"])], &[], &[]);
    assert!(accepted(&asking, &asked(avatar(ann(), "Ann Poe"), tp_request())));
    assert!(!accepted(&asking, &asked(avatar(ann(), "Ann Poe"), tp())));
}

#[test]
fn an_invitation_with_a_fee_is_never_accepted_by_the_rules() {
    let all = rules(&[], &[Kind::Group], &[]);
    // Paid group under all: nothing is given, and nothing is said.
    let mut handler = Accepter::new(all.clone());
    hand(
        &mut handler,
        &event_of(&invitation("Jane Doe", Some(jane()), Some("Builders"), 250)),
    );
    assert_eq!(accepts(&mut handler), []);
    assert_eq!(handler.take_log(), [] as [String; 0]);
    // Without a fee the same invitation is accepted, by its group.
    hand(
        &mut handler,
        &carried(9, &invitation("Jane Doe", Some(jane()), Some("Builders"), 0), &[]),
    );
    assert_eq!(accepts(&mut handler), [("group".to_string(), builders().to_string())]);
    // Free group of a listed inviter, also one the grid did not find.
    let listed = rules(&[(Kind::Group, &["Jane Doe"])], &[], &[]);
    assert!(accepted(&listed, &invitation("Jane Doe", None, None, 0)));
    assert!(!accepted(&listed, &invitation("John Roe", Some(john()), Some("Builders"), 0)));
}

#[test]
fn what_rlv_grants_is_not_asked_of_the_rules() {
    let anim = rules(&[], &[Kind::Anim], &[]);
    let both = asked(object(ball(), janes()), script(ball(), ANIM | CONTROLS));
    // Without RLV the controls stand in the way.
    let mut handler = Accepter::new(anim.clone());
    hand(&mut handler, &carried(2, &both, &[]));
    assert_eq!(accepts(&mut handler), []);
    // Under `acceptpermission` they are granted anyway: the animations
    // decide, and the request is accepted whole.
    hand(&mut handler, &carried(3, &both, &[Kind::Controls]));
    assert_eq!(accepts(&mut handler), [("anim".to_string(), "#3".to_string())]);
    // What is left is still asked: nothing is auto-accepted for it.
    let mut handler = Accepter::new(Rules::default());
    hand(&mut handler, &carried(4, &both, &[Kind::Controls]));
    assert_eq!(accepts(&mut handler), []);
    // One kind is left: the bot's own line says that it waits.
    assert_eq!(handler.take_log(), [] as [String; 0]);
}

// --------------------------------------- the commands and the log lines

#[test]
fn the_handler_wants_the_request_events_and_no_other() {
    let handler = Accepter::new(Rules::default());
    for name in [
        "request:tp",
        "request:tprequest",
        "request:friend",
        "request:inventory",
        "request:group",
        "request:script",
        "request:experience",
    ] {
        assert!(handler.wants(name), "{name}");
    }
    for name in ["request", "im:avatar", "state", "moved:tp", "placed", "requests:tp"] {
        assert!(!handler.wants(name), "{name}");
    }
    assert_eq!((handler.name(), handler.deadline()), ("autoaccept", None));
}

#[test]
fn an_accepted_request_is_named_by_its_number_in_an_accept_command() {
    let everything = rules(&[], &Kind::ALL, &[]);
    let mut handler = Accepter::new(everything);
    // Two requests handed in one pass, and three more.
    hand(&mut handler, &carried(3, &asked(avatar(jane(), "Jane Doe"), tp()), &[]));
    hand(
        &mut handler,
        &carried(4, &asked(object(ball(), janes()), script(ball(), ANIM | CONTROLS)), &[]),
    );
    // One command at a time, in the order of the requests.
    let first = handler.next(&Sight::default(), Instant::now());
    let Some(Act::Command(job)) = first else { panic!("no command") };
    assert_eq!((job.handler.as_str(), job.standing), ("autoaccept", Standing::Held));
    assert_eq!(
        job.request,
        Request::Accept {
            kind: "tp".to_string(),
            who: Some("#3".to_string()),
            pay: None
        }
    );
    // A request of several kinds is named by the first of them.
    assert_eq!(accepts(&mut handler), [("anim".to_string(), "#4".to_string())]);
    assert!(handler.next(&Sight::default(), Instant::now()).is_none());
    hand(&mut handler, &carried(5, &asked(avatar(jane(), "Jane Doe"), notecard()), &[]));
    hand(
        &mut handler,
        &carried(6, &asked(object(ball(), janes()), experience(ball(), None)), &[]),
    );
    hand(&mut handler, &carried(7, &asked(avatar(ann(), "Ann Poe"), tp_request()), &[]));
    // An invitation by its group: `accept group` takes no number.
    hand(&mut handler, &carried(8, &invitation("Jane Doe", None, None, 0), &[]));
    let commands = accepts(&mut handler);
    let expected = [
        ("inventory", "#5".to_string()),
        ("experience", "#6".to_string()),
        ("tprequest", "#7".to_string()),
        ("group", builders().to_string()),
    ];
    assert_eq!(commands.len(), expected.len());
    for ((kind, who), (wanted_kind, wanted_who)) in commands.iter().zip(&expected) {
        assert_eq!((kind.as_str(), who), (*wanted_kind, wanted_who));
    }
}

#[test]
fn the_log_says_what_became_of_a_request_the_rules_accept() {
    let mut handler = Accepter::new(rules(&[], &[Kind::Tp, Kind::Inventory, Kind::Anim], &[]));
    let offer = format!("teleport offer from Jane Doe <{}>", jane());
    let gift = format!("inventory offer from Jane Doe <{}> (notecard Rules)", jane());
    hand(&mut handler, &carried(1, &asked(avatar(jane(), "Jane Doe"), tp()), &[]));
    hand(&mut handler, &carried(2, &asked(avatar(jane(), "Jane Doe"), notecard()), &[]));
    let mut jobs = given(&mut handler);
    assert_eq!(jobs.len(), 2);
    // Nothing is said before an answer has come.
    assert_eq!(handler.take_log(), [] as [String; 0]);
    // The second is accepted: its line comes when the handler is asked
    // next, and the first, which is not answered yet, has none.
    let (_, gift_reply) = jobs.remove(1);
    gift_reply.send(Response::Ok(Some("accepted notecard Rules".to_string()))).unwrap();
    assert!(handler.next(&Sight::default(), Instant::now()).is_none());
    assert_eq!(handler.take_log(), [format!("autoaccept: {gift}: accepted")]);
    // The first is refused: why, in the words of the answer.
    let (_, offer_reply) = jobs.remove(0);
    offer_reply.send(Response::Error("unsit (Chair)".to_string())).unwrap();
    assert!(handler.next(&Sight::default(), Instant::now()).is_none());
    assert_eq!(
        handler.take_log(),
        [format!("autoaccept: {offer}: cannot be accepted now: unsit (Chair)")]
    );
    // Each is said once.
    assert!(handler.next(&Sight::default(), Instant::now()).is_none());
    assert_eq!(handler.take_log(), [] as [String; 0]);
    // A command whose answer is lost is not waited for.
    hand(&mut handler, &carried(3, &asked(avatar(jane(), "Jane Doe"), tp()), &[]));
    drop(given(&mut handler));
    assert!(handler.next(&Sight::default(), Instant::now()).is_none());
    let lines = handler.take_log();
    assert!(lines.len() == 1 && lines[0].contains("cannot be accepted now"), "{lines:?}");
}

#[test]
fn a_request_of_several_kinds_that_waits_is_said_to_with_the_kind_that_is_missing() {
    let mut handler = Accepter::new(rules(&[], &[Kind::Anim], &[]));
    let both = asked(object(ball(), janes()), script(ball(), ANIM | CONTROLS));
    hand(&mut handler, &carried(1, &both, &[]));
    assert_eq!(accepts(&mut handler), []);
    assert_eq!(
        handler.take_log(),
        [format!(
            "autoaccept: permission request (anim, controls) from Dance Ball <{}> of Jane Doe <{}>: \
             controls is not auto-accepted for it",
            ball(),
            jane()
        )]
    );
    // A request of one kind that waits has the bot's line alone.
    hand(
        &mut handler,
        &carried(2, &asked(object(ball(), janes()), script(ball(), CONTROLS)), &[]),
    );
    hand(&mut handler, &carried(3, &asked(avatar(jane(), "Jane Doe"), tp()), &[]));
    assert_eq!(accepts(&mut handler), []);
    assert_eq!(handler.take_log(), [] as [String; 0]);
}

// ----------------------------------------------------- perms commands

#[test]
fn perms_commands_change_the_rules_and_warn_when_nothing_changes() {
    let mut handler = Accepter::new(Rules::default());
    let object = "01234567-9abc-defe-dcba-987654321000";
    // Adding an object and an avatar: one line for each.
    assert_eq!(
        perms(&mut handler, "autoaccept", "inventory", &[object, "Avatar1"]),
        Ok(format!("inventory: {object} is auto-accepted\ninventory: Avatar1 is auto-accepted"))
    );
    assert_eq!(status(&mut handler)[1], format!("inventory: {object}, Avatar1"));
    // Already in the list: a warning, and still a success.
    assert_eq!(
        perms(&mut handler, "autoaccept", "inventory", &["Avatar1"]),
        Ok("warning: Avatar1 was auto-accepted for inventory already".to_string())
    );
    assert_eq!(status(&mut handler)[1], format!("inventory: {object}, Avatar1"));

    // Revoking one of a list, then what was not auto-accepted, then
    // everything.
    assert_eq!(
        perms(&mut handler, "revoke", "inventory", &[object]),
        Ok(format!("inventory: {object} is not auto-accepted any more"))
    );
    assert_eq!(
        perms(&mut handler, "revoke", "inventory", &[object]),
        Ok(format!("warning: {object} was not auto-accepted for inventory already"))
    );
    assert_eq!(
        perms(&mut handler, "revoke", "inventory", &["all"]),
        Ok("inventory: nothing is auto-accepted any more".to_string())
    );
    assert_eq!(status(&mut handler)[1], "inventory: none");
    assert!(!accepted(&handler.rules, &asked(avatar(jane(), "Avatar1 Resident"), notecard())));

    // Everyone, then revoking under all, which makes an exception, and
    // auto-accepting the exception again.
    assert_eq!(
        perms(&mut handler, "autoaccept", "anim", &["all"]),
        Ok("anim: everyone is auto-accepted".to_string())
    );
    assert_eq!(
        perms(&mut handler, "revoke", "anim", &[object]),
        Ok(format!("anim: {object} is not auto-accepted any more (an exception to `all`)"))
    );
    assert_eq!(status(&mut handler)[2], format!("anim: all except {object}"));
    let excepted = Uuid::parse_str(object).unwrap();
    assert!(!accepted(&handler.rules, &asked(object_of(excepted), script(excepted, ANIM))));
    assert!(accepted(&handler.rules, &asked(object_of(ball()), script(ball(), ANIM))));
    assert_eq!(
        perms(&mut handler, "autoaccept", "anim", &[object]),
        Ok(format!("anim: {object} is auto-accepted"))
    );
    assert_eq!(status(&mut handler)[2], "anim: all");
    assert_eq!(
        perms(&mut handler, "revoke", "anim", &["all"]),
        Ok("anim: nothing is auto-accepted any more".to_string())
    );
    // It writes no line of its own for them: the bot writes those of
    // the operator's commands.
    assert_eq!(handler.take_log(), [] as [String; 0]);
}

fn object_of(id: Uuid) -> perms::Sender {
    object(id, janes())
}

#[test]
fn malformed_perms_commands_change_nothing() {
    let mut handler = Accepter::new(Rules::default());
    // Unknown kind.
    let unknown = perms(&mut handler, "autoaccept", "money", &["all"]).unwrap_err();
    assert!(
        unknown.contains("`money` is no kind of request") && unknown.contains("`tp`, `inventory`"),
        "{unknown}"
    );
    // All among others.
    let among = perms(&mut handler, "autoaccept", "anim", &["all", "Avatar1"]).unwrap_err();
    assert!(among.contains("`all` stands alone"), "{among}");
    let among = perms(&mut handler, "revoke", "anim", &["Avatar1", "All"]).unwrap_err();
    assert!(among.contains("`all` stands alone"), "{among}");
    // One bad name: the good one before it is not added either.
    let bad = perms(&mut handler, "autoaccept", "anim", &["Avatar1", "Jane van Doe"]).unwrap_err();
    assert!(bad.contains("neither a UUID nor"), "{bad}");
    assert!(perms(&mut handler, "autoaccept", "anim", &[]).unwrap_err().contains("say whom"));
    assert_eq!(
        status(&mut handler),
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
}

#[test]
fn the_handler_starts_with_the_configs_rules_and_answers_perms_alone() {
    let config = Config {
        perms: rules(
            &[(Kind::Tp, &["Jane Doe"])],
            &[Kind::Anim],
            &[(Kind::Anim, &["01234567-9abc-defe-dcba-987654321000"])],
        ),
        ..russel_core::config::testing::full()
    };
    let mut handler = Accepter::from_config(&config);
    assert_eq!(
        status(&mut handler),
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
    assert!(accepted(&handler.rules, &asked(avatar(jane(), "Jane Doe"), tp())));
    // The requests that wait are the bot's to list, and every other
    // command is somebody else's.
    let now = Instant::now();
    let waiting = Request::Perms(PermsRequest::Waiting);
    assert_eq!(handler.command(&waiting, Origin::Operator, &Sight::default(), now), None);
    for line in ["handler\tlist", "home", "accept\ttp", "status"] {
        let request = Request::decode(line.as_bytes()).unwrap();
        assert_eq!(handler.command(&request, Origin::Operator, &Sight::default(), now), None, "{line}");
    }
    // A module's own command is answered as the operator's.
    let status = Request::Perms(PermsRequest::Status);
    assert!(handler.command(&status, Origin::Page, &Sight::default(), now).is_some());
}
