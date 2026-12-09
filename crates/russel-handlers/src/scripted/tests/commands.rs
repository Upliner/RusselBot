//! `tplm`, `requesttp`, `sendtp`, `touch`, `addfriend`, `group invite`,
//! `attach`, `wear`, `detach`, `anim` and `sound` in an action, driven
//! with typed events and a stand-in for what the bot knows: how their
//! arguments are read when the action is set, what `enable` checks of
//! them, the requests a firing gives the bot, and the events their
//! flights hold back.

use super::requests::jane_doe;
use super::*;
use russel_core::events::{AttachmentKind, AvatarState, SitChangeKind};
use russel_core::grouplog::GroupMessage;
use russel_core::perms::Ask;
use russel_core::persist::Sitting;
use russel_protocol::inventory;
use russel_protocol::session::Source;
use russel_protocol::udp::messages::Click;

fn door() -> Uuid {
    Uuid::from_bytes([0xd0; 16])
}

fn asker_box() -> Uuid {
    Uuid::from_bytes([0xb0; 16])
}

fn collar_item() -> Uuid {
    Uuid::from_bytes([0xc0; 16])
}

fn bench() -> Uuid {
    Uuid::from_bytes([0xbe; 16])
}

fn standing() -> AvatarState {
    let here = Some([128.0, 128.0, 25.0]);
    events::avatar_state("Target", here, here, false, Sitting::Standing, "")
}

fn on_bench() -> AvatarState {
    let here = Some([128.0, 128.0, 25.0]);
    events::avatar_state("Target", here, Some([0.0, 0.0, 0.5]), true, Sitting::Object(bench()), "Bench")
}

/// A line said nearby by the box, or by an object that does not say
/// which it is.
fn box_says(id: Option<Uuid>, text: &str) -> Event {
    let source = Source::Object {
        id,
        name: "Asker".to_string(),
        owner: jane(),
        group_owned: false,
    };
    chat_of("say", source, text).expect("a line of chat")
}

fn attached(item: Uuid, point: u8) -> Event {
    attachment(AttachmentKind::Attached, item, point)
}

fn detached(item: Uuid, point: u8) -> Event {
    attachment(AttachmentKind::Detached, item, point)
}

/// Jane gives the avatar an object, whose item the offer names or not.
fn object_given(item: Option<Uuid>) -> Ask {
    Ask::Inventory {
        to: jane(),
        from_object: false,
        transaction: Uuid::nil(),
        asset_type: inventory::ASSET_OBJECT,
        text: "Hat".to_string(),
        item,
    }
}

fn given(handler: &str, request: Request) -> (String, Request) {
    (handler.to_string(), request)
}

fn text(text: &str) -> String {
    text.to_string()
}

impl Rig {
    /// Makes the handler `name` for `event` with these lines of `handler`
    /// after its event, and enables it.
    fn made(&mut self, name: &str, event: &str, lines: &[&str]) {
        self.ok(&format!("{name} event {event}"));
        for line in lines {
            self.ok(&format!("{name} {line}"));
        }
        self.ok(&format!("{name} enable"));
    }

    /// The commands answered at once since the last look.
    fn handed(&mut self) -> Vec<(String, Request)> {
        std::mem::take(&mut self.given)
    }

    /// The commands that wait for their answer, with their handlers.
    fn waiting(&self) -> Vec<(String, Request)> {
        let waiting = self.moving.iter();
        waiting.map(|(handler, request, _)| (handler.clone(), request.clone())).collect()
    }

    /// The bot answers the first command that waits, and the handlers go
    /// on.
    fn reply(&mut self, answer: Result<&str, &str>) {
        let (_, _, reply) = self.moving.pop_front().expect("a command waits");
        let _ = reply.send(match answer {
            Ok(text) => Response::Ok(Some(text.to_string())),
            Err(reason) => Response::Error(reason.to_string()),
        });
        self.carry_out();
    }

    /// The handler `name` for `event`, which tells Jane the event's type.
    fn telling(&mut self, name: &str, event: &str) {
        self.made(name, event, &["action im jane.doe $ev.type"]);
    }
}

// ------------------------------------------------- reading the commands

#[test]
fn the_six_are_read_by_position_and_shown_as_written() {
    let mut rig = Rig::new();
    rig.ok("x event im:avatar");
    let lines = [
        "tplm Landmarks/Club",
        "requesttp $ev.sender",
        "requesttp \"Jane Doe\" please come now",
        "sendtp $ev.sender \"This way\"",
        &format!("touch {} --face 2 --at 0.5,0.9", door()),
        &format!("touch {} --prim \"Next page\" --face 3", door()),
        "touch $ev.sender",
        "addfriend $ev.sender",
        "group invite Builders $ev.sender",
    ];
    for line in lines {
        assert_eq!(rig.ok(&format!("x action {line}")), format!("handler x: action: {line}"));
    }
    // Every one of them in a script, given back by `show`.
    let script: String = lines.iter().map(|line| format!("{}\n", line.replace('"', "\\\""))).collect();
    rig.ok(&format!("x action \"{script}\""));
    let shown = rig.ok("x show");
    for line in lines {
        assert!(shown.contains(&format!("\n  {line}")), "{line}: {shown}");
    }
}

