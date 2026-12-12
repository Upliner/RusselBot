//! `attachments_restored` through a bot with the handlers of
//! `russel_handlers::all` on a stand-in for the simulator: a handler for
//! it, made in the startup script's head, presses a button of a HUD that
//! the bot restores.

use super::handling;
use super::movement::arrive;
use super::timer::quiet;
use russel_core::bot::testing::{asked, attachments_due, hear_at, inventory_answered, ok, pass};
use russel_core::commands::testing::Call;
use russel_core::commands::RESTORE_DELAY;
use russel_protocol::inventory::{self, Item, Outcome};
use russel_protocol::session::{Placement, SessionEvent, Thing};
use russel_protocol::surroundings::Sighting;
use russel_protocol::udp::messages::Properties;
use std::time::{Duration, Instant};
use uuid::Uuid;

fn hud_item() -> Item {
    Item {
        id: Uuid::from_bytes([0x64; 16]),
        name: "Player".to_string(),
        asset_type: inventory::ASSET_OBJECT,
        inv_type: inventory::ASSET_OBJECT,
        ..Item::default()
    }
}

/// The HUD's root prim, `Player`, and its child prim `Play`.
fn root() -> Uuid {
    Uuid::from_bytes([40; 16])
}

fn play() -> Uuid {
    Uuid::from_bytes([41; 16])
}

#[test]
fn a_handler_for_attachments_restored_presses_a_button_of_a_restored_hud() {
    // Scenario "Enabled before the login" of "Handlers for attachments
    // restored", with "A dropped object is restored" of "When the outfit
    // is complete".
    let script = format!(
        "handler hud event attachments_restored\n\
         handler hud action touch {} --prim Play\n\
         handler hud enable\n",
        hud_item().id
    );
    let mut bot = handling(quiet(), &script);
    bot.grid_mut().outfit = true;
    arrive(&mut bot, "Target");
    let entered = Instant::now();
    asked(&mut bot);
    // The folder, read at the region entry, lists the HUD, which the
    // simulator does not bring.
    attachments_due(&mut bot, entered);
    let jobs = std::mem::take(&mut bot.grid_mut().jobs);
    let [(job, _, inventory::What::OutfitObjects)] = &jobs[..] else {
        panic!("expected the Current Outfit folder asked for, got {jobs:?}")
    };
    inventory_answered(&mut bot, *job, Ok(Outcome::Items(vec![hud_item()])));
    pass(&mut bot, entered);
    assert_eq!(asked(&mut bot), []);
    // Twenty seconds later the bot restores it.
    let compared = entered + RESTORE_DELAY;
    attachments_due(&mut bot, compared);
    pass(&mut bot, compared);
    assert_eq!(asked(&mut bot), [Call::Attach(hud_item(), 0)]);
    // The simulator shows it, with its prims named.
    let grid = bot.grid_mut();
    for (prim, other) in [(root(), play()), (play(), root())] {
        let thing = Thing {
            placement: Placement::Hud,
            prims: vec![prim, other],
            distance: Some(0.0),
        };
        grid.things.push((prim, thing));
    }
    let own = grid.own;
    grid.sightings = [(root(), 40, "Player"), (play(), 41, "Play")]
        .map(|(object, local_id, name)| Sighting {
            object,
            local_id,
            distance: 0.0,
            position: [0.0; 3],
            flags: 0,
            attachment: true,
            child: object == play(),
            parent: Some(if object == play() { root() } else { own }),
            properties: Some(Properties {
                object,
                owner: own,
                group: Uuid::nil(),
                name: name.to_string(),
                description: String::new(),
            }),
        })
        .to_vec();
    grid.worn = vec![(root(), hud_item().id)];
    grid.attached.push((hud_item().id, 35));
    let shown = compared + Duration::from_secs(1);
    hear_at(
        &mut bot,
        SessionEvent::Attached {
            item: hud_item().id,
            point: 35,
        },
        shown,
    );
    pass(&mut bot, shown);
    assert_eq!(asked(&mut bot), [Call::Touch(play())]);
    assert!(bot
        .take_handler_lines()
        .contains(&"handler hud: acting on attachments_restored".to_string()));
    // Scenario "Enabled after it fired": a handler enabled later is
    // handed the event at the bot's next step, and `hud` acts no more.
    let later = shown + Duration::from_secs(300);
    for line in [
        "late\tevent\tattachments_restored",
        "late\taction\ttouch\t{hud}\t--prim\tPlay",
        "late\tenable",
    ] {
        ok(&mut bot, &format!("handler\t{}", line.replace("{hud}", &hud_item().id.to_string())));
    }
    pass(&mut bot, later);
    assert_eq!(asked(&mut bot), [Call::Touch(play())]);
    let lines = bot.take_handler_lines();
    assert!(
        lines.contains(&"handler late: acting on attachments_restored".to_string()),
        "{lines:?}"
    );
    assert!(!lines.iter().any(|line| line.starts_with("handler hud: acting")), "{lines:?}");
}

