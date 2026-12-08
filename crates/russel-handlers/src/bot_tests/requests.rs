//! The lists and the scripted handlers for `request` events driven
//! through a bot with all three handlers of `russel_handlers::all`: the
//! `list` command, a handler that accepts or declines a request with
//! `accept $ev` and `decline $ev`, and how that stands to the auto-accept
//! rules, to RLV, to the placement and to the startup script.

use crate::bot_tests::autoaccept::{calling_cards, collar, fishers, invitation, jane, john, lure, transaction, Rig};
use russel_core::bot::testing::{bot, bot_with, hear, ok, refused, serve};
use russel_core::commands::testing::Call;
use russel_core::commands::{self};
use russel_core::config::testing::{full, rlv_on, rules, script};
use russel_core::config::Config;
use russel_core::control::{request_line, split};
use russel_core::events::SentBy;
use russel_core::perms::Kind;
use russel_core::rlv::Sitting;
use russel_protocol::friends::Friends;
use russel_protocol::inventory;
use russel_protocol::session::{self, SessionEvent};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// A line as the startup script and the Console tab take it, as the
/// line of the control socket.
pub(super) fn line(text: &str) -> String {
    request_line(&split(text).unwrap())
}

impl Rig {
    /// Carries out these commands, written as the startup script has
    /// them; none is refused.
    fn set(&mut self, lines: &[&str]) {
        for text in lines {
            ok(&mut self.bot, &line(text));
        }
        // What they wrote to the log is not what a test looks for.
        self.told();
    }

    /// Jane Doe is a friend of the avatar.
    fn befriended(&mut self) {
        self.grid().friends = Friends::new(&[(jane(), 1)]);
    }
}

/// The handler `tp`, which accepts the teleport offers of friends.
const FRIENDS_TP: [&str; 4] = [
    "handler tp event request:tp",
    "handler tp filter add $ev.sender in $friends",
    "handler tp action accept $ev",
    "handler tp enable",
];

/// The handler `nofriends`, which declines every friendship offer.
const NO_FRIENDS: [&str; 3] = [
    "handler nofriends event request:friend",
    "handler nofriends action decline $ev",
    "handler nofriends enable",
];

fn janes_offer() -> String {
    format!("teleport offer from Jane Doe <{}>", jane())
}

// --------------------------------------------- where the list command works

#[test]
fn the_list_command_works_between_logins_and_every_change_is_logged() {
    // Scenario "Between logins" of "Where the list command works".
    let handlers = crate::all(&full());
    let mut bot = bot_with(full(), handlers);
    commands::take_log();
    assert_eq!(
        ok(&mut bot, &line("list trusted add \"Jane Doe\"")),
        "list trusted: made, added 1 value; it holds 1 value"
    );
    ok(&mut bot, &line("list trusted clear"));
    ok(&mut bot, &line("list trusted type Avatar"));
    ok(&mut bot, &line("list trusted add \"Jane Doe\" jane.doe"));
    ok(&mut bot, &line("list trusted remove \"John Roe\""));
    assert_eq!(ok(&mut bot, "list"), "trusted\tAvatar\t1");
    assert_eq!(ok(&mut bot, &line("list trusted show")), "trusted\tAvatar\t1\njane doe");
    ok(&mut bot, &line("list trusted delete"));
    // Every change is in the operator log, and what only shows is not.
    assert_eq!(
        commands::take_log(),
        [
            "control: list trusted: made, added 1 value; it holds 1 value",
            "control: list trusted: cleared of 1 value; its type is still any",
            "control: list trusted: type Avatar",
            "control: list trusted: added 1 value; it holds 1 value",
            "control: list trusted: nothing removed; it holds 1 value",
            "control: list trusted: deleted",
        ]
    );
    // A refusal is logged as one, and changes nothing.
    let reason = refused(&mut bot, &line("list trusted show"));
    assert_eq!(commands::take_refusals(), [format!("control: list refused: {reason}")]);
    assert_eq!(ok(&mut bot, "list"), "there are no lists");
    // None of it moved the avatar or touched what is held.
    assert!(!bot.is_manual());
}

