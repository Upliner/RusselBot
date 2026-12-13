//! `tplm`, `requesttp`, `sendtp`, `touch`, `addfriend`, `group invite`,
//! `attach`, `wear` and `detach` in an action, driven through a bot with
//! the handlers of `russel_handlers::all` on a stand-in for the
//! simulator: the bot holds its seat in `Target`, as the handler that
//! holds the placement put it there, and a handler teleports with others,
//! touches, invites, and changes what the avatar wears. What the
//! simulator tells comes as session events, and the inventory's answers
//! as the inventory worker's.

use super::movement::{arrive, chair, lines, mode, refusals, seat, seated_with, teleported, to_jane};
use super::{acted, jane_id, janes, teleport_offer};
use russel_core::bot::testing::{asked, collar, hear, hear_at, inventory_answered, says, serve};
use russel_core::bot::Bot;
use russel_core::commands::testing::{Call, FakeGrid};
use russel_core::config::testing::{full, rlv_on, script, PERSIST_CFG};
use russel_core::config::Config;
use russel_core::events::Event;
use russel_core::handler::testing::{recording, Recording};
use russel_protocol::inventory::{self, Failed, Item, Outcome};
use russel_protocol::session::{InventoryOffer, SessionEvent};
use std::time::Instant;
use uuid::Uuid;

/// Jane Doe is trusted.
const TRUSTED: [&str; 2] = ["global trusted type set<Avatar>", "global trusted add \"Jane Doe\""];

fn landmark() -> Item {
    item(0x1a, "Club", inventory::ASSET_LANDMARK, 0)
}

/// The collar, which the inventory records for the neck.
fn collar_item() -> Item {
    item(0xc0, "Collar", inventory::ASSET_OBJECT, 39)
}

fn hat() -> Item {
    item(0x4a, "Hat", inventory::ASSET_OBJECT, 0)
}

/// The prim of the collar on the avatar: the object that keeps its RLV
/// restrictions.
fn collar_prim() -> Uuid {
    collar().id
}

fn item(byte: u8, name: &str, asset_type: i32, flags: u32) -> Item {
    Item {
        id: Uuid::from_bytes([byte; 16]),
        parent: Uuid::from_bytes([0x01; 16]),
        name: name.to_string(),
        description: String::new(),
        asset_type,
        inv_type: asset_type,
        flags,
        asset_id: Uuid::from_bytes([byte ^ 0xff; 16]),
        owner: Uuid::from_bytes([0xa1; 16]),
        owner_mask: Some(0x7FFF_FFFF),
        group_mask: 0,
        everyone_mask: 0x8000,
        next_owner_mask: 0x0008_2000,
    }
}

/// A bot seated in `Target` with these lines of a startup script, and a
/// recording handler written in Rust that is handed `wants`.
fn holding(config: Config, script_lines: &[String], wants: &[&'static str]) -> (Bot, Recording) {
    let config = Config {
        startup: script(&script_lines.join("\n")),
        persist: PERSIST_CFG,
        ..config
    };
    let mut handlers = crate::all(&config);
    let (handler, got) = recording("rust", wants);
    handlers.push(handler);
    let mut bot = russel_core::bot::testing::bot_with(config, handlers);
    bot.set_grid(FakeGrid::default());
    bot.startup_head(Instant::now()).unwrap();
    serve(&mut bot, Instant::now());
    arrive(&mut bot, "Target");
    asked(&mut bot);
    seat(&mut bot, "Target", chair());
    assert_eq!(mode(&mut bot), "holding");
    asked(&mut bot);
    bot.take_handler_lines();
    russel_core::commands::take_log();
    got.events();
    (bot, got)
}

fn seated(script_lines: &[String]) -> Bot {
    seated_with(full(), script_lines).0
}

/// The inventory worker answers the one job handed over since the last
/// call, and the main loop makes its next pass: the movements the
/// commands began are events for the handlers, and the handlers take
/// the answers their commands got.
fn inventory(bot: &mut Bot, result: Result<Outcome, Failed>) {
    let jobs = std::mem::take(&mut bot.grid_mut().jobs);
    let [(id, _, _)] = &jobs[..] else {
        panic!("expected one inventory job, got {jobs:?}")
    };
    inventory_answered(bot, *id, result);
    russel_core::bot::testing::moved(bot);
}

/// The lines the scripted handlers wrote since the last look.
fn written(bot: &mut Bot) -> Vec<String> {
    bot.take_handler_lines()
}

fn attached(bot: &mut Bot, item: Uuid, point: u8) {
    bot.grid_mut().attached.push((item, point));
    hear(bot, SessionEvent::Attached { item, point });
}

fn detached(bot: &mut Bot, item: Uuid, point: u8) {
    bot.grid_mut().attached.retain(|(worn, _)| *worn != item);
    hear(bot, SessionEvent::Detached { item, point });
}

/// The names of the events the recording handler was handed.
fn handed(got: &Recording) -> Vec<&'static str> {
    got.events().iter().map(Event::name).collect()
}

