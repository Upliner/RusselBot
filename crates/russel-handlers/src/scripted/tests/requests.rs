//! Handlers for the `request` events, driven with typed events and a
//! stand-in for what the bot knows: the fields a filter reads, the
//! membership tests `in` and `not in`, the lists the bot keeps, and the
//! `accept` and `decline` commands of an action.

use super::*;
use russel_core::perms::{self, Ask, Kind};
use russel_protocol::inventory;

fn ball() -> Uuid {
    Uuid::from_bytes([0xBA; 16])
}

pub(super) fn builders() -> Uuid {
    Uuid::from_bytes([0xB1; 16])
}

pub(super) fn dancers() -> Uuid {
    Uuid::from_bytes([0xD1; 16])
}

fn realms() -> Uuid {
    Uuid::from_bytes([0xE1; 16])
}

fn avatar(id: Uuid, name: &str) -> perms::Sender {
    perms::Sender::Avatar {
        id,
        name: name.to_string(),
    }
}

pub(super) fn jane_doe() -> perms::Sender {
    avatar(jane(), "Jane Doe")
}

pub(super) fn john_roe() -> perms::Sender {
    avatar(john(), "John Roe")
}

/// Jane Doe as the owner of an object, confirmed by the grid.
pub(super) fn janes_own() -> perms::Owner {
    perms::Owner::Avatar {
        id: Some(jane()),
        name: Some("Jane Doe".to_string()),
    }
}

pub(super) fn ball_of(owner: perms::Owner) -> perms::Sender {
    perms::Sender::Object {
        id: Some(ball()),
        name: "Dance Ball".to_string(),
        owner,
    }
}

pub(super) fn tp() -> Ask {
    Ask::Tp {
        lure: Uuid::nil(),
        text: String::new(),
    }
}