#[test]
fn the_list_command_is_never_refused_by_rlv_and_leaves_an_override_in_force() {
    // Scenario "Override kept".
    let handlers = crate::all(&rlv_on());
    let mut bot = bot_with(rlv_on(), handlers);
    ok(&mut bot, "rlv\tcmd\t@sendim=n,recvim=n,sendchat=n,tplure=n");
    ok(&mut bot, "rlv\tmode\toverride");
    for text in [
        "list",
        "list trusted type Avatar",
        "list trusted add \"Jane Doe\"",
        "list trusted show",
        "list trusted remove jane.doe",
        "list trusted clear",
        "list trusted delete",
    ] {
        ok(&mut bot, &line(text));
        assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override"), "{text}");
    }
    // A refused one leaves it in force too.
    refused(&mut bot, &line("list trusted show"));
    commands::take_refusals();
    assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override"));
}

#[test]
fn lists_are_not_saved() {
    // Scenario "Not saved": a bot started again with the same config has
    // the lists its startup script makes.
    let config = || Config {
        startup: script("list trusted type Avatar\nlist trusted add \"Jane Doe\"\n"),
        ..full()
    };
    let start = || {
        let handlers = crate::all(&config());
        let mut bot = bot_with(config(), handlers);
        bot.startup_head(Instant::now()).unwrap();
        bot
    };
    let mut bot = start();
    ok(&mut bot, &line("list trusted add \"John Roe\""));
    ok(&mut bot, &line("list other add word"));
    assert_eq!(ok(&mut bot, "list"), "trusted\tAvatar\t2\nother\tany\t1");
    let mut again = start();
    assert_eq!(ok(&mut again, "list"), "trusted\tAvatar\t1");
    assert_eq!(ok(&mut again, &line("list trusted show")), "trusted\tAvatar\t1\njane doe");
}

#[test]
fn a_bot_without_handlers_refuses_the_list_command() {
    // Scenario "A bot without handlers".
    let mut bot = bot(full());
    for text in ["list", "list trusted type Avatar", "list trusted show"] {
        let reason = refused(&mut bot, &line(text));
        assert!(reason.contains("`list`") && reason.contains("no handler"), "{reason}");
    }
}

// -------------------------------------------------- the startup script

/// The head of the scenario "Lists from the start".
const FROM_THE_START: &str = "list trusted type Avatar\nlist trusted add \"Jane Doe\"\nhandler tp event request:tp\n\
     handler tp filter add $ev.sender in trusted\nhandler tp action accept $ev\nhandler tp enable\n";

#[test]
fn lists_and_the_handlers_that_name_them_are_there_before_the_first_login() {
    // Scenario "Lists from the start", up to the login.
    let config = Config {
        startup: script(FROM_THE_START),
        ..full()
    };
    let handlers = crate::all(&config);
    let mut bot = bot_with(config, handlers);
    bot.startup_head(Instant::now()).unwrap();
    assert!(russel_core::bot::testing::script_is_over(&bot));
    assert_eq!(ok(&mut bot, "list"), "trusted\tAvatar\t1");
    assert_eq!(ok(&mut bot, "handler\tlist"), "tp\trequest:tp\tenabled");
    // Scenario "A value that does not read".
    let head = |text: &str| {
        let config = Config {
            startup: script(text),
            ..full()
        };
        let handlers = crate::all(&config);
        bot_with(config, handlers).startup_head(Instant::now()).unwrap_err()
    };
    let error = head("list harmless type RequestKind\nlist harmless add dance\n");
    assert_eq!(error.line, 2);
    assert!(
        error.reason.contains("`RequestKind`") && error.reason.contains("`dance`"),
        "{}",
        error.reason
    );
    // A handler that names a list the script has not made is one too.
    let error =
        head("handler tp event request:tp\nhandler tp filter add $ev.sender in trusted\nhandler tp action accept $ev\nhandler tp enable\n");
    assert_eq!(error.line, 4);
    assert!(error.reason.contains("`list trusted type"), "{}", error.reason);
}