// ------------------------------------------- teleports with others

#[test]
fn bring_me_to_you() {
    // Scenario "Bring me to you" of "Teleports with others in an action",
    // "Manual after asking for a teleport" of "Whose commands an
    // action's are", and the `moved:tp` that names the handler.
    let script = [
        "handler fetch event im:avatar",
        "handler fetch filter add $ev.sender in $globals.trusted",
        "handler fetch filter add $ev.text == \"come here\"",
        "handler fetch action requesttp $ev.sender",
        "handler fetch enable",
    ];
    let (mut bot, got) = holding(full(), &lines(&TRUSTED, &script), &["moved:tp"]);
    hear(&mut bot, janes("come here"));
    assert_eq!(acted(&mut bot), ["fetch on im:avatar"]);
    assert_eq!(asked(&mut bot), [Call::RequestTp(jane_id(), String::new())]);
    assert_eq!(refusals(&mut bot), [] as [String; 0]);
    let events = got.events();
    let [Event::Moved(moved)] = &events[..] else { panic!("{events:?}") };
    assert_eq!(moved.handler.as_deref(), Some("fetch"));
    assert_eq!(mode(&mut bot), "manual");
    // Jane sends her offer, and the bot follows it.
    hear(&mut bot, teleport_offer(jane_id(), "Jane Doe", 3));
    assert_eq!(asked(&mut bot), [Call::AcceptTp(Uuid::from_bytes([3; 16]))]);
    // Another avatar asks in vain.
    hear(&mut bot, super::johns("come here"));
    assert_eq!(asked(&mut bot), []);
}

#[test]
fn by_a_landmark_and_then_a_word() {
    // Scenario "By a landmark, and then a word".
    let script = [
        "handler club event im:avatar",
        "handler club filter add $ev.text == \"go club\"",
        "handler club action \"\ntplm Landmarks/Club\nim $ev.sender \\\"I am there\\\"\n\"",
        "handler club enable",
        "handler log event region:entered",
        "handler log action im 1a1a1a1a-1a1a-1a1a-1a1a-1a1a1a1a1a1a $ev.region",
        "handler log enable",
    ];
    let (mut bot, got) = holding(full(), &lines(&script, &[]), &["moved:tp", "region:entered"]);
    hear(&mut bot, janes("go club"));
    assert_eq!(asked(&mut bot), []);
    inventory(&mut bot, Ok(Outcome::Found(landmark())));
    assert_eq!(asked(&mut bot), [Call::Landmark(landmark().asset_id)]);
    // The handler that holds the placement stops holding.
    assert_eq!(mode(&mut bot), "manual");
    let events = handed(&got);
    assert_eq!(events, ["moved:tp"]);
    // The message waits for the arrival, and `log` hears nothing of it.
    teleported(&mut bot, "Club");
    assert_eq!(to_jane(&asked(&mut bot)), ["I am there"]);
    assert_eq!(acted(&mut bot), ["club on im:avatar"]);
    assert_eq!(handed(&got), ["region:entered"]);
    assert_eq!(refusals(&mut bot), [] as [String; 0]);
}