pub(super) fn friend() -> Ask {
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

pub(super) const ANIM: i32 = 0x10;
pub(super) const ATTACH: i32 = 0x20;
pub(super) const CONTROLS: i32 = 0x4;

pub(super) fn script(mask: i32) -> Ask {
    Ask::Script {
        object: ball(),
        item: Uuid::nil(),
        mask,
        experience: None,
    }
}

fn experience() -> Ask {
    Ask::Script {
        object: ball(),
        item: Uuid::nil(),
        mask: 0x1034,
        experience: Some(perms::Experience {
            id: realms(),
            name: Some("Linden Realms".to_string()),
        }),
    }
}

/// Jane Doe's invitation into `group`, which costs `fee` to join; the
/// grid found the inviter or did not.
fn invitation(group: Uuid, found: bool, fee: i32) -> perms::Request {
    let sender = perms::Sender::Inviter {
        name: "Jane Doe".to_string(),
        id: found.then(jane),
        group,
    };
    let ask = Ask::Group {
        group,
        id: Uuid::nil(),
        fee,
        name: Some("Builders".to_string()),
    };
    perms::Request::new(sender, ask)
}

impl Rig {
    /// A request of this sender begins to wait, and its event fires.
    pub(super) fn asked(&mut self, sender: perms::Sender, ask: Ask) {
        let event = self.waits(perms::Request::new(sender, ask), &[]);
        self.fire(&event);
    }

    pub(super) fn invited(&mut self, group: Uuid, found: bool, fee: i32) {
        let event = self.waits(invitation(group, found, fee), &[]);
        self.fire(&event);
    }

    /// Whether a handler answered a request since the last look.
    pub(super) fn acted(&mut self) -> bool {
        !self.answered().is_empty()
    }

    /// Makes the handler `name` for `event` with these tests, whose
    /// action accepts the request, and enables it.
    pub(super) fn accepting(&mut self, name: &str, event: &str, tests: &[&str]) {
        self.ok(&format!("{name} event {event}"));
        for test in tests {
            self.ok(&format!("{name} filter add {test}"));
        }
        self.ok(&format!("{name} action accept $ev"));
        self.ok(&format!("{name} enable"));
    }

    /// The same handler, which `enable` refuses: the reason.
    fn refusing(&mut self, name: &str, event: &str, test: &str) -> String {
        self.ok(&format!("{name} event {event}"));
        self.ok(&format!("{name} filter add {test}"));
        self.ok(&format!("{name} action accept $ev"));
        self.err(&format!("{name} enable"))
    }
}

/// A rig with the global `trusted` of the type `set<Avatar>`, which
/// holds Jane Doe by name.
fn trusting() -> Rig {
    let mut rig = Rig::new();
    rig.global_ok("trusted type set<Avatar>");
    rig.global_ok("trusted add \"Jane Doe\"");
    rig
}

pub(super) fn answer(handler: &str, command: &str) -> (String, String) {
    (handler.to_string(), command.to_string())
}

// ------------------------------------------- the fields a filter reads

#[test]
fn requests_are_for_the_handler_command() {
    let mut rig = Rig::new();
    // Scenario "Requests are for the handler command" of "Event names".
    rig.accepting("x", "request:tp", &[]);
    rig.accepting("y", "request", &[]);
    assert_eq!(rig.ok("list"), "x\trequest:tp\tenabled\ny\trequest\tenabled");
    // `x` is handed teleport offers only, `y` every request.
    rig.asked(jane_doe(), tp());
    assert_eq!(rig.answered(), [answer("x", "accept tp #1")]);
    rig.asked(jane_doe(), friend());
    assert_eq!(rig.answered(), [answer("y", "accept friend #2")]);
    // Scenario "Requests are not for the handler command": a name under
    // `request` that is no event.
    let reason = rig.err("z event request:money");
    assert!(reason.starts_with("`request:money` is no event; the events are "), "{reason}");
    for event in ["`request`", "`request:tp`", "`request:group`", "`request:experience`"] {
        assert!(reason.contains(event), "{reason}");
    }
}

#[test]
fn an_amount_is_read_as_one() {
    // Scenario "An amount" of "Scalar types", and "A free invitation" of
    // "Types of a request's fields".
    let mut rig = Rig::new();
    rig.accepting("clubs", "request:group", &["$ev.fee == 0"]);
    rig.invited(builders(), true, 0);
    assert_eq!(rig.answered(), [answer("clubs", &format!("accept group {}", builders()))]);
    rig.invited(dancers(), true, 250);
    assert!(!rig.acted());
    let reason = rig.refusing("fees", "request:group", "$ev.fee == free");
    assert!(reason.contains("`free`") && reason.contains("`amount`"), "{reason}");
    // An amount is never compared with an `int`.
    let reason = rig.refusing("sums", "request:group", "$ev.fee == $ev.number");
    assert!(reason.contains("`amount`") && reason.contains("`int`"), "{reason}");
}

#[test]
fn a_kind_and_a_type_of_item_are_names_of_their_enums() {
    // Scenario "A kind of request" of "Enum types".
    let mut rig = Rig::new();
    rig.accepting("anim", "request:script", &["$ev.kind == anim"]);
    rig.asked(ball_of(janes_own()), script(ANIM));
    assert!(rig.acted());
    // For that and for the controls in one request the kind is `multiple`.
    rig.asked(ball_of(janes_own()), script(ANIM | CONTROLS));
    assert!(!rig.acted());
    let reason = rig.refusing("dance", "request:script", "$ev.kind == dance");
    assert!(reason.contains("`dance`") && reason.contains("`RequestKind`"), "{reason}");
    // Scenario "A type of item".
    rig.accepting("cards", "request:inventory", &["$ev.item.type == notecard"]);
    rig.asked(jane_doe(), notecard());
    assert_eq!(rig.answered(), [answer("cards", "accept inventory #3")]);
    let reason = rig.refusing("items", "request:inventory", "$ev.item == notecard");
    assert!(reason.contains("`$ev.item`") && reason.contains("`Item`"), "{reason}");
}

#[test]
fn an_experience_and_an_inviters_name_are_compared() {
    // Scenario "Experience" of "Equality".
    let mut rig = Rig::new();
    rig.accepting("realms", "request:experience", &[&format!("$ev.experience == {}", realms())]);
    rig.accepting("others", "request:experience", &[&format!("$ev.experience == {}", builders())]);
    rig.asked(ball_of(janes_own()), experience());
    assert_eq!(rig.answered(), [answer("realms", "accept experience #1")]);
    let reason = rig.refusing("named", "request:experience", "$ev.experience == \"Linden Realms\"");
    assert!(reason.contains("UUID"), "{reason}");
    // Scenario "The inviter's name" of "Types of a request's fields".
    rig.accepting("janes", "request:group", &["$ev.inviter_name == \"Jane Doe\""]);
    rig.invited(builders(), false, 0);
    assert_eq!(rig.answered(), [answer("janes", &format!("accept group {}", builders()))]);
}

#[test]
fn each_request_has_a_pause_of_its_own() {
    // Scenario "A pause for each request" of "Types of a request's fields".
    let mut rig = Rig::new();
    rig.set(&[
        "note event request",
        "note pause period 10m",
        "note pause key $ev.number",
        "note action im $ev.sender.person noted",
        "note enable",
    ]);
    let first = rig.waits(perms::Request::new(jane_doe(), tp()), &[]);
    rig.fire(&first);
    rig.fire(&first);
    assert_eq!(rig.count(), 1);
    rig.asked(jane_doe(), friend());
    assert_eq!(rig.count(), 1);
    assert!(rig.ok("note show").contains("key: $ev.number, running: 2"));
}

#[test]
fn a_family_reads_the_fields_of_its_events() {
    // Scenario "A field of one sort" of "Fields of some events of a
    // family".
    let mut rig = Rig::new();
    rig.accepting("free", "request", &["$ev.fee == 0"]);
    rig.invited(builders(), true, 0);
    assert!(rig.acted());
    // A teleport offer has no `fee`: the test does not hold, and nothing
    // is written for it.
    rig.asked(jane_doe(), tp());
    assert!(!rig.acted());
    assert_eq!(rig.log().len(), 2, "one action, and its request accepted");
    // Scenario "No such field".
    let reason = rig.refusing("priced", "request", "$ev.price == 0");
    assert!(reason.contains("`price`"), "{reason}");
    // A field of another sort is refused on an event of one sort.
    let reason = rig.refusing("offers", "request:tp", "$ev.fee == 0");
    assert!(reason.contains("`fee`") && reason.contains("`request:tp`"), "{reason}");
}

#[test]
fn the_sender_of_a_request_has_the_type_of_its_event() {
    let mut rig = Rig::new();
    // Scenario "Narrowed by the event" of "Type of a request's sender".
    rig.set(&["tp event request:tp", "tp action im $ev.sender \"on my way\"", "tp enable"]);
    rig.asked(jane_doe(), tp());
    assert_eq!(rig.sent(), [pair("tp", "on my way")]);
    // Scenario "Sender of the family".
    rig.set(&["all event request", "all action im $ev.sender \"on my way\""]);
    let reason = rig.err("all enable");
    assert!(reason.contains("`Sender`") && reason.contains("`Avatar`"), "{reason}");
    // An object is no avatar either.
    rig.set(&["scripts event request:script", "scripts action im $ev.sender hello"]);
    let reason = rig.err("scripts enable");
    assert!(reason.contains("`Object`") && reason.contains("`Avatar`"), "{reason}");
    rig.ok("scripts action im $ev.sender.person hello");
    rig.ok("scripts enable");
}

#[test]
fn an_inviter_the_grid_did_not_find_gives_the_firing_up() {
    // Scenario "Inviter not found" of "Type of a request's sender".
    let mut rig = Rig::new();
    rig.set(&["clubs event request:group", "clubs action im $ev.sender thanks", "clubs enable"]);
    rig.invited(builders(), false, 0);
    assert_eq!(rig.count(), 0);
    assert_eq!(
        rig.log(),
        [
            "handler clubs: acting on request:group",
            "handler clubs: gave up on request:group: `$ev.sender` is absent"
        ]
    );
    // One the grid found is thanked.
    rig.invited(dancers(), true, 0);
    assert_eq!(rig.sent(), [pair("clubs", "thanks")]);
}

// ---------------------------------------------- reading a membership test

#[test]
fn a_list_stands_where_a_list_is_asked_for_and_nowhere_else() {
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    // Scenario "A list where a value is asked for" of "Values in a
    // command".
    let reason = rig.err("greet action im $friends hello");
    assert!(reason.contains("`$friends`") && reason.contains("`in`"), "{reason}");
    for line in [
        "greet action im $ev.sender $groups",
        "greet pause key $friends",
        "greet filter add $friends in $globals.trusted",
        "greet filter add $ev.sender == $friends",
        "greet filter add $groups != $ev.sender",
    ] {
        let reason = rig.err(line);
        assert!(reason.contains("$friends") || reason.contains("$groups"), "{line}: {reason}");
        assert!(reason.contains("is a list the bot keeps"), "{line}: {reason}");
    }
    // Scenario "A value on the right" of "Membership tests".
    rig.ok("tp event request:tp");
    for right in ["$ev.kinds", "$ev", "$me", "\"Jane Doe\"", "tr.usted", "jane.doe"] {
        for op in ["in", "not in"] {
            let reason = rig.err(&format!("tp filter add $ev.sender {op} {right}"));
            assert!(
                reason.contains("is a parameter or a global that is a list or a set")
                    && reason.contains("`$friends`, `$groups`, `$nearby.avatars` or `$nearby.objects`"),
                "{op} {right}: {reason}"
            );
        }
    }
    // The left side is a value, as of every test.
    assert!(rig.err("tp filter add trusted in $globals.trusted").contains("is no value"));
    assert!(rig.ok("tp show").contains("filter: none"));
}

#[test]
fn a_membership_test_is_shown_as_it_was_written() {
    let mut rig = Rig::new();
    rig.ok("tp event request:tp");
    assert_eq!(
        rig.ok("tp filter add $ev.sender in $globals.trusted"),
        "handler tp: test 1: $ev.sender in $globals.trusted"
    );
    rig.ok("tp filter add $ev.sender not in $globals.banned");
    rig.ok("tp filter add $ev.sender in $friends");
    rig.ok("tp filter add $ev.sender.owner not in $groups");
    rig.ok("tp filter add $ev.kind != multiple");
    assert!(rig.ok("tp show").contains(
        "filter:\n  1. $ev.sender in $globals.trusted\n  2. $ev.sender not in $globals.banned\n  3. $ev.sender in $friends\n  \
         4. $ev.sender.owner not in $groups\n  5. $ev.kind != multiple\n"
    ));
    assert_eq!(
        rig.ok("tp filter remove 2"),
        "handler tp: removed test 2: $ev.sender not in $globals.banned"
    );
}

// -------------------------------------------- what `enable` asks of one

#[test]
fn a_test_names_a_list_that_exists_and_has_a_type() {
    // Scenario "No such list" of "Enabling a handler".
    let mut rig = Rig::new();
    let reason = rig.refusing("tp", "request:tp", "$ev.sender in $globals.trusted");
    assert!(reason.contains("`trusted`") && reason.contains("`global trusted type"), "{reason}");
    assert_eq!(rig.state("tp"), "disabled");
    // Scenario "A list without a type": a global that is no list.
    rig.global_ok("trusted type Avatar");
    rig.global_ok("trusted set \"Jane Doe\"");
    let reason = rig.err("tp enable");
    assert!(
        reason.contains("`$globals.trusted` is an `Avatar`") && reason.contains("a list or a set"),
        "{reason}"
    );
    assert_eq!(rig.state("tp"), "disabled");
    // As a set it is enabled.
    rig.global_ok("trusted delete");
    rig.global_ok("trusted type set<Avatar>");
    rig.ok("tp enable");
}

#[test]
fn the_left_side_has_the_lists_type() {
    // Scenario "Wrong type" of "Membership tests".
    let mut rig = trusting();
    let reason = rig.refusing("tp", "request:tp", "$ev.text in $globals.trusted");
    assert!(reason.contains("`string`") && reason.contains("`Avatar`"), "{reason}");
    for (name, event, test, named) in [
        ("a", "request:tp", "$ev.sender.uuid in $globals.trusted", "`uuid`"),
        ("b", "request:script", "$ev.sender in $globals.trusted", "`Object`"),
        ("c", "request:script", "$ev.permissions in $globals.trusted", "list<RequestKind>"),
        ("d", "request:group", "$ev.group in $friends", "`Group`"),
        ("e", "request:tp", "$ev.sender in $groups", "`Avatar`"),
        ("f", "request", "$ev in $globals.trusted", "`Request`"),
    ] {
        let reason = rig.refusing(name, event, test);
        assert!(reason.contains(named), "{test}: {reason}");
    }
    // The type itself, a union that has it as a member, and a list of it.
    rig.global_ok("harmless type set<RequestKind>");
    for (name, event, test) in [
        ("g", "request:tp", "$ev.sender in $globals.trusted"),
        ("h", "request", "$ev.sender not in $globals.trusted"),
        ("i", "request:script", "$ev.sender.owner in $globals.trusted"),
        ("j", "request:script", "$ev.sender.owner in $groups"),
        ("k", "request:script", "$ev.sender.person in $friends"),
        ("l", "request", "$ev.kinds in $globals.harmless"),
        ("m", "request", "$ev.kind not in $globals.harmless"),
        ("n", "request", "$ev.group in $groups"),
    ] {
        rig.accepting(name, event, &[test]);
    }
}

#[test]
fn a_list_of_values_is_read_by_a_membership_test_only() {
    let mut rig = Rig::new();
    // Scenario "Not compared as one value" of "Lists of values".
    let reason = rig.refusing("kinds", "request:script", "$ev.kinds == anim");
    assert!(reason.contains("`$ev.kinds`") && reason.contains("`in`"), "{reason}");
    let reason = rig.refusing("granted", "request:script", "$ev.granted != $ev.permissions");
    assert!(reason.contains("`$ev.granted`") && reason.contains("`in`"), "{reason}");
    // Scenario "No pause key".
    rig.set(&[
        "paused event request:script",
        "paused action accept $ev",
        "paused pause key $ev.permissions",
    ]);
    let reason = rig.err("paused enable");
    assert!(reason.contains("`$ev.permissions`") && reason.contains("pause key"), "{reason}");
    // Nor does a command of an action take one.
    rig.set(&["told event request:script", "told action im $ev.sender.person $ev.kinds"]);
    let reason = rig.err("told enable");
    assert!(reason.contains("`$ev.kinds`") && reason.contains("`string`"), "{reason}");
}

#[test]
fn a_request_is_no_value_a_test_or_a_pause_key_takes() {
    let mut rig = Rig::new();
    let reason = rig.refusing("whole", "request:tp", "$ev == 7");
    assert!(reason.contains("`$ev`") && reason.contains("`Request`"), "{reason}");
    rig.set(&["keyed event request:tp", "keyed action accept $ev", "keyed pause key $ev"]);
    let reason = rig.err("keyed enable");
    assert!(reason.contains("`$ev`") && reason.contains("`Request`"), "{reason}");
}

// ------------------------------------------------------ membership tests

#[test]
fn a_listed_avatar_is_in_the_list() {
    // Scenario "A listed avatar".
    let mut rig = trusting();
    rig.accepting("tp", "request:tp", &["$ev.sender in $globals.trusted"]);
    rig.asked(jane_doe(), tp());
    assert_eq!(rig.answered(), [answer("tp", "accept tp #1")]);
    rig.asked(john_roe(), tp());
    assert!(!rig.acted());
    // One listed by UUID is in it whatever its name.
    rig.global_ok(&format!("trusted add {}", john()));
    rig.asked(avatar(john(), ""), tp());
    assert_eq!(rig.answered(), [answer("tp", "accept tp #3")]);
}

#[test]
fn an_object_is_not_the_avatar_that_owns_it() {
    // Scenario "The sender itself, or who answers for it".
    let mut rig = trusting();
    rig.accepting("scripts", "request:script", &["$ev.sender.person in $globals.trusted"]);
    rig.accepting("all", "request", &["$ev.sender in $globals.trusted"]);
    rig.asked(ball_of(janes_own()), script(ANIM));
    assert_eq!(rig.answered(), [answer("scripts", "accept anim #1")]);
    // Jane Doe herself is in the list under both readings.
    rig.asked(jane_doe(), tp());
    assert_eq!(rig.answered(), [answer("all", "accept tp #2")]);
}

#[test]
fn not_in_holds_for_what_the_list_does_not_hold() {
    // Scenario "Not in".
    let mut rig = Rig::new();
    rig.global_ok("banned type set<Avatar>");
    rig.global_ok("banned add \"John Roe\"");
    rig.accepting("tp", "request:tp", &["$ev.sender not in $globals.banned"]);
    rig.asked(jane_doe(), tp());
    assert!(rig.acted());
    rig.asked(john_roe(), tp());
    assert!(!rig.acted());
}

#[test]
fn nothing_is_in_an_empty_list() {
    // Scenario "An empty list".
    let mut rig = Rig::new();
    rig.global_ok("trusted type set<Avatar>");
    rig.accepting("in", "request:tp", &["$ev.sender in $globals.trusted"]);
    rig.accepting("out", "request:friend", &["$ev.sender not in $globals.trusted"]);
    for sender in [jane_doe(), john_roe(), avatar(Uuid::from_bytes([9; 16]), "")] {
        rig.asked(sender.clone(), tp());
        assert!(!rig.acted());
        rig.asked(sender, friend());
        assert!(rig.acted());
    }
}

#[test]
fn an_object_of_one_of_the_avatars_groups_is_in_the_groups() {
    // Scenario "An object of one of the avatar's groups".
    let mut rig = Rig::new();
    rig.sight.groups = Some(vec![builders()]);
    rig.accepting("deeded", "request:script", &["$ev.sender.owner in $groups"]);
    rig.asked(ball_of(perms::Owner::Group(builders())), script(ANIM));
    assert_eq!(rig.answered(), [answer("deeded", "accept anim #1")]);
    // An avatar is no group, and another group is not the avatar's.
    rig.asked(ball_of(janes_own()), script(ANIM));
    assert!(!rig.acted());
    rig.asked(ball_of(perms::Owner::Group(dancers())), script(ANIM));
    assert!(!rig.acted());
}

#[test]
fn a_list_is_read_as_it_is_when_the_event_arrives() {
    // Scenario "Changed while in use" of "A list an enabled handler
    // names".
    let mut rig = trusting();
    rig.accepting("tp", "request:tp", &["$ev.sender in $globals.trusted"]);
    rig.asked(john_roe(), tp());
    assert!(!rig.acted());
    rig.global_ok("trusted add \"John Roe\"");
    rig.asked(john_roe(), tp());
    assert_eq!(rig.answered(), [answer("tp", "accept tp #2")]);
    // `remove` and `clear` work at any time too.
    rig.global_ok("trusted remove \"John Roe\"");
    rig.asked(john_roe(), tp());
    assert!(!rig.acted());
    rig.global_ok("trusted clear");
    rig.asked(jane_doe(), tp());
    assert!(!rig.acted());
}

#[test]
fn a_list_an_enabled_handler_names_is_kept_as_it_is() {
    // Scenario "In use" of "A list an enabled handler names".
    let mut rig = trusting();
    rig.accepting("tp", "request:tp", &["$ev.sender in $globals.trusted"]);
    let reason = rig.global_err("trusted delete");
    assert!(reason.contains("`tp`") && reason.contains("`handler tp disable`"), "{reason}");
    assert!(rig.global_ok("trusted show").starts_with("trusted\tset<Avatar>\t1"));
    // A `type` that would change its type is refused, emptied or not.
    assert!(rig.global_err("trusted type Group").contains("`global trusted clear`"));
    rig.global_ok("trusted clear");
    let reason = rig.global_err("trusted type Group");
    assert!(reason.contains("`tp`") && reason.contains("`handler tp disable`"), "{reason}");
    // The type it has is no change.
    rig.global_ok("trusted type set<Avatar>");
    // A list no test names, and one a disabled handler names, are free.
    rig.global_ok("other type set<Avatar>");
    rig.global_ok("other delete");
    rig.ok("tp disable");
    rig.global_ok("trusted type set<Group>");
    assert_eq!(rig.global_ok("trusted delete"), "global trusted: deleted");
    // Now the handler names a list that is gone.
    let reason = rig.err("tp enable");
    assert!(reason.contains("`global trusted type"), "{reason}");
}

// ------------------------------------------ membership of a list of values

/// A rig with the global `harmless` of the type `set<RequestKind>`,
/// which holds `anim` and `controls`.
fn harmless() -> Rig {
    let mut rig = Rig::new();
    rig.global_ok("harmless type set<RequestKind>");
    rig.global_ok("harmless add anim controls");
    rig
}

#[test]
fn every_value_of_a_list_is_asked_about() {
    // Scenario "Every permission is listed".
    let mut rig = harmless();
    rig.accepting("scripts", "request:script", &["$ev.permissions in $globals.harmless"]);
    rig.asked(ball_of(janes_own()), script(ANIM | CONTROLS));
    assert_eq!(rig.answered(), [answer("scripts", "accept anim #1")]);
    rig.asked(ball_of(janes_own()), script(ANIM));
    assert!(rig.acted());
    // Scenario "One permission is not listed".
    rig.asked(ball_of(janes_own()), script(ANIM | ATTACH));
    assert!(!rig.acted());
    // `kinds` reads the same, on every sort of request.
    rig.accepting("all", "request", &["$ev.kinds in $globals.harmless"]);
    rig.asked(jane_doe(), tp());
    assert!(!rig.acted());
}

#[test]
fn not_in_is_not_the_opposite_of_in() {
    // Scenario "Not in is not the opposite".
    let mut rig = Rig::new();
    rig.global_ok("dangerous type set<RequestKind>");
    rig.global_ok("dangerous add attach");
    rig.accepting("in", "request:script", &["$ev.permissions in $globals.dangerous"]);
    rig.accepting("out", "request:script", &["$ev.permissions not in $globals.dangerous"]);
    rig.asked(ball_of(janes_own()), script(ANIM | ATTACH));
    assert!(!rig.acted());
    // All of them in it, and none of them in it.
    rig.asked(ball_of(janes_own()), script(ATTACH));
    assert_eq!(rig.answered(), [answer("in", "accept attach #2")]);
    rig.asked(ball_of(janes_own()), script(ANIM | CONTROLS));
    assert_eq!(rig.answered(), [answer("out", "accept anim #3")]);
}

#[test]
fn a_list_that_holds_no_value_passes_both_tests() {
    // Scenario "Nothing granted": RLV is off, and `granted` holds nothing.
    let mut rig = harmless();
    rig.accepting("in", "request:script", &["$ev.granted in $globals.harmless"]);
    rig.asked(ball_of(janes_own()), script(ATTACH));
    assert_eq!(rig.answered(), [answer("in", "accept attach #1")]);
    rig.ok("in disable");
    rig.accepting("out", "request:script", &["$ev.granted not in $globals.harmless"]);
    rig.asked(ball_of(janes_own()), script(ATTACH | ANIM));
    assert_eq!(rig.answered(), [answer("out", "accept anim #2")]);
    // What RLV has the bot grant is read as it is: `controls` is in the
    // list, so not none of them is.
    let event = rig.waits(
        perms::Request::new(ball_of(janes_own()), script(CONTROLS | ANIM)),
        &[Kind::Controls],
    );
    rig.fire(&event);
    assert!(!rig.acted());
}

// ------------------------------ a membership test that cannot be decided

#[test]
fn an_absent_left_side_is_in_no_list_and_out_of_none() {
    // Scenario "No confirmed owner".
    let mut rig = Rig::new();
    rig.global_ok("banned type set<Avatar>");
    rig.accepting("out", "request:script", &["$ev.sender.person not in $globals.banned"]);
    rig.accepting("in", "request:script", &["$ev.sender.person in $globals.banned"]);
    rig.asked(ball_of(perms::Owner::Unconfirmed("Jane Doe".to_string())), script(ANIM));
    assert!(!rig.acted());
    // The handler does not act, and nothing is written for it.
    assert_eq!(rig.log(), [] as [String; 0]);
    // With a confirmed owner the test is decided.
    rig.asked(ball_of(janes_own()), script(ANIM));
    assert_eq!(rig.answered(), [answer("out", "accept anim #2")]);
}

#[test]
fn a_list_the_bot_does_not_know_decides_nothing() {
    // Scenario "Groups not listed yet", of "A membership test that
    // cannot be decided" and of "A list the bot does not know": read
    // with `quick()`, the list is not waited for.
    let mut rig = Rig::new();
    rig.accepting("new", "request:group", &["$ev.group not in $groups.quick()"]);
    rig.accepting("old", "request:group", &["$ev.group in $groups.quick()"]);
    rig.invited(builders(), true, 0);
    assert!(!rig.acted());
    assert_eq!(rig.asked, [] as [events::Lookup; 0], "nothing is waited for");
    assert_eq!(rig.log(), [] as [String; 0]);
    // Neither does `$friends` while there is no session, for an avatar
    // or for an object, which is no avatar.
    rig.accepting("friends", "request", &["$ev.sender in $friends.quick()"]);
    rig.accepting("strangers", "request", &["$ev.sender not in $friends.quick()"]);
    rig.asked(jane_doe(), tp());
    rig.asked(ball_of(janes_own()), script(ANIM));
    assert!(!rig.acted());
    assert_eq!(rig.log(), [] as [String; 0]);
    // Known, both are decided.
    rig.sight.friends = Some(Vec::new());
    rig.asked(ball_of(janes_own()), script(ANIM));
    assert_eq!(rig.answered(), [answer("strangers", "accept anim #4")]);
}

#[test]
fn a_name_the_bot_does_not_know_decides_nothing() {
    // Scenario "A name the bot does not know".
    let mut rig = Rig::new();
    rig.global_ok("banned type set<Avatar>");
    rig.global_ok("banned add \"John Roe\"");
    rig.set(&[
        "others event im",
        "others filter add $ev.sender.person not in $globals.banned",
        "others action im $ev.sender.person hello",
        "others enable",
    ]);
    // An object whose owner the bot knows by UUID and not by name, and
    // the lookup of the name fails.
    rig.sight.looked_up.push((
        events::Lookup::Names(john()),
        Err(russel_core::lookups::too_late(russel_core::msglog::NAME_WAIT)),
    ));
    rig.fire(&objects(Some(ball()), john(), false));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.asked, [events::Lookup::Names(john())]);
    assert_eq!(
        rig.log(),
        ["handler others: lookup of `$ev.sender.person.name` failed: the grid did not answer within 5s"]
    );
    // By UUID the test is decided: the owner is not Jane Doe.
    rig.global_ok("banned clear");
    rig.global_ok(&format!("banned add {}", jane()));
    rig.fire(&objects(Some(ball()), john(), false));
    assert_eq!(rig.count(), 1);
    // A name beside a UUID that matches decides it too.
    rig.global_ok(&format!("banned add \"John Roe\" {}", john()));
    rig.fire(&objects(Some(ball()), john(), false));
    assert_eq!(rig.count(), 0);
    // An avatar's own message carries its name.
    rig.global_ok("banned clear");
    rig.global_ok("banned add \"John Roe\"");
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    rig.fire(&johns("hi"));
    assert_eq!(rig.count(), 0);
}

