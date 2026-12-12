//! The `perms` commands as a short form over handlers and lists: what
//! they make and change, how `perms status` reads it back, the rules of
//! the config, and the handlers they make held against the measure of
//! the rules as they were.

use super::measure::{accepted_by_rules, carried, covers, group_owned, invitation, jane, john};
use super::measure::{asked, avatar, ball, janes, johns, notecard, object, other_ball, realms, script, table, tp, ANIM, ATTACH, CONTROLS};
use super::*;
use russel_core::config::testing::rules;
use russel_core::perms::{Kind, Rule, Rules};

const OBJECT: &str = "01234567-9abc-defe-dcba-987654321000";

/// The conditions of the `if` blocks of `accept-script` for a script
/// permission whose rule is a list, with no exception.
const SCRIPT_ANIM: &str = "$ev.permissions contains anim and ( $ev.sender.person in $params.anim_avatars or \
                           $ev.sender in $params.anim_objects )";
const SCRIPT_ATTACH: &str = "$ev.permissions contains attach and ( $ev.sender.person in $params.attach_avatars or \
                             $ev.sender in $params.attach_objects )";
const SCRIPT_CONTROLS: &str = "$ev.permissions contains controls and ( $ev.sender.person in $params.controls_avatars or \
                               $ev.sender in $params.controls_objects )";
const SCRIPT_CAMERA: &str = "$ev.permissions contains camera and ( $ev.sender.person in $params.camera_avatars or \
                             $ev.sender in $params.camera_objects )";

/// The action of `accept-script` after the four `if` blocks.
const SCRIPT_TAIL: &str = "  if $locals.grant is empty\n    return\n  end if\n  for kind in $ev.granted\n    \
                           local grant add $locals.kind\n  end for\n  accept $ev $locals.grant";

impl Rig {
    /// Carries out `perms LINE`, split as the startup script splits it.
    fn perms(&mut self, line: &str) -> Result<String, String> {
        let args = split(&format!("perms {line}")).unwrap();
        let globals = self.global_ok("");
        let answer = match Request::decode(request_line(&args).as_bytes())? {
            Request::Perms(request) => self.handlers.perms(&request).expect("the handlers answer it"),
            other => panic!("{line}: not a perms command: {other:?}"),
        };
        // No `perms` command makes or changes a global, whether it was
        // carried out or refused: where the test made none, there are none.
        assert_eq!(self.global_ok(""), globals, "perms {line}");
        answer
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

    /// The parameters of a handler, as `handler NAME param` lists them:
    /// the name, the type and how many elements each holds.
    fn params_of(&mut self, name: &str) -> Vec<String> {
        let listed = self.ok(&format!("{name} param"));
        listed.lines().filter(|line| line.contains('\t')).map(str::to_string).collect()
    }

    /// That no `perms` command made a global.
    fn no_globals(&mut self) {
        assert_eq!(self.global_ok(""), "there are no globals");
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

    /// The conditions of the `if` blocks of `accept-script` for the four
    /// script permissions, in their order.
    fn conditions(&mut self) -> Vec<String> {
        let shown = self.ok("accept-script show");
        let opening = shown.lines().filter_map(|line| line.strip_prefix("  if $ev.permissions contains "));
        opening.map(|rest| format!("$ev.permissions contains {rest}")).collect()
    }

    /// What `accept-script` granted of a request: the kinds its `accept`
    /// named, joined; none where nothing accepted it.
    fn grants(&mut self, request: perms::Request, granted: &[Kind]) -> Vec<String> {
        let answers = self.decide(request, granted);
        answers
            .into_iter()
            .map(|(_, line)| line.split(' ').skip(3).collect::<Vec<_>>().join(" "))
            .collect()
    }

    /// The elements of a set of a handler, as `handler NAME param PARAM
    /// show` gives them.
    fn elements(&mut self, name: &str, param: &str) -> Vec<String> {
        let shown = self.ok(&format!("{name} param {param} show"));
        shown.lines().skip(1).map(str::to_string).collect()
    }

    /// The type of a parameter, as `handler NAME param PARAM show` gives
    /// it.
    fn param_type(&mut self, name: &str, param: &str) -> String {
        let shown = self.ok(&format!("{name} param {param} show"));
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
        "handler accept-tp: enabled\nevent: request:tp\nparameters:\n  avatars (set<Avatar>) = jane doe\n  \
         except_avatars (set<Avatar>): empty\nfilter:\n  1. $ev.sender.person in $params.avatars\n\
         pause: 0, key: none, running: 0\nrate limit: 50 in 1m\naction:\n  accept $ev"
    );
    assert_eq!(rig.ok("accept-tp param avatars show"), "avatars\tset<Avatar>\t1\njane doe");
    // Scenario "The parameters of a rule's handler".
    assert_eq!(
        rig.params_of("accept-tp"),
        ["avatars\tset<Avatar>\t1", "except_avatars\tset<Avatar>\t0"]
    );
    rig.no_globals();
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
    assert_eq!(rig.elements("accept-inventory", "avatars"), [] as [String; 0]);
}

#[test]
fn a_uuid_in_every_list() {
    let mut rig = Rig::new();
    rig.perms_ok(&format!("autoaccept experience {OBJECT}"));
    for (param, ty) in [
        ("avatars", "set<Avatar>"),
        ("objects", "set<Object>"),
        ("experiences", "set<Experience>"),
    ] {
        assert_eq!(rig.param_type("accept-experience", param), ty);
        assert_eq!(rig.elements("accept-experience", param), [OBJECT], "{param}");
    }
    // One handler, with the expression that names the three lists.
    assert_eq!(rig.ok("list"), "accept-experience\trequest:experience\tenabled");
    assert_eq!(
        rig.tests_of("accept-experience"),
        ["$ev.sender.person in $params.avatars or $ev.sender in $params.objects or \
          $ev.experience in $params.experiences"]
    );
    // A name goes into the list of avatars alone, and the UUID is one
    // entry however many lists hold it.
    rig.perms_ok("autoaccept experience \"Jane Doe\"");
    assert_eq!(rig.elements("accept-experience", "objects"), [OBJECT]);
    assert_eq!(rig.rule(Kind::Experience), format!("experience: {OBJECT}, Jane Doe"));
    // The object, the experience and the owner each match.
    let realms_ball = |owner| asked(object(ball(), owner), super::measure::experience(ball(), None));
    let object_id = Uuid::parse_str(OBJECT).unwrap();
    assert!(rig.accepts(asked(object(object_id, johns()), super::measure::experience(object_id, None))));
    assert!(rig.accepts(realms_ball(janes())));
    assert!(!rig.accepts(realms_ball(johns())));
}

#[test]
fn the_handlers_of_every_kind_have_their_events_and_fixed_tests() {
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim \"Jane Doe\"");
    rig.perms_ok(&format!("autoaccept group {OBJECT}"));
    let listed = rig.ok("list");
    assert_eq!(
        listed,
        "accept-script\trequest:script\tenabled\n\
         accept-group\trequest:group\tenabled"
    );
    assert_eq!(rig.conditions()[0], SCRIPT_ANIM);
    assert_eq!(
        rig.tests_of("accept-group"),
        [
            "$ev.fee == 0",
            "$ev.sender.person in $params.avatars or $ev.group in $params.groups"
        ]
    );
    assert_eq!(rig.param_type("accept-script", "anim_objects"), "set<Object>");
    assert_eq!(rig.param_type("accept-group", "groups"), "set<Group>");
    // A name is in the list of avatars alone.
    assert_eq!(rig.elements("accept-script", "anim_objects"), [] as [String; 0]);
}

#[test]
fn the_sender_or_the_group() {
    // Scenario "The sender or the group" of "Auto-accept rules".
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept group \"Jane Doe\"");
    assert_eq!(
        rig.tests_of("accept-group"),
        [
            "$ev.fee == 0",
            "$ev.sender.person in $params.avatars or $ev.group in $params.groups"
        ]
    );
    assert!(!rig.ok("list").contains("accept-group:group"));
    // Jane Doe's invitation, and one into a listed group from John Roe.
    assert!(rig.accepts(invitation("Jane Doe", Some(jane()), Some("Builders"), 0)));
    assert!(!rig.accepts(invitation("John Roe", Some(john()), Some("Builders"), 0)));
    rig.perms_ok(&format!("autoaccept group {}", super::measure::builders()));
    assert!(rig.accepts(invitation("John Roe", Some(john()), Some("Builders"), 0)));
    assert!(!rig.accepts(invitation("Jane Doe", Some(jane()), Some("Builders"), 250)));
}