#[test]
fn a_landmark_that_is_not_there() {
    // Scenario "A landmark that is not there".
    let script = [
        "handler club event im:avatar",
        "handler club action \"\ntplm Landmarks/Club\nim $ev.sender \\\"I am there\\\"\n\"",
        "handler club enable",
    ];
    let mut bot = seated(&lines(&script, &[]));
    hear(&mut bot, janes("go club"));
    let reason = "no item named \"Club\" was found in \"Landmarks\"";
    inventory(&mut bot, Err(Failed::Reason(reason.to_string())));
    assert_eq!(asked(&mut bot), []);
    let lines = refusals(&mut bot);
    let [line] = &lines[..] else { panic!("{lines:?}") };
    assert!(
        line.starts_with("handler club: tplm Landmarks/Club refused: ") && line.contains(reason),
        "{line}"
    );
    assert_eq!(mode(&mut bot), "holding");
}

#[test]
fn an_offer_changes_nothing() {
    // Scenario "An offer changes nothing" of "Whose commands an action's
    // are": `sendtp`, `touch` and `attach`.
    let script = [
        "handler lift event im:avatar",
        "handler lift filter add $ev.text == \"take me\"",
        "handler lift action sendtp $ev.sender \"This way\"",
        "handler lift enable",
        "handler press event im:avatar",
        "handler press filter add $ev.text == press",
        &format!("handler press action touch {}", chair()),
        "handler press enable",
        "handler dress event im:avatar",
        "handler dress filter add $ev.text == dress",
        "handler dress action attach Objects/Hat",
        "handler dress enable",
    ];
    let mut bot = seated(&lines(&script, &[]));
    hear(&mut bot, janes("take me"));
    assert_eq!(asked(&mut bot), [Call::OfferTp(jane_id(), "This way".to_string())]);
    assert_eq!(mode(&mut bot), "holding");
    hear(&mut bot, janes("press"));
    // The chair is no item of the inventory.
    inventory(&mut bot, Ok(Outcome::Items(vec![])));
    assert_eq!(asked(&mut bot), [Call::Touch(chair())]);
    assert_eq!(mode(&mut bot), "holding");
    hear(&mut bot, janes("dress"));
    inventory(&mut bot, Ok(Outcome::Found(hat())));
    assert_eq!(asked(&mut bot), [Call::Attach(hat(), 0)]);
    attached(&mut bot, hat().id, 2);
    assert_eq!(mode(&mut bot), "holding");
    assert_eq!(
        written(&mut bot),
        [
            "handler lift: acting on im:avatar",
            "handler press: acting on im:avatar",
            "handler dress: acting on im:avatar"
        ]
    );
}

// ---------------------------------------------------- touch and offers

#[test]
fn an_object_the_bot_has_not_learned_of() {
    // Scenario "An object the bot has not learned of" of "Touch in an
    // action".
    let ghost = Uuid::from_bytes([0x6b; 16]);
    let script = [
        "handler press event im:avatar",
        &format!("handler press action \"\ntouch {ghost}\nim $ev.sender pressed\n\""),
        "handler press enable",
    ];
    let mut bot = seated(&lines(&script, &[]));
    bot.grid_mut().touch = Err(format!("object {ghost} is not known to the bot"));
    hear(&mut bot, janes("press"));
    // Asked whether it is an item of the inventory first: it is not.
    inventory(&mut bot, Ok(Outcome::Items(vec![])));
    assert_eq!(asked(&mut bot), [Call::Touch(ghost)]);
    assert_eq!(
        refusals(&mut bot),
        [format!(
            "handler press: touch {ghost} refused: object {ghost} is not known to the bot"
        )]
    );
}

