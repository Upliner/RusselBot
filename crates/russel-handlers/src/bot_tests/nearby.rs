//! `$nearby.avatars` driven through a bot with the handlers of
//! `russel_handlers::all` on a stand-in for the simulator: who is in the
//! region and who is not, when the list is known, the wait for the
//! simulator's list after an arrival, and what RLV does to it.

use super::{handling, jane_id, janes, john_id, johns};
use russel_core::avatars::Seen;
use russel_core::bot::testing::{asked, collar, handler_lookups, hear, hear_at, looks, ok, pass, says, send};
use russel_core::bot::Bot;
use russel_core::commands::testing::Call;
use russel_core::config::testing::{full, rlv_on};
use russel_core::events::Lookup;
use russel_core::friends::{Friends, SEE_ONLINE};
use russel_protocol::session::SessionEvent;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// An avatar the simulator has listed in the region.
fn listed(id: Uuid) -> Seen {
    Seen {
        id,
        position: [60.0, 20.0],
        height: None,
        hidden: false,
    }
}

/// A bot with RLV on, on a stand-in whose simulator has listed these
/// avatars in the region, with the handlers these lines make.
fn among(avatars: &[Uuid], lines: &[&str]) -> Bot {
    let mut bot = handling(rlv_on(), &lines.join("\n"));
    let grid = bot.grid_mut();
    grid.avatars = avatars.iter().copied().map(listed).collect();
    grid.avatars_known = true;
    bot.take_handler_lines();
    bot
}

/// The lines that make the handler `name` for `event` with these tests,
/// which answers the sender with its name, and enable it.
fn answering(name: &str, event: &str, tests: &[&str]) -> Vec<String> {
    let mut lines = vec![format!("handler {name} event {event}")];
    lines.extend(tests.iter().map(|test| format!("handler {name} filter add {test}")));
    lines.push(format!("handler {name} action im $ev.sender {name}"));
    lines.push(format!("handler {name} enable"));
    lines
}

/// `here` and `away`, for `im:avatar`, with `$ev.sender in` and `not in
/// $nearby.avatars`, each answering with its name.
fn here_and_away() -> Vec<String> {
    [
        answering("here", "im:avatar", &["$ev.sender in $nearby.avatars"]),
        answering("away", "im:avatar", &["$ev.sender not in $nearby.avatars"]),
    ]
    .concat()
}

fn refs(lines: &[String]) -> Vec<&str> {
    lines.iter().map(String::as_str).collect()
}

/// The messages sent since the last look: to whom, and the text.
fn sent(bot: &mut Bot) -> Vec<(Uuid, String)> {
    let calls = asked(bot);
    let sent = calls.into_iter().filter_map(|call| match call {
        Call::Im(to, text) | Call::AutoIm(to, text) => Some((to, text)),
        _ => None,
    });
    sent.collect()
}

/// The texts sent to Jane since the last look.
fn to_jane(bot: &mut Bot) -> Vec<String> {
    let sent = sent(bot);
    assert!(sent.iter().all(|(to, _)| *to == jane_id()), "{sent:?}");
    sent.into_iter().map(|(_, text)| text).collect()
}

/// The lines of the operator log since the last look that tell of a
/// lookup that failed or of an event turned away.
fn failures(bot: &mut Bot) -> Vec<String> {
    let failed = |line: &String| line.contains(": lookup of ") || line.contains(": turned away ");
    bot.take_handler_lines().into_iter().filter(failed).collect()
}

/// The collar holds these restrictions.
fn hold(bot: &mut Bot, held: &str) {
    says(bot, &collar(), held);
    asked(bot);
}

// ------------------------------------------------------ who is here

#[test]
fn someone_who_is_here() {
    // Scenario "Someone who is here" of "Membership tests".
    let lines = [
        "handler here event im:avatar",
        "handler here filter add $ev.sender in $nearby.avatars",
        "handler here action im $ev.sender \"come over\"",
        "handler here enable",
    ];
    let mut bot = among(&[jane_id()], &lines);
    hear(&mut bot, janes("hi"));
    hear(&mut bot, johns("hi"));
    assert_eq!(sent(&mut bot), [(jane_id(), "come over".to_string())]);
    assert_eq!(failures(&mut bot), [] as [String; 0]);
}

