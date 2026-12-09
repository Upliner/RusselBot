//! The lists the bot keeps as lazy values: the methods after `$friends`
//! and `$groups`, `ready()` of each as a value, a membership test that
//! waits for the list, and what a lookup of a list that fails does.

use super::requests::{answer, builders, dancers, jane_doe};
use super::*;
use russel_core::events::{Found, Lookup};
use russel_core::lookups::too_late;
use russel_core::msglog::NAME_WAIT;
use russel_core::perms;
use russel_protocol::names::Names;

/// The groups the avatar is in, as the grid lists them: `Builders`.
fn listed() -> Option<Vec<Uuid>> {
    Some(vec![builders()])
}

fn groups_listed() -> (Lookup, Outcome) {
    (Lookup::Groups, Ok(Found::Listed))
}

fn groups_failed() -> (Lookup, Outcome) {
    (Lookup::Groups, Err(too_late(NAME_WAIT)))
}

/// A rig whose bot has a session in which the grid has not listed the
/// avatar's groups yet: it knows the friends, Jane Doe among them, and
/// not the groups.
fn after_login() -> Rig {
    let mut rig = Rig::new();
    rig.sight.friends = Some(vec![jane()]);
    rig.sight.groups = None;
    rig
}

impl Rig {
    /// The grid lists the avatar's groups, and the bot answers the lookup
    /// of `$groups`.
    fn groups_come(&mut self) {
        self.sight.groups = listed();
        let (lookup, outcome) = groups_listed();
        self.looked_up(lookup, outcome);
    }

    /// The lines of the operator log since the last look that tell of a
    /// lookup that failed or of an event turned away.
    fn failures(&mut self) -> Vec<String> {
        let failed = |line: &String| line.contains(": lookup of ") || line.contains(": turned away ");
        self.log().into_iter().filter(failed).collect()
    }

    /// The accepted invitations since the last look, by handler.
    fn accepted(&mut self) -> Vec<String> {
        self.answered().into_iter().map(|(handler, _)| handler).collect()
    }
}

// ------------------------------------------- a method after a kept list

#[test]
fn a_kept_list_with_a_method_reads_as_the_list_does() {
    // Scenario "A kept list with a method" of "Membership tests".
    for test in ["$ev.sender in $friends.quick()", "$ev.sender in $friends"] {
        let mut rig = after_login();
        rig.accepting("tp", "request:tp", &[test]);
        rig.asked(jane_doe(), super::requests::tp());
        assert_eq!(rig.accepted(), ["tp"], "{test}");
        let john = perms::Sender::Avatar {
            id: john(),
            name: "John Roe".to_string(),
        };
        rig.asked(john, super::requests::tp());
        assert!(!rig.acted(), "{test}");
        assert_eq!(rig.lookups(), [] as [Lookup; 0], "{test}");
    }
}

#[test]
fn what_stands_after_a_kept_list_is_refused_when_the_test_is_added() {
    let mut rig = Rig::new();
    rig.ok("clubs event request:group");
    rig.ok("tp event request:tp");
    // Scenario "Ready is no list".
    let reason = rig.err("clubs filter add $ev.group in $groups.ready()");
    assert_eq!(
        reason,
        "`$groups.ready()`: `ready()` gives a `bool`, and the right of `in` and `not in` is a list: `$groups` \
         alone, or with `quick()`, `get()` and `must()`"
    );
    // Scenario "No such method".
    let reason = rig.err("clubs filter add $ev.group in $groups.fetch()");
    assert_eq!(
        reason,
        "`$groups.fetch()`: `fetch` is no method of a list; the methods of a list the bot keeps are `quick()`, \
         `get()` and `must()`"
    );
    // Scenario "A list the operator made".
    let reason = rig.err("tp filter add $ev.sender in $params.trusted.get()");
    assert_eq!(
        reason,
        "`$params.trusted.get()`: only `$friends`, `$groups`, `$nearby.avatars` and `$nearby.objects` take a method; a parameter \
         and a global are read as they are, and nothing follows them on the right of `in`"
    );
    // A field after a method, and a field of a list.
    let reason = rig.err("clubs filter add $ev.group in $groups.get().name");
    assert_eq!(reason, "`$groups.get().name`: nothing follows the method of a list");
    let reason = rig.err("clubs filter add $ev.group not in $groups.name");
    assert_eq!(
        reason,
        "`$groups.name`: a list the bot keeps has no fields; it takes `quick()`, `get()` and `must()`"
    );
    // Nothing was added.
    assert!(rig.ok("clubs show").contains("filter: none"));
    assert!(rig.ok("tp show").contains("filter: none"));
}

