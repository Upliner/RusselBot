//! A value in braces: `${X}` read as `$X` wherever a value and a list
//! the bot keeps stand, what the braces have to hold, the arguments
//! between the brackets of a method in braces, and how `show` gives a
//! value that was written in them.

use super::requests::{jane_doe, tp};
use super::*;
use russel_core::perms;

impl Rig {
    /// Carries out `handler` with these arguments as `rslbot ctl` passes
    /// them on: not split again.
    pub(super) fn ctl(&mut self, args: &[&str]) -> Result<String, String> {
        let args: Vec<String> = ["handler"].iter().chain(args).map(|arg| arg.to_string()).collect();
        match Request::decode(request_line(&args).as_bytes())? {
            Request::Handler(request) => self.handlers.command(request, self.now),
            other => panic!("{args:?}: not a handler command: {other:?}"),
        }
    }

    fn ctl_err(&mut self, args: &[&str]) -> String {
        match self.ctl(args) {
            Err(reason) => reason,
            Ok(answer) => panic!("{args:?}: expected an error, got: {answer}"),
        }
    }
}

/// The filter of `name` as `show` gives it: the line after `filter:`.
fn shown_test(rig: &mut Rig, name: &str) -> String {
    let shown = rig.ok(&format!("{name} show"));
    let mut lines = shown.lines().skip_while(|line| !line.starts_with("filter:")).skip(1);
    lines.next().unwrap_or_default().trim_start().to_string()
}

// ------------------------------------------------- a value in braces

#[test]
fn a_value_in_braces_is_the_value() {
    // Scenario "The same value".
    for action in ["im ${ev.sender} ${params.message}", "im $ev.sender $params.message"] {
        let mut rig = Rig::new();
        rig.set(&[
            "greet event im:avatar",
            "greet param message type string",
            "greet param message set back in an hour",
            &format!("greet action {action}"),
            "greet enable",
        ]);
        rig.fire(&janes("hi"));
        assert_eq!(rig.sent(), [pair("greet", "back in an hour")], "{action}");
    }
}

#[test]
fn braces_read_as_the_bare_form() {
    for (braced, bare) in [
        ("${ev}", "$ev"),
        ("${ev.sender.name.lower()}", "$ev.sender.name.lower()"),
        ("${me.state.position.z}", "$me.state.position.z"),
        ("${params.seen.count()}", "$params.seen.count()"),
        ("${parent.params.message}", "$parent.params.message"),
        ("${friends.ready()}", "$friends.ready()"),
        ("${nearby.avatars.ready()}", "$nearby.avatars.ready()"),
        ("${ev.time.zone(UTC).hour}", "$ev.time.zone(UTC).hour"),
    ] {
        assert_eq!(Word::read(braced), Word::read(bare), "{braced}");
        assert!(Word::read(braced).is_ok(), "{braced}");
    }
    for (braced, bare) in [
        ("${friends}", "$friends"),
        ("${groups.get()}", "$groups.get()"),
        ("${nearby.avatars}", "$nearby.avatars"),
        ("${params.trusted}", "$params.trusted"),
    ] {
        assert_eq!(Listed::read(braced), Listed::read(bare), "{braced}");
        assert!(Listed::read(braced).is_ok(), "{braced}");
    }
    // A list the bot keeps is no value in braces either.
    let reason = Word::read("${friends}").unwrap_err();
    assert!(reason.contains("`$friends` is a list the bot keeps and no value"), "{reason}");
}

#[test]
fn a_list_the_bot_keeps_in_braces() {
    // Scenario "A list the bot keeps".
    let mut rig = Rig::new();
    rig.sight.friends = Some(vec![jane()]);
    rig.ok("friends_tp event request:tp");
    rig.ok("friends_tp filter add ${ev.sender} in ${friends}");
    rig.ok("friends_tp action accept $ev");
    rig.ok("friends_tp enable");
    rig.asked(jane_doe(), tp());
    assert!(rig.acted());
    let john = perms::Sender::Avatar {
        id: john(),
        name: "John Roe".to_string(),
    };
    rig.asked(john, tp());
    assert!(!rig.acted());
    // On the left of `is empty`, as without braces.
    rig.ok("friends_tp disable");
    rig.ok("friends_tp filter add ${friends} is not empty");
    rig.ok("friends_tp enable");
    rig.asked(jane_doe(), tp());
    assert!(rig.acted());
}

