//! The filter tests that compare numbers and test text, and `$me`,
//! driven through a bot with all three handlers of
//! `russel_handlers::all`: an invitation declined for its fee, a script
//! in the bot's own object granted, a message answered for its text and
//! its sender, and a startup script that sets such handlers up before
//! the first login. The README's examples are the scripts.

use super::requests::{line, readme_block};
use super::{answers, im_from, jane_id, janes, johns, scripted};
use crate::bot_tests::autoaccept::{ball, fishers, other_ball, script_of, usual, Rig};
use russel_core::bot::testing::{hear, ok, refused, script_is_over};
use russel_core::commands::testing::{Call, FakeGrid};
use russel_core::config::testing::{full, script};
use russel_core::config::Config;
use russel_protocol::session::SessionEvent;
use uuid::Uuid;

/// The name the bot of these tests logs in with.
const BOT: &str = "Sit Bot";

/// A bot on a stand-in for the simulator whose startup script is these
/// lines, the head of the script carried out.
fn started(lines: &[&str]) -> Rig {
    let mut rig = Rig::rslbot(Config {
        startup: script(&lines.join("\n")),
        ..full()
    });
    rig.bot.startup_head(rig.now).unwrap();
    assert!(script_is_over(&rig.bot));
    rig.told();
    rig
}

/// Whether the bot answered an invitation since the last look, and how.
fn answered(rig: &mut Rig) -> Vec<bool> {
    let answer = |call: Call| match call {
        Call::Answer(_, _, accept) => Some(accept),
        _ => None,
    };
    rig.calls().into_iter().filter_map(answer).collect()
}

/// The lines the handler `name` wrote to the operator log since the last
/// look.
fn written(rig: &mut Rig, name: &str) -> Vec<String> {
    let told = rig.told();
    let of_it = |line: &String| line.starts_with(&format!("handler {name}: "));
    told.into_iter().filter(of_it).collect()
}

#[test]
fn an_invitation_that_costs_more_than_the_limit_is_declined() {
    // Scenario "A costly invitation" of "Comparisons of numbers".
    let mut rig = started(&[
        "handler club event request:group",
        "handler club filter add $ev.fee > 100",
        "handler club action decline $ev",
        "handler club enable",
    ]);
    rig.list(usual());
    rig.told();
    // An invitation of L$250 is declined.
    rig.invited_into_fishers(1, 250, true);
    assert_eq!(answered(&mut rig), [false]);
    assert_eq!(rig.waiting(), [] as [String; 0]);
    let lines = written(&mut rig, "club");
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0], "handler club: acting on request:group");
    assert!(lines[1].contains("Fishers") && lines[1].ends_with(": declined"), "{lines:?}");
    // One of L$100 is left waiting, and the handler writes nothing.
    rig.invited_into_fishers(2, 100, true);
    assert_eq!(answered(&mut rig), [] as [bool; 0]);
    let waiting = rig.waiting();
    assert!(waiting.len() == 1 && waiting[0].contains("Fishers"), "{waiting:?}");
    assert_eq!(written(&mut rig, "club"), [] as [String; 0]);
    // Nothing was paid either way.
    assert!(!rig.grid().calls.iter().any(|call| matches!(call, Call::Pay(..))));
}

#[test]
fn the_readmes_handler_for_costly_invitations_declines_them() {
    // The same with the limit as a parameter of the type `amount`, as
    // the README has it: scenario "A value on the right".
    let lines = readme_block("startup = '''\nhandler club event request:group\n");
    assert_eq!(lines.len(), 6, "{lines:?}");
    let mut rig = started(&lines);
    assert!(ok(&mut rig.bot, &line("handler club show")).contains("\n  limit (amount) = 100\n"));
    rig.list(usual());
    rig.told();
    rig.invited_into_fishers(1, 101, true);
    assert_eq!(answered(&mut rig), [false]);
    rig.invited_into_fishers(2, 100, true);
    assert_eq!(answered(&mut rig), [] as [bool; 0]);
    assert_eq!(rig.waiting().len(), 1);
    // The limit is the parameter's as the invitation arrives.
    ok(&mut rig.bot, &line("handler club param limit set 50"));
    ok(&mut rig.bot, &line(&format!("decline group {}", fishers())));
    rig.told();
    // The bot knows the group and the inviter by now: the handler acts
    // as the invitation comes.
    rig.invited_into_fishers(3, 100, true);
    assert_eq!(rig.waiting(), [] as [String; 0]);
    let lines = written(&mut rig, "club");
    assert!(lines.len() == 2 && lines[1].ends_with(": declined"), "{lines:?}");
    let reason = refused(&mut rig.bot, &line("handler club param limit set -5"));
    assert!(reason.contains("`amount`"), "{reason}");
}

