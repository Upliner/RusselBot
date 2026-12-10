//! Handlers for `attachments_restored`: the event in the `handler`
//! command, the fields a filter reads, and the event of the login handed
//! to a handler enabled after it fired.

use super::*;

fn hud() -> Uuid {
    Uuid::from_bytes([0x64; 16])
}

fn collar() -> Uuid {
    Uuid::from_bytes([0xc0; 16])
}

fn restored(missing: &[Uuid], compared: bool) -> Event {
    Event::AttachmentsRestored(events::AttachmentsRestored {
        time: 1_700_000_000,
        missing: missing.to_vec(),
        compared,
    })
}

#[test]
fn attachments_restored_is_for_the_handler_command() {
    // Scenarios "Attachments restored is for the handler command" and
    // "Nothing below attachments restored" of "Event names".
    let mut rig = Rig::new();
    assert_eq!(
        rig.ok("hud event attachments_restored"),
        "handler hud: made, disabled, for attachments_restored"
    );
    let reason = rig.err("x event attachments_restored:done");
    assert_eq!(
        reason,
        format!("`attachments_restored:done` is no event; the events are {}", events::event_names())
    );
    assert!(reason.contains("`attachments_restored`"), "{reason}");
    // The family `attachment` does not stand for it.
    rig.set(&["worn event attachment", "worn action say $ev.type", "worn enable"]);
    rig.fire(&restored(&[], true));
    assert_eq!(rig.spoken(), []);
}

#[test]
fn a_filter_reads_what_is_missing_and_whether_it_was_compared() {
    // Scenario "The fields" of "Attachments restored event".
    let mut rig = Rig::new();
    rig.set(&[
        "hud event attachments_restored",
        "hud filter add $ev.compared == true",
        &format!("hud filter add $ev.missing not contains {}", hud()),
        "hud action say $\"missing ${ev.missing.count()}\"",
    ]);
    rig.ok("hud enable");
    rig.fire(&restored(&[collar()], true));
    assert_eq!(rig.spoken(), [("hud".to_string(), 0, 1, "missing 1".to_string())]);
    rig.fire(&restored(&[hud()], true));
    rig.fire(&restored(&[], false));
    assert_eq!(rig.spoken(), []);
    // Nothing says whose doing it was.
    rig.set(&[
        "by event attachments_restored",
        "by filter add $ev.by == operator",
        "by action say $ev.type",
    ]);
    let reason = rig.err("by enable");
    assert!(reason.contains("`by`"), "{reason}");
}

impl Rig {
    /// The bot fires `attachments_restored` for this login, and keeps it
    /// for the handlers enabled after it.
    fn outfit_complete(&mut self, missing: &[Uuid], compared: bool) {
        let event = restored(missing, compared);
        let Event::AttachmentsRestored(kept) = &event else { unreachable!() };
        self.sight.restored = Some(kept.clone());
        self.fire(&event);
    }

    /// `handler <name> enable`, and the step the bot asks the handlers
    /// for right after it.
    fn enable(&mut self, name: &str) {
        assert_eq!(self.ok(&format!("{name} enable")), format!("handler {name}: enabled"));
        self.carry_out();
    }
}

fn says(handler: &str, text: &str) -> (String, i32, u8, String) {
    (handler.to_string(), 0, 1, text.to_string())
}

#[test]
fn a_handler_enabled_before_the_event_is_handed_it_when_it_fires() {
    // Scenarios "Enabled before the login" and "Enabled before it fired".
    let mut rig = Rig::new();
    rig.set(&["early event attachments_restored", "early action say outfit complete"]);
    rig.enable("early");
    assert_eq!(rig.spoken(), []);
    rig.now += Duration::from_secs(8);
    rig.outfit_complete(&[], true);
    assert_eq!(rig.spoken(), [says("early", "outfit complete")]);
    rig.carry_out();
    assert_eq!(rig.spoken(), []);
    // Enabled, and the event fires before the handlers are next asked
    // for a step: handed it once all the same.
    let mut rig = Rig::new();
    rig.set(&["early event attachments_restored", "early action say outfit complete"]);
    rig.ok("early enable");
    rig.outfit_complete(&[], true);
    rig.carry_out();
    assert_eq!(rig.spoken(), [says("early", "outfit complete")]);
}

#[test]
fn a_handler_enabled_after_the_event_is_handed_it_at_each_enabling() {
    // Scenarios "Enabled after it fired" and "Enabled again".
    let mut rig = Rig::new();
    rig.set(&["early event attachments_restored", "early action say early"]);
    rig.enable("early");
    rig.outfit_complete(&[], false);
    assert_eq!(rig.spoken(), [says("early", "early")]);
    rig.now += Duration::from_secs(300);
    rig.set(&[
        "late event attachments_restored",
        "late filter add $ev.compared == false",
        "late action say $\"outfit complete ${ev.missing.count()}\"",
    ]);
    rig.enable("late");
    assert_eq!(rig.spoken(), [says("late", "outfit complete 0")]);
    rig.carry_out();
    assert_eq!(rig.spoken(), []);
    rig.ok("late disable");
    rig.enable("late");
    assert_eq!(rig.spoken(), [says("late", "outfit complete 0")]);
    // A handler for another event is handed nothing at its enabling.
    rig.set(&["other event attachment", "other action say other"]);
    rig.enable("other");
    assert_eq!(rig.spoken(), []);
}

#[test]
fn a_late_enabling_goes_through_the_filter() {
    // Scenario "A filter on what is missing".
    let mut rig = Rig::new();
    rig.set(&[
        "hud event attachments_restored",
        &format!("hud filter add $ev.missing not contains {}", hud()),
        "hud action say pressed",
    ]);
    rig.enable("hud");
    rig.outfit_complete(&[hud()], true);
    rig.ok("hud disable");
    rig.enable("hud");
    assert_eq!(rig.spoken(), []);
}

#[test]
fn a_new_login_hands_nothing_until_its_own_event() {
    // Scenario "A new login".
    let mut rig = Rig::new();
    rig.set(&[
        "late event attachments_restored",
        "late action say $\"missing ${ev.missing.count()}\"",
    ]);
    rig.outfit_complete(&[], true);
    // The session is lost: the bot forgets the event.
    rig.sight.restored = None;
    rig.enable("late");
    assert_eq!(rig.spoken(), []);
    rig.outfit_complete(&[collar()], true);
    assert_eq!(rig.spoken(), [says("late", "missing 1")]);
}