// --------------------------------------------------- lists the bot keeps

#[test]
fn a_friend_is_in_the_friends() {
    // Scenario "A friend" of "Lists the bot keeps".
    let mut rig = Rig::new();
    rig.sight.friends = Some(vec![jane()]);
    rig.accepting("tp", "request:tp", &["$ev.sender in $friends"]);
    rig.asked(jane_doe(), tp());
    assert_eq!(rig.answered(), [answer("tp", "accept tp #1")]);
    rig.asked(john_roe(), tp());
    assert!(!rig.acted());
    // Scenario "A friendship that ended": the list is asked when the
    // event arrives.
    rig.sight.friends = Some(Vec::new());
    rig.asked(jane_doe(), tp());
    assert!(!rig.acted());
    // Compared by UUID: the name has nothing to do with it.
    rig.sight.friends = Some(vec![john()]);
    rig.asked(avatar(john(), "Jane Doe"), tp());
    assert!(rig.acted());
}

#[test]
fn a_group_of_the_avatar_is_in_the_groups() {
    // Scenario "A group of the avatar".
    let mut rig = Rig::new();
    rig.sight.groups = Some(vec![builders()]);
    rig.accepting("new", "request:group", &["$ev.group not in $groups"]);
    rig.invited(builders(), true, 0);
    assert!(!rig.acted());
    rig.invited(dancers(), true, 0);
    assert_eq!(rig.answered(), [answer("new", &format!("accept group {}", dancers()))]);
}

