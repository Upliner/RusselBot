//! What the bot runs from: the settings a config file gives it, as plain
//! values. Reading the file is not done here.

//! The single TOML config file: model, defaults and validation.

use crate::payments::PaymentsConfig;
use crate::perms::Rules;
use crate::startup::Line;
use russel_protocol::login::Credentials;
use std::fmt;
use std::path::PathBuf;
use std::time::Duration;
use uuid::Uuid;

pub const DEFAULT_LOGIN_URL: &str = "https://login.agni.lindenlab.com/cgi-bin/login.cgi";
pub const DEFAULT_REQUESTTP_TIMEOUT: Duration = Duration::from_secs(10 * 60);

/// Where the avatar is to be.
#[derive(Debug, Clone, PartialEq)]
pub enum Place {
    /// Held in this region; logins and teleports go to `position`.
    Region { name: String, position: [f32; 3] },
    /// Wherever it is; logins ask for the home location.
    Home,
    /// Wherever it is; logins ask for the location it was last at.
    Latest,
}

/// What the bot seats the avatar on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sit {
    Object(Uuid),
    Ground,
}

/// Where a persisted value comes from once the config placement is reached.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Source {
    /// What the simulator reports at that moment.
    Cur,
    /// What the config says.
    Cfg,
}

/// What the bot holds once it has reached the config placement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Persist {
    /// Nothing: it goes to manual mode.
    Off,
    On {
        position: Source,
        sit: Source,
    },
}

/// The persist override setting: the sorts of the bot's own steps towards
/// what it holds that RLV restrictions do not hold back.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PersistOverride {
    /// Sitting on the held seat or the ground, and standing up for a held
    /// `stand`.
    pub sit: bool,
    /// Teleporting to the held location.
    pub tp: bool,
}

impl PersistOverride {
    /// The setting as `rlv status` shows it.
    pub fn words(self) -> &'static str {
        match (self.sit, self.tp) {
            (false, false) => "none",
            (true, false) => "sit",
            (false, true) => "tp",
            (true, true) => "sit, tp",
        }
    }
}

/// What a forced RLV movement does to the placement the bot holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RlvPersist {
    /// The bot goes to manual mode and keeps what it held for `home`.
    Drop,
    /// The result of the movement becomes what the bot holds.
    Follow,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub login_url: String,
    pub first_name: String,
    pub last_name: String,
    /// Always in `$1$<md5 hex>` form, whichever way it was configured.
    pub password_hash: String,
    pub place: Place,
    /// Without it the bot seats the avatar only on command.
    pub sit: Option<Sit>,
    pub persist: Persist,
    /// The log files, each with the key it was given under.
    pub logs: LogPaths,
    pub fetch_offline_im: bool,
    /// Listen on the control socket.
    pub socket: bool,
    /// How long after a `requesttp` the asked avatar's teleport offer is
    /// accepted without the operator.
    pub requesttp_timeout: Duration,
    /// How far around the avatar objects are learned from the start, in
    /// metres; without it they are learned when first needed.
    pub scan_distance: Option<f32>,
    /// After each login, attach again what the Current Outfit folder lists
    /// and the simulator did not bring.
    pub restore_attachments: bool,
    /// Start with RLV on: read the `@` commands of the objects the avatar
    /// owns.
    pub rlv: bool,
    /// The RLV persist setting the bot starts with.
    pub rlv_persist: RlvPersist,
    /// The persist override setting the bot starts with.
    pub persist_override: PersistOverride,
    /// Which requests the bot accepts by itself when it starts.
    pub perms: Rules,
    /// Autoreplies to instant messages, when the config has an
    /// `[autoreply]` table.
    pub autoreply: Option<AutoreplyConfig>,
    /// Payments, when the config has a `[payments]` table.
    pub payments: Option<PaymentsConfig>,
    /// The commands of the startup script, from `startup` or from the
    /// file `startup_file` names.
    pub startup: Vec<Line>,
    /// The file the startup script is in, when the config names one.
    /// Loading the config file reads it; parsing its text leaves
    /// `startup` empty.
    pub startup_file: Option<PathBuf>,
    /// The directory `ding` looks its files up in, when the config names
    /// one. Loading the config file checks that it is a directory.
    pub sounds_dir: Option<PathBuf>,
}

impl Config {
    /// What the login needs of the config.
    pub fn credentials(&self) -> Credentials {
        Credentials {
            login_url: self.login_url.clone(),
            first_name: self.first_name.clone(),
            last_name: self.last_name.clone(),
            password_hash: self.password_hash.clone(),
        }
    }

    /// The key the startup script is under, for messages about it.
    pub fn startup_key(&self) -> &'static str {
        match self.startup_file {
            Some(_) => "startup_file",
            None => "startup",
        }
    }
}

/// A log file, and the key the config gave it under (`logs.im` or the
/// deprecated `log_im`), for messages about it.
#[derive(Debug, Clone, PartialEq)]
pub struct LogPath {
    pub path: PathBuf,
    pub key: &'static str,
}