#[test]
fn what_is_written_wrongly_is_refused_when_the_action_is_set() {
    let mut rig = Rig::new();
    rig.ok("press event chat");
    // Scenario "A value for an option" of "Touch in an action".
    let reason = rig.err("press action touch $ev.sender.Object --face $params.face");
    assert!(reason.contains("what `--face` takes is written out"), "{reason}");
    let reason = rig.err("press action touch $ev.sender.Object --at $params.at");
    assert!(reason.contains("what `--at` takes is written out"), "{reason}");
    // Scenarios "A value for the prim" and "A prim name that is refused
    // when the action is set".
    let reason = rig.err("press action touch $ev.sender.Object --prim $ev.text");
    assert!(reason.contains("what `--prim` takes is written out"), "{reason}");
    let reason = rig.err(&format!("press action touch {} --prim A --prim B", door()));
    assert!(reason.contains("`--prim` is given twice"), "{reason}");
    let reason = rig.err(&format!("press action touch {} --prim", door()));
    assert!(reason.contains("`--prim` takes one name"), "{reason}");
    // The options as the `touch` command reads them.
    let reason = rig.err(&format!("press action touch {} --face 9000", door()));
    assert!(reason.contains("not the number of a face"), "{reason}");
    let reason = rig.err(&format!("press action touch {} --at 2,2", door()));
    assert!(reason.contains("not a point on a face"), "{reason}");
    let reason = rig.err(&format!("press action touch {} --face", door()));
    assert!(reason.contains("`--face` takes the number of a face"), "{reason}");
    // One object, a UUID or a value.
    assert!(rig.err("press action touch door").contains("an object is given by its UUID"));
    assert!(rig.err("press action touch").contains("`touch` takes an object"));
    let reason = rig.err(&format!("press action touch {} $ev.sender.Object", door()));
    assert!(reason.contains("`touch` takes one object"), "{reason}");
    // An avatar, and then the message.
    for name in ["requesttp", "sendtp", "addfriend"] {
        let reason = rig.err(&format!("press action {name}"));
        assert!(reason.contains(&format!("`{name}` takes an avatar")), "{reason}");
    }
    assert!(rig.err("press action tplm").contains("`tplm` takes one landmark"));
    assert!(rig.err("press action tplm Landmarks Club").contains("`tplm` takes one landmark"));
    let reason = rig.err("press action group invite Builders");
    assert!(reason.contains("`group invite` takes a group and an avatar"), "{reason}");
    let reason = rig.err("press action group invite Builders jane.doe now");
    assert!(reason.contains("`group invite` takes a group and an avatar"), "{reason}");
}

#[test]
fn joining_listing_and_answering_are_not_for_an_action() {
    let mut rig = Rig::new();
    rig.ok("club event im:avatar");
    // Scenario "Joining is not for an action" of "Offers in an action",
    // and "Other commands that move", "Commands that only answer" and
    // "Lists are not for an action" of "Commands an action may use".
    for (line, name) in [
        ("group join 01234567-9abc-defe-dcba-987654321000", "group join"),
        ("group activate Builders", "group activate"),
        ("group leave Builders", "group leave"),
        ("persist", "persist"),
        ("inventory", "inventory"),
        ("scan", "scan"),
        ("status", "status"),
        ("list trusted add $ev.sender", "list"),
    ] {
        let reason = rig.err(&format!("club action {line}"));
        assert!(
            reason.contains(&format!("`{name}` is no command for an action")),
            "{line}: {reason}"
        );
        assert!(reason.contains("an action may use"), "{line}: {reason}");
        // The list names the new commands.
        for command in [
            "`tplm`",
            "`requesttp`",
            "`sendtp`",
            "`addfriend`",
            "`touch`",
            "`group invite`",
            "`attach`",
            "`wear`",
            "`detach`",
            "`anim play`",
            "`anim stop`",
            "`sound`",
        ] {
            assert!(reason.contains(command), "{command}: {reason}");
        }
    }
}

// --------------------------------------------------------- what enable checks

#[test]
fn an_avatar_an_object_a_group_and_a_message_have_their_types() {
    let mut rig = Rig::new();
    // Scenario "Not an avatar" of "Teleports with others in an action".
    rig.set(&["lift event im", "lift action sendtp $ev.sender"]);
    let reason = rig.err("lift enable");
    assert!(reason.contains("`Sender`") && reason.contains("`Avatar`"), "{reason}");
    // Scenario "A sender is no object" of "Touch in an action".
    rig.set(&["press event chat", "press action touch $ev.sender"]);
    let reason = rig.err("press enable");
    assert!(reason.contains("`Sender`") && reason.contains("`Object`"), "{reason}");
    // A word of a message is a `string`.
    rig.set(&["ask event im:avatar", "ask action requesttp jane.doe $ev.time"]);
    let reason = rig.err("ask enable");
    assert!(reason.contains("`time`") && reason.contains("`string`"), "{reason}");
    // A group is a `Group`, an avatar of an invitation an `Avatar`.
    rig.set(&["join event im:avatar", "join action group invite $ev.sender $ev.sender"]);
    let reason = rig.err("join enable");
    assert!(reason.contains("`Group` is asked for"), "{reason}");
    rig.set(&["join event group:chat", "join action group invite $ev.group $ev.group"]);
    let reason = rig.err("join enable");
    assert!(reason.contains("`Avatar` is asked for"), "{reason}");
    // What fits is enabled.
    rig.set(&["join action group invite $ev.group $ev.sender", "join enable"]);
    rig.set(&["lift event im:avatar", "lift action sendtp $ev.sender", "lift enable"]);
    rig.set(&["press event chat", "press action touch $ev.sender.Object", "press enable"]);
    for name in ["join", "lift", "press"] {
        assert_eq!(rig.state(name), "enabled", "{name}");
    }
}

// ------------------------------------------------- the requests of a firing

#[test]
fn a_teleport_is_offered_or_asked_for_with_its_message() {
    // Scenario "Come to me".
    let mut rig = Rig::new();
    rig.made(
        "lift",
        "im:avatar",
        &["filter add $ev.text == \"take me\"", "action sendtp $ev.sender \"This way\""],
    );
    rig.fire(&janes("take me"));
    let to = jane().to_string();
    let message = text("This way");
    assert_eq!(rig.handed(), [given("lift", Request::SendTp { to, message })]);
    assert_eq!(rig.log(), ["handler lift: acting on im:avatar"]);
    rig.fire(&janes("take you"));
    assert_eq!(rig.handed(), []);
    // Scenario "A message from a value".
    let mut rig = Rig::new();
    rig.made(
        "ask",
        "im:avatar",
        &[
            "param note type string",
            "param note set please come",
            "action requesttp \"Jane Doe\" $params.note now",
        ],
    );
    rig.fire(&janes("hi"));
    let (to, message) = (text("Jane Doe"), text("please come now"));
    assert_eq!(rig.handed(), [given("ask", Request::AskTp { to, message })]);
    // Without a message the request has none.
    rig.ok("ask disable");
    rig.ok("ask action requesttp $ev.sender");
    rig.ok("ask enable");
    rig.fire(&janes("hi"));
    let (to, message) = (jane().to_string(), String::new());
    assert_eq!(rig.handed(), [given("ask", Request::AskTp { to, message })]);
}