/// A script in `object`, which says the bot's own avatar owns it, asks,
/// and the simulator confirms the owner.
fn own_object_asks(rig: &mut Rig, object: Uuid, permissions: i32) {
    let own = rig.grid().own;
    rig.hear(SessionEvent::PermissionRequest {
        object,
        item: script_of(object),
        object_name: "Bot Gear".to_string(),
        owner_name: BOT.to_string(),
        permissions,
        experience: None,
    });
    rig.owned(object, own, Uuid::nil());
    rig.grid().calls.retain(|call| !matches!(call, Call::OwnerOf(_)));
}

#[test]
fn a_script_in_the_bots_own_object_is_granted_and_another_waits() {
    // Scenario "Who answers for the sender" of "The bot's own avatar".
    let mut rig = started(&[
        "handler mine event request:script",
        "handler mine filter add $ev.sender.person == $me",
        "handler mine action accept $ev",
        "handler mine enable",
    ]);
    // Permission to trigger animations.
    own_object_asks(&mut rig, ball(), 0x10);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), 0x10)]);
    assert_eq!(rig.waiting(), [] as [String; 0]);
    let lines = written(&mut rig, "mine");
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[1].ends_with(": accepted"), "{lines:?}");
    // The request of a script in Jane Doe's object is left waiting.
    rig.janes_asks(other_ball(), 0x10);
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.waiting().len(), 1);
    assert_eq!(written(&mut rig, "mine"), [] as [String; 0]);
}

#[test]
fn the_owner_of_an_object_is_compared_with_the_bots_avatar() {
    // Scenario "The owner of an object" of "Filter tests", through the
    // bot: the owner the simulator confirmed.
    let mut rig = started(&[
        "handler mine event request:script",
        "handler mine filter add $ev.sender.owner == $me",
        "handler mine action accept $ev",
        "handler mine enable",
    ]);
    own_object_asks(&mut rig, ball(), 0x10);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), 0x10)]);
    rig.janes_asks(other_ball(), 0x10);
    assert_eq!(rig.calls(), []);
    // An object a group owns: a group is no avatar, were its UUID the
    // bot's own.
    let own = rig.grid().own;
    for (place, group) in [crate::bot_tests::autoaccept::group(), own].into_iter().enumerate() {
        let deeded = Uuid::from_bytes([0xBC + place as u8; 16]);
        rig.asks(deeded, 0x10);
        rig.owned(deeded, group, group);
        rig.grid().calls.retain(|call| !matches!(call, Call::OwnerOf(_)));
        assert_eq!(rig.calls(), []);
    }
    assert_eq!(rig.waiting().len(), 3);
}

#[test]
fn help_is_answered_for_its_text_and_its_sender() {
    // Scenario "At the start" of "Tests on text", with the test on the
    // sender the README puts beside it.
    let lines = readme_block("startup = '''\nhandler help event im:avatar\n# Those who may ask.\n");
    assert_eq!(lines.len(), 7, "{lines:?}");
    assert!(lines.contains(&"handler help filter add $ev.text starts \"!help\""), "{lines:?}");
    assert!(
        lines.contains(&"handler help filter add $ev.sender in $params.trusted"),
        "{lines:?}"
    );
    let mut rig = started(&lines);
    // Jane Doe's `!help me` is answered.
    hear(&mut rig.bot, janes("!help me"));
    assert_eq!(answers(&mut rig.bot), [(jane_id(), "Commands: !help".to_string())]);
    // Her `hi` is not, and neither is John Roe's `!help`.
    hear(&mut rig.bot, janes("hi"));
    hear(&mut rig.bot, janes("please !help"));
    hear(&mut rig.bot, johns("!help"));
    assert_eq!(answers(&mut rig.bot), []);
    assert_eq!(written(&mut rig, "help"), ["handler help: acting on im:avatar"]);
    // Without the test on the sender anyone's `!help` fires the handler.
    for text in ["handler help disable", "handler help filter remove 2", "handler help enable"] {
        ok(&mut rig.bot, &line(text));
    }
    hear(&mut rig.bot, johns("!help"));
    assert_eq!(answers(&mut rig.bot).len(), 1);
}

