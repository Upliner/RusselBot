//! The avatars of the grid, `$grid.avatars` and `into<Avatar>()`, driven
//! through a bot with the handlers of `russel_handlers::all` on a
//! stand-in for the simulator: the grid's search asked once, a name the
//! bot remembers, nobody of that name, a search the grid does not answer,
//! `quick()`, and a command that joins a handler's search. Then the
//! groups of the grid, `$grid.groups` and `into<Group>()`: an invitation
//! a handler accepts once the grid's search names its group, one into
//! another group, a name the bot remembers, a search whose answers name
//! no group of the name, a grid that does not answer, `quick()`, and a
//! name of one of the avatar's own groups, which asks nothing.

use super::{handling, jane_id, johns};
use russel_core::bot::testing::{asked, hear_at, pass, send};
use russel_core::bot::Bot;
use russel_core::commands::testing::Call;
use russel_core::config::testing::full;
use russel_core::control::Response;
use russel_core::msglog::NAME_WAIT;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// The startup script of `relay`, which sends the avatar a message names
/// `you were asked for`.
const RELAY: &str = "handler relay event im:avatar\n\
     handler relay action im $ev.text.into<Avatar>().must() \"you were asked for\"\n\
     handler relay enable\n";

fn sam_id() -> Uuid {
    Uuid::from_bytes([0x55; 16])
}

/// A bot on a stand-in with the handlers `script` makes.
fn relaying(script: &str) -> Bot {
    let mut bot = handling(full(), script);
    bot.take_handler_lines();
    bot
}

/// A UUID with a text: a search with what it searched for, or a message
/// with whom it went to.
type Pairs = Vec<(Uuid, String)>;

/// What the stand-in was asked since the last look: the searches for
/// avatars, with the text searched for, and the messages sent.
fn calls(bot: &mut Bot) -> (Pairs, Pairs) {
    let (mut searches, mut sent) = (Vec::new(), Vec::new());
    for call in asked(bot) {
        match call {
            Call::Find(query, text) => searches.push((query, text)),
            Call::Im(to, text) | Call::AutoIm(to, text) => sent.push((to, text)),
            _ => {}
        }
    }
    (searches, sent)
}

/// The one search the stand-in was asked for since the last look, and
/// the messages sent.
fn one_search(bot: &mut Bot) -> Uuid {
    let (searches, sent) = calls(bot);
    assert_eq!(sent, []);
    let [(query, _)] = searches[..] else {
        panic!("one search: {searches:?}")
    };
    query
}

fn jane() -> (Uuid, String) {
    (jane_id(), "Jane Doe".to_string())
}

#[test]
fn a_name_is_searched_once_and_remembered() {
    let mut bot = relaying(RELAY);
    let now = Instant::now();
    hear_at(&mut bot, johns("Jane Doe"), now);
    let (searches, sent) = calls(&mut bot);
    assert_eq!(sent, []);
    assert_eq!(searches.len(), 1, "{searches:?}");
    assert_eq!(searches[0].1, "jane doe");
    bot.avatars_found(searches[0].0, &[jane()], now + Duration::from_secs(1));
    assert_eq!(calls(&mut bot), (vec![], vec![(jane_id(), "you were asked for".to_string())]));
    // A minute later the same message asks nothing: the bot remembers the
    // name, as for a command.
    hear_at(&mut bot, johns("jane.doe"), now + Duration::from_secs(60));
    assert_eq!(calls(&mut bot), (vec![], vec![(jane_id(), "you were asked for".to_string())]));
    let failed = bot
        .take_handler_lines()
        .into_iter()
        .filter(|line| line.contains("failed") || line.contains("gave up"));
    assert_eq!(failed.count(), 0);
}

