//! `give`: the avatar, then the item, then the checks and the offer; what
//! it answers, what it writes to the operator log, and what it refuses,
//! RLV's `share` among it.

use super::*;
use russel_protocol::inventory::{PERM_COPY, PERM_MODIFY, PERM_TRANSFER};

/// An item whose owner may do what `mask` says.
fn masked(name: &str, asset_type: i32, flags: u32, mask: Option<u32>) -> Item {
    Item {
        owner_mask: mask,
        ..item(name, asset_type, flags)
    }
}

fn rules() -> Item {
    item("Rules", ASSET_NOTECARD, 0)
}

/// An object the avatar may modify and transfer and may not copy.
fn no_copy_hat() -> Item {
    masked("Hat", ASSET_OBJECT, 2, Some(PERM_MODIFY | PERM_TRANSFER))
}

/// An object the avatar may only keep.
fn kept_collar() -> Item {
    masked("Collar", ASSET_OBJECT, 0, Some(0x0008_0000))
}

fn give(to: &str, item: &str) -> Request {
    Request::Give {
        to: to.to_string(),
        item: item.to_string(),
    }
}

impl Rig {
    /// A `give` to Jane Doe by her UUID, which needs no lookup, with its
    /// item's lookup answered with `found`.
    fn give_jane(&mut self, given: &str, found: &Item) -> Receiver<Response> {
        self.with_item(give(&jane().to_string(), given), found)
    }

