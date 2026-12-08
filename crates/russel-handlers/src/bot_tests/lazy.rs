//! Lazy fields driven through a bot on a stand-in for the simulator: a
//! value a handler waits for, a lookup that runs out of time, a payer
//! compared by name, an object's owner asked of the simulator, a handler
//! that does not wait for another, and the short forms, which make no
//! lookup.

use super::autoaccept::{self, lure};
use super::{answering, answers, handling, jane_id, janes};
use russel_core::bot::testing::{asked, handler_lookups, hear_at, name_lookups, pass};
use russel_core::bot::Bot;
use russel_core::commands::testing::Call;
use russel_core::config::testing::full;
use russel_core::events::Lookup;
use russel_core::msglog::NAME_WAIT;
use russel_protocol::names::Names;
use russel_protocol::session::{self, SessionEvent};
use russel_protocol::udp::messages::{TransactionInfo, TRANSACTION_GIFT};
use std::time::{Duration, Instant};
use uuid::Uuid;

fn janes_names() -> Names {
    Names {
        legacy: "Jane Doe".to_string(),
        display: "JD".to_string(),
    }
}

/// A bot with these `handler` and `list` lines as its startup script.
fn scripted(lines: &[&str]) -> Bot {
    let mut bot = handling(full(), &format!("{}\n", lines.join("\n")));
    bot.take_handler_lines();
    bot
}

fn ball() -> Uuid {
    Uuid::from_bytes([0xBA; 16])
}

#[test]
fn a_display_name_is_waited_for_until_the_grid_answers() {
    // Scenario "Waited for" of "Methods of a lazy value", the grid
    // answering a second later.
    let mut bot = scripted(&[
        "handler greet event im:avatar",
        "handler greet action im $ev.sender $ev.sender.display_name.get()",
        "handler greet enable",
    ]);
    let now = Instant::now();
    hear_at(&mut bot, janes("hi"), now);
    assert_eq!(name_lookups(&mut bot), [jane_id()], "asked once");
    assert_eq!(answers(&mut bot), []);
    assert_eq!(bot.take_handler_lines(), ["handler greet: acting on im:avatar"]);
    bot.names_resolved(vec![(jane_id(), janes_names())], vec![], now + Duration::from_secs(1));
    assert_eq!(answers(&mut bot), [(jane_id(), "JD".to_string())]);
}

#[test]
fn a_lookup_that_runs_out_of_time_writes_its_line() {
    // Scenario "A line for a failed lookup", the clock past the limit.
    let mut bot = scripted(&[
        "handler greet event im:avatar",
        "handler greet filter add $ev.sender.display_name != JD",
        "handler greet action im $ev.sender hello",
        "handler greet enable",
    ]);
    let now = Instant::now();
    hear_at(&mut bot, janes("hi"), now);
    pass(&mut bot, now + NAME_WAIT - Duration::from_millis(1));
    assert_eq!(bot.take_handler_lines(), [] as [String; 0]);
    pass(&mut bot, now + NAME_WAIT);
    assert_eq!(
        bot.take_handler_lines(),
        ["handler greet: lookup of `$ev.sender.display_name` failed: the grid did not answer within 5s"]
    );
    assert_eq!(answers(&mut bot), []);
}

#[test]
fn a_payer_named_in_a_list_is_looked_up() {
    // Scenario "A payer by name" of "An avatar compared by name".
    let mut bot = scripted(&[
        "global trusted type set<Avatar>",
        "global trusted add \"Jane Doe\"",
        "handler thank event money:received",
        "handler thank filter add $ev.party in $globals.trusted",
        "handler thank action im $ev.party.Avatar thanks",
        "handler thank enable",
    ]);
    let now = Instant::now();
    let info = TransactionInfo {
        kind: TRANSACTION_GIFT,
        source: jane_id(),
        source_group: false,
        dest: bot.agent(),
        dest_group: false,
        amount: 50,
        item: String::new(),
    };
    let report = SessionEvent::Money {
        transaction: Uuid::nil(),
        balance: 1000,
        success: true,
        description: String::new(),
        info: Some(info),
    };
    hear_at(&mut bot, report, now);
    assert_eq!(answers(&mut bot), []);
    assert!(
        handler_lookups(&bot).contains(&Lookup::Names(jane_id())),
        "{:?}",
        handler_lookups(&bot)
    );
    bot.names_resolved(vec![(jane_id(), janes_names())], vec![], now + Duration::from_secs(1));
    assert_eq!(answers(&mut bot), [(jane_id(), "thanks".to_string())]);
}

