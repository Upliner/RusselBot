//! `into<T>()`: a value of one type as one of another, where it may
//! stand and what may follow it, the casts there are, what a value that
//! does not convert gives, and what is refused when it is written and
//! by `enable`.

use super::*;
use russel_core::events::{avatar_state, Found, Lookup};
use russel_core::txlog::Transaction;
use russel_protocol::names::Names;
use russel_protocol::surroundings::Sitting;

fn russel() -> events::Avatar {
    events::Avatar::new(Uuid::from_bytes([0x5e; 16]), "Russel Bot", None)
}

/// A rig whose bot is logged in, standing at a height of `z` metres.
fn standing_at(z: f32) -> Rig {
    let mut rig = Rig::new();
    rig.sight.me = Some(russel());
    rig.sight.friends = Some(Vec::new());
    rig.stands_at(z);
    rig
}

impl Rig {
    fn stands_at(&mut self, z: f32) {
        let at = Some([128.0, 128.0, z]);
        self.sight.state = Some(avatar_state("Blue Lagoon", at, at, false, Sitting::Standing, ""));
    }

    /// The lines said in local chat since the last look.
    fn says(&mut self) -> Vec<String> {
        self.spoken().into_iter().map(|(_, _, _, text)| text).collect()
    }

    /// The amounts paid since the last look.
    fn amounts(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.payments)
            .into_iter()
            .map(|(_, request)| match request {
                Request::Pay { amount, .. } => amount,
                other => panic!("{other:?}"),
            })
            .collect()
    }

    /// Makes `name` for `event` with these lines of `handler` after it.
    fn making(&mut self, name: &str, event: &str, lines: &[&str]) {
        self.ok(&format!("{name} event {event}"));
        for line in lines {
            self.ok(&format!("{name} {line}"));
        }
    }
}

/// A rig with `name` for `event` with these lines, and an action that
/// writes to Jane Doe where the lines have none, enabled.
fn handling(name: &str, event: &str, lines: &[&str]) -> Rig {
    let mut rig = standing_at(25.0);
    rig.making(name, event, lines);
    if !lines.iter().any(|line| line.starts_with("action")) {
        rig.ok(&format!("{name} action im jane.doe seen"));
    }
    rig.ok(&format!("{name} enable"));
    rig
}

/// The texts Jane Doe sends that `greet` for `im:avatar` with this test
/// acts on.
fn holds_for<'a>(test: &str, texts: &[&'a str]) -> Vec<&'a str> {
    let mut rig = handling("greet", "im:avatar", &[&format!("filter add {test}")]);
    let mut held = Vec::new();
    for text in texts {
        rig.fire(&janes(text));
        if rig.count() > 0 {
            held.push(*text);
        }
    }
    held
}

/// What `enable` of `name` for `event` with these lines answers.
fn enabling(name: &str, event: &str, lines: &[&str]) -> Result<String, String> {
    let mut rig = standing_at(25.0);
    rig.making(name, event, lines);
    if !lines.iter().any(|line| line.starts_with("action")) {
        rig.ok(&format!("{name} action im jane.doe seen"));
    }
    rig.run(&format!("{name} enable"))
}

/// A payment to the avatar with no balance reported.
fn no_balance(amount: u64) -> Transaction {
    Transaction {
        balance: None,
        ..paid_by_jane(amount)
    }
}

// ------------------------------------------------------ casting a value

#[test]
fn a_number_in_a_message() {
    // Scenario "A number in a message".
    let mut rig = handling("thanks", "money:received", &["action say Received $ev.amount.into<string>()"]);
    rig.fire(&money_of(&paid_by_jane(250)));
    assert_eq!(rig.says(), ["Received 250"]);
    let reason = enabling("thanks", "money:received", &["action say Received $ev.amount"]).unwrap_err();
    assert!(reason.contains("`amount`") && reason.contains("`string`"), "{reason}");
}

#[test]
fn a_cast_in_a_test() {
    // Scenario "In a test".
    let mut rig = handling(
        "big",
        "money:received",
        &[
            "param limit type int",
            "param limit set 100",
            "filter add $ev.amount.into<int>() > $params.limit",
        ],
    );
    rig.fire(&money_of(&paid_by_jane(250)));
    assert_eq!(rig.count(), 1);
    rig.fire(&money_of(&paid_by_jane(50)));
    assert_eq!(rig.count(), 0);
}

#[test]
fn a_cast_as_a_pause_key() {
    // Scenario "In a pause key".
    let mut rig = standing_at(25.0);
    rig.making(
        "tally",
        "money:received",
        &["pause key $ev.amount.into<int>()", "pause period 1h", "action im jane.doe seen"],
    );
    assert_eq!(rig.ok("tally enable"), "handler tally: enabled");
    assert!(rig.ok("tally show").contains("key: $ev.amount.into<int>()"));
    // One firing for each amount within the pause.
    for amount in [250, 250, 50] {
        rig.fire(&money_of(&paid_by_jane(amount)));
    }
    assert_eq!(rig.count(), 2);
}

#[test]
fn after_a_word_written_out_it_is_part_of_the_word() {
    // Scenario "After a word written out".
    let mut rig = handling("greet", "im:avatar", &["action say 5.into<string>()"]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.says(), ["5.into<string>()"]);
}

#[test]
fn a_lazy_value_is_looked_up_before_it_is_cast() {
    // Scenario "A lazy value".
    let mut rig = handling("greet", "im:avatar", &["filter add $ev.sender.display_name.into<int>() > 5"]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    let names = Names {
        legacy: "Jane Doe".to_string(),
        display: "42".to_string(),
    };
    rig.looked_up(Lookup::Names(jane()), Ok(Found::Names(names)));
    assert_eq!(rig.count(), 1);
}

// ------------------------------------------------------------ the casts

#[test]
fn a_whole_number_as_a_float() {
    // Scenario "A whole number as a float", and "A variable cast" of "A
    // variable as a value".
    let lines = [
        "param floor type int",
        "param floor set 25",
        "filter add $me.state.position.z > $params.floor.into<float>()",
    ];
    let mut rig = handling("club", "im:avatar", &lines);
    rig.stands_at(30.5);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 1);
    rig.stands_at(20.0);
    rig.fire(&janes("hi"));
    assert_eq!(rig.count(), 0);
    let reason = enabling(
        "club",
        "im:avatar",
        &[
            "param floor type int",
            "param floor set 25",
            "filter add $me.state.position.z > $params.floor",
        ],
    )
    .unwrap_err();
    assert!(reason.contains("`float`") && reason.contains("`int`"), "{reason}");
}

