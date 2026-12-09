//! `ding` in an action: how its file and sinks are read when the action
//! is set, what `enable` checks of the file, and the request a firing
//! gives the bot.

use super::*;
use russel_core::ding::Sink;

fn ding(file: &str, sinks: &[Sink]) -> Request {
    Request::Ding {
        file: file.to_string(),
        sinks: sinks.to_vec(),
    }
}

/// Makes the handler `name` for `event` with these lines after its
/// event, and enables it.
fn made(rig: &mut Rig, name: &str, event: &str, lines: &[&str]) {
    rig.ok(&format!("{name} event {event}"));
    for line in lines {
        rig.ok(&format!("{name} {line}"));
    }
    rig.ok(&format!("{name} enable"));
}

/// The commands the stand-in answered at once since the last look.
fn handed(rig: &mut Rig) -> Vec<(String, Request)> {
    std::mem::take(&mut rig.given)
}

#[test]
fn a_ding_is_for_an_action_and_shown_as_written() {
    // Scenario "A ding is for an action".
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    for line in [
        "ding message-new-instant.ogg local web",
        "ding bell.ogg web",
        "ding $params.tone local",
        "ding \"with space.ogg\" local",
    ] {
        assert_eq!(rig.ok(&format!("greet action {line}")), format!("handler greet: action: {line}"));
        assert!(rig.ok("greet show").contains(&format!("\n  {line}")), "{line}");
    }
    // A sink given twice is shown once.
    rig.ok("greet action ding bell.ogg web web local");
    assert!(rig.ok("greet show").contains("\n  ding bell.ogg web local"));
}

#[test]
fn a_sink_is_written_out_and_known() {
    // Scenarios "Unknown sink" and "A sink as a value".
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    let reason = rig.err("greet action ding bell.ogg speaker");
    assert!(
        reason.contains("`speaker`") && reason.contains("`local`") && reason.contains("`web`"),
        "{reason}"
    );
    let reason = rig.err("greet action ding bell.ogg $params.sink");
    assert!(reason.contains("a sink of `ding` is written out"), "{reason}");
    for bad in ["ding", "ding bell.ogg"] {
        let reason = rig.err(&format!("greet action {bad}"));
        assert!(reason.contains("`ding FILE SINK [SINK...]`"), "{bad}: {reason}");
    }
    // Nothing was set: the handler has no action.
    assert!(!rig.ok("greet show").contains("ding"));
}

#[test]
fn a_ding_rings_for_every_message() {
    // Scenario "A ding for every message".
    let mut rig = Rig::new();
    made(&mut rig, "greet", "im:avatar", &["action ding message-new-instant.ogg local"]);
    rig.fire(&janes("hi"));
    rig.fire(&janes("again"));
    let one = || ("greet".to_string(), ding("message-new-instant.ogg", &[Sink::Local]));
    assert_eq!(handed(&mut rig), [one(), one()]);
}

#[test]
fn the_file_may_be_a_text_value() {
    // Scenario "The file as a parameter".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param tone type string",
        "greet param tone set bell.ogg",
        "greet action ding $params.tone web",
        "greet enable",
    ]);
    rig.fire(&janes("hi"));
    rig.ok("greet param tone set chime.wav");
    rig.fire(&janes("hi"));
    // A template is a text too.
    made(&mut rig, "named", "im:avatar", &["action ding $\"${ev.text}.ogg\" local web"]);
    rig.fire(&janes("bell"));
    assert_eq!(
        handed(&mut rig),
        [
            ("greet".to_string(), ding("bell.ogg", &[Sink::Web])),
            ("greet".to_string(), ding("chime.wav", &[Sink::Web])),
            // `greet` rings too, with the tone it has now.
            ("greet".to_string(), ding("chime.wav", &[Sink::Web])),
            ("named".to_string(), ding("bell.ogg", &[Sink::Local, Sink::Web])),
        ]
    );
}

#[test]
fn a_file_that_is_no_text_is_refused_by_enable() {
    let mut rig = Rig::new();
    rig.set(&["greet event im:avatar", "greet action ding $ev.sender local"]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`string` is asked for"), "{reason}");
    rig.set(&["greet param n type int", "greet param n set 3", "greet action ding $params.n local"]);
    assert!(rig.err("greet enable").contains("`string` is asked for"));
}

#[test]
fn a_ding_that_is_refused_is_tried_and_the_action_goes_on() {
    // Scenario "A file that is missing when it fires".
    let mut rig = Rig::new();
    made(
        &mut rig,
        "greet",
        "im:avatar",
        &["action \"\ntry ding gone.ogg local\nim $ev.sender hello\n\""],
    );
    rig.given_refusal = Some("`gone.ogg` is not in the sounds directory");
    rig.fire(&janes("hi"));
    assert_eq!(handed(&mut rig), [("greet".to_string(), ding("gone.ogg", &[Sink::Local]))]);
    assert_eq!(rig.sent(), [("greet".to_string(), "hello".to_string())]);
    let log = rig.log();
    assert!(
        log.iter().any(|line| line.contains("`gone.ogg` is not in the sounds directory")),
        "{log:?}"
    );
}