#[test]
fn a_handler_of_the_startup_script_accepts_an_offer_right_after_the_login() {
    // Scenario "Lists from the start", whole.
    let mut rig = Rig::rslbot(Config {
        startup: script(FROM_THE_START),
        ..full()
    });
    rig.bot.startup_head(rig.now).unwrap();
    rig.told();
    rig.offer(jane(), "Jane Doe", lure(1));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
    assert_eq!(rig.waiting(), [] as [String; 0]);
    // Whoever is not on the list waits.
    rig.offer(john(), "John Roe", lure(2));
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.waiting().len(), 1);
}

// ------------------------------------------------- answering a request

#[test]
fn offers_of_friends_are_accepted_and_the_others_wait() {
    // Scenario "Offers of friends" of "Answering a request", and "Left
    // to a scripted handler" of "Deciding a request": the rule for `tp`
    // is an empty list.
    let mut rig = Rig::rslbot(full());
    rig.befriended();
    rig.set(&FRIENDS_TP);
    rig.offer(jane(), "Jane Doe", lure(1));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
    assert_eq!(rig.waiting(), [] as [String; 0]);
    // The `accept` is answered when the teleport has ended.
    assert_eq!(rig.told(), ["handler tp: acting on request:tp"]);
    rig.commands().arrived("Elsewhere");
    // Scenario "Request accepted" of "Handlers appear in the operator
    // log": the handler's line, and none of the bot's that says the
    // offer waits.
    assert_eq!(rig.told(), [format!("handler tp: {}: accepted", janes_offer())]);
    // Scenario "An accepted teleport offer" of "What an action causes".
    let moves = rig.moves();
    assert_eq!(moves.len(), 1, "{moves:?}");
    assert_eq!((moves[0].by, moves[0].handler.as_deref()), (SentBy::Handler, Some("tp")));
    // John Roe is no friend: his offer waits, and the log says so.
    rig.offer(john(), "John Roe", lure(2));
    assert_eq!(rig.calls(), []);
    assert_eq!(
        rig.told(),
        [format!(
            "teleport offer from John Roe <{}>: waits; `rslbot ctl accept tp` accepts it",
            john()
        )]
    );
    assert_eq!(rig.numbers(), ["2"]);
    assert!(!rig.moved());
}

#[test]
fn a_friendship_offer_is_declined_by_a_handler() {
    // Scenario "Declined" of "Answering a request", and "Declined by a
    // scripted handler" of "Deciding a request".
    let mut rig = Rig::rslbot(full());
    rig.set(&NO_FRIENDS);
    rig.befriends(john(), "John Roe", 0x42);
    // John Roe's viewer is told, as `rslbot ctl decline friend` tells it.
    assert_eq!(rig.calls(), [Call::AnswerFriendship(john(), transaction(0x42), Uuid::nil(), false)]);
    assert_eq!(rig.waiting_lines(), [] as [Vec<String>; 0]);
    assert!(!rig.grid().friends.is_friend(john()));
    // Scenario "Request declined" of "Handlers appear in the operator
    // log": one line for the decline, the handler's.
    assert_eq!(
        rig.told(),
        [
            "handler nofriends: acting on request:friend".to_string(),
            format!("handler nofriends: friendship offer from John Roe <{}>: declined", john())
        ]
    );
    // The operator's own `decline` does the same, with the bot's line.
    let mut plain = Rig::rslbot(full());
    plain.befriends(john(), "John Roe", 0x42);
    plain.told();
    plain.decline("friend", None);
    assert_eq!(
        plain.calls(),
        [Call::AnswerFriendship(john(), transaction(0x42), Uuid::nil(), false)]
    );
    let told = plain.told();
    assert!(told.len() == 1 && told[0].starts_with("control: decline friend:"), "{told:?}");
}