/// The paths of the log files.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LogPaths {
    pub chat: Option<LogPath>,
    pub im: Option<LogPath>,
    pub group: Option<LogPath>,
    pub transactions: Option<LogPath>,
}

/// The `[autoreply]` table.
#[derive(Debug, Clone, PartialEq)]
pub struct AutoreplyConfig {
    pub message: String,
    pub pause: Duration,
}

/// A secret that never shows in debug output.
#[derive(Clone, PartialEq)]
pub struct Secret(String);

impl Secret {
    pub fn new(text: impl Into<String>) -> Secret {
        Secret(text.into())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("***")
    }
}

/// Settings as tests have them, made without a config file.
#[cfg(any(test, feature = "testing"))]
pub mod testing {
    use super::*;
    use crate::payments::Interface;
    use crate::perms::{Entry, Kind, Rule};
    use crate::startup;

    /// The object the config of `full` sits the avatar on.
    pub const OBJECT: &str = "11111111-2222-3333-4444-555555555555";

    /// What a config gives that has `user` and `password` and nothing
    /// else.
    pub fn account(user: &str, password: &str) -> Config {
        let (first_name, last_name) = user.split_once(' ').unwrap_or((user, "Resident"));
        Config {
            login_url: DEFAULT_LOGIN_URL.to_string(),
            first_name: first_name.to_string(),
            last_name: last_name.to_string(),
            password_hash: russel_protocol::login::hash_password(password),
            place: Place::Latest,
            sit: None,
            persist: Persist::Off,
            logs: LogPaths::default(),
            fetch_offline_im: false,
            socket: false,
            requesttp_timeout: DEFAULT_REQUESTTP_TIMEOUT,
            scan_distance: None,
            restore_attachments: true,
            rlv: false,
            rlv_persist: RlvPersist::Drop,
            persist_override: PersistOverride::default(),
            perms: Rules::default(),
            autoreply: None,
            payments: None,
            startup: Vec::new(),
            startup_file: None,
            sounds_dir: None,
        }
    }

    /// The account `Sit Bot` with the password `secret`.
    pub fn bare() -> Config {
        account("Sit Bot", "secret")
    }

    /// `bare` with the region `Target`, a position in it and `OBJECT` as
    /// `sit`.
    pub fn full() -> Config {
        Config {
            place: Place::Region {
                name: "Target".to_string(),
                position: [128.0, 128.0, 25.0],
            },
            sit: Some(Sit::Object(Uuid::parse_str(OBJECT).unwrap())),
            ..bare()
        }
    }

    /// `full` with `rlv = true`.
    pub fn rlv_on() -> Config {
        Config { rlv: true, ..full() }
    }

    /// `persist = "cur"` and `persist = "cfg"`.
    pub const PERSIST_CUR: Persist = Persist::On {
        position: Source::Cur,
        sit: Source::Cur,
    };
    pub const PERSIST_CFG: Persist = Persist::On {
        position: Source::Cfg,
        sit: Source::Cfg,
    };

    /// The startup script `text`, as `startup` holds it.
    pub fn script(text: &str) -> Vec<Line> {
        startup::parse(text).expect("a startup script")
    }

    /// The `[autoreply]` table with the message `Away` and a pause of
    /// two hours.
    pub fn away() -> AutoreplyConfig {
        AutoreplyConfig {
            message: "Away".to_string(),
            pause: Duration::from_secs(2 * 3600),
        }
    }

    /// The `[payments]` table with `limit = "unlimited"` and these
    /// interfaces as `perms`.
    pub fn unlimited(may: &[Interface]) -> PaymentsConfig {
        PaymentsConfig {
            limit: None,
            renew: None,
            perms: Interface::ALL.map(|interface| may.contains(&interface)),
            whitelist: None,
            blacklist: Vec::new(),
            unlimited: Vec::new(),
        }
    }

    /// The `[logs]` table with `transactions` at `path`.
    pub fn transactions_at(path: PathBuf) -> LogPaths {
        LogPaths {
            transactions: Some(LogPath {
                path,
                key: "logs.transactions",
            }),
            ..LogPaths::default()
        }
    }

    /// The avatars and objects of a `perms` table's array.
    pub fn entries(given: &[&str]) -> Vec<Entry> {
        given.iter().map(|text| Entry::parse(text).expect("a name or a UUID")).collect()
    }

    /// The `[perms.autoaccept]` and `[perms.except]` tables: the kinds
    /// accepted from these, the kinds accepted from all, and the
    /// exceptions.
    pub fn rules(listed: &[(Kind, &[&str])], all: &[Kind], except: &[(Kind, &[&str])]) -> Rules {
        let mut rules = Rules::default();
        for (kind, given) in listed {
            rules.set_rule(*kind, Rule::List(entries(given)));
        }
        for kind in all {
            rules.set_rule(*kind, Rule::All);
        }
        for (kind, given) in except {
            rules.set_exceptions(*kind, entries(given));
        }
        rules
    }
}