#[test]
fn the_owner_of_an_object_is_asked_of_the_simulator() {
    // Scenario "A person that is looked up" of "Sender".
    let mut bot = scripted(&[
        "handler owner event im:object",
        "handler owner action im $ev.sender.person hello",
        "handler owner enable",
    ]);
    let now = Instant::now();
    let message = session::Message {
        kind: "object".to_string(),
        source: session::Source::Object {
            id: Some(ball()),
            name: "Ball".to_string(),
            owner: Uuid::nil(),
            group_owned: false,
        },
        sent_at: None,
        text: "hello".to_string(),
    };
    hear_at(&mut bot, SessionEvent::InstantMessage(message), now);
    assert!(asked(&mut bot).contains(&Call::OwnerOf(ball())));
    let owner = SessionEvent::ObjectOwner {
        object: ball(),
        owner: jane_id(),
        group: Uuid::nil(),
        name: Some("Ball".to_string()),
    };
    hear_at(&mut bot, owner, now + Duration::from_secs(1));
    let sent: Vec<(Uuid, String)> = answers(&mut bot);
    assert_eq!(sent, [(jane_id(), "hello".to_string())]);
}

#[test]
fn a_handler_without_a_lazy_field_does_not_wait_for_another() {
    // Scenario "Another handler does not wait".
    let mut bot = scripted(&[
        "handler named event im:avatar",
        "handler named filter add $ev.sender.display_name != nobody",
        "handler named action im $ev.sender named",
        "handler named enable",
        "handler plain event im:avatar",
        "handler plain action im $ev.sender plain",
        "handler plain enable",
    ]);
    let now = Instant::now();
    hear_at(&mut bot, janes("hi"), now);
    assert_eq!(answers(&mut bot), [(jane_id(), "plain".to_string())]);
    bot.names_resolved(vec![(jane_id(), janes_names())], vec![], now + Duration::from_secs(1));
    assert_eq!(answers(&mut bot), [(jane_id(), "named".to_string())]);
}

#[test]
fn the_short_forms_make_no_lookup() {
    // The handlers of `perms autoaccept`: a teleport offer, and an
    // object's offer whose owner's name the grid does not give in time.
    let mut rig = autoaccept::Rig::new();
    rig.allow("tp", &["Jane Doe"]);
    rig.allow("inventory", &["Jane Doe"]);
    rig.offer(jane_id(), "Jane Doe", lure(1));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
    rig.gives(jane_id(), "Vendor", true, false, 1);
    rig.now += russel_core::commands::LOOKUP_LIMIT;
    rig.decide_late();
    assert_eq!(handler_lookups(&rig.bot), [] as [Lookup; 0]);
    // `autoreply`.
    let mut bot = answering(full());
    hear_at(&mut bot, janes("hi"), Instant::now());
    assert_eq!(answers(&mut bot).len(), 1);
    assert_eq!(handler_lookups(&bot), [] as [Lookup; 0]);
}

#[test]
fn the_readmes_lazy_examples_do_what_the_readme_says() {
    let readme: &str = include_str!("../../../../README.md");
    let quotes = |line: &str| readme.contains(&format!("\n{line}\n"));
    // The greeting by display name with `must()`.
    let lines =
        super::requests::readme_block("handler greet event im:avatar\nhandler greet action im $ev.sender $ev.sender.display_name.must()\n");
    assert_eq!(lines.len(), 3, "{lines:?}");
    let mut bot = scripted(&lines);
    let now = Instant::now();
    hear_at(&mut bot, janes("hi"), now);
    bot.names_resolved(vec![(jane_id(), janes_names())], vec![], now + Duration::from_secs(1));
    assert_eq!(answers(&mut bot), [(jane_id(), "JD".to_string())]);
    assert_eq!(bot.take_handler_lines(), ["handler greet: acting on im:avatar"]);
    let mut bot = scripted(&lines);
    hear_at(&mut bot, janes("hi"), now);
    pass(&mut bot, now + NAME_WAIT);
    assert_eq!(answers(&mut bot), []);
    let given_up = bot.take_handler_lines();
    assert_eq!(given_up.len(), 2, "{given_up:?}");
    for line in &given_up {
        assert!(quotes(line), "the README does not quote: {line}");
    }
    // The line of a failed lookup, and of an event `must()` turned away.
    for filter in ["$ev.sender.display_name != JD", "$ev.sender.display_name.must() != JD"] {
        let mut bot = scripted(&[
            "handler greet event im:avatar",
            &format!("handler greet filter add {filter}"),
            "handler greet action im $ev.sender hello",
            "handler greet enable",
        ]);
        hear_at(&mut bot, janes("hi"), now);
        pass(&mut bot, now + NAME_WAIT);
        let [line] = &bot.take_handler_lines()[..] else {
            panic!("one line for {filter}")
        };
        assert!(quotes(line), "the README does not quote: {line}");
    }
    // The filter that never waits.
    let quick = "handler greet filter add $ev.sender.display_name.quick() != JD";
    assert!(quotes(quick));
    let mut bot = scripted(&[
        "handler greet event im:avatar",
        quick,
        "handler greet action im $ev.sender hello",
        "handler greet enable",
    ]);
    hear_at(&mut bot, janes("hi"), now);
    assert_eq!(answers(&mut bot), []);
    assert_eq!(handler_lookups(&bot), [] as [Lookup; 0]);
    assert_eq!(bot.take_handler_lines(), [] as [String; 0]);
}