#[test]
fn no_refusal_is_sent_without_a_decline() {
    // Scenario "No refusal without a decline" of "Deciding a request":
    // no handler has `decline` in its action.
    let mut rig = Rig::rslbot(full());
    rig.befriended();
    rig.set(&FRIENDS_TP);
    rig.set(&[
        "handler friends event request:friend",
        "handler friends filter add $ev.sender in $friends",
        "handler friends action accept $ev",
        "handler friends enable",
    ]);
    rig.befriends(john(), "John Roe", 0x42);
    assert_eq!(rig.calls(), [], "John Roe's viewer is told nothing");
    assert_eq!(rig.waiting().len(), 1);
    assert_eq!(
        rig.told(),
        [format!(
            "friendship offer from John Roe <{}>: waits; `rslbot ctl accept friend` accepts it",
            john()
        )]
    );
}

#[test]
fn one_handler_accepts_every_sort_of_request() {
    // Scenario "Every sort with one handler".
    let mut rig = Rig::rslbot(full());
    rig.set(&[
        "list trusted type Avatar",
        "list trusted add \"Jane Doe\"",
        "handler all event request",
        "handler all filter add $ev.sender.person in trusted",
        "handler all action accept $ev",
        "handler all enable",
    ]);
    // Jane Doe gives the avatar a notecard, and then offers a teleport.
    rig.gives(jane(), "Jane Doe", false, false, 1);
    rig.files();
    let calls = rig.calls();
    assert!(
        matches!(&calls[..], [Call::AcceptInventory(from, ..)] if *from == jane()),
        "{calls:?}"
    );
    rig.offer(jane(), "Jane Doe", lure(2));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(2))]);
    assert_eq!(rig.waiting(), [] as [String; 0]);
    rig.commands().arrived("Elsewhere");
    let told = rig.told();
    let accepted: Vec<&String> = told.iter().filter(|line| line.ends_with(": accepted")).collect();
    assert_eq!(accepted.len(), 2, "{told:?}");
    assert!(accepted.iter().all(|line| line.starts_with("handler all: ")), "{told:?}");
    // What John Roe sends waits.
    rig.gives(john(), "John Roe", false, false, 3);
    rig.offer(john(), "John Roe", lure(4));
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.waiting().len(), 2);
}

#[test]
fn accept_in_an_action_takes_the_request_and_no_kind() {
    // Scenario "A kind written out".
    let mut rig = Rig::rslbot(full());
    ok(&mut rig.bot, &line("handler tp event request:tp"));
    let reason = refused(&mut rig.bot, &line("handler tp action accept tp"));
    assert!(reason.contains("`accept` in an action takes the request, `$ev`"), "{reason}");
    let reason = refused(&mut rig.bot, &line("handler tp action decline tp \"Jane Doe\""));
    assert!(reason.contains("`decline` in an action takes the request, `$ev`"), "{reason}");
    assert!(ok(&mut rig.bot, &line("handler tp show")).ends_with("action: none"));
}

#[test]
fn rlv_holds_a_handlers_accept_as_what_the_bot_does_by_itself() {
    // Scenario "Held back by RLV".
    let mut rig = Rig::rslbot(full());
    rig.befriended();
    rig.set(&FRIENDS_TP);
    rig.hold(&["unsit"]);
    rig.grid().sitting = Sitting::Object;
    rig.offer(jane(), "Jane Doe", lure(1));
    // The avatar stays, and the offer waits.
    assert_eq!(rig.calls(), []);
    assert!(!rig.moved());
    assert_eq!(rig.numbers(), ["1"]);
    // The log names `tp`, `unsit` and the collar, and then the bot's
    // line says that the offer waits.
    assert_eq!(
        rig.told(),
        [
            "handler tp: acting on request:tp".to_string(),
            format!("handler tp: accept tp #1 refused: unsit, held by Collar <{}>", collar()),
            format!("{}: waits; `rslbot ctl accept tp` accepts it", janes_offer())
        ]
    );
    // An override is the operator's: it does not let the handler through,
    // and the handler does not use it up.
    let mut rig = Rig::rslbot(rlv_on());
    rig.befriended();
    rig.set(&FRIENDS_TP);
    rig.hold(&["unsit"]);
    rig.grid().sitting = Sitting::Object;
    ok(&mut rig.bot, "rlv\tmode\toverride");
    rig.offer(jane(), "Jane Doe", lure(2));
    assert_eq!(rig.calls(), []);
    assert!(ok(&mut rig.bot, "rlv\tstatus").starts_with("rlv: override"));
}

