//! The lists the bot keeps as lazy values, driven through a bot with the
//! handlers of `russel_handlers::all` on a stand-in for the simulator
//! that has not listed the avatar's groups yet: an invitation that a
//! handler waits to read until the grid lists them, the line of a list
//! that does not come, `quick()`, which does not wait, and the short
//! forms, which look none of the lists up.

use super::autoaccept::{fishers, invitation, lure, usual, Rig};
use super::requests::line;
use super::{answering, answers, janes};
use russel_core::bot::testing::{handler_lookups, hear_at, ok, pass};
use russel_core::commands::testing::Call;
use russel_core::config::testing::full;
use russel_core::events::Lookup;
use russel_core::groups::testing::{dancers, profile};
use russel_core::msglog::NAME_WAIT;
use std::time::{Duration, Instant};

/// A bot logged in on a stand-in whose grid has not listed the avatar's
/// groups, with the handler `clubs` for `request:group` with this test,
/// which accepts the invitation.
fn clubs(test: &str) -> Rig {
    let mut rig = Rig::rslbot(full());
    for text in [
        "handler clubs event request:group",
        &format!("handler clubs filter add {test}"),
        "handler clubs action accept $ev",
        "handler clubs enable",
    ] {
        ok(&mut rig.bot, &line(text));
    }
    rig.told();
    rig
}

impl Rig {
    /// Jane Doe's free invitation into `Dancers`, whose name the grid
    /// gives and whose inviter it finds: one of the usual groups.
    fn invited_into_dancers(&mut self, byte: u8) {
        self.invited(dancers(), invitation(byte), "Jane Doe", 0);
        let calls = self.calls();
        let query = calls.iter().find_map(|call| match call {
            Call::Find(query, _) => Some(*query),
            _ => None,
        });
        self.profile(profile(dancers(), "Dancers", 0, true));
        if let Some(query) = query {
            self.found(query, &[(super::autoaccept::jane(), "Jane Doe".to_string())]);
        }
    }

    /// Whether the avatar answered the invitation into `group` since the
    /// last look.
    fn joined(&mut self, group: uuid::Uuid) -> bool {
        self.calls()
            .iter()
            .any(|call| matches!(call, Call::Answer(into, _, true) if *into == group))
    }

    /// The lines of the operator log since the last look that tell of a
    /// lookup that failed or of an event turned away.
    fn failures(&mut self) -> Vec<String> {
        let failed = |line: &String| line.contains(": lookup of ") || line.contains(": turned away ");
        self.told().into_iter().filter(failed).collect()
    }
}

#[test]
fn an_invitation_is_acted_on_when_the_grid_lists_the_groups() {
    let mut rig = clubs("$ev.group not in $groups");
    rig.invited_into_fishers(1, 0, true);
    assert!(!rig.joined(fishers()), "it waits for the list");
    assert_eq!(handler_lookups(&rig.bot), [Lookup::Groups]);
    assert!(rig.calls().is_empty(), "nothing is asked of the grid for the list");
    rig.now += Duration::from_secs(1);
    rig.list(usual());
    assert!(rig.joined(fishers()));
    assert_eq!(rig.failures(), [] as [String; 0]);
}

#[test]
fn an_invitation_into_a_group_of_the_list_is_not_acted_on() {
    let mut rig = clubs("$ev.group not in $groups");
    rig.invited_into_dancers(1);
    assert_eq!(handler_lookups(&rig.bot), [Lookup::Groups]);
    rig.now += Duration::from_secs(1);
    rig.list(usual());
    assert!(!rig.joined(dancers()));
    assert_eq!(rig.failures(), [] as [String; 0]);
}

#[test]
fn a_list_that_does_not_come_in_time_writes_its_line() {
    let mut rig = clubs("$ev.group not in $groups");
    rig.invited_into_fishers(1, 0, true);
    let asked = rig.now;
    pass(&mut rig.bot, asked + NAME_WAIT - Duration::from_millis(1));
    assert_eq!(rig.failures(), [] as [String; 0]);
    rig.now = asked + NAME_WAIT;
    assert_eq!(
        rig.failures(),
        ["handler clubs: lookup of `$groups` failed: the grid did not answer within 5s"]
    );
    assert!(!rig.joined(fishers()));
    // A list that comes after that changes nothing for this invitation.
    rig.list(usual());
    assert!(!rig.joined(fishers()));
}

#[test]
fn quick_turns_the_invitation_away_at_once() {
    let mut rig = clubs("$ev.group not in $groups.quick()");
    rig.invited_into_fishers(1, 0, true);
    assert!(!rig.joined(fishers()));
    assert_eq!(handler_lookups(&rig.bot), [] as [Lookup; 0]);
    assert_eq!(rig.failures(), [] as [String; 0]);
    rig.list(usual());
    assert!(!rig.joined(fishers()), "decided as it arrived");
}

#[test]
fn the_short_forms_look_no_list_up() {
    // The handlers of `perms autoaccept`: a teleport offer and an
    // invitation before the grid has listed the groups, and before the
    // simulator has listed the avatars of the region.
    let mut rig = Rig::new();
    rig.bot.grid_mut().avatars_known = false;
    rig.allow("tp", &["Jane Doe"]);
    rig.allow("group", &["Jane Doe"]);
    rig.offer(super::autoaccept::jane(), "Jane Doe", lure(1));
    assert_eq!(rig.calls(), [Call::AcceptTp(lure(1))]);
    rig.invited_into_fishers(2, 0, true);
    assert!(rig.joined(fishers()));
    assert_eq!(handler_lookups(&rig.bot), [] as [Lookup; 0]);
    // `autoreply`.
    let mut bot = answering(full());
    bot.grid_mut().avatars_known = false;
    hear_at(&mut bot, janes("hi"), Instant::now());
    assert_eq!(answers(&mut bot).len(), 1);
    assert_eq!(handler_lookups(&bot), [] as [Lookup; 0]);
}

#[test]
fn the_readmes_kept_list_lines_are_what_the_bot_does() {
    let readme: &str = include_str!("../../../../README.md");
    let quotes = |line: &str| readme.contains(&format!("\n{line}\n"));
    for test in [
        "$ev.group not in $groups",
        "$ev.group not in $groups.quick()",
        "$groups.ready() == true",
    ] {
        let command = format!("handler clubs filter add {test}");
        assert!(quotes(&command), "the README does not quote: {command}");
        clubs(test);
    }
    // The line of a list that does not come, for `get()` and `must()`.
    for (test, said) in [
        (
            "$ev.group not in $groups",
            "handler clubs: lookup of `$groups` failed: the grid did not answer within 5s",
        ),
        (
            "$ev.group not in $groups.must()",
            "handler clubs: turned away request:group: `$groups.must()` is absent",
        ),
    ] {
        assert!(quotes(said), "the README does not quote: {said}");
        let mut rig = clubs(test);
        rig.invited_into_fishers(1, 0, true);
        rig.now += NAME_WAIT;
        assert_eq!(rig.failures(), [said]);
    }
    // `$groups.ready() == true` turns away what came before the list, and
    // lets through what comes after it.
    let mut rig = clubs("$groups.ready() == true");
    rig.invited_into_fishers(1, 0, true);
    rig.told();
    assert!(!rig.joined(fishers()));
    assert_eq!(handler_lookups(&rig.bot), [] as [Lookup; 0]);
    let mut rig = clubs("$groups.ready() == true");
    rig.list(usual());
    rig.invited_into_fishers(1, 0, true);
    rig.told();
    assert!(rig.joined(fishers()));
}