#[test]
fn nobody_of_that_name_sends_nothing() {
    let mut bot = relaying(RELAY);
    let now = Instant::now();
    hear_at(&mut bot, johns("Nobody Here"), now);
    let query = one_search(&mut bot);
    bot.avatars_found(query, &[jane()], now + Duration::from_secs(1));
    assert_eq!(calls(&mut bot), (vec![], vec![]), "nothing is sent");
    let lines = bot.take_handler_lines();
    assert!(
        lines.contains(&"handler relay: gave up on im:avatar: `$ev.text.into<Avatar>().must()` is absent".to_string()),
        "the action fails: {lines:?}"
    );
}

#[test]
fn a_silent_grid_gives_the_firing_up_after_5_seconds() {
    let mut bot = relaying(RELAY);
    let now = Instant::now();
    hear_at(&mut bot, johns("Sam Poe"), now);
    one_search(&mut bot);
    pass(&mut bot, now + NAME_WAIT - Duration::from_millis(1));
    assert!(!bot.take_handler_lines().iter().any(|line| line.contains("gave up")));
    pass(&mut bot, now + NAME_WAIT);
    let lines = bot.take_handler_lines();
    assert!(
        lines.contains(&"handler relay: gave up on im:avatar: `$ev.text.into<Avatar>().must()` is absent".to_string()),
        "{lines:?}"
    );
    assert_eq!(calls(&mut bot), (vec![], vec![]));
}

#[test]
fn quick_asks_nothing() {
    let script = "handler unknown event im:avatar\n\
                  handler unknown filter add ${grid.avatars.by_name($ev.text).quick()} is null\n\
                  handler unknown action im $ev.sender \"not known\"\n\
                  handler unknown enable\n";
    let mut bot = relaying(script);
    hear_at(&mut bot, johns("Sam Poe"), Instant::now());
    let (searches, sent) = calls(&mut bot);
    assert_eq!(searches, [], "the grid is asked nothing");
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0].1, "not known");
}

#[test]
fn a_command_joins_the_search_of_a_handler() {
    let mut bot = relaying(RELAY);
    let now = Instant::now();
    hear_at(&mut bot, johns("Sam Poe"), now);
    let query = one_search(&mut bot);
    let answer = send(&mut bot, "im\tSam Poe\thello");
    assert_eq!(calls(&mut bot), (vec![], vec![]), "one search");
    bot.avatars_found(query, &[(sam_id(), "Sam Poe".to_string())], now + Duration::from_secs(1));
    let (searches, mut sent) = calls(&mut bot);
    assert_eq!(searches, []);
    sent.sort();
    assert_eq!(
        sent,
        [(sam_id(), "hello".to_string()), (sam_id(), "you were asked for".to_string())]
    );
    assert_eq!(answer.try_recv(), Ok(Response::Ok(Some(format!("sent to Sam Poe <{}>", sam_id())))));
}

// ------------------------------------------------- the groups of the grid

mod groups {
    use super::super::autoaccept::{fishers, invitation, jane, Rig};
    use russel_core::bot::GROUP_SEARCH_SETTLE;
    use russel_core::commands::testing::Call;
    use russel_core::config::testing::{full, script};
    use russel_core::config::Config;
    use russel_core::groups::testing::{builders, dancers, member, profile};
    use russel_core::msglog::NAME_WAIT;
    use russel_protocol::udp::messages::FoundGroup;
    use std::time::Duration;
    use uuid::Uuid;

    /// The startup script that makes `club`, which accepts the
    /// invitations into the group named `Builders`.
    const CLUB: &str = "handler club event request:group\n\
         handler club filter add $ev.group == ${grid.groups.by_name(\"Builders\")}\n\
         handler club action accept $ev\n\
         handler club enable\n";

    fn home_builders() -> Uuid {
        Uuid::from_bytes([0x4B; 16])
    }

    fn found(id: Uuid, name: &str) -> FoundGroup {
        FoundGroup {
            id,
            name: name.to_string(),
            members: 12,
        }
    }

