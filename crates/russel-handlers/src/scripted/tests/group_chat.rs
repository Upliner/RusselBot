//! Group chat: the `group` events and `sent:group` as the handlers read
//! them, `to` of the family `sent`, and `group chat` in an action.

use super::*;
use russel_core::grouplog::testing::builders;
use russel_core::grouplog::GroupMessage;

/// A line of group chat as the stand-in carried it out.
fn said(handler: &str, group: &str, text: &str) -> (String, String, String) {
    (handler.to_string(), group.to_string(), text.to_string())
}

/// A rig with the enabled handler `name` for `group:chat` whose action
/// is `action`.
fn answering(name: &str, action: &str) -> Rig {
    let mut rig = Rig::new();
    rig.ok(&format!("{name} event group:chat"));
    rig.ok(&format!("{name} action {action}"));
    rig.ok(&format!("{name} enable"));
    rig
}

// -------------------------------------------------------------- the events

#[test]
fn group_messages_are_for_the_handler_command() {
    // Scenario "Group messages are for the handler command" of "Event
    // names".
    let mut rig = Rig::new();
    assert_eq!(rig.ok("x event group:notice"), "handler x: made, disabled, for group:notice");
    assert_eq!(rig.ok("y event group"), "handler y: made, disabled, for group");
    rig.set(&["x action im jane.doe notice", "x enable", "y action im jane.doe heard", "y enable"]);
    // `x` is handed group notices only, and `y` the lines of chat as well.
    rig.fire(&group_of(&notice_to_builders("Meeting", "Tonight at eight")));
    assert_eq!(rig.sent(), [pair("x", "notice"), pair("y", "heard")]);
    rig.fire(&jane_in_builders("anyone around?"));
    assert_eq!(rig.sent(), [pair("y", "heard")]);
    // What the bot says in a group is no `group` event: `sent` has it.
    rig.set(&["z event group:chat", "out event sent:group"]);
    rig.fire(&said_in_builders("hi", Origin::Operator));
    assert_eq!(rig.sent(), []);
    // Scenario "Not an event yet".
    let reason = rig.err("m event money:received");
    assert!(reason.starts_with("`money:received` is no event; the events are "), "{reason}");
    for name in ["`group`", "`group:chat`", "`group:notice`", "`sent:group`"] {
        assert!(reason.contains(name), "{name}: {reason}");
    }
    // A conference is no event.
    assert!(rig.err("c event group:conference").contains("`group:conference`"));
}

#[test]
fn a_group_event_is_read_by_its_fields() {
    let mut rig = Rig::new();
    rig.sight.groups = Some(vec![builders()]);
    rig.set(&[
        "help event group:chat",
        "help filter add $ev.text == !help",
        "help filter add $ev.group in $groups",
        &format!("help filter add $ev.group == {}", builders()),
        "help filter add $ev.group.name == Builders",
        "help filter add $ev.sender == jane.doe",
        "help action im $ev.sender $ev.group.name $ev.text",
        "help enable",
    ]);
    rig.fire(&jane_in_builders("!help"));
    rig.fire(&jane_in_builders("hello"));
    assert_eq!(rig.sent(), [pair("help", "Builders !help")]);
    // A line has nothing of a notice.
    rig.set(&["subject event group:chat", "subject action im jane.doe $ev.subject"]);
    let reason = rig.err("subject enable");
    assert!(reason.contains("`subject`") && reason.contains("`group:chat`"), "{reason}");
    // The family has it, as a field that only a notice carries.
    rig.set(&["subject event group", "subject enable"]);
    rig.fire(&jane_in_builders("hello"));
    assert_eq!(
        rig.log().last().unwrap(),
        "handler subject: gave up on group:chat: `$ev.subject` is absent"
    );
    rig.fire(&group_of(&notice_to_builders("Meeting", "Tonight at eight")));
    assert_eq!(rig.sent(), [pair("subject", "Meeting")]);
}