#[test]
fn after_an_arrival_and_once_listed() {
    // Scenarios "After an arrival" and "Once the simulator has listed
    // them" of "When the avatars nearby are known".
    let lines = [
        answering("early", "im:avatar", &["$nearby.avatars.ready() == false"]),
        answering("late", "im:avatar", &["$nearby.avatars.ready() == true"]),
        answering("inq", "im:avatar", &["$ev.sender in $nearby.avatars.quick()"]),
        answering("outq", "im:avatar", &["$ev.sender not in $nearby.avatars.quick()"]),
    ]
    .concat();
    let mut bot = among(&[jane_id()], &refs(&lines));
    // Arrived, and not listed yet.
    bot.grid_mut().avatars_known = false;
    hear(&mut bot, janes("hi"));
    assert_eq!(to_jane(&mut bot), ["early"]);
    assert_eq!(handler_lookups(&bot), [] as [Lookup; 0]);
    // Listed.
    bot.grid_mut().avatars_known = true;
    hear(&mut bot, janes("hi"));
    assert_eq!(to_jane(&mut bot), ["late", "inq"]);
    // Until the avatar leaves the region.
    let _answer = send(&mut bot, "tp\t128\t128\t25\tTarget");
    asked(&mut bot);
    hear(&mut bot, janes("hi"));
    assert_eq!(to_jane(&mut bot), ["early"]);
}

#[test]
fn on_the_way_to_another_region() {
    // Scenario "On the way to another region".
    let lines = [
        answering("leaving", "moved:tp", &["$nearby.avatars.ready() == false"]),
        answering("staying", "moved:tp", &["$nearby.avatars.ready() == true"]),
    ]
    .concat()
    .into_iter()
    .map(|line| line.replace("im $ev.sender", &format!("im {}", jane_id())))
    .collect::<Vec<_>>();
    let mut bot = among(&[jane_id()], &refs(&lines));
    let _answer = send(&mut bot, "tp\t128\t128\t25\tTarget");
    assert_eq!(to_jane(&mut bot), ["leaving"]);
}

#[test]
fn no_session() {
    // Scenario "No session".
    let lines = answering("gone", "session:lost", &["$nearby.avatars.ready() == false"]);
    let lines: Vec<String> = lines
        .into_iter()
        .map(|line| line.replace("action im $ev.sender gone", "action try say gone"))
        .collect();
    let mut bot = among(&[jane_id()], &refs(&lines));
    bot.grid_mut().offline = true;
    looks(&mut bot, None);
    hear(&mut bot, SessionEvent::Lost("You have been logged off the grid: bye".to_string()));
    let acting = bot.take_handler_lines();
    assert!(acting.contains(&"handler gone: acting on session:lost".to_string()), "{acting:?}");
}

// ----------------------------------------------------------- the lookup

#[test]
fn the_next_region() {
    // Scenario "The next region" of "The lookup of the avatars nearby":
    // the second message is decided by the second region's list.
    let mut bot = among(&[jane_id()], &refs(&here_and_away()));
    let now = Instant::now();
    hear_at(&mut bot, janes("hi"), now);
    assert_eq!(to_jane(&mut bot), ["here"]);
    // Teleported two seconds later, to a region Jane Doe is not in.
    let _answer = send(&mut bot, "tp\t128\t128\t25\tTarget");
    asked(&mut bot);
    bot.grid_mut().avatars = Vec::new();
    hear_at(&mut bot, janes("again"), now + Duration::from_secs(2));
    assert_eq!(to_jane(&mut bot), [] as [String; 0], "it waits for that region's list");
    assert_eq!(handler_lookups(&bot), [Lookup::Nearby]);
    assert_eq!(asked(&mut bot), [], "nothing is asked of the simulator");
    bot.grid_mut().avatars_known = true;
    pass(&mut bot, now + Duration::from_secs(3));
    assert_eq!(to_jane(&mut bot), ["away"]);
    assert_eq!(failures(&mut bot), [] as [String; 0]);
}