#[test]
fn a_startup_script_sets_the_handlers_up_before_the_first_login() {
    // The README's handlers with `$me`, with a comparison and with a
    // test on text, in one startup script.
    let mut lines = readme_block("startup = '''\nhandler mine event request:script\n");
    assert_eq!(lines.len(), 10, "{lines:?}");
    assert!(lines.contains(&"handler who filter add $ev.sender != $me"), "{lines:?}");
    lines.extend(readme_block("startup = '''\nhandler club event request:group\n"));
    lines.extend(readme_block("startup = '''\nhandler help event im:avatar\n# Those who may ask.\n"));
    lines.extend([
        "handler late event im",
        "handler late param wait type duration",
        "handler late param wait set 5m",
        "handler late filter add $ev.sent_at < $ev.time",
        "handler late filter add $params.wait >= 2m",
        "handler late filter add $ev.text not contains $me.name",
        "handler late filter add $ev.sender.uuid != $me.uuid",
        "handler late pause key $me",
        "handler late action im $me A stored message arrived.",
        "handler late enable",
    ]);
    // Every command of it succeeds before the login.
    let mut bot = scripted(full(), &lines.join("\n"));
    assert!(script_is_over(&bot));
    assert_eq!(
        ok(&mut bot, "handler\tlist"),
        "mine\trequest:script\tenabled\nwho\tim:avatar\tenabled\nclub\trequest:group\tenabled\n\
         help\tim:avatar\tenabled\nlate\tim\tenabled"
    );
    let shown = ok(&mut bot, &line("handler who show"));
    assert!(shown.contains("\nfilter:\n  1. $ev.sender != $me\n"), "{shown}");
    assert!(shown.ends_with("action:\n  im $ev.sender $me.name is a bot."), "{shown}");
    // The login: the handler with `$ev.sender != $me` acts on the first
    // message after it, and says the name the bot logs in with.
    bot.set_grid(FakeGrid::default());
    hear(&mut bot, janes("hi"));
    assert_eq!(answers(&mut bot), [(jane_id(), format!("{BOT} is a bot."))]);
    let lines = bot.take_handler_lines();
    assert_eq!(lines, ["handler who: acting on im:avatar"]);
    // A message of the bot's own avatar is none it answers.
    let own = bot.grid_mut().own;
    hear(&mut bot, im_from(own, BOT, "note to self"));
    assert_eq!(answers(&mut bot), []);
    assert_eq!(bot.take_handler_lines(), [] as [String; 0]);
}

#[test]
fn the_readmes_tests_are_ones_enable_takes() {
    let numbers = readme_block("handler club filter add $ev.fee > 100\n");
    assert_eq!(numbers.len(), 5, "{numbers:?}");
    let texts = readme_block("handler help filter add $ev.text starts \"!help\"\n");
    assert_eq!(texts.len(), 5, "{texts:?}");
    let mut rig = Rig::rslbot(full());
    let set = |rig: &mut Rig, lines: &[&str]| {
        for text in lines {
            ok(&mut rig.bot, &line(text));
        }
    };
    set(
        &mut rig,
        &[
            "handler club event request:group",
            "handler club param limit type amount",
            "handler club param limit set 100",
            "handler late event im",
            "handler late param wait type duration",
            "handler late param wait set 5m",
            "handler help event im:avatar",
            "handler high event im:avatar",
        ],
    );
    set(&mut rig, &numbers);
    set(&mut rig, &texts);
    for (name, action) in [
        ("club", "decline $ev"),
        ("late", "im jane.doe late"),
        ("help", "im $ev.sender hello"),
        ("high", "im $ev.sender hello"),
    ] {
        ok(&mut rig.bot, &line(&format!("handler {name} action {action}")));
        ok(&mut rig.bot, &line(&format!("handler {name} enable")));
    }
    // What the README says `enable` refuses, it refuses; what `filter
    // add` refuses is not added.
    set(&mut rig, &["handler x event im", "handler x action im jane.doe seen"]);
    for (test, names) in [
        ("$ev.text < b", "`string`"),
        ("$ev.sender starts Jane", "`string`"),
        ("$me == $ev.sender", "`Sender`"),
        ("$ev.sender.online == true", "`$me`"),
        ("$me.state == x", "`AvatarState`"),
        ("$ev.sender == \"Jane Doe\"", "`$ev.sender.person`"),
    ] {
        set(&mut rig, &["handler x filter clear", &format!("handler x filter add {test}")]);
        let reason = refused(&mut rig.bot, &line("handler x enable"));
        assert!(reason.contains(names), "{test}: {reason}");
    }
    let reason = refused(&mut rig.bot, &line("handler x filter add $ev.text contains \"\""));
    assert!(reason.contains("empty"), "{reason}");
    // And what it says `enable` takes.
    for test in [
        "$ev.sender != $me",
        "$ev.sent_at < $ev.time",
        "$ev.sender.display_name not contains x",
    ] {
        set(
            &mut rig,
            &[
                "handler x disable",
                "handler x filter clear",
                &format!("handler x filter add {test}"),
                "handler x enable",
            ],
        );
    }
    set(
        &mut rig,
        &[
            "handler y event request:script",
            "handler y filter add $ev.sender.owner == $me",
            "handler y action accept $ev",
            "handler y enable",
            "handler z event request",
            "handler z filter add $ev.fee >= 0",
            "handler z action decline $ev",
            "handler z enable",
        ],
    );
}