#[test]
fn the_object_that_spoke_is_touched() {
    // Scenario "The object that spoke".
    let mut rig = Rig::new();
    rig.made(
        "press",
        "chat",
        &[
            "filter add $ev.sender is Object",
            "filter add $ev.text == \"touch me\"",
            "action touch $ev.sender.Object",
        ],
    );
    rig.fire(&box_says(Some(asker_box()), "touch me"));
    let touched = Request::Touch(asker_box().to_string(), russel_core::control::Aim::default());
    assert_eq!(rig.handed(), [given("press", touched)]);
    rig.fire(&jane_says("touch me"));
    rig.fire(&box_says(Some(asker_box()), "hello"));
    assert_eq!(rig.handed(), []);
    // An object that does not say which it is gives the firing up.
    rig.log();
    rig.fire(&box_says(None, "touch me"));
    assert_eq!(rig.handed(), []);
    assert_eq!(
        rig.log(),
        [
            "handler press: acting on chat:say",
            "handler press: gave up on chat:say: `$ev.sender.Object` does not say which object it is: it has no UUID",
        ]
    );
}

#[test]
fn a_face_written_out_is_clicked() {
    // Scenario "A face written out".
    let mut rig = Rig::new();
    rig.made("door", "im:avatar", &[&format!("action touch {} --face 2", door())]);
    rig.fire(&janes("open"));
    let click = Click {
        face: 2,
        ..Click::default()
    };
    assert_eq!(rig.handed(), [given("door", Request::Touch(door().to_string(), click.into()))]);
    rig.ok("door disable");
    rig.ok(&format!("door action touch {} --at 0.25,0.75 --face 1", door()));
    rig.ok("door enable");
    rig.fire(&janes("open"));
    let click = Click { face: 1, at: [0.25, 0.75] };
    assert_eq!(rig.handed(), [given("door", Request::Touch(door().to_string(), click.into()))]);
}

#[test]
fn a_prim_written_out_is_handed_on() {
    // Scenario "A prim written out": the command finds the prim.
    let mut rig = Rig::new();
    rig.made(
        "door",
        "im:avatar",
        &[&format!("action touch {} --prim \" Next \" --face 3", door())],
    );
    rig.fire(&janes("open"));
    let aim = russel_core::control::Aim {
        prim: Some("Next".into()),
        click: Click {
            face: 3,
            ..Click::default()
        },
    };
    assert_eq!(rig.handed(), [given("door", Request::Touch(door().to_string(), aim))]);
}

#[test]
fn an_invitation_goes_to_who_asks() {
    // Scenario "An invitation for who asks".
    let mut rig = Rig::new();
    rig.made(
        "join",
        "im:avatar",
        &["filter add $ev.text == \"invite me\"", "action group invite Builders $ev.sender"],
    );
    rig.fire(&janes("invite me"));
    let invite = GroupRequest::Invite {
        group: text("Builders"),
        avatar: jane().to_string(),
    };
    assert_eq!(rig.handed(), [given("join", Request::Group(invite))]);
    // In a handler for a group's line: the group and who said it, by
    // their UUIDs; a line that names nobody gives the firing up.
    let mut rig = Rig::new();
    rig.made("join", "group:chat", &["action group invite $ev.group $ev.sender"]);
    rig.fire(&jane_in_builders("invite me"));
    let invite = GroupRequest::Invite {
        group: russel_core::grouplog::testing::builders().to_string(),
        avatar: jane().to_string(),
    };
    assert_eq!(rig.handed(), [given("join", Request::Group(invite))]);
    rig.log();
    let unnamed = GroupMessage {
        avatar: None,
        ..line_in_builders("invite me")
    };
    rig.fire(&group_of(&unnamed));
    assert_eq!(rig.handed(), []);
    assert_eq!(
        rig.log(),
        [
            "handler join: acting on group:chat",
            "handler join: gave up on group:chat: `$ev.sender` is absent"
        ]
    );
}

#[test]
fn a_payer_is_offered_friendship() {
    // Scenario "Friendship for a payer".
    let mut rig = Rig::new();
    rig.made(
        "thanks",
        "money:received",
        &["filter add $ev.amount >= 1000", "action addfriend $ev.party.Avatar \"Thank you\""],
    );
    rig.fire(&money_of(&paid_by_jane(999)));
    assert_eq!(rig.handed(), []);
    rig.fire(&money_of(&paid_by_jane(1000)));
    let (to, message) = (jane().to_string(), text("Thank you"));
    assert_eq!(rig.handed(), [given("thanks", Request::AddFriend { to, message })]);
}

#[test]
fn a_refusal_ends_the_action_and_is_logged() {
    let mut rig = Rig::new();
    rig.made(
        "join",
        "im:avatar",
        &["action \"group invite Builders $ev.sender\nim $ev.sender invited\n\""],
    );
    rig.given_refusal = Some("the avatar may not invite into Builders");
    rig.fire(&janes("invite me"));
    assert_eq!(rig.sent(), []);
    assert_eq!(
        rig.log(),
        [
            "handler join: acting on im:avatar".to_string(),
            format!(
                "handler join: group invite Builders Jane Doe <{}> refused: the avatar may not invite into Builders",
                jane()
            ),
        ]
    );
}

// ------------------------------------------- what a teleport holds back