#[test]
fn nothing_follows_the_closing_brace() {
    // Scenario "Something after the brace".
    let mut rig = Rig::new();
    rig.ok("help event im");
    let reason = rig.err("help filter add ${ev.text}.lower() contains help");
    assert!(reason.contains("`${ev.text}.lower()`"), "{reason}");
    assert!(reason.contains("the braces hold the whole value"), "{reason}");
    assert!(rig.ok("help show").contains("filter: none"));
}

#[test]
fn braces_around_no_value() {
    // Scenario "Braces around no value".
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    let reason = rig.err("greet action say ${hello}");
    assert!(reason.contains("`${hello}`") && reason.contains("a value is `$ev`"), "{reason}");
    for word in ["${5}", "${}", "${ev.sender name}", "${event.sender}"] {
        let reason = rig.ctl_err(&["greet", "action", "say", word]);
        assert!(
            reason.contains(&format!("`{word}`")) && reason.contains("is no value"),
            "{word}: {reason}"
        );
    }
    // Braces that are not closed are no value in a handler's command.
    let reason = rig.err("greet action say the price is ${5 or so");
    assert!(reason.contains("`${5`") && reason.contains("are closed with `}`"), "{reason}");
    // In the middle of a word it is a word; between double quotes it
    // starts the argument as without them.
    assert_eq!(rig.ok("greet action say a${b c}"), "handler greet: action: say a${b c}");
    let reason = rig.err("greet action say \"${d}\"");
    assert!(reason.contains("`${d}` is no value"), "{reason}");
}

#[test]
fn braces_in_an_expression() {
    // Scenario "Braces in an expression".
    let mut rig = Rig::new();
    rig.ok("help event im");
    rig.ok("help filter expression not ( ${ev.text.lower()} contains help )");
    assert_eq!(shown_test(&mut rig, "help"), "1. not ( $ev.text.lower() contains help )");
}

#[test]
fn a_braced_value_as_a_pause_key() {
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet pause key ${ev.sender.name.lower()}"]);
    assert!(rig.ok("greet show").contains("key: $ev.sender.name.lower()"));
}

#[test]
fn show_gives_a_braced_value_without_braces() {
    // Scenario "Braces and blanks" of "A braced value as show gives it".
    let mut rig = Rig::new();
    rig.ok("morning event timer");
    rig.ok("morning filter add ${ev.time.zone( \"UTC\" ).hour} == 8");
    assert_eq!(shown_test(&mut rig, "morning"), "1. $ev.time.zone(UTC).hour == 8");
    rig.ok("morning filter add $ev.time.zone(UTC).hour == 8");
    let shown = rig.ok("morning show");
    assert!(shown.contains("2. $ev.time.zone(UTC).hour == 8"), "{shown}");
}

// ---------------------------------------------- arguments of a method

#[test]
fn a_quoted_zone_with_blanks_around_it() {
    // Scenario "A quoted zone with blanks around it".
    assert_eq!(Word::read("${ev.time.zone( \"UTC\" ).hour}"), Word::read("$ev.time.zone(UTC).hour"));
    assert_eq!(Word::read("${ev.time.zone(\t\"+01:00\" )}"), Word::read("$ev.time.zone(+01:00)"));
    let mut rig = Rig::new();
    rig.set(&[
        "morning event timer",
        "morning rate pace 1m",
        "morning filter add ${ev.time.zone( \"UTC\" ).hour} == 8",
        "morning action say Good morning",
    ]);
    assert_eq!(rig.ok("morning enable"), "handler morning: enabled");
}

