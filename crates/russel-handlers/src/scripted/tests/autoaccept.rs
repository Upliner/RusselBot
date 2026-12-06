//! The `perms` commands as a short form over handlers and lists: what
//! they make and change, how `perms status` reads it back, the rules of
//! the config, and the handlers they make held against the measure of
//! the rules as they were.

use super::measure::{accepted_by_rules, carried, group_owned, invitation, jane, john};
use super::measure::{asked, avatar, ball, janes, johns, notecard, object, other_ball, realms, script, table, tp, ANIM, ATTACH, CONTROLS};
use super::*;
use russel_core::config::testing::rules;
use russel_core::perms::{Kind, Rule, Rules};

const OBJECT: &str = "01234567-9abc-defe-dcba-987654321000";

impl Rig {
    /// Carries out `perms LINE`, split as the startup script splits it.
    fn perms(&mut self, line: &str) -> Result<String, String> {
        let args = split(&format!("perms {line}")).unwrap();
        match Request::decode(request_line(&args).as_bytes())? {
            Request::Perms(request) => self.handlers.perms(&request).expect("the handlers answer it"),
            other => panic!("{line}: not a perms command: {other:?}"),
        }
    }

    fn perms_ok(&mut self, line: &str) -> String {
        self.perms(line).unwrap_or_else(|reason| panic!("perms {line}: {reason}"))
    }

    fn perms_err(&mut self, line: &str) -> String {
        match self.perms(line) {
            Err(reason) => reason,
            Ok(answer) => panic!("perms {line}: expected an error, got: {answer}"),
        }
    }

    fn status(&mut self) -> Vec<String> {
        self.perms_ok("status").lines().map(str::to_string).collect()
    }

    /// The rule line of one kind.
    fn rule(&mut self, kind: Kind) -> String {
        let status = self.status();
        let found = status.iter().find(|line| line.starts_with(&format!("{kind}: ")));
        found.expect("a line for every kind").clone()
    }

    /// The lists, as `list` names them.
    fn list_names(&mut self) -> Vec<String> {
        let listed = self.list_ok("");
        let names = listed.lines().filter(|line| line.contains('\t'));
        names.map(|line| line.split('\t').next().unwrap().to_string()).collect()
    }

    /// The tests of a handler, as `handler NAME show` gives them.
    fn tests_of(&mut self, name: &str) -> Vec<String> {
        let shown = self.ok(&format!("{name} show"));
        let tests = shown
            .lines()
            .filter(|line| line.starts_with("  ") && line.trim_start().starts_with(|c: char| c.is_ascii_digit()));
        tests
            .map(|line| line.trim_start().split_once(". ").unwrap().1.to_string())
            .collect()
    }

    /// The elements of a list, as `list NAME show` gives them.
    fn elements(&mut self, name: &str) -> Vec<String> {
        let shown = self.list_ok(&format!("{name} show"));
        shown.lines().skip(1).map(str::to_string).collect()
    }

    /// The type of a list, as `list NAME show` gives it.
    fn list_type(&mut self, name: &str) -> String {
        let shown = self.list_ok(&format!("{name} show"));
        shown.lines().next().unwrap().split('\t').nth(1).unwrap().to_string()
    }

    /// A request begins to wait and the handlers are handed it: the
    /// `accept` and `decline` commands they gave for it.
    fn decide(&mut self, request: perms::Request, granted: &[Kind]) -> Vec<(String, String)> {
        let event = self.waits(request, granted);
        self.fire(&event);
        self.answered()
    }

    /// Whether the handlers accepted the request.
    fn accepts(&mut self, request: perms::Request) -> bool {
        !self.decide(request, &[]).is_empty()
    }
}

/// The rule lines of `perms status` for these rules, as they were
/// printed before the rules became handlers.
fn printed(rules: &Rules) -> Vec<String> {
    rules.status().lines().map(str::to_string).collect()
}

/// A rig whose rules are set up as the config sets them.
fn configured(rules: Rules) -> Rig {
    let mut rig = Rig::new();
    rig.handlers.set_up_rules(&rules);
    rig.log();
    rig
}

// ------------------------------------------------ a rule as a shape