#[test]
fn no_dependent_handler_after_a_rule_of_every_sort() {
    let mut rig = Rig::new();
    for kind in Kind::ALL {
        rig.perms_ok(&format!("autoaccept {kind} \"Jane Doe\" {OBJECT}"));
        rig.perms_ok(&format!("revoke {kind} {OBJECT}"));
        rig.perms_ok(&format!("autoaccept {kind} all"));
        rig.perms_ok(&format!("revoke {kind} \"John Roe\" {OBJECT}"));
        rig.perms_ok(&format!("revoke {kind} all"));
    }
    let listed = rig.ok("list");
    let names: Vec<&str> = listed.lines().map(|line| line.split('\t').next().unwrap()).collect();
    assert!(!names.iter().any(|name| name.contains(':')), "{listed}");
    assert_eq!(
        names,
        [
            "accept-tp",
            "accept-inventory",
            "accept-script",
            "accept-group",
            "accept-tprequest",
            "accept-friend",
            "accept-experience"
        ]
    );
    rig.no_globals();
}

#[test]
fn no_rule_no_handler() {
    let mut rig = configured(Rules::default());
    assert_eq!(rig.ok("list"), "there are no handlers");
    rig.no_globals();
    // A command that changes nothing makes nothing either.
    assert!(rig.perms_ok("revoke tp all").starts_with("warning:"));
    assert!(rig.perms_ok("revoke anim \"Jane Doe\"").starts_with("warning:"));
    assert_eq!(rig.ok("list"), "there are no handlers");
    rig.no_globals();
}

// ------------------------------- script requests for several permissions

#[test]
fn the_script_permissions_share_one_handler() {
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    assert_eq!(rig.ok("list"), "accept-script\trequest:script\tenabled");
    // No entry in the filter; a condition on the sets for each of the
    // other three, and the eight lists of entries, empty.
    assert_eq!(rig.tests_of("accept-script"), [] as [String; 0]);
    let anim = "$ev.permissions contains anim";
    assert_eq!(rig.conditions(), [anim, SCRIPT_ATTACH, SCRIPT_CONTROLS, SCRIPT_CAMERA]);
    for kind in ["anim", "attach", "controls", "camera"] {
        assert_eq!(rig.elements("accept-script", &format!("{kind}_avatars")), [] as [String; 0]);
        assert_eq!(rig.param_type("accept-script", &format!("{kind}_objects")), "set<Object>");
    }
    rig.no_globals();
    rig.perms_ok("autoaccept controls all");
    let controls = "$ev.permissions contains controls";
    assert_eq!(rig.conditions(), [anim, SCRIPT_ATTACH, controls, SCRIPT_CAMERA]);
    // Both from everyone, then one alone; with another, what is covered.
    assert_eq!(
        rig.grants(asked(object(ball(), janes()), script(ball(), ANIM | CONTROLS)), &[]),
        ["anim controls"]
    );
    assert_eq!(rig.grants(asked(object(ball(), janes()), script(ball(), ANIM)), &[]), ["anim"]);
    assert_eq!(
        rig.grants(asked(object(ball(), janes()), script(ball(), ANIM | ATTACH)), &[]),
        ["anim"]
    );
    // Back to a list: `anim` has its entry again, `controls` has none.
    assert_eq!(rig.perms_ok("revoke anim all"), "anim: nothing is auto-accepted any more");
    assert_eq!(rig.conditions(), [SCRIPT_ANIM, SCRIPT_ATTACH, controls, SCRIPT_CAMERA]);
    assert_eq!(rig.rule(Kind::Anim), "anim: none");
    assert_eq!(rig.rule(Kind::Controls), "controls: all");
    // The last one leaves, and the handler stays.
    rig.perms_ok("revoke controls all");
    assert_eq!(rig.conditions(), [SCRIPT_ANIM, SCRIPT_ATTACH, SCRIPT_CONTROLS, SCRIPT_CAMERA]);
    assert_eq!(rig.ok("list"), "accept-script\trequest:script\tenabled");
    assert!(!rig.accepts(asked(object(ball(), janes()), script(ball(), CONTROLS))));
}

