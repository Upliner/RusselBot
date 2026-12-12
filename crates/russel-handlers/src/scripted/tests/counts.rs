//! `count()`, the method of a list and a set: how many values a list of
//! an event or a variable holds, as an `int`, where it may stand and
//! what it may follow.

use super::requests::{jane_doe, script, tp, ANIM, ATTACH, CONTROLS};
use super::*;
use russel_core::events::{Found, Lookup};
use russel_core::lookups::too_late;
use russel_core::msglog::NAME_WAIT;

/// Camera tracking, a fourth kind of permission beside these three.
const CAMERA: i32 = 0x400;

/// A rig with the disabled handler `greet` for `event` with these lines
/// and an action.
fn made(event: &str, lines: &[&str]) -> Rig {
    let mut rig = Rig::new();
    rig.set(&[&format!("greet event {event}"), "greet action im jane.doe seen"]);
    rig.set(lines);
    rig
}

/// What `enable` answers a handler for `event` with the test `test`.
fn enabling(event: &str, test: &str) -> Result<String, String> {
    let mut rig = made(event, &[&format!("greet filter add {test}")]);
    rig.run("greet enable")
}

// ------------------------------------------------------- in a path

#[test]
fn many_permissions_at_once() {
    // Scenario "Many permissions at once" of "The count of a list".
    let mut rig = Rig::new();
    rig.set(&[
        "greedy event request:script",
        "greedy filter add $ev.permissions.count() > 2",
        "greedy action decline $ev",
        "greedy enable",
    ]);
    rig.asked(jane_doe(), script(ANIM | ATTACH | CONTROLS | CAMERA));
    assert!(rig.acted(), "four permissions are declined");
    rig.asked(jane_doe(), script(ANIM | CONTROLS));
    assert!(!rig.acted(), "two are left waiting");
}

#[test]
fn a_list_an_event_may_lack() {
    // Scenario "A list an event may lack".
    let mut rig = Rig::new();
    rig.accepting("any", "request", &["$ev.permissions.count() >= 0"]);
    rig.asked(jane_doe(), tp());
    assert!(!rig.acted(), "a teleport offer has no permissions");
    rig.asked(jane_doe(), script(ANIM));
    assert!(rig.acted(), "a script's request has them");
}

#[test]
fn count_follows_a_list_only() {
    // Scenario "The length of a text".
    let reason = enabling("im", "$ev.text.count() > 100").unwrap_err();
    assert!(reason.contains("`string`"), "{reason}");
    assert!(
        reason.contains("`count()` gives how many values a list holds, and is for a list and a set"),
        "{reason}"
    );
    // Scenario "A record".
    let reason = enabling("im:avatar", "$ev.sender.count() == 1").unwrap_err();
    assert!(reason.contains("`Avatar`"), "{reason}");
    // An `amount`.
    let reason = enabling("request:group", "$ev.fee.count() == 1").unwrap_err();
    assert!(reason.contains("`amount`"), "{reason}");
    // Scenario "After count in a path".
    let reason = enabling("request:script", "$ev.permissions.count().lower() == 2").unwrap_err();
    assert!(reason.contains("nothing follows `count()`"), "{reason}");
    // Scenario "After lower".
    let reason = enabling("im", "$ev.text.lower().count() > 3").unwrap_err();
    assert!(reason.contains("nothing follows `lower()`"), "{reason}");
    // Following no field.
    let reason = enabling("request:script", "$ev.count() > 3").unwrap_err();
    assert!(reason.contains("`count()` follows no field"), "{reason}");
    // A list of an event, on either side of a test and as a pause key.
    assert_eq!(
        enabling("request:script", "$ev.permissions.count() > 2"),
        Ok("handler greet: enabled".to_string())
    );
    assert_eq!(
        enabling("request:script", "$ev.granted.count() < $ev.permissions.count()"),
        Ok("handler greet: enabled".to_string())
    );
    assert_eq!(
        enabling("dialog", "$ev.buttons.count() == 3"),
        Ok("handler greet: enabled".to_string())
    );
    let mut rig = made("request:script", &["greet pause key $ev.permissions.count()"]);
    assert_eq!(rig.run("greet enable"), Ok("handler greet: enabled".to_string()));
}