#[test]
fn a_list_found_before_the_teleport_is_no_answer_after_it() {
    // A handler had the list looked up in the region before, and the
    // table keeps what it found for 5 seconds: after the teleport the bot
    // waits for the new region's list all the same.
    let mut bot = among(&[jane_id()], &refs(&here_and_away()));
    bot.grid_mut().avatars_known = false;
    let now = Instant::now();
    hear_at(&mut bot, janes("hi"), now);
    bot.grid_mut().avatars_known = true;
    pass(&mut bot, now + Duration::from_secs(1));
    assert_eq!(to_jane(&mut bot), ["here"]);
    let _answer = send(&mut bot, "tp\t128\t128\t25\tTarget");
    asked(&mut bot);
    bot.grid_mut().avatars = Vec::new();
    hear_at(&mut bot, janes("again"), now + Duration::from_secs(2));
    assert_eq!(to_jane(&mut bot), [] as [String; 0]);
    bot.grid_mut().avatars_known = true;
    pass(&mut bot, now + Duration::from_secs(3));
    assert_eq!(to_jane(&mut bot), ["away"]);
}

// ------------------------------------------------------------------ RLV

#[test]
fn hidden_by_rlv() {
    // Scenario "Hidden by RLV" of "The lookup of the avatars nearby", and
    // "The nearby list held" of "The avatars nearby as a list".
    let lines = [
        here_and_away(),
        answering("ready", "im:avatar", &["$nearby.avatars.ready() == false"]),
    ]
    .concat();
    let mut bot = among(&[jane_id()], &refs(&lines));
    hold(&mut bot, "@shownearby=n");
    hear(&mut bot, janes("hi"));
    assert_eq!(to_jane(&mut bot), ["ready"]);
    // Failed at once, as the message arrived: nothing is waited for. The
    // lookup is the event's, and `away` reads that it failed.
    assert_eq!(
        failures(&mut bot),
        ["handler here: lookup of `$nearby.avatars` failed: RLV hides the avatars nearby (shownearby)"]
    );
}

#[test]
fn the_list_of_a_handler() {
    // Scenario "The list of a handler" of "Restrictions on scans change
    // nothing else".
    let lines = [
        answering("friend", "im:avatar", &["$ev.sender in $friends"]),
        answering(
            "both",
            "im:avatar",
            &["$ev.sender in $friends", "$ev.sender not in $nearby.avatars.quick()"],
        ),
    ]
    .concat();
    let mut bot = among(&[jane_id()], &refs(&lines));
    bot.grid_mut().friends = Friends::new(&[(jane_id(), SEE_ONLINE)]);
    hold(&mut bot, "@shownearby=n");
    hear(&mut bot, janes("hi"));
    assert_eq!(to_jane(&mut bot), ["friend"]);
}

#[test]
fn override_exempts_nothing() {
    // Scenario "Override exempts nothing".
    let mut bot = among(&[jane_id()], &refs(&here_and_away()));
    hold(&mut bot, "@shownearby=n");
    ok(&mut bot, "rlv\tmode\toverride");
    hear(&mut bot, janes("hi"));
    assert_eq!(to_jane(&mut bot), [] as [String; 0]);
    assert!(ok(&mut bot, "rlv\tstatus").starts_with("rlv: override\n"));
}

#[test]
fn one_hidden_avatar() {
    // Scenario "One hidden avatar".
    let mut bot = among(&[jane_id(), john_id()], &refs(&here_and_away()));
    hold(&mut bot, &format!("@shownames=n,shownames:{}=add", jane_id()));
    hear(&mut bot, janes("hi"));
    assert_eq!(to_jane(&mut bot), [] as [String; 0]);
    let failed = failures(&mut bot);
    assert!(
        failed.iter().all(|line| line.ends_with("RLV hides the avatars nearby (shownames)")),
        "{failed:?}"
    );
}