#[test]
fn the_global_command_does_not_reach_the_lists_the_bot_keeps() {
    let mut rig = Rig::new();
    for line in [
        "$friends show",
        "$groups add 11111111-2222-3333-4444-555555555555",
        "$friends type set<Avatar>",
    ] {
        assert!(rig.global_err(line).contains("1 to 32 letters, digits and `_`"), "{line}");
    }
    assert_eq!(rig.global_ok(""), "there are no globals");
}

// ------------------------------------------------- answering a request

#[test]
fn accept_and_decline_take_the_request_and_nothing_else() {
    let mut rig = Rig::new();
    rig.ok("tp event request:tp");
    // Scenario "A kind written out" of "Answering a request".
    for line in [
        "tp action accept tp",
        "tp action accept",
        "tp action accept tp $ev",
        "tp action accept $ev --pay 250",
        "tp action accept $ev tp",
        "tp action accept #7",
        "tp action accept $mine",
    ] {
        let reason = rig.err(line);
        assert!(
            reason.contains("`accept` in an action takes the request, `$ev`"),
            "{line}: {reason}"
        );
    }
    let reason = rig.err("tp action decline friend \"John Roe\"");
    assert!(reason.contains("`decline` in an action takes the request, `$ev`"), "{reason}");
    assert!(rig.ok("tp show").ends_with("action: none"));
    assert_eq!(rig.ok("tp action accept $ev"), "handler tp: action: accept $ev");
    assert_eq!(rig.ok("tp action try decline $ev"), "handler tp: action: try decline $ev");
    // Any other command is still none for an action.
    let reason = rig.err("tp action persist");
    assert!(
        reason.contains("`persist`") && reason.contains("`accept $ev` and `decline $ev`"),
        "{reason}"
    );
}

