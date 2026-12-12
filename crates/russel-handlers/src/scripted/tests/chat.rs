//! Local chat: the `chat` events and `sent:chat` as the handlers read
//! them, and `say`, `shout` and `whisper` in an action.

use super::*;
use russel_protocol::session::Source;

fn jane_source() -> Source {
    Source::Avatar {
        id: jane(),
        name: "Jane Doe".to_string(),
    }
}

/// The `chat` event of a line of this kind that Jane said.
fn jane_said(kind: &str, text: &str) -> Event {
    chat_of(kind, jane_source(), text).expect("a kind with an event")
}

// ------------------------------------------------- the events and the type

#[test]
fn chat_is_for_the_handler_command() {
    // Scenario "Chat is for the handler command" of "Event names".
    let mut rig = Rig::new();
    assert_eq!(rig.ok("x event chat:say"), "handler x: made, disabled, for chat:say");
    assert_eq!(rig.ok("y event chat"), "handler y: made, disabled, for chat");
    rig.set(&["x action im jane.doe said", "x enable", "y action im jane.doe heard", "y enable"]);
    rig.fire(&jane_said("say", "hello"));
    assert_eq!(rig.sent(), [pair("x", "said"), pair("y", "heard")]);
    // `x` is handed what is said at normal volume only, `y` every line.
    for kind in ["whisper", "shout", "debug", "region", "owner", "direct"] {
        rig.fire(&jane_said(kind, "hello"));
        assert_eq!(rig.sent(), [pair("y", "heard")], "{kind}");
    }
    // Every kind has a name a handler can be made for, and so has what
    // the bot says on command.
    for kind in ["whisper", "say", "shout", "debug", "region", "owner", "direct"] {
        rig.ok(&format!("k-{kind} event chat:{kind}"));
    }
    rig.ok("out event sent:chat");
    // Neither family is the other's.
    rig.fire(&said_on(0, "hello", Origin::Operator));
    assert_eq!(rig.sent(), []);
}

#[test]
fn a_chat_event_is_read_by_its_two_fields() {
    let mut rig = Rig::new();
    rig.set(&[
        "help event chat:say",
        "help filter add $ev.text == !help",
        "help filter add $ev.sender.kind == avatar",
        "help action im $ev.sender.person $ev.text",
        "help enable",
    ]);
    rig.fire(&jane_said("say", "!help"));
    rig.fire(&jane_said("say", "hello"));
    assert_eq!(rig.sent(), [pair("help", "!help")]);
    // What the event does not carry is refused when the handler is
    // enabled: the field `own` was never built.
    rig.set(&["own event chat", "own action im jane.doe x", "own filter add $ev.own == true"]);
    let reason = rig.err("own enable");
    assert!(reason.contains("`own`") && reason.contains("`chat`"), "{reason}");
}

#[test]
fn a_channel_is_no_type_of_a_parameter() {
    let mut rig = Rig::new();
    rig.ok("x event sent:chat");
    let reason = rig.err("x param c type channel");
    assert!(reason.contains("`channel` is no type of a variable"), "{reason}");
    assert!(reason.contains("`amount`") && reason.contains("`Vector`"), "{reason}");
    // A test against a channel writes the number out.
    rig.set(&["x action handler x pause reset", "x filter add $ev.channel == -5"]);
    rig.ok("x enable");
    assert!(rig.ok("x show").contains("$ev.channel == -5"));
}

#[test]
fn a_handler_for_sent_im_reads_its_recipient_as_before() {
    let mut rig = Rig::new();
    rig.set(&[
        "seen event sent:im",
        "seen pause key $ev.to",
        "seen filter add $ev.to == jane.doe",
        "seen action handler seen pause reset",
    ]);
    rig.ok("seen enable");
    // It has no channel to read.
    rig.set(&["seen disable", "seen filter add $ev.channel == 0"]);
    let reason = rig.err("seen enable");
    assert!(reason.contains("`channel`") && reason.contains("`sent:im`"), "{reason}");
}

#[test]
fn a_groups_object_is_nobodys_friend() {
    // Scenario "An object of a group" of "Who said a line of chat": the
    // group's UUID is read as an avatar's, and is in no list of avatars.
    let mut rig = Rig::new();
    let builders = Uuid::from_bytes([0xB1; 16]);
    rig.sight.friends = Some(vec![jane()]);
    rig.set(&[
        "known event chat",
        "known filter add $ev.sender.person in $friends",
        "known action im $ev.sender.person hello",
        "known enable",
    ]);
    let ticker = |owner: Uuid| Source::Object {
        id: Some(Uuid::from_bytes([7; 16])),
        name: "Ticker".to_string(),
        owner,
        group_owned: false,
    };
    rig.fire(&chat_of("say", ticker(builders), "tick").unwrap());
    assert_eq!(rig.sent(), []);
    // Scenario "An object of an avatar": its person is the owner.
    rig.fire(&chat_of("say", ticker(jane()), "tick").unwrap());
    assert_eq!(rig.sent(), [pair("known", "hello")]);
    assert_eq!(rig.done, []);
}

