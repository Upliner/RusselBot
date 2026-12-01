//! The gateway's service channels, each on or off, and the objects mode:
//! what an `xmpp` command changes. The bot keeps this from before the
//! component is started, so that the startup script can set it.

/// A service channel: contacts that are the gateway's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// `$control`: commands.
    Control,
    /// `$local`: local chat.
    Local,
    /// `$dialogs`: script dialogs.
    Dialogs,
    /// The instant messages of objects, wherever the mode sends them.
    Objects,
    /// The addresses of all the avatar's groups.
    Groups,
}

impl Channel {
    pub const ALL: [Channel; 5] = [
        Channel::Control,
        Channel::Local,
        Channel::Dialogs,
        Channel::Objects,
        Channel::Groups,
    ];

    /// The names of the channels, as an error lists them.
    pub const NAMES: &'static str = "`control`, `local`, `dialogs`, `objects` and `groups`";

    pub fn name(self) -> &'static str {
        match self {
            Channel::Control => "control",
            Channel::Local => "local",
            Channel::Dialogs => "dialogs",
            Channel::Objects => "objects",
            Channel::Groups => "groups",
        }
    }

    pub fn named(word: &str) -> Option<Channel> {
        Channel::ALL.into_iter().find(|channel| channel.name() == word)
    }
}

/// Where the instant messages of objects go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectsMode {
    /// Among the local chat, from `$local`.
    Local,
    /// All from the one contact `$objects`.
    Channel,
    /// Each object from an address of its own, `obj$<uuid>`.
    Separate,
}

impl ObjectsMode {
    pub const ALL: [ObjectsMode; 3] = [ObjectsMode::Local, ObjectsMode::Channel, ObjectsMode::Separate];

    /// The names of the modes, as an error lists them.
    pub const NAMES: &'static str = "`local`, `channel` and `separate`";

    pub fn name(self) -> &'static str {
        match self {
            ObjectsMode::Local => "local",
            ObjectsMode::Channel => "channel",
            ObjectsMode::Separate => "separate",
        }
    }

    pub fn named(word: &str) -> Option<ObjectsMode> {
        ObjectsMode::ALL.into_iter().find(|mode| mode.name() == word)
    }
}

/// Which channels are on, and the objects mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Channels {
    control: bool,
    local: bool,
    dialogs: bool,
    objects: bool,
    groups: bool,
    pub mode: ObjectsMode,
}

impl Default for Channels {
    /// As the bot starts: commands, local chat, dialogs and objects'
    /// messages, the last of them among the local chat.
    fn default() -> Channels {
        Channels {
            control: true,
            local: true,
            dialogs: true,
            objects: true,
            groups: false,
            mode: ObjectsMode::Local,
        }
    }
}

impl Channels {
    pub fn is_on(&self, channel: Channel) -> bool {
        match channel {
            Channel::Control => self.control,
            Channel::Local => self.local,
            Channel::Dialogs => self.dialogs,
            Channel::Objects => self.objects,
            Channel::Groups => self.groups,
        }
    }

    /// Switches a channel, and says whether that changed anything.
    pub fn set(&mut self, channel: Channel, on: bool) -> bool {
        let state = match channel {
            Channel::Control => &mut self.control,
            Channel::Local => &mut self.local,
            Channel::Dialogs => &mut self.dialogs,
            Channel::Objects => &mut self.objects,
            Channel::Groups => &mut self.groups,
        };
        let changed = *state != on;
        *state = on;
        changed
    }

    /// `on` or `off`, as the answers and the log say it.
    pub fn word(&self, channel: Channel) -> &'static str {
        match self.is_on(channel) {
            true => "on",
            false => "off",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_start() {
        let channels = Channels::default();
        let on: Vec<&str> = Channel::ALL
            .into_iter()
            .filter(|channel| channels.is_on(*channel))
            .map(Channel::name)
            .collect();
        assert_eq!(on, ["control", "local", "dialogs", "objects"]);
        assert_eq!(channels.mode, ObjectsMode::Local);
    }

    #[test]
    fn switching_says_whether_anything_changed() {
        let mut channels = Channels::default();
        assert!(channels.set(Channel::Groups, true));
        assert!(!channels.set(Channel::Groups, true));
        assert!(channels.is_on(Channel::Groups));
        assert_eq!(channels.word(Channel::Groups), "on");
        assert!(channels.set(Channel::Control, false));
        assert_eq!(channels.word(Channel::Control), "off");
        // The others are as they were.
        assert!(channels.is_on(Channel::Local) && channels.is_on(Channel::Objects) && channels.is_on(Channel::Dialogs));
    }

    #[test]
    fn names_are_read_exactly() {
        for channel in Channel::ALL {
            assert_eq!(Channel::named(channel.name()), Some(channel));
            assert!(Channel::NAMES.contains(&format!("`{}`", channel.name())));
        }
        for mode in ObjectsMode::ALL {
            assert_eq!(ObjectsMode::named(mode.name()), Some(mode));
            assert!(ObjectsMode::NAMES.contains(&format!("`{}`", mode.name())));
        }
        assert_eq!(Channel::named("friends"), None);
        assert_eq!(Channel::named("Control"), None);
        assert_eq!(ObjectsMode::named("merged"), None);
    }
}