// ------------------------------------------------ an action pays nothing

#[test]
fn an_action_does_not_pay_the_fee_of_an_invitation() {
    // Scenario "An invitation with a fee", whether or not `handler` may
    // pay.
    use russel_core::payments::Interface;
    let handlers_pay = Config {
        payments: Some(russel_core::config::testing::unlimited(&[Interface::Handler])),
        ..full()
    };
    for config in [full(), handlers_pay] {
        does_not_pay_the_fee(config);
    }
}

fn does_not_pay_the_fee(config: Config) {
    let mut rig = Rig::rslbot(config);
    rig.set(&[
        "handler clubs event request:group",
        "handler clubs action accept $ev",
        "handler clubs enable",
    ]);
    rig.list(crate::bot_tests::autoaccept::usual());
    rig.told();
    rig.invited_into_fishers(1, 250, true);
    // The avatar does not join, and nothing is paid.
    let calls = rig.calls();
    assert!(
        !calls.iter().any(|call| matches!(call, Call::Answer(..) | Call::Pay(..))),
        "{calls:?}"
    );
    // The invitation waits, and the log names `clubs` and the fee.
    let waiting = rig.waiting();
    assert!(waiting.len() == 1 && waiting[0].contains("Fishers"), "{waiting:?}");
    let told = rig.told();
    let refusal = told.iter().find(|line| line.contains("refused")).expect("a refusal");
    assert!(
        refusal.starts_with(&format!("handler clubs: accept group {} refused: ", fishers())) && refusal.contains("250"),
        "{told:?}"
    );
    assert!(told.iter().all(|line| !line.ends_with(": accepted")), "{told:?}");
    // A free one is joined.
    rig.invited(russel_core::groups::testing::dancers(), invitation(2), "Jane Doe", 0);
    rig.advance(10);
    assert!(rig
        .calls()
        .contains(&Call::Answer(russel_core::groups::testing::dancers(), invitation(2), true)));
}

#[test]
fn a_handler_for_free_invitations_leaves_one_with_a_fee_alone() {
    // Scenario "Free invitations only".
    let mut rig = Rig::rslbot(full());
    rig.set(&[
        "handler clubs event request:group",
        "handler clubs filter add $ev.fee == 0",
        "handler clubs action accept $ev",
        "handler clubs enable",
    ]);
    rig.list(crate::bot_tests::autoaccept::usual());
    rig.told();
    rig.invited_into_fishers(1, 250, true);
    let told = rig.told();
    assert!(told.iter().all(|line| !line.starts_with("handler clubs")), "{told:?}");
    assert_eq!(rig.waiting().len(), 1);
}

// ------------------------------------- a request that no longer waits

