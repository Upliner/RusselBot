//! `$nearby.objects` driven through a bot with the handlers of
//! `russel_handlers::all` on a stand-in for the simulator: the object scan
//! a handler starts, the properties it asks for, the nearest box touched,
//! a list within a distance, `distance` of an object that speaks, RLV's
//! vision limit, and a teleport in the action.

use super::movement::{teleport, teleported, HERE};
use super::{handling, jane_id, janes};
use russel_core::bot::testing::{asked, collar, hear, pass, says};
use russel_core::bot::Bot;
use russel_core::commands::testing::Call;
use russel_core::config::testing::rlv_on;
use russel_core::scan::Sighting;
use russel_protocol::session::{self, Placement, SessionEvent, Thing};
use russel_protocol::udp::messages::Properties;
use std::time::{Duration, Instant};
use uuid::Uuid;

fn id(n: u8) -> Uuid {
    Uuid::from_bytes([n; 16])
}

/// Two boxes named `Radio box`, 4 and 12 metres away; the further has the
/// lower UUID.
fn near_box() -> Uuid {
    id(0x72)
}

fn far_box() -> Uuid {
    id(0x71)
}

/// A bench 5 metres away.
fn bench() -> Uuid {
    id(0xBE)
}

/// Jane Doe's prim `object`, of the local id `local`, this far from the
/// avatar, named where `name` is given.
fn seen(object: Uuid, local: u32, distance: f32, name: Option<&str>) -> Sighting {
    Sighting {
        object,
        local_id: local,
        distance,
        position: [0.0; 3],
        flags: 0,
        attachment: false,
        child: false,
        parent: None,
        properties: name.map(|name| Properties {
            object,
            owner: jane_id(),
            group: Uuid::nil(),
            name: name.to_string(),
            description: String::new(),
        }),
    }
}

/// The two boxes and the bench, named or not yet.
fn boxes(named: bool) -> Vec<Sighting> {
    let name = |name| named.then_some(name);
    vec![
        seen(far_box(), 1, 12.0, name("Radio box")),
        seen(near_box(), 2, 4.0, name("Radio box")),
        seen(bench(), 3, 5.0, name("Bench")),
    ]
}