#[test]
fn a_float_as_a_whole_number() {
    // Scenario "A float as a whole number".
    let mut rig = handling("high", "im:avatar", &["action say $me.state.position.z.into<int>().into<string>()"]);
    rig.stands_at(25.9);
    rig.fire(&janes("height"));
    rig.stands_at(-0.5);
    rig.fire(&janes("height"));
    assert_eq!(rig.says(), ["25", "0"]);
}

#[test]
fn a_number_into_a_sum() {
    // Scenario "A number into a sum".
    let lines = [
        "param sum type int",
        "param sum set 10",
        "action pay $params.sum.into<amount>() avatar $ev.sender",
    ];
    let mut rig = handling("refund", "im:avatar", &lines);
    rig.fire(&janes("refund"));
    assert_eq!(rig.amounts(), [10]);
}

#[test]
fn numbers_a_uuid_and_a_span_as_text() {
    // Scenario "Numbers, a UUID and a span as text".
    let lines = [
        "param n type int",
        "param n set -3",
        "param f type float",
        "param f set 100.5",
        "param wait type duration",
        "param wait set 90m",
        "action say $params.n.into<string>() $params.f.into<string>() $params.wait.into<string>() $ev.sender.uuid.into<string>()",
    ];
    let mut rig = handling("greet", "im:avatar", &lines);
    let shown = rig.ok("greet param wait show");
    let span = shown.rsplit('\t').next().unwrap();
    assert_eq!(span, "1h30m");
    rig.fire(&janes("hi"));
    assert_eq!(rig.says(), [format!("-3 100.5 {span} {}", jane())]);
}

#[test]
fn a_text_as_a_number() {
    // Scenario "A text as a number".
    assert_eq!(holds_for("$ev.text.into<int>() >= 18", &["21", "7", "18"]), ["21", "18"]);
    // Scenario "A text as a float".
    assert_eq!(
        holds_for("$ev.text.into<float>() < $me.state.position.z", &["-0.5", "30"]),
        ["-0.5"]
    );
    // Scenario "A text as a UUID".
    let bot = russel().uuid.to_string();
    assert_eq!(holds_for("$ev.text.into<uuid>() == $me.uuid", &[&bot, "hello"]), [bot.as_str()]);
}

// --------------------------------------- a value that does not convert

#[test]
fn a_text_that_is_no_number() {
    // Scenario "A text that is no number".
    let mut rig = handling("greet", "im:avatar", &["filter add $ev.text.into<int>() >= 18"]);
    rig.log();
    rig.fire(&janes("hello"));
    assert_eq!(rig.count(), 0);
    assert_eq!(rig.log(), [] as [String; 0]);
    // Scenario "Asked whether it converts".
    let bot = russel().uuid.to_string();
    assert_eq!(holds_for("$ev.text.into<uuid>() is null", &["hello", &bot]), ["hello"]);
    // Scenario "A text read as it is".
    assert_eq!(holds_for("$ev.text.into<float>() > 0", &["1e3", " 5", "5 apples", "5"]), ["5"]);
}

#[test]
fn a_sum_below_nothing() {
    // Scenario "A sum below nothing".
    let lines = [
        "param sum type int",
        "param sum set -5",
        "action pay $params.sum.into<amount>() avatar $ev.sender",
    ];
    let mut rig = handling("refund", "im:avatar", &lines);
    rig.log();
    rig.fire(&janes("refund"));
    assert_eq!(rig.amounts(), [] as [u32; 0]);
    let log = rig.log();
    assert!(
        log.iter()
            .any(|line| line.contains("refund") && line.contains("`$params.sum.into<amount>()`")),
        "{log:?}"
    );
}

#[test]
fn the_cast_of_an_absent_value() {
    // Scenario "The cast of an absent value".
    let mut rig = handling("ledger", "money", &["filter add $ev.balance.into<string>() == 0"]);
    rig.fire(&money_of(&no_balance(250)));
    assert_eq!(rig.count(), 0);
}

// -------------------------------------------------- a cast that is refused

#[test]
fn a_type_that_is_none_is_refused_when_it_is_written() {
    let mut rig = Rig::new();
    rig.ok("big event money:received");
    // Scenario "No such type".
    let reason = rig.err("big filter add $ev.amount.into<number>() > 5");
    assert!(reason.contains("`number` is no type"), "{reason}");
    // Scenario "No type at all".
    for word in [
        "$ev.amount.into()",
        "$ev.amount.into<int>",
        "$ev.amount.into<int>(x)",
        "$ev.amount.into(int)",
    ] {
        let reason = rig.err(&format!("big filter add {word} > 5"));
        assert!(reason.contains("a cast is written `into<T>()`"), "{word}: {reason}");
    }
    assert!(rig.ok("big show").contains("filter: none"));
    // After a variable as after any root.
    for word in ["$params.x.into<number>()", "${globals.x.into()}"] {
        assert!(rig.err(&format!("big filter add {word} > 5")).contains("`into"), "{word}");
    }
}