#[test]
fn a_value_in_braces_from_rslbot_ctl() {
    // `rslbot ctl handler morning filter add '${ev.time.zone( "UTC" ).hour}' == 8`
    let mut rig = Rig::new();
    rig.ok("morning event timer");
    rig.ctl(&["morning", "filter", "add", "${ev.time.zone( \"UTC\" ).hour}", "==", "8"])
        .unwrap();
    assert_eq!(shown_test(&mut rig, "morning"), "1. $ev.time.zone(UTC).hour == 8");
}

#[test]
fn blanks_need_braces() {
    // Scenario "Blanks need braces".
    let mut rig = Rig::new();
    rig.ok("morning event timer");
    assert!(rig.run("morning filter add $ev.time.zone( UTC ).hour == 8").is_err());
    assert!(rig.ok("morning show").contains("filter: none"));
    // As one argument, from `rslbot ctl`.
    let reason = rig.ctl_err(&["morning", "filter", "add", "$ev.time.zone( UTC ).hour", "==", "8"]);
    assert!(reason.contains("written in braces"), "{reason}");
}

#[test]
fn a_method_is_given_what_it_takes() {
    let mut rig = Rig::new();
    rig.ok("morning event timer");
    rig.ok("help event im");
    // Scenario "One argument too many".
    let reason = rig.ctl_err(&["morning", "filter", "add", "${ev.time.zone(UTC, SLT).hour}", "==", "8"]);
    assert!(reason.contains("`zone()` takes one zone"), "{reason}");
    // Scenario "A method that takes none".
    let reason = rig.ctl_err(&["help", "filter", "add", "${ev.text.lower(x)}", "contains", "help"]);
    assert!(reason.contains("`lower()` takes no argument"), "{reason}");
    // Scenario "A value as the zone, in braces".
    let reason = rig.ctl_err(&["morning", "filter", "add", "${ev.time.zone($params.tz).hour}", "==", "8"]);
    assert!(reason.contains("a zone is written out"), "{reason}");
    // Scenario "Brackets left open".
    let reason = rig.ctl_err(&["morning", "filter", "add", "${ev.time.zone(UTC.hour}", "==", "8"]);
    assert!(
        reason.contains("`${ev.time.zone(UTC.hour}`") && reason.contains("the bracket after `zone` is not closed"),
        "{reason}"
    );
    // No zone at all.
    let reason = rig.ctl_err(&["morning", "filter", "add", "${ev.time.zone( ).hour}", "==", "8"]);
    assert!(reason.contains("`zone()` takes a zone between its brackets"), "{reason}");
    assert!(rig.ok("morning show").contains("filter: none"));
}

#[test]
fn arguments_are_split_at_commas_outside_quotes() {
    assert_eq!(
        read_args("x", r#" "a\"b, c" , d ,"e\\f" "#, true).unwrap(),
        [
            Arg::Written("a\"b, c".to_string()),
            Arg::Written("d".to_string()),
            Arg::Written("e\\f".to_string())
        ]
    );
    // A value is kept as a value.
    assert_eq!(
        read_args("x", "$params.tz", true).unwrap(),
        [Arg::Value(Word::Var {
            home: Home::Params,
            name: "tz".to_string(),
            path: vec![],
        })]
    );
    assert!(read_args("x", "$5", true).unwrap_err().contains("is no value"));
    assert_eq!(read_args("x", " ", true).unwrap(), []);
    // A quote in a zone between quotes is the zone's.
    let reason = Word::read(r#"${ev.time.zone("U\"TC").hour}"#).unwrap_err();
    assert!(reason.contains("U\"TC"), "{reason}");
}

#[test]
fn a_method_written_bare_takes_what_it_takes_too() {
    // `lower()` takes nothing, with braces or without.
    let mut rig = Rig::new();
    rig.ok("help event im");
    let reason = rig.err("help filter add $ev.text.lower(x) contains help");
    assert!(reason.contains("`lower()` takes no argument"), "{reason}");
    let reason = rig.err("help filter add $ev.time.zone(UTC,SLT).hour == 8");
    assert!(reason.contains("`zone()` takes one zone"), "{reason}");
}