#[test]
fn a_landmarks_arrival_is_its_own() {
    // Scenario "By a landmark" of "Events of an action's movement".
    let mut rig = Rig::new();
    rig.sight.state = Some(standing());
    rig.made(
        "club",
        "im:avatar",
        &["action \"tplm Landmarks/Club\nim $ev.sender \\\"I am there\\\"\n\""],
    );
    rig.telling("log", "region:entered");
    rig.fire(&janes("go club"));
    assert_eq!(rig.waiting(), [given("club", Request::Tplm(text("Landmarks/Club")))]);
    rig.fire(&left());
    rig.fire(&entered("Club"));
    rig.fire(&teleport(None));
    assert_eq!(rig.sent(), []);
    // The message goes out when the avatar has arrived.
    rig.reply(Ok("arrived in Club"));
    assert_eq!(rig.sent(), [pair("club", "I am there")]);
    // The next arrival is handed on.
    rig.fire(&entered("Club"));
    assert_eq!(rig.sent(), [pair("log", "region:entered")]);
    // A refused `tplm` ends the action.
    rig.fire(&janes("go club"));
    rig.reply(Err("no item named \"Club\" was found in \"Landmarks\""));
    assert_eq!(rig.sent(), []);
    assert_eq!(
        rig.log().last().map(String::as_str),
        Some("handler club: tplm Landmarks/Club refused: no item named \"Club\" was found in \"Landmarks\"")
    );
}

#[test]
fn a_teleport_that_was_asked_for_is_handed_on() {
    // Scenario "A teleport that was asked for".
    let mut rig = Rig::new();
    rig.made("fetch", "im:avatar", &["action requesttp \"Jane Doe\""]);
    rig.telling("log", "region:entered");
    rig.fire(&janes("come here"));
    assert_eq!(rig.handed().len(), 1);
    // Jane's offer comes a minute later, and the bot follows it.
    rig.later(60);
    rig.fire(&left());
    rig.fire(&entered("Club"));
    assert_eq!(rig.sent(), [pair("log", "region:entered")]);
}

#[test]
fn a_landmark_out_of_a_seat_owes_the_stand_up() {
    let mut rig = Rig::new();
    rig.sight.state = Some(on_bench());
    rig.made("club", "im:avatar", &["action tplm Landmarks/Club"]);
    rig.telling("stood", "sit:stood");
    rig.fire(&janes("go club"));
    rig.reply(Ok("arrived in Club"));
    rig.sight.state = Some(standing());
    // The stand-up after the arrival is the teleport's.
    rig.fire(&sit(SitChangeKind::Stood));
    assert_eq!(rig.sent(), []);
    rig.fire(&sit(SitChangeKind::Stood));
    assert_eq!(rig.sent(), [pair("stood", "sit:stood")]);
    // A `requesttp` owes none: it takes the avatar off no seat by itself.
    rig.sight.state = Some(on_bench());
    rig.made("fetch", "im:object", &["action requesttp jane.doe"]);
    rig.fire(&objects_saying(Some(bench()), jane(), "come"));
    rig.fire(&sit(SitChangeKind::Stood));
    assert_eq!(rig.sent(), [pair("stood", "sit:stood")]);
}

// ------------------------------------------------- the inventory: reading

#[test]
fn the_inventory_commands_are_read_and_shown_as_written() {
    let mut rig = Rig::new();
    rig.ok("x event attachment:detached");
    let lines = [
        "attach $ev.item",
        "attach Objects/Collar neck",
        "attach \"Objects/Blue collar\" left hand",
        "wear Clothing/Hat",
        "wear $ev.item",
        "detach $ev.item",
        "detach left hand",
        "detach Objects/Collar",
        "anim play Animations/Dance",
        "anim stop Animations/Dance",
        "sound Sounds/Coin",
        &format!("wear {}", collar_item()),
    ];
    for line in lines {
        assert_eq!(rig.ok(&format!("x action {line}")), format!("handler x: action: {line}"));
    }
    let script: String = lines.iter().map(|line| format!("{}\n", line.replace('"', "\\\""))).collect();
    rig.ok(&format!("x action \"{script}\""));
    let shown = rig.ok("x show");
    for line in lines {
        assert!(shown.contains(&format!("\n  {line}")), "{line}: {shown}");
    }
}

#[test]
fn a_body_part_a_point_and_play_or_stop_are_written_out() {
    let mut rig = Rig::new();
    rig.ok("x event attachment:detached");
    let reason = rig.err("x action attach $ev.item $params.where");
    assert!(reason.contains("a body part is written out"), "{reason}");
    let reason = rig.err("x action anim $params.what Dance");
    assert!(reason.contains("`play` or `stop` written out"), "{reason}");
    let reason = rig.err("x action anim play");
    assert!(reason.contains("`anim play ITEM` or `anim stop ITEM`"), "{reason}");
    let reason = rig.err("x action detach left $params.hand");
    assert!(reason.contains("is written out"), "{reason}");
    let reason = rig.err("x action detach $ev.item now");
    assert!(reason.contains("is written out"), "{reason}");
    assert!(rig.err("x action detach").contains("`detach` takes an item"));
    assert!(rig.err("x action attach").contains("`attach` takes an item"));
    assert!(rig.err("x action wear a b").contains("`wear` takes one item"));
    assert!(rig.err("x action sound").contains("`sound` takes one item"));
}