#[test]
fn a_kept_list_is_shown_as_it_was_written() {
    let mut rig = Rig::new();
    rig.ok("clubs event request:group");
    let written = [
        "$ev.group not in $groups",
        "$ev.group not in $groups.get()",
        "$ev.group in $groups.quick()",
        "$ev.group in $groups.must()",
    ];
    for test in written {
        rig.ok(&format!("clubs filter add {test}"));
    }
    rig.ok("clubs filter expression $ev.group in $groups.quick() or $ev.group not in $groups");
    rig.ok("clubs action accept $ev");
    rig.ok("clubs enable");
    let shown = rig.ok("clubs show");
    for (number, test) in written.iter().enumerate() {
        assert!(shown.contains(&format!("{}. {test}\n", number + 1)), "{test}: {shown}");
    }
    assert!(
        shown.contains("5. $ev.group in $groups.quick() or $ev.group not in $groups"),
        "{shown}"
    );
}

// ----------------------------------------------- ready() as a value

#[test]
fn whether_a_list_is_ready_is_a_bool() {
    // Scenario "Whether a list is ready, as a value" of "Values in a
    // command".
    let mut rig = Rig::new();
    rig.set(&["clubs event request:group", "clubs action accept $ev"]);
    rig.ok("clubs filter add $groups.ready() == true");
    rig.ok("clubs enable");
    // Its type is `bool`, and nothing else.
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet action im jane.doe seen",
        "greet filter add $friends.ready() == hello",
    ]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`bool`"), "{reason}");
}

#[test]
fn a_list_is_still_no_value() {
    // Scenario "Still no value" of "Whether a kept list is ready".
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    for line in ["greet action im $friends.get() hello", "greet filter add $friends.quick() is null"] {
        let reason = rig.err(line);
        assert!(
            reason.contains("`$friends` is a list the bot keeps and no value"),
            "{line}: {reason}"
        );
    }
    // A field of a list the bot keeps is none either.
    let reason = rig.err("greet action im $ev.sender $groups.ready().name");
    assert!(reason.contains("`$groups` is a list the bot keeps"), "{reason}");
}

#[test]
fn ready_says_whether_the_list_was_ready_and_never_waits() {
    // Scenario "Ready or not" of "Whether a kept list is ready".
    let mut rig = after_login();
    rig.accepting("early", "request:group", &["$groups.ready() == false"]);
    rig.invited(dancers(), true, 0);
    assert_eq!(rig.accepted(), ["early"]);
    assert_eq!(rig.lookups(), [] as [Lookup; 0], "nothing is waited for");
    rig.sight.groups = listed();
    rig.invited(dancers(), true, 0);
    assert!(!rig.acted());
    assert_eq!(rig.failures(), [] as [String; 0]);
}

#[test]
fn friends_are_ready_from_the_login_on_and_groups_once_listed() {
    // Scenarios "Friends from the login on" and "Groups once they are
    // listed" of "A list the bot does not know".
    let mut rig = after_login();
    rig.accepting("login", "request:group", &["$friends.ready() == true", "$groups.ready() == false"]);
    rig.accepting("listed", "request:group", &["$groups.ready() == true"]);
    rig.invited(dancers(), true, 0);
    assert_eq!(rig.accepted(), ["login"]);
    rig.sight.groups = listed();
    rig.invited(dancers(), true, 0);
    assert_eq!(rig.accepted(), ["listed"]);
    // Without a session, neither is.
    rig.sight.friends = None;
    rig.sight.groups = None;
    rig.accepting("none", "request:group", &["$friends.ready() == false", "$groups.ready() == false"]);
    rig.invited(dancers(), true, 0);
    assert_eq!(rig.accepted(), ["none"]);
}