#[test]
fn the_rules_come_before_the_scripted_handlers() {
    // Scenario "Accepted by the rules first".
    let mut rig = Rig::rslbot(Config {
        perms: rules(&[], &[Kind::Tp], &[]),
        ..full()
    });
    rig.set(&[
        "handler note event request:tp",
        "handler note action im $ev.sender \"one moment\"",
        "handler note enable",
    ]);
    rig.offer(jane(), "Jane Doe", lure(1));
    // The rules accept the offer; `note` sends nothing and writes none.
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
    rig.commands().arrived("Elsewhere");
    assert_eq!(
        rig.told(),
        [
            "handler accept-tp: acting on request:tp".to_string(),
            format!("handler accept-tp: {}: accepted", janes_offer())
        ]
    );
    // It did not count towards the rate limit either.
    assert!(ok(&mut rig.bot, &line("handler note show")).contains("running: 0"));
    // An offer the rules leave waiting is the handler's.
    let mut rig = Rig::rslbot(full());
    rig.set(&[
        "handler note event request:tp",
        "handler note action im $ev.sender \"one moment\"",
        "handler note enable",
    ]);
    rig.offer(jane(), "Jane Doe", lure(1));
    assert_eq!(rig.calls(), [Call::AutoIm(jane(), "one moment".to_string())]);
    assert_eq!(rig.waiting().len(), 1);
}

#[test]
fn a_handler_made_before_the_rule_has_its_turn_first() {
    // Scenario "Made before the rule".
    let mut rig = Rig::rslbot(full());
    rig.set(&[
        "handler note event request:tp",
        "handler note action im $ev.sender \"one moment\"",
        "handler note enable",
        "perms autoaccept tp all",
    ]);
    rig.offer(jane(), "Jane Doe", lure(1));
    assert_eq!(
        rig.calls(),
        [Call::AutoIm(jane(), "one moment".to_string()), Call::AcceptTp(lure(1))]
    );
    let told = rig.told();
    assert_eq!(
        told[..2],
        ["handler note: acting on request:tp", "handler accept-tp: acting on request:tp"],
        "{told:?}"
    );
}

#[test]
fn of_two_handlers_for_a_request_the_second_neither_acts_nor_writes() {
    // Scenario "Two handlers for one request".
    let mut rig = Rig::rslbot(full());
    for name in ["first", "second"] {
        rig.set(&[
            &format!("handler {name} event request:friend"),
            &format!("handler {name} action accept $ev"),
            &format!("handler {name} enable"),
        ]);
    }
    rig.befriends(jane(), "Jane Doe", 0x41);
    rig.finds(inventory::ASSET_CALLING_CARD, calling_cards());
    assert_eq!(
        rig.calls(),
        [Call::AnswerFriendship(jane(), transaction(0x41), calling_cards(), true)]
    );
    assert_eq!(
        rig.told(),
        [
            "handler first: acting on request:friend".to_string(),
            format!("handler first: friendship offer from Jane Doe <{}>: accepted", jane())
        ]
    );
    assert_eq!(rig.waiting(), [] as [String; 0]);
}

#[test]
fn a_request_answered_while_an_action_runs_is_refused_as_one_that_does_not_wait() {
    // Scenario "Answered while the action runs". The message goes to a
    // name the grid has to look up, so that the action is under way
    // while the operator declines the offer.
    let mut rig = Rig::rslbot(full());
    rig.set(&[
        "handler tp event request:tp",
        "handler tp action \"\nim ann.poe on my way\naccept $ev\n\"",
        "handler tp enable",
    ]);
    let ann = crate::bot_tests::autoaccept::ann();
    rig.offer(jane(), "Jane Doe", lure(1));
    let calls = rig.calls();
    let query = calls.iter().find_map(|call| match call {
        Call::Find(query, _) => Some(*query),
        _ => None,
    });
    let query = query.unwrap_or_else(|| panic!("no lookup: {calls:?}"));
    rig.told();
    rig.decline("tp", None);
    assert_eq!(rig.calls(), [Call::DeclineTp(jane(), lure(1))]);
    rig.found(query, &[(ann, "Ann Poe".to_string())]);
    // The message goes out, and the `accept` after it is refused.
    let calls = rig.calls();
    assert!(calls.contains(&Call::AutoIm(ann, "on my way".to_string())), "{calls:?}");
    assert!(!calls.iter().any(|call| matches!(call, Call::AcceptTp(_))), "{calls:?}");
    let told = rig.told();
    let refusal = told.iter().find(|line| line.starts_with("handler tp: accept tp #1 refused: "));
    assert!(refusal.is_some_and(|line| line.contains("#1")), "{told:?}");
    assert!(!rig.moved());
}