#[test]
fn a_method_that_is_none_lists_count() {
    // Scenario "A method that is none".
    let mut rig = made("request:script", &[]);
    let reason = rig.err("greet filter add $ev.permissions.size() > 2");
    assert!(reason.contains("`size()` is no method; the methods are"), "{reason}");
    assert!(reason.contains("`count()`"), "{reason}");
    // `count()` is read where a value is.
    rig.ok("greet filter add $ev.permissions.count() > 2");
    assert!(rig.ok("greet show").contains("$ev.permissions.count() > 2"));
}

// ------------------------------------------------- after a variable

/// The avatar `n` of those who write, with a UUID and a name of its own.
fn avatar(n: u32) -> (Uuid, String) {
    (Uuid::from_u128(0xA000 + u128::from(n)), format!("Avatar{n} Resident"))
}

/// The avatar `n` sends the bot `text`.
fn written_by(n: u32, text: &str) -> Event {
    let (id, name) = avatar(n);
    im_of(id, &name, text)
}

/// The handler `greet` of "Until twenty have written", with the limit
/// `limit`; enabled.
fn until(limit: u32) -> Rig {
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param seen type set<Avatar>",
        "greet filter add $ev.sender not in $params.seen",
        &format!("greet filter add $params.seen.count() < {limit}"),
        "greet action \"\nim $ev.sender hello\nhandler this param seen add $ev.sender\n\"",
        "greet enable",
    ]);
    rig
}

#[test]
fn until_twenty_have_written() {
    // Scenario "Until twenty have written".
    let mut rig = until(20);
    for n in 1..=21 {
        rig.fire(&written_by(n, "hi"));
        let greeted = rig.count();
        assert_eq!(greeted, usize::from(n <= 20), "avatar {n}");
        rig.later(MINUTE);
    }
    assert_eq!(rig.ok("greet param seen show").lines().count(), 21);
    // One written before is not greeted again, nor counted again.
    rig.ok("greet param seen remove 00000000-0000-0000-0000-00000000a001");
    rig.fire(&written_by(2, "hi"));
    assert_eq!(rig.count(), 0);
    rig.fire(&written_by(1, "hi"));
    assert_eq!(rig.count(), 1);
}

#[test]
fn a_list_is_counted_as_often_as_it_holds_a_value() {
    // Scenario "Held twice by a list".
    let mut rig = Rig::new();
    rig.global_ok("words type list<string>");
    rig.global_ok("words add yes no yes");
    rig.set(&[
        "greet event im:avatar",
        "greet filter add $globals.words.count() == 3",
        "greet action im $ev.sender hello",
        "greet enable",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    rig.global_ok("words remove yes");
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
}

#[test]
fn a_set_that_holds_nothing_counts_nothing() {
    // Scenario "A set that holds nothing".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param seen type set<Avatar>",
        "greet filter add $params.seen.count() == 0",
        "greet filter add $params.seen is empty",
        "greet action im $ev.sender hello",
    ]);
    assert_eq!(rig.run("greet enable"), Ok("handler greet: enabled".to_string()));
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
}

/// The global `guests` of the type `set<Avatar>`, holding the avatars 1
/// to `many`.
fn guests(rig: &mut Rig, many: u32) {
    rig.global_ok("guests type set<Avatar>");
    for n in 1..=many {
        rig.global_ok(&format!("guests add {}", avatar(n).0));
    }
}

#[test]
fn a_count_on_the_right() {
    // Scenario "A count on the right".
    let mut rig = Rig::new();
    guests(&mut rig, 5);
    rig.set(&[
        "door event im:avatar",
        "door param room type int",
        "door param room set 5",
        "door filter add $params.room > $globals.guests.count()",
        "door action im $ev.sender welcome",
    ]);
    assert_eq!(rig.run("door enable"), Ok("handler door: enabled".to_string()));
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    rig.global_ok(&format!("guests remove {}", avatar(3).0));
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
}