// --------------------------------------------------- chat in an action

use russel_core::commands::{SAY, SHOUT, WHISPER};

fn line(handler: &str, channel: i32, volume: u8, text: &str) -> (String, i32, u8, String) {
    (handler.to_string(), channel, volume, text.to_string())
}

/// A rig with the handler `name` for `chat:say`, with this action, enabled.
fn speaking(name: &str, action: &str) -> Rig {
    let mut rig = Rig::new();
    rig.ok(&format!("{name} event chat:say"));
    rig.ok(&format!("{name} action {action}"));
    rig.ok(&format!("{name} enable"));
    rig
}

#[test]
fn say_shout_and_whisper_take_a_message() {
    let mut rig = Rig::new();
    rig.ok("greet event chat:say");
    // Scenario "No word" of "Chat in an action".
    assert!(rig.err("greet action say").contains("`say` takes a message"));
    assert!(rig.err("greet action shout").contains("`shout` takes a message"));
    assert!(rig.err("greet action whisper").contains("`whisper` takes a message"));
    assert!(rig.err("greet action try say").contains("`say` takes a message"));
    // Scenario "Not for an action" of "Commands an action may use".
    let reason = rig.err("greet action shutdown");
    assert!(reason.contains("`shutdown` is no command for an action"), "{reason}");
    assert!(reason.contains("`im`, `say`, `shout` and `whisper`"), "{reason}");
    assert!(
        reason.contains("`accept $ev`") && reason.contains("every form of `handler NAME`"),
        "{reason}"
    );
    // The other commands that speak are none of an action's.
    for command in ["group leave Builders", "dialog list", "inventory Objects"] {
        assert!(rig.err(&format!("greet action {command}")).contains("is no command for an action"));
    }
    // A dialog is answered by the one the event tells of only.
    assert!(rig.err("greet action dialog answer 1 Yes").contains("takes the dialog, `$ev`"));
    // Nothing was set.
    assert!(rig.err("greet enable").contains("has no action"));
    // A word that is no value is refused as in any command.
    assert!(rig.err("greet action say hello $nobody").contains("`$nobody`"));
    assert!(rig.err("greet action say $friends").contains("`$friends`"));
}

#[test]
fn the_first_written_word_of_say_is_read_as_the_chat_bar_reads_it() {
    let mut rig = Rig::new();
    rig.ok("door event chat:say");
    // Scenario "The channel used last" of "The channel of an action's
    // chat": `//` is the operator's.
    let reason = rig.err("door action say //again");
    assert!(reason.contains("`//`") && reason.contains("`say /5 ...`"), "{reason}");
    assert!(rig.err("door action say //").contains("`//`"));
    assert!(rig.err("door action say // $ev.text").contains("`//`"));
    // Scenario "Only a channel": there is no text...
    let reason = rig.err("door action say /5");
    assert!(reason.contains("there is no text") && reason.contains("`/5`"), "{reason}");
    assert!(rig.err("door action say /shout").contains("there is no text"));
    assert!(rig.err("door action say /whisper").contains("there is no text"));
    // ...and with a value after it there is.
    assert_eq!(rig.ok("door action say /5 $ev.text"), "handler door: action: say /5 $ev.text");
    // A channel that is none.
    assert!(rig.err("door action say /2147483648 open").contains("out of range"));
    // In `shout` and `whisper` nothing is read: the words are the text.
    for command in ["shout //again", "whisper /5", "shout /shout", "whisper //"] {
        assert_eq!(
            rig.ok(&format!("door action {command}")),
            format!("handler door: action: {command}")
        );
    }
}