#[test]
fn ready_is_what_was_so_as_the_event_arrived() {
    // Scenario "As the event arrived" of "Whether a kept list is ready".
    let mut rig = after_login();
    rig.set(&[
        "greet event im:avatar",
        "greet filter add $ev.sender.display_name != JD",
        "greet filter add $groups.ready() == false",
        "greet action im jane.doe seen",
        "greet enable",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    // The list comes, and then the display name.
    rig.sight.groups = listed();
    let names = Names {
        legacy: "Jane Doe".to_string(),
        display: "Janey".to_string(),
    };
    rig.looked_up(Lookup::Names(jane()), Ok(Found::Names(names)));
    assert_eq!(rig.count(), 1, "the second test holds, though the list has come since");
}

#[test]
fn ready_of_a_list_stands_in_a_pause_key() {
    let mut rig = after_login();
    rig.set(&[
        "greet event im:avatar",
        "greet action im $ev.sender hello",
        "greet pause period 1h",
        "greet pause key $groups.ready()",
        "greet enable",
    ]);
    rig.fire(&janes("hi"));
    rig.fire(&janes("again"));
    assert_eq!(rig.count(), 1, "the pause runs for `false`");
    // Once the list is ready the key is another.
    rig.sight.groups = listed();
    rig.fire(&janes("listed"));
    assert_eq!(rig.count(), 1);
    assert!(rig.ok("greet show").contains("key: $groups.ready()"));
    // Where a `string` is asked for, a `bool` is refused.
    rig.set(&["told event im:avatar", "told action im $ev.sender $groups.ready()"]);
    let reason = rig.err("told enable");
    assert!(reason.contains("`$groups.ready()` is a `bool`"), "{reason}");
}

// ------------------------------------------------ reading a test alone

/// What the test `test` on `$groups`, of a handler for `event`, comes to
/// for `event_fired`, with these outcomes of its lookups and a `View`
/// that knows the groups or does not.
fn decide(event: &str, test: &str, fired: &Event, outcomes: &[(Lookup, Outcome)], groups: Option<Vec<Uuid>>) -> Got<bool> {
    let mut rig = Rig::new();
    rig.set(&[
        &format!("h event {event}"),
        &format!("h filter add {test}"),
        "h action im jane.doe seen",
        "h enable",
    ]);
    rig.sight.groups = groups.clone();
    let values = Values {
        record: fired.record(),
        me: Value::Absent,
        state: Value::Absent,
        online: true,
        groups_ready: groups.is_some(),
        nearby_ready: true,
        objects_ready: true,
        again: Default::default(),
        faults: Default::default(),
        outcomes: Rc::new(RefCell::new(outcomes.iter().cloned().collect())),
    };
    rig.handlers.filter_holds(0, &values, &rig.sight)
}

/// The invitation into `group`, as the event a handler is handed.
fn invitation_into(group: Uuid) -> Event {
    let mut rig = Rig::new();
    let sender = perms::Sender::Inviter {
        name: "Jane Doe".to_string(),
        id: Some(jane()),
        group,
    };
    let ask = perms::Ask::Group {
        group,
        id: Uuid::nil(),
        fee: 0,
        name: None,
    };
    rig.waits(perms::Request::new(sender, ask), &[])
}

const METHODS: [&str; 4] = ["", ".quick()", ".get()", ".must()"];

fn needs(word: &str, must: bool) -> Got<bool> {
    Got::Needs(Need {
        lookup: Lookup::Groups,
        word: word.to_string(),
        must,
    })
}

#[test]
fn an_absent_left_side_is_not_decided_and_waits_for_nothing() {
    // Step 1; scenario "An absent left side" of "A kept list read without
    // a method".
    let unowned = objects(None, Uuid::nil(), false);
    for method in METHODS {
        for op in ["in", "not in"] {
            let test = format!("$ev.sender.owner.quick() {op} $groups{method}");
            assert_eq!(decide("im:object", &test, &unowned, &[], None), Got::Is(false), "{test}");
            let failed = [groups_failed()];
            assert_eq!(decide("im:object", &test, &unowned, &failed, None), Got::Is(false), "{test}");
        }
    }
}

#[test]
fn a_lookup_that_failed_for_the_event_is_not_made_again() {
    // Step 2: whatever the method, and whether the bot knows the list
    // since or not.
    let into = invitation_into(builders());
    for groups in [None, listed()] {
        for method in METHODS {
            let test = format!("$ev.group in $groups{method}");
            let expected = match method {
                ".must()" => Got::Must("$groups.must()".to_string()),
                _ => Got::Is(false),
            };
            assert_eq!(
                decide("request:group", &test, &into, &[groups_failed()], groups.clone()),
                expected,
                "{test}"
            );
        }
    }
}

#[test]
fn a_list_the_bot_knows_is_decided_whatever_the_method() {
    // Step 3; scenario "Ready already" of "Methods of a list the bot
    // keeps".
    for method in METHODS {
        let test = format!("$ev.group in $groups{method}");
        assert_eq!(
            decide("request:group", &test, &invitation_into(builders()), &[], listed()),
            Got::Is(true),
            "{test}"
        );
        assert_eq!(
            decide("request:group", &test, &invitation_into(dancers()), &[], listed()),
            Got::Is(false),
            "{test}"
        );
        let test = format!("$ev.group not in $groups{method}");
        assert_eq!(
            decide("request:group", &test, &invitation_into(dancers()), &[], listed()),
            Got::Is(true),
            "{test}"
        );
        // An answer for the event changes nothing.
        let came = [groups_listed()];
        assert_eq!(
            decide("request:group", &test, &invitation_into(dancers()), &came, listed()),
            Got::Is(true),
            "{test}"
        );
    }
}

#[test]
fn quick_reads_a_list_the_bot_does_not_know_as_it_is() {
    // Step 4; scenario "As it is" of "Methods of a list the bot keeps",
    // and "Groups not listed yet" of "A membership test that cannot be
    // decided".
    for op in ["in", "not in"] {
        let test = format!("$ev.group {op} $groups.quick()");
        assert_eq!(
            decide("request:group", &test, &invitation_into(dancers()), &[], None),
            Got::Is(false),
            "{test}"
        );
    }
}

#[test]
fn a_list_the_bot_does_not_know_is_looked_up_first() {
    // Step 5: the lookup, with the list as written.
    let into = invitation_into(dancers());
    let test = |method: &str| format!("$ev.group not in $groups{method}");
    assert_eq!(decide("request:group", &test(""), &into, &[], None), needs("$groups", false));
    assert_eq!(
        decide("request:group", &test(".get()"), &into, &[], None),
        needs("$groups.get()", false)
    );
    assert_eq!(
        decide("request:group", &test(".must()"), &into, &[], None),
        needs("$groups.must()", true)
    );
    // Looked up for the event, and not known since: the session ended.
    let came = [groups_listed()];
    assert_eq!(decide("request:group", &test(""), &into, &came, None), Got::Is(false));
    assert_eq!(decide("request:group", &test(".get()"), &into, &came, None), Got::Is(false));
    assert_eq!(
        decide("request:group", &test(".must()"), &into, &came, None),
        Got::Must("$groups.must()".to_string())
    );
    // The left side is read first: its lookup comes before the list's.
    let unowned = objects(Some(Uuid::from_bytes([0xBA; 16])), Uuid::nil(), false);
    let got = decide("im:object", "$ev.sender.owner in $groups", &unowned, &[], None);
    assert!(
        matches!(&got, Got::Needs(need) if matches!(need.lookup, Lookup::Owner(_))),
        "{got:?}"
    );
}

// --------------------------------------------- filters that wait for it

#[test]
fn a_filter_waits_for_the_list_and_acts_when_it_comes() {
    // Scenarios "Waited for" of "Methods of a list the bot keeps" and
    // "Without a method" of "A kept list read without a method".
    for test in ["$ev.group not in $groups.get()", "$ev.group not in $groups"] {
        let mut rig = after_login();
        rig.accepting("clubs", "request:group", &[test]);
        rig.invited(dancers(), true, 0);
        assert!(!rig.acted(), "{test}");
        assert_eq!(rig.lookups(), [Lookup::Groups], "{test}");
        rig.later(1);
        rig.groups_come();
        assert_eq!(rig.answered(), [answer("clubs", &format!("accept group {}", dancers()))], "{test}");
        assert_eq!(rig.failures(), [] as [String; 0], "{test}");
    }
}

#[test]
fn a_filter_that_waited_for_the_list_reads_what_came() {
    // Scenario "The list comes" of "The lookup behind a list the bot
    // keeps": `Builders` is in it.
    let mut rig = after_login();
    rig.accepting("clubs", "request:group", &["$ev.group not in $groups"]);
    rig.invited(builders(), true, 0);
    assert_eq!(rig.lookups(), [Lookup::Groups]);
    rig.groups_come();
    assert!(!rig.acted());
    assert_eq!(rig.log(), [] as [String; 0]);
}

#[test]
fn events_wait_behind_a_filter_that_waits_for_the_list() {
    // Scenario "Events behind it" of "A kept list read without a method".
    let mut rig = after_login();
    rig.accepting("clubs", "request:group", &["$ev.group not in $groups"]);
    rig.accepting("all", "request:group", &[]);
    rig.invited(dancers(), true, 0);
    rig.invited(builders(), true, 0);
    rig.invited(dancers(), true, 0);
    // The handler without a test on `$groups` acts on each as it comes.
    assert_eq!(rig.accepted(), ["all", "all", "all"]);
    rig.groups_come();
    // The first and the third, in their order; not the second, into a
    // group of the list.
    assert_eq!(rig.accepted(), ["clubs", "clubs"]);
    assert_eq!(rig.handlers.list[0].filtering.len(), 0);
}

#[test]
fn an_expression_waits_for_no_list_it_does_not_need() {
    // Scenario "No wait that is not needed" of "A kept list read without
    // a method".
    let mut rig = after_login();
    rig.set(&["known event request:group", "known param clubs type set<Group>"]);
    rig.ok(&format!("known param clubs add {}", builders()));
    rig.set(&[
        "known filter expression $ev.group in $params.clubs or $ev.group in $groups",
        "known action accept $ev",
        "known enable",
    ]);
    rig.invited(builders(), true, 0);
    assert_eq!(rig.accepted(), ["known"]);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
}

#[test]
fn quick_leaves_the_other_branch_of_an_expression() {
    // Scenario "A list the bot does not know" of "When an expression
    // holds".
    let mut rig = after_login();
    rig.set(&["known event request:group", "known param clubs type set<Group>"]);
    rig.ok(&format!("known param clubs add {}", builders()));
    rig.set(&[
        "known filter expression $ev.group in $groups.quick() or $ev.group in $params.clubs",
        "known action accept $ev",
        "known enable",
    ]);
    rig.invited(builders(), true, 0);
    assert_eq!(rig.accepted(), ["known"]);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
    rig.invited(dancers(), true, 0);
    assert!(!rig.acted());
}

#[test]
fn a_filter_on_a_list_the_bot_knows_is_read_as_the_event_fires() {
    // `$friends` in a session, and `$groups` once listed: read inside
    // `fire`, with no event left for the filter task.
    let mut rig = after_login();
    rig.accepting("tp", "request:tp", &["$ev.sender in $friends"]);
    let offer = rig.waits(perms::Request::new(jane_doe(), super::requests::tp()), &[]);
    rig.handlers.fire(&offer, &rig.sight, rig.now);
    assert!(rig.handlers.list[0].filtering.is_empty());
    assert_eq!(rig.handlers.list[0].waiting.len(), 1);
    let mut rig = after_login();
    rig.sight.groups = listed();
    rig.accepting("clubs", "request:group", &["$ev.group not in $groups"]);
    let into = invitation_into(dancers());
    rig.handlers.fire(&into, &rig.sight, rig.now);
    assert!(rig.handlers.list[0].filtering.is_empty());
    assert_eq!(rig.handlers.list[0].waiting.len(), 1);
}

// ------------------------------------------------ a lookup that fails

#[test]
fn a_list_that_does_not_come_writes_a_line() {
    // Scenarios "A line for a list that did not come" of "A lookup of a
    // kept list that fails", and "Groups that do not come" of "A
    // membership test that cannot be decided".
    for test in ["$ev.group not in $groups", "$ev.group not in $groups.get()"] {
        let mut rig = after_login();
        rig.accepting("clubs", "request:group", &[test]);
        rig.invited(dancers(), true, 0);
        rig.later(5);
        let (lookup, outcome) = groups_failed();
        rig.looked_up(lookup, outcome);
        assert!(!rig.acted(), "{test}");
        let word = test.rsplit(' ').next().unwrap();
        assert_eq!(
            rig.log(),
            [format!(
                "handler clubs: lookup of `{word}` failed: the grid did not answer within 5s"
            )]
        );
    }
}

#[test]
fn must_turns_the_event_away_where_the_list_does_not_come() {
    // Scenarios "Must" of "Methods of a list the bot keeps" and "Must in
    // a filter" of "A lookup of a kept list that fails".
    let mut rig = after_login();
    rig.accepting("clubs", "request:group", &["$ev.group not in $groups.must()"]);
    rig.invited(dancers(), true, 0);
    let (lookup, outcome) = groups_failed();
    rig.looked_up(lookup, outcome);
    assert!(!rig.acted());
    assert_eq!(rig.log(), ["handler clubs: turned away request:group: `$groups.must()` is absent"]);
}

#[test]
fn quick_writes_nothing() {
    // Scenario "Quick writes nothing" of "A lookup of a kept list that
    // fails".
    let mut rig = after_login();
    rig.accepting("clubs", "request:group", &["$ev.group not in $groups.quick()"]);
    rig.invited(dancers(), true, 0);
    assert!(!rig.acted());
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
    assert_eq!(rig.log(), [] as [String; 0]);
}

#[test]
fn friends_without_a_session_are_a_lookup_that_failed() {
    // Scenario "No session" of "The lookup behind a list the bot keeps":
    // the bot answers the lookup at once.
    let mut rig = Rig::new();
    rig.sight.friends = None;
    rig.sight.looked_up.push((Lookup::Friends, Err("there is no session".to_string())));
    rig.accepting("tp", "request:tp", &["$ev.sender in $friends"]);
    rig.asked(jane_doe(), super::requests::tp());
    assert!(!rig.acted());
    assert_eq!(rig.lookups(), [Lookup::Friends]);
    assert_eq!(rig.log(), ["handler tp: lookup of `$friends` failed: there is no session"]);
}

// ------------------------------------------------ one lookup for an event

#[test]
fn two_handlers_wait_for_one_lookup() {
    // Scenario "Two handlers, one wait" of "A kept list is looked up once
    // for an event".
    let mut rig = after_login();
    rig.accepting("new", "request:group", &["$ev.group not in $groups"]);
    rig.accepting("old", "request:group", &["$ev.group in $groups.must()"]);
    rig.invited(builders(), true, 0);
    assert_eq!(rig.lookups(), [Lookup::Groups], "asked once");
    assert!(!rig.acted());
    rig.groups_come();
    assert_eq!(rig.accepted(), ["old"]);
}

#[test]
fn a_lookup_of_a_list_that_failed_is_not_made_again_for_the_event() {
    // Scenario "Failed once" of "A kept list is looked up once for an
    // event".
    let mut rig = after_login();
    rig.set(&[
        "clubs event request:group",
        "clubs filter expression $ev.group in $groups or $ev.group not in $groups",
        "clubs action accept $ev",
        "clubs enable",
    ]);
    rig.invited(dancers(), true, 0);
    assert_eq!(rig.lookups(), [Lookup::Groups]);
    let (lookup, outcome) = groups_failed();
    rig.looked_up(lookup, outcome);
    assert!(!rig.acted());
    assert_eq!(rig.lookups(), [] as [Lookup; 0], "not waited for again");
    assert_eq!(
        rig.log(),
        ["handler clubs: lookup of `$groups` failed: the grid did not answer within 5s"]
    );
}

#[test]
fn a_list_that_came_after_a_failure_is_ready_the_next_time() {
    // Scenario "Ready the next time" of "A kept list is looked up once for
    // an event".
    let mut rig = after_login();
    rig.accepting("clubs", "request:group", &["$ev.group not in $groups"]);
    rig.invited(dancers(), true, 0);
    let (lookup, outcome) = groups_failed();
    rig.looked_up(lookup, outcome);
    rig.log();
    rig.sight.groups = listed();
    rig.invited(dancers(), true, 0);
    assert_eq!(rig.accepted(), ["clubs"]);
    assert_eq!(rig.lookups(), [Lookup::Groups], "the first event's lookup only");
}

// ------------------------------------------ empty tests on a kept list

/// The handler `greet` for `im:avatar` with these tests, whose action
/// answers the sender, enabled, after a login as `after_login` has it.
fn greeting_after_login(tests: &[&str]) -> Rig {
    let lines: Vec<String> = tests.iter().map(|test| format!("greet filter add {test}")).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let mut rig = greeting_with(&lines);
    rig.sight.friends = Some(vec![jane()]);
    rig.sight.groups = None;
    rig
}

#[test]
fn no_friends() {
    // Scenario "No friends" of "Empty tests on a list the bot keeps".
    let mut rig = greeting_after_login(&["$friends is empty"]);
    rig.sight.friends = Some(Vec::new());
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    rig.fire(&johns("hi"));
    assert_eq!(rig.count(), 1);
    // The avatar and Jane Doe are friends.
    rig.sight.friends = Some(vec![jane()]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
}

#[test]
fn a_list_that_is_waited_for_and_comes() {
    // Scenario "A list that is waited for".
    let mut rig = greeting_after_login(&["$groups is not empty"]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [Lookup::Groups]);
    rig.later(1);
    rig.groups_come();
    assert_eq!(rig.count(), 1);
    // Scenario "An empty list that came".
    for (test, holds) in [("$groups is not empty", false), ("$groups is empty", true)] {
        let mut rig = greeting_after_login(&[test]);
        rig.fire(&janes("hi"));
        rig.later(1);
        rig.sight.groups = Some(Vec::new());
        let (lookup, outcome) = groups_listed();
        rig.looked_up(lookup, outcome);
        assert_eq!(rig.count() == 1, holds, "{test}");
        assert_eq!(rig.failures(), [] as [String; 0], "{test}");
    }
}

#[test]
fn a_list_that_does_not_come_in_an_empty_test() {
    // Scenario "A list that does not come" of "A kept list that is not
    // known, in an empty test".
    for test in ["$groups is empty", "$groups is not empty"] {
        let mut rig = greeting_after_login(&[test]);
        rig.fire(&janes("hi"));
        rig.later(5);
        let (lookup, outcome) = groups_failed();
        rig.looked_up(lookup, outcome);
        assert_eq!(rig.count(), 0, "{test}");
        assert_eq!(
            rig.failures(),
            ["handler greet: lookup of `$groups` failed: the grid did not answer within 5s"],
            "{test}"
        );
    }
    // Scenario "Must".
    let mut rig = greeting_after_login(&["$groups.must() is not empty"]);
    rig.fire(&janes("hi"));
    let (lookup, outcome) = groups_failed();
    rig.looked_up(lookup, outcome);
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.failures(), ["handler greet: turned away im:avatar: `$groups.must()` is absent"]);
}

#[test]
fn quick_on_a_list_not_known_in_an_empty_test() {
    // As "Not listed yet", with `$groups` before the grid has listed the
    // groups: neither holds, nothing is waited for or written.
    for test in ["$groups.quick() is empty", "$groups.quick() is not empty"] {
        let mut rig = greeting_after_login(&[test]);
        rig.fire(&janes("hi"));
        assert_eq!(rig.count(), 0, "{test}");
        assert_eq!(rig.lookups(), [] as [Lookup; 0], "{test}");
        assert_eq!(rig.log(), [] as [String; 0], "{test}");
    }
}

#[test]
fn no_session_for_a_timer() {
    // Scenario "No session" of "A kept list that is not known, in an empty
    // test", with a handler for `timer`.
    for test in ["$friends.quick() is empty", "$friends.quick() is not empty"] {
        let mut rig = Rig::new();
        rig.sight.friends = None;
        let start = rig.now;
        rig.set(&[
            "lonely event timer",
            "lonely rate pace 1m",
            &format!("lonely filter add {test}"),
            "lonely action say lonely",
            "lonely enable",
        ]);
        rig.now = start + Duration::from_secs(60);
        rig.carry_out();
        assert_eq!(rig.spoken(), [], "{test}");
        assert_eq!(rig.lookups(), [] as [Lookup; 0], "{test}");
        assert_eq!(rig.log(), [] as [String; 0], "{test}");
        // With a session and no friends one of the two holds.
        rig.sight.friends = Some(Vec::new());
        rig.now = start + Duration::from_secs(120);
        rig.carry_out();
        assert_eq!(rig.spoken().len(), usize::from(test.ends_with("is empty")), "{test}");
    }
}

#[test]
fn a_kept_list_stands_before_is_empty_only() {
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    // Scenario "A list the bot keeps" of "What a test with is may read".
    let reason = rig.err("greet filter add $friends is not null");
    assert!(reason.contains("`$friends`") && reason.contains("`is empty`"), "{reason}");
    // Scenario "Another operator".
    for (line, list) in [
        ("greet filter add $friends contains $ev.sender", "`$friends`"),
        ("greet filter add $nearby.avatars == $me", "`$nearby.avatars`"),
        ("greet filter add $groups is Group", "`$groups`"),
    ] {
        let reason = rig.err(line);
        assert!(
            reason.contains(list) && reason.contains("is a list the bot keeps"),
            "{line}: {reason}"
        );
    }
    // A method that is none, in the words the right of `in` has for it.
    let reason = rig.err("greet filter add $friends.fetch() is empty");
    assert_eq!(
        reason,
        "`$friends.fetch()`: `fetch` is no method of a list; the methods of a list the bot keeps are `quick()`, \
         `get()` and `must()`"
    );
    assert!(rig.ok("greet show").contains("filter: none"));
    // Scenario "Ready is a bool": refused by `enable`.
    rig.ok("greet action im $ev.sender hello");
    rig.ok("greet filter add $groups.ready() is empty");
    let reason = rig.err("greet enable");
    assert!(reason.contains("`$groups.ready()`") && reason.contains("`bool`"), "{reason}");
}

#[test]
fn an_empty_test_on_a_kept_list_is_shown_as_it_was_written() {
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    for (number, test) in [
        "$friends is empty",
        "$groups.quick() is not empty",
        "$nearby.avatars.get() is empty",
        "$groups.must() is empty",
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(
            rig.ok(&format!("greet filter add {test}")),
            format!("handler greet: test {}: {test}", number + 1)
        );
    }
    rig.ok("greet filter expression not ( $friends.quick() is empty )");
    let shown = rig.ok("greet show");
    assert!(shown.contains("  5. not ( $friends.quick() is empty )\n"), "{shown}");
}

#[test]
fn a_membership_test_and_an_empty_test_wait_for_one_lookup() {
    let mut rig = after_login();
    rig.accepting("new", "request:group", &["$ev.group not in $groups"]);
    rig.accepting("any", "request:group", &["$groups is not empty"]);
    rig.invited(builders(), true, 0);
    assert_eq!(rig.lookups(), [Lookup::Groups], "asked once");
    assert!(!rig.acted());
    rig.groups_come();
    assert_eq!(rig.accepted(), ["any"]);
}
