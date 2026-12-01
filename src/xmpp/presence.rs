//! The presence of the gateway's own addresses, the three named channels,
//! `$objects` and each group's, worked out from the bot's state, the
//! channels that are on and the avatar's groups, and what has to be sent
//! when it changes.

use super::address::{CONTROL, DIALOGS, LOCAL, OBJECTS};
use super::channels::{Channel, Channels, ObjectsMode};
use super::stanza::Shown;

pub const NOT_IN_A_REGION: &str = "not in a region";

/// The bot's state as far as presence depends on it: the region the
/// avatar is in, if any, and whether the bot is stopping.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub region: Option<String>,
    pub stopping: bool,
}

pub fn state(region: Option<&str>, stopping: bool) -> State {
    State {
        region: region.map(String::from),
        stopping,
    }
}

/// What the owners see of each address that has a presence, by its local
/// part, in the order they are sent.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Presence(Vec<(String, Shown)>);

impl Presence {
    /// What an address shows: unavailable for one that has no presence,
    /// as the bare domain, avatars and objects.
    pub fn shown(&self, local: &str) -> Shown {
        self.0
            .iter()
            .find(|(known, _)| known == local)
            .map_or(Shown::Unavailable, |(_, shown)| shown.clone())
    }
}

/// The presence for the bot's state: `groups` are the local parts of the
/// addresses of the groups the avatar is in, as far as the bot knows them.
/// While the bot runs, a channel that is on is online: `$dialogs`,
/// `$objects` in the mode `channel` and every group's address whatever the
/// avatar's whereabouts, `$local` while the avatar is in a region, and
/// `$control` with the region as status, or away without one. An address
/// of a channel that is off is unavailable, and so is `$objects` in
/// another mode than `channel`.
pub fn presence(state: &State, channels: &Channels, groups: &[String]) -> Presence {
    let on = |channel: Channel| !state.stopping && channels.is_on(channel);
    let available = |online: bool| match online {
        true => Shown::Available(None),
        false => Shown::Unavailable,
    };
    let control = match (&state.region, on(Channel::Control)) {
        (_, false) => Shown::Unavailable,
        (Some(region), true) => Shown::Available(Some(region.clone())),
        (None, true) => Shown::Away(NOT_IN_A_REGION.to_string()),
    };
    let mut shown = vec![
        (CONTROL.to_string(), control),
        (LOCAL.to_string(), available(on(Channel::Local) && state.region.is_some())),
        (DIALOGS.to_string(), available(on(Channel::Dialogs))),
        (
            OBJECTS.to_string(),
            available(on(Channel::Objects) && channels.mode == ObjectsMode::Channel),
        ),
    ];
    shown.extend(groups.iter().map(|group| (group.clone(), available(on(Channel::Groups)))));
    Presence(shown)
}