#[test]
fn an_action_that_speaks_is_shown_as_it_was_written() {
    let mut rig = Rig::new();
    rig.ok("door event chat:say");
    for written in [
        "say /5 open $ev.sender.name",
        "say hello",
        "say Welcome, $ev.sender.name",
        "say /0 /5 is the channel",
        "say /shout over here",
        "say /whisper $ev.text",
        "say /-5 is no channel",
        "say /me waves",
        "say $ev.text /5",
        "shout Welcome, $ev.sender.name",
        "whisper /5 psst",
        "try say /2147483647 top",
        "say \"two  spaces\" $me.name",
    ] {
        assert_eq!(
            rig.ok(&format!("door action {written}")),
            format!("handler door: action: {written}")
        );
        assert!(rig.ok("door show").ends_with(&format!("action:\n  {written}")), "{written}");
    }
    // A channel and what follows it in one word are shown as two, which
    // read as the one did.
    assert_eq!(rig.ok("door action say /5open now"), "handler door: action: say /5 open now");
    assert_eq!(
        rig.ok("door action say \"/5 open now\""),
        "handler door: action: say /5 \"open now\""
    );
    assert_eq!(
        rig.ok("door action say \"/shout over here\""),
        "handler door: action: say /shout \"over here\""
    );
    // In a script of several commands too.
    let answer = rig.ok("door action \"\nsay /5 open\ntry shout done\n\"");
    assert_eq!(answer, "handler door: action: say /5 open; try shout done");
}

#[test]
fn every_value_of_a_line_is_a_string() {
    let mut rig = Rig::new();
    // Scenario "A value of another type" of "Chat in an action".
    rig.set(&["greet event chat:say", "greet action say $ev.sender"]);
    let reason = rig.err("greet enable");
    assert!(reason.contains("`Sender`") && reason.contains("`string`"), "{reason}");
    assert!(
        reason.contains("the action of `greet`") && reason.contains("`say $ev.sender`"),
        "{reason}"
    );
    for (action, named) in [
        ("shout hello $ev.time", "`time`"),
        ("whisper $ev.sender.person", "`Avatar`"),
        ("say /5 $ev.sender.uuid", "`uuid`"),
        ("say $me", "`Avatar`"),
        ("say $ev", "`event`"),
        ("say $ev.volume", "`volume`"),
    ] {
        rig.ok(&format!("greet action {action}"));
        let reason = rig.err("greet enable");
        assert!(reason.contains(named), "{action}: {reason}");
    }
    // A parameter there is none of is none either; one of the type is.
    rig.set(&["greet action say $params.note"]);
    assert!(rig.err("greet enable").contains("handler greet param note type"));
    rig.set(&[
        "greet param words type string",
        "greet param words set \"good day\"",
        "greet action say $params.words $ev.sender.name $me.name $ev.text",
    ]);
    rig.ok("greet enable");
}

#[test]
fn a_handler_for_sent_says_nothing_and_sends_nothing() {
    let mut rig = Rig::new();
    // Scenario "A line for every line" of "Commands an action may use".
    rig.set(&["echo event sent:chat", "echo action say again"]);
    let reason = rig.err("echo enable");
    assert!(reason.contains("a handler for `sent` says nothing"), "{reason}");
    // Scenario "From one sent event to the other".
    rig.set(&["relay event sent:im", "relay action say $ev.text"]);
    let reason = rig.err("relay enable");
    assert!(reason.contains("a handler for `sent` says nothing"), "{reason}");
    // The other way round, and for the family, with every command that
    // sends.
    for event in ["sent", "sent:im", "sent:chat"] {
        rig.ok(&format!("echo event {event}"));
        for action in ["say again", "shout again", "whisper again", "say /5 again", "try say again"] {
            rig.ok(&format!("echo action {action}"));
            assert!(rig.err("echo enable").contains("says nothing"), "{event}: {action}");
        }
        rig.ok("echo action im jane.doe again");
        let reason = rig.err("echo enable");
        assert!(
            reason.contains("a handler for `sent` sends no instant message"),
            "{event}: {reason}"
        );
    }
    // Scenario "A message for every message", unchanged.
    rig.set(&["echo event sent:im", "echo action im $ev.to again"]);
    assert!(rig.err("echo enable").contains("a handler for `sent` sends no instant message"));
    assert_eq!(
        (rig.state("echo"), rig.state("relay")),
        ("disabled".to_string(), "disabled".to_string())
    );
    // What sends nothing is still for such a handler.
    rig.set(&["echo event sent:chat", "echo action handler echo pause reset"]);
    rig.ok("echo enable");
}

