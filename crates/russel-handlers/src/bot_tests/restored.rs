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