#[test]
fn an_action_answers_and_writes() {
    // Scenario "Answer and message" of "Commands an action may use".
    let mut rig = Rig::new();
    rig.ok("tp event request:tp");
    rig.ok("tp action \"\naccept $ev\ntry im $ev.sender coming\n\"");
    assert!(rig.ok("tp show").ends_with("action:\n  accept $ev\n  try im $ev.sender coming"));
    rig.ok("tp enable");
    rig.asked(jane_doe(), tp());
    assert_eq!(rig.answered(), [answer("tp", "accept tp #1")]);
    assert_eq!(rig.sent(), [pair("tp", "coming")]);
}

#[test]
fn the_request_is_what_ev_is_in_a_handler_for_a_request() {
    let mut rig = Rig::new();
    // Scenario "A request" of "The request as a value".
    rig.set(&["nofriends event request:friend", "nofriends action decline $ev", "nofriends enable"]);
    rig.asked(john_roe(), friend());
    assert_eq!(rig.answered(), [answer("nofriends", "decline friend #1")]);
    // Scenario "Not a request".
    rig.set(&["greet event im:avatar", "greet action accept $ev"]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`$ev`") && reason.contains("`Request`"), "{reason}");
    rig.set(&["back event placed", "back action decline $ev"]);
    assert!(rig.err("back enable").contains("`Request`"));
    // A part of a request is none either.
    rig.set(&["part event request:tp", "part action accept $ev.sender"]);
    let reason = rig.err("part enable");
    assert!(reason.contains("`$ev.sender`") && reason.contains("`Request`"), "{reason}");
    rig.set(&["numbered event request:tp", "numbered action accept $ev.number"]);
    assert!(rig.err("numbered enable").contains("`Request`"));
}

#[test]
fn a_request_of_every_sort_is_answered_as_the_operator_names_it() {
    let mut rig = Rig::new();
    rig.accepting("all", "request", &[]);
    rig.asked(jane_doe(), tp());
    rig.asked(jane_doe(), Ask::TpRequest { text: String::new() });
    rig.asked(jane_doe(), friend());
    rig.asked(jane_doe(), notecard());
    rig.asked(ball_of(janes_own()), script(ANIM | CONTROLS));
    rig.asked(ball_of(janes_own()), experience());
    rig.invited(builders(), true, 0);
    let commands: Vec<String> = rig.answered().into_iter().map(|(_, command)| command).collect();
    assert_eq!(
        commands,
        [
            "accept tp #1".to_string(),
            "accept tprequest #2".to_string(),
            "accept friend #3".to_string(),
            "accept inventory #4".to_string(),
            "accept anim #5".to_string(),
            "accept experience #6".to_string(),
            format!("accept group {}", builders()),
        ]
    );
    // And declined in the same words.
    rig.ok("all disable");
    rig.set(&["none event request", "none action decline $ev", "none enable"]);
    rig.asked(john_roe(), friend());
    rig.invited(dancers(), false, 250);
    assert_eq!(
        rig.answered(),
        [
            answer("none", "decline friend #8"),
            answer("none", &format!("decline group {}", dancers()))
        ]
    );
}

// --------------------------------------- a request that no longer waits

#[test]
fn a_firing_whose_request_is_gone_is_dropped_before_the_pause() {
    let mut rig = Rig::new();
    rig.set(&[
        "note event request:tp",
        "note pause period 10m",
        "note rate limit 1",
        "note action im $ev.sender \"one moment\"",
        "note enable",
    ]);
    // The rules, another handler or the operator answered it first.
    let offer = rig.waits(perms::Request::new(jane_doe(), tp()), &[]);
    rig.sight.waiting.clear();
    rig.fire(&offer);
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.log(), [] as [String; 0]);
    assert!(rig.ok("note show").contains("running: 0"));
    // It did not count either: the next one is within the limit of 1,
    // and finds no pause running.
    rig.asked(john_roe(), tp());
    assert_eq!(rig.sent(), [pair("note", "one moment")]);
    assert_eq!(rig.log(), ["handler note: acting on request:tp"]);
    assert_eq!(rig.state("note"), "enabled");
    assert!(rig.ok("note show").contains("running: 1"));
    // A value the firing would have needed is not looked for.
    rig.set(&[
        "clubs event request:group",
        "clubs pause key $ev.sender",
        "clubs action accept $ev",
        "clubs enable",
    ]);
    let invited = rig.waits(invitation(builders(), false, 0), &[]);
    rig.sight.waiting.clear();
    rig.fire(&invited);
    assert_eq!(rig.log(), [] as [String; 0]);
}