    /// A bot logged in with the handlers `script` makes at startup, in
    /// the group `Dancers` alone.
    fn startup(text: &str) -> Rig {
        let mut rig = Rig::rslbot(Config {
            startup: script(text),
            ..full()
        });
        rig.bot.startup_head(rig.now).unwrap();
        rig.list(vec![member(dancers(), "Dancers", 0, true)]);
        rig.told();
        rig.calls();
        rig
    }

    impl Rig {
        /// Jane Doe's free invitation into `group`, with the number
        /// `byte`, the inviter found and, for a group the avatar is not
        /// in, the profile that names it: what the bot waits for before
        /// the handlers have the invitation.
        fn invited_by_jane(&mut self, group: Uuid, name: &str, byte: u8) {
            self.invited(group, invitation(byte), "Jane Doe", 0);
            let calls = self.calls();
            let query = calls.iter().find_map(|call| match call {
                Call::Find(query, _) => Some(*query),
                _ => None,
            });
            if calls.contains(&Call::GroupProfile(group)) {
                self.profile(profile(group, name, 0, true));
            }
            if let Some(query) = query {
                self.found(query, &[(jane(), "Jane Doe".to_string())]);
            }
        }

        /// The searches for groups the grid was asked for since the last
        /// look, with the text of each; whether the avatar answered an
        /// invitation into `group`.
        fn group_calls(&mut self, group: Uuid) -> (Vec<(Uuid, String)>, bool) {
            let calls = self.calls();
            let searches = calls
                .iter()
                .filter_map(|call| match call {
                    Call::FindGroup(query, text) => Some((*query, text.clone())),
                    _ => None,
                })
                .collect();
            let joined = calls
                .iter()
                .any(|call| matches!(call, Call::Answer(into, _, true) if *into == group));
            (searches, joined)
        }

        /// The one search for `builders` asked since the last look, and
        /// that no invitation into `group` was answered.
        fn one_group_search(&mut self, group: Uuid) -> Uuid {
            let (searches, joined) = self.group_calls(group);
            assert!(!joined, "nothing is answered before the search is");
            let [(query, ref text)] = searches[..] else {
                panic!("one search: {searches:?}")
            };
            assert_eq!(text, "builders");
            query
        }

        fn groups_found(&mut self, query: Uuid, groups: &[FoundGroup]) {
            self.bot.groups_found(query, groups, self.now);
        }

        /// The lines of the operator log since the last look that tell of
        /// a lookup that failed.
        fn failed_lookups(&mut self) -> Vec<String> {
            self.told().into_iter().filter(|line| line.contains(": lookup of ")).collect()
        }
    }

    #[test]
    fn an_invitation_into_another_group_has_the_grid_searched_once() {
        // The invitation into `Fishers`, which the avatar is not in: its
        // profile names `Fishers`, and `club` has the grid searched for
        // `Builders`, which it does not accept.
        let mut rig = startup(CLUB);
        rig.invited_by_jane(fishers(), "Fishers", 1);
        let query = rig.one_group_search(fishers());
        rig.now += Duration::from_millis(400);
        rig.groups_found(query, &[found(home_builders(), "Home Builders"), found(builders(), "Builders")]);
        assert_eq!(rig.group_calls(fishers()), (vec![], false), "not accepted");
        assert_eq!(rig.failed_lookups(), [] as [String; 0]);
        // The invitation into `Builders` asks nothing more and is
        // accepted: the bot remembers the name the search gave.
        rig.advance(60);
        rig.invited_by_jane(builders(), "Builders", 2);
        assert_eq!(rig.group_calls(builders()), (vec![], true));
        // Nor does one into `Dancers`, one of the avatar's groups, which
        // is not accepted.
        rig.invited_by_jane(dancers(), "Dancers", 3);
        assert_eq!(rig.group_calls(dancers()), (vec![], false));
        assert_eq!(rig.failed_lookups(), [] as [String; 0]);
    }