#[test]
fn a_rule_written_is_read_back_for_every_kind() {
    for kind in Kind::ALL {
        let mut rig = Rig::new();
        let none = format!("{kind}: none");
        assert_eq!(rig.rule(kind), none);
        // Names and UUIDs, in the order they were given.
        rig.perms_ok(&format!("autoaccept {kind} \"Jane Doe\" {OBJECT} sitbot"));
        assert_eq!(rig.rule(kind), format!("{kind}: Jane Doe, {OBJECT}, sitbot"), "{kind}");
        rig.perms_ok(&format!("revoke {kind} {OBJECT}"));
        assert_eq!(rig.rule(kind), format!("{kind}: Jane Doe, sitbot"), "{kind}");
        // An empty list, and everyone.
        rig.perms_ok(&format!("revoke {kind} all"));
        assert_eq!(rig.rule(kind), none, "{kind}");
        rig.perms_ok(&format!("autoaccept {kind} all"));
        assert_eq!(rig.rule(kind), format!("{kind}: all"), "{kind}");
        // An exception under all, and the list again.
        rig.perms_ok(&format!("revoke {kind} \"John Roe\""));
        assert_eq!(rig.rule(kind), format!("{kind}: all except John Roe"), "{kind}");
        rig.perms_ok(&format!("revoke {kind} all"));
        assert_eq!(rig.rule(kind), format!("{kind}: none except John Roe"), "{kind}");
        rig.perms_ok(&format!("autoaccept {kind} {OBJECT}"));
        assert_eq!(rig.rule(kind), format!("{kind}: {OBJECT} except John Roe"), "{kind}");
        // The other kinds are untouched.
        for other in Kind::ALL.into_iter().filter(|other| *other != kind) {
            assert_eq!(rig.rule(other), format!("{other}: none"));
        }
        // Every handler the kind has acts.
        let listed = rig.ok("list");
        assert!(!listed.contains("disabled"), "{kind}: {listed}");
    }
}

#[test]
fn the_handler_of_a_list() {
    let mut rig = Rig::new();
    assert_eq!(rig.perms_ok("autoaccept tp \"Jane Doe\""), "tp: Jane Doe is auto-accepted");
    assert_eq!(rig.ok("list"), "accept-tp\trequest:tp\tenabled");
    // As the README shows it.
    assert_eq!(
        rig.ok("accept-tp show"),
        "handler accept-tp: enabled\nevent: request:tp\nparameters: none\nfilter:\n  1. $ev.sender.person in accept-tp\n\
         pause: 0, key: none, running: 0\nrate limit: 50 in 1m\naction:\n  accept $ev"
    );
    assert_eq!(rig.list_ok("accept-tp show"), "accept-tp\tAvatar\t1\njane doe");
    assert_eq!(rig.list_names(), ["accept-tp"]);
}

#[test]
fn everyone() {
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept inventory all");
    let shown = rig.ok("accept-inventory show");
    assert!(
        shown.starts_with("handler accept-inventory: enabled\nevent: request:inventory\n"),
        "{shown}"
    );
    assert!(
        shown.contains("\nfilter: none\n") && shown.ends_with("action:\n  accept $ev"),
        "{shown}"
    );
    assert_eq!(rig.elements("accept-inventory"), [] as [String; 0]);
}

#[test]
fn a_uuid_in_every_list() {
    let mut rig = Rig::new();
    rig.perms_ok(&format!("autoaccept experience {OBJECT}"));
    for (list, ty) in [
        ("accept-experience", "Avatar"),
        ("accept-experience-objects", "Object"),
        ("accept-experience-ids", "Experience"),
    ] {
        assert_eq!(rig.list_type(list), ty);
        assert_eq!(rig.elements(list), [OBJECT], "{list}");
    }
    assert_eq!(
        rig.ok("list"),
        "accept-experience\trequest:experience\tenabled\n\
         accept-experience:object\trequest:experience\tenabled\n\
         accept-experience:experience\trequest:experience\tenabled"
    );
    assert_eq!(
        rig.tests_of("accept-experience:object"),
        ["$ev.sender in accept-experience-objects"]
    );
    assert_eq!(
        rig.tests_of("accept-experience:experience"),
        ["$ev.experience in accept-experience-ids"]
    );
    // A name goes into the list of avatars alone, and the UUID is one
    // entry however many lists hold it.
    rig.perms_ok("autoaccept experience \"Jane Doe\"");
    assert_eq!(rig.elements("accept-experience-objects"), [OBJECT]);
    assert_eq!(rig.rule(Kind::Experience), format!("experience: {OBJECT}, Jane Doe"));
}