/// What to send to go from `last` (nothing sent yet: `None`) to `now`: the
/// local part and its presence, for each address that changed. An address
/// that `now` no longer has, as that of a group the avatar left, goes
/// unavailable.
pub fn changes(last: Option<&Presence>, now: &Presence) -> Vec<(String, Shown)> {
    let Some(last) = last else {
        return now.0.clone();
    };
    let mut out: Vec<(String, Shown)> = now
        .0
        .iter()
        .filter(|(local, shown)| !last.0.iter().any(|(known, was)| known == local && was == shown))
        // An address that is new and unavailable was never seen otherwise.
        .filter(|(local, shown)| *shown != Shown::Unavailable || last.0.iter().any(|(known, _)| known == local))
        .cloned()
        .collect();
    let gone = last
        .0
        .iter()
        .filter(|(local, was)| *was != Shown::Unavailable && !now.0.iter().any(|(known, _)| known == local));
    out.extend(gone.map(|(local, _)| (local.clone(), Shown::Unavailable)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(names: &[Channel]) -> Channels {
        let mut channels = Channels::default();
        for channel in Channel::ALL {
            channels.set(channel, names.contains(&channel));
        }
        channels
    }

    fn groups() -> Vec<String> {
        vec!["group$builders".to_string()]
    }

    /// The presence of `$control`, `$local`, `$dialogs`, `$objects` and
    /// the one group, in that order.
    fn five(state: &State, channels: &Channels) -> [Shown; 5] {
        let presence = presence(state, channels, &groups());
        [CONTROL, LOCAL, DIALOGS, OBJECTS, "group$builders"].map(|local| presence.shown(local))
    }

    const OFF: Shown = Shown::Unavailable;

    fn online() -> Shown {
        Shown::Available(None)
    }

    #[test]
    fn the_three_rows_with_every_channel_on() {
        let mut all = on(&Channel::ALL);
        all.mode = ObjectsMode::Channel;
        assert_eq!(
            five(&state(Some("Home"), false), &all),
            [Shown::Available(Some("Home".into())), online(), online(), online(), online()]
        );
        // Not in a region: local chat is offline; what is switched on
        // and does not depend on the place stays online.
        assert_eq!(
            five(&state(None, false), &all),
            [Shown::Away("not in a region".into()), OFF, online(), online(), online()]
        );
        for region in [Some("Home"), None] {
            assert_eq!(five(&state(region, true), &all), [OFF, OFF, OFF, OFF, OFF]);
        }
    }

    #[test]
    fn a_channel_that_is_off_is_unavailable_in_every_state() {
        let home = state(Some("Home"), false);
        let mut all = on(&Channel::ALL);
        all.mode = ObjectsMode::Channel;
        for (at, channel) in Channel::ALL.into_iter().enumerate() {
            let mut channels = all;
            channels.set(channel, false);
            let shown = five(&home, &channels);
            for (other, shown) in shown.iter().enumerate() {
                assert_eq!(*shown == OFF, other == at, "{} with {} off", other, channel.name());
            }
            assert_eq!(five(&state(None, false), &channels)[at], OFF);
        }
    }

    #[test]
    fn as_the_bot_starts() {
        let shown = five(&state(Some("Home"), false), &Channels::default());
        assert_eq!(shown, [Shown::Available(Some("Home".into())), online(), online(), OFF, OFF]);
        // Before the first login.
        let shown = five(&state(None, false), &Channels::default());
        assert_eq!(shown, [Shown::Away("not in a region".into()), OFF, online(), OFF, OFF]);
    }

    #[test]
    fn objects_show_only_in_the_mode_channel() {
        let home = state(Some("Home"), false);
        let mut channels = Channels::default();
        for (mode, shown) in [
            (ObjectsMode::Local, OFF),
            (ObjectsMode::Channel, online()),
            (ObjectsMode::Separate, OFF),
        ] {
            channels.mode = mode;
            assert_eq!(five(&home, &channels)[3], shown, "{}", mode.name());
        }
        channels.mode = ObjectsMode::Channel;
        channels.set(Channel::Objects, false);
        assert_eq!(five(&home, &channels)[3], OFF);
    }

    #[test]
    fn addresses_without_a_presence_are_unavailable() {
        let presence = presence(&state(Some("Home"), false), &on(&Channel::ALL), &groups());
        for local in ["jane.doe", "obj$11111111-2222-3333-4444-555555555555", "group$dancers", "local", ""] {
            assert_eq!(presence.shown(local), OFF, "{local}");
        }
    }

    #[test]
    fn everything_is_sent_first_and_then_only_what_changed() {
        let channels = Channels::default();
        let at = |region: Option<&str>| presence(&state(region, false), &channels, &[]);
        let home = at(Some("Home"));
        // All four, the unavailable ones too.
        assert_eq!(changes(None, &home).len(), 4);
        assert_eq!(changes(Some(&home), &home), []);
        assert_eq!(
            changes(Some(&home), &at(Some("Away"))),
            [(CONTROL.to_string(), Shown::Available(Some("Away".into())))]
        );
        assert_eq!(
            changes(Some(&at(Some("Away"))), &at(None)),
            [
                (CONTROL.to_string(), Shown::Away("not in a region".into())),
                (LOCAL.to_string(), Shown::Unavailable)
            ]
        );
    }

    #[test]
    fn an_address_that_is_left_out_goes_unavailable() {
        let home = state(Some("Home"), false);
        let channels = on(&Channel::ALL);
        let two = vec!["group$builders".to_string(), "group$dancers".to_string()];
        let both = presence(&home, &channels, &two);
        let one = presence(&home, &channels, &groups());
        // Left.
        assert_eq!(changes(Some(&both), &one), [("group$dancers".to_string(), Shown::Unavailable)]);
        // Joined.
        assert_eq!(changes(Some(&one), &both), [("group$dancers".to_string(), online())]);
        // An address that changes: the old one goes, the new one comes.
        let renamed = presence(&home, &channels, &["group$11111111-2222-3333-4444-555555555555".to_string()]);
        assert_eq!(
            changes(Some(&one), &renamed),
            [
                ("group$11111111-2222-3333-4444-555555555555".to_string(), online()),
                ("group$builders".to_string(), Shown::Unavailable)
            ]
        );
    }

    #[test]
    fn groups_that_never_showed_are_not_sent_as_gone_or_new() {
        let home = state(Some("Home"), false);
        let off = Channels::default();
        let none = presence(&home, &off, &[]);
        let one = presence(&home, &off, &groups());
        // The group channel is off: a group that comes or goes changes
        // nothing the owners see.
        assert_eq!(changes(Some(&none), &one), []);
        assert_eq!(changes(Some(&one), &none), []);
    }
}