#[test]
fn nobody_hidden() {
    // Scenario "Nobody hidden".
    let mut bot = among(&[jane_id()], &refs(&here_and_away()));
    hold(&mut bot, &format!("@shownames=n,shownames:{}=add", jane_id()));
    hear(&mut bot, janes("hi"));
    assert_eq!(to_jane(&mut bot), ["here"]);
}

#[test]
fn rlv_off() {
    // Scenario "RLV off".
    let mut bot = among(&[jane_id()], &refs(&here_and_away()));
    hold(&mut bot, "@shownearby=n,shownames=n");
    ok(&mut bot, "rlv\tmode\toff");
    hear(&mut bot, janes("hi"));
    assert_eq!(to_jane(&mut bot), ["here"]);
}

#[test]
fn a_bot_without_rlv_reads_the_list_as_it_is() {
    let mut bot = handling(full(), &here_and_away().join("\n"));
    bot.grid_mut().avatars = vec![listed(jane_id())];
    hear(&mut bot, janes("hi"));
    hear(&mut bot, johns("hi"));
    assert_eq!(sent(&mut bot), [(jane_id(), "here".to_string()), (john_id(), "away".to_string())]);
}

#[test]
fn the_readmes_nearby_lines_are_what_the_bot_does() {
    let readme: &str = include_str!("../../../../README.md");
    let quotes = |line: &str| readme.contains(&format!("\n{line}\n"));
    let lines = [
        "handler here event im:avatar",
        "handler here filter add $ev.sender in $nearby.avatars",
        "handler here action im $ev.sender come over, I am right here",
        "handler here enable",
    ];
    for line in lines {
        assert!(quotes(line), "the README does not quote: {line}");
    }
    let mut bot = among(&[jane_id()], &lines);
    hear(&mut bot, janes("hi"));
    hear(&mut bot, johns("hi"));
    assert_eq!(sent(&mut bot), [(jane_id(), "come over, I am right here".to_string())]);
    // The line under `shownearby`.
    let said = "handler here: lookup of `$nearby.avatars` failed: RLV hides the avatars nearby (shownearby)";
    assert!(quotes(said), "the README does not quote: {said}");
    hold(&mut bot, "@shownearby=n");
    hear(&mut bot, janes("hi"));
    assert_eq!(failures(&mut bot), [said]);
    // A handler with the test on `ready()` writes none.
    let ready = "handler here filter add $nearby.avatars.ready() == true";
    assert!(quotes(ready), "the README does not quote: {ready}");
    let quiet = [
        "handler here event im:avatar",
        "handler here filter add $nearby.avatars.ready() == true",
        "handler here filter add $ev.sender in $nearby.avatars",
        "handler here action im $ev.sender come over, I am right here",
        "handler here enable",
    ];
    let mut bot = among(&[jane_id()], &quiet);
    hear(&mut bot, janes("hi"));
    assert_eq!(sent(&mut bot).len(), 1);
    hold(&mut bot, "@shownearby=n");
    hear(&mut bot, janes("hi"));
    assert_eq!(sent(&mut bot), []);
    assert_eq!(failures(&mut bot), [] as [String; 0]);
}

// ------------------------------------------- avatars that come and go

fn ann() -> Uuid {
    Uuid::from_bytes([0xa1; 16])
}

/// A bot as `among` makes it, which has looked once: that list was the
/// first of the stay, and fired nothing.
fn watching(avatars: &[Uuid], lines: &[&str]) -> Bot {
    let mut bot = among(avatars, lines);
    looks(&mut bot, None);
    assert_eq!(sent(&mut bot), [], "the first list fires nothing");
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    bot
}

/// The stand-in lists these avatars now, and the bot looks.
fn lists(bot: &mut Bot, avatars: &[Uuid]) {
    bot.grid_mut().avatars = avatars.iter().copied().map(listed).collect();
    looks(bot, None);
}

/// The handlers that acted since the last look, with the event each
/// acted on.
fn acted(bot: &mut Bot) -> Vec<String> {
    let lines = bot.take_handler_lines();
    let acting = lines
        .iter()
        .filter_map(|line| line.strip_prefix("handler ")?.split_once(": acting on "));
    acting.map(|(handler, event)| format!("{handler} on {event}")).collect()
}