#[test]
fn the_handlers_of_every_kind_have_their_events_and_fixed_tests() {
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim \"Jane Doe\"");
    rig.perms_ok(&format!("autoaccept group {OBJECT}"));
    let listed = rig.ok("list");
    assert_eq!(
        listed,
        "accept-anim\trequest:script\tenabled\n\
         accept-anim:object\trequest:script\tenabled\n\
         accept-group\trequest:group\tenabled\n\
         accept-group:group\trequest:group\tenabled"
    );
    assert_eq!(
        rig.tests_of("accept-anim"),
        ["$ev.kind == anim", "$ev.sender.person in accept-anim"]
    );
    assert_eq!(
        rig.tests_of("accept-anim:object"),
        ["$ev.kind == anim", "$ev.sender in accept-anim-objects"]
    );
    assert_eq!(rig.tests_of("accept-group"), ["$ev.fee == 0", "$ev.sender.person in accept-group"]);
    assert_eq!(
        rig.tests_of("accept-group:group"),
        ["$ev.fee == 0", "$ev.group in accept-group-groups"]
    );
    assert_eq!(rig.list_type("accept-anim-objects"), "Object");
    assert_eq!(rig.list_type("accept-group-groups"), "Group");
    // A name is in the list of avatars alone.
    assert_eq!(rig.elements("accept-anim-objects"), [] as [String; 0]);
}

#[test]
fn no_rule_no_handler() {
    let mut rig = configured(Rules::default());
    assert_eq!(rig.ok("list"), "there are no handlers");
    assert_eq!(rig.list_ok(""), "there are no lists");
    // A command that changes nothing makes nothing either.
    assert!(rig.perms_ok("revoke tp all").starts_with("warning:"));
    assert!(rig.perms_ok("revoke anim \"Jane Doe\"").starts_with("warning:"));
    assert_eq!(rig.ok("list"), "there are no handlers");
    assert_eq!(rig.list_ok(""), "there are no lists");
}

// ------------------------------- script requests for several permissions

#[test]
fn script_permissions_from_everyone_are_one_list_and_one_handler() {
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    assert_eq!(rig.ok("list"), "accept-script\trequest:script\tenabled");
    assert_eq!(rig.tests_of("accept-script"), ["$ev.permissions in accept-script-kinds"]);
    assert_eq!(rig.list_type("accept-script-kinds"), "RequestKind");
    assert_eq!(rig.elements("accept-script-kinds"), ["anim"]);
    rig.perms_ok("autoaccept controls all");
    assert_eq!(rig.elements("accept-script-kinds"), ["anim", "controls"]);
    // Both from everyone, then one alone.
    assert!(rig.accepts(asked(object(ball(), janes()), script(ball(), ANIM | CONTROLS))));
    assert!(rig.accepts(asked(object(ball(), janes()), script(ball(), ANIM))));
    assert!(!rig.accepts(asked(object(ball(), janes()), script(ball(), ANIM | ATTACH))));
    // Back to a list: `anim` leaves, `controls` stays.
    assert_eq!(rig.perms_ok("revoke anim all"), "anim: nothing is auto-accepted any more");
    assert_eq!(rig.elements("accept-script-kinds"), ["controls"]);
    assert_eq!(rig.rule(Kind::Anim), "anim: none");
    assert_eq!(rig.rule(Kind::Controls), "controls: all");
    // The last one leaves, and the handler stays.
    rig.perms_ok("revoke controls all");
    assert_eq!(rig.elements("accept-script-kinds"), [] as [String; 0]);
    assert_eq!(rig.ok("list"), "accept-script\trequest:script\tenabled");
    assert!(!rig.accepts(asked(object(ball(), janes()), script(ball(), CONTROLS))));
}

#[test]
fn one_of_several_permissions_from_a_list_waits() {
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    rig.perms_ok("autoaccept controls \"Jane Doe\"");
    assert!(!rig.accepts(asked(object(ball(), janes()), script(ball(), ANIM | CONTROLS))));
    assert_eq!(
        rig.decide(asked(object(ball(), janes()), script(ball(), CONTROLS)), &[]),
        [pair("accept-controls", "accept controls #2")]
    );
    // Both from lists.
    rig.perms_ok("revoke anim all");
    rig.perms_ok("autoaccept anim \"Jane Doe\"");
    assert!(!rig.accepts(asked(object(ball(), janes()), script(ball(), ANIM | CONTROLS))));
}

// ------------------------------------------------ exceptions of a rule