// --------------------------------------- the placement and a handler

#[test]
fn a_teleport_offer_a_handler_accepts_puts_a_holding_bot_in_manual_mode() {
    use russel_core::bot::testing::{looks, Around};
    use russel_core::config::testing::{OBJECT, PERSIST_CFG};
    // All three handlers, holding the config's place; the handler `tp`
    // accepts the offers of friends.
    let mut rig = Rig::rslbot(Config {
        persist: PERSIST_CFG,
        ..full()
    });
    rig.befriended();
    rig.set(&FRIENDS_TP);
    let seat = Uuid::parse_str(OBJECT).unwrap();
    // The avatar is where it is held: in `Target`, on its seat.
    hear(&mut rig.bot, SessionEvent::RegionEntered("Target".to_string()));
    looks(&mut rig.bot, Some(Around::standing("Target", [128.0, 128.0, 25.0])));
    assert_eq!(rig.calls(), [Call::Sit(seat)]);
    hear(
        &mut rig.bot,
        SessionEvent::Seated(session::Sat {
            prim: seat,
            requested: None,
        }),
    );
    looks(&mut rig.bot, Some(Around::seated("Target", seat, [129.33, 127.6, 26.45], true)));
    assert!(!rig.bot.is_manual());
    let held = rig.bot.held().clone();
    rig.calls();
    rig.moves();
    // Jane Doe offers a teleport, and the avatar arrives where she is.
    rig.offer(jane(), "Jane Doe", lure(1));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
    let moves = rig.moves();
    assert_eq!(moves.len(), 1, "{moves:?}");
    assert_eq!((moves[0].by, moves[0].handler.as_deref()), (SentBy::Handler, Some("tp")));
    assert!(rig.bot.is_manual(), "the placement handler stopped holding the avatar");
    hear(&mut rig.bot, SessionEvent::RegionEntered("Elsewhere".to_string()));
    looks(&mut rig.bot, Some(Around::standing("Elsewhere", [10.0, 10.0, 20.0])));
    // It is not teleported back, however long the bot waits.
    for seconds in [1, 30, 600] {
        serve(&mut rig.bot, Instant::now() + Duration::from_secs(seconds));
    }
    assert_eq!(rig.calls(), []);
    assert!(rig.bot.is_manual());
    // What was held is what `home` returns to.
    assert_eq!(rig.bot.held(), &held);
    assert_eq!(ok(&mut rig.bot, "home"), held.to_string());
    assert!(!rig.bot.is_manual());

    // An offer the handler leaves waiting changes nothing.
    let mut rig = Rig::rslbot(Config {
        persist: PERSIST_CFG,
        ..full()
    });
    rig.befriended();
    rig.set(&FRIENDS_TP);
    rig.offer(john(), "John Roe", lure(2));
    assert_eq!(rig.calls(), []);
    assert!(!rig.bot.is_manual());
}

// ------------------------------------------------- the README's examples

/// The lines of the fenced block of the README that starts with
/// `first`, comments and blank lines left out.
pub(super) fn readme_block(first: &str) -> Vec<&'static str> {
    let readme: &'static str = include_str!("../../../../README.md");
    let start = readme
        .find(first)
        .unwrap_or_else(|| panic!("the README has no block that starts with {first}"));
    let block = &readme[start..];
    let end = block.find("\n```").expect("the end of the block");
    let script = |line: &&str| !line.is_empty() && !line.starts_with('#') && !line.starts_with("startup =") && *line != "'''";
    block[..end].lines().filter(script).collect()
}