#[test]
fn a_cast_with_no_rule_is_refused_by_enable() {
    // Scenario "A record as text".
    let reason = enabling("greet", "im:avatar", &["action say $ev.sender.into<string>()"]).unwrap_err();
    assert!(reason.contains("`Avatar`") && reason.contains("`string`"), "{reason}");
    assert!(reason.contains("the casts are"), "{reason}");
    // Scenario "A cast that needs a lookup".
    let reason = enabling("boxes", "im:object", &["filter add $ev.text.into<Experience>() is null"]).unwrap_err();
    assert!(reason.contains("`string`") && reason.contains("`Experience`"), "{reason}");
    // Scenario "A type into itself".
    let reason = enabling("big", "money", &["filter add $ev.amount.into<amount>() > 5"]).unwrap_err();
    assert!(reason.contains("no cast of an `amount` into an `amount`"), "{reason}");
    // Scenario "A set".
    let reason = enabling(
        "tp",
        "im:avatar",
        &["param trusted type set<Avatar>", "action say $params.trusted.into<string>()"],
    )
    .unwrap_err();
    assert!(reason.contains("`set<Avatar>`") && reason.contains("`string`"), "{reason}");
}

// ------------------------------------------------ what may follow a cast

#[test]
fn the_count_of_a_set_in_a_message() {
    // Scenario "The count of a set in a message".
    let lines = [
        "param seen type set<Avatar>",
        "param seen add \"Jane Doe\" \"John Roe\" 0a0a0a0a-0a0a-0a0a-0a0a-0a0a0a0a0a0a",
        "action say $params.seen.count().into<string>() so far",
    ];
    let mut rig = handling("greet", "im:avatar", &lines);
    rig.fire(&janes("hi"));
    assert_eq!(rig.says(), ["3 so far"]);
}

#[test]
fn the_hour_in_a_message() {
    // Scenario "The hour in a message", in UTC.
    let mut rig = handling(
        "clock",
        "im:avatar",
        &["action say It is $ev.time.zone(UTC).hour.into<string>() o'clock"],
    );
    // 08:15 UTC on 14 November 2023.
    let event = im_at(1_699_949_700);
    rig.fire(&event);
    assert_eq!(rig.says(), ["It is 8 o'clock"]);
}

#[cfg(feature = "timezones")]
#[test]
fn the_hour_in_a_message_in_slt() {
    // Scenario "The hour in a message": 08:15 in SLT, 16:15 UTC in winter.
    let mut rig = handling(
        "clock",
        "im:avatar",
        &["action say It is $ev.time.zone(SLT).hour.into<string>() o'clock"],
    );
    rig.fire(&im_at(1_699_978_500));
    assert_eq!(rig.says(), ["It is 8 o'clock"]);
}

/// Jane Doe's message, handed over at `time`.
fn im_at(time: u64) -> Event {
    let source = russel_protocol::session::Source::Avatar {
        id: jane(),
        name: "Jane Doe".to_string(),
    };
    events::im(&message(source, "hi"), &nobody, time)
}

#[test]
fn one_cast_after_another() {
    // Scenario "One cast after another".
    let mut rig = handling(
        "thanks",
        "money:received",
        &["action say $ev.amount.into<int>().into<float>().into<string>()"],
    );
    rig.fire(&money_of(&paid_by_jane(250)));
    assert_eq!(rig.says(), ["250"]);
}

#[test]
fn what_follows_a_cast_is_what_follows_its_type() {
    // Scenario "lower() after a cast to text".
    assert!(enabling(
        "greet",
        "im:avatar",
        &["filter add $ev.sender.uuid.into<string>().lower() starts 0a0a"]
    )
    .is_ok());
    // Scenario "A field after a cast".
    let reason = enabling("big", "money", &["filter add $ev.amount.into<int>().x > 5"]).unwrap_err();
    assert!(reason.contains("an `int` has no fields"), "{reason}");
    // Scenario "A part as a float" of "What zone() may follow".
    assert!(enabling(
        "x",
        "timer",
        &["rate pace 1m", "filter add $ev.time.zone(UTC).hour.into<float>() < 8.5"]
    )
    .is_ok());
    // After a part, nothing but a cast.
    let reason = enabling("x", "timer", &["rate pace 1m", "filter add $ev.time.zone(UTC).hour.minute == 8"]).unwrap_err();
    assert!(
        reason.contains("`minute`") && reason.contains("nothing follows a part but `into<T>()`"),
        "{reason}"
    );
    // Scenarios "After count in a path" and "After lower" of "What
    // count() may follow".
    let reason = enabling("s", "request:script", &["filter add $ev.permissions.count().lower() == 2"]).unwrap_err();
    assert!(reason.contains("nothing follows `count()` but `into<T>()`"), "{reason}");
    let reason = enabling("t", "im", &["filter add $ev.text.lower().count() > 3"]).unwrap_err();
    assert!(reason.contains("nothing follows `lower()` but `into<T>()`"), "{reason}");
    // `count()` and `lower()` before a cast.
    assert!(enabling("s", "request:script", &["filter add $ev.permissions.count().into<string>() == 2"]).is_ok());
    assert!(enabling("t", "im", &["filter add $ev.text.lower().into<int>() > 3"]).is_ok());
}

#[test]
fn what_follows_a_variable() {
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    // Scenario "After count of a variable".
    let reason = rig.err("greet filter add $params.seen.count().x > 1");
    assert!(reason.contains("nothing follows `count()` but `into<T>()`"), "{reason}");
    // Scenario "A field after a variable" and "A field after it".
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
    // A cast after each root of a variable, and after its method.
    for word in [
        "$params.n.into<string>()",
        "$globals.n.into<float>()",
        "$parent.params.n.into<int>()",
        "$params.seen.count().into<string>()",
        "$params.word.lower().into<int>()",
        "$params.word.into<string>().lower()",
    ] {
        rig.ok(&format!("greet filter add {word} is null"));
    }
    let shown = rig.ok("greet show");
    assert!(shown.contains("$params.word.into<string>().lower() is null"), "{shown}");
}

// ------------------------------------------------------ show and braces

#[test]
fn a_cast_is_shown_as_it_was_written() {
    // Scenario "A cast" of "A braced value as show gives it", and "A cast
    // and a value in braces" of "Values in a command".
    let mut rig = standing_at(25.0);
    rig.ok("thanks event money:received");
    rig.ok("thanks action say Received ${ev.amount.into<string>()}");
    assert!(rig.ok("thanks show").contains("action:\n  say Received $ev.amount.into<string>()"));
    assert_eq!(rig.ok("thanks enable"), "handler thanks: enabled");
    rig.fire(&money_of(&paid_by_jane(250)));
    assert_eq!(rig.says(), ["Received 250"]);
}