#[test]
fn revoked_under_all_and_auto_accepted_again() {
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept inventory all");
    assert_eq!(
        rig.perms_ok("revoke inventory \"John Roe\""),
        "inventory: John Roe is not auto-accepted any more (an exception to `all`)"
    );
    assert_eq!(rig.elements("except-inventory"), ["john roe"]);
    assert_eq!(rig.tests_of("accept-inventory"), ["$ev.sender.person not in except-inventory"]);
    assert!(!rig.accepts(asked(avatar(john(), "John Roe"), notecard())));
    assert!(rig.accepts(asked(avatar(jane(), "Jane Doe"), notecard())));
    assert_eq!(
        rig.perms_ok("autoaccept inventory \"John Roe\""),
        "inventory: John Roe is auto-accepted"
    );
    assert_eq!(rig.elements("except-inventory"), [] as [String; 0]);
    assert_eq!(rig.tests_of("accept-inventory"), [] as [String; 0]);
    assert_eq!(rig.rule(Kind::Inventory), "inventory: all");
}

#[test]
fn one_object_of_a_listed_owner() {
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim \"Jane Doe\"");
    let ball_text = ball().to_string();
    rig.perms_ok("autoaccept anim all");
    rig.perms_ok(&format!("revoke anim {ball_text}"));
    rig.perms_ok("revoke anim all");
    rig.perms_ok("autoaccept anim \"Jane Doe\"");
    assert_eq!(rig.rule(Kind::Anim), format!("anim: Jane Doe except {ball_text}"));
    for handler in ["accept-anim", "accept-anim:object"] {
        let tests = rig.tests_of(handler);
        assert!(
            tests.contains(&"$ev.sender not in except-anim-objects".to_string()),
            "{handler}: {tests:?}"
        );
    }
    assert!(!rig.accepts(asked(object(ball(), janes()), script(ball(), ANIM))));
    assert!(rig.accepts(asked(object(other_ball(), janes()), script(other_ball(), ANIM))));
}

#[test]
fn an_exception_under_a_script_permission_from_everyone() {
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    rig.perms_ok("revoke anim \"John Roe\"");
    assert_eq!(
        rig.tests_of("accept-script"),
        ["$ev.permissions in accept-script-kinds", "$ev.sender.person not in except-anim"]
    );
    assert!(!rig.accepts(asked(object(ball(), johns()), script(ball(), ANIM))));
    assert!(rig.accepts(asked(object(ball(), janes()), script(ball(), ANIM))));
    // The kind leaves `accept-script-kinds`, and its tests leave
    // `accept-script`; its exceptions stay.
    rig.perms_ok("revoke anim all");
    assert_eq!(rig.tests_of("accept-script"), ["$ev.permissions in accept-script-kinds"]);
    assert_eq!(rig.rule(Kind::Anim), "anim: none except John Roe");
}

// ------------------------------- perms autoaccept and revoke commands

#[test]
fn perms_commands_change_the_rules_and_warn_when_nothing_changes() {
    let mut rig = Rig::new();
    // Adding an object and an avatar: one line for each.
    assert_eq!(
        rig.perms_ok(&format!("autoaccept inventory {OBJECT} Avatar1")),
        format!("inventory: {OBJECT} is auto-accepted\ninventory: Avatar1 is auto-accepted")
    );
    assert_eq!(rig.rule(Kind::Inventory), format!("inventory: {OBJECT}, Avatar1"));
    // Already in the list: a warning, and still a success.
    assert_eq!(
        rig.perms_ok("autoaccept inventory Avatar1"),
        "warning: Avatar1 was auto-accepted for inventory already"
    );
    assert_eq!(rig.rule(Kind::Inventory), format!("inventory: {OBJECT}, Avatar1"));
    // Revoking one of a list, then what was not auto-accepted, then
    // everything.
    assert_eq!(
        rig.perms_ok(&format!("revoke inventory {OBJECT}")),
        format!("inventory: {OBJECT} is not auto-accepted any more")
    );
    assert_eq!(
        rig.perms_ok(&format!("revoke inventory {OBJECT}")),
        format!("warning: {OBJECT} was not auto-accepted for inventory already")
    );
    assert_eq!(rig.perms_ok("revoke inventory all"), "inventory: nothing is auto-accepted any more");
    assert_eq!(rig.rule(Kind::Inventory), "inventory: none");
    assert!(!rig.accepts(asked(avatar(jane(), "Avatar1 Resident"), notecard())));
    // Everyone, then revoking under all, which makes an exception, and
    // auto-accepting the exception again.
    assert_eq!(rig.perms_ok("autoaccept anim all"), "anim: everyone is auto-accepted");
    assert_eq!(
        rig.perms_ok("autoaccept anim all"),
        "warning: everyone was auto-accepted for anim already"
    );
    assert_eq!(
        rig.perms_ok(&format!("revoke anim {OBJECT}")),
        format!("anim: {OBJECT} is not auto-accepted any more (an exception to `all`)")
    );
    assert_eq!(
        rig.perms_ok(&format!("revoke anim {OBJECT}")),
        format!("warning: {OBJECT} was not auto-accepted for anim already")
    );
    assert_eq!(rig.rule(Kind::Anim), format!("anim: all except {OBJECT}"));
    let excepted = Uuid::parse_str(OBJECT).unwrap();
    assert!(!rig.accepts(asked(object(excepted, janes()), script(excepted, ANIM))));
    assert!(rig.accepts(asked(object(ball(), janes()), script(ball(), ANIM))));
    assert_eq!(
        rig.perms_ok(&format!("autoaccept anim {OBJECT}")),
        format!("anim: {OBJECT} is auto-accepted")
    );
    assert_eq!(rig.rule(Kind::Anim), "anim: all");
    assert_eq!(rig.perms_ok("revoke anim all"), "anim: nothing is auto-accepted any more");
    assert_eq!(
        rig.perms_ok("revoke anim all"),
        "warning: nothing was auto-accepted for anim already"
    );
    // The short form writes no line of its own for them: the bot writes
    // those of the operator's commands.
    let log = rig.log();
    assert!(log.iter().all(|line| line.starts_with("handler accept-")), "{log:?}");
}

