//! The measure of the auto-accept rules as they were before they became
//! handlers: `stands_for` and `covers`, the rules as code, and a table of
//! requests and rules with what those rules decided. The handlers the
//! `perms` commands make are held against it: they accept nothing it
//! refuses, and where they leave waiting what it accepted, the case is
//! one a requirement names.

use super::*;
use russel_core::config::testing::rules;
use russel_core::events::{Asked, Owner, Sender};
use russel_core::perms::{Ask, Entry, Kind, Rule, Rules};
use russel_protocol::inventory;
use russel_protocol::names::full_name;

// ------------------------------------------------------- the measure

/// Whether `entry` stands for the request of this event: a UUID for the
/// avatar that sent it, for the object that sent it and the avatar that
/// owns that object, for the group of an invitation and for the
/// experience of an experience request; a name for the avatar that sent
/// it, for the avatar that owns the object that sent it, and for the
/// inviter as an invitation names them. A group that owns an object, a
/// group's name, an experience's name and an owner the request only
/// claims stand for nothing.
pub(super) fn stands_for(entry: &Entry, request: &events::Request) -> bool {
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
pub(super) fn covers(rules: &Rules, kind: Kind, request: &events::Request) -> bool {
    let wanted = match rules.rule(kind) {
        Rule::All => true,
        Rule::List(entries) => entries.iter().any(|entry| stands_for(entry, request)),
    };
    wanted && !rules.exceptions(kind).iter().any(|entry| stands_for(entry, request))
}

/// Whether the rules as they were accepted the request of this event:
/// never an invitation that costs L$, and otherwise when `covers` holds
/// for every kind it asks for but those RLV has the bot grant.
pub(super) fn accepted_by_rules(rules: &Rules, request: &events::Request) -> bool {
    if matches!(request.asked, Asked::Group { fee, .. } if fee != 0) {
        return false;
    }
    let granted: &[Kind] = match &request.asked {
        Asked::Script { granted } => granted,
        _ => &[],
    };
    let asked = request.kinds.iter().filter(|kind| !granted.contains(kind));
    asked.into_iter().all(|kind| covers(rules, *kind, request)) && request.command_words().is_some()
}

// ---------------------------------------------------------- fixtures

pub(super) fn jane() -> Uuid {
    Uuid::from_bytes([0x33; 16])
}

pub(super) fn john() -> Uuid {
    Uuid::from_bytes([0x34; 16])
}

pub(super) fn ann() -> Uuid {
    Uuid::from_bytes([7; 16])
}

pub(super) fn ball() -> Uuid {
    Uuid::from_bytes([0xBA; 16])
}

pub(super) fn other_ball() -> Uuid {
    Uuid::from_bytes([0xBB; 16])
}

pub(super) fn builders() -> Uuid {
    Uuid::from_bytes([0xB1; 16])
}

pub(super) fn realms() -> Uuid {
    Uuid::from_bytes([0xE1; 16])
}

pub(super) fn entry(text: &str) -> Entry {
    Entry::parse(text).unwrap()
}

pub(super) fn id(id: Uuid) -> Entry {
    Entry::Id(id)
}

pub(super) fn avatar(id: Uuid, name: &str) -> perms::Sender {
    perms::Sender::Avatar {
        id,
        name: name.to_string(),
    }
}

/// An avatar that owns an object, with its name where it is known.
pub(super) fn owner(id: Uuid, name: Option<&str>) -> perms::Owner {
    perms::Owner::Avatar {
        id: Some(id),
        name: name.map(str::to_string),
    }
}

pub(super) fn janes() -> perms::Owner {
    owner(jane(), Some("Jane Doe"))
}

pub(super) fn johns() -> perms::Owner {
    owner(john(), Some("John Roe"))
}

pub(super) fn group_owned() -> perms::Owner {
    perms::Owner::Group(builders())
}

pub(super) fn object(id: Uuid, owner: perms::Owner) -> perms::Sender {
    perms::Sender::Object {
        id: Some(id),
        name: "Dance Ball".to_string(),
        owner,
    }
}

/// An object that gives inventory: the offer does not say which.
pub(super) fn vendor(owner: perms::Owner) -> perms::Sender {
    perms::Sender::Object {
        id: None,
        name: "Vendor".to_string(),
        owner,
    }
}

pub(super) fn tp() -> Ask {
    Ask::Tp {
        lure: Uuid::nil(),
        text: String::new(),
    }
}

pub(super) fn tp_request() -> Ask {
    Ask::TpRequest { text: String::new() }
}

pub(super) fn friend() -> Ask {
    Ask::Friend {
        transaction: Uuid::nil(),
        text: String::new(),
    }
}

pub(super) fn notecard() -> Ask {
    Ask::Inventory {
        to: jane(),
        from_object: false,
        transaction: Uuid::nil(),
        asset_type: inventory::ASSET_NOTECARD,
        text: "Rules".to_string(),
        item: None,
    }
}

pub(super) const ANIM: i32 = 0x10;
pub(super) const ATTACH: i32 = 0x20;
pub(super) const CONTROLS: i32 = 0x4;

pub(super) fn script(object: Uuid, mask: i32) -> Ask {
    Ask::Script {
        object,
        item: Uuid::nil(),
        mask,
        experience: None,
    }
}

/// A request to take part in the experience, named so if at all.
pub(super) fn experience(object: Uuid, name: Option<&str>) -> Ask {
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
pub(super) fn invitation(inviter: &str, inviter_id: Option<Uuid>, group_name: Option<&str>, fee: i32) -> perms::Request {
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

pub(super) fn asked(sender: perms::Sender, ask: Ask) -> perms::Request {
    perms::Request::new(sender, ask)
}

/// The request as its event carries it once it waits under `number`,
/// RLV granting `granted` of it.
pub(super) fn carried(number: u64, request: &perms::Request, granted: &[Kind]) -> events::Request {
    let mut carried = events::request(request, granted, &nobody);
    carried.number = number;
    carried
}

pub(super) fn event_of(request: &perms::Request) -> events::Request {
    carried(1, request, &[])
}

// --------------------------------------------------------- the table

/// A request, the rules it meets and what they decided.
pub(super) struct Case {
    pub(super) name: &'static str,
    pub(super) rules: Rules,
    pub(super) request: perms::Request,
    /// The kinds of it RLV has the bot grant.
    pub(super) granted: Vec<Kind>,
    /// Whether the rules as they were accepted it.
    pub(super) accepted: bool,
    /// Where the handlers of the rules leave waiting what the rules
    /// accepted: the requirement that names the case.
    pub(super) less: Option<&'static str>,
    /// Where `accept-script` grants a script part of a request the rules
    /// refused whole: the requirement that names the case.
    pub(super) part: Option<&'static str>,
}

const LESS: &str = "Where a rule's handlers accept less";
const WHOM: &str = "Whom an entry stands for";

fn case(name: &'static str, rules: Rules, request: perms::Request, accepted: bool) -> Case {
    Case {
        name,
        rules,
        request,
        granted: Vec::new(),
        accepted,
        less: None,
        part: None,
    }
}

fn less(mut case: Case, requirement: &'static str) -> Case {
    case.less = Some(requirement);
    case
}

/// The requirement that lets `accept-script` grant part of a request.
const PART: &str = "Script requests for several permissions";

fn part(mut case: Case) -> Case {
    case.part = Some(PART);
    case
}

fn granting(mut case: Case, granted: &[Kind]) -> Case {
    case.granted = granted.to_vec();
    case
}

/// The requests and rules the handler of the rules was tried with, and
/// the cases of the requirements that say where the handlers accept less.
pub(super) fn table() -> Vec<Case> {
    let ball_text = ball().to_string();
    let realms_text = realms().to_string();
    let jane_tp = || asked(avatar(jane(), "Jane Doe"), tp());
    let john_tp = || asked(avatar(john(), "John Roe"), tp());
    let janes_both = || asked(object(ball(), janes()), script(ball(), ANIM | CONTROLS));
    let janes_anim = || asked(object(ball(), janes()), script(ball(), ANIM));
    let none = Rules::default;
    vec![
        // Deciding a request.
        case("nothing by default", none(), jane_tp(), false),
        case("no friendship by default", none(), asked(avatar(ann(), "Ann Poe"), friend()), false),
        case("listed avatar", rules(&[(Kind::Tp, &["Jane Doe"])], &[], &[]), jane_tp(), true),
        case("unlisted avatar", rules(&[(Kind::Tp, &["Jane Doe"])], &[], &[]), john_tp(), false),
        case(
            "the rule of one kind says nothing of another",
            rules(&[(Kind::Tp, &["Jane Doe"])], &[], &[]),
            asked(avatar(jane(), "Jane Doe"), notecard()),
            false,
        ),
        part(case(
            "two kinds, one auto-accepted",
            rules(&[], &[Kind::Anim], &[]),
            janes_both(),
            false,
        )),
        case(
            "two kinds, both auto-accepted",
            rules(&[], &[Kind::Anim, Kind::Controls], &[]),
            janes_both(),
            true,
        ),
        case(
            "all with an exception",
            rules(&[], &[Kind::Anim], &[(Kind::Anim, &[&ball_text])]),
            janes_anim(),
            false,
        ),
        case(
            "all with an exception, another object",
            rules(&[], &[Kind::Anim], &[(Kind::Anim, &[&ball_text])]),
            asked(object(other_ball(), janes()), script(other_ball(), ANIM)),
            true,
        ),
        case(
            "exception for one object of a listed owner",
            rules(&[(Kind::Anim, &["Jane Doe"])], &[], &[(Kind::Anim, &[&ball_text])]),
            janes_anim(),
            false,
        ),
        case(
            "exception for one object of a listed owner, another object",
            rules(&[(Kind::Anim, &["Jane Doe"])], &[], &[(Kind::Anim, &[&ball_text])]),
            asked(object(other_ball(), janes()), script(other_ball(), ANIM)),
            true,
        ),
        case(
            "an avatar excepted from everyone",
            rules(&[], &[Kind::Tp], &[(Kind::Tp, &["Jane Doe"])]),
            jane_tp(),
            false,
        ),
        case(
            "an avatar excepted from everyone, another avatar",
            rules(&[], &[Kind::Tp], &[(Kind::Tp, &["Jane Doe"])]),
            john_tp(),
            true,
        ),
        // The newer kinds.
        case(
            "experience by UUID",
            rules(&[(Kind::Experience, &[&realms_text])], &[], &[]),
            asked(object(ball(), janes()), experience(ball(), Some("Linden Realms"))),
            true,
        ),
        case(
            "experience by UUID of a group's object",
            rules(&[(Kind::Experience, &[&realms_text])], &[], &[]),
            asked(object(ball(), group_owned()), experience(ball(), None)),
            true,
        ),
        case(
            "experience excepted from everyone",
            rules(&[], &[Kind::Experience], &[(Kind::Experience, &[&realms_text])]),
            asked(object(ball(), janes()), experience(ball(), Some("Linden Realms"))),
            false,
        ),
        case(
            "friend by name",
            rules(&[(Kind::Friend, &["Ann Poe"])], &[], &[]),
            asked(avatar(ann(), "Ann Poe"), friend()),
            true,
        ),
        case(
            "friend not listed",
            rules(&[(Kind::Friend, &["Ann Poe"])], &[], &[]),
            asked(avatar(john(), "John Roe"), friend()),
            false,
        ),
        case(
            "a request to be teleported here",
            rules(&[(Kind::TpRequest, &["Ann Poe"])], &[], &[]),
            asked(avatar(ann(), "Ann Poe"), tp_request()),
            true,
        ),
        case(
            "a teleport offer under the rule of tprequest",
            rules(&[(Kind::TpRequest, &["Ann Poe"])], &[], &[]),
            asked(avatar(ann(), "Ann Poe"), tp()),
            false,
        ),
        case(
            "inventory from everyone",
            rules(&[], &[Kind::Inventory], &[]),
            asked(vendor(janes()), notecard()),
            true,
        ),
        case(
            "inventory of an object owned by a listed avatar",
            rules(&[(Kind::Inventory, &["Jane Doe"])], &[], &[]),
            asked(vendor(janes()), notecard()),
            true,
        ),
        case(
            "inventory of a listed object",
            rules(&[(Kind::Inventory, &[&ball_text])], &[], &[]),
            asked(vendor(janes()), notecard()),
            false,
        ),
        // Invitations.
        case(
            "an invitation with a fee under all",
            rules(&[], &[Kind::Group], &[]),
            invitation("Jane Doe", Some(jane()), Some("Builders"), 250),
            false,
        ),
        case(
            "a free invitation under all",
            rules(&[], &[Kind::Group], &[]),
            invitation("Jane Doe", Some(jane()), Some("Builders"), 0),
            true,
        ),
        case(
            "a free invitation of a listed inviter",
            rules(&[(Kind::Group, &["Jane Doe"])], &[], &[]),
            invitation("Jane Doe", Some(jane()), Some("Builders"), 0),
            true,
        ),
        less(
            case(
                "an inviter the grid does not know",
                rules(&[(Kind::Group, &["Jane Doe"])], &[], &[]),
                invitation("Jane Doe", None, None, 0),
                true,
            ),
            WHOM,
        ),
        case(
            "an inviter not listed",
            rules(&[(Kind::Group, &["Jane Doe"])], &[], &[]),
            invitation("John Roe", Some(john()), Some("Builders"), 0),
            false,
        ),
        case(
            "a group by UUID, whoever invites",
            rules(&[(Kind::Group, &[&builders().to_string()])], &[], &[]),
            invitation("John Roe", Some(john()), Some("Builders"), 0),
            true,
        ),
        // What RLV grants.
        part(case(
            "controls stand in the way without RLV",
            rules(&[], &[Kind::Anim], &[]),
            janes_both(),
            false,
        )),
        granting(
            case(
                "the animations decide under acceptpermission",
                rules(&[], &[Kind::Anim], &[]),
                janes_both(),
                true,
            ),
            &[Kind::Controls],
        ),
        granting(case("what is left is still asked", none(), janes_both(), false), &[Kind::Controls]),
        granting(
            case(
                "another permission beside those RLV grants",
                rules(&[], &[Kind::Anim], &[]),
                asked(object(ball(), janes()), script(ball(), ANIM | ATTACH)),
                true,
            ),
            &[Kind::Attach],
        ),
        part(case(
            "another permission beside those RLV grants, without RLV",
            rules(&[], &[Kind::Anim], &[]),
            asked(object(ball(), janes()), script(ball(), ANIM | ATTACH)),
            false,
        )),
        granting(
            case(
                "an exception RLV overrides",
                rules(&[], &[Kind::Anim, Kind::Controls], &[(Kind::Controls, &["John Roe"])]),
                asked(object(ball(), johns()), script(ball(), ANIM | CONTROLS)),
                true,
            ),
            &[Kind::Controls],
        ),
        granting(
            case(
                "another permission from everyone beside those RLV grants",
                rules(&[], &[Kind::Anim, Kind::Attach], &[]),
                asked(object(ball(), janes()), script(ball(), ANIM | ATTACH)),
                true,
            ),
            &[Kind::Attach],
        ),
        // Script requests for several permissions.
        case(
            "both from everyone",
            rules(&[], &[Kind::Anim, Kind::Controls], &[]),
            janes_both(),
            true,
        ),
        case("one permission from everyone", rules(&[], &[Kind::Anim], &[]), janes_anim(), true),
        case(
            "one of them from a list",
            rules(&[(Kind::Controls, &["Jane Doe"])], &[Kind::Anim], &[]),
            janes_both(),
            true,
        ),
        part(case(
            "one of them from a list, another owner",
            rules(&[(Kind::Controls, &["Jane Doe"])], &[Kind::Anim], &[]),
            asked(object(ball(), johns()), script(ball(), ANIM | CONTROLS)),
            false,
        )),
        case(
            "one of them from a list, that one alone",
            rules(&[(Kind::Controls, &["Jane Doe"])], &[Kind::Anim], &[]),
            asked(object(ball(), janes()), script(ball(), CONTROLS)),
            true,
        ),
        case(
            "both from lists",
            rules(&[(Kind::Anim, &["Jane Doe"]), (Kind::Controls, &["Jane Doe"])], &[], &[]),
            janes_both(),
            true,
        ),
        part(case(
            "on one list and not on the other",
            rules(&[(Kind::Anim, &["Jane Doe"]), (Kind::Controls, &["John Roe"])], &[], &[]),
            janes_both(),
            false,
        )),
        case(
            "on one list and not on the other, that one alone",
            rules(&[(Kind::Anim, &["Jane Doe"]), (Kind::Controls, &["John Roe"])], &[], &[]),
            janes_anim(),
            true,
        ),
        // Exceptions of a rule.
        case(
            "an exception under a script permission from everyone",
            rules(&[], &[Kind::Anim], &[(Kind::Anim, &["John Roe"])]),
            asked(object(ball(), johns()), script(ball(), ANIM)),
            false,
        ),
        case(
            "an exception that is an avatar, an object of the inventory rule",
            rules(&[], &[Kind::Inventory], &[(Kind::Inventory, &["John Roe"])]),
            asked(vendor(johns()), notecard()),
            false,
        ),
        case(
            "an exception that is an avatar, a group's object of the inventory rule",
            rules(&[], &[Kind::Inventory], &[(Kind::Inventory, &["John Roe"])]),
            asked(vendor(group_owned()), notecard()),
            true,
        ),
        // Where a rule's handlers accept less.
        case(
            "a group's object and no exception",
            rules(&[], &[Kind::Anim], &[]),
            asked(object(ball(), group_owned()), script(ball(), ANIM)),
            true,
        ),
        case(
            "a group's object once an avatar is excepted",
            rules(&[], &[Kind::Anim], &[(Kind::Anim, &["John Roe"])]),
            asked(object(ball(), group_owned()), script(ball(), ANIM)),
            true,
        ),
        case(
            "excepted for another permission",
            rules(&[], &[Kind::Anim, Kind::Controls], &[(Kind::Controls, &["John Roe"])]),
            asked(object(ball(), johns()), script(ball(), ANIM)),
            true,
        ),
        case(
            "excepted for another permission, that one",
            rules(&[], &[Kind::Anim, Kind::Controls], &[(Kind::Controls, &["John Roe"])]),
            asked(object(ball(), johns()), script(ball(), CONTROLS)),
            false,
        ),
        // Accepted by the handlers since `is null`: an exception that is
        // an avatar matches no request with no avatar behind it.
        case(
            "an owner that is not confirmed",
            rules(&[], &[Kind::Anim], &[(Kind::Anim, &["John Roe"])]),
            asked(
                object(ball(), perms::Owner::Unconfirmed("Jane Doe".to_string())),
                script(ball(), ANIM),
            ),
            true,
        ),
        case(
            "an owner that is not confirmed, and no exception",
            rules(&[], &[Kind::Anim], &[]),
            asked(
                object(ball(), perms::Owner::Unconfirmed("Jane Doe".to_string())),
                script(ball(), ANIM),
            ),
            true,
        ),
        less(
            case(
                "an inviter the bot has not learned",
                rules(&[], &[Kind::Group], &[(Kind::Group, &["John Roe"])]),
                invitation("Jane Doe", None, Some("Builders"), 0),
                true,
            ),
            LESS,
        ),
        case(
            "never more than the rule",
            rules(&[(Kind::Anim, &["Jane Doe"])], &[], &[]),
            asked(
                object(ball(), perms::Owner::Unconfirmed("Jane Doe".to_string())),
                script(ball(), ANIM),
            ),
            false,
        ),
    ]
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
            asked(vendor(group_owned()), notecard()),
            vec![],
        ),
        (
            "script permission request from an object owned by an avatar",
            asked(object(ball(), janes()), script(ball(), ANIM)),
            vec!["jane's uuid", "the object's uuid", "Jane Doe", "jane.doe"],
        ),
        (
            "script permission request from an object owned by a group",
            asked(object(ball(), group_owned()), script(ball(), ANIM)),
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
            asked(object(ball(), group_owned()), experience(ball(), None)),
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
    let johns_ball = asked(object(ball(), johns()), script(ball(), ANIM));
    assert!(stands(id(ball()), &johns_ball) && !stands(entry("Jane Doe"), &johns_ball));
    assert!(stands(id(jane()), &asked(object(ball(), janes()), script(ball(), ATTACH))));
    // Single-word name.
    let sitbot = asked(avatar(john(), "sitbot Resident"), tp());
    assert!(stands(entry("sitbot"), &sitbot) && stands(entry("sitbot.resident"), &sitbot));
    assert!(stands(entry("Sitbot Resident"), &asked(avatar(john(), "Sitbot"), tp())));
    // Group with an avatar's name.
    let deeded = asked(object(ball(), group_owned()), script(ball(), ANIM));
    assert!(!stands(entry("Jane Doe"), &deeded) && !stands(id(builders()), &deeded));
    // Object UUID and an inventory offer; the object's owner and one.
    let vendors = asked(vendor(janes()), notecard());
    assert!(!stands(id(ball()), &vendors));
    assert!(stands(entry("Jane Doe"), &vendors));
    // Group by UUID whoever invites; inviter by name whichever group; a
    // group with an avatar's name is no avatar.
    let johns_invitation = invitation("John Roe", Some(john()), Some("Builders"), 0);
    assert!(stands(id(builders()), &johns_invitation));
    assert!(stands(entry("Jane Doe"), &invitation("Jane Doe", None, Some("Fishers"), 0)));
    let named_jane = invitation("John Roe", Some(john()), Some("Jane Doe"), 0);
    assert!(!stands(entry("Jane Doe"), &named_jane));
    // Friend by name.
    assert!(stands(entry("Ann Poe"), &asked(avatar(ann(), "Ann Poe"), friend())));
    // Experience by UUID whoever owns the object; an experience with an
    // avatar's name is no avatar.
    let johns_board = asked(object(ball(), johns()), experience(ball(), Some("Jane Doe")));
    assert!(stands(id(realms()), &johns_board));
    assert!(!stands(entry("Jane Doe"), &johns_board));
    // The experience's UUID stands for no other request.
    assert!(!stands(id(realms()), &janes_ball));
    // An avatar the request does not name matches by its UUID only.
    let nameless = asked(avatar(jane(), ""), tp());
    assert!(stands(id(jane()), &nameless) && !stands(entry("Jane Doe"), &nameless));
}

#[test]
fn the_measure_and_the_accept_command_agree_on_whom_an_entry_stands_for() {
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
        asked(object(ball(), group_owned()), script(ball(), ANIM)),
        asked(vendor(group_owned()), notecard()),
        asked(object(ball(), unconfirmed()), script(ball(), ANIM)),
        asked(object(ball(), perms::Owner::Unconfirmed(String::new())), script(ball(), ANIM)),
        // An inviter with and without a UUID.
        invitation("Jane Doe", Some(jane()), Some("Builders"), 0),
        invitation("Jane Doe", None, None, 250),
        invitation("John Roe", Some(john()), Some("Jane Doe"), 0),
        // An experience.
        asked(object(ball(), janes()), experience(ball(), Some("Linden Realms"))),
        asked(object(ball(), group_owned()), experience(ball(), None)),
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
                "the measure and `accept` differ on the {} and the entry {name} ({entry})",
                request.describe()
            );
        }
    }
}

#[test]
fn the_measure_decides_every_case_of_the_table_as_the_rules_did() {
    for case in table() {
        let event = carried(1, &case.request, &case.granted);
        assert_eq!(accepted_by_rules(&case.rules, &event), case.accepted, "{}", case.name);
        // A case the handlers accept less of is one the rules accepted.
        assert!(case.less.is_none() || case.accepted, "{}", case.name);
    }
}