#[test]
fn the_readmes_handlers_for_requests_do_what_the_readme_says() {
    let lines = readme_block("startup = '''\nlist trusted type Avatar\n");
    assert_eq!(lines.len(), 16, "{lines:?}");
    let mut rig = Rig::rslbot(Config {
        startup: script(&lines.join("\n")),
        ..full()
    });
    rig.bot.startup_head(rig.now).unwrap();
    assert!(russel_core::bot::testing::script_is_over(&rig.bot));
    rig.befriended();
    rig.told();
    // Teleport offers of friends: Jane Doe's is accepted, John Roe's waits.
    rig.offer(jane(), "Jane Doe", lure(1));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
    rig.offer(john(), "John Roe", lure(2));
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.numbers(), ["2"]);
    // Harmless permissions for the objects of those on the list: the
    // dance ball of Jane Doe may animate the avatar and take its
    // controls, and a request that adds `attach` waits.
    let ball = crate::bot_tests::autoaccept::ball();
    let granted = |mask: i32| Call::Grant(ball, crate::bot_tests::autoaccept::script_of(ball), mask);
    rig.janes_asks(ball, 0x10 | 0x4);
    assert_eq!(rig.calls(), [granted(0x10 | 0x4)]);
    rig.janes_asks(ball, 0x10 | 0x20);
    assert_eq!(rig.calls(), []);
    assert_eq!(rig.numbers(), ["2", "4"]);
    // Every friendship offer is declined.
    rig.befriends(john(), "John Roe", 0x42);
    assert_eq!(rig.calls(), [Call::AnswerFriendship(john(), transaction(0x42), Uuid::nil(), false)]);
    assert_eq!(rig.numbers(), ["2", "4"]);
}

#[test]
fn the_readmes_other_request_handlers_can_be_enabled() {
    // The handler for every sort, and the action that answers and writes.
    let mut rig = Rig::rslbot(full());
    rig.set(&["list trusted type Avatar", "list trusted add \"Jane Doe\""]);
    let every_sort = readme_block("handler all event request\n");
    assert_eq!(every_sort.len(), 4, "{every_sort:?}");
    rig.set(&every_sort);
    rig.gives(jane(), "Jane Doe", false, false, 1);
    rig.files();
    assert!(matches!(&rig.calls()[..], [Call::AcceptInventory(..)]));
    let readme: &str = include_str!("../../../../README.md");
    let action = "handler tp action \"\n  accept $ev\n  try im $ev.sender coming\n\"";
    assert!(readme.contains(&format!("```\n{action}\n```")), "the README's action differs");
    rig.set(&["handler tp event request:tp", action, "handler tp enable"]);
    rig.offer(jane(), "Jane Doe", lure(2));
    // `all` comes first and accepts the offer; `tp` finds it gone.
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(2))]);
    ok(&mut rig.bot, &line("handler all disable"));
    rig.offer(jane(), "Jane Doe", lure(3));
    rig.commands().arrived("Elsewhere");
    rig.told();
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(3)), Call::AutoIm(jane(), "coming".to_string())]);
    // The tests the README gives for a filter are ones `enable` takes.
    let tests = readme_block("handler tp filter add $ev.sender in trusted\n");
    assert_eq!(tests.len(), 8, "{tests:?}");
    let mut rig = Rig::rslbot(full());
    rig.set(&[
        "list trusted type Avatar",
        "list banned type Avatar",
        "list harmless type RequestKind",
        "handler tp event request:tp",
        "handler scripts event request:script",
        "handler deeded event request:script",
        "handler clubs event request:group",
        "handler here event im:avatar",
    ]);
    rig.set(&tests);
    for name in ["tp", "scripts", "deeded", "clubs"] {
        ok(&mut rig.bot, &line(&format!("handler {name} action accept $ev")));
        ok(&mut rig.bot, &line(&format!("handler {name} enable")));
    }
    ok(&mut rig.bot, &line("handler here action im $ev.sender hi"));
    ok(&mut rig.bot, &line("handler here enable"));
}