#[test]
fn an_item_is_a_uuid_or_an_item_and_never_a_text() {
    // Scenario "A text is no path".
    let mut rig = Rig::new();
    rig.set(&["dress event im", "dress action wear $ev.text"]);
    let reason = rig.err("dress enable");
    assert!(reason.contains("`string`") && reason.contains("`uuid`"), "{reason}");
    for action in [
        "attach $ev.text",
        "detach $ev.text",
        "anim play $ev.text",
        "sound $ev.text",
        "tplm $ev.text",
    ] {
        rig.ok(&format!("dress action {action}"));
        let reason = rig.err("dress enable");
        assert!(reason.contains("`string`") && reason.contains("`uuid`"), "{action}: {reason}");
    }
    // A parameter there is none of is asked for.
    rig.set(&["dress action wear $params.what"]);
    let reason = rig.err("dress enable");
    assert!(reason.contains("handler dress param what type"), "{reason}");
    // A `uuid` and an `Item` go.
    rig.set(&["keep event attachment:detached", "keep action attach $ev.item", "keep enable"]);
    rig.set(&["gift event request:inventory", "gift action wear $ev.item", "gift enable"]);
    rig.set(&["x event im", "x param hat type uuid"]);
    rig.ok(&format!("x param hat set {}", collar_item()));
    rig.set(&["x action wear $params.hat", "x enable"]);
    for name in ["keep", "gift", "x"] {
        assert_eq!(rig.state(name), "enabled", "{name}");
    }
}

// ------------------------------------------------- the inventory: firings

#[test]
fn what_came_off_goes_back_on() {
    // Scenario "Back on".
    let mut rig = Rig::new();
    rig.made(
        "keep",
        "attachment:detached",
        &["filter add $ev.point == 2", "action attach $ev.item"],
    );
    rig.fire(&detached(collar_item(), 3));
    assert_eq!(rig.waiting(), []);
    rig.fire(&detached(collar_item(), 2));
    let attach = Request::Attach {
        item: collar_item().to_string(),
        part: None,
    };
    assert_eq!(rig.waiting(), [given("keep", attach)]);
    rig.reply(Ok("attached"));
    assert_eq!(rig.log(), ["handler keep: acting on attachment:detached"]);
}

#[test]
fn a_dance_starts_and_stops_on_request() {
    // Scenario "A dance on request".
    let mut rig = Rig::new();
    rig.made(
        "dance",
        "im:avatar",
        &["filter add $ev.text == dance", "action anim play Animations/Dance"],
    );
    rig.made(
        "stop",
        "im:avatar",
        &["filter add $ev.text == stop", "action anim stop Animations/Dance"],
    );
    rig.fire(&janes("dance"));
    rig.fire(&janes("stop"));
    let anim = |stop| Request::Anim {
        stop,
        item: text("Animations/Dance"),
    };
    assert_eq!(rig.handed(), [given("dance", anim(false)), given("stop", anim(true))]);
}

#[test]
fn a_sound_plays_for_each_payment() {
    // Scenario "A sound for a payment".
    let mut rig = Rig::new();
    rig.made("coin", "money:received", &["action sound Sounds/Coin"]);
    rig.fire(&money_of(&paid_by_jane(5)));
    rig.fire(&money_of(&paid_by_jane(10)));
    let sound = || given("coin", Request::Sound(text("Sounds/Coin")));
    assert_eq!(rig.handed(), [sound(), sound()]);
}

#[test]
fn a_body_part_goes_as_it_was_written() {
    // Scenario "A body part written out".
    let mut rig = Rig::new();
    rig.made(
        "collar",
        "im:avatar",
        &["filter add $ev.text == on", "action attach Objects/Collar neck"],
    );
    rig.made("hand", "im:avatar", &["filter add $ev.text == off", "action detach left hand"]);
    rig.fire(&janes("on"));
    let attach = Request::Attach {
        item: text("Objects/Collar"),
        part: Some(text("neck")),
    };
    assert_eq!(rig.waiting(), [given("collar", attach)]);
    rig.reply(Ok("attached"));
    rig.fire(&janes("off"));
    assert_eq!(rig.waiting(), [given("hand", Request::Detach(text("left hand")))]);
}

#[test]
fn what_was_just_given_is_worn_if_the_offer_says_which() {
    // Scenario "What was just given", without the bot.
    let mut rig = Rig::new();
    rig.made("gift", "request:inventory", &["action \"accept $ev\ntry wear $ev.item\n\""]);
    rig.asked(jane_doe(), object_given(Some(collar_item())));
    assert_eq!(rig.answered().len(), 1);
    assert_eq!(rig.waiting(), [given("gift", Request::Wear(collar_item().to_string()))]);
    rig.reply(Ok("wearing"));
    rig.log();
    // An offer that does not say which item it is: accepted, and then
    // the `wear` gives the firing up.
    rig.asked(jane_doe(), object_given(None));
    assert_eq!(rig.answered().len(), 1);
    assert_eq!(rig.waiting(), []);
    let log = rig.log();
    assert_eq!(
        log.last().map(String::as_str),
        Some("handler gift: gave up on request:inventory: `$ev.item` does not say which item it is: it has no UUID"),
        "{log:?}"
    );
}

// ------------------------------------------- what an outfit holds back

#[test]
fn its_own_attachment_is_handed_to_no_scripted_handler() {
    // Scenarios "Its own attachment" and "The operator's attachment".
    let mut rig = Rig::new();
    rig.made("keep", "attachment:detached", &["action attach $ev.item"]);
    rig.made("worn", "attachment:attached", &["action im \"Rig Owner\" attached"]);
    rig.fire(&detached(collar_item(), 2));
    assert_eq!(rig.waiting().len(), 1);
    // The event of the outcome, before the answer and after it.
    rig.fire(&attached(collar_item(), 2));
    rig.reply(Ok("attached"));
    assert_eq!(rig.sent(), []);
    // The operator's.
    rig.fire(&attached(collar_item(), 2));
    assert_eq!(rig.sent(), [pair("worn", "attached")]);
}