#[test]
fn a_test_on_the_subject_of_a_notice_without_one_does_not_hold() {
    // Scenario "Notice without a subject" of "Group notice events".
    let mut rig = Rig::new();
    rig.set(&[
        "other event group:notice",
        "other filter add $ev.subject not contains meeting",
        "other action im jane.doe $ev.text",
        "other enable",
    ]);
    rig.fire(&group_of(&notice_to_builders("", "Tonight at eight")));
    assert_eq!(rig.sent(), []);
    rig.fire(&group_of(&notice_to_builders("Party", "On Friday")));
    rig.fire(&group_of(&notice_to_builders("A meeting", "Tonight at eight")));
    assert_eq!(rig.sent(), [pair("other", "On Friday")]);
    // A stored notice is told from a live one.
    let stored = GroupMessage {
        offline: true,
        ..notice_to_builders("Meeting", "Last week")
    };
    rig.set(&["live event group:notice", "live filter add $ev.offline == false"]);
    rig.set(&["live action im jane.doe $ev.subject", "live enable", "other disable"]);
    rig.fire(&group_of(&stored));
    rig.fire(&group_of(&notice_to_builders("Meeting", "Tonight at eight")));
    assert_eq!(rig.sent(), [pair("live", "Meeting")]);
    // For the family, a line of chat is neither.
    rig.set(&["live disable", "live event group", "live enable"]);
    rig.fire(&jane_in_builders("hello"));
    assert_eq!(rig.sent(), []);
}

// ------------------------------------------------- whom a sent event went to

#[test]
fn a_handler_for_sent_tells_which_of_the_two_it_went_to() {
    // Scenario "Which of the two" of "Whom a sent event went to".
    let mut rig = Rig::new();
    rig.set(&[
        "groups event sent",
        "groups filter add $ev.to.kind == group",
        "groups action handler groups pause reset",
        "groups enable",
    ]);
    rig.fire(&said_in_builders("hi", Origin::Operator));
    assert_eq!(rig.log(), ["handler groups: acting on sent:group"]);
    rig.fire(&sent_to_jane("hi", false, SentBy::Operator));
    rig.fire(&said_on(0, "hi", Origin::Operator));
    assert_eq!(rig.log(), [] as [&str; 0]);
    // Scenario "Narrowed to the avatar": a pause keyed on the avatar
    // gives up what went to a group.
    rig.set(&[
        "people event sent",
        "people pause key $ev.to.Avatar.uuid",
        "people action handler people pause reset",
        "people enable",
        "groups disable",
    ]);
    rig.fire(&sent_to_jane("hi", false, SentBy::Operator));
    assert_eq!(rig.log(), ["handler people: acting on sent:im"]);
    rig.fire(&said_in_builders("hi", Origin::Operator));
    assert_eq!(rig.log(), ["handler people: gave up on sent:group: `$ev.to.Avatar.uuid` is absent"]);
    // On `sent:group` it is the group, with a group's fields.
    rig.set(&[
        "club event sent:group",
        "club filter add $ev.to.name == Builders",
        &format!("club filter add $ev.to == {}", builders()),
        "club filter add $ev.by == operator",
        "club filter add $ev.auto == false",
        "club pause key $ev.to",
        "club action handler club pause reset",
        "club enable",
        "people disable",
    ]);
    rig.fire(&said_in_builders("hi", Origin::Operator));
    assert_eq!(rig.log(), ["handler club: acting on sent:group"]);
    rig.fire(&said_in_builders("hi", Origin::Handler(Standing::Held)));
    assert_eq!(rig.log(), [] as [&str; 0]);
}

#[test]
fn to_of_the_family_sent_is_no_avatar_by_itself() {
    // Scenario "No avatar by itself" of "Whom a sent event went to".
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet action im $ev.sender hello",
        "greet pause period 1h",
        "greet pause key $ev.sender",
        "greet:seen event sent",
        "greet:seen action handler greet pause start $ev.to",
    ]);
    let reason = rig.err("greet:seen enable");
    assert!(
        reason.contains("`greet:seen`") && reason.contains("`Avatar | Group`") && reason.contains("an `Avatar`"),
        "{reason}"
    );
    assert_eq!(rig.state("greet:seen"), "disabled");
    // Made for `sent:im`, or with the value narrowed, it is as it was.
    rig.set(&["greet:seen event sent:im", "greet:seen enable", "greet enable"]);
    rig.set(&["greet:seen disable", "greet:seen event sent"]);
    rig.set(&["greet:seen action handler greet pause start $ev.to.Avatar", "greet:seen enable"]);
    rig.fire(&sent_to_jane("x", false, SentBy::Operator));
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), []);
    // A line said in a group starts nobody's pause.
    rig.log();
    rig.fire(&said_in_builders("hi", Origin::Operator));
    assert_eq!(
        rig.log(),
        [
            "handler greet:seen: acting on sent:group",
            "handler greet:seen: gave up on sent:group: `$ev.to.Avatar` is absent"
        ]
    );
    // Nor is the union a value an `im` takes, or a test compares.
    rig.set(&["tell event sent", "tell action handler tell pause reset"]);
    rig.ok("tell filter add $ev.to == jane.doe");
    let reason = rig.err("tell enable");
    assert!(reason.contains("`Avatar | Group`"), "{reason}");
}