#[test]
fn a_group_the_avatar_may_not_invite_into() {
    // Scenario "A group the avatar may not invite into" of "Offers in an
    // action": a member of `Builders` without the power to invite.
    let script = [
        "handler join event im:avatar",
        "handler join filter add $ev.text == \"invite me\"",
        "handler join action \"\ngroup invite Builders $ev.sender\nim $ev.sender invited\n\"",
        "handler join enable",
    ];
    let mut bot = seated(&lines(&script, &[]));
    super::in_builders(&mut bot);
    asked(&mut bot);
    hear(&mut bot, janes("invite me"));
    assert_eq!(asked(&mut bot), []);
    assert_eq!(
        written(&mut bot),
        [
            "handler join: acting on im:avatar".to_string(),
            format!(
                "handler join: group invite Builders Jane Doe <{}> refused: the avatar may not invite into \"Builders\" <{}>",
                jane_id(),
                russel_core::groups::testing::builders()
            ),
        ]
    );
    // With the power to invite, Jane is invited.
    let builders = russel_core::groups::testing::builders();
    let groups = vec![russel_core::groups::testing::member(
        builders,
        "Builders",
        russel_protocol::udp::messages::POWER_INVITE,
        true,
    )];
    hear(&mut bot, SessionEvent::Groups(groups));
    asked(&mut bot);
    hear(&mut bot, janes("invite me"));
    let calls = asked(&mut bot);
    assert_eq!(calls[0], Call::Invite(builders, jane_id()), "{calls:?}");
    assert_eq!(to_jane(&calls), ["invited"]);
}

// --------------------------------------------------------- the outfit

/// `keep` puts back whatever comes off the neck.
const KEEP: [&str; 4] = [
    "handler keep event attachment:detached",
    "handler keep filter add $ev.point == 39",
    "handler keep action attach $ev.item",
    "handler keep enable",
];

#[test]
fn back_on() {
    // Scenario "Back on" of "The inventory in an action", with the item
    // shown again by the stand-in grid; and "Its own attachment" and
    // "The operator's attachment" of "Events of an action's attachments".
    let worn = [
        "handler worn event attachment:attached",
        "handler worn action im 1a1a1a1a-1a1a-1a1a-1a1a-1a1a1a1a1a1a attached",
        "handler worn enable",
    ];
    let wants = ["attachment:attached", "attachment:detached"];
    let (mut bot, got) = holding(full(), &lines(&KEEP, &worn), &wants);
    attached(&mut bot, collar_item().id, 39);
    assert_eq!(to_jane(&asked(&mut bot)), ["attached"]);
    acted(&mut bot);
    // The collar comes off, and `keep` attaches it again.
    detached(&mut bot, collar_item().id, 39);
    assert_eq!(acted(&mut bot), ["keep on attachment:detached"]);
    inventory(&mut bot, Ok(Outcome::Found(collar_item())));
    assert_eq!(asked(&mut bot), [Call::Attach(collar_item(), 0)]);
    attached(&mut bot, collar_item().id, 39);
    // `worn` was handed nothing of it; the handler written in Rust all.
    assert_eq!(asked(&mut bot), []);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    assert_eq!(refusals(&mut bot), [] as [String; 0]);
    assert_eq!(handed(&got), ["attachment:attached", "attachment:detached", "attachment:attached"]);
    // The operator's attachment is handed on.
    detached(&mut bot, hat().id, 2);
    let _answer = russel_core::bot::testing::send(&mut bot, "attach\tObjects/Hat");
    inventory(&mut bot, Ok(Outcome::Found(hat())));
    asked(&mut bot);
    attached(&mut bot, hat().id, 2);
    assert_eq!(to_jane(&asked(&mut bot)), ["attached"]);
    assert_eq!(acted(&mut bot), ["worn on attachment:attached"]);
}