/// The example of the change that brought `with` blocks: a startup
/// script that writes two handlers with them, the second of which
/// presses the buttons of a HUD once the outfit is complete.
const WITH_EXAMPLE: &str = "with handler
    with imding
    .. event im
    .. action ding bell.ogg local web
    .. enable
    end with
    with sttc
    .. event attachments_restored
    .. action
        sleep 3s
        with touch 1b85a31d-7074-3b45-93c4-791145313286 --prim
        with \"Eyes buttons\" --face
        .. 7
        sleep 1s
        .. 7
        sleep 1s
        .. 4
        sleep 1s
        .. 4
        sleep 1s
        . staticposeF --face 4
        sleep 1s
        . staticposeG --face 2
        sleep 1s
        . BTN_Free
        sleep 1s
        . BTN_Free
      end action # all statement blocks close automatically at the end of the handler or script
      # so \"end action\" is possible without \"end with\"
    .. enable
    end with
end with
";

#[test]
fn the_readme_gives_the_with_example() {
    let readme: &'static str = include_str!("../../../../README.md");
    assert!(readme.contains(&format!("```\n{WITH_EXAMPLE}```\n")), "README, \"With blocks\"");
}

#[test]
fn the_with_example_presses_the_buttons_of_the_hud_one_second_apart() {
    let item = Item {
        id: Uuid::parse_str("1b85a31d-7074-3b45-93c4-791145313286").unwrap(),
        name: "Eyes HUD".to_string(),
        asset_type: inventory::ASSET_OBJECT,
        inv_type: inventory::ASSET_OBJECT,
        ..Item::default()
    };
    let prims: Vec<(Uuid, u32, &str)> = [
        (50u8, "Eyes HUD"),
        (51, "Eyes buttons"),
        (52, "staticposeF"),
        (53, "staticposeG"),
        (54, "BTN_Free"),
    ]
    .iter()
    .map(|(byte, name)| (Uuid::from_bytes([*byte; 16]), u32::from(*byte), *name))
    .collect();
    let mut bot = handling(quiet(), WITH_EXAMPLE);
    bot.grid_mut().outfit = true;
    arrive(&mut bot, "Target");
    let entered = Instant::now();
    asked(&mut bot);
    attachments_due(&mut bot, entered);
    let jobs = std::mem::take(&mut bot.grid_mut().jobs);
    let [(job, _, inventory::What::OutfitObjects)] = &jobs[..] else {
        panic!("expected the Current Outfit folder asked for, got {jobs:?}")
    };
    inventory_answered(&mut bot, *job, Ok(Outcome::Items(vec![item.clone()])));
    pass(&mut bot, entered);
    let compared = entered + RESTORE_DELAY;
    attachments_due(&mut bot, compared);
    pass(&mut bot, compared);
    assert_eq!(asked(&mut bot), [Call::Attach(item.clone(), 0)]);
    let grid = bot.grid_mut();
    let ids: Vec<Uuid> = prims.iter().map(|(id, _, _)| *id).collect();
    for (id, _, _) in &prims {
        let mut order = vec![*id];
        order.extend(ids.iter().filter(|other| *other != id));
        let thing = Thing {
            placement: Placement::Hud,
            prims: order,
            distance: Some(0.0),
        };
        grid.things.push((*id, thing));
    }
    let own = grid.own;
    let root = ids[0];
    grid.sightings = prims
        .iter()
        .map(|(object, local_id, name)| Sighting {
            object: *object,
            local_id: *local_id,
            distance: 0.0,
            position: [0.0; 3],
            flags: 0,
            attachment: true,
            child: *object != root,
            parent: Some(if *object == root { own } else { root }),
            properties: Some(Properties {
                object: *object,
                owner: own,
                group: Uuid::nil(),
                name: name.to_string(),
                description: String::new(),
            }),
        })
        .collect();
    grid.worn = vec![(root, item.id)];
    grid.attached.push((item.id, 35));
    grid.clicks.clear();
    let shown = compared + Duration::from_secs(1);
    hear_at(&mut bot, SessionEvent::Attached { item: item.id, point: 35 }, shown);
    // Each touch comes a second after the one before, the first three
    // seconds after the event.
    let mut touched = Vec::new();
    for tenth in 0..=150 {
        let now = shown + Duration::from_millis(100 * tenth);
        pass(&mut bot, now);
        for call in asked(&mut bot) {
            if let Call::Touch(prim) = call {
                touched.push((tenth, prim));
            }
        }
    }
    let name = |prim: Uuid| prims.iter().find(|(id, _, _)| *id == prim).map(|(_, _, name)| *name).unwrap();
    let faces: Vec<i32> = bot.grid_mut().clicks.iter().map(|click| click.face).collect();
    let pressed: Vec<(&str, i32)> = touched.iter().map(|(_, prim)| name(*prim)).zip(faces).collect();
    assert_eq!(
        pressed,
        [
            ("Eyes buttons", 7),
            ("Eyes buttons", 7),
            ("Eyes buttons", 4),
            ("Eyes buttons", 4),
            ("staticposeF", 4),
            ("staticposeG", 2),
            ("BTN_Free", 0),
            ("BTN_Free", 0)
        ]
    );
    let times: Vec<u64> = touched.iter().map(|(tenth, _)| *tenth).collect();
    assert_eq!(times[0], 30, "{times:?}");
    assert!(times.windows(2).all(|pair| pair[1] - pair[0] == 10), "{times:?}");
    let lines = bot.take_handler_lines();
    assert!(
        lines.contains(&"handler sttc: acting on attachments_restored".to_string()),
        "{lines:?}"
    );
}