#[test]
fn a_number_of_18_or_more_is_said_back() {
    // The `age` handler of the README's "Casts".
    let mut rig = Rig::new();
    rig.set(&[
        "age event im:avatar",
        "age filter add ${ev.text.into<int>()} >= 18",
        "age action im $ev.sender You said $ev.text.into<int>().into<string>()",
        "age enable",
    ]);
    rig.log();
    rig.fire(&janes("21"));
    assert_eq!(rig.sent(), [pair("age", "You said 21")]);
    assert_eq!(rig.log(), ["handler age: acting on im:avatar"]);
    // Neither is answered, and `hello` leaves no line in the log.
    for text in ["7", "hello"] {
        rig.fire(&janes(text));
        assert_eq!(rig.count(), 0, "{text}");
        assert_eq!(rig.log(), [] as [String; 0], "{text}");
    }
}

#[test]
fn a_cast_from_rslbot_ctl() {
    // `rslbot ctl handler thanks action say Received '$ev.amount.into<string>()'`
    let mut rig = Rig::new();
    rig.ok("thanks event money:received");
    let answer = rig
        .ctl(&["thanks", "action", "say", "Received", "$ev.amount.into<string>()"])
        .unwrap();
    assert_eq!(answer, "handler thanks: action: say Received $ev.amount.into<string>()");
    rig.ok("thanks enable");
}

#[test]
fn braces_in_the_action_of_a_handler() {
    // Scenario "Braces in the action of a handler" of "Arguments of a
    // command": the action as a script of one line.
    let mut rig = Rig::new();
    rig.ok("thanks event money:received");
    let args = ["handler", "thanks", "action", "say Received ${ev.amount.into<string>()}"].map(str::to_string);
    let Ok(Request::Handler(request)) = Request::decode(request_line(&args).as_bytes()) else {
        panic!("not a handler command");
    };
    let answer = rig.handlers.command(request, rig.now).unwrap();
    assert_eq!(answer, "handler thanks: action: say Received $ev.amount.into<string>()");
    rig.ok("thanks enable");
    rig.fire(&money_of(&paid_by_jane(250)));
    assert_eq!(rig.says(), ["Received 250"]);
}

// ------------------------------------------------- casting into an avatar

fn by_name(name: &str) -> Lookup {
    Lookup::Avatar(russel_core::events::AvatarName::of(name))
}

fn jane_found() -> russel_core::events::Outcome {
    Ok(Found::Avatar(events::Avatar::new(jane(), "Jane Doe", None)))
}

/// Where the messages went: the UUID each was sent to, and its text.
fn sent_to(rig: &mut Rig) -> Vec<(String, String)> {
    std::mem::take(&mut rig.done)
        .into_iter()
        .map(|(_, to, text, _)| (to, text))
        .collect()
}

#[test]
fn a_name_someone_wrote() {
    // Scenarios "A name someone wrote" of "Casting into an avatar" and "A
    // text as an avatar" of "The casts".
    for action in [
        "action im $ev.text.into<Avatar>() \"you were asked for\"",
        "action im ${grid.avatars.lookup($ev.text)} \"you were asked for\"",
    ] {
        let mut rig = handling("relay", "im:avatar", &[action]);
        rig.fire(&johns("Jane Doe"));
        assert_eq!(rig.lookups(), [by_name("jane doe")], "{action}");
        rig.looked_up(by_name("jane doe"), jane_found());
        assert_eq!(
            sent_to(&mut rig),
            [(jane().to_string(), "you were asked for".to_string())],
            "{action}"
        );
    }
}

#[test]
fn a_uuid_kept_in_a_variable() {
    // Scenario "A UUID kept in a variable".
    let mut rig = handling(
        "relay",
        "im:avatar",
        &[
            "param boss type uuid",
            &format!("param boss set {}", jane()),
            "action im $params.boss.into<Avatar>() $ev.text",
        ],
    );
    rig.fire(&johns("the report is in"));
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    let names = Names {
        legacy: "Jane Doe".to_string(),
        display: "JD".to_string(),
    };
    rig.looked_up(Lookup::Names(jane()), Ok(Found::Names(names)));
    assert_eq!(sent_to(&mut rig), [(jane().to_string(), "the report is in".to_string())]);
}

#[test]
fn must_after_a_cast() {
    // Scenario "Must after a cast".
    let mut rig = handling(
        "relay",
        "im:avatar",
        &["action \"\nim $ev.text.into<Avatar>().must() \\\"you were asked for\\\"\nim $ev.sender done\n\""],
    );
    rig.log();
    rig.fire(&johns("Nobody Here"));
    rig.looked_up(by_name("nobody here"), Err("the grid knows nobody named `nobody here`".to_string()));
    assert_eq!(rig.count(), 0, "no instant message goes out");
    assert_eq!(
        rig.log(),
        [
            "handler relay: acting on im:avatar",
            "handler relay: gave up on im:avatar: `$ev.text.into<Avatar>().must()` is absent"
        ]
    );
    assert_eq!(rig.state("relay"), "enabled");
}

#[test]
fn the_relay_of_the_readme() {
    // The handler of "Casts" in the README: whoever a message names is
    // sent a message of its own, and nobody where nobody has the name.
    let mut rig = Rig::new();
    rig.set(&[
        "relay event im:avatar",
        "relay action im $ev.text.into<Avatar>().must() \"you were asked for\"",
        "relay enable",
    ]);
    rig.log();
    rig.fire(&johns("Jane Doe"));
    rig.looked_up(
        by_name("jane doe"),
        Ok(Found::Avatar(events::Avatar::new(jane(), "Jane Doe", None))),
    );
    assert_eq!(sent_to(&mut rig), [(jane().to_string(), "you were asked for".to_string())]);
    rig.fire(&johns("Nobody Here"));
    rig.looked_up(by_name("nobody here"), Err("the grid knows nobody named `nobody here`".to_string()));
    assert_eq!(sent_to(&mut rig), [] as [(String, String); 0]);
    assert!(rig
        .log()
        .contains(&"handler relay: gave up on im:avatar: `$ev.text.into<Avatar>().must()` is absent".to_string()));
}