#[test]
fn two_handlers_that_undo_each_other() {
    // Scenario "Two handlers that undo each other".
    let strip = ["handler strip event attachment:attached", "handler strip action detach $ev.item"];
    let wants = ["attachment:attached", "attachment:detached"];
    let (mut bot, got) = holding(full(), &lines(&KEEP, &strip), &wants);
    // The avatar wears the collar, and then `strip` is enabled.
    attached(&mut bot, collar_item().id, 39);
    russel_core::bot::testing::ok(&mut bot, "handler\tstrip\tenable");
    got.events();
    // The operator takes the collar off.
    let _answer = russel_core::bot::testing::send(&mut bot, &format!("detach\t{}", collar_item().id));
    inventory(&mut bot, Ok(Outcome::Found(collar_item())));
    assert_eq!(asked(&mut bot), [Call::Detach(collar_item().id)]);
    detached(&mut bot, collar_item().id, 39);
    // `keep` attaches it once, and `strip` is not handed that attachment.
    inventory(&mut bot, Ok(Outcome::Found(collar_item())));
    assert_eq!(asked(&mut bot), [Call::Attach(collar_item(), 0)]);
    attached(&mut bot, collar_item().id, 39);
    assert_eq!(asked(&mut bot), []);
    assert!(bot.grid_mut().jobs.is_empty());
    assert_eq!(acted(&mut bot), ["keep on attachment:detached"]);
    // The handler written in Rust is handed every `attachment` event.
    assert_eq!(handed(&got), ["attachment:detached", "attachment:attached"]);
}

#[test]
fn what_was_just_given() {
    // Scenario "What was just given".
    let script = [
        "handler gift event request:inventory",
        "handler gift filter add $ev.sender in $globals.trusted",
        "handler gift action \"\naccept $ev\ntry wear $ev.item\n\"",
        "handler gift enable",
    ];
    let mut bot = seated(&lines(&TRUSTED, &script));
    let offer = |item: Option<Uuid>, byte: u8| InventoryOffer {
        from: jane_id(),
        name: "Jane Doe".to_string(),
        from_group: false,
        from_object: false,
        transaction: Uuid::from_bytes([byte; 16]),
        asset_type: inventory::ASSET_OBJECT,
        text: "Hat".to_string(),
        item,
    };
    hear(&mut bot, SessionEvent::InventoryOffer(offer(Some(hat().id), 8)));
    assert_eq!(acted(&mut bot), ["gift on request:inventory"]);
    // The folder the offer goes to, and then the item to wear.
    inventory(&mut bot, Ok(Outcome::Folder(Uuid::from_bytes([0xcc; 16]))));
    let calls = asked(&mut bot);
    assert!(
        matches!(calls[..], [Call::AcceptInventory(to, false, _, _)] if to == jane_id()),
        "{calls:?}"
    );
    inventory(&mut bot, Ok(Outcome::Found(hat())));
    let calls = asked(&mut bot);
    assert!(matches!(&calls[..], [Call::Attach(item, _)] if item.id == hat().id), "{calls:?}");
    attached(&mut bot, hat().id, 2);
    assert_eq!(refusals(&mut bot), [] as [String; 0]);
    // An offer that does not say which item it is: accepted, and the
    // `wear` gives the firing up.
    hear(&mut bot, SessionEvent::InventoryOffer(offer(None, 9)));
    inventory(&mut bot, Ok(Outcome::Folder(Uuid::from_bytes([0xcc; 16]))));
    asked(&mut bot);
    assert!(bot.grid_mut().jobs.is_empty());
    let lines = bot.take_handler_lines();
    assert!(
        lines.contains(&"handler gift: gave up on request:inventory: `$ev.item` does not say which item it is: it has no UUID".to_string()),
        "{lines:?}"
    );
}

#[test]
fn held_back_by_rlv() {
    // Scenario "Held back by RLV" of "The inventory in an action".
    let script = [
        "handler strip event im:avatar",
        &format!("handler strip action detach {}", collar_item().id),
        "handler strip enable",
    ];
    let mut bot = seated_with(rlv_on(), &lines(&script, &[])).0;
    bot.grid_mut().attached = vec![(collar_item().id, 39)];
    bot.grid_mut().worn = vec![(collar_prim(), collar_item().id)];
    says(&mut bot, &collar(), "@detach=n");
    hear(&mut bot, janes("off"));
    inventory(&mut bot, Ok(Outcome::Found(collar_item())));
    assert_eq!(asked(&mut bot), []);
    assert_eq!(
        refusals(&mut bot),
        [format!(
            "handler strip: detach {} refused: detach, held by Collar <{}>",
            collar_item().id,
            collar_prim()
        )]
    );
}