#[test]
fn the_names_that_are_no_longer_made() {
    // "Upgrading": a line that names one of them fails as for any
    // handler or list that does not exist.
    let mut rig = Rig::new();
    for kind in Kind::ALL {
        rig.perms_ok(&format!("autoaccept {kind} all"));
        rig.perms_ok(&format!("revoke {kind} {OBJECT}"));
    }
    for name in [
        "accept-anim",
        "accept-attach",
        "accept-controls",
        "accept-camera",
        "accept-anim:object",
        "accept-group:group",
        "accept-experience:experience",
    ] {
        let reason = rig.err(&format!("{name} rate limit 200"));
        assert_eq!(
            reason,
            format!("there is no handler `{name}`; `handler {name} event EVENT` makes one")
        );
    }
    rig.no_globals();
    // A global of the old name is made as any global is, and no rule
    // reads it.
    let mut rig = Rig::new();
    rig.global_ok("accept_script_kinds type set<RequestKind>");
    rig.global_ok("accept_script_kinds add anim");
    assert_eq!(rig.rule(Kind::Anim), "anim: none");
    assert_eq!(rig.ok("list"), "there are no handlers");
}

#[test]
fn back_to_a_list() {
    // Scenario "Back to a list" of "Script requests for several
    // permissions".
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    assert_eq!(rig.conditions()[0], "$ev.permissions contains anim");
    rig.perms_ok("revoke anim all");
    assert_eq!(rig.conditions()[0], SCRIPT_ANIM);
    assert_eq!(rig.rule(Kind::Anim), "anim: none");
}

#[test]
fn the_handler_as_it_is_shown() {
    // Scenario "The handler as it is shown" of "Script requests for
    // several permissions".
    let mut rig = configured(Rules::default());
    assert_eq!(rig.perms_ok("autoaccept anim \"Jane Doe\""), "anim: Jane Doe is auto-accepted");
    let listed = rig.ok("list");
    assert_eq!(listed, "accept-script\trequest:script\tenabled");
    assert_eq!(rig.tests_of("accept-script"), [] as [String; 0]);
    assert_eq!(rig.conditions(), [SCRIPT_ANIM, SCRIPT_ATTACH, SCRIPT_CONTROLS, SCRIPT_CAMERA]);
    assert_eq!(rig.elements("accept-script", "anim_avatars"), ["jane doe"]);
    // As the README shows it: every set of every permission, in order.
    let mut params = String::new();
    for kind in ["anim", "attach", "controls", "camera"] {
        for (set, ty) in [
            ("avatars", "Avatar"),
            ("except_avatars", "Avatar"),
            ("objects", "Object"),
            ("except_objects", "Object"),
        ] {
            let value = if (kind, set) == ("anim", "avatars") {
                " = jane doe"
            } else {
                ": empty"
            };
            params.push_str(&format!("\n  {kind}_{set} (set<{ty}>){value}"));
        }
    }
    assert_eq!(
        rig.ok("accept-script show"),
        format!(
            "handler accept-script: enabled\nevent: request:script\nparameters:{params}\nfilter: none\npause: 0, key: \
             none, running: 0\nrate limit: 50 in 1m\naction:\n  local grant type set<RequestKind>\n{}\n{SCRIPT_TAIL}",
            [SCRIPT_ANIM, SCRIPT_ATTACH, SCRIPT_CONTROLS, SCRIPT_CAMERA]
                .iter()
                .zip(["anim", "attach", "controls", "camera"])
                .map(|(condition, kind)| format!("  if {condition}\n    local grant add {kind}\n  end if"))
                .collect::<Vec<_>>()
                .join("\n")
        )
    );
}

#[test]
fn each_script_rule_is_read_back_whatever_the_others_are() {
    let ball_text = ball().to_string();
    // The shapes a script permission's rule can have, by commands.
    let shapes: [(&str, &[&str], String); 4] = [
        ("none", &[], "none".to_string()),
        ("all", &["autoaccept KIND all"], "all".to_string()),
        ("a list", &["autoaccept KIND \"Jane Doe\" BALL"], format!("Jane Doe, {ball_text}")),
        (
            "all with exceptions",
            &["autoaccept KIND all", "revoke KIND \"John Roe\" BALL"],
            format!("all except John Roe, {ball_text}"),
        ),
    ];
    let permissions = [Kind::Anim, Kind::Attach, Kind::Controls, Kind::Camera];
    // Every permission in every shape, the others in every other shape
    // in turn.
    for (index, kind) in permissions.into_iter().enumerate() {
        for (name, lines, shown) in &shapes {
            for (other_name, other_lines, other_shown) in &shapes {
                let mut rig = Rig::new();
                let others: Vec<Kind> = permissions.into_iter().filter(|other| *other != kind).collect();
                // The others before and after this one.
                let (before, after) = others.split_at(index.min(others.len()));
                let set = |rig: &mut Rig, kind: Kind, lines: &[&str]| {
                    for line in lines {
                        let line = line.replace("KIND", kind.name()).replace("BALL", &ball_text);
                        rig.perms_ok(&line);
                    }
                };
                for other in before {
                    set(&mut rig, *other, other_lines);
                }
                set(&mut rig, kind, lines);
                for other in after {
                    set(&mut rig, *other, other_lines);
                }
                assert_eq!(rig.rule(kind), format!("{kind}: {shown}"), "{kind} {name}, the others {other_name}");
                for other in &others {
                    assert_eq!(
                        rig.rule(*other),
                        format!("{other}: {other_shown}"),
                        "{other} {other_name}, {kind} {name}"
                    );
                }
            }
        }
    }
}