#[test]
fn quick_after_a_cast() {
    // Scenario "Quick after a cast".
    let mut rig = handling("known", "im:avatar", &["filter add $ev.text.into<Avatar>().quick() is not null"]);
    rig.sight.names = vec![(
        jane(),
        Names {
            legacy: "Jane Doe".to_string(),
            display: "JD".to_string(),
        },
    )];
    rig.fire(&johns("jane.doe"));
    rig.fire(&johns("Sam Poe"));
    assert_eq!(rig.count(), 1, "the name of an avatar the bot has");
    assert_eq!(rig.lookups(), [], "the grid is asked nothing");
}

#[test]
fn a_field_after_a_cast() {
    // Scenarios "A field after a cast" and "A cast after a lookup".
    let mut rig = handling(
        "who",
        "im:avatar",
        &["action \"\nim $ev.sender $ev.text.into<Avatar>().name\nim $ev.sender $ev.text.into<Avatar>().uuid.into<string>()\n\""],
    );
    rig.fire(&johns("jane.doe"));
    assert_eq!(rig.lookups(), [by_name("jane doe")], "looked up once for the event");
    rig.looked_up(by_name("jane doe"), jane_found());
    assert_eq!(
        sent_to(&mut rig),
        [
            (john().to_string(), "Jane Doe".to_string()),
            (john().to_string(), jane().to_string())
        ]
    );
}

#[test]
fn a_cast_into_an_avatar_is_typed_as_its_value() {
    // Scenarios "An avatar into an avatar" and "A number into an avatar".
    let reason = enabling("greet", "im:avatar", &["action im $ev.sender.into<Avatar>() hello"]).unwrap_err();
    assert!(reason.contains("no cast of an `Avatar` into an `Avatar`"), "{reason}");
    let reason = enabling("thanks", "money:received", &["action im $ev.amount.into<Avatar>() hello"]).unwrap_err();
    assert!(reason.contains("`amount`") && reason.contains("`Avatar`"), "{reason}");
    assert!(reason.contains("the casts are"), "{reason}");
    let reason = enabling("greet", "im:avatar", &["action im $me.into<Avatar>() hello"]).unwrap_err();
    assert!(reason.contains("no cast of an `Avatar` into an `Avatar`"), "{reason}");
    // A text, a UUID, a text in lower case and a lazy text are cast, and
    // the methods of a lazy value and the fields of an avatar follow.
    for action in [
        "action im $ev.text.into<Avatar>() hello",
        "action im $ev.sender.uuid.into<Avatar>() hello",
        "action im $ev.text.lower().into<Avatar>().must() hello",
        "action im $ev.sender.display_name.into<Avatar>().get() hello",
        "action im $ev.sender $ev.text.into<Avatar>().quick().display_name",
        "action im $ev.sender $ev.text.into<Avatar>().name.into<Avatar>().uuid.into<string>()",
        "filter add $ev.text.into<Avatar>().ready() == true",
        "filter add $ev.text.into<Avatar>() in $friends",
        "pause key $ev.text.into<Avatar>()",
    ] {
        assert!(enabling("greet", "im:avatar", &[action]).is_ok(), "{action}");
    }
    // What does not follow an avatar does not follow the cast.
    let reason = enabling("greet", "im:avatar", &["action im $ev.sender $ev.text.into<Avatar>().lower()"]).unwrap_err();
    assert!(reason.contains("`lower()`"), "{reason}");
    let reason = enabling("greet", "im:avatar", &["filter add $ev.text.into<Avatar>().ready().name == x"]).unwrap_err();
    assert!(reason.contains("`ready()` gives a `bool`"), "{reason}");
}

#[test]
fn a_cast_into_an_avatar_as_show_gives_it() {
    // Scenario "A cast into an avatar" of "A braced value as show gives it".
    let mut rig = Rig::new();
    rig.set(&["relay event im:avatar", "relay action im ${ev.text.into<Avatar>().must()} hello"]);
    assert!(rig.ok("relay show").ends_with("action:\n  im $ev.text.into<Avatar>().must() hello"));
    // Each reads again as it is shown.
    for (word, shown) in [
        ("${ev.text.into<Avatar>().must()}", "$ev.text.into<Avatar>().must()"),
        ("$ev.text.into<Avatar>()", "$ev.text.into<Avatar>()"),
        ("$params.boss.into<Avatar>()", "$params.boss.into<Avatar>()"),
        ("$ev.text.into<Avatar>().quick()", "$ev.text.into<Avatar>().quick()"),
        ("$ev.text.into<Avatar>().name", "$ev.text.into<Avatar>().name"),
        (
            "$ev.text.into<Avatar>().uuid.into<string>()",
            "$ev.text.into<Avatar>().uuid.into<string>()",
        ),
        (
            "$ev.text.lower().into<Avatar>().must().name",
            "$ev.text.lower().into<Avatar>().must().name",
        ),
        (
            "$ev.text.into<Avatar>().name.into<Avatar>().uuid",
            "$ev.text.into<Avatar>().name.into<Avatar>().uuid",
        ),
    ] {
        let read = Word::read(word).unwrap();
        assert_eq!(read.to_string(), shown, "{word}");
        assert_eq!(Word::read(&read.to_string()), Ok(read), "{word}");
    }
}