#[test]
fn not_found() {
    // Scenario "Not found" of "The inventory in an action".
    let script = [
        "handler dress event im:avatar",
        "handler dress action \"\nwear Clothing/Hat\nim $ev.sender dressed\n\"",
        "handler dress enable",
    ];
    let mut bot = seated(&lines(&script, &[]));
    hear(&mut bot, janes("dress"));
    let reason = "no item named \"Hat\" was found in \"Clothing\"";
    inventory(&mut bot, Err(Failed::Reason(reason.to_string())));
    assert_eq!(asked(&mut bot), []);
    let lines = refusals(&mut bot);
    let [line] = &lines[..] else { panic!("{lines:?}") };
    assert!(
        line.starts_with("handler dress: wear Clothing/Hat refused: ") && line.contains(reason),
        "{line}"
    );
}

// ------------------------------------------------- the README's examples

fn readme(first: &str) -> Vec<String> {
    let lines = super::requests::readme_block(first);
    lines.into_iter().map(str::to_string).collect()
}

#[test]
fn the_readmes_keep_puts_the_collar_back_on() {
    let lines = readme("startup = '''\nhandler keep event attachment:detached\n");
    assert_eq!(lines.len(), 4, "{lines:?}");
    let mut bot = seated(&lines);
    attached(&mut bot, collar_item().id, 39);
    attached(&mut bot, hat().id, 2);
    // What comes off elsewhere stays off.
    detached(&mut bot, hat().id, 2);
    assert!(bot.grid_mut().jobs.is_empty());
    detached(&mut bot, collar_item().id, 39);
    inventory(&mut bot, Ok(Outcome::Found(collar_item())));
    assert_eq!(asked(&mut bot), [Call::Attach(collar_item(), 0)]);
    attached(&mut bot, collar_item().id, 39);
    assert_eq!(written(&mut bot), ["handler keep: acting on attachment:detached"]);
}

#[test]
fn the_readmes_join_and_lift_answer_the_trusted() {
    let lines = readme("startup = '''\n# Those who may ask for an invitation and a teleport.\n");
    assert_eq!(lines.len(), 12, "{lines:?}");
    let mut bot = seated(&lines);
    let builders = russel_core::groups::testing::builders();
    let groups = vec![russel_core::groups::testing::member(
        builders,
        "Builders",
        russel_protocol::udp::messages::POWER_INVITE,
        true,
    )];
    hear(&mut bot, SessionEvent::Groups(groups));
    asked(&mut bot);
    hear(&mut bot, janes("invite me"));
    assert_eq!(asked(&mut bot), [Call::Invite(builders, jane_id())]);
    hear(&mut bot, janes("take me"));
    assert_eq!(asked(&mut bot), [Call::OfferTp(jane_id(), "This way".to_string())]);
    assert_eq!(acted(&mut bot), ["join on im:avatar", "lift on im:avatar"]);
    // Anyone else asks in vain.
    hear(&mut bot, super::johns("invite me"));
    hear(&mut bot, super::johns("take me"));
    assert_eq!(asked(&mut bot), []);
}

// ------------------------------------------------------------- sleep

/// `greet` answers an avatar's message with `hello`, after `sleep`.
fn greeting_late(sleep: &str, more: &[&str]) -> Vec<String> {
    let action = format!("handler greet action \"sleep {sleep}\nim $ev.sender hello\"");
    let mut lines = vec!["handler greet event im:avatar".to_string()];
    lines.extend(more.iter().map(|line| line.to_string()));
    lines.extend([action, "handler greet enable".to_string()]);
    lines
}

fn johns(text: &str) -> SessionEvent {
    super::im_from(Uuid::from_bytes([0x2b; 16]), "John Roe", text)
}

/// The handlers are served `millis` after `start`.
fn served_at(bot: &mut Bot, start: Instant, millis: u64) {
    serve(bot, start + std::time::Duration::from_millis(millis));
}