#[test]
fn two_handlers_that_undo_each_other_act_once() {
    // Scenario "Two handlers that undo each other".
    let mut rig = Rig::new();
    rig.made("keep", "attachment:detached", &["action attach $ev.item"]);
    rig.made("strip", "attachment:attached", &["action detach $ev.item"]);
    rig.fire(&detached(collar_item(), 2));
    rig.fire(&attached(collar_item(), 2));
    rig.reply(Ok("attached"));
    assert_eq!(rig.waiting(), []);
    assert_eq!(rig.log(), ["handler keep: acting on attachment:detached"]);
    // A `wear` and a `detach` of an action hold them back as well.
    let mut rig = Rig::new();
    rig.made("dress", "im:avatar", &["action \"wear Clothing/Hat\ndetach Objects/Collar\n\""]);
    rig.telling("log", "attachment");
    rig.fire(&janes("dress"));
    rig.fire(&attached(collar_item(), 2));
    rig.reply(Ok("wearing"));
    rig.fire(&detached(collar_item(), 2));
    rig.reply(Ok("detached"));
    assert_eq!(rig.sent(), []);
    rig.fire(&detached(collar_item(), 2));
    assert_eq!(rig.sent(), [pair("log", "attachment:detached")]);
}

#[test]
fn an_animation_holds_nothing_back() {
    // Scenario "An animation holds nothing back": the `anim play` is
    // given, and not answered yet.
    let mut rig = Rig::new();
    rig.made("dance", "im:avatar", &["action anim play Animations/Dance"]);
    rig.telling("worn", "attachment:attached");
    rig.handlers.fire(&janes("dance"), &rig.sight, rig.now);
    let job = rig.handlers.next(&rig.sight, rig.now).expect("the anim is given");
    assert_eq!(job.handler, "dance");
    rig.handlers.fire(&attached(collar_item(), 2), &rig.sight, rig.now);
    let next = rig.handlers.next(&rig.sight, rig.now).expect("worn acts");
    assert_eq!(next.handler, "worn");
}

#[test]
fn a_held_back_attachment_writes_no_line_and_is_not_counted() {
    let mut rig = Rig::new();
    rig.made("keep", "attachment:detached", &["action attach $ev.item"]);
    rig.made("log", "attachment", &["rate limit 2", "action im jane.doe $ev.type"]);
    // `log` is handed the detach: one firing of its two.
    rig.fire(&detached(collar_item(), 2));
    assert_eq!(rig.sent(), [pair("log", "attachment:detached")]);
    rig.log();
    for _ in 0..5 {
        rig.fire(&attached(collar_item(), 2));
    }
    rig.reply(Ok("attached"));
    assert_eq!(rig.log(), [] as [String; 0]);
    // What was held back counted for nothing: the second firing of the
    // period is there still.
    rig.fire(&attached(collar_item(), 2));
    assert_eq!(rig.sent(), [pair("log", "attachment:attached")]);
    assert_eq!(rig.state("log"), "enabled");
}

#[test]
fn each_flight_holds_back_its_own_families_only() {
    // A `tp` holds no `attachment` event back.
    let mut rig = Rig::new();
    rig.sight.state = Some(standing());
    rig.made("club", "im:avatar", &["action tp 128 128 25 Club"]);
    rig.telling("worn", "attachment:attached");
    rig.telling("log", "region:entered");
    rig.fire(&janes("go club"));
    rig.fire(&attached(collar_item(), 2));
    rig.fire(&entered("Club"));
    assert_eq!(rig.sent(), [pair("worn", "attachment:attached")]);
    rig.reply(Ok("arrived"));
    // An `attach` holds no `region` event back.
    rig.made("keep", "attachment:detached", &["action attach $ev.item"]);
    rig.fire(&detached(collar_item(), 2));
    rig.fire(&attached(collar_item(), 2));
    rig.fire(&entered("Club"));
    assert_eq!(rig.sent(), [pair("log", "region:entered")]);
}

// -------------------------------------------------------------- sleep

/// `greet` for `im:avatar`, with these lines as its action, enabled.
fn sleeper(lines: &[&str]) -> Rig {
    let mut rig = Rig::new();
    rig.made("greet", "im:avatar", &[&format!("action \"{}\"", lines.join("\n"))]);
    rig
}

/// When the handlers are to be asked again: the end of the earliest
/// sleep.
fn deadline(rig: &Rig) -> Option<Instant> {
    russel_core::handler::Handler::deadline(&rig.handlers)
}

/// The handlers are asked again `millis` after `start`.
fn at(rig: &mut Rig, start: Instant, millis: u64) {
    rig.now = start + Duration::from_millis(millis);
    rig.carry_out();
}

#[test]
fn a_sleep_lets_its_time_pass_before_the_next_command() {
    // Scenario "A moment before the answer" of "Sleep in an action".
    let mut rig = sleeper(&["sleep 3s", "im $ev.sender hello"]);
    let start = rig.now;
    assert_eq!(deadline(&rig), None);
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), []);
    assert_eq!(deadline(&rig), Some(start + Duration::from_secs(3)));
    at(&mut rig, start, 2999);
    assert_eq!(rig.sent(), []);
    at(&mut rig, start, 3000);
    assert_eq!(rig.sent(), [pair("greet", "hello")]);
    assert_eq!(deadline(&rig), None);
    // A sleep writes no line.
    assert_eq!(rig.log(), ["handler greet: acting on im:avatar"]);
}