#[test]
fn a_cast_into_an_avatar_is_the_lookup_of_its_value() {
    let read = Word::read("$ev.text.lower().into<Avatar>().must().name").unwrap();
    let Word::Grid(root) = &read else { panic!("a lookup: {read:?}") };
    assert_eq!(root.lookup, GridLookup::Either);
    assert_eq!(root.arg, Arg::Value(Word::Ev(vec![PathStep::field("text"), PathStep::Lower])));
    assert_eq!(root.method, Some(PathStep::Must));
    assert_eq!(root.path, [PathStep::field("name")]);
    assert!(root.cast);
    // Read in an event: the text in lower case is looked up.
    let mut rig = handling(
        "who",
        "im:avatar",
        &["action im $ev.sender $ev.text.lower().into<Avatar>().must().name"],
    );
    rig.fire(&johns("JANE DOE"));
    assert_eq!(rig.lookups(), [by_name("jane doe")]);
    // A path built by hand with the cast as a step reads as absent: the
    // reader is what makes the lookup of it.
    let by_hand = Word::Ev(vec![PathStep::field("text"), PathStep::Into(Type::Avatar)]);
    let values = Values {
        record: johns("Jane Doe").record(),
        me: Value::Absent,
        state: Value::Absent,
        online: true,
        groups_ready: true,
        nearby_ready: true,
        objects_ready: true,
        again: Default::default(),
        faults: Default::default(),
        outcomes: Rc::new(RefCell::new(HashMap::new())),
    };
    let sight = Sight::default();
    assert_eq!(by_hand.value_in(&values, &sight, Scope::bare()), Read::Value(Value::Absent));
    assert_eq!(Value::Text("Jane Doe".to_string()).cast(Type::Avatar), Value::Absent);
}

// -------------------------------------------------- casting into a group

fn group_named(name: &str) -> Lookup {
    Lookup::GroupNamed(russel_core::events::GroupName::of(name))
}

fn builders_found() -> russel_core::events::Outcome {
    Ok(Found::Group(events::Group::new(super::requests::builders(), "Builders")))
}

#[test]
fn a_group_name_someone_wrote() {
    // Scenario "A name someone wrote" of "Casting into a group".
    let builders = super::requests::builders();
    for action in [
        "action im $ev.sender $ev.text.into<Group>().uuid.into<string>()",
        "action im $ev.sender ${grid.groups.lookup($ev.text).uuid.into<string>()}",
    ] {
        let mut rig = handling("find", "im:avatar", &[action]);
        rig.fire(&johns("Builders"));
        assert_eq!(rig.lookups(), [group_named("builders")], "{action}");
        rig.looked_up(group_named("builders"), builders_found());
        assert_eq!(sent_to(&mut rig), [(john().to_string(), builders.to_string())], "{action}");
    }
}

#[test]
fn a_text_as_a_group() {
    // Scenario "A text as a group" of "The casts": the name of a group the
    // avatar is in, without the grid, and no other.
    let dancers = super::requests::dancers();
    let mut rig = handling("mine", "im:avatar", &["filter add $ev.text.into<Group>() in $groups"]);
    rig.sight.groups = Some(vec![dancers]);
    rig.sight.group_names = vec![(dancers, "Dancers".to_string())];
    rig.fire(&janes("dancers"));
    assert_eq!(rig.count(), 1);
    assert_eq!(rig.lookups(), []);
    rig.fire(&janes("Builders"));
    rig.looked_up(group_named("builders"), builders_found());
    assert_eq!(rig.count(), 0);
}

#[test]
fn a_group_name_kept_in_a_variable() {
    // Scenario "A name kept in a variable".
    let (builders, dancers) = (super::requests::builders(), super::requests::dancers());
    let mut rig = handling(
        "club",
        "request:group",
        &[
            "param name type string",
            "param name set Builders",
            "filter add $ev.group == $params.name.into<Group>()",
            "action accept $ev",
        ],
    );
    rig.invited(builders, true, 0);
    assert_eq!(rig.lookups(), [group_named("builders")]);
    rig.looked_up(group_named("builders"), builders_found());
    assert!(rig.acted());
    rig.invited(dancers, true, 0);
    assert!(!rig.acted());
}

#[test]
fn a_group_uuid_kept_in_a_variable() {
    // Scenario "A UUID kept in a variable": the avatar is in the group, so
    // its name is had without the grid.
    let builders = super::requests::builders();
    let mut rig = handling(
        "tell",
        "im:avatar",
        &[
            "param club type uuid",
            &format!("param club set {builders}"),
            "action group chat $params.club.into<Group>() $ev.text",
        ],
    );
    rig.sight.groups = Some(vec![builders]);
    rig.sight.group_names = vec![(builders, "Builders".to_string())];
    rig.fire(&johns("the meeting is at eight"));
    assert_eq!(rig.lookups(), []);
    let said = rig.in_groups();
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0].2, "the meeting is at eight");
    // A UUID it has no name for is looked up by its profile.
    let mut rig = handling(
        "tell",
        "im:avatar",
        &[
            "param club type uuid",
            &format!("param club set {builders}"),
            "action group chat $params.club.into<Group>() $ev.text",
        ],
    );
    rig.fire(&johns("hello"));
    assert_eq!(rig.lookups(), [Lookup::Group(builders)]);
    rig.looked_up(Lookup::Group(builders), Ok(Found::Name("Builders".to_string())));
    assert_eq!(rig.in_groups().len(), 1);
}

#[test]
fn must_after_a_cast_into_a_group() {
    // Scenario "Must after a cast".
    let mut rig = handling("mine", "im:avatar", &["filter add $ev.text.into<Group>().must() in $groups"]);
    rig.sight.groups = Some(vec![super::requests::dancers()]);
    rig.log();
    rig.fire(&johns("No Such Club"));
    rig.looked_up(
        group_named("no such club"),
        Err("the grid knows no group named `no such club`".to_string()),
    );
    assert_eq!(rig.count(), 0);
    let log = rig.log();
    assert!(log.iter().any(|line| line.contains("turned away")), "{log:?}");
    assert_eq!(rig.state("mine"), "enabled");
}

#[test]
fn quick_after_a_cast_into_a_group() {
    // Scenario "Quick after a cast".
    let dancers = super::requests::dancers();
    let mut rig = handling("known", "im:avatar", &["filter add $ev.text.into<Group>().quick() is not null"]);
    rig.sight.group_names = vec![(dancers, "Dancers".to_string())];
    rig.fire(&johns("DANCERS"));
    rig.fire(&johns("Builders"));
    assert_eq!(rig.count(), 1, "the name of a group the bot has");
    assert_eq!(rig.lookups(), [], "the grid is asked nothing");
}