#[test]
fn an_answer_a_moment_after_the_message() {
    // Scenario "A moment before the answer" of "Sleep in an action",
    // with the handler of the README: a pause with the sender as its key.
    let lines = readme("handler greet event im:avatar\nhandler greet pause period 1m\n");
    assert_eq!(lines.len(), 8, "{lines:?}");
    let (mut bot, _got) = holding(full(), &lines, &[]);
    let start = Instant::now();
    hear_at(&mut bot, janes("hi"), start);
    served_at(&mut bot, start, 0);
    assert_eq!(super::answers(&mut bot), []);
    served_at(&mut bot, start, 2999);
    assert_eq!(super::answers(&mut bot), []);
    served_at(&mut bot, start, 3000);
    assert_eq!(super::answers(&mut bot), [(jane_id(), "hello".to_string())]);
    assert_eq!(written(&mut bot), ["handler greet: acting on im:avatar"]);
    // Her next message falls in her pause.
    hear_at(&mut bot, janes("again"), start + std::time::Duration::from_secs(4));
    served_at(&mut bot, start, 8000);
    assert_eq!(super::answers(&mut bot), []);
}

#[test]
fn firings_wait_their_turn_behind_a_sleep() {
    // Scenario "Firings wait behind a sleep" of "A sleeping firing".
    let (mut bot, _got) = holding(full(), &greeting_late("10s", &[]), &[]);
    let start = Instant::now();
    hear_at(&mut bot, janes("hi"), start);
    hear_at(&mut bot, johns("hi"), start);
    served_at(&mut bot, start, 9999);
    assert_eq!(super::answers(&mut bot), []);
    served_at(&mut bot, start, 10_000);
    assert_eq!(super::answers(&mut bot), [(jane_id(), "hello".to_string())]);
    served_at(&mut bot, start, 19_999);
    assert_eq!(super::answers(&mut bot), []);
    served_at(&mut bot, start, 20_000);
    assert_eq!(super::answers(&mut bot), [(Uuid::from_bytes([0x2b; 16]), "hello".to_string())]);
}

#[test]
fn a_firing_kicked_in_its_sleep_is_refused_after_it() {
    // Scenario "Kicked in a sleep" of "A sleeping firing".
    let more = ["handler greet pause period 1m"];
    let (mut bot, _got) = holding(full(), &greeting_late("10s", &more), &[]);
    let start = Instant::now();
    hear_at(&mut bot, janes("hi"), start);
    served_at(&mut bot, start, 0);
    written(&mut bot);
    hear_at(
        &mut bot,
        SessionEvent::Lost("kicked".to_string()),
        start + std::time::Duration::from_secs(5),
    );
    bot.grid_mut().offline = true;
    served_at(&mut bot, start, 10_000);
    assert_eq!(super::answers(&mut bot), []);
    let lines = written(&mut bot);
    let refused = format!(
        "handler greet: im Jane Doe <{}> hello refused: {}",
        jane_id(),
        russel_protocol::session::NOT_CONNECTED
    );
    assert!(lines.contains(&refused), "{lines:?}");
    // The action failed: no pause starts.
    assert!(russel_core::bot::testing::ok(&mut bot, "handler\tgreet\tshow").contains("running: 0\n"));
}

#[test]
fn a_sleep_keeps_the_mode() {
    // Scenario "Mode kept" of "A sleep needs no grid".
    let (mut bot, _got) = holding(full(), &greeting_late("5s", &[]), &[]);
    let start = Instant::now();
    hear_at(&mut bot, janes("hi"), start);
    served_at(&mut bot, start, 0);
    assert_eq!(mode(&mut bot), "holding");
    served_at(&mut bot, start, 5000);
    assert_eq!(super::answers(&mut bot), [(jane_id(), "hello".to_string())]);
    assert_eq!(mode(&mut bot), "holding");
}

// ------------------------------------------------------------- spawn

/// `club` teleports with `spawn`, and tells Jane it is leaving where
/// `leaving` says so.
fn spawned_club(region: &str, leaving: bool) -> Vec<String> {
    let action = match leaving {
        true => format!("handler club action \"spawn tp 128 128 25 {region}\nim $ev.sender leaving\""),
        false => format!("handler club action spawn tp 128 128 25 {region}"),
    };
    [
        "handler club event im:avatar",
        &action,
        "handler club pause period 1m",
        "handler club enable",
    ]
    .map(str::to_string)
    .to_vec()
}