// ---------------------------------------------------- reading the command

#[test]
fn group_chat_takes_a_group_and_a_message() {
    let mut rig = Rig::new();
    rig.ok("help event group:chat");
    // Scenario "No word" of "Group chat in an action".
    for action in ["group chat $ev.group", "group chat", "try group chat Builders"] {
        let reason = rig.err(&format!("help action {action}"));
        assert!(reason.contains("`group chat` takes a group and a message"), "{action}: {reason}");
    }
    // Scenario "Another form of group" of "Commands an action may use".
    rig.ok("club event request:group");
    let reason = rig.err("club action group leave $ev.group");
    assert!(reason.contains("`group leave` is no command for an action"), "{reason}");
    assert!(reason.contains("`im`, `say`, `shout` and `whisper`, `group chat`"), "{reason}");
    assert!(reason.contains("`accept $ev`") && reason.contains("pause reset"), "{reason}");
    for form in [
        "list",
        "activate Builders",
        "invite Builders jane.doe",
        "join x",
        "info Builders",
        "chats",
    ] {
        let reason = rig.err(&format!("club action group {form}"));
        assert!(reason.contains("is no command for an action"), "{form}: {reason}");
    }
    assert!(rig.err("club action group").contains("`group` is no command for an action"));
    // Nothing was set.
    assert!(rig.err("help enable").contains("has no action"));
    // A word that is no value is refused as in any command.
    assert!(rig.err("help action group chat $nobody hello").contains("`$nobody`"));
    assert!(rig.err("help action group chat Builders hello $groups").contains("`$groups`"));
}

#[test]
fn group_chat_is_shown_as_it_was_written() {
    let mut rig = Rig::new();
    rig.ok("tell event im:avatar");
    let written = "group chat \"Night Owls\" $ev.sender.name wrote: $ev.text";
    assert_eq!(
        rig.ok("tell action group chat \"Night Owls\" $ev.sender.name wrote: $ev.text"),
        format!("handler tell: action: {written}")
    );
    assert!(rig.ok("tell show").ends_with(&format!("action:\n  {written}")));
    // A value in the group's place, a UUID, and `try`.
    rig.ok("help event group:chat");
    for written in [
        "group chat $ev.group I answer !help",
        "try group chat $ev.group $ev.text",
        &format!("group chat {} hello", builders()),
        "group chat Builders hello",
    ] {
        rig.ok(&format!("help action {written}"));
        assert!(rig.ok("help show").ends_with(&format!("action:\n  {written}")), "{written}");
    }
    // One of several commands.
    let script = "help action \"\n  group chat $ev.group one\n  try im $ev.sender two\n\"";
    assert_eq!(
        rig.ok(script),
        "handler help: action: group chat $ev.group one; try im $ev.sender two"
    );
}

// ------------------------------------------------------- what enable checks

