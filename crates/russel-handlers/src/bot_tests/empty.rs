//! `not` and the tests for empty driven through a bot with the handlers
//! of `russel_handlers::all` on a stand-in for the simulator: a handler
//! for `timer` that acts while the avatar is alone, `$groups is empty`
//! waiting for the grid's list, `$nearby.avatars` hidden by RLV, an
//! expression with `!` through the control socket, and `not` over a test
//! on an absent owner.

use super::autoaccept::{ball, group, other_ball, script_of, usual, Rig, ANIM};
use super::janes;
use super::requests::line;
use russel_core::avatars::Seen;
use russel_core::bot::testing::{collar, handler_lookups, ok, pass, says};
use russel_core::commands::testing::Call;
use russel_core::config::testing::{full, rlv_on};
use russel_core::events::Lookup;
use std::time::Duration;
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

impl Rig {
    /// Carries out these commands, written as the startup script has
    /// them; none is refused. The operator log is left as it was.
    fn setting(&mut self, lines: &[&str]) {
        for text in lines {
            ok(&mut self.bot, &line(text));
        }
        self.told();
    }

    /// The texts the avatar said on channel 0 since the last look.
    fn said(&mut self) -> Vec<String> {
        let said = self.calls().into_iter().filter_map(|call| match call {
            Call::Say(0, _, text) => Some(text),
            _ => None,
        });
        said.collect()
    }

    /// The texts of the instant messages sent since the last look.
    fn sent(&mut self) -> Vec<String> {
        let sent = self.calls().into_iter().filter_map(|call| match call {
            Call::Im(_, text) | Call::AutoIm(_, text) => Some(text),
            _ => None,
        });
        sent.collect()
    }

    /// The lines of the operator log since the last look that tell of a
    /// lookup that failed or of an event turned away.
    fn failed(&mut self) -> Vec<String> {
        let failed = |line: &String| line.contains(": lookup of ") || line.contains(": turned away ");
        self.told().into_iter().filter(failed).collect()
    }

    /// The simulator lists these avatars in the region.
    fn lists_nearby(&mut self, avatars: &[Uuid]) {
        let grid = self.grid();
        grid.avatars = avatars.iter().copied().map(listed).collect();
        grid.avatars_known = true;
    }

    /// The clock moves on by `seconds`, and the bot goes on.
    fn after(&mut self, seconds: u64) {
        self.now += Duration::from_secs(seconds);
        pass(&mut self.bot, self.now);
    }
}

#[test]
fn alone_says_its_line_while_nobody_else_is_listed() {
    // Scenario "Nobody else in the region" of "Empty tests on a list the
    // bot keeps", through the bot.
    let mut rig = Rig::rslbot(rlv_on());
    rig.lists_nearby(&[]);
    rig.setting(&[
        "handler alone event timer",
        "handler alone rate pace 1m",
        "handler alone filter add $nearby.avatars is empty",
        "handler alone action say alone",
        "handler alone enable",
    ]);
    rig.calls();
    rig.after(61);
    assert_eq!(rig.said(), ["alone"]);
    rig.after(60);
    assert_eq!(rig.said(), ["alone"]);
    // Jane Doe arrives, and the simulator lists her.
    rig.lists_nearby(&[super::jane_id()]);
    rig.after(60);
    assert_eq!(rig.said(), [] as [String; 0]);
    assert_eq!(rig.failed(), [] as [String; 0]);
}

#[test]
fn groups_is_empty_waits_for_the_grids_list() {
    // Scenarios "A list that is waited for" and "An empty list that came",
    // through the bot.
    for (groups, wanted) in [(Vec::new(), vec!["none"]), (usual(), vec![])] {
        let mut rig = Rig::rslbot(full());
        rig.setting(&[
            "handler none event im:avatar",
            "handler none filter add $groups is empty",
            "handler none action im $ev.sender none",
            "handler none enable",
        ]);
        rig.calls();
        rig.hear(janes("hi"));
        assert_eq!(rig.sent(), [] as [String; 0], "it waits for the list");
        assert_eq!(handler_lookups(&rig.bot), [Lookup::Groups]);
        rig.now += Duration::from_secs(1);
        rig.list(groups);
        assert_eq!(rig.sent(), wanted);
        assert_eq!(rig.failed(), [] as [String; 0]);
    }
}

#[test]
fn hidden_by_rlv_in_an_empty_test() {
    // Scenario "Hidden by RLV" of "A kept list that is not known, in an
    // empty test", through the bot.
    let mut rig = Rig::rslbot(rlv_on());
    rig.lists_nearby(&[]);
    rig.setting(&[
        "handler here event im:avatar",
        "handler here filter add $nearby.avatars is empty",
        "handler here action im $ev.sender alone",
        "handler here enable",
    ]);
    says(&mut rig.bot, &collar(), "@shownearby=n");
    rig.calls();
    rig.told();
    rig.hear(janes("hi"));
    assert_eq!(rig.sent(), [] as [String; 0]);
    assert_eq!(
        rig.failed(),
        ["handler here: lookup of `$nearby.avatars` failed: RLV hides the avatars nearby (shownearby)"]
    );
    // Once the collar lets the list be known, it holds.
    says(&mut rig.bot, &collar(), "@clear");
    rig.calls();
    rig.hear(janes("hi"));
    assert_eq!(rig.sent(), ["alone"]);
}

#[test]
fn an_expression_with_exclamation_marks_through_the_control_socket() {
    // Scenario "Not as it is shown", through the bot.
    let mut rig = Rig::rslbot(full());
    rig.setting(&["handler scripts event request:script"]);
    let answer = ok(
        &mut rig.bot,
        &line("handler scripts filter expression ! ( $ev.sender in $params.balls || $ev.sender.person in $params.trusted ) && ! $ev.kind == anim"),
    );
    let shown = "not ( $ev.sender in $params.balls or $ev.sender.person in $params.trusted ) and not $ev.kind == anim";
    assert_eq!(answer, format!("handler scripts: expression 1: {shown}"));
    let listing = ok(&mut rig.bot, &line("handler scripts show"));
    assert!(listing.contains(&format!("filter:\n  1. {shown}\n")), "{listing}");
}

#[test]
fn not_over_an_owner_that_is_no_avatar() {
    // Scenarios "No avatar behind it" of "What not gives" and "Not over an
    // absent value" of "When an expression holds", through the bot.
    let mut rig = Rig::rslbot(full());
    rig.setting(&[
        "global banned type set<Avatar>",
        "global banned add \"John Roe\"",
        "handler notbanned event request:script",
        "handler notbanned filter expression not ( $ev.sender.person in $globals.banned )",
        "handler notbanned action accept $ev",
        "handler notbanned enable",
    ]);
    rig.calls();
    rig.janes_asks(ball(), ANIM);
    assert_eq!(rig.calls(), [Call::Grant(ball(), script_of(ball()), ANIM)]);
    // A group's object: no avatar behind it, and the request waits.
    rig.asks(other_ball(), ANIM);
    rig.owned(other_ball(), Uuid::nil(), group());
    let calls = rig.calls();
    assert!(!calls.iter().any(|call| matches!(call, Call::Grant(..))), "{calls:?}");
    assert_eq!(rig.waiting().len(), 1);
}