#[test]
fn several_permissions_each_by_its_rule() {
    // Scenarios "Both from everyone", "One of them from a list", "Both
    // from lists" and "On one list and not on the other" of "Script
    // requests for several permissions".
    let both = |owner| asked(object(ball(), owner), script(ball(), ANIM | CONTROLS));
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    rig.perms_ok("autoaccept controls all");
    assert_eq!(rig.grants(both(janes()), &[]), ["anim controls"]);
    // One of them from a list: John Roe's object is granted animations
    // alone.
    rig.perms_ok("revoke controls all");
    rig.perms_ok("autoaccept controls \"Jane Doe\"");
    assert_eq!(
        rig.decide(both(janes()), &[]),
        [pair("accept-script", "accept anim #2 anim controls")]
    );
    assert_eq!(rig.grants(both(johns()), &[]), ["anim"]);
    // Both from lists.
    rig.perms_ok("revoke anim all");
    rig.perms_ok("autoaccept anim \"Jane Doe\"");
    assert_eq!(rig.grants(both(janes()), &[]), ["anim controls"]);
    // On one list and not on the other.
    rig.perms_ok("revoke controls \"Jane Doe\"");
    rig.perms_ok("autoaccept controls \"John Roe\"");
    assert_eq!(rig.grants(both(janes()), &[]), ["anim"]);
    // Scenario "Nothing covered": the request waits whole.
    assert_eq!(
        rig.grants(asked(object(ball(), group_owned()), script(ball(), ANIM | CONTROLS)), &[]),
        [] as [String; 0]
    );
}

#[test]
fn a_permission_rlv_grants() {
    // Scenario "A permission RLV grants" of "Script requests for several
    // permissions".
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    rig.perms_ok("revoke attach all");
    let request = || asked(object(ball(), janes()), script(ball(), ANIM | ATTACH));
    assert_eq!(rig.grants(request(), &[Kind::Attach]), ["anim attach"]);
    // Without RLV, animations alone.
    assert_eq!(rig.grants(request(), &[]), ["anim"]);
    // Scenario "Nothing but what RLV grants": no rule covers the request,
    // and it waits whole.
    rig.perms_ok("revoke anim all");
    assert_eq!(rig.grants(request(), &[Kind::Attach]), [] as [String; 0]);
}

#[test]
fn every_script_request_fires_accept_script() {
    // Scenario "Every script's request fires it" of "The action of
    // accept-script".
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    rig.log();
    assert_eq!(
        rig.grants(asked(object(ball(), janes()), script(ball(), CONTROLS)), &[]),
        [] as [String; 0]
    );
    let lines = rig.log();
    assert!(
        lines.contains(&"handler accept-script: acting on request:script".to_string()),
        "{lines:?}"
    );
}

// ------------------------------------------------ exceptions of a rule

#[test]
fn revoked_under_all_and_auto_accepted_again() {
    // Scenario "Revoked under all" of "Exceptions of a rule".
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept inventory all");
    assert_eq!(
        rig.perms_ok("revoke inventory \"John Roe\""),
        "inventory: John Roe is not auto-accepted any more (an exception to `all`)"
    );
    assert_eq!(rig.elements("accept-inventory", "except_avatars"), ["john roe"]);
    assert_eq!(
        rig.tests_of("accept-inventory"),
        ["$ev.sender.person is null or $ev.sender.person not in $params.except_avatars"]
    );
    assert!(!rig.accepts(asked(avatar(john(), "John Roe"), notecard())));
    assert!(!rig.accepts(asked(super::measure::vendor(johns()), notecard())));
    assert!(rig.accepts(asked(avatar(jane(), "Jane Doe"), notecard())));
    // No avatar behind it: a group's object, and one whose owner the
    // grid has not confirmed.
    assert!(rig.accepts(asked(super::measure::vendor(group_owned()), notecard())));
    let unconfirmed = russel_core::perms::Owner::Unconfirmed("John Roe".to_string());
    assert!(rig.accepts(asked(super::measure::vendor(unconfirmed), notecard())));
    assert_eq!(
        rig.perms_ok("autoaccept inventory \"John Roe\""),
        "inventory: John Roe is auto-accepted"
    );
    assert_eq!(rig.elements("accept-inventory", "except_avatars"), [] as [String; 0]);
    assert_eq!(rig.tests_of("accept-inventory"), [] as [String; 0]);
    assert_eq!(rig.rule(Kind::Inventory), "inventory: all");
}

#[test]
fn an_avatar_that_offers_a_teleport() {
    // Scenario "An avatar that offers a teleport" of "Exceptions of a
    // rule": no object offers one.
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept tp all");
    rig.perms_ok("revoke tp \"John Roe\"");
    assert_eq!(rig.tests_of("accept-tp"), ["$ev.sender.person not in $params.except_avatars"]);
    let handler = rig.handlers.list.iter().find(|handler| handler.name == "accept-tp").unwrap();
    assert!(matches!(handler.filter[..], [super::super::Entry::Test(_)]));
    // Nor an invitation, or a friendship.
    rig.perms_ok("autoaccept group all");
    rig.perms_ok("revoke group \"John Roe\"");
    assert_eq!(
        rig.tests_of("accept-group"),
        ["$ev.fee == 0", "$ev.sender.person not in $params.except_avatars"]
    );
}