#[test]
fn the_group_of_group_chat_is_a_group_and_its_words_are_text() {
    let mut rig = Rig::new();
    // Scenario "A value that is no group" of "The group of an action's
    // group chat".
    rig.set(&["help event group:chat", "help action group chat $ev.sender hello"]);
    let reason = rig.err("help enable");
    assert!(reason.contains("an `Avatar`") && reason.contains("a `Group`"), "{reason}");
    assert!(reason.contains("`help`") && reason.contains("`$ev.sender`"), "{reason}");
    // Scenario "A value that is no text" of "Group chat in an action".
    rig.ok("help action group chat $ev.group $ev.sender");
    let reason = rig.err("help enable");
    assert!(reason.contains("an `Avatar`") && reason.contains("a `string`"), "{reason}");
    // Nor a text in the group's place, nor a group among the words.
    for action in ["group chat $ev.text hello", "group chat $ev.group.name hello"] {
        rig.ok(&format!("help action {action}"));
        let reason = rig.err("help enable");
        assert!(reason.contains("a `string`") && reason.contains("a `Group`"), "{action}: {reason}");
    }
    rig.ok("help action group chat $ev.group $ev.group");
    assert!(rig.err("help enable").contains("a `string`"));
    // A field the event does not have.
    rig.ok("help action group chat $ev.to hello");
    assert!(rig.err("help enable").contains("`to`"));
    // A parameter: a text among the words, and none in the group's place.
    rig.set(&["help param add words string", "help param set words \"I answer\""]);
    rig.set(&[
        "help action group chat $ev.group $params.words !help",
        "help enable",
        "help disable",
    ]);
    rig.ok("help action group chat $params.words hello");
    let reason = rig.err("help enable");
    assert!(reason.contains("a `string`") && reason.contains("a `Group`"), "{reason}");
    assert_eq!(rig.state("help"), "disabled");
    // A group of another event: the one an invitation is into.
    rig.set(&[
        "club event request:group",
        "club action group chat $ev.group welcome",
        "club enable",
    ]);
    // A written group is not looked at before the action is carried out.
    rig.set(&[
        "tell event im:avatar",
        "tell action group chat \"No Such Group\" hello",
        "tell enable",
    ]);
}

#[test]
fn a_handler_for_sent_says_nothing_in_a_group() {
    let mut rig = Rig::new();
    // Scenario "A line in a group for every line" of "Commands an action
    // may use".
    rig.set(&["echo event sent:group", "echo action group chat $ev.to again"]);
    let reason = rig.err("echo enable");
    assert!(reason.contains("a handler for `sent` says nothing"), "{reason}");
    assert!(reason.contains("`echo`"), "{reason}");
    // For the family and the other two as well, a written group too.
    for event in ["sent", "sent:im", "sent:chat", "sent:group"] {
        rig.ok(&format!("echo event {event}"));
        for action in ["group chat Builders again", "try group chat Builders again"] {
            rig.ok(&format!("echo action {action}"));
            assert!(rig.err("echo enable").contains("says nothing"), "{event}: {action}");
        }
    }
    // And a handler for `sent:group` uses none of the others.
    rig.ok("echo event sent:group");
    rig.ok("echo action say $ev.text");
    assert!(rig.err("echo enable").contains("says nothing"));
    rig.ok("echo action im jane.doe $ev.text");
    assert!(rig.err("echo enable").contains("sends no instant message"));
    assert_eq!(rig.state("echo"), "disabled");
    // What sends nothing is still for such a handler.
    rig.set(&["echo action handler echo pause reset", "echo enable"]);
}

// ------------------------------------------------- carrying the command out

#[test]
fn a_written_group_goes_as_it_is_written() {
    // Scenario "A group written out" of "The group of an action's group
    // chat", as the request the action gives.
    let mut rig = Rig::new();
    rig.set(&[
        "tell event im:avatar",
        "tell action group chat \"Night Owls\" $ev.sender.name wrote: $ev.text",
        "tell enable",
    ]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.in_groups(), [said("tell", "Night Owls", "Jane Doe wrote: hi")]);
    assert_eq!(rig.log(), ["handler tell: acting on im:avatar"]);
    // A UUID is a written group as well.
    let mut rig = answering("help", &format!("group chat {} hello", builders()));
    rig.fire(&jane_in_builders("!help"));
    assert_eq!(rig.in_groups(), [said("help", &builders().to_string(), "hello")]);
}