#[test]
fn a_field_after_a_cast_into_a_group() {
    // Scenario "A field after a cast into a group".
    let mut rig = handling("who", "im:avatar", &["action im $ev.sender $ev.text.into<Group>().name"]);
    rig.fire(&johns("builders"));
    assert_eq!(rig.lookups(), [group_named("builders")]);
    rig.looked_up(group_named("builders"), builders_found());
    assert_eq!(sent_to(&mut rig), [(john().to_string(), "Builders".to_string())]);
}

#[test]
fn a_cast_into_a_group_is_typed_as_its_value() {
    // Scenarios "A group into a group" and "A number into a group".
    let reason = enabling("club", "request:group", &["filter add $ev.group.into<Group>() in $groups"]).unwrap_err();
    assert!(reason.contains("no cast of a `Group` into a `Group`"), "{reason}");
    let reason = enabling("thanks", "money:received", &["filter add $ev.amount.into<Group>() in $groups"]).unwrap_err();
    assert!(reason.contains("`amount`") && reason.contains("`Group`"), "{reason}");
    assert!(reason.contains("the casts are"), "{reason}");
    assert!(
        reason.contains("`string` into `int`, `float`, `uuid`, `Avatar`, `Group` and `Object`"),
        "{reason}"
    );
    // A text, a UUID, a text in lower case and a lazy text are cast, and
    // the methods of a lazy value and the fields of a group follow.
    for (event, line) in [
        ("im:avatar", "filter add $ev.text.into<Group>() in $groups"),
        ("request:group", "filter add $ev.group.uuid.into<Group>() in $groups"),
        ("im:avatar", "filter add $ev.text.lower().into<Group>().must() in $groups"),
        ("im:avatar", "filter add $ev.sender.display_name.into<Group>().get() in $groups"),
        ("im:avatar", "action im $ev.sender $ev.text.into<Group>().quick().name"),
        ("im:avatar", "action im $ev.sender $ev.text.into<Group>().uuid.into<string>()"),
        ("im:avatar", "filter add $ev.text.into<Group>().ready() == true"),
        ("request:group", "filter add $ev.group == $ev.text.into<Group>()"),
        ("im:avatar", "pause key $ev.text.into<Group>()"),
        ("im:avatar", "action group chat $ev.text.into<Group>() hello"),
    ] {
        assert!(
            enabling("greet", event, &[line]).is_ok(),
            "{line}: {:?}",
            enabling("greet", event, &[line])
        );
    }
    // What does not follow a group does not follow the cast.
    let reason = enabling("greet", "im:avatar", &["action im $ev.sender $ev.text.into<Group>().lower()"]).unwrap_err();
    assert!(reason.contains("`lower()`"), "{reason}");
    let reason = enabling("greet", "im:avatar", &["filter add $ev.text.into<Group>().ready().name == x"]).unwrap_err();
    assert!(reason.contains("`ready()` gives a `bool`"), "{reason}");
    let reason = enabling("greet", "im:avatar", &["action im $ev.text.into<Group>() hello"]).unwrap_err();
    assert!(reason.contains("`Group`") && reason.contains("`Avatar`"), "{reason}");
}

#[test]
fn a_cast_into_a_group_as_show_gives_it() {
    // Scenario "A cast into a group" of "A braced value as show gives it".
    let mut rig = Rig::new();
    rig.set(&[
        "club event request:group",
        "club param name type string",
        "club filter add $ev.group == ${params.name.into<Group>().must()}",
    ]);
    let shown = rig.ok("club show");
    assert!(shown.contains("$ev.group == $params.name.into<Group>().must()"), "{shown}");
    for (word, shown) in [
        ("${params.name.into<Group>().must()}", "$params.name.into<Group>().must()"),
        ("$ev.text.into<Group>()", "$ev.text.into<Group>()"),
        ("$params.club.into<Group>()", "$params.club.into<Group>()"),
        ("$ev.text.into<Group>().quick()", "$ev.text.into<Group>().quick()"),
        ("$ev.text.into<Group>().name", "$ev.text.into<Group>().name"),
        (
            "$ev.text.into<Group>().uuid.into<string>()",
            "$ev.text.into<Group>().uuid.into<string>()",
        ),
        (
            "$ev.text.lower().into<Group>().must().name",
            "$ev.text.lower().into<Group>().must().name",
        ),
        (
            "$ev.text.into<Group>().name.into<Avatar>().uuid",
            "$ev.text.into<Group>().name.into<Avatar>().uuid",
        ),
    ] {
        let read = Word::read(word).unwrap();
        assert_eq!(read.to_string(), shown, "{word}");
        assert_eq!(Word::read(&read.to_string()), Ok(read), "{word}");
    }
}

#[test]
fn a_cast_into_a_group_is_the_lookup_of_its_value() {
    let read = Word::read("$ev.text.lower().into<Group>().must().name").unwrap();
    let Word::Grid(root) = &read else { panic!("a lookup: {read:?}") };
    assert_eq!(root.of, Collection::Groups);
    assert_eq!(root.lookup, GridLookup::Either);
    assert_eq!(root.arg, Arg::Value(Word::Ev(vec![PathStep::field("text"), PathStep::Lower])));
    assert_eq!(root.method, Some(PathStep::Must));
    assert_eq!(root.path, [PathStep::field("name")]);
    assert!(root.cast);
    // A cast into a group after one into an avatar is a lookup of a group
    // whose argument is the lookup of the avatar.
    let read = Word::read("$ev.text.into<Avatar>().name.into<Group>()").unwrap();
    let Word::Grid(root) = &read else { panic!("a lookup: {read:?}") };
    assert_eq!(root.of, Collection::Groups);
    assert!(matches!(&root.arg, Arg::Value(Word::Grid(inner)) if inner.of == Collection::Avatars));
    // A path built by hand with the cast as a step reads as absent.
    let by_hand = Word::Ev(vec![PathStep::field("text"), PathStep::Into(Type::Group)]);
    let values = Values {
        record: johns("Builders").record(),
        me: Value::Absent,
        state: Value::Absent,
        online: true,
        groups_ready: true,
        nearby_ready: true,
        objects_ready: true,
        again: Default::default(),
        faults: Default::default(),
        outcomes: Rc::new(RefCell::new(HashMap::new())),
    };
    let sight = Sight::default();
    assert_eq!(by_hand.value_in(&values, &sight, Scope::bare()), Read::Value(Value::Absent));
    assert_eq!(Value::Text("Builders".to_string()).cast(Type::Group), Value::Absent);
}