/// `greet`, which welcomes the avatar that arrived.
const GREET: [&str; 3] = [
    "handler greet event avatar:arrived",
    "handler greet action im $ev.avatar Welcome",
    "handler greet enable",
];

#[test]
fn a_greeting_goes_to_the_avatar_that_arrived() {
    // Scenario "A greeting" of "Handlers for avatars that come and go".
    let mut bot = watching(&[john_id()], &GREET);
    lists(&mut bot, &[john_id(), jane_id()]);
    assert_eq!(sent(&mut bot), [(jane_id(), "Welcome".to_string())]);
    assert_eq!(acted(&mut bot), ["greet on avatar:arrived"]);
    lists(&mut bot, &[jane_id()]);
    assert_eq!(sent(&mut bot), [], "a leaving is no arrival");
}

#[test]
fn the_events_agree_with_the_list() {
    // Scenario "As the list has it".
    let lines = [
        "handler in event avatar:arrived",
        "handler in filter add $ev.avatar in $nearby.avatars",
        "handler in action im $ev.avatar in",
        "handler in enable",
        "handler out event avatar:left",
        "handler out filter add $ev.avatar not in $nearby.avatars",
        "handler out action im $ev.avatar out",
        "handler out enable",
    ];
    let mut bot = watching(&[], &lines);
    lists(&mut bot, &[jane_id()]);
    assert_eq!(sent(&mut bot), [(jane_id(), "in".to_string())]);
    lists(&mut bot, &[]);
    assert_eq!(sent(&mut bot), [(jane_id(), "out".to_string())]);
    assert_eq!(failures(&mut bot), [] as [String; 0]);
}

#[test]
fn a_crowd_reaches_the_rate_limit() {
    // Scenario "A crowd": 60 avatars in one look.
    let mut bot = watching(&[], &GREET);
    let crowd: Vec<Uuid> = (1..=60).map(Uuid::from_u128).collect();
    lists(&mut bot, &crowd);
    let greeted = sent(&mut bot);
    assert_eq!(greeted.len(), 50);
    assert!(greeted.iter().all(|(_, text)| text == "Welcome"));
    let lines = bot.take_handler_lines();
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("handler greet: disabled by its rate limit of 50 in 1m")),
        "{lines:?}"
    );
    assert!(ok(&mut bot, "handler\tlist").contains("disabled by its rate limit"));
}

#[test]
fn an_avatar_a_handler_invited_is_greeted() {
    // Scenario "An avatar a handler invited" of "What an action causes".
    let mut lines = vec![
        "handler lift event im:avatar",
        "handler lift action sendtp $ev.sender",
        "handler lift enable",
    ];
    lines.extend(GREET);
    let mut bot = watching(&[], &lines);
    hear(&mut bot, janes("lift me"));
    assert!(asked(&mut bot)
        .iter()
        .any(|call| matches!(call, Call::OfferTp(to, _) if *to == jane_id())));
    assert_eq!(acted(&mut bot), ["lift on im:avatar"]);
    // She accepts, and arrives.
    lists(&mut bot, &[jane_id()]);
    assert_eq!(sent(&mut bot), [(jane_id(), "Welcome".to_string())]);
    assert_eq!(acted(&mut bot), ["greet on avatar:arrived"]);
}

#[test]
fn the_first_list_after_a_region_entered_is_handed_to_nobody() {
    let mut bot = watching(&[jane_id()], &GREET);
    hear(&mut bot, SessionEvent::RegionLeft { worn: Vec::new() });
    hear(&mut bot, SessionEvent::RegionEntered("Home".to_string()));
    asked(&mut bot);
    lists(&mut bot, &[john_id(), ann()]);
    assert_eq!(sent(&mut bot), []);
    assert_eq!(acted(&mut bot), [] as [String; 0]);
    lists(&mut bot, &[jane_id(), john_id(), ann()]);
    assert_eq!(sent(&mut bot), [(jane_id(), "Welcome".to_string())]);
}