#[test]
fn an_action_says_its_words_joined_with_single_spaces() {
    // Scenario "An answer in chat" of "Chat in an action", as the request
    // the action gives.
    let mut rig = speaking("help", "say I answer !help and !time");
    rig.fire(&jane_said("say", "!help"));
    assert_eq!(rig.spoken(), [line("help", 0, SAY, "I answer !help and !time")]);
    assert_eq!(rig.log(), ["handler help: acting on chat:say"]);
    // Scenario "A value in the line".
    let mut rig = speaking("greet", "shout Welcome, $ev.sender.name");
    rig.fire(&jane_said("say", "hi"));
    assert_eq!(rig.spoken(), [line("greet", 0, SHOUT, "Welcome, Jane Doe")]);
    let mut rig = speaking("greet", "whisper psst $ev.sender.name");
    rig.fire(&jane_said("say", "hi"));
    assert_eq!(rig.spoken(), [line("greet", 0, WHISPER, "psst Jane Doe")]);
    // Scenario "A channel" of "The channel of an action's chat".
    let mut rig = speaking("door", "say /5 open $ev.sender.name");
    rig.fire(&jane_said("say", "knock"));
    assert_eq!(rig.spoken(), [line("door", 5, SAY, "open Jane Doe")]);
    // The volume, and what is left of a word that names a channel.
    let mut rig = speaking("door", "say /shout $ev.text");
    rig.fire(&jane_said("say", "knock"));
    assert_eq!(rig.spoken(), [line("door", 0, SHOUT, "knock")]);
    let mut rig = speaking("door", "say /42open sesame");
    rig.fire(&jane_said("say", "knock"));
    assert_eq!(rig.spoken(), [line("door", 42, SAY, "open sesame")]);
    // A word with blanks in it is said as it is.
    let mut rig = speaking("door", "say \"two  spaces\" \"\" end");
    rig.fire(&jane_said("say", "knock"));
    assert_eq!(rig.spoken(), [line("door", 0, SAY, "two  spaces  end")]);
    // No instant message was sent by any of them.
    assert_eq!(rig.sent(), []);
}

#[test]
fn a_value_is_never_read_for_a_channel() {
    // Scenario "A value that looks like a channel".
    let mut rig = speaking("parrot", "say $ev.text");
    for said in ["/1 unlock", "//again", "/shout loud", "/whisper psst", "/5"] {
        rig.fire(&jane_said("say", said));
        assert_eq!(rig.spoken(), [line("parrot", 0, SAY, said)], "{said}");
    }
    // Scenario "A value after a written word".
    let mut rig = speaking("parrot", "say Heard: $ev.text");
    rig.fire(&jane_said("say", "/1 unlock"));
    assert_eq!(rig.spoken(), [line("parrot", 0, SAY, "Heard: /1 unlock")]);
    // A value after a written channel is said on that channel, whatever
    // it looks like; and no word of `shout` or `whisper` is read.
    let mut rig = speaking("parrot", "say /5 $ev.text");
    rig.fire(&jane_said("say", "/1 unlock"));
    assert_eq!(rig.spoken(), [line("parrot", 5, SAY, "/1 unlock")]);
    let mut rig = speaking("parrot", "shout /5 $ev.text");
    rig.fire(&jane_said("say", "//x"));
    assert_eq!(rig.spoken(), [line("parrot", 0, SHOUT, "/5 //x")]);
    // A parameter's value is a value too.
    let mut rig = Rig::new();
    rig.set(&[
        "parrot event chat:say",
        "parrot param where type string",
        "parrot param where set /7",
        "parrot action say $params.where $ev.text",
        "parrot enable",
    ]);
    rig.fire(&jane_said("say", "hello"));
    assert_eq!(rig.spoken(), [line("parrot", 0, SAY, "/7 hello")]);
}

#[test]
fn an_absent_value_in_a_line_gives_the_firing_up() {
    // The display name is not known yet: nothing is said.
    let mut rig = speaking("greet", "say Welcome, $ev.sender.display_name.quick()");
    rig.fire(&jane_said("say", "hi"));
    assert_eq!(rig.spoken(), []);
    assert_eq!(
        rig.log(),
        [
            "handler greet: acting on chat:say",
            "handler greet: gave up on chat:say: `$ev.sender.display_name.quick()` is absent"
        ]
    );
    // What comes after it in the action is not carried out either, and
    // the next firing is one of its own.
    let mut rig = speaking("greet", "\"\nsay $ev.sender.owner.name.quick()\nsay never\n\"");
    rig.fire(&jane_said("say", "hi"));
    assert_eq!(rig.spoken(), []);
    let ticker = Source::Object {
        id: Some(Uuid::from_bytes([7; 16])),
        name: "Ticker".to_string(),
        owner: jane(),
        group_owned: false,
    };
    // An owner the grid has not named has no name to say.
    rig.fire(&chat_of("say", ticker, "tick").unwrap());
    assert_eq!(rig.spoken(), []);
    assert_eq!(rig.log().len(), 4);
}