#[test]
fn of_the_handler_depended_on() {
    // Scenario "Of the handler depended on".
    let mut rig = until(20);
    for n in 1..=20 {
        rig.ok(&format!("greet param seen add {}", avatar(n).0));
    }
    rig.set(&[
        "greet:full event im:avatar",
        "greet:full filter add $parent.params.seen.count() >= 20",
        "greet:full action im $ev.sender \"come back tomorrow\"",
        "greet:full enable",
    ]);
    rig.fire(&written_by(21, "hi"));
    assert_eq!(rig.sent(), [pair("greet:full", "come back tomorrow")]);
    // On the right too, and as a pause key.
    rig.set(&[
        "greet:full disable",
        "greet:full filter clear",
        "greet:full param least type int",
        "greet:full param least set 20",
        "greet:full filter add $params.least <= $parent.params.seen.count()",
        "greet:full pause key $parent.params.seen.count()",
        "greet:full enable",
    ]);
    rig.fire(&written_by(22, "hi"));
    assert_eq!(rig.sent(), [pair("greet:full", "come back tomorrow")]);
}

#[test]
fn a_count_kept_in_a_number() {
    // Scenarios "Kept in a number" of "The count of a list" and "A number
    // that is only set" of "Enabling a handler".
    let mut rig = Rig::new();
    guests(&mut rig, 5);
    rig.set(&[
        "tally event im:avatar",
        "tally param n type int",
        "tally action handler this param n set $globals.guests.count()",
    ]);
    assert_eq!(rig.run("tally enable"), Ok("handler tally: enabled".to_string()));
    rig.fire(&janes("hi"));
    assert_eq!(rig.ok("tally param n show"), "n\tint\t5");
    // And counted by: a count is a step of the `int` it is.
    rig.set(&[
        "tally disable",
        "tally action handler this param n add $globals.guests.count()",
        "tally enable",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.ok("tally param n show"), "n\tint\t10");
}

#[test]
fn a_count_is_no_text() {
    // Scenario "In a message".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param seen type set<Avatar>",
        "greet action im $ev.sender $params.seen.count()",
    ]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`int`") && reason.contains("`string`"), "{reason}");
}

#[test]
fn count_follows_a_variable_that_is_a_list_only() {
    // Scenario "A variable that is no list".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param message type string",
        "greet param message set hi",
        "greet filter add $params.message.count() > 0",
        "greet action im $ev.sender hello",
    ]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`message`") && reason.contains("`string`"), "{reason}");
    assert!(reason.contains("is for a list and a set"), "{reason}");
    // Scenario "After count of a variable".
    let mut rig = made("im:avatar", &["greet param seen type set<Avatar>"]);
    let reason = rig.err("greet filter add $params.seen.count().x > 1");
    assert!(reason.contains("nothing follows `count()`"), "{reason}");
    let reason = rig.err("greet filter add $globals.seen.count().lower() > 1");
    assert!(reason.contains("nothing follows `count()`"), "{reason}");
    // Scenario "A list the bot keeps": taken now, see "The count of a
    // list the bot keeps" below.
    for list in ["$friends", "$groups", "$nearby.avatars"] {
        let mut rig = made("im:avatar", &[]);
        rig.ok(&format!("greet filter add {list}.count() > 10"));
        assert_eq!(rig.run("greet enable"), Ok("handler greet: enabled".to_string()), "{list}");
    }
    // Changed scenario "A field after a variable" of "A variable as a
    // value", and "A field after it" of "The parameters of the handler
    // depended on".
    rig.ok("greet param spot type Vector");
    rig.global_ok("spot type Vector");
    for word in ["$params.spot.x", "$globals.spot.x"] {
        let reason = rig.err(&format!("greet filter add {word} > 100"));
        assert!(
            reason.contains("nothing follows a parameter or a global but `lower()`, `count()`, `into<T>()`, and a field after"),
            "{word}: {reason}"
        );
        assert!(reason.contains("`Vector`"), "{word}: {reason}");
    }
    // A count is no list on the right of `in`.
    let reason = rig.err("greet filter add $ev.sender in $params.seen.count()");
    assert!(reason.contains("nothing follows them on the right of `in`"), "{reason}");
}