#[test]
fn exceptions_of_an_experience() {
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept experience all");
    rig.perms_ok(&format!("revoke experience \"John Roe\" {OBJECT}"));
    assert_eq!(
        rig.tests_of("accept-experience"),
        [
            "$ev.sender.person is null or $ev.sender.person not in $params.except_avatars",
            "$ev.sender not in $params.except_objects",
            "$ev.experience not in $params.except_experiences"
        ]
    );
    // A list that holds nothing has no entry.
    rig.perms_ok(&format!("autoaccept experience {OBJECT}"));
    assert_eq!(
        rig.tests_of("accept-experience"),
        ["$ev.sender.person is null or $ev.sender.person not in $params.except_avatars"]
    );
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
    // Scenario "One object of a listed owner" of "Exceptions of a rule".
    // The UUID is in both sets of exceptions.
    let condition = format!(
        "{SCRIPT_ANIM} and ( $ev.sender.person is null or $ev.sender.person not in $params.anim_except_avatars ) and \
         $ev.sender not in $params.anim_except_objects"
    );
    assert_eq!(rig.conditions()[0], condition);
    assert!(!rig.accepts(asked(object(ball(), janes()), script(ball(), ANIM))));
    assert!(rig.accepts(asked(object(other_ball(), janes()), script(other_ball(), ANIM))));
    // A request that does not ask for animations is no business of the
    // exception: the ball's request for the camera follows that rule.
    rig.perms_ok("autoaccept camera all");
    assert!(rig.accepts(asked(object(ball(), janes()), script(ball(), 0x800))));
}

#[test]
fn an_exception_under_a_script_permission_from_everyone() {
    // Scenario "An exception under a script permission from everyone" of
    // "Exceptions of a rule".
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    rig.perms_ok("revoke anim \"John Roe\"");
    let exception = "( $ev.sender.person is null or $ev.sender.person not in $params.anim_except_avatars )";
    assert_eq!(rig.conditions()[0], format!("$ev.permissions contains anim and {exception}"));
    assert_eq!(rig.tests_of("accept-script"), [] as [String; 0]);
    assert!(!rig.accepts(asked(object(ball(), johns()), script(ball(), ANIM))));
    assert!(rig.accepts(asked(object(ball(), janes()), script(ball(), ANIM))));
    // A group's object is no avatar's, nor one whose owner is not
    // confirmed.
    assert!(rig.accepts(asked(object(ball(), group_owned()), script(ball(), ANIM))));
    let unconfirmed = russel_core::perms::Owner::Unconfirmed("John Roe".to_string());
    assert!(rig.accepts(asked(object(ball(), unconfirmed), script(ball(), ANIM))));
    // The rule goes back to a list: the entry on its lists comes back, and
    // the exceptions stay.
    rig.perms_ok("revoke anim all");
    assert_eq!(rig.conditions()[0], format!("{SCRIPT_ANIM} and {exception}"));
    assert_eq!(rig.rule(Kind::Anim), "anim: none except John Roe");
}

#[test]
fn excepted_for_another_permission() {
    // Scenario "Excepted for another permission" of "Where a rule's
    // handlers accept less".
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    rig.perms_ok("autoaccept controls all");
    rig.perms_ok("revoke controls \"John Roe\"");
    assert!(rig.accepts(asked(object(ball(), johns()), script(ball(), ANIM))));
    assert!(!rig.accepts(asked(object(ball(), johns()), script(ball(), CONTROLS))));
    // Scenario "An exception RLV overrides" of "Exceptions of a rule".
    let both = asked(object(ball(), johns()), script(ball(), ANIM | CONTROLS));
    assert_eq!(rig.grants(both.clone(), &[Kind::Controls]), ["anim controls"]);
    assert_eq!(rig.grants(both, &[]), ["anim"]);
}

#[test]
fn an_owner_that_is_not_confirmed() {
    // Scenario "An owner that is not confirmed" of "Where a rule's
    // handlers accept less".
    let unconfirmed = || {
        asked(
            object(ball(), russel_core::perms::Owner::Unconfirmed("Jane Doe".to_string())),
            script(ball(), ANIM),
        )
    };
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    assert!(rig.accepts(unconfirmed()));
    rig.perms_ok("revoke anim \"John Roe\"");
    assert!(rig.accepts(unconfirmed()));
    // The same for an offer of inventory and an experience.
    for kind in ["inventory", "experience"] {
        rig.perms_ok(&format!("autoaccept {kind} all"));
        rig.perms_ok(&format!("revoke {kind} \"John Roe\""));
    }
    let owner = || russel_core::perms::Owner::Unconfirmed("Jane Doe".to_string());
    assert!(rig.accepts(asked(super::measure::vendor(owner()), notecard())));
    assert!(rig.accepts(asked(object(ball(), owner()), super::measure::experience(ball(), Some("Realms")))));
    // The test "Upgrading" gives keeps them waiting, and a group's object
    // with them; the short form keeps it through its own changes.
    rig.set(&[
        "accept-script disable",
        "accept-script filter add $ev.sender.person is not null",
        "accept-script enable",
    ]);
    assert!(!rig.accepts(unconfirmed()));
    assert!(!rig.accepts(asked(object(ball(), group_owned()), script(ball(), ANIM))));
    assert!(rig.accepts(asked(object(ball(), janes()), script(ball(), ANIM))));
    rig.perms_ok("revoke anim \"Ann Lee\"");
    let tests = rig.tests_of("accept-script");
    assert!(tests.contains(&"$ev.sender.person is not null".to_string()), "{tests:?}");
    assert!(!rig.accepts(unconfirmed()));
}

