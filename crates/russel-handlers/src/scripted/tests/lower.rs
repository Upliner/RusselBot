//! `lower()`, the method of a text: where it may stand and what it may
//! follow, a text in lower case in a test, a pause key and an action,
//! a lazy text read through it, and a written word against it.

use super::*;
use russel_core::events::{Found, Lookup, MoveKind, Moved};
use russel_core::lookups::too_late;
use russel_core::msglog::NAME_WAIT;
use russel_protocol::names::Names;
use russel_protocol::surroundings::Location;

/// Jane Doe's names, with the display name `display`.
pub(super) fn janes_names(display: &str) -> (Lookup, Outcome) {
    let names = Names {
        legacy: "Jane Doe".to_string(),
        display: display.to_string(),
    };
    (Lookup::Names(jane()), Ok(Found::Names(names)))
}

/// The operator's `tp 128 128 25 REGION`.
fn tp_to(region: &str) -> Event {
    Event::Moved(Moved {
        time: 1_700_000_000,
        kind: MoveKind::Tp,
        by: SentBy::Operator,
        handler: None,
        sender: None,
        to: Some(Location {
            region: region.to_string(),
            position: [128.0, 128.0, 25.0],
        }),
        object: None,
    })
}

/// A rig with the disabled handler `greet` for `event` with these lines
/// and an action.
fn made(event: &str, lines: &[&str]) -> Rig {
    let mut rig = Rig::new();
    rig.set(&[&format!("greet event {event}"), "greet action im jane.doe seen"]);
    rig.set(lines);
    rig
}

/// What `enable` answers for `greet` for `event` with the one test
/// `test`.
fn enabling(event: &str, test: &str) -> Result<String, String> {
    let mut rig = made(event, &[&format!("greet filter add {test}")]);
    rig.run("greet enable")
}

/// The texts of `events` that `greet` for `event` with this test acts
/// on.
fn holds_for<'a>(event: &str, test: &str, texts: &[&'a str]) -> Vec<&'a str> {
    let mut rig = made(event, &[&format!("greet filter add {test}"), "greet enable"]);
    let mut held = Vec::new();
    for text in texts {
        rig.fire(&janes(text));
        if rig.count() > 0 {
            held.push(*text);
        }
    }
    held
}

// ------------------------------------------------ where lower() stands

#[test]
fn a_parameter_takes_lower_itself() {
    // Scenario "A parameter in lower case" of "Values in a command".
    let mut rig = Rig::new();
    rig.set(&[
        "help event im",
        "help action im jane.doe seen",
        "help param word type string",
        "help param word set Help",
    ]);
    rig.ok("help filter add $ev.text.lower() contains $params.word.lower()");
    rig.ok("help enable");
    rig.fire(&janes("HELP me"));
    assert_eq!(rig.count(), 1);
    rig.fire(&janes("hello"));
    assert_eq!(rig.count(), 0);
    // Any other step after a parameter is refused.
    rig.ok("help disable");
    // A field or a lazy method is read, and `enable` refuses it after a
    // `string`, as "A field after a text" says.
    for word in ["$params.word.get()", "$params.word.x"] {
        rig.ok(&format!("help action im jane.doe {word}"));
        let reason = rig.err("help enable");
        let said = format!("`{word}`: nothing follows a `string` parameter but `lower()` and `into<T>()`");
        assert!(reason.ends_with(&said), "{reason}");
    }
    assert_eq!(
        rig.err("help action im jane.doe $params.word.lower().x"),
        "`$params.word.lower().x`: `lower()` gives a `string`, which has no `x`: nothing follows `lower()` but \
         `into<T>()`"
    );
}

#[test]
fn a_name_before_parentheses_is_one_of_the_five() {
    // Scenario "No such method" of "Where a method may stand".
    let mut rig = made("im:avatar", &[]);
    assert_eq!(
        rig.err("greet filter add $ev.sender.display_name.fetch() == JD"),
        "`$ev.sender.display_name.fetch()`: `fetch()` is no method; the methods are `quick()`, `get()`, `must()` \
         and `ready()` of a lazy field, `lower()` of a text, `count()` of a list or a set, `find()` and `find_quick()` \
         of a list the bot keeps, `scan()` of `$nearby.objects`, `by_name()`, `by_uuid()` and `lookup()` of \
         `$grid.avatars`, `$grid.groups` and `$nearby.objects`, `zone(ZONE)` of a `time`, and `into<T>()` of a value"
    );
    // `lower()` is one of them, in a test, a pause key and an action.
    rig.ok("greet filter add $ev.text.lower() == hi");
    rig.ok("greet pause key $ev.sender.name.lower()");
    rig.ok("greet action im $ev.sender $ev.text.lower()");
}