#[test]
fn a_sleep_is_written_out_or_a_duration_value() {
    // Scenarios "A sleep is for an action" of "Commands an action may
    // use", and "Not a duration", "A value of another type" and "A
    // duration as a value" of "Sleep in an action".
    let mut rig = Rig::new();
    rig.ok("greet event im:avatar");
    assert_eq!(rig.ok("greet action sleep 3s"), "handler greet: action: sleep 3s");
    assert!(rig.ok("greet show").ends_with("action:\n  sleep 3s"));
    let reason = rig.err("greet action sleep soon");
    assert!(
        reason.contains("`soon` is not a duration") && reason.contains(autoreply::DURATION_FORM),
        "{reason}"
    );
    assert!(rig.err("greet action sleep").contains("`sleep` takes one duration"));
    assert!(rig.err("greet action sleep 3s 4s").contains("`sleep` takes one duration"));
    rig.ok("greet action sleep $ev.text");
    let reason = rig.err("greet enable");
    assert!(reason.contains("`string`") && reason.contains("`duration`"), "{reason}");
    // A parameter of the type `duration`, read at each firing.
    rig.set(&[
        "greet param delay type duration",
        "greet param delay set 10s",
        "greet action \"sleep $params.delay\nim $ev.sender hello\"",
        "greet enable",
    ]);
    let start = rig.now;
    rig.fire(&janes("hi"));
    assert_eq!(deadline(&rig), Some(start + Duration::from_secs(10)));
    at(&mut rig, start, 10_000);
    assert_eq!(rig.sent(), [pair("greet", "hello")]);
    rig.ok("greet param delay set 1m");
    let start = rig.now;
    rig.fire(&janes("again"));
    assert_eq!(deadline(&rig), Some(start + Duration::from_secs(60)));
    at(&mut rig, start, 59_999);
    assert_eq!(rig.sent(), []);
    at(&mut rig, start, 60_000);
    assert_eq!(rig.sent(), [pair("greet", "hello")]);
}

#[test]
fn try_in_front_of_a_sleep_changes_nothing() {
    let mut rig = sleeper(&["try sleep 3s", "im $ev.sender hello"]);
    assert!(rig.ok("greet show").ends_with("action:\n  try sleep 3s\n  im $ev.sender hello"));
    let start = rig.now;
    rig.fire(&janes("hi"));
    at(&mut rig, start, 2999);
    assert_eq!(rig.sent(), []);
    at(&mut rig, start, 3000);
    assert_eq!(rig.sent(), [pair("greet", "hello")]);
}

#[test]
fn a_sleep_whose_value_is_absent_gives_the_firing_up() {
    let mut rig = Rig::new();
    rig.set(&[
        "greet event im:avatar",
        "greet param delay type duration",
        "greet param delay set 10s",
        "greet action \"sleep $params.delay\nim $ev.sender hello\"",
        "greet enable",
    ]);
    // What no command can do: the value is gone by the time it is read.
    rig.handlers.list[0].params.forget("delay");
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), []);
    assert_eq!(
        rig.log(),
        [
            "handler greet: acting on im:avatar",
            "handler greet: gave up on im:avatar: `$params.delay` is absent"
        ]
    );
    assert_eq!(deadline(&rig), None);
}

#[test]
fn firings_wait_behind_a_sleep_and_other_handlers_do_not() {
    // Scenarios "Firings wait behind a sleep" and "Other handlers go on"
    // of "A sleeping firing".
    let mut rig = sleeper(&["sleep 10s", "im $ev.sender hello"]);
    rig.made("log", "im:avatar", &["action \"im jane.doe logged\""]);
    let start = rig.now;
    rig.fire(&janes("hi"));
    rig.fire(&johns("hi"));
    assert_eq!(rig.sent(), [pair("log", "logged"), pair("log", "logged")]);
    // The earliest sleep is the one under way.
    assert_eq!(deadline(&rig), Some(start + Duration::from_secs(10)));
    at(&mut rig, start, 10_000);
    assert_eq!(rig.done.iter().map(|done| done.1.clone()).collect::<Vec<_>>(), [jane().to_string()]);
    rig.sent();
    assert_eq!(deadline(&rig), Some(start + Duration::from_secs(20)));
    at(&mut rig, start, 19_999);
    assert_eq!(rig.sent(), []);
    at(&mut rig, start, 20_000);
    assert_eq!(rig.done.iter().map(|done| done.1.clone()).collect::<Vec<_>>(), [john().to_string()]);
}

#[test]
fn a_command_after_a_sleep_is_carried_out_or_refused_as_it_is_then() {
    // Scenario "Kicked in a sleep" of "A sleeping firing", with the
    // stand-in refusing the message as the bot refuses it between logins.
    let mut rig = sleeper(&["sleep 10s", "im $ev.sender hello", "im $ev.sender again"]);
    rig.ok("greet pause period 1m");
    rig.ok("greet disable");
    rig.ok("greet enable");
    let start = rig.now;
    rig.fire(&janes("hi"));
    rig.log();
    rig.refused.push("hello");
    at(&mut rig, start, 10_000);
    assert_eq!(
        rig.log(),
        [format!(
            "handler greet: im Jane Doe <{}> hello refused: the stand-in refuses it",
            jane()
        )]
    );
    // The action failed: nothing after it, and no pause.
    rig.refused.clear();
    assert_eq!(rig.sent(), [pair("greet", "hello")]);
    assert!(rig.ok("greet show").contains("running: 0\n"));
}

#[test]
fn a_disable_ends_a_sleep_at_once_and_an_enable_starts_afresh() {
    // Scenarios "Disabled in its sleep" and "Enabled again" of
    // "Disabling and deleting".
    let mut rig = sleeper(&["sleep 10m", "im $ev.sender hello"]);
    rig.ok("greet disable");
    rig.set(&["greet pause period 1h", "greet pause key $ev.sender", "greet enable"]);
    let start = rig.now;
    rig.fire(&janes("hi"));
    let rate = rig.handlers.list[0].rate;
    assert_eq!(rate.map(|(_, counted)| counted), Some(1));
    rig.ok("greet disable");
    assert_eq!(deadline(&rig), None);
    at(&mut rig, start, 600_000);
    assert_eq!(rig.sent(), []);
    // No pause started, and the rate counts as it did.
    assert!(rig.ok("greet show").contains("running: 0\n"));
    assert_eq!(rig.handlers.list[0].rate, rate);
    // Enabled again, it acts on the next message with a sleep of its own.
    rig.ok("greet enable");
    let start = rig.now;
    rig.fire(&janes("again"));
    assert_eq!(deadline(&rig), Some(start + Duration::from_secs(600)));
    at(&mut rig, start, 600_000);
    assert_eq!(rig.sent(), [pair("greet", "hello")]);
}