#[test]
fn malformed_perms_commands_change_nothing() {
    let mut rig = Rig::new();
    let unknown = rig.perms_err("autoaccept money all");
    assert!(
        unknown.contains("`money` is no kind of request") && unknown.contains("`tp`, `inventory`"),
        "{unknown}"
    );
    assert!(rig.perms_err("autoaccept anim all Avatar1").contains("`all` stands alone"));
    assert!(rig.perms_err("revoke anim Avatar1 All").contains("`all` stands alone"));
    // One bad name: the good one before it is not added either.
    assert!(rig
        .perms_err("autoaccept anim Avatar1 \"Jane van Doe\"")
        .contains("neither a UUID nor"));
    rig.perms_err("autoaccept anim");
    assert_eq!(rig.status(), printed(&Rules::default()));
    assert_eq!(rig.ok("list"), "there are no handlers");
    assert_eq!(rig.list_ok(""), "there are no lists");
}

#[test]
fn a_name_that_is_taken_makes_nothing() {
    let mut rig = Rig::new();
    rig.list_ok("accept-tp type string");
    rig.list_ok("accept-tp add hello");
    let error = rig.perms_err("autoaccept tp \"Jane Doe\"");
    assert!(
        error.contains("the list `accept-tp`") && error.contains("`string`") && error.contains("`Avatar`"),
        "{error}"
    );
    assert_eq!(rig.ok("list"), "there are no handlers");
    assert_eq!(rig.list_ok(""), "accept-tp\tstring\t1");
    // A handler of the operator's for another event: its own error, and
    // the list the command made is gone again.
    let mut rig = Rig::new();
    rig.set(&["accept-tp event teleport", "accept-tp action im $me hello"]);
    let error = rig.perms_err("autoaccept tp \"Jane Doe\"");
    assert!(error.starts_with("test 1 of `accept-tp`: `$ev.sender.person`"), "{error}");
    assert_eq!(rig.ok("list"), "accept-tp\tteleport\tdisabled");
    assert_eq!(rig.tests_of("accept-tp"), [] as [String; 0]);
    assert_eq!(rig.list_ok(""), "there are no lists");
    assert_eq!(rig.rule(Kind::Tp), "tp: none");
}

#[test]
fn from_everyone_to_a_list() {
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept tp all");
    assert_eq!(rig.tests_of("accept-tp"), [] as [String; 0]);
    rig.perms_ok("revoke tp all");
    rig.perms_ok("autoaccept tp \"Jane Doe\"");
    assert_eq!(rig.tests_of("accept-tp"), ["$ev.sender.person in accept-tp"]);
    assert_eq!(rig.elements("accept-tp"), ["jane doe"]);
}