#[test]
fn the_count_of_a_set_in_a_command() {
    // Scenario "The count of a set" of "Values in a command".
    let mut rig = made("im:avatar", &["greet param seen type set<Avatar>"]);
    rig.ok("greet filter add $params.seen.count() < 20");
    assert_eq!(rig.run("greet enable"), Ok("handler greet: enabled".to_string()));
    // Shown as it was written.
    assert!(
        rig.ok("greet show").contains("$params.seen.count() < 20"),
        "{}",
        rig.ok("greet show")
    );
}

#[test]
fn a_set_by_its_count_as_a_pause_key() {
    // Scenario "A set by its count" of "A variable as a value".
    let mut rig = Rig::new();
    rig.set(&[
        "tp event request:tp",
        "tp param trusted type set<Avatar>",
        "tp action accept $ev",
        "tp pause key $params.trusted",
    ]);
    let reason = rig.err("tp enable");
    assert!(reason.contains("`set<Avatar>`"), "{reason}");
    rig.set(&["tp pause key $params.trusted.count()"]);
    assert_eq!(rig.run("tp enable"), Ok("handler tp: enabled".to_string()));
    assert!(rig.ok("tp show").contains("$params.trusted.count()"));
}

#[test]
fn a_global_count_on_either_side_and_as_a_pause_key() {
    let mut rig = Rig::new();
    guests(&mut rig, 2);
    rig.set(&[
        "greet event im:avatar",
        "greet filter add $globals.guests.count() >= 2",
        "greet param most type int",
        "greet param most set 3",
        "greet filter add $params.most > $globals.guests.count()",
        "greet pause key $globals.guests.count()",
        "greet pause period 1h",
        "greet action im $ev.sender full",
        "greet enable",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    // The same count is one pause; another count is another.
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    rig.global_ok(&format!("guests remove {}", avatar(2).0));
    rig.global_ok(&format!("guests add {}", avatar(9).0));
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    rig.global_ok(&format!("guests add {}", avatar(10).0));
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0, "three is too many");
}

#[test]
fn a_set_an_enabled_handler_only_counts_is_in_use() {
    let mut rig = Rig::new();
    guests(&mut rig, 1);
    rig.set(&[
        "greet event im:avatar",
        "greet filter add $globals.guests.count() > 0",
        "greet action im $ev.sender hello",
        "greet enable",
    ]);
    let reason = rig.global_err("guests delete");
    assert!(
        reason.contains("the enabled handler `greet` reads the global `guests`") && reason.contains("`handler greet disable`"),
        "{reason}"
    );
    let reason = rig.global_err("guests type set<Group>");
    assert!(reason.contains("`global guests clear`"), "{reason}");
    rig.global_ok("guests clear");
    let reason = rig.global_err("guests type set<Group>");
    assert!(reason.contains("`greet`"), "{reason}");
    rig.ok("greet disable");
    rig.global_ok("guests delete");
}

#[test]
fn the_words_the_readme_quotes() {
    assert_eq!(
        enabling("im", "$ev.text.count() > 100"),
        Err(
            "test 1 of `greet`: `$ev.text.count()`: `count()` gives how many values a list holds, and is for a list \
             and a set: `text` is a `string`"
                .to_string()
        )
    );
    let mut rig = Rig::new();
    rig.global_ok("seen type int");
    assert_eq!(
        rig.global_err("seen add 1"),
        "the global `seen` has no value to count on: `global seen set VALUE` gives it one"
    );
    rig.global_ok("seen set 4");
    assert_eq!(rig.global_ok("seen add 1"), "global seen = 5");
    assert_eq!(
        rig.global_err("seen add 1 2"),
        "the global `seen` is an `int`, which is counted on by one value, not 2"
    );
    rig.global_ok("tips type amount");
    rig.global_ok("tips set 100");
    assert_eq!(rig.global_ok("tips add 250"), "global tips = 350");
    assert_eq!(
        rig.global_err("tips remove 400"),
        "the global `tips` is an `amount`, which cannot hold 350 - 400: it is still 350"
    );
}

// ------------------------------------------- after a list the bot keeps

/// Ten avatars other than Jane Doe and John Roe.
fn others(count: u128) -> Vec<Uuid> {
    (1..=count).map(|n| Uuid::from_u128(0x5000 + n)).collect()
}

/// A rig whose bot knows the friends, Jane Doe among them, and not yet
/// the avatar's groups.
fn after_login() -> Rig {
    let mut rig = Rig::new();
    rig.sight.friends = Some(vec![jane()]);
    rig
}

fn groups_listed() -> Option<Vec<Uuid>> {
    Some(vec![super::requests::builders()])
}

/// The lines of the log that tell of a lookup that failed or of an event
/// turned away.
fn failures(rig: &mut Rig) -> Vec<String> {
    let failed = |line: &String| line.contains(": lookup of ") || line.contains(": turned away ");
    rig.log().into_iter().filter(failed).collect()
}

#[test]
fn a_crowd() {
    // Scenario "A crowd" of "The count of a list the bot keeps".
    let mut rig = Rig::new();
    rig.set(&[
        "busy event im:avatar",
        "busy filter add $nearby.avatars.count() >= 10",
        "busy action im $ev.sender \"not now\"",
        "busy enable",
    ]);
    rig.sight.nearby = Some(others(10));
    rig.fire(&johns("hi"));
    assert_eq!(rig.sent(), [pair("busy", "not now")]);
    rig.sight.nearby = Some(others(9));
    rig.fire(&johns("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
}

#[test]
fn a_count_in_a_message() {
    // Scenario "In a message".
    let mut rig = Rig::new();
    rig.set(&[
        "here event im:avatar",
        "here action im $ev.sender $nearby.avatars.count().into<string>() here",
        "here enable",
    ]);
    rig.sight.nearby = Some(others(3));
    rig.fire(&johns("how many?"));
    assert_eq!(rig.sent(), [pair("here", "3 here")]);
}

#[test]
fn a_count_waits_for_the_list() {
    // Scenario "Waited for".
    let mut rig = after_login();
    rig.set(&[
        "clubs event im:avatar",
        "clubs filter add $groups.count() > 0",
        "clubs action im $ev.sender member",
        "clubs enable",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [Lookup::Groups]);
    rig.later(1);
    rig.sight.groups = groups_listed();
    rig.looked_up(Lookup::Groups, Ok(Found::Listed));
    assert_eq!(rig.sent(), [pair("clubs", "member")]);
    assert_eq!(failures(&mut rig), [] as [String; 0]);
}

#[test]
fn quick_counts_the_list_as_it_is() {
    // Scenario "As it is".
    let mut rig = after_login();
    rig.set(&[
        "clubs event im:avatar",
        "clubs filter add $groups.quick().count() >= 0",
        "clubs action im $ev.sender member",
        "clubs enable",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0, "the count is null");
    assert_eq!(rig.lookups(), [] as [Lookup; 0], "nothing is waited for");
    assert_eq!(failures(&mut rig), [] as [String; 0]);
}

#[test]
fn a_count_of_a_list_that_does_not_come() {
    // Scenario "A list that does not come".
    let mut rig = after_login();
    rig.set(&[
        "clubs event im:avatar",
        "clubs filter add $groups.count() >= 0",
        "clubs action im $ev.sender member",
        "clubs enable",
    ]);
    rig.fire(&janes("hi"));
    rig.later(5);
    rig.looked_up(Lookup::Groups, Err(too_late(NAME_WAIT)));
    assert_eq!(rig.count(), 0);
    assert_eq!(
        failures(&mut rig),
        ["handler clubs: lookup of `$groups.count()` failed: the grid did not answer within 5s"]
    );
}

#[test]
fn must_turns_the_event_away_where_the_count_does_not_come() {
    // Scenario "Must".
    let mut rig = after_login();
    rig.set(&[
        "clubs event im:avatar",
        "clubs filter add $groups.must().count() >= 0",
        "clubs action im $ev.sender member",
        "clubs enable",
    ]);
    rig.fire(&janes("hi"));
    rig.looked_up(Lookup::Groups, Err(too_late(NAME_WAIT)));
    assert_eq!(rig.count(), 0);
    assert_eq!(
        failures(&mut rig),
        ["handler clubs: turned away im:avatar: `$groups.must().count()` is absent"]
    );
}

#[test]
fn no_friends() {
    // Scenario "No friends".
    for test in ["$friends.count() == 0", "$friends is empty"] {
        let mut rig = Rig::new();
        rig.sight.friends = Some(Vec::new());
        rig.set(&[
            "lonely event im:avatar",
            &format!("lonely filter add {test}"),
            "lonely action im $ev.sender alone",
            "lonely enable",
        ]);
        rig.fire(&janes("hi"));
        assert_eq!(rig.count(), 1, "{test}");
        rig.sight.friends = Some(vec![jane()]);
        rig.fire(&janes("hi"));
        assert_eq!(rig.count(), 0, "{test}");
    }
}

#[test]
fn a_count_in_a_pause_key() {
    // Scenario "In a pause key".
    let mut rig = Rig::new();
    rig.set(&[
        "busy event im:avatar",
        "busy action im $ev.sender \"not now\"",
        "busy pause period 1h",
    ]);
    rig.ok("busy pause key $nearby.avatars.count()");
    assert_eq!(rig.run("busy enable"), Ok("handler busy: enabled".to_string()));
    rig.sight.nearby = Some(others(2));
    rig.fire(&johns("hi"));
    rig.fire(&johns("again"));
    assert_eq!(rig.count(), 1, "the pause runs for 2");
    rig.sight.nearby = Some(others(3));
    rig.fire(&johns("three"));
    assert_eq!(rig.count(), 1, "3 is another key");
    assert!(rig.ok("busy show").contains("key: $nearby.avatars.count()"));
}

#[test]
fn a_count_is_no_list() {
    // Scenario "A count is no list".
    let mut rig = Rig::new();
    rig.ok("tp event request:tp");
    for list in ["$friends", "$groups.get()", "$nearby.avatars"] {
        let reason = rig.err(&format!("tp filter add $ev.sender in {list}.count()"));
        assert!(reason.contains("`count()` gives an `int`"), "{reason}");
        assert!(reason.contains("the right of `in` and `not in` is a list"), "{reason}");
    }
}

#[test]
fn nothing_follows_the_count_of_a_kept_list_but_a_cast() {
    // Scenario "After count of a list the bot keeps" of "What count() may
    // follow".
    let mut rig = made("im:avatar", &[]);
    rig.ok("greet filter add $friends.count().name == x");
    let reason = rig.err("greet enable");
    assert!(reason.contains("nothing follows `count()` but `into<T>()`"), "{reason}");
    // A cast follows it.
    let mut rig = made("im:avatar", &["greet filter add $friends.count().into<string>() == 3"]);
    assert_eq!(rig.run("greet enable"), Ok("handler greet: enabled".to_string()));
}

#[test]
fn the_count_of_a_kept_list_in_a_command() {
    // Scenario "The count of a list the bot keeps" of "Values in a
    // command".
    let mut rig = Rig::new();
    rig.set(&["busy event im:avatar", "busy action im $ev.sender \"not now\""]);
    rig.ok("busy filter add $nearby.avatars.count() >= 10");
    assert_eq!(rig.run("busy enable"), Ok("handler busy: enabled".to_string()));
}

#[test]
fn a_count_of_a_kept_list_is_shown_as_it_was_written() {
    let mut rig = Rig::new();
    rig.set(&[
        "shown event im:avatar",
        "shown action im $ev.sender $friends.count().into<string>() friends",
    ]);
    let words = [
        "$friends.count() > 1",
        "$groups.quick().count() >= 0",
        "$groups.get().count() == 1",
        "$nearby.avatars.must().count() < 3",
        "${nearby.avatars.count()} > 0",
    ];
    for test in words {
        rig.ok(&format!("shown filter add {test}"));
    }
    rig.ok("shown pause key $nearby.avatars.count()");
    let shown = rig.ok("shown show");
    for test in &words[..4] {
        assert!(shown.contains(test), "{test}: {shown}");
    }
    assert!(shown.contains("$nearby.avatars.count() > 0"), "{shown}");
    assert!(shown.contains("  im $ev.sender $friends.count().into<string>() friends"), "{shown}");
    assert!(shown.contains("key: $nearby.avatars.count()"), "{shown}");
    // And each reads again as the same value.
    for word in ["$friends.count()", "$groups.quick().count()", "$nearby.avatars.must().count()"] {
        let read = Word::read(word).unwrap();
        assert_eq!(read.to_string(), word);
        assert_eq!(Word::read(&read.to_string()), Ok(read));
    }
}