#[test]
fn lower_is_shown_as_written() {
    let mut rig = made(
        "im",
        &[
            "greet param word type string",
            "greet filter add $ev.text.lower() contains $params.word.lower()",
            "greet pause key $ev.text.lower()",
            "greet action im $ev.sender $ev.text.lower() $params.word.lower()",
        ],
    );
    let shown = rig.ok("greet show");
    assert!(shown.contains("  1. $ev.text.lower() contains $params.word.lower()\n"), "{shown}");
    assert!(shown.contains("key: $ev.text.lower()"), "{shown}");
    assert!(shown.contains("  im $ev.sender $ev.text.lower() $params.word.lower()"), "{shown}");
}

#[test]
fn lower_follows_a_text_and_nothing_follows_it() {
    // Scenario "Not a text" of "What lower() may follow".
    assert_eq!(
        enabling("im:avatar", "$ev.sender.lower() == \"jane doe\""),
        Err(
            "test 1 of `greet`: `$ev.sender.lower()`: `lower()` gives a text in lower case, and `sender` is an \
             `Avatar`, not a `string`"
                .to_string()
        )
    );
    assert!(enabling("im:avatar", "$ev.sender.name.lower() == \"jane doe\"").is_ok());
    // Scenario "A list of values".
    assert_eq!(
        enabling("dialog", "$ev.buttons.lower() contains yes"),
        Err(
            "test 1 of `greet`: `$ev.buttons.lower()`: `lower()` gives a text in lower case, and `buttons` is a \
             `list<string>`, not a `string`"
                .to_string()
        )
    );
    // A number.
    assert_eq!(
        enabling("request:group", "$ev.fee.lower() == 0"),
        Err(
            "test 1 of `greet`: `$ev.fee.lower()`: `lower()` gives a text in lower case, and `fee` is an \
             `amount`, not a `string`"
                .to_string()
        )
    );
    // A parameter of another type.
    let mut rig = made(
        "im",
        &[
            "greet param word type int",
            "greet param word set 3",
            "greet filter add $ev.text.lower() contains $params.word.lower()",
        ],
    );
    assert_eq!(
        rig.err("greet enable"),
        "test 1 of `greet`: `$params.word.lower()`: `lower()` gives a text in lower case, and `word` is an `int`, \
         not a `string`"
    );
    // Scenario "After lower".
    assert_eq!(
        enabling("im", "$ev.text.lower().lower() == hello"),
        Err(
            "test 1 of `greet`: `$ev.text.lower().lower()`: `lower()` gives a `string`, which has no `lower()`: \
             nothing follows `lower()` but `into<T>()`"
                .to_string()
        )
    );
    assert_eq!(
        enabling("im", "$ev.text.lower().get() == hello"),
        Err(
            "test 1 of `greet`: `$ev.text.lower().get()`: `lower()` gives a `string`, which has no `get()`: \
             nothing follows `lower()` but `into<T>()`"
                .to_string()
        )
    );
    // A path that starts with it.
    assert_eq!(
        enabling("im", "$ev.lower() == hello"),
        Err(
            "test 1 of `greet`: `$ev.lower()`: `lower()` follows no field: it is a method of a text, written \
             after a `string`"
                .to_string()
        )
    );
    // In an action and a pause key, as in a test.
    let mut rig = made("im:avatar", &["greet action im $ev.sender $ev.sender.lower()"]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`sender` is an `Avatar`, not a `string`"), "{reason}");
    let mut rig = made("im:avatar", &["greet pause key $ev.sender.lower()"]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`sender` is an `Avatar`, not a `string`"), "{reason}");
}

// ------------------------------------------------- text in lower case

#[test]
fn equal_but_for_the_capitals() {
    // Scenario "Equal but for the capitals" of "Text in lower case".
    let texts = ["come home", "Come Home", "COME HOME", "come home now"];
    assert_eq!(
        holds_for("im", "$ev.text.lower() == \"come home\"", &texts),
        ["come home", "Come Home", "COME HOME"]
    );
    // Scenario "Whatever the capitals" of "Tests on text".
    let texts = ["!help me", "!Help", "!HELP ME", "please !help"];
    assert_eq!(
        holds_for("im:avatar", "$ev.text.lower() starts \"!help\"", &texts),
        ["!help me", "!Help", "!HELP ME"]
    );
    // Without `lower()`, letter for letter as before.
    assert_eq!(holds_for("im:avatar", "$ev.text starts \"!help\"", &texts), ["!help me"]);
}

#[test]
fn two_values_in_lower_case() {
    // Scenario "Two values".
    let mut rig = Rig::new();
    rig.set(&[
        "away event moved:tp",
        "away param home type string",
        "away param home set \"Blue Lagoon\"",
        "away filter add $ev.to.region.lower() == $params.home.lower()",
        "away action im jane.doe away",
        "away enable",
    ]);
    rig.fire(&tp_to("blue lagoon"));
    assert_eq!(rig.count(), 1);
    rig.fire(&tp_to("BLUE LAGOON"));
    assert_eq!(rig.count(), 1);
    rig.fire(&tp_to("Blue Bay"));
    assert_eq!(rig.count(), 0);
    // A movement's region against the one the simulator gives.
    assert!(enabling("moved:tp", "$ev.to.region.lower() == $me.state.region.lower()").is_ok());
}

#[test]
fn letters_of_other_alphabets() {
    // Scenario "Letters of other alphabets".
    let texts = ["ПРИВІТ усім", "Привіт", "привет"];
    assert_eq!(
        holds_for("im", "$ev.text.lower() contains привіт", &texts),
        ["ПРИВІТ усім", "Привіт"]
    );
}

#[test]
fn a_text_in_lower_case_in_an_action() {
    // Scenario "In an action".
    let mut rig = Rig::new();
    rig.set(&["echo event im:avatar", "echo action im $ev.sender $ev.text.lower()", "echo enable"]);
    rig.fire(&janes("Hello THERE"));
    assert_eq!(rig.done[0].1, jane().to_string());
    assert_eq!(rig.sent(), [pair("echo", "hello there")]);
}

#[test]
fn a_pause_key_in_lower_case() {
    // Scenario "A pause key".
    let mut rig = greeting_with(&["greet pause period 10m", "greet pause key $ev.text.lower()"]);
    rig.fire(&janes("Hello"));
    assert_eq!(rig.count(), 1);
    rig.later(MINUTE);
    rig.fire(&janes("HELLO"));
    assert_eq!(rig.count(), 0);
    rig.fire(&janes("hello there"));
    assert_eq!(rig.count(), 1);
    assert!(rig.ok("greet show").contains("key: $ev.text.lower(), running: 2\n"));
}

#[test]
fn an_absent_text_stays_absent() {
    // Scenario "An absent text".
    use super::requests::{jane_doe, tp};
    let mut rig = Rig::new();
    rig.accepting("x", "request", &["$ev.inviter_name.lower() contains doe"]);
    rig.asked(jane_doe(), tp());
    assert!(!rig.acted());
    let mut rig = Rig::new();
    rig.accepting("x", "request", &["$ev.inviter_name.lower() is null"]);
    rig.asked(jane_doe(), tp());
    assert!(rig.acted());
}

// --------------------------------------------- lower() after a lazy text

#[test]
fn lower_waits_for_a_lazy_text_as_get_does() {
    // Scenario "Waited for".
    let mut rig = made(
        "im:avatar",
        &["greet filter add $ev.sender.display_name.lower() contains doe", "greet enable"],
    );
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    let (lookup, outcome) = janes_names("Jane DOE");
    rig.looked_up(lookup, outcome);
    assert_eq!(rig.count(), 1);
    // And it does not hold for a name without it.
    let mut rig = made(
        "im:avatar",
        &["greet filter add $ev.sender.display_name.lower() contains doe", "greet enable"],
    );
    rig.fire(&janes("hi"));
    let (lookup, outcome) = janes_names("JD");
    rig.looked_up(lookup, outcome);
    assert_eq!(rig.count(), 0);
    // Scenario "As it is": nothing is asked.
    let mut rig = made(
        "im:avatar",
        &[
            "greet filter add $ev.sender.display_name.quick().lower() contains doe",
            "greet enable",
        ],
    );
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.lookups(), [] as [Lookup; 0]);
    assert_eq!(rig.log(), [] as [String; 0]);
}

#[test]
fn must_then_lower_gives_the_firing_up() {
    // Scenario "Must".
    let mut rig = made(
        "im:avatar",
        &["greet action im $ev.sender $ev.sender.display_name.must().lower()", "greet enable"],
    );
    rig.fire(&janes("hi"));
    rig.looked_up(Lookup::Names(jane()), Err(too_late(NAME_WAIT)));
    assert_eq!(rig.count(), 0);
    assert_eq!(
        rig.log(),
        [
            "handler greet: acting on im:avatar",
            "handler greet: gave up on im:avatar: `$ev.sender.display_name.must().lower()` is absent"
        ]
    );
    assert_eq!(rig.state("greet"), "enabled");
    // Where the lookup gives the name, the action sends it in lower case.
    let mut rig = made(
        "im:avatar",
        &["greet action im $ev.sender $ev.sender.display_name.must().lower()", "greet enable"],
    );
    rig.fire(&janes("hi"));
    let (lookup, outcome) = janes_names("Jane DOE");
    rig.looked_up(lookup, outcome);
    assert_eq!(rig.sent(), [pair("greet", "jane doe")]);
}

#[test]
fn lower_does_not_follow_ready() {
    // Scenario "After ready".
    assert_eq!(
        enabling("im:avatar", "$ev.sender.display_name.ready().lower() == true"),
        Err(
            "test 1 of `greet`: `$ev.sender.display_name.ready().lower()`: `ready()` gives a `bool`, which has \
             no `lower()`: nothing follows `ready()`"
                .to_string()
        )
    );
}

// ------------------------------- a written word against lower case

#[test]
fn a_written_capital_against_lower_case_is_refused() {
    // Scenario "A capital on the right", and every operator on text.
    for (op, word, lowered) in [
        ("==", "Help", "help"),
        ("!=", "Stop", "stop"),
        ("contains", "Help", "help"),
        ("starts", "\"!Help me\"", "\"!help me\""),
        ("ends", "ПРИВІТ", "привіт"),
        ("not contains", "Help", "help"),
        ("not starts", "Help", "help"),
        ("not ends", "Help", "help"),
    ] {
        let test = format!("$ev.text.lower() {op} {word}");
        assert_eq!(
            enabling("im", &test),
            Err(format!(
                "test 1 of `greet`: `$ev.text.lower()` is in lower case, so it never has `{word}`: write `{lowered}`"
            )),
            "{test}"
        );
        assert!(enabling("im", &format!("$ev.text.lower() {op} {lowered}")).is_ok(), "{op}");
        // Without `lower()` a capital is accepted as before.
        assert!(enabling("im", &format!("$ev.text {op} {word}")).is_ok(), "{op}");
    }
    // After a parameter and after `$me` too.
    let mut rig = made(
        "im",
        &[
            "greet param word type string",
            "greet param word set x",
            "greet filter add $params.word.lower() == Help",
        ],
    );
    let reason = rig.err("greet enable");
    assert!(
        reason.ends_with("`$params.word.lower()` is in lower case, so it never has `Help`: write `help`"),
        "{reason}"
    );
    assert_eq!(
        enabling("im", "$me.name.lower() starts Russel"),
        Err("test 1 of `greet`: `$me.name.lower()` is in lower case, so it never has `Russel`: write `russel`".to_string())
    );
}

#[test]
fn a_word_with_nothing_to_change_is_accepted() {
    // Scenario "Nothing to change".
    assert!(enabling("im", "$ev.text.lower() starts \"!help 2\"").is_ok());
    assert!(enabling("im", "$ev.text.lower() == \"\"").is_ok());
}

#[test]
fn a_value_on_the_right_is_read_as_it_is() {
    // Scenario "A value is read as it is".
    let mut rig = made(
        "im",
        &[
            "greet param word type string",
            "greet param word set Help",
            "greet filter add $ev.text.lower() contains $params.word",
        ],
    );
    rig.ok("greet enable");
    for text in ["Help me", "HELP me", "help me"] {
        rig.fire(&janes(text));
    }
    assert_eq!(rig.count(), 0);
    rig.set(&[
        "greet disable",
        "greet filter remove 1",
        "greet filter add $ev.text.lower() contains $params.word.lower()",
        "greet enable",
    ]);
    rig.fire(&janes("HELP me"));
    assert_eq!(rig.count(), 1);
}

#[test]
fn a_list_on_the_right_is_read_as_it_is() {
    // Scenario "A list is read as it is".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im",
        "greet param words type set<string>",
        "greet param words add Help",
        "greet action im jane.doe seen",
        "greet filter add $ev.text.lower() in $params.words",
        "greet enable",
    ]);
    rig.fire(&janes("help"));
    assert_eq!(rig.count(), 0);
    rig.ok("greet param words add help");
    rig.fire(&janes("help"));
    assert_eq!(rig.count(), 1);
    rig.fire(&janes("HELP"));
    assert_eq!(rig.count(), 1);
}

#[test]
fn the_check_holds_inside_an_expression() {
    let mut rig = made(
        "im",
        &["greet filter expression ( $ev.text.lower() contains Help or $ev.text == hi )"],
    );
    let reason = rig.err("greet enable");
    assert!(
        reason.ends_with("`$ev.text.lower() contains Help`: `$ev.text.lower()` is in lower case, so it never has `Help`: write `help`"),
        "{reason}"
    );
    let mut rig = made(
        "im",
        &["greet filter expression ( $ev.text.lower() contains help or $ev.text == hi )"],
    );
    rig.ok("greet enable");
    rig.fire(&janes("HELP me"));
    rig.fire(&janes("hi"));
    rig.fire(&janes("Hi"));
    assert_eq!(rig.count(), 2);
}