#[test]
fn a_value_names_its_group_by_the_uuid_and_the_text_is_no_group() {
    // Scenario "An answer in the group" of "Group chat in an action".
    let mut rig = answering("help", "group chat $ev.group I answer !help");
    rig.ok("help disable");
    rig.set(&["help filter add $ev.text == !help", "help enable"]);
    rig.fire(&jane_in_builders("!help"));
    rig.fire(&jane_in_builders("hello"));
    assert_eq!(rig.in_groups(), [said("help", &builders().to_string(), "I answer !help")]);
    // Scenario "A text that looks like a group" of "The group of an
    // action's group chat": the text is one field of the request, and
    // the group another.
    let mut rig = answering("help", "group chat $ev.group $ev.text");
    rig.fire(&jane_in_builders("Dancers hello"));
    assert_eq!(rig.in_groups(), [said("help", &builders().to_string(), "Dancers hello")]);
    // Words of several spaces are joined with one.
    let mut rig = answering("help", "group chat $ev.group \"two  words\" $ev.sender.name");
    rig.fire(&jane_in_builders("x"));
    assert_eq!(rig.in_groups(), [said("help", &builders().to_string(), "two  words Jane Doe")]);
    // The group of a notice, and of a line the avatar's group list does
    // not name.
    let mut rig = Rig::new();
    rig.set(&["echo event group", "echo action group chat $ev.group $ev.text", "echo enable"]);
    let unlisted = GroupMessage {
        group_name: String::new(),
        ..notice_to_builders("Meeting", "Tonight")
    };
    rig.fire(&group_of(&unlisted));
    assert_eq!(rig.in_groups(), [said("echo", &builders().to_string(), "Tonight")]);
}

#[test]
fn an_absent_value_gives_the_firing_up() {
    // The display name of a speaker the bot has not looked up.
    let mut rig = answering("greet", "group chat $ev.group Welcome, $ev.sender.display_name");
    rig.fire(&jane_in_builders("hi"));
    assert_eq!(rig.in_groups(), []);
    assert_eq!(
        rig.log(),
        [
            "handler greet: acting on group:chat",
            "handler greet: gave up on group:chat: `$ev.sender.display_name` is absent"
        ]
    );
    // A line that names nobody has no sender at all.
    let nameless = GroupMessage {
        avatar: None,
        avatar_name: String::new(),
        ..line_in_builders("hi")
    };
    let mut rig = answering("greet", "group chat $ev.group Welcome, $ev.sender.name");
    rig.fire(&group_of(&nameless));
    assert_eq!(rig.in_groups(), []);
    assert_eq!(
        rig.log().last().unwrap(),
        "handler greet: gave up on group:chat: `$ev.sender.name` is absent"
    );
    // A group that is absent: the family `request` has one on an
    // invitation only.
    let mut rig = Rig::new();
    rig.set(&["club event request", "club action group chat $ev.group hello", "club enable"]);
    let offer = russel_core::perms::Request::new(
        russel_core::perms::Sender::Avatar {
            id: jane(),
            name: "Jane Doe".to_string(),
        },
        russel_core::perms::Ask::TpRequest { text: "come".to_string() },
    );
    let event = rig.waits(offer, &[]);
    rig.fire(&event);
    assert_eq!(rig.in_groups(), []);
    assert_eq!(
        rig.log().last().unwrap(),
        "handler club: gave up on request:tprequest: `$ev.group` is absent"
    );
}

#[test]
fn a_refused_line_in_a_group_ends_the_action_unless_it_is_tried() {
    let script = "help action \"\n  group chat $ev.group hello\n  im $ev.sender done\n\"";
    let mut rig = Rig::new();
    rig.set(&["help event group:chat", script, "help enable"]);
    rig.refused = vec!["hello"];
    rig.fire(&jane_in_builders("hi"));
    assert_eq!(rig.sent(), []);
    let log = rig.log();
    let uuid = builders();
    assert_eq!(
        log.last().unwrap(),
        &format!("handler help: group chat Builders <{uuid}> hello refused: the stand-in refuses it")
    );
    // Marked with `try`, the action goes on.
    let script = "help action \"\n  try group chat Builders hello\n  im $ev.sender done\n\"";
    rig.set(&["help disable", script, "help enable"]);
    rig.fire(&jane_in_builders("hi"));
    assert_eq!(rig.sent(), [pair("help", "done")]);
    assert_eq!(
        rig.log(),
        [
            "handler help: acting on group:chat",
            "handler help: group chat Builders hello refused: the stand-in refuses it"
        ]
    );
}