#[test]
fn the_readmes_radio_answers_before_the_radio_shows() {
    // Scenario "Not waited for" of "Spawn in an action".
    let lines = readme("handler radio event im:avatar\n");
    assert_eq!(lines.len(), 7, "{lines:?}");
    let (mut bot, _got) = seated_with(full(), &lines);
    let radio = item(0xd1, "Radio", inventory::ASSET_OBJECT, 0);
    hear(&mut bot, janes("radio"));
    // The answer went out while the Radio is still looked up.
    assert_eq!(to_jane(&asked(&mut bot)), ["putting it on"]);
    inventory(&mut bot, Ok(Outcome::Found(radio.clone())));
    assert_eq!(asked(&mut bot), [Call::Attach(radio.clone(), 0)]);
    attached(&mut bot, radio.id, 5);
    assert_eq!(written(&mut bot), ["handler radio: acting on im:avatar"]);
}

#[test]
fn a_spawned_teleport_of_an_action_refused_at_once() {
    // Scenario "Refused at once" of "Spawn in an action".
    let (mut bot, _got) = seated_with(rlv_on(), &spawned_club("Club", true));
    says(&mut bot, &collar(), "@tploc=n");
    hear(&mut bot, janes("go club"));
    assert_eq!(to_jane(&asked(&mut bot)), [] as [String; 0]);
    let lines = refusals(&mut bot);
    let [line] = &lines[..] else { panic!("{lines:?}") };
    assert!(
        line.starts_with("handler club: tp 128 128 25 Club refused: ") && line.contains("tploc"),
        "{line}"
    );
    // The action failed: no pause.
    assert!(russel_core::bot::testing::ok(&mut bot, "handler\tclub\tshow").contains("running: 0\n"));
}

#[test]
fn a_spawned_teleport_of_an_action_that_fails_later() {
    // Scenario "A teleport that fails later" of "A spawned command that
    // ends later".
    let (mut bot, _got) = seated_with(full(), &spawned_club("Nowhere", false));
    hear(&mut bot, janes("go club"));
    assert!(asked(&mut bot).contains(&teleported_to("Nowhere")));
    let reason = "the region \"Nowhere\" was not found";
    hear(&mut bot, SessionEvent::TeleportFailed(reason.to_string()));
    assert_eq!(
        refusals(&mut bot),
        [format!("handler club: tp 128 128 25 Nowhere refused: {reason}")]
    );
    // The action succeeded, and its pause runs.
    assert!(russel_core::bot::testing::ok(&mut bot, "handler\tclub\tshow").contains("running: 1\n"));
}

#[test]
fn the_arrival_of_a_spawned_teleport_is_no_scripted_handlers() {
    // Scenario "The arrival of a spawned teleport" of "Events of a spawned
    // command", with a handler written in Rust that is handed it all.
    let log = [
        "handler log event region:entered",
        "handler log action im 1a1a1a1a-1a1a-1a1a-1a1a-1a1a1a1a1a1a $ev.region",
        "handler log enable",
    ];
    let mut script = spawned_club("Club", false);
    script.extend(log.map(str::to_string));
    let (mut bot, got) = seated_with(full(), &script);
    hear(&mut bot, janes("go club"));
    assert!(asked(&mut bot).contains(&teleported_to("Club")));
    assert_eq!(acted(&mut bot), ["club on im:avatar"]);
    teleported(&mut bot, "Club");
    assert_eq!(to_jane(&asked(&mut bot)), [] as [String; 0]);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    assert_eq!(handed(&got), ["region:left", "region:entered", "sit:stood"]);
    // The operator's teleport after it is handed on.
    russel_core::bot::testing::send(&mut bot, "tp\t128\t128\t25\tTarget");
    asked(&mut bot);
    teleported(&mut bot, "Target");
    assert_eq!(to_jane(&asked(&mut bot)), ["Target"]);
}

fn teleported_to(region: &str) -> Call {
    Call::Teleport(region.to_string(), [128.0, 128.0, 25.0])
}