    /// What was offered since the last call.
    fn offered(&mut self) -> Vec<(Uuid, Item)> {
        self.calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::Give(to, item) => Some((to, item)),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn by_name_and_path_the_avatar_first_then_the_item() {
    // Scenario "By name and path" of "Give command".
    let mut rig = Rig::new();
    take_log();
    let answer = rig.command(give("Jane Doe", "Notecards/Rules"));
    // The avatar is looked up before the inventory is asked anything.
    let query = rig.lookup("jane doe");
    assert!(rig.grid.jobs.is_empty());
    rig.found(query, &jane_found());
    let (id, what) = rig.job();
    assert_eq!(what, What::Find(path(&["Notecards", "Rules"])));
    not_answered(&answer);
    rig.answer(id, Ok(Outcome::Found(rules())));
    let text = format!("gave {} to Jane Doe <{}>", rules().show(), jane());
    assert_eq!(ok(&answer), Some(text.clone()));
    assert_eq!(rig.offered(), [(jane(), rules())]);
    assert_eq!(take_log(), [format!("control: {text}")]);
    // Nothing else is done: no movement, no manual mode.
    assert!(!rig.commands.take_manual());
    assert!(rig.commands.take_moves().is_empty());
    assert_eq!(rig.commands.next_deadline(), None);
}

#[test]
fn by_uuids_without_a_lookup_of_a_name() {
    // Scenario "By UUIDs".
    let mut rig = Rig::new();
    let answer = rig.command(give(&jane().to_string(), &rules().id.to_string()));
    let (id, what) = rig.job();
    assert_eq!(what, What::Find(Ref::Id(rules().id)));
    rig.answer(id, Ok(Outcome::Found(rules())));
    assert_eq!(ok(&answer), Some(format!("gave {} to {}", rules().show(), jane())));
    // No `Find` among the calls: only the offer.
    assert_eq!(rig.calls(), [Call::Give(jane(), rules())]);
}

#[test]
fn a_link_gives_the_item_it_points_to() {
    // Scenario "Through a link": the worker follows the link and answers
    // with its item, which is what is offered.
    let mut rig = Rig::new();
    let answer = rig.command(give(&jane().to_string(), "Outfits/Work/Radio"));
    let (id, what) = rig.job();
    assert_eq!(what, What::Find(path(&["Outfits", "Work", "Radio"])));
    rig.answer(id, Ok(Outcome::Found(radio())));
    assert!(ok(&answer).unwrap().starts_with(&format!("gave {}", radio().show())));
    assert_eq!(rig.offered(), [(jane(), radio())]);
}

#[test]
fn an_unknown_avatar_asks_the_inventory_nothing() {
    // Scenario "Unknown avatar", however the search ends.
    refused_by_the_search(|| give("Nobody Here", "Notecards/Rules"), "give");
}

#[test]
fn what_the_inventory_does_not_find_is_the_error() {
    // Scenarios "Item not found" and "A folder": the worker's reason, as
    // for every command that names an item.
    let mut rig = Rig::new();
    for (given, reason) in [
        ("Notecards/Nowhere", "no item named \"Nowhere\" was found in \"Notecards\""),
        ("Objects", "no item named \"Objects\" was found in My Inventory"),
    ] {
        take_refusals();
        let answer = rig.command(give(&jane().to_string(), given));
        let (id, _) = rig.job();
        rig.answer(id, Err(Failed::Reason(reason.to_string())));
        assert_eq!(error(&answer), reason);
        assert_eq!(take_refusals(), [format!("control: give refused: {reason}")]);
    }
    assert_eq!(rig.calls(), []);
}

#[test]
fn an_item_the_avatar_may_not_transfer_is_refused() {
    // Scenario "No transfer", and the log of "Reading the log after a give".
    let mut rig = Rig::new();
    take_refusals();
    let reason = error(&rig.give_jane("Objects/Collar", &kept_collar()));
    assert_eq!(
        reason,
        format!("{} cannot be transferred: the avatar may not give it away", kept_collar().show())
    );
    assert!(reason.contains("\"Collar\""));
    assert_eq!(take_refusals(), [format!("control: give refused: {reason}")]);
    // Copy alone does not let it go either.
    let copy_only = masked("Copy", ASSET_NOTECARD, 0, Some(PERM_COPY | PERM_MODIFY));
    assert!(error(&rig.give_jane("Notecards/Copy", &copy_only)).contains("cannot be transferred"));
    assert_eq!(rig.calls(), []);
}

#[test]
fn an_attached_object_is_refused_and_stays_attached() {
    // Scenario "Attached".
    let mut rig = Rig::new();
    rig.grid.attached = vec![(radio().id, 5)];
    let reason = error(&rig.give_jane("Objects/Radio", &radio()));
    assert_eq!(
        reason,
        format!("{} is attached to Left Hand; detach it before giving it", radio().show())
    );
    assert_eq!(rig.calls(), []);
    // Once it is off, it is given.
    rig.grid.attached.clear();
    assert!(ok(&rig.give_jane("Objects/Radio", &radio())).is_some());
    assert_eq!(rig.offered(), [(jane(), radio())]);
}

#[test]
fn the_avatar_cannot_give_to_itself() {
    // Scenario "To itself": refused before anything else is looked at.
    let mut rig = Rig::new();
    let own = rig.grid.own;
    rig.grid.attached = vec![(kept_collar().id, 9)];
    let answer = rig.with_item(give(&own.to_string(), "Objects/Collar"), &kept_collar());
    assert_eq!(error(&answer), "the avatar cannot give to itself");
    assert_eq!(rig.calls(), []);
}

#[test]
fn without_the_owners_permissions_the_grid_decides() {
    // Scenario "Description without permissions".
    let mut rig = Rig::new();
    let odd = masked("Odd", ASSET_OBJECT, 0, None);
    let text = ok(&rig.give_jane("Objects/Odd", &odd)).unwrap();
    assert_eq!(text, format!("gave {} to {}", odd.show(), jane()));
    assert_eq!(rig.offered(), [(jane(), odd)]);
}

#[test]
fn a_no_copy_item_is_given_and_the_answer_says_it_has_left() {
    // Scenarios "No copy" and "Copyable", and the log of "Reading the log
    // after a give".
    let mut rig = Rig::new();
    take_log();
    let text = ok(&rig.give_jane("Objects/Hat", &no_copy_hat())).unwrap();
    assert_eq!(
        text,
        format!(
            "gave {} to {}; \"Hat\" cannot be copied and has left the avatar's inventory",
            no_copy_hat().show(),
            jane()
        )
    );
    assert_eq!(take_log(), [format!("control: {text}")]);
    assert_eq!(rig.offered(), [(jane(), no_copy_hat())]);
    let text = ok(&rig.give_jane("Notecards/Rules", &rules())).unwrap();
    assert!(!text.contains("copied") && !text.contains("left"), "{text}");
}

#[test]
fn between_logins_nothing_is_offered() {
    // Scenario "Between logins": refused where the item is asked for,
    // and where the offer would go out.
    let mut rig = Rig::new();
    rig.grid.offline = true;
    let answer = rig.command(give(&jane().to_string(), "Notecards/Rules"));
    assert_eq!(error(&answer), NOT_CONNECTED);
    assert!(rig.grid.jobs.is_empty());
    rig.grid.offline = false;
    let answer = rig.command(give(&jane().to_string(), "Notecards/Rules"));
    let (id, _) = rig.job();
    rig.grid.offline = true;
    rig.answer(id, Ok(Outcome::Found(rules())));
    assert_eq!(error(&answer), NOT_CONNECTED);
    assert_eq!(rig.calls(), []);
}

#[test]
fn a_give_leaves_a_seated_avatar_where_it_is() {
    // Scenario "While holding a place": nothing stands the avatar up or
    // counts as a movement.
    let mut rig = Rig::new();
    rig.grid.sitting = Sitting::Object;
    assert!(ok(&rig.give_jane("Notecards/Rules", &rules())).is_some());
    assert_eq!(rig.calls(), [Call::Give(jane(), rules())]);
    assert!(!rig.commands.take_manual());
    assert!(rig.commands.take_moves().is_empty());
}

#[test]
fn two_gives_are_each_answered_with_their_own_item() {
    let mut rig = Rig::new();
    let first = rig.command(give(&jane().to_string(), "Notecards/Rules"));
    let second = rig.command(give(&jane().to_string(), "Objects/Hat"));
    let jobs = std::mem::take(&mut rig.grid.jobs);
    let [(one, _, _), (two, _, _)] = jobs[..] else {
        panic!("two jobs");
    };
    rig.answer(two, Ok(Outcome::Found(no_copy_hat())));
    rig.answer(one, Ok(Outcome::Found(rules())));
    assert!(ok(&first).unwrap().contains("\"Rules\""));
    assert!(ok(&second).unwrap().contains("\"Hat\""));
    assert_eq!(rig.offered(), [(jane(), no_copy_hat()), (jane(), rules())]);
}

// ------------------------------------------------------------------ RLV

#[test]
fn share_refuses_a_give_and_sends_nothing() {
    // Scenario "No giving" of "Giving inventory".
    let mut rig = Rig::new();
    rig.hold(&["share"]);
    take_refusals();
    let reason = held_back(&rig.give_jane("Notecards/Rules", &rules()), "share");
    assert!(reason.contains(&format!("Collar <{}>", collar())), "{reason}");
    assert_eq!(take_refusals(), [format!("control: give refused: {reason}")]);
    assert_eq!(rig.calls(), []);
}

#[test]
fn an_exception_of_share_lets_its_avatar_through() {
    // Scenario "Exception".
    let mut rig = Rig::new();
    let excepted = format!("share:{}", jane());
    rig.hold(&["share", &excepted]);
    assert!(ok(&rig.give_jane("Notecards/Rules", &rules())).is_some());
    let answer = rig.with_item(give(&john().to_string(), "Notecards/Rules"), &rules());
    held_back(&answer, "share");
    assert_eq!(rig.offered(), [(jane(), rules())]);
}

#[test]
fn other_reasons_come_before_share() {
    // Scenario "Other reasons come first": the item is looked for, and
    // what is wrong with it is said, before the restriction is.
    let mut rig = Rig::new();
    rig.hold(&["share"]);
    let answer = rig.command(give(&jane().to_string(), "Notecards/Nowhere"));
    let (id, _) = rig.job();
    let reason = "no item named \"Nowhere\" was found in \"Notecards\"";
    rig.answer(id, Err(Failed::Reason(reason.to_string())));
    assert_eq!(error(&answer), reason);
    assert!(error(&rig.give_jane("Objects/Collar", &kept_collar())).contains("cannot be transferred"));
    let own = rig.grid.own;
    let answer = rig.with_item(give(&own.to_string(), "Notecards/Rules"), &rules());
    assert_eq!(error(&answer), "the avatar cannot give to itself");
    assert_eq!(rig.calls(), []);
}

#[test]
fn the_override_gives_whatever_share_says() {
    // Scenario "Override": the exempt command.
    let mut rig = Rig::new();
    rig.hold(&["share", "share_sec"]);
    let answer = rig.exempt(give(&jane().to_string(), "Notecards/Rules"));
    let (id, _) = rig.job();
    rig.answer(id, Ok(Outcome::Found(rules())));
    assert!(ok(&answer).is_some());
    assert_eq!(rig.offered(), [(jane(), rules())]);
    // And without RLV, nothing is in force.
    rig.grid.rlv_off = true;
    assert!(ok(&rig.give_jane("Notecards/Rules", &rules())).is_some());
}

#[test]
fn a_handler_is_told_the_short_refusal() {
    // A handler's `give` is refused as its other commands are.
    let mut rig = Rig::new();
    rig.hold(&["share"]);
    let (reply, answer) = mpsc::channel();
    let request = give(&jane().to_string(), "Notecards/Rules");
    rig.commands.handle_from(HELD, request, reply, Some(&mut rig.grid), rig.now);
    let (id, _) = rig.job();
    rig.answer(id, Ok(Outcome::Found(rules())));
    let reason = error(&answer);
    assert!(reason.contains("share") && !reason.contains("override"), "{reason}");
    assert_eq!(rig.calls(), []);
}