#[test]
fn an_invitation_keeps_the_plain_test() {
    // Scenario "An invitation keeps the plain test" of "Exceptions of a
    // rule", and "An inviter the bot has not learned" of "Where a rule's
    // handlers accept less".
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept group all");
    rig.perms_ok("revoke group \"John Roe\"");
    let tests = rig.tests_of("accept-group");
    assert_eq!(tests, ["$ev.fee == 0", "$ev.sender.person not in $params.except_avatars"]);
    assert!(!tests.iter().any(|test| test.contains("is null")), "{tests:?}");
    assert!(!rig.accepts(invitation("Jane Doe", None, Some("Builders"), 0)));
    assert!(rig.accepts(invitation("Jane Doe", Some(jane()), Some("Builders"), 0)));
    assert!(!rig.accepts(invitation("John Roe", Some(john()), Some("Builders"), 0)));
    // `tp`, `tprequest` and `friend` keep it too.
    for kind in ["tp", "tprequest", "friend"] {
        rig.perms_ok(&format!("autoaccept {kind} all"));
        rig.perms_ok(&format!("revoke {kind} \"John Roe\""));
        assert_eq!(
            rig.tests_of(&format!("accept-{kind}")),
            ["$ev.sender.person not in $params.except_avatars"]
        );
    }
}

#[test]
fn an_expression_of_the_operators() {
    // Scenario "An expression of the operator's" of "A rule's handler
    // that the operator changes".
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept tp all");
    rig.set(&[
        "accept-tp disable",
        "accept-tp filter expression $ev.sender in $friends or $ev.text contains please",
    ]);
    rig.perms_ok("revoke tp \"John Roe\"");
    assert_eq!(
        rig.tests_of("accept-tp"),
        [
            "$ev.sender in $friends or $ev.text contains please",
            "$ev.sender.person not in $params.except_avatars"
        ]
    );
    assert_eq!(rig.state("accept-tp"), "enabled");
    // Taken away again, it stays.
    rig.perms_ok("autoaccept tp \"John Roe\"");
    assert_eq!(rig.tests_of("accept-tp"), ["$ev.sender in $friends or $ev.text contains please"]);
    assert_eq!(rig.rule(Kind::Tp), "tp: all");
    // An expression of the operator's that names a list of the kind is
    // taken for the short form's: the README says to keep one's own lists
    // for one's own entries.
    rig.set(&[
        "accept-tp disable",
        "accept-tp filter expression $ev.sender in $params.avatars or $ev.text contains please",
    ]);
    assert_eq!(rig.rule(Kind::Tp), "tp: none");
    rig.perms_ok("autoaccept tp all");
    assert_eq!(rig.tests_of("accept-tp"), ["$ev.sender in $friends or $ev.text contains please"]);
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
    rig.no_globals();
}

#[test]
fn a_name_that_is_taken_makes_nothing() {
    let mut rig = Rig::new();
    // Scenario "A name that is taken".
    rig.set(&[
        "accept-tp event request:tp",
        "accept-tp param avatars type string",
        "accept-tp param avatars set hello",
    ]);
    let error = rig.perms_err("autoaccept tp \"Jane Doe\"");
    assert!(
        error.contains("`avatars`") && error.contains("`string`") && error.contains("`set<Avatar>`"),
        "{error}"
    );
    assert_eq!(rig.ok("list"), "accept-tp\trequest:tp\tdisabled");
    assert_eq!(rig.params_of("accept-tp"), ["avatars\tstring\thello"]);
    rig.no_globals();
    // A handler of the operator's for another event: its own error, and
    // the list the command made is gone again.
    let mut rig = Rig::new();
    rig.set(&["accept-tp event teleport", "accept-tp action im $me hello"]);
    let error = rig.perms_err("autoaccept tp \"Jane Doe\"");
    assert!(error.starts_with("test 1 of `accept-tp`: `$ev.sender.person`"), "{error}");
    assert_eq!(rig.ok("list"), "accept-tp\tteleport\tdisabled");
    assert_eq!(rig.tests_of("accept-tp"), [] as [String; 0]);
    rig.no_globals();
    assert_eq!(rig.rule(Kind::Tp), "tp: none");
}

#[test]
fn from_everyone_to_a_list() {
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept tp all");
    assert_eq!(rig.tests_of("accept-tp"), [] as [String; 0]);
    rig.perms_ok("revoke tp all");
    rig.perms_ok("autoaccept tp \"Jane Doe\"");
    assert_eq!(rig.tests_of("accept-tp"), ["$ev.sender.person in $params.avatars"]);
    assert_eq!(rig.elements("accept-tp", "avatars"), ["jane doe"]);
}

#[test]
fn a_further_test_stays() {
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept tp \"Jane Doe\"");
    rig.set(&["accept-tp disable", "accept-tp filter add $ev.sender in $friends"]);
    rig.perms_ok("autoaccept tp \"John Roe\"");
    assert_eq!(
        rig.tests_of("accept-tp"),
        ["$ev.sender.person in $params.avatars", "$ev.sender in $friends"]
    );
    assert_eq!(rig.state("accept-tp"), "enabled");
    assert_eq!(rig.elements("accept-tp", "avatars"), ["jane doe", "john roe"]);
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
    // Scenario "Deleted with its handler" of "Auto-accept rules": the
    // rule went with it.
    assert_eq!(rig.rule(Kind::Tp), "tp: none");
    assert!(!rig.accepts(asked(avatar(john(), "John Roe"), tp())));
    rig.perms_ok("autoaccept tp \"Jane Doe\"");
    assert_eq!(rig.ok("list"), "accept-tp\trequest:tp\tenabled");
    assert_eq!(rig.tests_of("accept-tp"), ["$ev.sender.person in $params.avatars"]);
    assert_eq!(rig.elements("accept-tp", "avatars"), ["jane doe"]);
    assert_eq!(rig.rule(Kind::Tp), "tp: Jane Doe");
    rig.no_globals();
}