// ------------------------------- a field after an avatar kept in a variable

#[test]
fn a_name_kept_by_uuid() {
    // Scenario "A name kept by UUID" of "An avatar, an object or a group
    // kept in a variable, with a field".
    let mut rig = handling(
        "relay",
        "im:avatar",
        &[
            "param boss type Avatar",
            &format!("param boss set {}", jane()),
            "action im $ev.sender $params.boss.name",
        ],
    );
    rig.fire(&johns("who is the boss?"));
    assert_eq!(rig.lookups(), [Lookup::Names(jane())]);
    let names = Names {
        legacy: "Jane Doe".to_string(),
        display: "JD".to_string(),
    };
    rig.looked_up(Lookup::Names(jane()), Ok(Found::Names(names)));
    assert_eq!(sent_to(&mut rig), [(john().to_string(), "Jane Doe".to_string())]);
}

#[test]
fn a_uuid_kept_by_name() {
    // Scenario "A UUID kept by name".
    let mut rig = handling(
        "relay",
        "im:avatar",
        &[
            "param boss type Avatar",
            "param boss set Jane Doe",
            "action im $ev.sender $params.boss.uuid.into<string>()",
        ],
    );
    rig.fire(&johns("who is the boss?"));
    assert_eq!(rig.lookups(), [by_name("jane doe")]);
    rig.looked_up(by_name("jane doe"), jane_found());
    assert_eq!(sent_to(&mut rig), [(john().to_string(), jane().to_string())]);
}

#[test]
fn a_uuid_kept_by_uuid() {
    // Scenario "A UUID kept by UUID".
    let mut rig = handling(
        "relay",
        "im:avatar",
        &[
            "param boss type Avatar",
            &format!("param boss set {}", jane()),
            &format!("filter add $params.boss.uuid == {}", jane()),
        ],
    );
    rig.fire(&johns("hello"));
    assert_eq!(rig.lookups(), [], "the grid is asked nothing");
    assert_eq!(rig.count(), 1);
}

#[test]
fn a_method_after_the_field() {
    // Scenario "A method after the field".
    let mut rig = standing_at(25.0);
    rig.global_ok("boss type Avatar");
    rig.global_ok(&format!("boss set {}", jane()));
    rig.making("known", "im:avatar", &["filter add $globals.boss.display_name.quick() is not null"]);
    rig.ok("known action im jane.doe seen");
    rig.ok("known enable");
    rig.sight.names = vec![(
        jane(),
        Names {
            legacy: "Jane Doe".to_string(),
            display: "JD".to_string(),
        },
    )];
    rig.fire(&johns("hello"));
    assert_eq!(rig.count(), 1);
    assert_eq!(rig.lookups(), [], "the grid is asked nothing");
}

#[test]
fn a_field_an_avatar_does_not_have() {
    // Scenario "A field an avatar does not have".
    let reason = enabling(
        "relay",
        "im:avatar",
        &[
            "param boss type Avatar",
            "param boss set Jane Doe",
            "filter add $params.boss.owner is null",
        ],
    )
    .unwrap_err();
    assert!(reason.contains("`owner`") && reason.contains("Avatar"), "{reason}");
}

#[test]
fn an_experience_takes_no_field() {
    // Scenario "An experience".
    let mut rig = standing_at(25.0);
    rig.making("greet", "im:avatar", &["param exp type Experience"]);
    let reason = rig.err("greet filter add $params.exp.name == Club");
    assert!(reason.contains("nothing follows a parameter or a global but"), "{reason}");
    assert!(reason.contains("`Experience`"), "{reason}");
}

#[test]
fn a_group_kept_by_uuid() {
    // A field after a group, read as `into<Group>()` reads it.
    let group = Uuid::from_u128(0x9);
    let mut rig = handling(
        "club",
        "im:avatar",
        &[
            "param club type Group",
            &format!("param club set {group}"),
            "action im $ev.sender $params.club.name",
        ],
    );
    rig.fire(&johns("which club?"));
    assert_eq!(rig.lookups(), [Lookup::Group(group)]);
    rig.looked_up(Lookup::Group(group), Ok(Found::Name("Builders".to_string())));
    assert_eq!(sent_to(&mut rig), [(john().to_string(), "Builders".to_string())]);
}

#[test]
fn a_field_after_a_parameter_of_the_parent() {
    // Scenarios "A field after an avatar" of "A variable as a value", and
    // "A field after it" and "A field after a text" of "The parameters of
    // the handler depended on".
    let mut rig = standing_at(25.0);
    rig.making("relay", "im:avatar", &["param boss type Avatar"]);
    rig.ok("relay filter add $params.boss.name == \"Jane Doe\"");
    rig.making(
        "greet",
        "im:avatar",
        &["param boss type Avatar", "param boss set Jane Doe", "param word type string"],
    );
    rig.making("greet:again", "im:avatar", &["action im jane.doe seen"]);
    rig.ok("greet:again filter add $parent.params.boss.name == \"Jane Doe\"");
    let reason = rig.err("greet:again filter add $parent.params.word.name == Jane");
    assert!(
        reason.contains("nothing follows a `string` parameter but `lower()` and `into<T>()`"),
        "{reason}"
    );
    rig.ok("greet action im jane.doe seen");
    rig.ok("greet enable");
    rig.ok("greet:again enable");
    rig.fire(&johns("hello"));
    rig.looked_up(by_name("jane doe"), jane_found());
    assert_eq!(rig.count(), 2, "both act, and `greet:again` read the name `boss` holds");
}