#[test]
fn of_two_handlers_for_one_request_the_first_answers_it() {
    // Scenario "Two handlers for one request" of "A request that no
    // longer waits".
    let mut rig = Rig::new();
    rig.accepting("first", "request:friend", &[]);
    rig.accepting("second", "request:friend", &[]);
    rig.asked(jane_doe(), friend());
    assert_eq!(rig.answered(), [answer("first", "accept friend #1")]);
    let log = rig.log();
    assert!(log.iter().all(|line| line.starts_with("handler first: ")), "{log:?}");
    assert_eq!(log.len(), 2, "{log:?}");
}

#[test]
fn a_request_answered_while_the_action_runs_is_refused_by_the_bot() {
    // Scenario "Answered while the action runs".
    let mut rig = Rig::new();
    rig.ok("tp event request:tp");
    rig.ok("tp action \"\nim $ev.sender \\\"on my way\\\"\naccept $ev\n\"");
    rig.ok("tp enable");
    let offer = rig.waits(perms::Request::new(jane_doe(), tp()), &[]);
    rig.handlers.fire(&offer, &rig.sight, rig.now);
    let message = rig.handlers.next(&rig.sight, rig.now).expect("the message");
    assert!(matches!(&message.request, Request::Im { text, .. } if text == "on my way"));
    // The operator declines the offer before the `accept` is carried out.
    rig.sight.waiting.clear();
    message.reply.send(Response::Ok(None)).unwrap();
    rig.refusal = Some("there is no request #1");
    rig.carry_out();
    // The `accept` is given all the same, and its refusal is written.
    assert_eq!(rig.answered(), [answer("tp", "accept tp #1")]);
    assert_eq!(
        rig.log(),
        [
            "handler tp: acting on request:tp",
            "handler tp: accept tp #1 refused: there is no request #1"
        ]
    );
}