#[test]
fn a_refused_line_ends_the_action_unless_it_is_tried() {
    let mut rig = speaking("greet", "\"\nsay first\nsay second\n\"");
    rig.refused = vec!["first"];
    rig.fire(&jane_said("say", "hi"));
    assert_eq!(rig.spoken(), [line("greet", 0, SAY, "first")]);
    assert_eq!(
        rig.log(),
        [
            "handler greet: acting on chat:say",
            "handler greet: say first refused: the stand-in refuses it"
        ]
    );
    // The log names the command with its channel as it was written.
    let mut rig = speaking("greet", "\"\ntry say /5 first $ev.sender.name\nshout second\n\"");
    rig.refused = vec!["first Jane Doe"];
    rig.fire(&jane_said("say", "hi"));
    assert_eq!(
        rig.spoken(),
        [line("greet", 5, SAY, "first Jane Doe"), line("greet", 0, SHOUT, "second")]
    );
    assert_eq!(
        rig.log(),
        [
            "handler greet: acting on chat:say",
            "handler greet: say /5 first Jane Doe refused: the stand-in refuses it"
        ]
    );
}

#[test]
fn a_sent_line_is_read_by_its_channel_and_who_said_it() {
    // Scenario "A channel" of "Scalar types": the word is read as one.
    let mut rig = Rig::new();
    rig.set(&[
        "count event sent:chat",
        "count action handler count pause reset",
        "count filter add $ev.channel == -5",
    ]);
    rig.ok("count enable");
    rig.set(&["count disable", "count filter clear", "count filter add $ev.channel == public"]);
    let reason = rig.err("count enable");
    assert!(reason.contains("`public`") && reason.contains("`channel`"), "{reason}");
    // Scenario "Channels" of "Order of values".
    rig.set(&["count filter clear", "count filter add $ev.channel > 0", "count enable"]);
    rig.fire(&said_on(5, "open", Origin::Operator));
    assert_eq!(rig.log(), ["handler count: acting on sent:chat"]);
    rig.fire(&said_on(0, "hello", Origin::Operator));
    rig.fire(&said_on(-5, "hello", Origin::Operator));
    assert_eq!(rig.log(), [] as [&str; 0]);
    // A channel has an order with a channel only, and is no text.
    for test in ["$ev.channel > $ev.time", "$ev.channel contains 5", "$ev.channel == $ev.text"] {
        rig.set(&["count disable", "count filter clear"]);
        rig.ok(&format!("count filter add {test}"));
        assert!(rig.err("count enable").contains("`channel`"), "{test}");
    }
    // Who gave the command, and that it is no automatic response.
    rig.set(&[
        "count filter clear",
        "count filter add $ev.by == handler",
        "count filter add $ev.auto == false",
        "count filter add $ev.text starts hel",
        "count enable",
    ]);
    rig.fire(&said_on(0, "hello", Origin::Operator));
    assert_eq!(rig.log(), [] as [&str; 0]);
    rig.fire(&said_on(0, "hello", Origin::Handler(Standing::Held)));
    assert_eq!(rig.log(), ["handler count: acting on sent:chat"]);
}

#[test]
fn a_handler_for_the_family_sent_reads_what_one_of_the_two_carries() {
    // Scenario "A field of the other sent event" of "Sent chat events":
    // a pause keyed on the recipient gives up a line of chat. `to` of
    // the family is an avatar or a group, which the key narrows.
    let mut rig = Rig::new();
    rig.set(&[
        "seen event sent",
        "seen pause key $ev.to.Avatar",
        "seen action handler seen pause reset",
        "seen enable",
    ]);
    rig.fire(&said_on(0, "hello", Origin::Operator));
    assert_eq!(rig.log(), ["handler seen: gave up on sent:chat: `$ev.to.Avatar` is absent"]);
    rig.fire(&sent_to_jane("hello", false, SentBy::Operator));
    assert_eq!(rig.log(), ["handler seen: acting on sent:im"]);
    // A test on a field one of them lacks holds for the other only.
    let mut rig = Rig::new();
    rig.set(&[
        "said event sent",
        "said filter add $ev.channel == 0",
        "said action handler said pause reset",
        "said enable",
        "told event sent",
        "told filter add $ev.to.Avatar == jane.doe",
        "told action handler told pause reset",
        "told enable",
    ]);
    rig.fire(&said_on(0, "hello", Origin::Operator));
    assert_eq!(rig.log(), ["handler said: acting on sent:chat"]);
    rig.fire(&sent_to_jane("hello", false, SentBy::Operator));
    assert_eq!(rig.log(), ["handler told: acting on sent:im"]);
}