#[test]
fn a_parameter_that_is_gone_is_made_again() {
    // Scenario "A parameter that is gone" of "Perms autoaccept and
    // revoke commands".
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept tp all");
    rig.set(&["accept-tp disable", "accept-tp param except_avatars delete"]);
    rig.perms_ok("revoke tp \"John Roe\"");
    assert_eq!(rig.elements("accept-tp", "except_avatars"), ["john roe"]);
    assert_eq!(rig.state("accept-tp"), "enabled");
    assert_eq!(rig.rule(Kind::Tp), "tp: all except John Roe");
    rig.no_globals();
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
fn an_avatar_excepted_is_read_back_for_every_kind() {
    // The entry with `is null` is the short form's own: a rule with an
    // avatar as an exception is read back as it was written, whichever
    // the kind, under `all` and under a list.
    for kind in Kind::ALL {
        for rule in [Rule::All, Rule::List(vec![perms::Entry::parse("Jane Doe").unwrap()])] {
            let mut rules = Rules::default();
            rules.set_rule(kind, rule.clone());
            rules.set_exceptions(kind, vec![perms::Entry::parse("John Roe").unwrap()]);
            let mut rig = configured(rules.clone());
            assert_eq!(rig.status(), printed(&rules), "{kind}: {rule:?}");
            let mut rig = by_commands(&rules);
            assert_eq!(rig.status(), printed(&rules), "{kind}: {rule:?}");
        }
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
    for param in ["except_avatars", "except_objects", "except_experiences"] {
        assert_eq!(rig.elements("accept-experience", param), [OBJECT], "{param}");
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
    // The script permissions need `accept-script`, from a list and from
    // everyone; one with nothing to accept needs nothing.
    rig.perms_ok(&format!("autoaccept anim {OBJECT}"));
    rig.perms_ok("autoaccept camera all");
    rig.ok("accept-script disable");
    assert_eq!(rig.rule(Kind::Anim), format!("anim: {OBJECT} (off: accept-script)"));
    assert_eq!(rig.rule(Kind::Camera), "camera: all (off: accept-script)");
    assert_eq!(rig.rule(Kind::Attach), "attach: none");
}

#[test]
fn the_rate_limit_is_shared_by_the_script_permissions() {
    // Scenarios of "The rate limit of a rule's handlers" that name
    // `accept-script`: one limit for all four permissions.
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    rig.perms_ok("autoaccept camera all");
    rig.ok("accept-script rate limit 2");
    assert!(rig.accepts(asked(object(ball(), janes()), script(ball(), ANIM))));
    assert!(rig.accepts(asked(object(ball(), janes()), script(ball(), 0x800))));
    // The third, of either, finds the handler disabled by its limit.
    assert!(!rig.accepts(asked(object(ball(), janes()), script(ball(), ANIM))));
    assert!(rig.rule(Kind::Anim).ends_with("(off: accept-script)"));
    assert!(rig.rule(Kind::Camera).ends_with("(off: accept-script)"));
    assert_eq!(
        rig.ok("accept-script rate limit 200"),
        "handler accept-script: rate limit 200 in 1m"
    );
}

#[test]
fn a_list_changed_by_hand() {
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept tp \"Jane Doe\"");
    rig.ok("accept-tp param avatars add \"John Roe\"");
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
    assert_eq!(handlers.take_log(), ["the config's rule for tp made the handler accept-tp"]);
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
    assert_eq!(handlers.global_command(GlobalRequest::All), Ok("there are no globals".to_string()));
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
    // Read per permission: what a handler grants of a request, the kinds
    // its `accept` names or the whole request, `covers` holds for each
    // kind of it that RLV does not grant.
    let mut unmarked: Vec<&str> = Vec::new();
    for case in table() {
        for (how, mut rig) in [("config", configured(case.rules.clone())), ("commands", by_commands(&case.rules))] {
            assert_eq!(rig.status(), printed(&case.rules), "{}: {how}", case.name);
            let answers = rig.decide(case.request.clone(), &case.granted);
            let name = case.name;
            let event = carried(1, &case.request, &case.granted);
            let whole = accepted_by_rules(&case.rules, &event);
            let Some((_, line)) = answers.first() else {
                assert!(!whole || case.less.is_some(), "{name} ({how}): waits, and no requirement says so");
                continue;
            };
            let named: Vec<Kind> = line.split(' ').skip(3).filter_map(Kind::parse).collect();
            let granted = match named.is_empty() {
                true => event.kinds.clone(),
                false => named,
            };
            for kind in &granted {
                let covered = case.granted.contains(kind) || covers(&case.rules, *kind, &event);
                assert!(
                    covered,
                    "{name} ({how}): the handlers granted {kind}, which the rules refused: {answers:?}"
                );
            }
            let all = event.kinds.iter().all(|kind| granted.contains(kind));
            match (whole, all) {
                (true, true) => assert!(case.less.is_none(), "{name} ({how}): accepted, and marked as waiting"),
                (true, false) => assert!(case.less.is_some(), "{name} ({how}): granted part, and no requirement says so"),
                (false, _) if case.part.is_none() && !unmarked.contains(&name) => unmarked.push(name),
                (false, _) => {}
            }
        }
    }
    assert_eq!(unmarked, [] as [&str; 0], "granted part, and the table does not mark it");
}

#[test]
fn what_waited_before_is_accepted_by_the_short_form() {
    let janes_both = || asked(object(ball(), janes()), script(ball(), ANIM | CONTROLS));
    // Several permissions, one of them from a list.
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    rig.perms_ok("autoaccept controls \"Jane Doe\"");
    assert_eq!(
        rig.decide(janes_both(), &[]),
        [pair("accept-script", "accept anim #1 anim controls")]
    );
    // Another permission beside those RLV grants.
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    assert_eq!(
        rig.decide(janes_both(), &[Kind::Controls]),
        [pair("accept-script", "accept anim #1 anim controls")]
    );
    assert_eq!(rig.grants(janes_both(), &[]), ["anim"], "without RLV animations alone");
    // A group's object once an avatar is excepted.
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    rig.perms_ok("revoke anim \"John Roe\"");
    assert!(rig.accepts(asked(object(ball(), group_owned()), script(ball(), ANIM))));
    // An inviter the grid did not find still waits, and a handler of the
    // operator's accepts it as "Upgrading" says.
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
}

// ------------------------------------------- the action of accept-script

#[test]
fn a_fresh_accept_script_has_the_action_of_the_short_form() {
    // Scenario "A fresh handler" of "The action of accept-script".
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept camera all");
    assert_eq!(rig.tests_of("accept-script"), [] as [String; 0]);
    assert_eq!(
        rig.conditions(),
        [SCRIPT_ANIM, SCRIPT_ATTACH, SCRIPT_CONTROLS, "$ev.permissions contains camera"]
    );
    assert!(rig.ok("accept-script show").ends_with(SCRIPT_TAIL));
    // Scenario "Part of a request granted" of "Accepting a request".
    let request = asked(object(ball(), janes()), script(ball(), ANIM | 0x400));
    assert_eq!(rig.grants(request, &[]), ["camera"]);
}

#[test]
fn the_condition_of_a_script_permission_with_an_exception() {
    // Scenario "All with an exception" of "The condition of a script
    // permission": the UUID of a chair is in both sets of exceptions.
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept controls all");
    rig.perms_ok(&format!("revoke controls {OBJECT}"));
    assert_eq!(
        rig.conditions()[2],
        "$ev.permissions contains controls and ( $ev.sender.person is null or $ev.sender.person not in \
         $params.controls_except_avatars ) and $ev.sender not in $params.controls_except_objects"
    );
    assert_eq!(rig.rule(Kind::Controls), format!("controls: all except {OBJECT}"));
}

#[test]
fn the_operator_s_lines_in_accept_script() {
    // Scenarios of "The operator's lines in accept-script".
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    let shown = rig.ok("accept-script show");
    let action: Vec<&str> = shown.split("\naction:\n").nth(1).unwrap().lines().map(str::trim_start).collect();
    // A line of the operator's after the short form's.
    let mut lines: Vec<String> = action.iter().map(|line| line.to_string()).collect();
    lines.push("say granted".to_string());
    rig.ok("accept-script disable");
    rig.handlers
        .command(
            HandlerRequest::On {
                name: "accept-script".to_string(),
                form: HandlerForm::Action(vec![lines.join("\n")]),
            },
            rig.now,
        )
        .unwrap();
    rig.ok("accept-script enable");
    rig.perms_ok("autoaccept controls \"Jane Doe\"");
    let shown = rig.ok("accept-script show");
    assert!(shown.ends_with("  accept $ev $locals.grant\n  say granted"), "{shown}");
    assert_eq!(rig.conditions()[2], SCRIPT_CONTROLS);
    // A line of the short form's the operator changed is written anew.
    let changed = shown.replace("    local grant add anim\n", "    local grant add camera\n");
    let action = changed.split("\naction:\n").nth(1).unwrap();
    let lines: Vec<&str> = action.lines().map(str::trim_start).collect();
    rig.ok("accept-script disable");
    rig.handlers
        .command(
            HandlerRequest::On {
                name: "accept-script".to_string(),
                form: HandlerForm::Action(vec![lines.join("\n")]),
            },
            rig.now,
        )
        .unwrap();
    rig.perms_ok("revoke controls \"Jane Doe\"");
    let shown = rig.ok("accept-script show");
    assert!(
        shown.contains("\n    local grant add anim\n") && shown.matches("add camera").count() == 1,
        "{shown}"
    );
    assert!(shown.ends_with("\n  say granted"), "{shown}");
    // An action of the operator's with no such line follows the short
    // form's lines whole.
    rig.ok("accept-script disable");
    rig.ok("accept-script action im $ev.sender.person thanks");
    rig.perms_ok("autoaccept attach all");
    let shown = rig.ok("accept-script show");
    assert!(
        shown.ends_with("  accept $ev $locals.grant\n  im $ev.sender.person thanks"),
        "{shown}"
    );
    assert_eq!(rig.conditions()[1], "$ev.permissions contains attach");
}

#[test]
fn the_readme_s_accept_script() {
    // The handler as "The handlers and sets of the rules" in the README
    // shows it, and the test of "Upgrading" that keeps requests with
    // `controls` waiting whole.
    let readme = include_str!("../../../../../README.md");
    let start = readme
        .find("$ rslbot ctl handler accept-script show\n")
        .expect("the README shows accept-script");
    let block = &readme[start..];
    let block = &block[block.find('\n').unwrap() + 1..block.find("\n```").unwrap()];
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim \"Jane Doe\"");
    assert_eq!(rig.ok("accept-script show"), block);
    let mut rig = Rig::new();
    rig.perms_ok("autoaccept anim all");
    rig.set(&[
        "accept-script disable",
        "accept-script filter add $ev.permissions not contains controls",
        "accept-script enable",
    ]);
    assert_eq!(
        rig.grants(asked(object(ball(), janes()), script(ball(), ANIM | CONTROLS)), &[]),
        [] as [String; 0]
    );
    assert_eq!(
        rig.grants(asked(object(ball(), janes()), script(ball(), ANIM | ATTACH)), &[]),
        ["anim"]
    );
    // The test stays when the rules change.
    rig.perms_ok("autoaccept attach all");
    assert_eq!(rig.tests_of("accept-script"), ["$ev.permissions not contains controls"]);
}