#[test]
fn a_further_test_stays() {
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept tp \"Jane Doe\"");
    rig.set(&["accept-tp disable", "accept-tp filter add $ev.sender in $friends"]);
    rig.perms_ok("autoaccept tp \"John Roe\"");
    assert_eq!(
        rig.tests_of("accept-tp"),
        ["$ev.sender.person in accept-tp", "$ev.sender in $friends"]
    );
    assert_eq!(rig.state("accept-tp"), "enabled");
    assert_eq!(rig.elements("accept-tp"), ["jane doe", "john roe"]);
    // Only while he is a friend.
    rig.sight.friends = Some(Vec::new());
    assert!(!rig.accepts(asked(avatar(john(), "John Roe"), tp())));
    rig.sight.friends = Some(vec![john()]);
    assert!(rig.accepts(asked(avatar(john(), "John Roe"), tp())));
    // A rule of `all` takes its own test away, and leaves the other.
    rig.perms_ok("autoaccept tp all");
    assert_eq!(rig.tests_of("accept-tp"), ["$ev.sender in $friends"]);
}

#[test]
fn deleted_and_made_again() {
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept tp \"John Roe\"");
    rig.ok("accept-tp delete");
    assert_eq!(rig.rule(Kind::Tp), "tp: John Roe (off: accept-tp)");
    rig.perms_ok("autoaccept tp \"Jane Doe\"");
    assert_eq!(rig.ok("list"), "accept-tp\trequest:tp\tenabled");
    assert_eq!(rig.tests_of("accept-tp"), ["$ev.sender.person in accept-tp"]);
    assert_eq!(rig.elements("accept-tp"), ["john roe", "jane doe"]);
    assert_eq!(rig.rule(Kind::Tp), "tp: John Roe, Jane Doe");
}

#[test]
fn a_command_enables_the_kinds_handlers() {
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept tp \"Jane Doe\"");
    rig.ok("accept-tp disable");
    assert_eq!(rig.rule(Kind::Tp), "tp: Jane Doe (off: accept-tp)");
    assert!(rig.perms_ok("autoaccept tp \"Jane Doe\"").starts_with("warning:"));
    assert_eq!(rig.state("accept-tp"), "enabled");
    assert_eq!(rig.rule(Kind::Tp), "tp: Jane Doe");
}

// --------------------------------------------------------- perms status

#[test]
fn the_status_of_rules_written_by_the_short_form_is_that_of_the_rules() {
    let ball_text = ball().to_string();
    let realms_text = realms().to_string();
    let all = [
        rules(
            &[(Kind::Tp, &["Jane Doe", "sitbot"]), (Kind::Inventory, &[OBJECT, "Ann Poe"])],
            &[Kind::Anim, Kind::Friend],
            &[(Kind::Anim, &[&ball_text, "John Roe"]), (Kind::Friend, &["John Roe"])],
        ),
        rules(
            &[(Kind::Experience, &[&realms_text, "Jane Doe"]), (Kind::Group, &[OBJECT])],
            &[Kind::Camera, Kind::TpRequest],
            &[(Kind::Group, &["John Roe"]), (Kind::Attach, &[&ball_text])],
        ),
        rules(&[], &Kind::ALL, &[]),
        Rules::default(),
    ];
    for rules in all {
        let mut rig = configured(rules.clone());
        assert_eq!(rig.status(), printed(&rules));
        // And by commands, one entry at a time.
        let mut rig = Rig::new();
        for kind in Kind::ALL {
            match rules.rule(kind) {
                Rule::All => drop(rig.perms_ok(&format!("autoaccept {kind} all"))),
                Rule::List(entries) => {
                    for entry in entries {
                        rig.perms_ok(&format!("autoaccept {kind} \"{entry}\""));
                    }
                }
            }
            if !rules.exceptions(kind).is_empty() {
                let rule = rules.rule(kind).clone();
                rig.perms_ok(&format!("autoaccept {kind} all"));
                for entry in rules.exceptions(kind) {
                    rig.perms_ok(&format!("revoke {kind} \"{entry}\""));
                }
                if let Rule::List(entries) = rule {
                    rig.perms_ok(&format!("revoke {kind} all"));
                    for entry in entries {
                        rig.perms_ok(&format!("autoaccept {kind} \"{entry}\""));
                    }
                }
            }
        }
        assert_eq!(rig.status(), printed(&rules));
    }
}