// ---------------------------------------------------- the operator log

#[test]
fn the_log_says_which_request_a_handler_accepted_or_declined() {
    // Scenario "Request accepted" of "Handlers appear in the operator
    // log".
    let mut rig = Rig::new();
    rig.accepting("tp", "request:tp", &[]);
    rig.asked(jane_doe(), tp());
    assert_eq!(
        rig.log(),
        [
            "handler tp: acting on request:tp".to_string(),
            format!("handler tp: teleport offer from Jane Doe <{}>: accepted", jane())
        ]
    );
    // Scenario "Request declined".
    rig.set(&["nofriends event request:friend", "nofriends action decline $ev", "nofriends enable"]);
    rig.asked(john_roe(), friend());
    assert_eq!(
        rig.log(),
        [
            "handler nofriends: acting on request:friend".to_string(),
            format!("handler nofriends: friendship offer from John Roe <{}>: declined", john())
        ]
    );
    // A refusal is written as that of every command of an action, and
    // nothing says that the request was accepted.
    rig.refusal = Some("unsit, held by Collar");
    rig.asked(jane_doe(), tp());
    assert_eq!(
        rig.log(),
        [
            "handler tp: acting on request:tp",
            "handler tp: accept tp #3 refused: unsit, held by Collar"
        ]
    );
    // An event a filter turned away has no line.
    rig.ok("tp disable");
    rig.ok("tp filter add $ev.sender in $friends");
    rig.ok("tp enable");
    rig.refusal = None;
    rig.asked(jane_doe(), tp());
    assert_eq!(rig.log(), [] as [String; 0]);
}

#[test]
fn a_refused_answer_ends_the_action_unless_it_is_tried() {
    let mut rig = Rig::new();
    rig.ok("tp event request:tp");
    rig.ok("tp pause period 10m");
    rig.ok("tp action \"\ntry accept $ev\nim $ev.sender sorry\n\"");
    rig.ok("tp enable");
    rig.refusal = Some("tploc, held by Collar");
    rig.asked(jane_doe(), tp());
    assert_eq!(rig.sent(), [pair("tp", "sorry")]);
    // Without `try` the action has failed: no message, and no pause.
    rig.ok("tp disable");
    rig.ok("tp action \"\naccept $ev\nim $ev.sender coming\n\"");
    rig.ok("tp pause reset");
    rig.ok("tp enable");
    rig.asked(john_roe(), tp());
    assert_eq!(rig.count(), 0);
    assert!(rig.ok("tp show").contains("running: 0"));
}