/// The handlers of the tests, each for a message of Jane's with its name:
/// `radio` touches the nearest box, `quick` answers where `find_quick()`
/// finds none, `count` and `far` answer with how many are within the
/// scan's distance and within 96 metres.
const RADIO: &str = "\
handler radio event im:avatar
handler radio filter add $ev.text == radio
handler radio action touch ${nearby.objects.find(name, \"Radio box\")}
handler radio enable
handler quick event im:avatar
handler quick filter add $ev.text == quick
handler quick filter add ${nearby.objects.find_quick(name, \"Radio box\")} is null
handler quick action im $ev.sender none
handler quick enable
handler count event im:avatar
handler count filter add $ev.text == count
handler count action im $ev.sender ${nearby.objects.count().into<string>()}
handler count enable
handler far event im:avatar
handler far filter add $ev.text == far
handler far action im $ev.sender ${nearby.objects.scan(96).count().into<string>()}
handler far enable
";

/// A bot with RLV on, with the handlers of `RADIO` and these lines, on a
/// stand-in whose simulator has described the two boxes and the bench
/// without their names, and whose surroundings settle 3 seconds from
/// `now`.
fn around(now: Instant, more: &str) -> Bot {
    let mut bot = handling(rlv_on(), &format!("{RADIO}{more}"));
    let grid = bot.grid_mut();
    grid.sightings = boxes(false);
    grid.settled_at = Some(now + session::SCAN_QUIET);
    bot.take_handler_lines();
    asked(&mut bot);
    bot
}

/// The texts sent to Jane since the last look, and what else the
/// stand-in was asked.
fn split(calls: Vec<Call>) -> (Vec<String>, Vec<Call>) {
    let mut texts = Vec::new();
    let mut rest = Vec::new();
    for call in calls {
        match call {
            Call::Im(to, text) | Call::AutoIm(to, text) if to == jane_id() => texts.push(text),
            other => rest.push(other),
        }
    }
    (texts, rest)
}

#[test]
fn the_nearest_box_is_touched_once_the_scan_has_settled() {
    let now = Instant::now();
    let mut bot = around(now, "");
    // `find_quick()` starts nothing, and finds nothing yet: scenario "The
    // objects nearby not looked up for" of "Finding without a lookup".
    hear(&mut bot, janes("quick"));
    assert_eq!(split(asked(&mut bot)), (vec!["none".to_string()], vec![]));
    // The first `radio` starts the scan and asks for the properties.
    hear(&mut bot, janes("radio"));
    assert_eq!(asked(&mut bot), [Call::Reach(None), Call::Properties(vec![1, 2, 3])]);
    // The simulator names them; the surroundings have not settled.
    bot.grid_mut().sightings = boxes(true);
    pass(&mut bot, now + Duration::from_secs(1));
    assert_eq!(asked(&mut bot), []);
    pass(&mut bot, now + session::SCAN_QUIET);
    assert_eq!(asked(&mut bot), [Call::Touch(near_box())], "the nearer box");
    // A second message asks nothing, and touches at once.
    hear(&mut bot, janes("radio"));
    assert_eq!(asked(&mut bot), [Call::Touch(near_box())]);
    // `find_quick()` finds the box now.
    hear(&mut bot, janes("quick"));
    assert_eq!(asked(&mut bot), []);
    hear(&mut bot, janes("count"));
    assert_eq!(split(asked(&mut bot)), (vec!["3".to_string()], vec![]));
}

#[test]
fn a_list_further_than_the_scan_raises_it_once() {
    let now = Instant::now();
    let mut bot = around(now, "");
    let mut sightings = boxes(true);
    sightings.push(seen(id(0x5F), 4, 80.0, Some("Sign")));
    bot.grid_mut().sightings = sightings;
    bot.grid_mut().settled_at = None;
    hear(&mut bot, janes("far"));
    let (texts, calls) = split(asked(&mut bot));
    assert_eq!(calls, [Call::Reach(None), Call::Reach(Some(96.0))]);
    assert_eq!(texts, ["4"]);
    hear(&mut bot, janes("far"));
    assert_eq!(split(asked(&mut bot)), (vec!["4".to_string()], vec![]), "raised once");
    // The region's list reaches as far now.
    hear(&mut bot, janes("count"));
    let (texts, _) = split(asked(&mut bot));
    assert_eq!(texts, ["4"]);
}

#[test]
fn the_distance_of_an_object_that_speaks() {
    let now = Instant::now();
    let near = "\
handler near event im:object
handler near filter add $ev.sender.distance < 10
handler near action im 1a1a1a1a-1a1a-1a1a-1a1a-1a1a1a1a1a1a near
handler near enable
";
    let mut bot = around(now, near);
    bot.grid_mut().settled_at = None;
    bot.grid_mut().things = vec![(
        bench(),
        Thing {
            placement: Placement::InWorld,
            prims: Vec::new(),
            distance: Some(5.0),
        },
    )];
    let speaks = |object: Uuid| {
        SessionEvent::InstantMessage(session::Message {
            kind: "object".to_string(),
            source: session::Source::Object {
                id: Some(object),
                name: "Thing".to_string(),
                owner: jane_id(),
                group_owned: false,
            },
            sent_at: None,
            text: "hello".to_string(),
        })
    };
    hear(&mut bot, speaks(bench()));
    pass(&mut bot, now);
    let (texts, _) = split(asked(&mut bot));
    assert_eq!(texts, ["near"]);
    bot.take_handler_lines();
    // An object the simulator has not described: the surroundings have
    // settled without it.
    hear(&mut bot, speaks(id(0xEE)));
    pass(&mut bot, now + Duration::from_secs(1));
    let (texts, _) = split(asked(&mut bot));
    assert_eq!(texts, [] as [String; 0]);
    let lines = bot.take_handler_lines();
    assert!(
        lines.iter().any(|line| line
            == "handler near: lookup of `$ev.sender.distance` failed: the simulator has described no such object \
                within the distance of the object scan"),
        "{lines:?}"
    );
}

#[test]
fn the_vision_limit_cuts_the_list() {
    let now = Instant::now();
    let mut bot = around(now, "");
    bot.grid_mut().sightings = boxes(true);
    bot.grid_mut().settled_at = None;
    says(&mut bot, &collar(), "@camdrawmax:10=n");
    pass(&mut bot, now);
    asked(&mut bot);
    hear(&mut bot, janes("count"));
    let (texts, _) = split(asked(&mut bot));
    assert_eq!(texts, ["2"], "the box 12 metres away is beyond the limit");
    hear(&mut bot, janes("far"));
    let (texts, calls) = split(asked(&mut bot));
    assert_eq!(texts, ["2"]);
    assert!(!calls.contains(&Call::Reach(Some(96.0))), "{calls:?}");
}

#[test]
fn the_list_is_looked_up_again_after_a_teleport_in_the_action() {
    let now = Instant::now();
    let hop = "\
handler hop event im:avatar
handler hop filter add $ev.text == hop
handler hop filter add $nearby.objects is not empty
handler hop action \"\ntp 128 128 25 Welcome\ntouch ${nearby.objects.find(name, Bell)}\n\"
handler hop enable
";
    let mut bot = around(now, hop);
    let mut sightings = boxes(true);
    sightings.push(seen(id(0xB2), 9, 6.0, Some("Bell")));
    bot.grid_mut().sightings = sightings;
    bot.grid_mut().settled_at = None;
    hear(&mut bot, janes("hop"));
    let calls = asked(&mut bot);
    assert_eq!(calls, [Call::Reach(None), teleport("Welcome", HERE)]);
    // In Welcome the simulator describes a bell of its own.
    let bell = id(0xB1);
    bot.grid_mut().sightings = vec![seen(bell, 1, 2.0, Some("Bell"))];
    teleported(&mut bot, "Welcome");
    pass(&mut bot, now + Duration::from_millis(250));
    let calls = asked(&mut bot);
    assert!(calls.contains(&Call::Reach(None)), "looked up again: {calls:?}");
    assert_eq!(calls.last(), Some(&Call::Touch(bell)), "{calls:?}");
}