#[test]
fn rules_from_the_config() {
    let mut rig = configured(rules(&[(Kind::Tp, &["Jane Doe"])], &[Kind::Anim], &[(Kind::Anim, &[OBJECT])]));
    assert_eq!(
        rig.status(),
        [
            "tp: Jane Doe",
            "inventory: none",
            &format!("anim: all except {OBJECT}"),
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
fn a_uuid_in_three_lists_is_printed_once() {
    let mut rig = Rig::new();
    rig.perms_ok(&format!("autoaccept experience {OBJECT}"));
    rig.perms_ok("autoaccept experience all");
    rig.perms_ok(&format!("revoke experience {OBJECT}"));
    for list in ["except-experience", "except-experience-objects", "except-experience-ids"] {
        assert_eq!(rig.elements(list), [OBJECT], "{list}");
    }
    assert_eq!(rig.rule(Kind::Experience), format!("experience: all except {OBJECT}"));
}

#[test]
fn a_handler_switched_off() {
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept tp \"Jane Doe\"");
    rig.ok("accept-tp disable");
    assert_eq!(rig.rule(Kind::Tp), "tp: Jane Doe (off: accept-tp)");
    assert!(!rig.accepts(asked(avatar(jane(), "Jane Doe"), tp())));
    // A dependent handler that is needed and off.
    rig.perms_ok(&format!("autoaccept anim {OBJECT}"));
    rig.ok("accept-anim:object disable");
    assert_eq!(rig.rule(Kind::Anim), format!("anim: {OBJECT} (off: accept-anim:object)"));
    rig.ok("accept-anim disable");
    assert_eq!(
        rig.rule(Kind::Anim),
        format!("anim: {OBJECT} (off: accept-anim, accept-anim:object)")
    );
    // Everyone from a script permission needs `accept-script` alone.
    rig.perms_ok("autoaccept camera all");
    rig.ok("accept-script disable");
    assert_eq!(rig.rule(Kind::Camera), "camera: all (off: accept-script)");
}

#[test]
fn a_list_changed_by_hand() {
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept tp \"Jane Doe\"");
    rig.list_ok("accept-tp add \"John Roe\"");
    assert_eq!(rig.rule(Kind::Tp), "tp: Jane Doe, John Roe");
    assert!(rig.accepts(asked(avatar(john(), "John Roe"), tp())));
}

// --------------------------------------------------- the config's rules

#[test]
fn rules_of_the_config_are_set_up_with_the_handlers() {
    let config = Config {
        perms: rules(&[(Kind::Tp, &["Jane Doe"])], &[], &[]),
        ..russel_core::config::testing::full()
    };
    let mut handlers = Handlers::from_config(&config);
    let answer = handlers.command(HandlerRequest::List, Instant::now()).unwrap();
    assert_eq!(answer, "accept-tp\trequest:tp\tenabled");
    assert_eq!(
        handlers.take_log(),
        ["the config's rule for tp made the list accept-tp, the handler accept-tp"]
    );
}

#[test]
fn an_exception_of_the_config_under_a_list() {
    let mut rig = configured(rules(&[(Kind::Anim, &["Jane Doe"])], &[], &[(Kind::Anim, &[OBJECT])]));
    assert_eq!(rig.rule(Kind::Anim), format!("anim: Jane Doe except {OBJECT}"));
    let excepted = Uuid::parse_str(OBJECT).unwrap();
    assert!(!rig.accepts(asked(object(excepted, janes()), script(excepted, ANIM))));
    assert!(rig.accepts(asked(object(ball(), janes()), script(ball(), ANIM))));
}

#[test]
fn a_config_without_a_perms_table_makes_nothing() {
    let config = russel_core::config::testing::full();
    assert_eq!(config.perms, Rules::default());
    let mut handlers = Handlers::from_config(&config);
    let answer = handlers.command(HandlerRequest::List, Instant::now()).unwrap();
    assert_eq!(answer, "there are no handlers");
    assert_eq!(handlers.list_command(ListRequest::All), Ok("there are no lists".to_string()));
}

// ------------------------------------- the handlers held to the measure

/// Sets these rules up by commands, as an operator would type them.
fn by_commands(rules: &Rules) -> Rig {
    let mut rig = Rig::new();
    for kind in Kind::ALL {
        if !rules.exceptions(kind).is_empty() {
            rig.perms_ok(&format!("autoaccept {kind} all"));
            for entry in rules.exceptions(kind) {
                rig.perms_ok(&format!("revoke {kind} \"{entry}\""));
            }
            rig.perms_ok(&format!("revoke {kind} all"));
        }
        match rules.rule(kind) {
            Rule::All => drop(rig.perms_ok(&format!("autoaccept {kind} all"))),
            Rule::List(entries) => {
                for entry in entries {
                    rig.perms_ok(&format!("autoaccept {kind} \"{entry}\""));
                }
            }
        }
    }
    rig
}

#[test]
fn the_handlers_accept_nothing_the_rules_refused_and_less_only_where_a_requirement_says() {
    for case in table() {
        for (how, mut rig) in [("config", configured(case.rules.clone())), ("commands", by_commands(&case.rules))] {
            assert_eq!(rig.status(), printed(&case.rules), "{}: {how}", case.name);
            let answers = rig.decide(case.request.clone(), &case.granted);
            let accepted = !answers.is_empty();
            let name = case.name;
            let covered = accepted_by_rules(&case.rules, &carried(1, &case.request, &case.granted));
            match (covered, accepted) {
                (false, true) => panic!("{name} ({how}): the handlers accepted what the rules refused: {answers:?}"),
                (true, false) => assert!(case.less.is_some(), "{name} ({how}): waits, and no requirement says so"),
                (true, true) => assert!(case.less.is_none(), "{name} ({how}): accepted, and marked as waiting"),
                (false, false) => {}
            }
        }
    }
}

#[test]
fn the_handlers_of_upgrading_accept_what_waits_now() {
    let janes_both = || asked(object(ball(), janes()), script(ball(), ANIM | CONTROLS));
    // Several permissions, one of them from a list.
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    rig.perms_ok("autoaccept controls \"Jane Doe\"");
    assert!(!rig.accepts(janes_both()));
    rig.list_ok("dance type RequestKind");
    rig.list_ok("dance add anim controls");
    rig.set(&[
        "janes-dances event request:script",
        "janes-dances filter add $ev.permissions in dance",
        "janes-dances filter add $ev.sender.person in accept-controls",
        "janes-dances action accept $ev",
        "janes-dances enable",
    ]);
    assert_eq!(rig.decide(janes_both(), &[]), [pair("janes-dances", "accept anim #2")]);
    // Another permission beside those RLV grants.
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    assert!(rig.decide(janes_both(), &[Kind::Controls]).is_empty());
    rig.list_ok("worn type RequestKind");
    rig.list_ok("worn add anim attach controls");
    rig.set(&[
        "rlv-anim event request:script",
        "rlv-anim filter add $ev.permissions in worn",
        "rlv-anim filter add $ev.granted contains controls",
        "rlv-anim action accept $ev",
        "rlv-anim enable",
    ]);
    assert_eq!(rig.decide(janes_both(), &[Kind::Controls]), [pair("rlv-anim", "accept anim #2")]);
    assert!(rig.decide(janes_both(), &[]).is_empty(), "without RLV it waits");
    // Excepted for another permission.
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    rig.perms_ok("autoaccept controls all");
    rig.perms_ok("revoke controls \"John Roe\"");
    let johns_anim = || asked(object(ball(), johns()), script(ball(), ANIM));
    assert!(!rig.accepts(johns_anim()));
    rig.set(&[
        "anim-only event request:script",
        "anim-only filter add $ev.kind == anim",
        "anim-only action accept $ev",
        "anim-only enable",
    ]);
    assert_eq!(rig.decide(johns_anim(), &[]), [pair("anim-only", "accept anim #2")]);
    // A group's object once an avatar is excepted.
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    rig.perms_ok("revoke anim \"John Roe\"");
    let deeded = || asked(object(ball(), group_owned()), script(ball(), ANIM));
    assert!(!rig.accepts(deeded()));
    rig.list_ok("deeded type Object");
    rig.list_ok(&format!("deeded add {}", ball()));
    rig.set(&[
        "deeded event request:script",
        "deeded filter add $ev.sender in deeded",
        "deeded action accept $ev",
        "deeded enable",
    ]);
    assert_eq!(rig.decide(deeded(), &[]), [pair("deeded", "accept anim #2")]);
    // An inviter the grid did not find.
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept group \"Jane Doe\"");
    let unfound = || invitation("Jane Doe", None, Some("Builders"), 0);
    assert!(!rig.accepts(unfound()));
    rig.set(&[
        "clubs event request:group",
        "clubs filter add $ev.fee == 0",
        "clubs filter add $ev.inviter_name == \"Jane Doe\"",
        "clubs action accept $ev",
        "clubs enable",
    ]);
    let answers = rig.decide(unfound(), &[]);
    assert_eq!(answers.len(), 1, "{answers:?}");
    assert_eq!(answers[0].0, "clubs");
    // The rate limit raised.
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    assert_eq!(
        rig.ok("accept-script rate limit 200"),
        "handler accept-script: rate limit 200 in 1m"
    );
}