#[test]
fn a_delete_ends_a_sleep() {
    // Scenario "Deleted in its sleep" of "Disabling and deleting".
    let mut rig = sleeper(&["sleep 10s", "im $ev.sender hello"]);
    let start = rig.now;
    rig.fire(&janes("hi"));
    assert_eq!(rig.ok("greet delete"), "handler greet: deleted");
    assert_eq!(deadline(&rig), None);
    at(&mut rig, start, 10_000);
    assert_eq!(rig.sent(), []);
}

#[test]
fn a_handler_disabled_while_its_message_is_under_way_ends_after_it() {
    let mut rig = sleeper(&["im $ev.sender one", "sleep 10s", "im $ev.sender two"]);
    rig.handlers.fire(&janes("hi"), &rig.sight, rig.now);
    let first = rig.handlers.next(&rig.sight, rig.now).unwrap();
    rig.ok("greet disable");
    first.reply.send(Response::Ok(None)).unwrap();
    assert!(rig.handlers.next(&rig.sight, rig.now).is_none());
    // No sleep begins after it.
    assert_eq!(deadline(&rig), None);
    assert!(rig.ok("greet show").contains("running: 0\n"));
}

// -------------------------------------------------------------- spawn

#[test]
fn spawn_is_written_after_try_and_shown_as_written() {
    // Scenarios "Both marks" and "The marks the other way round" of
    // "Action", and "A sleep that is spawned" of "Sleep in an action".
    let mut rig = Rig::new();
    rig.ok("club event im:avatar");
    assert_eq!(
        rig.ok("club action try spawn tp 128 128 25 Club"),
        "handler club: action: try spawn tp 128 128 25 Club"
    );
    assert!(rig.ok("club show").ends_with("action:\n  try spawn tp 128 128 25 Club"));
    assert!(rig.handlers.list[0].action[0].attempt);
    assert!(rig.handlers.list[0].action[0].spawned);
    assert!(rig.err("club action spawn try tp 128 128 25 Club").contains("`try` comes first"));
    assert!(rig.err("club action spawn sleep 5s").contains("a `sleep` is not spawned"));
    assert!(rig.err("club action spawn").contains("`spawn` is followed by no command"));
    assert!(rig.err("club action spawn spawn tp 1 2").contains("not `spawn` again"));
    // What the command is not in its form is refused as without `spawn`.
    assert_eq!(rig.err("club action spawn tp 128"), rig.err("club action tp 128"));
}

#[test]
fn a_spawned_command_answered_at_once_counts_as_without_spawn() {
    // Scenario "A command that waits for nothing" of "Spawn in an
    // action": carried out, answered and logged as `say hello` is.
    let mut rig = Rig::new();
    rig.made("greet", "im:avatar", &["action \"spawn say hello\nim $ev.sender done\""]);
    rig.fire(&janes("hi"));
    assert_eq!(rig.said.len(), 1);
    assert_eq!(rig.sent(), [pair("greet", "done")]);
    assert_eq!(rig.log(), ["handler greet: acting on im:avatar"]);
    // Refused at once: the action ends, unless the command is marked
    // with `try`.
    rig.refused.push("hello");
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), []);
    assert_eq!(rig.log()[1], "handler greet: say hello refused: the stand-in refuses it");
    rig.ok("greet disable");
    rig.ok("greet action \"try spawn say hello\nim $ev.sender done\"");
    rig.ok("greet enable");
    rig.fire(&janes("hi"));
    assert_eq!(rig.sent(), [pair("greet", "done")]);
}

#[test]
fn a_spawned_attach_is_not_waited_for() {
    // Scenario "Not waited for" of "Spawn in an action".
    let mut rig = Rig::new();
    let action = "action \"spawn attach \\\"Bot gear/Radio\\\"\nim $ev.sender \\\"putting it on\\\"\"";
    rig.made("radio", "im:avatar", &[action]);
    rig.fire(&janes("radio"));
    assert_eq!(rig.waiting().len(), 1, "the attach goes on");
    assert_eq!(rig.sent(), [pair("radio", "putting it on")]);
    rig.reply(Ok("attached"));
    assert_eq!(rig.log(), ["handler radio: acting on im:avatar"]);
}

#[test]
fn a_spawned_attach_holds_its_events_back_until_it_ends() {
    // Scenario "A spawned attach" of "Events of a spawned command".
    let mut rig = Rig::new();
    rig.made("keep", "attachment:detached", &["action spawn attach $ev.item"]);
    rig.made("worn", "attachment:attached", &["action im \"Rig Owner\" attached"]);
    rig.fire(&detached(collar_item(), 2));
    // The action has ended; the attach goes on by itself.
    assert_eq!(rig.waiting().len(), 1);
    assert!(rig.handlers.list[0].firing.is_none());
    rig.fire(&attached(collar_item(), 2));
    assert_eq!(rig.sent(), []);
    rig.reply(Ok("attached"));
    assert_eq!(rig.sent(), []);
    // Answered: what comes after is handed on.
    rig.fire(&attached(collar_item(), 2));
    assert_eq!(rig.sent(), [pair("worn", "attached")]);
}

#[test]
fn a_spawned_command_outlives_a_disable_and_goes_with_a_delete() {
    let mut rig = Rig::new();
    rig.made("keep", "attachment:detached", &["action spawn attach $ev.item"]);
    rig.fire(&detached(collar_item(), 2));
    rig.log();
    // Disabled meanwhile: its refusal is still the handler's line.
    rig.ok("keep disable");
    rig.reply(Err("the grid did not answer"));
    assert_eq!(
        rig.log(),
        [format!("handler keep: attach {} refused: the grid did not answer", collar_item())]
    );
    // Deleted meanwhile: nothing of it is left.
    rig.ok("keep enable");
    rig.fire(&detached(collar_item(), 2));
    rig.log();
    rig.ok("keep delete");
    rig.reply(Err("the grid did not answer"));
    assert_eq!(rig.log(), [] as [String; 0]);
}