    #[test]
    fn the_profile_of_the_group_invited_into_names_it_without_a_search() {
        // Scenario "An invitation into a group named": the bot asks for
        // the profile of `Builders` before the handlers have the
        // invitation, and the lookup is answered from it.
        let mut rig = startup(CLUB);
        rig.invited_by_jane(builders(), "Builders", 1);
        assert_eq!(rig.group_calls(builders()), (vec![], true));
        rig.invited_by_jane(dancers(), "Dancers", 2);
        assert_eq!(rig.group_calls(dancers()), (vec![], false));
        assert_eq!(rig.failed_lookups(), [] as [String; 0]);
    }

    #[test]
    fn an_answer_that_names_no_group_of_the_name_fails_a_second_later() {
        let mut rig = startup(CLUB);
        rig.invited_by_jane(fishers(), "Fishers", 1);
        let query = rig.one_group_search(fishers());
        rig.groups_found(query, &[found(home_builders(), "Home Builders")]);
        assert_eq!(rig.failed_lookups(), [] as [String; 0], "another answer may come");
        rig.now += GROUP_SEARCH_SETTLE - Duration::from_millis(1);
        assert_eq!(rig.failed_lookups(), [] as [String; 0]);
        rig.now += Duration::from_millis(1);
        assert_eq!(
            rig.failed_lookups(),
            ["handler club: lookup of `${grid.groups.by_name(\"Builders\")}` failed: \
              the grid knows no group named `builders`"]
        );
        assert_eq!(rig.group_calls(fishers()), (vec![], false), "not accepted");
        assert_eq!(rig.waiting().len(), 1, "the invitation waits");
    }

    #[test]
    fn a_silent_grid_gives_the_lookup_up_after_5_seconds() {
        let mut rig = startup(CLUB);
        rig.invited_by_jane(fishers(), "Fishers", 1);
        let start = rig.now;
        rig.one_group_search(fishers());
        rig.now = start + NAME_WAIT - Duration::from_millis(1);
        assert_eq!(rig.failed_lookups(), [] as [String; 0]);
        rig.now = start + NAME_WAIT;
        let failed = rig.failed_lookups();
        assert!(
            failed.len() == 1 && failed[0].starts_with("handler club: lookup of `${grid.groups.by_name(\"Builders\")}`"),
            "{failed:?}"
        );
        assert_eq!(rig.group_calls(fishers()), (vec![], false));
        assert_eq!(rig.waiting().len(), 1, "the invitation waits");
    }

    #[test]
    fn quick_asks_nothing() {
        let mut rig = startup(
            "handler unknown event im:avatar\n\
             handler unknown filter add $ev.text.into<Group>().quick() is null\n\
             handler unknown action im $ev.sender \"not known\"\n\
             handler unknown enable\n",
        );
        rig.hear(super::johns("Builders"));
        let calls = rig.calls();
        assert!(!calls.iter().any(|call| matches!(call, Call::FindGroup(..))), "{calls:?}");
        assert!(
            calls
                .iter()
                .any(|call| matches!(call, Call::Im(_, text) | Call::AutoIm(_, text) if text == "not known")),
            "{calls:?}"
        );
    }

    #[test]
    fn a_group_of_the_avatar_is_found_without_a_search() {
        let mut rig = startup(
            "handler mine event im:avatar\n\
             handler mine filter add ${grid.groups.by_name(\"Dancers\")} in $groups\n\
             handler mine action im $ev.sender \"one of mine\"\n\
             handler mine enable\n",
        );
        rig.hear(super::johns("hello"));
        let calls = rig.calls();
        assert!(!calls.iter().any(|call| matches!(call, Call::FindGroup(..))), "{calls:?}");
        assert!(
            calls
                .iter()
                .any(|call| matches!(call, Call::Im(_, text) | Call::AutoIm(_, text) if text == "one of mine")),
            "{calls:?}"
        );
        assert_eq!(rig.failed_lookups(), [] as [String; 0]);
    }
}
